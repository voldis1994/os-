# NEURO-X — datora pārinstalēšana (USB)

Šis IMG ir **Legacy BIOS** USB instalētājs. Tas **dzēš** izvēlētā diska saturu un ieraksta NEURO-X no **RAM payload** (nevis no ATA avota indeksa).

**Statuss:** QEMU **VM_VERIFIED** (USB→AHCI R02, auksts starts R03). Fiziskais VAIO — `NOT_RUN`.

## Windows 11

Skatiet `START_HERE_LV.txt` pakotnē `NEURO-X_GENESIS_USB_FINAL.zip`.

## Instalācija

```text
!disks
!install N
ERASE N
```

- Avots vienmēr ir boot IMG saturs RAM. To nevar izvēlēties kā mērķi.
- GPT: `!install-gpt N` tad `ERASE-GPT N`.
- Tukšs Enter / nepareizs ERASE **neraksta** diskā.

## Dev

```bash
./tools/build.sh
./tools/test_usb_ahci_install.sh
./tools/release_usb.sh
```
