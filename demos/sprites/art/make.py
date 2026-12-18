#!/usr/bin/env python3
"""The reference scene's pictures, from Python's standard library alone: 32 small
critters of 16 by 16 pixels, each a soft-edged body (its edge half see-through) in its
own colour with eyes and ears. `sheet.png` holds all 32 on one page of 128 by 64 (eight
across, four down); `page1.png` to `page4.png` hold the same pixels a quarter each (64 by
32, four across, two down), for the scene that draws from several pictures.

    python3 demos/sprites/art/make.py
"""
from pathlib import Path
import colorsys
import struct
import zlib

HERE = Path(__file__).resolve().parent


def png(path, width, height, pixel):
    raw = b''.join(b'\0' + b''.join(bytes(pixel(x, y)) for x in range(width)) for y in range(height))

    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))

    path.write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0))
                     + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))


def critter(cell, x, y):
    """The pixel at X, Y (0 to 15, top first) of critter CELL (0 to 31)."""
    r, g, b = (round(c * 255) for c in colorsys.hsv_to_rgb((cell * 0.618034) % 1.0, 0.55, 0.95))
    # Ears: two columns above the body, longer on every other critter.
    ear = 4 if cell % 2 else 2
    if 6 - ear <= y < 6 and x in (4, 5, 10, 11):
        return (r, g, b, 255)
    dx, dy = (x - 7.5) / 6.5, (y - 10.5) / 5.0
    d = dx * dx + dy * dy
    if d > 1.0:
        return (0, 0, 0, 0)
    if y == 9 and x in (5, 10):
        return (24, 28, 40, 255)
    # The edge is half see-through, so the scene has partial alpha everywhere.
    return (r, g, b, 128 if d > 0.7 else 255)


def sheet(x, y):
    return critter((y // 16) * 8 + x // 16, x % 16, y % 16)


png(HERE / 'sheet.png', 128, 64, sheet)
for page in range(4):
    # Page P holds the critters whose cell divided by 8 is P, as the scene asks for them.
    png(HERE / f'page{page + 1}.png', 64, 32,
        lambda x, y, page=page: critter(page * 8 + (y // 16) * 4 + x // 16, x % 16, y % 16))
