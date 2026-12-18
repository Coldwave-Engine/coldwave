"""Writes the specks3d fixture's leaf, a game's model that an emitter draws as its specks:

  leaf.gltf  a square one unit across about its middle, facing +z (as the engine's own
             speck), its uvs over the whole picture; its material is the picture beside
             it as its base colour, read texel by texel (nearest)
  leaf.png   16 by 16, a leaf on nothing: a green blade with a darker vein, every other
             texel clear (alpha 0), so a speck drawn as it covers only the leaf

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


BLADE = (120, 190, 70, 255)
VEIN = (60, 110, 40, 255)
CLEAR = (0, 0, 0, 0)


def leaf():
    rows = []
    for y in range(16):
        row = []
        for x in range(16):
            # A blade along the diagonal from bottom left to top right, widest in the middle.
            along, across = (x + (15 - y)) / 30.0, abs(x - (15 - y)) / 2.0
            width = 4.5 * (1.0 - abs(2.0 * along - 1.0))
            colour = CLEAR
            if across <= width:
                colour = VEIN if across < 0.75 else BLADE
            row.extend(colour)
        rows.append(row)
    return rows


def gltf():
    positions = [(-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0)]
    normals = [(0, 0, 1)] * 4
    # Bottom left, bottom right, top right, top left (v runs down).
    coords = [(0, 1), (1, 1), (1, 0), (0, 0)]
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
        "nodes": [{"mesh": 0, "name": "leaf"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}, "alphaMode": "BLEND"}],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9728, "minFilter": 9728}],
        "images": [{"uri": "leaf.png"}],
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-0.5, -0.5, 0], "max": [0.5, 0.5, 0]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        ],
    }


with open(os.path.join(HERE, "leaf.png"), "wb") as out:
    out.write(png(16, 16, leaf()))
with open(os.path.join(HERE, "leaf.gltf"), "w") as out:
    json.dump(gltf(), out, indent=1)
    out.write("\n")
