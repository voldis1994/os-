//! NXE8 genesis macros (V8) — II envelope over NXE7 base.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::envelope::{self, EnvelopeError};
use crate::nxe7::{self, Nxe7Memory};

pub const MAGIC: &[u8; 4] = b"NXE8";

#[derive(Debug, Clone)]
pub struct Nxe8Memory {
    pub base: Nxe7Memory,
    pub macros: BTreeMap<u8, (u8, Vec<u8>)>,
    pub learned: BTreeMap<u16, Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxe8Error {
    Envelope(EnvelopeError),
    BadBase,
    Truncated,
    TrailingBytes,
}

impl From<EnvelopeError> for Nxe8Error {
    fn from(e: EnvelopeError) -> Self {
        Nxe8Error::Envelope(e)
    }
}

pub fn unpack(raw: &[u8]) -> Result<Nxe8Memory, Nxe8Error> {
    let (base_raw, p) = envelope::split_ii(raw, MAGIC)?;
    let base = nxe7::unpack(base_raw).map_err(|_| Nxe8Error::BadBase)?;
    if p.len() < 2 {
        return Err(Nxe8Error::Truncated);
    }
    let mut i = 0usize;
    let nm = u16::from_le_bytes([p[i], p[i + 1]]) as usize;
    i += 2;
    let mut macros = BTreeMap::new();
    for _ in 0..nm {
        if i + 3 > p.len() {
            return Err(Nxe8Error::Truncated);
        }
        let op = p[i];
        let arity = p[i + 1];
        let l = p[i + 2] as usize;
        i += 3;
        if i + l > p.len() {
            return Err(Nxe8Error::Truncated);
        }
        macros.insert(op, (arity, p[i..i + l].to_vec()));
        i += l;
    }
    if i + 2 > p.len() {
        return Err(Nxe8Error::Truncated);
    }
    let nl = u16::from_le_bytes([p[i], p[i + 1]]) as usize;
    i += 2;
    let mut learned = BTreeMap::new();
    for _ in 0..nl {
        if i + 3 > p.len() {
            return Err(Nxe8Error::Truncated);
        }
        let ident = u16::from_le_bytes([p[i], p[i + 1]]);
        let l = p[i + 2] as usize;
        i += 3;
        if i + l > p.len() {
            return Err(Nxe8Error::Truncated);
        }
        learned.insert(ident, p[i..i + l].to_vec());
        i += l;
    }
    if i != p.len() {
        return Err(Nxe8Error::TrailingBytes);
    }
    Ok(Nxe8Memory {
        base,
        macros,
        learned,
    })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_GENESIS_V8_TEST/NX_MEMORY_V8.nxm")
    }

    #[test]
    fn unpack_v8() {
        let blob = fs::read(fixture()).expect("v8");
        let mem = unpack(&blob).expect("unpack");
        assert!(!mem.base.programs.is_empty() || !mem.macros.is_empty() || !mem.learned.is_empty());
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture()).expect("v8");
        blob[50] ^= 1;
        assert!(matches!(
            unpack(&blob),
            Err(Nxe8Error::Envelope(EnvelopeError::BadDigest))
        ));
    }
}
