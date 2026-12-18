"""Draws the masks fixture's pictures: `python3 make.py` here.

round.png is a disc 64 across whose alpha falls from whole to none over its last eight
pixels, so a mask cut from it shows where the alpha is half or more: a disc of about 60.
cloud.png is a small white cloud. Written with zlib alone.
"""
import math
import struct
import zlib


def png(name, rows):
    height, width = len(rows), len(rows[0])
    raw = b"".join(b"\0" + b"".join(struct.pack(">I", p) for p in row) for row in rows)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    with open(name, "wb") as out:
        out.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def disc(x, y):
    d = math.hypot(x + 0.5 - 32, y + 0.5 - 32)
    alpha = max(0, min(255, round((32 - d) / 8 * 255)))
    return 0xffffff00 | alpha


png("round.png", [[disc(x, y) for x in range(64)] for y in range(64)])
cloud = ["....wwww....", "..wwwwwwww..", ".wwwwwwwwwww", "wwwwwwwwwwww", ".wwwwwwwwww."]
png("cloud.png", [[0xf4f4f4ff if c == "w" else 0 for c in line] for line in cloud])
