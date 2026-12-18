//! JARVIS-style floating HUD — brackets + rings + nodes. No square windows.

use crate::gfx::{
    self, bracket_frame, draw_text, draw_text_bytes, fill_rect, hline_a, line, seg_gauge, soft_disc,
    soft_ring, text_width, vline_a, AMBER, BG0, CYAN, CYAN_BRIGHT, CYAN_DIM, CYAN_SOFT, GREEN,
    MUTED, RED, WHITE,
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
        gfx::clear(BG0);

        let ccx = w as i32 / 2;
        let ccy = h as i32 / 2 - 20;

        // ——— Top identity (floating, not a bar) ———
        draw_text(24, 18, "NEURO-X", CYAN_BRIGHT, 2);
        draw_text(24 + text_width("NEURO-X", 2) + 12, 26, "GENESIS", MUTED, 1);
        let st = if self.last_error {
            "FAULT"
        } else if self.online {
            "ONLINE"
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
        draw_text(w.saturating_sub(140), 22, st, stc, 1);

        // ——— LEFT: node tree (like Images/Documents list in ref) ———
        bracket_frame(20, 70, 210, 280, 14, CYAN_DIM);
        draw_text(36, 82, "MODULES", CYAN_BRIGHT, 1);
        node_row(36, 110, "LANG", self.brain_ok);
        node_row(36, 138, "MEMORY", self.brain_ok);
        node_row(36, 166, "LOGIC", self.brain_ok);
        node_row(36, 194, "GOAL", self.brain_ok);
        node_row(36, 222, "LEARN", self.brain_ok);
        node_row(36, 250, "SELF", !self.last_error);
        // spine
        vline_a(44, 118, 150, CYAN_SOFT, 120);

        // ——— LEFT-BOTTOM: power / RAM gauge cluster ———
        bracket_frame(20, 370, 210, 150, 14, CYAN_DIM);
        draw_text(36, 382, "POWER", CYAN_BRIGHT, 1);
        seg_gauge(90, 460, 38, self.ram_pct, CYAN_BRIGHT, CYAN_SOFT);
        soft_disc(90, 460, 8, CYAN);
        draw_text(70, 454, "RAM", MUTED, 1);
        draw_mib(130, 440, self.e820_mib);
        draw_text(130, 456, "MiB", MUTED, 1);
        draw_text(130, 478, "DISK", MUTED, 1);
        draw_u(170, 478, self.disk_count as u64, WHITE, 1);

        // ——— RIGHT: event / notes bracket (like chat list in ref) ———
        bracket_frame(w.saturating_sub(250), 70, 230, 320, 14, CYAN_DIM);
        draw_text(w.saturating_sub(234), 82, "SIGNAL LOG", CYAN_BRIGHT, 1);
        let max_rows = self.log_rows.min(8);
        for i in 0..max_rows {
            let y = 110 + i * 28;
            soft_disc((w.saturating_sub(222)) as i32, y as i32 + 4, 3, CYAN);
            if i + 1 < max_rows {
                vline_a(w.saturating_sub(222), y + 8, 20, CYAN_SOFT, 100);
            }
            draw_text_bytes(
                w.saturating_sub(210),
                y,
                &self.log[i][..self.log_len[i].min(22)],
                MUTED,
                1,
            );
        }
        if max_rows == 0 {
            draw_text(w.saturating_sub(210), 120, "no signals", MUTED, 1);
        }

        // ——— RIGHT-BOTTOM: small gauges ———
        bracket_frame(w.saturating_sub(250), 410, 110, 110, 12, CYAN_DIM);
        let key_pct = (self.key_count.min(100)) as i32;
        seg_gauge((w.saturating_sub(195)) as i32, 465, 28, key_pct, CYAN, CYAN_SOFT);
        draw_text(w.saturating_sub(220), 422, "KEYS", MUTED, 1);
        draw_u(w.saturating_sub(220), 500, self.key_count, WHITE, 1);

        bracket_frame(w.saturating_sub(130), 410, 110, 110, 12, CYAN_DIM);
        let evt_pct = (self.events.min(100)) as i32;
        seg_gauge((w.saturating_sub(75)) as i32, 465, 28, evt_pct, GREEN, CYAN_SOFT);
        draw_text(w.saturating_sub(100), 422, "EVT/S", MUTED, 1);
        draw_u(w.saturating_sub(100), 500, self.events as u64, WHITE, 1);

        // ——— CENTER: Arc reactor (hero) ———
        soft_ring(ccx, ccy, 130, 3, CYAN_SOFT, 12);
        soft_ring(ccx, ccy, 108, 2, CYAN_DIM, 8);
        soft_ring(ccx, ccy, 86, 3, CYAN, 8);
        soft_ring(ccx, ccy, 64, 2, CYAN_BRIGHT, 6);
        soft_disc(ccx, ccy, 18, CYAN);
        soft_disc(ccx, ccy, 8, CYAN_BRIGHT);
        soft_disc(ccx, ccy, 3, WHITE);

        // segmented outer ticks
        let phase = ((self.uptime_ticks / 8) % 72) as i32;
        for i in 0..72 {
            let deg = (i * 5 + phase) % 360;
            let (s, c) = sin_cos(deg);
            let long = i % 6 == 0;
            let r0 = if long { 118 } else { 124 };
            let r1 = if long { 136 } else { 130 };
            line(
                ccx + (c * r0) / 256,
                ccy + (s * r0) / 256,
                ccx + (c * r1) / 256,
                ccy + (s * r1) / 256,
                CYAN_BRIGHT,
                if i == 0 {
                    240
                } else if long {
                    150
                } else {
                    50
                },
            );
        }

        // floating labels around reactor (schematic lines, not windows)
        float_tag(ccx - 200, ccy - 120, ccx - 90, ccy - 50, "CORE");
        float_tag(ccx + 90, ccy - 50, ccx + 200, ccy - 120, "SYNC");
        float_tag(ccx - 200, ccy + 80, ccx - 90, ccy + 40, "BUS");
        float_tag(ccx + 90, ccy + 40, ccx + 200, ccy + 80, "I/O");

        // CPU vendor under core
        let vendor = core::str::from_utf8(&self.cpu_vendor).unwrap_or("CPU");
        let vw = text_width(vendor, 1);
        draw_text((ccx as usize).saturating_sub(vw / 2), (ccy as usize) + 150, vendor, MUTED, 1);
        draw_text(
            (ccx as usize).saturating_sub(text_width("ARC REACTOR", 1) / 2),
            (ccy as usize) + 166,
            "ARC REACTOR",
            CYAN_DIM,
            1,
        );

        // ——— BOTTOM: command bracket (open frame, not filled taskbar) ———
        let by = h.saturating_sub(88);
        bracket_frame(20, by, w.saturating_sub(40), 72, 16, CYAN);
        draw_text(40, by + 12, "ASK", CYAN_BRIGHT, 1);
        hline_a(78, by + 18, w.saturating_sub(140), CYAN_SOFT, 80);
        draw_text(40, by + 34, ">", CYAN_BRIGHT, 1);
        draw_text_bytes(58, by + 34, &self.line[..self.line_len], WHITE, 1);
        fill_rect(58 + self.line_len * 9, by + 32, 2, 14, CYAN_BRIGHT);
        draw_text(
            40,
            by + 54,
            "help  status  hw report  !learn X is a type of Y  !disks  !install N",
            MUTED,
            1,
        );
        draw_text(w.saturating_sub(120), by + 54, "ERASE N", AMBER, 1);

        let _ = self.uptime_ticks;
    }
}

fn node_row(x: usize, y: usize, label: &str, ok: bool) {
    soft_disc(x as i32 + 8, y as i32 + 4, 4, if ok { GREEN } else { RED });
    soft_ring(x as i32 + 8, y as i32 + 4, 8, 1, if ok { CYAN } else { RED }, 2);
    hline_a(x + 20, y + 4, 24, CYAN_SOFT, 140);
    draw_text(x + 50, y, label, WHITE, 1);
}

fn float_tag(x0: i32, y0: i32, x1: i32, y1: i32, label: &str) {
    line(x0, y0, x1, y1, CYAN_DIM, 110);
    soft_disc(x0, y0, 3, CYAN);
    let tw = text_width(label, 1);
    draw_text((x0 as usize).saturating_sub(tw / 2), (y0 as usize).saturating_sub(14), label, CYAN_BRIGHT, 1);
}

fn draw_u(x: usize, y: usize, v: u64, color: u32, scale: usize) {
    let mut buf = [0u8; 20];
    let n = u_to_dec(v, &mut buf);
    draw_text_bytes(x, y, &buf[..n], color, scale);
}

fn draw_mib(x: usize, y: usize, mib: u64) {
    draw_u(x, y, mib, WHITE, 1);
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
