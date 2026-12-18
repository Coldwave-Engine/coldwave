"""Writes the mirror fixture's room as a glTF 2.0 file with its buffer inside it as base64,
so the file is the whole mesh and its text is what git keeps:

  room.gltf   a room 10 metres square and 3 high, closed round it: plaster walls and
              ceiling, a dark polished floor (the material `glass`, roughness 0.05, which
              the game's `[render] mirror` names), and three boxes standing on the floor
              that glow red, green and blue (an emissive colour times
              KHR_materials_emissive_strength); and under the floor, out of sight, a strip
              that glows white, which the mirror must not show

Run it from anywhere: python3 make.py. The same script writes the same bytes.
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
        "asset": {"version": "2.0", "generator": "fixtures/mirror/art/make.py"},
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


def paint(name, colour, metal=0.0, rough=0.9):
    return {"name": name, "pbrMetallicRoughness": {"baseColorFactor": colour + [1], "metallicFactor": metal,
                                                    "roughnessFactor": rough}}


def glow(name, colour, strength):
    return dict(paint(name, [0.05, 0.05, 0.05]), emissiveFactor=colour,
                extensions={"KHR_materials_emissive_strength": {"emissiveStrength": strength}})


# Inside: x and z from -5 to 5, y from 0 to 3. The walls stand outside that, 0.3 thick.
T = 0.3
write("room", [
    (paint("glass", [0.22, 0.24, 0.28], metal=0.8, rough=0.05), box(-5 - T, -T, -5 - T, 5 + T, 0, 5 + T)),
    (paint("plaster", [0.70, 0.68, 0.64]), box(-5 - T, 3, -5 - T, 5 + T, 3 + T, 5 + T)
     + box(-5, 0, -5 - T, 5, 3, -5) + box(-5, 0, 5, 5, 3, 5 + T)
     + box(-5 - T, 0, -5 - T, -5, 3, 5 + T) + box(5, 0, -5 - T, 5 + T, 3, 5 + T)),
    (glow("red", [1.0, 0.12, 0.08], 0.9), box(-3.2, 0, -3.0, -2.2, 1.8, -2.4)),
    (glow("green", [0.15, 1.0, 0.25], 0.9), box(-0.5, 0, -3.6, 0.5, 1.2, -3.0)),
    (glow("blue", [0.2, 0.35, 1.0], 0.9), box(2.0, 0, -2.6, 2.6, 2.4, -2.0)),
    # Under the floor's top, out of sight: what the mirror's plane cuts away.
    (glow("under", [1.0, 1.0, 1.0], 8.0), box(-4, -0.2, -1, 4, -0.02, 1)),
])
