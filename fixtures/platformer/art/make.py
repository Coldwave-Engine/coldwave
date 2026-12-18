#!/usr/bin/env python3
"""Draws Cinder's pictures. Run it from anywhere: python3 fixtures/platformer/art/make.py

Every picture is drawn here, pixel by pixel, from the palette below: nothing is taken
from anywhere else. The same input always writes the same bytes, so the PNG files beside
this script are checked in and this is how to change them. Only the standard library is
used.

  tiles.png   128x32   the tileset, 16-pixel cells: the ground, spikes, tufts, far ruins
  hero.png    128x16   eight frames: idle 0-1, run 2-5, jump 6, fall 7
  things.png  128x64   embers, the crawler, hearts, lanterns, the platform, the beacon
  sky.png     320x180  the backdrop
  glow.png    64x64    warm light, see-through
  shade.png   4x4      a dark see-through sheet behind the title and the end screens
"""
import pathlib
import struct
import zlib

PALETTE = {
    ".": (0, 0, 0, 0),
    "k": (0x0D, 0x0F, 0x13, 255),  # outline
    "d": (0x15, 0x17, 0x1C, 255),  # the engine's ground colour
    "s": (0x21, 0x24, 0x2C, 255),
    "S": (0x2B, 0x2F, 0x38, 255),
    "m": (0x3A, 0x3F, 0x4B, 255),
    "M": (0x4E, 0x54, 0x62, 255),
    "g": (0x8F, 0x93, 0x9D, 255),
    "w": (0xEC, 0xEA, 0xE6, 255),
    "r": (0xF2, 0x36, 0x4B, 255),  # the hero colour
    "R": (0xA8, 0x1F, 0x33, 255),
    "p": (0xFF, 0x78, 0x85, 255),
    "y": (0xD9, 0xB9, 0x8A, 255),  # warm light
    "Y": (0xFB, 0xE6, 0xB8, 255),
    "o": (0x8A, 0x5A, 0x34, 255),
    "O": (0xF0, 0x93, 0x4A, 255),
    "b": (0x3F, 0x55, 0x6B, 255),  # the cold thing in a warm world
    "B": (0x6F, 0x8D, 0xA6, 255),
    "f": (0x1E, 0x21, 0x2A, 255),  # far ruins, a shade above the sky
    "F": (0x29, 0x2D, 0x38, 255),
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


# ---------------------------------------------------------------- tiles


def bricks(picture, left, top, salt, cracked=False):
    """A cell of stonework: two courses of blocks, the lower one shifted."""
    picture.fill(left, top, 16, 16, "S")
    for y in range(16):
        for x in range(16):
            course = y // 8
            joint = (x + (0 if course == 0 else 8)) % 16 == 0
            if y % 8 == 7 or joint:
                picture.put(left + x, top + y, "s")
            elif y % 8 == 0 and noise(x // 3, course, salt) > 90:
                picture.put(left + x, top + y, "m")
            elif noise(x, y, salt) > 240:
                picture.put(left + x, top + y, "s")
    if cracked:
        for x, y in [(5, 2), (6, 3), (6, 4), (7, 5), (11, 10), (12, 11), (12, 12), (3, 12), (4, 13)]:
            picture.put(left + x, top + y, "d")


def tiles():
    picture = Picture(128, 32)
    # 0 `#` and 1 `%`: stone inside the ground.
    bricks(picture, 0, 0, 1)
    bricks(picture, 16, 0, 2, cracked=True)
    # 2 `=`: the top of the ground, lit from above.
    bricks(picture, 32, 0, 3)
    for x in range(16):
        picture.put(32 + x, 0, "Y" if noise(x, 0, 9) > 150 else "y")
        picture.put(32 + x, 1, "y" if noise(x, 1, 9) > 110 else "o")
        picture.put(32 + x, 2, "o" if noise(x, 2, 9) > 70 else "s")
        if noise(x, 3, 9) > 200:
            picture.put(32 + x, 3, "o")
    # 3 `^`: spikes, bone white, four to a cell, with a dark foot.
    for spike in range(4):
        x = 48 + spike * 4
        picture.draw(x, 7, [".ww.", ".wg.", ".wg.", "wwgg", "wwgg", "wggg", "wggg", "gggm", "kkkk"])
    # 4 `,`: a tuft of dry grass that catches the light.
    picture.draw(64, 9, ["....y.......o...", ".o..y..y....o.y.", ".o.yo..y.o.yo.y.", ".oyyo.yo.o.yoyo.", "oooyoyyoyooyoyoo", "ooyooyoyoyoyooyo", "oooooooooooooooo"])
    # 5 `I`: a far pillar. 6 `T`: its capital. 7 `n`: a far arch between two pillars.
    picture.fill(83, 0, 10, 16, "f")
    picture.fill(83, 0, 2, 16, "F")
    for y in (3, 11):
        picture.fill(85, y, 8, 1, "d")
    picture.fill(97, 8, 14, 8, "f")
    picture.fill(96, 4, 16, 4, "f")
    picture.fill(96, 4, 16, 1, "F")
    picture.fill(99, 8, 2, 8, "F")
    picture.fill(112, 4, 16, 4, "f")
    picture.fill(112, 4, 16, 1, "F")
    for x in range(16):
        drop = 8 + min(x, 15 - x) // 2
        picture.fill(112 + x, 8, 1, max(0, 12 - drop), "f")
    # Second row. 8 `b`: a far block, for walls and broken tops. 9 `d`: a far doorway.
    picture.fill(0, 16, 16, 16, "f")
    picture.fill(0, 16, 16, 1, "F")
    for x, y in [(3, 21), (4, 21), (10, 26), (11, 26), (12, 26), (6, 29)]:
        picture.put(x, 16 + y - 16, "d")
    picture.fill(16, 16, 16, 16, "f")
    picture.fill(16, 16, 16, 1, "F")
    picture.fill(21, 22, 6, 10, "d")
    picture.fill(22, 21, 4, 1, "d")
    return picture


# ---------------------------------------------------------------- the hero

# Twelve rows of hood and cloak, looking right. The face is bone white under a red hood;
# the gold dot is the ember the hero carries.
BODY = [
    "......kkkkk.....",
    ".....krrrrrk....",
    "....krrrrrrrk...",
    "....krRwwwwwk...",
    "....krRwkwwkk...",
    "....krRwwwwwk...",
    ".....krRRRRk....",
    "....krrrrrrrk...",
    "...kRrrrrrYrk...",
    "...kRrrrrryrk...",
    "...kRRrrrrrrk...",
    "....kkRrrrkk....",
]
LEGS = {
    "stand": [".....kMk.kMk....", ".....kkk.kkk...."],
    "wide": ["....kMk...kMk...", "...kkk.....kkk.."],
    "pass": ["......kMkMk.....", "......kkkkk....."],
    "back": [".....kMk..kMk...", "....kkk....kk..."],
    "tuck": ["....kMk..kMk....", "................"],
    "drop": ["....kMk...kMk...", "....kk.....kk..."],
}
# A scrap of cloak that trails behind when the hero moves.
TAIL = ["kkk.", "kRRk", ".kkk"]


def hero_frame(picture, frame, legs, lift=0, tail=None, squint=False):
    left = frame * 16
    body = list(BODY)
    if squint:
        body[4] = "....krRwwwwwk..."
        body[5] = "....krRwkkwkk..."
    picture.draw(left, 2 - lift, body)
    picture.draw(left, 14, LEGS[legs])
    if tail is not None:
        picture.draw(left, tail, TAIL)


def hero():
    picture = Picture(128, 16)
    hero_frame(picture, 0, "stand")
    hero_frame(picture, 1, "stand", lift=-1)
    hero_frame(picture, 2, "wide", lift=0, tail=9)
    hero_frame(picture, 3, "pass", lift=1, tail=8)
    hero_frame(picture, 4, "back", lift=0, tail=9)
    hero_frame(picture, 5, "pass", lift=1, tail=8)
    hero_frame(picture, 6, "tuck", lift=1, tail=11)
    hero_frame(picture, 7, "drop", lift=0, tail=6, squint=True)
    return picture


# ---------------------------------------------------------------- things


def ember(picture, left, top, half, tall):
    """A spark of the old fire: a diamond, white hot in the middle."""
    for y in range(-tall - 1, tall + 2):
        for x in range(-half - 1, half + 2):
            reach = abs(x) / (half + 0.5) + abs(y) / (tall + 0.5)
            if reach <= 0.45:
                colour = "w"
            elif reach <= 0.8:
                colour = "Y"
            elif reach <= 1.0:
                colour = "O"
            elif reach <= 1.32:
                colour = "o"
            else:
                continue
            picture.put(left + 8 + x, top + 8 + y, colour)


CRAWLER = [
    "....kkkkkkkk....",
    "..kkBBBBBBBBkk..",
    ".kBBbbbbbbbbBBk.",
    ".kBbbbbbbbbbbbk.",
    "kBbwwwbbbbwwwbbk",
    "kBbwkwbbbbwkwbbk",
    "kBbbbbbbbbbbbbbk",
    "kbbbkbkbkbkbbbbk",
    "kbbbbkbkbkbbbbbk",
    ".kkbbbbbbbbbbkk.",
]
CRAWLER_FEET = [["..kdk.kdk..kdk..", "..kkk.kkk..kkk.."], [".kdk..kdk.kdk...", ".kkk..kkk.kkk..."]]
CRAWLER_FLAT = [
    "..kkkkkkkkkkkk..",
    ".kBBBBBBBBBBBBk.",
    "kBbkkbbbbbbkkbbk",
    "kbbbbbbbbbbbbbbk",
    "kkkkkkkkkkkkkkkk",
]
HEART = [
    ".kk...kk.",
    "krrk.krrk",
    "krprkrrrk",
    "krrrrrrrk",
    ".krrrrrk.",
    "..krrrk..",
    "...krk...",
    "....k....",
]
LANTERN = [
    "......kkkk......",
    ".....kmmmmk.....",
    "....kkkkkkkk....",
    "....kGGGGGGk....",
    "....kGGGGGGk....",
    "....kGGGGGGk....",
    "....kGGGGGGk....",
    "....kkkkkkkk....",
    "......kmmk......",
    ".......km.......",
    ".......km.......",
    ".......km.......",
    ".......km.......",
    ".......km.......",
    "......kmmk......",
    ".....kmmmmk.....",
]
FLAMES = [["......", "..Y...", ".YwY..", ".OYYO."], ["......", "...Y..", "..YwY.", ".OYYO."]]
BEACON = [
    "..kkkkkkkkkkkk..",
    "..kmMMMMMMMMmk..",
    "...kmmmmmmmmk...",
    "....kkkkkkkk....",
    ".....kmmSSk.....",
    ".....kmmSSk.....",
    ".....kmSSSk.....",
    ".....kmmSSk.....",
    ".....kmmSSk.....",
    ".....kmSSSk.....",
    ".....kmmSSk.....",
    ".....kmmSSk.....",
    ".....kmSSSk.....",
    ".....kmmSSk.....",
    "....kkmmSSkk....",
    "...kmmmmSSSSk...",
    "..kmmmmmSSSSSk..",
    "..kkkkkkkkkkkk..",
]
FIRE = [
    [
        ".......O........",
        "......OO........",
        "......OYO..O....",
        ".....OYYO.OO....",
        "....OOYYYOYO....",
        "....OYYwYYYO....",
        "...OOYwwwYYOO...",
        "...OYYwwwwYYO...",
        "...OYYwwwwYYO...",
        "....OYYwwYYO....",
    ],
    [
        "........O.......",
        "....O...OO......",
        "....OO.OYO......",
        "....OYOOYYO.....",
        "....OYYYYYOO....",
        "....OYYwYYYO....",
        "...OOYYwwYYOO...",
        "...OYYwwwwYYO...",
        "...OYYwwwwYYO...",
        "....OYYwwYYO....",
    ],
]


def things():
    picture = Picture(128, 64)
    # Row 0: the ember turning (four frames), the crawler walking (two), flat, a heart.
    for frame, (half, tall) in enumerate([(3, 4), (2, 4), (1, 4), (2, 4)]):
        ember(picture, frame * 16, 0, half, tall)
    for frame in range(2):
        picture.draw(64 + frame * 16, 4, CRAWLER)
        picture.draw(64 + frame * 16, 14, CRAWLER_FEET[frame])
    picture.draw(96, 11, CRAWLER_FLAT)
    picture.draw(115, 4, HEART)
    # Row 1: a lantern dark, lit (two frames), the platform (32 by 8), a spent heart.
    for frame in range(3):
        left = frame * 16
        glass = "s" if frame == 0 else "o"
        picture.draw(left, 16, [row.replace("G", glass).replace("k", "S").replace("m", "M") for row in LANTERN])
        if frame > 0:
            picture.draw(left + 5, 19, FLAMES[frame - 1])
    picture.fill(48, 16, 32, 7, "k")
    picture.fill(49, 17, 30, 1, "y")
    picture.fill(49, 18, 30, 1, "o")
    picture.fill(49, 19, 30, 3, "m")
    for x in range(49, 79):
        if noise(x, 0, 5) > 170:
            picture.put(x, 17, "Y")
        if x % 8 == 0:
            picture.put(x, 20, "S")
            picture.put(x, 21, "S")
        picture.put(x, 21, "S")
    picture.draw(54, 23, ["k..................k", "kk................kk"])
    picture.draw(83, 20, [row.replace("r", "S").replace("p", "S").replace("k", "m") for row in HEART])
    # Rows 2 and 3: the beacon, 16 by 32: cold, then burning (two frames).
    for frame in range(3):
        left = frame * 16
        picture.draw(left, 46, BEACON)
        if frame > 0:
            picture.draw(left, 36, FIRE[frame - 1])
    return picture


# ---------------------------------------------------------------- the backdrop


def blend(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3)) + (255,)


def sky():
    picture = Picture(320, 180)
    # Dusk: deep indigo overhead, through plum, to the last red of the day on the ruins.
    top, mid, low, glow = (0x0B, 0x0C, 0x18), (0x1B, 0x17, 0x2E), (0x3A, 0x1E, 0x33), (0x6A, 0x2C, 0x30)
    for y in range(180):
        t = y / 179
        # Stepped, with a scatter at each step, so the fade reads as pixel art.
        for x in range(320):
            level = t * 14 + (noise(x, y, 7) / 255 - 0.5) * 0.9
            step = max(0, min(14, int(level))) / 14
            if step < 0.5:
                colour = blend(top, mid, step / 0.5)
            elif step < 0.8:
                colour = blend(mid, low, (step - 0.5) / 0.3)
            else:
                colour = blend(low, glow, (step - 0.8) / 0.2)
            picture.put(x, y, colour)
    # A halo round the moon, in two dithered rings, then the moon: lamplight, bitten.
    for y in range(-40, 41):
        for x in range(-40, 41):
            d = (x * x + y * y) ** 0.5
            if 19 < d < 38 and noise(x, y, 5) < (90 if d < 27 else 40):
                r, g, b, _ = picture.pixels[40 + y][272 + x] if 0 <= 272 + x < 320 and 0 <= 40 + y < 180 else (0, 0, 0, 0)
                picture.put(272 + x, 40 + y, blend((r, g, b), (0x5A, 0x4A, 0x52), 0.35 if d < 27 else 0.2))
    for y in range(-20, 21):
        for x in range(-20, 21):
            if x * x + y * y <= 19 * 19 and (x - 9) ** 2 + (y + 7) ** 2 > 17 * 17:
                picture.put(272 + x, 40 + y, (0xF2, 0xD3, 0x9C, 255) if noise(x, y, 3) > 40 else (0xD9, 0xB4, 0x7E, 255))
    for star in range(110):
        x, y = noise(star, 1, 11) * 320 // 256, noise(star, 2, 11) * 120 // 256
        if (x - 272) ** 2 + (y - 40) ** 2 > 40 * 40:
            bright = noise(star, 3, 11)
            picture.put(x, y, (0xEC, 0xEA, 0xE6, 255) if bright > 235 else (0x9F, 0x9C, 0xB0, 255) if bright > 170 else (0x4E, 0x50, 0x68, 255))
            if bright > 245:
                # A few that twinkle: a cross of fainter pixels round them.
                for dx, dy in [(-1, 0), (1, 0), (0, -1), (0, 1)]:
                    picture.put(x + dx, y + dy, (0x7A, 0x78, 0x92, 255))
    return picture


def glow():
    picture = Picture(64, 64)
    for y in range(64):
        for x in range(64):
            reach = ((x - 31.5) ** 2 + (y - 31.5) ** 2) ** 0.5 / 32
            # Three rings, not a smooth fade, to sit with the pixel art.
            alpha = 0 if reach > 1 else 10 if reach > 0.72 else 22 if reach > 0.42 else 38
            picture.put(x, y, (0xF0, 0x93, 0x4A, alpha))
    return picture


def shade():
    picture = Picture(4, 4)
    picture.fill(0, 0, 4, 4, (0x0D, 0x0F, 0x13, 196))
    return picture


folder = pathlib.Path(__file__).parent
for name, made in [("tiles", tiles), ("hero", hero), ("things", things), ("sky", sky), ("glow", glow), ("shade", shade)]:
    made().save(folder / f"{name}.png")
