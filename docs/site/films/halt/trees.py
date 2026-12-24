"""The firs of the film "The snow halt". A bough is an arm with twigs along both its sides, each
hanging under a pillow of its own; the pillows are melted together into one body of snow (a
field of distances, and the skin where it is nothing), so there is no plate, no rim and no
edge anywhere. Below it are the needles, a rougher body of the same kind, a little longer,
and sprigs that hang from it, thin and uneven.
"""

import math

import numpy as np

from kit import SNOW, UP, Mesh, hashed, melted, noise, painted, step, unit, write_glb

NEEDLES = np.array([0.040, 0.062, 0.056])


# ---------------------------------------------------------------- the tree

def bough(rng, L, wide, up, down, load, sway):
    """One bough in its own frame (out from the trunk, up, across): its bars of snow and its
    bars of needles, each (from, to, radius, radius), and its twigs' ways for the sprigs."""
    def arm(s):
        return np.stack([L * s, L * (up * s - down * s ** 1.9 + 0.10 * step(0.70, 1.05, s) * (s - 0.70)), sway * L * s * s], -1)

    snow, green, ways = [], [], []
    thick = (0.052 + 0.024 * L) * load
    s = np.linspace(0.03, 1.0, 9)
    p = arm(s)
    r = thick * 1.15 * (1 - 0.62 * s) * rng.uniform(0.75, 1.2, 9)
    for i in range(8):
        snow.append((p[i] + UP * r[i] * 0.45, p[i + 1] + UP * r[i + 1] * 0.45, r[i], r[i + 1]))
        green.append((p[i] - UP * 0.03, p[i + 1] - UP * 0.03, 0.040, 0.030))
    side, at = rng.choice([-1, 1]), rng.uniform(0.10, 0.18)
    while at < 0.99:
        palm = min(at / 0.42, 1) ** 0.75 * math.sqrt(max(1 - (max(at - 0.42, 0) / 0.60) ** 1.8, 0.02))
        l = max(L * wide * palm * rng.uniform(0.62, 1.22), 0.05)
        o = arm(np.array([at, at + 0.02]))
        ahead = unit(o[1] - o[0])
        turn = math.radians(rng.uniform(38, 66) * (1 - 0.35 * at))
        way = ahead * math.cos(turn) + np.array([0, 0, side]) * math.sin(turn)
        t = np.linspace(0, 1, 5)
        path = o[0] + np.outer(t * l, way) - np.outer(l * rng.uniform(0.7, 1.35) * (0.10 * t + 0.42 * t ** 2.2), UP) + np.outer(l * rng.uniform(-0.10, 0.10) * t * t, ahead)
        ways.append(np.vstack([path, path[-1] + (path[-1] - path[-2]) * 0.55]))
        # Here and there a load has slid off, and the needles are bare.
        bare = rng.random() < 0.10
        r = thick * rng.uniform(0.72, 1.18) * min(1.0, 0.45 + l / 0.5) * (1 - 0.52 * t ** 1.5)
        ends = 5 if rng.random() < 0.7 else 4
        for i in range(4):
            green.append((path[i] - UP * 0.35 * r[i], path[i + 1] - UP * (0.35 * r[i + 1] + 0.01), 0.030 + 0.25 * r[i], 0.022 + 0.20 * r[i + 1]))
            if not bare and i + 1 < ends:
                snow.append((path[i] + UP * r[i] * 0.42, path[i + 1] + UP * r[i + 1] * 0.36, r[i], r[i + 1]))
        side = -side if rng.random() < 0.88 else side
        at += rng.uniform(0.055, 0.125) / max(L, 0.5)
    return snow, green, ways


