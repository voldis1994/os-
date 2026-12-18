# TEST_REPORT_LV — NEURO-X GENESIS USB FINAL

- Git: `fdf505b08f216c6799074102b4cb79a2763aa2b7` (`cursor/usb-final-release-1a64`)
- IMG SHA-256: `1f1a50b4201e958dfdb3c0de04aa77062733a10ade60fe62402f428eeeff1649`
- Izmērs: 16777216 baiti
- Laiks (UTC): 2026-12-18T09:56:22Z

## Vārtu kopsavilkums
```
PASS R01_enter
PASS R01_install_ide
PASS R02_usb_ahci
PASS R01_e1000
PASS R03
PASS R06_nonic_boot
```

## R01
- `cargo test -p nx` + `./tools/build.sh` — skat. logs/build.log
- Enter / IDE install — PASS

## R02
- USB (UHCI usb-storage) + AHCI mērķis — PASS (logs/R02_usb_ahci.log)
- Pilna sektora verifikācija pret RAM payload

## R03
- 3 auksti starti no instalētā AHCI diska — PASS

## R04–R05
- Daļēji: GPT ceļš `!install-gpt` + ERASE-GPT; IO kļūdas aptur rakstīšanu
- Detalizēti bojājumu injekcijas testi — turpināmi

## R06
- Boot bez NIC — PASS (logs/r06_nonic.log)

## R07 / R08
- R07 PARTIAL (skat. KNOWN_ISSUES_LV.md)
- R08 NOT_RUN — HARDWARE_VERIFIED aizliegts bez fiziskiem žurnāliem

UPDATE.NXU: nav
