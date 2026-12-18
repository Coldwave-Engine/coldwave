"""Writes Kestle's models as glTF 2.0 binaries (.glb): every shape is made here from numbers,
nothing is downloaded. Run it from anywhere: python3 make.py. The same script writes the same
bytes.

Metres, y up, a model's front +z (glTF's). Each model is centred where the scene places its
thing; what the physics holds is the scene's own collider, sized to match.

  shell.glb    the robot's body: an off-white rounded shell over a dark skirt, the bumper,
               the status lamp's bezel and the mast's collar, 0.46 wide, 0.64 long
  wheel.glb    a tyre of dark rubber with a muted-teal hub and five bolts, 0.22 across,
               0.08 wide, its axle along y (the thing is turned to lay it along x)
  turret.glb   the arm's shoulder: a short drum on a flange
  upper.glb    the upper arm, 0.26 between its two pivots, rounded, with a dark pivot cap
               at each end
  fore.glb     the forearm, 0.22 between its pivots
  hand.glb     the wrist and the gripper's palm
  finger.glb   one finger, with a dark rubber pad on its inner face
  mast.glb     the telescoping mast's inner tube
  head.glb     the head: a rounded hood with a deep shroud around one round lens
  crate.glb    a slatted wooden crate, 0.15 each way
  can.glb      a tin can with rolled rims, 0.07 across and 0.12 high
  pipe.glb     a short length of rusty pipe, 0.08 across and 0.14 long
  gear.glb     a flat gear of 0.13 across and 0.03 thick
  bay.glb      a low sorting tray, 0.9 by 0.7, rims 0.06 high
"""

import math
import os
import struct
import json

HERE = os.path.dirname(os.path.abspath(__file__))


# Materials: (name, base colour linear rgb, roughness, metallic)
def srgb(hexcolour):
    out = []
    for shift in (16, 8, 0):
        c = ((hexcolour >> shift) & 255) / 255.0
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return out


SHELL = ("shell", srgb(0xe9e4da), 0.42, 0.0)
SKIRT = ("skirt", srgb(0x34373b), 0.7, 0.0)
RUBBER = ("rubber", srgb(0x232426), 0.85, 0.0)
ACCENT = ("accent", srgb(0x5e8f8a), 0.5, 0.0)
STEEL = ("steel", srgb(0x9a9ea3), 0.35, 0.8)
DARK = ("dark", srgb(0x2a2c30), 0.5, 0.2)
LENS = ("lens", srgb(0x0d1418), 0.08, 0.0)
WOOD = ("wood", srgb(0xb88a5a), 0.75, 0.0)
WOOD_DARK = ("wood_dark", srgb(0x8a6440), 0.8, 0.0)
TIN = ("tin", srgb(0xb9bdc2), 0.3, 0.9)
LABEL = ("label", srgb(0xb4553f), 0.6, 0.0)
RUST = ("rust", srgb(0x7d5a44), 0.7, 0.4)
TRAY = ("tray", srgb(0xd7d0c2), 0.6, 0.0)
SEAM = ("seam", srgb(0x55575b), 0.6, 0.0)
COPPER = ("copper", srgb(0xb87333), 0.35, 0.9)
IRIS = ("iris", srgb(0xffffff), 0.3, 0.0)
PAD = ("pad", srgb(0x8fc4bc), 0.8, 0.0)


class Mesh:
    """Triangles by material: each part adds corners with normals and faces."""

    def __init__(self):
        self.parts = {}

    def part(self, material):
        if material[0] not in self.parts:
            self.parts[material[0]] = (material, [], [], [])
        return self.parts[material[0]]

    def add(self, material, positions, normals, triangles):
        _, ps, ns, ts = self.part(material)
        first = len(ps)
        ps.extend(positions)
        ns.extend(normals)
        ts.extend((a + first, b + first, c + first) for a, b, c in triangles)

    def write(self, name, shift=0.0, upright=False, scale=1.0):
        """Writes NAME.glb, every corner moved up by `shift`; `upright` turns it a quarter
        about z first, so what was along x is along y; `scale` grows it about its middle."""
        if scale != 1.0:
            for key in self.parts:
                ps = self.parts[key][1]
                ps[:] = [(p[0] * scale, p[1] * scale, p[2] * scale) for p in ps]
        if upright:
            for key in self.parts:
                _, ps, ns, _ = self.parts[key]
                ps[:] = [(-p[1], p[0], p[2]) for p in ps]
                ns[:] = [(-n[1], n[0], n[2]) for n in ns]
        if shift:
            for key in self.parts:
                ps = self.parts[key][1]
                ps[:] = [(p[0], p[1] + shift, p[2]) for p in ps]
        blob = b""
        views, accessors, primitives, materials = [], [], [], []

        def put(data, fmt, kind, component, extra=None):
            nonlocal blob
            packed = b"".join(struct.pack(fmt, *d) for d in data)
            while len(blob) % 4:
                blob += b"\0"
            views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(packed)})
            blob += packed
            accessor = {"bufferView": len(views) - 1, "componentType": component, "count": len(data), "type": kind}
            accessor.update(extra or {})
            accessors.append(accessor)
            return len(accessors) - 1

        for key in sorted(self.parts):
            material, ps, ns, ts = self.parts[key]
            ps = [tuple(round(v, 5) for v in p) for p in ps]
            ns = [tuple(round(v, 5) for v in n) for n in ns]
            lo = [min(p[k] for p in ps) for k in range(3)]
            hi = [max(p[k] for p in ps) for k in range(3)]
            big = len(ps) > 65535
            prim = {
                "attributes": {
                    "POSITION": put(ps, "<3f", "VEC3", 5126, {"min": lo, "max": hi}),
                    "NORMAL": put(ns, "<3f", "VEC3", 5126),
                },
                "indices": put([(i,) for t in ts for i in t], "<I" if big else "<H", "SCALAR", 5125 if big else 5123),
                "material": len(materials),
            }
            primitives.append(prim)
            mname, colour, rough, metal = material
            materials.append({
                "name": mname,
                "pbrMetallicRoughness": {
                    "baseColorFactor": [round(c, 5) for c in colour] + [1.0],
                    "roughnessFactor": rough,
                    "metallicFactor": metal,
                },
            })
        gltf = {
            "asset": {"version": "2.0", "generator": "fixtures/kestle/art/make.py"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"name": name, "mesh": 0}],
            "meshes": [{"name": name, "primitives": primitives}],
            "materials": materials,
            "accessors": accessors,
            "bufferViews": views,
            "buffers": [{"byteLength": len(blob)}],
        }
        text = json.dumps(gltf, separators=(",", ":")).encode()
        while len(text) % 4:
            text += b" "
        while len(blob) % 4:
            blob += b"\0"
        out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(text) + 8 + len(blob))
        out += struct.pack("<II", len(text), 0x4E4F534A) + text
        out += struct.pack("<II", len(blob), 0x004E4942) + blob
        with open(os.path.join(HERE, name + ".glb"), "wb") as f:
            f.write(out)


