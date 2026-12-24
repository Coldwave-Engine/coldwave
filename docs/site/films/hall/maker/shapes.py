"""What every piece of the hall is made with: noise from whole numbers, pictures read and
written, triangles gathered and written as a glTF file. No clock, no unseeded number."""

import json
import math
import os
import struct
import subprocess
import zlib

import numpy as np

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ART = os.path.join(HERE, "art")
SCAN = os.path.join(ART, "scan")

UP = np.array([0.0, 1.0, 0.0])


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


def write_glb(name, mesh, materials, rig=None):
    """`materials`: name to a glTF material whose pictures are named by file in art/scan.
    `rig`: joints as (name, parent, place), which four joints move each corner of each
    material's part and how much, and clips as (seconds of each key, each joint's turns,
    the first joint's places)."""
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
        if rig:
            attributes["JOINTS_0"] = accessor(rig["which"][material].astype("<u2"), "VEC4", 5123, 34962)
            attributes["WEIGHTS_0"] = accessor(rig["much"][material].astype("<f4"), "VEC4", 5126, 34962)
        spec = json.loads(json.dumps(materials[material]))
        spec["name"] = material
        for holder, key in ((spec, "normalTexture"), (spec, "occlusionTexture"), (spec, "emissiveTexture"),
                            (spec.get("pbrMetallicRoughness", {}), "baseColorTexture"), (spec.get("pbrMetallicRoughness", {}), "metallicRoughnessTexture")):
            if key in holder and isinstance(holder[key], str):
                holder[key] = texture(holder[key])
        if "occlusionTexture" in spec:
            spec["occlusionTexture"]["strength"] = 0    # the shaders read it; the engine must not
        made.append(spec)
        primitives.append({"attributes": attributes, "indices": accessor(f, "SCALAR", 5125, 34963), "material": len(made) - 1})
    shown = []
    for file in images:
        data = open(os.path.join(SCAN, file), "rb").read()
        shown.append({"bufferView": view(data), "mimeType": "image/png" if file.endswith(".png") else "image/jpeg"})
    while len(blob) % 4:
        blob.append(0)
    doc = {
        "asset": {"version": "2.0", "generator": "hall/make.py"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": name}], "meshes": [{"name": name, "primitives": primitives}], "materials": made,
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
    }
    if rig:
        joints = rig["joints"]
        place = {name: np.asarray(at, float) for name, _, at in joints}
        index = {name: i + 1 for i, (name, _, _) in enumerate(joints)}
        nodes = [{"mesh": 0, "skin": 0, "name": name}]
        for joint, parent, at in joints:
            node = {"name": joint, "translation": [float(v) for v in (place[joint] - (place[parent] if parent else 0))]}
            kids = [index[other] for other, of, _ in joints if of == joint]
            nodes.append({**node, **({"children": kids} if kids else {})})
        back = np.tile(np.eye(4), (len(joints), 1, 1))
        back[:, 3, :3] = [-place[joint] for joint, _, _ in joints]
        doc["nodes"] = nodes
        doc["scenes"] = [{"nodes": [0] + [index[j] for j, parent, _ in joints if not parent]}]
        doc["skins"] = [{"joints": [index[j] for j, _, _ in joints], "inverseBindMatrices": accessor(back.astype("<f4"), "MAT4", 5126, None)}]
        doc["animations"] = []
        for clip, (when, turns, places) in rig["clips"].items():
            when = np.asarray(when).astype("<f4")
            time = accessor(when, "SCALAR", 5126, None, min=[float(when[0])], max=[float(when[-1])])
            ways, samplers = [], []
            for joint, q in turns.items():
                samplers.append({"input": time, "output": accessor(np.asarray(q).astype("<f4"), "VEC4", 5126, None), "interpolation": "LINEAR"})
                ways.append({"sampler": len(samplers) - 1, "target": {"node": index[joint], "path": "rotation"}})
            samplers.append({"input": time, "output": accessor(np.asarray(places).astype("<f4"), "VEC3", 5126, None), "interpolation": "LINEAR"})
            ways.append({"sampler": len(samplers) - 1, "target": {"node": 1, "path": "translation"}})
            doc["animations"].append({"name": clip, "channels": ways, "samplers": samplers})
        doc["buffers"][0]["byteLength"] = len(blob)
    if images:
        doc.update(images=shown, textures=textures, samplers=[{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}])
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    path = os.path.join(ART, name + ".glb")
    with open(path, "wb") as file:
        file.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
        file.write(struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob))
    print("%-12s %7d triangles %6.1f MB" % (name, mesh.count(), os.path.getsize(path) / 1e6))


def painted(color=None, normal=None, surface=None, rough=1.0, metal=0.0, both=False, factor=None, other=None, **more):
    """A glTF material: its pictures by name, its factors. `other`: a picture only our own
    shaders read, in the place of the occlusion (whose strength is 0)."""
    pbr = {"metallicFactor": metal, "roughnessFactor": rough}
    if color:
        pbr["baseColorTexture"] = color
    if factor is not None:
        pbr["baseColorFactor"] = [float(v) for v in factor] + [1.0]
    out = {"pbrMetallicRoughness": pbr, "doubleSided": both, **more}
    if surface:
        pbr["metallicRoughnessTexture"] = surface
    if normal:
        out["normalTexture"] = normal
    if other:
        out["occlusionTexture"] = other
    return out

