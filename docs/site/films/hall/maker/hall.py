"""The hall: an old stone nave, half fallen, its floor under water. Along -z, from the dark
end to the last arch and the drop behind it. What stands: two walls with a window a bay, a
pier at each side of every rib, the ribs, the vault between them where it has not come
down, the end wall with its great arch; and what has fallen, lying in the water.

Lengths are metres; the water is y = 0."""

import math

import numpy as np

from .shapes import Mesh, noise, painted, rolling, step, write_glb
from .stone import BACK, Masonry, around, drum, flat, moss_on, ring

X, Y, Z = np.eye(3)
WALL = 4.70                                       # from the middle to a wall's face
RIBS = (1.9, -2.0, -5.9, -9.8, -13.7)             # where the ribs stand
END = -17.6                                       # the end wall's face
THICK = 1.15                                      # the end wall
SPRING = 4.60                                     # where the ribs spring from
OFF, RIB, WEB = 0.60, 4.50, 5.30                  # the arch's two middles stand so far off the hall's; the rib's and the vault's radius
GATE = dict(spring=3.25, off=0.75, radius=3.25)   # the last arch: 2.5 m to a side, 6.4 m high
SILL, HEAD, HALF = 1.95, 3.70, 0.68               # a window: its sill, where its head springs, half its width
# The end wall's own windows: a narrow pointed one at each side of the great arch, and a
# round one over it: where they stand, a sill, where the head springs, its middles' way off
# and its radius; the round one's middle and radius.
LANCETS = (-3.92, 3.92)
LANCET = dict(sill=1.75, spring=4.05, off=0.42, radius=0.76)
EYE_AT, EYE = 8.02, 0.56
WAY = np.stack([np.linspace(0.9, 0.0, 40), np.full(40, 0.8), np.linspace(-0.6, -19.0, 40)], 1)

LEFT = dict(sign=-1, along=-Z, out=X)
RIGHT = dict(sign=1, along=Z, out=-X)


def bays():
    ends = list(RIBS) + [END - 0.5]
    return [(a - 0.5, b + 0.5) for a, b in zip(ends[:-1], ends[1:])]


def ragged(x, y, seed, much=0.35, size=1.1):
    return much * float(rolling(x * size, y * size, 0.0, seed, octaves=3))


def vault_gone(x, z):
    """Whether the vault has come down over this place."""
    holes = ((-1.5, -8.0, 2.3, 1.45), (0.9, -11.9, 3.7, 1.75), (-1.9, -15.7, 2.5, 1.55), (-2.75, -4.1, 0.42, 0.34), (3.0, -15.2, 0.9, 0.7))
    r = ragged(x, z, 41, 0.42)
    return any(((x - a) / w) ** 2 + ((z - b) / d) ** 2 < (1 + r) ** 2 for a, b, w, d in holes)


def wall_gone(sign, y, z):
    """Whether a side wall has: a breach in the left one, a bite out of the right one."""
    r = ragged(z, y, 47 if sign < 0 else 53, 0.35)
    if sign < 0:
        return ((z + 11.75) / (0.95 + 0.17 * max(y - 1.0, 0))) ** 2 < (1 + r) ** 2 and y > 1.05 + 1.2 * r + 0.35 * abs(z + 11.75)
    return ((z + 15.9) / 0.95) ** 2 + ((y - 4.6) / 1.5) ** 2 < (1 + r) ** 2


def free(gone, reach=0.45):
    """The way to where the masonry is gone, from a stone beside it, as (along, up) in the
    wall; None where it stands all round. `gone(along, up)`: whether it is, so far off."""
    out = np.zeros(2)
    for k in range(12):
        a = k * math.pi / 6
        if gone(math.cos(a) * reach, math.sin(a) * reach):
            out += math.cos(a), math.sin(a)
    long = np.linalg.norm(out)
    return out / long if long > 0.4 else None


def broke(rng, way, much=(0.12, 0.62)):
    """How a stone beside a break is broken: one rough plane, sometimes two."""
    out = [((way[0], way[1], rng.normal(0, 0.45)), rng.uniform(*much))]
    if rng.random() < 0.5:
        side = 1 if rng.random() < 0.5 else -1
        out.append(((way[0] * 0.7 - side * way[1], way[1] * 0.7 + side * way[0], rng.normal(0, 0.5)), rng.uniform(0.10, 0.40)))
    return out


