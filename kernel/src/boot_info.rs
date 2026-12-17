#[repr(C)]
pub struct BootInfo {
    pub magic: u32,
    pub abi_version: u16,
    pub flags: u16,
    pub total_length: u32,
    pub boot_mode: u32,
    pub e820_count: u32,
    pub e820_entry_size: u32,
    pub e820_ptr: u64,
    pub framebuffer_base: u64,
    pub framebuffer_width: u32,
    pub framebuffer_height: u32,
    pub framebuffer_pitch: u32,
    pub framebuffer_format: u32,
    pub kernel_phys_start: u64,
    pub kernel_phys_end: u64,
    pub boot_disk: u8,
}

pub const BOOTINFO_MAGIC: u32 = 0x4E58_4249; // NXBI

impl BootInfo {
    /// VBE bpp stored in `framebuffer_format` by stage2.
    pub fn framebuffer_bpp(&self) -> u32 {
        self.framebuffer_format
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct E820Entry {
    pub base: u64,
    pub length: u64,
    pub typ: u32,
    pub attrs: u32,
}
