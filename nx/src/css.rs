//! Minimal CSS property extract (C08) — color/background-color only.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decl {
    pub property: String,
    pub value: String,
}

/// Parse simple `prop: value;` declarations from a style attribute or rule body.
pub fn parse_declarations(block: &str) -> Vec<Decl> {
    let mut out = Vec::new();
    for part in block.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once(':') else {
            continue;
        };
        let property = k.trim().to_ascii_lowercase();
        let value = String::from(v.trim());
        if property == "color" || property == "background-color" || property == "background" {
            out.push(Decl { property, value });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_color() {
        let d = parse_declarations("color: #0af; background-color: rgb(0,0,0)");
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].property, "color");
        assert_eq!(d[0].value, "#0af");
    }
}
