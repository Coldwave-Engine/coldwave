"""The halt itself, for the film "The snow halt": board walls on a stone foot, two windows
and a door, a roof under half a metre of snow with icicles along its eave, a bench, the
lamp over the platform and the post it hangs from, and what somebody left standing there.

The lamp is a model of its own, its hook at the origin, so that it can swing.
"""

import math
import os

import numpy as np

from kit import ART, IRON, PLANKS, SCAN, SNOW, TIMBER, UP, X, Y, Z, Mesh, hashed, noise, packed, painted, plank, png, pole, rolling, rounded, snow_heap, snow_on, srgb, step, timber, turned, unit, write_glb
from land import BACK, DOOR, GABLE, WALL, height

FLOOR = 0.10
EAVE = 2.98                  # the wall's top along the platform
LEFT = -7.60                 # the wall away from the platform, x
RIDGE_X = (WALL + LEFT) / 2
RISE = 0.86                  # the roof's slope
OVER = 0.95                  # how far the roof stands out over the platform
VERGE = 0.62                 # and past the end that faces us
OAK = np.array([0.72, 0.555, 0.42])
DARK = np.array([0.42, 0.31, 0.235])

# Windows: (where: "end" or "side", its middle along the wall, sill, half width, height).
PANES = np.array([0.0, 0.0, -12.0])
WINDOWS = [("end", -4.30, 0.98, 0.50, 1.22), ("side", -7.72, 0.98, 0.48, 1.22), ("side", -11.65, 0.98, 0.48, 1.22)]
DOOR_HALF = 0.48
DOOR_TOP = 2.16


def roof_y(x):
    return EAVE + 0.10 + RISE * (abs(WALL - RIDGE_X) - np.abs(np.asarray(x, float) - RIDGE_X))


def frame_of(where):
    """A wall's own axes: along it, up, out of it; and the place its 0 is at."""
    if where == "end":
        return X, UP, Z, np.array([0.0, 0.0, GABLE])
    return -Z, UP, X, np.array([WALL, 0.0, 0.0])


# ---------------------------------------------------------------- walls

def boards(mesh, rng, where, a, b, holes, top):
    """Upright boards with a narrow batten over every joint, from `a` to `b` along a wall,
    each cut off at `top(along)` and round the holes."""
    right, up, out, zero = frame_of(where)
    at = a
    joints = []
    while at < b - 0.05:
        wide = min(rng.uniform(0.150, 0.195), b - at)
        mid = at + wide / 2
        high = float(top(mid))
        spans = [(FLOOR - 0.03, high)]
        for h0, h1, y0, y1 in holes:
            if mid + wide * 0.35 > h0 and mid - wide * 0.35 < h1:
                spans = [s for lo, hi in spans for s in ((lo, min(hi, y0)), (max(lo, y1), hi)) if s[1] - s[0] > 0.03]
        tone = OAK * rng.uniform(0.74, 1.12) * np.array([1.0, rng.uniform(0.95, 1.02), rng.uniform(0.90, 1.02)])
        for lo, hi in spans:
            centre = zero + right * mid + up * (lo + hi) / 2 + out * (0.022 + rng.uniform(-0.002, 0.003))
            plank(mesh, rng, centre, up, -right, out, hi - lo, wide - rng.uniform(0.002, 0.006), 0.024, tone, rows=max(int((hi - lo) / 0.22), 3), warp=0.8)
        joints.append(at + wide)
        at += wide
    for at in joints[:-1]:
        high = float(top(at))
        spans = [(FLOOR - 0.03, high)]
        for h0, h1, y0, y1 in holes:
            if at + 0.02 > h0 and at - 0.02 < h1:
                spans = [s for lo, hi in spans for s in ((lo, min(hi, y0)), (max(lo, y1), hi)) if s[1] - s[0] > 0.03]
        tone = OAK * rng.uniform(0.80, 1.10)
        for lo, hi in spans:
            plank(mesh, rng, zero + right * at + up * (lo + hi) / 2 + out * 0.044, up, -right, out, hi - lo, rng.uniform(0.044, 0.052), 0.022, tone, rows=max(int((hi - lo) / 0.3), 3), warp=0.5, tops=5)


def window(mesh, rng, where, mid, sill, half, tall):
    """A window: casing, sill, sash bars, panes; snow on the sill and in the corners."""
    right, up, out, zero = frame_of(where)
    at = lambda u, v, w=0.0: zero + right * (mid + u) + up * (sill + v) + out * w
    tone = DARK * 0.82
    for q in (-1, 1):
        plank(mesh, rng, at(q * (half + 0.055), tall / 2, 0.062), up, -right, out, tall + 0.02, 0.105, 0.040, tone, rows=7, warp=0.4)
    plank(mesh, rng, at(0, tall + 0.062, 0.066), right, up, out, 2 * half + 0.30, 0.125, 0.044, tone, rows=8, warp=0.4)
    mesh.box("timber", at(0, tall + 0.140, 0.075), (half + 0.19, 0.016, 0.062), r=0.008, axes=(right, up, out), color=tone, scale=1.0)
    snow_on(mesh, [at(-half - 0.18, tall + 0.154, 0.078), at(half + 0.18, tall + 0.154, 0.078)], 0.13, 0.075, seed=int(rng.integers(999)), every=0.02, across=12)
    mesh.box("timber", at(0, -0.030, 0.085), (half + 0.15, 0.024, 0.085), r=0.010, axes=(right, up, out), color=tone, scale=1.0)
    snow_on(mesh, [at(-half - 0.13, -0.008, 0.098), at(half + 0.13, -0.008, 0.098)], 0.150, 0.115, seed=int(rng.integers(999)), every=0.015, across=16, lumps=0.30)
    # Reveal, and the sash set back in it.
    for q in (-1, 1):
        mesh.box("timber", at(q * (half - 0.004), tall / 2, 0.012), (0.012, tall / 2, 0.055), r=0.003, axes=(right, up, out), color=tone * 0.8, bends=1)
        mesh.box("timber", at(q * (half - 0.036), tall / 2, 0.004), (0.028, tall / 2, 0.020), r=0.006, axes=(right, up, out), color=tone)
    for v, h in ((0.030, 0.034), (tall - 0.028, 0.030), (tall * 0.52, 0.020)):
        mesh.box("timber", at(0, v, 0.006), (half - 0.03, h, 0.020), r=0.006, axes=(right, up, out), color=tone)
    mesh.box("timber", at(0, tall / 2, 0.004), (0.014, tall / 2, 0.015), r=0.005, axes=(right, up, out), color=tone)
    for v in (tall * 0.76,):
        mesh.box("timber", at(0, v, 0.003), (half - 0.03, 0.011, 0.013), r=0.004, axes=(right, up, out), color=tone)
    # Snow in the sash's lower corners, blown up against each bar, more on one side.
    for u0, u1, v0 in ((-half + 0.06, -0.012, 0.064), (0.012, half - 0.06, 0.064), (-half + 0.06, -0.012, tall * 0.52 + 0.020), (0.012, half - 0.06, tall * 0.52 + 0.020)):
        u = np.linspace(u0 - 0.004, u1 + 0.004, 22)
        r = 0.0095 + 0.004 * np.exp(-((u - u0) / 0.06) ** 2) + 0.013 * np.exp(-((u1 - u) / 0.11) ** 2) + 0.0015 * noise(u * 14, v0 * 9, seed=5)
        path = np.stack([at(uu, v0 + 1.5 * (rr - 0.0095), 0.004) for uu, rr in zip(u, r)])
        packed(mesh, path[:-1], path[1:], r[:-1], r[1:], 0.0055, 0.007, 5, lumps=0.02)


