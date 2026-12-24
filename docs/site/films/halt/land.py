"""The land of the film "The snow halt": one sheet of snow over the platform, the track and
the slopes, with the steps of whoever went out to look; the rails; the telegraph and its
wires; the sky.

Metres, y up. The platform's boards are y = 0; the track runs along -z beside it.
"""

import math
import os

import numpy as np

from kit import ART, IRON, SNOW, TIMBER, UP, Mesh, hashed, noise, painted, png, pole, rolling, snow_heap, snow_on, srgb, step, timber, write_glb

EDGE = 1.10          # the platform's edge, x
TRACK = 2.75         # the middle of the track, x
GAUGE = 1.435
RAIL = -0.75         # the rails' tops, y
WALL = -2.60         # the halt's wall along the platform, x
GABLE = -6.50        # its end that faces us, z
BACK = -13.2         # its other end, z
DOOR = -9.75         # the door's middle, z
FAR = -30.0          # where the platform ends


# ---------------------------------------------------------------- steps in the snow

def walk(points, stride=0.62, wide=0.085, seed=3, first=0):
    """Steps along a way: (x, z, heading, left or right)."""
    p = np.asarray(points, float)
    along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    out = []
    count = int(along[-1] / stride)
    for i in range(count + 1):
        s = min(i * stride + 0.05 * (hashed(i, 1, 0, seed) - 0.5), along[-1])
        at = np.array([np.interp(s, along, p[:, 0]), np.interp(s, along, p[:, 1])])
        on = np.array([np.interp(min(s + 0.2, along[-1]), along, p[:, 0]), np.interp(min(s + 0.2, along[-1]), along, p[:, 1])])
        back = np.array([np.interp(max(s - 0.2, 0), along, p[:, 0]), np.interp(max(s - 0.2, 0), along, p[:, 1])])
        d = on - back
        d = d / max(np.linalg.norm(d), 1e-6)
        foot = 1 if (i + first) % 2 else -1
        side = np.array([-d[1], d[0]]) * foot * (wide + 0.03 * (hashed(i, 2, 0, seed) - 0.5))
        heading = math.atan2(d[1], d[0]) + foot * (0.14 + 0.10 * (hashed(i, 3, 0, seed) - 0.5))
        out.append((at[0] + side[0], at[1] + side[1], heading, foot))
    return out


# Out of the door, over to the edge to look along the line, a while there, and back.
OUT = walk([(-2.35, DOOR), (-1.6, -9.5), (-0.7, -8.3), (0.05, -7.3), (0.52, -6.55)], seed=3)
BACKWARDS = walk([(0.40, -6.75), (-0.35, -7.7), (-1.25, -8.9), (-1.9, -9.7), (-2.35, DOOR - 0.25)], seed=8, first=1)
# And older ones along the platform, half snowed in.
OLDER = walk([(-0.95, 1.5), (-0.75, -1.0), (-0.45, -3.4), (-0.55, -5.6), (-0.95, -8.2), (-0.75, -11.5), (-0.4, -16.0), (-0.55, -24.0)], stride=0.66, seed=21)
STOOD = [(0.56, -6.30, math.pi * -0.50 + 0.25, 1), (0.36, -6.34, math.pi * -0.50 - 0.05, -1)]
STEPS = [(s, 1.0) for s in OUT + BACKWARDS + STOOD] + [(s, 0.38) for s in OLDER]


def trodden(x, z):
    """How deep the steps press the snow here, and the rim they push up."""
    down, rim = np.zeros(x.shape), np.zeros(x.shape)
    for i, ((sx, sz, turn, foot), deep) in enumerate(STEPS):
        near = (np.abs(x - sx) < 0.42) & (np.abs(z - sz) < 0.42)
        if not near.any():
            continue
        dx, dz = x[near] - sx, z[near] - sz
        a = dx * math.cos(turn) + dz * math.sin(turn)
        b = -dx * math.sin(turn) + dz * math.cos(turn)
        # A boot: long heel to toe, waisted, turned a little outward.
        waist = 0.052 - 0.011 * np.exp(-((a + 0.035) / 0.05) ** 2) + 0.006 * np.exp(-((a - 0.07) / 0.06) ** 2)
        bend = b - foot * 0.012 * np.clip(a / 0.14, -1, 1) ** 2
        d = np.sqrt((np.maximum(np.abs(a) - 0.098, 0)) ** 2 + bend ** 2) - waist
        d = d + 0.007 * noise(dx * 26, dz * 26, seed=40 + i)
        inside = 1 - step(-0.018, 0.020, d)
        tread = 0.10 + 0.012 * np.clip(-a / 0.15, -1, 1) + 0.004 * (np.sin(a * 150) > 0.2) * (d < -0.012)
        down[near] = np.maximum(down[near], inside * tread * deep)
        crumbs = 0.5 + 0.5 * noise(dx * 34, dz * 34, seed=90 + i)
        rim[near] = np.maximum(rim[near], np.exp(-((d - 0.030) / 0.026) ** 2) * (0.010 + 0.026 * crumbs) * deep * (1 - inside))
    return down, rim


