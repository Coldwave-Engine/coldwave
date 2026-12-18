"""Writes the materials fixture's models and pictures: one model a feature of a glTF
material, each a ball (or, for what a pane shows best, a pane), so a row of them shows
what the engine draws of each:

  plain.gltf     base colour factor alone: a red ball, half rough
  painted.gltf   base colour picture: a checker of two warm greys (checker.png)
  corners.gltf   vertex colours (COLOR_0): red at the bottom to blue at the top
  metal.gltf     metal 1, roughness 0.25, a gold base colour
  rough.gltf     metal 0, roughness 1, white
  surface.gltf   a metal-roughness picture (surface.png): its left half metal, its
                 roughness rising from smooth at the top to rough at the bottom
  bumps.gltf     a normal picture of round bumps (bumps.png) on a pane
  shaded.gltf    an occlusion picture of its own (shade.png), not packed with the
                 metal-roughness one: dark rings
  glowing.gltf   emissive factor and picture (glow.png): orange dots that glow
  holes.gltf     alpha mask, cutoff 0.5: a checker of holes (holes.png)
  glass.gltf     alpha blend: a pane of blue at 40% before what is behind it
  sheet.gltf     double sided: a pane seen from its back
  tiled.gltf     a texture transform (KHR_texture_transform): the checker four times
                 across and down

Run it from anywhere: python3 make.py. The same script writes the same bytes.
"""

import base64
import json
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))


def png(width, height, pixels):
    """RGBA rows, top first, as a PNG file."""
    raw = b"".join(b"\x00" + bytes(row) for row in pixels)

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def picture(size, colour):
    """A picture of `size` by `size` whose pixel at (x, y) is `colour(x, y)`, RGBA."""
    return [[c for x in range(size) for c in colour(x, y)] for y in range(size)]


