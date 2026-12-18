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

