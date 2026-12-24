"""What every piece of the film "The snow halt" is made with: noise that is the same on
every machine, pictures, triangles gathered by material and written as .glb, and the few
shapes everything here is built from: tubes, lathes, boxes with round edges, sections swept
along a way, boards cut out of a scan, and snow that lies on things.

Python with numpy (Blender's own will do) and ffmpeg.
"""

import json
import math
import os
import struct
import subprocess
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.join(HERE, "art")
SCAN = os.path.join(ART, "scan")

UP = np.array([0.0, 1.0, 0.0])
X, Y, Z = np.eye(3)


# ---------------------------------------------------------------- noise, from whole numbers

def hashed(i, j, k, seed):
    """0 to 1 from whole numbers, the same on every machine."""
    i, j, k = np.broadcast_arrays(np.asarray(i), np.asarray(j), np.asarray(k))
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


def coded(c):
    """Linear light as a screen's 0 to 1."""
    c = np.maximum(np.asarray(c, float), 0)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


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


def opened(path, wide, tall):
    """A picture's pixels, 0 to 1, at this size."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-vf", "scale=%d:%d:flags=lanczos" % (wide, tall), "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], check=True, capture_output=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(tall, wide, 3) / 255.0


def jpg(name, picture, quality=2):
    rows, cols = picture.shape[:2]
    data = np.clip(np.round(picture * 255), 0, 255).astype(np.uint8).tobytes()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % (cols, rows), "-i", "-", "-q:v", str(quality), "-map_metadata", "-1", os.path.join(SCAN, name)], input=data, check=True)


def softened(p, down, across):
    """`p` blurred by so many pixels down and across, round its edges: it still tiles."""
    fy = np.fft.fftfreq(p.shape[0])[:, None]
    fx = np.fft.rfftfreq(p.shape[1])[None]
    return np.fft.irfft2(np.fft.rfft2(p) * np.exp(-2 * math.pi ** 2 * ((fy * down) ** 2 + (fx * across) ** 2)), s=p.shape)


# ---------------------------------------------------------------- triangles

class Mesh:
    """Triangles gathered piece by piece, by material."""

    def __init__(self):
        self.parts = {}

    def add(self, material, p, n, uv, color, faces, uv2=None, sky=1.0):
        """`sky`: how much of the sky each corner sees; it travels as the colour's alpha."""
        part = self.parts.setdefault(material, dict(p=[], n=[], uv=[], uv2=[], c=[], a=[], f=[], count=0))
        p = np.asarray(p, float).reshape(-1, 3)
        k = len(p)
        part["p"].append(p)
        part["n"].append(np.asarray(n, float).reshape(-1, 3))
        part["uv"].append(np.asarray(uv, float).reshape(-1, 2))
        part["uv2"].append(np.zeros((k, 2)) if uv2 is None else np.broadcast_to(np.asarray(uv2, float), (k, 2)) if np.asarray(uv2).ndim == 1 else np.asarray(uv2, float).reshape(-1, 2))
        part["c"].append(np.broadcast_to(np.asarray(color, float), (k, 3)).astype(float))
        part["a"].append(np.broadcast_to(np.asarray(sky, float), (k,)).astype(float))
        part["f"].append(np.asarray(faces, np.int64).reshape(-1, 3) + part["count"])
        part["count"] += k

    def grid(self, material, P, uv, color, uv2=None, wrap=False, flip=False, normals=None, out=None, sky=1.0):
        """A sheet of rows by columns; `wrap`: its last column is its first again; `out`: the
        way it faces on the whole, where that is easier said than its winding."""
        P = np.asarray(P, float)
        rows, cols = P.shape[:2]
        if normals is None:
            normals = sheet_normals(P, wrap)
            if flip if out is None else (normals @ np.asarray(out, float)).sum() < 0:
                normals = -normals
        a = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1)[None]).reshape(-1)
        faces = np.stack([a, a + 1, a + cols, a + 1, a + cols + 1, a + cols], 1).reshape(-1, 3)
        if flip:
            faces = faces[:, [0, 2, 1]]
        self.add(material, P, normals, uv, color, faces, uv2, sky if np.ndim(sky) == 0 else np.reshape(sky, -1))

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

    def tube(self, material, path, radius, sides=10, color=(1, 1, 1), scale=(1.0, 1.0), rough=None, caps=True, uv0=(0.0, 0.0), start=None, squash=None, push=None, uv2=None):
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
        self.grid(material, P, np.stack([U, V], -1), col, wrap=True, uv2=uv2)
        if caps:
            for end, way_ in ((0, -1), (m - 1, 1)):
                shade = col if col.ndim == 1 else col.reshape(m, sides + 1, 3)[end, 0]
                self.fan(material, P[end, :-1], ahead[end] * way_,
                         lambda pts, mid: np.stack([(pts - mid) @ frame[end, 0], (pts - mid) @ frame[end, 1]], -1) * 0.7 + np.array(uv0), np.asarray(shade) * 0.8, uv2)
        return P

    def lathe(self, material, profile, origin, axis=UP, sides=96, color=(1, 1, 1), scale=1.0, uv2=None, start=None, dent=0.0, seed=0, sharp=math.radians(40), inside=False):
        """A turned shape: `profile` is (radius, how far along `axis`) from one end to the
        other, either way round. It faces away from what it holds, a plate along `axis`;
        `inside`: the other way, as a bowl one looks into. A bend sharper than `sharp`
        keeps its edge; the rest is round."""
        profile = np.asarray(profile, float)
        r, h = profile[:, 0], profile[:, 1]
        if abs(r[-1] - r[0]) > np.ptp(h):
            out = -1.0 if r[-1] > r[0] else 1.0
        else:
            out = 1.0 if ((r[1:] ** 2 + r[:-1] ** 2) * np.diff(h)).sum() >= 0 else -1.0
        out = -out if inside else out
        axis = unit(np.asarray(axis, float))
        side = np.asarray(start if start is not None else (X if abs(axis @ X) < 0.8 else Z), float)
        side = unit(side - axis * (side @ axis))
        other = np.cross(axis, side)
        turn = np.linspace(0, 2 * math.pi, sides + 1)
        ring = np.cos(turn)[:, None] * side + np.sin(turn)[:, None] * other
        # Split where it bends sharply, so a machined edge is an edge.
        runs, start_ = [], 0
        d = np.diff(profile, axis=0)
        for i in range(1, len(d)):
            a, b = d[i - 1], d[i]
            if np.linalg.norm(a) < 1e-9 or np.linalg.norm(b) < 1e-9:
                continue
            if math.acos(max(-1.0, min(1.0, float(a @ b / np.linalg.norm(a) / np.linalg.norm(b))))) > sharp:
                runs.append((start_, i + 1))
                start_ = i
        runs.append((start_, len(profile)))
        along = np.concatenate([[0], np.cumsum(np.linalg.norm(d, axis=1))])
        for a, b in runs:
            r, h = profile[a:b, 0], profile[a:b, 1]
            g = np.stack([np.gradient(r), np.gradient(h)], -1) if b - a > 1 else np.zeros((1, 2))
            g = unit(g)
            n = g[:, 1][:, None, None] * ring[None] - g[:, 0][:, None, None] * axis
            R = r[:, None]
            if dent:
                R = R * (1 + dent * noise(np.cos(turn)[None] * 3 + r[:, None] * 7, np.sin(turn)[None] * 3, h[:, None] * 5, seed=seed))
                R[:, -1] = R[:, 0]
            P = np.asarray(origin, float) + R[..., None] * ring[None] + (h[:, None, None] * axis)
            uv = np.stack([np.broadcast_to(turn * max(r.max(), 0.01), P.shape[:2]), np.broadcast_to(along[a:b][:, None], P.shape[:2])], -1) * scale
            if abs(axis @ UP) < 0.7:
                # Lying on its side: what has run down the paint runs down it still. A drum
                # wears its picture hung from its top, a plate has it flat.
                if np.abs(np.diff(h)).sum() > np.abs(np.diff(r)).sum():
                    down = np.arccos(np.clip(ring @ UP, -1, 1)) * max(r.max(), 0.01)
                    uv = np.stack([np.broadcast_to(h[:, None], P.shape[:2]), np.broadcast_to(down, P.shape[:2])], -1) * scale
                else:
                    uv = np.stack([P @ unit(np.cross(UP, axis)), -(P @ UP)], -1) * scale
            self.grid(material, P, uv, color, uv2=uv2, wrap=True, normals=unit(n) * out)

    def box(self, material, centre, half, r=0.01, axes=(X, Y, Z), color=(1, 1, 1), scale=1.0, uv2=None, bends=3, cuts=(1, 1, 1), push=None, uv0=(0.0, 0.0)):
        """A box with round edges: `half` its half sizes along `axes`, `r` the round."""
        centre, half = np.asarray(centre, float), np.asarray(half, float)
        axes = np.array([np.asarray(a, float) for a in axes])
        r = min(r, half.min() * 0.999)
        bend = np.radians(np.linspace(45, 0, bends + 1))[:-1]
        for a in range(3):
            u, v = (a + 1) % 3, (a + 2) % 3
            for sign in (-1, 1):
                tans, spots = [], []
                for k in (u, v):
                    flat = np.linspace(-1, 1, cuts[k] + 1) * (half[k] - r)
                    tans.append(np.concatenate([-np.tan(bend), np.zeros(cuts[k] + 1), np.tan(bend[::-1])]))
                    spots.append(np.concatenate([np.full(bends, flat[0]), flat, np.full(bends, flat[-1])]))
                tu, tv = np.meshgrid(tans[0], tans[1], indexing="ij")
                su, sv = np.meshgrid(spots[0], spots[1], indexing="ij")
                way = unit(np.stack([tu, tv, np.ones_like(tu)], -1))
                local = np.zeros(tu.shape + (3,))
                normal = np.zeros(tu.shape + (3,))
                local[..., u], local[..., v] = su + r * way[..., 0], sv + r * way[..., 1]
                local[..., a] = sign * (half[a] - r + r * way[..., 2])
                normal[..., u], normal[..., v], normal[..., a] = way[..., 0], way[..., 1], sign * way[..., 2]
                P, N = centre + local @ axes, normal @ axes
                if push is not None:
                    P = push(P, N)
                uv = np.stack([local[..., u], local[..., v]], -1) * scale + np.array(uv0)
                self.grid(material, P, uv, color, uv2=uv2, normals=N, flip=sign > 0)

    def sweep(self, material, section, path, color=(1, 1, 1), up=UP, scale=1.0, uv2=None, caps=True, sizes=None, uv0=(0.0, 0.0), closed=True):
        """A `section` (across, up; its last place its first again when `closed`) carried
        along `path`. It faces out of the section, whichever way round that is written."""
        section = np.asarray(section, float)
        nexts = np.roll(section, -1, axis=0)
        flip = (section[:, 0] * nexts[:, 1] - nexts[:, 0] * section[:, 1]).sum() > 0
        path = np.asarray(path, float)
        ahead = unit(np.gradient(path, axis=0))
        side = unit(np.cross(ahead, np.broadcast_to(np.asarray(up, float), ahead.shape)))
        high = np.cross(side, ahead)
        sizes = np.ones(len(path)) if sizes is None else np.asarray(sizes, float)
        P = path[:, None] + sizes[:, None, None] * (section[None, :, 0, None] * side[:, None] + section[None, :, 1, None] * high[:, None])
        round_ = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(section, axis=0), axis=1))])
        along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        uv = np.stack([np.broadcast_to(round_, P.shape[:2]), np.broadcast_to(along[:, None], P.shape[:2])], -1) * scale + np.array(uv0)
        self.grid(material, P, uv, color, uv2=uv2, wrap=closed, flip=flip)
        if caps and closed:
            for end, way_ in ((0, -1), (len(path) - 1, 1)):
                self.fan(material, P[end, :-1], ahead[end] * way_, lambda pts, mid: np.stack([(pts - mid) @ side[end], (pts - mid) @ high[end]], -1) * scale + np.array(uv0), np.asarray(color, float), uv2)
        return P

    def count(self):
        return sum(sum(len(f) for f in part["f"]) for part in self.parts.values())