def panes(mesh, where, mid, sill, half, tall):
    """The glass of a window, with a thin frost grown in from its edges, one sheet: u and v
    run 0 to 1 over it. They stand in their file at PANES: a see-through thing is drawn by
    where it stands, and these have the steam before them."""
    right, up, out, zero = frame_of(where)
    u, v = np.meshgrid(np.linspace(-1, 1, 5), np.linspace(0, 1, 5), indexing="ij")
    P = zero + right * (mid + u * (half - 0.03))[..., None] + up * (sill + 0.02 + v * (tall - 0.04))[..., None] - out * 0.004
    mesh.grid("glass", P - PANES, np.stack([u * 0.5 + 0.5, v], -1), (1, 1, 1), normals=np.broadcast_to(out, P.shape), flip=False)


def door(mesh, rng):
    right, up, out, zero = frame_of("side")
    mid = -DOOR
    at = lambda u, v, w=0.0: zero + right * (mid + u) + up * v + out * w
    tone = np.array([0.115, 0.165, 0.150]) * 1.35     # an old green paint
    for i in range(6):
        u = (i - 2.5) * 0.158
        plank(mesh, rng, at(u, 1.09, -0.010 + rng.uniform(-0.002, 0.002)), up, -right, out, 2.02, 0.152, 0.03, tone * rng.uniform(0.85, 1.1), rows=10, warp=0.5)
    for v in (0.42, 1.08, 1.80):
        plank(mesh, rng, at(0, v, 0.014), right, up, out, 0.92, 0.12, 0.026, tone * 0.9, rows=6, warp=0.4)
    for q in (-1, 1):
        plank(mesh, rng, at(q * (DOOR_HALF + 0.055), 1.12, 0.062), up, -right, out, 2.14, 0.11, 0.05, DARK * 0.85, rows=8, warp=0.4)
        mesh.box("timber", at(q * DOOR_HALF, 1.10, 0.010), (0.014, 1.06, 0.06), r=0.004, axes=(right, up, out), color=DARK * 0.7, bends=1)
    plank(mesh, rng, at(0, DOOR_TOP + 0.075, 0.066), right, up, out, 2 * DOOR_HALF + 0.30, 0.14, 0.05, DARK * 0.85, rows=8, warp=0.4)
    snow_on(mesh, [at(-0.62, DOOR_TOP + 0.143, 0.070), at(0.62, DOOR_TOP + 0.143, 0.070)], 0.085, 0.060, seed=88, every=0.02)
    mesh.box("iron", at(0.36, 1.04, 0.032), (0.022, 0.085, 0.006), r=0.004, axes=(right, up, out), color=(0.7, 0.7, 0.7))
    mesh.tube("iron", [at(0.36, 1.06, 0.03), at(0.36, 1.06, 0.075), at(0.352, 1.06, 0.088), at(0.24, 1.055, 0.090)], 0.009, sides=12, color=(0.9, 0.85, 0.7))
    for v in (0.42, 1.80):
        mesh.box("iron", at(-0.20, v, 0.030), (0.24, 0.018, 0.004), r=0.003, axes=(right, up, out), color=(0.6, 0.6, 0.6), bends=1)
    # The sill: a worn stone step under the snow.
    mesh.box("iron", at(0, 0.075, 0.16), (0.62, 0.075, 0.20), r=0.02, axes=(right, up, out), color=(1.3, 1.35, 1.4), scale=0.8)


# ---------------------------------------------------------------- the roof

