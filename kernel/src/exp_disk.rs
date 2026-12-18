//! Experience journal Region on a verified MNXN data partition.
//! Never writes fixed LBAs on a guessed/removable disk. USB live = offline.

use crate::ata;
use crate::installer::DATA_LBA;
use crate::serial_println;
use nx::experience::{Error as ExpError, Journal, Learner, Page, Region};

/// Past NXM dual slots (4096..4112) — leave recovery headroom.
pub const EXP_LBA: u32 = 8192;
/// Dual meta (2) + 10k records — matches host stress observation count.
pub const EXP_PAGES: u64 = 10_002;

static mut LEARNER: Learner = Learner::new();
static mut NEXT_ID: u64 = 0;
static mut READY: bool = false;
static mut READONLY: bool = true;
static mut DRIVE: usize = 0;
static mut COUNT: u64 = 0;
static mut PREDICT: i8 = -1; // -1 none, 0 false, 1 true

pub fn learner_predict() -> Option<bool> {
    unsafe {
        if !READY {
            return None;
        }
        match PREDICT {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}

pub fn count() -> u64 {
    unsafe { COUNT }
}

pub fn used_id() -> u64 {
    unsafe { NEXT_ID }
}

pub fn is_ready() -> bool {
    unsafe { READY }
}

pub fn is_readonly() -> bool {
    unsafe { READONLY }
}

fn make_region(drive: usize, readonly: bool) -> DiskRegion {
    DiskRegion {
        drive,
        base_lba: EXP_LBA,
        pages: EXP_PAGES,
        readonly,
    }
}

fn read_sector_retry(drive: usize, lba: u32, buf: &mut [u8; 512]) -> Result<(), ()> {
    for _ in 0..8 {
        if ata::read_sector(drive, lba, buf).is_ok() {
            return Ok(());
        }
    }
    Err(())
}

/// Find ATA drive with verified MNXN data partition (never guess a writable LBA).
fn find_mnxn_drive(preferred: usize) -> Option<usize> {
    let drives = ata::drives();
    if drives.is_empty() {
        return None;
    }
    let mut order: [usize; 4] = [0; 4];
    let mut n = 0usize;
    if preferred < drives.len() {
        order[n] = preferred;
        n += 1;
    }
    for i in 0..drives.len() {
        if i == preferred {
            continue;
        }
        if n < order.len() {
            order[n] = i;
            n += 1;
        }
    }
    let mut meta = [0u8; 512];
    for k in 0..n {
        let d = order[k];
        let sectors = drives[d].sectors;
        serial_println!("K10e probe ata{} sectors={}", d, sectors);
        if sectors < (EXP_LBA as u64) + EXP_PAGES {
            continue;
        }
        // Sanity: MBR readable?
        if read_sector_retry(d, 0, &mut meta).is_err() {
            serial_println!("K10e probe ata{} LBA0 IO fail", d);
            continue;
        }
        serial_println!(
            "K10e probe ata{} LBA0 sig={:02x}{:02x}",
            d,
            meta[510],
            meta[511]
        );
        if read_sector_retry(d, DATA_LBA, &mut meta).is_err() {
            serial_println!("K10e probe ata{} meta IO fail", d);
            continue;
        }
        if &meta[0..4] == b"MNXN" {
            return Some(d);
        }
        serial_println!(
            "K10e probe ata{} sig={:02x}{:02x}{:02x}{:02x}",
            d,
            meta[0],
            meta[1],
            meta[2],
            meta[3]
        );
    }
    None
}

/// Probe boot ATA disk: require MNXN meta; open or provision journal.
pub fn init(ata_drive: usize) -> bool {
    unsafe {
        READY = false;
        READONLY = true;
        DRIVE = ata_drive;
        COUNT = 0;
        NEXT_ID = 0;
        LEARNER = Learner::new();
        PREDICT = -1;
    }
    let Some(ata_drive) = find_mnxn_drive(ata_drive) else {
        serial_println!("K10e experience: no MNXN (offline)");
        return false;
    };
    unsafe {
        DRIVE = ata_drive;
    }

    if region_is_blank(ata_drive) {
        match Journal::format_with_meta(make_region(ata_drive, false)) {
            Ok(j) => return finish_open(j, ata_drive, false),
            Err(_) => {
                serial_println!("K10e experience format fail");
                return false;
            }
        }
    }

    match Journal::open(make_region(ata_drive, false)) {
        Ok(j) => finish_open(j, ata_drive, false),
        Err(ExpError::Damaged) => {
            serial_println!("K10e experience DAMAGED — refusing wipe/write");
            false
        }
        Err(_) => {
            serial_println!("K10e experience open IO fail");
            false
        }
    }
}

fn region_is_blank(drive: usize) -> bool {
    let mut b = [0u8; 512];
    for i in [0u32, 1, 2, (EXP_PAGES as u32) / 2, (EXP_PAGES as u32) - 1] {
        if ata::read_sector(drive, EXP_LBA + i, &mut b).is_err() {
            return false;
        }
        if b != [0u8; 512] {
            return false;
        }
    }
    true
}

fn finish_open(mut j: Journal<DiskRegion>, drive: usize, readonly: bool) -> bool {
    let mut learner = Learner::new();
    let mut last = 0u64;
    let mut n = 0u64;
    if j.replay(|id, p| {
        n += 1;
        last = id;
        if p.len() >= 2 {
            learner.observe(p[0] != 0, p[1] != 0);
        }
    })
    .is_err()
    {
        serial_println!("K10e experience replay fail");
        return false;
    }
    let pred = learner.predict();
    unsafe {
        LEARNER = learner;
        NEXT_ID = last;
        COUNT = n;
        READY = true;
        READONLY = readonly;
        DRIVE = drive;
        PREDICT = match pred {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        };
    }
    serial_println!(
        "K10e experience ready count={} last_id={} predict={} ro={}",
        n,
        last,
        match pred {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        },
        readonly as u8
    );
    true
}

/// Append one verified observation (choice, success).
pub fn observe(choice: bool, success: bool) -> bool {
    if unsafe { !READY || READONLY } {
        return false;
    }
    let drive = unsafe { DRIVE };
    let mut j = match Journal::open(make_region(drive, false)) {
        Ok(j) => j,
        Err(_) => return false,
    };
    let id = unsafe { NEXT_ID.wrapping_add(1) };
    let data = [choice as u8, success as u8];
    if j.append(id, &data).is_err() {
        return false;
    }
    unsafe {
        NEXT_ID = id;
        LEARNER.observe(choice, success);
        let pred = LEARNER.predict();
        COUNT = j.count();
        PREDICT = match pred {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        };
    }
    true
}

/// Host-equivalent stress: choice=id%2==0; success=choice==(id<=5000).
/// Opens the journal once — avoids O(n²) reopen/verify per event.
pub fn bench_fill(max: u64) -> u64 {
    if unsafe { !READY || READONLY } {
        return 0;
    }
    let drive = unsafe { DRIVE };
    let mut j = match Journal::open(make_region(drive, false)) {
        Ok(j) => j,
        Err(_) => return 0,
    };
    let mut written = 0u64;
    let start = unsafe { NEXT_ID };
    for step in 1..=max {
        let id = start + step;
        let choice = id % 2 == 0;
        let success = choice == (id <= 5000);
        if j.append(id, &[choice as u8, success as u8]).is_err() {
            break;
        }
        unsafe {
            NEXT_ID = id;
            LEARNER.observe(choice, success);
        }
        written += 1;
        if written % 1000 == 0 {
            serial_println!("K10e bench progress {}", start + written);
        }
    }
    unsafe {
        COUNT = j.count();
        PREDICT = match LEARNER.predict() {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        };
    }
    serial_println!(
        "K10e bench done wrote={} total={} predict={}",
        written,
        unsafe { COUNT },
        unsafe { PREDICT }
    );
    written
}

struct DiskRegion {
    drive: usize,
    base_lba: u32,
    pages: u64,
    readonly: bool,
}

impl Region for DiskRegion {
    fn capacity(&self) -> u64 {
        self.pages
    }

    fn read(&mut self, index: u64, page: &mut Page) -> Result<(), ExpError> {
        if index >= self.pages {
            return Err(ExpError::Io);
        }
        let lba = self.base_lba.saturating_add(index as u32);
        ata::read_sector(self.drive, lba, page).map_err(|_| ExpError::Io)
    }

    fn write(&mut self, index: u64, page: &Page) -> Result<(), ExpError> {
        if self.readonly {
            return Err(ExpError::Io);
        }
        if index >= self.pages {
            return Err(ExpError::Io);
        }
        let lba = self.base_lba.saturating_add(index as u32);
        ata::write_sector(self.drive, lba, page).map_err(|_| ExpError::Io)
    }

    fn flush(&mut self) -> Result<(), ExpError> {
        if self.readonly {
            return Ok(());
        }
        ata::flush(self.drive).map_err(|_| ExpError::Io)
    }
}
