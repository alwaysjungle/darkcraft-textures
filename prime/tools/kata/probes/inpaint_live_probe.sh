#!/usr/bin/env bash
# inpaint_live_probe.sh NAME [RIG]: KATA target inpainting on a hidden engine, driven with the Lisp words.
# One figure; a hand target with physics off, a second hand, release, the same with physics on, then the
# owner's own example (the right hand 1.2 m to the left). Pictures all the way.
# Run INSIDE the heavy lock (bash tools/heavy.sh bash tools/kata/probes/inpaint_live_probe.sh NAME).
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NAME=${1:?name}
RIG=${2:-kata_m}
OUT=$(cygpath -m "${KATA_PROBE_OUT:-$ROOT/target/kata_probes}")/$NAME
EXE=$ROOT/target/release/worldplanner.exe
WPCTL=$ROOT/target/release/wpctl.exe
GOAL=$ROOT/engine/ea_goal/target/release/goal.exe
SP=47852
Z=29.5
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
rm -rf "$OUT"; mkdir -p "$OUT"
cd "$ROOT" || exit 9
LOG="$OUT/calls.log"; : > "$LOG"
ls "$ROOT/assets/anims" > "$OUT/anims_before.txt"
( env WP_HIDDEN=1 WP_MUTE=1 timeout 600 "$EXE" --world maps/platform --serve $SP > "$OUT/serve.log" 2>&1; echo $? > "$OUT/serve.rc" ) &
spid=$!
w() { echo "=== wpctl $*" >> "$LOG"; MSYS_NO_PATHCONV=1 "$WPCTL" --port $SP "$@" >> "$LOG" 2>&1; echo "rc=$?" >> "$LOG"; }
g() { echo "=== goal $1" >> "$LOG"; MSYS_NO_PATHCONV=1 "$GOAL" --port $SP --no-session -e "$2" > "$OUT/last.txt" 2>&1; echo "rc=$?" >> "$LOG"; cat "$OUT/last.txt" >> "$LOG"; echo "$1: $(cut -c1-${3:-700} "$OUT/last.txt" | head -4)"; }
shot() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600,\"cam\":{\"pos\":[24.4,3.0,32.3],\"target\":[21.7,2.9,$Z]}}"; }
side() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600,\"cam\":{\"pos\":[25.3,2.9,$Z],\"target\":[21.5,2.9,$Z]}}"; }
w --wait 180 engine.ping
w engine.wait_ready '{"timeout_s":300}'
g "figure" "(figure \"hero\" :rig \"$RIG\" :at [21.5 2.0 $Z])"
sleep 2
g "right hand forward" '(inpaint-target "hero" :r-hand (pos -20 125 40) :frame-window 20)' 900
sleep 1.2
shot 01_rhand; side 01_rhand_side
g "targets" '(inpaint-targets "hero")' 600
g "left hand up" '(inpaint-target "hero" :l-hand (pos 30 160 25) :frame-window 30)' 500
sleep 1.5
shot 02_both; side 02_both_side
g "targets" '(map (lambda (t) (select-keys t [:id :state :error_cm])) (inpaint-targets "hero"))' 400
g "release all" '(inpaint-release "hero")' 300
sleep 1.5
shot 03_released
g "physics on" '(select-keys (physics "hero" :on) [:on :fallen])'
sleep 1.5
g "right hand forward, physics on" '(select-keys (inpaint-target "hero" :r-hand (pos -20 125 40) :frame-window 20) [:id :state :reach :note])' 500
sleep 3
shot 04_rhand_phys; side 04_rhand_phys_side
g "targets, physics on" '(map (lambda (t) (select-keys t [:id :state :error_cm])) (inpaint-targets "hero"))' 400
g "state, physics on" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg :support])' 600
g "release, physics off" '(begin (inpaint-release "hero") (select-keys (physics "hero" :off) [:on]))' 200
sleep 2
g "the owner's example" '(inpaint-target "hero" :r-hand (pos 120 80 40) :frame-window 15 :lead-bone :pelvis)' 900
sleep 0.5; shot 05_example_05s
sleep 1.5; shot 05_example_2s
sleep 2.5; shot 05_example_45s; side 05_example_45s_side
g "targets after the example" '(inpaint-targets "hero")' 700
w engine.quit
wait $spid
for f in "$ROOT"/assets/anims/*.beats.json; do
  b=$(basename "$f")
  grep -qx "$b" "$OUT/anims_before.txt" || rm -f "$f"
done
echo "INPAINT LIVE PROBE $NAME done: engine rc=$(cat "$OUT/serve.rc" 2>/dev/null); $(grep -c '^rc=0' "$LOG") calls rc 0, $(grep -c '^rc=[1-9]' "$LOG") failed; pictures $(ls "$OUT"/*.png 2>/dev/null | wc -l)"
grep -i -E "panic|error" "$OUT/serve.log" | head -5
