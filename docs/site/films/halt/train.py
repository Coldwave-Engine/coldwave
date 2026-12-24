"""The train of the film "The snow halt": a small mountain engine of nobody's making, its
one great lamp before its chimney, its plough and its face plastered with the snow it has
come through; its tender; and a coach with lit windows.

Each stands on its rails: y = 0 is the rails' tops, z = 0 its front, and it reaches back
along -z. The engine's wheels are models of their own, so that they can turn.
"""

import math

import numpy as np

from kit import IRON, PLANKS, SNOW, TIMBER, UP, X, Y, Z, Mesh, hashed, noise, packed, painted, plank, rolling, rounded, snow_heap, snow_on, spline, step, turned, unit, write_glb

BLACK = np.array([1.0, 1.0, 1.0])
RED = np.array([0.95, 0.16, 0.10])
AXLE = 2.52          # the boiler's middle, over the rails
DRUM = 0.80          # its smokebox's radius
LAMP = np.array([0.0, 3.60, 0.10])      # the great lamp's glass
CHIMNEY = np.array([0.0, 4.16, -0.86])  # the chimney's mouth
WHEELS = [(-0.62, 0.42), (-2.30, 0.66), (-3.72, 0.66), (-5.14, 0.66)]   # along, radius

PAINT = painted("paint.jpg", "paint_n.jpg", "paint_s.jpg")
STEEL = painted(None, None, None, rough=0.30, metal=1.0, factor=(0.40, 0.41, 0.43))
MATERIALS = {
    "paint": PAINT, "steel": STEEL, "iron": IRON, "snow": SNOW, "timber": TIMBER,
    "brass": painted(None, None, None, rough=0.30, metal=1.0, factor=(0.62, 0.43, 0.18)),
    "dark": painted(None, None, None, rough=0.9, factor=(0.012, 0.012, 0.012)),
    # Sheet iron round the boiler, oiled and wiped: no runs in it.
    "sheet": painted(None, None, None, rough=0.44, factor=(0.118, 0.118, 0.122)),
    "coal": painted(None, None, None, rough=0.45, factor=(0.018, 0.018, 0.020)),
}


def rivets(mesh, places, out, r=0.011, material="paint", color=BLACK):
    """Round heads, each a low dome standing out of a face."""
    q = np.linspace(0, math.pi / 2, 4)
    turn = np.linspace(0, 2 * math.pi, 9)
    out = np.broadcast_to(np.asarray(out, float), np.asarray(places).shape)
    for p, n in zip(places, out):
        a = unit(np.cross(n, UP if abs(n @ UP) < 0.9 else X))
        b = np.cross(n, a)
        ring = np.cos(turn)[None, :, None] * a + np.sin(turn)[None, :, None] * b
        N = np.cos(q)[:, None, None] * n + np.sin(q)[:, None, None] * ring
        P = p + r * (np.sin(q)[:, None, None] * ring + 0.72 * np.cos(q)[:, None, None] * n)
        mesh.grid(material, P, P[..., :2], color, normals=N)


def rod(mesh, points, r, material="paint", count=40, sides=14, color=BLACK):
    mesh.tube(material, spline(points, count), r, sides=sides, color=color)


# ---------------------------------------------------------------- the engine's face

def face(mesh, rng):
    """The smokebox and its door: a dished plate on two long strap hinges, a ring of dogs,
    a hand wheel, a rail round its top."""
    c = np.array([0.0, AXLE, 0.0])
    # The drum, its front ring standing proud, a row of rivets behind it.
    mesh.lathe("sheet", [(DRUM - 0.020, 0.0), (DRUM - 0.004, -0.006), (DRUM + 0.012, -0.020), (DRUM + 0.012, -0.105), (DRUM, -0.112), (DRUM, -1.60), (DRUM + 0.014, -1.606), (DRUM + 0.014, -1.68), (DRUM - 0.03, -1.69)], c, Z, sides=144, sharp=math.radians(30))
    turn = np.linspace(0, 2 * math.pi, 49)[:-1]
    ring = np.stack([np.cos(turn), np.sin(turn), 0 * turn], -1)
    rivets(mesh, c + ring * (DRUM + 0.012) - Z * 0.062, ring, 0.0125)
    # The front plate and the door's seat.
    mesh.lathe("paint", [(DRUM - 0.020, 0.0), (0.700, 0.004), (0.694, 0.026), (0.668, 0.030)], c, Z, sides=144, sharp=math.radians(30))
    rivets(mesh, c + ring[::2] * 0.745 + Z * 0.003, Z, 0.012)
    # The door: a shallow dish, its rim turned.
    r = np.linspace(0.655, 0.0, 30)
    dish = 0.030 + 0.115 * (1 - (r / 0.655) ** 2) ** 0.92
    mesh.lathe("paint", np.concatenate([[(0.668, 0.012), (0.667, 0.030), (0.660, 0.036)], np.stack([r, dish + 0.006], -1)]), c, Z, sides=144, sharp=math.radians(60), dent=0.0, seed=2)
    for t in turn[1::4]:
        if math.sin(t) < -0.9:
            continue                    # under the snow that lies in the rim
        d = np.array([math.cos(t), math.sin(t), 0])
        axes = (np.array([-d[1], d[0], 0]), d, Z)
        mesh.box("paint", c + d * 0.683 + Z * 0.036, (0.021, 0.036, 0.011), r=0.006, axes=axes, bends=2)
        mesh.lathe("steel", [(0.0, 0.026), (0.010, 0.026), (0.013, 0.022), (0.013, 0.0)], c + d * 0.690 + Z * 0.046, Z, sides=6)
    dome = lambda x, y: 0.036 + 0.115 * max(1 - (math.hypot(x, y) / 0.655) ** 2, 0) ** 0.92
    # Two strap hinges, broad at the pin and drawn to a point, following the dish.
    for v in (-0.255, 0.255):
        s = np.linspace(-0.70, 0.40, 34)
        half = 0.036 - 0.020 * np.clip((s + 0.70) / 1.10, 0, 1) ** 1.3
        top = np.array([dome(max(x, -0.65), v) for x in s])
        section = np.array([-1, -1, -0.86, -0.5, 0, 0.5, 0.86, 1, 1.0])
        lift = np.array([0.0, 0.013, 0.018, 0.0195, 0.020, 0.0195, 0.018, 0.013, 0.0])
        P = np.stack([np.broadcast_to(s[:, None], (34, 9)), v + half[:, None] * section[None], top[:, None] + lift[None] - 0.001], -1) + c
        mesh.grid("paint", P, P[..., :2], BLACK, out=Z)
        mesh.tube("paint", [c + np.array([-0.715, v - 0.062, 0.046]), c + np.array([-0.715, v + 0.062, 0.046])], 0.019, sides=20)
        mesh.box("paint", c + np.array([-0.742, v, 0.018]), (0.040, 0.052, 0.022), r=0.008)
        rivets(mesh, np.array([[x, v, dome(x, v) + 0.018] for x in (-0.58, -0.40, -0.18, 0.06, 0.28)]) + c, Z, 0.012)
    # The screw that shuts it, its hand wheel and the lever that locks it.
    hub = dome(0, 0)
    mesh.lathe("steel", [(0.0, 0.135), (0.012, 0.133), (0.016, 0.126), (0.016, 0.100), (0.034, 0.096), (0.036, 0.074), (0.024, 0.066), (0.024, 0.040), (0.046, 0.034), (0.050, 0.0)], c + Z * (hub - 0.004), Z, sides=40)
    ring_ = np.linspace(0, 2 * math.pi, 65)
    at = c + Z * (hub + 0.088)
    mesh.tube("steel", at + 0.150 * np.stack([np.cos(ring_), np.sin(ring_), 0 * ring_], -1), 0.0115, sides=16, caps=False)
    for k in range(4):
        a = math.radians(38 + 90 * k)
        d = np.array([math.cos(a), math.sin(a), 0])
        mesh.tube("steel", at + np.outer(np.linspace(0.02, 0.150, 8), d), np.linspace(0.0125, 0.0085, 8), sides=12)
    d = np.array([math.cos(math.radians(-62)), math.sin(math.radians(-62)), 0])
    s = np.linspace(-0.035, 0.115, 16)
    mesh.tube("steel", c + np.outer(s, d) + Z * (hub + 0.122), 0.0085 + 0.0055 * np.exp(-((s - 0.107) / 0.012) ** 2), sides=14)
    # A rail round the top of the face, on five posts.
    t = np.linspace(math.radians(24), math.radians(156), 60)
    rail = c + np.stack([0.905 * np.cos(t), 0.905 * np.sin(t), 0 * t + 0.030], -1)
    rail = np.vstack([rail[0] + np.array([[0.0, -0.10, -0.14]]), rail, rail[-1] + np.array([[0.0, -0.10, -0.14]])])
    mesh.tube("steel", spline(rail[::4], 90), 0.0125, sides=16)
    for a in (28, 59, 121, 152):
        d = np.array([math.cos(math.radians(a)), math.sin(math.radians(a)), 0])
        mesh.lathe("paint", [(0.020, -0.02), (0.013, 0.010), (0.010, 0.050), (0.012, 0.082), (0.019, 0.095), (0.012, 0.112), (0.0, 0.116)], c + d * (DRUM - 0.005) + Z * 0.0 - Z * 0.03 + Z * 0.055, d, sides=20)


