"""Writes the modelblocks fixture's model: tile.glb, a box one unit each way sitting on its
base, each face its own corners with uvs across the whole picture, and three PNG pictures
inside it (`image/png`), each 64 by 64:

  colour     the base colour: tiles of four colours, each shaded across, and a red tile in
             the top left corner, so which way up a face is drawn shows
  normal     a normal map (tangent space, +y up the picture): a smooth round bump in each tile
  surface    metal and roughness (glTF: green is roughness, blue is metal): the left half
             metal and smooth, the right half rough and not metal, in bands

Run it from anywhere: python3 make.py. It needs nothing beyond Python: the PNG files are
written here, so the same bytes come out on any machine. The game's project asks for the
model's pictures in blocks (`[pictures] models = "blocks"`).
"""

import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = 64


def png(pixels):
    rows = b"".join(b"\0" + bytes(v for pixel in row for v in pixel) for row in pixels)
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", SIDE, SIDE, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def colour(x, y):
    if x < 16 and y < 16:
        return (220, 40, 40)
    tile = [(230, 200, 120), (90, 150, 210), (110, 180, 90), (200, 120, 170)][(x // 16 + y // 16) % 4]
    shade = 1.0 - 0.25 * ((x % 16) + (y % 16)) / 30
    return tuple(int(c * shade) for c in tile)


def normal(x, y):
    # A smooth bump in each tile: its height a cosine of the distance from the middle.
    dx, dy = (x % 16) - 7.5, (y % 16) - 7.5
    r = math.hypot(dx, dy)
    slope = 0.0 if r >= 8 or r == 0 else 0.35 * math.sin(math.pi * r / 8)
    n = (dx / max(r, 1e-9) * slope, -dy / max(r, 1e-9) * slope, 1.0)
    length = math.sqrt(sum(c * c for c in n))
    return tuple(int(round((c / length * 0.5 + 0.5) * 255)) for c in n)


def surface(x, y):
    band = (y // 8) % 2
    if x < SIDE // 2:
        return (0, 40 + 30 * band, 255)
    return (0, 200 + 40 * band, 0)


def box():
    faces = [
        ((1, 0, 0), [(0.5, 0, 0.5), (0.5, 0, -0.5), (0.5, 1, -0.5), (0.5, 1, 0.5)]),
        ((-1, 0, 0), [(-0.5, 0, -0.5), (-0.5, 0, 0.5), (-0.5, 1, 0.5), (-0.5, 1, -0.5)]),
        ((0, 1, 0), [(-0.5, 1, 0.5), (0.5, 1, 0.5), (0.5, 1, -0.5), (-0.5, 1, -0.5)]),
        ((0, -1, 0), [(-0.5, 0, -0.5), (0.5, 0, -0.5), (0.5, 0, 0.5), (-0.5, 0, 0.5)]),
        ((0, 0, 1), [(-0.5, 0, 0.5), (0.5, 0, 0.5), (0.5, 1, 0.5), (-0.5, 1, 0.5)]),
        ((0, 0, -1), [(0.5, 0, -0.5), (-0.5, 0, -0.5), (-0.5, 1, -0.5), (0.5, 1, -0.5)]),
    ]
    uvs = [(0, 1), (1, 1), (1, 0), (0, 0)]
    positions, normals, coords, indices = [], [], [], []
    for n, corners in faces:
        first = len(positions)
        for corner, uv in zip(corners, uvs):
            positions.append(corner)
            normals.append(n)
            coords.append(uv)
        indices += [first, first + 1, first + 2, first, first + 2, first + 3]
    floats = lambda rows: b"".join(struct.pack("<" + "f" * len(row), *row) for row in rows)
    return [floats(positions), floats(normals), floats(coords), struct.pack("<" + "H" * len(indices), *indices)], len(positions), len(indices)


pictures = [png([[make(x, y) for x in range(SIDE)] for y in range(SIDE)]) for make in (colour, normal, surface)]
parts, count, index_count = box()
views, blob = [], b""
for part in parts + pictures:
    views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(part)})
    blob += part + b"\0" * (-len(part) % 4)
root = {
    "asset": {"version": "2.0", "generator": "fixtures/modelblocks/art/make.py"},
    "scene": 0,
    "scenes": [{"nodes": [0]}],
    "nodes": [{"mesh": 0, "name": "tile"}],
    "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
    "materials": [{
        "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicRoughnessTexture": {"index": 2}},
        "normalTexture": {"index": 1},
    }],
    "textures": [{"source": 0}, {"source": 1}, {"source": 2}],
    "images": [{"bufferView": 4 + at, "mimeType": "image/png"} for at in range(3)],
    "buffers": [{"byteLength": len(blob)}],
    "bufferViews": views,
    "accessors": [
        {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": [-0.5, 0, -0.5], "max": [0.5, 1, 0.5]},
        {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
        {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2"},
        {"bufferView": 3, "componentType": 5123, "count": index_count, "type": "SCALAR"},
    ],
}
text = json.dumps(root, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
body = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(blob), 0x004E4942) + blob
with open(os.path.join(HERE, "tile.glb"), "wb") as out:
    out.write(b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body)
