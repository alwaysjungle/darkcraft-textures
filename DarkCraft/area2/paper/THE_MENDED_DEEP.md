# The Mended Deep (DarkCraft Area 2): paper map, r1

This is draft geometry. It was made with the `paper-level-design` skill and its specialists: route design, cavern layouts, vertical traversal, shortcuts, checkpoints, gates, secrets, encounters, traps, natural hazards, boss arenas, sections, and scale and metrics.

**Sheets:**
- `sheet_1_S1.png`: S1 plans and sections A–A′, B–B′ and C–C′.
- `sheet_2_S2.png`: S2 plan and sections D–D′ and E–E′.
- `sheet_3_graph.png`: the directed route graph and the route and state ledger.
- `MendedDeep_paper_map.pdf`: all three sheets, for printing.

**Data:**
- `tables.md`: every node and link, measured.
- `ledger.json`: the state ledger, checked by `tools/skill/verify_routes.py`.
- Everything is drawn from one data set in `tools/paper_map.py`.

## 1. Brief

**Concept.** This is a fresh concept: it reuses nothing from Area 1 or the earlier Area 2 attempt.
- Under the makers' house lies the Mended Deep. Every dish the makers ever broke and swept away has settled into bedrock: red clay strata threaded with brass wire veins, and beds of broken plates.
- Gold seams run where the Menders glued the world back together.
- The only light is the purple glow of geode pockets. The gold seams catch it.
- The inspiration comes from strong pieces in the user's terrain library that Area 1 never used: `paths_02-left` (plates mended with gold seams), `terrain_01-left` (red clay threaded with brass) and `walls_19-left` (a purple geode cliff with crystal pockets). They are starting points, not tiles.

**Objective.** The doll arrives by falling into the Deep at N01. It must reach the surface by the Reliquary Lift at N23, which the Saint of Seams guards.

**Shape.** Two slices, joined at P1 (N15):
- **S1, The Shard Galleries:** learn to listen, then learn to shatter. The Fracture crossing, then the Joining Room mini-boss.
- **S2, The Geode Throat:** sound becomes a weapon. A fork with two different costs, the Saint, then the lift and the reveal.

**User rulings applied.**

| Ruling | What it means here |
|---|---|
| Area 1 guidelines | Tight tunnels underground, light only from the land, the materials are the world, explorable architecture only (no literal giant objects), and a fair tell for every hazard. Runbacks: at most 45 to the boss, at most 90 to the mini-boss. |
| No elemental places | No fire, water, ice, wind or gas. Every hazard is physical: crazed floors, the Fracture, scree, geode spikes, crushing presses, lacquer glue. |
| Challenging, fun, story dressing | See sections 8-11 and 18. |
| A lift, not a spiral | The climb out is the Reliquary Lift (VT08). |
| No winding stairs | There are no stairs anywhere. Every change of height uses one of eight different methods (section 6). |

## 2. Story (told through the space, never in text)

**The world.** The Menders were dolls who mended. They glued every crack in the Deep with gold, then their own cracks. In the end they gilded their own eyes shut so they would stop seeing breaks. They are blind now, and they hunt by sound.

**The Saint of Seams.** Their abbess, the Saint, tried to mend the Fracture, the one crack that keeps opening. When the gold ran out she began mending dolls into each other. The Joining Room in S1 is where she started.

**The lift.** The Reliquary Lift is the one way up. She sealed its gate with a gold seam so nothing would leave unmended.

**Old Kint.** The one Mender who would not gild her eyes. She sits in her workshop on the Fracture's west lip, mending a single plate that never holds.

**Key beats:**

| Where | What the player sees | What it tells |
|---|---|---|
| N01 | A heap of shattered plates under the crazed hole the doll fell through, with gold seams in the walls. | This world breaks, and someone keeps mending it. |
| N03 | A Mender motionless in the dark, head cocked, gold where its eyes were. | It cannot see. It listens. |
| N07 | Statues of saints mended so many times they are more gold than clay. One is mended to a second statue, face to face. | The mending went too far. |
| N09 | Gold staples bridging the Fracture's lips, torn out; plates pulled from the far wall to build the Settling Bridge. | The Fracture keeps winning. |
| CP02 | Kint's bench, with one plate in a hundred pieces and a jar of gold gone dry. | The gold has run out. |
| N14 | Two doll-shaped grooves in a mending table, and a seam of gold across the floor that joins them. | The Twins were made here. |
| N16 | Geodes in the walls hum when anything moves. Brass ear-trumpets are bolted to the walls. | The Menders built their halls to hear. |
| N19 | Vats of lacquer gone tacky, and a mending press with a doll still in it. | Mending as punishment. |
| N20 | Through a geode window: the Saint kneeling with her forehead pressed to the lift's sealed gate. | She guards the way up, or she prays to it. |
| N22 | The floor is a mosaic of mended plates, every seam converging on the lift. | Everything was mended toward leaving. |
| N24 | The lift-house doors open on the green world. | What was never broken. The demo ends. |

