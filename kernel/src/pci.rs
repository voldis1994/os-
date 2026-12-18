//! PCI config space probe (type-1). Known-device BAR/command writes only (e1000).

use crate::port::{inl, outl};
use crate::serial_println;

const CONFIG_ADDR: u16 = 0xCF8;
const CONFIG_DATA: u16 = 0xCFC;

fn cfg_addr(bus: u8, dev: u8, func: u8, offset: u8) -> u32 {
    0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC)
}

pub fn read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 {
    unsafe {
        outl(CONFIG_ADDR, cfg_addr(bus, dev, func, offset));
        inl(CONFIG_DATA)
    }
}

pub fn write32(bus: u8, dev: u8, func: u8, offset: u8, val: u32) {
    unsafe {
        outl(CONFIG_ADDR, cfg_addr(bus, dev, func, offset));
        outl(CONFIG_DATA, val);
    }
}

pub fn read16(bus: u8, dev: u8, func: u8, offset: u8) -> u16 {
    let v = read32(bus, dev, func, offset & 0xFC);
    ((v >> ((offset & 2) * 8)) & 0xFFFF) as u16
}

pub fn write16(bus: u8, dev: u8, func: u8, offset: u8, val: u16) {
    let aligned = offset & 0xFC;
    let shift = (offset & 2) * 8;
    let mut v = read32(bus, dev, func, aligned);
    v = (v & !(0xFFFF << shift)) | ((val as u32) << shift);
    write32(bus, dev, func, aligned, v);
}

#[derive(Clone, Copy)]
pub struct PciDev {
    pub bus: u8,
    pub dev: u8,
    pub func: u8,
    pub vendor: u16,
    pub device: u16,
    pub class: u8,
    pub subclass: u8,
}

impl PciDev {
    /// BAR0 MMIO base (memory BAR, type bits cleared). None if I/O BAR or empty.
    pub fn bar0_mmio(&self) -> Option<u32> {
        let bar = read32(self.bus, self.dev, self.func, 0x10);
        if bar == 0 || bar == 0xFFFF_FFFF {
            return None;
        }
        if bar & 1 != 0 {
            return None;
        }
        Some(bar & !0xF)
    }

    /// Enable Memory Space + Bus Master in the PCI command register.
    pub fn enable_bus_master_mmio(&self) {
        let mut cmd = read16(self.bus, self.dev, self.func, 0x04);
        cmd |= 1 << 1 | 1 << 2; // MEM | BusMaster
        write16(self.bus, self.dev, self.func, 0x04, cmd);
    }
}

static mut FOUND: [PciDev; 32] = [PciDev {
    bus: 0,
    dev: 0,
    func: 0,
    vendor: 0xFFFF,
    device: 0xFFFF,
    class: 0,
    subclass: 0,
}; 32];
static mut COUNT: usize = 0;

pub fn devices() -> &'static [PciDev] {
    unsafe { &FOUND[..COUNT] }
}

pub fn init() {
    unsafe {
        COUNT = 0;
    }
    for bus in 0u8..=0 {
        for dev in 0u8..32 {
            for func in 0u8..8 {
                let vendor = read16(bus, dev, func, 0x00);
                if vendor == 0xFFFF {
                    if func == 0 {
                        break;
                    }
                    continue;
                }
                let device = read16(bus, dev, func, 0x02);
                let classreg = read32(bus, dev, func, 0x08);
                let class = ((classreg >> 24) & 0xFF) as u8;
                let subclass = ((classreg >> 16) & 0xFF) as u8;
                unsafe {
                    if COUNT < FOUND.len() {
                        FOUND[COUNT] = PciDev {
                            bus,
                            dev,
                            func,
                            vendor,
                            device,
                            class,
                            subclass,
                        };
                        COUNT += 1;
                    }
                }
                // single-function fast path
                if func == 0 {
                    let header = (read32(bus, dev, func, 0x0C) >> 16) as u8;
                    if header & 0x80 == 0 {
                        break;
                    }
                }
            }
        }
    }
    serial_println!("K08 PCI devices={}", unsafe { COUNT });
    for d in devices() {
        serial_println!(
            "  pci {:02x}:{:02x}.{} vend={:04x} dev={:04x} class={:02x}:{:02x}",
            d.bus,
            d.dev,
            d.func,
            d.vendor,
            d.device,
            d.class,
            d.subclass
        );
    }
}

/// Look for Intel e1000 (82540EM / QEMU 8086:100e).
pub fn find_e1000() -> Option<PciDev> {
    for &d in devices() {
        if d.vendor == 0x8086 && d.device == 0x100E {
            return Some(d);
        }
    }
    None
}

/// Look for virtio-net (1af4:1000 or transitional 1af4:1041) or e1000 (8086:100e).
pub fn find_nic() -> Option<PciDev> {
    if let Some(d) = find_e1000() {
        return Some(d);
    }
    for &d in devices() {
        if d.vendor == 0x1AF4 && (d.device == 0x1000 || d.device == 0x1041) {
            return Some(d);
        }
        // network class 02:00
        if d.class == 0x02 && d.subclass == 0x00 {
            return Some(d);
        }
    }
    None
}
