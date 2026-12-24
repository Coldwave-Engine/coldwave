"""A red stag, made of measures: the body as one skin round its muscles (a field of
distances), antlers as tubes, a skeleton under it; and what it does, all one clip: it
drinks, lifts its head, looks this way, walks (in place: director.luau moves it along its
way, by the same numbers), and stands.

It looks along +x; y is up, the ground its feet are on is y = 0. Metres and seconds."""

import math

import numpy as np

from .shapes import Mesh, noise, painted, rolling, spline, step, write_glb
from .stone import around

# The muscles: from, to, how thick at each end, how flat (its width beside its height), how
# softly it goes over into what is there already. Drawn for one side; the other is its mirror.
FLESH = (
    ((0.30, 0.935, 0), (0.04, 0.955, 0), 0.265, 0.250, 0.74, 0.0),           # chest
    ((0.04, 0.955, 0), (-0.34, 1.005, 0), 0.250, 0.200, 0.78, 0.10),         # belly
    ((-0.34, 1.005, 0), (-0.585, 1.000, 0), 0.200, 0.180, 0.86, 0.10),        # rump
    ((0.26, 1.165, 0), (0.02, 1.15, 0), 0.058, 0.050, 1.0, 0.10),            # withers
    ((0.37, 0.98, 0.085), (0.325, 0.75, 0.125), 0.125, 0.082, 1.0, 0.07),    # shoulder
    ((0.40, 1.03, 0), (0.585, 1.30, 0), 0.190, 0.138, 0.80, 0.09),           # neck
    ((0.585, 1.30, 0), (0.745, 1.56, 0), 0.138, 0.090, 0.82, 0.06),
    ((0.50, 0.93, 0), (0.70, 1.27, 0), 0.115, 0.070, 0.80, 0.08),            # the mane under it
    ((0.765, 1.603, 0), (0.865, 1.578, 0), 0.080, 0.070, 0.84, 0.04),        # skull
    ((0.865, 1.578, 0), (1.060, 1.497, 0), 0.060, 0.038, 0.86, 0.035),       # muzzle
    ((0.83, 1.535, 0), (1.03, 1.470, 0), 0.046, 0.027, 0.80, 0.03),          # jaw
    ((1.068, 1.490, 0), (1.078, 1.486, 0), 0.036, 0.034, 0.95, 0.02),        # nose
    ((0.875, 1.618, 0.046), (0.905, 1.606, 0.046), 0.022, 0.018, 1.0, 0.025),  # brow
    ((0.728, 1.650, 0.070), (0.695, 1.700, 0.155), 0.019, 0.043, 1.0, 0.02),   # ear
    ((0.695, 1.700, 0.155), (0.645, 1.755, 0.262), 0.045, 0.006, 1.0, 0.01),
    ((-0.76, 1.075, 0), (-0.825, 0.945, 0), 0.036, 0.020, 1.0, 0.03),        # tail
    ((0.345, 0.84, 0.118), (0.300, 0.725, 0.132), 0.092, 0.070, 1.0, 0.05),  # fore leg
    ((0.300, 0.725, 0.132), (0.335, 0.440, 0.125), 0.066, 0.037, 1.0, 0.04),
    ((0.337, 0.445, 0.125), (0.340, 0.405, 0.125), 0.040, 0.036, 1.0, 0.02),
    ((0.337, 0.42, 0.125), (0.325, 0.150, 0.125), 0.029, 0.0225, 1.0, 0.02),
    ((0.325, 0.132, 0.125), (0.327, 0.118, 0.125), 0.031, 0.029, 1.0, 0.02),
    ((0.325, 0.120, 0.125), (0.365, 0.045, 0.125), 0.024, 0.026, 1.0, 0.015),
    ((0.362, 0.045, 0.125), (0.390, 0.018, 0.125), 0.031, 0.034, 1.0, 0.01),
    ((-0.53, 0.985, 0.085), (-0.435, 0.775, 0.122), 0.168, 0.100, 1.0, 0.12),  # hind leg
    ((-0.435, 0.775, 0.122), (-0.640, 0.520, 0.120), 0.094, 0.043, 1.0, 0.085),
    ((-0.650, 0.505, 0.120), (-0.682, 0.532, 0.120), 0.043, 0.026, 1.0, 0.02),
    ((-0.650, 0.495, 0.120), (-0.615, 0.150, 0.120), 0.034, 0.0255, 1.0, 0.02),
    ((-0.612, 0.132, 0.120), (-0.612, 0.118, 0.120), 0.033, 0.031, 1.0, 0.02),
    ((-0.612, 0.120, 0.120), (-0.572, 0.045, 0.120), 0.026, 0.028, 1.0, 0.015),
    ((-0.575, 0.045, 0.120), (-0.545, 0.018, 0.120), 0.032, 0.035, 1.0, 0.01),
)
ANTLER = ((0.760, 1.672, 0.045), (0.735, 1.735, 0.085), (0.655, 1.880, 0.205), (0.590, 2.045, 0.315), (0.580, 2.220, 0.375), (0.640, 2.390, 0.385), (0.725, 2.505, 0.350))
TINES = (
    (0.06, ((0.850, 1.735, 0.110), (0.960, 1.800, 0.135), (1.020, 1.925, 0.135)), 0.0135), (0.20, ((0.800, 1.850, 0.200), (0.885, 1.930, 0.235), (0.930, 2.045, 0.235)), 0.0115),
    (0.50, ((0.690, 2.085, 0.355), (0.790, 2.150, 0.375), (0.850, 2.265, 0.365)), 0.0125), (0.80, ((0.560, 2.430, 0.450), (0.510, 2.545, 0.470)), 0.0115), (0.86, ((0.700, 2.470, 0.440), (0.735, 2.610, 0.465)), 0.0115),
)
# Joints: name, parent, place. The legs' second names are for the left (+z) side.
SPINE = (("root", None, (-0.55, 1.05, 0)), ("back", "root", (-0.20, 1.06, 0)), ("chest", "back", (0.18, 1.06, 0)), ("neck0", "chest", (0.40, 1.06, 0)), ("neck1", "neck0", (0.50, 1.20, 0)),
         ("neck2", "neck1", (0.60, 1.34, 0)), ("neck3", "neck2", (0.69, 1.48, 0)), ("head", "neck3", (0.765, 1.60, 0)), ("tail", "root", (-0.75, 1.09, 0)))
