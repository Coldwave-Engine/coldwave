"""Writes the rigs fixture's art: bodies of other proportions, bound in other poses and
named by other conventions, that play one library's clips. Every file is text, so the same
script writes the same bytes. Run it from anywhere: python3 make.py.

  mover.gltf  the people's library: a short person 1.4 high facing +z, bound with its arms
              straight out (a T), joints named as Blender and KayKit name them
              (`upperarm.l`), every joint's axes the model's. Clips, feet planted exactly:
                idle    2.0 s, standing and breathing                       (loops)
                walk    a round of both legs at WALK m/s                    (loops)
                run     the same at RUN m/s, a flight between               (loops)
                strike  0.8 s, the right arm raised and brought down        (once)
  tall.gltf   a person 1.8 high with legs half as long again, bound with its arms 45
              degrees down (an A), named as Mixamo names (`mixamorig:LeftUpLeg`), each
              joint's y along its bone with a roll, under an armature turned a quarter. No
              clip: tall.rig.toml gives it mover's.
  stout.gltf  a broad person 1.5 high standing with its legs apart, named as the Unreal
              mannequin (`thigh_l`), each joint's x along its bone, with a twist bone in
              each upper and lower arm and a head called `skull`, which stout.rig.toml says.
  dog.gltf    the animals' library: a dog 0.6 high, legs of three joints named by their
              corner (`thigh_bl`), a tail. Clips: stand, amble at DOG_WALK, trot at DOG_TROT.
  pony.gltf   a pony 1.1 high, legs of four joints named by number (`HindLeg.01.L`), a
              back of two joints. No clip: pony.rig.toml gives it dog's.

A library's clips are made as fixtures/feet's are: the feet first, as a planted foot slides
back under a body going at the clip's speed, then the legs bent to them.
"""

import base64
import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
NONE = (0.0, 0.0, 0.0, 1.0)


def r6(v):
    return round(v, 6) + 0.0


def turn(axis, degrees):
    half = math.radians(degrees) / 2
    s = math.sin(half)
    return (axis[0] * s, axis[1] * s, axis[2] * s, math.cos(half))


def turn_x(degrees):
    return turn((1, 0, 0), degrees)


def turn_y(degrees):
    return turn((0, 1, 0), degrees)


def turn_z(degrees):
    return turn((0, 0, 1), degrees)


def mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz)


def inv(q):
    return (-q[0], -q[1], -q[2], q[3])


def spin(q, v):
    x, y, z, _ = mul(mul(q, (v[0], v[1], v[2], 0.0)), inv(q))
    return (x, y, z)


def sub(a, b):
    return tuple(p - q for p, q in zip(a, b))


def add(a, b):
    return tuple(p + q for p, q in zip(a, b))


def scale(a, by):
    return tuple(p * by for p in a)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    length = math.sqrt(sum(p * p for p in a))
    return tuple(p / length for p in a)


def arc(a, b):
    """The shortest turn from the direction a to b."""
    a, b = unit(a), unit(b)
    w = 1 + sum(p * q for p, q in zip(a, b))
    if w < 1e-9:
        other = (1, 0, 0) if abs(a[0]) < 0.9 else (0, 1, 0)
        return unit(cross(a, other)) + (0.0,)
    return unit(cross(a, b) + (w,))


def matrix(q, t):
    x, y, z = spin(q, (1, 0, 0)), spin(q, (0, 1, 0)), spin(q, (0, 0, 1))
    return (x[0], x[1], x[2], 0, y[0], y[1], y[2], 0, z[0], z[1], z[2], 0, t[0], t[1], t[2], 1)


