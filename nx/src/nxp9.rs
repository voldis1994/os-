//! NXP9 program/browser planner memory (V9/V10) — II envelope.
//! Base may be NXE8 or a nested NXP9 (e.g. NX_MEMORY_BROWSER over BASE_V9).

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::envelope::{self, EnvelopeError};
use crate::nxe8::{self, Nxe8Memory};

pub const MAGIC: &[u8; 4] = b"NXP9";

#[derive(Debug, Clone)]
pub enum Nxp9Base {
    V8(Nxe8Memory),
    Nested(alloc::boxed::Box<Nxp9Memory>),
    Opaque(Vec<u8>),
}

#[derive(Debug, Clone)]
pub struct Nxp9Memory {
    pub base: Nxp9Base,
    pub records: Vec<Vec<String>>,
    pub programs: BTreeMap<String, Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxp9Error {
    Envelope(EnvelopeError),
    BadBase,
    Truncated,
    BadUtf8,
    TrailingBytes,
}

impl From<EnvelopeError> for Nxp9Error {
    fn from(e: EnvelopeError) -> Self {
        Nxp9Error::Envelope(e)
    }
}

pub fn unpack(raw: &[u8]) -> Result<Nxp9Memory, Nxp9Error> {
    unpack_depth(raw, 0)
}

fn unpack_depth(raw: &[u8], depth: u8) -> Result<Nxp9Memory, Nxp9Error> {
    if depth > 4 {
        return Err(Nxp9Error::BadBase);
    }
    let (base_raw, p) = envelope::split_ii(raw, MAGIC)?;
    let base = if base_raw.len() >= 4 && &base_raw[0..4] == b"NXE8" {
        Nxp9Base::V8(nxe8::unpack(base_raw).map_err(|_| Nxp9Error::BadBase)?)
    } else if base_raw.len() >= 4 && &base_raw[0..4] == MAGIC {
        Nxp9Base::Nested(alloc::boxed::Box::new(unpack_depth(base_raw, depth + 1)?))
    } else {
        Nxp9Base::Opaque(base_raw.to_vec())
    };
    if p.len() < 2 {
        return Err(Nxp9Error::Truncated);
    }
    let mut i = 0usize;
    let count = u16::from_le_bytes([p[i], p[i + 1]]) as usize;
    i += 2;
    let mut records = Vec::with_capacity(count);
    for _ in 0..count {
        if i + 2 > p.len() {
            return Err(Nxp9Error::Truncated);
        }
        let l = u16::from_le_bytes([p[i], p[i + 1]]) as usize;
        i += 2;
        if i + l > p.len() {
            return Err(Nxp9Error::Truncated);
        }
        let s = core::str::from_utf8(&p[i..i + l]).map_err(|_| Nxp9Error::BadUtf8)?;
        records.push(s.split('\t').map(String::from).collect());
        i += l;
    }
    if i + 2 > p.len() {
        return Err(Nxp9Error::Truncated);
    }
    let pc = u16::from_le_bytes([p[i], p[i + 1]]) as usize;
    i += 2;
    let mut programs = BTreeMap::new();
    for _ in 0..pc {
        if i + 3 > p.len() {
            return Err(Nxp9Error::Truncated);
        }
        let k = p[i] as usize;
        let l = u16::from_le_bytes([p[i + 1], p[i + 2]]) as usize;
        i += 3;
        if i + k + l > p.len() {
            return Err(Nxp9Error::Truncated);
        }
        let name = core::str::from_utf8(&p[i..i + k]).map_err(|_| Nxp9Error::BadUtf8)?;
        i += k;
        let code = p[i..i + l].to_vec();
        i += l;
        programs.insert(String::from(name), code);
    }
    if i != p.len() {
        return Err(Nxp9Error::TrailingBytes);
    }
    Ok(Nxp9Memory {
        base,
        records,
        programs,
    })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_BROWSER_V10_TEST")
            .join(name)
    }

    #[test]
    fn unpack_base_v9() {
        let blob = fs::read(fixture("BASE_V9.nxm")).expect("v9");
        let mem = unpack(&blob).expect("unpack");
        assert!(matches!(mem.base, Nxp9Base::V8(_)));
    }

    #[test]
    fn unpack_browser() {
        let blob = fs::read(fixture("NX_MEMORY_BROWSER.nxm")).expect("browser");
        let mem = unpack(&blob).expect("unpack");
        assert!(matches!(mem.base, Nxp9Base::Nested(_)));
        assert!(!mem.programs.is_empty() || !mem.records.is_empty());
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture("BASE_V9.nxm")).expect("v9");
        blob[50] ^= 1;
        assert!(matches!(
            unpack(&blob),
            Err(Nxp9Error::Envelope(EnvelopeError::BadDigest))
        ));
    }
}
