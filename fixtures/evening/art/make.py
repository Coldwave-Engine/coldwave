"""Writes the evening fixture's heights (fixtures/ground's, the same bytes): hill.png, 64 by 64 samples of 16-bit grey, a
round hill 2.5 metres high (of the 4 hill.ground.toml makes white) in the middle of a
field 64 metres across, and a low ridge across the far side. Integers only reach the
file, so the same script writes the same bytes. Run it from anywhere: python3 make.py.
"""

import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = 64
SIZE = 64.0
HIGH = 4.0


def height(x, z):
    """Metres at x, z metres from the middle."""
    hill = 2.5 * math.exp(-(x * x + z * z) / (2 * 6.0 * 6.0))
    ridge = 1.2 * math.exp(-((z + 22.0) ** 2) / (2 * 3.0 * 3.0))
    return hill + ridge


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


rows = b""
for j in range(SIDE):
    rows += b"\0"
    for i in range(SIDE):
        x = -SIZE / 2 + i * SIZE / (SIDE - 1)
        z = -SIZE / 2 + j * SIZE / (SIDE - 1)
        rows += struct.pack(">H", round(height(x, z) / HIGH * 65535))
png = b"\x89PNG\r\n\x1a\n"
png += chunk(b"IHDR", struct.pack(">IIBBBBB", SIDE, SIDE, 16, 0, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(rows, 9))
png += chunk(b"IEND", b"")
with open(os.path.join(HERE, "hill.png"), "wb") as out:
    out.write(png)