class Courses:
    """Stones set out course by course before they are laid. One with too little under it has
    come down with the rest: nothing hangs in the air. `u` is along the course."""

    def __init__(self):
        self.rows = []

    def row(self, low, high, heads=()):
        """A course from `low` to `high`; `heads`: where what is under it is an arch's own
        ring or a rib, which holds as a stone does."""
        self.rows.append((low, high, list(heads), []))

    def stone(self, a, b, lay):
        self.rows[-1][3].append((a, b, lay))

    def stand(self, least=0.5, narrow=0.0):
        """The stones that stand, as (from, to, low, high, lay), and the free tops: from, to
        and height of what has nothing on it. What is left of a course and is no longer than
        `narrow` has come down too, but where it leans on a rib."""
        kept, tops, before = [], [], None
        for low, high, heads, stones in self.rows:
            here, held = [], []
            for a, b, lay in stones:
                under = b - a if before is None else sum(max(0.0, min(b, d) - max(a, c)) for c, d in before + heads)
                if under >= least * (b - a):
                    held.append((a, b, lay))
            for a, b, lay in held:
                low_, high_ = a, b
                for _ in held:
                    low_ = min([c for c, d, _ in held if abs(d - low_) < 0.04] + [low_])
                    high_ = max([d for c, d, _ in held if abs(c - high_) < 0.04] + [high_])
                if high_ - low_ > narrow or any(low_ < d and c < high_ for c, d in heads):
                    here.append((a, b))
                    kept.append((a, b, low, high, lay))
            for c, d in before or ():
                bare = [(c, d)]
                for a, b in here:
                    bare = [part for e, f in bare for part in ((e, min(f, a)), (max(e, b), f)) if part[1] - part[0] > 0.04]
                tops += [(e, f, low) for e, f in bare]
            before = here
        tops += [(c, d, self.rows[-1][1]) for c, d in before]
        return kept, tops


def coursed(rng, low, high, tall=(0.27, 0.42)):
    """Courses' heights from `low` up past `high`."""
    y, out = low, []
    while y < high:
        h = rng.uniform(*tall)
        out.append((y, y + h))
        y += h
    return out


def lengths(rng, a, b, long=(0.42, 0.95)):
    """Stones' lengths that fill a..b, none a sliver."""
    if b - a < 0.12:
        return []
    count = max(1, int(round((b - a) / rng.uniform(*long))))
    cuts = np.linspace(a, b, count + 1)
    cuts[1:-1] += rng.uniform(-0.28, 0.28, max(count - 1, 0)) * (b - a) / count
    return list(zip(cuts[:-1], cuts[1:]))


def side_courses(side):
    """A side wall's stones, a bay at a time: its courses from the floor to the vault."""
    rng = np.random.default_rng(100 + side["sign"])
    s, joint = side["sign"], 0.006
    out = []
    for near, far in bays():
        mid = 0.5 * (near + far)
        wall, before = Courses(), []
        for low, high in coursed(rng, -0.35, 5.0):
            y = 0.5 * (low + high)
            wide = 0.0
            if SILL < y < HEAD + HALF + 0.20:
                wide = HALF if y < HEAD else math.sqrt(max((HALF + 0.20) ** 2 - (y - HEAD) ** 2, 0.0))
            wall.row(low, high, before)
            before = [(mid - wide, mid + wide)] if wide > 0.05 else []
            for a, b in [(far, mid - wide), (mid + wide, near)] if before else [(far, near)]:
                for z0, z1 in lengths(rng, a, b):
                    z = 0.5 * (z0 + z1)
                    if wall_gone(s, y, z):
                        continue
                    way = free(lambda d, u: wall_gone(s, y + u, z + d * side["along"][2]))
                    by = bool(before) and min(abs(z1 - mid + wide), abs(z0 - mid - wide)) < 0.05
                    deep = 0.30 if by or way is not None else 0.15
                    out_ = rng.normal(0, 0.012) + (0.03 if rng.random() < 0.06 else 0)
                    more = dict(more=0.05 if deep < 0.2 else 0.0, slack=1.0 if way is None else 2.6, broken=() if way is None else broke(rng, way))
                    half, at = (0.5 * (z1 - z0) - joint, 0.5 * (high - low) - joint, deep), (s * (WALL + deep) - s * out_, y, z)
                    wall.stone(z0, z1, lambda m, half=half, at=at, more=more: m.stone(half, flat(at, side["along"], Y, side["out"]), **more))
        out.append((mid, wall))
    return out


