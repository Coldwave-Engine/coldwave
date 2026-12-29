"""Writes mia.glb: a head and shoulders of clay, all of it from the sums here, with bones (a
neck, a head, two eyes) and 28 shapes by the names face capture gives them.

A shape is the whole figure built again with that shape at 1, less the figure at rest, so what
a smile does is said once, where the mouth is made. Only the corners that move are written (a
sparse accessor), and no normals: the engine makes them. She faces +z, her left is +x.

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
SIZE = 0.115  # metres for each unit below, half a face's height

SIDES = ("Left", "Right")
SHAPES = [
    name + side
    for name in (
        "eyeBlink", "eyeSquint", "eyeWide", "mouthSmile", "mouthFrown", "mouthStretch",
        "mouthUpperUp", "mouthLowerDown", "cheekSquint", "browDown", "browOuterUp",
    )
    for side in SIDES
] + ["browInnerUp", "jawOpen", "mouthPucker", "mouthFunnel", "mouthPress", "mouthShrugLower"]

EYE = (0.33, 0.06, 0.66)
EYE_R = 0.185
NECK = (0.0, -1.25, -0.12)
HEAD = (0.0, -0.62, -0.08)


def smooth(a, b, x):
    t = min(max((x - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def bump(p, at, wide):
    return math.exp(-sum(((p[k] - at[k]) / wide[k]) ** 2 for k in range(3)))


def add(a, b, k=1.0):
    return tuple(x + y * k for x, y in zip(a, b))


def skull(p):
    """The face's surface over the way `p` (one long)."""
    x, y, z = p
    narrow = 1 - 0.26 * smooth(0.1, 1.0, -y) - 0.05 * smooth(0.3, 1.0, y)
    return (0.80 * narrow * x, 1.02 * y, (0.90 - 0.10 * smooth(0.0, 1.0, -y)) * z)


def dented(p, w):
    """The face's surface with its sockets, cheeks and chin, as `w` moves them."""
    q = skull(p)
    push = 0.0
    for side, name in ((1, "Left"), (-1, "Right")):
        push -= 0.15 * bump(q, (0.34 * side, 0.08, 0.72), (0.2, 0.15, 0.4))
        up = 0.05 * w["cheekSquint" + name] + 0.05 * w["mouthSmile" + name]
        push += (0.05 + up) * bump(q, (0.42 * side, -0.24 + up, 0.6), (0.2, 0.17, 0.4))
    push += 0.09 * bump(q, (0, -0.86, 0.5), (0.24, 0.14, 0.4))
    push += 0.05 * bump(q, (0, 0.32, 0.8), (0.4, 0.1, 0.4))
    q = add(q, p, push)
    # The jaw drops: the lower face, less and less toward the ears.
    down = smooth(-0.42, -0.72, q[1]) * smooth(-0.1, 0.5, q[2])
    return add(q, (0, -0.24, -0.07), down * w["jawOpen"])


def front(x, y):
    """How far out the face is at `x`, `y`, seen from its front."""
    dy = min(max(y / 1.02, -0.98), 0.98)
    narrow = 1 - 0.26 * smooth(0.1, 1.0, -dy) - 0.05 * smooth(0.3, 1.0, dy)
    dx = x / (0.80 * narrow)
    return dented((dx, dy, math.sqrt(max(1 - dx * dx - dy * dy, 0.02))), REST)[2]


def skin_at(x, y, w):
    """How far out the skin is at `x`, `y` once `w` has moved it."""
    sx, sy = x, y
    for _ in range(24):
        dy = min(max(sy / 1.02, -0.98), 0.98)
        narrow = 1 - 0.26 * smooth(0.1, 1.0, -dy) - 0.05 * smooth(0.3, 1.0, dy)
        dx = sx / (0.80 * narrow)
        q = dented((dx, dy, math.sqrt(max(1 - dx * dx - dy * dy, 0.02))), w)
        sx, sy = sx + 0.7 * (x - q[0]), sy + 0.7 * (y - q[1])
    return q[2]


def grid(across, up, at, closed=False):
    """A sheet of corners `at(u, v)`, u and v from 0 to 1, and its triangles."""
    corners = [at(i / across, j / up) for j in range(up + 1) for i in range(across + (0 if closed else 1))]
    row = across if closed else across + 1
    triangles = []
    for j in range(up):
        for i in range(across):
            a, b = j * row + i, j * row + (i + 1) % row
            triangles += [a, b, b + row, a, b + row, a + row]
    return corners, triangles


