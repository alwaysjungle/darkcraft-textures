# Plate 01 · The Shard Fall: map breakdown

> **The level as it stands is in [`Map_Pieces/kit/`](Map_Pieces/kit/README.md).** It has:
> - the 10 generated structural pieces, adjusted onto the map;
> - the one floor;
> - the dressing and light;
> - a browser walk-through ([`viewer/index.html`](Map_Pieces/kit/viewer/index.html));
> - the open issues, in [`REVIEW_NOTES.md`](Map_Pieces/kit/REVIEW_NOTES.md).
>
> The breakdown below is how the plate was read and planned.

Area 2, The Mended Deep. The 14 Dark Craft map-breakdown methods (skill `darkcraft-map-breakdown`), run on the dressed reference plate 01.

**The plan takes precedence.** The art was read for style, light, atmosphere and natural shape, and that shape was written back into the 2D plan (`paper/shapes.json`, drawn on Sheet 1) and the playable blockout (`game/level.js`). The plan kept the 16 x 16 envelope, floor -60, roof 8, the 4 x 4 sky, the R01 exit and N01.

[Overview of all 14 boards](Overview.jpg) · [Plan detail](Foundation/Plan/Plan_Detail.png) · [Art beside the new blockout](Views/Clean_Comparison.png)

| # | Method | Result | Files | Limit |
|---|---|---|---|---|
| 01 | [Review candidate traces](Methods/01_review/Board.jpg) | 54 candidates -> 16 faces, 13 joints, 4 open edges, 34 rejected | `Reference/Trace/Candidate_Review.json, Review_Readback.json, reviewed_traces.json` | Rule-based review with recorded criteria, audited by eye; wall base, heap, exit and sky rim traced by hand. |
| 02 | [Read plates and gold seams](Methods/02_boundaries/Board.jpg) | 16 plate outlines; median seam 4.0 px over 13 joints | `Reference/Trace/geometry.json, stone_ids.png` | Apparent width only. |
| 03 | [Exact pixels](Methods/03_pixels/Board.jpg) | (1640, 1120) = RGB (100, 83, 65) #645341, raster offset 9,251,640 | `Full_Translation/Worked_Pixel.json` | Decoded-raster offset, not file offset. |
| 04 | [Regions, parts, paths, optical](Methods/04_layers/Board.jpg) | 5 context, 19 parts, 19 paths, 40 optical | `Full_Translation/Geometry/labels.npz, features.json` | Context from material classes. |
| 05 | [Light, texture, seams](Methods/05_optics/Board.jpg) | 67 across-seam profiles at 0.25 px, median bright band 7.0 px | `Full_Translation/Signal/*, Edits/seam_profile.json` | Image proxies; appearance.npz is regenerated, not committed. |
| 06 | [Tonal patches and pyramid](Methods/06_color/Board.jpg) | 817,160 patches; 12-level pyramid restores exactly | `Full_Translation/Geometry/tonal_patches.npz, Signal/pyramid.npz` | One plate holds many patches. |
| 07 | [Colour mesh](Methods/07_mesh/Board.jpg) | 17,732 vertices, 35,070 triangles, exact replay True | `Full_Translation/Mesh/*` | 2D image plane. |
| 08 | [Plan first, art returned to it](Methods/08_plan/Board.jpg) | natural floor 266.2 u2 vs plan 256 u2; 7 differences resolved for the plan | `Foundation/Plan/plan.json, Plan_Detail.png, paper/shapes.json, paper sheets` | Envelope, floor, roof, sky, exit and N01 unchanged. |
| 09 | [Plan wireframe over the art](Methods/09_wire/Board.jpg) | 637 segments; bearings agree, depth does not | `Foundation/Plan_Wire.json, Views/Plan_Wire_over_Art.jpg` | Blockout camera, not a fitted one. |
| 10 | [Recipes to plan surfaces](Methods/10_materials/Board.jpg) | 9 recipes with donor crops, RGB and library textures | `Foundation/Material_Recipes.json, Art_to_Plan.md` | Donor RGB carries the art lighting. |
| 11 | [Buildable modules](Methods/11_modules/Board.jpg) | 13 modules, 37 placements | `Full_Translation/Modular_Plan/Modules.json` | Plates are donor shapes (normalised chart). |
| 12 | [Carry surfaces round](Methods/12_continuity/Board.jpg) | 8 transfer rules; 47% of the wall observed, 53% inferred | `Full_Translation/Surface_Transfer.json, Views/*` | West wall and west halves inferred. |
| 13 | [Camera fit](Methods/13_camera/Board.jpg) | RMS 19.2 px, fov 50.5 deg, camera at roof height outside the room; bearing check 0.3 u | `Build/Source/data/landmarks.json, clean_camera_fit.json` | Generated art is not metric: the reason for plan precedence. |
| 14 | [Build and route](Methods/14_validation/Board.jpg) | route 300/300, cells 1077/1077, spawn z -58.8 hp 100; level 56 ok; paper verifier PASS | `Build/Checks/Plan_checks.json, Views/Clean_Comparison.png` | Static blockout at the listed positions. |

## Differences between the art and the plan

- **D1** Art: a second tunnel mouth in the south wall (image x 2080-2440). Plan: no exit there. Resolved: blind alcove 1.6 deep, roof 2.6, kept dark; the only exit stays R01 east.
- **D2** Art: a large clay outcrop fills the right foreground. Plan: south wall straight at y 4. Resolved: outcrop pushes the wall 2.0 into the room at x 8.5-11.5, outside the route and the arrival heap.
- **D3** Art: the heap sits nearer the camera than N01 (back-projects about 3 u west). Plan: N01 (12, 12). Resolved: heap centred on N01: its bearing in the art matches N01 to 2 px, only the depth disagrees.
- **D4** Art: a deep ledge along the north and north-east walls (about 6 u at plan scale). Plan: flat floor. Resolved: bench 2 u deep, 0.5 high (one step, walkable), from x 13 on the north wall round to the exit jamb.
- **D5** Art: a raised sill, about 1 u, under the exit with a candle. Plan: R01 leaves flush at z -60. Resolved: a 0.3 rubble lip, walkable; the candle moves to the north jamb.
- **D6** Art: the roof reads low (5-6 u) with collapsed pockets, the hole larger and ragged. Plan: roof 8, sky 4 x 4. Resolved: dome: 8 within 3 u of the hole, 7 to 6 u out, 6 at the walls; ragged rim 0.5 outside the 4 x 4 core.
- **D7** Art: camera fit from six landmarks lands at roof height outside the room (RMS 19 px). Plan: eye-height camera at (5.5, 16). Resolved: generated art is not metric; depths are taken from the plan, bearings and relative shape from the art.

## Rebuild

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_plan.py        # art -> natural shape in paper/shapes.json
python3 DarkCraft/area2/tools/build_level.py                  # blockout from the plan
python3 DarkCraft/area2/tools/paper_map.py                    # sheets
python3 DarkCraft/area2/tools/breakdown/plate01_reference.py   # methods 1, 2, 4
python3 DarkCraft/area2/tools/breakdown/plate01_build.py       # methods 9-12
```

Methods 3, 5, 6 and 7 use `.claude/skills/darkcraft-map-breakdown/scripts/breakdown.py` on `Foundation/Reference/Plate01_Shard_Fall.png`.
