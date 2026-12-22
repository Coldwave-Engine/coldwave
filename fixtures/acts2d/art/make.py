"""Draws hero.png for fixtures/acts2d: seven cells of 16 by 16 in a row, one colour a
state, so a frame shows which clip plays: idle, run (two), jump, fall, land (two).

    python3 make.py
"""
import struct
import zlib
from pathlib import Path

CELLS = [(90, 160, 220), (240, 170, 60), (250, 200, 90), (120, 220, 120), (200, 90, 200), (230, 80, 80), (250, 120, 120)]
SIDE = 16


def png(width, height, rows):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    raw = b"".join(b"\0" + bytes(row) for row in rows)
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


rows = []
for y in range(SIDE):
    row = []
    for colour in CELLS:
        for x in range(SIDE):
            edge = x in (0, SIDE - 1) or y in (0, SIDE - 1)
            row += [*(c // 2 for c in colour), 255] if edge else [*colour, 255]
    rows.append(row)
Path(__file__).with_name("hero.png").write_bytes(png(SIDE * len(CELLS), SIDE, rows))
