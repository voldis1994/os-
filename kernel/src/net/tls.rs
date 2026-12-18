//! Minimal TLS 1.2 ClientHello builder + ServerHello detect (partial C07).
//! Not a complete TLS stack — no cert verify, no app data crypto.

use crate::net::arp;
use crate::net::dns;
use crate::net::e1000;
use crate::net::eth::{self, write_u16_be, write_u32_be, ETH_IPV4, IP_PROTO_TCP};
use crate::serial_println;

fn pause_burst(n: u32) {
    for _ in 0..n {
        unsafe {
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
    }
}

fn tcp_checksum(src: &[u8; 4], dst: &[u8; 4], tcp: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    for ip in [src, dst] {
        sum = sum.wrapping_add(((ip[0] as u32) << 8) | ip[1] as u32);
        sum = sum.wrapping_add(((ip[2] as u32) << 8) | ip[3] as u32);
    }
    sum = sum.wrapping_add(IP_PROTO_TCP as u32);
    sum = sum.wrapping_add(tcp.len() as u32);
    let mut i = 0;
    while i + 1 < tcp.len() {
        sum = sum.wrapping_add(((tcp[i] as u32) << 8) | tcp[i + 1] as u32);
        i += 2;
    }
    if i < tcp.len() {
        sum = sum.wrapping_add((tcp[i] as u32) << 8);
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

fn build_tcp4(
    out: &mut [u8],
    src_mac: &[u8; 6],
    dst_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    src_port: u16,
    dst_port: u16,
    seq: u32,
    ack: u32,
    flags: u8,
    payload: &[u8],
) -> Option<usize> {
    let tcp_len = 20 + payload.len();
    let total = 14 + 20 + tcp_len;
    if out.len() < total {
        return None;
    }
    out[0..6].copy_from_slice(dst_mac);
    out[6..12].copy_from_slice(src_mac);
    write_u16_be(&mut out[12..14], ETH_IPV4);
    out[14] = 0x45;
    write_u16_be(&mut out[16..18], (20 + tcp_len) as u16);
    write_u16_be(&mut out[18..20], 0x3001);
    write_u16_be(&mut out[20..22], 0x4000);
    out[22] = 64;
    out[23] = IP_PROTO_TCP;
    write_u16_be(&mut out[24..26], 0);
    out[26..30].copy_from_slice(&src_ip);
    out[30..34].copy_from_slice(&dst_ip);
    let csum = eth::ipv4_checksum(&out[14..34]);
    write_u16_be(&mut out[24..26], csum);
    write_u16_be(&mut out[34..36], src_port);
    write_u16_be(&mut out[36..38], dst_port);
    write_u32_be(&mut out[38..42], seq);
    write_u32_be(&mut out[42..46], ack);
    out[46] = 0x50;
    out[47] = flags;
    write_u16_be(&mut out[48..50], 65535);
    write_u16_be(&mut out[50..52], 0);
    write_u16_be(&mut out[52..54], 0);
    if !payload.is_empty() {
        out[54..54 + payload.len()].copy_from_slice(payload);
    }
    let tcsum = tcp_checksum(&src_ip, &dst_ip, &out[34..34 + tcp_len]);
    write_u16_be(&mut out[50..52], tcsum);
    Some(total)
}

/// Build a TLS 1.2 ClientHello with SNI + ECDHE/ECDSA suites (Cloudflare-compatible).
pub fn build_client_hello(out: &mut [u8], hostname: &str) -> Option<usize> {
    let host = hostname.as_bytes();
    if host.len() > 64 || out.len() < 256 {
        return None;
    }
    let mut hs = [0u8; 384];
    let mut p = 0usize;
    hs[p] = 1; // ClientHello
    p += 4; // length placeholder
    write_u16_be(&mut hs[p..p + 2], 0x0303);
    p += 2;
    for i in 0..32 {
        hs[p + i] = (0xA0 + i) as u8;
    }
    p += 32;
    hs[p] = 0; // session id len
    p += 1;
    // Cipher suites: ECDHE-ECDSA/RSA GCM + RSA fallbacks
    // 0xc02b ECDHE_ECDSA_AES_128_GCM_SHA256
    // 0xc02c ECDHE_ECDSA_AES_256_GCM_SHA384
    // 0xc02f ECDHE_RSA_AES_128_GCM_SHA256
    // 0xc030 ECDHE_RSA_AES_256_GCM_SHA384
    // 0x009c RSA_AES_128_GCM_SHA256
    // 0x002f RSA_AES_128_CBC_SHA
    let suites: [u16; 6] = [0xc02b, 0xc02c, 0xc02f, 0xc030, 0x009c, 0x002f];
    write_u16_be(&mut hs[p..p + 2], (suites.len() * 2) as u16);
    p += 2;
    for s in suites {
        write_u16_be(&mut hs[p..p + 2], s);
        p += 2;
    }
    hs[p] = 1;
    hs[p + 1] = 0; // null compression
    p += 2;

    let ext_start = p;
    p += 2; // extensions length placeholder

    // server_name (0)
    write_u16_be(&mut hs[p..p + 2], 0);
    p += 2;
    let sni_len = 5 + host.len();
    write_u16_be(&mut hs[p..p + 2], sni_len as u16);
    p += 2;
    write_u16_be(&mut hs[p..p + 2], (host.len() + 3) as u16);
    p += 2;
    hs[p] = 0; // host_name
    p += 1;
    write_u16_be(&mut hs[p..p + 2], host.len() as u16);
    p += 2;
    hs[p..p + host.len()].copy_from_slice(host);
    p += host.len();

    // supported_groups / elliptic_curves (10): x25519, secp256r1, secp384r1
    write_u16_be(&mut hs[p..p + 2], 10);
    p += 2;
    write_u16_be(&mut hs[p..p + 2], 8);
    p += 2;
    write_u16_be(&mut hs[p..p + 2], 6);
    p += 2;
    write_u16_be(&mut hs[p..p + 2], 0x001d);
    write_u16_be(&mut hs[p + 2..p + 4], 0x0017);
    write_u16_be(&mut hs[p + 4..p + 6], 0x0018);
    p += 6;

    // ec_point_formats (11)
    write_u16_be(&mut hs[p..p + 2], 11);
    p += 2;
    write_u16_be(&mut hs[p..p + 2], 2);
    p += 2;
    hs[p] = 1;
    hs[p + 1] = 0; // uncompressed
    p += 2;

    // signature_algorithms (13): ecdsa_secp256r1_sha256, rsa_pss_rsae_sha256, rsa_pkcs1_sha256, …
    write_u16_be(&mut hs[p..p + 2], 13);
    p += 2;
    write_u16_be(&mut hs[p..p + 2], 12);
    p += 2;
    write_u16_be(&mut hs[p..p + 2], 10);
    p += 2;
    let sigs: [u16; 5] = [0x0403, 0x0804, 0x0401, 0x0503, 0x0501];
    for s in sigs {
        write_u16_be(&mut hs[p..p + 2], s);
        p += 2;
    }

    write_u16_be(&mut hs[ext_start..ext_start + 2], (p - ext_start - 2) as u16);
    let hslen = p - 4;
    hs[1] = ((hslen >> 16) & 0xff) as u8;
    hs[2] = ((hslen >> 8) & 0xff) as u8;
    hs[3] = (hslen & 0xff) as u8;

    out[0] = 22; // handshake
    write_u16_be(&mut out[1..3], 0x0301);
    write_u16_be(&mut out[3..5], p as u16);
    out[5..5 + p].copy_from_slice(&hs[..p]);
    Some(5 + p)
}

/// True if payload contains a TLS handshake ServerHello (type 2).
pub fn payload_has_server_hello(payload: &[u8]) -> bool {
    let mut off = 0usize;
    while off + 5 <= payload.len() {
        let ty = payload[off];
        let len = u16::from_be_bytes([payload[off + 3], payload[off + 4]]) as usize;
        if ty == 22 && off + 5 < payload.len() && payload[off + 5] == 2 {
            return true;
        }
        // Also scan for handshake type 2 inside record (some stacks pad)
        if ty == 22 {
            let end = (off + 5 + len).min(payload.len());
            let mut i = off + 5;
            while i + 4 <= end {
                if payload[i] == 2 {
                    return true;
                }
                let hl = ((payload[i + 1] as usize) << 16)
                    | ((payload[i + 2] as usize) << 8)
                    | (payload[i + 3] as usize);
                i = i.saturating_add(4 + hl);
                if hl == 0 {
                    break;
                }
            }
        }
        if len == 0 {
            break;
        }
        off = off.saturating_add(5 + len);
    }
    false
}

fn parse_synack(frame: &[u8], sport: u16, dport: u16) -> Option<(u32, u32)> {
    if frame.len() < 54 || frame[23] != IP_PROTO_TCP {
        return None;
    }
    let sp = u16::from_be_bytes([frame[34], frame[35]]);
    let dp = u16::from_be_bytes([frame[36], frame[37]]);
    if sp != dport || dp != sport || frame[47] & 0x12 != 0x12 {
        return None;
    }
    let seq = u32::from_be_bytes([frame[38], frame[39], frame[40], frame[41]]);
    let ack = u32::from_be_bytes([frame[42], frame[43], frame[44], frame[45]]);
    Some((seq, ack))
}

fn tcp_payload(frame: &[u8], sport: u16, dport: u16) -> Option<&[u8]> {
    if frame.len() < 54 || frame[23] != IP_PROTO_TCP {
        return None;
    }
    let sp = u16::from_be_bytes([frame[34], frame[35]]);
    let dp = u16::from_be_bytes([frame[36], frame[37]]);
    if sp != dport || dp != sport {
        return None;
    }
    let ihl = ((frame[14] & 0x0f) as usize) * 4;
    let data_off = ((frame[46] >> 4) as usize) * 4;
    let start = 14 + ihl + data_off;
    if start > frame.len() {
        return None;
    }
    Some(&frame[start..])
}

/// After DNS: TCP:443 ClientHello; log if ServerHello record appears.
/// Does NOT claim full TLS/HTTPS PASS (no key exchange / app data).
pub fn probe_tls_example() {
    let Some(src_mac) = e1000::mac() else { return };
    let Some(gw_mac) = arp::gateway_mac() else {
        serial_println!("TLS skip: no gateway MAC");
        return;
    };
    let Some(dst_ip) = dns::last_a_ip() else {
        serial_println!("TLS skip: no DNS A");
        return;
    };
    let src_ip = arp::QEMU_GUEST_IP;
    let sport = 49153u16;
    let dport = 443u16;
    let seq0 = 0x2000_0001u32;
    let mut frame = [0u8; 1514];

    let Some(flen) = build_tcp4(
        &mut frame, &src_mac, &gw_mac, src_ip, dst_ip, sport, dport, seq0, 0, 0x02, &[],
    ) else {
        return;
    };
    if !e1000::send(&frame[..flen]) {
        serial_println!("TLS SYN TX FAIL");
        return;
    }
    serial_println!("TLS TCP SYN -> :443");

    let mut synack = None;
    for _ in 0..100u32 {
        pause_burst(2_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if let Some(sa) = parse_synack(rx, sport, dport) {
                synack = Some(sa);
                break;
            }
        }
        if synack.is_some() {
            break;
        }
    }
    let Some((srv_seq, our_ack)) = synack else {
        serial_println!("TLS SYN-ACK none (HTTPS path incomplete)");
        return;
    };
    let seq1 = our_ack;
    let ack1 = srv_seq.wrapping_add(1);
    let Some(flen) = build_tcp4(
        &mut frame, &src_mac, &gw_mac, src_ip, dst_ip, sport, dport, seq1, ack1, 0x10, &[],
    ) else {
        return;
    };
    let _ = e1000::send(&frame[..flen]);

    let mut hello = [0u8; 384];
    let Some(hlen) = build_client_hello(&mut hello, "example.com") else {
        return;
    };
    let Some(flen) = build_tcp4(
        &mut frame,
        &src_mac,
        &gw_mac,
        src_ip,
        dst_ip,
        sport,
        dport,
        seq1,
        ack1,
        0x18,
        &hello[..hlen],
    ) else {
        return;
    };
    if !e1000::send(&frame[..flen]) {
        serial_println!("TLS ClientHello TX FAIL");
        return;
    }
    serial_println!("TLS TX ClientHello example.com");

    for _ in 0..160u32 {
        pause_burst(2_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if let Some(payload) = tcp_payload(rx, sport, dport) {
                if payload_has_server_hello(payload) {
                    serial_println!("TLS RX ServerHello (handshake start OK; crypto NOT done)");
                    return;
                }
                if !payload.is_empty() && payload[0] == 21 {
                    serial_println!("TLS RX alert (cipher/ext mismatch)");
                    return;
                }
            }
        }
    }
    serial_println!("TLS RX none (HTTPS incomplete — no full stack yet)");
}
