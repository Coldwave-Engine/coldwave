"""Writes the art of stress/woods: four kilometres of land and what grows on it.

- land.png: 513 by 513 heights of 16-bit grey over 4096 metres (8 m a sample), rolling
  hills from 0 to 160 metres with two ridges; grass.png and rock.png, its two layers,
  64 by 64 colour pictures that tile.
- pine.gltf: a trunk and fourteen cones of needles, about 1,400 triangles, with
  pine.lod1.gltf (about 240) and pine.lod2.gltf (42) beside it.
- oak.gltf: a trunk and a crown of 160 cards cut out by leaves.png's alpha (a picture
  of leaves with holes between them, the cut-out foliage real trees are drawn with),
  with oak.lod1.gltf (56 cards) and oak.lod2.gltf (12 cards); a lower level's cards are
  larger, so the crown covers about as much of the picture.
- fern.gltf: six cut-out cards near the ground, the undergrowth, with one level.

A fixed generator of numbers and no clock: the same script writes the same bytes on one
machine (its sines are the machine's, so the files are kept). Run it from anywhere:
python3 make.py.
"""

import base64
import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


def png(name, width, height, depth, kind, rows):
    data = b"".join(b"\0" + row for row in rows)
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, depth, kind, 0, 0, 0))
    out += chunk(b"IDAT", zlib.compress(data, 9)) + chunk(b"IEND", b"")
    with open(os.path.join(HERE, name), "wb") as file:
        file.write(out)


class Numbers:
    """A fixed generator: the same numbers in every run."""

    def __init__(self, seed):
        self.state = seed

    def next(self):
        self.state = (self.state * 1103515245 + 12345) & 0x7FFFFFFF
        return self.state / 0x7FFFFFFF


SIDE, SIZE, HIGH = 513, 4096.0, 160.0


def land(x, z):
    """Metres at x, z from the middle: long swells, two ridges and small bumps."""
    swell = 40.0 * (1 + math.sin(x / 410.0) * math.cos(z / 530.0))
    ridge = 55.0 * math.exp(-((x - 600.0 + z * 0.3) / 260.0) ** 2) + 35.0 * math.exp(-((z + 900.0 - x * 0.2) / 200.0) ** 2)
    bumps = 4.0 * (1 + math.sin(x / 37.0 + z / 53.0)) + 3.0 * (1 + math.cos(x / 23.0 - z / 31.0))
    return min(HIGH, swell + ridge + bumps)


def heights():
    rows = []
    for j in range(SIDE):
        z = -SIZE / 2 + j * SIZE / (SIDE - 1)
        row = bytearray()
        for i in range(SIDE):
            x = -SIZE / 2 + i * SIZE / (SIDE - 1)
            row += struct.pack(">H", min(65535, round(land(x, z) / HIGH * 65535)))
        rows.append(bytes(row))
    png("land.png", SIDE, SIDE, 16, 0, rows)


def tile(name, base, spread, seed):
    """A 64 by 64 colour picture of `base` varied by `spread`, the same at opposite edges."""
    numbers = Numbers(seed)
    grid = [[numbers.next() for _ in range(16)] for _ in range(16)]
    rows = []
    for y in range(64):
        row = bytearray()
        for x in range(64):
            fx, fy = x / 4.0, y / 4.0
            x0, y0 = int(fx) % 16, int(fy) % 16
            x1, y1 = (x0 + 1) % 16, (y0 + 1) % 16
            tx, ty = fx - int(fx), fy - int(fy)
            value = (grid[y0][x0] * (1 - tx) + grid[y0][x1] * tx) * (1 - ty) + (grid[y1][x0] * (1 - tx) + grid[y1][x1] * tx) * ty
            row += bytes(max(0, min(255, round(c + (value - 0.5) * spread))) for c in base)
        rows.append(bytes(row))
    png(name, 64, 64, 8, 2, rows)


