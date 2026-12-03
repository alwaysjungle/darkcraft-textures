# Step 2 evidence: collision (try 2)

**The step, as `road.json` gives it.**
- **Work:** a simplified collision mesh per piece (at most 2,500 triangles), welded at texture seams, weighted to keep walking surfaces.
- **Acceptance:**
  - 95% of render-surface samples within 0.10 m of the collision on every piece;
  - a walk grid from collision matches the render walk grid within 5 cm on 98% of the walkable cells a player can reach from the spawn (the scorecard's reachability rule; grid cells outside the room's walls are reported but not counted).

## What try 1 lacked, and what changed

Try 1 failed (`verdicts/step_002_try_1.json`). This table maps each point the critic raised to the change and to where it can be checked.

| The critic's point | What changed | Where to check |
|---|---|---|
| P01-DRESSING is a piece, and only 80.6% of its whole render surface was within 0.10 m. The builder had measured a subset it chose ("30 props that block"). | Every one of the dressing's 67 objects now has collision, each kind with a shape that suits it (below). The fit is measured on the whole piece, by both tools, with no subset. | **100.0%** within 0.10 m by both tools. Each kind is at 100% on its own samples. `collision_check_independent.json` → `pieces.P01-DRESSING` (`fit_measured_on`, `by_kind`); `dressing_collision.jpg`; `fit_map.png`. |
| The W1 brass wire frame (14 strands, 0.31 to 1.47 m, about 3 m between two clay posts, on reachable floor) had no blocking volume: a player walked through it. | One slab, 12 triangles, spans the frame from the floor to 1 cm above the top strand, post to post, with every strand and peg inside it. The two clay posts are boxes. | Horizontal rays from both sides, every 5 cm along the frame and every 5 cm of height from 0.05 to 1.45 m: **3,654 of 3,654 are stopped** before they cross the strands. `pieces.P01-DRESSING.wire_frame_blocking`; `wire_frame_rays.png`. |
| The fungus caps, roots and flames had no collision. | A convex hull per fungus cap. An upright box per candle stub that takes in its flame. A closed skin 4 cm around the hanging roots. | The `by_kind` tables below; `dressing_collision.jpg`. |
| Minor: small open loops in the walking-surface collision (slivers in P01-C, a 0.65 x 0.73 m loop in P01-S at x 13.7, y 3.5, a 0.56 x 0.77 m hole in P01-E at x 17.1, y 12.8). | Every collision file is now sealed. | **0 open edges, 0 non-manifold edges** and no edge used twice in one direction, in all 12 files. Each file is closed and its faces agree across every edge (`closed_and_coherently_oriented: true`). |

**Found and fixed while building try 2.**
- **MeshLab state.** A MeshLab quadric collapse with quality weights leaves state in the process that changes the next collapse run in the same process. So a piece's result depended on what had been built before it. Each collapse now runs in a fresh process.
- **Correction of a try-1 statement.** Try 1 said the render pieces are open shells and that the open edges were mostly their outer borders. That is wrong.
  - Welded at 1.5 cm, each structural render piece is a closed solid with many small cracks and holes: 50 to 660 open loops per piece.
  - No loop is a piece's border: the most edges any loop has is 58, and the loop that spans farthest runs 4.2 m with 42 edges. A border would run tens of metres.
  - The collision kept a few of these as open loops in try 1. Try 2 caps them all.
- **Correction of a try-1 file.** Try 1's `scorecard_before.json` was the road's 0% scorecard. It is now the scorecard of the kit as step 1 passed it (`evidence/step_001/try2/scorecard_after.json`).

## Before and after

**Before: the road at 1%, commit `5baca46`.** The kit had no collision: `scorecard_before.json` has `engine.collision: false`.

**After.** `Map_Pieces/kit/collision/` holds 12 collision meshes, one per piece of the kit (`kit.json`):
- `P01-C`, `E`, `FLOOR`, `N`, `NE`, `NW`, `ROOF`, `S`, `SE`, `SW` and `W`;
- `P01-DRESSING`, which now covers all 67 of its objects.

`scorecard_after.json` has `engine.collision: true`.

