"""Draws the atlas fixture's pictures, pixel by pixel, as PNG files:

  hero/idle.png, hero/run_0.png .. run_3.png   a little runner, 12 by 16, five poses
  coins.png                                    a sheet of four 8 by 8 cells: a coin turning

hero.atlas.toml packs the runner's five onto one page; coins.atlas.toml cuts the sheet.
Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))

COLOURS = {
    ".": (0, 0, 0, 0),
    "k": (24, 20, 28, 255),     # outline
    "s": (240, 196, 150, 255),  # skin
    "r": (214, 64, 60, 255),    # shirt
    "b": (52, 84, 160, 255),    # trousers
    "y": (250, 204, 60, 255),   # gold
    "o": (196, 140, 30, 255),   # gold's edge
    "w": (255, 250, 230, 255),  # shine
}

HEAD = [
    "....kkkk....",
    "...kssssk...",
    "...ksksk....",
    "...kssssk...",
    "....kkkk....",
]
BODY = [
    "...krrrrk...",
    "..krrrrrrk..",
    "..krrrrrrk..",
    "...krrrrk...",
    "...kbbbbk...",
]
LEGS = {
    "idle": ["...kb..bk...", "...kb..bk...", "...kb..bk...", "...kk..kk...", "............", "............"],
    "run_0": ["..kb....bk..", ".kb......bk.", "kk........kk", "............", "............", "............"],
    "run_1": ["...kb..bk...", "..kb....bk..", "..kk....kk..", "............", "............", "............"],
    "run_2": ["....kbbk....", "....kbbk....", "....kkkk....", "............", "............", "............"],
    "run_3": ["...kb..bk...", "....kbbk....", "...kk..kk...", "............", "............", "............"],
}
COIN = [
    ["..kkkk..", ".koyyok.", "koywyyok", "koyyyyok", "koyyyyok", "koyyyyok", ".koyyok.", "..kkkk.."],
    ["...kk...", "..koyk..", ".koywyk.", ".koyyok.", ".koyyok.", ".koyyok.", "..koyk..", "...kk..."],
    ["...kk...", "...kok..", "...kwk..", "...kok..", "...kok..", "...kok..", "...kok..", "...kk..."],
    ["...kk...", "..kyok..", ".kywyok.", ".koyyok.", ".koyyok.", ".koyyok.", "..kyok..", "...kk..."],
]


def png(rows):
    """A PNG file of eight bits a channel, RGBA, from rows of colour letters."""
    height, width = len(rows), len(rows[0])
    raw = b"".join(b"\0" + b"".join(bytes(COLOURS[c]) for c in row) for row in rows)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def write(name, rows):
    path = os.path.join(HERE, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as file:
        file.write(png(rows))


for pose, legs in LEGS.items():
    write(f"hero/{pose}.png", HEAD + BODY + legs)
write("coins.png", ["".join(cell[row] for cell in COIN) for row in range(8)])
