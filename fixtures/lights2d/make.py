"""Draws the 2D lights fixture's pictures: `python3 make.py` here.

art/tiles.png is a tileset of 16 by 16 tiles, 3 across: a flagstone, a cobble and a brick,
each its colour with a few shades of its own picked by a fixed rule (no random source), so
that light falling over them shows. art/crate.png is a 24 by 24 crate with planks and a
dark frame; art/barrel.png a 20 by 24 barrel, round at its top and bottom, clear outside.
art/stones.png is a tileset of 16 by 16 tiles, 3 across, that has a normal map beside it,
art/stones_n.png: raised bricks with sunken mortar, round cobbles and a slab with a groove,
each normal worked out from the tile's heights. art/shield.png is a 24 by 24 round shield
with a boss and a raised arrow pointing up and right, and art/shield_n.png its normal map,
so a flipped or turned shield shows its arrow lit from the other side. The normal maps are
tangent space as the engine reads them: red right, green up, blue out of the picture, 128
flat. Written with zlib alone, so the fixture needs nothing beside Python.
"""
import math
import struct
import zlib


def png(name, rows):
    """Writes `rows` (lists of 0xRRGGBBAA) as an 8-bit RGBA PNG file."""
    height, width = len(rows), len(rows[0])
    raw = b"".join(b"\0" + b"".join(struct.pack(">I", p) for p in row) for row in rows)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    with open(name, "wb") as out:
        out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def rgb(r, g, b, a=255):
    return (r << 24) | (g << 16) | (b << 8) | a


def shade(colour, by):
    r, g, b = colour
    return rgb(*(max(0, min(255, c + by)) for c in (r, g, b)))


def tile(kind, x, y):
    """A pixel of tile `kind` at `x`, `y` (0 to 15)."""
    grain = ((x * 7 + y * 13) ^ (x * y)) % 5 - 2
    if kind == 0:  # a flagstone: grey, its joints darker
        if x == 0 or y == 0:
            return shade((92, 96, 104), -30)
        return shade((150, 150, 158), grain * 6)
    if kind == 1:  # cobbles: four stones of the tile
        edge = x % 8 in (0, 7) or y % 8 in (0, 7)
        return shade((120, 104, 88), -40 if edge else grain * 8)
    # a brick: two rows, mortar between
    row = y // 8
    joint = y % 8 == 7 or (x + row * 8) % 16 == 15
    return rgb(190, 184, 170) if joint else shade((168, 72, 56), grain * 7)


def stone_height(kind, x, y):
    """The height of tile `kind` of art/stones.png at `x`, `y` (0 to 15, y down), 0 to 4."""
    if kind == 0:  # bricks: two rows, each brick bevelled down to the mortar
        row = y // 8
        bx, by = (x + row * 8) % 16, y % 8
        edge = min(bx, 15 - bx, by, 7 - by)
        return 0 if edge == 0 else min(edge, 2) * 2
    if kind == 1:  # cobbles: four domes
        dx, dy = (x % 8) - 3.5, (y % 8) - 3.5
        return max(0.0, 4 - (dx * dx + dy * dy) / 4)
    # a slab with a groove across it
    return 1 if y in (7, 8) else 3


def stone(kind, x, y):
    """A pixel of tile `kind` of art/stones.png."""
    h = stone_height(kind, x, y)
    base = [(150, 92, 70), (128, 120, 110), (110, 120, 132)][kind]
    return shade(base, int(h * 6) - 12)


def encoded(nx, ny, nz):
    """A normal as the levels of a normal map: red right, green up, blue out."""
    length = math.sqrt(nx * nx + ny * ny + nz * nz)
    return rgb(*(int(round(128 + 127 * c / length)) for c in (nx, ny, nz)))


def normal_of(height, x, y, width, height_px):
    """The normal at `x`, `y` of a picture whose heights `height` gives (y down), its slope by
    the heights each side, clamped at the picture's edges."""
    left, right = height(max(x - 1, 0), y), height(min(x + 1, width - 1), y)
    above, below = height(x, max(y - 1, 0)), height(x, min(y + 1, height_px - 1))
    return encoded(left - right, below - above, 2.0)


def tile_normal(kind, x, y):
    """The normal of tile `kind` of art/stones.png at `x`, `y`: its heights' slope, the tile
    wrapping round at its edges as a map lays it beside itself."""
    height = lambda x, y: stone_height(kind, x % 16, y % 16)
    return encoded(height(x - 1, y) - height(x + 1, y), height(x, y + 1) - height(x, y - 1), 2.0)


def shield_height(x, y):
    """The shield's height at `x`, `y` (y down): a dome, a boss, and an arrow up and right."""
    dx, dy = x - 11.5, y - 11.5
    r = math.sqrt(dx * dx + dy * dy)
    if r > 11.5:
        return 0.0
    h = 3.0 * (1 - (r / 11.5) ** 2)
    if r < 3:
        h += 2.0
    # The arrow: a shaft from the lower left to the upper right, and its head there.
    along, across = (dx - dy) / 2 ** 0.5, (dx + dy) / 2 ** 0.5
    if -9 < along < 6 and abs(across) < 1.2:
        h += 1.5
    if 4 <= along < 9 and abs(across) < (9 - along) * 0.8:
        h += 1.5
    return h


def main():
    png("art/tiles.png", [[tile(x // 16, x % 16, y) for x in range(48)] for y in range(16)])
    crate = []
    for y in range(24):
        line = []
        for x in range(24):
            frame = x < 2 or y < 2 or x > 21 or y > 21 or x == y or x == 23 - y
            plank = y % 6 == 0
            line.append(shade((120, 78, 40), -45) if frame else shade((196, 150, 92), -25 if plank else (x % 5) * 3))
        crate.append(line)
    png("art/crate.png", crate)
    barrel = []
    for y in range(24):
        line = []
        for x in range(20):
            # Round at the top and bottom: clear outside an ellipse's ends.
            dx, dy = (x - 9.5) / 10.0, max(0.0, abs(y - 11.5) - 8.0) / 4.0
            inside = dx * dx + dy * dy <= 1.0
            band = y in (4, 5, 18, 19)
            colour = shade((70, 70, 78), 0) if band else shade((132, 84, 48), int(18 * (1 - abs(dx))) - 9)
            line.append(colour if inside else rgb(0, 0, 0, 0))
        barrel.append(line)
    png("art/barrel.png", barrel)
    png("art/stones.png", [[stone(x // 16, x % 16, y) for x in range(48)] for y in range(16)])
    png("art/stones_n.png", [[tile_normal(x // 16, x % 16, y) for x in range(48)] for y in range(16)])
    shield = []
    for y in range(24):
        line = []
        for x in range(24):
            h = shield_height(x, y)
            line.append(shade((176, 150, 70), int(h * 10) - 15) if h > 0 else rgb(0, 0, 0, 0))
        shield.append(line)
    png("art/shield.png", shield)
    png("art/shield_n.png", [[normal_of(shield_height, x, y, 24, 24) for x in range(24)] for y in range(24)])


main()
