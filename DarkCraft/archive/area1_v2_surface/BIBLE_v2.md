# DarkCraft, Area 1 (v2): the bible

Every lane, auditor and judge reads this file. It holds no slice content.

## The world

DarkCraft is a dark, slow, punishing action RPG in the FromSoftware tradition. You play a cloth doll knight 1.2 units tall, stitched from burlap and with button eyes, in a vast handmade world its makers abandoned. Everything is made from real arts-and-crafts materials at colossal scale: the ground, cliffs, rivers, buildings, creatures and weapons, from corrugated-cardboard cliffs and papier-mache hills to felt and burlap fields, resin and cellophane water, wax, tin, wire, thread, pins and bone-white clay. The craft material is the land itself, never a costume over realistic rock or soil, and it is grand and imposing, like Elden Ring, never a tabletop miniature. The makers are long gone and what they made has gone feral. The game is grounded, heavy and dangerous, never cute, but it can be achingly beautiful. The doll rests, levels up and respawns at pin cushions; dying drops its carried thread where it fell, and resting brings ordinary enemies back. This first area is the game's hook. You wake deep underground in cramped, oppressive dark and fight your way out. A long lift ride carries you up through the earth, and its doors open onto a vast, green, vibrant land the size of Limgrave: the last lush, living place in the game. It must pull the player in with wonder, freedom and secrets before the next area, which is pain.

## Core rules of play (shared defaults)

- **Pin cushion:** rest, refill healing, level up, set respawn, and fast travel between surface pin cushions once both have been touched. Ordinary enemies respawn on rest; bosses do not.
- **Thread:** both currency and experience. On death it drops as a tangle where you fell, and is lost if you die again before reaching it. After a lethal fall or sinking, the tangle lies on the last solid ground the doll stood on.
- **Mending Thimble:** the healing flask. It starts with 3 charges. **Thimble Seeds** add +1 charge each; there are at most 4 in the area, one in each surface quarter.
- **Steel Pins:** the weapon upgrade material. The cap in this area is +3.
- **Thread Veil:** a curtain of grey tangled thread across a boss doorway that closes behind you. Field bosses in the open have no veil.
- **No mount in this area.** A full run across the surface takes about 5 minutes, so plan travel with that in mind.
- **Doll moves:** walk, run (6 units/s), roll, jump, block, parry, light and heavy attack, backstab, ladder climb, kick (kicks down ladders and planks to open shortcuts), and lever pull.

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
| Doll eye height | 1.0 above the ground (use it for every sightline and reveal) |

## Hard rules (a break means the plan fails, whatever the judges say)

- **H1 Scale.** Everything follows the scale table. The world is grand: surface cliffs, trees and ruins are tens to hundreds of units tall against the 1.2-unit doll.
- **H2 Craft land.** Every surface in the Materials sheet is a material from the vocabulary below or from one of the two shared styles. The land itself is craft. Realistic rock, soil, grass, timber or water with a craft skin is banned.
- **H3 Tone.** The surface is green and vibrant (a user ruling), and the underground is dark. Never cute: no cheerful toy-shop palette, no smiling or cartoon faces, no jokes in item text. Beauty is allowed and wanted (awe, melancholy, scale, light), but never sweetness.
- **H4 Route integrity.** The critical path runs unbroken from the wake point through the underground, up the lift and across the surface to the gate boss, with no jump required. Every port and border profile matches its contract.
- **H5 Pin cushions.** Underground 1-2, the lift's top landing exactly 1, and each surface quarter 2-4, for an area total of 10-16. No two surface pin cushions are closer than 80 units.
- **H6 Cast.** Ordinary enemies and the gate boss come from CAST.md. There are 1-3 friendly NPCs in the area, one of them in S3. There is exactly one tutorial elite underground (S1), exactly one field boss in each surface quarter, and exactly one gate boss (S6): the Guano-Belfry Carrion Lord, guarding the way to the next area.
- **H7 Gate-boss runback.** From the nearest pin cushion to the gate boss's Thread Veil is a walk of at most 45 units, with no forced combat, no drop over 3.0 and no trap. Each field boss's runback is at most 120 units.
- **H8 Fair hazards.** Every lethal hazard or trap shows a tell that can be read from at least 6 units away, or has a safe first encounter, before it can kill.
- **H9 Power cap.** Starting-region tier: weapons at most +3, healing at most 3 + 4 Thimble charges, and no item stronger than the gate boss's drop.
- **H10 Sheets agree.** Every entity has the same ID, square and elevation in every sheet that lists it.
- **H11 Boundaries.** Nothing in a slice sits outside its squares. The outer edge of the surface is a natural barrier (sea, sea cliffs, mountains, briar), never an invisible wall.
- **H12 Length.** S1 and S2 are at most 2,500 words each; S3-S6 at most 3,000 each, not counting fenced blocks.
- **H13 The hook.** The reveal (the moment the lift doors open onto the surface) shows the player at least 5 distinct features of the land at once, including the gate on the north ridge, and the surface keeps pulling them outward: every place they stand shows them somewhere new to go.

