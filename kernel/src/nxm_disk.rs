//! Persist NX-MEMORY facts to ATA (dual 4 KiB slots past install meta).

use crate::ata::{read_sector, write_sector};
use crate::serial_println;
use nx::memory::MemoryStore;

/// Keep clear of boot chain (704) and installer DATA_LBA (2048).
pub const NXM_FACTS_LBA: u32 = 4096;
const SLOT_SECTORS: u32 = 8; // 4 KiB
const SLOT_BYTES: usize = 4096;

static mut GENERATION: u32 = 0;

/// Load highest-generation valid NXMF blob from dual slots.
pub fn load(drive: usize) -> Option<MemoryStore> {
    let a = read_slot(drive, 0);
    let b = read_slot(drive, 1);
    match (a, b) {
        (Some((ga, sa)), Some((gb, sb))) => {
            if gb >= ga {
                unsafe { GENERATION = gb };
                MemoryStore::from_bytes(&sb)
            } else {
                unsafe { GENERATION = ga };
                MemoryStore::from_bytes(&sa)
            }
        }
        (Some((ga, sa)), None) => {
            unsafe { GENERATION = ga };
            MemoryStore::from_bytes(&sa)
        }
        (None, Some((gb, sb))) => {
            unsafe { GENERATION = gb };
            MemoryStore::from_bytes(&sb)
        }
        (None, None) => None,
    }
}

/// Save facts into the next dual-slot (alternating).
pub fn save(drive: usize, store: &MemoryStore) -> bool {
    let payload = store.to_bytes();
    if payload.len() > SLOT_BYTES - 12 {
        serial_println!("K10 NXM facts too large ({})", payload.len());
        return false;
    }
    let gen = unsafe {
        GENERATION = GENERATION.wrapping_add(1);
        GENERATION
    };
    let slot = (gen % 2) as u32;
    let mut buf = [0u8; SLOT_BYTES];
    // slot header: magic NXMS + u32 gen + u32 len
    buf[0..4].copy_from_slice(b"NXMS");
    buf[4..8].copy_from_slice(&gen.to_le_bytes());
    buf[8..12].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    buf[12..12 + payload.len()].copy_from_slice(&payload);
    let base = NXM_FACTS_LBA + slot * SLOT_SECTORS;
    for i in 0..SLOT_SECTORS {
        let mut sec = [0u8; 512];
        let off = (i as usize) * 512;
        sec.copy_from_slice(&buf[off..off + 512]);
        if write_sector(drive, base + i, &sec).is_err() {
            serial_println!("K10 NXM save FAIL lba={}", base + i);
            return false;
        }
    }
    if crate::ata::flush(drive).is_err() { return false; }
    serial_println!("K10 NXM facts saved gen={} slot={} bytes={}", gen, slot, payload.len());
    true
}

fn read_slot(drive: usize, slot: u32) -> Option<(u32, alloc::vec::Vec<u8>)> {
    use alloc::vec::Vec;
    let base = NXM_FACTS_LBA + slot * SLOT_SECTORS;
    let mut buf = [0u8; SLOT_BYTES];
    for i in 0..SLOT_SECTORS {
        let mut sec = [0u8; 512];
        if read_sector(drive, base + i, &mut sec).is_err() {
            return None;
        }
        let off = (i as usize) * 512;
        buf[off..off + 512].copy_from_slice(&sec);
    }
    if &buf[0..4] != b"NXMS" {
        return None;
    }
    let gen = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
    let len = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]) as usize;
    if len == 0 || 12 + len > SLOT_BYTES {
        return None;
    }
    let mut payload = Vec::with_capacity(len);
    payload.extend_from_slice(&buf[12..12 + len]);
    if &payload[0..4.min(payload.len())] != b"NXMF" {
        return None;
    }
    Some((gen, payload))
}
