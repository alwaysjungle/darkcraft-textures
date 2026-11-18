# DarkCraft, Area 1: the bible

Every lane, auditor and judge reads this file. It holds no slice content.

## The world

DarkCraft is a dark, slow, punishing action RPG in the FromSoftware tradition. You play a cloth doll knight 1.2 units tall, stitched from burlap and with button eyes, who wakes in a vast handmade world its makers abandoned. Everything here is made from real arts-and-crafts materials at full scale: the ground, the cliffs, the rivers, the buildings, the creatures and the weapons. That means corrugated-cardboard cliffs, papier-mache hills, felt and burlap fields, resin and cellophane water, wax, tin, wire, thread, pins and bone-white clay. The craft material is the land itself, never a costume over realistic rock or soil. The makers are long gone. What they made has gone feral, rotted and hungry, and the light is low, cold and lonely. The game is grounded, heavy and dangerous, and never cute. The doll rests, levels up and respawns at pin cushions, the only safe places in an area. When you die, your carried thread drops where you fell and you go back to the last pin cushion you touched. Resting there brings every ordinary enemy back. This plan covers the first area, the player's first hour. It must teach through its layout, loop back on itself through shortcuts, and end in a boss fight that is fair, readable and earned.

## Core rules of play (shared defaults)

- **Pin cushion:** rest, refill healing, level up, and set the respawn point. Ordinary enemies respawn on rest; bosses and the mini-boss do not. Before the doll first touches a pin cushion, death returns it to the wake point.
- **Thread:** both currency and experience. On death it drops as a tangle where you fell; die again before you pick it up and it is lost.
- **Mending Thimble:** the healing flask. It holds 3 charges and refills at a pin cushion.
- **Steel Pins:** the weapon upgrade material. The cap in this area is +1.
- **Thread Veil:** a hanging curtain of grey tangled thread across a boss or mini-boss doorway, pushed through like a fog wall. It closes behind you.
- **Doll moves:** walk, run, roll, jump, block, parry, light and heavy attack, backstab, ladder climb, kick (kicks down ladders and planks to open shortcuts), and lever pull.

## Scale (1 unit = 1 engine unit; the doll is 1.2 tall, 0.5 wide)

| Thing | Rule |
|---|---|
| Ordinary door or opening | clear height >= 1.8, width >= 1.0 |
| Main route width | >= 1.6 everywhere; >= 3.0 at ports |
| Boss and mini-boss doors | >= 2.4 wide, >= 3.0 high |
| Stairs | riser 0.15-0.25, tread >= 0.30 |
| Step up without jumping | <= 0.25 |
| Jump | up <= 0.6; running gap <= 2.0 (optional routes only, never needed on the main route) |
| Ladder | rungs 0.25 apart |
| Rails and parapets | 0.6-0.8 high where present |
| Falls | <= 3.0 safe; 3.0-8.0 hurts; > 8.0 kills |
| Combat space on the main route | >= 5 x 5 clear wherever enemies fight you |
| Lift platform | >= 2.0 x 2.0 |

## Hard rules (a break means the plan fails, whatever the judges say)

- **H1 Scale.** Everything follows the scale table.
- **H2 Craft land.** Every surface in the Materials sheet is a material from the Material vocabulary below or from one of the two shared styles. The land itself is craft: a cliff *is* corrugated cardboard or plaster cloth, the ground *is* felt, burlap or papier-mache. Realistic rock, soil, grass, timber or water with a craft skin on top is banned.
- **H3 Tone.** Never cute. No bright cheerful palettes, no smiling or cartoon faces, no jokes in item text, no toy-shop pastels. The palette follows the two shared styles.
- **H4 Route integrity.** The main route runs unbroken from the wake point to the boss door with no jump required. Every port matches its contract: square, elevation within 1, width at least 3. A slice is closed except at its ports (views across an edge are fine).
- **H5 Pin cushions.** There are exactly two in the area: PC1 in S2 and PC2 in S5. The walk from PC1 to PC2 along the main route is at least 150 units.
- **H6 Cast.** Exactly one friendly NPC (in S2), one mini-boss (in S6) and one main boss (in S4). No other bosses.
- **H7 Boss runback.** From PC2 to the boss Thread Veil is a walk of at most 45 units, with no forced combat (at most one avoidable enemy), no drop over 3.0 and no trap.
- **H8 Fair hazards.** Every lethal hazard or trap shows a tell that can be read from at least 6 units away, or has a safe first encounter, before it can kill.
- **H9 Power cap.** Starting-area tier only: weapons are +0 (Steel Pins in the area allow +1 at most); no item is stronger than the main boss's drop; healing stays at the Thimble's 3 charges plus at most one Thimble Ring (+1 charge) in the whole area.
- **H10 Sheets agree.** Every entity (station, enemy, item, structure, hazard) has the same ID, square and elevation in every sheet that lists it.
- **H11 Boundaries.** Nothing in a slice sits outside its squares. The outer edge of the area is a natural barrier (cliff, drop, water, briar), never an invisible wall.
- **H12 Length.** Each slice file is at most 2,500 words, not counting fenced map, elevation and sketch blocks.

## Design lessons (from the A1S lessons)

- **Neighbours differ (L53):** no two neighbouring landmarks, towers or buildings share the same silhouette, crown, height or archetype. Vary structure, storeys, roofs and damage on purpose.
- **Damage keeps the defining form (L62):** a ruin stays recognisable. Localise the damage and keep the shape that says what the thing was.
- **Ground is not a mat (L63):** pools, tar spills, ash patches and damp ground feather into the ground around them. No flat dark disc with a hard edge.
- **Opened layers show real construction (L40):** where a surface is torn or broken, plan what shows behind it (fluting behind torn card, laths under a roof, stuffing under burlap), never a black void.
- **Proxies are not the build (L67):** renders show how the plan reads, but they are not the level. Anything only a 3D build can prove stays unverified.