## 3. Player and controller assumptions (these are hypotheses until measured in blockout)

| Metric | Value | Status | Used by |
|---|---|---|---|
| M01 body | The doll is 1.2 tall and 0.5 wide, with its eye at 1.0. | Area 1 scale table | every clearance and sightline |
| M02 movement | Walk 3 u/s, run 6 u/s, roll. | Area 1 | R12, VT01, the traces |
| M03 jump | No jump is needed on the critical path. Optional: up 0.6, across 2.0. | Area 1 | none required |
| M04 falls | 3.0 or less is safe; 3-8 hurts; over 8 kills. | Area 1 | VT02 (7, hurts), H01c (9, kills), H05 (kills) |
| M05 climb | Staples or rungs every 0.25, at 1 u/s. | Assumed | VT05 |
| M06 shatter | A heavy attack breaks a crazed panel (H01) in 1 hit. | Design rule | H01b, S01, R29 |
| M07 ring | A light attack on a geode rings it. Every blind enemy within 15 that is not already fighting turns and walks to it for 5 s. | Design rule (the S2 twist) | N16, N22, S02 |
| M08 noise | Scree is loud: a blind enemy hears it within 12 at a walk and within 20 at a run. Mended plates are quiet. | Design rule (the S1 lesson) | H03a, H03b |
| M09 camera | Third person. | Blockout test | sections 7 and 11 |

## 4. Geometry contract

- **Origin and axes:** the origin is the south-west corner of S1. x runs east, y runs north, z runs up.
- **Units:** u, DarkCraft engine units, so the doll is 1.2 tall.
- **Datum:** z 0 is the surface, the floor of the lift house.
- **Grid:** 5 u, labelled every 10 u.
- **Extents:** S1 covers x 0-118, y 0-100. S2 covers x 30-120, y 100-206.
- **Plans and sections:** plans are to scale, with S1 main and lower (Undercroft) levels and the S2 main level. Sections B, C and E are true cuts at 1:1. A–A′ and D–D′ are developed route profiles with exaggerated vertical scale.
- **Revision:** r1, draft. Corridor footprints are rectangles; their true shapes are a blockout pass.
- **Overlaps:**
  - The Undercroft (z -76) lies under the Gallery of Saints (z -69). The slab is 1 thick, leaving 6 of headroom.
  - The lift house (z 0) lies above the lift alcove (z -88). VT08 is the only vertical seam joining them.

## 5. Nodes and links

Measured tables for every node (N, CP and S IDs) and link (R IDs) are in `tables.md`; they are generated from the same data as the drawings. IDs on the plans, sections, graph, ledger and this document all match.

**The critical path:**
1. **In S1:** N01 → N02 → N03 → N04 → CP01 → N06 → (VT01) → N07 → N09 → (R12 Settling Bridge) → N10 → N11 → N13 → (veil) → N14 → (VT04) → N15 = P1.
2. **In S2:** N15 → N16 → N17 → (N18 west or N19 east) → N20 → N21 → (veil) → N22 → N23 → (VT08) → N24.

## 6. Vertical and sloped travel (no stairs; every method different)

