"""Writes the feet fixture's art: two walkers whose clips plant their feet exactly, and the
slopes they cross. Every file is text or integers, so the same script writes the same bytes.
Run it from anywhere: python3 make.py.

  strider.gltf  a person 1.8 high facing +z, boxes on fourteen joints (hips, spine, head,
                an arm of two each side, a thigh, a shin and a foot each side). Clips:
                  idle  2.0 s, standing and breathing                      (loops)
                  walk  a round of both legs at WALK m/s, feet still on the ground for
                        62% of it                                           (loops)
                  run   the same at RUN m/s, 38% on the ground, a flight between
  hound.gltf    a dog 0.6 high facing +z: hips at the back, a chest at the front, a
                head, and four legs of thigh, shin and foot. Clips:
                  stand 2.0 s                                                (loops)
                  amble at HOUND_WALK m/s, each foot in turn (back left, front left,
                        back right, front right), 70% on the ground
                  trot  at HOUND_TROT m/s, diagonal pairs, 45% on the ground
  slopes.png    the heights of slopes.ground.toml: 48 metres each way, flat, up a 14 degree
                ramp, across a top, down an 18 degree one, then over low waves.

Each clip's feet are worked out first, as a planted foot slides back under a body going at
the clip's own speed, and the legs bent to them by two-bone reach in the plane of the leg,
so a clip played at its speed has no slide of its own: what slides is a blend's mix, a
speed it was not made for and a slope.
"""

import base64
import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def r6(v):
    return round(v, 6)


def turn_x(degrees):
    half = math.radians(degrees) / 2
    return (math.sin(half), 0.0, 0.0, math.cos(half))


def turn_z(degrees):
    half = math.radians(degrees) / 2
    return (0.0, 0.0, math.sin(half), math.cos(half))


NONE = (0.0, 0.0, 0.0, 1.0)


def mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz)


def reach(hip, ankle, upper, lower, forward):
    """The thigh's and the shin's turns about x (degrees) that put the ankle at `ankle`
    (y, z) from a hip at `hip`, the knee ahead (`forward`) or behind, and the foot's turn
    that keeps it level. A leg points down at rest; a turn about x by a swings it to -z by
    sin(a), so an angle `a` from straight down toward +z is a turn of -a."""
    dy, dz = ankle[0] - hip[0], ankle[1] - hip[1]
    d = min(math.hypot(dy, dz), (upper + lower) * 0.9999)
    line = math.atan2(dz, -dy)
    at_hip = math.acos(max(-1.0, min(1.0, (upper * upper + d * d - lower * lower) / (2 * upper * d))))
    at_knee = math.acos(max(-1.0, min(1.0, (lower * lower + d * d - upper * upper) / (2 * lower * d))))
    side = 1 if forward else -1
    thigh = line + side * at_hip
    shin = line - side * at_knee
    return -math.degrees(thigh), -math.degrees(shin - thigh), math.degrees(shin)


def foot_path(u, duty, length, ankle, lift):
    """Where a foot is (y, z from under its hip) at part u of a round: on the ground and
    sliding back from +length/2 to -length/2 for `duty` of it, then swung forward."""
    if u < duty:
        return ankle, length / 2 - length * u / duty
    s = (u - duty) / (1 - duty)
    return ankle + lift * math.sin(math.pi * s), -length / 2 + length * (1 - math.cos(math.pi * s)) / 2


class Model:
    def __init__(self, joints, boxes, colours):
        self.joints = joints
        self.index = {name: at for at, (name, _, _) in enumerate(joints)}
        self.boxes = boxes
        self.colours = colours

    def world(self, name):
        _, parent, at = self.joints[self.index[name]]
        if parent is None:
            return at
        return tuple(a + b for a, b in zip(self.world(parent), at))


def faces(x0, y0, z0, x1, y1, z1):
    return [
        ((1, 0, 0), [(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)]),
        ((-1, 0, 0), [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)]),
        ((0, 1, 0), [(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)]),
        ((0, -1, 0), [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)]),
        ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
        ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
    ]


