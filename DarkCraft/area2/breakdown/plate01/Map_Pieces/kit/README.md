# Plate 01 · your 10 Tripo pieces, adjusted and assembled

The ten GLBs in `../tripo_in/` are the structural map pieces as generated. This folder holds them adjusted onto the 2D map and assembled, with the one floor you chose, the plate's dressing and the plate's light. **Each piece is turned, scaled and moved, and no geometry is cut or added. Since road step 6 the roof is also bent: its rim comes down onto each wall taken back to true proportions (P01-N, P01-S, P01-W, P01-NE so far; below).**

![sheet](Plate01_Tripo_Kit_Sheet.jpg)

## What each adjustment is

- **Rotation.** A quarter turn, chosen so the piece's tall geometry matches the map's walls for that piece. The roof is also levelled (below).
- **Scale.** One horizontal scale per piece, with x against y allowed to differ by at most 1.2× so the model keeps its look. Wall height first goes to 6 m. Once the roof is seated, each wall piece grows in height by at most a quarter, so its wall tops meet the roof; tops tucked under the roof are hidden. Road steps 6–12 take the walls back, one at a time, to a height scale at most 1.2 times the mean of their two plan scales (the height stretch in the table), and bend the roof's rim down onto their tops instead: so far P01-N, P01-S, P01-W, P01-NE.
- **Position.** Searched so the walls meet the plan's wall line and the floor covers the piece. Pieces may overlap their neighbours a little, as kit pieces do, and alternate pieces are lifted 12 mm so overlapping floors never share a plane.
- **The heap (P01-C)** keeps its plan size. The one floor closes the gaps it used to stretch over.
- **The one floor** is your P01-SE-style slab, 19 × 19 × 0.3 m. Its top sits 3 cm over the pieces' own floors, and its east edge is on the R01 arch line (x 20), so the passage keeps its own floor.

## The roof, seated on the walls

As fitted, the roof's lowest point sat at 6 m, but that point was outside the walls. The shell was tilted, and at the walls' inner faces its underside started a median 3.44 m above the wall tops, so a band of void showed all round. The seat:
- levels its underside at the walls (11.6°);
- grows it 1.1× around the sky hole;
- lowers it 1.25 m, as far as the plate camera (0.45 m under the ceiling) and a 5.9 m room allow;
- then raises the wall pieces (P01-E 1.25×, P01-N 1.244×, P01-SW 1.25×, P01-W 1.25×, P01-NE 1.192×, P01-S 1.221×, P01-NW 1.25×);
- since road step 6, takes P01-N, P01-S, P01-W and P01-NE back to true proportions and bends the roof's rim down over their tops: an S-bend that keeps the underside's length where it shows, carried on along a neighbour's top where the wall's face line runs onto it, and drooped where the roof's edge stops short of the wall line (since road step 7) or runs past it too little to reach the wall's top (since road step 8); behind P01-W's face the rim the bend pulled in is let back out toward where it ended before the bend, but held inside the wall's back face, so it stays in the wall's body (since road step 8; `plate01_roof_bend.py`; `true_proportions` and `rim_bent_onto` in `kit.json`). Over P01-NE, whose east arm stands east of the roof's edge, the rim is first drawn out over the wall and down onto its top, with the rest of the roof following as rigidly as it can (an as-rigid-as-possible solve on the roof's own surface; the sky hole and the roof's south-west part held), and the S-bends come after (since road step 9; `plate01_roof_draw.py`).

All four quarter turns of the roof about its hole were tried (`turns_tried` in `kit.json`). The fitted one stays: the others cover the walls no better by 3 points, or hide the sky hole from the plate camera.

| At the walls’ inner faces | As fitted | Seated, walls raised | Now |
|---|---|---|---|
| Gap from wall top to roof (m), 25th · 50th · 75th percentile | 1.51 · 3.44 · 4.73 | 0.0 · 0.1 · 1.3 | 0.0 · 0.22 · 2.18 |
| Wall faces with no roof over them | 30% | 21% | 10.7% |
| Ceiling over the floor (m), 1st · 50th percentile | 6.5 · 8.32 | 6.28 · 6.97 | 4.82 · 6.95 |
| Plate-camera frame that sees out of the room | 7.0% | – | 0.2% |

