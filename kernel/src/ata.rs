//! PIO ATA (primary + secondary) — identify / read / write for installer.
//! QEMU IDE and typical Legacy SATA-IDE mode. Not AHCI yet.

use crate::port::{inb, inw, outb, outw};
use crate::serial_println;

const PRIMARY_IO: u16 = 0x1F0;
const PRIMARY_CTRL: u16 = 0x3F6;
const SECONDARY_IO: u16 = 0x170;
const SECONDARY_CTRL: u16 = 0x376;

const REG_DATA: u16 = 0;
const REG_ERROR: u16 = 1;
const REG_SECCOUNT: u16 = 2;
const REG_LBA0: u16 = 3;
const REG_LBA1: u16 = 4;
const REG_LBA2: u16 = 5;
const REG_DRIVE: u16 = 6;
const REG_STATUS: u16 = 7;
const REG_COMMAND: u16 = 7;

const STATUS_ERR: u8 = 1 << 0;
const STATUS_DRQ: u8 = 1 << 3;
const STATUS_DF: u8 = 1 << 5;
const STATUS_BSY: u8 = 1 << 7;
const STATUS_RDY: u8 = 1 << 6;

const CMD_IDENTIFY: u8 = 0xEC;
const CMD_READ_PIO: u8 = 0x20;
const CMD_WRITE_PIO: u8 = 0x30;
const CMD_CACHE_FLUSH: u8 = 0xE7;

#[derive(Clone, Copy)]
pub struct AtaDrive {
    pub present: bool,
    pub io_base: u16,
    pub ctrl: u16,
    pub slave: bool,
    pub sectors: u64,
    pub model: [u8; 40],
}

impl AtaDrive {
    pub const fn empty() -> Self {
        Self {
            present: false,
            io_base: 0,
            ctrl: 0,
            slave: false,
            sectors: 0,
            model: [0; 40],
        }
    }

    pub fn size_mib(&self) -> u64 {
        self.sectors / 2048 // 512-byte sectors
    }
}

static mut DRIVES: [AtaDrive; 4] = [AtaDrive::empty(); 4];
static mut DRIVE_COUNT: usize = 0;

pub fn drives() -> &'static [AtaDrive] {
    unsafe { &DRIVES[..DRIVE_COUNT] }
}

pub fn init() {
    unsafe {
        DRIVE_COUNT = 0;
        probe(PRIMARY_IO, PRIMARY_CTRL, false);
        probe(PRIMARY_IO, PRIMARY_CTRL, true);
        probe(SECONDARY_IO, SECONDARY_CTRL, false);
        probe(SECONDARY_IO, SECONDARY_CTRL, true);
        serial_println!("K06 storage: {} ATA drive(s)", DRIVE_COUNT);
    }
    // PIO smoke: confirm LBA0 readable on each drive before console/experience.
    for i in 0..drives().len() {
        let mut b = [0u8; 512];
        match read_sector(i, 0, &mut b) {
            Ok(()) => serial_println!(
                "K06d ata{} LBA0 ok AA55={:02x}{:02x}",
                i,
                b[510],
                b[511]
            ),
            Err(()) => serial_println!("K06d ata{} LBA0 FAIL", i),
        }
    }
}

unsafe fn probe(io: u16, ctrl: u16, slave: bool) {
    if DRIVE_COUNT >= 4 {
        return;
    }
    // Soft reset channel once per master probe
    if !slave {
        outb(ctrl, 0x04);
        delay();
        outb(ctrl, 0x00);
        delay();
    }

    select(io, slave);
    delay();
    outb(io + REG_SECCOUNT, 0);
    outb(io + REG_LBA0, 0);
    outb(io + REG_LBA1, 0);
    outb(io + REG_LBA2, 0);
    outb(io + REG_COMMAND, CMD_IDENTIFY);
    delay();

    let mut st = inb(io + REG_STATUS);
    if st == 0 {
        return;
    }
    // Wait BSY clear
    let mut spins = 0u32;
    while st & STATUS_BSY != 0 {
        spins += 1;
        if spins > 1_000_000 {
            return;
        }
        st = inb(io + REG_STATUS);
    }
    // ATAPI check
    let lba1 = inb(io + REG_LBA1);
    let lba2 = inb(io + REG_LBA2);
    if lba1 != 0 || lba2 != 0 {
        return; // not ATA disk
    }
    spins = 0;
    loop {
        st = inb(io + REG_STATUS);
        if st & STATUS_ERR != 0 {
            return;
        }
        if st & STATUS_DRQ != 0 {
            break;
        }
        spins += 1;
        if spins > 1_000_000 {
            return;
        }
    }

    let mut id = [0u16; 256];
    for w in id.iter_mut() {
        *w = inw(io + REG_DATA);
    }

    let mut drive = AtaDrive {
        present: true,
        io_base: io,
        ctrl,
        slave,
        sectors: 0,
        model: [0; 40],
    };

    // LBA48 sector count at words 100-103 if non-zero, else LBA28 at 60-61
    let lba48 = (id[100] as u64)
        | ((id[101] as u64) << 16)
        | ((id[102] as u64) << 32)
        | ((id[103] as u64) << 48);
    let lba28 = (id[60] as u64) | ((id[61] as u64) << 16);
    drive.sectors = if lba48 != 0 { lba48 } else { lba28 };

    // Model string words 27..46, byte-swapped
    let mut mi = 0;
    for wi in 27..47 {
        let w = id[wi];
        if mi < 40 {
            drive.model[mi] = (w >> 8) as u8;
            mi += 1;
        }
        if mi < 40 {
            drive.model[mi] = (w & 0xFF) as u8;
            mi += 1;
        }
    }
    // trim
    for b in drive.model.iter_mut() {
        if *b == 0 {
            *b = b' ';
        }
    }

    DRIVES[DRIVE_COUNT] = drive;
    DRIVE_COUNT += 1;
}

