"""Draws the terrain fixture's pictures in flat colours: `python3 make.py` here.

art/meadow.png is a 47-tile set (`match = "both"`) of grass, 16 by 16 a tile, 8 across:
cell 0 a stone (the legend's `#`), then a tile for each of the 47 arrangements of a
cell's eight neighbours, in the order of their numbers (north-west 1, north 2, north-east
4, west 8, east 16, south-west 32, south 64, south-east 128; a corner counted only with
both its sides). A side with no grass beside it has a dark rim, a corner whose sides are
grass but not the corner a dark notch. art/shore.png is a 16-tile corner set (`match =
"corners"`) of sand `s` and water `w`, 4 across, in the order of the corners top-left 8,
top-right 4, bottom-left 2, bottom-right 1 (water 1, sand 0): each quarter of a tile the
terrain of its corner, with foam on the water where it meets sand. art/round.png is a
round window for a mask. `python3 make.py keys` prints the two sets' keys as game.toml
has them. Written with zlib alone, so the fixture needs nothing beside Python.
"""
import struct
import sys
import zlib

T = 16
N, NE, NW, W, E, SW, S, SE = 2, 4, 1, 8, 16, 32, 64, 128


def png(name, rows):
    """Writes `rows` (lists of 0xRRGGBBAA) as an 8-bit RGBA PNG file."""
    height, width = len(rows), len(rows[0])
    raw = b"".join(b"\0" + b"".join(struct.pack(">I", p) for p in row) for row in rows)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    with open(name, "wb") as out:
        out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def read(mask):
    """The arrangement as a cell's is read: a corner only with both its sides."""
    sides = mask & (N | W | E | S)
    for corner, a, b in ((NW, N, W), (NE, N, E), (SW, S, W), (SE, S, E)):
        if mask & a and mask & b:
            sides |= mask & corner
    return sides


BLOB = sorted({read(mask) for mask in range(256)})
assert len(BLOB) == 47

GRASS, RIM, STONE, STONE_RIM = 0x5AA83CFF, 0x2F6B22FF, 0x8A8A96FF, 0x55555FFF
SAND, WATER, FOAM, CLEAR = 0xE8D28AFF, 0x3C78C8FF, 0xBFE3FFFF, 0x00000000


def stone():
    return [[STONE_RIM if x in (0, T - 1) or y in (0, T - 1) else STONE for x in range(T)] for y in range(T)]


def grass(mask):
    tile = [[GRASS] * T for _ in range(T)]
    for y in range(T):
        for x in range(T):
            rim = (y < 2 and not mask & N) or (y >= T - 2 and not mask & S)
            rim = rim or (x < 2 and not mask & W) or (x >= T - 2 and not mask & E)
            for corner, a, b, cx, cy in ((NW, N, W, 0, 0), (NE, N, E, 1, 0), (SW, S, W, 0, 1), (SE, S, E, 1, 1)):
                near = (x < 2 if cx == 0 else x >= T - 2) and (y < 2 if cy == 0 else y >= T - 2)
                rim = rim or (near and mask & a and mask & b and not mask & corner)
            if rim:
                tile[y][x] = RIM
    return tile


def shore(bits):
    """Corners top-left, top-right, bottom-left, bottom-right from bits 8, 4, 2, 1: water 1."""
    wet = [[bits & 8, bits & 4], [bits & 2, bits & 1]]
    half = T // 2
    tile = [[CLEAR] * T for _ in range(T)]
    for y in range(T):
        for x in range(T):
            qx, qy = x // half, y // half
            here = wet[qy][qx]
            tile[y][x] = WATER if here else SAND
            # Foam on the water, two pixels from where its quarter meets a quarter of sand.
            across, down = wet[qy][1 - qx], wet[1 - qy][qx]
            near_x = (x >= half - 2) if qx == 0 else (x < half + 2)
            near_y = (y >= half - 2) if qy == 0 else (y < half + 2)
            if here and ((not across and near_x) or (not down and near_y)):
                tile[y][x] = FOAM
    return tile


def sheet(tiles, across):
    rows = (len(tiles) + across - 1) // across
    out = [[CLEAR] * (across * T) for _ in range(rows * T)]
    for at, tile in enumerate(tiles):
        ox, oy = (at % across) * T, (at // across) * T
        for y in range(T):
            out[oy + y][ox : ox + T] = tile[y]
    return out


def keys(blocks, across):
    rows = [blocks[at : at + across] for at in range(0, len(blocks), across)]
    return "\n\n".join("\n".join(" ".join(block[line] for block in row) for line in range(len(row[0]))) for row in rows)


def blob_key(mask):
    at = lambda bit: "g" if mask & bit else "."
    return [at(NW) + at(N) + at(NE), at(W) + "g" + at(E), at(SW) + at(S) + at(SE)]


def shore_key(bits):
    at = lambda bit: "w" if bits & bit else "s"
    return [at(8) + at(4), at(2) + at(1)]


if sys.argv[1:] == ["keys"]:
    print(keys([["---"] * 3] + [blob_key(mask) for mask in BLOB], 8))
    print()
    print(keys([shore_key(bits) for bits in range(16)], 4))
else:
    png("art/meadow.png", sheet([stone()] + [grass(mask) for mask in BLOB], 8))
    png("art/shore.png", sheet([shore(bits) for bits in range(16)], 4))
    r = 24
    png("art/round.png", [[0xFFFFFFFF if (x - r + 0.5) ** 2 + (y - r + 0.5) ** 2 <= r * r else CLEAR for x in range(2 * r)] for y in range(2 * r)])
