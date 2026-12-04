# Step 8 evidence: P01-W at true proportions

**The step, as `road.json` gives it.**
- **Work:** Rescale P01-W from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof.
- **Acceptance:** P01-W: height-to-width stretch at most 1.2 (now 1.68). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-W and overall. Its strata no longer smeared in its close-ups (critic).
- **The plan's views for this step** (`../../PLAN_v3.md`, step 8's row): C19, C20. The row's problem column also says "A slot opens at 4.5-5 m". That slot is the west slot the leak test's level rays leave through. It is step 30's subject (0 level leak rays), and C3 gives its rays here.
- **The plan's rule for the wall steps** (`PLAN_v3.md`, Decisions, "Wall height"): walls go back to true proportions and the roof's rim descends to meet each wall top. The room height holds over the floor: at least 6 m once 1.5 m in from the wall line.
- No note was carried to this step from an earlier one (`road.json` `carried` has none for step 8).

**The kits compared.**
- **Before:** the kit as step 7 passed it (`5b9eabf`). Its SHA-1 list `kit_sha1_before.txt` is the same as `../step_007/kit_sha1_after.txt`. The repository held it from `5b9eabf` up to `1679300`. To rebuild it:
  `mkdir KB && git archive 1679300 DarkCraft/area2/breakdown/plate01/Map_Pieces/kit | tar -x -C KB --strip-components=6`
- **After:** this step's kit, committed at `27744e4`, with SHA-1 list `kit_sha1_after.txt`. The repository's `Map_Pieces/kit` still holds these files. (The step's first build, committed at `3411216`, was not kept: its let-back carried the rim out through P01-W's back face. What this step did, 2.)
- Every check below was run on these two sets of files.
  - The captures of the kit after were checked against `kit_sha1_after.txt` before and after capturing (`logs/cap_kit_check_after.txt`).
  - The captures of the kit before are step 7's own captures of its kit after (`../step_007/logs/captures_after.log`), and this step's clay set of that kit, checked against `../step_007/kit_sha1_after.txt` (`logs/cap_kit_check_before.txt`).