def sheet_normals(P, wrap=False):
    rows = P.shape[0]
    down = np.gradient(P, axis=0) if rows > 1 else np.zeros_like(P)
    if wrap:
        across = np.empty_like(P)
        across[:, 1:-1] = P[:, 2:] - P[:, :-2]
        across[:, 0] = across[:, -1] = P[:, 1] - P[:, -2]
    else:
        across = np.gradient(P, axis=1)
    return unit(np.cross(across, down))


def rounded(points, r, per=5):
    """A closed outline through `points` with each corner rounded by `r`, its first place
    again at its end."""
    points = np.asarray(points, float)
    out, n = [], len(points)
    for i in range(n):
        p, a, b = points[i], points[i - 1], points[(i + 1) % n]
        u, v = unit(a - p), unit(b - p)
        angle = math.acos(max(-1.0, min(1.0, float(u @ v))))
        cut = min(r / math.tan(angle / 2), 0.49 * np.linalg.norm(a - p), 0.49 * np.linalg.norm(b - p))
        s, e = p + u * cut, p + v * cut
        for t in np.linspace(0, 1, per):
            out.append((1 - t) ** 2 * s + 2 * t * (1 - t) * p + t * t * e)
    return np.array(out + out[:1])


def outward(p, n, f):
    """The triangles, each wound so that its face looks where its corners' normals do."""
    a, b, c = p[f[:, 0]], p[f[:, 1]], p[f[:, 2]]
    turned_ = np.einsum("ij,ij->i", np.cross(b - a, c - a), n[f].sum(1)) < 0
    f = f.copy()
    f[turned_, 1], f[turned_, 2] = f[turned_, 2].copy(), f[turned_, 1].copy()
    return f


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
        part["f"] = [outward(p, n, np.concatenate(part["f"]))]
        uv = np.concatenate(part["uv"]).astype("<f4")
        uv2 = np.concatenate(part["uv2"]).astype("<f4")
        c = np.clip(np.concatenate(part["c"]), 0, 1)
        c = np.round(np.concatenate([c, np.clip(np.concatenate(part["a"]), 0, 1)[:, None]], 1) * 65535).astype("<u2")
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
        "asset": {"version": "2.0", "generator": "halt/make.py"}, "scene": 0, "scenes": [{"nodes": [0]}],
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
    print("%-14s %8d triangles %6.1f MB" % (name, mesh.count(), os.path.getsize(path) / 1e6), flush=True)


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
IRON = painted("iron.jpg", "iron_n.jpg", None, rough=0.55, metal=0.0)
SNOW = painted(None, None, None, rough=0.75)


