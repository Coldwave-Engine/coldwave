"""Writes the seasheet fixture's model and its pictures:

  sea.gltf    a square of sea twenty metres across, flat, facing up, of eight by eight
              squares; its first uvs tile four times across it (0 to 4), its second
              cover it once (0 to 1), for a picture laid over the whole of it
  water.png   64 by 64, which tiles: in red, white flecks of foam on nothing; in green,
              soft bands of ripples (two pictures in one, as a material reads two)
  shore.png   32 by 32, light in the middle fading to dark at the edges: the sea's own
              light, read through the second uvs

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import math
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


def picture(size, red, green=None):
    """A picture `size` square, opaque, its red `red(x, y)` from 0 to 1 and its green
    `green(x, y)` (grey, red in every channel, without one)."""
    byte = lambda v: max(0, min(255, round(v * 255)))
    rows = []
    for y in range(size):
        row = []
        for x in range(size):
            r = byte(red(x, y))
            g = byte(green(x, y)) if green else r
            row.extend((r, g, r if green is None else 0, 255))
        rows.append(row)
    return rows


def foam(x, y):
    # Flecks where two slow waves of a whole number of periods across meet: it tiles.
    a = math.sin(2 * math.pi * (3 * x + 5 * y) / 64) * math.sin(2 * math.pi * (7 * x - 2 * y) / 64)
    return max(0.0, a - 0.55) / 0.45


def ripples(x, y):
    return 0.5 + 0.5 * math.sin(2 * math.pi * (2 * x + y) / 64) * math.cos(2 * math.pi * (x - 3 * y) / 64)


def shore(x, y):
    d = math.hypot((x + 0.5) / 32 - 0.5, (y + 0.5) / 32 - 0.5) / 0.5
    return max(0.15, 1.0 - d * d)


def gltf():
    n, half = 8, 10.0
    positions, normals, first, second = [], [], [], []
    for j in range(n + 1):
        for i in range(n + 1):
            s, t = i / n, j / n
            positions.append((-half + 2 * half * s, 0.0, -half + 2 * half * t))
            normals.append((0.0, 1.0, 0.0))
            first.append((4 * s, 4 * t))
            second.append((s, t))
    indices = []
    for j in range(n):
        for i in range(n):
            a = j * (n + 1) + i
            b, c, d = a + 1, a + n + 1, a + n + 2
            # Wound to face up (+y), as glTF's counter-clockwise front.
            indices += [a, c, b, b, c, d]
    floats = lambda rows: b"".join(struct.pack("<" + "f" * len(row), *row) for row in rows)
    parts = [floats(positions), floats(normals), floats(first), floats(second), struct.pack("<" + "H" * len(indices), *indices)]
    views, offset = [], 0
    for part in parts:
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(part)})
        offset += len(part)
    blob = b"".join(parts)
    count = len(positions)
    return {
        "asset": {"version": "2.0", "generator": "fixtures/seasheet/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "sea"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "TEXCOORD_1": 3}, "indices": 4, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [0.12, 0.36, 0.52, 1], "metallicFactor": 0, "roughnessFactor": 0.35}}],
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": [-half, 0, -half], "max": [half, 0, half]},
            {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5126, "count": count, "type": "VEC2"},
            {"bufferView": 4, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        ],
    }


with open(os.path.join(HERE, "water.png"), "wb") as out:
    out.write(png(64, 64, picture(64, foam, ripples)))
with open(os.path.join(HERE, "shore.png"), "wb") as out:
    out.write(png(32, 32, picture(32, shore)))
with open(os.path.join(HERE, "sea.gltf"), "w") as out:
    json.dump(gltf(), out, indent=1)
    out.write("\n")
