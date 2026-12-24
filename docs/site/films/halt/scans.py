"""The photographs of the film "The snow halt": sizes the scans for the picture, weathers
the wood, and works iron out of a lichened rock.

    python3 make.py take FOLDER     FOLDER holds Poly Haven's downloads, one folder a scan
"""

import math
import os

import numpy as np

from kit import ROWS, SCAN, jpg, opened, softened, step, unit


def weathered(color, normal, surface, seed, cracks, rows=None, deep=1.0, lichen_=0.42):
    """Forty winters on a scan of sounder wood, its grain running down the picture: the soft
    wood gone from between the hard, checks opened along it, stains, lichen. The height
    that takes is worked into the normal map with the scan's own. `rows`: the boards'
    strips, which no crack leaves."""
    rng = np.random.default_rng(seed)
    tall, wide = color.shape[:2]
    even = lambda p: p / max(p.std(), 1e-9)
    grey = color.mean(2)
    slow = softened(grey, 26, 26)
    fine = np.tanh(even(grey / slow - 1) * 0.55) / 0.55
    grain = even(softened(fine, 12, 0.7))
    speck = rng.normal(0, 1, (tall, wide))
    furrow = even(softened(speck, 90, 1.7))
    broad = even(softened(rng.normal(0, 1, (tall, wide)), 260, 7.0))
    blot = even(softened(rng.normal(0, 1, (tall, wide)), 70, 34))
    lichen = even(softened(rng.normal(0, 1, (tall, wide)), 7, 6)) + 0.8 * even(softened(rng.normal(0, 1, (tall, wide)), 50, 40))
    split = np.zeros((tall, wide))
    for _ in range(cracks):
        long = int(np.exp(rng.uniform(math.log(50), math.log(700))))
        # Most are hairlines; one in nine is open.
        half = (rng.uniform(0.9, 2.1) if rng.random() < 0.11 else rng.uniform(0.16, 0.62)) * (0.55 + 0.45 * (long / 700) ** 0.5) * tall / 2048
        lane = rows[rng.integers(len(rows))] if rows else (0, wide)
        margin = 8 if rows else 0
        s_ = np.arange(long)
        wander = np.cumsum(softened(rng.normal(0, 1, (long, 1)), 9, 0.1)[:, 0]) * 0.22
        x = rng.uniform(lane[0] + margin, lane[1] - margin) + wander + s_ * rng.normal(0, 0.012)
        if rows:
            x = np.clip(x, lane[0] + 3, lane[1] - 3)
        y = (int(rng.integers(tall)) + s_) % tall
        w = half * np.sin(math.pi * (s_ + 0.5) / long) ** 0.55 * (0.75 + 0.5 * rng.random(long))
        for d in range(-6, 7):
            c = np.floor(x).astype(int) + d
            much = np.clip(w - np.abs(c + 0.5 - x) + 0.5, 0, 1)
            split[y, c % wide] = np.maximum(split[y, c % wide], much)
    soft = softened(split, 1.0, 1.1)
    height = 0.46 * grain + 0.40 * fine + 0.36 * furrow + 0.22 * broad - 4.6 * soft
    much = np.minimum(np.exp(0.135 * grain + 0.125 * fine + 0.075 * furrow + 0.06 * broad + 0.10 * blot), 1.45)
    out = np.clip(color * much[..., None], 0, 1)
    pale = step(1.7, 3.0, lichen + 0.5 * fine)[..., None] * lichen_
    out = out * (1 - pale) + np.array([0.52, 0.54, 0.47]) * (0.85 + 0.1 * fine[..., None]) * pale
    out = out * (1 - 0.82 * np.clip(soft * 1.2, 0, 1))[..., None]
    rise = deep * 0.16
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * 0.5 * rise
    dy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * 0.5 * rise
    n = normal * 2 - 1
    n = unit(np.stack([n[..., 0] * 1.4 - dx, n[..., 1] * 1.4 + dy, np.maximum(n[..., 2], 0.2)], -1))
    closed = np.clip(1 - 0.85 * soft - 0.10 * np.clip(-height, 0, 3) / 3, 0, 1)
    held = np.stack([surface[..., 0] * closed, np.clip(surface[..., 1] + 0.10 * pale[..., 0] + 0.03 * fine, 0, 1), surface[..., 2] * 0], -1)
    return np.clip(out, 0, 1), n * 0.5 + 0.5, held


