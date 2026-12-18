#!/usr/bin/env python3
"""Writes the farm's ground beside this file with Python's standard library: land.png, the
heights (a 16-bit grey picture: a level yard in the middle, a knoll for the windmill,
rolling meadow round it and hills behind), and the two pictures the ground is drawn in,
meadow.png and ridge.png (soft patches of two greens, which repeat without a seam).

    python3 art/make.py
"""
import math
import struct
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
SIDE, SIZE, HIGH = 256, 320.0, 24.0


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


def height(x, z):
    roll = noise(x / 46 + 9, z / 46 + 4, 1) * 5.0 + noise(x / 19, z / 19, 2) * 1.6
    yard = math.hypot(x / 44.0, (z - 6) / 40.0)
    h = roll * smooth(0.75, 1.6, yard)
    h += 13.0 * smooth(-38, -135, z) + 2.5 * smooth(60, 150, abs(x))
    h += 2.6 * math.exp(-((x - 17) ** 2 + (z + 24) ** 2) / 150.0)
    return h


rows = []
for j in range(SIDE):
    z = (j / (SIDE - 1) - 0.5) * SIZE
    row = bytearray()
    for i in range(SIDE):
        x = (i / (SIDE - 1) - 0.5) * SIZE
        row += struct.pack(">H", round(min(1.0, max(0.0, height(x, z) / HIGH)) * 65535))
    rows.append(bytes(row))
png(HERE / "land.png", SIDE, SIDE, rows, 16, 0)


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
patches(HERE / "ridge.png", (0x74, 0x8c, 0x4c), (0xb0, 0xae, 0x66), 9)