def norm(v):
    length = math.sqrt(sum(c * c for c in v)) or 1.0
    return tuple(c / length for c in v)


def rounded_box(mesh, material, centre, half, radius, rings=8, flat_bottom=False):
    """A box with every edge and corner rounded by `radius`: a sphere's grid pushed out to
    the box's inner corners, so each normal is the sphere's own. `rings` per quarter."""
    cx, cy, cz = centre
    hx, hy, hz = half
    r = radius
    ix, iy, iz = hx - r, hy - r, hz - r
    n_lat = rings * 2
    n_lon = rings * 4
    # Duplicate the equator so the flat sides keep their straight normals: the grid's rows
    # at +-0 latitude both lie on the equator, one belonging to each half.
    lats = []
    for i in range(rings + 1):
        lats.append(-math.pi / 2 + (math.pi / 2) * i / rings)
    for i in range(rings + 1):
        lats.append((math.pi / 2) * i / rings)
    lons = []
    for q in range(4):
        for i in range(rings + 1):
            lons.append(q * math.pi / 2 + (math.pi / 2) * i / rings)
    ps, ns, ts = [], [], []
    for a, lat in enumerate(lats):
        upper = a > rings
        for b, lon in enumerate(lons):
            q = min(b // (rings + 1), 3)
            n = (math.cos(lat) * math.cos(lon), math.sin(lat), math.cos(lat) * math.sin(lon))
            sx = 1 if (q == 0 or q == 3) else -1
            sz = 1 if q < 2 else -1
            if abs(n[0]) < 1e-9:
                n = (0.0, n[1], n[2])
            if abs(n[2]) < 1e-9:
                n = (n[0], n[1], 0.0)
            sy = 1 if upper else -1
            y = cy + sy * iy + r * n[1]
            if flat_bottom and not upper:
                y = max(y, cy - hy)
            p = (cx + sx * ix + r * n[0], y, cz + sz * iz + r * n[2])
            ps.append(p)
            ns.append(n)
    cols = len(lons)
    # The flat top and bottom between the four corners' caps: the grid leaves them open.
    for upper, sy in ((True, 1), (False, -1)):
        y = cy + sy * hy
        if flat_bottom and not upper:
            y = cy - hy
        corners = [(cx + ix, y, cz + iz), (cx - ix, y, cz + iz), (cx - ix, y, cz - iz), (cx + ix, y, cz - iz)]
        first = len(ps)
        ps.extend(corners)
        ns.extend([(0, sy, 0)] * 4)
        if upper:
            ts += [(first, first + 2, first + 1), (first, first + 3, first + 2)]
        else:
            ts += [(first, first + 1, first + 2), (first, first + 2, first + 3)]
    for a in range(len(lats) - 1):
        for b in range(cols):
            b2 = (b + 1) % cols
            i0, i1, i2, i3 = a * cols + b, a * cols + b2, (a + 1) * cols + b, (a + 1) * cols + b2
            ts.append((i0, i2, i1))
            ts.append((i1, i2, i3))
    mesh.add(material, ps, ns, ts)


def lathe(mesh, material, profile, segments=32, axis="y", centre=(0, 0, 0), smooth=True):
    """Turns a profile of (radius, height) points about an axis; normals from the profile."""
    ps, ns, ts = [], [], []
    # profile normals in (r, h)
    pn = []
    for i, (r, h) in enumerate(profile):
        a = profile[max(i - 1, 0)]
        b = profile[min(i + 1, len(profile) - 1)]
        dr, dh = b[0] - a[0], b[1] - a[1]
        pn.append(norm((dh, -dr)))
    for s in range(segments + 1):
        t = 2 * math.pi * s / segments
        c, si = math.cos(t), math.sin(t)
        for (r, h), (nr, nh) in zip(profile, pn):
            if axis == "y":
                p = (r * c, h, r * si)
                n = (nr * c, nh, nr * si)
            else:  # x
                p = (h, r * c, r * si)
                n = (nh, nr * c, nr * si)
            ps.append(tuple(p[k] + centre[k] for k in range(3)))
            ns.append(n)
    rows = len(profile)
    for s in range(segments):
        for i in range(rows - 1):
            a = s * rows + i
            b = (s + 1) * rows + i
            if axis == "y":
                ts.append((a, a + 1, b))
                ts.append((b, a + 1, b + 1))
            else:
                ts.append((a, b, a + 1))
                ts.append((b, b + 1, a + 1))
    mesh.add(material, ps, ns, ts)


def disc(mesh, material, radius, h, up, segments=32, axis="y", centre=(0, 0, 0)):
    ps, ns, ts = [], [], []
    sgn = 1 if up else -1
    if axis == "y":
        ps.append((centre[0], centre[1] + h, centre[2]))
        n = (0, sgn, 0)
    else:
        ps.append((centre[0] + h, centre[1], centre[2]))
        n = (sgn, 0, 0)
    ns.append(n)
    for s in range(segments + 1):
        t = 2 * math.pi * s / segments
        if axis == "y":
            ps.append((centre[0] + radius * math.cos(t), centre[1] + h, centre[2] + radius * math.sin(t)))
        else:
            ps.append((centre[0] + h, centre[1] + radius * math.cos(t), centre[2] + radius * math.sin(t)))
        ns.append(n)
    for s in range(segments):
        if (axis == "y") == up:
            ts.append((0, s + 2, s + 1))
        else:
            ts.append((0, s + 1, s + 2))
    mesh.add(material, ps, ns, ts)


def box(mesh, material, x0, y0, z0, x1, y1, z1):
    faces = [
        ((1, 0, 0), [(x1, y0, z1), (x1, y0, z0), (x1, y1, z0), (x1, y1, z1)]),
        ((-1, 0, 0), [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)]),
        ((0, 1, 0), [(x0, y1, z1), (x1, y1, z1), (x1, y1, z0), (x0, y1, z0)]),
        ((0, -1, 0), [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)]),
        ((0, 0, 1), [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]),
        ((0, 0, -1), [(x1, y0, z0), (x0, y0, z0), (x0, y1, z0), (x1, y1, z0)]),
    ]
    for n, corners in faces:
        mesh.add(material, corners, [n] * 4, [(0, 1, 2), (0, 2, 3)])


