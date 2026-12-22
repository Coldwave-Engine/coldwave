"""Writes what the film "The marsh before sunrise" (docs/site/films/marsh) is drawn from:

  art/deck.glb      the causeway's boards, no two alike: sagging, cupped, a worn end here
                    and a split one there, each in the scan of a real board
  art/timber.glb    what holds the boards up: piles, bearers, the lantern posts, ropes
  art/bank.glb      the marsh's mud, where it stands out of the water
  art/water.glb     the water: one flat sheet (water.wgsl draws it), with how little light
                    comes under the deck
  art/reed_*.glb, sedge_*.glb, tree_*.glb, leaning.glb, leaves.glb   what grows there, blade
                    by blade: every leaf is a bent, curled sheet, none is a cut-out card
  art/boat.glb, landing.glb, lantern.glb, glass.glb, flame.glb   the boat, the ferry's
                    landing, the lights
  art/heron.glb     the heron as it stands; heron_*.glb and wing_*.glb, its parts, which
                    director.luau moves as it leaves
  art/marsh.scatter.toml and its *.places            where what grows stands
  art/sky.png       the sky all round, a while before sunrise
  places.luau       where the lanterns hang, for the script

The surfaces are photographs of real ones (art/scan, NOTES.md says whose), and every shape
is made here. All of it comes from fixed seeds and no clock. It needs Python with numpy
(Blender's own will do) and ffmpeg:

  python3 make.py take FOLDER    the photographs out of a folder of Poly Haven's downloads
  python3 make.py [PIECE...]     every piece, or those named (deck, timber, growth, ...)
"""

import json
import math
import os
import struct
import subprocess
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.join(HERE, "art")
SCAN = os.path.join(ART, "scan")

UP = np.array([0.0, 1.0, 0.0])
FLAT = np.array([1.0, 0.0, 1.0])


# ---------------------------------------------------------------- noise, from whole numbers

def hashed(i, j, k, seed):
    """0 to 1 from whole numbers, the same on every machine."""
    n = (i.astype(np.int64) * 374761393 + j.astype(np.int64) * 668265263 + k.astype(np.int64) * 1440662683 + seed * 974634777) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    n = ((n ^ (n >> 16)) * 625341585) & 0xFFFFFFFF
    return ((n ^ (n >> 15)) & 0xFFFFFF) / 16777215.0


def noise(x, y=0.0, z=0.0, seed=0):
    """Smooth noise from -1 to 1 at any places."""
    x, y, z = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float), np.asarray(z, float))
    i, j, k = np.floor(x), np.floor(y), np.floor(z)
    fx, fy, fz = x - i, y - j, z - k
    ux, uy, uz = (f * f * f * (f * (f * 6 - 15) + 10) for f in (fx, fy, fz))
    out = 0.0
    for a in (0, 1):
        for b in (0, 1):
            for c in (0, 1):
                w = (ux if a else 1 - ux) * (uy if b else 1 - uy) * (uz if c else 1 - uz)
                out = out + w * hashed(i + a, j + b, k + c, seed)
    return out * 2 - 1


def rolling(x, y=0.0, z=0.0, seed=0, octaves=4, gain=0.5):
    out, size, much, total = 0.0, 1.0, 1.0, 0.0
    for o in range(octaves):
        out = out + much * noise(np.asarray(x) * size, np.asarray(y) * size, np.asarray(z) * size, seed + 17 * o)
        total += much
        size *= 2.03
        much *= gain
    return out / total


def step(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def spline(points, count):
    """A smooth way through `points`, as `count` places evenly along it."""
    p = np.asarray(points, float)
    if len(p) < 3:
        s = np.linspace(0, 1, count)[:, None]
        return p[0] + (p[-1] - p[0]) * s
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    fine = []
    for i in range(1, len(q) - 2):
        t = np.linspace(0, 1, 24, endpoint=False)[:, None]
        a, b, c, d = q[i - 1], q[i], q[i + 1], q[i + 2]
        fine.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3))
    fine = np.vstack(fine + [p[-1:]])
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))])
    s = np.linspace(0, along[-1], count)
    return np.stack([np.interp(s, along, fine[:, k]) for k in range(p.shape[1])], -1)


def srgb(*c):
    """A colour as written on a screen, 0 to 1, in linear light."""
    c = np.asarray(c, float)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


# ---------------------------------------------------------------- pictures

def png(path, picture):
    """An 8-bit PNG of an array: rows by columns by 3 or 4."""
    picture = np.asarray(picture, np.uint8)
    kind = {3: 2, 4: 6}[picture.shape[2]]
    rows, cols = picture.shape[:2]
    raw = np.concatenate([np.zeros((rows, 1), np.uint8), picture.reshape(rows, -1)], 1).tobytes()

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)

    with open(path, "wb") as file:
        file.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", cols, rows, 8, kind, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def opened(path, wide, tall, clear=False):
    """A picture's pixels, 0 to 1, at this size; `clear`: with how much of each covers."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-vf", "scale=%d:%d:flags=lanczos" % (wide, tall), "-f", "rawvideo", "-pix_fmt", "rgba" if clear else "rgb24", "-"], check=True, capture_output=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(tall, wide, 4 if clear else 3) / 255.0


def jpg(name, picture, quality=2):
    rows, cols = picture.shape[:2]
    data = np.clip(np.round(picture * 255), 0, 255).astype(np.uint8).tobytes()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % (cols, rows), "-i", "-", "-q:v", str(quality), "-map_metadata", "-1", os.path.join(SCAN, name)], input=data, check=True)


def softened(p, down, across):
    """`p` blurred by so many pixels down and across, round its edges: it still tiles."""
    fy = np.fft.fftfreq(p.shape[0])[:, None]
    fx = np.fft.rfftfreq(p.shape[1])[None]
    return np.fft.irfft2(np.fft.rfft2(p) * np.exp(-2 * math.pi ** 2 * ((fy * down) ** 2 + (fx * across) ** 2)), s=p.shape)


def weathered(color, normal, surface, seed, cracks, rows=None, deep=1.0):
    """Forty winters on a scan of sounder wood, its grain running down the picture: the soft
    wood gone from between the hard, checks opened along it, stains, lichen. The height
    that takes is worked into the normal map with the scan's own. `rows`: the boards'
    strips, which no crack leaves."""
    rng = np.random.default_rng(seed)
    tall, wide = color.shape[:2]
    even = lambda p: p / max(p.std(), 1e-9)
    grey = color.mean(2)
    slow = softened(grey, 26, 26)
    fine = np.tanh(even(grey / slow - 1) * 0.55) / 0.55
    grain = even(softened(fine, 12, 0.7))
    speck = rng.normal(0, 1, (tall, wide))
    furrow = even(softened(speck, 90, 1.7))
    broad = even(softened(rng.normal(0, 1, (tall, wide)), 260, 7.0))
    blot = even(softened(rng.normal(0, 1, (tall, wide)), 70, 34))
    lichen = even(softened(rng.normal(0, 1, (tall, wide)), 7, 6)) + 0.8 * even(softened(rng.normal(0, 1, (tall, wide)), 50, 40))
    split = np.zeros((tall, wide))
    for _ in range(cracks):
        long = int(np.exp(rng.uniform(math.log(50), math.log(700))))
        # Most are hairlines; one in nine is open.
        half = (rng.uniform(0.9, 2.1) if rng.random() < 0.11 else rng.uniform(0.16, 0.62)) * (0.55 + 0.45 * (long / 700) ** 0.5) * tall / 2048
        lane = rows[rng.integers(len(rows))] if rows else (0, wide)
        margin = 8 if rows else 0
        s_ = np.arange(long)
        wander = np.cumsum(softened(rng.normal(0, 1, (long, 1)), 9, 0.1)[:, 0]) * 0.22
        x = rng.uniform(lane[0] + margin, lane[1] - margin) + wander + s_ * rng.normal(0, 0.012)
        if rows:
            x = np.clip(x, lane[0] + 3, lane[1] - 3)
        y = (int(rng.integers(tall)) + s_) % tall
        w = half * np.sin(math.pi * (s_ + 0.5) / long) ** 0.55 * (0.75 + 0.5 * rng.random(long))
        for d in range(-6, 7):
            c = np.floor(x).astype(int) + d
            much = np.clip(w - np.abs(c + 0.5 - x) + 0.5, 0, 1)
            split[y, c % wide] = np.maximum(split[y, c % wide], much)
    soft = softened(split, 1.0, 1.1)
    height = 0.46 * grain + 0.40 * fine + 0.36 * furrow + 0.22 * broad - 4.6 * soft
    much = np.minimum(np.exp(0.135 * grain + 0.125 * fine + 0.075 * furrow + 0.06 * broad + 0.10 * blot), 1.45)
    out = np.clip(color * much[..., None], 0, 1)
    pale = step(1.7, 3.0, lichen + 0.5 * fine)[..., None] * 0.42
    out = out * (1 - pale) + np.array([0.52, 0.54, 0.47]) * (0.85 + 0.1 * fine[..., None]) * pale
    out = out * (1 - 0.82 * np.clip(soft * 1.2, 0, 1))[..., None]
    rise = deep * 0.16
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * 0.5 * rise
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * 0.5 * rise
    n = normal * 2 - 1
    n = unit(np.stack([n[..., 0] * 1.4 - dx, n[..., 1] * 1.4 + dy, np.maximum(n[..., 2], 0.2)], -1))
    closed = np.clip(1 - 0.85 * soft - 0.10 * np.clip(-height, 0, 3) / 3, 0, 1)
    held = np.stack([surface[..., 0] * closed, np.clip(surface[..., 1] + 0.10 * pale[..., 0] + 0.03 * fine, 0, 1), surface[..., 2] * 0], -1)
    return np.clip(out, 0, 1), n * 0.5 + 0.5, held


# ---------------------------------------------------------------- triangles

class Mesh:
    """Triangles gathered piece by piece, by material."""

    def __init__(self):
        self.parts = {}

    def add(self, material, p, n, uv, color, faces, uv2=None):
        part = self.parts.setdefault(material, dict(p=[], n=[], uv=[], uv2=[], c=[], f=[], count=0))
        p = np.asarray(p, float).reshape(-1, 3)
        k = len(p)
        part["p"].append(p)
        part["n"].append(np.asarray(n, float).reshape(-1, 3))
        part["uv"].append(np.asarray(uv, float).reshape(-1, 2))
        part["uv2"].append(np.zeros((k, 2)) if uv2 is None else np.asarray(uv2, float).reshape(-1, 2))
        part["c"].append(np.broadcast_to(np.asarray(color, float), (k, 3)).astype(float))
        part["f"].append(np.asarray(faces, np.int64).reshape(-1, 3) + part["count"])
        part["count"] += k

    def grid(self, material, P, uv, color, uv2=None, wrap=False, flip=False, normals=None):
        """A sheet of rows by columns; `wrap`: its last column is its first again."""
        P = np.asarray(P, float)
        rows, cols = P.shape[:2]
        if normals is None:
            down = np.gradient(P, axis=0) if rows > 1 else np.zeros_like(P)
            if wrap:
                across = np.empty_like(P)
                across[:, 1:-1] = P[:, 2:] - P[:, :-2]
                across[:, 0] = across[:, -1] = P[:, 1] - P[:, -2]
            else:
                across = np.gradient(P, axis=1)
            normals = unit(np.cross(across, down))
            if flip:
                normals = -normals
        a = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1)[None]).reshape(-1)
        faces = np.stack([a, a + 1, a + cols, a + 1, a + cols + 1, a + cols], 1).reshape(-1, 3)
        if flip:
            faces = faces[:, [0, 2, 1]]
        self.add(material, P, normals, uv, color, faces, uv2)

    def fan(self, material, ring, out, uv, color, uv2=None):
        """A flat end: `ring` and its middle, facing `out`."""
        mid = ring.mean(0)
        k = np.arange(len(ring))
        tri = np.stack([np.zeros(len(ring), int), 1 + k, 1 + (k + 1) % len(ring)], 1)
        pts = np.vstack([mid, ring])
        turn = np.cross(ring[1 % len(ring)] - ring[0], ring[len(ring) // 2] - ring[0])
        if turn @ out < 0:
            tri = tri[:, [0, 2, 1]]
        self.add(material, pts, np.broadcast_to(out, pts.shape), uv(pts, mid), color, tri, uv2)

    def tube(self, material, path, radius, sides=10, color=(1, 1, 1), scale=(1.0, 1.0), rough=None, caps=True, uv0=(0.0, 0.0), start=None, squash=None, push=None):
        """A tube along `path`, as wide as `radius` at each place, its picture's u round it
        and v along it in metres times `scale`; `rough(angle, along)` swells its skin and
        `push(places, angle, along)` moves it."""
        path = np.asarray(path, float)
        m = len(path)
        radius = np.broadcast_to(np.asarray(radius, float), (m,))
        ahead = unit(np.gradient(path, axis=0))
        side = np.asarray(start if start is not None else (UP if abs(ahead[0] @ UP) < 0.8 else np.array([1.0, 0, 0])), float)
        frame = np.empty((m, 2, 3))
        for i in range(m):
            side = unit(side - ahead[i] * (side @ ahead[i]))
            frame[i, 0], frame[i, 1] = side, np.cross(ahead[i], side)
        turn = np.linspace(0, 2 * math.pi, sides + 1)
        along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        R = radius[:, None] * np.ones(sides + 1)
        if rough is not None:
            R = R * (1 + rough(turn[None, :], along[:, None]))
            R[:, -1] = R[:, 0]
        c, s = np.cos(turn), np.sin(turn)
        if squash is not None:
            s = s * squash
        P = path[:, None] + R[..., None] * (c[None, :, None] * frame[:, None, 0] + s[None, :, None] * frame[:, None, 1])
        if push is not None:
            P = push(P, turn[None, :] * np.ones((m, 1)), along[:, None] * np.ones(sides + 1))
            P[:, -1] = P[:, 0]
        width = 2 * math.pi * radius.max()
        U = uv0[0] + turn / (2 * math.pi) * width * scale[0] * np.ones((m, 1))
        V = uv0[1] + along[:, None] * scale[1] * np.ones(sides + 1)
        col = np.asarray(color, float)
        if col.ndim == 2:
            col = np.repeat(col[:, None], sides + 1, 1).reshape(-1, 3)
        self.grid(material, P, np.stack([U, V], -1), col, wrap=True,
                  uv2=np.stack([np.broadcast_to(turn / (2 * math.pi), (m, sides + 1)), np.broadcast_to(along[:, None], (m, sides + 1))], -1))
        if caps:
            for end, way_ in ((0, -1), (m - 1, 1)):
                shade = col if col.ndim == 1 else col.reshape(m, sides + 1, 3)[end, 0]
                self.fan(material, P[end, :-1], ahead[end] * way_,
                         lambda pts, mid: np.stack([(pts - mid) @ frame[end, 0], (pts - mid) @ frame[end, 1]], -1) * 0.7 + np.array(uv0), np.asarray(shade) * 0.6)
        return P

    def count(self):
        return sum(sum(len(f) for f in part["f"]) for part in self.parts.values())


def write_glb(name, mesh, materials):
    """`materials`: name to a glTF material whose pictures are named by file in art/scan."""
    blob, views, accessors = bytearray(), [], []

    def view(data, target=None):
        while len(blob) % 4:
            blob.append(0)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data), **({"target": target} if target else {})})
        blob.extend(data)
        return len(views) - 1

    def accessor(array, kind, component, target, **more):
        accessors.append({"bufferView": view(array.tobytes(), target), "componentType": component, "count": len(array), "type": kind, **more})
        return len(accessors) - 1

    images, textures, made, primitives = [], [], [], []

    def texture(file):
        if file not in images:
            images.append(file)
            textures.append({"source": len(images) - 1, "sampler": 0})
        return {"index": images.index(file)}

    for material, part in mesh.parts.items():
        p = np.concatenate(part["p"]).astype("<f4")
        n = unit(np.concatenate(part["n"])).astype("<f4")
        uv = np.concatenate(part["uv"]).astype("<f4")
        uv2 = np.concatenate(part["uv2"]).astype("<f4")
        c = np.clip(np.concatenate(part["c"]), 0, 1)
        c = np.round(np.concatenate([c, np.ones((len(c), 1))], 1) * 65535).astype("<u2")
        f = np.concatenate(part["f"]).reshape(-1).astype("<u4")
        attributes = {
            "POSITION": accessor(p, "VEC3", 5126, 34962, min=[float(v) for v in p.min(0)], max=[float(v) for v in p.max(0)]),
            "NORMAL": accessor(n, "VEC3", 5126, 34962),
            "TEXCOORD_0": accessor(uv, "VEC2", 5126, 34962),
            "COLOR_0": accessor(c, "VEC4", 5123, 34962, normalized=True),
        }
        if np.any(uv2):
            attributes["TEXCOORD_1"] = accessor(uv2, "VEC2", 5126, 34962)
        spec = json.loads(json.dumps(materials[material]))
        spec["name"] = material
        for holder, key in ((spec, "normalTexture"), (spec, "occlusionTexture"), (spec, "emissiveTexture"),
                            (spec.get("pbrMetallicRoughness", {}), "baseColorTexture"), (spec.get("pbrMetallicRoughness", {}), "metallicRoughnessTexture")):
            if key in holder and isinstance(holder[key], str):
                holder[key] = texture(holder[key])
        made.append(spec)
        primitives.append({"attributes": attributes, "indices": accessor(f, "SCALAR", 5125, 34963), "material": len(made) - 1})
    shown = []
    for file in images:
        data = open(os.path.join(SCAN, file), "rb").read()
        shown.append({"bufferView": view(data), "mimeType": "image/png" if file.endswith(".png") else "image/jpeg"})
    while len(blob) % 4:
        blob.append(0)
    doc = {
        "asset": {"version": "2.0", "generator": "marsh/make.py"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": name}], "meshes": [{"name": name, "primitives": primitives}], "materials": made,
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
    }
    if images:
        doc.update(images=shown, textures=textures, samplers=[{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}])
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    path = os.path.join(ART, name + ".glb")
    with open(path, "wb") as file:
        file.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
        file.write(struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob))
    print("%-12s %7d triangles %6.1f MB" % (name, mesh.count(), os.path.getsize(path) / 1e6))


def painted(color=None, normal=None, surface=None, rough=1.0, metal=0.0, both=False, factor=None, **more):
    """A glTF material: its pictures by name, its factors."""
    pbr = {"metallicFactor": metal, "roughnessFactor": rough}
    if color:
        pbr["baseColorTexture"] = color
    if factor is not None:
        pbr["baseColorFactor"] = [float(v) for v in factor] + [1.0]
    out = {"pbrMetallicRoughness": pbr, "doubleSided": both, **more}
    if surface:
        pbr["metallicRoughnessTexture"] = surface
        out["occlusionTexture"] = surface
    if normal:
        out["normalTexture"] = normal
    return out


PLANKS = painted("planks.jpg", "planks_n.jpg", "planks_s.jpg")
TIMBER = painted("wood.jpg", "wood_n.jpg", "wood_s.jpg")
IRON = painted("iron.jpg", "iron_n.jpg", None, rough=0.52, metal=0.55)
ROPE = painted("fibre.jpg", "fibre_n.jpg", None, rough=0.85)
REED = painted("fibre.jpg", "fibre_n.jpg", None, rough=0.58, both=True)


# ---------------------------------------------------------------- the lie of the place

def way(t):
    """The causeway's middle, `t` metres on from where the film begins: x. It bears off to
    the right, then comes round again to the landing."""
    return 9.6 * step(2, 32, t) - 1.4 * step(30, 48, t)


def bearing(t):
    """Along the causeway and across it (to its right), one long, over x and z."""
    dx = (way(t + 0.05) - way(t - 0.05)) / 0.1
    along = unit(np.stack([dx, np.zeros_like(dx), -np.ones_like(dx)], -1))
    return along, np.stack([-along[..., 2], np.zeros_like(dx), along[..., 0]], -1)


PILES = 2.35          # metres from one pair of piles to the next
END = 45.5            # where the causeway meets the landing


def deck(t):
    """The height of the boards' tops: it dips between its bearers and has settled unevenly."""
    t = np.asarray(t, float)
    return 0.60 + 0.035 * noise(t * 0.17 + 3.1, seed=5) - 0.012 * np.sin(math.pi * t / PILES) ** 2 + 0.01 * noise(t * 0.9, seed=6)


