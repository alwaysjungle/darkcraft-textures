#!/bin/bash
# C2b: release build, the rigid + craft2 unit tests, the --craft-rigid-proof export (glb, tris per LOD, CPU studio
# shots), C1's craft.sheet close-ups beside A01 / B13, then the gate. Run under tools/heavy.sh.
cd D:/WorldPlanner_craft2 || exit 2
B=D:/WorldPlanner_bench/craft2
P=$B/rigid
mkdir -p "$P"
echo "RIGID build $(date +%H:%M)"
cargo build --release > "$P/build.log" 2>&1 || { grep -E "^error" -A8 "$P/build.log" | head -80; echo "BUILD FAIL"; exit 3; }
echo "warnings: $(grep -c '^warning' "$P/build.log")"
cargo test --release --bin worldplanner -- craft_rigid craft2 --test-threads 2 > "$P/test.log" 2>&1
echo "TEST rc=$?"
grep -E "^test |test result|panicked" "$P/test.log" | head -20
./target/release/worldplanner.exe --craft-rigid-proof "$P" > "$P/proof.log" 2>&1
echo "PROOF rc=$?"
tail -12 "$P/proof.log"
if [ "${SKIP_SHEET:-0}" != 1 ]; then
  python tools/craft_tex2/rigid_sheet.py "$P/sheets" > "$P/sheet.log" 2>&1
  echo "SHEET rc=$?"
  tail -8 "$P/sheet.log"
fi
if [ "${SKIP_GATE:-0}" != 1 ]; then
  bash tools/gate.sh ${GATE_TAG:-craft2c} > "$B/gate_${GATE_TAG:-craft2c}.log" 2>&1
  echo "GATE rc=$?"
  grep -E "PASS|FAIL|WARN" "$B/gate_${GATE_TAG:-craft2c}.log" | tail -12
fi
echo "RIGID done $(date +%H:%M)"