**Nothing else changed (regression check for step 1).** The scorecards before and after differ in two fields only: `engine.collision` (false → true) and the time stamp. Since step 1 passed, the only changes in `Map_Pieces/kit/` are:
- the new `collision/` folder;
- the kit README: its collision note, and its file sizes and texture line, brought up to date with step 1's textures.

No render GLB and no texture changed (`git diff --stat 5baca46 -- DarkCraft/area2/breakdown/plate01/Map_Pieces/kit`). Step 1's measures are unchanged in `scorecard_after.json`:
- base colour 4096 px on every structural piece, and 8192 px on the floor;
- texel density doubled.

## How they were made

There are two tools:
- `DarkCraft/area2/tools/breakdown/plate01_collision.py`, the builder. It runs Blender as a Python module, but only to read and write the files and to measure.
- `DarkCraft/area2/tools/breakdown/plate01_collision_shapes.py`, the mesh code: numpy, scipy and MeshLab, no Blender.

**Structural pieces.** Each collision mesh starts from that piece's render mesh as shipped:
1. Weld the texture-seam splits (1.5 cm) and close holes of up to 30 edges.
2. Collapse edges with MeshLab's quadric method, in a fresh process each time. Up-facing surfaces from the floor to 2 m are weighted 60x and wall feet 4x, so the triangles go where feet land.
3. Clean up null, collapsed and fin triangles.
4. **Seal** (new):
   1. On any edge shared by more than two triangles, keep the two largest.
   2. Orient the faces coherently. Take out the triangles of any twist that can't be oriented.
   3. Cap every open loop: one triangle for a 3-edge loop, otherwise a fan from the loop's centre.
   4. Drop stray bits of fewer than 4 triangles.
   5. Turn each closed part outward, so its volume is positive.
   6. Repeat until the mesh is closed.
5. Export positions only, so the file shares its vertices: no normals, UVs or materials.

Each piece is collapsed in two orders, and the first that keeps 97% of the surface within 10 cm is used.

**The dressing.** Each kind of object gets a shape that suits it. Together they come to 2,414 triangles, within the 2,500 budget.

| Kind (objects) | Render triangles | Collision | Collision triangles |
|---|---|---|---|
| Doll husks (2) | 57,016 | Simplified like the pieces, then sealed | 1,014 |
| Clay posts (2) | 24 | Its own box | 24 |
| Brass wire frame (14 strands, 14 pegs) | 672 | One slab: from the floor to 1 cm above the top strand, post to post, 5 mm beyond the strands on each side | 12 |
| Candle stubs and flames (12 + 12) | 2,400 | An upright box per stub that takes in its flame, turned for the smallest footprint, padded 3 mm | 144 |
| Amber fungus caps (10) | 1,560 | A convex hull per cap, kept to its 18 most spread-out corners (at most 32 triangles) | 320 |
| Hanging roots (1 object, 232 strands) | 10,286 | A closed skin 4 cm outside the strands: MeshLab's resampling of their distance field at 3 cm cells, simplified to 900 triangles and sealed | 900 |

The roots hang from 4.78 m to 8.33 m. The reachable ground under them is at most 0.82 m high, so a standing player's head stays more than 2 m below them. Their skin is there for thrown objects and projectiles.

## Criterion 1: fit, 95% of render-surface samples within 0.10 m on every piece

Two separate measurements, with different samples:
- **Builder tool:** Blender BVH `find_nearest`, 20,000 samples.
- **Independent check:** `plate01_collision_check.py`. It uses numpy only and no Blender. It reads the GLBs itself, takes 20,000 new area-weighted samples (seed 7), and computes the exact point-to-triangle distance by brute force.

**Region measured:** each piece's whole render mesh, every triangle of every object in it. For the dressing, that is all 67 objects (71,958 triangles).

