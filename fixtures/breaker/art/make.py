#!/usr/bin/env python3
"""Draws Breaker's pictures, pixel by pixel, from one small palette. Standard library only.

  bricks.png  128x8    the brick tileset: cells 16 wide and 8 high, one a brick
  things.png  64x40    paddles, the ball, capsules, the life mark, sparks
  field.png   240x196  the playfield floor and its walls (drawn in the world, so it shakes)
  panel.png   96x180   the side panel (drawn on the screen, so it does not)
  shade.png   4x4      a dark see-through sheet behind the screens
"""
import pathlib
import struct
import zlib

P = {
    ".": (0, 0, 0, 0),
    "k": (0x0B, 0x0C, 0x10, 255),
    "n": (0x10, 0x12, 0x16, 255),
    "d": (0x15, 0x17, 0x1C, 255),
    "e": (0x1A, 0x1D, 0x23, 255),
    "s": (0x21, 0x24, 0x2C, 255),
    "S": (0x2B, 0x2F, 0x38, 255),
    "m": (0x3A, 0x3F, 0x4B, 255),
    "M": (0x4E, 0x54, 0x62, 255),
    "g": (0x8F, 0x93, 0x9D, 255),
    "v": (0xC4, 0xC1, 0xBA, 255),
    "w": (0xEC, 0xEA, 0xE6, 255),
    "r": (0xF2, 0x36, 0x4B, 255),
    "R": (0xA8, 0x1F, 0x33, 255),
    "q": (0x6E, 0x16, 0x26, 255),
    "p": (0xFF, 0x78, 0x85, 255),
    "y": (0xD9, 0xB9, 0x8A, 255),
    "Y": (0xFB, 0xE6, 0xB8, 255),
    "o": (0x8A, 0x5A, 0x34, 255),
    "O": (0xB0, 0x86, 0x55, 255),
}


class Picture:
    def __init__(self, width, height, fill="."):
        self.width, self.height = width, height
        self.pixels = [[P[fill]] * width for _ in range(height)]

    def put(self, x, y, colour):
        if 0 <= x < self.width and 0 <= y < self.height:
            self.pixels[y][x] = P[colour] if isinstance(colour, str) else colour

    def draw(self, left, top, rows):
        for y, row in enumerate(rows):
            for x, letter in enumerate(row):
                if letter != ".":
                    self.put(left + x, top + y, letter)

    def fill(self, left, top, width, height, colour):
        for y in range(top, top + height):
            for x in range(left, left + width):
                self.put(x, y, colour)

    def save(self, path):
        raw = b"".join(b"\x00" + bytes(v for pixel in row for v in pixel) for row in self.pixels)

        def chunk(kind, data):
            body = kind + data
            return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

        header = struct.pack(">IIBBBBB", self.width, self.height, 8, 6, 0, 0, 0)
        png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9))
        path.write_bytes(png + chunk(b"IEND", b""))
        print(f"{path.name}: {self.width}x{self.height}, {path.stat().st_size} bytes")


# ------------------------------------------------------------------ bricks
# Each brick is 16x8 with a one-pixel gap on its right and bottom, so rows read as bricks.

def plain(top, body, low):
    return [
        top * 15 + ".",
        top + body * 13 + low + ".",
        top + body * 13 + low + ".",
        top + body * 13 + low + ".",
        top + body * 13 + low + ".",
        top + body * 13 + low + ".",
        low * 15 + ".",
        "." * 16,
    ]