def at(t, side=0.0, y=None):
    """A place on the causeway: `side` metres right of its middle, `y` over the water."""
    _, right = bearing(np.asarray(t, float))
    x = way(t) + right[..., 0] * side
    z = -np.asarray(t, float) + right[..., 2] * side
    return np.stack(np.broadcast_arrays(x, deck(t) if y is None else np.asarray(y, float), z), -1)


# The lanterns: how far on, which side (-1 left, 1 right), how tall its post is over the
# deck, how far its arm reaches in, how much the post leans (degrees, along and across).
LANTERNS = [
    (1.60, -1, 1.62, 0.27, 1.5, -2.0),
    (6.9, -1, 1.74, 0.26, -2.0, 3.5),
    (12.4, 1, 1.70, 0.28, 2.5, 3.0),
    (17.6, -1, 1.86, 0.25, 1.0, -2.0),
    (23.0, 1, 1.72, 0.27, -3.0, 1.0),
    (28.6, 1, 1.80, 0.26, 2.0, -3.0),
    (34.4, -1, 1.75, 0.27, 0.0, -3.0),
    (40.0, 1, 1.78, 0.26, -2.0, 2.0),
]


# The boat: x, how deep it floats, z, the way its stem points (degrees about up, 0 is +x).
BOAT = (2.42, -0.062, -5.75, 97.0)


# ---------------------------------------------------------------- the boards

# Where each board of the scan lies in its picture, from its top edge to its bottom, in
# 2048ths, past the lip the board above covers.
ROWS = [(104, 276), (332, 507), (562, 733), (788, 962), (1016, 1186), (1242, 1414), (1470, 1638), (1694, 1867)]
BOARD_SCALE = 1 / 2.3   # the picture is 2.3 m of board along


def board(mesh, rng, middle, right, along, length, width, thick, tone, wear=0.0, split=False, rows=24):
    """One board: `right` runs along its length, `along` across its width."""
    row = ROWS[rng.integers(len(ROWS))]
    slip, over, flipped = rng.random(), rng.random() < 0.5, rng.random() < 0.5
    r = min(0.0030 + 0.0030 * rng.random(), thick * 0.3)
    fine = rows > 60
    tops = 23 if fine else 11
    top = np.linspace(-width / 2 + r, width / 2 - r, tops)
    # The section, from its top left round: v across, h up from its top, and where in the
    # picture's row (0 to 1, past it on the sides).
    bends = np.radians([22.5, 45, 67.5, 90])
    v = [*top, *(width / 2 - r + r * np.sin(bends)), width / 2, width / 2 - r * 0.6, 0.0, -width / 2 + r * 0.6, -width / 2, *(-width / 2 + r - r * np.sin(bends[::-1])), top[0]]
    h = [*[0.0] * tops, *(-r + r * np.cos(bends)), -thick + r * 0.6, -thick, -thick, -thick, -thick + r * 0.6, *(-r + r * np.cos(bends[::-1])), 0.0]
    v, h = np.array(v), np.array(h)
    q = np.concatenate([top / width + 0.5, [0.985, 1.0, 1.02, 1.04, 1.18, 1.22, 1.0, -0.2, -0.16, -0.04, -0.02, 0.0, 0.015, top[0] / width + 0.5]])
    u = np.linspace(-0.5, 0.5, rows + 1)
    # Closer rows at the ends, where they are worn.
    u = 0.5 * np.sign(u) * (1 - (1 - np.abs(2 * u)) ** 1.35)
    U, V = np.meshgrid(u, v, indexing="ij")
    H = np.broadcast_to(h, U.shape).copy()
    seed = int(rng.integers(1 << 20))
    ends = 0.003 * noise(V * 14 + 3, U * 2, seed=seed) + V * rng.normal(0, 0.035)
    X = U * length + ends * step(0.40, 0.5, np.abs(U)) * np.sign(U)
    # Its ends have frayed: strips of grain are gone, some by a finger.
    strip = np.floor((v + 1.0) / 0.0085).astype(int)
    for end in (-1, 1):
        gone = 0.020 * hashed(strip, 0 * strip + end, 0 * strip, seed + 21) ** 3.2 + 0.004 * hashed(strip, 0 * strip + end, 0 * strip + 5, seed + 22)
        X = X - end * gone[None] * step(0.455, 0.5, U * end)
    # Its long edges have lost splinters: each a clean break that runs out along the grain.
    loss = np.zeros((2, rows + 1))
    along_it = u * length
    for k in range(2):
        for _ in range(rng.poisson(length * 5.5)):
            a, run, deep = rng.uniform(-length / 2, length / 2), rng.uniform(0.03, 0.20), 0.0018 + 0.0125 * rng.random() ** 2.4
            f = (along_it - a) / run * (1 if rng.random() < 0.5 else -1)
            loss[k] = np.maximum(loss[k], deep * np.where((f >= 0) & (f <= 1), 1 - f, 0))
    lost = np.where(V < 0, loss[0][:, None], loss[1][:, None]) * step(0.30, 0.5, np.abs(V) / width)
    if split:
        # A corner gone from one end, along the grain.
        side, cut = (1 if rng.random() < 0.5 else -1), rng.uniform(0.02, 0.28) * width
        gone = step(cut - 0.004, cut + 0.012, V * side) * rng.uniform(0.05, 0.16) * (1 + 0.5 * noise(V * 40, seed=seed + 2))
        X = X - gone * step(0.30, 0.5, U)
    top_side = H > -thick * 0.5
    cup, bow, twist = rng.normal(0.002, 0.0022), rng.normal(0.004, 0.004), rng.normal(0, 0.016)
    lift = -bow * (1 - (2 * U) ** 2) + cup * (2 * V / width) ** 2 + twist * U * V
    lift = lift + 0.0016 * noise(X * 7 + seed % 97, V * 16, seed=seed + 3) + 0.0007 * noise(X * 21, V * 60, seed=seed + 4)
    lift = lift - wear * 0.004 * np.exp(-((X / 0.38) ** 2)) * top_side
    lift = lift - 0.55 * lost * top_side
    V2 = V + (0.0010 * noise(X * 3, seed=seed + 5) - lost) * np.sign(V) + rng.normal(0, 0.004) * (2 * U) ** 2
    P = middle + right * X[..., None] + along * V2[..., None] + UP * (H + lift)[..., None]
    q = 1 - q if flipped else q
    picture = np.stack([(X if over else -X) * BOARD_SCALE + slip, (row[0] + np.broadcast_to(q, U.shape) * (row[1] - row[0])) / 2048.0], -1)
    dark = 1 - 0.45 * step(0.44, 0.5, np.abs(U))
    color = np.asarray(tone)[None, None] * dark[..., None] * np.where(top_side, 1.0, 0.55)[..., None]
    uv2 = np.stack([U + 0.5, np.broadcast_to(np.where(h > -thick * 0.5, np.clip(v / width + 0.5, 0, 1), 2.0), U.shape)], -1)
    upside = np.cross(along, right) @ UP > 0
    mesh.grid("planks", P, picture, color.reshape(-1, 3), uv2=uv2, wrap=True, flip=not upside)
    for end in (0, rows):
        mesh.fan("planks", P[end, :-1], right * (1 if end else -1),
                 lambda pts, mid: np.stack([(pts - mid) @ UP * 0.5 + slip, (row[0] + 60 + (pts - mid) @ along * 300) / 2048.0], -1),
                 np.asarray(tone) * 0.30, np.full((P.shape[1], 2), [2.0, 2.0]))
    return P


def nail(mesh, rng, place):
    """A nail's head, hammered in a little askew."""
    r = rng.uniform(0.0045, 0.006)
    a = np.linspace(0, 2 * math.pi, 17)
    lean = unit(np.array([rng.normal(0, 0.12), 1, rng.normal(0, 0.12)]))
    side = unit(np.cross(lean, [0, 0, 1.0]))
    other = np.cross(lean, side)
    P = np.array([place + lean * hh + r * rr * (np.cos(a)[:, None] * side + np.sin(a)[:, None] * other) for rr, hh in ((1.0, -0.002), (1.0, 0.0008), (0.9, 0.0016), (0.6, 0.0023), (0.0, 0.0026))])
    uv = np.stack([(P - place) @ side, (P - place) @ other], -1) * 3 + rng.random(2)
    mesh.grid("iron", P, uv, srgb(0.95, 0.80, 0.70) * rng.uniform(0.7, 1.0), wrap=True)