def make_roof(mesh, rng):
    """Rafters, their feet carved round, a board lining, brackets, and the snow on top."""
    reach = WALL + OVER
    front, back = GABLE + VERGE, BACK - VERGE
    # The lining seen from under the eave.
    slope = math.atan(RISE)
    down = unit(np.array([1.0, -RISE, 0.0]))
    n_under = unit(np.array([-RISE, -1.0, 0.0]))
    for side in (1, -1):
        way = down * np.array([side, 1, 1])
        under = n_under * np.array([side, 1, 1])
        long = (abs(WALL - RIDGE_X) + OVER) / math.cos(slope)
        count = 26 if side == 1 else 12
        for i in range(count):
            wide = long / count
            c = np.array([RIDGE_X, float(roof_y(RIDGE_X)), 0]) + way * ((i + 0.5) * wide) + np.array([0, 0, (front + back) / 2])
            plank(mesh, rng, c, -Z, way, under, front - back - rng.uniform(0, 0.03), wide - 0.004, 0.022, DARK * rng.uniform(0.7, 1.0), rows=14, warp=0.6)
        z = front - 0.09
        while z > back:
            a = np.array([RIDGE_X, float(roof_y(RIDGE_X)) - 0.075, z])
            b = a + way * (long - 0.03)
            timber(mesh, rng, a, b, 0.085, 0.125, tone=DARK * rng.uniform(0.75, 1.0), up=np.array([0, 1, 0]), rows=10, crooked=0.004)
            z -= 0.62
        # Fascia along the eave, and the two boards up the verge.
        eave = np.array([RIDGE_X, float(roof_y(RIDGE_X)) + 0.02, 0]) + way * (long + 0.012)
        plank(mesh, rng, eave + np.array([0, -0.045, (front + back) / 2]), -Z, UP, np.array([side, 0, 0.0]), front - back + 0.02, 0.150, 0.028, DARK * 0.9, rows=26, warp=0.7)
        mid = np.array([RIDGE_X, float(roof_y(RIDGE_X)) - 0.03, front + 0.014]) + way * long / 2
        plank(mesh, rng, mid, way * side, unit(np.cross(Z, way * side)), Z, long + 0.06, 0.185, 0.030, DARK * 0.95, rows=22, warp=0.7)
        plank(mesh, rng, mid + UP * 0.050 + Z * 0.022, way * side, unit(np.cross(Z, way * side)), Z, long + 0.06, 0.085, 0.024, DARK * 0.8, rows=22, warp=0.6)
    # Brackets under the eave, from the wall out to a purlin.
    purlin_x = WALL + OVER - 0.17
    y = float(roof_y(purlin_x)) - 0.225
    timber(mesh, rng, [purlin_x, y, front - 0.04], [purlin_x, y, back], 0.12, 0.13, tone=DARK * 0.9, rows=16)
    for z in (GABLE - 0.16, -8.72, -10.55, BACK + 0.2):
        timber(mesh, rng, [WALL + 0.02, y - 0.02, z], [purlin_x + 0.10, y - 0.02, z], 0.105, 0.115, tone=DARK * 1.4, rows=6)
        way = spline_brace(np.array([WALL + 0.06, y - 0.50, z]), np.array([WALL + 0.52, y - 0.07, z]))
        section = rounded([(-0.045, -0.05), (0.045, -0.05), (0.045, 0.05), (-0.045, 0.05)], 0.012, 4)
        mesh.sweep("timber", section, way, color=DARK * 1.45, up=Z)
        timber(mesh, rng, [WALL + 0.055, y - 0.62, z], [WALL + 0.055, y + 0.05, z], 0.10, 0.085, tone=DARK * 0.95, up=X, rows=6)
    # Wall plate and corner posts.
    timber(mesh, rng, [WALL + 0.035, EAVE - 0.02, GABLE + 0.03], [WALL + 0.035, EAVE - 0.02, BACK], 0.10, 0.14, tone=DARK * 0.9, rows=12)
    timber(mesh, rng, [WALL + 0.012, 0.02, GABLE + 0.012], [WALL + 0.012, EAVE + 0.06, GABLE + 0.012], 0.135, 0.135, tone=DARK * 1.5, up=Z, rows=10, r=0.016)
    roof_snow(mesh, front, back)


def spline_brace(a, b):
    s = np.linspace(0, 1, 14)[:, None]
    bow = np.array([-(b - a)[1], (b - a)[0], 0]) * 0.05
    return a + (b - a) * s + bow * (4 * s * (1 - s))


def roof_snow(mesh, front, back):
    """The snow on the roof, one skin: over the ridge, out past the eave where it curls down
    and rounds off, and rounded at the verge."""
    reach = abs(WALL - RIDGE_X) + OVER
    long = reach
    zs = np.concatenate([[0.0], 0.42 * (1 - np.cos(np.linspace(0.05, math.pi / 2, 16))), np.linspace(0.45, front - back - 0.45, 150)[1:-1], front - back - 0.42 * (1 - np.cos(np.linspace(math.pi / 2, 0.05, 10))), [front - back]])
    depth0 = 0.42
    # Across: q from the ridge out to the lip and round under it.
    q = np.concatenate([np.linspace(0, 0.86, 46), 0.86 + 0.14 * np.sin(np.linspace(0, math.pi / 2, 22))[1:]])
    rows = []
    for side in (1, -1):
        U, W = np.meshgrid(q, zs, indexing="xy")
        z = front + 0.045 - W
        x_out = U * (long + 0.10)
        wave = 0.10 * rolling(z * 0.55, x_out * 0.6, seed=51 + side, octaves=2) + 0.007 * noise(z * 1.1, x_out * 1.4, seed=55 + side)
        lip = 0.07 * rolling(z * 0.45, seed=58 + side, octaves=2) + 0.006 * noise(z * 2.1, seed=59)
        depth = depth0 + wave
        # Round at the eave: the thickness falls to nothing in a quarter circle that hangs.
        edge = np.clip((U - 0.86) / 0.14, 0, 1)
        thick = depth * np.sqrt(np.clip(1 - edge ** 2.3, 0, 1))
        ends = np.minimum(W, (front - back) - W)
        verge = np.sqrt(np.clip(1 - (1 - np.clip(ends / 0.42, 0, 1)) ** 2.3, 0, 1))
        thick = thick * verge
        x_out = x_out + lip * step(0.80, 1.0, U) + 0.05 * edge
        base = float(roof_y(RIDGE_X)) + 0.045 - RISE * x_out
        # The ridge is softened over.
        soft = 0.20 * np.exp(-(x_out / 0.55) ** 2)
        y = base - soft + thick - 0.075 * edge ** 2 * verge
        P = np.stack([RIDGE_X + side * x_out, y, z + 0.05 * (1 - verge) * np.sign(W - (front - back) / 2) * -1], -1)
        mesh.grid("snow", P, P[..., [0, 2]], (1, 1, 1), out=UP)
        # Its underside at the lip, in shadow, back to the boards.
        under = []
        for k, t in enumerate(np.linspace(0, 1, 6)):
            R = P[:, -1].copy()
            back_to = np.stack([np.full(len(zs), RIDGE_X + side * (long - 0.05)), np.full(len(zs), float(roof_y(RIDGE_X)) + 0.030 - RISE * (long - 0.05)), z[:, -1]], -1)
            under.append(R + (back_to - R) * t + UP * (-0.012 * math.sin(math.pi * t)))
        mesh.grid("snow", np.stack(under, 1), np.zeros((len(zs), 6, 2)), (0.92, 0.95, 1.0), out=-UP)


