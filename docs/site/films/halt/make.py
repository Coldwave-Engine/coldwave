"""Makes the models and the sky of the film "The snow halt": the snow and what stands in it
(land.py), the firs (trees.py), the halt and its lamp (house.py), the train (train.py).

    python3 make.py             writes art/*.glb, art/*.png and places.luau
    python3 make.py house       only that
    python3 make.py take FOLDER writes art/scan from a folder of downloads (scans.py)

Python with numpy (Blender's own will do) and ffmpeg. The same files every time, byte for
byte. NOTES.md says whose photographs are in art/scan and what was done to them.
"""

import sys

import house
import land
import scans
import train
import trees

PARTS = {
    "ground": [land.make_ground],
    "track": [land.make_track],
    "telegraph": [land.make_poles],
    "house": [house.make_house, house.make_post, house.make_lamp],
    "train": [train.make_train],
    "firs": [trees.make_firs, land.make_places],
    "flakes": [land.make_flakes],
    "sky": [land.make_sky, land.make_cloud],
}


def main():
    if len(sys.argv) > 2 and sys.argv[1] == "take":
        scans.take(sys.argv[2])
        return
    for name in sys.argv[1:] or PARTS:
        for make in PARTS[name]:
            make()


if __name__ == "__main__":
    main()
