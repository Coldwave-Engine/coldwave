#!/usr/bin/env python3
"""Draws the hit-spark fixture's pictures with the standard library: spark.png (an 8-pixel
four-pointed star, white, for the colour to tint) and puff.png (four 16-pixel frames of a
puff that opens into a ring and thins). Run it again to make the same bytes."""
import struct
import zlib
from pathlib import Path


def png(path, width, height, pixel):
    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(width)) for y in range(height))
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def spark(x, y):
    dx, dy = abs(x - 3.5), abs(y - 3.5)
    on = (dx < 1 and dy < 4) or (dy < 1 and dx < 4) or (dx < 2 and dy < 2)
    return (255, 255, 255, 255) if on else (0, 0, 0, 0)


def puff(x, y):
    frame, u = divmod(x, 16)
    r = ((u - 7.5) ** 2 + (y - 7.5) ** 2) ** 0.5
    inner, outer = (0, 3, 4, 6)[frame], (4, 6, 7, 8)[frame]
    alpha = (255, 220, 160, 90)[frame]
    return (255, 255, 255, alpha) if inner <= r < outer else (0, 0, 0, 0)


png(Path(__file__).with_name("spark.png"), 8, 8, spark)
png(Path(__file__).with_name("puff.png"), 64, 16, puff)
