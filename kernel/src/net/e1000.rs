//! Minimal Intel 82540EM (e1000 / PCI 8086:100e) TX/RX for QEMU.
//! Polling only — static identity-mapped rings (no heap DMA).

use crate::pci::PciDev;
use crate::serial_println;
use core::ptr::{read_volatile, write_volatile};
use core::sync::atomic::{compiler_fence, Ordering};

const REG_CTRL: u32 = 0x0000;
const REG_STATUS: u32 = 0x0008;
const REG_ICR: u32 = 0x00C0;
const REG_IMC: u32 = 0x00D8;
const REG_RCTL: u32 = 0x0100;
const REG_TCTL: u32 = 0x0400;
const REG_TIPG: u32 = 0x0410;
const REG_RDBAL: u32 = 0x2800;
const REG_RDBAH: u32 = 0x2804;
const REG_RDLEN: u32 = 0x2808;
const REG_RDH: u32 = 0x2810;
const REG_RDT: u32 = 0x2818;
const REG_TDBAL: u32 = 0x3800;
const REG_TDBAH: u32 = 0x3804;
const REG_TDLEN: u32 = 0x3808;
const REG_TDH: u32 = 0x3810;
const REG_TDT: u32 = 0x3818;
const REG_MTA: u32 = 0x5200;
const REG_RAL: u32 = 0x5400;
const REG_RAH: u32 = 0x5404;

const CTRL_SLU: u32 = 1 << 6;
const CTRL_RST: u32 = 1 << 26;

const RCTL_EN: u32 = 1 << 1;
const RCTL_SBP: u32 = 1 << 2;
const RCTL_UPE: u32 = 1 << 3;
const RCTL_MPE: u32 = 1 << 4;
const RCTL_BAM: u32 = 1 << 15;
const RCTL_SECRC: u32 = 1 << 26;

const TCTL_EN: u32 = 1 << 1;
const TCTL_PSP: u32 = 1 << 3;

const RX_DD: u8 = 1 << 0;
const TX_CMD_EOP: u8 = 1 << 0;
const TX_CMD_IFCS: u8 = 1 << 1;
const TX_CMD_RS: u8 = 1 << 3;
const TX_DD: u8 = 1 << 0;

const NUM_RX: usize = 8;
const NUM_TX: usize = 8;
const RX_BUF: usize = 2048;
const TX_BUF: usize = 2048;

const QEMU_DEFAULT_MAC: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];

#[derive(Clone, Copy)]
#[repr(C)]
struct RxDesc {
    addr: u64,
    length: u16,
    checksum: u16,
    status: u8,
    errors: u8,
    special: u16,
}

#[derive(Clone, Copy)]
#[repr(C)]
struct TxDesc {
    addr: u64,
    length: u16,
    cso: u8,
    cmd: u8,
    status: u8,
    css: u8,
    special: u16,
}

#[repr(C, align(16))]
struct RxRing {
    descs: [RxDesc; NUM_RX],
}

#[repr(C, align(16))]
struct TxRing {
    descs: [TxDesc; NUM_TX],
}

#[repr(C, align(16))]
struct RxBufs {
    data: [[u8; RX_BUF]; NUM_RX],
}

#[repr(C, align(16))]
struct TxBufs {
    data: [[u8; TX_BUF]; NUM_TX],
}

static mut RX_RING: RxRing = RxRing {
    descs: [RxDesc {
        addr: 0,
        length: 0,
        checksum: 0,
        status: 0,
        errors: 0,
        special: 0,
    }; NUM_RX],
};
static mut TX_RING: TxRing = TxRing {
    descs: [TxDesc {
        addr: 0,
        length: 0,
        cso: 0,
        cmd: 0,
        status: 0,
        css: 0,
        special: 0,
    }; NUM_TX],
};
static mut RX_BUFS: RxBufs = RxBufs {
    data: [[0; RX_BUF]; NUM_RX],
};
static mut TX_BUFS: TxBufs = TxBufs {
    data: [[0; TX_BUF]; NUM_TX],
};

struct Nic {
    mmio: u32,
    mac: [u8; 6],
    /// Next RX descriptor index to check for DD (software cursor).
    rx_tail: u16,
    tx_tail: u16,
}

static mut NIC: Option<Nic> = None;

fn mmio_r(base: u32, off: u32) -> u32 {
    unsafe { read_volatile((base + off) as *const u32) }
}

fn mmio_w(base: u32, off: u32, val: u32) {
    unsafe { write_volatile((base + off) as *mut u32, val) }
}

fn delay_spins(n: u32) {
    for _ in 0..n {
        unsafe { core::arch::asm!("pause", options(nomem, nostack, preserves_flags)) }
    }
}

fn mfence() {
    unsafe { core::arch::asm!("mfence", options(nostack, preserves_flags)) }
}

