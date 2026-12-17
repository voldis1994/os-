#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="${1:-$ROOT/artifacts/NEURO-X_GENESIS_INSTALL.img}"
LOG="${2:-$ROOT/artifacts/qemu_serial.log}"
mkdir -p "$(dirname "$LOG")"
exec qemu-system-x86_64 \
  -machine pc \
  -cpu qemu64 \
  -m 256M \
  -vga std \
  -drive file="$IMG",format=raw,if=ide \
  -boot c \
  -serial file:"$LOG" \
  -display none \
  -no-reboot \
  -no-shutdown \
  -device i8042 \
  "$@"
