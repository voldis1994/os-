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
        "nx-rec-{}-{}",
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

fn survive(slot: u64) {
    let n = 16 + slot;
    let (p, f) = tmp(n);
    let mut j = Journal::format_with_meta(Storage(f, n)).unwrap();
    j.append(1, b"one").unwrap();
    drop(j);
    let mut f = File::options().read(true).write(true).open(&p).unwrap();
    f.seek(SeekFrom::Start(slot * 512 + 480)).unwrap();
    let mut b = [0];
    f.read_exact(&mut b).unwrap();
    f.seek(SeekFrom::Current(-1)).unwrap();
    f.write_all(&[b[0] ^ 1]).unwrap();
    f.sync_all().unwrap();
    let open = Journal::open(Storage(f, n));
    std::fs::remove_file(p).unwrap();
    let mut j = open.expect("valid duplicate metadata must recover");
    let mut got = 0;
    j.replay(|id, x| {
        assert_eq!((id, x), (1, b"one".as_slice()));
        got += 1;
    })
    .unwrap();
    assert_eq!(got, 1);
}

#[test]
fn damaged_first() {
    survive(0)
}
#[test]
fn damaged_second() {
    survive(1)
}