# ---------------------------------------------------------------- the snow's height

def height(x, z, fine=True):
    """The snow's top at any place."""
    x, z = np.asarray(x, float), np.asarray(z, float)
    drift = rolling(x * 0.33 + 7, z * 0.21 + 3, seed=11, octaves=3)
    small = rolling(x * 1.5, z * 1.1, seed=12, octaves=3)
    # On the platform: a hand's depth, more against the wall, less under the eaves.
    deck = 0.155 + 0.045 * drift + 0.012 * small
    by_wall = np.maximum(x - WALL, 0)
    along = step(BACK - 0.8, BACK + 0.4, z) * (1 - step(GABLE - 0.1, GABLE + 0.7, z))
    lee = 0.060 * step(0.85, 0.05, by_wall) - 0.055 * np.exp(-((by_wall - 0.62) / 0.35) ** 2) + 0.030 * np.exp(-((by_wall - 1.02) / 0.10) ** 2)
    deck = deck + along * lee * (1 + 0.5 * small)
    # Drifted up against the end that faces us.
    before = np.maximum(z - GABLE, 0)
    deck = deck + 0.26 * np.exp(-before / 0.55) * step(WALL + 0.9, WALL - 0.4, x) * (1 + 0.45 * drift)
    # Trodden from the door to the edge.
    path = np.full(x.shape, 9.0)
    for (ax, az), (bx, bz) in (((-2.6, DOOR), (-1.5, -9.4)), ((-1.5, -9.4), (-0.3, -7.7)), ((-0.3, -7.7), (0.5, -6.5))):
        t = np.clip(((x - ax) * (bx - ax) + (z - az) * (bz - az)) / ((bx - ax) ** 2 + (bz - az) ** 2), 0, 1)
        path = np.minimum(path, np.hypot(x - ax - t * (bx - ax), z - az - t * (bz - az)))
    worn = step(0.62, 0.12, path + 0.12 * small)
    deck = deck - worn * 0.045
    if fine:
        deck = deck + worn * (0.012 * noise(x * 16, z * 16, seed=14) + 0.006 * noise(x * 37, z * 37, seed=15))
        down, rim = trodden(x, z)
        deck = np.maximum(deck - down, 0.018) + rim
    # The rim at the edge: snow hangs out over the boards and rounds off.
    out = EDGE + 0.050 + 0.030 * noise(z * 0.9, seed=17) + 0.014 * noise(z * 3.1, seed=18)
    round_ = 0.19 + 0.05 * noise(z * 0.7, seed=19)
    inside = np.clip((out - x) / round_, 0, 1)
    deck = np.where(x < out, (deck + 0.02) * np.sqrt(np.clip(1 - (1 - inside) ** 2.2, 0, 1)), -9.0)
    # The track: a bed swept by the last train, snow to just under the rails' tops, a
    # groove inside each rail where the wheels' flanges run.
    t = np.abs(x - TRACK)
    bed = RAIL - 0.055 + 0.020 * rolling(x * 2.2, z * 0.8, seed=23, octaves=3) + 0.005 * np.cos((z + 0.3) * 2 * math.pi / 0.62) * step(0.75, 0.30, t) * (0.4 + 0.9 * step(-0.3, 0.5, noise(z * 0.37, x * 0.8, seed=24)))
    groove = np.exp(-((t - GAUGE / 2 + 0.040) / 0.034) ** 2)
    bed = bed - 0.050 * groove
    outer = np.maximum(t - GAUGE / 2 - 0.07, 0)
    bed = bed + 0.030 * np.exp(-((outer - 0.09) / 0.07) ** 2) - 0.020 * step(0.10, 0.6, outer)
    # Thrown up by the ploughs, either side.
    bank = 0.34 * step(1.55, 2.35, t) + 0.12 * drift * step(1.5, 2.5, t) + 0.018 * small * step(1.4, 2.0, t)
    bed = bed + np.where(x > TRACK, bank, 0.10 * step(1.15, 1.6, t))
    # The land beyond: a shelf in a slope, up on both sides.
    right = np.maximum(x - 7.5, 0)
    left = np.maximum(-x - 9.0, 0)
    roll = rolling(x * 0.045 + 2, z * 0.045 + 9, seed=31, octaves=4)
    slope = 0.20 * right + 0.0035 * right ** 2 * step(0, 30, right) - 0.0025 * np.maximum(right - 25, 0) ** 2 * step(25, 60, right) * 0
    land = bed + slope + 1.5 * roll * step(6.5, 22, x)
    away = 0.26 * left + 1.6 * roll * step(-10, -24, x)
    ends = step(FAR - 0.2, FAR - 3.2, z)
    side = -0.55 + 0.08 * drift + 0.5 * step(-1.5, -7, x) + away
    plain = np.where(x < out, side + (deck - side) * (1 - ends), -9.0)
    top = np.where(x < out, np.where(deck > -8, plain, -9.0), land)
    top = np.where(x < -7.6, np.maximum(top, deck + away), top)
    # Off the rim it falls to the bed within a hand's breadth.
    fall = np.clip((x - out) / 0.10, 0, 1)
    low = land
    lip = np.where((x >= out) & (x < out + 0.10), low + (0.0 - low) * (1 - fall) ** 3 * (1 - ends), low)
    top = np.where(x >= out, lip, top)
    if fine:
        top = top + 0.0012 * noise(x * 9, z * 9, seed=33) + 0.0005 * noise(x * 31, z * 31, seed=34)
    return top


