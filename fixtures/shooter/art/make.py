#!/usr/bin/env python3
"""Draws The Last Lamplighter's pictures from one dusk palette. Standard library only;
the same bytes on every run.

  things.png  128x80   the lamplighter, his barrel, the cross, hearts, pickups, bolts,
                       orbs, the three foes and the Dusk
  glow.png    64x64    light on black, in bands: drawn with Blend, tinted by the game
  floor.png   320x180  the yard's cobbles and its wall
  shade.png   4x4      a dark see-through sheet
"""
import math
import pathlib
import struct
import zlib

P = {
    ".": (0, 0, 0, 0),
    "k": (0x07, 0x08, 0x0D, 255),
    "n": (0x0B, 0x0D, 0x14, 255),
    "d": (0x15, 0x17, 0x1C, 255),
    "e": (0x1A, 0x1D, 0x25, 255),
    "s": (0x21, 0x24, 0x2E, 255),
    "S": (0x2B, 0x2F, 0x3B, 255),
    "m": (0x3A, 0x3F, 0x4E, 255),
    "M": (0x4E, 0x54, 0x66, 255),
    "g": (0x8F, 0x93, 0x9D, 255),
    "w": (0xEC, 0xEA, 0xE6, 255),
    "r": (0xF2, 0x36, 0x4B, 255),
    "R": (0xA8, 0x1F, 0x33, 255),
    "q": (0x5E, 0x12, 0x22, 255),
    "p": (0xFF, 0x78, 0x85, 255),
    "y": (0xD9, 0xB9, 0x8A, 255),
    "Y": (0xFB, 0xE6, 0xB8, 255),
    "o": (0x8A, 0x5A, 0x34, 255),
    "b": (0x3F, 0x55, 0x6B, 255),
    "B": (0x6F, 0x8D, 0xA6, 255),
    "c": (0xA9, 0xC6, 0xD9, 255),
    "v": (0x4A, 0x35, 0x5E, 255),  # dusk violet
    "V": (0x7A, 0x58, 0x96, 255),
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

    def disc(self, cx, cy, rx, ry, colour):
        """An ellipse about (cx, cy), which may lie between pixels."""
        for y in range(int(cy - ry - 1), int(cy + ry + 2)):
            for x in range(int(cx - rx - 1), int(cx + rx + 2)):
                if ((x + 0.5 - cx) / rx) ** 2 + ((y + 0.5 - cy) / ry) ** 2 <= 1:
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


def noise(x, y, salt=0):
    n = (x * 374761393 + y * 668265263 + salt * 2147483647) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 0xFFFF


# ------------------------------------------------------------------ things

HEART = [
    ".rr..rr.",
    "rprrrrrr",
    "rprrrrrR",
    "rrrrrrrR",
    ".rrrrrR.",
    "..rrrR..",
    "...rR...",
    "........",
]
HEART_GONE = [
    ".mm..mm.",
    "m..mm..m",
    "m......m",
    "m......m",
    ".m....m.",
    "..m..m..",
    "...mm...",
    "........",
]
CROSS = [
    "....ww....",
    "....ww....",
    "..........",
    "..........",
    "ww..rr..ww",
    "ww..rr..ww",
    "..........",
    "..........",
    "....ww....",
    "....ww....",
]
BARREL = [  # points right; the game holds it by its left end
    "................",
    ".kkkkkkkkkkkkkk.",
    "koyYYYYYYYYyyrrk",
    "kooyyyyyyyyyoRRk",
    ".kkkkkkkkkkkkkk.",
    "................",
]


def hero(picture, left, top):
    cx, cy = left + 8, top + 8
    picture.disc(cx, cy, 7.6, 7.6, "k")
    picture.disc(cx, cy, 6.6, 6.6, "m")
    picture.disc(cx - 0.6, cy - 0.6, 5.4, 5.4, "M")
    picture.disc(cx, cy, 4.2, 4.2, "o")
    picture.disc(cx, cy, 3.2, 3.2, "y")
    picture.disc(cx - 0.5, cy - 0.5, 2.0, 2.0, "Y")
    picture.disc(cx - 0.5, cy - 0.5, 1.0, 1.0, "w")
    for dx, dy in ((-5, -5), (4, -5), (-5, 4), (4, 4)):
        picture.put(cx + dx, cy + dy, "g")


def moth(picture, left, top, spread):
    cx, cy = left + 8, top + 6
    for side in (-1, 1):
        picture.disc(cx + side * (3.4 + spread), cy - 1.2, 3.4 + spread * 0.4, 3.6, "b")
        picture.disc(cx + side * (3.4 + spread), cy - 1.6, 2.4 + spread * 0.4, 2.4, "B")
        picture.disc(cx + side * (2.8 + spread * 0.6), cy + 2.8, 2.2, 2.0, "b")
        picture.put(cx + side * (4 + int(spread)) - (1 if side > 0 else 0), cy - 2, "c")
    picture.disc(cx, cy, 1.4, 4.2, "g")
    picture.disc(cx, cy - 2.4, 1.2, 1.4, "w")
    picture.put(cx - 1, cy - 3, "r")
    picture.put(cx, cy - 3, "r")


def wisp(picture, left, top, frame):
    cx, cy = left + 6, top + 6
    picture.disc(cx, cy, 5.6, 5.6, "q")
    picture.disc(cx, cy, 4.6, 4.6, "R")
    picture.disc(cx + (0.6 if frame else -0.6), cy - 0.4, 3.2, 3.2, "r")
    picture.disc(cx + (0.8 if frame else -0.8), cy - 0.8, 1.6, 1.6, "p")
    picture.put(cx - 1 + frame, cy - 2, "w")
    for at in range(4):
        angle = at * math.pi / 2 + (0.6 if frame else 0)
        picture.put(int(cx + math.cos(angle) * 5.2), int(cy + math.sin(angle) * 5.2), "p")


def ram(picture, left, top, frame):
    """A horned beetle facing right, so the game can turn it the way it runs."""
    cx, cy = left + 7, top + 8
    picture.disc(cx, cy, 6.8, 6.4, "k")
    picture.disc(cx, cy, 5.8, 5.4, "v")
    picture.disc(cx - 1, cy - 1, 4.2, 3.8, "V")
    for y in range(-5, 6):
        picture.put(cx - 1, cy + y, "v") if abs(y) < 5 else None
    # The horn.
    for x in range(5):
        for y in range(-(2 - x // 2), 3 - x // 2):
            picture.put(cx + 5 + x, cy + y, "w" if y <= 0 else "g")
    picture.put(cx + 3, cy - 3, "r")
    picture.put(cx + 3, cy + 2, "r")
    for side in (-1, 1):
        for leg in range(3):
            picture.put(cx - 4 + leg * 3 + (frame if leg % 2 else 0), cy + side * 7 - (1 if side > 0 else 0), "g")


def dusk(picture, left, top):
    """The Dusk: a great eye in a ring of thorns, 48 by 48."""
    for y in range(48):
        for x in range(48):
            dx, dy = x + 0.5 - 24, y + 0.5 - 24
            far, turn = math.hypot(dx, dy), math.atan2(dy, dx)
            thorn = 19.5 + 4.2 * max(0.0, math.cos(turn * 8)) ** 3
            if far > thorn:
                continue
            if far > 19.5:
                colour = "V" if far < thorn - 1.2 else "v"
            elif far > 17.5:
                colour = "k"
            elif far > 14.5:
                colour = "v" if noise(x, y, 3) > 0.25 else "V"
            elif far > 13:
                colour = "k"
            elif far > 6.5:
                streak = math.cos(turn * 14 + far * 0.5)
                colour = "r" if streak > 0.2 else "R"
                if far > 11.5:
                    colour = "q" if streak < 0.2 else "R"
            elif far > 5.5:
                colour = "k"
            else:
                colour = "Y" if far > 2.4 else "w"
                if dx > 0.5 and abs(dy) < 0.9 + (5 - far) * 0.25:
                    colour = "k"  # a slit
            picture.put(left + x, top + y, colour)
    picture.put(left + 21, top + 21, "w")
    picture.put(left + 20, top + 21, "w")


def pickup(picture, left, top, kind):
    picture.disc(left + 5, top + 5, 4.8, 4.8, "k")
    picture.disc(left + 5, top + 5, 3.9, 3.9, {"heal": "R", "rapid": "o", "spread": "b"}[kind])
    glyph = {
        "heal": ["..rr..", ".rppr.", "rprrrr", ".rrrr.", "..rr..", "......"],
        "rapid": ["..Y...", ".YY...", "YYYYY.", "..YY..", "..Y...", "......"],
        "spread": ["c...c.", ".c.c..", "..c...", "..c...", "..c...", "......"],
    }[kind]
    picture.draw(left + 2, top + 2, glyph)


def things():
    picture = Picture(128, 80)
    hero(picture, 0, 0)
    picture.draw(16, 0, BARREL)
    picture.draw(32, 0, CROSS)
    picture.draw(48, 0, HEART)
    picture.draw(56, 0, HEART_GONE)
    pickup(picture, 64, 0, "heal")
    pickup(picture, 76, 0, "rapid")
    pickup(picture, 88, 0, "spread")
    moth(picture, 0, 16, 0)
    moth(picture, 16, 16, 1.2)
    wisp(picture, 32, 16, 0)
    wisp(picture, 44, 16, 1)
    ram(picture, 56, 16, 0)
    ram(picture, 72, 16, 1)
    dusk(picture, 0, 32)
    return picture


def glow():
    """Light on black: five bands, so a scaled glow still reads as pixel art."""
    picture = Picture(64, 64, "k")
    for y in range(64):
        for x in range(64):
            far = math.hypot(x + 0.5 - 32, y + 0.5 - 32) / 32
            level = max(0.0, 1 - far) ** 2
            level = math.floor(level * 6 + 0.5 * noise(x, y, 9)) / 6
            value = int(255 * min(1.0, level))
            picture.put(x, y, (value, value, value, 255))
    return picture


def bolt():
    """A bolt of lamplight, 12 by 4, on black for Blend; it points right. White-hot along
    its middle and at its head, gold around."""
    picture = Picture(12, 4, "k")
    rows = [
        "..oyyyYYYYY.",
        "oyyYYYwwwwwY",
        "oyyYYYwwwwwY",
        "..oyyyYYYYY.",
    ]
    picture.draw(0, 0, rows)
    return picture


def floor():
    picture = Picture(320, 180, "d")
    # Cobbles: offset rows of stones, each a shade of its own, with dark joints.
    for y in range(180):
        row = y // 12
        for x in range(320):
            shifted = x + (8 if row % 2 else 0)
            column = shifted // 16
            edge = shifted % 16 == 0 or y % 12 == 0
            pick = noise(column, row, 1)
            colour = "e" if pick < 0.55 else ("d" if pick < 0.85 else "s")
            if edge:
                colour = "n"
            elif (shifted % 16 == 1 or y % 12 == 1) and pick > 0.3:
                colour = "s" if colour == "e" else colour
            elif noise(x, y, 5) > 0.985:
                colour = "S"
            picture.put(x, y, colour)
    # Light and dark on the stones, in dithered steps: a warm pool under each corner lamp,
    # night pressing in along the walls, and dusk-violet lichen in the joints by the wall.
    lamps = ((8, 8), (311, 8), (8, 171), (311, 171))
    for y in range(180):
        for x in range(320):
            r, g, b, a = picture.pixels[y][x]
            dither = (noise(x, y, 9) - 0.5) * 0.12
            near = min(math.hypot(x - lx, y - ly) for lx, ly in lamps)
            warm = max(0.0, 1 - near / 78) + dither
            warm = round(max(0.0, min(1.0, warm)) * 4) / 4
            r, g, b = (round(r + (0x46 - r) * warm * 0.55), round(g + (0x2E - g) * warm * 0.55), round(b + (0x22 - b) * warm * 0.55))
            wall = min(x, y, 319 - x, 179 - y)
            dark = max(0.0, 1 - wall / 40) + dither
            dark = round(max(0.0, min(1.0, dark)) * 3) / 3 * 0.5 * (1 - warm)
            r, g, b = round(r * (1 - dark)), round(g * (1 - dark)), round(b * (1 - dark))
            if picture.pixels[y][x] == P["n"] and wall < 30 and noise(x, y, 13) > 0.72:
                r, g, b = P["v"][:3] if noise(x, y, 14) > 0.6 else (0x2E, 0x24, 0x3E)
            picture.put(x, y, (r, g, b, a))
    # The wall: 8 thick all round, lit on its inner edge, with a lamp post in each corner.
    for y in range(180):
        for x in range(320):
            depth = min(x, y, 319 - x, 179 - y)
            if depth < 8:
                colour = "k" if depth < 1 else ("s" if depth < 6 else ("S" if depth < 7 else "m"))
                if depth in (3, 4) and (x // 6 + y // 6) % 2 == 0:
                    colour = "e"
                picture.put(x, y, colour)
    for cx, cy in ((8, 8), (311, 8), (8, 171), (311, 171)):
        picture.disc(cx + 0.5, cy + 0.5, 6, 6, "k")
        picture.disc(cx + 0.5, cy + 0.5, 4.6, 4.6, "o")
        picture.disc(cx + 0.5, cy + 0.5, 3, 3, "y")
        picture.disc(cx + 0.5, cy + 0.5, 1.5, 1.5, "Y")
    return picture


def shade():
    picture = Picture(4, 4)
    picture.fill(0, 0, 4, 4, (0x07, 0x08, 0x0D, 200))
    return picture


folder = pathlib.Path(__file__).parent
for name, made in [("things", things), ("glow", glow), ("bolt", bolt), ("floor", floor), ("shade", shade)]:
    made().save(folder / f"{name}.png")
