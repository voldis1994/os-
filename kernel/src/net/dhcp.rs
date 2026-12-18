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