def icicles(mesh, rng):
    """Icicles along the eave over the platform: many small, a few as long as an arm."""
    out = abs(WALL - RIDGE_X) + OVER
    x0 = RIDGE_X + out + 0.055
    y0 = float(roof_y(RIDGE_X)) - RISE * out - 0.005
    z = GABLE + VERGE - 0.10
    while z > BACK - 0.4:
        # None at the far end, which is lost in the snow and the steam: they would hang in the air.
        crowd = (0.5 + 0.5 * float(noise(z * 1.25, seed=64))) * float(step(-11.6, -10.2, z))
        z -= rng.uniform(0.022, 0.085) * (1.9 - 1.3 * crowd)
        long = 0.06 + rng.random() ** 2.0 * (0.14 + 0.62 * crowd ** 1.5)
        if crowd < 0.10:
            continue
        r = 0.0075 + 0.027 * long ** 0.8
        s = np.linspace(0, 1, 26)
        lean = np.array([rng.normal(0, 0.012), 0, rng.normal(0, 0.012)])
        path = np.array([x0 + rng.normal(0, 0.012), y0 + 0.025, z]) + np.outer(s * (long + 0.025), [0, -1, 0]) + np.outer(s ** 2 * long, lean)
        ripple = 1 + 0.10 * np.sin(s * long / 0.011 + rng.random() * 6) * np.minimum(s * 3, 1)
        radius = r * (1 - s) ** 0.72 * ripple + 0.0012 * (1 - s ** 6)
        radius[0] *= 1.8
        radius[1] *= 1.3
        mesh.tube("ice", path, radius, sides=12, caps=False)


# ---------------------------------------------------------------- the chimney, the bench, the bag

def chimney(mesh, rng):
    x, z = RIDGE_X + 0.75, -10.6
    y0 = float(roof_y(x)) - 0.2
    for k in range(17):
        y = y0 + 0.075 * k
        turn = (k % 2) * 0.5
        for i in range(12):
            t = (i + turn) / 12 * 4
            side, along = int(t) % 4, t - int(t)
            c = np.array([[-0.24 + 0.48 * along, 0.24], [0.24, 0.24 - 0.48 * along], [0.24 - 0.48 * along, -0.24], [-0.24, -0.24 + 0.48 * along]][side])
            axes = (X, UP, Z) if side % 2 == 0 else (-Z, UP, X)
            shade = np.array([0.42, 0.24, 0.18]) * rng.uniform(0.6, 1.15) * (1 - 0.35 * step(12, 17, k))
            mesh.box("iron", [x + c[0], y, z + c[1]], (0.078, 0.032, 0.05), r=0.007, axes=axes, color=shade * 1.8, bends=1)
    mesh.box("iron", [x, y0 + 0.62, z], (0.225, 0.68, 0.225), r=0.01, color=(0.5, 0.5, 0.5), bends=1)
    mesh.box("iron", [x, y0 + 1.31, z], (0.33, 0.035, 0.33), r=0.015, color=(0.8, 0.8, 0.8))
    snow_on(mesh, [[x - 0.32, y0 + 1.34, z + 0.27], [x + 0.32, y0 + 1.34, z + 0.27]], 0.14, 0.11, seed=9, every=0.02)
    snow_on(mesh, [[x + 0.27, y0 + 1.34, z + 0.32], [x + 0.27, y0 + 1.34, z - 0.32]], 0.14, 0.10, seed=10, every=0.02)
    return x, y0 + 1.36, z


def bench(mesh, rng):
    """A plank bench against the wall between the end window's corner and the side window."""
    x = WALL + 0.34
    z0, z1 = -6.95, -8.60
    seat = 0.47
    for z in (z0 - 0.16, z1 + 0.16):
        for dx in (-0.15, 0.17):
            timber(mesh, rng, [x + dx, 0.02, z], [x + dx * 0.94, seat - 0.035, z], 0.062, 0.062, tone=DARK * 1.1, up=Z, rows=4)
        timber(mesh, rng, [x - 0.19, seat - 0.065, z], [x + 0.21, seat - 0.065, z], 0.055, 0.07, tone=DARK, rows=3)
        timber(mesh, rng, [x - 0.18, seat - 0.03, z], [x - 0.27, 0.93, z], 0.055, 0.05, tone=DARK, up=Z, rows=4)
    for dx in (-0.135, 0.0, 0.135):
        plank(mesh, rng, np.array([x + dx + 0.01, seat, (z0 + z1) / 2]), -Z, X, UP, abs(z1 - z0), 0.125, 0.032, DARK * 1.15, rows=12, warp=0.8)
    for y in (0.66, 0.84):
        plank(mesh, rng, np.array([x - 0.20 - (y - 0.47) * 0.19, y, (z0 + z1) / 2]), -Z, UP, unit(np.array([1, 0.19, 0])), abs(z1 - z0), 0.11, 0.026, DARK * 1.1, rows=12, warp=0.8)
    snow_on(mesh, [[x + 0.02, seat - 0.004, z0 + 0.015], [x + 0.02, seat - 0.004, z1 - 0.015]], 0.40, 0.125, seed=33, every=0.022, across=26, lumps=0.26)
    snow_on(mesh, [[x - 0.277, 0.893, z0], [x - 0.277, 0.893, z1]], 0.048, 0.052, seed=34, every=0.02)