def side_wall(m, side):
    rng = np.random.default_rng(120 + side["sign"])
    s, joint = side["sign"], 0.006
    for mid, wall in side_courses(side):
        for _, _, _, _, lay in wall.stand()[0]:
            lay(m)
        # The window: a sill that slopes, a head of small voussoirs.
        for z0, z1 in lengths(rng, mid - HALF - 0.12, mid + HALF + 0.12, (0.6, 0.9)):
            if not wall_gone(s, SILL, 0.5 * (z0 + z1)):
                m.stone((0.5 * (z1 - z0) - joint, 0.075, 0.36), flat((s * (WALL + 0.27), SILL + 0.02, 0.5 * (z0 + z1)), side["along"], Y, side["out"]), r=0.03)
        count = 9
        for k in range(count):
            a = math.pi * (k + 0.5) / count
            z = mid + math.cos(a) * HALF * -s
            if not wall_gone(s, HEAD + math.sin(a) * (HALF + 0.1), z):
                m.stone((math.pi * (HALF + 0.15) / count / 2 - 0.004, 0.32, 0.15),
                        ring((s * (WALL + 0.29), HEAD, mid), side["along"], Y, side["out"], HALF + 0.15, a), r=0.018, more=-0.03)


def round_column(m, x, z, face, low, high, radius, tall=(0.46, 0.72), half_turn=2.1, seed=0, gone=9.0):
    rng = np.random.default_rng(300 + seed)
    y = low
    while y < high - 0.02:
        h = min(rng.uniform(*tall), high - y)
        if high - y - h < 0.25:
            h = high - y
        if y < gone:
            # A drum is one stone, seen from the front: its skin round the front, its back in the pier.
            m.stone((half_turn * radius, h / 2 - 0.004, 0.10), drum((x, z), radius - 0.10, y + h / 2, face), r=0.016, back=False, slack=0.6)
        y += h


def turned_stone(mesh, x, z, face, profile, seed, square=None, sides=72, rings=1):
    """A moulded stone, turned: a base or a capital. `profile`: height, radius, how square
    (0 round, 1 a square with soft corners) at each height, a smooth way through them."""
    p = np.asarray(profile, float)
    count = 60
    t = np.linspace(0, 1, len(p))
    s = np.linspace(0, 1, count)
    y, r, q = (np.interp(s, t, p[:, k]) for k in range(3))
    a = np.linspace(-2.2, 2.2, sides + 1) + face
    n = 2 + 9 * q[:, None] ** 2
    off = a[None] - face
    super_ = (np.abs(np.cos(off)) ** n + np.abs(np.sin(off)) ** n) ** (-1 / n)
    R = r[:, None] * super_
    P = np.stack([x + R * np.cos(a)[None], y[:, None] * np.ones(sides + 1), z + R * np.sin(a)[None]], -1)
    k = seed * 13 + 7
    wear = 0.012 * rolling(P[..., 0] * 7, P[..., 1] * 7, P[..., 2] * 7, k, octaves=3) + 0.022 * step(0.18, 0.6, noise(P[..., 0] * 5, P[..., 1] * 5, P[..., 2] * 5, k + 1))
    out = np.stack([np.cos(a), 0 * a, np.sin(a)], -1)[None]
    P = P - out * wear[..., None]
    rows, cols = P.shape[:2]
    i = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1)[None]).reshape(-1)
    F = np.stack([i, i + cols, i + 1, i + 1, i + cols, i + cols + 1], 1).reshape(-1, 3)
    flat_ = P.reshape(-1, 3)
    N = around(flat_, F)
    if np.mean(np.sum(N * np.broadcast_to(out, P.shape).reshape(-1, 3), 1)) < 0:
        F, N = F[:, ::-1], -N
    own = np.random.default_rng(seed).random()
    moss, lift = moss_on(flat_, N, np.full(len(flat_), 0.05), inside=0.0)
    flat_ = flat_ + lift * moss[:, None]
    mesh.add("stone", flat_, N, np.stack([np.full(len(flat_), 0.6), moss], 1), np.full((len(flat_), 3), 0.55), F, np.stack([np.full(len(flat_), own), np.zeros(len(flat_))], 1))


