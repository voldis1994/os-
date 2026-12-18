//! Minimal CSS (C08) — declarations + simple selectors (element/class/id).

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decl {
    pub property: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selector {
    Universal,
    Element(String),
    Class(String),
    Id(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub selector: Selector,
    pub decls: Vec<Decl>,
}

const INTERESTING: &[&str] = &[
    "color",
    "background-color",
    "background",
    "font-size",
    "display",
    "width",
    "height",
    "margin",
    "padding",
];

/// Parse simple `prop: value;` declarations from a style attribute or rule body.
pub fn parse_declarations(block: &str) -> Vec<Decl> {
    let mut out = Vec::new();
    for part in block.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once(':') else {
            continue;
        };
        let property = k.trim().to_ascii_lowercase();
        if !INTERESTING.iter().any(|p| *p == property.as_str()) {
            continue;
        }
        let value = String::from(v.trim());
        out.push(Decl { property, value });
    }
    out
}

pub fn parse_selector(raw: &str) -> Option<Selector> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s == "*" {
        return Some(Selector::Universal);
    }
    if let Some(rest) = s.strip_prefix('#') {
        if rest.is_empty() || rest.contains(|c: char| c.is_whitespace()) {
            return None;
        }
        return Some(Selector::Id(String::from(rest)));
    }
    if let Some(rest) = s.strip_prefix('.') {
        if rest.is_empty() || rest.contains(|c: char| c.is_whitespace()) {
            return None;
        }
        return Some(Selector::Class(String::from(rest)));
    }
    // element only (no combinators)
    if s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Some(Selector::Element(s.to_ascii_lowercase()));
    }
    None
}

/// Parse a tiny stylesheet: `selector { decls }` (no nesting, no @rules).
pub fn parse_stylesheet(css: &str) -> Vec<Rule> {
    let mut out = Vec::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let sel_raw = rest[..open].trim();
        // skip @media etc.
        if sel_raw.starts_with('@') {
            if let Some(close) = rest[open..].find('}') {
                rest = &rest[open + close + 1..];
                continue;
            }
            break;
        }
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            break;
        };
        let body = &after[..close];
        // comma-separated selectors share decls
        let decls = parse_declarations(body);
        for part in sel_raw.split(',') {
            if let Some(selector) = parse_selector(part) {
                out.push(Rule {
                    selector,
                    decls: decls.clone(),
                });
            }
        }
        rest = &after[close + 1..];
    }
    out
}

/// Specificity: (id, class, element) — for cascade ordering.
pub fn specificity(sel: &Selector) -> (u8, u8, u8) {
    match sel {
        Selector::Universal => (0, 0, 0),
        Selector::Element(_) => (0, 0, 1),
        Selector::Class(_) => (0, 1, 0),
        Selector::Id(_) => (1, 0, 0),
    }
}

/// Whether selector matches a tag with optional id/class list.
pub fn matches(sel: &Selector, tag: &str, id: Option<&str>, classes: &[&str]) -> bool {
    match sel {
        Selector::Universal => true,
        Selector::Element(e) => tag.eq_ignore_ascii_case(e),
        Selector::Id(i) => id == Some(i.as_str()),
        Selector::Class(c) => classes.iter().any(|x| *x == c.as_str()),
    }
}

/// Later rules with higher/equal specificity win (source order for ties).
pub fn cascade(rules: &[Rule], tag: &str, id: Option<&str>, classes: &[&str]) -> Vec<Decl> {
    let mut matched: Vec<(usize, (u8, u8, u8), &Rule)> = Vec::new();
    for (i, r) in rules.iter().enumerate() {
        if matches(&r.selector, tag, id, classes) {
            matched.push((i, specificity(&r.selector), r));
        }
    }
    matched.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut out: Vec<Decl> = Vec::new();
    for (_, _, r) in matched {
        for d in &r.decls {
            if let Some(existing) = out.iter_mut().find(|x| x.property == d.property) {
                existing.value = d.value.clone();
            } else {
                out.push(d.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_color() {
        let d = parse_declarations("color: #0af; background-color: rgb(0,0,0)");
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].property, "color");
        assert_eq!(d[0].value, "#0af");
    }

    #[test]
    fn stylesheet_and_cascade() {
        let rules = parse_stylesheet(
            "p { color: black; } .hi { color: red; } #x { color: blue; font-size: 12px; }",
        );
        assert_eq!(rules.len(), 3);
        let d = cascade(&rules, "p", Some("x"), &["hi"]);
        assert!(d.iter().any(|x| x.property == "color" && x.value == "blue"));
        assert!(d.iter().any(|x| x.property == "font-size" && x.value == "12px"));
    }

    #[test]
    fn class_match() {
        let sel = parse_selector(".btn").unwrap();
        assert!(matches(&sel, "button", None, &["btn", "primary"]));
        assert!(!matches(&sel, "button", None, &["primary"]));
    }
}
