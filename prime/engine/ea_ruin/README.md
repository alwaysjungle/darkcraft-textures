# ea_ruin: hand-ruin tools for the level editor

A pure Rust crate (depends only on `ea_voxel` + `bevy_math` + `serde`, so it compiles in seconds). It operates directly on `ea_voxel::World`.

## API (for the editor helper)
```rust
let mut stack = ea_ruin::RuinStack::default();          // keep one per document
let res = stack.apply(&mut world, RuinOp { kind, at: hit, radius, strength, seed });
// res.touched   -> chunk coords to remesh (also inserted into world.dirty)
// res.fragments -> split-off chunks from Break (mesh via ea_ruin::fragment_world + mesh_chunk)
// res.debris    -> small rigid debris props (pos, size, mat, yaw) for the prop layer
stack.undo(&mut world) / stack.redo(&mut world)          // exact byte restore, returns chunks to remesh
```
Tools (`RuinKind`): `Chip`, `Crack{dir,depth}`, `Crumble`, `Erode`, `Break{normal}`, `Collapse{normal}`, `Moss{steps}`.
- Every op is deterministic from (op, world), so the editor can also keep `RuinOp`s in its doc op list and replay them after `World::reset`. That fits the editor's current snapshot/replay undo.
- Blending is automatic. Rubble is written as organic (`build=0`) voxels with smooth-min into the same field, so surface nets melts it into the terrain. Damage only changes SDF, so material weights and the height-blend shader carry over.
- Moss writes `moss_mat()` (currently `SOIL`, because the palette has no moss). It creeps from `stack.damage` (voxels exposed by earlier ruin ops), favouring up-facing and sheltered surface.

## Requests to the voxel/editor owner
1. Add a moss/ivy material to `ea_voxel::PALETTE` and set `ea_ruin::MOSS_MAT` to it.
2. A public `World::set_voxel`. ea_ruin currently writes `Chunk` bytes directly and re-derives the private quantisation (`Q = 127/(2*VOX)`). If the voxel encoding changes, update `ea_ruin` too.
3. Editor UI: a brush cursor at the raycast hit. LMB applies the selected ruin tool; radius and strength sliders; the normal for Break/Collapse comes from camera right × hit normal, or drag direction.

## Proof
- `cargo test --release` (5 tests): each tool changes the field, and undo then redo is byte-exact. Replay is deterministic. Crumble spills organic rubble. Break splits off a meshable fragment. Moss creeps.
- `examples/ruin_demo.rs` writes `out/ruin_demo.png` (left pristine, right ruined). All 8 ops take about 17 ms on the box CPU.

## Honest gaps
Fragments aren't physics-simulated: Collapse drops them straight to the ground as heaps, and Break leaves them in place for the editor to handle. Crack is a voxel-resolution groove (0.5 m voxels). Hairline cracks need decals or the shader. Moss is a material swap, not a mesh, so there's no hanging ivy or grass cards yet. It's too aggressive on vertical faces at high strength. Erode is a convexity push, not real hydraulic erosion. Not yet wired into the editor UI.

## Pass 2 (2026-10-31)
- **Moss = overlay**, not a voxel material: `RuinStack::moss()` (IVec3 -> 0..1), `moss_at(p)` for vertex weights, undoable via `Patch.moss`. Top faces get dense moss; walls get light moss (<=0.3, only next to damage). Render it as MT25 "Ruin moss" (assets/materials/MT25, height-blended).
- **Physics**: `Break { normal, simulate: true }` (default) and `Collapse` run rapier3d 0.36 (`physics::settle`, 60 Hz, max 10 s, convex hull from voxel corners vs static trimesh of nearby chunks). Pieces are re-stamped into the field where they rest (`physics::stamp`, which goes through the undo writer). Break leaves no floating fragments. `RuinResult.settled` holds the poses.
- **Decals**: `Decal{kind: Hairline|Drip, pts, normal, width}` in `RuinStack.decals`. Crack emits 1-3 cm branching hairlines; Erode adds fbm pitting plus drip streaks running down from top edges. Undoable.
- **Foliage**: `foliage::cards(&world, &stack, seed)` returns grass tufts on mossy tops and ivy strips under ledges.
- **Voxel API**: the editor helper has already added `World::set_voxel / raw_voxel / put_raw_voxel / chunk_of`, and ea_ruin now uses them. Still requested: a moss/overlay channel in the editor's mesher (use `moss_at`), and decal and card rendering in the editor.
- Demo: `examples/ruin_demo_v2.rs` writes engine/ruin/out/ruin_demo_v2.png (copied to out/).
- Known gaps: ivy is sparse (4 cards in the demo); in the demo, the settled pieces land behind the wall and are hard to see; the MT25 bake script was not saved (tools/bake_moss.py missing).

