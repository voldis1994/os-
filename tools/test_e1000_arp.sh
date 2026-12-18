#!/usr/bin/env bash
# C07: e1000 TX + ARP who-has 10.0.2.2 must get a reply under QEMU user-net.
# Also verifies DHCP/DNS/HTTP + optional TLS ServerHello via console `net tls`.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMG="$ROOT/artifacts/NEURO-X_GENESIS_INSTALL.img"
LOG="$ROOT/artifacts/qemu_e1000_arp.log"
MON="$ROOT/artifacts/qemu_e1000.sock"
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

for _ in $(seq 1 50); do
  [[ -S "$MON" ]] && break
  sleep 0.1
done
# K12 comes before net; net probes run in idle slices afterward
for _ in $(seq 1 600); do
  if grep -q "K12 boot healthy" "$LOG" 2>/dev/null; then break; fi
  sleep 0.1
done
# Wait for HTTP (background net)
for _ in $(seq 1 900); do
  if grep -q "HTTP RX status=" "$LOG" 2>/dev/null; then break; fi
  sleep 0.1
done

send() { printf '%s\n' "$1" | socat - "UNIX-CONNECT:$MON" >/dev/null 2>&1 || true; }
type_str() {
  local s="$1" ch
  for ((i=0; i<${#s}; i++)); do
    ch="${s:$i:1}"
    case "$ch" in
      ' ') send "sendkey spc" ;;
      *) send "sendkey $ch" ;;
    esac
    sleep 0.04
  done
}

# Opt-in TLS probe (ServerHello only; no app-data crypto yet)
type_str "net tls"
send "sendkey ret"
# Wait for ServerHello or explicit failure line
for _ in $(seq 1 400); do
  if grep -qE "TLS RX ServerHello|TLS RX none|TLS RX alert|TLS SYN-ACK none|TLS skip:" "$LOG" 2>/dev/null; then
    break
  fi
  sleep 0.1
done
sleep 0.3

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
if ! grep -q "ICMP RX echo-reply" "$LOG"; then
  echo "FAIL: no ICMP echo-reply"; cat "$LOG"; exit 1
fi
if ! grep -q "HTTP RX status=" "$LOG"; then
  echo "FAIL: no HTTP response"; cat "$LOG"; exit 1
fi
if ! grep -q "K13 browser ingested status=" "$LOG"; then
  echo "FAIL: browser did not ingest"; cat "$LOG"; exit 1
fi
if ! grep -q "TLS RX ServerHello" "$LOG"; then
  echo "FAIL: no TLS ServerHello"; cat "$LOG"; exit 1
fi
echo "PASS: e1000 ARP + DHCP + DNS + ICMP + HTTP + browser + TLS ServerHello"
grep -E "K09|ARP|DHCP|DNS|ICMP|TCP|HTTP|K13|TLS" "$LOG"
exit 0
