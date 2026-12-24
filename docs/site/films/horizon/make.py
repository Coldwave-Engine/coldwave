#!/usr/bin/env python3
"""Writes the models of Frozen Horizon into art/: `python3 make.py` (numpy; the same bytes
each time).

Everything is placed by where it is seen: a pixel of the picture, 1280 by 720, and how far
off it stands. The eye is 1.6 metres over the ice and looks level, a metre a thousand metres
off is one pixel, so a thing on the ice at row y is 1600 / (y - 360) metres away. What was
measured from the first film of this place (stars, cracks, the shore's line) is measured.json;
NOTES.md says how."""
import json
import math
import os
import struct

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.join(HERE, "art")
EYE, LENS = 1.6, 1000.0
SEEN = json.load(open(os.path.join(HERE, "measured.json")))


# ---------------------------------------------------------------- the tools

def spot(x, y, far):
    """The place seen at the pixel (x, y) when it is `far` metres off."""
    x, y, far = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float), np.asarray(far, float))
    return np.stack([(x - 640) / LENS * far, EYE + (360 - y) / LENS * far, -far], -1)


def on_ice(x, y):
    """The place on the ice seen at the pixel (x, y), y under the horizon."""
    return spot(x, y, EYE * LENS / (np.asarray(y, float) - 360))


def chance(i, seed):
    """Numbers from 0 to 1 that belong to whole numbers (..., n)."""
    h = np.full(i.shape[:-1], (seed * 0x9E3779B1) & 0xFFFFFFFF, np.uint64)
    for k in range(i.shape[-1]):
        h = ((h ^ (i[..., k].astype(np.int64) & 0xFFFFFFFF).astype(np.uint64)) * np.uint64(0x85EBCA77)) & np.uint64(0xFFFFFFFF)
        h ^= h >> np.uint64(15)
        h = (h * np.uint64(0xC2B2AE3D)) & np.uint64(0xFFFFFFFF)
        h ^= h >> np.uint64(13)
    return h.astype(float) / 4294967296.0


def noise(p, seed):
    """Smooth noise from 0 to 1 at points (..., n)."""
    p = np.asarray(p, float)
    i = np.floor(p).astype(np.int64)
    f = p - i
    u = f * f * f * (f * (f * 6 - 15) + 10)
    total = 0
    for corner in range(1 << p.shape[-1]):
        bits = np.array([corner >> k & 1 for k in range(p.shape[-1])])
        total = total + chance(i + bits, seed) * np.prod(np.where(bits, u, 1 - u), -1)
    return total


