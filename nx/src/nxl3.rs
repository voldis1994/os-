//! NXL3 logic snapshot reader (V3 METHOD / nx_logic.py).
//! Header: magic + base_len + logic_len + SHA-256(payload); payload = NXM2blob + logic.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::nxm2::{self, Nxm2Brain};
use crate::sha256::sha256;

pub const MAGIC: &[u8; 4] = b"NXL3";
pub const HEADER_LEN: usize = 4 + 8 + 8 + 32;

/// Relations table order from nx_logic.py RELATIONS.
pub const RELATIONS: &[&str] = &["ir", "piemīt", "visiem piemīt", "riņķo ap"];

#[derive(Debug, Clone)]
pub struct DirectFact {
    pub subject_id: u32,
    pub relation_id: u32,
    pub object_id: u32,
    /// 0 = positive, 1 = negative (matches V3 sign encoding).
    pub sign: u8,
    pub source_ids: BTreeSet<u32>,
}

#[derive(Debug, Clone)]
pub struct Nxl3Logic {
    pub brain: Nxm2Brain,
    pub sources: Vec<(String, String)>,
    pub direct: Vec<DirectFact>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxl3Error {
    TooShort,
    BadMagic,
    BadLens,
    BadDigest,
    BadBase,
    Truncated,
    BadUtf8,
    BadFact,
    TrailingBytes,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Nxl3Error> {
        if self.i + n > self.b.len() {
            return Err(Nxl3Error::Truncated);
        }
        let p = self.i;
        self.i += n;
        Ok(&self.b[p..self.i])
    }
    fn v(&mut self) -> Result<u64, Nxl3Error> {
        let mut n: u64 = 0;
        for k in 0..10 {
            let x = self.take(1)?[0];
            n |= ((x & 127) as u64) << (k * 7);
            if x < 128 {
                return Ok(n);
            }
        }
        Err(Nxl3Error::Truncated)
    }
    fn string(&mut self) -> Result<String, Nxl3Error> {
        let n = self.v()? as usize;
        let s = core::str::from_utf8(self.take(n)?).map_err(|_| Nxl3Error::BadUtf8)?;
        Ok(String::from(s))
    }
}

fn u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

pub fn unpack(raw: &[u8]) -> Result<Nxl3Logic, Nxl3Error> {
    if raw.len() < HEADER_LEN {
        return Err(Nxl3Error::TooShort);
    }
    if &raw[0..4] != MAGIC {
        return Err(Nxl3Error::BadMagic);
    }
    let nb = u64_le(&raw[4..12]) as usize;
    let np = u64_le(&raw[12..20]) as usize;
    let digest = &raw[20..52];
    let payload = &raw[HEADER_LEN..];
    if payload.len() != nb + np {
        return Err(Nxl3Error::BadLens);
    }
    if sha256(payload) != digest {
        return Err(Nxl3Error::BadDigest);
    }
    // Embedded NXM2: full NXM2 file = header+payload OR just the NXM2 pack bytes?
    // Python: base=self.brain.pack() which IS full NXM2 (header+payload).
    let base_raw = &payload[..nb];
    let brain = nxm2::unpack(base_raw).map_err(|_| Nxl3Error::BadBase)?;
    let mut r = Reader {
        b: &payload[nb..],
        i: 0,
    };
    let ns = r.v()? as usize;
    let mut sources = Vec::with_capacity(ns);
    let mut seen_src = BTreeSet::new();
    for _ in 0..ns {
        let name = r.string()?;
        let group = r.string()?;
        if !seen_src.insert(name.clone()) {
            return Err(Nxl3Error::BadFact);
        }
        sources.push((name, group));
    }
    let nf = r.v()? as usize;
    let mut direct = Vec::with_capacity(nf);
    let mut seen_keys = BTreeSet::new();
    let nw = brain.words.len();
    for _ in 0..nf {
        let a = r.v()? as u32;
        let rel = r.v()? as u32;
        let z = r.v()? as u32;
        let s = r.v()? as u8;
        let key = (a, rel, z, s);
        if (a as usize) >= nw
            || (z as usize) >= nw
            || (rel as usize) >= RELATIONS.len()
            || s > 1
            || !seen_keys.insert(key)
        {
            return Err(Nxl3Error::BadFact);
        }
        let count = r.v()? as usize;
        let mut ss = BTreeSet::new();
        for _ in 0..count {
            let i = r.v()? as u32;
            if (i as usize) >= ns || !ss.insert(i) {
                return Err(Nxl3Error::BadFact);
            }
        }
        if ss.is_empty() || ss.len() != count {
            return Err(Nxl3Error::BadFact);
        }
        direct.push(DirectFact {
            subject_id: a,
            relation_id: rel,
            object_id: z,
            sign: s,
            source_ids: ss,
        });
    }
    if r.i != np {
        return Err(Nxl3Error::TrailingBytes);
    }
    Ok(Nxl3Logic {
        brain,
        sources,
        direct,
    })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_NATIVE_LOGIC_V3")
            .join(name)
    }

    #[test]
    fn unpack_nx_small() {
        let blob = fs::read(fixture("NX_SMALL.nxm")).expect("small");
        let logic = unpack(&blob).expect("unpack");
        assert!(!logic.brain.words.is_empty());
        assert!(!logic.direct.is_empty() || !logic.sources.is_empty());
    }

    #[test]
    fn unpack_v3_memory() {
        let blob = fs::read(fixture("NX_MEMORY_V3.nxm")).expect("v3");
        let logic = unpack(&blob).expect("unpack");
        assert!(logic.brain.words.len() > 1000);
        assert!(!logic.direct.is_empty());
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture("NX_SMALL.nxm")).expect("small");
        blob[HEADER_LEN + 50] ^= 1;
        assert!(matches!(unpack(&blob), Err(Nxl3Error::BadDigest)));
    }
}
