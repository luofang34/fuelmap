#!/usr/bin/env python3
"""Builds offline PMTiles v3 packs (world vector basemap, regional Terrarium DEM topo, glyphs)
and emits `offline_packs.json` matching `fuelmap_core::OfflinePackCatalog`.

Uses Python 3 standard library only (zero third-party pip dependencies).
"""

from __future__ import annotations

import argparse
import concurrent.futures
import datetime as dt
import gzip
import hashlib
import json
import math
import os
import struct
import sys
import tempfile
import urllib.request

PLANET_TILEJSON_URL = "https://tiles.openfreemap.org/planet"
MAPTERHORN_TILEJSON_URL = "https://tiles.mapterhorn.com/tilejson.json"
FONT_BASE_URL = "https://tiles.openfreemap.org/fonts"
USER_AGENT = "FuelMap-OfflinePackBuilder/0.1"

FONT_STACKS = ["Noto Sans Regular", "Noto Sans Bold", "Noto Sans Italic"]
FONT_RANGES = ["0-255", "256-511", "8192-8447", "9728-9983"]


def zxy_to_tile_id(z: int, x: int, y: int) -> int:
    if z == 0:
        return 0
    acc = sum(1 << (2 * tz) for tz in range(z))
    n = 1 << z
    px, py = x, y
    d = 0
    s = n >> 1
    while s > 0:
        rx = 1 if (px & s) > 0 else 0
        ry = 1 if (py & s) > 0 else 0
        d += s * s * ((3 * rx) ^ ry)
        if ry == 0:
            if rx == 1:
                px = s - 1 - px
                py = s - 1 - py
            px, py = py, px
        s >>= 1
    return acc + d


def lon_lat_to_tile(lon: float, lat: float, z: int) -> tuple[int, int]:
    lat_c = max(min(lat, 85.05112878), -85.05112878)
    n = 1 << z
    x = int((lon + 180.0) / 360.0 * n)
    lat_rad = math.radians(lat_c)
    y = int((1.0 - math.asinh(math.tan(lat_rad)) / math.pi) / 2.0 * n)
    return max(0, min(n - 1, x)), max(0, min(n - 1, y))


def encode_varint(val: int) -> bytes:
    out = bytearray()
    while val >= 0x80:
        out.append((val & 0x7F) | 0x80)
        val >>= 7
    out.append(val)
    return bytes(out)


def encode_directory(entries: list[tuple[int, int, int, int]]) -> bytes:
    out = bytearray(encode_varint(len(entries)))
    last_id = 0
    for tid, _, _, _ in entries:
        out.extend(encode_varint(tid - last_id))
        last_id = tid
    for _, _, _, run_len in entries:
        out.extend(encode_varint(run_len))
    for _, _, length, _ in entries:
        out.extend(encode_varint(length))
    expected_next_offset = 0
    for idx, (_, offset, length, run_len) in enumerate(entries):
        if idx > 0 and offset == expected_next_offset:
            out.extend(encode_varint(0))
        else:
            out.extend(encode_varint(offset + 1))
        expected_next_offset = offset + length if run_len > 0 else offset
    return gzip.compress(bytes(out), compresslevel=9)


def write_pmtiles_v3(
    out_path: str,
    tile_entries: list[tuple[int, bytes]],
    metadata: dict[str, object],
    tile_type: int,
    tile_compression: int,
    min_zoom: int,
    max_zoom: int,
    bounds: tuple[float, float, float, float],
) -> tuple[str, int]:
    tile_entries.sort(key=lambda item: item[0])
    entries: list[tuple[int, int, int, int]] = []
    tile_blob = bytearray()
    dedup: dict[bytes, tuple[int, int]] = {}
    for tid, payload in tile_entries:
        cached = dedup.get(payload)
        if cached is None:
            off = len(tile_blob)
            ln = len(payload)
            tile_blob.extend(payload)
            dedup[payload] = (off, ln)
        else:
            off, ln = cached
        entries.append((tid, off, ln, 1))

    root_dir = encode_directory(entries)
    meta_gz = gzip.compress(json.dumps(metadata, separators=(",", ":")).encode("utf-8"), compresslevel=9)

    header_len = 127
    root_off = header_len
    root_len = len(root_dir)
    meta_off = root_off + root_len
    meta_len = len(meta_gz)
    leaf_off = meta_off + meta_len
    leaf_len = 0
    tile_off = leaf_off + leaf_len
    tile_len = len(tile_blob)

    west, south, east, north = bounds
    header = bytearray(header_len)
    header[0:7] = b"PMTiles"
    header[7] = 3
    struct.pack_into(
        "<QQQQQQQQQQ",
        header,
        8,
        root_off,
        root_len,
        meta_off,
        meta_len,
        leaf_off,
        leaf_len,
        tile_off,
        tile_len,
        len(entries),
        len(entries),
    )
    struct.pack_into("<Q", header, 88, len(dedup))
    header[96] = 0  # clustered = false
    header[97] = 2  # internal_compression = gzip
    header[98] = tile_compression
    header[99] = tile_type
    header[100] = min_zoom
    header[101] = max_zoom
    struct.pack_into(
        "<iiii",
        header,
        102,
        int(round(west * 1e7)),
        int(round(south * 1e7)),
        int(round(east * 1e7)),
        int(round(north * 1e7)),
    )
    header[118] = max_zoom
    struct.pack_into(
        "<ii",
        header,
        119,
        int(round(((west + east) * 0.5) * 1e7)),
        int(round(((south + north) * 0.5) * 1e7)),
    )

    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    digest = hashlib.sha256()
    with open(out_path, "wb") as fp:
        for chunk in (bytes(header), root_dir, meta_gz, bytes(tile_blob)):
            fp.write(chunk)
            digest.update(chunk)
    total_size = header_len + root_len + meta_len + tile_len
    return digest.hexdigest(), total_size


