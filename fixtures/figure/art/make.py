"""Writes the figure: the engine's one person, a glTF 2.0 file with its buffer written into
it as base64, so the file is the whole model and its text is what git keeps.

  figure.gltf  a person 1.86 high, facing +z, of thirteen boxes (pelvis, torso, head, an
               upper arm and a forearm with its hand on each side, a thigh, a shin and a
               foot on each side), one mesh skinned to eleven joints: hips, spine, head,
               a shoulder and an elbow each side, a hip and a knee each side. Two colours,
               a slate body and a pale head and hands, and no face: it reads from far off,
               calm and a little strange. Seven clips:
                 idle   2.4 s, breathing and a slow look about       (loops)
                 walk   1.0 s, a step of each leg, arms against them (loops)
                 run    0.66 s, longer strides, leaning in            (loops)
                 sit    0.8 s, from standing to sitting               (holds its end)
                 type   2.0 s, sitting, hands at a desk, typing       (loops)
                 carry  1.0 s, walking with both arms held out front (loops)
                 wave   1.6 s, the right arm up and waving            (loops)

The figure is the hero of Embers and the people of the office game; templates and
fixtures that use it copy this folder's figure.gltf (as they copy fixtures/kit.luau).
Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))

# The joints: name, parent, where it is under its parent at rest.
JOINTS = [
    ("hips", None, (0.0, 0.95, 0.0)),
    ("spine", "hips", (0.0, 0.12, 0.0)),
    ("head", "spine", (0.0, 0.53, 0.0)),
    ("shoulder_l", "spine", (0.22, 0.45, 0.0)),
    ("elbow_l", "shoulder_l", (0.0, -0.30, 0.0)),
    ("shoulder_r", "spine", (-0.22, 0.45, 0.0)),
    ("elbow_r", "shoulder_r", (0.0, -0.30, 0.0)),
    ("hip_l", "hips", (0.10, -0.05, 0.0)),
    ("knee_l", "hip_l", (0.0, -0.44, 0.0)),
    ("hip_r", "hips", (-0.10, -0.05, 0.0)),
    ("knee_r", "hip_r", (0.0, -0.44, 0.0)),
]
INDEX = {name: at for at, (name, _, _) in enumerate(JOINTS)}


def world(name):
    """Where a joint is at rest, in the model."""
    _, parent, at = JOINTS[INDEX[name]]
    if parent is None:
        return at
    up = world(parent)
    return tuple(a + b for a, b in zip(up, at))


SLATE = 0
PALE = 1
# The boxes: corners (x0, y0, z0, x1, y1, z1) at rest, the joint that moves it, its colour.
BOXES = [
    ((-0.16, 0.86, -0.10, 0.16, 1.06, 0.10), "hips", SLATE),
    ((-0.18, 1.08, -0.11, 0.18, 1.55, 0.11), "spine", SLATE),
    ((-0.09, 1.60, -0.10, 0.09, 1.86, 0.11), "head", PALE),
]
for side, sign in (("l", 1), ("r", -1)):
    def span(a, b):
        return (min(a * sign, b * sign), max(a * sign, b * sign))
    x0, x1 = span(0.18, 0.27)
    BOXES.append(((x0, 1.22, -0.05, x1, 1.53, 0.05), "shoulder_" + side, SLATE))
    x0, x1 = span(0.185, 0.265)
    BOXES.append(((x0, 1.00, -0.045, x1, 1.22, 0.045), "elbow_" + side, SLATE))
    BOXES.append(((x0, 0.90, -0.04, x1, 1.00, 0.05), "elbow_" + side, PALE))
    x0, x1 = span(0.03, 0.17)
    BOXES.append(((x0, 0.47, -0.07, x1, 0.92, 0.07), "hip_" + side, SLATE))
    x0, x1 = span(0.045, 0.155)
    BOXES.append(((x0, 0.06, -0.06, x1, 0.47, 0.06), "knee_" + side, SLATE))
    BOXES.append(((x0, 0.0, -0.07, x1, 0.06, 0.15), "knee_" + side, SLATE))


def faces(x0, y0, z0, x1, y1, z1):
    return [
        ((1, 0, 0), [(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)]),
        ((-1, 0, 0), [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)]),
        ((0, 1, 0), [(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)]),
        ((0, -1, 0), [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)]),
        ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
        ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
    ]


blob = b""
views, accessors = [], []


def add(data, kind, fmt, component, extra=None):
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


def r6(v):
    return round(v, 6)


primitives = []
for colour in (SLATE, PALE):
    positions, normals, joints, weights, indices = [], [], [], [], []
    for corners, joint, painted in BOXES:
        if painted != colour:
            continue
        for normal, quad in faces(*corners):
            first = len(positions)
            for corner in quad:
                positions.append(tuple(r6(c) for c in corner))
                normals.append(normal)
                joints.append((INDEX[joint], 0, 0, 0))
                weights.append((1.0, 0.0, 0.0, 0.0))
            indices += [first, first + 1, first + 2, first, first + 2, first + 3]
    lo = [min(p[k] for p in positions) for k in range(3)]
    hi = [max(p[k] for p in positions) for k in range(3)]
    primitives.append({
        "attributes": {
            "POSITION": add(positions, "VEC3", "<3f", 5126, {"min": lo, "max": hi}),
            "NORMAL": add(normals, "VEC3", "<3f", 5126),
            "JOINTS_0": add(joints, "VEC4", "<4B", 5121),
            "WEIGHTS_0": add(weights, "VEC4", "<4f", 5126),
        },
        "indices": add(indices, "SCALAR", "<H", 5123),
        "material": colour,
    })


def binds():
    out = []
    for name, _, _ in JOINTS:
        x, y, z = world(name)
        out.append((1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, r6(-x), r6(-y), r6(-z), 1))
    return out


def turn(axis, degrees):
    half = math.radians(degrees) / 2
    s = math.sin(half)
    return (axis[0] * s, axis[1] * s, axis[2] * s, math.cos(half))


def mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz)


X, Y, Z = (1, 0, 0), (0, 1, 0), (0, 0, 1)


def pitch(degrees):
    return turn(X, degrees)


def clip(name, seconds, keys, pose):
    """A clip of `keys` + 1 keys from 0 to `seconds`: `pose(u)` (u from 0 to 1) gives each
    joint's turn, and the hips' place when it moves them."""
    times = [r6(seconds * i / keys) for i in range(keys + 1)]
    samples = [pose(i / keys) for i in range(keys + 1)]
    samplers, channels = [], []
    stamps = add(times, "SCALAR", "<f", 5126, {"min": [times[0]], "max": [times[-1]]})
    for joint in [name for name, _, _ in JOINTS]:
        if joint not in samples[0]:
            continue
        turns = [tuple(r6(c) for c in sample[joint]) for sample in samples]
        samplers.append({"input": stamps, "output": add(turns, "VEC4", "<4f", 5126)})
        channels.append({"sampler": len(samplers) - 1, "target": {"node": INDEX[joint], "path": "rotation"}})
    if "at" in samples[0]:
        places = [tuple(r6(c) for c in sample["at"]) for sample in samples]
        samplers.append({"input": stamps, "output": add(places, "VEC3", "<3f", 5126)})
        channels.append({"sampler": len(samplers) - 1, "target": {"node": INDEX["hips"], "path": "translation"}})
    return {"name": name, "samplers": samplers, "channels": channels}


REST = (0.0, 0.95, 0.0)
NONE = (0.0, 0.0, 0.0, 1.0)


def standing(**turns):
    pose = {name: NONE for name, _, _ in JOINTS}
    pose.update(turns)
    return pose


def idle(u):
    a = 2 * math.pi * u
    return standing(
        spine=pitch(1.5 * math.sin(a)),
        head=mul(turn(Y, 6 * math.sin(a)), pitch(2 * math.sin(2 * a))),
        shoulder_l=turn(Z, 4 + math.sin(a)), shoulder_r=turn(Z, -4 - math.sin(a)),
        elbow_l=pitch(-6), elbow_r=pitch(-6),
        at=(0.0, 0.95 + 0.006 * math.sin(2 * a), 0.0),
    )


def gait(u, stride, knee, elbow, lean, bob, arms=True):
    a = 2 * math.pi * u
    swing = math.sin(a)
    pose = standing(
        spine=pitch(lean),
        head=pitch(-lean * 0.5),
        hip_l=pitch(-stride * swing), hip_r=pitch(stride * swing),
        knee_l=pitch(4 + knee * max(0.0, math.sin(a - 1.2))),
        knee_r=pitch(4 + knee * max(0.0, math.sin(a - 1.2 + math.pi))),
        at=(0.0, 0.95 - bob + bob * math.cos(2 * a), 0.0),
    )
    if arms:
        pose.update(
            shoulder_l=mul(turn(Z, 4), pitch(0.7 * stride * swing)),
            shoulder_r=mul(turn(Z, -4), pitch(-0.7 * stride * swing)),
            elbow_l=pitch(-elbow), elbow_r=pitch(-elbow),
        )
    return pose


def walk(u):
    return gait(u, 24, 34, 12, 3, 0.02)


def run(u):
    return gait(u, 40, 80, 85, 12, 0.05)


def seated(u=0.0):
    return standing(
        spine=pitch(4), head=pitch(6),
        hip_l=pitch(-88), hip_r=pitch(-88), knee_l=pitch(88), knee_r=pitch(88),
        shoulder_l=turn(Z, 4), shoulder_r=turn(Z, -4),
        elbow_l=pitch(-10), elbow_r=pitch(-10),
        at=(0.0, 0.50, -0.05),
    )


def sit(u):
    # Eased from standing to seated: each turn mixed by the same amount.
    e = u * u * (3 - 2 * u)
    up, down = standing(at=REST), seated()
    pose = {}
    for name in down:
        if name == "at":
            pose[name] = tuple(a + (b - a) * e for a, b in zip(up[name], down[name]))
        else:
            mixed = tuple(a + (b - a) * e for a, b in zip(up[name], down[name]))
            length = math.sqrt(sum(c * c for c in mixed))
            pose[name] = tuple(c / length for c in mixed)
    return pose


def type_(u):
    a = 2 * math.pi * u
    pose = seated()
    pose.update(
        head=pitch(14),
        shoulder_l=mul(turn(Z, 6), pitch(-28)), shoulder_r=mul(turn(Z, -6), pitch(-28)),
        elbow_l=pitch(-62 + 3 * math.sin(4 * a)), elbow_r=pitch(-62 + 3 * math.sin(4 * a + 2.1)),
    )
    return pose


def carry(u):
    pose = gait(u, 20, 30, 0, 2, 0.02, arms=False)
    pose.update(
        shoulder_l=mul(turn(Z, 2), pitch(-38)), shoulder_r=mul(turn(Z, -2), pitch(-38)),
        elbow_l=pitch(-55), elbow_r=pitch(-55),
    )
    return pose


def wave(u):
    a = 2 * math.pi * u
    return standing(
        head=turn(Y, -8),
        shoulder_r=turn(Z, -150),
        elbow_r=turn(Z, 25 * math.sin(2 * a)),
        shoulder_l=turn(Z, 4), elbow_l=pitch(-6),
        at=REST,
    )


clips = [
    clip("idle", 2.4, 24, idle),
    clip("walk", 1.0, 16, walk),
    clip("run", 0.66, 12, run),
    clip("sit", 0.8, 8, sit),
    clip("type", 2.0, 24, type_),
    clip("carry", 1.0, 16, carry),
    clip("wave", 1.6, 16, wave),
]

nodes = [{"name": "figure", "mesh": 0, "skin": 0}]
for name, parent, at in JOINTS:
    node = {"name": name, "translation": list(at)}
    children = [INDEX[child] + 1 for child, up, _ in JOINTS if up == name]
    if children:
        node["children"] = children
    nodes.append(node)
# Joints are nodes 1 to 11; the clips name them by their place among the joints, so each
# target is moved past the mesh's node.
for animation in clips:
    for channel in animation["channels"]:
        channel["target"]["node"] += 1

gltf = {
    "asset": {"version": "2.0", "generator": "fixtures/figure/art/make.py"},
    "scene": 0,
    "scenes": [{"nodes": [0, 1]}],
    "nodes": nodes,
    "skins": [{"joints": list(range(1, len(JOINTS) + 1)), "inverseBindMatrices": add(binds(), "MAT4", "<16f", 5126)}],
    "meshes": [{"name": "figure", "primitives": primitives}],
    "materials": [
        {"name": "slate", "pbrMetallicRoughness": {"baseColorFactor": [0.22, 0.25, 0.29, 1], "metallicFactor": 0, "roughnessFactor": 0.85}},
        {"name": "pale", "pbrMetallicRoughness": {"baseColorFactor": [0.72, 0.70, 0.66, 1], "metallicFactor": 0, "roughnessFactor": 0.7}},
    ],
    "animations": clips,
    "accessors": accessors,
    "bufferViews": views,
    "buffers": [{"byteLength": len(blob),
                 "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
}
with open(os.path.join(HERE, "figure.gltf"), "w") as out:
    json.dump(gltf, out, indent=1)
    out.write("\n")