def write(path, model, clips, generator):
    blob = bytearray()
    views, accessors = [], []

    def add(data, kind, fmt, component, extra=None):
        packed = b"".join(struct.pack(fmt, *(d if isinstance(d, tuple) else (d,))) for d in data)
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(packed)})
        blob.extend(packed)
        accessor = {"bufferView": len(views) - 1, "componentType": component, "count": len(data), "type": kind}
        accessor.update(extra or {})
        accessors.append(accessor)
        return len(accessors) - 1

    primitives = []
    for colour in range(len(model.colours)):
        positions, normals, joints, weights, indices = [], [], [], [], []
        for corners, joint, painted in model.boxes:
            if painted != colour:
                continue
            for normal, quad in faces(*corners):
                first = len(positions)
                for corner in quad:
                    positions.append(tuple(r6(c) for c in corner))
                    normals.append(normal)
                    joints.append((model.index[joint], 0, 0, 0))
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
    binds = []
    for name, _, _ in model.joints:
        x, y, z = model.world(name)
        binds.append((1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, r6(-x), r6(-y), r6(-z), 1))
    root = model.joints[0][0]
    animations = []
    for name, seconds, keys, pose in clips:
        times = [r6(seconds * i / keys) for i in range(keys + 1)]
        samples = [pose(i / keys) for i in range(keys + 1)]
        stamps = add(times, "SCALAR", "<f", 5126, {"min": [times[0]], "max": [times[-1]]})
        samplers, channels = [], []
        for joint, _, _ in model.joints:
            turns = [tuple(r6(c) for c in sample.get(joint, NONE)) for sample in samples]
            samplers.append({"input": stamps, "output": add(turns, "VEC4", "<4f", 5126)})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": model.index[joint] + 1, "path": "rotation"}})
        places = [tuple(r6(c) for c in sample["at"]) for sample in samples]
        samplers.append({"input": stamps, "output": add(places, "VEC3", "<3f", 5126)})
        channels.append({"sampler": len(samplers) - 1, "target": {"node": model.index[root] + 1, "path": "translation"}})
        animations.append({"name": name, "samplers": samplers, "channels": channels})
    nodes = [{"name": os.path.basename(path).split(".")[0], "mesh": 0, "skin": 0}]
    for name, parent, at in model.joints:
        node = {"name": name, "translation": [r6(c) for c in at]}
        children = [model.index[child] + 1 for child, up, _ in model.joints if up == name]
        if children:
            node["children"] = children
        nodes.append(node)
    gltf = {
        "asset": {"version": "2.0", "generator": generator},
        "scene": 0,
        "scenes": [{"nodes": [0, 1]}],
        "nodes": nodes,
        "skins": [{"joints": list(range(1, len(model.joints) + 1)),
                   "inverseBindMatrices": add(binds, "MAT4", "<16f", 5126)}],
        "meshes": [{"name": "body", "primitives": primitives}],
        "materials": [
            {"name": name, "pbrMetallicRoughness": {"baseColorFactor": list(rgb) + [1], "metallicFactor": 0,
                                                    "roughnessFactor": 0.8}}
            for name, rgb in model.colours
        ],
        "animations": animations,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob),
                     "uri": "data:application/octet-stream;base64," + base64.b64encode(bytes(blob)).decode()}],
    }
    with open(os.path.join(HERE, path), "w") as out:
        json.dump(gltf, out, indent=1)
        out.write("\n")


# The strider: hips 0.98 up, legs of 0.46 and 0.45, the ankle 0.02 over the floor at rest.
THIGH, SHIN, ANKLE = 0.46, 0.45, 0.02
HIP = (0.10, -0.05)
STRIDER = Model(
    [
        ("hips", None, (0.0, 0.98, 0.0)),
        ("spine", "hips", (0.0, 0.10, 0.0)),
        ("head", "spine", (0.0, 0.52, 0.0)),
        ("arm_l", "spine", (0.22, 0.44, 0.0)),
        ("forearm_l", "arm_l", (0.0, -0.30, 0.0)),
        ("arm_r", "spine", (-0.22, 0.44, 0.0)),
        ("forearm_r", "arm_r", (0.0, -0.30, 0.0)),
        ("thigh_l", "hips", (HIP[0], HIP[1], 0.0)),
        ("shin_l", "thigh_l", (0.0, -THIGH, 0.0)),
        ("foot_l", "shin_l", (0.0, -SHIN, 0.0)),
        ("thigh_r", "hips", (-HIP[0], HIP[1], 0.0)),
        ("shin_r", "thigh_r", (0.0, -THIGH, 0.0)),
        ("foot_r", "shin_r", (0.0, -SHIN, 0.0)),
    ],
    [],
    [("slate", (0.24, 0.30, 0.38)), ("pale", (0.80, 0.74, 0.62)), ("rust", (0.70, 0.30, 0.18))],
)
STRIDER.boxes += [
    ((-0.16, 0.90, -0.10, 0.16, 1.10, 0.10), "hips", 0),
    ((-0.18, 1.10, -0.11, 0.18, 1.56, 0.11), "spine", 0),
    ((-0.09, 1.60, -0.10, 0.09, 1.84, 0.11), "head", 1),
]
for side, sign in (("l", 1), ("r", -1)):
    def span(a, b):
        return (min(a * sign, b * sign), max(a * sign, b * sign))
    x0, x1 = span(0.18, 0.26)
    STRIDER.boxes.append(((x0, 1.24, -0.05, x1, 1.54, 0.05), "arm_" + side, 0))
    STRIDER.boxes.append(((x0, 0.98, -0.045, x1, 1.24, 0.045), "forearm_" + side, 1))
    x0, x1 = span(0.04, 0.16)
    STRIDER.boxes.append(((x0, 0.49, -0.07, x1, 0.93, 0.07), "thigh_" + side, 0))
    STRIDER.boxes.append(((x0 + 0.01, 0.07, -0.06, x1 - 0.01, 0.48, 0.06), "shin_" + side, 0))
    # The foot is the rust box: what the eye follows on the ground.
    STRIDER.boxes.append(((x0, 0.0, -0.07, x1, 0.07, 0.17), "foot_" + side, 2))