def ball(across, up, at):
    def way(u, v):
        a, b = u * 2 * math.pi, (v - 0.5) * math.pi
        return at((math.sin(a) * math.cos(b), math.sin(b), math.cos(a) * math.cos(b)))

    return grid(across, up, way, closed=True)


def tube(along, round_, line, thick):
    """A tube along `line(t)`, t from -1 to 1, `thick(t)` round, thin at its ends."""

    def at(u, v):
        t = u * 2 - 1
        a, b = line(max(t - 0.02, -1)), line(min(t + 0.02, 1))
        way = add(b, a, -1)
        long = math.sqrt(sum(c * c for c in way)) or 1
        way = tuple(c / long for c in way)
        up = (-way[1], way[0], 0)
        size = math.sqrt(up[0] ** 2 + up[1] ** 2) or 1
        up = tuple(c / size for c in up)
        out = (way[1] * up[2] - way[2] * up[1], way[2] * up[0] - way[0] * up[2], way[0] * up[1] - way[1] * up[0])
        angle = v * 2 * math.pi
        r = thick(t)
        return add(add(line(t), up, r * math.sin(angle)), out, r * math.cos(angle))

    return grid(along, round_, at)


def side_of(t):
    return "Left" if t > 0 else "Right"


def mouth(w):
    """The mouth's two lines, the upper lip's and the lower's, from her right (-1) to her left."""

    def corner(name):
        smile, frown, wide = w["mouthSmile" + name], w["mouthFrown" + name], w["mouthStretch" + name]
        x = 0.25 + 0.09 * smile + 0.08 * wide - 0.13 * w["mouthPucker"] - 0.11 * w["mouthFunnel"]
        x -= 0.03 * w["jawOpen"]
        return x, 0.13 * smile - 0.12 * frown - 0.02 * wide - 0.03 * w["jawOpen"]

    left, right = corner("Left"), corner("Right")

    def line(t, y, much):
        x, lift = left if t > 0 else right
        curve = abs(t) ** 1.7
        px = x * t
        py = -0.50 + lift * curve + y * (1 - abs(t) ** 2.4)
        out = 0.10 * w["mouthPucker"] + 0.08 * w["mouthFunnel"]
        return (px, py, front(px, max(py, -0.62)) + 0.012 + out * (1 - 0.5 * abs(t)) - much)

    def upper(t):
        name = side_of(t)
        y = 0.018 + 0.07 * w["mouthUpperUp" + name] + 0.05 * w["mouthFunnel"] - 0.008 * w["mouthPress"]
        # The bow in the middle of the lip.
        return line(t, y - 0.012 * math.exp(-((t / 0.12) ** 2)), 0)

    def lower(t):
        name = side_of(t)
        y = -0.022 - 0.27 * w["jawOpen"] - 0.08 * w["mouthLowerDown" + name] - 0.05 * w["mouthFunnel"]
        return line(t, y + 0.012 * w["mouthPress"] + 0.035 * w["mouthShrugLower"], 0.10 * w["jawOpen"])

    return upper, lower


def lid(side, top, w):
    """One lid of the eye on `side`: a sheet round the eyeball from behind it to its edge."""
    name = "Left" if side > 0 else "Right"
    blink, squint, wide = w["eyeBlink" + name], w["eyeSquint" + name], w["eyeWide" + name]
    if top:
        edge = 27 + 14 * wide - 9 * squint - 45 * blink
        back = 112
    else:
        edge = -30 - 5 * wide + 14 * squint + 11 * blink
        back = -112
    eye = (EYE[0] * side, EYE[1], EYE[2])

    def at(u, v):
        across = math.pi * (0.012 + 0.976 * u)
        # The edge is an almond: lower at the corners, a little higher outside.
        bow = math.sin(across) ** 0.8
        outside = side * math.cos(across)
        end = edge * bow + (4 * outside) * (1 - bow)
        turn = math.radians(back + (end - back) * v)
        r = EYE_R * (1.15 + 0.05 * smooth(0.8, 1.0, v))
        return (
            eye[0] + r * math.cos(across),
            eye[1] + r * math.sin(across) * math.sin(turn),
            eye[2] + r * math.sin(across) * math.cos(turn),
        )

    return at


# How far the dark of the mouth lies over the skin.
ROOM = 0.012

REST = {name: 0.0 for name in SHAPES}


