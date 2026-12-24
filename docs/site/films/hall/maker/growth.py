"""What took the hall back: ivy that hangs from every broken edge and climbs the last wall,
grass on the wall tops, ferns at the water. Every leaf is a leaf's own shape, folded at its
rib; none is a card with a picture on it."""

import math

import numpy as np

from .fallen import HEAPS
from .hall import END, GATE, HALF, LANCET, LANCETS, LEFT, OFF, RIBS, RIGHT, SILL, SPRING, WALL, WEB, end_courses, end_open, side_courses, vault_courses, wall_gone
from .shapes import UP, Mesh, painted, rolling, spline, unit, write_glb

# Half an ivy leaf's outline from its stalk to its tip, and where on its rib each place of
# it is drawn from; a rounder young one; a drop for the small ones.
LOBED = ((0.0, 0.0, 0.0), (0.17, -0.11, 0.02), (0.36, -0.05, 0.06), (0.56, 0.20, 0.16), (0.31, 0.37, 0.30), (0.36, 0.60, 0.45), (0.16, 0.76, 0.68), (0.0, 1.0, 1.0))
HEART = ((0.0, 0.0, 0.0), (0.20, -0.13, 0.02), (0.41, 0.02, 0.10), (0.44, 0.27, 0.28), (0.30, 0.56, 0.50), (0.13, 0.80, 0.74), (0.0, 1.0, 1.0))
GREENS = np.array([(0.21, 0.30, 0.13), (0.27, 0.37, 0.15), (0.17, 0.25, 0.13), (0.35, 0.44, 0.18), (0.24, 0.33, 0.17)])


def leaf(half, fine):
    """A leaf's places (across, along, lift), the lift's slopes, and its triangles; `fine`:
    how many places between two of the outline's."""
    q = np.asarray(half, float)
    if fine > 1:
        ends = np.vstack([q[0] * [-1, 1, 1], q, q[-1] * [-1, 1, 1] - [q[-2][0], 0, 0]])
        out = []
        for i in range(1, len(ends) - 2):
            for t in np.arange(fine) / fine:
                a, b, c, d = ends[i - 1:i + 3]
                out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
        q = np.vstack(out + [q[-1:]])
        q[:, 2] = np.maximum.accumulate(np.clip(q[:, 2], 0, 1))
        q[:, 0] = np.maximum(q[:, 0], 0)
    m = len(q)
    rib = np.stack([0 * q[:, 2], q[:, 2]], 1)
    flat = np.concatenate([rib, q[:, :2], q[:, :2] * [-1, 1]])
    i = np.arange(m - 1)
    F = np.concatenate([np.stack([i, m + i, m + i + 1], 1), np.stack([i, m + i + 1, i + 1], 1), np.stack([i, 2 * m + i + 1, 2 * m + i], 1), np.stack([i, i + 1, 2 * m + i + 1], 1)])
    x, y = flat[:, 0], flat[:, 1]
    lift = 0.30 * np.abs(x) - 0.26 * y * y + 0.035 * np.sin(9 * y) * np.abs(x) * 2
    slope = np.stack([0.30 * np.sign(x), -0.52 * y], 1)
    return flat, lift, slope, F


class Leaves:
    """Leaves gathered: where each hangs, the way its tip goes, the way it faces."""

    def __init__(self, shape):
        self.shape = shape
        self.kept = []

    def add(self, at, ahead, face, size, color, sway):
        n = len(at)
        self.kept.append([np.broadcast_to(np.asarray(v, float), (n, w)).astype(float) for v, w in ((at, 3), (ahead, 3), (face, 3), (np.reshape(size, (-1, 1)), 1), (color, 3), (np.reshape(sway, (-1, 1)), 1))])

    def into(self, mesh, material, seed):
        if not self.kept:
            return
        at, ahead, face, size, color, sway = (np.concatenate(v) for v in zip(*self.kept))
        flat, lift, slope, F = self.shape
        n, k = len(at), len(flat)
        ahead = unit(ahead)
        face = unit(face - ahead * np.sum(face * ahead, 1, keepdims=True))
        side = np.cross(ahead, face)
        P = at[:, None] + size[:, None] * (flat[None, :, :1] * side[:, None] + flat[None, :, 1:] * ahead[:, None] + lift[None, :, None] * face[:, None])
        N = unit(face[:, None] - side[:, None] * slope[None, :, :1] - ahead[:, None] * slope[None, :, 1:])
        own = np.random.default_rng(seed).random(n)
        uv = np.broadcast_to(flat[None], (n, k, 2))
        uv2 = np.stack([np.broadcast_to(own[:, None], (n, k)), np.broadcast_to(sway, (n, k))], -1)
        faces = (F[None] + np.arange(n)[:, None, None] * k).reshape(-1, 3)
        mesh.add(material, P, N, uv, np.broadcast_to(color[:, None], (n, k, 3)).reshape(-1, 3), faces, uv2)


