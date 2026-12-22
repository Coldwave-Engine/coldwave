#!/usr/bin/env python3
"""Writes the set's dead trees, art/set/snag_a.glb to snag_d.glb: a trunk that leans and
flares at its roots, arms off it, branches off those and twigs off those, each thinner than
the last, some broken off. The same seed gives the same tree. Run it with numpy:

    python3 trees.py            the four trees
    python3 trees.py --look P   and their outlines, side by side, as the picture P.pgm
"""
import json
import math
import random
import struct
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
BARK = (0.070, 0.061, 0.052)  # linear


def unit(v):
    return v / max(np.linalg.norm(v), 1e-9)


def leaning(d, angle, round_):
    """`d` turned by `angle` toward one side, `round_` radians about it."""
    side = unit(np.cross(d, [0.0, 0.0, 1.0] if abs(d[2]) < 0.9 else [1.0, 0.0, 0.0]))
    other = np.cross(d, side)
    return unit(d * math.cos(angle) + (side * math.cos(round_) + other * math.sin(round_)) * math.sin(angle))


class Tree:
    def __init__(self, seed, height, arms, lean):
        self.r = random.Random(seed)
        self.limbs = []  # (points, radii, sides)
        self.trunk(height, arms, lean)

    def limb(self, start, way, long, thick, thin, step, wander, lift):
        """A crooked limb: its points and how thick it is at each."""
        n = max(4, round(long / step))
        points, radii, d = [np.array(start, float)], [thick], unit(np.array(way, float))
        kink = self.r.uniform(0.3, 0.7)
        for k in range(1, n + 1):
            t = k / n
            d = leaning(d, abs(self.r.gauss(0, wander)) * (2.2 if abs(t - kink) < 0.5 / n else 1), self.r.uniform(0, math.tau))
            d = unit(d + np.array([0, lift * long / n, 0]))
            points.append(points[-1] + d * long / n)
            radii.append(thin + (thick - thin) * (1 - t) ** 0.85)
        return points, radii

    def trunk(self, height, arms, lean):
        r = self.r
        points, radii = self.limb([0, -0.35, 0], [math.sin(lean), 1, 0.05], height, 0.112 * height / 5, 0.012, 0.2, 0.10, 0.16)
        for k, p in enumerate(points):  # it flares where it goes into the ground
            radii[k] *= 1 + 0.38 * math.exp(-max(p[1], 0) / 0.3)
        self.limbs.append((points, radii, 16))
        turn = r.uniform(0, math.tau)
        for a in range(5):  # its roots
            turn += math.tau / 5 + r.uniform(-0.3, 0.3)
            way = np.array([math.cos(turn), 0, math.sin(turn)])
            far = r.uniform(0.34, 0.6)
            self.limbs.append(([points[0] + [0, r.uniform(0.6, 0.85), 0], way * 0.13 + [0, 0.16, 0], way * far * 0.6 + [0, 0.04, 0], way * far + [0, -0.12, 0]],
                               [0.05, 0.075, 0.05, 0.02], 10))
        for a in range(arms):
            at = 0.36 + 0.52 * (a + r.uniform(-0.25, 0.25)) / arms
            turn += 2.4 + r.uniform(-0.6, 0.6)
            self.off(points, radii, at, turn, height * (0.62 - 0.42 * at) * r.uniform(0.7, 1.25), 1)
        for a in range(3):  # its crown
            self.off(points, radii, 0.80 + 0.06 * a, turn + 2.1 * a, height * 0.19 * r.uniform(0.8, 1.3), 2)

    def off(self, points, radii, at, turn, long, level):
        """A limb off another, `at` of the way along it."""
        r = self.r
        k = min(len(points) - 2, max(1, int(at * (len(points) - 1))))
        along = unit(points[k + 1] - points[k])
        way = leaning(along, r.uniform(0.75, 1.2) if level == 1 else r.uniform(0.5, 0.95), turn)
        thick = min(radii[k] * (0.66 if level == 1 else 0.7), 0.022 * long + 0.005)
        broken = level == 1 and r.random() < 0.25
        if broken:
            long *= 0.45
        thin = min(thick, thick * 0.5 if broken else {1: 0.008, 2: 0.005, 3: 0.0035, 4: 0.003}[level])
        p, q = self.limb(points[k], way, long, thick, thin, {1: 0.13, 2: 0.10, 3: 0.075, 4: 0.06}[level], {1: 0.2, 2: 0.2, 3: 0.17, 4: 0.15}[level], {1: 0.5, 2: 0.4, 3: 0.3, 4: 0.2}[level])
        if broken:  # to a splinter
            p.append(p[-1] + unit(p[-1] - p[-2]) * q[-1] * 5)
            q.append(0.003)
        self.limbs.append((p, q, {1: 10, 2: 7, 3: 5, 4: 4}[level]))
        if level == 4 or broken or long < 0.16:
            return
        many = {1: 5, 2: 3, 3: 2}[level]
        turn = r.uniform(0, math.tau)
        for a in range(many):
            where = 0.28 + 0.68 * (a + r.uniform(0.1, 0.9)) / many
            turn += 2.4 + r.uniform(-0.6, 0.6)
            if r.random() < 0.86:
                self.off(p, q, where, turn, long * (0.68 - 0.30 * where) * r.uniform(0.7, 1.3), level + 1)

    def mesh(self):
        places, normals, corners = [], [], []
        for points, radii, sides in self.limbs:
            first = len(places)
            side = unit(np.cross(points[1] - points[0], [0.31, 0.0, 0.95]))
            for k, p in enumerate(points):
                d = unit(points[min(k + 1, len(points) - 1)] - points[max(k - 1, 0)])
                side = unit(side - d * np.dot(side, d))
                other = np.cross(d, side)
                for s in range(sides):
                    a = math.tau * s / sides
                    out = side * math.cos(a) + other * math.sin(a)
                    ridge = 1 + (0.10 * math.sin(3 * a + k * 0.21) + 0.06 * math.sin(5 * a - k * 0.37) if sides > 8 else 0)
                    places.append(p + out * radii[k] * ridge)
                    normals.append(out)
            places.append(points[-1] + unit(points[-1] - points[-2]) * radii[-1])
            normals.append(unit(points[-1] - points[-2]))
            for k in range(len(points) - 1):
                for s in range(sides):
                    a, b = first + k * sides + s, first + k * sides + (s + 1) % sides
                    corners += [a, b, a + sides, b, b + sides, a + sides]
            last = first + (len(points) - 1) * sides
            for s in range(sides):
                corners += [last + s, last + (s + 1) % sides, len(places) - 1]
        return np.array(places, "<f4"), np.array(normals, "<f4"), np.array(corners, "<u4")