def fetch_url(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=25) as resp:
        return resp.read()


def ensure_gzip(raw: bytes) -> bytes:
    if len(raw) >= 2 and raw[0] == 0x1F and raw[1] == 0x8B:
        return raw
    return gzip.compress(raw, compresslevel=6)


def parse_bbox(raw: str) -> tuple[float, float, float, float]:
    parts = [float(p.strip()) for p in raw.split(",")]
    if len(parts) != 4:
        raise ValueError("bbox must be 'west,south,east,north'")
    west, south, east, north = parts
    if not (-180.0 <= west < east <= 180.0 and -85.1 <= south < north <= 85.1):
        raise ValueError("bbox coordinates out of range")
    return west, south, east, north


def build_world_basemap(out_dir: str, max_zoom: int) -> dict[str, object]:
    tj = json.loads(fetch_url(PLANET_TILEJSON_URL).decode("utf-8"))
    template = str((tj.get("tiles") or [])[0])
    coords = [
        (zxy_to_tile_id(z, x, y), z, x, y)
        for z in range(0, max_zoom + 1)
        for x in range(1 << z)
        for y in range(1 << z)
    ]

    def _job(item: tuple[int, int, int, int]) -> tuple[int, bytes]:
        tid, z, x, y = item
        url = template.replace("{z}", str(z)).replace("{x}", str(x)).replace("{y}", str(y))
        return tid, ensure_gzip(fetch_url(url))

    with concurrent.futures.ThreadPoolExecutor(max_workers=24) as pool:
        tiles = list(pool.map(_job, coords))

    bounds = (-180.0, -85.051129, 180.0, 85.051129)
    out_path = os.path.join(out_dir, "world_basemap.pmtiles")
    sha, size = write_pmtiles_v3(
        out_path,
        tiles,
        {
            "name": f"FuelMap Offline Global Basemap (OpenMapTiles z0-z{max_zoom})",
            "format": "pbf",
            "minzoom": 0,
            "maxzoom": max_zoom,
            "bounds": list(bounds),
            "vector_layers": tj.get("vector_layers", []),
            "attribution": "© OpenFreeMap © OpenMapTiles © OpenStreetMap contributors",
        },
        tile_type=1,  # mvt
        tile_compression=2,  # gzip
        min_zoom=0,
        max_zoom=max_zoom,
        bounds=bounds,
    )
    return {
        "id": f"world-basemap-z0-z{max_zoom}",
        "name": f"World Basemap (z0-z{max_zoom})",
        "kind": "world_basemap",
        "region_code": "global",
        "bounds": {"south": bounds[1], "west": bounds[0], "north": bounds[3], "east": bounds[2]},
        "min_zoom": 0,
        "max_zoom": max_zoom,
        "sha256": sha,
        "byte_size": size,
        "download_url": "world_basemap.pmtiles",
        "attribution": "© OpenFreeMap © OpenMapTiles © OpenStreetMap contributors",
    }


