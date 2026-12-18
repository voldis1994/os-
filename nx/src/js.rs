//! Minimal NX-WEB JS subset (C08/F10) — extract + tiny expression eval.
//! Not a full ECMAScript engine.

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

/// Extract raw text of each `<script>...</script>` body (case-insensitive tag).
pub fn extract_scripts(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let low = lower.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < low.len() {
        let Some(rel) = find_subslice(&low[i..], b"<script") else {
            break;
        };
        let start_tag = i + rel;
        let Some(gt) = low[start_tag..].iter().position(|&b| b == b'>') else {
            break;
        };
        let body_start = start_tag + gt + 1;
        let Some(end_rel) = find_subslice(&low[body_start..], b"</script") else {
            break;
        };
        let body_end = body_start + end_rel;
        if let Ok(s) = core::str::from_utf8(&bytes[body_start..body_end]) {
            out.push(String::from(s.trim()));
        }
        // advance past closing tag
        let after = body_end + "</script".len();
        i = low[after..]
            .iter()
            .position(|&b| b == b'>')
            .map(|p| after + p + 1)
            .unwrap_or(low.len());
    }
    out
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    for i in 0..=hay.len() - needle.len() {
        if &hay[i..i + needle.len()] == needle {
            return Some(i);
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub enum JsValue {
    Null,
    Bool(bool),
    Number(i64),
    Str(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsError {
    Unsupported,
    BadExpr,
    DivZero,
}

/// Evaluate a tiny expression subset:
/// - number literals
/// - string literals `'…'` / `"…"`
/// - `true` / `false` / `null`
/// - `a + b`, `a - b`, `a * b`, `a / b` (integers)
/// - `typeof x` → string
pub fn eval_expr(src: &str) -> Result<JsValue, JsError> {
    let s = src.trim();
    if s.is_empty() {
        return Err(JsError::BadExpr);
    }
    if let Some(rest) = s.strip_prefix("typeof ") {
        let v = eval_primary(rest.trim())?;
        let t = match v {
            JsValue::Null => "object",
            JsValue::Bool(_) => "boolean",
            JsValue::Number(_) => "number",
            JsValue::Str(_) => "string",
        };
        return Ok(JsValue::Str(String::from(t)));
    }
    // binary ops at top level (no precedence beyond left-to-right for +-)
    if let Some((a, b, op)) = split_binop(s) {
        let left = eval_expr(a)?;
        let right = eval_expr(b)?;
        return match (left, right, op) {
            (JsValue::Number(x), JsValue::Number(y), b'+') => Ok(JsValue::Number(x.saturating_add(y))),
            (JsValue::Number(x), JsValue::Number(y), b'-') => Ok(JsValue::Number(x.saturating_sub(y))),
            (JsValue::Number(x), JsValue::Number(y), b'*') => Ok(JsValue::Number(x.saturating_mul(y))),
            (JsValue::Number(x), JsValue::Number(y), b'/') => {
                if y == 0 {
                    Err(JsError::DivZero)
                } else {
                    Ok(JsValue::Number(x / y))
                }
            }
            (JsValue::Str(x), JsValue::Str(y), b'+') => {
                let mut o = x;
                o.push_str(&y);
                Ok(JsValue::Str(o))
            }
            (JsValue::Str(x), JsValue::Number(y), b'+') => {
                let mut o = x;
                o.push_str(&alloc::format!("{y}"));
                Ok(JsValue::Str(o))
            }
            (JsValue::Number(x), JsValue::Str(y), b'+') => {
                Ok(JsValue::Str(alloc::format!("{x}{y}")))
            }
            _ => Err(JsError::Unsupported),
        };
    }
    eval_primary(s)
}

fn eval_primary(s: &str) -> Result<JsValue, JsError> {
    let s = s.trim();
    if s == "null" {
        return Ok(JsValue::Null);
    }
    if s == "true" {
        return Ok(JsValue::Bool(true));
    }
    if s == "false" {
        return Ok(JsValue::Bool(false));
    }
    if (s.starts_with('"') && s.ends_with('"') && s.len() >= 2)
        || (s.starts_with('\'') && s.ends_with('\'') && s.len() >= 2)
    {
        return Ok(JsValue::Str(String::from(&s[1..s.len() - 1])));
    }
    if let Ok(n) = s.parse::<i64>() {
        return Ok(JsValue::Number(n));
    }
    Err(JsError::Unsupported)
}

fn split_binop(s: &str) -> Option<(&str, &str, u8)> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut in_str: Option<u8> = None;
    // prefer + - at lowest precedence (scan rightmost for left-assoc via recursion)
    for (idx, &b) in bytes.iter().enumerate().rev() {
        if let Some(q) = in_str {
            if b == q {
                in_str = None;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            in_str = Some(b);
            continue;
        }
        if b == b')' {
            depth += 1;
            continue;
        }
        if b == b'(' {
            depth -= 1;
            continue;
        }
        if depth != 0 {
            continue;
        }
        if (b == b'+' || b == b'-') && idx > 0 {
            return Some((&s[..idx], &s[idx + 1..], b));
        }
    }
    depth = 0;
    in_str = None;
    for (idx, &b) in bytes.iter().enumerate().rev() {
        if let Some(q) = in_str {
            if b == q {
                in_str = None;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            in_str = Some(b);
            continue;
        }
        if b == b')' {
            depth += 1;
            continue;
        }
        if b == b'(' {
            depth -= 1;
            continue;
        }
        if depth != 0 {
            continue;
        }
        if (b == b'*' || b == b'/') && idx > 0 {
            return Some((&s[..idx], &s[idx + 1..], b));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_one_script() {
        let html = "<html><script>1+2</script><p>x</p></html>";
        let s = extract_scripts(html);
        assert_eq!(s, vec![String::from("1+2")]);
    }

    #[test]
    fn eval_arith() {
        assert_eq!(eval_expr("1+2*3").unwrap(), JsValue::Number(7)); // left-to-right via nested + then *
        assert_eq!(eval_expr("10-3").unwrap(), JsValue::Number(7));
        assert_eq!(eval_expr("'a'+'b'").unwrap(), JsValue::Str(String::from("ab")));
        assert_eq!(eval_expr("typeof 1").unwrap(), JsValue::Str(String::from("number")));
    }
}
