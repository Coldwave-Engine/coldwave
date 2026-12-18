"""Draws the blocks fixture's pictures as PNG files, from sums alone:

  sky.png           256 by 128, a painted sky: smooth, so blocks hold it (in blocks)
  hill.png          128 by 64, a painted hill with a soft edge into clear (in blocks)
  stones/*.png      three painted stones of odd sizes, packed by stones.atlas.toml (in blocks)
  pixels.png        32 by 32, pixel art of a hard colour at every pixel (kept as pixels:
                    blocks would change it too much)
  odd.png           30 by 18, painted, its sides no whole number of 4 (in blocks, its
                    last ones running past it)
  tiles.png         50 by 18, three painted tiles of 16 by 18 and two spare columns (in blocks)
  belt.png          64 by 18, painted stripes that meet themselves left to right (in blocks)
  sign.png          64 by 32, painted, named in `plain` (kept as pixels)

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def write(name, width, height, pixel):
    rows = b"".join(
        b"\0" + bytes(channel for x in range(width) for channel in pixel(x, y)) for y in range(height)
    )

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    path = os.path.join(HERE, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as file:
        file.write(data)


def clamp(value):
    return max(0, min(255, int(round(value))))


def sky(x, y):
    t = y / 127
    glow = math.exp(-(((x - 180) / 60) ** 2 + ((y - 90) / 30) ** 2))
    return (clamp(40 + 150 * t + 90 * glow), clamp(70 + 110 * t + 60 * glow), clamp(140 + 80 * t), 255)


def hill(x, y):
    top = 20 + 14 * math.sin(x / 20)
    edge = clamp((y - top) * 64)
    shade = y / 63
    return (clamp(60 + 40 * shade), clamp(120 + 50 * shade - 10 * math.sin(x / 9)), clamp(50 + 20 * shade), edge)


def stone(width, height, tone):
    def pixel(x, y):
        dx, dy = (x + 0.5 - width / 2) / (width / 2), (y + 0.5 - height / 2) / (height / 2)
        inside = clamp((1 - math.hypot(dx, dy)) * 6 * 255)
        light = 1 - 0.4 * (dx + dy)
        return (clamp(tone[0] * light), clamp(tone[1] * light), clamp(tone[2] * light), inside)

    return pixel


def pixels(x, y):
    seed = (x * 73856093 ^ y * 19349663) & 0xFFFFFFFF
    seed = (seed * 1103515245 + 12345) & 0xFFFFFFFF
    return ((seed >> 8) & 255, (seed >> 16) & 255, (seed >> 24) & 255, 255)


def painted(width, height):
    return lambda x, y: (clamp(200 * x / width + 30), clamp(160 * y / height + 40), 120, 255)


def tiles(x, y):
    cell = min(x // 16, 2)
    tone = ((90, 150, 80), (150, 120, 80), (90, 110, 170))[cell]
    light = 1 - 0.3 * (y / 17) + 0.1 * math.sin((x % 16) / 16 * math.pi)
    return (clamp(tone[0] * light), clamp(tone[1] * light), clamp(tone[2] * light), 255)


def belt(x, y):
    wave = 0.5 + 0.5 * math.sin(x / 64 * 2 * math.pi)
    return (clamp(60 + 150 * wave), clamp(60 + 40 * wave + 5 * y), clamp(200 - 120 * wave), 255)


write("sky.png", 256, 128, sky)
write("hill.png", 128, 64, hill)
write("stones/big.png", 37, 29, stone(37, 29, (170, 160, 150)))
write("stones/flat.png", 45, 15, stone(45, 15, (150, 130, 120)))
write("stones/small.png", 19, 17, stone(19, 17, (190, 180, 160)))
write("pixels.png", 32, 32, pixels)
write("odd.png", 30, 18, painted(30, 18))
write("sign.png", 64, 32, painted(64, 32))
write("tiles.png", 50, 18, tiles)
write("belt.png", 64, 18, belt)
