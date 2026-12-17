# NEURO-X GENESIS

Bare-metal **x86-64 AI operating system** — no LLM, no cloud AI API, no Windows/Linux runtime on the target.

Primary target: Sony VAIO VPCEH1L9E (Legacy BIOS first). Spec: [`docs/MASTER_SPEC.md`](docs/MASTER_SPEC.md).

## Status

**DEVELOPMENT / VM_VERIFIED (partial I0–I1)**

| Area | State |
|------|--------|
| Legacy BIOS boot → long mode → kernel | PASS (QEMU) |
| Serial boot markers B00…K12 | PASS |
| JARVIS cyan HUD (VGA text) | PASS (QEMU) |
| Enter without reboot | PASS (QEMU poll keyboard path) |
| NX-LANG / MEMORY / LOGIC host tests | PASS |
| AR9285 WiFi / USB / installer wipe | UNSUPPORTED (later phases) |
| Physical VAIO | NOT_RUN |

## Quick start (dev host)

```bash
./tools/build.sh
./tools/run_vm.sh          # serial → artifacts/qemu_serial.log
./tools/test_enter_vm.sh   # Enter regression
```

Requirements: `rustc`/`cargo` (1.83+), `nasm`, `qemu-system-x86_64`, `objcopy`, `socat` (for Enter test), Python 3.

## Layout

See `docs/ARCHITECTURE.md`. Cognitive core lives in `nx/` (host-tested). Kernel is freestanding Rust + NASM boot.

## Rules

- Do not add LLM / Transformer / Ollama / paid AI APIs.
- Do not claim HARDWARE_VERIFIED without VAIO logs.
- Mark incomplete drivers `UNSUPPORTED` / `EXPERIMENTAL` / `FAILED`.
