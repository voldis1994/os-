# KNOWN_ISSUES — NEURO-X GENESIS

Status vocabulary: `OPEN`, `MITIGATED`, `UNSUPPORTED`, `NOT_RUN`.

| ID | Issue | Status | Notes |
|---|---|---|---|
| F01 | Enter causes reboot | MITIGATED | Empty Enter never reboots; QEMU `test_enter_vm.sh` PASS. Full IDT/exception path still missing. |
| F02 | WiFi lost after reboot | UNSUPPORTED | No AR9285 driver; VAIO NOT_RUN. |
| F03 | Host DNS / public web 0/6 | UNSUPPORTED | No bare-metal DNS/TCP/TLS yet. |
| F04 | Bootable V1–V11 integration | OPEN | Host `nx` stubs only; NXM formats not imported into kernel. |
| F05–F12 | Logic/browser/autonomous gaps | OPEN | See task D; references present, kernel ports missing. |
| F13 | Memory is simulated not SSD | OPEN | ATA installer exists; knowledge store is still RAM/`std` host. |
| F14 | Physical impulse claims | MITIGATED | UI/docs mark digital-only; early tests set `physical_measurement: false`. |
| F15 | No AGI claim | MITIGATED | Explicit non-claim in reports. |
| K01 | Soft-render HUD slow | MITIGATED | Idle full-repaint disabled; redraw on input. |
| K02 | Bitmap 8×8 font | OPEN | Limits JARVIS visual fidelity vs Rainmeter refs. |
| K03 | No heap allocator in kernel | MITIGATED | 1 MiB bump allocator; no free / no general page allocator. |
| K04 | GPT disks refused by installer | OPEN | By design until GPT writer exists. |
| K05 | Kernel unused nx cognitive crates | MITIGATED | `memory`+`logic` wired via `alloc`; pattern/goal still host-only. |

| USB-SRC | Install from ATA source index | MITIGATED | RAM payload (embed MBR/stage2 + live kernel); USB→AHCI R02 PASS |
| NET-BLOCK | Blocking net::init before input | MITIGATED | Stepwise background net after K12 |
| AHCI | No AHCI driver | MITIGATED | Minimal AHCI IDENTIFY/R/W; QEMU R02/R03 PASS |
| R08 | Physical VAIO | NOT_RUN | HARDWARE_VERIFIED forbidden without logs |

Root HEAD at task import: `882a8e009b77b7f877016353ba30e2b9d0d28b2b`.