def glb(path, tree):
    places, normals, corners = tree.mesh()
    blob = places.tobytes() + normals.tobytes() + corners.tobytes()
    a, b = places.nbytes, places.nbytes + normals.nbytes
    head = {
        "asset": {"version": "2.0", "generator": "trees.py"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": path.stem}],
        "materials": [{"name": "bark", "pbrMetallicRoughness": {"baseColorFactor": [*BARK, 1], "metallicFactor": 0, "roughnessFactor": 0.95}}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": a, "target": 34962},
                        {"buffer": 0, "byteOffset": a, "byteLength": b - a, "target": 34962},
                        {"buffer": 0, "byteOffset": b, "byteLength": corners.nbytes, "target": 34963}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": len(places), "type": "VEC3",
                       "min": places.min(0).tolist(), "max": places.max(0).tolist()},
                      {"bufferView": 1, "componentType": 5126, "count": len(normals), "type": "VEC3"},
                      {"bufferView": 2, "componentType": 5125, "count": len(corners), "type": "SCALAR"}],
    }
    words = json.dumps(head, separators=(",", ":")).encode()
    words += b" " * (-len(words) % 4)
    blob += b"\0" * (-len(blob) % 4)
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, 28 + len(words) + len(blob))
                     + struct.pack("<II", len(words), 0x4E4F534A) + words + struct.pack("<II", len(blob), 0x004E4942) + blob)
    print(f"{path.name}: {len(tree.limbs)} limbs, {len(corners) // 3:,} triangles, {places[:, 1].max():.1f} m, {path.stat().st_size // 1024} KB")


def outline(trees, path, scale=130):
    """The trees as black shapes on grey, one beside another, seen from the front."""
    wide, high = 5.2, 6.0
    w, h = int(wide * scale), int(high * scale)
    page = np.full((h, w * len(trees)), 190, np.uint8)
    for i, tree in enumerate(trees):
        for points, radii, _ in tree.limbs:
            for k in range(len(points) - 1):
                n = max(2, int(np.linalg.norm(points[k + 1] - points[k]) * scale * 1.5))
                for t in np.linspace(0, 1, n):
                    p, r = points[k] + (points[k + 1] - points[k]) * t, radii[k] + (radii[k + 1] - radii[k]) * t
                    x, y, q = i * w + (p[0] + wide / 2) * scale, h - (p[1] + 0.3) * scale, max(r * scale, 0.5)
                    x0, x1, y0, y1 = int(x - q), int(x + q) + 1, int(y - q), int(y + q) + 1
                    page[max(y0, 0):max(y1, 0), max(x0, 0):max(x1, 0)] = 60
    path.write_bytes(b"P5 %d %d 255\n" % (page.shape[1], page.shape[0]) + page.tobytes())


TREES = {"snag_a": Tree(1, 5.0, 6, -0.07), "snag_b": Tree(7, 5.0, 6, -0.07), "snag_c": Tree(9, 5.0, 5, -0.07), "snag_d": Tree(3, 5.0, 5, -0.07)}

if __name__ == "__main__":
    for name, tree in TREES.items():
        glb(HERE / "art/set" / f"{name}.glb", tree)
    if "--look" in sys.argv:
        outline(list(TREES.values()), Path(sys.argv[sys.argv.index("--look") + 1]))