def lamp(mesh):
    """The great lamp before the chimney: a drum with a hooded rim and a vent, a silvered
    dish, a ringed lens; it stands on a bracket off the smokebox's top."""
    c = LAMP
    mesh.lathe("paint", [(0.0, -0.470), (0.100, -0.466), (0.205, -0.430), (0.262, -0.360), (0.272, -0.330), (0.272, -0.040), (0.292, -0.030), (0.300, 0.0), (0.300, 0.075), (0.294, 0.086), (0.284, 0.080), (0.280, 0.0), (0.268, -0.012)], c, Z, sides=128, sharp=math.radians(42))
    mesh.lathe("brass", [(0.283, 0.012), (0.283, 0.024), (0.272, 0.030), (0.258, 0.026), (0.256, 0.012)], c, Z, sides=128)
    q = np.linspace(0, 1, 26)
    mesh.lathe("mirror", np.stack([0.256 * q, -0.150 * (1 - q ** 2) + 0.004], -1), c, Z, sides=96, inside=True)
    # The lens: rings cut in thick glass, all of it alight. Its edge is under the brass ring: the
    # dish behind it is so bright that a gap of a hair would glitter.
    r = np.linspace(0, 0.264, 94)
    ridge = 0.030 - 0.10 * r ** 2 + 0.0065 * np.abs(((r * 34) % 1) - 0.5) * step(0.07, 0.09, r)
    lens = Mesh()
    lens.lathe("lens", np.stack([r[::-1], ridge[::-1] - 0.012], -1), [0, 0, 0], Z, sides=96, sharp=math.radians(89))
    write_glb("lens", lens, {"lens": painted(None, None, None, rough=0.12, factor=(0.55, 0.50, 0.42))})
    mesh.lathe("wick", [(0.0, 0.034), (0.020, 0.030), (0.030, 0.012), (0.030, -0.012), (0.020, -0.030), (0.0, -0.034)], c - Z * 0.070, Z, sides=32)
    # Its vent and its bracket.
    mesh.lathe("paint", [(0.085, 0.262), (0.085, 0.305), (0.098, 0.312), (0.098, 0.330), (0.060, 0.352), (0.0, 0.358)], c - Z * 0.19, UP, sides=48)
    for z in (-0.33, -0.05):
        mesh.box("paint", c + np.array([0, -0.300, z]), (0.115, 0.014, 0.036), r=0.006)
        for q in (-1, 1):
            mesh.box("paint", c + np.array([q * 0.10, -0.36, z]), (0.012, 0.085, 0.030), r=0.006)
    snow_on(mesh, [c + np.array([0, 0.262, -0.02]), c + np.array([0, 0.262, -0.09])], 0.22, 0.034, seed=3, every=0.01, across=16)
    a = np.linspace(math.radians(38), math.radians(142), 30)
    z = np.linspace(-0.32, 0.07, 16)
    keep = np.clip(1 - np.abs((a - math.radians(92)) / math.radians(52)) ** 2.6, 0, 1) ** 0.5
    ends = np.clip(1 - np.abs((z + 0.125) / 0.196) ** 5, 0, 1) ** 0.5
    h = 0.272 + 0.012 + (0.034 + 0.016 * noise(a[None] * 5, z[:, None] * 9, seed=5)) * keep[None] * ends[:, None]
    P = c + np.stack([h * np.cos(a)[None], h * np.sin(a)[None], np.broadcast_to(z[:, None], h.shape)], -1)
    mesh.grid("snow", P, P[..., [0, 2]], (1, 1, 1), out=UP)