| Move and direction | Starting stance and target cue | Input, reach and sweep | Last correction | Landing and restored control | Failure or next action |
|---|---|---|---|---|---|
| **VT01 Tilting Platter**, R07, N06 ↔ N07, 6 | At the hinge (78,40,-63), facing north: a 14 × 5 platter hinged at its south end, held level by a chain and counterweight. The gallery glows 6 below its far end. | Walk out past halfway and it lowers under the doll in 3 s to a 43% slope. Walk down at 3 u/s; no rolling on it. Going up: stand on the lowered end and kick the brass pawl, and it rises in 4 s. | Step back over the hinge before halfway. | The gallery floor (78,54,-69), with 5 × 14 of floor to turn on. | An enemy on it lowers it too. It stays lowered until the pawl raises it, so the way back up is always there. From the gallery, a chain at its foot lowers it again if it is level. (r2: the r1 "returns level when empty" rule could strand the gallery side; the game build caught it.) |
| **VT02 Crazed drop**, R08, N07 → N08, 7, one-way | The H01b panel (8 × 7), its craze lines reading gold against the clay. | A heavy attack on the panel, or standing on it while it breaks. | A step off its edge before the hit. | The Undercroft floor (68,59,-76), soft shard bed, 7 fall: hurts. | One-way. The way out is VT03. |
| **VT03 Hoist Basket**, R09, N08 ↔ N07, 7 | A woven basket under a hatch at (78,62). A brass call chain hangs at both ends. | Step in and pull: up 7 in 5 s. The counterweight is a sack of shards. | Step out before the pull. | Gallery east end (78,62,-69), behind E04's ledge. | Parks at the top on reload. Can always be called from below, so it never strands the doll. |
| **VT04 Glaze Chute**, R19, N14 → N15, 6, one-way | The Joining Room's east exit, after the Twins. A glazed slide in the cliff, with a shard-cushion landing in view below. | Sit and slide: 10 long, 6 down, 2 s. | The lip at (75,88). | P1 landing (74,98,-80), facing north. | Back up by VT05. |
| **VT05 Staple Climb**, R20, N15 ↔ N14, 6 | Brass mending staples across a cliff crack at (70,92), gold-sealed until the Twins die. | Climb at 1 u/s, rungs 0.25 apart. | The bottom rung. | The top at (70,92,-74). | None. Two-way. |
| **VT06 Scree Sled**, R25, N18 → N20, 3 down over 21, one-way | The head of the Kennel Cut: loose plates at the top of a shard-scree run (4 wide). | Step onto a plate and ride it 21 u in 4 s, steering left and right. Loud: wakes E08. | Step off before the lip. | The scree foot (46,160,-85). | Back up on foot (R25b) at 2 u/s, loud. |
| **VT07 Drawer Steps**, R27, N19 ↔ N20, 4 | The Works gallery's north end. A lever beside a blank cliff with 12 slab ends showing. | Pull the lever (1.5 s) and 12 slabs slide out of the cliff in a straight line, each 0.33 lower and 1.0 deep (within the 0.6 step-up). | Before pulling. | The lacquer floor (108,158,-86). | The slabs stay out; T03 lacquer waits at the foot. |
| **VT08 Reliquary Lift**, R33, N23 ↔ N24, 88 | The lift alcove after the Saint. A 4 × 4 open cage on brass rails, its gate seam broken. | Step in and pull the cage lever: up 88 at 2 u/s (44 s). The gate latches while moving. | Step out before the lever. | The lift-house floor (66,199,0); the doors open north (V03). | The car parks at the base. Nothing aboard can kill the doll. |

Every connector has both ends registered on the plans and the sections. There are two one-way moves:
- **VT02:** its fallback is VT03.
- **VT06:** its fallback is R25b.

**VT04** is one-way down too, but VT05 climbs back up, so the pair is two-way.

## 7. Sections and sightlines (geometry checks)

| Check | Cut and direction | Heights and dimensions | Result and prototype question |
|---|---|---|---|
| Walk grades | A–A′ developed, N01 → N15 | Walking links fall 1 u per 18-30 u (3-6%). The only steep pieces are VT01 (43%, a moving ramp) and VT04 (a slide). | Pass on paper. Test: does VT01 read as a ramp the doll may walk, not a slide? |
| The Settling Bridge | B–B′, y 58, looking north | Deck -70.5, 12 long, 2.5 wide. The lips are at -71 west and -70 east. A 10-degree tilt lifts the far edge 1.06. The Fracture floor is -120 (kills). | At 6 u/s a crossing takes 2 s, so it fits between settles (3 s of tilt every 14 s). Mid-crossing at the tilt: walk on at 2 u/s, 6 to either end, no roll. Test: is the settle groan readable at 6? |
| Platter and Undercroft | C–C′, x 78 | Hinge -63. Lowered slope 6 over 14 (43%). Gallery slab -69/-70. Undercroft -76, headroom 6. VT03 travel 7. | Clearance passes (headroom 6, needs 2.4 or more). Test: camera under the 6 roof during the Undercroft crab fight. |
| The fork | D–D′, developed | West, N17 → N20: 71 u, 4 down. East: 93 u, 4 down. | The routes differ by 22 u and by what they cost (section 15). |
| Throat and lift | E–E′, x 66 | Arena 24 × 20 clear, roof -74 (14 clear). Shaft 6 × 6, car 4 × 4 (at least 2 × 2), pit 1.5. Lift house floor 0, headroom 4, sheave above. | Pass. Test: the car's arrival frame and doors in one camera turn. |
| **V01** glimpse | From N09 (46,58,-69, eye) to the drawbridge (38,74) and the veil (40,88), about 32 u | Clears the west-lip roof (5). | It shows the shortcut's far end and the next goal. |
| **V02** geode window | From N20 (66,171) to the Saint and the lift gate (66,194), about 23 u, 2 down | Through a 2 × 1 geode window at eye height. | It shows the boss and the exit before commitment. |
| **V03** the reveal | From N24's doors, north | Doors 3 × 3.5 onto the green world. At least 5 features: rolling green hills, moss-rot woods, bramble-weft thickets, grey crags, a river, sky. | The demo ends. Test: the doors' framing at eye 1.0. |

