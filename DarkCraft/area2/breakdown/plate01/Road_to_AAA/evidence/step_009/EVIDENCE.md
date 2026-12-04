# Step 9 evidence: P01-NE at true proportions

**The step, as `road.json` gives it.**
- **Work:** Rescale P01-NE from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof.
- **Acceptance:** P01-NE: height-to-width stretch at most 1.2 (now 1.56). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-NE and overall. Its strata no longer smeared in its close-ups (critic).
- **The plan's views for this step** (`../../PLAN_v3.md`, step 9's row): C04, C05, W27N. The row's problem column also says "The stretch also lifts the bench to 0.85 m". The scorecard's bench figure has read 0.53 m since step 6 (`bench_NE`, the walk grid's median ground under 2 m over x 15-19.5, y 19.5-21.5). The bench is step 18's subject (0.5 ± 0.1 m along its run). What this step did to P01-NE's own ledges is under Walking (What else changed).
- **The plan's rule for the wall steps** (`PLAN_v3.md`, Decisions, "Wall height"): walls go back to true proportions and the roof's rim descends to meet each wall top. The room height holds over the floor: at least 6 m once 1.5 m in from the wall line.
- **The note carried to this step** (`road.json` `carried`, from step 6): "The roof's rim bend over P01-N (plate01_roof_bend.py) fades out over 3 m past P01-N's ends: x 15.65-18.65 m over P01-NE, where the bent rim reaches down to about 3.8 m at or inside P01-NE's upper face (evidence/step_006/sections.png, x 15.0 and 16.6), and x 7-10 m inside P01-NW's rock. When P01-NE (and at step 10 P01-NW) comes to true proportions, the bend onto it takes over its stretch of the rim: check the sections there and which piece each pixel of its views sees (make/strata_in_view.py reports every change of piece between the kits)." Where it is answered: What this step did, 2 (the north bend now runs onto P01-NE's top); C2c (the sections at x 15 and 16.6, and every change of piece in the views that see P01-NE: `strata_in_view.json`).

**The kits compared.**
- **Before:** the kit as step 8 passed it (`27744e4`). Its SHA-1 list `kit_sha1_before.txt` is the same as `../step_008/kit_sha1_after.txt`. The repository held it from `27744e4` up to `da057a6`. To rebuild it:
  `mkdir KB && git archive da057a6 DarkCraft/area2/breakdown/plate01/Map_Pieces/kit | tar -x -C KB --strip-components=6`
- **After:** this step's kit, committed at `b3e3ff6`, with SHA-1 list `kit_sha1_after.txt`. The repository's `Map_Pieces/kit` still holds these files.
- Every check below was run on these two sets of files.
  - The captures of the kit after were checked against `kit_sha1_after.txt` before and after capturing (`logs/cap_kit_check_after.txt`).
  - The captures of the kit before are step 8's own captures of its kit after (`../step_008/logs/captures_after.log`), and this step's clay set of that kit, checked against `../step_008/kit_sha1_after.txt` (`logs/cap_kit_check_before.txt`).

**Words used in this note.**
- **Height-to-width stretch** (the acceptance's measure; the scorecard's `height_to_width_scale`): the piece's height scale over the geometric mean of its two plan scales, s_z / √(s_x·s_y), from `kit.json` `scale_xyz`. The source model is 1 in every direction, so 1.56 means the wall was drawn 1.56 times as tall as its model.
- **Vertical texture stretch** (`make/texel_stretch.py`): per wall triangle (normal within 30° of level), the texture's scale along the face's horizontal over its scale along the face's vertical, in UV units per metre. It is 1 where a texel is drawn as tall as it is wide, and 2 where it is drawn twice as tall, which is when the strata look smeared.
- **Wall faces with no roof over them** (`leaks.json` `roof_seal.no_roof_over_the_wall`, which the scorecard reads as `wall_faces_without_roof`): the share of the wall cells at the inner face of every wall (0.25 m grid: wall top above 3 m, next to a floor cell, whose top is under 1.6 m) with no roof surface above them. By piece, each cell is given to the piece whose top it is.
- **Upward leak rays** (`leaks.json`; the scorecard's `upward_leak_rays`): rays cast from 1.6 m above every walkable point of a 1.5 m grid in the room, 4 × 72 of them at 25-85° up, that hit nothing and do not leave through the sky hole. By piece, a ray is given to the wall piece whose rim sample is nearest to where it crosses the room's outline, or to P01-ROOF when it leaves through the roof inside the outline.
- **Sky pixels in the walking views** (`make/sky_by_piece.py`): the empty-background pixels of kit-only captures, in the 108 walking views W01N-W27W of `audit/shots.json`. The captures use `KIT_ONLY=1 MAGENTA=1`, so every pixel the kit's GLBs do not cover is magenta. Each pixel is traced by ray into the kit, and given to a piece the same way as a leak ray.
- **Plan wall line:** the room's outline in the plan (`plate01_map_pieces.O`). In the room's north-east it runs east at y 21.26-21.27 from x 13 to x 20.0 (P01-N's and then P01-NE's north arm), rounds the corner through (20.9, 21.06) to (21.09, 20.6), and runs back south-south-west, as the east wall line, to (19.02, 15.2). There it steps east to x 19.6 (y 15.17-14.36) and to x 20.0 (y 14.17 and south), along P01-E.
- **P01-NE** is an L of rock in the room's north-east corner. On the 0.25 m grid of `make/wall_top_cover.py` (`ne_faces_ledges.json`, `make/ne_faces_ledges.py`: per row or column, the first cell whose top is within 0.6 m of P01-NE's highest), its **east arm's** face stands at x 22.375-22.875 (cell centres; median 22.625) over y 16-21.75, 1.33-3.28 m behind the east wall line (the most at the south end), and its **north arm's** face at y 22.125-22.375 over x 15.5-22.2, 0.86-1.44 m behind the north line. The draw finds the east arm's face on its own 5 cm grid at x 22.18-22.38 (the tool's docstring): the first 5 cm cell of any rock whose top is that high. In front of the faces, inside the plan's outline, P01-NE's rock is low: its **ledges**, 97 cells of 0.25 m at x 14.4-20.9, y 17.9-21.1, whose tops are 1.13 m at the median and 1.20 m at p90 after this step (101 cells, 1.45 and 1.56 m before). They run along the north line, where the plan has its bench, and round the corner (Walking, in What else changed).
- **The roof's east edge:** where the roof's plan cover ends going east. Before this step it stopped 0.1-1.7 m short of P01-NE's east face (on the draw's 5 cm grid; widest at y 16.5, where the edge is at x 20.52). South of it, along P01-E's face (x 20.18-21.02, y 14.5-16.4), it stopped 0.66-1.1 m short: a slot open to the sky.
- **The draw** (rule 8, new at this step: `plate01_roof_draw.py`): the roof's rim is drawn out east over P01-NE's east arm and down onto its top, and the rest of the roof follows as rigidly as it can (What this step did, 2).
- **The slide:** where nothing holds the roof in plan, the draw moves it east as a whole rather than stretching it. So the ceiling over the room's north-east moved east, by up to 1.4 m, keeping its height and its texture (What this step did, 2; What else changed).
- **The S:** the shape steps 6, 7 and 8's bend (`plate01_roof_bend.py`) gives the roof's rim over P01-N, P01-S and P01-W. The rim turns down on a 1.2 m radius to 80°, turns back on a 1.6 m radius behind the face, and is tucked 0.3 m under the wall top.
- **Folded and turned-over triangles** (`plate01_roof_bend.measure`, and `make/folds_seen9.py`). A roof triangle is *turned over* by this step when its normal after points against its normal before (more than 90° apart). It is *turned against its neighbours* when the mean of the dot products of its normal with those of the triangles sharing an edge with it is below 0: a fold in the surface, whatever the motion. The bend's own record also counts *folded* triangles: turned against their normal before as the S turned it. The viewer draws the roof single-sided, so a folded triangle seen from behind would show as a see-through sliver.
- **Clay:** a viewer capture with every lit material plain grey, under one more light that travels with the camera from its upper left (`CLAY=1`). It shows the shape without the colour maps.

## In short

- **P01-NE is at true proportions.**
  - Its height-to-width stretch is **1.20** (1.19991), down from 1.56 (1.56051). `kit.json` `scale_xyz` went from [9.735, 8.924, 14.545] to [9.735, 8.924, 11.184].
  - Its top came down from 7.21 m to 5.54 m.
  - Its UVs and images are untouched. Its mesh is the same full-density mesh, drawn 0.7689 times as tall.
- **The roof's rim is drawn out over it and down onto its top** (rule 8, new at this step: `plate01_roof_draw.py`).
  - Steps 6-8's S bends a rim that already runs past the wall's face. Here the roof stopped 0.1-1.7 m short of P01-NE's east face, and 0.66-1.1 m short of P01-E's face south of it, so there was no rim to bend. The step's work asks for the roof's rim "bent down over it so its wall top still meets the roof"; the S could not do that here.
  - So the roof's rim strip is moved east to 0.15 m past the face and down to 0.3 m under P01-NE's top, and the rest of the roof follows as rigidly as it can (an as-rigid-as-possible solve on the roof's own surface: no surface added or cut). The ceiling over the room is held up, and the roof is held where it is west of x 4 m, south of y 8 m and within 0.45 m of the sky hole's opening.
  - P01-NE's 55 inner wall cells now have the roof over 51 of them; the other 4 have none (before: 17 of 53 had the roof over their top, 11 had it only below, 25 had none). Steps 6-8's bends run after the draw, on the drawn roof; P01-N's now runs onto P01-NE's north arm (the note carried from step 6).
- **The ceiling over the room's north-east slid east** (the slide, What this step did, 2, and What else changed). Nothing holds the roof in plan away from the rim, so the draw moved it east as a whole rather than stretching it (`roof_moves_by_part.json`, the median move of the ceiling's triangles per 2 m cell of the plan): by 0.39-1.42 m over x 10-22, y 16-22, and 0.55-1.19 m over x 14-20, y 14-16; by 0.20-0.55 m at x 16-20, y 10-14; by 0.05-0.51 m over x 4-10 north of y 16; by at most 0.03 m round the sky hole (x 8-16, y 8-14); and by at most 0.10 m at y 8-10.
  - Its height held: the median vertical move per 2 m cell is within 9 cm over x 2-18, except at x 6-8, y 20-22 (−0.21 m). At x 18-22, y 12-22, by P01-NE and P01-E, the rim comes down (−0.12 to −0.79 m). Measured over a fixed cell of the floor, the ceiling's height changes by more than that (up to ±0.5 m 3 m or more in from the line), because its hollows and lobes slid past the cell (What this step did, 2).
  - Its texture held: the ceiling's edges inside the plan outline keep their length within 0.94-1.21× (p1-p99). 265 of its 79,692 edges are stretched over 1.3×. The 21 triangles with an edge over 1.5× lie within 1.26 m of the east wall line, at x 17.8-19.9, y 14.6-18.8 (0.148 m² in all).
  - The room height: 1.5 m or more in from the plan wall line, the lowest ceiling over the floor is 6.27 m before and after (the plan asks for 6 m). Inside the outline, 8 more floor cells have a ceiling under 6 m (21 against 13), all within 0.48 m of the line where the rim comes down onto P01-E's face, at 5.72-5.98 m.
