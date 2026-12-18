"""Writes the flipbook3d fixture's puff and its sheet:

  puff.gltf  a square one unit across about its middle, facing +z (as the engine's own
             speck); its uvs cover the sheet's top left cell alone (a quarter across, half
             down), so a speck shows another cell by moving them
             (`Emitter.cells_across`, `Emitter.cells_down`); its material is the
             sheet as its base colour, read texel by texel (nearest)
  puff.png   64 by 32, eight cells of 16 by 16, a fireball's life left to right and then
             down: a small white-hot core that grows, reddens and breaks into smoke, every
             texel outside it clear (alpha 0)

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def png(width, height, pixels):
    """RGBA rows, top first, as a PNG file."""
    raw = b"".join(b"\x00" + bytes(row) for row in pixels)

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


# Each cell's radius in texels, its core's colour and its rim's.
CELLS = [
    (2.5, (255, 255, 230), (255, 230, 120)),
    (3.5, (255, 250, 200), (255, 190, 60)),
    (4.5, (255, 230, 140), (250, 140, 40)),
    (5.5, (255, 200, 90), (220, 90, 30)),
    (6.0, (240, 150, 60), (160, 60, 30)),
    (6.5, (190, 100, 50), (110, 60, 50)),
    (7.0, (120, 90, 80), (80, 70, 70)),
    (7.5, (90, 85, 85), (70, 70, 72)),
]


def sheet():
    rows = []
    for y in range(32):
        row = []
        for x in range(64):
            radius, core, rim = CELLS[(y // 16) * 4 + x // 16]
            dx, dy = x % 16 - 7.5, y % 16 - 7.5
            far = (dx * dx + dy * dy) ** 0.5
            colour = (0, 0, 0, 0)
            if far <= radius:
                colour = (core if far <= radius * 0.55 else rim) + (255,)
            row.extend(colour)
        rows.append(row)
    return rows


def gltf():
    positions = [(-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0)]
    normals = [(0, 0, 1)] * 4
    # Bottom left, bottom right, top right, top left of the top left cell (v runs down).
    coords = [(0, 0.5), (0.25, 0.5), (0.25, 0), (0, 0)]
    indices = [0, 1, 2, 0, 2, 3]
    floats = lambda rows: b"".join(struct.pack("<" + "f" * len(row), *row) for row in rows)
    parts = [floats(positions), floats(normals), floats(coords), struct.pack("<" + "H" * len(indices), *indices)]
    views, offset = [], 0
    for part in parts:
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(part)})
        offset += len(part)
    blob = b"".join(parts)
    return {
        "asset": {"version": "2.0", "generator": "art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "puff"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}, "alphaMode": "BLEND"}],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9728, "minFilter": 9728}],
        "images": [{"uri": "puff.png"}],
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.5, -0.5, 0], "max": [0.5, 0.5, 0]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        ],
    }


with open(os.path.join(HERE, "puff.png"), "wb") as out:
    out.write(png(64, 32, sheet()))
with open(os.path.join(HERE, "puff.gltf"), "w") as out:
    json.dump(gltf(), out, indent=1)
    out.write("\n")
