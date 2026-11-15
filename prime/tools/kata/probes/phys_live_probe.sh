#!/usr/bin/env bash
# phys_live_probe.sh NAME [RIG]: KATA physics on a hidden engine, driven with the Lisp words.
# Builds the listener (goal.exe) first so it has the KATA words, starts the engine hidden, puts one figure
# in the world, switches physics on, shoves it lightly and hard, resets it, weakens its muscles, and takes
# pictures all the way. Run INSIDE the heavy lock (bash tools/heavy.sh bash tools/kata/probes/phys_live_probe.sh NAME).
# Every Lisp line names the figure: each goal.exe call is a new Lisp session, so "the current figure" is not kept.
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NAME=${1:?name}
RIG=${2:-kata_m}
OUT=$(cygpath -m "${KATA_PROBE_OUT:-$ROOT/target/kata_probes}")/$NAME
EXE=$ROOT/target/release/worldplanner.exe
WPCTL=$ROOT/target/release/wpctl.exe
GOAL=$ROOT/engine/ea_goal/target/release/goal.exe
SP=47851
Z=29.5
export PATH="$HOME/.cargo/bin:$PATH"
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
rm -rf "$OUT"; mkdir -p "$OUT"
( cd "$ROOT/engine/ea_goal" && cargo build --release > "$OUT/goal_build.log" 2>&1; echo "LISTENER build rc=$?: $(grep -c '^error' "$OUT/goal_build.log") errors" )
cd "$ROOT" || exit 9
LOG="$OUT/calls.log"; : > "$LOG"
ls "$ROOT/assets/anims" > "$OUT/anims_before.txt"
( env WP_HIDDEN=1 WP_MUTE=1 timeout 600 "$EXE" --world maps/platform --serve $SP > "$OUT/serve.log" 2>&1; echo $? > "$OUT/serve.rc" ) &
spid=$!
w() { echo "=== wpctl $*" >> "$LOG"; MSYS_NO_PATHCONV=1 "$WPCTL" --port $SP "$@" >> "$LOG" 2>&1; echo "rc=$?" >> "$LOG"; }
g() { echo "=== goal $1" >> "$LOG"; MSYS_NO_PATHCONV=1 "$GOAL" --port $SP --no-session -e "$2" > "$OUT/last.txt" 2>&1; echo "rc=$?" >> "$LOG"; cat "$OUT/last.txt" >> "$LOG"; echo "$1: $(cut -c1-${3:-900} "$OUT/last.txt" | head -4)"; }
shot() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600,\"cam\":{\"pos\":[24.4,3.0,31.6],\"target\":[21.5,2.8,$Z]}}"; }
side() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600,\"cam\":{\"pos\":[25.3,2.8,$Z],\"target\":[21.5,2.8,$Z]}}"; }
w --wait 180 engine.ping
w engine.wait_ready '{"timeout_s":300}'
g "figure" "(figure \"hero\" :rig \"$RIG\" :at [21.5 2.0 $Z])"
sleep 2.5
shot 01_clip; side 01_clip_side
g "physics on" '(physics "hero" :on)' 1400
sleep 3
g "state standing" '(physics-state "hero")' 1400
shot 02_stand; side 02_stand_side
g "no helper" '(select-keys (physics "hero" :assist 0) [:fallen :settings])' 500
sleep 4
g "state standing, no helper" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg :support :com])' 700
side 02_nohelper_side
g "helper back" '(select-keys (physics "hero" :assist 0.15) [:fallen])' 300
g "light shove" '(push "hero" :chest [0 0 -25])'
sleep 0.4; side 03_light_04s
sleep 0.8; side 03_light_12s
sleep 2; g "state after the light shove" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg :support])' 700
g "hard shove" '(push "hero" :chest [0 0 -200])'
sleep 0.5; side 04_hard_05s
sleep 1.0; side 04_hard_15s
sleep 2; side 04_hard_35s; shot 04_hard_35s_front
g "state after the hard shove" '(select-keys (physics-state "hero") [:fallen :assist_pct :com :support])' 700
g "reset" '(select-keys (physics-reset "hero") [:fallen :on])'
sleep 2; shot 05_reset
g "weak muscles" '(select-keys (physics "hero" :strength 0.05 :assist 0) [:fallen :settings])' 500
sleep 3; side 06_weak_side; shot 06_weak
g "state weak" '(select-keys (physics-state "hero") [:fallen :com :torque])' 900
g "physics off" '(select-keys (physics "hero" :off) [:on])'
sleep 1.5; shot 07_off
w engine.quit
wait $spid
for f in "$ROOT"/assets/anims/*.beats.json; do
  b=$(basename "$f")
  grep -qx "$b" "$OUT/anims_before.txt" || rm -f "$f"
done
echo "PHYS LIVE PROBE $NAME done: engine rc=$(cat "$OUT/serve.rc" 2>/dev/null); $(grep -c '^rc=0' "$LOG") calls rc 0, $(grep -c '^rc=[1-9]' "$LOG") failed; pictures $(ls "$OUT"/*.png 2>/dev/null | wc -l)"
grep -i -E "panic|error" "$OUT/serve.log" | head -5
