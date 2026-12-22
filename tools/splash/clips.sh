#!/usr/bin/env bash
# Makes the splash's clip, still and phone still, every frame drawn by the engine:
# `frost run --splash SECONDS` over Embers' first frame, one frame at a time; ffmpeg only
# joins the frames and lays tools/splash/sound.py's sound under them.
#
#   tools/splash/clips.sh OUT_DIR [FROST]
set -euo pipefail
OUT=${1:?OUT_DIR}
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
FROST=${2:-$ROOT/target/debug/frost}
GAME=$ROOT/fixtures/embers/game.toml
WORK=$OUT/.work
FPS=60
FRAMES=180               # 3.0 s: the splash, then the game clear for a moment
BEST=100                 # 1.67 s: whole, the light risen behind the line
PHONE=1080x2340          # 9:19.5
PHONE_SAFE=0,132,0,102   # a notch above, a home bar below
mkdir -p "$OUT" "$WORK/frames" "$WORK/phone"
export FROST GAME

python3 "$HERE/sound.py" "$WORK" >/dev/null

# Frame N at SIZE into DIR.
frame() {
    local n=$1 size=$2 dir=$3 more=${4:-}
    "$FROST" run --headless --steps 1 --size "$size" $more --shot "0=$dir/$(printf %05d "$n").png" \
        --splash "$(python3 -c "print($n / 60)")" "$GAME" >/dev/null 2>&1
}
export -f frame

seq 0 $((FRAMES - 1)) | xargs -P 4 -I{} bash -c "frame {} 1920x1080 $WORK/frames"
ffmpeg -loglevel error -y -framerate $FPS -i "$WORK/frames/%05d.png" -i "$WORK/splash.wav" \
    -c:v libx264 -pix_fmt yuv420p -crf 14 -preset slow -c:a aac -b:a 192k -shortest "$OUT/splash.mp4"
cp "$WORK/frames/$(printf %05d $BEST).png" "$OUT/splash.png"
frame $BEST $PHONE "$WORK/phone" "--safe $PHONE_SAFE"
cp "$WORK/phone/$(printf %05d $BEST).png" "$OUT/splash-phone.png"
echo "$OUT"
