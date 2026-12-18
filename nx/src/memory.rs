//! NX-MEMORY — semantic facts with provenance. No LLM weights.
//! Works on host (`std`) and freestanding kernel (`alloc`).

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactStatus {
    Observed,
    Inferred,
    Hypothesis,
    Contradicted,
    Retracted,
    Stale,
}

#[derive(Debug, Clone)]
pub struct Fact {
    pub id: u64,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub confidence: f32,
    pub status: FactStatus,
    pub source: String,
}

#[derive(Debug, Default)]
pub struct MemoryStore {
    next_id: u64,
    facts: Vec<Fact>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn learn(&mut self, subject: &str, predicate: &str, object: &str, source: &str) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.facts.push(Fact {
            id,
            subject: String::from(subject),
            predicate: String::from(predicate),
            object: String::from(object),
            confidence: 1.0,
            status: FactStatus::Observed,
            source: String::from(source),
        });
        id
    }

    pub fn query_subject(&self, subject: &str) -> Vec<&Fact> {
        self.facts
            .iter()
            .filter(|f| {
                f.status != FactStatus::Retracted && eq_ignore_ascii(f.subject.as_str(), subject)
            })
            .collect()
    }

    pub fn stats(&self) -> (usize, usize) {
        let active = self
            .facts
            .iter()
            .filter(|f| f.status != FactStatus::Retracted)
            .count();
        (active, self.facts.len())
    }

    /// Is X a type of Y? Direct fact lookup only (no LLM).
    pub fn is_type_of(&self, x: &str, y: &str) -> Option<bool> {
        for f in self.query_subject(x) {
            if eq_ignore_ascii(f.predicate.as_str(), "type_of")
                || eq_ignore_ascii(f.predicate.as_str(), "is_a_type_of")
            {
                return Some(eq_ignore_ascii(f.object.as_str(), y));
            }
        }
        None
    }
}

fn eq_ignore_ascii(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learn_and_query_persists_in_store() {
        let mut m = MemoryStore::new();
        m.learn("oak", "type_of", "tree", "user");
        assert_eq!(m.is_type_of("oak", "tree"), Some(true));
        assert_eq!(m.is_type_of("oak", "fish"), Some(false));
        assert_eq!(m.is_type_of("pine", "tree"), None);
        let (active, _) = m.stats();
        assert_eq!(active, 1);
    }
}
