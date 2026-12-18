"""Writes the fields fixture's pictures: hills.png, 128 by 128 samples of 16-bit grey (a
valley between a round hill and a steep peak, over 128 metres, white at 24), and the
three layers, 64 by 64 colour pictures that tile: grass.png, rock.png and snow.png. Only
integers reach the files (a fixed generator of numbers, no clock), so the same script
writes the same bytes. Run it from anywhere: python3 make.py.
"""

import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


def png(name, width, height, depth, kind, rows):
    data = b"".join(b"\0" + row for row in rows)
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, depth, kind, 0, 0, 0))
    out += chunk(b"IDAT", zlib.compress(data, 9)) + chunk(b"IEND", b"")
    with open(os.path.join(HERE, name), "wb") as file:
        file.write(out)


def height(x, z):
    """Metres at x, z from the middle: a soft hill, a steep peak and a long rise."""
    hill = 6.0 * math.exp(-((x + 22) ** 2 + (z + 5) ** 2) / (2 * 12.0 ** 2))
    peak = 22.0 * math.exp(-((x - 28) ** 2 + (z + 30) ** 2) / (2 * 9.0 ** 2))
    rise = 3.0 * (1 + math.sin(z / 9.0)) * 0.5
    return hill + peak + rise


SIDE, SIZE, HIGH = 128, 128.0, 24.0
rows = []
for j in range(SIDE):
    row = b""
    for i in range(SIDE):
        x = -SIZE / 2 + i * SIZE / (SIDE - 1)
        z = -SIZE / 2 + j * SIZE / (SIDE - 1)
        row += struct.pack(">H", min(65535, round(height(x, z) / HIGH * 65535)))
    rows.append(row)
png("hills.png", SIDE, SIDE, 16, 0, rows)

seed = 12345


def rand():
    """0 to 255 from a fixed linear congruential generator."""
    global seed
    seed = (seed * 1103515245 + 12345) % 2147483648
    return (seed >> 16) & 255


def texture(name, base, spread):
    rows = []
    for _ in range(64):
        row = b""
        for _ in range(64):
            n = rand() * spread // 255
            row += bytes(max(0, min(255, c + n - spread // 2)) for c in base)
        rows.append(row)
    png(name, 64, 64, 8, 2, rows)


texture("grass.png", (70, 120, 45), 50)
texture("rock.png", (120, 112, 104), 70)
texture("snow.png", (236, 240, 246), 20)
