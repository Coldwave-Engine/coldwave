"""Writes the glade fixture's models and pictures, all made here from sums and a seeded
hash, so the same script writes the same bytes:

  ground.gltf   24 m of land with a bowl for the pond
  bush.gltf     leaf cards round a middle (leaves.png, masked, double sided), each card's
                rank and brightness in TEXCOORD_1
  rock.gltf     a lumpy ball whose own uvs smear (stone.png, stone_n.png)
  water.gltf    the pond's sheet (see-through; ripples.png as its normal picture)
  banner.gltf   a cloth of 6 by 10 squares hanging from its top edge (stripes.png)
  fall.gltf     a waterfall's sheet (streaks.png, see-through, double sided)
  cards.gltf, crown.gltf  the bush's cards with their own normals and a finer picture
                (inside cards.gltf, and crown.png: the same pixels), crown's material
                with `"extras": {"coverage": true}`; woods.toml draws a row of each
  bushes.places where the scatter's bushes stand

Run it from anywhere: python3 make.py
"""

import base64
import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def rnd(*key):
    """A number from 0 to 1 that belongs to `key`: whole numbers hashed."""
    h = 2166136261
    for k in key:
        h = ((h ^ (k & 0xFFFFFFFF)) * 16777619) & 0xFFFFFFFF
    h ^= h >> 15
    h = (h * 0x2C1B3C6D) & 0xFFFFFFFF
    h ^= h >> 12
    h = (h * 0x297A2D39) & 0xFFFFFFFF
    h ^= h >> 15
    return h / 4294967296.0


def noise(x, y, seed, wrap):
    """Value noise that repeats every `wrap` cells."""
    xi, yi = math.floor(x), math.floor(y)
    fx, fy = x - xi, y - yi
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    at = lambda i, j: rnd(i % wrap, j % wrap, seed)
    top = at(xi, yi) * (1 - fx) + at(xi + 1, yi) * fx
    low = at(xi, yi + 1) * (1 - fx) + at(xi + 1, yi + 1) * fx
    return top * (1 - fy) + low * fy


def cloudy(x, y, seed, wrap):
    return (noise(x, y, seed, wrap) * 4 + noise(x * 2, y * 2, seed + 1, wrap * 2) * 2 + noise(x * 4, y * 4, seed + 2, wrap * 4)) / 7


def png(width, height, pixel):
    rows = [[c for x in range(width) for c in pixel(x, y)] for y in range(height)]
    raw = b"".join(b"\x00" + bytes(row) for row in rows)

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def byte(value):
    return max(0, min(255, int(round(value * 255))))


def leaves(x, y):
    # Five leaves, each an ellipse along its own stalk; alpha falls off over its edge.
    u, v = (x + 0.5) / 64, (y + 0.5) / 64
    best, shade = 0.0, 0.0
    for leaf in range(5):
        cx, cy = 0.2 + 0.6 * rnd(leaf, 1), 0.2 + 0.6 * rnd(leaf, 2)
        turn = rnd(leaf, 3) * math.pi
        dx, dy = u - cx, v - cy
        along = dx * math.cos(turn) + dy * math.sin(turn)
        across = -dx * math.sin(turn) + dy * math.cos(turn)
        inside = 1 - (along / 0.26) ** 2 - (across / 0.11) ** 2
        if inside > best:
            best, shade = inside, 0.75 + 0.25 * (1 - abs(across) / 0.11)
    alpha = max(0.0, min(1.0, best * 4))
    return (byte(0.30 * shade), byte(0.52 * shade), byte(0.16 * shade), byte(alpha))


def stone(x, y):
    grain = cloudy(x / 8, y / 8, 11, 8)
    crack = 1 - max(0.0, 1 - abs(noise(x / 16, y / 16, 15, 4) - 0.5) * 14) * 0.5
    grey = (0.35 + 0.4 * grain) * crack
    return (byte(grey * 1.02), byte(grey), byte(grey * 0.94), 255)


def bumps(height):
    """A normal picture of a height that repeats every 64 pixels."""

    def pixel(x, y):
        dx = height((x + 1) % 64, y) - height((x - 1) % 64, y)
        dy = height(x, (y + 1) % 64) - height(x, (y - 1) % 64)
        nx, ny, nz = -dx, -dy, 1.0
        long = math.sqrt(nx * nx + ny * ny + nz * nz)
        return (byte(nx / long * 0.5 + 0.5), byte(ny / long * 0.5 + 0.5), byte(nz / long * 0.5 + 0.5), 255)

    return pixel


def stone_height(x, y):
    return cloudy(x / 8, y / 8, 11, 8) * 3.0


def ripple_height(x, y):
    two = math.pi * 2 / 64
    return (math.sin(x * two * 3 + math.sin(y * two * 2)) + math.sin(y * two * 5 + x * two * 2) * 0.6) * 0.8


