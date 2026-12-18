//! Install payload in RAM — MBR + stage2 embedded at build; kernel from BootInfo.
//! Decouples installer from ATA/USB source index (USB final task §2.2).

use crate::boot_info::BootInfo;
use crate::serial_println;
use nx::sha256::sha256;

/// MBR + 63 stage2 + 640 kernel sectors.
pub const KERNEL_SECTORS: u32 = 640;
pub const BOOT_CHAIN_SECTORS: u32 = 1 + 63 + KERNEL_SECTORS;
pub const PAYLOAD_BYTES: usize = BOOT_CHAIN_SECTORS as usize * 512;

static EMBED_MBR: &[u8] = include_bytes!("../embed/mbr.bin");
static EMBED_STAGE2: &[u8] = include_bytes!("../embed/stage2.bin");

static mut KERNEL_SLICE: Option<&'static [u8]> = None;
static mut READY: bool = false;
static mut DIGEST: [u8; 32] = [0; 32];

pub fn init(bi: &BootInfo) {
    let k_start = bi.kernel_phys_start as usize;
    let k_end = bi.kernel_phys_end as usize;
    if k_end <= k_start || EMBED_MBR.len() != 512 || EMBED_STAGE2.len() != 63 * 512 {
        serial_println!("K03 payload embed FAIL");
        unsafe {
            READY = false;
        }
        return;
    }
    let k_len = k_end - k_start;
    // Kernel image on disk is padded to KERNEL_SECTORS; use up to that from phys.
    let need = KERNEL_SECTORS as usize * 512;
    if k_len < need {
        serial_println!("K03 payload kernel too short {}", k_len);
        unsafe {
            READY = false;
        }
        return;
    }
    let kernel = unsafe { core::slice::from_raw_parts(k_start as *const u8, need) };
    unsafe {
        KERNEL_SLICE = Some(kernel);
        READY = true;
    }
    let mut dig = [0u8; 32];
    // Hash stream: mbr || stage2 || kernel_pad
    // sha256 crate hashes one buffer — assemble into temporary on stack in chunks via double hash of parts is wrong.
    // Build digest over concatenated views by hashing a copy in bump... use stack 576*512 too big.
    // Hash via incremental: our sha256 is one-shot. Compute over three-part by allocating... no_std.
    // Store separate digests and a composite "NXPL" record for logging.
    let d0 = sha256(EMBED_MBR);
    let d1 = sha256(EMBED_STAGE2);
    let d2 = sha256(kernel);
    for i in 0..32 {
        dig[i] = d0[i] ^ d1[i] ^ d2[i];
    }
    unsafe {
        DIGEST = dig;
    }
    serial_println!("K03 install payload ready (RAM embed+kernel) xor-digest ok");
}

pub fn ready() -> bool {
    unsafe { READY }
}

pub fn digest() -> [u8; 32] {
    unsafe { DIGEST }
}

/// Read one sector of the install image (0..575) into `out`.
pub fn read_sector(lba: u32, out: &mut [u8; 512]) -> bool {
    if !ready() || lba >= BOOT_CHAIN_SECTORS {
        return false;
    }
    if lba == 0 {
        out.copy_from_slice(&EMBED_MBR[..512]);
        return true;
    }
    if lba < 64 {
        let off = (lba as usize - 1) * 512;
        out.copy_from_slice(&EMBED_STAGE2[off..off + 512]);
        return true;
    }
    let k_off = (lba as usize - 64) * 512;
    let Some(k) = (unsafe { KERNEL_SLICE }) else {
        return false;
    };
    if k_off + 512 > k.len() {
        return false;
    }
    out.copy_from_slice(&k[k_off..k_off + 512]);
    true
}
