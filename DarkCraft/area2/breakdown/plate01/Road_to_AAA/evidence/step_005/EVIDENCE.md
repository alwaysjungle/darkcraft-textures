# Step 5 evidence: smooth shading (try 2)

**The step, as `road.json` gives it.**
- **Work:** Smooth vertex normals across texture seams; hard edges only on real creases.
- **Acceptance:** Interior edges with a normal break above 40°: at most 2% per piece. No facets in close-ups C12, C18, C19 (critic).
- **Carried to this step from step 3:** "The exported normals are not the sources' own: they differ from the source GLBs' normals by 1.5-3.5 deg at the median and 20-48 deg at p99 (critic, step 3)." It is answered in [its own section](#the-note-carried-from-step-3).

## Try 1 failed: what the critic found, and what try 2 changed

**The verdict** (`../../verdicts/step_005_try_1.json`): FAIL.
- **Criterion 1 not met.** P01-DRESSING is one of the kit's 12 pieces. Measured whole, with its node transforms applied, it had 1,822 of its 62,454 interior edges with a break above 40°: 2.92%, over the 2% limit.
  - The excess was the dressing's **coded props**, which were flat-shaded: candles, fungus caps, brass pegs and wires, and clay posts.
  - Try 1's tool, `plate01_normal_breaks.py`, measured only the husk mesh of the dressing, and try 1's evidence said the props "keep their normals".
- **The work not done on the dressing.** The props' flat sides were hard edges that are not real creases: facets.
- **Criterion 2 met.** The critic found no facets in C12, C18 and C19. It noted, without blocking:
  - the hard crease runs are short: median 0.28–0.56 m, and 8–32% of the hard edges are in runs under 0.4 m;
  - dark specks in two of C19's crevices;
  - faint polygonal tonal contours on the large near triangles under C18's boulder;
  - the evidence's after `V_plate.png` was captured before the kit's last export.
- **What to fix:** "Give the dressing's coded props smooth shading … Then measure the whole P01-DRESSING (all 66 meshes, node transforms applied) in plate01_normal_breaks.py and the scorecard, and bring it to at most 2%."
  - The critic also counted that keeping hard only the props' edges over 80° would still leave the piece at 2.14%.

**What try 2 changed.**
1. **The coded props are rounded and smooth-shaded** by the builder: `plate01_prop_shading.py` (new). There are no hard edges on them at all ([the coded props](#the-coded-props-try-2)).
2. **Every prop keeps its contact.** Whatever rests on something is moved back to the exact gap it had (`plate01_mesh_gap.py`, new).
3. **The measure takes the whole dressing.** `plate01_normal_breaks.py` and the scorecard measure P01-DRESSING whole: every node with a mesh, its transform applied, every instance. They also count each mesh once.
4. **The kit was re-exported, and every check was run again on it.** The captures were made after the last export, from one capture run. The kit's SHA-1 list was checked before and after it (`captures_try2_log.txt`).

**What try 2 did not change.** Outside the coded props, the kit is try 1's.
- Positions, normals, UVs, indices and images are byte-identical in every GLB. The tangents differ at one or two vertices of three meshes, by at most 0.0053°, which is the exporter's rounding ([T8](#t8-try-1s-kit-against-this-kit-every-glb-try1_vs_try2_glbspy)).
- So every structural measure below (T1–T5) is try 1's, measured again on this kit.
- The close-ups C12, C18 and C19 are the same pixels as try 1's, in colour and in clay ([T9](#t9-try-1s-kit-against-this-kit-in-the-viewer-the-share-of-each-frame-that-changed-sheets5bpy)).
- The critic's notes that do not block are carried to the steps that change those surfaces ([carried forward](#carried-forward)).

**Words used in this note.**
- **Position:** a point of the surface. Mesh vertices whose float32 positions are bit-identical are one position; the export splits a surface into several vertices along its UV seams.
- **Interior edge:** an edge between two positions that exactly two triangles share. Every structural piece, the husk mesh and every coded prop is closed (step 4, T5), so every edge of theirs is interior.
- **Normal break** (the acceptance's measure). At each end of an interior edge, take the angle between the normal one triangle carries there and the normal the other triangle carries there. The edge's break is the larger of its two ends, and it is 0 when both triangles use the same vertex. A break is a hard edge: the shading jumps across it.
- **Normal turn** (the facet measure). Along each triangle's side of an edge, take the angle between the normals at the edge's two ends; the edge's turn is the larger side. When the normal turns by tens of degrees along one 5–20 cm edge, each triangle reads as a facet.
- **Dihedral:** the angle between the two triangles' planes. It is the shape itself, and normals do not change it.
- **Real crease:** a long, smooth line of edges whose triangles meet at more than 40°, found from the geometry alone by `plate01_creases.find_creases` (see [What this step did](#what-this-step-did)).
- **Hard crease edge:** a crease edge whose two sides each carry their own normals. A **soft** crease edge has one normal per position.
- **Wedge:** the corners at one position that share one normal. A position split by a hard crease has one wedge per side.
- **Coded props:** the 64 dressing objects the builder makes in code: 12 candle stubs, 12 flames, 10 amber fungus caps, 14 brass pegs, 14 brass wires, 2 clay posts. The dressing's other meshes are the doll husk (two instances of one mesh) and the hanging roots.
- **Gap:** the exact smallest distance between a prop's triangles and those of what it rests on (`plate01_mesh_gap.mesh_gap`), 0 where they touch or cross.
- **Clay:** a viewer capture with every lit material plain grey (colour maps off, normal and roughness maps kept), under one more light: a directional light that travels with the camera, from its upper left. Clay shows facets and seam lines that the dark colour maps hide.

## In short

- **The whole dressing is within the limit now.** P01-DRESSING, measured as drawn (every node with a mesh, its world transform applied, every instance), has **0 of 122,652** interior edges with a break above 40°. Counting each mesh once, it has **0 of 79,890**. Try 1's kit had 1,822 (1.73% and 2.92%). The largest break anywhere in the dressing is 0° ([T1w](#t1w-the-whole-dressing-as-one-piece-try-2-every-node-with-a-mesh-each-instance-as-drawn)).
- **The coded props are smooth, with no hard edge.** Their rims are rounded with a small bevel, as a modelled prop's are, and the fungus caps were remade. Each carries one normal per position. Their exported normals match a recompute from their triangles within 0.0044° ([T6](#t6-the-coded-props-try-2-rims-rounded-fungus-caps-remade-one-normal-per-position-props_shadingpy-kitjson-shading_normalsprops); `props_crops.jpg`, try 1 | try 2).
- **Every contact is kept.** No prop came loose, and no gap grew by more than 0.08 mm ([T7](#t7-the-coded-props-contacts-try-1s-kit-against-this-kit-props_contactpy-exact-gaps-the-builders-moves-from-kitjson-shading_normalsprops)).
- **Texture seams are smooth.** Before step 5, 3,387 to 11,372 UV-seam edges per piece had a normal break above 0.1°: the export gave each copy of a seam vertex its own normal. Now no edge has a break above 1°, anywhere, except the hard crease edges ([T1](#t1-hard-edges-the-acceptance-measure-interior-edges-with-a-normal-break-above-40-at-most-2-per-piece)).
- **Hard edges only on real creases.**
  - They are at most 1.9% of a piece's interior edges, by construction: 0.64% to 1.90% per piece, and 0 on the husk and the coded props.
  - Edges with a break above 40°: **0.64% to 1.89% per piece** (the limit is 2%), and 0 on the dressing.
  - Every break above 1° lies on one of those hard crease edges. There are none on the soft creases and none off the creases.
- **Facets are smoothed out of the surfaces.**
  - The normal's turn along an edge, p90, fell from 36.4–57.0° to 15.2–25.7° per piece.
  - Off the creases it fell from 23.2–56.5° to 10.5–24.7°. Edges there turning more than 20°: 12.6–40.1% before, 1.7–15.9% now ([T2c](#t2c-the-real-creases-plate01_creasespy-and-the-facet-measure-apart-from-them)).
  - The real creases keep their turn: across the hard ones the shading turns 54.8–75.6° at the median, where their dihedral is 61.0–87.2° ([T2d](#t2d-the-hard-and-the-soft-creases-how-much-of-each-creases-turn-the-shading-keeps)).
  - P01-C, the heap, keeps the most turn: 15.9% of its edges off the creases still turn more than 20°, against 1.7–5.6% on the other pieces. It is carried to step 41, which reshapes it.
- **Close-ups C12, C18 and C19**, in colour and in clay, before and after:
  - `closeup_C12.jpg`, `closeup_C18.jpg`, `closeup_C19.jpg`;
  - `crops_full_res.jpg`, where each frame changed most, at full resolution;
  - all 30 close-ups in `all_closeups_clay.jpg` and `all_closeups_colour.jpg`;
  - all of them from the one capture run of this kit.
- **The kit's normals are the method's own.** A pure-numpy recompute from the geometry alone matches every structural piece's and the husk's GLB normals within 0.0049° ([below](#the-kits-normals-are-the-methods)).
- **Nothing else changed.**
  - Outside the coded props, every triangle, position, winding, UV and image is bit-identical to the kit before step 5 ([T4](#t4-the-same-shape-uvs-and-textures-before-against-after-every-mesh-of-every-glb)). Every piece and every prop is still closed ([T5](#t5-watertight-before-and-after-plate01_kit_watertightpy-step-4s-evidence-watertight_lod0json-against-watertight_afterjson-the-builders-check-of-this-export)).
  - The walk map and the walk grid equal steps 3 and 4's.
  - The collision check equals step 3's except 17 of its 918 values: the dressing's render-side counts and distances, which follow the props.
  - The scorecard equals step 4's except:
    - the files' sizes (the tangents);
    - the dressing's triangles, area and texel density (the props);
    - the new `shading` block.

## What was wrong before

The kit as step 4 left it (commit `b9ee163`) is measured in `normal_breaks_before.json`, and the whole dressing in `normal_breaks_before_whole.json`.
- **Seam lines.** A UV seam splits a position into separate mesh vertices, and the kit's export gave those copies different normals.
  - Per structural piece, 3,387 to 11,372 seam edges had a break above 0.1° (14 on the husk), and 2,060 to 6,948 edges had a break above 1°.
  - At most 0.45% of edges had a break above 40° (665 on P01-FLOOR), so the old structural pieces were already within the 2% limit. The seam lines were thin breaks, mostly under 40°.
  - The sources do not have these: their seam edges carry 0 to 2 breaks above 0.1° per piece, the largest 0.24° (`source_normals.json`).
- **Facets.** The generated surfaces are crumpled at the scale of their triangles. On the walls and the heap, neighbouring faces meet at a median 8–16°, folding at random (T2, dihedral column).
  - The normals followed every fold, the sources' own normals as well. The turn along an edge was 36.4–57.0° at p90 per piece, and 22.1–40.6% of edges turned more than 20° ([T2](#t2-facets-how-far-the-shading-normal-turns-along-one-edge-degrees)).
  - So every triangle drew as a facet under a raking light: see the "before" frames of `closeup_C18.jpg` and `crops_full_res.jpg`.
- **Flat-shaded props.** The coded props carried one normal per face, so every face drew as a facet and every rim and side edge was a hard edge.
  - That was 1,822 edges with a break above 40°, 2.92% of the dressing's interior edges counting each mesh once (T1w):
    - fungus caps 826;
    - candle stubs 384: their rims (their 16 sides meet at 22.5°, under the measure's 40°);
    - brass pegs 336: rims and sides (8 sides, 45° apart);
    - brass wires 252: rims and sides (6 sides, 60° apart);
    - clay posts 24: their box edges.
  - See try 1's panels in `props_crops.jpg` and `props_clay.jpg`.
- **No tangents.** The GLBs carried no tangents. The viewer (three.js r128) then builds each pixel's normal-map frame from the slopes of the triangle under it, which jumps from triangle to triangle.
- **The normal maps do not hide any of this.** They were made for the sources' normals and are nearly flat: their tilt from straight out of the surface is p50 0.3–0.7°, p90 1.2–4.6° by piece (`normal_map_flatness.json`). The shading is the vertex normals'.

## What this step did

1. **`plate01_creases.py` (new): the real creases, and shading normals that stop at them.** Pure numpy.
   - **`find_creases` finds the real creases.**
     - Every interior edge whose faces meet at more than 40° is a candidate. On the walls that is 12.5–20.2% of the edges (24.9% on the heap, P01-C), mostly the crumple's own sharp folds (`crease_lines.json`, `kit_shading_record.json`).
     - The candidates are cut into chains wherever other than two of them meet. Two chains that run on at a junction (within 30°, over their first 0.1 m) are joined into one line.
     - A line is a real crease when it is at least 0.4 m long and straight or gently curving: over at least 90% of its 0.25 m stretches, its length is at most 1.12 times the straight distance between the stretch's ends.
     - Result: 97 to 848 crease lines per piece, 52 to 950 m in all, 0.6% to 4.8% of the interior edges; none on the husk ([T2c](#t2c-the-real-creases-plate01_creasespy-and-the-facet-measure-apart-from-them)). They are the floor's flagstone joints, the walls' strata lips and block edges, and the roof's rims and its oculus (`creases_found.jpg`: plan and elevation, candidates in blue, hard creases red, soft orange).
   - **`pick_hard` spends the hard edges.**
     - The budget is 1.9% of the piece's interior edges, under the road's 2%.
     - It goes to the crease positions where one shared normal would shade worst: the area of the triangles round the position, times their shading error, drops most when the position is split. That puts sharp creases on large triangles first.
     - A position is split only where at least two of its edges are hard.
   - **`shade` makes the normals.**
     - Each wedge's normal starts as the mean of its faces, weighted by their corner angles, so it does not depend on how the surface is cut into triangles.
     - It is then averaged twice with its neighbours, but never across a crease:
       - a wedge on a crease averages only along its crease;
       - a hard crease's side wedges average only with their own side, and take nothing from the one shared normal of a crease position left whole, such as a hard line's ends, which is both sides' mean;
       - the other wedges average only with wedges off the creases.
     - So across a soft crease the shading turns within the triangles that touch it, a bevel one triangle wide (about 5–20 cm here); across a hard crease it turns at the crease itself. The surfaces either side are smoothed, and away from the hard creases there is one normal per position, so no seam lines.
2. **`plate01_tripo_kit.py`, the builder, uses it on every export.**
   - Its new `shading_normals()` welds positions where bit-identical, calls `plate01_creases.shade` (2 passes) and writes the result as the mesh's own per-corner normals: a float `custom_normal` attribute, exact, which the glTF exporter writes out.
   - It does this for the 11 structural pieces and for the husk mesh in the dressing (both husks share one mesh). The coded props are shaded by `plate01_prop_shading.py` (item 7).
   - The export now writes tangents (MikkTSpace), and each GLB is passed through `plate01_glb_tangents.fix` as it is written.
   - What it did is recorded in `kit.json` under `shading_normals` (the props under `shading_normals.props`) and `tangents_made_perpendicular` (copied here as `kit_shading_record.json`).
   - `--normal-guard` keeps an option tried and left off (see [the guard](#the-guard-tried-left-off)).
3. **`plate01_glb_tangents.py` (new).** MikkTSpace leaves a tangent off the perpendicular where all of a vertex's triangles have zero UV area: 1 to 35 vertices per piece, |t·n| up to 0.999. The fix projects each tangent onto its normal's plane, keeps its handedness, and records what it changed ([T3](#t3-tangents-none-were-exported-before-this-step)).
4. **`plate01_normal_breaks.py` (new).** The measure: breaks, turns, dihedrals, corners facing away, tangents, and the same measures apart on the real creases and off them, from the GLBs' raw float32 attributes. Pure numpy, about 15 s for the kit.
   - Since try 2 it measures **P01-DRESSING whole** (item 9). It keeps the husk mesh's own measure under the dressing's `husk`.
5. **`plate01_view_capture.js` has a new `CLAY=1` option** (the clay captures).
6. **`plate01_road.py scorecard` now also reports `shading`.** Per piece it gives the share of edges with a break above 40° and the turn off the creases at p90, so every later step re-checks this one in its scorecard. For the dressing it gives both shares, as drawn and each mesh once.
7. **`plate01_prop_shading.py` (new, try 2): the coded props rounded and smooth-shaded.** The builder calls it after the props are placed ([the coded props](#the-coded-props-try-2)).
8. **`plate01_mesh_gap.py` (new, try 2): exact gaps between two triangle meshes.** Pure numpy. The builder uses it to keep each prop's contact, and `make/props_contact.py` uses it to check them.
9. **The whole-dressing measure (try 2).**
   - **What is measured.** `plate01_normal_breaks.py` takes every node of `P01-DRESSING.glb` that has a mesh, each instance as drawn.
     - Where the node's world transform changes angles (an uneven scale), it is applied: the matrix to the positions, its inverse transpose to the normals.
     - Where it does not (a rotation and one scale), the mesh is measured in its own space, where every angle is the same.
     - Each instance's positions are joined where bit-identical and measured as their own surface.
   - **What it reports.** The counts summed as drawn (every instance) and with each mesh counted once (the two husks share one mesh), and the same per kind of object.
   - **The limit** applies to both counts.

The kit was re-exported with the builder: try 1 in `builder_reexport_tail.log`, try 2 as export 15. The SHA-1 lists are in `kit_sha1_before.txt` (step 4's kit) and `kit_sha1_after.txt` (this kit). Try 1's kit is commit `6871231`.

## How the method was chosen: the exports tried and replaced

The sheets show five of this step's exports, and the guard experiment. Each was captured in clay (`make/sheets5.py` names the capture sets). Those sheets were made in try 1, and their "after" panels are try 1's frames.
- In every view without a coded prop in it, those frames are the same pixels as this kit's (T9), so they stand.
- Where a prop is in view, they show it flat-shaded, as try 1 had it.

1. **Plain averaging (replaced).** Every normal was averaged with all its neighbours, two passes, creases or not.
   - No hard edges and no seam lines, and the flattest surfaces (T2).
   - It blurred the real creases. Across the edges that are now the hard ones the shading turned only 20.3–33.3° at the median, where the dihedral is 61.0–87.2° ([T2d](#t2d-the-hard-and-the-soft-creases-how-much-of-each-creases-turn-the-shading-keeps)).
   - In clay the flagstone joints and strata lips went soft: `creases_kept.jpg` and `creases_kept_crops.jpg` (before | plain averaging | soft creases only | after).
   - The number of passes was chosen on this export: `smoothing_choice_C12.jpg`, `smoothing_choice_C18.jpg` and `smoothing_choice_C19.jpg`.
     - Panels: 1 pass, as exported then; 1 pass recomputed in the viewer; 2 and 3 passes; normals taken from a λ/μ (Taubin) smoothed copy of the positions, 40 and 100 iterations.
     - These were made in the viewer by `make/diag_capture.js` (no compose script was kept).
     - One pass left faint facets on large triangles, under C18's boulder and on C19. Two did not, and more passes or the Taubin normals only softened form further. So the builder uses 2.
2. **Soft creases only (replaced).** The averaging stopped at the real creases, every crease soft, one normal per position.
   - The creases came back (the third panels of `creases_kept.jpg`).
   - But across the sharpest creases one shared normal is the mean of both sides, so the lit side's shading spilled into the side in shadow.
   - `hard_creases.jpg` shows the six frames where this export and the kit now differ most (soft creases only | after).
3. **Whole lines hard (not kept).** The sharpest crease lines were made hard whole, judged by the median dihedral along the line, and the rest soft.
   - It left soft the wedge under C18's boulder: a short crease, median 46°, on 25 cm triangles.
   - Bottom row of `hard_creases.jpg`, second panel.
4. **Export 8 (replaced).** It had the hard edges of the kit now (`pick_hard`), but each side's normals were also averaged along the crease with the one shared normal at a hard line's ends (both sides' mean).
   - That turned the side in shadow back toward the light. The wedge under C18's boulder stayed bright: its normal was 42.9° and 42.8° from its two largest triangles.
   - `side_wedges.json` and [T2e](#t2e-the-fix-after-export-8-a-hard-creases-side-normals-take-nothing-from-the-shared-normal-at-a-hard-lines-ends); bottom row of `hard_creases.jpg`, third panel.
5. **The kit now.** A side's normals take nothing from a shared one.
   - The C18 wedge is 7.1° and 6.9° from those triangles (bottom row of `hard_creases.jpg`, last panel: the underside of the boulder dark and even, its edge crisp).
   - Only corners on the creases changed from export 8: 3,543 to 18,057 per piece, 0 off the creases (T2e).

### The guard (tried, left off)

Smoothing turns some normals more than 90° from one of their own triangles: such a corner is shaded as facing away, as if lit from behind.
- **How many.** These corners are 0.24% to 2.30% of the corners per piece now. The source GLBs have 0.30% to 1.81%, and the kit before step 5 had 0.51% to 1.81% ([T2b](#t2b-corners-shaded-as-facing-away-vertex-normal-more-than-90-from-its-own-triangle-and-the-guard-that-was-tried)).
- **Where.** They sit on small triangles in tight folds: the triangles with such a corner cover 0.11% to 1.42% of a piece's surface, and their median area is 0.29 to 0.67 of the median triangle's.
- **What the guard did.** It moved such normals back toward a direction facing all their triangles. On the plain averaging it cut the corners facing away to 0.00–0.40% per piece.
- **Why it is off.** To do that, it turned normals by up to 172.6° and re-shaded 1.4% to 9.3% of each piece's surface (`guard_moves.json`).
  - In clay the guard put dark, jagged patches on surfaces that were smooth: `guard_change.jpg`, the four close-ups it changed most, plain averaging | guard. C12's panel shows it on a flat wall.
  - It also raised the turn along the edges (T2, guard column: P01-C's p99 from 48.9° to 90.0°).
- **Dark specks in crevices.** `crevice_specks.jpg` shows four spots in C18 and C19, picked by eye, where the clay frames have dark specks: before | plain averaging | soft creases only | after.
  - The specks sit at the bottom of concave folds and look much the same in all three smoothed variants.
  - In the before frames those spots are thin dark lines, and smoothing widened them into specks: try 1's critic saw them as new, in two of C19's crevices (rows 1–2).
  - They are not facets, and the guard, which turns such normals, darkened smooth rock instead. They are carried to step 65, whose acceptance is no lighting inversion under a moving light.

## Criterion 1: interior edges with a normal break above 40°, at most 2% per piece

**Measured on every interior edge** of the 11 structural pieces (141,993 to 148,152 interior edges each) and of P01-DRESSING. The dressing is measured whole, as drawn: 67 mesh instances from 66 meshes, 122,652 interior edges. Its husk mesh (42,762 edges) is also measured apart, as in try 1. All of it is from the GLBs as shipped: `normal_breaks_after.json` (`plate01_normal_breaks.py`).

- **After: 0.64% to 1.89% per structural piece, and 0 on the dressing** (0 of 122,652 as drawn, 0 of 79,890 counting each mesh once). `all_pass` is true.
- **Every break above 1° is on a hard crease edge** that the method chose: the break count above 1° equals the hard-edge count on every piece. No break above 1° is on a soft crease edge or off the creases, and the dressing has none at all.
  - The hard edges are the method's own: `plate01_normal_breaks.py` recomputes the creases and `pick_hard` from the geometry, independently of the normals, and finds the breaks exactly there.
  - So the share can never exceed the hard-edge budget, 1.9%: on every export, by construction.
- **Seams:** after the step, the only seam edges with a break above 0.1° are those hard crease edges (T1, `seam_edges_with_a_break_above_0.1_deg` in `normal_breaks_after.json`).
- **The dressing, before and after** (T1w):
  - The same tool measured three kits: step 4's (`normal_breaks_before_whole.json`), try 1's (`normal_breaks_try1_whole.json`) and this one.
  - It finds try 1's 1,822 broken edges and the critic's 62,454 interior edges, each mesh once.
  - Now there are none. The props' new edges, from the rounding and the remade caps, are smooth too: 79,890 interior edges each mesh once.

### T1 hard edges: the acceptance measure (interior edges with a normal break above 40°, at most 2% per piece)

| Piece | Interior edges | Normal break above 40°: source GLB | before | plain averaging | soft creases only | after | after, share of interior edges | The method's hard crease edges (share) | Break above 1° after: on them | on the soft crease edges | off the creases | Before: seam edges | of them broken (above 0.1°) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 143,451 | 0 | 11 (0.008%) | 0 | 0 | 2,686 | **1.87%** | 2,725 (1.90%) | 2,725 | 0 | 0 | 8,858 | 7,780 |
| P01-N | 142,173 | 0 | 44 (0.031%) | 0 | 0 | 2,673 | **1.88%** | 2,701 (1.90%) | 2,701 | 0 | 0 | 10,530 | 10,221 |
| P01-NE | 142,089 | 0 | 34 (0.024%) | 0 | 0 | 2,652 | **1.87%** | 2,699 (1.90%) | 2,699 | 0 | 0 | 8,791 | 8,348 |
| P01-W | 143,922 | 0 | 47 (0.033%) | 0 | 0 | 2,716 | **1.89%** | 2,734 (1.90%) | 2,734 | 0 | 0 | 11,855 | 11,372 |
| P01-C | 145,494 | 0 | 4 (0.003%) | 0 | 0 | 924 | **0.64%** | 934 (0.64%) | 934 | 0 | 0 | 9,307 | 8,078 |
| P01-E | 147,276 | 0 | 18 (0.012%) | 0 | 0 | 2,772 | **1.88%** | 2,798 (1.90%) | 2,798 | 0 | 0 | 7,418 | 6,703 |
| P01-SW | 148,152 | 0 | 22 (0.015%) | 0 | 0 | 2,772 | **1.87%** | 2,814 (1.90%) | 2,814 | 0 | 0 | 7,464 | 6,861 |
| P01-S | 146,178 | 0 | 65 (0.044%) | 0 | 0 | 2,734 | **1.87%** | 2,777 (1.90%) | 2,777 | 0 | 0 | 13,249 | 11,190 |
| P01-SE | 145,035 | 0 | 0 (0.000%) | 0 | 0 | 2,720 | **1.88%** | 2,755 (1.90%) | 2,755 | 0 | 0 | 8,264 | 5,719 |
| P01-ROOF | 141,993 | 0 | 136 (0.096%) | 0 | 0 | 2,673 | **1.88%** | 2,697 (1.90%) | 2,697 | 0 | 0 | 5,396 | 5,362 |
| P01-FLOOR | 147,777 | 0 | 665 (0.450%) | 0 | 0 | 2,773 | **1.88%** | 2,807 (1.90%) | 2,807 | 0 | 0 | 3,904 | 3,387 |
| husk (dressing, both husks share this mesh) | 42,762 | 0 | 0 (0.000%) | 0 | 0 | 0 | **0.00%** | 0 (0.00%) | 0 | 0 | 0 | 3,274 | 14 |

All pieces within the limit after (the husk alone here; the whole dressing in T1w): True. Every hard edge lies on a real crease, where the method put it (plate01_creases.pick_hard: up to 1.9% of the piece's interior edges, spent where one shared normal would shade worst); the soft creases and the rest of the surface, UV seams included, carry one normal per position. Before, the hard edges were made by the kit's export at UV seams, where the source GLBs have none; the facets were not hard edges at all (T2 measures them).

### T1w the whole dressing as one piece (try 2): every node with a mesh, each instance as drawn

| Kind | Instances | Interior edges: before step 5 | try 1 | now | Normal break above 40°: before step 5 | try 1 | now | Largest break now | Turn along an edge p50/p90/p99: before step 5 | try 1 | now |
|---|---|---|---|---|---|---|---|---|---|---|---|
| amber fungus cap | 10 | 2,340 | 2,340 | 13,200 | 826 | 826 | **0** | 0° | 0/0/0 | 0/0/0 | 9.5/39.06/53.84 |
| brass peg | 14 | 588 | 588 | 2,016 | 336 | 336 | **0** | 0° | 0/0/0 | 0/0/0 | 43.55/57.98/58.41 |
| brass wire | 14 | 420 | 420 | 1,512 | 252 | 252 | **0** | 0° | 0/0/0 | 0/0/0 | 43.29/66.96/67.67 |
| candle stub | 12 | 1,080 | 1,080 | 4,608 | 384 | 384 | **0** | 0° | 0/0/0 | 0/0/0 | 25.72/33.19/36.31 |
| clay post | 2 | 36 | 36 | 564 | 24 | 24 | **0** | 0° | 0/0/0 | 0/0/0 | 29.66/39.53/41.15 |
| flame | 12 | 2,520 | 2,520 | 2,520 | 0 | 0 | **0** | 0° | 0/0/0 | 0/0/0 | 35.27/37.17/51.26 |
| hanging roots | 1 | 12,708 | 12,708 | 12,708 | 0 | 0 | **0** | 0° | 26.84/56.06/70.78 | 26.84/56.06/70.78 | 26.84/56.06/70.78 |
| husk | 2 | 85,524 | 85,524 | 85,524 | 0 | 0 | **0** | 0° | 12.5/50.82/117.17 | 9.13/27.9/67.47 | 9.13/27.9/67.47 |
| **whole dressing, every instance** | 67 | 105,216 | 105,216 | 122,652 | 1,822 (1.73%) | 1,822 (1.73%) | **0 (0.00%)** | 0° | 12.42/51.01/110.75 | 9.24/33.79/67.59 | 10.75/38.47/66.96 |
| **whole dressing, each mesh once** | 66 | 62,454 | 62,454 | 79,890 | 1,822 (2.92%) | 1,822 (2.92%) | **0 (0.00%)** | 0° | – | – | – |

The whole dressing within the limit now: True (both counts at most 2%); try 1: False. The same tool measured all three kits (normal_breaks_before_whole.json: the kit as step 4 left it; normal_breaks_try1_whole.json: try 1's kit; normal_breaks_after.json: now). Interior edges grow where the props' rims were rounded and the fungus caps remade (T6). The two husks share one mesh: 'each mesh once' counts it once, 'every instance' twice. A flat-shaded face's normal does not turn along its own edges, so the props' turn was 0 before: all of their shading change was in the breaks. Now each round is shaded smooth over its few sides, so along an edge round the ring the normal turns by the angle between neighbouring sides: 22.5° on the candle stubs (16 sides), 45° on the brass pegs (8), 60° on the brass wires (6), a little more where a rim's bevel turns too. That turn is the round itself, drawn as one blended tone where flat shading drew each side as its own facet; the outline stays a polygon of those sides (carried to step 50). The hanging roots are the art's traced strands as relief ribbons (plate01_blender.py: a 2 px grid inflated toward the plate camera by each point's distance to the strand's edge), so their surface turns from facing the camera to edge-on within a strand's few pixels: that turn is their shape, and step 5 left them as they were (same shape, same normals).

## Criterion 2: no facets in close-ups C12, C18 and C19

**The frames.** The close-ups are the audit's (`DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json`), captured in the viewer at 1280×720.
- **Before:** step 4's kit (try 1's capture set).
- **After:** this kit, all from one capture run after the last export, with the kit's SHA-1 list checked against `kit_sha1_after.txt` before and after it (`captures_try2_log.txt`, `make/captures_try2.sh`).
  - C12, C18 and C19 are the same pixels as try 1's after frames, in colour and in clay (T9): no coded prop is in them, and nothing else changed.
- **Where they look.** C12 looks at the south wall, P01-S: its target, x 13.1, y 3.1, lies in P01-S's plan bounds in `kit.json`. C18 and C19 look at the west wall, P01-W.
- **The sheets.**
  - `closeup_C12.jpg`, `closeup_C18.jpg` and `closeup_C19.jpg` each show colour before | after over clay before | after, at half size. The full frames are in `captures/`: before and after, colour and clay, plus P_C3, P_F1 and the plate view.
  - `crops_full_res.jpg`: for each of the three, the 560×400 window of the clay frame that changed most, at full resolution, before | after.
    - **Before:** every triangle draws as a flat plate, with its own tone and a hard outline (C18's boulder underside, C12's strata).
    - **After:** the surfaces read as continuous rock, and the strata lips and block edges stay crisp lines.
  - `all_closeups_clay.jpg` and `all_closeups_colour.jpg`: all 30 close-ups (C01–C21 and the nine prop close-ups), before | after, at 384×216.

**What remains crisp in the after frames is the real creases, by design.**
- At a hard crease the line follows the mesh's own edges, 5–20 cm long, so up close it can show small kinks.
- C17 and C21, in `hard_creases.jpg`, show this most: the lips of the strata ledges, as in the geometry. In colour, C17's wall is in deep shadow there.
- P_C3's bright band in the same sheet is real geometry: a narrow face that now keeps its own normal across a hard crease, lit by the clay light.

**The facet measure.**
- [T2](#t2-facets-how-far-the-shading-normal-turns-along-one-edge-degrees) gives the whole surface, [T2c](#t2c-the-real-creases-plate01_creasespy-and-the-facet-measure-apart-from-them) apart from the creases, [T2d](#t2d-the-hard-and-the-soft-creases-how-much-of-each-creases-turn-the-shading-keeps) the creases, and [T2e](#t2e-the-fix-after-export-8-a-hard-creases-side-normals-take-nothing-from-the-shared-normal-at-a-hard-lines-ends) the side normals.
- For the two close-up walls, off the creases, the turn is 10.6° at p90 on P01-S and 14.2° on P01-W, against 32.5° and 35.9° before. The edges there turning more than 20° fell from 21.0% to 2.1% (P01-S) and from 23.7% to 4.8% (P01-W).

### T2 facets: how far the shading normal turns along one edge (degrees)

| Piece | Turn p50/p90/p99: source GLB | before | plain averaging | soft creases only | after | guard (left off) | Edges turning more than 20°: source GLB | before | plain averaging | soft creases only | after | guard (left off) | Dihedral p50/p90/p99 (the shape; before = after) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 9.61/40.88/91.23 | 10.05/41/90.81 | 4.94/17.01/30.53 | 4.32/22.81/57.18 | 4.22/20.49/56.24 | 5.11/18.89/48.03 | 27.8% | 28.1% | 6.5% | 11.7% | 10.3% | 8.8% | 10.06/59.18/116.7 (=) |
| P01-N | 7.03/37.4/84.1 | 8.41/37.43/84.1 | 4.35/16.45/30.29 | 3.63/22.68/62.44 | 3.53/20.01/62.67 | 4.4/17.29/37.08 | 22.8% | 24.3% | 6.0% | 11.4% | 10.0% | 7.1% | 7.83/47.09/106.54 (=) |
| P01-NE | 9.81/46.22/114.27 | 9.94/47.01/114.87 | 4.9/18.2/35.4 | 4.46/26.32/58.03 | 4.31/24.27/59.71 | 4.98/20.36/75.89 | 28.7% | 29.2% | 8.1% | 14.1% | 13.0% | 10.3% | 9.88/59.47/125.02 (=) |
| P01-W | 10.39/42.78/111.38 | 10.4/43.67/112.01 | 4.48/18.26/37.09 | 4.01/24.28/66.13 | 3.88/20.19/55.69 | 4.7/21.47/68.49 | 28.8% | 28.9% | 8.1% | 12.5% | 10.1% | 11.3% | 10.15/64.32/127.28 (=) |
| P01-C | 15.47/56.9/114.21 | 15.48/56.95/114.25 | 7.41/25.17/48.85 | 7.36/26.06/55.38 | 7.34/25.69/51.82 | 7.78/31.78/89.98 | 40.6% | 40.6% | 16.5% | 17.2% | 16.9% | 21.1% | 15.82/68.54/123.93 (=) |
| P01-E | 10.09/42.04/101.62 | 9.98/42.32/100.68 | 5.24/18.64/35.46 | 4.92/23.73/70.5 | 4.79/22.24/66.34 | 5.3/19.58/48.93 | 28.3% | 28.1% | 8.4% | 12.8% | 11.8% | 9.5% | 9.53/52.85/108.99 (=) |
| P01-SW | 9.23/41.47/90.98 | 9.29/40.61/90.86 | 4.45/16.43/31.18 | 4.04/23.3/58.29 | 3.99/22.1/60.25 | 4.58/17.8/43.03 | 27.2% | 26.6% | 6.1% | 12.0% | 11.3% | 7.8% | 11.36/60.64/121.43 (=) |
| P01-S | 8.52/39.38/86.01 | 8.74/39.03/86.1 | 3.39/14.42/29.93 | 3.02/18.66/54.17 | 2.94/15.18/49.83 | 3.66/18.71/70.42 | 26.3% | 25.7% | 4.7% | 9.3% | 6.7% | 9.0% | 10.1/66.66/125.75 (=) |
| P01-SE | 8/41.09/95.64 | 8.05/40.95/95.37 | 3.7/16.33/31.35 | 3.18/24.37/60.82 | 3.1/22.31/62.55 | 3.92/18.55/50.67 | 25.5% | 25.5% | 6.0% | 12.1% | 11.2% | 8.6% | 9.78/66.97/124.67 (=) |
| P01-ROOF | 8.13/33.81/87 | 6.88/36.43/91.71 | 4.55/15.56/30.75 | 4.13/24.84/64.78 | 4.07/21.95/63.02 | 4.57/16.07/33.17 | 20.8% | 22.1% | 5.3% | 12.2% | 11.0% | 6.0% | 4.07/34.44/112.81 (=) |
| P01-FLOOR | 9.54/55.18/102.55 | 8.07/46.7/99.94 | 3.63/16.27/31.41 | 2.99/19.9/65.79 | 2.94/17.08/61.09 | 3.61/17.99/43.96 | 32.8% | 27.9% | 6.1% | 10.0% | 8.2% | 8.2% | 2.66/30.97/110.59 (=) |
| husk (dressing, both husks share this mesh) | 12.5/50.82/117.1 | 12.5/50.82/117.1 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 9.19/30.87/87.02 | 34.6% | 34.6% | 18.2% | 18.2% | 18.2% | 19.5% | 9.64/47.29/99.51 (=) |

Source GLB columns are measured in the source's own frame (the kit scales each source unevenly to fit, which changes angles a little), so compare them loosely. Over the whole surface "after" turns more than the plain averaging at p90 and p99: those are the edges at the real creases, which now keep their turn by design; T2c splits them off.

### T2c the real creases (plate01_creases.py), and the facet measure apart from them

| Piece | Crease lines | Crease edges (share of interior edges) | Total length | Their dihedral p50/p90 | Turn along the edges off the creases p50/p90/p99: before | plain averaging | soft creases only | after | off the creases, edges turning more than 20°: before | plain averaging | soft creases only | after |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 621 | 4,411 (3.1%) | 480.1 m | 72.29/106.64 | 8.23/33.44/77.58 | 4.08/14.42/26.43 | 3.42/13.4/26.81 | 3.42/13.4/26.81 | 22.2% | 3.7% | 3.3% | 3.3% |
| P01-N | 447 | 5,145 (3.6%) | 353.8 m | 77.29/105.1 | 6.74/29.73/73.64 | 3.41/13.92/27.1 | 2.78/12.61/26.26 | 2.78/12.61/26.26 | 18.2% | 3.5% | 3.0% | 3.0% |
| P01-NE | 715 | 5,218 (3.7%) | 549 m | 66.41/101.15 | 8.11/40.34/116.01 | 4.08/15.83/34.02 | 3.38/14.94/34.22 | 3.38/14.94/34.22 | 24.0% | 5.8% | 5.4% | 5.4% |
| P01-W | 489 | 3,852 (2.7%) | 386.2 m | 75.39/115.74 | 8.76/35.92/92.87 | 3.75/14.87/30.92 | 3.3/14.17/31.94 | 3.3/14.17/31.94 | 23.7% | 4.9% | 4.8% | 4.8% |
| P01-C | 97 | 934 (0.6%) | 52.4 m | 61.03/91.34 | 15.27/56.47/114.24 | 7.28/24.85/48.53 | 7.15/24.73/48.4 | 7.15/24.73/48.4 | 40.1% | 16.1% | 15.9% | 15.9% |
| P01-E | 552 | 4,644 (3.1%) | 397.2 m | 74.91/106.29 | 8.49/35/84.15 | 4.5/16.55/31.14 | 4.07/15.99/30.54 | 4.07/15.99/30.54 | 23.2% | 6.0% | 5.6% | 5.6% |
| P01-SW | 848 | 5,539 (3.7%) | 633.5 m | 68.57/115.69 | 7.53/31.57/76.49 | 3.63/13.19/26.25 | 3.15/11.97/26.3 | 3.15/11.97/26.3 | 20.1% | 3.2% | 2.8% | 2.8% |
| P01-S | 502 | 3,636 (2.5%) | 413.8 m | 74.93/114.4 | 7.33/32.53/78.14 | 2.86/11.8/24.53 | 2.49/10.62/24.29 | 2.49/10.62/24.29 | 21.0% | 2.4% | 2.1% | 2.1% |
| P01-SE | 829 | 5,268 (3.6%) | 640.9 m | 74.2/112.66 | 5.93/30.02/80.48 | 2.77/12.69/25.83 | 2.3/10.97/25.65 | 2.3/10.97/25.65 | 17.8% | 2.8% | 2.4% | 2.4% |
| P01-ROOF | 781 | 6,754 (4.8%) | 949.9 m | 70.9/120.88 | 5.02/23.22/61.37 | 3.74/12.43/24.95 | 3.24/10.51/22.96 | 3.24/10.51/22.96 | 12.6% | 2.6% | 1.7% | 1.7% |
| P01-FLOOR | 465 | 3,746 (2.5%) | 401.2 m | 73.5/119.55 | 6.45/38.08/90.03 | 2.93/13.62/27.35 | 2.38/11.04/25.21 | 2.38/11.04/25.21 | 22.2% | 3.6% | 2.4% | 2.4% |
| husk (dressing, both husks share this mesh) | 0 | 0 | 0 m | – | 12.5/50.82/117.1 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 34.6% | 18.2% | 18.2% | 18.2% |

"Off the creases": edges with neither end on a crease (hard or soft), the surfaces. Off the creases "after" equals "soft creases only": the hard creases change only the normals of the corners on them.

### T2d the hard and the soft creases: how much of each crease's turn the shading keeps

| Piece | Hard crease edges (share of interior edges) | their dihedral p50/p90 | shading turn across p50/p90: before | plain averaging | soft creases only | after | Soft crease edges | their dihedral p50/p90 | shading turn across p50/p90: before | plain averaging | soft creases only | after |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 2,725 (1.90%) | 77.85/110.67 | 70.62/104.45 | 26.41/50.72 | 56.48/92.26 | **67.49/103.93** | 1,686 | 62.36/96.83 | 60.71/94.03 | 23.07/45.45 | 45.81/85.81 | 51.29/87.5 |
| P01-N | 2,701 (1.90%) | 79.29/108.78 | 56.05/92.01 | 20.33/46.71 | 48.25/86.6 | **65.88/97.52** | 2,444 | 74.43/101.51 | 42.02/87.67 | 22.45/42.12 | 48.22/82.84 | 53.62/94.34 |
| P01-NE | 2,699 (1.90%) | 66.44/97.54 | 63.04/93.25 | 21.77/49.57 | 47.02/89.87 | **54.81/91.29** | 2,519 | 66.39/104.7 | 42.46/98.22 | 14.51/42.39 | 33.91/86.6 | 38.79/89.49 |
| P01-W | 2,734 (1.90%) | 81.59/121.3 | 83.77/156.14 | 33.27/68.6 | 72.03/124.72 | **75.55/116.34** | 1,118 | 60.39/96.74 | 55.56/121.36 | 23.21/50.41 | 46.32/91.01 | 50.09/91.71 |
| P01-C | 934 (0.64%) | 61.03/91.34 | 65.61/109.98 | 28.75/60.6 | 55.71/100.74 | **59.65/96.36** | 0 | – | – | – | – | – |
| P01-E | 2,798 (1.90%) | 78.65/110.15 | 62.59/113.46 | 21.68/48.28 | 54.84/95.96 | **65.14/109.53** | 1,846 | 67.87/99.04 | 54.98/116.57 | 24.09/50.91 | 54.29/103.22 | 59.98/114.5 |
| P01-SW | 2,814 (1.90%) | 74.89/124.36 | 66.03/107.34 | 22.42/50.24 | 49.02/90.93 | **63.84/101.25** | 2,725 | 64.17/101.01 | 47.57/98.21 | 18.8/46.87 | 38.8/84.41 | 45.6/88.94 |
| P01-S | 2,777 (1.90%) | 77.75/116.51 | 62.38/95.58 | 21.09/51.38 | 55.72/91.3 | **69.52/107.3** | 859 | 66.28/102.59 | 42.11/88.71 | 12.53/38.78 | 30.67/75.12 | 32.86/88.64 |
| P01-SE | 2,755 (1.90%) | 85.13/119.24 | 71.98/110.23 | 24.34/51.22 | 56.14/95.22 | **69.72/105.7** | 2,513 | 64.35/99.78 | 54.52/93.53 | 18.79/44.59 | 41.09/85.84 | 45.71/88.36 |
| P01-ROOF | 2,697 (1.90%) | 87.2/132.46 | 68.9/127.88 | 22.4/52.34 | 55.93/113.77 | **71.28/122.4** | 4,057 | 63.11/103.87 | 49.12/103.78 | 17.53/42.45 | 40.74/85.44 | 44.98/97.11 |
| P01-FLOOR | 2,807 (1.90%) | 78.34/124.37 | 71.98/115.79 | 23.46/49.98 | 57.31/96.23 | **74.9/123.73** | 939 | 60.84/96.66 | 64.36/105.88 | 17.28/39.86 | 44.65/79.75 | 51.02/100.9 |
| husk (dressing, both husks share this mesh) | 0 | – | – | – | – | – | 0 | – | – | – | – | – |

"Shading turn across": the angle between the normals at the far corners of the crease edge's two triangles, one triangle each side; the crease's own dihedral is what a perfectly crisp crease shows. Before, the turn was large everywhere because the normals followed every facet (T2). The method's hard and soft crease edges are decided by the geometry (plate01_creases.pick_hard), so they are the same edges in every column. The soft creases turn a little more after than with every crease soft: where a soft crease meets a hard one, the corners on the hard crease carry their own side's normal instead of one shared by both sides.

### T2e the fix after export 8: a hard crease's side normals take nothing from the shared normal at a hard line's ends

| Piece | Side wedges (the two sides of the hard creases) | of them turned more than 20° from their own faces by the averaging: export 8 | now | Corners of triangles over 100 cm² more than 45° from their own triangle, at side wedges: export 8 | now | at any wedge: export 8 | now | Corners whose normal changed (above 0.01°) | of them off the creases |
|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 4,422 | 1,030 | **183** | 14 | **7** | 370 | 374 | 14,612 of 286,902 | 0 |
| P01-N | 4,403 | 972 | **139** | 1 | **0** | 21 | 20 | 13,667 of 284,346 | 0 |
| P01-NE | 4,185 | 989 | **136** | 15 | **13** | 213 | 219 | 16,546 of 284,178 | 0 |
| P01-W | 4,623 | 852 | **130** | 15 | **10** | 316 | 312 | 12,701 of 287,844 | 0 |
| P01-C | 1,675 | 118 | **61** | 0 | **0** | 0 | 0 | 3,543 of 290,988 | 0 |
| P01-E | 4,533 | 1,027 | **145** | 4 | **0** | 97 | 96 | 15,364 of 294,552 | 0 |
| P01-SW | 4,281 | 1,301 | **137** | 28 | **7** | 502 | 498 | 18,057 of 296,304 | 0 |
| P01-S | 4,839 | 769 | **255** | 21 | **22** | 233 | 239 | 11,398 of 292,356 | 0 |
| P01-SE | 4,283 | 1,364 | **172** | 31 | **9** | 675 | 669 | 16,882 of 290,070 | 0 |
| P01-ROOF | 4,207 | 1,215 | **103** | 46 | **2** | 418 | 382 | 14,515 of 283,986 | 0 |
| P01-FLOOR | 4,641 | 915 | **207** | 7 | **0** | 62 | 55 | 14,154 of 295,554 | 0 |
| husk (dressing, both husks share this mesh) | 0 | 0 | **0** | 0 | **0** | 0 | 0 | 0 of 85,524 | 0 |

C18, the dark side of the 82° hard crease under the boulder (P01-W, the wedge whose two largest triangles are 255.7 and 128.5 cm²): its normal was 42.9° and 42.8° from those triangles in export 8, turned 35.9° by the averaging toward the lit side; now 7.1° and 6.9° (turned 0°). The side wedges still turned more than 20° average along their crease with side wedges of their own side only. Of the 2,864 corners still more than 45° from a big triangle (all pieces), 2,133 are off the creases and 1,208 were that far already with their own faces' mean, before any averaging: points of the surface sharper than one normal can follow.

### T2b corners shaded as facing away (vertex normal more than 90° from its own triangle), and the guard that was tried

| Piece | Source GLB | before | unsmoothed (the builder's wedges before averaging) | plain averaging | soft creases only | after | Triangles with such a corner, after: share of the surface area | their median area / all triangles' median | Guard on the plain averaging (left off): corners facing away | positions it moved | their turn p50/p90/max | surface it re-shaded (triangles touching a moved position) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 1.00% | 0.97% | 0.41% | 0.90% | 0.83% | 0.80% | 0.41% | 0.503 | 0.17% | 1,822 of 47,737 | 13.2°/49.5°/162° | 4.0% |
| P01-N | 0.69% | 0.66% | 0.23% | 0.41% | 0.42% | 0.41% | 0.29% | 0.503 | 0.14% | 709 of 47,317 | 15.2°/70.1°/168.2° | 2.0% |
| P01-NE | 1.32% | 1.34% | 0.68% | 1.11% | 1.16% | 1.16% | 0.47% | 0.349 | 0.40% | 1,802 of 47,145 | 17.8°/74.7°/171.6° | 2.6% |
| P01-W | 1.48% | 1.48% | 0.64% | 1.27% | 1.21% | 1.19% | 0.64% | 0.442 | 0.28% | 2,412 of 47,810 | 15.6°/62.2°/172.6° | 5.2% |
| P01-C | 1.81% | 1.81% | 0.94% | 2.29% | 2.30% | 2.30% | 1.42% | 0.668 | 0.36% | 4,096 of 48,154 | 17.7°/61.1°/165.8° | 9.3% |
| P01-E | 1.01% | 0.91% | 0.26% | 0.56% | 0.51% | 0.51% | 0.30% | 0.448 | 0.08% | 1,116 of 49,024 | 14.2°/59.1°/144.8° | 2.6% |
| P01-SW | 1.16% | 1.09% | 0.36% | 0.61% | 0.61% | 0.60% | 0.25% | 0.389 | 0.11% | 1,368 of 49,330 | 12.9°/55.8°/162.3° | 2.9% |
| P01-S | 1.28% | 1.26% | 0.65% | 1.36% | 1.27% | 1.25% | 0.57% | 0.554 | 0.26% | 2,844 of 48,602 | 16.8°/60.7°/170° | 6.8% |
| P01-SE | 1.42% | 1.40% | 0.55% | 1.11% | 0.99% | 0.99% | 0.67% | 0.584 | 0.15% | 2,361 of 48,283 | 12°/44.7°/167.5° | 6.4% |
| P01-ROOF | 0.30% | 0.51% | 0.11% | 0.36% | 0.25% | 0.24% | 0.11% | 0.29 | 0.00% | 725 of 47,331 | 9.1°/27.7°/88.1° | 1.4% |
| P01-FLOOR | 0.39% | 0.56% | 0.16% | 1.17% | 0.78% | 0.77% | 0.16% | 0.315 | 0.01% | 2,209 of 49,257 | 12.3°/31.4°/124.3° | 2.1% |
| husk (dressing, both husks share this mesh) | 0.84% | 0.84% | 0.40% | 0.92% | 0.92% | 0.92% | 0.43% | 0.306 | 0.10% | 483 of 14,162 | 21.5°/73.8°/142.2° | 3.2% |

"Unsmoothed" is the builder's own count (kit.json); the other columns are measured on the GLBs.

## The coded props (try 2)

**The problem.** The props were flat-shaded (see [What was wrong before](#what-was-wrong-before)).
- One normal per position cannot shade a 90° rim: the cap and the side would both bend toward the rim's diagonal.
- Keeping the rims hard costs breaks. The critic counted that keeping hard only the edges over 80° would leave the dressing at 2.14%.

**What the builder does now** (`plate01_prop_shading.py`; the method is recorded in `kit.json` `shading_normals.props.method`). After the props are placed:
1. **Scale moves into the mesh.** Each prop's scale is applied to its mesh, so the bevel widths and the normals are in metres. The node keeps its rotation and place.
   - Before, the fungus caps were flattened to 0.06 of their height on the node, the flames stretched 2.6 times, and each clay post was a 1 m cube scaled to 0.34 × 1.75 × 0.34 m.
2. **Rims are rounded, as a modelled prop's are.**
   - Candle stubs: a 4 mm bevel in 3 segments where each cap meets the side.
   - Brass pegs: 2 mm in 2 segments.
   - Brass wires: 1.5 mm in 2 segments.
   - Clay posts: every box edge, 15 mm in 3 segments.
   - The end faces of the candles, pegs and wires are n-gons, and they are poked (a centre vertex), so the shading across an end runs from its centre and not along a fan of slivers.
3. **The fungus caps are remade.**
   - The old caps were 40-gons with a wavy rim, fanned into slivers, and no bevel or poke shades that without a star or a fold.
   - Each is rebuilt on its own outline: 4 rings a face and a rounded lip in 4 segments.
   - Its wave round the rim keeps its shape, but its height is capped at 0.15 of the cap's shortest reach from centre to lip, so the small caps do not fold: from about 2 cm to 0.3–1.9 cm (T6).
4. **The flames are only smoothed.**
5. **One normal per position.** Each is the mean of the normals of the triangles round it, weighted by area times corner angle: a quad's two triangles weigh as one face, and the large faces outweigh the narrow bevel strips. So a cap stays flat, a side stays round, and the bevel carries the turn between them. No edge is hard.
6. **Contacts kept.** Rounding takes a little off a prop's surface, and remaking a fungus cap more, so whatever rests on something is moved back to the exact gap it had (`RESTS_ON`).
   - What rests on what: fungus caps and candle stubs on the rock, a flame on its candle, each end of a brass wire on the pegs near that end.
   - The gap is measured before and after the change, triangle to triangle, with `plate01_mesh_gap.mesh_gap`. It is checked against:
     - the rock's triangles within 15 cm of the prop's bounding box, widened to 0.5 m and 2 m when none is that near;
     - or against the props it rests on near it.
   - A prop is moved along the line between its two nearest points, by what the change added to its gap. A brass wire's end half is moved toward that end's pegs.
   - Rock-resting props are kept first, so a flame follows its candle.

**Why exact gaps.** A gap sampled at points can be wrong by millimetres between thin meshes: a wire's triangles run its full 3 m length.
- `plate01_mesh_gap.py` measures every way two triangle meshes can come closest:
  - each vertex of one against each triangle of the other, both ways;
  - each edge against each edge;
  - each edge through each triangle, which gives 0 where the meshes cross.
- Run alone, it checks itself against a brute-force sampling on 300 random cases: it is never above the sampled distance.

**The result.**
- **No hard edge, no break.** The props have no edge with a break above 40°: no break at all, as one normal per position gives (T1w, T6).
- **The turn now shades the round.** Along an edge round a candle, peg or wire, the normal turns by the angle between neighbouring sides: 22.5°, 45° and 60°. That turn is the round itself, drawn as one blended tone where flat shading drew each side as its own facet (T1w's note).
  - The outline stays a polygon of those sides; it is carried to step 50, clean silhouettes.
- **The shape changed only at the rims, and at the remade caps.**
  - Rims: at most 0.86 mm on the pegs, 0.67 mm on the wires, 1.91 mm on the candles and 11.3 mm at the clay posts' corners.
  - That is the old corner to the new round: 0.43–0.48 of the bevel's width at a rim, and 0.75 at a box corner, where three edges meet.
  - The fungus caps changed shape (T6), and then moved back to their gaps.
- **The contacts** ([T7](#t7-the-coded-props-contacts-try-1s-kit-against-this-kit-props_contactpy-exact-gaps-the-builders-moves-from-kitjson-shading_normalsprops), `props_contact.json`, measured independently of the builder on try 1's kit and this one):
  - No prop that touched what it rests on came loose. No gap grew by more than 0.08 mm, and none shrank.
  - The flames stand in their candles' tops, the wires pass through their pegs, and the clay posts stand in the floor: each at gap 0, before and after.
  - The fungus caps that stand off the rock, the pegs 8.0 mm off their posts and the candles 2.0–5.8 mm above the rock were so before step 5, and step 5 kept them. They are carried to step 81, which seats every prop.
- **The pictures.** The seven prop detail views (`make/prop_detail_shots.json`, 0.6–1.6 m from the props) were captured from try 1's kit and from this one.
  - `props_colour.jpg`, `props_clay.jpg`: try 1 | try 2, each frame at half size.
  - `props_crops.jpg`, `props_crops_colour.jpg`: for each view, the 400×300 window where the two differ most, at full resolution.
  - In clay, try 1's candles show their 16 flat sides, its pegs their 8, and its fungus caps are flat slabs with faceted edges. In try 2 the candles and pegs read round, with soft rims, and the fungus caps are smooth with a rounded lip.
- **The other frames.** Of the 34 views, those with a prop in them changed only on the props (`changes_try1_try2_clay.jpg` marks every pixel changed by more than 8 levels). Seventeen are the same pixels as try 1's ([T9](#t9-try-1s-kit-against-this-kit-in-the-viewer-the-share-of-each-frame-that-changed-sheets5bpy)).

**The scorecard's dressing area** changed from 182.7 m² to 12.4 m², so its texel density changed from 303 to 1,162 px/m. That is a change in what the scorecard reads, not in the surface (`dressing_area.json`, `make/dressing_area.py`).
- `plate01_road.py` sums each mesh's area as stored in the GLB, once per mesh, without its node's transform.
- Try 1's props carried their scale on their nodes. A clay post was a 1 m cube scaled on its node, so stored it counted 6 m² where 2.6 m² is drawn; the ten fungus caps counted 165.4 m² where 2.4 m² is drawn. Now the scale is in the meshes.
- **As drawn** (every instance, transforms applied), the dressing is 26.6 m² in try 1's kit and 26.0 m² now. The fungus caps went from 2.43 to 1.97 m², remade, and the clay posts from 5.22 to 5.09 m², rounded.
- That the scorecard counts the dressing as stored is carried to step 82, the dressing budget.

### T6 the coded props (try 2): rims rounded, fungus caps remade, one normal per position (props_shading.py, kit.json shading_normals.props)

| Kind | Objects | Change | Triangles before | after | Breaks above 40°, now (largest break) | Exported normal against one recomputed per position, largest | Surface moved, mm: after to before, largest | before to after, largest | Lowest point moved, mm | Plan centre moved, mm |
|---|---|---|---|---|---|---|---|---|---|---|
| amber fungus cap | 10 | remade: 4 rings a face, a 4-segment lip; wave 1.9->0.3 cm, 2.0->0.5 cm, 1.9->0.6 cm, 1.9->0.8 cm, 1.9->1.5 cm, 2.0->0.8 cm, 1.9->0.8 cm, 1.9->0.8 cm, 2.0->1.2 cm, 2.0->1.9 cm | 1,560 | 8,800 | 0 (0°) | 0.0044° | 33.12 | 40.74 | 25.1 | 11.61 |
| brass peg | 14 | bevel 2 mm, 2 segments, on 16 rim edges each; 2 caps poked | 392 | 1,344 | 0 (0°) | 0.0035° | 0.59 | 0.86 | 0 | 0 |
| brass wire | 14 | bevel 1.5 mm, 2 segments, on 12 rim edges each; 2 caps poked | 280 | 1,008 | 0 (0°) | 0.0032° | 0.44 | 0.67 | 0.5 | 0 |
| candle stub | 12 | bevel 4 mm, 3 segments, on 32 rim edges each; 2 caps poked | 720 | 3,072 | 0 (0°) | 0.004° | 1.27 | 1.91 | 0.2 | 0 |
| clay post | 2 | bevel 15 mm, 3 segments, on 12 rim edges each | 24 | 376 | 0 (0°) | 0.0037° | 6.53 | 11.32 | 0 | 0 |
| flame | 12 | smoothed only (its node scale moved into the mesh) | 1,680 | 1,680 | 0 (0°) | 0.0041° | 0 | 0 | 0 | 0 |

"Surface moved": points on one surface (vertices, edge midpoints, triangle centroids) to the nearest point of the other, in world space. For a rounded rim the most is the old corner to the round, about 0.41 of the bevel width (0.73 at a box corner, where three edges meet). The fungus caps were remade, so their whole top and bottom moved (the old faces were fans of slivers across a wavy rim; the new ones are smooth, their wave lowered as listed), and then each was moved back to the gap from the rock it had (T7: up to 17.1 mm), so their lowest point and plan centre moved as well; the candle stubs moved back by up to 0.14 mm. "Lowest point" and "plan centre": in kit space, the lowest z and the middle of the x, y extent.

### T7 the coded props' contacts, try 1's kit against this kit (props_contact.py, exact gaps; the builder's moves from kit.json shading_normals.props)

| Kind | Objects | Rests on | Contacts | Gap, largest: try 1 | now | Grew by, largest | Shrank by, largest | Touching (gap at most 1 mm): try 1 | now | Came loose | The builder kept the gap by moving |
|---|---|---|---|---|---|---|---|---|---|---|---|
| amber fungus cap | 10 | rock | 10 | 358.11 mm | 358.11 mm | 0 mm | 0 mm | 3 | 3 | none | 8 of 10, up to 17.1 mm |
| brass peg | 14 | clay post | 14 | 8 mm | 8 mm | 0 mm | 0 mm | 0 | 0 | none | not moved (not on RESTS_ON) |
| brass wire | 14 | brass peg | 28 | 0 mm | 0 mm | 0 mm | 0 mm | 28 | 28 | none | 0 of 28, up to 0 mm |
| candle stub | 12 | rock | 12 | 5.72 mm | 5.8 mm | 0.08 mm | 0 mm | 0 | 0 | none | 3 of 12, up to 0.14 mm |
| clay post | 2 | rock | 2 | 0 mm | 0 mm | 0 mm | 0 mm | 2 | 2 | none | not moved (not on RESTS_ON) |
| flame | 12 | candle stub | 12 | 0 mm | 0 mm | 0 mm | 0 mm | 12 | 12 | none | 0 of 12, up to 0 mm |

Came loose (touching in try 1, a gap over 1 mm now): none. The largest growth of any gap: 0.08 mm (C2 candle stub.002). "Gap": the exact smallest distance between the prop's triangles and those of what it rests on (plate01_mesh_gap.mesh_gap): vertex to triangle both ways, edge to edge, and 0 where an edge passes through a triangle (the flames stand in their candles' tops, the wires pass through the pegs about 6 cm from their tips, the clay posts stand in the floor). Fungus caps, candle stubs and clay posts against the rock's triangles near them; flames against the candle stubs, brass pegs against the clay posts, and each end of each brass wire against the pegs within 15 cm of that end's tip. The builder measures the same way before and after rounding, and moves a prop back only by what the change added. The fungus caps that stand off the rock, the pegs 8 mm off their posts and the candles a few mm above the rock did so before step 5 and still do: carried to step 81 (seat every prop).

### T8 try 1's kit against this kit, every GLB (try1_vs_try2_glbs.py)

| File | Meshes | Byte-identical | Changed: coded props | other meshes | what changed in them | Images identical | Bytes: try 1 | now |
|---|---|---|---|---|---|---|---|---|
| P01-C.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 5,137,068 | 5,137,068 |
| P01-DRESSING.glb | 66 | 1 | 64 | 1 | doll husk H1 (Tripo husk) and doll husk H2 (Tripo husk): TANGENT 2 of 17,720 vertices, up to 0.0053° | 8 of 8 | 15,932,748 | 16,177,684 |
| P01-E.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,350,968 | 4,350,968 |
| P01-FLOOR.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 13,557,148 | 13,557,148 |
| P01-N.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,258,176 | 4,258,176 |
| P01-NE.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,465,772 | 4,465,772 |
| P01-NW.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,356,012 | 4,356,012 |
| P01-ROOF.glb | 1 | 0 | 0 | 1 | P01-ROOF: TANGENT 1 of 54,323 vertices, up to 0.0034° | 3 of 3 | 4,110,048 | 4,110,048 |
| P01-S.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,681,192 | 4,681,192 |
| P01-SE.glb | 1 | 0 | 0 | 1 | P01-SE: TANGENT 1 of 57,889 vertices, up to 0.0049° | 3 of 3 | 4,318,224 | 4,318,224 |
| P01-SW.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,494,808 | 4,494,808 |
| P01-W.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,720,400 | 4,720,400 |

Outside the coded props, positions, normals, UVs, indices and images are byte-identical; the only differences are tangents at one or two vertices of some pieces, turned by a few thousandths of a degree with no handedness flip. With the same positions, normals and UVs in, the exporter's tangent pass (MikkTSpace) is the only thing that can differ: it is not bit-for-bit repeatable at that level.

### T9 try 1's kit against this kit in the viewer: the share of each frame that changed (sheets5b.py)

| View | Colour: pixels changed at all | by more than 8 levels (of 255) | share by more than 8 | by more than 24 | largest change | Clay: pixels changed at all | by more than 8 | share by more than 8 | by more than 24 | largest change | Clay: the box holding the changes above 24 (x0, y0, x1, y1) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| C02 | 12,748 | 1,888 | 0.205% | 0.025% | 134 | 5,328 | 2,855 | 0.310% | 0.107% | 140 | [1138, 407, 1280, 601] |
| C04 | 0 | 0 | 0.000% | 0.000% | 0 | 2 | 2 | 0.000% | 0.000% | 24 | – |
| C05 | 76,040 | 8,353 | 0.906% | 0.260% | 97 | 66,639 | 13,598 | 1.475% | 0.590% | 142 | [849, 351, 1280, 720] |
| C06 | 132,534 | 22,154 | 2.404% | 0.584% | 159 | 77,004 | 19,497 | 2.116% | 0.460% | 115 | [0, 361, 1279, 720] |
| C13 | 180 | 0 | 0.000% | 0.000% | 2 | 0 | 0 | 0.000% | 0.000% | 0 | – |
| P_C1 | 59,780 | 10,690 | 1.160% | 0.147% | 134 | 24,208 | 9,110 | 0.988% | 0.217% | 155 | [615, 0, 1280, 408] |
| P_C2 | 11,572 | 1,257 | 0.136% | 0.028% | 117 | 5,886 | 1,497 | 0.162% | 0.043% | 156 | [0, 277, 679, 428] |
| P_doll_husk_H1 | 19,845 | 3,360 | 0.365% | 0.056% | 172 | 6,658 | 2,666 | 0.289% | 0.129% | 150 | [207, 37, 931, 224] |
| P_doll_husk_H2 | 9,196 | 1,671 | 0.181% | 0.063% | 140 | 3,743 | 1,658 | 0.180% | 0.060% | 90 | [35, 205, 188, 285] |
| P_F1 | 39,248 | 8,755 | 0.950% | 0.380% | 204 | 28,775 | 10,554 | 1.145% | 0.437% | 114 | [517, 225, 814, 501] |
| P_F2 | 16,863 | 3,653 | 0.396% | 0.224% | 170 | 13,383 | 4,494 | 0.488% | 0.107% | 86 | [609, 290, 726, 480] |
| P_R1 | 1,943 | 229 | 0.025% | 0.005% | 88 | 270 | 98 | 0.011% | 0.001% | 34 | [613, 495, 636, 526] |
| P_W1 | 192,382 | 39,896 | 4.329% | 1.026% | 151 | 116,190 | 33,273 | 3.610% | 0.839% | 169 | [507, 69, 1280, 720] |
| V_plate | 8,523 | 2,605 | 0.283% | 0.091% | 179 | 10,081 | 4,480 | 0.486% | 0.139% | 137 | [192, 331, 1228, 610] |
| V_in | 4,235 | 1,399 | 0.152% | 0.031% | 139 | 4,045 | 1,659 | 0.180% | 0.064% | 129 | [0, 346, 536, 496] |
| V_out | 994 | 374 | 0.041% | 0.025% | 223 | 1,021 | 571 | 0.062% | 0.020% | 62 | [176, 417, 260, 460] |
| V_aerial | 401 | 160 | 0.017% | 0.001% | 40 | 357 | 214 | 0.023% | 0.003% | 50 | [655, 155, 669, 190] |
| D_C1 | 40,708 | 5,540 | 0.601% | 0.168% | 212 | 29,438 | 9,449 | 1.025% | 0.207% | 146 | [579, 0, 1280, 475] |
| D_C2 | 53,247 | 5,596 | 0.607% | 0.179% | 212 | 40,019 | 10,806 | 1.173% | 0.205% | 139 | [538, 161, 767, 525] |
| D_C3 | 34,971 | 3,536 | 0.384% | 0.128% | 208 | 26,817 | 5,706 | 0.619% | 0.101% | 134 | [561, 231, 710, 495] |
| D_F1 | 95,554 | 23,025 | 2.498% | 1.145% | 244 | 77,748 | 31,416 | 3.409% | 1.264% | 144 | [430, 184, 954, 641] |
| D_F2 | 62,104 | 13,739 | 1.491% | 1.003% | 190 | 55,376 | 22,080 | 2.396% | 0.525% | 111 | [554, 244, 795, 607] |
| D_W1_post | 261,922 | 39,353 | 4.270% | 1.132% | 170 | 142,214 | 32,165 | 3.490% | 1.751% | 222 | [334, 0, 942, 720] |
| D_W1 | 191,607 | 48,745 | 5.289% | 1.399% | 145 | 76,594 | 33,777 | 3.665% | 0.746% | 156 | [511, 30, 1280, 720] |

The same pixels as try 1's, in colour and in clay (not listed): C01, C03, C07, C08, C09, C10, C11, C12, C14, C15, C16, C17, C18, C19, C20, C21, P_C3. A frame is 921,600 pixels. Changed in at most 50 pixels by more than 8 levels: C04 (clay: 2 pixels, by up to 24 levels), C13 (colour: 180 pixels, by up to 2 levels). The others have a coded prop in view, and their changes lie on the props: changes_try1_try2_clay.jpg marks every pixel of their clay frames changed by more than 8 levels (props_colour.jpg and props_clay.jpg show the seven prop detail views). Try 1's frames of the 34 views are the capture set try 1's sheets were made from; the seven prop detail views were captured from try 1's kit (git 6871231) in this step's capture run (captures_try2_log.txt).

## The kit's normals are the method's

`normals_recomputed.json` (`make/normals_recomputed.py`, about a minute) recomputes every structural piece's and the husk's normals from its GLB positions alone, with `plate01_creases.shade` in the builder's mode.
- **Against the GLB normals:** p50 0.0022–0.0023°, p99 0.0038–0.0040°, at most 0.0049° (float32 rounding).
  - 0 vertices differ by more than 0.1°.
  - 0 vertices are used by corners the method shades apart, so the GLB's vertices are split wherever the method needs.
- **Its other modes reproduce the two replaced exports.** With `soft` (every crease soft) and `plain` (averaging everywhere) it writes copies of the kit carrying those normals and measures them.
  - Against the measures of the real exports (`normal_breaks_soft_creases.json`, `normal_breaks_plain_averaging.json`), 825 values each: 750 and 737 are identical, and 30 and 43 lie within 2%.
  - Of those within 2%, one is P01-C's vertex count (layout). The rest are percentiles at their last digit, shares, and one count off by one: at most 0.4% apart, from float rounding (`values_within_2_percent` lists them).
  - The other 45 are all vertex counts, seam-edge counts and tangent fields. The copies keep the shipped kit's vertex layout and project their tangents, so those differ by design.
  - Since try 2 the measure keeps the husk inside the whole dressing. The script compares the husk under one name in both, so the same 825 values as in try 1 are compared.
- **The props' normals** are checked by `make/props_shading.py`. It recomputes one normal per position from each prop's exported triangles (area times corner angle) and finds every exported normal within 0.0044° of it (T6).

## The note carried from step 3

"The exported normals are not the sources' own: they differ from the source GLBs' normals by 1.5-3.5 deg at the median and 20-48 deg at p99."

**This step replaces the normals on purpose: they are no longer the sources', nor what the old export made of them.** They are made from the kit's own geometry by one documented method, and checked against a recompute within 0.005° ([above](#the-kits-normals-are-the-methods)).

**Why not the sources' own.** `source_normals.json` measures each source GLB's normals, in its own frame, by the same measures:
- They follow every fold of the crumple: turn p90 33.8–56.9°, and 20.8–40.6% of edges turning more than 20° (T2, "source GLB" columns). Keeping them would have kept the facets.
- Their seams were smooth (0–2 broken seam edges per piece). The seam lines came from the old export, and they are gone now.

## Regressions: steps 1 to 4 stay passed

- **Shape and textures (steps 1 and 3):**
  - Every mesh but the coded props has the same triangles, bit-identical positions, the same winding and the same UVs as before step 5. Every image is byte-identical. Only the TANGENT attribute was added, and the normals changed ([T4](#t4-the-same-shape-uvs-and-textures-before-against-after-every-mesh-of-every-glb), `same_shape.json`).
  - So step 1's base colour sizes and texel density, and step 3's full density, are unchanged.
  - The coded props are reshaped by try 2 (T6). Steps 1 and 3 did not concern their shape: every image, theirs included, is byte-identical, and step 3's full density is the structural pieces'.
- **Closed surfaces (step 4):** every structural piece, the husk and all 64 coded props are closed and consistently wound after the export.
  - The builder checks the structural pieces and the husk on every export, and `watertight_after.json` is that check ([T5](#t5-watertight-before-and-after-plate01_kit_watertightpy-step-4s-evidence-watertight_lod0json-against-watertight_afterjson-the-builders-check-of-this-export)). T5 measures the props too.
  - No structural shape changed, so step 4's pinhole trace stands.
- **Collision and walking (step 2):** `collision_check_after.json` (`plate01_collision_check.py`, seed 7) is compared with step 3's `../step_003/collision_check_independent.json`, all 918 values (every number, flag and name in the file).
  - 901 are equal, and all 27 of its true-or-false checks are among them, all true: `fit_pass`, `walking_pass`, `all_within_2500`, and each piece closed and coherently oriented and sharing vertices.
  - The 17 that differ are all P01-DRESSING's render-side values, where the render meshes of the props were rounded and remade and the collision meshes are unchanged:
    - its render triangles (71,958 to 83,582), and those of the candles, the clay posts, the fungus caps and the wire frame;
    - six kinds' shares of the render area;
    - render-to-collision distances: the largest fell from 0.105 to 0.091 m; at the rounded clay posts the render surface is now up to 5 mm inside the collision box (p95 1 mm), where it was 0; the fungus caps' p95 and largest moved by 3 mm and 1 mm;
    - the share of the collision area facing like the render (0.9012 to 0.9035).
  - `walk_map_after.png` is byte-identical to step 3's `../step_003/walk_map.png`, and `walk_grid.json` is byte-identical to step 4's.
- **Scorecard:** `scorecard_after.json` equals step 4's in every value except:
  - the files' sizes (`mb`): 0.91 to 0.97 MB more per structural GLB, for the tangents, and 0.59 MB more for the dressing (tangents and the props' new triangles);
  - P01-DRESSING's `tris` (43,450 to 55,074, the props' rounding and remade caps), `area_m2` and `texel_density_px_per_m` ([the scorecard's dressing area](#the-coded-props-try-2));
  - `when`.
  - It also has the new `shading` block.
- **The plate view** (the viewer's plate camera, colour as players see it), before against after, CIE76 ΔE per pixel (`plate_view_change.json`):
  - mean 1.24 and p95 5.05 over the whole frame;
  - mean 1.31 and p95 5.32 without the mini-map's box.

  The change is the shading, nothing else: `captures/before_colour/V_plate.png` (step 4's kit) and `captures/after_colour/V_plate.png` (this kit's capture run). Try 1's figures, 1.21 and 4.92, came from a V_plate captured before try 1's last export.

### T3 tangents (none were exported before this step)

| Piece | Exported by MikkTSpace: not perpendicular to the normal (abs(t · n) above 0.001) | of them, at vertices whose triangles all have zero UV area | largest abs(t · n) | After the fix: not perpendicular | largest abs(t · n) | Length error, largest | Handedness values |
|---|---|---|---|---|---|---|---|
| P01-NW | 5 | 5 | 0.66579 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-N | 15 | 15 | 0.6246 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-NE | 35 | 35 | 0.92326 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-W | 20 | 20 | 0.99417 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-C | 7 | 7 | 0.50639 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-E | 17 | 17 | 0.92478 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-SW | 19 | 19 | 0.73119 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-S | 11 | 11 | 0.99923 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-SE | 14 | 14 | 0.99294 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-ROOF | 1 | 1 | 0.2485 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-FLOOR | 2 | 2 | 0.50152 | 0 | 0.00013 | 8e-05 | -1, 1 |
| husk (dressing, both husks share this mesh) | 0 (the whole GLB: 65 of its 66 primitives carry tangents; the 66th, the hanging roots, has no UVs, so no tangents and no normal map) | 0 | 0.00014 | 0 | 0.00014 | 8e-05 | 1 |

The fix (plate01_glb_tangents.py) runs on every GLB as the builder writes it, and records what it found (kit.json, here kit_shading_record.json).

### T4 the same shape, UVs and textures (before against after, every mesh of every GLB)

| File | Meshes | Same triangles, positions, winding and UVs | of them, meshes other than the coded props | Coded props (reshaped by try 2, T6) | Images | Identical images | Attributes added | Bytes before | Bytes after |
|---|---|---|---|---|---|---|---|---|---|
| P01-C.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 4,180,732 | 5,137,068 |
| P01-DRESSING.glb | 66 | 2 | 2 of 2 | 64 | 8 | 8 | TANGENT | 15,588,652 | 16,177,684 |
| P01-E.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,379,764 | 4,350,968 |
| P01-FLOOR.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 12,588,456 | 13,557,148 |
| P01-N.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,351,932 | 4,258,176 |
| P01-NE.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,500,988 | 4,465,772 |
| P01-NW.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,425,420 | 4,356,012 |
| P01-ROOF.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,192,124 | 4,110,048 |
| P01-S.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,750,804 | 4,681,192 |
| P01-SE.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,366,956 | 4,318,224 |
| P01-SW.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,515,080 | 4,494,808 |
| P01-W.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,788,348 | 4,720,400 |

Every mesh but the coded props the same shape: True. All images identical: True. Total bytes: 63,629,256 before, 74,627,500 after.

### T5 watertight, before and after (plate01_kit_watertight.py: step 4's evidence watertight_lod0.json against watertight_after.json, the builder's check of this export)

| Piece | Open edges | Non-manifold edges | Winding flips | Near misses under 0.1 mm | Vertices: before | after | Duplicated in every attribute: before | after |
|---|---|---|---|---|---|---|---|---|
| P01-C | 0 | 0 | 0 | 0 | 58,244 | 58,750 | 6 | 573 |
| P01-E | 0 | 0 | 0 | 0 | 56,788 | 58,089 | 2 | 1,567 |
| P01-FLOOR | 0 | 0 | 0 | 0 | 53,235 | 55,668 | 0 | 0 |
| P01-N | 0 | 0 | 0 | 0 | 59,124 | 58,293 | 6 | 3,612 |
| P01-NE | 0 | 0 | 0 | 0 | 56,591 | 57,824 | 3 | 1,479 |
| P01-NW | 0 | 0 | 0 | 0 | 57,403 | 57,653 | 8 | 2,422 |
| P01-ROOF | 0 | 0 | 0 | 0 | 52,804 | 54,323 | 0 | 999 |
| P01-S | 0 | 0 | 0 | 0 | 64,284 | 62,236 | 33 | 5,295 |
| P01-SE | 0 | 0 | 0 | 0 | 57,111 | 57,889 | 49 | 2,144 |
| P01-SW | 0 | 0 | 0 | 0 | 57,129 | 58,494 | 2 | 1,375 |
| P01-W | 0 | 0 | 0 | 0 | 61,418 | 60,360 | 7 | 3,785 |
| P01-DRESSING: doll husk H1 (Tripo husk) | 0 | 0 | 0 | 0 | 17,720 | 17,720 | 0 | 0 |
| P01-DRESSING: the 64 coded props (try 2) | 0 | 0 | 0 | 0 | 8,376 | 10,432 | – | 0 |

All closed after: True; every coded prop closed: True (the watertight check holds the structural pieces and the husk to it; the props are measured all the same). Vertex counts move both ways: the hard edges give each side its own vertex at the positions they split (kit_shading_record.json, positions_split), while mesh vertices whose corners carried different normals before now carry one and are written as one. Duplicated in every attribute: separate mesh vertices at one position (the exporter keeps separate mesh vertices apart) that now match in every attribute, because each carries its position's one normal; they draw exactly as one vertex would. Merging them would save up to 8.5% of a piece's vertices (carried to step 97).

## Carried forward

Five notes were added to `road.json` in try 1 (`make/carry_notes.py`):
- **For step 41 (heap):** P01-C, the heap, is the most crumpled piece. Its neighbouring faces meet at 15.82° at the median (the other pieces 2.66–11.36°), and 15.9% of its edges off the creases still turn more than 20° (the other pieces 1.7–5.6%). Re-measure it and look at it in clay when it is reshaped.
- **For step 50 (silhouettes):** sharp points one vertex normal cannot follow.
  - 2,864 corners of triangles over 100 cm² carry a normal more than 45° from their own triangle. 2,133 of them are off the creases, and 1,208 were that far already with their own faces' mean, before any averaging.
  - Most are on P01-SE (669), P01-SW (498), P01-ROOF (382) and P01-NW (374) (`side_wedges.json`).
  - They shade as soft rounding where the surface has a point, or a fold shorter than the crease finder's 0.4 m.
- **For step 65 (normal maps):** the normal maps were made for the sources' normals; check their handedness and seams against the step 5 normals and tangents (they are nearly flat, `normal_map_flatness.json`).
- **For step 93 (LODs):** give every LOD its own normals with `plate01_creases.shade`, its own tangents, and check it with `plate01_normal_breaks.py`.
- **For step 97 (performance):** separate vertices at one position that match in every attribute, up to 8.5% of a piece's vertices (P01-S, 5,295 of 62,236). They draw as one vertex; merge them at export.

Try 2 adds six (`make/carry_notes_try2.py`; the figures are read from this folder's files):
- **For step 81 (prop sizes and contacts):** seat the coded props. Step 5 kept every gap as it found it. 5 of the 10 fungus caps stand off the rock by more than 1 cm (F1's by 358 mm), the 14 brass pegs 8.0 mm off their clay posts, and the 12 candle stubs 2.0–5.8 mm above the rock.
- **For step 65 (normal maps):** the dark specks at the bottom of concave folds in C19's crevices (the try 1 critic's note): corners shaded as facing away (T2b). A fix must not darken smooth surfaces, as the guard did.
- **For step 50 (silhouettes):** the short hard crease runs (the try 1 critic's note): median 0.28–0.56 m by piece, 8–32% of hard edges in runs under 0.4 m.
- **For step 51 (texture density):** the faint polygonal tonal contours on the large near triangles under C18's boulder (the try 1 critic's note), for the detail layer and the 4K normal maps.
- **For step 50 (silhouettes):** the coded props' rounds have few sides (wires 6, pegs 8, candles 16). They are shaded smooth, but their outlines stay polygons.
- **For step 82 (dressing budget):** the scorecard counts the dressing as stored: each mesh once, no node transforms. Count the budget as drawn.

## Files

- **This note:** `EVIDENCE.md`. All tables, generated from the JSON files by `make/tables5.py`: `tables.md`.
- **The measure** (`plate01_normal_breaks.py`):
  - `normal_breaks_after.json`: the kit now, the dressing whole;
  - `normal_breaks_before.json`: the kit at `b9ee163`, with try 1's tool (the husk alone);
  - `normal_breaks_before_whole.json` and `normal_breaks_try1_whole.json`: the kit at `b9ee163` and try 1's kit (`6871231`), with this tool (the dressing whole);
  - `normal_breaks_plain_averaging.json` and `normal_breaks_soft_creases.json`: the two replaced exports;
  - `normal_breaks_guard_experiment.json`: the plain averaging with the guard; its builder record is `kit_shading_record_guard_experiment.json`.
- **The method's record:**
  - `kit_shading_record.json` (from `kit.json`, `make/shading_record.py`; the props under `shading_normals.props`);
  - `creases.json` (`plate01_creases.py`: crease lines, edges, lengths, hard edges per piece);
  - `crease_lines.json` (`make/crease_lines.py`: lines of edges over 60° and 90°, the study that led to the crease finder);
  - `creases_found.jpg` (`make/creases_found.py`).
- **The checks of the method:**
  - `normals_recomputed.json` (`make/normals_recomputed.py`, using `make/recompute_normals.py`);
  - `side_wedges.json` (`make/side_wedges.py`);
  - `guard_moves.json` (`make/guard_moves.py`);
  - `source_normals.json` (`make/source_normals.py`);
  - `normal_map_flatness.json` (`make/normal_map_flatness.py`).
- **The coded props (try 2):**
  - `props_shading.json` (`make/props_shading.py`: shape, normals and breaks, prop by prop, try 1's kit against this one);
  - `props_contact.json` (`make/props_contact.py`: exact gaps, try 1's kit against this one);
  - `try1_vs_try2_glbs.json` (`make/try1_vs_try2_glbs.py`: every mesh and image of every GLB, try 1's kit against this one);
  - `try1_vs_try2_frames.json` (`make/sheets5b.py`: every frame, try 1 against try 2);
  - `dressing_area.json` (`make/dressing_area.py`).
- **Regressions:**
  - `same_shape.json` (`make/same_shape.py`); `watertight_after.json`;
  - `collision_check_after.json` and `walk_map_after.png`;
  - `scorecard_after.json`;
  - `plate_view_change.json` (`make/plate_view_change.py`);
  - `kit_sha1_before.txt`, `kit_sha1_after.txt`, `builder_reexport_tail.log` (try 1's export).
- **Pictures:**
  - `make/sheets5.py` from the capture sets:
    - `closeup_C12.jpg`, `closeup_C18.jpg`, `closeup_C19.jpg`, `crops_full_res.jpg`;
    - `all_closeups_clay.jpg`, `all_closeups_colour.jpg`;
    - `captures/`;
    - all of these remade in try 2 with `before_after`;
    - `creases_kept.jpg`, `creases_kept_crops.jpg`, `hard_creases.jpg`, `crevice_specks.jpg` and `guard_change.jpg`, as try 1 made them.
  - `make/sheets5b.py`: `props_colour.jpg`, `props_clay.jpg`, `props_crops.jpg`, `props_crops_colour.jpg`, `changes_try1_try2_clay.jpg`.
  - The capture run: `make/captures_try2.sh`, `captures_try2_log.txt`.
- **Made in the viewer by `make/diag_capture.js`:** `smoothing_choice_C12.jpg`, `smoothing_choice_C18.jpg`, `smoothing_choice_C19.jpg`.

**Tools:**
- new: `DarkCraft/area2/tools/breakdown/plate01_creases.py`, `plate01_glb_tangents.py`, `plate01_normal_breaks.py`, and in try 2 `plate01_prop_shading.py` and `plate01_mesh_gap.py`;
- changed: `plate01_tripo_kit.py` (`shading_normals`, tangents, and in try 2 the props), `plate01_view_capture.js` (`CLAY`) and `plate01_road.py` (`shading` on the scorecard; in try 2 the dressing whole).

## Re-check commands

From the repository root. Apart from the last (the captures), none needs a browser or Blender, and each runs in under 1 GB.

**Criterion 1**, every interior edge of every piece, the dressing whole (about 20 s):

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_normal_breaks.py DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/normal_breaks.json
```

**The kit's normals against a recompute from the geometry**, and the two replaced exports reproduced (about a minute):

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/normals_recomputed.py DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/normals_recomputed.json
```

**The side normals and the C18 wedge** (about 40 s):

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/side_wedges.py DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/side_wedges.json
```

**The kit as shipped is the one measured:**

```bash
(cd DarkCraft/area2/breakdown/plate01/Map_Pieces/kit && sha1sum P01-*.glb kit.json walk_grid.json watertight.json) | diff - DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/kit_sha1_after.txt && echo identical
```

**Step 4's kit and try 1's kit**, written from git into folders, for the comparisons below:

```bash
mkdir -p /tmp/critic_step5/kit_before /tmp/critic_step5/kit_try1 && for f in C DRESSING E FLOOR N NE NW ROOF S SE SW W; do git show b9ee163:DarkCraft/area2/breakdown/plate01/Map_Pieces/kit/P01-$f.glb > /tmp/critic_step5/kit_before/P01-$f.glb; git show 6871231:DarkCraft/area2/breakdown/plate01/Map_Pieces/kit/P01-$f.glb > /tmp/critic_step5/kit_try1/P01-$f.glb; done
```

**Same shape and images as before step 5**, every mesh and image (a few seconds):

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/same_shape.py /tmp/critic_step5/kit_before DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/same_shape.json
```

**The measure on the kit before step 5 and on try 1's kit**, the dressing whole:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_normal_breaks.py /tmp/critic_step5/kit_before /tmp/critic_step5/normal_breaks_before_whole.json
```

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_normal_breaks.py /tmp/critic_step5/kit_try1 /tmp/critic_step5/normal_breaks_try1_whole.json
```

**Try 1's kit against this kit**, every mesh and image:

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/try1_vs_try2_glbs.py /tmp/critic_step5/kit_try1 DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/try1_vs_try2_glbs.json
```

**The coded props**: shape and normals, the exact contacts, and the dressing's area as stored and as drawn (under a minute each):

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/props_shading.py /tmp/critic_step5/kit_try1 DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/props_shading.json
```

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/props_contact.py /tmp/critic_step5/kit_try1 DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/props_contact.json
```

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/dressing_area.py /tmp/critic_step5/kit_try1 DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/dressing_area.json
```

**The exact-gap tool against brute force** (a few seconds):

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_mesh_gap.py
```

**Every piece closed** (about a minute):

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_kit_watertight.py DarkCraft/area2/breakdown/plate01/Map_Pieces/kit /tmp/critic_step5/watertight.json
```

**Collision and walking** (about 7 minutes); compare its `collision_check.json` with `DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_003/collision_check_independent.json`:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py /tmp/critic_step5/collision --samples 20000 --seed 7
```

**The scorecard** (about 15 s), and the tables:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_road.py scorecard /tmp/critic_step5/scorecard.json
```

```bash
python3 DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/make/tables5.py > /tmp/critic_step5/tables.md && diff /tmp/critic_step5/tables.md DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_005/tables.md && echo same
```

**Remaking the captures needs a browser** (Chromium, about 6 GB; about 3 minutes for a set of the 31 views, 1 minute for the seven prop views).
- Serve `Map_Pieces/` on a local port. For try 1's prop views, serve a copy of `Map_Pieces/` whose `kit/` holds try 1's kit.
- `S` is a folder holding three.js r128 as `cdn/pkg/package/{build,examples}`.
- `make/captures_try2.sh` makes all six sets of try 2 and checks the kit's SHA-1 list before and after. One set:

```bash
S=/path/to/three PORT=8767 OUT=/tmp/clay SHOTS=DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit/shots.json CLAY=1 node DarkCraft/area2/tools/breakdown/plate01_view_capture.js
```

Captures are repeatable: the same kit captured twice gives identical pixels (step 3 checked this, and T9's unchanged frames show it again). Every capture logs one console error: the viewer's web font, whose requests the capture script blocks (`plate01_view_capture.js`, line 30).

## Limits

- **What is reshaded.**
  - The 11 structural pieces and the husk mesh: `plate01_creases`.
  - The 64 coded props: `plate01_prop_shading`.
  - The hanging roots keep their normals. Their turn is their relief shape: they have no break, and are not facets (T1w).
- **Tangents.** 65 of the dressing's 66 meshes carry tangents. The one without is the hanging roots, whose material has no normal map, so it needs none.
- **The props' outlines** are still polygons of 6 to 16 sides (carried to step 50).
- **The facet measure is a proxy.** The close-ups are the check: a turn of 20° along an edge can be a smooth bend over a short edge, or a facet.
  - P01-C (the heap) keeps the most turn: its surface is crumpled at a larger scale than two passes take out (carried to step 41). It is not in the acceptance's close-ups.
- **Sharp points** shorter than 0.4 m are not creases to the finder. One normal per position rounds them (carried to step 50).
- **The captures** are Chromium's software WebGL (SwiftShader) at 1280×720. The clay light is one fixed light on the camera. A console GPU draws the same normals under its own lighting.
  - In clay the clay posts keep a strong pattern: CLAY=1 keeps every map but colour, and theirs carry it. It is the same in try 1's frames.
- **The scorecard's art match** reads `renders/plate_camera.png`, a Blender render that the export-only path does not remake. It is unchanged by construction, so this step's effect on the plate view is measured in the viewer instead (`plate_view_change.json`).
- **The normal maps** were left as they are (carried to step 65). They tilt the normal less than 1° at the median.
