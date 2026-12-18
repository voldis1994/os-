//! Console + desktop dispatch. Empty Enter never reboots.

extern crate alloc;

use crate::disk;
use crate::exp_disk;
use crate::heap;
use crate::nxm_disk;
use crate::persist;
use crate::desktop::Desktop;
use crate::installer::{self, InstallError};
use crate::keyboard::KeyEvent;
use crate::serial_println;
use nx::logic::prove_type_of;
use nx::browser::Browser;
use nx::memory::MemoryStore;

static mut DESK: Desktop = Desktop::new();
static mut STORE: Option<MemoryStore> = None;
static mut BROWSER: Option<Browser> = None;
static mut PENDING_INSTALL: Option<usize> = None;
static mut PENDING_GPT: Option<usize> = None;

fn clear_pending() {
    unsafe {
        PENDING_INSTALL = None;
        PENDING_GPT = None;
    }
}

fn store() -> &'static mut MemoryStore {
    unsafe {
        if STORE.is_none() {
            STORE = Some(MemoryStore::new());
        }
        STORE.as_mut().unwrap()
    }
}



/// Active tab URL for research seed discovery (no hardcoded hosts).
pub fn browser_active_url() -> Option<alloc::string::String> {
    browser().active().map(|t| t.url.clone())
}

/// Called from net stack when HTTP fetch completes.
pub fn note_http(url: &str, status: u16, raw: &[u8]) {
    crate::research::note_http_body(url, raw);
    let d = desk();
    let br = browser();
    // Reuse active tab when URL matches (reload/back); else open a new tab.
    let reuse = br
        .active()
        .map(|t| t.url.as_str() == url)
        .unwrap_or(false);
    if !reuse {
        let _ = br.open(url);
    } else if let Some(tab) = br.active_mut() {
        tab.status = 0;
        tab.text.clear();
        tab.links.clear();
        tab.title.clear();
    }
    if br.ingest_http(raw) {
        serial_println!("K13 browser ingested status={}", status);
        d.push_log("browser ingested HTTP page");
        if let Some(tab) = br.active_mut() {
            let mut buf = [0u8; 48];
            let p = b"http ";
            buf[..p.len()].copy_from_slice(p);
            let mut n = p.len();
            n += write_u64_into(&mut buf[n..], status as u64);
            let mid = b" links=";
            buf[n..n + mid.len()].copy_from_slice(mid);
            n += mid.len();
            n += write_u64_into(&mut buf[n..], tab.links.len() as u64);
            if let Ok(s) = core::str::from_utf8(&buf[..n]) {
                d.push_log(s);
            }
            // title (truncated for HUD)
            let tb = tab.title.as_bytes();
            let take = tb.len().min(40);
            let mut tbuf = [0u8; 48];
            let pref = b"title ";
            tbuf[..pref.len()].copy_from_slice(pref);
            tbuf[pref.len()..pref.len() + take].copy_from_slice(&tb[..take]);
            if let Ok(s) = core::str::from_utf8(&tbuf[..pref.len() + take]) {
                d.push_log(s);
                serial_println!("K13 {}", s);
            }
        }
    } else {
        d.push_log("browser ingest failed");
    }
    d.mark_dirty();
    d.draw_if_dirty();
}

fn browser() -> &'static mut Browser {
    unsafe {
        if BROWSER.is_none() {
            BROWSER = Some(Browser::new());
        }
        BROWSER.as_mut().unwrap()
    }
}

pub fn desk() -> &'static mut Desktop {
    unsafe { &mut *(&raw mut DESK) }
}

