---
name: darkcraft-map-breakdown
description: Dark Craft's 14-method pipeline for breaking a map down from its reference art and its paper plan into an editable, verified build. Covers reviewed traces, stone and joint geometry, exact pixel translation, layered regions, optical measurements, tonal patches and a reversible pyramid, an image-plane colour mesh, the plan read at three scales, plan wireframe over the art, material recipes bound to plan surfaces, buildable modules, 360-degree surface continuity, a fitted camera from a second reference, and route validation of the build. Use whenever the user asks to break down, translate, trace, measure or rebuild a Dark Craft plate, ref image or area; to make a build "look just like the ref"; to bind ref art to the plan; to fit a camera to concept art; or names any of these methods, the Bluefall, the Charcoal Kiln or "map breakdown methods".
---

# Dark Craft map breakdown

The user's own method set, taken from Area 1: Plate 27 (the Bluefall) and Plate 1 (the Charcoal Kiln). Fourteen methods turn a reference plate plus the paper plan into an editable build whose numbers trace back to source pixels and plan dimensions.

The original bundle is in `assets/gallery/`. `Index.html` is the illustrated gallery and `Overview.jpg` is all 14 boards on one sheet. `Methods/NN_*/` holds each method's README and Board. **Look at a method's Board before doing that method**: it shows what the finished result looks like. The original data and code (`Sources/`) live on the user's E: drive. The gallery links to them, but they are not in this bundle. `scripts/breakdown.py` reimplements the code-heavy steps so they run here.

## Ground rules

- **Two sources, two jobs.** The dimensioned drawings and written plan decide geometry. The perspective artwork decides appearance. Never take a dimension from the art when the plan has one. Where they disagree, record the difference; don't silently pick one.
- **Native coordinates.** Image work uses the source's native pixels: origin top-left, x right, y down, pixel centres at integers. Plan work uses x east, y north, z elevation in plan units (the doll is 1.2 tall). In three.js that maps to (x, z, -y). Never measure on a resized copy without recording the scale.
- **Everything is a record.** Each face, joint, region, recipe, module and check gets an ID and a saved file, and each decision is written down. Nothing exists only in a picture.
- **State the limits.** Every method has an interpretation limit (listed below and in `references/methods.md`). Say what a number does not prove. For example, a dark-band width is apparent, not a physical depth.
- **Done means it looks just like the ref.** The build is checked against the artwork from the fitted camera, and along the route, before anyone calls it finished. Complete means a AAA level-design team would accept it.
- **Build medium.** Plate 1's editable build is a Blender scene. When the user has asked for code only ("all code no blender"), the editable build is the three.js level, and the same checks run there: refshot cameras, route bot, floor and wall probes.

## When the art came from a generator (learned on Area 2, Plate 01)

Generated art is not metric. A camera fitted from plan landmarks gives a consistent fit, but in the wrong place: on Plate 01 it landed at roof height, outside the room. The plan therefore takes precedence, and the art's shape is *returned to the plan*, not measured from it:

1. **Calibrate.** Project the plan with the camera that rendered the generator's guide (`refart.py` shots). Check the bearings on a fixed feature, such as an exit's jambs. Plate 01 matched to within 0.3 u.
2. **Take bearings.** Map every art feature to the plan wall it faces, using its image x along that camera's rays.
3. **Take relative shape.** Measure where the traced wall base comes closer or recedes against the plan, normalised by the median ratio. Turn that into offsets inside a tolerance band (1.25 u). Build the outline radially from the room centre and smooth it lightly, so corners round without ears.
4. **Keep the plan's fixed items exact:** the envelope, floor, roof, sky core, exits and nodes. Size raised features by the plan: walkable steps of 0.6 or less, and a heap under the spawn. Keep clearance round the reference camera, the heap and the route.
5. **Record every disagreement** (`plan.json` differences), and mark the walls the art never shows as *inferred*.
6. **Write it back.** Put the outline in `paper/shapes.json` (drawn by `paper_map.py`). `build_level.py` then rasterises it to 0.5-unit floor pieces, a domed roof, a ragged sky rim, and the heap, bench and lip. Re-run the level validation and the paper route verifier, then probe in the game: route samples, every floor cell, and the spawn.

The worked case is in `DarkCraft/area2/breakdown/plate01/` and `DarkCraft/area2/tools/breakdown/plate01_*.py`.