def pier(m, mesh, side, z, seed, gone=9.0):
    rng = np.random.default_rng(200 + seed)
    s = side["sign"]
    face = math.pi if s > 0 else 0.0
    front = WALL - 0.50
    for low, high in coursed(rng, -0.35, SPRING - 0.02, (0.33, 0.48)):
        if low > gone:
            continue
        y = 0.5 * (low + high)
        cuts = [(-0.5, 0.5)] if rng.random() < 0.45 else [(-0.5, rng.uniform(-0.12, 0.12))]
        if len(cuts) == 1 and cuts[0][1] < 0.4:
            cuts.append((cuts[0][1], 0.5))
        for a, b in cuts:
            m.stone(((b - a) / 2 - 0.004, (high - low) / 2 - 0.005, 0.26), flat((s * (front + 0.26), y, z + (a + b) / 2), side["along"], Y, side["out"]), r=0.02, more=-0.03)
    round_column(m, s * front, z, face, 0.52, SPRING - 0.62, 0.34, seed=seed, gone=gone)
    if gone > 1:
        base = [(-0.3, 0.52, 1), (0.10, 0.52, 1), (0.13, 0.50, 1), (0.16, 0.49, 0.2), (0.22, 0.495, 0), (0.28, 0.47, 0), (0.31, 0.42, 0), (0.36, 0.395, 0), (0.41, 0.42, 0), (0.46, 0.425, 0), (0.50, 0.40, 0), (0.53, 0.345, 0)]
        turned_stone(mesh, s * front, z, face, base, 400 + seed)
    if gone > SPRING:
        top = SPRING
        capital = [(top - 0.66, 0.335, 0), (top - 0.62, 0.375, 0), (top - 0.585, 0.385, 0), (top - 0.55, 0.36, 0), (top - 0.53, 0.335, 0), (top - 0.44, 0.35, 0.15), (top - 0.34, 0.385, 0.4), (top - 0.24, 0.44, 0.7), (top - 0.17, 0.475, 0.9), (top - 0.155, 0.505, 1), (top - 0.03, 0.525, 1), (top - 0.005, 0.51, 1), (top + 0.0, 0.30, 1)]
        turned_stone(mesh, s * front, z, face, capital, 500 + seed)


def half_arch(m, z, right, lowest, highest, seed, spring=SPRING, off=OFF, orders=((RIB, RIB + 0.38, 0.31), (RIB + 0.38, WEB, 0.50)), out=0.0, size=0.33, x=0.0):
    """One side of a rib or of an arch over `x`, voussoir by voussoir from its springing.
    `orders`: from and to what radius, and half how deep it is along the hall."""
    rng = np.random.default_rng(600 + seed)
    middle = (x + (-off if right else off), spring, z)
    for k, (inner, outer, deep) in enumerate(orders):
        full = math.acos(off / inner)
        count = int(round(full * inner / size))
        for i in range(count):
            a0, a1 = i * full / count, (i + 1) * full / count
            a = 0.5 * (a0 + a1)
            wear = 0.05 * rng.normal()
            if not lowest <= a + wear <= highest:
                continue
            radius = 0.5 * (inner + outer)
            turn = a if right else math.pi - a
            m.stone(((a1 - a0) * radius / 2 - 0.004, deep, (outer - inner) / 2), ring((middle[0], middle[1], z + (out if k else 0.0)), X, Y, Z, radius, turn), r=0.028 if k == 0 else 0.022, open_=(BACK, (1, 0)), more=-0.03)


def key_stone(m, z, low, high, deep, wide=0.15):
    """The stone two halves of an arch lean on: a wedge."""
    mid, half = 0.5 * (low + high), 0.5 * (high - low)
    m.stone((wide, half, deep), lambda p: np.stack([p[:, 0] * (1 + 0.28 * p[:, 1] / half), mid + p[:, 1], z + p[:, 2]], 1), r=0.03, open_=(), back=False)


def rib_top(z, right):
    """How far round a rib still stands from its springing, as an angle."""
    return {(-13.7, True): 0.60, (-13.7, False): 0.52}.get((z, right), 9.0)


