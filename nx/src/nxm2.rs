//! NXM2 memory snapshot reader (V2 METHOD_LV / nx_scale.py).

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::sha256::sha256;

pub const MAGIC: &[u8; 4] = b"NXM2";
pub const HEADER_LEN: usize = 4 + 8 + 32;

#[derive(Debug, Clone)]
pub struct Nxm2Brain {
    pub tokens: u64,
    pub words: Vec<String>,
    pub docs: BTreeMap<[u8; 32], String>,
    /// Per-word edges: context_code -> weight (context = 2*id + direction).
    pub edges: Vec<BTreeMap<u32, u32>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxm2Error {
    TooShort,
    BadMagic,
    BadPayloadLen,
    BadDigest,
    Truncated,
    BadUtf8,
    DuplicateWord,
    BadEdge,
    TrailingBytes,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Nxm2Error> {
        if self.i + n > self.b.len() {
            return Err(Nxm2Error::Truncated);
        }
        let p = self.i;
        self.i += n;
        Ok(&self.b[p..self.i])
    }

    fn v(&mut self) -> Result<u64, Nxm2Error> {
        let mut n: u64 = 0;
        for k in 0..10 {
            let x = self.take(1)?[0];
            n |= ((x & 127) as u64) << (k * 7);
            if x < 128 {
                return Ok(n);
            }
        }
        Err(Nxm2Error::Truncated)
    }
}

fn u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

pub fn unpack(raw: &[u8]) -> Result<Nxm2Brain, Nxm2Error> {
    if raw.len() < HEADER_LEN {
        return Err(Nxm2Error::TooShort);
    }
    if &raw[0..4] != MAGIC {
        return Err(Nxm2Error::BadMagic);
    }
    let n = u64_le(&raw[4..12]) as usize;
    let digest = &raw[12..44];
    let payload = &raw[HEADER_LEN..];
    if payload.len() != n {
        return Err(Nxm2Error::BadPayloadLen);
    }
    if sha256(payload) != digest {
        return Err(Nxm2Error::BadDigest);
    }
    let mut r = Reader { b: payload, i: 0 };
    let nw = r.v()? as usize;
    let tokens = r.v()?;
    let nd = r.v()? as usize;
    let mut docs = BTreeMap::new();
    for _ in 0..nd {
        let mut h = [0u8; 32];
        h.copy_from_slice(r.take(32)?);
        let name_len = r.v()? as usize;
        let name = core::str::from_utf8(r.take(name_len)?).map_err(|_| Nxm2Error::BadUtf8)?;
        docs.insert(h, String::from(name));
    }
    let mut words = Vec::with_capacity(nw);
    let mut seen = BTreeMap::new();
    for _ in 0..nw {
        let wl = r.v()? as usize;
        let w = core::str::from_utf8(r.take(wl)?).map_err(|_| Nxm2Error::BadUtf8)?;
        if seen.insert(String::from(w), words.len()).is_some() {
            return Err(Nxm2Error::DuplicateWord);
        }
        words.push(String::from(w));
    }
    if words.len() != nw {
        return Err(Nxm2Error::DuplicateWord);
    }
    let mut edges = Vec::with_capacity(nw);
    for _ in 0..nw {
        let mut es = BTreeMap::new();
        let mut last: i64 = -1;
        let count = r.v()? as usize;
        for _ in 0..count {
            let delta = r.v()?;
            let k = (last + delta as i64) as u32;
            let v = r.v()? as u32;
            if (k as i64) <= last || (k as usize) >= 2 * nw || v == 0 {
                return Err(Nxm2Error::BadEdge);
            }
            es.insert(k, v);
            last = k as i64;
        }
        edges.push(es);
    }
    if r.i != payload.len() {
        return Err(Nxm2Error::TrailingBytes);
    }
    Ok(Nxm2Brain {
        tokens,
        words,
        docs,
        edges,
    })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_NATIVE_MEMORY_V2/NX_MEMORY.nxm")
    }

    #[test]
    fn unpack_v2_fixture() {
        let blob = fs::read(fixture()).expect("fixture");
        assert_eq!(blob.len(), 1_050_060);
        let brain = unpack(&blob).expect("unpack");
        assert_eq!(brain.words.len(), 27_622);
        assert_eq!(brain.docs.len(), 6);
        assert!(!brain.edges.is_empty());
        assert!(brain.words.iter().any(|w| w == "earth" || w == "python"));
    }

    #[test]
    fn reject_bit_flip_v2() {
        let mut blob = fs::read(fixture()).expect("fixture");
        let mid = HEADER_LEN + 100;
        blob[mid] ^= 0x01;
        assert!(matches!(unpack(&blob), Err(Nxm2Error::BadDigest)));
    }
}