def reach(hip, ankle, upper, lower, forward):
    """The upper and the lower bone's turns about x (degrees) that put the ankle at `ankle`
    (y, z) from a hip at `hip`, the knee ahead (`forward`) or behind, and the foot's turn
    that keeps it level (fixtures/feet/art/make.py says why the signs)."""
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
    """Joints as (name, parent, where it is in the model at rest, its turn in the model at
    rest), under an armature turned `armature`; boxes as (eight corners, joint, colour)."""

    def __init__(self, joints, colours, armature=NONE):
        self.joints = [(name, parent, at, rest) for name, parent, at, rest in joints]
        self.index = {joint[0]: at for at, joint in enumerate(self.joints)}
        self.boxes = []
        self.colours = colours
        self.armature = armature

    def at(self, name):
        return self.joints[self.index[name]][2]

    def box(self, joint, lo, hi, colour):
        """A box along the model's axes."""
        x0, y0, z0 = lo
        x1, y1, z1 = hi
        corners = [(x, y, z) for z in (z0, z1) for y in (y0, y1) for x in (x0, x1)]
        self.boxes.append((corners, joint, colour))

    def bar(self, joint, a, b, wide, deep, colour):
        """A box from a to b, `wide` and `deep` across."""
        along = unit(sub(b, a))
        side = unit(cross(along, (0, 0, 1))) if abs(along[2]) < 0.9 else (1.0, 0.0, 0.0)
        front = cross(side, along)
        corners = []
        for k, end in ((-1, a), (1, b)):
            for j in (-1, 1):
                for i in (-1, 1):
                    corners.append(add(end, add(scale(side, i * wide / 2), scale(front, j * deep / 2))))
        # Ordered as `box` orders them: x (side), then y (front), then z (along).
        self.boxes.append((corners, joint, colour))


FACES = [(1, 3, 7, 5), (0, 4, 6, 2), (2, 6, 7, 3), (0, 1, 5, 4), (4, 5, 7, 6), (0, 2, 3, 1)]


def write(path, model, clips):
    blob = bytearray()
    views, accessors = [], []

    def put(data, kind, fmt, component, extra=None):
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
            middle = scale(tuple(sum(c[k] for c in corners) for k in range(3)), 1 / 8)
            for face in FACES:
                quad = [corners[at] for at in face]
                normal = unit(cross(sub(quad[1], quad[0]), sub(quad[2], quad[0])))
                # Out of the box, whichever way its corners went round.
                if sum(n * (q - m) for n, q, m in zip(normal, quad[0], middle)) < 0:
                    normal = scale(normal, -1)
                    quad = quad[::-1]
                first = len(positions)
                for corner in quad:
                    positions.append(tuple(r6(c) for c in corner))
                    normals.append(tuple(r6(c) for c in normal))
                    joints.append((model.index[joint], 0, 0, 0))
                    weights.append((1.0, 0.0, 0.0, 0.0))
                indices += [first, first + 1, first + 2, first, first + 2, first + 3]
        lo = [min(p[k] for p in positions) for k in range(3)]
        hi = [max(p[k] for p in positions) for k in range(3)]
        primitives.append({
            "attributes": {
                "POSITION": put(positions, "VEC3", "<3f", 5126, {"min": lo, "max": hi}),
                "NORMAL": put(normals, "VEC3", "<3f", 5126),
                "JOINTS_0": put(joints, "VEC4", "<4B", 5121),
                "WEIGHTS_0": put(weights, "VEC4", "<4f", 5126),
            },
            "indices": put(indices, "SCALAR", "<H", 5123),
            "material": colour,
        })
    # Node 0 draws the skin, node 1 is the armature, the joints follow.
    binds, nodes = [], [{"name": os.path.basename(path).split(".")[0], "mesh": 0, "skin": 0}]
    armature = {"name": "Armature", "children": []}
    if model.armature != NONE:
        armature["rotation"] = [r6(c) for c in model.armature]
    nodes.append(armature)
    for name, parent, at, rest in model.joints:
        up_at, up_rest = ((0, 0, 0), model.armature) if parent is None else model.joints[model.index[parent]][2:]
        node = {"name": name, "translation": [r6(c) for c in spin(inv(up_rest), sub(at, up_at))]}
        local = mul(inv(up_rest), rest)
        if any(abs(c) > 1e-9 for c in local[:3]):
            node["rotation"] = [r6(c) for c in local]
        children = [model.index[child[0]] + 2 for child in model.joints if child[1] == name]
        if children:
            node["children"] = children
        if parent is None:
            armature["children"].append(model.index[name] + 2)
        nodes.append(node)
        bind = matrix(inv(rest), spin(inv(rest), scale(at, -1)))
        binds.append(tuple(r6(c) for c in bind))
    root = model.joints[0][0]
    animations = []
    for name, seconds, keys, pose in clips:
        times = [r6(seconds * i / keys) for i in range(keys + 1)]
        samples = [pose(i / keys) for i in range(keys + 1)]
        stamps = put(times, "SCALAR", "<f", 5126, {"min": [times[0]], "max": [times[-1]]})
        samplers, channels = [], []
        for joint in model.joints:
            if not any(joint[0] in sample for sample in samples):
                continue
            turns = [tuple(r6(c) for c in sample.get(joint[0], NONE)) for sample in samples]
            samplers.append({"input": stamps, "output": put(turns, "VEC4", "<4f", 5126)})
            channels.append({"sampler": len(samplers) - 1,
                             "target": {"node": model.index[joint[0]] + 2, "path": "rotation"}})
        places = [tuple(r6(c) for c in sample["at"]) for sample in samples]
        samplers.append({"input": stamps, "output": put(places, "VEC3", "<3f", 5126)})
        channels.append({"sampler": len(samplers) - 1, "target": {"node": model.index[root] + 2, "path": "translation"}})
        animations.append({"name": name, "samplers": samplers, "channels": channels})
    gltf = {
        "asset": {"version": "2.0", "generator": "fixtures/rigs/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0, 1]}],
        "nodes": nodes,
        "skins": [{"joints": list(range(2, len(model.joints) + 2)),
                   "inverseBindMatrices": put(binds, "MAT4", "<16f", 5126)}],
        "meshes": [{"name": "body", "primitives": primitives}],
        "materials": [
            {"name": name, "pbrMetallicRoughness": {"baseColorFactor": list(rgb) + [1], "metallicFactor": 0,
                                                    "roughnessFactor": 0.8}}
            for name, rgb in model.colours
        ],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob),
                     "uri": "data:application/octet-stream;base64," + base64.b64encode(bytes(blob)).decode()}],
    }
    if animations:
        gltf["animations"] = animations
    with open(os.path.join(HERE, path), "w") as out:
        json.dump(gltf, out, indent=1)
        out.write("\n")