def greens(rng, n, light=1.0):
    c = GREENS[rng.integers(len(GREENS), size=n)] * rng.uniform(0.75, 1.2, (n, 1)) * light
    old = rng.random(n) < 0.05
    return np.where(old[:, None], np.array([0.44, 0.36, 0.15]) * rng.uniform(0.7, 1.1, (n, 1)), c)


def hang(rng, mesh, leaves, root, out, long, size=(0.030, 0.058), over=0.35):
    """One strand: over the edge the way `out` goes, then down by its own weight, a leaf
    every few centimetres, left and right by turns, the smaller the nearer its end."""
    step_ = 0.042
    count = max(int(long / step_), 4)
    d = unit(np.asarray(out, float) * over + UP * 0.12 + rng.normal(0, 0.15, 3))
    places = [np.asarray(root, float)]
    for i in range(count):
        d = unit(d * 0.80 - UP * 0.24 + rng.normal(0, 0.085, 3))
        places.append(places[-1] + d * step_)
    line = np.array(places)
    s = np.arange(len(line)) * step_
    sway = 0.011 * s ** 1.7
    n = len(line)
    ahead = unit(np.gradient(line, axis=0))
    turn = rng.random() * 6.28 + np.cumsum(rng.normal(0, 0.5, n))
    first = unit(np.cross(ahead, np.array([0.3, 0.1, 1.0])))
    second = np.cross(ahead, first)
    off = first * np.cos(turn)[:, None] + second * np.sin(turn)[:, None]
    off = off * np.where(np.arange(n) % 2, 1, -1)[:, None]
    off = unit(off * [1, 0.2, 1] + np.asarray(out) * 0.25)
    keep = rng.random(n) < 0.93
    small = 1 - 0.5 * (s / s[-1]) ** 1.5
    leaves.add((line + off * 0.012)[keep], (off * 0.75 - UP * 0.70 + rng.normal(0, 0.22, (n, 3)))[keep], (off * 0.55 + UP * 0.70 + rng.normal(0, 0.25, (n, 3)))[keep],
               (rng.uniform(*size, n) * small * 1.25)[keep], greens(rng, n)[keep], sway[keep])
    thin = np.linspace(0.0026, 0.0010, n)
    turned = np.linspace(0, 2 * math.pi, 5)
    P = line[:, None] + thin[:, None, None] * (first[:, None] * np.cos(turned)[None, :, None] + second[:, None] * np.sin(turned)[None, :, None])
    mesh.grid("leaf", P, np.zeros((n * 5, 2)) + [0.02, 0.5], (0.24, 0.20, 0.13), wrap=True, uv2=np.stack([np.full((n, 5), 2.5), np.broadcast_to(sway[:, None], (n, 5))], -1))


def climb(rng, leaves, places, out, thick, size=(0.034, 0.070)):
    """Ivy on a wall: leaves at these places, off it by up to `thick`, tips down and out,
    lapping over one another."""
    n = len(places)
    out = np.broadcast_to(np.asarray(out, float), (n, 3))
    side = unit(np.cross(UP, out) + 1e-9)
    lift = rng.random(n)
    leaves.add(places + out * (0.015 + thick * lift)[:, None], -UP * 0.75 + side * rng.normal(0, 0.55, n)[:, None] + out * rng.uniform(0.05, 0.6, n)[:, None],
               out * 0.8 + UP * 0.42 + rng.normal(0, 0.22, (n, 3)), rng.uniform(*size, n), greens(rng, n) * (0.55 + 0.55 * lift)[:, None], 0.0012 * lift)


