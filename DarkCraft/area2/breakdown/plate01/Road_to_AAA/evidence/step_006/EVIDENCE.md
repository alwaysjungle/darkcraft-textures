# Step 6 evidence: P01-N at true proportions

**The step, as `road.json` gives it.**
- **Work:** Rescale P01-N from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof.
- **Acceptance:** P01-N: height-to-width stretch at most 1.2 (now 1.94). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-N and overall. Its strata no longer smeared in its close-ups (critic).
- **The plan's views for this step** (`../../PLAN_v3.md`, step 6's row): C02, C03, W25N.
- **The plan's rule for the wall steps** (`PLAN_v3.md`, Decisions, "Wall height"): walls go back to true proportions and the roof's rim descends to meet each wall top. The room height holds over the floor: at least 6 m once 1.5 m in from the wall line.
- No note was carried to this step from an earlier one.

**The kits compared.**
- **Before:** the kit as step 5 passed it. Its SHA-1 list `kit_sha1_before.txt` is the same as `../step_005/kit_sha1_after.txt`. The repository held it up to commit `ac73f08`. To rebuild it:
  `mkdir KB && git archive ac73f08 DarkCraft/area2/breakdown/plate01/Map_Pieces/kit | tar -x -C KB --strip-components=6`
- **After:** this step's kit, committed at `871d323`, with SHA-1 list `kit_sha1_after.txt`. The repository's `Map_Pieces/kit` still holds these files.
- Every check below was run on these two sets of files.
  - The viewer captures were checked against the SHA-1 lists before and after capturing (`logs/captures.log`, `logs/cap_kit_check_after.txt`).
  - `trace_144_before.json` names the repository's kit path, `Map_Pieces/kit`. It ran at 13:33, when that path still held step 5's files: the export ran at 14:26.