- **H14 Explorable architecture, never literal objects (user ruling).** Craft is a building material, not a monument. Craft materials build real architecture, the way the user's castle 187 (CAST.md) turns cork-and-plaster slate, balsa timber, copper caps and a gear turret into a castle you climb. They are never a literal giant object set into the land. A giant needle, pin, pair of scissors, cage, tin can, spool, thimble, button or candle standing in the landscape is banned as a structure or landmark, however big or "cool" it looks: you can only walk past it.
  - **Explorable.** Every structure taller than 6 units, every sheet-6 structure the player can see from more than 50 away, and every landmark must offer at least three of the following. Its sheet-6 row lists which, with IDs.
    - (a) an interior or a route through it;
    - (b) a climb on it at doll scale: stairs, ledges you can jump up (0.6 or less), ladders, catwalks;
    - (c) a hidden secret in or on it;
    - (d) a reward that pays for the climb;
    - (e) a vantage with a vista entry;
    - (f) a shortcut or a link to the route.
  - **Used, not displayed.** A recognisable craft object may appear only where the player uses it as part of the architecture, for example a spool as a winch drum, a pin as a bridge's rail or a button as a hatch. It is never a monument.

## Area-wide rules (added by the coordinator after round 1, from upheld fixes; every lane follows them)

- **RW. Resin water.** All water in the area is poured resin, and it follows one rule everywhere: lake, river, sea, pools and falls.
  - **Shallow resin (1.0 deep or less):** uncured and tacky. The doll wades at 3 u/s and cannot roll or sprint. Standing still for 3 s glues the feet, and one tug frees them. Tell: a glossy skin with slow drifting bubbles.
  - **Deep resin (over 1.0 deep):** the doll sinks and is gripped. It has 3 s to reach shallow resin or solid ground; after that, the resin sets around it, which is death. Tell: a darker, mirror-still surface where no bottom shows, always edged by a pale shallow rim at least 2 wide where the player approaches.
  - **Falls:** resin never cushions. A fall into resin takes normal fall damage (Scale table), and landing in deep resin also starts the 3 s rule. A pool meant as a safe landing must be shallow over a felt bed, with the fall kept at 3.0 or less.
  - **Motion:** uncured resin creeps, it does not flow like water. A river or weir drags at most 1 u/s toward the lip, readable from drifting debris. Surf and swell are only the crinkled cellophane surface moving in the wind, a visual and never a force. There is no tide, no swimming, no soaking and no drowning in the water sense.
- **WT. Tallow-Torch Watcher tell.** The candle flare always means the alarm and nothing else. It lasts 1.0 s, wakes allies within 15, and a hit during the flare staggers the Watcher. Hook and sweep attacks never use the flare. They have their own physical wind-up: the staff drawn back over the shoulder for 0.8 s before a sweep, or levelled forward for 0.6 s before a pull. Elite and field-boss Watchers keep the same grammar.
- **LR. The landmark roster (one explorable architecture family per quarter, no family repeating (L53), all under H14).** The four landmarks are the surface's far skyline, and every vista sheet uses these names. Each is real architecture built from craft materials, explorable inside, on and around it. The squares are fixed; the forms are the lanes' to design.

| Quarter | Square | Landmark family | Far read | Must offer |
|---|---|---|---|---|
| S6 | C1-E2 | **the gate fortress**: curtain wall, ramparts, gatehouse, keep and a tall belfry tower (top 400 or higher), all climbable architecture; no cage crown, no needle | a long crenellated wall with one tall broken belfry | rampart walks, the belfry climb, a secret, the gate-boss approach |
| S5 | J2 | **the Castle of the Needle Keep** (user structure 187, CAST.md): a vertical cluster of crumbling slate spires | jagged spires, copper caps | the parapet climb, the beam-walk, the relic, interiors |
| S3 | G8 | **a ruined viaduct or aqueduct** striding across the highland: arcades of corrugated-card arches on plaster-and-cork piers, a timber deck and broken spans | a long, horizontal line of arches | walk the deck, climb through the piers, gaps to jump on optional routes, a secret in a pier, a vantage at the high end |
| S4 | L9 | **a drowned abbey on stilts**: a cloister, chapter house and broken tower on felt-clay piles in the resin lake, joined by boardwalks | a low clustered roofline on the water with one broken tower | boardwalks, roofs and walkways, a flooded crypt (shallow resin), a secret, a vantage |

  - Every other tall structure (lift house, watchtowers, mills, lighthouses) follows H14 too, and no two neighbours share a family (L53).
  - The old single giant needle, the shears, the lake pin and the bell cage are withdrawn by user ruling. Story threads that relied on them are rewritten through the architecture, such as the bells taken from belfries across the land by the carrion of the north ridge.

