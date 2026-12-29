"""Makes the pictures of the page "Models as text" (docs/guide/guides/models-as-text.md) from
the one file art/lantern.shape.toml: each is drawn by the engine, `frost run --shot`, at four
times its size and made smaller.

    python3 -I plates.py FROST OUT [NAME...]

What it writes for the engine to draw goes to build/ (made again each time, not in git):

  one.NAME.shape.toml   a part of the lantern alone, a cutter as the solid it is;
  clay.shape.toml       the whole lantern without its paint;
  changed.shape.toml, boned.shape.toml   the lantern with the page's changed line, and with
                        its bone and socket;
  level.N.glb           the triangles of level N as the cooked file holds them, and
  wire.N.glb            their edges, as thin rods;

It prints what it read in the cooked file: the numbers the page says.
"""

import array
import gzip
import json
import math
import os
import re
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
BUILD = os.path.join(HERE, "build")
TEXT = open(os.path.join(HERE, "art/lantern.shape.toml"), encoding="utf-8").read()
WIDE, HIGH, TIMES = 960, 720, 3


# ---- the cooked file (crates/frost_assets/src/mesh.rs says its layout) ----

class Read:
    def __init__(self, data):
        self.data, self.at = data, 0

    def take(self, count):
        self.at += count
        return self.data[self.at - count:self.at]

    def word(self):
        return struct.unpack("<I", self.take(4))[0]

    def floats(self, count):
        return struct.unpack(f"<{count}f", self.take(4 * count))

    def pad(self):
        self.at += -self.at % 4

    def text(self):
        said = self.take(self.word()).decode()
        self.pad()
        return said

    def column(self, count, size):
        """A column of numbers, each kept as its difference from the one before, turned round
        nought, the lowest byte of all of them first."""
        planes, now, out = self.take(count * size), 0, []
        for i in range(count):
            left = sum(planes[plane * count + i] << (8 * plane) for plane in range(size))
            now = (now + ((left >> 1) ^ -(left & 1))) & (256 ** size - 1)
            out.append(now)
        return out


def real(bits):
    return struct.unpack("<f", struct.pack("<I", bits))[0]


def cooked(data):
    """The primitives of a cooked model (VMSH 7), and how many bytes each thing in it takes."""
    read = Read(data)
    assert read.take(4) == b"VMSH" and read.word() == 7
    meshes, materials, images = read.word(), read.word(), read.word()
    parts, sizes = [], dict.fromkeys(("triangles", "places", "directions", "unused", "paint"), 0)
    for _ in range(meshes):
        read.text()
        for _ in range(read.word()):
            read.word(), read.word(), read.floats(7)
            corners, indices, size, levels, _ = (read.word() for _ in range(5))
            ranges = [(read.word(), read.word(), read.floats(1)[0]) for _ in range(levels)]
            start = read.at
            triangles = read.column(indices, size)
            sizes["triangles"] += read.at - start
            start = read.at
            firsts = read.word()
            back = read.column(corners, 4)
            axes = [read.column(firsts, 4) for _ in range(3)]
            places, fresh = [], 0
            for far in back:
                places.append(tuple(real(axis[fresh - far]) for axis in axes))
                fresh += far == 0
            sizes["places"] += read.at - start
            start = read.at
            read.column(corners, 2), read.column(corners, 2)
            sizes["directions"] += read.at - start
            start = read.at
            for size in (4, 4, 2, 2, 2, 2):
                read.column(corners, size)
            read.pad()
            sizes["unused"] += read.at - start
            start = read.at
            for _ in range(read.word()):
                read.text()
                for _ in range(read.word()):
                    read.column(corners, 4)
            sizes["paint"] += read.at - start
            parts.append((places, triangles, ranges))
    sizes["the rest"] = len(data) - sum(sizes.values())
    return parts, sizes


# ---- models for the engine to draw ----