# ---------------------------------------------------------------- bodies out of bars

def melted(a, b, ra, rb, cell, soft, rough, flat=1.0):
    """The skin of many round bars (from `a` to `b`, as wide as `ra` and `rb` there) melted
    together over `soft` metres: places, normals, triangles. `rough(places)` swells it by so
    many metres; `flat`: how high the bars are for their width."""
    a, b = a.astype(np.float32), b.astype(np.float32)
    wide = np.maximum(ra, rb) + 4.5 * soft + 0.03
    lo = np.minimum(a, b).min(0) - wide.max() - cell
    size = np.ceil((np.maximum(a, b).max(0) + wide.max() + cell - lo) / cell).astype(int) + 2
    much = np.zeros(size, np.float32)
    axes = [(lo[k] + cell * np.arange(size[k])).astype(np.float32) for k in range(3)]
    squash = np.array([1, 1 / flat, 1], np.float32)
    for p, q, r0, r1, w in zip(a, b, ra, rb, wide):
        first = np.maximum(((np.minimum(p, q) - w - lo) / cell).astype(int), 0)
        last = np.minimum(((np.maximum(p, q) + w - lo) / cell).astype(int) + 2, size)
        box = tuple(slice(i, j) for i, j in zip(first, last))
        x, y, z = ((axes[k][box[k]] - p[k]) * squash[k] for k in range(3))
        x, y, z = x[:, None, None], y[None, :, None], z[None, None]
        way = (q - p) * squash
        t = np.clip((x * way[0] + y * way[1] + z * way[2]) / max(float(way @ way), 1e-9), 0, 1)
        far = np.sqrt((x - way[0] * t) ** 2 + (y - way[1] * t) ** 2 + (z - way[2] * t) ** 2)
        much[box] += np.exp((r0 + (r1 - r0) * t - far) / np.float32(soft))
    d = -soft * np.log(np.maximum(much, 1e-30))
    near = np.nonzero(np.abs(d) < 0.11)
    d[near] -= rough(np.stack([axes[k][near[k]] for k in range(3)], -1).astype(float))
    return skinned(d, lo, cell)


