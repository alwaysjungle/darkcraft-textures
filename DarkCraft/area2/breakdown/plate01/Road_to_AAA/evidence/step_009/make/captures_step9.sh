#!/usr/bin/env bash
# Road step 9 (as step 8 made it): the viewer captures. Run from the repository root, with nothing exporting meanwhile. The served kit's SHA-1 list is
# checked against SHA before and after capturing (CAPDIR/cap_kit_check.txt).
#   S       a folder holding three.js r128 as cdn/pkg/package/{build,examples} (plate01_view_capture.js)
#   PORT    a local http server whose root holds the kit to capture as kit/ (for the kit after: Map_Pieces itself; for the kit before:
#           a folder whose kit/ is the kit before this step, byte for byte step 8's kit, viewer included)
#   KITDIR  that kit/ folder (default: the repository's Map_Pieces/kit)
#   PHASE   before or after: the name of the capture sets
#   SHA     the kit's SHA-1 list to check against (before: evidence/step_008/kit_sha1_after.txt; after: evidence/step_009/kit_sha1_after.txt)
#   VIEWS   the clay set's views, comma-separated: make/ne_views.py's views_taken (the audit views where P01-NE fills at least 1% of the
#           frame in the kit before or after), with V_plate
#   CAPDIR  where the capture folders go
#     S=... PORT=8772 KITDIR=/tmp/serve_before/kit PHASE=before SHA=.../step_008/kit_sha1_after.txt VIEWS=... CAPDIR=/tmp/step9_cap bash captures_step9.sh
# The kit before this step is step 8's kit: its kit-only and colour captures of all 144 audit views and the four preset views are step 8's
# after_kitonly and after_std sets (evidence/step_008/logs/captures_after.log), so PHASE=before takes only the clay set.
# Sets: PHASE_clay: CLAY=1, VIEWS; after only: after_kitonly: all 144 audit views, MAGENTA=1 KIT_ONLY=1 (every pixel the kit does not
# cover is magenta: the sky count and the trace); after_std: all 144 audit views and the four preset views, in colour;
# after_kitonly_200: step 4's 200 random views.
set -e
A=DarkCraft/area2/breakdown/plate01/Road_to_AAA
SH=$A/audit/shots.json; X200=$A/evidence/step_004/extra_shots.json
KITDIR=${KITDIR:-DarkCraft/area2/breakdown/plate01/Map_Pieces/kit}
check() { (cd $KITDIR && sha1sum P01-*.glb kit.json walk_grid.json watertight.json) | diff - $SHA > /dev/null && echo "kit = $(basename $(dirname $SHA))/$(basename $SHA) at $(date -u +%H:%M:%S)" >> $CAPDIR/cap_kit_check.txt; }
run() { echo "== $1 $(date -u +%T)"; env PORT=$PORT OUT=$CAPDIR/$1 SHOTS=$2 $3 python3 DarkCraft/area2/tools/memcap.py 9000 -- node DarkCraft/area2/tools/breakdown/plate01_view_capture.js 2>&1 | tail -3; ls $CAPDIR/$1 | wc -l; }
mkdir -p $CAPDIR; : > $CAPDIR/cap_kit_check.txt; check
if [ "$PHASE" = after ]; then run after_kitonly $SH "MAGENTA=1 KIT_ONLY=1"; run after_std $SH ""; fi
run ${PHASE}_clay $SH "CLAY=1 ONLY=$VIEWS"
if [ "$PHASE" = after ]; then run after_kitonly_200 $X200 "MAGENTA=1 KIT_ONLY=1"; fi
check; echo "CAPDONE $(date -u +%T)"; cat $CAPDIR/cap_kit_check.txt
