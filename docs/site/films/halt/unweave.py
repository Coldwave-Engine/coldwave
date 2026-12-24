#!/usr/bin/env python3
"""Takes a fine weave out of the film's drawn pictures:

    python3 unweave.py PICTURE.png OUT.png
    python3 unweave.py PICTURES OUTDIR          (OUTDIR may be PICTURES itself)

`air.wgsl` adds up the fog in steps along each pixel's line of sight, and where in a step it
looks is staggered from pixel to pixel. A picture is eight moments, each an eighth of a step
further, so the stagger cancels but for the error inside one eighth: a sawtooth over the
pixel's own place in it, up to thirteen levels of 255 beside the great lamp. That place is known,
by the sum the shader makes. So the one thing measured here is how strongly the picture
follows the sawtooth, for each block of eight pixels and each colour, and only that is taken
away. Where the picture's own grain could be the cause (boards, snow, bark) nothing is.
"""
import subprocess
import sys
from pathlib import Path

import numpy as np

BLOCK = 8
SOFT = (1 / 16, 4 / 16, 6 / 16, 4 / 16, 1 / 16)
GRAIN = 5 * BLOCK * BLOCK       # about how many pixels vote on one block's strength


def soften(a):
    """Five wide, both ways."""
    for axis in (0, 1):
        wide = np.pad(a, [(2, 2) if k == axis else (0, 0) for k in (0, 1)], mode="edge")
        n = a.shape[axis]
        a = sum(np.float32(w) * (wide[k:k + n] if axis == 0 else wide[:, k:k + n]) for k, w in enumerate(SOFT))
    return a


def between(pixels, blocks):
    """The matrix that goes from blocks to pixels, straight between the blocks' middles."""
    x = np.clip((np.arange(pixels) + 0.5) / BLOCK - 0.5, 0, blocks - 1)
    i = np.minimum(x.astype(int), blocks - 2)
    m = np.zeros((pixels, blocks), np.float32)
    m[np.arange(pixels), i] = 1 - (x - i)
    m[np.arange(pixels), i + 1] = x - i
    return m


class Unweave:
    def __init__(self, width, height):
        self.shape = height // BLOCK, BLOCK, width // BLOCK, BLOCK
        x, y = np.meshgrid(np.arange(width, dtype=np.float32), np.arange(height, dtype=np.float32))
        stagger = np.mod(np.float32(52.9829189) * np.mod(x * np.float32(0.06711056) + y * np.float32(0.00583715), 1), 1)
        self.saw = (1 - 2 * np.mod(8 * stagger - 0.5, 1)).astype(np.float32)
        self.seen = self.saw - soften(self.saw)
        self.down, self.across = between(height, height // BLOCK), between(width, width // BLOCK).T

    def votes(self, a):
        return soften(a.reshape(self.shape).mean((1, 3)))

    def __call__(self, picture):
        """The picture (height, width, 3; 0 to 255) without its weave, and the most taken from a value."""
        out, most = np.empty_like(picture), 0.0
        for c in range(3):
            fine = picture[:, :, c] - soften(picture[:, :, c])
            calm = (np.abs(fine) < 9).astype(np.float32)         # flakes and edges have no vote
            fine *= calm
            of = self.votes(self.seen * self.seen * calm) + 1e-3
            strength = self.votes(fine * self.seen) / of
            told = strength * strength * of
            rest = np.maximum(self.votes(fine * fine) - told, 0)  # what the sawtooth does not explain
            sure = told / (told + 4 * rest / GRAIN + 0.004) * np.clip(1.6 - rest / 30, 0, 1) * (self.votes(calm) > 0.5)
            weave = (self.down @ (strength * sure).astype(np.float32) @ self.across) * self.saw
            out[:, :, c] = picture[:, :, c] - weave
            most = max(most, float(np.abs(weave).max()))
        return out, most


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    many = src.is_dir()
    files = sorted(src.glob("*.png")) if many else [src]
    if many:
        dst.mkdir(exist_ok=True)
    said = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=width,height", "-of", "csv=p=0", files[0]], capture_output=True, check=True, text=True).stdout
    width, height = (int(v) for v in said.strip().split(","))
    raw = ["-f", "rawvideo", "-pix_fmt", "rgb24"]
    took = ["-start_number", "1", "-i", src / "%05d.png"] if many else ["-i", src]
    gave = ["-start_number", "1", dst / "%05d.png"] if many else ["-frames:v", "1", "-update", "1", dst]
    read = subprocess.Popen(["ffmpeg", "-v", "error", "-threads", "1", *took, *raw, "-"], stdout=subprocess.PIPE)
    write = subprocess.Popen(["ffmpeg", "-v", "error", "-y", *raw, "-s", f"{width}x{height}", "-i", "-", "-threads", "1", "-compression_level", "1", *gave], stdin=subprocess.PIPE)
    unweave, most = Unweave(width, height), 0.0
    for _ in files:
        drawn = np.frombuffer(read.stdout.read(width * height * 3), np.uint8).reshape(height, width, 3)
        clear, taken = unweave(drawn.astype(np.float32))
        most = max(most, taken)
        write.stdin.write(np.clip(clear + 0.5, 0, 255).astype(np.uint8).tobytes())
    write.stdin.close()
    if write.wait():
        sys.exit("unweave.py: ffmpeg did not write the pictures")
    print(f"{len(files)} pictures; the most taken from a value is {most:.1f} of 255")


main()
