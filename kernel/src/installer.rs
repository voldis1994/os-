//! Destructive installer — writes RAM payload to chosen target disk.
//! Source is never an ATA index (USB final §2.2).

use crate::disk::{self, Backend};
use crate::exp_disk::{EXP_LBA, EXP_PAGES};
use crate::nxm_disk::NXM_FACTS_LBA;
use crate::payload;
use crate::serial_println;

pub const BOOT_CHAIN_SECTORS: u32 = payload::BOOT_CHAIN_SECTORS;
pub const DATA_LBA: u32 = 2048;
/// Dual NXMF slots (2 × 8 sectors).
const NXM_WIPE_SECTORS: u32 = 16;
const GPT_LBA: u64 = 1;
const GPT_BACKUP_LBA_FROM_END: u64 = 33; // protective region size heuristic

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GptStatus {
    MbrOnly,
    Gpt,
    IoError,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InstallError {
    BadIndex,
    NoPayload,
    TooSmall,
    GptRefused,
    GptIoError,
    IoError,
    VerifyFail,
    RemovableTarget,
}

pub fn list_disks_log(mut log: impl FnMut(&str)) {
    let disks = disk::disks();
    if disks.is_empty() {
        log("Disku nav (ATA/AHCI).");
        return;
    }
    for (i, d) in disks.iter().enumerate() {
        let mut line = [0u8; 78];
        let mut n = 0;
        line[n] = b'0' + (i as u8);
        n += 1;
        let tag: &[u8] = match d.backend {
            Backend::Ata => b":ATA ",
            Backend::Ahci => b":AHCI ",
        };
        line[n..n + tag.len()].copy_from_slice(tag);
        n += tag.len();
        if d.likely_removable {
            let u = b"USB? ";
            line[n..n + u.len()].copy_from_slice(u);
            n += u.len();
        } else {
            let u = b"INT  ";
            line[n..n + u.len()].copy_from_slice(u);
            n += u.len();
        }
        let model = core::str::from_utf8(&d.model).unwrap_or("DISK");
        let m = model.trim().as_bytes();
        let take = m.len().min(24);
        line[n..n + take].copy_from_slice(&m[..take]);
        n += take;
        let suffix = b" MiB=";
        line[n..n + suffix.len()].copy_from_slice(suffix);
        n += suffix.len();
        n += write_u64(&mut line[n..], disk::size_mib(d));
        if let Ok(s) = core::str::from_utf8(&line[..n]) {
            log(s);
        }
    }
    log("Izvelies IEKSEJO disku: !install N  tad  ERASE N");
    log("AVOTS ir RAM (USB/IMG) — to nevar izvelet.");
    log("BRIDINAJUMS: visi dati uz merka tiks dzesti.");
}

pub fn gpt_status(drive_idx: usize) -> GptStatus {
    let mut buf = [0u8; 512];
    if disk::read_sector(drive_idx, GPT_LBA, &mut buf).is_err() {
        return GptStatus::IoError;
    }
    if &buf[0..8] == b"EFI PART" {
        return GptStatus::Gpt;
    }
    // Protective MBR type 0xEE
    if disk::read_sector(drive_idx, 0, &mut buf).is_err() {
        return GptStatus::IoError;
    }
    for i in 0..4 {
        let off = 446 + i * 16;
        if buf[off + 4] == 0xEE {
            return GptStatus::Gpt;
        }
    }
    GptStatus::MbrOnly
}

/// Legacy helper — true only when GPT present (IO error ≠ GPT).
pub fn is_gpt(drive_idx: usize) -> bool {
    matches!(gpt_status(drive_idx), GptStatus::Gpt)
}

/// Install from RAM payload onto target disk index in unified inventory.
pub fn install(target: usize) -> Result<(), InstallError> {
    if !payload::ready() {
        return Err(InstallError::NoPayload);
    }
    let disks = disk::disks();
    let Some(tgt) = disks.get(target) else {
        return Err(InstallError::BadIndex);
    };
    if tgt.likely_removable {
        serial_println!("install: refusing likely-removable target {}", target);
        return Err(InstallError::RemovableTarget);
    }
    if tgt.sectors < (DATA_LBA as u64) + 8 {
        return Err(InstallError::TooSmall);
    }
    match gpt_status(target) {
        GptStatus::IoError => {
            serial_println!("install: GPT probe IO error");
            return Err(InstallError::GptIoError);
        }
        GptStatus::Gpt => {
            serial_println!("install: GPT target — need !install-gpt {}", target);
            return Err(InstallError::GptRefused);
        }
        GptStatus::MbrOnly => {}
    }

    serial_println!(
        "install: RAM payload -> disk {} ({} sectors)",
        target,
        BOOT_CHAIN_SECTORS
    );

    let mut buf = [0u8; 512];
    for lba in 0..BOOT_CHAIN_SECTORS {
        if lba == 0 || lba == BOOT_CHAIN_SECTORS / 2 || lba + 1 == BOOT_CHAIN_SECTORS {
            serial_println!("install: sector {}/{}", lba + 1, BOOT_CHAIN_SECTORS);
        }
        if !payload::read_sector(lba, &mut buf) {
            serial_println!("install: payload read fail lba={}", lba);
            return Err(InstallError::IoError);
        }
        if lba == 0 {
            buf[440] = b'N';
            buf[441] = b'I';
            buf[442] = b'X';
            buf[443] = b'N';
            for i in 446..510 {
                buf[i] = 0;
            }
            buf[446] = 0x00;
            buf[450] = 0xDA;
            let start = DATA_LBA;
            let size = ((tgt.sectors - start as u64).min(u32::MAX as u64)) as u32;
            buf[454..458].copy_from_slice(&start.to_le_bytes());
            buf[458..462].copy_from_slice(&size.to_le_bytes());
            buf[510] = 0x55;
            buf[511] = 0xAA;
        }
        disk::write_sector(target, lba as u64, &buf).map_err(|_| {
            serial_println!("install: write IO err lba={}", lba);
            InstallError::IoError
        })?;
    }
    serial_println!("install: flush boot chain");
    disk::flush(target).map_err(|_| {
        serial_println!("install: flush boot chain FAILED");
        InstallError::IoError
    })?;

    // Clean reinstall: wipe prior facts + experience journal before new install_id.
    wipe_prior_user_data(target)?;

    let install_id = new_install_id();
    let mut meta = [0u8; 512];
    meta[0..4].copy_from_slice(b"MNXN");
    meta[4..8].copy_from_slice(&1u32.to_le_bytes());
    meta[8..16].copy_from_slice(&install_id.to_le_bytes());
    serial_println!("install: MNXN install_id={:#x}", install_id);
    disk::write_sector(target, DATA_LBA as u64, &meta).map_err(|_| InstallError::IoError)?;
    disk::flush(target).map_err(|_| {
        serial_println!("install: flush MNXN FAILED");
        InstallError::IoError
    })?;

    // Full verify every boot-chain sector against payload (MBR excepted for signature patch)
    serial_println!("install: verify all {} sectors", BOOT_CHAIN_SECTORS);
    let mut expect = [0u8; 512];
    let mut got = [0u8; 512];
    for lba in 0..BOOT_CHAIN_SECTORS {
        if !payload::read_sector(lba, &mut expect) {
            return Err(InstallError::VerifyFail);
        }
        if lba == 0 {
            expect[440] = b'N';
            expect[441] = b'I';
            expect[442] = b'X';
            expect[443] = b'N';
            for i in 446..510 {
                expect[i] = 0;
            }
            expect[446] = 0x00;
            expect[450] = 0xDA;
            let start = DATA_LBA;
            let size = ((tgt.sectors - start as u64).min(u32::MAX as u64)) as u32;
            expect[454..458].copy_from_slice(&start.to_le_bytes());
            expect[458..462].copy_from_slice(&size.to_le_bytes());
            expect[510] = 0x55;
            expect[511] = 0xAA;
        }
        disk::read_sector(target, lba as u64, &mut got).map_err(|_| InstallError::VerifyFail)?;
        if got != expect {
            serial_println!("install: verify mismatch lba={}", lba);
            return Err(InstallError::VerifyFail);
        }
    }
    disk::read_sector(target, DATA_LBA as u64, &mut got).map_err(|_| InstallError::VerifyFail)?;
    if &got[0..4] != b"MNXN" {
        return Err(InstallError::VerifyFail);
    }
    if got[8..16] != install_id.to_le_bytes() {
        serial_println!("install: install_id verify mismatch");
        return Err(InstallError::VerifyFail);
    }
    // Confirm NXMF slots are empty after wipe.
    let mut probe = [0u8; 512];
    disk::read_sector(target, NXM_FACTS_LBA as u64, &mut probe)
        .map_err(|_| InstallError::VerifyFail)?;
    if &probe[0..4] == b"NXMF" {
        serial_println!("install: NXMF still present after wipe");
        return Err(InstallError::VerifyFail);
    }

    serial_println!("install: COMPLETE target={}", target);
    Ok(())
}

fn new_install_id() -> u64 {
    let lo: u32;
    let hi: u32;
    unsafe {
        core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nostack, nomem));
    }
    ((hi as u64) << 32) | (lo as u64) | 1
}

