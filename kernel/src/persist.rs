//! Unified disk write policy.
//! Live USB / install media: RAM only — never attempt fact/experience disk writes.
//! Installed NEURO-X data partition: writes only on the verified boot-medium disk.
//!
//! Boot medium role comes from BootInfo (stage2 INT13 probe of the firmware disk).
//! Finding NIXN+MNXN on *another* disk must never flip Live → Installed.

use crate::boot_info::BootInfo;
use crate::disk;
use crate::installer::DATA_LBA;
use crate::serial_println;

/// BootInfo.flags / boot_mode bit0: firmware boot disk is NIXN+MNXN.
pub const BOOT_FLAG_INSTALLED: u16 = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BootMode {
    /// USB / IMG live — diagnostics + install only.
    Live,
    /// Booted from installed NIXN+MNXN disk.
    Installed,
}

static mut MODE: BootMode = BootMode::Live;
static mut DATA_DISK: Option<usize> = None;
static mut INSTALL_TARGET: Option<usize> = None;
static mut INSTALL_ID: u64 = 0;
static mut WRITE_REFUSED: u64 = 0;
static mut WRITE_ALLOWED: u64 = 0;

pub fn mode() -> BootMode {
    unsafe { MODE }
}

pub fn is_live() -> bool {
    matches!(mode(), BootMode::Live)
}

pub fn data_disk() -> Option<usize> {
    unsafe { DATA_DISK }
}

pub fn install_id() -> u64 {
    unsafe { INSTALL_ID }
}

/// Temporary write grant for the active install target only.
pub fn begin_install(target: usize) {
    unsafe { INSTALL_TARGET = Some(target) };
}

pub fn end_install() {
    unsafe { INSTALL_TARGET = None };
}

pub fn install_target() -> Option<usize> {
    unsafe { INSTALL_TARGET }
}

/// True only for confirmed NEURO-X data-partition persistence (not Live, not bare disks).
pub fn allow_persist() -> bool {
    matches!(mode(), BootMode::Installed) && unsafe { DATA_DISK.is_some() }
}

/// Lowest-layer write gate used by `disk::write_sector`.
/// Live: only the one-shot install grant. Installed: only the matched data disk.
pub fn allow_disk_write(disk_idx: usize, _lba: u64) -> bool {
    if let Some(t) = unsafe { INSTALL_TARGET } {
        if t == disk_idx {
            unsafe { WRITE_ALLOWED = WRITE_ALLOWED.wrapping_add(1) };
            return true;
        }
    }
    if matches!(unsafe { MODE }, BootMode::Installed) {
        if let Some(d) = unsafe { DATA_DISK } {
            if d == disk_idx {
                unsafe { WRITE_ALLOWED = WRITE_ALLOWED.wrapping_add(1) };
                return true;
            }
        }
    }
    unsafe { WRITE_REFUSED = WRITE_REFUSED.wrapping_add(1) };
    false
}

pub fn write_refused_count() -> u64 {
    unsafe { WRITE_REFUSED }
}

/// Resolve Live vs Installed from BootInfo, then bind DATA_DISK only when Installed.
pub fn init(bi: &BootInfo) {
    unsafe {
        MODE = BootMode::Live;
        DATA_DISK = None;
        INSTALL_ID = 0;
    }

    let firmware_says_installed =
        (bi.flags & BOOT_FLAG_INSTALLED) != 0 || bi.boot_mode == 1;

    if !firmware_says_installed {
        serial_println!("K10p persist LIVE (boot medium is install/USB media)");
        return;
    }

    // Installed path: bind exactly one verified NIXN+MNXN disk.
    // Prefer a single match; ambiguous clones → Live (read-only, no foreign store).
    let disks = disk::disks();
    let mut buf = [0u8; 512];
    let mut matches: [(usize, u64); 4] = [(0, 0); 4];
    let mut nmatch = 0usize;

    for (i, d) in disks.iter().enumerate() {
        if d.sectors < (DATA_LBA as u64) + 8 {
            continue;
        }
        if disk::read_sector(i, 0, &mut buf).is_err() {
            continue;
        }
        if &buf[440..444] != b"NIXN" || buf[510] != 0x55 || buf[511] != 0xAA {
            continue;
        }
        if buf[450] != 0xDA {
            continue;
        }
        let start = u32::from_le_bytes([buf[454], buf[455], buf[456], buf[457]]);
        if start != DATA_LBA {
            continue;
        }
        if disk::read_sector(i, DATA_LBA as u64, &mut buf).is_err() {
            continue;
        }
        if &buf[0..4] != b"MNXN" {
            continue;
        }
        let iid = u64::from_le_bytes([
            buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15],
        ]);
        if nmatch < matches.len() {
            matches[nmatch] = (i, iid);
            nmatch += 1;
        }
    }

    if nmatch == 1 {
        let (idx, iid) = matches[0];
        unsafe {
            MODE = BootMode::Installed;
            DATA_DISK = Some(idx);
            INSTALL_ID = iid;
        }
        serial_println!(
            "K10p persist INSTALLED disk={} install_id={:#x} MNXN ok",
            idx,
            iid
        );
        return;
    }

    if nmatch == 0 {
        // Firmware thought installed but we cannot map a unified disk — stay Live.
        serial_println!("K10p persist LIVE (Installed flag but no MNXN disk mapped)");
    } else {
        serial_println!(
            "K10p persist LIVE (ambiguous {} NIXN+MNXN disks — read only)",
            nmatch
        );
    }
}

pub fn refuse_write(what: &str) {
    serial_println!("K10p REFUSE write {} (live or no data disk)", what);
}