WALK, RUN = 1.4, 4.0


def strider_gait(speed, duty, length, height, lift, lean, arms):
    seconds = length / (duty * speed)

    def pose(u):
        out = {"spine": turn_x(lean), "head": turn_x(-lean)}
        bob = 0.015 * math.cos(4 * math.pi * u)
        hips = height + bob
        for side, phase in (("l", 0.0), ("r", 0.5)):
            y, z = foot_path((u + phase) % 1.0, duty, length, ANKLE, lift)
            thigh, shin, foot = reach((hips + HIP[1], 0.0), (y, z), THIGH, SHIN, True)
            out["thigh_" + side], out["shin_" + side], out["foot_" + side] = turn_x(thigh), turn_x(shin), turn_x(foot)
            swing = math.sin(2 * math.pi * (u + phase))
            sign = 1 if side == "l" else -1
            out["arm_" + side] = mul(turn_z(3 * sign), turn_x(-arms * swing))
            out["forearm_" + side] = turn_x(-12 - arms * 0.4)
        out["at"] = (0.0, hips, 0.0)
        return out

    return seconds, pose


def strider_idle(u):
    a = 2 * math.pi * u
    hips = 0.96 + 0.004 * math.sin(2 * a)
    out = {"spine": turn_x(1.0 * math.sin(a)), "head": turn_x(1.5 * math.sin(a))}
    for side, sign in (("l", 1), ("r", -1)):
        thigh, shin, foot = reach((hips + HIP[1], 0.0), (ANKLE, 0.0), THIGH, SHIN, True)
        out["thigh_" + side], out["shin_" + side], out["foot_" + side] = turn_x(thigh), turn_x(shin), turn_x(foot)
        out["arm_" + side] = turn_z(4 * sign)
        out["forearm_" + side] = turn_x(-8)
    out["at"] = (0.0, hips, 0.0)
    return out


walk_seconds, walk = strider_gait(WALK, 0.62, 0.62, 0.895, 0.09, 3, 18)
run_seconds, run = strider_gait(RUN, 0.38, 0.80, 0.855, 0.20, 10, 40)
write("strider.gltf", STRIDER, [
    ("idle", 2.0, 24, strider_idle),
    ("walk", r6(walk_seconds), 32, walk),
    ("run", r6(run_seconds), 32, run),
], "fixtures/feet/art/make.py")

# The hound: a body from hips (back) to chest (front), legs of 0.25 and 0.24.
UPPER, LOWER, PAW = 0.25, 0.24, 0.02
BACK, FRONT = (0.12, -0.03, 0.0), (0.12, -0.06, 0.0)
HOUND = Model(
    [
        ("hips", None, (0.0, 0.54, -0.30)),
        ("chest", "hips", (0.0, 0.03, 0.58)),
        ("head", "chest", (0.0, 0.10, 0.12)),
        ("thigh_bl", "hips", BACK),
        ("shin_bl", "thigh_bl", (0.0, -UPPER, 0.0)),
        ("foot_bl", "shin_bl", (0.0, -LOWER, 0.0)),
        ("thigh_br", "hips", (-BACK[0], BACK[1], 0.0)),
        ("shin_br", "thigh_br", (0.0, -UPPER, 0.0)),
        ("foot_br", "shin_br", (0.0, -LOWER, 0.0)),
        ("thigh_fl", "chest", FRONT),
        ("shin_fl", "thigh_fl", (0.0, -UPPER, 0.0)),
        ("foot_fl", "shin_fl", (0.0, -LOWER, 0.0)),
        ("thigh_fr", "chest", (-FRONT[0], FRONT[1], 0.0)),
        ("shin_fr", "thigh_fr", (0.0, -UPPER, 0.0)),
        ("foot_fr", "shin_fr", (0.0, -LOWER, 0.0)),
    ],
    [
        ((-0.15, 0.44, -0.42, 0.15, 0.66, -0.05), "hips", 0),
        ((-0.16, 0.44, -0.05, 0.16, 0.70, 0.36), "chest", 0),
        ((-0.09, 0.58, 0.30, 0.09, 0.78, 0.56), "head", 1),
    ],
    [("ochre", (0.62, 0.46, 0.26)), ("cream", (0.86, 0.80, 0.68)), ("rust", (0.70, 0.30, 0.18))],
)
for leg, x, top, base in (("bl", 0.12, 0.51, -0.30), ("br", -0.12, 0.51, -0.30), ("fl", 0.12, 0.51, 0.28),
                          ("fr", -0.12, 0.51, 0.28)):
    x0, x1 = min(x - 0.05, x + 0.05), max(x - 0.05, x + 0.05)
    HOUND.boxes.append(((x0, top - UPPER, base - 0.05, x1, top, base + 0.05), "thigh_" + leg, 0))
    HOUND.boxes.append(((x0 + 0.01, PAW + 0.03, base - 0.04, x1 - 0.01, top - UPPER, base + 0.04), "shin_" + leg, 1))
    HOUND.boxes.append(((x0, 0.0, base - 0.05, x1, 0.05, base + 0.09), "foot_" + leg, 2))

