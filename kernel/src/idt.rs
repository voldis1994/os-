//! Minimal x86_64 IDT via global_asm — exceptions → serial + halt (no reboot).

use crate::serial_println;
use core::arch::{asm, global_asm};
use core::mem::size_of;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    off_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    off_mid: u16,
    off_high: u32,
    zero: u32,
}

#[repr(C, packed)]
struct IdtPtr {
    limit: u16,
    base: u64,
}

static mut IDT: [IdtEntry; 256] = [IdtEntry {
    off_low: 0,
    selector: 0,
    ist: 0,
    type_attr: 0,
    off_mid: 0,
    off_high: 0,
    zero: 0,
}; 256];

static mut IDT_PTR: IdtPtr = IdtPtr { limit: 0, base: 0 };

#[repr(C)]
struct IsrFrame {
    vec: u64,
    err: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
}

global_asm!(
    r#"
.macro ISR_NOERR n
.global isr\n
isr\n:
    push 0
    push \n
    jmp isr_common
.endm

.macro ISR_ERR n
.global isr\n
isr\n:
    push \n
    jmp isr_common
.endm

ISR_NOERR 0
ISR_NOERR 1
ISR_NOERR 2
ISR_NOERR 3
ISR_NOERR 4
ISR_NOERR 5
ISR_NOERR 6
ISR_NOERR 7
ISR_ERR 8
ISR_NOERR 9
ISR_ERR 10
ISR_ERR 11
ISR_ERR 12
ISR_ERR 13
ISR_ERR 14
ISR_NOERR 15
ISR_NOERR 16

.global isr_common
isr_common:
    push rax
    push rcx
    push rdx
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    lea rdi, [rsp + 72]
    call exception_dispatch
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rax
    add rsp, 16
    iretq
"#
);

extern "C" {
    fn isr0();
    fn isr1();
    fn isr2();
    fn isr3();
    fn isr4();
    fn isr5();
    fn isr6();
    fn isr7();
    fn isr8();
    fn isr9();
    fn isr10();
    fn isr11();
    fn isr12();
    fn isr13();
    fn isr14();
    fn isr15();
    fn isr16();
}

#[no_mangle]
extern "C" fn exception_dispatch(frame: *const IsrFrame) {
    let f = unsafe { &*frame };
    serial_println!(
        "EXC vec={} err={:#x} rip={:#x} cr2={:#x}",
        f.vec,
        f.err,
        f.rip,
        read_cr2()
    );
    serial_println!("EXC halt (no reboot)");
    loop {
        unsafe { asm!("hlt") }
    }
}

fn read_cr2() -> u64 {
    let v: u64;
    unsafe {
        asm!("mov {}, cr2", out(reg) v);
    }
    v
}

fn set_raw(vec: usize, handler: unsafe extern "C" fn()) {
    let addr = handler as usize as u64;
    unsafe {
        IDT[vec] = IdtEntry {
            off_low: (addr & 0xFFFF) as u16,
            selector: 0x08,
            ist: 0,
            type_attr: 0x8E,
            off_mid: ((addr >> 16) & 0xFFFF) as u16,
            off_high: ((addr >> 32) & 0xFFFF_FFFF) as u32,
            zero: 0,
        };
    }
}

pub fn init() {
    set_raw(0, isr0);
    set_raw(1, isr1);
    set_raw(2, isr2);
    set_raw(3, isr3);
    set_raw(4, isr4);
    set_raw(5, isr5);
    set_raw(6, isr6);
    set_raw(7, isr7);
    set_raw(8, isr8);
    set_raw(9, isr9);
    set_raw(10, isr10);
    set_raw(11, isr11);
    set_raw(12, isr12);
    set_raw(13, isr13);
    set_raw(14, isr14);
    set_raw(15, isr15);
    set_raw(16, isr16);

    unsafe {
        IDT_PTR = IdtPtr {
            limit: (size_of::<[IdtEntry; 256]>() - 1) as u16,
            base: &raw const IDT as u64,
        };
        asm!("lidt [{}]", in(reg) &raw const IDT_PTR, options(readonly, nostack, preserves_flags));
    }
    serial_println!("K01b IDT loaded (exc 0-16)");
}
