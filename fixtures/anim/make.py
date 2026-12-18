#!/usr/bin/env python3
"""Draws sheet.png: two rows of four 16 by 16 frames. Row 0 is a walker (a body that bobs,
feet that swap), row 1 a coin that turns. Standard library only; run it from this folder."""
import struct
import zlib

W, H, CELL = 64, 32, 16
pixels = [[(0, 0, 0, 0)] * W for _ in range(H)]


def box(left, top, wide, high, colour):
    for y in range(top, top + high):
        for x in range(left, left + wide):
            pixels[y][x] = colour


BODY, FOOT, EYE, GOLD, SHINE = (242, 54, 75, 255), (236, 234, 230, 255), (21, 23, 28, 255), (255, 236, 39, 255), (255, 250, 200, 255)
for frame in range(4):
    left = frame * CELL
    bob = frame % 2
    box(left + 4, 2 + bob, 8, 9, BODY)
    box(left + 9, 4 + bob, 2, 2, EYE)
    # The feet swap: frame 0 and 2 have one forward, 1 and 3 are passing.
    front, back = ((2, 0), (0, 0), (0, 2), (0, 0))[frame]
    box(left + 4 + front, 12, 3, 3 - (frame % 2), FOOT)
    box(left + 9 - back, 12, 3, 3 - (frame % 2), FOOT)
    # The coin: full face, three quarters, edge on, three quarters.
    wide = (10, 6, 2, 6)[frame]
    box(left + 8 - wide // 2, CELL + 3, wide, 10, GOLD)
    if wide > 2:
        box(left + 8 - wide // 2 + 1, CELL + 4, 1, 8, SHINE)

raw = b"".join(b"\x00" + bytes(channel for pixel in row for channel in pixel) for row in pixels)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


with open("sheet.png", "wb") as out:
    out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))
