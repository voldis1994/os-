#!/usr/bin/env python3
"""Build NEURO-X raw install IMG (Legacy BIOS)."""
from __future__ import annotations

import argparse
import hashlib
from pathlib import Path


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--mbr", required=True)
    ap.add_argument("--stage2", required=True)
    ap.add_argument("--kernel", required=True)
    # Keep default under GitHub's 50MiB soft limit; still enough for boot chain.
    ap.add_argument("--size-mib", type=int, default=16)
    args = ap.parse_args()

    mbr = Path(args.mbr).read_bytes()
    stage2 = Path(args.stage2).read_bytes()
    kernel = Path(args.kernel).read_bytes()
    if len(mbr) != 512:
        raise SystemExit(f"MBR must be 512 bytes, got {len(mbr)}")
    if len(stage2) != 63 * 512:
        raise SystemExit(f"stage2 must be 63 sectors, got {len(stage2)}")
    kernel_sectors = 768
    if len(kernel) != kernel_sectors * 512:
        raise SystemExit(
            f"kernel must be {kernel_sectors} sectors, got {len(kernel) // 512}"
        )

    size = args.size_mib * 1024 * 1024
    img = bytearray(size)
    img[0:512] = mbr
    img[512 : 512 + len(stage2)] = stage2
    # kernel at LBA 64
    koff = 64 * 512
    img[koff : koff + len(kernel)] = kernel
    boot_chain_sectors = 1 + 63 + kernel_sectors

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(img)
    digest = hashlib.sha256(img).hexdigest()
    chain = bytes(img[0 : boot_chain_sectors * 512])
    chain_digest = hashlib.sha256(chain).hexdigest()
    manifest = out.with_suffix(out.suffix + ".manifest.json")
    manifest.write_text(
        "{\n"
        '  "format": "NEURO-X-IMG-1",\n'
        '  "version": 1,\n'
        f'  "size_bytes": {len(img)},\n'
        '  "sector_size": 512,\n'
        '  "mbr_lba": 0,\n'
        '  "stage2_lba": 1,\n'
        '  "stage2_sectors": 63,\n'
        '  "kernel_lba": 64,\n'
        f'  "kernel_sectors": {kernel_sectors},\n'
        f'  "boot_chain_sectors": {boot_chain_sectors},\n'
        '  "data_lba": 2048,\n'
        '  "signatures": {"mbr_installed": "NIXN", "data": "MNXN"},\n'
        f'  "sha256_image": "{digest}",\n'
        f'  "sha256_boot_chain": "{chain_digest}"\n'
        "}\n"
    )
    print(f"wrote {out} ({len(img)} bytes) sha256={digest}")
    print(f"wrote {manifest}")


if __name__ == "__main__":
    main()
