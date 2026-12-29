"""Writes the sward fixture's land and what grows on it: land.png, 257 by 257 samples of 16-bit
grey (soft swells over 256 metres, a rise to the north, white at 40); track.png, the mask of a
path worn through it; sown.png, how thick the meadow stands (thin beside the path and on the
knolls, thick in the hollows); grass.png and earth.png, pictures of the ground that tile; and
the models of the ground cover, blades of a few triangles each coloured at their corners:
turf, meadow, broad, seeds, daisy, poppy, bells (most with two levels of fewer), for far off
clump and swathe, and a tree (of two materials, bark and foliage) and a bush with where they
stand in a row (trees.places, bushes.places). All made here, CC0, from a fixed generator of numbers (no clock), so the
same script writes the same files. Run it from anywhere: python3 make.py.
"""

import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


def png(name, width, height, depth, kind, rows):
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, depth, kind, 0, 0, 0))
    out += chunk(b"IDAT", zlib.compress(b"".join(b"\0" + row for row in rows), 9)) + chunk(b"IEND", b"")
    with open(os.path.join(HERE, name), "wb") as file:
        file.write(out)


class Dice:
    """A fixed generator of numbers from 0 to 1, by its seed."""

    def __init__(self, seed):
        self.state = seed * 7919 + 12345

    def next(self):
        self.state = (self.state * 1103515245 + 12345) % 2147483648
        return (self.state >> 8) / 8388608.0

    def among(self, low, high):
        return low + (high - low) * self.next()


def lattice(x, y, seed, wrap=0):
    if wrap:
        x, y = x % wrap, y % wrap
    n = (x * 374761393 + y * 668265263 + seed * 2246822519) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def noise(x, y, seed, wrap=0):
    """Smooth noise from 0 to 1, a value a whole number, tiling every `wrap`."""
    i, j = math.floor(x), math.floor(y)
    u, v = x - i, y - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    a = lattice(i, j, seed, wrap) * (1 - u) + lattice(i + 1, j, seed, wrap) * u
    b = lattice(i, j + 1, seed, wrap) * (1 - u) + lattice(i + 1, j + 1, seed, wrap) * u
    return a * (1 - v) + b * v


SIDE, SIZE, HIGH = 257, 256.0, 40.0


def track(x, z):
    """How far x, z is from the middle of the path."""
    return abs(x - (9 * math.sin(z / 23.0) + 4 * math.sin(z / 9.5 + 1)))


def height(x, z):
    swell = 5.0 * noise(x / 46.0 + 9, z / 46.0 + 9, 1) + 1.6 * noise(x / 15.0 + 40, z / 15.0 + 40, 2)
    # A row of hills to the north, round over their tops and lower again where the land ends.
    up, down = min(1.0, max(0.0, (-z - 45) / 60.0)), max(0.0, (-z - 98) / 30.0)
    rise = 24.0 * up * up * (3 - 2 * up) * (1 - 0.55 * down * down) * (0.35 + noise(x / 40.0 + 7, 3, 5))
    worn = 0.25 * max(0.0, 1 - track(x, z) / 3.0)
    return 2 + swell + rise - worn


def sown(x, z):
    """How thick the meadow is: 0 on the path, up to 1 in the hollows."""
    thick = 0.45 + 0.75 * noise(x / 17.0 + 80, z / 17.0 + 80, 3) + 0.25 * (noise(x / 4.0 + 90, z / 4.0 + 90, 4) - 0.5)
    edge = min(1.0, max(0.0, (track(x, z) - 1.3) / 1.1))
    return max(0.0, min(1.0, thick)) * edge


def place(i, side):
    return -SIZE / 2 + i * SIZE / (side - 1)


def whole(value, high):
    return max(0, min(high, round(value * high)))


png("land.png", SIDE, SIDE, 16, 0, [
    b"".join(struct.pack(">H", whole(height(place(i, SIDE), place(j, SIDE)) / HIGH, 65535)) for i in range(SIDE))
    for j in range(SIDE)
])
png("track.png", SIDE, SIDE, 8, 0, [
    bytes(whole((2.4 - track(place(i, SIDE), place(j, SIDE))) / 1.4, 255) for i in range(SIDE)) for j in range(SIDE)
])
png("sown.png", 513, 513, 8, 0, [
    bytes(whole(sown(place(i, 513), place(j, 513)), 255) for i in range(513)) for j in range(513)
])


