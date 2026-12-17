//! Modern cyan HUD desktop — soft panels, glow core, real data only.

use crate::gfx::{
    self, draw_text, draw_text_bytes, fill_rect, fill_rect_alpha, gauge_arc, hline, line,
    panel_rounded, soft_disc, soft_ring, text_width, AMBER, BG0, CYAN, CYAN_BRIGHT, CYAN_DIM,
    CYAN_SOFT, GREEN, MUTED, PANEL, PANEL2, RED, WHITE,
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
        gfx::clear_gradient();

        // ——— Top app bar (modern, flat) ———
        fill_rect(0, 0, w, 56, PANEL);
        hline(0, 56, w, CYAN_SOFT);
        draw_text(28, 18, "NEURO-X", CYAN_BRIGHT, 2);
        draw_text(28 + text_width("NEURO-X", 2) + 16, 24, "Genesis", MUTED, 1);
        // status pill
        let pill_x = w.saturating_sub(160);
        pill(pill_x, 16, 132, 24, if self.online { GREEN } else { AMBER });
        draw_text(
            pill_x + 18,
            22,
            if self.online { "Online" } else { "Offline" },
            WHITE,
            1,
        );
        draw_text(w.saturating_sub(300), 24, "Desktop 0.4", MUTED, 1);

        // ——— Left card: System ———
        panel_rounded(24, 80, 260, 320, 16, PANEL, CYAN_DIM);
        draw_text(44, 96, "System", CYAN_BRIGHT, 1);
        draw_text(44, 118, "Processor", MUTED, 1);
        let vendor = core::str::from_utf8(&self.cpu_vendor).unwrap_or("CPU");
        draw_text(44, 134, vendor, WHITE, 1);

        // RAM soft gauge
        gauge_arc(154, 230, 56, self.ram_pct, CYAN_BRIGHT, CYAN_SOFT);
        soft_disc(154, 230, 28, PANEL2);
        draw_text(136, 222, "RAM", MUTED, 1);
        draw_mib_centered(154, 238, self.e820_mib);

        metric_row(44, 310, "Disks", self.disk_count as u64);
        metric_row(44, 336, "Keys", self.key_count);
        metric_row(44, 362, "Uptime", self.uptime_ticks / 1000);

        // ——— Right card: Actions ———
        let rx = w.saturating_sub(284);
        panel_rounded(rx, 80, 260, 260, 16, PANEL, CYAN_DIM);
        draw_text(rx + 20, 96, "Actions", CYAN_BRIGHT, 1);
        draw_text(rx + 20, 124, "Event rate", MUTED, 1);
        draw_u(rx + 20, 142, self.events as u64, CYAN_BRIGHT, 2);
        draw_text(rx + 20 + 8 * 9 * 2, 150, "/s", MUTED, 1);

        // modern spark bars
        for i in 0..20u64 {
            let bar_h = (((self.uptime_ticks / 4 + i * 11) % 48) as usize) + 6;
            let bx = rx + 20 + i as usize * 11;
            fill_rect_alpha(bx, 220 - bar_h, 7, bar_h, CYAN, 160);
            fill_rect(bx, 220 - 3, 7, 3, CYAN_BRIGHT);
        }

        draw_text(rx + 20, 236, "Install to disk", MUTED, 1);
        draw_text(rx + 20, 254, "!disks   !install N", WHITE, 1);
        draw_text(rx + 20, 274, "Confirm: ERASE N", AMBER, 1);

        // ——— Center core (soft glow rings) ———
        let ccx = w as i32 / 2;
        let ccy = h as i32 / 2 - 20;
        soft_ring(ccx, ccy, 110, 3, CYAN_SOFT, 14);
        soft_ring(ccx, ccy, 82, 2, CYAN, 10);
        soft_ring(ccx, ccy, 52, 3, CYAN_BRIGHT, 8);
        soft_disc(ccx, ccy, 14, CYAN);
        soft_disc(ccx, ccy, 6, WHITE);

        // sparse orbital ticks (keep draw cheap)
        let phase = ((self.uptime_ticks / 8) % 36) as i32;
        for i in 0..36 {
            let deg = (i * 10 + phase) % 360;
            let (s, c) = sin_cos(deg);
            let r0 = 98;
            let r1 = if i % 3 == 0 { 108 } else { 102 };
            let x0 = ccx + (c * r0) / 256;
            let y0 = ccy + (s * r0) / 256;
            let x1 = ccx + (c * r1) / 256;
            let y1 = ccy + (s * r1) / 256;
            let a = if i == 0 { 230 } else { 80 };
            line(x0, y0, x1, y1, CYAN_BRIGHT, a);
        }

        // hex nodes — keep clear of console / status
        node(ccx - 190, ccy - 70, "Lang", self.brain_ok);
        node(ccx + 190, ccy - 70, "Memory", self.brain_ok);
        node(ccx - 190, ccy + 70, "Logic", self.brain_ok);
        node(ccx + 190, ccy + 70, "Goal", self.brain_ok);
        node(ccx, ccy - 148, "Learn", self.brain_ok);
        node(ccx, ccy + 128, "Self", !self.last_error);

        line(ccx - 168, ccy - 60, ccx - 52, ccy - 22, CYAN_DIM, 110);
        line(ccx + 168, ccy - 60, ccx + 52, ccy - 22, CYAN_DIM, 110);
        line(ccx - 168, ccy + 60, ccx - 52, ccy + 22, CYAN_DIM, 110);
        line(ccx + 168, ccy + 60, ccx + 52, ccy + 22, CYAN_DIM, 110);
        line(ccx, ccy - 126, ccx, ccy - 58, CYAN_DIM, 110);
        line(ccx, ccy + 106, ccx, ccy + 58, CYAN_DIM, 110);

        let st = if self.last_error {
            "Attention"
        } else {
            "Core ready"
        };
        let stc = if self.last_error { RED } else { GREEN };
        let stw = text_width(st, 1);
        // status chip under Self, above console
        let chip_w = stw + 24;
        let chip_x = (ccx as usize).saturating_sub(chip_w / 2);
        let chip_y = (ccy as usize) + 168;
        panel_rounded(chip_x, chip_y, chip_w, 22, 8, PANEL2, stc);
        draw_text(chip_x + 12, chip_y + 6, st, stc, 1);

        // ——— Console card ———
        let log_y = h.saturating_sub(200);
        panel_rounded(24, log_y, w.saturating_sub(48), 100, 14, PANEL, CYAN_DIM);
        draw_text(44, log_y + 14, "Console", CYAN_BRIGHT, 1);
        for i in 0..self.log_rows.min(5) {
            draw_text_bytes(
                44,
                log_y + 36 + i * 12,
                &self.log[i][..self.log_len[i]],
                MUTED,
                1,
            );
        }

        // ——— Ask bar ———
        let iy = h.saturating_sub(72);
        fill_rect(0, iy, w, 72, PANEL2);
        hline(0, iy, w, CYAN_SOFT);
        draw_text(28, iy + 18, "Ask", CYAN_BRIGHT, 1);
        // input field
        panel_rounded(80, iy + 12, w.saturating_sub(120), 32, 10, BG0, CYAN_DIM);
        draw_text_bytes(96, iy + 20, &self.line[..self.line_len], WHITE, 1);
        let cx = 96 + self.line_len * 9;
        fill_rect_alpha(cx, iy + 18, 2, 18, CYAN_BRIGHT, 255);
        draw_text(
            28,
            iy + 52,
            "help   status   hw report   !learn X is a type of Y   !disks",
            MUTED,
            1,
        );
    }
}

