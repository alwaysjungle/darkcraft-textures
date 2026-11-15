#!/usr/bin/env bash
# anat_live_probe.sh NAME [RIG]: KATA's anatomy on a hidden engine, driven with the Lisp words. A joint-mod
# that asks a forearm for a side bend is judged (the reply's :anat) and held; one that stays inside is left
# alone; skel, skel :joint, skel-fit and anat-check answer. Pictures of the arm with and without the hold.
# Run INSIDE the heavy lock (bash tools/heavy.sh bash tools/kata/probes/anat_live_probe.sh NAME).
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
NAME=${1:?name}
RIG=${2:-kata_m}
OUT=$(cygpath -m "${KATA_PROBE_OUT:-$ROOT/target/kata_probes}")/$NAME
EXE=$ROOT/target/release/worldplanner.exe
WPCTL=$ROOT/target/release/wpctl.exe
GOAL=$ROOT/engine/ea_goal/target/release/goal.exe
SP=47855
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
w anim.play '{"name":"hero","follow":{"dist":1.9,"height":1.4,"look":1.15,"side":0.0}}'
sleep 2
shot 00_idle
g "a head turn (inside)" '(get (joint-mod "hero" "fine" :role "head" :mode "rotate" :deg [0 25 0]) :anat)' 400
g "a forearm side bend (outside)" '(get (joint-mod "hero" "bad" :role "forearm.R" :mode "rotate" :deg [0 0 45]) :anat)' 700
sleep 1.2; shot 01_held
g "anat-check of the same" "(anat-check '(joint-mod \"hero\" \"bad2\" :role \"forearm.R\" :mode \"rotate\" :deg [0 0 45]))" 700
g "anat-check of a knee bent the wrong way" "(anat-check '(joint-mod \"hero\" \"knee\" :role \"shin.L\" :mode \"rotate\" :deg [-40 0 0]))" 700
g "anat-check of a fine one" "(anat-check '(joint-mod \"hero\" \"ok\" :role \"chest\" :mode \"rotate\" :deg [0 8 0]))" 400
g "the mods" '(map (lambda (m) (select-keys m [:id :role :deg])) (joint-mods "hero"))' 400
g "mods off" '(begin (joint-mod-off "hero" "bad") (joint-mod-off "hero" "fine"))' 200
sleep 1.0; shot 02_mods_off
g "skel" '(select-keys (skel "hero") [:stature_m :mass_kg :sex :links])' 300
g "skel :stature" '(skel "hero" :stature)' 100
g "skel :joint :r-elbow" '(skel "hero" :joint :r-elbow)' 400
g "skel :joint :l-knee" '(skel "hero" :joint :l-knee)' 400
g "skel-fit" '(select-keys (skel-fit "hero") [:score :notes])' 500
g "skel :stature 1.75 (not wired: says so)" '(skel "hero" :stature 1.75)' 400
w engine.quit
wait $spid
for f in "$ROOT"/assets/anims/*.beats.json; do
  b=$(basename "$f")
  grep -qx "$b" "$OUT/anims_before.txt" || rm -f "$f"
done
echo "ANAT LIVE PROBE $NAME done: engine rc=$(cat "$OUT/serve.rc" 2>/dev/null); $(grep -c '^rc=0' "$LOG") calls rc 0, $(grep -c '^rc=[1-9]' "$LOG") failed; pictures $(ls "$OUT"/*.png 2>/dev/null | wc -l)"
grep -i -E "panic|error" "$OUT/serve.log" | head -5
