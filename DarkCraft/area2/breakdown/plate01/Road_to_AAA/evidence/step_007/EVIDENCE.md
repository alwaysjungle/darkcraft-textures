# Step 7 evidence: P01-S at true proportions

**The step, as `road.json` gives it.**
- **Work:** Rescale P01-S from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof.
- **Acceptance:** P01-S: height-to-width stretch at most 1.2 (now 1.8). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-S and overall. Its strata no longer smeared in its close-ups (critic).
- **The plan's views for this step** (`../../PLAN_v3.md`, step 7's row): W12S, W16S, W17S.
- **The plan's rule for the wall steps** (`PLAN_v3.md`, Decisions, "Wall height"): walls go back to true proportions and the roof's rim descends to meet each wall top. The room height holds over the floor: at least 6 m once 1.5 m in from the wall line.
- No note was carried to this step from an earlier one (`road.json` `carried` has none for step 7).

**The kits compared.**
- **Before:** the kit as step 6 passed it (`232f83c`). Its SHA-1 list `kit_sha1_before.txt` is the same as `../step_006/kit_sha1_after.txt`. The repository held it from `871d323` up to `6f6ec5b`. To rebuild it:
  `mkdir KB && git archive 6f6ec5b DarkCraft/area2/breakdown/plate01/Map_Pieces/kit | tar -x -C KB --strip-components=6`
- **After:** this step's kit, committed at `5b9eabf`, with SHA-1 list `kit_sha1_after.txt`. The repository's `Map_Pieces/kit` still holds these files.
- Every check below was run on these two sets of files.
  - The captures of the kit after were checked against `kit_sha1_after.txt` before and after capturing (`logs/cap_kit_check_after.txt`).
  - The captures of the kit before are step 6's own captures of its kit after (`../step_006/logs/captures.log`), and this step's clay set of that kit, checked against `../step_006/kit_sha1_after.txt` (`logs/cap_kit_check_before.txt`).

