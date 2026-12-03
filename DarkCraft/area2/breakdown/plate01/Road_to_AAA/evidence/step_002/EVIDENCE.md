# Step 2 evidence: collision

**Before (the road at 1%, commit `5baca46`).** The kit had no collision at all: `scorecard_before.json` has `engine.collision: false`. Two earlier tries at this step were committed:
- `8355819`: roof fit 22%, walking 97.2%.
- `754d005`: fit and walking passed, but the files did not share their vertices and the dressing had no collision.

**After.** `Map_Pieces/kit/collision/` holds 12 collision meshes, one per piece in the kit:
- `P01-C`, `E`, `FLOOR`, `N`, `NE`, `NW`, `ROOF`, `S`, `SE`, `SW` and `W`;
- `P01-DRESSING`, which covers the dressing's props that block.

`scorecard_after.json` has `engine.collision: true`.

## How they were made

The builder tool is `DarkCraft/area2/tools/breakdown/plate01_collision.py`, which runs Blender as a Python module.

**Structural pieces.** Each collision mesh starts from that piece's render mesh as shipped:
1. Weld the texture-seam splits (1.5 cm) and close holes of up to 30 edges.
2. Collapse edges with MeshLab's quadric method. Up-facing surfaces from the floor to 2 m are weighted 60x and wall feet 4x, so the triangles go where feet land.
3. Clean up: remove null, collapsed and fin triangles (no edge shared by three or more triangles), and close the small holes this leaves.
4. Export positions only, so the file shares its vertices: welded, with no normals, UVs or materials.

Each piece is collapsed in two orders, and the first that keeps 97% of the surface within 10 cm is used. If a piece comes out over 2,500 triangles, the collapse is redone with a lower target.

**The dressing.** It gets one collision mesh for its 30 props that block:
- the 2 doll husks on the heap, simplified;
- 12 candle stubs, 2 clay posts and 14 brass pegs. These are low-poly already and kept whole, with only their exact duplicate vertices joined.

The decor that should not block has no collision: the candle flames, the amber fungus caps, the hanging root strands and the thin brass wire. Games usually leave decor like this without collision. For the record, the dressing's collision covers 80.7% of the whole dressing surface within 10 cm (`whole_dressing_within_0_10_m`).

## Criterion 1: fit, 95% of render-surface samples within 0.10 m on every piece

Two separate measurements, with different samples:
- **Builder tool:** Blender BVH `find_nearest`, 20,000 samples.
- **Independent check:** `plate01_collision_check.py`. It uses numpy only and no Blender: it reads the GLBs itself, takes 20,000 new area-weighted samples (seed 7), and computes the exact point-to-triangle distance by brute force.

**Region measured:** each piece's whole render mesh, with all its triangles. For the dressing, the region is its 30 blocking props only.

| Piece | Render triangles | Collision triangles | Vertices in the file | Within 10 cm (builder / independent) | Distance p95 | Open / non-manifold edges | Area facing like the render |
|---|---|---|---|---|---|---|---|
| P01-C | 29,999 | 2,426 | 1,197 | 100.0% / 100.0% | 2.7 cm | 74 / 2 | 99.2% |
| P01-DRESSING (props that block) | 58,152 | 2,412 | 1,272 | 100.0% / 100.0% | 3.2 cm | 32 / 0 | 99.7% |
| P01-E | 30,000 | 2,471 | 1,237 | 97.8% / 97.8% | 7.2 cm | 19 / 0 | 99.9% |
| P01-FLOOR | 29,999 | 2,466 | 1,235 | 100.0% / 100.0% | 0.9 cm | 0 / 0 | 99.9% |
| P01-N | 30,000 | 2,466 | 1,237 | 99.8% / 99.8% | 3.8 cm | 14 / 0 | 99.9% |
| P01-NE | 30,000 | 2,480 | 1,248 | 99.8% / 99.8% | 4.2 cm | 16 / 0 | 100.0% |
| P01-NW | 30,000 | 2,500 | 1,253 | 98.8% / 98.7% | 6.2 cm | 22 / 1 | 99.8% |
| P01-ROOF | 59,999 | 2,470 | 1,235 | 99.9% / 99.9% | 4.1 cm | 0 / 0 | 99.8% |
| P01-S | 29,999 | 2,463 | 1,260 | 99.4% / 99.4% | 4.8 cm | 129 / 0 | 99.9% |
| P01-SE | 29,999 | 2,490 | 1,249 | 98.7% / 98.9% | 5.9 cm | 24 / 0 | 99.7% |
| P01-SW | 29,999 | 2,486 | 1,250 | 97.2% / 97.4% | 7.9 cm | 40 / 0 | 99.9% |
| P01-W | 29,999 | 2,475 | 1,249 | 99.1% / 98.9% | 5.9 cm | 57 / 0 | 99.5% |

