"""Writes the levels of detail of fixtures/lods: a post (post.gltf) and its two levels beside
it, each a box a little smaller than the one before (so a finer level holds the coarser
inside it), painted in one material, `paint`, whose colour tells the levels apart: level 0
terracotta, level 1 blue (post.lod1.gltf), level 2 green (post.lod2.gltf). And a lamp
(lamp.gltf) with a level 1 alone (lamp.lod1.gltf): its level 2 is drawn by level 1.
Each is a glTF 2.0 file with its buffer written into it as base64.

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def box(half, colour, name):
    """A box `half` wide, deep and high each way from its middle, standing on y = 0."""
    hx, hy, hz = half
    corners, normals, triangles = [], [], []
    for axis in range(3):
        for side in (-1.0, 1.0):
            normal = [0.0, 0.0, 0.0]
            normal[axis] = side
            u, v = (axis + 1) % 3, (axis + 2) % 3
            first = len(corners)
            for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                p = [0.0, 0.0, 0.0]
                p[axis] = side
                p[u], p[v] = a, b
                corners.append((p[0] * hx, (p[1] + 1) * hy, p[2] * hz))
                normals.append(tuple(normal))
            if side > 0:
                triangles += [first, first + 1, first + 2, first, first + 2, first + 3]
            else:
                triangles += [first, first + 2, first + 1, first, first + 3, first + 2]
    blob = b"".join(struct.pack("<3f", *p) for p in corners)
    blob += b"".join(struct.pack("<3f", *n) for n in normals)
    blob += struct.pack("<%dH" % len(triangles), *triangles)
    while len(blob) % 4:
        blob += b"\0"
    n = len(corners)
    low = [min(p[k] for p in corners) for k in range(3)]
    high = [max(p[k] for p in corners) for k in range(3)]
    document = {
        "asset": {"version": "2.0", "generator": "fixtures/lods/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": name, "mesh": 0}],
        "meshes": [{"name": name, "primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
        "materials": [{"name": "paint", "pbrMetallicRoughness": {"baseColorFactor": [*colour, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.9}}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": n, "type": "VEC3", "min": low, "max": high},
            {"bufferView": 1, "componentType": 5126, "count": n, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5123, "count": len(triangles), "type": "SCALAR"},
        ],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": n * 12},
            {"buffer": 0, "byteOffset": n * 12, "byteLength": n * 12},
            {"buffer": 0, "byteOffset": n * 24, "byteLength": len(triangles) * 2},
        ],
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
    }
    return json.dumps(document, indent=1) + "\n"


for name, half, colour in [
    ("post.gltf", (0.5, 1.0, 0.5), (0.72, 0.30, 0.18)),
    ("post.lod1.gltf", (0.48, 0.98, 0.48), (0.15, 0.30, 0.75)),
    ("post.lod2.gltf", (0.46, 0.96, 0.46), (0.20, 0.62, 0.22)),
    ("lamp.gltf", (0.3, 1.5, 0.3), (0.85, 0.80, 0.30)),
    ("lamp.lod1.gltf", (0.28, 1.48, 0.28), (0.55, 0.25, 0.65)),
]:
    with open(os.path.join(HERE, name), "w") as out:
        out.write(box(half, colour, name.split(".")[0]))
