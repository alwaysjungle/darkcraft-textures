# Plate 01 · the road to triple-A

**6%** `███░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░`

0% is the level as it stood at the audit, not AAA. 100% is full AAA quality. Each step is 1%: one real fix with an acceptance test.

A step counts only when a **blind critic** passes it. The critic is a fresh reviewer for every step: it sees the goal, the acceptance test and the evidence, but never how the work was done or what the builder thinks of it. If it fails the step, the road stays at that percent until the fix is real. See `CRITIC.md`.

**Next:** step 7, P01-S at true proportions.

The plan is plan v3 (`PLAN_v3.md`): every step is done here with the assets you gave, and the decisions are recorded there.

## Where the road starts (0%)

| Measure | At 0% | AAA target |
|---|---|---|
| Wall faces with no roof over them | 21% | 0% |
| Leak rays (level / upward, other than the sky hole) | 225 / 396 | 0 / 0 |
| Worst seam disagreement | 6.7 m | at most 0.5 m |
| Bench, R01 lip, heap top (plan 0.5, 0.3, 1.2 m) | 0.85, 0.55, 0.8 m | plan heights |
| Wall texel density | 68-98 px/m | at least 512 px/m |
| Wall height-to-width scale | up to 1.94 | at most 1.2 |
| Plate camera against the art (region-weighted delta-E) | 11.27 | at most 6 |
| Collision, LODs, lightmap UVs, navmesh | none | all |

## Carried forward from critics

