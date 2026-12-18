# NEURO-X GENESIS

Bare-metal **x86-64 AI operating system** — no LLM, no cloud AI API, no Windows/Linux as the target runtime.

Primary PC: Sony VAIO VPCEH1L9E (Legacy BIOS first). Spec: [`docs/MASTER_SPEC.md`](docs/MASTER_SPEC.md). Acceptance: [`docs/ACCEPTANCE_LV.md`](docs/ACCEPTANCE_LV.md).

## Viena lejupielāde (Windows 11)

**Pārbaudītais laidienis:** [usb-final-088a2f2](https://github.com/voldis1994/os-/releases/tag/usb-final-088a2f2)

- ZIP: [NEURO-X_GENESIS_USB_FINAL.zip](https://github.com/voldis1994/os-/releases/download/usb-final-088a2f2/NEURO-X_GENESIS_USB_FINAL.zip)
- ZIP SHA-256: `f786d60d712b226f5d348f98be2f94867fbc659282703186890c6cd759dc7d82`
- IMG SHA-256: `a1ff3b33094961c994259c8f02ebea3cb179e1ee156edd7d23d179b93b72c74e`
- Avots: `088a2f29438ee0608181a37a3f006fe224abb86d`

Izpakojiet → `Get-FileHash` → ierakstiet IMG kā RAW/DD → Legacy BIOS → Live diagnostika → rezerves kopija → `!install N` / `ERASE N` → izņemiet USB → startējiet no diska. **Kompilācija īpašniekam nav vajadzīga.**

**Atsaukti:** `usb-final-b96c2ae` (`45faa4fd…`) un `usb-final-e19654c` — nav aktuālais FINAL.

## Ierobežojumi

- **VM_VERIFIED** (USB→AHCI, Live no-write, tīra pārinstalācija, experience 10k, E820 heap). **VAIO: NOT_RUN.**
- WiFi AR9285: **UNSUPPORTED** (nav PASS).
- Pilns HTTPS sertifikātu ķēdes / holdout mācība: PARTIAL — skat. ZIP `KNOWN_ISSUES_LV.md`.

## Status

| Area | State |
|------|--------|
| Legacy BIOS → kernel → JARVIS HUD | PASS (QEMU) |
| Live USB neraksta, ja diskā jau ir NX | PASS (`test_usb_return`) |
| Tīra pārinstalācija dzēš vecos faktus | PASS (`test_usb_return`) |
| E820 heap (bez 32 MiB griestiem) | PASS |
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
