//! Install payload in RAM — MBR + stage2 embedded at build; kernel from immutable low copy.
//! Decouples installer from ATA/USB source index (USB final task §2.2).
//! Never uses the mutable running kernel image as installation media.

use crate::boot_info::BootInfo;
use crate::serial_println;
use nx::sha256::sha256;

/// MBR + 63 stage2 + 768 kernel sectors.
pub const KERNEL_SECTORS: u32 = 768;
pub const BOOT_CHAIN_SECTORS: u32 = 1 + 63 + KERNEL_SECTORS;
pub const PAYLOAD_BYTES: usize = BOOT_CHAIN_SECTORS as usize * 512;

/// Stage2 loads the flat kernel to 0x10000 then copies to 0x100000; the low
/// copy remains the immutable install source (KERNEL_SECTORS × 512 bytes).
const KERNEL_IMMUTABLE: usize = 0x10000;

static EMBED_MBR: &[u8] = include_bytes!("../embed/mbr.bin");
static EMBED_STAGE2: &[u8] = include_bytes!("../embed/stage2.bin");

static mut KERNEL_SLICE: Option<&'static [u8]> = None;
static mut READY: bool = false;
static mut DIGEST: [u8; 32] = [0; 32];

pub fn init(_bi: &BootInfo) {
    if EMBED_MBR.len() != 512 || EMBED_STAGE2.len() != 63 * 512 {
        serial_println!("K03 payload embed FAIL");
        unsafe {
            READY = false;
        }
        return;
    }
    let need = KERNEL_SECTORS as usize * 512;
    // Prefer the immutable stage2 load buffer over BootInfo kernel_phys range
    // (running image at 0x100000 is mutable BSS/data).
    let kernel =
        unsafe { core::slice::from_raw_parts(KERNEL_IMMUTABLE as *const u8, need) };
    // Sanity: first bytes should look like a PE-less ELF or raw entry (non-zero).
    if kernel.iter().take(64).all(|&b| b == 0) {
        serial_println!("K03 payload kernel copy empty @ {:#x}", KERNEL_IMMUTABLE);
        unsafe {
            READY = false;
        }
        return;
    }
    unsafe {
        KERNEL_SLICE = Some(kernel);
        READY = true;
    }
    // True SHA-256 over MBR || stage2 || kernel (heap available).
    let mut chain = alloc::vec::Vec::with_capacity(PAYLOAD_BYTES);
    chain.extend_from_slice(EMBED_MBR);
    chain.extend_from_slice(EMBED_STAGE2);
    chain.extend_from_slice(kernel);
    let dig = sha256(&chain);
    unsafe {
        DIGEST = dig;
    }
    serial_println!(
        "K03 install payload ready (immutable@{:#x}) sha256 ok",
        KERNEL_IMMUTABLE
    );
}

pub fn ready() -> bool {
    unsafe { READY }
}

pub fn digest() -> [u8; 32] {
    unsafe { DIGEST }
}

/// Read one sector of the install image into `out`.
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
