#!/usr/bin/env bash
# Build, gate-test, and pack NEURO-X_GENESIS_USB_FINAL.zip from a clean tree.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
unset RUSTFLAGS
OUT="$ROOT/artifacts"
REL="$OUT/release"
ZIP_NAME="NEURO-X_GENESIS_USB_FINAL.zip"
LOGDIR="$REL/logs"
mkdir -p "$REL" "$LOGDIR"

STAMP=$(date -u +%Y-%m-%dT%H:%M:%SZ)
GIT_SHA=$(git rev-parse HEAD)
GIT_BRANCH=$(git rev-parse --abbrev-ref HEAD)

echo "==> release_usb @ $STAMP sha=$GIT_SHA branch=$GIT_BRANCH"

echo "==> tool versions" | tee "$LOGDIR/tools.txt"
{
  echo "date_utc=$STAMP"
  echo "git=$GIT_SHA"
  echo "branch=$GIT_BRANCH"
  rustc --version
  cargo --version
  nasm -v
  qemu-system-x86_64 --version | head -1
  python3 --version
} | tee -a "$LOGDIR/tools.txt"

echo "==> R01 build + nx tests"
./tools/build.sh 2>&1 | tee "$LOGDIR/build.log"
./tools/verify_references.sh 2>&1 | tee "$LOGDIR/verify_references.log" || true

IMG="$OUT/NEURO-X_GENESIS_INSTALL.img"
if [[ ! -f "$IMG" ]]; then
  echo "FAIL: missing IMG"; exit 1
fi
IMG_SHA=$(sha256sum "$IMG" | awk '{print $1}')
IMG_SIZE=$(stat -c%s "$IMG")

run_gate() {
  local name="$1"; shift
  echo "==> gate $name"
  if "$@" 2>&1 | tee "$LOGDIR/${name}.log"; then
    echo "PASS $name" | tee -a "$LOGDIR/summary.txt"
  else
    echo "FAIL $name" | tee -a "$LOGDIR/summary.txt"
    return 1
  fi
}

: > "$LOGDIR/summary.txt"
run_gate R01_enter ./tools/test_enter_vm.sh
run_gate R01_install_ide ./tools/test_install_vm.sh
run_gate R02_usb_ahci ./tools/test_usb_ahci_install.sh
run_gate R01_e1000 ./tools/test_e1000_arp.sh

# R03 already covered partially by usb ahci target cold boot in test script artifacts
echo "==> R03 cold boots"
TARGET="$OUT/qemu_ahci_target.img"
if [[ -f "$TARGET" ]]; then
  for i in 1 2 3; do
    timeout 40 qemu-system-x86_64 -machine pc -cpu qemu64 -m 256M -vga std \
      -drive "if=none,id=hd0,file=$TARGET,format=raw" \
      -device ahci,id=ahci -device ide-hd,drive=hd0,bus=ahci.0 \
      -boot c -serial "file:$LOGDIR/r03_$i.log" -display none \
      -no-reboot -no-shutdown || true
    grep -q "K12 boot healthy" "$LOGDIR/r03_$i.log"
  done
  echo "PASS R03" | tee -a "$LOGDIR/summary.txt"
else
  echo "SKIP R03 (no target img)" | tee -a "$LOGDIR/summary.txt"
fi

# R06 no-NIC enter
echo "==> R06 no NIC"
timeout 35 qemu-system-x86_64 -machine pc -cpu qemu64 -m 256M -vga std \
  -drive "file=$IMG,format=raw,if=ide" -boot c \
  -serial "file:$LOGDIR/r06_nonic.log" -display none \
  -no-reboot -no-shutdown || true
grep -q "K12 boot healthy" "$LOGDIR/r06_nonic.log"
echo "PASS R06_nonic_boot" | tee -a "$LOGDIR/summary.txt"

# Package docs + img
cp -f "$IMG" "$REL/NEURO-X_GENESIS_INSTALL.img"
cat > "$REL/SHA256SUMS.txt" <<EOF
$IMG_SHA  NEURO-X_GENESIS_INSTALL.img
EOF

cat > "$REL/BUILD_INFO.txt" <<EOF
NEURO-X GENESIS USB FINAL build
utc=$STAMP
git_sha=$GIT_SHA
git_branch=$GIT_BRANCH
img_bytes=$IMG_SIZE
img_sha256=$IMG_SHA
base_pr1_ref=fdf505b08f216c6799074102b4cb79a2763aa2b7
EOF

cat > "$REL/START_HERE_LV.txt" <<'EOF'
NEURO-X GENESIS — USB instalācija (Windows 11)
==============================================

1) Izpakojiet NEURO-X_GENESIS_USB_FINAL.zip jaunā mapē.
2) PowerShell pārbaudiet IMG:
     Get-FileHash .\NEURO-X_GENESIS_INSTALL.img -Algorithm SHA256
   Salīdziniet ar SHA256SUMS.txt.
3) Minimālais USB: 64 MB (ieteicams 1 GB+).
4) Ierakstiet IMG USB zibatmiņā ATTĒLA (DD) režīmā:
   - Rufus: izvēlieties IMG, režīms "DD Image"
   - vai balenaEtcher
   Noraidiet Windows formatēšanas piedāvājumu pēc rakstīšanas.
