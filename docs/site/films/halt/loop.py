#!/usr/bin/env python3
"""The web page's loop of the film, from its drawn pictures:

    python3 loop.py FRAMES OUT.mp4 [--width W] [--crf N] [--fps 30] [--poster OUT.jpg] [--start STEP]

FRAMES holds the film as PNG files in their order, one a step, the first being step 13. The
loop is twelve seconds: the stillness, the glow, the train, the steam. Then the train standing
there dissolves into the steps before the loop's first one, when the line was empty, as if
the snow had fallen over it. It begins at `--start`, with the train standing: that is the
picture a page shows before the film has loaded (`--poster`), and nothing jumps when it has.
"""
import argparse
import subprocess
import sys
from pathlib import Path

import numpy as np

BEGINS = 13                     # the step of the first picture
FIRST, LAST = 171, 890          # the steps of the film the loop shows
OVER = 90                       # steps the end takes to dissolve into those before FIRST

ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ask.add_argument("frames", type=Path)
ask.add_argument("out", type=Path)
ask.add_argument("--width", type=int, default=1280)
ask.add_argument("--crf", default="26")
ask.add_argument("--fps", type=int, default=30, choices=(30, 60))
ask.add_argument("--poster", type=Path)
ask.add_argument("--start", type=int, default=791)
args = ask.parse_args()


def size_of(path):
    said = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=width,height", "-of", "csv=p=0", path], capture_output=True, check=True, text=True).stdout
    return tuple(int(v) for v in said.strip().split(","))


def opened(paths, size):
    """The pictures one after another, decoded by one ffmpeg."""
    held = subprocess.Popen(["cat", *paths], stdout=subprocess.PIPE)
    read = subprocess.Popen(["ffmpeg", "-v", "error", "-f", "image2pipe", "-c:v", "png", "-i", "-", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdin=held.stdout, stdout=subprocess.PIPE)
    for _ in paths:
        yield np.frombuffer(read.stdout.read(size[0] * size[1] * 3), np.uint8).reshape(size[1], size[0], 3).astype(np.float32)


def main():
    drawn = sorted(args.frames.glob("*.png"))
    if len(drawn) < LAST - BEGINS + 1:
        sys.exit(f"loop.py: {args.frames} holds {len(drawn)} pictures and the loop needs {LAST - BEGINS + 1}")
    size = size_of(drawn[0])
    long = LAST - FIRST + 1
    # Each picture shown is a step, and near the loop's end a second one that it dissolves into.
    shown = []
    for k in range(0, long, 60 // args.fps):
        n = FIRST + (args.start - FIRST + k) % long
        t = max(n - (LAST - OVER), 0) / (OVER + 1)
        shown.append(([n, n - long] if t > 0 else [n], t * t * (3 - 2 * t)))
    pictures = opened([drawn[n - BEGINS] for steps, _ in shown for n in steps], size)

    args.out.parent.mkdir(parents=True, exist_ok=True)
    shrink = f"gblur=sigma=0.6,scale={args.width}:-2:flags=lanczos"
    # Said and meant: untagged, one player takes a film for one standard's colours and the next for another's.
    hd = ":out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709"
    to = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % size, "-r", str(args.fps), "-i", "-",
                           "-vf", shrink + hd, "-c:v", "libx264", "-preset", "veryslow", "-refs", "4", "-crf", args.crf,
                           "-movflags", "+faststart", "-an", args.out], stdin=subprocess.PIPE)
    for k, (steps, t) in enumerate(shown):
        picture = next(pictures)
        if len(steps) == 2:
            picture = picture * (1 - t) + next(pictures) * t
        raw = np.round(picture).astype(np.uint8).tobytes()
        if k == 0 and args.poster:
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % size, "-i", "-", "-vf", shrink, "-frames:v", "1", "-update", "1", "-q:v", "3", args.poster], input=raw, check=True)
        to.stdin.write(raw)
    to.stdin.close()
    if to.wait():
        sys.exit("loop.py: ffmpeg did not make the film")
    print(f"{args.out}: {args.out.stat().st_size / 1e6:.2f} MB")


main()
