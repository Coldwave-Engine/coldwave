#!/usr/bin/env python3
"""Draws the 2D sample's pictures with the standard library: tiles.png (three 16-pixel
tiles: grass, brick, spike) and hero.png (four 16-pixel frames of a walking square).
Run it again to make the same bytes."""
import struct
import zlib
from pathlib import Path


def png(path, width, height, pixel):
    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(width)) for y in range(height))
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def tile(x, y):
    cell, u = divmod(x, 16)
    if cell == 0:  # grass over earth
        return (86, 160, 72, 255) if y < 4 else (120, 84, 52, 255)
    if cell == 1:  # brick with mortar lines
        mortar = y % 8 == 7 or (u + (4 if (y // 8) % 2 else 0)) % 16 == 15
        return (90, 80, 70, 255) if mortar else (178, 82, 60, 255)
    # a spike on clear ground
    return (220, 220, 230, 255) if abs(u - 7.5) < (16 - y) / 2 and y > 2 else (0, 0, 0, 0)


def hero(x, y):
    frame, u = divmod(x, 16)
    lift = (0, 1, 0, 1)[frame]
    if y < 2 + lift or y > 15 or u < 2 or u > 13:
        return (0, 0, 0, 0)
    if 5 <= y - lift <= 7 and u in (5, 6, 9, 10):
        return (21, 23, 28, 255)  # eyes
    return (242, 54, 75, 255)


png(Path(__file__).with_name("tiles.png"), 48, 16, tile)
png(Path(__file__).with_name("hero.png"), 64, 16, hero)