def make_deck():
    rng = np.random.default_rng(11)
    mesh = Mesh()
    t = -4.2
    while t < END:
        width = float(np.clip(rng.normal(0.205, 0.022), 0.15, 0.255))
        gap = float(np.clip(rng.normal(0.015, 0.008), 0.004, 0.042))
        middle_t = t + width / 2
        t += width + gap
        if rng.random() < 0.012 and middle_t > 5:
            continue
        along, right = bearing(np.array(middle_t))
        yaw = math.radians(rng.normal(0, 1.15))
        c, s = math.cos(yaw), math.sin(yaw)
        right, along = right * c + along * s, along * c - right * s
        length = float(np.clip(rng.normal(1.62, 0.055), 1.46, 1.84))
        thick = float(rng.uniform(0.036, 0.046))
        along = unit(along + UP * rng.normal(0, 0.016))
        # Pale old boards, brown newer ones, green ones from the shade.
        kind = rng.random()
        tone = srgb(0.80, 0.78, 0.74) if kind < 0.55 else srgb(0.72, 0.62, 0.50) if kind < 0.80 else srgb(0.62, 0.64, 0.54) if kind < 0.93 else srgb(0.95, 0.90, 0.80)
        tone = tone * rng.uniform(0.72, 1.12)
        middle = at(middle_t, rng.normal(0, 0.022)) + UP * rng.normal(0, 0.0045)
        P = board(mesh, rng, middle, right, along, length, width, thick, tone, wear=rng.uniform(0.3, 1.0), split=rng.random() < 0.16, rows=150 if middle_t < 9 else 44 if middle_t < 15 else 14)
        if middle_t < 9:
            for side in (-1, 1):
                for off in (-0.26, 0.26):
                    if rng.random() < 0.06:
                        continue
                    u = side * 0.56 + rng.normal(0, 0.012)
                    v = off * width + rng.normal(0, 0.008)
                    tops = P.shape[1] - 14
                    i = np.argmin(np.abs((P[:, tops // 2] - middle) @ right - u))
                    j = np.argmin(np.abs((P[i, :tops] - middle) @ along - v))
                    nail(mesh, rng, P[i, j] + UP * 0.0003)
    write_glb("deck", mesh, {"planks": PLANKS, "iron": IRON})


# ---------------------------------------------------------------- what holds them up

def pile(mesh, rng, foot, head, r0, r1, sides=22, rows=16, tone=1.0, worn=True, material="timber", broken=0.0, checks=0):
    """A round post, not quite straight, not quite round, its head worn and split; `broken`:
    how far down one side of its head has gone, in metres; `checks`: how many long
    drying cracks run down it (it needs `sides` enough to hold them)."""
    foot, head = np.asarray(foot, float), np.asarray(head, float)
    long = np.linalg.norm(head - foot)
    s = np.linspace(0, 1, rows + 1)
    if worn:
        # Rows close together at its head, which is round, not cut.
        s = np.unique(np.concatenate([s[s < 1 - 0.05 / long], 1 - np.array([0.05, 0.035, 0.022, 0.012, 0.005, 0.001, 0.0]) / long]))
    seed = int(rng.integers(1 << 20))
    bend = np.stack([noise(s * 1.7 + 5, seed=seed), 0 * s, noise(s * 1.7 + 9, seed=seed + 1)], -1) * 0.012 * long
    path = foot + (head - foot) * s[:, None] + bend
    radius = r0 + (r1 - r0) * s
    if worn:
        left = np.clip((1 - s) * long / 0.045, 0, 1)
        radius = radius * (0.72 + 0.28 * np.sqrt(np.maximum(1 - (1 - left) ** 2, 0)))
    knots = [(rng.random() * 6.28, rng.random() * long, rng.uniform(0.05, 0.12)) for _ in range(4)]
    splits = [(rng.random() * 6.28, rng.uniform(0.06, 0.4)) for _ in range(3)]
    opened_ = [(6.28 * (k + rng.uniform(-0.3, 0.3)) / max(checks, 1), rng.uniform(0, 0.35) * long, rng.uniform(0.55, 1.0) * long, rng.uniform(0.09, 0.19), rng.uniform(0.028, 0.05)) for k in range(checks)]

    def rough(turn, along):
        out = 0.055 * noise(np.cos(turn) * 1.3 + 7, np.sin(turn) * 1.3, along * 1.4, seed=seed + 2)
        out = out + 0.022 * noise(np.cos(turn) * 6, np.sin(turn) * 6, along * 1.1, seed=seed + 3)
        for a, l, much in knots:
            off = np.angle(np.exp(1j * (turn - a)))
            out = out + much * np.exp(-((off / 0.35) ** 2) - (((along - l) / 0.045) ** 2))
        if worn:
            for a, deep in splits:
                off = np.angle(np.exp(1j * (turn - a - 0.3 * (long - along))))
                out = out - 0.16 * np.exp(-((off / 0.10) ** 2)) * step(long - deep, long, along)
        for k, (a, low, high, deep, wide) in enumerate(opened_):
            run = 0.30 * noise(along * 1.6, k * 3.1, seed=seed + 11) + 0.05 * noise(along * 14, k * 3.1, seed=seed + 12)
            off = np.angle(np.exp(1j * (turn - a - run)))
            there = step(low, low + 0.25, along) * step(high, high - 0.25, along)
            out = out - deep * there * np.exp(-((off / wide) ** 2)) + 0.02 * there * np.exp(-((off / 0.16) ** 2))
        return out

    push = None
    if broken:
        way_ = rng.random() * 6.28

        def push(P, turn, along):
            # Every place near its head sinks along the grain, more on one side, in splinters.
            deep = broken * (0.55 + 0.45 * np.cos(turn - way_)) * (0.75 + 0.5 * noise(turn * 3.1, seed=seed + 8)) + 0.02 * noise(turn * 9.0, seed=seed + 9)
            near = step(long - 0.30, long, along)
            return P - unit(head - foot) * (np.maximum(deep, 0) * near)[..., None]
    mesh.tube(material, path, radius, sides=sides, color=srgb(0.86, 0.82, 0.76) * tone, rough=rough, uv0=(rng.random(), rng.random()), push=push)
    return path


def beam(mesh, rng, a, b, wide, tall, tone=1.0, material="timber", rows=8):
    """A squared timber from `a` to `b`, its edges rounded, on its way a little crooked."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    ahead = unit(b - a)
    side = unit(np.cross(ahead, UP))
    up = np.cross(side, ahead)
    r = min(wide, tall) * 0.12
    bends = np.radians([0, 30, 60, 90])
    corner = np.stack([np.sin(bends), np.cos(bends)], -1) * r
    xy = []
    for sx, sy, order in ((1, 1, 1), (1, -1, -1), (-1, -1, 1), (-1, 1, -1)):
        for c in corner[::order]:
            xy.append((sx * (wide / 2 - r + c[0]), sy * (tall / 2 - r + c[1])))
    xy = np.array(xy + xy[:1])
    x, y = xy[:, 0], xy[:, 1]
    s = np.linspace(0, 1, rows + 1)
    long = np.linalg.norm(b - a)
    seed = int(rng.integers(1 << 20))
    path = a + (b - a) * s[:, None] + side * 0.008 * noise(s * 3, seed=seed)[:, None]
    P = path[:, None] + side * x[None, :, None] + up * y[None, :, None]
    P = P + side * (0.004 * noise(s[:, None] * long * 3, x * 20, y * 20, seed=seed + 1))[..., None]
    P[:, -1] = P[:, 0]
    round_ = np.concatenate([[0], np.cumsum(np.hypot(np.diff(x), np.diff(y)))])
    uv = np.stack([np.broadcast_to(round_ + rng.random(), P.shape[:2]), np.broadcast_to((s * long)[:, None] + rng.random(), P.shape[:2])], -1)
    shade = srgb(0.86, 0.82, 0.76) * tone
    mesh.grid(material, P, uv, shade, wrap=True)
    for end in (0, rows):
        mesh.fan(material, P[end, :-1], ahead * (1 if end else -1), lambda pts, mid: np.stack([(pts - mid) @ side, (pts - mid) @ up], -1) + 0.3, shade * 0.5)


def rope(mesh, path, thick, twist=26.0, sides=8, tone=1.0, every=0.004):
    """A laid rope along `path`: three strands turned round one another."""
    path = np.asarray(path, float)
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    m = max(int(along[-1] / every), 4)
    s = np.linspace(0, along[-1], m)
    line = np.stack([np.interp(s, along, path[:, k]) for k in range(3)], -1)
    ahead = unit(np.gradient(line, axis=0))
    side = np.empty_like(line)
    now = UP if abs(ahead[0] @ UP) < 0.8 else np.array([1.0, 0, 0])
    for i in range(m):
        now = unit(now - ahead[i] * (now @ ahead[i]))
        side[i] = now
    other = np.cross(ahead, side)
    turn = s * twist / (thick / 0.012)
    for k in range(3):
        a = turn + 2 * math.pi * k / 3
        strand = line + (np.cos(a)[:, None] * side + np.sin(a)[:, None] * other) * thick * 0.27
        mesh.tube("rope", strand, thick * 0.30, sides=sides, color=srgb(0.86, 0.76, 0.60) * tone * (0.88 + 0.08 * k), scale=(9.0, 2.0), caps=True, uv0=(0.37 * k, 0.0),
                  rough=lambda b, l: 0.10 * noise(np.cos(b) * 2 + k, np.sin(b) * 2, l * 90, seed=77 + k))


def coil(middle, axis, radius, rise, turns, start=0.0, points=44, seed=1):
    """A rope's way round a post: places round `axis`, a turn beside the last."""
    axis = unit(axis)
    side = unit(np.cross(axis, [0.3, 0.1, 1.0]))
    other = np.cross(axis, side)
    a = np.linspace(0, turns * 2 * math.pi, int(turns * points) + 1)
    r = radius * (1 + 0.02 * noise(a * 0.8, seed=seed))
    return middle + (np.cos(a + start) * r)[:, None] * side + (np.sin(a + start) * r)[:, None] * other + axis * (a / (2 * math.pi) * rise)[:, None]


def lantern_post(mesh, rng, i, near=None):
    """The post of lantern `i`: a pile taller than its neighbours, an arm with a brace, an iron
    hook, a mooring rope round some; `near`: finely (left out: the first three). Where the
    lantern hangs."""
    t, side, tall, arm, lean_t, lean_s = LANTERNS[i]
    along, right = bearing(np.array(t))
    foot = at(t, side * 0.93, y=-0.9)
    head = at(t, side * 0.93) + UP * tall + along * math.tan(math.radians(lean_t)) * tall + right * math.tan(math.radians(lean_s)) * tall
    near = i < 3 if near is None else near
    r = rng.uniform(0.052, 0.060)
    pile(mesh, rng, foot, head, r * 1.25, r, sides=200 if i == 0 else 96 if near else 16, rows=190 if i == 0 else 70 if near else 12, tone=0.95, checks=5 if i == 0 else 4 if near else 0)
    # The arm: a peg through the post, a little up at its end.
    root = head - UP * 0.13
    tip = root - right * side * arm + UP * 0.035
    pile(mesh, rng, root + right * side * 0.10, tip, 0.021, 0.016, sides=30 if near else 9, rows=20 if near else 4, tone=0.9)
    # Its brace, from the post up to under the arm.
    low = head - UP * 0.36 - right * side * r * 0.7
    pile(mesh, rng, low, root - right * side * arm * 0.62 + UP * 0.012, 0.012, 0.011, sides=24 if near else 7, rows=16 if near else 3, tone=0.85, worn=False)
    hang = tip + right * side * 0.030 - UP * 0.018
    # The hook: a turn of iron over the arm, its end bent up under it.
    a = np.linspace(-0.45 * math.pi, 1.25 * math.pi, 30)
    ring = hang + UP * 0.016 + 0.0225 * (np.cos(a)[:, None] * right * side + np.sin(a)[:, None] * UP)
    b = np.linspace(math.pi, 2.05 * math.pi, 22)
    eye = hang - UP * 0.058 + 0.011 * (np.cos(b)[:, None] * right * side + np.sin(b)[:, None] * UP) + right * side * 0.011
    line = spline(np.vstack([ring[4::4], hang - UP * 0.030, eye[::4]]), 90)
    mesh.tube("iron", line, 0.0033, sides=14, color=srgb(0.9, 0.85, 0.8), scale=(6, 6))
    if i == 0:
        # The rope's end: tucked over its turns, then hanging down the post, frayed.
        axis = unit(head - foot)
        level = head - UP * 0.86
        out = unit(-right * side * 0.75 + along * -0.66)
        r_ = r * 1.24
        tuck = spline([level + axis * 0.115 + out * (r_ + 0.006), level + axis * 0.096 + out * (r_ + 0.019), level + axis * 0.05 + out * (r_ + 0.0225) + along * 0.006, level + axis * 0.0 + out * (r_ + 0.018) + along * 0.010, level - axis * 0.03 + out * (r_ + 0.011) + along * 0.012, level - axis * 0.12 + out * (r_ + 0.010) + along * 0.020, level - axis * 0.21 + out * (r_ + 0.014) + along * 0.010, level - axis * 0.28 + out * (r_ + 0.020) + along * 0.022], 90)
        rope(mesh, tuck, 0.0135, every=0.0035, sides=10)
        for k in range(26):
            end = tuck[-1] + rng.normal(0, 0.003, 3)
            hair = spline([end, end - axis * 0.018 + rng.normal(0, 0.005, 3), end - axis * rng.uniform(0.03, 0.06) + rng.normal(0, 0.014, 3)], 9)
            mesh.tube("rope", hair, np.linspace(0.0011, 0.0004, 9), sides=5, color=srgb(0.86, 0.76, 0.60) * 0.9, caps=False)
    if i in (0, 1, 3):
        # A mooring rope made fast round it.
        level = head - UP * (0.86 if i == 0 else 0.95)
        rope(mesh, coil(level, unit(head - foot), r * 1.24 + 0.006, 0.0142, 6.4 if i == 0 else 4.2, start=1.0, seed=i), 0.0135, every=0.0035 if i == 0 else 0.006 if near else 0.03, sides=10 if i == 0 else 7 if near else 3)
    return hang - UP * 0.0655


def lamp_pole(mesh, rng):
    """A lamp on a leaning pole out in the water: it marks the way in for the boat, and the
    still water under it carries it. Where the lantern hangs."""
    pile(mesh, rng, (-1.02, -0.9, -12.45), (-1.17, 1.72, -12.50), 0.062, 0.044, sides=48, rows=40, tone=0.75, broken=0.05)
    pile(mesh, rng, (-1.06, 1.545, -12.50), (-1.42, 1.590, -12.50), 0.018, 0.013, sides=20, rows=10, tone=0.8)
    hang = np.array([-1.395, 1.572, -12.50])
    a = np.linspace(-0.45 * math.pi, 1.25 * math.pi, 30)
    ring = hang + UP * 0.012 + 0.0195 * (np.cos(a)[:, None] * np.array([1.0, 0, 0]) + np.sin(a)[:, None] * UP)
    mesh.tube("iron", spline(np.vstack([ring[4::4], hang - UP * 0.030, hang + np.array([0.004, -0.064, 0]), hang + np.array([0.012, -0.060, 0])]), 60), 0.0033, sides=12, color=srgb(0.9, 0.85, 0.8), scale=(6, 6))
    return hang - UP * 0.0615


def make_timber():
    rng = np.random.default_rng(23)
    mesh = Mesh()
    # Two long bearers under the boards, joined at the piles.
    t = -4.6
    while t < END:
        nxt = min(t + PILES, END + 0.4)
        near = t < 14
        for side in (-0.56, 0.56):
            low = 0.046 + 0.085
            beam(mesh, rng, at(t - 0.1, side) - UP * low, at(nxt + 0.1, side) - UP * low, 0.11, 0.17, tone=rng.uniform(0.5, 0.8))
        for side in (-1, 1):
            out = side * rng.uniform(0.69, 0.76)
            tall = rng.uniform(-0.10, -0.03) if rng.random() < 0.55 else rng.uniform(0.05, 0.30)
            if t < 4:
                tall = min(tall, -0.06)        # none stands into the opening picture's foot
            foot = at(t + rng.normal(0, 0.04), out + side * rng.uniform(0.02, 0.10), y=-0.8)
            head = at(t + rng.normal(0, 0.03), out + side * 0.09) + UP * tall
            pile(mesh, rng, foot, head, rng.uniform(0.066, 0.085), rng.uniform(0.056, 0.07), sides=36 if near else 14, rows=24 if near else 6, tone=rng.uniform(0.55, 0.95))
        beam(mesh, rng, at(t, -0.80) - UP * 0.30, at(t, 0.80) - UP * 0.30, 0.10, 0.12, tone=0.55)
        t = nxt
    hangs = [lantern_post(mesh, rng, i) for i in range(len(LANTERNS))]
    # The boat's line, from its stem to a pile on the causeway, slack over the water.
    a = math.radians(BOAT[3])
    stem = np.array([BOAT[0], BOAT[1] + 0.60, BOAT[2]]) + 1.98 * np.array([math.cos(a), 0, -math.sin(a)])
    post = at(8.7, 0.84)
    pile(mesh, rng, at(8.7, 0.90, y=-0.8), post + UP * 0.42, 0.075, 0.062, sides=36, rows=24, tone=0.8)
    q = np.linspace(0, 1, 60)
    hand = post + UP * 0.17
    line = stem + (hand - stem) * q[:, None] - UP * (4 * 0.26 * q * (1 - q) + 0.10 * np.sin(math.pi * q ** 1.7))[:, None]
    rope(mesh, line, 0.013, sides=7, every=0.007, tone=0.9)
    rope(mesh, coil(post + UP * 0.12, UP, 0.079, 0.0142, 4.3, start=2.2, seed=9), 0.0135, sides=7, every=0.007)
    # A few loose piles off the causeway, all that is left of an older one.
    old = np.random.default_rng(5)
    for x, z, tall, lx, lz in ((-1.9, -27.0, 0.46, 0.16, 0.02), (-4.4, -13.0, 0.30, -0.05, 0.10), (-2.75, -8.2, 0.62, -0.13, -0.04), (-3.35, -10.9, 0.33, 0.10, 0.08), (-3.1, -13.6, 0.70, 0.05, -0.15), (-3.9, -17.0, 0.40, -0.12, 0.0), (0.1, -21.5, 0.34, 0.1, 0.05), (-6.0, -26.0, 0.44, -0.1, 0.1)):
        foot = np.array([x - lx, -0.8, z - lz])
        head = np.array([x + lx * tall, tall, z + lz * tall])
        pile(mesh, old, foot, head, 0.080, 0.046, sides=36, rows=26, tone=0.6, broken=old.uniform(0.05, 0.16))
    x, y, z = PERCH
    pile(mesh, old, (x + 0.03, -0.8, z), (x, y, z), 0.085, 0.072, sides=36, rows=26, tone=0.6)
    hangs.append(lamp_pole(mesh, old))
    write_glb("timber", mesh, {"timber": TIMBER, "iron": IRON, "rope": ROPE})
    return hangs


# ---------------------------------------------------------------- the marsh: mud and water

# Mud that stands out of the water: x, z, half its length, half its width, its turn, how high.
MUD = [
    (6.0, -11.0, 2.3, 1.5, 20, 0.50),
    (-5.2, -9.0, 2.9, 1.5, -25, 0.40),
    (4.6, -5.0, 1.5, 0.8, 80, 0.16),
    (-6.5, -19.0, 4.0, 2.0, 15, 0.42),
    (12.5, -21, 4.5, 2.4, -10, 0.45),
    (-2.6, -30, 3.8, 1.7, 5, 0.36),
    (-12, -34, 6, 3, 10, 0.55),
    (16.5, -36, 5, 3, -20, 0.5),
    (3.0, -56, 8, 3.2, 4, 0.6),
]


def mud(x, z):
    """The marsh's floor, metres over the water: mostly under it."""
    x, z = np.asarray(x, float), np.asarray(z, float)
    h = -0.42 + 0 * x
    ragged = rolling(x * 0.9 + 3, z * 0.9, seed=71, octaves=4)
    for px, pz, long, wide, turn, tall in MUD:
        c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        u, v = ((x - px) * c + (z - pz) * s) / long, ((z - pz) * c - (x - px) * s) / wide
        near = 1 - np.sqrt(u * u + v * v) + 0.42 * ragged
        h = np.maximum(h, -0.42 + (tall + 0.42) * step(-0.05, 0.75, near))
    # The marsh's edge, far off on either side: land the trees stand on.
    off = np.abs(x - 4 + 0.12 * z)
    h = np.maximum(h, -0.42 + 1.1 * step(17, 27, off + 4 * rolling(x * 0.07, z * 0.07, seed=81)))
    h = np.maximum(h, -0.42 + 1.2 * step(66, 78, -z + 5 * rolling(x * 0.06 + 9, z * 0.06, seed=82)))
    return h + 0.05 * rolling(x * 1.7, z * 1.7, seed=72, octaves=4) + 0.022 * rolling(x * 7.1, z * 7.1, seed=73, octaves=3) * step(-0.1, 0.05, h)


def make_bank():
    mesh = Mesh()
    for x0, x1, z0, z1, cell in ((-10, 10, -24, 3, 0.075), (-60, 70, -110, -24, 0.7), (-60, -10, -24, 8, 0.7), (10, 70, -24, 8, 0.7)):
        xs, zs = np.arange(x0, x1 + cell / 2, cell), np.arange(z0, z1 + cell / 2, cell)
        X, Z = np.meshgrid(xs, zs)
        Y = mud(X, Z)
        dz, dx = np.gradient(Y, cell)
        N = unit(np.stack([-dx, np.ones_like(dx), -dz], -1))
        rows, cols = X.shape
        a = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1)[None]).reshape(-1)
        faces = np.stack([a, a + cols, a + 1, a + 1, a + cols, a + cols + 1], 1).reshape(-1, 3)
        faces = faces[Y.reshape(-1)[faces].max(1) > -0.045]
        used = np.unique(faces)
        if not len(used):
            continue
        again = np.full(rows * cols, -1)
        again[used] = np.arange(len(used))
        P = np.stack([X, Y, Z], -1).reshape(-1, 3)[used]
        mesh.add("mud", P, N.reshape(-1, 3)[used], P[:, [0, 2]] / 2.1, (1, 1, 1), again[faces])
    write_glb("bank", mesh, {"mud": painted("mud.jpg", "mud_n.jpg", "mud_s.jpg")})


SHEET = (-24.0, 40.0, -80.0, 8.0)     # the water under the shade's picture: x and z


def make_water(wide=1024, tall=1408):
    """The water's sheet, and art/scan/under.png: how much of the sky it sees, little under
    the deck."""
    x = SHEET[0] + (np.arange(wide) + 0.5) / wide * (SHEET[1] - SHEET[0])
    z = SHEET[2] + (np.arange(tall) + 0.5) / tall * (SHEET[3] - SHEET[2])
    X, Z = np.meshgrid(x, z)
    off = np.abs(X - way(-Z)) * np.cos(np.arctan((way(-Z + 0.1) - way(-Z - 0.1)) / 0.2))
    shade = 1 - 0.86 * step(1.05, 0.55, off) * step(END + 1.0, END - 0.5, -Z)
    # Near the lens the reeds and the bank stand round it: it lies in their shade.
    shade = shade * (0.50 + 0.50 * step(3.0, 15.0, -Z))
    png(os.path.join(SCAN, "under.png"), np.repeat(np.round(shade * 255)[..., None], 3, 2))
    mesh = Mesh()
    far = 400.0
    X, Z = np.meshgrid([-far, SHEET[0], SHEET[1], far], [-far, SHEET[2], SHEET[3], far])
    P = np.stack([X, 0 * X, Z], -1)
    U, V = np.clip((X - SHEET[0]) / (SHEET[1] - SHEET[0]), 0, 1), np.clip((Z - SHEET[2]) / (SHEET[3] - SHEET[2]), 0, 1)
    mesh.grid("water", P, np.stack([U, V], -1), (1, 1, 1), flip=True, normals=np.broadcast_to(UP, P.shape))
    write_glb("water", mesh, {"water": {**painted(rough=0.05, factor=srgb(0.10, 0.11, 0.10)), "occlusionTexture": "under.png"}})


# ---------------------------------------------------------------- what grows

def blades(mesh, material, lines, widths, colors, curl=0.35, soft=0.55, across=5, seed=0, tear=0.0, scale=(1.0, 1.0)):
    """Leaves: each a sheet along its line (n by m by 3), curled across its width (`curl`:
    how deep, of its half width), its edges nicked (`tear`), the fibres of its picture
    running along it."""
    n, m = lines.shape[:2]
    ahead = unit(np.gradient(lines, axis=1))
    side = unit(np.cross(ahead, UP + np.array([1e-3, 0, 2e-3])))
    face = np.cross(side, ahead)
    q = np.linspace(-1, 1, across)
    half = widths / 2
    edge = np.ones((n, m, across))
    if tear > 0:
        i, j = np.meshgrid(np.arange(n), np.linspace(0, 1, m), indexing="ij")
        for k in (0, across - 1):
            edge[:, :, k] = 1 - tear * (0.5 + 0.5 * noise(i * 7.31, j * 9, 3.0 * k, seed=seed)) - tear * 1.6 * step(0.45, 0.8, noise(i * 3.7, j * 21, 3.0 * k, seed=seed + 1))
    curls = np.broadcast_to(np.asarray(curl, float), (n,))[:, None, None]
    out = half[:, :, None] * q * edge
    lift = half[:, :, None] * curls * (q ** 2)
    P = lines[:, :, None] + side[:, :, None] * out[..., None] + face[:, :, None] * lift[..., None]
    N = unit(face[:, :, None] - side[:, :, None] * (2 * curls * q)[..., None])
    N = N * np.where((N[:, :, across // 2] @ UP)[:, :, None, None] < 0, -1, 1)
    N = unit(N + UP * soft)
    along = np.concatenate([np.zeros((n, 1)), np.cumsum(np.linalg.norm(np.diff(lines, axis=1), axis=2), axis=1)], 1)
    slip = hashed(np.arange(n), 0 * np.arange(n), 0 * np.arange(n), seed + 9)
    uv = np.stack([slip[:, None, None] + 0.09 * scale[0] * q * np.ones((n, m, 1)), slip[:, None, None] * 7 + along[..., None] * 1.6 * scale[1] * np.ones(across)], -1)
    col = np.repeat(colors[:, :, None], across, 2) if colors.ndim == 3 else np.broadcast_to(colors[:, None, None], (n, m, across, 3))
    if across > 2:
        # The rib is paler, the edges darker.
        col = col * (1.10 - 0.28 * np.abs(q))[None, None, :, None]
    a = np.arange(n)[:, None, None] * (m * across) + np.arange(m - 1)[None, :, None] * across + np.arange(across - 1)[None, None]
    a = a.reshape(-1)
    faces = np.stack([a, a + across, a + 1, a + 1, a + across, a + across + 1], 1).reshape(-1, 3)
    mesh.add(material, P, N, uv, col.reshape(-1, 3), faces, np.stack([np.broadcast_to((q + 1) / 2, (n, m, across)), np.broadcast_to(np.linspace(0, 1, m)[None, :, None], (n, m, across))], -1))


# How finely a clump of reeds or a tussock is drawn: rows along a cane, a leaf and a hair, the
# sides of a cane, places across a leaf, one cane, leaf or hair kept of so many (each then that
# much wider), and whether canes have joints and leaves torn edges. NEAR is for the lens.
NEAR = dict(cane=26, sides=7, canes=1, leaf=14, across=5, leaves=1, hair=7, hairs=1, hair_wide=1.0, worn=True)
FAR = dict(cane=8, sides=3, canes=1, leaf=6, across=2, leaves=1, hair=3, hairs=3, hair_wide=2.4, worn=False)


def reed_clump(seed, stems=46, spread=0.42, tall=(1.35, 2.25), broken=0.16, how=NEAR):
    """Common reed in winter: thin canes with their joints, long leaves bent and curled to
    one side of them, a plume; `how` finely. One seed is one clump, however it is drawn."""
    rng = np.random.default_rng(seed)
    mesh = Mesh()
    lean = rng.random() * 2 * math.pi
    lead = np.array([math.cos(lean), 0, math.sin(lean)])
    leaf_lines, leaf_widths, leaf_colors, leaf_curls = [], [], [], []
    hair_lines, hair_widths, hair_colors = [], [], []
    rows, leaf_rows, hair_rows = how["cane"], how["leaf"], how["hair"]
    for i in range(stems):
        a, r = rng.random() * 2 * math.pi, spread * math.sqrt(rng.random())
        foot = np.array([math.cos(a) * r, -0.12, math.sin(a) * r])
        high = rng.uniform(*tall) * (1 - 0.25 * r / spread)
        snapped = rng.random() < broken
        s = np.linspace(0, 1, 9)
        out = unit(np.array([math.cos(a), 0, math.sin(a)]) * 0.5 + lead * 0.8 + rng.normal(0, 0.5, 3) * FLAT)
        arch = rng.uniform(0.03, 0.16) * high
        line = foot + UP * (s * high)[:, None] + out * (arch * s ** 2.1 + r * 0.25 * s)[:, None]
        line += np.stack([noise(s * 2, seed=seed * 91 + i), 0 * s, noise(s * 2 + 7, seed=seed * 91 + i)], -1) * 0.018 * high * s[:, None]
        bend_at, fall = rng.integers(3, 7), unit(out + rng.normal(0, 0.6, 3) * FLAT - UP * rng.uniform(0.1, 1.4))
        if snapped:
            for j in range(bend_at + 1, 9):
                line[j] = line[bend_at] + fall * (s[j] - s[bend_at]) * high + UP * -0.05 * (j - bend_at) ** 2 * 0.1
            line = np.vstack([spline(line[:bend_at + 1], rows // 2), spline(line[bend_at:], rows - rows // 2 + 1)[1:]])
        else:
            line = spline(line, rows)
        s = np.linspace(0, 1, len(line))
        dry = rng.random()
        cane = srgb(0.80, 0.71, 0.52) * rng.uniform(0.5, 1.0) if dry < 0.75 else srgb(0.58, 0.58, 0.38) * rng.uniform(0.55, 0.95)
        shade = 0.25 + 0.75 * step(0.0, 0.45, s)
        thick = np.interp(s, [0, 1], [rng.uniform(0.0036, 0.0048), 0.0013])
        joint = rng.uniform(0.13, 0.19)
        first = rng.random() * joint
        rough = (lambda b, l: 0.32 * np.exp(-(((np.mod(l + first, joint) - joint / 2) / 0.006) ** 2)) * np.ones_like(b)) if how["worn"] else None
        lies = (rng.random(), rng.random())
        if i % how["canes"] == 0:
            mesh.tube("reed", line, thick * how["canes"] ** 0.7, sides=how["sides"], color=cane[None] * shade[:, None], caps=False, scale=(6.0, 1.6), rough=rough, uv0=lies)
        for j in range(rng.integers(3, 7)):
            h = rng.uniform(0.22, 0.90)
            k = h * (len(line) - 1)
            root = np.array([np.interp(k, np.arange(len(line)), line[:, q]) for q in range(3)])
            spin = unit(out * 0.7 + rng.normal(0, 0.8, 3) * FLAT)
            long = rng.uniform(0.26, 0.58) * (1.15 - 0.5 * h)
            q = np.linspace(0, 1, 8)
            rise, droop = rng.uniform(0.5, 1.3), rng.uniform(0.5, 1.9)
            reach = (q - 0.14 * droop * q ** 2.4) * long * 0.92
            leaf = root + spin * reach[:, None] + UP * ((rise * q - (rise * 0.75 + droop * 0.6) * q ** 2) * long * 0.72)[:, None]
            folds, where = rng.random() < 0.22, rng.integers(3, 6)
            if folds:
                leaf[where:] = leaf[where] + (leaf[where:] - leaf[where]) * 0.5 - UP * ((q[where:] - q[where]) * long * 0.9)[:, None]
            leaf += unit(np.cross(spin, UP)) * (noise(q * 2.2, seed=seed * 13 + i * 11 + j) * 0.05 * long)[:, None] * q[:, None]
            leaf_lines.append(spline(leaf, leaf_rows))
            f = np.linspace(0, 1, leaf_rows)
            leaf_widths.append(how["leaves"] ** 0.7 * rng.uniform(0.011, 0.022) * np.interp(f, [0, 0.12, 0.35, 0.6, 0.8, 0.93, 1.0], [0.5, 0.9, 1.0, 0.86, 0.58, 0.25, 0.02]))
            tint = srgb(0.82, 0.72, 0.50) if rng.random() < 0.68 else srgb(0.58, 0.60, 0.36)
            leaf_colors.append((tint * rng.uniform(0.42, 0.98) * (0.4 + 0.6 * step(0.0, 0.5, h)))[None] * (1 - 0.35 * step(0.6, 1.0, f) * rng.random())[:, None])
            leaf_curls.append(rng.uniform(0.15, 0.95))
            if len(leaf_curls) and (i * 7 + j) % how["leaves"]:
                for kept in (leaf_lines, leaf_widths, leaf_colors, leaf_curls):
                    kept.pop()
        plumed, size, lay = rng.random() < 0.78, rng.uniform(0.16, 0.27), unit(out + rng.normal(0, 0.3, 3) * FLAT)
        for j in range(56):
            h, long, wide = rng.random() ** 0.8, rng.uniform(0.6, 1.1), rng.uniform(0.0016, 0.0036)
            spray = unit(lay * rng.uniform(0.3, 1.0) + rng.normal(0, 0.55, 3) * np.array([1, 0.2, 1]) + UP * rng.uniform(0.5, 1.4))
            sag, tone = rng.uniform(0.3, 0.7), rng.uniform(0.5, 1.15)
            if snapped or not plumed or j % how["hairs"]:
                continue
            # The plume: many fine hairs, all to one side.
            root = line[-1] - UP * (h * size * 0.85) + lay * 0.004
            long *= size * (0.24 + 0.55 * h)
            q = np.linspace(0, 1, hair_rows)
            hair_lines.append(root + spray * (q * long)[:, None] + (lay * 0.5 - UP * 0.75) * ((q ** 2) * long * sag)[:, None])
            hair_widths.append(wide * how["hair_wide"] * np.interp(q, [0, 0.3, 0.7, 1], [0.5, 1.0, 0.9, 0.15]))
            hair_colors.append(srgb(0.70, 0.60, 0.50) * tone)
    blades(mesh, "reed", np.array(leaf_lines), np.array(leaf_widths), np.array(leaf_colors), curl=np.array(leaf_curls), across=how["across"], seed=seed, tear=0.22 if how["worn"] else 0)
    if hair_lines:
        blades(mesh, "reed", np.array(hair_lines), np.array(hair_widths), np.array(hair_colors), curl=0.0, across=2, seed=seed + 1)
    return mesh


def sedge(seed, count=300, tall=(0.42, 0.86), spread=0.13, how=(12, 3, 1), thin=1.0, green=0.38):
    """A tussock: hundreds of narrow blades out of one foot, most of them last year's. `how`:
    rows along a blade, places across it, one blade kept of so many."""
    rows, across, every = how
    rng = np.random.default_rng(seed)
    n = count
    a = rng.random(n) * 2 * math.pi
    r = spread * np.sqrt(rng.random(n))
    out = np.stack([np.cos(a), 0 * a, np.sin(a)], -1)
    turn = rng.normal(0, 0.45, n)
    out2 = np.stack([np.cos(a + turn), 0 * a, np.sin(a + turn)], -1)
    high = rng.uniform(*tall, n) * (1 - 0.2 * r / spread)
    droop = rng.uniform(0.25, 1.5, n)
    q = np.linspace(0, 1, rows)
    reach = high * rng.uniform(0.25, 0.75, n) * (0.5 + 0.6 * droop)
    lines = out[:, None] * r[:, None, None] + out2[:, None] * (reach[:, None] * q ** 1.45)[..., None] + UP * (high[:, None] * (1.25 * q - 0.62 * (droop[:, None] * 0.8 + 0.2) * q ** 2.4) - 0.05)[..., None]
    lines = lines + 0.014 * np.stack([np.stack([noise(q * 3 + i, seed=seed + 5), 0 * q, noise(q * 3 + i, seed=seed + 6)], -1) for i in range(n)])
    widths = rng.uniform(0.0030, 0.0064, n)[:, None] * np.interp(q, [0, 0.2, 0.6, 0.85, 1.0], [0.8, 1.0, 0.8, 0.45, 0.04]) * (1.0 if across > 2 else 1.5) * every ** 0.7 * thin
    dead = rng.random(n) < 1 - green
    tint = np.where(dead[:, None], srgb(0.80, 0.67, 0.44), srgb(0.46, 0.50, 0.24)) * rng.uniform(0.38, 1.05, n)[:, None]
    shade = 0.20 + 0.80 * step(0.0, 0.55, q)
    mesh = Mesh()
    blades(mesh, "reed", lines[::every], widths[::every], (tint[:, None] * shade[None, :, None])[::every], curl=rng.uniform(0.2, 0.9, n)[::every], across=across, seed=seed, tear=0.12 if across > 2 else 0)
    return mesh


def grow(seed, tall=11.0, girth=0.17, lean=(0.0, 0.0), crown=0.28, levels=4, droop=0.10, spread=1.0, fine=1.0, sides=(20, 10, 6, 4), trunk=None, thin=1.0, points=(1, 1, 1, 1, 1), flat=9, every=1):
    """A bare tree: a trunk that wanders, limbs that rise and then hang, twigs. The way
    each one goes is its parent's, turned out, then bent up to the light and down by its
    weight. For far off: limbs from level `flat` on are ribbons, as twigs are, and one twig
    is kept of `every` so many, wider and paler for the rest."""
    rng = np.random.default_rng(seed)
    mesh = Mesh()
    twigs, seen = {}, [0]
    tone = srgb(0.74, 0.70, 0.66)

    def ribbon(line, width, color):
        kept = twigs.setdefault(len(line), ([], [], []))
        for one, value in zip(kept, (line, width, color)):
            one.append(value)

    def limb(root, ahead, long, level):
        m = (13, 9, 7, 6, 5)[level]
        places, d = [root], ahead
        for _ in range(1, m):
            d = unit(d + rng.normal(0, (0.10, 0.20, 0.25, 0.30, 0.34)[level], 3) + UP * (0.05, 0.10, 0.05, -0.02, -droop)[level])
            places.append(places[-1] + d * long / (m - 1))
        return spline(places, int((40, 22, 14, 9, 7)[level] * points[level]))

    def branch(root, ahead, long, thick, level):
        line = limb(root, ahead, long, level)
        if level == 0 and trunk is not None:
            line = trunk
        m = len(line)
        s = np.linspace(0, 1, m)
        if level >= levels:
            shade, seen[0] = rng.uniform(0.35, 0.8), seen[0] + 1
            if seen[0] % every == 0:
                ribbon(line, thick * 2 * every ** 0.6 * np.linspace(1, 0.35, m), tone * shade)
            return
        radius = thick * (1 - (1 - (0.30 if level == 0 else 0.25)) * s ** 0.9)
        rough = None
        if level == 0:
            radius = radius * (1 + 0.75 * np.exp(-s * tall / 0.28))
            key = seed * 7 + 1

            def rough(turn, along):
                flare = np.exp(-along / 0.45)
                return 0.10 * noise(np.cos(turn) * 1.1 + 3, np.sin(turn) * 1.1, along * 0.7, seed=key) + flare * 0.42 * np.maximum(0, np.cos(turn * 4 + 1.0 + 0.6 * np.sin(turn))) ** 2 + 0.03 * noise(np.cos(turn) * 7, np.sin(turn) * 7, along * 2.5, seed=key + 1)
        lies = (rng.random(), rng.random())
        if level >= flat:
            ribbon(line, radius * 2, tone * 0.5)
        else:
            mesh.tube("bark", line, radius, sides=sides[min(level, len(sides) - 1)], color=tone * (0.7 if level == 0 else 0.62), scale=(0.7, 0.7), rough=rough, caps=False, uv0=lies)
        kids = int(round((9, 7, 6, 5)[level] * (fine if level > 1 else 1.0) * (thin if level > 0 else 1.0)))
        first = crown if level == 0 else 0.22
        turn = rng.random() * 6.28
        for j in range(kids + (1 if level < 2 else 0)):
            h = min(first + (1 - first) * ((j + rng.random() * 0.9) / (kids + 0.5)) ** 0.9, 1.0)
            k = h * (m - 1)
            spot = np.array([np.interp(k, np.arange(m), line[:, q]) for q in range(3)])
            i = min(int(k), m - 2)
            along = unit(line[i + 1] - line[i])
            turn += 2.4 + rng.normal(0, 0.5)
            side = unit(np.cross(along, UP + 0.01 * rng.normal(0, 1, 3)))
            out = side * math.cos(turn) + np.cross(side, along) * math.sin(turn)
            open_ = math.radians(rng.uniform(32, 66)) * spread * (0.72 if h > 0.92 else 1.0)
            share = (0.62, 0.55, 0.52, 0.50)[level] * (1.0 - 0.48 * h if level == 0 else 1.0 - 0.35 * h) * rng.uniform(0.7, 1.15)
            r = max(np.interp(h, s, radius) * rng.uniform(0.45, 0.68), 0.0035)
            branch(spot, unit(along * math.cos(open_) + out * math.sin(open_)), long * share, r, level + 1)

    branch(np.array([0.0, -0.25, 0.0]), unit(np.array([math.tan(math.radians(lean[0])), 1.0, math.tan(math.radians(lean[1]))])), tall, girth, 0)
    for lines, widths, colors in twigs.values():
        blades(mesh, "bark", np.array(lines), np.array(widths), np.array(colors), curl=0.0, soft=0.3, across=2, seed=seed)
    return mesh


def fallen(rng_seed=7):
    """Last autumn's leaves, wet and flat on the boards, some curled at the rim: each cut
    along the outline of a scanned leaf, not laid as a card."""
    outline = opened(os.path.join(SCAN, "leaf_mask.png"), 512, 512)[..., 0] > 0.5
    rng = np.random.default_rng(rng_seed)
    # The six leaves of the picture, three across and two down.
    cells = []
    for r in range(2):
        for c in range(3):
            part = outline[r * 256:(r + 1) * 256, c * 170:(c + 1) * 170]
            ys = np.where(part.any(1))[0]
            rows = np.linspace(ys[0], ys[-1], 30)
            edges = []
            for y in rows:
                xs = np.where(part[int(round(y))])[0]
                edges.append((xs[0], xs[-1]) if len(xs) else (85, 85))
            cells.append((r, c, rows, np.array(edges, float)))
    mesh = Mesh()

    def leaf(place, turn, size, normal_up=UP, curl=0.2, tone=1.0):
        r, c, rows, edges = cells[rng.integers(6)]
        across = 9
        q = np.linspace(0, 1, across)
        px = edges[:, :1] + (edges[:, 1:] - edges[:, :1]) * q
        py = np.repeat(rows[:, None], across, 1)
        u, v = (px + c * 170) / 512, (py + r * 256) / 512
        long = rows[-1] - rows[0]
        x, y = (px - 85) / long * size, (py - rows.mean()) / long * size
        d = np.hypot(x, y) / size
        key = int(rng.integers(1 << 20))
        h = 0.0012 + curl * size * (1.6 * np.abs(q - 0.5) ** 2 * rng.uniform(0.2, 1.4) + 1.1 * np.maximum(d - 0.25, 0) ** 2) + 0.05 * size * noise(x / size * 5, y / size * 5, seed=key) * curl
        cs, sn = math.cos(turn), math.sin(turn)
        P = place + np.stack([x * cs - y * sn, h, x * sn + y * cs], -1)
        mesh.grid("leaf", P, np.stack([u, v], -1), srgb(0.95, 0.80, 0.62) * tone, flip=False)

    for _ in range(34):
        t, side = rng.uniform(0.2, 9.0), rng.normal(0, 0.42)
        if abs(side) > 0.72:
            continue
        leaf(at(t, side) + UP * 0.0035, rng.random() * 6.28, rng.uniform(0.05, 0.095), curl=rng.uniform(0.05, 0.5), tone=rng.uniform(0.35, 0.9))
    for _ in range(150):
        x, z = rng.uniform(-6, 7), rng.uniform(-15, 1)
        if abs(x - float(way(-z))) < 0.95 or float(mud(x, z)) > -0.03:
            continue
        leaf(np.array([x, 0.001, z]), rng.random() * 6.28, rng.uniform(0.05, 0.10), curl=rng.uniform(0.02, 0.35), tone=rng.uniform(0.35, 0.9))
    write_glb("leaves", mesh, {"leaf": painted("leaf.jpg", "leaf_n.jpg", None, rough=0.34, both=True)})


def make_growth():
    for i, (stems, spread) in enumerate(((46, 0.42), (58, 0.55), (30, 0.28))):
        for end, how in (("", NEAR), (".lod1", FAR)):
            write_glb("reed_%d%s" % (i + 1, end), reed_clump(100 + i, stems=stems, spread=spread, how=how), {"reed": REED})
    for i, (count, tall) in enumerate(((330, (0.42, 0.86)), (260, (0.30, 0.62)), (200, (0.5, 1.02)))):
        for end, how in (("", (12, 3, 1)), (".lod1", (5, 2, 1))):
            write_glb("sedge_%d%s" % (i + 1, end), sedge(200 + i, count=count, tall=tall, how=how), {"reed": REED})
    for i in range(2):
        write_glb("tuft_%d" % (i + 1), sedge(260 + i, count=130, tall=(0.018, 0.075), spread=0.045, thin=0.32, green=0.85), {"reed": REED})
    plain = {"bark": painted(None, None, None, rough=0.9, both=True)}
    for i, (tall, girth, lean, crown, spread, thin) in enumerate(((12.5, 0.19, (3, 0), 0.30, 0.9, 1.0), (10.0, 0.14, (-5, 3), 0.22, 0.8, 0.9), (14.5, 0.22, (1, -2), 0.38, 0.85, 1.0))):
        write_glb("tree_%d" % (i + 1), grow(300 + i, tall=tall, girth=girth, lean=lean, crown=crown, spread=spread, thin=thin, sides=(10, 6, 4, 3), points=(0.6, 0.6, 0.6, 0.6, 0.6)), plain)
    # The tree that leans over the water, near enough for its bark to be read.
    s = np.linspace(0, 1, 120)
    line = np.stack([-3.1 * s ** 1.5 - 0.5 * s, 6.6 * s - 1.1 * s ** 2.2 - 0.3, 0.9 * s ** 1.3], -1)
    line = line + 0.16 * np.stack([noise(s * 3.5, seed=41), 0.3 * noise(s * 3.0, seed=42), noise(s * 3.1, seed=43)], -1) * s[:, None] ** 0.5
    write_glb("leaning", grow(340, tall=6.8, girth=0.20, crown=0.34, spread=0.95, trunk=line, sides=(64, 20, 10, 5), fine=1.15, points=(1, 1.6, 1.4, 1.3, 1.2)), {"bark": painted("bark.jpg", "bark_n.jpg", "bark_s.jpg", both=True)})


# ---------------------------------------------------------------- the boat

def make_boat():
    """A small clinker rowing boat, 3.9 m: seven strakes a side, each over the one below."""
    rng = np.random.default_rng(61)
    mesh = Mesh()
    L, B, D = 3.9, 1.34, 0.50
    n = 97
    s = np.linspace(0, 1, n)                      # stern to stem
    half = B / 2 * np.clip(np.sin(math.pi * (0.16 + 0.84 * s) ** 0.92) ** 0.62, 0, 1)
    half = np.where(s > 0.97, half * (1 - step(0.97, 1.0, s)) + 0.02 * step(0.97, 1, s), half)
    sheer = D + 0.05 * (2 * s - 0.9) ** 2 + 0.40 * np.clip(s - 0.55, 0, 1) ** 1.8
    keel = 0.02 + 0.42 * step(0.86, 1.01, s) ** 1.4 + 0.05 * step(0.18, 0.0, s)
    x = (s - 0.5) * L + 0.10 * step(0.85, 1.0, s)
    strakes = 7
    full = 0.55 + 0.45 * np.sin(math.pi * np.clip(s, 0, 1)) ** 0.5

    def shell(q, inside=0.0):
        """The hull's skin at `q` (0 the keel, 1 the sheer): out from the middle, up."""
        a = q ** 0.80
        out = half * (np.sin(a * math.pi / 2) ** (0.62 + 0.9 * (1 - full)))
        return np.maximum(out - inside, 0.004), keel + (sheer - keel) * (a ** (1.5 + 0.5 * full))

    paint = srgb(0.80, 0.86, 0.84)
    for side in (-1, 1):
        for k in range(strakes):
            # Each strake's lower edge stands out over the one below.
            loop = []
            for f, outer in ((0.0, 0.004), (0.0, 0.011), (0.02, 0.0125), (0.2, 0.0105), (0.4, 0.008), (0.6, 0.0055), (0.8, 0.003), (1.0, 0.0)):
                o, u = shell(min((k + f * 1.03) / strakes, 1.0))
                loop.append((o + outer, u - (0.003 if f == 0 else 0)))
            inner = [(shell(min((k + f * 1.03) / strakes, 1.0), 0.013)) for f in (1.0, 0.66, 0.33, 0.0)]
            loop = loop + inner + loop[:1]
            c = len(loop)
            P = np.array([np.stack([x, u, side * np.maximum(o, 0.002)], -1) for o, u in loop]).transpose(1, 0, 2)
            P[..., 1] += (0.0012 * noise(x * 9, seed=600 + k))[:, None]
            row = ROWS[rng.integers(8)]
            uv = np.stack([np.broadcast_to((x * BOARD_SCALE + rng.random())[:, None], (n, c)), np.broadcast_to((row[0] + np.linspace(0, 1, c) * (row[1] - row[0])) / 2048.0, (n, c))], -1)
            wash = paint if k >= strakes - 2 else srgb(0.74, 0.68, 0.60)
            tone = np.broadcast_to(wash * rng.uniform(0.7, 1.0), (n, c, 3)).copy()
            tone[:, 8:-1] = srgb(0.76, 0.70, 0.62) * 0.8
            mesh.grid("planks", P, uv, tone.reshape(-1, 3), wrap=True, flip=side < 0)
    # Gunwales, stem, keel.
    for side in (-1, 1):
        o, u = shell(1.0)
        mesh.tube("timber", np.stack([x, u + 0.008, side * (o + 0.006)], -1), 0.022, sides=16, color=srgb(0.95, 0.88, 0.76), squash=0.8)
    o, u = shell(0.0)
    mesh.tube("timber", np.stack([x, u - 0.022, 0 * x], -1), 0.026, sides=12, color=srgb(0.7, 0.64, 0.56))
    stem = spline([[x[-9], keel[-9] - 0.03, 0], [x[-1] - 0.03, keel[-1] - 0.08, 0], [x[-1] + 0.03, (keel[-1] + sheer[-1]) / 2, 0], [x[-1] + 0.035, sheer[-1] + 0.12, 0]], 40)
    mesh.tube("timber", stem, 0.030, sides=18, color=srgb(0.86, 0.78, 0.66))
    # The stern's board.
    q = np.linspace(0, 1, 30)
    o = np.array([[shell(v)[0][0], shell(v)[1][0]] for v in q])
    ring = np.vstack([np.stack([o[:, 1], o[:, 0]], -1), np.stack([o[::-1, 1], -o[::-1, 0]], -1)])
    for off, way_ in ((-0.004, -1), (0.022, 1)):
        pts = np.stack([np.full(len(ring), x[0] + off), ring[:, 0], ring[:, 1]], -1)
        mesh.fan("planks", pts, np.array([way_, 0, 0.0]), lambda p, mid: np.stack([p[:, 2] * BOARD_SCALE + 0.3, (ROWS[2][0] + p[:, 1] * 330) / 2048.0], -1), paint * 0.8)
    # Ribs, thwarts, the boards of its floor, a pair of oars laid in it.
    for i in range(9, n - 11, 7):
        for side in (-1, 1):
            line = np.array([[x[i], shell(v, 0.016)[1][i], side * shell(v, 0.022)[0][i]] for v in np.linspace(0.02, 0.97, 22)])
            mesh.tube("timber", line, 0.011, sides=8, color=srgb(0.80, 0.70, 0.58) * 0.8, caps=False)
    for f in (0.24, 0.50, 0.75):
        i = int(f * (n - 1))
        board(mesh, rng, np.array([x[i], shell(0.74)[1][i], 0.0]), np.array([0, 0, 1.0]), np.array([1.0, 0, 0]), 2 * shell(0.74)[0][i] - 0.03, 0.21, 0.026, srgb(0.76, 0.68, 0.55), rows=14)
    # The rain that has gathered in it, a finger over the water outside, so that the marsh's
    # own sheet does not show inside the hull.
    level = 0.078
    rim = []
    for i in range(6, n - 7):
        o, u = shell(0.0)
        q = np.linspace(0, 1, 60)
        reach_ = np.array([[shell(v, 0.013)[0][i], shell(v, 0.013)[1][i]] for v in q])
        rim.append((x[i], float(np.interp(level, reach_[:, 1], reach_[:, 0]))))
    rim = np.array(rim)
    P = np.stack([np.stack([rim[:, 0], np.full(len(rim), level), k * rim[:, 1]], -1) for k in np.linspace(-1, 1, 9)], 1)
    mesh.grid("bilge", P, P[..., [0, 2]], (1, 1, 1), flip=True, normals=np.broadcast_to(UP, P.shape))
    for off in (-0.27, -0.09, 0.09, 0.27):
        board(mesh, rng, np.array([-0.05, 0.105 + 0.05 * abs(off), off]), np.array([1.0, 0, 0]), np.array([0, 0, 1.0]), 2.5 - 1.2 * abs(off), 0.15, 0.016, srgb(0.66, 0.57, 0.46) * 0.8, rows=14)
    for side in (-1, 1):
        q = np.linspace(0, 1, 40)
        line = np.array([-1.35, 0.41, side * 0.16]) + np.array([2.47, 0.06, side * 0.14]) * q[:, None]
        mesh.tube("timber", line, np.interp(q, [0, 0.08, 0.1, 0.74, 0.8, 0.98, 1.0], [0.015, 0.016, 0.022, 0.020, 0.030, 0.052, 0.040]), sides=18, color=srgb(0.95, 0.86, 0.72), squash=0.55)
    write_glb("boat", mesh, {"planks": PLANKS, "timber": TIMBER, "bilge": painted(rough=0.06, factor=(0.006, 0.006, 0.004))})


# ---------------------------------------------------------------- the ferry's landing

def make_landing():
    """A stage over the water at the causeway's end, a shed open to it, tall mooring posts,
    and the rope the ferry is hauled across by. It is seen through the mist."""
    rng = np.random.default_rng(77)
    mesh = Mesh()
    along, right = bearing(np.array(END))
    corner = at(END, 0.0)

    def spot(forward, side, up=0.0):
        return corner + along * forward + right * side + UP * up

    deep, wide = 5.2, 6.4
    f = 0.1
    while f < deep:
        w = rng.uniform(0.18, 0.24)
        board(mesh, rng, spot(f + w / 2, 0.8 + rng.normal(0, 0.03), rng.normal(0.0, 0.004)), right, along, wide + rng.normal(0, 0.07), w, 0.045, srgb(0.70, 0.66, 0.60) * rng.uniform(0.6, 1.0), rows=8)
        f += w + 0.014
    for side in (-2.2, 0.8, 3.8):
        beam(mesh, rng, spot(0, side, -0.14), spot(deep, side, -0.14), 0.13, 0.18, tone=0.6)
        for g in (0.2, 2.6, 5.0):
            pile(mesh, rng, spot(g, side, -1.4), spot(g, side, 0.02), 0.10, 0.085, sides=14, rows=6, tone=0.6)
    # Tall mooring posts on its water side.
    for g, side, tall in ((5.3, -2.3, 1.5), (5.35, 0.2, 1.15), (5.3, 3.9, 1.9), (0.1, 4.05, 0.9)):
        pile(mesh, rng, spot(g, side, -1.4), spot(g + rng.normal(0, 0.08), side + rng.normal(0, 0.08), tall), 0.11, 0.085, sides=16, rows=12, tone=0.8)
    # The shed: four posts, a sagging ridge, a roof of long boards that overhangs.
    front, back, left, far = 1.0, 3.9, 1.3, 3.7
    eave, ridge, mid = 2.05, 3.0, 2.5
    for g in (front, back):
        for side in (left, far):
            pile(mesh, rng, spot(g, side, -0.1), spot(g, side, eave), 0.065, 0.058, sides=14, rows=10, tone=0.8)
        beam(mesh, rng, spot(g, left - 0.1, eave), spot(g, far + 0.1, eave), 0.09, 0.11, tone=0.7)
        pile(mesh, rng, spot(g, mid, eave), spot(g, mid, ridge), 0.045, 0.04, sides=10, rows=4, tone=0.7)
    for side in (left, far):
        beam(mesh, rng, spot(front - 0.35, side, eave), spot(back + 0.35, side, eave), 0.09, 0.11, tone=0.7)
    long = back - front + 1.0
    for side_, at_side in ((-1, left), (1, far)):
        top, low = spot((front + back) / 2, mid, ridge + 0.06), spot((front + back) / 2, at_side + side_ * 0.42, eave - 0.24)
        down = unit(low - top)
        run = np.linalg.norm(low - top)
        up_ = unit(np.cross(along, down))
        up_ = up_ if up_ @ UP > 0 else -up_
        q = 0.0
        while q < run:
            w = 0.24
            middle = top + down * (q + w / 2) + up_ * (0.02 * (run - q) / run)
            row = ROWS[rng.integers(8)]
            half_l = long / 2 + rng.normal(0, 0.05)
            s = np.linspace(-1, 1, 21)
            sag = -0.07 * (1 - s ** 2)
            P = np.array([[middle + along * half_l * a + down * v + up_ * h + UP * g for v, h in ((-w / 2, 0.0), (w / 2 + 0.03, 0.022), (w / 2 + 0.03, 0.0), (-w / 2, -0.02), (-w / 2, 0.0))] for a, g in zip(s, sag)])
            uv = np.stack([np.broadcast_to((s * half_l * BOARD_SCALE + rng.random())[:, None], (21, 5)), np.broadcast_to((row[0] + np.array([0, 1, 1.1, -0.1, 0]) * (row[1] - row[0])) / 2048.0, (21, 5))], -1)
            mesh.grid("planks", P, uv, srgb(0.50, 0.50, 0.46) * rng.uniform(0.5, 0.9), wrap=True, flip=side_ > 0)
            q += w
    # The ferry's rope, from the tallest post out over the water into the mist.
    a, b = spot(5.3, 3.9, 1.72), spot(44, 7.0, 2.0)
    q = np.linspace(0, 1, 90)
    mesh.tube("timber", a + (b - a) * q[:, None] - UP * (4 * 1.35 * q * (1 - q))[:, None], 0.017, sides=6, color=srgb(0.5, 0.46, 0.4) * 0.6)
    board(mesh, rng, spot(back - 0.25, mid, 0.46), right, along, far - left - 0.2, 0.30, 0.04, srgb(0.6, 0.55, 0.48), rows=6)
    write_glb("landing", mesh, {"planks": PLANKS, "timber": TIMBER})
    return [spot(1.0, left - 0.02, 1.92), spot(5.3, -2.3, 1.62)], corner


# ---------------------------------------------------------------- the lanterns

def square(half, y, r, turn=0.0, per=7):
    """A square with round corners at height `y`: its places, the first again at its end."""
    a = np.radians(np.linspace(0, 90, per))
    out = []
    for k in range(4):
        c, s = [(1, 1), (-1, 1), (-1, -1), (1, -1)][k]
        q = a + k * math.pi / 2
        out.append(np.stack([c * (half - r) + r * np.cos(q), np.full(per, y), s * (half - r) + r * np.sin(q)], -1))
    ring = np.vstack(out)
    # A few places along each side too, so a side can be dented.
    full = []
    for k in range(len(ring)):
        p, q = ring[k], ring[(k + 1) % len(ring)]
        full.append(p)
        if k % per == per - 1:
            full += [p + (q - p) * f for f in (0.2, 0.4, 0.6, 0.8)]
    full = np.array(full + full[:1])
    c, s = math.cos(turn), math.sin(turn)
    return np.stack([full[:, 0] * c - full[:, 2] * s, full[:, 1], full[:, 0] * s + full[:, 2] * c], -1)


def make_lantern():
    """An iron lantern with four panes, hung by its bail: y = 0 is where the hook holds it.
    glass.glb is its panes, in its own frame; flame.glb its candle's flame, about its wick."""
    mesh = Mesh()
    rust = srgb(0.92, 0.88, 0.84)
    base = -0.392                      # its underside
    dent = lambda P, much=0.0009: P + much * np.stack([noise(P[..., 0] * 40, P[..., 1] * 40, P[..., 2] * 40, seed=s) for s in (501, 502, 503)], -1)

    def lathe(rings, uv_scale=5.0):
        P = dent(np.array(rings))
        around = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(P[len(P) // 2], axis=0), axis=1))])
        down = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(P[:, 0], axis=0), axis=1))])
        uv = np.stack([np.broadcast_to(around, P.shape[:2]), np.broadcast_to(down[:, None], P.shape[:2])], -1) * uv_scale
        mesh.grid("iron", P, uv, rust, wrap=True, flip=True)

    def sq(profile, r):
        return [square(h, base + y, min(r, h * 0.98)) for h, y in profile]

    # The tray: a rolled foot, a step, a lip the panes stand in.
    lathe(sq([(0.0005, 0.0), (0.060, 0.0), (0.078, 0.001), (0.0835, 0.004), (0.085, 0.009), (0.0835, 0.014), (0.079, 0.017), (0.0765, 0.020), (0.0755, 0.026), (0.0765, 0.030), (0.0755, 0.034), (0.070, 0.034), (0.069, 0.022), (0.0005, 0.022)], 0.010))
    # The top: an eave rolled over, a roof that hollows upward.
    top = 0.222
    lathe(sq([(0.066, top), (0.071, top), (0.0755, top + 0.001), (0.086, top + 0.000), (0.0905, top + 0.002), (0.0915, top + 0.006), (0.089, top + 0.0095), (0.080, top + 0.013), (0.069, top + 0.020), (0.057, top + 0.030), (0.047, top + 0.042), (0.0405, top + 0.056), (0.038, top + 0.066)], 0.011))

    def turned_(profile, sides=64):
        a = np.linspace(0, 2 * math.pi, sides + 1)
        return [np.stack([r * np.cos(a), np.full(sides + 1, base + y), r * np.sin(a)], -1) for r, y in profile]

    # The chimney: a drum with a waist, a cap that keeps the rain out.
    v = top + 0.060
    lathe(turned_([(0.040, v), (0.0385, v + 0.004), (0.0360, v + 0.006), (0.0352, v + 0.012), (0.0352, v + 0.030), (0.0362, v + 0.034), (0.0375, v + 0.036), (0.0365, v + 0.039), (0.030, v + 0.040), (0.030, v + 0.046), (0.0475, v + 0.0465), (0.0500, v + 0.0485), (0.0495, v + 0.0515), (0.043, v + 0.057), (0.031, v + 0.0635), (0.016, v + 0.0675), (0.0005, v + 0.0685)]))
    # Its holes: dark hollows round the drum.
    for k in range(10):
        a = 2 * math.pi * k / 10 + 0.2
        out, side = np.array([math.cos(a), 0, math.sin(a)]), np.array([-math.sin(a), 0, math.cos(a)])
        w = np.linspace(0, 2 * math.pi, 21)
        ring = out * 0.0356 + UP * (base + v + 0.021) + 0.0042 * (np.cos(w)[:-1, None] * side + np.sin(w)[:-1, None] * UP)
        mesh.fan("dark", ring, out, lambda p, mid: p[:, :2] * 0, (0.012, 0.009, 0.007))
    # Four corner posts of folded iron, a frame round each pane, two wires across it.
    for k in range(4):
        a = math.pi / 2 * k
        cx, cz = math.cos(a + math.pi / 4), math.sin(a + math.pi / 4)
        foot = np.array([cx * 0.0985, base + 0.030, cz * 0.0985])
        head = np.array([cx * 0.0985, base + top + 0.004, cz * 0.0985])
        mesh.tube("iron", spline([foot, (foot + head) / 2 + np.array([cx, 0, cz]) * 0.0006, head], 14), 0.0066, sides=18, color=rust, scale=(5, 5), uv0=(k * 0.3, 0.1))
        out, side = np.array([math.cos(a), 0, math.sin(a)]), np.array([-math.sin(a), 0, math.cos(a)])
        for h in (0.036, top - 0.004):
            mesh.tube("iron", spline([out * 0.0665 + side * -0.064 + UP * (base + h), out * 0.0670 + UP * (base + h + 0.0006), out * 0.0665 + side * 0.064 + UP * (base + h)], 10), 0.0036, sides=12, color=rust, scale=(5, 5), uv0=(0.2, k * 0.21))
        for h, bow in ((0.093, 0.0075), (0.156, 0.0065)):
            line = spline([out * 0.069 + side * -0.066 + UP * (base + h), out * (0.069 + bow) + side * -0.030 + UP * (base + h + 0.0010 * (k - 1.5)), out * (0.069 + bow) + side * 0.028 + UP * (base + h - 0.0008 * (k - 1.0)), out * 0.069 + side * 0.066 + UP * (base + h + 0.0006)], 40)
            mesh.tube("iron", line, 0.0021, sides=12, color=rust, scale=(8, 8), uv0=(0.6, k * 0.33 + h))
        # Rivets where the wires meet the posts.
        for h in (0.093, 0.156):
            for sgn in (-1, 1):
                c = out * 0.0722 + side * 0.0668 * sgn + UP * (base + h)
                w = np.linspace(0, 2 * math.pi, 15)
                P = np.array([c + out * d + rr * (np.cos(w)[:, None] * side + np.sin(w)[:, None] * UP) for rr, d in ((0.0034, -0.002), (0.0034, 0.0004), (0.0027, 0.0017), (0.0012, 0.0024), (0.0, 0.0025))])
                mesh.grid("iron", P, np.stack([(P - c) @ side, (P - c) @ UP], -1) * 6 + 0.4, rust, wrap=True)
    # The bail: a wire loop from ear to ear, up to the hook.
    ear = base + v + 0.004
    for sgn in (-1, 1):
        w = np.linspace(0, 2 * math.pi, 40)
        ring = np.stack([np.full(40, 0.0), ear + 0.006 + 0.0062 * np.cos(w), sgn * 0.0425 + 0.0062 * np.sin(w)], -1)
        mesh.tube("iron", ring, 0.0021, sides=12, color=rust, scale=(8, 8), caps=False)
    bail = spline([[0.0, ear + 0.002, -0.0475], [0.001, ear + 0.012, -0.0500], [0.001, ear + 0.040, -0.0470], [0.0, -0.022, -0.0290], [0.0, -0.0052, -0.0120], [0.0, -0.0014, 0.0], [0.0, -0.0050, 0.0125], [-0.001, -0.021, 0.0285], [-0.001, ear + 0.040, 0.0465], [0.0, ear + 0.012, 0.0500], [0.0, ear + 0.002, 0.0475]], 150)
    mesh.tube("iron", bail, 0.0027, sides=16, color=rust, scale=(8, 8))
    # The candle, burnt down, its wax run over one side.
    s = np.linspace(0, 1, 22)
    drip = lambda a, l: 0.05 * noise(np.cos(a) * 2, np.sin(a) * 2, l * 30, seed=3) + 0.22 * np.exp(-((np.angle(np.exp(1j * (a - 1.1))) / 0.30) ** 2)) * step(0.02, 0.07, l) * step(0.092, 0.075, l) + 0.15 * np.exp(-((np.angle(np.exp(1j * (a - 3.9))) / 0.22) ** 2)) * step(0.045, 0.075, l) * step(0.092, 0.08, l)
    foot = base + 0.022
    mesh.tube("wax", np.stack([0 * s, foot + s * 0.082, 0 * s], -1), np.interp(s, [0, 0.9, 0.96, 1.0], [0.0205, 0.0195, 0.0185, 0.0150]), sides=48, color=srgb(0.82, 0.74, 0.66), rough=drip, scale=(1 / (2 * math.pi * 0.0205), 1 / 0.084))
    mesh.tube("dark", spline([[0, foot + 0.080, 0], [0.0004, foot + 0.090, 0.0002], [0.0026, foot + 0.0965, 0.0008]], 12), 0.0010, sides=10, color=(0.015, 0.012, 0.01))
    write_glb("lantern", mesh, {"iron": IRON, "dark": painted("iron.jpg", "iron_n.jpg", None, rough=0.95), "wax": painted("fibre.jpg", "fibre_n.jpg", None, rough=0.42, emissiveTexture="wax_glow.png", emissiveFactor=[1, 1, 1])})
    # The panes: old glass, dirty in its corners and lit by the flame a little way in.
    wick = base + 0.022 + 0.108
    glass = Mesh()
    for k in range(4):
        a = math.pi / 2 * k
        out, side = np.array([math.cos(a), 0, math.sin(a)]), np.array([-math.sin(a), 0, math.cos(a)])
        u, h = np.meshgrid(np.linspace(-1, 1, 5), np.linspace(0, 1, 7))
        P = out * 0.0640 + side * (u * 0.0645)[..., None] + UP * (base + 0.032 + h * (top - 0.032))[..., None]
        P = P + out * (0.0006 * noise(u * 2 + k * 5, h * 3, seed=520))[..., None]
        glass.grid("glass", P, np.stack([(u + 1) / 2 if k % 2 else 1 - (u + 1) / 2, 1 - h], -1), (1, 1, 1))
    write_glb("glass", glass, {"glass": {**painted(None, None, None, rough=0.08, both=True), "alphaMode": "BLEND", "emissiveTexture": "pane_glow.png", "emissiveFactor": [1, 1, 1],
                                         "pbrMetallicRoughness": {"baseColorTexture": "pane.png", "metallicFactor": 0, "roughnessFactor": 0.34}}})
    flame = Mesh()
    s = np.linspace(0, 1, 40)
    lean = 0.0022 * s ** 2
    flame.tube("flame", np.stack([lean, -0.0155 + s * 0.0475, 0 * s], -1), np.maximum(0.0064 * np.sin(math.pi * s ** 0.60) ** 0.85 * (1 - 0.30 * s), 0.0001), sides=28, caps=False)
    write_glb("flame", flame, {"flame": painted(rough=1.0, factor=(0.0, 0.0, 0.0))})
    print("wick", wick)


def make_wax(wide=8, tall=128):
    """art/scan/wax_glow.png: a candle's wax lit from within, most just under its flame."""
    v = (np.arange(tall) + 0.5) / tall
    lit = 0.012 + 0.50 * np.exp(-(1 - v) / 0.20) + 0.06 * np.exp(-(1 - v) / 0.6)
    value = np.stack([lit * 1.0, 0.36 * lit, 0.075 * lit], -1)
    coded = np.clip(np.where(value <= 0.0031308, value * 12.92, 1.055 * np.maximum(value, 0) ** (1 / 2.4) - 0.055), 0, 1)
    png(os.path.join(SCAN, "wax_glow.png"), np.round(np.repeat(coded[:, None], wide, 1) * 255))


def make_panes(wide=256, tall=384):
    """art/scan/pane.png (the dirt on old glass) and pane_glow.png (the light the dirt takes
    from the flame: less the further from it, as the square of the way)."""
    v, u = np.meshgrid((np.arange(tall) + 0.5) / tall, (np.arange(wide) + 0.5) / wide, indexing="ij")
    x, y = (u - 0.5) * 0.129, (1 - v) * 0.190 + 0.032
    flame = 0.022 + 0.112
    way2 = x ** 2 + (y - flame) ** 2 + 0.064 ** 2
    light = (0.064 ** 3) / way2 ** 1.5
    rock = opened(os.path.join(SCAN, "iron.jpg"), 512, 512)[:tall, :wide].mean(2)
    rock = (rock - rock.mean()) / max(rock.std(), 1e-6)
    rim = np.minimum(np.minimum(u, 1 - u) * 0.129, np.minimum(v, 1 - v) * 0.190)
    dirt = 0.17 + 0.50 * np.exp(-rim / 0.0075) + 0.20 * np.exp(-(1 - v) * 0.19 / 0.03) + 0.16 * np.exp(-v * 0.19 / 0.045)
    streaks = 0.5 + 0.5 * rolling(u * 34, v * 2.2, seed=531, octaves=3)
    dirt = np.clip(dirt * (1 + 0.22 * rock) * (0.72 + 0.56 * streaks), 0.03, 0.92)
    png(os.path.join(SCAN, "pane.png"), np.round(np.stack([0.20 + 0 * u, 0.17 + 0 * u, 0.13 + 0 * u, dirt], -1) * 255))
    # Mist has settled on them: a pane glows all over, most before the flame.
    lit = (0.05 + 0.95 * light) * (0.16 + 0.90 * dirt) * np.where(rim < 0.002, 0.5, 1.0)
    value = np.stack([1.45 * lit, 0.50 * lit ** 1.06, 0.095 * lit ** 1.2], -1)
    coded = np.where(value <= 0.0031308, value * 12.92, 1.055 * np.maximum(value, 0) ** (1 / 2.4) - 0.055)
    png(os.path.join(SCAN, "pane_glow.png"), np.clip(np.round(coded * 255), 0, 255))


# ---------------------------------------------------------------- the heron

PERCH = (1.55, 0.50, -16.0)     # the old pile it stands on: its head


def make_heron():
    """A grey heron as it stands and waits, 0.95 m, looking along +x, its feet at y = 0."""
    rng = np.random.default_rng(88)
    mesh = Mesh()
    grey, dark, pale, horn = srgb(0.46, 0.49, 0.53), srgb(0.13, 0.14, 0.17), srgb(0.74, 0.74, 0.72), srgb(0.40, 0.37, 0.26)
    # The body: an egg laid at a slant, folded wings closing over the tail.
    line = spline([[-0.27, 0.36, 0], [-0.17, 0.42, 0], [-0.04, 0.50, 0], [0.07, 0.575, 0], [0.135, 0.635, 0]], 44)
    s = np.linspace(0, 1, 44)
    mesh.tube("feather", line, np.interp(s, [0, 0.10, 0.32, 0.58, 0.80, 0.93, 1.0], [0.010, 0.036, 0.074, 0.098, 0.090, 0.062, 0.034]), sides=36, color=grey, squash=0.74, scale=(2, 2),
              rough=lambda a, l: 0.03 * noise(np.cos(a) * 3, np.sin(a) * 3, l * 14, seed=5))
    for side in (-1, 1):
        wing = spline([[0.09, 0.60, side * 0.052], [0.0, 0.545, side * 0.076], [-0.12, 0.465, side * 0.066], [-0.23, 0.385, side * 0.036], [-0.315, 0.325, side * 0.012]], 40)
        q = np.linspace(0, 1, 40)
        mesh.tube("feather", wing, np.interp(q, [0, 0.12, 0.4, 0.7, 1.0], [0.018, 0.048, 0.062, 0.043, 0.006]), sides=24, color=q[:, None] * (dark - grey) + grey, squash=0.42, scale=(3, 2))
        # Long feathers that hang over its back's end.
        for k in range(9):
            a = wing[int(24 + k * 1.3)]
            tip = a + np.array([-0.10 - 0.05 * rng.random(), -0.05 - 0.035 * rng.random(), side * 0.004])
            mesh.tube("feather", spline([a, (a + tip) / 2 + UP * 0.006, tip], 9), np.linspace(0.0045, 0.0006, 9), sides=6, color=dark * 1.6, caps=False)
    # The neck: up and forward in an S, a kink at its sixth bone; the head, the bill.
    neck = spline([[0.105, 0.605, 0], [0.165, 0.645, 0], [0.190, 0.700, 0], [0.160, 0.752, 0], [0.128, 0.800, 0], [0.128, 0.852, 0], [0.160, 0.892, 0], [0.200, 0.905, 0]], 60)
    mesh.tube("feather", neck, np.interp(np.linspace(0, 1, 60), [0, 0.12, 0.35, 0.7, 0.9, 1.0], [0.050, 0.037, 0.025, 0.0185, 0.0190, 0.0205]), sides=22, color=pale * 0.9, squash=0.86, scale=(3, 3))
    heron_head(mesh, np.array([0.175, 0.902, 0.0]), 0.0, pale, dark)
    # Breast plumes.
    for k in range(16):
        a = np.array([0.150 + rng.normal(0, 0.012), 0.640 + rng.normal(0, 0.014), rng.normal(0, 0.020)])
        tip = a + np.array([-0.030 + rng.normal(0, 0.012), -0.10 - 0.04 * rng.random(), rng.normal(0, 0.010)])
        mesh.tube("feather", spline([a, (a + tip) / 2 + np.array([0.016, 0, 0]), tip], 10), np.linspace(0.0032, 0.0004, 10), sides=5, color=pale * 0.8, caps=False)
    # The legs: one straight, one a little bent, long toes.
    for side, hip, knee, foot in ((-1, (-0.005, 0.44), (-0.022, 0.235), (0.006, 0.006)), (1, (0.018, 0.45), (0.006, 0.240), (0.040, 0.006))):
        leg = spline([[hip[0], hip[1], side * 0.030], [(hip[0] + knee[0]) / 2 - 0.004, (hip[1] + knee[1]) / 2, side * 0.028], [knee[0], knee[1], side * 0.026], [(foot[0] + knee[0]) / 2, (foot[1] + knee[1]) / 2, side * 0.025], [foot[0], foot[1], side * 0.024]], 50)
        mesh.tube("horn", leg, np.interp(np.linspace(0, 1, 50), [0, 0.12, 0.25, 0.42, 0.47, 0.52, 0.9, 1.0], [0.030, 0.017, 0.0072, 0.0060, 0.0086, 0.0058, 0.0050, 0.0062]), sides=12, color=horn, scale=(3, 3))
        for turn, long in ((-28, 0.066), (0, 0.074), (30, 0.064), (176, 0.048)):
            a = math.radians(turn)
            o = np.array([foot[0], 0.006, side * 0.024])
            mesh.tube("horn", spline([o, o + np.array([math.cos(a) * long * 0.5, 0.002, math.sin(a) * long * 0.5]), o + np.array([math.cos(a) * long, -0.006, math.sin(a) * long])], 8), np.linspace(0.0042, 0.0014, 8), sides=8, color=horn, scale=(3, 3))
    write_glb("heron", mesh, HERON)


HERON = {"feather": painted("fibre.jpg", "fibre_n.jpg", None, rough=0.75, both=True), "horn": painted("fibre.jpg", "fibre_n.jpg", None, rough=0.45)}


def heron_head(mesh, nape, tilt, pale, dark):
    """A heron's head from its nape on, its bill along +x, tipped up by `tilt` degrees."""
    c, s = math.cos(math.radians(tilt)), math.sin(math.radians(tilt))
    put = lambda pts: np.array([nape + np.array([x * c - y * s, x * s + y * c, z]) for x, y, z in pts])
    q = np.linspace(0, 1, 24)
    mesh.tube("feather", spline(put([[0, 0, 0], [0.030, 0.006, 0], [0.065, 0.004, 0], [0.093, -0.002, 0]]), 24), np.interp(q, [0, 0.25, 0.6, 1.0], [0.0165, 0.0255, 0.0235, 0.0125]), sides=22, color=pale, squash=0.80, scale=(3, 3))
    mesh.tube("horn", spline(put([[0.083, -0.001, 0], [0.145, -0.009, 0], [0.220, -0.018, 0]]), 18), np.linspace(0.0105, 0.0010, 18), sides=14, color=srgb(0.62, 0.50, 0.26), scale=(3, 3))
    for side in (-1, 1):
        mesh.tube("feather", spline(put([[0.053, 0.014, side * 0.016], [0.015, 0.020, side * 0.015], [-0.035, 0.008, side * 0.010], [-0.100, -0.022, side * 0.012], [-0.135, -0.040, side * 0.018]]), 24), np.interp(q, [0, 0.3, 1], [0.0075, 0.0060, 0.0007]), sides=8, color=dark, caps=False)


def make_flight():
    """The heron on the wing, in the parts director.luau moves: heron_body.glb along +x about
    its shoulders, heron_head.glb from its nape on, heron_link.glb (a length of neck, 1 long and
    1 in radius, to be scaled), heron_shank.glb and heron_foot.glb (a leg above and below its
    joint, along +x), and each wing as arm and hand, every flight feather a blade of its own."""
    grey, dark, pale, horn = srgb(0.46, 0.49, 0.53), srgb(0.15, 0.16, 0.19), srgb(0.74, 0.74, 0.72), srgb(0.40, 0.37, 0.26)
    mesh = Mesh()
    s = np.linspace(0, 1, 44)
    mesh.tube("feather", spline([[-0.36, -0.030, 0], [-0.22, -0.026, 0], [-0.05, -0.016, 0], [0.06, -0.006, 0], [0.135, 0.004, 0]], 44), np.interp(s, [0, 0.12, 0.35, 0.60, 0.82, 0.94, 1.0], [0.012, 0.038, 0.072, 0.092, 0.080, 0.058, 0.036]), sides=32, color=grey, squash=0.85, scale=(2, 2))
    # The tail: seven feathers, a little fanned.
    q = np.linspace(0, 1, 8)
    fan_ = np.array([[[-0.28 - 0.19 * f * math.cos(a), -0.030 - 0.018 * f, 0.19 * f * math.sin(a)] for f in q] for a in np.radians(np.linspace(-20, 20, 7))])
    blades(mesh, "feather", fan_, np.full((7, 8), 0.050) * np.interp(q, [0, 0.8, 1], [0.8, 1.0, 0.45]), np.broadcast_to(dark * 1.5, (7, 3)), curl=0.1, soft=0.0, across=3, seed=3)
    write_glb("heron_body", mesh, HERON)
    mesh = Mesh()
    heron_head(mesh, np.zeros(3), 0.0, pale, dark)
    write_glb("heron_head", mesh, HERON)
    mesh = Mesh()
    x = np.linspace(-0.3, 1.3, 25)
    mesh.tube("feather", np.stack([x, 0 * x, 0 * x], -1), np.sqrt(np.clip(1 - (np.maximum(np.maximum(-x, x - 1), 0) / 0.301) ** 2, 0.0, 1)), sides=20, color=pale * 0.87, squash=0.86, scale=(3, 3))
    write_glb("heron_link", mesh, HERON)
    mesh = Mesh()
    x = np.linspace(0, 0.205, 26)
    mesh.tube("horn", np.stack([x, 0 * x, 0 * x], -1), np.interp(x, [0, 0.05, 0.105, 0.175, 0.196, 0.205], [0.029, 0.017, 0.0073, 0.0061, 0.0086, 0.0070]), sides=12, color=horn, scale=(3, 3))
    write_glb("heron_shank", mesh, HERON)
    mesh = Mesh()
    x = np.linspace(0, 0.235, 22)
    mesh.tube("horn", np.stack([x, 0 * x, 0 * x], -1), np.interp(x, [0, 0.012, 0.2, 0.235], [0.0080, 0.0058, 0.0050, 0.0062]), sides=12, color=horn, scale=(3, 3))
    for a, long in ((-9, 0.066), (0, 0.074), (10, 0.064)):
        a = math.radians(a)
        o = np.array([0.232, 0, 0])
        mesh.tube("horn", spline([o, o + np.array([math.cos(a) * long * 0.5, 0.003, math.sin(a) * long * 0.5]), o + np.array([math.cos(a) * long, -0.004, math.sin(a) * long])], 8), np.linspace(0.0042, 0.0014, 8), sides=8, color=horn, scale=(3, 3))
    write_glb("heron_foot", mesh, HERON)
    for side, name in ((-1, "left"), (1, "right")):
        # The arm, 0.47 m from shoulder to wrist: bone and coverts, and fifteen secondaries.
        mesh = Mesh()
        u, v = np.meshgrid(np.linspace(0, 1, 18), np.linspace(0, 1, 9), indexing="ij")
        front = 0.065 + 0.045 * u - 0.03 * (u - 0.5) ** 2
        chord = 0.185 + 0.02 * np.sin(math.pi * u)
        P = np.stack([front - v * chord, 0.030 * np.sin(math.pi * np.clip(v * 0.85 + 0.05, 0, 1)) * (1 - 0.3 * u), side * (0.02 + 0.47 * u)], -1)
        mesh.grid("feather", P, np.stack([u, v], -1), grey, flip=side < 0)
        mesh.tube("feather", P[:, 0] - UP * 0.004, np.linspace(0.022, 0.014, 18), sides=12, color=grey * 1.1, squash=0.7)
        q = np.linspace(0, 1, 9)
        lines, widths = [], []
        for k in range(15):
            f = (k + 0.5) / 15
            root = np.array([0.01 + 0.035 * f, 0.020, side * (0.02 + 0.47 * f)])
            long = 0.285 + 0.02 * math.sin(k * 2.1) - 0.03 * f
            lines.append([root + np.array([-long * g, -0.018 * g ** 2 * 1.4, side * (0.030 * f) * g]) for g in q])
            widths.append(0.056 * np.interp(q, [0, 0.7, 0.93, 1.0], [0.8, 1.0, 0.75, 0.15]))
        blades(mesh, "feather", np.array(lines), np.array(widths), np.broadcast_to(dark * 1.2, (15, 3)), curl=0.12, soft=0.0, across=3, seed=11)
        write_glb("wing_arm_" + name, mesh, HERON)
        # The hand, about its wrist: its coverts and ten primaries, the outer ones parted.
        mesh = Mesh()
        u, v = np.meshgrid(np.linspace(0, 1, 10), np.linspace(0, 1, 7), indexing="ij")
        P = np.stack([0.045 - 0.020 * u - v * (0.180 - 0.10 * u), 0.020 * np.sin(math.pi * np.clip(v * 0.85 + 0.05, 0, 1)) * (1 - 0.6 * u), side * 0.20 * u], -1)
        mesh.grid("feather", P, np.stack([u, v], -1), grey * 0.8, flip=side < 0)
        lines, widths = [], []
        for k in range(10):
            f = k / 9
            a = math.radians(4 + 80 * f ** 1.15)
            long = 0.50 - 0.235 * f ** 1.2 - (0.045 if k == 0 else 0.012 if k == 1 else 0)
            root = np.array([0.030 - 0.10 * f, 0.012, side * (0.05 - 0.05 * f)])
            lines.append([root + np.array([-math.sin(a) * long * g - 0.030 * g ** 2 * (1 - f), 0.022 * g ** 2 * (1 - f) - 0.010 * g, side * math.cos(a) * long * g]) for g in q])
            widths.append(0.058 * np.interp(q, [0, 0.45, 0.62, 0.9, 1.0], [0.85, 1.0, 0.72 + 0.25 * f, 0.55 + 0.35 * f, 0.10]))
        blades(mesh, "feather", np.array(lines), np.array(widths), np.broadcast_to(dark, (10, 3)), curl=0.12, soft=0.0, across=3, seed=12)
        write_glb("wing_hand_" + name, mesh, HERON)


# ---------------------------------------------------------------- where it all stands

def turned(rng, tilt=0.0):
    """A turn about up, with a little lean: a quaternion."""
    a = rng.random() * 2 * math.pi
    x1, y1, z1, w1 = unit(np.array([rng.normal(0, tilt) / 2, 0, rng.normal(0, tilt) / 2, 1.0]))
    y2, w2 = math.sin(a / 2), math.cos(a / 2)
    return np.array([x1 * w2 - z1 * y2, w1 * y2 + y1 * w2, x1 * y2 + z1 * w2, w1 * w2 - y1 * y2])


# Beds of reeds: x, z, half the length, half the width, the turn, how many clumps.
BEDS = [
    (4.35, -5.0, 1.0, 0.6, 80, 13), (4.9, -7.2, 1.2, 0.8, 35, 14), (7.2, -8.8, 1.4, 0.9, 25, 16), (4.0, -9.6, 0.7, 0.45, 20, 6),
    (-3.35, -3.9, 0.8, 0.45, 80, 6), (-5.6, -9.4, 2.6, 1.2, -25, 30),
    (6.9, -12.4, 2.0, 1.2, 20, 24), (-6.8, -15.5, 2.2, 1.4, 40, 22), (-6.6, -20.5, 4.2, 1.8, 15, 46),
    (11.8, -18.5, 3.0, 1.8, -20, 34), (15, -25, 5, 2.4, -10, 46), (-2.8, -30.5, 3.6, 1.4, 5, 32),
    (-11, -30, 6, 2.6, 12, 50), (17, -34, 6, 3, -15, 44), (1.0, -39, 2.5, 1.0, 8, 16), (-6, -44, 5, 2, 0, 34), (14, -46, 4, 2, 10, 28),
]
# Trees alone in the mist: x, z, size.
ALONE = [(-9.5, -21, 1.0), (-15, -30, 1.1), (-8.2, -37, 0.95), (15.5, -27, 1.0), (19.5, -38, 1.1), (-21, -24, 1.05), (24, -26, 1.0), (-4, -58, 1.0), (13.5, -57, 1.05)]


def make_places():
    rng = np.random.default_rng(900)
    kinds = {}

    def put(kind, x, y, z, size, tilt=0.05):
        kinds.setdefault(kind, []).append("%.3f %.3f %.3f  %.4f %.4f %.4f %.4f  %.3f" % (x, y, z, *turned(rng, tilt), size))

    def clear(x, z):
        """How far a place is from the causeway's edge."""
        return abs(float(x) - float(way(-z))) - 0.8

    for x, z, long, wide, turn, count in BEDS:
        c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        for _ in range(count):
            for _ in range(20):
                u, v = np.clip(rng.normal(0, 0.45, 2), -1.2, 1.2)
                px, pz = x + u * long * c - v * wide * s, z + u * long * s + v * wide * c
                if clear(px, pz) > 0.55:
                    break
            else:
                continue
            put("reed_%d" % rng.choice([1, 2, 3], p=[0.4, 0.34, 0.26]), px, max(float(mud(px, pz)), -0.30), pz, rng.uniform(0.72, 1.12))
    # Sedge: tussocks on the mud and at its edge.
    for _ in range(9000):
        x, z = rng.uniform(-24, 30), rng.uniform(-62, 1)
        h = float(mud(x, z))
        if h < -0.06 or clear(x, z) < 0.25:
            continue
        near = -z < 16 and abs(x) < 9
        if rng.random() > (0.62 if near else 0.16) * float(step(-0.35, 0.35, noise(x * 0.8, z * 0.8, seed=91))):
            continue
        put("sedge_%d" % rng.choice([1, 2, 3]), x, h - 0.02, z, rng.uniform(0.55, 1.1), 0.1)
    # The mud under the leaning tree is grown over: tussock by tussock.
    for _ in range(90):
        a, r = rng.random() * 6.28, 2.3 * math.sqrt(rng.random())
        x, z = 6.0 + math.cos(a) * r, -11.0 + math.sin(a) * r * 0.72
        h = float(mud(x, z))
        if h > -0.05 and math.hypot(x - 5.9, z + 11.2) > 0.32:
            put("sedge_%d" % rng.choice([1, 2, 3]), x, h - 0.03, z, rng.uniform(0.45, 1.0), 0.12)
    # Moss and starved grass along the boards' ends and in their joints, near the lens.
    for _ in range(210):
        t = 0.6 + 10.5 * rng.random() ** 1.2
        side = rng.choice([-1, 1]) * (0.80 - abs(rng.normal(0, 0.10))) if rng.random() < 0.8 else rng.uniform(-0.7, 0.7)
        x, y, z = at(t, side)
        put("tuft_%d" % rng.choice([1, 2]), x, y - 0.010, z, rng.uniform(0.5, 1.35), 0.2)
    # Trees: one here and there in the mist, then a wood that closes the view.
    for x, z, size in ALONE:
        put("tree_%d" % rng.integers(1, 4), x, max(float(mud(x, z)), -0.2), z, size, 0.04)
    for _ in range(170):
        a, far = rng.uniform(-62, 62), rng.uniform(58, 100)
        x, z = 3 + far * math.sin(math.radians(a)), -far * math.cos(math.radians(a))
        if float(mud(x, z)) < 0.1:
            continue
        put("tree_%d" % rng.integers(1, 4), x, float(mud(x, z)) - 0.1, z, rng.uniform(0.75, 1.25), 0.04)
    for old in os.listdir(ART):
        if old.endswith(".places"):
            os.remove(os.path.join(ART, old))
    lines = ["# Written by make.py: what grows in the marsh, each kind's places in its own file.", "cell = 8", "kinds = ["]
    for kind in sorted(kinds):
        with open(os.path.join(ART, kind + ".places"), "w", encoding="utf-8") as file:
            file.write("# Written by make.py: x y z, a turn, a size.\n" + "\n".join(kinds[kind]) + "\n")
        sway = ', material = "reed"' if kind.startswith(("reed", "sedge", "tuft")) else ""
        lines.append('    { model = "%s.glb", places = "%s.places"%s },' % (kind, kind, sway))
        print("%-9s %4d places" % (kind, len(kinds[kind])))
    lines.append("]")
    with open(os.path.join(ART, "marsh.scatter.toml"), "w", encoding="utf-8") as file:
        file.write("\n".join(lines) + "\n")


# ---------------------------------------------------------------- the sky

def make_sky(wide=2048, tall=1024):
    """art/sky.png, the sky all round (+x at the middle, -z a quarter of the way in, y up):
    thick cloud and mist a while before sunrise, palest low down where the sun will come
    up, past the landing; so the air over the marsh is palest there too."""
    up = math.pi * (0.5 - (np.arange(tall) + 0.5) / tall)
    round_ = 2 * math.pi * ((np.arange(wide) + 0.5) / wide - 0.5)
    y = np.sin(up)[:, None]
    flat = np.cos(up)[:, None]
    x, z = flat * np.cos(round_)[None], flat * np.sin(round_)[None]
    high = np.degrees(up)[:, None]
    glow = np.radians(9.0)
    towards = 0.5 + 0.5 * (math.sin(glow) * x - math.cos(glow) * z) / np.maximum(flat, 1e-6)
    low = 0.052 + 0.125 * towards ** 4
    light = low + (0.020 - low) * step(0, 50, np.abs(high)) ** 0.75
    cloud = rolling(x / (np.abs(y) + 0.22) * 1.1 + 11, z / (np.abs(y) + 0.22) * 1.1 + 4, seed=61, octaves=5)
    light = light * (1 + 0.30 * cloud * step(4, 26, high))
    light = np.where(high < 0, light + (0.010 - light) * step(-4, -34, high), light)
    warm = towards ** 8 * (1 - step(0, 20, np.abs(high)))
    value = light[..., None] * np.stack([0.70 + 0.16 * warm, 1.0 + 0.0 * warm, 1.17 - 0.12 * warm], -1)
    coded = np.where(value <= 0.0031308, value * 12.92, 1.055 * np.maximum(value, 0) ** (1 / 2.4) - 0.055) * 255
    j, i = np.meshgrid(np.arange(tall), np.arange(wide), indexing="ij")
    grain = np.stack([hashed(i, j, 0 * i + k, 71) for k in range(3)], -1) - 0.5
    png(os.path.join(ART, "sky.png"), np.clip(np.round(coded + grain), 0, 255))


# ---------------------------------------------------------------- the photographs

SCANS = {
    # Our name: the scan's file, how large we keep it.
    "planks": ("brown_planks_05/brown_planks_05_%s_2k.jpg", 2048, ("diff", "nor_gl", "arm")),
    "wood": ("fine_grained_wood/fine_grained_wood_%s_2k.jpg", 2048, ("col", "nor_gl", "arm")),
    "bark": ("chinese_cedar_bark/chinese_cedar_bark_%s_2k.jpg", 1024, ("diff", "nor_gl", "arm")),
    "mud": ("forest_ground_04/forest_ground_04_%s_2k.jpg", 1024, ("diff", "nor_gl", "arm")),
}


def take(folder):
    """The scans out of a folder of downloads (Poly Haven's, and ambientCG's beside it),
    sized for the picture; and three pictures worked out of them: iron, fibre, dead leaves."""
    os.makedirs(SCAN, exist_ok=True)
    for name, (file, size, kinds) in SCANS.items():
        kept = [opened(os.path.join(folder, file % kind), size, size) for kind in kinds]
        if name == "wood":
            kept[0] = np.clip(0.16 + 1.15 * (kept[0] * 0.55 + 0.45 * kept[0].mean(2, keepdims=True)), 0, 1)
            kept = weathered(*kept, seed=12, cracks=430)
        if name == "planks":
            # The boards' grain runs along u: stood up to be weathered, and laid down again.
            stood = lambda p: p.transpose(1, 0, 2)
            bent = stood(kept[1])
            bent = np.stack([1 - bent[..., 1], 1 - bent[..., 0], bent[..., 2]], -1)
            out = weathered(stood(kept[0]) * np.array([0.93, 0.90, 0.86]), bent, stood(kept[2]), seed=5, cracks=620, rows=[(a, b) for a, b in ROWS])
            back = np.stack([1 - out[1][..., 1], 1 - out[1][..., 0], out[1][..., 2]], -1)
            kept = [stood(out[0]), stood(back), stood(out[2])]
        for picture, end in zip(kept, ("", "_n", "_s")):
            jpg(name + end + ".jpg", picture, 4 if end == "_s" else 3)
    # Iron: a lichened rock's patches, as rust on dark metal.
    rock = opened(os.path.join(folder, "mossy_rock/mossy_rock_diff_2k.jpg"), 1024, 1024)
    grey = rock.mean(2)
    rank = np.argsort(np.argsort(grey.reshape(-1))).reshape(grey.shape) / grey.size
    fine = np.clip((grey - grey.mean()) / grey.std() * 0.10, -0.25, 0.25)[..., None]
    rusty = step(0.60, 0.93, rank)[..., None]
    iron = (np.array([0.205, 0.195, 0.190]) * (1 - rusty) + np.array([0.43, 0.245, 0.135]) * rusty) * (1 + 1.4 * fine)
    jpg("iron.jpg", iron, 3)
    jpg("iron_n.jpg", opened(os.path.join(folder, "mossy_rock/mossy_rock_nor_gl_2k.jpg"), 1024, 1024), 3)
    # Fibre: the grain of one clean board, evened out, running along v: canes, blades, rope.
    a, b = ROWS[5]
    strip = opened(os.path.join(folder, "brown_planks_05/brown_planks_05_diff_2k.jpg"), 2048, 2048)[a + 6:b - 6, 200:1224].transpose(1, 0, 2)
    bend = opened(os.path.join(folder, "brown_planks_05/brown_planks_05_nor_gl_2k.jpg"), 2048, 2048)[a + 6:b - 6, 200:1224].transpose(1, 0, 2)
    rows, cols = strip.shape[:2]
    grey = strip.mean(2)
    kernel = np.ones(41) / 41
    slow = np.apply_along_axis(lambda v: np.convolve(np.pad(v, 20, mode="edge"), kernel, "valid"), 1, grey)
    slow = np.apply_along_axis(lambda v: np.convolve(np.pad(v, 20, mode="edge"), kernel, "valid"), 0, slow)
    even = np.clip(0.80 * (1 + 2.6 * (grey / slow - 1)), 0.25, 1.0)
    j = np.linspace(0, 1, rows)[:, None]
    even = even * step(0, 0.1, j) + even[::-1] * (1 - step(0, 0.1, j))
    grid = lambda p: p[np.linspace(0, rows - 1, 512).astype(int)][:, np.linspace(0, cols - 1, 256).astype(int)]
    jpg("fibre.jpg", np.repeat(grid(even)[..., None], 3, 2), 3)
    # The board's picture runs along u; turned to run along v, its two slopes change places.
    turned_ = np.stack([bend[..., 1], 1 - bend[..., 0], bend[..., 2]], -1)
    jpg("fibre_n.jpg", grid(turned_), 3)
    # Last autumn's leaves: a green leaf's picture gone brown, and its outline.
    leaf = os.path.join(folder, "../ambientcg/LeafSet022/LeafSet022_2K-JPG_%s.jpg")
    green = opened(leaf % "Color", 1024, 1024)
    grey = (green @ np.array([0.25, 0.60, 0.15]))[..., None]
    brown = np.clip(0.18 + 1.0 * (grey - 0.30), 0.04, 1) * np.array([0.92, 0.56, 0.32]) + 0.10 * np.clip(green - grey, 0, 1)
    jpg("leaf.jpg", brown, 3)
    jpg("leaf_n.jpg", opened(leaf % "NormalGL", 1024, 1024), 3)
    mask = opened(leaf % "Opacity", 512, 512)
    png(os.path.join(SCAN, "leaf_mask.png"), np.round(mask * 255))


def main():
    if len(sys.argv) > 2 and sys.argv[1] == "take":
        take(sys.argv[2])
        return
    only = set(sys.argv[1:])

    def wanted(name):
        return not only or name in only

    if wanted("deck"):
        make_deck()
    if wanted("timber") or wanted("landing"):
        hangs = make_timber()
        lamps, corner = make_landing()
        with open(os.path.join(HERE, "places.luau"), "w", encoding="utf-8") as file:
            file.write("-- Written by make.py: where the lanterns hang (the hook each hangs from), nearest first,\n-- and the landing's corner. Not edited.\nreturn {\n\tlanterns = {\n")
            for p in hangs + lamps:
                file.write("\t\t{ x = %.4f, y = %.4f, z = %.4f },\n" % tuple(p))
            file.write("\t},\n\tlanding = { x = %.4f, y = %.4f, z = %.4f },\n}\n" % tuple(corner))
    if wanted("bank"):
        make_bank()
    if wanted("water"):
        make_water()
    if wanted("growth"):
        make_growth()
    if wanted("leaves"):
        fallen()
    if wanted("boat"):
        make_boat()
    if wanted("heron"):
        make_heron()
        make_flight()
    if wanted("places"):
        make_places()
    if wanted("lantern"):
        make_panes()
        make_wax()
        make_lantern()
    if wanted("sky"):
        make_sky()


if __name__ == "__main__":
    main()
