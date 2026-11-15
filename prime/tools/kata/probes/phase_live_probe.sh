#!/usr/bin/env bash
# phase_live_probe.sh NAME [RIG]: KATA's phase network on a hidden engine, driven with the Lisp words. A
# figure walks on the gait model, then on the phase network (:brain 'net): the same walk, in styles, with a
# turn, a run, a stand; back to the model. Pictures of both brains at the same moments of the walk.
# Run INSIDE the heavy lock (bash tools/heavy.sh bash tools/kata/probes/phase_live_probe.sh NAME).
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NAME=${1:?name}
RIG=${2:-kata_m}
OUT=$(cygpath -m "${KATA_PROBE_OUT:-$ROOT/target/kata_probes}")/$NAME
EXE=$ROOT/target/release/worldplanner.exe
WPCTL=$ROOT/target/release/wpctl.exe
GOAL=$ROOT/engine/ea_goal/target/release/goal.exe
SP=47857
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
rm -rf "$OUT"; mkdir -p "$OUT"
cd "$ROOT" || exit 9
LOG="$OUT/calls.log"; : > "$LOG"
ls "$ROOT/assets/anims" > "$OUT/anims_before.txt"
( env WP_HIDDEN=1 WP_MUTE=1 timeout 300 "$EXE" --world maps/platform --serve $SP > "$OUT/serve.log" 2>&1; echo $? > "$OUT/serve.rc" ) &
spid=$!
w() { echo "=== wpctl $*" >> "$LOG"; MSYS_NO_PATHCONV=1 "$WPCTL" --port $SP "$@" >> "$LOG" 2>&1; echo "rc=$?" >> "$LOG"; }
g() { echo "=== goal $1" >> "$LOG"; MSYS_NO_PATHCONV=1 "$GOAL" --port $SP --no-session -e "$2" > "$OUT/last.txt" 2>&1; echo "rc=$?" >> "$LOG"; cat "$OUT/last.txt" >> "$LOG"; echo "$1: $(cut -c1-${3:-600} "$OUT/last.txt" | head -4)"; }
shot() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600}"; }
w --wait 180 engine.ping
w engine.wait_ready '{"timeout_s":300}'
g "figure" "(figure \"hero\" :rig \"$RIG\" :at [18.0 2.0 24.0])"
w anim.play '{"name":"hero","follow":{"dist":0.4,"height":1.3,"look":1.0,"side":4.2}}'
sleep 1.5
g "walk on the model" '(select-keys (steer-phase "hero" :pace 0.5) [:on :brain :speed_mps])' 300
sleep 2.5; shot 01_model_walk
g "the network takes over" "(select-keys (steer-phase \"hero\" :brain 'net) [:brain :speed_mps :note])" 400
sleep 2.0; shot 02_net_walk_a
sleep 0.25; shot 02_net_walk_b
g "state" '(select-keys (phase-state "hero") [:brain :phase :now :feet])' 400
g "exhausted, on the network" "(select-keys (steer-phase \"hero\" :style-vector 'exhausted) [:brain :style])" 300
sleep 2.2; shot 03_net_exhausted
g "proud, turning" "(select-keys (steer-phase \"hero\" :style-vector 'proud :turn-arc 45.0) [:brain :turn_dps])" 300
sleep 2.0; shot 04_net_proud_turn
g "run" "(select-keys (steer-phase \"hero\" :pace 1.0 :style-vector 'neutral :turn-arc 0) [:brain :speed_mps])" 300
sleep 2.2; shot 05_net_run_a
sleep 0.15; shot 05_net_run_b
g "stand" '(select-keys (steer-phase "hero" :pace 0) [:brain :speed_mps])' 200
sleep 3.0; shot 06_net_stand
g "walk again, still the network" '(select-keys (steer-phase "hero" :pace 0.45) [:brain :speed_mps])' 200
sleep 2.5; shot 07_net_walk_from_stand
g "the clock on manual" '(anim-clock :manual #t)' 200
sleep 0.4
g "where it is" '(get (phase-state "hero") :at)' 100
sleep 1.0
g "a second later with no step given (the same place)" '(get (phase-state "hero") :at)' 100
g "thirty steps of 1/30 s (one second of walking)" '(let ((i 0)) (while (< i 30) (anim-step 1/30) (set! i (+ i 1))) (get (phase-state "hero") :at))' 200
g "the clock back on real time" '(anim-clock :manual #f)' 200
g "back to the model" "(select-keys (steer-phase \"hero\" :brain 'model) [:brain])" 200
sleep 1.0; shot 08_model_again
g "a brain that is not one" "(steer-phase \"hero\" :brain 'magic)" 400
g "steering off" '(steer-phase "hero" :off #t)' 200
w engine.quit
wait $spid
for f in "$ROOT"/assets/anims/*.beats.json; do
  b=$(basename "$f")
  grep -qx "$b" "$OUT/anims_before.txt" || rm -f "$f"
done
echo "PHASE LIVE PROBE $NAME done: engine rc=$(cat "$OUT/serve.rc" 2>/dev/null); $(grep -c '^rc=0' "$LOG") calls rc 0, $(grep -c '^rc=[1-9]' "$LOG") failed; pictures $(ls "$OUT"/*.png 2>/dev/null | wc -l)"
grep -i -E "panic|error" "$OUT/serve.log" | head -5