def vault_courses():
    """The vault's stones, a bay and a side at a time: courses along the hall, from the wall
    up to the ridge."""
    rng = np.random.default_rng(700)
    out = []
    full = math.acos(OFF / WEB)
    count = int(round(full * WEB / 0.31))
    for (near, far), before, after in zip(bays(), RIBS, list(RIBS[1:]) + [None]):
        for right in (True, False):
            middle = -OFF if right else OFF
            web = Courses()
            for i in range(count):
                a = (i + 0.5) * full / count
                turn = a if right else math.pi - a
                x, y = middle + WEB * math.cos(turn), SPRING + WEB * math.sin(turn)
                ribs = [(near - 0.35, near + 0.1)] if a < rib_top(before, right) else []
                ribs += [(far - 0.1, far + 0.35)] if after is not None and a < rib_top(after, right) else []
                web.row(y - 0.15, y + 0.15, ribs)
                for z0, z1 in lengths(rng, far - 0.05, near + 0.05, (0.34, 0.70)):
                    z = 0.5 * (z0 + z1)
                    if vault_gone(x, z) or wall_gone(1 if right else -1, y, z):
                        continue
                    way = free(lambda d, u: vault_gone(x + d, z + u), 0.5)
                    thick = 0.10 if way is None else 0.15
                    more = dict(more=0.05 if way is None else 0.0, slack=1.0 if way is None else 2.6, broken=() if way is None else broke(rng, way))
                    half, radius = (full * WEB / count / 2 - 0.004, (z1 - z0) / 2 - 0.004, thick), WEB + thick - rng.normal(0, 0.012)
                    web.stone(z0, z1, lambda m, half=half, z=z, turn=turn, radius=radius, more=more, middle=middle: m.stone(half, ring((middle, SPRING, z), X, Y, Z, radius, turn), r=0.02, **more))
            out.append((right, web))
    return out


def vault(m):
    for _, web in vault_courses():
        for _, _, _, _, lay in web.stand(narrow=1.3)[0]:
            lay(m)


def gate_open(y):
    """Half the last arch's opening, with its two rings, at this height."""
    if y < GATE["spring"]:
        return GATE["radius"] - GATE["off"]
    r = GATE["radius"] + 0.62
    h = y - GATE["spring"]
    return math.sqrt(max(r * r - h * h, 0)) - GATE["off"] if h < r else -1.0


def end_top(x):
    """How high the end wall still stands: its top has come down, more on the right."""
    return 9.2 - 0.30 * max(x + 1.0, 0) ** 1.35 + 0.9 * ragged(x, 3.0, 59, 1.0, 1.3) + 0.35 * ragged(x, 9.0, 63, 1.0, 4.1)


def end_gone(x, y):
    return y > end_top(x)


def end_open(y):
    """What the end wall leaves open at this height, for its arch and windows, each with the
    stones that frame it."""
    out = []
    w = gate_open(y)
    if w > 0.1:
        out.append((-w, w))
    q = LANCET
    if q["sill"] < y < q["spring"]:
        out += [(x - q["radius"] + q["off"] - 0.02, x + q["radius"] - q["off"] + 0.02) for x in LANCETS]
    elif q["spring"] <= y < q["spring"] + q["radius"] + 0.24:
        w = math.sqrt(max((q["radius"] + 0.24) ** 2 - (y - q["spring"]) ** 2, 0)) - q["off"]
        out += [(x - w, x + w) for x in LANCETS if w > 0.05]
    w = (EYE + 0.27) ** 2 - (y - EYE_AT) ** 2
    if w > 0.01:
        out.append((-math.sqrt(w), math.sqrt(w)))
    return sorted(out)


