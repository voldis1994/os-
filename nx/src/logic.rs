//! NX-LOGIC — deterministic chaining over MemoryStore. Not generative.

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::memory::MemoryStore;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Explanation {
    pub conclusion: String,
    pub used_fact_ids: Vec<u64>,
}

/// Transitive type_of: if A type_of B and B type_of C => A type_of C (budget-limited).
pub fn prove_type_of(store: &MemoryStore, x: &str, y: &str, budget: usize) -> Option<Explanation> {
    if budget == 0 {
        return None;
    }
    if let Some(true) = store.is_type_of(x, y) {
        let ids: Vec<u64> = store.query_subject(x).iter().map(|f| f.id).collect();
        return Some(Explanation {
            conclusion: format!("{x} type_of {y}"),
            used_fact_ids: ids,
        });
    }
    for f in store.query_subject(x) {
        if f.predicate.eq_ignore_ascii_case("type_of")
            || f.predicate.eq_ignore_ascii_case("is_a_type_of")
        {
            if let Some(mut ex) = prove_type_of(store, &f.object, y, budget - 1) {
                ex.used_fact_ids.insert(0, f.id);
                ex.conclusion = format!("{x} type_of {y} (via {})", f.object);
                return Some(ex);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::MemoryStore;

    #[test]
    fn transitive_proof() {
        let mut m = MemoryStore::new();
        m.learn("oak", "type_of", "tree", "user");
        m.learn("tree", "type_of", "plant", "user");
        let ex = prove_type_of(&m, "oak", "plant", 8).unwrap();
        assert!(ex.conclusion.contains("plant"));
        assert!(ex.used_fact_ids.len() >= 2);
    }
}
