//! Minimal TCP client: SYN → SYN-ACK → ACK + payload (HTTP GET).

use crate::net::arp;
use crate::net::dns;
use crate::net::e1000;
use crate::net::eth::{self, write_u16_be, write_u32_be, ETH_IPV4, IP_PROTO_TCP};
use crate::console;
use crate::serial_println;
use nx::http;

fn pause_burst(n: u32) {
    for _ in 0..n {
        unsafe {
            core::arch::asm!("pause", options(nomem, nostack, preserves_flags));
        }
    }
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
    out[15] = 0;
    write_u16_be(&mut out[16..18], (20 + tcp_len) as u16);
    write_u16_be(&mut out[18..20], 0x2001);
    write_u16_be(&mut out[20..22], 0x4000);
    out[22] = 64;
    out[23] = IP_PROTO_TCP;
    write_u16_be(&mut out[24..26], 0);
    out[26..30].copy_from_slice(&src_ip);
    out[30..34].copy_from_slice(&dst_ip);
    let csum = eth::ipv4_checksum(&out[14..34]);
    write_u16_be(&mut out[24..26], csum);
    // TCP header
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

fn parse_tcp_synack(frame: &[u8], want_sport: u16, want_dport: u16) -> Option<(u32, u32)> {
    if frame.len() < 54 {
        return None;
    }
    if u16::from_be_bytes([frame[12], frame[13]]) != ETH_IPV4 {
        return None;
    }
    if frame[23] != IP_PROTO_TCP {
        return None;
    }
    let sport = u16::from_be_bytes([frame[34], frame[35]]);
    let dport = u16::from_be_bytes([frame[36], frame[37]]);
    if sport != want_dport || dport != want_sport {
        return None;
    }
    let flags = frame[47];
    if flags & 0x12 != 0x12 {
        return None; // need SYN+ACK
    }
    let seq = u32::from_be_bytes([frame[38], frame[39], frame[40], frame[41]]);
    let ack = u32::from_be_bytes([frame[42], frame[43], frame[44], frame[45]]);
    Some((seq, ack))
}

fn tcp_payload<'a>(frame: &'a [u8], want_sport: u16, want_dport: u16) -> Option<&'a [u8]> {
    if frame.len() < 54 {
        return None;
    }
    if u16::from_be_bytes([frame[12], frame[13]]) != ETH_IPV4 || frame[23] != IP_PROTO_TCP {
        return None;
    }
    let sport = u16::from_be_bytes([frame[34], frame[35]]);
    let dport = u16::from_be_bytes([frame[36], frame[37]]);
    if sport != want_dport || dport != want_sport {
        return None;
    }
    let data_off = ((frame[46] >> 4) as usize) * 4;
    let ihl = ((frame[14] & 0x0f) as usize) * 4;
    let start = 14 + ihl + data_off;
    if start > frame.len() {
        return None;
    }
    Some(&frame[start..])
}

/// After DNS: TCP connect and HTTP GET /.
pub fn probe_http_example() {
    let _ = http_get("example.com", "/");
}

/// Resolve (if needed) + HTTP GET. Returns status code when headers parse.
/// `host` may be `name`, `name:port`, or dotted IPv4 (`10.0.2.2` / `10.0.2.2:8080`).
pub fn http_get(host: &str, path: &str) -> Option<u16> {
    http_get_depth(host, path, 0)
}

fn split_host_port(host: &str) -> (&str, u16) {
    if let Some((h, p)) = host.rsplit_once(':') {
        // Avoid treating IPv6-like junk; only decimal ports.
        if !h.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(port) = p.parse::<u16>() {
                if port != 0 {
                    return (h, port);
                }
            }
        }
    }
    (host, 80)
}

fn parse_ipv4(s: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut idx = 0usize;
    for part in s.split('.') {
        if idx >= 4 {
            return None;
        }
        let v: u8 = part.parse().ok()?;
        out[idx] = v;
        idx += 1;
    }
    if idx == 4 {
        Some(out)
    } else {
        None
    }
}

fn http_get_depth(host: &str, path: &str, depth: u8) -> Option<u16> {
    let (host_only, dport) = split_host_port(host);
    let dst_ip = if let Some(ip) = parse_ipv4(host_only) {
        ip
    } else if host_only == "example.com" {
        dns::last_a_ip().or_else(|| dns::resolve(host_only))?
    } else {
        dns::resolve(host_only)?
    };
    // Host header without :port when default 80 (HTTP/1.1 habit); keep port otherwise.
    let host_hdr = if dport == 80 {
        host_only
    } else {
        host
    };
    http_get_to(host_hdr, path, dst_ip, dport, depth)
}

