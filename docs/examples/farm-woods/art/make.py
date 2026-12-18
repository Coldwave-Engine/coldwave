#!/usr/bin/env python3
"""Writes the valley's ground beside this file with Python's standard library: vale.png, the
heights (a 16-bit grey picture: a valley that winds from north to south between wooded
hills), and the two pictures it is drawn in, meadow.png and ridge.png.

    python3 art/make.py
"""
import math
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
SIDE, SIZE, HIGH = 256, 720.0, 44.0


def png(path, width, height, rows, depth, colour):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    raw = b"".join(b"\x00" + row for row in rows)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, depth, colour, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def smooth(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def lattice(ix, iy, seed):
    n = (ix * 374761393 + iy * 668265263 + seed * 2147483647) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def noise(x, y, seed, wrap=0):
    ix, iy = math.floor(x), math.floor(y)
    fx, fy = x - ix, y - iy
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    def at(i, j):
        return lattice(i % wrap if wrap else i, j % wrap if wrap else j, seed)
    top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * fx
    bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * fx
    return top + (bottom - top) * fy


def middle(z):
    """Where the valley's floor is, across, at z: the road runs along it (woods.luau's too)."""
    return 34 * math.sin(z / 95.0)


def height(x, z):
    away = abs(x - middle(z))
    h = 30.0 * smooth(16, 170, away) + noise(x / 60 + 3, z / 60 + 7, 1) * 9.0 * smooth(10, 90, away)
    return h + noise(x / 21, z / 21, 2) * 1.4 + 1.0


rows = []
for j in range(SIDE):
    z = (j / (SIDE - 1) - 0.5) * SIZE
    row = bytearray()
    for i in range(SIDE):
        x = (i / (SIDE - 1) - 0.5) * SIZE
        row += struct.pack(">H", round(min(1.0, max(0.0, height(x, z) / HIGH)) * 65535))
    rows.append(bytes(row))
png(HERE / "vale.png", SIDE, SIDE, rows, 16, 0)


def patches(path, low, high, seed):
    side = 128
    rows = []
    for j in range(side):
        row = bytearray()
        for i in range(side):
            t = noise(i / 16, j / 16, seed, 8) * 0.65 + noise(i / 5.33, j / 5.33, seed + 1, 24) * 0.35
            t = smooth(0.25, 0.75, t)
            row += bytes(round(low[c] + (high[c] - low[c]) * t) for c in range(3))
        rows.append(bytes(row))
    png(path, side, side, rows, 8, 2)


patches(HERE / "meadow.png", (0x66, 0x8a, 0x44), (0x8c, 0xa6, 0x56), 5)
patches(HERE / "ridge.png", (0x5c, 0x7c, 0x42), (0x86, 0x96, 0x52), 9)
