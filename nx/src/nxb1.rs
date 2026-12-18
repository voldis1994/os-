//! NXB1 bytecode unpack (V10 nxvm.py) — no host eval of untrusted ops in kernel.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

pub const MAGIC: &[u8; 4] = b"NXB1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instr {
    pub op: u8,
    pub name: String,
    pub arity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nxb1Error {
    TooShort,
    BadMagic,
    BadOpcode,
    Truncated,
    BadUtf8,
    TrailingBytes,
}

pub fn unpack(raw: &[u8]) -> Result<Vec<Instr>, Nxb1Error> {
    if raw.len() < 6 {
        return Err(Nxb1Error::TooShort);
    }
    if &raw[0..4] != MAGIC {
        return Err(Nxb1Error::BadMagic);
    }
    let count = u16::from_le_bytes([raw[4], raw[5]]) as usize;
    let mut i = 6usize;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        if i + 3 > raw.len() {
            return Err(Nxb1Error::Truncated);
        }
        let op = raw[i];
        let l = raw[i + 1] as usize;
        let n = raw[i + 2];
        i += 3;
        if op > 1 || (op == 0 && n != 0) {
            return Err(Nxb1Error::BadOpcode);
        }
        if i + l > raw.len() {
            return Err(Nxb1Error::Truncated);
        }
        let name = core::str::from_utf8(&raw[i..i + l]).map_err(|_| Nxb1Error::BadUtf8)?;
        i += l;
        out.push(Instr {
            op,
            name: String::from(name),
            arity: n,
        });
    }
    if i != raw.len() {
        return Err(Nxb1Error::TrailingBytes);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "std")]
    #[test]
    fn unpack_open_fixture() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_BROWSER_V10_TEST/generated/open.nxb");
        let blob = std::fs::read(path).expect("open.nxb");
        let ins = unpack(&blob).expect("unpack");
        assert!(!ins.is_empty());
        assert!(ins.iter().any(|i| i.op == 1));
    }

    #[test]
    fn pack_like_roundtrip_manual() {
        // NXB1 + count=2: input key "x", call print_text arity 1
        let mut b = Vec::new();
        b.extend_from_slice(b"NXB1");
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&[0, 1, 0]);
        b.push(b'x');
        let name = b"print_text";
        b.extend_from_slice(&[1, name.len() as u8, 1]);
        b.extend_from_slice(name);
        let ins = unpack(&b).expect("unpack");
        assert_eq!(ins.len(), 2);
        assert_eq!(ins[0].op, 0);
        assert_eq!(ins[0].name, "x");
        assert_eq!(ins[1].name, "print_text");
        assert_eq!(ins[1].arity, 1);
    }
}