def leaves():
    """leaves.png: 64 by 64 leaves on nothing; alpha 255 on a leaf, 0 between them."""
    numbers = Numbers(977)
    blobs = [(numbers.next() * 64, numbers.next() * 64, 4.0 + numbers.next() * 5.0, numbers.next()) for _ in range(34)]
    rows = []
    for y in range(64):
        row = bytearray()
        for x in range(64):
            shade, covered = 0.0, False
            for bx, by, radius, tone in blobs:
                dx, dy = min(abs(x - bx), 64 - abs(x - bx)), min(abs(y - by), 64 - abs(y - by))
                if dx * dx + dy * dy * 2.2 < radius * radius:
                    covered, shade = True, tone
            green = 96 + round(shade * 70)
            row += bytes((38 + round(shade * 30), green, 30, 255 if covered else 0))
        rows.append(bytes(row))
    png("leaves.png", 64, 64, 8, 6, rows)


class Mesh:
    def __init__(self):
        self.positions, self.normals, self.uvs, self.indices = [], [], [], []

    def corner(self, position, normal, uv):
        self.positions.append(position)
        self.normals.append(normal)
        self.uvs.append(uv)
        return len(self.positions) - 1

    def cone(self, y0, y1, r0, r1, sides, cap):
        """A cone's side from radius r0 at y0 to r1 at y1, and its underside when `cap`."""
        slope = (r0 - r1) / (y1 - y0)
        length = math.sqrt(1 + slope * slope)
        first = len(self.positions)
        for k in range(sides + 1):
            a = 2 * math.pi * k / sides
            c, s = math.cos(a), math.sin(a)
            normal = (c / length, slope / length, s / length)
            self.corner((c * r0, y0, s * r0), normal, (k / sides, 1.0))
            self.corner((c * r1, y1, s * r1), normal, (k / sides, 0.0))
        for k in range(sides):
            a, b, c, d = first + 2 * k, first + 2 * k + 1, first + 2 * k + 2, first + 2 * k + 3
            self.indices += [a, b, c, c, b, d]
        if cap:
            middle = self.corner((0.0, y0, 0.0), (0.0, -1.0, 0.0), (0.5, 0.5))
            rim = len(self.positions)
            for k in range(sides + 1):
                a = 2 * math.pi * k / sides
                self.corner((math.cos(a) * r0, y0, math.sin(a) * r0), (0.0, -1.0, 0.0), (0.5 + 0.5 * math.cos(a), 0.5 + 0.5 * math.sin(a)))
            for k in range(sides):
                self.indices += [middle, rim + k, rim + k + 1]

    def card(self, middle, half, turn, lean):
        """A square card `half` each way round `middle`, turned about up and leaned."""
        ct, st, cl, sl = math.cos(turn), math.sin(turn), math.cos(lean), math.sin(lean)
        right = (ct, 0.0, st)
        up = (-st * sl, cl, ct * sl)
        normal = (-st * cl, -sl, ct * cl)
        first = len(self.positions)
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            place = tuple(middle[k] + half * (u * right[k] + v * up[k]) for k in range(3))
            self.corner(place, normal, ((u + 1) / 2, (1 - v) / 2))
        self.indices += [first, first + 1, first + 2, first, first + 2, first + 3]