fn wipe_prior_user_data(target: usize) -> Result<(), InstallError> {
    let zero = [0u8; 512];
    serial_println!(
        "install: wipe NXMF LBA {}..{}",
        NXM_FACTS_LBA,
        NXM_FACTS_LBA + NXM_WIPE_SECTORS - 1
    );
    for i in 0..NXM_WIPE_SECTORS {
        disk::write_sector(target, (NXM_FACTS_LBA + i) as u64, &zero).map_err(|_| {
            serial_println!("install: NXMF wipe fail lba={}", NXM_FACTS_LBA + i);
            InstallError::IoError
        })?;
    }
    serial_println!(
        "install: wipe experience LBA {}..{} ({} sectors)",
        EXP_LBA,
        EXP_LBA as u64 + EXP_PAGES - 1,
        EXP_PAGES
    );
    for i in 0..EXP_PAGES {
        if i % 1024 == 0 {
            serial_println!("install: experience wipe {}/{}", i, EXP_PAGES);
        }
        disk::write_sector(target, EXP_LBA as u64 + i, &zero).map_err(|_| {
            serial_println!("install: experience wipe fail lba={}", EXP_LBA as u64 + i);
            InstallError::IoError
        })?;
    }
    disk::flush(target).map_err(|_| {
        serial_println!("install: flush after wipe FAILED");
        InstallError::IoError
    })?;
    Ok(())
}