# ---------------------------------------------------------------- what stands on the beam

def front(mesh, rng):
    """The buffer beam, buffers, hook and chain, pipes, steps, and the plough under them."""
    y = 1.06
    mesh.box("red", [0, y, 0.44], (1.27, 0.205, 0.045), r=0.014, color=RED, cuts=(12, 3, 1), scale=1.0)
    mesh.box("red", [0, y + 0.205, 0.40], (1.27, 0.014, 0.085), r=0.006, color=RED * 0.6)
    for x in (-1.20, -0.52, 0.52, 1.20):
        rivets(mesh, np.array([[x, y + v, 0.485] for v in (-0.15, -0.05, 0.05, 0.15)]), Z, 0.013, "red", RED)
    for s in (-1, 1):
        b = np.array([s * 0.875, y, 0.485])
        mesh.box("paint", b + Z * 0.012, (0.190, 0.165, 0.014), r=0.010)
        rivets(mesh, np.array([b + np.array([q * 0.152, w * 0.128, 0.026]) for q in (-1, 1) for w in (-1, 1)]), Z, 0.017)
        mesh.lathe("paint", [(0.150, 0.0), (0.142, 0.050), (0.120, 0.110), (0.112, 0.235), (0.124, 0.240), (0.124, 0.268), (0.090, 0.272)], b + Z * 0.02, Z, sides=72, sharp=math.radians(35))
        mesh.lathe("steel", [(0.075, 0.250), (0.075, 0.372)], b + Z * 0.02, Z, sides=48)
        u = np.linspace(0, 1, 20)
        mesh.lathe("paint", np.concatenate([[(0.075, 0.370), (0.218, 0.380), (0.226, 0.386), (0.226, 0.402)], np.stack([0.222 * (1 - u), 0.408 + 0.022 * (1 - (1 - u) ** 2)], -1)]), b + Z * 0.02, Z, sides=96, sharp=math.radians(48), color=(1.9, 1.85, 1.8))
        snow_on(mesh, [b + np.array([0, 0.118, 0.06]), b + np.array([0, 0.112, 0.28])], 0.17, 0.055, seed=11 + s, every=0.012, across=14)
        a = np.linspace(math.radians(58), math.radians(120), 9)
        path = b + np.stack([0.222 * np.cos(a), 0.224 * np.sin(a), 0.411 + 0 * a], -1)
        r = 0.021 * np.clip(1 - np.abs(np.linspace(-1, 1, 9)) ** 3, 0.1, 1) * (1 + 0.35 * noise(a * 5 + s * 9, seed=15))
        packed(mesh, path[:-1], path[1:], r[:-1], r[1:], 0.006, 0.006, 15 + s)
    # Hook and screw coupling, hung.
    mesh.box("paint", [0, y, 0.50], (0.085, 0.125, 0.018), r=0.010)
    hook = spline([[0, y, 0.50], [0, y + 0.008, 0.60], [0, y - 0.005, 0.675], [0, y + 0.055, 0.725], [0, y + 0.105, 0.690]], 40)
    mesh.tube("iron", hook, np.linspace(0.036, 0.017, 40), sides=16, color=(0.6, 0.6, 0.6))
    def link(top, long, wide, r, tilt):
        t = np.linspace(0, 2 * math.pi, 49)
        p = np.stack([wide * np.sign(np.cos(t)) * np.abs(np.cos(t)) ** 0.7, -long / 2 + long / 2 * np.sin(t), 0 * t], -1)
        ax = turned(0, tilt, 0)
        mesh.tube("iron", np.asarray(top) + p @ ax, r, sides=12, color=(0.65, 0.62, 0.60), caps=False)
    link([0, y - 0.002, 0.655], 0.26, 0.060, 0.0145, -6)
    link([0, y - 0.44, 0.690], 0.26, 0.060, 0.0145, 5)
    mesh.tube("steel", [[0, y - 0.235, 0.672], [0, y - 0.475, 0.700]], 0.019, sides=16)
    mesh.tube("iron", [[-0.075, y - 0.35, 0.688], [0.10, y - 0.35, 0.688]], 0.010, sides=10, color=(0.6, 0.6, 0.6))
    # Brake hoses: each out of the beam's foot, down, round and back up to its rest.
    for s in (-1, 1):
        x = s * 0.36
        mesh.lathe("steel", [(0.044, 0.0), (0.044, 0.030), (0.034, 0.036), (0.034, 0.070)], [x, y - 0.10, 0.485], Z, sides=6)
        hose = spline([[x, y - 0.10, 0.54], [x, y - 0.115, 0.61], [x - s * 0.01, y - 0.24, 0.655], [x - s * 0.04, y - 0.42, 0.66], [x - s * 0.10, y - 0.49, 0.65], [x - s * 0.15, y - 0.40, 0.62], [x - s * 0.155, y - 0.27, 0.57], [x - s * 0.155, y - 0.20, 0.50]], 70)
        q = np.linspace(0, 1, 70)
        mesh.tube("dark", hose, 0.028 + 0.0018 * np.sin(q * 170), sides=16)
    # Lamp irons and grab rails on the beam.
    for s in (-1, 1):
        rod(mesh, [[s * 1.12, y + 0.21, 0.40], [s * 1.12, y + 0.60, 0.40], [s * 1.10, y + 0.80, 0.33], [s * 1.02, y + 0.86, 0.10]], 0.0125, "steel", 40)
        for k in range(3):
            mesh.box("paint", [s * 1.10, 0.18 + 0.27 * k, 0.24], (0.155, 0.011, 0.115), r=0.005)
            snow_on(mesh, [[s * 1.10 - 0.14, 0.192 + 0.27 * k, 0.25], [s * 1.10 + 0.14, 0.192 + 0.27 * k, 0.25]], 0.18, 0.05, seed=40 + k + s, every=0.02)
        for dz in (-0.11, 0.11):
            mesh.box("paint", [s * 1.255, 0.50, 0.24 + dz], (0.008, 0.36, 0.014), r=0.004)
    plough(mesh)
    # Snow along the beam, over the hook, on the plate behind.
    snow_on(mesh, [[-1.26, y + 0.215, 0.405], [1.26, y + 0.215, 0.405]], 0.185, 0.135, seed=21, every=0.018, across=18, lumps=0.45)
    snow_on(mesh, [[0, y + 0.03, 0.52], [0, y + 0.028, 0.67]], 0.095, 0.05, seed=22, every=0.01)


