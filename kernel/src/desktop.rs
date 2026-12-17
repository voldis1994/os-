//! JARVIS-style working desktop — cyan HUD on black, real system data only.

use crate::gfx::{
    self, arc_gauge, circle, draw_text, draw_text_bytes, fill_circle, fill_rect, hline, line,
    rect_outline, vline, BLACK, CYAN, CYAN_BRIGHT, CYAN_DIM, GREEN, PANEL, RED, WHITE, YELLOW,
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
        gfx::clear(BLACK);

        // subtle grid
        let mut gy = 40;
        while gy < h {
            hline(0, gy, w, 0x00_01_06_0C);
            gy += 40;
        }
        let mut gx = 40;
        while gx < w {
            vline(gx, 0, h, 0x00_01_06_0C);
            gx += 40;
        }

        // Top bar
        fill_rect(0, 0, w, 36, PANEL);
        hline(0, 36, w, CYAN_DIM);
        draw_text(16, 10, "NEURO-X  GENESIS", CYAN_BRIGHT, 2);
        draw_text(w.saturating_sub(220), 12, "NX-DESKTOP 0.2", CYAN_DIM, 1);
        if self.online {
            draw_text(w.saturating_sub(90), 12, "ONLINE", GREEN, 1);
        } else {
            draw_text(w.saturating_sub(90), 12, "OFFLINE", YELLOW, 1);
        }

        // Left system column
        panel(16, 52, 200, 280, "SYSTEM");
        let vendor = core::str::from_utf8(&self.cpu_vendor).unwrap_or("CPU");
        draw_text(28, 78, "CPU", CYAN_DIM, 1);
        draw_text(28, 92, vendor, CYAN, 1);

        // RAM gauge
        let cx = 116i32;
        let cy = 180i32;
        arc_gauge(cx, cy, 48, self.ram_pct, CYAN_BRIGHT, CYAN_DIM);
        circle(cx, cy, 36, CYAN_DIM);
        draw_text(98, 172, "RAM", CYAN_DIM, 1);
        draw_mib(88, 188, self.e820_mib);

        draw_text(28, 250, "DISKS", CYAN_DIM, 1);
        draw_u32(90, 250, self.disk_count, CYAN);
        draw_text(28, 270, "KEYS", CYAN_DIM, 1);
        draw_u64(90, 270, self.key_count, CYAN);
        draw_text(28, 290, "TICK", CYAN_DIM, 1);
        draw_u64(90, 290, self.uptime_ticks, CYAN_DIM);

        // Center arc-reactor / brain
        let ccx = (w as i32) / 2;
        let ccy = (h as i32) / 2 - 20;
        circle(ccx, ccy, 110, CYAN_DIM);
        circle(ccx, ccy, 95, CYAN);
        circle(ccx, ccy, 78, CYAN_DIM);
        circle(ccx, ccy, 60, CYAN);
        circle(ccx, ccy, 42, CYAN_DIM);
        fill_circle(ccx, ccy, 18, CYAN_BRIGHT);
        fill_circle(ccx, ccy, 8, WHITE);

        // rotating ticks (based on uptime)
        let phase = (self.uptime_ticks / 8) % 36;
        for i in 0..36 {
            let deg = (i * 10 + phase as i32) % 360;
            let (s, c) = sin_cos(deg);
            let r0 = 100;
            let r1 = if i % 3 == 0 { 110 } else { 105 };
            let x0 = ccx + (c * r0) / 256;
            let y0 = ccy + (s * r0) / 256;
            let x1 = ccx + (c * r1) / 256;
            let y1 = ccy + (s * r1) / 256;
            line(x0, y0, x1, y1, if i as u64 == phase { CYAN_BRIGHT } else { CYAN_DIM });
        }

        // Brain nodes around core
        node(ccx - 150, ccy - 70, "LANG", self.brain_ok);
        node(ccx + 150, ccy - 70, "MEMORY", self.brain_ok);
        node(ccx - 150, ccy + 70, "LOGIC", self.brain_ok);
        node(ccx + 150, ccy + 70, "GOAL", self.brain_ok);
        node(ccx, ccy - 140, "LEARN", self.brain_ok);
        node(ccx, ccy + 140, "SELF", !self.last_error);
        // spokes
        line(ccx - 130, ccy - 60, ccx - 50, ccy - 20, CYAN_DIM);
        line(ccx + 130, ccy - 60, ccx + 50, ccy - 20, CYAN_DIM);
        line(ccx - 130, ccy + 60, ccx - 50, ccy + 20, CYAN_DIM);
        line(ccx + 130, ccy + 60, ccx + 50, ccy + 20, CYAN_DIM);
        line(ccx, ccy - 120, ccx, ccy - 55, CYAN_DIM);
        line(ccx, ccy + 120, ccx, ccy + 55, CYAN_DIM);

        let st = if self.last_error {
            "ERROR"
        } else if self.brain_ok {
            "CORE OK"
        } else {
            "BUSY"
        };
        let stc = if self.last_error { RED } else { GREEN };
        draw_text((ccx as usize).saturating_sub(28), (ccy as usize) + 155, st, stc, 1);

        // Right panel — ops
        let rx = w.saturating_sub(216);
        panel(rx, 52, 200, 200, "OPS");
        draw_text(rx + 12, 78, "EVENT FLOW", CYAN_DIM, 1);
        draw_u32(rx + 12, 96, self.events, CYAN_BRIGHT);
        draw_text(rx + 80, 96, "/s", CYAN_DIM, 1);
        // spark bars from ticks
        for i in 0..24u64 {
            let bar_h = (((self.uptime_ticks / 3 + i * 7) % 40) as usize) + 4;
            fill_rect(rx + 12 + i as usize * 7, 160 - bar_h, 4, bar_h, CYAN);
        }
        draw_text(rx + 12, 170, "INSTALLER", CYAN_DIM, 1);
        draw_text(rx + 12, 186, "!disks  !install N", CYAN, 1);
        draw_text(rx + 12, 202, "ERASE N to confirm", YELLOW, 1);

        // Console log panel
        let log_y = h.saturating_sub(210);
        panel(16, log_y, w.saturating_sub(32), 120, "CONSOLE");
        for i in 0..self.log_rows {
            draw_text_bytes(
                28,
                log_y + 28 + i * 12,
                &self.log[i][..self.log_len[i]],
                CYAN_DIM,
                1,
            );
        }

        // Input bar
        let iy = h.saturating_sub(48);
        fill_rect(0, iy, w, 48, PANEL);
        hline(0, iy, w, CYAN);
        draw_text(16, iy + 16, "ASK>", CYAN_BRIGHT, 2);
        draw_text_bytes(80, iy + 20, &self.line[..self.line_len], WHITE, 1);
        // cursor
        let cx_in = 80 + self.line_len * 9;
        fill_rect(cx_in, iy + 18, 8, 14, CYAN_BRIGHT);
        draw_text(16, iy + 36, "help | status | hw report | !learn X is a type of Y", CYAN_DIM, 1);
    }
}

