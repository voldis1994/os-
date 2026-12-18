# Changelog

## 0.4.2 — 2026-12-18

### Added
- IDT (exc 0–16) via `global_asm`; fault → serial + halt (no reboot)
- Freestanding SHA-256 + NXM1 reader with fixture parity tests
- V3 polarity store (Supported/Refuted/Conflict/Unknown)
- PCI config scan + virtio-net/e1000 NIC detect stub (K08/K09)

## 0.4.1 — 2026-12-18

### Added
- Full Cursor task package under `docs/task/` + `references/` (SHA-256 verified 242/242)
- `TRACEABILITY.tsv`, `TEST_REPORT.md`, `KNOWN_ISSUES.md`, `HARDWARE_REPORT.txt`, `BOOT_SERIAL.log`
- Host reference re-runner `tools/run_host_references.sh` (early, NX-UNIT, P1, V3 PASS on host)
- Kernel bump allocator + guest `nx::{memory,logic}` for `!learn` / `Is …?`

## 0.4.0 — 2026-12-17

### Changed
- JARVIS-style floating HUD: corner brackets (no filled square windows), arc reactor, node lists, segment gauges
- Software renderer: brackets, soft rings, alpha (no GPU shaders — bare metal by design)
- Idle loop no longer full-repaints LFB; refresh on input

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