def end_courses():
    """The end wall's stones, course by course."""
    rng = np.random.default_rng(800)
    wall, gaps = Courses(), []
    for low, high in coursed(rng, -0.35, 9.9, (0.28, 0.44)):
        y = 0.5 * (low + high)
        wall.row(low, high, gaps)
        gaps = end_open(y)
        ends = [-4.95] + [v for gap in gaps for v in gap] + [4.95]
        for a, b in zip(ends[::2], ends[1::2]):
            for x0, x1 in lengths(rng, a, b, (0.42, 0.9)):
                x = 0.5 * (x0 + x1)
                if end_gone(x, y):
                    continue
                way = free(lambda d, u: end_gone(x + d, y + u))
                by = any(min(abs(x0 - v), abs(x1 - v)) < 0.05 for gap in gaps for v in gap)
                edge = by or end_gone(x + 0.6, y) or end_gone(x - 0.6, y) or end_gone(x, y + 0.45)
                through = by and (y < GATE["spring"] or abs(x) > 3.3)
                deep = THICK / 2 if through else (0.42 if edge else 0.15)
                half, at = ((x1 - x0) / 2 - 0.005, (high - low) / 2 - 0.005, deep), (x, y, END - deep + rng.normal(0, 0.01))
                more = dict(more=0.0 if edge else 0.05, slack=1.0 if way is None else 3.0, broken=() if way is None else broke(rng, way))
                if through:
                    more.update(open_=(), back=False)
                wall.stone(x0, x1, lambda m, half=half, at=at, more=more: m.stone(half, flat(at, X, Y, Z), **more))
    return wall


def end_wall(m, mesh):
    for _, _, _, _, lay in end_courses().stand()[0]:
        lay(m)
    # The windows' frames.
    q = LANCET
    for k, x in enumerate(LANCETS):
        for right in (True, False):
            half_arch(m, END - 0.30, right, -1, 9, 90 + 2 * k + right, q["spring"], q["off"], ((q["radius"], q["radius"] + 0.24, 0.32),), out=0.02, size=0.21, x=x)
        m.stone((0.47, 0.085, 0.60), flat((x, q["sill"] + 0.03, END - 0.56), X, Y, Z), r=0.03, back=False)
    count = 13
    for k in range(count):
        a = 2 * math.pi * (k + 0.3) / count
        if not end_gone(math.cos(a) * (EYE + 0.2), EYE_AT + math.sin(a) * (EYE + 0.2) + 0.12):
            m.stone((math.pi * (EYE + 0.13) / count - 0.004, 0.34, 0.14), ring((0.0, EYE_AT, END - 0.30), X, Y, Z, EYE + 0.13, a), r=0.02, more=-0.03)
    r = GATE["radius"]
    apex = lambda radius: GATE["spring"] + math.sqrt(radius ** 2 - GATE["off"] ** 2)
    key_stone(m, END - 0.42, apex(r) - 0.035, apex(r + 0.74) + 0.03, 0.66)
    for right in (True, False):
        half_arch(m, END - 0.42, right, -1, 9, 80 + right, GATE["spring"], GATE["off"], ((r, r + 0.36, 0.62), (r + 0.36, r + 0.74, 0.46)), out=0.03, size=0.30)
        # Slender shafts in the jambs, and the ledge the arch springs from.
        s = 1 if right else -1
        w = r - GATE["off"]
        face = math.pi if s > 0 else 0.0
        for k, z in enumerate((END - 0.10, END - 0.80)):
            round_column(m, s * (w + 0.05), z, face, 0.35, GATE["spring"] - 0.34, 0.155, (0.6, 0.95), half_turn=2.4, seed=60 + k + 2 * right)
            top = GATE["spring"]
            cap = [(top - 0.36, 0.152, 0), (top - 0.33, 0.185, 0), (top - 0.30, 0.185, 0), (top - 0.28, 0.155, 0), (top - 0.20, 0.175, 0.3), (top - 0.10, 0.225, 0.8), (top - 0.085, 0.245, 1), (top - 0.01, 0.255, 1), (top, 0.12, 1)]
            turned_stone(mesh, s * (w + 0.05), z, face, cap, 560 + k + 2 * right, sides=56)
            foot = [(-0.3, 0.26, 1), (0.12, 0.26, 1), (0.15, 0.24, 0.3), (0.21, 0.235, 0), (0.26, 0.20, 0), (0.30, 0.205, 0), (0.34, 0.185, 0), (0.36, 0.155, 0)]
            turned_stone(mesh, s * (w + 0.05), z, face, foot, 580 + k + 2 * right, sides=56)


def fallen(m, mesh):
    from .fallen import crowns, drums, lip, rubble
    rubble(m)
    crowns(m)
    lip(m)
    drums(mesh)