| Piece | Render triangles | Collision triangles | Vertices in the file | Within 10 cm (builder / independent) | Distance p95 / max | Open / non-manifold edges | Area facing like the render |
|---|---|---|---|---|---|---|---|
| P01-C | 29,999 | 2,492 | 1,211 | 100.0% / 99.99% | 2.8 / 11.2 cm | 0 / 0 | 99.0% |
| P01-DRESSING (all 67 objects) | 71,958 | 2,414 | 1,247 | 100.0% / 100.0% | 3.5 / 10.5 cm | 0 / 0 | 90.1% (see "One-sided engines" below) |
| P01-E | 30,000 | 2,480 | 1,238 | 97.75% / 97.8% | 7.2 / 24.5 cm | 0 / 0 | 99.8% |
| P01-FLOOR | 29,999 | 2,466 | 1,235 | 100.0% / 100.0% | 0.8 / 3.2 cm | 0 / 0 | 99.9% |
| P01-N | 30,000 | 2,474 | 1,239 | 99.8% / 99.8% | 3.8 / 21.6 cm | 0 / 0 | 99.9% |
| P01-NE | 30,000 | 2,496 | 1,252 | 99.8% / 99.8% | 4.3 / 16.1 cm | 0 / 0 | 100.0% |
| P01-NW | 30,000 | 2,474 | 1,235 | 98.6% / 98.5% | 6.5 / 21.3 cm | 0 / 0 | 99.9% |
| P01-ROOF | 59,999 | 2,470 | 1,235 | 99.9% / 99.9% | 4.1 / 22.9 cm | 0 / 0 | 99.8% |
| P01-S | 29,999 | 2,462 | 1,214 | 99.2% / 99.2% | 5.2 / 22.2 cm | 0 / 0 | 99.9% |
| P01-SE | 29,999 | 2,480 | 1,239 | 98.6% / 98.9% | 6.0 / 24.5 cm | 0 / 0 | 99.6% |
| P01-SW | 29,999 | 2,480 | 1,236 | 99.2% / 99.2% | 5.9 / 21.2 cm | 0 / 0 | 99.8% |
| P01-W | 29,999 | 2,474 | 1,236 | 99.0% / 99.1% | 5.8 / 28.4 cm | 0 / 0 | 99.3% |

