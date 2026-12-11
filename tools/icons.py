#!/usr/bin/env python3
"""The app icons, stdlib only (make icons, in the build container).

pkg/icon.png (80x80) and pkg/largeIcon.png (130x130), the sizes appinfo.json wants. The webocu
apps' tile (the dark gradient in a box rounded at 0.22 of its side) with an amber sun behind three
slats of a blind: the picture, dimmed.
"""
import math
import os
import struct
import sys
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BG_TOP = (16, 24, 40)
BG_BOTTOM = (8, 11, 18)
SUN_TOP = (255, 196, 64)
SUN_BOTTOM = (255, 122, 26)
SLAT = (10, 13, 19)
SLAT_ALPHA = 0.82
RAIL = (242, 245, 249)
SS = 4  # supersampling for the edges


def in_box(px, py, n, r):
    cx = min(max(px, r), n - r)
    cy = min(max(py, r), n - r)
    return (px - cx) ** 2 + (py - cy) ** 2 <= r * r


def mix(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def colour(px, py, n):
    """The colour at a sample point, or None outside the tile."""
    if not in_box(px, py, n, n * 0.22):
        return None
    c = mix(BG_TOP, BG_BOTTOM, py / n)
    cx, cy, r = n * 0.5, n * 0.52, n * 0.27
    if math.hypot(px - cx, py - cy) <= r:
        c = mix(SUN_TOP, SUN_BOTTOM, (py - (cy - r)) / (2 * r))
    # The blind's rail, then three slats over the lower part of the sun.
    if n * 0.17 <= py <= n * 0.21 and n * 0.16 <= px <= n * 0.84:
        c = RAIL
    for top in (0.50, 0.61, 0.72):
        if n * top <= py <= n * (top + 0.065) and n * 0.16 <= px <= n * 0.84:
            c = mix(c, SLAT, SLAT_ALPHA)
    return c


def draw(size):
    n = size * SS
    rows = []
    for y in range(size):
        row = bytearray()
        for x in range(size):
            acc, cover = [0.0, 0.0, 0.0], 0
            for sy in range(SS):
                for sx in range(SS):
                    c = colour(x * SS + sx + 0.5, y * SS + sy + 0.5, n)
                    if c is not None:
                        cover += 1
                        for i in range(3):
                            acc[i] += c[i]
            if cover:
                row += bytes(int(round(acc[i] / cover)) for i in range(3))
                row.append(int(round(255 * cover / (SS * SS))))
            else:
                row += b"\0\0\0\0"
        rows.append(bytes(row))
    return rows


def png(size, rows):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    raw = b"".join(b"\0" + r for r in rows)
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def main():
    for name, size in (("icon.png", 80), ("largeIcon.png", 130)):
        path = os.path.join(ROOT, "pkg", name)
        with open(path, "wb") as f:
            f.write(png(size, draw(size)))
        print(path, size)


if __name__ == "__main__":
    sys.exit(main())