def bag(mesh, rng):
    """A travelling case, stood by the lamp's post by somebody who went in to get warm."""
    axes = turned(-17, 0, 2)
    c = np.array([-0.86, 0.0, -5.62])
    c[1] = float(height(np.array([c[0]]), np.array([c[2]]), False)[0]) - 0.052 + 0.170
    a, b, d = axes
    leather = np.array([0.33, 0.135, 0.055])

    def soft(P, N):
        q = (P - c)
        return P + N * (0.006 * noise(q @ a * 7 + 3, q @ b * 7, q @ d * 7, seed=4))[..., None]

    mesh.box("leather", c, (0.235, 0.165, 0.078), r=0.026, axes=axes, color=leather, scale=2.0, bends=6, cuts=(26, 18, 8), push=soft)
    mesh.box("leather", c + d * 0.004, (0.243, 0.173, 0.010), r=0.006, axes=axes, color=leather * 0.55, scale=2.0, bends=2)
    for u in (-0.140, 0.140):
        mesh.box("leather", c + a * u, (0.016, 0.1735, 0.0880), r=0.026, axes=axes, color=leather * 1.55, scale=3.0, bends=5)
        mesh.box("brass", c + a * u + d * 0.0885 + b * 0.080, (0.012, 0.017, 0.004), r=0.003, axes=axes, bends=2)
    for u in (-1, 1):
        for v in (-1, 1):
            mesh.box("leather", c + a * u * 0.216 + b * v * 0.146, (0.024, 0.024, 0.0812), r=0.022, axes=axes, color=leather * 0.7, scale=3.0, bends=4)
    s = np.linspace(0, math.pi, 22)
    grip = c + b * 0.163 + np.outer(np.cos(s) * 0.062, a) + np.outer(np.sin(s) ** 0.7 * 0.045, b)
    mesh.tube("leather", grip, 0.0095 + 0.003 * np.sin(s), sides=14, color=leather * 0.5)
    for u in (-1, 1):
        mesh.lathe("brass", [(0.0, -0.004), (0.013, -0.003), (0.015, 0.002), (0.011, 0.006), (0.0, 0.008)], c + b * 0.167 + a * u * 0.064, b, sides=20)
    snow_on(mesh, [c + b * 0.162 - a * 0.228 - d * 0.010, c + b * 0.162 + a * 0.228 - d * 0.010], 0.140, 0.050, seed=71, every=0.010, across=20, lumps=0.42, side=d)
    # It was set down in the snow, which rose round its foot, and more has blown against it.
    turn = np.linspace(0, 2 * math.pi, 41)
    round_ = lambda q: np.sign(q) * np.abs(q) ** 0.45
    ring = c + np.outer(round_(np.cos(turn)) * 0.262, a) + np.outer(round_(np.sin(turn)) * 0.106, d)
    rise = 0.016 + 0.010 * noise(turn[:-1] * 1.3, seed=72) + 0.016 * np.exp(-((turn[:-1] - 3.5) / 0.9) ** 2)
    rise = np.append(rise, rise[0])
    ring[:, 1] = height(ring[:, 0], ring[:, 2], False) + rise - 0.060
    packed(mesh, ring[:-1], ring[1:], np.full(40, 0.060), np.full(40, 0.060), 0.010, 0.008, 73, lumps=0.05)


# ---------------------------------------------------------------- the room behind the panes

HEARTH = np.array([-5.05, 1.84, -7.75])      # the lamp in it


def curtain(mesh, a, b, y0, y1, z, folds, seed, gather=0.0):
    """Cloth hung from a rod, in folds, drawn in at its middle by `gather`."""
    u, v = np.meshgrid(np.linspace(0, 1, 60), np.linspace(0, 1, 24), indexing="ij")
    pull = gather * np.exp(-((v - 0.36) / 0.20) ** 2)
    x = a + (b - a) * (u * (1 - pull))
    deep = 0.022 * np.sin(u * folds * 2 * math.pi + 0.6 * noise(v * 2, seed=seed)) * (0.5 + 0.5 * v) + 0.008 * noise(u * 9, v * 3, seed=seed)
    P = np.stack([x, y1 + (y0 - y1) * v + 0.006 * np.sin(u * folds * 2 * math.pi) * v, z + deep], -1)
    mesh.grid("cloth", P, np.stack([u, v], -1), (1, 1, 1), out=Z)


def room(mesh, rng):
    """What is seen of the room through the glass: curtains, a wall with a shelf, a clock, a
    stove's pipe, and the lamp that lights it."""
    z = -9.0
    at = LEFT + 0.1
    while at < WALL - 0.05:
        wide = rng.uniform(0.12, 0.16)
        plank(mesh, rng, [at + wide / 2, 1.35, z], UP, -X, Z, 2.7, wide - 0.004, 0.02, np.array([0.95, 0.72, 0.52]) * rng.uniform(0.75, 1.0), rows=5, warp=0.4)
        at += wide
    mesh.box("timber", [(LEFT + WALL) / 2, 1.3, z - 0.06], ((WALL - LEFT) / 2, 1.4, 0.03), color=DARK * 0.4, bends=1)
    mesh.box("timber", [(LEFT + WALL) / 2, 2.66, -7.8], ((WALL - LEFT) / 2, 0.03, 1.3), color=DARK * 1.2, bends=1)
    mesh.box("timber", [(LEFT + WALL) / 2, 0.02, (GABLE + BACK) / 2], ((WALL - LEFT) / 2, 0.02, (GABLE - BACK) / 2), color=DARK, bends=1)
    # A shelf of jars and books; a round clock with no figures on it.
    mesh.box("timber", [-5.55, 1.50, z + 0.12], (0.52, 0.014, 0.10), r=0.005, color=DARK * 1.3)
    x = -6.0
    while x < -5.12:
        r = rng.uniform(0.028, 0.045)
        if rng.random() < 0.55:
            h = rng.uniform(0.10, 0.20)
            mesh.lathe("jar", [(0.0, 0.0), (r, 0.004), (r, h * 0.72), (r * 0.62, h * 0.86), (r * 0.66, h), (0.0, h)], [x + r, 1.515, z + 0.12], sides=28, color=np.array([0.45, 0.30, 0.18]) * rng.uniform(0.5, 1.4))
        else:
            h = rng.uniform(0.15, 0.22)
            mesh.box("timber", [x + r, 1.515 + h / 2, z + 0.11], (r * 0.55, h / 2, 0.07), r=0.004, color=np.array([rng.uniform(0.3, 0.8), 0.22, 0.16]), bends=1)
        x += 2 * r + rng.uniform(0.004, 0.05)
    mesh.lathe("timber", [(0.0, 0.03), (0.135, 0.03), (0.140, 0.045), (0.165, 0.045), (0.172, 0.03), (0.172, 0.0)], [-4.72, 1.98, z + 0.02], Z, sides=64, color=DARK * 1.2)
    mesh.lathe("cloth", [(0.0, 0.034), (0.136, 0.034)], [-4.72, 1.98, z + 0.02], Z, sides=48)
    for a, long in ((2.2, 0.075), (0.45, 0.105)):
        d = np.array([math.sin(a), math.cos(a), 0])
        mesh.tube("iron", [np.array([-4.72, 1.98, z + 0.058]) - d * 0.02, np.array([-4.72, 1.98, z + 0.058]) + d * long], 0.004, sides=6, color=(0.2, 0.2, 0.2))
    mesh.tube("iron", [[-3.18, 0.0, -8.45], [-3.18, 2.66, -8.45]], 0.075, sides=32, color=(0.35, 0.35, 0.35))
    mesh.lathe("iron", [(0.0, 0.0), (0.24, 0.0), (0.25, 0.04), (0.23, 0.08), (0.23, 0.62), (0.26, 0.66), (0.24, 0.70), (0.0, 0.74)], [-3.18, 0.05, -8.45], sides=48, color=(0.35, 0.35, 0.35))
    for a, b in ((-4.83, -4.60), (-4.00, -3.77)):
        curtain(mesh, a, b, 0.94, 2.26, GABLE - 0.17, 4, int(a * -10), 0.0)
    curtain(mesh, -4.85, -3.75, 1.98, 2.27, GABLE - 0.13, 13, 5)
    # The lamp: a cord, a shade, a globe.
    c = HEARTH
    mesh.tube("iron", [c + UP * 0.16, [c[0], 2.64, c[2]]], 0.004, sides=6, color=(0.2, 0.2, 0.2))
    mesh.lathe("lampshade", [(0.02, 0.165), (0.05, 0.15), (0.19, 0.035), (0.196, 0.028)], c, sides=64)