## Design lessons (from the A1S lessons)

- **Neighbours differ (L53):** no two neighbouring landmarks, towers or buildings share the same silhouette, crown, height or archetype. Vary structure, storeys, roofs and damage on purpose.
- **Damage keeps the defining form (L62):** a ruin stays recognisable. Localise the damage and keep the shape that says what the thing was.
- **Ground is not a mat (L63):** pools, tar spills, ash patches and damp ground feather into the ground around them. No flat dark disc with a hard edge.
- **Opened layers show real construction (L40):** where a surface is torn or broken, plan what shows behind it (fluting behind torn card, laths under a roof, stuffing under burlap), never a black void.
- **Proxies are not the build (L67):** renders show how the plan reads, but they are not the level. Anything only a 3D build can prove stays unverified.

## Material vocabulary (the DarkCraft texture library, 82 materials)

ash_soot_charcoal, balsa_wood_pale, bark_twig_dried, batting_polyester, beeswax_dripped, brass_zipper_teeth, burlap_bleached_grey, burlap_coarse_tan, button_plastic_glossy, canvas_weathered_grey, cardboard_charred_black, cardboard_wet_moldy, cardstock_white_folded, cellophane_ice_crinkled, cheesecloth_rotted_grey, clay_earthenware_cracked, clay_skull_unglazed, cobweb_filament, corduroy_olive_ribbed, cork_rubble, corrugated_cardboard_torn, corrugated_fluting_exposed, cotton_ball_white, cotton_calico_floral, cotton_plaid_yellow, cotton_printed_faded_blue, crochet_yarn_multicolour, denim_frayed_blue, embers_glowing, enamel_crimson_chipped, felt_pressed_green, felt_pressed_grey, felt_shingle_navy, felt_shingle_terracotta, felt_suede_tan, fiberfill_polyester, flagstone_paper_scored, foam_degraded_yellow, foil_aluminum_crinkled, gold_leaf_flaking, hessian_heavy_rough, iron_rusted, knit_cable_grey, knit_rib_chunky_sage, kraft_cardboard_clean, kraft_paper_singed, lace_antique_torn, linen_twill_ivory, masonry_split_face, matchstick_charred, moss_lichen_dried, mud_wet, muslin_bleached_frayed, newsprint_peeling, origami_paper_green, origami_paper_yellow, paper_crumpled_white, paper_pulp_waterlogged, papier_mache_bark, parchment_path_crumpled, patina_copper_verdigris, pin_safety_nickel, plaster_rock_cliff, pompom_yarn, quilt_fabric_stained, rope_jute_twine, soil_loam_dry, steel_galvanized_corrugated, steel_needle_polished, straw_dry, tape_masking, tar_enamel_black, thread_cotton_fine, tin_can_ridged, tin_zinc_corroded, water_dark_reflective, water_swamp_murky, wax_paraffin_clear, wire_baling_singed, wool_herringbone_green, wool_roving_needlefelt, yarn_acrylic_unraveled

Note: names like `soil_loam_dry`, `mud_wet` and `water_dark_reflective` are craft stand-ins (dyed sawdust flock, tinted gloss medium, poured resin). Plan them as the craft material they really are, and say which.

## The layout

**S1, the Underground** (local grid). 120 x 120 units: columns A-L, rows 1-12, with 10-unit squares, labelled by local square ("S1 C7"). Ground lies about -230 to -170. It sits deep beneath the surface's south-west.

**S2, the Lift** (local grid). The bottom landing and shaft footprint are 80 x 80 units: columns A-H, rows 1-8, with 10-unit squares. The ride rises 220 units, from -180 to +40, and comes out at the surface inside a lift house that S2 designs, standing in surface square D10.

**The surface** (S3-S6, a shared grid). 1,600 x 1,200 units: columns A-P (west to east), rows 1-12 (north to south), with 100-unit squares ("D10"). North is up.

