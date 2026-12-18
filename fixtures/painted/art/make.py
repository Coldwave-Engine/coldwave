"""Writes the painted fixture's model and its picture:

  box.gltf    a box one unit each way, sitting on its base, each face its own corners
              and its uvs across the whole picture; its material is wood: its base colour
              the picture beside it (white factor), no metal, rough; its buffer inside it
  boards.png  16 by 16: four boards of warm wood across, a dark seam between, and one
              red square in the top left corner, so which way up a face is drawn shows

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


def boards():
    rows = []
    for y in range(16):
        row = []
        for x in range(16):
            if x < 3 and y < 3:
                colour = (220, 40, 40, 255)
            elif y % 4 == 3:
                colour = (70, 45, 25, 255)
            else:
                shade = 10 * ((x // 4 + y // 4) % 2)
                colour = (190 + shade, 140 + shade, 80 + shade, 255)
            row.extend(colour)
        rows.append(row)
    return rows


def box():
    faces = [
        ((1, 0, 0), [(0.5, 0, 0.5), (0.5, 0, -0.5), (0.5, 1, -0.5), (0.5, 1, 0.5)]),
        ((-1, 0, 0), [(-0.5, 0, -0.5), (-0.5, 0, 0.5), (-0.5, 1, 0.5), (-0.5, 1, -0.5)]),
        ((0, 1, 0), [(-0.5, 1, 0.5), (0.5, 1, 0.5), (0.5, 1, -0.5), (-0.5, 1, -0.5)]),
        ((0, -1, 0), [(-0.5, 0, -0.5), (0.5, 0, -0.5), (0.5, 0, 0.5), (-0.5, 0, 0.5)]),
        ((0, 0, 1), [(-0.5, 0, 0.5), (0.5, 0, 0.5), (0.5, 1, 0.5), (-0.5, 1, 0.5)]),
        ((0, 0, -1), [(0.5, 0, -0.5), (-0.5, 0, -0.5), (-0.5, 1, -0.5), (0.5, 1, -0.5)]),
    ]
    # Bottom left, bottom right, top right, top left of the picture (v runs down it).
    uvs = [(0, 1), (1, 1), (1, 0), (0, 0)]
    positions, normals, coords, indices = [], [], [], []
    for normal, corners in faces:
        first = len(positions)
        for corner, uv in zip(corners, uvs):
            positions.append(corner)
            normals.append(normal)
            coords.append(uv)
        indices += [first, first + 1, first + 2, first, first + 2, first + 3]
    return positions, normals, coords, indices


def gltf():
    positions, normals, coords, indices = box()
    floats = lambda rows: b"".join(struct.pack("<" + "f" * len(row), *row) for row in rows)
    parts = [floats(positions), floats(normals), floats(coords), struct.pack("<" + "H" * len(indices), *indices)]
    views, offset = [], 0
    for part in parts:
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(part)})
        offset += len(part)
    blob = b"".join(parts)
    count = len(positions)
    return {
        "asset": {"version": "2.0", "generator": "fixtures/painted/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "box"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.8}}],
        "textures": [{"source": 0}],
        "images": [{"uri": "boards.png"}],
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": [-0.5, 0, -0.5], "max": [0.5, 1, 0.5]},
            {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        ],
    }


with open(os.path.join(HERE, "boards.png"), "wb") as out:
    out.write(png(16, 16, boards()))
with open(os.path.join(HERE, "box.gltf"), "w") as out:
    json.dump(gltf(), out, indent=1)
    out.write("\n")
