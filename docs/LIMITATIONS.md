# Known limitations (I0/I1 release)

| Item | Status | Notes |
|------|--------|-------|
| Legacy BIOS boot (QEMU) | IMPLEMENTED | Real VAIO: NOT_RUN |
| UEFI/GPT | UNSUPPORTED | Spec §04 second path |
| Enter without reboot | IMPLEMENTED | Regression tests in VM |
| VGA text JARVIS HUD | IMPLEMENTED | Linear VBE FB: EXPERIMENTAL stub |
| Native USB stack | UNSUPPORTED | Spec §06 |
| AR9285 WiFi | UNSUPPORTED | Needs hardware T07 |
| Full TCP/TLS/HTTP | UNSUPPORTED | VM virtio later (I2) |
| A/B update + installer wipe | PARTIAL | Image build only; destructive install UI later |
| LLM / cloud API | FORBIDDEN | Never added |
| Prior GENESIS IMG source | N/A | Reimplemented; not claimed as original asm |

Hardware verification on Sony VAIO VPCEH1L9E requires physical device access (HARDWARE_PARTIAL until then).