def build_topo_region(
    out_dir: str,
    pack_id: str,
    name: str,
    bbox: tuple[float, float, float, float],
    min_zoom: int,
    max_zoom: int,
) -> dict[str, object]:
    tj = json.loads(fetch_url(MAPTERHORN_TILEJSON_URL).decode("utf-8"))
    template = str((tj.get("tiles") or [])[0])
    west, south, east, north = bbox
    coords: list[tuple[int, int, int, int]] = []
    for z in range(min_zoom, max_zoom + 1):
        x0, y0 = lon_lat_to_tile(west, north, z)
        x1, y1 = lon_lat_to_tile(east, south, z)
        for x in range(min(x0, x1), max(x0, x1) + 1):
            for y in range(min(y0, y1), max(y0, y1) + 1):
                coords.append((zxy_to_tile_id(z, x, y), z, x, y))

    def _job(item: tuple[int, int, int, int]) -> tuple[int, bytes] | None:
        tid, z, x, y = item
        url = template.replace("{z}", str(z)).replace("{x}", str(x)).replace("{y}", str(y))
        try:
            return tid, fetch_url(url)
        except urllib.error.HTTPError as exc:
            if exc.code == 404:
                return None
            raise

    with concurrent.futures.ThreadPoolExecutor(max_workers=16) as pool:
        tiles = [item for item in pool.map(_job, coords) if item is not None]

    out_name = f"{pack_id}.pmtiles"
    out_path = os.path.join(out_dir, out_name)
    sha, size = write_pmtiles_v3(
        out_path,
        tiles,
        {
            "name": name,
            "format": "webp",
            "encoding": "terrarium",
            "minzoom": min_zoom,
            "maxzoom": max_zoom,
            "bounds": list(bbox),
            "attribution": "© Mapterhorn",
        },
        tile_type=4,  # webp
        tile_compression=1,  # none
        min_zoom=min_zoom,
        max_zoom=max_zoom,
        bounds=bbox,
    )
    return {
        "id": pack_id,
        "name": name,
        "kind": "regional_topo_dem",
        "region_code": pack_id,
        "bounds": {"south": south, "west": west, "north": north, "east": east},
        "min_zoom": min_zoom,
        "max_zoom": max_zoom,
        "sha256": sha,
        "byte_size": size,
        "download_url": out_name,
        "attribution": "© Mapterhorn",
    }


def download_glyphs(out_dir: str) -> None:
    for stack in FONT_STACKS:
        stack_dir = os.path.join(out_dir, "glyphs", stack)
        os.makedirs(stack_dir, exist_ok=True)
        for rng in FONT_RANGES:
            url = f"{FONT_BASE_URL}/{urllib.parse.quote(stack)}/{rng}.pbf"
            data = fetch_url(url)
            with open(os.path.join(stack_dir, f"{rng}.pbf"), "wb") as fp:
                fp.write(data)


def run_self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        out_path = os.path.join(tmp, "test.pmtiles")
        sha, size = write_pmtiles_v3(
            out_path,
            [(0, gzip.compress(b"tile-0")), (1, gzip.compress(b"tile-1"))],
            {"name": "self-test"},
            tile_type=1,
            tile_compression=2,
            min_zoom=0,
            max_zoom=1,
            bounds=(-10.0, -10.0, 10.0, 10.0),
        )
        with open(out_path, "rb") as fp:
            raw = fp.read()
        assert raw[:7] == b"PMTiles", "invalid PMTiles magic"
        assert raw[7] == 3, "invalid PMTiles version"
        assert len(raw) == size, "size mismatch"
        assert hashlib.sha256(raw).hexdigest() == sha, "sha256 mismatch"
        manifest = {"schema_version": 1, "generated_at": "2026-12-28T00:00:00Z", "packs": []}
        assert json.loads(json.dumps(manifest))["schema_version"] == 1
    print("build-offline-topo-pack self-test OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Build FuelMap offline PMTiles v3 packs.")
    parser.add_argument("--out-dir", default="dist/offline-packs")
    parser.add_argument("--world-basemap", action="store_true")
    parser.add_argument("--world-max-zoom", type=int, default=5)
    parser.add_argument("--topo-region", help="Pack ID for regional Terrarium DEM topo archive")
    parser.add_argument("--name", help="Human-readable regional topo pack name")
    parser.add_argument("--bbox", help="Region bbox as west,south,east,north")
    parser.add_argument("--min-zoom", type=int, default=0)
    parser.add_argument("--max-zoom", type=int, default=9)
    parser.add_argument("--glyphs", action="store_true")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    os.makedirs(args.out_dir, exist_ok=True)
    packs: list[dict[str, object]] = []
    if args.world_basemap:
        packs.append(build_world_basemap(args.out_dir, args.world_max_zoom))
    if args.topo_region:
        if not args.bbox:
            parser.error("--bbox is required with --topo-region")
        packs.append(
            build_topo_region(
                args.out_dir,
                args.topo_region,
                args.name or args.topo_region,
                parse_bbox(args.bbox),
                args.min_zoom,
                args.max_zoom,
            )
        )
    if args.glyphs:
        download_glyphs(args.out_dir)

    catalog = {
        "schema_version": 1,
        "generated_at": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "packs": packs,
    }
    manifest_path = os.path.join(args.out_dir, "offline_packs.json")
    with open(manifest_path, "w", encoding="utf-8") as fp:
        json.dump(catalog, fp, indent=2)
    print(f"wrote {manifest_path} ({len(packs)} packs)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
