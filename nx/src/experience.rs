//! Append-only experience journal. Storage must be an isolated, bounded region.
//! Each page represents one observed event, never a prediction.
//!
//! Open rules (USB memory-learning task):
//! - Trailing zero pages are OK (incomplete end).
//! - A zero page *between* valid pages is Damaged (mid-hole).
//! - Never format/wipe on open error.
//! - Dual checksummed meta pages (0,1); records start at index 2 when meta present.

use crate::sha256::sha256;

pub type Page = [u8; 512];

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Io,
    Full,
    Damaged,
    TooLong,
    DuplicateOrOld,
}

pub trait Region {
    fn capacity(&self) -> u64;
    fn read(&mut self, index: u64, page: &mut Page) -> Result<(), Error>;
    fn write(&mut self, index: u64, page: &Page) -> Result<(), Error>;
    fn flush(&mut self) -> Result<(), Error>;
}

const META_MAGIC: &[u8; 4] = b"NXJM";
const REC_MAGIC: &[u8; 4] = b"NXJ1";
/// When dual meta is used, first record index.
pub const RECORD_BASE: u64 = 2;

pub struct Journal<D> {
    disk: D,
    /// Next free record page index (absolute).
    next: u64,
    last: u64,
    /// Absolute index where records start (0 legacy / 2 with meta).
    base: u64,
}