*Now* is this kit, with P01-N, P01-S, P01-W and P01-NE at true proportions and the rim bent onto them (`seated_on_walls.after_true_walls` in `kit.json`; the plate-camera share is this build's render). *Seated, walls raised* is the seat before road step 6, every wall raised to the roof.

What's left is where the roof model doesn't reach the walls at all, and where a wall top dips low (see `REVIEW_NOTES.md`). Adjusting can't close those.

![before and after](renders/before_after_roof_seat.jpg)

## The pieces

| Piece | Source GLB | Turn | Scale x × y × z | Stretch x:y | Height stretch | Offset (m) | Raised to the roof | Tris | MB |
|---|---|---|---|---|---|---|---|---|---|
| P01-NW | `…-1679f785bede.glb` | 270° | 10.31 × 9.48 × 14.87 | 1.09 | 1.50 | +0.0, +0.6 | 1.25× | 95,634 | 4.36 |
| P01-N | `…-3b0cf1bf264e.glb` | 270° | 7.46 × 8.95 × 9.80 | 1.20 | 1.20 | +0.0, +0.6 | no: true proportions (road step 6), the roof bent onto it | 94,782 | 4.26 |
| P01-NE | `…-5216abf2b4df.glb` | 180° | 9.73 × 8.92 × 11.18 | 1.09 | 1.20 | +0.0, +0.0 | no: true proportions (road step 9), the roof bent onto it | 94,726 | 4.47 |
| P01-W | `…-b501f8fd0aa9.glb` | 269° | 9.53 × 8.00 × 10.47 | 1.19 | 1.20 | -0.9, -0.3 | no: true proportions (road step 8), the roof bent onto it | 95,948 | 4.72 |
| P01-C | `…-83dede545d14.glb` | 0° | 5.33 × 5.61 × 5.47 | 1.05 | 1.00 | +0.0, +0.0 | – | 96,996 | 5.14 |
| P01-E | `…-dc063b17c9e1.glb` | 180° | 9.61 × 8.07 × 12.69 | 1.19 | 1.44 | +0.3, +0.3 | 1.25× | 98,184 | 4.35 |
| P01-SW | `…-9adb889b7ad0.glb` | 0° | 9.82 × 9.82 × 13.40 | 1.00 | 1.37 | +0.0, +0.0 | 1.25× | 98,768 | 4.49 |
| P01-S | `…-48b99f3d04af.glb` | 90° | 8.54 × 9.32 × 10.71 | 1.09 | 1.20 | +0.0, -0.3 | no: true proportions (road step 7), the roof bent onto it | 97,452 | 4.68 |
| P01-SE | `…-54352f8c737a.glb` | 90° | 9.78 × 10.21 × 10.42 | 1.04 | 1.04 | -0.3, +0.0 | – | 96,690 | 4.32 |
| P01-ROOF | `…-f6340a5559c5.glb` | 123° | 25.51 × 28.06 × 11.90 | 1.10 | – | +0.3, +1.5 | seated, see above | 94,662 | 4.11 |

*Stretch x:y* is how much the two plan scales differ (at most 1.2). *Height stretch* is the height scale over the mean of the two plan scales, √(x·y): 1 keeps the model's own proportions; the road takes each wall to at most 1.2.

**Floor:** pieces alone leave 8.87 m² of the room's floor open, and the one floor covers it. Floor covered twice by pieces: 67.17 m² (overlaps).

**Where neighbouring walls still disagree** (metres along each seam): P01-NW|P01-N 1.6, P01-N|P01-NE 0.4, P01-SW|P01-S 1.3, P01-S|P01-SE 6.7, P01-SW|P01-W 1.4, P01-W|P01-NW 1.7, P01-S|P01-C 0.6, P01-SE|P01-E 1.8, P01-E|P01-NE 2.2. P01-S has its own side wall on its east edge where the map has open floor (S|SE). Trimming it would be an edit, not an adjustment.

## Leak test

`leaks.json` and `renders/leaks_over_map.png` come from `plate01_kit_leaks.py`. From 116 walkable points it casts 62,640 level rays (1, 2.5 and 4.5 m up) and 33,408 upward rays. Of these, **54 level rays and 127 upward rays leave the room** other than through the sky hole.
Red circles on the map are wall gaps and blue squares are roof gaps. `renders/roof_seal_map.png` shows where the roof meets each wall.

**Contacts.** For each dressing group, the gap between its lowest point and the kit beneath it: C1 +0.00 m, C2 +0.00 m, C3 +0.00 m, F1 +0.00 m, F2 +0.01 m, W1 -0.01 m, doll husk H1 +0.00 m, doll husk H2 +0.01 m. The roots hang from the sky hole by design. Nothing floats.

## Dressing and light

`P01-DRESSING.glb` (16.18 MB) holds the plate's props at their plan marks, each dropped onto the kit:
- candles C1–C3;
- amber fungus F1 and F2;
- the brass wire frame W1;
- the hanging roots under the sky hole;
- two husks on the heap (a Tripo model of their own).

The light follows the painting: daylight down the sky hole, a visible shaft onto the heap, candle pools, fungus glow and a low warm bounce. It was chosen by scoring 15 lighting variants against the art, region by region (`renders/variants/`). `kit.json` lists the candle and fungus lights.

## Using the kit

- **The files.** Each `P01-*.glb` ships its source's full density as LOD0 (94,662 to 98,768 triangles a piece) and is already placed. Colour maps are 4096 px (the floor's 8192 px, its full source), normal and roughness maps 2048 px. Import them all into Blender or an engine and the plate assembles itself.
- **Collision.** `collision/P01-*_COL.glb` holds one collision mesh per piece, at most 2,500 triangles each: positions only, with shared vertices, in plan coordinates with no node transform: place each file as it is, not under its render piece's node (which carries a translation). Each is closed and wound consistently. The dressing's covers all 67 of its objects: the two husks simplified, a box per clay post, an upright box per candle stub taking in its flame, one slab for the brass wire frame from the floor to its top strand, a convex hull per fungus cap, and a closed skin 4 cm around the hanging roots. `collision/report.json` holds the fit to the render meshes (by kind for the dressing) and the walking check.
- **Coordinates.** Units are metres. x is east and y is north in the plan, the floor is at 0 (the plan datum is −60), and glTF is Y-up.
- **The record.** `kit.json` records every transform, the fit scores, the roof seat and the seam and coverage checks. `walk_grid.json` holds the ground height every 0.25 m for walking.
- **The views.** `renders/` holds the plate camera, two walking-height views, the aerial and exploded views, the fit on the map and the seal and leak maps. Not every view is re-rendered on every build: `aerial_no_roof.png` at c29ff89 (2026-12-02); `before_after_roof_seat.jpg` at c29ff89 (2026-12-02); `exploded_roof_lifted.png` at c29ff89 (2026-12-02); `fit_over_map.png` at c29ff89 (2026-12-02); `leaks_over_map.png` at this build (not yet committed); `plate_camera.png` at this build (not yet committed); `plate_camera_void.png` at this build (not yet committed); `roof_seal_map.png` at this build (not yet committed); `top_raw.png` at c29ff89 (2026-12-02); `walk_N01_to_R01.png` at c29ff89 (2026-12-02); `walk_R01_to_N01.png` at c29ff89 (2026-12-02).
- **The walk-through.** `viewer/index.html` is a browser viewer. It has the plate camera, the painting as an overlay on it, presets, a mini-map and a walk mode. Serve `Map_Pieces/` (for example `python3 -m http.server`) and open `/kit/viewer/`.

## Rebuild

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py                  # full quality: renders, GLBs, kit.json (about 25 min on CPU)
python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py --quick          # half-size renders, for checking
python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py --export-only    # GLBs and kit.json only, renders kept
python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py --keep-roof      # the roof as fitted, not seated (--keep-walls: no wall raise)
python3 DarkCraft/area2/tools/breakdown/plate01_kit_leaks.py                  # leak test and roof seal map on the exported GLBs
python3 DarkCraft/area2/tools/breakdown/plate01_collision.py                  # collision meshes and their report (Blender as a Python module)
python3 DarkCraft/area2/tools/breakdown/plate01_collision_check.py OUT_DIR    # the same checks, independently, without Blender
python3 DarkCraft/area2/tools/breakdown/plate01_collision_extra.py OUT.json  # beyond the acceptance: collision far from the render; one-sided rays at the dressing
python3 DarkCraft/area2/tools/breakdown/plate01_kit_report.py                 # this README and the sheet
```
