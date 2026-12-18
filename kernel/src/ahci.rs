//! Minimal AHCI (SATA) — IDENTIFY + READ/WRITE PIO via HBA for QEMU/VAIO ICH.
//! Not a full DMA stack; uses one command slot per port.

use crate::pci::{self, PciDev};
use crate::serial_println;
use core::ptr::{read_volatile, write_volatile};

const HBA_GHC: usize = 0x04;
const HBA_PI: usize = 0x0C;
const HBA_PORT_STRIDE: usize = 0x80;
const HBA_PORT0: usize = 0x100;

const PX_CLB: usize = 0x00;
const PX_FB: usize = 0x08;
const PX_IS: usize = 0x10;
const PX_IE: usize = 0x14;
const PX_CMD: usize = 0x18;
const PX_TFD: usize = 0x20;
const PX_SIG: usize = 0x24;
const PX_SSTS: usize = 0x28;
const PX_SCTL: usize = 0x2C;
const PX_SERR: usize = 0x30;
const PX_CI: usize = 0x38;

const CMD_ST: u32 = 1;
const CMD_FRE: u32 = 1 << 4;
const CMD_FR: u32 = 1 << 14;
const CMD_CR: u32 = 1 << 15;

const SATA_SIG_ATA: u32 = 0x0000_0101;

#[derive(Clone, Copy)]
pub struct AhciDrive {
    pub present: bool,
    pub port: u8,
    pub sectors: u64,
    pub model: [u8; 40],
}

impl AhciDrive {
    pub const fn empty() -> Self {
        Self {
            present: false,
            port: 0,
            sectors: 0,
            model: [0; 40],
        }
    }
    pub fn size_mib(&self) -> u64 {
        self.sectors / 2048
    }
}

// Command list / tables / FIS in static low identity-mapped RAM
#[repr(C, align(1024))]
struct PortMem {
    cl: [u8; 1024],
    ft: [u8; 256],
    ct: [u8; 256],
}

static mut PORT_MEM: [PortMem; 4] = [
    PortMem {
        cl: [0; 1024],
        ft: [0; 256],
        ct: [0; 256],
    },
    PortMem {
        cl: [0; 1024],
        ft: [0; 256],
        ct: [0; 256],
    },
    PortMem {
        cl: [0; 1024],
        ft: [0; 256],
        ct: [0; 256],
    },
    PortMem {
        cl: [0; 1024],
        ft: [0; 256],
        ct: [0; 256],
    },
];

static mut DRIVES: [AhciDrive; 4] = [AhciDrive::empty(); 4];
static mut DRIVE_COUNT: usize = 0;
static mut ABAR: usize = 0;

fn r32(base: usize, off: usize) -> u32 {
    unsafe { read_volatile((base + off) as *const u32) }
}
fn w32(base: usize, off: usize, v: u32) {
    unsafe { write_volatile((base + off) as *mut u32, v) }
}

pub fn drives() -> &'static [AhciDrive] {
    unsafe { &DRIVES[..DRIVE_COUNT] }
}

pub fn find_ahci() -> Option<PciDev> {
    for d in pci::devices() {
        if d.class == 0x01 && d.subclass == 0x06 {
            return Some(*d);
        }
    }
    None
}

pub fn init() {
    unsafe {
        DRIVE_COUNT = 0;
        ABAR = 0;
    }
    let Some(dev) = find_ahci() else {
        serial_println!("K06b AHCI none");
        return;
    };
    // BAR5 = ABAR
    let bar5 = pci::read32(dev.bus, dev.dev, dev.func, 0x24);
    if bar5 == 0 || bar5 == 0xFFFF_FFFF || bar5 & 1 != 0 {
        serial_println!("K06b AHCI bad BAR5");
        return;
    }
    let abar = (bar5 & !0xF) as usize;
    dev.enable_bus_master_mmio();
    // also enable MEM already in enable_bus_master_mmio
    unsafe {
        ABAR = abar;
    }
    // GHC.AE
    let mut ghc = r32(abar, HBA_GHC);
    ghc |= 1 << 31;
    w32(abar, HBA_GHC, ghc);

    let pi = r32(abar, HBA_PI);
    serial_println!("K06b AHCI ABAR={:#x} PI={:#x}", abar, pi);
    let mut slot = 0usize;
    for p in 0..32u8 {
        if pi & (1 << p) == 0 {
            continue;
        }
        if slot >= 4 {
            break;
        }
        if probe_port(abar, p, slot) {
            slot += 1;
        }
    }
    serial_println!("K06b AHCI drives={}", unsafe { DRIVE_COUNT });
}