- **For step 78** (from step 1): The roots' bark colour map now ships at 4K but cannot show until its missing UV set is fixed; until then it costs about 85 MB of GPU memory for nothing.
- **For step 68** (from step 1): Uncompressed GPU texture memory doubled to about 2.2 GB, and the floor colour map is 8K (low-end GPUs and three.js r128 downscale it). The texture budget must allow for both.
- **For step 100** (from step 1): The archived Level Kit ZIP under DarkCraft/complete levels/ still holds the 0% GLBs; refresh it at sign-off (or sooner).
- (from step 1) Evidence notes must state the image region they measured (screen_detail.json did not).
- **For step 3** (from step 2): walk_grid.json is stale against the shipped render GLBs (only 95.3% of reachable cells agree within 1 cm). Regenerate it from the pieces when they are next exported.
- **For step 18** (from step 2): On the collision grid the scorecard's bench_NE zone median reads 0.50 m against 0.85 m on the render grid: an artefact of the median of a two-height zone (2 cells differ). Measure plan heights on the render meshes, not on collision.
- **For step 92** (from step 2): The walk-grid margin is thin (79 cells off where 103 are allowed). 38 cells are reachable only on the collision grid, mostly collision ledges at 0.7-1.5 m on wall feet where the render reads a wall top (near x 14.1 y 9.0, x 21.7 y 10.1, x 22.1 y 16.4); counting them would give 97.8-98.0%. 14 reachable render cells are blocked on collision (e.g. x 13.6-14.1, y 3.4-6.6). When the collision is rebuilt, check the cells reachable on the collision grid as well (and again at step 96).
- **For step 92** (from step 2): The collision GLBs are in world space with no node transform, while the render GLBs carry a node translation: engine import must not parent a collision mesh under its render piece's transform. Give both the same transform, or say so plainly in the kit README.
- **For step 4** (from step 3): After step 3 the gap test finds 9 pinholes in 9 of the 144 views (C11, U5, U6, W08N, W10W, W11E, W11N, W18E, W26E), down from 3,118 in 140. Several sit on the frame's top or bottom row, so some may be blobs the frame cuts off; find each crack by casting a ray through its pixel.
- **For step 5** (from step 3): The exported normals are not the sources' own: they differ from the source GLBs' normals by 1.5-3.5 deg at the median and 20-48 deg at p99 (critic, step 3).
- **For step 51** (from step 3): Texel density is now measured on the full-density surfaces, which are up to 2.4% larger than the 30k ones (the relief came back). Against the 0% scorecard, 7 pieces read 1.96-1.99x and the scorecard walls dropped 1-3 px/m with the textures unchanged. Measure the 512 px/m target on the full-density meshes.
- **For step 35** (from step 3): The median wall-top gap reads 0.10 m on the full-density pieces (0.08 m on the 30k pieces), so 'at most 0.1 m' is met only at the limit today.
- **For step 57** (from step 3): The scorecard's art_match reads the Blender render renders/plate_camera.png from c29ff89, made before step 1, so it has not shown any change since. Re-render the plate camera (or measure the viewer's plate capture) before any colour step is judged: the 'now' figures in steps 57, 64, 91 and 98 come from that old render.
- (from step 3) Criteria that say 'unchanged' or set a delta-E must name the measure (per pixel, by plan surface, or frame mean) and the region. At step 3 the plate view moved 1.90 per pixel but 0.26 by plan surface; the critic judged on the plan-surface measure.
- **For step 31** (from step 4): The standard gap test (the viewer's sky meshes and mini-map shown) misses empty background: where the light-shaft cones add light to it (W20E: 13,731 px), under the sky card, and under the mini-map (U5: 10,497 px). Count gaps on captures made with KIT_ONLY=1 (plate01_view_capture.js), by ray (plate01_pinhole_trace.py --kit-only).
- **For step 35** (from step 4): The standard gap test (the viewer's sky meshes and mini-map shown) misses empty background: where the light-shaft cones add light to it (W20E: 13,731 px), under the sky card, and under the mini-map (U5: 10,497 px). Count gaps on captures made with KIT_ONLY=1 (plate01_view_capture.js), by ray (plate01_pinhole_trace.py --kit-only).
- **For step 37** (from step 4): The standard gap test (the viewer's sky meshes and mini-map shown) misses empty background: where the light-shaft cones add light to it (W20E: 13,731 px), under the sky card, and under the mini-map (U5: 10,497 px). Count gaps on captures made with KIT_ONLY=1 (plate01_view_capture.js), by ray (plate01_pinhole_trace.py --kit-only).
- **For step 37** (from step 4): Count the sky hole by the lid in the roof's rock, as plate01_pinhole_trace.py does: the horizontal slice where rock rings the hole most thickly (7.58 m after step 3, ring at least 3.38 m wide); a ray that hits nothing is sky when it crosses that height inside the ring. Not kit.json's circle (the hole reaches 2.99 m from its centre; its radius is 2.35 m), and not the roof's outline from above (rays that come in over the roof's outer edge end above the roof inside it: 6,469 px in U3).
- **For step 30** (from step 4): The west slot shows empty background in 9 west-facing audit views (W16W, W17W, W19W, W20W, W21W, W22W, W23W, W26W, W27W): 2,035 background px have rays that leave the kit westward below 4 m (leak_geography.json). They cross x = 3.0 m at y 15.45-16.38 m, 2.77-3.61 m up, and x = 2.5 m at y 15.56-16.27 m, 2.91-3.67 m up: lower than the 4.5-5.1 m where leaks.json's level rays (cast at 1, 2.5 and 4.5 m only) met the slot. Close it over its full height, and check it with these views as well as the level rays.
- **For step 78** (from step 4): The hanging-root strands are thinner than a pixel at walking distance: in step 4's 200 random views, 895 background pixels have a ray that hits a strand within half a pixel of its edge. They will shimmer; give the strands a minimum on-screen width, or cards with coverage.
- **For step 93** (from step 4): Decimate only welded meshes (the builder's --budget path welds first since step 4) and run plate01_kit_watertight.py on every LOD: decimating P01-N's source split at its UV seams left 10,069 open edges, welded first 0.
- **For step 37** (from step 4): Count step 4's 200 random views too (evidence/step_004: extra_shots.json, kit-only masks masks_200_more_views.npz), not only the 144 audit views: after step 4 they show 18 pinhole-sized blobs (92 px) of empty background outside the sky hole in 15 views (X013, X021, X028, X055, X086, X090, X098, X109, X112, X133, X142, X167, X174, X176, X185), e.g. X086 and X098, which the step 4 critic placed at the W|NW joint (after_critic_pinholes_outside_sky_hole_200_views.json).
- **For step 34** (from step 4): The sky-hole test finds the lid as the horizontal slice where the roof's rock rings the hole most thickly (7.58 m after step 3, ring at least 3.38 m wide). Reshaping the dome round the hole (this step, and steps 33 to 38) can remove every such slice; plate01_pinhole_trace.py then finds no lid and counts all sky as gaps. After each roof change, check that sky_hole.lid_height_m in its report is set and the ring is still closed.
- **For step 50** (from step 4): P01-E, NE, S, SW and W each carry one or two extra closed micro-shells from their sources (4 to 8 triangles, a few mm to 6.5 cm across, nearly zero volume), so they are not strictly one surface (step 4 critic). Remove them.
- **For step 50** (from step 5): Sharp points one vertex normal cannot follow: after step 5, 2,864 corners of triangles over 100 cm² carry a normal more than 45° from their own triangle's plane (2,133 of them off the creases; 1,208 were that far already with their own faces' angle-weighted mean, before any averaging), most on P01-SE (669), P01-SW (498), P01-ROOF (382), P01-NW (374) (evidence/step_005/side_wedges.json). They shade as soft rounding where the surface has a point, or a fold shorter than the crease finder's 0.4 m. Where corners are refined, re-export and re-measure them with evidence/step_005/make/side_wedges.py and plate01_normal_breaks.py.
- **For step 65** (from step 5): Since step 5 the GLBs carry MikkTSpace tangents (made perpendicular to their normals by plate01_glb_tangents.py) and shading normals made from the kit's own geometry, no longer the sources' own, while the normal maps were made for the sources' normals. The maps are nearly flat (tilt from straight out of the surface p50 0.3-0.7°, p90 1.2-4.6°, p99 4-34.5° by piece; evidence/step_005/normal_map_flatness.json), so their effect is small, but check their handedness and seams against the step 5 normals and tangents.
- **For step 93** (from step 5): Give every LOD its own shading normals with plate01_creases.shade (creases found on the LOD itself, hard edges within 1.9% of its interior edges, a side's normals never averaged with a shared one), then MikkTSpace tangents and plate01_glb_tangents.fix, and check each LOD with plate01_normal_breaks.py (at most 2% of interior edges with a normal break above 40°). Decimation moves the crease edges, so the full-density normals cannot be carried over as they are.
- **For step 97** (from step 5): Separate mesh vertices at one position that match in every attribute: up to 8.5% of a piece's vertices (P01-S: 5,295 of 62,236; evidence/step_005/watertight_after.json, duplicate_vertices). They draw as one vertex; merge them at export to save that many.
- **For step 41** (from step 5): P01-C, the heap, is the most crumpled piece: its neighbouring faces meet at 15.82° at the median (the other pieces 2.66-11.36°), and after step 5's two passes of averaging 15.9% of its edges off the creases still turn the shading normal more than 20° (the other pieces 1.7%-5.6%; evidence/step_005/normal_breaks_after.json). Step 41 reshapes it, and the builder re-shades it on export (plate01_creases.shade): re-measure it with plate01_normal_breaks.py and look at it in clay (plate01_view_capture.js with CLAY=1).
- **For step 81** (from step 5): Seat the coded props. Step 5 kept every gap as it found it (exact gaps, triangle to triangle: evidence/step_005/props_contact.json, plate01_mesh_gap.py): 5 of the 10 fungus caps stand off the rock by more than 1 cm (F1 cap 358 mm, F2 cap.003 52 mm, F1 cap.003 27 mm, F1 cap.001 24 mm, F1 cap.002 13 mm; the other 5 within 6.7 mm); the 14 brass pegs sit 8.0 mm off the clay posts that hold them; the 12 candle stubs stand 2.0-5.8 mm above the rock. The flames touch their candles and the brass wires their pegs (gap 0 mm). Re-measure with evidence/step_005/make/props_contact.py (it takes the kit before and after).
- **For step 65** (from step 5): Dark specks at the bottom of concave folds, in two of C19's crevices (step 5 critic, try 1; evidence/step_005/crevice_specks.jpg rows 1-2). They are corners whose smoothed normal faces more than 90 deg from their own triangle, so they are shaded as lit from behind (0.24-2.30% of corners per piece; evidence/step_005/tables.md T2b). Under step 65's moving light, look at those crevices; a fix that turns such normals toward their triangles must not darken smooth surfaces, as step 5's guard did (it turned normals by up to 172.6 deg and re-shaded 1.4-9.3% of each piece's surface; guard_change.jpg).
- **For step 50** (from step 5): Hard crease runs are short: median 0.28-0.56 m by piece, and 8-32% of the hard edges sit in runs under 0.4 m (step 5 critic, try 1), so a crisp line can stop in a short kink where its run ends. plate01_creases.pick_hard spends the 1.9% hard-edge budget position by position; where corners and silhouettes are refined, prefer whole runs, and re-measure with plate01_normal_breaks.py (at most 2% of interior edges with a break above 40 deg).
- **For step 51** (from step 5): Faint polygonal tonal contours on the large near triangles under C18's boulder (P01-W; seen under contrast stretch; step 5 critic, try 1): the shading normals are interpolated across large triangles there (the wedge under the boulder: its two largest are 255.7 and 128.5 cm2; evidence/step_005/side_wedges.json). The detail layer and the 4K normal maps this step adds should carry the surface between the vertices; look at C18 in clay (plate01_view_capture.js with CLAY=1) after it.
- **For step 50** (from step 5): The coded props' rounds have few sides: the brass wires 6, the brass pegs 8, the candle stubs 16 (evidence/step_005 T6). Step 5 shades them smooth, so each reads as one rounded tone, but their outlines are still polygons of those sides (props_crops.jpg). Where step 50 refines curved silhouettes, give them enough sides that no corner shows in the close-ups, and keep their rims rounded and their contacts (plate01_prop_shading.py; re-measure with evidence/step_005/make/props_shading.py and props_contact.py).
- **For step 82** (from step 5): plate01_road.py piece_stats counts P01-DRESSING as stored: each mesh once, without its node's transform. So the scorecard's dressing triangles (55,074) leave out the second husk, which shares the first one's mesh (83,582 triangles are drawn: 67 mesh instances of 66 meshes, normal_breaks_after.json), and its area (12.4 m2; drawn 26.0 m2, evidence/step_005/dressing_area.json) leaves out the husk's node scale and the second husk (the husk mesh is 1.18 m2 stored, 14.752 m2 drawn), so its texel density is not the drawn one either. Count the budget as drawn.
- **For step 18** (from step 6): The NE bench is not reachable on the render walk grid since step 6. Its top (1.4-1.6 m, x 16.5-22.25, y 20.75-21.75) and its 0.83-0.97 m south step (x 20.25-20.75, y 14-16) were reached only from P01-N's lip, which the stretch had lifted to 1.0-1.2 m; at true proportions the lip is 0.58-0.76 m, a 0.8 m step below the bench (evidence/step_006/route_change.png, route.json). The scorecard's reachable area fell from 323.6 to 306.1 m2. On the collision grid the bench is still reachable, up a ramp that P01-NE's simplified collision (step 2's) makes at the bench's front edge (x 17.1-17.6, y 20.6: collision 0.59 and 0.99 m where the render reads 0.97 and 1.23 m). With the bench at the plan's 0.5 m it should be reachable from the floor again: check reachable_from_heap_m2, and the cells reachable on the collision grid after P01-NE's collision is rebuilt.
- **For step 18** (from step 6): Since step 6 the scorecard's 'bench_NE (plan 0.5)' reads 0.53 m (0.86 before), but the bench did not move: the zone (x 15-19.5, y 19.5-21.5) is a median over the floor, P01-N's lip (lowered from about 1.0 to 0.6 m) and the bench top (1.4-1.6 m). Measure the bench top itself along its run, not the zone's median.
- **For step 9** (from step 6): The roof's rim bend over P01-N (plate01_roof_bend.py) fades out over 3 m past P01-N's ends: x 15.65-18.65 m over P01-NE, where the bent rim reaches down to about 3.8 m at or inside P01-NE's upper face (evidence/step_006/sections.png, x 15.0 and 16.6), and x 7-10 m inside P01-NW's rock. When P01-NE (and at step 10 P01-NW) comes to true proportions, the bend onto it takes over its stretch of the rim: check the sections there and which piece each pixel of its views sees (make/strata_in_view.py reports every change of piece between the kits).
- **For step 30** (from step 6): The leak test casts from the kit's own walkable points (ground under 0.7 m on a 1.5 m grid). After step 6 there are 120 (117 before): three are on P01-N's lowered lip (x 15, y 16.5, y 18, y 19.5). Their 9 level rays leave through the west slot (x 2.36-3.03, y 16.06-17.39, cast at 5.12-5.16 m), so level leak rays read 232; from the same 117 points the kit lets out the same 223 rays, ray for ray (evidence/step_006/leaks_same_origins.json).
- **For step 33** (from step 6): Seen from outside (V_aerial), the roof's top dips along its north edge since step 6: the bend moves the rim's whole thickness down behind P01-N, so the roof's outline there drops to the wall tops (evidence/step_006/aerial_north_edge.jpg). No walking view sees it. When the roof is made whole, give its top a clean edge there (and over each wall the later steps bend the rim onto).
- **For step 51** (from step 6): P01-ROOF's texel density reads 97 px/m after step 6 (98 before): the bend adds 21.7 m2 of surface (1112.2 to 1133.9 m2) under the same 4096 px map, so it is 1.98x its 0% value. Each wall step bends more of the rim.
- **For step 13** (from step 6): The kit's doc renders renders/top_raw.png, aerial_no_roof.png, exploded_roof_lifted.png, walk_N01_to_R01.png, walk_R01_to_N01.png and before_after_roof_seat.jpg (four of them on the kit's sheet, Plate01_Tripo_Kit_Sheet.jpg) were last rendered at commit c29ff89, before road step 1: they show every wall raised to the roof, the pieces before their full density and the shading before step 5. The builder re-renders only the plate camera on an --export-only build; the others need a full build (about 25 min of Cycles). Once every wall is at true proportions, re-render them and run plate01_kit_report.py (the kit README lists the commit each render was made at).
- **For step 96** (from step 6): Headroom since step 6 (evidence/step_006/headroom.json, make/headroom.py: the lowest surface of any GLB over each walkable cell): over the 221 reachable cells whose headroom changed, the lowest structural surface is 2.6 m above the floor at x 12.62, y 21.62 (4.21 m before), under P01-N's own overhang, which came down with the wall (headroom after over before 0.617 where P01-N is the lowest surface, its height scale's ratio). Each wall the later steps take to true proportions brings its overhangs down the same way: re-run make/headroom.py at each, and check 2.1 m under the overhangs here.
- **For step 57** (from step 6): From step 6 the builder re-renders renders/plate_camera.png (and its void render) on every export, so the scorecard's art_match reads the kit as it is (weighted delta-E 9.25; the kit before step 6, rendered by the same builder, 9.54; the old c29ff89 render read 11.27).

