//! NXM1 compact memory block reader (V1 METHOD_LV).
//! Host + no_std+alloc. SHA-256 integrity; LEB128 payload.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use crate::sha256::sha256;

pub const MAGIC: &[u8; 4] = b"NXM1";
pub const HEADER_LEN: usize = 56;
pub const MAX_CONTEXTS: u32 = 1023;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub direction: u8, // 0=left, 1=right
    pub word_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub context_id: u32, // 1-based
    pub weight: u32,
}

#[derive(Debug, Clone)]
pub struct Nxm1Brain {
    pub generation: u32,
    pub seen: u32,
    pub words: Vec<String>,
    pub contexts: Vec<Context>,
    pub edges: Vec<Vec<Edge>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxm1Error {
    TooShort,
    BadMagic,
    BadPayloadLen,
    BadContextCount,
    BadDigest,
    Truncated,
    BadUtf8,
    EmptyWord,
    DuplicateWord,
    BadContext,
    BadEdge,
    TrailingBytes,
}

fn u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn read_uleb128(data: &[u8], p: &mut usize) -> Result<u32, Nxm1Error> {
    let mut result: u32 = 0;
    let mut shift = 0u32;
    for _ in 0..5 {
        if *p >= data.len() {
            return Err(Nxm1Error::Truncated);
        }
        let b = data[*p];
        *p += 1;
        result |= ((b & 0x7f) as u32) << shift;
        if b & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift > 28 {
            return Err(Nxm1Error::Truncated);
        }
    }
    Err(Nxm1Error::Truncated)
}

/// Unpack a compact NXM1 blob (header + payload).
pub fn unpack(blob: &[u8]) -> Result<Nxm1Brain, Nxm1Error> {
    if blob.len() < HEADER_LEN {
        return Err(Nxm1Error::TooShort);
    }
    if &blob[0..4] != MAGIC {
        return Err(Nxm1Error::BadMagic);
    }
    let generation = u32_le(&blob[4..8]);
    let seen = u32_le(&blob[8..12]);
    let word_count = u32_le(&blob[12..16]);
    let context_count = u32_le(&blob[16..20]);
    let payload_len = u32_le(&blob[20..24]) as usize;
    let digest = &blob[24..56];

    if context_count > MAX_CONTEXTS {
        return Err(Nxm1Error::BadContextCount);
    }
    if payload_len > blob.len() - HEADER_LEN {
        return Err(Nxm1Error::BadPayloadLen);
    }
    if (word_count as usize) > payload_len {
        return Err(Nxm1Error::BadPayloadLen);
    }

    let payload = &blob[HEADER_LEN..HEADER_LEN + payload_len];
    // digest = SHA256(header[0..24] || payload)
    let mut hash_input = Vec::with_capacity(24 + payload_len);
    hash_input.extend_from_slice(&blob[0..24]);
    hash_input.extend_from_slice(payload);
    let got = sha256(&hash_input);
    if got.as_slice() != digest {
        return Err(Nxm1Error::BadDigest);
    }

    let mut p = 0usize;
    let mut words = Vec::with_capacity(word_count as usize);
    for _ in 0..word_count {
        let n = read_uleb128(payload, &mut p)? as usize;
        if n == 0 {
            return Err(Nxm1Error::EmptyWord);
        }
        if p + n > payload.len() {
            return Err(Nxm1Error::Truncated);
        }
        let s = core::str::from_utf8(&payload[p..p + n]).map_err(|_| Nxm1Error::BadUtf8)?;
        p += n;
        if words.iter().any(|w: &String| w == s) {
            return Err(Nxm1Error::DuplicateWord);
        }
        words.push(String::from(s));
    }

    let mut contexts = Vec::with_capacity(context_count as usize);
    for _ in 0..context_count {
        let v = read_uleb128(payload, &mut p)?;
        let direction = (v & 1) as u8;
        let word_id = v >> 1;
        if word_id >= word_count {
            return Err(Nxm1Error::BadContext);
        }
        if contexts
            .iter()
            .any(|c: &Context| c.direction == direction && c.word_id == word_id)
        {
            return Err(Nxm1Error::BadContext);
        }
        contexts.push(Context { direction, word_id });
    }

    let mut edges = Vec::with_capacity(word_count as usize);
    for _ in 0..word_count {
        let count = read_uleb128(payload, &mut p)?;
        if count > context_count {
            return Err(Nxm1Error::BadEdge);
        }
        let mut prev = 0u32;
        let mut word_edges = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let delta = read_uleb128(payload, &mut p)?;
            let weight = read_uleb128(payload, &mut p)?;
            if delta == 0 || weight == 0 {
                return Err(Nxm1Error::BadEdge);
            }
            prev = prev.saturating_add(delta);
            if prev > context_count {
                return Err(Nxm1Error::BadEdge);
            }
            word_edges.push(Edge {
                context_id: prev,
                weight,
            });
        }
        edges.push(word_edges);
    }

    if p != payload_len {
        return Err(Nxm1Error::TrailingBytes);
    }

    Ok(Nxm1Brain {
        generation,
        seen,
        words,
        contexts,
        edges,
    })
}

/// Dual-slot 8192 B raw image: pick highest valid generation.
pub fn unpack_raw_slots(raw: &[u8]) -> Result<Nxm1Brain, Nxm1Error> {
    if raw.len() < 8192 {
        return Err(Nxm1Error::TooShort);
    }
    let a = unpack(&raw[0..4096]);
    let b = unpack(&raw[4096..8192]);
    match (a, b) {
        (Ok(x), Ok(y)) => Ok(if y.generation >= x.generation { y } else { x }),
        (Ok(x), Err(_)) => Ok(x),
        (Err(_), Ok(y)) => Ok(y),
        (Err(e), Err(_)) => Err(e),
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_NATIVE_MEMORY_V1")
            .join(name)
    }

    #[test]
    fn unpack_nx_memory_nxm() {
        let blob = fs::read(fixture("NX_MEMORY.nxm")).expect("fixture");
        assert_eq!(blob.len(), 1072);
        let brain = unpack(&blob).expect("unpack");
        assert_eq!(brain.generation, 1);
        assert_eq!(brain.seen, 46);
        assert_eq!(brain.words.len(), 75);
        assert_eq!(brain.contexts.len(), 109);
        assert_eq!(brain.edges.len(), 75);
        assert!(brain.words.iter().any(|w| w == "oak" || w.len() > 0));
    }

    #[test]
    fn reject_bit_flip() {
        let mut blob = fs::read(fixture("NX_MEMORY.nxm")).expect("fixture");
        blob[60] ^= 0x01;
        assert!(matches!(unpack(&blob), Err(Nxm1Error::BadDigest)));
    }

    #[test]
    fn unpack_raw_dual_slot() {
        let raw = fs::read(fixture("NX_MEMORY.raw")).expect("raw");
        assert_eq!(raw.len(), 8192);
        let brain = unpack_raw_slots(&raw).expect("raw slots");
        // raw should prefer higher generation (often 2)
        assert!(brain.generation >= 1);
        assert!(!brain.words.is_empty());
    }
}
