//! DNS query builder (UDP payload). No socket yet.

use super::eth::{write_u16_be, ipv4_checksum, ETH_IPV4};

/// Build a DNS A-query for `name` (ASCII labels). Returns DNS message length.
pub fn build_query(out: &mut [u8], id: u16, name: &str) -> Option<usize> {
    if out.len() < 512 {
        return None;
    }
    write_u16_be(&mut out[0..2], id);
    write_u16_be(&mut out[2..4], 0x0100); // RD
    write_u16_be(&mut out[4..6], 1); // QDCOUNT
    write_u16_be(&mut out[6..8], 0);
    write_u16_be(&mut out[8..10], 0);
    write_u16_be(&mut out[10..12], 0);
    let mut p = 12usize;
    for label in name.split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        if p + 1 + label.len() >= out.len() {
            return None;
        }
        out[p] = label.len() as u8;
        p += 1;
        out[p..p + label.len()].copy_from_slice(label.as_bytes());
        p += label.len();
    }
    out[p] = 0;
    p += 1;
    if p + 4 > out.len() {
        return None;
    }
    write_u16_be(&mut out[p..p + 2], 1); // TYPE A
    write_u16_be(&mut out[p + 2..p + 4], 1); // CLASS IN
    p += 4;
    Some(p)
}

/// Build Ethernet+IPv4+UDP frame carrying `payload`.
pub fn build_udp4(
    out: &mut [u8],
    src_mac: &[u8; 6],
    dst_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    src_port: u16,
    dst_port: u16,
    payload: &[u8],
) -> Option<usize> {
    let total = 14 + 20 + 8 + payload.len();
    if out.len() < total {
        return None;
    }
    out[0..6].copy_from_slice(dst_mac);
    out[6..12].copy_from_slice(src_mac);
    write_u16_be(&mut out[12..14], ETH_IPV4);
    // IPv4
    out[14] = 0x45;
    out[15] = 0;
    let ip_len = (20 + 8 + payload.len()) as u16;
    write_u16_be(&mut out[16..18], ip_len);
    write_u16_be(&mut out[18..20], 0x1234); // id
    write_u16_be(&mut out[20..22], 0); // flags
    out[22] = 64; // TTL
    out[23] = 17; // UDP
    write_u16_be(&mut out[24..26], 0); // checksum later
    out[26..30].copy_from_slice(&src_ip);
    out[30..34].copy_from_slice(&dst_ip);
    let csum = ipv4_checksum(&out[14..34]);
    write_u16_be(&mut out[24..26], csum);
    // UDP
    write_u16_be(&mut out[34..36], src_port);
    write_u16_be(&mut out[36..38], dst_port);
    write_u16_be(&mut out[38..40], (8 + payload.len()) as u16);
    write_u16_be(&mut out[40..42], 0); // UDP checksum optional in IPv4
    out[42..42 + payload.len()].copy_from_slice(payload);
    Some(total)
}


fn read_u16_be(b: &[u8]) -> u16 {
    ((b[0] as u16) << 8) | b[1] as u16
}

/// Skip a DNS name (labels or compression pointer).
fn skip_name(msg: &[u8], mut p: usize) -> Option<usize> {
    loop {
        if p >= msg.len() {
            return None;
        }
        let len = msg[p];
        if len == 0 {
            return Some(p + 1);
        }
        if len & 0xC0 == 0xC0 {
            // compression pointer
            if p + 1 >= msg.len() {
                return None;
            }
            return Some(p + 2);
        }
        p += 1 + len as usize;
        if p > msg.len() {
            return None;
        }
    }
}

