"""Stones: every one a box with its edges rounded, bent to where it stands (a wall's course,
a voussoir, a drum of a column), then worn: chipped at its edges and corners, pitted, and
grown over with moss that has a thickness of its own. Nothing here is a flat sheet with a
picture of joints on it."""

import math

import numpy as np

from .shapes import noise, rolling, step, unit

BACK = (2, 0)                                     # the side that is in the wall
_skins = {}


def skin(cells, open_=()):
    """The shared corners and the triangles of a box's skin of so many cells a side, less the
    sides `open_` names (axis, end)."""
    key = (cells, open_)
    if key in _skins:
        return _skins[key]
    size = np.array(cells) + 1
    name = lambda c: (c[0] * size[1] + c[1]) * size[2] + c[2]
    faces = []
    for a in range(3):
        b, c = (a + 1) % 3, (a + 2) % 3
        i, j = np.meshgrid(np.arange(cells[b]), np.arange(cells[c]), indexing="ij")
        i, j = i.reshape(-1), j.reshape(-1)
        for end in (0, 1):
            if (a, end) in open_:
                continue
            quad = []
            for di, dj in ((0, 0), (1, 0), (1, 1), (0, 1)):
                at = [None, None, None]
                at[a] = np.full(len(i), cells[a] * end)
                at[b], at[c] = i + di, j + dj
                quad.append(name(at))
            q = np.stack(quad if end else quad[::-1], 1)
            faces.append(np.concatenate([q[:, [0, 1, 2]], q[:, [0, 2, 3]]]))
    faces = np.concatenate(faces)
    used, faces = np.unique(faces, return_inverse=True)
    at = np.stack([used // (size[1] * size[2]), used // size[2] % size[1], used % size[2]], 1)
    _skins[key] = at, faces.reshape(-1, 3)
    return _skins[key]


def rung(half, r, gap):
    """Places along one side of a stone, closer together where its edge is round."""
    band = min(r * 1.9, half * 0.8)
    edge = band * np.array([0.0, 0.16, 0.36, 0.62])
    inside = half - band
    count = max(1, int(math.ceil(2 * inside / gap)))
    mid = np.linspace(-inside, inside, count + 1)
    return np.concatenate([-half + edge, mid, (half - edge)[::-1]])


class Masonry:
    """Stones gathered one by one, then worn all together."""

    def __init__(self, seed, near=None, fine=0.0058, least=0.017, most=0.055):
        self.rng = np.random.default_rng(seed)
        self.seed = seed
        self.near, self.fine, self.least, self.most = near, fine, least, most
        self.p, self.f, self.edge, self.corner, self.own, self.tone, self.raw, self.count = [], [], [], [], [], [], [], 0
        self.backs = []
        self.stones = 0

    def gap(self, middle):
        if self.near is None:
            return self.least
        far = float(np.min(np.linalg.norm(self.near - middle, axis=1)))
        return min(max(far * self.fine, self.least), self.most)

    def stone(self, half, place, r=0.022, open_=(BACK,), slack=1.0, tone=None, back=True, more=0.05, gap=None, broken=()):
        """One stone: `half` its half sizes (along, up, out), `place` takes places in it
        (n by 3, metres from its middle) to where they stand; `more`: how far what closes
        the joints behind it goes past it; `broken`: where it broke, each a way out of the
        stone and how much of it is gone on that side (0 to 1). A broken one is whole all
        round and has nothing behind it, which would stand out past the break."""
        if broken:
            open_, back = (), False
        rng = self.rng
        half = np.asarray(half, float)
        r = min(r * rng.uniform(0.75, 1.45), half.min() * 0.7)
        middle = place(np.zeros((1, 3)))[0]
        gap = gap or self.gap(middle)
        rungs = [rung(h, r, gap) for h in half]
        # What is in the wall needs no close rungs.
        for a in range(3):
            if (a, 0) in open_ and (a, 1) not in open_:
                rungs[a] = np.concatenate([[-half[a]], rungs[a][rungs[a] > 0.0]]) if half[a] > 0.12 else rungs[a]
        at, faces = skin(tuple(len(q) - 1 for q in rungs), tuple(open_))
        q = np.stack([rungs[a][at[:, a]] for a in range(3)], 1)
        inner = np.clip(q, -(half - r), half - r)
        for a in range(3):
            for end in (0, 1):
                if (a, end) in open_:
                    # No rounding towards a side nobody sees.
                    beyond = q[:, a] < -(half[a] - r) if end == 0 else q[:, a] > half[a] - r
                    inner[beyond, a] = q[beyond, a]
        d = q - inner
        long = np.linalg.norm(d, axis=1, keepdims=True)
        p = np.where(long > 1e-9, inner + r * d / np.maximum(long, 1e-9), q)
        left = half - np.abs(q)
        for a in range(3):
            for end in (0, 1):
                if (a, end) in open_:
                    side = q[:, a] < 0 if end == 0 else q[:, a] > 0
                    left[side, a] = 9.0
        left = np.sort(left, axis=1)
        raw = np.zeros(len(p))
        for toward, much in broken:
            # A break is a rough plane: what was past it lies on it now.
            n = unit(np.asarray(toward, float))
            key = int(rng.integers(1 << 20))
            uneven = 0.16 * float(half.min()) * rolling(p[:, 0] * 5.5, p[:, 1] * 5.5, p[:, 2] * 5.5, key, octaves=3)
            over = p @ n - (np.abs(n) @ half * (1 - 1.15 * much) + uneven)
            hit = over > 0
            p = np.where(hit[:, None], p - n * over[:, None], p)
            left = np.where(hit[:, None], np.maximum(left, 0.045), left)
            raw = np.maximum(raw, step(0.0, 0.012, over))
        # No stone sits quite true.
        turn = rng.normal(0, 0.0075, 3) * slack
        p = p + np.cross(turn, p) + np.array([rng.normal(0, 0.003), rng.normal(0, 0.003), rng.normal(0, 0.009)]) * slack
        self.p.append(place(p))
        self.f.append(faces + self.count)
        self.edge.append(left[:, 1])
        self.corner.append(left[:, 1] + left[:, 2])
        k = len(p)
        self.own.append(np.full(k, rng.random()))
        self.raw.append(raw)
        self.tone.append(np.full(k, rng.normal(0, 1) if tone is None else tone))
        self.count += k
        self.stones += 1
        if back:
            h = half + more
            quad = np.array([[-h[0], -h[1], -half[2]], [h[0], -h[1], -half[2]], [h[0], h[1], -half[2]], [-h[0], h[1], -half[2]]])
            self.backs.append(place(quad))

    def worn(self, moss=1.0, wear=1.0, foot=0.55, damp=None, inside=1.0):
        """Every stone's places, normals, triangles and what the shader reads of it: how near
        an edge, how much moss, a number of its own, how deep in a joint (`inside`: 1 in a
        wall, 0 for stones that lie alone and have none)."""
        P = np.concatenate(self.p)
        F = np.concatenate(self.f)
        edge, corner = np.concatenate(self.edge), np.concatenate(self.corner)
        own, tone, raw = np.concatenate(self.own), np.concatenate(self.tone), np.concatenate(self.raw)
        N = around(P, F)
        key = self.seed * 31
        off = np.stack([own * 91.0, own * 57.0 + 11.0, own * 73.0 + 5.0], 1)
        Q = P + off
        # Chipped edges, broken corners.
        a = noise(Q[:, 0] * 6.5, Q[:, 1] * 6.5, Q[:, 2] * 6.5, key + 1)
        b = noise(Q[:, 0] * 2.7, Q[:, 1] * 2.7, Q[:, 2] * 2.7, key + 2)
        chip = 0.030 * step(0.02, 0.62, a) * np.exp(-edge / 0.030) + 0.060 * step(0.10, 0.75, b) * np.exp(-corner / 0.085)
        # A face weathers unevenly: hollows, pits, and a grain fine enough to break the light.
        slow = rolling(Q[:, 0] * 3.1, Q[:, 1] * 3.1, Q[:, 2] * 3.1, key + 3, octaves=3)
        fine = rolling(Q[:, 0] * 17.0, Q[:, 1] * 17.0, Q[:, 2] * 17.0, key + 4, octaves=2)
        pit = step(0.42, 0.80, noise(Q[:, 0] * 21.0, Q[:, 1] * 21.0, Q[:, 2] * 21.0, key + 5)) * step(-0.2, 0.5, slow)
        D = -wear * (chip + 0.012 * slow * step(0.0, 0.05, edge) + 0.0042 * fine * (1 + 1.4 * raw) + 0.009 * pit + raw * 0.015 * rolling(Q[:, 0] * 8.0, Q[:, 1] * 8.0, Q[:, 2] * 8.0, key + 6, octaves=3))
        P = P + N * D[:, None]
        N = around(P, F)
        M, lift = moss_on(P, N, edge, moss, foot, inside)
        if damp is not None:
            M = M * damp(P)
        P = P + lift * M[:, None]
        N = around(P, F)
        deep = np.exp(-np.maximum(edge - 0.004, 0) / 0.014) * inside
        shade = np.exp(0.13 * np.clip(tone, -2.2, 2.2))
        return P, N, F, np.stack([np.clip(edge / 0.25, 0, 1), M], 1), np.stack([own, deep], 1), shade

    def into(self, mesh, material="stone", color=(1.0, 1.0, 1.0), **more):
        P, N, F, uv, uv2, shade = self.worn(**more)
        mesh.add(material, P, N, uv, np.clip(np.asarray(color)[None] * shade[:, None] * 0.55, 0, 1), F, uv2)
        return P, N, uv[:, 1]

    def behind(self, mesh, material="back", color=(0.2, 0.2, 0.18)):
        """What closes the joints from behind, and stands for the stones where light is baked."""
        if not self.backs:
            return
        P = np.stack(self.backs)
        n = unit(np.cross(P[:, 1] - P[:, 0], P[:, 3] - P[:, 0]))
        k = np.arange(len(P))[:, None] * 4
        F = np.concatenate([k + np.array([[0, 1, 2]]), k + np.array([[0, 2, 3]])])
        mesh.add(material, P.reshape(-1, 3), np.repeat(n, 4, 0), np.zeros((len(P) * 4, 2)), np.asarray(color), F)


def moss_on(P, N, edge, much=1.0, foot=0.55, inside=1.0):
    """How much moss grows at each place, 0 to 1, and how it lifts the skin there. It grows
    where water stays: on what faces up, low on the walls, in the joints (`inside`: 1 in a
    wall, 0 for a stone that lies alone); in cushions, thinning out to a stone's bare edges."""
    at = lambda size, seed, octaves: rolling(P[:, 0] * size, P[:, 1] * size, P[:, 2] * size, seed, octaves=octaves)
    patch, spread = at(0.85, 777, 4), at(3.4, 781, 3)
    lump = at(26, 778, 1) * 0.55 + at(58, 779, 1) * 0.45
    bare = step(-0.01, 0.075, edge + 0.045 * spread + 0.02 * lump)
    flat = step(0.42, 0.98, N[:, 1] + 0.55 * patch + 0.45 * spread + 0.14 * lump) * (0.12 + 0.88 * bare)
    low = step(foot + 0.75, 0.0, P[:, 1] + 0.9 * patch) * step(-0.06, 0.34, patch + 0.35 * spread + 0.12 * lump + 0.25 * N[:, 1]) * step(-0.75, -0.15, N[:, 1]) * (0.25 + 0.75 * bare)
    joint = np.exp(-edge / 0.022) * step(0.05, 0.42, patch + 0.25 * spread + 0.10 * lump) * step(-0.6, 0.1, N[:, 1]) * inside
    M = np.clip(np.maximum(np.maximum(flat, 0.92 * low), 0.75 * joint) * much, 0, 1)
    lift = N * (0.010 + 0.013 * lump + 0.006 * patch)[:, None]
    lift[:, 1] += step(0.2, 0.8, N[:, 1]) * 0.008
    return M, lift


def around(P, F):
    """Each corner's normal: its triangles', by their size."""
    n = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])
    out = np.zeros_like(P)
    for k in range(3):
        for c in range(3):
            out[:, c] += np.bincount(F[:, k], weights=n[:, c], minlength=len(P))
    return unit(out)


# ---------------------------------------------------------------- where a stone stands

def flat(origin, along, up, out):
    """A stone in a flat wall."""
    origin, frame = np.asarray(origin, float), np.stack([np.asarray(v, float) for v in (along, up, out)])
    return lambda p: origin + p @ frame


def ring(middle, across, up, out, radius, turn):
    """A stone in an arch: its along is round the arch, its up is out of the arch's face, its
    out is towards the arch's middle. `across`, `up`, `out`: the face's own axes."""
    middle = np.asarray(middle, float)
    u, v, w = (np.asarray(x, float) for x in (across, up, out))

    def place(p):
        a = turn - p[:, 0] / radius
        r = radius - p[:, 2]
        return middle + (r * np.cos(a))[:, None] * u + (r * np.sin(a))[:, None] * v + p[:, 1:2] * w
    return place


def drum(middle, radius, y, face):
    """A stone of a round column: along round it, up, and out of it; `face`: the way its
    middle faces, an angle about up (0: +x)."""
    def place(p):
        a = face - p[:, 0] / radius
        r = radius + p[:, 2]
        return np.stack([middle[0] + r * np.cos(a), y + p[:, 1], middle[1] + r * np.sin(a)], 1)
    return place