pub fn init(e820_mib: u64, vendor: [u8; 12], _boot_disk_bios: u8) {
    let d = desk();
    d.e820_mib = e820_mib;
    d.cpu_vendor = vendor;
    d.brain_ok = true;
    d.disk_count = disk::disks().len() as u32;
    d.ram_pct = if e820_mib > 0 {
        ((heap::used() as u64 * 100) / e820_mib.saturating_mul(1024 * 1024)).min(100) as i32
    } else {
        0
    };
    match persist::mode() {
        persist::BootMode::Live => d.push_log("Rezims: LIVE (USB) — disks netiek rakstits"),
        persist::BootMode::Installed => d.push_log("Rezims: INSTALETS — dati uz MNXN"),
    }
    // Restore NX-MEMORY only from verified installed data disk
    if let Some(loaded) = nxm_disk::load() {
        unsafe { STORE = Some(loaded) };
        d.push_log("NX-MEMORY loaded from disk");
        serial_println!("K10 NXM facts loaded from disk");
    }
    if exp_disk::init() {
        d.push_log("Experience journal ready");
        if let Some(p) = exp_disk::learner_predict() {
            if p {
                d.push_log("Experience predict: true");
            } else {
                d.push_log("Experience predict: false");
            }
        }
    }

    d.push_log("Desktop online — NEURO-X GENESIS");
    d.push_log("help | !disks | !net | !memory | !exp | !install | hw report");
    d.push_log("=== NEURO-X GENESIS ===");
    d.push_log("1 Parbaudit datoru   (!disks / status)");
    d.push_log("2 Parinstalet        (!install N)");
    d.push_log("3 Atjaunot           (memory / learn)");
    d.push_log("4 Izslegt            (system reboot)");
    d.push_log("Avots: RAM payload (USB). Merki skaties !disks.");
    d.push_log("Tukss Enter / cancel / Esc atcel instalaciju.");
    d.push_log("!learn oak is a type of tree");
    d.draw();
}

pub fn on_key(ev: KeyEvent) {
    let d = desk();
    d.key_count = d.key_count.wrapping_add(1);
    match ev {
        KeyEvent::Char(c) => {
            if d.line_len < d.line.len() {
                d.line[d.line_len] = c;
                d.line_len += 1;
            } else {
                d.push_log("Input too long.");
            }
        }
        KeyEvent::Backspace => {
            if d.line_len > 0 {
                d.line_len -= 1;
                d.line[d.line_len] = 0;
            }
        }
        KeyEvent::Escape => {
            d.line = [0; 72];
            d.line_len = 0;
            clear_pending();
            d.push_log("Cancelled.");
        }
        KeyEvent::Enter => {
            if d.line_len > 0 {
                let mut tmp = [0u8; 72];
                tmp[..d.line_len].copy_from_slice(&d.line[..d.line_len]);
                let line = core::str::from_utf8(&tmp[..d.line_len]).unwrap_or("");
                dispatch(line);
                d.line = [0; 72];
                d.line_len = 0;
            }
        }
        KeyEvent::Other => {}
    }
    d.uptime_ticks = crate::irq::ticks();
    d.events = crate::irq::key_events() as u32;
    d.disk_count = disk::disks().len() as u32;
    d.mark_dirty();
    d.draw_if_dirty();
}