def figure(w):
    """Every part of the figure: its material and its corners, as `w` moves them."""
    upper, lower = mouth(w)
    parts = [("skin", ball(64, 44, lambda p: dented(p, w)))]
    parts.append(("skin", neck()))
    # Its nose and its ears, one with the skin.
    def nose(p):
        x, y, z = p
        wide = 0.085 + 0.045 * smooth(0.2, -0.6, y)
        out = 0.07 + 0.11 * smooth(0.9, -0.55, y)
        return (wide * x, -0.13 + 0.2 * y, 0.80 + out * z)

    parts.append(("skin", ball(20, 16, nose)))
    for side in (1, -1):
        parts.append(("skin", ball(16, 12, lambda p: (side * 0.79 + 0.06 * p[0], -0.02 + 0.19 * p[1], -0.06 + 0.11 * p[2]))))
    for side in (1, -1):
        for top in (True, False):
            at = lid(side, top, w)
            corners, triangles = grid(18, 8, at)
            if top:
                triangles = [triangles[k + c] for k in range(0, len(triangles), 3) for c in (0, 2, 1)]
            # Across goes from her left to her right: turned so its outside is its front.
            parts.append(("lid", (corners, [triangles[k + c] for k in range(0, len(triangles), 3) for c in (0, 2, 1)])))
            if top:
                parts.append(("hair", tube(16, 6, lambda t: add(at((t + 1) / 2, 1.0), (0, 0, 0.012)), lambda t: 0.017 * (1 - 0.7 * t * t))))
    for side in (1, -1):
        name = "Left" if side > 0 else "Right"

        def brow(t):
            out = (t + 1) / 2 if side > 0 else (1 - t) / 2  # 0 at the nose, 1 outside
            x = side * (0.13 + 0.42 * out)
            y = 0.33 + 0.07 * math.sin(math.pi * (0.2 + 0.7 * out)) - 0.05 * out
            y += 0.13 * w["browInnerUp"] * (1 - out) ** 1.5 + 0.13 * w["browOuterUp" + name] * smooth(0.1, 0.8, out)
            y -= w["browDown" + name] * (0.13 - 0.06 * out)
            x -= side * 0.03 * w["browDown" + name] * (1 - out)
            return (x, y, front(x, y) + 0.012)

        parts.append(("hair", tube(16, 8, brow, lambda t: 0.034 * (1 - 0.6 * t * t))))
    press = 1 - 0.35 * w["mouthPress"]
    parts.append(("lip", tube(24, 8, upper, lambda t: press * (0.008 + 0.028 * (1 - t * t)))))
    parts.append(("lip", tube(24, 8, lower, lambda t: press * (0.008 + 0.036 * (1 - t * t)))))

    def inside(u, v):
        t = u * 2 - 1
        a, b = lower(t), upper(t)
        x, y, z = add(tuple(x * (1 - v) for x in a), b, v)
        # The skin has no hole there: the dark lies on it, wherever it went, under the lips.
        return (x, y, max(z - 0.016, skin_at(x, y, w) + ROOM))

    parts.append(("dark", grid(24, 6, inside)))

    def teeth(u, v):
        t = (u * 2 - 1) * 0.8
        a, b = lower(t), upper(t)
        deep = min(0.075, max(b[1] - a[1], 0.0))
        x, y = b[0], b[1] - deep * (1 - v)
        return (x, y, max(b[2] - 0.012, skin_at(x, y, w) + ROOM + 0.006))

    parts.append(("teeth", grid(16, 2, teeth)))
    parts.append(("hair", hair()))
    return parts


def neck():
    def at(u, v):
        a = u * 2 * math.pi
        y = -2.25 + 1.75 * v
        out = smooth(-1.35, -2.1, y)
        wide, deep = 0.36 + 0.95 * out ** 1.6, 0.36 + 0.28 * out
        return (wide * math.sin(a), y, -0.12 + deep * math.cos(a) - 0.06 * out)

    return grid(40, 16, at, closed=True)


def hair():
    """A bob: the skull a little larger, down to a line that is high at the face."""

    def at(u, v):
        a = u * 2 * math.pi
        face = smooth(0.15, 0.62, (math.cos(a) + 1) / 2)
        low = -0.92 * (1 - face) + 0.62 * face - 0.07 * math.sin(a) * face
        b = math.pi / 2 + (math.asin(low) - math.pi / 2) * v
        p = (math.sin(a) * math.cos(b), math.sin(b), math.cos(a) * math.cos(b))
        q = skull((p[0], max(p[1], -0.2), p[2])) if p[1] < -0.2 else skull(p)
        lock = 1.09 + 0.018 * math.cos(a * 11) * smooth(0.2, 0.9, v)
        # Rolled in at its hem.
        lock -= 0.07 * smooth(0.9, 1.0, v)
        y = q[1] * lock + (0.02 if p[1] > -0.2 else (p[1] + 0.2) * 0.95)
        side = 1.10 if p[1] < 0.3 else 1.0 + 0.10 * smooth(1.0, 0.3, p[1])
        return (q[0] * lock * side, y, q[2] * lock - 0.03)

    corners, triangles = grid(88, 26, at, closed=True)
    return corners, [triangles[k + c] for k in range(0, len(triangles), 3) for c in (0, 2, 1)]