fn port_base(abar: usize, port: u8) -> usize {
    abar + HBA_PORT0 + (port as usize) * HBA_PORT_STRIDE
}

fn stop_cmd(pb: usize) {
    let mut cmd = r32(pb, PX_CMD);
    cmd &= !CMD_ST;
    cmd &= !CMD_FRE;
    w32(pb, PX_CMD, cmd);
    for _ in 0..1_000_000 {
        let c = r32(pb, PX_CMD);
        if c & (CMD_FR | CMD_CR) == 0 {
            break;
        }
    }
}

fn start_cmd(pb: usize) {
    for _ in 0..1_000_000 {
        if r32(pb, PX_CMD) & CMD_CR == 0 {
            break;
        }
    }
    let mut cmd = r32(pb, PX_CMD);
    cmd |= CMD_FRE;
    w32(pb, PX_CMD, cmd);
    cmd |= CMD_ST;
    w32(pb, PX_CMD, cmd);
}

fn probe_port(abar: usize, port: u8, slot: usize) -> bool {
    let pb = port_base(abar, port);
    let ssts = r32(pb, PX_SSTS);
    let det = ssts & 0xF;
    if det != 3 {
        return false;
    }
    let sig = r32(pb, PX_SIG);
    if sig != SATA_SIG_ATA {
        return false;
    }
    stop_cmd(pb);
    let mem = unsafe { &mut PORT_MEM[slot] };
    let cl_phys = mem.cl.as_ptr() as u64;
    let ft_phys = mem.ft.as_ptr() as u64;
    let ct_phys = mem.ct.as_ptr() as u64;
    w32(pb, PX_CLB, cl_phys as u32);
    w32(pb, PX_CLB + 4, (cl_phys >> 32) as u32);
    w32(pb, PX_FB, ft_phys as u32);
    w32(pb, PX_FB + 4, (ft_phys >> 32) as u32);
    // clear IS/SERR
    w32(pb, PX_SERR, 0xFFFF_FFFF);
    w32(pb, PX_IS, 0xFFFF_FFFF);
    start_cmd(pb);

    let mut id = [0u16; 256];
    if !identify(slot, port, &mut id) {
        return false;
    }
    let lba48 = (id[100] as u64)
        | ((id[101] as u64) << 16)
        | ((id[102] as u64) << 32)
        | ((id[103] as u64) << 48);
    let lba28 = (id[60] as u64) | ((id[61] as u64) << 16);
    let sectors = if lba48 != 0 { lba48 } else { lba28 };
    let mut model = [b' '; 40];
    let mut mi = 0;
    for wi in 27..47 {
        let w = id[wi];
        if mi < 40 {
            model[mi] = (w >> 8) as u8;
            mi += 1;
        }
        if mi < 40 {
            model[mi] = (w & 0xFF) as u8;
            mi += 1;
        }
    }
    unsafe {
        DRIVES[DRIVE_COUNT] = AhciDrive {
            present: true,
            port,
            sectors,
            model,
        };
        DRIVE_COUNT += 1;
    }
    let _ = ct_phys;
    true
}

fn wait_tfd(pb: usize) -> bool {
    for _ in 0..2_000_000u32 {
        let tfd = r32(pb, PX_TFD);
        if tfd & 0x88 == 0 {
            return true;
        }
    }
    false
}

fn identify(slot: usize, port: u8, out: &mut [u16; 256]) -> bool {
    let mut buf = [0u8; 512];
    if !ata_cmd(slot, port, 0, 0xEC, false, &mut buf) {
        return false;
    }
    for i in 0..256 {
        out[i] = buf[i * 2] as u16 | ((buf[i * 2 + 1] as u16) << 8);
    }
    true
}