def gltf(name, parts):
    """A glTF 2.0 file of `parts`: (mesh, material) each, the buffer inside it."""
    blob, views, accessors, primitives, materials, images, textures = b"", [], [], [], [], [], []
    for mesh, material in parts:
        n = len(mesh.positions)
        wide = n > 65535
        streams = [
            (b"".join(struct.pack("<3f", *p) for p in mesh.positions), 5126, n, "VEC3"),
            (b"".join(struct.pack("<3f", *p) for p in mesh.normals), 5126, n, "VEC3"),
            (b"".join(struct.pack("<2f", *p) for p in mesh.uvs), 5126, n, "VEC2"),
            (struct.pack("<%d%s" % (len(mesh.indices), "I" if wide else "H"), *mesh.indices), 5125 if wide else 5123, len(mesh.indices), "SCALAR"),
        ]
        first = len(accessors)
        for at, (data, kind, count, shape) in enumerate(streams):
            while len(blob) % 4:
                blob += b"\0"
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
            accessor = {"bufferView": len(views) - 1, "componentType": kind, "count": count, "type": shape}
            if at == 0:
                accessor["min"] = [min(p[k] for p in mesh.positions) for k in range(3)]
                accessor["max"] = [max(p[k] for p in mesh.positions) for k in range(3)]
            accessors.append(accessor)
            blob += data
        primitives.append({"attributes": {"POSITION": first, "NORMAL": first + 1, "TEXCOORD_0": first + 2}, "indices": first + 3, "material": len(materials)})
        colour, picture = material
        made = {"name": "m%d" % len(materials), "pbrMetallicRoughness": {"baseColorFactor": [*colour, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.9}}
        if picture:
            images.append({"uri": picture})
            textures.append({"source": len(images) - 1})
            made["pbrMetallicRoughness"]["baseColorTexture"] = {"index": len(textures) - 1}
            made["alphaMode"], made["alphaCutoff"], made["doubleSided"] = "MASK", 0.5, True
        materials.append(made)
    while len(blob) % 4:
        blob += b"\0"
    document = {
        "asset": {"version": "2.0", "generator": "stress/woods/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"name": name.split(".")[0], "mesh": 0}],
        "meshes": [{"name": name.split(".")[0], "primitives": primitives}],
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
    }
    if images:
        document["images"], document["textures"] = images, textures
    with open(os.path.join(HERE, name), "w") as out:
        out.write(json.dumps(document) + "\n")


BARK, NEEDLES = (0.36, 0.25, 0.16), (0.13, 0.33, 0.17)


def pine(name, cones, sides, cap):
    """A pine 12 metres tall: a trunk and `cones` cones of needles of `sides` sides."""
    trunk, needles = Mesh(), Mesh()
    trunk.cone(0.0, 4.0, 0.32, 0.22, max(5, sides // 2), False)
    for k in range(cones):
        low = 2.2 + (12.0 - 2.2) * k / (cones + 1)
        tall = (12.0 - 2.2) * 2.4 / (cones + 1)
        needles.cone(low, min(12.0, low + tall), 2.6 * (1 - k / (cones + 0.5)) + 0.25, 0.05, sides, cap)
    gltf(name, [(trunk, (BARK, None)), (needles, (NEEDLES, None))])


def oak(name, cards, half, sides):
    """An oak 9 metres tall: a trunk and a round crown of `cards` cut-out cards."""
    numbers = Numbers(4421)
    trunk, crown = Mesh(), Mesh()
    trunk.cone(0.0, 5.0, 0.4, 0.26, sides, False)
    for _ in range(cards):
        # A place in a ball of 3.2 metres round a point 6.2 metres up, by + - * / and a root.
        while True:
            x, y, z = (numbers.next() * 2 - 1 for _ in range(3))
            if x * x + y * y + z * z <= 1:
                break
        crown.card((x * 3.2, 6.2 + y * 2.6, z * 3.2), half, numbers.next() * 2 * math.pi, (numbers.next() - 0.5) * 1.6)
    gltf(name, [(trunk, (BARK, None)), (crown, ((1.0, 1.0, 1.0), "leaves.png"))])


def fern(name):
    numbers = Numbers(81)
    cards = Mesh()
    for k in range(6):
        cards.card((numbers.next() * 0.3 - 0.15, 0.35, numbers.next() * 0.3 - 0.15), 0.45, k * math.pi / 6, (numbers.next() - 0.5) * 0.8)
    gltf(name, [(cards, ((0.8, 1.0, 0.7), "leaves.png"))])


heights()
tile("grass.png", (74, 104, 48), 46, 11)
tile("rock.png", (112, 108, 100), 60, 29)
leaves()
pine("pine.gltf", 14, 48, True)
pine("pine.lod1.gltf", 7, 16, True)
pine("pine.lod2.gltf", 3, 6, False)
oak("oak.gltf", 160, 0.9, 24)
oak("oak.lod1.gltf", 56, 1.5, 10)
oak("oak.lod2.gltf", 12, 3.0, 5)
fern("fern.gltf")