def sided(joints):
    """Each (name, parent, at) with an `@` in its name, once a side: `@` is that side's
    mark, and the right side is the left's across x."""
    out = []
    for name, parent, at in joints:
        if "@" not in name:
            out.append((name, parent, at))
    for mark, sign in (("L", 1), ("R", -1)):
        for name, parent, at in joints:
            if "@" in name:
                out.append((name.replace("@", mark), parent and parent.replace("@", mark), (at[0] * sign, at[1], at[2])))
    return out


def named(joints, names):
    """Joints (name, parent, at) under the names `names` gives them, `L` and `R` its marks."""
    def of(name):
        if name is None:
            return None
        side = name[-1] if name[-1] in "LR" and name[:-1] in names else ""
        base = names[name[:-1]] if side else names[name]
        return base.replace("@", names["@" + side]) if side else base
    return [(of(name), of(parent), at) for name, parent, at in joints]


# The mover: hips 0.66 up, legs of 0.30 and 0.30, the ankle 0.06 over the floor at rest.
THIGH, SHIN, ANKLE = 0.30, 0.30, 0.06
HIP = (0.09, -0.04)
PERSON = sided([
    ("hips", None, (0.0, 0.70, 0.0)),
    ("spine", "hips", (0.0, 0.80, 0.0)),
    ("chest", "spine", (0.0, 0.98, 0.0)),
    ("head", "chest", (0.0, 1.14, 0.0)),
    ("upperarm@", "chest", (0.17, 1.10, 0.0)),
    ("lowerarm@", "upperarm@", (0.39, 1.10, 0.0)),
    ("hand@", "lowerarm@", (0.59, 1.10, 0.0)),
    ("upperleg@", "hips", (HIP[0], 0.70 + HIP[1], 0.0)),
    ("lowerleg@", "upperleg@", (HIP[0], 0.36, 0.0)),
    ("foot@", "lowerleg@", (HIP[0], ANKLE, 0.0)),
    ("toes@", "foot@", (HIP[0], 0.0, 0.10)),
])
BLENDER = {"hips": "hips", "spine": "spine", "chest": "chest", "head": "head", "upperarm": "upperarm@",
           "lowerarm": "lowerarm@", "hand": "hand@", "upperleg": "upperleg@", "lowerleg": "lowerleg@",
           "foot": "foot@", "toes": "toes@", "@L": ".l", "@R": ".r"}
