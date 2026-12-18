//! Polarized relations (NX-LOGIC V3): SUPPORTED / REFUTED / CONFLICT / UNKNOWN.
//! Minimal no_std+alloc store — assert and refute evidence on subject–object pairs.

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

/// Four-valued evidence status from METHOD_LV / nx_logic.py:
/// - Supported: positive evidence, no opposing
/// - Refuted: only opposing evidence
/// - Conflict: both polarities present
/// - Unknown: neither
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityStatus {
    Supported,
    Refuted,
    Conflict,
    Unknown,
}

#[derive(Debug, Clone)]
struct PolarFact {
    subject: String,
    object: String,
    /// Positive polarity asserted (sign = true in V3).
    supported: bool,
    /// Negative polarity asserted (sign = false in V3).
    refuted: bool,
}

/// In-memory store of polarized subject–object relations.
#[derive(Debug, Default)]
pub struct PolarityStore {
    facts: Vec<PolarFact>,
}

impl PolarityStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn find_mut(&mut self, subject: &str, object: &str) -> Option<&mut PolarFact> {
        self.facts
            .iter_mut()
            .find(|f| f.subject == subject && f.object == object)
    }

    fn find(&self, subject: &str, object: &str) -> Option<&PolarFact> {
        self.facts
            .iter()
            .find(|f| f.subject == subject && f.object == object)
    }

    /// Record positive evidence for (subject, object).
    pub fn assert_rel(&mut self, subject: &str, object: &str) {
        if let Some(f) = self.find_mut(subject, object) {
            f.supported = true;
            return;
        }
        self.facts.push(PolarFact {
            subject: String::from(subject),
            object: String::from(object),
            supported: true,
            refuted: false,
        });
    }

    /// Record negative evidence for (subject, object).
    pub fn refute_rel(&mut self, subject: &str, object: &str) {
        if let Some(f) = self.find_mut(subject, object) {
            f.refuted = true;
            return;
        }
        self.facts.push(PolarFact {
            subject: String::from(subject),
            object: String::from(object),
            supported: false,
            refuted: true,
        });
    }

    /// Query polarized status for (subject, object).
    /// Matches V3: CONFLICT if both, SUPPORTED if only +, REFUTED if only −, else UNKNOWN.
    pub fn query(&self, subject: &str, object: &str) -> PolarityStatus {
        match self.find(subject, object) {
            Some(f) => match (f.supported, f.refuted) {
                (true, true) => PolarityStatus::Conflict,
                (true, false) => PolarityStatus::Supported,
                (false, true) => PolarityStatus::Refuted,
                (false, false) => PolarityStatus::Unknown,
            },
            None => PolarityStatus::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_only() {
        let mut s = PolarityStore::new();
        s.assert_rel("earth", "planet");
        assert_eq!(s.query("earth", "planet"), PolarityStatus::Supported);
    }

    #[test]
    fn refute_only() {
        let mut s = PolarityStore::new();
        s.refute_rel("earth", "star");
        assert_eq!(s.query("earth", "star"), PolarityStatus::Refuted);
    }

    #[test]
    fn conflict_when_both() {
        let mut s = PolarityStore::new();
        s.assert_rel("mars", "habitable");
        s.refute_rel("mars", "habitable");
        assert_eq!(s.query("mars", "habitable"), PolarityStatus::Conflict);
    }

    #[test]
    fn unknown_default() {
        let s = PolarityStore::new();
        assert_eq!(s.query("pluto", "planet"), PolarityStatus::Unknown);
    }
}
