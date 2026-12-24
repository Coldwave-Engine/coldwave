"""What lies beyond the great door: a calm sea in morning mist, far hills, an island with a
ruin on it, and the sun low over the water, left of them. The light of that sky is worked out
twice from the same numbers: in sea.wgsl, which draws it, and here, as the picture that lights
the hall and that the water falls back on (art/sky.png). The hills and the island are grey
shapes, painted here."""

import math
import os

import numpy as np

from .shapes import ART, SCAN, Mesh, hashed, noise, painted, png, rolling, step, write_glb

# Towards the sun as it is seen, over the sea: 12.5 degrees up, 30 left of the way ahead (-z).
# What it sends into the hall comes from farther round and higher (scene.toml's Sky): seen
# through the breaches in the wall it would else shine into the lens.
HIGH, LEFT = math.radians(12.5), math.radians(30)
SUN = np.array([-math.cos(HIGH) * math.sin(LEFT), math.sin(HIGH), -math.cos(HIGH) * math.cos(LEFT)])


def air_light(d):
    """The sky's light from the way `d` (unit), linear: sea.wgsl's `air_light`, the same."""
    high = np.degrees(np.arcsin(np.clip(d[..., 1], -1, 1)))
    near = np.degrees(np.arccos(np.clip(d @ SUN, -1, 1)))
    low = np.exp(-np.maximum(high, 0) / 12.0)[..., None]
    base = np.array([0.105, 0.210, 0.262]) * (1 - low) + np.array([0.385, 0.490, 0.505]) * low
    side = 0.78 + 0.22 * np.cos(np.radians(near))[..., None]
    warm = (0.72 * np.exp(-near / 16.0) + 1.30 * np.exp(-near / 4.2))[..., None]
    return base * side + np.array([1.0, 0.70, 0.39]) * warm


def grained(value):
    """0 to 1 as whole levels of 255, with a grain finer than one against bands."""
    j, i = np.meshgrid(np.arange(value.shape[0]), np.arange(value.shape[1]), indexing="ij")
    grain = np.stack([hashed(i, j, 0 * i + k, 71) for k in range(value.shape[2])], -1) - 0.5
    return np.clip(np.round(value * 255 + grain), 0, 255)


def make_sky(wide=2048, tall=1024):
    """art/sky.png, the sky all round (+x at the middle, -z a quarter of the way in, y up);
    under the horizon the sea, which gives back a part of what is over it."""
    up = math.pi * (0.5 - (np.arange(tall) + 0.5) / tall)
    turn = 2 * math.pi * ((np.arange(wide) + 0.5) / wide - 0.5)
    flat = np.cos(up)[:, None]
    d = np.stack([flat * np.cos(turn)[None], np.sin(up)[:, None] * np.ones(wide), flat * np.sin(turn)[None]], -1)
    light = air_light(d * np.array([1, 1, 1]))
    over = air_light(np.abs(d) * np.sign(np.stack([d[..., 0], np.ones_like(d[..., 1]), d[..., 2]], -1)))
    given = (1 - np.abs(d[..., 1:2])) ** 5 * 0.95 + 0.03
    sea = over * given + np.array([0.012, 0.034, 0.036]) * (1 - given)
    light = np.where(d[..., 1:2] < 0, sea, light)
    value = np.where(light < 0.7, light, 0.7 + 0.3 * (1 - np.exp(-(light - 0.7) / 0.3)))
    png(os.path.join(ART, "sky.png"), grained(np.where(value <= 0.0031308, value * 12.92, 1.055 * np.maximum(value, 0) ** (1 / 2.4) - 0.055)))


# ---------------------------------------------------------------- the island

def cover(d, soft):
    """How much of a pixel a shape covers, from how far inside it is."""
    return np.clip(d / soft + 0.5, 0, 1)