## 8. Encounters (threat overlay)

| ID and floor | Approach | Detect and commit | Pressure and geometry | Readable responses | Leave and return |
|---|---|---|---|---|---|
| E01 Gilt Mender, N03, main | R02 from the west. | It hears scree (H03a) within 12, or a run within 20. It is blind, so sight is irrelevant. | Anchor: it holds the east door of the Listening Hall. | Take the quiet mended lane (with T01 on it), or ring nothing and backstab it. | It leashes at N04. On rest it resets to its post. |
| E02 Shard Crabs ×3, N05 | R04, optional. | They lie as plates and wake when stepped on. | Swarm in the open 22 × 22 Plate Beds. A heavy hit splits a crab into 2 smaller ones. | Fight at the doorway (4 wide) to take them one at a time. | They reset. The dead end means you leave the way you came. |
| E03 Gilt Menders ×2, N07 | VT01 from above, or R16 from the north. | Movement on the platter is loud (it creaks). | One anchors the west exit (58,57); one patrols over the crazed panels H01b. | Shatter H01b under the patroller: it falls 7 and dies in the Undercroft. | They reset. A shattered panel stays broken. |
| E04 Lacquer Tender, N07 east ledge (+2) | From anywhere in the gallery. | It throws lacquer at noise within 15. | Ranged: it slows the doll 50% for 3 s, which changes the cost of the lane under it. | Reach the ledge by the VT03 basket side, or fight from behind the statues. | It resets. Its ledge is 2 above the floor. |
| E05 Shard Crabs ×2, N08, lower | VT02 drop. | They are in the dark Undercroft. | Close pressure under a low 6 roof. | VT03 is the exit; S01's crazed wall is a second space to fight in. | They reset. |
| E06 the Gilded Twins, N14 | R18 veil. | A boss fight (section 11). | | | |
| E07 Gilt Menders ×2, N16 | R21 from P1. | They hear within 12 or 20. | Patrols cross the gallery; the H01c fault floor lies on its east side. | Ring a geode to send them to a wall, then pass or backstab. | They reset. |
| E08 Brass Hounds ×2, N18 kennels | R24, or VT06's noise. | They hear the scree sled at 20 and pursue. | Pursuers: fast, in the narrow 4-wide cut under H04 geode spikes. | Strike a ceiling geode: H04 drops spikes on whatever is under it, hounds included. | They reset. Pursuit ends at N20. |
| E09 Lacquer Tenders ×2 + Gilt Mender, N19 | R26. | Noise within 15. | Ranged lacquer over T03 pools, which compounds the slow. | Kill the gallery Tender first (from 2 above), then pull the VT07 lever. | They reset. The slabs persist. |
| E10 the Saint of Seams, N22 | R31 veil. | A boss fight (section 11). | | | |

## 9. Traps (made by the Menders)