def glb(path, places, normals, triangles, colour, metal=0.0, rough=0.9, glow=0.0):
    flat = array.array("f", [x for place in places for x in place]).tobytes()
    ways = array.array("f", [x for way in normals for x in way]).tobytes()
    corners = array.array("I", [x for three in triangles for x in three]).tobytes()
    low = [min(place[i] for place in places) for i in range(3)]
    high = [max(place[i] for place in places) for i in range(3)]
    material = {"pbrMetallicRoughness": {"baseColorFactor": [*colour, 1], "metallicFactor": metal, "roughnessFactor": rough}}
    if glow:
        material["emissiveFactor"] = [part * glow for part in colour]
    said = {
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
        "materials": [material],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": len(places), "type": "VEC3", "min": low, "max": high},
            {"bufferView": 1, "componentType": 5126, "count": len(places), "type": "VEC3"},
            {"bufferView": 2, "componentType": 5125, "count": 3 * len(triangles), "type": "SCALAR"}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": len(flat)},
            {"buffer": 0, "byteOffset": len(flat), "byteLength": len(ways)},
            {"buffer": 0, "byteOffset": len(flat) + len(ways), "byteLength": len(corners)}],
        "buffers": [{"byteLength": len(flat) + len(ways) + len(corners)}]}
    head = json.dumps(said).encode()
    head += b" " * (-len(head) % 4)
    body = flat + ways + corners
    with open(path, "wb") as file:
        file.write(struct.pack("<4sII", b"glTF", 2, 28 + len(head) + len(body)))
        file.write(struct.pack("<I4s", len(head), b"JSON") + head)
        file.write(struct.pack("<I4s", len(body), b"BIN\0") + body)


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    long = math.sqrt(sum(x * x for x in a)) or 1.0
    return tuple(x / long for x in a)


def level(parts, at):
    """A level's triangles, each with its three places."""
    out = []
    for places, triangles, ranges in parts:
        first, count, _ = ranges[min(at, len(ranges) - 1)]
        for i in range(first, first + count, 3):
            out.append(tuple(places[corner] for corner in triangles[i:i + 3]))
    return out


def surface(path, threes):
    places, normals = [], []
    for a, b, c in threes:
        places += [a, b, c]
        normals += [unit(cross(sub(b, a), sub(c, a)))] * 3
    glb(path, places, normals, [(i, i + 1, i + 2) for i in range(0, len(places), 3)], (0.30, 0.33, 0.36))


def wires(path, threes, thick):
    edges = {tuple(sorted(pair)) for a, b, c in threes for pair in ((a, b), (b, c), (c, a))}
    places, normals, triangles = [], [], []
    for a, b in sorted(edges):
        along = unit(sub(b, a))
        aside = unit(cross(along, (0, 1, 0) if abs(along[1]) < 0.9 else (1, 0, 0)))
        up, start = cross(along, aside), len(places)
        for end in (a, b):
            for turn in range(4):
                s, c = [(0, 1), (1, 0), (0, -1), (-1, 0)][turn]
                way = tuple(aside[i] * c + up[i] * s for i in range(3))
                places.append(tuple(end[i] + way[i] * thick for i in range(3)))
                normals.append(way)
        for turn in range(4):
            a0, b0 = start + turn, start + (turn + 1) % 4
            triangles += [(a0, b0, a0 + 4), (b0, b0 + 4, a0 + 4)]
    glb(path, places, normals, triangles, (1.0, 0.42, 0.08), glow=0.7)
    return len(edges)


# ---- the text, a part at a time ----

HEAD, REST = TEXT.split("[part]\n")
ROWS, WINDOW = REST.split("\n\n[part.window]\n")
PARTS = dict(re.match(r"(\w+) = \{ (.*) \}", line).groups() for line in ROWS.strip().split("\n"))
PARTS["window"] = ", ".join(WINDOW.strip().split("\n"))


def alone(name):
    said = re.sub(r', (op|in) = "\w+"|, repeat = \{[^}]*\}|, blend = [\d.]+', "", PARTS[name])
    said += ", color = 0xd8622a" if name == "window" else ""
    return f"{HEAD}[part]\n{name} = {{ {said} }}\n"


