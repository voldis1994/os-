//! Provenance graph: facts, experience, hypotheses, conclusions.
//! Correcting a fact recomputes dependent conclusions; independent evidence stays.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use crate::experience::{Kind, Polarity};

#[derive(Debug, Clone)]
pub struct Node {
    pub id: u64,
    pub kind: Kind,
    pub label: String,
    pub source: String,
    pub time: u64,
    pub polarity: Polarity,
    /// Parent node ids this conclusion/hypothesis depends on.
    pub depends_on: Vec<u64>,
}

#[derive(Debug, Default)]
pub struct Graph {
    nodes: Vec<Node>,
    next_id: u64,
}

impl Graph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(
        &mut self,
        kind: Kind,
        label: &str,
        source: &str,
        time: u64,
        depends_on: &[u64],
    ) -> u64 {
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        self.nodes.push(Node {
            id,
            kind,
            label: String::from(label),
            source: String::from(source),
            time,
            polarity: Polarity::Unknown,
            depends_on: depends_on.to_vec(),
        });
        id
    }

    pub fn get(&self, id: u64) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn set_polarity(&mut self, id: u64, p: Polarity) {
        if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
            n.polarity = p;
        }
        self.recompute_dependents(id);
    }

    /// Mark conflict when both support and refute evidence exist on same label.
    pub fn note_evidence(&mut self, id: u64, support: bool) {
        let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) else {
            return;
        };
        n.polarity = match (n.polarity, support) {
            (Polarity::Unknown, true) => Polarity::Supported,
            (Polarity::Unknown, false) => Polarity::Refuted,
            (Polarity::Supported, true) => Polarity::Supported,
            (Polarity::Refuted, false) => Polarity::Refuted,
            (Polarity::Supported, false) | (Polarity::Refuted, true) => Polarity::Conflict,
            (Polarity::Conflict, _) => Polarity::Conflict,
        };
        let id = n.id;
        self.recompute_dependents(id);
    }

    fn recompute_dependents(&mut self, changed: u64) {
        // Collect dependent conclusion/hypothesis ids, then update polarity from parents.
        let deps: Vec<u64> = self
            .nodes
            .iter()
            .filter(|n| n.depends_on.contains(&changed))
            .map(|n| n.id)
            .collect();
        for id in deps {
            let parent_pols: Vec<Polarity> = {
                let Some(node) = self.get(id) else {
                    continue;
                };
                node.depends_on
                    .iter()
                    .filter_map(|pid| self.get(*pid).map(|p| p.polarity))
                    .collect()
            };
            let mut support = false;
            let mut refute = false;
            let mut unknown = false;
            for p in parent_pols {
                match p {
                    Polarity::Supported => support = true,
                    Polarity::Refuted => refute = true,
                    Polarity::Conflict => {
                        support = true;
                        refute = true;
                    }
                    Polarity::Unknown => unknown = true,
                }
            }
            let next = if support && refute {
                Polarity::Conflict
            } else if support {
                Polarity::Supported
            } else if refute {
                Polarity::Refuted
            } else if unknown {
                Polarity::Unknown
            } else {
                Polarity::Unknown
            };
            if let Some(n) = self.nodes.iter_mut().find(|n| n.id == id) {
                // Independent Experience nodes are not overwritten by parent churn.
                if n.kind == Kind::Experience {
                    continue;
                }
                n.polarity = next;
            }
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fact_correction_updates_conclusion_keeps_experience() {
        let mut g = Graph::new();
        let f = g.insert(Kind::Fact, "oak type_of tree", "user", 1, &[]);
        let e = g.insert(Kind::Experience, "saw oak", "sensor", 2, &[]);
        let c = g.insert(Kind::Conclusion, "oak is plant", "logic", 3, &[f, e]);
        g.note_evidence(f, true);
        g.note_evidence(e, true);
        assert_eq!(g.get(c).unwrap().polarity, Polarity::Supported);
        // Page copy of same fact is NOT independent — correcting fact to refute
        g.note_evidence(f, false);
        assert_eq!(g.get(f).unwrap().polarity, Polarity::Conflict);
        assert_eq!(g.get(c).unwrap().polarity, Polarity::Conflict);
        // Experience polarity untouched by fact conflict recompute path
        assert_eq!(g.get(e).unwrap().polarity, Polarity::Supported);
    }
}
