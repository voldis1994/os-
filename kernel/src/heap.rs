//! Page freelist + first-fit heap over verified E820 usable RAM.
//! Replaces one-way bump: blocks can be freed and reused under load.

use crate::boot_info::{BootInfo, E820Entry};
use crate::serial_println;
use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

/// Low memory, kernel image, and DMA rings stay reserved.
const RESERVE_BELOW: u64 = 4 * 1024 * 1024;
/// Stage2 identity-maps the first 4 GiB with 2 MiB pages — heap stays inside that map.
const IDENTITY_TOP: u64 = 4 * 1024 * 1024 * 1024;
/// Always leave a little unused headroom in the chosen E820 window.
const HEAP_TAIL_RESERVE: u64 = 16 * 1024 * 1024;
const PAGE: u64 = 4096;
const HEADER: usize = 16; // size:u64 + next/magic

struct FreeHdr {
    size: usize,
    next: *mut FreeHdr,
}

struct HeapState {
    base: u64,
    end: u64,
    free_list: *mut FreeHdr,
    used_bytes: usize,
    capacity: usize,
    inited: bool,
}

struct Heap(UnsafeCell<HeapState>);
unsafe impl Sync for Heap {}

#[global_allocator]
static ALLOC: Heap = Heap(UnsafeCell::new(HeapState {
    base: 0,
    end: 0,
    free_list: ptr::null_mut(),
    used_bytes: 0,
    capacity: 0,
    inited: false,
}));

/// Initialize heap from E820 type-1 ranges. Safe to call once before first `alloc`.
pub fn init(bi: &BootInfo) -> (usize, usize) {
    let st = unsafe { &mut *ALLOC.0.get() };
    if st.inited {
        return (st.used_bytes, st.capacity);
    }

    let kern_lo = if bi.kernel_phys_start != 0 {
        bi.kernel_phys_start
    } else {
        0x100000
    };
    let kern_hi = if bi.kernel_phys_end > kern_lo {
        align_up(bi.kernel_phys_end, PAGE)
    } else {
        // Flat kernel image ≤ 256 KiB at 1 MiB; leave 2 MiB for BSS growth.
        0x100000 + 2 * 1024 * 1024
    };

    let fb_lo = bi.framebuffer_base;
    let fb_hi = if bi.framebuffer_base != 0 && bi.framebuffer_pitch != 0 {
        fb_lo + (bi.framebuffer_pitch as u64) * (bi.framebuffer_height as u64)
    } else {
        0
    };

    let mut best_base = 0u64;
    let mut best_len = 0u64;

    if bi.e820_ptr != 0 && bi.e820_count != 0 {
        let entries = unsafe {
            core::slice::from_raw_parts(bi.e820_ptr as *const E820Entry, bi.e820_count as usize)
        };
        for e in entries {
            if e.typ != 1 || e.length < PAGE {
                continue;
            }
            let mut lo = align_up(e.base, PAGE);
            let mut hi = align_down(e.base.saturating_add(e.length), PAGE);
            // Only use identity-mapped physical RAM.
            if lo >= IDENTITY_TOP {
                continue;
            }
            hi = hi.min(IDENTITY_TOP);
            if hi <= lo {
                continue;
            }
            // Carve out reserved windows.
            lo = lo.max(RESERVE_BELOW);
            if lo < kern_hi && hi > kern_lo {
                // Prefer the larger fragment above the kernel.
                let above_lo = kern_hi.max(lo);
                if hi > above_lo {
                    consider(above_lo, hi, fb_lo, fb_hi, &mut best_base, &mut best_len);
                }
                let below_hi = kern_lo.min(hi);
                if below_hi > lo {
                    consider(lo, below_hi, fb_lo, fb_hi, &mut best_base, &mut best_len);
                }
                continue;
            }
            consider(lo, hi, fb_lo, fb_hi, &mut best_base, &mut best_len);
        }
    }

    if best_len < 64 * 1024 {
        // Fallback: static .bss arena so early alloc still works.
        fallback_bss(st);
        serial_println!(
            "K02c heap FALLBACK bss cap={} KiB",
            st.capacity / 1024
        );
        return (st.used_bytes, st.capacity);
    }

    // Use the largest E820 usable fragment (identity-mapped); keep a small tail free.
    let len = if best_len > HEAP_TAIL_RESERVE + 64 * 1024 {
        best_len - HEAP_TAIL_RESERVE
    } else {
        best_len
    };
    st.base = best_base;
    st.end = best_base + len;
    st.capacity = len as usize;
    st.used_bytes = 0;
    unsafe {
        let hdr = best_base as *mut FreeHdr;
        (*hdr).size = len as usize;
        (*hdr).next = ptr::null_mut();
        st.free_list = hdr;
    }
    st.inited = true;
    serial_println!(
        "K02c heap E820 base={:#x} cap={} KiB",
        st.base,
        st.capacity / 1024
    );
    (st.used_bytes, st.capacity)
}