def packed(mesh, a, b, ra, rb, cell, soft, seed, lumps=0.05):
    """Snow pressed on in clods, from the places `a` to `b`, melted into one body."""
    p, n, f = melted(np.asarray(a), np.asarray(b), np.asarray(ra), np.asarray(rb), cell, soft, lambda q: lumps * (0.10 * noise(*(q * 9).T, seed=seed) + 0.05 * noise(*(q * 24).T, seed=seed + 1)))
    mesh.add("snow", p, n, np.zeros((len(p), 2)), (1, 1, 1), f)


def skinned(d, lo, cell):
    """The skin of a field where it passes through nothing: one place in each cell it crosses,
    in the middle of where it cuts the cell's edges, and a square round each cut edge."""
    inside = d < 0
    corners = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    count = sum(inside[i:d.shape[0] - 1 + i, j:d.shape[1] - 1 + j, k:d.shape[2] - 1 + k].astype(np.int8) for i, j, k in corners)
    at = np.argwhere((count > 0) & (count < 8))
    v = np.stack([d[tuple((at + c).T)] for c in corners], -1)
    total, n = np.zeros((len(at), 3)), np.zeros(len(at))
    for i, c in enumerate(corners):
        for k in range(3):
            if c[k]:
                continue
            j = i + (4, 2, 1)[k]
            cut = (v[:, i] < 0) != (v[:, j] < 0)
            t = np.where(cut, v[:, i] / np.where(cut, v[:, i] - v[:, j], 1), 0)
            total += (np.array(c, float) + np.eye(3)[k] * t[:, None]) * cut[:, None]
            n += cut
    f = total / n[:, None]
    # The way out is the field's own slope, so the shade is as smooth as the field.
    normal = np.zeros((len(at), 3))
    for c in corners:
        w = np.prod(np.where(np.array(c) == 1, f, 1 - f), axis=1)
        for k in range(3):
            up, down = at + c, at + c
            up[:, k] = np.minimum(up[:, k] + 1, d.shape[k] - 1)
            down[:, k] = np.maximum(down[:, k] - 1, 0)
            normal[:, k] += w * (d[tuple(up.T)] - d[tuple(down.T)])
    index = np.full([s - 1 for s in d.shape], -1, np.int64)
    index[tuple(at.T)] = np.arange(len(at))
    faces = []
    for k in range(3):
        u, w = np.eye(3, dtype=int)[(k + 1) % 3], np.eye(3, dtype=int)[(k + 2) % 3]
        head, tail = [slice(1, -1)] * 3, [slice(1, -1)] * 3
        head[k], tail[k] = slice(0, -1), slice(1, None)
        e = np.argwhere(inside[tuple(head)] != inside[tuple(tail)]) + (1 - np.eye(3, dtype=int)[k])
        q = [index[tuple((e - o).T)] for o in (0 * u, u, u + w, w)]
        faces += [np.stack([q[0], q[1], q[2]], -1), np.stack([q[0], q[2], q[3]], -1)]
    return lo + cell * (at + f), unit(normal), np.concatenate(faces)