| | A-H | I-P |
|---|---|---|
| **rows 1-6** | S6 | S5 |
| **rows 7-12** | S3 | S4 |

**The shape of the land (all lanes know this much).**
- **South-west (S3):** a high, rolling highland where the lift house stands on a rise at D10 (+40), with a wide view north and east.
- **South-east (S4):** low ground falling to a great lake and sea coast. The lake meets the river at K6/K7.
- **North-east (S5):** forested hills and gorges climbing to the eastern mountains.
- **North-west (S6):** a windswept ridge rising north to the gate, a colossal fortress or wall-gate on the north edge around C1-E2, the area's great landmark (top at +400 or higher). Beyond it lies the next area, and the pain.
- **The middle:** the four quarters meet in a low crossroads basin at H6/I7 (about +22 to +28).
- **The edges:** the south edge is sea cliffs and shore; the west edge is mountains and sea; the east edge is coast; the north edge is a mountain wall, broken only by the gate.

**The critical path:** S1 (wake) -> P1 -> S2 (lift) -> P2 (lift-house door, D10) -> S3 -> north across border B36 at C7/D7 -> S6 -> the gate boss -> O1 (D1, the onward exit, sealed until the gate boss dies). S4 and S5 are optional, but they must be worth going to.

**Contracts between slices** (also in `tools/layout.json`, which the checker reads):
- **P1:** S1 north edge F1 at -180, to S2 south edge D8 at -180, width >= 3.
- **P2:** the S2 lift-house door opens into surface square D10 at +40. S3 marks the lift house's footprint (at most 50 x 50 units, at the centre of D10) with `x` and builds nothing there. S2 designs the house and its door, facing north-east.
- **O1:** S6 north edge D1, the gate passage.
- **Border profiles** (elevation of the border squares on each side, within 3 units, and whether the border is open, a cliff or water):

| border | squares | profile |
|---|---|---|
| B36: S3 north / S6 south | A..H on rows 7 / 6 | A cliff 90; B open 70; C open 55; D open 50; E open 42; F open 35; G open 28; H open 24 |
| B34: S3 east / S4 west | rows 7..12 on cols H / I | 7 open 22; 8 open 18; 9 open 14; 10 cliff 45 / 4; 11 cliff 55 / 0; 12 cliff 60 / 0 |
| B45: S4 north / S5 south | I..P on rows 7 / 6 | I open 22; J open 18; K water 0 (the river mouth); L open 20; M cliff 25 / 60; N open 30; O open 26; P open 12 |
| B56: S6 east / S5 west | rows 1..6 on cols H / I | 1 cliff 180; 2 cliff 150 / 120; 3 open 100 (high pass); 4 open 70; 5 open 45; 6 open 28 |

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

- ```` ```map ````: northmost line first, **S1 24 x 24** characters (1 char = 5 units), **S2 16 x 16** (5 units), **S3-S6 32 x 24** (1 char = 25 units, 4 x 4 per square). Reserved characters:
  `.` walkable ground · `#` impassable solid · `_` drop or chasm · `~` water · `=` bridge or boardwalk · `^` stairs or ramp · `H` ladder or lift shaft · `D` door or gate · `o` roofed building or interior · `E` enemy · `T` trap or hazard · `$` item · `?` secret or hidden path · `>` port on the slice edge · `x` lift landing or lift house · `@` wake point (S1) · `+` pin cushion · `N` friendly NPC · `b` field boss or tutorial elite arena · `B` gate boss arena (S6) · `L` landmark footprint · `O` optional dungeon entrance (one per surface quarter).
  You may add up to 6 more lowercase characters (not b, o or x), defined in a legend.
- ```` ```elev ````: one integer per grid square (S1 12 x 12, S2 8 x 8, S3-S6 8 wide x 6 high), northmost row first: the ground elevation of the main walkable surface.
- ```` ```ports ````: one line per contract your slice touches: `ID | square | edge | elev | width`.
- ```` ```metrics ````: `key: number` lines. Your brief names the required keys. Distances are walking distances in units.
- ```` ```prompt ````: under Sketches, 90-130 words in plain visual words (no IDs): the slice's key view exactly as planned, rendered with an image model before every judging round.

### IDs (prefix every ID with your slice, for example `S3.R04`)

R route station · E enemy placement · ET enemy type · I item · H hazard or trap · A structure · Q secret or side route · V sightline or vista · C cross-section · K sketch · M material entry · D dressing or story beat. Table columns that hold squares must have "square" in their header.

Route table columns: `ID | square | elev | what happens | beat (danger / rest / reveal / teach / test / twist) | leg distance | cumulative distance`.
