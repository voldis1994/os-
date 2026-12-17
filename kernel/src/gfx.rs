//! Soft software renderer for VBE LFB — alpha, AA rings, modern panels.

use crate::boot_info::BootInfo;

// Modern cyan palette (deep navy + electric cyan)
pub const BG0: u32 = 0x00_03_07_0C;
pub const BG1: u32 = 0x00_05_0E_18;
pub const PANEL: u32 = 0x00_08_14_1E;
pub const PANEL2: u32 = 0x00_0C_1C_28;
pub const CYAN: u32 = 0x00_3D_D6_FF;
pub const CYAN_DIM: u32 = 0x00_1A_6A_88;
pub const CYAN_SOFT: u32 = 0x00_0E_3A_4C;
pub const CYAN_BRIGHT: u32 = 0x00_9A_EC_FF;
pub const GREEN: u32 = 0x00_3D_E0_A0;
pub const RED: u32 = 0x00_FF_5A_6A;
pub const AMBER: u32 = 0x00_FF_B0_40;
pub const WHITE: u32 = 0x00_EAF6_FF;
pub const MUTED: u32 = 0x00_6A_90_A8;
pub const BLACK: u32 = 0x00_00_00_00;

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
    for y in 0..f.height {
        for x in 0..f.width {
            put_pixel(x, y, color);
        }
    }
}

/// Vertical gradient background (banded — fast enough for full redraw).
pub fn clear_gradient() {
    let f = fb();
    if !f.ok {
        return;
    }
    // 32 horizontal bands instead of per-pixel vignette math
    let bands = 32usize;
    let band_h = (f.height + bands - 1) / bands;
    for b in 0..bands {
        let t = (b * 255) / bands.max(1);
        let c = lerp_rgb(BG0, BG1, t as u32);
        let y0 = b * band_h;
        let y1 = (y0 + band_h).min(f.height);
        fill_rect(0, y0, f.width, y1.saturating_sub(y0), c);
    }
    // soft side vignette strips only
    let ew = f.width / 10;
    for y in 0..f.height {
        for i in 0..ew {
            let a = ((ew - i) * 40) / ew.max(1);
            blend_pixel(i, y, BLACK, a as u32);
            blend_pixel(f.width - 1 - i, y, BLACK, a as u32);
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
            *ptr = color & 0x00FF_FFFF;
        } else {
            let ptr = (f.base + y * f.pitch + x * 3) as *mut u8;
            *ptr = b;
            *ptr.add(1) = g;
            *ptr.add(2) = r;
        }
    }
}

fn get_pixel(x: usize, y: usize) -> u32 {
    let f = fb();
    if !f.ok || x >= f.width || y >= f.height {
        return 0;
    }
    unsafe {
        if f.bpp >= 32 {
            let ptr = (f.base + y * f.pitch + x * 4) as *const u32;
            *ptr & 0x00FF_FFFF
        } else {
            let ptr = (f.base + y * f.pitch + x * 3) as *const u8;
            let b = *ptr as u32;
            let g = *ptr.add(1) as u32;
            let r = *ptr.add(2) as u32;
            (r << 16) | (g << 8) | b
        }
    }
}

/// alpha 0..255 blends `color` over existing pixel
pub fn blend_pixel(x: usize, y: usize, color: u32, alpha: u32) {
    if alpha == 0 {
        return;
    }
    if alpha >= 255 {
        put_pixel(x, y, color);
        return;
    }
    let dst = get_pixel(x, y);
    let out = lerp_rgb(dst, color, alpha);
    put_pixel(x, y, out);
}

pub fn lerp_rgb(a: u32, b: u32, t: u32) -> u32 {
    let t = t.min(255);
    let inv = 255 - t;
    let ar = (a >> 16) & 0xFF;
    let ag = (a >> 8) & 0xFF;
    let ab = a & 0xFF;
    let br = (b >> 16) & 0xFF;
    let bg = (b >> 8) & 0xFF;
    let bb = b & 0xFF;
    let r = (ar * inv + br * t) / 255;
    let g = (ag * inv + bg * t) / 255;
    let bl = (ab * inv + bb * t) / 255;
    (r << 16) | (g << 8) | bl
}

pub fn darken(c: u32, amt: u32) -> u32 {
    let amt = amt.min(255);
    let r = ((c >> 16) & 0xFF).saturating_sub(amt);
    let g = ((c >> 8) & 0xFF).saturating_sub(amt);
    let b = (c & 0xFF).saturating_sub(amt);
    (r << 16) | (g << 8) | b
}

pub fn fill_rect(x: usize, y: usize, w: usize, h: usize, color: u32) {
    let f = fb();
    for yy in y..y.saturating_add(h).min(f.height) {
        for xx in x..x.saturating_add(w).min(f.width) {
            put_pixel(xx, yy, color);
        }
    }
}

