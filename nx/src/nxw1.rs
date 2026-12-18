//! NXW1 web memory reader (V11 METHOD_LV / nxweb.py).

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use crate::sha256::sha256;

pub const MAGIC: &[u8; 4] = b"NXW1";
pub const HEADER_LEN: usize = 4 + 4 + 4 + 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebRecord {
    pub url: String,
    pub sentence: String,
}

#[derive(Debug, Clone)]
pub struct Nxw1Memory {
    pub base: Vec<u8>,
    pub records: Vec<WebRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxw1Error {
    TooShort,
    BadMagic,
    BadLens,
    BadDigest,
    Truncated,
    BadUtf8,
    TrailingBytes,
}

fn u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

pub fn unpack(raw: &[u8]) -> Result<Nxw1Memory, Nxw1Error> {
    if raw.len() < HEADER_LEN {
        return Err(Nxw1Error::TooShort);
    }
    if &raw[0..4] != MAGIC {
        return Err(Nxw1Error::BadMagic);
    }
    let base_len = u32_le(&raw[4..8]) as usize;
    let payload_len = u32_le(&raw[8..12]) as usize;
    let digest = &raw[12..44];
    let data = &raw[HEADER_LEN..];
    if data.len() != base_len + payload_len {
        return Err(Nxw1Error::BadLens);
    }
    if sha256(data) != digest {
        return Err(Nxw1Error::BadDigest);
    }
    let base = data[..base_len].to_vec();
    let payload = &data[base_len..];
    if payload.len() < 4 {
        return Err(Nxw1Error::Truncated);
    }
    let count = u32_le(&payload[0..4]) as usize;
    let mut pos = 4usize;
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        let mut row = [String::new(), String::new()];
        for slot in &mut row {
            if pos + 4 > payload.len() {
                return Err(Nxw1Error::Truncated);
            }
            let size = u32_le(&payload[pos..pos + 4]) as usize;
            pos += 4;
            if pos + size > payload.len() {
                return Err(Nxw1Error::Truncated);
            }
            let s = core::str::from_utf8(&payload[pos..pos + size]).map_err(|_| Nxw1Error::BadUtf8)?;
            *slot = String::from(s);
            pos += size;
        }
        records.push(WebRecord {
            url: row[0].clone(),
            sentence: row[1].clone(),
        });
    }
    if pos != payload.len() {
        return Err(Nxw1Error::TrailingBytes);
    }
    Ok(Nxw1Memory { base, records })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_NX-WEB_V11_TEST")
            .join(name)
    }

    #[test]
    fn unpack_web_memory() {
        let blob = fs::read(fixture("NX_MEMORY_WEB.nxm")).expect("web");
        let mem = unpack(&blob).expect("unpack");
        assert!(!mem.base.is_empty());
        assert!(!mem.records.is_empty());
        assert!(mem.records.iter().any(|r| r.url.starts_with("http")));
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture("NX_MEMORY_WEB.nxm")).expect("web");
        blob[HEADER_LEN + 8] ^= 1;
        assert!(matches!(unpack(&blob), Err(Nxw1Error::BadDigest)));
    }
}
