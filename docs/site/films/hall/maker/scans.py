"""The photographs: taken out of a folder of downloads, sized, and evened out so that no
stone shows where its picture begins again. NOTES.md says whose they are."""

import os

import numpy as np

from .shapes import SCAN, jpg, opened, png, softened


def even(p):
    return (p - p.mean()) / max(p.std(), 1e-9)


def take(folder):
    os.makedirs(SCAN, exist_ok=True)
    at = lambda name: os.path.join(folder, name)
    # A lichened rock face: its broad light and dark taken out, its colour half kept.
    rock = opened(at("mossy_rock/mossy_rock_diff_2k.jpg"), 2048, 2048)
    grey = rock.mean(2, keepdims=True)
    broad = softened(grey[..., 0], 150, 150)[..., None]
    rock = rock * (grey.mean() / broad) ** 0.8
    grey = rock.mean(2, keepdims=True)
    rock = np.clip(0.44 * (grey + (rock - grey) * 0.62) / grey.mean(), 0, 1)
    jpg("stone.jpg", rock, 3)
    jpg("stone_n.jpg", opened(at("mossy_rock/mossy_rock_nor_gl_2k.jpg"), 2048, 2048), 3)
    jpg("stone_s.jpg", opened(at("mossy_rock/mossy_rock_arm_2k.jpg"), 1024, 1024), 4)


def weather(size=1024):
    """art/scan/weather.png: three patterns that go round without a seam, for the shaders:
    clouds of every size, moss as it stands (small tufts), and what water leaves as it runs
    down a wall."""
    rng = np.random.default_rng(4)
    white = lambda: rng.normal(0, 1, (size, size))
    clouds = sum(even(softened(white(), s, s)) * w for s, w in ((90, 1.0), (40, 0.62), (17, 0.40), (7, 0.27), (3, 0.18)))
    tufts = even(softened(white(), 3.0, 3.0)) * 0.7 + even(softened(white(), 1.3, 1.3)) * 0.5 + even(softened(white(), 9, 9)) * 0.45
    runs = even(softened(white(), 130, 5)) + 0.7 * even(softened(white(), 60, 2.2)) + 0.5 * even(softened(white(), 220, 16))
    ranked = lambda p: np.argsort(np.argsort(p.reshape(-1))).reshape(p.shape) / (p.size - 1.0)
    png(os.path.join(SCAN, "weather.png"), np.round(np.stack([ranked(clouds), ranked(tufts), ranked(runs)], -1) * 255))
