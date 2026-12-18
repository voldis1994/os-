//! V4 autonomy layer (offline): subject queue + TSV fact ingest into polarity.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::polarity::PolarityStore;

#[derive(Debug, Clone)]
pub struct FactLine {
    pub source: String,
    pub group: String,
    pub subject: String,
    pub relation: String,
    pub object: String,
    pub positive: bool,
}

/// Parse "Subject ir Object." / "Subject piemīt Object" style Latvian baselines.
pub fn parse_lv_claim(sentence: &str) -> Option<(String, String, String, bool)> {
    let s = sentence.trim().trim_end_matches('.');
    if let Some((a, b)) = s.split_once(" nav ") {
        return Some((
            String::from(a.trim()),
            String::from("ir"),
            String::from(b.trim()),
            false,
        ));
    }
    if let Some((a, b)) = s.split_once(" ir ") {
        return Some((
            String::from(a.trim()),
            String::from("ir"),
            String::from(b.trim()),
            true,
        ));
    }
    if let Some((a, b)) = s.split_once(" piemīt ") {
        return Some((
            String::from(a.trim()),
            String::from("piemīt"),
            String::from(b.trim()),
            true,
        ));
    }
    None
}

/// WEB_FACTS.tsv row: url \\t group \\t sentence
pub fn parse_facts_tsv(tsv: &str) -> Vec<FactLine> {
    let mut out = Vec::new();
    for line in tsv.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\t');
        let Some(url) = parts.next() else { continue };
        let Some(group) = parts.next() else { continue };
        let Some(sent) = parts.next() else { continue };
        if let Some((subj, rel, obj, pos)) = parse_lv_claim(sent) {
            out.push(FactLine {
                source: String::from(url),
                group: String::from(group),
                subject: subj,
                relation: rel,
                object: obj,
                positive: pos,
            });
        }
    }
    out
}

#[derive(Debug)]
pub struct Autonomy {
    pub budget: usize,
    visited: BTreeSet<String>,
    queue: Vec<String>,
}

impl Autonomy {
    pub fn new(budget: usize) -> Self {
        Self {
            budget: budget.max(1),
            visited: BTreeSet::new(),
            queue: Vec::new(),
        }
    }

    pub fn seed(&mut self, subject: &str) {
        self.enqueue(subject);
    }

    fn enqueue(&mut self, subject: &str) {
        let s = String::from(subject);
        if self.visited.contains(&s) {
            return;
        }
        if self.visited.len() + self.queue.len() >= self.budget {
            return;
        }
        if !self.queue.iter().any(|q| q == &s) {
            self.queue.push(s);
        }
    }

    pub fn next_subject(&mut self) -> Option<String> {
        let s = self.queue.pop()?;
        self.visited.insert(s.clone());
        Some(s)
    }

    /// Ingest facts for current subject; enqueue type parents for further search.
    pub fn ingest_for_subject(&mut self, store: &mut PolarityStore, subject: &str, facts: &[FactLine]) {
        for f in facts {
            if !eq_ci(&f.subject, subject) {
                continue;
            }
            if f.positive {
                store.assert_rel(&f.subject, &f.object);
            } else {
                store.refute_rel(&f.subject, &f.object);
            }
            if f.positive && f.relation == "ir" {
                self.enqueue(&f.object);
            }
        }
    }

    pub fn visited_count(&self) -> usize {
        self.visited.len()
    }
}

fn eq_ci(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::polarity::PolarityStatus;

    #[test]
    fn parse_and_queue() {
        let tsv = "http://x\tNASA\tMarss ir planēta.\nhttp://y\tNASA\tplanēta ir debess ķermenis.\n";
        let facts = parse_facts_tsv(tsv);
        assert_eq!(facts.len(), 2);
        let mut store = PolarityStore::new();
        let mut auto = Autonomy::new(16);
        auto.seed("Marss");
        while let Some(subj) = auto.next_subject() {
            auto.ingest_for_subject(&mut store, &subj, &facts);
        }
        assert!(auto.visited_count() >= 1);
        // Marss ir planēta should be supported
        assert_eq!(
            store.query("Marss", "planēta"),
            PolarityStatus::Supported
        );
    }

    #[cfg(feature = "std")]
    #[test]
    fn web_facts_fixture_sample() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../references/NEURO-X_AUTONOMOUS_LEARNING_V4/WEB_FACTS.tsv");
        let tsv = std::fs::read_to_string(path).expect("WEB_FACTS");
        let facts = parse_facts_tsv(&tsv);
        assert!(facts.len() > 10);
        assert!(facts.iter().any(|f| f.subject.contains("Marss")));
    }
}