FORE = (("shoulder", "chest", (0.375, 0.98, 0.10)), ("elbow", None, (0.300, 0.735, 0.13)), ("knee", None, (0.338, 0.425, 0.125)), ("fetlock", None, (0.325, 0.125, 0.125)))
HIND = (("hip", "root", (-0.545, 0.99, 0.09)), ("stifle", None, (-0.425, 0.77, 0.128)), ("hock", None, (-0.652, 0.505, 0.120)), ("ankle", None, (-0.612, 0.125, 0.120)))


def joints():
    out = list(SPINE)
    for side, z in (("l", 1), ("r", -1)):
        out.append(("ear_" + side, "head", (0.728, 1.650, 0.070 * z)))
        for chain in (FORE, HIND):
            before = chain[0][1]
            for name, _, at in chain:
                out.append((name + "_" + side, before, (at[0], at[1], at[2] * z)))
                before = name + "_" + side
    return out


def far_from(P, a, b):
    ab = np.asarray(b, float) - a
    t = np.clip((P - a) @ ab / (ab @ ab), 0, 1)
    return np.linalg.norm(P - a - t[..., None] * ab, axis=-1), t


def body(cell=0.0085):
    """The skin round the muscles, as places and triangles."""
    low, high = np.array([-0.95, -0.03, -0.32]), np.array([1.16, 1.80, 0.32])
    size = np.ceil((high - low) / cell).astype(int) + 1
    axes = [low[k] + cell * np.arange(size[k]) for k in range(3)]
    P = np.stack(np.meshgrid(*axes, indexing="ij"), -1)
    P[..., 2] = np.abs(P[..., 2])
    D = np.full(tuple(size), 9.0)
    for a, b, ra, rb, flat, soft in FLESH:
        a, b = np.asarray(a, float), np.asarray(b, float)
        reach = max(ra, rb) + soft + 0.05
        cut = tuple(slice(max(0, int((min(a[k], b[k]) - reach - axes[k][0]) / cell)), int((max(a[k], b[k]) + reach - axes[k][0]) / cell) + 2) for k in range(2))
        Q = P[cut] * [1, 1, 1 / flat]
        d, t = far_from(Q, a * [1, 1, 1 / flat], b * [1, 1, 1 / flat])
        d = d - (ra + (rb - ra) * t)
        had = D[cut]
        h = np.maximum(soft - np.abs(had - d), 0) / max(soft, 1e-6)
        D[cut] = np.minimum(had, d) - h * h * soft * 0.25
    # A winter coat: shaggy under the neck and on the breast, close everywhere else.
    x, y, z = P[..., 0], P[..., 1], P[..., 2]
    near = np.abs(D) < 0.05
    shag = step(0.20, 0.45, x[near]) * step(1.52, 1.30, y[near]) * step(0.72, 0.90, y[near])
    hair = noise(x[near] * 34, y[near] * 9, z[near] * 34, 1501) * 0.6 + noise(x[near] * 70, y[near] * 17, z[near] * 70, 1502) * 0.4
    D[near] -= 0.0155 * shag * (0.35 + hair) + 0.0022 * noise(x[near] * 45, y[near] * 20, z[near] * 45, 1503)

    # The surface: a corner in every cell it goes through, a quad for every edge it crosses.
    inside = D < 0
    n = np.array(D.shape) - 1
    total, count = np.zeros((*n, 3)), np.zeros(n)
    for axis in range(3):
        b, c = (axis + 1) % 3, (axis + 2) % 3
        lead = [slice(None)] * 3
        lead[axis] = slice(0, -1)
        tail = [slice(None)] * 3
        tail[axis] = slice(1, None)
        d0, d1 = D[tuple(lead)], D[tuple(tail)]
        cross = (d0 < 0) != (d1 < 0)
        t = np.where(cross, d0 / np.where(cross, d0 - d1, 1.0), 0.0)
        for db in (0, 1):
            for dc in (0, 1):
                cut = [slice(None)] * 3
                cut[b], cut[c] = slice(db, n[b] + db), slice(dc, n[c] + dc)
                here, at = cross[tuple(cut)], t[tuple(cut)]
                count += here
                total[..., axis] += np.where(here, at, 0)
                total[..., b] += db * here
                total[..., c] += dc * here
    live = count > 0
    index = np.full(tuple(n), -1)
    index[live] = np.arange(live.sum())
    corner = np.stack(np.nonzero(live), 1)
    V = low + cell * (corner + total[live] / count[live][:, None])
    faces = []
    for axis in range(3):
        b, c = (axis + 1) % 3, (axis + 2) % 3
        cut = [slice(1, -1)] * 3
        cut[axis] = slice(0, -1)
        far = list(cut)
        far[axis] = slice(1, None)
        a0, a1 = inside[tuple(cut)], inside[tuple(far)]
        at = np.stack(np.nonzero(a0 != a1), 1) + [0 if k == axis else 1 for k in range(3)]
        out = a0[a0 != a1]
        eb, ec = np.eye(3, dtype=int)[b], np.eye(3, dtype=int)[c]
        q = np.stack([index[tuple((at - eb - ec).T)], index[tuple((at - ec).T)], index[tuple(at.T)], index[tuple((at - eb).T)]], 1)
        q = np.where(out[:, None], q, q[:, ::-1])
        faces.append(np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]))
    return V, np.concatenate(faces)


