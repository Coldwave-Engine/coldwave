"""Writes the quarry's meshes as glTF 2.0 files, each with its buffer written into it as
base64, so a file is the whole mesh and its text is what git keeps:

  bowl.gltf   a bowl 16 units across, 16 by 16 squares falling from its rim at 4 to 0
              in the middle, with a wall on one side: concave, so a "mesh" collider
  rock.gltf   eight faces round six corners, unevenly far from the middle: a "hull"

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def write(name, colour, positions, normals, indices):
    blob = b""
    accessors, views = [], []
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
    gltf = {
        "asset": {"version": "2.0", "generator": "fixtures/quarry/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": name}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": colour, "metallicFactor": 0}}],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob),
                     "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
    }
    with open(os.path.join(HERE, name + ".gltf"), "w") as out:
        json.dump(gltf, out, indent=1)
        out.write("\n")


def unit(v):
    length = math.sqrt(sum(c * c for c in v))
    return tuple(round(c / length, 6) for c in v)


# The bowl: corners shared between squares, so it is drawn smooth; y = (x² + z²) / 32.
positions, normals, indices = [], [], []
for j in range(17):
    for i in range(17):
        x, z = i - 8, j - 8
        positions.append((float(x), (x * x + z * z) / 32, float(z)))
        normals.append(unit((-x / 16, 1, -z / 16)))
for j in range(16):
    for i in range(16):
        at = j * 17 + i
        indices += [at, at + 17, at + 18, at, at + 18, at + 1]
# A wall standing in the bowl along x = 3 from z = -4 to 4, 3 high: two faces, one each way.
for facing in (1, -1):
    first = len(positions)
    for z, y in ((-4, 0), (4, 0), (4, 3), (-4, 3)):
        positions.append((3.0, float(y), float(z)))
        normals.append((float(facing), 0.0, 0.0))
    quad = [0, 1, 2, 0, 2, 3] if facing == 1 else [0, 2, 1, 0, 3, 2]
    indices += [first + k for k in quad]
write("bowl", [0.42, 0.36, 0.30, 1], positions, normals, indices)

# The rock: six corners, each face its own three so it is drawn flat.
corners = [(0.5, 0.05, 0.1), (-0.45, -0.05, 0.0), (0.0, 0.4, -0.1), (0.05, -0.3, 0.05), (0.1, 0.0, 0.55), (-0.05, 0.1, -0.4)]
faces = [(0, 2, 4), (2, 1, 4), (1, 3, 4), (3, 0, 4), (2, 0, 5), (1, 2, 5), (3, 1, 5), (0, 3, 5)]
positions, normals, indices = [], [], []
for a, b, c in faces:
    pa, pb, pc = corners[a], corners[b], corners[c]
    u = [pb[k] - pa[k] for k in range(3)]
    v = [pc[k] - pa[k] for k in range(3)]
    n = unit((u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]))
    first = len(positions)
    positions += [pa, pb, pc]
    normals += [n, n, n]
    indices += [first, first + 1, first + 2]
write("rock", [0.55, 0.5, 0.45, 1], positions, normals, indices)
