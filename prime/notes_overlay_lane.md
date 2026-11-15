# Overlay lane report: EverAfter ruin surface effects, rendered and undoable

Lane: `D:\WorldPlanner_lanes\overlay` (base3 + the changes below). Merge base: `D:\WorldPlanner_lanes\base3`.

## What changed

New files
- `src/overlay.rs` (new module): overlay store, undo diff, save/load, shell + decal-ribbon meshes, material, plugin.
  - `Overlays` (Resource): sparse per-voxel `[u8; 8]` cells per 32-voxel chunk: MOSS 0, SOOT 1, BLOOD 2,
    WATER 3, FROST 4, ROT 5, ALGAE 6, DAMAGE 7 (EverAfter's damage mask, which Moss/Rot creep from; not drawn).
    Keyed by World Planner voxel index (= EverAfter grid index). Decals (`Decal { kind, pts, normal, width }`,
    WP metres, kind = `ea_ruin::DecalKind as u8`) with ids; kind `TIDE` (200) = flood record (centre + waterline,
    radius) so the shader draws crisp sub-voxel tide lines.
  - `ODiff { cells: Vec<(IVec3, Cell old, Cell new)>, decals: Vec<(id, Decal)> }` - the overlay part of an undo step.
    `Overlays::apply(diff, redo)`, `write(cells, decals) -> ODiff`, `cells_in(lo, hi)`, `near(chunk)`.
  - `swap(commands, &diff, redo)`: queues the undo/redo of a step's diff as a command (no extra system params).
  - `save(path)` / `load(path)` / `load_or_clear(path)`: binary `level/overlays.bin`
    (`WPOV`, version 1, channel count, cells (i32 x3 + bytes), decals (id, kind, width, normal, points)).
  - Rendering: `OverlayPlugin` (embedded `shaders/overlay.wesl`, `MaterialPlugin<OverlayMaterial>`,
    `OverlayMaterial = ExtendedMaterial<StandardMaterial, OverlayExt>`, alpha Blend, cull off, depth_bias 1500,
    NotShadowCaster). `rebuild_shells` (Update): a chunk's shell is rebuilt when its overlays change
    (`Overlays::dirty`, neighbours within 2 voxels included) or when any of its chunk meshes is replaced
    (`Changed<Mesh3d>` on `MeshMaterial3d<VoxelMaterial>` entities = voxel edit / stream reload); up to 12 per frame;
    shells of streamed-out chunks are swept every 60 frames. `build_shell` reads the chunk's own terrain / building /
    roof meshes back from `Assets<Mesh>` (the streamer keeps MAIN_WORLD data), keeps triangles near overlay voxels,
    pushes them 1.2 cm out along the vertex normal (+2.8 cm with moss for clump height, +0.6 cm frost) and writes
    per-vertex weights: COLOR = (moss, soot, blood, water), UV_0 = (frost, rot), UV_1 = (algae, tide level).
    Weights: max over the 3x3x3 grid points of value x (1 - (d/1.9 voxel)^2) from a dense padded copy of the cells.
    `ribbon`: hairline (and gouge) / drip / blood-drip decals as 2-vertex-wide strips 2 cm off the surface
    (COLOR.r = -mode marks a ribbon, G = along, B = across).
  - `spawn_pending`: spawns props queued by the startup demo (debris) once `PropAssets` exists.
  - Tests: `diff_undo_redo_and_save_roundtrip`, `sample_falls_off_and_tide_lookup`.
- `src/shaders/overlay.wesl`: procedural overlay layers, composited bottom-up as premultiplied "over":
  damp darkening + pale mineral tide lines (3 lines: waterline, -0.65 m, -1.4 m, wobble like EverAfter's
  `tide_wob`) with salt crust under them; algae (glossy green slime); moss (coverage = min(2.5 x moss, 1) as in
  EverAfter's renderer, height-blended clump edges, lighter tips); scarlet rot (blooms + bright spore heads);
  soot (near-black, vertical streaks); blood (dark red, wet sheen, glossier on floors); frost (white rime,
  crystalline edge, brighter on up faces). Ribbons: dark hairline cracks, damp drip stains, blood drips with a bead.
  Lit by `apply_pbr_lighting`, then `main_pass_post_lighting_processing` (fog, alpha).

Changed files (owned by this lane)
- `src/ruin_bridge.rs`
  - `RUIN_TOOLS` 18 -> 25: + Moss, Scorch, Blood, Flood, Frost, Scarlet Rot, Algae (same brush: wheel radius,
    Ctrl+wheel strength, LMB once per click - all through the existing Kind::Ruin handler).
  - `op_for`: 17 = Wall Lean (was the catch-all), 18 Moss { steps = r/0.5 x 2.5 + 6 }, 19 Scorch,
    20 Blood { dir = camera forward }, 21 Flood { level = aim height }, 22 Frost, 23 Rot { steps }, 24 Algae { None }.
  - `apply_op` (unchanged signature, geometry only) and new `apply_op_ov(w, &mut Overlays, op, dry)`, both via
    `apply_inner`; Flood / Algae levels are shifted by OFF like Sunk. `seed_ctx` fills EverAfter's `Ctx`
    (damage, moss, soot, 5 stain maps) from the store for the copied chunk box; `write_overlays` writes the
    patch's moss / soot / stains / damaged cells (max with the store) and its decals (shifted +OFF to WP metres)
    into the store, plus the tide record of a Flood. `Applied::overlay: ODiff`.
  - `step_of(Applied, label) -> Step`: voxels + overlay diff + debris as rubble-stone props.
  - `summary`: "N debris stones, N overlay cells, N decals".
  - `demo_overlays(...)` (shots): see "Shots demo".
  - Tests: `overlay_ops_fill_store_and_undo`, `overlay_tools_build_ops`.
- `src/props.rs`: kind 10 "Rubble Stone" (`RUBBLE`), shows up in the PROP row too; 3 displaced faceted icosphere
  meshes (`rubble_mesh`), stone material; size from the yaw (`rubble_yaw` / `rubble_size`: whole turns = size in
  cm, rotation unchanged, so EverAfter's debris size survives Step.props / props.txt / undo as plain (kind, pos, yaw)).

## Hooks in shared files (exact, for the 3-way merge against base3)

`src/state.rs` (2 hunks)
1. `struct Step`: after `pub props: Vec<(u8, bevy::math::Vec3, f32)>,` added
   `/// ruin overlay changes ...` + `pub overlay: crate::overlay::ODiff,` (Default, so `Step::labeled`, `.into()`
   and every `..Default::default()` construction keep working).
2. `Step::center`: `return None;` -> `return self.overlay.center();` (overlay-only steps can be flown to).

`src/main.rs` (9 hunks)
1. `mod overlay;` after `mod noise;`.
2. `.add_plugins(overlay::OverlayPlugin)` after `.add_plugins(bevy_egui::EguiPlugin::default())`.
3. `setup`, demo block: `let (_, vprops) = kits::village_scatter(...)` -> `let (village_ed, vprops) = ...` and
   right after it: create `overlay::Overlays`, run `ruin_bridge::demo_overlays(&mut world, &mut ovs, &ruin_kits,
   &village_ed, (village - side * 4.0, village + side * 22.0), (a, b))` (logs each line), `commands.insert_resource(ovs)`.
4. `step_history`: `overlay::swap(commands, &step.overlay, redo);` before `step.edit = back;`.
5. `struct Fluids`: `ov: ResMut<'w, overlay::Overlays>,` after `ruin`.
6. Kind::Ruin LMB block: `apply_op` -> `apply_op_ov(&mut vw.0, &mut fl.ov, &op, false)`; the step is
   `ruin_bridge::step_of(a, short)` (labelled with the tool), pushed when voxels, overlays or props are non-empty,
   after spawning its debris props with `props::spawn(&mut commands, &props.pa, ..)`.
7. `level_io` params: `mut ov: ResMut<overlay::Overlays>,` after `sky` (13 params).
8. F5: `ov.save(&format!("{LEVEL_DIR}/overlays.bin")).map_err(|e| e.to_string())?;` after the fogs.txt write.
9. F9: `msg.push_str(&ov.load_or_clear(&format!("{LEVEL_DIR}/overlays.bin")));` after the fogs.txt load.

Not touched: `voxel.wesl`, `mesher.rs`, `panel.rs`, `stamp.rs` (the RUIN and PROP rows grow on their own from
`RUIN_TOOLS` / `PROP_KINDS`).

## Shots demo (`ruin_bridge::demo_overlays`, after the existing `demo`, all through the store)

- Watchtower (wall_close, hamlet): Erode at the foot of the two faces the wall_close camera sees (damage seeds +
  drip decals), then Moss r 3.4 from each foot: moss creeps over the rubble apron and up the base.
- Castle Keep (castle): it stands in the lake, so at each low foot: Algae band at the waterline (lake + 0.2) and a
  Flood with tide lines at lake + 1.0 (Moss instead where the foot is dry); Frost on the keep top.
- Ruined Cathedral: Scarlet Rot at its lowest foot.
- Gatehouse (hamlet): Scorch at the foot of the two faces turned most towards the hamlet.
- Curtain Wall: one Crack (hairline decals + damage).
- Village (village, village_walk): houses = building voxels of the scatter edit in 8 m buckets; of the six nearest
  the village_walk sight line, the three on the lowest ground (nearest the water) get a Flood 1.1 m up the walls.
- Crypt (crypt): two Blood sprays across the corridor floor onto the walls, 1.8 m and 4.3 m inside the entrance.
- Store after the demo: ~7000 cells, ~52 decals (log: `overlay demo ...` lines).

## Look checks (fixed cameras, `--shots`)

- BEFORE: `shots/before/*.png` (prebuilt base exe). AFTER: `shots/after1` (pass 1), `shots/after2` (pass 2),
  `shots/after3` (final). Contact sheets (before | after): `shots/sheets/sheet0.png`, `sheet1.png`.
- All PNGs > 100 KB (1.5-2.7 MB). No ERROR / WARN lines in the logs (shader compiled first time).
- fps (`perf:` last two lines, other lanes rendering at the same time): before 21.3 / 47.5, after1 39.3 / 47.5,
  after2 19.0 / 42.9 - no measurable cost; the shells are small (only triangles near overlay voxels).
- Pass 1: everything drew; moss read as flat paint (too uniform, too dark in shade), scorch hung mid-wall on the
  gatehouse, rot was a flat red stain, blood was out of view, and an underwater moss shell drew OVER the lake
  (positive depth_bias sorted shells after the water).
- Pass 2: depth_bias -200 (shells sort before water: fixed), moss cushions with a bump + wall streaks, soot as a
  char gradient, rot blooms, blood moved to the entrance, keep base = algae + tide lines. Moss came out too lime
  and still sheet-like; blood showed triangle-shaped glossy shards (interpolated weights + mirror roughness);
  the gatehouse scorch moved off the hamlet camera.
- Pass 3: moss colours toned down to measured moss albedo, coverage capped (never a closed sheet) with sharper
  height-blended edges; blood = weight thresholds a spatter noise (no triangle shapes), satin roughness; scorch on
  the two gatehouse faces turned to the hamlet.
- Pass 3 verdict (sheet0 = wall_close | crypt crop | hamlet crop, before vs after3): moss now reads as olive
  moss cushions in patches over the rubble apron and up the tower foot and door reveal (clearly better than
  pass 1/2; a few soft light-green patches remain on the left face); the gatehouse soot plume climbs the face
  above the rubble in the hamlet view; the castle keep's waterline band and the village tide lines held from
  pass 2 (sheet1 is the pass-2 castle / village / village_walk sheet). fps after3: 23.8 / 37.8 (noisy).
- NOT fixed: the crypt blood still shows glossy red shards with white streaks near the entrance. Suspects, in
  order: the BloodDrip ribbons (EverAfter drip normals on the chamfered crypt blocks) or shell triangles over the
  big natural-rock facets catching torch specular. Next pass: render blood ribbons with roughness 0.5 and
  check them alone (hide the shell) to split the two.
- No regression in other views: geometry differs only where the demo runs Erode / Crack (watchtower foot,
  curtain wall); the shells draw nothing elsewhere.

## Credits spent

0 Higgsfield credits. All overlay looks are procedural in `overlay.wesl` (no texture files were added, so
`assets/textures/overlay/` was not created).

## Tests

`cargo test --bin worldplanner`: 20 passed (4 new: overlay store diff/undo/redo/save round trip, sampling
falloff + tide lookup, overlay ops through the bridge fill the store / never touch voxels / undo to empty,
overlay tool ops).

## Known issues

- Shells follow the chunk mesh, so a shell is rebuilt a few frames after a re-mesh; while a chunk re-meshes
  the old shell can show for those frames.
- Building faces are flat-shaded: offsetting along per-face normals leaves 1-3 cm gaps at convex block edges
  and slight overlaps at concave ones (only visible very close).
- Overlay cells are not cleared by geometry ops: moss on a stone that a later op removes stays in the store
  and shows on the new surface if it lies within ~1.5 voxels (EverAfter behaves the same).
- No eraser: overlay ops only raise values (EverAfter keeps max(old, new)); undo is the way back.
- `Overlays::near` scans all decals for each changed chunk mesh; fine for hundreds of decals, index decals
  per chunk if levels collect thousands.
- Depth bias is -200 so shells sort before water and other transparents (underwater overlays get water drawn
  over them); the matching pipeline bias pushes shells back by ~2e-5 x distance, so beyond ~500 m the 1.2 cm
  offset is used up (overlays that far are sub-pixel anyway).
- Debris: `Step.props` has no size field, so a rubble stone's EverAfter size rides in the yaw's whole turns
  (`props::rubble_yaw`); material is always the prop stone grey (EverAfter's debris slot is not kept).
- Only Hairline / Gouge, Drip and BloodDrip decals are drawn; other EverAfter decal kinds (vines, planks,
  cobwebs, dust ...) are stored and saved but not rendered (no tool here makes them yet).

## Next steps

- Higgsfield 2k tileable textures for moss (albedo + clump height in A) and frost if the procedural look is
  not enough (the material has room for bindings 101+).
- RMB with an overlay tool = clean (lower that channel in the brush) as its own undo step.
- Decal ribbons for the Flood tide lines at chunk edges (currently the tide lines are per-pixel in the shell).
- Show overlay counts in the Changes panel line / undo message (panel.rs is the area lane's).