| Trap | Readable position and cue | Commitment and trigger | Effect, footprint and time | Response | Lesson and reset |
|---|---|---|---|---|---|
| T01 plate-stack deadfall, N03 quiet lane | From the lane's west end: a brass trip-wire glinting at ankle height (seen at 6) under a shelf stacked with platters. | Stepping on the wire at (60,18). | 0.8 s later the stack falls on a 4 × 3 area: 40% and a knockdown. | Step over the wire, or roll through. | This is the cost of the quiet lane. It resets on rest. |
| T02 mending press, N19 west door (96,166) | A screw press over the doorway: thread turning audibly, a pressure plate polished bright. | The plate in the doorway (2 × 2). | The press drops in 1.0 s on the 4 × 3 doorway: 60%. It rises again in 4 s, on a 6 s cycle after triggering. | Wait out the cycle, or bait it with a Shard Crab or a thrown item. | It resets on rest. |
| T03 lacquer pools, N19 lower floor | Glossy gold-brown pools, the Tenders' brushes beside them. | Stepping in. | Slows to 1.5 u/s with no roll for as long as the doll is in a pool. | Walk the dry seams between pools (1 wide). | The Tenders refill them on rest. |

## 10. Natural hazards (non-elemental)

| Hazard | State and footing | Cue | Access change | Last legal entry and mid-crossing fallback | Re-entry state |
|---|---|---|---|---|---|
| H01a crazed pocket, N02 (safe first) | A 4 × 4 panel over a 2 pocket. | Gold craze lines; a crackle sound under weight. | It drops 2, no damage, with a step out to the east. | None needed. | Broken for good. |
| H01b crazed panels, N07 | 8 × 7 over the Undercroft (7). | As H01a, now learned. | VT02. | Step off before the hit. | Broken for good. |
| H01c fault floor, N16 east | 4 × 12 over a 9 fault: kills. | Craze lines and gold-mended safe plates beside it (seen at 6). E07 patrols beside it. | A pitfall. | The mended lane, 3 wide, along x 80-84. | Resets whole on rest. |
| H02 the Settle, R12 | Deck tilts 10 degrees for 3 s every 14 s. | A groan and falling dust 1.5 s before (heard at 10). | Rolling or sprinting during a tilt slides the doll off. | Mid-crossing: walk on at 2 u/s, 6 to either end. | The cycle restarts on rest. |
| H03a scree, N03 lane; H03b scree, the Kennel Cut | Loose plates. | A visible rubble texture; a test step clinks. | Loud: wakes blind enemies (M08). The sled run is fast. | Walk slowly (3 u/s) to halve the hearing range. | No change. |
| H04 geode spikes, Kennel Cut ceiling | Crystal clusters 3 up. | A faint ringing when anything moves below (seen and heard at 6). | Spikes drop 1.0 s after being struck or rung: 30%. | Strike them while hounds are beneath. | They regrow on rest. |
| H05 the Fracture | A crack 12 wide, its floor at -120. | Seen in the open on approach. | A fall kills. | The bridge or the drawbridge only. | None. |

## 11. Boss arenas

**The Gilded Twins (mini-boss, E06), the Joining Room.**
- **Arena:** 24 × 16 with a roof of 10. Two mending tables (2 × 4) give cover. The veil is at N13. CP02 is 62 u away (at most 90).

| Phase | Boss movement and pressure | Cue and worst camera | Player response lane and landing | Opening | Next safe action |
|---|---|---|---|---|---|
| 1, joined (100-50%) | One body with four arms, slow, sweeping 270 degrees at reach 3.5. | Four arms raised 1.1 s. The worst camera is against a table: cut a section there in blockout. | Roll behind it (its back seam is the weak point) or behind a table. | 1.5 s after a sweep. | Strike the gold seam down its back for double damage. |
| 2, split (50-0%) | Cutting the seam splits it into two dolls: one fast with an awl, one slow with a trowel. | Each has its own tell (awl drawn back 0.6 s; trowel raised 1.0 s). | Use the tables to break their line, so you fight one at a time. | The slow one, 1.4 s after its slam. | Kill the fast one first. When both die, the staples (VT05) unseal and the chute (VT04) opens. |

**The Saint of Seams (area boss, E10), the Throat.**
- **Arena:** 24 × 20 with a roof of 14. Three ringing geode pillars (2 × 2).
- **Runback:** CP03 to the veil is 27 u, with no enemy, no trap and no drop (rule: at most 45).

