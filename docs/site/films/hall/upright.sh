#!/bin/sh
# The front page's film of the hall for a phone held upright, from the page's own 1080p film:
#
#     docs/site/films/hall/upright.sh OUT.mp4
#
# The middle of the picture at its full height, which is all such a phone shows of it; twelve
# seconds, the end dissolved into the walk as it was just before the first picture (loop.py).
cd "$(dirname "$0")/../../../.." || exit 1
exec ffmpeg -v error -y -i docs/site/landing/home/assets/can/hall-1080p.mp4 -an -filter_complex "
  [0:v]crop=608:1080,split[a][b];
  [a]trim=start_frame=190:end_frame=910,setpts=PTS-STARTPTS[walk];
  [b]trim=start_frame=106:end_frame=190,setpts=PTS-STARTPTS[before];
  [walk][before]xfade=transition=fade:duration=1.4:offset=10.6,fps=30,format=yuv420p,
  setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709[v]" \
  -map "[v]" -c:v libx264 -preset veryslow -crf 24 -movflags +faststart "${1:?OUT.mp4}"
