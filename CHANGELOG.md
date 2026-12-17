# Changelog

## 0.2.0 — 2026-12-17

### Added
- ATA PIO identify/read/write (primary+secondary)
- Destructive installer: `!disks`, `!install N`, confirm with `ERASE N`
- Clones boot chain to target; sets `NIXN`; writes `MNXN` data header; refuses GPT
- USB `NEURO-X_GENESIS_INSTALL.img` + `docs/INSTALL.md` (PC reinstall path)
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
