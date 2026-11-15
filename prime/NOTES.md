# World Planner: working notes (resume here)

**What it is:** a Rust + Bevy 0.20 voxel world-building engine for the user's FromSoft-style game.
- Enshrouded-style building tools, scaled up.
- PS4-firm quality.
- Never-ending mandate.
- Memory: `feedback-worldplanner-mandate`.

**Build and run:**
- `~/.cargo/bin/cargo build`; the dev profile is opt-level 3.
- Interactive: `target/debug/worldplanner.exe`.
- Progress shots without stealing focus: `worldplanner.exe --shots shots/<name>`, which writes vista, cliff, ground, lake and builder PNGs, then exits.

## Modules (src/)
| File | Contents |
|---|---|
| `voxel.rs` | 0.5 m voxels in 32^3 chunks; `Vox { mat, den }`; materials (terrain 1-8, 9 = water UI only, building 10-19); DDA raycast; WPV1 RLE save |
| `noise.rs` | Gradient noise, fBm, ridged, Voronoi 2D/3D, tileable variants |
| `worldgen.rs` | Warped base forms, particle hydraulic erosion, slope/flow/deposit materials, fractured cliffs (strata ledges, slab Voronoi, cracks), boulders, floating-voxel removal |
| `textures.rs` | Procedural PBR texture arrays: 18 layers at 512 px, albedo+roughness and normal+AO+height, mips, aniso 16 |
| `shaders/voxel.wesl` | Triplanar shader with whiteout normals; terrain uses 8 weights (col.xyzw, uv, uv_b) height-blended top 3; building uses layer in uv.x |
| `mesher.rs` | Surface nets (terrain) and AO cubes (building) |
| `grass.rs` | Blade meshes per chunk |
| `backdrop.rs` | Far mountain ring out to 3 km |
| `water.rs` | Cellular-automaton water (fall, spread, springs, drains, lakes) and smooth surface mesher |
| `shaders/water.wesl` | Waves, depth colour, foam |
| `splash.rs` | Droplet particles |
| `stamp.rs` | Shape catalogue rows (1M, 2M, 4M, roofs, terrain, water); `apply` / `footprint` / `anchor_for` |
| `ui.rs` | HUD, hotbar, material column, Tab picker |
| `state.rs` | Shared resources and components |
| `shots.rs` | `--shots` capture runner |
| `player.rs` | AABB collision; fly / walk / noclip |

**Bevy 0.20 gotchas:**
- Shaders are WESL: `import bevy_pbr::render::...` and `@group(constants::MATERIAL_BIND_GROUP)`.
- The camera needs `AtmosphereSettings` before the sky draws.
- The edition 2024 keyword `gen` is reserved.
- Events are called Messages (`MessageWriter<AppExit>`).
- `CursorOptions` is its own component.
- Systems take at most 16 parameters; bundle the rest with `SystemParam`.

## Done
- Terrain v2 (erosion, fractured cliffs, materials, boulders, floating removal), textures v2, grass, horizon backdrop.
- Water: simulation, lakes, generated spring and stream, splashes (round sprites), swimming, underwater fog.
  - The surface is now SURFACE NETS over the water-level field (solids borrow neighbour levels), giving smooth falls and pools.
- UI fixes: wheel accumulation and focus gating.
- Sky Studio (`sky.rs`, `shaders/sky.wesl`):
  - K toggles it; 2 layers (clouds, tint) on a 9 km dome; paint, erase, palette, brush size and strength.
  - Arrow keys move the sun; Shift+D toggles drift; F5/F9 save/load PNGs in worlds/.
  - The dome Material needs `cull_mode` None.
- Caves (`caves.rs` plus the CAVES catalogue row):
  - cave blob and chamber (smooth carve)
  - path tools (natural, mine, crypt-lined, great vault): two clicks that chain; Q+wheel pushes the end deeper
  - lining only replaces solid rock
- Shots mode demo carves a crypt into the spawn cliff (shots only) and adds a crypt view.

## Streaming (DONE, 2026-11-01)
- `WORLD_SIZE` is 1024 m, `WORLD_HEIGHT` 128 m and `STREAM_RADIUS` 10 chunks; all are consts in main.rs.
- `worldgen::Gen` (an Arc in `streaming::GenRes`) builds a 1 m global heightfield and erodes it; `gen_chunk(key)` is deterministic per chunk.
- `World.base` is the Gen fallback: `get()` of an unloaded chunk uses `gen.sample` (a cheap grid); `set()` generates a missing chunk first; `World.edited` is never unloaded.
- streaming.rs:
  - `stream_chunks` (async generation, unload beyond R+2)
  - `mesh_chunks` (async meshing, version-checked)
  - `lod_visibility` (32 m low-detail tiles plus lake planes as children; hidden when their 4 columns are complete)
  - `grass_visibility` (80 m)
- Perf: about 57 fps once loaded (1600x900, all effects). The water sim is budgeted to 12k cells per tick; films under level 14 soak away; spreading needs a difference of 4.
- `perf_log` writes an fps / chunks / water line every 2 s to the log.
- Gotcha: `gen` is reserved in edition 2024; use `wgen`.

## Builder features (DONE, 2026-11-01)
- **Level save/load:**
  - F5 saves worlds/: world.wpv (edited chunks), water.wpw, pawns.txt, lights.txt, sky PNGs
  - F9 loads it all back (the `level_io` system)
- **Blueprints** (`blueprint.rs`, the SELECT row):
  - select a box, then Ctrl+C / Ctrl+X / Del; Ctrl+S saves to blueprints/bp_NNN.wbp
  - Paste shows a ghost; R rotates, M mirrors, [ ] cycles the library
  - carve blueprints write air too
- **Kits** (`kits.rs`, the KITS row): watchtower, curtain wall, gatehouse, crypt chamber (carves), hut, bridge, chapel, graveyard
  - `ruin()` (noise loss toward the top, plus rubble piles)
  - `moss()` (creeping up the base)
- **Lights** (`lights.rs`, the LIGHTS row): torch, brazier, lantern, candles
  - emissive flame plus a flickering PointLight
  - walls mount, floors stand; RMB removes
- **Kits** (14): plus keep, cathedral, catacomb junction, mine entrance, cliff stair, palisade
  - `blueprint::KEEP` (mat 255) means "don't write": carved kits cut exact shapes