def moved_by(P):
    """Which four joints move each place, and how much each."""
    rig = joints()
    place = {name: np.asarray(at, float) for name, _, at in rig}
    ends = {"root": (-0.72, 1.02, 0), "back": place["chest"], "chest": (0.36, 1.0, 0), "neck0": place["neck1"], "neck1": place["neck2"], "neck2": place["neck3"], "neck3": place["head"], "head": (1.07, 1.49, 0), "tail": (-0.83, 0.94, 0)}
    thick = {"root": 0.19, "back": 0.23, "chest": 0.25, "neck0": 0.17, "neck1": 0.145, "neck2": 0.12, "neck3": 0.095, "head": 0.075, "tail": 0.035}
    for side, z in (("l", 1), ("r", -1)):
        ends["ear_" + side] = (0.672, 1.722, 0.232 * z)
        thick["ear_" + side] = 0.03
        for chain, last, sizes in ((FORE, (0.39, 0.02, 0.125), (0.105, 0.052, 0.027, 0.03)), (HIND, (-0.545, 0.02, 0.12), (0.135, 0.065, 0.030, 0.03))):
            for k, (name, _, _) in enumerate(chain):
                ends[name + "_" + side] = place[chain[k + 1][0] + "_" + side] if k < 3 else np.array([last[0], last[1], last[2] * z])
                thick[name + "_" + side] = sizes[k]
    W = np.zeros((len(P), len(rig)))
    for j, (name, _, _) in enumerate(rig):
        d, _ = far_from(P, place[name], np.asarray(ends[name], float))
        W[:, j] = 1.0 / np.maximum(d / thick[name], 0.18) ** 5
        if name[-2:] in ("_l", "_r"):
            # A leg moves its own side, and no more than the flesh round it.
            z = P[:, 2] if name.endswith("_l") else -P[:, 2]
            W[:, j] *= step(-0.02, 0.05, z)
            if name[:3] in ("sho", "hip"):
                W[:, j] *= step(1.12, 0.86, P[:, 1])
        if name.startswith("ear"):
            W[:, j] *= step(0.085, 0.12, np.abs(P[:, 2])) * step(1.62, 1.66, P[:, 1])
        if name == "tail":
            W[:, j] *= step(-0.74, -0.79, P[:, 0])
    which = np.argsort(-W, 1)[:, :4]
    much = np.take_along_axis(W, which, 1)
    return which, much / much.sum(1, keepdims=True)


