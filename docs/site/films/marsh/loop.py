#!/usr/bin/env python3
"""The front page's loop of the film, from its drawn pictures:

    python3 loop.py FRAMES WORK OUT [--frost BINARY] [--width W] [--crf N] [--fps 30]

FRAMES holds the film as 840 PNG files in their order (step 10 to step 849). A walk forward has no
way back to its start, so the loop's end dissolves into the same walk as it was before its
first picture: this draws those steps, in WORK, from a copy of the game that starts
`EARLY` steps sooner. That run's reeds and ripples are at another moment of the wind than the
film's, so its first pictures give way to the film's own over half a second, the camera and
the lanterns being in the same place in both. The first picture of the loop is its poster.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
EARLY = 108                     # steps the copy starts before the film's step 0
FIRST, LAST = 10, 849           # the film's own steps
OVER = 96                       # steps the end takes to dissolve
GIVES = (40, 70)                # the early run gives way to the film between these steps
SIZE = (1920, 1080)
# Stands in for ffmpeg under `frost film`: the raw pictures it is handed are kept without any
# loss while the card draws on, and every other call goes to ffmpeg as it came.
KEEP = """#!/bin/sh
for last in "$@"; do :; done
case " $* " in *" -i - "*) exec ffmpeg -v error -y -f rawvideo -pix_fmt rgb24 -s %dx%d -r 60 -i - -c:v libx264rgb -preset ultrafast -qp 0 -an "$last" ;; esac
exec ffmpeg "$@"
""" % SIZE

ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
ask.add_argument("frames", type=Path)
ask.add_argument("work", type=Path)
ask.add_argument("out", type=Path)
ask.add_argument("--frost", default="frost")
ask.add_argument("--width", type=int, default=1280)
ask.add_argument("--crf", default="24")
ask.add_argument("--fps", type=int, default=30, choices=(30, 60))
ask.add_argument("--poster", type=Path)
args = ask.parse_args()


def early():
    """The walk from step FIRST - OVER up to GIVES[1], drawn once: a folder of pictures, the
    one of film step n called n + EARLY."""
    game, film = args.work / "early", args.work / "early-film" / "film"
    first, last = FIRST - OVER, GIVES[1]
    if (film / "done").exists():
        return film
    shutil.rmtree(game, ignore_errors=True)
    shutil.copytree(HERE, game, ignore=shutil.ignore_patterns("*.py", "piece_*"))
    text = (game / "director.luau").read_text()
    # The first leg of the walk goes on backwards in a straight line, so the curve through the
    # keys is the film's own from step 0 on.
    legs = [[float(v) for v in row.split(",")] for row in re.findall(r"^    \{ ([-\d., ]+) \},$", text, re.M)][:2]
    back = [legs[0][0] - 120] + [a - (b - a) * 120 / (legs[1][0] - legs[0][0]) for a, b in zip(legs[0][1:], legs[1][1:])]
    text, keys = re.subn(r"^(local WALK = \{\n)", lambda m: m.group(1) + "    { " + ", ".join(f"{v:.6f}" for v in back) + " },\n", text, count=1, flags=re.M)
    text, starts = re.subn(r"state\.n = 0$", f"state.n = -{EARLY}", text, count=1, flags=re.M)
    text, at = re.subn(r"direct\(0\)$", f"direct(-{EARLY})", text, count=1, flags=re.M)
    if (keys, starts, at) != (1, 1, 1):
        sys.exit("loop.py: director.luau has no WALK, `state.n = 0` or `direct(0)` where it had")
    (game / "director.luau").write_text(text)
    settle = 12                 # pictures before the first one kept, for the steady edges
    (game / "early.toml").write_text(f'[camera.play]\ngame = true\n[[cut]]\ncamera = "play"\nsteps = [{first + EARLY - 1 - settle}, {last + EARLY}]\n[sound]\ngame = 0\n')
    shutil.rmtree(film.parent, ignore_errors=True)
    keep = args.work / "keep.sh"
    keep.write_text(KEEP)
    keep.chmod(0o755)
    subprocess.run([args.frost, "film", game / "game.toml", "--cameras", game / "early.toml", "--out", film.parent, "--size", "%dx%d" % SIZE, "--fps", "60", "--shutter", "8"], env={**os.environ, "FROST_FFMPEG": str(keep.resolve())}, check=True)
    film.mkdir(exist_ok=True)
    subprocess.run(["ffmpeg", "-v", "error", "-i", next(film.parent.glob("*.mp4")), "-compression_level", "1", "-start_number", str(first + EARLY - settle), film / "%d.png"], check=True)
    (film / "done").touch()
    return film


def opened(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(SIZE[1], SIZE[0], 3).astype(np.float32)


def ease(a, b, x):
    t = min(max((x - a) / (b - a), 0.0), 1.0)
    return t * t * (3 - 2 * t)


def main():
    drawn = sorted(args.frames.glob("*.png"))
    if len(drawn) != LAST - FIRST + 1:
        sys.exit(f"loop.py: {args.frames} holds {len(drawn)} pictures and the film has {LAST - FIRST + 1}")
    before = early()
    film = lambda n: opened(drawn[n - FIRST])
    sooner = lambda n: opened(before / f"{n + EARLY}.png")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    # A light blur before it is made smaller, as scripts/site_films does: the dither, shrunk,
    # is noise that costs a film several times its size.
    shrink = f"gblur=sigma=0.6,scale={args.width}:-2:flags=lanczos"
    # Said and meant: untagged, one player takes a film for one standard's colours and the next for another's.
    hd = ":out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709"
    to = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % SIZE, "-r", str(args.fps), "-i", "-",
                           "-vf", shrink + hd, "-c:v", "libx264", "-preset", "veryslow", "-refs", "4", "-crf", args.crf,
                           "-movflags", "+faststart", "-an", args.out], stdin=subprocess.PIPE)
    for n in range(FIRST, LAST + 1, 60 // args.fps):
        if n < GIVES[0]:
            picture = sooner(n)
        elif n < GIVES[1]:
            t = ease(*GIVES, n)
            picture = sooner(n) * (1 - t) + film(n) * t
        elif n <= LAST - OVER:
            picture = film(n)
        else:
            t = ease(LAST - OVER, LAST + 1, n)
            picture = film(n) * (1 - t) + sooner(n - (LAST - FIRST + 1)) * t
        picture = np.round(picture).astype(np.uint8)
        if n == FIRST and args.poster:
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "%dx%d" % SIZE, "-i", "-", "-vf", shrink, "-frames:v", "1", "-update", "1", "-q:v", "3", args.poster], input=picture.tobytes(), check=True)
        to.stdin.write(picture.tobytes())
    to.stdin.close()
    if to.wait():
        sys.exit("loop.py: ffmpeg did not make the film")
    print(f"{args.out}: {args.out.stat().st_size / 1e6:.2f} MB")


main()
