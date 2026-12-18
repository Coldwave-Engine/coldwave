#!/usr/bin/env python3
"""Draws Vigil's pictures. Run it from anywhere: python3 fixtures/arena/art/make.py

Every picture is drawn here, pixel by pixel, from the palette below: nothing is taken
from anywhere else. The same input always writes the same bytes, so the PNG files beside
this script are checked in and this is how to change them. Only the standard library is
used.

  floor.png   160x16  the tileset, 16-pixel cells: two flagstones, the wall, the wall's
                      foot, a cracked stone, a mossy one, and the four quarters of the
                      ring the lamp stands in
  things.png  96x32   the keeper (2 frames), then the old small moth and wasp, kept for
                      their cells' places; below them the spark of light, the ember a
                      moth leaves (2), a full and an empty heart
  foes.png    144x48  24-pixel cells. Top row: the moth (2 frames), the wasp (2), and the
                      puff a foe leaves (2). Bottom row: each of the first four as a white
                      shape, shown for a moment when a spark lands
  glow.png    64x64   the lamp's light, see-through
  shade.png   4x4     a dark see-through sheet behind the end screens
"""
import pathlib
import struct
import zlib

PALETTE = {
    ".": (0, 0, 0, 0),
    "k": (0x0B, 0x0D, 0x14, 255),  # outline
    "n": (0x12, 0x16, 0x24, 255),  # the night between the stones
    "s": (0x1B, 0x21, 0x33, 255),
    "S": (0x24, 0x2C, 0x42, 255),
    "m": (0x32, 0x3C, 0x57, 255),
    "M": (0x47, 0x54, 0x75, 255),
    "w": (0xEC, 0xEA, 0xE6, 255),
    "y": (0xFF, 0xD8, 0x6B, 255),  # lamplight
    "Y": (0xFF, 0xF2, 0xC2, 255),
    "o": (0xE0, 0x8A, 0x3C, 255),
    "c": (0x3B, 0x6E, 0x78, 255),  # the keeper's coat
    "C": (0x5F, 0xA8, 0xA6, 255),
    "f": (0xE8, 0xC9, 0xA6, 255),  # a face
    "v": (0x7B, 0x5E, 0xA8, 255),  # moths
    "V": (0xB3, 0x9A, 0xE0, 255),
    "r": (0xF2, 0x36, 0x4B, 255),  # wasps, and hearts
    "R": (0x9E, 0x1F, 0x3A, 255),
    "g": (0x4E, 0x7A, 0x55, 255),  # moss
    "L": (0xE6, 0xDB, 0xFF, 255),  # a moth's wing where the lamp catches it
    "W": (0xFF, 0xFF, 0xFF, 255),
    "b": (0xBF, 0xE6, 0xF2, 255),  # a wasp's wing
}


class Picture:
    """A grid of RGBA pixels, rows from the top."""

    def __init__(self, width, height):
        self.width, self.height = width, height
        self.pixels = [[(0, 0, 0, 0)] * width for _ in range(height)]

    def put(self, x, y, colour):
        if 0 <= x < self.width and 0 <= y < self.height:
            self.pixels[y][x] = PALETTE[colour] if isinstance(colour, str) else colour

    def draw(self, left, top, rows):
        """Draws rows of palette letters. A `.` leaves what is there."""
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


def noise(x, y, salt=0):
    """A fixed scatter of 0 to 255, the same on every run."""
    n = (x * 374761393 + y * 668265263 + salt * 2246822519) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return (n ^ (n >> 16)) & 0xFF