def spaced(*parts):
    """Places along a line, closer where it matters: (from, to, how far apart)."""
    out = []
    for a, b, gap in parts:
        out.append(np.linspace(a, b, max(int(round(abs(b - a) / gap)), 1), endpoint=False))
    out.append([parts[-1][1]])
    return np.concatenate(out)


def grown(a, b, first, last):
    """From a to b, each gap a little larger than the one before."""
    n = int(abs(b - a) / ((last - first) / math.log(last / first)))
    s = np.linspace(0, 1, n + 1)
    k = math.log(last / first)
    return a + (b - a) * (np.exp(k * s) - 1) / (math.exp(k) - 1)


def make_ground():
    """art/ground.glb: the snow, one sheet, closest where the steps are."""
    mesh = Mesh()
    x = np.concatenate([
        -grown(9.0, 170.0, 0.22, 7.0)[::-1][:-1], spaced((-9.0, -3.2, 0.055), (-3.2, 1.02, 0.0135), (1.02, 1.42, 0.010), (1.42, 5.2, 0.030)),
        grown(5.2, 170.0, 0.10, 7.0)[1:]])
    z = np.concatenate([grown(-3.0, 9.0, 0.03, 0.5)[::-1][:-1], spaced((-3.0, -10.4, 0.0135)), -grown(10.4, 34.0, 0.0155, 0.10)[1:-1], -grown(34.0, 330.0, 0.11, 5.0)])
    U, V = np.meshgrid(x, z, indexing="xy")
    H = np.empty(U.shape)
    rows = 64
    for a in range(0, len(z), rows):
        H[a:a + rows] = height(U[a:a + rows], V[a:a + rows])
    P = np.stack([U, H, V], -1)
    dy = np.gradient(H, z, axis=0)
    dx = np.gradient(H, x, axis=1)
    N = np.stack([-dx, np.ones_like(H), -dy], -1)
    # How open to the sky each place is: less so in a step's bottom.
    sky = np.ones(H.shape)
    here = (V < 2.5) & (V > -31) & (np.abs(U) < 2.8)
    sky[here] = 1 - 0.62 * np.clip(trodden(U[here], V[here])[0] / 0.10, 0, 1)
    mesh.grid("snow", P, np.stack([U, V], -1), (1, 1, 1), normals=N / np.linalg.norm(N, axis=-1, keepdims=True), flip=False, sky=sky)
    write_glb("ground", mesh, {"snow": SNOW})
    return x, z