def about(axis, angle):
    """Turns about x, y or z by these angles, as quaternions."""
    q = np.zeros((len(angle), 4))
    q[:, "xyz".index(axis)], q[:, 3] = np.sin(angle / 2), np.cos(angle / 2)
    return q


def times(a, b):
    ax, ay, az, aw = a.T
    bx, by, bz, bw = b.T
    return np.stack([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz], 1)


def keyed(t, *keys):
    """A value through (second, value) keys, at rest at each."""
    out = np.full(len(t), float(keys[0][1]))
    for (a, u), (b, v) in zip(keys, keys[1:]):
        out = np.where(t >= a, u + (v - u) * step(a, b, t), out)
    return out


LIFTS, LOOKS, GOES, SPEED, STRIDE = 1.9, 3.7, 6.2, 1.30, 1.52 * 6 / 7
STOPS = GOES + 0.55 + 7 * STRIDE / SPEED          # after seven whole strides it stands as it did


def deed(seconds=16.0, rate=30):
    """What it does, second by second: every joint's turn, and how its hips rise and fall."""
    t = np.arange(int(seconds * rate) + 1) / rate
    down = keyed(t, (0, 1), (LIFTS, 1), (LIFTS + 1.35, 0))                         # its head at the water
    sip = 0.030 * np.sin(t * 2.4) * down
    look = keyed(t, (0, 0), (LOOKS - 0.35, 0), (LOOKS + 0.40, 1), (GOES - 0.55, 1), (GOES + 0.35, 0))
    # The way it has gone, from a stand up to its pace.
    pace = SPEED * (step(GOES, GOES + 1.1, t) - step(STOPS - 0.6, STOPS + 0.6, t))
    gone = np.concatenate([[0], np.cumsum((pace[1:] + pace[:-1]) / 2) / rate])
    going = pace / SPEED
    beat = 2 * math.pi * gone / STRIDE
    turns = {}
    wave = lambda a, w, p: a * np.sin(t * w + p)
    proud = step(STOPS, STOPS + 1.3, t)
    nod = 0.055 * going * np.sin(2 * beat + 0.6)
    turns["back"] = about("z", -0.02 * down + 0.012 * going * np.sin(2 * beat))
    turns["chest"] = about("z", -0.035 * down)
    share = ((0.38, 0.0), (0.27, 0.10), (0.21, 0.22), (0.14, 0.26))
    for k, (much, yaw) in enumerate(share):
        bend = -2.30 * much * (down + sip * 0.4) + 0.06 * (1 - down) * (k == 0) - 0.16 * going * (k < 2) + nod * (k in (0, 2)) + wave(0.008, 0.9, k) + 0.045 * proud
        turns["neck%d" % k] = times(about("y", -yaw * 1.25 * look), about("z", bend))
    turns["head"] = times(about("y", -0.62 * look), times(about("x", 0.05 * look), about("z", 1.22 * down + sip - 0.10 * (1 - down) - 0.7 * nod + 0.10 * going - 0.10 * proud + wave(0.012, 1.3, 1.0))))
    flick = lambda a, b: np.exp(-((t - a) / 0.09) ** 2) - np.exp(-((t - b) / 0.10) ** 2)
    turns["ear_l"] = about("y", 0.35 * look - 0.55 * flick(2.9, 3.15) - 0.5 * flick(5.0, 5.2) - 0.5 * flick(14.7, 14.95) + 0.25 * down)
    turns["ear_r"] = about("y", -0.35 * look + 0.55 * flick(1.1, 1.3) + 0.6 * flick(4.6, 4.8) - 0.25 * down)
    turns["tail"] = times(about("x", 0.5 * flick(0.7, 0.95) + 0.5 * flick(4.2, 4.45)), about("z", wave(0.05, 1.7, 0)))
    bob = -0.035 * going - 0.014 * going * np.cos(2 * beat) - 0.030 * down
    root = np.stack([0 * gone, bob, 0.012 * going * np.sin(beat)], 1) + np.asarray(SPINE[0][2])
    turns["root"] = times(about("x", 0.02 * going * np.sin(beat)), about("z", -0.020 * down + 0.010 * going * np.cos(2 * beat)))
    lean = -0.020 * down + 0.010 * going * np.cos(2 * beat)
    trunk = {"hip": lean, "shoulder": lean + (-0.02 * down + 0.012 * going * np.sin(2 * beat)) - 0.035 * down}

    # The way it goes over the bottom, as director.luau has it: forward is (cos, -sin) of
    # `way` in (x, z), left is (sin, cos).
    way = np.radians(180 - 86 * step(6.2, 8.7, t) + 92 * step(11.6, 13.9, t))
    ahead, left = np.stack([np.cos(way), -np.sin(way)], 1), np.stack([np.sin(way), np.cos(way)], 1)
    moves = ahead * pace[:, None]
    stood = np.concatenate([[[0, 0]], np.cumsum((moves[1:] + moves[:-1]) / 2, 0) / rate])

    def under(g, foot):
        """Where on the bottom a foot hangs as the body has gone `g` metres."""
        turned, over = np.interp(g, gone, way), g - np.clip(g, 0, gone[-1])
        cos, sin = np.cos(turned), np.sin(turned)
        at = np.stack([np.interp(g, gone, stood[:, k]) for k in (0, 1)], 1)
        return at + np.stack([cos * (over + foot[0]) + sin * foot[2], -sin * (over + foot[0]) + cos * foot[2]], 1)

    # Each foot stands where it came down, on that one place of the bottom however the body
    # turns, until the body has gone past it.
    for chain, begins in ((HIND, 0.0), (FORE, 0.27)):
        for side, half in (("l", 0.0), ("r", 0.5)):
            duty = 0.62
            u = gone / STRIDE + begins + half + 0.10
            f = u - np.floor(u)
            s = np.clip((f - duty) / (1 - duty), 0, 1)
            # On the ground it goes back as the body goes on; in the air it comes forward.
            foot = np.asarray(chain[3][2], float) * [1, 1, 1 if side == "l" else -1]
            middle = (np.floor(u) + 0.5 * duty - begins - half - 0.10) * STRIDE
            at = under(middle, foot) + (under(middle + STRIDE, foot) - under(middle, foot)) * step(0.0, 1.0, s)[:, None] - stood
            x, aside = (at * ahead).sum(1) - foot[0], (at * left).sum(1) - foot[2]
            up = np.where(f < duty, 0.0, np.sin(math.pi * s) ** 2 * 0.17) * np.clip(going * 1.6, 0, 1)
            if chain is FORE:
                # As it drinks its fore feet stand apart, one before the other.
                x = x + down * (0.30 if side == "l" else -0.27)
            else:
                # Where it stands its hind feet are under it: a short step out of that as it
                # goes, and one back into it as it has stopped.
                here = keyed(t, (0, 1), (GOES - 0.15 + half * 0.5, 1), (GOES + 0.30 + half * 0.5, 0), (STOPS - 0.30 + half * 0.7, 0), (STOPS + 0.25 + half * 0.7, 1))
                x = x * (1 - 0.62 * here)
                up = up + 0.09 * np.sin(math.pi * here)
            legs(turns, chain, side, x, aside, up, root, trunk[chain[0][0]], going * np.sin(math.pi * s) ** 2, f, going)
    return t, turns, root


