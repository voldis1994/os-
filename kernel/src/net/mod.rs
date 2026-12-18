//! NX-NET skeleton — PCI NIC detection first; TX/RX DMA later.

pub mod eth;
pub mod dns;
pub mod dhcp;

use crate::pci;
use crate::serial_println;

pub fn init() {
    match pci::find_nic() {
        Some(d) => {
            serial_println!(
                "K09 NIC found vend={:04x} dev={:04x} @ {:02x}:{:02x}.{} (driver stub)",
                d.vendor,
                d.device,
                d.bus,
                d.dev,
                d.func
            );
            // Full virtio-net / e1000 DMA path is next C07 step.
        }
        None => serial_println!("K09 NIC none (add -netdev/-device in QEMU for bring-up)"),
    }
}