def sheets(mesh, material, lines, widths, colors, own, sway, across=3, fold=0.35):
    """Blades: each a strip along its line (n by m by 3), folded at its rib."""
    n, m = lines.shape[:2]
    ahead = unit(np.gradient(lines, axis=1))
    side = unit(np.cross(ahead, UP + np.array([1e-3, 0, 2e-3])))
    face = np.cross(side, ahead)
    q = np.linspace(-1, 1, across)
    half = widths[:, :, None] / 2
    P = lines[:, :, None] + side[:, :, None] * (half * q)[..., None] + face[:, :, None] * (half * fold * np.abs(q))[..., None]
    N = unit(face[:, :, None] - side[:, :, None] * (fold * np.sign(q))[None, None, :, None])
    a = (np.arange(n)[:, None, None] * (m * across) + np.arange(m - 1)[None, :, None] * across + np.arange(across - 1)[None, None]).reshape(-1)
    F = np.stack([a, a + 1, a + across, a + 1, a + across + 1, a + across], 1).reshape(-1, 3)
    uv = np.stack([np.broadcast_to(q * 0.5, (n, m, across)), np.broadcast_to(np.linspace(0, 1, m)[None, :, None], (n, m, across))], -1)
    uv2 = np.stack([np.broadcast_to(1.0 + own[:, None, None], (n, m, across)), np.broadcast_to(sway[:, :, None], (n, m, across))], -1)
    mesh.add(material, P, N, uv, np.repeat(colors[:, :, None], across, 2).reshape(-1, 3), F, uv2)


def tuft(rng, at, out, count=22, tall=(0.12, 0.36)):
    """A tuft of grass: `at` its foot, leaning the way `out` goes."""
    m = 7
    q = np.linspace(0, 1, m)
    a = rng.random(count) * 6.28
    spread = np.stack([np.cos(a), 0 * a, np.sin(a)], 1)
    long = rng.uniform(*tall, count)
    droop = rng.uniform(0.4, 1.5, count)
    way = unit(spread * rng.uniform(0.2, 1.0, (count, 1)) + np.asarray(out) * 0.45)
    lines = np.asarray(at) + spread[:, None] * 0.018 + way[:, None] * (long[:, None] * (0.75 * q ** 1.5))[..., None] + UP * (long[:, None] * (1.05 * q - 0.62 * droop[:, None] * q ** 2.3) - 0.02)[..., None]
    widths = rng.uniform(0.0035, 0.0060, count)[:, None] * np.interp(q, [0, 0.3, 0.7, 1], [0.8, 1.0, 0.65, 0.05])
    dry = rng.random(count) < 0.25
    tint = np.where(dry[:, None], np.array([0.50, 0.44, 0.24]), np.array([0.27, 0.37, 0.14])) * rng.uniform(0.7, 1.25, (count, 1))
    return lines, widths, tint[:, None] * (0.45 + 0.55 * q)[None, :, None], rng.random(count), (0.010 * long[:, None] / 0.3 * q[None] ** 2)


