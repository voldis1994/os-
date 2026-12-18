//! Minimal HTML text/link extractor (C08 baseline). No JS/CSS.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub href: String,
    pub text: String,
}

/// Strip tags to approximate visible text; collect hrefs from <a ...>.
pub fn extract(html: &str) -> (String, Vec<Link>) {
    let bytes = html.as_bytes();
    let mut text = String::new();
    let mut links = Vec::new();
    let mut i = 0usize;
    let mut in_script = false;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let end = bytes[i..].iter().position(|&b| b == b'>').map(|p| i + p).unwrap_or(bytes.len());
            let tag = core::str::from_utf8(&bytes[i + 1..end]).unwrap_or("");
            let closing = tag.trim_start().starts_with('/');
            let lower = tag_name(tag);
            if lower == "script" {
                in_script = !closing;
            } else if !in_script && is_anchor_open(tag, &lower) {
                if let Some(href) = attr_value(tag, "href") {
                    links.push(Link {
                        href,
                        text: String::new(),
                    });
                }
            }
            i = end.saturating_add(1);
            continue;
        }
        if !in_script {
            // decode a few entities
            if bytes[i] == b'&' {
                if html[i..].starts_with("&amp;") {
                    text.push('&');
                    i += 5;
                    continue;
                }
                if html[i..].starts_with("&lt;") {
                    text.push('<');
                    i += 4;
                    continue;
                }
                if html[i..].starts_with("&gt;") {
                    text.push('>');
                    i += 4;
                    continue;
                }
            }
            text.push(bytes[i] as char);
        }
        i += 1;
    }
    // collapse whitespace lightly
    let mut out = String::new();
    let mut prev_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    (out, links)
}

fn is_anchor_open(tag: &str, lower: &str) -> bool {
    if lower != "a" {
        return false;
    }
    let t = tag.trim_start();
    if t.starts_with('/') {
        return false;
    }
    // bare <a> or <a ...>
    t.len() == 1 || t.as_bytes().get(1).map(|c| c.is_ascii_whitespace()).unwrap_or(false)
}

fn tag_name(tag: &str) -> String {
    let t = tag.trim_start_matches('/').trim_start();
    let end = t.find(|c: char| c.is_whitespace() || c == '/' || c == '>').unwrap_or(t.len());
    t[..end].to_ascii_lowercase()
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let key = alloc::format!("{name}=");
    let idx = lower.find(&key)?;
    let rest = &tag[idx + key.len()..];
    let rest = rest.trim_start();
    if rest.starts_with('"') {
        let end = rest[1..].find('"')? + 1;
        Some(String::from(&rest[1..end]))
    } else if rest.starts_with('\'') {
        let end = rest[1..].find('\'')? + 1;
        Some(String::from(&rest[1..end]))
    } else {
        let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(rest.len());
        Some(String::from(&rest[..end]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_text_and_link() {
        let (t, links) = extract("<html><body>Hello <a href=\"/x\">world</a>&amp;ok</body></html>");
        assert!(t.contains("Hello"));
        assert!(t.contains("world"));
        assert!(t.contains("&ok"));
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].href, "/x");
    }

    #[test]
    fn skips_script() {
        let (t, _) = extract("<script>var x=1</script>Visible");
        assert!(!t.contains("var"));
        assert!(t.contains("Visible"));
    }
}