**Words used in this note.**
- **Height-to-width stretch** (the acceptance's measure; the scorecard's `height_to_width_scale`): the piece's height scale over the geometric mean of its two plan scales, s_z / √(s_x·s_y), from `kit.json` `scale_xyz`. The source model is 1 in every direction, so 1.8 means the wall was drawn 1.8 times as tall as its model.
- **Vertical texture stretch** (`make/texel_stretch.py`): per wall triangle (normal within 30° of level), the texture's scale along the face's horizontal over its scale along the face's vertical, in UV units per metre. It is 1 where a texel is drawn as tall as it is wide, and 2 where it is drawn twice as tall, which is when the strata look smeared.
- **Wall faces with no roof over them** (`leaks.json` `roof_seal.no_roof_over_the_wall`, which the scorecard reads as `wall_faces_without_roof`): the share of the wall cells at the inner face of every wall (0.25 m grid: wall top above 3 m, next to the floor) with no roof surface above them. By piece, each cell is given to the piece whose top it is.
- **Upward leak rays** (`leaks.json`; the scorecard's `upward_leak_rays`): rays cast from 1.6 m above every walkable point of a 1.5 m grid in the room, 4 × 72 of them at 25–85° up, that hit nothing and do not leave through the sky hole. By piece, a ray is given to the wall piece whose rim sample is nearest to where it crosses the room's outline, or to P01-ROOF when it leaves through the roof inside the outline.
- **Sky pixels in the walking views** (`make/sky_by_piece.py`): the empty-background pixels of kit-only captures, in the 108 walking views W01N–W27W of `audit/shots.json`. The captures use `KIT_ONLY=1 MAGENTA=1`, so every pixel the kit's GLBs do not cover is magenta. Each pixel is traced by ray into the kit, and given to a piece the same way as a leak ray.
- **Plan wall line:** the room's outline in the plan (`plate01_map_pieces.O`). Along P01-S's span (x 9.71–15.21) it steps south round the alcove: y 5.43 at x 9.71, 2.38–2.49 from x 11 to 12.5, back to 4.99 at x 14, and y 5.24 from x 14.5 east to x 18.3, where it turns north at x 18.76.
- **The fin:** P01-S's east side wall, x 13.71–15.21, running from the south wall north to y 9.5. It is the part of P01-S that stands in the plan's open floor; step 14 folds it into the wall line or trims it.
- **Folded and turned-over triangles** (`plate01_roof_bend.measure`, recorded in `kit.json` and `roof_bend_record.json`). A roof triangle the bend moved is *turned over* when its normal after points against its normal before (more than 90° apart). It is *folded* when its normal after points against its normal before turned by the S's own turn at the triangle, about the wall's axis: it lies back over its neighbours. The S turns the surface down through 80°, so a facet that already leaned more than 10° the same way turns past 90° with the surface around it: it is turned over but not folded. The viewer draws the roof single-sided, so a folded triangle would show as a see-through sliver.
- **Clay:** a viewer capture with every lit material plain grey, under one more light that travels with the camera from its upper left (`CLAY=1`). It shows the shape without the colour maps.

## In short

- **P01-S is at true proportions.**
  - Its height-to-width stretch is **1.20** (1.19990), down from 1.80. `kit.json` `scale_xyz` went from [8.542, 9.318, 16.075] to [8.542, 9.318, 10.705].
  - Its top came down from 7.41 m to 4.93 m.
  - Its UVs and images are untouched. Its mesh is the same full-density mesh, drawn 0.6659 times as tall.
- **The roof's rim is bent down onto it**, with step 6's S (`plate01_roof_bend.py`), and four rules this wall needed:
  - the bend stays full past P01-S's east end along P01-SE's south back rim (x 15.21–19.71), where P01-S's face line runs onto that rim's top, and fades out by x 22.71;
  - past that run the face line holds the run's own line;
  - of two fades, the one that folds fewer roof triangles is kept;
  - where the roof's cut-back south-east corner stops short of the face line (x 20.54–22.39), the roof's edge droops the rest of the way down (the skirt, at most 1.52 m).
  - At P01-S's face the roof comes down 2.74 m (median). In every one of the 110 face columns, the roof's underside reaches at least 0.22 m *below* the wall's top (0.60 m at the median) within 25 cm behind the face.
  - The ceiling 1.5 m or more in from the wall line: its lowest point is 6.28 m before and 6.27 m after (the plan asks for 6 m).
  - 5 roof triangles fold, none in the room, and @@FOLDS_SEEN.
- **Wall faces with no roof over them:** 0.203 → **0.202** overall. Over P01-S: 0.102 → **0.100**.
- **Upward leak rays:** 394 → **297** overall. Over P01-S: 0 → **0**. @@SAME_ORIGINS_SHORT
- **Sky pixels in the 108 walking views:** 404,269 → **249,061**. Past P01-S: 0 → **0**. Every piece's count is the same or lower. @@NEW_PX_SHORT
- **The strata.**
  - The vertical texture stretch on P01-S's wall faces (area-weighted median) went from 1.711 to **1.154**. The source model's own is 0.985.
  - @@STRATA_IN_VIEW_SHORT
  - @@CLOSEUPS_SHORT
- **The fin stops 2.4 m under the roof.** P01-S's east side wall, which stands in the plan's open floor (step 14's subject), came down with the rest of the wall: its top is 4.88 m and the roof over it stays at 7.24 m (medians). The bend does not bring the roof down over the open floor.
  - It shows from the plate camera and in the south views (`plate_render_compare.jpg`, `south_colour.jpg`).
  - It is what moves the scorecard's median wall-top gap, 0.09 → 0.37 m; without the fin's cells it is 0.15 → 0.14 m (`roof_seal_cells.json`).
  - It is also 2.5 m of the 3.0 m of "gap under the roof" that the leak test's rim measure now reads along P01-S (0 before); the other 0.5 m is at the alcove's mouth, 0.16–0.20 m. @@SEAL_SHORT
- **Side effects, each carried to the step that owns it:** the fin (step 14, and step 35 for the gap); the lower alcove and its back strip leaving the walk grid (step 15); one new reachable cell under 2.1 m of headroom, 2.08 m on the fin's foot ledge (step 96); the bend's fades and run past P01-S's ends (steps 12 and 27); the roof's top dipping along its south edge, seen only from outside (step 33); the roof's texel density 97 → 96 px/m (step 51); the builder's sky-hole circle moving 1 cm (step 38).@@SIDE_MORE

## The criteria

| # | Criterion | Measure and file | Before | After | Met |
|---|---|---|---|---|---|
| 1 | P01-S: height-to-width stretch at most 1.2 | s_z/√(s_x·s_y) from `kit.json` `pieces.P01-S.scale_xyz`. The scorecard's `pieces.P01-S.height_to_width_scale` (`scorecard_*.json`) | 1.802 (scorecard 1.8) | **1.19990** (scorecard 1.2) | yes |
| 2 | Wall faces with no roof over them: no worse, over P01-S and overall | `leaks_*.json` `roof_seal.no_roof_over_the_wall` and `roof_seal.by_piece['P01-S']`. The scorecard's `structure.wall_faces_without_roof` | 0.203 of 374 cells; P01-S 0.102 of 88 | **0.202** of 376 cells; P01-S **0.100** of 90 | yes |
| 3 | Upward leak rays: no worse, over P01-S and overall | `leaks_*.json` `rays_out_by_piece` (P01-S has no entry: 0). The scorecard's `structure.upward_leak_rays`. Same points in both kits: `leaks_same_origins.json` | 394; P01-S 0 | **297**; P01-S **0** | yes |
| 4 | Sky pixels in the walking views: no worse, over P01-S and overall | `sky_144_*.json` `walking_views` (`magenta_px`, `outside_by_piece`) | 404,269 px; P01-S 0 | **249,061** px; P01-S **0** | yes |
| 5 | Its strata no longer smeared in its close-ups (critic) | `closeup_W12S.jpg`, `closeup_W16S.jpg`, `closeup_W17S.jpg` (colour and clay, before and after); `strata_*.jpg`; `texel_stretch_P01-S.json`; `strata_in_view.json` | stretch median 1.711; in view @@ | stretch median **1.154**; in view **@@** | for the critic |

## What this step did

1. **P01-S is rescaled to true proportions.**
   - The code is step 6's, in `plate01_tripo_kit.py`: the walls listed in `KIT_TRUE_WALLS`, now `P01-N,P01-S` (its default since `6f6ec5b`). The record is in `kit.json` `pieces.P01-S.true_proportions`, copied into `roof_bend_record.json`.
   - For P01-S the builder scales the height by 0.6659 about the floor (z 0) instead of raising it to the roof. Its height scale becomes 1.2 times the geometric mean of its plan scales: 16.075 → 10.705.
   - The mesh is the same full-density mesh (step 3), with the same UVs and images.
   - The export applies the object's scale, so the GLB's positions are the old ones with their height scaled by 0.6659 about the floor. The P01-S node's translation came down with them (its height, −2.193 → −1.460 m). The glTF JSON differs nowhere else.
   - The builder shades every piece on its shape in kit space (step 5), so P01-S's normals were made again for the new shape (`normals_fit.json`).
   - Its top went from 7.41 m to 4.93 m. The fin's top came down with the rest, from 7.3 m to 4.9 m.
2. **The roof's rim is bent down onto it.**
   - The code is `plate01_roof_bend.py`, run by the builder; this step added four rules to it (its docstring gives each). The record is in `kit.json` `pieces.P01-ROOF.rim_bent_onto['P01-S']`, copied into `roof_bend_record.json`.
   - **The S** is step 6's: the rim turns down on a 1.2 m radius to 80°, turns back on a 1.6 m radius behind the face, and is tucked 0.3 m under the wall top. Over P01-S's span, x 9.71–15.21, it is full.
   - **The face line.** P01-S's face does not follow the plan line everywhere, so the bend takes its face line from the wall itself, held near the plan line (`face_line` in the record):
     - over x 10.96–12.46, the alcove's lip, the first part of the wall met stands more than 1.25 m in from the plan line; the face line is held at 1.25 m in;
     - over x 13.71–15.21, the fin, the first part met stands more than 2 m in (in the open floor); the face line runs across it from the faces on either side, so the roof comes down along the fin's top onto P01-SE, not over the open floor.
   - **Rule 1, the run.** Past P01-S's east end, its face line runs onto P01-SE's top: P01-SE's south back rim, its top at 4.4–6.1 m, from x 15.21. A run that starts at the span's end keeps the bend full, so the bend is full over x 9.71–19.71 and fades over x 19.71–22.71. The run reached the bend grid's end, so the grid was widened 6 m there and the bend done again (`grid_widened_m`).
   - **Rule 2, the hold.** Past the run's end, the face line holds the run's own line, plan y 1.46, where it would otherwise step back toward the room. A step across the columns shears the S and folds the roof.
   - **Rule 3, the fade.** The bend is made twice, with a smoothstep fade and with its square, and the one that folds fewer roof triangles is kept. For P01-S that is the square: 5 folded triangles against 18. For P01-N it is the smoothstep, as at step 6: 32 against 80.
   - **Rule 4, the skirt.** The roof's south-east corner is cut back on a diagonal, so past the run, at x 20.54–22.39, the roof's own edge stops short of the face line and the S cannot bring it all the way down.
     - Each of the 100 roof cells on that edge carries the drop it still needs, at most 1.52 m.
     - It lends that drop to the roof around it through a smoothstep cone that falls to nothing 2 m away. A vertex droops straight down by the most any cone lends it: 1,834 vertices, by at most 1.518 m.
     - A droop straight down keeps every point's plan place, so it cannot turn the shell inside out. A maximum of cones is no steeper than its steepest cone (slope at most 1.14).
   - **What moved.** 5,462 of the roof's 52,191 vertices (the builder's mesh). `same_shape.json` counts 5,113 distinct positions moved by more than 0.1 mm, all within x 6.75–23.59 and y 0.62–7.84: the roof's south side only.
   - **At P01-S's face:**
     - The roof comes down 2.44–2.80 m (p5–p95).
     - In every one of the 110 face columns, the lowest roof underside from 5 cm in front of the face to 25 cm behind it is below the wall's top. The difference is −1.02/−0.60/−0.28 m at p5/p50/p95, and −0.22 m at its highest (`roof_underside_at_the_face_minus_wall_top_m_p5_p50_p95_max`).
   - **The room height:**
     - The bend begins at most 1.50 m in front of the face (`hinge_in_front_of_face_m_max` 1.501).
     - Over the 9,894 cells 1.5 m or more in from the plan wall line, the ceiling's lowest point is 6.28 m before and 6.27 m after (p1 6.46 both). 1,770 of those cells have no roof over them in both kits: the sky hole and the openings.
     - The plan asks for at least 6 m (`measure.ceiling_1_5_m_or_more_in_from_the_wall_line`).
   - **Turned and folded triangles** (the measure's words, above):
     - 10,613 roof triangles moved. 1,296 of them are turned over, 188 of those in the room.
     - **5 are folded, none in the room**, one within 0.6 m of the outline. @@FOLDS_DETAIL
     - The underside's edges in the room keep their length within 0.85–1.15× (p1–p99).
   - **P01-N's bend is unchanged.** No roof position north of y 7.84 moved (`same_shape.json`). The builder's record of P01-N's bend in this kit gives step 6's figures (6,146 vertices moved, 40 turned over, none in the room). Rules 1, 2 and 4 find nothing to do there, and rule 3 keeps the smoothstep that step 6 used.
3. **Props.** No prop rests on P01-S. No prop moved: every dressing primitive's vertices are where they were (`same_shape.json`, `props_moves.json`).
   - The builder's record of the props it keeps on the rock of true walls lists P01-N's three F2 caps again. Their moves are recomputed on every build; their positions are the same as at step 6.
   - `props_contact.json` (step 5's exact measure, on both kits): no prop's gap changed, and none came loose.
4. **The builder's outputs were rebuilt for the new kit:**
   - the collision of P01-S, P01-ROOF and P01-DRESSING, with step 2's method (`plate01_collision.py` with `COL_ONLY`); the other nine were kept and measured again;
   - the walk grid, `watertight.json` and the leak test;
   - the plate camera render.
5. **Tools.**
   - `plate01_roof_bend.py` gained the four rules (above). Run on P01-N's bend, it gives step 6's roof.
   - `plate01_kit_report.py` now names each true wall's own road step in the kit README's table; the README and sheet were regenerated with it (`@@README_COMMIT`).

## Checks

### C1. The stretch (`kit.json`, `scorecard_*.json`, `same_shape.json`)

- **From `kit.json` `scale_xyz`:**
  - Before: 16.075 / √(8.542 × 9.318) = 16.075 / 8.9216 = **1.8018**.
  - After: 10.705 / 8.9216 = **1.19990**.
  - The scorecard reads 1.8 → 1.2.
- **Measured from the GLBs** (`same_shape.json` `pieces.P01-S`):
  - The triangle corners after (kit space, node transforms applied) are the corners before with their height scaled about z 0. The fitted factor is 0.665936; the recorded one is 0.6659.
  - They agree within 0.27 mm, and no plan position moved (`largest_xy_difference_m` 0.000001).
  - The highest point went from 7.405 m to 4.931 m.
  - The 97,452 triangles and their file order are kept. The UVs are identical at all 292,356 corners. The three images are byte-identical. The export splits 18 more vertices (62,236 → 62,254), where the new normals differ across a corner.
  - In the glTF JSON, the only part that differs is node P01-S: its translation's height went from −2.193 m to −1.460 m (×0.6659). The node has no scale; the export bakes the scale into the positions.
- **The normals changed because the shape did** (`normals_fit.json`):
  - Measured as the viewer draws them (in kit space), the shading normals fit the new triangles as well as the old ones fitted the old.
  - Angle between each corner's normal and its triangle, p50/p90/p99: 10.93/50.94/93.48° before, 11.67/53.21/93.26° after. Corners over 90°: 1.25% and 1.23%.
  - The old normals drawn on the new shape would fit worse: 12.18/53.48/92.84°.
  - P01-ROOF: 7.49/33.31/70.94° before, 7.77/33.62/71.38° after.

### C2. Wall faces with no roof over them (`leaks_before.json`, `leaks_after.json`: `roof_seal`)

| Piece | Inner wall cells | No roof over the wall | Roof meets within 0.25 m |
|---|---|---|---|
| **P01-S** | 88 → 90 | **0.102 → 0.100** | 0.773 → 0.267 |
| P01-N | 30 → 30 | 0.0 → 0.0 | 0.767 → 0.767 |
| P01-NW | 92 → 92 | 0.174 → 0.174 | 0.391 → 0.391 |
| P01-NE | 53 → 53 | 0.472 → 0.472 | 0.434 → 0.434 |
| P01-E | 44 → 44 | 0.386 → 0.386 | 0.114 → 0.114 |
| P01-SW | 43 → 43 | 0.163 → 0.163 | 0.349 → 0.349 |
| P01-W | 23 → 23 | 0.087 → 0.087 | 0.522 → 0.522 |
| P01-SE | 1 → 1 | 0.0 → 0.0 | 0.0 → 0.0 |
| **All** | 374 → 376 | **0.203 → 0.202** | 0.487 → 0.367 |

- **P01-S's cells with no roof over them** are the same 9 in both kits, at the back of the alcove (x 11.1–12.6, y 0.4–0.6), where the roof does not reach. Its count of inner cells rose by 2, both on the fin (below).
- **Where the "meets" share fell.** `make/roof_seal_cells.py` makes the seal's grid again from the GLBs, cell by cell (`roof_seal_cells.json`). Its summaries equal the leak test's in every figure, for both kits. It splits P01-S's cells into the fin (every P01-S cell between x 13.4 and 15.5) and the rest:

  | Cells | Count | Meets within 0.25 m | Gap p10/p50/p90 (m) |
  |---|---|---|---|
  | P01-S, the fin | 58 → 60 | 0.862 → **0.067** | −0.25/−0.03/0.48 → **2.03/2.34/2.61** |
  | P01-S, the rest (x 9.6–13.4) | 30 → 30 | 0.600 → 0.667 | −0.31/−0.02/0.51 → −0.76/−0.37/−0.04 |
  | Every piece, without the fin | 316 → 316 | 0.418 → 0.424 | −0.87/0.15/2.60 → −0.91/0.14/2.57 |

  - So the whole fall is the fin: its top came down with the wall and the roof over it did not (C2c).
  - Without the fin, the median gap is 0.15 m before and 0.14 m after. The scorecard's `median_wall_top_gap_m` reads 0.09 → 0.37 because the fin's 60 cells are in it. That measure is step 35's.
- **Other `roof_seal` figures.**
  - Overall, the gap at the walls (p10/p50/p90) went from −0.81/0.09/2.47 m to −0.83/0.37/2.60 m.
  - The underside's tilt at the walls went from 4.5° to 2.4°: the rim now comes down at both the north and the south wall.
  - The floor without roof is 24.6 m² before and after, and the sky hole 17.3 m² before and after.
- **Maps:** `roof_seal_map_before.png` and `roof_seal_map_after.png`, as the leak tool draws them. The after map draws the fin's two sides red.

#### C2b. The rim measure's "gap under the roof", and the dense seal test

**What the rim measure does** (`plate01_kit_leaks.py`, the `rim` block).
- Every 0.25 m along the plan wall line, it takes the highest wall top within −0.6 to +0.8 m of the line, and the roof's underside on the line and 0.5 m inside it, whichever is lower.
- It counts a gap where that underside is more than 0.15 m above the wall top.

**Why it reads 3.0 m along P01-S after (0 before).** Its 12 samples with a gap (`leaks_after.json` `rim.samples`):
- **10 samples (2.5 m) are at the fin's foot**, x 13.59–15.17, where the plan line runs from the alcove's east side north-east to y 5.24 and then east across the fin. The wall top there is the fin's, 4.86–4.92 m. The roof over it is at 6.06–7.31 m, because the bend's face line runs across the fin (C2c). The gaps are 1.17–2.45 m.
- **2 samples (0.5 m) are at the alcove's mouth**, x 11.49 and 11.74, y 2.38. The wall top is 4.91–4.92 m and the roof 5.08–5.11 m, gaps of 0.16 and 0.20 m. Over the alcove's lip the face line is held 1.25 m in from the plan line (rule 1 of the face line, above), so the roof is still coming down where the measure samples.
- Before, the raised wall's top (7.33–7.38 m) stood above the roof's underside on the line (6.92–7.43 m), so no sample had a gap.
- P01-SE's 2.25 m of gap is the same 9 samples in both kits (x 17.67–18.79): its low back rim (1.67–1.84 m) under the roof at 7.6 m.

**The question it stands for is answered directly by `make/south_rim_seal.py`** (`south_rim_seal.json`). Can anything get out between P01-S's top and the roof?

@@SOUTH_RIM_SEAL

#### C2c. The fin (`fin_under_roof.json`, `roof_seal_cells.json`, `plate_render_compare.jpg`)

The fin is P01-S's east side wall, x 13.71–15.21, from the south wall north to y 9.5. North of the plan line (y 4.25–9.25) it stands in the plan's open floor. Step 14 folds it into the south wall line or trims it; until then it is part of P01-S and came down with it.

`make/fin_under_roof.py` measures it on a 0.1 m grid (P01-S's top and the roof's underside over each cell):

| The fin's cells | Count | Fin top p5/p50/p95 (m) | Roof underside over it (m) | Gap (m) | Cells with no roof |
|---|---|---|---|---|---|
| Inside the plan outline, before | 509 | 6.95/7.33/7.37 | 7.05/7.24/7.43 | −0.27/−0.09/0.23 | 0 |
| Inside the plan outline, after | 509 | 4.63/4.88/4.91 | 7.05/7.24/7.42 | **2.18/2.36/2.59** | 0 |
| Outside it (y 0.45–5.15), before | 736 | 7.30/7.31/7.37 | 7.16/7.32/7.57 | −0.16/−0.01/0.38 | 61 |
| Outside it (y 0.45–5.15), after | 736 | 4.86/4.87/4.91 | 3.94/6.79/7.35 | −0.93/1.93/2.48 | 342 |

- **The roof over the open floor did not move.** The bend's face line has no face of its own over x 13.71–15.21 (`face_line.no_face_of_its_own`): the first part of P01-S met there stands more than 2 m in from the plan line. So the face line runs across the fin from the faces on either side, and the roof comes down along the fin's south end onto P01-SE, not over the open floor. Bringing it down onto the fin's top would hang a 2.4 m drop across the open floor.
- **So the fin now stops 2.18–2.59 m under the roof**, and the roof covers every one of its cells. Before, the stretched fin met the roof.
- **Outside the outline**, the roof's rim now bends down behind the wall, so it no longer covers P01-S's top there (342 of 736 cells uncovered, 61 before). These cells are outside the room. No walking view sees them; V_aerial does (`aerial_south_edge.jpg`).
- **It shows from the plate camera** (`plate_render_compare.jpg`, right of the light shaft): the fin's top now ends in a flat edge, with the roof's underside above it. It shows in the south views too (`south_colour.jpg`).
- It is the 60 fin cells that move the scorecard's median wall-top gap and the "meets" share (C2), and 2.5 m of the rim measure (C2b). It adds no upward leak ray and no background pixel (C3, C4): the roof is over it.
- Carried to **step 14**, and to **step 35** for the gap.

### C3. Upward leak rays (`leaks_*.json`, `leaks_same_origins.json`)

**Totals.**
- Upward rays out: **394 → 297** (scorecard `upward_leak_rays` 394 → 297).
- By piece:

  | Piece | Upward rays out, before → after |
  |---|---|
  | P01-E | 106 → 86 |
  | P01-FLOOR | 95 → 57 |
  | P01-ROOF | 72 → 73 |
  | P01-SE | 55 → 19 |
  | P01-NW | 26 → 26 |
  | P01-NE | 19 → 19 |
  | P01-W | 13 → 13 |
  | P01-SW | 8 → 4 |
  | **P01-S** | **none (0) → none (0)** |
  | P01-N | none (0) → none (0) |

**The same points in both kits** (`leaks_same_origins.json`, `make/leaks_same_origins.py`).

@@SAME_ORIGINS

**Level rays** (not in this step's acceptance): 232 → **232**, all through the west slot (P01-NW 179, P01-W 53), as before.

**Maps:** `leaks_over_map_before.png` and `leaks_over_map_after.png`.

### C4. Sky pixels in the walking views (`sky_144_before.json`, `sky_144_after.json`; captures `masks_144_*.npz`)

**The 108 walking views.**
- 53 of them have background, in both kits.
- Background pixels: **404,269 → 249,061**. None hit a surface and none are sky through the hole, in either kit: all are outside the sky hole.

| Background outside the sky hole, by piece | Before (px) | After (px) |
|---|---|---|
| P01-FLOOR | 129,151 | **55,410** |
| P01-E | 83,862 | **59,708** |
| P01-NW | 77,338 | 77,338 |
| P01-SE | 75,016 | **17,703** |
| P01-W | 38,815 | 38,815 |
| P01-NE | 87 | 87 |
| **P01-S** | **0** | **0** |
| P01-N, P01-ROOF, P01-SW | 0 | 0 |

**The other 36 views** (close-ups, props, up views): 446,492 → 393,569 px. Sky through the hole 272,842 → 272,833. Outside it 173,631 → 120,717: P01-SE 120,523 → 76,488, P01-FLOOR 28,757 → 21,981, P01-SW 2,103 → 0; P01-E, P01-NE and P01-ROOF the same. C11's 125 px are gone, so 7 of these views have background (8 before).

**Pixel by pixel** (`masks_144_before.npz` against `masks_144_after.npz`, packed by `plate01_pinhole_trace.py --pack`):
- 121 of the 144 views have the same mask before and after.
- 208,612 background pixels are gone, in 21 views: U5 50,704, W16S 23,370, W17S 20,280, W22S 18,868, W21S 15,332, W23S 13,921, W26S 11,170, W25S 9,467, W20E 9,409, W27S 8,236, and fewer in W20S, W24E, W12S, W24S, W25E, U4, W19E, W15E, W18E, C11 and W14E.
- **481 pixels are new**, in 11 views: W15E 113, W13E 83, W20E 79, W20S 57, W19E 42, W14E 34, W18E 32, W24E 19, W24S 12, U5 9, W06N 1. Each of these views loses more background than it gains, except three: W13E (754 → 837 px) and W06N (2,322 → 2,323) only gain, and W14E gains and loses 34 (2,165 px in both).

@@NEW_PX

**The gap trace** (`trace_144_before.json`, `trace_144_after.json`; `plate01_pinhole_trace.py --all-pixels --check 400 --kit-only`). Every background pixel is traced into the kit.
- 850,761 → 642,630 px, 0 through a piece and 19 at a surface edge in both kits.
- 9 pinholes in both, all between pieces, 0 through a piece. C11's (6 px at the frame's top edge, beside P01-SE) is gone. W06N (from x 12.5, y 6.5, looking north) has a new one-pixel pinhole at (1054, 104): its ray passes 2.5 mm over the fin's top edge 3.6 m away, then between the roof and P01-NE 16–18 m away. The fin's lower top uncovers one pixel of that far seam.
- The camera check (400 non-background pixels per view): 57,598 → 57,597 hit a surface. The miss that is new is in W15E at (966, 115), 0.16 px from P01-S's edge, where the capture's anti-aliasing covers the pixel.
- `trace_144_before.json` is step 6's `trace_144_after.json` (byte-identical): the kit before this step is step 6's kit.

**No player view sees the roof's dip.** From outside the room (V_aerial), the bend lowers the roof's outline along P01-S and P01-SE's back rim, and the skirt droops its cut-back south-east corner (`aerial_south_edge.jpg`). V_aerial is the only preset outside the room, and no walking view is outside it (carried to step 33).

### C5. The strata (`texel_stretch_P01-S.json`, `strata_in_view.json`, the close-ups)

**On the mesh** (`make/texel_stretch.py`). Vertical texture stretch on P01-S's wall faces, area-weighted p25/p50/p75:

| Mesh | Wall faces | Wall area (m²) | p25 | p50 | p75 |
|---|---|---|---|---|---|
| Before | 66,949 | 307.0 | 1.508 | 1.711 | 1.917 |
| After | 59,759 | 191.6 | 1.034 | **1.154** | 1.292 |
| Source model (`tripo_in` GLB) | 56,297 | (1.91 at its own size) | 0.876 | 0.985 | 1.091 |

- The kit's median over the source's went from 1.737 to 1.172.
- Fewer faces count as wall faces after (normal within 30° of level): squashing the height turns some steep faces flatter than that.

**Where the camera sees it** (`make/strata_in_view.py`, `strata_in_view.json`).
- One ray goes through every 4th pixel of each view, the viewer's camera at 1280 × 720 (57,600 rays). Each ray that first hits a wall face of P01-S takes that triangle's stretch.
- It was run on the 37 views that look at the south wall and its neighbours.

@@STRATA_TABLE

**The close-ups** (`closeup_W12S.jpg`, `closeup_W16S.jpg`, `closeup_W17S.jpg`, the plan's three views for this step). Each sheet shows colour before | after on top and clay before | after below, at full size.

@@CLOSEUPS

**The stretch sheets** (`strata_W12S.jpg`, `strata_W16S.jpg`, `strata_W17S.jpg`, and the close-ups @@STRATA_C). They tint every P01-S wall pixel by its stretch: blue under 1.1, green 1.1–1.4, yellow 1.4–1.7, red over 1.7. The tint is drawn from the rays, so it also covers the viewer's mini-map in the lower right.

**The other south views:** `south_colour.jpg` and `south_clay.jpg` show @@SOUTH_SHEET, and V_plate, before | after at half size.

## What else changed, and what did not

**The GLBs** (`same_shape.json`, `make/same_shape7.py`).

- **Byte-identical:** 8 of the 12 pieces: P01-C, P01-E, P01-FLOOR, P01-N, P01-NE, P01-NW, P01-SW, P01-W.
- **P01-S:** see C1.
- **P01-ROOF:**
  - Its 94,662 triangles are kept, with UVs identical at all 283,986 corners and the three images byte-identical. The glTF JSON is the same apart from buffer layout.
  - 5,113 positions moved, by 1.15 m at the median, 4.40 m at p99 and 4.58 m at most, all within x 6.75–23.59 and y 0.62–7.84.
  - Its normals were made again where it bent: 36,381 corners differ (`normals_fit.json`, C1).
- **P01-DRESSING:** none of its 67 primitives moved. 41 have the same vertices with their triangles listed in another order by the export; the other 26 are identical.
- **P01-SE:** no position, normal or UV changed. The tangents of 3 of its 57,889 vertices differ by at most 0.0001, the exporter's rounding.

**`kit.json`** records the new `scale_xyz` and `true_proportions` of P01-S and the bend (`roof_bend_record.json`). Its sky-hole circle moved 1 cm: y 11.62 → 11.63.
- The builder finds the hole on a 0.2 m raster of the roof's vertices that starts at the roof's lowest x and y (`find_hole` in `plate01_tripo_kit.py`). The bend moved the roof's lowest y from 0.617 to 1.028 m, so the raster shifted and the circle with it. The hole itself is the same: 17.606 m² in both kits by the trace's own count (`trace_144_*.json` `sky_hole`).
- The viewer places its sky light, the light's card and the beam from this circle. So every view's shadows from the sky light moved by 1 cm, which shows as thin changed edges round the props and on the floor in `frames_changed.json` (V_out: 12,150 px over 24 levels, mostly such edges, and P01-S's face at the frame's left edge).
- Carried to step 38, the step that moves the sky hole.

**The props' contacts** (`props_contact.json`; step 5's exact measure, run on both kits).
- No prop came loose (`came_loose` is empty), and no gap changed, on the rock or on another prop (`gap_grew_by_mm_max` and `gap_shrank_by_mm_max` 0.0 for every kind).
- No prop rests on P01-S. The builder's record of the props it keeps on the rock of true walls lists P01-N's three F2 caps again; their positions are the same as at step 6 (`props_moves.json`: no prop moved between the GLBs).

**The frames** (`frames_changed.json`, `changed_views_colour.jpg`, `pieces_changed.jpg`). The same 144 views and 4 presets were captured before and after.

@@FRAMES

**The plate camera** (`plate_render_compare.json` and `.jpg`). Blender renders by today's builder: the kit before (its own render, made at step 6's export) against the kit after.
- Art match against the painting: 9.25 → 9.28 weighted ΔE. By surface, the south wall went from 10.5 to 11.0 (ΔL −10.5 → −10.9) and the alcove from 16.8 to 17.0; the roof 6.0 → 6.1; the outcrop 5.1 → 5.0. The rest are the same.
- The change is right of the light shaft, where P01-S stands in this camera: its face is lower, the fin's top ends under the roof, and the bent rim fills the wall's old top with the roof's darker underside.
- Pixel change: mean ΔE 0.57; 2.6% of pixels changed by more than 5, 0.75% by more than 10.
- Void share: 0.0029 → **0.0018**. @@PLATE_VOID

**Walking** (`route.json`, `route_change.png`, `headroom.json`).
- On the render walk grid, walkable 327.0 → 327.5 m² and reachable from the heap 306.1 → 306.6 m².
- 15 cells (0.94 m², x 10.0–14.5, y 2.25–9.25) became reachable: ground at 0.05–1.37 m, mostly P01-S's lower ledges, among them the fin's foot ledge (below).
- 7 cells (0.44 m², x 10.75–13.5, y 1.0–1.75) are no longer reachable: the back of the alcove and the pocket east of it. The alcove's ceiling came down with the wall, to under the walk grid's 1.8 m of headroom there, so the grid now reads P01-S's top (4.87 m) as their ground. Carried to step 15, the alcove's step.
- The ground moved by more than 1 cm on 374 cells (x 8.75–15.25, y 0.25–9.25), 331 of them on P01-S.
- On the collision grid: reachable 5,200 → 5,203 cells (325.0 → 325.2 m²).
- **Headroom** (`make/headroom.py`: the lowest surface of any GLB over each walkable cell, the dressing too):
  - Over the 293 reachable cells whose headroom changed, the lowest is 2.18 m, at x 10.38, y 1.88 in the alcove (3.27 m before), under P01-S. Where P01-S is the lowest surface, headroom after over before is 0.665 at the median, its height scale.
  - Reachable cells under 2.1 m: 72 → 73. The new one is at x 14.12, y 5.38, 2.08 m: the fin's foot ledge (ground 1.35 m), under the fin's own overhang. It was not walkable before (the grid read the fin's top, 7.38 m).
  - One more walkable cell under 2.1 m is not reachable: x 13.62, y 2.88, 1.96 m, a pocket in P01-S's top west of the fin (ground 0.81 m; 1.22 m before).
  - Carried to step 96, the headroom step, with the note to re-measure at each wall step.

## The earlier steps, checked again on this kit

**Step 1: "Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard)".**
- Every base colour is unchanged: 4096 px, and 8192 for the floor. The changed GLBs' images are byte-identical (`same_shape.json`).
- Texel density against the 0% scorecard (`../../scorecard_baseline.json`) moved only on the two reshaped pieces:
  - **P01-S:** 77 → 173 px/m (2.25×; 152 = 1.97× before this step). Its surface shrank from 454.8 to 349.6 m².
  - **P01-ROOF:** 49 → 96 px/m (1.96×; 97 = 1.98× at step 6). The bend adds 19.9 m² of surface (1,133.9 → 1,153.8 m²) under the same map. This is the drift steps 3 and 6 explained: the same texels over a larger surface. P01-W has read 1.96× since step 3, so the lowest ratio of any piece is unchanged. Carried to step 51, the texel-density step.
  - **All other pieces:** unchanged since step 6 (1.96–2.30×; the dressing 7.64×).

**Step 2: collision.** The collision check, run on this kit (`collision_check_after.json`, `plate01_collision_check.py`), gives:
- Every piece is closed and coherently oriented, with at most 2,496 triangles.
- Each piece has 97.67–100% of its render surface within 0.10 m. P01-S is at 99.51%, P01-ROOF at 99.79% and P01-DRESSING at 99.87%.
- The walk grid from collision matches the render walk grid within 5 cm on **98.67%** of the 4,905 reachable cells (limit 98%).
- P01-S, P01-ROOF and P01-DRESSING were rebuilt (`collision_report_after.json` `rebuilt`). The record's history lists this step's rebuild twice: the kit was exported again after a change to the bend, and the collision rebuilt with it. The files are the last export's (the check above runs on them).

**Step 3: full density.** Every piece keeps its triangle count. The changed pieces keep their triangles in file order (`same_shape.json` `triangles_before_after`), so LOD0 is still 100% of each source's triangles.

**Step 4: no pinholes.**
- `watertight_after.json`: every structural piece and every dressing mesh is closed (`all_closed`), with no failures.
- **144 views** (`trace_144_after.json`): 0 pixels through a piece (C4).
- **200 more random views** (`trace_200_after.json`, captured on this kit; `masks_200_after.npz`):

@@TRACE200

**Step 5: smooth shading.**
- `normal_breaks_after.json`, `all_pass`: 0.635–1.894% of interior edges per piece break above 40° (P01-S 1.860%, P01-ROOF 1.878%), and P01-DRESSING 0%. The limit is 2%.
- @@C12_C18_C19

**Step 6: P01-N.**
- P01-N.glb is byte-identical, and its stretch is 1.19997 in `kit.json`.
- No roof position north of y 7.84 moved (`same_shape.json`), so the bend over P01-N is step 6's. The builder's record of it in this kit gives step 6's figures: 6,146 vertices moved, 40 triangles turned over, none in the room, 0 folded (`roof_bend_record.json` `P01-N`).
- @@FOLDS_N

## Side effects, and notes carried forward

`make/carry_notes7.py` adds each of these to `road.json` `carried`, for the step named.

1. **The fin stops 2.18–2.59 m under the roof** over the open floor (C2c). Carried to **step 14**, which folds it into the south wall line or trims it; the bend should then find P01-S's own face there.
2. **The scorecard's median wall-top gap reads 0.37 m** (0.09 before), because of the fin's 60 cells; without them it reads 0.14 m (0.15 before) (C2). The fin is also 2.5 m of the rim measure's 3.0 m (C2b). Carried to **step 35**.
3. **The alcove is lower** (C2b, walking). Its lowest headroom over the changed reachable cells is 2.18 m, under the plan's 2.6 m; its back (7 cells, 0.44 m²) left the walk grid; the rim measure reads 0.16–0.20 m at its mouth. Carried to **step 15**, which fits the alcove to the plan.
4. **Headroom**: reachable cells under 2.1 m 72 → 73, the new one on the fin's foot ledge (2.08 m); a pocket cell at 1.96 m is not reachable. Carried to **step 96**, with the note to re-measure after steps 14 and 15.
5. **The bend's west fade over P01-SW** (x 6.71–9.71). Carried to **step 12**, P01-SW's true proportions.
6. **The bend's run along P01-SE's south back rim, its hold, its east fade and the skirt** (x 15.21–22.71). Carried to **step 27**, where P01-S and P01-SE are bent to meet.
7. **The roof's top dips along its south edge, seen from outside** (`aerial_south_edge.jpg`, V_aerial, clay and colour), and behind P01-S's face the roof no longer covers the wall's top (C2c). No walking view sees it. Carried to **step 33**, the step that makes the roof whole.
8. **P01-ROOF's texel density** 97 → 96 px/m (1.96×, step 1 above). Carried to **step 51**.
9. **The builder's sky-hole circle moved 1 cm** with the raster it is found on, and the viewer's sky light with it (what else changed). Carried to **step 38**, which moves the opening.
@@MORE_NOTES

## How to check

Run from the repository root, with `EV=DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_007`, `KB` the kit before (above) and `KA=DarkCraft/area2/breakdown/plate01/Map_Pieces/kit`. Each script's own docstring says what it measures.

**Pure numpy, seconds to a minute each:**
- `python3 $EV/make/texel_stretch.py $KB P01-S` and `python3 $EV/make/texel_stretch.py $KA P01-S` print the stretch.
- `python3 $EV/make/same_shape7.py $KB $KA out.json`
- `python3 $EV/make/normals_fit.py $KB $KA out.json`
- `python3 $EV/make/headroom.py $KB $KA out.json`
- `python3 $EV/make/route_change.py $KB $KA outdir`
- `python3 $EV/make/fin_under_roof.py $KB $KA out.json`
- `python3 $EV/make/roof_seal_cells.py $KB $KA $EV/leaks_before.json $EV/leaks_after.json out.json`
- `python3 $EV/make/sections.py $KB $KA out.png` (the default sections, x 8.2–22.0)
- `python3 $EV/make/roof_bend_record.py $KA out.json`
- `python3 $EV/make/props7.py $KB $KA kit_before.json outdir`, where `kit_before.json` is `$KB/kit.json`.
- `python3 $EV/make/plate_render_compare.py $KB/renders $KA/renders out.json out.jpg`
- `python3 $EV/make/carry_notes7.py --dry` prints the notes without writing them.

**Background pixels by piece and the trace:**
- `python3 $EV/make/sky_by_piece.py $EV/masks_144_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json $EV/leaks_after.json $KA out.json`. With the before masks, leaks and kit, it gives the before figures.
- The traces: `python3 DarkCraft/area2/tools/breakdown/plate01_pinhole_trace.py $EV/masks_144_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json out.json --all-pixels --check 400 --kit-only --kit $KA`, and for the 200 views `... $EV/masks_200_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_004/extra_shots.json out.json --all-pixels --check 200 --kit-only --kit $KA`. The masks are in the repository; the captures are not.

**Ray tests with mathutils** (the bpy module, no Blender scene or window; one at a time):
- `python3 $EV/make/south_rim_seal.py $KB $KA out.json`
- `python3 $EV/make/leaks_same_origins.py $KB $KA out.json`
- `python3 $EV/make/folds_seen.py $KB $KA P01-S out.json`, and `python3 $EV/make/folds_seen.py KB6 $KA P01-N out.json`, where `KB6` is the kit before step 6 (`git archive ac73f08`, as `../step_006/EVIDENCE.md` gives it).
- `python3 $EV/make/plate_void_traced.py $KB $KA out.json out.png`
- `python3 $EV/make/new_sky_traced.py $KB $KA $EV/masks_144_before.npz $EV/masks_144_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json $EV/leaks_after.json out.json`
- `python3 $EV/make/strata_in_view.py $KB $KA CAP_BEFORE_STD CAP_AFTER_STD outdir VIEW ...`, with the 37 south views listed in `make/captures_step7.sh`. It needs the colour captures for its sheets.

**The scorecard:** `python3 DarkCraft/area2/tools/breakdown/plate01_road.py scorecard out.json`, on the repository's kit. `scorecard_before.json` is step 6's own scorecard, byte-identical to `../step_006/scorecard_after.json`.

**The leak test:** `python3 DarkCraft/area2/tools/breakdown/plate01_kit_leaks.py`. It writes `Map_Pieces/kit/leaks.json` for the repository's kit (a bpy script, about 2 minutes). `leaks_before.json` is step 6's `leaks_after.json` (byte-identical); `leaks_after.json` is this kit's own `leaks.json`.

**Captures:** `make/captures_step7.sh` (the viewer, `plate01_view_capture.js`, in Chromium). The log is `logs/captures_after.log`; the before captures are step 6's (`../step_006/logs/captures.log`) and this step's clay set (`logs/captures_before.log`). `make/sheets7.py` and `make/aerial_south_edge.py` make the picture sheets from them.

## Files

| File | What it is |
|---|---|
| `kit_sha1_before.txt`, `kit_sha1_after.txt` | The two kits' SHA-1 lists |
| `roof_bend_record.json` | The builder's record of the rescale, the bends and the props kept on the rock (from `kit.json`) |
| `same_shape.json` | What changed in each GLB (`make/same_shape7.py`) |
| `normals_fit.json` | How well the shading normals of P01-S and P01-ROOF fit their triangles, before and after (`make/normals_fit.py`) |
| `texel_stretch_P01-S.json` | P01-S's vertical texture stretch, before, after and source |
| `strata_in_view.json`, `strata_W12S.jpg`, `strata_W16S.jpg`, `strata_W17S.jpg`, @@STRATA_FILES `pieces_changed.jpg` | The stretch where the camera sees P01-S, and which piece each ray sees |
| `closeup_W12S.jpg`, `closeup_W16S.jpg`, `closeup_W17S.jpg` | The plan's three views at full size: colour and clay, before and after |
| `south_colour.jpg`, `south_clay.jpg` | @@SOUTH_SHEET_FILES and V_plate, before and after |
| `frames_changed.json`, `changed_views_colour.jpg` | Per view, the share of the frame that changed |
| `aerial_south_edge.jpg`, `aerial_south_edge.json` | The roof's south edge seen from outside (V_aerial), before and after |
| `sections.png` | Vertical sections across the south wall, x 8.2 to 22.0 m |
| `fin_under_roof.json` | The fin's top against the roof over it (`make/fin_under_roof.py`) |
| `roof_seal_cells.json` | The leak test's roof seal made again cell by cell, split at the fin (`make/roof_seal_cells.py`) |
| `south_rim_seal.json` | The dense seal test along P01-S's top (`make/south_rim_seal.py`) |
| `folds_seen.json`, `folds_seen_P01-N.json` | Whether any view sees a folded or turned-over roof triangle of either bend (`make/folds_seen.py`) |
| `leaks_before.json`, `leaks_after.json`, `leaks_over_map_*.png`, `roof_seal_map_*.png` | The leak test on each kit |
| `leaks_same_origins.json` | The leak rays from the same points in both kits |
| `sky_144_before.json`, `sky_144_after.json` | Background pixels by piece in the 144 views |
| `new_sky_traced.json` | The background pixels that are new after this step, traced into both kits |
| `masks_144_before.npz`, `masks_144_after.npz`, `masks_200_after.npz` | The kit-only magenta masks of the captures |
| `trace_144_before.json`, `trace_144_after.json`, `trace_200_after.json` | The gap trace of every background pixel |
| `scorecard_before.json`, `scorecard_after.json` | The road's scorecard |
| `watertight_before.json`, `watertight_after.json` | Every mesh closed |
| `collision_report_before.json`, `collision_report_after.json`, `collision_check_after.json` | The collision builder's report and the independent check |
| `normal_breaks_after.json` | Step 5's shading measure on this kit |
| `props_contact.json`, `props_moves.json` | The props' contacts, and why each moved prop moved |
| `route.json`, `route_change.png`, `headroom.json` | Walking and headroom, before and after |
| `plate_render_compare.json`, `plate_render_compare.jpg` | The plate camera, before and after, by the same builder |
| `plate_void_traced.json`, `plate_void_traced.png` | The plate camera's void, traced into both kits |
| `logs/` | The run logs: captures, leaks, traces, collision, shading, strata, the builder's export |
| `make/` | Every script that made these files |