def fern(rng, mesh, at, size, fronds=11, lean=(0.0, 0.0)):
    """A fern: fronds that arch out of one crown, each with its two rows of toothed leaflets,
    long low down and none at the tip."""
    lines, widths, colors, owns, sways = [], [], [], [], []
    for i in range(fronds):
        a = 2.4 * i + rng.normal(0, 0.25)
        out = unit(np.array([math.cos(a), 0, math.sin(a)]) + np.array([lean[0], 0, lean[1]]))
        long = size * rng.uniform(0.75, 1.1)
        rise, droop = rng.uniform(0.75, 1.25), rng.uniform(0.75, 1.25)
        s = np.linspace(0, 1, 9)
        rib = np.asarray(at) + out * (long * (0.30 * s + 0.62 * s ** 1.8))[:, None] + UP * (long * (rise * 0.95 * s - droop * 0.72 * s ** 2.4))[:, None]
        rib = spline(rib, 34)
        tint = np.array([0.24, 0.36, 0.12]) * rng.uniform(0.8, 1.25)
        t = np.linspace(0, 1, 34)
        lines.append(np.stack([np.interp(np.linspace(0, 1, 19), t, rib[:, c]) for c in range(3)], 1))
        widths.append(np.linspace(0.0050, 0.0012, 19) * size / 0.5)
        colors.append(np.broadcast_to(np.array([0.30, 0.27, 0.12]), (19, 3)))
        owns.append(rng.random())
        sways.append(0.010 * np.linspace(0, 1, 19) ** 2)
        ahead = unit(np.gradient(rib, axis=0))
        side = unit(np.cross(ahead, UP))
        up = np.cross(side, ahead)
        count = 27
        for j in range(count):
            h = 0.13 + 0.86 * (j / count) ** 0.95
            k = h * 33
            spot = np.array([np.interp(k, np.arange(34), rib[:, c]) for c in range(3)])
            e = min(int(k), 33)
            leaf_long = long * 0.215 * math.sin(math.pi * min(0.18 + 0.86 * h, 1.0)) ** 0.8 * rng.uniform(0.88, 1.1)
            for way in (-1, 1):
                q = np.linspace(0, 1, 19)
                go = unit(side[e] * way + ahead[e] * (0.28 + 0.35 * h) + rng.normal(0, 0.06, 3))
                line = spot + go * (leaf_long * q)[:, None] + up[e] * (leaf_long * (0.10 * q - 0.24 * q ** 2 * rng.uniform(0.5, 1.5)))[:, None]
                teeth = 0.68 + 0.32 * np.abs(np.sin(q * math.pi * 9.0))
                lines.append(line)
                widths.append(leaf_long * 0.27 * np.interp(q, [0, 0.08, 0.45, 0.8, 1.0], [0.55, 1.0, 0.85, 0.45, 0.04]) * teeth)
                colors.append(tint * (0.72 + 0.4 * q)[:, None] * rng.uniform(0.9, 1.1))
                owns.append(rng.random())
                sways.append(np.full(19, 0.010 * h * h))
    sheets(mesh, "leaf", np.array(lines), np.array(widths), np.array(colors), np.array(owns), np.array(sways), across=3, fold=0.22)


def vault_height(x):
    return SPRING + math.sqrt(max(WEB ** 2 - (abs(x) + OFF) ** 2, 0.0))


def standing():
    """Whether the vault stands over a place, how high the end wall does, whether a side wall
    stands at a place, and that wall's free tops."""
    kept = {True: [], False: []}
    for right, web in vault_courses():
        kept[right] += [stone[:4] for stone in web.stand(narrow=1.3)[0]]
    kept = {right: np.array(stones) for right, stones in kept.items()}

    def over(x, z):
        y, q = vault_height(x), kept[x > 0]
        return bool(np.any((q[:, 0] - 0.02 < z) & (z < q[:, 1] + 0.02) & (np.abs(q[:, 2] + 0.15 - y) < 0.16)))

    tops = np.array(end_courses().stand()[1])

    def top(x):
        at = tops[(tops[:, 0] <= x) & (x <= tops[:, 1]), 2]
        return float(at.max()) if len(at) else 5.0

    walls, free_ = {}, {}
    for side in (LEFT, RIGHT):
        done = [wall.stand() for _, wall in side_courses(side)]
        walls[side["sign"]] = np.array([stone[:4] for stones, _ in done for stone in stones])
        free_[side["sign"]] = [t for _, tops_ in done for t in tops_ if t[2] < 4.7]

    def holds(sign, y, z):
        q = walls[sign]
        return bool(np.any((q[:, 0] < z) & (z < q[:, 1]) & (q[:, 2] < y) & (y < q[:, 3])))
    return over, top, holds, free_


