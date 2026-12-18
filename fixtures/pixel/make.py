"""Draws the pixel fixture's pictures, pixel by pixel: `python3 make.py` here.

tiles.png is two 8 by 8 tiles (grass over earth, then brick), hero.png a 12 by 16 figure
and coin.png a 9 by 9 coin with a bright edge on one side, so a turn shows. Written
with zlib alone, so the fixture needs nothing beside Python.
"""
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


def picture(lines, palette):
    return [[palette[c] for c in line] for line in lines]


CLEAR = 0x00000000
palette = {
    ".": CLEAR,
    "g": 0x5aa83cff, "G": 0x3d7a2bff, "e": 0x7a4f2eff, "E": 0x5c3a21ff,
    "b": 0xa8553aff, "B": 0x6e3424ff, "m": 0xc9b79cff,
    "k": 0x1b1b24ff, "s": 0xf0c8a0ff, "r": 0xd8423cff, "u": 0x3c5ad8ff, "w": 0xf4f4f4ff,
    "y": 0xf2c230ff, "Y": 0xa87a12ff, "W": 0xfff6c0ff,
}
grass = ["gggggggg", "gGggGggg", "GeGGeGGe", "eeeEeeee", "eEeeeeEe", "eeeeEeee", "eeEeeeee", "Eeeeeeee"]
brick = ["bbbBbbbb", "bbbBbbbb", "BBBBBBBB", "bBbbbbbB", "bBbbbbbB", "BBBBBBBB", "bbbbBbbb", "mmmmmmmm"]
png("tiles.png", picture([a + b for a, b in zip(grass, brick)], palette))
png("hero.png", picture([
    "....kkkk....", "...kssssk...", "...ksksks...", "...kssssk...", "....kssk....",
    "...krrrrk...", "..krrrrrrk..", "..ksrrrrsk..", "..ksrrrrsk..", "...krrrrk...",
    "...kuuuuk...", "...kuuuuk...", "...kuk.kuk..", "...kuk.kuk..", "..kkk..kkk..",
    "............",
], palette))
png("coin.png", picture([
    "...yyy...", ".yyyyyy..", ".yyYYyyW.", "yyYyyyyWW", "yyYyyyyWW", "yyYyyyyWW", ".yyYYyyW.",
    ".yyyyyy..", "...yyy...",
], palette))