def stripes(x, y):
    red = (x // 8) % 2 == 0
    worn = 0.85 + 0.15 * noise(x / 4, y / 4, 21, 16)
    return (byte((0.72 if red else 0.85) * worn), byte((0.16 if red else 0.80) * worn), byte((0.14 if red else 0.62) * worn), 255)


def streaks(x, y):
    # Long streaks down the picture: red how white the water is, alpha how much of it there is.
    column = noise(x / 3, 0, 31, 21)
    run = noise(x / 3, y / 20, 33, 21)
    white = max(0.0, min(1.0, column * 0.6 + run * 0.8 - 0.3))
    return (byte(white), byte(white), byte(white), byte(0.55 + 0.45 * column))


class Model:
    def __init__(self):
        self.blob = b""
        self.views = []
        self.accessors = []

    def add(self, values, kind, target=34962):
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[kind]
        flat = [n for value in values for n in (value if width > 1 else [value])]
        if target == 34963:
            body, component = struct.pack("<%dI" % len(flat), *flat), 5125
        else:
            body, component = struct.pack("<%df" % len(flat), *flat), 5126
        self.views.append({"buffer": 0, "byteOffset": len(self.blob), "byteLength": len(body), "target": target})
        self.blob += body
        accessor = {"bufferView": len(self.views) - 1, "componentType": component, "count": len(values), "type": kind}
        if kind == "VEC3" and target == 34962:
            accessor["min"] = [min(v[k] for v in values) for k in range(3)]
            accessor["max"] = [max(v[k] for v in values) for k in range(3)]
        self.accessors.append(accessor)
        return len(self.accessors) - 1

    def write(self, name, attributes, indices, material, pictures):
        primitive = {"attributes": {key: self.add(values, kind) for key, (values, kind) in attributes.items()}}
        primitive["indices"] = self.add(indices, "SCALAR", 34963)
        primitive["material"] = 0
        root = {
            "asset": {"version": "2.0", "generator": "fixtures/glade/art/make.py"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"mesh": 0, "name": name}],
            "meshes": [{"name": name, "primitives": [primitive]}],
            "materials": [material],
            "buffers": [{"byteLength": len(self.blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(self.blob).decode()}],
            "bufferViews": self.views,
            "accessors": self.accessors,
        }
        if pictures:
            root["images"] = [{"uri": picture} for picture in pictures]
            root["samplers"] = [{"wrapS": 10497, "wrapT": 10497, "magFilter": 9729, "minFilter": 9987}]
            root["textures"] = [{"source": at, "sampler": 0} for at in range(len(pictures))]
        with open(os.path.join(HERE, name + ".gltf"), "w") as out:
            json.dump(root, out, separators=(",", ":"))
            out.write("\n")


def unit(v):
    long = math.sqrt(sum(n * n for n in v)) or 1.0
    return [n / long for n in v]


def bowl(x, z):
    """The land's height: flat, with a bowl two metres round (5, 2) for the pond."""
    far = math.hypot(x - 5, z - 2)
    dip = max(0.0, 1 - far / 4.2)
    return -1.3 * dip * dip * (3 - 2 * dip) + 0.08 * (noise(x / 3 + 40, z / 3 + 40, 41, 64) - 0.5)


def ground():
    side, cells = 24.0, 32
    at = lambda i: -side / 2 + side * i / cells
    positions, normals, uvs, indices = [], [], [], []
    for j in range(cells + 1):
        for i in range(cells + 1):
            x, z = at(i), at(j)
            positions.append([x, bowl(x, z), z])
            slope = [bowl(x - 0.2, z) - bowl(x + 0.2, z), 0.4, bowl(x, z - 0.2) - bowl(x, z + 0.2)]
            normals.append(unit(slope))
            uvs.append([i / 4, j / 4])
    for j in range(cells):
        for i in range(cells):
            a = j * (cells + 1) + i
            indices += [a, a + cells + 1, a + 1, a + 1, a + cells + 1, a + cells + 2]
    material = {"name": "land", "pbrMetallicRoughness": {"baseColorFactor": [0.36, 0.42, 0.22, 1], "metallicFactor": 0, "roughnessFactor": 0.95}}
    Model().write("ground", {"POSITION": (positions, "VEC3"), "NORMAL": (normals, "VEC3"), "TEXCOORD_0": (uvs, "VEC2")}, indices, material, [])


def foliage(x, y):
    # Forty small leaves over 256 by 256, most of the picture cut away: what thins as it is
    # averaged into its smaller levels.
    u, v = (x + 0.5) / 256, (y + 0.5) / 256
    best, shade = 0.0, 0.0
    for leaf in range(40):
        cx, cy = 0.08 + 0.84 * rnd(leaf, 81), 0.08 + 0.84 * rnd(leaf, 82)
        turn = rnd(leaf, 83) * math.pi
        dx, dy = u - cx, v - cy
        along = dx * math.cos(turn) + dy * math.sin(turn)
        across = -dx * math.sin(turn) + dy * math.cos(turn)
        inside = 1 - (along / 0.085) ** 2 - (across / 0.036) ** 2
        if inside > best:
            best, shade = inside, 0.7 + 0.3 * (1 - abs(across) / 0.036) + 0.2 * (rnd(leaf, 84) - 0.5)
    alpha = max(0.0, min(1.0, best * 4))
    return (byte(0.30 * shade), byte(0.52 * shade), byte(0.16 * shade), byte(alpha))


def bush(name="bush", picture="leaves.png", lean=0.8, extras=None):
    """Leaf cards round a middle. `lean`: how far each corner's normal leans from its card's
    own to the way out of the middle (0: the cards' own, for a material that bends them);
    `extras`: the material's own (`{"coverage": True}`: its picture's levels keep its cover)."""
    positions, normals, uvs, paint, indices = [], [], [], [], []
    cards = 22
    for card in range(cards):
        # Each card stands off the middle, facing mostly outward, tipped its own way.
        yaw = rnd(card, 51) * math.pi * 2
        lift = 0.35 + 0.9 * rnd(card, 52)
        out = 0.25 + 0.45 * rnd(card, 53)
        middle = [math.cos(yaw) * out, lift, math.sin(yaw) * out]
        facing = unit([math.cos(yaw), 0.5 * (rnd(card, 54) - 0.3), math.sin(yaw)])
        side = unit([-facing[2], 0.0, facing[0]])
        up = unit([facing[1] * facing[0] * -1, 1.0 - facing[1] * facing[1], facing[1] * facing[2] * -1])
        half = 0.32 + 0.18 * rnd(card, 55)
        bright = 0.55 + 0.45 * lift / 1.25
        first = len(positions)
        for (sx, sy, u, v) in [(-1, -1, 0, 1), (1, -1, 1, 1), (1, 1, 1, 0), (-1, 1, 0, 0)]:
            positions.append([middle[k] + side[k] * half * sx + up[k] * half * sy for k in range(3)])
            # Lit as a ball of leaves is: the normal leans from the card's own to the way out.
            normals.append(unit([facing[k] * 0.6 + (positions[-1][k] - [0, 0.8, 0][k]) * lean for k in range(3)]))
            uvs.append([u, v])
            paint.append([card / cards, bright])
        indices += [first, first + 1, first + 2, first, first + 2, first + 3]
    material = {
        "name": "leaves",
        "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.7},
        "alphaMode": "MASK",
        "alphaCutoff": 0.5,
        "doubleSided": True,
    }
    if extras:
        material["extras"] = extras
    attributes = {"POSITION": (positions, "VEC3"), "NORMAL": (normals, "VEC3"), "TEXCOORD_0": (uvs, "VEC2"), "TEXCOORD_1": (paint, "VEC2")}
    Model().write(name, attributes, indices, material, [picture])


def rock():
    rings, spokes = 12, 18
    positions, normals, uvs, indices = [], [], [], []
    lump = lambda d: 1.0 + 0.28 * (cloudy(d[0] * 2 + 9, d[1] * 2 + d[2] * 2 + 9, 61, 64) - 0.5) * 2
    for ring in range(rings + 1):
        polar = math.pi * ring / rings
        for spoke in range(spokes + 1):
            turn = math.pi * 2 * spoke / spokes
            d = [math.sin(polar) * math.cos(turn), math.cos(polar), math.sin(polar) * math.sin(turn)]
            if spoke == spokes:
                d = [math.sin(polar), math.cos(polar), 0.0]
            r = lump(d)
            positions.append([d[0] * r * 1.5, d[1] * r * 1.1, d[2] * r * 1.3])
            normals.append(unit([d[0] / 1.5, d[1] / 1.1, d[2] / 1.3]))
            # Its own uvs wrap once round and once up: stretched wide, pinched at the poles.
            uvs.append([spoke / spokes, ring / rings])
    for ring in range(rings):
        for spoke in range(spokes):
            a = ring * (spokes + 1) + spoke
            indices += [a, a + 1, a + spokes + 1, a + 1, a + spokes + 2, a + spokes + 1]
    material = {
        "name": "stone",
        "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.85},
        "normalTexture": {"index": 1},
    }
    Model().write("rock", {"POSITION": (positions, "VEC3"), "NORMAL": (normals, "VEC3"), "TEXCOORD_0": (uvs, "VEC2")}, indices, material, ["stone.png", "stone_n.png"])


def sheet(name, corners, squares, material, pictures):
    """A sheet between four corners (top left, top right, bottom right, bottom left), u across, v down."""
    across, down = squares
    positions, normals, uvs, indices = [], [], [], []
    tl, tr, br, bl = corners
    edge1 = [tr[k] - tl[k] for k in range(3)]
    edge2 = [bl[k] - tl[k] for k in range(3)]
    normal = unit([edge2[1] * edge1[2] - edge2[2] * edge1[1], edge2[2] * edge1[0] - edge2[0] * edge1[2], edge2[0] * edge1[1] - edge2[1] * edge1[0]])
    for j in range(down + 1):
        for i in range(across + 1):
            u, v = i / across, j / down
            top = [tl[k] + (tr[k] - tl[k]) * u for k in range(3)]
            low = [bl[k] + (br[k] - bl[k]) * u for k in range(3)]
            positions.append([top[k] + (low[k] - top[k]) * v for k in range(3)])
            normals.append(normal)
            uvs.append([u, v])
    for j in range(down):
        for i in range(across):
            a = j * (across + 1) + i
            indices += [a, a + across + 1, a + 1, a + 1, a + across + 1, a + across + 2]
    Model().write(name, {"POSITION": (positions, "VEC3"), "NORMAL": (normals, "VEC3"), "TEXCOORD_0": (uvs, "VEC2")}, indices, material, pictures)


def main():
    pictures = {
        "leaves.png": (64, 64, leaves),
        "stone.png": (64, 64, stone),
        "stone_n.png": (64, 64, bumps(stone_height)),
        "ripples.png": (64, 64, bumps(ripple_height)),
        "stripes.png": (64, 64, stripes),
        "streaks.png": (64, 64, streaks),
        # cards.gltf holds the same pixels inside it.
        "crown.png": (256, 256, foliage),
    }
    for name, (width, height, pixel) in pictures.items():
        with open(os.path.join(HERE, name), "wb") as out:
            out.write(png(width, height, pixel))
    ground()
    bush()
    # The same cards twice with their own normals, for woods.toml: as a model's masked
    # picture is by default (inside the model: its levels averaged), and with
    # `"coverage": true` (beside the model: its levels made as it loads).
    inside = "data:image/png;base64," + base64.b64encode(png(256, 256, foliage)).decode()
    bush("cards", inside, 0.0)
    bush("crown", "crown.png", 0.0, {"coverage": True})
    rock()
    water = {
        "name": "water",
        "pbrMetallicRoughness": {"baseColorFactor": [0.05, 0.22, 0.26, 0.92], "metallicFactor": 0, "roughnessFactor": 0.1},
        "normalTexture": {"index": 0},
        "alphaMode": "BLEND",
    }
    sheet("water", [[0.5, -0.35, -2.5], [9.5, -0.35, -2.5], [9.5, -0.35, 6.5], [0.5, -0.35, 6.5]], (1, 1), water, ["ripples.png"])
    cloth = {
        "name": "cloth",
        "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.8},
        "doubleSided": True,
    }
    sheet("banner", [[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.5, -1.7, 0.0], [-0.5, -1.7, 0.0]], (6, 10), cloth, ["stripes.png"])
    falling = {
        "name": "fall",
        "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "baseColorFactor": [0.55, 0.75, 0.85, 1], "metallicFactor": 0, "roughnessFactor": 0.3},
        "alphaMode": "BLEND",
        "doubleSided": True,
    }
    sheet("fall", [[-0.9, 0.0, 0.0], [0.9, 0.0, 0.0], [0.9, -2.9, 0.0], [-0.9, -2.9, 0.0]], (1, 1), falling, ["streaks.png"])
    # Where the scatter's bushes stand: x y z, the turn x y z w, the size x y z.
    lines = ["# x y z  turn x y z w  size x y z (art/make.py)"]
    spots = [(-7.5, -4.0), (-5.2, -5.5), (-8.3, -1.2), (-4.4, -2.6), (-6.4, 0.9), (-2.6, -5.9), (-9.6, -5.8), (-3.0, 0.2), (-7.0, 3.4), (-9.8, 1.6), (0.2, -6.6), (-4.6, 3.2)]
    for at, (x, z) in enumerate(spots):
        half = rnd(at, 71) * math.pi
        size = 1.0 + 0.7 * rnd(at, 72)
        lines.append("%.3f %.3f %.3f  0 %.5f 0 %.5f  %.3f %.3f %.3f" % (x, bowl(x, z) - 0.05, z, math.sin(half), math.cos(half), size, size * (0.9 + 0.3 * rnd(at, 73)), size))
    with open(os.path.join(HERE, "bushes.places"), "w") as out:
        out.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
