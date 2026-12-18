#!/usr/bin/env bash
# NEURO-X reproducible build — host tests + boot + kernel + IMG
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
OUT="$ROOT/artifacts"
mkdir -p "$OUT" "$OUT/boot"

echo "==> NX host tests"
cargo test -p nx

echo "==> Assemble boot"
nasm -f bin -o "$OUT/boot/mbr.bin" boot/bios/mbr.asm
nasm -f bin -o "$OUT/boot/stage2.bin" boot/bios/stage2.asm
# pad stage2 to 63 sectors
python3 - <<PY
from pathlib import Path
p = Path("$OUT/boot/stage2.bin")
data = p.read_bytes()
need = 63 * 512
if len(data) > need:
    raise SystemExit(f"stage2 too large: {len(data)} > {need}")
p.write_bytes(data + b"\x00" * (need - len(data)))
print(f"stage2 padded to {need}")
PY

echo "==> Embed MBR/stage2 for RAM installer payload"
mkdir -p "$ROOT/kernel/embed"
cp -f "$OUT/boot/mbr.bin" "$ROOT/kernel/embed/mbr.bin"
cp -f "$OUT/boot/stage2.bin" "$ROOT/kernel/embed/stage2.bin"

echo "==> Build kernel"
# RUSTFLAGS must NOT leak into host `cargo test` (breaks libc-linked bins)
(
  export RUSTFLAGS="-C link-arg=-T${ROOT}/linker/kernel.ld -C relocation-model=static"
  cargo build -p nx-kernel --release --target x86_64-unknown-none
)
KERNEL_ELF="$ROOT/target/x86_64-unknown-none/release/nx-kernel"
objcopy -O binary "$KERNEL_ELF" "$OUT/kernel.bin"
python3 - <<PY
from pathlib import Path
p = Path("$OUT/kernel.bin")
data = p.read_bytes()
need = 768 * 512
if len(data) > need:
    raise SystemExit(f"kernel too large: {len(data)} > {need}")
p.write_bytes(data + b"\x00" * (need - len(data)))
print(f"kernel flat {len(data)} bytes, padded to {need}")
PY

echo "==> Build IMG"
python3 tools/image.py --out "$OUT/NEURO-X_GENESIS_INSTALL.img" \
  --mbr "$OUT/boot/mbr.bin" \
  --stage2 "$OUT/boot/stage2.bin" \
  --kernel "$OUT/kernel.bin"

echo "==> SHA-256"
sha256sum "$OUT/NEURO-X_GENESIS_INSTALL.img" | tee "$OUT/NEURO-X_GENESIS_INSTALL.img.sha256"
echo "OK build complete"
