//! NX-WEB tab model (C08 baseline) — no Chromium.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use crate::html;
use crate::http;

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub text: String,
    pub links: Vec<html::Link>,
    pub status: u16,
}

#[derive(Debug, Default)]
pub struct Browser {
    next_id: u32,
    tabs: Vec<Tab>,
    active: Option<u32>,
    /// Session history of opened URLs (shared back/forward stack).
    history: Vec<String>,
    history_idx: usize,
}

impl Browser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, url: &str) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.tabs.push(Tab {
            id,
            url: String::from(url),
            title: String::new(),
            text: String::new(),
            links: Vec::new(),
            status: 0,
        });
        self.active = Some(id);
        // Truncate forward history when navigating anew
        if self.history_idx < self.history.len() {
            self.history.truncate(self.history_idx);
        }
        self.history.push(String::from(url));
        self.history_idx = self.history.len();
        id
    }

    pub fn close(&mut self, id: u32) -> bool {
        let before = self.tabs.len();
        self.tabs.retain(|t| t.id != id);
        if self.active == Some(id) {
            self.active = self.tabs.last().map(|t| t.id);
        }
        before != self.tabs.len()
    }

    pub fn active_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn active(&self) -> Option<&Tab> {
        let id = self.active?;
        self.tabs.iter().find(|t| t.id == id)
    }

    /// Ingest a raw HTTP response into the active tab (offline/host path).
    pub fn ingest_http(&mut self, raw: &[u8]) -> bool {
        let Ok(resp) = http::parse_response(raw) else {
            return false;
        };
        let body = core::str::from_utf8(&raw[resp.body_offset..]).unwrap_or("");
        let (text, links) = html::extract(body);
        let title = html::extract_title(body);
        let base_href = html::extract_base(body);
        let Some(tab) = self.active_mut() else {
            return false;
        };
        let origin = match base_href {
            Some(b) if b.starts_with("http://") || b.starts_with("https://") => b,
            Some(b) => http::resolve_url(&tab.url, &b),
            None => tab.url.clone(),
        };
        tab.status = resp.status;
        tab.text = text;
        tab.links = links
            .into_iter()
            .map(|mut l| {
                l.href = http::resolve_url(&origin, &l.href);
                l
            })
            .collect();
        if let Some(ti) = title {
            tab.title = ti;
        } else if tab.title.is_empty() {
            tab.title = tab.url.clone();
        }
        true
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn active_id(&self) -> Option<u32> {
        self.active
    }

    pub fn close_active(&mut self) -> bool {
        if let Some(id) = self.active {
            self.close(id)
        } else {
            false
        }
    }

    /// Move back in history; returns URL to re-fetch, if any.
    pub fn back(&mut self) -> Option<String> {
        if self.history_idx <= 1 {
            return None;
        }
        self.history_idx -= 1;
        let url = self.history[self.history_idx - 1].clone();
        if let Some(tab) = self.active_mut() {
            tab.url = url.clone();
            tab.text.clear();
            tab.links.clear();
            tab.title.clear();
            tab.status = 0;
        }
        Some(url)
    }

    /// Move forward in history; returns URL to re-fetch, if any.
    pub fn forward(&mut self) -> Option<String> {
        if self.history_idx >= self.history.len() {
            return None;
        }
        self.history_idx += 1;
        let url = self.history[self.history_idx - 1].clone();
        if let Some(tab) = self.active_mut() {
            tab.url = url.clone();
            tab.text.clear();
            tab.links.clear();
            tab.title.clear();
            tab.status = 0;
        }
        Some(url)
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_ingest_close() {
        let mut b = Browser::new();
        let id = b.open("http://ex.com/");
        assert_eq!(b.tab_count(), 1);
        let raw = b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\n\r\n<html><a href=\"/x\">Hi</a></html>";
        assert!(b.ingest_http(raw));
        let tab = b.active_mut().unwrap();
        assert_eq!(tab.status, 200);
        assert!(tab.text.contains("Hi"));
        assert_eq!(tab.links.len(), 1);
        assert_eq!(tab.links[0].text, "Hi");
        assert!(b.close(id));
        assert_eq!(b.tab_count(), 0);
    }

    #[test]
    fn back_forward() {
        let mut b = Browser::new();
        b.open("http://a/");
        b.open("http://b/");
        assert_eq!(b.back().as_deref(), Some("http://a/"));
        assert_eq!(b.active().unwrap().url, "http://a/");
        assert_eq!(b.forward().as_deref(), Some("http://b/"));
        assert!(b.forward().is_none());
    }
}
