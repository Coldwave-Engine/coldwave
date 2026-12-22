"""Writes the relight fixture's models as glTF 2.0 files with their buffers inside them as
base64, so each file is the whole mesh and its text is what git keeps:

  room.gltf   a room 8 metres square and 3 high, its walls 0.3 thick, closed but for a
              doorway in the wall at +z (x -0.6 to 0.6, 2.2 high); a polished dark floor, a
              red wall at -x, a blue one at +x; outside the doorway a yard of stone and, ten
              metres off, an orange wall the low sun lights
  door.gltf   the door: 1.2 wide, 2.2 high, 6 cm thick, its hinge at x = 0, so a turn about y
              swings it open
  wall.gltf   a wall 5 cm thick that splits the room at x = 0, floor to ceiling, with an
              opening 1.2 wide and 2.2 high from z = -2.6 to -1.4 (wall.toml)

Each wall is a box, so its inside faces turn into the room and a probe inside a wall sees
their backs. Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def box(x0, y0, z0, x1, y1, z1):
    """The six faces of a box, each its own four corners with the face's normal."""
    return [
        ((1, 0, 0), [(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)]),
        ((-1, 0, 0), [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)]),
        ((0, 1, 0), [(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)]),
        ((0, -1, 0), [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)]),
        ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
        ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
    ]


def write(name, parts):
    """parts: a list of (material, faces). One primitive a material."""
    blob = b""
    accessors, views, primitives, materials = [], [], [], []
    for material, faces in parts:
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
            while len(blob) % 4:
                blob += b"\0"
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(packed)})
            blob += packed
            accessor = {"bufferView": len(views) - 1, "componentType": 5123 if kind == "SCALAR" else 5126,
                        "count": len(data), "type": kind}
            accessor.update(extra)
            accessors.append(accessor)
        materials.append(material)
        a = len(accessors)
        primitives.append({"attributes": {"POSITION": a - 3, "NORMAL": a - 2}, "indices": a - 1,
                           "material": len(materials) - 1})
    gltf = {
        "asset": {"version": "2.0", "generator": "fixtures/relight/art/make.py"},
        "extensionsUsed": ["KHR_materials_emissive_strength"],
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



def paint(name, colour, rough=0.9, metal=0.0):
    return {"name": name, "pbrMetallicRoughness": {"baseColorFactor": colour + [1], "metallicFactor": metal,
                                                    "roughnessFactor": rough}}


# Inside: x and z from -4 to 4, y from 0 to 3. The walls stand outside that, 0.3 thick.
T = 0.3
D = 0.6
PLASTER = paint("plaster", [0.78, 0.76, 0.72])
RED = paint("red", [0.75, 0.08, 0.05])
BLUE = paint("blue", [0.10, 0.22, 0.65])
FLOOR = paint("floor", [0.16, 0.14, 0.13], rough=0.18)
STONE = paint("stone", [0.45, 0.43, 0.40], rough=0.8)
ORANGE = paint("orange", [0.85, 0.45, 0.18])
write("room", [
    (FLOOR, box(-4 - T, -T, -4 - T, 4 + T, 0, 4 + T)),
    (PLASTER, box(-4 - T, 3, -4 - T, 4 + T, 3 + T, 4 + T)
     # The back wall, and the wall at +z with its doorway.
     + box(-4, 0, -4 - T, 4, 3, -4)
     + box(-4, 0, 4, -D, 3, 4 + T) + box(D, 0, 4, 4, 3, 4 + T) + box(-D, 2.2, 4, D, 3, 4 + T)),
    (RED, box(-4 - T, 0, -4 - T, -4, 3, 4 + T)),
    (BLUE, box(4, 0, -4 - T, 4 + T, 3, 4 + T)),
    (STONE, box(-8, -T, 4 + T, 8, 0, 14)),
    (ORANGE, box(-5, 0, 10, 5, 4, 10.4)),
])
write("door", [(paint("door", [0.55, 0.36, 0.20], rough=0.6), box(0, 0, -0.03, 2 * D, 2.2, 0.03))])
W = 0.025
write("wall", [(PLASTER, box(-W, 0, -4, W, 3, -2.6) + box(-W, 0, -1.4, W, 3, 4) + box(-W, 2.2, -2.6, W, 3, -1.4))])
