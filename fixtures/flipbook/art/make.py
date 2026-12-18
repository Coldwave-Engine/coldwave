"""Draws the flipbook fixture's pictures, pixel by pixel, as PNG files:

  hero/run_0.png .. run_5.png    a runner on a canvas of 16 by 24, bobbing: clear round it
  hero/wave_0.png .. wave_3.png  the same figure waving, its arm higher each frame
  hero/banner.png                a banner of 48 by 12 with a clear border, packed turned
  hero/pole.png                  a pole of 10 by 40, which a page of 48 holds only upright

hero.atlas.toml trims, turns and packs them onto pages of at most 48 by 48. Each pixel
of the banner says where it is, so a frame drawn back from the atlas shows any pixel out
of place. Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))

COLOURS = {
    ".": (0, 0, 0, 0),
    "k": (24, 20, 28, 255),     # outline
    "s": (240, 196, 150, 255),  # skin
    "r": (70, 170, 120, 255),   # shirt
    "b": (52, 84, 160, 255),    # trousers
    "w": (255, 250, 230, 255),  # pale
}

HEAD = ["..kkkk..", ".kssssk.", ".ksksks.", ".kssssk.", "..kkkk.."]
BODY = ["..krrk..", ".krrrrk.", ".krrrrk.", "..krrk..", "..kbbk.."]
LEGS = [
    ["..kbbk..", ".kb..bk.", "kb....bk", "kk....kk"],
    ["..kbbk..", "..kbbk..", ".kb..bk.", ".kk..kk."],
    ["..kbbk..", "..kbbk..", "..kbbk..", "..kkkk.."],
    ["..kbbk..", "..kbbk..", ".kb.bk..", ".kk.kk.."],
    ["..kbbk..", ".kb..bk.", ".kb...bk", ".kk...kk"],
    ["..kbbk..", "..kb.bk.", "..kb.bk.", "..kk.kk."],
]


def canvas(width, height):
    return [["."] * width for _ in range(height)]


def stamp(rows, art, left, top):
    for y, line in enumerate(art):
        for x, c in enumerate(line):
            if c != ".":
                rows[top + y][left + x] = c


def runner(legs, bob, arm):
    """The figure on a canvas of 16 by 24, its feet on row 22 (or bobbed up a row)."""
    rows = canvas(16, 24)
    top = 8 - bob
    stamp(rows, HEAD + BODY + legs, 4, top)
    if arm is not None:
        # An arm raised to the right, `arm` rows up from the shoulder.
        for up in range(arm + 1):
            rows[top + 6 - up][12 + min(up, 2)] = "s"
    return rows


def png(pixels):
    """A PNG file of eight bits a channel, RGBA, from rows of RGBA tuples."""
    height, width = len(pixels), len(pixels[0])
    raw = b"".join(b"\0" + b"".join(bytes(p) for p in row) for row in pixels)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def write(name, pixels):
    path = os.path.join(HERE, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as file:
        file.write(png(pixels))


def letters(rows):
    return [[COLOURS[c] for c in row] for row in rows]


for at, legs in enumerate(LEGS):
    write(f"hero/run_{at}.png", letters(runner(legs, at % 2, None)))
for at in range(4):
    write(f"hero/wave_{at}.png", letters(runner(LEGS[2], 0, at)))

# The banner: a border of two clear pixels round 44 by 8, each pixel its own colour.
banner = [[(0, 0, 0, 0)] * 48 for _ in range(12)]
for y in range(2, 10):
    for x in range(2, 46):
        banner[y][x] = (30 + x * 5, 30 + y * 20, 220 - x * 4, 255)
write("hero/banner.png", banner)

# The pole: 10 by 40, solid but for a clear column at each side.
pole = [[(0, 0, 0, 0)] * 10 for _ in range(40)]
for y in range(40):
    for x in range(1, 9):
        pole[y][x] = (180 - y * 3, 120 + x * 10, 60 + y * 4, 255)
write("hero/pole.png", pole)
