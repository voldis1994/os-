pub fn vendor() -> [u8; 12] {
    let mut out = [0u8; 12];
    unsafe {
        let mut ebx: u32;
        let mut ecx: u32;
        let mut edx: u32;
        core::arch::asm!(
            "push rbx",
            "cpuid",
            "mov {ebx:e}, ebx",
            "pop rbx",
            inout("eax") 0u32 => _,
            ebx = out(reg) ebx,
            out("ecx") ecx,
            out("edx") edx,
            options(preserves_flags),
        );
        out[0..4].copy_from_slice(&ebx.to_le_bytes());
        out[4..8].copy_from_slice(&edx.to_le_bytes());
        out[8..12].copy_from_slice(&ecx.to_le_bytes());
    }
    out
}