def plough(mesh):
    """Two curved blades that meet in the middle, packed with what they have thrown."""
    for s in (-1, 1):
        u = np.linspace(0, 1, 220)
        v = np.linspace(0, 1, 110)
        U, V = np.meshgrid(u, v, indexing="ij")
        x = s * (0.012 + 1.26 * U)
        ahead = 0.86 - 0.50 * U ** 1.15
        curl = 0.20 * (1 - np.sin(V * math.pi * 0.5)) + 0.07 * V ** 3
        P = np.stack([x, 0.095 + 0.70 * V * (0.86 + 0.14 * U), ahead + curl - 0.16], -1)
        mesh.grid("paint", P, P[..., :2], BLACK, out=Z)
        edge = P[:, -1] + UP * 0.008
        mesh.tube("paint", edge, 0.013, sides=10)
        mesh.tube("steel", P[:, 0], 0.012, sides=8)
        # Packed snow: clods, big low down and in the fold, small and fewer towards the top.
        rng = np.random.default_rng(61 + s)
        U, V = rng.random(2600) * 0.95 + 0.02, rng.random(2600) ** 1.25 * 0.98
        lies = 0.86 - 1.55 * V + 0.40 * rolling(U * 2.1 + s * 3, V * 0.7, seed=61, octaves=2) + 0.07 * rng.normal(0, 1, 2600).clip(-2, 1.2)
        keep = lies > 0.05
        U, V, lies = U[keep], V[keep], np.clip(lies[keep], 0, 1.1)
        at = lambda U, V: np.stack([s * (0.012 + 1.26 * U), 0.095 + 0.70 * V * (0.86 + 0.14 * U), 0.70 - 0.50 * U ** 1.15 + 0.20 * (1 - np.sin(V * math.pi * 0.5)) + 0.07 * V ** 3], -1)
        r = 0.004 + 0.054 * lies ** 0.8 * rng.uniform(0.6, 1.1, len(U))
        out = np.array([0, 0.012, 0.0]) + Z * (0.046 * lies ** 1.2 - 0.008)[:, None]
        packed(mesh, at(U, V) + out, at(np.clip(U + rng.uniform(-0.03, 0.03, len(U)), 0.02, 0.97), np.clip(V - 0.03, 0, 1)) + out, r, r * rng.uniform(0.7, 1.1, len(U)), 0.0145, 0.010, 63 + s)


def plastered(mesh):
    """Snow driven onto the face: what lodged low in the ring of the door, on the hinges'
    tops, on the lamp's bracket."""
    c = np.array([0.0, AXLE, 0.0])
    rng = np.random.default_rng(81)
    R, A = np.sqrt(rng.uniform(0.40 ** 2, 0.765 ** 2, 2600)), rng.uniform(math.radians(188), math.radians(352), 2600)
    x, y = R * np.cos(A), R * np.sin(A)
    deep = np.clip((-0.660 - 0.26 * x + 0.050 * noise(x * 3.1 + 4, seed=81) + 0.020 * noise(x * 9.0, seed=83) - y) / 0.12, 0, 1) ** 0.6
    keep = deep > 0.02
    R, x, y, deep = R[keep], x[keep], y[keep], deep[keep]
    dome = 0.038 + 0.115 * np.clip(1 - (R / 0.655) ** 2, 0, 1) ** 0.92
    deep = deep * np.clip((np.radians(352) - A[keep]) / 0.55, 0, 1) ** 0.5 * np.clip((A[keep] - np.radians(205)) / 0.55, 0, 1) ** 0.5
    r = np.minimum(0.003 + 0.034 * deep * rng.uniform(0.75, 1.1, len(x)), 0.790 - R)
    P = c + np.stack([x, y, dome - 0.010 + 0.040 * deep], -1)
    packed(mesh, P, P + rng.uniform(-0.012, 0.012, P.shape) * [2, 0.5, 0.5], r, r, 0.0105, 0.010, 83, lumps=0.03)
    for v in (-0.255, 0.255):
        snow_on(mesh, [c + np.array([-0.70, v + 0.030, 0.052]), c + np.array([-0.05, v + 0.020, 0.150])], 0.030, 0.026, seed=int(90 + v * 10), every=0.012, across=8, thin=0.35)
    snow_on(mesh, [LAMP + np.array([-0.11, -0.288, -0.03]), LAMP + np.array([0.11, -0.288, -0.03])], 0.07, 0.035, seed=95, every=0.01)


# ---------------------------------------------------------------- the boiler and all behind

