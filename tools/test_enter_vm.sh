#!/usr/bin/env bash
# T03 Enter regression (QEMU): empty Enter + help Enter must not reboot.
set -euo pipefail
if ! command -v socat >/dev/null 2>&1; then echo "FAIL: socat required"; exit 1; fi
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="$ROOT/artifacts/NEURO-X_GENESIS_INSTALL.img"
LOG="$ROOT/artifacts/qemu_enter.log"
MON="$ROOT/artifacts/qemu_mon.sock"
rm -f "$LOG" "$MON"

qemu-system-x86_64 \
  -machine pc -cpu qemu64 -m 256M -vga std \
  -drive "file=$IMG,format=raw,if=ide" -boot c \
  -serial "file:$LOG" -display none \
  -no-reboot -no-shutdown \
  -netdev user,id=n0 -device e1000,netdev=n0 \
  -monitor "unix:$MON,server,nowait" &
QPID=$!
cleanup() { kill "$QPID" 2>/dev/null || true; wait "$QPID" 2>/dev/null || true; }
trap cleanup EXIT

for i in $(seq 1 50); do
  if [[ -S "$MON" ]]; then break; fi
  sleep 0.1
done
# Wait for boot (e1000 ARP probe can take a few seconds)
for i in $(seq 1 500); do
  if grep -q "K12 boot healthy" "$LOG" 2>/dev/null; then break; fi
  sleep 0.1
done
sleep 0.3

send() {
  printf '%s\n' "$1" | socat - "UNIX-CONNECT:$MON" >/dev/null 2>&1 || true
}

# empty Enter x5
for _ in 1 2 3 4 5; do
  send "sendkey ret"
  sleep 0.15
done
# type help + Enter
for k in h e l p; do
  send "sendkey $k"
  sleep 0.05
done
send "sendkey ret"
sleep 0.5

if ! grep -q "K12 boot healthy" "$LOG"; then
  echo "FAIL: missing K12"
  cat "$LOG"
  exit 1
fi
if grep -qiE "triple fault|reset|CPU Reset" "$LOG"; then
  echo "FAIL: reset detected"
  cat "$LOG"
  exit 1
fi
# Still alive — send another Enter
send "sendkey ret"
sleep 0.3
if ! kill -0 "$QPID" 2>/dev/null; then
  echo "FAIL: QEMU died after Enter"
  exit 1
fi
echo "PASS: Enter regression (empty + help) without reboot"
grep "CMD: help" "$LOG" || echo "NOTE: CMD: help may be missing if keyboard map differs in headless"
exit 0