def clay():
    bare = {name: re.sub(r', (color = 0x\w+|material = "\w+")', "", said) for name, said in PARTS.items()}
    lines = "\n".join(f"{name} = {{ {said}, color = 0x9aa3ab }}" for name, said in bare.items())
    return f"detail = 0.004\ntriangles = 2400\n\n[part]\n{lines}\n"


# ---- the pictures ----

LIGHTS = """
[air]
Light = { kind = "ambient", color = 0xb8c8dc, energy = 0.32 }
[sun]
Transform = { turn = { y = 38, x = -38 } }
Light = { kind = "sun", color = 0xfff0dc, energy = 1.25 }
[rim]
Transform = { turn = { y = -140, x = -20 } }
Light = { kind = "sun", color = 0x9cc0ff, energy = 0.7 }
"""
EVEN = """
[air]
Light = { kind = "ambient", color = 0xffffff, energy = 1 }
"""

def thing(name, file, x=0.0, y=0.0, turn=28, extra="", more=""):
    return (f'\n[{name}]\nTransform = {{ x = {x}, y = {y}, turn = {{ y = {turn} }} }}\n'
            f'Mesh = {{ file = "{file}"{extra} }}\n{more}')


def camera(x=0.0, y=0.385, z=1.62, down=5.5, fov=19):
    return (f"[camera]\nTransform = {{ x = {x}, y = {y}, z = {z}, turn = {{ x = -{down} }} }}\n"
            f"Camera = {{ fov = {fov} }}\n")


def apart():
    """The parts, each alone, set apart: from the middle up, the cutter beside the house."""
    x = {"foot": 0, "house": -0.115, "window": 0.13, "candle": 0.30, "flame": 0.30, "roof": 0, "cap": 0, "ring": 0}
    y = {"foot": -0.10, "house": -0.035, "window": -0.035, "candle": 0.0, "flame": 0.02, "roof": 0.07, "cap": 0.12, "ring": 0.155}
    return "".join(thing(name, f"one.{name}.shape.toml", x[name], y[name], 24) for name in PARTS)


def drawn():
    """The lantern as a game draws it: on the set of the film "Made from text" (../fromtext),
    its lamp lit, nothing on it that is not in its text."""
    with open(os.path.join(HERE, "../fromtext/scene.toml"), encoding="utf-8") as file:
        tables = re.split(r"\n(?=\[)", file.read())
    left = ("[camera]", "[core]", "[halo]", "[beam]", "[lamp]", "[eye]", "[rig]", "[coat]", "[flame]", "# ")
    scene = "\n".join(table for table in tables if not table.startswith(left) and ("Mesh" in table or "Light" in table or "Sky" in table))
    scene = scene.replace('"art/', '"../../fromtext/art/')
    return (camera(0.35, 0.74, 1.35, 8, 34).replace("fov", "near = 0.05, fov") + scene
            + thing("lantern", "../art/lantern.shape.toml", 0.35, 0.392, 28)
            + '\n[flame]\nTransform = { x = 0.35, y = 0.54, z = 0 }\n'
            'Light = { kind = "point", color = 0xffa850, energy = 2, range = 9, shadows = true, fog = 0.3 }\n')


