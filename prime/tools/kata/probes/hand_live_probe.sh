#!/usr/bin/env bash
# hand_live_probe.sh NAME [RIG]: KATA's hands on a hidden engine, driven with the Lisp words. A prop is put in
# the figure's left hand, the hand is raised, closes on it (the owner's example line), lets go; both hands make
# a fist; the right hand points; a rail is stood in the world. Pictures from close by all the way.
# Run INSIDE the heavy lock (bash tools/heavy.sh bash tools/kata/probes/hand_live_probe.sh NAME).
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NAME=${1:?name}
RIG=${2:-kata_m}
OUT=$(cygpath -m "${KATA_PROBE_OUT:-$ROOT/target/kata_probes}")/$NAME
EXE=$ROOT/target/release/worldplanner.exe
WPCTL=$ROOT/target/release/wpctl.exe
GOAL=$ROOT/engine/ea_goal/target/release/goal.exe
SP=47854
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
rm -rf "$OUT"; mkdir -p "$OUT"
cd "$ROOT" || exit 9
LOG="$OUT/calls.log"; : > "$LOG"
ls "$ROOT/assets/anims" > "$OUT/anims_before.txt"
( env WP_HIDDEN=1 WP_MUTE=1 timeout 400 "$EXE" --world maps/platform --serve $SP > "$OUT/serve.log" 2>&1; echo $? > "$OUT/serve.rc" ) &
spid=$!
w() { echo "=== wpctl $*" >> "$LOG"; MSYS_NO_PATHCONV=1 "$WPCTL" --port $SP "$@" >> "$LOG" 2>&1; echo "rc=$?" >> "$LOG"; }
g() { echo "=== goal $1" >> "$LOG"; MSYS_NO_PATHCONV=1 "$GOAL" --port $SP --no-session -e "$2" > "$OUT/last.txt" 2>&1; echo "rc=$?" >> "$LOG"; cat "$OUT/last.txt" >> "$LOG"; echo "$1: $(cut -c1-${3:-600} "$OUT/last.txt" | head -4)"; }
shot() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600}"; }
cam() { w anim.play "{\"name\":\"hero\",\"follow\":{\"dist\":$1,\"height\":$2,\"look\":$3,\"side\":$4}}"; sleep 0.8; }
w --wait 180 engine.ping
w engine.wait_ready '{"timeout_s":300}'
g "figure" "(figure \"hero\" :rig \"$RIG\" :at [18.0 2.0 24.0])"
cam 0.35 1.25 1.2 0.95
sleep 1.5
g "defprop in the left hand" '(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in (bone-of "hero" :l-hand) :mass 1.2)' 300
g "raise the left hand" '(select-keys (inpaint-target "hero" :l-hand (pos 25 120 35) :frame-window 20) [:id :state :note])' 300
sleep 1.5; shot 01_prop_in_open_hand
g "hand-state before" '(hand-state "hero" :left)' 500
g "the owner's line" '(hand-intent "hero" :left :grip-surface "prop-sword" :tension 0.85 :cascade-lag 3)' 700
sleep 0.15; shot 02_closing
sleep 1.5; shot 03_holding
g "hand-state holding" '(hand-state "hero" :left)' 700
cam 0.35 1.25 1.2 -0.95
shot 04_holding_other_side
cam 0.9 1.45 1.2 0.05
shot 05_holding_from_the_front
g "release" '(select-keys (hand-intent "hero" :left :release #t) [:state :intent])' 300
sleep 1.5; shot 06_released
g "hand-state released" '(select-keys (hand-state "hero" :left) [:state :intent :contacts])' 300
g "both fists" "(hand-intent \"hero\" :both :form 'fist :tension 0.6)" 500
sleep 1.2; shot 07_fists_from_the_front
g "right hand points" "(select-keys (hand-intent \"hero\" :right :form 'point) [:state :intent])" 300
cam 0.35 1.05 0.95 -0.95
sleep 0.6; shot 08_right_points
g "a rail in the world" '(defprop rail (cylinder :r 0.02 :len 1.2) :at (world 18.0 3.1 24.6) :along [1 0 0])' 300
cam 1.6 1.5 1.1 0.3
shot 09_rail
g "props" '(props)' 700
g "left grips the rail (not wired: says so)" '(get (hand-intent "hero" :left :grip-surface "rail") :note)' 400
g "rail off" '(props :off "rail")' 300
g "props after" '(map (lambda (p) (get p :id)) (props))' 200
g "a prop that is not there" '(hand-intent "hero" :left :grip-surface "no-such-prop")' 400
w engine.quit
wait $spid
for f in "$ROOT"/assets/anims/*.beats.json; do
  b=$(basename "$f")
  grep -qx "$b" "$OUT/anims_before.txt" || rm -f "$f"
done
echo "HAND LIVE PROBE $NAME done: engine rc=$(cat "$OUT/serve.rc" 2>/dev/null); $(grep -c '^rc=0' "$LOG") calls rc 0, $(grep -c '^rc=[1-9]' "$LOG") failed; pictures $(ls "$OUT"/*.png 2>/dev/null | wc -l)"
grep -i -E "panic|error" "$OUT/serve.log" | head -5
