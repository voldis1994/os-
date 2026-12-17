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
    if len(kernel) != 256 * 512:
        raise SystemExit(f"kernel must be 256 sectors, got {len(kernel)}")

    size = args.size_mib * 1024 * 1024
    img = bytearray(size)
    img[0:512] = mbr
    img[512 : 512 + len(stage2)] = stage2
    # kernel at LBA 64
    koff = 64 * 512
    img[koff : koff + len(kernel)] = kernel

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(img)
    digest = hashlib.sha256(img).hexdigest()
    print(f"wrote {out} ({len(img)} bytes) sha256={digest}")


if __name__ == "__main__":
    main()