pub fn fill_rect_alpha(x: usize, y: usize, w: usize, h: usize, color: u32, alpha: u32) {
    let f = fb();
    for yy in y..y.saturating_add(h).min(f.height) {
        for xx in x..x.saturating_add(w).min(f.width) {
            blend_pixel(xx, yy, color, alpha);
        }
    }
}

/// Soft rounded panel (modern card, not DOS box).
pub fn panel_rounded(x: usize, y: usize, w: usize, h: usize, radius: usize, fill: u32, border: u32) {
    let r = radius.min(w / 2).min(h / 2);
    // fast interior
    if h > 2 * r {
        fill_rect_alpha(x + r, y, w.saturating_sub(2 * r), h, fill, 215);
        fill_rect_alpha(x, y + r, r, h.saturating_sub(2 * r), fill, 215);
        fill_rect_alpha(
            x + w.saturating_sub(r),
            y + r,
            r,
            h.saturating_sub(2 * r),
            fill,
            215,
        );
    }
    // soft corner discs
    let corners = [
        (x + r, y + r),
        (x + w.saturating_sub(r + 1), y + r),
        (x + r, y + h.saturating_sub(r + 1)),
        (x + w.saturating_sub(r + 1), y + h.saturating_sub(r + 1)),
    ];
    let ri = r as i32;
    let r2 = ri * ri;
    let r2_out = (ri + 1) * (ri + 1);
    for &(cx, cy) in &corners {
        for dy in -ri - 1..=ri + 1 {
            for dx in -ri - 1..=ri + 1 {
                let d2 = dx * dx + dy * dy;
                let px = cx as i32 + dx;
                let py = cy as i32 + dy;
                if px < x as i32
                    || py < y as i32
                    || px >= (x + w) as i32
                    || py >= (y + h) as i32
                    || px < 0
                    || py < 0
                {
                    continue;
                }
                if d2 <= r2 {
                    blend_pixel(px as usize, py as usize, fill, 215);
                } else if d2 <= r2_out {
                    blend_pixel(px as usize, py as usize, fill, 80);
                    blend_pixel(px as usize, py as usize, border, 90);
                }
            }
        }
    }
    rounded_rect_outline(x, y, w, h, r, border, 200);
}