# ---------------------------------------------------------------- the lamp

POST = np.array([-1.32, 0.0, -5.35])
HOOK = np.array([-0.52, 2.93, -5.35])      # where the lamp hangs


def make_post():
    """art/post.glb: the lamp's post, its iron arm with a scroll, snow on both."""
    mesh = Mesh()
    rng = np.random.default_rng(5)
    timber(mesh, rng, POST - UP * 0.1, POST + UP * 3.34, 0.135, 0.135, tone=DARK * 1.25, up=Z, r=0.022, rows=26, crooked=0.010)
    mesh.box("timber", POST + UP * 3.36, (0.088, 0.022, 0.088), r=0.010, color=DARK * 1.1)
    snow_heap(mesh, POST + UP * 3.372, 0.112, 0.155, seed=5, sides=40, rings=14)
    arm = HOOK[0] - POST[0]
    a = POST + UP * 3.13 + X * 0.06
    mesh.box("iron", POST + UP * 3.13 + X * 0.073, (0.007, 0.15, 0.032), r=0.004, color=(0.7, 0.7, 0.7))
    tip = np.array([HOOK[0], HOOK[1] + 0.125, HOOK[2]])
    from kit import spline
    line = spline([a, a + X * 0.28 + UP * 0.012, a + X * 0.56 + UP * 0.010, [HOOK[0] - 0.03, a[1] - 0.004, HOOK[2]], [HOOK[0] + 0.055, a[1] - 0.045, HOOK[2]], [HOOK[0] + 0.045, HOOK[1] + 0.035, HOOK[2]], [HOOK[0], HOOK[1] - 0.008, HOOK[2]], [HOOK[0] - 0.035, HOOK[1] + 0.012, HOOK[2]]], 90)
    mesh.tube("iron", line, 0.0125, sides=18, color=(0.7, 0.7, 0.7))
    brace = spline([POST + UP * 2.62 + X * 0.066, POST + UP * 2.72 + X * 0.10, POST + UP * 2.98 + X * 0.30, a + X * 0.50 + UP * -0.010], 40)
    mesh.tube("iron", brace, 0.0095, sides=14, color=(0.7, 0.7, 0.7))
    t = np.linspace(0.6, 3.6 * math.pi, 70)
    curl = POST + UP * 3.005 + X * 0.155 + np.outer(0.0085 * t * np.cos(t + 0.8), X) + np.outer(0.0085 * t * np.sin(t + 0.8), UP)
    mesh.tube("iron", curl, 0.0075, sides=12, color=(0.7, 0.7, 0.7))
    s = np.linspace(0.03, 0.80, 40)[:, None]
    along = line[(s[:, 0] * 60).astype(int)] + UP * 0.010
    snow_on(mesh, along, 0.036, 0.046, seed=17, every=0.010, across=12, lumps=0.4, ends=11.0)
    # Snow driven against the post's windward corner: a crust, thicker and thinner, and a
    # small drift round its foot.
    low = float(height(np.array([POST[0]]), np.array([POST[2]]), False)[0])
    s = np.linspace(low - 0.05, 3.34, 260)
    lies = 0.50 + 0.50 * step(-0.30, 0.05, rolling(s * 1.05, seed=49, octaves=3) + 1.4 * np.exp(-np.maximum(s - low, 0) / 0.5))
    foot = np.exp(-np.maximum(s - low, 0) / 0.20)
    much = (0.62 + 0.45 * noise(s * 1.7, seed=44) + 0.10 * noise(s * 6.0, seed=45)) * lies * step(3.05, 2.45, s)
    bars = []
    for x, z, r, seed in ((0.0, 0.0, 0.015, 1), (0.026, 0.0035, 0.015, 2), (-0.0035, -0.032, 0.014, 3)):
        own = np.clip(much * (0.90 + 0.35 * noise(s * 1.9 + 9 * seed, seed=60 + seed)), 0, 1.3) + 1.7 * foot
        near = np.clip(much, 0, 1) * (1 + 0.35 * noise(s * 3.1 + 5 * seed, seed=70 + seed)) + 0.4 * foot
        path = POST + np.stack([-0.064 + x * near, s, 0.064 + z * near], -1)
        bars += [(path[i], path[i + 1], r * own[i], r * own[i + 1]) for i in range(len(s) - 1) if max(own[i], own[i + 1]) > 0.04]
    turn = np.linspace(0, 2 * math.pi, 12)
    drift = POST + np.stack([0.125 * np.cos(turn) - 0.03, 0 * turn + low - 0.066 + 0.014 * np.sin(turn + 2.4), 0.125 * np.sin(turn) + 0.03], -1)
    bars += [(drift[i], drift[i + 1], 0.094 + 0.020 * math.sin(turn[i] + 1.2), 0.094 + 0.020 * math.sin(turn[i + 1] + 1.2)) for i in range(11)]
    packed(mesh, *([bar[k] for bar in bars] for k in range(4)), 0.0075, 0.006, 46, lumps=0.035)
    write_glb("post", mesh, {"timber": TIMBER, "iron": IRON, "snow": SNOW})


