#!/bin/bash
# I3: import one GPT (Craft Atelier) texture batch with ONE command. Heavy (4K decode, BC7): run it under tools/heavy.sh:
#   bash D:/WorldPlanner/tools/heavy.sh bash tools/craft_tex2/atelier/import.sh <zip or dir> [options] > <log> 2>&1
# options: --only a,b (batch ids) | --existing (only ids the registry has: a re-import) | --hero a,b (keep 4096)
#          --alpha-src (existing opaque sets that ship an opacity map become cutout) | --bench DIR | --no-ktx
# 1. safe unzip (data only: png jpg json txt; never scripts or .blend) into <bench>/src   (safe_unzip.py)
# 2. masters + merge-only registry rows (+ <id>_detail 1K rows, strips, per-set masks) + OLD/NEW cells (import_atelier.py)
# 3. KTX2: ktxenc BC7 slow + BC5, full mips, ORM.B = normal variance for non-metal sets; merge-only rows (run_ktx.sh)
# 4. review sheets (OLD | NEW | NEW drape | TARGET at 0.3/1/5 m + the measure_gap numbers) and summary.txt (review.py)
# Prints IMPORT_DONE last; every log is in <bench> (default D:/WorldPlanner_bench/integ3/import/<zip or dir name>).
export PATH="$HOME/.cargo/bin:$PATH"
W=$(cd "$(dirname "$0")/../../.." && pwd -W)
IN=$1
shift
[ -e "$IN" ] || { echo "IMPORT FAIL no input: $IN"; exit 2; }
ONLY= ; HERO= ; FLAGS= ; BENCH= ; KTX=1
while [ $# -gt 0 ]; do
  case $1 in
    --only) ONLY=$2; shift 2 ;;
    --hero) HERO=$2; shift 2 ;;
    --existing|--alpha-src) FLAGS="$FLAGS $1"; shift ;;
    --bench) BENCH=$2; shift 2 ;;
    --no-ktx) KTX=0; shift ;;
    *) echo "IMPORT FAIL unknown option $1"; exit 2 ;;
  esac
done
NAME=$(basename "$IN"); NAME=${NAME%.zip}
B=${BENCH:-D:/WorldPlanner_bench/integ3/import/$NAME}
mkdir -p "$B"
T="$W/tools/craft_tex2/atelier"
echo "IMPORT start $(date +%H:%M) $IN -> worktree $W, bench $B"
if [ -f "$IN" ]; then
  python -E -P "$T/safe_unzip.py" "$IN" "$B/src" || { echo "IMPORT FAIL unzip"; exit 3; }
  SRC="$B/src"
else
  SRC="$IN"
fi
python -E -P "$T/import_atelier.py" "$SRC" "$W" "$B" ${ONLY:+--only $ONLY} ${HERO:+--hero $HERO} $FLAGS > "$B/prep.log" 2>&1 \
  || { tail -20 "$B/prep.log"; echo "IMPORT FAIL prep"; exit 4; }
grep -E "^(sets|NOTE|PREP_DONE)" "$B/prep.log" | cut -c1-220 | head -40
IDS=$(cat "$B/ktx_ids.txt")
if [ "$KTX" = 1 ] && [ -n "$IDS" ]; then
  rm -f "$B/ktx_summary.json"
  KTX_ARGS="--only $IDS" bash "$W/tools/craft_tex2/run_ktx.sh" "$W" "$B" > "$B/ktx.log" 2>&1 \
    || { tail -20 "$B/ktx.log"; echo "IMPORT FAIL ktx"; exit 5; }
  grep -E "KTXENC DONE|KTXREG|VRAM all" "$B/ktx.log" | cut -c1-300
fi
python -E -P "$T/review.py" "$W" "$B" > "$B/review.log" 2>&1 || { tail -20 "$B/review.log"; echo "IMPORT FAIL review"; exit 6; }
tail -5 "$B/review.log" | cut -c1-300
echo "IMPORT_DONE $(date +%H:%M) $(grep -o '^PREP_DONE.*' "$B/prep.log" | cut -c11-120); summary $B/summary.txt"