def floor():
    picture = Picture(160, 16)
    # 0 `.` and 1 `,`: flagstones, the second with a chipped corner.
    for cell in range(2):
        left = cell * 16
        picture.fill(left, 0, 16, 16, "s")
        for at in range(16):
            picture.put(left + at, 15, "n")
            picture.put(left + 15, at, "n")
        for at in range(15):
            picture.put(left + at, 0, "S")
            picture.put(left, at, "S")
        for y in range(1, 15):
            for x in range(1, 15):
                if noise(x, y, cell) > 236:
                    picture.put(left + x, y, "S")
        if cell == 1:
            for x, y in [(0, 0), (1, 0), (0, 1), (9, 6), (10, 7), (10, 8), (11, 9)]:
                picture.put(left + x, y, "n")
    # 2 `#`: the wall, and 3 `=`: the wall where it meets the floor, lit from above.
    for cell in (2, 3):
        left = cell * 16
        picture.fill(left, 0, 16, 16, "m")
        for y in range(16):
            for x in range(16):
                course = y // 8
                if y % 8 == 7 or (x + course * 8) % 16 == 0:
                    picture.put(left + x, y, "S")
                elif y % 8 == 0:
                    picture.put(left + x, y, "M")
        if cell == 3:
            picture.fill(left, 12, 16, 4, "k")
            picture.fill(left, 11, 16, 1, "n")
    # 4 `:` a cracked flagstone and 5 `;` a mossy one.
    for cell in (4, 5):
        left = cell * 16
        picture.fill(left, 0, 16, 16, "s")
        for at in range(16):
            picture.put(left + at, 15, "n")
            picture.put(left + 15, at, "n")
        for at in range(15):
            picture.put(left + at, 0, "S")
            picture.put(left, at, "S")
        if cell == 4:
            for x, y in [(3, 1), (4, 2), (4, 3), (5, 4), (6, 5), (6, 6), (7, 7), (8, 7), (9, 8), (9, 9), (10, 10), (11, 11), (11, 12), (5, 5), (4, 6), (3, 7)]:
                picture.put(left + x, y, "n")
            for x, y in [(5, 2), (7, 5), (10, 8), (12, 11)]:
                picture.put(left + x, y, "S")
        else:
            for y in range(15):
                for x in range(15):
                    if x > 0 and y > 0 and noise(x, y, 9) > 196 and (x < 6 or y > 9):
                        picture.put(left + x, y, "g")
                    elif noise(x, y, 5) > 240:
                        picture.put(left + x, y, "S")
    # 6 to 9, `1234`: the ring of pale stone the lamp stands in, as four quarters of a
    # circle 32 across: top-left, top-right, bottom-left, bottom-right.
    for quarter in range(4):
        left = (6 + quarter) * 16
        picture.fill(left, 0, 16, 16, "s")
        for y in range(16):
            for x in range(16):
                far = ((x + (quarter % 2) * 16 - 15.5) ** 2 + (y + (quarter // 2) * 16 - 15.5) ** 2) ** 0.5
                if 11.5 <= far < 14.5:
                    picture.put(left + x, y, "M" if noise(x, y, quarter) > 60 else "m")
                elif 14.5 <= far < 15.5:
                    picture.put(left + x, y, "n")
                elif far < 12.0 and noise(x, y, 20 + quarter) > 232:
                    picture.put(left + x, y, "S")
    # Night: every stone is graded darker and bluer, so that the lamp's light (glow.png,
    # laid over them) is what shows the yard. The ring the lamp stands in is warmed, as
    # stone a lamp has stood on all night.
    for y in range(16):
        for x in range(160):
            r, g, b, a = picture.pixels[y][x]
            if x < 96 or (r, g, b, a) not in (PALETTE["m"], PALETTE["M"]):
                picture.pixels[y][x] = (r * 62 // 100, g * 66 // 100, b * 80 // 100, a)
            else:
                picture.pixels[y][x] = (min(255, r * 112 // 100 + 6), g * 98 // 100 + 2, b * 82 // 100, a)
    return picture


KEEPER = [
    [
        "................",
        ".....kkkkkk.....",
        "....kCCCCCCk....",
        "....kCffffCk....",
        "....kfkffkfk....",
        "....kffffffk....",
        "...kkccccccky...",
        "..kcccccccckYy..",
        "..kcCccccCckyo..",
        "..kcCccccCck.k..",
        "..kkccccccckk...",
        "...kccccccck....",
        "...kcckkcck.....",
        "...kcck.kcck....",
        "...kkkk.kkkk....",
        "................",
    ],
    [
        "................",
        "................",
        ".....kkkkkk.....",
        "....kCCCCCCk....",
        "....kCffffCk....",
        "....kfkffkfk....",
        "....kffffffk.y..",
        "...kkcccccckyYy.",
        "..kccccccccckok.",
        "..kcCccccCck.k..",
        "..kkccccccckk...",
        "...kccccccck....",
        "...kccckccck....",
        "..kccck.kccck...",
        "..kkkk...kkkk...",
        "................",
    ],
]

MOTH = [
    [
        "................",
        "................",
        "..kk........kk..",
        ".kVVk......kVVk.",
        ".kVvVk.kk.kVvVk.",
        ".kVvvVkvvkVvvVk.",
        "..kVvvkvvkvvVk..",
        "...kVvkvvkvVk...",
        "..kVvvkvvkvvVk..",
        ".kVvvVkvvkVvvVk.",
        ".kVvVk.kk.kVvVk.",
        ".kVVk......kVVk.",
        "..kk........kk..",
        "................",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        "................",
        "....kk....kk....",
        "...kVVkkkkVVk...",
        "..kVvvkvvkvvVk..",
        "..kVvvkvvkvvVk..",
        "..kVvvkvvkvvVk..",
        "...kVVkkkkVVk...",
        "....kk....kk....",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
]

WASP = [
    [
        "................",
        "...kk......kk...",
        "..kwwk....kwwk..",
        "..kwwwk..kwwwk..",
        "...kwwkkkkwwk...",
        "....kkrrrrkk....",
        "....krRrrRrk....",
        "....krrkkrrk....",
        "....kRrrrrRk....",
        ".....krrrrk.....",
        ".....kRrrRk.....",
        "......krrk......",
        "......kRRk......",
        ".......kk.......",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        "................",
        ".kkkk......kkkk.",
        "kwwwwkkkkkkwwwwk",
        ".kkkkkrrrrkkkkk.",
        "....krRrrRrk....",
        "....krrkkrrk....",
        "....kRrrrrRk....",
        ".....krrrrk.....",
        ".....kRrrRk.....",
        "......krrk......",
        "......kRRk......",
        ".......kk.......",
        "................",
        "................",
    ],
]

SPARK = [
    "..kkkk..",
    ".kyYYyk.",
    "kyYwwYyk",
    "kYwwwwYk",
    "kYwwwwYk",
    "kyYwwYyk",
    ".kyYYyk.",
    "..kkkk..",
]

EMBER = [
    [
        "................",
        "................",
        "................",
        ".......kk.......",
        "......kYYk......",
        ".....kYyyYk.....",
        "....kYyooyYk....",
        "....kYyooyYk....",
        ".....kYyyYk.....",
        "......kYYk......",
        ".......kk.......",
        "................",
        "................",
        "................",
        "................",
        "................",
    ],
    [
        "................",
        "................",
        ".......kk.......",
        "......kYYk......",
        ".....kYyyYk.....",
        "....kYyooyYk....",
        "...kYyoyyoyYk...",
        "...kYyoyyoyYk...",
        "....kYyooyYk....",
        ".....kYyyYk.....",
        "......kYYk......",
        ".......kk.......",
        "................",
        "................",
        "................",
        "................",
    ],
]


def heart(full):
    a, b = ("r", "R") if full else ("S", "s")
    return [
        "................",
        "................",
        "...kkk....kkk...",
        "..k" + a * 3 + "k..k" + a * 3 + "k..",
        ".k" + a + "w" + a * 3 + "kk" + a * 5 + "k.",
        ".k" + a * 12 + "k.",
        ".k" + a * 11 + b + "k.",
        ".k" + a * 10 + b * 2 + "k.",
        "..k" + a * 8 + b * 2 + "k..",
        "...k" + a * 6 + b * 2 + "k...",
        "....k" + a * 4 + b * 2 + "k....",
        ".....k" + a * 2 + b * 2 + "k.....",
        "......k" + b * 2 + "k......",
        ".......kk.......",
        "................",
        "................",
    ]


def things():
    picture = Picture(96, 32)
    for at, rows in enumerate(KEEPER + MOTH + WASP):
        picture.draw(at * 16, 0, rows)
    picture.draw(4, 20, SPARK)
    picture.draw(16, 16, EMBER[0])
    picture.draw(32, 16, EMBER[1])
    picture.draw(48, 16, heart(True))
    picture.draw(64, 16, heart(False))
    return picture


def blob(picture, cx, cy, rx, ry, fill, edge="k"):
    """A filled oval with a one-pixel outline, centred on (cx, cy)."""
    for y in range(picture.height):
        for x in range(picture.width):
            inside = ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2
            outer = ((x - cx) / (rx + 1)) ** 2 + ((y - cy) / (ry + 1)) ** 2
            if inside <= 1:
                picture.put(x, y, fill)
            elif outer <= 1 and picture.pixels[y][x][3] == 0:
                picture.put(x, y, edge)


def moth(frame):
    """24 by 24: pale wings wide open, or half folded, around a dark body with lit eyes."""
    cell = Picture(24, 24)
    reach, lift = (6.5, 5.0) if frame == 0 else (4.0, 6.5)
    for side in (-1, 1):
        blob(cell, 11.5 + side * (reach + 1.5), 9.5, reach, lift, "V")
        blob(cell, 11.5 + side * (reach * 0.7 + 1.5), 16.0, reach * 0.6, 3.5, "v")
        blob(cell, 11.5 + side * (reach + 1.5), 8.5, reach * 0.45, lift * 0.45, "L", "V")
    blob(cell, 11.5, 12.0, 2.0, 7.0, "k", "k")
    for x in (10, 13):
        cell.put(x, 7, "y")
        cell.put(x, 8, "Y")
    cell.put(9, 3, "k"), cell.put(8, 2, "k"), cell.put(14, 3, "k"), cell.put(15, 2, "k")
    return cell


def wasp(frame):
    """24 by 24: a red body with yellow bands and a sting, under wings up or flat."""
    cell = Picture(24, 24)
    for side in (-1, 1):
        if frame == 0:
            blob(cell, 11.5 + side * 6.0, 5.5, 4.5, 3.5, "b")
        else:
            blob(cell, 11.5 + side * 7.0, 9.0, 4.5, 2.0, "b")
    blob(cell, 11.5, 9.0, 4.0, 3.5, "r")
    blob(cell, 11.5, 15.0, 4.5, 5.0, "r")
    for y in (13, 16):
        for x in range(8, 16):
            if cell.pixels[y][x] == PALETTE["r"]:
                cell.put(x, y, "y")
    for x in range(9, 15):
        if cell.pixels[18][x] == PALETTE["r"]:
            cell.put(x, 18, "R")
    cell.put(10, 8, "W"), cell.put(13, 8, "W"), cell.put(10, 9, "k"), cell.put(13, 9, "k")
    for y, half in [(20, 1), (21, 1), (22, 0)]:
        for x in range(11 - half, 13 + half):
            cell.put(x, y, "k" if y < 22 else "w")
    cell.put(11, 21, "w"), cell.put(12, 21, "w")
    return cell


def puff(frame):
    """24 by 24: a ring of pale dust, small then wide and broken."""
    cell = Picture(24, 24)
    reach = 5.0 if frame == 0 else 9.0
    for y in range(24):
        for x in range(24):
            far = ((x - 11.5) ** 2 + (y - 11.5) ** 2) ** 0.5
            if reach - 2.0 <= far < reach and (frame == 0 or noise(x, y, 3) > 110):
                cell.put(x, y, "Y" if frame == 0 else "L")
    return cell


def foes():
    picture = Picture(144, 48)
    cells = [moth(0), moth(1), wasp(0), wasp(1), puff(0), puff(1)]
    for at, cell in enumerate(cells):
        for y in range(24):
            for x in range(24):
                pixel = cell.pixels[y][x]
                if pixel[3]:
                    picture.put(at * 24 + x, y, pixel)
                    if at < 4:
                        picture.put(at * 24 + x, 24 + y, "W")
    return picture


def glow():
    """Light that is strongest in the middle and gone at the edge, in eight flat rings of
    amber laid over the dark stones: the lamp's pool, all the light the yard has."""
    picture = Picture(64, 64)
    rings = [(6, 118), (10, 96), (14, 78), (18, 61), (22, 46), (25, 33), (28, 21), (31, 10)]
    for y in range(64):
        for x in range(64):
            d2 = (x - 31.5) ** 2 + (y - 31.5) ** 2
            for reach, alpha in rings:
                if d2 <= reach * reach:
                    picture.put(x, y, (0xFF, 0xB8, 0x5C, alpha))
                    break
    return picture


def shade():
    picture = Picture(4, 4)
    picture.fill(0, 0, 4, 4, (0x0B, 0x0D, 0x14, 178))
    return picture


folder = pathlib.Path(__file__).parent
pictures = [("floor.png", floor()), ("things.png", things()), ("foes.png", foes()), ("glow.png", glow()), ("shade.png", shade())]
for name, picture in pictures:
    picture.save(folder / name)
