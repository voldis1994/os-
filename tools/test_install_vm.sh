#!/usr/bin/env bash
# QEMU: boot installer USB + empty target disk; run !disks, !install, ERASE; verify NIXN on target.
set -euo pipefail
if ! command -v socat >/dev/null 2>&1; then echo "FAIL: socat required"; exit 1; fi
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="$ROOT/artifacts/NEURO-X_GENESIS_INSTALL.img"
TARGET="$ROOT/artifacts/qemu_target.img"
LOG="$ROOT/artifacts/qemu_install.log"
MON="$ROOT/artifacts/qemu_install.sock"

rm -f "$LOG" "$MON" "$TARGET"
# ~256 MiB empty target
dd if=/dev/zero of="$TARGET" bs=1M count=256 status=none

qemu-system-x86_64 \
  -machine pc -cpu qemu64 -m 256M -vga std \
  -drive "file=$IMG,format=raw,if=ide,index=0,media=disk" \
  -drive "file=$TARGET,format=raw,if=ide,index=1,media=disk" \
  -boot c \
  -serial "file:$LOG" \
  -display none \
  -no-reboot -no-shutdown \
  -netdev user,id=n0 -device e1000,netdev=n0 \
  -monitor "unix:$MON,server,nowait" &
QPID=$!
cleanup() { kill "$QPID" 2>/dev/null || true; wait "$QPID" 2>/dev/null || true; }
trap cleanup EXIT

for _ in $(seq 1 50); do
  [[ -S "$MON" ]] && break
  sleep 0.1
done
# Net probes (ARP/DHCP/DNS/HTTP) can take ~45s before K12
for _ in $(seq 1 600); do
  if grep -q "K12 boot healthy" "$LOG" 2>/dev/null; then break; fi
  sleep 0.1
done
sleep 0.5

send() { printf '%s\n' "$1" | socat - "UNIX-CONNECT:$MON" >/dev/null 2>&1 || true; }
type_str() {
  local s="$1" ch low
  for ((i=0; i<${#s}; i++)); do
    ch="${s:$i:1}"
    case "$ch" in
      ' ') send "sendkey spc" ;;
      '!') send "sendkey shift-1" ;;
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
type_str "!install 1"
send "sendkey ret"
sleep 0.8
# lowercase accepted by parser
type_str "erase 1"
send "sendkey ret"
# PIO clone of 576 sectors can take a while under load — wait for outcome
for _ in $(seq 1 900); do
  if grep -qE "install: COMPLETE|INSTALL FAILED|install: GPT refused|install: verify" "$LOG" 2>/dev/null; then
    # still wait a beat for COMPLETE after verify starts
    if grep -qE "install: COMPLETE|INSTALL FAILED|install: GPT refused" "$LOG" 2>/dev/null; then
      break
    fi
  fi
  sleep 0.1
done
sleep 0.5

if ! grep -q "K12 boot healthy" "$LOG"; then
  echo "FAIL: no K12"; cat "$LOG"; exit 1
fi
if ! grep -q "install: COMPLETE" "$LOG"; then
  echo "FAIL: install did not complete"
  cat "$LOG"
  exit 1
fi

# Target MBR must have NIXN + 55AA
python3 - <<PY
from pathlib import Path
b = Path("$TARGET").read_bytes()
assert b[440:444] == b"NIXN", b[440:444]
assert b[510:512] == b"\x55\xaa"
assert b[2048*512:2048*512+4] == b"MNXN"
# boot chain non-zero
assert any(b[512:1024]), "stage2 missing"
print("target image verified: NIXN + MNXN + stage2")
PY

echo "PASS: QEMU install onto second disk"
exit 0
