# Known limitations

Release status: **DEVELOPMENT / VM_VERIFIED (I0–I1 + installer)**

| Item | Status | Notes |
|------|--------|-------|
| Legacy BIOS boot (QEMU) | PASS | Real VAIO: NOT_RUN |
| USB install IMG (64 MiB) | PASS | Flash with `dd` — see INSTALL.md |
| `!disks` / `!install` / `ERASE` | PASS | QEMU two-disk test |
| Boot from installed disk | PASS | QEMU target image |
| Enter without reboot | PASS | |
| JARVIS cyan HUD | PASS | VGA text mode |
| NX-LANG / MEMORY host tests | PASS | 10/10 |
| GPT targets | REFUSED | MBR only for now |
| UEFI | UNSUPPORTED | Spec §04 second path |
| Native USB stack | UNSUPPORTED | |
| AR9285 WiFi WPA2/DHCP | UNSUPPORTED | I2+ |
| A/B signed update packages | UNSUPPORTED | |
| 15 GiB dual runtime slots | NOT YET | Installer writes boot chain + MNXN data header |
| LLM / cloud API | FORBIDDEN | Never added |

Hardware verification on Sony VAIO VPCEH1L9E requires physical device (HARDWARE_PARTIAL until then).
