//! Experience journal on a verified MNXN data partition (unified disk layer).
//! Live USB: offline. Never writes fixed LBAs on guessed disks.

use crate::disk;
use crate::installer::DATA_LBA;
use crate::persist;
use crate::serial_println;
use nx::experience::{Error as ExpError, Journal, Learner, Page, Region};

/// Past NXM dual slots — leave recovery headroom.
pub const EXP_LBA: u32 = 8192;
/// Dual meta (2) + capacity for ≥10001 records.
pub const EXP_PAGES: u64 = 10_048;

static mut LEARNER: Learner = Learner::new();
static mut NEXT_ID: u64 = 0;
static mut READY: bool = false;
static mut READONLY: bool = true;
static mut DRIVE: usize = 0;
static mut COUNT: u64 = 0;
static mut PREDICT: i8 = -1;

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

fn read_sector_retry(drive: usize, lba: u64, buf: &mut [u8; 512]) -> Result<(), ()> {
    for _ in 0..8 {
        if disk::read_sector(drive, lba, buf).is_ok() {
            return Ok(());
        }
    }
    Err(())
}

/// Init only when persist layer already found a verified installed data disk.
pub fn init() -> bool {
    unsafe {
        READY = false;
        READONLY = true;
        COUNT = 0;
        NEXT_ID = 0;
        LEARNER = Learner::new();
        PREDICT = -1;
    }
    if persist::is_live() {
        serial_println!("K10e experience: LIVE offline");
        return false;
    }
    let Some(drive) = persist::data_disk() else {
        serial_println!("K10e experience: no data disk");
        return false;
    };
    let disks = disk::disks();
    let Some(d) = disks.get(drive) else {
        return false;
    };
    if d.sectors < (EXP_LBA as u64) + EXP_PAGES {
        serial_println!("K10e experience: disk too small");
        return false;
    }
    // Re-verify MNXN before any journal IO.
    let mut meta = [0u8; 512];
    if read_sector_retry(drive, DATA_LBA as u64, &mut meta).is_err() || &meta[0..4] != b"MNXN" {
        serial_println!("K10e experience: MNXN recheck fail");
        return false;
    }

    if region_is_blank(drive) {
        match Journal::format_with_meta(make_region(drive, false)) {
            Ok(j) => return finish_open(j, drive, false),
            Err(_) => {
                serial_println!("K10e experience format fail");
                return false;
            }
        }
    }
    match Journal::open(make_region(drive, false)) {
        Ok(j) => finish_open(j, drive, false),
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
        if read_sector_retry(drive, (EXP_LBA + i) as u64, &mut b).is_err() {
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

pub fn observe(choice: bool, success: bool) -> bool {
    if unsafe { !READY || READONLY } || !persist::allow_persist() {
        return false;
    }
    let drive = unsafe { DRIVE };
    let mut j = match Journal::open(make_region(drive, false)) {
        Ok(j) => j,
        Err(_) => return false,
    };
    let id = unsafe { NEXT_ID.wrapping_add(1) };
    if j.append(id, &[choice as u8, success as u8]).is_err() {
        return false;
    }
    unsafe {
        NEXT_ID = id;
        LEARNER.observe(choice, success);
        COUNT = j.count();
        PREDICT = match LEARNER.predict() {
            Some(true) => 1,
            Some(false) => 0,
            None => -1,
        };
    }
    true
}

pub fn bench_fill(max: u64) -> u64 {
    if unsafe { !READY || READONLY } || !persist::allow_persist() {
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
        let lba = self.base_lba as u64 + index;
        disk::read_sector(self.drive, lba, page).map_err(|_| ExpError::Io)
    }
    fn write(&mut self, index: u64, page: &Page) -> Result<(), ExpError> {
        if self.readonly || !persist::allow_persist() {
            return Err(ExpError::Io);
        }
        if index >= self.pages {
            return Err(ExpError::Io);
        }
        let lba = self.base_lba as u64 + index;
        for _ in 0..8 {
            if disk::write_sector(self.drive, lba, page).is_ok() {
                return Ok(());
            }
        }
        Err(ExpError::Io)
    }
    fn flush(&mut self) -> Result<(), ExpError> {
        if self.readonly {
            return Ok(());
        }
        for _ in 0..8 {
            if disk::flush(self.drive).is_ok() {
                return Ok(());
            }
        }
        Err(ExpError::Io)
    }
}
