#!/bin/bash
# tools/gate.sh <tag> [--baseline] [--g7]
# The six round gates of docs/GAME_ENGINE_PLAN.md (G6 keeper: docs/KEEPER.md) on the repo holding this script, release profile.
# Prints one PASS/FAIL line per gate and a summary line; every log, csv and shot goes to
# D:/WorldPlanner_bench/<tag>/. `--baseline` records the reference instead (G0: `tools/gate.sh g0
# --baseline`): hashes, warnings, bench, start times, shots twice (their PSNR is the noise floor).
# GATE_BASE=<dir> compares against another baseline; GATE_ONLY=3,4 runs only those gates (the
# exe already built; gate.txt is appended to, not reset). Needs cargo, python and ffmpeg on PATH.
# Runs ~10 min (bench, cold start regenerates the mountain's terrain cache); one at a time, nothing
# else heavy on the PC while it runs.
set -u
TAG=${1:?usage: tools/gate.sh <tag> [--baseline] [--g7]}
# --g7 (or WP_G7=1, or 7 in GATE_ONLY) adds the R1 render gate G7 (opt-in until the lead turns it on)
BASELINE=0; G7=${WP_G7:-0}; G7RAN=""
for a in "${@:2}"; do case $a in --baseline) BASELINE=1 ;; --g7) G7=1 ;; esac; done
ROOT=$(cd "$(dirname "$0")/.." && pwd)
# One heavy job at a time on this PC (it crashed with two): the whole gate runs under tools/heavy.sh's lock
[ "${HEAVY_HELD:-0}" = 1 ] || exec bash "$ROOT/tools/heavy.sh" bash "$0" "$@"
OUT=D:/WorldPlanner_bench/$TAG
# g0c: master d1ef156 under the deterministic capture of round 2 (shots.rs; NOTES round 2)
BASE=${GATE_BASE:-D:/WorldPlanner_bench/g0c}
EXE=$ROOT/target/release/worldplanner.exe
# G3's A/B base: a persistent detached worktree on master with its own target/ (GATE_BASEWT)
BASEWT=${GATE_BASEWT:-D:/WorldPlanner_base}
BEXE=$BASEWT/target/release/worldplanner.exe
MTN=maps/b_mountain
export PATH="$HOME/.cargo/bin:$PATH"
# Bevy resolves the relative "assets" folder against the exe's folder (target/release), where
# there are none: point it at the repo's, so the character and other loaded assets show
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
want() { [ -z "${GATE_ONLY:-}" ] || [[ ",$GATE_ONLY," == *",$1,"* ]]; }
mkdir -p "$OUT"
cd "$ROOT" || exit 2
[ -z "${GATE_ONLY:-}" ] && : > "$OUT/gate.txt"
FAILS=0
say() { echo "$*" | tee -a "$OUT/gate.txt"; }
# gate <n> <name> <rc> <detail>
gate() {
  if [ "$BASELINE" = 1 ]; then say "BASE G$1 $2: $4"
  elif [ "$3" = 0 ]; then say "PASS G$1 $2: $4"
  else say "FAIL G$1 $2: $4"; FAILS=$((FAILS + 1)); fi
}
# run <name> <timeout s> [VAR=val ...] <exe args...>: the exe in a hidden window; log, rc, launch time
run() {
  local n=$1 t=$2; shift 2
  local envs=()
  while [ $# -gt 0 ] && [[ $1 == *=* && $1 != -* ]]; do envs+=("$1"); shift; done
  date -u +%s.%N > "$OUT/$n.t0"
  env WP_HIDDEN=1 "${envs[@]}" timeout "$t" "$EXE" "$@" > "$OUT/$n.log" 2>&1
  echo $? > "$OUT/$n.rc"
}
rc_of() { cat "$OUT/$1.rc" 2>/dev/null || echo 99; }
# R1 clean track: track <label> waits (TRACK_WAIT_MIN, 10 min) for a quiet PC (tools/heavy.sh --track); the
# TRACK line goes to track.txt and stdout; rc 1 = still loaded (NOISY)
track() { local l rc; l=$(bash "$ROOT/tools/heavy.sh" --track "$1"); rc=$?; echo "$l" >> "$OUT/track.txt"; echo "$l"; return $rc; }
# verdict <n> <name> <rc> <detail> <noisy 0/1> <track lines...>: a failure on a loaded PC is NOISY (listed with
# its culprits, never counted as a failure); a pass on a loaded PC says so
verdict() {
  local n=$1 nm=$2 rc=$3 d=$4 nz=$5 tl; shift 5
  tl=$(printf '%s\n' "$@" | grep -m1 -E ' NOISY | UNKNOWN' | cut -c1-260)
  if [ "$nz" != 0 ] && [ "$rc" != 0 ] && [ "$BASELINE" = 0 ]; then say "NOISY G$n $nm: $d; $tl"
  else gate "$n" "$nm" "$rc" "$d; track $([ "$nz" = 0 ] && echo clean || echo "NOISY: $tl")"; fi
}
# base_update: the base worktree follows master (checkout + incremental release build when master
# moved); prints its short sha
base_update() {
  [ -d "$BASEWT" ] || git -C "$ROOT" worktree add --detach "$BASEWT" master > /dev/null 2>&1
  local m h; m=$(git -C "$ROOT" rev-parse master); h=$(git -C "$BASEWT" rev-parse HEAD)
  if [ "$m" != "$h" ] || [ ! -f "$BEXE" ]; then
    git -C "$BASEWT" checkout -q --detach "$m" && (cd "$BASEWT" && cargo build --release > "$OUT/base_build.log" 2>&1)
  fi
  git -C "$BASEWT" rev-parse --short HEAD
}
# bench_one <name> <exe> <repo>: the mountain bench of one build (its own assets, maps, terrain cache)
bench_one() {
  ( cd "$3" || exit 2
    export BEVY_ASSET_ROOT="$(cygpath -w "$3")"; EXE=$2
    [ -f "$MTN/terrain.cache" ] || run "$1_warmup" 600 WP_NO_DEMO=1 --world "$MTN" --script scripts/gate_smoke.wps
    powershell -NoProfile -ExecutionPolicy Bypass -File "$ROOT/tools/gate_mem.ps1" -Exe "$(cygpath -w "$2")" > "$OUT/$1.mem" 2>&1 &
    mw=$!
    run "$1" 900 WP_NO_DEMO=1 WP_NOVSYNC=1 "WP_BENCH=$OUT/$1.csv" --world "$MTN" --script scripts/bench_mountain.wps
    wait $mw )
}

# G1 build: clean, and no file gains warnings over the baseline
if want 1; then
s=$(date +%s)
cargo build --release > "$OUT/build.log" 2>&1; brc=$?
bs=$(( $(date +%s) - s ))
grep -A6 '^warning' "$OUT/build.log" | grep -o -- '--> src/[^:]*' | sed 's/--> //' | sort | uniq -c | awk '{print $2, $1}' > "$OUT/warnings.txt"
nw=$(grep -cE '^warning: [^`]' "$OUT/build.log")
grown=""
[ -f "$BASE/warnings.txt" ] && grown=$(join -a1 -e0 -o 0,1.2,2.2 "$OUT/warnings.txt" "$BASE/warnings.txt" | awk '$2>$3{printf "%s(%d>%d) ", $1, $2, $3}')
r=$brc; [ -n "$grown" ] && [ "$BASELINE" = 0 ] && r=1
gate 1 build $r "cargo build --release rc=$brc in ${bs}s, $nw warnings${grown:+, more in: $grown}"
if [ "$brc" != 0 ]; then say "SUMMARY $TAG: FAIL (build broken, later gates not run)"; exit 1; fi
fi

# G2 bit-exact: golden_chunks passes and prints the baseline's six hashes
if want 2; then
cargo test --release --bin worldplanner golden_chunks -- --nocapture > "$OUT/golden.log" 2>&1; grc=$?
grep -o 'golden start .*' "$OUT/golden.log" | head -1 > "$OUT/golden.txt"
r=$grc; grep -q 'test result: ok. 1 passed' "$OUT/golden.log" || r=1
[ "$BASELINE" = 0 ] && ! diff -q "$OUT/golden.txt" "$BASE/golden.txt" > /dev/null && r=1
gate 2 bit-exact $r "$(cut -c1-140 "$OUT/golden.txt")"
fi

# G3 perf on the mountain: cold start (no terrain cache), warm start, then the bench as an
# interleaved A/B against the base worktree (master): base lane x3, medians compared, so
# background load hits both sides alike; three pairs, so the median drops one outlier run a side
if want 3; then
bsha=$(base_update)
# R1: a quiet PC first (still loaded after TRACK_WAIT_MIN: run anyway, a failure becomes NOISY)
trk=$(track g3); tno=$?
rm -f "$MTN/terrain.cache"
run start_cold 600 WP_NO_DEMO=1 --world "$MTN" --script scripts/gate_smoke.wps
run start_warm 600 WP_NO_DEMO=1 --world "$MTN" --script scripts/gate_smoke.wps
# PERF-1 wind tunnel: pair 0 is a discarded warm-up (file cache, driver, clocks); then G3_PAIRS (4) interleaved
# pairs; gate_stats perfab pools the frames of each side's runs less its worst-p99 run. GATE_AA=1 = A/A: the
# lane side runs the base build in the base worktree (calibrates the tunnel; any FAIL is noise)
LEXE=$EXE; LWT=$ROOT; [ "${GATE_AA:-0}" = 1 ] && LEXE=$BEXE && LWT=$BASEWT
pairs() { rm -f "$OUT"/base[0-9]*.csv "$OUT"/lane[0-9]*.csv; for i in $(seq 0 "${G3_PAIRS:-4}"); do bench_one base$i "$BEXE" "$BASEWT"; bench_one lane$i "$LEXE" "$LWT"; done; }
pairs
d=$(python tools/gate_stats.py perfab "$OUT" "$bsha" $BASELINE); r=$?
# R1: a base run whose own p99 is over 20 ms ran on a busy PC: the base and lane runs go once more
bp=$(sed -nE 's/.*; base mean [0-9.]+ p99 ([0-9.]+) .*/\1/p' <<< "$d")
if [ -n "$bp" ] && awk -v p="$bp" 'BEGIN { exit !(p > 20) }'; then
  echo "G3 rerun: base p99 $bp ms > 20; first: $d" >> "$OUT/track.txt"
  trk=$(track g3_rerun); tno=$?
  pairs; d=$(python tools/gate_stats.py perfab "$OUT" "$bsha" $BASELINE); r=$?; d="rerun (base p99 $bp > 20 ms): $d"
fi
python tools/bench.py "$OUT/lane1.csv" > "$OUT/bench.txt" 2>&1
for n in base1 lane1 base2 lane2 base3 lane3; do [ "$(rc_of $n)" != 0 ] && r=1 && d="$n rc=$(rc_of $n); $d"; done
post=$(TRACK_WAIT_MIN=0 track g3_post) || tno=1
verdict 3 perf $r "$d" "$tno" "$trk" "$post"
fi

# G4 look: the fixed --shots cameras (starting land, demo scene) and the mountain views + play camera
shots() { # shots <dir>
  rm -rf "$1" scripts/out/ab_*.png; mkdir -p "$1"
  run shots_fixed 600 --shots "$1"
  run shots_mtn 600 WP_NO_DEMO=1 --world "$MTN" --script scripts/gate_shots.wps
  # the Craft medium (round B2): its proof corner, third-person at walk height (ab_craft)
  run shots_craft 600 WP_MEDIUM=craft WP_NO_DEMO=1 --world maps/craft_corner --script scripts/gate_craft.wps
  mv scripts/out/ab_*.png "$1/" 2>/dev/null
}
if want 4; then
shots "$OUT/shots"
# a baseline shoots three times: the floor is the min over the pairs (inf = deterministic)
[ "$BASELINE" = 1 ] && cp "$OUT/shots_fixed.log" "$OUT/shots_fixed_a.log" && shots "$OUT/shots_b" && shots "$OUT/shots_c"
d=$(python tools/gate_stats.py look "$OUT" "$BASE" $BASELINE); r=$?
gate 4 look $r "${d%%; BADCAM*}"
# craft piece textures (texf step 0): a craft boot must shade pieces with C2's KTX2 sets; ANY PNG fallback fails
cf=$(grep -aoE "CRAFT PNG FALLBACK[^\"]*" "$OUT/shots_craft.log" 2>/dev/null | head -1 | cut -c1-200)
ct=$(grep -aoE "craft textures: (craft_textures.json )?KTX2 BC7/BC5[^\"]*" "$OUT/shots_craft.log" 2>/dev/null | tail -1 | cut -c1-200)
if [ -z "$cf" ] && [ -n "$ct" ]; then ctr=0; else ctr=1; fi
gate 4 craft-textures $ctr "${cf:-${ct:-no craft texture line in shots_craft.log}}"
# shots whose camera sanity failed (shots.rs SHOTCAM: in solid or water, all sky, wall in the face)
[[ $d == *BADCAM* ]] && say "BADCAM G4 look: ${d#*BADCAM }"
fi

# G5 smoke: boots the platform (the plain-start level), runs a script, exits 0, nothing new in logs/
if want 5; then
l0=$(ls logs 2>/dev/null | wc -l)
run smoke 300 --world maps/platform --script scripts/gate_smoke.wps
l1=$(ls logs 2>/dev/null | wc -l)
r=0; [ "$(rc_of smoke)" = 0 ] && grep -q 'smoke_ok' "$OUT/smoke.log" || r=1
# the agent API (r2b, src/serve.rs): --serve on the platform, the P0 calls through wpctl, quit, rc 0
WPCTL=$ROOT/target/release/wpctl.exe; SP=${GATE_SERVE_PORT:-47811}; CAP="$(cygpath -m "$OUT")/serve_cap.png"
rm -f "$CAP"; : > "$OUT/serve_calls.log"
( env WP_HIDDEN=1 timeout 300 "$EXE" --world maps/platform --serve $SP > "$OUT/serve.log" 2>&1; echo $? > "$OUT/serve.rc" ) &
spid=$!
sok=0
wc_() { echo "> $*" >> "$OUT/serve_calls.log"; "$WPCTL" --port $SP "$@" >> "$OUT/serve_calls.log" 2>&1 && sok=$((sok + 1)); }
wc_ --wait 120 engine.ping
wc_ engine.wait_ready '{"timeout_s":240}'
wc_ capture "{\"path\":\"$CAP\",\"w\":800,\"h\":450}"
[ -s "$CAP" ] && grep -q '"sky_pct":[0-9]' "$OUT/serve_calls.log" && grep -q '"nearclip_pct":[0-9]' "$OUT/serve_calls.log" && grep -q '"in_solid":' "$OUT/serve_calls.log" || sok=$((sok - 1))
wc_ scene.ground '{"x":100,"z":100}'
wc_ engine.quit
wait $spid
[ "$sok" = 5 ] && [ "$(rc_of serve)" = 0 ] || r=1
# the game boot (r3, src/game.rs): title > new_game > InGame > Escape > Paused > quit_title > Title >
# quit_desktop through wpctl, rc 0; times boot to settled title and New Game to settled play
GP=$((SP + 1)); gok=0; : > "$OUT/game_calls.log"
gc_() { echo "> $*" >> "$OUT/game_calls.log"; "$WPCTL" --port $GP "$@" >> "$OUT/game_calls.log" 2>&1 && gok=$((gok + 1)); }
gt0=$(date +%s.%N)
( env WP_HIDDEN=1 timeout 300 "$EXE" --game games/sample/game.json --serve $GP > "$OUT/game.log" 2>&1; echo $? > "$OUT/game.rc" ) &
gpid=$!
gc_ --wait 120 game.wait_state '{"state":"title","timeout_s":120}'
gt1=$(date +%s.%N)
gc_ game.menu '{"item":"new_game"}'
gc_ game.wait_state '{"state":"ingame","timeout_s":120}'
gt2=$(date +%s.%N)
gc_ script.run '{"ops":"press Escape\nwait 0.1\nrelease Escape\nwait 0.1"}'
gc_ game.wait_state '{"state":"paused","timeout_s":60}'
gc_ game.menu '{"item":"quit_title"}'
gc_ game.wait_state '{"state":"title","timeout_s":60}'
gc_ game.menu '{"item":"quit_desktop"}'
wait $gpid
gtimes=$(python -c "print('boot>title %.2f s, new_game>play %.2f s' % ($gt1-$gt0, $gt2-$gt1))")
[ "$gok" = 8 ] && [ "$(rc_of game)" = 0 ] || r=1
[ "$l1" -gt "$l0" ] && r=1
l1=$(ls logs 2>/dev/null | wc -l); [ "$l1" -gt "$l0" ] && r=1
gate 5 smoke $r "rc=$(rc_of smoke), ready $(python tools/gate_stats.py start "$OUT" smoke), serve $sok/5 calls ok rc=$(rc_of serve), game $gok/8 calls ok rc=$(rc_of game) ($gtimes), logs/ $l0 -> $l1 files"
fi

# G6 keeper (docs/KEEPER.md): the panic hook writes a crash report and the next launch notices it;
# an API fuzz on the platform editor (every call answered, no panic); a soak-lite on the mountain
# (random teleports in play): working set and private bytes must plateau, FAIL on growth over
# KEEPER_MAX_GROWTH % (3) after the warm-up
# Lead policy 2026-11-06: the soak runs on keeper rounds (tag k*) or with GATE_SOAK=1; lane gates run crash + fuzz only
# (gate time is serialised PC-wide). While the pre-existing mountain leak K1-L0 is open, a soak-only failure is a WARN
# unless KEEPER_SOAK_ENFORCE=1; the keeper flips the default to 1 in the round that fixes the leak.
# K4: the soak verdict is the spot return (same streamed set); it still FAILS on real growth (K4-L1), so it stays a WARN.
if want 6; then
checks="crash fuzz:150"
case "$TAG" in k*) soak=1 ;; *) soak=${GATE_SOAK:-0} ;; esac
# K4: the game boot players run (games/gym, real clock: p99, hitches, RAM/VRAM, respawn, reloads) joins the soak
[ "$soak" = 1 ] && checks="$checks soak:${KEEPER_SOAK_MIN:-5} game:${KEEPER_GAME_MIN:-3}"
KEEPER_SOAK_MIN=${KEEPER_SOAK_MIN:-5} bash tools/keeper_run.sh "$TAG/keeper" $checks > "$OUT/keeper_run.log" 2>&1; krc=$?
d=$(grep -h "keeper " "$OUT/keeper/keeper.txt" 2>/dev/null | sed -E 's/^(PASS|FAIL) keeper //' | cut -c1-230 | paste -sd ';' -)
nonsoak_fail=$(grep -h "^FAIL keeper" "$OUT/keeper/keeper.txt" 2>/dev/null | grep -vc "soak")
if [ "$krc" != 0 ] && [ "${KEEPER_SOAK_ENFORCE:-0}" != 1 ] && [ "$nonsoak_fail" = 0 ] && grep -q "^FAIL keeper.*soak" "$OUT/keeper/keeper.txt" 2>/dev/null; then
  say "WARN G6 keeper (soak not enforced: K4-L1, same-spot RAM growth, open): $d"
