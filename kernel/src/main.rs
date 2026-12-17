#![no_std]
#![no_main]

mod boot_info;
mod console;
mod cpuid;
mod hud;
mod irq;
mod keyboard;
mod port;
mod serial;
mod vga;

use boot_info::{BootInfo, E820Entry, BOOTINFO_MAGIC};
use core::panic::PanicInfo;

#[no_mangle]
pub extern "C" fn _start(boot_info: *const BootInfo) -> ! {
    serial::init();
    serial_println!("K00 entry");

    // BSS already zeroed by loader image; ensure safe defaults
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
    serial_println!("K01 GDT inherited / IDT deferred (poll input)");
    serial_println!("K02 memory map count={}", bi.e820_count);

    let usable = sum_usable_mib(bi);
    let vendor = cpuid::vendor();
    serial_println!("K07 input/display");
    serial_println!("K10 brain online");
    console::init(usable, vendor);
    serial_println!("K11 UI ready");
    serial_println!("K12 boot healthy");

    // Main event loop — selective work on input/timer poll (no busy LLM loop)
    let mut idle: u64 = 0;
    loop {
        irq::poll();
        idle = idle.wrapping_add(1);
        if idle % 50_000 == 0 {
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
    // Never reboot on panic — halt for diagnostics (§20)
    halt()
}
