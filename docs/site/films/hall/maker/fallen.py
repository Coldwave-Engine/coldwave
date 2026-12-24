"""What has come down: heaps under the breaches, loose stones along every broken edge (so
that no wall ends in stairs), drums of a column, the threshold's last slabs."""

import math

import numpy as np

from .hall import END, LEFT, RIGHT, THICK, WALL, X, Y, Z, end_courses, lengths, ragged, side_courses, wall_gone
from .shapes import rolling, step, unit
from .stone import around, flat, moss_on


def tumbled(rng, middle, lean=1.0):
    """A stone lying as it fell."""
    x, y, z, w = unit(np.array([rng.normal(0, 0.35 * lean), rng.normal(0, 1), rng.normal(0, 0.35 * lean), rng.normal(0, 1) + 1e-3]))
    R = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    middle = np.asarray(middle, float)
    return lambda p: middle + p @ R.T


def shattered(rng, least=0.15, most=0.6, count=3):
    """Broken on a few sides: a stone that came down is no box."""
    return [(unit(rng.normal(0, 1, 3)), rng.uniform(least, most)) for _ in range(count)]


# Middle (x, z), half the heap's size, how many stones, how large, how high.
HEAPS = (
    (-3.7, -11.9, 1.6, 1.8, 74, (0.07, 0.34), 1.05), (3.9, -11.0, 0.75, 1.3, 26, (0.06, 0.28), 0.42), (-3.9, -7.7, 0.7, 1.2, 22, (0.06, 0.24), 0.34),
    (3.8, -15.7, 1.05, 1.1, 40, (0.07, 0.32), 0.72), (-3.7, -16.4, 0.9, 0.9, 20, (0.07, 0.26), 0.45), (4.1, -4.2, 0.5, 1.1, 16, (0.06, 0.22), 0.26), (-4.0, -3.7, 0.6, 1.0, 16, (0.06, 0.25), 0.32),
)


def rubble(m):
    rng = np.random.default_rng(900)
    for x, z, w, d, count, size, tall in HEAPS:
        for _ in range(count):
            u, v = rng.normal(0, 0.45, 2)
            far = min(math.hypot(u, v), 1.4)
            h = tall * max(1 - far ** 1.3, 0.0)
            # Many small, few large.
            half = (size[0] + (size[1] - size[0]) * rng.random() ** 2.2) * np.array([rng.uniform(0.8, 1.5), rng.uniform(0.6, 0.95), rng.uniform(0.7, 1.1)])
            y = h * rng.uniform(0.2, 1.0) + rng.uniform(-0.16, 0.05)
            px = np.clip(x + u * w, -WALL + 0.1, WALL - 0.1)
            m.stone(half, tumbled(rng, (px, y, z + v * d)), r=0.045, open_=(), back=False, slack=0, broken=shattered(rng))


def crowns(m):
    """Loose stones on every broken edge, where there is one under and nothing over."""
    rng = np.random.default_rng(930)

    def on(tops, spot, much, size):
        for a, b, y in tops:
            for _ in range(rng.poisson(much * (b - a))):
                half = (size[0] + (size[1] - size[0]) * rng.random() ** 1.8) * np.array([rng.uniform(0.8, 1.5), rng.uniform(0.6, 1.0), rng.uniform(0.7, 1.2)])
                m.stone(half, tumbled(rng, spot(rng.uniform(a, b), y + half[1] * rng.uniform(-0.6, 0.7)), 0.8), r=0.04, open_=(), back=False, slack=0, broken=shattered(rng))

    on(end_courses().stand()[1], lambda x, y: (x, y, END - rng.uniform(0.12, THICK - 0.12)), 15.0, (0.055, 0.21))
    for side in (LEFT, RIGHT):
        s = side["sign"]
        for _, wall in side_courses(side):
            on([(a, b, y) for a, b, y in wall.stand()[1] if y < 4.7 and wall_gone(s, y + 0.2, 0.5 * (a + b))], lambda z, y: (s * (WALL + rng.uniform(0.08, 0.5)), y, z), 13.0, (0.05, 0.19))


