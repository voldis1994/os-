#!/usr/bin/env bash
# R02: Boot FINAL IMG via USB storage; install onto AHCI/SATA target; full verify.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="$ROOT/artifacts/NEURO-X_GENESIS_INSTALL.img"
TARGET="$ROOT/artifacts/qemu_ahci_target.img"
LOG="$ROOT/artifacts/qemu_usb_ahci_install.log"
MON="$ROOT/artifacts/qemu_usb_ahci.sock"

rm -f "$LOG" "$MON" "$TARGET"
dd if=/dev/zero of="$TARGET" bs=1M count=256 status=none

qemu-system-x86_64 \
  -machine pc -cpu qemu64 -m 512M -vga std \
  -drive "if=none,id=usbstick,file=$IMG,format=raw,snapshot=on,readonly=on" \
  -device piix3-usb-uhci,id=uhci \
  -device usb-storage,drive=usbstick,bootindex=1 \
  -drive "if=none,id=hd0,file=$TARGET,format=raw" \
  -device ahci,id=ahci \
  -device ide-hd,drive=hd0,bus=ahci.0 \
  -boot order=c \
  -serial "file:$LOG" \
  -display none \
  -no-reboot -no-shutdown \
  -nic none \
  -monitor "unix:$MON,server,nowait" &
QPID=$!
cleanup() { kill "$QPID" 2>/dev/null || true; wait "$QPID" 2>/dev/null || true; }
trap cleanup EXIT

for _ in $(seq 1 80); do
  [[ -S "$MON" ]] && break
  sleep 0.1
done
for _ in $(seq 1 900); do
  if grep -q "K12 boot healthy" "$LOG" 2>/dev/null; then break; fi
  sleep 0.1
done
sleep 0.5

if ! command -v socat >/dev/null 2>&1; then
  echo "FAIL: socat required for QEMU monitor key injection"
  exit 1
fi
send() {
  if ! printf '%s\n' "$1" | socat - "UNIX-CONNECT:$MON" >/dev/null 2>&1; then
    echo "WARN: monitor send failed: $1" >&2
  fi
}
type_str() {
  local s="$1" ch low
  for ((i=0; i<${#s}; i++)); do
    ch="${s:$i:1}"
    case "$ch" in
      ' ') send "sendkey spc" ;;
      '!') send "sendkey shift-1" ;;
      '-') send "sendkey minus" ;;
      [A-Z])
        low=$(echo "$ch" | tr 'A-Z' 'a-z')
        send "sendkey shift-$low"
        ;;
      *) send "sendkey $ch" ;;
    esac
    sleep 0.05
  done
}

type_str "!disks"
send "sendkey ret"
sleep 1
# Prefer first non-removable AHCI disk — typically index 0 when USB is not ATA
type_str "!install 0"
send "sendkey ret"
sleep 0.8
type_str "erase 0"
send "sendkey ret"

for _ in $(seq 1 900); do
  if grep -qE "install: COMPLETE|INSTALL FAILED|Atteikts|FAILED" "$LOG" 2>/dev/null; then
    break
  fi
  sleep 0.1
done
sleep 0.5

if ! grep -q "K12 boot healthy" "$LOG"; then
  echo "FAIL: no K12"; cat "$LOG"; exit 1
fi
if ! grep -q "K06b AHCI" "$LOG" && ! grep -q "AHCI" "$LOG"; then
  echo "FAIL: AHCI not detected"; cat "$LOG"; exit 1
fi
if ! grep -q "install: COMPLETE" "$LOG"; then
  echo "FAIL: install did not complete"
  cat "$LOG"
  exit 1
fi

python3 - <<PY
from pathlib import Path
b = Path("$TARGET").read_bytes()
assert b[440:444] == b"NIXN", b[440:444]
assert b[510:512] == b"\x55\xaa"
assert b[2048*512:2048*512+4] == b"MNXN"
assert any(b[512:1024]), "stage2 missing"
print("AHCI target verified: NIXN + MNXN + stage2")
PY

echo "PASS: USB boot + AHCI install (R02)"
grep -E "K06|K12|install:|AHCI|CMD:" "$LOG" | head -40
exit 0
