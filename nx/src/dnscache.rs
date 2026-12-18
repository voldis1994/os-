//! Tiny DNS A-record cache with TTL (C07) — host/kernel-agnostic.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone)]
struct Entry {
    name: String,
    ip: [u8; 4],
    expires_at: u64,
}

#[derive(Debug, Default)]
pub struct DnsCache {
    entries: Vec<Entry>,
    /// Monotonic seconds (caller-supplied clock).
    now: u64,
}

impl DnsCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_now(&mut self, now: u64) {
        self.now = now;
        self.expire();
    }

    pub fn insert(&mut self, name: &str, ip: [u8; 4], ttl_secs: u32) {
        let name = name.to_ascii_lowercase();
        let expires_at = self.now.saturating_add(ttl_secs as u64);
        if let Some(e) = self.entries.iter_mut().find(|e| e.name == name) {
            e.ip = ip;
            e.expires_at = expires_at;
            return;
        }
        self.entries.push(Entry {
            name,
            ip,
            expires_at,
        });
    }

    pub fn lookup(&mut self, name: &str) -> Option<[u8; 4]> {
        self.expire();
        let name = name.to_ascii_lowercase();
        self.entries
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.ip)
    }

    fn expire(&mut self) {
        let now = self.now;
        self.entries.retain(|e| e.expires_at > now);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttl_expiry() {
        let mut c = DnsCache::new();
        c.set_now(100);
        c.insert("example.com", [1, 2, 3, 4], 30);
        assert_eq!(c.lookup("Example.com"), Some([1, 2, 3, 4]));
        c.set_now(129);
        assert_eq!(c.lookup("example.com"), Some([1, 2, 3, 4]));
        c.set_now(131);
        assert_eq!(c.lookup("example.com"), None);
        assert_eq!(c.len(), 0);
    }
}