## Pass 3 (2026-10-31)
- `tools/bake_moss.py`: reproducible MT25 bake (Worley cushion clumps + spectral noise, tileable). MT25 was rebaked with it at seed 25 (linear albedo mean 0.212/0.235/0.182). The pass-2 textures are in /tmp/MT25_pass2_backup.
- **Presets** (`presets::expand(&world, Preset, lo, hi, seed, amount) -> Vec<RuinOp>`): Weathered, BattleDamaged, AbandonedCenturies, Burned. A preset only expands to plain ops, and `RuinStack::apply_all` applies them as separate undo steps. So you can re-roll the seed, edit or drop single ops before applying, or undo and redo one op at a time afterwards. Every preset ends with a `Settle` pass.
- **`RuinKind::Settle`**: finds build pieces left without support and drops them with rapier, so there are no floating chunks. Support also counts build sitting flush on terrain; this fixed a bug where a whole wall standing on flat ground was detected as loose.
- **`RuinKind::Scorch`**: a soot overlay (`soot()`, `soot_at(p)`) shaped like a plume that climbs walls, with a noisy edge. It can be undone. Foliage is skipped where soot is above 0.5.
- **Ivy**: `Card.pts` holds the vine polylines, which hang and crawl and hug the surface. They spill over ledge lips and grow from wall moss, capped at 120 per stack. In the demo, weathered gets 91 vines and abandoned gets 120.
- Demo: `examples/ruin_demo_v3.rs` shows pristine plus the 4 presets at seed 7, from an elevated view with dark rings under the settled chunks. It writes engine/ruin/out/ruin_demo_v3.png.

## Pass 4: real material rendering (`--features render`)
`ea_ruin::render::RuinRenderPlugin` is an optional bevy plugin; the core crate is still bevy-free.
- **Stone**: each chunk's triangles are split by their dominant palette slot. Each slot gets a `WeatheredMaterial` (ea_materials, triplanar) with soot in vertex G (`soot_weight`, contrast-boosted). Triangles are re-oriented to match their normals because mesh_chunk winding is inconsistent, so culling needs this.
- **Soot**: a multiply-blend unlit shell, rgb = 1 − 0.88·soot. On its own the shader's G mask only darkens about 50%.
- **Moss**: MT25 overlay shell (+1.2 cm) using `materials/MT25/albedo_h.png` (A = clump height), the MT25 normal map and ORM. Vertex alpha = min(2.5·moss, 1) and the mask cutoff is 0.22, so moss is height-blended and suppressed where soot is present.
- **Cards**: grass is three crossed `ruin/grass_tuft.png` quads. Ivy is leaf-sprig strips along each vine from `ruin/ivy_leaf.png`, one flat plus one lifted strip per segment, all alpha-masked and double-sided. Decals are drawn as dark strips.
- **Integration**: add `RuinRenderPlugin`. Either insert `RuinScene` and set `dirty` / `all_dirty`, or call `spawn_chunk(…, chunk, offset, clip)` and `spawn_dressing` from the editor's own rebuild. Tag/despawn with `RuinChunk(k)` / `RuinDressingMesh`.
- **Required**: `ImagePlugin { default_sampler: ea_materials::repeat_sampler() }`. Without it triplanar textures clamp and turn into flat smears.
- Textures are baked by `tools/bake_cards.py`.
- Physics: 2 solver iterations, 1 stabilization iteration, sleep thresholds 0.5 with 0.25 s, cap of 360 steps. Preset physics ops went from 257 to 146 ms in release and 1899 to 1553 ms in debug. Sim steps went from 451 to 321.
- Demo: `cargo run --release --example ruin_demo_v4 --features render [-- close]` writes out/ruin_demo_v4.png and out/ruin_demo_v4_closeup.png.

