#!/usr/bin/env python3
"""Draws Ballast's pictures. Run it from anywhere: python3 fixtures/ballast/art/make.py

Every picture is drawn here, pixel by pixel, from the palette below: nothing is taken
from anywhere else. The same input always writes the same bytes, so the PNG files beside
this script are checked in and this is how to change them. Only the standard library is
used.

  tiles.png   80x16    the tileset, 16-pixel cells: hull plate, its lit top, a vent,
                       a grating (the one-way platform), spikes
  hero.png    128x24   eight frames of 16 by 24: idle 0-1, run 2-5, jump 6, fall 7
  things.png  256x128  everything that moves, and the switches and the doors: where each
                       is on the sheet is the table at the top of main.luau
  hold.png    480x270  the backdrop: the inside of a ship's hold
  logo.png    268x52   the name, for the title
  glow.png    64x64    warm light, see-through
  shade.png   4x4      a dark see-through sheet behind the title and the end screens
"""
import pathlib
import struct
import zlib

PALETTE = {
    ".": (0, 0, 0, 0),
    "k": (0x0B, 0x0D, 0x12, 255),  # outline
    "d": (0x15, 0x17, 0x1C, 255),  # the engine's ground colour
    "1": (0x18, 0x1E, 0x2A, 255),  # the hull, dark to light
    "2": (0x20, 0x29, 0x39, 255),
    "3": (0x2B, 0x37, 0x4C, 255),
    "4": (0x3B, 0x4A, 0x64, 255),
    "5": (0x56, 0x6A, 0x8A, 255),
    "6": (0x8B, 0x9B, 0xB4, 255),
    "w": (0xEC, 0xEA, 0xE6, 255),
    "r": (0xF2, 0x36, 0x4B, 255),  # the hero's cap
    "R": (0xA8, 0x1F, 0x33, 255),
    "n": (0xF6, 0xC9, 0xA0, 255),  # skin
    "N": (0xC9, 0x8E, 0x6C, 255),
    "b": (0x2F, 0x5D, 0x8C, 255),  # a jacket, and the lift
    "B": (0x4F, 0x8F, 0xCF, 255),
    "c": (0x29, 0xAD, 0xFF, 255),
    "m": (0x33, 0x38, 0x45, 255),  # trousers
    "M": (0x4A, 0x51, 0x62, 255),
    "o": (0x5E, 0x3B, 0x22, 255),  # wood, dark to light
    "O": (0x8A, 0x5A, 0x34, 255),
    "y": (0xD9, 0xB9, 0x8A, 255),
    "Y": (0xFB, 0xE6, 0xB8, 255),
    "u": (0x7A, 0x34, 0x24, 255),  # rust
    "U": (0xAB, 0x52, 0x36, 255),
    "a": (0xF0, 0x93, 0x4A, 255),
    "l": (0xFF, 0xD7, 0x5E, 255),  # lamp light, and warning paint
    "g": (0x1E, 0x7A, 0x46, 255),  # a switch that is down
    "G": (0x3B, 0xD1, 0x6F, 255),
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

    def box(self, left, top, width, height, face, light, dark, edge="k"):
        """A block with an outline, a lit top and left, and a shaded bottom and right."""
        self.fill(left, top, width, height, edge)
        self.fill(left + 1, top + 1, width - 2, height - 2, face)
        self.fill(left + 1, top + 1, width - 2, 1, light)
        self.fill(left + 1, top + 1, 1, height - 2, light)
        self.fill(left + 1, top + height - 2, width - 2, 1, dark)
        self.fill(left + width - 2, top + 1, 1, height - 2, dark)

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


def blend(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(4))


# ---------------------------------------------------------------- tiles


def plate(picture, left, salt):
    """A cell of hull plate: a riveted panel with a seam along two sides."""
    for y in range(16):
        for x in range(16):
            colour = "2" if noise(x // 4, y // 4, salt) > 210 else "3"
            if x == 15 or y == 15:
                colour = "1"
            elif x == 0 or y == 0:
                colour = "4"
            picture.put(left + x, y, colour)
    for x, y in ((3, 3), (12, 3), (3, 12), (12, 12)):
        picture.put(left + x, y, "5")
        picture.put(left + x, y + 1, "1")


def tiles():
    picture = Picture(80, 16)
    # `#`: plate. `=`: plate with the light on its top edge, for what is stood on.
    plate(picture, 0, 1)
    plate(picture, 16, 2)
    picture.fill(16, 0, 16, 1, "6")
    picture.fill(16, 1, 16, 1, "5")
    picture.fill(16, 2, 16, 1, "4")
    picture.fill(16, 3, 16, 1, "1")
    # `%`: plate with a vent in it.
    plate(picture, 32, 3)
    for y in (5, 7, 9):
        picture.fill(36, y, 8, 1, "k")
        picture.fill(36, y + 1, 8, 1, "4")
    # `-`: a grating, see-through under its bar: the one-way platform.
    picture.fill(48, 0, 16, 1, "6")
    picture.fill(48, 1, 16, 2, "4")
    picture.fill(48, 3, 16, 1, "k")
    for x in range(48, 64, 4):
        picture.fill(x + 1, 1, 2, 2, "2")
        picture.put(x + 3, 4, "3")
        picture.put(x + 3, 5, "2")
    # `^`: spikes.
    for at in range(4):
        left = 64 + at * 4
        for y in range(10):
            half = 2 if y > 6 else 1 if y > 2 else 0
            for x in range(-half, half + 1):
                colour = "6" if x < 0 else "4" if x > 0 else "5"
                picture.put(left + 1 + x + (0 if half else 0), 6 + y, colour if half else "w")
    return picture


# ---------------------------------------------------------------- the hero

# The head and the body, the same in every frame; the hero faces right.
BODY = [
    "................",
    ".....kkkkkk.....",
    "....krrrrrrk....",
    "...krrrrrrrrk...",
    "...kRRRRRRRRkk..",
    "...knnnnknnkk...",
    "...kNnnnnnnnk...",
    "....kNnnnnnk....",
    "....kkkkkkkk....",
    "...kbBBBBBBbk...",
    "...kbBllllBbk...",
    "...kbBBBBBBbk...",
    "...kbBBBBBnnk...",
    "...kbbBBBBbbk...",
    "....kmmmmmmk....",
]
LEGS = {
    "stand": [
        "....kmMMMMmk....",
        "....kmMkkMmk....",
        "....kmMkkMmk....",
        "....kmMkkMmk....",
        "....kmMkkMmk....",
        "....kmMkkMmk....",
        "....kOOkkOOk....",
        "...kOOOkkOOOk...",
        "...kkkkkkkkkk...",
    ],
    "stride": [
        "....kmMMMMmk....",
        "....kmMMMMmk....",
        "...kmMMkkMMmk...",
        "...kmMk..kMmk...",
        "..kmMk....kMmk..",
        "..kmMk....kMmk..",
        "..kOOk....kOOk..",
        ".kOOOk....kOOOk.",
        ".kkkkk....kkkkk.",
    ],
    "pass": [
        "....kmMMMMmk....",
        "....kmMMMMmk....",
        ".....kmMMmk.....",
        ".....kmMMmk.....",
        ".....kmMMmkk....",
        ".....kmMmOOk....",
        ".....kOOkkkk....",
        "....kOOOk.......",
        "....kkkkk.......",
    ],
    "jump": [
        "....kmMMMMmk....",
        "...kmMMkkMMmk...",
        "...kmMk..kMmk...",
        "...kOOk..kMmk...",
        "..kOOOk..kOOk...",
        "..kkkkk.kOOOk...",
        "........kkkkk...",
        "................",
        "................",
    ],
    "fall": [
        "....kmMMMMmk....",
        "....kmMkkMmk....",
        "...kmMk..kMmk...",
        "...kmMk..kMmk...",
        "...kmMk..kMmk...",
        "...kOOk..kOOk...",
        "...kOOk..kOOk...",
        "...kkkk..kkkk...",
        "................",
    ],
}


def hero():
    picture = Picture(128, 24)
    # Idle breathes one pixel; a run is two strides with the legs passing between.
    frames = [("stand", 0), ("stand", 1), ("stride", 0), ("pass", 1), ("stride", 0), ("pass", 1), ("jump", 0), ("fall", 0)]
    for frame, (legs, sink) in enumerate(frames):
        rows = BODY + LEGS[legs]
        assert len(rows) == 24 and all(len(row) == 16 for row in rows), legs
        if sink:
            rows = [rows[0]] + rows[:14] + rows[15:]
        picture.draw(frame * 16, 0, rows)
    # The second stride swaps which leg leads: a darker leg in front.
    for y in range(15, 24):
        for x in range(8):
            a, b = picture.pixels[y][64 + x], picture.pixels[y][64 + 15 - x]
            picture.pixels[y][64 + x], picture.pixels[y][64 + 15 - x] = b, a
    return picture


# ---------------------------------------------------------------- things


def crate(picture, left, top, size):
    """A wooden crate: boards, a frame and a brace across it."""
    picture.box(left, top, size, size, "O", "y", "o")
    for at in range(2, size - 2):
        picture.put(left + at, top + at, "o")
        picture.put(left + at, top + at - 1 if at > 2 else top + at, "y")
    picture.fill(left + 2, top + 2, size - 4, 1, "y")
    picture.fill(left + 2, top + size - 3, size - 4, 1, "o")
    for x, y in ((2, 2), (size - 3, 2), (2, size - 3), (size - 3, size - 3)):
        picture.put(left + x, top + y, "6")


def iron(picture, left, top, width, height, face, light, dark, salt):
    """A block of metal, pitted."""
    picture.box(left, top, width, height, face, light, dark)
    for y in range(2, height - 2):
        for x in range(2, width - 2):
            if noise(x, y, salt) > 215:
                picture.put(left + x, top + y, dark)


def girder(picture, left, top, width, height, face, light, dark):
    """A bar with a bolt near each end."""
    picture.box(left, top, width, height, face, light, dark)
    if height >= 5 and width >= 12:
        for x in (3, width - 4):
            picture.put(left + x, top + height // 2, "k")
    elif width >= 5 and height >= 12:
        for y in (3, height - 4):
            picture.put(left + width // 2, top + y, "k")


def planks(picture, left, top, width, height):
    """A long board."""
    picture.box(left, top, width, height, "O", "y", "o")
    for x in range(left + 8, left + width - 4, 17):
        picture.fill(x, top + 1, 1, height - 2, "o")
    for x in (left + 3, left + width - 4):
        picture.put(x, top + height // 2, "6")


WHEEL = [
    "..kkkkkk..",
    ".k444444k.",
    "k44k44k44k",
    "k444kk444k",
    "k44k66k44k",
    "k44k66k44k",
    "k444kk444k",
    "k44k44k44k",
    ".k444444k.",
    "..kkkkkk..",
]
HOOK = [
    "kkkkkkkkkkkk",
    "k5555555555k",
    "k4444444444k",
    "kkkk4444kkkk",
    "...k4444k...",
    "...k4kk4k...",
    "...k4kk4k...",
    "...k4444k...",
    "....kkkk....",
    "............",
    "............",
    "............",
]
LAUNCHER = [
    "kkkkkkkkkkkkkkkk",
    "k55555555555555k",
    "k44444444444444k",
    "k4444kkkkkk4444k",
    "kkkkk222222k444k",
    "kkkkk222222kl44k",
    "kkkkk222222kl44k",
    "k4444kkkkkk4444k",
    "k44444444444444k",
    "k4kak4kak4kak44k",
    "k4akl4akl4akl44k",
    "k44444444444444k",
    "k33333333333333k",
    "kkkkkkkkkkkkkkkk",
    "..kk........kk..",
    "..kk........kk..",
]
DART = ["wkkkkkk.rr", "w666666krr", "wkkkkkk.rr"]
LINK = [".kkkkkkkkkkkkkk.", "k66k55555555k66k", "k44k33333333k44k", ".kkkkkkkkkkkkkk."]
DOOR = [
    "kkkkkkkkkkkkkkkk",
    "k55555555555555k",
    "k5kkkkkkkkkkkk4k",
    "k5k2222222222k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2332222332k4k",
    "k5k2332112332k4k",
    "k5k2332112332k4k",
    "k5k2332222332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k233333a332k4k",
    "k5k233333a332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2333333332k4k",
    "k5k2222222222k4k",
    "k5k1111111111k4k",
    "kkkkkkkkkkkkkkkk",
]


def things():
    picture = Picture(256, 128)
    crate(picture, 0, 0, 16)
    # The seesaw's ballast: rusted iron.
    iron(picture, 16, 0, 14, 14, "U", "a", "u", 1)
    # The weight: steel, with a lifting eye painted on.
    iron(picture, 32, 0, 20, 20, "5", "6", "4", 2)
    picture.fill(38, 6, 8, 1, "l")
    picture.fill(38, 13, 8, 1, "l")
    picture.fill(38, 6, 1, 8, "l")
    picture.fill(45, 6, 1, 8, "l")
    # The shield: a steel plate on a foot, taller than it is wide.
    iron(picture, 56, 0, 16, 24, "4", "6", "3", 3)
    for y in range(3, 21, 6):
        picture.fill(59, y, 10, 2, "l")
        picture.fill(59, y + 2, 10, 1, "k")
    # The cart and one wheel.
    picture.box(72, 0, 28, 10, "U", "a", "u")
    picture.fill(75, 3, 22, 1, "u")
    picture.fill(75, 6, 22, 1, "u")
    for x in (74, 97):
        picture.put(x, 2, "6")
        picture.put(x, 7, "6")
    picture.draw(100, 0, WHEEL)
    picture.draw(112, 0, HOOK)
    picture.draw(128, 0, LAUNCHER)
    picture.draw(144, 0, DART)
    picture.draw(144, 4, LINK)
    # A switch, up (rust) and down (lit green): a plate on a base.
    for top, face, light in ((0, "U", "a"), (8, "g", "G")):
        picture.fill(160, top + 4, 28, 2, "k")
        picture.fill(161, top + 4, 26, 1, "4")
        rise = 0 if face == "U" else 2
        picture.fill(162, top + rise, 24, 4 - rise, "k")
        picture.fill(163, top + rise + 1, 22, 3 - rise, face)
        picture.fill(163, top + rise + 1, 22, 1, light)
    # The door, shut and lit: the way out.
    picture.draw(192, 0, DOOR)
    picture.draw(208, 0, DOOR)
    for y in range(3, 31):
        for x in range(211, 221):
            warm = "Y" if 214 <= x <= 217 else "l"
            picture.put(x, y, warm if y > 5 else "l")
    picture.fill(211, 30, 10, 1, "a")
    # The lift (blue: it moves by itself), the hatch, and the fixed ironwork.
    girder(picture, 0, 32, 40, 6, "B", "c", "b")
    girder(picture, 40, 32, 48, 6, "B", "c", "b")
    girder(picture, 88, 32, 40, 6, "4", "6", "3")
    girder(picture, 224, 0, 8, 24, "4", "6", "3")
    girder(picture, 240, 0, 6, 76, "4", "6", "3")
    # Boards: the seesaw and the drawbridge.
    planks(picture, 0, 40, 108, 6)
    planks(picture, 0, 48, 126, 6)
    return picture


# ---------------------------------------------------------------- the backdrop


PORTHOLES = (123, 283, 443)  # their centres across, 110 down: main.luau lights them
LAMPS = (203, 363)  # caged lamps between them, 58 down


def hold():
    """The inside of the hold: ribs, stringers and rivets in the dark, cold sea light from
    three portholes spilling down the plates, two caged lamps, and the corners in shadow.
    Light is put on in a few steps, so the picture keeps a small palette."""
    picture = Picture(480, 270)
    top, bottom = (0x1C, 0x25, 0x35, 255), (0x0E, 0x10, 0x16, 255)
    sea, warm = (0x6F, 0x9C, 0xC4, 255), (0xF0, 0x93, 0x4A, 255)

    def light(x, y):
        """How much sea light and lamp light reach the wall here, each 0 to 1 in steps."""
        cold = 0.0
        for centre in PORTHOLES:
            dx, dy = (x - centre) / 46, (y - 118) / 90 if y > 110 else (y - 110) / 30
            cold = max(cold, 1 - (dx * dx + dy * dy) ** 0.5)
        hot = 0.0
        for centre in LAMPS:
            dx, dy = (x - centre) / 34, (y - 62) / 34
            hot = max(hot, 1 - (dx * dx + dy * dy) ** 0.5)
        return round(max(cold, 0) * 4) / 4, round(max(hot, 0) * 3) / 3

    def shade(x, y):
        """The corners in shadow: 0 in the middle, up to 1 at the corners, in thirds."""
        dx, dy = (x - 240) / 240, (y - 120) / 150
        return round(max(0.0, min(1.0, (dx * dx + dy * dy - 0.35) * 0.9)) * 3) / 3

    def lit(colour, x, y):
        cold, hot = light(x, y)
        colour = blend(colour, sea, cold * 0.22)
        colour = blend(colour, warm, hot * 0.16)
        return blend(colour, (0x08, 0x09, 0x0D, 255), shade(x, y) * 0.55)

    for y in range(270):
        for x in range(480):
            colour = blend(top, bottom, round(y / 269 * 4) / 4)
            if noise(x // 6, y // 6, 9) > 240:
                colour = blend(colour, PALETTE["2"], 0.35)
            picture.put(x, y, lit(colour, x, y))
    for x in range(40, 480, 80):
        for y in range(270):
            picture.put(x, y, lit(PALETTE["3"], x, y))
            for at in range(1, 5):
                picture.put(x + at, y, lit(PALETTE["2"], x + at, y))
            picture.put(x + 5, y, lit((0x10, 0x13, 0x1A, 255), x + 5, y))
        for y in range(10, 270, 20):
            picture.put(x + 2, y, lit(PALETTE["4"], x + 2, y))
    for y in (70, 160, 236):
        for x in range(480):
            picture.put(x, y, lit(PALETTE["4"], x, y))
            picture.put(x, y + 1, lit(PALETTE["2"], x, y + 1))
            picture.put(x, y + 2, lit(PALETTE["2"], x, y + 2))
            picture.put(x, y + 3, lit(PALETTE["k"], x, y + 3))
    for centre in PORTHOLES:
        for y in range(-11, 12):
            for x in range(-11, 12):
                far = x * x + y * y
                if far <= 49:
                    # The sea through the glass: a pale sky, a horizon, darker water.
                    sky = blend((0xB8, 0xD4, 0xE8, 255), sea, round((y + 7) / 7 * 4) / 4)
                    water = blend((0x3B, 0x5E, 0x84, 255), (0x24, 0x3A, 0x58, 255), round(y / 7 * 3) / 3)
                    colour = sky if y < 1 else water
                    if y == 1:
                        colour = (0xD8, 0xEC, 0xF8, 255)
                    if x + y == -6 or x + y == -5:
                        colour = blend(colour, PALETTE["w"], 0.5)  # a glint on the glass
                    picture.put(centre + x, 110 + y, colour)
                elif far <= 81:
                    picture.put(centre + x, 110 + y, "k")
                elif far <= 121:
                    picture.put(centre + x, 110 + y, "5" if y < -3 else "4" if y < 4 else "3")
    for centre in LAMPS:
        # A caged bulb on a bracket under the first stringer.
        picture.fill(centre - 1, 50, 2, 6, "k")
        picture.fill(centre - 4, 56, 8, 8, "k")
        picture.fill(centre - 3, 57, 6, 6, "l")
        picture.fill(centre - 2, 58, 2, 2, "Y")
        picture.fill(centre - 4, 59, 8, 1, "u")
        picture.fill(centre - 1, 56, 1, 8, "u")
    return picture


# ---------------------------------------------------------------- the name

LETTERS = {
    "B": ["XXXX.", "X...X", "X...X", "XXXX.", "X...X", "X...X", "XXXX."],
    "A": [".XXX.", "X...X", "X...X", "XXXXX", "X...X", "X...X", "X...X"],
    "L": ["X....", "X....", "X....", "X....", "X....", "X....", "XXXXX"],
    "S": [".XXXX", "X....", "X....", ".XXX.", "....X", "....X", "XXXX."],
    "T": ["XXXXX", "..X..", "..X..", "..X..", "..X..", "..X..", "..X.."],
}


def logo():
    """BALLAST in blocks of six pixels, each lit from above like a plate, on a hard shadow."""
    picture = Picture(268, 52)
    for at, letter in enumerate("BALLAST"):
        for row, line in enumerate(LETTERS[letter]):
            for column, mark in enumerate(line):
                if mark == "X":
                    left, top = 4 + at * 38 + column * 6, 2 + row * 6
                    picture.fill(left + 4, top + 4, 6, 6, "k")
    for at, letter in enumerate("BALLAST"):
        for row, line in enumerate(LETTERS[letter]):
            for column, mark in enumerate(line):
                if mark == "X":
                    left, top = 4 + at * 38 + column * 6, 2 + row * 6
                    above = row > 0 and LETTERS[letter][row - 1][column] == "X"
                    below = row < 6 and LETTERS[letter][row + 1][column] == "X"
                    picture.fill(left, top, 6, 6, "Y" if row < 3 else "y")
                    if not above:
                        picture.fill(left, top, 6, 1, "w")
                    if not below:
                        picture.fill(left, top + 5, 6, 1, "O")
    return picture


def glow():
    picture = Picture(64, 64)
    for y in range(64):
        for x in range(64):
            far = ((x - 31.5) ** 2 + (y - 31.5) ** 2) ** 0.5 / 32
            if far < 1:
                picture.put(x, y, (0xFF, 0xD7, 0x5E, round(150 * (1 - far) ** 2)))
    return picture


def shade():
    picture = Picture(4, 4)
    picture.fill(0, 0, 4, 4, (0x0B, 0x0D, 0x12, 170))
    return picture


folder = pathlib.Path(__file__).parent
for name, picture in (
    ("tiles.png", tiles()),
    ("hero.png", hero()),
    ("things.png", things()),
    ("hold.png", hold()),
    ("logo.png", logo()),
    ("glow.png", glow()),
    ("shade.png", shade()),
):
    picture.save(folder / name)