**The dressing by kind** (independent check: 4,000 samples on each kind's own render surface):

| Kind | Share of the dressing's area | Within 10 cm | Distance p95 / max |
|---|---|---|---|
| Husks | 55.5% | 100% | 4.2 / 8.5 cm |
| Clay posts | 19.6% | 100% | 0 / 0 cm (the post is a box) |
| Wire frame | 6.8% | 100% | 2.7 / 2.7 cm |
| Candles and flames | 3.4% | 100% | 2.7 / 4.4 cm |
| Fungus caps | 9.1% | 100% | 3.0 / 5.0 cm |
| Hanging roots | 5.6% | 100% | 3.6 / 7.7 cm |

- **The worst piece** is P01-E, at 97.75% (builder) or 97.8% (independent). Its red samples sit on the deep relief of the upper wall and the arch's inner rim (`fit_map.png`), not on walking surfaces.
- **Triangle budget:** every file holds at most 2,500 triangles. The largest is P01-NE, at 2,496.
- **Every file:**
  - shares its vertices (distinct positions equal the vertex count);
  - is closed and wound consistently;
  - has 0 open, 0 non-manifold and 0 same-direction edges.

  A few triangles are under 1 cm² (P01-C 9, P01-S 4, P01-E, P01-SE and the dressing 1 each). None is under 1 mm².
- **The dressing's collision** is 51 closed parts, and all 51 face out (positive volume).
- **`fit_map.png`** shows every sample of the independent check, coloured by its distance to the collision:
  - green: within 5 cm;
  - amber: 5 to 10 cm;
  - red: over 10 cm.

  The dressing has four panels: husks, wire frame with posts, candle and fungus clusters, and roots. They split the same whole-piece samples by where they lie.
- **`render_vs_collision.jpg`** shows each structural piece three ways, from the same camera: its render mesh, its collision mesh, and the collision's edges over the render. It is a Cycles render with flat shading.
- **`dressing_collision.jpg`** does the same for the dressing in six views: the husks, the wire frame, candle cluster C1, fungus clusters F1 and F2, and the roots from below.

## Criterion 2: walking, a collision walk grid within 5 cm of the render walk grid on 98% of the walkable cells a player can reach

**The rule.** This is the kit's walk grid rule, written in the note in `walk_grid.json`, applied to the collision meshes:
- cells are 0.25 m on a 97 x 97 grid;
- each cell takes the ground from above;
- under an overhang, the ground below counts only if it faces up, has 1.8 m of headroom, and the sides around it face in.

As for `walk_grid.json`, the roof and the dressing are left out.

**Which cells.** The cells a player can reach use the scorecard's own rule (`plate01_road.py`, `route`):
- a flood fill from the spawn at x 12, y 12;
- moving to the 4 neighbouring cells;
- stepping up less than 0.55 m.

There are 5,177 of these cells.

| Compared with | Reachable cells within 5 cm | Every walkable cell (ground under 1.6 m) within 5 cm |
|---|---|---|
| `kit/walk_grid.json` (the kit's render walk grid, heights rounded to 1 cm) | **98.47%** (79 of 5,177 off) | 97.65% (123 of 5,230 off) |
| The render walk grid recomputed now from the shipped render GLBs, at full precision | **98.61%** (72 of 5,181 off) | 97.92% (109 of 5,231 off) |

**The 79 reachable cells that are off (against `walk_grid.json`):**
- 14 are blocked on collision.
- 65 differ in height:
  - 34 by 5 to 10 cm;
  - 15 by 10 to 20 cm;
  - 16 by more than 20 cm.
- 38 of the 79 lie within 0.5 m of a cell that is not walkable on the render grid.
- Over all walkable cells, the height difference is 0.4 cm at p50 and 5.8 cm at p98.

**Compared with try 1** (98.57%, 74 cells off), the floors' collision moved slightly. Each collapse now runs in a fresh process, and every mesh is sealed. The result is still above 98%.

**No way out of the room.** A flood fill on the collision grid itself never reaches the grid's edge.

**The two tools agree exactly.** The independent numpy version of the walk grid rule matches the builder's Blender walk grid to within 1 mm on every cell (`collision_grid_numpy_vs_tool`).

**`walk_grid.json` is slightly out of date** against the shipped render meshes: 95.3% of reachable cells agree within 1 cm, partly because the file rounds to 1 cm. It is rewritten when the pieces are next exported (step 3). The collision passes against both versions.

## Extra checks, beyond the acceptance

### Sealing: does the collision stop what the render stops?

Horizontal rays were cast at 0.5, 1.0, 1.5 and 2.0 m:
- from every reachable metre of floor;
- in 32 directions each;
- 37,440 rays in all, without the roof and the dressing.

`collision_check_independent.json` has these numbers under `sealing`, with every leak listed.

**Rays that stop on wall-like render surfaces** (steeper than 45°): 33,459.
- 98.71% are stopped by the collision within 0.25 m of the render surface (try 1: 98.83%).
- 0.61% (204 rays) are stopped by the collision more than 0.25 m before the render surface.
- 0.28% (93 rays) run on 1 m or more past the render surface (try 1: 87).
  - **None leaves the room.** The collision stops every one of them: 2.75 m past the render surface at the median, and 18.6 m past at most.
  - The 93 rays come from 36 spots. Rays from a line of floor cells meet the same spot; for example, 9 rays along the line x 14.12 at 1.0 m all meet one spot near x 14.12, y 9.13.
  - 65 of them first hit a render feature under 0.3 m thick along the ray (median 6.4 cm). These are fins and shards standing off the wall, which 2,500 triangles do not keep. At each of these 65, the collision lies within 8.5 cm of the render hit: the ray slips past a thin edge.

**Rays that stop on gentler render slopes:** 3,981. These rays run almost along the surface, so they are counted apart. 41 of them run on 1 m or more.

### The other way round: collision far from any render surface (an invisible wall)

The acceptance measures render to collision. `plate01_collision_extra.py` also measures collision to render: 3,000 samples on each collision mesh, exact distance to the nearest render triangle (seed 11). The results are in `collision_extra.json`, under `collision_to_render`.

- **Structural pieces:** 98.6% to 100% of each collision surface lies within 10 cm of the render, with at most 26 cm.
  - Few far samples lie below 2 m:
    - P01-E 10;
    - P01-NW 8;
    - P01-S 1;
    - P01-W 1;
    - P01-C 3, which are under the floor, at −0.22 to −0.15 m.
- **The dressing:** 97.0% within 10 cm.
  - All 89 samples farther than 10 cm lie at z −0.01 to 0.22 m, nearest to the wire frame (83) or a clay post (6), at most 32 cm away. That is the wire frame's slab below its lowest strand, which runs at 0.31 m.
  - This is on purpose. The slab reaches the floor so that nothing slips through the 28 cm gap under the lowest strand.
  - Everything else in the dressing's collision lies within 8.4 cm of its render: husks 7.4 cm at most, roots 8.4, candles 5.2, fungus 3.4 (`by_nearest_kind`).

### One-sided engines, and the dressing's 90.1% "facing like the render"

The dressing's collision encloses thin things in closed shapes that face out:
- the root strands, which are open tubes (5,441 open edges);
- the flames above the candle stubs;
- the undersides of the fungus caps.

Render surfaces inside such a shape face every way, so "facing like the render beside it" says little there. By kind, the share of collision area facing like the render is:

| Kind | Facing like the render |
|---|---|
| Husks | 99.2% |
| Clay posts | 100% |
| Wire frame | 100% |
| Candles | 93.3% |
| Fungus | 96.4% |
| Roots | 42.9% |

The roots bring the dressing to 90.1%. See `collision_extra.json` → `dressing_facing_by_kind`.

What an engine that collides one-sided needs is that whatever comes from outside meets a front face. `plate01_collision_extra.py` tests this with 500 rays per kind (seed 5):
- each ray is aimed at a point on the render surface;
- it starts 1.5 m out, along the surface's own facing tilted up to 60° at random;
- starts that lie inside a collision solid are dropped.

**Results** (`dressing_one_sided`):
- **Front face first:** 100% of the rays that hit the collision meet a front face first, for husks, posts, wire frame, candles and fungus. For the roots it is 99.8%: 1 ray of 484 meets a back face 4 cm before the render point, 5.8 m up.
- **Misses:** a few rays meet no collision within 0.6 m past their render point:
  - husks 10 of 500;
  - fungus 13 of 500;
  - roots 13 of 497.

  Their render points stick out past the collision. By kind, the render surface sticks out by at most 8.5 cm (the fit's maximum), so a ray that comes in at a grazing angle can pass beside the collision.

## Files

| File | What it is |
|---|---|
| `collision_report_builder.json` | The builder tool's report, a copy of `kit/collision/report.json`. It includes the dressing `by_kind` and each file's topology. |
| `collision_check_independent.json` | The independent check's report: fit (whole pieces; the dressing by kind), file topology, the wire frame rays, both walking comparisons, sealing |
| `collision_extra.json` | `plate01_collision_extra.py`: collision to render, the one-sided rays, the dressing's facing by kind |
| `fit_map.png` | Every fit sample by distance, per piece; the dressing in four panels |
| `walk_map.png` | The walking comparison against `walk_grid.json`, north up |
| `render_vs_collision.jpg` | Each structural piece: render, collision, and collision edges over the render |
| `dressing_collision.jpg` | The dressing in six views, the same three ways |
| `wire_frame_rays.png` | The wire frame, its collision, and every test ray, seen from the room and from above |
| `scorecard_before.json`, `scorecard_after.json` | The level's scorecard at 1% (as step 1 passed it) and now |

## Re-check it yourself (no Blender needed)

**Independent check.** About 4.5 minutes and under 300 MB of RAM:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py /tmp/col_check --samples 20000 --seed 11
```

Use any seed. `--no-render-grid` skips recomputing the render walk grid, which takes about a minute.

**Extra checks.** About 15 minutes; `--reverse 0` skips the slow part:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_collision_extra.py /tmp/col_extra.json
```

**The builder tool**, if you want it, takes under a minute:

```bash
python3 DarkCraft/area2/tools/memcap.py 6000 -- python3 DarkCraft/area2/tools/breakdown/plate01_collision.py
```

## Limits, said plainly

- **Static triangle-mesh colliders.** These suit static level geometry in every major engine. The dressing's small parts are already convex boxes and hulls; the husks and roots would need convex pieces to become moving physics bodies.
- **Lost relief.** Collision kept to 2,500 triangles loses relief of up to about 28 cm on the deepest wall faces (the max distance column). Thin shards standing off the walls are not kept.
- **Redone later.** The collision is rebuilt on the final pieces at step 92, because steps 3 to 50 change the pieces' geometry.
