"""Writes Flint's models as glTF 2.0 files, each with its buffer written into it as base64,
so a file is the whole model and its text is what git keeps:

  pistol.gltf  the pistol's frame, at its real size (19 cm long), its barrel along -z and
               its grip below the origin, which is where the hand holds it. The game
               draws it at half that size and half as far from the eye (see yard.toml)
  slide.gltf   its slide, apart so that it can run back when the pistol fires
  target.gltf  a pop-up target: a post from its hinge at the origin and a round plate,
               90 cm across, its middle 1.45 m up, its face (four rings) towards +z
  flash.gltf   the muzzle's flash: a flat eight-pointed star 12 cm across facing +z

The walls, floor and cover are the engine's box, drawn by ../yard.wgsl. Every model here
is worked out from numbers: no file is read. Run it from anywhere: python3 art/make.py.
The same script writes the same bytes.
"""

import base64
import json
import math
import os
import struct

HERE = os.path.dirname(os.path.abspath(__file__))


def linear(hex_colour, alpha=1.0):
    """An sRGB colour written 0xRRGGBB as glTF's linear factors."""
    def one(c):
        c /= 255
        return round(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4, 5)
    return [one(hex_colour >> 16 & 255), one(hex_colour >> 8 & 255), one(hex_colour & 255), alpha]


def face(corners, outward):
    """A flat face, its corners wound anticlockwise seen from `outward`, with its normal."""
    a, b, c = corners[0], corners[1], corners[2]
    u = [b[i] - a[i] for i in range(3)]
    v = [c[i] - a[i] for i in range(3)]
    n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    if sum(n[i] * outward[i] for i in range(3)) < 0:
        corners, n = list(reversed(corners)), [-x for x in n]
    size = math.sqrt(sum(x * x for x in n)) or 1
    return (tuple(round(x / size, 6) for x in n), [tuple(round(x, 5) for x in p) for p in corners])