def cylinder_x(mesh, material, radius, x0, x1, centre=(0, 0, 0), segments=24):
    lathe(mesh, material, [(0.0001, x0), (radius, x0), (radius, x1), (0.0001, x1)], segments, "x", centre)


def cylinder_z(mesh, material, radius, z0, z1, centre=(0, 0, 0), segments=20):
    """A cylinder along z: the x lathe's points turned a quarter about y."""
    tmp = Mesh()
    cylinder_x(tmp, material, radius, z0, z1, (0, 0, 0), segments)
    _, ps, ns, ts = tmp.part(material)
    mesh.add(material, [(-p[2] + centre[0], p[1] + centre[1], p[0] + centre[2]) for p in ps],
             [(-n[2], n[1], n[0]) for n in ns], ts)


def cylinder_y(mesh, material, radius, y0, y1, centre=(0, 0, 0), segments=24, round_top=0.0):
    prof = [(0.0001, y0), (radius, y0)]
    if round_top > 0:
        for i in range(5):
            a = math.pi / 2 * i / 4
            prof.append((radius - round_top + round_top * math.cos(a), y1 - round_top + round_top * math.sin(a)))
        prof.append((0.0001, y1))
    else:
        prof += [(radius, y1), (0.0001, y1)]
    lathe(mesh, material, prof, segments, "y", centre)


# ---- the robot ------------------------------------------------------------------------

def seven(mesh, material, digit, x, z, w, h, t, y):
    """A stencilled digit lying on a flat top at height y:
    seven bars, each a thin box. (x, z) its middle, w by h, bars t thick."""
    bars = {
        "a": (0, h / 2, w, t), "d": (0, -h / 2, w, t), "g": (0, 0, w, t),
        "f": (-w / 2, h / 4, t, h / 2), "b": (w / 2, h / 4, t, h / 2),
        "e": (-w / 2, -h / 4, t, h / 2), "c": (w / 2, -h / 4, t, h / 2),
    }
    lit = {"0": "abcdef", "1": "bc"}[digit]
    for k in lit:
        u, v, bw, bh = bars[k]
        # Read by the camera that mostly sees the robot from its arm's side (+x): the
        # digit's right is -z and its up is -x there (checked on a rendered frame).
        cx, cz = x - v, z - u
        hx, hz = bh / 2, bw / 2
        box(mesh, material, cx - hx, y, cz - hz, cx + hx, y + 0.0015, cz + hz)


def shell():
    m = Mesh()
    # The dark skirt the wheels sit beside, then the off-white shell over it.
    rounded_box(m, SKIRT, (0, -0.035, 0), (0.17, 0.045, 0.30), 0.03, rings=4)
    rounded_box(m, SHELL, (0, 0.045, 0), (0.23, 0.075, 0.32), 0.07, rings=8, flat_bottom=True)
    # A deep rubber bumper wrapping the front, and a slimmer one at the back.
    rounded_box(m, RUBBER, (0, -0.0, 0.322), (0.205, 0.03, 0.026), 0.024, rings=4)
    rounded_box(m, RUBBER, (0, -0.005, -0.318), (0.19, 0.022, 0.02), 0.018, rings=3)
    # Panel seams across the top and a hatch: thin dark grooves standing a hair proud.
    for z in (0.17, -0.13):
        box(m, SEAM, -0.165, 0.1195, z - 0.0025, 0.165, 0.121, z + 0.0025)
    for x0, z0, x1, z1 in ((0.03, -0.1, 0.15, -0.098), (0.03, 0.06, 0.15, 0.062), (0.03, -0.1, 0.032, 0.062), (0.148, -0.1, 0.15, 0.062)):
        box(m, SEAM, x0, 0.1195, z0, x1, 0.121, z1)
    # A recessed accent stripe on the top, front to back, left of centre.
    rounded_box(m, ACCENT, (-0.09, 0.118, 0.02), (0.022, 0.003, 0.14), 0.003, rings=2)
    # Its number, stencilled on the hatch: 101, which reads the same from either side.
    for k, d in enumerate("101"):
        seven(m, SEAM, d, 0.09, 0.03 - k * 0.04, 0.028, 0.064, 0.008, 0.1205)
    # The mast's collar at the back left and the lamp's bezel beside it.
    cylinder_y(m, DARK, 0.05, 0.1, 0.14, centre=(-0.1, 0, -0.17), round_top=0.012)
    cylinder_y(m, DARK, 0.036, 0.1, 0.13, centre=(0.07, 0, -0.21), round_top=0.008)
    # The charging port on the back: a dark socket with two copper contacts.
    rounded_box(m, DARK, (0.08, 0.03, -0.332), (0.05, 0.022, 0.01), 0.008, rings=3)
    for x in (0.06, 0.1):
        rounded_box(m, COPPER, (x, 0.03, -0.341), (0.008, 0.012, 0.004), 0.003, rings=2)
    # Vents on the front face above the bumper.
    for k in range(5):
        y = 0.04 + k * 0.012
        box(m, SEAM, -0.12, y, 0.3385, 0.12, y + 0.004, 0.341)
    # The arm's shoulder plate on its side.
    rounded_box(m, DARK, (0.235, 0.03, 0.0), (0.014, 0.05, 0.08), 0.012, rings=3)
    # Centred on its collider, a box 0.2 high from the skirt's foot to the shell's top.
    m.write("shell", shift=-0.02)


