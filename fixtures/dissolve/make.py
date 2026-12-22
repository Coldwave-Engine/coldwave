"""Draws the pictures of fixtures/dissolve: `python3 make.py` here.

art/hero.png is a little creature of 16 by 16 with a clear edge a pixel wide all round, so
an outline drawn on its clear pixels (`outline.wgsl`) is inside its quad. art/noise.png is
16 by 16 levels of grey in a fixed pattern, which `dissolve.wgsl` reads whole. art/edge.png
is the grade's own picture, a pixel for each 16 by 16 of the frame: white inside, black at
the frame's edge and in two blocks, which `grade.wgsl` dims; only 0 and 255, so every
device reads them alike. Written with zlib alone, so the fixture needs nothing beside
Python.
"""
import struct
import zlib
from pathlib import Path

SIDE = 16
CLEAR, BODY, BELLY, EYE = (0, 0, 0, 0), (70, 160, 220, 255), (220, 200, 150, 255), (20, 24, 40, 255)

# The creature, a character a pixel: `#` its body, `o` its belly, `e` an eye, `.` clear.
HERO = [
    "................",
    "................",
    "....######......",
    "...########.....",
    "..##e####e##....",
    "..##########....",
    "..###oooo###....",
    "..##oooooo##....",
    "..##oooooo###...",
    "..###oooo#####..",
    "...##########...",
    "....########....",
    "....##....##....",
    "...###....###...",
    "................",
    "................",
]


def png(path, rows):
    """Writes rows of RGBA tuples as an 8-bit RGBA PNG file."""
    raw = b"".join(b"\0" + bytes(c for pixel in row for c in pixel) for row in rows)
    chunk = lambda kind, data: (
        struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    )
    header = struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 6, 0, 0, 0)
    Path(path).write_bytes(
        b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")
    )


colours = {".": CLEAR, "#": BODY, "o": BELLY, "e": EYE}
png("art/hero.png", [[colours[c] for c in line] for line in HERO])
# Levels from 8 to 248 in steps of 16, in a fixed pattern. None of them over 255 is a
# multiple of 1/64, so no threshold the script writes (all such multiples) meets one.
levels = [8 + 16 * k for k in range(16)]
noise = [[levels[(x * 7 + y * 11 + (x * y) % 5) % 16] for x in range(SIDE)] for y in range(SIDE)]
png("art/noise.png", [[(v, v, v, 255) for v in row] for row in noise])
# The frame's edge and two blocks of it, black; the rest white.
EDGE = [
    "##########",
    "#........#",
    "#..##....#",
    "#.....##.#",
    "#........#",
    "##########",
]
png("art/edge.png", [[(0, 0, 0, 255) if c == "#" else (255, 255, 255, 255) for c in line] for line in EDGE])