impl<D: Region> Journal<D> {
    /// Open a region. Detects dual-meta layout if pages 0/1 look like NXJM.
    /// Each meta copy is validated independently; newest fully-valid wins.
    pub fn open(disk: D) -> Result<Self, Error> {
        let mut j = Self {
            disk,
            next: 0,
            last: 0,
            base: 0,
        };
        let mut b = [0u8; 512];
        if j.disk.capacity() >= 2 {
            j.disk.read(0, &mut b)?;
            let looks_meta = &b[..4] == META_MAGIC;
            let meta_a = if looks_meta {
                decode_meta(&b).ok()
            } else {
                None
            };
            j.disk.read(1, &mut b)?;
            let meta_b = if &b[..4] == META_MAGIC {
                decode_meta(&b).ok()
            } else {
                None
            };
            if looks_meta || meta_b.is_some() {
                let pick = match (meta_a, meta_b) {
                    (Some(a), Some(b)) => {
                        if b.commit >= a.commit {
                            b
                        } else {
                            a
                        }
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => return Err(Error::Damaged),
                };
                j.base = RECORD_BASE;
                j.next = j.base + pick.len;
                j.last = pick.last_id;
                j.verify_prefix()?;
                return Ok(j);
            }
        }
        // Legacy layout: records from 0, scan with hole detection
        j.scan_legacy()?;
        Ok(j)
    }

    /// Provision dual-meta layout on a blank region (only if fully zero).
    pub fn format_with_meta(mut disk: D) -> Result<Self, Error> {
        let mut b = [0u8; 512];
        for i in 0..disk.capacity() {
            disk.read(i, &mut b)?;
            if b != [0u8; 512] {
                return Err(Error::Damaged);
            }
        }
        let mut j = Self {
            disk,
            next: RECORD_BASE,
            last: 0,
            base: RECORD_BASE,
        };
        j.write_meta(0)?;
        Ok(j)
    }

    fn write_meta(&mut self, commit: u64) -> Result<(), Error> {
        let len = self.next.saturating_sub(self.base);
        let mut page = [0u8; 512];
        page[..4].copy_from_slice(META_MAGIC);
        page[4..12].copy_from_slice(&commit.to_le_bytes());
        page[12..20].copy_from_slice(&len.to_le_bytes());
        page[20..28].copy_from_slice(&self.last.to_le_bytes());
        page[28..36].copy_from_slice(&self.base.to_le_bytes());
        let hash = sha256(&page[..480]);
        page[480..].copy_from_slice(&hash);
        // Write copies sequentially with flush between — never one incomplete txn over both.
        self.disk.write(0, &page)?;
        self.disk.flush()?;
        self.disk.write(1, &page)?;
        self.disk.flush()?;
        Ok(())
    }

    fn verify_prefix(&mut self) -> Result<(), Error> {
        let mut b = [0u8; 512];
        let mut last = 0u64;
        for i in self.base..self.next {
            self.disk.read(i, &mut b)?;
            let (id, _) = decode_rec(&b, i)?;
            if id <= last {
                return Err(Error::Damaged);
            }
            last = id;
        }
        if last != self.last && self.next > self.base {
            return Err(Error::Damaged);
        }
        // Trailing must be zero until capacity (or allow unused)
        let mut saw_zero = false;
        for i in self.next..self.disk.capacity().min(self.next + 8) {
            self.disk.read(i, &mut b)?;
            if b == [0u8; 512] {
                saw_zero = true;
            } else if saw_zero || i >= self.next {
                // valid after end → incomplete flush tail treated as Damaged
                if &b[..4] == REC_MAGIC {
                    return Err(Error::Damaged);
                }
            }
        }
        let _ = saw_zero;
        Ok(())
    }

    fn scan_legacy(&mut self) -> Result<(), Error> {
        let mut b = [0u8; 512];
        let mut i = 0u64;
        let mut seen_zero = false;
        while i < self.disk.capacity() {
            self.disk.read(i, &mut b)?;
            if b == [0u8; 512] {
                seen_zero = true;
                i += 1;
                continue;
            }
            if seen_zero {
                // valid page after a hole
                return Err(Error::Damaged);
            }
            let (id, _) = decode_rec(&b, i)?;
            if id <= self.last {
                return Err(Error::Damaged);
            }
            self.last = id;
            self.next = i + 1;
            i += 1;
        }
        Ok(())
    }

    pub fn count(&self) -> u64 {
        self.next.saturating_sub(self.base)
    }

    pub fn append(&mut self, id: u64, data: &[u8]) -> Result<(), Error> {
        if id <= self.last {
            return Err(Error::DuplicateOrOld);
        }
        if data.len() > 458 {
            return Err(Error::TooLong);
        }
        if self.next >= self.disk.capacity() {
            return Err(Error::Full);
        }
        let mut page = [0u8; 512];
        self.disk.read(self.next, &mut page)?;
        if page != [0u8; 512] {
            return Err(Error::Damaged);
        }
        page[..4].copy_from_slice(REC_MAGIC);
        page[4..12].copy_from_slice(&self.next.to_le_bytes());
        page[12..20].copy_from_slice(&id.to_le_bytes());
        page[20..22].copy_from_slice(&(data.len() as u16).to_le_bytes());
        page[22..22 + data.len()].copy_from_slice(data);
        let hash = sha256(&page[..480]);
        page[480..].copy_from_slice(&hash);
        self.disk.write(self.next, &page)?;
        if let Err(e) = self.disk.flush() {
            // Best-effort rollback of the partial page — do not advance RAM state.
            let zero = [0u8; 512];
            let _ = self.disk.write(self.next, &zero);
            let _ = self.disk.flush();
            return Err(e);
        }
        let mut check = [0u8; 512];
        self.disk.read(self.next, &mut check)?;
        if check != page {
            return Err(Error::Damaged);
        }
        let prev_next = self.next;
        let prev_last = self.last;
        self.next += 1;
        self.last = id;
        if self.base == RECORD_BASE {
            if let Err(e) = self.write_meta(self.next) {
                // Roll back in-memory commit; on-disk record may remain (trailing OK).
                self.next = prev_next;
                self.last = prev_last;
                return Err(e);
            }
        }
        Ok(())
    }

    pub fn replay(&mut self, mut visit: impl FnMut(u64, &[u8])) -> Result<(), Error> {
        let mut b = [0u8; 512];
        for i in self.base..self.next {
            self.disk.read(i, &mut b)?;
            let (id, p) = decode_rec(&b, i)?;
            visit(id, p);
        }
        Ok(())
    }
}

struct Meta {
    commit: u64,
    len: u64,
    last_id: u64,
}

fn decode_meta(b: &Page) -> Result<Meta, Error> {
    if &b[..4] != META_MAGIC || sha256(&b[..480]) != b[480..] {
        return Err(Error::Damaged);
    }
    Ok(Meta {
        commit: u64::from_le_bytes(b[4..12].try_into().unwrap()),
        len: u64::from_le_bytes(b[12..20].try_into().unwrap()),
        last_id: u64::from_le_bytes(b[20..28].try_into().unwrap()),
    })
}

fn decode_rec(b: &Page, i: u64) -> Result<(u64, &[u8]), Error> {
    let n = u16::from_le_bytes([b[20], b[21]]) as usize;
    if &b[..4] != REC_MAGIC
        || b[4..12] != i.to_le_bytes()
        || n > 458
        || sha256(&b[..480]) != b[480..]
    {
        return Err(Error::Damaged);
    }
    Ok((
        u64::from_le_bytes(b[12..20].try_into().unwrap()),
        &b[22..22 + n],
    ))
}

/// Learn which of two alternatives has the higher observed success rate.
/// One instance per context. Each update uses a verified external outcome.
/// Exponential forgetting allows adaptation when the environment changes.
#[derive(Default, Clone, Copy)]
pub struct Learner {
    score: [i32; 2],
    seen: [bool; 2],
}

impl Learner {
    pub const fn new() -> Self {
        Self {
            score: [0; 2],
            seen: [false; 2],
        }
    }

    pub fn observe(&mut self, choice: bool, success: bool) {
        let i = choice as usize;
        let target = if success { 1024 } else { -1024 };
        self.score[i] += (target - self.score[i]) / 4;
        self.seen[i] = true;
    }

    pub fn predict(&self) -> Option<bool> {
        if self.seen != [true, true] || self.score[0] == self.score[1] {
            None
        } else {
            Some(self.score[1] > self.score[0])
        }
    }
}

/// Provenance-tagged fact kinds (host/kernel cognitive layer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Fact,
    Experience,
    Hypothesis,
    Conclusion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    Supported,
    Refuted,
    Conflict,
    Unknown,
}