def lamp():
    m = Mesh()
    cylinder_y(m, ("glow", [1, 1, 1], 0.3, 0.0), 0.028, 0.0, 0.022, round_top=0.018)
    m.write("lamp")


def wheel():
    m = Mesh()
    R, W = 0.11, 0.08
    prof = []
    # The tyre's cross-section: a rounded rectangle, inner radius 0.07.
    hw = W / 2
    cr = 0.022
    prof.append((0.068, -hw + 0.006))
    for i in range(6):
        a = math.pi + math.pi / 2 * i / 5
        prof.append((R - cr + cr * math.cos(a + math.pi / 2), -hw + cr + cr * math.sin(a + math.pi / 2)))
    for i in range(6):
        a = math.pi / 2 * i / 5
        prof.append((R - cr + cr * math.cos(a), hw - cr + cr * math.sin(a)))
    prof.append((0.068, hw - 0.006))
    # x is the axle: lathe's height is x.
    lathe(m, RUBBER, [(r, -h) for r, h in prof][::-1], 48, "x")
    # The hub, inset, on both faces.
    for side in (1, -1):
        disc(m, ACCENT, 0.07, side * (hw - 0.012), side > 0, 32, "x")
        cylinder_x(m, DARK, 0.022, side * (hw - 0.012), side * (hw - 0.002), segments=16) if side > 0 else \
            cylinder_x(m, DARK, 0.022, side * (hw - 0.002), side * (hw - 0.012), segments=16)
        for k in range(5):
            t = 2 * math.pi * k / 5
            cy, cz = 0.045 * math.cos(t), 0.045 * math.sin(t)
            x0, x1 = sorted((side * (hw - 0.012), side * (hw - 0.004)))
            cylinder_x(m, STEEL, 0.007, x0, x1, centre=(0, cy, cz), segments=8)
    # Tread: shallow blocks around the rim, so the turning reads.
    for k in range(18):
        t = 2 * math.pi * k / 18
        c, s = math.cos(t), math.sin(t)
        # a thin block on the rim's top, rotated about x
        w2, d2 = 0.026, 0.012
        corners = []
        for (x, yy, zz) in [(-w2, R - 0.004, -d2), (w2, R - 0.004, -d2), (w2, R + 0.006, -d2), (-w2, R + 0.006, -d2),
                            (-w2, R - 0.004, d2), (w2, R - 0.004, d2), (w2, R + 0.006, d2), (-w2, R + 0.006, d2)]:
            corners.append((x, yy * c - zz * s, yy * s + zz * c))
        faces = [(4, 5, 6, 7), (1, 0, 3, 2), (3, 7, 6, 2), (0, 1, 5, 4), (1, 2, 6, 5), (0, 4, 7, 3)]
        for f in faces:
            pts = [corners[i] for i in f]
            u = [pts[1][i] - pts[0][i] for i in range(3)]
            v = [pts[2][i] - pts[0][i] for i in range(3)]
            n = norm((u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]))
            m.add(RUBBER, pts, [n] * 4, [(0, 1, 2), (0, 2, 3)])
    # Its axle along y, as an upright cylinder collider's: the scene turns both together.
    m.write("wheel", upright=True)


def turret():
    m = Mesh()
    cylinder_y(m, DARK, 0.06, -0.035, -0.02)
    cylinder_y(m, SHELL, 0.05, -0.02, 0.035, round_top=0.015)
    cylinder_x(m, DARK, 0.03, 0.0, 0.05, centre=(0, 0.03, 0), segments=20)
    m.write("turret")


def link(name, length, width, depth):
    """An arm link between pivots at y = 0 and y = length, rounded, with dark pivot caps."""
    m = Mesh()
    rounded_box(m, SHELL, (0, 0, 0), (width / 2, length / 2 + width / 2, depth / 2), width / 2 - 0.002, rings=6)
    for y in (-length / 2, length / 2):
        cylinder_z(m, DARK, width / 2 * 0.8, -depth / 2 - 0.006, depth / 2 + 0.006, (0, y, 0))
    # An accent band near the lower pivot.
    rounded_box(m, ACCENT, (0, -length * 0.2, 0), (width / 2 + 0.002, 0.012, depth / 2 + 0.002), 0.01, rings=3)
    m.write(name)


def knuckle():
    m = Mesh()
    # The wrist's knuckle: its pitch pivot along z, a collar below for the roll.
    cylinder_z(m, DARK, 0.022, -0.028, 0.028, (0, 0, 0))
    cylinder_y(m, SHELL, 0.02, -0.03, 0.0, segments=20)
    m.write("knuckle")


def hand():
    m = Mesh()
    # The palm, centred on the hand's body, and the bar the fingers slide on. The hand is
    # turned upside down in the arm (its +y points down to the fingers), so the bar is at +y.
    rounded_box(m, SHELL, (0, -0.017, 0), (0.024, 0.028, 0.028), 0.02, rings=5)
    rounded_box(m, SHELL, (0, 0.034, 0), (0.018, 0.01, 0.12), 0.008, rings=3)
    rounded_box(m, ACCENT, (0, 0.034, 0), (0.0185, 0.004, 0.04), 0.003, rings=1)
    m.write("hand")


def finger():
    m = Mesh()
    # A jaw 0.04 across and 0.09 long: a pale body, an accent pad on each face it closes
    # with, and a dark tip, so the two read as a pair closing.
    rounded_box(m, SHELL, (0, -0.006, 0), (0.02, 0.039, 0.01), 0.006, rings=3)
    rounded_box(m, DARK, (0, 0.037, 0), (0.02, 0.008, 0.01), 0.005, rings=2)
    for z in (-0.013, 0.013):
        rounded_box(m, PAD, (0, 0.008, z), (0.017, 0.03, 0.004), 0.003, rings=2)
    m.write("finger")


def mast():
    m = Mesh()
    cylinder_y(m, STEEL, 0.02, -0.2, 0.0, segments=20)
    cylinder_y(m, DARK, 0.026, -0.025, 0.014, segments=20)
    m.write("mast")


