#!/usr/bin/env bash
# grad_live_probe.sh NAME [RIG]: KATA's backward physics on a hidden engine, driven with the Lisp words.
# A figure with physics on reaches forward; physics-grad gives the slopes toward two knees' and the arm's
# muscles; a muscle and a range are hot-patched with joint-mod; auto-tune runs three rounds with the built-in
# rule and with a rule written on the spot; the muscle table is listed. Nothing is saved to the rig's file.
# Run INSIDE the heavy lock (bash tools/heavy.sh bash tools/kata/probes/grad_live_probe.sh NAME).
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NAME=${1:?name}
RIG=${2:-kata_m}
OUT=$(cygpath -m "${KATA_PROBE_OUT:-$ROOT/target/kata_probes}")/$NAME
EXE=$ROOT/target/release/worldplanner.exe
WPCTL=$ROOT/target/release/wpctl.exe
GOAL=$ROOT/engine/ea_goal/target/release/goal.exe
SP=47856
export BEVY_ASSET_ROOT="$(cygpath -w "$ROOT")"
rm -rf "$OUT"; mkdir -p "$OUT"
cd "$ROOT" || exit 9
LOG="$OUT/calls.log"; : > "$LOG"
ls "$ROOT/assets/anims" > "$OUT/anims_before.txt"
ls "$ROOT/assets/muscles" > "$OUT/muscles_before.txt" 2>/dev/null
( env WP_HIDDEN=1 WP_MUTE=1 timeout 500 "$EXE" --world maps/platform --serve $SP > "$OUT/serve.log" 2>&1; echo $? > "$OUT/serve.rc" ) &
spid=$!
w() { echo "=== wpctl $*" >> "$LOG"; MSYS_NO_PATHCONV=1 "$WPCTL" --port $SP "$@" >> "$LOG" 2>&1; echo "rc=$?" >> "$LOG"; }
g() { echo "=== goal $1" >> "$LOG"; MSYS_NO_PATHCONV=1 "$GOAL" --port $SP --no-session -e "$2" > "$OUT/last.txt" 2>&1; echo "rc=$?" >> "$LOG"; cat "$OUT/last.txt" >> "$LOG"; echo "$1: $(cut -c1-${3:-600} "$OUT/last.txt" | head -4)"; }
shot() { w capture "{\"path\":\"$OUT/$1.png\",\"now\":true,\"w\":800,\"h\":600}"; }
w --wait 180 engine.ping
w engine.wait_ready '{"timeout_s":300}'
g "figure" "(figure \"hero\" :rig \"$RIG\" :at [18.0 2.0 24.0])"
w anim.play '{"name":"hero","follow":{"dist":0.4,"height":1.3,"look":1.0,"side":3.2}}'
sleep 1
g "physics on" '(select-keys (physics "hero" :on) [:on :fallen])' 200
g "reach" '(select-keys (inpaint-target "hero" :r-hand (pos -20 125 40) :frame-window 20) [:id :state])' 200
sleep 2.0
g "physics-grad, two knees and an arm" '(physics-grad "hero" :joints [:r-knee :l-knee :r-elbow] :wrt [:kp :kd] :frames 40)' 1200
g "the muscle before" '(filter (lambda (m) (= (get m :role) "shin.R")) (get (muscles "hero") :muscles))' 400
g "a muscle hot-patched" '(joint-mod "hero" "muscle.shin.R" :role "shin.R" :mode "muscle" :kp 431.0 :kd 36.2)' 500
g "a range too wide is held" '(get (joint-mod "hero" "limit.shin.R" :role "shin.R" :mode "limit" :range [-30 200]) :anat)' 500
g "state after the patches" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 200
g "auto-tune, built-in rule, 3 rounds" "(select-keys (auto-tune \"hero\" :joints [:r-elbow :r-shoulder] :wrt [:kp :kd] :rounds 3 :frames 40 :rule 'descend) [:before :after :rounds :forms])" 1500
g "a rule written on the spot" '(defgrad-rule careful (role param value slope) (* value (exp (* -0.1 (max -1 (min 1 (/ slope *grad-scale*)))))))' 300
g "auto-tune with it (new session: the rule is made again first)" "(begin (defgrad-rule careful (role param value slope) (* value (exp (* -0.1 (max -1 (min 1 (/ slope *grad-scale*))))))) (select-keys (auto-tune \"hero\" :joints [:r-elbow] :wrt [:kp] :rounds 2 :frames 40 :rule 'careful) [:before :after :rounds :forms]))" 1200
g "state after tuning" '(select-keys (physics-state "hero") [:fallen :assist_pct :track_deg])' 200
shot 01_after_tuning
g "a rig-wide muscle (every figure of the rig)" "(joint-mod \"$RIG\" \"muscle.forearm.L\" :role \"forearm.L\" :mode \"muscle\" :kp 150.0)" 500
g "physics-grad with physics off says so" '(begin (physics "hero" :off) (physics-grad "hero" :frames 20))' 400
w engine.quit
wait $spid
for f in "$ROOT"/assets/anims/*.beats.json; do
  b=$(basename "$f")
  grep -qx "$b" "$OUT/anims_before.txt" || rm -f "$f"
done
echo "muscle files now: $(ls "$ROOT/assets/muscles" 2>/dev/null | tr '\n' ' ')(before: $(cat "$OUT/muscles_before.txt" 2>/dev/null | tr '\n' ' '))"
echo "GRAD LIVE PROBE $NAME done: engine rc=$(cat "$OUT/serve.rc" 2>/dev/null); $(grep -c '^rc=0' "$LOG") calls rc 0, $(grep -c '^rc=[1-9]' "$LOG") failed; pictures $(ls "$OUT"/*.png 2>/dev/null | wc -l)"
grep -i -E "panic|error" "$OUT/serve.log" | head -5