| Phase | Boss movement and pressure | Cue and worst camera | Player response lane | Opening | Next safe action |
|---|---|---|---|---|---|
| 1 (100-60%) | She is blind, 4.5 tall, and hunts the loudest sound: she lunges with a 4-long mending trowel. | The trowel drawn back 1.0 s; her head turns toward the sound first. | Ring a pillar (a light attack) and roll away: she lunges at the pillar. | A trowel hit on a pillar shatters it and stuns her for 3 s. | Three pillars mean three free stuns, so spend them well. |
| 2 (60-0%) | She tears her own seam open and the mended dolls in her fall loose (2 Gilt Menders, once). She pours lacquer around herself in a 6-wide slowing ring. | The lacquer ring glows gold before it spreads (1.5 s). | Stay outside the 6 ring. Ring the remaining pillars to drag her out of it. | 1.6 s after her floor slam. | When she dies, the gold seam on the lift gate cracks open (R32). |

## 12. Checkpoints and refuges (pin cushions)

| Operation and area | Spawn, facing and first safe move | Binding | Retained or reset | Next attempt |
|---|---|---|---|---|
| CP01 Mended Chapel (70,30,-63) | Faces east to the corridor door. The niche is 14 × 8 and enemies leash at N04. | Rest binds. | Enemies and traps reset. Shattered panels, the drawbridge, slabs and opened gates persist. | 99 u to CP02 along R06-R13 (at least 60). |
| CP02 Kint's Workshop (13,63,-71) | Faces east to the door. Old Kint is here (the NPC). | Rest binds. | As above. | 62 u to the Twins' veil (at most 90). |
| CP03 The Last Mend (47,171,-86) | Faces east. Its west wall is the cracked geode panel of R29. | Rest binds. | As above. | 27 u to the Saint's veil (at most 45, clean). |

Before CP01, death returns the doll to N01.

## 13. Shortcuts

| Link | Initial access and first cue | Control and commit | Open direction and safe end | After rest, death and reload | Trip improved |
|---|---|---|---|---|---|
| R15 drawbridge | Seen raised from N09 (V01) before the Settling Bridge. | Its winch is at N11, on the west side only. | Two-way once lowered. | Stays down. | CP02 to the east side (the gallery, Undercroft, Plate Beds and CP01) without recrossing the Settle. |
| R29 shattered panel | Hairline gold cracks in CP03's west wall. From the Kennel Cut side it reads as solid geode. | A heavy attack from inside CP03. | Two-way once open. | Stays open. | CP03 back to the fork and P1 without the boss runback zone. It also gives a safe retreat path. |

## 14. Secrets

| Secret and goal | First hint and position | Information that narrows the action | Entrance and exit | Payoff |
|---|---|---|---|---|
| S01 Reliquary (optional) | In the Undercroft, a crazed wall (gold craze lines, as at H01) reflects geode light differently. | The craze pattern the player learned at H01a and H01b. | Shatter the wall (R10). Leave by the same way, then VT03. | A Thimble Seed and the Menders' ledger: names crossed out, the Saint's first joining. |
| S02 Singing geode (optional) | One geode in the N16 west wall hums a note lower than the others. | Ringing it once makes it hum longer. | Ring it three times and it splits (R22). Return the same way. | Steel Pins and a gilded eye, a lore item: "It saw the crack first." |

Neither secret is needed to finish. Every trace that skips them still reaches N24 (section 16).

## 15. The fork (route choice)

| Route | Fork and cue | Commitment and fallback | Cost and preparation | Arrival state | Rejoin |
|---|---|---|---|---|---|
| West, the Kennel Cut (R24 + R25) | At N17: hound howls carry from the west, and scree glints in the dark. | The VT06 sled is one-way. Its fallback is R25b, walking up loud scree. | 71 u, fast. Two hounds chase you, and H04 can be turned on them. | You arrive hurried, maybe chased, with no item. | N20 |
| East, the Lacquer Works (R26 + R27) | At N17: lamp-glint and the smell of lacquer from the east. | Two-way: the drawer steps stay out. | 93 u, slower. Three enemies, T02 and T03. | You arrive slower, with Steel Pins from the vats and the slabs open for the return. | N20 |

The essential fact both routes need at N20, the window to the Saint (V02), is shown at the rejoin itself, so neither route can miss it.

## 16. Paper walkthroughs

**Route-state verifier.** `verify_routes.py` (from the paper-level-design skill) was run on `ledger.json`:
- 1,958 reachable states;
- 0 states with no path to the goal;
- **PASS: every reachable state has a modelled path to a goal.**

The ledger models:
- every link and its direction;
- the flags `drawbridge`, `twins_dead`, `steps_out`, `panel_open`, `saint_dead` and the bound pin cushion `cp`;
- death from every node to the bound pin cushion (N01 before any).