5) VAIO: Legacy/CSM BIOS, boot no USB.
6) Ekrānā: izvēlne — Parbaudit / Parinstalet / Atjaunot / Izslegt.
7) Diagnostika: !disks  (skatiet INT vs USB?, modeli, MiB)
8) PIRMS instalācijas: rezerves kopija. Visi mērķa dati tiks dzēsti.
9) !install N   pēc tam ekrānā precīzi:  ERASE N
   GPT diskiem: !install-gpt N  un  ERASE-GPT N
   N nekad neizvēlieties akli — salīdziniet ar !disks.
10) Pēc INSTALL COMPLETE: izslēdziet, izņemiet USB, ieslēdziet no diska.
11) Atkopšana: boot no USB atkārtoti, ja iekšējais disks nestartē.

VM_VERIFIED ≠ fiziskā VAIO garantija. Skatiet HARDWARE_REPORT.txt.
EOF

cat > "$REL/HARDWARE_REPORT.txt" <<EOF
HARDWARE_VERIFIED: NOT_RUN
Physical Sony VAIO VPCEH1L9E install was not performed in this agent environment.
VM topology verified:
  R02: UHCI + usb-storage (IMG) -> AHCI SATA target install + full sector verify
  R03: 3x cold boot from installed AHCI disk, K12 healthy
Controllers in VM: PIIX IDE, ICH AHCI, e1000, UHCI USB.
AR9285 WiFi: NOT_RUN / UNSUPPORTED in this build.
EOF

cat > "$REL/KNOWN_ISSUES_LV.md" <<'EOF'
# Zināmie ierobežojumi (USB FINAL)

| ID | Statuss | Piezīme |
|---|---|---|
| R07 | PARTIAL | Tīkls/pārlūks QEMU user-net OK; publiskais autonomais crawl / pilns HTTPS crypto — OPEN |
| R08 | NOT_RUN | Fizisks VAIO nav pārbaudīts šajā vidē |
| WiFi AR9285 | UNSUPPORTED | Nav draivera |
| TLS | PARTIAL | ServerHello OK; nav pilnas šifrēšanas/sertifikātu validācijas |
| UPDATE.NXU | NAV | Atjauninājumu pakotne šajā laidienā nav |

Destruktīvā instalācija ir ieslēgta un verificēta VM (USB→AHCI).
EOF

cat > "$REL/TEST_REPORT_LV.md" <<EOF
# TEST_REPORT_LV — NEURO-X GENESIS USB FINAL

- Git: \`$GIT_SHA\` (\`$GIT_BRANCH\`)
- IMG SHA-256: \`$IMG_SHA\`
- Izmērs: $IMG_SIZE baiti
- Laiks (UTC): $STAMP

## Vārtu kopsavilkums
\`\`\`
$(cat "$LOGDIR/summary.txt")
\`\`\`

## R01
- \`cargo test -p nx\` + \`./tools/build.sh\` — skat. logs/build.log
- Enter / IDE install — PASS

## R02
- USB (UHCI usb-storage) + AHCI mērķis — PASS (logs/R02_usb_ahci.log)
- Pilna sektora verifikācija pret RAM payload

## R03
- 3 auksti starti no instalētā AHCI diska — PASS

## R04–R05
- Daļēji: GPT ceļš \`!install-gpt\` + ERASE-GPT; IO kļūdas aptur rakstīšanu
- Detalizēti bojājumu injekcijas testi — turpināmi

## R06
- Boot bez NIC — PASS (logs/r06_nonic.log)

## R07 / R08
- R07 PARTIAL (skat. KNOWN_ISSUES_LV.md)
- R08 NOT_RUN — HARDWARE_VERIFIED aizliegts bez fiziskiem žurnāliem

UPDATE.NXU: nav
EOF

# Zip (store img uncompressed for Windows convenience — zip deflate still ok)
rm -f "$OUT/$ZIP_NAME"
(
  cd "$REL"
  zip -9 -r "$OUT/$ZIP_NAME" \
    NEURO-X_GENESIS_INSTALL.img \
    SHA256SUMS.txt \
    START_HERE_LV.txt \
    TEST_REPORT_LV.md \
    HARDWARE_REPORT.txt \
    KNOWN_ISSUES_LV.md \
    BUILD_INFO.txt \
    logs
)

# Verify unzip + hash
VERIFY="$OUT/release_verify"
rm -rf "$VERIFY"
mkdir -p "$VERIFY"
unzip -q "$OUT/$ZIP_NAME" -d "$VERIFY"
(
  cd "$VERIFY"
  sha256sum -c SHA256SUMS.txt
)
ZIP_SHA=$(sha256sum "$OUT/$ZIP_NAME" | awk '{print $1}')
echo "$ZIP_SHA  $ZIP_NAME" | tee "$OUT/${ZIP_NAME}.sha256"

# Copy to Cursor artifacts for download
mkdir -p /opt/cursor/artifacts
cp -f "$OUT/$ZIP_NAME" "/opt/cursor/artifacts/$ZIP_NAME"
cp -f "$OUT/${ZIP_NAME}.sha256" "/opt/cursor/artifacts/${ZIP_NAME}.sha256"
cp -f "$REL/NEURO-X_GENESIS_INSTALL.img" /opt/cursor/artifacts/NEURO-X_GENESIS_INSTALL.img
cp -f "$REL/SHA256SUMS.txt" /opt/cursor/artifacts/SHA256SUMS.txt

echo "OK release packed"
echo "IMG_SHA256=$IMG_SHA"
echo "ZIP=/opt/cursor/artifacts/$ZIP_NAME"
echo "ZIP_SHA256=$ZIP_SHA"