def boiler(mesh, rng, glass):
    c = np.array([0.0, AXLE, 0.0])
    mesh.lathe("sheet", [(DRUM - 0.02, -1.69), (DRUM - 0.02, -5.30)], c, Z, sides=128)
    for z in (-1.72, -2.55, -3.40, -4.25, -5.05):
        mesh.lathe("steel" if z > -1.8 else "sheet", [(DRUM - 0.021, z - 0.030), (DRUM - 0.006, z - 0.028), (DRUM - 0.006, z + 0.028), (DRUM - 0.021, z + 0.030)], c, Z, sides=128)
    # The chimney: a turned base that sits on the drum, a taper, a rolled lip.
    foot = np.array([0.0, AXLE + DRUM - 0.03, CHIMNEY[2]])
    high = CHIMNEY[1] - foot[1]
    mesh.lathe("paint", [(0.345, 0.0), (0.330, 0.030), (0.272, 0.075), (0.232, 0.130), (0.215, 0.200), (0.232, high - 0.12), (0.236, high - 0.085), (0.262, high - 0.070), (0.274, high - 0.045), (0.272, high - 0.012), (0.255, high), (0.232, high - 0.006), (0.222, high - 0.10), (0.215, high - 0.35)], foot, UP, sides=96, sharp=math.radians(70))
    # The dome and the sandbox, with snow only where it is cold.
    for z, r, h, stuff in ((-2.95, 0.335, 0.60, "brass"), (-4.05, 0.300, 0.46, "paint")):
        q = np.linspace(0, math.pi / 2, 22)
        prof = [(r * 1.28, 0.0), (r * 1.18, 0.045), (r * 1.04, 0.10), (r, 0.16)] + [(r * math.cos(a) ** 0.62, 0.16 + (h - 0.16) * math.sin(a)) for a in q[1:]]
        mesh.lathe("paint", prof, [0, AXLE + DRUM - 0.075, z], UP, sides=80, sharp=math.radians(70))
    snow_heap(mesh, [0, AXLE + DRUM - 0.075 + 0.40, -4.05], 0.25, 0.12, seed=4)
    # Safety valves, whistle.
    for dx in (-0.07, 0.07):
        mesh.lathe("brass", [(0.040, 0.0), (0.036, 0.16), (0.045, 0.17), (0.045, 0.19), (0.020, 0.20), (0.012, 0.26), (0.0, 0.262)], [dx, AXLE + DRUM - 0.02, -4.92], UP, sides=32)
    mesh.lathe("brass", [(0.010, 0.0), (0.010, 0.12), (0.030, 0.13), (0.030, 0.15), (0.026, 0.155), (0.026, 0.27), (0.012, 0.285), (0.0, 0.287)], [0.28, AXLE + DRUM - 0.06, -4.98], UP, sides=28)
    for s in (-1, 1):
        # Rails along the boiler on their posts, and a pipe under each.
        rod(mesh, [[s * 0.90, AXLE + 0.36, -0.32], [s * 0.90, AXLE + 0.36, -2.6], [s * 0.90, AXLE + 0.36, -5.25]], 0.014, "steel", 30)
        for z in (-0.55, -1.75, -2.9, -4.1, -5.0):
            mesh.lathe("steel", [(0.016, 0.0), (0.010, 0.02), (0.009, 0.08), (0.019, 0.095), (0.012, 0.115), (0, 0.117)], [s * 0.755, AXLE + 0.29, z], unit([s * 0.93, 0.36, 0]), sides=16)
        rod(mesh, [[s * 0.70, AXLE + 0.46, -5.2], [s * 0.72, AXLE + 0.44, -2.4], [s * 0.735, AXLE + 0.35, -1.55], [s * 0.80, AXLE - 0.05, -1.30], [s * 0.86, 1.62, -1.20], [s * 0.92, 1.20, -1.05]], 0.042, "paint", 70, 18)
        rod(mesh, [[s * 0.845, AXLE - 0.12, -5.2], [s * 0.845, AXLE - 0.14, -2.2], [s * 0.86, AXLE - 0.40, -1.7], [s * 0.95, 1.50, -1.55]], 0.020, "paint", 60)
        # Snow that has slid down the boiler and lodged on the rail's lower side.
        z = np.linspace(-0.2, -5.2, 90)
        a0 = math.radians(66)
        a = a0 + np.linspace(-1, 1, 12)[None] * (0.36 + 0.10 * noise(z * 1.4, s, seed=5))[:, None]
        thick = (0.055 + 0.03 * noise(z * 2.1, s + 3, seed=6))[:, None] * np.clip(1 - np.abs(np.linspace(-1, 1, 12)[None]) ** 2.5, 0, 1) ** 0.5 * step(-0.55, 0.0, noise(z * 0.9, s * 5, seed=7) + 0.35)[:, None]
        rr = DRUM - 0.025 + thick
        P = np.stack([s * rr * np.cos(a), AXLE + rr * np.sin(a), np.broadcast_to(z[:, None], a.shape)], -1)
        mesh.grid("snow", P, P[..., [0, 2]], (1, 1, 1), out=UP)
    # The running plates: up over the cylinders, a drop at the front, a lip along the side.
    for s in (-1, 1):
        line = spline([[s * 1.03, 1.285, 0.36], [s * 1.03, 1.30, 0.18], [s * 1.03, 1.40, 0.02], [s * 1.03, 1.565, -0.14], [s * 1.03, 1.60, -0.36], [s * 1.03, 1.60, -2.6], [s * 1.03, 1.60, -5.3]], 80)
        section = rounded([(-0.29, -0.012), (0.29, -0.012), (0.29, 0.012), (-0.29, 0.012)], 0.005, 3)
        mesh.sweep("paint", section, line, up=UP)
        side_ = rounded([(-0.012, -0.10), (0.012, -0.10), (0.012, 0.018), (-0.012, 0.018)], 0.005, 3)
        mesh.sweep("red", side_, line + X * s * 0.285, up=UP, color=RED * 0.85)
        # Snow where the plate is flat; the slope at its front has shed its own.
        keep = [p for p in line if p[2] < -0.34]
        snow_on(mesh, np.array(keep) + X * s * 0.06 + UP * 0.012, 0.40, 0.095, seed=31 + s, every=0.030, across=18, lumps=0.45, thin=0.15, ends=2.2)
    cylinders(mesh)
    cab(mesh, rng, glass)
    # Frames between the wheels, to stop the light.
    for s in (-1, 1):
        mesh.box("paint", [s * 0.52, 0.98, -2.6], (0.020, 0.34, 3.0), r=0.006)
    mesh.box("dark", [0, 1.35, -3.2], (0.50, 0.20, 2.2), r=0.02)
    mesh.box("paint", [0, 1.555, -0.80], (0.52, 0.375, 0.70), r=0.03)


def cylinders(mesh):
    for s in (-1, 1):
        c = np.array([s * 1.03, 0.92, -0.62])
        mesh.lathe("paint", [(0.0, 0.055), (0.080, 0.055), (0.092, 0.045), (0.100, 0.030), (0.245, 0.024), (0.262, 0.014), (0.302, 0.010), (0.310, 0.0), (0.310, -0.055), (0.292, -0.060), (0.292, -0.640), (0.310, -0.645), (0.310, -0.700), (0.10, -0.71)], c, Z, sides=96, sharp=math.radians(35))
        t = np.linspace(0, 2 * math.pi, 13)[:-1]
        rivets(mesh, c + np.stack([0.284 * np.cos(t), 0.284 * np.sin(t), 0 * t + 0.012], -1), Z, 0.019, "steel", BLACK)
        # The valve chest over it, its rod's cover.
        d = c + np.array([-s * 0.06, 0.42, 0.02])
        mesh.lathe("paint", [(0.0, 0.10), (0.05, 0.10), (0.06, 0.09), (0.06, 0.03), (0.150, 0.026), (0.160, 0.016), (0.160, -0.68), (0.05, -0.69)], d, Z, sides=64, sharp=math.radians(35))
        mesh.box("paint", c + np.array([-s * 0.05, 0.24, -0.33]), (0.17, 0.16, 0.29), r=0.03)
        # The drain cocks, where the steam comes out.
        for z in (0.0, -0.62):
            rod(mesh, [c + np.array([0, -0.30, z - 0.03]), c + np.array([0, -0.40, z - 0.03]), c + np.array([s * 0.02, -0.46, z + 0.05])], 0.016, "steel", 16)