def hexahedron(c):
    """Six faces of a solid of eight corners, c[0..3] its bottom and c[4..7] its top, each
    ring in the same order: a box, or a box sheared (the pistol's raked grip)."""
    middle = [sum(p[i] for p in c) / 8 for i in range(3)]
    quads = [(0, 1, 2, 3), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
    faces = []
    for q in quads:
        corners = [c[k] for k in q]
        centre = [sum(p[i] for p in corners) / 4 for i in range(3)]
        faces.append(face(corners, [centre[i] - middle[i] for i in range(3)]))
    return faces


def box(x0, y0, z0, x1, y1, z1):
    return hexahedron([(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1),
                       (x0, y1, z0), (x1, y1, z0), (x1, y1, z1), (x0, y1, z1)])


def ring(cy, z, r0, r1, sides=40):
    """A flat ring between radii r0 and r1 about (0, cy) in the plane at z, facing +z: the
    rings of a target's face lie side by side in one plane and never overlap, so no two
    faces tie for depth."""
    faces = []
    for k in range(sides):
        a, b = 2 * math.pi * k / sides, 2 * math.pi * (k + 1) / sides
        if r0 == 0:
            faces.append(face([(0, cy, z), (r1 * math.cos(a), cy + r1 * math.sin(a), z),
                               (r1 * math.cos(b), cy + r1 * math.sin(b), z)], (0, 0, 1)))
            continue
        faces.append(face([(r0 * math.cos(a), cy + r0 * math.sin(a), z), (r1 * math.cos(a), cy + r1 * math.sin(a), z),
                           (r1 * math.cos(b), cy + r1 * math.sin(b), z), (r0 * math.cos(b), cy + r0 * math.sin(b), z)],
                          (0, 0, 1)))
    return faces


def plate(cy, z0, z1, r, sides=40):
    """The back and the rim of a round plate: its face is made of rings."""
    faces = [face([(0, cy, z0)] + [(r * math.cos(2 * math.pi * k / sides), cy + r * math.sin(2 * math.pi * k / sides), z0)
                                    for k in range(sides, -1, -1)][:-1], (0, 0, -1))]
    for k in range(sides):
        a, b = 2 * math.pi * k / sides, 2 * math.pi * (k + 1) / sides
        pa, pb = (r * math.cos(a), cy + r * math.sin(a)), (r * math.cos(b), cy + r * math.sin(b))
        out = (math.cos((a + b) / 2), math.sin((a + b) / 2), 0)
        faces.append(face([(pa[0], pa[1], z0), (pb[0], pb[1], z0), (pb[0], pb[1], z1), (pa[0], pa[1], z1)], out))
    return faces


def loft(a, b):
    """A solid between two rings of corners, each convex and in the same order: its sides
    and its two ends. What a slide, a grip or a guard is made of, with its edges cut."""
    middle = [sum(p[i] for p in a + b) / (2 * len(a)) for i in range(3)]
    faces = []
    for k in range(len(a)):
        quad = [a[k], a[(k + 1) % len(a)], b[(k + 1) % len(b)], b[k]]
        centre = [sum(p[i] for p in quad) / 4 for i in range(3)]
        faces.append(face(quad, [centre[i] - middle[i] for i in range(3)]))
    for cap in (a, b):
        centre = [sum(p[i] for p in cap) / len(cap) for i in range(3)]
        faces.append(face(list(cap), [centre[i] - middle[i] for i in range(3)]))
    return faces


def cut(x0, x1, y0, y1, top, bottom=None):
    """A rectangle across x and y with its corners cut: `top` off the upper two, `bottom`
    (as `top` left out) off the lower: a slide's or a frame's section."""
    bottom = top if bottom is None else bottom
    return [(x0 + bottom, y0), (x1 - bottom, y0), (x1, y0 + bottom), (x1, y1 - top), (x1 - top, y1),
            (x0 + top, y1), (x0, y1 - top), (x0, y0 + bottom)]


def along_z(section, z0, z1):
    """A section across x and y drawn out along z."""
    return loft([(x, y, z0) for x, y in section], [(x, y, z1) for x, y in section])


def along_x(section, x0, x1):
    """A section across z and y (z, y) drawn out along x: a side's outline made solid."""
    return loft([(x0, y, z) for z, y in section], [(x1, y, z) for z, y in section])


def octagon(cx, cy, r):
    return [(cx + r * math.cos(math.pi / 8 + k * math.pi / 4), cy + r * math.sin(math.pi / 8 + k * math.pi / 4))
            for k in range(8)]


def write(name, parts):
    """parts: (base colour as linear RGBA, glow as linear RGB or None, faces, roughness),
    and a fifth, how metallic, 0 left out."""
    blob = b""
    accessors, views, primitives, materials = [], [], [], []
    for part in parts:
        colour, glow, faces, rough = part[:4]
        metal = part[4] if len(part) > 4 else 0
        positions, normals, indices = [], [], []
        for normal, corners in faces:
            first = len(positions)
            for corner in corners:
                positions.append(corner)
                normals.append(normal)
            for i in range(1, len(corners) - 1):
                indices += [first, first + i, first + i + 1]
        lo = [min(p[k] for p in positions) for k in range(3)]
        hi = [max(p[k] for p in positions) for k in range(3)]
        for data, kind, fmt, extra in [
            (positions, "VEC3", "<3f", {"min": lo, "max": hi}),
            (normals, "VEC3", "<3f", {}),
            (indices, "SCALAR", "<H", {}),
        ]:
            packed = b"".join(struct.pack(fmt, *(d if isinstance(d, tuple) else (d,))) for d in data)
            while len(blob) % 4:
                blob += b"\0"
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(packed)})
            blob += packed
            accessor = {"bufferView": len(views) - 1, "componentType": 5123 if kind == "SCALAR" else 5126,
                        "count": len(data), "type": kind}
            accessor.update(extra)
            accessors.append(accessor)
        material = {"pbrMetallicRoughness": {"baseColorFactor": colour, "metallicFactor": metal, "roughnessFactor": rough}}
        if glow:
            material["emissiveFactor"] = glow
        materials.append(material)
        a = len(accessors)
        primitives.append({"attributes": {"POSITION": a - 3, "NORMAL": a - 2}, "indices": a - 1,
                           "material": len(materials) - 1})
    gltf = {
        "asset": {"version": "2.0", "generator": "flint/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": name}],
        "meshes": [{"primitives": primitives}],
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob),
                     "uri": "data:application/octet-stream;base64," + base64.b64encode(blob).decode()}],
    }
    with open(os.path.join(HERE, name + ".gltf"), "w") as out:
        json.dump(gltf, out, indent=1)
        out.write("\n")


