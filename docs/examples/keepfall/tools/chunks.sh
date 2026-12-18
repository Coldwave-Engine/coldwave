#!/bin/bash
# chunks.sh KIT_DIR: cuts the castle pieces of Kenney's Castle Kit into chunks (fracture.py, in
# Blender) into art/castle beside this folder, gives them the kit's picture (glbpatch.py) and writes
# chunks.luau (chunklist.py). KIT_DIR is the kit's "Models/GLB format" folder, as downloaded from
# kenney.nl/assets/castle-kit. Needs `blender` on PATH.
set -e
T=$(cd "$(dirname "$0")" && pwd); G=$(cd "$T/.." && pwd); K="$1"
W=$(mktemp -d); : > "$W/list.txt"
fr() { blender -b --factory-startup -P "$T/fracture.py" -- "$K/$1.glb" "$W/out" "$1" "$2" "$3" "$4" 2>&1 | grep -E "^CHUNK " >> "$W/list.txt"; python3 -I "$T/glbpatch.py" "$K/$1.glb" "$W/out/$1".*.glb; }
fr wall 0 0.42,0.86 -
fr wall-doorway - 0.55,0.98 -
fr tower-base 0 0.66 0
fr tower-square-base 0 - 0
fr tower-square-mid-windows 0 0.5 0
fr tower-square-mid 0 0.5 0
cp "$W/out/"*.glb "$G/art/castle/"
python3 -I "$T/chunklist.py" "$W/list.txt" > "$G/chunks.luau"
rm -rf "$W"; wc -l "$G/chunks.luau"