## Material vocabulary (the DarkCraft texture library, 82 materials)

ash_soot_charcoal, balsa_wood_pale, bark_twig_dried, batting_polyester, beeswax_dripped, brass_zipper_teeth, burlap_bleached_grey, burlap_coarse_tan, button_plastic_glossy, canvas_weathered_grey, cardboard_charred_black, cardboard_wet_moldy, cardstock_white_folded, cellophane_ice_crinkled, cheesecloth_rotted_grey, clay_earthenware_cracked, clay_skull_unglazed, cobweb_filament, corduroy_olive_ribbed, cork_rubble, corrugated_cardboard_torn, corrugated_fluting_exposed, cotton_ball_white, cotton_calico_floral, cotton_plaid_yellow, cotton_printed_faded_blue, crochet_yarn_multicolour, denim_frayed_blue, embers_glowing, enamel_crimson_chipped, felt_pressed_green, felt_pressed_grey, felt_shingle_navy, felt_shingle_terracotta, felt_suede_tan, fiberfill_polyester, flagstone_paper_scored, foam_degraded_yellow, foil_aluminum_crinkled, gold_leaf_flaking, hessian_heavy_rough, iron_rusted, knit_cable_grey, knit_rib_chunky_sage, kraft_cardboard_clean, kraft_paper_singed, lace_antique_torn, linen_twill_ivory, masonry_split_face, matchstick_charred, moss_lichen_dried, mud_wet, muslin_bleached_frayed, newsprint_peeling, origami_paper_green, origami_paper_yellow, paper_crumpled_white, paper_pulp_waterlogged, papier_mache_bark, parchment_path_crumpled, patina_copper_verdigris, pin_safety_nickel, plaster_rock_cliff, pompom_yarn, quilt_fabric_stained, rope_jute_twine, soil_loam_dry, steel_galvanized_corrugated, steel_needle_polished, straw_dry, tape_masking, tar_enamel_black, thread_cotton_fine, tin_can_ridged, tin_zinc_corroded, water_dark_reflective, water_swamp_murky, wax_paraffin_clear, wire_baling_singed, wool_herringbone_green, wool_roving_needlefelt, yarn_acrylic_unraveled

Note: names like `soil_loam_dry`, `mud_wet` and `water_dark_reflective` are craft stand-ins (dyed sawdust flock, tinted gloss medium, poured resin). Plan them as the craft material they really are, and say which.

## The grid

The area is 240 x 160 units. Columns run A to X (west to east), rows 1 to 16 (north to south), and one grid square is 10 x 10 units. "K12" means column K, row 12. North is up on every map.

| | A-H | I-P | Q-X |
|---|---|---|---|
| **rows 1-8** | S4 | S5 | S6 |
| **rows 9-16** | S1 | S2 | S3 |

The main route runs S1 -> S2 -> S3 -> S6 -> S5 -> S4.

## The slice file: exact format

Each lane writes one file, `slices/Sx.md`, with exactly these headings in this order. A slice without something writes "None in this slice." under its heading.

```
# Sx: <name>
## 1. Map
## 2. Cross-sections
## 3. Route table
## 4. Sightlines and vistas
## 5. Materials
## 6. Structures and support
## 7. Hazards and traps
## 8. Enemy sheet
## 9. Boss sheet
## 10. NPC and pin cushion sheet
## 11. Item sheet
## 12. Secrets and side routes
## 13. Dressing and story
## 14. Sketches
## 15. Ports and metrics
## 16. Change log
```

### Fenced blocks the checker reads (tags exact)

- ```` ```map ````: exactly 16 lines of exactly 16 characters, northmost line first. One character covers 5 x 5 units, so each grid square is 2 x 2 characters. Reserved characters:
  `.` walkable ground · `#` impassable solid (cliff face, wall, rock mass) · `_` drop or chasm · `~` water · `=` bridge or boardwalk · `^` stairs or ramp · `H` ladder or lift shaft · `D` door or gate · `o` roofed building or interior · `E` enemy · `T` trap or hazard · `$` item · `?` secret or hidden path · `>` port on the slice edge · `x` lift X1 landing · `@` wake point (S1 only) · `+` pin cushion (S2 and S5 only, exactly one) · `N` friendly NPC (S2 only, exactly one) · `b` mini-boss arena centre (S6 only, exactly one) · `B` boss arena centre (S4 only, exactly one) · `L` landmark footprint (S4 only).
  You may add up to 6 more lowercase characters (not b, o or x) if you define them in the legend.
- ```` ```elev ````: exactly 8 lines of 8 integers separated by spaces, northmost row first. Each is the ground elevation of the main walkable surface in that grid square, in units.
- ```` ```ports ````: one line per port your slice touches: `ID | square | edge | elev | width`.
- ```` ```metrics ````: `key: number` lines. Your brief names the required keys. Distances are walking distances along the route, in units.

### IDs (prefix every ID with your slice, for example `S3.R04`)

R route station · E enemy placement · ET enemy type · I item · H hazard or trap · A structure · Q secret or side route · V sightline or vista · C cross-section · K sketch · M material entry · D dressing or story beat. Ports are global: P1-P5, X1, O1.

Route table columns: `ID | square | elev | what happens | beat (danger / rest / reveal / teach / test / twist) | leg distance | cumulative distance`.
