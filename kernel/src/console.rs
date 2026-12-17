//! Console line editor + command dispatch. Empty Enter = ignore (no reboot).

use crate::ata;
use crate::hud::HudState;
use crate::installer::{self, InstallError};
use crate::keyboard::KeyEvent;
use crate::{cpuid, serial_println};

static mut HUD: HudState = HudState::new();
static mut FACT_SUBJ: [u8; 32] = [0; 32];
static mut FACT_OBJ: [u8; 32] = [0; 32];
static mut FACT_LEN_S: usize = 0;
static mut FACT_LEN_O: usize = 0;
static mut HAS_FACT: bool = false;
static mut BOOT_DISK_ATA: usize = 0;
static mut PENDING_INSTALL: Option<usize> = None;

pub fn hud() -> &'static mut HudState {
    unsafe { &mut *(&raw mut HUD) }
}

pub fn init(e820_mib: u64, vendor: [u8; 12], boot_disk_bios: u8) {
    ata::init();
    // BIOS 0x80 → first ATA we found (best effort)
    let ata_idx = if boot_disk_bios >= 0x80 {
        (boot_disk_bios - 0x80) as usize
    } else {
        0
    };
    unsafe {
        BOOT_DISK_ATA = ata_idx.min(ata::drives().len().saturating_sub(1));
    }

    let h = hud();
    h.e820_usable_mib = e820_mib;
    h.cpu_vendor = vendor;
    h.brain_ok = true;
    h.disk_count = ata::drives().len() as u32;
    h.push_log("K11 UI ready — USB INSTALLER / recovery");
    h.push_log("help | !disks | !install NUM | hw report");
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
            unsafe {
                PENDING_INSTALL = None;
            }
            h.push_log("Cancelled.");
        }
        KeyEvent::Enter => {
            if h.line_len == 0 {
                // empty — ignore (never reboot)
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
    h.disk_count = ata::drives().len() as u32;
    crate::hud::draw(h);
}

fn dispatch(line: &str) {
    let h = hud();
    serial_println!("CMD: {line}");

    // Pending destructive confirm
    if let Some(target) = unsafe { PENDING_INSTALL } {
        if let Some(n) = parse_erase(line) {
            if n == target {
                unsafe {
                    PENDING_INSTALL = None;
                }
                do_install(target);
            } else {
                h.push_log("ERASE number mismatch. Cancelled.");
                unsafe {
                    PENDING_INSTALL = None;
                }
            }
            return;
        }
        h.push_log("Type ERASE N to confirm, or ESC to cancel.");
        return;
    }

    if eq_ignore(line, "help") || eq_ignore(line, "!help") {
        h.push_log("!disks  !install NUM  status  hw report");
        h.push_log("!learn X is a type of Y | Is X a type of Y?");
        h.push_log("system reboot (explicit only)");
        return;
    }
    if eq_ignore(line, "status") || eq_ignore(line, "!version") {
        h.push_log(nx::VERSION);
        h.push_log("Mode: USB installer / recovery");
        return;
    }
    if eq_ignore(line, "!disks") || eq_ignore(line, "disks") {
        installer::list_disks_log(|s| {
            hud().push_log(s);
        });
        return;
    }
    if let Some(n) = parse_install(line) {
        let drives = ata::drives();
        if n >= drives.len() {
            h.push_log("Invalid target. Use !disks.");
            return;
        }
        let src = unsafe { BOOT_DISK_ATA };
        if n == src {
            h.push_log("Refusing install onto boot/USB disk.");
            return;
        }
        if installer::is_gpt(n) {
            h.push_log("GPT disks refused. Use MBR target.");
            return;
        }
        let mib = drives[n].size_mib();
        h.push_log("TARGET will be ERASED. Type ERASE N");
        push_mib(h, mib);
        unsafe {
            PENDING_INSTALL = Some(n);
        }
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
        return;
    }
    if eq_ignore(line, "system reboot") {
        h.push_log("Reboot requested");
        serial_println!("system reboot requested");
        unsafe {
            crate::port::outb(0x64, 0xFE);
        }
        loop {
            unsafe { core::arch::asm!("hlt") }
        }
    }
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
}

fn do_install(target: usize) {
    let h = hud();
    let src = unsafe { BOOT_DISK_ATA };
    h.push_log("Installing and verifying...");
    crate::hud::draw(h);
    match installer::install(src, target) {
        Ok(()) => {
            h.push_log("INSTALL COMPLETE.");
            h.push_log("Power off, remove USB, boot disk.");
            h.brain_ok = true;
            h.last_error = false;
        }
        Err(InstallError::GptRefused) => {
            h.push_log("GPT disks refused.");
            h.last_error = true;
        }
        Err(InstallError::SameDisk) => {
            h.push_log("Cannot install onto source disk.");
            h.last_error = true;
        }
        Err(InstallError::TooSmall) => {
            h.push_log("Target too small.");
            h.last_error = true;
        }
        Err(InstallError::VerifyFail) => {
            h.push_log("INSTALL FAILED — verify error.");
            h.last_error = true;
        }
        Err(_) => {
            h.push_log("INSTALL FAILED OR UNSUPPORTED DISK.");
            h.last_error = true;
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

fn parse_erase(line: &str) -> Option<usize> {
    let l = line.trim();
    let rest = l
        .strip_prefix("ERASE ")
        .or_else(|| l.strip_prefix("erase "))?;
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

fn push_mib(h: &mut HudState, mib: u64) {
    let mut buf = [0u8; 40];
    let prefix = b"Size MiB=";
    buf[..prefix.len()].copy_from_slice(prefix);
    let mut n = prefix.len();
    n += write_u64_into(&mut buf[n..], mib);
    if let Ok(s) = core::str::from_utf8(&buf[..n]) {
        h.push_log(s);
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

pub fn tick_redraw() {
    let h = hud();
    h.uptime_ticks = crate::irq::ticks();
    crate::hud::draw(h);
    let _ = cpuid::vendor();
}