PAINT = [("cloth", (0.24, 0.30, 0.38)), ("skin", (0.80, 0.74, 0.62)), ("boot", (0.70, 0.30, 0.18))]


def person(joints, names, rests, armature=NONE, colours=PAINT, girth=1.0):
    """A person's model from its joints (as PERSON names them), each called what `names`
    says and resting as `rests` says of the direction to the joint under it."""
    under = {}
    for name, parent, _ in joints:
        under.setdefault(parent, name)
    where = {name: at for name, _, at in joints}

    def rest(name):
        to = under.get(name)
        along = sub(where[to], where[name]) if to else (0, 1, 0)
        return rests(name, along)

    called = named(joints, names)
    model = Model([(new, up, at, rest(old)) for (old, _, _), (new, up, at) in zip(joints, called)],
                  colours, armature)
    say = dict(zip((j[0] for j in joints), (j[0] for j in called)))
    w = girth
    model.box(say["hips"], (-0.13 * w, where["hips"][1] - 0.09, -0.09 * w), (0.13 * w, where["spine"][1], 0.09 * w), 0)
    top = max(at[1] for name, at in where.items() if name.startswith("upperarm")) + 0.05
    model.box(say["spine"], (-0.15 * w, where["spine"][1], -0.10 * w), (0.15 * w, top, 0.10 * w), 0)
    head = where["head"]
    model.box(say["head"], (-0.09, head[1] + 0.02, -0.10), (0.09, head[1] + 0.24, 0.11), 1)
    for mark in "LR":
        for bone, to, colour, thick in (("upperarm", "lowerarm", 0, 0.085), ("lowerarm", "hand", 1, 0.07),
                                        ("upperleg", "lowerleg", 0, 0.12), ("lowerleg", "foot", 0, 0.10)):
            a, b = where[bone + mark], where[to + mark]
            model.bar(say[bone + mark], a, b, thick * w, thick * w, colour)
        hand = where["hand" + mark]
        along = unit(sub(hand, where["lowerarm" + mark]))
        model.bar(say["hand" + mark], hand, add(hand, scale(along, 0.09)), 0.05, 0.09, 1)
        foot = where["foot" + mark]
        # The foot is the boot: what the eye follows on the ground.
        model.box(say["foot" + mark], (foot[0] - 0.055, 0.0, -0.07), (foot[0] + 0.055, foot[1] + 0.02, 0.17), 2)
    return model, say


def plain(name, along):
    return NONE


MOVER, SAY = person(PERSON, BLENDER, plain)
WALK, RUN = 1.0, 2.8


def hang(sign, swing, bend):
    """An arm's turns, bound straight out: let down beside the body, swung about x, the
    elbow bent forward."""
    return mul(turn_x(-swing), turn_z(-80 * sign)), turn_y(-bend * sign)


def stride(hips, phase_feet):
    out = {}
    for mark, (y, z) in phase_feet.items():
        thigh, shin, foot = reach((hips + HIP[1], 0.0), (y, z), THIGH, SHIN, True)
        out[SAY["upperleg" + mark]] = turn_x(thigh)
        out[SAY["lowerleg" + mark]] = turn_x(shin)
        out[SAY["foot" + mark]] = turn_x(foot)
    return out