**Traces:**

| Case | Trace and expected result |
|---|---|
| First visit, west branch | N01 → … → N13 → N14 (the Twins) → VT04 → N15 → N16 → N17 → N18 → VT06 → N20 → N21 → N22 (the Saint) → N23 → VT08 → N24. |
| First visit, east branch | … N17 → N19 → lever (`steps_out`) → VT07 → N20 → … → N24. |
| Fall into the Undercroft | N07 → VT02 → N08 (hurt) → crabs → VT03 → N07. The Undercroft cannot strand the doll. |
| Mid-crossing at the Settle | On R12 when the groan sounds: walk on, reaching either end within 6 u during the 3 s tilt. A roll or sprint means a fall to death; you respawn at CP01 and the cycle restarts. |
| Death at the Twins before the drawbridge | Respawn at CP02 and walk the 62 u runback. The east side is reachable only by recrossing R12. |
| Death after lowering the drawbridge | Respawn at CP02. The drawbridge is down, so the east side is reachable both ways, and the Settle is optional from then on. |
| Reverse: S2 back to Kint | N15 → VT05 staples → N14 → N13 → … → CP02. Works once the Twins are dead. |
| Death at the Saint | Respawn at CP03 and walk the 27 u runback, with no enemy or trap. |
| Skip both secrets | Every goal is still reached. |

## 17. Blockout checks (the smallest builds that can falsify the design)

1. **VT01 at N06.**
   - **Test:** from the first approach, does the player read the platter as a way down before stepping out?
   - **Fail if** testers look for another exit.
   - **Fix:** put a lit geode on the gallery floor in line with the platter.
2. **R12 the Settle.**
   - **Test:** is the groan readable at 6 in a fight with E03?
   - **Fail if** the tilt surprises testers mid-crossing.
   - **Fix:** lengthen the warning to 2 s or add a dust-fall cue at the lip.
3. **The H01b shatter-kill.**
   - **Test:** do testers discover breaking the floor under E03 without being told?
   - **Fail if** fewer than 1 in 3 do.
   - **Fix:** put a crushed Mender in the Undercroft below the first crack, visible through a craze hole.
4. **The ringing geodes (M07).**
   - **Test:** with free camera and lock-on, can testers ring a pillar and roll clear before the Saint's 1.0 s wind-up?
   - **Fix:** if not, raise her turn time to 1.3 s.
5. **The VT08 arrival.**
   - **Test:** the lift house doors must fill the frame at eye height 1.0 on arrival.
   - **Fix:** if they do not, rotate the car 180 degrees or move the lever.
6. **T02 the press.**
   - **Test:** can a Shard Crab be lured onto the plate, as the paper map promises?
   - **Fix:** if the AI avoids plates, drop that promise from the map.

## 18. The cast for this concept

| Figure | Look (materials as the world) | Role |
|---|---|---|
| **Gilt Mender** | A hunched burlap doll (`burlap_coarse_tan`) seamed all over in gold (`gold_leaf_flaking`), its eyes gilded shut. It carries a mending trowel (`balsa_wood_pale`, `brass_zipper_teeth` teeth along the edge). | The common enemy. Blind, it hunts by sound. |
| **Shard Crab** | A shell of a broken plate (`clay_earthenware_cracked`, `enamel_crimson_chipped`) on bundled brass-wire legs (`wire_baling_singed`). | It hides as a plate. A heavy hit splits it into 2. |
| **Lacquer Tender** | A tall, thin doll (`muslin_bleached_frayed`) with a lacquer pot on its back (`tin_zinc_corroded`) and a long brush. | Ranged: its lacquer slows. |
| **Brass Hound** | A hound wound from brass wire (`wire_baling_singed`, `brass_zipper_teeth`), with geode-chip eyes. | A fast pursuer that hunts in pairs. |
| **The Gilded Twins** | Two dolls mended into one body with four arms, a gold seam down the middle. | The S1 mini-boss. Cutting the seam splits them. |
| **The Saint of Seams** | A towering abbess, 4.5 tall, assembled from mended dolls and plate shards (`clay_skull_unglazed`, `gold_leaf_flaking`). A halo of brass wire, a great gold crack down her front. | The area boss. Blind, and she lunges at sound. |
| **Old Kint** | A small doll of patched felt (`felt_pressed_grey`) with her own button eyes, never gilded. | The friendly NPC: she sells, mends, and gives lore. |
