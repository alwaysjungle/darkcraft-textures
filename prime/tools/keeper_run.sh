#!/bin/bash
# tools/keeper_run.sh <tag> <check...>: Engine Keeper runs (docs/KEEPER.md) of this repo's release exe,
# one heavy job under tools/heavy.sh. Output in D:/WorldPlanner_bench/<tag>/<check>/; one line per check:
#   crash          WP_TEST_PANIC writes crash_<utc>.txt (message, backtrace, git), the next launch reports it
#   fuzz[:N]       N random valid + edge API calls on the platform editor (map.load relaunches too); every call answered, no panic
#   gfuzz[:N]      the same on the game boot (games/gym): game menus, pause/resume, player.input, map.load refused
#   game[:MIN]     the game boot players run (games/gym), REAL clock (WP_SERVE_CLOCK=real), uncapped: title > new game >
#                  MIN minutes (3) of runs, jumps, falls off the map (respawn) and reloads; p99, frames over 33 ms, RAM, VRAM
#   gvsync[:MIN]   the same with vsync on (the monitor's rate): respawn and level-load times as players get them
#   mvsync[:MIN]   K5: gvsync on the mountain (games/keeper_mtn): deaths and reloads 900 m from the spawn, so the respawn
#                  and the load re-stream it under the 120k upload budget; RAM budget 4 GB. Serve checks set WP_WINWATCH=1.
#   soak[:MIN]     MIN minutes (15) of random teleports on the mountain, play mode: RSS must plateau (<3 %, spot return)
#   esoak[:MIN]    the same in the editor (capture camera moves instead of the player)
#   gsoak[:MIN]    the game boot (games/sample): title > new game > teleports
#   tport          real clock: 13 editor-camera jumps on the mountain (scripts/keeper_teleport.wps), WP_HITCH probe
#   bench          real clock: the G3 mountain bench (scripts/bench_mountain.wps), WP_HITCH over KEEPER_HITCH_MS (18)
#                  (both: KEEPER_ENV="WP_UPLOAD_KV=0 ..." for A/B runs; HITCHLOG = the mean probe split of the hitches)
# KEEPER_CAP_MB (8192) quits the exe past that working set; KEEPER_SEED (1) seeds the driver. Logs: panic / ERROR / WARN counts per run.
set -u
TAG=${1:?usage: tools/keeper_run.sh <tag> <check...>}; shift
ROOT=$(cd "$(dirname "$0")/.." && pwd)
[ "${HEAVY_HELD:-0}" = 1 ] || exec bash "$ROOT/tools/heavy.sh" bash "$0" "$TAG" "$@"
EXE=$ROOT/target/release/worldplanner.exe
export PATH="$HOME/.cargo/bin:$PATH"
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
cd "$ROOT" || exit 2
PORT=${KEEPER_PORT:-47871}
CAP=${KEEPER_CAP_MB:-8192}
FAILS=0
say() { echo "$*" | tee -a "D:/WorldPlanner_bench/$TAG/keeper.txt"; }
mkdir -p "D:/WorldPlanner_bench/$TAG"
# logstats <log>: panics, ERROR lines, WARN lines and the top WARN message
logstats() {
  local p e w top
  p=$(grep -c "panicked at" "$1"); e=$(grep -c " ERROR " "$1"); w=$(grep -c " WARN " "$1")
  top=$(grep " WARN " "$1" | sed -E 's/^.*WARN [^:]*: //' | cut -c1-70 | sort | uniq -c | sort -rn | head -1 | sed 's/^ *//')
  echo "panics $p, ERROR $e, WARN $w${top:+ (top: $top)}"
}
# serve_run <dir> <timeout> <exe args...> & then the driver; waits for the exe
for chk in "$@"; do
  name=${chk%%:*}; arg=${chk#*:}; [ "$arg" = "$chk" ] && arg=""
  OUT=D:/WorldPlanner_bench/$TAG/$name; mkdir -p "$OUT"; W=$(cygpath -m "$OUT")
  case $name in
  crash)
    rm -rf "$OUT/reports"; mkdir -p "$OUT/reports"
    WP_CRASH_DIR=$(cygpath -w "$OUT/reports") WP_HIDDEN=1 WP_TEST_PANIC=90 timeout 300 "$EXE" --world maps/platform --script scripts/gate_smoke.wps > "$OUT/crash.log" 2>&1; rc1=$?
    f=$(ls "$OUT/reports"/crash_*.txt 2>/dev/null | head -1)
    WP_CRASH_DIR=$(cygpath -w "$OUT/reports") WP_HIDDEN=1 timeout 300 "$EXE" --world maps/platform --script scripts/gate_smoke.wps > "$OUT/next.log" 2>&1; rc2=$?
    r=0; [ -n "$f" ] && grep -q "message: WP_TEST_PANIC" "$f" && grep -q "^git: [0-9a-f]" "$f" && grep -q "keeper.rs" "$f" || r=1
    grep -q "KEEPER: the last run crashed" "$OUT/next.log" && [ "$rc2" = 0 ] || r=1
    [ "$rc1" = 0 ] && r=1
    [ $r = 0 ] && st=PASS || { st=FAIL; FAILS=$((FAILS + 1)); }
    say "$st keeper crash: panic rc=$rc1, report $(basename "${f:-none}") ($(wc -l < "${f:-/dev/null}") lines, $(grep '^gpu:' "${f:-/dev/null}" | cut -c1-60)), next launch rc=$rc2 noticed=$(grep -c 'KEEPER: the last run crashed' "$OUT/next.log")"
    ;;
  fuzz|gfuzz|soak|esoak|gsoak|game|gvsync|mvsync)
    vis=(WP_HIDDEN=1 WP_NOVSYNC=1)
    case $name in
      fuzz) args=(--world maps/platform); drv=(fuzz --calls "${arg:-300}"); envs=() ;;
      gfuzz) args=(--game games/gym/game.json); drv=(fuzz --calls "${arg:-300}" --game); envs=() ;;
      game|gvsync) args=(--game games/gym/game.json); drv=(game --minutes "${arg:-3}"); envs=(WP_SERVE_CLOCK=real)
        vis=(WP_NOVSYNC=1); [ "$name" = gvsync ] && vis=() ;;
      mvsync) args=(--game games/keeper_mtn/game.json); drv=(game --minutes "${arg:-4}" --budget-mb 4096 --far 900); envs=(WP_SERVE_CLOCK=real WP_NO_DEMO=1); vis=() ;;
      soak) args=(--world maps/b_mountain); drv=(soak --minutes "${arg:-15}" --play); envs=(WP_NO_DEMO=1) ;;
      esoak) args=(--world maps/b_mountain); drv=(soak --minutes "${arg:-15}"); envs=(WP_NO_DEMO=1) ;;
      gsoak) args=(--game games/sample/game.json); drv=(soak --minutes "${arg:-15}" --play); envs=() ;;
    esac
    tmo=$(python -c "print(int(${arg:-15} * 60 + 900))" 2>/dev/null || echo 2700)
    # shellcheck disable=SC2086
    ( env "${vis[@]}" "${envs[@]}" WP_WINWATCH=1 ${KEEPER_ENV:-} "WP_BENCH=$OUT/frames.csv" timeout "$tmo" "$EXE" "${args[@]}" --serve $PORT > "$OUT/exe.log" 2>&1; echo $? > "$OUT/exe.rc" ) &
    epid=$!
    if [ "$name" = gsoak ]; then
      "$ROOT/target/release/wpctl.exe" --port $PORT --wait 120 game.wait_state '{"state":"title","timeout_s":180}' > "$OUT/game.log" 2>&1
      "$ROOT/target/release/wpctl.exe" --port $PORT game.menu '{"item":"new_game"}' >> "$OUT/game.log" 2>&1
      "$ROOT/target/release/wpctl.exe" --port $PORT game.wait_state '{"state":"ingame","timeout_s":180}' >> "$OUT/game.log" 2>&1
      drv=(soak --minutes "${arg:-15}")
    fi
    line=$(python tools/keeper_drive.py "${drv[@]}" --port $PORT --out "$W" --cap-mb "$CAP" --warm-s "${KEEPER_WARM_S:-120}" --max-growth "${KEEPER_MAX_GROWTH:-3}" --seed "${KEEPER_SEED:-1}" 2>"$OUT/drive.err" | tee "$OUT/drive.out" | tail -1); drc=$?
    # a map.load relaunch outlives $epid: make sure the last server is gone
    "$ROOT/target/release/wpctl.exe" --port $PORT --wait 2 engine.quit > /dev/null 2>&1
    [ -z "$line" ] && line="$name FAIL: driver printed nothing ($(tail -1 "$OUT/drive.err"))"
    wait $epid
    erc=$(cat "$OUT/exe.rc" 2>/dev/null || echo 99)
    hitch=$(python tools/keeper_hitch.py "$OUT/frames.csv" 30 2>/dev/null | cut -c1-260)
    st=PASS; { [[ $line == *PASS* ]] && [ "$erc" = 0 ] && ! grep -q "panicked at" "$OUT/exe.log"; } || { st=FAIL; FAILS=$((FAILS + 1)); }
    say "$st keeper $name${KEEPER_ENV:+ ($KEEPER_ENV)}: $line | exe rc=$erc | $(logstats "$OUT/exe.log") | $hitch"
    ;;
  tport|bench)
    scr=scripts/keeper_teleport.wps; hms=${KEEPER_HITCH_MS:-33.3}
    [ "$name" = bench ] && { scr=scripts/bench_mountain.wps; hms=${KEEPER_HITCH_MS:-18}; }
    # shellcheck disable=SC2086
    env WP_NO_DEMO=1 WP_NOVSYNC=1 "WP_HITCH=$hms" ${KEEPER_ENV:-} "WP_BENCH=$OUT/frames.csv" timeout 900 "$EXE" --world maps/b_mountain --script "$scr" > "$OUT/exe.log" 2>&1; erc=$?
    st=PASS; { [ "$erc" = 0 ] && ! grep -q "panicked at" "$OUT/exe.log"; } || { st=FAIL; FAILS=$((FAILS + 1)); }
    say "$st keeper $name${KEEPER_ENV:+ ($KEEPER_ENV)}: $(python tools/keeper_hitch.py "$OUT/frames.csv" 5 2>&1 | cut -c1-300) | $(python tools/keeper_hitch.py --log "$OUT/exe.log" 2>&1 | cut -c1-420) | exe rc=$erc | $(logstats "$OUT/exe.log")"
    ;;
  *) say "FAIL keeper: no check $name"; FAILS=$((FAILS + 1)) ;;
  esac
done
say "KEEPER $TAG: $([ $FAILS = 0 ] && echo PASS || echo "FAIL ($FAILS)")"
[ $FAILS = 0 ]
