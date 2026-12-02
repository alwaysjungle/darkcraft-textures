# Plate 01 · your 10 Tripo pieces, adjusted and assembled

The ten GLBs in `../tripo_in/` are the structural map pieces as generated. This folder holds them adjusted onto the 2D map and assembled. **Each piece is only turned, scaled and moved: no geometry is cut or added.**

![sheet](Plate01_Tripo_Kit_Sheet.jpg)

## What each adjustment is

- **Rotation.** A quarter turn, chosen so the piece's tall geometry matches the map's walls for that piece.
- **Scale.** One horizontal scale per piece, with x against y allowed to differ by at most 1.2× so the model keeps its look. Wall height goes to 6 m, where the roof sits.
- **Position.** Searched so the walls meet the plan's wall line and the floor covers the piece. Pieces may overlap their neighbours a little, as kit pieces do. Alternate pieces are lifted 12 mm so overlapping floors never share a plane.
- **P01-C (the heap) is placed last.** It covers its own piece and the open floor its neighbours leave round it.
- **The roof** is fitted to the room outline and sits on the 6 m wall tops.

| Piece | Source GLB | Turn | Scale x × y × z | Stretch | Offset (m) | Tris | MB |
|---|---|---|---|---|---|---|---|
| P01-NW | `-1679f785bede.glb` | 270° | 10.31 × 9.48 × 11.89 | 1.09 | +0.0, +0.6 | 30,000 | 1.5 |
| P01-N | `-3b0cf1bf264e.glb` | 270° | 7.46 × 8.95 × 12.77 | 1.20 | +0.0, +0.6 | 29,999 | 1.5 |
| P01-NE | `-5216abf2b4df.glb` | 180° | 9.73 × 8.92 × 12.21 | 1.09 | +0.0, +0.0 | 30,000 | 1.5 |
| P01-W | `-b501f8fd0aa9.glb` | 269° | 9.53 × 8.00 × 11.75 | 1.19 | -0.9, -0.3 | 30,000 | 1.7 |
| P01-C | `-83dede545d14.glb` | 0° | 7.01 × 6.73 × 6.87 | 1.04 | -0.3, +0.3 | 29,998 | 1.8 |
| P01-E | `-dc063b17c9e1.glb` | 180° | 9.61 × 8.07 × 10.15 | 1.19 | +0.3, +0.3 | 29,999 | 1.4 |
| P01-SW | `-9adb889b7ad0.glb` | 360° | 9.82 × 9.82 × 10.72 | 1.00 | +0.0, +0.0 | 30,000 | 1.5 |
| P01-S | `-48b99f3d04af.glb` | 90° | 8.54 × 9.32 × 13.16 | 1.09 | +0.0, -0.3 | 29,999 | 1.7 |
| P01-SE | `-54352f8c737a.glb` | 90° | 9.78 × 10.21 × 10.42 | 1.04 | -0.3, +0.0 | 29,999 | 1.4 |
| P01-ROOF | `-f6340a5559c5.glb` | 123° | 25.51 × 28.06 × 26.75 | 1.10 | +0.3, +1.5 | 30,000 | 1.3 |

**Result:** floor not covered by any piece 0.0 m² of 276 m²; floor covered twice 74.12 m² (overlaps).

**Where neighbouring walls still disagree** (metres along each seam): P01-NW|P01-N 1.6, P01-N|P01-NE 0.4, P01-SW|P01-S 1.3, P01-S|P01-SE 6.7, P01-SW|P01-W 1.4, P01-W|P01-NW 1.7, P01-S|P01-C 0.6, P01-SE|P01-E 1.8, P01-E|P01-NE 2.2.

**Known differences from the plan:**
- **P01-S has its own side wall** on its east edge, where the map has open floor (S|SE 6.7 m). Trimming that wall would be an edit, not an adjustment.
- **The heap** grows to cover the floor round it, so it reads larger than the plan's 4.4 m.

## Using the kit

- **The files.** Each `P01-*.glb` is decimated to 30,000 triangles with 2048 px textures and is already placed. Import all ten into Blender or an engine and the plate assembles itself.
- **Coordinates.** Units are metres. x is east and y is north in the plan, the floor is at 0 (the plan datum is −60), and glTF is Y-up.
- **The record.** `kit.json` records every transform, the fit scores and the seam and coverage checks.
- **The views.** `renders/` holds the fit on the map, the aerial and exploded views, two walking-height views and the plate camera.

## Rebuild

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py          # full quality (about 15 min on CPU)
python3 DarkCraft/area2/tools/breakdown/plate01_tripo_kit.py --quick  # half size, for checking
```