BRICKS = {
    "r": plain("p", "r", "R"),
    "g": plain("Y", "y", "o"),
    "w": plain("w", "v", "g"),
    # Steel: two hits. Rivets, a band of light.
    "s": [
        "ggggggggggggggg.",
        "gMMMMMMMMMMMMMm.",
        "gMwMMMMMMMMMwMm.",
        "gMMMggggggMMMMm.",
        "gMwMMMMMMMMMwMm.",
        "gMMMMMMMMMMMMMm.",
        "mmmmmmmmmmmmmmm.",
        "................",
    ],
    # Steel after one hit.
    "c": [
        "ggggggggkgggggg.",
        "gMMMMMMkMMMMMMm.",
        "gMwMMMMkkMMMwMm.",
        "gMMMgggMkgMMMMm.",
        "gMwMMMMkMMMMwMm.",
        "gMMMMMkMMMMMMMm.",
        "mmmmmmkmmmmmmmm.",
        "................",
    ],
    # Iron: never breaks. Dark, with gold studs.
    "x": [
        "mmmmmmmmmmmmmmm.",
        "mysssssssssssyS.",
        "msSSsSSsSSsSSsS.",
        "mssSSsSSsSSsSsS.",
        "msSSsSSsSSsSSsS.",
        "mysssssssssssyS.",
        "SSSSSSSSSSSSSSS.",
        "................",
    ],
    # Powder: takes its neighbours with it.
    "e": [
        "RRRRRRRRRRRRRRR.",
        "RqqqqqqYqqqqqqq.",
        "RqqqqqYyYqqqqqq.",
        "RqqqqYyryYqqqqq.",
        "RqqqqqYyYqqqqqq.",
        "RqqqqqqYqqqqqqq.",
        "qqqqqqqqqqqqqqq.",
        "................",
    ],
}
ORDER = "rgwscxe"  # the legend is rRgGwWsScCxXeE


def bricks():
    picture = Picture(128, 8)
    for at, kind in enumerate(ORDER):
        picture.draw(at * 16, 0, BRICKS[kind])
    return picture


# ------------------------------------------------------------------ things

def paddle(width):
    """A paddle `width` wide: red ends with gold caps, a pale deck between."""
    rows = [
        "." + "Y" * 3 + "w" * (width - 8) + "Y" * 3 + ".",
        "Y" + "prr" + "v" * (width - 8) + "rrp" + "Y",
        "y" + "rrr" + "g" * (width - 8) + "rrr" + "y",
        "y" + "rRR" + "M" * (width - 8) + "RRr" + "y",
        "o" + "RRq" + "m" * (width - 8) + "qRR" + "o",
        "." + "ooo" + "S" * (width - 8) + "ooo" + ".",
    ]
    return rows


BALL = [
    ".wwww.",
    "wwwwYy",
    "wwwYYy",
    "wwYYyy",
    "wYYyyo",
    ".yyyo.",
]

LIFE = [
    ".YwwwwwwY.",
    "yrrgggrrry"[:10],
    ".oRmmmmRo.",
]


def capsule(body, low, glyph):
    rows = [
        "..wwwwwwwwww..",
        ".w" + body * 10 + low + ".",
        "w" + body * 12 + low,
        "w" + body * 12 + low,
        "w" + body * 12 + low,
        "." + low * 12 + ".",
        "..............",
    ]
    rows = [list(row) for row in rows]
    for y, line in enumerate(glyph):
        for x, letter in enumerate(line):
            if letter != ".":
                rows[1 + y][4 + x] = letter
    return ["".join(row) for row in rows]


GLYPH_WIDE = ["k....k", "kk..kk", "kkkkkk", "kk..kk"]
GLYPH_MULTI = [".k..k.", "......", "..kk..", "..kk.."]
GLYPH_SLOW = ["kkkkkk", ".k..k.", "..kk..", ".kkkk."]

SPARK = ["..Y..", ".YwY.", "YwwwY", ".YwY.", "..Y.."]
RING = [
    "..YYYYYY..",
    ".Y......Y.",
    "Y........Y",
    "Y........Y",
    "Y........Y",
    "Y........Y",
    ".Y......Y.",
    "..YYYYYY..",
]


