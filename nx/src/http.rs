//! Minimal HTTP/1.1 request builder + response parse (C08 baseline).

#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub reason: String,
    pub headers: Vec<(String, String)>,
    pub body_offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpError {
    Truncated,
    BadStatus,
    BadHeader,
}

/// Apply jar cookies into extra headers for `host`/`path` (returns owned Cookie value).
pub fn cookie_header_from_jar(
    jar: &crate::cookies::CookieJar,
    host: &str,
    path: &str,
) -> Option<String> {
    jar.cookie_header(host, path)
}

/// Build HTTP/1.1 GET request bytes (no body).
pub fn build_get(host: &str, path: &str, extra_headers: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    let p = if path.is_empty() { "/" } else { path };
    push_str(&mut out, "GET ");
    push_str(&mut out, p);
    push_str(&mut out, " HTTP/1.1\r\nHost: ");
    push_str(&mut out, host);
    push_str(&mut out, "\r\nConnection: close\r\nUser-Agent: NEURO-X/0.4\r\n");
    for (k, v) in extra_headers {
        push_str(&mut out, k);
        push_str(&mut out, ": ");
        push_str(&mut out, v);
        push_str(&mut out, "\r\n");
    }
    push_str(&mut out, "\r\n");
    out
}

/// Parse status line + headers; `body_offset` indexes into `raw`.
pub fn parse_response(raw: &[u8]) -> Result<HttpResponse, HttpError> {
    let text = core::str::from_utf8(raw).map_err(|_| HttpError::BadStatus)?;
    let head_end = text.find("\r\n\r\n").ok_or(HttpError::Truncated)?;
    let head = &text[..head_end];
    let mut lines = head.split("\r\n");
    let status_line = lines.next().ok_or(HttpError::BadStatus)?;
    let mut parts = status_line.splitn(3, ' ');
    let _ver = parts.next().ok_or(HttpError::BadStatus)?;
    let code_s = parts.next().ok_or(HttpError::BadStatus)?;
    let reason = String::from(parts.next().unwrap_or(""));
    let status: u16 = code_s.parse().map_err(|_| HttpError::BadStatus)?;
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let (k, v) = line.split_once(':').ok_or(HttpError::BadHeader)?;
        headers.push((String::from(k.trim()), String::from(v.trim())));
    }
    Ok(HttpResponse {
        status,
        reason,
        headers,
        body_offset: head_end + 4,
    })
}

pub fn header_value<'a>(resp: &'a HttpResponse, name: &str) -> Option<&'a str> {
    resp.headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn push_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
}

/// Resolve `href` against `base` (very small subset: absolute, root-relative, same-dir).
pub fn resolve_url(base: &str, href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        return String::from(href);
    }
    if href.starts_with("//") {
        if base.starts_with("https:") {
            return alloc::format!("https:{href}");
        }
        return alloc::format!("http:{href}");
    }
    let (scheme_host, base_path) = split_origin(base);
    if href.starts_with('/') {
        return alloc::format!("{scheme_host}{href}");
    }
    let dir = parent_path(base_path);
    alloc::format!("{scheme_host}{dir}{href}")
}

fn split_origin(url: &str) -> (String, &str) {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let scheme = if url.starts_with("https://") {
        "https://"
    } else {
        "http://"
    };
    if let Some(i) = rest.find('/') {
        (alloc::format!("{scheme}{}", &rest[..i]), &rest[i..])
    } else {
        (alloc::format!("{scheme}{rest}"), "/")
    }
}

fn parent_path(path: &str) -> String {
    if let Some(i) = path.rfind('/') {
        String::from(&path[..=i])
    } else {
        String::from("/")
    }
}


/// Build HTTP/1.1 POST with application/x-www-form-urlencoded body.
pub fn build_post_form(host: &str, path: &str, fields: &[(&str, &str)]) -> Vec<u8> {
    let mut body = String::new();
    for (i, (k, v)) in fields.iter().enumerate() {
        if i > 0 {
            body.push('&');
        }
        body.push_str(&urlencode(k));
        body.push('=');
        body.push_str(&urlencode(v));
    }
    let p = if path.is_empty() { "/" } else { path };
    let mut out = Vec::new();
    push_str(&mut out, "POST ");
    push_str(&mut out, p);
    push_str(&mut out, " HTTP/1.1\r\nHost: ");
    push_str(&mut out, host);
    push_str(
        &mut out,
        "\r\nConnection: close\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: ",
    );
    push_str(&mut out, &alloc::format!("{}", body.len()));
    push_str(&mut out, "\r\nUser-Agent: NEURO-X/0.4\r\n\r\n");
    out.extend_from_slice(body.as_bytes());
    out
}

