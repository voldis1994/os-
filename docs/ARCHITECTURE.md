# NEURO-X GENESIS — Architecture (I0/I1)

Status: **DEVELOPMENT** — source tree reconstructed from master spec; not a disassembly of the prior IMG.

## Layers

1. **Hardware** — x86-64, Legacy BIOS first (VAIO), UEFI later
2. **Boot** — MBR → stage2 → long mode → BootInfo → kernel
3. **NX-KERNEL** — GDT/IDT, serial, timer, PS/2 keyboard, VGA HUD
4. **NX runtime** — EVENT, LANG, MEMORY, LOGIC, GOAL, LEARN, SELF (host-tested + kernel-linked)
5. **NX-UI** — JARVIS-style cyan/black HUD; real event pulses only

## Boot disk layout (raw IMG)

| LBA | Content |
|-----|---------|
| 0 | MBR (512 B) |
| 1…63 | Stage2 |
| 64… | Kernel flat binary |

## Boot stages (serial)

`B00`…`B02` bootloader · `K00`…`K12` kernel (see MASTER_SPEC §04)

## Known scope for this milestone

- Working QEMU Legacy boot, serial log, keyboard Enter without reboot
- JARVIS HUD in VGA text mode (framebuffer path stubbed)
- NX-LANG / MEMORY unit tests on host
- AR9285 / installer / A/B update: stubs / UNSUPPORTED until later phases
