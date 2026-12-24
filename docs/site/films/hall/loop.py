#!/usr/bin/env python3
"""A web page's loop of the film, from its drawn pictures:

    python3 loop.py FRAMES OUT [--from STEP] [--width W] [--crf N] [--fps 30] [--poster FILE]

FRAMES holds the film as its 960 PNG files in their order. The loop is twelve seconds of it.
A walk forward has no way back to its start, so the loop's end dissolves into the walk as it
was just before the loop's first picture, which the film has. The first picture is the poster.
"""
import argparse
import subprocess
import sys
from pathlib import Path

import numpy as np

FILM, LONG, OVER = 960, 720, 84          # pictures: the film's, the loop's, the dissolve's
SIZE = (1920, 1080)

ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ask.add_argument("frames", type=Path)
ask.add_argument("out", type=Path)
ask.add_argument("--from", dest="first", type=int, default=200)
ask.add_argument("--width", type=int, default=1280)
ask.add_argument("--crf", default="24")
ask.add_argument("--fps", type=int, default=30, choices=(30, 60))
ask.add_argument("--poster", type=Path)
args = ask.parse_args()


def opened(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(SIZE[1], SIZE[0], 3).astype(np.float32)


def main():
    drawn = sorted(args.frames.glob("*.png"))
    if len(drawn) != FILM:
        sys.exit(f"loop.py: {args.frames} holds {len(drawn)} pictures and the film has {FILM}")
    if not OVER <= args.first <= FILM - LONG:
        sys.exit(f"loop.py: --from must be from {OVER} to {FILM - LONG}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    # A light blur before it is made smaller: the dither, shrunk, is noise that costs a film
    # several times its size.
    shrink = f"gblur=sigma=0.6,scale={args.width}:-2:flags=lanczos"
    # Said and meant: untagged, one player takes a film for one standard's colours and the next for another's.
    hd = ":out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709"
    raw = ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % SIZE]
    to = subprocess.Popen([*raw, "-r", str(args.fps), "-i", "-", "-vf", shrink + hd, "-c:v", "libx264", "-preset", "veryslow", "-refs", "4", "-crf", args.crf,
                           "-movflags", "+faststart", "-an", args.out], stdin=subprocess.PIPE)
    for n in range(0, LONG, 60 // args.fps):
        picture = opened(drawn[args.first + n])
        t = (n - (LONG - OVER)) / OVER
        if t > 0:
            t = t * t * (3 - 2 * t)
            picture = picture * (1 - t) + opened(drawn[args.first + n - LONG]) * t
        picture = np.round(picture).astype(np.uint8).tobytes()
        if n == 0 and args.poster:
            subprocess.run([*raw, "-i", "-", "-vf", shrink, "-frames:v", "1", "-update", "1", "-q:v", "3", args.poster], input=picture, check=True)
        to.stdin.write(picture)
    to.stdin.close()
    if to.wait():
        sys.exit("loop.py: ffmpeg did not make the film")
    print(f"{args.out}: {args.out.stat().st_size / 1e6:.2f} MB")


main()
