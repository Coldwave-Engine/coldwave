"""Draws art/tiles.png for fixtures/tiles and prints its legend: `python3 make.py` here.

128 cells of 8 by 8, 16 across and 8 down: more kinds than the 95 of ASCII. Each cell is a
colour of its own with a dark notch in its top-left corner and a light top edge, so a
turned or mirrored tile shows which way it is. Some are drawn for the scene (by number):

    112 a frame's corner, its arms along the top and the left   113 the frame's top edge
    114 its left edge   115 a fan, an arrow pointing right       116 to 119 water, a clip
    120 to 123 ground   124 a lamp, lit                          125 the lamp, out

The legend is a character a cell: the printable ASCII but `.` and `~` (92), then 16
Latin and 20 Greek letters, so every cell from 92 on is a character past ASCII.
Written with zlib alone, so the fixture needs nothing beside Python.
"""
import struct
import zlib
from pathlib import Path

SIDE, ACROSS, DOWN = 8, 16, 8
LEGEND = (
    "".join(chr(c) for c in range(0x21, 0x7F) if chr(c) not in ".~")
    + "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏ"
    + "αβγδεζηθικλμνξοπρστυ"
)
assert len(LEGEND) == ACROSS * DOWN == 128

STONE, LIGHT, DARK = (70, 74, 92), (220, 214, 180), (30, 30, 40)


def plain(index):
    """A cell of its own colour, notched at its top-left, lit along its top."""
    colour = ((index * 37) % 200 + 40, (index * 91) % 200 + 40, (index * 53) % 200 + 40)
    cell = [[colour] * SIDE for _ in range(SIDE)]
    cell[0] = [tuple(min(255, c + 60) for c in colour)] * SIDE
    for y in range(2):
        for x in range(2):
            cell[y][x] = DARK
    return cell


def framed(top, left):
    """A piece of the frame: stone, lit along its top and (or) its left edge."""
    cell = [[STONE] * SIDE for _ in range(SIDE)]
    for y in range(SIDE):
        for x in range(SIDE):
            if (top and y < 2) or (left and x < 2):
                cell[y][x] = LIGHT
    return cell


def fan():
    cell = [[(60, 40, 70)] * SIDE for _ in range(SIDE)]
    for x in range(1, 7):
        cell[3][x] = cell[4][x] = (250, 200, 60)
    for d in range(3):
        cell[3 - d][6 - d] = cell[4 + d][6 - d] = (250, 200, 60)
    return cell


def water(frame):
    cell = [[(40, 90, 200)] * SIDE for _ in range(SIDE)]
    for x in range(SIDE):
        cell[(frame * 2 + (x // 4)) % SIDE][x] = (190, 225, 255)
    return cell


def ground(index):
    cell = [[(110 + 12 * index, 80, 50)] * SIDE for _ in range(SIDE)]
    cell[0] = [(90, 170, 70)] * SIDE
    cell[index + 3][index * 2 + 1] = (60, 40, 30)
    return cell


def lamp(lit):
    cell = [[(25, 25, 35)] * SIDE for _ in range(SIDE)]
    for y in range(2, 6):
        for x in range(2, 6):
            cell[y][x] = (255, 230, 120) if lit else (80, 80, 90)
    return cell


DRAWN = {112: framed(True, True), 113: framed(True, False), 114: framed(False, True), 115: fan()}
DRAWN.update({116 + f: water(f) for f in range(4)})
DRAWN.update({120 + g: ground(g) for g in range(4)})
DRAWN.update({124: lamp(True), 125: lamp(False)})


def png(width, height, pixels):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    raw = b"".join(b"\0" + bytes(c for p in row for c in (*p, 255)) for row in pixels)
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


pixels = [[None] * (SIDE * ACROSS) for _ in range(SIDE * DOWN)]
for index in range(ACROSS * DOWN):
    cell = DRAWN.get(index) or plain(index)
    for y in range(SIDE):
        for x in range(SIDE):
            pixels[(index // ACROSS) * SIDE + y][(index % ACROSS) * SIDE + x] = cell[y][x]
Path(__file__).with_name("art").joinpath("tiles.png").write_bytes(png(SIDE * ACROSS, SIDE * DOWN, pixels))
print(LEGEND)
