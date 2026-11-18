# DarkCraft, Area 1 (v2): the bible

Every lane, auditor and judge reads this file. It holds no slice content.

## The world

DarkCraft is a dark, slow, punishing action RPG in the FromSoftware tradition. You play a cloth doll knight 1.2 units tall, stitched from burlap and with button eyes, in a vast handmade world its makers abandoned. Everything is made from real arts-and-crafts materials at colossal scale: the ground, cliffs, caverns, rivers, buildings, creatures and weapons, from corrugated-cardboard cliffs and papier-mache vaults to felt and burlap floors, resin and cellophane water, wax, tin, wire, thread, pins and bone-white clay. The craft material is the land itself, never a costume over realistic rock or soil, and it is grand and imposing, like Elden Ring, never a tabletop miniature. The makers are long gone and what they made has gone feral. The game is grounded, heavy and dangerous, never cute, but it can be achingly beautiful. The doll rests, levels up and respawns at pin cushions; dying drops its carried thread where it fell, and resting brings ordinary enemies back. **This first area is the playable demo, and it sells the game to investors.** It lies entirely underground. You wake deep in cramped, oppressive dark and fight your way up through six slices, each a different, top-tier underground experience with its own signature moment: vast caverns, a resin sea, a colossal vertical climb, a buried belfry and its lord. Then a long lift ride carries you up through the earth, and its doors open onto a vast, green, vibrant world the size of Limgrave. The demo ends there, on that view: a cliffhanger that shows what the full game could open up to. The player never walks out into that world, so the reveal must be breathtaking, and everything before it must be equally impressive.

## Core rules of play (shared defaults)

- **Pin cushion:** rest, refill healing, level up and set respawn. There is no fast travel in the demo. Ordinary enemies respawn on rest; bosses do not.
- **Thread:** both currency and experience. On death it drops as a tangle where you fell, and is lost if you die again before reaching it. After a lethal fall or sinking, the tangle lies on the last solid ground the doll stood on.
- **Mending Thimble:** the healing flask. It starts with 3 charges. **Thimble Seeds** add +1 charge each; there are at most 3 in the area, one each in S2, S3 and S4.
- **Steel Pins:** the weapon upgrade material. The cap in this area is +3.
- **Thread Veil:** a curtain of grey tangled thread across a boss doorway that closes behind you. Mini-bosses in the open have no veil.
- **No mount in this area.** A straight run of the critical path takes about 12 minutes; exploring the demo fully takes 60-90 minutes.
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

