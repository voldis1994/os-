//! DHCP discover frame helper (UDP 68→67 broadcast).

use super::eth::{self, write_u16_be, write_u32_be, ETH_IPV4, IP_PROTO_UDP};

/// Build Ethernet+IPv4+UDP+DHCP DISCOVER. Returns length.
pub fn build_discover(out: &mut [u8], src_mac: &[u8; 6], xid: u32) -> Option<usize> {
    // eth14 + ip20 + udp8 + dhcp240 min + options ~20 = ~302
    const NEED: usize = 342;
    if out.len() < NEED {
        return None;
    }
    out.fill(0);
    // eth broadcast
    out[0..6].copy_from_slice(&[0xff; 6]);
    out[6..12].copy_from_slice(src_mac);
    write_u16_be(&mut out[12..14], ETH_IPV4);
    // IPv4
    out[14] = 0x45;
    let udp_payload = 240 + 16; // bootp + options
    let total = 20 + 8 + udp_payload;
    write_u16_be(&mut out[16..18], total as u16);
    write_u16_be(&mut out[18..20], 0x1001);
    out[22] = 64;
    out[23] = IP_PROTO_UDP;
    // src 0.0.0.0 dst 255.255.255.255
    out[30..34].copy_from_slice(&[255, 255, 255, 255]);
    let csum = eth::ipv4_checksum(&out[14..34]);
    write_u16_be(&mut out[24..26], csum);
    // UDP
    write_u16_be(&mut out[34..36], 68);
    write_u16_be(&mut out[36..38], 67);
    write_u16_be(&mut out[38..40], (8 + udp_payload) as u16);
    // DHCP/BOOTP
    let d = 42;
    out[d] = 1; // BOOTREQUEST
    out[d + 1] = 1; // ethernet
    out[d + 2] = 6;
    write_u32_be(&mut out[d + 4..d + 8], xid);
    out[d + 10] = 0x80; // broadcast flag
    out[d + 28..d + 34].copy_from_slice(src_mac);
    // magic cookie
    out[d + 236..d + 240].copy_from_slice(&[99, 130, 83, 99]);
    // options: 53=1 discover, 55 param list, 255 end
    let mut o = d + 240;
    out[o] = 53;
    out[o + 1] = 1;
    out[o + 2] = 1;
    o += 3;
    out[o] = 55;
    out[o + 1] = 4;
    out[o + 2] = 1;
    out[o + 3] = 3;
    out[o + 4] = 6;
    out[o + 5] = 15;
    o += 6;
    out[o] = 255;
    Some(NEED)
}


/// Build DHCP REQUEST for offered yiaddr.
pub fn build_request(
    out: &mut [u8],
    src_mac: &[u8; 6],
    xid: u32,
    yiaddr: [u8; 4],
    server_ip: [u8; 4],
) -> Option<usize> {
    const NEED: usize = 342;
    if out.len() < NEED {
        return None;
    }
    out.fill(0);
    out[0..6].copy_from_slice(&[0xff; 6]);
    out[6..12].copy_from_slice(src_mac);
    write_u16_be(&mut out[12..14], ETH_IPV4);
    out[14] = 0x45;
    let udp_payload = 240 + 24;
    let total = 20 + 8 + udp_payload;
    write_u16_be(&mut out[16..18], total as u16);
    write_u16_be(&mut out[18..20], 0x1002);
    out[22] = 64;
    out[23] = IP_PROTO_UDP;
    out[30..34].copy_from_slice(&[255, 255, 255, 255]);
    let csum = eth::ipv4_checksum(&out[14..34]);
    write_u16_be(&mut out[24..26], csum);
    write_u16_be(&mut out[34..36], 68);
    write_u16_be(&mut out[36..38], 67);
    write_u16_be(&mut out[38..40], (8 + udp_payload) as u16);
    let d = 42;
    out[d] = 1;
    out[d + 1] = 1;
    out[d + 2] = 6;
    write_u32_be(&mut out[d + 4..d + 8], xid);
    out[d + 10] = 0x80;
    out[d + 28..d + 34].copy_from_slice(src_mac);
    out[d + 236..d + 240].copy_from_slice(&[99, 130, 83, 99]);
    let mut o = d + 240;
    out[o] = 53; out[o + 1] = 1; out[o + 2] = 3; // REQUEST
    o += 3;
    out[o] = 50; out[o + 1] = 4; // requested IP
    out[o + 2..o + 6].copy_from_slice(&yiaddr);
    o += 6;
    out[o] = 54; out[o + 1] = 4; // server id
    out[o + 2..o + 6].copy_from_slice(&server_ip);
    o += 6;
    out[o] = 255;
    Some(NEED)
}

