#![no_std]
#![no_main]

extern crate alloc;

mod ahci;
mod ata;
mod boot_info;
mod console;
mod cpuid;
mod desktop;
mod disk;
mod exp_disk;
mod gfx;
mod heap;
mod idt;
mod installer;
mod irq;
mod keyboard;
mod net;
mod nxm_disk;
mod payload;
mod pci;
mod persist;
mod port;
mod research;
mod serial;

use boot_info::{BootInfo, E820Entry, BOOTINFO_MAGIC};
use core::panic::PanicInfo;

#[no_mangle]
pub extern "C" fn _start(boot_info: *const BootInfo) -> ! {
    serial::init();
    serial_println!("K00 entry");

    let bi = unsafe {
        if boot_info.is_null() {
            serial_println!("K00 FAIL null BootInfo");
            halt()
        }
        &*boot_info
    };
    if bi.magic != BOOTINFO_MAGIC {
        serial_println!("K00 FAIL bad BootInfo magic");
        halt();
    }
    serial_println!("K01 GDT inherited / poll input");
    idt::init();
    serial_println!("K02 memory map count={}", bi.e820_count);
    serial_println!(
        "K02b fb {:#x} {}x{} pitch={} bpp={}",
        bi.framebuffer_base,
        bi.framebuffer_width,
        bi.framebuffer_height,
        bi.framebuffer_pitch,
        bi.framebuffer_bpp()
    );
    let (_used, cap) = heap::init(bi);
    serial_println!("K02d heap capacity={} KiB", cap / 1024);

    // Immutable install payload from stage2 low copy (not the running kernel image).
    payload::init(bi);

    if !gfx::init(bi) {
        serial_println!("K07 WARN: no VBE framebuffer — desktop requires graphics");
    } else {
        serial_println!("K07 display LFB ready");
    }

    let usable = sum_usable_mib(bi);
    let vendor = cpuid::vendor();
    pci::init();
    disk::init();
    persist::init(bi);
    serial_println!("K10 brain online");
    console::init(usable, vendor, bi.boot_disk);
    serial_println!("K11 UI ready");
    // Non-blocking: schedule net; actual probes run in idle slices after K12
    net::start_background();
    serial_println!("K12 boot healthy");

    let mut idle: u64 = 0;
    loop {
        irq::poll();
        idle = idle.wrapping_add(1);
        net::on_idle_tick(idle);
        if idle % 200_000 == 0 {
            console::tick_redraw();
        }
        unsafe {
            core::arch::asm!("pause");
        }
    }
}

fn sum_usable_mib(bi: &BootInfo) -> u64 {
    if bi.e820_ptr == 0 || bi.e820_count == 0 {
        return 0;
    }
    let mut total: u64 = 0;
    let entries = unsafe {
        core::slice::from_raw_parts(bi.e820_ptr as *const E820Entry, bi.e820_count as usize)
    };
    for e in entries {
        if e.typ == 1 {
            total = total.saturating_add(e.length);
        }
    }
    total / (1024 * 1024)
}

fn halt() -> ! {
    loop {
        unsafe { core::arch::asm!("hlt") }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    serial_println!("PANIC: {info}");
    halt()
}
