#!/usr/bin/env bash
# Road step 7: the viewer captures. Run from the repository root, with nothing exporting meanwhile. The kit's SHA-1 list is checked
# against SHA before and after capturing (CAPDIR/cap_kit_check.txt).
#   S       a folder holding three.js r128 as cdn/pkg/package/{build,examples} (plate01_view_capture.js)
#   PORT    a local server on DarkCraft/area2/breakdown/plate01/Map_Pieces
#   PHASE   before or after: the name of the capture sets
#   SHA     the kit's SHA-1 list to check against (before: evidence/step_006/kit_sha1_after.txt; after: evidence/step_007/kit_sha1_after.txt)
#   CAPDIR  where the capture folders go
#     S=... PORT=8771 PHASE=before SHA=.../step_006/kit_sha1_after.txt CAPDIR=/tmp/step7_cap bash captures_step7.sh
# The kit before this step is step 6's kit: its kit-only and colour captures of all 144 audit views and the four preset views are step 6's
# after_kitonly and after_std sets (evidence/step_006/logs/captures.log), so PHASE=before takes only the clay set.
# Sets: PHASE_clay: CLAY=1, the 37 views that look at the south wall (W01S-W27S, C09, C11-C15, P_C3, P_F1, U4, U5) and V_plate;
# after only: after_kitonly: all 144 audit views, MAGENTA=1 KIT_ONLY=1 (every pixel the kit does not cover is magenta: the sky count
# and the trace); after_std: all 144 audit views and the four preset views, in colour; after_kitonly_200: step 4's 200 random views.
set -e
A=DarkCraft/area2/breakdown/plate01/Road_to_AAA
SH=$A/audit/shots.json; X200=$A/evidence/step_004/extra_shots.json
SOUTH=W01S,W02S,W03S,W04S,W05S,W06S,W07S,W08S,W09S,W10S,W11S,W12S,W13S,W14S,W15S,W16S,W17S,W18S,W19S,W20S,W21S,W22S,W23S,W24S,W25S,W26S,W27S,C09,C11,C12,C13,C14,C15,P_C3,P_F1,U4,U5,V_plate
check() { (cd DarkCraft/area2/breakdown/plate01/Map_Pieces/kit && sha1sum P01-*.glb kit.json walk_grid.json watertight.json) | diff - $SHA > /dev/null && echo "kit = $(basename $(dirname $SHA))/$(basename $SHA) at $(date -u +%H:%M:%S)" >> $CAPDIR/cap_kit_check.txt; }
run() { echo "== $1 $(date -u +%T)"; env PORT=$PORT OUT=$CAPDIR/$1 SHOTS=$2 $3 python3 DarkCraft/area2/tools/memcap.py 9000 -- node DarkCraft/area2/tools/breakdown/plate01_view_capture.js 2>&1 | tail -3; ls $CAPDIR/$1 | wc -l; }
mkdir -p $CAPDIR; : > $CAPDIR/cap_kit_check.txt; check
if [ "$PHASE" = after ]; then run after_kitonly $SH "MAGENTA=1 KIT_ONLY=1"; run after_std $SH ""; fi
run ${PHASE}_clay $SH "CLAY=1 ONLY=$SOUTH"
if [ "$PHASE" = after ]; then run after_kitonly_200 $X200 "MAGENTA=1 KIT_ONLY=1"; fi
check; echo "CAPDONE $(date -u +%T)"; cat $CAPDIR/cap_kit_check.txt
