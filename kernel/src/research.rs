//! Autonomous web research on Unknown — discover search forms/links at runtime.
//! No Google/Bing API and no hardcoded search-engine URLs in logic.
//! Seed hosts come from: learned `search_host` facts, `!search-engine`, or open tab.

use crate::console;
use crate::net::tcp;
use crate::nxm_disk;
use crate::persist;
use crate::serial_println;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use nx::claims;
use nx::html;
use nx::http;
use nx::logic::prove_type_of;
use nx::memory::MemoryStore;
use nx::websearch;

extern crate alloc;

static mut ENGINE_HOST: [u8; 64] = [0; 64];
static mut ENGINE_LEN: usize = 0;
static mut LAST_BODY: [u8; 4096] = [0; 4096];
static mut LAST_BODY_LEN: usize = 0;
static mut LAST_URL: [u8; 128] = [0; 128];
static mut LAST_URL_LEN: usize = 0;

/// Remember last HTTP response body (set from `console::note_http`).
pub fn note_http_body(url: &str, raw: &[u8]) {
    let take = raw.len().min(4096);
    unsafe {
        LAST_BODY[..take].copy_from_slice(&raw[..take]);
        LAST_BODY_LEN = take;
        let u = url.as_bytes();
        let ut = u.len().min(128);
        LAST_URL[..ut].copy_from_slice(&u[..ut]);
        LAST_URL_LEN = ut;
    }
}

fn last_body() -> &'static [u8] {
    unsafe { &LAST_BODY[..LAST_BODY_LEN] }
}

fn last_url() -> &'static str {
    unsafe { core::str::from_utf8(&LAST_URL[..LAST_URL_LEN]).unwrap_or("") }
}

/// Configure research seed host (name or IPv4, optional :port). Not a full URL hardcode.
pub fn set_search_engine(host: &str) -> bool {
    let h = host.trim();
    if h.is_empty() || h.len() >= 64 {
        return false;
    }
    // Reject full http URLs — caller should pass host only; we discover paths via forms.
    if h.starts_with("http://") || h.starts_with("https://") {
        if let Some(rest) = h
            .strip_prefix("http://")
            .or_else(|| h.strip_prefix("https://"))
        {
            let host_only = rest.split('/').next().unwrap_or("");
            return set_search_engine(host_only);
        }
        return false;
    }
    unsafe {
        ENGINE_HOST[..h.len()].copy_from_slice(h.as_bytes());
        ENGINE_LEN = h.len();
    }
    serial_println!("TASK research engine host={}", h);
    true
}

fn engine_host() -> Option<&'static str> {
    unsafe {
        if ENGINE_LEN == 0 {
            None
        } else {
            core::str::from_utf8(&ENGINE_HOST[..ENGINE_LEN]).ok()
        }
    }
}

fn host_from_url(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))?;
    Some(rest.split('/').next().unwrap_or(""))
}

fn path_from_url(url: &str) -> &str {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
        .unwrap_or(url);
    match rest.find('/') {
        Some(i) => &rest[i..],
        None => "/",
    }
}

fn body_html(raw: &[u8]) -> &str {
    if let Ok(resp) = http::parse_response(raw) {
        core::str::from_utf8(&raw[resp.body_offset..]).unwrap_or("")
    } else {
        core::str::from_utf8(raw).unwrap_or("")
    }
}

/// Pick a GET form with a text-like field (prefer name q/query/search).
fn pick_search_form(forms: &[html::Form]) -> Option<(&html::Form, &str)> {
    for f in forms {
        if f.method != "get" && !f.method.is_empty() {
            continue;
        }
        let mut prefer: Option<&str> = None;
        let mut any: Option<&str> = None;
        for field in &f.fields {
            let k = field.kind.as_str();
            if k == "hidden" || k == "submit" || k == "button" {
                continue;
            }
            let n = field.name.to_ascii_lowercase();
            if n == "q" || n == "query" || n == "search" || n == "wd" {
                prefer = Some(field.name.as_str());
            } else if any.is_none() && (k == "text" || k == "search" || k.is_empty() || k == "textarea")
            {
                any = Some(field.name.as_str());
            }
        }
        if let Some(n) = prefer.or(any) {
            return Some((f, n));
        }
    }
    None
}

fn fetch(host: &str, path: &str) -> bool {
    serial_println!("TASK research GET http://{}{}", host, path);
    tcp::http_get(host, path).is_some() && !last_body().is_empty()
}

fn learn_claims(store: &mut MemoryStore, html_or_text: &str, source: &str) -> usize {
    // Prefer visible text so tags never become subjects.
    let (text, _) = html::extract(html_or_text);
    let mut n = 0usize;
    for (s, o) in claims::extract_type_of_claims(&text) {
        let s = s.trim();
        let o = o.trim();
        if s.is_empty() || o.is_empty() {
            continue;
        }
        if s.starts_with('<') || o.starts_with('<') {
            continue;
        }
        store.learn(s, "type_of", o, source);
        serial_println!("TASK research learned: {} type_of {}", s, o);
        n += 1;
    }
    n
}