## Pass 5
- **Moss = library MT25 "Ruin moss"** via `ea_materials::material("MT25")` (albedo swapped for baked `albedo_h.png`, Mask 0.22).
- **New ruin types** (`stains.rs`, undoable overlay layers `stains::Layer{Blood,Water,Frost,Rot}`; `RuinStack::stain/stain_at`):
  `RuinKind::Blood{dir}` (spray + floor pools + `DecalKind::BloodDrip` runs), `Flood{level}` (wet band + tide lines → shader R/B),
  `Frost` (up/windward faces + crystals; shell + B), `Rot{steps}` (Caelid/Haligtree scarlet-rot creep + bloom tufts).
  Presets: `Bloodied`, `Flooded`, `Frozen`, `ScarletRot` (`Preset::ALL` now 8).
- **Arch pieces** (`arch.rs`): `blueprint(root,id)`, `placed`, `stamp`, `stamp_piece` read `assets/arch/blueprints/<id>.json` (no ea_arch/bevy dep)
  and stamp the piece as build voxels so every tool/preset applies. GLB meshes themselves stay immutable: the editor should swap the GLB for its voxel blueprint when the user ruins it.
  Note: `st_blo_cathedral_ward__buttress` is authored 8 m forward (+Z) of its origin.
- **Area brush** (`area.rs`): `AreaBrush{lo,hi,preset,seed,amount,falloff,cell}` → `area::expand(w,&b)` = per-8 m-cell presets with soft-edge falloff, one final Settle; apply with `apply_all` (normal undo).
- Render: `ChunkLayers{stone, soot, overlays}` (moss/blood/frost/rot shells, `RuinAssets::overlays[OV_*]`), `soot_weight_n` (neighbour max: fixes light lines on faces exposed after burning),
  debris spawned by `spawn_all`/`spawn_dressing` with burned-area char (`debris_soot` + multiply shell).
- Demo: `ruin_demo_v5 -- row N | close N` → `out/ruin_demo_v5.png` (3×3 cathedral walls), `out/ruin_demo_v5_closeups.png`.

