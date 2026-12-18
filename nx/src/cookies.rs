//! Minimal cookie jar (C08) — parse Set-Cookie name=value; domain/path match.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
}

#[derive(Debug, Default)]
pub struct CookieJar {
    items: Vec<Cookie>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a single `Set-Cookie` header value (name=value; Path=/; Domain=…).
    pub fn store(&mut self, set_cookie: &str, default_domain: &str) {
        let mut parts = set_cookie.split(';');
        let Some(nv) = parts.next() else { return };
        let Some((n, v)) = nv.split_once('=') else { return };
        let name = String::from(n.trim());
        let value = String::from(v.trim());
        if name.is_empty() {
            return;
        }
        let mut domain = String::from(default_domain);
        let mut path = String::from("/");
        for p in parts {
            let p = p.trim();
            if let Some(d) = p
                .strip_prefix("Domain=")
                .or_else(|| p.strip_prefix("domain="))
            {
                domain = String::from(d.trim().trim_start_matches('.'));
            } else if let Some(pa) = p.strip_prefix("Path=").or_else(|| p.strip_prefix("path="))
            {
                path = String::from(pa.trim());
            }
        }
        if let Some(c) = self
            .items
            .iter_mut()
            .find(|c| c.name == name && c.domain == domain && c.path == path)
        {
            c.value = value;
        } else {
            self.items.push(Cookie {
                name,
                value,
                domain,
                path,
            });
        }
    }

    pub fn cookie_header(&self, host: &str, path: &str) -> Option<String> {
        let mut pairs = Vec::new();
        for c in &self.items {
            if !host_matches(host, &c.domain) {
                continue;
            }
            if !path.starts_with(&c.path) {
                continue;
            }
            pairs.push(alloc::format!("{}={}", c.name, c.value));
        }
        if pairs.is_empty() {
            None
        } else {
            Some(pairs.join("; "))
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

fn host_matches(host: &str, domain: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let d = domain.to_ascii_lowercase();
    h == d || h.ends_with(&alloc::format!(".{d}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_and_header() {
        let mut j = CookieJar::new();
        j.store("session=abc; Path=/; Domain=ex.com", "ex.com");
        j.store("x=1; Path=/app", "ex.com");
        assert_eq!(j.len(), 2);
        let h = j.cookie_header("www.ex.com", "/app/x").unwrap();
        assert!(h.contains("session=abc"));
        assert!(h.contains("x=1"));
        assert!(j.cookie_header("other.com", "/").is_none());
    }
}
