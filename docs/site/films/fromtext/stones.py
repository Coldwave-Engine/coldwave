#!/usr/bin/env python3
"""Writes the set's stones, art/set/stone_a.glb to stone_g.glb: each begins as a block with
many faces, its edges worn round, and is given the unevenness of rock at five sizes, from
lumps to grain, with its cracks a little darker. A third of it lies in the ground, which is
at y 0. The same seed gives the same stone. stone.wgsl gives them their colour. Run it with
numpy:

    python3 stones.py
"""
import json
import struct
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent


def ball(n):
    """A cube's six faces of n by n cells blown up to a ball, closed: directions, corners."""
    t = np.tan(np.linspace(-np.pi / 4, np.pi / 4, n + 1))
    u, v = np.meshgrid(t, t, indexing="ij")
    one = np.ones_like(u)
    faces = [(one, u, v), (-one, v, u), (v, one, u), (u, -one, v), (u, v, one), (v, u, -one)]
    points = np.concatenate([np.stack(f, 2).reshape(-1, 3) for f in faces])
    points /= np.linalg.norm(points, axis=1, keepdims=True)
    i, j = np.meshgrid(np.arange(n), np.arange(n), indexing="ij")
    a = (i * (n + 1) + j).ravel()
    one_face = np.concatenate([np.stack([a, a + n + 1, a + 1], 1), np.stack([a + 1, a + n + 1, a + n + 2], 1)])
    corners = np.concatenate([one_face + k * (n + 1) ** 2 for k in range(6)])
    _, first, of = np.unique(np.round(points * 1e6).astype(np.int64), axis=0, return_index=True, return_inverse=True)
    return points[first], of.ravel()[corners]


def noise(at, seed):
    """Smooth noise of about -1 to 1 at each place, a cell a unit."""
    i = np.floor(at).astype(np.int64)
    f = at - i
    u = f * f * f * (f * (f * 6 - 15) + 10)
    out = 0
    for corner in range(8):
        d = np.array([corner & 1, corner >> 1 & 1, corner >> 2 & 1])
        h = (i + d) @ np.array([374761393, 668265263, 2147483647]) + seed * 1274126177
        h = (h ^ (h >> 13)) * 1103515245 & 0xFFFFFFFF
        g = np.stack([((h >> s) & 255) / 127.5 - 1 for s in (3, 11, 19)], 1)
        out = out + np.prod(np.where(d, u, 1 - u), 1) * np.sum(g * (f - d), 1)
    return out * 1.5


def cracked(at, seed):
    """Noise with narrow valleys, as frost leaves in stone."""
    return 0.5 - 1.7 * np.abs(noise(at, seed)) ** 0.8