def make_growth():
    rng = np.random.default_rng(1300)
    mesh = Mesh()
    near, far = Leaves(leaf(LOBED, 2)), Leaves(leaf(HEART, 1))
    tufts = []
    r = GATE["radius"]
    over, end_top, holds, free_ = standing()

    # Over the great arch: strands from its edge, long at the left, none before the sun.
    for k in range(88):
        x = -2.40 + 4.7 * ((k + rng.random()) / 88) ** 1.25
        y = GATE["spring"] + math.sqrt(max((r + 0.02) ** 2 - (abs(x) + GATE["off"]) ** 2, 0))
        long = np.interp(x, [-2.4, -1.5, -0.6, 0.6, 1.4, 2.2], [2.5, 1.9, 0.8, 0.40, 0.8, 1.6]) * rng.uniform(0.25, 1.0) ** 1.2
        z = END - (0.02 if rng.random() < 0.6 else rng.uniform(0.1, 1.0))
        hang(rng, mesh, near, (x, y + (0.10 if z > END - 0.05 else -0.02), z), (0, 0, 1.0 if z > END - 0.05 else 0.1), long)
    # Down the last wall from its broken top, round the arch's left side.
    path = spline([(-2.2, 9.0), (-3.0, 7.7), (-2.75, 6.3), (-3.15, 4.9), (-2.95, 3.4), (-3.2, 2.1)], 60)
    pts = path[rng.integers(60, size=15000)] + rng.normal(0, 1, (15000, 2)) * [0.52, 0.34]
    dense = rolling(pts[:, 0] * 1.7, pts[:, 1] * 1.3, 0.0, 91, octaves=3) + 0.50 - 0.62 * np.min(np.abs(pts[:, None, 0] - path[None, :, 0]) + 2.0 * np.abs(pts[:, None, 1] - path[None, :, 1]), 1)
    top = np.array([end_top(v) for v in pts[:, 0]])
    ok = (dense > 0) & (pts[:, 1] < top) & (np.abs(pts[:, 0]) < 4.6)
    ok &= np.array([not any(a + 0.22 < x < b - 0.22 for a, b in end_open(y)) for x, y in pts])
    pts = pts[ok]
    # None on its own, off the stems.
    pts = pts[[np.sum(np.hypot(*(pts - at).T) < 0.13) > 9 for at in pts]]
    climb(rng, near, np.stack([pts[:, 0], pts[:, 1], np.full(len(pts), END + 0.03)], 1), (0, 0, 1), 0.20)
    for x, y in pts[rng.random(len(pts)) < 0.012]:
        hang(rng, mesh, near, (x, y, END + 0.14), (0, 0, 1), rng.uniform(0.25, 1.1))
    # Along that wall's top: leaves, strands over the edge, grass.
    for k in range(120):
        x = -4.6 + 9.2 * (k + rng.random()) / 120
        y = end_top(x)
        much = rolling(x * 0.9, 0.0, 0.0, 95, octaves=2) + 0.25 - 0.09 * x
        if much > 0:
            m = 26
            around_ = np.stack([x + rng.normal(0, 0.10, m), y - 0.10 + rng.normal(0, 0.11, m), END - rng.uniform(-0.04, 0.5, m)], 1)
            climb(rng, near, around_, unit(np.array([0, 0.8, 0.5])), 0.07)
            if rng.random() < 0.5:
                hang(rng, mesh, near, (x, y - 0.04, END + 0.02), (0, 0, 1), rng.uniform(0.3, 1.9) * min(much * 2.2, 1.0))
        if rng.random() < 0.55:
            tufts.append(tuft(rng, (x, y - 0.06, END - rng.uniform(0.02, 0.9)), (0, 0, 0.3)))
    # From the holes in the vault, down into the light.
    for x0, z0, w, d, count, most in ((-1.5, -8.0, 2.3, 1.45, 24, 2.3), (0.9, -11.9, 3.7, 1.75, 34, 2.6), (-1.9, -15.7, 2.5, 1.55, 18, 1.8), (3.0, -15.2, 0.9, 0.7, 7, 1.0), (-2.75, -4.1, 0.42, 0.34, 4, 0.7)):
        for k in range(count):
            a = 2 * math.pi * (k + rng.random()) / count
            c, s = math.cos(a), math.sin(a)
            reach = np.arange(0.5, 2.4, 0.04)
            stands = [q for q in reach if abs(x0 + q * w * c) < 4.3 and over(x0 + q * w * c, z0 + q * d * s) and not wall_gone(1 if c > 0 else -1, vault_height(x0 + q * w * c), z0 + q * d * s)]
            if not stands:
                continue
            q = stands[0]
            x, z = x0 + q * w * c, z0 + q * d * s
            y = vault_height(x)
            for _ in range(rng.integers(1, 4)):
                hang(rng, mesh, far, (x + rng.normal(0, 0.06), y + 0.05, z + rng.normal(0, 0.06)), (-c, 0.1, -s), rng.uniform(0.25, 1.0) * most, (0.034, 0.062), 0.6)
            m = 40
            spot = np.stack([x + c * rng.uniform(-0.05, 0.4, m), y + rng.normal(0.0, 0.05, m), z + s * rng.uniform(-0.05, 0.4, m) + rng.normal(0, 0.1, m)], 1)
            climb(rng, far, spot, unit(np.array([-c * 0.5, -0.4, -s * 0.5])), 0.06)
            if rng.random() < 0.6:
                tufts.append(tuft(rng, (x, y + 0.12, z), (-c * 0.8, 0, -s * 0.8)))
    # Round the breach in the left wall, and the bite out of the right one.
    for sign, box, count in ((-1, (-14.4, -9.3, 0.9, 5.2), 900), (1, (-17.2, -14.7, 2.8, 6.0), 380)):
        z, y = rng.uniform(box[0], box[1], count * 5), rng.uniform(box[2], box[3], count * 5)
        edge = np.array([holds(sign, v, u) and any(not holds(sign, v + dv, u + du) for du, dv in ((0.32, 0), (-0.32, 0), (0, 0.3), (0, -0.3))) for u, v in zip(z, y)])
        green = rolling(z * 1.3, y * 1.3, 0.0, 97 + sign, octaves=2) > -0.12
        z, y = z[edge & green], y[edge & green]
        climb(rng, far, np.stack([np.full(len(z), sign * (WALL - 0.02)), y, z], 1), (-sign, 0, 0), 0.09)
        for u, v in list(zip(z, y))[::9]:
            hang(rng, mesh, far, (sign * (WALL - 0.03), v, u), (-sign, 0, 0), rng.uniform(0.2, 1.2), (0.032, 0.058))
    for a, b, y in free_[-1]:
        if wall_gone(-1, y + 0.2, 0.5 * (a + b)):
            for _ in range(rng.poisson(7 * (b - a))):
                tufts.append(tuft(rng, (-WALL - rng.uniform(0.02, 0.4), y - 0.03, rng.uniform(a, b)), (0.4, 0, 0)))
    # On the sills, and on the heaps.
    for k in range(4):
        mid = 0.5 * (RIBS[k] - 0.5 + (RIBS[k + 1] if k + 1 < len(RIBS) else END) + 0.5)
        for s in (-1, 1):
            for z in mid + rng.uniform(-HALF, HALF, 5):
                if holds(s, SILL - 0.15, z):
                    tufts.append(tuft(rng, (s * (WALL + rng.uniform(0.02, 0.3)), SILL + 0.09, z), (-s * 0.6, 0, 0), 14, (0.08, 0.22)))
    for x in LANCETS:
        for _ in range(5):
            tufts.append(tuft(rng, (x + rng.uniform(-0.3, 0.3), LANCET["sill"] + 0.11, END - rng.uniform(0.02, 0.4)), (0, 0, 0.6), 14, (0.08, 0.24)))
    for x, z, w, d, count, size, tall in HEAPS:
        for _ in range(int(3 + 9 * w * d)):
            u, v = rng.normal(0, 0.33, 2)
            h = tall * max(1 - min(math.hypot(u, v), 1.4) ** 1.3, 0.0)
            if h > 0.12:
                tufts.append(tuft(rng, (np.clip(x + u * w, -WALL + 0.1, WALL - 0.1), h * 0.95 + 0.03, z + v * d), (0, 0, 0), 16, (0.10, 0.30)))
    for x, y, z, size, lean in ((-3.35, 0.62, -10.7, 0.62, (0.4, 0.3)), (-2.75, 0.45, -12.2, 0.50, (0.5, 0.2)), (3.55, 0.45, -14.9, 0.55, (-0.5, 0.4)), (-4.0, 0.25, -7.2, 0.55, (0.5, 0.2)),
                                (4.05, 0.28, -10.6, 0.50, (-0.6, 0.2)), (3.95, 0.16, -4.6, 0.52, (-0.6, 0.0)), (-3.85, 0.22, -4.1, 0.60, (0.6, 0.1)), (4.1, 0.55, -8.2, 0.42, (-0.6, 0.0)), (-3.5, 0.32, -16.0, 0.45, (0.5, 0.3))):
        fern(rng, mesh, (x, y, z), size, lean=lean)

    near.into(mesh, "leaf", 1)
    far.into(mesh, "leaf", 2)
    lines, widths, colors, owns, sways = (np.concatenate(v) for v in zip(*tufts))
    sheets(mesh, "leaf", lines, widths, colors, owns, sways, across=3)
    write_glb("growth", mesh, {"leaf": painted(None, None, None, rough=0.55, both=True)})