def mover_gait(speed, duty, length, height, lift, lean, arms):
    seconds = length / (duty * speed)

    def pose(u):
        hips = height + 0.01 * math.cos(4 * math.pi * u)
        feet = {mark: foot_path((u + phase) % 1.0, duty, length, ANKLE, lift) for mark, phase in (("L", 0.0), ("R", 0.5))}
        out = stride(hips, feet)
        out[SAY["spine"]], out[SAY["head"]] = turn_x(lean), turn_x(-lean)
        for mark, phase, sign in (("L", 0.0, 1), ("R", 0.5, -1)):
            swing = math.sin(2 * math.pi * (u + phase))
            out[SAY["upperarm" + mark]], out[SAY["lowerarm" + mark]] = hang(sign, arms * swing, 12 + arms * 0.4)
        out["at"] = (0.0, hips, 0.0)
        return out

    return seconds, pose


def mover_idle(u):
    a = 2 * math.pi * u
    hips = 0.685 + 0.003 * math.sin(2 * a)
    out = stride(hips, {"L": (ANKLE, 0.0), "R": (ANKLE, 0.0)})
    out[SAY["spine"]], out[SAY["head"]] = turn_x(1.0 * math.sin(a)), turn_x(1.5 * math.sin(a))
    for mark, sign in (("L", 1), ("R", -1)):
        out[SAY["upperarm" + mark]], out[SAY["lowerarm" + mark]] = hang(sign, 0, 8)
    out["at"] = (0.0, hips, 0.0)
    return out


def mover_strike(u):
    # Up by a third of it, down hard, then held.
    raised = math.sin(math.pi * min(u / 0.35, 1.0) / 2) if u < 0.35 else max(0.0, 1 - (u - 0.35) / 0.2)
    hips = 0.67 - 0.02 * (1 - raised)
    out = stride(hips, {"L": (ANKLE, 0.08), "R": (ANKLE, -0.08)})
    out[SAY["spine"]] = mul(turn_x(14 - 22 * raised), turn_y(-12 * raised))
    out[SAY["head"]] = turn_x(-6 + 10 * raised)
    out[SAY["upperarmL"]], out[SAY["lowerarmL"]] = hang(1, -20, 40)
    out[SAY["upperarmR"]], out[SAY["lowerarmR"]] = hang(-1, 35 + 115 * raised, 20 + 60 * raised)
    out["at"] = (0.0, hips, 0.0)
    return out


walk_seconds, walk = mover_gait(WALK, 0.62, 0.42, 0.655, 0.07, 3, 22)
run_seconds, run = mover_gait(RUN, 0.38, 0.54, 0.625, 0.14, 10, 42)
write("mover.gltf", MOVER, [
    ("idle", 2.0, 24, mover_idle),
    ("walk", r6(walk_seconds), 32, walk),
    ("run", r6(run_seconds), 32, run),
    ("strike", 0.8, 32, mover_strike),
])


def grown(joints, change):
    return [(name, parent, change(name, at)) for name, parent, at in joints]


# Tall: legs of 0.48 and 0.44 under hips 1.06 up, arms 45 degrees down, a neck and a
# shoulder each side, two more joints in its back.
def tall_at(name, at):
    x, y, z = at
    base = name.rstrip("LR")
    sign = -1 if name.endswith("R") else 1
    down = math.sqrt(0.5)
    return {
        "hips": (0, 1.06, 0), "spine": (0, 1.16, 0), "chest": (0, 1.40, 0), "head": (0, 1.60, 0),
        "upperarm": (0.19 * sign, 1.50, 0),
        "lowerarm": ((0.19 + 0.28 * down) * sign, 1.50 - 0.28 * down, 0),
        "hand": ((0.19 + 0.54 * down) * sign, 1.50 - 0.54 * down, 0),
        "upperleg": (0.10 * sign, 1.00, 0), "lowerleg": (0.10 * sign, 0.52, 0),
        "foot": (0.10 * sign, 0.08, 0), "toes": (0.10 * sign, 0.0, 0.13),
    }[base]


def along_y(name, along):
    """A joint's y along its bone, rolled a little about it: as an exporter leaves them."""
    return mul(arc((0, 1, 0), along), turn_y(25 if name.endswith("L") else -40))


def along_x(name, along):
    return arc((1, 0, 0), along)