def sprigs(rng, ways, many, fine):
    """What hangs from the twigs: short, bent by its weight, thin to a point, no two alike,
    three-sided and `fine` metres thick: places, normals, triangles."""
    ways = np.asarray(ways)
    long = np.linalg.norm(np.diff(ways, axis=1), axis=2).sum(1)
    k = rng.choice(len(ways), many, p=long / long.sum())
    t = rng.random(many) ** 0.70 * 4.999
    i = t.astype(int)
    f = (t - i)[:, None]
    at = ways[k, i] * (1 - f) + ways[k, i + 1] * f
    ahead = unit(ways[k, i + 1] - ways[k, i])
    across = unit(np.cross(ahead, UP) + 1e-9)
    d = unit(ahead * rng.uniform(0.15, 0.95, many)[:, None] + across * (rng.choice([-1, 1], many) * rng.uniform(0.0, 0.8, many))[:, None] - UP * rng.uniform(0.10, 1.0, many)[:, None])
    size = rng.gamma(3.2, 0.030, many).clip(0.03, 0.26) * (0.8 + 0.45 * noise(*(at.T * 2.7), seed=5))
    s = np.array([0, 0.34, 0.72, 1.0])
    path = at[:, None] + d[:, None] * (size[:, None] * s)[..., None] - UP * (rng.uniform(0.25, 0.85, many)[:, None] * size[:, None] * s ** 2)[..., None] - UP * 0.02
    turn = np.arange(3) * 2 * math.pi / 3
    ring = np.cos(turn)[None, :, None] * across[:, None] + np.sin(turn)[None, :, None] * np.cross(d, across)[:, None]
    r = fine * np.array([0.6, 1.0, 0.7, 0.10]) * rng.uniform(0.6, 1.4, many)[:, None]
    P = path[:, :, None] + r[..., None, None] * ring[:, None]
    one = np.array([[q, w, q + 3, w, w + 3, q + 3] for row in range(0, 9, 3) for q, w in ((row, row + 1), (row + 1, row + 2), (row + 2, row))]).reshape(-1, 3)
    faces = (one[None] + (np.arange(many) * 12)[:, None, None]).reshape(-1, 3)
    return P.reshape(-1, 3), np.broadcast_to(ring[:, None], P.shape).reshape(-1, 3), faces


def open_to(places, normals, full, lo, cell):
    """How much of the sky each place sees past the tree itself, from 0 to 1: it looks some ways
    up and out through `full`, the cells the boughs are in."""
    out, total = np.zeros(len(places)), np.zeros(len(places))
    ways = [(0.25, 1.0, 0.1)] + [(math.cos(a) * 0.8, 0.75, math.sin(a) * 0.8) for a in np.arange(5) * 1.2566] + [(math.cos(a), 0.12, math.sin(a)) for a in np.arange(5) * 1.2566 + 0.6]
    for way in unit(np.array(ways)):
        much = np.clip(0.25 + 0.75 * (normals @ way), 0, 1)
        clear = np.ones(len(places))
        for s in np.linspace(0.16, 1, 9) ** 1.4 * 1.5:
            q = np.clip(((places + normals * 0.06 + way * s - lo) / cell).astype(int), 0, np.array(full.shape) - 1)
            clear *= np.where(full[tuple(q.T)], 0.42, 1.0)
        out += much * clear
        total += much
    return out / np.maximum(total, 1e-6) * np.clip(0.55 + 0.45 * normals[:, 1], 0.25, 1)