## Pass 6
- **Tide lines**: `OV_TIDE`/`OV_SALT` strips cut geometrically from stone triangles at `stains::tide_lines` (dark band + pale salt band, sub-voxel, read at distance). Flooded waterline now depends on bounds only, so area-brush cells share one continuous level.
- **Scarlet-rot flowers**: baked `ruin/rot_flower.png` (crimson→orange petals, pale core, colour-dilated straight alpha), unlit Mask 0.5 cards.
- **Sub-voxel stain detail**: `splats.png` atlas (blood / frost / rot / salt) projected as jittered, spun surface quads on stained voxels (dressing mesh #7); stain shells tile at 1.4.
- **Preserve thickness**: `presets::expand` is now guarded (`PRESERVE_DEFAULT` 0.35 m); `expand_raw` unguarded; `presets::guard(w, ops, keep)`, `presets::thickness(w,p)`; `AreaBrush.preserve: Option<f32>`. Through-holes on a 0.8 m wall: 342 → 46 (test).
- **Ruin preview**: `preview_meshes(w, st, ops, clip)` → cyan hologram of the result + ember-orange ghost of removed stone (+ ghost debris); `spawn_preview`. Turnkey: `RuinPreview{ops, active, commit, version}` resource (plugin hides real chunks under the ghost; `commit` applies as undo steps). Preview applies+undoes ops, so it clears the redo list.
- Demo: `ruin_demo_v6 -- row 0|1 | close 0|1|2|3|6` → `out/ruin_demo_v6.png`, `out/ruin_demo_v6_closeups.png`.

## Pass 7
- **History-safe preview**: `preview_meshes(&w, &st, ops, clip, settle)` runs on `fork_world(w)` + `RuinStack::fork()`; real world/undo/redo untouched (test `forked_preview_leaves_world_undo_and_redo_alone`). `redo_len()/undo_len()` added.
- **Fast preview**: only touched chunks meshed; physics Settle skipped by default (`RuinPreview.settle`); rebuilds on `released = true` or after `debounce` (0.25 s) of a stable `version`, never per frame; `last_ms` for HUD. Full-wall area brush: ~0.9 s incl. expand (was ~9 s).
- **Slowdown root cause**: `Shape::aabb` is very conservative for rotated boxes, so `arch::stamp` bounds were 22×15×14.5 m for a 17×15×~10 m wall → area brush tiled extra cells (2× ops) and its Settle covered a ~15 m sphere. `arch::stamp` now returns voxel-exact build bounds; area Settle radius = horizontal half-extent + 1 m.
- **Rot**: shell alpha is a 6-neighbour blurred field lifted to ≥0.55 where covered (texture alpha shapes the edge, no vertex checker); denser rot splats.
- **Blood**: splat cell re-baked (lumpy pool + round droplets, no radial strokes); fewer drip runs.
- Demo `ruin_demo_v7` → `out/ruin_demo_v7.png`, `out/ruin_demo_v7_closeups.png`. Note: arch blueprints were updated (16:55; buttress is now a flying buttress attached at z = 0).

## Pass 8
* **Rot texture repetition**: scarlet rot is drawn as two shells. Each has stochastic tiling: every 1.6 m cell gets a random UV rotation and offset (the second shell's grid is shifted half a cell and its UVs are rotated 35° and rescaled). The two shells are cross-faded by ~7 m macro noise, coverage varies at ~2 m, and a macro tint is stored in vertex RGB. Rot, blood and algae shells get the tint.
* **Blood smears at wall bases removed**. The cause was the overlay vertices being shared across triangles with different projection axes: a wall triangle touching a floor-projected vertex picked up (x,z) UVs and stretched vertically. Overlay vertices are now keyed per (vertex, face axis), and the axis comes from the face normal. Also, blood pools only form on true floors (n.y > 0.55), and drip decals start ≥ 0.9 m above the floor and stop 0.35 m short of it.
* **New stain layer** `Layer::Algae`, rendered with the `OV_ALGAE` shell (slimy MT25).
* **New ops**:
  * `Sag { drop }`: parabolic downward shift of build voxels. Posts compress and decks/roofs move.
  * `Sunk { level, depth, tilt }`: shifts the structure down, waterlogs below `level`, and adds an algae band.
  * `Algae { level }`.
* **Swamp presets** (`Preset::SWAMP`, `Preset::EVERY`): SwampRotting, SwampSagging, SwampAlgae, SwampWaterlogged and SwampCollapsedStilts. CollapsedStilts finds sub-voxel posts with `presets::stilts`, breaks 1–3 on one side, sags that corner and settles the rest. `Preset::ALL` is still the 8 stone presets, so the editor's `ALL[i % 8]` keeps working.
* **`water` module**: `WaterLevel` trait, implemented for `f32`, `NoWater` and `Option<T>`, plus `ea_water::WaterSim` behind feature `water`.
  * `water::sunk(...)` and `presets::expand_with_water(...)` resolve the waterline once and bake it into the op. The order is: water sample (centre + ring), then the fallback level, then terrain + 0.3 m.
  * After applying an op, call `WaterSim::terrain_changed`.
* Demo: `ruin_demo_v8 row 0|1|2 | close N`.

## Pass 9
- Sag/Sunk tuned to read at wide-shot distance: deeper sag (0.9–1.8 m), swamp sagging adds a 5–9° WallLean, waterlogged tilt ±0.09; Sunk ops emit tide-stain strips at level+0.05/−0.35/−0.9 m. Algae brightened (MT25 tint 0.62,0.86,0.30 + faint emissive).
- New hand brushes: `SmoothBreak{normal}`, `ColumnTopple{dir}`, `RoofCaveIn`, `WallLean{dir,angle}`; all undo exactly (test `pass9_brushes_change_and_undo_exactly`).
- `shift_v` now samples the SDF trilinearly so shear/sag is smooth, not 0.5 m steps.
- `water` feature compile-tested against ea_water (tests/water_feature.rs passes). Rapier: no mismatch — bevy_rapier3d 0.37 depends on rapier3d 0.36.1; lockfile has a single rapier3d, so no workspace change was made.
- Known: ColumnTopple shafts come out blobby (stamp over-fattens rotated thin shafts).

## Pass 10 — thin topple + hand tools
- **Column topple** now snapshots the cut shaft's SDF and stamps it rotated by trilinear resampling (`hand::Snap`/`stamp_snap`), no voxel dilation: shaft stays its real width (test: axis cover 18/18, z-width ≤ 1.6 m).
- `rubble_pile` fix: apron uses true horizontal distance, removing the flat "slab" plateau small piles made (also changes pass-7 rubble visuals slightly).
- New `RuinKind`s (all undoable via Patch): `ArchCollapse` (keystone slot + haunch shift + rapier-settled fall + rubble), `StairBreak{dir}`, `FloorHole` (ragged hole + dangling/stub/fallen `Plank` decals), `Overgrowth{steps}` (`Vine`/`Root` decals + moss), `BrokenWindow{normal}` (diamond-quarry `Lead` cames, `Glass` panes/shards, bent lead, floor glitter).
- New `DecalKind`s: Plank, Vine, Root, Lead, Glass; `RuinAssets` gains plank/root/lead/glass materials; `dressing` returns 11 meshes.
- Demo: `cargo run --release --features render --example ruin_demo_v10 -- row N|close N`.
- Known: thin (sub-voxel) decks like `engawa_deck` can't be holed — use voxel-thick decks. Editor catalog still lists `Preset::ALL` only (new tools are API-level).

## Pass 11
- **Render fix (global):** ea_voxel's dual-contoured build cells come out with INWARD vertex normals (terrain is fine), so build surfaces were lit inside-out — the toppled columns' "hollow shell" look. `render::orient_normals` flips each quad to agree with the SDF gradient; used in `chunk_layers` and previews. Topple also snapshots the positive band, snaps the fall to a grid axis (exact 90° resample), spawns rubble before stamping.
- **Arch collapse:** slab slot across the span (both skins), shift only outside the slot, slot re-carved after physics → no lintel strip across the gap.
- **Stair break:** larger gap/drop, taller rubble + side spill piles; reads in the wide row.
- **Floor hole, thin decks:** detects sub-voxel sheets (field min in (-0.1, 0.225)) and cuts there, adding rim planks + dangling planks. Caveat: such sheets never go negative in the SDF, so the voxel mesher does not draw the deck itself (only posts) — the hole/planks are correct but the slab needs the arch piece meshes to be visible.
- **Ruin paint** (`RuinKind::Paint { stroke: [x,y,z,intensity]..., normal, mix }`, `paint.rs`): the stroke is resampled into dabs (~0.7 r). Each dab gets a light erode base coat, then one tool from a weighted mix by intensity — low: erode/moss/vines; mid: chips, cracks along the stroke; high: crumble; intensity peaks ≥0.9 get a breach with rubble. `PaintMix {weathering, damage, growth}` scales families. Whole stroke = one undo step (undo now replays overlay diffs in reverse). `paint::plan` exposes the dab ops.
- Demo: `ruin_demo_v11` (12 panels, rows 0–3). Tests: `tests/pass11.rs`.

## Pass 12
- **Sawtooth panel edges fixed:** `chunk_layers` culled whole triangles by centroid against the clip box. It now keeps any triangle with a vertex inside and clamps outside vertices onto the box (x/z) → straight edges (test `clip_edge_is_straight`).
- **Thin pieces (`pieces.rs`):** build boxes thinner than 0.225 m (posts, planks, boards — invisible/aliased in the 0.5 m voxel field) load as oriented boxes via `pieces::stamp_split`, live in `Ctx::pieces`, diff in `Patch::pieces` (same undo stack), render as subdivided meshes (oak MT11 / waterlogged MT27 / rotted MT28) with per-vertex waterline/algae/moss/decay tint (`render::spawn_pieces`, called by `spawn_all`).
- **Swamp ops:** `StiltSag { level, dir }` (posts tilt 5–18° about their foot, sink 0.15–0.65 m, rot; boards they carry follow the IDW-interpolated head displacement), `PlankSink { level }` (boards near the waterline sink with dip/roll/skew, ~25% float loose, the rest sag), `WaterlineCreep { level, height }` (voxels: algae band + moss limited to `height` above the waterline, noisy front; pieces: renderer tint), `WoodRot` (dark decay via soot shell + piece decay; rotted-through pieces snap).
- **Paint on wood:** `PaintMix.surface` (Auto/Stone/Wood; Auto = thin pieces or oak voxels under most dabs). Wood swaps erode→damp algae, chip→thin grain splits, crumble/breach→WoodRot (+ light WoodRot base coat).
- Limitation: voxel (thick) parts of a blueprint do not follow sagging stilts.
- Demo `ruin_demo_v12` (9 panels), tests `tests/pass12.rs`.

## Pass 13 (engine/ruin)
- StiltSag rigidly moves thick voxel build content above the stilt heads (`hand::rigid_follow`, snapshot + plane-fit tilt, exact undo/redo; tests/pass13.rs).
- Algae: dark green-black, glossy (roughness 0.06, clearcoat) overlay + glossy algae shell on thin pieces, distinct from matte moss. Wood rot: blotchy dark patches. ruin_demo_v6 compiles again.

## Pass 14 (engine/ruin)
- ruin_demo_v12 now has 12 panels: 9 thick voxel cabin on stilts (pristine), 10 cabin after StiltSag (walls drop and tilt with the stilts via `hand::rigid_follow`), 11 low waterline close-up on the pier showing the glossy algae.
- Hut paint panel: wall strokes projected onto the real surface + two WoodRot passes, so boards snap and droop; rot reads as dark blotches.
- Removed the ignored hut probe test (swamp_hut is 100% thin pieces, so it had nothing to measure).

## Pass 15 (engine/ruin)
- Voxel MT11 oak gets a warm brown tint (was reading as pale stone) - the thick cabin and oak walls now read as wood.
- Algae band on posts: darker piece tint (0.05,0.08,0.04) and a more opaque glossy algae shell.
- WoodRot soot only lands on build cells, and Crack hairline decals must be next to build voxels, so the ground under a piece-only hut stays clean.
- New tool `RuinKind::FloodDamage { mark }`: silt mounds (MT09) at post bases plus a thin silt skin; Water stain dark below the mark with a salt tide line at it; pieces below the mark set wet (waterlogged material) and +0.15 decay; render-side driftwood (`render::flood_debris`, derived from the op, so undo-safe) wedged on posts just under the mark; pale high-water collar shell on pieces (`OV_SALT`).
- Demo panels 12-14: flood damage on hut, pier, stilt platform. Tests: `flood_damage_mark_silt_wet_undo`, `flood_debris_count`.
- Known: the piece high-water collar is an opaque cream band (salt overlay ignores vertex alpha) - reads, but too uniform; the voxel tide line is subtle.

### Pass 16
`FireDamage` ruin tool (scorch, alligator char, collapsed beams, ash); flood tide line is a translucent decal; `RuinStack::mat_regions` for per-structure tint. Demo: `ruin_demo_v12 close 12..17`.