def make_lamp():
    """art/lamp.glb: a railway lamp, its hook at the origin: a ring, a turned cap with vents,
    a wide enamelled shade, white within, a glass globe in a wire cage. Its light is
    -0.40 below the hook."""
    mesh = Mesh()
    ring = np.linspace(0, 2 * math.pi, 33)
    mesh.tube("iron", np.stack([0.021 * np.sin(ring), -0.024 + 0.021 * np.cos(ring), 0 * ring], -1), 0.0045, sides=12, color=(0.7, 0.7, 0.7), caps=False)
    enamel = np.array([0.055, 0.105, 0.095])
    cap = [(0.0, -0.043), (0.010, -0.044), (0.014, -0.052), (0.014, -0.066), (0.030, -0.074), (0.050, -0.088), (0.057, -0.104), (0.057, -0.112), (0.043, -0.113), (0.043, -0.146), (0.052, -0.147), (0.054, -0.156)]
    mesh.lathe("enamel", cap, [0, 0, 0], sides=72, color=enamel, sharp=math.radians(50))
    for i in range(10):
        a = i / 10 * 2 * math.pi
        mesh.box("dark", [0.0432 * math.cos(a), -0.130, 0.0432 * math.sin(a)], (0.0014, 0.010, 0.006), r=0.0012, axes=(np.array([math.cos(a), 0, math.sin(a)]), UP, np.array([-math.sin(a), 0, math.cos(a)])), bends=1)
    # The shade: a shallow bell, its lip rolled.
    t = np.linspace(0, 1, 40)
    r = 0.054 + 0.226 * t ** 1.05
    y = -0.156 - 0.135 * t ** 1.75
    mesh.lathe("enamel", np.stack([r, y], -1), [0, 0, 0], sides=128, color=enamel, dent=0.004, seed=3)
    a = np.linspace(-0.2, 1.25, 14) * math.pi
    roll = np.stack([0.280 + 0.0075 * np.cos(np.pi / 2 - a), -0.2935 + 0.0075 * np.sin(np.pi / 2 - a)], -1)
    mesh.lathe("enamel", roll, [0, 0, 0], sides=128, color=enamel * 0.9)
    inner = np.stack([r - 0.0035, y - 0.004], -1)[::-1]
    mesh.lathe("white", inner, [0, 0, 0], sides=128, inside=True)
    # The globe.
    s = np.linspace(0.32, math.pi - 0.02, 40)
    mesh.lathe("globe", np.stack([0.066 * np.sin(s) ** 0.92, -0.335 + 0.092 * np.cos(s)], -1), [0, 0, 0], sides=72)
    mesh.lathe("iron", [(0.036, -0.176), (0.040, -0.180), (0.040, -0.246), (0.030, -0.252)], [0, 0, 0], sides=48, color=(0.8, 0.8, 0.8))
    for i in range(6):
        a = i / 6 * 2 * math.pi + 0.3
        b = np.linspace(0.42, math.pi, 26)
        wire = np.stack([0.079 * np.sin(b) ** 0.9 * math.cos(a), -0.335 + 0.104 * np.cos(b), 0.079 * np.sin(b) ** 0.9 * math.sin(a)], -1)
        mesh.tube("iron", wire, 0.0021, sides=8, color=(0.6, 0.6, 0.6), caps=False)
    for h in (0.10, 0.60):
        rr = 0.079 * math.sin(math.acos(max(-1, min(1, -h)))) ** 0.9
        mesh.tube("iron", np.stack([rr * np.cos(ring), np.full(33, -0.335 - 0.104 * h), rr * np.sin(ring)], -1), 0.0021, sides=8, color=(0.6, 0.6, 0.6), caps=False)
    # Snow on the shade: a ring of it, thicker on one side, melted back round the warm cap.
    turn = np.linspace(0, 2 * math.pi, 97)
    q = np.linspace(0, 1, 18)
    inner_r = 0.088 + 0.012 * noise(np.cos(turn) * 2, np.sin(turn) * 2, seed=8)
    outer_r = 0.272 + 0.010 * noise(np.cos(turn) * 2.4, np.sin(turn) * 2.4, seed=9)
    rr = inner_r[None] + (outer_r - inner_r)[None] * q[:, None]
    tt = np.clip((rr - 0.054) / 0.226, 0, 1) ** (1 / 1.05)
    yy = -0.156 - 0.135 * tt ** 1.75
    thick = 0.052 * (1 + 0.35 * np.cos(turn - 2.2)[None] + 0.25 * noise(np.cos(turn)[None] * 3 * q[:, None], np.sin(turn)[None] * 3 * q[:, None], seed=10))
    lump = np.clip(1 - np.abs(2 * q - 1) ** 2.6, 0, 1) ** 0.5
    P = np.stack([rr * np.cos(turn)[None], yy + thick * lump[:, None] - 0.001, rr * np.sin(turn)[None]], -1)
    P[:, -1] = P[:, 0]
    mesh.grid("snow", P, P[..., [0, 2]], (1, 1, 1), wrap=True, out=UP)
    write_glb("lamp", mesh, {
        "iron": IRON, "snow": SNOW,
        "enamel": painted(None, None, None, rough=0.28),
        "dark": painted(None, None, None, rough=0.9, factor=(0.01, 0.01, 0.01)),
        "white": painted(None, None, None, rough=0.35, factor=(0.85, 0.83, 0.78), emissiveFactor=[1.0, 0.50, 0.19], extensions={"KHR_materials_emissive_strength": {"emissiveStrength": 1.6}}),
        "globe": painted(None, None, None, rough=0.3, factor=(0.9, 0.8, 0.6), emissiveFactor=[1.0, 0.60, 0.27], extensions={"KHR_materials_emissive_strength": {"emissiveStrength": 16.0}}),
    })


