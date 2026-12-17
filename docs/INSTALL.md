# NEURO-X — datora pārinstalēšana (USB)

Šis IMG ir **Legacy BIOS** USB instalētājs. Tas **dzēš** izvēlētā diska saturu un ieraksta NEURO-X.

**Statuss:** QEMU verificēts. Fiziskais VAIO — `NOT_RUN` līdz tu palaid un atsūti logus.

## 1. Flash USB (Linux)

```bash
# Aizvieto /dev/sdX ar savu USB (NE iekšējo disku!)
sudo dd if=artifacts/NEURO-X_GENESIS_INSTALL.img of=/dev/sdX bs=4M status=progress conv=fsync
```

Windows: izmanto Rufus (DD režīms) vai `balenaEtcher` ar raw IMG.

## 2. Boot no USB

1. Ievieto USB VAIO.
2. BIOS: Legacy/CSM ieslēgts, boot no USB.
3. Jāparādās JARVIS ciāna HUD: `NEURO-X GENESIS`.

## 3. Instalācija uz iekšējā diska

Konsolē (ASK>):

```text
!disks
!install 1
ERASE 1
```

- `!disks` — ATA disku saraksts ar modeli un MiB.
- `!install N` — N ir **iekšējais** disks (ne USB).
- Apstiprinājums **tieši** `ERASE N` (citādi atcelts).
- GPT mērķi tiek **atteikti** (pagaidām tikai MBR).

Pēc `INSTALL COMPLETE`:

1. Izslēdz datoru.
2. Izņem USB.
3. Boot no iekšējā diska.

## 4. QEMU pārbaude (dev)

```bash
./tools/build.sh
./tools/test_install_vm.sh
```

## Brīdinājumi

- Visi dati uz mērķa diska tiek zaudēti.
- WiFi (AR9285), native USB un UEFI šajā build vēl `UNSUPPORTED`.
- Ja kaut kas nebootējas: paturi USB, boot no USB, skaties serial/HUD kļūdas.
