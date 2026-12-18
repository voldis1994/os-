//! NXB1 operation catalog (V9 catalog.tsv) — safe subset lookup.

#![cfg(all(feature = "alloc", feature = "std"))]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub name: String,
    pub inputs: String,
    pub outputs: String,
    pub tags: String,
    pub module: String,
}

/// Ops allowed in the freestanding/safe interpreter (no Path / zlib / host I/O).
pub const SAFE_OPS: &[&str] = &[
    "print_text",
    "range1",
    "squares",
    "sum_squares",
    "print_num",
    "lower",
    "split_words",
    "positive",
    "sort_positive",
    "split_lines",
    "parse_ints",
    "format_numbers",
    "count_words",
    "rank_counts",
    "format_counts",
    "sha256",
];

/// Ops that touch the host filesystem or compression — forbidden in safe run.
pub const FORBIDDEN_OPS: &[&str] = &[
    "read_text",
    "write_sorted",
    "write_report",
    "read_bytes",
    "write_compressed",
    "write_restored",
    "write_digest",
    "compress",
    "decompress",
];

pub fn parse_tsv(tsv: &str) -> Vec<CatalogEntry> {
    let mut out = Vec::new();
    for line in tsv.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 5 {
            continue;
        }
        out.push(CatalogEntry {
            name: String::from(cols[0]),
            inputs: String::from(cols[1]),
            outputs: String::from(cols[2]),
            tags: String::from(cols[3]),
            module: String::from(cols[4]),
        });
    }
    out
}

pub fn lookup<'a>(entries: &'a [CatalogEntry], name: &str) -> Option<&'a CatalogEntry> {
    entries.iter().find(|e| e.name == name)
}

pub fn is_safe(name: &str) -> bool {
    SAFE_OPS.contains(&name)
}

pub fn is_forbidden(name: &str) -> bool {
    FORBIDDEN_OPS.contains(&name)
}

/// Names present in catalog that are also in the safe interpreter allow-list.
pub fn safe_in_catalog(entries: &[CatalogEntry]) -> Vec<&str> {
    entries
        .iter()
        .filter(|e| is_safe(&e.name))
        .map(|e| e.name.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn loads_v9_catalog() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_PROGRAM_EXECUTION_TEST/catalog.tsv");
        let tsv = fs::read_to_string(path).expect("catalog.tsv");
        let entries = parse_tsv(&tsv);
        assert!(entries.len() >= 20);
        assert!(lookup(&entries, "sum_squares").is_some());
        assert!(lookup(&entries, "range1").is_some());
        assert!(is_forbidden("read_text"));
        assert!(is_safe("sum_squares"));
        let safe = safe_in_catalog(&entries);
        assert!(safe.contains(&"sum_squares"));
        assert!(!safe.iter().any(|n| *n == "compress"));
    }
}
