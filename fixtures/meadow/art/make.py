"""Writes the meadow fixture's pictures: hills.png, 128 by 128 samples of 16-bit grey (the
fields fixture's valley, round hill and steep peak, over 128 metres, white at 24); path.png,
the 128 by 128 grey mask of a path winding up the valley; and the layers, 64 by 64 colour
pictures that tile: grass.png, dirt.png, rock.png (with rock_n.png, its normal, and
rock_s.png, its occlusion, roughness and height), snow.png and moss.png. And lake.gltf, the
water of lake.toml: the fields' whole square, flat at 1.9 metres, which fills the valley.
Only integers and a fixed generator of numbers reach the files (no clock), so the same
script writes the same bytes. Run it from anywhere: python3 make.py.
"""

import base64
import json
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


def place(i):
    return -SIZE / 2 + i * SIZE / (SIDE - 1)


png("hills.png", SIDE, SIDE, 16, 0, [
    b"".join(struct.pack(">H", min(65535, round(height(place(i), place(j)) / HIGH * 65535))) for i in range(SIDE))
    for j in range(SIDE)
])


def path(x, z):
    """How much of the path is at x, z: a band 3 metres wide along a winding line."""
    centre = -10 + 14 * math.sin(z / 17.0)
    off = abs(x - centre)
    return max(0.0, min(1.0, (3.0 - off) / 1.5))


png("path.png", SIDE, SIDE, 8, 0, [bytes(round(path(place(i), place(j)) * 255) for i in range(SIDE)) for j in range(SIDE)])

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
texture("dirt.png", (112, 84, 58), 40)
texture("rock.png", (120, 112, 104), 70)
texture("snow.png", (236, 240, 246), 20)
texture("moss.png", (64, 92, 40), 40)


def bumps(i, j):
    """The rock's height, 0 to 1, tiling every 64 pixels: a few round lumps."""
    t = 2 * math.pi / 64
    return 0.5 + 0.25 * math.sin(i * t * 2) * math.cos(j * t * 3) + 0.25 * math.sin((i + j) * t * 4)


normal, surface = [], []
for j in range(64):
    nrow, srow = b"", b""
    for i in range(64):
        dx = (bumps(i + 1, j) - bumps(i - 1, j)) * 4
        dy = (bumps(i, j - 1) - bumps(i, j + 1)) * 4
        length = math.sqrt(dx * dx + dy * dy + 1)
        nrow += bytes(round((c / length * 0.5 + 0.5) * 255) for c in (-dx, -dy, 1))
        h = bumps(i, j)
        srow += bytes((round(160 + 95 * h), round(235 - 60 * h), round(h * 255)))
    normal.append(nrow)
    surface.append(srow)
png("rock_n.png", 64, 64, 8, 2, normal)
png("rock_s.png", 64, 64, 8, 2, surface)


# lake.gltf: one square facing up, its material `water` (dark, smooth, mostly a mirror), which
# lake.toml's `[render] mirror` names; its buffer is inside it as base64, so the file is text.
LEVEL, HALF = 1.9, SIZE / 2
corners = [(-HALF, LEVEL, HALF), (HALF, LEVEL, HALF), (HALF, LEVEL, -HALF), (-HALF, LEVEL, -HALF)]
blob = b"".join(struct.pack("<3f", *corner) for corner in corners)
blob += struct.pack("<3f", 0, 1, 0) * 4 + struct.pack("<6H", 0, 1, 2, 0, 2, 3)
lake = {
    "asset": {"version": "2.0", "generator": "fixtures/meadow/art/make.py"},
    "scene": 0,
    "scenes": [{"nodes": [0]}],
    "nodes": [{"mesh": 0, "name": "lake"}],
    "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
    "materials": [{"name": "water", "pbrMetallicRoughness": {
        "baseColorFactor": [0.10, 0.16, 0.20, 1], "metallicFactor": 0.6, "roughnessFactor": 0.04}}],
    "accessors": [
        {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
         "min": [-HALF, LEVEL, -HALF], "max": [HALF, LEVEL, HALF]},
        {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
        {"bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR"},
    ],
    "bufferViews": [{"buffer": 0, "byteOffset": at, "byteLength": size} for at, size in ((0, 48), (48, 48), (96, 12))],
    "buffers": [{"byteLength": len(blob),
                 "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
}
with open(os.path.join(HERE, "lake.gltf"), "w") as out:
    json.dump(lake, out, indent=1)
    out.write("\n")
