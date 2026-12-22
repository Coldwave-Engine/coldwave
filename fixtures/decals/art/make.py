"""Writes chevron.png, the picture the path's decal lays along itself: 32 by 32, white, its
alpha a chevron pointing along u with soft edges, clear at both ends so each one laid
stands alone. Standard library only; the same bytes every time.

    python3 fixtures/decals/art/make.py
"""
import os
import struct
import zlib

SIZE = 32


def chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


rows = b""
for y in range(SIZE):
    rows += b"\x00"
    v = abs((y + 0.5) / SIZE * 2 - 1)
    for x in range(SIZE):
        u = (x + 0.5) / SIZE
        # The band a chevron is: its tip at u 0.8 in the middle, its arms back to 0.2.
        along = u + 0.4 * v
        band = min(along - 0.4, 0.8 - along) / 0.06
        side = (0.9 - v) / 0.1
        alpha = round(255 * max(0.0, min(1.0, band, side)))
        rows += bytes([255, 255, 255, alpha])
png = (
    b"\x89PNG\r\n\x1a\n"
    + chunk(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0))
    + chunk(b"IDAT", zlib.compress(rows, 9))
    + chunk(b"IEND", b"")
)
with open(os.path.join(os.path.dirname(__file__), "chevron.png"), "wb") as out:
    out.write(png)