## The pipeline

Run the methods in four phases. A phase can be partly skipped when its inputs don't exist: say which, and why.

**A. Read the reference (methods 1–7)**
1. **Review candidate traces.** An automatic or first pass proposes edges. Review each one against native pixels and keep a decision record per candidate. A closed face is kept where its perimeter is supported. A visible fragment becomes an open edge, with what's unresolved noted. Joints are recorded separately. *Benchmark (Bluefall):* 117 candidates became 18 faces, 11 joints and 19 open edges.
2. **Read stone outlines and joint widths.** Each face stores its native outline and is filled into a face-ID raster. Each joint stores its path, plus dark-band widths sampled across it (`breakdown.py profile`). *Benchmark:* S0130 spans x 376–1518, y 1207–1534. The median width of R0005 is 10.19 px. *Limit:* width depends on light and perspective.
3. **Recover exact pixels.** For any coordinate, give the exact RGB, hex and decoded-raster byte offset, plus its owning region, patch and planned surface (`breakdown.py pixel`). Keep the file and raster hashes so the source can be restored byte for byte. *Benchmark (Kiln):* (951, 347) is RGB 157,158,162 (#9D9EA2) at offset 2,867,685, and is timber K0021 in patch P64323. *Limit:* the decoded-raster offset and the compressed-file offset are different coordinates.
4. **Separate regions and feature types.** Make four independent ownership rasters at the same coordinates: context, part, path and optical (`breakdown.py layers`). Also keep the per-feature outlines as JSON and SVG, because those keep the overlaps. *Benchmark:* 9 context regions, 506 parts or paths, 639 optical records.
5. **Measure light, texture and seams.** Record luminance, local contrast, slopes, texture direction and a warm signal (`breakdown.py optics`). Take across-seam brightness profiles at 0.25 px steps (`breakdown.py profile`). *Benchmark:* 897 kiln contact profiles. *Limit:* relief, normals and warm signal are image proxies, not physical normals or emissive power.
6. **Group tones and keep detail across scales.** Group pixels into connected tonal patches with ids, bounds, area and mean RGB (`breakdown.py patches`). Build a reversible pyramid of horizontal, vertical and diagonal detail at 12 scales, and decode it in reverse to restore the image exactly (`breakdown.py pyramid`). *Benchmark:* 590,571 patches. *Limit:* one stone can hold many patches.
7. **Edit colour on a triangle mesh.** Build an image-plane mesh with vertex colours and a signed RGB residual, so mesh plus residual equals the source exactly. Edit vertex colours to repaint while keeping the fine detail (`breakdown.py mesh`). *Benchmark:* 25,725 vertices and 51,087 triangles. At (951, 347), triangle 7301 gives (152,157,161) and the residual adds (5,1,1). *Limit:* it's 2D, not metric geometry.

**B. Read the plan (methods 8–9)**

8. **Resolve the layout at three scales.** The slice general arrangement gives route connections and approach and exit. The detail drawing fixes footprints, such as the basin and stair. The profile and sections give floor levels and clearance. The written schedule names the feature and its dimensions. *Benchmark:* the Bluefall is S3.A01, a 13-unit fall into a deep basin, with the F5 datum at FL −556. In this repo the plan lives in `paper_map.py` data and the ledger: use its node, room and section IDs.
9. **Read the plan as a spatial wireframe.** Export east, north and elevation line segments covering floor edges, datum changes, guide heights, liquid boundaries and the route. Rotate the wireframe, and overlay it on the art from a camera (`breakdown.py wire`). Then list where the drawing and the art composition diverge. *Benchmark:* 264 segments. *Limit:* until method 13 is done, the camera is a schematic seed with no fitted control points, so say so.

**C. Bind and build (methods 10–12)**

10. **Assign sampled appearance to plan surfaces.** Each material recipe = a donor crop with its native RGB + the planned surface that receives it. Wall and floor patches bind by registered plan coordinates; named features (fall, basin, stair) bind by name. Pair each recipe with scan channels (colour, normal, roughness, displacement) from the texture library. *Benchmark:* 5 Bluefall recipes: M01 resin fall, M02 basin, M03 slab stair, M04 gorge walls (11 segments), M05 floor slabs (2 patches). *Limit:* sampled RGB includes the art's lighting; the scan channels are the material.
11. **Divide the space into buildable modules.** Give each module (door, shell sector, course, hoop, floor patch, shaft part) local dimensions from the plan, and editable outlines fitted from native traces onto its face. Record physical dimensions where the plan supplies them; otherwise use a normalised chart, with donor reuse noted. *Benchmark (Kiln):* 69 modules, 77 faces and 1,480 placements from 863 reference IDs. The south door is 2.6 × 3.2 units.
12. **Carry surfaces around the space.** Write a transfer specification that orients material along local axes. It carries compatible finishes through adjoining patches and corners, stops at real openings, and marks unseen returns, backs, crowns and undersides as *inferred*. Check it on a cutaway and on a north-up route map. *Limit:* inferred surfaces use donor material, while the plan still decides where they are.

**D. Fit and validate (methods 13–14)**

13. **Trace a second reference and fit the camera.** Use a clean or second view to expose hidden detail: trace it in native coordinates and map it onto the build surfaces. Then fit a perspective camera from plan↔image landmarks such as a crown, a doorway or a shaft (`breakdown.py camfit`). Report per-landmark residuals and explain the big ones. *Benchmark:* 52 regions and 11 crown joints. The crown-to-door separation is within about 9 px. Residuals come from shaft proportions and threshold height.
14. **Check the editable build and its route.** Render from the fitted camera beside the art, losslessly and at the art's resolution. Inspect the standard views, then probe the route: doors open, ports, landings, ladders and every walkable span. Save the probe results. *Benchmark:* 300 of 300 route samples passed, with a 2752 × 1536 render. *Limit:* the checks cover the saved static scene at the listed positions only.

## Outputs

For each plate, mirror the user's layout:

```
Plate NN - Name/
  Foundation/
    Reference/Trace/   Candidate_Review.json  Review_Readback.json  geometry.json  stone_ids.png
    Plan/              plan.json  Plan_Detail.png
    Plan_Wire.json     Material_Plan.html  Art_to_Plan.md
    Full_Translation/
      Worked_Pixel.json  Surface_Transfer.json  Inspect.html
      Signal/   fields.json  appearance.npz  pyramid.npz  warm_signal.png
      Geometry/ labels.npz  features.json  features.svg  tonal_patches.npz
      Mesh/     image_plane.ply  mesh_residual.npz  Replay.json
      Edits/    *_contact_measurements.json
      Modular_Plan/ Modules.json  Module_Faces.svg  Index.html
  Build/  Source/data/ (clean_detail.json, clean_camera_fit.json)   Checks/Plan_checks.json
  Views/  Standard_Views.jpg  North_Up_Route.png  Clean_Comparison.png  Renders/Cutaway.png
```

`references/data_contracts.md` gives the JSON shape of each file. Match the original field names whenever the E: drive files are available.

Each method also gets a **board**, a one-image proof in the style of `assets/gallery/Methods/NN_*/Board.jpg`. That's a dark background, a plate tag, the method title, a one-line rule, two or three labelled panels, and a caption with the real numbers. HTML viewers (trace review, pixel inspector, module viewer, material plan) are welcome. Make them self-contained, so they open from the folder.

## Tools

```bash
python3 scripts/breakdown.py -h          # pixel, layers, optics, profile, patches, pyramid, mesh, camfit, wire
```

Needs NumPy and Pillow, plus SciPy and OpenCV for optics, profile, patches, mesh and camfit (`pip install scipy opencv-python-headless`). Every command prints a JSON summary. The pyramid and mesh report `exact: true` only when the restore matches the source raster.

Related repo tools (Area 2 is the worked case):

| Tool | Methods |
|---|---|
| `DarkCraft/area2/tools/paper_map.py` (plan data, sheets, ledger) | 8 |
| `build_level.py` (pieces, blocks and validation into `game/level.js`) | 11, 14 |
| `game/game.js` (`GAME.refshot` for fixed cameras, the film/bot route runner in `tools/film/bot.js`) | 13, 14 |
| `tools/refart/` (blockout-to-art plates) | 10 and 13 cross-checks |

## Reporting

For each method, give the reader four things: what was done, the key numbers, the files made, and the limit. Then give the next method that depends on it. Show the boards. When a method can't run (for example, there's no second reference for method 13), say so plainly rather than producing a placeholder.

See `references/methods.md` for each method's procedure, worked example, limits and source-file list, in the user's words.
