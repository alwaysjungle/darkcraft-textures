#!/bin/bash
# tools/platformer_proof.sh [out_dir] [moves]: boots the platformer gym (games/gym/game.json) with the agent
# API, runs tools/platformer_proof.py (a GIF per move, the hero turnaround sheet, numbers per move) and
# stops the game it started. A heavy job: run it under tools/heavy.sh. Needs a release build, python, ffmpeg.
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=${1:-D:/WorldPlanner_bench/a1}
PORT=${PORT:-52631}
mkdir -p "$OUT"
cd "$ROOT" || exit 2
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
./target/release/worldplanner.exe --game games/gym/game.json --serve "$PORT" > "$OUT/game.log" 2>&1 &
PID=$!
python -u tools/platformer_proof.py "$PORT" "$OUT" ${2:-} > "$OUT/proof.txt" 2>&1
rc=$?
WIN=$(cat /proc/$PID/winpid 2>/dev/null)
kill "$PID" 2>/dev/null
[ -n "$WIN" ] && taskkill //PID "$WIN" //F > /dev/null 2>&1
echo "PROOF rc=$rc"
tail -14 "$OUT/proof.txt"