MIXAMO = {"hips": "mixamorig:Hips", "spine": "mixamorig:Spine", "chest": "mixamorig:Spine2", "head": "mixamorig:Head",
          "upperarm": "mixamorig:@Arm", "lowerarm": "mixamorig:@ForeArm", "hand": "mixamorig:@Hand",
          "upperleg": "mixamorig:@UpLeg", "lowerleg": "mixamorig:@Leg", "foot": "mixamorig:@Foot",
          "toes": "mixamorig:@ToeBase", "@L": "Left", "@R": "Right"}
TALL, _ = person(grown(PERSON, tall_at), MIXAMO, along_y, armature=turn_x(-90),
                 colours=[("coat", (0.36, 0.22, 0.30)), ("skin", (0.80, 0.74, 0.62)), ("boot", (0.20, 0.42, 0.50))])


def between(model, name, parent, child, at, rest=None):
    """One more joint between `parent` and `child`."""
    up = model.joints[model.index[parent]]
    model.joints.append((name, parent, at, rest or up[3]))
    model.index[name] = len(model.joints) - 1
    if child:
        old = model.joints[model.index[child]]
        model.joints[model.index[child]] = (old[0], name, old[2], old[3])


between(TALL, "mixamorig:Spine1", "mixamorig:Spine", "mixamorig:Spine2", (0, 1.28, 0))
between(TALL, "mixamorig:Neck", "mixamorig:Spine2", "mixamorig:Head", (0, 1.54, 0))
for side, sign in (("Left", 1), ("Right", -1)):
    between(TALL, f"mixamorig:{side}Shoulder", "mixamorig:Spine2", f"mixamorig:{side}Arm", (0.06 * sign, 1.52, 0))
write("tall.gltf", TALL, [])


# Stout: legs of 0.33 and 0.31 set 8 degrees apart under hips 0.78 up, arms 20 degrees down.
def stout_at(name, at):
    base = name.rstrip("LR")
    sign = -1 if name.endswith("R") else 1
    out, low = math.sin(math.radians(8)), math.cos(math.radians(8))
    arm = (math.cos(math.radians(20)), -math.sin(math.radians(20)))
    return {
        "hips": (0, 0.78, 0), "spine": (0, 0.88, 0), "chest": (0, 1.12, 0), "head": (0, 1.32, 0),
        "upperarm": (0.22 * sign, 1.24, 0),
        "lowerarm": ((0.22 + 0.26 * arm[0]) * sign, 1.24 + 0.26 * arm[1], 0),
        "hand": ((0.22 + 0.50 * arm[0]) * sign, 1.24 + 0.50 * arm[1], 0),
        "upperleg": (0.13 * sign, 0.74, 0),
        "lowerleg": ((0.13 + 0.33 * out) * sign, 0.74 - 0.33 * low, 0),
        "foot": ((0.13 + 0.64 * out) * sign, 0.74 - 0.64 * low, 0),
        "toes": ((0.13 + 0.64 * out) * sign, 0.0, 0.12),
    }[base]


UNREAL = {"hips": "pelvis", "spine": "spine_01", "chest": "spine_03", "head": "skull",
          "upperarm": "upperarm_@", "lowerarm": "lowerarm_@", "hand": "hand_@",
          "upperleg": "thigh_@", "lowerleg": "calf_@", "foot": "foot_@", "toes": "ball_@", "@L": "l", "@R": "r"}
STOUT, STOUT_SAY = person(grown(PERSON, stout_at), UNREAL, along_x, girth=1.35,
                          colours=[("jerkin", (0.30, 0.40, 0.24)), ("skin", (0.80, 0.74, 0.62)), ("boot", (0.46, 0.34, 0.20))])
between(STOUT, "spine_02", "spine_01", "spine_03", (0, 1.0, 0))
between(STOUT, "neck_01", "spine_03", "skull", (0, 1.28, 0))
for side, sign in (("l", 1), ("r", -1)):
    between(STOUT, f"clavicle_{side}", "spine_03", f"upperarm_{side}", (0.04 * sign, 1.26, 0))
    # A twist bone half along each arm bone, with the half of the skin it rolls.
    for bone, to in (("upperarm", "lowerarm"), ("lowerarm", "hand")):
        a, b = STOUT.at(f"{bone}_{side}"), STOUT.at(f"{to}_{side}")
        middle = scale(add(a, b), 0.5)
        between(STOUT, f"{bone}_twist_01_{side}", f"{bone}_{side}", None, middle)
        STOUT.bar(f"{bone}_twist_01_{side}", add(middle, scale(sub(b, a), -0.12)), add(middle, scale(sub(b, a), 0.12)),
                  0.125, 0.105, 2)
