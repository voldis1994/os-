//! VGA text mode 80x25 — JARVIS cyan-on-black HUD surface.

const VGA: usize = 0xB8000;
pub const WIDTH: usize = 80;
pub const HEIGHT: usize = 25;

/// Cyan on black
pub const ATTR_CYAN: u8 = 0x0B;
pub const ATTR_DIM: u8 = 0x03;
pub const ATTR_RED: u8 = 0x0C;
pub const ATTR_GREEN: u8 = 0x0A;
pub const ATTR_YELLOW: u8 = 0x0E;
pub const ATTR_WHITE: u8 = 0x0F;

pub fn clear(attr: u8) {
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            put_char(x, y, b' ', attr);
        }
    }
}

pub fn put_char(x: usize, y: usize, ch: u8, attr: u8) {
    if x >= WIDTH || y >= HEIGHT {
        return;
    }
    let off = (y * WIDTH + x) * 2;
    unsafe {
        let p = (VGA + off) as *mut u8;
        *p = ch;
        *p.add(1) = attr;
    }
}

pub fn write_str(x: usize, y: usize, s: &str, attr: u8) {
    let mut cx = x;
    for b in s.bytes() {
        if cx >= WIDTH {
            break;
        }
        put_char(cx, y, b, attr);
        cx += 1;
    }
}

pub fn write_bytes(x: usize, y: usize, bytes: &[u8], attr: u8) {
    let mut cx = x;
    for &b in bytes {
        if cx >= WIDTH {
            break;
        }
        put_char(cx, y, b, attr);
        cx += 1;
    }
}

pub fn fill_row(y: usize, ch: u8, attr: u8) {
    for x in 0..WIDTH {
        put_char(x, y, ch, attr);
    }
}
