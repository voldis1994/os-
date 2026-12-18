//! NX-NET — e1000 TX/RX + ARP probe; eth/dns/dhcp frame helpers.

pub mod arp;
pub mod dhcp;
pub mod dns;
pub mod e1000;
pub mod eth;
pub mod icmp;
pub mod tcp;
pub mod tls;

use crate::pci;
use crate::serial_println;

pub fn init() {
    match pci::find_e1000() {
        Some(d) => {
            serial_println!(
                "K09 NIC found vend={:04x} dev={:04x} @ {:02x}:{:02x}.{} (e1000)",
                d.vendor,
                d.device,
                d.bus,
                d.dev,
                d.func
            );
            if e1000::init(d) {
                arp::probe_qemu_gateway();
                dhcp::probe_discover();
                dns::probe_example();
                icmp::probe_gateway();
                tcp::probe_http_example();
                // TLS ClientHello is opt-in: console `net tls` (keeps boot/install gates fast).
            }
        }
        None => match pci::find_nic() {
            Some(d) => serial_println!(
                "K09 NIC found vend={:04x} dev={:04x} @ {:02x}:{:02x}.{} (no e1000 driver)",
                d.vendor,
                d.device,
                d.bus,
                d.dev,
                d.func
            ),
            None => serial_println!("K09 NIC none (add -netdev/-device in QEMU for bring-up)"),
        },
    }
}

/// Transmit one Ethernet frame via e1000 (if initialized).
pub fn send(frame: &[u8]) -> bool {
    e1000::send(frame)
}

/// Poll one RX Ethernet frame via e1000.
pub fn poll() -> Option<&'static [u8]> {
    e1000::poll_rx()
}

/// Manual TLS ClientHello probe (HTTPS incomplete until full crypto).
pub fn probe_tls() {
    tls::probe_tls_example();
}