def head():
    m = Mesh()
    # The hood: a rounded body, then a deep round shroud on its front around the lens.
    rounded_box(m, SHELL, (0, 0.0, -0.01), (0.065, 0.05, 0.055), 0.04, rings=8)
    lathe(m, SHELL, [(0.05, 0.03), (0.052, 0.045), (0.05, 0.068), (0.044, 0.072), (0.04, 0.069), (0.039, 0.05)],
          40, "y")
    m.write("head_hood_tmp")
    m = Mesh()
    rounded_box(m, SHELL, (0, 0.0, -0.012), (0.07, 0.052, 0.058), 0.045, rings=8)
    # the shroud, a short tube facing +z: lathe about y then turned: write it directly.
    prof = [(0.036, 0.02), (0.05, 0.03), (0.054, 0.05), (0.052, 0.072), (0.046, 0.078), (0.04, 0.074), (0.038, 0.05)]
    ps, ns, ts = [], [], []
    seg = 40
    pn = []
    for i, (r, h) in enumerate(prof):
        a = prof[max(i - 1, 0)]
        b = prof[min(i + 1, len(prof) - 1)]
        pn.append(norm((b[1] - a[1], -(b[0] - a[0]))))
    for s in range(seg + 1):
        t = 2 * math.pi * s / seg
        c, si = math.cos(t), math.sin(t)
        for (r, h), (nr, nh) in zip(prof, pn):
            ps.append((r * c, r * si, h))
            ns.append((nr * c, nr * si, nh))
    rows = len(prof)
    for s in range(seg):
        for i in range(rows - 1):
            a = s * rows + i
            b = (s + 1) * rows + i
            ts.append((a, b, a + 1))
            ts.append((b, b + 1, a + 1))
    m.add(SHELL, ps, ns, ts)
    # The lens: a dark glass dome set back in the shroud, with a steel ring.
    lp, ln, lt = [], [], []
    for s in range(seg + 1):
        t = 2 * math.pi * s / seg
        for k in range(6):
            a = math.pi / 2 * k / 5
            r = 0.034 * math.cos(a)
            z = 0.04 + 0.012 * math.sin(a)
            lp.append((r * math.cos(t), r * math.sin(t), z))
            ln.append(norm((math.cos(a) * math.cos(t), math.cos(a) * math.sin(t), math.sin(a) * 1.5)))
    for s in range(seg):
        for k in range(5):
            a = s * 6 + k
            b = (s + 1) * 6 + k
            lt.append((a, b, a + 1))
            lt.append((b, b + 1, a + 1))
    m.add(LENS, lp, ln, lt)
    # A pale ring around the lens.
    rp, rn, rt = [], [], []
    for s in range(seg + 1):
        t = 2 * math.pi * s / seg
        for r in (0.035, 0.039):
            rp.append((r * math.cos(t), r * math.sin(t), 0.047))
            rn.append((0, 0, 1))
    for s in range(seg):
        a, b = s * 2, (s + 1) * 2
        rt.append((a, a + 1, b))
        rt.append((b, a + 1, b + 1))
    m.add(STEEL, rp, rn, rt)
    # The iris, a pale teal ring inside the glass, and the pupil, dark, in its middle.
    for mat, r0, r1, z in ((IRIS, 0.013, 0.025, 0.0525), (LENS, 0.0005, 0.012, 0.0528)):
        ip, inn, it = [], [], []
        for s2 in range(seg + 1):
            t = 2 * math.pi * s2 / seg
            for r in (r0, r1):
                ip.append((r * math.cos(t), r * math.sin(t), z))
                inn.append((0, 0, 1))
        for s2 in range(seg):
            a, b = s2 * 2, (s2 + 1) * 2
            it.append((a, a + 1, b))
            it.append((b, a + 1, b + 1))
        m.add(mat, ip, inn, it)
    # Two small ear plates where the tilt pivot sits.
    for side in (1, -1):
        cylinder_x(m, DARK, 0.022, *sorted((side * 0.066, side * 0.078)), segments=20)
    # Character proportions: half as large again as an engineer would draw it.
    m.write("head", scale=1.5)
    os.remove(os.path.join(HERE, "head_hood_tmp.glb"))


# ---- the objects ----------------------------------------------------------------------

def crate():
    m = Mesh()
    h = 0.075
    # Corner posts, then slats on each side with gaps, then a solid bottom.
    t = 0.014
    for sx in (-1, 1):
        for sz in (-1, 1):
            box(m, WOOD_DARK, sx * h - (t if sx > 0 else 0), -h, sz * h - (t if sz > 0 else 0),
                sx * h + (0 if sx > 0 else t), h, sz * h + (0 if sz > 0 else t))
    for k, y in enumerate((-0.05, 0.0, 0.05)):
        sh = 0.019
        box(m, WOOD, -h + t, y - sh, h - 0.01, h - t, y + sh, h)
        box(m, WOOD, -h + t, y - sh, -h, h - t, y + sh, -h + 0.01)
        box(m, WOOD, h - 0.01, y - sh, -h + t, h, y + sh, h - t)
        box(m, WOOD, -h, y - sh, -h + t, -h + 0.01, y + sh, h - t)
    box(m, WOOD_DARK, -h + 0.005, -h, -h + 0.005, h - 0.005, -h + 0.012, h - 0.005)
    # A rim along the top.
    for sz in (-1, 1):
        box(m, WOOD_DARK, -h, h - 0.012, sz * h - (0.012 if sz > 0 else 0), h, h, sz * h + (0 if sz > 0 else 0.012))
    for sx in (-1, 1):
        box(m, WOOD_DARK, sx * h - (0.012 if sx > 0 else 0), h - 0.012, -h, sx * h + (0 if sx > 0 else 0.012), h, h)
    m.write("crate")