def ranges(wide, tall):
    """Two far ranges of hills, how much each covers: 116 degrees by 7, the sea's edge a
    seventh of the way up. Each comes in from both sides and leaves the middle open."""
    u = ((np.arange(wide) + 0.5) / wide - 0.5) * 116.0
    v = (1 - (np.arange(tall) + 0.5) / tall) * 7.0 - 1.0
    out = []
    for seed, left, right, high in ((301, (-13, -36), (21, 40), (3.9, 3.0)), (317, (-3, -30), (12, 36), (5.6, 4.8))):
        crest, size, much = 0.0, 0.085, 1.0
        for k in range(7):
            n = 1 - np.abs(noise(u * size + 3.1 * k, 0.0, 0.0, seed + k))
            crest = crest + much * (n * n - 0.4)
            size, much = size * 2.07, much * 0.50
        body = high[0] * step(left[0], left[1], u) ** 0.8 + high[1] * step(right[0], right[1], u) ** 0.8
        top = body * (0.62 + 0.42 * crest) + 0.03 * crest * (body > 0) - 0.05
        out.append(cover(top[None] - v[:, None], 116.0 / wide * 1.3))
    return out


def make_island(wide=2048, tall=1024):
    """art/scan/island.png: red how much the island covers, green how light its side is (18
    degrees by 6, its foot a sixth of the way up); blue and alpha two far ranges (`ranges`)."""
    os.makedirs(SCAN, exist_ok=True)
    u = ((np.arange(wide) + 0.5) / wide * 2 - 1) * 9.0                 # degrees
    v = (1 - (np.arange(tall) + 0.5) / tall) * 6.0 - 1.0
    x, y = np.meshgrid(u, v)
    soft = 18.0 / wide * 1.4
    # The rock: steep on the left, where the sea works at it, falling away to the right.
    rough = lambda k, size, seed: k * rolling(u * size, 0.0, 0.0, seed, octaves=6, gain=0.55)
    body = 1.9 * step(-3.7, -2.75, u + rough(0.35, 1.3, 3)) * (1 - 0.62 * step(-1.4, 3.6, u)) * step(5.6, 2.6, u + rough(0.5, 0.9, 5))
    shelf = 0.36 * step(-4.5, -3.8, u + rough(0.25, 1.5, 7)) * step(7.0, 5.0, u)
    top = np.maximum(body, shelf) + rough(0.20, 0.9, 9) * step(0.0, 0.8, body) + rough(0.07, 5.0, 11)
    land = cover(top[None] - y, soft)
    # On its height a broken tower and what is left of a nave beside it.
    def stone(a, b, low, high, ragged, seed):
        lid = high + ragged * rolling(u * 9.0, 0.0, 0.0, seed, octaves=3)
        side = np.minimum(u - a - 0.012 * rolling(v[:, None] * 9, 0, 0, seed + 1), b + 0.012 * rolling(v[:, None] * 9, 0, 0, seed + 2) - u)
        return np.minimum(side, np.minimum(lid[None] - y, y - low))
    def door(at, low, spring, half):
        r = half * 1.45
        arch = np.minimum(r - np.hypot(u[None] - at - (r - half), y - spring), r - np.hypot(u[None] - at + (r - half), y - spring))
        return np.where(y < spring, np.minimum(half - np.abs(u[None] - at), y - low), arch)
    ground = float(np.interp(-1.75, u, top))
    tower = np.maximum(stone(-2.06, -1.52, ground - 0.5, ground + 1.62, 0.16, 21), stone(-2.06, -1.86, ground - 0.5, ground + 1.86, 0.10, 23))
    tower = np.minimum(tower, -door(-1.79, ground + 0.92, ground + 1.16, 0.065))
    nave = stone(-1.52, 0.05, ground - 0.7, ground + 0.60, 0.20, 25)
    for k, at in enumerate((-1.20, -0.80, -0.40)):
        nave = np.minimum(nave, -door(at, ground - 0.02, ground + 0.24, 0.10))
    gable = np.minimum(stone(0.02, 0.17, ground - 0.8, ground + 0.95, 0.12, 27), 9.0)
    ruin = np.maximum(np.maximum(tower, nave), gable)
    land = np.maximum(land, cover(ruin, soft))
    # A few trees, bent by the wind off the sea.
    rng = np.random.default_rng(8)
    for k in range(26):
        at = rng.uniform(0.35, 4.6)
        foot = float(np.interp(at, u, top))
        size = rng.uniform(0.12, 0.30) * (1.15 if at < 2.4 else 0.8)
        for c in range(9):
            cx, cy = at + size * (0.30 + rng.normal(0, 0.42)), foot + size * rng.uniform(0.45, 1.25)
            r = size * rng.uniform(0.18, 0.42)
            d = r * (1 + 0.35 * noise((x[:, :] - cx) * 26, (y - cy) * 26, 0.0, 60 + c)) - np.hypot((x - cx) * 0.85, y - cy) if False else None
            i0, i1 = np.searchsorted(u, [cx - 2 * r, cx + 2 * r])
            j0, j1 = np.searchsorted(-v, [-(cy + 2 * r), -(cy - 2 * r)])
            px, py = x[j0:j1, i0:i1], y[j0:j1, i0:i1]
            d = r * (1 + 0.45 * rolling(px * 21, py * 21, 0.0, 60 + c + 9 * k, octaves=3)) - np.hypot((px - cx) * 0.85, py - cy)
            land[j0:j1, i0:i1] = np.maximum(land[j0:j1, i0:i1], cover(d, soft))
        i0, i1 = np.searchsorted(u, [at - 0.02, at + size])
        px, py = x[:, i0:i1], y[:, i0:i1]
        trunk = 0.012 - np.abs(px - at - 0.3 * np.clip(py - foot, 0, size) * 0.9)
        land[:, i0:i1] = np.maximum(land[:, i0:i1], cover(np.minimum(trunk, np.minimum(py - foot + 0.1, foot + size * 0.8 - py)), soft))
    # Its sides: gullies and ledges, lighter towards the sun.
    g = 0.5 + 0.5 * rolling(x * 2.6 + 0.35 * rolling(x * 3, y * 3, 0, 31), y * 1.1, 0.0, 33, octaves=6, gain=0.6)
    lean = np.gradient(top, u)
    side = np.clip(0.42 + 0.55 * (g - 0.5) + 0.10 * np.clip(lean, -1, 2)[None] + 0.22 * step(-2.3, -3.6, x), 0, 1)
    shade = np.stack([land, side, *ranges(wide, tall)], -1)
    png(os.path.join(SCAN, "island.png"), np.round(shade * 255))