def normals(corners, triangles):
    """Smooth ones: corners at one place share theirs."""
    sums = {}
    key = [tuple(round(c, 5) for c in corner) for corner in corners]
    for k in range(0, len(triangles), 3):
        a, b, c = triangles[k : k + 3]
        u, v = add(corners[b], corners[a], -1), add(corners[c], corners[a], -1)
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        for at in (a, b, c):
            sums[key[at]] = add(sums.get(key[at], (0, 0, 0)), n)
    out = []
    for at in key:
        n = sums.get(at, (0, 0, 1))
        long = math.sqrt(sum(c * c for c in n))
        out.append(tuple(c / long for c in n) if long > 0 else (0.0, 0.0, 1.0))
    return out


class File:
    def __init__(self):
        self.bytes, self.views, self.accessors = b"", [], []

    def view(self, data):
        self.bytes += b"\0" * (-len(self.bytes) % 4)
        self.views.append({"buffer": 0, "byteOffset": len(self.bytes), "byteLength": len(data)})
        self.bytes += data
        return len(self.views) - 1

    def add(self, kind, rows, code="f", component=5126, normalized=False):
        flat = [c for row in rows for c in (row if isinstance(row, tuple) else (row,))]
        accessor = {"bufferView": self.view(struct.pack("<%d%s" % (len(flat), code), *flat)), "componentType": component, "count": len(rows), "type": kind}
        if normalized:
            accessor["normalized"] = True
        if kind == "VEC3" and code == "f":
            accessor["min"] = [min(row[k] for row in rows) for k in range(3)]
            accessor["max"] = [max(row[k] for row in rows) for k in range(3)]
        self.accessors.append(accessor)
        return len(self.accessors) - 1

    def sparse(self, count, moved):
        """The corners that move, by their place in the part."""
        if not moved:
            moved = {0: (0.0, 0.0, 0.0)}
        at = sorted(moved)
        rows = [moved[k] for k in at]
        flat = [c for row in rows for c in row]
        self.accessors.append({
            "componentType": 5126, "count": count, "type": "VEC3",
            "min": [min([0.0] + [r[k] for r in rows]) for k in range(3)],
            "max": [max([0.0] + [r[k] for r in rows]) for k in range(3)],
            "sparse": {
                "count": len(at),
                "indices": {"bufferView": self.view(struct.pack("<%dH" % len(at), *at)), "componentType": 5123},
                "values": {"bufferView": self.view(struct.pack("<%df" % len(flat), *flat))},
            },
        })
        return len(self.accessors) - 1


def metres(p):
    return tuple(struct.unpack("<f", struct.pack("<f", c * SIZE))[0] for c in add(p, (0, 2.25, 0)))


COLOURS = {
    "skin": ((0.76, 0.47, 0.34), 0.55),
    "lid": ((0.66, 0.37, 0.27), 0.5),
    "lip": ((0.60, 0.17, 0.16), 0.35),
    "dark": ((0.07, 0.012, 0.015), 0.6),
    "teeth": ((0.85, 0.82, 0.76), 0.3),
    "hair": ((0.055, 0.03, 0.025), 0.42),
    "eye": ((1.0, 1.0, 1.0), 0.12),
}