def cloud(p, seed, octaves=4):
    """Noise of several sizes, about 0, within -1 to 1."""
    p = np.asarray(p, float)
    out, size, whole = 0, 1.0, 0
    for k in range(octaves):
        out = out + size * (noise(p * 2.03 ** k + 17.3 * k, seed + k) - 0.5) * 2
        whole += size
        size *= 0.5
    return out / whole


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def ease(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Mesh:
    def __init__(self):
        self.p, self.n, self.uv, self.uv2, self.c, self.f, self.count = [], [], [], [], [], [], 0

    def add(self, p, faces, n=(0, 0, 1), uv=(0, 0), uv2=(0, 0), c=(1, 1, 1, 1)):
        p = np.asarray(p, float).reshape(-1, 3)
        whole = lambda a, k: np.broadcast_to(np.asarray(a, float).reshape(-1, k), (len(p), k)).astype(np.float32)
        self.p.append(p.astype(np.float32))
        self.n.append(whole(n, 3))
        self.uv.append(whole(uv, 2))
        self.uv2.append(whole(uv2, 2))
        self.c.append(whole(c, 4))
        self.f.append(np.asarray(faces, np.int64).reshape(-1) + self.count)
        self.count += len(p)

    def grid(self, p, normals=None, ring=False, **more):
        """A sheet of points (rows, columns, 3); `ring` joins its last column to its first."""
        rows, columns = p.shape[:2]
        a = np.arange(rows * columns).reshape(rows, columns)
        b = np.concatenate([a, a[:, :1]], 1) if ring else a
        q = np.stack([b[:-1, :-1], b[1:, :-1], b[1:, 1:], b[:-1, :-1], b[1:, 1:], b[:-1, 1:]], -1)
        self.add(p, q, n=smooth(p, ring) if normals is None else normals, **{k: np.asarray(v, float).reshape(rows * columns, -1) if np.ndim(v) > 1 else v for k, v in more.items()})

    def squares(self, middle, half, uv2=(0, 0), c=(1, 1, 1, 1)):
        """Upright squares facing the eye round `middle` (n, 3), each `half` wide."""
        corners = np.array([(-1, -1), (1, -1), (1, 1), (-1, 1)], float)
        n = len(middle)
        p = np.repeat(middle, 4, 0)
        p[:, :2] += np.tile(corners, (n, 1)) * np.repeat(np.broadcast_to(half, (n,)), 4)[:, None]
        faces = np.arange(n)[:, None] * 4 + np.array([0, 1, 2, 0, 2, 3])
        each = lambda a, k: np.repeat(np.broadcast_to(np.asarray(a, float).reshape(-1, k), (n, k)), 4, 0)
        self.add(p, faces, uv=np.tile(corners, (n, 1)), uv2=each(uv2, 2), c=each(c, 4))

    def write(self, name):
        blob, views, accessors = bytearray(), [], []

        def accessor(array, kind, component, target, **more):
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": array.nbytes, "target": target})
            blob.extend(array.tobytes())
            blob.extend(b"\0" * (-len(blob) % 4))
            accessors.append({"bufferView": len(views) - 1, "componentType": component, "count": len(array), "type": kind, **more})
            return len(accessors) - 1

        p = np.concatenate(self.p).astype("<f4")
        # A model's colours are linear light; a material reads them as they are seen again.
        c = np.clip(np.concatenate(self.c), 0, 1)
        c[:, :3] = np.where(c[:, :3] <= 0.04045, c[:, :3] / 12.92, ((c[:, :3] + 0.055) / 1.055) ** 2.4)
        c = np.round(c * 65535).astype("<u2")
        attributes = {
            "POSITION": accessor(p, "VEC3", 5126, 34962, min=[float(v) for v in p.min(0)], max=[float(v) for v in p.max(0)]),
            "NORMAL": accessor(unit(np.concatenate(self.n)).astype("<f4"), "VEC3", 5126, 34962),
            "TEXCOORD_0": accessor(np.concatenate(self.uv).astype("<f4"), "VEC2", 5126, 34962),
            "TEXCOORD_1": accessor(np.concatenate(self.uv2).astype("<f4"), "VEC2", 5126, 34962),
            "COLOR_0": accessor(c, "VEC4", 5123, 34962, normalized=True),
        }
        faces = np.concatenate(self.f).astype("<u4")
        doc = {
            "asset": {"version": "2.0", "generator": "horizon/make.py"}, "scene": 0, "scenes": [{"nodes": [0]}],
            "nodes": [{"mesh": 0, "name": name}],
            "meshes": [{"name": name, "primitives": [{"attributes": attributes, "indices": accessor(faces, "SCALAR", 5125, 34963), "material": 0}]}],
            "materials": [{"name": name, "doubleSided": True, "pbrMetallicRoughness": {"metallicFactor": 0, "roughnessFactor": 1}}],
            "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
        }
        text = json.dumps(doc, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        path = os.path.join(ART, name + ".glb")
        with open(path, "wb") as file:
            file.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
            file.write(struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob))
        print("%-9s %8d triangles %6.1f MB" % (name, len(faces) // 3, os.path.getsize(path) / 1e6))


def smooth(p, ring=False):
    """The normals of a sheet of points."""
    down = np.gradient(p, axis=0)
    if ring:
        across = (np.roll(p, -1, 1) - np.roll(p, 1, 1)) / 2
    else:
        across = np.gradient(p, axis=1)
    return unit(np.cross(across, down))


# ---------------------------------------------------------------- the night and what is in it

def night():
    m = Mesh()
    x, y = np.meshgrid([-160.0, 1440.0], [-90.0, 810.0])
    m.grid(spot(x, y, 4000.0), normals=(0, 0, 1), uv=np.stack([x, y], -1))
    m.write("night")


def stars():
    m = Mesh()
    s = np.array(SEEN["stars"], float)
    # x, y, how bright, how unsteady; each a second time in the ice, a little fainter there.
    for y, much in ((s[:, 1], 1.0), (720 - s[:, 1], 0.88)):
        light = np.clip(s[:, 2:3] * much / 255, 0, 1) * np.array([[0.92, 0.97, 1.0]])
        m.squares(spot(s[:, 0], y, 3990.0), (1.9 + 0.9 * np.clip(s[:, 2] / 220, 0, 1)) * 3.99, uv2=np.stack([s[:, 3], s[:, 3]], -1), c=np.concatenate([light, np.ones((len(s), 1))], 1))
    m.write("stars")


def shore():
    """Three hills in the dark, each a strip from the ice to its own line against the sky."""
    m = Mesh()
    x = np.arange(-24, 1304.1, 0.5)
    tint = np.array([(-24, 13, 25, 42), (100, 16, 29, 50), (220, 18, 33, 57), (300, 19, 36, 61), (380, 22, 41, 69), (450, 16, 40, 70), (520, 11, 37, 69), (780, 11, 38, 70),
                     (850, 22, 41, 71), (900, 21, 37, 64), (980, 20, 36, 62), (1060, 17, 31, 55), (1160, 14, 27, 48), (1304, 12, 23, 41)], float)
    for line, far, rough, colour in ((SEEN["ridge"], 1300.0, 0.7, (27, 42, 67)), (SEEN["shore"], 890.0, 1.0, None), (SEEN["hill"], 700.0, 1.0, (12, 24, 42))):
        k = np.array(line, float)
        top = curve(k[:, 0], k[:, 1], x)
        foot = 360 + EYE * LENS / far
        top = np.where((x < k[0, 0]) | (x > k[-1, 0]), foot, np.minimum(top, foot))
        height = foot - top
        free = np.minimum(height / 16, 1.0)
        top = top + free * rough * (1.0 * cloud(x[:, None] / 31, 5, 2) + 0.55 * cloud(x[:, None] / 9.0 + 40, 9, 3))
        up = np.linspace(0, 1, 13)[:, None]
        y = foot + (np.minimum(top, foot) - foot) * up
        shade = np.stack([np.interp(x, tint[:, 0], tint[:, i]) for i in (1, 2, 3)], -1) if colour is None else np.broadcast_to(np.array(colour, float), (len(x), 3))
        # Darker to the crest, as far hills under a pale sky are, and paler at the ice.
        lift = (1 - up)[..., None] * np.array([3.0, 4.0, 4.0]) - (up ** 2)[..., None] * np.array([6.0, 8.0, 9.0]) * free[None, :, None]
        c = np.concatenate([np.clip(shade[None] + lift, 0, 255) / 255, np.ones((13, len(x), 1))], -1)
        m.grid(spot(x[None], y, far), normals=(0, 0, 1), uv=np.stack(np.broadcast_arrays(x[None], up), -1), c=c)
    m.write("shore")


def curve(kx, ky, x):
    """A smooth line through (kx, ky) that never swings past them (Fritsch and Carlson)."""
    h = np.diff(kx)
    d = np.diff(ky) / h
    g = np.zeros(len(kx))
    g[0], g[-1] = d[0], d[-1]
    same = d[:-1] * d[1:] > 0
    w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    with np.errstate(divide="ignore", invalid="ignore"):
        g[1:-1] = np.where(same, (w1 + w2) / (w1 / d[:-1] + w2 / d[1:]), 0)
    i = np.clip(np.searchsorted(kx, x) - 1, 0, len(h) - 1)
    t = np.clip((x - kx[i]) / h[i], 0, 1)
    return ((1 + 2 * t) * (1 - t) ** 2 * ky[i] + t * (1 - t) ** 2 * h[i] * g[i] + t * t * (3 - 2 * t) * ky[i + 1] + t * t * (t - 1) * h[i] * g[i + 1])


# ---------------------------------------------------------------- the ring

def ring(pieces=2048):
    """Outside a true circle down to 12 degrees over its middle, from where it eases upright
    into the ice, so that it and its mirror are one unbroken line; inside a level ellipse whose
    middle lies on the ice; 3 metres thick. `pieces` round: at 3840 across, a straight piece
    is off the curve by 0.0002 of a pixel."""
    m = Mesh()
    far, thick, px = 64.0, 3.0, 64.0 / LENS
    middle, radius = EYE + (360 - 342.15) * px, 249.2 * px
    wide, tall = (235.8 * far / LENS, 232.4 * (far + thick) / LENS), EYE + (360 - 188.5) * (far + thick) / LENS
    s = np.linspace(0, 1, pieces + 1)

    def outer(inward):
        """The outline drawn in by `inward` pixels, its points evenly along it."""
        r, low, foot = radius - inward * px, math.radians(12), 254.2 * px - inward * px
        a = np.linspace(math.pi / 2, low, 20001)
        x, y = r * np.cos(a), middle + r * np.sin(a)
        # From the circle's slope there to upright at the ice, the bend dying away evenly.
        t = np.linspace(0, 1, 6001)[1:]
        x0, y0, lean = x[-1], y[-1], math.tan(low)
        x = np.concatenate([x, x0 + (foot - x0) * (10 * t**3 - 15 * t**4 + 6 * t**5) + lean * y0 * (t - 6 * t**3 + 8 * t**4 - 3 * t**5) - 0.5 * y0 * y0 / (r * math.cos(low) ** 3) * (t**2 - 3 * t**3 + 3 * t**4 - t**5)])
        y = np.concatenate([y, y0 * (1 - t)])
        run = np.concatenate([[0], np.cumsum(np.hypot(np.diff(x), np.diff(y)))])
        k = np.abs(2 * s - 1) * run[-1]
        return np.stack([np.interp(k, run, x) * np.where(s < 0.5, 1, -1), np.interp(k, run, y)], -1)

    inner = np.stack([wide[0] * np.cos(math.pi * s), tall * np.sin(math.pi * s)], -1)
    rows, uv, uv2 = [], [], []
    for inward in (0.0, 1.0, 1.9, 2.9, 3.8, 5.0):
        rows.append(outer(inward))
        uv.append(np.full(pieces + 1, inward))
        uv2.append(np.linalg.norm(rows[-1] - inner, axis=1) / px)
    start = rows[-1]
    for t in ease(0, 1, np.linspace(0, 1, 33)[1:]):
        rows.append(start * (1 - t) + inner * t)
        uv.append(5.0 + np.linalg.norm(rows[-1] - start, axis=1) / px)
        uv2.append(np.linalg.norm(rows[-1] - inner, axis=1) / px)
    flat = np.stack(rows)
    p = np.concatenate([flat, np.full(flat.shape[:2] + (1,), -far)], -1)
    m.grid(p, normals=(0, 0, 1), uv=np.stack([np.broadcast_to(s, flat.shape[:2]), np.stack(uv)], -1), uv2=np.stack([np.stack(uv2)] * 2, -1))
    deep = -far - np.linspace(0, thick, 5)
    # Its sides draw apart a little to the back, so less of the wall is seen there.
    apart = 1 + (wide[1] / wide[0] - 1) * np.linspace(0, 1, 5)[:, None, None]
    p = np.concatenate([inner * np.concatenate([apart, np.ones_like(apart)], -1), np.broadcast_to(deep[:, None, None], (5, pieces + 1, 1))], -1)
    n = np.concatenate([-inner / np.array([wide[0] ** 2, tall * tall]), np.zeros((pieces + 1, 1))], 1)
    m.grid(p, normals=np.broadcast_to(unit(n), p.shape).reshape(-1, 3), uv=np.broadcast_to(np.stack([s, np.full(pieces + 1, 1000.0)], -1), p.shape[:2] + (2,)))
    m.write("ring")


# ---------------------------------------------------------------- the standing stones

# For each: the row where it meets the ice; its left and its right edge, pixels (x, y) from
# the top down; how its top lies (y at parts of its width, 0 left to 1 right); its outline
# from above (x to the right, z towards the eye, each -1 to 1) and how deep it is for its width.
STONES = [
    (386.7, [(41.2, 195), (39.4, 215), (36.4, 257), (35.8, 324), (36.2, 387)], [(76.0, 211), (77.6, 246), (80.8, 274), (86.8, 313), (89.8, 335), (91.8, 387)],
     [(0, 195.4), (0.5, 202.5), (1, 211)], [(-1, 0.1), (-0.90, 0.85), (0.05, 1.0), (0.84, 0.80), (1.0, -0.35), (0.45, -1.0), (-0.75, -0.85)], 0.75),
    (378.5, [(148.3, 301), (148.0, 340), (148.4, 379)], [(168.9, 303), (170.0, 330), (170.2, 379)],
     [(0, 301.8), (0.35, 300.6), (1, 304.0)], [(-1, -0.1), (-0.8, 0.8), (0.1, 1.0), (0.88, 0.7), (1.0, -0.3), (0.3, -1.0), (-0.7, -0.8)], 0.8),
    (368.5, [(453.4, 294), (453.0, 325), (452.0, 340), (452.6, 369)], [(464.8, 299.5), (468.8, 324), (471.4, 326.5), (471.2, 350), (472.4, 369)],
     [(0, 294.2), (0.5, 296.8), (1, 299.8)], [(-1, 0.0), (-0.7, 0.9), (0.3, 1.0), (0.85, 0.6), (1.0, -0.4), (0.2, -1.0), (-0.8, -0.7)], 0.8),
    (371.7, [(814.2, 310), (815.0, 330), (813.2, 352), (813.6, 372)], [(825.8, 312), (830.2, 332), (832.4, 352), (833.6, 372)],
     [(0, 310.4), (0.4, 309.8), (1, 312.2)], [(-1, 0.1), (-0.8, 0.9), (0.0, 1.0), (0.9, 0.6), (1.0, -0.4), (0.2, -1.0), (-0.8, -0.7)], 0.8),
    (376.7, [(1110.2, 260), (1106.4, 310), (1104.4, 345), (1104.6, 377)], [(1131.4, 250), (1133.4, 275), (1136.0, 304), (1139.0, 337), (1139.2, 377)],
     [(0, 260.4), (0.5, 256.0), (1, 250.2)], [(-1, 0.0), (-0.72, 0.8), (-0.1, 1.0), (0.85, 0.8), (1.0, -0.2), (0.3, -1.0), (-0.75, -0.8)], 0.8),
    (385.5, [(1185.0, 231), (1181.0, 285), (1181.4, 336), (1180.4, 386)], [(1212.6, 242), (1217.2, 272), (1222.0, 304), (1226.0, 330), (1228.2, 386)],
     [(0, 231.8), (0.45, 233.0), (0.78, 236.0), (1, 243.5)], [(-1, 0.1), (-0.8, 0.85), (0.1, 1.0), (0.85, 0.75), (1.0, -0.3), (0.3, -1.0), (-0.8, -0.8)], 0.75),
]


def stones():
    for number, (foot, left, right, top, plan, deep) in enumerate(STONES, 1):
        far = EYE * LENS / (foot - 360)
        px = far / LENS
        left, right, top, plan = (np.array(v, float) for v in (left, right, top, plan))
        wide = (right[-1, 0] - left[-1, 0]) * px
        tall = (foot - top[:, 1].min()) * px
        # Its outline from above, walked evenly, its corners worn round over a hand's width.
        around = max(int(wide * 3.2 / 0.022), 200)
        loop = np.concatenate([plan, plan[:1]]) * np.array([1, deep])
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(loop, axis=0), axis=1))])
        walk = np.arange(around * 4) / (around * 4) * run[-1]
        line = np.stack([np.interp(walk, run, loop[:, k]) for k in (0, 1)], -1)
        wear = int(0.07 / (run[-1] * wide / 2) * around * 4) + 1
        kernel = np.exp(-0.5 * (np.arange(-3 * wear, 3 * wear + 1) / wear) ** 2)
        kernel /= kernel.sum()
        worn = sum(kernel[i] * np.roll(line, i - 3 * wear, 0) for i in range(len(kernel)))
        bend = np.linalg.norm(line - worn, axis=1)
        # Its edges are at its sides; the faces between them bend without one.
        sharp = (ease(0.35, 1.0, bend / np.percentile(bend, 98)) * ease(0.45, 0.70, np.abs(worn[:, 0])))[::4]
        line = worn[::4]
        line[:, 0] /= np.abs(line[:, 0]).max()
        # Up its height: row by row between its left and its right edge.
        rows = max(int(tall / 0.026), 200)
        up = np.linspace(0, 1, rows)
        side = (line[:, 0] + 1) / 2
        crest = np.interp(side, top[:, 0], top[:, 1])
        y = foot + 0.6 + (crest - foot - 0.6) * up[:, None]
        l, r = curve(left[:, 1], left[:, 0], y.ravel()).reshape(y.shape), curve(right[:, 1], right[:, 0], y.ravel()).reshape(y.shape)
        # Out by what the weather then takes off its edges, on the whole.
        l, r = l - 0.055 / px, r + 0.055 / px
        z = -far + line[:, 1] * wide / 2 * (0.86 + 0.14 * (1 - up[:, None]))
        # The rim of the top is broken to a slope, two pixels high, that leans away from the eye.
        close = np.maximum((crest - y) * -px, 0)
        slope = px * (1.7 + 1.0 * noise(np.stack([line[:, 0] * wide * 1.3, line[:, 1] * wide * 1.3], -1), 90 + number))
        rim = np.clip(1 - close / slope, 0, 1)
        draw = 1 - 0.05 * rim ** 2
        x = (l + r) / 2 + (side - 0.5) * (r - l) * draw
        z = -far + (z + far) * draw - 1.1 * slope * rim * ease(-0.2, 0.6, line[:, 1])
        p = np.stack([(x - 640) / LENS * -z, EYE + (360 - y) * px, z], -1)
        # The top itself: rings that close on its middle.
        middle = p[-1].mean(0)
        inwards = np.linspace(1, 0, 60)[1:, None, None]
        cap = middle + (p[-1] - middle) * inwards
        p = np.concatenate([p, cap])
        edge = np.concatenate([np.maximum(sharp[None] * np.ones((rows, 1)), np.exp(-(close / 0.10) ** 2)), np.repeat(np.exp(-((1 - inwards[:, :, 0]) * wide / 0.35) ** 2), around, 1)])
        n = smooth(p, True)
        out = np.sign(np.sum(n[:rows] * (p[:rows] - p[:rows].mean(1, keepdims=True)), -1).mean())
        n = n * out
        q = p + np.array([number * 31.7, 0, 0])
        # Weather: broad swells, a grain that runs up the stone, pits, and a rough skin.
        body = 0.085 * cloud(q * [0.55, 0.30, 0.55], 100 + number, 2)
        grain = 0.040 * cloud(q * [2.9, 0.42, 2.9], 120 + number, 3) + 0.030 * cloud(q * [1.4, 1.9, 1.4], 130 + number, 3)
        pits = -0.022 * ease(0.62, 0.92, noise(q * 3.1, 140 + number)) - 0.008 * ease(0.58, 0.85, noise(q * 10.0, 145 + number))
        skin = 0.016 * cloud(q * 7.5, 180 + number, 3)
        # Frost has split it: a few clefts, each deep in one place and closed in another.
        clefts, luck = 0, np.random.default_rng(70 + number)
        for k in range(3):
            way = unit(np.array([luck.uniform(-1, 1), (0.5, 1.4, 1.1)[k], luck.uniform(-0.6, 0.6)]))
            at = np.array([p[..., 0].mean() + number * 31.7, tall * luck.uniform(0.25, 0.8), -far])
            gap = np.sum((q - at) * way, -1) + 0.20 * cloud(q * 1.1, 150 + 7 * k + number, 3)
            clefts = clefts - 0.055 * np.exp(-(gap / 0.030) ** 2) * ease(0.50, 0.75, noise(q * 0.8, 155 + 7 * k + number))
        # Its edges are broken: large bites and small ones.
        chips = -0.21 * edge * ease(0.46, 0.80, noise(q * [1.5, 1.1, 1.5], 160 + number)) - 0.10 * edge * ease(0.48, 0.74, noise(q * 3.6, 165 + number)) - 0.035 * edge * ease(0.4, 0.8, noise(q * 9.0, 168 + number))
        move = body + grain + pits + skin + clefts + chips
        p = p + n * move[..., None]
        n = smooth(p, True) * out
        proud = np.clip(0.5 + (move - body) / 0.22, 0, 1)
        rim = np.clip(edge * (0.55 + 0.9 * noise(q * 3.3, 190 + number)), 0, 1)
        m = Mesh()
        m.grid(p, normals=n.reshape(-1, 3), ring=True, uv=np.stack(np.broadcast_arrays(np.linspace(0, 1, around)[None], np.linspace(0, 1, len(p))[:, None]), -1),
               c=np.stack([proud, rim, np.zeros_like(rim), np.ones_like(rim)], -1))
        m.write("stone%d" % number)


