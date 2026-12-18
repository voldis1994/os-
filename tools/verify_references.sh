#!/usr/bin/env bash
# Verify REFERENCES.tar.xz extract against REFERENCE_SHA256SUMS.txt
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SUMS="$ROOT/docs/task/REFERENCE_SHA256SUMS.txt"
REF="$ROOT/references"
if [[ ! -f "$SUMS" ]]; then
  echo "FAIL: missing $SUMS"
  exit 1
fi
if [[ ! -d "$REF" ]]; then
  echo "FAIL: missing $REF — unpack: tar -xJf docs/task/REFERENCES.tar.xz -C references"
  exit 1
fi
cd "$REF"
sha256sum -c "$SUMS"
echo "PASS: all reference checksums OK"