else
  gate 6 keeper $krc "${d:-no keeper output (see keeper_run.log)}"
fi
fi

# G7 render (R1; opt-in: --g7, WP_G7=1 or 7 in GATE_ONLY): the four RX0 scenes (scripts/rx_*.wps: start land
# + demo, mountain foot/overview, craft A01, craft B13) at 1080p and 4K (G7_4K=0: 1080p only), each run with the
# WP_GPU_DIAG csv (src/bench.rs: per-pass GPU ms, pipeline stats, draws, thread and stage ms), the WP_BENCH
# frame csv and a VRAM sampler (tools/track.ps1 -Vram); tools/rx_report.py compares every view with the G7
# baseline (GATE_G7_BASE, default g7base: record it with `tools/gate.sh g7base --g7 --baseline`). A crashed run
# is rerun once; clean-track check before and after (a failure on a loaded PC is NOISY, never a failure)
if { [ "$G7" = 1 ] && want 7; } || [[ ",${GATE_ONLY:-}," == *",7,"* ]]; then
G7B=${GATE_G7_BASE:-D:/WorldPlanner_bench/g7base_p1}
mkdir -p "$OUT/g7"; rm -f "$OUT"/g7/*
trk=$(track g7); tno=$?
rx() { # rx <run> <script> [VAR=val ...] [exe args ...]
  local n=$1 sc=$2 k vp; shift 2
  for k in 1 2; do
    rm -f "$OUT/g7/$n".*
    powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$ROOT/tools/track.ps1")" -Vram "$(cygpath -w "$OUT/g7/$n.vram")" -MaxSeconds 660 > /dev/null 2>&1 &
    vp=$!
    run "g7/$n" 600 "WP_WIN=$RES" WP_NOVSYNC=1 "WP_GPU_DIAG=$OUT/g7/$n.gpu.csv" "WP_BENCH=$OUT/g7/$n.csv" "$@" --script "$sc"
    wait $vp
    [ "$(rc_of "g7/$n")" = 0 ] && break
    echo "G7 $n rc=$(rc_of "g7/$n") (try $k)" >> "$OUT/track.txt"
  done
}
# PERF-1 wind tunnel: one discarded warm-up boot first (file cache, driver, clocks), then G7_RUNS (3) rounds of
# every scene, interleaved, as <scene>_r<k>; rx_report pools each view's frames over the rounds (p99, mean)
# and takes the median round for GPU passes and counters; each script settles 600-1200 frames before its
# first view (pipelines compiled, streaming done) and holds every view 1000 frames (3000 pooled)
for RES in 1920x1080 3840x2160; do
  r=${RES%%x*}; [ "$r" = 3840 ] && [ "${G7_4K:-1}" = 0 ] && continue
  run "g7warm_$r" 600 "WP_WIN=$RES" WP_NOVSYNC=1 --script scripts/rx_start.wps
  for k in $(seq 1 "${G7_RUNS:-3}"); do
    rx start_${r}_r$k scripts/rx_start.wps
    rx mtn_${r}_r$k scripts/rx_mtn.wps WP_NO_DEMO=1 --world "$MTN"
    rx a01_${r}_r$k scripts/rx_a01.wps WP_MEDIUM=craft WP_NO_DEMO=1 --world maps/craft_A01 --craft
    rx b13_${r}_r$k scripts/rx_b13.wps WP_MEDIUM=craft WP_NO_DEMO=1 --world maps/craft_B13 --craft
  done
done
post=$(TRACK_WAIT_MIN=0 track g7_post) || tno=1
d=$(python tools/rx_report.py g7 "$OUT/g7" "$G7B/g7" $BASELINE); r=$?
for f in "$OUT"/g7/*.rc; do [ "$(cat "$f")" != 0 ] && r=1 && d="$(basename "$f" .rc) rc=$(cat "$f"); $d"; done
verdict 7 render $r "$d" "$tno" "$trk" "$post"
G7RAN=" + G7"
fi

if [ "$BASELINE" = 1 ]; then say "SUMMARY $TAG: BASELINE recorded in $OUT"
elif [ $FAILS = 0 ]; then say "SUMMARY $TAG: PASS (${GATE_ONLY:-all 6} gates$G7RAN)"
else say "SUMMARY $TAG: FAIL ($FAILS gates failed of ${GATE_ONLY:-all 6}$G7RAN)"; fi
[ $FAILS = 0 ]