# ---------------------------------------------------------------- boards

# Where each board of the scan lies in its picture, from its top edge to its bottom, in
# 2048ths, past the lip the board above covers.
ROWS = [(104, 276), (332, 507), (562, 733), (788, 962), (1016, 1186), (1242, 1414), (1470, 1638), (1694, 1867)]
BOARD_SCALE = 1 / 2.3   # the picture is 2.3 m of board along


def plank(mesh, rng, middle, right, up, out, length, width, thick, tone, rows=10, warp=1.0, worn=0.004, tops=9):
    """One board: `right` along its length, `up` across its width, its face to `out`. Its
    long edges are rounded, its ends a little torn, and it is never quite flat."""
    right, up, out = (np.asarray(v, float) for v in (right, up, out))
    row = ROWS[rng.integers(len(ROWS))]
    slip, over, flipped = rng.random(), rng.random() < 0.5, rng.random() < 0.5
    r = min(0.0035 + 0.003 * rng.random(), thick * 0.35)
    bends = np.radians([22.5, 45, 67.5, 90])
    top = np.linspace(-width / 2 + r, width / 2 - r, tops)
    v = np.array([*top, *(width / 2 - r + r * np.sin(bends)), width / 2, -width / 2, *(-width / 2 + r - r * np.sin(bends[::-1])), top[0]])
    h = np.array([*[0.0] * tops, *(-r + r * np.cos(bends)), -thick, -thick, *(-r + r * np.cos(bends[::-1])), 0.0])
    q = np.concatenate([top / width + 0.5, [0.985, 1.0, 1.01, 1.02, 1.12, -0.12, -0.02, -0.01, 0.0, 0.015, top[0] / width + 0.5]])
    u = np.linspace(-0.5, 0.5, rows + 1)
    u = 0.5 * np.sign(u) * (1 - (1 - np.abs(2 * u)) ** 1.25)
    U, V = np.meshgrid(u, v, indexing="ij")
    H = np.broadcast_to(h, U.shape).copy()
    seed = int(rng.integers(1 << 20))
    X_ = U * length + (worn * noise(V * 60 + 3, U * 2, seed=seed) + V * rng.normal(0, 0.02)) * step(0.42, 0.5, np.abs(U)) * np.sign(U)
    face = H > -thick * 0.5
    lift = warp * (rng.normal(0.0, 0.0022) * (2 * V / width) ** 2 + rng.normal(0, 0.006) * U * V / 0.2 + 0.0022 * noise(X_ * 1.7 + seed % 97, V * 9, seed=seed + 3)) * face
    V2 = V + 0.0012 * noise(X_ * 3, seed=seed + 5) * np.sign(V)
    P = middle + right * X_[..., None] + up * V2[..., None] + out * (H + lift)[..., None]
    q = 1 - q if flipped else q
    picture = np.stack([(X_ if over else -X_) * BOARD_SCALE + slip, (row[0] + np.broadcast_to(q, U.shape) * (row[1] - row[0])) / 2048.0], -1)
    dark = 1 - 0.35 * step(0.47, 0.5, np.abs(U))
    color = np.asarray(tone)[None, None] * dark[..., None] * np.where(face, 1.0, 0.5)[..., None]
    uv2 = np.stack([U + 0.5, np.broadcast_to(np.where(h > -thick * 0.5, np.clip(v / width + 0.5, 0, 1), 2.0), U.shape)], -1)
    mesh.grid("planks", P, picture, color.reshape(-1, 3), uv2=uv2, wrap=True, flip=np.cross(up, right) @ out < 0)
    for end in (0, rows):
        mesh.fan("planks", P[end, :-1], right * (1 if end else -1),
                 lambda pts, mid: np.stack([(pts - mid) @ out * 0.5 + slip, (row[0] + 60 + (pts - mid) @ up * 300) / 2048.0], -1),
                 np.asarray(tone) * 0.45, np.array([2.0, 2.0]))