fn consider(lo: u64, hi: u64, fb_lo: u64, fb_hi: u64, best_base: &mut u64, best_len: &mut u64) {
    let a = lo;
    let b = hi;
    if fb_hi > fb_lo && a < fb_hi && b > fb_lo {
        // Split around framebuffer; take larger side.
        let left = if fb_lo > a { fb_lo - a } else { 0 };
        let right = if b > fb_hi { b - fb_hi } else { 0 };
        if left >= right && left > *best_len {
            *best_base = a;
            *best_len = left;
        } else if right > *best_len {
            *best_base = fb_hi;
            *best_len = right;
        }
        return;
    }
    let len = b.saturating_sub(a);
    if len > *best_len {
        *best_base = a;
        *best_len = len;
    }
}

fn fallback_bss(st: &mut HeapState) {
    static mut BSS: [u8; 1024 * 1024] = [0; 1024 * 1024];
    let base = unsafe { BSS.as_mut_ptr() as u64 };
    let len = unsafe { BSS.len() };
    st.base = base;
    st.end = base + len as u64;
    st.capacity = len;
    st.used_bytes = 0;
    unsafe {
        let hdr = base as *mut FreeHdr;
        (*hdr).size = len;
        (*hdr).next = ptr::null_mut();
        st.free_list = hdr;
    }
    st.inited = true;
}

pub fn used() -> usize {
    unsafe { (*ALLOC.0.get()).used_bytes }
}

pub fn capacity() -> usize {
    unsafe { (*ALLOC.0.get()).capacity }
}

pub fn free_bytes() -> usize {
    let st = unsafe { &*ALLOC.0.get() };
    st.capacity.saturating_sub(st.used_bytes)
}

unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let st = &mut *self.0.get();
        if !st.inited {
            return ptr::null_mut();
        }
        let align = layout.align().max(8);
        let need = align_up_usize(layout.size().max(1) + HEADER, align.max(HEADER));
        let mut prev: *mut FreeHdr = ptr::null_mut();
        let mut cur = st.free_list;
        while !cur.is_null() {
            let sz = (*cur).size;
            let block = cur as usize;
            let data = align_up_usize(block + HEADER, align);
            let start = data - HEADER;
            let end = start + need;
            if end <= block + sz {
                let next = (*cur).next;
                let before = start - block;
                let after = (block + sz).saturating_sub(end);
                // Unlink cur; reinsert before/after fragments.
                if !prev.is_null() {
                    (*prev).next = next;
                } else {
                    st.free_list = next;
                }
                if before >= HEADER + 32 {
                    let frag = block as *mut FreeHdr;
                    (*frag).size = before;
                    (*frag).next = st.free_list;
                    st.free_list = frag;
                }
                if after >= HEADER + 32 {
                    let frag = end as *mut FreeHdr;
                    (*frag).size = after;
                    (*frag).next = st.free_list;
                    st.free_list = frag;
                }
                let hdr = start as *mut FreeHdr;
                (*hdr).size = need;
                (*hdr).next = ptr::null_mut();
                st.used_bytes = st.used_bytes.saturating_add(need);
                return data as *mut u8;
            }
            prev = cur;
            cur = (*cur).next;
        }
        ptr::null_mut()
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        if ptr.is_null() {
            return;
        }
        let st = &mut *self.0.get();
        let data = ptr as usize;
        let start = data - HEADER;
        let hdr = start as *mut FreeHdr;
        let size = (*hdr).size;
        if size < HEADER || (start as u64) < st.base || (start as u64) + size as u64 > st.end {
            return;
        }
        st.used_bytes = st.used_bytes.saturating_sub(size);
        (*hdr).next = st.free_list;
        st.free_list = hdr;
        coalesce(st);
    }
}

unsafe fn coalesce(st: &mut HeapState) {
    // Sort free list by address then merge adjacent — O(n^2) OK for Genesis.
    if st.free_list.is_null() {
        return;
    }
    // Bubble-sort by address
    let mut swapped = true;
    while swapped {
        swapped = false;
        let mut prev: *mut FreeHdr = ptr::null_mut();
        let mut cur = st.free_list;
        while !cur.is_null() && !(*cur).next.is_null() {
            let n = (*cur).next;
            if (cur as usize) > (n as usize) {
                (*cur).next = (*n).next;
                (*n).next = cur;
                if prev.is_null() {
                    st.free_list = n;
                } else {
                    (*prev).next = n;
                }
                prev = n;
                swapped = true;
            } else {
                prev = cur;
                cur = n;
            }
        }
    }
    let mut cur = st.free_list;
    while !cur.is_null() && !(*cur).next.is_null() {
        let n = (*cur).next;
        let cur_end = (cur as usize) + (*cur).size;
        if cur_end == n as usize {
            (*cur).size += (*n).size;
            (*cur).next = (*n).next;
        } else {
            cur = n;
        }
    }
}

fn align_up(v: u64, a: u64) -> u64 {
    (v + a - 1) & !(a - 1)
}
fn align_down(v: u64, a: u64) -> u64 {
    v & !(a - 1)
}
fn align_up_usize(v: usize, a: usize) -> usize {
    (v + a - 1) & !(a - 1)
}
