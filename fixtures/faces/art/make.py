"""Writes the faces fixture's model and its sheet:

  card.gltf  a card one unit across and one high, facing +z, standing on its base; its
             uvs cover the sheet's top left cell alone (0 to 0.5 each way), so a thing
             shows another cell by moving them (`Mesh.u`, `Mesh.v`); its material is
             paper: the sheet beside it as its base colour, read texel by texel (nearest),
             rough, no metal
  faces.png  32 by 32, four cells of 16 by 16, each a face on its own colour inside a dark
             frame two pixels wide (so a cell's edge, read between two texels, is the
             frame on both sides): happy on yellow, sad on blue, surprised on green,
             asleep on pink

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


FRAME = (40, 30, 30, 255)
INK = (30, 20, 20, 255)
# Each cell's colour, and its face's eyes and mouth as the texels (x, y) of the cell that
# are ink: across the top left, top right, bottom left, bottom right cells.
EYES_OPEN = [(5, 5), (5, 6), (10, 5), (10, 6)]
EYES_SHUT = [(4, 6), (5, 6), (6, 6), (9, 6), (10, 6), (11, 6)]
SMILE = [(4, 9), (5, 10), (6, 11), (7, 11), (8, 11), (9, 11), (10, 10), (11, 9)]
FROWN = [(4, 11), (5, 10), (6, 9), (7, 9), (8, 9), (9, 9), (10, 10), (11, 11)]
GASP = [(6, 9), (7, 9), (8, 9), (9, 9), (6, 10), (9, 10), (6, 11), (7, 11), (8, 11), (9, 11)]
LINE = [(6, 10), (7, 10), (8, 10), (9, 10)]
CELLS = [
    ((250, 210, 60, 255), EYES_OPEN + SMILE),
    ((90, 150, 240, 255), EYES_OPEN + FROWN),
    ((110, 210, 120, 255), EYES_OPEN + GASP),
    ((240, 150, 190, 255), EYES_SHUT + LINE),
]


def sheet():
    rows = []
    for y in range(32):
        row = []
        for x in range(32):
            cx, cy = x % 16, y % 16
            colour, ink = CELLS[(y // 16) * 2 + x // 16]
            if cx < 2 or cy < 2 or cx > 13 or cy > 13:
                colour = FRAME
            elif (cx, cy) in ink:
                colour = INK
            row.extend(colour)
        rows.append(row)
    return rows


def gltf():
    positions = [(-0.5, 0, 0), (0.5, 0, 0), (0.5, 1, 0), (-0.5, 1, 0)]
    normals = [(0, 0, 1)] * 4
    # Bottom left, bottom right, top right, top left of the top left cell (v runs down).
    coords = [(0, 0.5), (0.5, 0.5), (0.5, 0), (0, 0)]
    indices = [0, 1, 2, 0, 2, 3]
    floats = lambda rows: b"".join(struct.pack("<" + "f" * len(row), *row) for row in rows)
    parts = [floats(positions), floats(normals), floats(coords), struct.pack("<" + "H" * len(indices), *indices)]
    views, offset = [], 0
    for part in parts:
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(part)})
        offset += len(part)
    blob = b"".join(parts)
    return {
        "asset": {"version": "2.0", "generator": "fixtures/faces/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "card"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}}],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9728, "minFilter": 9728}],
        "images": [{"uri": "faces.png"}],
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.5, 0, 0], "max": [0.5, 1, 0]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        ],
    }


with open(os.path.join(HERE, "faces.png"), "wb") as out:
    out.write(png(32, 32, sheet()))
with open(os.path.join(HERE, "card.gltf"), "w") as out:
    json.dump(gltf(), out, indent=1)
    out.write("\n")
