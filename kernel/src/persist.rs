//! Unified disk write policy.
//! Live USB / install media: RAM only — never attempt fact/experience disk writes.
//! Installed NEURO-X data partition: writes only inside verified MNXN bounds.

use crate::disk;
use crate::installer::DATA_LBA;
use crate::serial_println;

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

pub fn mode() -> BootMode {
    unsafe { MODE }
}

pub fn is_live() -> bool {
    matches!(mode(), BootMode::Live)
}

pub fn data_disk() -> Option<usize> {
    unsafe { DATA_DISK }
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

/// Probe unified disks for NIXN boot signature + MNXN data meta.
/// Does not use BIOS disk index heuristics as identity proof.
pub fn init() {
    unsafe {
        MODE = BootMode::Live;
        DATA_DISK = None;
    }
    let disks = disk::disks();
    let mut buf = [0u8; 512];
    for (i, d) in disks.iter().enumerate() {
        if d.likely_removable {
            continue;
        }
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
        unsafe {
            MODE = BootMode::Installed;
            DATA_DISK = Some(i);
        }
        serial_println!("K10p persist INSTALLED disk={} MNXN ok", i);
        return;
    }
    serial_println!("K10p persist LIVE (no verified NIXN+MNXN data disk)");
}

pub fn refuse_write(what: &str) {
    serial_println!("K10p REFUSE write {} (live or no data disk)", what);
}
