"""Writes Embers' models as glTF 2.0 files, each with its buffer written into it as
base64, so a file is the whole model and its text is what git keeps, and its pictures:

  arena.png    the arena's ground: 64 by 64 heights of 16-bit grey over 26 metres, flat
               but for a round rise 1.5 high towards each near corner, where an
               ember stands on top (arena.ground.toml reads it, white at 1.5 metres)
  flags.png    the ground's paving, four metres of slate flagstones that tile
  rubble.png   the rubble heaped on the rises' flanks, two metres that tile
  sky.png      the sky all round (equirectangular: +x in the middle, -z a quarter of the
               way in, the zenith at the top): blue hour, stars, and an aurora in the north,
               dithered so its gradients show no bands
  hero.gltf    the one you steer, 1.6 high about its middle, facing +z (its visor)
  warden.gltf  what chases you, 1.6 high about its middle
  warden_eyes.gltf  the two eyes at +z; scene Emission lights them and the ember
  ember.gltf   what you gather: a glowing eight-sided stone 0.5 across

The walls, pillars and crates are the engine's box, drawn in stone, iron and wood by
../stone.wgsl. Every picture here is worked out from numbers: no file is read.
Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import os
import math
import struct
import zlib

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


def prism(cx, cz, y0, y1, r0, r1, sides, depth=1.0, turn=0.0):
    """An upright prism of `sides` flat faces from radius r0 at y0 to r1 at y1 (a cone's
    frustum when they differ), squashed along z by `depth`, with its caps."""
    ring = lambda y, r: [(round(cx + r * math.sin(turn + 2 * math.pi * k / sides), 5), y,
                          round(cz + depth * r * math.cos(turn + 2 * math.pi * k / sides), 5)) for k in range(sides)]
    low, high = ring(y0, r0), ring(y1, r1)

    def face(corners, outward):
        """The corners wound anticlockwise seen from `outward`, with their normal."""
        a, b, c = corners[0], corners[1], corners[2]
        u = [b[i] - a[i] for i in range(3)]
        v = [c[i] - a[i] for i in range(3)]
        n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
        if sum(n[i] * outward[i] for i in range(3)) < 0:
            corners, n = list(reversed(corners)), [-x for x in n]
        size = math.sqrt(sum(x * x for x in n)) or 1
        return (tuple(round(x / size, 6) for x in n), corners)

    faces = []
    for k in range(sides):
        a, b, c, d = low[k], low[(k + 1) % sides], high[(k + 1) % sides], high[k]
        middle = [(a[i] + b[i] + c[i] + d[i]) / 4 for i in range(3)]
        faces.append(face([a, b, c, d], (middle[0] - cx, 0, middle[2] - cz)))
    faces.append(face(high, (0, 1, 0)))
    faces.append(face(low, (0, -1, 0)))
    return faces


def stone(r):
    """An octahedron of radius r: eight triangles, each with its own flat normal."""
    k = round(1 / 3**0.5, 6)
    faces = []
    for sx in (1, -1):
        for sy in (1, -1):
            for sz in (1, -1):
                a, b, c = (sx * r, 0, 0), (0, sy * r, 0), (0, 0, sz * r)
                # Wind each face anticlockwise seen from outside.
                corners = [a, b, c] if sx * sy * sz > 0 else [a, c, b]
                faces.append(((sx * k, sy * k, sz * k), corners))
    return faces


def write(name, parts):
    """parts: a list of (colour as linear RGBA, glow as linear RGB, faces), with an optional
    fourth, the roughness (0.8 left out). One primitive a colour."""
    blob = b""
    accessors, views, primitives, materials = [], [], [], []
    for part in parts:
        colour, glow, faces = part[:3]
        rough = part[3] if len(part) > 3 else 0.8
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
        material = {"pbrMetallicRoughness": {"baseColorFactor": colour, "metallicFactor": 0, "roughnessFactor": rough}}
        if glow:
            material["emissiveFactor"] = glow
        materials.append(material)
        a = len(accessors)
        primitives.append({"attributes": {"POSITION": a - 3, "NORMAL": a - 2}, "indices": a - 1,
                           "material": len(materials) - 1})
    gltf = {
        "asset": {"version": "2.0", "generator": "embers/art/make.py"},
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


# The hero: a pale frost-blue cloak that reads against the dark stone, a deep hood with a
# teal visor, an ember-orange scarf and a small lantern at the hip: the one warm thing it
# carries, as the embers are the arena's.
FROST, HOOD, SCARF, BOOT = [0.42, 0.56, 0.70, 1], [0.035, 0.07, 0.11, 1], [0.75, 0.22, 0.04, 1], [0.03, 0.035, 0.05, 1]
write("hero", [
    (FROST, None, prism(0, 0, -0.62, 0.30, 0.36, 0.22, 8, depth=0.75, turn=math.pi / 8), 0.7),  # cloak
    (BOOT, None, box(-0.17, -0.8, -0.09, -0.04, -0.6, 0.1) + box(0.04, -0.8, -0.09, 0.17, -0.6, 0.1), 0.9),  # boots
    (SCARF, None, prism(0, 0, 0.24, 0.38, 0.25, 0.23, 8, depth=0.85, turn=math.pi / 8)
     + box(0.06, -0.05, 0.12, 0.16, 0.30, 0.2), 0.85),  # scarf and its tail
    (HOOD, None, prism(0, 0, 0.36, 0.8, 0.22, 0.12, 6, depth=1.0, turn=math.pi / 6), 0.9),  # hood
    ([0.05, 0.05, 0.05, 1], [0.2, 0.9, 1.0], box(-0.13, 0.52, 0.16, 0.13, 0.62, 0.22)),  # visor
    ([0.06, 0.05, 0.04, 1], None, box(0.27, -0.32, -0.06, 0.39, -0.29, 0.06), 0.5),  # lantern cap
    ([1.0, 0.5, 0.12, 1], [1.0, 0.45, 0.08], box(0.28, -0.46, -0.05, 0.38, -0.32, 0.05)),  # lantern
])
# A warden: an obsidian shape, broad at the shoulders and narrowing to nothing at its foot,
# so it reads as a hovering thing; two horns, a cracked chest that smoulders.
OBSIDIAN = [0.018, 0.02, 0.03, 1]
write("warden", [
    (OBSIDIAN, None, prism(0, 0, -0.8, 0.32, 0.12, 0.42, 7, depth=0.8, turn=math.pi), 0.55),  # body
    # The shoulders stop short of the head's back: two faces in one plane are a tie each
    # graphics backend breaks its own way, so no two faces of a model share a plane.
    (OBSIDIAN, None, box(-0.48, 0.18, -0.21, 0.48, 0.38, 0.2), 0.55),  # shoulders
    ([0.03, 0.03, 0.045, 1], None, box(-0.25, 0.32, -0.22, 0.25, 0.7, 0.29)
     + box(-0.26, 0.62, -0.06, -0.18, 0.9, 0.04) + box(0.18, 0.62, -0.06, 0.26, 0.9, 0.04), 0.45),  # head, horns
    ([0.3, 0.03, 0.01, 1], [0.55, 0.06, 0.0], box(-0.05, -0.15, 0.27, 0.05, 0.16, 0.31)),  # chest crack
])
write("warden_eyes", [
    ([0, 0, 0, 1], None, box(-0.2, 0.46, 0.285, -0.07, 0.53, 0.32) + box(0.07, 0.46, 0.285, 0.2, 0.53, 0.32)),
])
write("ember", [([1.0, 0.55, 0.1, 1], None, stone(0.25))])


# The ground: flat, with a round rise towards each near corner, 1.5 high and 3.5 across its
# foot each way, a cosine's hump. Integers only reach the file.
SIDE, SIZE, HIGH = 64, 26.0, 1.5
RISES = [(-7.0, 9.0), (7.0, 9.0)]


def height(x, z):
    """Metres at x, z metres from the middle."""
    total = 0.0
    for cx, cz in RISES:
        far = math.hypot(x - cx, z - cz)
        if far < 3.5:
            total += HIGH * (1 + math.cos(math.pi * far / 3.5)) / 2
    return min(total, HIGH)


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


rows = b""
for j in range(SIDE):
    rows += b"\0"
    for i in range(SIDE):
        x = -SIZE / 2 + i * SIZE / (SIDE - 1)
        z = -SIZE / 2 + j * SIZE / (SIDE - 1)
        rows += struct.pack(">H", round(height(x, z) / HIGH * 65535))
png = b"\x89PNG\r\n\x1a\n"
png += chunk(b"IHDR", struct.pack(">IIBBBBB", SIDE, SIDE, 16, 0, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(rows, 9))
png += chunk(b"IEND", b"")
with open(os.path.join(HERE, "arena.png"), "wb") as out:
    out.write(png)


# The pictures: 8-bit RGB, each worked out a pixel at a time.
# A 4 by 4 ordered dither: what a picture of slow gradients adds before rounding, so a
# level's step is spread over pixels and does not show as a band.
BAYER = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]


def picture(name, width, high, pixel, dither=False):
    rows = bytearray()
    for j in range(high):
        rows.append(0)
        for i in range(width):
            spread = (BAYER[j % 4][i % 4] + 0.5) / 16 - 0.5 if dither else 0
            rows += bytes(max(0, min(255, math.floor(v + spread + 0.5))) for v in pixel(i, j))
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, high, 8, 2, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")
    with open(os.path.join(HERE, name), "wb") as out:
        out.write(data)


def hashed(i, j, seed=0):
    """A number from 0 to 1 for a whole-number place: the same on every machine."""
    n = (i * 374761393 + j * 668265263 + seed * 2147483647) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def noise(x, y, period, seed=0):
    """Smooth value noise that repeats every `period` units each way."""
    i, j = math.floor(x), math.floor(y)
    fx, fy = x - i, y - j
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    at = lambda a, b: hashed(a % period, b % period, seed)
    top = at(i, j) + (at(i + 1, j) - at(i, j)) * fx
    bottom = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * fx
    return top + (bottom - top) * fy


def mix(a, b, t):
    return [a[k] + (b[k] - a[k]) * t for k in range(3)]


# Flagstones: four courses a tile, each cut into stones of one to two metres, staggered;
# a stone's own shade, a fine grain, a dark joint and a worn lighter lip along it.
FLAG_SIDE, COURSES = 256, 4
SLATE, JOINT = (78, 88, 102), (30, 35, 44)
cuts = []
for row in range(COURSES):
    at, places = hashed(row, 7) * 64, []
    while at < FLAG_SIDE + hashed(row, 9) * 64:
        places.append(at)
        at += 64 + hashed(row, len(places)) * 64
    cuts.append([c % FLAG_SIDE for c in places])


def flag(i, j):
    row = j * COURSES // FLAG_SIDE
    y = j - row * FLAG_SIDE // COURSES
    ends = sorted(cuts[row])
    # The stone this pixel is on and how far it is from that stone's sides.
    left = max([c for c in ends if c <= i] or [ends[-1] - FLAG_SIDE])
    right = min([c for c in ends if c > i] or [ends[0] + FLAG_SIDE])
    edge = min(i - left, right - i, y, FLAG_SIDE // COURSES - 1 - y)
    one = hashed(row, int(left) % FLAG_SIDE, 3)
    grain = noise(i / 8, j / 8, FLAG_SIDE // 8, 1) * 0.6 + noise(i / 3, j / 3, FLAG_SIDE // 3 + 1, 2) * 0.4
    shade = 0.78 + 0.32 * one + 0.22 * (grain - 0.5)
    colour = [c * shade for c in mix(SLATE, (70, 92, 104), one * 0.6)]
    if edge < 1:
        return JOINT
    if edge < 3:
        return mix(colour, (120, 134, 150), 0.25)
    return colour


picture("flags.png", FLAG_SIDE, FLAG_SIDE, flag)

# Rubble: cobbles heaped on the rises' flanks, so they read as cairns of stone. Each pixel
# is on the nearest of a few dozen stones scattered over a tile that repeats; where two
# stones are nearly as near, a dark gap between them.
RUBBLE_SIDE, STONES = 128, 36
seeds = [(hashed(k, 1, 8) * RUBBLE_SIDE, hashed(k, 2, 8) * RUBBLE_SIDE) for k in range(STONES)]


def rubble(i, j):
    near = []
    for k, (sx, sy) in enumerate(seeds):
        dx = (i - sx + RUBBLE_SIDE / 2) % RUBBLE_SIDE - RUBBLE_SIDE / 2
        dy = (j - sy + RUBBLE_SIDE / 2) % RUBBLE_SIDE - RUBBLE_SIDE / 2
        near.append((math.hypot(dx, dy), k))
    near.sort()
    (first, k), (second, _) = near[0], near[1]
    if second - first < 1.6:
        return (18, 21, 27)
    tone = 0.75 + 0.35 * hashed(k, 3, 8)
    lit = 1.0 + 0.25 * (1 - min(1.0, first / 9)) * (0.6 + 0.4 * noise(i / 6, j / 6, RUBBLE_SIDE // 6 + 1, 9))
    return [c * tone * lit for c in mix((66, 74, 86), (82, 96, 104), hashed(k, 4, 8))]


picture("rubble.png", RUBBLE_SIDE, RUBBLE_SIDE, rubble)
# The sky: blue hour. Near black overhead, a cold teal glow along the horizon, stars, and
# an aurora's curtains over the north, behind the far gate.
SKY_W, SKY_H = 1024, 512
ZENITH, HORIZON, GLOW, BELOW = (4, 6, 14), (22, 38, 58), (40, 74, 92), (8, 10, 16)
AURORA_LOW, AURORA_HIGH = (60, 235, 175), (70, 120, 230)


def sky(i, j):
    u = (i + 0.5) / SKY_W
    e = (0.5 - (j + 0.5) / SKY_H) * math.pi  # the elevation, in radians
    if e < 0:
        return mix(HORIZON, BELOW, min(1.0, -e / 0.25) ** 0.6)
    c = mix(HORIZON, ZENITH, math.sin(e) ** 0.55)
    north = math.cos((u - 0.25) * 2 * math.pi) * 0.5 + 0.5
    c = mix(c, GLOW, math.exp(-e / 0.06) * (0.4 + 0.6 * north) * 0.7)
    across = (u - 0.25 + 0.5) % 1.0 - 0.5
    reach = math.exp(-(across / 0.17) ** 2)
    if reach > 0.01:
        x = u * 2 * math.pi
        edge = 0.16 + 0.05 * math.sin(x * 3 + 1.3) + 0.025 * math.sin(x * 9 + 0.4)
        h = e - edge
        if h > -0.06:
            low = math.exp(-(h / 0.02) ** 2) if h < 0 else 1.0
            rays = 0.55 + 0.45 * math.sin(x * 70 + 4 * math.sin(x * 11)) * math.sin(x * 23 + 1.7)
            k = reach * low * math.exp(-max(h, 0) / 0.16) * (0.45 + 0.55 * rays)
            tint = mix(AURORA_LOW, AURORA_HIGH, min(1.0, max(h, 0) / 0.3))
            c = [c[n] + tint[n] * k * 0.85 for n in range(3)]
    r = hashed(i, j, 6)
    if r > 0.9965 and e > 0.12:
        b = (r - 0.9965) / 0.0035 * min(1.0, (e - 0.12) / 0.4)
        c = [v + 170 * b for v in c]
    return c


picture("sky.png", SKY_W, SKY_H, sky, dither=True)
