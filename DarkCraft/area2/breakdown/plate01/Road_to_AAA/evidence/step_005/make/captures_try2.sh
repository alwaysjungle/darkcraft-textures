#!/usr/bin/env bash
# Road step 5, try 2: the viewer captures of the final kit, and of try 1's kit for the prop detail views.
# Run from the repository root, after the final export, with nothing exporting meanwhile. It checks the kit against
# kit_sha1_after.txt before and after capturing, and writes the result to CAPDIR/cap_kit_check.txt.
#   S       a folder holding three.js r128 as cdn/pkg/package/{build,examples} (plate01_view_capture.js)
#   PORT2   a local server on DarkCraft/area2/breakdown/plate01/Map_Pieces (this kit)
#   PORT1   a local server on a copy of Map_Pieces whose kit/ holds try 1's kit (git show 6871231:.../kit/<file>)
#   CAPDIR  where the capture folders go
#     S=... PORT1=8773 PORT2=8771 CAPDIR=/tmp/step5_try2_cap bash captures_try2.sh
set -e
E=DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005
SH=DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json
DSH=$E/make/prop_detail_shots.json
STD=C01,C02,C03,C04,C05,C06,C07,C08,C09,C10,C11,C12,C13,C14,C15,C16,C17,C18,C19,C20,C21,P_C1,P_C2,P_C3,P_doll_husk_H1,P_doll_husk_H2,P_F1,P_F2,P_R1,P_W1,V_plate
DET=D_C1,D_C2,D_C3,D_F1,D_F2,D_W1_post,D_W1
check() { (cd DarkCraft/area2/breakdown/plate01/Map_Pieces/kit && sha1sum *.glb kit.json walk_grid.json watertight.json) | diff - $E/kit_sha1_after.txt > /dev/null && echo "kit = kit_sha1_after.txt at $(date -u +%H:%M:%S)" >> $CAPDIR/cap_kit_check.txt; }
run() { echo "== $1 $(date -u +%T)"; PORT=$2 OUT=$CAPDIR/$1 SHOTS=$3 CLAY=$4 ONLY=$5 python3 DarkCraft/area2/tools/memcap.py 9000 -- node DarkCraft/area2/tools/breakdown/plate01_view_capture.js 2>&1 | tail -3; ls $CAPDIR/$1 | wc -l; }
mkdir -p $CAPDIR; : > $CAPDIR/cap_kit_check.txt; check
run after_std $PORT2 $SH 0 $STD
run after_clay $PORT2 $SH 1 $STD
run after_props_std $PORT2 $DSH 0 $DET
run after_props_clay $PORT2 $DSH 1 $DET
run try1_props_std $PORT1 $DSH 0 $DET
run try1_props_clay $PORT1 $DSH 1 $DET
check; echo "CAPDONE $(date -u +%T)"; cat $CAPDIR/cap_kit_check.txt
