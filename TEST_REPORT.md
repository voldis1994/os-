# TEST_REPORT — NEURO-X GENESIS

**Date:** 2026-12-18 (UTC)  
**Repo:** https://github.com/voldis1994/os-  
**Branch:** `cursor/neuro-x-genesis-i0-i1-1a64`  
**Latest HEAD:** see git; task import was `882a8e0`; continuous C-sequence work ongoing  
**Task package:** `docs/task/NEURO-X_CURSOR_FULL_TASK.md` (rev 2.0)

## Summary (honest)

| Layer | Result |
|---|---|
| Build + bootable IMG | PASS |
| QEMU boot K12 + JARVIS HUD | PASS |
| Enter regression | PASS |
| Installer 2-disk | PASS |
| Reference SHA-256 (242 files) | PASS |
| Host `cargo test -p nx` (10) | PASS |
| Host early / NX-UNIT / P1 / V3 re-run | PASS (host only) |
| Guest NX-MEMORY + NX-LOGIC (!learn / Is…?) | PASS (RAM, not NXM) |
| V1–V11 NXM import + full parity | FAIL / UNSUPPORTED |
| NX-NET / public web / AR9285 | UNSUPPORTED / NOT_RUN |
| Physical VAIO | NOT_RUN |

This is **not** Definition of Done for task sections E5–E7. Delivery so far: bootable cyan HUD OS + installer + reference import + traceability.

## Commands and evidence

```text
bash tools/verify_references.sh          # 242/242 OK
bash tools/build.sh
bash tools/test_enter_vm.sh              # PASS
bash tools/test_install_vm.sh            # PASS
cargo test -p nx                         # 10 passed
bash tools/run_host_references.sh        # host re-runs → artifacts/host_reference_rerun/
```

Serial boot marker file: `BOOT_SERIAL.log` (K00…K12).  
Install IMG checksum: see `SHA256SUMS` / `artifacts/NEURO-X_GENESIS_INSTALL.img.sha256`.

## Host reference notes

- Re-runs copy experiments out of `references/` so fixture SHA remain stable.
- Historical `RESULTS.txt` are prior host measurements — not new kernel PASS.
- NX-UNIT re-run reported `full_wave_sha256_match: true` (host, ~20s).

## Next code priorities (C sequence)

1. Kernel heap (`alloc`) + wire `nx` memory/logic into guest console  
2. NXM1/NXM2 importer + disk persistence  
3. IDT + real IRQs  
4. virtio-net / e1000 + DNS/TCP (QEMU)  
5. Minimal NX-WEB (HTTP text + links) before WiFi  
6. V3–V9 algorithm ports with host parity tests  

## Non-claims

No AGI, no physical impulse measurements, no public-internet PASS, no VAIO WiFi PASS.