/// Run research for an Unknown type_of ask. Returns true if proof succeeds after.
pub fn research_type_of(store: &mut MemoryStore, subject: &str, object: &str) -> bool {
    let query = format!("{} is a type of {}", subject, object);
    serial_println!("TASK research start: {}", query);

    // 1) Seed host: configured engine, else open browser tab host, else learned search_host.
    let mut seeds: Vec<String> = Vec::new();
    if let Some(h) = engine_host() {
        seeds.push(String::from(h));
    }
    for f in store.query_subject("search_host") {
        // facts: search_host type_of <hostname>
        if f.predicate == "type_of" && !f.object.is_empty() {
            seeds.push(f.object.clone());
        }
    }
    // Only fall back to open-tab host when no explicit engine was configured
    // (avoids net bring-up example.com hijacking research).
    if seeds.is_empty() {
        if let Some(tab) = console::browser_active_url() {
            if let Some(h) = host_from_url(&tab) {
                if !h.is_empty() {
                    seeds.push(String::from(h));
                }
            }
        }
    }
    seeds.sort();
    seeds.dedup();
    if seeds.is_empty() {
        serial_println!("TASK research FAIL: no search host (use !search-engine HOST)");
        return false;
    }

    let mut learned = 0usize;
    for host in &seeds {
        // Discover home page — paths come from forms/links, not hardcoded /search.
        if !fetch(host, "/") {
            continue;
        }
        let raw = last_body();
        let html_body = body_html(raw);
        let base = last_url();
        learned += learn_claims(store, html_body, base);

        let forms = html::extract_forms(html_body);
        if let Some((form, field)) = pick_search_form(&forms) {
            let action = if form.action.is_empty() {
                "/"
            } else {
                form.action.as_str()
            };
            let abs = http::resolve_url(base, action);
            let (rh, rp) = match abs.strip_prefix("http://") {
                Some(rest) => match rest.find('/') {
                    Some(i) => (&rest[..i], &rest[i..]),
                    None => (rest, "/"),
                },
                None => (host.as_str(), action),
            };
            // Build query path from discovered form action + field name.
            let mut path = String::from(rp);
            if !path.contains('?') {
                path.push('?');
            } else if !path.ends_with('?') && !path.ends_with('&') {
                path.push('&');
            }
            // urlencode manually via http helper by building a fake form get path
            let req = http::build_form_get(rh, rp, &[(field, query.as_str())]);
            // Extract path from GET line of request
            let req_s = core::str::from_utf8(&req).unwrap_or("");
            let qpath = req_s
                .strip_prefix("GET ")
                .and_then(|r| r.split_whitespace().next())
                .unwrap_or(path.as_str());
            if fetch(rh, qpath) {
                let raw2 = last_body();
                let body2 = body_html(raw2);
                let base2 = last_url();
                learned += learn_claims(store, body2, base2);
                // Follow top ranked links (addresses discovered from page, not hardcoded).
                let hits = websearch::rank_links(base2, body2, &query, 3);
                for hit in hits {
                    if let Some(h) = host_from_url(&hit.url) {
                        let p = path_from_url(&hit.url);
                        if fetch(h, p) {
                            learned += learn_claims(store, body_html(last_body()), last_url());
                        }
                    }
                }
            }
        } else {
            // No form: still crawl ranked links on the seed page.
            let hits = websearch::rank_links(base, html_body, &query, 3);
            for hit in hits {
                if let Some(h) = host_from_url(&hit.url) {
                    let p = path_from_url(&hit.url);
                    if fetch(h, p) {
                        learned += learn_claims(store, body_html(last_body()), last_url());
                    }
                }
            }
        }

        if prove_type_of(store, subject, object, 8).is_some() {
            if persist::allow_persist() {
                let _ = nxm_disk::save(store);
            }
            serial_println!(
                "TASK research OK learned={} proof Yes for {} / {}",
                learned,
                subject,
                object
            );
            return true;
        }
    }

    if persist::allow_persist() && learned > 0 {
        let _ = nxm_disk::save(store);
    }
    serial_println!(
        "TASK research done learned={} still Unknown for {} / {}",
        learned,
        subject,
        object
    );
    false
}

/// Free-form question: research using the whole line as query tokens.
pub fn research_query(store: &mut MemoryStore, query: &str) -> usize {
    serial_println!("TASK research query: {}", query);
    let mut seeds: Vec<String> = Vec::new();
    if let Some(h) = engine_host() {
        seeds.push(String::from(h));
    }
    if seeds.is_empty() {
        serial_println!("TASK research FAIL: no search host (use !search-engine HOST)");
        return 0;
    }
    let mut learned = 0usize;
    for host in &seeds {
        if !fetch(host, "/") {
            continue;
        }
        let html_body = body_html(last_body());
        let base = last_url();
        learned += learn_claims(store, html_body, base);
        let forms = html::extract_forms(html_body);
        if let Some((form, field)) = pick_search_form(&forms) {
            let action = if form.action.is_empty() {
                "/"
            } else {
                form.action.as_str()
            };
            let abs = http::resolve_url(base, action);
            let (rh, rp) = match abs.strip_prefix("http://") {
                Some(rest) => match rest.find('/') {
                    Some(i) => (&rest[..i], &rest[i..]),
                    None => (rest, "/"),
                },
                None => (host.as_str(), action),
            };
            let req = http::build_form_get(rh, rp, &[(field, query)]);
            let req_s = core::str::from_utf8(&req).unwrap_or("");
            if let Some(qpath) = req_s
                .strip_prefix("GET ")
                .and_then(|r| r.split_whitespace().next())
            {
                if fetch(rh, qpath) {
                    learned += learn_claims(store, body_html(last_body()), last_url());
                    let body2 = body_html(last_body());
                    let hits = websearch::rank_links(last_url(), body2, query, 3);
                    for hit in hits {
                        if let Some(h) = host_from_url(&hit.url) {
                            if fetch(h, path_from_url(&hit.url)) {
                                learned += learn_claims(store, body_html(last_body()), last_url());
                            }
                        }
                    }
                }
            }
        }
    }
    if persist::allow_persist() && learned > 0 {
        let _ = nxm_disk::save(store);
    }
    serial_println!("TASK research query learned={}", learned);
    learned
}