def cab(mesh, rng, glass):
    """The cab: its front with a round window either side of the boiler, a curved roof under
    snow, open sides."""
    z = -5.32
    for s in (-1, 1):
        # The front plate, in strips round the boiler and the window.
        hole, ry, rx = 0.185, 3.02, s * 1.03
        xs = np.linspace(0.30, 1.36, 34)
        for x0, x1 in zip(xs, xs[1:]):
            xm = (x0 + x1) / 2
            low = 1.60 if xm > DRUM - 0.01 else AXLE + math.sqrt(max((DRUM - 0.015) ** 2 - xm ** 2, 0))
            top = 3.86 - 0.62 * (xm / 1.42) ** 2.2
            spans = [(low, top)]
            d = abs(xm - 1.03)
            if d < hole:
                h = math.sqrt(hole ** 2 - d ** 2)
                spans = [(low, ry - h), (ry + h, top)]
            for a, b in spans:
                if b > a:
                    P = np.array([[[s * x0, a, z], [s * x1, a, z]], [[s * x0, b, z], [s * x1, b, z]]])
                    mesh.grid("paint", P, P[..., :2], BLACK, normals=np.broadcast_to(Z, P.shape))
        mesh.lathe("brass", [(hole + 0.028, 0.0), (hole + 0.026, 0.016), (hole + 0.004, 0.018), (hole - 0.008, 0.010), (hole - 0.010, -0.02)], [rx, ry, z], Z, sides=64)
        turn = np.linspace(0, 2 * math.pi, 49)
        disc = np.linspace(0, 1, 5)[:, None, None] * np.stack([np.cos(turn), np.sin(turn), 0 * turn], -1)[None]
        P = np.array([rx, ry, z - 0.012]) + disc * hole
        glass.grid("glass", P, disc[..., :2] * np.array([0.5, 0.5]) + 0.5, (1, 1, 1), wrap=True, normals=np.broadcast_to(Z, P.shape))
        a = np.linspace(math.radians(200), math.radians(340), 24)
        crust = [np.array([rx, ry, z + 0.012]) + np.array([math.cos(t) * (hole - 0.012), math.sin(t) * (hole - 0.012), 0]) for t in a]
        snow_on(mesh, crust, 0.035, 0.045, seed=71 + s, every=0.012, side=Z)
        # Sides.
        mesh.box("paint", [s * 1.375, 2.12, z - 0.98], (0.014, 0.56, 0.96), r=0.006)
        mesh.box("paint", [s * 1.375, 3.02, z - 0.16], (0.014, 0.40, 0.14), r=0.006)
        mesh.box("paint", [s * 1.375, 3.02, z - 1.84], (0.014, 0.40, 0.10), r=0.006)
        mesh.tube("steel", [[s * 1.40, 1.55, z - 1.98], [s * 1.40, 2.75, z - 1.98]], 0.014, sides=12)
        mesh.box("timber", [s * 1.385, 2.70, z - 1.0], (0.035, 0.022, 0.72), r=0.01, color=(0.4, 0.35, 0.3))
    arch = [(-1.46, -0.70), (-1.44, -0.62)] + [(x, -0.62 * abs(x / 1.44) ** 2.2) for x in np.linspace(-1.38, 1.38, 41)] + [(1.44, -0.62), (1.46, -0.70)]
    under = [(x * 0.985, v - 0.022) for x, v in arch[::-1]]
    ring = np.array(arch + under + [arch[0]])
    path = np.array([[0, 3.90, z + 0.28], [0, 3.90, z - 0.8], [0, 3.90, z - 2.16]])
    mesh.sweep("paint", ring, path, up=UP)
    vault_snow(mesh, 1.44, 0.62, 2.2, 3.90, z + 0.28, z - 2.16, 0.17, 12)
    mesh.box("dark", [0, 2.2, z - 2.1], (1.30, 0.62, 0.02), r=0.005)
    mesh.box("dark", [0, 1.55, z - 1.0], (1.34, 0.03, 1.0), r=0.005)
    mesh.lathe("warm", [(0.0, 0.0), (0.16, 0.0)], [0, 1.98, z - 0.55], Z, sides=32)


def vault_snow(mesh, half, drop, power, top, z0, z1, deep, seed):
    """Snow on a curved roof, rounded off at both ends and thin where the roof is steep."""
    q = np.linspace(-0.97, 0.97, 61)
    long = abs(z1 - z0)
    w = np.concatenate([0.22 * (1 - np.cos(np.linspace(0.02, math.pi / 2, 12))), np.linspace(0.24, long - 0.24, max(int(long / 0.07), 4)), long - 0.22 * (1 - np.cos(np.linspace(math.pi / 2, 0.02, 12)))])
    Q, W = np.meshgrid(q, w, indexing="xy")
    ends = np.sqrt(np.clip(1 - (1 - np.clip(np.minimum(W, long - W) / 0.22, 0, 1)) ** 2.4, 0, 1))
    z = z0 - W
    thick = (deep + 0.30 * deep * rolling(Q * 2.2 + seed, z * 0.8, seed=seed, octaves=3)) * np.clip(1 - np.abs(Q / 0.97) ** 5.0, 0, 1) ** 0.5 * ends
    x = Q * half * (1 + 0.03 * ends)
    P = np.stack([x, top - drop * np.abs(Q) ** power + thick - 0.004, z + 0.05 * (1 - ends) * 0], -1)
    mesh.grid("snow", P, P[..., [0, 2]], (1, 1, 1), out=UP)


# ---------------------------------------------------------------- wheels and rods

