#!/usr/bin/env bash
# Build, gate-test, and pack NEURO-X_GENESIS_USB_FINAL.zip from this tree.
# No ignored gate failures. Packages only the IMG that just passed gates.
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
FAIL=0

echo "==> release_usb @ $STAMP sha=$GIT_SHA branch=$GIT_BRANCH"

{
  echo "date_utc=$STAMP"
  echo "git=$GIT_SHA"
  echo "branch=$GIT_BRANCH"
  rustc --version
  cargo --version
  nasm -v
  qemu-system-x86_64 --version | head -1
  python3 --version
} | tee "$LOGDIR/tools.txt"

: > "$LOGDIR/summary.txt"
pass() { echo "PASS $1" | tee -a "$LOGDIR/summary.txt"; }
fail() { echo "FAIL $1" | tee -a "$LOGDIR/summary.txt"; FAIL=1; }

echo "==> R01 build + nx tests"
./tools/build.sh 2>&1 | tee "$LOGDIR/build.log"
cargo test -p nx -- --nocapture 2>&1 | tee "$LOGDIR/cargo_nx.log"
./tools/verify_references.sh 2>&1 | tee "$LOGDIR/verify_references.log"
pass R01_build_tests

IMG="$OUT/NEURO-X_GENESIS_INSTALL.img"
[[ -f "$IMG" ]] || { echo "FAIL: missing IMG"; exit 1; }
IMG_SHA=$(sha256sum "$IMG" | awk '{print $1}')
IMG_SIZE=$(stat -c%s "$IMG")

run_gate() {
  local name="$1"; shift
  echo "==> gate $name"
  if "$@" 2>&1 | tee "$LOGDIR/${name}.log"; then
    pass "$name"
  else
    fail "$name"
  fi
}

run_gate R01_enter ./tools/test_enter_vm.sh
run_gate R01_install_ide ./tools/test_install_vm.sh
run_gate R02_usb_ahci ./tools/test_usb_ahci_install.sh
run_gate R_experience ./tools/test_experience_vm.sh

echo "==> A/B usb_return (Live no-write + clean reinstall wipe)"
USB_RET_OUT="$LOGDIR/usb-return"
rm -rf "$USB_RET_OUT"
if python3 tools/test_usb_return.py "$IMG" "$USB_RET_OUT" 2>&1 | tee "$LOGDIR/usb_return.log"; then
  pass R_usb_return_AB
else
  fail R_usb_return_AB
fi

echo "==> P0 probe.py (live/cancel/gpt)"
PROBE_DIR=$(mktemp -d)
cp -f "$ROOT/tools/probe_release.py" "$PROBE_DIR/probe.py" 2>/dev/null || true
if [[ ! -f "$PROBE_DIR/probe.py" ]]; then
  # fallback to in-tree copy if present
  [[ -f /tmp/nx-gh-task/probe.py ]] && cp /tmp/nx-gh-task/probe.py "$PROBE_DIR/probe.py"
fi
if [[ -f "$PROBE_DIR/probe.py" ]]; then
  if (cd "$PROBE_DIR" && python3 probe.py "$IMG") 2>&1 | tee "$LOGDIR/probe.log"; then
    pass R_probe_p0
    cp -a "$PROBE_DIR/logs" "$LOGDIR/probe_logs" 2>/dev/null || true
  else
    fail R_probe_p0
  fi
else
  fail R_probe_missing
fi
rm -rf "$PROBE_DIR"

echo "==> R03 cold boots (AHCI target)"
TARGET="$OUT/qemu_ahci_target.img"
if [[ -f "$TARGET" ]]; then
  for i in 1 2 3; do
    timeout 40 qemu-system-x86_64 -machine pc -cpu qemu64 -m 256M -vga std \
      -drive "if=none,id=hd0,file=$TARGET,format=raw" \
      -device ahci,id=ahci -device ide-hd,drive=hd0,bus=ahci.0 \
      -boot c -serial "file:$LOGDIR/r03_$i.log" -display none -nic none \
      -no-reboot -no-shutdown || true
    if grep -q "K12 boot healthy" "$LOGDIR/r03_$i.log" \
      && grep -q "K10p persist INSTALLED" "$LOGDIR/r03_$i.log"; then
      pass "R03_$i"
    else
      fail "R03_$i"
    fi
  done
