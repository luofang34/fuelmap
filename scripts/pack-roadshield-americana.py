#!/usr/bin/env python3
"""Deterministically packs roadshield's packs/americana directory into a zstd archive.

Binary format (`FMRSPK01`):
  - 8-byte magic: b"FMRSPK01"
  - u32 LE entry count
  - Repeated for each sorted relative POSIX path:
      - u32 LE key byte length + UTF-8 key bytes
      - u32 LE value byte length + raw file bytes
The whole stream is compressed with zstd (default level 19).
"""

from __future__ import annotations

import argparse
import pathlib
import struct
import subprocess
import sys

MAGIC = b"FMRSPK01"


def pack_directory(src_dir: pathlib.Path) -> bytes:
    entries: list[tuple[str, bytes]] = []
    for path in sorted(src_dir.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(src_dir).as_posix()
        entries.append((rel, path.read_bytes()))
    entries.sort(key=lambda pair: pair[0])
    if not entries:
        raise ValueError(f"no files found in {src_dir}")

    buf = bytearray()
    buf.extend(MAGIC)
    buf.extend(struct.pack("<I", len(entries)))
    for key, data in entries:
        key_bytes = key.encode("utf-8")
        buf.extend(struct.pack("<I", len(key_bytes)))
        buf.extend(key_bytes)
        buf.extend(struct.pack("<I", len(data)))
        buf.extend(data)
    return bytes(buf)


def compress_zstd(raw: bytes, level: int) -> bytes:
    proc = subprocess.run(
        ["zstd", f"-{level}", "--stdout", "-q"],
        input=raw,
        capture_output=True,
        check=True,
    )
    return proc.stdout


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("src_dir", type=pathlib.Path, help="Path to roadshield packs/americana")
    parser.add_argument("out_file", type=pathlib.Path, help="Output .pack.zst path")
    parser.add_argument("--level", type=int, default=19, help="zstd compression level")
    args = parser.parse_args()

    raw = pack_directory(args.src_dir)
    compressed = compress_zstd(raw, args.level)
    args.out_file.parent.mkdir(parents=True, exist_ok=True)
    args.out_file.write_bytes(compressed)
    print(f"Packed {args.src_dir} -> {args.out_file} ({len(raw)} B raw, {len(compressed)} B zstd)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