fn read_mac(base: u32) -> [u8; 6] {
    let low = mmio_r(base, REG_RAL);
    let high = mmio_r(base, REG_RAH);
    let mut mac = [
        (low & 0xFF) as u8,
        ((low >> 8) & 0xFF) as u8,
        ((low >> 16) & 0xFF) as u8,
        ((low >> 24) & 0xFF) as u8,
        (high & 0xFF) as u8,
        ((high >> 8) & 0xFF) as u8,
    ];
    if mac.iter().all(|&b| b == 0) || mac.iter().all(|&b| b == 0xFF) {
        mac = QEMU_DEFAULT_MAC;
        let l = u32::from_le_bytes([mac[0], mac[1], mac[2], mac[3]]);
        let h = u32::from_le_bytes([mac[4], mac[5], 0, 0]) | (1 << 31); // AV
        mmio_w(base, REG_RAL, l);
        mmio_w(base, REG_RAH, h);
    }
    mac
}

pub fn init(dev: PciDev) -> bool {
    let Some(bar0) = dev.bar0_mmio() else {
        serial_println!("K09 e1000 FAIL: no MMIO BAR0");
        return false;
    };
    dev.enable_bus_master_mmio();

    mmio_w(bar0, REG_IMC, 0xFFFF_FFFF);
    mmio_w(bar0, REG_RCTL, 0);
    mmio_w(bar0, REG_TCTL, 0);
    let ctrl = mmio_r(bar0, REG_CTRL);
    mmio_w(bar0, REG_CTRL, ctrl | CTRL_RST);
    for _ in 0..10_000 {
        if mmio_r(bar0, REG_CTRL) & CTRL_RST == 0 {
            break;
        }
        delay_spins(1_000);
    }
    let ctrl = mmio_r(bar0, REG_CTRL);
    mmio_w(bar0, REG_CTRL, ctrl | CTRL_SLU);
    delay_spins(100_000);
    mmio_w(bar0, REG_IMC, 0xFFFF_FFFF);
    let _ = mmio_r(bar0, REG_ICR);

    let mac = read_mac(bar0);
    serial_println!(
        "K09 e1000 BAR0={:#x} MAC={:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x} status={:#x}",
        bar0,
        mac[0],
        mac[1],
        mac[2],
        mac[3],
        mac[4],
        mac[5],
        mmio_r(bar0, REG_STATUS)
    );

    unsafe {
        for i in 0..128u32 {
            mmio_w(bar0, REG_MTA + i * 4, 0);
        }

        for i in 0..NUM_RX {
            let buf_phys = RX_BUFS.data[i].as_ptr() as u64;
            write_volatile(
                &mut RX_RING.descs[i],
                RxDesc {
                    addr: buf_phys,
                    length: 0,
                    checksum: 0,
                    status: 0,
                    errors: 0,
                    special: 0,
                },
            );
        }
        let rx_phys = RX_RING.descs.as_ptr() as u64;
        mmio_w(bar0, REG_RDBAL, rx_phys as u32);
        mmio_w(bar0, REG_RDBAH, (rx_phys >> 32) as u32);
        mmio_w(bar0, REG_RDLEN, (NUM_RX * core::mem::size_of::<RxDesc>()) as u32);
        mmio_w(bar0, REG_RDH, 0);
        // Post descriptors to HW before enabling receiver (RDT = last posted).
        mmio_w(bar0, REG_RDT, (NUM_RX - 1) as u32);

        for i in 0..NUM_TX {
            let buf_phys = TX_BUFS.data[i].as_ptr() as u64;
            write_volatile(
                &mut TX_RING.descs[i],
                TxDesc {
                    addr: buf_phys,
                    length: 0,
                    cso: 0,
                    cmd: 0,
                    status: TX_DD,
                    css: 0,
                    special: 0,
                },
            );
        }
        let tx_phys = TX_RING.descs.as_ptr() as u64;
        mmio_w(bar0, REG_TDBAL, tx_phys as u32);
        mmio_w(bar0, REG_TDBAH, (tx_phys >> 32) as u32);
        mmio_w(bar0, REG_TDLEN, (NUM_TX * core::mem::size_of::<TxDesc>()) as u32);
        mmio_w(bar0, REG_TDH, 0);
        mmio_w(bar0, REG_TDT, 0);

        mmio_w(bar0, REG_TIPG, 10 | (8 << 10) | (6 << 20));

        compiler_fence(Ordering::SeqCst);
        mfence();

        mmio_w(
            bar0,
            REG_RCTL,
            RCTL_EN | RCTL_SBP | RCTL_UPE | RCTL_MPE | RCTL_BAM | RCTL_SECRC,
        );
        mmio_w(
            bar0,
            REG_TCTL,
            TCTL_EN | TCTL_PSP | (0x10 << 4) | (0x40 << 12),
        );

        // Settle after RCTL_EN before first TX/RX poll.
        delay_spins(2_000_000);

        NIC = Some(Nic {
            mmio: bar0,
            mac,
            rx_tail: 0,
            tx_tail: 0,
        });
    }

    serial_println!("K09 e1000 ready (RX={} TX={})", NUM_RX, NUM_TX);
    true
}