use crate::net::e1000;
use crate::serial_println;

const DHCP_OFFER: u8 = 2;
const DHCP_ACK: u8 = 5;

/// Parse DHCP OFFER/ACK from Ethernet frame. Returns (yiaddr, msg_type) if found.
pub fn try_parse_offer(frame: &[u8], want_xid: u32) -> Option<([u8; 4], u8)> {
    if frame.len() < 282 {
        return None;
    }
    let ethertype = u16::from_be_bytes([frame[12], frame[13]]);
    if ethertype != ETH_IPV4 {
        return None;
    }
    if frame[23] != IP_PROTO_UDP {
        return None;
    }
    let dst_port = u16::from_be_bytes([frame[36], frame[37]]);
    if dst_port != 68 {
        return None;
    }
    let d = 42usize;
    if frame[d] != 2 {
        return None; // BOOTREPLY
    }
    let xid = u32::from_be_bytes([frame[d + 4], frame[d + 5], frame[d + 6], frame[d + 7]]);
    if xid != want_xid {
        return None;
    }
    if &frame[d + 236..d + 240] != [99, 130, 83, 99] {
        return None;
    }
    let mut yiaddr = [0u8; 4];
    yiaddr.copy_from_slice(&frame[d + 16..d + 20]);
    let mut msg_type = 0u8;
    let mut o = d + 240;
    while o < frame.len() {
        let code = frame[o];
        if code == 255 {
            break;
        }
        if code == 0 {
            o += 1;
            continue;
        }
        if o + 1 >= frame.len() {
            break;
        }
        let len = frame[o + 1] as usize;
        if o + 2 + len > frame.len() {
            break;
        }
        if code == 53 && len >= 1 {
            msg_type = frame[o + 2];
        }
        o += 2 + len;
    }
    if msg_type == DHCP_OFFER || msg_type == DHCP_ACK {
        Some((yiaddr, msg_type))
    } else {
        None
    }
}

fn pause_burst(n: u32) {
    for _ in 0..n {
        unsafe {
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Broadcast DHCP DISCOVER and poll for OFFER (QEMU user-net).
pub fn probe_discover() {
    let Some(mac) = e1000::mac() else {
        return;
    };
    let xid = 0x4e58_4431u32; // 'NXD1'
    let mut frame = [0u8; 342];
    let Some(len) = build_discover(&mut frame, &mac, xid) else {
        serial_println!("DHCP DISCOVER build FAIL");
        return;
    };
    if !e1000::send(&frame[..len]) {
        serial_println!("DHCP DISCOVER TX FAIL");
        return;
    }
    serial_println!("DHCP TX DISCOVER xid={:#x}", xid);

    let mut offer_ip = None;
    for _ in 0..80u32 {
        pause_burst(2_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if let Some((ip, ty)) = try_parse_offer(rx, xid) {
                serial_println!(
                    "DHCP RX type={} yiaddr={}.{}.{}.{}",
                    ty,
                    ip[0],
                    ip[1],
                    ip[2],
                    ip[3]
                );
                if ty == DHCP_OFFER {
                    offer_ip = Some(ip);
                }
                if ty == DHCP_ACK {
                    serial_println!("DHCP lease ACK {}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3]);
                    return;
                }
            }
        }
        if offer_ip.is_some() {
            break;
        }
    }
    let Some(yi) = offer_ip else {
        serial_println!("DHCP RX none (no OFFER yet)");
        return;
    };
    // REQUEST (QEMU server id typically 10.0.2.2)
    let server = [10u8, 0, 2, 2];
    let mut req = [0u8; 342];
    let Some(rlen) = build_request(&mut req, &mac, xid, yi, server) else {
        return;
    };
    if e1000::send(&req[..rlen]) {
        serial_println!("DHCP TX REQUEST {}.{}.{}.{}", yi[0], yi[1], yi[2], yi[3]);
    }
    for _ in 0..60u32 {
        pause_burst(2_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if let Some((ip, ty)) = try_parse_offer(rx, xid) {
                if ty == DHCP_ACK {
                    serial_println!(
                        "DHCP lease ACK {}.{}.{}.{}",
                        ip[0], ip[1], ip[2], ip[3]
                    );
                    return;
                }
            }
        }
    }
    serial_println!("DHCP ACK none (using OFFER yiaddr)");
}
