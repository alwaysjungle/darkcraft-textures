#!/usr/bin/env bash
# walk_live_probe.sh NAME [RIG]: KATA phase steering on a hidden engine, driven with the Lisp words.
# One figure walks, changes style, turns, runs, stands, takes a style made on the spot, stops being steered,
# and then walks with its physics body on. The camera follows the figure's root. Pictures all the way.
# Run INSIDE the heavy lock (bash tools/heavy.sh bash tools/kata/probes/walk_live_probe.sh NAME).
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NAME=${1:?name}
RIG=${2:-kata_m}
OUT=$(cygpath -m "${KATA_PROBE_OUT:-$ROOT/target/kata_probes}")/$NAME
EXE=$ROOT/target/release/worldplanner.exe
WPCTL=$ROOT/target/release/wpctl.exe
GOAL=$ROOT/engine/ea_goal/target/release/goal.exe
SP=47853
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
rm -rf "$OUT"; mkdir -p "$OUT"
cd "$ROOT" || exit 9
LOG="$OUT/calls.log"; : > "$LOG"
ls "$ROOT/assets/anims" > "$OUT/anims_before.txt"
( env WP_HIDDEN=1 WP_MUTE=1 timeout 600 "$EXE" --world maps/platform --serve $SP > "$OUT/serve.log" 2>&1; echo $? > "$OUT/serve.rc" ) &
spid=$!
w() { echo "=== wpctl $*" >> "$LOG"; MSYS_NO_PATHCONV=1 "$WPCTL" --port $SP "$@" >> "$LOG" 2>&1; echo "rc=$?" >> "$LOG"; }
g() { echo "=== goal $1" >> "$LOG"; MSYS_NO_PATHCONV=1 "$GOAL" --port $SP --no-session -e "$2" > "$OUT/last.txt" 2>&1; echo "rc=$?" >> "$LOG"; cat "$OUT/last.txt" >> "$LOG"; echo "$1: $(cut -c1-${3:-600} "$OUT/last.txt" | head -4)"; }
shot() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600}"; }
w --wait 180 engine.ping
w engine.wait_ready '{"timeout_s":300}'
g "figure" "(figure \"hero\" :rig \"$RIG\" :at [18.0 2.0 24.0])"
w anim.play '{"name":"hero","follow":{"dist":0.4,"height":1.3,"look":1.0,"side":4.2}}'
sleep 2
shot 00_idle
g "walk" '(steer-phase "hero" :pace 0.5)' 900
sleep 1.6; shot 01_walk_a
sleep 0.3; shot 01_walk_b
sleep 0.3; shot 01_walk_c
g "state" '(select-keys (phase-state "hero") [:on :phase :pace :speed_mps :cadence_hz :stride_m :heading_deg :brain :feet :at])' 500
g "exhausted" "(select-keys (steer-phase \"hero\" :pace 0.5 :style-vector 'exhausted) [:style :speed_mps :cadence_hz])" 300
sleep 2.2; shot 02_exhausted
g "proud, turning" "(select-keys (steer-phase \"hero\" :pace 0.5 :style-vector 'proud :turn-arc 45.0) [:style :turn_dps])" 300
sleep 2.0; shot 03_proud_turn
g "run" "(select-keys (steer-phase \"hero\" :pace 1.0 :style-vector 'neutral :turn-arc 0) [:speed_mps :cadence_hz :stride_m])" 300
sleep 1.6; shot 04_run_a
sleep 0.2; shot 04_run_b
g "stand" '(select-keys (steer-phase "hero" :pace 0) [:speed_mps :on])' 200
sleep 2.5; shot 05_stand
g "styles" '(map (lambda (s) (get s :name)) (get (styles :gait) :styles))' 400
g "defstyle" '(defstyle weary :slump 0.7 :cadence -0.25 :lift -0.5 :sway 0.4 :arms -0.6 :droop 0.6)' 300
g "weary" "(select-keys (steer-phase \"hero\" :pace 0.4 :style-vector 'weary) [:style :speed_mps])" 300
sleep 2.4; shot 06_weary
g "steering off" '(steer-phase "hero" :off #t)' 300
sleep 1.5; shot 07_off
g "physics on, then walk" '(begin (physics "hero" :on) (select-keys (steer-phase "hero" :pace 0.45) [:on :speed_mps :now]))' 300
sleep 2.5; shot 08_phys_walk_a
sleep 0.3; shot 08_phys_walk_b
sleep 2.0; shot 08_phys_walk_c
g "state with physics" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 300
g "walking state with physics" '(select-keys (phase-state "hero") [:speed_mps :now :at :feet])' 300
g "turn under physics" '(select-keys (steer-phase "hero" :turn-arc 40.0) [:turn_dps :speed_mps])' 300
sleep 3.0; shot 09_phys_turn
g "state after the turn" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 300
g "stop under physics" '(select-keys (steer-phase "hero" :pace 0) [:speed_mps :now])' 300
sleep 3.0; shot 10_phys_stopped
g "state stopped" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 300
g "heading when stopped" '(get (phase-state "hero") :heading_deg)' 100
g "a light shove from the front, standing after the walk" '(push "hero" :chest [0 0 -25])' 200
sleep 2.5; shot 10b_phys_shoved
g "state after the shove" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 300
g "a light shove from behind" '(push "hero" :chest [0 0 25])' 200
sleep 2.5
g "state after the second shove" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 300
g "a brisk walk under physics is warned about" '(get (steer-phase "hero" :pace 0.7) :note)' 300
sleep 4.0; shot 11_phys_brisk
g "state brisk" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 300
w engine.quit
wait $spid
for f in "$ROOT"/assets/anims/*.beats.json; do
  b=$(basename "$f")
  grep -qx "$b" "$OUT/anims_before.txt" || rm -f "$f"
done
echo "WALK LIVE PROBE $NAME done: engine rc=$(cat "$OUT/serve.rc" 2>/dev/null); $(grep -c '^rc=0' "$LOG") calls rc 0, $(grep -c '^rc=[1-9]' "$LOG") failed; pictures $(ls "$OUT"/*.png 2>/dev/null | wc -l)"
grep -i -E "panic|error" "$OUT/serve.log" | head -5
