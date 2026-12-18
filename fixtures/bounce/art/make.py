"""Writes the bounce fixture's room as a glTF 2.0 file with its buffer inside it as base64,
so the file is the whole mesh and its text is what git keeps:

  room.gltf   a room 8 metres square and 3 high, its walls 0.3 thick and closed round it:
              a red wall at -x, a window in the wall at +x, and on the back wall a panel
              that glows (an emissive colour times KHR_materials_emissive_strength)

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
        "asset": {"version": "2.0", "generator": "fixtures/bounce/art/make.py"},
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


def paint(name, colour):
    return {"name": name, "pbrMetallicRoughness": {"baseColorFactor": colour + [1], "metallicFactor": 0,
                                                    "roughnessFactor": 0.9}}


# Inside: x and z from -4 to 4, y from 0 to 3. The walls stand outside that, 0.3 thick.
T = 0.3
PLASTER = paint("plaster", [0.75, 0.73, 0.70])
RED = paint("red", [0.80, 0.06, 0.04])
FLOOR = paint("floor", [0.55, 0.50, 0.44])
PANEL = dict(paint("panel", [0.9, 0.9, 0.9]), emissiveFactor=[1.0, 0.62, 0.30],
             extensions={"KHR_materials_emissive_strength": {"emissiveStrength": 6.0}})
write("room", [
    (FLOOR, box(-4 - T, -T, -4 - T, 4 + T, 0, 4 + T)),
    (PLASTER, box(-4 - T, 3, -4 - T, 4 + T, 3 + T, 4 + T)
     # The back wall, the near one and the wall at +x with its window (z -1 to 1, y 1 to 2.2).
     + box(-4, 0, -4 - T, 4, 3, -4) + box(-4, 0, 4, 4, 3, 4 + T)
     + box(4, 0, -4, 4 + T, 3, -1) + box(4, 0, 1, 4 + T, 3, 4)
     + box(4, 0, -1, 4 + T, 1, 1) + box(4, 2.2, -1, 4 + T, 3, 1)),
    (RED, box(-4 - T, 0, -4 - T, -4, 3, 4 + T)),
    (PANEL, box(-1.2, 1.0, -4, 1.2, 2.2, -3.95)),
])