def main():
    out = File()
    rest = figure(REST)
    shaped = [figure({**REST, name: 1.0}) for name in SHAPES]
    materials = [
        {"name": name, "pbrMetallicRoughness": {"baseColorFactor": [*colour, 1.0], "metallicFactor": 0, "roughnessFactor": rough}, **({"doubleSided": True} if name in ("lid", "dark", "teeth") else {})}
        for name, (colour, rough) in COLOURS.items()
    ]
    names = list(COLOURS)
    primitives = []
    for part, (material, (corners, triangles)) in enumerate(rest):
        joints, weights = [], []
        for x, y, z in corners:
            # The shoulders stay, the neck bends, the head goes whole.
            head = smooth(-1.25, -0.75, y) if material == "skin" and part == 1 else 1.0
            still = smooth(-1.35, -1.75, y) if material == "skin" and part == 1 else 0.0
            joints.append((0, 1, 2, 0))
            a, b = round(255 * still), round(255 * (1 - still) * (1 - head))
            weights.append((a, b, 255 - a - b, 0))
        targets = []
        for figure_ in shaped:
            moved = {}
            for at, (a, b) in enumerate(zip(corners, figure_[part][1][0])):
                by = tuple(c * SIZE for c in add(b, a, -1))
                if max(abs(c) for c in by) > 1e-6:
                    moved[at] = by
            targets.append({"POSITION": out.sparse(len(corners), moved)})
        primitives.append({
            "attributes": {
                "POSITION": out.add("VEC3", [metres(c) for c in corners]),
                "NORMAL": out.add("VEC3", normals(corners, triangles)),
                "JOINTS_0": out.add("VEC4", joints, "B", 5121),
                "WEIGHTS_0": out.add("VEC4", weights, "B", 5121, normalized=True),
            },
            "indices": out.add("SCALAR", triangles, "H", 5123),
            "material": names.index(material),
            "targets": targets,
        })
    # An eyeball round its own joint: white, an iris that darkens to its rim, a pupil.
    def white(p):
        off = math.degrees(math.acos(min(max(p[2], -1), 1)))
        bulge = 1 + 0.05 * smooth(32, 18, off)
        return tuple(c * EYE_R * bulge * SIZE for c in p)

    def tint(p):
        off = math.degrees(math.acos(min(max(p[2], -1), 1)))
        if off < 11:
            return (0.004, 0.004, 0.006)
        if off < 27:
            deep = smooth(27, 20, off)
            return (0.02 + 0.09 * deep, 0.05 + 0.16 * deep, 0.06 + 0.13 * deep)
        return (0.82, 0.79, 0.76)

    # Poles to the front and the back, so the iris is round.
    ring = lambda at: lambda p: at((p[0], p[2], p[1]))
    corners, triangles = ball(36, 32, ring(white))
    tints, _ = ball(36, 32, ring(tint))
    triangles = [triangles[k + c] for k in range(0, len(triangles), 3) for c in (0, 2, 1)]
    eye = {
        "attributes": {
            "POSITION": out.add("VEC3", corners),
            "NORMAL": out.add("VEC3", normals(corners, triangles)),
            "COLOR_0": out.add("VEC3", tints),
        },
        "indices": out.add("SCALAR", triangles, "H", 5123),
        "material": names.index("eye"),
    }
    at = {"chest": metres((0, -2.0, -0.15)), "neck": metres(NECK), "head": metres(HEAD)}
    step = lambda a, b: list(add(b, a, -1))
    eyes = [metres((EYE[0] * side, EYE[1], EYE[2])) for side in (1, -1)]
    nodes = [
        {"name": "Mia", "mesh": 0, "skin": 0},
        {"name": "Chest", "translation": list(at["chest"]), "children": [2]},
        {"name": "Neck", "translation": step(at["chest"], at["neck"]), "children": [3]},
        {"name": "Head", "translation": step(at["neck"], at["head"]), "children": [4, 5]},
        {"name": "Eye_L", "translation": step(at["head"], eyes[0]), "mesh": 1},
        {"name": "Eye_R", "translation": step(at["head"], eyes[1]), "mesh": 1},
    ]
    back = [(1.0, 0, 0, 0, 0, 1.0, 0, 0, 0, 0, 1.0, 0, *(-c for c in at[j]), 1.0) for j in ("chest", "neck", "head")]
    root = {
        "asset": {"version": "2.0", "generator": "fixtures/smiles/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0, 1]}],
        "nodes": nodes,
        "meshes": [
            {"name": "mia", "primitives": primitives, "weights": [0] * len(SHAPES), "extras": {"targetNames": SHAPES}},
            {"name": "eye", "primitives": [eye]},
        ],
        "skins": [{"joints": [1, 2, 3], "inverseBindMatrices": out.add("MAT4", back)}],
        "materials": materials,
    }
    root["accessors"], root["bufferViews"] = out.accessors, out.views
    out.bytes += b"\0" * (-len(out.bytes) % 4)
    root["buffers"] = [{"byteLength": len(out.bytes)}]
    text = json.dumps(root, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(out.bytes), 0x004E4942) + out.bytes
    with open(os.path.join(HERE, "mia.glb"), "wb") as file:
        file.write(struct.pack("<III", 0x46546C67, 2, 12 + len(whole)) + whole)


main()