- **H1 Scale.** Everything follows the scale table. The world is grand: caverns, cliffs, shafts and ruins are tens to hundreds of units tall against the 1.2-unit doll. Every slice from S2 on has at least one space whose height or drop is 100 units or more.
- **H2 Craft land.** Every surface in the Materials sheet is a material from the vocabulary below or from the shared styles. The land itself is craft. Realistic rock, soil, grass, timber or water with a craft skin is banned.
- **H3 Tone.** The underground is dark but never monotonous: each slice has its own light (amber resin glow, candle and tallow, glow-felt, a daylight shaft) and its own palette within the shared one. Green grows only where daylight leaks in, more of it the closer you are to the top. The reveal is green and vibrant (a user ruling). Never cute: no cheerful toy-shop palette, no smiling or cartoon faces, no jokes in item text. Beauty is allowed and wanted (awe, melancholy, scale, light), but never sweetness.
- **H4 Route integrity.** The critical path runs unbroken from the wake point (S1) through S2-S5 to the lift (S6) and up to the lift-house doors, with no jump required. Every port matches its contract.
- **H5 Pin cushions.** S1 1-2, S2-S4 1-3 each, S5 1-2, S6 0-1, for an area total of 6-12. No two pin cushions are closer than 60 units of walking.
- **H6 Cast.** Ordinary enemies and the area boss come from CAST.md. There are 1-3 friendly NPCs in the area, one of them in S2. There is exactly one tutorial elite (S1), exactly one mini-boss in each of S3 and S4 (the lane's own design or an elite variant of a cast figure; the two must not resemble each other or the elite), and exactly one area boss in S5: the Guano-Belfry Carrion Lord, guarding the lift. S2 may hold one optional elite.
- **H7 Runbacks.** From the nearest pin cushion to the area boss's Thread Veil is a walk of at most 45 units, with no forced combat, no drop over 3.0 and no trap. Each mini-boss's runback is at most 90 units.
- **H8 Fair hazards.** Every lethal hazard or trap shows a tell that can be read from at least 6 units away, or has a safe first encounter, before it can kill.
- **H9 Power cap.** Demo tier: weapons at most +3, healing at most 3 + 3 Thimble charges, and no item stronger than the area boss's drop.
- **H10 Sheets agree.** Every entity has the same ID, square and elevation in every sheet that lists it.
- **H11 Boundaries.** Nothing in a slice sits outside its squares. Cavern edges are natural barriers (rock, roots, chasms, resin), never invisible walls.
- **H12 Length.** S1-S5 are at most 3,000 words each and S6 at most 2,500, not counting fenced blocks.
- **H13 Top tier, every slice.**
  - **(a) The reveal.** At the top of the lift, the doors open on a vast green world showing at least 5 distinct features at once, and the demo ends there on a cliffhanger.
  - **(b) Every slice must sell the game.** It names one signature set piece the player would describe to a friend (the first row of sheet 13, marked SIGNATURE). It has one grand underground vista (sheet 4). It adds one mechanic, enemy behaviour or traversal twist that no other slice uses.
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
- **LR. The landmark roster (one explorable architecture family per slice, no family repeating (L53), all under H14).** Each slice's landmark is real architecture built from craft materials and explored inside, on and around it. The forms are the lanes' to design.

| Slice | Landmark family | Far read |
|---|---|---|
| S1 | the Amber Fall: a natural resin fall the route spirals around (a natural landmark) | a tall glowing amber column in the dark |
| S2 | a buried makers' village carved into a cavern wall: terraced houses, stairs, bridges, under a ceiling of glow-felt | a lit cliff of windows and terraces |
| S3 | a stilt town over the resin sea: houses, boathouses and walkways on felt-clay piles | a low cluster of roofs and lamps on the dark water |
| S4 | the Castle of the Needle Keep (user structure 187, CAST.md), rising in a colossal vertical shaft-cavern | jagged slate spires climbing into the dark |
| S5 | the Sunken Belfry: a buried cathedral district of terracotta roofs and broken bell towers, the Carrion Lord's roost | bell towers and fallen roofs under a cavern vault |
| S6 | the lift house at the top; the reveal shows, far off, a gate fortress with a broken belfry, a ruined viaduct, a drowned abbey on stilts in a lake, forests and mountains of torn card, all architecture and land, no giant objects | the vast green world |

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

All six slices are underground, each on its own local grid labelled by local square ("S3 C5"). North is up. Every slice climbs, so the area rises from the wake point at about -600 to the lift house at +40.

| Slice | Name and purpose | Grid | Ground (about) |
|---|---|---|---|
| S1 | **The Wake.** You wake in cramped dark; the tutorial and the tutorial elite. | 120 x 120: A-L, rows 1-12, 10-unit squares | -620 to -570 |
| S2 | **The Felt Hollows.** The first vast cavern and the first breath of wonder: a buried makers' village, the first NPC, the first Thimble Seed. | 320 x 320: A-H, rows 1-8, 40-unit squares | -600 to -520 |
| S3 | **The Resin Sea.** A dark underground lake of uncured resin, a stilt town and the first mini-boss. | 320 x 320: A-H, rows 1-8, 40-unit squares | -570 to -490 |
| S4 | **The Needle Keep Shaft.** A colossal vertical cavern climbed by way of the user's castle 187, and the second mini-boss. | 320 x 320: A-H, rows 1-8, 40-unit squares | -500 to -370 (the climb) |
| S5 | **The Sunken Belfry.** The Carrion Lord's buried cathedral district, its gauntlet and the area-boss fight that guards the lift. | 320 x 320: A-H, rows 1-8, 40-unit squares | -390 to -350 |
| S6 | **The Lift and the Reveal.** The base hall, the long ride up (an experience in itself), the lift house, and the doors opening on the vast green world. The demo ends there. | 80 x 80: A-H, rows 1-8, 10-unit squares | -360 base; the ride rises 400 to +40 |

**The critical path:** S1 (wake) -> P1 -> S2 -> P2 -> S3 -> P3 -> S4 -> P4 -> S5 -> the area boss -> P5 (opened when the boss dies) -> S6 -> the ride -> the lift-house doors -> the reveal (the end of the demo).

**Contracts between slices** (also in `tools/layout.json`, which the checker reads; every port is at least 3 wide):

| Port | From | To | Elevation |
|---|---|---|---|
| P1 | S1 north edge F1 | S2 south edge D8 | -580 |
| P2 | S2 east edge H4 | S3 west edge A4 | -540 |
| P3 | S3 north edge E1 | S4 south edge D8 | -500 |
| P4 | S4 north edge E1 | S5 south edge D8 | -380 |
| P5 | S5 north edge D1 | S6 south edge D8 | -360 |

Each lane knows only its own two ports, the elevation at each, and what the slices either side are called and for. It does not know their contents.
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

- ```` ```map ````: northmost line first, **S1 24 x 24** characters (1 char = 5 units, 2 x 2 per square), **S2-S5 32 x 32** (1 char = 10 units, 4 x 4 per square), **S6 16 x 16** (1 char = 5 units, 2 x 2 per square). Reserved characters:
  `.` walkable ground · `#` impassable solid · `_` drop or chasm · `~` water · `=` bridge or boardwalk · `^` stairs or ramp · `H` ladder or lift shaft · `D` door or gate · `o` roofed building or interior · `E` enemy · `T` trap or hazard · `$` item · `?` secret or hidden path · `>` port on the slice edge · `x` lift landing or lift house · `@` wake point (S1) · `+` pin cushion · `N` friendly NPC · `b` tutorial elite or mini-boss arena · `B` area boss arena (S5) · `L` landmark footprint · `O` optional side area entrance.
  You may add up to 6 more lowercase characters (not b, o or x), defined in a legend.
- ```` ```elev ````: one integer per grid square (S1 12 x 12, S2-S5 8 x 8, S6 8 x 8), northmost row first: the ground elevation of the main walkable surface.
- ```` ```ports ````: one line per contract your slice touches: `ID | square | edge | elev | width`.
- ```` ```metrics ````: `key: number` lines. Your brief names the required keys. Distances are walking distances in units.
- ```` ```prompt ````: under Sketches, 90-130 words in plain visual words (no IDs): the slice's key view exactly as planned, rendered with an image model before every judging round.

### IDs (prefix every ID with your slice, for example `S3.R04`)

R route station · E enemy placement · ET enemy type · I item · H hazard or trap · A structure · Q secret or side route · V sightline or vista · C cross-section · K sketch · M material entry · D dressing or story beat. Table columns that hold squares must have "square" in their header.

Route table columns: `ID | square | elev | what happens | beat (danger / rest / reveal / teach / test / twist) | leg distance | cumulative distance`.