def legs(turns, chain, side, x, aside, up, root, lean, air, f, going):
    """One leg's joints for a foot `x` before and `aside` (to the left) of where it hangs, `up`
    off the ground; `air` is how far it is into a step in the air, up to 1 in its middle."""
    top, second, third, foot = (np.asarray(c[2][:2], float) for c in chain)
    fore = chain is FORE
    c, s = np.cos(lean), np.sin(lean)
    hips = np.asarray(SPINE[0][2][:2])
    d = top - hips
    at = root[:, :2] - np.stack([root[:, 0], 0 * root[:, 0]], 1) + np.stack([d[0] * c - d[1] * s, d[0] * s + d[1] * c], 1)
    at[:, 0] += hips[0]
    goal = np.stack([foot[0] + x, foot[1] + up], 1)
    # On the ground the leg under the upper bone keeps its length, all but straight, and the
    # upper bone gives; it opens only for a foot too far off. In the air the upper bone follows
    # the foot a little, and the two under it reach it.
    v, w, way = second - top, foot - top, goal - at
    a, b = np.linalg.norm(third - second), np.linalg.norm(foot - third)
    upper, far, under = np.linalg.norm(v), np.linalg.norm(way, axis=1), np.linalg.norm(foot - second)
    # Before it is at full stretch it gives way softly: no knee snaps straight.
    most, soft = upper + 0.998 * (a + b), 0.030
    near = np.where(far < most - soft, far, most - soft * np.exp(-(far - most + soft) / soft))
    goal, way, far = at + way * (near / far)[:, None], way * (near / far)[:, None], near
    under = np.clip(far - 0.985 * upper, under * 0.998, (a + b) * 0.998)
    gives = np.arccos(np.clip((upper * upper + far * far - under * under) / (2 * upper * far), -1, 1))
    ground = np.arctan2(way[:, 1], way[:, 0]) + np.sign(w[0] * v[1] - w[1] * v[0]) * gives - math.atan2(v[1], v[0])
    ground = (ground + math.pi) % (2 * math.pi) - math.pi
    free = (0.42 if fore else 0.36) * np.arctan2(x, 0.95) + (0.25 if fore else 0.30) * air
    swing = ground + (free - ground) * 0.6 * air
    knee = at + np.stack([v[0] * np.cos(swing) - v[1] * np.sin(swing), v[0] * np.sin(swing) + v[1] * np.cos(swing)], 1)
    way = goal - knee
    long = np.linalg.norm(way, axis=1)
    reach = np.clip(long, abs(a - b) + 1e-3, (a + b) * 0.9995)
    inner = np.arccos(np.clip((a * a + reach * reach - b * b) / (2 * a * reach), -1, 1))
    head = np.arctan2(way[:, 1], way[:, 0])
    first = head + (inner if fore else -inner)
    mid = knee + a * np.stack([np.cos(first), np.sin(first)], 1)
    last = np.arctan2(goal[:, 1] - mid[:, 1], goal[:, 0] - mid[:, 0])
    rest = lambda p, q: math.atan2(q[1] - p[1], q[0] - p[0])
    wrap = lambda q: (q + math.pi) % (2 * math.pi) - math.pi
    g0, g1, g2 = swing, wrap(first - rest(second, third)), wrap(last - rest(third, foot))
    # The foot hangs while it is in the air, and rolls over its toe as it leaves.
    g3 = g2 * 0.35 - (0.8 if fore else 0.6) * air - 0.35 * going * step(0.44, 0.62, f) * step(0.84, 0.66, f)
    names = [name + "_" + side for name, _, _ in chain]
    for name, q in zip(names, (g0 - lean, g1 - g0, g2 - g1, g3 - g2)):
        turns[name] = about("z", q)
    # To the side the whole leg swings from the body.
    turns[names[0]] = times(about("x", -np.arcsin(aside / (top[1] - foot[1]))), turns[names[0]])