fn http_get_to(host: &str, path: &str, dst_ip: [u8; 4], dport: u16, depth: u8) -> Option<u16> {
    let src_mac = e1000::mac()?;
    let gw_mac = match arp::gateway_mac() {
        Some(m) => m,
        None => {
            serial_println!("HTTP skip: no gateway MAC");
            return None;
        }
    };
    let src_ip = arp::QEMU_GUEST_IP;
    // Unique ephemeral port per request — reuse of 49152 breaks back-to-back GETs.
    static mut NEXT_SPORT: u16 = 49152;
    let sport = unsafe {
        let p = NEXT_SPORT;
        NEXT_SPORT = if NEXT_SPORT >= 60000 {
            49152
        } else {
            NEXT_SPORT.wrapping_add(1)
        };
        p
    };
    let seq0 = 0x1000_0001u32;

    let mut frame = [0u8; 1514];
    let flen = build_tcp4(
        &mut frame, &src_mac, &gw_mac, src_ip, dst_ip, sport, dport, seq0, 0, 0x02, &[],
    )?;
    if !e1000::send(&frame[..flen]) {
        serial_println!("HTTP SYN TX FAIL");
        return None;
    }
    serial_println!(
        "TCP SYN -> {}.{}.{}.{}:{}",
        dst_ip[0],
        dst_ip[1],
        dst_ip[2],
        dst_ip[3],
        dport
    );

    let mut synack: Option<(u32, u32)> = None;
    for _ in 0..120u32 {
        pause_burst(2_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if let Some((seq, ack)) = parse_tcp_synack(rx, sport, dport) {
                synack = Some((seq, ack));
                break;
            }
        }
        if synack.is_some() {
            break;
        }
    }
    let (srv_seq, our_ack) = match synack {
        Some(v) => v,
        None => {
            serial_println!("TCP SYN-ACK none");
            return None;
        }
    };
    serial_println!("TCP SYN-ACK ok seq={:#x} ack={:#x}", srv_seq, our_ack);

    let seq1 = our_ack;
    let ack1 = srv_seq.wrapping_add(1);
    let flen = build_tcp4(
        &mut frame, &src_mac, &gw_mac, src_ip, dst_ip, sport, dport, seq1, ack1, 0x10, &[],
    )?;
    let _ = e1000::send(&frame[..flen]);

    let req = http::build_get(host, path, &[]);
    let flen = build_tcp4(
        &mut frame, &src_mac, &gw_mac, src_ip, dst_ip, sport, dport, seq1, ack1, 0x18, &req,
    )?;
    if !e1000::send(&frame[..flen]) {
        serial_println!("HTTP GET TX FAIL");
        return None;
    }
    serial_println!("HTTP TX GET {} {}", path, host);

    let mut buf = [0u8; 4096];
    let mut used = 0usize;
    for _ in 0..150u32 {
        pause_burst(2_000_000);
        while let Some(rx) = e1000::poll_rx() {
            if let Some(payload) = tcp_payload(rx, sport, dport) {
                if payload.is_empty() {
                    continue;
                }
                let take = payload.len().min(buf.len() - used);
                if take > 0 {
                    buf[used..used + take].copy_from_slice(&payload[..take]);
                    used += take;
                }
                if let Ok(resp) = http::parse_response(&buf[..used]) {
                    serial_println!("HTTP RX status={}", resp.status);
                    // Follow redirects up to 3 hops (absolute http:// or path Location)
                    if depth < 3 && http::is_redirect(resp.status) {
                        if let Some(loc) = http::redirect_location(&resp) {
                            serial_println!("HTTP redirect -> {}", loc);
                            if let Some(rest) = loc.strip_prefix("http://") {
                                let (nh, np) = match rest.find('/') {
                                    Some(i) => (&rest[..i], &rest[i..]),
                                    None => (rest, "/"),
                                };
                                if !nh.is_empty() {
                                    return http_get_depth(nh, np, depth + 1);
                                }
                            } else if loc.starts_with('/') {
                                return http_get_depth(host, loc, depth + 1);
                            }
                        }
                    }
                    let mut url = [0u8; 96];
                    let pref = b"http://";
                    let hb = host.as_bytes();
                    let pb = path.as_bytes();
                    let mut n = 0;
                    url[n..n + pref.len()].copy_from_slice(pref);
                    n += pref.len();
                    let ht = hb.len().min(40);
                    url[n..n + ht].copy_from_slice(&hb[..ht]);
                    n += ht;
                    let pt = pb.len().min(40);
                    url[n..n + pt].copy_from_slice(&pb[..pt]);
                    n += pt;
                    let url_s = core::str::from_utf8(&url[..n]).unwrap_or("http://");
                    console::note_http(url_s, resp.status, &buf[..used]);
                    // Graceful close: ACK received payload + FIN
                    let seq_fin = seq1.wrapping_add(req.len() as u32);
                    let ack_fin = ack1.wrapping_add(payload.len() as u32);
                    if let Some(flen) = build_tcp4(
                        &mut frame,
                        &src_mac,
                        &gw_mac,
                        src_ip,
                        dst_ip,
                        sport,
                        dport,
                        seq_fin,
                        ack_fin,
                        0x11, // ACK+FIN
                        &[],
                    ) {
                        let _ = e1000::send(&frame[..flen]);
                    }
                    return Some(resp.status);
                }
            }
        }
    }
    if used > 0 {
        serial_println!("HTTP RX partial {} bytes (no complete headers)", used);
    } else {
        serial_println!("HTTP RX none");
    }
    None
}
