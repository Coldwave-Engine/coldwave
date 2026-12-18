"""Writes the crowd's figure: a synthetic person the size of a bought one (a Quaternius
character), for measuring posing, not for looking at. A glTF 2.0 binary file.

  figure.glb  a person 1.9 high in a T pose, facing +z, of thirteen meshes (a head, a
              torso, a pelvis, and an upper arm, a forearm, a hand, a thigh and a shin
              each side), each a smooth spheroid of 2,304 triangles (29,952 in all) in
              one of six materials, all skinned to one skin of sixty-five joints (a spine,
              a neck and a head with a jaw and eyes, a clavicle, twist joints and fifteen
              finger joints each arm, a twist joint, a foot and a toe each leg). Each corner
              is moved by its four nearest joints. Two clips that turn every joint:
                walk  1.0 s (loops)
                idle  2.0 s (loops)

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))

# The joints: name, parent, where it is in the model at rest.
JOINTS = [
    ("root", None, (0.0, 0.0, 0.0)),
    ("hips", "root", (0.0, 1.0, 0.0)),
    ("spine1", "hips", (0.0, 1.1, 0.0)),
    ("spine2", "spine1", (0.0, 1.25, 0.0)),
    ("spine3", "spine2", (0.0, 1.4, 0.0)),
    ("neck", "spine3", (0.0, 1.55, 0.0)),
    ("head", "neck", (0.0, 1.65, 0.0)),
    ("head_end", "head", (0.0, 1.9, 0.0)),
    ("jaw", "head", (0.0, 1.62, 0.05)),
    ("eye_l", "head", (0.03, 1.72, 0.08)),
    ("eye_r", "head", (-0.03, 1.72, 0.08)),
]
for side, s in (("l", 1.0), ("r", -1.0)):
    JOINTS += [
        ("clavicle_" + side, "spine3", (s * 0.05, 1.48, 0.0)),
        ("shoulder_" + side, "clavicle_" + side, (s * 0.18, 1.47, 0.0)),
        ("arm_twist_" + side, "shoulder_" + side, (s * 0.30, 1.47, 0.0)),
        ("elbow_" + side, "arm_twist_" + side, (s * 0.45, 1.47, 0.0)),
        ("wrist_twist_" + side, "elbow_" + side, (s * 0.58, 1.47, 0.0)),
        ("hand_" + side, "wrist_twist_" + side, (s * 0.70, 1.47, 0.0)),
    ]
    for finger in range(5):
        parent = "hand_" + side
        for knuckle in range(3):
            name = "finger%d_%d_%s" % (finger, knuckle, side)
            JOINTS.append((name, parent, (s * (0.75 + 0.03 * knuckle), 1.47, -0.04 + 0.02 * finger)))
            parent = name
for side, s in (("l", 1.0), ("r", -1.0)):
    JOINTS += [
        ("thigh_" + side, "hips", (s * 0.1, 0.95, 0.0)),
        ("thigh_twist_" + side, "thigh_" + side, (s * 0.1, 0.75, 0.0)),
        ("knee_" + side, "thigh_twist_" + side, (s * 0.1, 0.52, 0.0)),
        ("foot_" + side, "knee_" + side, (s * 0.1, 0.08, 0.0)),
        ("toe_" + side, "foot_" + side, (s * 0.1, 0.02, 0.1)),
        ("toe_end_" + side, "toe_" + side, (s * 0.1, 0.02, 0.16)),
    ]
assert len(JOINTS) == 65, len(JOINTS)
INDEX = {name: at for at, (name, _, _) in enumerate(JOINTS)}
AT = {name: at for name, _, at in JOINTS}

MATERIALS = [
    ("skin", (0.80, 0.62, 0.50)),
    ("shirt", (0.25, 0.40, 0.62)),
    ("trousers", (0.22, 0.22, 0.26)),
    ("boots", (0.30, 0.20, 0.12)),
    ("gloves", (0.55, 0.50, 0.30)),
    ("hair", (0.15, 0.10, 0.07)),
]
MATERIAL = {name: at for at, (name, _) in enumerate(MATERIALS)}

# The meshes: name, the two points it spans, its radius, its material.
MESHES = [
    ("head", (0.0, 1.58, 0.0), (0.0, 1.90, 0.0), 0.11, "hair"),
    ("torso", (0.0, 1.08, 0.0), (0.0, 1.56, 0.0), 0.17, "shirt"),
    ("pelvis", (0.0, 0.88, 0.0), (0.0, 1.10, 0.0), 0.16, "trousers"),
]
for side, s in (("l", 1.0), ("r", -1.0)):
    MESHES += [
        ("upper_arm_" + side, (s * 0.16, 1.47, 0.0), (s * 0.46, 1.47, 0.0), 0.055, "shirt"),
        ("forearm_" + side, (s * 0.44, 1.47, 0.0), (s * 0.70, 1.47, 0.0), 0.045, "skin"),
        ("hand_" + side, (s * 0.68, 1.47, 0.0), (s * 0.86, 1.47, 0.0), 0.05, "gloves"),
        ("thigh_" + side, (s * 0.1, 0.52, 0.0), (s * 0.1, 0.97, 0.0), 0.08, "trousers"),
        ("shin_" + side, (s * 0.1, 0.0, 0.0), (s * 0.1, 0.54, 0.0), 0.065, "boots"),
    ]
assert len(MESHES) == 13

AROUND, ALONG = 32, 36


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def add3(a, b):
    return tuple(x + y for x, y in zip(a, b))


def scale(a, k):
    return tuple(x * k for x in a)


def unit(a):
    long = math.sqrt(sum(x * x for x in a))
    return scale(a, 1.0 / long) if long > 0 else a


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def spheroid(a, b, radius):
    """Corners, normals and triangles of a spheroid from a to b, `radius` round."""
    middle = scale(add3(a, b), 0.5)
    axis = sub(b, a)
    half = math.sqrt(sum(x * x for x in axis)) / 2
    axis = unit(axis)
    side = unit(cross(axis, (0.0, 0.0, 1.0) if abs(axis[2]) < 0.9 else (1.0, 0.0, 0.0)))
    other = cross(axis, side)
    corners, normals, triangles = [], [], []
    for j in range(ALONG + 1):
        theta = math.pi * j / ALONG
        for i in range(AROUND + 1):
            phi = 2 * math.pi * i / AROUND
            radial = add3(scale(side, math.cos(phi)), scale(other, math.sin(phi)))
            p = add3(middle, add3(scale(axis, -half * math.cos(theta)), scale(radial, radius * math.sin(theta))))
            n = unit(add3(scale(axis, -math.cos(theta) / half), scale(radial, math.sin(theta) / radius)))
            corners.append(p)
            normals.append(n)
    for j in range(ALONG):
        for i in range(AROUND):
            a0 = j * (AROUND + 1) + i
            a1, b0 = a0 + 1, a0 + AROUND + 1
            b1 = b0 + 1
            triangles += [a0, b0, a1, a1, b0, b1]
    return corners, normals, triangles


def weights(p):
    """The four joints nearest p and how much each moves it, as bytes that add to 255."""
    near = sorted(range(len(JOINTS)), key=lambda at: (sum(x * x for x in sub(p, JOINTS[at][2])), at))[:4]
    raw = [1.0 / (sum(x * x for x in sub(p, JOINTS[at][2])) + 1e-4) for at in near]
    total = sum(raw)
    bytes_ = [int(math.floor(255 * w / total)) for w in raw]
    bytes_[0] += 255 - sum(bytes_)
    return near, bytes_


blob = bytearray()
views, accessors = [], []


def put(data, target=None):
    while len(blob) % 4:
        blob.append(0)
    view = {"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)}
    if target:
        view["target"] = target
    blob.extend(data)
    views.append(view)
    return len(views) - 1


def accessor(data, kind, component, count, extra=None):
    found = {"bufferView": put(data), "componentType": component, "count": count, "type": kind}
    found.update(extra or {})
    accessors.append(found)
    return len(accessors) - 1


meshes = []
for name, a, b, radius, material in MESHES:
    corners, normals, triangles = spheroid(a, b, radius)
    low = [min(p[k] for p in corners) for k in range(3)]
    high = [max(p[k] for p in corners) for k in range(3)]
    joints, amounts = bytearray(), bytearray()
    for p in corners:
        near, bytes_ = weights(p)
        joints += bytes(near)
        amounts += bytes(bytes_)
    attributes = {
        "POSITION": accessor(b"".join(struct.pack("<3f", *p) for p in corners), "VEC3", 5126, len(corners), {"min": low, "max": high}),
        "NORMAL": accessor(b"".join(struct.pack("<3f", *n) for n in normals), "VEC3", 5126, len(corners)),
        "JOINTS_0": accessor(bytes(joints), "VEC4", 5121, len(corners)),
        "WEIGHTS_0": accessor(bytes(amounts), "VEC4", 5121, len(corners), {"normalized": True}),
    }
    indices = accessor(struct.pack("<%dH" % len(triangles), *triangles), "SCALAR", 5123, len(triangles))
    meshes.append({"name": name, "primitives": [{"attributes": attributes, "indices": indices, "material": MATERIAL[material]}]})


def turn(axis, angle):
    s = math.sin(angle / 2)
    return (axis[0] * s, axis[1] * s, axis[2] * s, math.cos(angle / 2))


def clip(name, seconds, keys, swing):
    stamps = [seconds * k / keys for k in range(keys + 1)]
    times = accessor(struct.pack("<%df" % len(stamps), *stamps), "SCALAR", 5126, len(stamps), {"min": [0.0], "max": [seconds]})
    samplers, channels = [], []
    for at, (joint, parent, _) in enumerate(JOINTS):
        if parent is None:
            continue
        axis = unit(((at * 7) % 5 - 2.0, 1.0 + (at % 3), (at * 3) % 4 - 1.5))
        amplitude = swing * (1.5 if ("arm" in joint or "thigh" in joint or "knee" in joint or "elbow" in joint) else 0.4)
        phase = at * 0.7
        turns = []
        for k in range(keys + 1):
            angle = amplitude * math.sin(2 * math.pi * k / keys + phase)
            turns.append(turn(axis, angle))
        output = accessor(b"".join(struct.pack("<4f", *q) for q in turns), "VEC4", 5126, len(turns))
        samplers.append({"input": times, "output": output})
        channels.append({"sampler": len(samplers) - 1, "target": {"node": at, "path": "rotation"}})
    return {"name": name, "samplers": samplers, "channels": channels}


nodes = []
for name, parent, at in JOINTS:
    above = AT[parent] if parent else (0.0, 0.0, 0.0)
    node = {"name": name, "translation": list(sub(at, above))}
    children = [INDEX[child] for child, up, _ in JOINTS if up == name]
    if children:
        node["children"] = children
    nodes.append(node)
for at, (name, *_rest) in enumerate(MESHES):
    nodes.append({"name": name + "_mesh", "mesh": at, "skin": 0})

binds = b"".join(
    struct.pack("<16f", 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, -p[0], -p[1], -p[2], 1) for _, _, p in JOINTS
)
skin = {"joints": list(range(len(JOINTS))), "skeleton": 0, "inverseBindMatrices": accessor(binds, "MAT4", 5126, len(JOINTS))}
animations = [clip("walk", 1.0, 24, 0.35), clip("idle", 2.0, 24, 0.12)]

while len(blob) % 4:
    blob.append(0)
document = {
    "asset": {"version": "2.0", "generator": "fixtures/crowd/art/make.py"},
    "scene": 0,
    "scenes": [{"nodes": [0] + list(range(len(JOINTS), len(JOINTS) + len(MESHES)))}],
    "nodes": nodes,
    "meshes": meshes,
    "skins": [skin],
    "materials": [
        {"name": name, "pbrMetallicRoughness": {"baseColorFactor": [*colour, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.8}}
        for name, colour in MATERIALS
    ],
    "animations": animations,
    "accessors": accessors,
    "bufferViews": views,
    "buffers": [{"byteLength": len(blob)}],
}
text = json.dumps(document, separators=(",", ":")).encode()
while len(text) % 4:
    text += b" "
glb = struct.pack("<3I", 0x46546C67, 2, 12 + 8 + len(text) + 8 + len(blob))
glb += struct.pack("<2I", len(text), 0x4E4F534A) + text
glb += struct.pack("<2I", len(blob), 0x004E4942) + bytes(blob)
with open(os.path.join(HERE, "figure.glb"), "wb") as out:
    out.write(glb)
print("figure.glb: %d bytes, %d triangles" % (len(glb), sum(2 * AROUND * ALONG for _ in MESHES)))