def tile(name, dark, light, seed, fine):
    rows = []
    for j in range(128):
        row = b""
        for i in range(128):
            t = 0.35 * noise(i / 5.12, j / 5.12, seed, 25) + 0.65 * noise(i / fine, j / fine, seed + 1, 128 // fine)
            row += bytes(round(a + (b - a) * t) for a, b in zip(dark, light))
        rows.append(row)
    png(name, 128, 128, 8, 2, rows)


tile("grass.png", (56, 82, 20), (138, 166, 52), 11, 2)
tile("earth.png", (122, 90, 58), (174, 138, 94), 21, 4)


class Plant:
    """A model of blades and petals: triangles whose corners have a normal and a colour."""

    def __init__(self):
        self.points, self.normals, self.colors, self.indices = [], [], [], []
        # What it is made of, and how many of its corners and indices, the first, are of bark.
        self.leaf, self.bark = "leaf", (0, 0)

    def corner(self, point, normal, color):
        long = math.sqrt(sum(n * n for n in normal)) or 1
        self.points.append(tuple(point))
        self.normals.append(tuple(n / long for n in normal))
        self.colors.append(tuple(color))
        return len(self.points) - 1

    def blade(self, root, turn, lean, tall, wide, colors, joints=2):
        """A blade from `root`, turned about up and leaning over as it rises, to a point."""
        side = (math.cos(turn), math.sin(turn))
        over = (-side[1], side[0])
        last = None
        for at in range(joints + 1):
            t = at / joints
            out, up = lean * t * t, tall * (t - 0.25 * lean / max(tall, 1e-6) * t * t)
            middle = (root[0] + over[0] * out, up, root[1] + over[1] * out)
            color = [a + (b - a) * t for a, b in zip(*colors)]
            normal = (over[0] * -0.5, 1, over[1] * -0.5)
            if at == joints:
                tip = self.corner(middle, normal, color)
                self.indices += [last[0], last[1], tip]
                return
            half = wide * (1 - 0.55 * t) / 2
            pair = [
                self.corner(
                    (middle[0] + side[0] * half * s, up, middle[2] + side[1] * half * s),
                    (normal[0] + side[0] * 0.4 * s, 1, normal[2] + side[1] * 0.4 * s), color)
                for s in (-1, 1)
            ]
            if last:
                self.indices += [last[0], last[1], pair[1], last[0], pair[1], pair[0]]
            last = pair

    def sheet(self, rows, colors):
        """A bent sheet through `rows` of points, each with its row's colours; a row of one
        point is a tip. Its corners' normals are the sheet's own, smooth."""
        def less(a, b):
            return [m - n for m, n in zip(a, b)]

        def cross(a, b):
            return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])

        numbers = []
        for j, row in enumerate(rows):
            under, over = rows[max(j - 1, 0)], rows[min(j + 1, len(rows) - 1)]
            made = []
            for i, point in enumerate(row):
                t = i / max(len(row) - 1, 1)
                at = lambda other: other[round(t * (len(other) - 1))]
                wide = row if len(row) > 1 else (under if len(under) > 1 else over)
                n = min(i, len(wide) - 1)
                along = less(wide[min(n + 1, len(wide) - 1)], wide[max(n - 1, 0)])
                made.append(self.corner(point, cross(less(at(over), at(under)), along), colors[j][min(i, len(colors[j]) - 1)]))
            numbers.append(made)
        for a, b in zip(numbers, numbers[1:]):
            if len(b) == 1:
                self.indices += [n for i in range(len(a) - 1) for n in (a[i], b[0], a[i + 1])]
            elif len(a) == 1:
                self.indices += [n for i in range(len(b) - 1) for n in (a[0], b[i], b[i + 1])]
            else:
                for i in range(len(a) - 1):
                    self.indices += [a[i], b[i], b[i + 1], a[i], b[i + 1], a[i + 1]]

    def write(self, name):
        corners, indices = self.bark
        parts = [("bark", 0, corners, self.indices[:indices])] if corners else []
        parts.append((self.leaf, corners, len(self.points), self.indices[indices:]))
        blob, views, accessors, drawn = b"", [], [], []

        def add(data, kind, count, shape, stride={}, **more):
            nonlocal blob
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), **stride})
            accessors.append({"bufferView": len(views) - 1, "componentType": kind, "count": count, "type": shape, **more})
            blob += data + b"\0" * (-len(data) % 4)
            return len(accessors) - 1

        for at, (_, first, last, these) in enumerate(parts):
            points, count = self.points[first:last], last - first
            low, high = ([f(round(p[a], 4) for p in points) for a in range(3)] for f in (min, max))
            pack = lambda how, rows: b"".join(struct.pack(how, *row) for row in rows)
            drawn.append({"attributes": {
                "POSITION": add(pack("<3f", ((round(n, 4) for n in p) for p in points)), 5126, count, "VEC3", min=low, max=high),
                "NORMAL": add(pack("<4b", ((*(round(n * 127) for n in p), 0) for p in self.normals[first:last])), 5120, count, "VEC3", {"byteStride": 4}, normalized=True),
                "COLOR_0": add(pack("<4B", ((*(whole(c, 255) for c in p), 255) for p in self.colors[first:last])), 5121, count, "VEC4", {"byteStride": 4}, normalized=True),
            }, "indices": add(struct.pack(f"<{len(these)}H", *(n - first for n in these)), 5123, len(these), "SCALAR"), "material": at})
        text = json.dumps({
            "asset": {"version": "2.0", "generator": "fixtures/sward/art/make.py"},
            "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": name}],
            "meshes": [{"primitives": drawn}],
            "materials": [{"name": of, "doubleSided": True,
                           "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 0.85}} for of, *_ in parts],
            "accessors": accessors, "bufferViews": views,
            "buffers": [{"byteLength": len(blob)}],
        }, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        with open(os.path.join(HERE, name + ".glb"), "wb") as out:
            out.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
            out.write(struct.pack("<I4s", len(text), b"JSON") + text)
            out.write(struct.pack("<I4s", len(blob), b"BIN\0") + blob)


# Colours in linear light, from a blade's root to its tip.
DEEP = ((0.035, 0.08, 0.010), (0.20, 0.40, 0.045))
FRESH = ((0.05, 0.11, 0.014), (0.36, 0.56, 0.07))
RIPE = ((0.06, 0.12, 0.014), (0.50, 0.56, 0.10))
# What is only seen far off is of one brightness, near the ground's: no dark specks.
EVEN = ((0.13, 0.22, 0.035), (0.21, 0.33, 0.05))
LIGHT = ((0.15, 0.24, 0.035), (0.26, 0.38, 0.06))
STRAW = ((0.09, 0.14, 0.025), (0.74, 0.62, 0.22))


def tuft(name, seed, blades, spread, tall, wide, lean, colors, joints=2):
    """`blades` blades from a round of `spread` metres, each its own height and lean."""
    dice, plant = Dice(seed), Plant()
    for at in range(blades):
        a, r = dice.among(0, math.tau), spread * math.sqrt(dice.next())
        shade = dice.among(0.82, 1.18)
        plant.blade((math.cos(a) * r, math.sin(a) * r), dice.among(0, math.tau), dice.among(*lean),
                    dice.among(*tall), dice.among(*wide),
                    [[c * shade for c in color] for color in colors[at % len(colors)]], joints)
    plant.write(name)


def frame(lean, turn):
    """The way a head faces, leaning `lean` from up toward `turn`, and two ways across it."""
    up = (math.sin(lean) * math.cos(turn), math.cos(lean), math.sin(lean) * math.sin(turn))
    out = (math.cos(lean) * math.cos(turn), -math.sin(lean), math.cos(lean) * math.sin(turn))
    return up, out, (-math.sin(turn), 0.0, math.cos(turn))


def stand(middle, axes, a, out, up):
    """The point `out` from a head's middle at `a` round it and `up` along the way it faces."""
    face, first, second = axes
    x, z = math.cos(a) * out, math.sin(a) * out
    return tuple(m + first[k] * x + second[k] * z + face[k] * up for k, m in enumerate(middle))


def shaded(color, by):
    return [min(1.0, c * by) for c in color]


def between(a, b, t):
    return [m + (n - m) * t for m, n in zip(a, b)]


def petal(plant, middle, axes, a, long, wide, open_, kind, rows, across, dice):
    """One petal: from the heart out along a curve that bends more than once, its edges raised,
    round at its end. `open_` is 1 for a flower wide open and 0 for one still shut."""
    lift = dice.among(-0.08, 0.08)
    out, up, reach, height, colors, points = 0.0, 0.0, [], [], [], []
    for j in range(rows + 1):
        t = j / rows
        reach.append(out)
        height.append(up)
        # Steep at the heart, flatter outward, and turned down or in again at the end.
        steep = kind["steep"][0] * (1 - t) + kind["steep"][1] * t + kind["steep"][2] * t * t
        angle = min(1.5, steep * open_ + 1.45 * (1 - open_) + lift)
        out += math.cos(angle) * long / rows
        up += math.sin(angle) * long / rows
    def along(of, t):
        at = min(int(t * rows), rows - 1)
        return of[at] + (of[at + 1] - of[at]) * (t * rows - at)

    for j in range(rows + 1):
        row, tones = [], []
        for i in range(across + 1 if j else 1):
            # Round at its end: its edges are shorter than its middle.
            s = 2 * i / across - 1 if j else 0
            t = j / rows * (1 - kind["round"] * s * s)
            half = wide * (kind["claw"] + (1 - kind["claw"]) * math.sin(min(1.0, j / rows / kind["full"]) * math.pi / 2))
            half *= 1 - kind["taper"] * max(0.0, (j / rows - kind["full"]) / (1 - kind["full"]))
            near = max(0.0, 1 - t / kind["heart"])
            tone = shaded(between(kind["color"], kind["dark"], min(1.0, near * 1.6)), (0.80 + 0.26 * t) * (0.92 + 0.10 * abs(s)))
            gone = max(along(reach, t), long * 0.10)
            # Laid round the head, so wide petals lap one another and do not cross.
            turned, away = a + math.atan2(half * s, gone), math.hypot(gone, half * s * 0.8)
            wave = kind["wave"] * long * math.sin(s * 4 + a * 3) * t
            row.append(stand(middle, axes, turned, away, along(height, t) + kind["cup"] * half * s * s * t + wave))
            tones.append(tone)
        points.append(row)
        colors.append(tones)
    plant.sheet(points, colors)


def heart(plant, middle, axes, size, high, sides, colors):
    """A round boss in a flower's middle: a ring at its foot, one at its shoulder, its top."""
    rings = []
    for out, up, color in ((1.0, 0.0, colors[0]), (0.8, 0.7, colors[1])):
        rings.append([
            plant.corner(stand(middle, axes, math.tau * n / sides, size * out, high * up),
                         [p - m for p, m in zip(stand(middle, axes, math.tau * n / sides, size, high * (up + 0.2)), middle)],
                         color) for n in range(sides)])
    top = plant.corner(stand(middle, axes, 0, 0, high), axes[0], colors[1])
    for n in range(sides):
        a, b = rings[0][n], rings[0][(n + 1) % sides]
        c, d = rings[1][n], rings[1][(n + 1) % sides]
        plant.indices += [a, c, d, a, d, b, c, top, d]


def stem(plant, root, middle, wide, bend, color, joints):
    """A three-sided stalk (one flat one at the levels) from `root` to a head, bowed by `bend`."""
    sides, rows = (3 if joints > 2 else 2), []
    for j in range(joints + 1):
        t = j / joints
        bow = math.sin(t * math.pi) * bend
        centre = (root[0] + (middle[0] - root[0]) * t * t + bow, middle[1] * t, root[1] + (middle[2] - root[1]) * t * t - bow)
        tone = shaded(color, 0.55 + 0.45 * t)
        rows.append([
            plant.corner((centre[0] + math.cos(math.tau * n / sides) * wide / 2, centre[1],
                          centre[2] + math.sin(math.tau * n / sides) * wide / 2),
                         (math.cos(math.tau * n / sides), 0.3, math.sin(math.tau * n / sides)), tone)
            for n in range(sides)])
    for low, high in zip(rows, rows[1:]):
        for n in range(sides if sides > 2 else 1):
            m = (n + 1) % sides
            plant.indices += [low[n], high[n], high[m], low[n], high[m], low[m]]


STALK = (0.11, 0.24, 0.035)
LEAVES = ((0.035, 0.085, 0.012), (0.15, 0.32, 0.045))
POPPY = {
    "petals": 4, "far": 4, "rows": (5, 3, 1), "rings": 2, "across": 4, "size": (0.036, 0.052), "wide": 0.98, "steep": (1.30, 0.62, -0.55), "claw": 0.30, "full": 0.70, "round": 0.24, "taper": 0.22,
    "cup": 0.26, "wave": 0.045, "heart": 0.52, "color": (0.80, 0.045, 0.012), "dark": (0.045, 0.004, 0.012),
    "boss": (0.17, 0.26, 8, ((0.02, 0.02, 0.02), (0.13, 0.20, 0.06))), "shut": 0.35,
}
DAISY = {
    "petals": 14, "far": 5, "rows": (3, 2, 1), "rings": 1, "across": 2, "size": (0.020, 0.028), "wide": 0.17, "steep": (0.55, -0.05, -0.55), "claw": 0.55, "full": 0.6, "round": 0.10, "taper": 0.45,
    "cup": 0.35, "wave": 0.0, "heart": 0.30, "color": (0.80, 0.80, 0.76), "dark": (0.52, 0.56, 0.34),
    "boss": (0.40, 0.26, 9, ((0.12, 0.22, 0.03), (0.80, 0.48, 0.03))), "shut": 0.25,
}
BELL = {
    "petals": 5, "far": 3, "rows": (4, 2, 1), "rings": 1, "across": 2, "size": (0.026, 0.036), "wide": 0.44, "steep": (1.55, 1.2, -1.5), "claw": 0.62, "full": 0.55, "round": 0.32, "taper": 0.45,
    "cup": -0.12, "wave": 0.0, "heart": 0.75, "color": (0.27, 0.23, 0.80), "dark": (0.10, 0.06, 0.38),
    "boss": (0.10, 0.75, 5, ((0.55, 0.50, 0.55), (0.80, 0.75, 0.45))), "shut": 0.3,
}


def flowers(name, seed, heads, tall, kind, lean, leaves):
    """A few stems of one flower, each head its own size, shade, way it faces and how far it is
    open, some in bud; and its two levels of fewer triangles, the same heads in the same places."""
    for level, (rows, across, joints) in enumerate(zip(kind["rows"], (kind["across"], kind["across"] // 2, 1), (4, 2, 1))):
        plant = Plant()
        for head in range(heads):
            dice = Dice(seed * 1000 + head)
            a, r, up = dice.among(0, math.tau), 0.17 * math.sqrt(dice.next()), dice.among(*tall)
            root = (math.cos(a) * r, math.sin(a) * r)
            tips, faces = dice.among(*lean), dice.among(0, math.tau)
            middle = (root[0] + math.cos(faces) * up * 0.22 * tips, up, root[1] + math.sin(faces) * up * 0.22 * tips)
            axes = frame(tips, faces)
            size, shade, bend = dice.among(*kind["size"]), dice.among(0.72, 1.12), dice.among(-0.03, 0.03)
            shut = dice.next()
            open_ = dice.among(0.35, 0.6) if shut < kind["shut"] else dice.among(0.88, 1.08)
            stem(plant, root, middle, (0.0045, 0.006, 0.009)[level], bend, STALK, joints)
            dress = {**kind, "color": shaded(kind["color"], shade), "dark": shaded(kind["dark"], shade)}
            many = min(kind["petals"], (99, 8, kind["far"])[level])
            ripe = Dice(seed * 1000 + head + 500)
            for n in range(many):
                around = math.tau * (n + ripe.among(-0.12, 0.12)) / many + a
                # Of petals in two rings the inner ones stand a little steeper and shorter.
                inner = n % kind["rings"]
                stretch = (1.0, 1.0, 1.12)[level] * (1 - 0.10 * inner) * ripe.among(0.92, 1.06)
                wide = kind["wide"] * (1 if many == kind["petals"] else kind["petals"] / many * 0.85)
                petal(plant, middle, axes, around, size * stretch, size * min(wide, 1.0) * stretch,
                      open_ - 0.12 * inner, dress, rows, across, ripe)
            out, high, sides, tones = kind["boss"]
            if level < 2:
                heart(plant, middle, axes, size * out, size * high, (sides, 5)[level], tones)
        dice = Dice(seed * 77)
        for _ in range((leaves, leaves // 2, 0)[level]):
            plant.blade((dice.among(-0.12, 0.12), dice.among(-0.12, 0.12)), dice.among(0, math.tau),
                        dice.among(0.05, 0.13), dice.among(0.10, 0.22), dice.among(0.022, 0.036),
                        [shaded(tone, dice.among(0.8, 1.2)) for tone in LEAVES], (4, 2, 1)[level])
        plant.write(f"{name}.lod{level}" if level else name)


tuft("turf", 1, 18, 0.30, (0.10, 0.22), (0.014, 0.024), (0.04, 0.14), (DEEP, FRESH, RIPE))
tuft("turf.lod1", 11, 14, 0.30, (0.10, 0.22), (0.022, 0.034), (0.04, 0.14), (DEEP, FRESH, RIPE), 1)
tuft("turf.lod2", 12, 9, 0.30, (0.10, 0.22), (0.036, 0.052), (0.04, 0.14), (DEEP, FRESH, RIPE), 1)
tuft("meadow", 2, 14, 0.24, (0.30, 0.55), (0.012, 0.022), (0.08, 0.30), (FRESH, DEEP, RIPE), 3)
tuft("meadow.lod1", 3, 10, 0.24, (0.30, 0.55), (0.018, 0.030), (0.08, 0.30), (FRESH, DEEP, RIPE), 2)
tuft("meadow.lod2", 13, 8, 0.24, (0.30, 0.55), (0.032, 0.048), (0.08, 0.30), (FRESH, DEEP, RIPE), 1)
tuft("broad", 4, 9, 0.10, (0.12, 0.24), (0.05, 0.085), (0.12, 0.26), (DEEP, FRESH), 3)
tuft("seeds", 5, 9, 0.16, (0.55, 0.85), (0.014, 0.022), (0.10, 0.34), (STRAW, STRAW, FRESH), 3)
flowers("daisy", 6, 5, (0.20, 0.38), DAISY, (0.05, 0.75), 7)
flowers("poppy", 7, 5, (0.32, 0.52), POPPY, (0.15, 1.15), 7)
flowers("bells", 8, 6, (0.18, 0.42), BELL, (0.5, 1.5), 6)
tuft("clump", 9, 26, 0.60, (0.26, 0.48), (0.045, 0.075), (0.10, 0.32), (EVEN, LIGHT, EVEN), 1)
tuft("swathe", 10, 40, 1.60, (0.30, 0.56), (0.11, 0.19), (0.12, 0.36), (EVEN, LIGHT), 1)


BARK = (0.10, 0.075, 0.05)


def tree(name, seed, clouds, trunk, leaves, leaf):
    """A tree or a bush: a trunk of `trunk` metres that forks into its `clouds` (each a middle
    and a size of leaves), and the leaves of those, small bent sheets lit as the round of the
    cloud they are on, darker within and beneath; with two levels of fewer and larger leaves."""
    for level, part in enumerate((1.0, 0.36, 0.12)):
        dice, plant = Dice(seed), Plant()
        for middle, size in clouds if trunk else ():
            fork = (middle[0] * 0.12, trunk, middle[2] * 0.12)
            points, wide = [(0, -0.3, 0), fork, middle], (0.17, 0.12, 0.03)
            sides, rings = (5, 4, 3)[level], []
            for point, r in zip(points, wide):
                rings.append([plant.corner((point[0] + math.cos(math.tau * n / sides) * r, point[1],
                                            point[2] + math.sin(math.tau * n / sides) * r),
                                           (math.cos(math.tau * n / sides), 0.2, math.sin(math.tau * n / sides)), BARK)
                              for n in range(sides)])
            for low, high in zip(rings, rings[1:]):
                for n in range(sides):
                    m = (n + 1) % sides
                    plant.indices += [low[n], high[n], high[m], low[n], high[m], low[m]]
        plant.leaf, plant.bark = "foliage", (len(plant.points), len(plant.indices))
        whole = sum(size[0] * size[2] for _, size in clouds)
        for middle, size in clouds:
            for _ in range(round(leaves * part * size[0] * size[2] / whole)):
                up, a = dice.among(-0.75, 1), dice.among(0, math.tau)
                flat = math.sqrt(1 - up * up)
                way, r = (math.cos(a) * flat, up, math.sin(a) * flat), dice.among(0.72, 1.06)
                at = [m + s * w * r for m, s, w in zip(middle, size, way)]
                # Hanging, turned any way about up, half facing out.
                spin, wide = dice.among(0, math.tau), leaf * dice.among(0.7, 1.3) / math.sqrt(part) * 0.95
                along = (math.cos(spin) * 0.8, dice.among(-0.7, 0.1), math.sin(spin) * 0.8)
                side = (-math.sin(spin) * 0.42, dice.among(-0.25, 0.25), math.cos(spin) * 0.42)
                shade = dice.among(0.75, 1.2) * (0.42 + 0.58 * (r - 0.72) / 0.34) * (0.72 + 0.28 * up)
                tone = shaded(between((0.075, 0.16, 0.022), (0.20, 0.30, 0.045), dice.next()), max(shade, 0.2))
                normal = [w + n * 0.35 for w, n in zip(way, (0, 1, 0))]
                ends = [plant.corner([p + (along[k] * u + side[k] * v) * wide for k, p in enumerate(at)], normal,
                                     shaded(tone, 1 + 0.15 * u)) for u, v in ((-0.5, 0), (0.05, -1), (0.6, 0), (0.05, 1))]
                plant.indices += [ends[0], ends[1], ends[2], ends[0], ends[2], ends[3]]
        plant.write(f"{name}.lod{level}" if level else name)


tree("tree", 21, [((0.3, 5.2, 0.1), (2.3, 1.9, 2.2)), ((-1.7, 4.0, 0.7), (1.6, 1.2, 1.6)), ((1.6, 3.9, -1.1), (1.7, 1.2, 1.5)),
                  ((0.1, 6.9, -0.3), (1.4, 1.2, 1.4)), ((0.4, 4.1, 1.7), (1.5, 1.1, 1.3))], 2.2, 2600, 0.30)
tree("bush", 22, [((0, 0.9, 0), (1.5, 1.0, 1.1)), ((1.4, 0.7, 0.3), (1.1, 0.85, 1.0)), ((-1.3, 0.75, -0.2), (1.2, 0.9, 1.0))],
     0, 1100, 0.20)


def row(name, seed, marks, apart, stray, sizes):
    """Places along a line through `marks` (x, z) every `apart` metres or so, upright on the land."""
    dice, lines = Dice(seed), ["# x y z, turn x y z w, size: written by make.py"]
    for (x0, z0), (x1, z1) in zip(marks, marks[1:]):
        long, at = math.hypot(x1 - x0, z1 - z0), 0.0
        while at < long:
            t = at / long
            x, z = (a + (b - a) * t + dice.among(-stray, stray) for a, b in ((x0, x1), (z0, z1)))
            half, size = dice.among(0, math.pi), dice.among(*sizes)
            lines.append(f"{x:.2f} {height(x, z) - 0.1:.2f} {z:.2f}  0 {math.sin(half):.4f} 0 {math.cos(half):.4f}  {size:.2f}")
            at += apart * dice.among(0.6, 1.5)
    with open(os.path.join(HERE, name), "w") as out:
        out.write("\n".join(lines) + "\n")


row("trees.places", 31, [(-122, -84), (-70, -96), (-18, -92)], 7.5, 2.0, (0.75, 1.35))
row("bushes.places", 32, [(-124, -82), (-70, -94), (-16, -90), (34, -76), (120, -88)], 3.0, 0.7, (0.75, 1.3))
