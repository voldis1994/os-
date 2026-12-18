//! NX-NET — stepwise bring-up so installer/HUD stay responsive (USB final §3).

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Idle,
    FindNic,
    InitNic,
    Arp,
    Dhcp,
    Dns,
    Icmp,
    Http,
    Done,
    Failed,
}

static mut PHASE: Phase = Phase::Idle;
static mut TICKS: u32 = 0;

/// Start background net (non-blocking). Safe to call once after UI is up.
pub fn start_background() {
    unsafe {
        PHASE = Phase::FindNic;
        TICKS = 0;
    }
    serial_println!("K09 net: background bring-up scheduled");
}

/// Run a bounded slice of net work. Call from main loop.
pub fn poll_step() {
    let phase = unsafe { PHASE };
    match phase {
        Phase::Idle | Phase::Done | Phase::Failed => {}
        Phase::FindNic => {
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
                    unsafe {
                        PHASE = Phase::InitNic;
                    }
                }
                None => {
                    match pci::find_nic() {
                        Some(d) => serial_println!(
                            "K09 NIC found vend={:04x} dev={:04x} (no e1000 driver)",
                            d.vendor,
                            d.device
                        ),
                        None => serial_println!("K09 NIC none"),
                    }
                    unsafe {
                        PHASE = Phase::Failed;
                    }
                }
            }
        }
        Phase::InitNic => {
            if let Some(d) = pci::find_e1000() {
                if e1000::init(d) {
                    unsafe {
                        PHASE = Phase::Arp;
                    }
                } else {
                    unsafe {
                        PHASE = Phase::Failed;
                    }
                }
            } else {
                unsafe {
                    PHASE = Phase::Failed;
                }
            }
        }
        Phase::Arp => {
            arp::probe_qemu_gateway();
            unsafe {
                PHASE = Phase::Dhcp;
            }
        }
        Phase::Dhcp => {
            dhcp::probe_discover();
            unsafe {
                PHASE = Phase::Dns;
            }
        }
        Phase::Dns => {
            dns::probe_example();
            unsafe {
                PHASE = Phase::Icmp;
            }
        }
        Phase::Icmp => {
            icmp::probe_gateway();
            unsafe {
                PHASE = Phase::Http;
            }
        }
        Phase::Http => {
            tcp::probe_http_example();
            unsafe {
                PHASE = Phase::Done;
            }
            serial_println!("K09 net: bring-up complete");
        }
    }
}

/// Legacy name — schedules background only (does not block).
pub fn init() {
    start_background();
}

pub fn send(frame: &[u8]) -> bool {
    e1000::send(frame)
}

pub fn poll() -> Option<&'static [u8]> {
    e1000::poll_rx()
}

pub fn probe_tls() {
    tls::probe_tls_example();
}

/// Advance net periodically from main loop.
/// Delay first work so HUD/installer accept input before DHCP/DNS pauses.
pub fn on_idle_tick(idle: u64) {
    if idle < 80_000 {
        return;
    }
    if idle == 80_000 || idle % 120_000 == 0 {
        poll_step();
    }
}
