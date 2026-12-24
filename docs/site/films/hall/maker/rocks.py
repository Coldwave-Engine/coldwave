"""Rocks that are scans of real ones (NOTES.md says whose): taken out of the download into one
small file, then placed: by the way the eye goes, in the heaps, and out in the sea."""

import json
import math
import os

import numpy as np

from .shapes import SCAN, Mesh, jpg, opened, painted, rolling, write_glb
from .stone import around, moss_on

FROM = "rock_moss_set_02"

# Which rock, x, y, z, its size beside the real one's, turned (degrees about up), leaning;
# whether it is near enough the lens to be drawn finer.
PLACED = (
    # By the way, right and left.
    (6, 2.55, -0.06, -3.45, 0.44, 150, 5, True), (2, 3.25, -0.02, -4.45, 0.50, 80, -5, True), (0, 1.95, -0.06, -4.55, 0.25, 140, 3, True),
    (2, -2.15, -0.05, -4.45, 0.40, 200, 3, True), (5, -2.85, -0.03, -5.65, 0.46, 300, 6, True), (1, -1.42, -0.05, -6.35, 0.27, 60, 0, True),
    (2, 2.35, -0.06, -9.05, 0.33, 200, 4, True), (5, 1.72, -0.06, -9.95, 0.21, 20, -6, True), (6, 3.35, -0.02, -8.6, 0.42, 100, 0, True), (1, 0.95, -0.075, -12.35, 0.22, 250, 0, True),
    (4, 1.85, -0.05, -13.1, 0.36, 130, 4, True), (1, 2.45, -0.04, -13.7, 0.30, 20, 0, True), (0, 1.45, -0.07, -13.75, 0.18, 210, 0, True), (6, -1.75, -0.07, -9.3, 0.24, 300, 0, True),
    # In the heaps under the breaches.
    (4, -3.15, 0.18, -11.05, 0.52, 200, 14, True), (3, -2.45, 0.02, -12.45, 0.50, 40, -8, True), (6, -3.75, 0.42, -12.55, 0.62, 330, 12, False), (0, -2.05, -0.04, -11.35, 0.42, 110, 5, True), (2, -3.95, 0.62, -11.6, 0.50, 15, 10, False), (1, -4.52, 0.86, -11.42, 0.46, 160, -8, False),
    (5, 3.35, 0.10, -15.35, 0.50, 160, 10, True), (3, 3.95, 0.34, -15.9, 0.52, 250, -9, False), (0, 2.75, -0.03, -16.15, 0.36, 320, 5, True), (4, -3.35, 0.02, -16.3, 0.46, 95, 6, True), (1, -2.72, -0.05, -15.35, 0.27, 10, 0, True),
    # Beyond the door.
    (6, 3.55, -0.10, -21.6, 0.80, 40, 0, True), (2, 5.1, -0.10, -23.4, 1.15, 120, 5, True), (1, 2.35, -0.09, -23.9, 0.36, 200, 0, True), (4, -4.35, -0.12, -22.3, 0.95, 260, -4, True), (0, 1.10, -0.10, -24.9, 0.36, 30, 0, True),
    (5, -8.3, -0.20, -27.6, 1.5, 70, 0, True), (5, 3.7, -0.16, -29.8, 0.95, 215, 0, True), (2, 7.6, -0.20, -35.5, 1.7, 200, 0, False),
)