# ---------------------------------------------------------------- the rails

def make_track():
    """art/track.glb: two rails, their tops ground bright by wheels; and here and there a
    sleeper's end that the snow has left bare."""
    mesh = Mesh()
    z = np.concatenate([[10.0], np.arange(4.0, -60.0, -1.0), -grown(60.0, 330.0, 1.0, 8.0)])
    head, top = 0.036, 0.0
    # The head's top is one strip, its sides and web another: polished, and rusted.
    bright = [(-head + 0.006, top - 0.0012), (-head * 0.5, top - 0.0002), (0.0, top), (head * 0.5, top - 0.0002), (head - 0.006, top - 0.0012)]
    a = np.radians(np.linspace(0, 90, 6))
    right = [(head - 0.010 + 0.010 * math.sin(t), top - 0.011 + 0.010 * math.cos(t)) for t in a]
    under = [(head, -0.034), (head - 0.012, -0.044), (0.010, -0.056), (0.009, -0.110), (0.030, -0.128), (0.065, -0.138), (0.066, -0.150)]
    dark = right + under
    dark = [(-px, py) for px, py in dark[::-1]]
    for side in (-1, 1):
        x = TRACK + side * GAUGE / 2
        path = np.stack([np.full(len(z), x), RAIL + 0.0012 * noise(z * 0.7, seed=7 + side), z], -1)
        mesh.sweep("bright", bright, path, color=(1, 1, 1), caps=False, closed=False)
        mesh.sweep("rusty", dark, path, color=(0.75, 0.62, 0.55), caps=False, closed=False, scale=2.0)
        mesh.sweep("rusty", [(px * -1, py) for px, py in dark[::-1]], path, color=(0.75, 0.62, 0.55), caps=False, closed=False, scale=2.0)
    write_glb("track", mesh, {"bright": painted(None, None, None, rough=0.33, metal=1.0, factor=(0.90, 0.90, 0.92)), "rusty": IRON})


# ---------------------------------------------------------------- the telegraph

POLES = [-16.6, -37.0, -54.5, -71.0, -89.0, -107.0, -125.0, -143.0, -161.0]
POLE_X = 6.70


