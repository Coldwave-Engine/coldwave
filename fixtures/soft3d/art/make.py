"""Writes smoke.png: a sheet of eight cells of 32 by 32 texels (128 by 64), a puff of
smoke's life left to right and then down: a small dense puff that grows, opens into lumps
and thins away. Each cell is white, so a speck's colour tints it, and its alpha is the
puff: soft at its rim, lumpy by a few overlapping balls, 0 at the cell's edge so no cell
bleeds into the next.

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
CELL, ACROSS, DOWN = 32, 4, 2


def png(width, height, pixels):
    """RGBA rows, top first, as a PNG file."""
    raw = b"".join(b"\x00" + bytes(row) for row in pixels)

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def lumps(cell):
    """The balls of cell `cell`: middle x, y and radius in texels, spread as it ages."""
    grown = cell / (ACROSS * DOWN - 1)
    balls = [(15.5, 15.5, 5 + 6 * grown)]
    for k in range(5):
        angle = k * 2.4 + cell * 0.7
        out = 3 + 5 * grown
        balls.append((15.5 + math.cos(angle) * out, 15.5 + math.sin(angle) * out, 3 + 4 * grown))
    return balls


def alpha(cell, x, y):
    grown = cell / (ACROSS * DOWN - 1)
    most = 0.0
    for bx, by, r in lumps(cell):
        d = math.hypot(x + 0.5 - bx, y + 0.5 - by) / r
        most = max(most, max(0.0, 1 - d) ** 1.5)
    # Kept off the cell's last two texels, and thinner as it ages.
    edge = min(x, y, CELL - 1 - x, CELL - 1 - y)
    keep = 0.0 if edge < 2 else 1.0
    return round(255 * min(1.0, most * 1.6) * (1 - 0.55 * grown) * keep)


def sheet():
    rows = []
    for y in range(CELL * DOWN):
        row = []
        for x in range(CELL * ACROSS):
            cell = (y // CELL) * ACROSS + x // CELL
            row.extend((255, 255, 255, alpha(cell, x % CELL, y % CELL)))
        rows.append(row)
    return rows


if __name__ == "__main__":
    with open(os.path.join(HERE, "smoke.png"), "wb") as out:
        out.write(png(CELL * ACROSS, CELL * DOWN, sheet()))
