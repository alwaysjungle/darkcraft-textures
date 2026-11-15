#!/bin/bash
# tools/gif.sh <prefix> [fps] [width]: <prefix>_000.png... (capture.frames, docs/AGENT_API.md) to
# <prefix>.gif with ffmpeg (two-pass palette). Dev-only: needs ffmpeg on PATH.
set -eu
P=${1:?usage: tools/gif.sh <prefix> [fps] [width]}
FPS=${2:-15}; W=${3:-480}
ls "${P}"_000.png > /dev/null
ffmpeg -loglevel error -y -framerate "$FPS" -i "${P}_%03d.png" \
  -vf "fps=$FPS,scale=$W:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4" \
  "${P}.gif"
echo "GIF ${P}.gif $(wc -c < "${P}.gif") bytes"
