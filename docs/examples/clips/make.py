#!/usr/bin/env python3
"""Draws the animation sample's picture with the standard library: hero.png, four
16-pixel frames of a walking square. Run it again to make the same bytes."""
import struct
import zlib
from pathlib import Path


def png(path, width, height, pixel):
    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(width)) for y in range(height))
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def hero(x, y):
    frame, u = divmod(x, 16)
    lift = (0, 1, 0, 1)[frame]
    if y < 2 + lift or y > 15 or u < 2 or u > 13:
        return (0, 0, 0, 0)
    if 5 <= y - lift <= 7 and u in (5, 6, 9, 10):
        return (21, 23, 28, 255)  # eyes
    return (242, 54, 75, 255)


png(Path(__file__).with_name("hero.png"), 64, 16, hero)