def fir(name, seed, tall, wide, whorls, cell, twigs, bare=0.06):
    """art/NAME.glb: one fir, its foot at the origin; `cell`: how finely its snow is made."""
    mesh = Mesh()
    rng = np.random.default_rng(seed)
    s = np.linspace(0, 1, 20)
    trunk = np.stack([0.14 * noise(s * 2, seed=seed), s * tall, 0.14 * noise(s * 2 + 7, seed=seed)], -1)
    trunk[:, [0, 2]] *= (1 - s ** 3)[:, None]
    mesh.tube("bark", trunk, 0.019 * tall * (1 - s) ** 0.9 + 0.007, sides=14, color=(0.28, 0.27, 0.28), scale=(1.5, 1.5))
    boughs = []

    def grow(h, turn, L, up, down, load):
        h = min(h, tall - 0.12)
        foot = np.array([np.interp(h / tall, s, trunk[:, 0]), h, np.interp(h / tall, s, trunk[:, 2])])
        boughs.append((foot, turn, L, rng.uniform(0.28, 0.42), up, down, load, rng.uniform(-0.16, 0.16)))

    for i in range(whorls):
        t = 0.985 * ((i + 0.5 + rng.uniform(-0.42, 0.42)) / whorls) ** 0.90
        h = tall * (bare + (1 - bare) * t)
        reach = wide * ((1 - t) ** 0.84 * rng.uniform(0.86, 1.08) + 0.045) * (0.68 + 0.32 * min(t / 0.12, 1))
        n = max(int(round(6.0 - 1.8 * t + rng.uniform(-0.9, 0.9))), 4)
        turn0 = rng.uniform(0, 2 * math.pi)
        for k in range(n):
            up, down = 0.10 + 0.52 * t + rng.uniform(-0.13, 0.13), (0.66 - 0.18 * t) * rng.uniform(0.62, 1.40)
            grow(h + rng.uniform(-0.62, 0.62) * tall / whorls, turn0 + 2 * math.pi * (k + rng.uniform(-0.32, 0.32)) / n, reach * rng.uniform(0.62, 1.18), up, down, rng.uniform(0.62, 1.30))
            if rng.random() < 0.92:
                grow(h + rng.uniform(-0.2, 1.0) * tall / whorls, turn0 + 2 * math.pi * (k + 0.5 + rng.uniform(-0.3, 0.3)) / n, reach * rng.uniform(0.38, 0.88), up + 0.06, down, rng.uniform(0.6, 1.2))
    white, dark, ways = [], [], []
    for i, (foot, turn, L, w, up, down, load, sway) in enumerate(boughs):
        snow, green, own = bough(rng, L, w, up, down, load, sway)
        frame = np.array([[math.cos(turn), 0, math.sin(turn)], [0, 1, 0], [-math.sin(turn), 0, math.cos(turn)]])
        shift = np.array([40.0, 0, 17.0]) * hashed(i, 3, 0, seed)

        def drift(p):
            return 0.024 * noise(*(p * 4.3 + shift).T, seed=seed) + 0.011 * noise(*(p * 10.7 + shift).T, seed=seed + 1)

        def bristle(p):
            return 0.016 * noise(*(p * 9.0 + shift).T, seed=seed + 2) + 0.013 * (cell < 0.06) * noise(*(p * 19.0 + shift).T, seed=seed + 3)

        for bars, kept, fine, soft, rough, flat in ((snow, white, cell, 0.028, drift, 0.80), (green, dark, cell * 1.35, 0.014, bristle, 0.90)):
            p, n, f = melted(*(np.array([bar[k] for bar in bars]) for k in range(4)), fine, soft, rough, flat)
            kept.append((foot + p @ frame, n @ frame, f, i))
        ways += [foot + w_ @ frame for w_ in own]
    # The leader wears a cap, and beads of snow below it.
    a = trunk[-1] - UP * np.array([[0.62], [0.40], [0.22], [0.10]]) + rng.normal(0, 0.010, (4, 3))
    p, n, f = melted(a, a + UP * np.array([[0.10], [0.10], [0.08], [0.13]]), np.array([0.050, 0.040, 0.032, 0.026]), np.array([0.040, 0.032, 0.026, 0.012]), 0.020, 0.02,
                     lambda q: 0.008 * noise(*(q * 9).T, seed=seed))
    white.append((p, n, f, -1))

    where = np.concatenate([p for p, _, _, _ in white + dark])
    lo, wide_ = where.min(0) - 0.33, 0.11
    full = np.zeros(np.ceil((where.max(0) + 0.33 - lo) / wide_).astype(int) + 1, bool)
    full[tuple(((where - lo) / wide_).astype(int).T)] = True
    for p, n, f, i in white:
        mesh.add("snow", p, n, np.zeros((len(p), 2)), (1, 1, 1), f, sky=np.clip(0.16 + open_to(p, n, full, lo, wide_), 0, 1))
    for p, n, f, i in dark:
        mesh.add("needles", p, n, np.zeros((len(p), 2)), NEEDLES * (0.55 + 0.9 * hashed(i, 1, 0, seed)), f, sky=np.clip(0.10 + 0.80 * open_to(p, n, full, lo, wide_), 0, 1))
    p, n, f = sprigs(rng, ways, twigs, 0.0064 if cell < 0.06 else 0.012)
    mesh.add("needles", p, n, np.zeros((len(p), 2)), np.repeat(NEEDLES * (0.5 + 1.6 * rng.random((twigs, 1)) ** 3), 12, axis=0), f, sky=np.clip(0.15 + 0.75 * open_to(p, n, full, lo, wide_), 0, 1))
    write_glb(name, mesh, {"bark": painted("bark.jpg", "bark_n.jpg", None, rough=0.9), "needles": painted(None, None, None, rough=0.95), "snow": SNOW})


def make_firs():
    fir("fir_a", 11, 11.5, 2.55, 29, 0.049, 40000)
    fir("fir_b", 12, 14.5, 2.90, 35, 0.050, 52000)
    fir("fir_c", 13, 9.0, 2.15, 24, 0.052, 27000)
    fir("fir_d", 14, 13.0, 2.65, 30, 0.082, 13000)


if __name__ == "__main__":
    make_firs()
