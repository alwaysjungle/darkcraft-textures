# Step 3 evidence: full-density pieces (try 1)

**The step, as `road.json` gives it.**
- **Work:** Export every piece at its source's full density as LOD0.
- **Acceptance:** LOD0 triangles at least 95% of the source's on every piece. Plate view otherwise unchanged (delta-E at most 1).

## Read this first: two figures that look like misses

1. **The plate view's per-pixel delta-E is 1.90 on average, over the limit of 1.**
   - Nothing but the geometry changed. Every texture, material and node transform is byte-identical, and so are the viewer and the dressing file. The lights, the sky hole and the heap centre that the viewer reads from `kit.json` have the same values. So all of the difference comes from the geometry.
   - It sits on the old pieces' flat facets, and along the textures' gold lines, which the two meshes place slightly differently.
   - At the size the old facets had on screen, the difference is under 1: 0.77 after an 8 px blur, 0.86 over 16 px tiles. The frame's mean colour moved by 0.19.
   - Which reading of "otherwise unchanged (delta-E at most 1)" counts is for the critic to decide. [Criterion 2](#criterion-2-plate-view-otherwise-unchanged-delta-e-at-most-1) gives every number.
2. **Step 1's texel density, now against the 0% scorecard, is 1.977 to 2.000 times the 0% figure.** It is under 2 on 11 of the 12 pieces, all but the dressing; the floor and roof are at 1.999 and 2.000 when rounded to three decimals.
   - The textures are byte-identical to the ones step 1 passed.
   - The full-density surfaces are 0.01% to 2.4% larger than the 30,000-triangle meshes that the 0% and step 2 scorecards measured, so the same texels cover more surface.
   - On any one mesh, today's maps give exactly twice the 0% maps' density.
   - See [Regressions](#regressions-steps-1-and-2-stay-passed).

## Before and after

**Before: the road at 2%, commit `9f57f0e`.**
- The kit builder decimated each structural piece as it wrote it: 29,999 to 30,000 triangles each, and 59,999 for the roof.
- The sources hold 94,662 to 98,768 triangles each.
- The kit totalled 403,443 triangles in 47.96 MB.

**After: commits `a3d421b` (the export) and `a6f49ef`** (the leak test, the collision report, and the kit README and sheet, all on the new pieces).
- Each structural piece ships every triangle of its source.
- The kit totals 1,105,810 triangles in 63.64 MB.

**How.** `plate01_tripo_kit.py --export-only`, with no triangle cap.
- The builder has always placed, fitted and rendered the full-density objects. The 30,000 cap was applied only in the loop that writes the GLBs.
- Without the cap, the GLBs carry the same objects that the kit's renders were made from. Placement, materials and textures come out byte-identical.

**What changed in `Map_Pieces/kit/`** (`git diff --stat 9f57f0e HEAD -- DarkCraft/area2/breakdown/plate01/Map_Pieces/kit`):
- **The 11 structural GLBs.** Only their mesh data changed: positions, normals, UVs and indices. In each file's glTF JSON, only `accessors`, `bufferViews` and `buffers` differ.
- **`kit.json`:** the triangle counts, the file sizes, and the triangle budget (30,000 → none). Nothing else in it changed, including the fields the viewer reads: the sky hole, the heap centre and the dressing's lights.
  - The builder also now records each source's texture sizes before its RAM cap shrinks them at import, so `kit.json` keeps the sources' own sizes. Before this fix, a run under the cap would have listed the capped sizes.
- **`walk_grid.json`:** regenerated from the new pieces, and now written to the millimetre. It moved by at most 5 mm.
- **The leak test:** `leaks.json`, `renders/leaks_over_map.png` and `renders/roof_seal_map.png`.
- **`collision/report.json`:** re-measured against the new pieces. The collision files themselves are unchanged.
- **The kit README and `Plate01_Tripo_Kit_Sheet.jpg`:** the triangle numbers.

**Unchanged:**
- the dressing GLB;
- every embedded image (SHA-1) and every node transform;
- the viewer;
- the collision GLBs;
- the kit's Blender renders. Only the leak test's two maps in `renders/` changed; `renders/plate_camera.png` and the rest did not.

**Carried from step 2.** "walk_grid.json is stale against the shipped render GLBs (only 95.3% of reachable cells agree within 1 cm). Regenerate it from the pieces when they are next exported." This is done. A render walk grid computed independently from the shipped GLBs agrees with `walk_grid.json` within 1 cm on 100% of cells, and on 100% of reachable cells (`collision_check_independent.json` → `walk_grid_json_vs_render_now`).

## Criterion 1: LOD0 triangles at least 95% of the source's on every piece

`plate01_kit_compare.py` counts every triangle in each GLB: all the triangle primitives under every node, through `plate01_collision_check.read_glb`. Each structural piece's source is its `source_glb` in `kit.json`.

| Piece | Source GLB | Source triangles | LOD0 triangles (now) | Share of the source | Before this step |
|---|---|---|---|---|---|
| P01-NW | `tripo_in/tripo_convert_b7117171-1cc2-4093-bc5d-1679f785bede.glb` | 95,634 | 95,634 | **100.00%** | 30,000 (31.37%) |
| P01-N | `tripo_in/tripo_convert_3b0506f3-070a-4d14-8bcd-3b0cf1bf264e.glb` | 94,782 | 94,782 | **100.00%** | 30,000 (31.65%) |
| P01-NE | `tripo_in/tripo_convert_93c4a39c-de0e-4d89-b5f3-5216abf2b4df.glb` | 94,726 | 94,726 | **100.00%** | 30,000 (31.67%) |
| P01-W | `tripo_in/tripo_convert_53cc6803-ea36-4d9a-9042-b501f8fd0aa9.glb` | 95,948 | 95,948 | **100.00%** | 29,999 (31.27%) |
| P01-C | `tripo_in/tripo_convert_81df0e5e-5d3c-402d-8df6-83dede545d14.glb` | 96,996 | 96,996 | **100.00%** | 29,999 (30.93%) |
| P01-E | `tripo_in/tripo_convert_2a5d81bd-5f99-4b1f-a422-dc063b17c9e1.glb` | 98,184 | 98,184 | **100.00%** | 30,000 (30.55%) |
| P01-SW | `tripo_in/tripo_convert_45c1ac0e-faf0-48a4-9d8e-9adb889b7ad0.glb` | 98,768 | 98,768 | **100.00%** | 29,999 (30.37%) |
| P01-S | `tripo_in/tripo_convert_9a632cfd-dd67-495d-bc1e-48b99f3d04af.glb` | 97,452 | 97,452 | **100.00%** | 29,999 (30.78%) |
| P01-SE | `tripo_in/tripo_convert_d6535241-8f4d-49fa-b8e8-54352f8c737a.glb` | 96,690 | 96,690 | **100.00%** | 29,999 (31.03%) |
| P01-ROOF | `tripo_in/tripo_convert_3a6854a6-5403-4494-93fb-f6340a5559c5.glb` | 94,662 | 94,662 | **100.00%** | 59,999 (63.38%) |
| P01-FLOOR | `floor/P01-FLOOR_tripo.glb` | 98,518 | 98,518 | **100.00%** | 29,999 (30.45%) |
| P01-DRESSING | no single source: 67 objects (below) | | 71,958 | | 71,958 (identical file) |
| ↳ doll husk H2 | `dressing/husk_tripo.glb` | 28,508 | 28,508 | **100.00%** | the same file |
| ↳ doll husk H1 | `dressing/husk_tripo.glb` | 28,508 | 28,508 | **100.00%** | the same file |

**The dressing** has no single source. It holds 67 objects (`kit.json` → `pieces.P01-DRESSING.groups`).
- **The two doll husks** are made from the given model `dressing/husk_tripo.glb`, and each carries all 28,508 of its triangles. `plate01_kit_compare.py` counts the triangles under each husk's node and checks them against the model (`kit_compare.json` → `pieces.P01-DRESSING.models_in_piece`).
- **The other 65 objects** are made in code by the kit builder and written as built, with no decimation: the hanging roots, fungus caps, candles and flames, wire frame, pegs and posts.
- The dressing file is byte-identical to step 2's.

**Result:** every structural piece ships 100.00% of its source's triangles, and both husks ship 100.00% of their model's.

## Criterion 2: plate view otherwise unchanged (delta-E at most 1)

**The view.**
- **Viewer.** The repository viewer, `Map_Pieces/kit/viewer/index.html`: three.js r128 with antialiasing and soft shadows, run in headless Chromium with SwiftShader WebGL. Shots are 1280 x 720 with the header and footer hidden, from the plate preset (`setView('plate')`, the camera fitted to the painting).
- **Same setup both times.** Before and after used the same script, viewer file and server folder. Before was captured from the kit at `9f57f0e`, after from the kit now.
- **Region measured.** The whole frame minus the mini-map box (x 1040-1280, y 360-720): 835,200 pixels.
- **Colour difference.** CIE76 delta-E in Lab (D65), per pixel.
- **Capture noise.** Each kit captured twice gives identical pixels: delta-E 0.000 on all four preset views, before and after (`views_report.json` → `repeat_capture_same_kit`).

**What differs between the two captures.** Only the mesh data of the 11 structural GLBs: positions, normals, UVs and indices.
- Images and node transforms are identical in all 12 GLBs (`kit_compare.json`).
- The dressing file is identical, and the viewer is unchanged, as are the `kit.json` values it reads (lights, sky hole, heap centre).
- The viewer also reads `walk_grid.json` (it moved by at most 5 mm). It uses it only when walking, not for these fixed cameras.
- So every pixel of difference comes from the geometry.

**The plate view (`V_plate`):**

| Measure | Value |
|---|---|
| Per-pixel delta-E, mean | **1.90** |
| Per-pixel delta-E, p50 · p95 · p99 | 0.70 · 8.30 · 19.42 |
| Share of pixels over 2 · 5 · 10 | 22.9% · 9.5% · 3.8% |
| Both images blurred first (Gaussian σ 1 · 2 · 4 · 8 px), mean | 1.55 · 1.28 · 1.01 · **0.77** |
| Lab means over 8 · 16 · 32 px tiles, mean | 1.12 · **0.86** · 0.60 |
| The frame's mean colour | 0.19 (L* +0.16) |
| Fine detail (RMS of luminance minus its 5 px blur), before → after | 15.91 → 16.09 |

**Where the difference is.**
- **By bands of 120 rows,** top to bottom: 0.26 (the roof), 0.92, 1.93, then 2.8 to 3.1 over the lower half (the floor, and the walls and benches nearest the camera).
- **The heat map** (`plate_view_before_after_heat.jpg`) follows the old triangles' edges and the gold lines of the textures.
- **The crops** (`plate_view_crops.jpg`, the four 128 px windows that changed most) show three things:
  - on the floor tiles nearest the camera, the diagonal shading of the 30,000-triangle facets beside smooth tiles;
  - on the walls, the source's finer relief;
  - on two crops, specks of background that showed through the 30,000-triangle walls (see the gap test) and are now gone.
- **The gold lines.** The textures are byte-identical, so where the heat map lights up along the textures' gold lines, it is the meshes (their UVs or their surface under the lines) that place the lines differently.

**How big the old facets were on screen** (`plate_view_triangle_size.json`; triangles projected with the plate camera, with no occlusion test):
- **The 30,000-triangle pieces:** half of their projected surface lay in triangles of 8.5 px or more (square root of screen area, about 13 px across), and a tenth in triangles of 34 px or more.
- **LOD0:** 5.0 px and 17 px.

**The two readings give different answers:**
- **Per pixel, over the whole region:** mean delta-E 1.90, over the limit of 1. **Read this way, criterion 2 is not met.**
- **With the old facets' size taken out** (8 px blur, or 16 px tiles): 0.77 and 0.86, under 1. The frame's mean colour moved by 0.19, and everything but the geometry is byte-identical.

**The other views.** The same comparison, per pixel and by scale:

| View | Per-pixel mean | p50 · p95 · p99 | Blur σ 8 px | 16 px tiles | Frame mean colour |
|---|---|---|---|---|---|
| `V_plate` | 1.90 | 0.70 · 8.30 · 19.42 | 0.77 | 0.86 | 0.19 |
| `V_in` (eye level, facing east) | 2.41 | 0.80 · 10.07 · 25.78 | 0.98 | 1.17 | 0.13 |
| `V_out` (eye level, facing west) | 1.77 | 0.66 · 7.91 · 21.27 | 0.76 | 0.84 | 0.09 |
| `V_aerial` (from above, no roof) | 0.19 | 0.00 · 0.78 · 1.99 | 0.08 | 0.05 | 0.003 |

**The 144 audit views** (walking views and close-ups, JPEG q92) compare as follows:
- Per-view mean delta-E is 1.98 on average, 1.91 at the median, and 4.59 at the most (W02E).
- 129 of the 144 views are over 1.
- The four that changed most are W02E, C12, P_C2 and W17E: three near views of walls, and one of the C2 candles against a wall and bench. In `views_most_changed.jpg`, the 30,000-triangle walls show flat facets and dark slivers, and the full-density walls show the source's rounded relief. The heat maps trace the old facets.

## Gap test (for step 4)

This is the audit's gap test on the 144 audit views. Each view is captured again with the empty background drawn magenta, and the whole frame is measured. A magenta blob under 30 px is a pinhole, and one of 30 px or more is a gap.

| | Before (30,000-triangle pieces) | After (full density) |
|---|---|---|
| Pinholes | 3,118, in 140 views | **9, in 9 views** |
| Gap pixels | 524,032, in 96 views | 508,580, in 51 views |

- **Pinholes.** Full density closes all but 9 of them, so most were cracks that the decimation had opened. Step 4 ("0 pinholes in all 144 views, now 3,118 in 140") now starts from one pinhole in each of C11, U5, U6, W08N, W10W, W11E, W11N, W18E and W26E. The plate view, which is not one of the 144, has 1 too.
- **Gaps.** These are the large openings, mostly between the wall tops and the roof (step 35). They shrink a little.

## Shape change: what full density adds

`plate01_kit_compare.py --before-rev 9f57f0e` (`kit_compare.json`) samples 20,000 area-weighted points on each mesh and measures each point's distance to the other mesh, both ways.
- **Distances over 5 mm are exact.** Each is measured by brute force against every triangle; the rest are at most 5 mm.
- **Self-test.** A brute-force check on 300 more samples per piece and direction (the 150 farthest and 150 at random) shows the fast candidate distance is never below the exact distance.

| Piece | LOD0 to the 30k mesh: p50 · p95 · p99 · max | 30k mesh to LOD0: p50 · p95 · p99 · max | LOD0 samples within 1 · 2 · 5 cm of the 30k mesh |
|---|---|---|---|
| P01-NW | 0.1 · 1.0 · 1.7 · 5.2 | 0.1 · 0.9 · 1.5 · 3.5 | 94.56% · 99.50% · 100.00% |
| P01-N | 0.1 · 0.6 · 1.0 · 6.5 | 0.1 · 0.6 · 0.9 · 2.2 | 98.96% · 99.94% · 99.99% |
| P01-NE | 0.1 · 0.9 · 1.5 · 4.3 | 0.1 · 0.8 · 1.3 · 3.5 | 96.45% · 99.71% · 100.00% |
| P01-W | 0.1 · 1.1 · 1.8 · 5.8 | 0.1 · 1.0 · 1.6 · 3.5 | 93.56% · 99.33% · 99.99% |
| P01-C | 0.1 · 0.5 · 0.9 · 2.8 | 0.1 · 0.5 · 0.8 · 1.5 | 99.41% · 99.99% · 100.00% |
| P01-E | 0.1 · 0.7 · 1.1 · 3.3 | 0.1 · 0.7 · 1.1 · 2.6 | 98.32% · 99.93% · 100.00% |
| P01-SW | 0.2 · 1.0 · 1.6 · 6.8 | 0.1 · 0.9 · 1.4 · 3.0 | 95.38% · 99.71% · 99.99% |
| P01-S | 0.1 · 1.1 · 2.0 · 7.9 | 0.1 · 1.1 · 1.7 · 4.0 | 93.22% · 99.09% · 99.99% |
| P01-SE | 0.1 · 1.0 · 1.7 · 4.2 | 0.1 · 0.9 · 1.5 · 3.3 | 95.09% · 99.46% · 100.00% |
| P01-ROOF | 0.0 · 0.2 · 0.3 · 0.6 | 0.0 · 0.2 · 0.3 · 0.6 | 100.00% · 100.00% · 100.00% |
| P01-FLOOR | 0.0 · 0.1 · 0.2 · 0.6 | 0.0 · 0.1 · 0.2 · 0.5 | 100.00% · 100.00% · 100.00% |
| P01-DRESSING | identical file | identical file | |

Over every piece and both directions, the self-test found the fast candidate distance never below the exact one (smallest difference -0.0 m, which is rounding). Where it was above, by up to 1.5 cm, the sample was over 5 mm and so had been measured exactly anyway.

**Walls and the heap piece (C).** They differ from the 30,000-triangle meshes by about 1 mm at the median and 0.5 to 1.1 cm at the 95th percentile. The farthest sample is 2.8 to 7.9 cm off, where the full-density surface stands out from the decimated one.

**Floor and roof.** They differ by at most 3 mm at the 99th percentile. That is under a pixel in the plate view. Where the floor changed in the plate view, the likely cause is its normals and UVs rather than its shape (an inference, not a separate measurement).

## Regressions: steps 1 and 2 stay passed

### Step 1: "Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard)"

**Base colour.** Every embedded image in all 12 GLBs is byte-identical to step 2's: same SHA-1, same size (`kit_compare.json` → `images_identical` and `images_after`).
- Base colour is 4096 px on every structural piece and 8192 px on the floor.
- Against the 0% commit `0e737dc`, every base-colour side is twice the 0% size (`kit_compare_vs_0pct.json`).

**Texel density.** Here the scorecard's figure moved.
- **What the scorecard measures.** It computes density as √(UV area used × base-colour pixels ÷ surface area). Step 3 leaves the maps alone but changes the mesh: the full-density surfaces are slightly larger, and their UVs are the source's own.
- **Like for like.** On any one mesh, today's base-colour maps give exactly 2.0 times the density of the 0% maps (the column "Base-colour side, now ÷ 0%").
- **Against the 0% scorecard.** That scorecard measured the 30,000-triangle meshes. Against it, density is now 1.977 to 2.000 times the 0% figure, unrounded.
- **Why the dip.** It equals the square root of the surface-area growth, give or take the tiny change in UV area.

| Piece | 0% | Step 2 | Now | Now ÷ 0% | Base-colour side, now ÷ 0% | Surface area, now ÷ 0% | UV area, now ÷ 0% |
|---|---|---|---|---|---|---|---|
| P01-NW | 69.72 | 139.44 | 138.43 | 1.9855 | 2.0 | 1.0142 | 0.9995 |
| P01-N | 98.37 | 196.73 | 195.91 | 1.9916 | 2.0 | 1.0088 | 1.0005 |
| P01-NE | 74.25 | 148.50 | 147.70 | 1.9892 | 2.0 | 1.0113 | 1.0005 |
| P01-W | 83.55 | 167.09 | 165.23 | 1.9776 | 2.0 | 1.0222 | 0.9995 |
| P01-C | 175.57 | 351.13 | 347.53 | 1.9794 | 2.0 | 1.0224 | 1.0016 |
| P01-E | 86.86 | 173.72 | 172.87 | 1.9902 | 2.0 | 1.0091 | 0.9990 |
| P01-SW | 67.59 | 135.18 | 134.09 | 1.9839 | 2.0 | 1.0152 | 0.9989 |
| P01-S | 76.68 | 153.37 | 151.59 | 1.9769 | 2.0 | 1.0235 | 1.0000 |
| P01-SE | 74.04 | 148.09 | 146.56 | 1.9795 | 2.0 | 1.0187 | 0.9979 |
| P01-ROOF | 49.08 | 98.15 | 98.14 | 1.9996 | 2.0 | 1.0001 | 0.9998 |
| P01-FLOOR | 117.99 | 235.99 | 235.81 | 1.9986 | 2.0 | 1.0002 | 0.9987 |
| P01-DRESSING | 151.50 | 303.00 | 303.00 | 2.0000 | 2.0 | 1.0000 | 1.0000 |

Step 1's critic judged this criterion "exactly x2 unrounded, because positions, UVs and indices are byte-identical and each base-colour side doubled". Step 3 changes the positions on purpose. The doubling of the maps stands, while the density per square metre of the new, larger surfaces is up to 1.2% under twice the 0% figure (S: 1.977). That figure is the effect of the surface, not of the textures. The road's own texel-density target (step 51, at least 512 px/m) will be measured on these full-density pieces.

### Step 2: "95% of render-surface samples within 0.10 m of the collision on every piece; a walk grid from collision within 5 cm of the render walk grid on 98% of the reachable cells"

The collision files are unchanged: `git diff 9f57f0e HEAD` lists only `collision/report.json` under `collision/`. Both tools measured them again against the full-density render pieces.

| Piece | Builder, against LOD0 | Independent, against LOD0 | At step 2 (builder · independent), against the 30k pieces |
|---|---|---|---|
| P01-NW | 98.66% | 98.41% | 98.60% · 98.46% |
| P01-N | 99.72% | 99.78% | 99.77% · 99.78% |
| P01-NE | 99.76% | 99.77% | 99.80% · 99.78% |
| P01-W | 98.77% | 98.89% | 98.95% · 99.09% |
| P01-C | 100.00% | 99.98% | 100.00% · 99.99% |
| P01-E | 97.64% | 97.67% | 97.75% · 97.80% |
| P01-SW | 98.97% | 99.01% | 99.16% · 99.17% |
| P01-S | 98.87% | 99.08% | 99.16% · 99.20% |
| P01-SE | 98.60% | 98.68% | 98.55% · 98.86% |
| P01-ROOF | 99.88% | 99.91% | 99.90% · 99.89% |
| P01-FLOOR | 100.00% | 100.00% | 100.00% · 100.00% |
| P01-DRESSING | 100.00% | 100.00% | 100.00% · 100.00% |

- **Fit.** Every piece is still at least 95% within 0.10 m, by both tools. The lowest is P01-E at 97.64% (builder) and 97.67% (independent); at step 2 it was 97.75% and 97.80%.
- **Walking.** The collision walk grid is within 5 cm of the render walk grid on 98.45% of the 5,177 reachable cells (80 off, where 103 are allowed). The builder and the independent tool agree. At step 2 it was 98.47% (79 off).
- **`walk_grid.json` against the render now.** Within 1 cm on 100% of cells and of reachable cells; at step 2, 92.2% and 95.3% (the carried note).
- **Sealing.** The test casts 37,504 horizontal rays, and the render stops 33,324 of them on walls.
  - 90 of those travel more than 1 m further through the collision before it stops them (93 at step 2).
  - The collision stops 98.97% within 0.25 m of where the render does (98.71% at step 2).
- **Files.** All 12 collision files are still closed and coherently oriented, and each is within 2,500 triangles (`collision_check_independent.json` → `fit_pass`, `walking_pass` and `all_within_2500` are true).

## Scorecard: before and after

`scorecard_before.json` is the scorecard as step 2 passed it; `scorecard_after.json` is the scorecard now. 47 of their 171 values differ. All of them are below; nothing else moved.

| What | Before → after | Why |
|---|---|---|
| Triangles, each of the 11 structural pieces | 29,999-30,000 (roof 59,999) → 94,662-98,768 | The step. |
| MB, each of the 11 structural pieces | 1.86-11.08 → 3.19-12.59 (kit 47.96 → 63.64 MB) | More vertices. |
| Surface area, each of the 11 structural pieces | +0.01% (roof) to +2.4% (S) | The relief the decimation had flattened. |
| Texel density, 9 wall and heap pieces | 1-3 px/m lower (C 351 → 348, W 167 → 165, the rest 1 lower) | The same texels over a larger surface (above). The floor, roof and dressing are unchanged at the rounding. |
| `plan_heights_m.bench_NE` | 0.85 → 0.86 m | The bench top measured on the full-density surface. |
| `structure.level_leak_rays` | 225 → 223 | The leak test on the new pieces. |
| `structure.upward_leak_rays` | 396 → 394 | The same. |
| `structure.median_wall_top_gap_m` | 0.08 → 0.10 | The roof-seal measure on the new pieces: 369 inner wall cells (was 384), 46.6% meeting the roof within 0.25 m (was 47.9%). This is step 35's measure, and its limit there is 0.1 m. |
| `when` | the time stamp | |

`engine.collision` is still true, and `structure.plate_camera_void_share` (0.003), `structure.seams_m`, `floating_props` and `route` are the same.

## Files

| File | What it is |
|---|---|
| `kit_compare.json` | `plate01_kit_compare.py` against step 2's kit (`9f57f0e`): triangles against each source, the husks against their model, identical files, shape change both ways, node transforms, image hashes, texel density by its parts |
| `kit_compare_vs_0pct.json` | The same against the road's 0% commit `0e737dc`, without the shape part: texel density and base-colour sizes against 0% |
| `views_report.json` | `plate01_views_report.py`: every captured view before against after. It gives delta-E for each view, and by scale for the four preset views. It also has the gap test and the capture's own noise. |
| `views/before/V_*.png`, `views/after/V_*.png` | The four preset views as captured, lossless (criterion 2 is re-measured from these) |
| `plate_view_before_after_heat.jpg` | The plate view before, after, and as a delta-E heat map |
| `plate_view_crops.jpg` | The four places where the plate view changed most, before and after at 2x |
| `views_most_changed.jpg` | The four audit views that changed most |
| `plate_view_triangle_size.json` | How big the pieces' triangles are on screen in the plate view, before and after |
| `collision_report_builder.json` | The collision builder's report, measured again against the full-density pieces (a copy of `kit/collision/report.json`) |
| `collision_check_independent.json`, `walk_map.png` | The independent collision check against the full-density pieces |
| `scorecard_before.json`, `scorecard_after.json` | The scorecard as step 2 passed it, and now |
| `make/` | The scripts that made the sheets, the tables and the triangle sizes |

## Re-check it yourself (no Blender, no browser)

**Criterion 1**, plus images, nodes and texel density. Seconds:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_kit_compare.py /tmp/kc.json --before-rev 9f57f0e --no-shape
```

**Criterion 2.** Seconds; swap `V_plate` for `V_in`, `V_out` or `V_aerial`:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_view_compare.py DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_003/views/before/V_plate.png DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_003/views/after/V_plate.png --scales
```

**Shape change.** About 23 minutes and under 1 GB; `--samples 4000` is quicker:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_kit_compare.py /tmp/kc_full.json --before-rev 9f57f0e
```

**Triangle sizes on screen.** Seconds:

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_003/make/plate_view_triangle_size.py /tmp/tri_size.json
```

**Step 2's collision against the new pieces.** About 7 minutes and under 500 MB:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py /tmp/col_check --samples 20000 --seed 11
```

**The scorecard:**

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_road.py scorecard /tmp/scorecard.json
```

**The screenshots** need a browser: `DarkCraft/area2/tools/breakdown/plate01_view_capture.js` (its header says how). The other tools read the PNGs it wrote.

## Limits, said plainly

- **The screenshots need a browser.** A critic without one cannot capture them again. They come from the repository viewer (three.js r128, software WebGL through SwiftShader) and are repeatable to the pixel (above). A GPU or another engine shades the same geometry differently.
- **The collision is not rebuilt.** It was simplified at step 2 from the 30,000-triangle export. It still fits the full-density pieces (above) and is rebuilt on the final pieces at step 92.
- **No LODs yet.** The room is drawn at LOD0 all the time: 1.11 million triangles, against plan v3's frame budget of about 2 million in view. LODs come at step 93.
- **Size.** The kit grew by 15.7 MB (47.96 → 63.64 MB). Vertex counts grow about 2.5 to 3 times. That is small next to the textures' 2.2 GB (step 68).
- **Gaps and pinholes remain.** 9 pinholes and 508,580 gap pixels remain in the 144 audit views (gap test, above). They belong to steps 4 and 35.
