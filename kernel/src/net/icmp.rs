//! ICMP echo request to gateway (C07 diagnostics).

use crate::net::arp;
use crate::net::e1000;
use crate::net::eth::{self, write_u16_be, ETH_IPV4};
use crate::serial_println;

fn pause_burst(n: u32) {
    for _ in 0..n {
        unsafe {
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
    }
}

fn icmp_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum = sum.wrapping_add(((data[i] as u32) << 8) | data[i + 1] as u32);
        i += 2;
    }
    if i < data.len() {
        sum = sum.wrapping_add((data[i] as u32) << 8);
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Ping QEMU gateway 10.0.2.2; log echo reply if seen.
pub fn probe_gateway() {
    let Some(src_mac) = e1000::mac() else { return };
    let Some(gw_mac) = arp::gateway_mac() else {
        serial_println!("ICMP skip: no gateway MAC");
        return;
    };
    let src_ip = arp::QEMU_GUEST_IP;
    let dst_ip = arp::QEMU_GATEWAY_IP;
    let mut frame = [0u8; 128];
    // Ethernet
    frame[0..6].copy_from_slice(&gw_mac);
    frame[6..12].copy_from_slice(&src_mac);
    write_u16_be(&mut frame[12..14], ETH_IPV4);
    // IPv4
    frame[14] = 0x45;
    write_u16_be(&mut frame[16..18], 20 + 8 + 8); // hdr + icmp hdr + payload
    write_u16_be(&mut frame[18..20], 0x4001);
    write_u16_be(&mut frame[20..22], 0);
    frame[22] = 64;
    frame[23] = 1; // ICMP
    write_u16_be(&mut frame[24..26], 0);
    frame[26..30].copy_from_slice(&src_ip);
    frame[30..34].copy_from_slice(&dst_ip);
    let csum = eth::ipv4_checksum(&frame[14..34]);
    write_u16_be(&mut frame[24..26], csum);
    // ICMP echo request
    frame[34] = 8; // type echo
    frame[35] = 0;
    write_u16_be(&mut frame[36..38], 0); // checksum later
    write_u16_be(&mut frame[38..40], 0x4e58); // id
    write_u16_be(&mut frame[40..42], 1); // seq
    frame[42..50].copy_from_slice(b"NEURO-X!");
    let ic = icmp_checksum(&frame[34..50]);
    write_u16_be(&mut frame[36..38], ic);
    if !e1000::send(&frame[..50]) {
        serial_println!("ICMP TX FAIL");
        return;
    }
    serial_println!("ICMP TX echo -> 10.0.2.2");
    for _ in 0..80u32 {
        pause_burst(1_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if rx.len() < 42 {
                continue;
            }
            if rx[12] != 0x08 || rx[13] != 0x00 {
                continue;
            }
            if rx[23] != 1 {
                continue;
            }
            let ihl = ((rx[14] & 0x0f) as usize) * 4;
            let off = 14 + ihl;
            if rx.len() < off + 2 {
                continue;
            }
            if rx[off] == 0 {
                // echo reply
                serial_println!("ICMP RX echo-reply from gateway");
                return;
            }
        }
    }
    serial_println!("ICMP RX none");
}