HOUND_WALK, HOUND_TROT = 1.0, 2.4
LEGS = (("bl", "hips", BACK, True), ("br", "hips", (-BACK[0], BACK[1], 0.0), True),
        ("fl", "chest", FRONT, False), ("fr", "chest", (-FRONT[0], FRONT[1], 0.0), False))


def hound_gait(speed, duty, length, height, lift, phases):
    seconds = length / (duty * speed)

    def pose(u):
        out = {"head": turn_x(2 * math.sin(4 * math.pi * u))}
        hips = height + 0.008 * math.cos(4 * math.pi * u)
        for leg, under, at, forward in LEGS:
            y, z = foot_path((u + phases[leg]) % 1.0, duty, length, PAW, lift)
            top = hips + (at[1] if under == "hips" else 0.03 + at[1])
            parts = reach((top, 0.0), (y, z), UPPER, LOWER, forward)
            out["thigh_" + leg], out["shin_" + leg], out["foot_" + leg] = (turn_x(p) for p in parts)
        out["at"] = (0.0, hips, -0.30)
        return out

    return seconds, pose


def hound_stand(u):
    return hound_gait(1.0, 0.99, 0.0, 0.52 + 0.003 * math.sin(2 * math.pi * u), 0.0,
                      {"bl": 0, "br": 0, "fl": 0, "fr": 0})[1](0.0)


hound_walk_seconds, hound_walk = hound_gait(HOUND_WALK, 0.70, 0.36, 0.49, 0.06,
                                            {"bl": 0.0, "fl": 0.75, "br": 0.5, "fr": 0.25})
hound_trot_seconds, hound_trot = hound_gait(HOUND_TROT, 0.45, 0.44, 0.475, 0.09,
                                            {"bl": 0.0, "fr": 0.0, "br": 0.5, "fl": 0.5})
write("hound.gltf", HOUND, [
    ("stand", 2.0, 24, hound_stand),
    ("amble", r6(hound_walk_seconds), 32, hound_walk),
    ("trot", r6(hound_trot_seconds), 32, hound_trot),
], "fixtures/feet/art/make.py")

# The slopes: 48 metres each way, x from -24 to 24, 192 samples a side.
WIDE, SIDE = 48.0, 192
HIGH = 4.0


def height(x):
    rise = math.tan(math.radians(14))
    fall = math.tan(math.radians(18))
    top = (-6.5 + 11.5) * rise
    if x < -11.5:
        h = 0.0
    elif x < -6.5:
        h = (x + 11.5) * rise
    elif x < -4.0:
        h = top
    elif x < -4.0 + top / fall:
        h = top - (x + 4.0) * fall
    else:
        h = 0.12 * (1 - math.cos(2 * math.pi * (x + 4.0 - top / fall) / 3.0))
    return h + 0.6


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


rows = b""
for j in range(SIDE):
    rows += b"\0"
    for i in range(SIDE):
        rows += struct.pack(">H", round(height(-WIDE / 2 + i * WIDE / (SIDE - 1)) / HIGH * 65535))
png = b"\x89PNG\r\n\x1a\n"
png += chunk(b"IHDR", struct.pack(">IIBBBBB", SIDE, SIDE, 16, 0, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(rows, 9))
png += chunk(b"IEND", b"")
with open(os.path.join(HERE, "slopes.png"), "wb") as out:
    out.write(png)

print(f"strider walk {walk_seconds:.6f} s, run {run_seconds:.6f} s; "
      f"hound walk {hound_walk_seconds:.6f} s, trot {hound_trot_seconds:.6f} s")
