//! Console line editor + command dispatch. Empty Enter = ignore (no reboot).

use crate::hud::HudState;
use crate::keyboard::KeyEvent;
use crate::{cpuid, serial_println};

static mut HUD: HudState = HudState::new();
static mut FACT_SUBJ: [u8; 32] = [0; 32];
static mut FACT_OBJ: [u8; 32] = [0; 32];
static mut FACT_LEN_S: usize = 0;
static mut FACT_LEN_O: usize = 0;
static mut HAS_FACT: bool = false;

pub fn hud() -> &'static mut HudState {
    unsafe { &mut *(&raw mut HUD) }
}

pub fn init(e820_mib: u64, vendor: [u8; 12]) {
    let h = hud();
    h.e820_usable_mib = e820_mib;
    h.cpu_vendor = vendor;
    h.brain_ok = true;
    h.push_log("K11 UI ready");
    h.push_log("Type help | status | hw report");
    h.push_log("!learn oak is a type of tree");
    crate::hud::draw(h);
}

pub fn on_key(ev: KeyEvent) {
    let h = hud();
    h.key_count = h.key_count.wrapping_add(1);
    match ev {
        KeyEvent::Char(c) => {
            if h.line_len < h.line.len() {
                h.line[h.line_len] = c;
                h.line_len += 1;
            } else {
                h.push_log("Input too long.");
            }
        }
        KeyEvent::Backspace => {
            if h.line_len > 0 {
                h.line_len -= 1;
                h.line[h.line_len] = 0;
            }
        }
        KeyEvent::Escape => {
            h.line = [0; 72];
            h.line_len = 0;
        }
        KeyEvent::Enter => {
            // CRITICAL: Enter must NOT call reset/reboot (§20)
            if h.line_len == 0 {
                // empty — ignore
            } else {
                let mut tmp = [0u8; 72];
                tmp[..h.line_len].copy_from_slice(&h.line[..h.line_len]);
                let line = core::str::from_utf8(&tmp[..h.line_len]).unwrap_or("");
                dispatch(line);
                h.line = [0; 72];
                h.line_len = 0;
            }
        }
        KeyEvent::Other => {}
    }
    h.uptime_ticks = crate::irq::ticks();
    h.events_per_sec = crate::irq::key_events() as u32;
    crate::hud::draw(h);
}

fn dispatch(line: &str) {
    let h = hud();
    serial_println!("CMD: {line}");
    let lower = line.as_bytes();
    // help
    if eq_ignore(line, "help") || eq_ignore(line, "!help") {
        h.push_log("help status hw report !learn X is a type of Y");
        h.push_log("Is X a type of Y? | system reboot (explicit only)");
        return;
    }
    if eq_ignore(line, "status") || eq_ignore(line, "!version") {
        h.push_log(nx::VERSION);
        return;
    }
    if eq_ignore(line, "hw report") || eq_ignore(line, "!cpu") || eq_ignore(line, "cpu") {
        let mut buf = [0u8; 78];
        let v = core::str::from_utf8(&h.cpu_vendor).unwrap_or("?");
        let msg = b"CPU vendor: ";
        let mut n = 0;
        buf[n..n + msg.len()].copy_from_slice(msg);
        n += msg.len();
        let vb = v.as_bytes();
        let take = vb.len().min(60);
        buf[n..n + take].copy_from_slice(&vb[..take]);
        n += take;
        if let Ok(s) = core::str::from_utf8(&buf[..n]) {
            h.push_log(s);
        }
        let _ = lower;
        return;
    }
    if eq_ignore(line, "system reboot") {
        h.push_log("Reboot requested — halting safely");
        serial_println!("system reboot requested");
        // Triple fault not used; keyboard controller pulse
        unsafe {
            crate::port::outb(0x64, 0xFE);
        }
        loop {
            unsafe { core::arch::asm!("hlt") }
        }
    }
    // !learn X is a type of Y
    if let Some((s, o)) = parse_learn(line) {
        store_fact(s, o);
        h.push_log("New relation learned (user premise).");
        return;
    }
    if let Some((s, o)) = parse_ask(line) {
        if fact_matches(s, o) {
            h.push_log("Yes — proven from stored premise.");
        } else if has_subject(s) {
            h.push_log("No match for that object.");
        } else {
            h.push_log("Unknown: no proof in current memory.");
        }
        return;
    }
    h.push_log("Statement not understood.");
    h.last_error = false;
}

fn eq_ignore(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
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

fn store_fact(s: &str, o: &str) {
    unsafe {
        FACT_SUBJ = [0; 32];
        FACT_OBJ = [0; 32];
        let sb = s.as_bytes();
        let ob = o.as_bytes();
        let ns = sb.len().min(32);
        let no = ob.len().min(32);
        FACT_SUBJ[..ns].copy_from_slice(&sb[..ns]);
        FACT_OBJ[..no].copy_from_slice(&ob[..no]);
        FACT_LEN_S = ns;
        FACT_LEN_O = no;
        HAS_FACT = true;
    }
}

fn fact_matches(s: &str, o: &str) -> bool {
    unsafe {
        if !HAS_FACT {
            return false;
        }
        &FACT_SUBJ[..FACT_LEN_S] == s.as_bytes() && &FACT_OBJ[..FACT_LEN_O] == o.as_bytes()
    }
}

fn has_subject(s: &str) -> bool {
    unsafe { HAS_FACT && &FACT_SUBJ[..FACT_LEN_S] == s.as_bytes() }
}

#[allow(dead_code)]
pub fn tick_redraw() {
    let h = hud();
    h.uptime_ticks = crate::irq::ticks();
    crate::hud::draw(h);
    let _ = cpuid::vendor();
}
