//! Shared NX* snapshot envelope helpers (magic + lens + SHA-256).

#![cfg(feature = "alloc")]

use crate::sha256::sha256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeError {
    TooShort,
    BadMagic,
    BadLens,
    BadDigest,
}

/// `<4sQQ32s>` — NXR5/NXC6/NXE7 style.
pub fn split_qq<'a>(raw: &'a [u8], magic: &[u8; 4]) -> Result<(&'a [u8], &'a [u8]), EnvelopeError> {
    const H: usize = 4 + 8 + 8 + 32;
    if raw.len() < H {
        return Err(EnvelopeError::TooShort);
    }
    if &raw[0..4] != magic {
        return Err(EnvelopeError::BadMagic);
    }
    let nb = u64::from_le_bytes(raw[4..12].try_into().unwrap()) as usize;
    let np = u64::from_le_bytes(raw[12..20].try_into().unwrap()) as usize;
    let digest = &raw[20..52];
    let payload = &raw[H..];
    if payload.len() != nb.checked_add(np).ok_or(EnvelopeError::BadLens)? {
        return Err(EnvelopeError::BadLens);
    }
    if sha256(payload) != digest {
        return Err(EnvelopeError::BadDigest);
    }
    Ok((&payload[..nb], &payload[nb..]))
}

/// `<4sII32s>` — NXW1/NXE8 style.
pub fn split_ii<'a>(raw: &'a [u8], magic: &[u8; 4]) -> Result<(&'a [u8], &'a [u8]), EnvelopeError> {
    const H: usize = 4 + 4 + 4 + 32;
    if raw.len() < H {
        return Err(EnvelopeError::TooShort);
    }
    if &raw[0..4] != magic {
        return Err(EnvelopeError::BadMagic);
    }
    let nb = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
    let np = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
    let digest = &raw[12..44];
    let payload = &raw[H..];
    if payload.len() != nb.checked_add(np).ok_or(EnvelopeError::BadLens)? {
        return Err(EnvelopeError::BadLens);
    }
    if sha256(payload) != digest {
        return Err(EnvelopeError::BadDigest);
    }
    Ok((&payload[..nb], &payload[nb..]))
}
