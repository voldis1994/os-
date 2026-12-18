//! DNS A-record response parse (shared with kernel helper semantics).

#![cfg(feature = "alloc")]

fn read_u16_be(b: &[u8]) -> u16 {
    ((b[0] as u16) << 8) | b[1] as u16
}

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

pub fn parse_a_record(msg: &[u8]) -> Option<(u16, [u8; 4])> {
    if msg.len() < 12 {
        return None;
    }
    let id = read_u16_be(&msg[0..2]);
    let flags = read_u16_be(&msg[2..4]);
    if flags & 0x8000 == 0 || flags & 0x000F != 0 {
        return None;
    }
    let qd = read_u16_be(&msg[4..6]) as usize;
    let an = read_u16_be(&msg[6..8]) as usize;
    let mut p = 12usize;
    for _ in 0..qd {
        p = skip_name(msg, p)?;
        if p + 4 > msg.len() {
            return None;
        }
        p += 4;
    }
    for _ in 0..an {
        p = skip_name(msg, p)?;
        if p + 10 > msg.len() {
            return None;
        }
        let rtype = read_u16_be(&msg[p..p + 2]);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_compressed_a() {
        // id=0x1234, response, qd=1 an=1
        // qname example.com, A IN
        // aname pointer to 0x0c, A IN ttl, rdlen 4, 93.184.216.34
        let msg: [u8; 45] = [
            0x12, 0x34, 0x81, 0x80, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x07, b'e',
            b'x', b'a', b'm', b'p', b'l', b'e', 0x03, b'c', b'o', b'm', 0x00, 0x00, 0x01, 0x00,
            0x01, 0xc0, 0x0c, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3c, 0x00, 0x04, 93, 184,
            216, 34,
        ];
        let (id, ip) = parse_a_record(&msg).expect("parse");
        assert_eq!(id, 0x1234);
        assert_eq!(ip, [93, 184, 216, 34]);
    }
}