def make_poles():
    """art/telegraph.glb: poles with two arms and white insulators, snow on their windward
    side, and six wires that sag from one to the next with snow along them."""
    mesh = Mesh()
    rng = np.random.default_rng(77)
    pegs = []
    for i, z in enumerate([-3.0] + POLES):
        # The first stands a little out: at the end the chimney has the sky for itself.
        x = POLE_X + 0.25 * (hashed(i, 4, 0, 5) - 0.5) + (0.30 if z == POLES[0] else 0)
        foot = np.array([x, float(height(np.array([x]), np.array([z]), False)[0]) - 0.4, z])
        lean = np.array([0.16 * (hashed(i, 5, 0, 5) - 0.5), 0, 0.20 * (hashed(i, 6, 0, 5) - 0.5)])
        head = foot + np.array([0, 7.35, 0]) + lean
        near = i < 3
        path = pole(mesh, rng, foot, head, 0.135, 0.092, tone=(0.40, 0.33, 0.29), sides=28 if near else 14, rows=16 if near else 8, bend=0.004)
        snow_heap(mesh, head - UP * 0.015, 0.105, 0.13, seed=30 + i, sides=24 if near else 12, rings=8 if near else 5)
        # Snow blown against it from the lens's side and stuck.
        s = np.linspace(0.05, 0.97, 60 if near else 20)
        at = foot + (head - foot) * s[:, None]
        r = 0.135 + (0.092 - 0.135) * s
        wide = r * (0.72 + 0.42 * noise(s * 14, seed=60 + i)) * step(-0.75, -0.15, noise(s * 6.5, seed=70 + i))
        a = np.linspace(-1.05, 1.05, 9)
        ring = np.stack([np.sin(a), 0 * a, np.cos(a)], -1)
        ring = ring @ np.array([[math.cos(0.5), 0, math.sin(0.5)], [0, 1, 0], [-math.sin(0.5), 0, math.cos(0.5)]])
        P = at[:, None] + ring[None] * (r[:, None] * 0.985 + 0.034 * np.cos(a)[None] ** 0.7 * np.clip(wide / r, 0, 1.2)[:, None])[..., None]
        ang = a[None] * np.clip(wide / r, 0.02, 1.1)[:, None]
        ring2 = np.stack([np.sin(ang + 0.5), 0 * ang, np.cos(ang + 0.5)], -1)
        P = at[:, None] + ring2 * (r[:, None] * 0.98 + 0.036 * np.sqrt(np.clip(np.cos(a * 1.42), 0, 1))[None] * np.clip(wide / r, 0, 1)[:, None])[..., None]
        mesh.grid("snow", P, P[..., [0, 1]], (1, 1, 1), flip=False)
        row = []
        for k, down in enumerate((0.42, 1.02)):
            mid = head - UP * down + (foot - head) * 0.0
            half = 0.92 - 0.10 * k
            timber(mesh, rng, mid + np.array([-half, 0.01 * (k - 0.5), 0.12]), mid + np.array([half, -0.015, 0.12]), 0.085, 0.105, tone=(0.36, 0.30, 0.27), r=0.012, rows=6)
            snow_on(mesh, [mid + np.array([-half, 0.052 + 0.01 * (k - 0.5), 0.12]), mid + np.array([half, 0.037, 0.12])], 0.10, 0.085, seed=200 + 7 * i + k, every=0.03 if near else 0.12, across=10 if near else 6)
            for q in (-0.80, -0.38, 0.38, 0.80):
                at_ = mid + np.array([q * half / 0.92, 0.05, 0.12])
                mesh.tube("iron", [at_, at_ + UP * 0.11], 0.010, sides=8, color=(0.5, 0.5, 0.5))
                cup = [(0.004, 0.092), (0.026, 0.094), (0.036, 0.104), (0.037, 0.125), (0.029, 0.136), (0.022, 0.148), (0.030, 0.158), (0.033, 0.176), (0.027, 0.194), (0.014, 0.203), (0.0, 0.205)]
                mesh.lathe("china", cup, at_, sides=28 if near else 12)
                snow_heap(mesh, at_ + UP * 0.198, 0.040, 0.050, seed=300 + 9 * i + int(q * 10), sides=16 if near else 8, rings=6 if near else 4)
                if k == 0 or abs(q) < 0.5:
                    row.append(at_ + UP * 0.150)
        for q in (-1, 1):
            mesh.tube("iron", [head - UP * 0.44 + np.array([q * 0.55, 0, 0.12]), head - UP * 0.98 + np.array([q * 0.10, 0, 0.12])], 0.012, sides=8, color=(0.6, 0.6, 0.6))
        pegs.append(row)
    for i in range(len(pegs) - 1):
        for k, (a, b) in enumerate(zip(pegs[i], pegs[i + 1])):
            s = np.linspace(0, 1, 60 if i < 3 else 24)[:, None]
            sag = 0.52 + 0.16 * (hashed(i, k, 3, 6) - 0.5)
            line = a + (b - a) * s - UP * (4 * sag * s * (1 - s))
            thick = 0.0075 if i < 3 else 0.010
            mesh.tube("iron", line, thick, sides=6, color=(0.35, 0.35, 0.36), caps=False)
            # A wire's own snow: a thread of it, fallen off here and there.
            t = s[:, 0]
            keep = step(-0.35, 0.05, noise(t * 6 + k * 3, i, seed=9))
            mesh.tube("snow", line + UP * (thick + 0.009), 0.0165 * keep + 0.0005, sides=7, caps=False)
    write_glb("telegraph", mesh, {"timber": TIMBER, "iron": IRON, "china": painted(None, None, None, rough=0.22, factor=(0.70, 0.72, 0.72)), "snow": SNOW})


# ---------------------------------------------------------------- the sky