**Words used in this note.**
- **Height-to-width stretch** (the acceptance's measure; the scorecard's `height_to_width_scale`): the piece's height scale over the geometric mean of its two plan scales, s_z / √(s_x·s_y), from `kit.json` `scale_xyz`. The source model is 1 in every direction, so 1.94 means the wall was drawn 1.94 times as tall as its model.
- **Vertical texture stretch** (`make/texel_stretch.py`): per wall triangle (normal within 30° of level), the texture's scale along the face's horizontal over its scale along the face's vertical, in UV units per metre. It is 1 where a texel is drawn as tall as it is wide, and 2 where it is drawn twice as tall, which is when the strata look smeared.
- **Wall faces with no roof over them** (`leaks.json` `roof_seal.no_roof_over_the_wall`, which the scorecard reads as `wall_faces_without_roof`): the share of the wall cells at the inner face of every wall (0.25 m grid: wall top above 3 m, next to the floor) with no roof surface above them. By piece, each cell is given to the piece whose top it is.
- **Upward leak rays** (`leaks.json`; the scorecard's `upward_leak_rays`): rays cast from 1.6 m above every walkable point of a 1.5 m grid in the room, 4 × 72 of them at 25–85° up, that hit nothing and do not leave through the sky hole. By piece, a ray is given to the wall piece whose rim sample is nearest to where it crosses the room's outline, or to P01-ROOF when it leaves through the roof inside the outline.
- **Sky pixels in the walking views** (`make/sky_by_piece.py`): the empty-background pixels of kit-only captures, in the 108 walking views W01N–W27W of `audit/shots.json`. The captures use `KIT_ONLY=1 MAGENTA=1`, so every pixel the kit's GLBs do not cover is magenta. Each pixel is traced by ray into the kit, and given to a piece the same way as a leak ray.
- **Plan wall line:** the room's outline in the plan (`plate01_map_pieces.O`). Along P01-N it runs at y 21.27. P01-N's face stands north of it, at y 21.5–21.9 (`sections.png`).
- **Clay:** a viewer capture with every lit material plain grey, under one more light that travels with the camera from its upper left (`CLAY=1`). It shows the shape without the colour maps.

## In short

- **P01-N is at true proportions.**
  - Its height-to-width stretch is **1.20** (1.19997), down from 1.94. `kit.json` `scale_xyz` went from [7.457, 8.948, 15.877] to [7.457, 8.948, 9.802].
  - Its top came down from 7.55 m to 4.66 m.
  - Its UVs and images are untouched. Its mesh is the same full-density mesh, drawn 0.6174 times as tall.
- **The roof's rim is bent down onto it.**
  - The bend is an S-bend along x 10.0–15.65 m, with a 3 m fade at each end.
  - At P01-N's face the roof comes down 2.73 m. In every one of the 113 face columns, the roof's underside reaches at least 0.31 m *below* the wall's top (0.89 m at the median) within 25 cm behind the face, so they overlap.
  - The ceiling 1.5 m or more in from the wall line is untouched: its lowest point is 6.24 m before and after (the plan asks for 6 m).
- **Wall faces with no roof over them:** 0.206 → **0.203** overall. Over P01-N: 0 → **0**.
- **Upward leak rays:** 394 → **394** overall. Over P01-N: 0 → **0**. From the same points, they are the same rays, ray for ray.
- **Sky pixels in the 108 walking views:** 404,269 → **404,269**. Past P01-N: 0 → **0**. The kit-only masks of all 144 views are bit-identical before and after.
- **The strata.**
  - The vertical texture stretch on P01-N's wall faces (area-weighted median) went from 1.965 to **1.238**. The source model's own is 0.984.
  - Where the camera sees P01-N, the median is **1.13–1.29** in every view where its wall fills more than 2,000 rays. Before, it was 1.69–1.98.
  - In the close-ups C02, C03 and W25N, its rock now reads as horizontal ledges where it was smeared upright.
- **The leak test's rim measure** now reports a 5.25 m "gap under the roof" along P01-N (0 before). That is where the measure samples, not an opening. It samples at the plan wall line, in front of P01-N's face, where the bent roof is still coming down. A dense ray test along the wall top finds no way out: of 1,038,225 rays cast north over the wall in both kits, none leaves the room, and in every one of the 113 columns along P01-N the roof comes down to the wall's top surface or below it ([the rim measure](#c2b-the-rim-measures-gap-under-the-roof-and-the-dense-seal-test)).
- **Side effects, each carried to the step that owns it:**
  - The NE bench is no longer reachable on the render walk grid. It was reached only from P01-N's raised lip. Reachable area: 323.6 → 306.1 m². Carried to step 18.
  - Level leak rays: 223 → 232. The 9 extra rays come from 3 new test points on the lowered lip and leave through the west slot. Carried to step 30.
  - The roof's top dips along its north edge, seen from outside. Carried to step 33.
  - The bend's fade reaches onto P01-NE's upper face. Carried to step 9.
  - Headroom under P01-N's lowered overhang. Carried to step 96.
  - [The side effects](#side-effects-and-notes-carried-forward) section lists all of them.

## The criteria

| # | Criterion | Measure and file | Before | After | Met |
|---|---|---|---|---|---|
| 1 | P01-N: height-to-width stretch at most 1.2 | s_z/√(s_x·s_y) from `kit.json` `pieces.P01-N.scale_xyz`. The scorecard's `pieces.P01-N.height_to_width_scale` (`scorecard_*.json`) | 1.944 (scorecard 1.94) | **1.19997** (scorecard 1.2) | yes |
| 2 | Wall faces with no roof over them: no worse, over P01-N and overall | `leaks_*.json` `roof_seal.no_roof_over_the_wall` and `roof_seal.by_piece['P01-N']`. The scorecard's `structure.wall_faces_without_roof` | 0.206 of 369 cells; P01-N 0.0 of 28 | **0.203** of 374 cells; P01-N **0.0** of 30 | yes |
| 3 | Upward leak rays: no worse, over P01-N and overall | `leaks_*.json` `rays_out_by_piece` (P01-N has no entry: 0). The scorecard's `structure.upward_leak_rays`. Same points in both kits: `leaks_same_origins.json` | 394; P01-N 0 | **394**; P01-N **0** | yes |
| 4 | Sky pixels in the walking views: no worse, over P01-N and overall | `sky_144_*.json` `walking_views` (`magenta_px`, `outside_by_piece`) | 404,269 px; P01-N 0 | **404,269** px; P01-N **0** | yes |
| 5 | Its strata no longer smeared in its close-ups (critic) | `closeup_C02.jpg`, `closeup_C03.jpg`, `closeup_W25N.jpg` (colour and clay, before and after); `strata_*.jpg`; `texel_stretch_P01-N.json`; `strata_in_view.json` | stretch median 1.965; in view 1.69–1.98 | stretch median **1.238**; in view **1.13–1.29** | for the critic |

## What this step did

1. **P01-N is rescaled to true proportions.**
   - The code is in `plate01_tripo_kit.py` (walls listed in `KIT_TRUE_WALLS`, here `P01-N`). The record is in `kit.json` `pieces.P01-N.true_proportions`, copied into `roof_bend_record.json`.
   - The builder used to raise every wall to the roof (`raised_to_the_roof`). For P01-N it now scales the height by 0.6174 about the floor (z 0) instead. Its height scale becomes 1.2 times the geometric mean of its plan scales: 15.877 → 9.802.
   - The mesh is the same full-density mesh (step 3), with the same UVs and images.
   - The export applies the object's scale, so the GLB's positions are the old ones with their height scaled by 0.6174 about the floor. The P01-N node's translation came down with them (its height, −1.045 → −0.645 m). The glTF JSON differs nowhere else.
   - The builder shades every piece on its shape in kit space (step 5), so P01-N's normals were made again for the new shape (`normals_fit.json`).
   - Its top went from 7.55 m to 4.66 m. Its lip, the low ledge in front of the wall (x 13–16, y 16–21.5), went from about 1.0 m to 0.6 m.
2. **The roof's rim is bent down onto it.**
   - The code is in `plate01_roof_bend.py` (new at `65607ff`), run by the builder. The record is in `kit.json` `pieces.P01-ROOF.rim_bent_onto['P01-N']`, copied into `roof_bend_record.json`.
   - The bend runs along x 10.0–15.65 m, P01-N's span, with 3 m fades at each end. The rim turns down on a 1.2 m radius, turns back on a 1.6 m radius through 80°, and is tucked 0.3 m behind the wall top.
   - 6,146 of the roof's 52,191 vertices moved. `same_shape.json` counts 5,744 distinct positions moved by more than 0.1 mm, all within x 6.98–18.67 and y 20.03–26.43.
   - **At P01-N's face:**
     - The roof comes down 2.70–2.73 m (p5–p95).
     - In every one of the 113 face columns (every 5 cm), the lowest roof underside from 5 cm in front of the face to 25 cm behind it is below the wall's top. The difference is −0.98/−0.89/−0.38 m at p5/p50/p95, and −0.31 m at its highest (`roof_underside_at_the_face_minus_wall_top_m_p5_p50_p95_max`).
   - **The room height:**
     - The bend begins at most 1.49 m in front of the face, so the ceiling 1.5 m or more in from the wall line is untouched. Over 11,255 cells, its lowest point is 6.24 m before and after (p1 6.53).
     - The plan asks for at least 6 m (`measure.ceiling_1_5_m_or_more_in_from_the_wall_line`).
   - **Turned triangles:**
     - In the room, no triangle of the roof is turned over.
     - Outside the room, in the fold on the roof's upper side, 40 are (`triangles_turned_over` 40, `triangles_turned_over_in_the_room` 0).
     - The underside's edges in the room keep their length within 0.89–1.09× (p1–p99).
3. **Props kept on the rock.**
   - The four F2 amber fungus caps rest on P01-N's rock. The rescale opened their gaps, so the builder moved each one back to the gap it had (`kit.json` `pieces.P01-DRESSING.props_kept_on_the_rock_of_true_walls`).
   - Each move is a pure translation of 5.0–40.8 mm, fully accounted for by the builder's records (`props_moves.json`).
4. **The builder's outputs were rebuilt for the new kit:**
   - the collision of P01-N, P01-ROOF and P01-DRESSING, with step 2's method (`plate01_collision.py` with `COL_ONLY`; the other nine were kept and measured again);
   - the walk grid, `watertight.json` and the leak test;
   - the plate camera render, which the builder now renders on every export (`plate_render_compare.json`).
5. **Tools.**
   - `plate01_kit_leaks.py` now also gives its rays and roof seal per wall piece (`ac73f08`). Its rays and totals are unchanged.
   - `plate01_kit_report.py` now lists the true walls and the commit each render was made at. The kit README and sheet were regenerated with it.

## Checks

### C1. The stretch (`kit.json`, `scorecard_*.json`, `same_shape.json`)

- **From `kit.json` `scale_xyz`:**
  - Before: 15.877 / √(7.457 × 8.948) = 15.877 / 8.1685 = **1.944**.
  - After: 9.802 / 8.1685 = **1.19997**.
  - The scorecard reads 1.94 → 1.2.
- **Measured from the GLBs** (`same_shape.json` `pieces.P01-N`):
  - The triangle corners after (kit space, node transforms applied) are the corners before with their height scaled about z 0. The fitted factor is 0.617355; the recorded one is 0.6174.
  - They agree within 0.34 mm, and no plan position moved (`largest_xy_difference_m` 0.0).
  - The highest point went from 7.552 m to 4.662 m.
  - The 94,782 triangles and their file order are kept. The UVs are identical at all 284,346 corners. The three images are byte-identical.
  - In the glTF JSON, the only part that differs is node P01-N: its translation's height went from −1.045 m to −0.645 m (×0.6174). The node has no scale; the export bakes the scale into the positions.
- **The normals changed because the shape did** (`normals_fit.json`):
  - Measured as the viewer draws them (in kit space), the shading normals fit the new triangles as well as the old ones fitted the old.
  - Angle between each corner's normal and its triangle, p50/p90/p99: 11.35/41.11/75.74° before, 11.62/41.09/76.76° after. Corners over 90°: 0.41% and 0.41%.
  - P01-ROOF: 7.17/33.16/70.37° before, 7.49/33.31/70.94° after.

### C2. Wall faces with no roof over them (`leaks_before.json`, `leaks_after.json`: `roof_seal`)

| Piece | Inner wall cells | No roof over the wall | Roof meets within 0.25 m |
|---|---|---|---|
| **P01-N** | 28 → 30 | **0.0 → 0.0** | 0.714 → 0.767 |
| P01-NW | 89 → 92 | 0.180 → 0.174 | 0.371 → 0.391 |
| P01-NE | 53 → 53 | 0.472 → 0.472 | 0.358 → 0.434 |
| P01-E | 44 → 44 | 0.386 → 0.386 | 0.114 → 0.114 |
| P01-S | 88 → 88 | 0.102 → 0.102 | 0.773 → 0.773 |
| P01-SW | 43 → 43 | 0.163 → 0.163 | 0.349 → 0.349 |
| P01-W | 23 → 23 | 0.087 → 0.087 | 0.522 → 0.522 |
| P01-SE | 1 → 1 | 0.0 → 0.0 | 0.0 → 0.0 |
| **All** | 369 → 374 | **0.206 → 0.203** | 0.466 → 0.487 |

- **Changes outside P01-N.**
  - The inner wall cells rose by 5: P01-N +2, P01-NW +3. They are found from the tops seen from above, which changed along P01-N. P01-NW's 16 cells with no roof over them are the same count before and after.
  - P01-NE's "meets" rose because the bend's fade reaches its upper face (side effects).
  - The other pieces are unchanged.
- **Other `roof_seal` figures.**
  - Overall, the gap at the walls (p10/p50/p90) went from −0.61/0.10/2.47 m to −0.81/0.09/2.47 m, and over P01-N from −0.81/−0.03/0.89 m to −1.01/−0.05/0.62 m.
  - The underside's tilt at the walls went from 1.0° to 4.5°, because the rim now comes down at the north wall.
  - The floor without roof is 24.6 m² before and after, and the sky hole 17.3 m² before and after.
- **The rim measure** of the same file (`rim.by_piece['P01-N']`): `no_roof_above_m` is 0 → 0. Its `gap_under_roof_m`, 0 → 5.25, is treated next.
- **Maps:** `roof_seal_map_before.png` and `roof_seal_map_after.png`, as the leak tool draws them.

#### C2b. The rim measure's "gap under the roof", and the dense seal test

**What the rim measure does** (`plate01_kit_leaks.py`, the `rim` block).
- Every 0.25 m along the plan wall line, it takes the highest wall top within −0.6 to +0.8 m of the line, and the roof's underside on the line and 0.5 m inside it, whichever is lower.
- It counts a gap where that underside is more than 0.15 m above the wall top.

**Why it reads 0 m before.** The raised wall's top (7.47–7.54 m) stood above the roof's underside on the line (6.74–7.01 m).

**Why it reads 5.25 m after.** P01-N's top is at 4.61–4.65 m, and its face stands at y 21.5–21.9, north of the line at y 21.27. The bent rim comes down to the wall top at the face. On the line itself the roof is still on its way down: its underside there is 5.01–6.45 m (`rim.samples`, x 10.44–15.43). So the measure reads 0.4–1.8 m of "gap" in front of the face, inside the room.

**`sections.png` shows the rim reaching the wall top** at x 10.6, 12.8 and 15.0. The rim (blue) comes down past the line and over P01-N's top (red), and ends 3.1–4.4 m above the floor, behind the top of the face.

**So the measure's place is wrong for a wall at true proportions.** For P01-NE it was already wrong before this step: there the highest top in its strip is mostly the bench (1.47–1.6 m), not the wall, and it reads a gap along all 8.5 m of P01-NE's run in both kits (and along 4.25 of P01-NW's 11 m in both).

**The question it stands for is answered directly by `make/north_rim_seal.py`** (`north_rim_seal.json`). Can anything get out between P01-N's top and the roof? The script checks this in two ways.

1. **Ray fans** (`ray_fans`).
   - The test covers every 0.05 m of x from 7.0 to 18.65 m: P01-N's span and the bend's two fades, 234 columns.
   - In each column, rays go north in the vertical plane x = const, one every 0.25° of elevation from −10° to +85°. They start from 12 origins in the room: y 16.0, 17.5, 19.0 and 20.5, at z 1.6, 3.0 and 4.5.
   - 2,725 origins are in open air. The other 83 are skipped; they lie inside rock, such as P01-NW's at y 20.5 near x 7.7–9 (`origins_skipped`).
   - **Of 1,038,225 rays, 0 leave the room**, before and after, over P01-N and over both fades.
2. **The roof over the wall top, column by column** (`roof_over_the_wall_top`).
   - The test covers every 0.05 m of x from 10.0 to 15.65 m and every 0.02 m of y from 20.8 to 23.2 m. In each column it compares P01-N's top with the lowest roof surface above 0.5 m.
   - P01-N has a top in 113 of the 114 columns (none at x 15.65, its end). In all 113, the roof comes down to P01-N's surface or below it at the same y. This is stricter than the builder's measure above, which compares with the wall's highest point. The largest such overlap along each column is:
     - before, 0.57–1.31 m;
     - after, 0.17–1.60 m (median 1.51 m).
   - Where they meet, after (`by_column_every_0_25_m`):
     - The wall reaches within 0.3 m of its top at y 21.38–21.80 (the top of its face).
     - The roof reaches the wall top from y 21.48–21.80, within 0.1 m of the top of the face, in front or behind, in each column listed.
   - So along P01-N the roof meets the wall at its face, 0.1–0.5 m north of the plan wall line, where the rim measure does not look. The upward leak rays (C3) and the background pixels of the 144 views (C4) agree: nothing new gets out.

### C3. Upward leak rays (`leaks_*.json`, `leaks_same_origins.json`)

**Totals.**
- Upward rays out: **394 → 394** (scorecard `upward_leak_rays` 394 → 394).
- By piece, before and after:

  | Piece | Upward rays out |
  |---|---|
  | P01-E | 106 |
  | P01-FLOOR | 95 |
  | P01-ROOF | 72 |
  | P01-SE | 55 |
  | P01-NW | 26 |
  | P01-NE | 19 |
  | P01-W | 13 |
  | P01-SW | 8 |
  | P01-N | none (0) |

**The same points in both kits** (`leaks_same_origins.json`, `make/leaks_same_origins.py`).
- The leak test casts from the walkable points of the kit it runs on. After this step there are 120 of them, against 117 before. The 3 new points are on P01-N's lowered lip: x 15, y 16.5, 18 and 19.5, ground 0.62–0.66 m.
- Cast from the 117 points of the kit before, in both kits:
  - Upward rays: 394 and 394.
  - Level rays: 223 and 223.
  - No ray leaves in one kit and not in the other (the four `*_only_*` lists are empty).
- The 3 new points add **0** upward rays.

**Level rays** (not in this step's acceptance): 223 → **232**.
- The 9 extra rays all come from the 3 new points. They are cast at 5.12–5.16 m (4.5 m above the lip) and leave through the west slot at x 2.36–3.03, y 16.06–17.39 (P01-NW's share went from 170 to 179).
- From the same 117 points, the kit lets out the same 223 rays, ray for ray.
- This is the west slot at 4.5–5 m that steps 8 and 30 name (step 30: "Close the west slot … 0 level leak rays"). The note is carried to step 30.

**Maps:** `leaks_over_map_before.png` and `leaks_over_map_after.png`.

### C4. Sky pixels in the walking views (`sky_144_before.json`, `sky_144_after.json`; captures `masks_144_*.npz`)

**The 108 walking views.**
- 53 of them have background, in both kits.
- Background pixels: **404,269 → 404,269**, of which 0 hit a surface, 0 are sky through the hole and 404,269 are outside the sky hole, in both kits.

| Background outside the sky hole, by piece | Before = after (px) |
|---|---|
| P01-FLOOR | 129,151 |
| P01-E | 83,862 |
| P01-NW | 77,338 |
| P01-SE | 75,016 |
| P01-W | 38,815 |
| P01-NE | 87 |
| **P01-N** | **0** |
| P01-ROOF | 0 |

**The other 36 views** (close-ups, props, up views): 446,492 → 446,492 px, piece by piece the same.

**The masks themselves are bit-identical.** `masks_144_before.npz` and `masks_144_after.npz` hold the kit-only magenta masks of all 144 views, packed by `plate01_pinhole_trace.py --pack`. Every view's mask is equal before and after (`numpy.array_equal`).

**The gap trace.** `trace_144_before.json` and `trace_144_after.json` agree in every total: 850,761 px, 0 through a piece, 19 at a surface edge, 9 pinholes, all between pieces.

**No player view sees the roof's dip.** From outside the room (V_aerial), the bend lowers the roof's outline along its north edge (`aerial_north_edge.jpg`). No walking view sees it (carried to step 33).

### C5. The strata (`texel_stretch_P01-N.json`, `strata_in_view.json`, the close-ups)

**On the mesh** (`make/texel_stretch.py`). Vertical texture stretch on P01-N's wall faces, area-weighted p25/p50/p75:

| Mesh | p25 | p50 | p75 |
|---|---|---|---|
| Before | 1.689 | 1.965 | 2.172 |
| After | 1.075 | **1.238** | 1.354 |
| Source model (`tripo_in` GLB) | 0.892 | 0.984 | 1.065 |

**Where the camera sees it** (`make/strata_in_view.py`, `strata_in_view.json`).
- One ray goes through every 4th pixel of each view, the viewer's camera at 1280 × 720 (57,600 rays). Each ray that first hits a wall face of P01-N takes that triangle's stretch.
- The table covers the 16 views where those rays number more than 2,000. "Over 1.4" is the share of P01-N's wall rays stretched more than 1.4 times.

| View | Wall rays before → after | Stretch p50, before → after | Over 1.4, before → after |
|---|---|---|---|
| C02 | 4,157 → 2,571 | 1.74 → **1.13** | 0.83 → 0.16 |
| C03 | 35,005 → 24,236 | 1.94 → **1.22** | 0.93 → 0.20 |
| C04 | 3,828 → 3,653 | 1.69 → 1.14 | 0.82 → 0.19 |
| W05N | 2,988 → 1,379 | 1.90 → 1.22 | 0.92 → 0.22 |
| W06N | 2,993 → 1,382 | 1.92 → 1.23 | 0.93 → 0.24 |
| W10N | 5,159 → 2,354 | 1.87 → 1.20 | 0.91 → 0.17 |
| W11N | 5,228 → 2,525 | 1.92 → 1.24 | 0.93 → 0.26 |
| W12N | 4,901 → 2,380 | 1.93 → 1.25 | 0.93 → 0.28 |
| W15N | 9,947 → 4,674 | 1.83 → 1.19 | 0.90 → 0.16 |
| W16N | 9,423 → 4,698 | 1.98 → 1.29 | 0.94 → 0.34 |
| W20N | 14,292 → 8,907 | 1.82 → 1.20 | 0.89 → 0.18 |
| W21N | 18,985 → 10,869 | 1.77 → 1.18 | 0.89 → 0.16 |
| W22N | 11,436 → 7,942 | 1.85 → 1.22 | 0.91 → 0.19 |
| W25N | 18,273 → 13,739 | 1.90 → **1.21** | 0.91 → 0.19 |
| W26N | 37,387 → 25,778 | 1.84 → 1.20 | 0.90 → 0.17 |
| P_F2 | 31,449 → 14,432 | 1.74 → 1.18 | 0.86 → 0.12 |

- P01-N fills less of these frames now, because the wall is lower and the bent roof covers its old top. U6, an up view, saw 4,991 of its wall rays before and sees none now: the bent rim is in front of it.
- The rays also record which piece each one sees, before and after (`share_of_rays_by_piece`, and `rays_that_see_another_piece` with every change of piece).

**The close-ups** (`closeup_C02.jpg`, `closeup_C03.jpg`, `closeup_W25N.jpg`). Each sheet shows colour before | after on top and clay before | after below, at full size.

What is P01-N in each frame (`strata_in_view.json` `share_of_rays_by_piece`, after):
- **C03:** P01-N fills 69% of the frame, the centre and right.
  - In clay, the rounded upright bulges of before are horizontal ledges now. In colour, the strata read as stacked layers with crisp edges.
  - The dark rock on the left is P01-NW.
- **W25N:** P01-N is the right half (39% of the frame).
  - In clay and colour, it now shows layered horizontal ledges.
  - The large rounded rock on the left half is P01-NW. It is unchanged and still stretched; its own step is step 10, with views C01 and C21.
- **C02:** P01-N is only the lower right (7% of the frame): the front of its lip and a narrow strip of wall beside the bench.
  - The large rock that fills the left and centre is P01-NW (69% of the frame), unchanged.
  - `strata_C02.jpg` tints P01-N's wall pixels by their stretch, so it shows which pixels are P01-N: mostly red and yellow before, mostly blue and green after.

**The stretch sheets** (`strata_C02.jpg`, `strata_C03.jpg`, `strata_W25N.jpg`). They tint every P01-N wall pixel by its stretch: blue under 1.1, green 1.1–1.4, yellow 1.4–1.7, red over 1.7. The tint is drawn from the rays, so it also covers the viewer's mini-map in the lower right.

**The other north views:** `north_colour.jpg` and `north_clay.jpg` show the 21 views that look at the north wall and its neighbours, and V_plate, before | after at half size.

## What else changed, and what did not

**The GLBs** (`same_shape.json`, `make/same_shape6.py`).

- **Byte-identical:** 8 of the 12 pieces: P01-C, P01-E, P01-FLOOR, P01-NE, P01-NW, P01-S, P01-SW, P01-W.
- **P01-N:** see C1.
- **P01-ROOF:**
  - Its 94,662 triangles are kept, with UVs identical at all 283,986 corners and the three images byte-identical. The glTF JSON is the same apart from buffer layout.
  - 5,744 positions moved, by 1.91 m at the median and at most 4.44 m.
  - Its normals were made again where it bent: 41,019 corners differ (`normals_fit.json`, C1).
- **P01-DRESSING:**
  - The four F2 amber fungus caps on P01-N moved, each by a pure translation: 13.4, 40.8, 5.0 and 13.9 mm (best-fit turn 0°, largest departure from the mean move 0.0 mm).
  - The builder's records account for each move within 0.1 mm per axis (`props_moves.json`): the move back onto P01-N's rock after its rescale, plus the step 5 remake's move back, which changed with the rock under it.
  - The other 63 primitives are unchanged: 22 are identical index for index, and 41 have the same vertices with their triangles listed in another order by the export.
- **P01-SE:** no position, normal or UV changed. The tangents of 2 of its 57,889 vertices differ by at most 0.0001, the exporter's rounding.

**The props' contacts** (`props_contact.json`; step 5's exact measure, run on both kits).
- No prop came loose (`came_loose` is empty), and no gap grew, on the rock or on another prop (`gap_grew_by_mm_max` 0.0 for every kind).
- F2 cap.003's gap to P01-N went from 52.48 to 35.46 mm. The remake's move back now runs toward the lowered rock.
- The 12 flames and 28 wire ends touch what they rest on, before and after. The 14 brass pegs keep their gaps of at most 8.0 mm to their posts.

**The frames** (`frames_changed.json`, `changed_views_colour.jpg`, `pieces_changed.jpg`). The same 144 views and 4 presets were captured before and after.
- Share of the frame changed by more than 24 levels, over the 148 colour views:
  - under 0.1% in 93 views;
  - 0.1–1% in 12 views: U3, V_aerial, V_out, W01N, W02N, W03E, W05N, W06N, W07N, W09E, W13N, W21W;
  - 1% or more in 43 views.
- Only P01-N, the roof's bend, the four F2 caps and P01-SE's two tangents changed in the files (above). So the frames can only change where these are seen, or where their light and shadow fall.
- `changed_views_colour.jpg` outlines the changed pixels of the 12 most-changed views: all on P01-N's face and lip, the bent rim and the F2 caps. `pieces_changed.jpg` marks, for the north views, every ray that sees another piece now.
- The step-5 close-ups C12, C18 and C19 are pixel-identical (`over_8` 0).

**The plate camera.** `plate_render_compare.json` and `.jpg` compare Blender renders by today's builder, the kit before (`--raised-walls`) against the kit after.
- Art match against the painting: 9.54 → 9.25 weighted ΔE.
- Pixel change: mean ΔE 1.11; 5.8% of pixels changed by more than 5.
- Void share: 0.0029 → 0.0029.

**Walking** (`route.json`, `route_change.png`).
- The ground moved by more than 1 cm on 269 cells (x 8.5–15.75, y 16.0–22.75). On 257 of them the ground is P01-N's lip.
- The cells no longer reachable on the render grid are covered under side effects.

## The earlier steps, checked again on this kit

**Step 1: "Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard)".**
- Every base colour is unchanged: 4096 px, and 8192 for the floor. The changed GLBs' images are byte-identical (`same_shape.json`).
- Texel density against the 0% scorecard (`../../scorecard_baseline.json`) moved only on the two reshaped pieces:
  - **P01-N:** 98 → 225 px/m (2.30×). Its surface shrank from 273.2 to 207.9 m².
  - **P01-ROOF:** 49 → 97 px/m (1.98×; 98 = 2.00× at step 5). The bend adds 21.7 m² of surface (1,112.2 → 1,133.9 m²) under the same map. This is the drift step 3's evidence explained: the same texels over a larger surface. Carried to step 51, the texel-density step.
  - **All other pieces:** unchanged since step 5 (1.96–2.00×, from step 3's full-density surfaces).

**Step 2: collision.** The collision check, run on this kit (`collision_check_after.json`, `plate01_collision_check.py`), gives:
- Every piece is closed and coherently oriented, with at most 2,496 triangles.
- Each piece has 97.6–100% of its render surface within 0.10 m. P01-N is at 99.88%, P01-ROOF at 99.82% and P01-DRESSING at 99.88%.
- The walk grid from collision matches the render walk grid within 5 cm on **98.63%** of the 4,897 reachable cells (limit 98%).

**Step 3: full density.** Every piece keeps its triangle count. The changed pieces keep their triangles in file order (`same_shape.json` `triangles_before_after`), so LOD0 is still 100% of each source's triangles.

**Step 4: no pinholes.**
- `watertight_after.json`: every structural piece and every dressing mesh is closed (`all_closed`), with no failures.
- **144 views** (`trace_144_after.json`): 0 pixels through a piece.
- **200 more random views** (`trace_200_after.json`, captured on this kit; `masks_200_after.npz`):
  - 0 pixels through a piece. There are 100 pinholes: 99 between pieces and 1 at a surface edge.
  - The per-view pinhole counts are identical to step 4's (`../step_004/trace_200_more_views.json`).
  - 38 views' magenta counts changed since step 4, by −57 to +2 px (steps 5 and 6).

**Step 5: smooth shading.**
- `normal_breaks_after.json`, `all_pass`: 0.635–1.894% of interior edges per piece break above 40° (P01-N 1.894%, P01-ROOF 1.879%), and P01-DRESSING 0%. The limit is 2%.
- C12, C18 and C19 are pixel-identical before and after.

## Side effects, and notes carried forward

`make/carry_notes6.py` adds each of these to `road.json` `carried`, for the step named.

1. **The NE bench is no longer reachable on the render walk grid** (`route.json`, `route_change.png`). Carried to **step 18**.
   - The bench's top is at 1.4–1.6 m, at x 16.5–22.25 and y 20.75–21.75. Its south step is at 0.83–0.97 m. Both were reached only from P01-N's lip, which the stretch had lifted to 1.0–1.2 m.
   - At true proportions the lip is at 0.58–0.76 m, a 0.8 m step below the bench. On the render grid, 280 cells (17.5 m²) are no longer reachable, and the scorecard's reachable area went from 323.6 to 306.1 m².
   - The exit passage is still reachable.
   - On the collision grid the bench is still reachable (5,199 → 5,200 cells), up a ramp that P01-NE's simplified collision makes at its front edge.
   - Step 18 brings the bench to the plan's 0.5 m.
2. **The scorecard's "bench_NE (plan 0.5)" reads 0.53 m (0.86 before), but the bench did not move.** The zone is a median over the floor, the lip and the bench top. Carried to **step 18**, to measure the bench top itself.
3. **The bend's fade over P01-NE.** Over x 15.65–18.65 the bent rim reaches down to about 3.8 m, at or inside P01-NE's upper face (`sections.png`, x 15.0 and 16.6). Carried to **step 9**, P01-NE's true proportions.
4. **Level leak rays 223 → 232**, from the 3 new test points (C3). Carried to **step 30**.
5. **The roof's top dips along its north edge, seen from outside** (`aerial_north_edge.jpg`, V_aerial, clay and colour). The 40 triangles turned over in the fold are there. No walking view sees it. Carried to **step 33**, the step that makes the roof whole.
6. **P01-ROOF's texel density** 98 → 97 px/m (step 1 above). Carried to **step 51**.
7. **The kit's doc renders are stale.** `top_raw.png`, `aerial_no_roof.png`, `exploded_roof_lifted.png`, the two walk renders and `before_after_roof_seat.jpg` were last made at `c29ff89`, before road step 1. The kit README now says so. Carried to **step 13**.
8. **Headroom** (`headroom.json`, `make/headroom.py`). Carried to **step 96**, the headroom step: it should be re-measured at each wall step.
   - Over the 221 reachable cells whose headroom changed, the lowest structural surface is 2.60 m above the floor, at x 12.62, y 21.62 (4.21 m before). It is under P01-N's own overhang, which came down with the wall: where P01-N is the lowest surface, headroom after over before is 0.617, its height scale's ratio.
   - Reachable cells under 2.1 m: 73 → 72.
9. **The plate camera's art match** in the scorecard went from 11.27 to 9.25. Since this step the builder re-renders the plate camera on every export; the old figure was a `c29ff89` render. By the same builder the change is 9.54 → 9.25. Carried to **step 57**.

## How to check

Run from the repository root, with `EV=DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_006`, `KB` the kit before (above) and `KA=DarkCraft/area2/breakdown/plate01/Map_Pieces/kit`. Each script's own docstring says what it measures.

**Pure numpy, seconds to a minute each:**
- `python3 $EV/make/texel_stretch.py $KB P01-N` and `python3 $EV/make/texel_stretch.py $KA P01-N` print the stretch.
- `python3 $EV/make/same_shape6.py $KB $KA out.json`
- `python3 $EV/make/normals_fit.py $KB $KA out.json`
- `python3 $EV/make/headroom.py $KB $KA out.json`
- `python3 $EV/make/route_change.py $KB $KA outdir`
- `python3 $EV/make/sections.py $KB $KA out.png 8.6 10.6 12.8 15.0 16.6`
- `python3 $EV/make/roof_bend_record.py $KA out.json`
- `python3 $EV/make/props6.py $KB $KA kit_before.json outdir`, where `kit_before.json` comes from `git show ac73f08:DarkCraft/area2/breakdown/plate01/Map_Pieces/kit/kit.json`.

**Background pixels by piece and the trace:**
- `python3 $EV/make/sky_by_piece.py $EV/masks_144_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json $EV/leaks_after.json $KA out.json`. With the before masks, leaks and kit, it gives the before figures.
- `python3 -c "import numpy as n; a=n.load('$EV/masks_144_before.npz'); b=n.load('$EV/masks_144_after.npz'); print(all(n.array_equal(a[k], b[k]) for k in a.files))"`
- The traces: `python3 DarkCraft/area2/tools/breakdown/plate01_pinhole_trace.py CAPTURES SHOTS.json OUT.json --kit-only --kit KIT_DIR`. They need the captures, which are not in the repository; the masks are.

**Ray tests with mathutils** (the bpy module, no Blender scene or window):
- `python3 $EV/make/north_rim_seal.py $KB $KA out.json` takes about 4 minutes and uses less than 1 GB.
- `python3 $EV/make/leaks_same_origins.py $KB $KA out.json`
- `python3 $EV/make/strata_in_view.py $KB $KA CAP_BEFORE_STD CAP_AFTER_STD outdir C02 C03 W25N`. It needs the colour captures for its sheets.

**The scorecard:** `python3 DarkCraft/area2/tools/breakdown/plate01_road.py scorecard out.json`, on the repository's kit. `scorecard_before.json` is step 5's own scorecard, byte-identical to `../step_005/scorecard_after.json`.

**The leak test:** `python3 DarkCraft/area2/tools/breakdown/plate01_kit_leaks.py`. It writes `Map_Pieces/kit/leaks.json` for the repository's kit (a bpy script, about 2 minutes). `leaks_before.json` ran at 13:56, with the leak tool as committed at `ac73f08`, on the kit before. `leaks_after.json` is the kit's own `leaks.json` at `871d323`.

**Captures:** `make/captures_step6.sh` (the viewer, `plate01_view_capture.js`, in Chromium). The log is `logs/captures.log`, and it says how the before presets were taken.

## Files

| File | What it is |
|---|---|
| `kit_sha1_before.txt`, `kit_sha1_after.txt` | The two kits' SHA-1 lists |
| `roof_bend_record.json` | The builder's record of the rescale, the bend and the props kept on the rock (from `kit.json`) |
| `same_shape.json` | What changed in each GLB (`make/same_shape6.py`) |
| `normals_fit.json` | How well the shading normals of P01-N and P01-ROOF fit their triangles, before and after (`make/normals_fit.py`) |
| `texel_stretch_P01-N.json` | P01-N's vertical texture stretch, before, after and source |
| `strata_in_view.json`, `strata_C02.jpg`, `strata_C03.jpg`, `strata_W25N.jpg`, `pieces_changed.jpg` | The stretch where the camera sees P01-N, and which piece each ray sees |
| `closeup_C02.jpg`, `closeup_C03.jpg`, `closeup_W25N.jpg` | The plan's three views at full size: colour and clay, before and after |
| `north_colour.jpg`, `north_clay.jpg` | The 21 north views and V_plate, before and after |
| `frames_changed.json`, `changed_views_colour.jpg` | Per view, the share of the frame that changed |
| `aerial_north_edge.jpg` | The roof's north edge seen from outside (V_aerial), before and after |
| `sections.png` | Vertical sections across the north wall at x 8.6, 10.6, 12.8, 15.0 and 16.6 m |
| `north_rim_seal.json` | The dense seal test along P01-N's top (`make/north_rim_seal.py`) |
| `leaks_before.json`, `leaks_after.json`, `leaks_over_map_*.png`, `roof_seal_map_*.png` | The leak test on each kit |
| `leaks_same_origins.json` | The leak rays from the same points in both kits |
| `sky_144_before.json`, `sky_144_after.json` | Background pixels by piece in the 144 views |
| `masks_144_before.npz`, `masks_144_after.npz`, `masks_200_after.npz` | The kit-only magenta masks of the captures |
| `trace_144_before.json`, `trace_144_after.json`, `trace_200_after.json` | The gap trace of every background pixel |
| `scorecard_before.json`, `scorecard_after.json` | The road's scorecard |
| `watertight_before.json`, `watertight_after.json` | Every mesh closed |
| `collision_report_before.json`, `collision_report_after.json`, `collision_check_after.json` | The collision builder's report and the independent check |
| `normal_breaks_after.json` | Step 5's shading measure on this kit |
| `props_contact.json`, `props_moves.json` | The props' contacts, and why each moved prop moved |
| `route.json`, `route_change.png`, `headroom.json` | Walking and headroom, before and after |
| `plate_render_compare.json`, `plate_render_compare.jpg` | The plate camera, before and after, by the same builder |
| `logs/` | The run logs: captures, leaks, traces, collision, shading, strata, the builder's export |
| `make/` | Every script that made these files |
