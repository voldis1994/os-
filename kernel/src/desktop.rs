//! NEURO-X instrument face — not a window desktop.
//! One composition: brand + core + orbital readouts + command rail.

use crate::gfx::{
    self, draw_text, draw_text_bytes, fill_rect, hline, line, soft_disc, soft_ring, text_width,
    AMBER, BG0, CYAN, CYAN_BRIGHT, CYAN_DIM, CYAN_SOFT, GREEN, MUTED, PANEL, RED, WHITE,
};

pub struct Desktop {
    pub uptime_ticks: u64,
    pub online: bool,
    pub brain_ok: bool,
    pub last_error: bool,
    pub key_count: u64,
    pub events: u32,
    pub e820_mib: u64,
    pub disk_count: u32,
    pub cpu_vendor: [u8; 12],
    pub line: [u8; 72],
    pub line_len: usize,
    pub log: [[u8; 64]; 8],
    pub log_len: [usize; 8],
    pub log_rows: usize,
    pub ram_pct: i32,
    dirty: bool,
}

impl Desktop {
    pub const fn new() -> Self {
        Self {
            uptime_ticks: 0,
            online: false,
            brain_ok: true,
            last_error: false,
            key_count: 0,
            events: 0,
            e820_mib: 0,
            disk_count: 0,
            cpu_vendor: [b'?'; 12],
            line: [0; 72],
            line_len: 0,
            log: [[0; 64]; 8],
            log_len: [0; 8],
            log_rows: 0,
            ram_pct: 0,
            dirty: true,
        }
    }

