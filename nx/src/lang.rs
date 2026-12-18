//! NX-LANG v1 codec (§10) — compact symbols + typed records, not an LLM tokenizer.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecError {
    Truncated,
    InvalidOpcode(u8),
    Overflow,
    InvalidUtf8,
    TooLong,
}

pub const OP_UNICODE: u8 = 0x80;
pub const OP_CONCEPT: u8 = 0x81;
pub const OP_RELATION: u8 = 0x82;
pub const OP_SINT: u8 = 0x83;
pub const OP_UINT: u8 = 0x84;
pub const OP_UTF8: u8 = 0x87;
pub const OP_BOOL: u8 = 0x8C;
pub const OP_NULL: u8 = 0x8D;

#[derive(Debug, Clone, PartialEq)]
pub enum NxValue {
    Null,
    Bool(bool),
    Uint(u64),
    Sint(i64),
    Ascii(u8),
    Unicode(u32),
    Concept(u64),
    Relation(u64),
    #[cfg(feature = "std")]
    Utf8(String),
}

pub fn encode_uleb128(mut v: u64, out: &mut [u8]) -> Result<usize, CodecError> {
    let mut n = 0;
    loop {
        if n >= out.len() {
            return Err(CodecError::Overflow);
        }
        let mut b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            b |= 0x80;
        }
        out[n] = b;
        n += 1;
        if v == 0 {
            break;
        }
    }
    Ok(n)
}

pub fn decode_uleb128(input: &[u8]) -> Result<(u64, usize), CodecError> {
    let mut result: u64 = 0;
    let mut shift = 0;
    for (i, &b) in input.iter().enumerate() {
        if shift >= 64 {
            return Err(CodecError::Overflow);
        }
        result |= ((b & 0x7F) as u64) << shift;
        if b & 0x80 == 0 {
            return Ok((result, i + 1));
        }
        shift += 7;
    }
    Err(CodecError::Truncated)
}

pub fn encode_uint(v: u64, out: &mut [u8]) -> Result<usize, CodecError> {
    if out.is_empty() {
        return Err(CodecError::Overflow);
    }
    out[0] = OP_UINT;
    let n = encode_uleb128(v, &mut out[1..])?;
    Ok(1 + n)
}

pub fn encode_char(c: char, out: &mut [u8]) -> Result<usize, CodecError> {
    let u = c as u32;
    if u <= 0x7F {
        if out.is_empty() {
            return Err(CodecError::Overflow);
        }
        out[0] = u as u8;
        return Ok(1);
    }
    if out.is_empty() {
        return Err(CodecError::Overflow);
    }
    out[0] = OP_UNICODE;
    let n = encode_uleb128(u as u64, &mut out[1..])?;
    Ok(1 + n)
}

pub fn decode_value(input: &[u8]) -> Result<(NxValue, usize), CodecError> {
    if input.is_empty() {
        return Err(CodecError::Truncated);
    }
    let op = input[0];
    if op <= 0x7F {
        return Ok((NxValue::Ascii(op), 1));
    }
    match op {
        OP_NULL => Ok((NxValue::Null, 1)),
        OP_BOOL => {
            if input.len() < 2 {
                return Err(CodecError::Truncated);
            }
            Ok((NxValue::Bool(input[1] != 0), 2))
        }
        OP_UINT => {
            let (v, n) = decode_uleb128(&input[1..])?;
            Ok((NxValue::Uint(v), 1 + n))
        }
        OP_SINT => {
            let (v, n) = decode_uleb128(&input[1..])?;
            let s = ((v >> 1) as i64) ^ -((v & 1) as i64);
            Ok((NxValue::Sint(s), 1 + n))
        }
        OP_UNICODE => {
            let (v, n) = decode_uleb128(&input[1..])?;
            if v > 0x10FFFF {
                return Err(CodecError::Overflow);
            }
            Ok((NxValue::Unicode(v as u32), 1 + n))
        }
        OP_CONCEPT => {
            let (v, n) = decode_uleb128(&input[1..])?;
            Ok((NxValue::Concept(v), 1 + n))
        }
        OP_RELATION => {
            let (v, n) = decode_uleb128(&input[1..])?;
            Ok((NxValue::Relation(v), 1 + n))
        }
        #[cfg(feature = "std")]
        OP_UTF8 => {
            let (len, n) = decode_uleb128(&input[1..])?;
            let start = 1 + n;
            let end = start
                .checked_add(len as usize)
                .ok_or(CodecError::Overflow)?;
            if end > input.len() {
                return Err(CodecError::Truncated);
            }
            let s = core::str::from_utf8(&input[start..end]).map_err(|_| CodecError::InvalidUtf8)?;
            Ok((NxValue::Utf8(s.to_string()), end))
        }
        #[cfg(not(feature = "std"))]
        OP_UTF8 => Err(CodecError::TooLong),
        other => Err(CodecError::InvalidOpcode(other)),
    }
}

#[cfg(feature = "std")]
pub fn encode_utf8_string(s: &str, out: &mut Vec<u8>) -> Result<(), CodecError> {
    out.push(OP_UTF8);
    let mut tmp = [0u8; 10];
    let n = encode_uleb128(s.len() as u64, &mut tmp)?;
    out.extend_from_slice(&tmp[..n]);
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_ascii() {
        let mut buf = [0u8; 8];
        let n = encode_char('A', &mut buf).unwrap();
        let (v, m) = decode_value(&buf[..n]).unwrap();
        assert_eq!(v, NxValue::Ascii(b'A'));
        assert_eq!(m, 1);
    }

    #[test]
    fn roundtrip_latvian_a() {
        let mut buf = [0u8; 16];
        let n = encode_char('ā', &mut buf).unwrap();
        let (v, _) = decode_value(&buf[..n]).unwrap();
        assert_eq!(v, NxValue::Unicode('ā' as u32));
    }

    #[test]
    fn roundtrip_uint_150() {
        let mut buf = [0u8; 16];
        let n = encode_uint(150, &mut buf).unwrap();
        assert_eq!(&buf[..n], &[0x84, 0x96, 0x01]);
        let (v, _) = decode_value(&buf[..n]).unwrap();
        assert_eq!(v, NxValue::Uint(150));
    }

    #[test]
    fn reject_invalid_opcode() {
        assert_eq!(
            decode_value(&[0xFE]).unwrap_err(),
            CodecError::InvalidOpcode(0xFE)
        );
    }

    #[test]
    fn utf8_string_roundtrip() {
        let mut out = Vec::new();
        encode_utf8_string("CPU", &mut out).unwrap();
        let (v, _) = decode_value(&out).unwrap();
        assert_eq!(v, NxValue::Utf8("CPU".into()));
    }
}