write("stout.gltf", STOUT, [])

# The dog: a body from hips (back) to chest (front), legs of 0.25 and 0.24, a tail.
UPPER, LOWER, PAW = 0.25, 0.24, 0.02
DOG_LEGS = (("bl", "hips", (0.12, 0.51, -0.30), True), ("br", "hips", (-0.12, 0.51, -0.30), True),
            ("fl", "chest", (0.12, 0.51, 0.28), False), ("fr", "chest", (-0.12, 0.51, 0.28), False))
dog = [("hips", None, (0.0, 0.54, -0.30), NONE), ("chest", "hips", (0.0, 0.57, 0.28), NONE),
       ("head", "chest", (0.0, 0.67, 0.40), NONE), ("tail", "hips", (0.0, 0.60, -0.42), NONE)]
for leg, under, top, _ in DOG_LEGS:
    dog += [(f"thigh_{leg}", under, top, NONE), (f"shin_{leg}", f"thigh_{leg}", (top[0], top[1] - UPPER, top[2]), NONE),
            (f"foot_{leg}", f"shin_{leg}", (top[0], PAW, top[2]), NONE)]
FUR = [("ochre", (0.62, 0.46, 0.26)), ("cream", (0.86, 0.80, 0.68)), ("rust", (0.70, 0.30, 0.18))]
DOG = Model(dog, FUR)
DOG.box("hips", (-0.15, 0.44, -0.42), (0.15, 0.66, -0.05), 0)
DOG.box("chest", (-0.16, 0.44, -0.05), (0.16, 0.70, 0.36), 0)
DOG.box("head", (-0.09, 0.58, 0.30), (0.09, 0.78, 0.56), 1)
DOG.box("tail", (-0.03, 0.58, -0.66), (0.03, 0.64, -0.42), 1)
for leg, _, top, _ in DOG_LEGS:
    x, y, z = top
    DOG.box(f"thigh_{leg}", (x - 0.05, y - UPPER, z - 0.05), (x + 0.05, y, z + 0.05), 0)
    DOG.box(f"shin_{leg}", (x - 0.04, PAW + 0.03, z - 0.04), (x + 0.04, y - UPPER, z + 0.04), 1)
    DOG.box(f"foot_{leg}", (x - 0.05, 0.0, z - 0.05), (x + 0.05, 0.05, z + 0.09), 2)
DOG_WALK, DOG_TROT = 1.0, 2.4


def dog_gait(speed, duty, length, height, lift, phases, wag):
    seconds = length / (duty * speed) if speed else 2.0

    def pose(u):
        out = {"head": turn_x(2 * math.sin(4 * math.pi * u)), "tail": turn_y(wag * math.sin(4 * math.pi * u))}
        hips = height + 0.008 * math.cos(4 * math.pi * u)
        for leg, under, top, forward in DOG_LEGS:
            y, z = foot_path((u + phases[leg]) % 1.0, duty, length, PAW, lift) if speed else (PAW, 0.0)
            parts = reach((hips - 0.54 + top[1], 0.0), (y, z), UPPER, LOWER, forward)
            out[f"thigh_{leg}"], out[f"shin_{leg}"], out[f"foot_{leg}"] = (turn_x(p) for p in parts)
        out["at"] = (0.0, hips, -0.30)
        return out

    return seconds, pose