PLATES = {
    "text": camera() + LIGHTS + thing("lantern", "../art/lantern.shape.toml"),
    "drawn": drawn(),
    "parts": camera(x=0.07, y=0.35, z=2.3, down=2, fov=20) + LIGHTS + apart(),
    "joined": camera() + LIGHTS + thing("lantern", "clay.shape.toml"),
    "triangles": camera() + LIGHTS + thing("lantern", "level.0.glb") + thing("edges", "wire.0.glb"),
    "corners": camera() + EVEN + thing("ways", "../art/lantern.shape.toml", -0.17, 0, 28, ', material = "ways"')
               + thing("paint", "../art/lantern.shape.toml", 0.17),
    "change": camera(y=0.40, z=1.8) + LIGHTS + thing("before", "../art/lantern.shape.toml", -0.2) + thing("after", "changed.shape.toml", 0.17),
    "bones": camera(x=-0.02, y=0.40, z=1.9) + LIGHTS + "".join(
        thing(name, "boned.shape.toml", x) + f"""
[{name}_swing]
Parent = {{ of = "{name}" }}
Bone = {{ of = "{name}", joint = "body", qz = {math.sin(math.radians(turn) / 2)}, qw = {math.cos(math.radians(turn) / 2)} }}
[{name}_light]
Transform = {{}}
Parent = {{ of = "{name}", joint = "wick" }}
Light = {{ kind = "point", color = 0xffa850, energy = 0.7, range = 0.5 }}
""" for name, x, turn in (("still", -0.21, 0), ("swung", 0.1, 22))),
    "levels": camera(y=0.45, z=2.25) + LIGHTS + "".join(
        thing(f"level{n}", f"level.{n}.glb", x) + thing(f"wire{n}", f"wire.{n}.glb", x) for n, x in ((0, -0.32), (1, 0), (2, 0.32))),
}
GAME = """space = "3d"
scene = "scene.toml"
scripts = []
[window]
size = [960, 720]
background = 0x14171b
[render.sky]
size = 512
[render.materials]
ways = { fragment = "ways.wgsl" }
wet = { fragment = "../../fromtext/wet.wgsl" }
stone = { fragment = "../../fromtext/stone.wgsl" }
"""
WAYS = """fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    return vec4<f32>(pow(normal * 0.5 + 0.5, vec3<f32>(1.6)), 1.0);
}
"""


def main():
    frost, out, names = sys.argv[1], os.path.abspath(sys.argv[2]), sys.argv[3:] or list(PLATES)
    with open(os.path.join(HERE, "../../../guide/guides/models-as-text.md"), encoding="utf-8") as page:
        assert TEXT in page.read(), "the page shows another text than art/lantern.shape.toml"
    os.makedirs(BUILD, exist_ok=True)
    os.makedirs(out, exist_ok=True)

    def keep(name, text):
        with open(os.path.join(BUILD, name), "w", encoding="utf-8") as file:
            file.write(text)

    for name in PARTS:
        keep(f"one.{name}.shape.toml", alone(name))
    keep("clay.shape.toml", clay())
    # The page's one changed line, and its lines for a bone and a socket.
    keep("changed.shape.toml", TEXT.replace("cone = [0.15, 0.04, 0.07]", "cone = [0.19, 0.04, 0.07]"))
    keep("boned.shape.toml", TEXT + "\n[bone.body]\nat = [0, 0.46, 0]\n\n[socket.wick]\nat = [0, 0.13, 0]\n")
    keep("ways.wgsl", WAYS)
    keep("game.toml", GAME)
    said = subprocess.run([frost, "cook", os.path.join(HERE, "art/lantern.shape.toml")], capture_output=True, text=True, check=True).stdout
    print(said)
    key = re.search(r"key (\w+)", said).group(1)
    folder = os.path.join(os.environ["FROST_CACHE"], key[:2])
    data = open(os.path.join(folder, next(f for f in os.listdir(folder) if f.startswith(key))), "rb").read()
    parts, sizes = cooked(data)
    print("bytes", len(data), sizes, "with gzip", len(gzip.compress(data, 9)))
    print("corners", sum(len(places) for places, *_ in parts), "places", len({p for places, *_ in parts for p in places}))
    for n in range(3):
        threes = level(parts, n)
        surface(os.path.join(BUILD, f"level.{n}.glb"), threes)
        edges = wires(os.path.join(BUILD, f"wire.{n}.glb"), threes, 0.00042)
        print("level", n, len(threes), "triangles", edges, "edges")
    for name in names:
        keep("scene.toml", PLATES[name])
        big = os.path.join(BUILD, f"{name}.png")
        subprocess.run([frost, "run", "--headless", "--steps", "1", "--frame", f"{WIDE * TIMES}x{HIGH * TIMES}", "--shot", big, os.path.join(BUILD, "game.toml")], check=True, capture_output=True)
        small = os.path.join(out, f"{name}.png")
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", big, "-vf", f"scale={WIDE}:{HIGH}:flags=area", small], check=True)
        os.remove(big)


main()