# ---------------------------------------------------------------- on the ice

def ribbon(m, x, y, half, light, uv2=(0, 0), whole=True):
    """A soft line flat on the ice through the pixels (x, y): `half` pixels to either side,
    `light` (n, 3) of 255 added."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    d = unit(np.stack([np.gradient(x), np.gradient(y)], -1))
    half = np.broadcast_to(half, x.shape)
    across = np.array([-1, -0.5, 0, 0.5, 1])[:, None]
    p = on_ice(x - d[:, 1] * half * across, np.maximum(y + d[:, 0] * half * across, 362.2))
    p[..., 1] += 0.0
    along = np.linspace(0, 1, len(x))
    c = np.concatenate([np.clip(light, 0, 255) / 255, np.ones((len(x), 1))], 1)
    m.grid(p, normals=(0, 1, 0), uv=np.stack(np.broadcast_arrays(along[None], across), -1), uv2=uv2, c=np.broadcast_to(c, (5,) + c.shape))


PALE = np.array([0.88, 0.96, 1.0])


def cracks():
    m = Mesh()
    for number, (name, line) in enumerate(sorted(SEEN["cracks"].items())):
        k = np.array(line, float)
        run = np.concatenate([[0], np.cumsum(np.hypot(np.diff(k[:, 0]), np.diff(k[:, 1])))])
        s = np.arange(0, run[-1], 0.7)
        x, y, much = (curve(run, k[:, i], s) for i in range(3))
        # Ice cracks in short runs: a little off the smooth line, and never twice as bright.
        slant = unit(np.stack([np.gradient(x), np.gradient(y)], -1))
        near = np.clip((y - 400) / 300, 0.1, 1)
        off = (1.5 * cloud(s[:, None] / 19, 210 + number, 2) + 0.7 * cloud(s[:, None] / 5.5, 230 + number, 2)) * near * ease(0, 12, s) * ease(0, 12, run[-1] - s)
        plain = x, y
        x, y = x - slant[:, 1] * off, y + slant[:, 0] * off * (0.4 + 0.6 * near)
        # Where one meets another it comes to a point; the rest fade in.
        ends = ease(-1, 7, s) if name in "abcdefh" else ease(0, 26, s)
        much = much * (0.78 + 0.5 * noise(s[:, None] / 13, 250 + number)) * ends * (ease(-1, 7, run[-1] - s) if name in "ac" else ease(0, 40, run[-1] - s))
        ribbon(m, x, y, 1.15 + 0.75 * near, (much * 1.95)[:, None] * PALE)
        ribbon(m, *plain, 5.0 + 9.0 * near, (much * 0.13 * (0.5 + noise(s[:, None] / 31, 270 + number)))[:, None] * PALE)
    # Snow blown level over the ice: (x from, x to, y, light, half as thick in pixels, fades to the right only).
    for number, (x0, x1, y, much, thick, right) in enumerate([
        (196, 520, 398.4, 34, 1.5, 0), (930, 1304, 398.4, 40, 2.0, 0), (365, 548, 414.5, 34, 1.7, 0), (-24, 285, 470.4, 62, 3.6, 1), (-24, 262, 472.6, 18, 9.0, 1),
        (-24, 300, 487.6, 24, 4.2, 1), (-24, 165, 513.0, 34, 13.0, 1), (1060, 1304, 482.6, 14, 4.0, 0), (836, 985, 418.6, 18, 1.6, 0),
        (560, 790, 393.0, 16, 1.6, 0), (985, 1064, 392.6, 24, 1.6, 0), (270, 430, 392.8, 22, 1.8, 0), (90, 200, 383.0, 12, 2.0, 0), (1130, 1300, 381.4, 34, 2.0, 0),
    ]):
        x = np.arange(x0, x1, 2.0)
        t = (x - x0) / (x1 - x0)
        shape = (1 - t) ** 1.4 if right else (np.sin(math.pi * t) ** 0.8)
        shape = shape * (0.8 + 0.4 * noise(x[:, None] / 37, 290 + number))
        slope = 0.035 * (x - x0) - 2.4 if (x0, x1) == (836, 985) else 0.35 * cloud(x[:, None] / 120, 310 + number, 2)
        ribbon(m, x, y + slope, thick, (much * shape)[:, None] * PALE)
    # The skates' track: two lines along the skater's own way round (night.luau), and outside
    # it in the turns, where the feet are when the body leans in.
    a = np.linspace(0, 2 * math.pi, 4801)
    x, z = 33.2 * np.sin(a), 18.33 * np.sin(2 * a) - 65.53
    dx, dz = np.gradient(x, a), np.gradient(z, a)
    speed = np.hypot(dx, dz)
    turning = (dz * np.gradient(dx, a) - dx * np.gradient(dz, a)) / speed ** 2
    much = (24 + 20 * ease(-80, -50, z)) * (0.75 + 0.5 * noise(np.stack([np.cos(a), np.sin(a)], -1) * 40, 330))
    for foot in (-0.15, 0.15):
        left = foot - 0.34 * np.clip(turning, -1, 1)
        fx, far = x + left * dz / speed, -(z - left * dx / speed)
        ribbon(m, 640 + LENS * fx / far, 360 + LENS * EYE / far, 0.80 + 0.25 * ease(88, 50, far), much[:, None] * PALE)
    m.write("cracks")


# The moon's glints: level places in the ice, (x from, x to, y, half as thick, light).
GLINTS = [
    (595, 620, 457.0, 1.3, 60), (665, 710, 457.4, 1.4, 60), (625, 680, 459.4, 1.3, 70), (597, 625, 461.8, 1.4, 60), (562, 715, 471.4, 1.2, 80), (560, 698, 475.0, 1.4, 90),
    (580, 696, 478.2, 1.7, 96), (553, 624, 483.0, 1.5, 70), (556, 702, 487.8, 2.1, 128), (582, 712, 492.4, 1.2, 92), (583, 612, 495.0, 1.3, 40), (620, 704, 502.8, 2.2, 96),
    (628, 662, 506.0, 1.5, 38), (568, 624, 510.0, 2.0, 120), (658, 700, 510.2, 1.7, 88), (560, 620, 514.4, 1.5, 104), (660, 730, 516.8, 3.0, 150), (570, 686, 520.8, 1.3, 104),
    (583, 672, 530.2, 1.2, 60), (560, 728, 534.4, 1.5, 158), (666, 718, 538.0, 1.4, 48), (550, 610, 545.4, 1.9, 104), (582, 726, 548.8, 1.6, 164), (648, 758, 551.4, 1.7, 122),
    (595, 665, 555.4, 1.2, 82), (556, 617, 567.0, 1.6, 100), (590, 772, 691.0, 1.9, 118), (612, 750, 712.0, 1.9, 92), (590, 645, 717.6, 1.7, 70),
]


def glints():
    m, luck = Mesh(), np.random.default_rng(12)
    wide = [(x0, x1, y, half, much, 64.0) for x0, x1, y, half, much in GLINTS]
    # Finer ones beside the moon's own mirror, thinner the farther off they lie.
    for y in np.linspace(388, 458, 74):
        length = luck.uniform(30, 110)
        x0 = 640 + luck.uniform(-110, 110) - length / 2
        wide.append((x0, x0 + length, y + luck.uniform(-0.6, 0.6), 0.8 + 0.5 * (y - 388) / 67, luck.uniform(24, 74), 66.0))
    for x0, x1, y, half, much, path in wide:
        t = np.linspace(0, 1, 25)
        ribbon(m, x0 + (x1 - x0) * t, y + 0.25 * np.sin(t * 5 + y), half * (0.35 + 0.65 * np.sin(math.pi * t) ** 0.7), np.broadcast_to(much * 1.40 * np.array([0.90, 0.97, 1.0]), (25, 3)), uv2=(luck.random(), path))
    m.write("glints")
    m = Mesh()
    for _ in range(620):
        y = 364.4 + 29 * luck.random() ** 1.15
        length = luck.uniform(3, 9) + (y - 364) * luck.uniform(0.1, 0.8)
        x = 640 + 88 * luck.normal() * 0.85
        if abs(x - 640) > 150:
            continue
        t = np.linspace(0, 1, 7)
        ribbon(m, x + (t - 0.5) * length, np.full(7, y), (0.45 + 0.5 * (y - 364) / 29) * (0.4 + 0.6 * np.sin(math.pi * t)), np.broadcast_to(luck.uniform(36, 138) * np.array([0.92, 0.98, 1.0]), (7, 3)), uv2=(luck.random(), 44.0))
    m.write("glitter")


# ---------------------------------------------------------------- lamps, skater, snow

def turned(m, outline, middle, sides=48, **more):
    """An outline of (radius, height) turned about the upright through `middle`."""
    o = np.array(outline, float)
    a = np.linspace(0, 2 * math.pi, sides, endpoint=False)
    p = np.stack([o[:, :1] * np.cos(a), np.broadcast_to(o[:, 1:], (len(o), sides)), o[:, :1] * np.sin(a)], -1) + np.asarray(middle, float)
    n = smooth(p, True)
    n *= np.sign(np.sum(n * (p - p.mean(1, keepdims=True)), -1).mean() or 1)
    m.grid(p, normals=n.reshape(-1, 3), ring=True, **more)


def lamps():
    """Three tall flames in the ice, each over a dark cup: (x, the row of its foot, its top row, half as wide)."""
    m, glow = Mesh(), Mesh()
    middle, half, light = [], [], []
    for x, foot, top, wide in ((138.5, 374.4, 344.8, 3.9), (186.6, 370.7, 349.4, 3.2), (963.3, 370.8, 348.8, 3.7)):
        far = EYE * LENS / (foot - 360)
        px = far / LENS
        at = np.array([(x - 640) * px, 0, -far])
        high = (foot - top) * px
        t = np.linspace(0, 1, 49)
        # A flame's shape: widest under its middle, drawn to a point.
        body = np.sin(math.pi * t ** 0.86) ** 0.82
        turned(m, np.stack([wide * px * np.maximum(body, 0.002), high * (0.17 + 0.83 * t)], -1), at, uv=(0, 1), c=(0.90, 0.95, 0.985, 1))
        cup = [(0.002, 0.13), (0.62, 0.13), (0.80, 0.20), (0.74, 0.215), (0.30, 0.12), (0.17, 0.06), (0.40, 0.01), (0.46, 0.0)]
        turned(m, [(r * wide * px, h * high) for r, h in cup], at, uv=(0, 0), c=(0.07, 0.12, 0.20, 1))
        for y in ((foot * 0.58 + top * 0.42), foot + (foot - top) * 0.42):
            middle.append(spot(x, y, far - 2))
            half.append(21 * px)
            light.append((44, 58, 82, 255))
        middle.append(spot(x, foot, far - 2))
        half.append(13 * px)
        light.append((30, 38, 54, 255))
    m.write("lamps")
    glow.squares(np.array(middle), np.array(half), c=np.array(light) / 255)
    glow.write("halos")
    glow = Mesh()
    glow.squares(np.zeros((1, 3)), 0.62, c=(0.34, 0.40, 0.50, 1))
    glow.squares(np.array([[0, 0, 0.02]]), 0.15, c=(0.95, 0.98, 1.0, 1))
    glow.write("glow")


def limb(m, points, radii, sides=20, **more):
    """A round limb through `points`."""
    q, r = np.array(points, float), np.array(radii, float)
    k = np.linspace(0, len(q) - 1, 8 * (len(q) - 1) + 1)
    p = np.stack([np.interp(k, np.arange(len(q)), q[:, i]) for i in range(3)], -1)
    r = np.interp(k, np.arange(len(q)), r)
    ahead = unit(np.gradient(p, axis=0))
    side = unit(np.cross(ahead, np.where(np.abs(ahead[:, 1:2]) > 0.9, [[0, 0, 1.0]], [[0, 1.0, 0]])))
    other = np.cross(ahead, side)
    a = np.linspace(0, 2 * math.pi, sides, endpoint=False)
    s = p[:, None] + r[:, None, None] * (np.cos(a)[None, :, None] * side[:, None] + np.sin(a)[None, :, None] * other[:, None])
    n = unit(s - p[:, None])
    m.grid(s, normals=n.reshape(-1, 3), ring=True, **more)


def skater():
    """A skater 2.05 metres tall in a hooded cloak, a lantern held out before them and a long
    scarf behind. +z is ahead."""
    m = Mesh()
    cloth, pale, dark = (0.12, 0.17, 0.27, 1), (0.62, 0.70, 0.82, 1), (0.07, 0.10, 0.17, 1)
    # The cloak: rings from the neck to the hem, blown back as it goes down.
    t = np.linspace(0, 1, 30)[:, None]
    a = np.linspace(0, 2 * math.pi, 48, endpoint=False)[None]
    folds = 1 + 0.10 * t * np.sin(a * 7 + 1.0) + 0.05 * t * np.sin(a * 11)
    r = (0.10 + 0.15 * np.sqrt(t) + 0.17 * t ** 1.6) * folds
    p = np.stack([r * np.cos(a), np.broadcast_to(1.66 - 1.08 * t, r.shape) - 0.05 * t * np.sin(a), 1.25 * r * np.sin(a) - 0.30 * t ** 1.8 + 0.05], -1)
    n = smooth(p, True)
    n *= np.sign(np.sum(n * (p - p.mean(1, keepdims=True)), -1).mean())
    m.grid(p, normals=n.reshape(-1, 3), ring=True, uv=np.stack(np.broadcast_arrays(0.35 * ease(0.5, 1, t), np.zeros_like(a)), -1), c=cloth)
    ball = np.linspace(0, math.pi, 25)
    turned(m, np.stack([np.maximum(0.155 * np.sin(ball), 0.001), 0.185 * np.cos(ball)], -1), (0, 1.83, 0.08), sides=32, c=cloth)
    limb(m, [(0.09, 0.80, 0.02), (0.10, 0.45, 0.16), (0.09, 0.09, 0.10)], [0.10, 0.075, 0.05], c=dark)
    limb(m, [(-0.09, 0.80, -0.02), (-0.12, 0.50, -0.28), (-0.13, 0.27, -0.62)], [0.10, 0.075, 0.05], c=dark)
    limb(m, [(0.09, 0.05, 0.27), (0.09, 0.05, -0.08)], [0.045, 0.05], c=dark)
    limb(m, [(-0.13, 0.25, -0.50), (-0.13, 0.17, -0.80)], [0.045, 0.05], c=dark)
    limb(m, [(0.09, 0.012, 0.31), (0.09, 0.012, -0.13)], [0.012, 0.012], c=pale)
    limb(m, [(0.17, 1.48, 0.08), (0.38, 1.24, 0.30), (0.49, 1.08, 0.58)], [0.075, 0.06, 0.045], c=cloth)
    limb(m, [(-0.17, 1.48, 0.04), (-0.30, 1.22, -0.10), (-0.36, 1.06, -0.30)], [0.075, 0.06, 0.045], c=cloth)
    limb(m, [(0.49, 1.08, 0.59), (0.49, 0.89, 0.59)], [0.008, 0.008], c=dark)
    turned(m, np.stack([np.maximum(0.055 * np.sin(ball), 0.001), 0.075 * np.cos(ball)], -1), (0.49, 0.82, 0.59), sides=24, uv=(0, 1), c=(1, 1, 1, 1))
    # The scarf: round the neck, then a ribbon that thins on its way back.
    limb(m, [(0.13, 1.63, 0.06), (0.0, 1.62, 0.20), (-0.13, 1.64, 0.06), (0.0, 1.66, -0.10), (0.05, 1.66, -0.16)], [0.05] * 5, c=pale)
    s = np.linspace(0, 1, 40)[:, None]
    w = np.array([-1.0, -0.4, 0.4, 1.0])[None]
    p = np.stack(np.broadcast_arrays(0.04 + 0.10 * np.sin(s * 5) + 0.02 * w, 1.66 + 0.05 * np.sin(s * 4) - 0.10 * s + 0.075 * w * (1 - 0.35 * s), -0.12 - 1.35 * s), -1)
    m.grid(p, uv=np.stack(np.broadcast_arrays(s, np.zeros_like(w)), -1), c=pale)
    m.write("skater")


def snow():
    m, luck = Mesh(), np.random.default_rng(5)
    count = 620
    far = 4 + 46 * luck.random(count) ** 0.8
    size = np.clip(np.round(luck.uniform(0.016, 0.034, count) / 0.1 * 255 * np.clip(far / 16, 0.45, 1.6)), 3, 255)
    middle = np.stack([luck.uniform(-30, 30, count), luck.uniform(0, 17, count), -far], -1)
    light = luck.uniform(0.30, 0.62, count)[:, None] * np.array([0.90, 0.96, 1.0])
    m.squares(middle, size / 255 * 0.1, c=np.concatenate([light, size[:, None] / 255], 1))
    m.write("snow")


if __name__ == "__main__":
    os.makedirs(ART, exist_ok=True)
    for one in (night, stars, shore, ring, stones, cracks, glints, lamps, skater, snow):
        one()