fn refetch_http_url(d: &mut crate::desktop::Desktop, url: &str) {
    if let Some(rest) = url.strip_prefix("http://") {
        let (host, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if !host.is_empty() {
            d.push_log("fetching...");
            d.draw();
            if crate::net::tcp::http_get(host, path).is_some() {
                d.push_log("fetch ok");
            } else {
                d.push_log("fetch failed");
            }
        }
    } else if url.starts_with("https://") {
        d.push_log("HTTPS not ready (use http://)");
    }
}


/// Run a console command line (keyboard Enter or serial automation).
pub fn run_line(line: &str) {
    dispatch(line);
}

fn dispatch(line: &str) {
    let d = desk();
    serial_println!("CMD: {line}");

    // Any cancel / empty / mismatched confirmation consumes and clears the request.
    if eq_ignore(line, "cancel")
        || eq_ignore(line, "!cancel")
        || eq_ignore(line, "abort")
        || line.trim().is_empty()
    {
        if unsafe { PENDING_INSTALL.is_some() || PENDING_GPT.is_some() } {
            clear_pending();
            d.push_log("Instalacija atcelta. Disks nav mainits.");
            serial_println!("install: CANCELLED pending cleared");
            return;
        }
    }

    if let Some(target) = unsafe { PENDING_GPT } {
        if let Some(n) = parse_erase_gpt(line) {
            if n == target {
                clear_pending();
                do_install_gpt(target);
            } else {
                clear_pending();
                d.push_log("ERASE-GPT numurs nesakrit. Atcelts.");
            }
            return;
        }
        // Any other command while GPT pending cancels the request (one-shot).
        clear_pending();
        d.push_log("GPT pieprasijums atcelts (nav ERASE-GPT N).");
        serial_println!("install: GPT pending cleared by other input");
        // Fall through to handle the new command normally.
    }
    if let Some(target) = unsafe { PENDING_INSTALL } {
        if let Some(n) = parse_erase(line) {
            if n == target {
                clear_pending();
                do_install(target);
            } else {
                clear_pending();
                d.push_log("ERASE numurs nesakrit. Atcelts.");
            }
            return;
        }
        clear_pending();
        d.push_log("Instalacijas pieprasijums atcelts (nav ERASE N).");
        serial_println!("install: pending cleared by other input");
        // Fall through.
    }

    if eq_ignore(line, "help") || eq_ignore(line, "!help") {
        d.push_log("!disks  !install NUM  browser open URL  search Q");
        d.push_log("!learn X is a type of Y | Is X a type of Y?");
        d.push_log("!search-engine HOST  (no hardcoded URLs; forms discovered)");
        d.push_log("Unknown asks auto-research via internet forms/links");
        d.push_log("!exp  !exp-bench  (experience journal)");
        return;
    }
    if let Some(url) = line.strip_prefix("browser open ").or_else(|| line.strip_prefix("!browser open ")) {
        let url = url.trim();
        let id = browser().open(url);
        d.push_log("browser tab opened");
        let mut buf = [0u8; 32];
        let p = b"tab id=";
        buf[..p.len()].copy_from_slice(p);
        let n = p.len() + write_u64_into(&mut buf[p.len()..], id as u64);
        if let Ok(s) = core::str::from_utf8(&buf[..n]) {
            d.push_log(s);
        }
        // Live fetch for http://host/path (no TLS)
        if let Some(rest) = url.strip_prefix("http://") {
            let (host, path) = match rest.find('/') {
                Some(i) => (&rest[..i], &rest[i..]),
                None => (rest, "/"),
            };
            if !host.is_empty() {
                d.push_log("fetching...");
                d.draw();
                if crate::net::tcp::http_get(host, path).is_some() {
                    d.push_log("fetch ok");
                } else {
                    d.push_log("fetch failed");
                }
            }
        } else if url.starts_with("https://") {
            d.push_log("HTTPS not ready (use http://)");
        }
        return;
    }
    if let Some(rest) = line.strip_prefix("follow ").or_else(|| line.strip_prefix("!follow ")) {
        let n = parse_usize(rest.trim()).unwrap_or(usize::MAX);
        let href = {
            let Some(tab) = browser().active_mut() else {
                d.push_log("no browser tab");
                return;
            };
            tab.links.get(n).map(|l| l.href.clone())
        };
        let Some(url) = href else {
            d.push_log("follow N — bad index");
            return;
        };
        d.push_log("following link");
        // Re-enter browser open path by synthesizing
        let open = alloc::format!("browser open {url}");
        dispatch(&open);
        return;
    }
    if eq_ignore(line, "browser close") || eq_ignore(line, "!browser close") {
        if browser().close_active() {
            d.push_log("browser tab closed");
        } else {
            d.push_log("no browser tab");
        }
        return;
    }
    if eq_ignore(line, "browser back") || eq_ignore(line, "!back") {
        match browser().back() {
            Some(url) => {
                d.push_log("back");
                refetch_http_url(d, &url);
            }
            None => d.push_log("no back history"),
        }
        return;
    }
    if eq_ignore(line, "browser forward") || eq_ignore(line, "!forward") {
        match browser().forward() {
            Some(url) => {
                d.push_log("forward");
                refetch_http_url(d, &url);
            }
            None => d.push_log("no forward history"),
        }
        return;
    }
    if eq_ignore(line, "browser reload") || eq_ignore(line, "!reload") {
        let url = browser().active().map(|t| t.url.clone());
        match url {
            Some(url) => {
                d.push_log("reload");
                refetch_http_url(d, &url);
            }
            None => d.push_log("no browser tab"),
        }
        return;
    }
    if let Some(q) = line.strip_prefix("search ").or_else(|| line.strip_prefix("!search ")) {
        let q = q.trim();
        if q.is_empty() {
            d.push_log("usage: search QUERY");
            return;
        }
        let Some(tab) = browser().active_mut() else {
            d.push_log("no browser tab — open a page first");
            return;
        };
        // Rank links already ingested into the active tab
        let mut scored: alloc::vec::Vec<(u32, usize)> = alloc::vec::Vec::new();
        let tokens: alloc::vec::Vec<alloc::string::String> = q
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(|t| t.to_ascii_lowercase())
            .collect();
        for (i, link) in tab.links.iter().enumerate() {
            let hay = alloc::format!("{} {}", link.href, link.text).to_ascii_lowercase();
            let mut score = 0u32;
            for t in &tokens {
                if hay.contains(t.as_str()) {
                    score = score.saturating_add(1);
                }
            }
            if score > 0 {
                scored.push((score, i));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        if scored.is_empty() {
            d.push_log("no link hits");
            return;
        }
        d.push_log("search hits:");
        for (n, (_score, idx)) in scored.iter().take(5).enumerate() {
            let link = &tab.links[*idx];
            let mut buf = [0u8; 72];
            buf[0] = b'0' + (n as u8);
            buf[1] = b' ';
            let href = link.href.as_bytes();
            let take = href.len().min(60);
            buf[2..2 + take].copy_from_slice(&href[..take]);
            if let Ok(s) = core::str::from_utf8(&buf[..2 + take]) {
                d.push_log(s);
            }
        }
        return;
    }
    if eq_ignore(line, "net tls") || eq_ignore(line, "!tls") {
        d.push_log("TLS probe (partial)...");
        d.draw();
        crate::net::probe_tls();
        d.push_log("TLS probe done (see serial)");
        return;
    }
    if eq_ignore(line, "net status") || eq_ignore(line, "!net") {
        if crate::pci::find_nic().is_some() {
            d.push_log("NIC present (serial K08/K09)");
        } else {
            d.push_log("NIC none");
        }
        return;
    }
    if eq_ignore(line, "net reconnect") || eq_ignore(line, "!reconnect") {
        d.push_log("net reconnect...");
        d.draw();
        crate::net::arp::probe_qemu_gateway();
        crate::net::dhcp::probe_discover();
        d.push_log("reconnect done (see serial)");
        return;
    }
    if eq_ignore(line, "net ping") || eq_ignore(line, "!ping") {
        d.push_log("ICMP ping gateway...");
        d.draw();
        crate::net::icmp::probe_gateway();
        d.push_log("ping done (see serial)");
        return;
    }
    if eq_ignore(line, "learn page") || eq_ignore(line, "!learn page") {
        let Some(tab) = browser().active_mut() else {
            d.push_log("no page open");
            return;
        };
        if tab.title.is_empty() && tab.text.is_empty() {
            d.push_log("page empty");
            return;
        }
        let title = if tab.title.is_empty() {
            alloc::string::String::from("page")
        } else {
            tab.title.clone()
        };
        // Store "TITLE is a type of web_page" style fact
        let subj = title.chars().take(40).collect::<alloc::string::String>();
        store().learn(&subj, "type_of", "web_page", "page");
        d.push_log("learned page title");
        if persist::allow_persist() {
            if nxm_disk::save(store()) {
                d.push_log("NX-MEMORY saved to disk");
            }
        } else {
            d.push_log("LIVE: fakts RAM (disks netiek rakstits)");
        }
        return;
    }
    if eq_ignore(line, "memory stats") || eq_ignore(line, "!memory") {
        let (a, tot) = store().stats();
        d.push_log("NX-MEMORY RAM+disk facts");
        let mut line = [0u8; 40];
        let pre = b"active=";
        line[..pre.len()].copy_from_slice(pre);
        let mut n = pre.len();
        n += write_u64_into(&mut line[n..], a as u64);
        line[n] = b'/';
        n += 1;
        n += write_u64_into(&mut line[n..], tot as u64);
        if let Ok(s) = core::str::from_utf8(&line[..n]) {
            d.push_log(s);
        }
        return;
    }
    if eq_ignore(line, "status") || eq_ignore(line, "!version") {
        d.push_log(nx::VERSION);
        d.push_log("Mode: graphical desktop / installer");
        let mut buf = [0u8; 64];
        let p = b"heap used/cap KiB ";
        buf[..p.len()].copy_from_slice(p);
        let mut n = p.len();
        n += write_u64_into(&mut buf[n..], (heap::used() / 1024) as u64);
        buf[n] = b'/';
        n += 1;
        n += write_u64_into(&mut buf[n..], (heap::capacity() / 1024) as u64);
        if let Ok(s) = core::str::from_utf8(&buf[..n]) {
            d.push_log(s);
        }
        return;
    }
    if eq_ignore(line, "!exp") || eq_ignore(line, "exp") || eq_ignore(line, "!experience") {
        let mut buf = [0u8; 72];
        let p = b"exp count=";
        buf[..p.len()].copy_from_slice(p);
        let mut n = p.len();
        n += write_u64_into(&mut buf[n..], exp_disk::count());
        let mid = b" id=";
        buf[n..n + mid.len()].copy_from_slice(mid);
        n += mid.len();
        n += write_u64_into(&mut buf[n..], exp_disk::used_id());
        if let Ok(s) = core::str::from_utf8(&buf[..n]) {
            d.push_log(s);
        }
        match exp_disk::learner_predict() {
            Some(true) => d.push_log("predict=true"),
            Some(false) => d.push_log("predict=false"),
            None => d.push_log("predict=none"),
        }
        if !exp_disk::is_ready() {
            d.push_log("journal offline (need MNXN install)");
        } else if exp_disk::is_readonly() {
            d.push_log("journal read-only");
        }
        return;
    }
    if eq_ignore(line, "!exp-bench") || eq_ignore(line, "exp-bench") {
        if persist::is_live() || !exp_disk::is_ready() || exp_disk::is_readonly() {
            d.push_log("exp-bench unavailable (LIVE or no journal)");
            return;
        }
        d.push_log("Experience bench running...");
        d.draw();
        let w = exp_disk::bench_fill(10_000);
        let mut buf = [0u8; 48];
        let p = b"exp-bench wrote=";
        buf[..p.len()].copy_from_slice(p);
        let mut n = p.len();
        n += write_u64_into(&mut buf[n..], w);
        if let Ok(s) = core::str::from_utf8(&buf[..n]) {
            d.push_log(s);
        }
        match exp_disk::learner_predict() {
            Some(true) => d.push_log("predict=true"),
            Some(false) => d.push_log("predict=false"),
            None => d.push_log("predict=none"),
        }
        serial_println!(
            "K10e RAM heap used={} free={}",
            heap::used(),
            heap::free_bytes()
        );
        return;
    }
    if eq_ignore(line, "!disks") || eq_ignore(line, "disks") {
        installer::list_disks_log(|s| {
            desk().push_log(s);
        });
        return;
    }
    if let Some(n) = parse_install_gpt(line) {
        let disks = disk::disks();
        if n >= disks.len() {
            d.push_log("Nederigs merkis. !disks");
            return;
        }
        if disks[n].likely_removable {
            d.push_log("Merkis izskatas pec USB — atteikts.");
            return;
        }
        d.push_log("GPT->MBR + PARINSTALACIJA. Ievadi: ERASE-GPT N");
        push_mib(d, disk::size_mib(&disks[n]));
        unsafe { PENDING_GPT = Some(n); }
        return;
    }
    if let Some(n) = parse_install(line) {
        let disks = disk::disks();
        if n >= disks.len() {
            d.push_log("Nederigs merkis. Lietojiet !disks.");
            return;
        }
        if disks[n].likely_removable {
            d.push_log("Atteikts: merkis izskatas pec USB/removable.");
            return;
        }
        match installer::gpt_status(n) {
            installer::GptStatus::IoError => {
                d.push_log("Diska lasisanas kluda — rakstisana aptureta.");
                return;
            }
            installer::GptStatus::Gpt => {
                d.push_log("GPT merkis. Lietojiet !install-gpt N");
                return;
            }
            installer::GptStatus::MbrOnly => {}
        }
        d.push_log("BRIDINAJUMS: VISI DATI TIKS DZESTI.");
        d.push_log("Ieraksti ekrana: ERASE N");
        push_mib(d, disk::size_mib(&disks[n]));
        unsafe {
            PENDING_INSTALL = Some(n);
        }
        return;
    }
    if eq_ignore(line, "hw report") || eq_ignore(line, "!cpu") || eq_ignore(line, "cpu") {
        let v = core::str::from_utf8(&d.cpu_vendor).unwrap_or("?");
        let mut buf = [0u8; 64];
        let p = b"CPU ";
        buf[..4].copy_from_slice(p);
        let vb = v.as_bytes();
        let take = vb.len().min(50);
        buf[4..4 + take].copy_from_slice(&vb[..take]);
        if let Ok(s) = core::str::from_utf8(&buf[..4 + take]) {
            d.push_log(s);
        }
        return;
    }
    if eq_ignore(line, "system reboot") {
        d.push_log("Reboot requested");
        unsafe {
            crate::port::outb(0x64, 0xFE);
        }
        loop {
            unsafe { core::arch::asm!("hlt") }
        }
    }
    if let Some((s, o)) = parse_learn(line) {
        store().learn(s, "type_of", o, "user");
        d.push_log("New relation learned (NX-MEMORY).");
        serial_println!("TASK learn ok: {} is a type of {}", s, o);
        if persist::allow_persist() {
            if nxm_disk::save(store()) {
                d.push_log("NX-MEMORY saved to disk");
            } else {
                d.push_log("NX-MEMORY disk save failed");
            }
        } else {
            d.push_log("LIVE: fakts tikai RAM — bez diska rakstisanas");
            serial_println!("K10p learn RAM-only (live)");
        }
        return;
    }
    // !search-engine HOST — runtime seed only (host/IP); paths discovered via HTML forms.
    if let Some(host) = line
        .trim()
        .strip_prefix("!search-engine ")
        .or_else(|| line.trim().strip_prefix("search-engine "))
    {
        let host = host.trim();
        if crate::research::set_search_engine(host) {
            store().learn("search_host", "type_of", host, "user");
            d.push_log("Search engine host set (forms/links discovered at runtime).");
            if persist::allow_persist() {
                let _ = nxm_disk::save(store());
            }
        } else {
            d.push_log("Bad search-engine host.");
        }
        return;
    }
    if let Some((s, o)) = parse_ask(line) {
        if prove_type_of(store(), s, o, 8).is_some() {
            d.push_log("Yes — proven from NX-LOGIC.");
            serial_println!("TASK answer: Yes — {} is a type of {} (proven)", s, o);
        } else if !store().query_subject(s).is_empty() {
            d.push_log("No match for that object.");
            serial_println!("TASK answer: No — {} is not proven as {}", s, o);
        } else {
            d.push_log("Unknown — researching web...");
            serial_println!("TASK answer: Unknown — researching {} / {}", s, o);
            if crate::research::research_type_of(store(), s, o) {
                d.push_log("Yes — proven after research.");
                serial_println!("TASK answer: Yes — {} is a type of {} (researched)", s, o);
            } else {
                d.push_log("Unknown: research found no proof.");
                serial_println!("TASK answer: Unknown — research failed for {} / {}", s, o);
            }
        }
        return;
    }
    // Free-form: try web research instead of giving up.
    d.push_log("Not in grammar — researching...");
    serial_println!("TASK answer: researching free-form: {line}");
    let n = crate::research::research_query(store(), line);
    if n > 0 {
        d.push_log("Research ingested claims — ask again with Is X a type of Y?");
        serial_println!("TASK research ingested {} claims", n);
    } else {
        d.push_log("Statement not understood / research empty.");
        serial_println!("TASK answer: not understood: {line}");
    }
}

fn do_install(target: usize) {
    let d = desk();
    d.push_log("Instale un parbauda VISUS sektorus...");
    d.draw();
    persist::begin_install(target);
    let result = installer::install(target);
    persist::end_install();
    match result {
        Ok(()) => {
            d.push_log("INSTALL COMPLETE.");
            d.push_log("Izsledz, iznem USB, iesledz no diska.");
            d.brain_ok = true;
            d.last_error = false;
        }
        Err(InstallError::GptRefused) => {
            d.push_log("GPT atteikts — !install-gpt N");
            d.last_error = true;
        }
        Err(InstallError::GptIoError) => {
            d.push_log("Diska IO kluda (GPT probe).");
            d.last_error = true;
        }
        Err(InstallError::RemovableTarget) => {
            d.push_log("USB/removable merkis atteikts.");
            d.last_error = true;
        }
        Err(InstallError::NoPayload) => {
            d.push_log("Nav RAM payload — boot kluda.");
            d.last_error = true;
        }
        Err(InstallError::TooSmall) => {
            d.push_log("Merkis par mazu.");
            d.last_error = true;
        }
        Err(InstallError::VerifyFail) => {
            d.push_log("INSTALL FAILED — verify.");
            d.last_error = true;
        }
        Err(_) => {
            d.push_log("INSTALL FAILED.");
            d.last_error = true;
        }
    }
}

fn do_install_gpt(target: usize) {
    let d = desk();
    d.push_log("GPT wipe + install...");
    d.draw();
    persist::begin_install(target);
    let result = installer::install_gpt_wipe(target);
    persist::end_install();
    match result {
        Ok(()) => {
            d.push_log("INSTALL COMPLETE (GPT wiped).");
            d.push_log("Izsledz, iznem USB, iesledz no diska.");
            d.brain_ok = true;
            d.last_error = false;
        }
        Err(e) => {
            d.push_log("GPT install FAILED.");
            let _ = e;
            d.last_error = true;
        }
    }
}

fn parse_install(line: &str) -> Option<usize> {
    let l = line.trim();
    let rest = l
        .strip_prefix("!install ")
        .or_else(|| l.strip_prefix("!INSTALL "))
        .or_else(|| l.strip_prefix("install "))?;
    parse_usize(rest.trim())
}

fn parse_install_gpt(line: &str) -> Option<usize> {
    let l = line.trim();
    let rest = l
        .strip_prefix("!install-gpt ")
        .or_else(|| l.strip_prefix("!INSTALL-GPT "))
        .or_else(|| l.strip_prefix("install-gpt "))?;
    parse_usize(rest.trim())
}

fn parse_erase(line: &str) -> Option<usize> {
    let l = line.trim();
    let rest = l
        .strip_prefix("ERASE ")
        .or_else(|| l.strip_prefix("erase "))?;
    parse_usize(rest.trim())
}

fn parse_erase_gpt(line: &str) -> Option<usize> {
    let l = line.trim();
    let rest = l
        .strip_prefix("ERASE-GPT ")
        .or_else(|| l.strip_prefix("erase-gpt "))?;
    parse_usize(rest.trim())
}

fn parse_usize(s: &str) -> Option<usize> {
    if s.is_empty() || s.len() > 3 {
        return None;
    }
    let mut n: usize = 0;
    for b in s.bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        n = n * 10 + (b - b'0') as usize;
    }
    Some(n)
}

fn push_mib(d: &mut Desktop, mib: u64) {
    let mut buf = [0u8; 40];
    let prefix = b"Size MiB=";
    buf[..prefix.len()].copy_from_slice(prefix);
    let mut n = prefix.len();
    n += write_u64_into(&mut buf[n..], mib);
    if let Ok(s) = core::str::from_utf8(&buf[..n]) {
        d.push_log(s);
    }
}

fn write_u64_into(out: &mut [u8], mut v: u64) -> usize {
    if out.is_empty() {
        return 0;
    }
    if v == 0 {
        out[0] = b'0';
        return 1;
    }
    let mut tmp = [0u8; 20];
    let mut n = 0;
    while v > 0 {
        tmp[n] = b'0' + (v % 10) as u8;
        v /= 10;
        n += 1;
    }
    for i in 0..n {
        out[i] = tmp[n - 1 - i];
    }
    n
}

fn eq_ignore(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .all(|(x, y)| x.to_ascii_lowercase() == y.to_ascii_lowercase())
}

fn parse_learn(line: &str) -> Option<(&str, &str)> {
    let l = line.trim();
    let rest = l
        .strip_prefix("!learn ")
        .or_else(|| l.strip_prefix("!LEARN "))
        .or_else(|| l.strip_prefix("learn "))?;
    split_type_of(rest)
}

fn parse_ask(line: &str) -> Option<(&str, &str)> {
    let l = line.trim().trim_end_matches('?');
    let rest = l.strip_prefix("Is ").or_else(|| l.strip_prefix("is "))?;
    split_type_of(rest)
}

fn split_type_of(s: &str) -> Option<(&str, &str)> {
    for sep in [" is a type of ", " a type of ", " type of ", " ir veids "] {
        if let Some((a, b)) = s.split_once(sep) {
            let a = a.trim();
            let b = b.trim();
            if !a.is_empty() && !b.is_empty() {
                return Some((a, b));
            }
        }
    }
    None
}

pub fn tick_redraw() {
    let d = desk();
    d.uptime_ticks = crate::irq::ticks();
    d.events = crate::irq::key_events() as u32;
    // Do not full-repaint on the idle timer — software LFB redraw takes too long
    // and mid-frame captures look broken. Live refresh happens on key input.
}