fn pill(x: usize, y: usize, w: usize, h: usize, accent: u32) {
    panel_rounded(x, y, w, h, h / 2, PANEL2, accent);
}

fn node(x: i32, y: i32, label: &str, ok: bool) {
    let col = if ok { CYAN } else { RED };
    soft_ring(x, y, 20, 2, col, 6);
    soft_disc(x, y, 5, if ok { GREEN } else { RED });
    let tw = text_width(label, 1);
    draw_text((x as usize).saturating_sub(tw / 2), (y as usize) + 28, label, WHITE, 1);
}

fn metric_row(x: usize, y: usize, label: &str, v: u64) {
    draw_text(x, y, label, MUTED, 1);
    draw_u(x + 100, y, v, WHITE, 1);
}

fn draw_u(x: usize, y: usize, v: u64, color: u32, scale: usize) {
    let mut buf = [0u8; 20];
    let n = u_to_dec(v, &mut buf);
    draw_text_bytes(x, y, &buf[..n], color, scale);
}

fn draw_mib_centered(cx: i32, y: usize, mib: u64) {
    let mut buf = [0u8; 16];
    let n = u_to_dec(mib, &mut buf);
    let tw = n * 9;
    draw_text_bytes((cx as usize).saturating_sub(tw / 2), y, &buf[..n], WHITE, 1);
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
