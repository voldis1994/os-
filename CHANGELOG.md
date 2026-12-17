# Changelog

## 0.1.0 — 2026-12-17

### Added
- Reproducible source tree from MASTER_SPEC (I0)
- Legacy BIOS MBR + stage2 long-mode loader with BootInfo ABI
- Freestanding Rust kernel: serial, VGA JARVIS HUD, PS/2 poll keyboard, console
- NX crate: EVENT ring, LANG codec, MEMORY/LOGIC/GOAL/PATTERN (host tests)
- `tools/build.sh`, `image.py`, `run_vm.sh`, `test_enter_vm.sh`
- QEMU smoke: boot through K12; Enter regression without reboot

### Root causes addressed vs prior IMG
- Prior binary had no compilable source → full reimplementation
- Enter/reboot risk → panic/halt policy; Enter never maps to reset; explicit `system reboot` only
- Empty Part0 / incomplete network in old IMG → documented UNSUPPORTED until I2+

### Not in this release
- AR9285 WPA2/DHCP, native USB, UEFI, A/B update package signing, destructive disk installer UI
