#!/usr/bin/env python3
"""Writes hill.png, the yard's height field: 128 by 128 grey samples, flat (black) within
18 metres of the middle and rising to hills (up to white) beyond. Python's standard library
only. Run it again after changing a number: python3 make.py"""
import math
import struct
import zlib
from pathlib import Path

SIDE = 128     # samples a side: even, 4 to 1024
METRES = 128.0  # the ground's size, as hill.ground.toml says


def height(x, z):
    """0 to 1: 0 is the file's `low`, 1 its `high`."""
    rise = max(0.0, min(1.0, (math.hypot(x, z) - 18) / 14))
    rise = rise * rise * (3 - 2 * rise)
    return rise * (0.6 + 0.4 * math.sin(x * 0.15) * math.cos(z * 0.12))


rows = []
for row in range(SIDE):  # row 0 is at -z
    z = (row / (SIDE - 1) - 0.5) * METRES
    line = bytearray([0])  # PNG's filter byte: none
    for column in range(SIDE):
        x = (column / (SIDE - 1) - 0.5) * METRES
        line.append(round(max(0.0, min(1.0, height(x, z))) * 255))
    rows.append(bytes(line))


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


png = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", SIDE, SIDE, 8, 0, 0, 0, 0))
       + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b""))
(Path(__file__).parent / "hill.png").write_bytes(png)
