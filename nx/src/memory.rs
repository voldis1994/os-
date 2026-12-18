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


    /// Compact binary dump: magic NXMF + u32 count + records.
    /// Record: u8 status | f32 conf | subject\\0 pred\\0 object\\0 source\\0
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"NXMF");
        out.extend_from_slice(&(self.facts.len() as u32).to_le_bytes());
        for f in &self.facts {
            out.push(status_byte(f.status));
            out.extend_from_slice(&f.confidence.to_le_bytes());
            push_cstr(&mut out, &f.subject);
            push_cstr(&mut out, &f.predicate);
            push_cstr(&mut out, &f.object);
            push_cstr(&mut out, &f.source);
        }
        out
    }

    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 8 || &data[0..4] != b"NXMF" {
            return None;
        }
        let n = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
        let mut p = 8usize;
        let mut facts = Vec::new();
        let mut next_id = 0u64;
        for _ in 0..n {
            if p >= data.len() {
                return None;
            }
            let st = status_from_byte(data[p])?;
            p += 1;
            if p + 4 > data.len() {
                return None;
            }
            let conf = f32::from_le_bytes([data[p], data[p + 1], data[p + 2], data[p + 3]]);
            p += 4;
            let subject = read_cstr(data, &mut p)?;
            let predicate = read_cstr(data, &mut p)?;
            let object = read_cstr(data, &mut p)?;
            let source = read_cstr(data, &mut p)?;
            facts.push(Fact {
                id: next_id,
                subject,
                predicate,
                object,
                confidence: conf,
                status: st,
                source,
            });
            next_id = next_id.saturating_add(1);
        }
        Some(Self { next_id, facts })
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

fn status_byte(s: FactStatus) -> u8 {
    match s {
        FactStatus::Observed => 0,
        FactStatus::Inferred => 1,
        FactStatus::Hypothesis => 2,
        FactStatus::Contradicted => 3,
        FactStatus::Retracted => 4,
        FactStatus::Stale => 5,
    }
}

fn status_from_byte(b: u8) -> Option<FactStatus> {
    Some(match b {
        0 => FactStatus::Observed,
        1 => FactStatus::Inferred,
        2 => FactStatus::Hypothesis,
        3 => FactStatus::Contradicted,
        4 => FactStatus::Retracted,
        5 => FactStatus::Stale,
        _ => return None,
    })
}

fn push_cstr(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    out.push(0);
}

fn read_cstr(data: &[u8], p: &mut usize) -> Option<String> {
    let start = *p;
    while *p < data.len() && data[*p] != 0 {
        *p += 1;
    }
    if *p >= data.len() {
        return None;
    }
    let s = core::str::from_utf8(&data[start..*p]).ok()?;
    *p += 1;
    Some(String::from(s))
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

    #[test]
    fn roundtrip_bytes() {
        let mut m = MemoryStore::new();
        m.learn("oak", "type_of", "tree", "user");
        m.learn("pine", "type_of", "tree", "user");
        let b = m.to_bytes();
        let m2 = MemoryStore::from_bytes(&b).expect("decode");
        assert_eq!(m2.is_type_of("oak", "tree"), Some(true));
        assert_eq!(m2.stats(), (2, 2));
    }
}