- **Grounded kits** (`Blueprint::paste_grounded`, cut and fill):
  - base = 70th-percentile ground height under the footprint (one boulder doesn't lift a building)
  - terrain above the base inside the box is cut; rubble foundation under the kit's footing (its y=0 solids); open parts terraced with the local soil
  - carve kits (catacomb, mine, cliff stair) and clipboard pastes stay exact
  - `ground_y` = nearest surface (climbs out of solid or drops through air), so roofs/overhangs above don't catch it; `surface_m` = interpolated iso height (props sit on it, the Prop tool too)
- **Village (scatter)** (15th KITS entry): one click lays a hamlet around the aim point
  - 5-7 buildings on a jittered ring (16-26 m), doors turned to the square (hut door is blueprint +z, chapel/graveyard -z)
  - footprints never overlap (pushed out along the spoke); sometimes a chapel or graveyard
  - well in the square, two banners, barrels/crates/sacks beside the hut doors; buildings are one undo step (props are not in undo; RMB with a prop tool removes them)
- **Unique houses** (`kits::village_house(seed)`): size, 1-2 storeys (upper jettied), plaster/brick/rubble walls, timber frame, tile/slate roof at 45 deg or steep, windows, chimney, ruin amount all per seed; door always blueprint +z near the middle. The "Village Hut" kit rolls a new seed after every placement.
- **Village lanes:** after the houses, `caves::road_with(.., surface 2)` grades an earthen square (a == b gives a disc, r 5 m) and a 1.8 m dirt lane from every door to the square's edge; props come last, on the final ground.
- **Ruins never float:** `ruin()` ends with `drop_floating()` (BFS from the bottom layer, face connectivity); test `kits::tests::ruined_kits_have_no_floating_voxels`.
- **Tests:** `cargo test --bin worldplanner` (blueprint cut-and-fill undo is exact, no gap under floors, no floating kit voxels).
- **`--demo`**: builds the shots demo scene but stays interactive (no ShotPlan). Play copy for the user: `D:/WorldPlanner_play/` (play.bat, play_demo.bat, worldplanner.exe) - refresh it by copying target/debug/worldplanner.exe when the user isn't running it.
- **Helper lanes (2026-11-01):** two agents work in copies `D:/WorldPlanner_lanes/mesh` (chamfered building edges, mesher.rs building()) and `/fog` (fog zones: fog.rs + hooks in stamp/state/main/sky/ui); `/base` = the snapshot they forked from. Merge each changed file with `git merge-file <main> <base> <lane>`; new files copy over. Each lane writes LANE_REPORT.md.
- **Click-and-drag building** (Build/Roof/Terrain kinds): press, drag, release - the stamp tiles the dragged box (plus wheel = extra layers upward) as one undo step; RMB drag removes, P + drag paints, the other button cancels. Stairs, roof slopes, stepped walls and ramps lay a straight flight that turns to climb the way you drag (drag down onto lower ground = descending); stairs/ramps get Cube/TerrainCube fill so the flight is solid. Preview = union ghost (box outline above 60k voxels). drag_cells/rise_axis/flight_fill in main.rs, tests drag_tests.
- **Sculpt brushes** (src/brushes.rs, BRUSHES row, Kind::Brush): Raise/Dig (density spray in a soft ball), Flatten (to the stroke's start plane), Smooth (27-voxel relax), Paint/Swap Ground. Hold to apply (0.07 s ticks, smooth 0.12 s), one undo Step per stroke, RMB = opposite; wheel radius 0.5-8 m, Alt+wheel strength, Ctrl+wheel material. Buildings untouched.
- **Shots guard:** a minimized capture window rendered 1x1 PNGs (p38): run_shots restores the window (set_minimized(false)) and re-shoots any file under 4 KB (up to 4 tries).
- **EverAfter merge (2026-11-01):** user's other Bevy 0.20.1 app at D:/EverAfter_Builder/Source (ea_voxel, ea_ruin, ea_editor, ea_materials, ea_water). World Planner is the base; bring its TOOLS (ruin toolkit, brushes, egui panels/history/layers/browser, notes + AI-fix export, video), skip its redundant building blocks/props/water/camera. Downloads approved: rapier3d 0.36, bevy_egui 0.43 (+deps).
- **Tools panel** (src/panel.rs, egui via bevy_egui 0.43, window anchored top-left): Browser (search all catalogue entries, right-click favourite, recents; worlds/editor_prefs.txt), Changes (undo steps newest-first with id/label, AI note + done tick, go = fly there keeping the view direction, undo to = step_history until that id is undone), brush sliders, Export notes for AI (notes/ai_notes_<t>.md + view_<t>.png). Esc frees the mouse to use it; PanelState.rects stop a panel click from grabbing; PanelState.kb (typing) stands down tool_keys/move_player. Step has id/label/note/done; Step::labeled at every push site; panel::number_steps numbers bare pushes.
- **Fog zones** (src/fog.rs, merged from the fog lane 2026-11-01): ATMOSPHERE row (Valley Mist, Crypt Haze, Swamp Fog, Ash Cloud), 64x32x64 procedural density textures with wind drift, fogs.txt save/load, DemoFogs in the shots demo. Bevy 0.20.1 stock volumetric fog DOES work; it was invisible because density was ~30x too low. FogPlugin swaps Bevy's embedded volumetric_fog.wesl for src/shaders/fog_volumetric.wesl (generated by tools/make_fog_shader.py from the stock shader: per-sample sky ambient so no hard box, two-tap self-shadow, lit beyond the cascades) - re-run the generator after any Bevy upgrade. fog::sync owns camera VolumetricFog while zones exist; V only toggles the follow volume. Crypt haze not visible yet (dense core hidden past the corridor bend).
- GOTCHA: cargo prints "failed to remove file worldplanner.exe" when a shots run holds the exe - the OLD binary then runs. Never build while a capture of the same exe is running.
- **Parallax occlusion (POM)** in src/shaders/voxel.wesl: per-pixel relief from each layer's height (normal-array alpha), triplanar (marches every projection with weight > 0.15, using the dominant layer; terrain blend partners reuse its offset), textureSampleGrad with the unoffset coords' gradients (legal in loops, no mip seams), 24..8 steps by angle, fades 14-26 m. relief(layer) = per-layer depth (rock 0.09 m ... snow 0.01). params.y = 1 enables it; WP_NO_POM=1 for A/B shots.
- **Real textures (2026-11-01):** 18 tileable 2k albedos generated with the user's Higgsfield account, model nano_banana_2_1 (2k = 2 credits, 1k = 1.5; the backend rate-limits ~8 concurrent - submit <= 5 per batch). Files assets/textures/src/LNN.png (NN = texture layer: 00 grass, 01 earth, 02 cliff rock, 03 scree, 04 mud, 05 snow, 06 basalt, 07 mossy earth, 08 rubble, 09 castle ashlar, 10 limestone, 11 black timber, 12 oak, 13 brick, 14 plaster, 15 roof tile, 16 slate, 17 moss stone). textures::load_real: decode, resize to N=1024, height = high-passed luminance (box blur N/24, 2-98 percentile stretch), roughness = layer base + grain; procedural gen_px is the fallback for missing files. asset_path() looks in cwd, exe dir, exe/../.. - the play copy needs assets/ copied next to the exe.
- **World::ensure / insert_chunk:** generating a chunk marks it and its loaded neighbours dirty and edited (fixes a latent hole: a `set()` equal to the generated voxel inserted a chunk that never meshed)
- **Props** (`props.rs`, the PROPS row): barrel, crate, hand cart, banner, sack pile, table, bench, well, weapon rack, signpost
  - primitives; yaw = R*90deg plus jitter; RMB removes; saved in props.txt
  - the `level_io` placed-object params are bundled in the `Placed` SystemParam (16-param limit)
- **Water seams fix:** inserting a water chunk marks its 26 neighbour water chunks dirty (`mark_water_neighbours`); otherwise the border meshed against missing water left vertical sheets at chunk edges
- **Lake water in edited chunks:** `Gen::lake_water(key, &chunk)`; the streamer fills edit-created chunks (`water_checked`)
- **Roads** (`caves::road`, the PATHS+CAVES row): graded cut and fill, gravel surface, shoulder blend
- **Roofs:** mesher `roof()` pass, surface nets over tile/slate voxels (no staircases), drawn in ChunkEnts slot 3
- **AutoExposure** on the camera (range -3..6 EV)
- **Markers** (`markers.rs`, the MARKERS row): checkpoint, enemy, elite, boss arena, item, shortcut, fog gate, NPC, note
  - beam plus disc; screen labels via `world_to_viewport`; RMB removes; saved in markers.txt
- **Map View** (O): high top-down camera (`tool.map_mode`/`map_center`/`map_height`); WASD pans, wheel zooms; fog density 0.0002; the player is frozen
- The Update schedule is split into two chained groups (Bevy's tuple limit is 20)
- **Time of day** (Sky Studio T): Dawn / Noon / Dusk / Night presets
  - the sun's illuminance fades below the horizon; a Moon DirectionalLight (9000 lux, cool) takes over
  - `night_ambient` sets GlobalAmbientLight to 7000 at night; fog colour scales with daylight; cloud brightness dims
  - `WP_TIME=night` env var sets the start preset (handy for shots)
- **Light shafts** (V): VolumetricFog on the camera, VolumetricLight on the sun, a FogVolume (260x90x260) following the camera
- GOTCHA: the `AutoExposure` component needs `AutoExposurePlugin` added explicitly (it isn't in DefaultPlugins). Range -3..8, speed 4; day is biased -0.6 EV via `ColorGradingGlobal.exposure`
- **Shots demo** (shots only): crypt corridor with torches, a hamlet of grounded kits with braziers, a graded road, and a scatter village on the first dry gentle site (views `village`, `village_walk`)

## Architecture kit (src/arch/, 2026-11-01 night)
The detail layer that turns voxel blockouts into FromSoft-grade architecture. Pieces are generated meshes rendered with the voxel **building** material, so they share the real textures, POM and lighting. They are saved in `level/arch.txt` (F5/F9), undoable (`Step.arch` / `Step.arch_del` -> `arch::swap`), and RMB removes the piece under the cursor.
- Files:
  - `mod.rs`: defs table `DEFS` (name, short, row, mode, material set, spacing, auto height, build fn), `Piece`, placement (`aim`), preview ghost, spawn and despawn through `commands.queue`, save and load, tests.
  - `mesh.rs` toolkit: chamfered boxes, lathes with flutes, mitred plumb sweeps, free-frame sweeps, tubes, pipes, tori, prisms, hexahedra, frustums, chains, catenaries. Winding is auto-fixed from the normals.
  - `trace.rs`: smart placement reads of the voxel world.
  - `pieces*.rs`: the generators.
  - `demo.rs`: the shots chapter house.
- Modes:

  | Mode | What the user does | What happens |
  |---|---|---|
  | Floor | click | columns auto-reach the ceiling |
  | Wall | click a face | pilaster, buttress, ladder and bookshelf span floor to top |
  | Hang | click a ceiling | piece hangs down |
  | Ground | drag | posts follow the terrain |
  | Line | drag | straight run, follows stairs |
  | Level | drag | horizontal run |
  | Deck | drag | walkway; posts reach the ground |
  | Trim(Floor/Ceiling/Aim/WallTop) | click a wall | follows the wall round the room; stops at doors (an opening whose head is lower than the room's clear height), runs over doors at the ceiling |
  | Top | click a wall top | follows the outline: drop edges only, Douglas-Peucker; closed for tower tops |
  | Room | click a ceiling | the flooded room under it |
  | Opening | click beside a door or window | flood of the air in the wall layer |
  | Corner | click near an edge | nearest outside vertical corner |
- Rows (about 115 pieces): DRESS, RAILINGS, WALL TOPS, TRIMS, FLOORS, CEILINGS, COLUMNS, OPENINGS, TOWER ROOFS, CONNECTORS, CRYPT+CHURCH, VILLAGE, ORNAMENT, CLOTH, FIRE+LIGHT, GROUNDS.
- **Dress Structure** (`dress.rs`, row DRESS, styles Gothic Castle / Cathedral / Village House / Crypt Ruin): one click on any building, one undo step.
  - Floods the building voxels.
  - Finds openings: short bounded passages under a lintel; doors where the inside floor is level with the sill; facing the side with more sky.
  - Finds flat wall tops (not roof tiles or slate), rooms under ceilings, and outside corners.
  - Places the style's pieces:
    - doors: arch + door + torches
    - windows: tracery + stained glass, frames + shutters, or bars
    - tops: battlements, parapets and pinnacles
    - rooms: vaults, beams, chandeliers, checkered floors, candles
    - outside: quoins and a base course
  - `dress_area` dresses every structure in a radius, and roofed houses always get the Village style. The shots demo dresses the village and the hamlet.
  - Every piece supports ruin 0..1 (broken merlons, breaches, missing balusters, snapped beams, torn hems, open doors).
  - Every piece supports a material variant and size.
  - Flames are emissive (vertex colour `.b`) and spawn shadowless PointLights.
- Keys with an ARCH tool selected:
  - wheel turn (15 deg), Ctrl+wheel material, Alt+wheel size
  - `,` / `.` ruin
  - T vary (seed)
  - RMB remove
  - The egui panel has material, ruin, size, turn and vary.
- New texture layers:
  - 18 wrought iron and 19 bronze (metallic in the shader)
  - 20 marble
  - 21 crimson wool and 22 slate-blue wool (cloth)
  - L04 mud, L09 ashlar and L14 plaster were regenerated; the old ones are in `assets/textures/old/`
  - Ashlar tile is 3 m
- Shots views: `arch_court`, `arch_gate`, `arch_graves`, `arch_hall`, `arch_vault`, `arch_tower`, `arch_nave`, `arch_top`, `arch_balus`, `arch_statue`, `village_close`.
- **Kit gallery** (`demo::gallery`, views `gallery_1`-`gallery_4`, `gallery_wall_a`/`gallery_wall_b`, `gallery_end`, `gallery_loggia`, `gallery_top`): a 60 x 20 m plaza.
  - Every piece is laid out by mode: runs in two front rows, floor pieces in three rows, tower tops and corners on nine small towers, openings in the back wall with wall pieces above them, full-height wall pieces on the end wall, hanging pieces in a loggia.
  - Use it to QA new pieces. Test `gallery_places_every_kind` checks it places over 110 pieces; it places 130.
- **Editing**: with an ARCH tool selected, E picks the piece under the cursor (yellow box); change material, ruin or size in the panel, then "Apply to selected" rebuilds it as one undo step. The status line names the hovered piece.
- **Blueprints carry details**: Ctrl+C or Ctrl+X on a selection grabs the pieces inside it (Delete removes them too).
  - Ctrl+S writes `<bp>.wbp.arch.txt` beside the blueprint; `[` and `]` loading reads it back.
  - Paste places the pieces with the blueprint's rotation and mirror (`arch::placed`; test `pasted_details_follow_their_voxels`).
- **Weathering**: `arch::weather` puts moss on upward faces (more with ruin) through vertex alpha. The shader blends it only in the building branch.
- **PROPS+** row: textured barrel, crate, sack pile, table, chair, weapon rack, signpost and hand cart. The demo converts old primitive props with `arch::prop_piece`.
- Wave 9 (`pieces9.rs`):
  - Twisted (Solomonic) Column: a spiral grid surface with a foliate capital.
  - Kneeling Angel: robed, head bowed, three layers of raised feathered wings.
  - Grave Lantern (candle and light), Burial Niches (catacomb loculi, sealed or broken open), Drain Grate, Stocks, Votive Rack (tiered candles), Epitaph Plaque.
  - The gallery has 4 floor rows (the plaza is 23 m deep).
- Wave 10 (`pieces10.rs`):
  - Stone Bridge: Deck mode, walkable floor, parapet colliders, segmental arches, cutwater piers down to the ground samples.
  - Timber Framing (half-timbering along a wall, Trim from the ground), Treasure Chest (lid open when ruined), Iron Cell Door, Weathervane, Ruined Wall (free-standing, yaw-aware collider), Coffin Shelves.
- Ladders taller than 7.5 m get **rest ledges** every 6 m (the user's FromSoft-connector preference: wall ladders with rest ledges, no winding stairs). Each is a cantilevered timber landing beside the ladder, with brackets and a railing on the open sides, and is walkable (`ladder_ledges`, `ledge_centre`; test `long_ladders_get_rest_ledges`).
- Grand Stair (CONNECTORS, Line): wide dressed steps with balustrades both sides, walkable, balustrade colliders.
- Wave 11 (`pieces11.rs`): Knight Statue (great helm, pauldrons, planted greatsword, cloak), Mausoleum (temple with pediment, columns, slate roof, grille; grille open when ruined), Ballista (WALL TOPS), Barred Door (shortcut beam in brackets), Drawbridge (walkable plank deck with chains up over the gate), Portrait (bronze or oak frame, dark canvas).
- Wave 13 (`pieces13.rs`):
  - Cloister Arcade (Line: columns, round arches, spandrels, a string course, a lean-to slate roof; per-column colliders).
  - Oriel Window (Wall: corbelled bay with stained glass and a slate cap).
  - Statue Column (a hooded or knight statue on a 5.5 m column).
  - DUNGEON row: Gallows (walkable platform and steps, nooses), Iron Maiden (open, spiked), Torture Rack.
  - Signal Beacon (pillar with a great fire basket), Grave Mound, and in OVERGROWTH: Fallen Log, Tree Stump.
- **OVERGROWTH** (`pieces12.rs`, texture layer 24 ivy leaves from Higgsfield):
  - Wall Ivy: runners wander up from the wall foot and branch, dense double-sided leaf blades thinning towards the top.
  - Hanging Ivy: strands of leaves drop from the aimed height, longest in the middle.
  - Hanging Roots: tapering roots with forks, for crypts and caves.
  - Fern (arching fronds of leaflets) and Bramble (thorny canes, sparse leaves).
  - The Crypt Ruin and Ruined Manor dress styles (and any dress at ruin above 0.5) put ivy on a few exterior walls.
  - Leaves skip moss weathering.
- Texture layer 25 BURLAP (Higgsfield) covers sacks, the bed's mattress and bolster, the gallows nooses, rack ropes, the ballista string, and rope railing and rope bridge ropes.
- GOTCHA: `Mb.tone` only scales albedo by 0.88-1.12 in the building shader. A piece that must read darker or lighter needs a different texture layer, not a tone change.
- GROUNDS also has Stone Steps (a dressed flight on a slope, Line mode) and Dead Tree (recursive crooked branches and roots).
- **Interior lighting** (helper lane, merged; `src/mesher/sky.rs`): per-vertex sky visibility from 32 rays out to 12 m (escape counts 1; a hit with open sky above counts 0.75).
  - It multiplies only indirect light (diffuse and specular occlusion). Factor 1.0 at visibility 0.6 and up, floor 0.35.
  - Buildings use colour `.r`; terrain uses `uv1.y` (weight 7 is rebuilt in the shader); arch pieces are shaded once in `spawn_now`.
  - `WP_NO_SKYVIS=1` turns it off for A/B shots.
- **Terrain lane** (merged):
  - `caves::carve` and `road_with` now call `World::ensure`. They used to carve against the coarse heightfield when chunks weren't loaded yet; that caused the crypt-mouth rubble.
  - Empty chunks are tracked in `World::empty` and neighbours mesh their faces (`Pad::own`).
  - Anti-tiling (terrain branch): beyond 9 m the main layer blends with a 3.7x, 37-degree-rotated copy; output is unchanged inside 9 m.
  - Neighbour sky refresh: re-mesh within reach of edits (2 per frame), plus `arch/sky_refresh.rs` to respawn nearby pieces.
- Crypt-mouth white wedges: the terrain surface net makes vertices around building voxels (its field counts them as solid). Cells with no terrain corner used to fall back to cliff rock, bright white in sun; now they take the nearest terrain's materials (4^3 search).
- `caves::carve` drops floating terrain bits left in its box (`drop_floaters`; test `floaters_are_dropped`).
- **Export to Unreal** (`src/export.rs`, export lane):
  - F10 exports 120 m around the player to `exports/<UTC>/`; `--export <dir>` builds the demo and exports `spawn` and `chapter_house`, then exits.
  - `map.glb`: terrain, building and roof chunk meshes and arch pieces, one primitive per texture layer, planar UVs scaled by `tile_size`, 64 m tile nodes, PBR materials per layer (base colour only for now), water as a translucent surface.
  - `layout.json`: lights, markers, fog zones (and piece fog gates), spawn and water, with Unreal cm positions alongside.
  - Check a file with `python -I tools/glb_check.py <glb>`; the round-trip test is in export.rs.
  - Unreal: File > Import Into Level with Nanite on. Interchange maps glTF (x, y, z) m to UE (x, z, y) cm. This is untested in UE.
  - Known limits: base colour textures only (no normal maps), one terrain layer per triangle, about 150 MB of PNG copies per export.
- **Crypt-mouth wedges, fixed**: they were holes (sky showing through), not skins. In mesher.rs:
  - `sol()` lets only full-density terrain hide a block face; `end_type` uses `sol`.
  - Terrain pass 1 keeps the vertex on the block side of the face plane in cells touching blocks.
  - Three unit tests cover it. Export also writes `Lxx_n.png` (tangent-space, OpenGL green-up) and `Lxx_orm.png` (glTF ORM); about +100 MB per site.
- **Unreal import**: `tools/ue_import_worldplanner.py` runs in the UE editor's Python with `--export-dir <folder> [--content-path /Game/...] [--level ...] [--nanite] [--dry-run]`.
  - It imports `map.glb` (Interchange, falling back to AssetImportTask) and picks the axis mapping by matching nodes.
  - It spawns PointLights, LocalFogVolumes, TargetPoint markers and a PlayerStart from layout.json.
  - The dry run passes its self-check, but it has NOT been run inside Unreal. From Git Bash use `MSYS_NO_PATHCONV=1`.
- `WP_VIEWS=a,b` (shots.rs) captures only the named views, for quick A/B.
- **Piece browser thumbnails** (`src/thumbs.rs`, thumbs lane):
  - `worldplanner.exe --thumbs <project>/assets/thumbs` stages every non-DRESS piece on a studio plaza (gallery-style tracing for wall, opening, trim, top, room and corner pieces) and writes 192 px PNGs in about 30 s.
  - The Tools panel shows a clickable thumbnail grid for ARCH rows (`pick_entry`), with text tiles for missing PNGs and the hovered piece's mode help.
  - Regenerate after adding pieces, and add new door pieces to `is_door` in `stage()`. Thin trims read weakly at 192 px.
  - DRESS entries get thumbnails too: `stage()` builds a small walled building (door, windows, flat roof), dresses it in the style, and frames the building with all its details (`Staged.extra`).
  - View `builder_<row>` (e.g. `builder_ornament`) captures the builder UI opened on that catalogue row, i.e. the piece browser grid.
- **Arch performance** (`arch/batch.rs`, batch lane):
  - Distance culling is ON: small pieces (under about 1 m or thin) hide beyond 75 m; piece PointLights fade out between 40 and 55 m. Turn off with `WP_ARCHCULL=0`.
  - Static batching (32 m cells, big and small batch meshes, pieces keep `PieceGeo` and drop their own mesh, rebuild budget 4 ms per frame) is OPT-IN with `WP_BATCH=1`. It measured mixed: dense close views 3-31% faster, open far views 4-25% slower, because whole cells enter all 4 shadow cascades.
  - The real cost on big maps is triangles (3-5 M visible at 5k pieces) and lights, not entity count. The next lever is a size-based draw distance per piece.
  - `WP_ARCH_STRESS=k` adds k copies of every piece 260 m out. Each `--shots` view logs a `viewperf` line (fps, entities, meshes, triangles, lights).
- GOTCHA: earlier shots-log fps figures were capped at 60. The capture window is unfocused, and Bevy limits unfocused windows to 60 Hz. Use `WP_NOVSYNC=1` for real frame times.
- **Foundations on slopes** (`arch::ground_piece`, `needs_footing`; test `slopes_get_foundations`): big floor pieces (mausoleum, tombs, statues, columns, crosses, fountain, well and so on) placed on TERRAIN are raised to the uphill ground (the podium is capped at 1.6 m) and get a stone plinth (`Piece::found` metres) down into the slope. It runs in aim() (cached per aimed spot) and in the demo. Built floors are untouched. arch.txt gained an optional 13th field (old saves load with 0).
- **Walkable pieces**: `PieceFloor` surfaces (walkway, rope bridge, stone steps, balcony, lift, hoarding gallery, scaffold decks). `arch::floor_under` snaps the walking player onto them (step up 0.45 m, catch-fall 0.5 m) and counts as grounded for jumping. Test: `decks_and_steps_carry_the_player`.
- Cliff rock brightness target lowered (0.13 to 0.10): cliffs read grey, not bleached white.
- GOTCHA (fixed 2026-11-01): `shots::run_shots` used to run at the end of the Update chain. `camera_follow` snapped the rig back to the player each frame, so streaming and LOD visibility always saw the spawn, and views far from it rendered unhidden coarse LOD tiles over edited ground: phantom hills in the gallery plaza and at other far sites. It now runs right after `camera_follow`, so each view streams its own surroundings. `WP_LOD_DEBUG=1` logs which chunk keeps a near LOD tile visible.
- `WP_HIDE` for A/B shots: terrain, building, roof and lod (streaming.rs); props, markers, arch and overlay (`debug_hide_objects` in main.rs).
- Stained glass also spawns soft tinted PointLights (`Mb.tinted`) so windows throw coloured light inside.
- More DRESS styles: Fortress and Ruined Manor, plus **Dress: Whole Area** (`dress_area` within 35 m of the click, auto style per building).
- **Room furnishing** (`dress::furnish`, every style; test `rooms_are_furnished_by_style`). Wall pieces only go on walls that are solid at 3 points and 2 heights (never over doors or windows).
  - Castle and Fortress rooms get a **room type** by size and seed:
    - castle, big rooms (9 x 4.5 m and up): great hall (carpet, tapestry, banners, long table with six chairs, a 1.3x fireplace on an end wall) or throne room (carpet to a throne on its dais, braziers either side);
    - castle, smaller rooms: library (bookshelves on up to 3 walls, lectern, rug, candles), bedchamber (bed with a chest at its foot, shelf, rug), armoury (weapon racks, shields, table, barrel) or kitchen (cauldron, table, shelf, woodpile, barrel, sacks);
    - fortress: barracks (up to 4 beds, each with a chest), armoury, storeroom (barrels, crates, sacks, a looted chest) or prison (shackles on 3 walls, a gibbet cage, chains).
  - Roofless rooms (`floor_room_clamped`, ground floor only: within 3 m of the structure base, so tower tops inside battlements aren't rooms) also get ruin dressing: rubble, a masonry pile, sometimes a dead tree, pews knocked askew.
  - Cathedral: altar and candelabra at the far end of the long axis, rows of pews facing it (two columns and an aisle carpet when the room is 5.4 m or wider), tapestry behind the altar, votive rack.
  - Crypt: burial niches on up to 2 walls, coffin shelves, a central sarcophagus.
  - Fortress: weapon racks, a brazier, barrel and crate corners.
  - Village: wall shelf and cupboard (plus the fireplace, table, chairs and bed).
  - Manor: a ruined bookshelf and a rug.
- Wave 15 (`pieces15.rs`): Colossal Statue (a 3.5x hooded or knight figure on a stepped plinth with a dedication panel), Belfry (piers, arches and a pyramid roof with a bell, for tower tops), Quatrefoil Frieze (a carved band, Trim at the aimed height), Rosette Medallion.
- **PATHS** (`pieces14.rs`, Ground mode, one drag): Lamp-lit Lane (flagstones, kerbs, lamp posts every 10 m on alternate sides), Graveyard Path (mossy flagstones, knee-high iron railings, grave lanterns), Processional Way (double-width paving, balustrades, paired torch stands). Sub-pieces take their own definitions (`sub(.., Some("Lamp Post"), ..)`), so lamps stay iron on a stone lane. On placement the piece stores ground samples beside its centre line (`path_samples`: offsets -2, -1, +1, +2 m; `Piece::w` holds the centre length), so kerbs, rails and lamps sit on a cross-slope. Mirrored pastes reverse each block separately. On placement `arch::path_bed` grades a gravel bed under the centre line (`caves::road_with` per 1 m segment; r = 1.1 for the lane, 1.25 graveyard, 2.3 processional) in the same undo step, then re-samples the ground; `aim` takes `&mut World` for this. The demo has a lamp-lit lane leading from the gate (view `arch_lane`).
- **SCATTER** (`arch/scatter.rs`, Mode::Scatter, row SCATTER): one click fills a 6 m patch (times the size slider) with a weighted themed set. Sets: Graveyard, Ruin Debris, Storeroom, War Camp, Forest Floor, Candles.
  - Spots come from a jittered disc with per-piece spacing; each needs ground within 3 m, slope at most 0.45 m over 0.6 m, and headroom and wall clearance (solid samples at 0.2, 0.4 and the clearance radius).
  - Graveyard stones share a facing. Big pieces get foundations. One undo step; T rolls a new arrangement.
  - Test `scatter_fills_open_ground_and_avoids_walls`. Thumbnails scatter the set on studio soil.
- **Round Tower kit** (kits.rs `round_tower`): a 7.4 m voxel cylinder, two oak floors and a roof slab with ladder hatches, a doorway, arrow slits; dressed (Castle) it gets rim battlements, a conical roof/spire and gargoyles (94 details). The demo hamlet has one at (25, -14).
- **Auto-dress on kit placement** (ArchTool `auto_dress`, default on; panel checkbox when a KIT is selected):
  - Placing a kit runs `dress::dress` from the first building voxel of its edit and adds the pieces to the same undo step.
  - Style comes from `style_for_kit`: keep, gatehouse, curtain wall and watchtower are Castle; cathedral and chapel are Cathedral; hut is Village; crypt chamber and catacomb are Crypt; palisade is Fortress. Ruin is 0.45 for "Ruined ..." kits.
  - Test `placed_kits_dress_themselves` (keep 79, chapel 58, watchtower 35, gatehouse 22, hut 22 details).
- `dress_area` auto style: roofed and at least 24 x 20 voxels means Cathedral (chapels, cathedrals); roofed and smaller means Village; unroofed keeps the area style. The demo view `hamlet_nave` looks up the dressed cathedral aisle.
- Dressed towers get a set-back spire (conical for Fortress) and corner gargoyles.
- The demo crypt corridor is dressed by `demo::crypt_dressing`: chains and lanterns from the vault, candles, an end tomb. `dress_area` skips buried structures (terrain over the top), so crypt linings keep their own dressing.
- The gargoyle was rebuilt: ribbed torso, claws over the corbel, horned skull, folded bat wings, spout. Pinnacle crockets are now curled leaves.
- New INTERIOR row: fireplace (fire light), bed, cupboard, wall shelf with pots, cauldron.
- Leaded Glass for ordinary windows.
- The Village dresser furnishes each room: fireplace, table, chairs, bed.
- Roofs: the roof surface net is relaxed (6 passes over a wide margin `RM`, read in `snapshot`) so 2:1 and 3:2 staircases become flat slopes. Test `roof_slopes_are_flat`.

- **Morning batch (2026-11-01, pieces16-18.rs)**:
  - pieces16: Covered Wagon, Pipe Organ (Wall, auto_h), Scholar's Desk, Armour Stand (hung suit, helm by seed), Banquet Table (lights).
  - pieces17: Ribbed Dome (Top; shell of smooth quads so ruin cuts a bay; DOMES mats), Gothic Portal (Opening; 3 orders, tympanum, gable, pinnacles), Tower Clock (Wall; `flat_bar` for hands/marks), Wrought Iron Fence (Ground 2.6), Gate Piers (Floor; two Obb colliders), Roof Cresting (Line), Aqueduct (Deck; floors + parapet colliders like Stone Bridge), Hammerbeam Roof (Room).
  - pieces18: Effigy Tomb, Pulpit, Blacksmith Forge (tinted fire light), Furniture Barricade (Line; `junk` kinds), Book Piles, Orrery, Fallen Colossus (helm unless seed % 3 == 1, then hood), Hedge (Ground 1.5).
  - Dresser: Hall >= 6.5 m long -> Banquet Table + 8 chairs; Library -> Book Piles + Scholar's Desk (>= 4.5 m); Armoury -> 2 Armour Stands (>= 5 m); Cathedral doors >= 1.5 m -> Gothic Portal, nave >= 10 x 5.4 -> Pulpit; Castle/Fortress/Manor/Cathedral rooms span >= 5 and h >= 5 (not vaulted) -> Hammerbeam Roof; round tower tops (>= 8 pts, rmin > 0.75 rmax) -> Ribbed Dome (Cathedral) or Conical Roof; crypt tombs alternate Effigy Tomb / Sarcophagus.
  - `dress_area` scans dy -90..110 (was -20..60); roofless floors count as rooms up to 3.5 m above the highest ground just outside the structure (kits on slopes stand on deep foundations, so `lo.y + 6` missed the ruined cathedral nave); pews skip piers. `WP_DRESS_DEBUG=1` logs every structure, its style and the room traces. hamlet_nave works again.
  - Demo: Gothic Portal on the chapter-house door, rosette moved to the west wall, Tower Clock on the tower's west face, wrought-iron fence across the forecourt, Gate Piers at the lane's far end; arch_colossus camera at the lane's end.
  - pieces19: Timber Floorboards, Herringbone Brick (true 2w x w lattice (1,1)/(2,-2), edge bricks cut, w = max(0.1, sqrt(area/6000)) so ~3000 bricks), Ledger Stone Floor (floor_tiles + slabs), Floor Medallion (Floor), Rusticated Base (Trim Floor), Parapet Statues (Line), Baldachin (Floor, Compact, footing), Armorial Panel, Canopied Niche, Wall Fountain (Wall), Juliet Balcony (Wall; walkable Floor in floors_of).
  - pieces20: Crow-Stepped Gable and Bargeboards (Line across the gable foot; rise from scale), Dormer (Floor on a roof, yaw), Window Box (Wall), Putlog Holes (Trim Aim), Grand Fireplace (Wall auto_h; armorial_panel on the hood, fire_tongues, tinted light), Throne Dais (Floor; 3 walkable step floors; throne + canopy + standards at the back corners), Weapon Trophy (Wall).
  - Dresser: Hall end wall -> Grand Fireplace when h >= 4 and slen >= 5, Weapon Trophy on the other end wall; Throne room llen >= 8 and slen >= 6 -> Throne Dais (braziers at 3 m); Village/Manor windows >= 0.8 m -> Window Box 2 times in 3.
  - pieces21: Lychgate (Floor; calls pieces20::bargeboards), Choir Stalls (Line, faces -o), Rood Screen (Line; middle doorway open, no collider), Baptismal Font, Giant Roots (Ground 2.0; resampled tapering lathe segments, arcs and branches), Market Cross, Cannon, Hay Bales (BURLAP), Sundial, Water Wheel (Wall; plane parallel to the wall, flume).
  - Furnish: `clear(q, hx, hz, ax)` samples a 5x5 footprint at 0.35 and 1.1 m for solid voxels; `find_clear` steps 0/+-0.8/+-1.6/+-2.4 across and 0/+-0.8 along. Hall tables (banquet -> plain -> none) and thrones (dais -> throne) use it; chairs skip blocked spots; open-sky rubble keeps 2.2 m from furniture and out of piers.
  - New views `hamlet_hall` (down the keep's banquet table) and `hamlet_throne` (dais, else throne). Demo props (prop_piece) sit on the voxel ground at their centre and are dropped when their footprint spans > 0.7 m (barrels hung on the cliff by the hamlet).
  - pieces22: Ceiling Rose (Hang), Minstrels' Gallery (Wall; walkable floor), Hoist Crane, Smoke Louvre, Horse Trough, Hitching Post, Milestone, and Trim(Aim) rows via `along_run`: Shield Frieze, Banner Row, Candle Sconces (light every other one). Thumbs: rows framed at 1.4 m on a shortened corner run (2.4 m walls), Ceiling Rose viewed from below.
  - pieces23: Bell-Cote (Floor), Execution Block, Breaking Wheel, Oubliette Grate, Butcher's Hooks (DUNGEON), Wine Casks, Alchemy Table (GLASS flasks, athanor tinted light), Wardrobe (Wall, auto_h so pts[0] is the floor), Reliquary, Prie-Dieu.
  - pieces24: Triumphal Arch (Floor; two pier Obbs in `colliders`), Colonnade (Line; ruin breaks columns), Lantern Pillar (light). Browser grid (thumbs::arch_grid): 400 px tall, scrollbar always visible, "N pieces" label over 20.
  - Scatter sets 7-10 (scatter.rs SETS is now 10): Village Yard, Library, Execution Ground, Siege Line. `arch/royal.rs` (`royal_from`): cathedral dressing -> gilded Ribbed Domes on every top, Parapet Statues on Plain Parapet stretches >= 6 m, Lantern Pillars for Torch Stands, Rusticated Base for Base Course + String Courses traced at +4.5 and +9 m. NOT hooked into dress.rs yet (waiting for the audit lane's merge): add `Style::Royal`, a STYLES entry "Dress: Royal Capital", and `if style == Royal { return royal_from(w, dress(w, hit, Cathedral, seed, ruin)) }`.
  - pieces25: Candle Niche (Wall), Pyre (fire, tinted light; ruin = charred), Iron Cage (door open when ruined), Colossal Sword (16 m, a quarter buried, leaning), Sword Graves; shared `sword()` helper. Demo: Scatter Village Yard round the village square (27 pieces), Siege Line before the hamlet gatehouse (15).
  - pieces26: Grand Iron Gate (Line), Wattle Fence (Ground 2.0), Barrel Vault (Room; smooth elliptical shell, transverse arches on pilasters).
  - pieces27 (uses pieces14 helpers, now pub(super): centre, offset, every, ground_beside, sub): Cobbled Street, Dirt Track, Pilgrim Path, Ruined Road (PATHS: path_samples + gravel bed), Stepping Stones (GROUNDS Ground 0.75). Known: PATHS thumbnails read poorly on the paved studio slab; stage them on soil like DRESS (thumbs.rs) after the audit merge.
  - `scripts/walk_new.wps` (9 checks, all pass): Throne Dais top walkable at +0.54, Minstrels' Gallery deck, Aqueduct deck (same drag as smoke's bridge).
  - pieces28: Bridge Ruin (Deck), Great Chain (Line; lies on the ground when the ends are level), Culvert (OPENINGS, Wall), Toppled Statue (statue built in a scratch Mb, cropped and laid down via `append_turned`). Royal style hooked: `Style::Royal` (STYLES 7, "Dress: Royal Capital"); `dress()` returns `royal_from(w, dress(.., Cathedral, ..))`; Royal shares the Cathedral furnish and door/window arms.
  - pieces29 (VILLAGE): Shop Sign (Wall; emblem by seed % 3), Market Awning (Wall), Lean-to Shed (Wall, auto_h), Washing Line (Line), Rowing Boat (Floor; keel on the ground), Dovecote (Floor). All audit-clean.
  - Demo: a Round Tower kit pasted at chapter-house at(57, 0, 8) (east of the tower) and dressed `Style::Royal` (gilded dome visible from arch_top). TODO after the move lane merges: a view framing it (main.rs).
  - pieces30 (camp): Tent, Bell Tent, Hide Rack (PROPS+), Cliff Platform (CONNECTORS, Wall; walkable floor), Watch Platform (CONNECTORS, Floor; walkable deck at +4 m; its drawn ladder is not climbable, add a Wooden Ladder). Doors: scrolled strap terminals on Wooden Door and Great Double Door.
  - Export check (2026-11-01 10:21): `--export shots/export_p120` -> chapter_house 257 pieces, 33 meshes, 1,463,686 tris, 26 materials; spawn 534 pieces. Blender 5.2 headless import of chapter_house/map.glb (85 MB): 33 meshes, 1,463,686 tris (exact), 26 materials, 69 embedded images (scratchpad check_glb.py). UE import script still untested in Unreal.
  - Dresser room trims: rooms under ceilings get a skirting (Castle/Royal Stone Skirting, Manor/Village Baseboard) and a cornice under flat ceilings (Castle/Royal Dentil Cornice unless rib-vaulted, Manor Crown Moulding), traced from the first building wall voxel found marching out from the room's middle (limited to the room's half size). Seeds are derived from the ceiling piece's seed: calling next() re-rolled every later room type (the keep lost its banquet hall). Scatter "Ledge Camp" (SETS 11).
  - pieces31: Hanging Banner (CLOTH, Hang; drop from p.h), Map Table, Globe (INTERIOR). Scatter sets 12-13: Battlefield, Cathedral Ruin (SETS 13).
  - pieces32: Cobwebs (OVERGROWTH, Trim Ceiling: webs at inside corners, o0.dot(d1) > 0), new CAVES row: Stalactites (Hang), Stalagmites, Glowing Crystals (MARBLE + glow), Giant Mushrooms (small caps MOSSY + glow). voxel.wesl: glowing layer 20 (marble) = cold blue-white glow_col, layer 17 (mossy) = green (no existing piece glows on those layers; flames switch to PLASTER). Scatter "Cave Floor" (SETS 14).
  - Dresser: Cobwebs (Trim Ceiling) in rooms of Crypt and Manor styles and any dress with ruin > 0.5, same wall-hit trace as the skirting; test `neglected_rooms_get_cobwebs` (crypt chamber, keep at ruin 0.8 yes; keep at 0.1 no, has skirting).
  - Dresser: Cathedral (and so Royal) adds Buttresses down both long outside walls every 8 voxels: per-column depth probe from outside the box, main wall plane = commonest depth, skipped where a voxel pier sticks out within 3 voxels, across a window/door (+-0.9 m), or walls under 5 m. Test `churches_get_buttresses_between_windows`.
  - Dresser: Rose Window over a church's main door (wid >= 1.4; above the Gothic Portal's gable apex when wid >= 1.5; r 1.6/1.2/0.9 m tried, needs a solid disc of wall with air in front); village doors: Shop Sign beside (1 in 4) or Market Awning over (1 in 4). Tests `churches_get_a_rose_window_over_the_portal`, `village_doors_get_signs_and_awnings`. The hamlet's ruined cathedral gets neither portal nor rose: its doorway isn't a lintelled opening.
  - pieces33: Canopy Bed, Bread Oven (tinted light), Spit Roast (fire), Spinning Wheel, Library Ladder (Wall, auto_h) (INTERIOR); Scarecrow, Beehives (VILLAGE); Grindstone (PROPS+). Dresser: Bedchamber slen >= 3.8 and llen >= 4.5 -> Canopy Bed (1.25 m off the wall, chest at 1.6); Kitchen: Spit Roast (llen >= 6, even seed) else Cauldron, Bread Oven on a wall >= 2.6 m; Armoury: Grindstone in a corner; Library: Library Ladder on the first shelf wall (h >= 3).
- **UX LANE MERGED** (base15; hunks D:/WorldPlanner_lanes/overlay/target/ux_hunks.diff): panel.rs pins the Selected / Moving blocks above a `ScrollArea("tools_panel")` (min_scrolled_height = room, else egui's window/scroll sizing loop sticks at ~450 px), default_width 372, Changes default closed (150 px cap); "undo to" cancels a held move + deselects; F9 (`level_io`, `Placed.at` now ResMut) drops a held piece (`moving.take()`, not put back: the load replaces every piece); `move_player` reads no movement while Ctrl is held (Ctrl+D strafe); ui.rs `ArchKeys` rows (G / Ctrl+D / Del; while held LMB / RMB-Esc / R-Wheel / Del); `ArchTool.recent` (RECENT_MAX 8, `note_recent` after place / scatter / dress) + "Recent" strip in `thumbs::arch_grid` (`tile_sized`). thumbs.rs staging: PATHS on a 120 m soil field with `path_bed` (Staged.ground terrain mesh, `Studio` resource, plaza dropped to -1.6 m), exterior trims + quoins on a 6x6x5 m block's outer face, Stone Steps / Grand Stair climbing 2.5 m. `WP_WIN=1920x1080` sizes capture windows. scripts/ux_panel.wps (11 checks at both sizes). Known: F9 / undo-to guards untested by script; Dirt Track / Pilgrim Path thumbnails still low contrast.
- **Build note**: a rustc STATUS_ACCESS_VIOLATION crash left the incremental cache corrupt (next build: LNK2001 unresolved `anon.*` symbols). Fix: move `target/debug/incremental/worldplanner-*` aside (target/debug/incremental_corrupt_1215) and rebuild.
- **MOVE LANE MERGED** (base14; hunks D:/WorldPlanner_lanes/overlay/target/move_hunks.diff): with an E-selected arch piece: G move (`start_move`, `ArchTool.moving: Option<Grab>`; held original despawned, `held()` keeps F5 saving it), R / Shift+R turn 15/90 (`turn_selected`, `turn_pts`; Wall/Corner/Trim/Top/Room/FloorRoom/Opening refuse), Ctrl+D duplicate (grab on the copy), Delete remove (`remove_selected`); LMB puts down (`put_down`: one Step, new id; PATHS bed grading moved here), RMB/Esc/Y cancel (`cancel_move`). Single-point modes re-run their placement at the new aim; runs translate (0.5 m snap, Shift free), Ground/PATHS rebuild from their ends (`defining`, `reshape`), Deck posts re-drop. main.rs: R keeps tool.rot for voxel tools; panel Move/Duplicate/Remove buttons + hint. script.rs quantities `moving`, `yaw:Name`. smoke.wps 135 checks. Known: F9 / panel "undo to" during a grab unguarded; old PATHS bed stays after a move; Ctrl+D also strafes for a frame; help overlay still says "R Rotate 90 deg".
- **Dress determinism fix**: `openings()` iterated a HashSet (random order per process), reordering the dresser's `next()` draws, so room types/furniture changed between runs; `top_outline` built its edge graph from HashSet order too. Both now iterate sorted. Test `dressing_is_deterministic` (fresh RandomState per HashSet makes repeat calls differ in-process under the old code).
  - Dresser: throne rooms h >= 5 and roofed get Hanging Banners down both sides; Fortress armouries a Map Table; roofless (open_sky) prisons get a standing Iron Cage instead of the hung Gibbet Cage + chains, and roofless throne rooms no banners (they floated). `hamlet_throne` view: dais, else the throne with the most free floor in front (free_dist > 2 m). ui.rs help: "R Rotate 90 deg (arch piece: turn)".
- **AUDIT LANE MERGED** (base13; hunks D:/WorldPlanner_lanes/overlay/target/audit_hunks.diff): `src/arch_audit.rs` (hooked from thumbs.rs under cfg(test)); `Staged.trace` = the world the click read. Full audit: `cargo test --offline audit_every_piece -- --ignored --nocapture` -> target/audit/audit.csv + .md (WP_AUDIT_WHY=all|names). Guard test `no_staged_piece_is_built_inside_its_wall` (BURIED_MAX 0.25; self-checks that reversed trim runs fail). Fixed: Shutters (leaves swung into the wall), Gravestone kind 6 slab, Wooden Walkway and Scaffolding planks (extra 90 deg), Lift Platform z-fight, Wooden Hoarding rails, Votive Rack side rails, Gallows stringers, Rope Bridge staging. Then fixed in mine: Covered Wagon bolsters, Water Wheel axle into the wall + bearing block + longer flume legs, Weapon Trophy oak plaque, Pulpit back panel to the tester, Baldachin spirelet on the vault plate, Lychgate bargeboards inside the roof ends, Grand Iron Gate stiles to the ground, Great Chain ground mode, Pyre bottom logs, Coffered Ceiling 1 cm down (z-fight). Remaining flags are triaged as by-design (see the lane report).
- **TRIM BUG FIXED (2026-11-01 morning)**: `trace::trim_run` walked along n x Y, so every run's out normal (dir x Y) faced INTO the wall and every Trim profile was built inside its wall (interior and exterior). Runs are now reversed before returning. Test `trim_normals_face_into_the_room`. All 18 Trim thumbnails re-rendered; the chapter house's crown moulding, string course and frieze now show.
- **LOD merged** (lane base12; hunks D:/WorldPlanner_lanes/overlay/target/lod_hunks.diff): `arch/lod.rs` (`Lod` resource: tris 800, detail 0.35, near 30 m, err 0.002 rad, fade 2 m; env WP_ARCHLOD=0 and WP_ARCHLOD_TRIS/_DETAIL/_NEAR/_ERR/_FADE), `Mb.detail`/`Mb.lod_err`, `mesh::seg`, `build_detail`; LOD pieces spawn parent (colliders, floors, lights) + near and far children recentred on the bounds (Bevy's dither measures from the mesh origin, and piece meshes were world-space at the origin); voxel.wesl calls `visibility_range_dither`; `draw_range` is abrupt. Far-mesh pieces stay out of WP_BATCH cells. Arch triangles -16..25 % in big views.
- **Scripted interaction harness merged** (lane base11; report D:/WorldPlanner_lanes/overlay/LANE_REPORT_script.md): `worldplanner.exe --script scripts/smoke.wps` (66 checks, exit 1 on failure, log scripts/out/smoke.log). Five fixes: ray_box inside a box, stale E selection on despawn, arch clicks with a free cursor, arch keys while typing (`Inp.ps`), path bed caps (`caves::road_span`). Size-based draw distance (`batch::draw_range`, `piece_ranges`; `WP_PIECECULL=0`); its insert is `try_insert` (a piece despawned the frame it spawned panicked the smoke run).

## Streaming design (original plan)
1. Global heightfield on a 1 m erosion grid for multi-km maps, bilinear-sampled plus fine detail for 0.5 m columns.
2. `gen_chunk(key)`: column fill, cliff detail, boulders that overlap the chunk (deterministic per boulder cell), lake water below lake level.
3. Streamer: load chunks within radius R of the camera (async tasks), unload far ones. Edited chunks are kept (saved) as overrides.
4. Async meshing: send a padded voxel snapshot to a task, get MeshData and grass back.
5. Coarse terrain LOD tiles across the whole map; a tile hides when its voxel chunks are loaded and meshed. Tiles have skirts.
6. Level save: seed, size, edited chunks, water and sources, pawns, sky.

## Next (2026-11-01 night, after the architecture kit)
1. DONE: **collision for solid pieces**.
   - `PieceCollider` holds oriented boxes: compact pieces use their bounds; fence, balustrade, wall and parapet runs get one box per segment; dead trees get a trunk post.
   - `arch::push_out` runs after the voxel step in `move_player`. It pushes sideways only; Noclip skips it.
   - Doors, gates, arches, decks and lifts stay passable. Test: `colliders_push_the_player_out`.
2. **Sky lighting on pieces after edits.** Pieces are shaded once at spawn. The helper lane is adding a refresh queue, and neighbour-chunk sky refresh, in the terrain-polish lane.
3. Crypt-mouth terrain shards and terrain texture repetition at distance (helper lane `overlay`, base6).
4. Dresser: village interiors are placed but unverified in shots. Add an interior village view.
5. More pieces: a stone bridge (needs collision), a fog-gate animation shader, oriel windows, wall-walk boards.
7. **Shadowed ground read near-black/blue** (`arch_graves`): it was real cast shadow with no daytime ambient. Partly addressed: `sky::night_ambient` now adds a warm day ambient (`DAY_AMBIENT` = 2000; override with `WP_DAY_AMBIENT=<n>`). A/B: 5000 lit the outdoor shadows best but flattened candlelit interiors (indoors only gets the sky-vis floor of 0.35); 1500 left interiors unchanged. A stronger outdoor-only fill would need the ambient term scaled by sky-vis squared in the shader.
6. **Crypt-mouth white wedges (FIXED by the c1 lane).** They are terrain meshes (they vanish with `WP_HIDE=terrain` and survive hiding overlays, props and fog). The terrain surface net counts building voxels as solid, so terrain skins wrap stray lining blocks where the lining pokes out of the hillside, and exposed interior rock renders near white. Fix in the mesher's terrain/building junction with A/B shots across all views, or clip lining blocks that stick out of the hillside in `caves::carve`.

## Next (older list)
1. Village props into undo (History entries that also despawn props).
2. Async water meshing; roof UVs aligned to the slope.
3. Fog volumes per area (crypt haze, valley mist).
4. Props v2: textures on props, more types (chains, cages, statues, gravestones).

## Old next list
1. Sky Studio: hand-paint clouds and sky tint on a dome; sun / time of day; save and load PNG.
2. Cave and tunnel tools: bore along a path, cave brush, crypt carving.
3. Save and load water, sources and pawns.
4. Bigger world: streaming and threaded meshing.
5. Blueprints and selection (copy, paste, mirror).
6. Kits: castle, crypt, village.
7. Wind on grass; scatter rocks and bushes.
8. Lights and torches.

### Royal crowns + dome sizing (2026-11-01 morning)
- `pieces17::dome`: centre = middle of the outline bounds; radius = nearest edge of the outline's convex hull (`hull2`, monotone chain). Before, the radius was the nearest *vertex* of the raw outline: square tops overestimated it (drum into the parapet at mid-face) and a ladder-hatch notch shrank the Royal tower's dome to ~2 m on a 7 m top. The drum now has a 1.1 m podium (`lift`) under the windowed drum (`hv`), so it clears a parapet.
- `royal::royal_from`: every tower-top roof (Spire, Conical Roof, the cathedral's own Ribbed Dome) becomes a gilded Ribbed Dome (mat 1) with `w = 0.2` so it fills the top; the Plain Parapet on the same outline is dropped and Pinnacles on its points come down 1.05 m onto the wall head. `WP_DRESS_DEBUG=1` logs each royal dome's outline.
- Shots p134 (before) / p138 (after) `arch_royal`; tests 73/0/4.

### SketchUp-style Rotate (Q) + dress-audit merge (2026-11-01 midday)
- `arch::Rotate` (ArchTool.rotating): Q / panel Rotate on a selected piece. Stages: centre (snaps to `own_centre` within 0.75 m, else 0.25 m; Q = own centre) -> reference arm (15 deg directions, Shift free) -> sweep (ray / horizontal-plane through the centre, unwrapped angle, 15 deg soft snap within 3.5 deg, Shift = 0.25 deg) or a typed angle + Enter. Ctrl toggles copy; after a copy `xN` adds copies k=2..N, `/N` adds k=1..N-1 at a*k/N (one undo step, not for PATHS). `rotate_about` orbits Floor/Hang anchors (floor re-seat via `ground_at`, terrain settle, auto_h ceiling, `ground_piece`) and runs via `defining` + `reshape`; fitted modes refuse. Preview = the ghost mesh (rebuilt on `key_of` change). The selection travels in `Rotate.sel` (despawn_cmd drops a despawned selection), restored on cancel. `closing` keeps `rotating` Some for the Enter frame so main.rs's tool keys (digits, X, Backspace, Enter) never see typed input; main.rs returns early while rotating (Y cancels), tool switch / F9 / panel undo-to cancel it; `held()` saves a hidden original on F5.
- Script: `scripts/rotate.wps` (36 checks: orbit + yaw exact, ceiling reach, undo/redo, RMB cancel restores, Ctrl copy, x3 ring). script.rs gained `rotating` and Digit0-9 / Slash / Minus keys.
- Dress-audit lane merged (dress.rs + new dress_audit.rs + thumbs.rs `pub(crate) mod audit`): `settle` pass after every dressing; audit `cargo test --offline dress_audit -- --ignored --nocapture`; regression `dressed_kits_keep_doors_clear`. Old 1597 faults -> 337 (0 overlap, 0 doorway). Remaining are piece/openings issues: corner gargoyles buried ~30%, flat arch surrounds on round towers ~51%, Great Double Door in Keep's 14 m opening, rib vault in irregular rooms.
- Verified: tests 74/0/5, rotate 36/36, smoke 135/135, walk_new 9/9, ux_panel 11/11. Backup premerge_dressaudit.

### Dress audit round 2 merged (2026-11-01 13:00)
- Lane r2 (dress.rs, dress_audit.rs only): audit 333 -> 121 (clip 322 -> 109, overlap/doorway 0). `openings` paths must run through open cells (false openings on round towers), lintel-only layers through the wall, `face` flatness per opening (arches/surrounds need 1 cell, Gothic Portal 2), `door` needs floor both sides (`sill` = loading door), `boxed_room` gate for Rib Vault (else Braced Beams), `outer_corners` for gargoyles/pinnacles, `seat_crown_pinnacles` after `royal_from` via `royal_raw`, roofable tops need >= 2 m bounds, buttresses need a flat face. Debug: ignored `dress_probe`, `WP_DRESS_DEBUG` OPENING/TOP/ROOM/CROWN prints.
- Mine on top: `round_top` (hull of the outline about its bounds' middle, `pieces17::hull2` now pub(super)) decides round tops for roofs, gargoyles and pinnacles; the Royal tower's ladder-hatch notch had cut it to 2 corners. pieces7 `chair`: a ruined chair tips about its front feet (lane's hunk). royal.rs's Pinnacle arm no longer matches (pinnacles are set in 0.3 m now; harmless).
- Verified: tests 74/0/6, rotate 36, smoke 135, walk 9, ux 11. Shots p140 (r2 merge), p141 (round_top). Backup premerge_dress2.
- Open (from the lane): Wall Ivy unsupported 12 rows (ivy isn't settled); Palisade's under-walkway slices still count as doors (Wooden Doors); Buttress 28 rows (Ruined Chapel pre-existing + 4 on the Royal Watchtower).

### Batch 34: classical + gothic finish (2026-11-01 13:10)
- `pieces34.rs`:
  - `pediment` and `hood_mould` (Opening, via `pieces2::op_frame`, now pub(super));
  - `oculus_window` (Wall; the ring stands 6 mm proud, glass at 3.5 cm, so it doesn't z-fight the wall);
  - `pierced_parapet` (Top; Solid::Run like Plain Parapet);
  - `fan_vault` (Room, via `pieces::room_axes`, now pub(super); conoids `pt(th, ph)`, quarter fans in the corners, pendants, shafts);
  - `temple_rotunda` (Floor, footing): `rotunda_columns` is shared with the colliders (columns plus altar), and floors_of gives 3 octagon steps;
  - `standing_stones` (Floor): `stone_ring` / `ring_stone_yaw` shared with the colliders (standing stones only); runes on MARBLE glow cold.
- Audit: all 7 clean. Stones buried 0.17 and rotunda 0.12 are by design (sunk into the ground).
- Checks: tests 74/0/6, rotate 36, smoke 135, walk 9, ux 11.
- Showcase script `scripts/show34.wps` (fan vault + oculus in the hall).
- The dresser doesn't use these yet. Next candidates: Royal windows get Pediments, Castle/Cathedral windows Hood Moulds, Cathedral wall tops Pierced Parapets, Royal chapels Fan Vaults.

### One-piece drags for voxel stamps (2026-11-01 13:45)
- The user asked for it: a drag should make one big piece, not a grid of copies.
- `main.rs::drag_cells` now returns (shape, rot, anchor, shape-space dims).
  - `stretches(shape)`: Cube, Foundation, Wall, NarrowWall, Column, Ceiling, DoorFrame, WindowFrame, TerrainCube, TerrainBox, Rock and Disc become ONE stamp via `stretched()`. The box runs from the click's stamp to the release's; the wheel adds stamp-heights; capped at 128 x 96 x 128 voxels.
  - In `stretched()`, walls and frames keep their thickness on the start line, a column grows square, and Ceiling, Foundation and Disc keep their depth.
  - Stair becomes one stamp via `stretched_stair()`, at the stamp's pitch from `rise_axis`, descending when dragged down.
  - Roof slopes, stepped walls and ramps keep the flight code; the other shapes tile as before.
- `stamp.rs`:
  - `mask` takes the frame border `q` (`stamp::frame(size)`), so a stretched window or door keeps its border;
  - new `footprint_box` and `apply_box`; `footprint` and `apply` are wrappers.
- The preview skips footprints over 400k voxels (box outline). The status line and undo label show the size in metres.
- Tests: `drag_tests` rewritten (stair stretch, stair descend, wide window, square column, one block, roofs still a flight); 77/0/6. `scripts/stretch.wps` (9 checks, a real-app drag of a window, door, column and stair). rotate 36, smoke 135, walk 9, ux 11.

### Dress lane 3 merged (2026-11-01 14:00)
- dress.rs and dress_audit.rs only.
- `dress_raw_in(.., royal)`. Every head and oculus must pass `flat_face`.
- Royal:
  - Pediments over windows on flat faces (kept fittings, lifted clear);
  - Fan Vault for boxed rooms with h >= 5 and >= 2 bays. It never triggers: kit rooms are 4.5 m, and the room scan stops at 7.5 m;
  - Pierced Parapets on non-crown runs (no corner pinnacles or statues on them).
- Cathedral/Royal: one Oculus Window per building, over a side door or high on an end wall (FIXED in settle).
- Cathedral/Castle/Manor: Hood Moulds over square-headed windows. Manor doors get a Pediment 1 in 3, replacing the Door Surround.
- Ornament seeds come from position (`mix`).
- Leftovers fixed:
  - Palisade: no doors beside free-standing posts;
  - Buttresses: flat over their full height, else cut down or dropped. The Ruined Chapel now has none;
  - Wall Ivy: flat wall behind the whole sheet, else 70% / 50%.
- Audit 121 -> 77 rows (0 overlap/doorway); new pieces clean.
- Test `royal_halls_get_the_ornate_finish`.
- Verified: tests 78/0/6; rotate 36, smoke 135, walk 9, ux 11, stretch 9.
- Backup premerge_dress3.
- Open:
  - make Fan Vault reachable (taller kit halls or a room scan for them);
  - the Royal Watchtower buttress clips 19% (cause unknown);
  - Manor is not in the audit cases.

### Building upward + performance pass (2026-11-01 evening)
- Upward drags (main.rs, drag code):
  - `upright()` shapes (Wall, NarrowWall, WindowFrame, DoorFrame, Column) take the far anchor from the aim on an upright plane through the click (`on_plane`, `reach_to` ends the box on the aimed cell; y never below the base; edge-on falls back to the floor anchor).
  - Other stretchables: Shift pulls `Drag.lift` voxels up (plane facing the camera through the far anchor).
  - Aiming at the sky keeps such a drag alive (`sky_grow` substitutes the far anchor as the hit).
  - A stretching shape counts as a click only when the drag hasn't moved (`inside`).
  - Tests: 80/0/6, including upright and lift. stretch.wps 13 checks.
- Perf survey: `scripts/perf.wps` (4 views, read the log's `perf:` lines; uncapped with `WP_NOVSYNC=1`).
  - Findings: not GPU-bound (800x450 = 1600x900 fps). Hiding all content gains only ~15%. Shadow cascades (WP_CASCADES / WP_SHADOW_DIST, new) and the UI (WP_NOUI, new) don't matter.
  - The real costs were (1) the chunk snapshot (per-voxel `World::get` with SipHash) and (2) the water simulation's growing front.
- Fixes:
  - `World::read_block` (one map lookup per chunk) used by `mesher::snapshot_inner` and the roof margin read: 1.30 -> 0.23 ms/chunk on the main thread.
  - water.rs uses `bevy::platform::collections` (foldhash, deterministic order); `step` takes only its batch from `active` (no full drain and sort).
  - `water_tick` runs one generation per 0.05 s shared over the frames in between (budget = active * dt / 0.05).
  - `remesh_water` re-meshes each water chunk at most every 0.05 s. Without this, per-frame steps re-meshed chunks every frame and dropped fps to ~52.
- Result, uncapped: royal tower view 55-71 -> 102-111, overview 70-92 -> 128-134, forecourt 95-105 -> 140, load-time fps 14-16 -> 60-85. The active water front stays ~1-1.3k (it grew past 4k before).
- Water springs refill every step now, so slightly stronger inflow.
- More of the same pass:
  - `World`'s maps use foldhash (voxel.rs), deterministic order, compiles unchanged elsewhere.
  - splash.rs skips re-uploading an empty spray mesh (`Splashes.shown`).
  - The audit CSV gained `build_ms` (best of 3): all pieces build in < 2.6 ms except Herringbone Brick 6.3 ms, so preview rebuilds aren't a hitch source.
  - Remaining frame cost: ~7-10 ms of per-frame systems even with all content hidden. It needs a real profiler; Bevy's `trace_chrome` would mean downloading `tracing-chrome`, so ask the user first.
  - `viewperf` (shots mode): ~6k entities, ~1-1.4k visible meshes, 2.4-2.9M visible tris per view.

### UX lane 2 merged (2026-11-01 15:00): intuitive UI
- ui.rs:
  - `update_ux` + `Ux` resource. It drives the quick-start card (F2; `quickstart_seen.txt` next to the exe; never in shots, script, export or thumbs runs), 3 toast slots (`toast()`; any `tool.msg` change that isn't a readout), the prompt above the hotbar (key caps), the red reason under the crosshair, the crosshair tint, and per-tool help rows.
  - The status line is a short settings readout.
- arch/mod.rs: `Hint` (ArchTool.hint) written each frame by `aim`; orange outline on the hovered piece. G/Q/Del/Ctrl+D with nothing selected explain themselves. R with nothing selected turns the next piece 15 deg; voxel `tool.rot` no longer turns arch pieces.
- main.rs: toasts for undo, redo, Y-cancel, finished drags and panel requests; arch messages toast only when state changed.
- panel.rs: inspector grid, wrapped buttons (no overlap at 1600x900), tooltips everywhere.
- script.rs: F1/F2/F5/F9 keys, `expect toast ~`, quantities `why`, `hover`, `tyaw`, `toasts`, `intro`, `ui_overlap`, `ui_offscreen`.
- New `scripts/ux_hints.wps` (26 checks, run at both resolutions).
- Merged clean (main.rs 3-way). Verified: tests 80/0/6; rotate 36, smoke 135, walk 9, ux_panel 11, stretch 13, ux_hints 26 at 1600 and 1920. fps unchanged or better.
- Next (from the lane):
  - tooltips in ruin_area.rs and thumbs.rs (arch grid);
  - a red ghost tint on failed placement;
  - Select/Paste state prompts;
  - one-line descriptions in the Tab catalogue;
  - RMB on an enclosing vault.

### Pointer mode (2026-11-01 15:30)
- User: "replace this guy with a pointer"; he is a SketchUp user.
- `Tool.pointer` (default on; off for shot runs and inside scripts via `pointer_on`). F3 toggles it.
- `pointer_nav` (runs after `read_wheel`):
  - the cursor ray via `Camera::viewport_to_world`, stored in `Tool.aim`;
  - `POINTER_OVER` (static) makes `grabbed()` true over the 3D view, not the egui panel;
  - MMB orbits round the hit under the pointer; Shift+MMB pans by distance-scaled pixels;
  - the wheel zooms 18% of the distance toward the hit and consumes `wheel.steps` unless Ctrl/Alt/Shift is held or a drag is active;
  - the player is forced to Noclip.
- `grab_cursor` never captures in pointer mode. `move_player` hides the avatar and mouse-looks only when really captured. `camera_follow` uses first-person placement.
- `interact` uses `tool.aim` as fwd, with a 400 m reach.
- ui.rs hides the crosshair in pointer mode; help row `MMB drag: orbit (+Shift pan)`. A longer row overlapped the hotbar at 1600, which ux_hints caught.
- Not script-testable (scripts drive the camera). Verified everything else: tests 80, rotate 36, smoke 135, walk 9, ux_panel 11, stretch 13, ux_hints 26 at both sizes.

### UX round 3 + HAND tool merged (2026-11-01 16:30)
- `Tool.hand` (V; Esc when idle; any catalogue pick turns it off). In hand mode:
  - `arch::aim(.., hand)` places nothing: a click selects or deselects; press then an aim turn over 0.6 deg (`DRAG_COS`) runs `start_move`, and release does `put_down`.
  - A drag that starts on blocks draws a Select box; G cuts it ("Move area (cut)") and hands over Paste, whose click is step two.
- Picking: `PickMesh`/`PickCache`/`pick()`. Triangle hits with box broad phase, front faces only, LRU 384 -> 256. Test `pick_takes_the_surface_the_ray_meets_not_a_box_round_the_camera`.
- thumbs `arch_desc()` reads the generators' `///` lines at compile time, used for tile tooltips (test needs 95% coverage). stamp `describe()`/`row_help()`; the Tab picker pages to fit.
- Ctrl+Z / Ctrl+Shift+Z; X and Z alone keep snap / first person.
- Merge: ui.rs HELP_ALL conflict resolved with 5 rows (V/Esc hand + MMB orbit).
- Verified: tests 81/0/6; rotate 36, smoke 135, walk 9, ux_panel 11, stretch 13, ux_hints 88 at both sizes.
- Known (lane):
  - history id bug: RMB-remove, undo, undo placement leaves the piece;
  - Esc during a hand-move paste doesn't restore the cut (Y does);
  - pieces at far LOD are picked by their full mesh;
  - `drag_moves()` (build-mode drag) is off.

## Bridge arch fix (2026-11-01, user: "bridges and other connectors have this built in blocker wall")
- `stone_bridge` (pieces10): the springing is capped at `lo_top - 0.35` (the span's lower deck underside). The ground clamp `ground_at(mid) + 0.6` used to lift it above the deck over hills, along the ground and up slopes, so each arch turned inside out into a stone fin across the deck.
- `aqueduct` (pieces17): the crown comes from the lower pier's deck height, not mid-span (steep decks had a ridge across the walkway at every arch).
- `scripts/conn_test.wps`: shots of a hill bridge, a flat bridge and a steep aqueduct (before/after looked at).

## Editing round 4 merged (2026-11-01, helper lane, base21 -> base22)
- Merged clean: main had not touched the lane's files (arch/mod.rs, blueprint.rs, main.rs, script.rs, state.rs, ui.rs, scripts/edit4.wps).
- Contents: `arch::swap` hardening (`unspawn_cmd` falls back to `same_piece`; `respawn_cmd` won't double); `Tool.area_move` (Esc / RMB undoes the hand's cut); T scale box (`Blueprint::scaled`, `area_step`, `arch::scaled_pieces`, piece scale clamped 0.5-2.5); R / Shift+R / M on a box (paste blueprint code); hand-drag snapping (`snap_target`, `run_ends`, `SNAP_R` 0.4 m, `Hint.snap`); pointer drag threshold (`arch::set_drag_cos`, 4 px); red `BadGhost`.
- Verified on main: 82 unit tests; rotate 36, smoke 135, walk_new 9, ux_panel 11, stretch 13, conn_test 3, ux_hints 88 at 1600 and 1920, edit4 92 at 1600 and 1920. Installed.
- Kept snapping to hand drags only (keyboard G / Ctrl+D moves stay exact; two smoke position checks depend on it).
- Known: turning a box with odd/even x vs z sizes can drift one voxel per two turns; scaling up leaves existing solids where the scaled content has air.
- `arch_audit::walkways_stay_clear` (unit test): walker segments along the middle 80% of every floor (0.35 / 1.0 / 1.7 m up, centre and +-40% across) may not cross the piece's own triangles; Deck/Line pieces also tried sloping up/down, decks at 45 deg, over a hill and along the ground. Floor-mode platforms (furniture on them) and Balcony (floor under its balustrade) are skipped. With the old arch code it flags Stone Bridge [hill] and [ground]. `arch::floors_of` is now pub.

## Bird's-eye builder (2026-11-01, user: "a birds eye builder to get big picture and change areas from that perspective")
- The O map view is now editable. `pointer_on` covers `tool.map_mode`, so the free pointer, `tool.aim`, POINTER_OVER and `grab_cursor` all work in it; `interact` no longer returns early in map mode and reaches 8000 m there.
- O moved from `tool_keys` to `pointer_nav`:
  - Entering centres the map on what the view was looking at (within 300 m), turned to `rig.yaw`.
  - Leaving drops you at the spot under the pointer (else the map centre): 14 m back and 7.4 m up looking down in pointer mode, or standing on it when walking.
- `MapView` resource (main.rs) holds `yaw`, `tilt` from vertical (0.02-1.3, default 0.29), and the eased ground height under the centre (`gy`, `goal`, re-read once the centre moves 2 m).
  - `camera_follow` places the camera `map_height` above that ground (25-2600 m, default 220). WASD pans along the turn.
  - In map mode `pointer_nav` handles middle-drag orbit (yaw/tilt), Shift+middle-drag pan and wheel zoom toward the point under the pointer.
- ui.rs: `busy` no longer includes map mode (the prompt shows), and the crosshair hides via `crate::pointer_on`.
- `scripts/birdseye.wps` (5): O opens the map; a Column is placed from above and selected with the hand; O drops the player by it. Full regression green (83 unit tests, all scripts). Installed.
- Next (helper round 6, with the paint bucket): help rows and the F2 card for O, and in the map the hand's box drag takes whole columns (lowest to highest block in the rectangle).


## Editing round 5 merged (2026-11-01 night, helper lane overlay, base22 -> base23)
- Multi-select pieces (Shift+click), Push/Pull (P with the hand, `stamp::face_region` / `push_pull` / `push_cells`, VCB typed distance), copy arrays (Ctrl on let-go, x5 / /5 + Enter).
- One conflict (main.rs `interact`: map-mode reach vs the Push/Pull block) resolved by keeping both. 85 tests pass; edit5 137/137 at 1600 and 1920, birdseye 5/5, conn_test 3/3. Installed to the play copy (hash checked). Backup: D:/WorldPlanner_backups/premerge_edit5. New base: D:/WorldPlanner_lanes/base23.

## Structures, true round masonry, paint mode (2026-11-01 night; user: "improve the app, map building only")
- `src/structures.rs`: STRUCTURES row (`Kind::Gen`, `structures::GenTool` in `Props.gtool`): Tower, Square Tower, Keep, House, Chapel, Wall Run, Gate Tower, Terrace, Round Foundation (voxel blueprints + arch pieces: ladders, crowns, facings; pasted with `paste_grounded`, auto-dressed, dresser tops dropped when the structure brings its own), Crag (`crag_into`, terrain densities unioned into the ground). Footprint drag or click; [ ] height, B style, T seed, R/M; the front turns to the camera. Tests: limits/doorways/ladders.
- `src/arch/round.rs`: "Round Facing" (smooth skin `SKIN_V` 0.85 voxel out from a voxel circle; pts: centre, base rim, top rim, centre-line points = string courses, rim pairs = openings; reveals; LOD via `detail`) and "Round Coping". Top mode fits traced round rims to circles (`fit_circle`, ring at rad + `SKIN`); a hand-placed facing hangs to the lowest ground round it. Generated facings on a structure's base reach down to the ground after placement (main.rs Gen branch).
- Round 6 (helper) merged: texture paint mode (`src/texpaint.rs`, `Piece::paint`, voxel ids 20..35 paint-only). Merge backup premerge_paint6; base24. Scripts: structures 13/13, round 15/15, paint6 65/65, edit5 137/137; 93 tests.
- Next: VCB typed dims (helper round 7), skins follow later voxel edits (ruin tools), more structure types (cloister, bridge spans, stair forms), crag erosion/look, far LOD for buildings.

## Roofs, House Row, MY STRUCTURES, mode bar, site clearing, VCB merged (2026-11-02 early)
- `src/arch/roofs.rs`: "Gable Roof" (pts: eave rectangle, ridge point, wall corner; `w` = gable panel material; slates per course, holes + rafters on ruin; walkable `gable_floors`; Top mode fits `fit_rect`). Houses and chapels emit it instead of voxel roofs. `placed()` keeps point order for Round Facing / Coping / Gable Roof when mirrored.
- `structures.rs` House Row (lots 10..18 voxels, per-lot house(), alleys); main.rs Gen branch orients the row along the dragged long side.
- `src/prefabs.rs`: MY STRUCTURES row (`Kind::Prefab`), `pick` (6-connected building flood, foundation courses trimmed), hand double-click (bare blocks only, not on pieces / with Shift) picks a building + the pieces on it, Ctrl+S opens the egui naming prompt (`naming_ui`, also reads ButtonInput Enter/Esc for scripts), `prefabs/<name>.wbp + .arch.txt`, Ctrl+Del twice moves to prefabs/.trash.
- `src/modebar.rs`: nine mode tabs (egui Area placed clear of every other top box via `Ux.boxes`), sub-tabs per mode, per-mode last row, Alt+1..9 (digits skip slot picks with Alt). Toasts moved to top 128.
- `src/site.rs`: Del on a bare-ground box -> pad preview (median ground), [ ] level, B graded 45 deg / sheer, Del/Enter applies (cut to world top, earth fill, gravel top), TERRAIN row "Clear Site" entry (Kind::Select).
- Helper round 7 (VCB typed sizes, `src/vcb.rs`) merged (premerge_vcb7, base25). Helper round 8 (SketchUp inference snapping) in progress in the overlay lane.
- Scripts: structures, round, prefab, modebar, site, vcb7, edit5, paint6, birdseye, conn_test.

## Game-engine round 1: G0 gate + platform start level (2026-11-05, builder lane)
- Profiles (Cargo.toml): `release` = the gated build (opt 3, line-tables debug info in a split .pdb, unwind);
  `dist` = release + thin LTO, codegen-units 1, debuginfo stripped (for G3 packaging). `profile.dev` untouched.
  Release clean 445 s, incremental ~65 s (main crate only). Dist times: D:/WorldPlanner_bench/g0/build_times.txt.
- `tools/gate.sh <tag> [--baseline]` runs the plan's five gates on the release exe, one PASS/FAIL line each plus
  SUMMARY; logs, csv and shots in D:/WorldPlanner_bench/<tag>/. G1 build (fails if any src file gains warnings
  vs g0/warnings.txt), G2 `golden_chunks` hashes == g0/golden.txt, G3 mountain bench (WP_NO_DEMO, novsync)
  mean and p99 frame time +3% max, peak RAM +5% max (tools/gate_mem.ps1), cold start (terrain.cache deleted)
  and warm start logged as "ready" = launch to the script start (world streamed + 60 calm frames), G4 PSNR of
  the 44 `--shots` views plus scripts/gate_shots.wps (3 mountain views + 1 play-camera view) >= the g0
  noise floor - 0.5 dB, G5 smoke (platform boots, scripts/gate_smoke.wps, exit 0, nothing new in logs/).
  `GATE_ONLY=3,4` runs a subset (appends to gate.txt). Numbers: tools/gate_stats.py (a file, no stdin python).
- g0 baseline (unmodified code, release): hashes as in bench.rs; bench run 2 (20:59, machine quiet) mean
  6.05 ms, p99 22.97 ms, RAM 2143 MB, cold 26.5 s, warm 9.0 s. Run 1 (7.02 / 24.75 ms, overlapped UDK
  launches) is kept in g0/run1. Shot noise floor 34-65 dB per view, except hamlet_throne 12.3 dB.
- Platform (src/platform.rs): map maps/platform (biome "platform", first in BIOMES so New Map defaults to it,
  fixed 48 m x 128 m). Flat `Gen::from_heights` floor covered by a 48 x 48 x 2 m Stained Plaster slab of
  building voxels, one 2 m Castle Stone cube at the centre, a grid-line mesh 5-7 mm above the slab (1 m thin,
  4 m bold), the usual sky/sun/fog; no backdrop, far tiles, terrain cache or demo scene. Player starts 10 m
  south, 2.5 m west of the cube, facing north. A plain start (no args, or only --play) opens it, `--last`
  reopens the map opened last, `--world` is unchanged; maps::ensure_platform rewrites a missing map.txt. The
  mountain (maps/b_mountain) is listed as "Starting Land (backup)". bench::first_frame logs "first frame
  N.NNs after launch". Platform: first frame 2.5 s, ready 3.9 s (mountain cold ready 26.5 s, warm 9.0 s).
- Gotchas: (1) textures::asset_path returns the relative "assets", which Bevy resolves against the exe's
  folder: a directly launched exe (play_game.bat, gate runs) loads no characters/mannequin.glb. gate.sh sets
  BEVY_ASSET_ROOT; fix it in code before G3 packaging. (2) Shots are timed by wall clock (grass wind, TAA
  history): under machine load PSNR drops 1-12 dB with no content change, so run G4 on a quiet PC.
- Dist: clean 650 s, incremental 335 s (thin LTO over one unit). r1 gate (quiet PC, 21:35): G1, G2, G3 (mean
  -2.0%, p99 +1.1%, RAM +1.9%), G5 PASS; G4 FAIL, deterministic (cliff 37.2 dB vs floor 49.7 in two runs):
  open, see RESUME_G1.md. Mountain first frame: cold 22.7 s, warm 5.1 s; platform 2.5 s.

## Game-engine round 1b: G4 look gate made deterministic, asset root (2026-11-05, builder lane)
- Reverted the round 1 brief error: maps/b_mountain/map.txt is back to `name Test mountain` (976bff9). The backup start
  is the `worlds` level ("Starting Land" in the map picker), untouched; the platform stays the plain-start default.
- G4 cliff (r1 37.2 dB < g0 floor 49.7) was NOT caused by the round 1 code. Bisect with tools/gate_one.sh (one --shots
  run, one shot's PSNR vs g0): b_mountain map.txt reverted 38.5 dB; `bench::first_frame` removed 40.4; the whole
  976bff9 src (baseline code, release profile) 39.5 with 3 views and 40.5 with all views; baseline src vs r1 36.9.
  The baseline code no longer reproduces its own g0 shots: the shots were timed by the wall clock (Bevy's
  Time<Virtual>: startup, streaming-busy frames and load all move the game time of a capture: water, clouds, fire,
  character idle) and caught at frame 50 whatever the TAA jitter phase (FrameCount % 8, Bevy's Halton offsets),
  so every edge and grass blade moves between runs. g0's pair (49.7) and r1's pair (67.2) agreed by luck of timing.
  (A WP_VIEWS subset also shifts the frame count, so gate_one.sh runs all views by default.)
- Fix (src/shots.rs run_shots, main.rs setup): a deterministic shot clock. `TimeUpdateStrategy::ManualDuration`:
  the game clock steps 1/60 s per frame only while a view settles (frames 0..50 and after the capture window) and
  stands still (1 us) during startup, streaming-busy frames and the capture wait; the capture is the first frame
  from 50 on with FrameCount % 8 == 0. New look baseline D:/WorldPlanner_bench/g0b = 976bff9 src + only this capture
  patch, shots recorded twice (its G1-G3 files are copies of g0). gate.sh defaults to g0b.
- G4 now leaves out shots whose baseline floor is under 30 dB (or missing, -1) and prints them on an `UNGATED G4`
  line (tools/gate_stats.py LOOK_MIN). g0's -1.0 dB arch_* floors were run 1's missing shots_b files (g0/run1),
  not a real floor; the g0 run 2 floor had hamlet_throne at 12.3 dB (camera inside the animated flood water).
- Asset root (textures::asset_root): BEVY_ASSET_ROOT if set, else the exe's folder or the nearest one above it
  with `assets/`, else the working dir; the AssetPlugin gets `<root>/assets` absolute, so a directly launched exe
  (play_game.bat) loads characters/mannequin.glb.
- r1b gate (PC busy, 3ds Max open): G1, G2, G5 PASS; G3 FAIL mean +9.5% (not on the changed code paths; rerun quiet);
  G4 FAIL, 13 shots under their g0b floor: the shot clock lifts the floors but pairs still differ 38-55 dB. Open,
  see RESUME_G1.md. Direct launch (no BEVY_ASSET_ROOT): "Character ready: characters/mannequin.glb", smoke_ok.

## Game-engine round 2 (A1a): deterministic capture, A/B perf gate, camera sanity (2026-11-05 night, builder lane)
- **Capture (src/shots.rs `Capture` + `drive`, last in Update):** every shot (`--shots` view or script `shot`) runs
  Wait > Settle > Hold > Still > Save. Wait/Hold freeze game time (ManualDuration ZERO) until streaming (queue, ring,
  mesh tasks), far tiles, the character glTF + bind, `PipelineCache` waiting pipelines (counted in the render world)
  and water meshes are idle for 3 frames. Settle sets Time<Virtual> to `shot_time(name)` (FNV of the name) less
  50 steps, FrameCount to a fixed value, resets TAA, then steps 50 x 1/60 s (water, fire, character, exposure). Still
  sets FrameCount again (SSAO/shadow/fog noise and TAA jitter are FrameCount-driven, %64 not %8), resets TAA, renders
  16 still frames, captures. Scripts with `shot` ops run on the capture clock: time steps only on world-ready frames
  and the script only advances on those. Chunk meshes finished on the capture clock are held for the whole batch and
  committed in chunk order (streaming.rs). Water re-mesh ignores its 0.05 s throttle on a zero delta (main.rs).
- **Result (tools: D:/WorldPlanner_bench/det.sh, two runs of the same build, 48 shots):** before (r1b) pairs 38-55 dB;
  now 21 shots bit-identical (inf), the rest 60.8-114 dB (lowest village_close 60.8, hamlet 74.9, ab_foot 81.3,
  lake 82.0). Not bisected further this round (suspects: water surface, grass near the camera).
- **G3** is an interleaved A/B (base1 lane1 base2 lane2, medians) against the persistent worktree
  D:/WorldPlanner_base (detached master, own target/; gate.sh checks out master and rebuilds when it moved).
- **G4** baseline g0c (lane = master d1ef156 + this capture code): three shot runs, floor = min over the pairs;
  NONDET lists floors that are not inf. **BADCAM:** each shot prints `SHOTCAM {json}` (sky %, near-clip %, camera in
  solid/water, subject, readiness timeouts); gate.sh prints a `BADCAM G4 look:` line (a flag, not a fail). Fixed:
  ab_foot (inside the terrain under the grass, now `^8` over the ground). Still flagged (main.rs fixed views, open):
  sky (half the frame is a wall), gallery_wall_a (inside a wall, sees through it), gallery_wall_b, gallery_loggia,
  arch_ladder (ceiling 0.7 m away). hamlet_throne is no longer in the flood water at its fixed time (108 dB pair).
- `tools/gate.sh r2` (vs g0c and the base A/B; the first G3, two pairs, failed on one slow lane run, 6.61 vs
  6.20 ms: G3 now runs three pairs and takes true medians, rerun with GATE_ONLY=3):
  PASS G1 build: cargo build --release rc=0 in 1s, 38 warnings
  PASS G2 bit-exact: golden start 0x68f4378d7e0f1fda 0x634aa94df20bae04 0xcf2d76731d2da4d5 | mountain 0x920daa2845459418 0x3fe343a0598bb623 0xdf5d95a2f9ce288
  FAIL G3 perf: A/B vs base 3443b48: lane mean 6.41 ms (+4.1%) p99 23.65 ms (+2.4%) ram 2129 MB (-1.0%); base mean 6.16 p99 23.09 ram 2152; runs mean/p99/ram base 6.05/22.04/2174 6.26/24.14/2129 lane 6.61/23.90/2159 6.20/23.41/2099; start cold 27.5s warm 8.7s
  PASS G4 look: 48 shots gated (37 with a non-deterministic floor), lowest hamlet 65.83 dB
  BADCAM G4 look: sky (in solid; near-clip 100%), gallery_loggia (near-clip 99%), gallery_wall_a (in solid; near-clip 100%), gallery_wall_b (near-clip 50%), arch_ladder (near-clip 53%)
  PASS G5 smoke: rc=0, ready 3.94 s (first frame 2.52 s), logs/ 0 -> 0 files
  PASS G3 perf: A/B vs base 3443b48: lane mean 6.28 ms (+0.2%) p99 22.99 ms (-0.7%) ram 2158 MB (+0.5%); base mean 6.27 p99 23.15 ram 2147; runs mean/p99/ram base 6.27/23.15/2146 6.34/23.39/2147 6.19/22.14/2188 lane 6.28/22.99/2149 6.13/22.29/2158 6.28/23.77/2187; start cold 27.6s warm 9.2s

## Game-engine round 2b (A1 Agent API): --serve JSON-RPC, wpctl, captures, BADCAM views (2026-11-05 night, builder lane)
- **Server (src/serve.rs):** `--serve [port]` (47800), 127.0.0.1 only, off by default. Listener thread
  -> one channel -> exclusive system `pump` (PreUpdate, after input, before `script::tick`), one
  request at a time in order (ping/status answer at once). Replies capped at 4 KB (`limit` up to
  64 KB, over = error -32001 with a hint). Serve mode = `script::active()` with an empty Script on
  the capture clock (fixed 1/60 s steps on world-ready frames); `script.run` loads .wps text into it
  (`Script::load/done/report/set_pose`). The capture window config (no focus, WP_HIDDEN) applies.
- **Captures** reuse shots.rs `Capture` (new: `begin_at` game-time override, `fov`, `last` SHOTCAM
  json, `readiness()` bits). Builder UI hidden unless `ui:true`. capture.sheet composes cells with
  the image crate and a 3x5 digit font; capture.frames steps game time by `step_s`; tools/gif.sh.
- **wait_ready** = start barrier + streaming/far/pipelines/assets idle. Water is NOT waited on: with
  game time running the demo flood never settles (first probe timed out on it); captures freeze
  time and wait for water themselves.
- `--serve` alone loads `worlds` without the demo; add `--demo` for the --shots scene.
- **map.load** relaunches the exe on the new map and the same port (the plugin retries the bind
  15 s); wpctl reconnects and prints the new server's wait_ready.
- **build.place** not exposed: arch placement pushes `Step { arch: pieces }` inline in the tool
  systems (arch/mod.rs 2698, 2718, 2742; `Step::labeled` 2143), props/lights/markers likewise via
  tool state; a clean `place(kind, id, pos, yaw) -> Step` helper is the next step.
- **BADCAM fixed** (main.rs views): sky (vista eye 34 m up, looking away from the cliff 12 deg up:
  sky 78%), gallery_wall_a/b (gaps between towers, 5 m off the wall), gallery_loggia (inside its
  open NW corner), arch_ladder (old eye was inside the building east of the tower; picked from a
  capture.sheet of 6 candidates). **g0c re-recorded from the lane** (3 runs); old copy g0c_r2.
