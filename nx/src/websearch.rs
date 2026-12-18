//! Offline + link-oriented web search helpers (C08 / V11) — no Google/Bing API.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use crate::html;
use crate::http;
use crate::nxw1::{self, WebRecord};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub url: String,
    pub snippet: String,
    pub score: u32,
}

/// Case-insensitive token match score over NXW1 records (offline memory search).
pub fn search_records(records: &[WebRecord], query: &str, limit: usize) -> Vec<Hit> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = Vec::new();
    for r in records {
        let hay = alloc::format!("{} {}", r.url, r.sentence).to_ascii_lowercase();
        let mut score = 0u32;
        for t in &tokens {
            if hay.contains(t.as_str()) {
                score = score.saturating_add(1);
            }
        }
        if score > 0 {
            hits.push(Hit {
                url: r.url.clone(),
                snippet: r.sentence.clone(),
                score,
            });
        }
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.url.cmp(&b.url)));
    hits.truncate(limit);
    hits
}

/// Unpack NXW1 blob then search records.
pub fn search_nxw1(raw: &[u8], query: &str, limit: usize) -> Result<Vec<Hit>, nxw1::Nxw1Error> {
    let mem = nxw1::unpack(raw)?;
    Ok(search_records(&mem.records, query, limit))
}

/// Rank page links whose text/href match query tokens (follow-up crawl pick).
pub fn rank_links(base_url: &str, html_body: &str, query: &str, limit: usize) -> Vec<Hit> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .filter(|t| !t.is_empty())
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let page_base = html::extract_base(html_body).unwrap_or_else(|| String::from(base_url));
    let (_, links) = html::extract(html_body);
    let mut hits = Vec::new();
    for link in links {
        let abs = http::resolve_url(&page_base, &link.href);
        let hay = alloc::format!("{} {}", abs, link.text).to_ascii_lowercase();
        let mut score = 0u32;
        for t in &tokens {
            if hay.contains(t.as_str()) {
                score = score.saturating_add(1);
            }
        }
        if score > 0 || tokens.is_empty() {
            hits.push(Hit {
                url: abs,
                snippet: link.text,
                score: if tokens.is_empty() { 1 } else { score },
            });
        }
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.url.cmp(&b.url)));
    hits.truncate(limit);
    hits
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn searches_web_fixture() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_NX-WEB_V11_TEST/NX_MEMORY_WEB.nxm");
        let blob = fs::read(path).expect("nxw1");
        let hits = search_nxw1(&blob, "http", 5).expect("search");
        assert!(!hits.is_empty());
        assert!(hits[0].score >= 1);
    }

    #[test]
    fn ranks_page_links() {
        let html = r#"<base href="http://ex.com/"><a href="/docs">NEURO docs</a><a href="/x">other</a>"#;
        let hits = rank_links("http://ex.com/", html, "neuro", 3);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].url, "http://ex.com/docs");
    }
}