def can():
    m = Mesh()
    r, h = 0.035, 0.06
    prof = [(0.0001, -h + 0.002), (r - 0.004, -h + 0.002), (r, -h + 0.006), (r - 0.001, -h + 0.01), (r, -h + 0.014),
            (r, h - 0.014), (r - 0.001, h - 0.01), (r, h - 0.006), (r - 0.004, h - 0.002), (r - 0.006, h - 0.004),
            (0.0001, h - 0.004)]
    lathe(m, TIN, prof, 32, "y")
    # A painted label around the middle, a hair outside the tin.
    lathe(m, LABEL, [(r + 0.0006, -h + 0.018), (r + 0.0006, h - 0.018)], 32, "y")
    m.write("can")


def pipe():
    """A short length of rusty pipe, 0.08 across and 0.14 long, its axis along y (the
    scene lays it down): a tube with a thick wall and a collar at one end."""
    m = Mesh()
    r, ri, h = 0.04, 0.03, 0.07
    lathe(m, RUST, [(ri, h), (ri, -h), (r - 0.002, -h), (r, -h + 0.002), (r, h - 0.03), (r + 0.006, h - 0.028),
                    (r + 0.006, h - 0.002), (r + 0.004, h), (ri, h)][::-1], 28, "y")
    m.write("pipe")


def gear():
    m = Mesh()
    teeth = 10
    r0, r1, hh = 0.05, 0.065, 0.015
    prof = [(0.0001, -hh), (0.018, -hh), (0.018, hh), (0.0001, hh)]
    lathe(m, DARK, prof, 20, "y")
    lathe(m, STEEL, [(0.018, hh), (r0, hh), (r0, -hh), (0.018, -hh)][::-1], 40, "y")
    disc(m, STEEL, r0, hh, True, 40)
    disc(m, STEEL, r0, -hh, False, 40)
    for k in range(teeth):
        t = 2 * math.pi * k / teeth
        c, s = math.cos(t), math.sin(t)
        w = 0.011
        pts = []
        for (a, b) in [(r0 - 0.004, -w), (r1, -w * 0.7), (r1, w * 0.7), (r0 - 0.004, w)]:
            pts.append((a * c - b * s, a * s + b * c))
        # extrude in y
        top = [(p[0], hh, p[1]) for p in pts]
        bot = [(p[0], -hh, p[1]) for p in pts]
        m.add(STEEL, top, [(0, 1, 0)] * 4, [(0, 2, 1), (0, 3, 2)])
        m.add(STEEL, bot, [(0, -1, 0)] * 4, [(0, 1, 2), (0, 2, 3)])
        for i in range(4):
            j = (i + 1) % 4
            q = [bot[i], bot[j], top[j], top[i]]
            u = [q[1][k2] - q[0][k2] for k2 in range(3)]
            v = [q[3][k2] - q[0][k2] for k2 in range(3)]
            n = norm((u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]))
            m.add(STEEL, q, [n] * 4, [(0, 1, 2), (0, 2, 3)])
    m.write("gear")


def bay():
    m = Mesh()
    w, d, h, t = 0.45, 0.35, 0.06, 0.03
    rounded_box(m, TRAY, (0, -0.005, 0), (w, 0.006, d), 0.005, rings=2)
    rounded_box(m, TRAY, (0, h / 2, d - t / 2), (w, h / 2, t / 2), 0.012, rings=3)
    rounded_box(m, TRAY, (0, h / 2, -d + t / 2), (w, h / 2, t / 2), 0.012, rings=3)
    rounded_box(m, TRAY, (w - t / 2, h / 2, 0), (t / 2, h / 2, d), 0.012, rings=3)
    rounded_box(m, TRAY, (-w + t / 2, h / 2, 0), (t / 2, h / 2, d), 0.012, rings=3)
    m.write("bay")


# ---- the yard ---------------------------------------------------------------------------

class Rand:
    """A small LCG, so the yard's wear is the same every time the script runs."""

    def __init__(self, seed):
        self.s = seed

    def next(self):
        self.s = (self.s * 1103515245 + 12345) % 2147483648
        return self.s / 2147483648


CONCRETE = [("slab_a", srgb(0xbdb6aa), 0.92, 0.0), ("slab_b", srgb(0xb6afa3), 0.9, 0.0),
            ("slab_c", srgb(0xc2bcb1), 0.93, 0.0), ("slab_d", srgb(0xb1aa9e), 0.9, 0.0)]
JOINT = ("joint", srgb(0x7d776e), 0.95, 0.0)
PAINT = [("paint", srgb(0xd8c27e), 0.7, 0.0), ("paint_worn", srgb(0xc9bc93), 0.8, 0.0)]


def floor():
    """Concrete slabs 1.5 m square over 12 by 9 m, each a slightly other grey, with dark
    joints between: the slabs' tops at y = 0, the joints 4 mm down."""
    m = Mesh()
    r = Rand(7)
    size, gap = 1.5, 0.012
    box(m, JOINT, -6, -0.03, -4.5, 6, -0.004, 4.5)
    for i in range(8):
        for j in range(6):
            x0, z0 = -6 + i * size + gap / 2, -4.5 + j * size + gap / 2
            mat = CONCRETE[int(r.next() * 4) % 4]
            rounded_box(m, mat, (x0 + (size - gap) / 2, -0.012, z0 + (size - gap) / 2),
                        ((size - gap) / 2, 0.012, (size - gap) / 2), 0.004, rings=1)
    m.write("floor")


def lines():
    """The painted lanes: a rectangle round the work area, worn: short runs of two paints
    with chips missing. The scene places it at the floor; its corners are the area's."""
    m = Mesh()
    r = Rand(11)
    w = 0.05
    def run(x0, z0, x1, z1):
        length = math.hypot(x1 - x0, z1 - z0)
        ux, uz = (x1 - x0) / length, (z1 - z0) / length
        t = 0.0
        while t < length:
            seg = 0.25 + r.next() * 0.5
            e = min(t + seg, length)
            mat = PAINT[0] if r.next() < 0.7 else PAINT[1]
            ax, az = x0 + ux * t, z0 + uz * t
            bx, bz = x0 + ux * e, z0 + uz * e
            lo_x, hi_x = min(ax, bx) - (w / 2 if uz else 0), max(ax, bx) + (w / 2 if uz else 0)
            lo_z, hi_z = min(az, bz) - (w / 2 if ux else 0), max(az, bz) + (w / 2 if ux else 0)
            box(m, mat, lo_x, 0.0, lo_z, hi_x, 0.0012, hi_z)
            t = e + (0.006 + r.next() * 0.02 if r.next() < 0.35 else 0.0)
    run(-2.3, -1.05, 2.3, -1.05)
    run(-2.3, 1.9, 2.3, 1.9)
    run(-2.3, -1.05, -2.3, 1.9)
    run(2.3, -1.05, 2.3, 1.9)
    m.write("lines")