## Plan revisions

Steps whose work or acceptance changed after plan v3 was written. The old text is kept here, and the evidence for the step that made the change shows it to that step's critic.

- **Step 4, No pinholes** (changed at step 4, 2026-12-03). After step 3 every full-density piece was already closed, so there was nothing left to weld. The 9 specks left (49 px in 9 of the 144 views) were traced by ray: each leaves the room between two pieces, at the thin end of a gap where a wall top or joint does not meet the roof or the next wall. Only the sealing steps (31 to 37) close those gaps, after steps 6 to 12 reshape the walls. Closing them now would be undone. So this step keeps what welding delivers (no hole in any piece, checked on every export, and no background seen through a piece in any view), and the specks between pieces move to step 37, which is made stricter.
  - Work was: Weld each piece at export: merge vertices that should coincide and close hairline cracks in the full-density meshes. Shapes do not change.
  - Acceptance was: Gap test: 0 pinholes (empty-background blobs under 30 px) in all 144 views (now 3,118 in 140).
- **Step 37, Ceiling closed at the edges** (changed at step 4, 2026-12-03). Takes over the 9 pinhole-sized specks between pieces from step 4. The sealing steps before it count only gaps of 30 px and over in some of the views. This step, the last of them, must leave no empty background outside the sky hole in any of the 144 views, whatever its size. Count it on captures with the viewer's sky meshes and mini-map hidden (plate01_view_capture.js KIT_ONLY=1) or by ray (plate01_pinhole_trace.py): in the standard captures the sky card, the light-shaft cones and the mini-map hide some of it.
  - Work was: Close the ceiling against the walls round the whole room.
  - Acceptance was: 0 empty-background gaps in the six ceiling views outside the sky hole (now 4.63% of U3 and 12.27% of U5).