else
  fail R03_no_target
fi

echo "==> R06 no NIC"
timeout 35 qemu-system-x86_64 -machine pc -cpu qemu64 -m 256M -vga std \
  -drive "file=$IMG,format=raw,if=ide" -boot c \
  -serial "file:$LOGDIR/r06_nonic.log" -display none -nic none \
  -no-reboot -no-shutdown || true
if grep -q "K12 boot healthy" "$LOGDIR/r06_nonic.log" \
  && grep -q "K10p persist LIVE" "$LOGDIR/r06_nonic.log"; then
  pass R06_nonic_boot
else
  fail R06_nonic_boot
fi

if [[ "$FAIL" -ne 0 ]]; then
  echo "ABORT: gates failed — refusing to pack FINAL"
  cat "$LOGDIR/summary.txt"
  exit 1
fi

# Re-hash IMG after all tests (must be unchanged)
IMG_SHA2=$(sha256sum "$IMG" | awk '{print $1}')
[[ "$IMG_SHA" == "$IMG_SHA2" ]] || { echo "FAIL: IMG mutated during tests"; exit 1; }

cp -f "$IMG" "$REL/NEURO-X_GENESIS_INSTALL.img"
# SHA256SUMS: lowercase hash, two spaces, filename
printf '%s  %s\n' "$IMG_SHA" "NEURO-X_GENESIS_INSTALL.img" > "$REL/SHA256SUMS.txt"

cat > "$REL/BUILD_INFO.txt" <<EOF
utc=$STAMP
git_sha=$GIT_SHA
git_branch=$GIT_BRANCH
img_bytes=$IMG_SIZE
img_sha256=$IMG_SHA
rustc=$(rustc --version)
cargo=$(cargo --version)
nasm=$(nasm -v)
qemu=$(qemu-system-x86_64 --version | head -1)
python=$(python3 --version)
base_pr5=d70d7cf1a0aad2eb71b3d87af44bbfdddee72663
EOF

cat > "$REL/START_HERE_LV.txt" <<'EOF'
NEURO-X GENESIS — USB instalācija (Windows 11)
==============================================

1) Izpakojiet NEURO-X_GENESIS_USB_FINAL.zip jaunā mapē.
2) PowerShell:
     Get-FileHash .\NEURO-X_GENESIS_INSTALL.img -Algorithm SHA256
   Salīdziniet ar SHA256SUMS.txt (mazie burti, divas atstarpes, faila vārds).
3) Minimālais USB: 64 MB (ieteicams 1 GB+).
4) Ierakstiet IMG USB zibatmiņā ATTĒLA (DD) režīmā:
   - Rufus: IMG + "DD Image"
   - vai balenaEtcher
   Noraidiet Windows formatēšanas piedāvājumu.
5) VAIO: Legacy/CSM BIOS, boot no USB.
6) LIVE režīmā disks NETIEK rakstīts (fakti tikai RAM).
7) Diagnostika: !disks — skatiet INT vs USB?, modeli, MiB. NEIZVĒLIETIES akli 0 vai 1.
8) PIRMS instalācijas: rezerves kopija. Visi mērķa dati tiks dzēsti.
9) !install N   tad precīzi: ERASE N
   GPT: !install-gpt N  un  ERASE-GPT N
   cancel / Esc / cita komanda ATCEĻ pieprasījumu — vēlāks ERASE bez jauna dialoga nestrādā.
10) Pēc INSTALL COMPLETE: izslēdziet, izņemiet USB, ieslēdziet no diska.
11) Atkopšana: boot no USB, ja iekšējais disks nestartē.

VM_VERIFIED ≠ fiziskā VAIO garantija. Skatiet HARDWARE_REPORT.txt.
EOF

cat > "$REL/HARDWARE_REPORT.txt" <<EOF
HARDWARE_VERIFIED: NOT_RUN
Physical Sony VAIO VPCEH1L9E install was not performed in this agent environment.
VM topology verified:
  R02: UHCI + usb-storage (IMG) -> AHCI SATA target, full sector verify
  R03: 3x cold boot from installed AHCI disk, K12 + persist INSTALLED
  P0: live no-write, cancel no-write, GPT install COMPLETE