pub fn mac() -> Option<[u8; 6]> {
    unsafe { NIC.as_ref().map(|n| n.mac) }
}

pub fn ready() -> bool {
    unsafe { NIC.is_some() }
}

pub fn send(frame: &[u8]) -> bool {
    if frame.is_empty() || frame.len() > TX_BUF {
        return false;
    }
    unsafe {
        let Some(nic) = NIC.as_mut() else {
            return false;
        };
        let idx = nic.tx_tail as usize % NUM_TX;

        let mut spins = 0u32;
        loop {
            compiler_fence(Ordering::SeqCst);
            let st = read_volatile(&TX_RING.descs[idx].status);
            if st & TX_DD != 0 {
                break;
            }
            spins = spins.wrapping_add(1);
            if spins > 2_000_000 {
                serial_println!("K09 e1000 TX timeout");
                return false;
            }
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }

        let len = frame.len();
        TX_BUFS.data[idx][..len].copy_from_slice(frame);
        let padded = if len < 60 {
            TX_BUFS.data[idx][len..60].fill(0);
            60
        } else {
            len
        };

        compiler_fence(Ordering::SeqCst);
        write_volatile(&mut TX_RING.descs[idx].addr, TX_BUFS.data[idx].as_ptr() as u64);
        write_volatile(&mut TX_RING.descs[idx].length, padded as u16);
        write_volatile(&mut TX_RING.descs[idx].cso, 0);
        write_volatile(&mut TX_RING.descs[idx].status, 0);
        write_volatile(&mut TX_RING.descs[idx].css, 0);
        write_volatile(&mut TX_RING.descs[idx].special, 0);
        compiler_fence(Ordering::SeqCst);
        write_volatile(
            &mut TX_RING.descs[idx].cmd,
            TX_CMD_EOP | TX_CMD_IFCS | TX_CMD_RS,
        );
        compiler_fence(Ordering::SeqCst);
        mfence();

        nic.tx_tail = ((idx + 1) % NUM_TX) as u16;
        mmio_w(nic.mmio, REG_TDT, nic.tx_tail as u32);

        spins = 0;
        loop {
            compiler_fence(Ordering::SeqCst);
            let st = read_volatile(&TX_RING.descs[idx].status);
            if st & TX_DD != 0 {
                break;
            }
            spins = spins.wrapping_add(1);
            if spins > 2_000_000 {
                break;
            }
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
        true
    }
}

/// Poll one completed RX frame.
/// Checks DD on `RX_RING.descs[rx_tail]`, clears status, then advances RDT to that index.
pub fn poll_rx() -> Option<&'static [u8]> {
    unsafe {
        let Some(nic) = NIC.as_mut() else {
            return None;
        };
        let idx = nic.rx_tail as usize % NUM_RX;

        compiler_fence(Ordering::SeqCst);
        let st = read_volatile(&RX_RING.descs[idx].status);
        if st & RX_DD == 0 {
            return None;
        }

        let len = read_volatile(&RX_RING.descs[idx].length) as usize;
        let frame = if len > 0 && len <= RX_BUF {
            Some(core::slice::from_raw_parts(RX_BUFS.data[idx].as_ptr(), len))
        } else {
            None
        };

        // Clear status before returning the descriptor to hardware via RDT.
        compiler_fence(Ordering::SeqCst);
        write_volatile(&mut RX_RING.descs[idx].status, 0);
        compiler_fence(Ordering::SeqCst);
        mfence();
        mmio_w(nic.mmio, REG_RDT, idx as u32);
        nic.rx_tail = ((idx + 1) % NUM_RX) as u16;
        frame
    }
}

pub fn debug_rx_snapshot() {
    unsafe {
        let Some(nic) = NIC.as_ref() else {
            return;
        };
        let rdh = mmio_r(nic.mmio, REG_RDH);
        let rdt = mmio_r(nic.mmio, REG_RDT);
        let icr = mmio_r(nic.mmio, REG_ICR);
        compiler_fence(Ordering::SeqCst);
        let st0 = read_volatile(&RX_RING.descs[0].status);
        let st1 = read_volatile(&RX_RING.descs[1].status);
        let st_tail = read_volatile(&RX_RING.descs[nic.rx_tail as usize % NUM_RX].status);
        serial_println!(
            "K09 e1000 dbg RDH={} RDT={} ICR={:#x} st0={:#x} st1={:#x} st_tail={:#x} rx_tail={}",
            rdh,
            rdt,
            icr,
            st0,
            st1,
            st_tail,
            nic.rx_tail
        );
    }
}
