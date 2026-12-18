//! NXR5 self-learning rules snapshot (V5 / nx_rules.py).

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::vec::Vec;

use crate::nxl3::{self, Nxl3Logic};
use crate::sha256::sha256;

pub const MAGIC: &[u8; 4] = b"NXR5";
pub const HEADER_LEN: usize = 4 + 8 + 8 + 32;

#[derive(Debug, Clone)]
pub struct Rule {
    pub kind: u32,
    pub p: u32,
    pub q: u32,
    pub head: u32,
    pub sign: u8,
    pub pos_examples: u32,
    pub neg_examples: u32,
}

#[derive(Debug, Clone)]
pub struct Nxr5Memory {
    pub logic: Nxl3Logic,
    pub rules: Vec<Rule>,
    pub facts: Vec<(u32, u32, u32, u8)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxr5Error {
    TooShort,
    BadMagic,
    BadLens,
    BadDigest,
    BadBase,
    Truncated,
    BadRule,
    BadFact,
    TrailingBytes,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn v(&mut self) -> Result<u64, Nxr5Error> {
        let mut n: u64 = 0;
        for k in 0..10 {
            if self.i >= self.b.len() {
                return Err(Nxr5Error::Truncated);
            }
            let x = self.b[self.i];
            self.i += 1;
            n |= ((x & 127) as u64) << (k * 7);
            if x < 128 {
                return Ok(n);
            }
        }
        Err(Nxr5Error::Truncated)
    }
}

fn u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

pub fn unpack(raw: &[u8]) -> Result<Nxr5Memory, Nxr5Error> {
    if raw.len() < HEADER_LEN {
        return Err(Nxr5Error::TooShort);
    }
    if &raw[0..4] != MAGIC {
        return Err(Nxr5Error::BadMagic);
    }
    let nb = u64_le(&raw[4..12]) as usize;
    let np = u64_le(&raw[12..20]) as usize;
    let digest = &raw[20..52];
    let payload = &raw[HEADER_LEN..];
    if payload.len() != nb + np {
        return Err(Nxr5Error::BadLens);
    }
    if sha256(payload) != digest {
        return Err(Nxr5Error::BadDigest);
    }
    let logic = nxl3::unpack(&payload[..nb]).map_err(|_| Nxr5Error::BadBase)?;
    let mut r = Reader {
        b: &payload[nb..],
        i: 0,
    };
    let nwords = logic.brain.words.len();
    let nr = r.v()? as usize;
    let mut rules = Vec::with_capacity(nr);
    for _ in 0..nr {
        let k = r.v()? as u32;
        let a = r.v()? as u32;
        let b = r.v()? as u32;
        let c = r.v()? as u32;
        let s = r.v()? as u8;
        let nt = r.v()? as u32;
        let nv = r.v()? as u32;
        if k > 3 || a as usize >= nwords || b as usize >= nwords || c as usize >= nwords || s > 1 || nt < 1 || nv < 1
        {
            return Err(Nxr5Error::BadRule);
        }
        rules.push(Rule {
            kind: k,
            p: a,
            q: b,
            head: c,
            sign: s,
            pos_examples: nt,
            neg_examples: nv,
        });
    }
    let count = r.v()? as usize;
    let mut facts = Vec::with_capacity(count);
    for _ in 0..count {
        let a = r.v()? as u32;
        let b = r.v()? as u32;
        let c = r.v()? as u32;
        let s = r.v()? as u8;
        if a as usize >= nwords || b as usize >= nwords || c as usize >= nwords || s > 1 {
            return Err(Nxr5Error::BadFact);
        }
        facts.push((a, b, c, s));
    }
    if facts.len() != count || r.i != np {
        return Err(Nxr5Error::TrailingBytes);
    }
    Ok(Nxr5Memory {
        logic,
        rules,
        facts,
    })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_SELF_LEARNING_LOGIC_V5/NX_MEMORY_V5.nxm")
    }

    #[test]
    fn unpack_v5() {
        let blob = fs::read(fixture()).expect("v5");
        let mem = unpack(&blob).expect("unpack");
        assert!(!mem.logic.brain.words.is_empty());
        assert!(!mem.rules.is_empty() || !mem.facts.is_empty());
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture()).expect("v5");
        blob[HEADER_LEN + 20] ^= 1;
        assert!(matches!(unpack(&blob), Err(Nxr5Error::BadDigest)));
    }
}