def stone(seed, size, cells, faces, wear, beds, sunk=0.36):
    """`size` in metres (x, y, z); `faces` it began with; `wear` how round its edges are
    (small: rounder); `beds` how much its layers show; `sunk` the share of it in the ground."""
    r = np.random.default_rng(seed)
    way, corners = ball(cells)
    k = np.arange(faces) + 0.5
    high = 1 - 2 * k / faces
    turn = np.pi * (1 + 5 ** 0.5) * k + r.uniform(0, 6)
    flat = np.stack([np.sqrt(1 - high ** 2) * np.cos(turn), high, np.sqrt(1 - high ** 2) * np.sin(turn)], 1) + r.normal(0, 0.24, (faces, 3))
    flat /= np.linalg.norm(flat, axis=1, keepdims=True)
    off = r.uniform(0.70, 1.0, faces)
    far = (np.maximum(way @ flat.T / off, 0) ** wear).sum(1) ** (-1 / wear)
    size = np.array(size, float)
    points = way * far[:, None]
    points = points / np.ptp(points, axis=0) * size
    long = size.max()
    at = points / long
    bend = np.stack([noise(at * 2.1 + 9 * c, seed + 90 + c) for c in range(3)], 1) * 0.10
    at = at + bend
    lift = 0.050 * noise(at / 0.42, seed + 1)
    lift += 0.030 * cracked(at / 0.27, seed + 2)
    lift += beds * cracked(at * np.array([2.0, 13.0, 2.0]) + 4, seed + 3)
    fine = 0.0135 * cracked(at / 0.115, seed + 4) + 0.0062 * noise(at / 0.05, seed + 5) + 0.0030 * noise(at / 0.022, seed + 6)
    points = points + way * ((lift + fine) * long)[:, None]
    points[:, 1] -= points[:, 1].min() + sunk * np.ptp(points[:, 1])
    flat_way = np.cross(points[corners[:, 1]] - points[corners[:, 0]], points[corners[:, 2]] - points[corners[:, 0]])
    ways = np.stack([sum(np.bincount(corners[:, c], flat_way[:, axis], len(points)) for c in range(3)) for axis in range(3)], 1)
    ways /= np.linalg.norm(ways, axis=1, keepdims=True)
    shade = np.clip(0.80 + 9.0 * fine + 1.6 * lift, 0.42, 1.0)
    seen = points[corners][:, :, 1].max(1) > -0.12 * size[1]  # nothing deep in the ground
    kept, corners = np.unique(corners[seen], return_inverse=True)
    return points[kept].astype("<f4"), ways[kept].astype("<f4"), corners.reshape(-1, 3), shade[kept]


def glb(path, points, ways, corners, shade):
    colours = np.round(np.stack([shade, shade, shade, np.ones_like(shade)], 1) * 255).astype("u1")
    parts = [points.tobytes(), ways.tobytes(), colours.tobytes(), corners.ravel().astype("<u4").tobytes()]
    blob, views = b"", []
    for data in parts:
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob += data + b"\0" * (-len(data) % 4)
    head = {
        "asset": {"version": "2.0", "generator": "stones.py"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
        "materials": [{"name": "stone", "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "metallicFactor": 0, "roughnessFactor": 0.85}}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "COLOR_0": 2}, "indices": 3, "material": 0}]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": len(points), "type": "VEC3", "min": points.min(0).tolist(), "max": points.max(0).tolist()},
                      {"bufferView": 1, "componentType": 5126, "count": len(points), "type": "VEC3"},
                      {"bufferView": 2, "componentType": 5121, "normalized": True, "count": len(points), "type": "VEC4"},
                      {"bufferView": 3, "componentType": 5125, "count": corners.size, "type": "SCALAR"}],
        "bufferViews": views, "buffers": [{"byteLength": len(blob)}],
    }
    words = json.dumps(head, separators=(",", ":")).encode()
    words += b" " * (-len(words) % 4)
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(words) + len(blob)) + struct.pack("<II", len(words), 0x4E4F534A) + words + struct.pack("<II", len(blob), 0x004E4942) + blob)
    print(f"{path.name}: {len(corners):,} triangles, {np.round(np.ptp(points, axis=0), 2).tolist()} m, {path.stat().st_size // 1024} KB")


STONES = {
    "stone_a": (3, (0.56, 0.24, 0.40), 46, 13, 11, 0.004),   # three to drive over
    "stone_b": (8, (0.48, 0.21, 0.44), 46, 11, 10, 0.008),
    "stone_c": (46, (0.58, 0.23, 0.42), 46, 12, 10, 0.006),
    "stone_d": (101, (3.6, 2.7, 2.6), 60, 10, 22, 0.014),    # four to stand in the mist
    "stone_e": (102, (3.6, 2.7, 2.6), 60, 11, 22, 0.014),
    "stone_f": (108, (3.6, 2.7, 2.6), 60, 9, 22, 0.014),
    "stone_g": (109, (3.6, 2.7, 2.6), 60, 10, 22, 0.014),
}

if __name__ == "__main__":
    for name, how in STONES.items():
        glb(HERE / "art/set" / f"{name}.glb", *stone(*how))