PLASTER = ("plaster", srgb(0xdcd2c0), 0.95, 0.0)
PLINTH = ("plinth", srgb(0x8f877b), 0.9, 0.0)
DOOR = ("door", srgb(0x5d7a6e), 0.6, 0.0)
FRAME = ("frame", srgb(0xe9e3d6), 0.6, 0.0)
GLASS = ("glass", srgb(0x9fb6c4), 0.1, 0.0)
SHELF = ("shelf", srgb(0x8a6a4a), 0.75, 0.0)
METAL = ("metal", srgb(0x6b6f74), 0.5, 0.6)
CARD = [("card_a", srgb(0xb59a72), 0.9, 0.0), ("card_b", srgb(0xa58a64), 0.9, 0.0)]
BIN = [("bin_a", srgb(0x5e8f8a), 0.55, 0.0), ("bin_b", srgb(0xc9a25e), 0.55, 0.0), ("bin_c", srgb(0x8a9aa6), 0.55, 0.0)]


def wall():
    """The back wall, 7 m long and 1.6 m high, its front face at z = 0: plaster over a
    plinth, a door on the right, a window on the left, a cap along the top."""
    m = Mesh()
    L, H, T = 7.0, 1.6, 0.2
    # Plaster in pieces round the door (x 2.0 to 2.9) and the window (x -1.9 to -0.9,
    # y 0.75 to 1.35).
    box(m, PLASTER, -L / 2, 0.12, -T, -1.9, H, 0)
    box(m, PLASTER, -1.9, 0.12, -T, -0.9, 0.75, 0)
    box(m, PLASTER, -1.9, 1.35, -T, -0.9, H, 0)
    box(m, PLASTER, -0.9, 0.12, -T, 2.0, H, 0)
    box(m, PLASTER, 2.9, 0.12, -T, L / 2, H, 0)
    box(m, PLASTER, 2.0, 1.32, -T, 2.9, H, 0)
    box(m, PLINTH, -L / 2, 0.0, -T, 2.0, 0.12, 0.012)
    box(m, PLINTH, 2.9, 0.0, -T, L / 2, 0.12, 0.012)
    box(m, PLINTH, -L / 2 - 0.02, H, -T - 0.03, L / 2 + 0.02, H + 0.05, 0.03)
    # The door, set back in a frame, with a handle and a kick plate.
    box(m, DOOR, 2.0, 0.0, -0.1, 2.9, 1.32, -0.06)
    for x0, x1, y0, y1 in ((1.95, 2.0, 0.0, 1.37), (2.9, 2.95, 0.0, 1.37), (1.95, 2.95, 1.32, 1.37)):
        box(m, FRAME, x0, y0, -0.06, x1, y1, 0.015)
    box(m, METAL, 2.78, 0.62, -0.06, 2.84, 0.64, -0.02)
    box(m, METAL, 2.05, 0.02, -0.06, 2.85, 0.2, -0.055)
    for k in range(3):
        y = 0.35 + k * 0.3
        box(m, ("door_seam", srgb(0x4d685d), 0.6, 0.0), 2.05, y, -0.061, 2.85, y + 0.006, -0.058)
    # The window: glass set back, a frame and a sill, four panes.
    box(m, GLASS, -1.9, 0.75, -0.12, -0.9, 1.35, -0.1)
    for x0, x1, y0, y1 in ((-1.95, -1.9, 0.72, 1.38), (-0.9, -0.85, 0.72, 1.38), (-1.95, -0.85, 1.35, 1.38),
                           (-1.42, -1.38, 0.75, 1.35), (-1.9, -0.9, 1.03, 1.06)):
        box(m, FRAME, x0, y0, -0.1, x1, y1, 0.01)
    box(m, FRAME, -2.0, 0.69, -0.1, -0.8, 0.73, 0.06)
    m.write("wall")


def shelves():
    """A shelf unit, 1.0 wide, 1.2 high, 0.35 deep, its back at z = 0 and its middle x = 0:
    steel uprights, three wooden boards, cardboard boxes and plastic bins on them."""
    m = Mesh()
    r = Rand(5)
    for x in (-0.49, 0.47):
        for z in (0.02, 0.31):
            box(m, METAL, x, 0, z, x + 0.025, 1.2, z + 0.025)
    for y in (0.08, 0.5, 0.92):
        box(m, SHELF, -0.5, y, 0.0, 0.5, y + 0.025, 0.35)
        x = -0.45
        while x < 0.4:
            wbox = 0.16 + r.next() * 0.14
            hbox = 0.1 + r.next() * 0.18
            if x + wbox > 0.46:
                break
            if r.next() < 0.6:
                rounded_box(m, CARD[int(r.next() * 2) % 2], (x + wbox / 2, y + 0.025 + hbox / 2, 0.17),
                            (wbox / 2, hbox / 2, 0.13), 0.006, rings=1)
            else:
                rounded_box(m, BIN[int(r.next() * 3) % 3], (x + wbox / 2, y + 0.025 + 0.06, 0.17),
                            (wbox / 2, 0.06, 0.14), 0.012, rings=2)
            x += wbox + 0.03 + r.next() * 0.04
    m.write("shelves")


def dock():
    """The charging dock: a low ramped plate on the floor and a post at its back with two
    copper contacts and a small light, its front toward +z."""
    m = Mesh()
    rounded_box(m, DARK, (0, 0.012, 0), (0.3, 0.012, 0.34), 0.01, rings=2)
    rounded_box(m, ACCENT, (0, 0.025, 0.0), (0.2, 0.002, 0.26), 0.002, rings=1)
    rounded_box(m, SHELL, (0, 0.14, -0.31), (0.16, 0.14, 0.04), 0.03, rings=5)
    rounded_box(m, DARK, (0, 0.06, -0.272), (0.06, 0.02, 0.006), 0.006, rings=2)
    for x in (-0.02, 0.02):
        rounded_box(m, COPPER, (x, 0.06, -0.266), (0.008, 0.012, 0.004), 0.003, rings=2)
    m.write("dock")


