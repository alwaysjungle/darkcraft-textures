#!/bin/bash
# B1 audio serve test: boots the platform with --serve (WP_MUTE=1: sinks play at master 0, so the PC
# stays quiet), plays 5 sounds (2D, spatial, footstep from the voxel under a ground point, ui) plus
# music and a ducking stinger, reads audio.stats, checks an unknown id is harmless, quits rc 0.
# tools/audio_serve_test.sh [out_dir]   prints AUDIO_TEST PASS/FAIL last
ROOT=$(cd "$(dirname "$0")/.." && pwd); OUT=${1:-D:/WorldPlanner_bench/b1}; SP=${AUDIO_TEST_PORT:-47821}
EXE=$ROOT/target/release/worldplanner.exe; WPCTL=$ROOT/target/release/wpctl.exe
cd "$ROOT"; mkdir -p "$OUT"; L=$OUT/audio_calls.log; : > "$L"
( env WP_HIDDEN=1 WP_MUTE=1 timeout 300 "$EXE" --world maps/platform --serve $SP > "$OUT/audio_serve.log" 2>&1; echo $? > "$OUT/audio_serve.rc" ) &
c() { echo "> $*" >> "$L"; "$WPCTL" --port $SP "$@" >> "$L" 2>&1; echo >> "$L"; }
c --wait 120 engine.ping
c engine.wait_ready '{"timeout_s":240}'
pp=$("$WPCTL" --port $SP player.state 2>/dev/null | grep -o '"pos":\[[^]]*\]' | head -1 | cut -d: -f2)
c audio.play '{"id":"coin"}'
c audio.play '{"id":"jump_1"}'
c audio.play '{"id":"enemy_stomp","pos":[24,2,20]}'
c audio.footstep "{\"pos\":${pp:-[20,2,20]}}"
c audio.play '{"id":"menu_confirm"}'
c audio.music '{"id":"course","fade_s":0.5}'
c audio.stats
sleep 2
c audio.play '{"id":"sun_fanfare"}'
c audio.volume '{"bus":"music","value":0.5}'
c audio.play '{"id":"no_such_id"}'
sleep 1
c audio.stats
c engine.quit
wait
rc=$(cat "$OUT/audio_serve.rc" 2>/dev/null || echo 99)
python - "$L" "$rc" <<'PY'
import json, sys
st = [json.loads(l)["result"] for l in open(sys.argv[1]) if '"voices"' in l]
a, b = st[0], st[-1]
ok = sys.argv[2] == "0" and a["played"] + a["culled"] == 5 and a["played"] >= 4 and a["sounding"] >= 4 and b["music"]["current"] == "course" and b["music"]["duck"] < 0.5 and "no sfx id no_such_id" in b["warned"]
print(f"AUDIO_TEST {'PASS' if ok else 'FAIL'} rc={sys.argv[2]} first stats: played {a['played']} culled {a['culled']} voices {a['voices']} sounding {a['sounding']} by_bus " + json.dumps({k: v['voices'] for k, v in a['by_bus'].items()}) + f"; after stinger: duck {b['music']['duck']} tracks {[t['id'] for t in b['music']['tracks']]} warned {b['warned']}")
PY