Controllers in VM: PIIX IDE, ICH AHCI, e1000, UHCI USB.
AR9285 WiFi: NOT_RUN / UNSUPPORTED in this build.
EOF

cat > "$REL/KNOWN_ISSUES_LV.md" <<EOF
# Zināmie ierobežojumi (USB FINAL)

| ID | Statuss | Piezīme |
|---|---|---|
| A/B Live+reinstall | PASS | test_usb_return.py — Live SHA nemainās; tīra instalācija dzēš NXMF |
| R07 | PARTIAL | Tīkls/pārlūks QEMU user-net OK; pilns HTTPS crypto / WiFi — OPEN |
| R08 | NOT_RUN | Fizisks VAIO nav pārbaudīts |
| WiFi AR9285 | UNSUPPORTED | Nav draivera — nav PASS |
| TLS | PARTIAL | ServerHello OK; nav pilnas sertifikātu validācijas |
| Real source-learning | PARTIAL | !exp-bench sintētika verificēta; holdout/avotu mācība — turpināma |
| UPDATE.NXU | NAV | Atjauninājumu pakotne šajā laidienā nav |
| heap 32MiB | PARTIAL | E820 freelist ir; fiksētais 32 MiB griestu limits paliek |

## Atsaukti / aizstāti laidieni
- \`usb-final-b96c2ae\` IMG \`45faa4fd…\` — Live rakstīja faktus, ja AHCI jau bija NX (A); pārinstalācija neatbrīvoja NXMF (B). **Nav FINAL.**
- Vecāki 576/704 sektoru ķēdes IMG (skat. TEST_REPORT).

Destruktīvā instalācija verificēta VM (USB→AHCI). LIVE neraksta diskos (BootInfo + write gate).
Avots: \`$GIT_SHA\`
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

## Atsaukti iepriekšējie IMG (nav FINAL)
- 1f1a50b4201e958dfdb3c0de04aa77062733a10ade60fe62402f428eeeff1649 (576 sektori)
- 1f396797d53d2e42d506d4ad02ee5fb91a230764caf1f6d379bcbe9cdb8149e5 (704 sektori / PR5)

## R01–R06
Skat. logs/. R07 PARTIAL, R08 NOT_RUN.
EOF

mkdir -p "$REL/logs"
# summary already in LOGDIR
printf 'release_utc=%s\ngit_sha=%s\nimg_sha256=%s\n' "$STAMP" "$GIT_SHA" "$IMG_SHA" > "$LOGDIR/summary_meta.txt"
# LOGDIR is REL/logs — never `cat summary > summary` (empties the file).
{
  echo "=== gate summary ==="
  cat "$LOGDIR/summary.txt"
  echo "=== meta ==="
  cat "$LOGDIR/summary_meta.txt"
} > "$LOGDIR/summary_full.txt"
mv -f "$LOGDIR/summary_full.txt" "$LOGDIR/summary.txt"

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

VERIFY="$OUT/release_verify"
rm -rf "$VERIFY"
mkdir -p "$VERIFY"
unzip -q "$OUT/$ZIP_NAME" -d "$VERIFY"
(cd "$VERIFY" && sha256sum -c SHA256SUMS.txt)
ZIP_SHA=$(sha256sum "$OUT/$ZIP_NAME" | awk '{print $1}')
echo "$ZIP_SHA  $ZIP_NAME" | tee "$OUT/${ZIP_NAME}.sha256"

mkdir -p /opt/cursor/artifacts
cp -f "$OUT/$ZIP_NAME" "/opt/cursor/artifacts/$ZIP_NAME"
cp -f "$OUT/${ZIP_NAME}.sha256" "/opt/cursor/artifacts/${ZIP_NAME}.sha256"

echo "OK release packed"
echo "IMG_SHA256=$IMG_SHA"
echo "ZIP_SHA256=$ZIP_SHA"
echo "ZIP=/opt/cursor/artifacts/$ZIP_NAME"