/// Parse first A record IPv4 from a DNS response message. Returns (id, ip).
pub fn parse_a_record(msg: &[u8]) -> Option<(u16, [u8; 4])> {
    if msg.len() < 12 {
        return None;
    }
    let id = read_u16_be(&msg[0..2]);
    let flags = read_u16_be(&msg[2..4]);
    if flags & 0x8000 == 0 {
        return None; // not a response
    }
    if flags & 0x000F != 0 {
        return None; // RCODE error
    }
    let qd = read_u16_be(&msg[4..6]) as usize;
    let an = read_u16_be(&msg[6..8]) as usize;
    let mut p = 12usize;
    for _ in 0..qd {
        p = skip_name(msg, p)?;
        if p + 4 > msg.len() {
            return None;
        }
        p += 4; // type + class
    }
    for _ in 0..an {
        p = skip_name(msg, p)?;
        if p + 10 > msg.len() {
            return None;
        }
        let rtype = read_u16_be(&msg[p..p + 2]);
        let _class = read_u16_be(&msg[p + 2..p + 4]);
        let rdlen = read_u16_be(&msg[p + 8..p + 10]) as usize;
        p += 10;
        if p + rdlen > msg.len() {
            return None;
        }
        if rtype == 1 && rdlen == 4 {
            return Some((id, [msg[p], msg[p + 1], msg[p + 2], msg[p + 3]]));
        }
        p += rdlen;
    }
    None
}

use crate::net::arp;
use crate::net::e1000;
use crate::serial_println;

static mut LAST_A_IP: Option<[u8; 4]> = None;
static mut LAST_A_NAME: [u8; 64] = [0; 64];
static mut LAST_A_NAME_LEN: usize = 0;

pub fn last_a_ip() -> Option<[u8; 4]> {
    unsafe { LAST_A_IP }
}

fn cache_get(name: &str) -> Option<[u8; 4]> {
    unsafe {
        if LAST_A_NAME_LEN == 0 || LAST_A_NAME_LEN != name.len() {
            return None;
        }
        if &LAST_A_NAME[..LAST_A_NAME_LEN] != name.as_bytes() {
            return None;
        }
        LAST_A_IP
    }
}

fn cache_put(name: &str, ip: [u8; 4]) {
    if name.len() > 63 {
        return;
    }
    unsafe {
        LAST_A_IP = Some(ip);
        LAST_A_NAME[..name.len()].copy_from_slice(name.as_bytes());
        LAST_A_NAME_LEN = name.len();
    }
}

fn pause_burst(n: u32) {
    for _ in 0..n {
        unsafe {
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Query A record via QEMU DNS 10.0.2.3 (after ARP). Uses one-slot name cache.
pub fn resolve(name: &str) -> Option<[u8; 4]> {
    if let Some(ip) = cache_get(name) {
        serial_println!("DNS cache hit {}", name);
        return Some(ip);
    }
    let Some(src_mac) = e1000::mac() else { return None };
    let Some(gw_mac) = arp::gateway_mac() else {
        serial_println!("DNS skip: no gateway MAC");
        return None;
    };
    let mut q = [0u8; 512];
    let id = 0x4e58u16;
    let Some(qlen) = build_query(&mut q, id, name) else {
        serial_println!("DNS query build FAIL");
        return None;
    };
    let mut frame = [0u8; 1514];
    let Some(flen) = build_udp4(
        &mut frame,
        &src_mac,
        &gw_mac,
        arp::QEMU_GUEST_IP,
        arp::QEMU_DNS_IP,
        53000,
        53,
        &q[..qlen],
    ) else {
        return None;
    };
    if !e1000::send(&frame[..flen]) {
        serial_println!("DNS TX FAIL");
        return None;
    }
    serial_println!("DNS TX A? {} id={:#x}", name, id);
    for _ in 0..100u32 {
        pause_burst(2_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if rx.len() < 42 + 12 {
                continue;
            }
            let ethertype = u16::from_be_bytes([rx[12], rx[13]]);
            if ethertype != 0x0800 || rx[23] != 17 {
                continue;
            }
            let sport = u16::from_be_bytes([rx[34], rx[35]]);
            if sport != 53 {
                continue;
            }
            let dns_msg = &rx[42..];
            if let Some((rid, ip)) = parse_a_record(dns_msg) {
                if rid == id {
                    cache_put(name, ip);
                    serial_println!(
                        "DNS RX A {} -> {}.{}.{}.{}",
                        name, ip[0], ip[1], ip[2], ip[3]
                    );
                    return Some(ip);
                }
            }
        }
    }
    serial_println!("DNS RX none (no A for {} yet)", name);
    None
}

pub fn probe_example() {
    let _ = resolve("example.com");
}