## Foundations

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 1 | **Sharper textures**: Every structural piece's colour map at 4096 px from its 8K source; floor at 8192 px; dressing up to 4096 px. | Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard). | here | passed |
| 2 | **Collision**: A simplified collision mesh per piece (at most 2,500 triangles), welded at texture seams, weighted to keep walking surfaces. | 95% of render-surface samples within 0.10 m of the collision on every piece. A walk grid from collision matches the render walk grid within 5 cm on 98% of the walkable cells a player can reach from the spawn (the scorecard's reachability rule; grid cells outside the room's walls are reported but not counted). | here | passed |

## Working base

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 3 | **Full-density pieces**: Export every piece at its source's full density as LOD0. | LOD0 triangles at least 95% of the source's on every piece. Plate view otherwise unchanged (delta-E at most 1). | here | passed |
| 4 | **No pinholes**: Weld each piece at export: merge vertices that should coincide and close hairline cracks, so every piece leaves the exporter as one closed, consistently wound surface, checked on every export. Shapes do not change. Trace every speck of background left in the views to its cause. | Every structural piece and the husk mesh closed and consistently wound: 0 open edges, 0 non-manifold edges, 0 winding flips, no two distinct vertex positions within 0.1 mm; the exporter checks this on every export. 0 pinholes through a piece: every empty-background pixel in the 144 views and in 200 more random views is traced by ray, and none crosses a piece. Background seen between pieces (the 9 pinhole-sized specks left after step 3 among it) is counted at step 37. | here | passed |
| 5 | **Smooth shading**: Smooth vertex normals across texture seams; hard edges only on real creases. | Interior edges with a normal break above 40°: at most 2% per piece. No facets in close-ups C12, C18, C19 (critic). | here | passed |

