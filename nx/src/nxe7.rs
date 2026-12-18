//! NXE7 evolution programs (V7) — envelope over NXC6 base.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::envelope::{self, EnvelopeError};
use crate::nxc6::{self, Nxc6Memory};

pub const MAGIC: &[u8; 4] = b"NXE7";

#[derive(Debug, Clone)]
pub struct Program {
    pub kind: u8,
    pub code: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Nxe7Memory {
    pub base: Nxc6Memory,
    pub programs: BTreeMap<u16, Program>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxe7Error {
    Envelope(EnvelopeError),
    BadBase,
    Truncated,
    BadEntry,
    TrailingBytes,
}

impl From<EnvelopeError> for Nxe7Error {
    fn from(e: EnvelopeError) -> Self {
        Nxe7Error::Envelope(e)
    }
}

pub fn unpack(raw: &[u8]) -> Result<Nxe7Memory, Nxe7Error> {
    let (base_raw, p) = envelope::split_qq(raw, MAGIC)?;
    let base = nxc6::unpack(base_raw).map_err(|_| Nxe7Error::BadBase)?;
    if p.len() < 4 {
        return Err(Nxe7Error::Truncated);
    }
    let n = u32::from_le_bytes([p[0], p[1], p[2], p[3]]) as usize;
    let mut i = 4usize;
    let mut programs = BTreeMap::new();
    for _ in 0..n {
        if i + 5 > p.len() {
            return Err(Nxe7Error::Truncated);
        }
        let ident = u16::from_le_bytes([p[i], p[i + 1]]);
        let kind = p[i + 2];
        let l = u16::from_le_bytes([p[i + 3], p[i + 4]]) as usize;
        i += 5;
        if programs.contains_key(&ident) || (kind != 0 && kind != 1) || l < 1 {
            return Err(Nxe7Error::BadEntry);
        }
        if i + l > p.len() {
            return Err(Nxe7Error::Truncated);
        }
        let code = p[i..i + l].to_vec();
        i += l;
        programs.insert(ident, Program { kind, code });
    }
    if i != p.len() {
        return Err(Nxe7Error::TrailingBytes);
    }
    Ok(Nxe7Memory { base, programs })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_SELF_EVOLUTION_CORE_V7/NX_MEMORY_V7.nxm")
    }

    #[test]
    fn unpack_v7() {
        let blob = fs::read(fixture()).expect("v7");
        let mem = unpack(&blob).expect("unpack");
        assert!(!mem.programs.is_empty());
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture()).expect("v7");
        blob[60] ^= 1;
        assert!(matches!(
            unpack(&blob),
            Err(Nxe7Error::Envelope(EnvelopeError::BadDigest))
        ));
    }
}