pub fn rounded_rect_outline(
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    radius: usize,
    color: u32,
    alpha: u32,
) {
    // top/bottom
    for i in radius..w.saturating_sub(radius) {
        blend_pixel(x + i, y, color, alpha);
        blend_pixel(x + i, y + h.saturating_sub(1), color, alpha);
    }
    for i in radius..h.saturating_sub(radius) {
        blend_pixel(x, y + i, color, alpha);
        blend_pixel(x + w.saturating_sub(1), y + i, color, alpha);
    }
    // corners via soft circle arcs
    soft_circle_arc(x + radius, y + radius, radius as i32, 180, 270, color, alpha);
    soft_circle_arc(
        x + w.saturating_sub(radius + 1),
        y + radius,
        radius as i32,
        270,
        360,
        color,
        alpha,
    );
    soft_circle_arc(
        x + radius,
        y + h.saturating_sub(radius + 1),
        radius as i32,
        90,
        180,
        color,
        alpha,
    );
    soft_circle_arc(
        x + w.saturating_sub(radius + 1),
        y + h.saturating_sub(radius + 1),
        radius as i32,
        0,
        90,
        color,
        alpha,
    );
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

pub fn hline_a(x: usize, y: usize, w: usize, color: u32, alpha: u32) {
    for i in 0..w {
        blend_pixel(x + i, y, color, alpha);
    }
}

pub fn vline_a(x: usize, y: usize, h: usize, color: u32, alpha: u32) {
    for i in 0..h {
        blend_pixel(x, y + i, color, alpha);
    }
}

/// Open corner brackets — JARVIS frame, not a filled window.
pub fn bracket_frame(x: usize, y: usize, w: usize, h: usize, arm: usize, color: u32) {
    let arm = arm.min(w / 2).min(h / 2).max(6);
    let x2 = x + w.saturating_sub(1);
    let y2 = y + h.saturating_sub(1);
    // TL
    hline_a(x, y, arm, color, 220);
    vline_a(x, y, arm, color, 220);
    // TR
    hline_a(x2.saturating_sub(arm - 1), y, arm, color, 220);
    vline_a(x2, y, arm, color, 220);
    // BL
    hline_a(x, y2, arm, color, 220);
    vline_a(x, y2.saturating_sub(arm - 1), arm, color, 220);
    // BR
    hline_a(x2.saturating_sub(arm - 1), y2, arm, color, 220);
    vline_a(x2, y2.saturating_sub(arm - 1), arm, color, 220);
}

/// Segmented ring gauge (pct 0..100) — Rainmeter/JARVIS style.
pub fn seg_gauge(cx: i32, cy: i32, r: i32, pct: i32, color: u32, track: u32) {
    let pct = pct.clamp(0, 100);
    let segs = 36;
    let on = (pct * segs) / 100;
    for i in 0..segs {
        // leave a small gap every segment
        let a0 = i * 10 + 2;
        let a1 = i * 10 + 8;
        let col = if i < on { color } else { track };
        let alpha = if i < on { 230 } else { 70 };
        for deg in a0..=a1 {
            let (s, c) = sin_cos_deg(deg);
            let x0 = cx + (c * r) / 256;
            let y0 = cy + (s * r) / 256;
            let x1 = cx + (c * (r + 5)) / 256;
            let y1 = cy + (s * (r + 5)) / 256;
            line(x0, y0, x1, y1, col, alpha);
        }
    }
}

/// Soft ring via squared-distance (no per-pixel sqrt).
pub fn soft_ring(cx: i32, cy: i32, r: i32, thickness: i32, color: u32, glow: u32) {
    let half = thickness.max(1) / 2;
    let glow_i = (glow as i32).min(16);
    let outer = r + half + glow_i + 1;
    let inner = (r - half).max(0);
    let band_lo2 = inner * inner;
    let band_hi2 = (r + half) * (r + half);
    let glow_hi2 = (r + half + glow_i) * (r + half + glow_i);
    let r2 = r * r;
    for dy in -outer..=outer {
        for dx in -outer..=outer {
            let d2 = dx * dx + dy * dy;
            if d2 > glow_hi2 {
                continue;
            }
            let x = cx + dx;
            let y = cy + dy;
            if x < 0 || y < 0 {
                continue;
            }
            if d2 >= band_lo2 && d2 <= band_hi2 {
                // brightness by how close to centerline (compare to r^2)
                let a = if d2 + d2 > r2 + band_hi2 {
                    120
                } else if d2 + d2 < r2 + band_lo2 {
                    120
                } else {
                    230
                };
                blend_pixel(x as usize, y as usize, color, a);
            } else if glow_i > 0 && d2 > band_hi2 {
                // coarse glow falloff by annulus slots
                let a = if d2 < (r + half + glow_i / 3) * (r + half + glow_i / 3) {
                    70
                } else if d2 < (r + half + (2 * glow_i) / 3) * (r + half + (2 * glow_i) / 3) {
                    40
                } else {
                    18
                };
                blend_pixel(x as usize, y as usize, color, a);
            }
        }
    }
}

pub fn soft_disc(cx: i32, cy: i32, r: i32, color: u32) {
    for dy in -r - 3..=r + 3 {
        for dx in -r - 3..=r + 3 {
            let d2 = dx * dx + dy * dy;
            let d = isqrt(d2 as u32) as i32;
            let x = cx + dx;
            let y = cy + dy;
            if x < 0 || y < 0 {
                continue;
            }
            if d < r {
                put_pixel(x as usize, y as usize, color);
            } else if d == r {
                blend_pixel(x as usize, y as usize, color, 200);
            } else if d == r + 1 {
                blend_pixel(x as usize, y as usize, color, 110);
            } else if d == r + 2 {
                blend_pixel(x as usize, y as usize, color, 45);
            }
        }
    }
}

fn soft_circle_arc(cx: usize, cy: usize, r: i32, deg0: i32, deg1: i32, color: u32, alpha: u32) {
    for deg in deg0..=deg1 {
        let (s, c) = sin_cos_deg(deg);
        let x = cx as i32 + (c * r) / 256;
        let y = cy as i32 + (s * r) / 256;
        if x >= 0 && y >= 0 {
            blend_pixel(x as usize, y as usize, color, alpha);
        }
    }
}

/// Filled gauge arc 0..100 with soft stroke.
pub fn gauge_arc(cx: i32, cy: i32, r: i32, pct: i32, color: u32, track: u32) {
    soft_ring(cx, cy, r, 3, track, 0);
    let pct = pct.clamp(0, 100);
    let n = (pct * 96) / 100;
    for i in 0..n {
        let deg = 140 + (i * 260) / 96;
        let (s, c) = sin_cos_deg(deg);
        for t in 0..4 {
            let rr = r - 1 + t;
            let x = cx + (c * rr) / 256;
            let y = cy + (s * rr) / 256;
            if x >= 0 && y >= 0 {
                blend_pixel(x as usize, y as usize, color, 220);
            }
        }
    }
}

fn isqrt(n: u32) -> u32 {
    if n == 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

fn sin_cos_deg(mut deg: i32) -> (i32, i32) {
    deg %= 360;
    if deg < 0 {
        deg += 360;
    }
    static SIN90: [i32; 91] = [
        0, 4, 9, 13, 18, 22, 27, 31, 36, 40, 44, 49, 53, 58, 62, 66, 71, 75, 79, 83, 88, 92, 96,
        100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 139, 143, 147, 150, 154, 158, 161, 165,
        168, 171, 175, 178, 181, 184, 187, 190, 193, 196, 199, 202, 204, 207, 210, 212, 215, 217,
        219, 222, 224, 226, 228, 230, 232, 234, 236, 237, 239, 241, 242, 243, 245, 246, 247, 248,
        249, 250, 251, 252, 253, 253, 254, 254, 255, 255, 255, 255, 255, 256,
    ];
    match deg {
        0..=90 => (SIN90[deg as usize], SIN90[(90 - deg) as usize]),
        91..=180 => (SIN90[(180 - deg) as usize], -SIN90[(deg - 90) as usize]),
        181..=270 => (-SIN90[(deg - 180) as usize], -SIN90[(270 - deg) as usize]),
        _ => (-SIN90[(360 - deg) as usize], SIN90[(deg - 270) as usize]),
    }
}

pub fn line(mut x0: i32, mut y0: i32, x1: i32, y1: i32, color: u32, alpha: u32) {
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x0 >= 0 && y0 >= 0 {
            blend_pixel(x0 as usize, y0 as usize, color, alpha);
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

/// Clean 8x16-ish look via 8x8 scaled 2x with gap — denser modern glyphs.
pub fn draw_text(x: usize, y: usize, s: &str, color: u32, scale: usize) {
    let mut cx = x;
    for b in s.bytes() {
        draw_char(cx, y, b, color, scale);
        cx += 8 * scale + scale; // tracking
    }
}

pub fn draw_text_bytes(x: usize, y: usize, bytes: &[u8], color: u32, scale: usize) {
    let mut cx = x;
    for &b in bytes {
        if b == 0 {
            break;
        }
        draw_char(cx, y, b, color, scale);
        cx += 8 * scale + scale;
    }
}

pub fn text_width(s: &str, scale: usize) -> usize {
    let n = s.len();
    if n == 0 {
        return 0;
    }
    n * (8 * scale + scale) - scale
}

fn draw_char(x: usize, y: usize, ch: u8, color: u32, scale: usize) {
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

fn glyph8(ch: u8) -> [u8; 8] {
    match ch {
        b' ' => [0; 8],
        b'!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        b'#' => [0x24, 0x24, 0x7E, 0x24, 0x7E, 0x24, 0x24, 0x00],
        b'*' => [0x00, 0x24, 0x18, 0x7E, 0x18, 0x24, 0x00, 0x00],
        b'+' => [0x00, 0x18, 0x18, 0x7E, 0x18, 0x18, 0x00, 0x00],
        b'-' => [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00],
        b'.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
        b'/' => [0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x00, 0x00],
        b'<' => [0x08, 0x10, 0x20, 0x40, 0x20, 0x10, 0x08, 0x00],
        b'>' => [0x20, 0x10, 0x08, 0x04, 0x08, 0x10, 0x20, 0x00],
        b'|' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E, 0x00],
        b'=' => [0x00, 0x00, 0x7E, 0x00, 0x7E, 0x00, 0x00, 0x00],
        b':' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00],
        b'?' => [0x3C, 0x42, 0x02, 0x0C, 0x10, 0x00, 0x10, 0x00],
        b'0' => [0x3C, 0x46, 0x4A, 0x52, 0x62, 0x42, 0x3C, 0x00],
        b'1' => [0x08, 0x18, 0x28, 0x08, 0x08, 0x08, 0x3E, 0x00],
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
        b'M' | b'm' => [0x42, 0x66, 0x5A, 0x42, 0x42, 0x42, 0x42, 0x00],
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
        b'X' | b'x' => [0x42, 0x24, 0x18, 0x18, 0x24, 0x42, 0x42, 0x00],
        b'Y' | b'y' => [0x41, 0x22, 0x14, 0x08, 0x08, 0x08, 0x08, 0x00],
        b'Z' | b'z' => [0x7E, 0x02, 0x04, 0x18, 0x20, 0x40, 0x7E, 0x00],
        b'_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7E, 0x00],
        b'|' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00],
        b'[' => [0x3C, 0x20, 0x20, 0x20, 0x20, 0x20, 0x3C, 0x00],
        b']' => [0x3C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x3C, 0x00],
        _ => [0x00, 0x24, 0x18, 0x7E, 0x18, 0x24, 0x00, 0x00],
    }
}