def make_hall(names=()):
    fine, plain = Mesh(), Mesh()
    parts = {}

    def masonry(name, seed, build, **worn):
        if names and name not in names:
            return
        mesh = Mesh()
        m = Masonry(seed, WAY)
        build(m, mesh)
        P, N, moss = m.into(mesh, **worn)
        m.behind(plain)
        write_glb(name, mesh, {"stone": painted("stone.jpg", "stone_n.jpg", "stone_s.jpg", other="weather.png")})
        print("%-12s %5d stones" % (name, m.stones))
        parts[name] = (P, N, moss)

    def sides(side, seed):
        def build(m, mesh):
            side_wall(m, side)
            for k, z in enumerate(RIBS):
                pier(m, mesh, side, z, seed + k)
        return build

    def ribs(m, mesh):
        for k, z in enumerate(RIBS):
            for right in (True, False):
                half_arch(m, z, right, -1, rib_top(z, right), 10 * k + right)
            if z != -13.7:
                key_stone(m, z, SPRING + math.sqrt(RIB ** 2 - OFF ** 2) - 0.05, SPRING + math.sqrt(WEB ** 2 - OFF ** 2) + 0.05, 0.36, 0.17)
        vault(m)

    masonry("left", 11, sides(LEFT, 10))
    masonry("right", 12, sides(RIGHT, 30))
    masonry("over", 13, ribs, foot=-3.0)
    masonry("end", 14, end_wall)
    masonry("fallen", 15, fallen, moss=1.1, inside=0.0)
    closed(plain)
    filled(plain)
    write_glb("plain", plain, {"back": painted(None, None, None, rough=1.0, both=True)})
    return parts