/// GPT → MBR wipe then install (extra confirmation already done by console).
pub fn install_gpt_wipe(target: usize) -> Result<(), InstallError> {
    match gpt_status(target) {
        GptStatus::IoError => return Err(InstallError::GptIoError),
        GptStatus::MbrOnly => return install(target),
        GptStatus::Gpt => {}
    }
    let disks = disk::disks();
    let Some(tgt) = disks.get(target) else {
        return Err(InstallError::BadIndex);
    };
    serial_println!("install: wiping GPT structures on {}", target);
    let zero = [0u8; 512];
    // Clear protective MBR (incl. type 0xEE) first so a partial failure cannot
    // leave a hybrid that gpt_status still treats as GPT after header wipe.
    disk::write_sector(target, 0, &zero).map_err(|_| InstallError::IoError)?;
    // Primary GPT header LBA1 + entries — size from header when readable, else 33.
    let mut wipe_end = 34u64;
    let mut hdr = [0u8; 512];
    if disk::read_sector(target, 1, &mut hdr).is_ok() && &hdr[0..8] == b"EFI PART" {
        let entry_lba = u64::from_le_bytes(hdr[72..80].try_into().unwrap_or([0; 8]));
        let entry_count = u32::from_le_bytes(hdr[80..84].try_into().unwrap_or([0; 4])) as u64;
        let entry_size = u32::from_le_bytes(hdr[84..88].try_into().unwrap_or([0; 4])) as u64;
        if entry_lba >= 2 && entry_size > 0 && entry_count > 0 {
            let bytes = entry_count.saturating_mul(entry_size);
            let sectors = (bytes + 511) / 512;
            wipe_end = entry_lba.saturating_add(sectors).min(tgt.sectors);
        }
    }
    for lba in 1..wipe_end {
        disk::write_sector(target, lba, &zero).map_err(|_| InstallError::IoError)?;
    }
    if tgt.sectors > GPT_BACKUP_LBA_FROM_END + 2 {
        let start = tgt.sectors - GPT_BACKUP_LBA_FROM_END;
        for lba in start..tgt.sectors {
            disk::write_sector(target, lba, &zero).map_err(|_| InstallError::IoError)?;
        }
    }
    disk::flush(target).map_err(|_| InstallError::IoError)?;
    // Must now look like MBR-only (empty) before destructive install proceeds.
    match gpt_status(target) {
        GptStatus::Gpt => {
            serial_println!("install: GPT still present after wipe — abort");
            return Err(InstallError::GptRefused);
        }
        GptStatus::IoError => return Err(InstallError::GptIoError),
        GptStatus::MbrOnly => {}
    }
    install(target)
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
