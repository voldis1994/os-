//! Extract type_of claims from free text (EN/LV) for web research ingest.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

/// Find "subject is a type of object" / LV "ir veids" style claims in `text`.
pub fn extract_type_of_claims(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in text.split(|c: char| c == '.' || c == '\n' || c == ';' || c == '!') {
        let s = raw.trim();
        if s.is_empty() {
            continue;
        }
        if let Some((a, b)) = split_type_of(s) {
            if !a.is_empty() && !b.is_empty() && a.len() < 64 && b.len() < 64 {
                out.push((String::from(a), String::from(b)));
            }
        }
    }
    out
}

fn split_type_of(s: &str) -> Option<(&str, &str)> {
    const SEPS: &[&str] = &[
        " is a type of ",
        " is an type of ",
        " a type of ",
        " type of ",
        " ir veids ",
    ];
    let lower = s.to_ascii_lowercase();
    for sep in SEPS {
        if let Some(i) = lower.find(sep) {
            let subj = s[..i].trim();
            let obj = s[i + sep.len()..].trim();
            if !subj.is_empty()
                && !obj.is_empty()
                && subj.split_whitespace().count() <= 4
                && obj.split_whitespace().count() <= 4
            {
                return Some((subj, obj));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_english() {
        let v = extract_type_of_claims("Pine is a type of tree. Robin is a type of bird.");
        assert!(v.iter().any(|(s, o)| s.eq_ignore_ascii_case("pine") && o.eq_ignore_ascii_case("tree")));
        assert!(v.iter().any(|(s, o)| s.eq_ignore_ascii_case("robin") && o.eq_ignore_ascii_case("bird")));
    }
}