/// Build GET path with application/x-www-form-urlencoded query.
pub fn build_form_get(host: &str, action: &str, fields: &[(&str, &str)]) -> Vec<u8> {
    let mut path = String::from(if action.is_empty() { "/" } else { action });
    if !fields.is_empty() {
        if !path.contains('?') {
            path.push('?');
        } else if !path.ends_with('?') && !path.ends_with('&') {
            path.push('&');
        }
        for (i, (k, v)) in fields.iter().enumerate() {
            if i > 0 {
                path.push('&');
            }
            path.push_str(&urlencode(k));
            path.push('=');
            path.push_str(&urlencode(v));
        }
    }
    build_get(host, &path, &[])
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                const HEX: &[u8] = b"0123456789ABCDEF";
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0xf) as usize] as char);
            }
        }
    }
    out
}

pub fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

pub fn redirect_location(resp: &HttpResponse) -> Option<&str> {
    if !is_redirect(resp.status) {
        return None;
    }
    header_value(resp, "location")
}

/// Decode `Transfer-Encoding: chunked` body into contiguous bytes.
pub fn decode_chunked(body: &[u8]) -> Result<Vec<u8>, HttpError> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < body.len() {
        // size line hex…\r\n
        let Some(line_end) = find_crlf(body, i) else {
            return Err(HttpError::Truncated);
        };
        let size_str = core::str::from_utf8(&body[i..line_end]).map_err(|_| HttpError::BadHeader)?;
        let size_str = size_str.split(';').next().unwrap_or(size_str).trim();
        let size = usize::from_str_radix(size_str, 16).map_err(|_| HttpError::BadHeader)?;
        i = line_end + 2;
        if size == 0 {
            break;
        }
        if i + size > body.len() {
            return Err(HttpError::Truncated);
        }
        out.extend_from_slice(&body[i..i + size]);
        i += size;
        if i + 2 > body.len() || body[i] != b'\r' || body[i + 1] != b'\n' {
            return Err(HttpError::BadHeader);
        }
        i += 2;
    }
    Ok(out)
}

fn find_crlf(buf: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 1 < buf.len() {
        if buf[i] == b'\r' && buf[i + 1] == b'\n' {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// If response is chunked, return decoded body; else return body slice as owned copy.
pub fn response_body(raw: &[u8], resp: &HttpResponse) -> Result<Vec<u8>, HttpError> {
    let body = &raw[resp.body_offset..];
    let te = header_value(resp, "transfer-encoding").unwrap_or("");
    if te.to_ascii_lowercase().split(',').any(|p| p.trim() == "chunked") {
        decode_chunked(body)
    } else {
        Ok(body.to_vec())
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_and_parse() {
        let req = build_get("example.com", "/", &[]);
        let s = core::str::from_utf8(&req).unwrap();
        assert!(s.starts_with("GET / HTTP/1.1\r\n"));
        assert!(s.contains("Host: example.com\r\n"));

        let raw = b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 5\r\n\r\nHello";
        let r = parse_response(raw).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.reason, "OK");
        assert_eq!(header_value(&r, "content-type"), Some("text/html"));
        assert_eq!(&raw[r.body_offset..], b"Hello");
    }

    #[test]
    fn form_get_query() {
        let req = build_form_get("ex.com", "/search", &[("q", "hello world")]);
        let s = core::str::from_utf8(&req).unwrap();
        assert!(s.contains("GET /search?q=hello+world HTTP/1.1"));
        assert!(s.contains("Host: ex.com"));
    }

    #[test]
    fn form_post_body() {
        let req = build_post_form("ex.com", "/login", &[("user", "a b"), ("x", "1")]);
        let s = core::str::from_utf8(&req).unwrap();
        assert!(s.starts_with("POST /login HTTP/1.1\r\n"));
        assert!(s.contains("Content-Type: application/x-www-form-urlencoded"));
        assert!(s.ends_with("user=a+b&x=1"));
    }

    #[test]
    fn redirect_location_header() {
        let raw = b"HTTP/1.1 302 Found\r\nLocation: /next\r\n\r\n";
        let r = parse_response(raw).unwrap();
        assert!(is_redirect(r.status));
        assert_eq!(redirect_location(&r), Some("/next"));
    }

    #[test]
    fn resolve_paths() {
        assert_eq!(
            resolve_url("http://ex.com/a/b.html", "/x"),
            "http://ex.com/x"
        );
        assert_eq!(
            resolve_url("http://ex.com/a/b.html", "c.html"),
            "http://ex.com/a/c.html"
        );
        assert_eq!(
            resolve_url("http://ex.com/a/", "https://y.com/z"),
            "https://y.com/z"
        );
    }

    #[test]
    fn chunked_body() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nHello\r\n6\r\n World\r\n0\r\n\r\n";
        let r = parse_response(raw).unwrap();
        let body = response_body(raw, &r).unwrap();
        assert_eq!(body, b"Hello World");
    }
}
