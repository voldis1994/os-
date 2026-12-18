//! Destructive disk installer — copies boot chain from source → target.
//! Requires explicit `ERASE <n>` confirmation. Refuses GPT protective disks.

use crate::ata::{self, read_sector, write_sector};
use crate::serial_println;

/// Sectors to clone: MBR + 63 stage2 + 512 kernel = 576 sectors (288 KiB)
pub const BOOT_CHAIN_SECTORS: u32 = 576;
pub const DATA_LBA: u32 = 2048;
const GPT_LBA: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InstallError {
    BadIndex,
    SameDisk,
    TooSmall,
    GptRefused,
    IoError,
    VerifyFail,
}

pub fn list_disks_log(mut log: impl FnMut(&str)) {
    let drives = ata::drives();
    if drives.is_empty() {
        log("No ATA disks found.");
        return;
    }
    for (i, d) in drives.iter().enumerate() {
        let mut line = [0u8; 78];
        let mut n = 0;
        // "0: "
        line[n] = b'0' + (i as u8);
        n += 1;
        line[n] = b':';
        n += 1;
        line[n] = b' ';
        n += 1;
        let model = core::str::from_utf8(&d.model).unwrap_or("DISK");
        let m = model.trim().as_bytes();
        let take = m.len().min(28);
        line[n..n + take].copy_from_slice(&m[..take]);
        n += take;
        let suffix = b"  MiB=";
        line[n..n + suffix.len()].copy_from_slice(suffix);
        n += suffix.len();
        n += write_u64(&mut line[n..], d.size_mib());
        if let Ok(s) = core::str::from_utf8(&line[..n]) {
            log(s);
        }
    }
    log("Install: !install NUM then type ERASE NUM");
    log("WARNING: ALL partitions/data on target are erased.");
}

pub fn is_gpt(drive_idx: usize) -> bool {
    let mut buf = [0u8; 512];
    if read_sector(drive_idx, GPT_LBA, &mut buf).is_err() {
        return false;
    }
    &buf[0..8] == b"EFI PART"
}

/// Install NEURO-X onto target by cloning boot chain from source disk.
pub fn install(source: usize, target: usize) -> Result<(), InstallError> {
    let drives = ata::drives();
    if source >= drives.len() || target >= drives.len() {
        return Err(InstallError::BadIndex);
    }
    if source == target {
        return Err(InstallError::SameDisk);
    }
    let tgt = &drives[target];
    // Need room for boot chain + small data region
    if tgt.sectors < (DATA_LBA as u64) + 8 {
        return Err(InstallError::TooSmall);
    }
    if is_gpt(target) {
        serial_println!("install: GPT refused on target {}", target);
        return Err(InstallError::GptRefused);
    }

    serial_println!(
        "install: clone {} sectors {} -> {}",
        BOOT_CHAIN_SECTORS,
        source,
        target
    );

    let mut buf = [0u8; 512];
    for lba in 0..BOOT_CHAIN_SECTORS {
        if lba == 0 || lba == BOOT_CHAIN_SECTORS / 2 || lba + 1 == BOOT_CHAIN_SECTORS {
            serial_println!("install: sector {}/{}", lba + 1, BOOT_CHAIN_SECTORS);
        }
        read_sector(source, lba, &mut buf).map_err(|_| InstallError::IoError)?;
        if lba == 0 {
            // Mark installed: signature NIXN, clear partition table, AA55
            buf[440] = b'N';
            buf[441] = b'I';
            buf[442] = b'X';
            buf[443] = b'N';
            // wipe partition entries; boot from MBR code path (no active part needed)
            for i in 446..510 {
                buf[i] = 0;
            }
            // Optional: create type 0xDA data partition at LBA 2048
            // status inactive, type DA, LBA 2048, size rest-ish capped
            buf[446] = 0x00; // not bootable (MBR code boots stage2 itself)
            buf[450] = 0xDA;
            let start = DATA_LBA;
            let size = ((tgt.sectors - start as u64).min(u32::MAX as u64)) as u32;
            buf[454..458].copy_from_slice(&start.to_le_bytes());
            buf[458..462].copy_from_slice(&size.to_le_bytes());
            buf[510] = 0x55;
            buf[511] = 0xAA;
        }
        write_sector(target, lba, &buf).map_err(|_| {
            serial_println!("install: write IO err lba={}", lba);
            InstallError::IoError
        })?;
    }
    serial_println!("install: flush boot chain");
    if ata::flush(target).is_err() {
        serial_println!("install: flush warn (continuing)");
    }

    // Data header MNXN at LBA 2048
    let mut meta = [0u8; 512];
    meta[0..4].copy_from_slice(b"MNXN");
    meta[4..8].copy_from_slice(&1u32.to_le_bytes()); // version
    write_sector(target, DATA_LBA, &meta).map_err(|_| {
        serial_println!("install: meta write IO err");
        InstallError::IoError
    })?;
    let _ = ata::flush(target);

    // Verify first and last boot-chain sectors + magic
    serial_println!("install: verify");
    let mut check = [0u8; 512];
    read_sector(target, 0, &mut check).map_err(|_| InstallError::IoError)?;
    if &check[440..444] != b"NIXN" || check[510] != 0x55 || check[511] != 0xAA {
        serial_println!("install: verify MBR magic fail");
        return Err(InstallError::VerifyFail);
    }
    read_sector(target, BOOT_CHAIN_SECTORS - 1, &mut check).map_err(|_| InstallError::IoError)?;
    // compare with source last sector
    let mut src = [0u8; 512];
    read_sector(source, BOOT_CHAIN_SECTORS - 1, &mut src).map_err(|_| InstallError::IoError)?;
    if check != src {
        serial_println!("install: verify last sector mismatch");
        return Err(InstallError::VerifyFail);
    }

    serial_println!("install: COMPLETE target={}", target);
    Ok(())
}

fn write_u64(out: &mut [u8], mut v: u64) -> usize {
    if out.is_empty() {
        return 0;
    }
    if v == 0 {
        out[0] = b'0';
        return 1;
    }
    let mut tmp = [0u8; 20];
    let mut n = 0;
    while v > 0 && n < 20 {
        tmp[n] = b'0' + (v % 10) as u8;
        v /= 10;
        n += 1;
    }
    let mut i = 0;
    while i < n && i < out.len() {
        out[i] = tmp[n - 1 - i];
        i += 1;
    }
    i
}