def read(folder):
    """The download's rocks, as (places, uvs, triangles)."""
    at = os.path.join(folder, FROM, FROM)
    doc = json.load(open(at + "_2k.gltf"))
    blob = open(at + ".bin", "rb").read()

    def column(i):
        a = doc["accessors"][i]
        view = doc["bufferViews"][a["bufferView"]]
        kind, wide = {5126: "<f4", 5125: "<u4", 5123: "<u2"}[a["componentType"]], {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[a["type"]]
        return np.frombuffer(blob, kind, count=a["count"] * wide, offset=view.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(a["count"], wide)

    out = []
    for mesh in doc["meshes"]:
        part = mesh["primitives"][0]
        out.append((column(part["attributes"]["POSITION"]), column(part["attributes"]["TEXCOORD_0"]), column(part["indices"]).reshape(-1, 3)))
    return out


def take(folder):
    kept = {}
    for k, (p, uv, f) in enumerate(read(folder)):
        low, size = p.min(0), np.ptp(p, axis=0).max()
        kept.update({"box%d" % k: np.append(low, size), "p%d" % k: np.round((p - low) / size * 65535).astype("<u2"),
                     "uv%d" % k: np.round(np.clip(uv, 0, 1) * 65535).astype("<u2"), "f%d" % k: f.astype("<u2")})
    np.savez_compressed(os.path.join(SCAN, "rocks.npz"), **kept)
    at = lambda kind: os.path.join(folder, FROM, "textures", "%s_%s_2k.jpg" % (FROM, kind))
    jpg("rocks.jpg", opened(at("diff"), 2048, 2048), 3)
    jpg("rocks_n.jpg", opened(at("nor_gl"), 2048, 2048), 3)
    rough = opened(at("rough"), 1024, 1024)[..., :1]
    jpg("rocks_s.jpg", np.concatenate([np.ones_like(rough), rough, np.zeros_like(rough)], -1), 4)


def finer(P, UV, F):
    """Every triangle in four, its new corners on the skin its corners' normals round."""
    welded, same = np.unique(np.round(P, 5), axis=0, return_inverse=True)
    N = around(welded, same.reshape(-1)[F])[same.reshape(-1)]
    pairs = np.sort(np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]), 1)
    pairs, which = np.unique(pairs, axis=0, return_inverse=True)
    which = which.reshape(-1)
    a, b = pairs.T
    mid = 0.5 * (P[a] + P[b])
    on = lambda c: mid - N[c] * np.sum((mid - P[c]) * N[c], 1, keepdims=True)
    new = mid + 0.55 * (0.5 * (on(a) + on(b)) - mid)
    k = len(F)
    ab, bc, ca = (len(P) + which[i * k:(i + 1) * k] for i in range(3))
    faces = np.concatenate([np.stack(v, 1) for v in ((F[:, 0], ab, ca), (F[:, 1], bc, ab), (F[:, 2], ca, bc), (ab, bc, ca))])
    return np.concatenate([P, new]), np.concatenate([UV, 0.5 * (UV[a] + UV[b])]), faces


def make_rocks():
    kept = np.load(os.path.join(SCAN, "rocks.npz"))
    count = len(kept.files) // 4
    shapes = {}
    for k in range(count):
        box = kept["box%d" % k]
        P, UV, F = kept["p%d" % k] / 65535.0 * box[3], kept["uv%d" % k] / 65535.0, kept["f%d" % k].astype(np.int64)
        P = P - [np.ptp(P[:, 0]) / 2, 0, np.ptp(P[:, 2]) / 2]
        shapes[k, False] = P, UV, F
        shapes[k, True] = finer(P, UV, F)
    mesh = Mesh()
    for i, (which, x, y, z, size, turn, lean, close) in enumerate(PLACED):
        P, UV, F = shapes[which, close]
        a, b = math.radians(turn), math.radians(lean)
        R = np.array([[math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]]) @ np.array([[1, 0, 0], [0, math.cos(b), -math.sin(b)], [0, math.sin(b), math.cos(b)]])
        high = np.ptp(P[:, 1]) * size
        P = P * size @ R.T + np.array([x, y - 0.18 * high, z])
        welded, same = np.unique(np.round(P, 5), axis=0, return_inverse=True)
        same = same.reshape(-1)
        N = around(welded, same[F])
        # Bare where it is sharp: how far a place stands out of the skin round it.
        moss, lift = moss_on(welded, N, 0.05 + 0.03 * rolling(welded[:, 0] * 6, welded[:, 1] * 6, welded[:, 2] * 6, 1400 + i, octaves=2), 0.95, inside=0.0)
        welded = welded + lift * moss[:, None]
        N = around(welded, same[F])
        mesh.add("scan", welded[same], N[same], UV, (0.55, 0.55, 0.55), F, np.stack([np.full(len(P), (i * 0.377) % 1.0), moss[same]], 1))
    write_glb("rocks", mesh, {"scan": painted("rocks.jpg", "rocks_n.jpg", "rocks_s.jpg", other="weather.png")})