def make_sky(wide=2048, tall=1024):
    """art/sky.png, the sky all round (+x at the middle, -z a quarter of the way in, y up):
    the blue hour in falling snow, palest low down past the end of the line, with the
    mountains only just there."""
    up = math.pi * (0.5 - (np.arange(tall) + 0.5) / tall)
    round_ = 2 * math.pi * ((np.arange(wide) + 0.5) / wide - 0.5)
    y = np.sin(up)[:, None]
    flat = np.cos(up)[:, None]
    x, z = flat * np.cos(round_)[None], flat * np.sin(round_)[None]
    high = np.degrees(up)[:, None]
    turn = math.radians(-4.0)
    towards = 0.5 + 0.5 * (math.sin(turn) * x - math.cos(turn) * z) / np.maximum(flat, 1e-6)
    low = 0.080 + 0.100 * towards ** 3
    light = low + (0.036 - low) * step(0, 60, np.abs(high)) ** 0.70
    cloud = rolling(x / (np.abs(y) + 0.25) * 0.9 + 3, z / (np.abs(y) + 0.25) * 0.9 + 8, seed=61, octaves=5)
    light = light * (1 + 0.16 * cloud * step(14, 40, high))
    # Snow underfoot, for what looks down.
    light = np.where(high < 0, light + (0.064 - light) * step(-2, -30, high), light)
    # The mountains: two crests, given by hand as degrees along the skyline and degrees up,
    # broken by finer and finer noise. The air is full of snow, so only their heads are seen,
    # a breath darker than it, and their feet are lost.
    along = np.degrees(np.arctan2(x, -z))[0]
    far = [(-180, 5), (-150, 8), (-120, 6), (-95, 9), (-70, 6), (-52, 8.5), (-38, 6.5), (-27, 9.5), (-17, 7), (-9, 6.2), (-3, 7.6), (2.5, 10.6), (6.5, 14.6), (8.2, 16.4), (10.5, 14.4), (14, 12.9), (18, 10.4), (23, 8.6), (31, 10.5), (44, 7), (62, 9), (90, 6), (120, 8), (150, 6), (180, 5)]
    near = [(-180, 3), (-130, 5), (-80, 3.5), (-45, 5.5), (-25, 4), (-8, 4.4), (1, 3.4), (8, 4.6), (15, 7.0), (21, 8.6), (28, 6.8), (40, 5), (70, 6), (120, 4), (180, 3)]
    for seed, crest, dim, soft in ((71, far, 0.21, 0.22), (72, near, 0.17, 0.30)):
        top = np.interp(along, *np.array(crest).T)
        jag = 1.5 * rolling(along / 5.5 + 40, seed=seed, octaves=6, gain=0.52) * (0.4 + top / 14)
        top = (top + jag)[None]
        # A face that looks one way holds more light than its neighbour, down each spur.
        lean = 0.75 * (top - high)
        faces = rolling((along[None] + lean) / 2.6 + 9, high / 7.0, seed=seed + 20, octaves=4) - 0.7 * rolling((along[None] - lean) / 3.4 + 31, high / 9.0, seed=seed + 25, octaves=3)
        seen = step(-soft, soft, top - high) * step(0.10, 0.80, high / np.maximum(top, 0.5)) * step(0, 3, high)
        light = light * (1 - dim * seen * np.clip(1 + 0.95 * faces, 0.25, 1.9))
    value = light[..., None] * np.stack([0.50 + 0 * light, 0.80 + 0 * light, 1.34 + 0 * light], -1)
    coded = np.where(value <= 0.0031308, value * 12.92, 1.055 * np.maximum(value, 0) ** (1 / 2.4) - 0.055) * 255
    j, i = np.meshgrid(np.arange(tall), np.arange(wide), indexing="ij")
    grain = np.stack([hashed(i, j, 0 * i + k, 71) for k in range(3)], -1) - 0.5
    png(os.path.join(ART, "sky.png"), np.clip(np.round(coded + grain), 0, 255))