## Walls true and on the plan

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 6 | **P01-N at true proportions**: Rescale P01-N from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-N: height-to-width stretch at most 1.2 (now 1.94). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-N and overall. Its strata no longer smeared in its close-ups (critic). | here | passed |
| 7 | **P01-S at true proportions**: Rescale P01-S from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-S: height-to-width stretch at most 1.2 (now 1.8). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-S and overall. Its strata no longer smeared in its close-ups (critic). | here |  |
| 8 | **P01-W at true proportions**: Rescale P01-W from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-W: height-to-width stretch at most 1.2 (now 1.68). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-W and overall. Its strata no longer smeared in its close-ups (critic). | here |  |
| 9 | **P01-NE at true proportions**: Rescale P01-NE from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-NE: height-to-width stretch at most 1.2 (now 1.56). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-NE and overall. Its strata no longer smeared in its close-ups (critic). | here |  |
| 10 | **P01-NW at true proportions**: Rescale P01-NW from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-NW: height-to-width stretch at most 1.2 (now 1.5). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-NW and overall. Its strata no longer smeared in its close-ups (critic). | here |  |
| 11 | **P01-E at true proportions**: Rescale P01-E from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-E: height-to-width stretch at most 1.2 (now 1.44). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-E and overall. Its strata no longer smeared in its close-ups (critic). | here |  |
| 12 | **P01-SW at true proportions**: Rescale P01-SW from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-SW: height-to-width stretch at most 1.2 (now 1.37). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-SW and overall. Its strata no longer smeared in its close-ups (critic). | here |  |
| 13 | **Walls unstretched**: Check the seven rescaled pieces together and fix what only shows when they meet. | Every wall piece's height-to-width stretch at most 1.2 (scorecard). Wall faces with no roof over them and sky pixels in the walking views no worse than at the start of the road. Side by side with the painting, the strata read as layers, not smears, in eight walking views (critic). | here |  |
| 14 | **Clear the open floor**: Re-fit P01-S (turn, move, scale, bend); where its east side wall still stands in the plan's open floor, fold it into the south wall line or trim it there. | No wall geometry inside the plan's open floor. P01-S keeps its alcove. | here |  |
| 15 | **South alcove on the plan**: Fit P01-S's alcove to the plan: 3.4 m wide, 2.6 m high, 1.6 m deep, at its plan place. | Alcove width, height and depth each within 0.3 m of the plan; its opening centre within 0.3 m of the plan's. | here |  |
| 16 | **Exit arch on the plan**: Move or bend P01-E so its arch sits on the plan's R01. | Arch centre within 0.3 m of the plan. Seams E\|NE and SE\|E no worse by more than 0.2 m. Passage still walkable. | here |  |
| 17 | **Exit arch at plan size**: Bring the arch opening to the plan's 3.7 m wide by 3.4 m high, reshaping P01-E where scaling alone can't. | Arch opening 3.7 +/- 0.3 m wide and 3.4 +/- 0.3 m high, measured on the mesh. | here |  |
| 18 | **Bench at plan height**: Bring the NE bench top to the plan's +0.5 m by placing and reshaping P01-NE. | Bench top 0.5 ± 0.1 m along its run. | here |  |
| 19 | **Exit lip at plan height**: Bring the R01 lip to the plan's +0.3 m by placing and reshaping P01-E. | Lip 0.3 ± 0.05 m; passage still walkable. | here |  |
| 20 | **Room outline on the plan**: Fit and bend the wall pieces so their inner faces follow the plan's rounded outline. | Inner wall faces within 0.5 m of the plan outline on at least 80% of the perimeter (baseline measured at the start). | here |  |
| 21 | **W\|NW seam**: Bend the meeting ends of P01-W and P01-NW until they meet. | Seam at most 0.5 m (now 1.7). | here |  |
| 22 | **NW\|N seam**: Bend the meeting ends of P01-NW and P01-N until they meet. | Seam at most 0.5 m (now 1.6). | here |  |
| 23 | **E\|NE seam**: Bend the meeting ends of P01-E and P01-NE until they meet. | Seam at most 0.5 m (now 2.2). | here |  |
| 24 | **SE\|E seam**: Bend the meeting ends of P01-SE and P01-E until they meet. | Seam at most 0.5 m (now 1.8). | here |  |
| 25 | **SW\|W seam**: Bend the meeting ends of P01-SW and P01-W until they meet. | Seam at most 0.5 m (now 1.4). | here |  |
| 26 | **SW\|S seam**: Bend the meeting ends of P01-SW and P01-S until they meet. | Seam at most 0.5 m (now 1.3). | here |  |
| 27 | **S\|SE seam**: Bend the meeting ends of P01-S and P01-SE until they meet. | Seam at most 0.5 m (now 6.7). | here |  |
| 28 | **Seam faces**: Blend the joints in shape: no ledges or steps where two pieces meet. | No step in a wall face larger than 0.3 m at any seam, in eight walking views (critic). | here |  |
| 29 | **Wall feet into the floor**: Sink each wall piece's skirt under the floor, by placement or by bending the base, keeping its top on the roof. | Wall-piece faces facing up between 1 and 30 cm above the floor, inside the room: at most 0.5 m² in all (baseline measured at the start). Wall-top gap to the roof no worse. | here |  |
| 30 | **No light leaks at walking height**: Close the west slot and any opening that lets light out at walking height. | 0 level leak rays (now 225). | here |  |
| 31 | **No see-through joints**: Overlap or bend the pieces at each joint until no background shows through. | Gap test: 0 gaps of 30 px or more in the 21 wall close-ups (now in 16). | here |  |