# ---------------------------------------------------------------- all of it

def make_house():
    """art/house.glb and art/panes.glb."""
    mesh, glass = Mesh(), Mesh()
    rng = np.random.default_rng(1)
    end = [(m - h - 0.03, m + h + 0.03, s - 0.04, s + t + 0.05) for w, m, s, h, t in WINDOWS if w == "end"]
    side = [(-m - h - 0.03, -m + h + 0.03, s - 0.04, s + t + 0.05) for w, m, s, h, t in WINDOWS if w == "side"]
    side.append((-DOOR - DOOR_HALF - 0.03, -DOOR + DOOR_HALF + 0.03, 0.0, DOOR_TOP + 0.05))
    boards(mesh, rng, "end", LEFT, WALL, end, lambda u: float(roof_y(u)) - 0.10)
    boards(mesh, rng, "side", -GABLE, -BACK, side, lambda u: EAVE + 0.02)
    # A dark core behind the boards, so that no light comes through a crack, with the holes left out.
    for where, a, b, holes, top in (("end", LEFT, WALL, end, None), ("side", -GABLE, -BACK, side, EAVE)):
        right, up, out, zero = frame_of(where)
        cuts = sorted(set([a, b] + [v for h in holes for v in (h[0] + 0.02, h[1] - 0.02)]))
        for u0, u1 in zip(cuts, cuts[1:]):
            mid = (u0 + u1) / 2
            spans = [(0.0, EAVE if top else float(roof_y(mid)) - 0.12 - RISE * (u1 - u0) / 2)]
            for h0, h1, y0, y1 in holes:
                if h0 < mid < h1:
                    spans = [s for lo, hi in spans for s in ((lo, min(hi, y0 + 0.02)), (max(lo, y1 - 0.02), hi)) if s[1] - s[0] > 0.02]
            for lo, hi in spans:
                c = zero + right * mid + up * (lo + hi) / 2 - out * 0.06
                mesh.box("timber", c, ((u1 - u0) / 2, (hi - lo) / 2, 0.05), r=0.002, axes=(right, up, out), color=DARK * 0.25, bends=1)
    # The far walls and the floor, so that the room is closed.
    mesh.box("timber", [LEFT + 0.05, 1.3, (GABLE + BACK) / 2], (0.05, 1.35, (GABLE - BACK) / 2), color=DARK * 0.6, bends=1)
    mesh.box("timber", [(LEFT + WALL) / 2, 1.3, BACK + 0.05], ((WALL - LEFT) / 2, 1.35, 0.05), color=DARK * 0.6, bends=1)
    # Gable's top, above the wall, closed.
    for k in range(12):
        x0, x1 = LEFT + (WALL - LEFT) * k / 12, LEFT + (WALL - LEFT) * (k + 1) / 12
        y1 = float(min(roof_y(x0), roof_y(x1))) - 0.06
        mesh.box("timber", [(x0 + x1) / 2, (EAVE + y1) / 2, BACK + 0.05], ((x1 - x0) / 2, (y1 - EAVE) / 2 + 0.01, 0.05), color=DARK * 0.6, bends=1)
    # The stone foot.
    for where, a, b in (("end", LEFT, WALL + 0.05), ("side", -GABLE - 0.05, -BACK)):
        right, up, out, zero = frame_of(where)
        at = a
        while at < b:
            wide = min(rng.uniform(0.28, 0.62), b - at + 0.01)
            mesh.box("iron", zero + right * (at + wide / 2) + up * 0.03 + out * 0.05, (wide / 2 - 0.008, 0.095, 0.075), r=0.022, axes=(right, up, out), color=np.array([1.0, 1.05, 1.12]) * rng.uniform(0.8, 1.2), scale=0.9, bends=3)
            at += wide
    for where, mid, sill, half, tall in WINDOWS:
        window(mesh, rng, where, mid if where == "end" else -mid, sill, half, tall)
        panes(glass, where, mid if where == "end" else -mid, sill, half, tall)
    door(mesh, rng)
    make_roof(mesh, rng)
    icicles(mesh, rng)
    chimney(mesh, rng)
    bench(mesh, rng)
    bag(mesh, rng)
    room(mesh, rng)
    globe = Mesh()
    s = np.linspace(0.02, math.pi - 0.02, 24)
    globe.lathe("globe", np.stack([0.062 * np.sin(s), 0.02 + 0.066 * np.cos(s)], -1), [0, 0, 0], sides=40)
    write_glb("globe", globe, {"globe": painted(None, None, None, rough=0.3, factor=(0.9, 0.8, 0.6), emissiveFactor=[1.0, 0.62, 0.27], extensions={"KHR_materials_emissive_strength": {"emissiveStrength": 9.0}})})
    write_glb("house", mesh, {
        "planks": PLANKS, "timber": TIMBER, "iron": IRON, "snow": SNOW,
        "ice": painted(None, None, None, rough=0.07, factor=(0.50, 0.60, 0.68)),
        "leather": painted(None, None, None, rough=0.42),
        "brass": painted(None, None, None, rough=0.35, metal=1.0, factor=(0.60, 0.42, 0.18)),
        "cloth": painted(None, None, None, rough=0.95, factor=(0.62, 0.50, 0.36), emissiveFactor=[0.20, 0.085, 0.026]),
        "jar": painted(None, None, None, rough=0.2),
        "lampshade": painted(None, None, None, rough=0.6, factor=(0.55, 0.42, 0.25), emissiveFactor=[1.0, 0.45, 0.14]),
    })
    write_glb("panes", glass, {"glass": painted(None, None, None, rough=0.12, factor=(0.03, 0.03, 0.03))})


if __name__ == "__main__":
    make_house()
    make_post()
    make_lamp()