fn panel(x: usize, y: usize, w: usize, h: usize, title: &str) {
    fill_rect(x, y, w, h, PANEL);
    rect_outline(x, y, w, h, CYAN_DIM);
    // corner ticks
    hline(x, y, 12, CYAN);
    vline(x, y, 12, CYAN);
    hline(x + w - 12, y, 12, CYAN);
    vline(x + w - 1, y, 12, CYAN);
    draw_text(x + 10, y + 8, title, CYAN_BRIGHT, 1);
}

fn node(x: i32, y: i32, label: &str, ok: bool) {
    let col = if ok { CYAN } else { RED };
    circle(x, y, 22, col);
    circle(x, y, 16, CYAN_DIM);
    fill_circle(x, y, 4, if ok { GREEN } else { RED });
    let lx = (x as usize).saturating_sub(label.len() * 4);
    draw_text(lx, (y as usize) + 28, label, CYAN_BRIGHT, 1);
}

fn sin_cos(deg: i32) -> (i32, i32) {
    gfx_sin_cos(deg)
}

fn gfx_sin_cos(mut deg: i32) -> (i32, i32) {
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

fn draw_u32(x: usize, y: usize, v: u32, color: u32) {
    let mut buf = [0u8; 12];
    let n = u_to_dec(v as u64, &mut buf);
    draw_text_bytes(x, y, &buf[..n], color, 1);
}

fn draw_u64(x: usize, y: usize, v: u64, color: u32) {
    let mut buf = [0u8; 20];
    let n = u_to_dec(v, &mut buf);
    draw_text_bytes(x, y, &buf[..n], color, 1);
}

fn draw_mib(x: usize, y: usize, mib: u64) {
    let mut buf = [0u8; 24];
    let n = u_to_dec(mib, &mut buf);
    draw_text_bytes(x, y, &buf[..n], CYAN_BRIGHT, 1);
    draw_text(x + n * 9, y, " MiB", CYAN_DIM, 1);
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
