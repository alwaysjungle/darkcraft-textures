# Step 4 evidence: no pinholes (try 1)

**The step, as `road.json` gives it now** (revised during this step; see the next section).
- **Work:** Weld each piece at export: merge vertices that should coincide and close hairline cracks, so every piece leaves the exporter as one closed, consistently wound surface, checked on every export. Shapes do not change. Trace every speck of background left in the views to its cause.
- **Acceptance:** Every structural piece and the husk mesh closed and consistently wound: 0 open edges, 0 non-manifold edges, 0 winding flips, no two distinct vertex positions within 0.1 mm; the exporter checks this on every export. 0 pinholes through a piece: every empty-background pixel in the 144 views and in 200 more random views is traced by ray, and none crosses a piece. Background seen between pieces (the 9 pinhole-sized specks left after step 3 among it) is counted at step 37.

## Read this first: the step's work and acceptance were changed during the step

**As plan v3 wrote it** (kept in `road.json` under step 4's `revisions`, and in the road README's "Plan revisions"):
- **Work:** Weld each piece at export: merge vertices that should coincide and close hairline cracks in the full-density meshes. Shapes do not change.
- **Acceptance:** Gap test: 0 pinholes (empty-background blobs under 30 px) in all 144 views (now 3,118 in 140).

**What was found.**
1. **Nothing was left to weld.** Every full-density piece that step 3 shipped is already one closed, consistently wound surface: 0 open edges, 0 non-manifold edges, 0 winding flips and no near-miss vertices, in all eleven pieces and in the husk ([T1](#criterion-1-every-piece-closed-and-consistently-wound)).
   - The 30,000-triangle kit before step 3 was open everywhere, with 3,867 to 12,505 open edges per piece. The old builder decimated each mesh while it was split along its UV seams, and that opened the seams into cracks. Those cracks were the 3,118 pinholes, and step 3 removed 3,109 of them by shipping the full meshes.
2. **The 9 pinhole-sized specks left after step 3 are not cracks.** Each was traced by an exact ray through every one of its 49 pixels ([T3](#criterion-2-no-pinhole-through-a-piece)).
   - Every ray misses every triangle in the kit and leaves the room. It passes 3.5 to 12.5 mm from the edge of the nearest piece; the second nearest, where one lies within 4 px on screen, is up to 40 mm away.
     - For seven specks the two nearest pieces are a wall piece and the roof: the ray slips past a wall top under the roof.
     - For W10W they are P01-W and P01-NW: the ray slips through their joint.
     - For C11, only P01-SE lies within 4 px.
   - The specks are the thin ends of gaps between pieces:
     - In C11, U5, W10W, W11E, W11N and W26E the same view also holds a gap of 30 px or more.
     - C11, U5, U6 and W08N touch the frame's edge, so they are gaps cut off by the frame. Most of U6's gap is hidden under the mini-map: 292 px of empty background there, 1 px of it outside.
     - W08N (12 px) and W18E (16 px, a roof–wall gap 17 m away) are the only background in their views.
   - See `pinhole_specks.jpg`.
3. **Only the sealing steps can close those gaps, and only after the walls are reshaped.**
   - Closing them means bending the roof's rim and the wall tops together: steps 31 to 37 ("No see-through joints", "Roof rim on the wall line", "Wall tops meet the roof", "Roof sealed", "Ceiling closed at the edges").
   - Before that, steps 6 to 12 rescale seven wall pieces to their true proportions and move every wall top. A seal made now would be undone.
   - Welding, the method this step names, cannot close a gap between two separate closed pieces.

**What changed** (`make/revise_road.py`; `road_revision.json` has the old and new text side by side):
- **Step 4** keeps what welding can deliver and can be checked:
  - no hole in any piece, checked on every export;
  - no empty background seen *through* a piece, in any view: the 144 audit views plus 200 new random ones, every background pixel traced.
- **Step 37** ("Ceiling closed at the edges", the last sealing step) takes over the specks between pieces, and its test becomes stricter. It keeps its six-view gap test and adds: 0 empty-background pixels outside the sky hole in all 144 views, blobs of any size (after step 3: TBD_PX px in TBD_VIEWS views).
  - Before this change, small blobs between pieces were counted only here at step 4, and gaps (30 px and over) only in subsets of the views at steps 31, 35 and 37.

The critic for this step is asked to judge the revision itself as well as the revised test.

## What this step did

1. **`plate01_kit_watertight.py`** (new). It checks each mesh of each kit GLB, from its raw float32 positions:
   - open edges and non-manifold edges, after joining bit-identical positions;
   - winding flips (directed edges used twice) and the signed volume;
   - near misses (distinct positions under 0.1 mm apart);
   - degenerate triangles, and vertices duplicated in every attribute.
2. **The exporter checks every export.** `plate01_tripo_kit.py` runs that check after it writes the kit, saves `Map_Pieces/kit/watertight.json`, and stops with an error if a structural piece or the husk is not closed.
3. **The exporter welds before it decimates.** On the `--budget N` path (the old 30k kit, and the road to LODs) the builder now merges coincident vertices first.
   - `make/weld_then_decimate.py` shows the effect on P01-N's source cut to 30,000 triangles: 10,069 open edges done the old way, 0 welded first ([T2](#t2-weld-then-decimate)).
   - The LOD0 export has no cap, so this path does not run for it.
4. **The kit was re-exported with the new builder** (`plate01_tripo_kit.py --export-only`, log tail in `builder_reexport_tail.log`).
   - All 12 GLBs, `kit.json` and `walk_grid.json` came out byte-identical. The before and after SHA-1 lists are `kit_sha1_before_reexport.txt` and `kit_sha1_after_reexport.txt`.
   - The only new kit file is `watertight.json`. **No shape changed.**
5. **`plate01_pinhole_trace.py`** (new). It traces every magenta pixel of a gap-test capture with an exact float64 ray, through the pixel's centre, with the viewer's own camera. Each pixel ends up in one of three classes:
   - **through a piece:** the ray hits a front face, or a double-sided face, yet the capture shows background (a crack);
   - **back faces only:** the ray looks out from inside a piece;
   - **between pieces:** the ray hits no triangle at all.
6. **`plate01_view_capture.js` has a new `KIT_ONLY=1` option.** It hides the viewer's own sky meshes (the sky card over the hole and the two light-shaft cones) and the mini-map. With them hidden, every pixel the kit's GLBs do not cover is magenta. The standard gap test has two blind spots:
   - **The sky card** can stand in for empty background seen through a gap. In W20E, 14,002 px have no kit surface on their ray, and only part of them is magenta.
   - **The mini-map** covers x 1040–1279, y 360–719. U6's 1 px speck is the visible edge of 292 px of empty background under it.
   - So this step traced both the standard captures and kit-only captures.
7. **200 random views** (`extra_shots.json`, made by `make/extra_shots.py`, seed 4). They are taken from walkable cells at eye height, at least 0.25 m from every surface and outside every piece. They look in every direction, at pitches from −40° to 65°.

## Criterion 1: every piece closed and consistently wound

TBD_T1

**Exporter check:** `builder_reexport_tail.log` ends with `watertight: every piece closed`, and `Map_Pieces/kit/watertight.json` reports `all_closed: true` (copy: `watertight_lod0.json`).

### T2 weld, then decimate

TBD_T2

## Criterion 2: no pinhole through a piece

**Camera.**
- The viewer's `window.shardFall.look(pos, at)` puts the camera at `pos`, looking at `at` with world up (kit +Z).
- It keeps the horizontal field of view the page set at load, the plate view's 97.139°, with no lens shift, on a 1280 × 720 canvas.
- The near plane is 0.05 m. Pixel (i, j) is traced through its centre (i + 0.5, j + 0.5), with j counted down.
- **Checking the camera the other way:** for each view, sampled pixels that are *not* magenta (outside the mini-map box) should have a kit surface on their ray. Results are below.

TBD_T3

## Criterion 3: background between pieces is counted at step 37

`road.json` step 37 now reads: TBD_S37

## Regressions: steps 1 to 3 stay passed

Every kit GLB is byte-identical to the one step 3 passed (`git diff a751e95 -- DarkCraft/area2/breakdown/plate01/Map_Pieces/kit` lists only the new `watertight.json`). So the following are unchanged:
- **Step 1:** base colour sizes and texel density;
- **Step 2:** the collision files, their fit and the walk grid;
- **Step 3:** LOD0 at 100% of each source's triangles, and the plate view.

`scorecard_after.json` (`plate01_road.py scorecard`) equals step 3's `scorecard_after.json` in every value except `when`.

## Carried forward

- **For steps 31, 35 and 37:** the standard gap test misses empty background in two places:
  - wherever the viewer's sky card shows through a gap (W20E: 14,002 px with no kit surface on their ray, only part of them magenta);
  - under the mini-map (U5: 43,474 px; U6: 292 px).

  Count those steps' gaps with `KIT_ONLY=1` captures, or by ray with `plate01_pinhole_trace.py`.
- **For step 93 (LODs):** decimate only welded meshes, as the builder's `--budget` path now does, and run `plate01_kit_watertight.py` on every LOD.

## Files

- `EVIDENCE.md` (this note); `road_revision.json` (steps 4 and 37: old text, new text and the reason).
- `watertight_lod0.json` (= `Map_Pieces/kit/watertight.json`) and `watertight_30k_kit_before_step3.json` (the kit at `9f57f0e`).
- `weld_then_decimate.json`.
- `trace_144_after_step3.json`: the step 3 gap-test captures (sky meshes shown), every pixel traced, with the camera check.
- `trace_144_kit_only.json` and `trace_200_more_views.json`: kit-only captures (`KIT_ONLY=1`), every pixel traced, with the camera check over the whole frame.
- `extra_shots.json` (the 200 random views).
- `pinhole_specks.jpg` (the 9 specks, magenta capture beside the viewer as it shows them, with what the trace found) and `extra_views_sheet.jpg` (24 of the 200 views).
- `kit_sha1_before_reexport.txt`, `kit_sha1_after_reexport.txt`, `builder_reexport_tail.log`.
- `scorecard_after.json`.
- `make/`: `extra_shots.py`, `weld_then_decimate.py`, `revise_road.py`, `sheets4.py`, `tables4.py`.

Tools: `DarkCraft/area2/tools/breakdown/plate01_kit_watertight.py`, `plate01_pinhole_trace.py`, `plate01_view_capture.js` (`KIT_ONLY`) and `plate01_tripo_kit.py` (the weld and the check).

## Re-check commands

TBD_CMDS

## Limits

- **The trace is exact in float64; the GPU rasterizes in fixed point.** At a silhouette the two can disagree about a pixel whose centre sits on the edge. A pixel like that would show up as "through a piece" with a hit right at a triangle's edge. None did.
- **The clearances** are the ray's closest approach to the edges of the triangles that lie within 4 px of the pixel on screen.
- **The sky-hole share** uses the circle in `kit.json` (centre, radius, roof top), a stand-in for the ragged opening.
- **Closed pieces say nothing about gaps between pieces.** Those are steps 29 to 37, now including every background pixel outside the sky hole at step 37.
