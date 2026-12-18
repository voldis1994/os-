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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormField {
    pub name: String,
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub action: String,
    pub method: String,
    pub fields: Vec<FormField>,
}

/// Strip tags to approximate visible text; collect hrefs from <a ...>.
pub fn extract(html: &str) -> (String, Vec<Link>) {
    let bytes = html.as_bytes();
    let mut text = String::new();
    let mut links = Vec::new();
    let mut i = 0usize;
    let mut in_script = false;
    let mut in_anchor: Option<usize> = None;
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
                    in_anchor = Some(links.len() - 1);
                }
            } else if closing && lower == "a" {
                in_anchor = None;
            }
            i = end.saturating_add(1);
            continue;
        }
        if !in_script {
            // decode a few entities
            let ch = if bytes[i] == b'&' {
                if html[i..].starts_with("&amp;") {
                    i += 5;
                    Some('&')
                } else if html[i..].starts_with("&lt;") {
                    i += 4;
                    Some('<')
                } else                 if html[i..].starts_with("&gt;") {
                    i += 4;
                    Some('>')
                } else if html[i..].starts_with("&quot;") {
                    i += 6;
                    Some('"')
                } else if html[i..].starts_with("&apos;") {
                    i += 6;
                    Some('\'')
                } else if html[i..].starts_with("&nbsp;") {
                    i += 6;
                    Some(' ')
                } else {
                    None
                }
            } else {
                None
            };
            let ch = ch.unwrap_or_else(|| {
                let c = bytes[i] as char;
                i += 1;
                c
            });
            text.push(ch);
            if let Some(idx) = in_anchor {
                links[idx].text.push(ch);
            }
            continue;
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

/// Collect GET/POST forms and input fields (C08).
pub fn extract_forms(html: &str) -> Vec<Form> {
    let bytes = html.as_bytes();
    let mut forms = Vec::new();
    let mut i = 0usize;
    let mut current: Option<Form> = None;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let end = bytes[i..]
            .iter()
            .position(|&b| b == b'>')
            .map(|p| i + p)
            .unwrap_or(bytes.len());
        let tag = core::str::from_utf8(&bytes[i + 1..end]).unwrap_or("");
        let closing = tag.trim_start().starts_with('/');
        let lower = tag_name(tag);
        if lower == "form" {
            if closing {
                if let Some(f) = current.take() {
                    forms.push(f);
                }
            } else {
                let action = attr_value(tag, "action").unwrap_or_else(|| String::from(""));
                let method = attr_value(tag, "method")
                    .unwrap_or_else(|| String::from("get"))
                    .to_ascii_lowercase();
                current = Some(Form {
                    action,
                    method,
                    fields: Vec::new(),
                });
            }
        } else if !closing && (lower == "input" || lower == "textarea" || lower == "select") {
            if let Some(ref mut f) = current {
                let name = attr_value(tag, "name").unwrap_or_default();
                if !name.is_empty() {
                    let kind = if lower == "input" {
                        attr_value(tag, "type").unwrap_or_else(|| String::from("text")).to_ascii_lowercase()
                    } else {
                        lower.clone()
                    };
                    let value = attr_value(tag, "value").unwrap_or_default();
                    f.fields.push(FormField { name, kind, value });
                }
            }
        }
        i = end.saturating_add(1);
    }
    if let Some(f) = current {
        forms.push(f);
    }
    forms
}


/// First `<base href="...">` if present.
pub fn extract_base(html: &str) -> Option<String> {
    let bytes = html.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let end = bytes[i..]
            .iter()
            .position(|&b| b == b'>')
            .map(|p| i + p)
            .unwrap_or(bytes.len());
        let tag = core::str::from_utf8(&bytes[i + 1..end]).unwrap_or("");
        if tag_name(tag) == "base" {
            if let Some(href) = attr_value(tag, "href") {
                if !href.is_empty() {
                    return Some(href);
                }
            }
        }
        i = end.saturating_add(1);
    }
    None
}


/// Best-effort charset from `<meta charset>` or http-equiv Content-Type.
pub fn extract_charset(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    if let Some(i) = lower.find("charset=") {
        let rest = &html[i + 8..];
        let rest = rest.trim_start_matches(|c: char| c == '"' || c == '\'' || c == ' ');
        let end = rest
            .find(|c: char| c == '"' || c == '\'' || c == ' ' || c == ';' || c == '>')
            .unwrap_or(rest.len().min(32));
        let cs = rest[..end].trim();
        if !cs.is_empty() {
            return Some(cs.to_ascii_lowercase());
        }
    }
    None
}

/// First <title>...</title> text, if any.
pub fn extract_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")?;
    let after = start + 7;
    let end_rel = lower[after..].find("</title>")?;
    let raw = &html[after..after + end_rel];
    let (text, _) = extract(raw);
    let t = text.trim();
    if t.is_empty() { None } else { Some(String::from(t)) }
}


/// Collect text inside `<style>...</style>` blocks.
pub fn extract_style_blocks(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(rel) = lower[i..].find("<style") {
        let start = i + rel;
        let Some(gt) = lower[start..].find('>') else {
            break;
        };
        let body_start = start + gt + 1;
        let Some(end_rel) = lower[body_start..].find("</style") else {
            break;
        };
        let body = html[body_start..body_start + end_rel].trim();
        if !body.is_empty() {
            out.push(String::from(body));
        }
        i = body_start + end_rel + "</style".len();
    }
    out
}

/// Collect inline style= declarations from tags.
pub fn extract_inline_styles(html: &str) -> Vec<crate::css::Decl> {
    use crate::css;
    let bytes = html.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let end = bytes[i..].iter().position(|&b| b == b'>').map(|p| i + p).unwrap_or(bytes.len());
        let tag = core::str::from_utf8(&bytes[i + 1..end]).unwrap_or("");
        if let Some(style) = attr_value(tag, "style") {
            out.extend(css::parse_declarations(&style));
        }
        i = end.saturating_add(1);
    }
    out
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

    #[test]
    fn extracts_inline_styles() {
        let d = extract_inline_styles(r#"<p style="color: red; background-color: #000">x</p>"#);
        assert!(d.iter().any(|x| x.property == "color" && x.value == "red"));
    }

    #[test]
    fn extracts_title() {
        let t = extract_title("<html><head><title> Hi &amp; There </title></head></html>");
        assert_eq!(t.as_deref(), Some("Hi & There"));
    }

    #[test]
    fn extracts_form() {
        let html = r#"<form action="/search" method="get"><input type="text" name="q" value=""><input type="submit" name="go"></form>"#;
        let forms = extract_forms(html);
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0].action, "/search");
        assert_eq!(forms[0].method, "get");
        assert!(forms[0].fields.iter().any(|f| f.name == "q" && f.kind == "text"));
    }

    #[test]
    fn extracts_base_href() {
        let b = extract_base(r#"<head><base href="http://ex.com/dir/"><title>t</title></head>"#);
        assert_eq!(b.as_deref(), Some("http://ex.com/dir/"));
    }

    #[test]
    fn extracts_style_blocks() {
        let blocks = extract_style_blocks("<style>p{color:red}</style><p>x</p>");
        assert_eq!(blocks, vec![String::from("p{color:red}")]);
    }

    #[test]
    fn fills_anchor_text() {
        let (_, links) = extract(r#"<a href="/x">Hello</a>"#);
        assert_eq!(links[0].text, "Hello");
    }

    #[test]
    fn extracts_charset() {
        assert_eq!(extract_charset(r#"<meta charset="UTF-8">"#).as_deref(), Some("utf-8"));
    }
}
