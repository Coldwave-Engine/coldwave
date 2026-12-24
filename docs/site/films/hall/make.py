"""Writes what the film "The drowned hall" (docs/site/films/hall) is drawn from, into art/.

Every shape is made here, from fixed seeds and no clock; the surfaces are photographs of
real ones (art/scan, NOTES.md says whose). It needs Python with numpy (Blender's own will
do) and ffmpeg:

  python3 make.py take FOLDER    the photographs out of a folder of Poly Haven's downloads
  python3 make.py [PIECE...]     every piece, or those named (hall, growth, stag, ...)

The pieces are in maker/: stone.py how a stone is made, hall.py where each stands,
fallen.py those that fell, rocks.py scans of rocks, growth.py what grows, stag.py the stag,
beyond.py what lies beyond the great door, scans.py the photographs."""

import sys
import time

from maker import beyond, growth, hall, rocks, scans, stag

PIECES = {"weather": scans.weather, "hall": hall.make_hall, "growth": growth.make_growth, "rocks": rocks.make_rocks, "stag": stag.make_stag, "beyond": beyond.make_beyond, "sky": beyond.make_sky}


def main():
    if len(sys.argv) > 2 and sys.argv[1] == "take":
        scans.take(sys.argv[2])
        rocks.take(sys.argv[2])
        return
    only = sys.argv[1:] or list(PIECES)
    for name in only:
        PIECES[name]()


if __name__ == "__main__":
    main()
