#!/usr/bin/env python3
"""Films Frozen Horizon: `python3 film.py OUT [--size 3840x2160] [--pieces 16]`.

The models first (make.py, which needs numpy), then the 24 seconds in pieces, one short run
of the engine each, kept without loss; then three files, all of the same
720 pictures: moon.mp4 (1280x720), moon-1080p.mp4 and moon-poster.jpg, the first picture.
Nothing is done to a picture but making it smaller.

`FROST` is the program (else `frost`), `HOLD` a command to run each piece under, such as
`lockf -k FILE` where others want the graphics card too. `FROST_FFMPEG` is for the pieces
alone: a program that takes the film's arguments and writes without loss. A piece that is
there already is kept, so a stopped take goes on where it stopped. The page takes moon.mp4
and the poster; moon-1080p.mp4 is on no page yet and so not in the repository."""
import argparse
import os
import shlex
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
STEPS, RATE = 1440, 30
COLOUR = ["-pix_fmt", "yuv420p", "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-movflags", "+faststart"]


def run(command, **more):
    subprocess.run([str(part) for part in command], check=True, **more)


def pieces(out, size, count, shutter, angle):
    """The pieces' films, in order. Each starts at the step its first picture ends on, so
    no picture is made twice and none is missing."""
    films, span = [], STEPS // count
    shot = open(os.path.join(HERE, "cameras.toml")).read()
    if span % (60 // RATE):
        sys.exit("a piece must be a whole number of pictures")
    for start in range(0, STEPS, span):
        folder = os.path.join(out, "piece%04d" % start)
        film = os.path.join(folder, "film.mp4")
        films.append(film)
        if os.path.exists(os.path.join(folder, "done")):
            continue
        cut = os.path.join(out, "piece%04d.toml" % start)
        with open(cut, "w") as file:
            file.write(shot.replace("[0, %d]" % STEPS, "[%d, %d]" % (start, start + span)))
        run(shlex.split(os.environ.get("HOLD", "")) + [os.environ.get("FROST", "frost"), "film", os.path.join(HERE, "game.toml"), "--cameras", cut, "--out", folder,
             "--size", size, "--fps", RATE, "--shutter", shutter, "--angle", angle])
        open(os.path.join(folder, "done"), "w").close()
        print("piece", start, "of", STEPS, flush=True)
    return films


def main():
    asked = argparse.ArgumentParser()
    asked.add_argument("out")
    asked.add_argument("--size", default="3840x2160")
    asked.add_argument("--pieces", type=int, default=16)
    asked.add_argument("--shutter", type=int, default=8)
    asked.add_argument("--angle", type=int, default=180)
    asked = asked.parse_args()
    out = os.path.abspath(asked.out)
    os.makedirs(out, exist_ok=True)
    run([sys.executable, os.path.join(HERE, "make.py")])
    films = pieces(out, asked.size, asked.pieces, asked.shutter, asked.angle)
    listed = os.path.join(out, "pieces.txt")
    with open(listed, "w") as file:
        file.writelines("file '%s'\n" % film for film in films)
    whole = ["ffmpeg", "-v", "error", "-y", "-f", "concat", "-safe", "0", "-i", listed]
    for name, size, rate in (("moon.mp4", "1280:720", "505k"), ("moon-1080p.mp4", "1920:1080", "1900k")):
        smaller = ["-an", "-vf", "scale=%s:flags=lanczos+accurate_rnd+full_chroma_int:in_color_matrix=bt709:out_color_matrix=bt709,format=yuv420p,setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709" % size]
        # Dark skies band where the coder spends little on them, so it is told to spend more there;
        # twice over, so that it knows where the bits of a small file are wanted.
        # One key picture, the first: at a second one the whole sky would change by a hair at once.
        coder = ["-c:v", "libx264", "-preset", "veryslow", "-profile:v", "high", "-level:v", "4.0", "-refs", "4", "-g", STEPS * RATE // 60, "-sc_threshold", "0", "-b:v", rate, "-x264-params", "aq-mode=3:aq-strength=1.0", "-passlogfile", os.path.join(out, name)]
        run(whole + smaller + coder + COLOUR + ["-pass", "1", "-f", "null", "-"])
        run(whole + smaller + coder + COLOUR + ["-pass", "2", os.path.join(out, name)])
    run(whole + ["-an", "-vf", "scale=1280:720:flags=lanczos", "-frames:v", "1", "-q:v", "2", os.path.join(out, "moon-poster.jpg")])


if __name__ == "__main__":
    main()
