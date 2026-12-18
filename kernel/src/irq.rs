//! Input/timer via polling (I1). Full IDT IRQ path is next — Enter must never reboot.

use crate::keyboard;
use crate::serial;

static mut TICKS: u64 = 0;
static mut KEY_EVENTS: u64 = 0;
static mut SER_LINE: [u8; 120] = [0; 120];
static mut SER_LEN: usize = 0;

pub fn ticks() -> u64 {
    unsafe { TICKS }
}

pub fn key_events() -> u64 {
    unsafe { KEY_EVENTS }
}

pub fn poll() {
    unsafe {
        TICKS = TICKS.wrapping_add(1);
    }
    while let Some(ev) = keyboard::poll() {
        unsafe {
            KEY_EVENTS = KEY_EVENTS.wrapping_add(1);
        }
        crate::console::on_key(ev);
    }
    // Serial command channel (QEMU automation): lines ending in \n/\r
    while let Some(b) = serial::try_read() {
        unsafe {
            if b == b'\n' || b == b'\r' {
                if SER_LEN > 0 {
                    if let Ok(s) = core::str::from_utf8(&SER_LINE[..SER_LEN]) {
                        crate::console::run_line(s);
                    }
                    SER_LEN = 0;
                }
            } else if b == 0x08 || b == 0x7f {
                SER_LEN = SER_LEN.saturating_sub(1);
            } else if SER_LEN < SER_LINE.len() && b >= 0x20 && b < 0x7f {
                SER_LINE[SER_LEN] = b;
                SER_LEN += 1;
            }
        }
    }
}