def make_cloud(size=256):
    """art/cloud.png: noise that tiles, for steam and drifting snow: one slow, two finer."""
    def tiled(cells, seed):
        t = np.arange(size) / size * cells
        i = np.floor(t).astype(int)
        f = t - i
        f = f * f * f * (f * (f * 6 - 15) + 10)
        g = hashed(np.arange(cells)[:, None], np.arange(cells)[None], 0, seed)
        a, b = i % cells, (i + 1) % cells
        row = g[:, a] * (1 - f) + g[:, b] * f
        return row[a] * (1 - f)[:, None] + row[b] * f[:, None]

    def many(cells, seed, octaves):
        out, much, total = 0, 1.0, 0
        for o in range(octaves):
            out = out + much * tiled(cells * 2 ** o, seed + o)
            total += much
            much *= 0.55
        out = out / total
        return (out - out.min()) / (out.max() - out.min())

    layers = np.stack([many(8, 5, 5), many(8, 25, 5), many(16, 45, 4)], -1)
    png(os.path.join(ART, "cloud.png"), np.round(layers * 255))
    # art/grain.png: a number of its own in every texel, green being red (37, 17) texels on:
    # read between two texels it is noise in three dimensions.
    own = hashed(np.arange(256)[:, None], np.arange(256)[None], 0, 91)
    grain = np.stack([own, np.roll(np.roll(own, -17, 0), -37, 1), np.roll(own, 91, 1)], -1)
    png(os.path.join(ART, "grain.png"), np.round(grain * 255))


def make_flakes():
    """art/flakes.glb and the two finer: squares, each flake's four corners at one place in a
    box one metre wide; the picture's corners are theirs (flakes_place.wgsl)."""
    rng = np.random.default_rng(6)
    for name, many in (("flakes_far", 60000), ("flakes_mid", 22000), ("flakes_near", 90)):
        mesh = Mesh()
        at = np.round((rng.random((many, 3)) - 0.5) * 4096) / 4096
        uv = np.array([[0, 0], [1, 0], [1, 1], [0, 1]], float)
        tiny = (np.array([[-1, -1, 0], [1, -1, 0], [1, 1, 0], [-1, 1, 0]]) * 1e-5)
        P = (at[:, None] + tiny[None]).reshape(-1, 3)
        faces = (np.array([[0, 1, 2], [0, 2, 3]])[None] + (np.arange(many) * 4)[:, None, None]).reshape(-1, 3)
        mesh.add("flake", P, np.broadcast_to(UP, P.shape), np.tile(uv, (many, 1)), (1, 1, 1), faces)
        write_glb(name, mesh, {"flake": painted(None, None, None, rough=1.0)})


# Which fir, where, how large: dark ones near, on both sides of the line, smaller towards
# where it is lost.
FIRS = [
    ("fir_a", -9.6, -17.5, 1.02), ("fir_b", -5.2, -19.5, 0.95), ("fir_c", -1.4, -36.0, 1.0), ("fir_b", -3.4, -29.0, 1.0),
    ("fir_c", -7.6, -27.0, 1.15), ("fir_d", -11.5, -31.0, 1.1), ("fir_d", -5.6, -41.0, 1.0), ("fir_d", -1.8, -52.0, 0.9),
    ("fir_d", -9.0, -52.0, 1.1), ("fir_c", -14.0, -24.0, 1.1), ("fir_d", -4.4, -66.0, 1.0), ("fir_d", -2.2, -80.0, 1.0),
    ("fir_a", 10.2, -24.0, 0.98), ("fir_b", 13.4, -29.5, 1.05), ("fir_c", 9.4, -34.0, 1.0), ("fir_b", 17.0, -36.0, 1.1),
    ("fir_d", 11.8, -43.0, 1.05), ("fir_d", 15.6, -49.0, 1.1), ("fir_c", 9.6, -56.0, 1.05), ("fir_d", 20.5, -46.0, 1.1),
    ("fir_d", 12.6, -68.0, 1.0), ("fir_d", 8.9, -78.0, 0.95), ("fir_d", 16.8, -74.0, 1.1), ("fir_d", 10.8, -95.0, 1.0),
]


def make_places():
    """places.luau: where each fir stands, its foot sunk in the snow."""
    with open(os.path.join(os.path.dirname(ART), "places.luau"), "w", encoding="utf-8") as file:
        file.write("-- Written by make.py: which fir stands where, how large, how it is turned. Not edited.\nreturn {\n")
        for i, (name, x, z, size) in enumerate(FIRS):
            y = float(height(np.array([x]), np.array([z]), False)[0]) - 0.25
            file.write("\t{ file = \"%s\", x = %.3f, y = %.3f, z = %.3f, size = %.3f, turn = %.1f },\n" % (name, x, y, z, size, i * 137.5 % 360))
        file.write("}\n")


if __name__ == "__main__":
    make_ground()