# The pistol, in two parts so the slide can run back when it fires: `pistol` (the frame:
# its dust cover, the trigger guard, a grip raked back with a beavertail, stippled panels
# and a ridged front strap, the magazine's base, the trigger) and `slide` (the slide with
# its edges cut and serrations at its rear, the ejection port, the barrel's end, and the
# sights: three white dots and an orange front one, the colour the eye finds first). Two
# tones, a dark steel slide that takes the sky's light and a black polymer frame, so it
# reads as a pistol at a glance. Metres, at its real size; the barrel along -z, the hand at
# the origin. The game draws it at half that size and half as far from the eye.
STEEL, POLY, STIPPLE, BLACK = linear(0x5d636b), linear(0x2b2d31), linear(0x1f2023), linear(0x0a0b0c)
ORANGE, WHITE = linear(0xff7a1a), linear(0xf2f2ea)

# The grip: an eight-sided section, raked back 26 mm over its 106 mm.
TOP_Y, FOOT_Y, RAKE = -0.012, -0.118, 0.026
def grip_ring(y, grow=0.0):
    z = (TOP_Y - y) / (TOP_Y - FOOT_Y) * RAKE
    return [(x, y, zz + z) for x, zz in cut(-0.0145 - grow, 0.0145 + grow, -0.031 - grow, 0.024 + grow, 0.005)]
grip = loft(grip_ring(TOP_Y), grip_ring(FOOT_Y))
base = loft(grip_ring(FOOT_Y, 0.0012), grip_ring(FOOT_Y - 0.006, 0.0012))  # the magazine's base
# The front strap's ridges: nine across it, each a hair proud of it.
ridges = []
for k in range(9):
    y = TOP_Y - 0.03 - k * 0.0082
    z = (TOP_Y - y) / (TOP_Y - FOOT_Y) * RAKE - 0.031
    ridges += loft([(-0.0095, y, z - 0.0008), (0.0095, y, z - 0.0008), (0.0095, y - 0.0034, z - 0.0008 + 0.0008),
                    (-0.0095, y - 0.0034, z - 0.0008 + 0.0008)],
                   [(-0.0095, y, z + 0.002), (0.0095, y, z + 0.002), (0.0095, y - 0.0034, z + 0.0028),
                    (-0.0095, y - 0.0034, z + 0.0028)])
# The stippling: a grid of small square bumps on each side panel of the grip.
stipple = []
for side in (-1, 1):
    x0 = side * 0.0145
    for row in range(10):
        y = TOP_Y - 0.026 - row * 0.0068
        shift = (TOP_Y - y) / (TOP_Y - FOOT_Y) * RAKE
        for col in range(5):
            z = -0.021 + col * 0.0085 + shift + (0.004 if row % 2 else 0)
            stipple += box(min(x0, x0 + side * 0.0009), y - 0.0022, z - 0.0022, max(x0, x0 + side * 0.0009), y + 0.0022, z + 0.0022)
# The dust cover under the slide, its lower edges cut.
cover = along_z(cut(-0.0125, 0.0125, -0.022, 0.0005, 0.0, 0.004), -0.158, 0.021)
# The trigger guard: a bow under the trigger, its front squared, in three pieces.
guard = (along_x([(-0.094, -0.022), (-0.088, -0.022), (-0.088, -0.044), (-0.094, -0.040)], -0.0045, 0.0045)
         + along_x([(-0.094, -0.040), (-0.088, -0.044), (-0.080, -0.050), (-0.086, -0.050)], -0.0045, 0.0045)
         + along_x([(-0.086, -0.050), (-0.030, -0.050), (-0.024, -0.044), (-0.080, -0.044)], -0.0045, 0.0045))
