//! ARP who-has / reply logging on top of e1000 + eth helpers.

use crate::net::e1000;
use crate::net::eth;
use crate::serial_println;

/// QEMU user-networking defaults.
pub const QEMU_GUEST_IP: [u8; 4] = [10, 0, 2, 15];
pub const QEMU_GATEWAY_IP: [u8; 4] = [10, 0, 2, 2];
pub const QEMU_DNS_IP: [u8; 4] = [10, 0, 2, 3];

static mut LAST_GATEWAY_MAC: Option<[u8; 6]> = None;

pub fn gateway_mac() -> Option<[u8; 6]> {
    unsafe { LAST_GATEWAY_MAC }
}

/// Broadcast ARP who-has `tpa` from our MAC / `spa`.
pub fn send_who_has(spa: [u8; 4], tpa: [u8; 4]) -> bool {
    let Some(mac) = e1000::mac() else {
        serial_println!("ARP skip: e1000 not ready");
        return false;
    };

    let mut frame = [0u8; 42];
    let Some(len) = eth::build_arp_request(&mut frame, &mac, spa, tpa) else {
        serial_println!("ARP TX FAIL build");
        return false;
    };

    let ok = e1000::send(&frame[..len]);
    if ok {
        serial_println!(
            "ARP TX who-has {}.{}.{}.{} tell {}.{}.{}.{}",
            tpa[0],
            tpa[1],
            tpa[2],
            tpa[3],
            spa[0],
            spa[1],
            spa[2],
            spa[3]
        );
    } else {
        serial_println!("ARP TX FAIL");
    }
    ok
}

/// If `frame` is an ARP reply for `want_ip`, log and return true.
pub fn try_parse_reply(frame: &[u8], want_ip: [u8; 4]) -> bool {
    if frame.len() < 42 {
        return false;
    }
    let ethertype = u16::from_be_bytes([frame[12], frame[13]]);
    if ethertype != eth::ETH_ARP {
        return false;
    }
    let op = u16::from_be_bytes([frame[20], frame[21]]);
    if op != eth::ARP_REPLY {
        return false;
    }
    let mut spa = [0u8; 4];
    spa.copy_from_slice(&frame[28..32]);
    if spa != want_ip {
        return false;
    }
    let sha = &frame[22..28];
    let mut mac = [0u8; 6];
    mac.copy_from_slice(sha);
    unsafe { LAST_GATEWAY_MAC = Some(mac) };
    serial_println!(
        "ARP RX {}.{}.{}.{} is-at {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        spa[0],
        spa[1],
        spa[2],
        spa[3],
        sha[0],
        sha[1],
        sha[2],
        sha[3],
        sha[4],
        sha[5]
    );
    true
}

fn pause_burst(n: u32) {
    for _ in 0..n {
        unsafe {
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Send who-has for QEMU gateway and poll for a reply (long busy-wait).
pub fn probe_qemu_gateway() {
    if !e1000::ready() {
        return;
    }
    let _ = send_who_has(QEMU_GUEST_IP, QEMU_GATEWAY_IP);

    // Early polls often miss the SLIRP reply — wait between iterations.
    let mut got = false;
    for round in 0..100u32 {
        pause_burst(2_000_000);
        while let Some(frame) = e1000::poll_rx() {
            if try_parse_reply(frame, QEMU_GATEWAY_IP) {
                got = true;
                break;
            }
        }
        if got {
            break;
        }
        if round == 0 || round == 10 || round == 40 {
            e1000::debug_rx_snapshot();
        }
    }
    if !got {
        e1000::debug_rx_snapshot();
        serial_println!("ARP RX none (no reply for 10.0.2.2 yet)");
    }
}
