//! NX-MEMORY — semantic facts with provenance (§12). No LLM weights.

#![cfg(feature = "std")]

use std::collections::HashMap;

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
    by_subject: HashMap<String, Vec<usize>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn learn(&mut self, subject: &str, predicate: &str, object: &str, source: &str) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let idx = self.facts.len();
        self.facts.push(Fact {
            id,
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            object: object.to_string(),
            confidence: 1.0,
            status: FactStatus::Observed,
            source: source.to_string(),
        });
        self.by_subject
            .entry(subject.to_lowercase())
            .or_default()
            .push(idx);
        id
    }

    pub fn query_subject(&self, subject: &str) -> Vec<&Fact> {
        let key = subject.to_lowercase();
        self.by_subject
            .get(&key)
            .map(|idxs| {
                idxs.iter()
                    .filter_map(|&i| self.facts.get(i))
                    .filter(|f| f.status != FactStatus::Retracted)
                    .collect()
            })
            .unwrap_or_default()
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
            if f.predicate.eq_ignore_ascii_case("type_of")
                || f.predicate.eq_ignore_ascii_case("is_a_type_of")
            {
                return Some(f.object.eq_ignore_ascii_case(y));
            }
        }
        None
    }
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