## Roof

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 32 | **Roof rim on the wall line**: Warp the roof in plan so its rim follows the room outline and covers every wall top. | Wall faces with no roof over them at most 5% (now 20.6%), measured by the roof-seal map. | here |  |
| 33 | **Roof whole**: Close every hole in the roof except the sky hole, from the roof's own surface. | One through-hole (the sky hole); no other hole wider than 0.3 m; colour maps at least 4K. | here |  |
| 34 | **Ceiling at plan height**: Shape the roof's underside to the plan's dome: 6 m once in from the walls, 8 m at the dome. | Ceiling at least 6 m over 95% of the floor more than 1.5 m from the wall line, 8 +/- 0.5 m under the dome; at least 2.1 m over every walkable cell. | here |  |
| 35 | **Wall tops meet the roof**: Bend the roof's rim and the wall tops until they meet everywhere. | 0 empty-background gaps in the upper half of the 108 walking views (now 68). Median wall-top gap at most 0.1 m. Plate-camera void at most 0.1%. | here |  |
| 36 | **Roof sealed**: Close the roof against the walls. | Upward leak rays at most 30 of about 33,700 (now 396), none over a wall top. | here |  |
| 37 | **Ceiling closed at the edges**: Close the ceiling against the walls round the whole room. | 0 empty-background gaps in the six ceiling views outside the sky hole (now 4.63% of U3 and 12.27% of U5). As the last sealing step: 0 pixels of empty background outside the sky hole in all 144 views, blobs of any size, counted by ray on captures that show only the kit (plate01_view_capture.js KIT_ONLY=1, plate01_pinhole_trace.py --kit-only: a background pixel whose ray hits nothing and does not pass through the sky hole, judged by the hole's lid, the roof slice where rock rings the hole). After step 3: 577,900 px in 59 views, the 9 pinhole-sized specks from step 4 among them. | here |  |
| 38 | **Sky hole like the painting**: Warp the roof so its opening takes the painting's ragged shape and place. | From the plate camera, the opening's centroid within 3% of frame width of the painting's, area within 25%. | here |  |
| 39 | **Ceiling hollows**: Deepen the roof's underside into hollows and lobes with displacement made from its own surface. | At least 6 underside hollows deeper than 0.5 m. Side by side from the plate camera, the ceiling's hollows and lobes read like the painting's (critic). | here |  |
| 40 | **Roots on the new rim**: Re-hang every root strand on the new rim. | Every strand's top within 5 cm of the rim; no strand passes through the roof. | here |  |

## Heap and exit

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 41 | **Heap reshaped into a mound**: Reshape P01-C into a terraced mound of its own shards. | Reads like the painting's heap, not a ring round a dais (critic against the painting). | here |  |
| 42 | **Heap at plan size**: Scale and shape the heap to its plan footprint and height. | Footprint 4.4 +/- 0.3 m; top 1.2 +/- 0.1 m; husks still resting on it. | here |  |
| 43 | **Husk size**: Replace both Tripo husks with the doll you gave (dressing/doll/Doll_v1_3_Stuffed_Only_5.fbx) and set its scale from the painting's husk-to-heap ratio. | Both husks are the given doll. Husk length to heap width within 15% of the painting's ratio. | here |  |
| 44 | **Husks on the heap**: Damage, pose and seat the two dolls: each torn open its own way with its stuffing spilling out, limbs bent or missing, lying along the heap's slope. | Bearing contact at most 2 cm; poses follow the slope; the two dolls are damaged differently and the stuffing reads as stuffing (critic). | here |  |
| 45 | **Exit tunnel built**: Build the first 4 m of the R01 passage behind the arch from the given wall pieces, bent along the passage, roofed with the roof's own surface. | Side by side with the painting's right-hand tunnel, it reads as a dark, rough tunnel (critic). | here |  |
| 46 | **Exit tunnel closed and walkable**: Close the tunnel and put the exit volume inside it. | A walkable passage at least 4 m deep behind the arch, 2.1 m headroom, no leak rays, exit volume inside. | here |  |
| 47 | **Arrival sightline**: Clear the line from the heap top to the R01 opening. | From the heap top, at least 90% of the R01 opening is visible (sight-line test). | here |  |

## PS5 geometry

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 48 | **Strata in relief**: A displacement pass on each wall made from its own strata. | Walls read as layered ledges at 2 m (critic against the painting); at least 5 cm of relief on 30% of the wall area. | here |  |
| 49 | **Floor plates in relief**: Floor geometry from its own plate pattern: soil lines sunk, rims lifted; chips in the normal map. | Plates show at least 1 cm of relief at their edges in walking views (critic); walk grid unchanged within 2 cm. | here |  |
| 50 | **Clean silhouettes**: Silhouette edges refined where the full-density mesh still shows corners. | No polygon corners on curved silhouettes in the 21 close-ups and 8 walking views (critic). | here |  |

## PS5 surfaces

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 51 | **Texture density for PS5**: A detail layer made from each piece's own maps, tiled small and blended over its own colour; 4K normal maps baked from the full-density sources. | Effective texel density at least 512 px/m on walls and floor at walking distance; fine-detail energy in close-ups at least 2x today (screen_detail measure). | here |  |
| 52 | **One rock palette**: Colour-match the pieces to one palette taken from the painting's walls. | Each wall piece's median albedo within delta-E 5 of the target. | here |  |
| 53 | **De-lit colour**: Remove baked light from the colour maps. | Albedo brightness versus each mesh's own occlusion: correlation at most 0.2. | here |  |
| 54 | **Seam colour**: Blend colour across joints. | Mean delta-E across each seam at most 3. | here |  |
| 55 | **Strata read**: Strata colour and relief tuned to the painting. | Side by side with the painting, the walls read as layered strata (critic). | here |  |
| 56 | **Gold seams**: Gold texels made metal with low roughness and a faint glow. | Gold texels metallic at least 0.9, roughness at most 0.35, glow visible in dark areas. | here |  |
| 57 | **Floor like porcelain**: Floor colour and soil between plates to the painting. | Floor region within delta-E 6 of the painting (now 13.3). | here |  |
| 58 | **Crazed rims**: Crackle in the floor's colour and normal maps. | Crackle visible at walking distance (critic against the painting). | here |  |
| 59 | **Ceiling material**: Ceiling material to the painting. | Reads like the painting's ceiling (critic). | here |  |
| 60 | **Heap porcelain**: Glazed porcelain shards: white, glossy, chipped. | Reads like the painting's shards (critic). | here |  |
| 61 | **Husk material**: The doll's own colour map aged toward the painting's husks: grey-brown, grimy and fibrous, the stuffing soiled where it spills. | Reads like the painting's dolls at walking distance (critic). | here |  |
| 62 | **Brass**: Brass material on the loom pins and candle holders. | Metallic at least 0.9 on brass; reads as brass in the walking views. | here |  |
| 63 | **Candle wax**: White wax that lets light through at the edges; emissive flames. | Wax lets light through at the edges, flames emissive (critic). | here |  |
| 64 | **Fungus material**: Glowing orange shelf fungus from the painting. | Colour within delta-E 8 of the painting's fungus; glow visible. | here |  |
| 65 | **Normal maps consistent**: Fix normal map handedness and seams. | No lighting inversion on any piece under a moving light. | here |  |
| 66 | **Roughness and metal sane**: Clamp material values to physical ranges. | Metallic at most 0.05 on clay, rock and porcelain; roughness within measured ranges. | here |  |
| 67 | **Grime and wear**: Decals and a dust layer where the painting has them. | Soot above candles, damp at wall feet, dust on ledges, present where the painting has them (critic). | here |  |
| 68 | **Texture memory**: Block-compressed textures with mips, recorded per piece. | Total at most 1.5 GB block-compressed with mips, recorded per piece. | here |  |
| 69 | **Materials engine-ready**: One material list: no duplicates, every texture used. | Material list complete, no duplicates, every texture used. | here |  |

## Dressing

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 70 | **Shards round the heap**: Scatter porcelain shards from the painting. | Density within 25% of the painting's in the plate view. | here |  |
| 71 | **Shards at wall bases**: Thick porcelain shards with chipped edges. | Present where the painting has them; at least 5 mm thick (critic). | here |  |
| 72 | **Cobwebs**: Cobwebs at the painting's places. | At least 4 visible in the plate view, at the painting's places. | here |  |
| 73 | **Rubble and dust**: Rubble and dust along the wall feet. | Wall bases no longer meet the floor in a clean line (critic). | here |  |
| 74 | **Candles as in the painting**: White candles on bone-hand holders at the painting's places. | Every candle the painting shows, within 0.5 m of its traced place, at its size. | here |  |
| 75 | **Wax drips**: Drips under every candle. | Present under every candle (critic). | here |  |
| 76 | **Fungus clusters**: Shelf fungus clusters in 3D. | Cluster sizes within 20% of the painting-derived sizes. | here |  |
| 77 | **Wire loom**: Loom of fine wires on brass pins, on the ledge where the painting has it. | Strand count and layout match the painting (critic). | here |  |
| 78 | **Roots**: Textured roots with tendrils, hanging from the rim. | Strand count and lengths within 25% of the painting's; textured in the walking views. | here |  |
| 79 | **Alcove contents**: Alcove items from the painting. | Matches the painting (critic). | here |  |
| 80 | **Dust in the shaft**: Dust motes drifting in the light. | Visible in the shaft in the plate view (critic). | here |  |
| 81 | **Prop sizes and contacts**: Sizes from the painting; every prop seated. | Every prop within 10% of its painting-derived size; none floating more than 1 cm or sunk more than 3 cm. | here |  |
| 82 | **Dressing budget**: Merge and instance the dressing. | Dressing at most 150k triangles and 60 draw calls. | here |  |
| 83 | **Dressing like the painting**: Final dressing pass against the painting. | Side by side, the dressing reads like the painting (critic); nothing blocks the walking route. | here |  |

## Light

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 84 | **Global illumination and probes**: Baked GI (lightmaps), light probes for props, reflection probes for gold and porcelain. | Near-black pixels in the lower half of the walking views at most 0.5% (now 2.17% on average, 25.07% in W04W). Lightmaps on every static piece; at least 4 reflection probes; gold reflects the shaft (critic). | here |  |
| 85 | **Candle light**: Point lights with soft shadows at each candle. | Wall brightness near each candle within 6 L of the painting. | here |  |
| 86 | **Shaft**: Shaft angle and strength to the painting; volumetric. | Beam region within 6 L of the painting; angle within 5°. | here |  |
| 87 | **Sky in the opening**: A sky image with the roots in silhouette, with bloom. | Sky opening region within 8 L of the painting; not clipped white (critic). | here |  |
| 88 | **Fungus light**: Small glow lights at each cluster. | Pools visible; fungus regions within 8 L of the painting. | here |  |
| 89 | **Dark walls lifted**: Bounce light and fill so walls read as in the painting. | Every wall region within 6 L of the painting (now -6 to -19). | here |  |
| 90 | **Floor and heap lit**: Balance floor and heap light. | Floor within 6 L, heap within 5 L of the painting. | here |  |
| 91 | **Grade, haze and contact shadows**: Filmic grade, haze and contact shadows matched to the painting. | Frame mean colour within delta-E 4; luminance histogram within 10% (earth mover distance on L); visible contact shadows (critic). | here |  |

## Engine

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 92 | **Collision for the final pieces**: Re-run the step 2 tool on the locked geometry. | Same acceptance as step 2, on the final pieces. | here |  |
| 93 | **LODs and lightmap UVs**: Three LODs per piece with baked normal maps; UV2 for lightmaps. | LOD1 deviation at most 2 cm, LOD2 at most 8 cm; UV2 on every piece, 0% overlap, at least 55% of the square used. | here |  |
| 94 | **LOD transitions**: Set switch distances so LOD changes can't be seen. | Fly-through frames show no visible popping (critic); switch distances recorded. | here |  |
| 95 | **Navmesh, spawn and exit**: Navmesh from the walk grid; spawn in the south alcove; exit volume in the tunnel. | A path joins spawn to exit in at most 25 m; navmesh area within 5% of the reachable walk-grid area; spawn has 2.1 m headroom. | here |  |
| 96 | **No invisible walls**: Compare collision with what is drawn; walk the golden path for headroom. | No collision where nothing is drawn; no drawn walking surface without collision; at least 2.1 m headroom over every walkable cell (now 0.8 m² under 2.1 m, lowest 1.48 m under a roof lobe at x 13.9, y 6.4). | here |  |
| 97 | **Golden path and performance**: Walk the route; measure the frame. | Spawn to exit with no stuck point in at most 20 s; at most 2 million triangles and 400 draw calls in view; glTF valid with 0 errors. | here |  |

## Sign-off

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 98 | **Colour and structure match**: Final match pass. | Region-weighted delta-E at most 6; edge overlap with the painting at least 0.6. | here |  |
| 99 | **Blind panel**: Three fresh judges compare the painting, the plate view and the walking views. | All three judge it the same scene at PS5 quality. | here |  |
| 100 | **PS5 sign-off**: A fresh critic checks the whole level against the bar at the top of this plan. | A fresh critic signs off the walking views, a fly-through and the archive against every line of the PS5 bar. | here |  |