- **Wall faces with no roof over them:** 0.200 → **0.107** overall (76 → 41 cells, of 380 → 383). Over P01-NE: 0.472 → **0.073** (25 → 4 cells, of 53 → 55). Over P01-E: 0.386 → 0.067. No inner wall cell lost its roof.
- **Upward leak rays:** 261 → **127** overall. Over P01-NE: 19 → **0**. Over P01-E 86 → 16, through the floor's edge 57 → 27 and through the roof 73 → 58. From the same 116 points, 134 upward rays get out only before and none only after (`leaks_same_origins.json`). After, no ray gets out anywhere along P01-E's slot or P01-NE (C3).
- **Sky pixels in the 108 walking views:** 152,142 → **134,901** px (in 48 → 34 views), none through the sky hole. Over P01-NE 87 → **0**, over P01-E 59,708 → 46,599, and through the floor's edge 55,410 → 51,373. No walking view has a background pixel it did not have before. In all 144 views, 24 background pixels are new, in the two up-views U1 and U6: all are sky seen through the sky hole, at the edge of its shell (C4). The 60,560 that are gone now all see the roof.
- **The strata.**
  - The vertical texture stretch on P01-NE's wall faces (area-weighted median) went from 1.497 to **1.162**. The source model's own is 0.978.
  - Where the camera sees it (`strata_in_view.json`: per view, the median over the rays that land on P01-NE's wall faces), the median of every one of the 58 views that see P01-NE came down, from 1.35-1.56 to **1.06-1.23**; none is over 1.3 after. In the plan's three views: C04 1.36 → 1.07, C05 1.42 → 1.11, W27N 1.38 → 1.08.
  - P01-NE's colour drawn flat at 1 cm a pixel (`elevation_P01-NE.jpg`) shows its strata as level bands, drawn 0.77 times as tall as before. The streak measure G_h/G_v went from 1.084 to 0.870 on the east arm and from 1.018 to 0.817 on the north arm.
  - In the close-ups (`closeup_C04.jpg`, `closeup_C05.jpg`, `closeup_W27N.jpg`: colour and clay, before and after) the face's bands and the gold veins' branches are drawn shorter, and in the clay the face's ledges and cracks run as level lines; the C05 corner, a column of soft vertical streaks before, shows its layers running across it. Whether that is no longer smeared is the critic's call.
- **Side effects, each carried to the step that owns it:**
  - **the sky hole's shell.** The draw holds the roof within 0.45 m of the opening, so the opening is unchanged (17.606 m² in both kits; no position within 0.45 m of it moved). The shell round it, which flares out above the opening, was not held. Within 2.8 m of the hole's centre it moved by at most 47 mm, but within 3.5 m by up to 0.40 m, and within 4.5 m by up to 0.57 m (`hole_shell_moves.json`). From the plate camera, the sunlit part of the shaft seen through the opening lost 6% of its pixels, and its top edge is 5 px lower: traced pixel by pixel, the shell's near side, which moved, now stands in front of part of the shaft's lit far wall (`lit_opening_traced.json`). The scorecard's art match went from 9.28 to 9.39, and its sky-hole surface from 4.3 to 5.6. Holding the whole shell was tried on the prototype and not kept: it doubles the ceiling's edges stretched over 1.3× (What this step did, 2). Carried to step 38, which reshapes the sky hole from the plate camera.
  - **the ceiling's slide**, above (steps 34, 39 and 51);
  - P01-NE's top behind the drawn rim has no roof over it, out of sight from the room (step 33);
  - 80 roof triangles turned over, none in the room and none seen from behind (step 33);
  - the rim drawn onto P01-E's face, below its top (steps 11 and 34);
  - P01-NE's ledges, now 1.13 m, and the NE bench reachable again for the first time since step 6 (step 18);
  - the slide over P01-NW, before its own step (step 10);
  - the walking match, 82 cells off where 103 are allowed, the new ones all round P01-NE (step 92);
  - the joints with P01-E and P01-N, whose faces now show in bands where P01-NE stood higher (steps 23 and 28);
  - the hard-edge budget, which moved again (step 10);
  - the roof's texel density, 95 → 94 px/m (step 51);
  - the pinholes (step 37); the leak test's floor rule (step 32); the rim measure (step 35); and headroom, where two newly reachable cells under P01-NE's overhang have 2.01-2.02 m (step 96).

## The criteria

| # | Criterion | Measure and file | Before | After | Met |
|---|---|---|---|---|---|
| 1 | P01-NE: height-to-width stretch at most 1.2 | s_z/√(s_x·s_y) from `kit.json` `pieces.P01-NE.scale_xyz`. The scorecard's `pieces.P01-NE.height_to_width_scale` (`scorecard_*.json`) | 1.56051 (scorecard 1.56) | **1.19991** (scorecard 1.2) | yes |
| 2 | Wall faces with no roof over them: no worse, over P01-NE and overall | `leaks_*.json` `roof_seal.no_roof_over_the_wall` and `roof_seal.by_piece['P01-NE']`. The scorecard's `structure.wall_faces_without_roof` | 0.200 of 380 cells; P01-NE 0.472 of 53 | **0.107** of 383 cells; P01-NE **0.073** of 55 | yes |
| 3 | Upward leak rays: no worse, over P01-NE and overall | `leaks_*.json` `rays_out_by_piece`. The scorecard's `structure.upward_leak_rays`. Same points in both kits: `leaks_same_origins.json` | 261; P01-NE 19 | **127**; P01-NE **0** | yes |
| 4 | Sky pixels in the walking views: no worse, over P01-NE and overall | `sky_144_*.json` `walking_views` (`magenta_px`, `outside_by_piece`) | 152,142 px in 48 of the 108 views; P01-NE 87 | **134,901** in 34; P01-NE **0** | yes |
| 5 | Its strata no longer smeared in its close-ups (critic) | `closeup_C04.jpg`, `closeup_C05.jpg`, `closeup_W27N.jpg` (colour and clay, before and after); `strata_C04.jpg`, `strata_C05.jpg`, `strata_W27N.jpg`; `texel_stretch_P01-NE.json`; `strata_in_view.json` (per view, the median over its rays); `elevation_P01-NE.jpg` (the colour drawn flat) | stretch median 1.497; per view 1.35-1.56 (C04 1.36, C05 1.42, W27N 1.38) | stretch median **1.162**; per view **1.06-1.23** (C04 1.07, C05 1.11, W27N 1.08) | for the critic |

## What this step did

1. **P01-NE is rescaled to true proportions.**
   - The code is step 6's, in `plate01_tripo_kit.py`: the walls listed in `KIT_TRUE_WALLS`, now `P01-N,P01-S,P01-W,P01-NE` (its default since `b3e3ff6`). The record is in `kit.json` `pieces.P01-NE.true_proportions`, copied into `roof_draw_record.json`.
   - The builder fits P01-NE's model to its plan footprint (height scale 12.207), raises it to the roof (×1.192, to 14.545: `logs/builder_export.log`, "walls raised to meet the roof"), and now scales that height by 0.7689 about the floor (z 0) instead. Its height scale becomes 1.2 times the geometric mean of its plan scales: 14.545 → 11.184.
   - The mesh is the same full-density mesh (step 3), with the same UVs and images.
   - The export applies the object's scale, so the GLB's positions are the old ones with their height scaled by 0.7689 about the floor. The P01-NE node's translation came down with them (its height, −1.3037 → −1.0024 m). The glTF JSON differs nowhere else.
   - The builder shades every piece on its shape in kit space (step 5), so P01-NE's normals were made again for the new shape (`normals_fit.json`).
   - Its top went from 7.21 m to 5.54 m.
2. **The roof's rim is drawn out over it and down onto its top** (rule 8).
   - **Why not the S.** Steps 6-8 bent a roof rim that already ran past the wall's face down onto the wall's top (`plate01_roof_bend.py`). Over P01-NE's east arm the roof stopped short of the face: by 0.1-1.7 m on the draw's 5 cm grid, the most at y 16.5, where its edge is at x 20.52 and the face at x 22.38 (rule 8's docstring). South of it, the roof stopped 0.66-1.1 m short of P01-E's face (x 20.18-21.02, y 14.5-16.4): a slot open to the sky, which reads as P01-E's no-roof cells and its 86 upward leak rays (C2, C3). So the S had no roof to bend there. The step's work ("bend the roof's rim down over it so its wall top still meets the roof") needs the rim to reach the wall first.
   - **Two designs were tried on a scratch prototype and not kept** (their logs are `logs/prototype_droop_only_D1.log` and `logs/prototype_stretch_draw_Q1.log`; the prototype is not in the repository, and none of its figures are used for the criteria):
     - *The droop of the edge alone* (no draw): the roof's east edge droops by up to 2.05 m toward P01-NE's top. The edge comes down but stays short of the face, so the bay between them stays open to the sky: the prototype's roof seal read P01-NE 0.462 of its inner wall cells with no roof (0.472 before).
     - *A stretch draw* of the rim strip, with a skirt droop where it fell short: the strip was stretched east, at most 1.09 m of the 2.05 m needed (stretch factor up to 1.2), and the skirt dropped the rest. It turned 66 roof triangles over in P01-NE's region and stretched edges there up to 1.92×. The seal read P01-NE 0.115 and P01-E 0.244.
   - **Rule 8, as kept** (`plate01_roof_draw.py`; its docstring gives it in full). The roof is welded by position (its UV seams cut it into 116 pieces; welded, it is one closed shell of 47,331 vertices) and deformed as one:
     - **The handles.** The rim strip (the roof's vertices within 0.45 m of its plan outline, east of x 17) moves whole, per plan row of 5 cm. On the rows where P01-NE's east arm is the first wall met going east (y 16.43-21.73), it moves east to 0.15 m past the face and down until its underside is 0.3 m below the wall's top. On the north arm's rows (y 21.77-23.18), it keeps the last such row's east reach and drops to 0.3 m below the top. On the rows where P01-E's face is met first (y 11.03-16.38), it moves east to 0.15 m past that face and does not drop: P01-E's top stands above the roof. Along the rows, the draw and the drop are envelopes of slope 0.5 m per m, held inside each wall's body (to 0.1 m short of its far side), then smoothed along the rows (a Gaussian of 0.5 m): the edge's underside is lumpy from row to row, and a drop that steps would fold the rim. The largest need was a draw of 1.90 m and a drop of 1.82 m; after the smoothing the largest draw is 1.72 m and the largest drop 1.75 m. 1,509 handle vertices.
     - **Held where they are:** the roof west of x 4 m or south of y 8 m (P01-W's and P01-S's bends act there), and the roof within 0.45 m of the sky hole's opening (the largest open area the roof's plan cover surrounds, on a 5 cm raster: x 9.30-14.45, y 9.45-14.05). 20,587 vertices.
     - **The rest, as rigid as possible** (Sorkine and Alexa 2007): each of the other 25,235 vertices takes the move that keeps its one-ring's shape, weighted 1 where players see it (the underside, near the room and not inside a wall's body: 19,933 vertices) and 0.05 elsewhere (the roof's top, its parts inside rock), so the ceiling keeps its shape and the hidden parts take up the strain.
     - **The ceiling held up:** a vertex 1.4 m or more inside the plan line, below 7.6 m, may not drop below the lower of its own height and 6.1 m (a stiff spring on those that would; 8,052 vertices are watched, and 4 were held), and a weak spring holds the heights of the vertices 1.5 m or more inside the line.
     - **No triangle left turned over:** after 40 rounds of the solve, 8 triangles were turned over, none seen; the unfold moved their corners to their neighbours' mean move, and none is left.
     - **Its record** (`kit.json` `pieces.P01-ROOF.rim_drawn_onto['P01-NE']`, copied into `roof_draw_record.json`): the seen edges keep their length within 0.922-1.235× (p1-p99; 1.383× at p99.9, 1.786× at most), and 300 of the 65,673 seen edges that moved are stretched over 1.3×. The largest move of any vertex is 2.43 m (the rim strip). 29,545 of the roof's 52,191 vertices were written.
   - **The slide.** Nothing holds the roof in plan where it is free. When the rim strip moves east, the solve finds that the ceiling keeps its shape best by moving east with it, as a whole, rather than stretching between the strip and the held parts. So the ceiling over the room's north-east moved east (`roof_moves_by_part.json`, `make/roof_moves_by_part.py`; the median move of the ceiling's triangles per 2 m cell of the plan, inside the plan outline):

     | Median east move of the ceiling (m) | x 4-6 | 6-8 | 8-10 | 10-12 | 12-14 | 14-16 | 16-18 | 18-20 | 20-22 |
     |---|---|---|---|---|---|---|---|---|---|
     | y 20-22 | 0.12 | 0.23 | 0.51 | 0.65 | 0.74 | 0.85 | 0.97 | 1.04 | 0.93 |
     | y 18-20 | 0.07 | 0.20 | 0.36 | 0.54 | 0.66 | 0.85 | 1.03 | 1.26 | 1.10 |
     | y 16-18 | 0.05 | 0.14 | 0.27 | 0.39 | 0.56 | 0.77 | 1.07 | 1.42 | . |
     | y 14-16 | 0.03 | 0.12 | 0.16 | 0.08 | 0.07 | 0.55 | 0.93 | 1.19 | . |
     | y 12-14 | 0.01 | 0.05 | 0.03 | 0.00 | 0.00 | 0.00 | 0.46 | 0.55 | . |
     | y 10-12 | 0.01 | 0.02 | 0.00 | . | 0.00 | 0.00 | 0.20 | 0.26 | . |
     | y 8-10 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.03 | 0.06 | 0.10 | . |

     - South of y 8 and west of x 4 nothing moved (held). The cells round the sky hole (x 8-16, y 8-14) moved east by at most 0.03 m at the median, and those at y 8-10 by at most 0.10 m.
     - **Its height:** the median vertical move per cell is within 9 cm over x 2-18, except at x 6-8, y 20-22 (−0.21 m). At x 18-22, y 12-22, by P01-NE and P01-E, the rim comes down: −0.12 to −0.79 m.
     - **Its texture:** the ceiling's triangles inside the plan outline (facing down) have 79,692 edges. Their length after over before is 0.94/1.00/1.214/2.35 (p1/p50/p99/max); 930 are over 1.2× and 265 over 1.3×, at x 9.6-20.3, y 13.3-20.4. By triangle, 236 have an edge over 1.3× (2.57 → 3.42 m² of ceiling), 217 of them at x 17 or more; west of x 17 the most is 1.47×. 21 triangles have an edge over 1.5× (0.148 m² after), at x 17.8-19.9, y 14.6-18.8, 6.34-6.53 m up, within 1.26 m of the plan line, and 2 over 2.0× (13 → 58 cm² and 11 → 46 cm², at (18.4, 16.9, 6.35)). These are where the rim strip, drawn east onto P01-E's and P01-NE's faces, meets the ceiling that slid less (`roof_moves_by_part.json`: `ceiling_edges_inside_the_outline`, `ceiling_triangles_inside_the_outline_by_their_most_stretched_edge`).
     - **Its height over a fixed floor cell** changes by more than its vertices moved up or down, because its hollows and lobes slid past the cell. `make/ceiling_slide_check.py` reads, for each floor cell inside the outline whose ceiling changed by more than 5 cm, the ceiling before where the slide came from (the cell less the median move of the ceiling round it). 1.5 m or more in from the line (666 cells, slid 0.47 m east at the median), after minus before differs by 0.110/0.213/0.492 m (p50/p90/max) at the cell, and by 0.027/0.080/0.422 m where the slide came from: 382 cells differ by over 10 cm at the cell, 41 where the slide came from. Those 41 are next to the sky hole's steep rim, where a few centimetres of sideways move change the height at a point by tenths of a metre, and by P01-E. Within 1.5 m of the line (394 cells, slid 0.86 m), 0.155/0.383/1.448 m at the cell and 0.074/0.224/0.660 m where the slide came from: there the rim also comes down onto P01-E and P01-NE (`ceiling_slide_check.json`).
     - **Why keep it.** It is how the draw avoids stretching the ceiling's texture. The ceiling's look (its hollows, lobes and colour) is kept; what moved is where they are over the room, by up to 1.4 m in its north-east quarter. Holding the ceiling in plan would put the draw's 1.7 m into stretch between the rim and the hold.
   - **The sky hole's shell.** The draw holds the roof within 0.45 m of the opening. No position within 0.45 m of it moved (1,898 positions; `roof_west_moves.json`), and the opening is the same 17.606 m² in both kits (the trace's own measure, C4). The shell round the hole flares out above the opening, and the rest of it was free (`hole_shell_moves.json`, `make/hole_shell_moves.py`):

     | Roof within this distance of kit.json's sky-hole centre (plan) | Positions | Moved over 5 mm | Largest move | Highest roof point, before → after |
     |---|---|---|---|---|
     | 2.8 m (the circle r 2.35 m widened by the hold's 0.45 m) | 1,652 | 78 | 47 mm | 9.201 → 9.197 m |
     | 3.5 m | 4,568 | 1,350 | 0.40 m | 9.201 → 9.197 m |
     | 4.5 m | 6,873 | 3,234 | 0.57 m | 9.320 → 9.299 m |

     - A wider hold round the hole was tried on the prototype, with the same settings otherwise (`logs/prototype_hole_pad_*.log`). With the hold widened to 1.0 m of the opening, no position within 2.8 m moves, those within 3.5 m move by up to 97 mm, and the seen edges stretched over 1.3× rise from 300 to 361 (p99 1.235 → 1.263). With 2.0 m, none within 3.5 m moves, but 701 seen edges are stretched over 1.3× (p99 1.322, at most 1.99×), and P01-NE's region has 545 edges over 1.3× against 177. The kept hold (0.45 m) leaves the ceiling least stretched. What it changed at the sky hole is measured from the plate camera in What else changed, and carried to step 38, which reshapes the sky hole.
   - **The S-bends run after the draw, on the drawn roof** (`roof_draw_record.json`, the builder's records):
     - **P01-N's bend now runs onto P01-NE's north arm.** At step 6 its face line had no run onto a neighbour's top, and its bend faded out over x 15.65-18.65, over P01-NE, with the rim reaching down to about 3.8 m inside P01-NE's upper face (the note carried to this step). Now P01-NE's north arm, at 5.49-5.51 m, is low enough for the face line to run onto its top at x 15.65-20.55, so the bend is full over x 10-20.55 (its grid widened 6 m east) and the face line is held past the run at plan y 21.98. Where the roof's edge stops short of the face line at the arm's east end, the skirt droops it, by at most 0.28 m (99 edge points at x 22.48-22.63, 1,999 vertices). The fade kept is the smoothstep (16 folded triangles against 17 for its square).
     - Its figures, step 8's kit → this kit: wall top p5/p50/p95 4.62/4.628/4.644 → 4.62/4.628/4.899 m (the run onto P01-NE's top adds its columns); drop at the face 2.70/2.73/2.73 → 2.40/2.72/2.80 m; the underside at the face minus the wall top −0.981/−0.888/−0.384/−0.308 → **−1.079/−0.888/−0.388/−0.237 m** (p5/p50/p95/max, over 113 face columns: in every column the roof comes down below the wall's top); the hinge at most 1.51 m in front of the face (1.49); roof vertices moved 6,146 → 8,755; triangles folded 32 → **16** and turned over 40 → **32**, none in the room and none within 0.6 m of it; the underside's edges in the room 0.888/0.999/1.130/1.206× (0.893/0.998/1.090/1.186×); the ceiling 1.5 m or more in from the wall line, lowest 6.24 m before and after the bend.
     - **P01-W's bend** is step 8's, run on the drawn roof. Its S reads the roof's underside along each column across it, and the draw moved the roof east of x 4 m, so a few of its figures moved: roof vertices moved 6,565 → 6,546; the reach droop 4,034 → 4,015 vertices (0.526 → 0.527 m at most); the rim let back all the way 1,601 → 1,602 (3,293 let back, 530 held inside the back face, in both); 12,018 → 11,988 triangles moved. Its turned-over (111) and folded (34) counts, its drop at the face and its face columns are as at step 8. West of x 4 m, 3,373 roof positions moved between the kits, by 0.54/1.72/5.26 mm (p50/p95/max), all of them positions P01-W's bend moved at step 8 (`roof_west_moves.json`, `make/roof_west_moves.py`).
     - **P01-S's bend** is step 7's: its record is the same in both kits (`roof_draw_record.json` `P01-S`), and no roof position south of y 8 m moved.
   - **The room height:** 1.5 m or more in from the plan wall line, the lowest ceiling over the floor cells is 6.271 m before and **6.272 m** after, and none is under 6 m (`ceiling_over_floor.json`, the builder's 0.25 m grid). The builder's own "ceiling over the floor" over all floor cells (`kit.json` `seated_on_walls.after_true_walls`) reads p1 6.02 → 4.82 m; split at the plan outline:

     | Floor cells (0.25 m grid) | Before: cells, ceiling p1/p50 (m) | After | Under 6 m, before → after |
     |---|---|---|---|
     | Inside the plan outline | 4,185; 6.23/6.96 | 4,185; **6.16/6.97** | 13 → **21** |
     | 1.5 m or more inside | 2,678; 6.47/6.99 | 2,678; 6.47/6.99 | 0 → **0** (lowest 6.271 → 6.272) |
     | Outside it | 713; 4.99/6.85 | 715; 4.52/6.72 | 31 → 198 |
     | All (the builder's figure) | 4,898; 6.02/6.95 | 4,900; 4.82/6.95 | 44 → 219 |

     - **The 8 new cells under 6 m inside the outline** are at x 19.125-19.875, y 14.125-15.125, 0.03-0.48 m in from the line, where the rim comes down onto P01-E's face: 5.72-5.98 m. One of them, (19.375, 14.875), had no roof over it before (the slot); the other 7 had 6.51-7.26 m.
     - **Outside the outline, 31 → 198 cells are under 6 m:** 170 are under 6 m after and not before, and 3 the other way. The 170 are at x 14.375-22.125, y 14.125-21.875, 0.02-2.39 m behind the plan line, where the drawn rim now covers the floor between the plan line and the walls' faces (`floor_cells_under_6_m_after_and_not_before`). Of the 198, P01-NE's are 142 (6 before) and P01-E's 28 (0 before); a cell is given to the piece whose top it is. Floor cells outside the outline with a roof over them went from 601 to 687.
     - **Inside the outline, by how far in from the line**, the floor cells whose ceiling moved by more than 1 cm:

       | In from the line | Cells | Down / up over 1 cm | Move min/p50/max (m) | Lowest after (m) |
       |---|---|---|---|---|
       | 0-0.5 m | 199 | 121 / 78 | −1.448/−0.032/+0.385 | 5.733 |
       | 0.5-1.5 m | 441 | 184 / 257 | −0.444/+0.021/+0.551 | 6.023 |
       | 1.5-3 m | 636 | 386 / 250 | −0.212/−0.019/+0.326 | 6.384 |
       | 3 m or more | 703 | 422 / 281 | −0.365/−0.019/+0.492 | 6.583 |

       The largest drop, at (19.375, 15.125), 7.255 → 5.806 m, is where the rim comes down onto P01-E. The others are mostly the slide (above).
   - **Turned and folded triangles** (`folds_seen.json`, `make/folds_seen9.py`; the measure's words, above):
     - 60,516 roof triangles moved. 80 are turned over by this step, all at x 7.4-21.6, y 22.0-25.1, 3.6-7.1 m up: behind the north wall line, none within 0.6 m of the outline or inside it.
     - 145 triangles are turned against their neighbours after (148 before): 15 are new, 1 of them within 0.6 m of the outline; 18 no longer are.
     - Each was tested from the 144 audit views and the plate camera (7 points on it; seen when the first surface along the ray from the camera is within 3 mm of the point). 6 of the 80 are seen, from the front only. 61 of the 145 are seen, 26 of them from behind, none of them new. For each of the 144 views that sees one from behind, a ray through every pixel of its screen box (190 boxes over the 26 triangles, 14,430 pixels) finds it the first surface at none, and no roof triangle met from behind is the first surface at any. (The plate camera sees 5 of them from behind; its frame is the builder's Cycles render, not the viewer's, and its void is unchanged: `plate_void_traced.json`, 131 px, the same pixels, in both kits.) The viewer, which draws the roof single-sided, shows no hole there. `backfaces_in_view.json` agrees: through every 2nd pixel of the 144 views, rays meeting a roof triangle from behind as the first surface number 0 in both kits.
3. **Props.** One group moved: W1, the brass wire strung between two clay posts in front of P01-NE's east arm (x 19.2-20.9, y 17.0-20.2).
   - Its 30 primitives moved up by 1.85-1.9 mm, rigidly: no vertex departs from the mean move, and the best-fitting turn is 0 (`props_moves.json`).
   - The builder drops each group of props onto the kit, then settles it to close the gap where it bears on the kit (step 8's (c): the 1st percentile of the clearance under its vertices, the roof left out). P01-NE's rock under part of W1 came down, so the settle changed: its record went from −402 to −400 mm (to the mm). The records and the measured move agree within 0.1 mm.
   - `props_contact.json` (step 5's exact measure, on both kits): no prop came loose, and no gap changed, on the rock or on another prop. W1's two clay posts touch in both kits.
   - The builder's record of the props it keeps on the rock of true walls lists P01-N's three F2 caps again; their positions are the same as at steps 6-8.
4. **The builder's outputs were rebuilt for the new kit:**
   - the collision of P01-NE, P01-ROOF and P01-DRESSING, with step 2's method (`plate01_collision.py` with `COL_ONLY`); the other nine were kept and measured again;
   - the walk grid, `watertight.json` and the leak test;
   - the plate camera render;
   - the kit README and sheet (`plate01_kit_report.py`), which now names P01-NE's road step and rule 8.
5. **Tools.**
   - `plate01_roof_draw.py` (new): rule 8, above. It is numpy and scipy (no Blender), and runs on its own on a kit's GLBs too: `python3 plate01_roof_draw.py KIT_DIR P01-NE OUT.json` measures the draw a kit's roof would get, writing no file but OUT.json.
   - `plate01_tripo_kit.py`: `KIT_TRUE_WALLS` defaults to `P01-N,P01-S,P01-W,P01-NE`; for the walls in `plate01_roof_draw.WALLS` the draw runs first, before the S-bends, and is recorded as `rim_drawn_onto`.
   - `plate01_kit_report.py`: the README's note on the roof names rule 8.

## Checks

### C1. The stretch (`kit.json`, `scorecard_*.json`, `same_shape.json`)

- **From `kit.json` `scale_xyz`:**
  - Before: 14.545 / √(9.735 × 8.924) = 14.545 / 9.3207 = **1.56051**.
  - After: 11.184 / 9.3207 = **1.19991**.
  - The scorecard reads 1.56 → 1.2.
- **Measured from the GLBs** (`same_shape.json` `pieces.P01-NE`):
  - The triangle corners after (kit space, node transforms applied) are the corners before with their height scaled about z 0. The fitted factor is 0.768914; the recorded one is 0.7689. They agree within 0.1 mm, and no plan position moved (`largest_xy_difference_m` 0.000002).
  - The highest point went from 7.207 m to 5.542 m.
  - The 94,726 triangles and their file order are kept. The UVs are identical at all 284,178 corners. The three images are byte-identical. The export splits 44 more vertices (57,824 → 57,868), where the new normals differ across a corner.
  - In the glTF JSON, the only part that differs is node P01-NE: its translation's height went from −1.3037 m to −1.0024 m (×0.7689). The node has no scale; the export bakes the scale into the positions.
- **The normals changed because the shape did** (`normals_fit.json`):
  - Measured as the viewer draws them (in kit space), the shading normals fit the new triangles about as well as the old ones fitted the old.
  - Angle between each corner's normal and its triangle, p50/p90/p99: 14.15/52.33/92.29° before, 14.75/50.38/92.49° after. Corners over 60°: 6.96% and 6.22%; over 90°: 1.156% and 1.164%.
  - The old normals drawn on the new shape: 15.17/50.35/92.59°. The recompute fits better at the median, about the same at p90.
  - P01-ROOF: 7.95/33.97/73.69° before, 7.89/33.49/72.37° after.

### C2. Wall faces with no roof over them (`leaks_before.json`, `leaks_after.json`: `roof_seal`)

| Piece | Inner wall cells | No roof over the wall | Roof meets within 0.25 m |
|---|---|---|---|
| **P01-NE** | 53 → 55 | **0.472 → 0.073** (25 → 4 cells) | 0.434 → 0.618 |
| P01-E | 44 → 45 | 0.386 → 0.067 (17 → 3 cells) | 0.114 → 0.400 |
| P01-N | 30 → 30 | 0.0 → 0.0 | 0.767 → 0.700 |
| P01-NW | 92 → 92 | 0.174 → 0.174 | 0.457 → 0.511 |
| P01-S | 90 → 90 | 0.1 → 0.1 | 0.267 → 0.267 |
| P01-SW | 43 → 43 | 0.163 → 0.163 | 0.419 → 0.419 |
| P01-W | 27 → 27 | 0.074 → 0.074 | 0.407 → 0.407 |
| P01-SE | 1 → 1 | 0.0 → 0.0 | 0.0 → 0.0 |
| **All** | 380 → 383 | **0.200 → 0.107** (76 → 41 cells) | 0.384 → 0.452 |

- **38 inner wall cells gained a roof, and none lost one.** `make/roof_seal_room.py` makes the seal's grid again from the GLBs, cell by cell (`roof_seal_room.json`, `roof_seal_room.png`). Its counts equal the leak test's for every piece, in both kits (`inner_wall_cells_whose_roof_changed`):
  - P01-NE's 23: x 22.125-22.375, y 16.875-22.125, its east arm's face, 1.29-2.51 m outside the outline. Their tops are 3.53-5.33 m; the roof over them is now 4.50-5.05 m up.
  - P01-E's 15: x 20.375-22.125, y 14.125-16.375, 0.38-2.5 m outside the outline: the slot between the roof's old edge and P01-E's face. Tops 4.36-7.54 m; the roof over them is now 4.79-6.26 m up.
- **The cells left with no roof** are all behind the plan line, outside the room:
  - P01-NE's 4: one at (22.375, 16.625), 2.62 m outside the outline, at the south end of the east arm's face where it meets P01-E; and three at x 14.375-14.875, y 22.875, 1.61 m outside, on the west end of its north arm, behind P01-N.
  - P01-E's 3: at (20.625, 14.875) and (20.875, 15.125), 0.94 and 1.27 m outside, and (22.375, 16.375), 2.72 m outside.
  - With the floor taken only inside the plan outline, no wall cell has no roof over it, in either kit (0 of 132 → 0 of 132). Within 0.5 m of the outline 4 → **0** of 227 (P01-E's 4 are covered now), and within 1.0 m 8 → **3** of 273 (P01-E 6 → 1; P01-SW's 2 as before).
- **Where the roof meets the wall** (`seal_meets_changed.json`, `make/seal_meets_changed.py`: every inner cell that meets the roof in one kit and not the other, with its gap in each kit). "Meets" is the leak test's: the roof's underside no more than 0.25 m above the wall's top.
  - **P01-NE 23 → 34 cells meet.** 15 meet only after: 13 on its east arm's face (x 22.125-22.375, y 16.875-22.125), where the roof is now 0.04-0.78 m below the top (gap −0.78 to +0.15 m), and none was over it before; and 2 on the north arm (x 18.375-18.625, y 22.125), where the gap went from 0.31-0.39 m to ±0.04 m. 4 meet only before: x 15.875-16.625, y 21.875, 0.61 m behind the line. They are a low step at the foot of the north arm's face. Their tops came down with the wall (4.48-4.59 → 3.45-3.53 m), and the roof's underside over them is higher (4.06-4.70 → 4.73-5.86 m): P01-N's bend, now run onto P01-NE's top (What this step did, 2), carries the rim down to the face's top behind them, where before the bend's fade brought it down to about 3.8 m inside P01-NE's upper face (the note carried to this step; C2c).
  - **P01-E 5 → 18.** 14 meet only after: the slot's cells, the roof under their tops now (gap −1.26 to −2.42 m: P01-E's top stands above the roof there, and the rim is drawn onto its face). 1 only before: (21.125, 8.625), 1.55 m behind the line, where the underside rose 5 cm (gap 0.22 → 0.27 m).
  - **P01-N 23 → 21.** 3 meet only before, all at y 21.625, 0.35-0.36 m behind the line, in front of its face: (12.625, 21.625), gap 0.05 → 0.63 m, and (15.125, 21.625) and (15.375, 21.625), 0.17 → 0.55 m and 0.19 → 0.68 m. 1 meets only after, (14.125, 21.625), 0.29 → 0.15 m. These are low cells (3.81-4.23 m) in front of P01-N's face, where its bend's S is still coming down; the underside over them moved with the slide. At P01-N's face line, the bend's own measure finds the underside below the wall's top in all 113 columns (−0.237 m at most: What this step did, 2), and no ray, level or upward, gets out over P01-N in either kit (C3).
  - **P01-NW 42 → 47.** 5 meet only after, at x 5.4-6.4, y 20.1-21.4, where the gap went from 0.26-0.37 m to 0.04-0.18 m (the slide's −0.21 m at x 6-8, y 20-22).
  - The other pieces: the same cells meet in both kits.
- **Other `roof_seal` figures.**
  - Overall, the gap at the walls (p10/p50/p90) went from −0.99/0.29/2.60 m to −1.42/0.22/2.58 m.
  - The floor without roof went from 24.9 to 19.6 m² (398 → 313 cells; `roof_seal_room.json` `floor_cells_without_roof_that_changed`). 86 cells are floor without roof only before, all at x 19.375-22.125, y 14.125-21.875, −0.23 to 2.39 m from the outline: 58 on P01-NE's ledges at the foot of its east arm, 26 at P01-E's foot in the slot, 2 of P01-FLOOR. One of them is inside the outline, (19.375, 14.875), 0.23 m in. The roof is over them now, 4.51-5.93 m up. 1 cell is floor without roof only after: (14.625, 23.125), 1.86 m outside the outline, behind P01-NE's north arm. Inside the outline the count went 286 → 285 (that one cell); the 285 are about the sky hole's opening (17.8 m² of cells; the leak test gives the opening 17.3 m², π r² from `kit.json`'s `sky_hole` r 2.35 m, in both kits).
  - The underside's tilt at the walls went from 2.4° to 3.4°, and its fitted slope from (+0.023, −0.034) to (−0.018, −0.057) m per m (east, north): with the rim down over P01-NE, the underside at the walls is now lowest at the north-east.
- **Maps:** `roof_seal_room.png` (the east side, after, with the room outline: inner wall cells by their roof, and the cells that changed).

#### C2b. The rim measure's "gap under the roof"

**What the rim measure does** (`plate01_kit_leaks.py`, the `rim` block). Every 0.25 m along the plan wall line, it takes the highest wall top within −0.6 to +0.8 m of the line, and the roof's underside on the line and 0.5 m inside it, whichever is lower. It counts a gap where that underside is more than 0.15 m above the wall top.

**Why it reads 8.5 m along P01-NE in both kits.** P01-NE has 34 samples along the line (x 15.68-21.09, y 18.28-21.27), and all 34 read a gap, before and after (`leaks_*.json` `rim.samples`).
- P01-NE's faces stand 0.86-1.44 m (north arm) and 1.33-3.28 m (east arm) behind the line (`ne_faces_ledges.json`), past the 0.8 m the measure looks. What it finds within its reach is P01-NE's ledges at the foot of the faces: tops 1.24/1.55/4.57 m (min/p50/max) before, **0.95/1.19/3.51 m** after (the ledges came down with the wall; the bench, step 18).
- The roof's underside on the line is the room's ceiling: 6.21/6.50/6.75 m before, 5.89/6.49/6.69 m after. So every sample reads a gap of 3.1-5.6 m: the room's height over the ledges, not an opening between the roof and the wall. Over the faces, behind the measure's reach, the roof now comes down onto P01-NE's face (C2, C2c).
- **The other pieces** (306 samples round the outline; 175 identical in both kits):
  - P01-E: 5.0 → 5.25 m, and no roof above 0.25 → **0** m. The sample at (19.43, 15.17), in the slot, had no roof over it; the drawn rim is over it now, 5.70 m up, above the floor (0.04 m): a gap, as at the 20 samples beside it. P01-E's other samples read as before.
  - P01-NW: 4.25 → **3.0** m. 5 samples at x 6.6-6.8, y 20.9-21.1 and x 7.6-7.9, y 20.3-20.7 no longer read a gap: the underside came down 0.20-0.26 m, to within 0.15 m of P01-NW's top (7.14-7.50 m).
  - P01-N: 5.25 m in both. Its 20 samples read a gap in both kits: the line runs 0.35 m or more in front of its face (the face's top within reach, 4.62-4.65 m), and the underside there is 5.32-6.50 m, as at step 6.
  - Summed over the pieces, the measure reads 59.5 → 58.5 m (`rim.by_piece` `gap_under_roof_m`). It is step 35's measure; the scorecard's median wall-top gap, the same kind of measure, went from 0.29 to **0.22** m.

#### C2c. P01-NE's top, the sections, and the carried note (`wall_top_cover.json`, `roof_behind_ne.json`, `sections.png`, `sections_profile_*.txt`)

**The roof over P01-NE's top** (`make/wall_top_cover.py`: every cell of P01-NE's top on the 0.25 m grid, and the roof over it):

| P01-NE's top cells | Cells | Roof above the top | Roof only below the top (the rim inside the wall's body) | No roof surface |
|---|---|---|---|---|
| Before, all | 292 | 32 | 74 | 186 |
| After, all | 290 | **113** | 35 | **142** |
| After, its inner wall cells (the leak test's; before in brackets) | 55 (53) | **51** (17) | 0 (11) | **4** (25) |
| After, the east arm (y under 21.75; before in brackets) | 130 (131) | 25 (0) | 4 (0) | 101 (131) |
| After, the north arm (y 21.75 and over; before in brackets) | 160 (161) | 88 (32) | 31 (74) | 41 (55) |

- Over the faces the roof now covers the top. Behind them, the 142 cells with no roof surface are the back of P01-NE's top, 1.36-3.78 m behind the plan line (x 14.375-23.375, y 14.625-22.875: `roof_seal_room.json`). Rule 8 draws the rim to 0.15 m past the face, not over the whole top. No view sees out past them where it did not before: no background pixel in the 144 views is given to P01-NE after (87 before, all in W26E: C4), and in the 200 more random views the background outside the sky hole rose in no view by more than 1 px (C4). Carried to step 33 (the roof whole).
- **No roof out through P01-NE's back** (`make/roof_behind_ne.py`, `roof_behind_ne.json`, step 8's test for P01-W made for P01-NE). On a 5 cm grid over x 14-24.5, y 10-24.5, every crossing of a roof triangle with a cell's vertical line, behind the faces (east of x 22.4 m or north of y 22.4 m), is tested against every other piece (in rock when an odd number of a piece's crossings lie above it):

  | Roof behind the faces | Before: cells (5 cm) | After |
  |---|---|---|
  | In rock | 1,657 | 1,989 |
  | Over the walls' tops | 715 | 1,531 |
  | In open air, no piece in its line | **1,689** behind the north face (x 17.0-21.6, y 23.1-24.5, 4.1-7.2 m up), 178 behind the east face | **22** behind the north face, 243 behind the east face |
  | In open air, under rock | 22 | 124 |

  - **Before, the roof ran on north past P01-NE's back face** (y 23.075) for up to 1.4 m, out to y 24.5, 4.1-7.2 m up, over open ground: the flat roof's north lobe. After, it ends at P01-NE's back: per 1 m band of x from 17 to 22, its northmost crossing is at y 22.88-23.18, 3.9-4.2 m up, against P01-NE's own northmost at y 23.03-23.08. The 22 cells left are 9 at x 14.0-14.2, y 22.6-22.7 (4.4-4.6 m up), where P01-N's and P01-NE's tops leave a gap, and 13 at x 21.8-22.2, y 23.1-23.2 (3.95-4.39 m up), 0.05-0.1 m past P01-NE's back face (0.055 m² in all). The N bend's rule 7 holds the rim inside the back face; its hold is on the bend's own grid, and these few cells are its edge.
  - **Behind the east face, the drawn rim ends 0.85-0.95 m inside P01-NE's back:** per 1 m band of y from 16 to 22, its eastmost crossing is at x 22.53-22.63, 4.8-5.4 m up, against P01-NE's eastmost at x 23.48 at those heights. The 243 cells in open air with no piece in their line are not there: they are at x 23.1-23.8, y 10.0-11.4, 7.2-8.2 m up, the roof's south-east corner past P01-E's back, outside the room (178 before; the slide moved it 0.1-0.26 m east).
  - **Under rock, 124 cells (22 before):** 120 are new, at x 22.4-22.6, y 17.3-21.6, 4.65-5.38 m up: the drawn rim's end, tucked 0.3 m under P01-NE's top at its face (rule 8's TUCK), lies in the hollows under the face's top edge, with rock above it, rather than inside the rock. The other 4 are at x 22.675, y 10.1-11.7, 7.15-7.27 m up, as before.
- **Sections** across P01-NE (`sections.png`, `make/sections.py`), at y 15, 16.5, 18, 20 and 21 m (looking north) and x 15 and 16.6 m (looking west): the kit before in grey, after in colour. The plan wall line is dashed, the line 1.5 m inside it dotted, and 6 m dotted. The figures below are read off the same cuts every 0.1 m (`make/sec_profile.py`, `sections_profile_before.txt` and `sections_profile_after.txt`: the roof's crossings, the lowest being its underside, and each wall's top, along each cut; at their end, each cut's plan line and the underside there and 1.5 m in).

  | Cut | Underside at the plan line, before → after | After: where the rim comes down | Before |
  |---|---|---|---|
  | y 15 (P01-E's slot) | none → 5.58 m | Lowest 5.34 m at x 20.12; meets P01-E's face (top 7.51 m) at x 20.32 at 5.39 m; ends at x 20.43, inside P01-E | The roof ended at x 19.23, 0.4 m inside the line, 7.19-7.34 m up: the slot |
  | y 16.5 | 6.38 → 6.52 m | Lowest 4.73 m at x 21.73, over the ledge (1.19 m); its edge rises to 5.25-5.40 m at x 22.23, where P01-NE's face rises from 3.93 to 5.52 m (x 22.23-22.32): the edge stops at the face, under its top | Ended at x 20.52 |
  | y 18 | 6.38 → 6.53 m | Lowest 4.57 m at x 22.23; the face at x 22.43 (4.72 m), the roof there 4.90-5.41 m; ends at x 22.62, inside P01-NE | Ended at x 21.32 |
  | y 20 | 6.31 → 6.05 m | Lowest 4.53 m at x 22.12; meets the face at x 22.32 at 4.91 m; ends at x 22.52 | Ended at x 21.93 |
  | y 21 (the corner) | 6.23 → 5.97 m | Lowest 4.64 m at x 22.32; meets the face at x 22.43, at about 4.65-4.7 m; ends at x 22.62 | Ended at x 22.02 |
  | x 15 (P01-N's east end, P01-NE's west end behind it) | 6.44 → 6.39 m | Lowest 4.57 m at y 21.73, over P01-N's top (4.65 m); 4.87 m at y 21.93 (P01-N 4.64 m); P01-NE's face from y 22.02 (5.07 m), the underside 4.93-4.96 m under P01-NE's top; ends at y 22.43, 5.25-5.31 m, inside P01-NE (top 5.49 m) | Lowest 4.02 m at y 21.73, inside P01-N's top; ended at y 22.23, inside P01-NE (then 7.13 m) |
  | x 16.6 (P01-NE's north arm) | 6.64 → 6.69 m | 6.01 m at y 21.82, 5.54 m at y 21.93; at y 22.02 4.85 m, against P01-NE's face at 4.75 m there: the underside meets the face at about 4.8 m, 0.65 m under its 5.5 m top; then on inside P01-NE (4.68 m at y 22.12, 4.54 → 4.26 m at y 22.23-22.52); ends at y 22.73 | Down to 3.86 m at y 22.62, inside P01-NE (then 7.15 m tall); met the face at about 4.6 m, 2.5 m under its top |

  - **The carried note** (step 6: the bend's fade over P01-NE, x 15.65-18.65 m, reached down to about 3.8 m at or inside P01-NE's upper face). The x 15 and x 16.6 cuts are the fade's ground. At x 16.6 the rim now meets P01-NE's face at about 4.8 m, 0.65 m under its top, and runs on inside the wall's body; before, it met the face at about 4.6 m, 2.5 m under the 7.15 m top, and reached 3.86 m inside it. At x 15 the rim comes down onto P01-N's top (4.57 m over a 4.65 m top at y 21.73), in front of P01-NE: the room's wall there is P01-N's east end, and P01-NE stands behind it. Between P01-N's top and P01-NE's face (y 21.85-22.0) the underside is up to 0.23 m above P01-N's top: a pocket closed by P01-NE's face behind it. The roof's top surface stands above P01-NE's top at x 16.6, y 22.2-22.7 (6.80 → 5.79 m against 5.49 m): the shell passes through the wall's top behind the face (carried to step 33).
  - **Which piece each pixel sees** (the note's second half: `strata_in_view.json` `rays_that_see_another_piece`, and `pieces_changed.jpg`). Over the 58 views that see P01-NE, a ray through every 4th pixel each way (57,600 a view, 3,340,800 in all) finds the first piece it hits in each kit; 122,705 of them see another piece after:

    | From → to | Rays | What it is |
    |---|---|---|
    | P01-NE → P01-ROOF | 72,906 | The drawn rim, where the wall's upper part stood (the wall came down 1.67 m) |
    | P01-E → P01-ROOF | 13,999 | The rim over P01-E's slot and against its face |
    | P01-NE → P01-E | 12,241 | P01-E's face, now seen where P01-NE's ledge and top stood higher (orange in `pieces_changed.jpg`: bands at the ledge's old height by the E \| NE joint) |
    | P01-NE → P01-N | 8,998 | P01-N's face and top, likewise (yellow: bands by the N \| NE joint, and specks along the top) |
    | nothing → P01-ROOF | 3,872 | Background now covered (C4) |
    | P01-ROOF → P01-NE | 2,455 | P01-NE seen where the roof was before (red: the roof drawn off a few places at the corner) |
    | P01-ROOF → P01-N | 2,169 | |
    | P01-N → P01-ROOF | 1,631 | |
    | P01-NE → P01-DRESSING, P01-DRESSING → P01-NE | 1,022, 960 | Dressing in front of the ledge, seen over or under it |
    | P01-NE → P01-FLOOR | 980 | |
    | P01-NW → P01-ROOF | 675 | The slide (What this step did, 2) |
    | 10 more pairs | 793 | |

    No ray goes from a piece to nothing: nowhere does a view see out where it saw a surface before. By view, the most changed is U3 (14,707 rays, 25.5% of its frame: the rim over the room's north-east corner), then W26E 5,205 (9.0%) and W21E 5,130 (8.9%). In the plan's three views: C04 1,328 (2.3%; P01-NE → P01-N 1,239, a band at the frame's left edge, where P01-N's east end now shows past P01-NE's lowered west end), C05 138 (0.2%; P01-NE ↔ dressing) and W27N 1,027 (1.8%; P01-NE → P01-N 964, the same band). The bands at the E | NE and N | NE joints are the joints' steps, steps 23 and 28.
  - **The 1.5 m line.** In every cut the underside 1.5 m in from the plan line is above 6 m: 6.37-7.22 m before, **6.55-7.18 m** after (x 15 7.17, x 16.6 7.18, y 15 6.61, y 16.5 6.91, y 18 7.00, y 20 6.73, y 21 6.55).

### C3. Upward leak rays (`leaks_*.json`, `leaks_same_origins.json`)

**Totals.**
- Upward rays out: **261 → 127** (scorecard `upward_leak_rays` 261 → 127).
- By piece:

  | Piece | Upward rays out, before → after | Level rays out, before → after |
  |---|---|---|
  | P01-E | 86 → **16** | 0 → 0 |
  | P01-ROOF | 73 → **58** | 0 → 0 |
  | P01-FLOOR | 57 → **27** | 0 → 0 |
  | **P01-NE** | **19 → 0** | 0 → 0 |
  | P01-SE | 19 → 19 | 0 → 0 |
  | P01-SW | 4 → 4 | 0 → 0 |
  | P01-W | 2 → 2 | 24 → 24 |
  | P01-NW | 1 → 1 | 30 → 30 |
  | P01-S, P01-N | none (0) → none (0) | 0 → 0 |

  The leak test gives a ray that gets out to the wall piece whose rim sample is nearest where it crosses the outline in plan, and a ray that leaves through the roof inside the outline to P01-ROOF.

**Where they get out** (the leak test's own clusters, `leaks_*.json` `roof_gaps`: where each ray that gets out leaves, by kind).
- Before, 130 rays got out at x 19.6-21.6, y 14.7-20.5, over the walls' tops (74 rays in 11 clusters at y 15.4-20.5) and over a wall top and through the roof (56 in 2 clusters at x 19.7, y 14.7-15.4): P01-E's slot and the bay before P01-NE's east face. **After, none does.**
- Through the roof: 62 → 58 rays. Before they left at x 9.6-18.8, up to 8.8 m from the sky hole's centre; after, at x 9.6-14.2, y 9.7-14.7, all within 3.1 m of it (its opening's radius is 2.35 m): round the sky hole (steps 36 and 38). These are P01-ROOF's 58.
- Unchanged: 62 rays over the walls' tops at the room's south-east corner (13 clusters at x 20.3-22.2, y 2.6-8.2: P01-E's 16, P01-FLOOR's 27 and P01-SE's 19 after), 4 at the south (x 5.4-7.6, y 2.6-2.9: P01-SW's 4) and 3 at the west (x −3.0 to −1.8, y 15.7-17.4: P01-W's 2 and P01-NW's 1).

**The same points in both kits** (`leaks_same_origins.json`, `make/leaks_same_origins.py`). The leak test casts from the walkable points of the kit it runs on; both kits have the same 116 points (the ground moved 0 m at every one of them), so the before and after counts compare ray for ray.
- 134 upward rays from the same points get out only before, and **none gets out only after**. They come from 32 of the 116 points.
- Where they crossed the outline before: 86 at y 14-16.6 (x 19.02-19.89, 1.84-8.25 m up: the slot), 27 at y 16.6-18.2 (x 19.6-20.22, 2.87-6.01 m), 19 at y 18.2-20.13 (x 20.23-21.04, 3.28-5.62 m: before P01-NE's east face), and 2 that left through the roof (they cross the outline 18.6 and 60.9 m up).
- By piece: P01-E −70, P01-FLOOR −30, P01-NE −19, P01-ROOF −15.

**Level rays** (not in this step's acceptance; the plan's "slot at 4.5-5 m", step 30): 54 → 54, all through the west slot (P01-NW 30, P01-W 24), the same rays from the same points.

**Maps:** `leaks_over_map_before.png`, `leaks_over_map_after.png`, `roof_seal_map_before.png` and `roof_seal_map_after.png` (the leak tool's, from each kit's `renders/`).

### C4. Sky pixels in the walking views (`sky_144_before.json`, `sky_144_after.json`; captures `masks_144_*.npz`)

**The 108 walking views.**
- 48 of them have background before, and **34** after. W01E, W03E, W04E, W05E, W05N, W06N, W07N, W08N, W09E, W10E, W11E, W11N, W12N and W26E have none left; no view that had none gained any.
- Background pixels: **152,142 → 134,901**. None hit a surface and none are sky through the hole, in either kit: all are outside the sky hole.

| Background outside the sky hole, by piece | Before (px) | After (px) |
|---|---|---|
| P01-FLOOR | 55,410 (23 views) | **51,373** (15 views) |
| P01-E | 59,708 (28 views) | **46,599** (16 views) |
| P01-SE | 17,703 | 17,703 |
| P01-W | 11,541 | 11,540 |
| P01-NW | 7,693 | 7,686 |
| **P01-NE** | **87** (W26E) | **0** |
| P01-N, P01-ROOF, P01-S, P01-SW | 0 | 0 |

- `make/sky_by_piece.py` gives each background pixel to a piece by step 7's rule: the wall whose rim sample is nearest where the pixel's ray crosses the outline, or the floor where it crosses below the walls. Where they cross:
  - P01-E's: before at x 18.82-19.98, y 8.82-16.57, 3.0-6.7 m up; after at x 18.82-19.73, **y 8.82-9.79**, 3.0-6.24 m.
  - P01-FLOOR's: before at x 18.75-20.2, y 6.34-18.16, 2.31-6.33 m up; after at x 18.75-18.77, **y 6.34-8.59**, 3.72-6.16 m.
  - P01-NE's 87: x 20.21-20.36, y 18.18-18.49, 5.9-5.98 m up (W26E).
  - So no walking-view pixel crosses the outline north of y 9.79 any more. What is left of P01-E's and the floor's is at the south end of P01-E and the gap beside P01-SE (y 6.3-9.8), which the views from the room's east half see: step 11 (P01-E) and steps 21-27 (the seams).
- The 14 views that lost all their background, and where it crossed:
  - W01E, W03E, W04E, W05E, W05N, W06N: P01-E's, at x 19.02-19.6, y 15.08-16.3, 5.27-6.7 m up (1 to 2,227 px each).
  - W07N: P01-E's 1,805 at x 19.53-19.98, y 14.14-15.17, and the floor's 1,331 at x 19.6-19.7, y 14.25-14.46, 4.8-6.21 m up.
  - W09E, W10E, W11E, W11N: P01-E's at x 19.02-19.6, y 15.12-16.56, and the floor's (4 to 17 px) at x 19.48-19.76, y 16.57-17.2.
  - W12N: P01-E's 1,176 at x 19.02-19.52, y 15.17-15.38, 4.4-4.88 m up.
  - W26E: the floor's 545 at x 19.74-20.2, y 17.16-18.16, and P01-NE's 87, 5.71-5.98 m up.
  - W08N: the floor's 12, crossing at (18.76, 7.67-7.71), 2.31-2.34 m up: out through the gap beside P01-SE. Traced on, the same rays now end on the drawn rim at x 20.13-20.19, y 14.14-14.18, 5.89-5.92 m up (`gone_sky_traced.json`).

**The other 36 views** (close-ups, props, up views): 393,576 → **350,281** px.
- Outside the sky hole: 120,717 → **77,817**.
  - U3, which looks up at the room's north-east, had 42,601 and has none: P01-E's 15,826 (crossing at x 19.02-19.48, y 15.19-16.57, 4.75-6.41 m up), the floor's 20,620 (x 19.48-20.2, y 16.57-18.16, 4.53-5.89 m), P01-NE's 5,939 (x 20.2-21.03, y 18.17-20.18, 4.87-5.61 m) and P01-ROOF's 216 (x 19.6-20.0, y 13.66-14.38, 7.04-8.4 m).
  - U6 had 267 (P01-E's 263, P01-ROOF's 4) and has none.
  - U5 lost 32 of the floor's 1,361 (crossing at x 18.75, y 6.34-6.65 before, 6.34-6.57 after).
  - Left: P01-SE 76,488 and P01-FLOOR 1,329, all U5's: the gap beside P01-SE, as before.
  - By piece, before → after: P01-E 16,089 → 0, P01-FLOOR 21,981 → 1,329, P01-NE 5,939 → 0, P01-ROOF 220 → 0, P01-SE 76,488 → 76,488.
- Sky through the hole: 272,840 → 272,445: U1 +11, U2 −407, U4 −10, U6 +11 (What else changed: the sky hole's shell).
- 7 of these views have background before, 6 after.

**Pixel by pixel** (`masks_144_before.npz` against `masks_144_after.npz`, packed by `plate01_pinhole_trace.py --pack`):
- 109 of the 144 views have the same mask before and after.
- 60,560 background pixels are gone, in 35 views: U3 42,601, W07N 3,136, W05E 2,227, W10E 1,928, W15E 1,458, W12N 1,176, W05N 1,037, W21E 914, W20E 851, W11E 808, W04E 783, W26E 632, W09E 590, U2 407, W25E 388, W14E 382, W01E 312, U6 267, W03E 241, W19E 182, and fewer in W13E, W11N, W24E, U5, W18E, W08N, U4, U1, W19W, W20W, W06N, W15W, W22W, W24W and W25W.
- **What covers them now** (`make/gone_sky_traced.py`, `gone_sky_traced.json`: each gone pixel's ray, from the viewer's near plane, cast into the kit after with a mathutils BVH; a pixel whose centre ray misses gets 16 more rays inside it). All 60,560 now end on P01-ROOF: 60,493 through the pixel's centre, and 67 whose centre ray misses while 1-8 of the 16 hit the roof (pixels on the roof's edge).
  - In the walking views, U3 and U6: at x 18.48-21.3, y 14.14-20.3, 5.34-6.42 m up, 5.6-21 m from the camera. This is the drawn rim over P01-E's slot and before P01-NE's east face.
  - U2's 407 and U4's 10: at x 8.45-10.26, y 10.78-14.01, 7.03-8.02 m up: the sky hole's shell, which moved (What else changed).
  - U5's 32: at x 23.5-23.63, y 8.06-8.44, 7.32-7.33 m up, 8.8-9.0 m from the camera. These rays go out through the gap beside P01-SE, run behind P01-E, and now end on the roof's south-east corner, outside the room past P01-E's back (C2c: carried to step 33).
- **24 pixels are new**, in 2 views: U1 13 and U6 11, both up views. No walking view has a new background pixel. **All 24 are sky through the sky hole** (`make/new_sky_traced.py`, `new_sky_traced.json`): traced into the kit after, none hits a surface, and all leave upward through the roof's opening, crossing the outline 15.7-21.9 m up. Before, 7 hit the roof at x 13.78-14.95, y 9.94-12.48, 8.4-9.14 m up, on the hole's shell; the other 17 missed through their centres, with 2-6 of 16 rays inside the pixel hitting the roof: the shell's edge. The shell moved (What else changed).

**The gap trace** (`trace_144_before.json`, `trace_144_after.json`; step 4's `plate01_pinhole_trace.py --all-pixels --check 400 --kit-only`). `trace_144_before.json` is step 8's `trace_144_after.json`, byte-identical: the same kit and masks.
- Background pixels in the 144 views: 545,718 → **485,182** (in 55 → 40 views). None passes through a piece, in either kit. 19 are at a surface's edge in both. The rest pass between pieces, 272,840 → 272,445 of them through the sky hole.
- **Pinholes** (background blobs under 30 px): 9 → **2** (49 → 7 px), all between pieces in both kits.
  - Gone, all between the roof and P01-E or P01-NE: U6's 1 px (roof | P01-E), W06N's 1 (P01-S, P01-NE and the roof nearest), W08N's 12 (P01-E | roof), W11E's 5 (roof | P01-NE), W11N's 3 (roof | P01-NE), W18E's 16 (roof | P01-NE) and W26E's 2 (P01-NE | roof).
  - Moved: U5's 3 px at (873, 718) is a 1 px pinhole at (887, 703) after, between P01-SE and the roof.
  - Unchanged: W11W's 6 px at the P01-W | P01-NW seam (step 8's).
- The camera check (400 pixels a view that the capture shows covered; each ray should hit a surface): 57,597 → **57,599** of 57,600 hit one, and 57,590 → 57,593 lie inside a surface rather than on its edge.
- The sky hole, by the trace's own measure (the roof sliced every 2 cm): **17.606 m² in both kits**, its lid at 7.58 → 7.36 m (the lid is the slice where the roof's ring round the opening is thickest at its thinnest point; the shell above the opening moved, What else changed).

**The 200 more random views** (step 4's `extra_shots.json`; `trace_200_after.json` on this kit, against step 8's `trace_200_after.json`: `trace_200_compare.json`, `make/trace200_compare.py`; masks `masks_200_after.npz`):

| 200 views | Step 8's kit | This kit |
|---|---|---|
| Views with background | 105 | **85** |
| Background pixels | 2,207,048 | **1,890,371** |
| outside the sky hole | 724,724 (103 views) | **403,642** (81 views) |
| through the sky hole | 1,482,324 | 1,486,729 |
| Through a piece | 0 | 0 |
| Pinholes | 100 (511 px) | 97 (526 px) |
| Pinholes through a piece; at a surface's edge | 0; 1 | 0; 1 |
| Camera check: hitting a surface; inside one (of 40,000) | 39,997; 39,982 | 39,998; 39,992 |

- 56 views lost background (−323,767 px in all) and 15 gained (+7,090 px). **Outside the sky hole, no view gained more than 1 px** (X114, X119, X131, X153 and X197, 1 px each). Through the hole, 21 views gained 8,648 px (X194 +3,397, X113 +908, X049 +675, X119 +484, X166 0 → 453, X153 +415, X139 +351, X092 +337 ...) and 11 lost 4,243 (X197 −2,276, X086 −856, X062 −595 ...): the sky hole's shell (What else changed).
- **Pinholes, new and gone** (`make/pinholes_200_sky.py`, `pinholes_200_sky.json`: each new or gone pinhole's blob found again in its kit's mask, and each pixel tested with the trace's own sky-hole rule).
  - 6 new (55 px), **all sky through the sky hole**: X097's 4 on the frame's top edge (1, 21, 21 and 6 px, between dressing 6.5-7.2 m away and the roof 10.8-12.1 m away), X114's 1 px and X119's 5 px.
  - 9 gone (45 px): 8 between the roof and P01-E (X013 26 px, X133 3) or P01-NE (X021, X028, X055, X112, X176, X185: 1-2 px each), none of them sky through the hole; and X119's 9 px, sky through the hole between dressing and the roof, 20 px from its new 5 px one.
- Against step 4's trace of the same views (`trace_200_compare.json` `against_step_4`): the pinhole count changed in 19 views, and the background in 115 views, by −66,350 to +5,047 px. None passes through a piece.

### C5. The strata (`texel_stretch_P01-NE.json`, `strata_in_view.json`, the close-ups)

**On the mesh** (`make/texel_stretch.py`). Vertical texture stretch on P01-NE's wall faces, area-weighted p25/p50/p75:

| Mesh | Wall faces | Wall area (m²) | p25 | p50 | p75 |
|---|---|---|---|---|---|
| Before | 60,638 | 311.7 | 1.345 | 1.497 | 1.642 |
| After | 55,061 | 227.9 | 1.054 | **1.162** | 1.270 |
| Source model (`tripo_in` GLB) | 51,526 | (2.1 at its own size) | 0.896 | 0.978 | 1.056 |

- The kit's median over the source's went from 1.531 to 1.188.
- Fewer faces count as wall faces after (normal within 30° of level): squashing the height turns some steep faces flatter than that.

**Where the camera sees it** (`make/strata_in_view.py`, `strata_in_view.json`). In each of the 58 views that see P01-NE on 1% or more of the frame (`ne_views.json`), a ray through every 4th pixel each way finds the first surface; those on P01-NE's wall faces take that triangle's vertical stretch (per ray, so each surface counts by how much of the frame it fills). The sheets `strata_C04.jpg`, `strata_C05.jpg` and `strata_W27N.jpg` tint each P01-NE wall pixel by its stretch (blue under 1.1, green 1.1-1.4, yellow 1.4-1.7, red over 1.7), before | after.
- **Every one of the 58 views' medians came down**, by 0.28-0.37: from 1.35-1.56 to **1.06-1.23**. None is over 1.3 after; the highest are W27S 1.23 (744 rays on the faces), W17E 1.22 and W12E 1.21, views that see P01-NE on 1-4% of the frame.
- The share of rays over 1.4 went from 0.42-0.84 per view to **0.003-0.13**.
- All 58 views, by the rays on P01-NE's wall faces after (the plan's three views are W27N, C04 and C05):

| View | Rays on its wall faces | Stretch p50 | Share over 1.4 | P01-NE share of the frame |
|---|---|---|---|---|
| W27N | 47,493 → 39,574 | 1.38 → **1.08** | 0.45 → 0.06 | 93% → 92% |
| C04 | 43,285 → 29,782 | 1.36 → **1.07** | 0.43 → 0.10 | 92% → 90% |
| W27E | 35,827 → 29,141 | 1.44 → **1.13** | 0.57 → 0.10 | 74% → 72% |
| C05 | 39,564 → 29,039 | 1.42 → **1.11** | 0.54 → 0.12 | 92% → 92% |
| P_W1 | 28,452 → 23,060 | 1.40 → **1.10** | 0.51 → 0.08 | 66% → 65% |
| W23N | 25,937 → 20,523 | 1.41 → **1.10** | 0.51 → 0.08 | 55% → 51% |
| P_C1 | 22,990 → 19,564 | 1.40 → **1.09** | 0.49 → 0.04 | 43% → 43% |
| C06 | 23,879 → 19,385 | 1.46 → **1.15** | 0.60 → 0.11 | 52% → 51% |
| W23E | 19,624 → 14,811 | 1.47 → **1.14** | 0.62 → 0.12 | 43% → 39% |
| W22N | 17,048 → 13,682 | 1.38 → **1.08** | 0.45 → 0.07 | 35% → 31% |
| W26E | 18,070 → 12,402 | 1.43 → **1.11** | 0.54 → 0.10 | 39% → 32% |
| C07 | 14,582 → 10,973 | 1.49 → **1.16** | 0.63 → 0.12 | 32% → 28% |
| W22E | 14,188 → 10,387 | 1.45 → **1.13** | 0.57 → 0.11 | 30% → 25% |
| W16N | 13,266 → 9,150 | 1.40 → **1.10** | 0.50 → 0.08 | 28% → 22% |
| W17N | 13,884 → 9,035 | 1.43 → **1.11** | 0.55 → 0.08 | 30% → 23% |
| W21E | 13,561 → 8,802 | 1.42 → **1.10** | 0.53 → 0.08 | 28% → 21% |
| W21N | 8,978 → 7,281 | 1.37 → **1.08** | 0.46 → 0.08 | 19% → 17% |
| W20E | 9,724 → 6,368 | 1.41 → **1.11** | 0.52 → 0.10 | 20% → 15% |
| W12N | 8,528 → 5,292 | 1.43 → **1.11** | 0.55 → 0.09 | 18% → 13% |
| W11N | 8,035 → 5,239 | 1.41 → **1.10** | 0.52 → 0.09 | 17% → 12% |
| P_F2 | 6,898 → 5,049 | 1.41 → **1.09** | 0.52 → 0.05 | 12% → 12% |
| W16E | 6,893 → 4,873 | 1.49 → **1.17** | 0.63 → 0.13 | 15% → 13% |
| W15E | 7,865 → 4,846 | 1.41 → **1.09** | 0.51 → 0.08 | 16% → 11% |
| P_C2 | 6,993 → 4,846 | 1.50 → **1.14** | 0.65 → 0.09 | 14% → 12% |
| W25E | 7,043 → 4,335 | 1.43 → **1.12** | 0.56 → 0.10 | 15% → 11% |
| P_doll_husk_H1 | 4,838 → 3,865 | 1.42 → **1.10** | 0.54 → 0.08 | 10% → 9% |
| W27W | 5,560 → 3,795 | 1.42 → **1.11** | 0.52 → 0.07 | 11% → 9% |
| W14E | 5,740 → 3,761 | 1.41 → **1.10** | 0.51 → 0.09 | 12% → 9% |
| W10N | 5,164 → 3,508 | 1.37 → **1.08** | 0.45 → 0.08 | 10% → 8% |
| W15N | 4,753 → 3,430 | 1.36 → **1.07** | 0.42 → 0.08 | 10% → 8% |
| W05N | 5,152 → 3,328 | 1.41 → **1.10** | 0.52 → 0.09 | 11% → 8% |
| W09E | 4,968 → 3,047 | 1.40 → **1.09** | 0.50 → 0.08 | 10% → 7% |
| C02 | 4,965 → 2,959 | 1.45 → **1.14** | 0.58 → 0.10 | 11% → 7% |
| W19E | 4,835 → 2,958 | 1.43 → **1.11** | 0.54 → 0.10 | 10% → 7% |
| W26N | 4,662 → 2,814 | 1.38 → **1.06** | 0.48 → 0.08 | 10% → 8% |
| W10E | 4,833 → 2,804 | 1.45 → **1.12** | 0.57 → 0.11 | 10% → 7% |
| W07N | 4,243 → 2,737 | 1.41 → **1.09** | 0.51 → 0.08 | 9% → 6% |
| W06N | 3,488 → 2,368 | 1.39 → **1.08** | 0.47 → 0.08 | 7% → 5% |
| W11E | 4,088 → 2,252 | 1.50 → **1.17** | 0.65 → 0.12 | 9% → 6% |
| W24E | 3,615 → 2,156 | 1.44 → **1.13** | 0.57 → 0.11 | 8% → 5% |
| W13E | 3,326 → 2,121 | 1.42 → **1.11** | 0.53 → 0.09 | 7% → 5% |
| W04N | 3,189 → 2,087 | 1.37 → **1.08** | 0.45 → 0.09 | 7% → 5% |
| W03E | 3,394 → 2,030 | 1.41 → **1.11** | 0.52 → 0.08 | 7% → 5% |
| W09N | 2,914 → 2,028 | 1.35 → **1.08** | 0.41 → 0.08 | 6% → 5% |
| W08N | 2,517 → 1,754 | 1.38 → **1.08** | 0.46 → 0.08 | 5% → 4% |
| W04E | 3,046 → 1,734 | 1.46 → **1.12** | 0.58 → 0.11 | 6% → 4% |
| W18E | 2,779 → 1,690 | 1.44 → **1.11** | 0.56 → 0.10 | 6% → 4% |
| U3 | 7,536 → 1,650 | 1.43 → **1.15** | 0.54 → 0.12 | 15% → 3% |
| W01N | 2,348 → 1,538 | 1.38 → **1.08** | 0.47 → 0.09 | 5% → 4% |
| W20N | 1,765 → 1,416 | 1.38 → **1.10** | 0.48 → 0.13 | 4% → 4% |
| W05E | 2,551 → 1,387 | 1.50 → **1.17** | 0.64 → 0.13 | 6% → 4% |
| W03N | 2,009 → 1,378 | 1.36 → **1.08** | 0.43 → 0.08 | 4% → 3% |
| W01E | 2,233 → 1,264 | 1.44 → **1.12** | 0.56 → 0.11 | 5% → 3% |
| W14N | 1,066 → 900 | 1.38 → **1.09** | 0.48 → 0.13 | 2% → 2% |
| W17E | 1,937 → 855 | 1.56 → **1.22** | 0.80 → 0.13 | 4% → 2% |
| W27S | 1,320 → 744 | 1.55 → **1.23** | 0.84 → 0.00 | 3% → 2% |
| W02N | 921 → 711 | 1.39 → **1.10** | 0.49 → 0.08 | 2% → 2% |
| W12E | 538 → 208 | 1.56 → **1.21** | 0.82 → 0.11 | 1% → 1% |

- U3, which looks up at the room's north-east, saw P01-NE's wall faces on 7,536 rays before and 1,650 after: the drawn rim now covers the wall's top there (P01-NE 15% → 3% of its rays).
- The source model's own median is 0.978.

**The close-ups** (`closeup_C04.jpg`, `closeup_C05.jpg`, `closeup_W27N.jpg`: the plan's three views for this step; and `closeup_W23N.jpg`, `closeup_C06.jpg`). Each sheet shows colour before | after on top and clay before | after below, at full size (1280 × 720 each), from the viewer captures (`make/sheets9.py`). `ne_colour.jpg` and `ne_clay.jpg` show the eight views where P01-NE fills the most of the frame and V_plate, before | after, at half size.
- In all three the ledge at the face's foot now stands lower in the frame, and more of the face shows above it. P01-NE's ledges inside the plan outline came down from a median top of 1.45 m to **1.13 m** (p90 1.56 → 1.20 m; 101 → 97 cells of 0.25 m, `ne_faces_ledges.json`). The scorecard's bench measure (`plan_heights_m` `bench_NE`, the median height under 2 m over x 15-19.5, y 19.5-21.5) reads 0.53 m in both kits; the bench at the plan's 0.5 m along its run is step 18's.
- C04 and W27N look at the north arm's face square on. The gold veins' branches and the darker bands between them are drawn about 0.77 times as tall, and the clay shows the face's ledges and cracks as level lines rather than tall streaks.
- C05 looks into the corner where the north and east arms meet. Before, the corner was a column of soft vertical streaks; after, the layers run across it, and in the clay the corner's ledges show as stacked level lips. The drawn rim shows at its top left, coming down to the corner.

**P01-NE's colour drawn flat** (`elevation_P01-NE.jpg`, `elevation_P01-NE.json`, `make/elevation9.py`). Orthographic views of P01-NE alone, seen from the room, at 1 cm a pixel: the east arm looking east (north on the left), and the north arm looking north (east on the right). Each pixel takes the base colour image's texel at the first surface along its ray, with no light. The panels run before | after, with z 0 marked.
- The faces' strata are level bands, drawn 0.77 times as tall as before.
- **The streak measure.** On each panel, G_h is the mean luminance step between neighbouring pixels along the horizontal, and G_v along the vertical. Level bands make G_v the larger; drawing them 1.3 times as tall lowers G_v by about that much.

  | Panel | Before: G_h, G_v, G_h/G_v (face covered, top) | After |
  |---|---|---|
  | East arm | 1.818, 1.677, **1.084** (73.4 m², 7.21 m) | 1.820, 2.092, **0.870** (56.4 m², 5.54 m) |
  | North arm | 1.774, 1.743, **1.018** (78.6 m², 7.21 m) | 1.773, 2.170, **0.817** (60.4 m², 5.54 m) |

  G_h is the same, so the change is all along the vertical: G_v rose by 1.25× (east arm) and 1.24× (north arm), near the 1.30× the height came down by.

## What else changed, and what did not

**The GLBs** (`same_shape.json`, `make/same_shape9.py`).

- **Byte-identical:** 7 of the 12 pieces: P01-C, P01-E, P01-N, P01-NW, P01-S, P01-SE, P01-SW.
- **P01-FLOOR and P01-W** were exported again and are not byte-identical, but nothing in them changed: no position moved (0 corners by more than 0.1 mm), the glTF JSON is the same apart from the buffer layout, the three images are byte-identical, and the normals and UVs are identical at every vertex. One tangent in each differs by 0.0001, the exporter's rounding.
- **P01-NE:** see C1. Its 94,726 triangles are kept in file order, with UVs identical at all 284,178 corners and the three images byte-identical. Every position is the old one with its height scaled by 0.768914 about the floor (0.1 mm at most from the recorded 0.7689; 2 µm at most in plan): 47,075 positions moved, by 0.30 m at the median and 1.67 m at most. The glTF JSON differs only in the P01-NE node's translation. The export splits its vertices a little differently (57,824 → 57,868) where the new normals differ across a corner; the normals were made again for the new shape (`normals_fit.json`).
- **P01-ROOF:**
  - Its 94,662 triangles are kept in file order, with UVs identical at all 283,986 corners and the three images byte-identical. The glTF JSON is the same apart from buffer layout. Vertices 54,345 → 54,374, for the same reason.
  - 29,730 positions moved (by more than 0.1 mm), by 0.34 m at the median, 2.63 m at p99 and 3.00 m at most, within x 0.07-24.01, y 8.0-25.88: the draw's free part and the S-bends run on it (What this step did, 2). The largest moves, 2.8-2.96 m at p95 per 2 m cell, are at x 18-22, y 22-26, over and behind P01-NE's north arm, where the rim came down about 2 m onto its top (`roof_moves_by_2_m_cell`).
  - Its normals differ at 192,896 corners (the shading below).
- **P01-DRESSING:** W1's 30 primitives moved up by 1.9 mm at most (What this step did, 3), and the glTF JSON differs in their 30 nodes only. 11 candle-stub primitives (C1-C3) have the same vertices with their triangles listed in another order by the export; the other 26 primitives are identical. A few UVs (102) and tangents (43) differ by the exporter's rounding only (at most 6·10⁻⁸ and 0.0001). Its 8 images are byte-identical.

**The roof's shading** (`roof_hard_edges.json`, `make/roof_hard_edges.py`; step 8 gives the builder's method).
- The builder shades every piece on its shape (step 5), splitting the normals along a budget of hard edges, 1.9% of the piece's interior edges, spent where a split removes the most shading error over the whole piece; each normal is then averaged twice with its neighbours'.
- P01-ROOF has 141,993 interior edges and 2,697 hard edges in both kits, read from the files. 646 edges are hard in one kit only. West of x 6.5 the roof has 737 hard edges (724 before), east of it 1,960 (1,973). This step moved the roof east of x 6.5 too, so that split no longer separates moved from unmoved parts as it did at step 8.
- East of x 6.5, 291 edges are hard only after, 62 of them within 3.5 m of the sky hole's centre; of the 304 hard only before, 7 were. So 55 more of the budget's edges lie within 3.5 m of the centre than before, on the hole's shell, which moved by up to 0.40 m there beyond the draw's hold (What this step did, 2).
- 5,185 roof corners did not move (by more than 0.1 mm) but turned by more than 0.1° (2,026 by more than 1°, 846 by more than 5°). By how far each is, through the triangles, from the nearest end of an edge hard in one kit only: 320 at one, 433 one edge away and 343 two edges away, which the two averaging passes reach. Of the other 4,089, 4,045 are within three edges of a position that moved (its triangles' own normals changed, and the passes carry that two edges further), 26 within two edges of a crease edge found in one kit only, and 11 within three edges of a position that moved by between 1 µm and 0.1 mm.
- **7 corners are none of these:** all at one position, (14.51, 12.96, 8.22 m), on the sky hole's shell 3.05 m from its centre, turned by 1.97°. The nearest hard-edge change is 3 edges away, one more than the passes reach; the nearest crease change found again is 4 edges away and the nearest move 5. The creases are found again from the files' positions with the builder's own functions, and they do not match the builder's own record exactly: the builder records 7,068 → 6,972 crease edges on the roof (`kit.json` `shading_normals`), and the files give 6,956 → 6,957. So a crease change that this check does not find is the likely cause; it is not shown. It is carried to step 10 with the budget (Side effects).
- Step 5's measure on P01-ROOF holds: 1.870% of its interior edges break above 40° (1.874% before; the limit is 2%).
- The views that never see P01-NE or the moved roof are below (The frames): none of their changed pixels sees the roof (their points lie 0.02-1.54 m up).

**`kit.json`.**
- It records P01-NE's new height scale (`scale_xyz` 14.545 → 11.184) and its `true_proportions`; `true_walls` now lists P01-NE; the roof's `rim_bent_onto` gains `P01-NE` (rule 8's record) and P01-N's and P01-W's records changed as What this step did, 2 gives; `method` names `plate01_roof_draw.py`; W1's `dropped_m` −0.402 → −0.400 and `settled_m` −0.045 → −0.043; `seated_on_walls.after_true_walls` (C2, What this step did, 2); and the shading and tangent records of P01-NE and P01-ROOF.
- **The sky hole's top: 9.27 → 9.25 m.** Its circle is the same, (11.76, 11.63), r 2.35. The builder sets the top from the roof (`plate01_tripo_kit.find_hole`: the highest roof vertex within the hole's radius plus 1.5 m of its centre, about 3.85 m), and the roof's highest point there came down by about 2 cm with the shell beyond the draw's hold (the highest roof point within 3.5 m of the centre 9.201 → 9.197 m, within 4.5 m 9.320 → 9.299 m: `hole_shell_moves.json`). The builder's and the viewer's daylight through the hole are placed from this number (The frames, The plate camera, below).
- The trace's own measure of the opening, the roof sliced every 2 cm (`trace_144_*.json` `sky_hole`): 17.606 m² in both kits; its lid 7.58 → 7.36 m (C4).

**The props** (`props_contact.json`, `props_moves.json`; What this step did, 3). W1 moved up by 1.85-1.9 mm with the settle. No prop came loose, and no gap changed, on the rock or on another prop (`gap_grew_by_mm_max` and `gap_shrank_by_mm_max` 0.0 for every kind); W1's two clay posts touch in both kits.

**The roof's texel density** (`roof_texels.json`, `make/roof_texels.py`, as at step 8: P01-ROOF's triangles split by where they were before this step, the centroid inside the plan outline widened 0.6 m or outside it, and which way they faced, down or up):

| P01-ROOF's triangles | Area before → after (m²) | Density before → after (px/m) |
|---|---|---|
| **In the room, facing down (the ceiling players see)** | 386.05 → 398.63 | **97.5 → 96.0** |
| In the room, facing up (the roof's top) | 361.60 → 374.94 | 92.6 → 90.9 |
| Outside the room, facing down | 210.70 → 208.96 | 96.3 → 96.7 |
| Outside the room, facing up | 228.25 → 229.08 | 93.3 → 93.1 |
| Whole roof (the scorecard) | 1,186.61 → 1,211.60 | 95.0 → 94.0 (scorecard 95 → 94) |

- The draw adds 25.0 m² of surface under the same map: 12.6 m² on the ceiling over the room and 13.3 m² on the roof's top over it. Outside the room the area changed by −1.7 and +0.8 m². On the ceiling, the edges stretched by more than 1.3× lie at x 9.6-20.3, y 13.3-20.4, where the rim drawn onto P01-E's and P01-NE's faces meets the ceiling that slid less (What this step did, 2).
- The ceiling over the room lost 1.5% of its density: 97.5 → 96.0 px/m, 1.96 times the roof's 0% figure (49 px/m).
- The classes are by where each triangle was before the step, so this step's before figures (step 8's kit) differ from step 8's after figures for the same kit (377.45 m² at 97.8 px/m), which classed by step 7's kit.
- Carried to step 51, the texel-density step (Side effects).

**The frames** (`frames_changed.json`, `changed_views_colour.jpg`, `pieces_changed.jpg`). The same 144 views and 4 presets were captured before and after.

- **Colour, as players see them.** 60 of the 148 frames changed by more than 24 levels on 1% or more of the frame: 58 of the views, V_in (4.0%) and V_plate (3.3%). 12 changed on 0.1-1% (among them V_aerial, 0.70%), and 76 on under 0.1% (among them V_out, 0.07%). The most: C04 42.2%, C05 29.2%, W27N 24.8%, W27E 18.9%, P_W1 18.6% and C06 15.6%.
- **Clay** (the 58 views that look at P01-NE, and the 4 presets): 56 of the 62 frames changed on 1% or more, and 6 on 0.1-1% (P_C2, V_out, W12E, W14N, W17E and W20N).
- **Why each changed** (`frames_why.json`, `make/frames_why.py`). Only P01-NE and the roof moved (above, the props aside). A ray through every 4th pixel of each of the 144 views finds what it sees first, in both kits; the moved roof is the roof inside its moved positions' plan box, x 0.07-24.01, y 8.0-25.88, most of it.
  - All 58 views whose colour frame changed on 1% or more see P01-NE or the moved roof on at least 3.9% of their rays (`of_them_not` is empty). 9 of the 11 that changed on 0.1-1% see them, on 0.8-64% of their rays; the other two, P_F1 and W15S, never do (below).
  - 21 views see them on 1.4-48% of their rays and changed by more than 24 levels on under 0.1% (by more than 8 levels on at most 0.61%, W17W): 17 that look west or south, C18, C20, P_R1 and U4. Under 0.12% of any one's rays changed piece: they see the moved roof away from P01-NE, whose look the slide kept (What this step did, 2).
  - **The 50 views that never see them:** 42 changed by 24 levels at most at any pixel, and by more than 8 on at most 0.03% of the frame. 8 changed by more than 24 levels, on 113-2,539 pixels (0.01-0.28% of the frame) and by up to 102 levels: P_F1, P_doll_husk_H2, W13S, W14S, W15S, W18S, W21S and W22S.
- **What changed in those 8: the viewer's daylight** (`never_views_light.json`, `make/never_views_light.py`). The viewer hangs its daylight from kit.json's sky hole: a narrow sun spot on the line from the heap through the hole's top, a broad sky spot 0.6 m above the top aimed straight down (both cast shadows), and two additive beam cones from the heap to the top. The top came down 2 cm (above), so both spots and the beams came down 2 cm (the sky spot 9.87 → 9.85 m), and the shell round the hole, which shades the floor from the sky spot, moved (What this step did, 2). Each changed pixel's ray was traced into the kit (these views see the same surfaces in both kits), with each kit's lights and GLBs:
  - all 5,868 changed pixels see a point inside a spot's cone or look through a beam; none lies elsewhere. In the same frames, 10-100% of every 4th pixel does (by view);
  - 3,593 of them (61%) see a point lit by the sky spot in one kit and shadowed in the other, and 52 a point so lit by the sun spot, against 0.08-0.50% of every 4th pixel of the same frames for the sky spot. Those of P_F1, W13S, W14S, W15S and W18S (4,650 pixels) are all on the floor at x 7.9-10.2, y 7.9-10.2, 0.02-0.22 m up, round the edge of the shell's shadow from the sky spot. P_doll_husk_H2's 757 all look through a beam.
  - The check takes one shadow ray to each spot's centre; the viewer's shadows are soft (PCF), so a pixel near a shadow's edge can change without its one ray changing.
- `changed_views_colour.jpg` shows the 12 colour views that changed the most, with the pixels changed by more than 24 levels outlined in magenta. `pieces_changed.jpg` shows, for the views where at least 0.5% of the rays changed piece, which piece each of those rays sees now (C2c).

**The plate camera** (`plate_render_compare.json` and `.jpg`, `art_match_change.json`). Blender renders by today's builder: the kit before (its own render, made at step 8's export) against the kit after. The camera stands in the room's north-west (4.91, 18.40, 5.65 m) and looks south-east across it; P01-NE and the drawn roof over it are at the left of its frame, the sky hole at the top middle.
- Art match against the painting: **9.28 → 9.39** weighted ΔE (`plate_render_compare.json`; the scorecard reads the same). By the art match's surfaces (`art_match_change.json`, `make/art_match_change.py`):

  | Surface | Share of the frame | dE before → after | Its pixels changed by over 10 | Where those are |
  |---|---|---|---|---|
  | Sky hole | 3.0% | **4.33 → 5.62** (its mean L 45.0 → 42.6) | 8.4% | the top middle |
  | Roof | 19.4% | 6.06 → 6.31 | 3.5% | the top, across the frame |
  | North wall | 6.7% | 10.19 → 10.33 | 9.9% | the left sixth |
  | Bench | 2.1% | 18.02 → 18.17 | 0.06% | the left |
  | East wall | 22.2% | 5.90 → 5.96 | 2.4% | the left and middle |
  | R01 opening | 3.6% | 4.95 → 4.96 | 0.5% | the middle |
  | South wall | 6.0% | 10.95 → 10.92 | 0 | |
  | Floor, heap, outcrop, alcove | 37% | the same within 0.01 | 0 | |

  - Over the whole frame, the mean pixel change is ΔE 1.33, 6.3% of the pixels changed by more than 5 and 2.2% by more than 10.
  - The sky hole's surface accounts for most of the rise: its mean L fell by 2.4, nearly all of it (2.25) from its pixels that changed by more than 10. **The lit opening seen through the hole** (the frame's top 30%, L over 65; the shaft's sunlit far wall is the brightest surface there) shrank from 25,246 to 23,704 pixels (−6.1%); its box's left edge moved from x 640 to 668 px and its top edge from y 38 to 43 px. Over L 75: 16,784 → 15,849 (−5.6%).
  - What those pixels see, and what lights them (`lit_opening_traced.json`, `make/lit_opening_traced.py`: a ray through each pixel over L 65 in one render and not the other, into each kit, with each kit's daylight as the builder places it from kit.json's sky hole):
    - Of the 1,632 pixels over L 65 only before, 1,555 now see another point: 1,260 a point nearer the camera, 295 one farther. Over all 1,632, the point seen is 6.1 m nearer at the median; it is now the shell's near side, 3.35-4.71 m from the hole's axis and 6.9-7.4 m up (p10-p90), where before it was the shaft's far wall, 2.75-3.44 m from the axis and 7.3-9.0 m up. The builder's sky light is a disk over the hole: the points they saw before see 92% of it on average, the points they see now 17%.
    - 77 see the same point in both kits, and none of them lost more than a tenth of the shaft spot's light.
    - 90 pixels are over L 65 only after; 82 of them see the same point in both kits, with the same share of the sky light (0.42 → 0.44).
    - So the lit opening shrank because the shell's near side, which the draw left free beyond its 0.45 m hold round the opening, now stands in front of part of the shaft's lit far wall from this camera: 1,555 of the 1,632 pixels changed with the surface in front of them. The builder's daylight, placed 2 cm lower with the hole's top, could account at most for the other 77.
- Void share: 0.0018 → **0.0018**. Traced pixel by pixel (`plate_void_traced.json`, `make/plate_void_traced.py`: one ray through each pixel's centre of the same camera, in each kit): 131 void pixels (0.198%) in both kits, the same pixels; none is void in one kit only.
- Carried to step 38, which reshapes the sky hole, with the shell's moves (Side effects).

**Walking** (`route.json`, `route_change.png`, `headroom.json`).
- On the render walk grid, walkable 327.9 → 327.9 m² (5,246 → 5,247 cells) and reachable from the heap **307.1 → 324.6 m²** (4,914 → 5,194 cells).
- **280 cells (17.5 m²) became reachable**, at x 14.25-22.25, y 14.0-22.0, with their ground at 0.45-1.23 m (1.15 at the median): P01-NE's ledges at the foot of its faces. They are 0.769 times as high as before, so the flood's steps up onto them are now within its 0.55 m. None was lost.
- The ground moved by more than 1 cm on 582 cells (36.4 m², x 14.25-23.5, y 14.5-23.25), 581 of them on P01-NE.
- On the collision grid, reachable is 5,213 cells (325.8 m²) in both kits. Cells reachable on the collision grid and not on the render grid: 316 → **37**; on the render grid and not the collision grid: 17 → 18 (step 2's match, below).
- **The bench** (step 18's subject; `bench_reach.json`, `make/bench_reach.py`). Step 6 found the NE bench no longer reachable: its top, P01-NE's ledge along the north line (x 16.5-22.25, y 20.75-21.75), and its south step (x 20.25-20.75, y 14-16), had been reached only from P01-N's lip, which came down at step 6 (the note carried to step 18). Both are reachable again: the top's 92 cells (1 before, a floor cell), its ground now 1.08/1.17/1.20 m (p10/p50/p90; 1.40/1.52/1.57 before), and the step's 14 cells (0 before), at 0.82/0.85/0.90 m as before. The plan's bench is 0.5 m. The scorecard's `bench_NE` reads 0.53 m in both kits: the median ground of its zone (x 15-19.5, y 19.5-21.5), the floor included, all 144 cells of which are reachable now (83 before). Carried to step 18.
- **Headroom** (`make/headroom.py`: the lowest surface of any GLB over each walkable cell, the dressing too):
  - Reachable cells under 2.1 m: 73 → **75**. The two new ones, (18.38, 21.88) and (18.62, 21.88), are on P01-NE's ledge under its own overhang: 2.61 → 2.01 m and 2.63 → 2.02 m, the overhang and the ledge both scaled by 0.769 about the floor. They were walkable before but not reachable. Carried to step 96, the headroom step.
  - Over the 2,301 reachable cells whose headroom changed (1,302 of them lower), those two are the lowest. The lowest surface over 2,292 of them is the roof, over 6 P01-NE and over 3 P01-E.
  - Walkable cells under 2.1 m: 77 → 78: the two above came in, and (22.38, 18.88), at P01-NE's east face, left. Its ground read 1.49 m before, under rock with 1.88 m of headroom; after, the walk grid reads 5.14 m there, P01-NE's top (it counts the ground under an overhang only with 1.8 m of headroom), so the cell is no longer walkable. It was not reachable before.

## The earlier steps, checked again on this kit

**Step 1: "Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard)".**
- Every base colour is unchanged: 4096 px, and 8192 for the floor. The images of every changed GLB are byte-identical (`same_shape.json`; What else changed).
- Texel density against the 0% scorecard (`../../scorecard_baseline.json`) moved only on the two reshaped pieces (`scorecard_before.json`, `scorecard_after.json`):
  - **P01-NE:** 74 → 160 px/m (2.16×; 148 = 2.00× before this step). Its surface shrank from 494.3 to 419.8 m² with its height.
  - **P01-ROOF:** 49 → 94 px/m (**1.92×**; 95 = 1.94× before this step). The draw adds 25.0 m² (1,186.6 → 1,211.6 m²) under the same 4096 px map. Over the ceiling players see, the density is 96.0 px/m (97.5 before; `roof_texels.json`, What else changed), 1.96× the roof's 0% figure.
  - **The roof's whole-surface figure has been under 2× since step 6, and this step lowers it again.** By step: 98 px/m (2.00×) at steps 1-5, then 97 (step 6), 96 (step 7), 95 (step 8) and 94 now. Each wall step bends or draws the roof and adds surface under the same map; the texture itself is the same 4096 px map since step 1. Steps 6-8 carried this drift to step 51, the texel-density step, and their critics passed it. It is carried there again (Side effects).
  - **The other pieces:** unchanged since step 8, 1.97-2.30× (the dressing 7.64×). P01-C, P01-E, P01-NW, P01-SE and P01-SW read 1.97-1.99×: step 3 put back their full-density surfaces, up to 2.4% larger, under the same maps (carried by step 3 to step 51).

**Step 2: collision.** The collision check, run on this kit (`collision_check_after.json`, `plate01_collision_check.py`), gives:
- Every piece is closed and coherently oriented, with at most 2,496 triangles (`all_within_2500`).
- Each piece has 97.67-100% of its render surface within 0.10 m (the limit is 95%). P01-NE is at **99.09%** (99.77% at step 8), on 2,460 triangles (2,496), P01-ROOF at 99.67% (99.68%) and P01-DRESSING at 99.87% (99.87%). The other nine are as at step 8.
- The walk grid from collision matches the render walk grid within 5 cm on **98.42%** of the 5,194 reachable cells: 82 off, where 2% would allow 103 (step 8: 98.66% of 4,914, 66 off).
  - Cell by cell (`walk_match_cells.json`, `make/walk_match_cells.py`), 22 cells are off only after and 6 only before; 60 are off in both kits. All 22 lie round P01-NE's foot and ledges, at x 15.6-20.9, y 14.1-20.9, and the render ground moved under 19 of them:
    - 13 are among the 280 cells this step made reachable (P01-NE's ledges, Walking). On 12 the rebuilt collision reads the ground 0.06-0.93 m off the render's. On one, (20.875, 15.375), the render finds ground at 1.18 m under an overhang, and the collision, which closes the space under it, reads the rock's top at 7.51 m.
    - 7 are at P01-NE's foot, x 20.1-20.4, y 16.9-18.4, where the render's ground is rock just under the floor's level that came up with the rescale about z 0 (−0.12 to −0.09 m before, −0.09 to −0.07 m after), and the rebuilt collision reads −0.035 to −0.006 m.
    - 2 are floor cells in front of the ledges, (15.875, 20.625) and (19.375, 20.875), at 0.03 m on the render; the rebuilt collision's ledge reaches over them (0.42 and 1.11 m).
  - The 6 off only before are at P01-NE's foot and ledges too (x 16.9-20.6, y 17.4-20.6); the rebuilt collision reads them within 5 cm now.
  - The step 2 note carried to step 92 (the margin is thin) stands: 82 of 103 now (Side effects).
- Sealing (level rays at 0.5-2 m from the reachable cells; of those the render stops on a wall, the share the collision lets run on by 1 m or more): 0.00266 → 0.00265 (87 of 32,706 → 91 of 34,282).
- P01-NE, P01-ROOF and P01-DRESSING were rebuilt with step 2's method (`collision_report_after.json` `rebuilt`); the other nine were kept and measured again.

**Step 3: full density.** Every piece keeps its triangle count. P01-NE and P01-ROOF keep their triangles in file order (`same_shape.json` `triangles_before_after`), so LOD0 is still 100% of each source's triangles.

**Step 4: no pinholes.**
- `watertight_after.json`: every structural piece and every dressing mesh held to it is closed (`all_closed`), with no failures. P01-NE: 94,726 triangles, 0 open edges, 0 non-manifold edges, 0 winding flips, 0 positions within 0.1 mm of another, 0 degenerate triangles; its volume 259.7 → 199.7 m³ with its height. P01-ROOF: 0 on each, volume 454.9 → 435.6 m³. The husk mesh (doll husk H1): closed, as before. The only open dressing mesh is R1's hanging roots, double-sided traced strands, which step 4 does not hold to closed, as before. (`watertight_before.json` is step 8's `watertight_after.json`, byte-identical.)
- **The 144 views** (C4): no background pixel passes through a piece, before or after. Pinholes 9 → 2, between pieces.
- **The 200 more random views** (step 4's `extra_shots.json`; `trace_200_after.json`, `trace_200_compare.json`; C4 gives the views one by one):

  | The 200 views | Step 4 | Step 8 | This kit |
  |---|---|---|---|
  | Background pixels | 2,712,900 | 2,207,048 | **1,890,371** |
  | Background through a piece | 0 | 0 | **0** |
  | Pinholes | 100 | 100 | **97** |
  | of them through a piece | 0 | 0 | **0** |
  | at a surface edge | 1 | 1 | 1 |
  | between pieces | 99 | 99 | 96 |
  | Camera check: of 40,000 pixels, hitting a surface | 39,994 | 39,997 | 39,998 |

  The 6 new pinholes (55 px) are all sky seen through the sky hole; the 9 gone (45 px) were between the roof and P01-E or P01-NE, and one through the hole (C4, `pinholes_200_sky.json`).

**Step 5: smooth shading.**
- `normal_breaks_after.json`, `all_pass`: 0.635-1.894% of interior edges per piece break above 40°, and P01-DRESSING 0%. The limit is 2%. P01-NE: **1.866%** (2,652 → 2,651 of 142,089 edges). P01-ROOF: 1.870% (1.874% before). The other nine are as at step 8.
- **Step 5's close-ups for facets, C12, C18 and C19** (its acceptance: no facets in them, critic). Each frame of the kit before and after was compared, and every pixel changed by more than 24 levels traced into both kits (`earlier_views_changed.json`, `earlier_views_changed.jpg`, `make/earlier_views_changed.py`):
  - C12 and C19 are identical: the largest difference at any pixel is 0.
  - C18 changed by more than 24 levels on 18 pixels, in its top right corner (x 1256-1272, y 9-23), by 42 levels at most. All 18 see the roof in both kits, at (5.40-5.55, 20.05-20.12 m), 7.1-7.2 m up, a different point in each: the slide moved the ceiling there by 0.12 m east (What this step did, 2). All 636 of its pixels changed by more than 8 levels lie in its top strip (x 941-1279, y 0-103); the rest of C18, P01-W's south bulge, changed by 8 levels at most, the JPEG encoder's. `earlier_views_changed.jpg` shows the corner, before | after, three times as large.
- **P01-NE's shading measures**, step 8 → now (`../step_008/normal_breaks_after.json`, `normal_breaks_after.json`):
  - normal turn along an edge, p50/p90/p99: 4.31/24.27/59.71° → 4.36/23.84/59.81°;
  - off its creases: p90 14.94° → 14.66°; share above 20°, 5.43% → 5.07%;
  - breaks above 40° (the acceptance's measure): 1.866% → 1.866%;
  - its crease lines 715 → 688 and their length 549.0 → 509.8 m, with the face 0.77 times as tall; its hard edges 2,699 in both.
  - No edge off a crease breaks, in either kit (0 above 1°). Its normals were made again for the new shape: the vertex normal against its own triangle, p50/p90/p99, is 14.75/50.38/92.49° on the new shape, where the old normals drawn on the new shape would give 15.17/50.35/92.59° (`normals_fit.json`). The clay close-ups of C04, C05 and W27N (`closeup_C04.jpg`, `closeup_C05.jpg`, `closeup_W27N.jpg`) show P01-NE's shading after; whether it is free of facets is the critic's call, as at step 5.
- **P01-ROOF**, step 8 → now: off its creases p90 11.42° → 11.30°; no edge off a crease breaks; 2,697 hard edges in both kits (where they moved: What else changed).

**Step 6: P01-N.**
- P01-N.glb is byte-identical, and its stretch is 1.19997 in `kit.json`.
- **Its bend changed**: it now runs onto P01-NE's north arm, as the note carried from step 6 foresaw (What this step did, 2). At its face line the roof's underside is below the wall's top in all 113 columns (by at least 0.237 m; 0.308 m at step 8). It folds 16 roof triangles (32) and turns 32 over (40), none in the room and none within 0.6 m of it (`roof_draw_record.json` `P01-N`).
- **Step 6's measures over P01-N** (`leaks_*.json`, `sky_144_*.json`):
  - wall faces with no roof over them: 0 of 30 cells → **0 of 30**;
  - upward leak rays given to P01-N: 0 → **0** (and no level ray);
  - sky pixels in the walking views given to P01-N: 0 → **0**.
  - The roof meets 21 of its 30 cells within 0.25 m (23 before): 3 low cells in front of its face lost it with the slide, and 1 gained it (C2).
- **Its close-ups** (`earlier_views_changed.json`): C03 and W25N did not change (largest difference 1 and 0 levels). **C02** changed by more than 24 levels on 25,670 pixels (2.8%), all at its right (x 920-1280, y 0-499), where it looks past P01-N's east end at P01-NE:
  - by the piece each pixel's ray meets first, before → after: P01-NE → P01-NE 14,399; P01-NE → the roof 6,729 (P01-NE's top came down 1.67 m, and the roof is drawn down onto it); the roof → the roof 3,732; the dressing → the dressing 523; P01-NE → P01-N 159; and 128 others, 9 of them P01-N → P01-N;
  - so P01-N's surface in C02 changed on 168 pixels: 159 where the ray met P01-NE before, and 9 where it meets P01-N in both kits.
  - `earlier_views_changed.jpg` shows C02 after with those pixels outlined, and a crop of P01-NE's face in it, before | after, three times as large.
- So P01-N's strata, as step 6's critic judged them in these views, are unchanged, apart from those 168 pixels in C02.

**Step 7: P01-S.**
- P01-S.glb is byte-identical, and its stretch is 1.19990 in `kit.json`.
- No roof position south of y 8.0 m moved (the draw holds the roof there; `same_shape.json`, `roof_moves_by_part.json`), so the bend over P01-S is step 7's; its record is the same in both kits (`roof_draw_record.json` `P01-S`). Its folded (5) and turned-over (1,296) triangles are step 7's, which step 8 checked pixel by pixel.
- **Step 7's measures over P01-S:** wall faces with no roof over them 9 of 90 cells → **9 of 90** (0.1); upward leak rays 0 → **0**; sky pixels in the walking views 0 → **0**. The roof meets the same 24 cells within 0.25 m.
- **Its close-ups**, W12S, W16S and W17S: no pixel changed by more than 24 levels (the largest differences are 5, 21 and 15 levels; by more than 8, 0, 267 and 30 pixels).
- The step 7 critic's note (carried to step 12), P01-S's westmost 0.4 m in its bend's west fade, is as step 7 left it: no roof position south of y 8.0 m moved.

**Step 8: P01-W.**
- P01-W.glb was exported again and is not byte-identical, but nothing in it changed: no position moved, its normals and UVs are identical at every vertex and its images byte-identical; one tangent differs by 0.0001 (What else changed). Its stretch is 1.19991 in `kit.json`.
- **Its bend** is step 8's, run on the drawn roof. A few of its counts moved, by at most 30 vertices or triangles (What this step did, 2); its turned-over (111) and folded (34) triangles, its drop at the face and its face columns are as at step 8. West of x 4 m, 3,373 roof positions moved between the kits, by at most 5.26 mm, all of them positions the bend moved at step 8 (`roof_west_moves.json`).
- **Step 8's measures over P01-W:** wall faces with no roof over them 2 of 27 cells → **2 of 27** (0.074); upward leak rays 2 → **2** (and the 24 level rays through the west slot, the same rays: C3); sky pixels in the walking views 11,541 → **11,540**, in the same 11 views. The roof meets the same 11 cells within 0.25 m.
- **Its close-ups**, C19 and C20: C19 is identical; C20's largest difference is 9 levels, on 1 pixel over 8.
- The notes step 8 carried to step 10 (the bend's north fade over P01-NW, the west slot, the hard-edge budget) stand, and two are extended (Side effects).

## Side effects, and notes carried forward

`make/carry_notes9.py` adds each of these to `road.json` `carried`, for the step named.

1. **The sky hole's shell, and the daylight hung from it.** The draw holds the roof within 0.45 m of the opening, so the opening is the same (17.606 m²). The shell round it was not held: within 2.8 m of the hole's centre it moved by at most 47 mm, within 3.5 m by up to 0.40 m and within 4.5 m by up to 0.57 m (`hole_shell_moves.json`); the trace's lid went from 7.58 to 7.36 m. From the plate camera, the lit opening seen through the hole lost 6.1% of its pixels: 1,555 of the 1,632 that went dark see another point after this step, 1,260 of them a nearer one: the shell's near side, where they saw the shaft's lit far wall before (`lit_opening_traced.json`). The art match went from 9.28 to 9.39, its sky-hole surface from 4.33 to 5.62. `kit.json` `sky_hole.top`, which the builder takes from the roof's highest vertex within about 3.85 m of the centre, came down 2 cm (9.27 → 9.25 m), and the viewer's and the builder's daylight hang from it: 8 views that never see P01-NE or the moved roof changed by up to 102 levels on 113-2,539 pixels, every one of them in a spot's cone or looking through a beam: in 5 of them (P_F1, W13S, W14S, W15S, W18S) on the floor at x 7.9-10.2, y 7.9-10.2, round the edge of the shell's shadow from the sky spot (`never_views_light.json`). In the up views, the 407 background pixels U2 lost now see the shell (363 through their centre, the other 44 on part of the pixel: `gone_sky_traced.json`), and U1 and U6 have 24 new ones, sky through the hole at the shell's edge (`new_sky_traced.json`); in the 200 random views sky through the hole rose by 8,648 px in 21 views and fell by 4,243 in 11 (X166 0 → 453). Carried to **step 38**, which reshapes the sky hole from the plate camera: rebuild the shell with the opening, and decide whether the daylight should hang from a fixed sky position rather than from the roof's highest vertex.
2. **The ceiling's slide, and the room height at P01-E.** The draw moved the ceiling over the room's north-east east as a whole, by 0.39-1.42 m over x 10-22, y 16-22 (`roof_moves_by_part.json`), keeping its height within 9 cm per 2 m cell over x 2-18. Over a fixed floor cell 1.5 m or more in from the wall line, its height changed by 0.110/0.213/0.492 m (p50/p90/max) as its hollows slid past (`ceiling_slide_check.json`); the lowest there is 6.272 m (6.271 before). Inside the outline, 8 more floor cells have a ceiling under 6 m (21 against 13), at x 19.125-19.875, y 14.125-15.125, 0.03-0.48 m in from the line, 5.72-5.98 m (1 of them had no roof over it before): the rim brought down onto P01-E's face (the cut at y 15 reads 5.58 m at the plan line, where there was no roof before). Carried to **step 34** (ceiling at plan height).
3. **The ceiling's hollows moved with the slide.** Their shapes are kept, but they now stand up to 1.4 m further east over the room's north-east quarter (What this step did, 2). Carried to **step 39**: count its hollows on this kit, and compare them with the painting from the plate camera where they are now.
4. **The rim drawn onto P01-E's face.** On the rows where P01-E's face is the first wall met going east (y 11.03-16.38), rule 8 moves the roof's rim to 0.15 m past the face and does not drop it, because P01-E's top (4.36-7.54 m on the slot's cells) stands above the roof: at y 15 the rim meets the face at 5.39 m under a 7.51 m top (`sections_profile_after.txt`). P01-E's slot is closed (its 15 inner wall cells there have the roof over them now, 4.79-6.26 m up; 3 cells, all behind the plan line, have none), and its upward leak rays went 86 → 16. When P01-E comes to true proportions (its stretch is 1.44), its top comes down by about a sixth, and some of its tops will be below the rim drawn onto its face. Carried to **step 11**: put P01-E into the draw's walls (`plate01_roof_draw.WALLS`) so the rim drops onto its lowered top, and cut sections at y 11-16.5.
5. **The roof over and behind P01-NE's top** (C2c). The rim is drawn only to 0.15 m past P01-NE's faces, so the back of its top has no roof surface over it: 142 cells of 0.25 m, 1.36-3.78 m behind the plan line, out of sight from the room. Behind the north face 22 cells (5 cm) of roof are in open air (9 at x 14.0-14.2, y 22.6-22.7, between P01-N's and P01-NE's tops; 13 just past P01-NE's back face at x 21.8-22.2); the drawn rim's end lies in the hollows under the face's top edge on 120 cells (x 22.4-22.6, y 17.3-21.6, 4.65-5.38 m up), with rock above it; at x 16.6, from y 22.12 to the roof's edge at y 22.73, the roof's top surface now stands 0.30-1.62 m above P01-NE's top (5.29-5.50 m), where before it was inside the rock (P01-NE's top 6.87-7.15 m; `sections_profile_*.txt`); and the roof's south-east corner, past P01-E's back (x 23.1-23.8, y 10.0-11.4), is in open air on 243 cells (178 before; `roof_behind_ne.json`). Further south on that corner, at x 23.5-23.6, y 8.1-8.4, 7.3 m up, is where U5's 32 background pixels that are gone now end (25 through their centre: `gone_sky_traced.json`). 80 roof triangles are turned over by this step, all behind the north wall line (x 7.4-21.6, y 22.0-25.1), none within 0.6 m of the room, none seen from behind (`folds_seen.json`). Carried to **step 33** (the roof whole).
6. **The NE bench is reachable again** (`bench_reach.json`). Its top, P01-NE's ledge along the north line (x 16.5-22.25, y 20.75-21.75), unreachable since step 6, is reachable on all its 92 cells (before, only 1 of them, a floor cell at 0.03 m), at 1.08/1.17/1.20 m (p10/p50/p90; 1.40/1.52/1.57 m before); its south step (x 20.25-20.75, y 14-16) on all its 14, at 0.85 m. P01-NE's ledges inside the outline are 1.13 m at the median (1.45 before; `ne_faces_ledges.json`), and 280 cells at its foot and on its ledges became reachable (`route.json`). The plan's bench is 0.5 m; the scorecard's `bench_NE` reads 0.53 m in both kits, the median of its zone with the floor in it. Carried to **step 18** (the bench at plan height).
7. **The roof's hard-edge budget moved again** (`roof_hard_edges.json`). 646 edges are hard in one kit only (the budget is 2,697 in each); 55 more of the budget's edges than before lie within 3.5 m of the sky hole's centre, on the shell that moved. 5,185 roof corners that did not move turned by more than 0.1° (846 by more than 5°). All but 7 are within reach of a hard-edge change, a crease change or a moved position; the 7 are at one position, (14.51, 12.96, 8.22 m), on the shell, turned 1.97°, 3 edges from the nearest hard-edge change, where the creases found again from the files do not match the builder's record (7,068 → 6,972 crease edges recorded, 6,956 → 6,957 found). Carried to **step 10**, with step 8's note on the budget: decide whether to keep it by part of the roof, and record the creases the builder used so they can be checked.
8. **P01-NW, before its own step.** The slide moved the roof over P01-NW's east part (x 4-8, y 16-22) east by 0.05-0.23 m, and down 0.21 m at x 6-8, y 20-22: 5 more of P01-NW's inner wall cells meet the roof (42 → 47), and the rim measure along it reads 3.0 m (4.25). The other half of step 6's note, P01-N's bend fading out over x 7-10 m inside P01-NW's rock, is still to be answered, and step 8's notes on P01-W's north fade and the west slot stand. Carried to **step 10**: cut the sections on this kit, not step 8's.
9. **Texel density** (step 1, above). P01-ROOF reads 94 px/m (95 before), 1.92× its 0% value: the draw adds 25.0 m² under the same map. The ceiling players see is at 96.0 px/m (97.5), 1.96×. Where the rim was drawn onto P01-E's and P01-NE's faces, 265 of the ceiling's edges are stretched over 1.3× (21 triangles over 1.5×, within 1.26 m of the east line at x 17.8-19.9, y 14.6-18.8). P01-NE's vertical texture stretch is 1.054/1.162/1.270 (p25/p50/p75) on its wall faces, against its source's 0.896/0.978/1.056 (`texel_stretch_P01-NE.json`): the true-proportion scale leaves its texels drawn about 1.19 times as tall as in the source. Carried to **step 51**.
10. **The walking match** (step 2, above). 82 of the 5,194 reachable cells are off by more than 5 cm, where 103 are allowed (66 of 4,914 at step 8). The 22 new ones are all round P01-NE's foot and ledges (`walk_match_cells.json`): 13 became reachable at this step (on 12 the rebuilt collision reads the ground 0.06-0.93 m off the render's; at (20.875, 15.375) it closes the space under an overhang that the render walks under, 7.51 m against 1.18 m), 7 are at its foot, where the rock just under the floor came up with the rescale, and 2 are floor cells that the rebuilt collision's ledge reaches over. Carried to **step 92**, with step 2's note on the thin margin.
11. **Pinholes.** In the 144 views 2 are left (9 before): U5's 1 px between P01-SE and the roof, and W11W's 6 px at the P01-W | P01-NW seam. In the 200 random views 97 (100 at step 8): 6 are new, all sky through the sky hole (X097's 4 on the frame's top edge, X114's 1 px, X119's 5 px), and 9 are gone (`pinholes_200_sky.json`). Carried to **step 37**: the 6 new ones are sky through the hole by the trace's rule (its lid at 7.36 m), not gaps between pieces.
12. **The rim measure along P01-NE reads 8.5 m in both kits** (C2b): P01-NE's faces stand 0.86-3.28 m behind the plan line, past the 0.8 m the measure looks, so it measures the room's height over the ledges. The scorecard's median wall-top gap went 0.29 → 0.22 m. Carried to **step 35**, which should decide whether the measure follows a face set back from the line.
13. **The leak test's floor rule.** The seal reads 0.107 (41 of 383 inner wall cells with no roof over them), every one of them behind the plan line; with the floor taken only inside the outline, no wall cell has no roof over it (0 of 132, as before). One floor cell without roof is new, (14.625, 23.125), 1.86 m behind the line, at the back of P01-NE's north arm (`roof_seal_room.json`). Added to step 8's note for **step 32**.
14. **Headroom.** Reachable cells under 2.1 m: 73 → 75. The two new ones, (18.38, 21.88) and (18.62, 21.88), are on P01-NE's ledge under its own overhang, at 2.01 and 2.02 m: both came down by the same factor (`headroom.json`). Carried to **step 96**.
15. **The joints with P01-NE.** The scorecard's E | NE seam reads 2.2 m and N | NE 0.4 m in both kits: it measures the plan footprints, which this step does not move. Where P01-NE came down, the faces of P01-E and P01-N now show beside it in bands at its ledge's old height (`pieces_changed.jpg`: 12,241 rays of the 58 views that see P01-NE went from P01-NE to P01-E, 8,998 to P01-N; in C04 and W27N, a band at P01-N's east end). Carried to **step 23** (the E | NE seam) and **step 28** (no step in a wall face larger than 0.3 m at any seam).

## How to check

Run from the repository root, with `EV=DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_009`, `A=DarkCraft/area2/breakdown/plate01/Road_to_AAA`, `KB` the kit before (above) and `KA=DarkCraft/area2/breakdown/plate01/Map_Pieces/kit`. Each script's own docstring says what it measures.

**Pure numpy, seconds to a few minutes each:**
- `python3 $EV/make/texel_stretch.py $KB P01-NE` and `python3 $EV/make/texel_stretch.py $KA P01-NE` print the stretch. For a `KB` outside `Map_Pieces/`, give the source model as a third argument: `DarkCraft/area2/breakdown/plate01/Map_Pieces/tripo_in/tripo_convert_93c4a39c-de0e-4d89-b5f3-5216abf2b4df.glb`.
- `python3 $EV/make/same_shape9.py $KB $KA out.json`
- `python3 $EV/make/normals_fit.py $KB $KA out.json`
- `python3 $EV/make/roof_draw_record.py $KA out.json`
- `python3 $EV/make/wall_top_cover.py $KB $KA out.json`
- `python3 $EV/make/ne_faces_ledges.py $KB $KA out.json`
- `python3 $EV/make/roof_behind_ne.py $KB $KA out.json`
- `python3 $EV/make/seal_meets_changed.py $KB $KA out.json`
- `python3 $EV/make/roof_seal_room.py $KB $KA $EV/leaks_before.json $EV/leaks_after.json out.json out.png`
- `python3 $EV/make/ceiling_over_floor.py $KB $KA out.json`
- `python3 $EV/make/ceiling_slide_check.py $KB $KA out.json`
- `python3 $EV/make/roof_moves_by_part.py $KB $KA out.json`
- `python3 $EV/make/hole_shell_moves.py $KB $KA out.json`
- `python3 $EV/make/roof_west_moves.py K7 $KB $KA out.json`, where `K7` is the kit before step 8 (`git archive 1679300`, as `../step_008/EVIDENCE.md` gives it).
- `python3 $EV/make/roof_hard_edges.py $KB $KA out.json`
- `python3 $EV/make/roof_texels.py $KB $KA out.json`
- `python3 $EV/make/sections.py $KB $KA out.png y=15 y=16.5 y=18 y=20 y=21 x=15 x=16.6`
- `python3 $EV/make/sec_profile.py $KB > sections_profile_before.txt`, and the same with `$KA` for `sections_profile_after.txt`
- `python3 $EV/make/elevation9.py $KB $KA out.jpg out.json`
- `python3 $EV/make/headroom.py $KB $KA out.json`
- `python3 $EV/make/route_change.py $KB $KA outdir`
- `python3 $EV/make/bench_reach.py $KB $KA out.json`
- `python3 $EV/make/walk_match_cells.py $KB $KA out.json` makes each kit's collision walk grid again (a few minutes a kit). Given the collision check's output folders for the two kits as two more arguments, it also compares its grids with the check's own (`the_checks_own_collision_grids`; here they are the same on every cell).
- `python3 $EV/make/props9.py $KB $KA $KB/kit.json outdir`
- `python3 $EV/make/plate_render_compare.py $KB/renders $KA/renders out.json out.jpg`
- `python3 $EV/make/art_match_change.py $KB/renders/plate_camera.png $KA/renders/plate_camera.png out.json`
- `python3 $EV/make/trace200_compare.py $A/evidence/step_004/trace_200_more_views.json $A/evidence/step_008/trace_200_after.json $EV/trace_200_after.json out.json`
- `python3 $EV/make/pinholes_200_sky.py $KB $KA $A/evidence/step_008/trace_200_after.json $EV/trace_200_after.json $A/evidence/step_008/masks_200_after.npz $EV/masks_200_after.npz $A/evidence/step_004/extra_shots.json out.json`
- `python3 $EV/make/carry_notes9.py --dry` prints the notes without writing them.

**Background pixels by piece and the trace:**
- `python3 $EV/make/sky_by_piece.py $EV/masks_144_after.npz $A/audit/shots.json $EV/leaks_after.json $KA out.json`. With `masks_144_before.npz`, `leaks_before.json` and `$KB` it gives the before figures.
- The traces: `python3 DarkCraft/area2/tools/breakdown/plate01_pinhole_trace.py $EV/masks_144_after.npz $A/audit/shots.json out.json --all-pixels --check 400 --kit-only --kit $KA`, and for the 200 views `... $EV/masks_200_after.npz $A/evidence/step_004/extra_shots.json out.json --all-pixels --check 200 --kit-only --kit $KA`. The masks are in the repository; the captures are not.

**Ray tests with mathutils** (the bpy module, with no Blender scene or window; run one at a time). The ones that cast from a view's camera start each ray at the viewer's near plane, 0.05 m along the view axis, as the viewer clips and `plate01_pinhole_trace.py` counts.
- `python3 $EV/make/ne_views.py $KB $KA out.json`
- `python3 $EV/make/folds_seen9.py $KB $KA out.json`
- `python3 $EV/make/leaks_same_origins.py $KB $KA out.json`
- `python3 $EV/make/backfaces_in_view.py $KB $KA out.json` (a ray every 2nd pixel of the 144 views, in each kit)
- `python3 $EV/make/plate_void_traced.py $KB $KA out.json out.png`
- `python3 $EV/make/lit_opening_traced.py $KB $KA out.json`
- `python3 $EV/make/frames_why.py $KB $KA $EV/frames_changed.json out.json`
- `python3 $EV/make/new_sky_traced.py $KB $KA $EV/masks_144_before.npz $EV/masks_144_after.npz $A/audit/shots.json $EV/leaks_after.json out.json`
- `python3 $EV/make/gone_sky_traced.py $KA $EV/masks_144_before.npz $EV/masks_144_after.npz $A/audit/shots.json out.json`
- Three need the colour captures (not in the repository; see Captures), as `CAPB` (step 8's `after_std` set) and `CAPA` (this step's `after_std`):
  - `python3 $EV/make/strata_in_view.py $KB $KA CAPB CAPA outdir VIEW ...`, with the 58 views of `ne_views.json` `views_taken` in that order (named none, it takes only the sheets' views). It draws sheets for the views in `STRATA_SHEETS` (default `C04,C05,W27N`);
  - `python3 $EV/make/never_views_light.py $KB $KA CAPB CAPA $A/audit/shots.json $EV/frames_why.json $EV/frames_changed.json out.json`;
  - `python3 $EV/make/earlier_views_changed.py $KB $KA CAPB CAPA $A/audit/shots.json out.json out.jpg`.

**The scorecard:** `python3 DarkCraft/area2/tools/breakdown/plate01_road.py scorecard out.json`, on the repository's kit. `scorecard_before.json` is step 8's own scorecard, byte-identical to `../step_008/scorecard_after.json`.

**The leak test:** `python3 DarkCraft/area2/tools/breakdown/plate01_kit_leaks.py`. It writes `Map_Pieces/kit/leaks.json` and the two maps in `Map_Pieces/kit/renders/` for the repository's kit (a bpy script, about 2 minutes). `leaks_before.json` is step 8's `leaks_after.json`; `leaks_after.json` is this kit's own `leaks.json` (both byte-identical).

**The collision check:** `python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py outdir`, on the repository's kit (`collision_check_after.json`; its walking part takes about 3 minutes). The collision builder's own reports are `collision_report_before.json` (step 8's `collision_report_after.json`, byte-identical) and `collision_report_after.json`.

**Captures:** `make/captures_step9.sh` (the viewer, `plate01_view_capture.js`, in Chromium; its header lists the settings). The logs are `logs/captures_after.log` and, for this step's clay set of the kit before, `logs/captures_before.log`; the kit before's colour and kit-only captures are step 8's (`../step_008/logs/captures_after.log`). `make/sheets9.py` makes the picture sheets from them: `python3 $EV/make/sheets9.py CAP outdir W27N,C04,C05,W27E,P_W1,W23N,C06,P_C1 W23N,C06`, where `CAP` holds `before_std` (step 8's `after_std`), `after_std`, `before_clay` and `after_clay`.

## Files

| File | What it is |
|---|---|
| `kit_sha1_before.txt`, `kit_sha1_after.txt` | The two kits' SHA-1 lists (before: byte-identical to `../step_008/kit_sha1_after.txt`) |
| `roof_draw_record.json` | The builder's record of the rescale, the bends, the draw and the props kept on the rock (from `kit.json`; `make/roof_draw_record.py`) |
| `same_shape.json` | What changed in each GLB (`make/same_shape9.py`) |
| `normals_fit.json` | How well the shading normals of P01-NE and P01-ROOF fit their triangles, before and after (`make/normals_fit.py`) |
| `texel_stretch_P01-NE.json` | P01-NE's vertical texture stretch, before, after and source (C5) |
| `ne_views.json` | Which views look at P01-NE (`make/ne_views.py`) |
| `strata_in_view.json`, `strata_C04.jpg`, `strata_C05.jpg`, `strata_W27N.jpg`, `pieces_changed.jpg` | The stretch where the camera sees P01-NE, and which piece each ray sees, in both kits (`make/strata_in_view.py`) |
| `closeup_C04.jpg`, `closeup_C05.jpg`, `closeup_W27N.jpg` | The plan's three views for this step at full size: colour and clay, before and after |
| `closeup_W23N.jpg`, `closeup_C06.jpg` | Two more views of P01-NE, the same way |
| `ne_colour.jpg`, `ne_clay.jpg` | The views where P01-NE fills the most of the frame, and V_plate, before and after |
| `elevation_P01-NE.jpg`, `elevation_P01-NE.json` | P01-NE's two arms drawn flat, before and after, and the streak measure (`make/elevation9.py`) |
| `ne_faces_ledges.json` | P01-NE's faces and ledges on the 0.25 m grid, before and after (`make/ne_faces_ledges.py`) |
| `wall_top_cover.json` | The roof over every cell of P01-NE's top (`make/wall_top_cover.py`, C2) |
| `roof_behind_ne.json` | The roof behind and over P01-NE's top: cells with no roof behind its faces, roof in open air, its corners (`make/roof_behind_ne.py`, C2c) |
| `seal_meets_changed.json` | Which of the leak test's inner wall cells changed between "the roof meets the wall" and not, piece by piece (`make/seal_meets_changed.py`) |
| `roof_seal_room.json`, `roof_seal_room.png` | The leak test's roof seal made again cell by cell, and with the floor taken only inside the room (`make/roof_seal_room.py`) |
| `sections.png`, `sections_profile_before.txt`, `sections_profile_after.txt` | Seven vertical cuts across P01-NE and the roof, and the roof's underside along them (`make/sections.py`, `make/sec_profile.py`) |
| `ceiling_over_floor.json` | The builder's ceiling over the floor, made again and split at the plan outline (`make/ceiling_over_floor.py`) |
| `ceiling_slide_check.json` | The ceiling's height over fixed floor cells, before and after the slide (`make/ceiling_slide_check.py`) |
| `roof_moves_by_part.json` | How far the roof moved, by part and per 2 m cell of the plan, and how much the ceiling's edges and triangles are stretched (`make/roof_moves_by_part.py`) |
| `hole_shell_moves.json` | How far the draw moved the roof's shell round the sky hole, within 2.8, 3.5 and 4.5 m of its centre (`make/hole_shell_moves.py`) |
| `roof_west_moves.json` | The roof's moves where the draw holds it (west of x 4 m, south of y 8 m, near the sky hole), and why they are there, against the kits of steps 7 and 8 (`make/roof_west_moves.py`) |
| `roof_hard_edges.json` | The roof's hard edges in each file, and why its normals turned where it did not move (`make/roof_hard_edges.py`) |
| `roof_texels.json` | The roof's texel density by where its triangles are and which way they face (`make/roof_texels.py`) |
| `folds_seen.json` | Whether any view sees a folded or turned-over roof triangle (`make/folds_seen9.py`) |
| `leaks_before.json`, `leaks_after.json`, `leaks_over_map_before.png`, `leaks_over_map_after.png`, `roof_seal_map_before.png`, `roof_seal_map_after.png` | The leak test on each kit (C2, C3) |
| `leaks_same_origins.json` | The leak rays from the same points in both kits (`make/leaks_same_origins.py`) |
| `sky_144_before.json`, `sky_144_after.json` | Background pixels by piece in the 144 views (C4). The before file gives the same figures as `../step_008/sky_144_after.json`, made again by this step's copy of `sky_by_piece.py` from the same masks and leak file |
| `new_sky_traced.json`, `gone_sky_traced.json` | The background pixels new and gone after this step, traced into the kits (`make/new_sky_traced.py`, `make/gone_sky_traced.py`) |
| `masks_144_before.npz`, `masks_144_after.npz`, `masks_200_after.npz` | The kit-only magenta masks of the captures (before: byte-identical to step 8's `masks_144_after.npz`) |
| `trace_144_before.json`, `trace_144_after.json`, `trace_200_after.json` | The gap trace of every background pixel (before: byte-identical to step 8's `trace_144_after.json`) |
| `trace_200_compare.json` | The 200 views' trace against the same views at steps 4 and 8 (`make/trace200_compare.py`) |
| `pinholes_200_sky.json` | The 200 views' new and gone pinholes, and whether each is sky through the sky hole (`make/pinholes_200_sky.py`) |
| `frames_changed.json`, `changed_views_colour.jpg` | Per view, the share of the frame that changed (`make/sheets9.py`) |
| `frames_why.json` | Per view, the share of its rays on P01-NE or the moved roof, against the share of its frame that changed (`make/frames_why.py`) |
| `never_views_light.json` | The views that never see P01-NE or the moved roof, and why their frames changed: the daylight (`make/never_views_light.py`) |
| `earlier_views_changed.json`, `earlier_views_changed.jpg` | The views steps 5-8 were judged on, before and after, with every pixel changed by more than 24 levels traced (`make/earlier_views_changed.py`) |
| `backfaces_in_view.json` | Where each view sees a triangle from behind, before and after (`make/backfaces_in_view.py`) |
| `plate_render_compare.json`, `plate_render_compare.jpg` | The plate camera, before and after, by the same builder (`make/plate_render_compare.py`) |
| `plate_void_traced.json`, `plate_void_traced.png` | The plate camera's void, traced pixel by pixel in both kits (`make/plate_void_traced.py`) |
| `lit_opening_traced.json` | The lit opening seen through the sky hole from the plate camera, traced in both kits (`make/lit_opening_traced.py`) |
| `art_match_change.json` | Where the plate camera's render changed, by the art match's surfaces (`make/art_match_change.py`) |
| `scorecard_before.json`, `scorecard_after.json` | The road's scorecard (before: byte-identical to step 8's) |
| `watertight_before.json`, `watertight_after.json` | Every mesh closed (before: byte-identical to step 8's `watertight_after.json`) |
| `normal_breaks_after.json` | Step 5's shading measure on this kit |
| `collision_report_before.json`, `collision_report_after.json`, `collision_check_after.json` | The collision builder's reports and the independent check |
| `walk_match_cells.json` | Step 2's walking match cell by cell, in both kits (`make/walk_match_cells.py`) |
| `route.json`, `route_change.png`, `headroom.json` | Walking and headroom, before and after (`make/route_change.py`, `make/headroom.py`) |
| `bench_reach.json` | Step 6's NE bench and the scorecard's bench zone, reachable cells and ground in both kits (`make/bench_reach.py`) |
| `props_contact.json`, `props_moves.json` | The props' contacts, and why each moved prop moved (`make/props9.py`) |
| `make/` | Every script named above, the capture script and `carry_notes9.py` |
| `logs/` | The builder's export, collision rebuild and report; the leak test, collision check, scorecard, captures, kit checks and every script's run; and the scratch prototypes that were not kept (`prototype_*.log`; What this step did) |