def wheel(name, r, spokes, weight):
    """art/NAME.glb: a wheel, its axle along x at the origin, its outer face to +x."""
    mesh = Mesh()
    mesh.lathe("steel", [(r - 0.052, -0.062), (r + 0.022, -0.062), (r + 0.026, -0.052), (r + 0.010, -0.034), (r, -0.026), (r - 0.003, 0.062), (r - 0.010, 0.068), (r - 0.052, 0.068)], [0, 0, 0], X, sides=96, sharp=math.radians(35))
    mesh.lathe("red", [(r - 0.050, 0.060), (r - 0.095, 0.052), (r - 0.100, 0.030), (r - 0.100, -0.030), (r - 0.050, -0.050)], [0, 0, 0], X, sides=96, color=RED * 0.55, inside=True)
    mesh.lathe("red", [(0.0, 0.100), (0.052, 0.100), (0.060, 0.092), (0.105, 0.080), (0.118, 0.060), (0.122, -0.05)], [0, 0, 0], X, sides=48, color=RED * 0.5)
    for i in range(spokes):
        a = 2 * math.pi * i / spokes
        d = np.array([0, math.cos(a), math.sin(a)])
        s = np.linspace(0.10, r - 0.080, 9)
        section = rounded([(-0.030, -0.018), (0.030, -0.018), (0.030, 0.018), (-0.030, 0.018)], 0.012, 4)
        mesh.sweep("red", section, np.outer(s, d), up=np.cross(X, d), color=RED * 0.5, sizes=1.25 - 0.45 * (s / r))
    if weight:
        t = np.linspace(math.radians(148), math.radians(212), 24)
        inner = np.stack([0 * t + 0.045, (r - 0.30) * np.cos(t) - 0.0, (r - 0.30) * np.sin(t)], -1)
        outer = np.stack([0 * t + 0.045, (r - 0.075) * np.cos(t), (r - 0.075) * np.sin(t)], -1)
        P = np.stack([inner + X * -0.03, inner, outer, outer + X * -0.03], 1)
        mesh.grid("red", P, P[..., 1:], RED * 0.5)
        mesh.lathe("steel", [(0.0, 0.175), (0.045, 0.172), (0.050, 0.160), (0.050, 0.05)], [0, 0.30, 0], X, sides=32)
    write_glb(name, mesh, {k: v for k, v in {**MATERIALS, "red": PAINT}.items() if k in mesh.parts})


def rods():
    """art/rods.glb: the bar that couples three wheels, its middle pin at the origin."""
    mesh = Mesh()
    section = rounded([(-0.022, -0.052), (0.022, -0.052), (0.022, 0.052), (-0.022, 0.052)], 0.008, 4)
    mesh.sweep("steel", section, [[0, 0, 1.42], [0, 0, 0.7], [0, 0, 0], [0, 0, -0.7], [0, 0, -1.42]])
    for z in (1.42, 0.0, -1.42):
        mesh.lathe("steel", [(0.0, 0.034), (0.060, 0.034), (0.084, 0.026), (0.088, 0.018), (0.088, -0.024)], [0, 0, z], X, sides=40)
    write_glb("rods", mesh, {"steel": STEEL})


# ---------------------------------------------------------------- the tender and the coach

def tender():
    """art/tender.glb: its water tank with rivets, its coal, and the snow on it all."""
    mesh = Mesh()
    rng = np.random.default_rng(3)
    z0, z1 = -7.75, -12.4
    mid, half = (z0 + z1) / 2, (z0 - z1) / 2
    for s in (-1, 1):
        # Its side: four plates, a riveted strap over each joint.
        mesh.box("sheet", [s * 1.33, 2.02, mid], (0.02, 0.62, half), r=0.012)
        for z in np.linspace(z0, z1, 5)[1:-1]:
            mesh.box("sheet", [s * 1.351, 2.02, z], (0.007, 0.60, 0.055), r=0.005)
            y = np.arange(1.50, 2.56, 0.085)
            for dz in (-0.034, 0.034):
                rivets(mesh, np.stack([0 * y + s * 1.358, y, 0 * y + z + dz], -1), [s, 0, 0], 0.010)
        top = [[s * 1.33, 2.64, z0], [s * 1.36, 2.74, (z0 + z1) / 2], [s * 1.33, 2.64, z1]]
        mesh.tube("paint", [[s * 1.335, 2.65, z0], [s * 1.335, 2.65, z1]], 0.020, sides=14)
        for z in np.arange(z0 - 0.06, z1, -0.085):
            rivets(mesh, np.array([[s * 1.35, 1.46, z], [s * 1.35, 2.56, z]]), [s, 0, 0], 0.010)
        snow_on(mesh, [[s * 1.33, 2.662, z0], [s * 1.33, 2.662, z1]], 0.12, 0.09, seed=50 + s, every=0.05)
        for z in (-8.7, -10.1, -11.5):
            mesh.lathe("steel", [(0.46, -0.05), (0.47, 0.05), (0.41, 0.055)], [s * 0.76, 0.46, z], [s, 0, 0], sides=64)
            mesh.lathe("paint", [(0.41, 0.04), (0.12, 0.02), (0.10, 0.07), (0, 0.07)], [s * 0.76, 0.46, z], [s, 0, 0], sides=48)
        mesh.box("paint", [s * 1.02, 0.86, mid], (0.02, 0.24, half - 0.1), r=0.01)
    mesh.box("paint", [0, 2.02, z0], (1.33, 0.62, 0.02), r=0.012)
    mesh.box("paint", [0, 2.02, z1], (1.33, 0.62, 0.02), r=0.012)
    mesh.box("dark", [0, 1.32, mid], (1.30, 0.06, half), r=0.01)
    mesh.box("dark", [0, 2.30, mid], (1.31, 0.02, half), r=0.01)
    # Coal: a heap of lumps, snow in its hollows.
    x, z = np.meshgrid(np.linspace(-1.28, 1.28, 90), np.linspace(z0 - 0.02, z1 + 0.02, 150), indexing="xy")
    n = np.abs(noise(x * 9, z * 9, seed=5)) + 0.5 * np.abs(noise(x * 21, z * 21, seed=6))
    y = 2.42 + 0.50 * np.exp(-((z - z0 + 1.7) / 1.5) ** 2) * (1 - (x / 1.5) ** 2) + 0.12 * n
    P = np.stack([x, y, z], -1)
    mesh.grid("coal", P, P[..., [0, 2]], (1, 1, 1), out=UP)
    Q = np.stack([x, 2.47 + 0.50 * np.exp(-((z - z0 + 1.7) / 1.5) ** 2) * (1 - (x / 1.5) ** 2) + 0.05 * rolling(x * 1.5, z * 1.5, seed=8), z], -1)
    mesh.grid("snow", Q, Q[..., [0, 2]], (1, 1, 1), out=UP)
    write_glb("tender", mesh, {k: v for k, v in MATERIALS.items() if k in mesh.parts})