def make_stag():
    P, F = body()
    N = around(P, F)
    mesh = Mesh()
    # A dark winter coat, paler behind and under, the legs and the muzzle nearly black.
    x, y, z = P.T
    tone = np.array([0.40, 0.31, 0.23])[None] * (1 + 0.10 * rolling(x * 9, y * 9, z * 9, 1510, octaves=3))[:, None]
    pale = step(-0.62, -0.74, x) * step(0.80, 0.90, y) + 0.35 * step(0.80, 0.70, y) * step(-0.45, -0.2, x) * step(0.25, 0.0, x)
    dark = np.clip(step(0.62, 0.40, y) * 0.7 + step(1.0, 1.06, x) * step(1.4, 1.42, y) + 0.45 * step(0.25, 0.5, x) * step(0.80, 1.0, y) * step(1.5, 1.35, y), 0, 1)
    tone = tone * (1 - 0.55 * dark[:, None]) + np.array([0.26, 0.22, 0.17]) * pale[:, None]
    mesh.add("coat", P, N, np.stack([x, y], 1), tone, F, np.stack([np.zeros(len(P)), step(0.1, 0.9, 1 - dark)], 1))
    horns = []
    before = len(P)
    for side in (1, -1):
        beam = spline(np.array(ANTLER) * [1, 1, side], 120)
        s = np.linspace(0, 1, 120)
        rough = lambda turn, along: 0.07 * np.sin(turn * 5 + 5 * along) + 0.07 * noise(np.cos(turn) + along * 5, np.sin(turn), along * 6, 1520)
        mesh.tube("coat", beam, np.interp(s, [0, 0.03, 0.08, 0.6, 1], [0.030, 0.028, 0.0205, 0.0165, 0.0055]), sides=28, color=(0.36, 0.29, 0.21), rough=rough)
        for h, way, thick in TINES:
            root = beam[int(h * 119)]
            line = spline(np.vstack([root, np.array(way) * [1, 1, side]]), 48)
            mesh.tube("coat", line, np.interp(np.linspace(0, 1, 48), [0, 0.5, 1], [thick, thick * 0.8, 0.002]), sides=20, color=(0.46, 0.39, 0.30), rough=rough)
    part = mesh.parts["coat"]
    count = sum(len(p) for p in part["p"])
    which, much = moved_by(P)
    names = [name for name, _, _ in joints()]
    horn = np.zeros((count - before, 4), int) + names.index("head")
    rig = {"joints": joints(), "which": {"coat": np.concatenate([which, horn])}, "much": {"coat": np.concatenate([much, np.tile([1.0, 0, 0, 0], (count - before, 1))])}, "clips": {"deed": deed()}}
    write_glb("stag", mesh, {"coat": painted(None, None, None, rough=0.85)}, rig)
