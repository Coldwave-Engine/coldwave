"""Writes the arm, the engine's one model with a skin and clips, as a glTF 2.0 file with
its buffer written into it as base64, so the file is the whole model and its text is what
git keeps:

  arm.gltf   an upper arm and a forearm, each a box 0.3 across and 1 long, one mesh
             skinned to two joints (the shoulder at the root, the elbow 1 above it),
             and a hand, a box of its own placed under the elbow (moved by its node,
             not by the skin). Two clips: "wave" bends the elbow 60 degrees about z and
             back in 1 second (it ends where it began), "lift" turns the shoulder 45
             degrees the other way in half a second (it does not).
  floor.gltf a grey box one unit each way, its top at y = 0, that the arm stands on.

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
    return [
        ((1, 0, 0), [(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)]),
        ((-1, 0, 0), [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)]),
        ((0, 1, 0), [(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)]),
        ((0, -1, 0), [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)]),
        ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
        ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
    ]


def weights(y):
    """Which joints move a corner at height y, and how much: the shoulder below the
    elbow, the elbow above it, half each at it."""
    if y < 0.99:
        return (0, 1, 0, 0), (1.0, 0.0, 0.0, 0.0)
    if y > 1.01:
        return (0, 1, 0, 0), (0.0, 1.0, 0.0, 0.0)
    return (0, 1, 0, 0), (0.5, 0.5, 0.0, 0.0)


blob = b""
views, accessors = [], []


def add(data, kind, fmt, component, extra=None):
    """Puts numbers in the buffer, four bytes aligned, as one accessor; its index."""
    global blob
    packed = b"".join(struct.pack(fmt, *(d if isinstance(d, tuple) else (d,))) for d in data)
    while len(blob) % 4:
        blob += b"\0"
    views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(packed)})
    blob += packed
    accessor = {"bufferView": len(views) - 1, "componentType": component, "count": len(data), "type": kind}
    accessor.update(extra or {})
    accessors.append(accessor)
    return len(accessors) - 1


def primitive(faces, material, skinned):
    positions, normals, indices, joints, amounts = [], [], [], [], []
    for normal, corners in faces:
        first = len(positions)
        for corner in corners:
            positions.append(corner)
            normals.append(normal)
            joint, amount = weights(corner[1])
            joints.append(joint)
            amounts.append(amount)
        for i in range(1, len(corners) - 1):
            indices += [first, first + i, first + i + 1]
    lo = [min(p[k] for p in positions) for k in range(3)]
    hi = [max(p[k] for p in positions) for k in range(3)]
    attributes = {
        "POSITION": add(positions, "VEC3", "<3f", 5126, {"min": lo, "max": hi}),
        "NORMAL": add(normals, "VEC3", "<3f", 5126),
    }
    if skinned:
        attributes["JOINTS_0"] = add(joints, "VEC4", "<4B", 5121)
        attributes["WEIGHTS_0"] = add(amounts, "VEC4", "<4f", 5126)
    return {"attributes": attributes, "indices": add(indices, "SCALAR", "<H", 5123), "material": material}


def turn_z(degrees):
    half = math.radians(degrees) / 2
    return (0.0, 0.0, round(math.sin(half), 6), round(math.cos(half), 6))


arm = primitive(box(-0.15, 0, -0.15, 0.15, 1, 0.15) + box(-0.15, 1, -0.15, 0.15, 2, 0.15), 0, True)
hand = primitive(box(-0.2, 0, -0.2, 0.2, 0.3, 0.2), 1, False)
# The shoulder's bind is where it stands; the elbow's 1 above it.
binds = add([(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1), (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -1, 0, 1)],
            "MAT4", "<16f", 5126)
wave_times = add([0.0, 0.5, 1.0], "SCALAR", "<f", 5126, {"min": [0.0], "max": [1.0]})
wave_turns = add([turn_z(0), turn_z(60), turn_z(0)], "VEC4", "<4f", 5126)
lift_times = add([0.0, 0.5], "SCALAR", "<f", 5126, {"min": [0.0], "max": [0.5]})
lift_turns = add([turn_z(0), turn_z(-45)], "VEC4", "<4f", 5126)

gltf = {
    "asset": {"version": "2.0", "generator": "fixtures/arm/art/make.py"},
    "scene": 0,
    "scenes": [{"nodes": [0, 1]}],
    "nodes": [
        {"name": "arm", "mesh": 0, "skin": 0},
        {"name": "shoulder", "children": [2]},
        {"name": "elbow", "translation": [0, 1, 0], "children": [3]},
        {"name": "hand", "mesh": 1, "translation": [0, 1, 0]},
    ],
    "skins": [{"joints": [1, 2], "inverseBindMatrices": binds}],
    "meshes": [{"name": "arm", "primitives": [arm]}, {"name": "hand", "primitives": [hand]}],
    "materials": [
        {"name": "sleeve", "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.35, 0.08, 1], "metallicFactor": 0}},
        {"name": "glove", "pbrMetallicRoughness": {"baseColorFactor": [0.2, 0.45, 0.8, 1], "metallicFactor": 0}},
    ],
    "animations": [
        {"name": "wave", "samplers": [{"input": wave_times, "output": wave_turns}],
         "channels": [{"sampler": 0, "target": {"node": 2, "path": "rotation"}}]},
        {"name": "lift", "samplers": [{"input": lift_times, "output": lift_turns}],
         "channels": [{"sampler": 0, "target": {"node": 1, "path": "rotation"}}]},
    ],
    "accessors": accessors,
    "bufferViews": views,
    "buffers": [{"byteLength": len(blob),
                 "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
}
with open(os.path.join(HERE, "arm.gltf"), "w") as out:
    json.dump(gltf, out, indent=1)
    out.write("\n")

# floor.gltf: a box one unit each way, its top at y = 0, grey: what the arm stands on.
blob, views, accessors = b"", [], []
floor = primitive(box(-0.5, -1, -0.5, 0.5, 0, 0.5), 0, False)
gltf = {
    "asset": {"version": "2.0", "generator": "fixtures/arm/art/make.py"},
    "scene": 0,
    "scenes": [{"nodes": [0]}],
    "nodes": [{"name": "floor", "mesh": 0}],
    "meshes": [{"name": "floor", "primitives": [floor]}],
    "materials": [{"name": "stone", "pbrMetallicRoughness": {"baseColorFactor": [0.35, 0.35, 0.38, 1], "metallicFactor": 0}}],
    "accessors": accessors,
    "bufferViews": views,
    "buffers": [{"byteLength": len(blob),
                 "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
}
with open(os.path.join(HERE, "floor.gltf"), "w") as out:
    json.dump(gltf, out, indent=1)
    out.write("\n")