def take(folder):
    """The scans out of a folder of downloads, into art/scan."""
    os.makedirs(SCAN, exist_ok=True)
    three = lambda file, kinds, size: [opened(os.path.join(folder, file % kind), size, size) for kind in kinds]

    def keep(name, kept):
        for picture, end in zip(kept, ("", "_n", "_s")):
            jpg(name + end + ".jpg", picture, 4 if end == "_s" else 3)

    wood = three("fine_grained_wood/fine_grained_wood_%s_2k.jpg", ("col", "nor_gl", "arm"), 2048)
    wood[0] = np.clip(0.16 + 1.15 * (wood[0] * 0.55 + 0.45 * wood[0].mean(2, keepdims=True)), 0, 1)
    keep("wood", weathered(*wood, seed=12, cracks=430, lichen_=0.22))
    # The boards' grain runs along u: stood up to be weathered, and laid down again.
    planks = three("brown_planks_05/brown_planks_05_%s_2k.jpg", ("diff", "nor_gl", "arm"), 2048)
    stood = lambda p: p.transpose(1, 0, 2)
    bent = stood(planks[1])
    bent = np.stack([1 - bent[..., 1], 1 - bent[..., 0], bent[..., 2]], -1)
    out = weathered(stood(planks[0]) * np.array([0.93, 0.90, 0.86]), bent, stood(planks[2]), seed=5, cracks=620, rows=[(a, b) for a, b in ROWS], lichen_=0.20)
    back = np.stack([1 - out[1][..., 1], 1 - out[1][..., 0], out[1][..., 2]], -1)
    keep("planks", [stood(out[0]), stood(back), stood(out[2])])
    keep("bark", three("chinese_cedar_bark/chinese_cedar_bark_%s_2k.jpg", ("diff", "nor_gl", "arm"), 1024))
    # Iron: a lichened rock's patches, as rust on dark metal.
    rock = opened(os.path.join(folder, "mossy_rock/mossy_rock_diff_2k.jpg"), 1024, 1024)
    grey = rock.mean(2)
    rank = np.argsort(np.argsort(grey.reshape(-1))).reshape(grey.shape) / grey.size
    fine = np.clip((grey - grey.mean()) / grey.std() * 0.10, -0.25, 0.25)[..., None]
    rusty = step(0.60, 0.93, rank)[..., None]
    iron = (np.array([0.205, 0.195, 0.190]) * (1 - rusty) + np.array([0.43, 0.245, 0.135]) * rusty) * (1 + 1.4 * fine)
    bend = opened(os.path.join(folder, "mossy_rock/mossy_rock_nor_gl_2k.jpg"), 1024, 1024)
    jpg("iron.jpg", iron, 3)
    jpg("iron_n.jpg", bend, 3)
    # Painted iron: the same skin under forty coats of black, soot and oil in streaks, a
    # little rust where the paint has gone.
    tall, wide = grey.shape
    rng = np.random.default_rng(31)
    even = lambda p: p / max(p.std(), 1e-9)
    streak = even(softened(rng.normal(0, 1, (tall, wide)), 60, 5)) * 0.6 + even(softened(rng.normal(0, 1, (tall, wide)), 160, 24)) * 0.6
    chip = step(0.955, 0.985, rank)[..., None]
    soot = np.clip(0.5 + 0.13 * streak + 0.15 * fine[..., 0], 0, 1)[..., None]
    paint = (0.115 + 0.075 * soot) * np.array([1.0, 0.985, 0.96]) * (1 - chip) + np.array([0.30, 0.17, 0.10]) * chip
    # Its skin: plate that was rolled and hammered, brush marks; none of the rock's cracks.
    high = sum(much * even(softened(rng.normal(0, 1, (tall, wide)), a, b)) for much, a, b in ((1.5, 60, 60), (0.40, 16, 16), (0.05, 7, 2.2), (0.012, 1.2, 1.2)))
    slope = lambda axis: (np.roll(high, -1, axis) - np.roll(high, 1, axis)) * 0.5
    n = unit(np.stack([-slope(1), slope(0), np.ones_like(high)], -1))
    rough = np.clip(0.34 + 0.20 * soot[..., 0] + 0.30 * chip[..., 0] + 0.03 * streak, 0.15, 1)
    jpg("paint.jpg", paint, 3)
    # The same skin under white, for a colour of its own: soot in its streaks, chipped to rust.
    worn = (0.50 + 0.34 * soot) * np.ones(3) * (1 - chip) + np.array([0.34, 0.22, 0.17]) * chip
    jpg("rust.jpg", worn, 3)
    jpg("paint_n.jpg", n * 0.5 + 0.5, 3)
    jpg("paint_s.jpg", np.stack([np.ones_like(rough), rough, np.zeros_like(rough)], -1), 3)