def drums(mesh):
    """Drums of a column that fell across the right side: solid, their ends flat and worn,
    each with the hole the builders' dowel stood in."""
    for k, (x, y, z, long, turn, dip) in enumerate(((2.75, 0.10, -7.0, 0.64, 0.35, 0.03), (3.52, 0.13, -6.72, 0.55, 0.50, -0.05), (1.98, 0.02, -7.42, 0.46, 0.05, 0.10))):
        axis = unit(np.array([math.cos(turn), dip, -math.sin(turn)]))
        side = unit(np.cross(axis, Y))
        lift = np.cross(side, axis)
        r, bevel, half = 0.34, 0.04, long / 2
        arc = np.linspace(0, math.pi / 2, 6)
        end = np.concatenate([np.stack([np.linspace(0.002, r - bevel, 18)[:-1], np.full(17, half)], 1), np.stack([r - bevel + bevel * np.sin(arc), half - bevel + bevel * np.cos(arc)], 1)])
        rows = max(4, int((long - 2 * bevel) / 0.02))
        mid = np.stack([np.full(rows - 1, r), np.linspace(-half + bevel, half - bevel, rows + 1)[1:-1]], 1)
        way = np.concatenate([end * [1, -1], mid, end[::-1]])
        sides = 116
        a = np.linspace(0, 2 * math.pi, sides + 1)[:-1]
        P = way[:, None, 0, None] * (np.cos(a)[None, :, None] * lift + np.sin(a)[None, :, None] * side) + way[:, None, 1, None] * axis
        R = np.broadcast_to(way[:, None, 0], P.shape[:2]).reshape(-1)
        L = np.broadcast_to(way[:, None, 1], P.shape[:2]).reshape(-1)
        P = P.reshape(-1, 3)
        i = (np.arange(len(way) - 1)[:, None] * sides + np.arange(sides)[None]).reshape(-1)
        j = (np.arange(len(way) - 1)[:, None] * sides + (np.arange(sides)[None] + 1) % sides).reshape(-1)
        F = np.stack([i, j, i + sides, j, j + sides, i + sides], 1).reshape(-1, 3)
        N = around(P, F)
        if np.mean(np.sum(N * P, 1)) < 0:
            F, N = F[:, ::-1], -N
        q = P + 17.0 * k
        at = lambda size, seed, octaves=3: rolling(q[:, 0] * size, q[:, 1] * size, q[:, 2] * size, 970 + seed, octaves=octaves)
        edge = np.minimum(np.abs(half - np.abs(L)) + 0.02, np.maximum(r - R, 0) + np.maximum(half - np.abs(L), 0) + 0.012)
        chip = 0.05 * step(0.0, 0.6, at(4.0, 1)) * np.exp(-edge / 0.05)
        P = P - N * (chip + 0.012 * at(5.0, 2) + 0.006 * at(17.0, 3) + 0.010 * step(0.3, 0.7, at(13.0, 4, 1)))[:, None]
        hole = step(0.058, 0.044, R) * 0.075 * np.sign(L)
        P = P - axis * hole[:, None]
        P = P + np.array([x, y, z])
        N = around(P, F)
        M, grown = moss_on(P, N, edge, 1.1, inside=0.0)
        P = P + grown * M[:, None]
        n = len(P)
        mesh.add("stone", P, around(P, F), np.stack([np.clip(edge / 0.25, 0, 1), M], 1), np.full((n, 3), 0.55), F, np.stack([np.full(n, 0.21 + 0.27 * k), 0.8 * step(0.05, 0.03, R)], 1))


def lip(m):
    """The threshold: the hall's last slabs, broken off, a little under the water where the
    way goes out."""
    rng = np.random.default_rng(950)
    for x0, x1 in lengths(rng, -4.6, 4.6, (0.6, 1.05)):
        for row in range(2):
            x = 0.5 * (x0 + x1) + rng.uniform(-0.1, 0.1)
            z = END - THICK - 0.35 - row * 0.62 + 0.25 * ragged(x, row * 3.0, 61, 1.0)
            if row and rng.random() < 0.35:
                continue
            low = -0.20 if abs(x) < 2.3 else rng.uniform(-0.12, 0.02)
            m.stone(((x1 - x0) / 2 * rng.uniform(0.85, 1.0), 0.14, 0.33), flat((x, low, z), unit(X + 0.03 * rng.normal(0, 1, 3)), Y, Z), r=0.05, open_=(), back=False, broken=shattered(rng, 0.05, 0.3, 2))