    pub fn push_log(&mut self, msg: &str) {
        let bytes = msg.as_bytes();
        let n = bytes.len().min(64);
        if self.log_rows < 8 {
            let i = self.log_rows;
            self.log[i][..n].copy_from_slice(&bytes[..n]);
            self.log_len[i] = n;
            self.log_rows += 1;
        } else {
            for i in 0..7 {
                self.log[i] = self.log[i + 1];
                self.log_len[i] = self.log_len[i + 1];
            }
            self.log[7] = [0; 64];
            self.log[7][..n].copy_from_slice(&bytes[..n]);
            self.log_len[7] = n;
        }
        self.dirty = true;
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn draw_if_dirty(&mut self) {
        if self.dirty {
            self.draw();
            self.dirty = false;
        }
    }

    pub fn draw(&self) {
        if !gfx::fb().ok {
            return;
        }
        let w = gfx::fb().width;
        let h = gfx::fb().height;
        // deep field — not a window wallpaper
        gfx::clear(BG0);
        let ccx = w as i32 / 2;
        let ccy = h as i32 / 2 - 36;

        // atmospheric bloom behind the core (few soft rings — keep paint cheap)
        soft_ring(ccx, ccy, 180, 6, CYAN_SOFT, 14);
        soft_ring(ccx, ccy, 150, 4, CYAN_DIM, 10);

        // ——— Brand is the hero (not a title bar) ———
        let brand = "NEURO-X";
        let bw = text_width(brand, 3);
        draw_text((w.saturating_sub(bw)) / 2, 28, brand, CYAN_BRIGHT, 3);
        let sub = "GENESIS";
        let sw = text_width(sub, 1);
        draw_text((w.saturating_sub(sw)) / 2, 62, sub, MUTED, 1);
        // thin brand underline
        let ul = bw / 2 + 20;
        hline((w.saturating_sub(ul)) / 2, 78, ul, CYAN_DIM);

        // live state — not a Windows tray
        let state = if self.last_error {
            "FAULT"
        } else if self.online {
            "LINK"
        } else {
            "LOCAL"
        };
        let stc = if self.last_error {
            RED
        } else if self.online {
            GREEN
        } else {
            AMBER
        };
        draw_text(32, 36, state, stc, 1);
        draw_text(w.saturating_sub(120), 36, "NX-0.4", MUTED, 1);

        // ——— CORE (the product) ———
        soft_ring(ccx, ccy, 128, 4, CYAN_SOFT, 12);
        soft_ring(ccx, ccy, 100, 3, CYAN, 10);
        soft_ring(ccx, ccy, 72, 4, CYAN_BRIGHT, 8);
        soft_disc(ccx, ccy, 22, CYAN);
        soft_disc(ccx, ccy, 10, CYAN_BRIGHT);
        soft_disc(ccx, ccy, 3, WHITE);

        // rotating tick belt
        let phase = ((self.uptime_ticks / 10) % 60) as i32;
        for i in 0..60 {
            let deg = (i * 6 + phase) % 360;
            let (s, c) = sin_cos(deg);
            let long = i % 5 == 0;
            let r0 = if long { 112 } else { 118 };
            let r1 = if long { 128 } else { 124 };
            let a = if i == 0 {
                240
            } else if long {
                140
            } else {
                55
            };
            line(
                ccx + (c * r0) / 256,
                ccy + (s * r0) / 256,
                ccx + (c * r1) / 256,
                ccy + (s * r1) / 256,
                CYAN_BRIGHT,
                a,
            );
        }

        // brain spokes — instruments, not icons-in-windows
        spoke(ccx, ccy, -155, -95, "LANG", self.brain_ok);
        spoke(ccx, ccy, 155, -95, "MEM", self.brain_ok);
        spoke(ccx, ccy, -155, 95, "LOGIC", self.brain_ok);
        spoke(ccx, ccy, 155, 95, "GOAL", self.brain_ok);
        spoke(ccx, ccy, 0, -155, "LEARN", self.brain_ok);
        spoke(ccx, ccy, 0, 145, "SELF", !self.last_error);

        // orbital telemetry (values live on the ring — not panels)
        let vendor = core::str::from_utf8(&self.cpu_vendor).unwrap_or("CPU");
        orbit_readout(ccx - 320, ccy - 40, "CPU", vendor);
        orbit_num(ccx - 320, ccy + 10, "RAM", self.e820_mib, "MiB");
        orbit_num(ccx + 250, ccy - 40, "DISK", self.disk_count as u64, "");
        orbit_num(ccx + 250, ccy + 10, "KEYS", self.key_count, "");
        orbit_num(ccx + 250, ccy + 60, "EVT", self.events as u64, "/s");
        orbit_num(ccx - 320, ccy + 60, "UP", self.uptime_ticks / 1000, "s");

        // RAM arc on the core itself
        let pct = self.ram_pct.clamp(0, 100);
        let n = (pct * 40) / 100;
        for i in 0..40 {
            let deg = 210 + i * 3; // lower-left arc
            let (s, c) = sin_cos(deg);
            let col = if i < n { CYAN_BRIGHT } else { CYAN_SOFT };
            let a = if i < n { 220 } else { 70 };
            line(
                ccx + (c * 88) / 256,
                ccy + (s * 88) / 256,
                ccx + (c * 96) / 256,
                ccy + (s * 96) / 256,
                col,
                a,
            );
        }

        // ——— Command chassis (bottom) — the only “input surface” ———
        let rail_y = h.saturating_sub(110);
        fill_rect(0, rail_y, w, h.saturating_sub(rail_y), PANEL);
        hline(0, rail_y, w, CYAN);
        // accent wedges
        fill_rect(0, rail_y, 8, h.saturating_sub(rail_y), CYAN);
        fill_rect(w.saturating_sub(8), rail_y, 8, h.saturating_sub(rail_y), CYAN_DIM);

        // last signal line
        if self.log_rows > 0 {
            let i = self.log_rows - 1;
            draw_text_bytes(
                28,
                rail_y + 14,
                &self.log[i][..self.log_len[i]],
                MUTED,
                1,
            );
        } else {
            draw_text(28, rail_y + 14, "awaiting signal", MUTED, 1);
        }

        draw_text(28, rail_y + 40, ">", CYAN_BRIGHT, 2);
        draw_text_bytes(52, rail_y + 44, &self.line[..self.line_len], WHITE, 1);
        let cx = 52 + self.line_len * 9;
        fill_rect(cx, rail_y + 42, 2, 16, CYAN_BRIGHT);

        draw_text(
            28,
            rail_y + 78,
            "help   status   hw report   !learn X is a type of Y   !disks   !install N",
            MUTED,
            1,
        );

        // tiny install hint color
        draw_text(w.saturating_sub(200), rail_y + 78, "ERASE N", AMBER, 1);
    }
}

fn spoke(cx: i32, cy: i32, ox: i32, oy: i32, label: &str, ok: bool) {
    let x = cx + ox;
    let y = cy + oy;
    let col = if ok { CYAN } else { RED };
    line(cx + ox / 3, cy + oy / 3, x, y, CYAN_DIM, 100);
    soft_ring(x, y, 16, 2, col, 5);
    soft_disc(x, y, 4, if ok { GREEN } else { RED });
    let tw = text_width(label, 1);
    draw_text((x as usize).saturating_sub(tw / 2), (y as usize) + 22, label, WHITE, 1);
}

fn orbit_readout(x: i32, y: i32, label: &str, value: &str) {
    draw_text(x as usize, y as usize, label, MUTED, 1);
    draw_text(x as usize, (y + 14) as usize, value, CYAN_BRIGHT, 1);
}

fn orbit_num(x: i32, y: i32, label: &str, v: u64, unit: &str) {
    draw_text(x as usize, y as usize, label, MUTED, 1);
    let mut buf = [0u8; 20];
    let n = u_to_dec(v, &mut buf);
    draw_text_bytes(x as usize + 48, y as usize, &buf[..n], WHITE, 1);
    if !unit.is_empty() {
        draw_text(x as usize + 48 + n * 9 + 4, y as usize, unit, MUTED, 1);
    }
}

fn u_to_dec(mut v: u64, out: &mut [u8]) -> usize {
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

fn sin_cos(mut deg: i32) -> (i32, i32) {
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