- **The worst piece** is P01-SW, at 97.2% (builder) or 97.4% (independent).
- **Triangle budget:** every file holds at most 2,500 triangles. P01-NW is exactly 2,500.
- **Open edges** are mostly the wall shells' own outer borders. The render pieces are open shells, not closed solids.
- **"Area facing like the render"** is the share of collision area whose triangle winding faces the same side as the render surface beside it. It matters for engines that collide one-sided.
- **`fit_map.png`** shows every sample, coloured by its distance to the collision. Green is within 5 cm, amber 5 to 10 cm, and red over 10 cm. The red sits on the deep relief of the upper wall faces (P01-SW, P01-E), not on the walking surfaces.
- **`render_vs_collision.jpg`** shows each render piece beside its collision mesh, from the same camera. It is a Cycles render with flat shading, collision edges drawn dark. The triangles crowd onto the floors and wall feet and thin out on the upper walls.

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
| `kit/walk_grid.json` (the kit's render walk grid, heights rounded to 1 cm) | **98.57%** (74 of 5,177 off) | 97.78% (116 of 5,230 off) |
| The render walk grid recomputed now from the shipped render GLBs, at full precision | **98.73%** (66 of 5,181 off) | 98.05% (102 of 5,231 off) |

**Why the acceptance counts reachable cells.** 53 cells are walkable on the grid, but no player can reach them:
- 34 lie at the grid's edge, outside the room's walls;
- 19 are pockets cut off from the floor by walls or by steps over 0.55 m;
- their ground runs from −1.91 m to 1.56 m, with a median of −0.56 m, so most are below the floor.

These cells are reported but not counted. `walk_map.png` shows them in dark grey and purple.

**The 74 reachable cells that are off (against `walk_grid.json`):**
- 11 are blocked on collision: the collision wall stands where the render's wall foot leaves floor.
- 63 differ in height:
  - 33 by 5 to 10 cm;
  - 15 by 10 to 20 cm;
  - 15 by more than 20 cm.
- 35 of the 74 lie within 0.5 m of a wall. The rest are single cells over small floor and heap bumps that the collision smooths.
- Over all walkable cells, the height difference is 0.4 cm at p50 and 5.1 cm at p98.

**No way out of the room.** A flood fill on the collision grid itself reaches the grid's edge nowhere.

**The two tools agree exactly.** The independent numpy version of the walk grid rule matches the builder's Blender walk grid to within 1 mm on every cell (`collision_grid_numpy_vs_tool`).

**`walk_grid.json` is slightly out of date** against the shipped render meshes:
- 95.3% of reachable cells agree within 1 cm, partly because the file rounds to 1 cm;
- 23 reachable cells differ by more than 5 cm.

It is the kit builder's file and is rewritten when the pieces are next exported (step 3). The collision passes against both versions.

## Extra check: does the collision stop what the render stops (sealing)

Horizontal rays were cast at 0.5, 1.0, 1.5 and 2.0 m:
- from every reachable metre of floor;
- in 32 directions each;
- 37,440 rays in all, without the roof and the dressing.

**Rays that stop on wall-like render surfaces** (steeper than 45°): 33,459.
- 98.83% are stopped by the collision within 0.25 m of the render surface.
- 0.26% (87 rays) run on 1 m or more past the render surface.
  - 60 of those 87 first hit a thin render feature, under 0.3 m thick along the ray (median 0.13 m). These are shards and fins standing off the wall, which 2,500 triangles do not keep.
  - The collision then stops the ray at the wall behind.

**Rays that stop on gentler render slopes:** 3,981.
- These rays run almost along the surface, so a 3 cm height offset there moves the hit by decimetres.
- They are counted apart: 41 of them run on 1 m or more.

The figures are in `collision_check_independent.json` under `sealing`, with the leak positions listed.

## Files

| File | What it is |
|---|---|
| `collision_report_builder.json` | The builder tool's report, a copy of `kit/collision/report.json` |
| `collision_check_independent.json` | The independent check's report: fit, file topology, both walking comparisons, sealing |
| `fit_map.png` | Every fit sample by distance, per piece |
| `walk_map.png` | The walking comparison against `walk_grid.json`, north up |
| `render_vs_collision.jpg` | Each render piece beside its collision mesh |
| `scorecard_before.json`, `scorecard_after.json` | The level's scorecard at 1% and now |

## Re-check it yourself (no Blender needed)

Takes about 4 minutes and under 300 MB of RAM:

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py /tmp/col_check --samples 20000 --seed 11
```

Use any seed. `--no-render-grid` skips recomputing the render walk grid, which takes about a minute.

The builder tool, if you want it, takes under a minute:

```bash
python3 DarkCraft/area2/tools/memcap.py 6000 -- python3 DarkCraft/area2/tools/breakdown/plate01_collision.py
```

## Limits, said plainly

- **Static triangle-mesh colliders.** These are not convex hulls. They suit static level geometry in every major engine; moving physics bodies would need convex pieces.
- **Lost relief.** Collision kept to 2,500 triangles loses relief of up to about 29 cm on the deepest wall faces (the max distance column in the reports). Thin shards standing off the walls are not kept.
- **Redone later.** The collision is rebuilt on the final pieces at step 92, because steps 3 to 50 change the pieces' geometry.