**Words used in this note.**
- **Height-to-width stretch** (the acceptance's measure; the scorecard's `height_to_width_scale`): the piece's height scale over the geometric mean of its two plan scales, s_z / √(s_x·s_y), from `kit.json` `scale_xyz`. The source model is 1 in every direction, so 1.68 means the wall was drawn 1.68 times as tall as its model.
- **Vertical texture stretch** (`make/texel_stretch.py`): per wall triangle (normal within 30° of level), the texture's scale along the face's horizontal over its scale along the face's vertical, in UV units per metre. It is 1 where a texel is drawn as tall as it is wide, and 2 where it is drawn twice as tall, which is when the strata look smeared.
- **Wall faces with no roof over them** (`leaks.json` `roof_seal.no_roof_over_the_wall`, which the scorecard reads as `wall_faces_without_roof`): the share of the wall cells at the inner face of every wall (0.25 m grid: wall top above 3 m, next to a floor cell, whose top is under 1.6 m) with no roof surface above them. By piece, each cell is given to the piece whose top it is.
- **Upward leak rays** (`leaks.json`; the scorecard's `upward_leak_rays`): rays cast from 1.6 m above every walkable point of a 1.5 m grid in the room, 4 × 72 of them at 25-85° up, that hit nothing and do not leave through the sky hole. By piece, a ray is given to the wall piece whose rim sample is nearest to where it crosses the room's outline, or to P01-ROOF when it leaves through the roof inside the outline.
- **Sky pixels in the walking views** (`make/sky_by_piece.py`): the empty-background pixels of kit-only captures, in the 108 walking views W01N-W27W of `audit/shots.json`. The captures use `KIT_ONLY=1 MAGENTA=1`, so every pixel the kit's GLBs do not cover is magenta. Each pixel is traced by ray into the kit, and given to a piece the same way as a leak ray.
- **Plan wall line:** the room's outline in the plan (`plate01_map_pieces.O`). Along P01-W it runs north at x 2.74 from y 4.0 to 7.4. It then bulges east into the room to x 4.35 at y 10.1-10.2 and comes back to x 2.73 by y 12.2. It runs at x 2.73 to y 14.1, bulges to x 3.31 at y 15.2, and is back at x 2.37 by y 16.0. North of that it runs north-east to x 3.81 at y 18.7, along P01-NW.
- **P01-W's face** stands behind the plan line over most of its span: at x 2.2-2.6 where the line is at x 2.73, and well behind the two bulges. In front of the face, P01-W has ledges: lower steps of its rock, 1.8-4.7 m high after this step, that stand in the plan's room. The biggest is under the south bulge (y 8-11).
- **The span:** the plan y over which the bend is full, y 8.3-15.7 (`kit.json` `pieces.P01-ROOF.rim_bent_onto['P01-W'].span_along_m`). It fades out over 3 m past each end: y 5.3-8.3 over P01-SW, and y 15.7-18.7 over P01-NW.
- **The S:** the shape the bend gives the roof's rim, as at steps 6 and 7. The rim turns down on a 1.2 m radius to 80°, turns back on a 1.6 m radius behind the face, and is tucked 0.3 m under the wall top. The underside keeps its length through the S, so the rim's end is pulled in toward the room.
- **The notch:** over P01-W's north end the roof's own west edge is cut in, to x 1.3 at y 15.3, so there the roof runs only a little way past the face line.
- **Folded and turned-over triangles** (`plate01_roof_bend.measure`, recorded in `kit.json` and `roof_bend_record.json`). A roof triangle the bend moved is *turned over* when its normal after points against its normal before (more than 90° apart). It is *folded* when its normal after points against its normal before turned by the S's own turn at the triangle, about the wall's axis: it lies back over its neighbours. The viewer draws the roof single-sided, so a folded triangle would show as a see-through sliver.
- **Clay:** a viewer capture with every lit material plain grey, under one more light that travels with the camera from its upper left (`CLAY=1`). It shows the shape without the colour maps.

## In short

- **P01-W is at true proportions.**
  - Its height-to-width stretch is **1.20** (1.19991), down from 1.68. `kit.json` `scale_xyz` went from [9.525, 8.001, 14.69] to [9.525, 8.001, 10.475].
  - Its top came down from 7.59 m to 5.41 m.
  - Its UVs and images are untouched. Its mesh is the same full-density mesh, drawn 0.7131 times as tall.
- **The roof's rim is bent down onto it**, with steps 6 and 7's S (`plate01_roof_bend.py`), and three new rules this wall needed:
  - **the reach droop.** Where the roof's notched edge runs out of underside before the face's drop (y 15.12-15.67), the roof droops the rest of the way down: at most 0.53 m.
  - **the rim let back out.** Behind P01-W's face, the rim that the S pulled in goes back toward where it ended before the bend. P01-W's top runs 2-2.5 m back from its face to the kit's west edge, and the plain bend left the back of it bare. That plain bend was built and measured first and not kept: the builder's seal read 0.232 of wall faces with no roof over them (0.202 before).
  - **the let-back held inside the wall's back face.** Let back freely, the rim's end came out of P01-W's back face, outside the level: 0.15-0.25 m past it (on a 5 cm grid), 3.7-4.3 m up, along y 10.1-14.2 (0.61 m² of roof in open air behind the wall). That build was not kept. Now a vertex let back that has wall at its height outward stops more than 0.1 m short of where the wall's body ends, and none of the roof stands past the back face: over y 9-15 its westmost point is 0.05-0.15 m inside it (C2d).
  - At P01-W's face the roof comes down 1.62 m (median). In every one of the 148 face columns, the roof's underside reaches at least 0.29 m *below* the wall's top (0.73 m at the median) within 25 cm behind the face.
  - The ceiling 1.5 m or more in from the wall line: its lowest point is 6.24 m before and after (the plan asks for 6 m). Inside the plan outline, the builder's grid has the same 13 floor cells under 6 m before and after (`ceiling_over_floor.json`).
  - 34 roof triangles fold, none in the room and none within 0.6 m of it. No view sees one of them (`folds_seen.json`). No ray through every 2nd pixel of the 144 views meets a roof triangle from behind, before or after (`backfaces_in_view.json`).
- **Wall faces with no roof over them:** 0.202 → **0.200** overall (the same 76 cells, of 376 and 380). Over P01-W: 0.087 → **0.074** (the same 2 cells, of 23 and 27). No cell lost or gained a roof.
- **Upward leak rays:** 297 → **261** overall. Over P01-W: 13 → **2**. From the same 116 points in both kits, 36 upward rays no longer get out (P01-NW 25, P01-W 11), and none gets out only after (`leaks_same_origins.json`).
- **Level leak rays** (the west slot, step 30): 232 → **54**: P01-NW 179 → 30, P01-W 53 → 24.
- **Sky pixels in the 108 walking views:** 249,061 → **152,142** px (in 53 → 48 views), none of them through the sky hole. Over P01-W 38,815 → **11,541**, and over P01-NW 77,338 → **7,693**: the background the walking views see past the west walls' tops fell by 83%. What is left crosses the room's outline at y 15.1-16.9, at the P01-W | P01-NW seam, and goes out through the west slot there (C4; steps 10 and 30).
- **The strata.**
  - The vertical texture stretch on P01-W's wall faces (area-weighted median) went from 1.644 to **1.192**. The source model's own is 0.965.
  - Where the camera sees it (`strata_in_view.json`: a ray through every 4th pixel of the 51 views that look at P01-W), the medians per view went from 1.31-1.83 to **1.01-1.49**: C19 1.67 → **1.22**, C20 1.57 → **1.14**, W13W 1.64 → **1.25**. After, 48 views read 1.01-1.25, W06N 1.31 (on 229 rays) and W18E 1.49 (on 16); U4 no longer sees P01-W's wall faces (C5).
  - P01-W's colour drawn flat at 1 cm a pixel (`elevation_P01-W.jpg`, C5) shows its strata as level bands, drawn 0.71 times as tall as before. The streak measure G_h/G_v went from 1.17 to 0.89.
  - In the close-ups (`closeup_C19.jpg`, `closeup_C20.jpg`: colour and clay, before and after) the face's tall vertical smears are gone: its rock reads as level layers and ledges, with the gold veins along them (C5). Whether that is no longer smeared is the critic's call.
- **Side effects, each carried to the step that owns it:** the bend's fades over P01-NW and P01-SW (steps 10 and 12); the west slot and its 54 level rays (step 30); the leak test's floor rule outside the room (step 32); the roof's west edge from outside, its notch and its turned-over triangles (step 33); the rim measure's gaps at the ledges (step 35); the 200 random views' pinholes (step 37); the roof's texel density, 96 → 95 px/m (step 51); and headroom (step 96). The scorecard's seam figures are made before a wall is brought to true proportions, so they read the same (steps 21 and 25). Two more were found in the evidence: the roof's hard-edge budget, which the bend's new creases moved from the roof's east part, changing its shading there a little (step 10; What else changed), and P01-SW's stretched top, which now stands above the roof's top where the south fade lowered it, seen only from outside (step 12; C4).

## The criteria

| # | Criterion | Measure and file | Before | After | Met |
|---|---|---|---|---|---|
| 1 | P01-W: height-to-width stretch at most 1.2 | s_z/√(s_x·s_y) from `kit.json` `pieces.P01-W.scale_xyz`. The scorecard's `pieces.P01-W.height_to_width_scale` (`scorecard_*.json`) | 1.683 (scorecard 1.68) | **1.19991** (scorecard 1.2) | yes |
| 2 | Wall faces with no roof over them: no worse, over P01-W and overall | `leaks_*.json` `roof_seal.no_roof_over_the_wall` and `roof_seal.by_piece['P01-W']`. The scorecard's `structure.wall_faces_without_roof` | 0.202 of 376 cells; P01-W 0.087 of 23 | **0.200** of 380 cells; P01-W **0.074** of 27 (the same 76 and 2 cells) | yes |
| 3 | Upward leak rays: no worse, over P01-W and overall | `leaks_*.json` `rays_out_by_piece`. The scorecard's `structure.upward_leak_rays`. Same points in both kits: `leaks_same_origins.json` | 297; P01-W 13 | **261**; P01-W **2** | yes |
| 4 | Sky pixels in the walking views: no worse, over P01-W and overall | `sky_144_*.json` `walking_views` (`magenta_px`, `outside_by_piece`) | 249,061 px in 53 of the 108 views; P01-W 38,815 | **152,142** in 48; P01-W **11,541** | yes |
| 5 | Its strata no longer smeared in its close-ups (critic) | `closeup_C19.jpg`, `closeup_C20.jpg` (colour and clay, before and after); `strata_C19.jpg`, `strata_C20.jpg`; `texel_stretch_P01-W.json`; `strata_in_view.json` (per view, the median over its rays); `elevation_P01-W.jpg` (the colour drawn flat) | stretch median 1.644; per view, where the camera sees it, 1.31-1.83 (C19 1.67, C20 1.57) | stretch median **1.192**; per view **1.01-1.49** (C19 **1.22**, C20 **1.14**) | for the critic |

## What this step did

1. **P01-W is rescaled to true proportions.**
   - The code is step 6's, in `plate01_tripo_kit.py`: the walls listed in `KIT_TRUE_WALLS`, now `P01-N,P01-S,P01-W` (its default since `3411216`). The record is in `kit.json` `pieces.P01-W.true_proportions`, copied into `roof_bend_record.json`.
   - For P01-W the builder scales the height by 0.7131 about the floor (z 0) instead of raising it to the roof. Its height scale becomes 1.2 times the geometric mean of its plan scales: 14.69 → 10.475.
   - The mesh is the same full-density mesh (step 3), with the same UVs and images.
   - The export applies the object's scale, so the GLB's positions are the old ones with their height scaled by 0.7131 about the floor. The P01-W node's translation came down with them (its height, −2.281 → −1.626 m). The glTF JSON differs nowhere else.
   - The builder shades every piece on its shape in kit space (step 5), so P01-W's normals were made again for the new shape (`normals_fit.json`).
   - Its top went from 7.59 m to 5.41 m.
2. **The roof's rim is bent down onto it.**
   - The code is `plate01_roof_bend.py`, run by the builder; this step added three rules to it, 5, 6 and 7 (its docstring gives each). The record is in `kit.json` `pieces.P01-ROOF.rim_bent_onto['P01-W']`, copied into `roof_bend_record.json`.
   - **The S** is steps 6 and 7's. Over P01-W's span, y 8.3-15.7, it is full; it fades out over y 5.3-8.3 and y 15.7-18.7.
   - **Step 7's rules over P01-W.**
     - The face line (held near the plan line): P01-W's face stands within 1.25 m of the plan line along the whole span, so no column is held, and none has no face of its own (`face_line.held_in_from_the_plan_wall_line` and `no_face_of_its_own` are empty).
     - Rule 1, the run: the face line runs onto a neighbour's top only at y 17.1-17.25, in the north fade (P01-NW's top, 5.0-5.3 m). That run does not start at the span's end, so the bend stays full over the span alone.
     - Rule 2, the hold: nothing to hold.
     - Rule 3, the fade: the smoothstep, which folds 34 roof triangles against 37 for its square.
     - Rule 4, the skirt: no edge point (the roof's edge reaches the face line everywhere along the span).
   - **Rule 5, the reach droop (new).** Over P01-W's north end the roof's west edge is notched in, to x 1.3 at y 15.3. There the roof runs past the face line, but not far enough for the S: it runs out of underside 0.3-0.5 m short of the face's drop, and the roof would end at or above the wall's top.
     - Over the span, each such edge point carries the drop it still needs and lends it along the wall through a smoothstep that falls to nothing 3 m away. A column droops by the most any edge point lends it.
     - The droop is held across the S, from the hinge outward, so it adds no length to the S's steep run, and it falls to nothing 2 m in front of the hinge, where the ceiling only tilts.
     - 12 edge points, at y 15.12-15.67, needed up to 0.526 m. 4,034 roof vertices droop, by at most 0.526 m (`reach_droop`).
   - **Rule 6, the rim let back out (new).** Behind the face line the S pulls the roof's rim in, because the underside keeps its length through the S: the rim ends up to 1.7 m short of where it ended before. P01-W's top runs 2-2.5 m back from its face to the kit's west edge, so that left the back of the wall's top with no roof over it.
     - So, over P01-W, each roof vertex that the S pulled in and left behind the face line goes back toward its own plan place before the bend, by a smoothstep share of its pull-in. That share grows with how far behind the face line the S put the vertex.
     - Only its distance outward changes. It keeps its place along the wall and its height from the S, and it never passes its own place before the bend. A vertex the S pushed outward stays where the S put it.
     - The share reaches 1 at the span: per column, 1.2 times how far behind the face line the S leaves the rim's end, held to 0.3-0.8 m and smoothed along the wall over 0.5 m.
     - 3,293 roof vertices were let back, 1,601 of them all the way. The largest pull-in was 1.684 m and the largest let-back 1.533 m; the span was 0.3/0.697/0.8 m (min/median/max) (`rim_let_back_out`).
     - The vertices it moves are behind the face line, in the wall's body or over its top, out of sight from the room.
     - P01-N's and P01-S's rims are not let back out: their bends are as at steps 6 and 7.
   - **Rule 7, the let-back held inside the wall's back face (new).** Behind P01-W's face the S leaves the rim inside the wall's body, below its top (3.7-4.3 m up, where the top is at 5.3-5.4 m). Let back freely, its end went on out through the body's back face (the first build, below).
     - So a vertex let back that has wall at its height outward of where the S put it goes back at most to its *room*: 0.1 m short of the far edge of the outermost cell of P01-W's 5 cm height field whose top is at least 0.05 m above the vertex.
     - A let-back that would leave the vertex less than 0.1 m of its room, or go past it, is pressed into the last 0.1 m before it: the vertex goes back by its room less 0.1·e^(t−1) m, t being the room it would have left, in tenths of a metre. So the vertices keep their order outward, and none reaches the back face. A vertex with no wall at its height outward of it is over the wall's top, and is not held.
     - 530 roof vertices were held. 396 of them would have gone past their room; the other 134 would have come within 0.1 m of it (`rim_let_back_out.held_inside_the_back_face`).
     - Against the first build, rule 7 moved 487 of the roof's 47,331 distinct positions, all at y 8.07-14.65 and z 3.71-4.93: from x 0.19-1.19 to x 0.51-1.21, east into the wall by 0.14 m at the median and 0.38 m at most. No other position differs (`rule7_moves.json`, `make/rule7_moves.py`).
     - Two other forms were tried on a scratch copy of the tool (not in the repository) and not kept. A hard stop at the room (each vertex at the least of its let-back and its room) turned 145 roof triangles over, against 83 unheld. A stop shared along the wall (per column, the least share any of its vertices allows, smoothed over 0.5-1.5 m) left 1-6 more of P01-W's back-face cells of the leak test with no roof (C2).
   - **The first build with rule 6, not kept** (`3411216`). Its let-back carried the rim's end out through P01-W's back face. `roof_behind_west_wall_first_build.json` (`make/roof_behind_west_wall.py` on that kit) finds 244 cells of 5 cm (0.61 m²) of roof surface in open air with no wall in their line, at x 0.225-0.425 (the back face is at x 0.43-0.48 there), y 10.1-14.2, z 3.71-4.32, and none before the step. It was out of sight from the room, but it was roof through rock. That build's log is `logs/builder_export_rule6_unheld_not_kept.log`; its evidence run was stopped and none of its figures are used here.
   - **The plain bend, not kept.** The kit was first built with the S and step 7's rules alone. The builder's seal (`roof seal after the true walls`) read 0.232 of wall faces with no roof over them, against 0.202 before; the leak test counts the bare back of P01-W's top as inner wall cells (C2). That build's log is `logs/builder_export_plain_bend_not_kept.log`. Rules 5 and 6 were written for that, then rule 7 for the first build with them (above). The kit as kept was built with all three: the builder's seal reads 0.200, with the gap at the walls 0.0/0.29/2.27 m (p25/p50/p75) and the ceiling over the floor 6.02/6.95 m (p1/p50) (`logs/builder_export.log`).
   - **What moved.** 6,565 of the roof's 52,191 vertices (the builder's mesh). `same_shape.json` counts 5,826 distinct positions moved by more than 0.1 mm, all within x 0.06-5.82 and y 5.28-18.72: the roof's west side only.
   - **At P01-W's face:**
     - The roof comes down 1.31-1.90 m (p5-p95; median 1.62 m).
     - In every one of the 148 face columns, the lowest roof underside from 5 cm in front of the face to 25 cm behind it is below the wall's top. The difference is −1.07/−0.73/−0.47 m at p5/p50/p95, and −0.285 m at its highest (`roof_underside_at_the_face_minus_wall_top_m_p5_p50_p95_max`).
   - **The room height:**
     - The bend begins at most 1.38 m in front of the face (`hinge_in_front_of_face_m_max` 1.377).
     - Over the 10,786 cells 1.5 m or more in from the plan wall line, the ceiling's lowest point is 6.24 m before and after (p1 6.45 both). 1,488 of those cells have no roof over them in both kits: the sky hole and the openings. The plan asks for at least 6 m (`measure.ceiling_1_5_m_or_more_in_from_the_wall_line`).
     - The builder's own "ceiling over the floor" (`kit.json` `seated_on_walls.after_true_walls`, the kit README's table) reads p1 6.20 → **6.02** m. `make/ceiling_over_floor.py` makes it again and splits it at the plan outline (`ceiling_over_floor.json`):

       | Floor cells (0.25 m grid) | Before: cells, ceiling p1/p50 (m) | After | Under 6 m, before → after |
       |---|---|---|---|
       | Inside the plan outline | 4,180; 6.28/6.97 | 4,185; **6.23/6.96** | 13 → **13**, the same cells (x 10.1-13.4, y 3.6-3.9, by P01-S) |
       | Outside it | 710; 4.99/6.87 | 713; 4.99/6.85 | 25 → 31 |
       | All (the builder's figure) | 4,890; 6.20/6.96 | 4,898; 6.02/6.95 | 38 → 44 |

       - The 6 new cells under 6 m are all outside the outline, 0.10-2.58 m behind the plan line: four at x 2.63 (y 13.1-13.9), on P01-W's lowest ledge between the plan line and the face, at 5.70-5.86 m; two at x 0.38, y 17.6-17.9, where the highest surface is P01-NW's rock below the room's floor (−1.16 and −1.03 m), at 5.25 and 5.81 m, in the bend's north fade.
       - Four floor cells outside the outline lost the roof over them (602 → 601 with a roof, of 710 → 713): at x 0.38, y 13.4-14.1, at the foot of P01-W's back face. The rim now stops inside that face (C2, C2d).
       - Inside the outline, 221 floor cells' ceiling moved by more than 1 cm, all down, at x 2.6-5.6, up to 2.58 m in from the line. The lowest is 6.015 m after.
   - **Turned and folded triangles** (the measure's words, above):
     - 12,018 roof triangles moved. 111 of them are turned over, 1 of those in the room (83 and 1 in the first build: rule 7 presses the rim's end into its last 0.1 m inside the wall's body, where the vertices come close together).
     - **34 are folded, none in the room**, and none within 0.6 m of the outline (32 in the first build). `make/folds_seen.py` tests each triangle from the 144 audit views and the plate camera: 7 points on it, each seen when the first surface along the ray from the camera (from the viewer's near plane on) is within 3 mm of it (`folds_seen.json`).
       - No view sees a folded triangle.
       - Of the 111 turned over, 5 are seen, from 10 walking views (W16W-W27W), all from the front: none from behind.
       - The same test on the 27 roof triangles that turn against their neighbours (a fold in the surface, whatever the S's turn; 2 of them folded, 14 turned over): one is seen, and from behind, in 12 views. It is an 11 cm² triangle at (3.45, 10.56, 6.33), and covers at most 11.8 px of a 1280 × 720 frame (U4).
       - The point test takes a point as seen when the first surface along its ray is within 3 mm of it, which a neighbour lying over it also passes. So in each of those 12 views a ray went through every pixel round the triangle (its screen box with 1 px margin: 586 pixels in all). It is the first surface at none of them, and no roof triangle met from behind is the first surface at any. The viewer, which draws the roof single-sided, shows no hole there. `backfaces_in_view.json` agrees: no ray through every 2nd pixel of any view meets a roof triangle from behind, before or after.
     - The underside's edges in the room keep their length within 0.85-1.18× (p1-p99; 1.48× at most).
   - **P01-N's and P01-S's bends are unchanged.** No roof position east of x 5.82 moved (`same_shape.json`), so neither bend's roof moved. The builder's records of them in this kit give steps 6 and 7's figures, with the new `reach_droop` record empty (0 edge points) in both (`roof_bend_record.json`).
3. **Props.** No prop rests on P01-W. No prop moved: every dressing primitive's vertices are where they were (`same_shape.json`, `props_moves.json`).
   - The builder's record of the props it keeps on the rock of true walls lists P01-N's three F2 caps again. Their moves are recomputed on every build; their positions are the same as at steps 6 and 7.
   - `props_contact.json` (step 5's exact measure, on both kits): no prop's gap changed, and none came loose.
4. **The builder's outputs were rebuilt for the new kit:**
   - the collision of P01-W, P01-ROOF and P01-DRESSING, with step 2's method (`plate01_collision.py` with `COL_ONLY`); the other nine were kept and measured again;
   - the walk grid, `watertight.json` and the leak test;
   - the plate camera render;
   - the kit README and sheet (`plate01_kit_report.py`), which now names P01-W's road step.
5. **Tools.**
   - `plate01_roof_bend.py` gained rules 5, 6 and 7 (above). Run on P01-N's and P01-S's bends, it gives steps 6 and 7's roof.
   - `plate01_tripo_kit.py`: `KIT_TRUE_WALLS` defaults to `P01-N,P01-S,P01-W`.
   - `plate01_kit_report.py`: the README's note on the bend names rules 5, 6 and 7.

## Checks

### C1. The stretch (`kit.json`, `scorecard_*.json`, `same_shape.json`)

- **From `kit.json` `scale_xyz`:**
  - Before: 14.69 / √(9.525 × 8.001) = 14.69 / 8.7298 = **1.68274**.
  - After: 10.475 / 8.7298 = **1.19991**.
  - The scorecard reads 1.68 → 1.2.
- **Measured from the GLBs** (`same_shape.json` `pieces.P01-W`):
  - The triangle corners after (kit space, node transforms applied) are the corners before with their height scaled about z 0. The fitted factor is 0.713077; the recorded one is 0.7131.
  - They agree within 0.18 mm, and no plan position moved (`largest_xy_difference_m` 0.0).
  - The highest point went from 7.592 m to 5.413 m.
  - The 95,948 triangles and their file order are kept. The UVs are identical at all 287,844 corners. The three images are byte-identical. The export splits 3 more vertices (60,360 → 60,363), where the new normals differ across a corner.
  - In the glTF JSON, the only part that differs is node P01-W: its translation's height went from −2.2808 m to −1.6264 m (×0.7131). The node has no scale; the export bakes the scale into the positions.
- **The normals changed because the shape did** (`normals_fit.json`):
  - Measured as the viewer draws them (in kit space), the shading normals fit the new triangles about as well as the old ones fitted the old.
  - Angle between each corner's normal and its triangle, p50/p90/p99: 13.47/50.66/92.64° before, 14.51/50.50/93.45° after. Corners over 90°: 1.19% and 1.20%; over 60°: 6.69% and 6.35%.
  - The old normals drawn on the new shape: 14.90/50.37/93.49°, over 90° 1.21%. The recompute fits better at the median and the tail, and a little worse at p90.
  - P01-ROOF: 7.77/33.62/71.38° before, 7.95/33.97/73.69° after.

### C2. Wall faces with no roof over them (`leaks_before.json`, `leaks_after.json`: `roof_seal`)

| Piece | Inner wall cells | No roof over the wall | Roof meets within 0.25 m |
|---|---|---|---|
| **P01-W** | 23 → 27 | **0.087 → 0.074** (2 → 2 cells) | 0.522 → 0.407 |
| P01-N | 30 → 30 | 0.0 → 0.0 | 0.767 → 0.767 |
| P01-NW | 92 → 92 | 0.174 → 0.174 | 0.391 → 0.457 |
| P01-NE | 53 → 53 | 0.472 → 0.472 | 0.434 → 0.434 |
| P01-E | 44 → 44 | 0.386 → 0.386 | 0.114 → 0.114 |
| P01-S | 90 → 90 | 0.1 → 0.1 | 0.267 → 0.267 |
| P01-SW | 43 → 43 | 0.163 → 0.163 | 0.349 → 0.419 |
| P01-SE | 1 → 1 | 0.0 → 0.0 | 0.0 → 0.0 |
| **All** | 376 → 380 | **0.202 → 0.200** (76 → 76 cells) | 0.367 → 0.384 |

- **The cells with no roof over them are the same 76 in both kits.** `make/roof_seal_room.py` makes the seal's grid again from the GLBs, cell by cell (`roof_seal_room.json`, `roof_seal_room.png`). Its counts equal the leak test's for every piece, in both kits. No inner wall cell lost its roof, and none gained one.
- **P01-W's two cells with no roof** are at x 0.625, y 14.875 and 15.125, 2 m behind the plan line, in both kits. They are not at the room's wall: they are cells of P01-W's top beside the foot of its *back* face, which leans out past the kit's west edge to below the room's floor (−0.3 to −1.4 m). The leak test takes any cell under 1.6 m for floor, outside the room as well as in it, so it counts these as inner wall cells. With the floor taken only inside the plan outline, no wall cell has no roof over it, in either kit (0 of 131 → 0 of 132). Within 0.5 m of the outline 4 → 4, and within 1.0 m 8 → 8, all P01-E's and P01-SW's.
- **Where P01-W's count of inner cells rose, and its "meets" share fell.** `make/west_seal_cells.py` lists every one of P01-W's inner cells in both kits, by class: *face top* when its top is within 0.6 m of P01-W's highest top in its row, else *ledge*, a lower step in front of the face (`west_seal_cells.json`):

  | P01-W's inner cells | Before: cells, meet, gap p10/p50/p90 (m) | After |
  |---|---|---|
  | Face top | 12; 10 meet (2 no roof); −0.83/−0.81/−0.38 | 16; 11 meet (2 no roof); **−1.45/−1.19/0.27** |
  | Ledge | 11; 2 meet; 0.13/2.56/3.45 | 11; 0 meet; 0.55/2.13/3.42 |

  - **New inner cells.** Lowering the wall dropped some of its lowest ledges under the floor rule's 1.6 m, so the cells beside them became inner wall cells: 8 are inner cells only after (5 ledges at y 12.1-12.6, 3 face-top cells at x 2.375, y 12.9-14.1). 4 ledges are inner cells only before.
  - **Three cells met before and not after.** Two ledge cells at x 2.375, y 13.1-13.4: their tops were stretched to 6.59-6.65 m, within 0.10-0.13 m of the flat roof. They are now 4.70-4.74 m, 0.65 m below the face's top beside them, and the roof over them is 0.50-0.55 m higher. One face-top cell, at x 2.625, y 14.125: its gap is 0.267 m, 1.7 cm over the limit.
  - **On the face's top, the roof comes down lower than before:** its median gap went from −0.81 to −1.19 m. Of the 16 face-top cells, 11 meet, 2 are the back-face cells above, and 3 have gaps of 0.27-0.51 m: at (2.125, 8.125), at the span's south end, where the bend starts to fade (0.51 m; 0.62 m before, as a ledge under the stretched top); and at (2.375, 12.875) and (2.625, 14.125), on the face's front edge, where the S is still coming down (0.28 and 0.27 m). The bend's own measure, at its face line, finds the underside below the wall's top within 25 cm behind the face in all 148 columns (What this step did, 2).
  - "Meets within 0.25 m" is not in this step's acceptance. It is the same kind of measure as the scorecard's median wall-top gap, which went from 0.37 to **0.29** m (step 35's).
- **Other `roof_seal` figures.**
  - Overall, the gap at the walls (p10/p50/p90) went from −0.83/0.37/2.60 m to −0.99/0.29/2.60 m.
  - The floor without roof went from 24.6 to 24.9 m². The 4 more cells are at x 0.375, y 13.4-14.1, 2.35 m outside the room outline, where the highest surface is the foot of P01-W's back face (−0.73 to −0.97 m, below the room's floor). The flat roof covered them before; the bent rim now stops inside the back face (rule 7), so they have none. No other floor cell gained or lost its roof (`roof_seal_room.json` `floor_cells_without_roof_that_changed`).
  - The sky hole is 17.3 m² before and after.
  - The underside's slope, fitted over the inner wall cells, went from −0.024 to +0.023 m per m eastward (−0.034 northward in both): with the rim down over P01-W, the underside at the walls is now lowest on the west. Its tilt is 2.4° in both (`underside_slope_m_per_m_east_north`, `underside_tilt_at_the_walls_deg`).
- **Maps:** `roof_seal_map_before.png` and `roof_seal_map_after.png`, as the leak tool draws them, and `roof_seal_room.png` (the west side, after, with the room outline).

#### C2b. The rim measure's "gap under the roof", and the dense seal test

**What the rim measure does** (`plate01_kit_leaks.py`, the `rim` block).
- Every 0.25 m along the plan wall line, it takes the highest wall top within −0.6 to +0.8 m of the line, and the roof's underside on the line and 0.5 m inside it, whichever is lower.
- It counts a gap where that underside is more than 0.15 m above the wall top.

**Why it reads 9.75 m along P01-W after (5.25 m before).** It has 40 samples along P01-W in both kits (`leaks_*.json` `rim.samples`); 21 read a gap before, and 39 after:
- **Before: 21 samples (5.25 m), at y 7.98-11.0 (17) and y 14.95-15.44 (4).** There the plan line runs in front of P01-W's face, round the two bulges (to x 4.35 at y 10.2, and to x 3.31 at y 15.2), and the highest top within 0.6 m of it is one of P01-W's ledges: 2.54-6.10 m before, 1.81-4.35 m after. The roof over the line there is the room's ceiling, 6.26-7.06 m before and 6.12-7.00 m after. These 21 samples read a gap in both kits. Behind those ledges the wall goes up to its face's top, 5.36-5.41 m after (7.51-7.59 m before), and the roof comes down onto that top in every column of the dense seal test from y 8.1 to 15.65 (below).
- **After, 18 more: 15 at y 11.16-14.75, and 3 at y 15.58-15.89.**
  - **At y 11.16-14.75 the line is at x 2.73-3.19,** and the highest top within 0.6 m of it is the face's top, 5.02-5.40 m. The roof's underside on the line, or 0.5 m inside it, is 5.48-6.01 m: gaps of 0.14-0.97 m (15 of the 16 samples over 0.15 m). Before, the stretched wall's top (7.04-7.58 m) stood above the flat roof's underside there (6.32-6.78 m), so none of them had a gap. The measure samples the roof on the plan line and 0.5 m in front of it. The roof meets the wall 0.12-0.45 m behind the line, at x 2.28-2.86, where the face's top is (x 2.14-2.76), and comes down 1.32-1.59 m below that top: between the line and the face the S is still coming down (the dense seal test, below).
  - **At y 15.58-15.89,** where the reach droop and the north fade meet, the top is P01-W's (4.82-5.07 m) and the roof on the line 5.65-6.16 m. Before, the stretched top (6.76-7.10 m) met it. P01-W's top above 3 m ends at y 15.73. Here the plan line runs 0.84-0.91 m in front of the face's top, past the 0.6 m the measure looks behind the line, so it takes a point on the face's slope (4.82-5.07 m) for the wall's top; the face's top is 5.36 m. The dense seal test finds the roof down 0.52-0.54 m below that top at y 15.6 and 15.65. North of y 15.7 is the seam slot (below).
- **The other pieces** (the 306 samples round the whole outline; 248 are identical in both kits):
  - **P01-SW reads 14.0 → 13.75 m**, one sample fewer: at (2.75, 7.49) the roof's underside came down 0.13 m (6.94 → 6.81 m), to within 0.15 m of P01-SW's top there (6.79 m). Its other 6 samples that changed, at y 6.24-7.74, have the roof 0.02-0.15 m lower and read as before. This is the bend's south fade over P01-SW (step 12).
  - **P01-NW reads 4.25 m in both.** Its 9 samples at y 16.1-17.85 have the roof 0.12-1.15 m lower, most at the south end (the north fade, 6.78 → 5.63 m at y 16.1). All 9 read a gap in both kits: P01-NW's top there is 3.71-5.93 m.
  - The 2 floor samples at y 18.06-18.26 have the roof 0.03-0.07 m lower.
  - Summed over the pieces, the measure reads 55.25 → 59.5 m (`rim.by_piece` `gap_under_roof_m`).

**The question it stands for is answered directly by `make/west_rim_seal.py`** (`west_rim_seal.json`). Can anything get out between P01-W's top and the roof?

It has two parts (`make/west_rim_seal.py`; its docstring gives each in full).

- **Ray fans.** For every 0.05 m of plan y from 5.3 to 18.7 m, rays go west in the vertical plane, at every 0.25° from −10° to +85°. That covers the south fade over P01-SW, P01-W's span and the north fade over P01-NW. The rays start from up to 12 origins in the room in front of the wall: 0.75-5.25 m from the plan line, at z 1.6, 3.0 and 4.5 m. An origin is used only where it stands in open air. Each column is counted once, in the span when it is in it (its two ends included), else in the fade that holds it.

  | | Before | After |
  |---|---|---|
  | Origins used (skipped: not in open air) | 3,190 (38) | 3,183 (45) |
  | Rays cast | 1,215,390 | 1,212,723 |
  | Rays out | 32,386 | **6,865** |
  | of them in the span, y 8.3-15.7 (149 columns) | 1,441, all at y 15.7 | **701, all at y 15.7** |
  | in the south fade, y 5.3-8.25 (60 columns) | 0 | **0** |
  | in the north fade, y 15.75-18.7 (60 columns) | 30,945, at y 15.75-17.75 | **6,164**, at y 15.75-16.65 |

  - **Over the span, y 8.3-15.65, no ray gets out, before or after.**
  - **Every ray out is at y 15.7 or north of it**: over P01-W's north end, whose top falls there (to 4.16 m at y 15.7, 5.84 m before), and on over P01-NW. This is the west slot at the P01-W | P01-NW seam, under the roof's notched edge: the same opening as the level rays (C3) and the west background (C4). Steps 10 and 30 own it. The bend's north fade cut the rays out there by 79%, and they now end at y 16.65 (17.75 before).
  - **The skipped origins**, 38 → 45:
    - 33 are the same in both kits: at x 9.40-9.60, y 10.0-10.5, at all three heights, 5.25 m in front of the south bulge. No surface stands over them: they are under the edge of the roof's sky hole.
    - 12 are skipped only after (y 11.4-11.95) and 5 only before (y 12.0-12.2), all at z 1.6, 0.75 m in front of the line. The ledges at the face's foot came down with the wall. At y 11.6 a ledge that stood at 1.99-2.71 m, over the origin, now spans 1.42-1.93 m, around it. At y 12.1 a ledge's top came down from 1.81 to 1.29 m, under it.
- **The roof over the wall's top, column by column.** The test steps every 0.05 m of y along P01-W's top above 3 m (156 columns, y 7.95-15.7), and every 0.02 m of x from 10 m down to 0. At each point it finds the wall's top and the lowest roof surface above 0.5 m.

  | | Before | After |
  |---|---|---|
  | Columns where the roof reaches the wall's top | 152 of 156 | **152 of 156** |
  | Over them: overlap min/p50/max (m) | 0.81/0.86/0.92 | 0.46/**1.40**/1.61 |
  | the wall's top (m) | 7.51-7.59 | 5.36-5.41 |
  | where the roof first reaches it, in front of the face's top (toward the room), min/p50/max (m) | 0.00/0.25/0.66 | −0.10/0.08/0.40 |
  | the same, behind the plan line, min/p50/max (m) | −0.11/0.39/1.66 | 0.12/0.45/1.69 |

  - **The 4 columns where it does not, in both kits:** y 7.95-8.05, south of the span, where P01-W's top falls away (1.72-4.57 m after, 2.41-6.41 m before) under the bend's south fade over P01-SW (step 12); and y 15.7, P01-W's last column, where its top falls to 4.16 m and the roof stays 2.13 m above it (5.84 m and 2.96 m before): the seam slot above.
  - **Over the span the roof meets the wall where its face's top is:** from 0.1 m behind it to 0.4 m in front, and 0.12 m or more behind the plan line. Before, the flat roof met the stretched wall up to 0.66 m in front of its face's top, and in places 0.11 m in front of the line.
  - **The lowest overlaps after are at y 15.1-15.65** (0.46-0.67 m), under the notch, where the reach droop brings the rim down. Over the rest of the span, y 8.1-15.05, the roof goes 0.75-1.61 m below the wall's top.

#### C2c. The back of P01-W's top (`wall_top_cover.json`, `roof_reach.json`, `roof_reach.png`, `sections.png`)

Rule 6 is about the part of P01-W's top that no one in the room sees: from its face back 2-2.5 m to the kit's west edge. `make/wall_top_cover.py` takes every cell of P01-W's top above 3 m (0.25 m grid) and finds the roof over it:

| P01-W's top cells above 3 m | Cells | Roof above the top | Roof only below the top (the rim inside the wall's body) | No roof surface |
|---|---|---|---|---|
| Before, all | 303 | 235 | 57 | 11 |
| After, all | 250 | 136 | 99 | **15** |
| After, x 2 and over (the face's top) | 112 (128 before) | **112** (128) | 0 | 0 |
| After, x 1-2 | 92 (123) | 24 (102) | 61 (18) | 7 (3) |
| After, x under 1 (the back edge) | 46 (52) | 0 (5) | 38 (39) | 8 (8) |

- **Over the face's top, x 2 and over, the roof is over every cell**, before and after.
- Behind it, the S brings the rim down into the wall's body, so more cells have the roof only below their top. Those cells are covered by the wall's own rock; seen from above, the roof's rim stops inside it.
- **The 15 cells with no roof surface** are at x 0.6-1.4, y 14.9-15.6, under the roof's notch (11 before, the same place). They are 1.18-2.08 m behind the plan line, outside the room.
- **The roof's plan reach** (`make/roof_reach.py`, a 5 cm raster of the roof seen from above over x −3 to 6, y 5 to 20): no cell is roofed only after; 1,194 cells (2.99 m²) are roofed only before (orange in `roof_reach.png`: a strip along the roof's west edge at y 7.5-14.5, and the notch's south edge at y 14.8-15.6). The roof's westmost edge moved in at y 7-15, by 0.15-0.5 m (the most at y 8-9, from x 0.33 to 0.83; at y 9-15 it now ends at x 0.53-0.58, inside P01-W's back face: C2d), and at y 16-17 by 0.05 m. All of it is behind P01-W's face.
- **Sections** across the west wall (`sections.png`, `make/sections.py`), at y 8, 9, 10, 11, 12, 13, 14, 15, 15.5, 16.25, 17 and 18 m: the kit before in grey, after in colour.
  - **y 10-14, the span.** The roof's underside turns down on the S in front of P01-W's face and comes down past the wall's top. Behind the face the rim runs back west inside the wall's body, about 4 m up, and ends just inside the back face (C2d).
  - **y 8-9, the south fade.** The bend is partial; the rim comes down over P01-SW, and its end lies inside P01-SW's rock.
  - **y 15-15.5, the notch and the reach droop.** The roof's notched edge comes down to about 5 m, 1-2 m behind the face. Behind it the back of the wall's top has no roof over it (C2c's 15 cells).
  - **y 16.25-18, the north fade, over P01-NW.** The roof comes down toward P01-NW's top. At y 16.25 a gap stays between them: the west slot (C3; `west_slot.json` reads it as open by 0.42-0.71 m in the rows at y 16.125 and 16.375).
  - In every panel the underside at the 1.5 m line is above 6 m (the ceiling measure above).

#### C2d. No roof through P01-W's back face (`roof_behind_west_wall.json`, rule 7)

`make/roof_behind_west_wall.py` follows the roof's surface behind P01-W's face. On a 5 cm grid over x −0.5 to 3.0 and y 7.5 to 16.5, every crossing of a roof triangle with a cell's vertical line, west of x 2.0 (behind the face's top all along the span) and below 6 m, is tested against P01-W, P01-SW and P01-NW, each on its own (the pieces overlap): it is in rock when an odd number of that piece's crossings in the line lie above it. A crossing in rock in none of them is in open air: either with no wall in its line at all (past the wall's back face, or where no piece stands), or with wall rock above it (under an overhang).

| Roof surface in open air behind the face, below 6 m | Cells (5 cm) | Where |
|---|---|---|
| Before | 0 | (the roof was a level lid over the wall's top, 6.6-7.7 m up) |
| The first build (rule 6 unheld, `3411216`; `roof_behind_west_wall_first_build.json`) | 244 with no wall in their line, 21 under rock | x 0.225-0.425, y 10.1-14.2, z 3.71-4.32: out through the back face |
| After (rule 7) | **0** with no wall in their line; 8 under rock (0.02 m²), the same 8 as in the first build | None past the back face. The 8 under rock: x 1.33-1.98 at y 8.1-8.2, 9.9 and 15.7, z 4.76-5.92 |

- **Where the rim's end stops** (`westmost_by_1_m_band_of_y`: per 1 m band of y, the roof's westmost crossing, and P01-W's westmost crossing at that height):

  | y (m) | Before: roof's westmost x (its height) | First build | After | P01-W's westmost x at that height, after |
  |---|---|---|---|---|
  | 9-10 | 0.325 (6.6 m) | 0.425 (3.9 m) | **0.575** (3.9-4.2 m) | 0.425 |
  | 10-11 | 0.275 (6.6 m) | 0.275 (3.7 m) | **0.525** (3.8-4.0 m) | 0.425 |
  | 11-12 | 0.275 (6.6-6.7 m) | 0.275 (3.8-3.9 m) | **0.525** (3.8-3.9 m) | 0.475 |
  | 12-13 | 0.225 (6.7 m) | 0.275 (4.0 m) | **0.575** (3.9-4.2 m) | 0.475 |
  | 13-14 | 0.225 (6.7-6.9 m) | 0.225 (3.9-4.1 m) | **0.575** (3.9-4.2 m) | 0.475 |
  | 14-15 | 0.225 (6.8 m) | 0.225 (3.8 m) | **0.575** (3.8-4.1 m) | 0.475 |

  - Before the step the roof was a level lid 6.6-6.9 m up, over the wall's top and past its back edge. In the first build the rim's end, 3.7-4.1 m up, came out 0.15-0.25 m past the back face at y 10-15. After, it stops 0.05-0.15 m inside it (the grid is 5 cm). At y 8-9 and 15-16 the westmost crossing is at x 0.825 and 1.075, in both builds.
- **The 8 cells under rock** are at the same places in the first build, 1.3-2.0 m behind the face line: parts of the S's steep run that pass through hollows with rock above them. Rule 7 moved no position east of x 1.21 (`rule7_moves.json`), so it did not make them.
- **Over the wall's top** behind the face, 913 cells (2.28 m²) of roof surface lie above every wall crossing in their line, at 4.39-6.80 m: the rim over the top of the wall's back part (975 cells, down to 3.77 m, in the first build).

### C3. Upward leak rays (`leaks_*.json`, `leaks_same_origins.json`)

**Totals.**
- Upward rays out: **297 → 261** (scorecard `upward_leak_rays` 297 → 261).
- By piece:

  | Piece | Upward rays out, before → after | Level rays out, before → after |
  |---|---|---|
  | P01-E | 86 → 86 | 0 → 0 |
  | P01-ROOF | 73 → 73 | 0 → 0 |
  | P01-FLOOR | 57 → 57 | 0 → 0 |
  | P01-NW | 26 → **1** | 179 → **30** |
  | P01-NE | 19 → 19 | 0 → 0 |
  | P01-SE | 19 → 19 | 0 → 0 |
  | **P01-W** | **13 → 2** | 53 → **24** |
  | P01-SW | 4 → 4 | 0 → 0 |
  | P01-S, P01-N | none (0) → none (0) | 0 → 0 |

**The same points in both kits** (`leaks_same_origins.json`, `make/leaks_same_origins.py`).

- **The points.** Both kits have the same 116 walkable points; no point was added or lost. From them, the rays give each kit's own leak test figures: 297 upward out and 232 level in the kit before, **261** and **54** in the kit after.
- **The changed upward rays.** 36 upward rays from the same points no longer get out, and none gets out only after. They are the falls in the table: P01-NW 25 and P01-W 11. They crossed the room's outline at x 2.35-3.21, y 14.99-17.52: at the P01-W | P01-NW seam and over P01-NW's south end, under the roof's notched edge, where the reach droop and the north fade lowered the roof.
- The ground under the points moved by at most 0.17 m, at (3.0, 13.5), on P01-W's lowest ledge by the plan line (0.58 → 0.42 m). No point's ground crossed the test's 0.7 m.

**Level rays** (not in this step's acceptance; the plan's "slot at 4.5-5 m", step 30): **232 → 54**, all still through the west slot (P01-NW 30, P01-W 24). From the same points, 180 level rays no longer get out, and 2 get out only after.
- Both start 4.53 m up: from (4.5, 16.5) at 192°, crossing the outline at (2.35, 16.04), and from (18.0, 10.5) at 162°, crossing it at (3.21, 15.31).
- Both graze P01-W's north end. In the kit before they hit it 4.53 m up, at (0.55, 15.66) and (2.1-2.3, 15.6-15.66). Rays 0.05-0.1° further from it get out in both kits (a bundle of ±0.2° and ±2 cm around each ray, cast in both kits by numpy).
- So these two are rays at the slot's south edge, P01-W's north end, which came down with the wall: the slot is narrower, and its edge moved.

**Maps:** `leaks_over_map_before.png` and `leaks_over_map_after.png`.

### C4. Sky pixels in the walking views (`sky_144_before.json`, `sky_144_after.json`; captures `masks_144_*.npz`)

**The 108 walking views.**
- 53 of them have background before, and **48** after. W02N, W06W, W10N, W10W and W14W have none left; no view that had none gained any.
- Background pixels: **249,061 → 152,142**. None hit a surface and none are sky through the hole, in either kit: all are outside the sky hole.

| Background outside the sky hole, by piece | Before (px) | After (px) |
|---|---|---|
| P01-NW | 77,338 (18 views) | **7,693** (11 views) |
| P01-E | 59,708 | 59,708 |
| P01-FLOOR | 55,410 | 55,410 |
| **P01-W** | **38,815** (18 views) | **11,541** (11 views) |
| P01-SE | 17,703 | 17,703 |
| P01-NE | 87 | 87 |
| P01-N, P01-ROOF, P01-S, P01-SW | 0 | 0 |

- **Where the west walls' background goes** (`west_background_before.json`, `west_background_after.json`, `make/west_background.py`). The walking views' pixels given to P01-W and P01-NW are followed on west, behind the plan line, along the same rays:
  - Before, P01-W's 38,815 crossed the room's outline at x 2.38-3.31, y 14.85-15.98, 2.84-6.34 m up, and P01-NW's 77,338 at x 2.37-3.31, y 15.98-17.8, 3.29-6.35 m up: over the walls' tops, under the roof. At x 1.4 every one of them is still under the roof's underside. By x 1.0, 20,402 have no roof over them (15,011 and 5,391), by x 0.6 49,366, and at x 0, the kit's west edge, all of them (y 15.42-18.86).
  - After, P01-W's 11,541 cross at x 2.38-3.31, y 15.11-15.98, 2.77-4.55 m up, and P01-NW's 7,693 at x 2.37-2.78, y 15.98-16.92, 3.29-4.52 m up. At x 1.4 all of them are under the roof (y 15.66-16.69, 3.1-4.78 m up). By x 1.0, 10,969 are out from under it (8,825 and 2,144), by x 0.6 19,016, and at x 0 all of them (y 15.42-17.12, 3.29-5.38 m up).
  - So the background past the west walls is empty space seen out past the roof's west edge, through the gap between the walls' tops and the roof: the west slot (C3). The bend took it from 116,153 to 19,234 pixels (−83%). What is left goes out at the P01-W | P01-NW seam, under the roof's notch and over P01-NW's top (steps 10 and 30).

**The other 36 views** (close-ups, props, up views): 393,569 → 393,576 px. Sky through the hole 272,833 → 272,840: U1, which looks up through the hole, has 7 more (151,091 → 151,098). Outside the hole 120,717 → 120,717, by piece the same in both kits (P01-SE 76,488, P01-FLOOR 21,981, P01-E 16,089, P01-NE 5,939, P01-ROOF 220). 7 of these views have background, in both kits.

**Pixel by pixel** (`masks_144_before.npz` against `masks_144_after.npz`, packed by `plate01_pinhole_trace.py --pack`):
- 122 of the 144 views have the same mask before and after.
- 97,548 background pixels are gone, in 21 views: W20W 14,861, W25W 10,758, W15W 10,455, W21W 8,471, W26W 7,009, W22W 5,395, W16W 4,785, W11W 4,753, W19W 4,527, W10W 4,328, and fewer in W12W, W23W, W17W, W27W, W06N, W06W, W10N, W14W, W24W, W02N and W05N.
- **636 pixels are new**, in 14 views: W19W 270, W20W 101, W21W 53, W12W 35, W22W 34, W24W 34, W16W 26, W23W 21, W15W 15, W17W 14, W25W 11, W26W 9, U1 7 and W11W 6. Each of these views loses more background than it gains, except U1, whose 7 are the sky through the hole above.

**The 636 new pixels, traced** (`new_sky_traced.json`, `make/new_sky_traced.py`). Each new pixel's ray, through the pixel's centre, is cast into both kits.
- **In the kit before,** 470 hit P01-W, 4.2-16.8 m from the camera, at x 0.49-2.55, y 15.47-15.71, 2.87-4.57 m up: its north end, whose top came down with the wall.
- The other 166 hit nothing through the centre, but each pixel was partly covered all the same: 16 more rays inside each pixel (a 4 × 4 grid) find a surface on 1-8 of them, P01-W for 159 and, for U1's 7, the roof's edge round the sky hole. The viewer draws with multisampling (`antialias: true`), so a surface over part of a pixel tints it, and the magenta test does not take it.
- **In the kit after,** none of the 636 rays hits anything. By `sky_by_piece.py`'s rule they leave the room:
  - over P01-W, 575: at x 2.67-3.31, y 15.11-15.71, 2.77-4.39 m up (W19W 270, W20W 101, W21W 53, W12W 35, W22W 34, W16W 26, W23W 21, W15W 15, W17W 14, W11W 6);
  - over P01-NW, 54: at x 2.39-2.66, y 16.11-16.68, 3.36-3.80 m up (W24W 34, W25W 11, W26W 9);
  - through the sky hole, U1's 7 (given to P01-ROOF).
- **In the kit before with P01-W taken out,** all 636 hit nothing: each looks through a gap that was already open, which P01-W's north end covered from that camera. Its top came down, and the gap behind it, the west slot at the P01-W | P01-NW seam, shows past it.
- **U1's 7** (`u1_rim_px.json`, `make/u1_rim_px.py`) lie on the edge of the sky hole's rim, at x 898-900, y 215-222 and x 830-832, y 330-332. The roof's edge covers part of each: 2-7 of the 16 rays inside it meet the roof in the kit before, and the rim did not move.
  - Their colours are blends of the magenta and the rock: (213-215, 12-14, 199-200) before and (215, 15, 201) after, against the magenta test's R > 200, G < 70, B > 200.
  - The rock beside them (the mean of their neighbours that are magenta in neither capture) reads 1.7-8.0 levels brighter in each channel after, so the blend's blue crossed 200.
  - No roof position east of x 5.82 moved (`same_shape.json`). The rim's shading did change (the roof's shading away from the bend, What else changed).
  - U1's kit-only frame differs by at most 11 levels anywhere (11 pixels over 8, none over 24). Its background went from 151,094 to 151,101 pixels, of which 151,091 → 151,098 are sky through the hole (`sky_144_*.json`).

**The gap trace** (`trace_144_before.json`, `trace_144_after.json`; step 4's `plate01_pinhole_trace.py --all-pixels --check 400 --kit-only`). `trace_144_before.json` is step 7's `trace_144_after.json`, byte-identical: the same kit and masks.
- Background pixels in the 144 views: 642,630 → **545,718** (in 60 → 55 views). None passes through a piece, in either kit. 19 are at a surface's edge in both. The rest pass between pieces, 272,833 → 272,840 of them through the sky hole.
- Pinholes (background blobs under 30 px): 9 → **9** (44 → 49 px), all between pieces in both kits.
  - W10W's is gone: 1 px at (1145, 142), where the ray passed P01-W by 3.9 mm at 9.54 m and P01-NW by 5.3 mm at 12.45 m.
  - W11W has a new one: 6 px at (988, 195), where the ray passes P01-W by 19.7 mm at 12.16 m, P01-NW by 22.7 mm at 14.29 m and the roof by 42.9 mm at 14.46 m: at the P01-W | P01-NW seam, under the roof's notch.
  - The other 8 are the same in both kits.
- The camera check (400 pixels a view that the capture shows covered; each ray should hit a surface): 57,597 of 57,600 hit one in both kits, and 57,589 → 57,590 lie inside a surface rather than on its edge. W21W's miss (0.07 px from P01-W's edge) is gone, and U1 has a new one at (470, 213), 0.24 px from the roof's edge.
- The sky hole, by the trace's own measure (the roof sliced every 2 cm): 17.606 m² in both kits, its lid at 7.58 m.

**The roof from outside** (`aerial_west_edge.jpg`, `aerial_west_edge.json`; `sw_top_over_roof.json`, `make/sw_top_over_roof.py`). V_aerial is the one preset that sees the roof from outside: from high above the room's south-west, looking north-east down at it.
- Its colour frame is dark there: 344 pixels changed by more than 24 levels, in the box x 188-437, y 298-694 (outlined in magenta on the sheet).
- In the clay after, a block stands above the roof's top along its west edge. It is P01-SW's top, which this step did not move. On the tool's 0.1 m grid (x −0.45 to 2.95, y 5.05 to 9.95), P01-SW's top stands above the roof's top in 628 cells, at x 0.45-2.15, y 5.05-9.85, by up to 3.44 m (before: 334 cells, up to 0.92 m). In those cells the bend brought the roof's top down from 6.60-7.64 m to 3.98-7.47 m (its south fade over y 5.3-8.3, and the span's south end north of it), and P01-SW's top is 6.56-7.56 m, as before. Before, the stretched wall already reached up through the roof's thin west margin.
- All of it is behind the plan line, outside the room: every cell of that box is 0.59 m or more outside the plan outline (`plate01_map_pieces.O`). (P01-W's own top stands above the roof's top in 102 cells of the grid, at x 0.55-1.75, y 8.15-9.95, where the grid ends: the rim inside its body behind the face, C2c.)
- Carried to step 12, which brings P01-SW down to true proportions (Side effects, 2).

### C5. The strata (`texel_stretch_P01-W.json`, `strata_in_view.json`, the close-ups)

**On the mesh** (`make/texel_stretch.py`). Vertical texture stretch on P01-W's wall faces, area-weighted p25/p50/p75:

| Mesh | Wall faces | Wall area (m²) | p25 | p50 | p75 |
|---|---|---|---|---|---|
| Before | 59,510 | 237.3 | 1.407 | 1.644 | 1.832 |
| After | 53,086 | 158.5 | 1.029 | **1.192** | 1.318 |
| Source model (`tripo_in` GLB) | 49,200 | (1.70 at its own size) | 0.872 | 0.965 | 1.065 |

- The kit's median over the source's went from 1.704 to 1.235.
- Fewer faces count as wall faces after (normal within 30° of level): squashing the height turns some steep faces flatter than that.

**Where the camera sees it** (`make/strata_in_view.py`, `strata_in_view.json`).
- One ray goes through every 4th pixel of each view, the viewer's camera at 1280 × 720 (57,600 rays). Each ray that first hits a wall face of P01-W takes that triangle's stretch.
- It was run on the 51 views that look at P01-W (`west_views.json`: at least 1% of a view's rays see P01-W first, in either kit).

| View | Rays on its wall faces | Stretch p50 | Share over 1.4 | P01-W share of the frame |
|---|---|---|---|---|
| C19 | 51,609 → 37,736 | 1.67 → **1.22** | 0.81 → 0.23 | 100% → 100% |
| W13W | 42,857 → 36,055 | 1.64 → **1.25** | 0.93 → 0.26 | 100% → 100% |
| W18W | 28,600 → 24,293 | 1.83 → **1.11** | 0.93 → 0.11 | 58% → 58% |
| W14W | 30,000 → 23,946 | 1.65 → **1.22** | 0.77 → 0.25 | 78% → 77% |
| C18 | 28,110 → 22,365 | 1.56 → **1.18** | 0.71 → 0.19 | 71% → 70% |
| W19W | 21,430 → 18,366 | 1.66 → **1.22** | 0.80 → 0.23 | 48% → 47% |
| W09W | 23,275 → 18,266 | 1.60 → **1.20** | 0.74 → 0.24 | 61% → 60% |
| C20 | 19,836 → 16,938 | 1.57 → **1.14** | 0.69 → 0.17 | 43% → 41% |
| W13S | 30,151 → 16,602 | 1.60 → **1.20** | 0.84 → 0.15 | 57% → 58% |
| W18S | 23,100 → 16,423 | 1.76 → **1.18** | 0.84 → 0.22 | 58% → 55% |
| W13N | 18,257 → 15,314 | 1.61 → **1.21** | 0.71 → 0.24 | 43% → 40% |
| W03N | 16,168 → 14,831 | 1.46 → **1.10** | 0.58 → 0.14 | 41% → 39% |
| W20W | 14,366 → 10,519 | 1.64 → **1.20** | 0.77 → 0.21 | 37% → 30% |
| W15W | 13,663 → 10,448 | 1.65 → **1.20** | 0.77 → 0.22 | 38% → 32% |
| W10W | 14,125 → 10,328 | 1.64 → **1.20** | 0.76 → 0.21 | 39% → 32% |
| C17 | 10,699 → 9,671 | 1.50 → **1.12** | 0.66 → 0.12 | 22% → 23% |
| W24S | 11,469 → 9,539 | 1.65 → **1.22** | 0.78 → 0.23 | 27% → 25% |
| W25W | 11,260 → 8,591 | 1.64 → **1.19** | 0.77 → 0.20 | 23% → 20% |
| W04W | 10,977 → 8,496 | 1.52 → **1.15** | 0.66 → 0.16 | 28% → 28% |
| W05W | 11,301 → 8,449 | 1.60 → **1.18** | 0.73 → 0.20 | 29% → 24% |
| W09N | 9,321 → 8,058 | 1.65 → **1.21** | 0.77 → 0.26 | 24% → 22% |
| W24W | 8,558 → 7,617 | 1.58 → **1.20** | 0.74 → 0.22 | 18% → 17% |
| W19S | 10,258 → 7,505 | 1.62 → **1.20** | 0.74 → 0.22 | 29% → 26% |
| W04N | 9,748 → 7,407 | 1.56 → **1.17** | 0.66 → 0.23 | 29% → 27% |
| W26W | 8,639 → 5,245 | 1.62 → **1.19** | 0.76 → 0.20 | 20% → 14% |
| P_R1 | 7,555 → 5,220 | 1.64 → **1.20** | 0.77 → 0.23 | 20% → 17% |
| W21W | 8,274 → 5,064 | 1.63 → **1.19** | 0.76 → 0.21 | 20% → 14% |
| W06W | 8,193 → 5,015 | 1.62 → **1.19** | 0.75 → 0.21 | 20% → 14% |
| W11W | 8,146 → 4,959 | 1.63 → **1.20** | 0.76 → 0.21 | 20% → 14% |
| W02W | 7,126 → 4,339 | 1.59 → **1.18** | 0.73 → 0.19 | 17% → 12% |
| W05N | 5,622 → 4,134 | 1.68 → **1.21** | 0.79 → 0.24 | 13% → 11% |
| W25S | 5,493 → 3,822 | 1.60 → **1.18** | 0.75 → 0.18 | 14% → 12% |
| W01N | 4,237 → 3,414 | 1.50 → **1.11** | 0.62 → 0.11 | 10% → 9% |
| P_doll_husk_H2 | 4,151 → 3,369 | 1.62 → **1.21** | 0.74 → 0.24 | 11% → 10% |
| W22W | 4,834 → 2,960 | 1.62 → **1.19** | 0.76 → 0.20 | 11% → 8% |
| W12W | 4,771 → 2,953 | 1.63 → **1.19** | 0.76 → 0.21 | 11% → 8% |
| W16W | 4,497 → 2,655 | 1.63 → **1.20** | 0.76 → 0.21 | 10% → 7% |
| W02N | 3,581 → 2,345 | 1.64 → **1.20** | 0.77 → 0.24 | 8% → 6% |
| W27W | 3,231 → 2,004 | 1.62 → **1.20** | 0.76 → 0.21 | 7% → 5% |
| W23W | 3,122 → 1,965 | 1.64 → **1.20** | 0.77 → 0.22 | 7% → 5% |
| W17W | 2,884 → 1,767 | 1.64 → **1.20** | 0.77 → 0.21 | 7% → 5% |
| W14S | 2,040 → 1,618 | 1.63 → **1.21** | 0.75 → 0.21 | 10% → 9% |
| W03W | 614 → 1,264 | 1.30 → **1.01** | 0.42 → 0.25 | 2% → 3% |
| W20S | 1,807 → 1,176 | 1.58 → **1.17** | 0.72 → 0.18 | 8% → 6% |
| W26S | 1,347 → 778 | 1.58 → **1.17** | 0.77 → 0.18 | 4% → 3% |
| C13 | 733 → 330 | 1.59 → **1.19** | 0.73 → 0.15 | 1% → 1% |
| W06N | 373 → 229 | 1.74 → **1.31** | 0.81 → 0.37 | 1% → 1% |
| W10N | 334 → 161 | 1.57 → **1.24** | 0.68 → 0.21 | 2% → 1% |
| W13E | 76 → 24 | 1.54 → **1.14** | 0.67 → 0.25 | 4% → 2% |
| W18E | 34 → 16 | 1.69 → **1.49** | 0.88 → 0.50 | 1% → 1% |
| U4 | 2,080 → 0 | 1.63 → **–** | 0.82 → – | 4% → 0% |

- Every view's median came down. U4, which looks up, saw P01-W's wall faces on 2,080 rays before and on none after: the roof's bent rim now covers the wall's top there (P01-W 4.1% → 0% of its rays, the roof 93.4% → 97.5%).
- W18E's 1.49 is over 16 rays (34 before), and W06N's 1.31 over 229.
- P_R1's camera stands 8 mm from the prop R1, inside the viewer's near plane, which clips the prop. The rays start at the near plane (How to check), so they see the wall behind it.
- The stretch sheets (`strata_C19.jpg`, `strata_C20.jpg`) go from mostly yellow and red (1.4 and over) before to mostly green and blue after.

**The close-ups** (`closeup_C19.jpg`, `closeup_C20.jpg`, the plan's two views for this step). Each sheet shows colour before | after on top and clay before | after below, at full size.

- **C19** (P01-W's face at x 2.7, y 12.4, looking west). Before, the face fills the frame with tall, soft vertical smears, and the clay shows tall slabs split by long vertical creases. After, the rock reads as level layers and ledges across the frame, in colour and in clay, with a gold vein running along a ledge at the upper right.
- **C20** (P01-W's north end at x 3.0, y 15.5, looking south-west). Before, an olive block stands tall at the centre, streaked top to bottom, beside a tall gold vein. After, it is a low, wide ledge, with a gold-lined crease running level above it, and the rock on either side is in level bands.
- **The dark line above C20's ledge is a crease, not a gap.** C20's kit-only capture has no background pixel, before or after, and neither have C18's and C19's (`sky_144_*.json`); the clay shows it as a groove in the rock.
- Whether the strata are no longer smeared is the critic's call (criterion 5).

**P01-W's colour drawn flat** (`elevation_P01-W.jpg`, `elevation_P01-W.json`, `make/elevation8.py`). An orthographic view of P01-W alone, seen from the room (looking west, north on the right), at 1 cm a pixel. Each pixel takes the base colour image's texel at the first surface along its ray, with no light. The panels run before | after, with z 0 marked.
- The face's strata are level bands, drawn 0.71 times as tall as before. Its rock reads as layered blocks rather than tall slabs, and the gold veins keep their courses, shorter. The tuft and the purple stone painted at its foot are 0.71 times as tall too. Below z 0 is the part of the piece under the room's floor, which no view sees.
- **The streak measure.** On each panel, G_h is the mean luminance step between neighbouring pixels along the horizontal, and G_v along the vertical. Level bands make G_v the larger; drawing them 1.4 times as tall lowers G_v by about that much.
  - Before: G_h 2.245, G_v 1.916, G_h/G_v **1.172** (75.2 m² of face covered, top at 7.59 m).
  - After: G_h 2.243, G_v 2.517, G_h/G_v **0.891** (53.6 m², top at 5.41 m).
  - G_h is the same, so the change is all along the vertical: G_v rose by 1.31×, near the 1.40× the height came down by.

**The stretch sheets** (`strata_C19.jpg`, `strata_C20.jpg`). They tint every P01-W wall pixel by its stretch: blue under 1.1, green 1.1-1.4, yellow 1.4-1.7, red over 1.7. The tint is drawn from the rays, so it also covers the viewer's mini-map in the lower right.

**The other west views:** `west_colour.jpg` and `west_clay.jpg` show 14 views and V_plate, before | after at half size. The 14 are the west views where P01-W fills the most of the frame, in either kit (`west_views.json`): W13W, C19, W14W, C18, W09W, W18W, W18S, W13S, W19W, C20, W13N, W03N, W10W and W15W.

## What else changed, and what did not

**The GLBs** (`same_shape.json`, `make/same_shape8.py`).

- **Byte-identical:** 9 of the 12 pieces: P01-C, P01-E, P01-FLOOR, P01-N, P01-NE, P01-NW, P01-S, P01-SE, P01-SW.
- **P01-W:** see C1.
- **P01-ROOF:**
  - Its 94,662 triangles are kept, with UVs identical at all 283,986 corners and the three images byte-identical. The glTF JSON is the same apart from buffer layout. The export splits its vertices a little differently (54,350 → 54,345), where the new normals differ across a corner.
  - 5,826 positions moved, by 1.18 m at the median, 2.89 m at p99 and 2.99 m at most, all within x 0.06-5.82 and y 5.28-18.72.
  - Its normals differ at 43,539 corners. 41,427 turned by more than 0.1°: 34,939 of them moved with the bend, where the builder shaded the new shape (`normals_fit.json`, C1). The other 6,488 did not move: 3,117 are within two edges of an edge that is hard in one kit only, and 3,371 within three edges of a position that moved. 2,533 of them lie east of x 6.5, away from the bend (`roof_hard_edges.json`; the roof's shading away from the bend, below).
- **P01-DRESSING:** none of its 67 primitives moved. 42 have the same vertices with their triangles listed in another order by the export; the other 25 are identical. A few UVs and tangents differ by the exporter's rounding only (at most 6·10⁻⁸ and 0.0001).

**The roof's shading away from the bend** (`roof_hard_edges.json`, `make/roof_hard_edges.py`).
- The builder shades every piece on its shape (step 5). It splits the normals along a budget of crease edges, the hard edges: 1.9% of the piece's interior edges (`plate01_creases.HARD_SHARE`), spent where splitting a crease removes the most shading error (`plate01_creases.pick_hard`). Then each normal is averaged twice with its neighbours' (`SHADE_PASSES` 2). The budget is the whole piece's.
- P01-ROOF has 141,993 interior edges and 2,697 hard edges in both kits, read from the files (an edge is hard where its two triangles' normals differ at an end). The bend's new sharp creases on the west side took 142 of them from the roof's east part: west of x 6.5 the roof has 724 (582 before), east of it 1,973 (2,115 before). No edge east of x 6.5 is hard only after.
- The 142 lie all over the east part (their midpoints at x 6.7-23.7, y 2.4-25.4), 40 of them within 3.5 m of the sky hole's centre. Found again from each file with the builder's own functions, the roof's crease edges east of x 6.5 are the same 5,004 in both kits: the shape there did not change, only which of its creases got a hard edge.
- Where an edge stops being hard, the normals at its ends are averaged across it, and the two smoothing passes carry that up to two edges further. So 2,533 corners east of x 6.5 turned by more than 0.1° without moving (1,036 by more than 5°; 3.6° at the median, 80.6° at most): 1,296 are at an end of an edge hard in one kit only, 893 one edge from one, and 344 two edges away. None is further.
- Over the whole roof, 6,488 corners turned by more than 0.1° without moving: 3,117 within two edges of an edge hard in one kit only, and the other 3,371 within three edges of a position that moved. None is left unexplained.
- In the frames (below), the 82 views whose rays never meet P01-W or the moved roof changed by more than 8 levels on under 0.005% of any frame, and by 33 levels at most at any pixel (W15N, W19N). U1, which looks up through the sky hole, changed by at most 19 levels in colour and 11 in its kit-only capture (`u1_rim_px.json`).
- Step 5's measure on P01-ROOF holds: 1.874% of its interior edges break above 40° (1.878% before; the limit is 2%).
- Carried to step 10 (Side effects, 12): every bend to come will move the budget again.

**`kit.json`** records the new `scale_xyz` and `true_proportions` of P01-W and the bend (`roof_bend_record.json`). Its sky-hole circle did not move: (11.76, 11.63), r 2.35, top 9.27, in both kits. The trace's own measure of the opening (the roof sliced every 2 cm; `trace_144_*.json` `sky_hole`): 17.606 m² in both kits, its lid at 7.58 m.

**The props' contacts** (`props_contact.json`; step 5's exact measure, run on both kits).
- No prop came loose (`came_loose` is empty), and no gap changed, on the rock or on another prop (`gap_grew_by_mm_max` and `gap_shrank_by_mm_max` 0.0 for every kind).
- No prop rests on P01-W. The builder's record of the props it keeps on the rock of true walls lists P01-N's three F2 caps again; their positions are the same as at steps 6 and 7 (`props_moves.json`: no prop moved between the GLBs).

**The roof's texel density** (`roof_texels.json`, `make/roof_texels.py`). The scorecard's density of a piece is √(UV area × base colour pixels / surface area) over the whole piece. The bend adds surface under the same map, so it lowers that figure even where nothing on show changed. `make/roof_texels.py` splits P01-ROOF's triangles by where they are (the centroid inside the plan outline widened 0.6 m, or outside it) and which way they face (down, the underside, or up):

| P01-ROOF's triangles | Area before → after (m²) | Density before → after (px/m) |
|---|---|---|
| **In the room, facing down (the ceiling players see)** | 377.25 → 377.45 | **97.8 → 97.8** |
| In the room, facing up (the roof's top) | 358.11 → 370.20 | 93.6 → 92.0 |
| Outside the room, facing down | 203.01 → 216.71 | 99.2 → 96.0 |
| Outside the room, facing up | 215.45 → 222.24 | 95.6 → 94.2 |
| Whole roof (the scorecard) | 1,153.81 → 1,186.61 | 96.4 → 95.0 (scorecard 96 → 95) |

- Of the 32.8 m² the bend adds, 0.2 m² is on the ceiling over the room. The rest is on the roof's top (12.1 m² over the room's plan, 6.8 m² outside it) and on its underside outside the room (13.7 m²: the S's steep run behind the face line, and the rim let back out). The ceiling over the room keeps its density.

**The frames** (`frames_changed.json`, `changed_views_colour.jpg`, `pieces_changed.jpg`). The same 144 views and 4 presets were captured before and after.

- **Colour, as players see them** (the 144 views and the 4 presets; `frames_changed.json`). 35 of the 148 frames changed by more than 24 levels on 1% or more of the frame: 34 of the views and V_out. 15 changed on 0.1-1%, and 98 on under 0.1%. The most: W13W 42.0%, C19 14.8%, W13S 13.3%, W14W 9.6%, W09W 6.4% and C18 6.1%. Of the presets, V_out changed on 1.26%, V_aerial on 0.04% (C4) and V_in and V_plate on under 0.005%.
- **Clay** (the 51 views that look at P01-W, and the 4 presets): 48 of the 55 frames changed on 1% or more, 4 on 0.1-1% (C13, W03W, W13E and V_aerial) and 3 on under 0.1% (W18E, V_in and V_plate).
- **Why each changed** (`frames_why.json`, `make/frames_why.py`). Only P01-W and the roof's west side moved: the roof inside the plan box x 0.06-5.82, y 5.28-18.72 (`same_shape.json`). A ray through every 4th pixel of each of the 144 views finds what it sees first, in both kits.
  - All 34 views whose colour frame changed on 1% or more see P01-W or the roof in that box on at least 10.7% of their rays (`of_them_not` is empty). So do the 15 that changed on 0.1-1%, on 2.7-59% of their rays.
  - Three see them on 1% or more and changed on under 0.1%. U4: 35.8% of its rays, and 4.1% saw P01-W before and see the roof now; its frame changed by more than 24 levels on 0.07%, at its left edge, and by more than 8 on 2.4%. U2: 10.9%, and at most 15 levels anywhere. W18E: 1.0%, and 0.04%, at its lower right.
  - The other 92 views see them on under 1% of their rays, and 82 of those never. The 92 changed by more than 8 levels on at most 0.27% of the frame (W14N, with 0.5% of its rays on them). The 82 changed by at most 33 levels at any pixel, on under 0.005% of each frame (the roof's shading away from the bend, above).
- **P_R1**'s camera stands 8 mm from the prop R1, inside the viewer's 0.05 m near plane, which clips the prop. It sees P01-W on 20.6% of its rays (from the near plane on), and changed on 1.56% of its colour frame and 3.16% of its clay.
- `changed_views_colour.jpg` shows the 12 colour views that changed the most, with the pixels changed by more than 24 levels outlined in magenta. `pieces_changed.jpg` shows, for the views where at least 0.5% of the rays changed piece, which piece each of those rays sees now.

**The plate camera** (`plate_render_compare.json` and `.jpg`). Blender renders by today's builder: the kit before (its own render, made at step 7's export) against the kit after.
- Art match against the painting: 9.28 → 9.28 weighted ΔE, the same on every surface. This camera looks north across the room; the west wall is at the left edge of its frame, and the change map (right) shows render noise only.
- Pixel change: mean ΔE 0.1; no pixel changed by more than 5.
- Void share: 0.0018 → **0.0018**. Traced pixel by pixel (`plate_void_traced.json`, `make/plate_void_traced.py`: one ray through each pixel's centre of the same camera, in each kit): 131 void pixels (0.198%) in both kits, the same pixels; none is void in one kit only.

**Walking** (`route.json`, `route_change.png`, `headroom.json`).
- On the render walk grid, walkable 327.5 → 327.9 m² and reachable from the heap 306.6 → 307.1 m².
- 11 cells (0.69 m², x 2.5-3.5, y 12.25-14.0) became reachable: ground at 0.73-1.53 m, P01-W's lowest ledges at the foot of its face, by the plan line. They are 0.71 times as high as before, so the walk grid now reaches them.
- 2 cells (0.12 m², at x 3.1, y 8.4 and x 3.9, y 10.1) are no longer reachable. They lie under an overhang of P01-W's ledge in the south bulge. Before, the floor under it was their ground (0.07 and 0.15 m). The overhang came down with the wall to under the walk grid's 1.8 m of headroom, so the grid now reads the ledge's top (1.98 and 1.71 m) as their ground. Carried to step 96, the headroom step.
- The ground moved by more than 1 cm on 424 cells (26.5 m², x 0.25-7.0, y 8.0-15.75), 391 of them on P01-W.
- On the collision grid: reachable 5,203 → 5,213 cells (325.2 → 325.8 m²).
- **Headroom** (`make/headroom.py`: the lowest surface of any GLB over each walkable cell, the dressing too):
  - Over the 284 reachable cells whose headroom changed (237 of them lower), the lowest is 4.76 m, at x 2.62, y 13.38 (5.18 m before), under the roof's bent rim. No changed cell is under 3 m.
  - Reachable cells under 2.1 m: 73 → 73, the same cells.

## The earlier steps, checked again on this kit

**Step 1: "Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard)".**
- Every base colour is unchanged: 4096 px, and 8192 for the floor. The changed GLBs' images are byte-identical (`same_shape.json`).
- Texel density against the 0% scorecard (`../../scorecard_baseline.json`) moved only on the two reshaped pieces:
  - **P01-W:** 84 → 183 px/m (2.18×; 165 = 1.96× before this step). Its surface shrank from 378.7 to 307.8 m².
  - **P01-ROOF:** 49 → 95 px/m (1.94×; 96 = 1.96× at step 7). The bend adds 32.8 m² of surface (1,153.8 → 1,186.6 m²) under the same map: the drift steps 3, 6 and 7 explained, the same texels over a larger surface. Over the ceiling players see, the density is 97.8 px/m before and after (`roof_texels.json`, above). Carried to step 51, the texel-density step.
  - **All other pieces:** unchanged since step 7 (1.97-2.30×; the dressing 7.64×).

**Step 2: collision.** The collision check, run on this kit (`collision_check_after.json`, `plate01_collision_check.py`), gives:
- Every piece is closed and coherently oriented, with at most 2,496 triangles (`all_within_2500`).
- Each piece has 97.67-100% of its render surface within 0.10 m (the limit is 95%). P01-W is at 98.72% (98.89% at step 7), P01-ROOF at 99.68% (99.79%) and P01-DRESSING at 99.87% (99.87%). The other nine are as at step 7.
- The walk grid from collision matches the render walk grid within 5 cm on **98.66%** of the 4,914 reachable cells (limit 98%; 98.67% of 4,905 at step 7).
- P01-W, P01-ROOF and P01-DRESSING were rebuilt (`collision_report_after.json` `rebuilt`). The record's history lists this step's rebuild three times: the plain bend, the first build with rule 6, and this kit. The files are this kit's (the check above runs on them).

**Step 3: full density.** Every piece keeps its triangle count. The changed pieces keep their triangles in file order (`same_shape.json` `triangles_before_after`), so LOD0 is still 100% of each source's triangles.

**Step 4: no pinholes.**
- `watertight_after.json`: every structural piece and every dressing mesh is closed (`all_closed`), with no failures.
- **The 144 views** (C4): no background pixel passes through a piece, before or after. Pinholes 9 → 9, all between pieces.
- **The 200 more random views** (step 4's `extra_shots.json`): `trace_200_after.json`, against the same views at steps 4 and 7 (`trace_200_compare.json`, `make/trace200_compare.py`).

  | The 200 views | Step 4 | Step 7 | This kit |
  |---|---|---|---|
  | Background pixels | 2,712,900 | 2,336,373 | **2,207,048** |
  | Background through a piece | 0 | 0 | **0** |
  | Pinholes | 100 | 102 | **100** |
  | of them through a piece | 0 | 0 | **0** |
  | at a surface edge | 1 | 1 | 1 |
  | between pieces | 99 | 101 | 99 |

  - Against step 7, six views' pinholes changed. Three lost theirs: X086 (3 → 0, 1 px each, between P01-NW 4.5 m away and P01-W 6.9 m; its background 41,932 → 35,617), X098 (1 → 0, 5 px, between P01-W at 4.5 m and P01-NW at 6.18 m; 13,575 → 6,602) and X109 (1 → 0, 29 px at the frame's edge, between P01-NW at 20.16 m and the roof at 22.0 m; 29 → 0).
  - Three gained one, each 1 px, at P01-W's edge: X123 at (576, 470), where the ray passes P01-W by 9.8 mm at 10.15 m and P01-NW by 26.2 mm at 12.24 m (its background 4,985 → 227); X143 at (799, 0), on the frame's edge, passing P01-NW by 6.8 mm at 6.41 m and P01-W by 8.7 mm at 7.39 m (0 → 1); and X162 at (288, 325), passing P01-W by 6.9 mm at 13.49 m and the roof by 7.7 mm at 15.21 m (4,091 → 65).
  - 44 views' background changed, by −15,392 to +11 pixels.
  - The camera check: 39,997 of 40,000 pixels hit a surface (39,995 at step 7); X028's and X049's misses are gone.

**Step 5: smooth shading.**
- `normal_breaks_after.json`, `all_pass`: 0.635-1.894% of interior edges per piece break above 40° (P01-W 1.884%, 1.887% before this step; P01-ROOF 1.874%, 1.878% before), and P01-DRESSING 0%. The other nine pieces are as at step 7. The limit is 2%.
- Step 5's close-ups for facets, C12, C18 and C19 (its acceptance: no facets in them, critic):
  - C12 is identical before and after (largest difference 0). It looks at P01-S, which this step did not change.
  - C18 and C19 look at P01-W, and changed: C18 at its south bulge (x 4.1, y 9.7), C19 at its face (x 2.7, y 12.4). C18 changed by more than 24 levels on 6.1% of its colour frame and 32.5% of its clay, C19 on 14.8% and 22.5% (`frames_changed.json`). `closeup_C18.jpg` and `closeup_C19.jpg` show them in colour and clay, before | after. In the clay after, both shade smoothly between their creases: the critic's call, as at step 5. The roof's hard edges stayed within their budget, 2,697 of its 141,993 interior edges in both kits (What else changed).
  - P01-W's shading measures, step 7 → now (`../step_007/normal_breaks_after.json`, `normal_breaks_after.json`):
    - normal turn along an edge, p50/p90/p99: 3.88/20.19/55.69° → 4.11/20.27/56.34°;
    - off its creases: p90 14.17° → 14.19°; share above 20°, 4.80% → 4.57%;
    - breaks above 40° (the acceptance's measure): 1.887% → 1.884%.
  - The turns along an edge grew a little with the squashed shape, and those off the creases held. No edge off a crease breaks, in either kit (0 above 1°).

**Step 6: P01-N.**
- P01-N.glb is byte-identical, and its stretch is 1.19997 in `kit.json`.
- No roof position east of x 5.82 moved (`same_shape.json`), so the bend over P01-N is step 6's. The builder's record of it in this kit gives step 6's figures, with an empty `reach_droop` (`roof_bend_record.json` `P01-N`).
- `folds_seen_P01-N.json` (`make/folds_seen.py` on the kit before step 6 and this kit): the bend over P01-N folds 32 roof triangles and turns 40 over, none in the room, and no view sees any of them. Of the 22 that turn against their neighbours, 2 are seen, and one of them from behind by the point test, in 8 views (at most 2.6 px of a frame, U6). A ray through every pixel round it (366 pixels) finds it the first surface at none, and no roof triangle met from behind at any.

**Step 7: P01-S.**
- P01-S.glb is byte-identical, and its stretch is 1.19990 in `kit.json`.
- No roof position east of x 5.82 moved, so the bend over P01-S is step 7's, with an empty `reach_droop` (`roof_bend_record.json` `P01-S`).
- The step 7 critic's note (carried to step 12): P01-S's westmost 0.4 m (x 8.8-9.2), in that bend's west fade, does not touch the roof. This step moved no roof position there, so it is as step 7 left it.
- `folds_seen_P01-S.json` (on the kit before step 7 and this kit): the bend over P01-S folds 5 roof triangles, none seen, and turns 1,296 over (188 in the room). 624 of those are seen, and 10 from behind by the point test, in 9 views and the plate camera (at most 7.3 px of a frame, W12S), as at step 7.
  - A ray through every pixel round each of the 10, in each of those 9 views (3,554 pixels in their screen boxes), finds none of them the first surface, and no roof triangle met from behind at any. So the viewer shows no hole there. (The plate camera's frame is the builder's Cycles render, not the viewer's; its void is unchanged, above.)
  - Of the 7 triangles that turn against their neighbours, 1 is seen from behind by the point test, in 3 views, on under 0.06 px; it is the first surface at none of the 108 pixels round it.
  - Added to step 7's note for step 27 (Side effects, 13).

## Side effects, and notes carried forward

`make/carry_notes8.py` adds each of these to `road.json` `carried`, for the step named.

1. **The bend's north fade over P01-NW** (y 15.7-18.7). Its face line runs onto P01-NW's top for 15 cm (y 17.1-17.25, 5.0-5.3 m high), and beside it the reach droop lowers the roof by up to 0.53 m (y 15.12-15.67). The west slot is over P01-NW's top there: 4 rows of 0.25 m at y 15.875-16.625 are open west of x 2.75, with P01-NW's top 0.07-1.40 m under the roof's lowest underside (`west_slot.json`, C3). Carried to **step 10**, P01-NW's true proportions, whose own bend takes over the fade and the slot.
2. **The bend's south fade over P01-SW** (y 5.3-8.3). Where it starts, P01-W's face-top cell at x 2.125, y 8.125 has the roof's underside 0.51 m above its top (`west_seal_cells.json`). The fade lowered the roof over P01-SW, and the share of P01-SW's inner wall cells the roof meets within 0.25 m rose from 0.349 to 0.419. Seen from outside (V_aerial), P01-SW's stretched top now stands above the roof's top where the bend lowered it (its south fade, and the span's south end north of it), in 628 cells of 0.1 m at x 0.45-2.15, y 5.05-9.85, by up to 3.44 m (before: 334 cells, up to 0.92 m), all 0.59 m or more outside the plan outline (`sw_top_over_roof.json`, C4). Carried to **step 12**, P01-SW's true proportions.
3. **The W|NW seam reads 1.7 m in both kits.** The scorecard measures it on the plan footprints the builder fits before it brings a wall to true proportions, so this step could not move it. What changed at the seam is the height: P01-W's top is 5.41 m, and P01-NW keeps its height until step 10. Carried to **step 21**, to be read after step 10.
4. **The SW|W seam reads 1.4 m in both kits**, for the same reason. Carried to **step 25**, to be read after step 12.
5. **Level leak rays 232 → 54**, all through the west slot, crossing the room's outline at x 2.4-3.2, y 15.3-16.2, 4.51-4.68 m up (C3). Carried to **step 30**, with `make/west_slot.py` to run again after step 10.
6. **The leak test counts floor outside the room.** Its roof seal takes every cell whose top is under 1.6 m for floor, inside the room or not. So its floor without roof reads 24.6 → 24.9 m²: 4 cells at x 0.375, y 13.375-14.125, 2.35 m outside the room at the foot of P01-W's back face, where the roof's rim now stops inside the wall (C2). With the floor taken only inside the plan outline, no inner wall cell has no roof over it (0 of 132; `roof_seal_room.json`). Carried to **step 32**, whose target is the seal at 5%: it should say which floor rule it is measured with.
7. **The roof's west edge, seen from outside** (`aerial_west_edge.jpg`, V_aerial). The roof's top dips along its west edge. Of P01-W's 250 top cells above 3 m, 15 have no roof surface over or under them, under the notch (11 before), and 99 have the roof only below their top, inside the wall's body (57 before; C2c). The bend turns 111 roof triangles over (1 in the room) and folds 34, none in the room; no view sees a folded one, and none of the turned-over ones is seen from behind. No ray through every 2nd pixel of the 144 views meets a roof triangle from behind, and the one triangle the point test sees from behind (of the 27 that turn against their neighbours) is the first surface at none of the pixels round it (What this step did, 2). Carried to **step 33**, the step that makes the roof whole: give it a clean edge over P01-W's top, and close the notch.
8. **The rim measure along P01-W reads 9.75 m** (5.25 before), and the scorecard's median wall-top gap 0.37 → 0.29 m (C2b). The samples with a gap are at the ledges in front of the face, and on the plan line in front of the face's top where the S is still coming down; the dense seal test answers what that measure stands for (C2b). Carried to **step 35**, which should decide whether the ledges count as wall tops.
9. **The 200 random views' pinholes**: 100 (102 at step 7, 100 at step 4): 99 between pieces and 1 at a surface edge, none through a piece. Five of step 7's are gone, and three new 1 px ones lie at P01-W's edge, against P01-NW or the roof (step 4, above). Carried to **step 37**, which closes the ceiling at the edges.
10. **P01-ROOF's texel density** 96 → 95 px/m (1.94×; step 1, above). The ceiling over the room keeps 97.8 px/m. Carried to **step 51**.
11. **Headroom.** Reachable cells under 2.1 m: 73 → 73. 2 cells under the south bulge's overhang are no longer reachable, and 11 cells on P01-W's lowest ledges became reachable (Walking, above). Carried to **step 96**, to re-measure at each wall step.
12. **The roof's hard-edge budget** (What else changed). The builder shades each piece with a budget of hard edges, 1.9% of its interior edges, spent over the whole piece. The bend's new creases on the roof's west side took 142 of the roof's 2,697 hard edges from its east part, and 2,533 roof corners there that did not move turned by more than 0.1° (1,036 by more than 5°). Every wall step to come bends the roof again, and will move the budget again. Carried to **step 10**: run `make/roof_hard_edges.py` on its kit, and decide whether to keep the budget by part of the roof, so that a bend changes the shading only where it bends.
13. **Step 7's turned-over triangles seen from behind, checked pixel by pixel** (The earlier steps, step 7). None of the 10 is the first surface at any pixel round it, in the 9 views that see one from behind (3,554 pixels). Added to step 7's note for **step 27**: `make/folds_seen.py` now makes this check; run it again when P01-S and P01-SE are bent to meet.

## How to check

Run from the repository root, with `EV=DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_008`, `KB` the kit before (above) and `KA=DarkCraft/area2/breakdown/plate01/Map_Pieces/kit`. Each script's own docstring says what it measures.

**Pure numpy, seconds to a minute each:**
- `python3 $EV/make/texel_stretch.py $KB P01-W` and `python3 $EV/make/texel_stretch.py $KA P01-W` print the stretch. For a `KB` outside `Map_Pieces/`, give the source model as a third argument: `DarkCraft/area2/breakdown/plate01/Map_Pieces/tripo_in/tripo_convert_53cc6803-ea36-4d9a-9042-b501f8fd0aa9.glb`.
- `python3 $EV/make/same_shape8.py $KB $KA out.json`
- `python3 $EV/make/normals_fit.py $KB $KA out.json`
- `python3 $EV/make/headroom.py $KB $KA out.json`
- `python3 $EV/make/route_change.py $KB $KA outdir`
- `python3 $EV/make/roof_seal_room.py $KB $KA $EV/leaks_before.json $EV/leaks_after.json out.json out.png`
- `python3 $EV/make/west_seal_cells.py $KB $KA out.json`
- `python3 $EV/make/west_slot.py $KB $KA out.json`
- `python3 $EV/make/rule7_moves.py first_build_roof.glb $KA/P01-ROOF.glb out.json`, with the first build's roof from `git show 3411216:DarkCraft/area2/breakdown/plate01/Map_Pieces/kit/P01-ROOF.glb > first_build_roof.glb`
- `python3 $EV/make/roof_behind_west_wall.py $KB $KA out.json` (with the kit of `3411216` as `KA`, it gives `roof_behind_west_wall_first_build.json`'s figures)
- `python3 $EV/make/wall_top_cover.py $KB $KA out.json`
- `python3 $EV/make/roof_reach.py $KB $KA out.json out.png`
- `python3 $EV/make/ceiling_over_floor.py $KB $KA out.json`
- `python3 $EV/make/roof_texels.py $KB $KA out.json`
- `python3 $EV/make/sections.py $KB $KA out.png 8.0 9.0 10.0 11.0 12.0 13.0 14.0 15.0 15.5 16.25 17.0 18.0`
- `python3 $EV/make/roof_bend_record.py $KA out.json`
- `python3 $EV/make/props8.py $KB $KA kit_before.json outdir`, where `kit_before.json` is `$KB/kit.json`.
- `python3 $EV/make/plate_render_compare.py $KB/renders $KA/renders out.json out.jpg`
- `python3 $EV/make/elevation8.py $KB $KA out.jpg out.json`
- `python3 $EV/make/trace200_compare.py DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_004/trace_200_more_views.json DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_007/trace_200_after.json $EV/trace_200_after.json out.json`
- `python3 $EV/make/roof_hard_edges.py $KB $KA out.json`
- `python3 $EV/make/sw_top_over_roof.py $KB $KA out.json`
- `python3 $EV/make/u1_rim_px.py U1_BEFORE.png U1_AFTER.png $EV/masks_144_before.npz $EV/masks_144_after.npz out.json`, with U1's kit-only captures of each kit (`MAGENTA=1 KIT_ONLY=1`; the captures are not in the repository).
- `python3 $EV/make/carry_notes8.py --dry` prints the notes without writing them.

**Background pixels by piece and the trace:**
- `python3 $EV/make/sky_by_piece.py $EV/masks_144_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json $EV/leaks_after.json $KA out.json`. With the before masks, leaks and kit, it gives the before figures.
- `python3 $EV/make/west_background.py $EV/masks_144_after.npz $EV/sky_144_after.json $EV/leaks_after.json $KA out.json`, and with the before masks, `sky_144_before.json`, leaks and kit for the before figures.
- The traces: `python3 DarkCraft/area2/tools/breakdown/plate01_pinhole_trace.py $EV/masks_144_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json out.json --all-pixels --check 400 --kit-only --kit $KA`, and for the 200 views `... $EV/masks_200_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_004/extra_shots.json out.json --all-pixels --check 200 --kit-only --kit $KA`. The masks are in the repository; the captures are not.

**Ray tests with mathutils** (the bpy module, no Blender scene or window; one at a time). The ones that cast from a view's camera start each ray at the viewer's near plane, 0.05 m along the view axis, as the viewer clips and `plate01_pinhole_trace.py` counts. P_R1's camera stands 8 mm from the prop R1, which the viewer clips. Run from the camera itself, P_R1 read no P01-W at all (so it was not among the west views), and no other view's figures moved by more than one ray.
- `python3 $EV/make/west_views.py $KB $KA out.json`
- `python3 $EV/make/west_rim_seal.py $KB $KA out.json`
- `python3 $EV/make/leaks_same_origins.py $KB $KA out.json`
- `python3 $EV/make/folds_seen.py $KB $KA P01-W out.json`; `python3 $EV/make/folds_seen.py KB6 $KA P01-N out.json` and `python3 $EV/make/folds_seen.py KB7 $KA P01-S out.json`, where `KB6` and `KB7` are the kits before steps 6 and 7 (`git archive ac73f08` and `git archive 6f6ec5b`, as `../step_006/EVIDENCE.md` and `../step_007/EVIDENCE.md` give them).
- `python3 $EV/make/plate_void_traced.py $KB $KA out.json out.png`
- `python3 $EV/make/backfaces_in_view.py $KB $KA out.json` (a ray every 2nd pixel of the 144 views, in each kit)
- `python3 $EV/make/frames_why.py $KB $KA $EV/frames_changed.json out.json`
- `python3 $EV/make/new_sky_traced.py $KB $KA $EV/masks_144_before.npz $EV/masks_144_after.npz DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json $EV/leaks_after.json out.json`
- `python3 $EV/make/strata_in_view.py $KB $KA CAP_BEFORE_STD CAP_AFTER_STD outdir VIEW ...`, with the views of `west_views.json` `views_taken`. It needs the colour captures for its sheets.

**The scorecard:** `python3 DarkCraft/area2/tools/breakdown/plate01_road.py scorecard out.json`, on the repository's kit. `scorecard_before.json` is step 7's own scorecard, byte-identical to `../step_007/scorecard_after.json`.

**The leak test:** `python3 DarkCraft/area2/tools/breakdown/plate01_kit_leaks.py`. It writes `Map_Pieces/kit/leaks.json` for the repository's kit (a bpy script, about 2 minutes). `leaks_before.json` is step 7's `leaks_after.json` (byte-identical); `leaks_after.json` is this kit's own `leaks.json`.

**Captures:** `make/captures_step8.sh` (the viewer, `plate01_view_capture.js`, in Chromium). The log is `logs/captures_after.log`; the before captures are step 7's (`../step_007/logs/captures_after.log`) and this step's clay set (`logs/captures_before.log`). `make/sheets8.py` and `make/aerial_west_edge.py` make the picture sheets from them.

## Files

| File | What it is |
|---|---|
| `kit_sha1_before.txt`, `kit_sha1_after.txt` | The two kits' SHA-1 lists |
| `roof_bend_record.json` | The builder's record of the rescale, the bends and the props kept on the rock (from `kit.json`) |
| `same_shape.json` | What changed in each GLB (`make/same_shape8.py`) |
| `normals_fit.json` | How well the shading normals of P01-W and P01-ROOF fit their triangles, before and after (`make/normals_fit.py`) |
| `texel_stretch_P01-W.json` | P01-W's vertical texture stretch, before, after and source |
| `strata_in_view.json`, `strata_C19.jpg`, `strata_C20.jpg`, `pieces_changed.jpg` | The stretch where the camera sees P01-W, and which piece each ray sees |
| `closeup_C19.jpg`, `closeup_C20.jpg` | The plan's two views at full size: colour and clay, before and after |
| `closeup_C18.jpg` | Step 5's close-up C18 (P01-W's south bulge), the same way |
| `west_colour.jpg`, `west_clay.jpg` | 14 west views (where P01-W fills the most of the frame) and V_plate, before and after |
| `elevation_P01-W.jpg`, `elevation_P01-W.json` | P01-W's colour drawn flat at 1 cm a pixel, before and after, and the streak measure (`make/elevation8.py`) |
| `west_views.json` | Which views look at P01-W (`make/west_views.py`) |
| `frames_changed.json`, `changed_views_colour.jpg` | Per view, the share of the frame that changed |
| `frames_why.json` | Per view, the share of its rays on P01-W or the moved roof, against the share of its frame that changed (`make/frames_why.py`) |
| `backfaces_in_view.json` | Where each view sees a triangle from behind, before and after (`make/backfaces_in_view.py`) |
| `aerial_west_edge.jpg`, `aerial_west_edge.json` | The roof's west edge seen from outside (V_aerial), before and after |
| `sw_top_over_roof.json` | Where P01-SW's and P01-W's tops stand above the roof's top, along the south fade (`make/sw_top_over_roof.py`) |
| `roof_hard_edges.json` | The roof's hard edges in each file, and why its normals turned where it did not move (`make/roof_hard_edges.py`) |
| `sections.png` | Vertical sections across the west wall, y 8 to 18 m |
| `roof_seal_room.json`, `roof_seal_room.png` | The leak test's roof seal made again cell by cell, and with the floor taken only inside the room (`make/roof_seal_room.py`) |
| `west_seal_cells.json` | P01-W's inner wall cells, before and after, face top and ledge (`make/west_seal_cells.py`) |
| `west_slot.json` | The west slot row by row, y 14.5-19 m: the highest wall top and the lowest roof underside west of x 2.75, before and after (`make/west_slot.py`) |
| `rule7_moves.json` | The roof positions rule 7 moved, against the step's first build (`make/rule7_moves.py`) |
| `roof_behind_west_wall.json`, `roof_behind_west_wall_first_build.json` | The roof's surface in open air behind P01-W's face, before and after; the second file's "after" is the first build, not kept (`make/roof_behind_west_wall.py`, C2d) |
| `wall_top_cover.json` | The roof over every cell of P01-W's top (`make/wall_top_cover.py`) |
| `roof_reach.json`, `roof_reach.png` | The roof's plan reach over the west side, before and after (`make/roof_reach.py`) |
| `ceiling_over_floor.json` | The builder's ceiling over the floor, made again and split at the plan outline (`make/ceiling_over_floor.py`) |
| `roof_texels.json` | The roof's texel density by where its triangles are and which way they face (`make/roof_texels.py`) |
| `west_rim_seal.json` | The dense seal test along P01-W's top (`make/west_rim_seal.py`) |
| `folds_seen.json`, `folds_seen_P01-N.json`, `folds_seen_P01-S.json` | Whether any view sees a folded or turned-over roof triangle of each bend (`make/folds_seen.py`) |
| `leaks_before.json`, `leaks_after.json`, `leaks_over_map_*.png`, `roof_seal_map_*.png` | The leak test on each kit |
| `leaks_same_origins.json` | The leak rays from the same points in both kits |
| `sky_144_before.json`, `sky_144_after.json` | Background pixels by piece in the 144 views |
| `new_sky_traced.json` | The background pixels that are new after this step, traced into both kits, with 16 rays inside each pixel whose centre hit nothing before |
| `u1_rim_px.json` | U1's 7 new background pixels: their colours, the rock beside them, and how much U1's frame changed (`make/u1_rim_px.py`) |
| `west_background_before.json`, `west_background_after.json` | The walking views' background past P01-W and P01-NW, followed on west behind the plan line (`make/west_background.py`) |
| `masks_144_before.npz`, `masks_144_after.npz`, `masks_200_after.npz` | The kit-only magenta masks of the captures |
| `trace_144_before.json`, `trace_144_after.json`, `trace_200_after.json` | The gap trace of every background pixel |
| `trace_200_compare.json` | The 200 views' trace against the same views at steps 4 and 7 (`make/trace200_compare.py`) |
| `scorecard_before.json`, `scorecard_after.json` | The road's scorecard |
| `watertight_before.json`, `watertight_after.json` | Every mesh closed |
| `collision_report_before.json`, `collision_report_after.json`, `collision_check_after.json` | The collision builder's report and the independent check |
| `normal_breaks_after.json` | Step 5's shading measure on this kit |
| `props_contact.json`, `props_moves.json` | The props' contacts, and why each moved prop moved |
| `route.json`, `route_change.png`, `headroom.json` | Walking and headroom, before and after |
| `plate_render_compare.json`, `plate_render_compare.jpg` | The plate camera, before and after, by the same builder |
| `plate_void_traced.json`, `plate_void_traced.png` | The plate camera's void, traced pixel by pixel in both kits (`make/plate_void_traced.py`) |
| `logs/` | The builder's exports (this kit's; the plain bend and the first build with rule 6, neither kept), the leak test, collision, captures and every script's run |
