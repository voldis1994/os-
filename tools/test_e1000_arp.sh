#!/usr/bin/env bash
# C07: e1000 TX + ARP who-has 10.0.2.2 must get a reply under QEMU user-net.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="$ROOT/artifacts/NEURO-X_GENESIS_INSTALL.img"
LOG="$ROOT/artifacts/qemu_e1000_arp.log"
rm -f "$LOG"
timeout 40 qemu-system-x86_64 \
  -machine pc -cpu qemu64 -m 256M -vga std \
  -drive "file=$IMG,format=raw,if=ide" -boot c \
  -serial "file:$LOG" -display none \
  -no-reboot -no-shutdown \
  -netdev user,id=n0 -device e1000,netdev=n0 \
  || true
if ! grep -q "K12 boot healthy" "$LOG"; then
  echo "FAIL: missing K12"; cat "$LOG"; exit 1
fi
if ! grep -q "ARP RX 10.0.2.2 is-at" "$LOG"; then
  echo "FAIL: no ARP reply"; cat "$LOG"; exit 1
fi
if ! grep -q "DHCP RX type=" "$LOG"; then
  echo "FAIL: no DHCP OFFER/ACK"; cat "$LOG"; exit 1
fi
if ! grep -q "DNS RX A example.com ->" "$LOG"; then
  echo "FAIL: no DNS A reply"; cat "$LOG"; exit 1
fi
if ! grep -q "HTTP RX status=" "$LOG"; then
  echo "FAIL: no HTTP response"; cat "$LOG"; exit 1
fi
if ! grep -q "K13 browser ingested status=" "$LOG"; then
  echo "FAIL: browser did not ingest"; cat "$LOG"; exit 1
fi
echo "PASS: e1000 ARP + DHCP + DNS + HTTP + browser"
grep -E "K09|ARP|DHCP|DNS|TCP|HTTP|K13" "$LOG"
exit 0