beavertail = along_x([(0.021, -0.003), (0.038, -0.006), (0.036, -0.012), (0.020, -0.016)], -0.012, 0.012)
trigger = (along_x([(-0.060, -0.021), (-0.054, -0.021), (-0.052, -0.032), (-0.056, -0.042), (-0.061, -0.042)], -0.0026, 0.0026))
write("pistol", [
    (POLY, None, cover + guard + grip + beavertail, 0.72),
    (STIPPLE, None, stipple + ridges + base, 0.95),
    (BLACK, None, trigger, 0.5, 0.4),
])

# The slide: its section with the top edges cut wide and the lower ones a little, its
# nose a step smaller, so the end reads as bevelled.
section = cut(-0.0135, 0.0135, 0.0, 0.033, 0.0055, 0.0015)
nose = cut(-0.0118, 0.0118, 0.0015, 0.0315, 0.005, 0.0012)
serrations = []
for k in range(7):
    z = 0.0015 + k * 0.0031
    for side in (-1, 1):
        x0 = side * 0.0135
        serrations += box(min(x0, x0 + side * 0.0006), 0.006, z, max(x0, x0 + side * 0.0006), 0.026, z + 0.0014)
port = box(-0.0015, 0.0331, -0.072, 0.0080, 0.0335, -0.040)  # the ejection port, on top
barrel = along_z(octagon(0.0, 0.0165, 0.0058), -0.1745, -0.166)
bore = along_z(octagon(0.0, 0.0165, 0.0034), -0.1750, -0.1744)
rear = (box(-0.0105, 0.033, 0.008, -0.0032, 0.0405, 0.019) + box(0.0032, 0.033, 0.008, 0.0105, 0.0405, 0.019)
        + box(-0.0105, 0.033, 0.008, 0.0105, 0.0355, 0.019))  # the rear sight, its notch between two posts
front = box(-0.0024, 0.033, -0.163, 0.0024, 0.0405, -0.155)
dots = (box(-0.0080, 0.0362, 0.0190, -0.0058, 0.0384, 0.0194) + box(0.0058, 0.0362, 0.0190, 0.0080, 0.0384, 0.0194))
front_dot = box(-0.0012, 0.0368, -0.1550, 0.0012, 0.0392, -0.1546)
write("slide", [
    (STEEL, None, along_z(section, -0.166, 0.026) + along_z(nose, -0.172, -0.166), 0.4, 0.35),
    (BLACK, None, serrations + port + bore + rear + front, 0.5, 0.3),
    (STEEL, None, barrel, 0.3, 0.8),
    (WHITE, [0.55, 0.55, 0.5], dots, 0.5),
    (ORANGE, [1.0, 0.35, 0.04], front_dot, 0.5),
])

# A target: cream and signal red, the colours of a range, on a dark post.
CREAM, RED, BACK, POST = linear(0xefe6d2), linear(0xc73b26), linear(0x6e655a), linear(0x2d2f33)
FACE, Y = 0.021, 1.45
write("target", [
    (POST, None, box(-0.03, 0.0, -0.03, 0.03, 1.04, 0.03), 0.8),
    (BACK, None, plate(Y, -0.02, FACE, 0.45), 0.85),
    (CREAM, None, ring(Y, FACE, 0.32, 0.45) + ring(Y, FACE, 0.1, 0.2), 0.7),
    (RED, None, ring(Y, FACE, 0.2, 0.32) + ring(Y, FACE, 0.0, 0.1), 0.6),
])

# The flash: eight points about the muzzle, alternately long and short.
star = []
for k in range(8):
    a, b, c = 2 * math.pi * (k - 0.5) / 8, 2 * math.pi * k / 8, 2 * math.pi * (k + 0.5) / 8
    tip = 0.06 if k % 2 == 0 else 0.035
    star.append(face([(0, 0, 0), (0.014 * math.cos(a), 0.014 * math.sin(a), 0), (tip * math.cos(b), tip * math.sin(b), 0),
                      (0.014 * math.cos(c), 0.014 * math.sin(c), 0)], (0, 0, 1)))
write("flash", [(linear(0xffd9a0), [1.0, 0.7, 0.3], star, 1.0)])
