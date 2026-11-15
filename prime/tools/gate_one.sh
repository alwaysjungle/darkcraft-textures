#!/bin/bash
# tools/gate_one.sh <tag> [views] [shot]: a quick G4 bisect step (about one minute, no build).
# Runs the release exe's --shots (all views by default: a WP_VIEWS subset changes the frame count
# before the shot, so it is NOT comparable with the full-run baseline) and prints that shot's PSNR
# against the g0c baseline and its g0 noise floor. Default shot: cliff. Output in
# D:/WorldPlanner_bench/one_<tag>/.
set -u
TAG=${1:?usage: tools/gate_one.sh <tag> [views] [shot]}
VIEWS=${2:-all}
SHOT=${3:-cliff}
VENV=(); [ "$VIEWS" != all ] && VENV=(WP_VIEWS="$VIEWS")
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=D:/WorldPlanner_bench/one_$TAG
BASE=${GATE_BASE:-D:/WorldPlanner_bench/g0c}
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
rm -rf "$OUT"; mkdir -p "$OUT/shots"
cd "$ROOT" || exit 2
env WP_HIDDEN=1 "${VENV[@]}" timeout 400 "$ROOT/target/release/worldplanner.exe" --shots "$OUT/shots" > "$OUT/run.log" 2>&1
echo "rc=$?" >> "$OUT/run.log"
p=$(ffmpeg -hide_banner -nostats -i "$OUT/shots/$SHOT.png" -i "$BASE/shots/$SHOT.png" -lavfi psnr -f null - 2>&1 | grep -o 'average:[^ ]*' | cut -d: -f2)
f=$(awk -v n="$SHOT.png" '$1==n{print $2}' "$BASE/noise.txt")
echo "ONE $TAG $SHOT psnr ${p:-none} floor $f ($(tail -1 "$OUT/run.log"))"
