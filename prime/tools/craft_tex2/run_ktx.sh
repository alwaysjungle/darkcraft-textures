#!/bin/bash
# PNG masters -> KTX2 (BC7/BC5, full mips), merge-only registry update (just the sets this bench encoded), VRAM + PSNR.
# usage: bash tools/craft_tex2/run_ktx.sh [WORKTREE] [BENCH]   (run it under tools/heavy.sh)
#   WORKTREE: the worktree whose assets_src masters and registry are used (default: the one holding this script);
#   BENCH: where ktx_summary.json, logs and proofs go (default D:/WorldPlanner_bench/craft2; one per family).
# KTX_ARGS="--only a,b --decode a,b" limits the sets; KTX_PROOF=a,b renders their before/after sheets.
export PATH="$HOME/.cargo/bin:$PATH"
W=${1:-$(cd "$(dirname "$0")/../.." && pwd -W)}
B=${2:-D:/WorldPlanner_bench/craft2}
cd "$W" || exit 2
mkdir -p "$B"
echo "KTX start $(date +%H:%M) worktree $W bench $B"
(cd tools/craft_tex2/ktxenc && cargo build --release > "$B/ktxenc_build.log" 2>&1) || { tail -30 "$B/ktxenc_build.log"; echo "KTXENC BUILD FAIL"; exit 3; }
tools/craft_tex2/ktxenc/target/release/ktxenc.exe "$W" "$B" ${KTX_ARGS:-} || { echo "KTXENC FAIL"; exit 4; }
python tools/craft_tex2/ktx_reg.py --bench "$B" ${KTX_PROOF:+--proof $KTX_PROOF} || { echo "KTXREG FAIL"; exit 5; }
du -sh assets/textures/craft2 assets_src/textures/craft2
echo "KTX done $(date +%H:%M)"
