//! Ethernet / IPv4 / ARP frame helpers (no driver).

pub const ETH_ARP: u16 = 0x0806;
pub const ETH_IPV4: u16 = 0x0800;
pub const ARP_REQUEST: u16 = 1;
pub const ARP_REPLY: u16 = 2;

pub fn write_u16_be(buf: &mut [u8], v: u16) {
    buf[0] = (v >> 8) as u8;
    buf[1] = (v & 0xFF) as u8;
}

pub fn write_u32_be(buf: &mut [u8], v: u32) {
    buf[0] = (v >> 24) as u8;
    buf[1] = (v >> 16) as u8;
    buf[2] = (v >> 8) as u8;
    buf[3] = (v & 0xFF) as u8;
}

/// Build Ethernet+ARP who-has into `out`. Returns length.
pub fn build_arp_request(
    out: &mut [u8],
    src_mac: &[u8; 6],
    src_ip: [u8; 4],
    target_ip: [u8; 4],
) -> Option<usize> {
    if out.len() < 42 {
        return None;
    }
    // eth dst broadcast
    out[0..6].copy_from_slice(&[0xff; 6]);
    out[6..12].copy_from_slice(src_mac);
    write_u16_be(&mut out[12..14], ETH_ARP);
    // ARP
    write_u16_be(&mut out[14..16], 1); // HTYPE ethernet
    write_u16_be(&mut out[16..18], ETH_IPV4);
    out[18] = 6;
    out[19] = 4;
    write_u16_be(&mut out[20..22], ARP_REQUEST);
    out[22..28].copy_from_slice(src_mac);
    out[28..32].copy_from_slice(&src_ip);
    out[32..38].copy_from_slice(&[0; 6]);
    out[38..42].copy_from_slice(&target_ip);
    Some(42)
}

pub fn ipv4_checksum(header: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < header.len() {
        let w = ((header[i] as u32) << 8) | header[i + 1] as u32;
        sum = sum.wrapping_add(w);
        i += 2;
    }
    if i < header.len() {
        sum = sum.wrapping_add((header[i] as u32) << 8);
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

#[cfg(test)]
mod tests {
    // kernel bin has no cfg test usually — keep helpers pure
}

pub const IP_PROTO_TCP: u8 = 6;
pub const IP_PROTO_UDP: u8 = 17;

/// Minimal IPv4+TCP SYN (no options). Returns frame length.
pub fn build_tcp_syn(
    out: &mut [u8],
    src_mac: &[u8; 6],
    dst_mac: &[u8; 6],
    src_ip: [u8; 4],
    dst_ip: [u8; 4],
    src_port: u16,
    dst_port: u16,
    seq: u32,
) -> Option<usize> {
    // eth(14) + ip(20) + tcp(20) = 54
    if out.len() < 54 {
        return None;
    }
    out[0..6].copy_from_slice(dst_mac);
    out[6..12].copy_from_slice(src_mac);
    write_u16_be(&mut out[12..14], ETH_IPV4);
    out[14] = 0x45;
    out[15] = 0;
    write_u16_be(&mut out[16..18], 40); // total len ip+tcp
    write_u16_be(&mut out[18..20], 0x1000);
    write_u16_be(&mut out[20..22], 0x4000); // DF
    out[22] = 64;
    out[23] = IP_PROTO_TCP;
    write_u16_be(&mut out[24..26], 0);
    out[26..30].copy_from_slice(&src_ip);
    out[30..34].copy_from_slice(&dst_ip);
    let csum = ipv4_checksum(&out[14..34]);
    write_u16_be(&mut out[24..26], csum);
    // TCP
    write_u16_be(&mut out[34..36], src_port);
    write_u16_be(&mut out[36..38], dst_port);
    write_u32_be(&mut out[38..42], seq);
    write_u32_be(&mut out[42..46], 0);
    out[46] = 0x50; // data off = 5
    out[47] = 0x02; // SYN
    write_u16_be(&mut out[48..50], 65535);
    write_u16_be(&mut out[50..52], 0); // checksum filled below
    write_u16_be(&mut out[52..54], 0);
    let tcsum = tcp_checksum(&src_ip, &dst_ip, &out[34..54]);
    write_u16_be(&mut out[50..52], tcsum);
    Some(54)
}

fn tcp_checksum(src: &[u8; 4], dst: &[u8; 4], tcp: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    sum = sum.wrapping_add(((src[0] as u32) << 8) | src[1] as u32);
    sum = sum.wrapping_add(((src[2] as u32) << 8) | src[3] as u32);
    sum = sum.wrapping_add(((dst[0] as u32) << 8) | dst[1] as u32);
    sum = sum.wrapping_add(((dst[2] as u32) << 8) | dst[3] as u32);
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
