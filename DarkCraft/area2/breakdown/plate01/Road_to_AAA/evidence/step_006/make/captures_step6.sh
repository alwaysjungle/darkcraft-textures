#!/usr/bin/env bash
# Road step 6: the viewer captures, before (the kit as step 5 passed it) and after (this step's kit). Run from the repository root,
# with nothing exporting meanwhile. The kit's SHA-1 list is checked against SHA before and after capturing (CAPDIR/cap_kit_check.txt).
#   S       a folder holding three.js r128 as cdn/pkg/package/{build,examples} (plate01_view_capture.js)
#   PORT    a local server on DarkCraft/area2/breakdown/plate01/Map_Pieces
#   PHASE   before or after: the name of the capture sets
#   SHA     the kit's SHA-1 list to check against (before: evidence/step_005/kit_sha1_after.txt; after: evidence/step_006/kit_sha1_after.txt)
#   CAPDIR  where the capture folders go
#     S=... PORT=8771 PHASE=before SHA=.../step_005/kit_sha1_after.txt CAPDIR=/tmp/step6_cap bash captures_step6.sh
# Sets: PHASE_kitonly: all 144 audit views, MAGENTA=1 KIT_ONLY=1 (every pixel the kit does not cover is magenta: the sky count and
# the trace); PHASE_std: all 144 audit views and the four preset views, in colour; PHASE_clay: CLAY=1, the 21 views that look at the
# north wall and its neighbours, and V_plate; after only: after_kitonly_200, step 4's 200 random views, MAGENTA=1 KIT_ONLY=1.
set -e
A=DarkCraft/area2/breakdown/plate01/Road_to_AAA
SH=$A/audit/shots.json; X200=$A/evidence/step_004/extra_shots.json
NORTH=W05N,W06N,W07N,W10N,W11N,W12N,W15N,W16N,W20N,W21N,W22N,W25N,W26N,C01,C02,C03,C04,C05,P_F2,U2,U6,V_plate
check() { (cd DarkCraft/area2/breakdown/plate01/Map_Pieces/kit && sha1sum P01-*.glb kit.json walk_grid.json watertight.json) | diff - $SHA > /dev/null && echo "kit = $(basename $(dirname $SHA))/$(basename $SHA) at $(date -u +%H:%M:%S)" >> $CAPDIR/cap_kit_check.txt; }
run() { echo "== $1 $(date -u +%T)"; env PORT=$PORT OUT=$CAPDIR/$1 SHOTS=$2 $3 python3 DarkCraft/area2/tools/memcap.py 9000 -- node DarkCraft/area2/tools/breakdown/plate01_view_capture.js 2>&1 | tail -3; ls $CAPDIR/$1 | wc -l; }
mkdir -p $CAPDIR; : > $CAPDIR/cap_kit_check.txt; check
run ${PHASE}_kitonly $SH "MAGENTA=1 KIT_ONLY=1"
run ${PHASE}_std $SH ""
run ${PHASE}_clay $SH "CLAY=1 ONLY=$NORTH"
if [ "$PHASE" = after ]; then run after_kitonly_200 $X200 "MAGENTA=1 KIT_ONLY=1"; fi
check; echo "CAPDONE $(date -u +%T)"; cat $CAPDIR/cap_kit_check.txt
