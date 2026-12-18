# NEURO-X GENESIS

Bare-metal **x86-64 AI operating system** — no LLM, no cloud AI API, no Windows/Linux as the target runtime.

Primary PC: Sony VAIO VPCEH1L9E (Legacy BIOS first). Spec: [`docs/MASTER_SPEC.md`](docs/MASTER_SPEC.md). Acceptance: [`docs/ACCEPTANCE_LV.md`](docs/ACCEPTANCE_LV.md).

## Viena lejupielāde (Windows 11)

**Pārbaudītais laidienis:** [usb-final-e19654c](https://github.com/voldis1994/os-/releases/tag/usb-final-e19654c)

- ZIP: [NEURO-X_GENESIS_USB_FINAL.zip](https://github.com/voldis1994/os-/releases/download/usb-final-e19654c/NEURO-X_GENESIS_USB_FINAL.zip)
- ZIP SHA-256: `5c3a5a5ac1a6ae686d7615357b5fd8f6a69a5b42b996a95f8b4b5bf05837ea7e`
- IMG SHA-256: `d7bea3ada8fcd2d19ebb378e13b680245a293e4d24055afe31b131d15e6a5285`
- Avots: `e19654c8846195e1f73c0b44ab126a68876ccb95`

Izpakojiet → `Get-FileHash` → ierakstiet IMG kā RAW/DD → Legacy BIOS → Live diagnostika → rezerves kopija → `!install N` / `ERASE N` → izņemiet USB → startējiet no diska. **Kompilācija īpašniekam nav vajadzīga.**

**Atsaukts:** `usb-final-b96c2ae` / IMG `45faa4fd…` — nav FINAL (Live/reinstall regresijas).

## Ierobežojumi

- **VM_VERIFIED** (USB→AHCI, Live no-write, tīra pārinstalācija, experience 10k). **VAIO: NOT_RUN.**
- WiFi AR9285: **UNSUPPORTED** (nav PASS).
- Pilns HTTPS sertifikātu ķēdes / holdout mācība: PARTIAL — skat. ZIP `KNOWN_ISSUES_LV.md`.

## Status

| Area | State |
|------|--------|
| Legacy BIOS → kernel → JARVIS HUD | PASS (QEMU) |
| Live USB neraksta, ja diskā jau ir NX | PASS (`test_usb_return`) |
| Tīra pārinstalācija dzēš vecos faktus | PASS (`test_usb_return`) |
| USB installer → AHCI → cold boot | PASS (QEMU) |
| NX cognitive host library | PASS (unit tests) |
| WiFi / UEFI / A/B UPDATE.NXU | UNSUPPORTED / NAV |

## Dev commands

```bash
./tools/build.sh
./tools/test_usb_return.py artifacts/NEURO-X_GENESIS_INSTALL.img out/usb-return
./tools/release_usb.sh
./tools/verify_all.sh
```

Needs: Rust 1.83+, nasm, qemu-system-x86_64, objcopy, socat, Python 3.11+.

## Rules

- No LLM / Transformer / Ollama / paid AI APIs.
- Incomplete features must be marked UNSUPPORTED / EXPERIMENTAL / FAILED.
- Do not claim HARDWARE_VERIFIED without VAIO logs.
