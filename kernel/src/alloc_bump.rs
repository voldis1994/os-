//! Tiny bump allocator for freestanding `alloc` (NX-MEMORY in guest).

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr;

/// 1 MiB heap in .bss — enough for early facts, not V11 import.
const HEAP_SIZE: usize = 1024 * 1024;
static mut HEAP: [u8; HEAP_SIZE] = [0; HEAP_SIZE];

struct Bump {
    offset: UnsafeCell<usize>,
}

unsafe impl Sync for Bump {}

unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(8);
        let size = layout.size();
        let off = *self.offset.get();
        let aligned = (off + align - 1) & !(align - 1);
        if aligned.checked_add(size).map(|end| end > HEAP_SIZE).unwrap_or(true) {
            return ptr::null_mut();
        }
        *self.offset.get() = aligned + size;
        HEAP.as_mut_ptr().add(aligned)
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {
        // bump: no free (OK for Genesis session facts)
    }
}

#[global_allocator]
static ALLOC: Bump = Bump {
    offset: UnsafeCell::new(0),
};

pub fn used() -> usize {
    unsafe { *ALLOC.offset.get() }
}

pub fn capacity() -> usize {
    HEAP_SIZE
}