def coach():
    """art/coach.glb: a short wooden coach, twelve metres, its lamps lit; art/coach_glass.glb
    its windows."""
    mesh, glass = Mesh(), Mesh()
    rng = np.random.default_rng(9)
    long, half = 11.4, 1.36
    green = np.array([0.30, 0.10, 0.075])
    pitch = 1.42
    count = 7
    first = -(long - pitch * count) / 2
    for s in (-1, 1):
        # Below the windows, above them, and the posts between, all of boards.
        for i in range(int(long / 0.115)):
            z = -(i + 0.5) * long / int(long / 0.115)
            plank(mesh, rng, [s * half, 1.70, z], UP, [0, 0, -s], [s, 0, 0], 0.92, 0.112, 0.02, green * rng.uniform(0.85, 1.1), rows=3, warp=0.3, tops=4)
        for i in range(count + 1):
            z = first - i * pitch
            mesh.box("timber", [s * (half + 0.004), 2.62, z], (0.028, 0.48, 0.17), r=0.012, color=green * 1.1)
        for i in range(count):
            z = first - (i + 0.5) * pitch
            mesh.box("timber", [s * (half + 0.012), 2.62, z], (0.018, 0.48, 0.020), r=0.006, color=green * 0.8)
            mesh.box("timber", [s * (half + 0.010), 2.90, z], (0.016, 0.018, pitch / 2 - 0.16), r=0.006, color=green * 0.8)
            u, v = np.meshgrid(np.linspace(-1, 1, 3), np.linspace(0, 1, 3), indexing="ij")
            P = np.stack([np.full(u.shape, s * (half + 0.027)), 2.17 + 0.92 * v, z - u * s * (pitch / 2 - 0.16)], -1)
            glass.grid("glass", P, np.stack([u * 0.5 + 0.5, v], -1), (1, 1, 1), normals=np.broadcast_to([s, 0, 0], P.shape))
            snow_on(mesh, [[s * (half + 0.028), 2.17, z + pitch / 2 - 0.18], [s * (half + 0.028), 2.17, z - pitch / 2 + 0.18]], 0.05, 0.045, seed=100 + i, every=0.04, across=8)
        mesh.box("timber", [s * (half + 0.018), 2.150, -long / 2], (0.030, 0.022, long / 2), r=0.010, color=green * 0.8)
        mesh.box("timber", [s * (half + 0.006), 3.18, -long / 2], (0.026, 0.085, long / 2), r=0.012, color=green)
        mesh.box("paint", [s * 1.12, 1.14, -long / 2], (0.03, 0.12, long / 2), r=0.01)
        mesh.box("timber", [s * 1.42, 0.80, -long / 2], (0.16, 0.022, long / 2 - 0.4), r=0.010, color=(0.4, 0.35, 0.3))
        snow_on(mesh, [[s * 1.42, 0.822, -0.45], [s * 1.42, 0.822, -long + 0.45]], 0.30, 0.07, seed=60 + s, every=0.05)
        for z in (-1.7, -3.3, -8.1, -9.7):
            mesh.lathe("steel", [(0.44, -0.05), (0.45, 0.05), (0.39, 0.055)], [s * 0.76, 0.44, z], [s, 0, 0], sides=48)
            mesh.lathe("paint", [(0.39, 0.04), (0.12, 0.02), (0.10, 0.07), (0, 0.07)], [s * 0.76, 0.44, z], [s, 0, 0], sides=40)
    for z in (-0.02, -long + 0.02):
        mesh.box("timber", [0, 2.24, z], (half, 1.02, 0.03), r=0.012, color=green)
    mesh.box("dark", [0, 1.24, -long / 2], (half, 0.04, long / 2), r=0.01)
    arch = [(x, -0.52 * abs(x / 1.46) ** 2.4) for x in np.linspace(-1.46, 1.46, 41)]
    ring = np.array(arch + [(x * 0.99, v - 0.03) for x, v in arch[::-1]] + [arch[0]])
    mesh.sweep("paint", ring, np.array([[0, 3.78, 0.12], [0, 3.78, -long / 2], [0, 3.78, -long - 0.12]]), up=UP)
    vault_snow(mesh, 1.46, 0.52, 2.4, 3.78, 0.12, -long - 0.12, 0.20, 33)
    write_glb("coach", mesh, {**{k: v for k, v in MATERIALS.items() if k in mesh.parts}, "planks": PLANKS})
    write_glb("coach_glass", glass, {"glass": painted(None, None, None, rough=0.2, factor=(0.03, 0.03, 0.03))})


def engine():
    """art/engine.glb and art/cab_glass.glb."""
    mesh, glass = Mesh(), Mesh()
    rng = np.random.default_rng(2)
    face(mesh, rng)
    lamp(mesh)
    front(mesh, rng)
    plastered(mesh)
    boiler(mesh, rng, glass)
    write_glb("cab_glass", glass, {"glass": painted(None, None, None, rough=0.2, factor=(0.03, 0.03, 0.03))})
    glow = lambda color, strength: painted(None, None, None, rough=0.4, factor=(0.5, 0.4, 0.3), emissiveFactor=color, extensions={"KHR_materials_emissive_strength": {"emissiveStrength": strength}})
    write_glb("engine", mesh, {**MATERIALS, "red": painted("rust.jpg", "paint_n.jpg", "paint_s.jpg"), "warm": glow([1.0, 0.46, 0.15], 1.1), "wick": glow([1.0, 0.80, 0.52], 90.0),
                               "mirror": painted(None, None, None, rough=0.22, metal=1.0, factor=(0.9, 0.88, 0.82), emissiveFactor=[1.0, 0.76, 0.46], extensions={"KHR_materials_emissive_strength": {"emissiveStrength": 7.0}})})


def make_train():
    engine()
    wheel("wheel", 0.66, 14, True)
    wheel("pony", 0.42, 10, False)
    rods()
    tender()
    coach()


if __name__ == "__main__":
    make_train()
