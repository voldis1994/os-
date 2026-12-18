//! Input/timer via polling (I1). Full IDT IRQ path is next — Enter must never reboot.

use crate::keyboard;

static mut TICKS: u64 = 0;
static mut KEY_EVENTS: u64 = 0;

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
}