def things():
    picture = Picture(64, 40)
    picture.draw(0, 0, paddle(32))
    picture.draw(0, 8, paddle(48))
    picture.draw(36, 0, BALL)
    picture.draw(44, 0, LIFE)
    picture.draw(0, 16, capsule("y", "o", GLYPH_WIDE))
    picture.draw(16, 16, capsule("r", "R", GLYPH_MULTI))
    picture.draw(32, 16, capsule("v", "g", GLYPH_SLOW))
    picture.draw(48, 16, SPARK)
    picture.draw(0, 24, RING)
    # A dim life mark: one that has been spent.
    picture.draw(12, 26, [".mMMMMMMm.", "mSSSSSSSSm", ".sSSSSSSs."])
    return picture


# ------------------------------------------------------------------ the field

def field():
    """240x196. The world's (0, 0) is at pixel (8, 188): the walls are 8 thick inside
    x 0..224, y up to 180, and there is 8 of spare wall all round for the shake."""
    picture = Picture(240, 196, "n")
    left, top, right, bottom = 16, 16, 224, 196  # the floor, in picture pixels
    picture.fill(left, top, right - left, bottom - top, "d")
    # The floor: a faint weave, a little lighter up where the bricks are.
    for y in range(top, bottom):
        for x in range(left, right):
            gx, gy = (x - left) % 16, (y - top) % 16
            if gx == 0 and gy == 0:
                picture.put(x, y, "S")
            elif (gx == 8 and gy == 8):
                picture.put(x, y, "s")
            elif gx == 0 or gy == 0:
                if (x + y) % 2 == 0:
                    picture.put(x, y, "e")
    # Walls: left, right, top. A lit inner edge, bolts every 16.
    for x0 in (0, right):
        picture.fill(x0, 0, 16, 196, "s")
    picture.fill(0, 0, 240, 16, "s")
    for y in range(8, 196):
        picture.put(left - 1, y, "M")
        picture.put(left - 2, y, "m")
        picture.put(right, y, "M")
        picture.put(right + 1, y, "m")
        picture.put(left - 8, y, "S")
        picture.put(right + 7, y, "S")
    for x in range(8, 232):
        picture.put(x, top - 1, "M")
        picture.put(x, top - 2, "m")
        picture.put(x, top - 8, "S")
    for y in range(20, 196, 16):
        for x0 in (left - 6, right + 3):
            picture.fill(x0, y, 2, 2, "y" if (y // 16) % 4 == 1 else "M")
            picture.put(x0, y + 1, "o" if (y // 16) % 4 == 1 else "m")
    for x in range(22, 224, 16):
        picture.fill(x, top - 6, 2, 2, "y" if (x // 16) % 4 == 1 else "M")
    # A red line low on the floor: under it a ball is lost.
    for x in range(left, right):
        if (x - left) % 4 < 2:
            picture.put(x, 188 - 3, "q")
    return picture


def panel():
    picture = Picture(96, 180, "n")
    # The edge by the field.
    picture.fill(0, 0, 1, 180, "k")
    picture.fill(1, 0, 1, 180, "S")
    # Framed plates for the title, the score, the combo, the level and the lives.
    def plate(top, height, accent="S"):
        picture.fill(8, top, 80, height, "d")
        for x in range(8, 88):
            picture.put(x, top, accent)
            picture.put(x, top + height - 1, "s")
        for y in range(top, top + height):
            picture.put(8, y, "S")
            picture.put(87, y, "s")
        for cx, cy in ((8, top), (87, top), (8, top + height - 1), (87, top + height - 1)):
            picture.put(cx, cy, "n")

    plate(8, 26, "r")
    plate(40, 34)
    plate(80, 30)
    plate(116, 28)
    plate(150, 22)
    # A band of red under the title plate.
    for x in range(12, 84):
        picture.put(x, 30, "R" if x % 2 else "q")
    return picture


def shade():
    picture = Picture(4, 4)
    picture.fill(0, 0, 4, 4, (0x0B, 0x0C, 0x10, 214))
    return picture


folder = pathlib.Path(__file__).parent
for name, made in [("bricks", bricks), ("things", things), ("field", field), ("panel", panel), ("shade", shade)]:
    made().save(folder / f"{name}.png")
