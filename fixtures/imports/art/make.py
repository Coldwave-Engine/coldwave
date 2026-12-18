"""Writes the imports fixture's models: each a glTF file that exercises one thing a model
brought from a modelling program carries, so that what the engine draws of it can be held
against what the file says (`crates/frost_assets/tests/imports.rs` measures each, and
`frost check` says what each loses):

  base_zero, base_absent           base colour factor 0, and no material factors at all
  metal_zero, metal_one,           metallic factor 0, 1 and absent (glTF's default is 1)
  metal_absent, metal_zero_picture   and 0 over a metal-roughness picture that says metal
  rough_zero, rough_absent         roughness factor 0 and absent (1)
  glow_zero, glow_one,             emissive factor 0 and orange; its strength
  glow_strength_zero, _five          (KHR_materials_emissive_strength) 0 and 5
  bumps_zero, shade_zero           normal scale 0, occlusion strength 0
  mask_zero, mask_absent           alpha mask with cutoff 0, and with none (0.5)
  opaque_half, blend_half          an alpha of 0.3 said opaque (drawn whole), and blended
  one_sided, two_sided             a pane seen from its back, single and double sided
  colour_float3, colour_byte4,     vertex colours as three floats, four normalised bytes,
  colour_short4, colour_two          four normalised shorts, and a second set (COLOR_1)
  stretched, mirrored              a node scaled 1, 2, 1 and one scaled -1, 1, 1
  held                             a tool held in a hand turned a quarter about z, the
                                   tool's own node turned a quarter about x
  centimetres                      a mesh in centimetres under a root scaled 0.01
  matrix                           a node placed by a matrix, not by its parts
  ext_*                            the KHR material extensions a Blender export writes
  skinned                          two bones under an armature scaled 0.01, one clip
  morph                            a morph target, its default weight and a clip of it
  second_uv                        an occlusion picture read through TEXCOORD_1
  lines                            a primitive of lines beside one of triangles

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
    raw = b"".join(b"\x00" + bytes(row) for row in pixels)

    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def picture(colour, size=16):
    return [[c for x in range(size) for c in colour(x, y)] for y in range(size)]


PICTURES = {
    # Metal (blue) everywhere, roughness (green) a half.
    "metal": lambda x, y: (255, 128, 255, 255),
    # A bump in each corner of four: strong enough to see.
    "bumps": lambda x, y: (40 if (x // 4) % 2 else 215, 40 if (y // 4) % 2 else 215, 200, 255),
    # Dark rings.
    "shade": lambda x, y: ((40,) * 3 if int(math.hypot(x - 7.5, y - 7.5)) % 4 < 2 else (255,) * 3) + (255,),
    # Holes: alpha 0 and a little above it.
    "holes": lambda x, y: (230, 230, 230, 0 if (x // 4 + y // 4) % 2 else 255),
}


def ball(rings=12, sides=16, radius=0.4):
    positions, normals, uvs = [], [], []
    for ring in range(rings + 1):
        v = ring / rings
        up, across = math.cos(math.pi * v), math.sin(math.pi * v)
        for side in range(sides + 1):
            u = side / sides
            a = 2 * math.pi * u
            n = (across * math.sin(a), up, across * math.cos(a))
            positions.append(tuple(radius * c for c in n))
            normals.append(n)
            uvs.append((u, v))
    indices = []
    for ring in range(rings):
        for side in range(sides):
            a = ring * (sides + 1) + side
            b = a + sides + 1
            indices += [a, b, a + 1, a + 1, b, b + 1]
    return {"positions": positions, "normals": normals, "uvs": uvs, "indices": indices}


def pane(size=0.8):
    h = size / 2
    return {
        "positions": [(-h, -h, 0), (h, -h, 0), (h, h, 0), (-h, h, 0)],
        "normals": [(0, 0, 1)] * 4,
        "uvs": [(0, 1), (1, 1), (1, 0), (0, 0)],
        "indices": [0, 1, 2, 0, 2, 3],
    }


def tool(scale=1.0):
    """A long box along +y from the origin, 0.1 by 1 by 0.2: a handle whose far end shows
    where a hand points it, and whose depth (z) is not its width (x), so a mirror shows."""
    w, l, d = 0.05 * scale, 1.0 * scale, 0.1 * scale
    corners = [(x, y, z) for x in (-w, w) for y in (0, l) for z in (-d, d)]
    faces = [((0, 1, 3, 2), (-1, 0, 0)), ((4, 6, 7, 5), (1, 0, 0)), ((0, 4, 5, 1), (0, 0, -1)),
             ((2, 3, 7, 6), (0, 0, 1)), ((0, 2, 6, 4), (0, -1, 0)), ((1, 5, 7, 3), (0, 1, 0))]
    out = {"positions": [], "normals": [], "uvs": [], "indices": []}
    for quad, normal in faces:
        first = len(out["positions"])
        for at, corner in enumerate(quad):
            out["positions"].append(corners[corner])
            out["normals"].append(normal)
            out["uvs"].append(((at in (1, 2)) * 1.0, (at >= 2) * 1.0))
        out["indices"] += [first, first + 2, first + 1, first, first + 3, first + 2]
    return out


class File:
    """A glTF file being written: its buffer and accessors."""

    def __init__(self):
        self.blob = b""
        self.views = []
        self.accessors = []

    def add(self, data, component, kind, count, normalized=False, bounds=None):
        while len(self.blob) % 4:
            self.blob += b"\x00"
        self.views.append({"buffer": 0, "byteOffset": len(self.blob), "byteLength": len(data)})
        self.blob += data
        accessor = {"bufferView": len(self.views) - 1, "componentType": component, "count": count, "type": kind}
        if normalized:
            accessor["normalized"] = True
        if bounds:
            accessor["min"], accessor["max"] = bounds
        self.accessors.append(accessor)
        return len(self.accessors) - 1

    def floats(self, rows, kind):
        flat = [c for row in rows for c in (row if isinstance(row, (tuple, list)) else (row,))]
        bounds = None
        if kind == "VEC3":
            bounds = ([min(r[i] for r in rows) for i in range(3)], [max(r[i] for r in rows) for i in range(3)])
        if kind == "SCALAR":
            bounds = ([min(flat)], [max(flat)])
        return self.add(struct.pack("<%df" % len(flat), *flat), 5126, kind, len(rows), bounds=bounds)

    def primitive(self, shape, material=0, colours=(), mode=None, extra=None):
        attributes = {
            "POSITION": self.floats(shape["positions"], "VEC3"),
            "NORMAL": self.floats(shape["normals"], "VEC3"),
            "TEXCOORD_0": self.floats(shape["uvs"], "VEC2"),
        }
        for name, (component, kind, values) in colours:
            width = {"VEC3": 3, "VEC4": 4}[kind]
            if component == 5126:
                data = struct.pack("<%df" % len(values), *values)
                attributes[name] = self.add(data, 5126, kind, len(values) // width)
            else:
                scale, code = {5121: (255, "B"), 5123: (65535, "H")}[component]
                ints = [round(v * scale) for v in values]
                attributes[name] = self.add(struct.pack("<%d%s" % (len(ints), code), *ints), component, kind, len(values) // width, normalized=True)
        for name, (rows, kind) in (extra or {}).items():
            attributes[name] = self.floats(rows, kind)
        index = shape["indices"]
        out = {"attributes": attributes, "indices": self.add(struct.pack("<%dH" % len(index), *index), 5123, "SCALAR", len(index))}
        if material is not None:
            out["material"] = material
        if mode is not None:
            out["mode"] = mode
        return out

    def json(self, name, meshes, nodes, scene, materials=(), images=(), **more):
        out = {
            "asset": {"version": "2.0", "generator": "fixtures/imports/art/make.py"},
            "scene": 0,
            "scenes": [{"nodes": scene}],
            "nodes": nodes,
            "meshes": meshes,
            "buffers": [{"byteLength": len(self.blob), "uri": "data:application/octet-stream;base64," + base64.b64encode(self.blob).decode()}],
            "bufferViews": self.views,
            "accessors": self.accessors,
        }
        if materials:
            out["materials"] = list(materials)
        if images:
            out["textures"] = [{"source": at} for at in range(len(images))]
            out["images"] = [{"uri": picture + ".png"} for picture in images]
        out.update(more)
        used = sorted({key for m in materials for key in m.get("extensions", {})}
                      | ({"KHR_texture_transform"} if "KHR_texture_transform" in json.dumps(materials) else set()))
        if used:
            out["extensionsUsed"] = used
        return out


def one(name, material, shape=None, images=(), colours=(), node=None):
    """A file of one mesh drawn by one node, its one material `material`."""
    f = File()
    mesh = {"name": name, "primitives": [f.primitive(shape or ball(), 0 if material is not None else None, colours)]}
    node = {"name": name, "mesh": 0, **(node or {})}
    return f.json(name, [mesh], [node], [0], [material] if material is not None else (), images)


def pbr(**fields):
    return {"baseColorFactor": [0.8, 0.8, 0.8, 1], "metallicFactor": 0, "roughnessFactor": 0.5, **fields}


def material(name, **fields):
    pbr_fields = {k: v for k, v in fields.items() if k in ("baseColorFactor", "metallicFactor", "roughnessFactor", "baseColorTexture", "metallicRoughnessTexture")}
    rest = {k: v for k, v in fields.items() if k not in pbr_fields}
    return {"name": name, "pbrMetallicRoughness": pbr(**pbr_fields), **rest}


MODELS = {}


def model(name, gltf):
    MODELS[name] = gltf


# Factors at 0, at 1 and absent.
model("base_zero", one("base_zero", material("hide", baseColorFactor=[0, 0, 0, 1])))
model("base_absent", one("base_absent", {"name": "bare"}))
model("metal_zero", one("metal_zero", material("hide", metallicFactor=0)))
model("metal_one", one("metal_one", material("steel", metallicFactor=1)))
model("metal_absent", one("metal_absent", {"name": "unsaid", "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.8, 0.8, 1], "roughnessFactor": 0.5}}))
model("metal_zero_picture", one("metal_zero_picture", material("hide", metallicFactor=0, metallicRoughnessTexture={"index": 0}), images=("metal",)))
model("rough_zero", one("rough_zero", material("polished", roughnessFactor=0)))
model("rough_absent", one("rough_absent", {"name": "unsaid", "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.8, 0.8, 1], "metallicFactor": 0}}))
model("glow_zero", one("glow_zero", material("dark", emissiveFactor=[0, 0, 0])))
model("glow_one", one("glow_one", material("ember", emissiveFactor=[1, 0.5, 0])))
model("glow_strength_zero", one("glow_strength_zero", material("out", emissiveFactor=[1, 0.5, 0], extensions={"KHR_materials_emissive_strength": {"emissiveStrength": 0}})))
model("glow_strength_five", one("glow_strength_five", material("bright", emissiveFactor=[1, 0.5, 0], extensions={"KHR_materials_emissive_strength": {"emissiveStrength": 5}})))
model("bumps_zero", one("bumps_zero", material("flat", normalTexture={"index": 0, "scale": 0}), images=("bumps",)))
model("shade_zero", one("shade_zero", material("lit", occlusionTexture={"index": 0, "strength": 0}), images=("shade",)))
model("mask_zero", one("mask_zero", material("holes", baseColorTexture={"index": 0}, alphaMode="MASK", alphaCutoff=0), images=("holes",)))
model("mask_absent", one("mask_absent", material("holes", baseColorTexture={"index": 0}, alphaMode="MASK"), images=("holes",)))
model("opaque_half", one("opaque_half", material("solid", baseColorFactor=[0.8, 0.2, 0.2, 0.3])))
model("blend_half", one("blend_half", material("glass", baseColorFactor=[0.2, 0.4, 0.9, 0.3], alphaMode="BLEND")))
# A pane facing away (+z turned to -z): from the camera on +z its back is seen.
away = {"rotation": [0, 1, 0, 0]}
model("one_sided", one("one_sided", material("sheet"), shape=pane(), node=away))
model("two_sided", one("two_sided", material("sheet", doubleSided=True), shape=pane(), node=away))

# Vertex colours: red at the bottom to blue at the top, in every form a file may hold them.
shape = ball()
ys = [p[1] for p in shape["positions"]]
low = [(0.4 - y) / 0.8 for y in ys]
rgb = [c for t in low for c in (t, 0.2, 1 - t)]
rgba = [c for t in low for c in (t, 0.2, 1 - t, 1.0)]
paint = material("painted", baseColorFactor=[1, 1, 1, 1])
model("colour_float3", one("colour_float3", paint, colours=[("COLOR_0", (5126, "VEC3", rgb))]))
model("colour_byte4", one("colour_byte4", paint, colours=[("COLOR_0", (5121, "VEC4", rgba))]))
model("colour_short4", one("colour_short4", paint, colours=[("COLOR_0", (5123, "VEC4", rgba))]))
model("colour_two", one("colour_two", paint, colours=[("COLOR_0", (5126, "VEC4", rgba)), ("COLOR_1", (5126, "VEC4", [1.0] * len(rgba)))]))

# Node transforms.
model("stretched", one("stretched", material("body"), node={"scale": [1, 2, 1]}))
model("mirrored", one("mirrored", material("tool"), shape=tool(), node={"scale": [-1, 1, 1], "rotation": [0, 0, -math.sin(math.pi / 8), math.cos(math.pi / 8)]}))
q = math.sqrt(0.5)
f = File()
hand_mesh = {"name": "hand", "primitives": [f.primitive(ball(radius=0.15))]}
tool_mesh = {"name": "tool", "primitives": [f.primitive(tool())]}
model("held", f.json("held", [hand_mesh, tool_mesh], [
    {"name": "hand", "mesh": 0, "translation": [0, 0.5, 0], "rotation": [0, 0, q, q], "children": [1]},
    {"name": "tool", "mesh": 1, "translation": [0, 0.1, 0], "rotation": [q, 0, 0, q]},
], [0], [material("skin")]))
f = File()
cm = ball(radius=40.0)
model("centimetres", f.json("centimetres", [{"name": "body", "primitives": [f.primitive(cm)]}], [
    {"name": "root", "scale": [0.01, 0.01, 0.01], "children": [1]},
    {"name": "body", "mesh": 0, "translation": [0, 40, 0]},
], [0], [material("body")]))
model("matrix", one("matrix", material("body"), shape=tool(), node={"matrix": [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 0.5, 0, 0, 1]}))

# The KHR material extensions a Blender export commonly writes.
EXTENSIONS = {
    "ext_emissive_strength": {"KHR_materials_emissive_strength": {"emissiveStrength": 3}},
    "ext_transmission": {"KHR_materials_transmission": {"transmissionFactor": 1}},
    "ext_specular": {"KHR_materials_specular": {"specularFactor": 0, "specularColorFactor": [1, 1, 1]}},
    "ext_ior": {"KHR_materials_ior": {"ior": 1.0}},
    "ext_clearcoat": {"KHR_materials_clearcoat": {"clearcoatFactor": 1, "clearcoatRoughnessFactor": 0.05}},
    "ext_unlit": {"KHR_materials_unlit": {}},
    "ext_sheen": {"KHR_materials_sheen": {"sheenColorFactor": [1, 0.2, 0.2], "sheenRoughnessFactor": 0.5}},
    "ext_volume": {"KHR_materials_volume": {"thicknessFactor": 0.5}},
}
for name, extensions in EXTENSIONS.items():
    glow = {"emissiveFactor": [1, 0.5, 0]} if name == "ext_emissive_strength" else {}
    model(name, one(name, material(name[4:], extensions=extensions, **glow)))
model("ext_texture_transform", one("ext_texture_transform", material(
    "tiled",
    baseColorTexture={"index": 0, "extensions": {"KHR_texture_transform": {"scale": [2, 2]}}},
    normalTexture={"index": 1, "extensions": {"KHR_texture_transform": {"scale": [4, 4], "rotation": 0.5}}},
), images=("shade", "bumps")))

# A skin: two bones, an armature scaled 0.01 as a Blender export in centimetres has it.
f = File()
bar = tool(scale=100.0)
weights, joints = [], []
for p in bar["positions"]:
    top = 1.0 if p[1] > 50 else 0.0
    joints.append((0, 1, 0, 0))
    weights.append((1 - top, top, 0, 0))
joints_at = f.add(struct.pack("<%dB" % (4 * len(joints)), *[j for row in joints for j in row]), 5121, "VEC4", len(joints))
prim = f.primitive(bar, extra={"WEIGHTS_0": (weights, "VEC4")})
prim["attributes"]["JOINTS_0"] = joints_at
inverse = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, -50, 0, 1]
inverse_at = f.add(struct.pack("<32f", *inverse), 5126, "MAT4", 2)
times = f.floats([0.0, 1.0], "SCALAR")
s = math.sin(math.pi / 4)
turns = f.add(struct.pack("<8f", 0, 0, 0, 1, 0, 0, s, math.cos(math.pi / 4)), 5126, "VEC4", 2)
model("skinned", f.json("skinned", [{"name": "arm", "primitives": [prim]}], [
    {"name": "armature", "scale": [0.01, 0.01, 0.01], "children": [1, 3]},
    {"name": "shoulder", "children": [2]},
    {"name": "elbow", "translation": [0, 50, 0]},
    {"name": "arm", "mesh": 0, "skin": 0},
], [0], [material("skin")], skins=[{"joints": [1, 2], "inverseBindMatrices": inverse_at, "skeleton": 1}],
    animations=[{"name": "bend", "samplers": [{"input": times, "output": turns}], "channels": [{"sampler": 0, "target": {"node": 2, "path": "rotation"}}]}]))

# A morph target: the ball made half again as wide at its default weight of 1.
f = File()
shape = ball()
grown = [(p[0] * 0.5, 0, 0) for p in shape["positions"]]
prim = f.primitive(shape)
prim["targets"] = [{"POSITION": f.floats(grown, "VEC3")}]
weights_at = f.add(struct.pack("<2f", 1, 0), 5126, "SCALAR", 2)
times = f.floats([0.0, 1.0], "SCALAR")
model("morph", f.json("morph", [{"name": "face", "primitives": [prim], "weights": [1]}], [{"name": "face", "mesh": 0}], [0],
    [material("face")], animations=[{"name": "blink", "samplers": [{"input": times, "output": weights_at}], "channels": [{"sampler": 0, "target": {"node": 0, "path": "weights"}}]}]))

# An occlusion picture read through the second set of uvs.
f = File()
shape = ball()
prim = f.primitive(shape, extra={"TEXCOORD_1": ([(u * 2, v * 2) for u, v in shape["uvs"]], "VEC2")})
model("second_uv", f.json("second_uv", [{"name": "ball", "primitives": [prim]}], [{"name": "ball", "mesh": 0}], [0],
    [material("baked", occlusionTexture={"index": 0, "texCoord": 1})], images=("shade",)))

# A primitive of lines (an edge outline an export can carry) beside the triangles.
f = File()
shape = ball()
lines = {"positions": [(-0.5, 0, 0), (0.5, 0, 0)], "normals": [(0, 1, 0)] * 2, "uvs": [(0, 0)] * 2, "indices": [0, 1]}
model("lines", f.json("lines", [{"name": "ball", "primitives": [f.primitive(shape), f.primitive(lines, mode=1)]}], [{"name": "ball", "mesh": 0}], [0], [material("ball")]))


for name, colour in PICTURES.items():
    with open(os.path.join(HERE, name + ".png"), "wb") as out:
        out.write(png(16, 16, picture(colour)))
for name, gltf in MODELS.items():
    with open(os.path.join(HERE, name + ".gltf"), "w") as out:
        json.dump(gltf, out, indent=1)
        out.write("\n")