_, dog_stand = dog_gait(0, 1, 0, 0.52, 0, {}, 12)
amble_seconds, amble = dog_gait(DOG_WALK, 0.70, 0.36, 0.49, 0.06, {"bl": 0.0, "fl": 0.75, "br": 0.5, "fr": 0.25}, 20)
trot_seconds, trot = dog_gait(DOG_TROT, 0.45, 0.44, 0.475, 0.09, {"bl": 0.0, "fr": 0.0, "br": 0.5, "fl": 0.5}, 30)
write("dog.gltf", DOG, [
    ("stand", 2.0, 24, dog_stand),
    ("amble", r6(amble_seconds), 32, amble),
    ("trot", r6(trot_seconds), 32, trot),
])

# The pony: a rump, a back and a chest 1.0 up, a neck, legs of 0.40, 0.38 and a hoof's 0.14
# to a tip on the ground, each joint's y along its bone.
PONY_LEGS = (("HindLeg", "L", "Rump", (0.16, 0.90, -0.50)), ("HindLeg", "R", "Rump", (-0.16, 0.90, -0.50)),
             ("FrontLeg", "L", "Chest", (0.16, 0.90, 0.46)), ("FrontLeg", "R", "Chest", (-0.16, 0.90, 0.46)))
down = arc((0, 1, 0), (0, -1, 0.0001))
pony = [("Rump", None, (0.0, 0.98, -0.50), NONE), ("Back", "Rump", (0.0, 1.0, -0.02), NONE),
        ("Chest", "Back", (0.0, 1.0, 0.46), NONE), ("Neck", "Chest", (0.0, 1.14, 0.60), NONE),
        ("Head", "Neck", (0.0, 1.40, 0.76), NONE), ("Tail.01", "Rump", (0.0, 1.02, -0.66), NONE),
        ("Tail.02", "Tail.01", (0.0, 0.84, -0.74), NONE)]
for leg, side, under, top in PONY_LEGS:
    x, y, z = top
    ys = (y, y - 0.40, 0.12, 0.0)
    zs = (z, z, z, z + 0.07)
    for part in range(4):
        up = under if part == 0 else f"{leg}.0{part}.{side}"
        pony.append((f"{leg}.0{part + 1}.{side}", up, (x, ys[part], zs[part]), down))
PONY = Model(pony, [("bay", (0.42, 0.26, 0.16)), ("mane", (0.16, 0.12, 0.10)), ("hoof", (0.78, 0.74, 0.66))])
PONY.box("Rump", (-0.20, 0.78, -0.68), (0.20, 1.12, -0.26), 0)
PONY.box("Back", (-0.19, 0.80, -0.26), (0.19, 1.10, 0.22), 0)
PONY.box("Chest", (-0.20, 0.78, 0.22), (0.20, 1.14, 0.62), 0)
PONY.bar("Neck", (0.0, 1.10, 0.58), (0.0, 1.42, 0.78), 0.14, 0.22, 0)
PONY.box("Head", (-0.08, 1.30, 0.72), (0.08, 1.50, 1.06), 1)
PONY.bar("Tail.01", PONY.at("Tail.01"), PONY.at("Tail.02"), 0.06, 0.06, 1)
PONY.bar("Tail.02", PONY.at("Tail.02"), (0.0, 0.50, -0.78), 0.05, 0.05, 1)
for leg, side, _, top in PONY_LEGS:
    x, y, z = top
    PONY.box(f"{leg}.01.{side}", (x - 0.07, y - 0.40, z - 0.08), (x + 0.07, y, z + 0.08), 0)
    PONY.box(f"{leg}.02.{side}", (x - 0.05, 0.12, z - 0.05), (x + 0.05, y - 0.40, z + 0.05), 0)
    PONY.box(f"{leg}.03.{side}", (x - 0.06, 0.0, z - 0.06), (x + 0.06, 0.12, z + 0.12), 2)
write("pony.gltf", PONY, [])

legs = {"mover": THIGH + SHIN, "tall": 0.48 + 0.44, "stout": 0.33 + 0.31}
print(f"mover walk {walk_seconds:.6f} s, run {run_seconds:.6f} s; dog amble {amble_seconds:.6f} s, "
      f"trot {trot_seconds:.6f} s")
print("legs over the library's: " + ", ".join(f"{name} {legs[name] / legs['mover']:.6f}" for name in legs)
      + f"; pony {(0.40 + 0.38) / (UPPER + LOWER):.6f}")
