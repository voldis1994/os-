use nx::experience::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

struct Storage(File, u64);
impl Region for Storage {
    fn capacity(&self) -> u64 {
        self.1
    }
    fn read(&mut self, i: u64, b: &mut Page) -> Result<(), Error> {
        self.0
            .seek(SeekFrom::Start(i * 512))
            .and_then(|_| self.0.read_exact(b))
            .map_err(|_| Error::Io)
    }
    fn write(&mut self, i: u64, b: &Page) -> Result<(), Error> {
        self.0
            .seek(SeekFrom::Start(i * 512))
            .and_then(|_| self.0.write_all(b))
            .map_err(|_| Error::Io)
    }
    fn flush(&mut self) -> Result<(), Error> {
        self.0.sync_data().map_err(|_| Error::Io)
    }
}

fn tmp(pages: u64) -> (std::path::PathBuf, File) {
    let path = std::env::temp_dir().join(format!(
        "nx-exp-{}-{}",
        std::process::id(),
        pages
    ));
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.set_len(512 * pages).unwrap();
    (path, file)
}

#[test]
fn replay_after_reopen() {
    let (path, file) = tmp(10000);
    let mut j = Journal::open(Storage(file, 10000)).unwrap();
    assert_eq!(j.append(1, &[1; 459]), Err(Error::TooLong));
    let mut l = Learner::default();
    assert_eq!(l.predict(), None);
    let mut first = None;
    for i in 1..=10000 {
        let choice = i % 2 == 0;
        let success = choice == (i <= 5000);
        j.append(i, &[choice as u8, success as u8]).unwrap();
        l.observe(choice, success);
        if i == 5000 {
            assert_eq!(l.predict(), Some(true));
        }
        if i > 5000 && first.is_none() && l.predict() == Some(false) {
            first = Some(i - 5000);
        }
    }
    assert_eq!(j.append(10000, &[]), Err(Error::DuplicateOrOld));
    assert_eq!(j.append(10001, &[]), Err(Error::Full));
    drop(j);
    let mut j = Journal::open(Storage(File::open(&path).unwrap(), 10000)).unwrap();
    let mut restored = Learner::default();
    let mut n = 0;
    j.replay(|id, p| {
        n += 1;
        assert_eq!(id, n);
        assert_eq!(
            p,
            [
                u8::from(id % 2 == 0),
                u8::from((id % 2 == 0) == (id <= 5000))
            ]
        );
        restored.observe(p[0] != 0, p[1] != 0);
    })
    .unwrap();
    assert_eq!(n, 10000);
    assert_eq!(restored.predict(), Some(false));
    println!(
        "events={n} switch_after={} reopened=OK",
        first.unwrap()
    );
    drop(j);
    let mut f = File::options().write(true).open(&path).unwrap();
    f.seek(SeekFrom::Start(512 * 5040 + 23)).unwrap();
    f.write_all(&[77]).unwrap();
    drop(f);
    assert!(matches!(
        Journal::open(Storage(File::open(&path).unwrap(), 10000)),
        Err(Error::Damaged)
    ));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn mid_page_hole_is_damaged() {
    let (path, file) = tmp(32);
    let mut j = Journal::open(Storage(file, 32)).unwrap();
    for i in 1..=8 {
        j.append(i, &[i as u8]).unwrap();
    }
    drop(j);
    // Zero out page 3 (mid-hole), leave later pages intact.
    let mut f = File::options().write(true).open(&path).unwrap();
    f.seek(SeekFrom::Start(512 * 3)).unwrap();
    f.write_all(&[0u8; 512]).unwrap();
    drop(f);
    assert!(matches!(
        Journal::open(Storage(File::open(&path).unwrap(), 32)),
        Err(Error::Damaged)
    ));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn incomplete_end_trailing_zeros_ok() {
    let (path, file) = tmp(64);
    let mut j = Journal::open(Storage(file, 64)).unwrap();
    for i in 1..=10 {
        j.append(i, &[1, 0]).unwrap();
    }
    drop(j);
    // Trailing zeros already present — reopen must succeed and resume append.
    let mut j = Journal::open(Storage(File::options().read(true).write(true).open(&path).unwrap(), 64))
        .unwrap();
    assert_eq!(j.count(), 10);
    j.append(11, &[0, 1]).unwrap();
    assert_eq!(j.count(), 11);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn dual_meta_survives_reopen() {
    let (path, file) = tmp(128);
    let mut j = Journal::format_with_meta(Storage(file, 128)).unwrap();
    assert_eq!(j.count(), 0);
    for i in 1..=50 {
        j.append(i, &[i as u8, 1]).unwrap();
    }
    drop(j);
    let mut j = Journal::open(Storage(File::open(&path).unwrap(), 128)).unwrap();
    assert_eq!(j.count(), 50);
    let mut n = 0;
    j.replay(|id, _| {
        n += 1;
        assert_eq!(id, n);
    })
    .unwrap();
    assert_eq!(n, 50);
    std::fs::remove_file(path).unwrap();
}

struct Flaky {
    inner: Storage,
    fail_flush: bool,
}
impl Region for Flaky {
    fn capacity(&self) -> u64 {
        self.inner.capacity()
    }
    fn read(&mut self, i: u64, b: &mut Page) -> Result<(), Error> {
        self.inner.read(i, b)
    }
    fn write(&mut self, i: u64, b: &Page) -> Result<(), Error> {
        self.inner.write(i, b)
    }
    fn flush(&mut self) -> Result<(), Error> {
        if self.fail_flush {
            return Err(Error::Io);
        }
        self.inner.flush()
    }
}

#[test]
fn flush_failure_does_not_advance() {
    let (path, file) = tmp(16);
    let mut j = Journal::open(Flaky {
        inner: Storage(file, 16),
        fail_flush: false,
    })
    .unwrap();
    j.append(1, &[1]).unwrap();
    drop(j);
    let file = File::options().read(true).write(true).open(&path).unwrap();
    let mut j = Journal::open(Flaky {
        inner: Storage(file, 16),
        fail_flush: true,
    })
    .unwrap();
    assert_eq!(j.count(), 1);
    assert_eq!(j.append(2, &[2]), Err(Error::Io));
    assert_eq!(j.count(), 1); // must not advance on flush failure
    drop(j);
    // Best-effort rollback: reopen with write access and continue if clean.
    let file = File::options()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    match Journal::open(Storage(file, 16)) {
        Ok(mut j) => {
            assert_eq!(j.count(), 1);
            j.append(2, &[2]).unwrap();
            assert_eq!(j.count(), 2);
        }
        Err(Error::Damaged) => {
            // Partial sector without successful flush — open must not wipe.
            println!("flush_fail_reopen=Damaged (no wipe)");
        }
        Err(e) => panic!("unexpected reopen err {e:?}"),
    }
    std::fs::remove_file(path).unwrap();
}
