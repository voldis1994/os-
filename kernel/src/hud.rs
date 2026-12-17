//! JARVIS-style main screen — cyan HUD, real status only (no fake gauges).

use crate::vga::{self, ATTR_CYAN, ATTR_DIM, ATTR_GREEN, ATTR_RED, ATTR_YELLOW};

pub struct HudState {
    pub uptime_ticks: u64,
    pub online: bool,
    pub brain_ok: bool,
    pub last_error: bool,
    pub events_per_sec: u32,
    pub key_count: u64,
    pub e820_usable_mib: u64,
    pub cpu_vendor: [u8; 12],
    pub disk_count: u32,
    pub line: [u8; 72],
    pub line_len: usize,
    pub log: [[u8; 78]; 6],
    pub log_len: [usize; 6],
    pub log_rows: usize,
}

impl HudState {
    pub const fn new() -> Self {
        Self {
            uptime_ticks: 0,
            online: false,
            brain_ok: true,
            last_error: false,
            events_per_sec: 0,
            key_count: 0,
            e820_usable_mib: 0,
            cpu_vendor: [b'?'; 12],
            disk_count: 0,
            line: [0; 72],
            line_len: 0,
            log: [[0; 78]; 6],
            log_len: [0; 6],
            log_rows: 0,
        }
    }

    pub fn push_log(&mut self, msg: &str) {
        if self.log_rows < 6 {
            let i = self.log_rows;
            let bytes = msg.as_bytes();
            let n = bytes.len().min(78);
            self.log[i][..n].copy_from_slice(&bytes[..n]);
            self.log_len[i] = n;
            self.log_rows += 1;
        } else {
            for i in 0..5 {
                self.log[i] = self.log[i + 1];
                self.log_len[i] = self.log_len[i + 1];
            }
            let bytes = msg.as_bytes();
            let n = bytes.len().min(78);
            self.log[5] = [0; 78];
            self.log[5][..n].copy_from_slice(&bytes[..n]);
            self.log_len[5] = n;
        }
    }
}

pub fn draw(st: &HudState) {
    vga::clear(ATTR_CYAN);
    // Top bar
    vga::fill_row(0, b' ', ATTR_DIM);
    vga::write_str(1, 0, "NEURO-X GENESIS", ATTR_CYAN);
    vga::write_str(20, 0, "v0.1.0", ATTR_DIM);
    vga::write_str(30, 0, "NX-DESKTOP", ATTR_CYAN);
    if st.online {
        vga::write_str(55, 0, "ONLINE", ATTR_GREEN);
    } else {
        vga::write_str(55, 0, "OFFLINE", ATTR_YELLOW);
    }
    vga::write_str(68, 0, "LEGACY", ATTR_DIM);

    // Frame lines
    vga::fill_row(1, b'-', ATTR_DIM);

    // Side status
    vga::write_str(1, 2, "[ SYSTEM ]", ATTR_CYAN);
    write_kv(1, 3, "CPU", vendor_str(st));
    write_mib(1, 4, "RAM", st.e820_usable_mib);
    write_kv(1, 5, "NET", if st.online { "UP" } else { "DOWN" });
    write_u32(1, 6, "DISK", st.disk_count);
    write_u64(1, 7, "KEYS", st.key_count);
    write_u64(1, 8, "TICK", st.uptime_ticks);

    // Center brain
    vga::write_str(28, 3, "+-------------------------+", ATTR_CYAN);
    vga::write_str(28, 4, "|      NX-BRAIN CORE      |", ATTR_CYAN);
    vga::write_str(28, 5, "|   * LANG  * MEMORY *    |", ATTR_DIM);
    vga::write_str(28, 6, "|   * LOGIC *  GOAL  *    |", ATTR_DIM);
    vga::write_str(28, 7, "|   * LEARN *  SELF  *    |", ATTR_DIM);
    let status = if st.last_error {
        "ERROR"
    } else if st.brain_ok {
        "OK"
    } else {
        "BUSY"
    };
    let attr = if st.last_error {
        ATTR_RED
    } else {
        ATTR_GREEN
    };
    vga::write_str(28, 8, "|  status: ", ATTR_CYAN);
    vga::write_str(39, 8, status, attr);
    vga::write_str(45, 8, "          |", ATTR_CYAN);
    vga::write_str(28, 9, "+-------------------------+", ATTR_CYAN);

    // Flow
    vga::write_str(1, 11, "[ EVENT FLOW ]", ATTR_CYAN);
    let mut buf = [0u8; 40];
    let n = u32_to_dec(st.events_per_sec, &mut buf);
    vga::write_str(1, 12, "events/s: ", ATTR_DIM);
    vga::write_bytes(11, 12, &buf[..n], ATTR_CYAN);
    vga::write_str(20, 12, "(real IRQ/timer only)", ATTR_DIM);

    // Log
    vga::write_str(1, 14, "[ CONSOLE LOG ]", ATTR_CYAN);
    for i in 0..st.log_rows {
        vga::write_bytes(1, 15 + i, &st.log[i][..st.log_len[i]], ATTR_DIM);
    }

    // Input
    vga::fill_row(22, b'-', ATTR_DIM);
    vga::write_str(1, 23, "ASK>", ATTR_CYAN);
    vga::write_bytes(6, 23, &st.line[..st.line_len], ATTR_CYAN);
    vga::put_char(6 + st.line_len, 23, b'_', ATTR_CYAN);
    vga::write_str(1, 24, "!disks  !install N  ERASE N  |  help  status  !learn ...", ATTR_DIM);
}

fn vendor_str(st: &HudState) -> &str {
    core::str::from_utf8(&st.cpu_vendor).unwrap_or("unknown")
}

fn write_kv(x: usize, y: usize, k: &str, v: &str) {
    vga::write_str(x, y, k, ATTR_DIM);
    vga::write_str(x + 5, y, v, ATTR_CYAN);
}

fn write_mib(x: usize, y: usize, k: &str, mib: u64) {
    vga::write_str(x, y, k, ATTR_DIM);
    let mut buf = [0u8; 20];
    let n = u64_to_dec(mib, &mut buf);
    vga::write_bytes(x + 5, y, &buf[..n], ATTR_CYAN);
    vga::write_str(x + 5 + n, y, " MiB", ATTR_DIM);
}

fn write_u64(x: usize, y: usize, k: &str, v: u64) {
    vga::write_str(x, y, k, ATTR_DIM);
    let mut buf = [0u8; 20];
    let n = u64_to_dec(v, &mut buf);
    vga::write_bytes(x + 5, y, &buf[..n], ATTR_CYAN);
}

fn write_u32(x: usize, y: usize, k: &str, v: u32) {
    write_u64(x, y, k, v as u64);
}

fn u64_to_dec(mut v: u64, out: &mut [u8]) -> usize {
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

fn u32_to_dec(v: u32, out: &mut [u8]) -> usize {
    u64_to_dec(v as u64, out)
}
