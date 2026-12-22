"""Writes streak.png, the picture of the textured ribbon: 64 by 16, white, its alpha a
soft band along the middle with three darker gaps along its length, so it shows that a
ribbon's u runs along its age and its v across it. Standard library only; the same bytes
every time.

    python3 fixtures/ribbons/art/make.py
"""
import os
import struct
import zlib

WIDE, HIGH = 64, 16


def chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


rows = b""
for y in range(HIGH):
    rows += b"\x00"
    across = 1 - abs((y + 0.5) / HIGH * 2 - 1)
    for x in range(WIDE):
        gap = 0.35 if x % 16 >= 12 else 1.0
        alpha = round(255 * min(1.0, across * 1.6) * gap)
        rows += bytes([255, 255, 255, alpha])
png = (
    b"\x89PNG\r\n\x1a\n"
    + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDE, HIGH, 8, 6, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(rows, 9))
    + chunk(b"IEND", b"")
)
with open(os.path.join(os.path.dirname(__file__), "streak.png"), "wb") as out:
    out.write(png)