def timber(mesh, rng, a, b, wide, tall, tone=(1, 1, 1), up=UP, r=0.012, rows=8, crooked=0.006, material="timber", scale=1.0):
    """A squared timber from `a` to `b`, its edges rounded, a little crooked on its way."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    s = np.linspace(0, 1, rows + 1)
    seed = int(rng.integers(1 << 20))
    ahead = unit(b - a)
    side = unit(np.cross(ahead, np.asarray(up, float)))
    path = a + (b - a) * s[:, None] + side * (crooked * noise(s * 2.5, seed=seed))[:, None]
    section = rounded([(-wide / 2, -tall / 2), (wide / 2, -tall / 2), (wide / 2, tall / 2), (-wide / 2, tall / 2)], r, 5)
    mesh.sweep(material, section, path, color=np.asarray(tone, float), up=up, uv0=(rng.random(), rng.random()), scale=scale)


def pole(mesh, rng, foot, head, r0, r1, tone=(1, 1, 1), sides=24, rows=12, bend=0.006, material="timber", rough_=0.05):
    """A round post: not quite straight, not quite round, its head weathered round."""
    foot, head = np.asarray(foot, float), np.asarray(head, float)
    long = np.linalg.norm(head - foot)
    s = np.linspace(0, 1, rows + 1)
    s = np.unique(np.concatenate([s[s < 1 - 0.05 / long], 1 - np.array([0.05, 0.035, 0.022, 0.012, 0.005, 0.001, 0.0]) / long]))
    seed = int(rng.integers(1 << 20))
    path = foot + (head - foot) * s[:, None] + np.stack([noise(s * 1.7 + 5, seed=seed), 0 * s, noise(s * 1.7 + 9, seed=seed + 1)], -1) * bend * long
    radius = r0 + (r1 - r0) * s
    left = np.clip((1 - s) * long / 0.045, 0, 1)
    radius = radius * (0.72 + 0.28 * np.sqrt(np.maximum(1 - (1 - left) ** 2, 0)))

    def rough(turn, along):
        out = rough_ * noise(np.cos(turn) * 1.3 + 7, np.sin(turn) * 1.3, along * 1.1, seed=seed + 2)
        return out + rough_ * 0.45 * noise(np.cos(turn) * 6, np.sin(turn) * 6, along * 0.9, seed=seed + 3)

    mesh.tube(material, path, radius, sides=sides, color=np.asarray(tone, float), rough=rough, uv0=(rng.random(), rng.random()))
    return path


# ---------------------------------------------------------------- snow that lies on things

def snow_on(mesh, path, wide, tall, seed=1, every=0.05, across=12, spill=0.10, ends=1.0, side=None, lumps=0.22, thin=0.0):
    """Snow along `path` (the top of a rail, a sill, an arm): a soft loaf as wide as `wide`
    and as high as `tall`, higher here and lower there, hanging a little over its sides and
    rounded at its ends. `thin`: how much of the way it is blown bare."""
    path = np.asarray(path, float)
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    m = max(int(along[-1] / every), 6)
    s = np.linspace(0, along[-1], m + 1)
    # Closer at its ends, which are round.
    t = s / along[-1]
    s = along[-1] * (0.5 - 0.5 * np.cos(np.pi * (0.5 + (t - 0.5) * 0.94)) - 0.5 * (1 - np.cos(np.pi * 0.03))) / (np.cos(np.pi * 0.03))
    line = np.stack([np.interp(s, along, path[:, k]) for k in range(3)], -1)
    ahead = unit(np.gradient(line, axis=0))
    side = unit(np.cross(ahead, UP)) if side is None else np.broadcast_to(unit(np.asarray(side, float)), ahead.shape)
    wide = np.broadcast_to(np.asarray(wide, float), path.shape[:1])
    wide = np.interp(s, along, wide)
    here = np.minimum(s, along[-1] - s) / np.maximum(np.minimum(wide * 0.5 * ends, along[-1] * 0.5), 1e-6)
    end = np.sqrt(np.clip(1 - (1 - np.clip(here, 0, 1)) ** 2, 0, 1))
    much = 1 + lumps * rolling(s / 0.35, seed=seed, octaves=3) * 1.6
    if thin:
        much = much * step(-0.25, 0.25, noise(s / 0.5, seed=seed + 40) + 1 - 2 * thin)
    high = tall * much * end
    half = wide * 0.5 * (1 + spill * (1 + 0.6 * noise(s / 0.22, seed=seed + 7))) * (0.25 + 0.75 * end)
    a = np.linspace(-0.06, 1.06, across + 1) * math.pi
    c, u = np.cos(a), np.sin(a)
    # A loaf's section: flat along the bottom, full at the shoulders, round on top.
    x = np.sign(c) * np.abs(c) ** 0.75
    y = np.where(u > 0, np.abs(u) ** 0.80, u * 0.9)
    lump = 1 + 0.10 * noise(s[:, None] / 0.10, x[None] * 2.0, seed=seed + 3)
    P = line[:, None] + side[:, None] * (half[:, None] * x[None])[..., None] + UP * (high[:, None] * y[None] * lump)[..., None]
    mesh.grid("snow", P, P[..., [0, 2]], (1, 1, 1), out=UP)


def snow_heap(mesh, centre, radius, tall, seed=1, sides=40, rings=10, lumps=0.16, squash=(1.0, 1.0), soft=0.5):
    """A round cushion of snow: on a post's head, a lamp's shade, an insulator."""
    q = np.linspace(0, 1, rings + 1)
    turn = np.linspace(0, 2 * math.pi, sides + 1)
    r = np.sin(q * math.pi * 0.56) / math.sin(math.pi * 0.56 if q[-1] * 0.56 < 0.5 else math.pi * 0.5)
    y = np.cos(q * math.pi * 0.56)
    y = (y - y[-1]) / (1 - y[-1])
    y = np.sign(y) * np.abs(y) ** (0.6 + soft * 0.5)
    k = 1 + lumps * noise(np.cos(turn)[None] * 1.6 * r[:, None] + seed, np.sin(turn)[None] * 1.6 * r[:, None], y[:, None], seed=seed)
    k[:, -1] = k[:, 0]
    P = np.asarray(centre, float) + np.stack([radius * squash[0] * r[:, None] * np.cos(turn)[None] * k, tall * y[:, None] * (0.5 + 0.5 * k), radius * squash[1] * r[:, None] * np.sin(turn)[None] * k], -1)
    mesh.grid("snow", P, P[..., [0, 2]], (1, 1, 1), wrap=True, out=UP)


def turned(yaw, pitch=0.0, roll=0.0):
    """Three axes turned: about up, then about x, then about z (degrees)."""
    a, b, c = (math.radians(v) for v in (yaw, pitch, roll))
    ry = np.array([[math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]])
    rx = np.array([[1, 0, 0], [0, math.cos(b), -math.sin(b)], [0, math.sin(b), math.cos(b)]])
    rz = np.array([[math.cos(c), -math.sin(c), 0], [math.sin(c), math.cos(c), 0], [0, 0, 1]])
    return (ry @ rx @ rz).T
