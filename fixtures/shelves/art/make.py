"""Draws the shelves fixture's pictures: `python3 make.py` here. Three of 16 by 16 and two
of 24 by 12, each a frame in its own colour round a pattern of its own, so a picture drawn
from another's layer shows; and for nine.toml nine squares of nine sizes, 4 to 20. Written with zlib alone, so the fixture needs nothing beside
Python.
"""
import struct
import zlib


def png(name, rows):
    """Writes `rows` (lists of 0xRRGGBBAA) as an 8-bit RGBA PNG file."""
    height, width = len(rows), len(rows[0])
    raw = b"".join(b"\0" + b"".join(struct.pack(">I", p) for p in row) for row in rows)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    with open(name, "wb") as out:
        out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def picture(width, height, edge, inside, step):
    """A frame of `edge` round `inside` checked every `step` pixels, a clear corner top-left."""
    rows = []
    for y in range(height):
        row = []
        for x in range(width):
            if x == 0 and y == 0:
                row.append(0x00000000)
            elif x in (0, width - 1) or y in (0, height - 1):
                row.append(edge)
            else:
                row.append(inside if (x // step + y // step) % 2 else 0xf4f4f4ff)
        rows.append(row)
    return rows


png("red.png", picture(16, 16, 0xd8423cff, 0x6e1d1aff, 2))
png("green.png", picture(16, 16, 0x5aa83cff, 0x23461aff, 3))
png("blue.png", picture(16, 16, 0x3c5ad8ff, 0x1a2450ff, 4))
png("gold.png", picture(24, 12, 0xf2c230ff, 0x7a5a10ff, 2))
png("plum.png", picture(24, 12, 0xa0408cff, 0x401838ff, 3))
# Nine sizes, one more than a draw binds (frost_gfx's `shelf::SLOTS`).
for n in range(9):
    side = 4 + 2 * n
    edge = (0x30 + 24 * n) << 24 | (0xe0 - 20 * n) << 16 | (0x40 + 16 * n) << 8 | 0xff
    png(f"size{side}.png", picture(side, side, edge, 0x202020ff + (n << 16), 2))
