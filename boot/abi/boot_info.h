/* BootInfo ABI v1 — shared conceptually with Rust `boot_info.rs` */
#ifndef NX_BOOT_INFO_H
#define NX_BOOT_INFO_H

#include <stdint.h>

#define NX_BOOTINFO_MAGIC 0x4E584249u /* 'NXBI' */

struct nx_e820_entry {
    uint64_t base;
    uint64_t length;
    uint32_t type;
    uint32_t attrs;
} __attribute__((packed));

struct nx_boot_info {
    uint32_t magic;
    uint16_t abi_version;
    uint16_t flags;
    uint32_t total_length;
    uint32_t boot_mode; /* 1 = legacy BIOS */
    uint32_t e820_count;
    uint32_t e820_entry_size;
    uint64_t e820_ptr;
    uint64_t framebuffer_base;
    uint32_t framebuffer_width;
    uint32_t framebuffer_height;
    uint32_t framebuffer_pitch;
    uint32_t framebuffer_format; /* 0 = none / text */
    uint64_t kernel_phys_start;
    uint64_t kernel_phys_end;
    uint8_t boot_disk;
    uint8_t reserved0[7];
    uint8_t manifest_sha256[32];
} __attribute__((packed));

#endif