def checker(x, y):
    return (200, 180, 150, 255) if (x // 4 + y // 4) % 2 else (110, 95, 80, 255)


def surface(x, y):
    # G roughness, top smooth to bottom rough; B metal, the left half.
    return (255, int(255 * y / 31), 255 if x < 16 else 0, 255)


def bumps(x, y):
    # Four round bumps a side, each a hemisphere's normal in tangent space.
    u, v = (x % 8) - 3.5, (y % 8) - 3.5
    r = math.hypot(u, v) / 4.0
    if r >= 1.0:
        return (128, 128, 255, 255)
    nx, ny = u / 4.0, -v / 4.0
    nz = math.sqrt(max(0.0, 1.0 - nx * nx - ny * ny))
    return (int(round((nx * 0.5 + 0.5) * 255)), int(round((ny * 0.5 + 0.5) * 255)), int(round((nz * 0.5 + 0.5) * 255)), 255)


def shade(x, y):
    ring = int(math.hypot(x - 15.5, y - 15.5)) % 6 < 2
    level = 40 if ring else 255
    return (level, level, level, 255)


def glow(x, y):
    dot = (x % 8 - 3.5) ** 2 + (y % 8 - 3.5) ** 2 < 6
    return (255, 140, 30, 255) if dot else (0, 0, 0, 255)


def holes(x, y):
    return (230, 230, 230, 0 if (x // 8 + y // 8) % 2 else 255)


PICTURES = {"checker": checker, "surface": surface, "bumps": bumps, "shade": shade, "glow": glow, "holes": holes}


def ball(rings=16, sides=24, radius=0.4, coloured=False):
    """A ball of `radius` on its own middle: places, normals, uvs, colours and indices."""
    positions, normals, uvs, colours, indices = [], [], [], [], []
    for ring in range(rings + 1):
        v = ring / rings
        up = math.cos(math.pi * v)
        across = math.sin(math.pi * v)
        for side in range(sides + 1):
            u = side / sides
            a = 2 * math.pi * u
            n = (across * math.sin(a), up, across * math.cos(a))
            positions.append(tuple(radius * c for c in n))
            normals.append(n)
            uvs.append((u, v))
            colours.append((1 - v, 0.15, v, 1.0))
    for ring in range(rings):
        for side in range(sides):
            a = ring * (sides + 1) + side
            b = a + sides + 1
            indices += [a, b, a + 1, a + 1, b, b + 1]
    return positions, normals, uvs, (colours if coloured else None), indices


def pane(size=0.8):
    """A square pane facing +z, its middle at the origin."""
    h = size / 2
    positions = [(-h, -h, 0), (h, -h, 0), (h, h, 0), (-h, h, 0)]
    normals = [(0, 0, 1)] * 4
    uvs = [(0, 1), (1, 1), (1, 0), (0, 0)]
    return positions, normals, uvs, None, [0, 1, 2, 0, 2, 3]


def gltf(shape, material, images=()):
    positions, normals, uvs, colours, indices = shape
    floats = lambda rows: b"".join(struct.pack("<" + "f" * len(row), *row) for row in rows)
    parts = [floats(positions), floats(normals), floats(uvs)]
    if colours:
        parts.append(floats(colours))
    parts.append(struct.pack("<" + "H" * len(indices), *indices))
    views, offset = [], 0
    for part in parts:
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(part)})
        offset += len(part)
    blob = b"".join(parts)
    count = len(positions)
    low = [min(p[i] for p in positions) for i in range(3)]
    high = [max(p[i] for p in positions) for i in range(3)]
    accessors = [
        {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": low, "max": high},
        {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
        {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2"},
    ]
    attributes = {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}
    if colours:
        accessors.append({"bufferView": 3, "componentType": 5126, "count": count, "type": "VEC4"})
        attributes["COLOR_0"] = 3
    accessors.append({"bufferView": len(parts) - 1, "componentType": 5123, "count": len(indices), "type": "SCALAR"})
    out = {
        "asset": {"version": "2.0", "generator": "fixtures/materials/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": material["name"]}],
        "meshes": [{"primitives": [{"attributes": attributes, "indices": len(accessors) - 1, "material": 0}]}],
        "materials": [material],
        "buffers": [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
        "bufferViews": views,
        "accessors": accessors,
    }
    if images:
        out["textures"] = [{"source": at} for at in range(len(images))]
        out["images"] = [{"uri": name + ".png"} for name in images]
    if "KHR_texture_transform" in json.dumps(material):
        out["extensionsUsed"] = ["KHR_texture_transform"]
    return out


def pbr(**fields):
    return {"metallicFactor": 0, "roughnessFactor": 0.5, **fields}


MODELS = {
    "plain": (ball(), {"name": "plain", "pbrMetallicRoughness": pbr(baseColorFactor=[0.8, 0.08, 0.06, 1])}, ()),
    "painted": (ball(), {"name": "painted", "pbrMetallicRoughness": pbr(baseColorTexture={"index": 0})}, ("checker",)),
    "corners": (ball(coloured=True), {"name": "corners", "pbrMetallicRoughness": pbr()}, ()),
    "metal": (ball(), {"name": "metal", "pbrMetallicRoughness": pbr(baseColorFactor=[1.0, 0.77, 0.34, 1], metallicFactor=1, roughnessFactor=0.25)}, ()),
    "rough": (ball(), {"name": "rough", "pbrMetallicRoughness": pbr(roughnessFactor=1)}, ()),
    "surface": (ball(), {"name": "surface", "pbrMetallicRoughness": pbr(baseColorFactor=[0.9, 0.9, 0.9, 1], metallicFactor=1, roughnessFactor=1, metallicRoughnessTexture={"index": 0})}, ("surface",)),
    "bumps": (pane(), {"name": "bumps", "pbrMetallicRoughness": pbr(baseColorFactor=[0.7, 0.75, 0.8, 1], roughnessFactor=0.4), "normalTexture": {"index": 0, "scale": 1}}, ("bumps",)),
    "shaded": (ball(), {"name": "shaded", "pbrMetallicRoughness": pbr(baseColorFactor=[0.85, 0.85, 0.85, 1]), "occlusionTexture": {"index": 0, "strength": 1}}, ("shade",)),
    "glowing": (ball(), {"name": "glowing", "pbrMetallicRoughness": pbr(baseColorFactor=[0.15, 0.15, 0.15, 1]), "emissiveFactor": [1, 1, 1], "emissiveTexture": {"index": 0}}, ("glow",)),
    "holes": (ball(), {"name": "holes", "pbrMetallicRoughness": pbr(baseColorTexture={"index": 0}), "alphaMode": "MASK", "alphaCutoff": 0.5}, ("holes",)),
    "glass": (pane(), {"name": "glass", "pbrMetallicRoughness": pbr(baseColorFactor=[0.3, 0.55, 1.0, 0.4], roughnessFactor=0.1), "alphaMode": "BLEND"}, ()),
    "sheet": (pane(), {"name": "sheet", "pbrMetallicRoughness": pbr(baseColorFactor=[0.2, 0.7, 0.3, 1]), "doubleSided": True}, ()),
    "tiled": (ball(), {"name": "tiled", "pbrMetallicRoughness": pbr(baseColorTexture={"index": 0, "extensions": {"KHR_texture_transform": {"scale": [4, 4]}}})}, ("checker",)),
}


for name, colour in PICTURES.items():
    with open(os.path.join(HERE, name + ".png"), "wb") as out:
        out.write(png(32, 32, picture(32, colour)))
for name, (shape, material, images) in MODELS.items():
    with open(os.path.join(HERE, name + ".gltf"), "w") as out:
        json.dump(gltf(shape, material, images), out, indent=1)
        out.write("\n")
