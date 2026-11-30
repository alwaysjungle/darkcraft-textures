## Nodes (from tools/paper_map.py)

| ID | slice | x | y | z | level | place |
|---|---|---:|---:|---:|---|---|
| N01 | S1 | 12 | 12 | -60 | main | Shard Fall (arrival) |
| N02 | S1 | 38 | 12 | -61 | main | Craze Gallery |
| N03 | S1 | 58 | 12 | -62 | main | Listening Hall |
| N04 | S1 | 78 | 14 | -63 | main | Junction |
| N05 | S1 | 103 | 15 | -64 | main | Plate Beds (optional) |
| CP01 | S1 | 70 | 30 | -63 | main | Mended Chapel |
| N06 | S1 | 78 | 40 | -63 | main | Platter hinge |
| N07 | S1 | 68 | 59 | -69 | main | Gallery of Saints |
| N08 | S1 | 70 | 57 | -76 | lower | Undercroft |
| S01 | S1 | 55 | 57 | -76 | lower | Reliquary (secret) |
| N09 | S1 | 46 | 58 | -70 | main | Fracture east lip |
| N10 | S1 | 27 | 58 | -71 | main | Fracture west lip |
| CP02 | S1 | 13 | 63 | -71 | main | Kint's Workshop |
| N11 | S1 | 30 | 74 | -72 | main | Drawbridge west (control) |
| N12 | S1 | 46 | 74 | -72 | main | Drawbridge east |
| N13 | S1 | 38 | 89 | -73 | main | Joining Room veil |
| N14 | S1 | 54 | 88 | -74 | main | Joining Room (mini-boss) |
| N15 | S1 | 74 | 100 | -80 | main | P1 landing |
| N16 | S2 | 76 | 120 | -81 | main | Ringing Gallery |
| S02 | S2 | 60 | 120 | -81 | main | Singing geode (secret) |
| N17 | S2 | 76 | 138 | -82 | main | Fork |
| N18 | S2 | 46 | 139 | -82 | main | Kennel Cut head |
| N19 | S2 | 104 | 141 | -82 | main | Lacquer Works gallery |
| N20 | S2 | 65 | 166 | -86 | main | Cathedral Approach |
| CP03 | S2 | 47 | 171 | -86 | main | The Last Mend |
| N21 | S2 | 64 | 174 | -87 | main | Throat veil |
| N22 | S2 | 66 | 186 | -88 | main | The Throat (boss) |
| N23 | S2 | 66 | 199 | -88 | main | Lift base |
| N24 | S2 | 66 | 199 | 0 | top | Lift house, the reveal |

## Links

| ID | from | to | direction | verb | plan length (u) | rise (u) | construction |
|---|---|---|---|---|---:|---:|---|
| R01 | N01 | N02 | two | walk | 26 | -1 | Tunnel 4 wide, 26 u, gentle fall 1 in 26. |
| R02 | N02 | N03 | two | walk | 20 | -1 | Through the Craze Gallery; the crazed panel VT02a drops 2 into a pocket and steps out east. |
| R03 | N03 | N04 | two | walk | 20 | -1 | Two lanes through the Listening Hall: scree (loud, H03a) or the mended lane (quiet, T01). |
| R04 | N04 | N05 | two | walk | 25 | -1 | Optional east branch to the Plate Beds; dead end. |
| R05 | N04 | CP01 | two | walk | 24 | +0 | Corridor north, the chapel niche on its west side. |
| R06 | CP01 | N06 | two | walk | 18 | +0 | Corridor north to the platter hinge. |
| R07 | N06 | N07 | two | VT01 | 25 | -6 | Tilting Platter: lowers under the doll in 3 s; rises with the doll aboard in 4 s after a kick on the pawl. |
| R08 | N07 | N08 | one | VT02 | 0 | -7 | Shatter a crazed panel and drop 7 into the Undercroft (hurts; 3-8 band). |
| R09 | N08 | N07 | two | VT03 | 0 | +7 | Hoist Basket: counterweighted basket through a hatch, 7 up in 5 s; callable from both ends. |
| R10 | N08 | S01 | two | walk | 15 | +0 | Shatter the crazed west wall; reliquary. |
| R11 | N07 | N09 | two | walk | 22 | -1 | West out of the gallery to the Fracture. |
| R12 | N09 | N10 | two | bridge | 19 | -1 | Settling Bridge, 12 long, 2.5 wide; tilts 10 degrees for 3 s every 14 s (H02). |
| R13 | N10 | CP02 | two | walk | 15 | +0 | Kint's Workshop door. |
| R14 | N10 | N11 | two | walk | 18 | -1 | North along the west lip to the drawbridge control. |
| R15 | N11 | N12 | two | shortcut | 16 | +0 | Plate drawbridge, 8 span, raised; lowered from N11 only. Then two-way. |
| R16 | N12 | N07 | two | walk | 31 | +3 | East landing back to the gallery north door. |
| R17 | N11 | N13 | two | walk | 29 | -1 | North to the Joining Room veil. |
| R18 | N13 | N14 | veil | veil | 16 | -1 | Thread Veil; closes behind the doll until the Twins die. |
| R19 | N14 | N15 | one | VT04 | 34 | -6 | Glaze Chute: glazed slide 10 long, 6 down, 2 s; shard-cushion landing. Opens when the Twins die. |
| R20 | N15 | N14 | two | VT05 | 9 | +6 | Staple Climb: brass mending staples across a cliff crack, rungs 0.25 apart, 6 up. |
| R21 | N15 | N16 | two | walk | 20 | -1 | P1 north into the Ringing Gallery. |
| R22 | N16 | S02 | two | walk | 16 | +0 | Strike the singing geode three times: it splits open. |
| R23 | N16 | N17 | two | walk | 18 | -1 | North to the fork. |
| R24 | N17 | N18 | two | walk | 30 | +0 | West: hound howls carry from this lane (cue at the fork). |
| R25 | N18 | N20 | one | VT06 | 41 | -4 | Scree Sled: ride a loose plate down 21 of scree (3 down) in 4 s. Walking back up is slow and loud (R25b). |
| R25b | N20 | N18 | one | walk | 41 | +4 | Walk back up the scree at 2 u/s; every step is loud (H03b). |
| R26 | N17 | N19 | two | walk | 28 | +0 | East: lamp-glint and the smell of lacquer. |
| R27 | N19 | N20 | two | VT07 | 65 | -4 | Drawer Steps: 12 slabs slide out of the cliff when the gallery lever is pulled; each 0.33 lower, 1.0 deep. |
| R28 | N20 | CP03 | two | walk | 19 | +0 | The Last Mend. |
| R29 | CP03 | N18 | two | shortcut | 11 | +1 | Cracked geode panel, shattered from the CP03 side only; joins the scree foot. |
| R30 | N20 | N21 | two | walk | 8 | -1 | To the Throat veil. |
| R31 | N21 | N22 | veil | veil | 12 | -1 | Thread Veil; closes behind until the Saint dies. |
| R32 | N22 | N23 | gate | walk | 13 | +0 | The lift gate is sealed with a gold seam; it breaks when the Saint dies. |
| R33 | N23 | N24 | two | VT08 | 0 | +88 | Reliquary Lift: car 4 x 4, rise 88 at 2 u/s (44 s); counterweight of mended platters. |
