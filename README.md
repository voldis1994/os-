# NEURO-X GENESIS

Bare-metal **x86-64 AI operating system** — no LLM, no cloud AI API, no Windows/Linux as the target runtime.

Primary PC: Sony VAIO VPCEH1L9E (Legacy BIOS first). Spec: [`docs/MASTER_SPEC.md`](docs/MASTER_SPEC.md).

## Reinstall your PC (USB)

1. Build (or use CI artifact): `./tools/build.sh`
2. Flash: see **[`docs/INSTALL.md`](docs/INSTALL.md)**
3. Boot USB → `!disks` → `!install N` → `ERASE N` → power off → remove USB → boot internal disk

Installer **erases** the chosen disk. GPT disks are refused (MBR only in this build).

## Status

**VM_VERIFIED** for boot + Enter + ATA install path. **VAIO hardware: NOT_RUN.**

| Area | State |
|------|--------|
| Legacy BIOS → kernel → JARVIS HUD | PASS (QEMU) |
| USB installer → clone to 2nd disk → boot target | PASS (QEMU) |
| NX cognitive host library | PASS (unit tests) |
| WiFi / native USB / UEFI / A/B updates | UNSUPPORTED |

## Dev commands

```bash
./tools/build.sh
./tools/run_vm.sh
./tools/test_enter_vm.sh
./tools/test_install_vm.sh
```

Needs: Rust 1.83+, nasm, qemu-system-x86_64, objcopy, socat, Python 3.

## Rules

- No LLM / Transformer / Ollama / paid AI APIs.
- Incomplete features must be marked UNSUPPORTED / EXPERIMENTAL / FAILED.
- Do not claim HARDWARE_VERIFIED without VAIO logs.
