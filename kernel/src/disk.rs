//! Unified disk inventory: ATA PIO + AHCI. Marks likely USB vs internal heuristically.
//! All writes go through `persist::allow_disk_write` (Live no-write / install grant).

use crate::ahci;
use crate::ata;
use crate::persist;
use crate::serial_println;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Ata,
    Ahci,
}

#[derive(Clone, Copy)]
pub struct Disk {
    pub backend: Backend,
    pub index: usize,
    pub sectors: u64,
    pub model: [u8; 40],
    /// Heuristic: removable/USB-like (small or USB model string).
    pub likely_removable: bool,
}

static mut DISKS: [Disk; 8] = [Disk {
    backend: Backend::Ata,
    index: 0,
    sectors: 0,
    model: [0; 40],
    likely_removable: false,
}; 8];
static mut COUNT: usize = 0;

pub fn disks() -> &'static [Disk] {
    unsafe { &DISKS[..COUNT] }
}

pub fn init() {
    ata::init();
    ahci::init();
    unsafe {
        COUNT = 0;
    }
    for (i, d) in ata::drives().iter().enumerate() {
        push(Backend::Ata, i, d.sectors, d.model);
    }
    for (i, d) in ahci::drives().iter().enumerate() {
        push(Backend::Ahci, i, d.sectors, d.model);
    }
    serial_println!("K06c unified disks={}", unsafe { COUNT });
}

fn push(backend: Backend, index: usize, sectors: u64, model: [u8; 40]) {
    unsafe {
        if COUNT >= DISKS.len() {
            return;
        }
        let m = core::str::from_utf8(&model).unwrap_or("");
        let lower_usb = m.to_ascii_lowercase();
        let likely_removable = lower_usb.contains("usb")
            || lower_usb.contains("qemu usb")
            || lower_usb.contains("floppy")
            || (sectors > 0 && sectors < 64 * 1024 * 2); // <64MiB often USB stick image
        DISKS[COUNT] = Disk {
            backend,
            index,
            sectors,
            model,
            likely_removable,
        };
        COUNT += 1;
    }
}

pub fn size_mib(d: &Disk) -> u64 {
    d.sectors / 2048
}

pub fn read_sector(disk: usize, lba: u64, buf: &mut [u8; 512]) -> Result<(), ()> {
    let d = disks().get(disk).ok_or(())?;
    match d.backend {
        Backend::Ata => ata::read_sector(d.index, lba as u32, buf),
        Backend::Ahci => ahci::read_sector(d.index, lba, buf),
    }
}

pub fn write_sector(disk: usize, lba: u64, buf: &[u8; 512]) -> Result<(), ()> {
    if !persist::allow_disk_write(disk, lba) {
        serial_println!("K06c REFUSE write disk={} lba={}", disk, lba);
        return Err(());
    }
    let d = disks().get(disk).ok_or(())?;
    match d.backend {
        Backend::Ata => ata::write_sector(d.index, lba as u32, buf),
        Backend::Ahci => ahci::write_sector(d.index, lba, buf),
    }
}

pub fn flush(disk: usize) -> Result<(), ()> {
    let d = disks().get(disk).ok_or(())?;
    match d.backend {
        Backend::Ata => ata::flush(d.index),
        Backend::Ahci => ahci::flush(d.index),
    }
}
