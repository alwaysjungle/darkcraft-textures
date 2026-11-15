#!/usr/bin/env bash
# Update the user's test copy D:/WorldPlanner_play from master at a good point (lead only).
# Never deletes anything: the old exe is renamed worldplanner_old_<stamp>.exe; assets/scripts copy new or
# newer files only; maps copy NEW files only (the user's own map edits in the copy are never overwritten).
# Usage: bash tools/update_play.sh "<one-line what's new>"   (run detached; prints UPDATED <sha> last)
set -euo pipefail
SRC=D:/WorldPlanner; DST=D:/WorldPlanner_play; NOTE="${1:-update}"
cd "$SRC"
if tasklist //FI "IMAGENAME eq worldplanner.exe" | grep -qi worldplanner; then
  echo "STOP: a worldplanner.exe is running (builder bench, gate, or the user's copy). Not updating."; exit 1; fi
if tasklist //FI "IMAGENAME eq cargo.exe" | grep -qi cargo; then echo "STOP: cargo is busy (builder lane)."; exit 1; fi
[ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "STOP: master has uncommitted changes"; exit 1; }
SHA=$(git rev-parse --short HEAD)
cargo build --release 2>&1 | tail -3
[ -f target/release/worldplanner.exe ] || { echo "STOP: no release exe"; exit 1; }
STAMP=$(date +%m%d_%H%M)
[ -f "$DST/worldplanner.exe" ] && mv "$DST/worldplanner.exe" "$DST/worldplanner_old_$STAMP.exe"
cp target/release/worldplanner.exe "$DST/worldplanner.exe"
rc() { robocopy "$@" //NFL //NDL //NJH //NJS //NP >/dev/null || [ $? -lt 8 ]; }
rc "$(cygpath -w "$SRC/assets")"  "$(cygpath -w "$DST/assets")"  //E //XO
rc "$(cygpath -w "$SRC/scripts")" "$(cygpath -w "$DST/scripts")" //E //XO
rc "$(cygpath -w "$SRC/maps")"    "$(cygpath -w "$DST/maps")"    //E //XC //XN //XO
rc "$(cygpath -w "$SRC/games")"   "$(cygpath -w "$DST/games")"   //E //XC //XN //XO
printf 'master %s built %s\n%s\n' "$SHA" "$(date '+%Y-%m-%d %H:%M')" "$NOTE" > "$DST/BUILD.txt"
cmp -s target/release/worldplanner.exe "$DST/worldplanner.exe" && echo "UPDATED $SHA (old exe kept as worldplanner_old_$STAMP.exe)" || echo "NOT UPDATED: exe copy mismatch"
