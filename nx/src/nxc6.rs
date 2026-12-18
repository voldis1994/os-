//! NXC6 curiosity models (V6) — envelope over NXR5 base.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::envelope::{self, EnvelopeError};
use crate::nxr5::{self, Nxr5Memory};

pub const MAGIC: &[u8; 4] = b"NXC6";

#[derive(Debug, Clone)]
pub struct Model {
    pub rule_index: u8,
    pub evidence: Vec<(u8, u8)>,
}

#[derive(Debug, Clone)]
pub struct Nxc6Memory {
    pub base: Nxr5Memory,
    pub models: BTreeMap<u16, Model>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxc6Error {
    Envelope(EnvelopeError),
    BadBase,
    Truncated,
    BadRecord,
    TrailingBytes,
}

impl From<EnvelopeError> for Nxc6Error {
    fn from(e: EnvelopeError) -> Self {
        Nxc6Error::Envelope(e)
    }
}

pub fn unpack(raw: &[u8]) -> Result<Nxc6Memory, Nxc6Error> {
    let (base_raw, p) = envelope::split_qq(raw, MAGIC)?;
    let base = nxr5::unpack(base_raw).map_err(|_| Nxc6Error::BadBase)?;
    if p.len() < 4 {
        return Err(Nxc6Error::Truncated);
    }
    let n = u32::from_le_bytes([p[0], p[1], p[2], p[3]]) as usize;
    let mut i = 4usize;
    let mut models = BTreeMap::new();
    for _ in 0..n {
        if i + 5 > p.len() {
            return Err(Nxc6Error::Truncated);
        }
        let world = u16::from_le_bytes([p[i], p[i + 1]]);
        let rule_index = p[i + 2];
        let nn = u16::from_le_bytes([p[i + 3], p[i + 4]]) as usize;
        i += 5;
        if rule_index as usize >= base.rules.len() || models.contains_key(&world) || nn > 256 {
            return Err(Nxc6Error::BadRecord);
        }
        if i + 2 * nn > p.len() {
            return Err(Nxc6Error::Truncated);
        }
        let mut evidence = Vec::with_capacity(nn);
        for _ in 0..nn {
            evidence.push((p[i], p[i + 1]));
            i += 2;
        }
        models.insert(
            world,
            Model {
                rule_index,
                evidence,
            },
        );
    }
    if i != p.len() {
        return Err(Nxc6Error::TrailingBytes);
    }
    Ok(Nxc6Memory { base, models })
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_CURIOSITY_CORE_V6/NX_MEMORY_V6.nxm")
    }

    #[test]
    fn unpack_v6() {
        let blob = fs::read(fixture()).expect("v6");
        let mem = unpack(&blob).expect("unpack");
        assert!(!mem.base.logic.brain.words.is_empty());
        assert!(!mem.models.is_empty());
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture()).expect("v6");
        blob[60] ^= 1;
        assert!(matches!(
            unpack(&blob),
            Err(Nxc6Error::Envelope(EnvelopeError::BadDigest))
        ));
    }
}