unsafe fn select(io: u16, slave: bool) {
    let val = if slave { 0xB0 } else { 0xA0 };
    outb(io + REG_DRIVE, val);
    delay();
}

unsafe fn delay() {
    for _ in 0..4 {
        let _ = inb(0x80);
    }
}

fn wait_ready(io: u16) -> Result<(), ()> {
    unsafe {
        for _ in 0..2_000_000u32 {
            let st = inb(io + REG_STATUS);
            // Prefer BSY clear; RDY is not always set on all QEMU IDE paths after IDENTIFY.
            if st & STATUS_BSY == 0 {
                if st & STATUS_ERR != 0 {
                    let _ = inb(io + REG_ERROR);
                    return Err(());
                }
                return Ok(());
            }
        }
    }
    Err(())
}

fn wait_drq(io: u16) -> Result<(), ()> {
    unsafe {
        for _ in 0..2_000_000u32 {
            let st = inb(io + REG_STATUS);
            if st & STATUS_ERR != 0 || st & STATUS_DF != 0 {
                return Err(());
            }
            if st & STATUS_BSY == 0 && st & STATUS_DRQ != 0 {
                return Ok(());
            }
        }
    }
    Err(())
}

/// Read one 512-byte sector (LBA28).
pub fn read_sector(drive_idx: usize, lba: u32, buf: &mut [u8; 512]) -> Result<(), ()> {
    let d = drives().get(drive_idx).ok_or(())?;
    if !d.present || (lba as u64) >= d.sectors {
        return Err(());
    }
    unsafe {
        wait_ready(d.io_base)?;
        select_lba(d, lba);
        outb(d.io_base + REG_SECCOUNT, 1);
        outb(d.io_base + REG_COMMAND, CMD_READ_PIO);
        wait_drq(d.io_base)?;
        for i in 0..256 {
            let w = inw(d.io_base + REG_DATA);
            buf[i * 2] = (w & 0xFF) as u8;
            buf[i * 2 + 1] = (w >> 8) as u8;
        }
        // wait BSY clear
        for _ in 0..100_000u32 {
            if inb(d.io_base + REG_STATUS) & STATUS_BSY == 0 {
                break;
            }
        }
    }
    Ok(())
}

/// Write one 512-byte sector (LBA28).
pub fn write_sector(drive_idx: usize, lba: u32, buf: &[u8; 512]) -> Result<(), ()> {
    let d = drives().get(drive_idx).ok_or(())?;
    if !d.present || (lba as u64) >= d.sectors {
        return Err(());
    }
    unsafe {
        wait_ready(d.io_base)?;
        select_lba(d, lba);
        outb(d.io_base + REG_SECCOUNT, 1);
        outb(d.io_base + REG_COMMAND, CMD_WRITE_PIO);
        wait_drq(d.io_base)?;
        for i in 0..256 {
            let w = buf[i * 2] as u16 | ((buf[i * 2 + 1] as u16) << 8);
            outw(d.io_base + REG_DATA, w);
        }
        // Wait for write to complete (BSY clear). Caller may flush once at end.
        wait_ready(d.io_base)?;
        let st = inb(d.io_base + REG_STATUS);
        if st & STATUS_ERR != 0 {
            let _ = inb(d.io_base + REG_ERROR);
            return Err(());
        }
    }
    Ok(())
}

/// Flush write cache on a drive (call after a batch of writes).
pub fn flush(drive_idx: usize) -> Result<(), ()> {
    let d = drives().get(drive_idx).ok_or(())?;
    if !d.present {
        return Err(());
    }
    unsafe {
        wait_ready(d.io_base)?;
        select(d.io_base, d.slave);
        outb(d.io_base + REG_COMMAND, CMD_CACHE_FLUSH);
        wait_ready(d.io_base)?;
        let st = inb(d.io_base + REG_STATUS);
        if st & STATUS_ERR != 0 {
            let _ = inb(d.io_base + REG_ERROR);
            return Err(());
        }
    }
    Ok(())
}

unsafe fn select_lba(d: &AtaDrive, lba: u32) {
    let drive_bits = if d.slave { 0xF0 } else { 0xE0 };
    outb(
        d.io_base + REG_DRIVE,
        drive_bits | (((lba >> 24) & 0x0F) as u8),
    );
    delay();
    outb(d.io_base + REG_SECCOUNT, 1);
    outb(d.io_base + REG_LBA0, (lba & 0xFF) as u8);
    outb(d.io_base + REG_LBA1, ((lba >> 8) & 0xFF) as u8);
    outb(d.io_base + REG_LBA2, ((lba >> 16) & 0xFF) as u8);
}