TERRACOTTA = ("pot", srgb(0xb36a4c), 0.85, 0.0)
LEAF = [("leaf_a", srgb(0x5d7b48), 0.9, 0.0), ("leaf_b", srgb(0x6e8c50), 0.9, 0.0), ("leaf_c", srgb(0x4f6c41), 0.9, 0.0)]
SOIL = ("soil", srgb(0x4a3b2e), 1.0, 0.0)


def plant(name, seed, height):
    """A terracotta pot with a rim and a round shrub of overlapping leafy balls."""
    m = Mesh()
    r = Rand(seed)
    lathe(m, TERRACOTTA, [(0.0001, 0.0), (0.13, 0.0), (0.17, 0.26), (0.19, 0.27), (0.19, 0.31), (0.165, 0.31),
                          (0.16, 0.29)], 32, "y")
    disc(m, SOIL, 0.16, 0.285, True, 32)
    for k in range(9):
        a = r.next() * 2 * math.pi
        d = r.next() * 0.1
        rad = 0.11 + r.next() * 0.08
        cx, cz = d * math.cos(a), d * math.sin(a)
        cy = 0.31 + height * (0.3 + 0.6 * r.next())
        sph = Mesh()
        lathe(sph, LEAF[k % 3], [(0.0001 + rad * math.sin(math.pi * i / 10), -rad * math.cos(math.pi * i / 10))
                                 for i in range(11)], 20, "y", (cx, cy, cz))
        for key in sph.parts:
            mat, ps, ns, ts = sph.parts[key]
            m.add(mat, ps, ns, ts)
    m.write(name)


def icon(name, kind):
    """A painted mark on the floor in front of a tray: what it takes, in that thing's
    colour. 0.22 across, flat at y = 0."""
    m = Mesh()
    if kind == "crate":
        mat = ("mark_crate", srgb(0xc28a4e), 0.7, 0.0)
        for x0, z0, x1, z1 in ((-0.1, -0.1, 0.1, -0.075), (-0.1, 0.075, 0.1, 0.1), (-0.1, -0.1, -0.075, 0.1),
                               (0.075, -0.1, 0.1, 0.1), (-0.075, -0.012, 0.075, 0.012)):
            box(m, mat, x0, 0, z0, x1, 0.0012, z1)
    elif kind == "can":
        mat = ("mark_can", srgb(0xb4553f), 0.7, 0.0)
        ps, ns, ts = [], [], []
        seg = 40
        for s2 in range(seg + 1):
            t = 2 * math.pi * s2 / seg
            for rr in (0.075, 0.1):
                ps.append((rr * math.cos(t), 0.0012, rr * math.sin(t)))
                ns.append((0, 1, 0))
        for s2 in range(seg):
            a, b = s2 * 2, (s2 + 1) * 2
            ts.append((a, b, a + 1))
            ts.append((b, b + 1, a + 1))
        m.add(mat, ps, ns, ts)
        disc(m, mat, 0.04, 0.0012, True, 24)
    else:
        mat = ("mark_scrap", srgb(0x8a6a58), 0.7, 0.0)
        disc(m, mat, 0.065, 0.0012, True, 32)
        for k in range(8):
            t = 2 * math.pi * k / 8
            c, s3 = math.cos(t), math.sin(t)
            pts = [(0.06 * c - 0.016 * s3, 0.06 * s3 + 0.016 * c), (0.1 * c - 0.012 * s3, 0.1 * s3 + 0.012 * c),
                   (0.1 * c + 0.012 * s3, 0.1 * s3 - 0.012 * c), (0.06 * c + 0.016 * s3, 0.06 * s3 - 0.016 * c)]
            m.add(mat, [(p[0], 0.0012, p[1]) for p in pts], [(0, 1, 0)] * 4, [(0, 1, 2), (0, 2, 3)])
        disc(m, JOINT, 0.025, 0.0016, True, 20)
    m.write(name)


def bench():
    """A workbench 1.4 long, 0.55 deep, 0.8 high: a thick wooden top, steel legs and a
    rail, a vice at one end and a few tools on it."""
    m = Mesh()
    box(m, SHELF, -0.7, 0.76, -0.275, 0.7, 0.8, 0.275)
    for x in (-0.66, 0.62):
        for z in (-0.24, 0.2):
            box(m, METAL, x, 0, z, x + 0.04, 0.76, z + 0.04)
    box(m, METAL, -0.66, 0.15, -0.24, 0.66, 0.18, -0.2)
    box(m, SHELF, -0.64, 0.17, -0.25, 0.64, 0.19, 0.23)
    rounded_box(m, BIN[0], (0.45, 0.86, -0.05), (0.18, 0.06, 0.1), 0.012, rings=2)
    rounded_box(m, DARK, (0.45, 0.93, -0.05), (0.14, 0.01, 0.015), 0.006, rings=2)
    rounded_box(m, METAL, (-0.58, 0.85, 0.1), (0.05, 0.05, 0.07), 0.01, rings=2)
    rounded_box(m, DOOR, (-0.58, 0.83, 0.2), (0.012, 0.012, 0.06), 0.004, rings=1)
    rounded_box(m, CARD[0], (-0.1, 0.86, -0.12), (0.12, 0.06, 0.09), 0.006, rings=1)
    m.write("bench")


shell()
lamp()
wheel()
turret()
link("upper", 0.26, 0.066, 0.058)
link("fore", 0.22, 0.056, 0.05)
hand()
knuckle()
finger()
mast()
head()
crate()
can()
pipe()
gear()
bay()
floor()
lines()
wall()
shelves()
dock()
plant("plant_a", 3, 0.35)
plant("plant_b", 9, 0.22)
icon("icon_crate", "crate")
icon("icon_can", "can")
icon("icon_scrap", "scrap")
bench()