def make_beyond():
    """art/beyond.glb, the shell the sky and the far sea are drawn on, one metre round the eye
    (scene.toml says how far off it stands), and art/water.glb, the water up to it."""
    make_island()
    rows, cols = 48, 96
    up = np.linspace(-math.pi / 2, math.pi / 2, rows + 1)
    turn = np.linspace(0, 2 * math.pi, cols + 1)
    P = np.stack([np.cos(up)[:, None] * np.cos(turn)[None], np.sin(up)[:, None] * np.ones(cols + 1), np.cos(up)[:, None] * np.sin(turn)[None]], -1)
    mesh = Mesh()
    mesh.grid("beyond", P, np.zeros((P.size // 3, 2)), (1, 1, 1), normals=-P)
    write_glb("beyond", mesh, {"beyond": painted("island.png", other="weather.png", rough=1.0, both=True)})
    # And the water, from the hall's dark end to where the shell takes over.
    flat = Mesh()
    x, z = np.meshgrid(np.linspace(-46, 46, 24), np.linspace(-64, 5, 24))
    flat.grid("water", np.stack([x, 0 * x, z], -1), np.zeros((x.size, 2)), (1, 1, 1), normals=np.tile([0.0, 1.0, 0.0], (x.size, 1)))
    write_glb("water", flat, {"water": painted("island.png", other="weather.png", rough=1.0, both=True)})
