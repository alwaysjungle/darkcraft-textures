#!/bin/bash
# C2b: re-make the weak sets (cork, papier-mache, denim, cartridge, newsprint, tissue): smoke at 1/4 scale, the full
# bake, KTX2 + before/after compression sheets, and old-vs-new ball rows in D:/WorldPlanner_bench/craft2/c2b_weak/.
# Run under tools/heavy.sh.
cd D:/WorldPlanner_craft2 || exit 2
B=D:/WorldPlanner_bench/craft2
W=${WEAK:-cork,papier_mache,denim,paper_cartridge,paper_newsprint,paper_tissue}
mkdir -p "$B/c2b_old" "$B/c2b_weak"
for s in ${W//,/ }; do [ -f "$B/c2b_old/_row_$s.png" ] || cp "$B/balls/_row_$s.png" "$B/c2b_old/" 2>/dev/null; done
echo "WEAK smoke $(date +%H:%M)"
python tools/craft_tex2/build.py --only "$W" --scale 0.25 --jobs 2 --out "$B/smoke_c2b" > "$B/weak_smoke.log" 2>&1 || { tail -30 "$B/weak_smoke.log"; echo "SMOKE FAIL"; exit 3; }
echo "WEAK bake $(date +%H:%M)"
python tools/craft_tex2/build.py --only "$W" --jobs 2 || { echo "BAKE FAIL"; exit 4; }
KTX_ARGS="--only $W --decode $W" KTX_PROOF=$W bash tools/craft_tex2/run_ktx.sh || exit 5
python tools/craft_tex2/weak_sheet.py "$W"
echo "WEAK done $(date +%H:%M)"