def sheet(plain, p, q, n):
    """A plain strip between two rows of places, facing `n`."""
    P = np.stack([p, q])
    n = np.broadcast_to(np.asarray(n, float), P.shape)
    turned = np.cross(P[0, 1] - P[0, 0], P[1, 0] - P[0, 0]) @ n[0, 0] < 0
    plain.grid("back", P, np.zeros((P.size // 3, 2)), (0.2, 0.2, 0.18), normals=n, flip=bool(turned))


def band(plain, middle, z0, z1, r0, r1, a0, a1):
    """A plain piece of a ring: what fills an arch behind its stones."""
    a = np.linspace(a0, a1, 40)
    out = np.stack([np.cos(a), np.sin(a), 0 * a], -1)
    at = lambda r, z: np.array([middle[0], middle[1], z]) + r * out
    sheet(plain, at(r0, z0), at(r0, z1), -out)
    sheet(plain, at(r1, z0), at(r1, z1), out)
    sheet(plain, at(r0, z0), at(r1, z0), (0, 0, -1))
    sheet(plain, at(r0, z1), at(r1, z1), (0, 0, 1))


def filled(plain):
    """What the walls and arches have behind their stones, so that no joint shows the sky."""
    r, q = GATE["radius"], LANCET
    for s in (-1, 1):
        for x, inner, outer, deep, spring, off, z, last in [(0, r, r + 0.74, 0.40, GATE["spring"], GATE["off"], END - 0.42, None)] + [
                (x, q["radius"], q["radius"] + 0.34, 0.16, q["spring"], q["off"], END - 0.30, None) for x in LANCETS] + [
                (0, RIB, WEB, 0.27, SPRING, OFF, z, {(-13.7, 1): 0.44, (-13.7, -1): 0.36}.get((z, s))) for z in RIBS]:
            top = last if last else math.acos(off / (inner + 0.05))
            a0, a1 = (0.0, top) if s > 0 else (math.pi - top, math.pi)
            band(plain, (x - s * off, spring), z - deep, z + deep, inner + 0.05, outer - 0.04, a0, a1)
    # The end wall, from the arch or the floor to a little under its broken top, and only
    # where its stones stand: past one that has come down is the sky.
    x = np.linspace(-4.72, 4.72, 237)
    width = x[1] - x[0]
    level = np.arange(-0.6, 9.8, width)
    top = np.array([end_top(v) for v in x]) - 0.50
    stands = np.zeros((len(level), len(x)), bool)
    for a, b, low, high, _ in end_courses().stand()[0]:
        stands |= ((level > low - 0.01) & (level < high + 0.01))[:, None] & (x > a - 0.01) & (x < b + 0.01)
    solid = stands.copy()
    for by in (-1, 1):
        solid &= np.roll(stands, by, 0) & np.roll(stands, by, 1)
    for j, y in enumerate(level):
        solid[j] &= y < np.minimum(np.minimum(np.roll(top, 3), np.roll(top, -3)), top)
        for a, b in end_open(y):
            # A little into the frames' own stones, which hide its steps.
            solid[j] &= (x < a - 0.06) | (x > b + 0.06)
        w = gate_open(y)
        if y > GATE["spring"] and w > 0:
            solid[j] |= (np.abs(x) > max(w - 0.25, 0)) & (np.abs(x) < w + 0.1) & (y < top)
    for z, n in ((END - 0.14, (0, 0, 1)), (END - THICK + 0.10, (0, 0, -1))):
        j, i = np.nonzero(solid)
        corner = lambda di, dj: np.stack([x[0] + (i + di - 0.5) * width, level[0] + (j + dj - 0.5) * width, np.full(len(i), z)], -1)
        P = np.stack([corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)], 1).reshape(-1, 3)
        k = np.arange(len(i))[:, None] * 4
        F = np.concatenate([k + [[0, 1, 2]], k + [[0, 2, 3]]])
        plain.add("back", P, np.broadcast_to(np.asarray(n, float), P.shape), np.zeros((len(P), 2)), (0.2, 0.2, 0.18), F if n[2] > 0 else F[:, ::-1])
    # The vault's ridge.
    crown = SPRING + math.sqrt(WEB ** 2 - OFF ** 2)
    ridge = [[stone[:2] for right, web in vault_courses() if right == side for stone in web.stand(narrow=1.3)[0] if stone[3] > crown - 0.30] for side in (True, False)]
    for z in np.arange(END, 2.4, 0.2):
        if all(any(a - 0.02 < z + b < c + 0.02 for a, c in side) for side in ridge for b in (-0.1, 0.1)):
            p = lambda y: np.array([[-0.35, y, z + 0.1], [0.35, y, z + 0.1]])
            sheet(plain, p(crown + 0.02), p(crown + 0.02) - [0, 0, 0.2], (0, -1, 0))
            sheet(plain, p(crown + 0.30), p(crown + 0.30) - [0, 0, 0.2], (0, 1, 0))


def closed(plain):
    """What the eye never sees but light must not get through: the piers' insides, the end
    behind the eye."""
    def box(low, high):
        low, high = np.asarray(low, float), np.asarray(high, float)
        for a in range(3):
            for end in (0, 1):
                b, c = (a + 1) % 3, (a + 2) % 3
                q = np.zeros((4, 3))
                q[:, a] = high[a] if end else low[a]
                q[:, b] = [low[b], high[b], high[b], low[b]]
                q[:, c] = [low[c], low[c], high[c], high[c]]
                n = np.zeros(3)
                n[a] = 1 if end else -1
                f = [[0, 1, 2], [0, 2, 3]] if end else [[0, 2, 1], [0, 3, 2]]
                plain.add("back", q, np.broadcast_to(n, (4, 3)), np.zeros((4, 2)), (0.2, 0.2, 0.18), f)
    for z in RIBS:
        for s in (-1, 1):
            box((min(s * 4.32, s * 4.68), -0.5, z - 0.46), (max(s * 4.32, s * 4.68), SPRING - 0.05, z + 0.46))
            # Behind it, between the walls' ends; not into the breach, where it would be seen.
            ends = [z + e if not wall_gone(s, 2.5, z + 2.4 * e) else z for e in (-0.52, 0.52)]
            box((min(s * 4.74, s * 4.98), -0.5, ends[0]), (max(s * 4.74, s * 4.98), SPRING - 0.05, ends[1]))
    box((-6.0, -0.6, 4.4), (6.0, 11.0, 4.7))
    # A dark hole under the sea, out of which the open water has its reflection probe: what
    # it falls back on where the screen shows nothing is then no bright sky (sea.wgsl).
    box((43.7, -0.9, -62.3), (44.3, -0.5, -61.7))
    box((-5.7, -0.6, 2.2), (-5.0, 6.0, 4.6))
    box((5.0, -0.6, 2.2), (5.7, 6.0, 4.6))
    box((-5.7, 9.9, 2.0), (5.7, 10.1, 4.6))
