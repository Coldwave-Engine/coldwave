"""Writes the room's meshes as glTF 2.0 files, each with its buffer written into it as
base64, so a file is the whole mesh and its text is what git keeps:

  room.gltf    the floor, four walls with a doorway, and a ceiling beam: one mesh
  crate.gltf   a box one unit each way, sitting on its base, in two colours
  pillar.gltf  a column of eight sides, two units high

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def box(x0, y0, z0, x1, y1, z1):
    """The six faces of a box, each its own four corners with the face's normal."""
    faces = [
        ((1, 0, 0), [(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)]),
        ((-1, 0, 0), [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)]),
        ((0, 1, 0), [(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)]),
        ((0, -1, 0), [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)]),
        ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
        ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
    ]
    return faces


def prism(sides, radius, height):
    """A column standing on y = 0: its sides, then its top."""
    faces = []
    for i in range(sides):
        a0 = 2 * math.pi * i / sides
        a1 = 2 * math.pi * (i + 1) / sides
        mid = (a0 + a1) / 2
        normal = (round(math.sin(mid), 6), 0, round(math.cos(mid), 6))
        p = lambda a, y: (round(radius * math.sin(a), 6), y, round(radius * math.cos(a), 6))
        faces.append((normal, [p(a0, 0), p(a1, 0), p(a1, height), p(a0, height)]))
    top = [(round(radius * math.sin(2 * math.pi * i / sides), 6), height, round(radius * math.cos(2 * math.pi * i / sides), 6)) for i in range(sides)]
    faces.append(((0, 1, 0), top))
    return faces


def write(name, parts):
    """parts: a list of (colour as linear RGBA, faces). One primitive a colour."""
    blob = b""
    accessors, views, primitives, materials = [], [], [], []
    for colour, faces in parts:
        positions, normals, indices = [], [], []
        for normal, corners in faces:
            first = len(positions)
            for corner in corners:
                positions.append(corner)
                normals.append(normal)
            for i in range(1, len(corners) - 1):
                indices += [first, first + i, first + i + 1]
        lo = [min(p[k] for p in positions) for k in range(3)]
        hi = [max(p[k] for p in positions) for k in range(3)]
        for data, kind, fmt, extra in [
            (positions, "VEC3", "<3f", {"min": lo, "max": hi}),
            (normals, "VEC3", "<3f", {}),
            (indices, "SCALAR", "<H", {}),
        ]:
            packed = b"".join(struct.pack(fmt, *(d if isinstance(d, tuple) else (d,))) for d in data)
            while (len(blob)) % 4:
                blob += b"\0"
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(packed)})
            blob += packed
            accessor = {"bufferView": len(views) - 1, "componentType": 5123 if kind == "SCALAR" else 5126,
                        "count": len(data), "type": kind}
            accessor.update(extra)
            accessors.append(accessor)
        materials.append({"pbrMetallicRoughness": {"baseColorFactor": colour, "metallicFactor": 0}})
        a = len(accessors)
        primitives.append({"attributes": {"POSITION": a - 3, "NORMAL": a - 2}, "indices": a - 1,
                           "material": len(materials) - 1})
    gltf = {
        "asset": {"version": "2.0", "generator": "fixtures/room/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": name}],
        "meshes": [{"primitives": primitives}],
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob),
                     "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
    }
    with open(os.path.join(HERE, name + ".gltf"), "w") as out:
        json.dump(gltf, out, indent=1)
        out.write("\n")


# The room is 16 units across (x from -8 to 8), 12 deep (z from -12 to 0) and 5 high.
STONE = [0.32, 0.30, 0.28, 1]
FLOOR = [0.20, 0.17, 0.14, 1]
BEAM = [0.25, 0.12, 0.06, 1]
write("room", [
    (FLOOR, box(-8, -0.5, -12, 8, 0, 0)),
    (STONE, box(-8.5, 0, -12.5, 8.5, 5, -12) + box(-8.5, 0, -12, -8, 5, 0) + box(8, 0, -12, 8.5, 5, 0)
            # The near wall has a doorway in the middle, 2 wide and 3 high.
            + box(-8.5, 0, 0, -1, 5, 0.5) + box(1, 0, 0, 8.5, 5, 0.5) + box(-1, 3, 0, 1, 5, 0.5)),
    (BEAM, box(-8, 4.4, -6.3, 8, 4.8, -5.7)),
])
write("crate", [
    ([0.45, 0.25, 0.10, 1], box(-0.5, 0, -0.5, 0.5, 1, 0.5)),
    ([0.65, 0.45, 0.20, 1], box(-0.4, 1, -0.4, 0.4, 1.05, 0.4)),
])
write("pillar", [([0.55, 0.55, 0.6, 1], prism(8, 0.4, 4.4))])
