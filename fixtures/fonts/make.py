#!/usr/bin/env python3
"""Writes Block.ttf: a TrueType font of our own with two glyphs, a missing-glyph sign that
draws nothing and a square, which stands for `A` and for U+E000 (a private-use
character no ordinary font has). It is the second font of the fixture's chain: it proves
that a character the first font lacks is drawn from the next, and that the first font
wins where both have one. It also writes coin.png, the icon of runs.toml (at the end).
Standard library only; run it from this folder."""
import struct

EM = 1000
# One contour, four points on the curve, each as a step from the one before.
points = [(100, 0), (0, 800), (800, 0), (0, -800)]
square = struct.pack(">hhhhh", 1, 100, 0, 900, 800) + struct.pack(">HH", 3, 0)
square += bytes([0x01] * 4)
square += b"".join(struct.pack(">h", x) for x, _ in points) + b"".join(struct.pack(">h", y) for _, y in points)
square += b"\0" * (len(square) % 2)

tables = {
    b"head": struct.pack(">IIIIHHQQhhhhHHhhh", 0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0, EM, 0, 0, 100, 0, 900, 800, 0, 8, 2, 0, 0),
    b"hhea": struct.pack(">IhhhHhhhhhhhhhhhH", 0x00010000, 800, -200, 0, EM, 100, 100, 900, 1, 0, 0, 0, 0, 0, 0, 0, 2),
    b"maxp": struct.pack(">IH", 0x00005000, 2),
    b"hmtx": struct.pack(">HhHh", EM, 0, EM, 100),
    # Format 12: groups of (first character, last character, first glyph).
    b"cmap": struct.pack(">HHHHI", 0, 1, 3, 10, 12) + struct.pack(">HHIII", 12, 0, 16 + 2 * 12, 0, 2) + struct.pack(">IIIIII", 0x41, 0x41, 1, 0xE000, 0xE000, 1),
    b"loca": struct.pack(">HHH", 0, 0, len(square) // 2),
    b"glyf": square,
}

names = sorted(tables)
offset = 12 + 16 * len(names)
directory, body = b"", b""
for name in names:
    data = tables[name]
    directory += name + struct.pack(">III", 0, offset + len(body), len(data))
    body += data + b"\0" * (-len(data) % 4)

with open("Block.ttf", "wb") as out:
    out.write(struct.pack(">IHHHH", 0x00010000, len(names), 0, 0, 0) + directory + body)

# coin.png: the runs fixture's icon, a coin 15 pixels across, as high as `body`'s letters
# reach above the baseline, so it is drawn a pixel of the picture to a pixel of the frame.
import zlib

SIDE = 15


def coin(x, y):
    d = (x - 7) ** 2 + (y - 7) ** 2
    if d > 49:
        return (0, 0, 0, 0)
    if d > 30:
        return (0xab, 0x52, 0x36, 255)
    return (0xff, 0xec, 0x27, 255) if (x + y) % 5 else (0xff, 0xa3, 0x00, 255)


rows = b"".join(b"\0" + bytes(c for x in range(SIDE) for c in coin(x, y)) for y in range(SIDE))


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


with open("coin.png", "wb") as out:
    head = struct.pack(">IIBBBBB", SIDE, SIDE, 8, 6, 0, 0, 0)
    out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))
