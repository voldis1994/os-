//! Linear framebuffer graphics (VBE LFB) — cyan-on-black desktop primitives.

use crate::boot_info::BootInfo;

pub const CYAN: u32 = 0x00_2E_E6_FF;
pub const CYAN_DIM: u32 = 0x00_0A_4A_66;
pub const CYAN_BRIGHT: u32 = 0x00_7F_F7_FF;
pub const GREEN: u32 = 0x00_22_FF_88;
pub const RED: u32 = 0x00_FF_33_55;
pub const YELLOW: u32 = 0x00_FF_CC_33;
pub const WHITE: u32 = 0x00_E8_F4_FF;
pub const BLACK: u32 = 0x00_00_00_00;
pub const PANEL: u32 = 0x00_02_08_10;

static mut FB: Framebuffer = Framebuffer::empty();

pub struct Framebuffer {
    pub base: usize,
    pub width: usize,
    pub height: usize,
    pub pitch: usize,
    pub bpp: u32,
    pub ok: bool,
}

impl Framebuffer {
    pub const fn empty() -> Self {
        Self {
            base: 0,
            width: 0,
            height: 0,
            pitch: 0,
            bpp: 0,
            ok: false,
        }
    }
}

pub fn init(bi: &BootInfo) -> bool {
    if bi.framebuffer_base == 0 || bi.framebuffer_width == 0 || bi.framebuffer_bpp() < 24 {
        unsafe {
            FB.ok = false;
        }
        return false;
    }
    unsafe {
        FB = Framebuffer {
            base: bi.framebuffer_base as usize,
            width: bi.framebuffer_width as usize,
            height: bi.framebuffer_height as usize,
            pitch: bi.framebuffer_pitch as usize,
            bpp: bi.framebuffer_format,
            ok: true,
        };
    }
    true
}

pub fn fb() -> &'static Framebuffer {
    unsafe { &*(&raw const FB) }
}

pub fn clear(color: u32) {
    let f = fb();
    if !f.ok {
        return;
    }
    // Fast path: fill scanlines
    for y in 0..f.height {
        for x in 0..f.width {
            put_pixel(x, y, color);
        }
    }
}

#[inline]
pub fn put_pixel(x: usize, y: usize, color: u32) {
    let f = fb();
    if !f.ok || x >= f.width || y >= f.height {
        return;
    }
    let r = ((color >> 16) & 0xFF) as u8;
    let g = ((color >> 8) & 0xFF) as u8;
    let b = (color & 0xFF) as u8;
    unsafe {
        if f.bpp >= 32 {
            let ptr = (f.base + y * f.pitch + x * 4) as *mut u32;
            // XRGB / BGRA — QEMU LFB typically byte order B,G,R,X in memory little-endian as 0x00RRGGBB write
            *ptr = color & 0x00FF_FFFF;
        } else {
            // 24bpp BGR packed
            let ptr = (f.base + y * f.pitch + x * 3) as *mut u8;
            *ptr = b;
            *ptr.add(1) = g;
            *ptr.add(2) = r;
        }
    }
}

pub fn fill_rect(x: usize, y: usize, w: usize, h: usize, color: u32) {
    for yy in y..y.saturating_add(h).min(fb().height) {
        for xx in x..x.saturating_add(w).min(fb().width) {
            put_pixel(xx, yy, color);
        }
    }
}

pub fn hline(x: usize, y: usize, w: usize, color: u32) {
    for i in 0..w {
        put_pixel(x + i, y, color);
    }
}

pub fn vline(x: usize, y: usize, h: usize, color: u32) {
    for i in 0..h {
        put_pixel(x, y + i, color);
    }
}

pub fn rect_outline(x: usize, y: usize, w: usize, h: usize, color: u32) {
    if w == 0 || h == 0 {
        return;
    }
    hline(x, y, w, color);
    hline(x, y + h - 1, w, color);
    vline(x, y, h, color);
    vline(x + w - 1, y, h, color);
}

