# Changelog

## 0.4.0 — 2026-12-17

### Changed
- Modern desktop layout: app bar, glass-style rounded cards, soft glow core, Ask field
- Software renderer: alpha blend, soft rings, banded gradient (no GPU shaders)
- Idle loop no longer full-repaints LFB (avoids torn frames); refresh on input

## 0.3.0 — 2026-12-17

### Added
- VBE linear framebuffer desktop (1024×768 cyan HUD)
- JARVIS-style working desk: arc core, RAM gauge, brain nodes, OPS/SYSTEM panels, ASK console
- Real data only (CPU vendor, RAM MiB, disks, keys, ticks, install commands)

## 0.2.0 — 2026-12-17

### Added
- ATA PIO identify/read/write (primary+secondary)
- Destructive installer: `!disks`, `!install N`, confirm with `ERASE N`
- USB install IMG + `docs/INSTALL.md`
- QEMU two-disk install test + boot-from-target verification
- Fixed `RUSTFLAGS` leak that crashed host `cargo test`

### Not yet
- AR9285 WPA2/DHCP, native USB, UEFI, signed A/B updates, 15 GiB dual slots

## 0.1.0 — 2026-12-17

### Added
- Reproducible source tree from MASTER_SPEC (I0)
- Legacy BIOS MBR + stage2 long-mode loader with BootInfo ABI
- Freestanding Rust kernel: serial, VGA JARVIS HUD, PS/2 poll keyboard, console
- NX crate: EVENT, LANG, MEMORY, LOGIC, GOAL, PATTERN (host tests)
- QEMU smoke: boot through K12; Enter regression without reboot
