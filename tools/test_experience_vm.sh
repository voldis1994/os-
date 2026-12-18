#!/usr/bin/env bash
# QEMU: install → 10k experience observations → power-off → cold boot restore.
# Commands injected via serial socket (COM1); QEMU logfile captures guest output.
set -euo pipefail
if ! command -v socat >/dev/null 2>&1; then echo "FAIL: socat required"; exit 1; fi
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="$ROOT/artifacts/NEURO-X_GENESIS_INSTALL.img"
TARGET="$ROOT/artifacts/qemu_experience_target.img"
LOG1="$ROOT/artifacts/qemu_experience_install.log"
LOG2="$ROOT/artifacts/qemu_experience_bench.log"
LOG3="$ROOT/artifacts/qemu_experience_cold.log"
SER1="$ROOT/artifacts/qemu_experience_install.serial.sock"
SER2="$ROOT/artifacts/qemu_experience_bench.serial.sock"
SER3="$ROOT/artifacts/qemu_experience_cold.serial.sock"

need_img() {
  if [[ ! -f "$IMG" ]]; then
    echo "==> building install image"
    "$ROOT/tools/build.sh"
  fi
}

ser_cmd() {
  local sock="$1" cmd="$2"
  for _ in $(seq 1 80); do
    [[ -S "$sock" ]] && break
    sleep 0.1
  done
  # Short-lived connect: send line then close (guest polls COM1 RX).
  printf '%s\r' "$cmd" | socat -t 2 - "UNIX-CONNECT:$sock" >/dev/null 2>&1 || true
}

wait_k12() {
  local log="$1"
  for _ in $(seq 1 600); do
    if grep -q "K12 boot healthy" "$log" 2>/dev/null; then return 0; fi
    sleep 0.1
  done
  return 1
}

boot_qemu() {
  local log="$1" ser="$2"; shift 2
  rm -f "$log" "$ser"
  qemu-system-x86_64 \
    -machine pc -cpu qemu64 -m 256M -vga std \
    "$@" \
    -boot c \
    -chardev "socket,path=$ser,server=on,wait=off,id=nxser,logfile=$log,logappend=on" \
    -serial chardev:nxser \
    -display none \
    -no-reboot -no-shutdown &
  QPID=$!
  for _ in $(seq 1 80); do
    [[ -S "$ser" ]] && break
    # logfile may appear once guest writes
    sleep 0.1
  done
}

kill_qemu() {
  if [[ -n "${QPID:-}" ]]; then
    kill "$QPID" 2>/dev/null || true
    wait "$QPID" 2>/dev/null || true
    QPID=""
  fi
}

need_img
rm -f "$TARGET" "$LOG1" "$LOG2" "$LOG3"
dd if=/dev/zero of="$TARGET" bs=1M count=256 status=none

echo "==> Phase 1: USB Live to AHCI target install"
boot_qemu "$LOG1" "$SER1" \
  -drive "if=none,id=usbstick,file=$IMG,format=raw,snapshot=on,readonly=on" \
  -device piix3-usb-uhci,id=uhci \
  -device usb-storage,drive=usbstick,bootindex=1 \
  -drive "if=none,id=hd0,file=$TARGET,format=raw" \
  -device ahci,id=ahci \
  -device ide-hd,drive=hd0,bus=ahci.0 \
  -nic none
trap kill_qemu EXIT
wait_k12 "$LOG1" || { echo "FAIL: no K12 install boot"; cat "$LOG1" 2>/dev/null; exit 1; }
sleep 1
grep -q "K06b AHCI" "$LOG1" || { echo "FAIL: AHCI missing on install boot"; cat "$LOG1"; exit 1; }
ser_cmd "$SER1" "!disks"
sleep 1
ser_cmd "$SER1" "!install 0"
sleep 1
ser_cmd "$SER1" "erase 0"
for _ in $(seq 1 1200); do
  if grep -qE "install: COMPLETE|INSTALL FAILED" "$LOG1" 2>/dev/null; then break; fi
  sleep 0.1
done
grep -q "install: COMPLETE" "$LOG1" || { echo "FAIL: install"; cat "$LOG1"; exit 1; }
kill_qemu
trap - EXIT

echo "==> Phase 2: cold boot target only via AHCI, !exp-bench (no USB, no NIC)"
boot_qemu "$LOG2" "$SER2" \
  -drive "if=none,id=hd0,file=$TARGET,format=raw" \
  -device ahci,id=ahci \
  -device ide-hd,drive=hd0,bus=ahci.0 \
  -nic none
trap kill_qemu EXIT
wait_k12 "$LOG2" || { echo "FAIL: no K12 cold"; cat "$LOG2" 2>/dev/null; exit 1; }
sleep 1
grep -q "K10p persist INSTALLED" "$LOG2" || { echo "FAIL: not INSTALLED"; cat "$LOG2"; exit 1; }
grep -q "K10e experience ready" "$LOG2" || { echo "FAIL: experience not ready"; cat "$LOG2"; exit 1; }
ser_cmd "$SER2" "!exp-bench"
for _ in $(seq 1 3600); do
  if grep -q "K10e bench done" "$LOG2" 2>/dev/null; then break; fi
  sleep 0.1
done
grep -q "K10e bench done" "$LOG2" || { echo "FAIL: bench"; tail -80 "$LOG2"; exit 1; }
grep -qE "total=10000|wrote=10000" "$LOG2" \
  || { echo "FAIL: expected 10000 total"; grep K10e "$LOG2"; exit 1; }
grep -qE "predict=0" "$LOG2" \
  || { echo "FAIL: expected predict=0"; grep predict "$LOG2" || true; exit 1; }
kill_qemu

echo "==> Phase 3: cold boot restore via AHCI (no USB/net)"
boot_qemu "$LOG3" "$SER3" \
  -drive "if=none,id=hd0,file=$TARGET,format=raw" \
  -device ahci,id=ahci \
  -device ide-hd,drive=hd0,bus=ahci.0 \
  -nic none
wait_k12 "$LOG3" || { echo "FAIL: no K12 restore"; cat "$LOG3" 2>/dev/null; exit 1; }
sleep 0.5
grep -q "K10e experience ready count=10000" "$LOG3" \
  || { echo "FAIL: restore count"; grep K10e "$LOG3" || true; exit 1; }
grep -qE "ready count=10000 .* predict=0" "$LOG3" \
  || { echo "FAIL: restore predict"; grep -E "predict|K10e" "$LOG3"; exit 1; }
ser_cmd "$SER3" "!exp"
sleep 1
kill_qemu
trap - EXIT

echo "PASS: experience 10k + cold-boot restore (no USB/net)"
echo "logs: $LOG2 $LOG3"
exit 0