/// Bresenham line
pub fn line(mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: u32) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x0 >= 0 && y0 >= 0 {
            put_pixel(x0 as usize, y0 as usize, color);
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

pub fn circle(cx: i32, cy: i32, r: i32, color: u32) {
    let mut x = -r;
    let mut y = 0;
    let mut err = 2 - 2 * r;
    loop {
        put_i(cx - x, cy + y, color);
        put_i(cx - y, cy - x, color);
        put_i(cx + x, cy - y, color);
        put_i(cx + y, cy + x, color);
        let r_err = err;
        if r_err <= y {
            y += 1;
            err += y * 2 + 1;
        }
        if r_err > x || err > y {
            x += 1;
            err += x * 2 + 1;
        }
        if x >= 0 {
            break;
        }
    }
}

pub fn fill_circle(cx: i32, cy: i32, r: i32, color: u32) {
    for dy in -r..=r {
        for dx in -r..=r {
            if dx * dx + dy * dy <= r * r {
                put_i(cx + dx, cy + dy, color);
            }
        }
    }
}

fn put_i(x: i32, y: i32, color: u32) {
    if x >= 0 && y >= 0 {
        put_pixel(x as usize, y as usize, color);
    }
}

/// Arc gauge 0..100 along ~270° sweep. Integer trig (sin/cos * 256).
pub fn arc_gauge(cx: i32, cy: i32, r: i32, pct: i32, color: u32, track: u32) {
    circle(cx, cy, r, track);
    let pct = pct.clamp(0, 100);
    let n = (pct * 64) / 100;
    for i in 0..n {
        // 135° .. 405° in 64 steps → index into 256-circle table
        let deg = 135 + (i * 270) / 64;
        let (s, c) = sin_cos_deg(deg);
        let x = cx + (c * r) / 256;
        let y = cy + (s * r) / 256;
        put_i(x, y, color);
        put_i(x + 1, y, color);
    }
}

/// Returns (sin, cos) scaled by 256 for integer degrees.
fn sin_cos_deg(mut deg: i32) -> (i32, i32) {
    deg %= 360;
    if deg < 0 {
        deg += 360;
    }
    // 0..90 table of sin*256
    static SIN90: [i32; 91] = [
        0, 4, 9, 13, 18, 22, 27, 31, 36, 40, 44, 49, 53, 58, 62, 66, 71, 75, 79, 83, 88, 92, 96,
        100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 139, 143, 147, 150, 154, 158, 161, 165,
        168, 171, 175, 178, 181, 184, 187, 190, 193, 196, 199, 202, 204, 207, 210, 212, 215, 217,
        219, 222, 224, 226, 228, 230, 232, 234, 236, 237, 239, 241, 242, 243, 245, 246, 247, 248,
        249, 250, 251, 252, 253, 253, 254, 254, 255, 255, 255, 255, 255, 256,
    ];
    let (s, c) = match deg {
        0..=90 => (SIN90[deg as usize], SIN90[(90 - deg) as usize]),
        91..=180 => (SIN90[(180 - deg) as usize], -SIN90[(deg - 90) as usize]),
        181..=270 => (-SIN90[(deg - 180) as usize], -SIN90[(270 - deg) as usize]),
        _ => (-SIN90[(360 - deg) as usize], SIN90[(deg - 270) as usize]),
    };
    (s, c)
}

/// 8x8 font for ASCII 32..127 — generated bit patterns
pub fn draw_char(x: usize, y: usize, ch: u8, color: u32, scale: usize) {
    let glyph = glyph8(ch);
    for row in 0..8 {
        let bits = glyph[row];
        for col in 0..8 {
            if bits & (0x80 >> col) != 0 {
                fill_rect(x + col * scale, y + row * scale, scale, scale, color);
            }
        }
    }
}

pub fn draw_text(mut x: usize, y: usize, s: &str, color: u32, scale: usize) {
    for b in s.bytes() {
        draw_char(x, y, b, color, scale);
        x += 8 * scale + scale;
    }
}

pub fn draw_text_bytes(mut x: usize, y: usize, bytes: &[u8], color: u32, scale: usize) {
    for &b in bytes {
        if b == 0 {
            break;
        }
        draw_char(x, y, b, color, scale);
        x += 8 * scale + scale;
    }
}

fn glyph8(ch: u8) -> [u8; 8] {
    // Compact recognizable 8x8 glyphs
    match ch {
        b' ' => [0; 8],
        b'!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        b'#' => [0x24, 0x24, 0x7E, 0x24, 0x7E, 0x24, 0x24, 0x00],
        b'*' => [0x00, 0x24, 0x18, 0x7E, 0x18, 0x24, 0x00, 0x00],
        b'+' => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
        b'-' => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
        b'/' => [0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x00, 0x00],
        b':' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00],
        b'<' => [0x08, 0x10, 0x20, 0x40, 0x20, 0x10, 0x08, 0x00],
        b'>' => [0x20, 0x10, 0x08, 0x04, 0x08, 0x10, 0x20, 0x00],
        b'?' => [0x3C, 0x42, 0x02, 0x0C, 0x10, 0x00, 0x10, 0x00],
        b'0' => [0x3C, 0x42, 0x46, 0x4A, 0x52, 0x62, 0x3C, 0x00],
        b'1' => [0x08, 0x18, 0x08, 0x08, 0x08, 0x08, 0x3E, 0x00],
        b'2' => [0x3C, 0x42, 0x02, 0x0C, 0x30, 0x40, 0x7E, 0x00],
        b'3' => [0x3C, 0x42, 0x02, 0x1C, 0x02, 0x42, 0x3C, 0x00],
        b'4' => [0x04, 0x0C, 0x14, 0x24, 0x7E, 0x04, 0x04, 0x00],
        b'5' => [0x7E, 0x40, 0x7C, 0x02, 0x02, 0x42, 0x3C, 0x00],
        b'6' => [0x1C, 0x20, 0x40, 0x7C, 0x42, 0x42, 0x3C, 0x00],
        b'7' => [0x7E, 0x02, 0x04, 0x08, 0x10, 0x10, 0x10, 0x00],
        b'8' => [0x3C, 0x42, 0x42, 0x3C, 0x42, 0x42, 0x3C, 0x00],
        b'9' => [0x3C, 0x42, 0x42, 0x3E, 0x02, 0x04, 0x38, 0x00],
        b'A' | b'a' => [0x18, 0x24, 0x42, 0x7E, 0x42, 0x42, 0x42, 0x00],
        b'B' | b'b' => [0x7C, 0x42, 0x42, 0x7C, 0x42, 0x42, 0x7C, 0x00],
        b'C' | b'c' => [0x3C, 0x42, 0x40, 0x40, 0x40, 0x42, 0x3C, 0x00],
        b'D' | b'd' => [0x78, 0x44, 0x42, 0x42, 0x42, 0x44, 0x78, 0x00],
        b'E' | b'e' => [0x7E, 0x40, 0x40, 0x7C, 0x40, 0x40, 0x7E, 0x00],
        b'F' | b'f' => [0x7E, 0x40, 0x40, 0x7C, 0x40, 0x40, 0x40, 0x00],
        b'G' | b'g' => [0x3C, 0x42, 0x40, 0x4E, 0x42, 0x42, 0x3C, 0x00],
        b'H' | b'h' => [0x42, 0x42, 0x42, 0x7E, 0x42, 0x42, 0x42, 0x00],
        b'I' | b'i' => [0x3E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x3E, 0x00],
        b'J' | b'j' => [0x1E, 0x04, 0x04, 0x04, 0x04, 0x44, 0x38, 0x00],
        b'K' | b'k' => [0x42, 0x44, 0x48, 0x70, 0x48, 0x44, 0x42, 0x00],
        b'L' | b'l' => [0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x7E, 0x00],
        b'M' | b'm' => [0x42, 0x66, 0x5A, 0x5A, 0x42, 0x42, 0x42, 0x00],
        b'N' | b'n' => [0x42, 0x62, 0x52, 0x4A, 0x46, 0x42, 0x42, 0x00],
        b'O' | b'o' => [0x3C, 0x42, 0x42, 0x42, 0x42, 0x42, 0x3C, 0x00],
        b'P' | b'p' => [0x7C, 0x42, 0x42, 0x7C, 0x40, 0x40, 0x40, 0x00],
        b'Q' | b'q' => [0x3C, 0x42, 0x42, 0x42, 0x4A, 0x44, 0x3A, 0x00],
        b'R' | b'r' => [0x7C, 0x42, 0x42, 0x7C, 0x48, 0x44, 0x42, 0x00],
        b'S' | b's' => [0x3C, 0x42, 0x40, 0x3C, 0x02, 0x42, 0x3C, 0x00],
        b'T' | b't' => [0x7F, 0x08, 0x08, 0x08, 0x08, 0x08, 0x08, 0x00],
        b'U' | b'u' => [0x42, 0x42, 0x42, 0x42, 0x42, 0x42, 0x3C, 0x00],
        b'V' | b'v' => [0x42, 0x42, 0x42, 0x42, 0x42, 0x24, 0x18, 0x00],
        b'W' | b'w' => [0x42, 0x42, 0x42, 0x5A, 0x5A, 0x66, 0x42, 0x00],
        b'X' | b'x' => [0x42, 0x42, 0x24, 0x18, 0x24, 0x42, 0x42, 0x00],
        b'Y' | b'y' => [0x41, 0x22, 0x14, 0x08, 0x08, 0x08, 0x08, 0x00],
        b'Z' | b'z' => [0x7E, 0x02, 0x04, 0x18, 0x20, 0x40, 0x7E, 0x00],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E, 0x00],
        b'|' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        b'[' => [0x3C, 0x20, 0x20, 0x20, 0x20, 0x20, 0x3C, 0x00],
        b']' => [0x3C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x3C, 0x00],
        _ => [0x7E, 0x42, 0x42, 0x42, 0x42, 0x42, 0x7E, 0x00],
    }
}