/// ATA command via AHCI: cmd 0x25 READ DMA EXT / 0x35 WRITE DMA EXT / 0xEC IDENTIFY
fn ata_cmd(slot: usize, port: u8, lba: u64, cmd: u8, write: bool, buf: &mut [u8; 512]) -> bool {
    let abar = unsafe { ABAR };
    if abar == 0 {
        return false;
    }
    let pb = port_base(abar, port);
    if !wait_tfd(pb) {
        return false;
    }
    let mem = unsafe { &mut PORT_MEM[slot] };
    mem.cl = [0; 1024];
    mem.ct = [0; 256];
    let ct_phys = mem.ct.as_ptr() as u64;
    // Command header
    let prdtl: u32 = 1;
    let cfl: u32 = 5; // FIS length in dwords
    let wbit: u32 = if write { 1 << 6 } else { 0 };
    let flags = cfl | wbit | (prdtl << 16);
    mem.cl[0..4].copy_from_slice(&flags.to_le_bytes());
    mem.cl[8..12].copy_from_slice(&(ct_phys as u32).to_le_bytes());
    mem.cl[12..16].copy_from_slice(&((ct_phys >> 32) as u32).to_le_bytes());

    // Command FIS
    let cfis = &mut mem.ct[0..64];
    cfis.fill(0);
    cfis[0] = 0x27; // H2D
    cfis[1] = 1 << 7; // command
    cfis[2] = cmd;
    if cmd == 0xEC {
        // identify
    } else {
        cfis[4] = (lba & 0xFF) as u8;
        cfis[5] = ((lba >> 8) & 0xFF) as u8;
        cfis[6] = ((lba >> 16) & 0xFF) as u8;
        cfis[7] = 1 << 6; // LBA
        cfis[8] = ((lba >> 24) & 0xFF) as u8;
        cfis[9] = ((lba >> 32) & 0xFF) as u8;
        cfis[10] = ((lba >> 40) & 0xFF) as u8;
        cfis[12] = 1; // count low
        cfis[13] = 0;
    }

    // PRDT
    let buf_phys = buf.as_mut_ptr() as u64;
    let prdt = &mut mem.ct[0x80..0x80 + 16];
    prdt[0..4].copy_from_slice(&(buf_phys as u32).to_le_bytes());
    prdt[4..8].copy_from_slice(&((buf_phys >> 32) as u32).to_le_bytes());
    prdt[12..16].copy_from_slice(&(512u32 - 1).to_le_bytes());

    w32(pb, PX_IS, 0xFFFF_FFFF);
    w32(pb, PX_CI, 1); // slot 0
    for _ in 0..5_000_000u32 {
        if r32(pb, PX_CI) & 1 == 0 {
            let is = r32(pb, PX_IS);
            if is & (1 << 30) != 0 {
                return false;
            }
            return true;
        }
        let tfd = r32(pb, PX_TFD);
        if tfd & 1 != 0 {
            return false;
        }
    }
    false
}

fn slot_for_port(port: u8) -> Option<usize> {
    let drives = drives();
    for (i, d) in drives.iter().enumerate() {
        if d.port == port {
            return Some(i);
        }
    }
    None
}

pub fn read_sector(drive_idx: usize, lba: u64, buf: &mut [u8; 512]) -> Result<(), ()> {
    let d = drives().get(drive_idx).ok_or(())?;
    if !d.present || lba >= d.sectors {
        return Err(());
    }
    let slot = slot_for_port(d.port).ok_or(())?;
    if ata_cmd(slot, d.port, lba, 0x25, false, buf) {
        Ok(())
    } else {
        Err(())
    }
}

pub fn write_sector(drive_idx: usize, lba: u64, buf: &[u8; 512]) -> Result<(), ()> {
    let d = drives().get(drive_idx).ok_or(())?;
    if !d.present || lba >= d.sectors {
        return Err(());
    }
    let slot = slot_for_port(d.port).ok_or(())?;
    let mut tmp = *buf;
    if ata_cmd(slot, d.port, lba, 0x35, true, &mut tmp) {
        Ok(())
    } else {
        Err(())
    }
}

pub fn flush(drive_idx: usize) -> Result<(), ()> {
    let d = drives().get(drive_idx).ok_or(())?;
    let slot = slot_for_port(d.port).ok_or(())?;
    let mut buf = [0u8; 512];
    if ata_cmd(slot, d.port, 0, 0xE7, false, &mut buf) {
        Ok(())
    } else {
        // flush optional
        Ok(())
    }
}
