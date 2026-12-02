# Plate 01 · overnight notes for your review

You asked me to finish the level and then polish it without stopping, noting issues instead of asking. These notes cover what changed, what I decided on your behalf, and what still needs your call.

## Look at these first

1. **The walk-through:** [Shard Fall Walkthrough](https://claude.ai/artifact/6LM2kQX3TPkAqFf1QjAn1V). It's a browser viewer of the assembled level. It's private to you; share it from its Share menu.
   - Views: the plate camera (matched to the painting), an aerial, and two walking-height views.
   - Toggles: roof, dressing and the mini-map.
   - Walk mode: WASD on desktop. It follows the floor, heap and bench, takes steps up to 0.55 m and slopes up to 60°, and stops at walls. You can walk out through the R01 arch along its passage.
   - **Art overlay:** lays the painting over the plate camera view, with an opacity slider. The camera is the one matched to the art, so you can judge the match directly.
   - A mini-map shows where you are and which way you face.
   - The same page is in `viewer/index.html`.
2. **`Plate01_Tripo_Kit_Sheet.jpg`:** the art beside the plate camera render, then the other views.
3. **`renders/roof_seal_map.png` and `renders/leaks_over_map.png`:** where the room still lets you see out.

## What the level is now

- **Structure:** your 10 Tripo pieces, each only turned, scaled and moved onto the 2D map.
- **Floor:** the one floor in the P01-SE style you chose, 19 × 19 × 0.3 m, its top 3 cm over the pieces' own floors.
- **Roof:** seated on the walls (new tonight, see decision 3).
- **Dressing at the plan marks:**
  - candles C1–C3 with flames and warm light;
  - amber fungus F1 and F2 with glow;
  - the brass wire frame W1;
  - the hanging roots under the sky hole;
  - two husks on the heap.
- **Light:** daylight down the sky hole, a visible shaft onto the heap, candle pools, fungus glow and a low warm bounce. Everything else stays dark, as in the painting.
- **Game kit:** one GLB per piece, plus the floor and the dressing.
  - 30k triangles each, 2K textures. The roof keeps 60k triangles and the floor keeps 4K, because each spans the room.
  - `kit.json` holds every transform. `walk_grid.json` holds the ground height for walking.

## Decisions I made without asking

1. **Floor placement.** The floor's east edge sits on the arch line (x 20), not centred on the room. That way the R01 passage keeps its own sloping floor. The west edge runs 1.4 m into the west rock, where it's hidden.
2. **New husk model, 14 credits.**
   - The plate build's husks were 6 m blobs. I made one husk image with Nano Banana 2.1 (2 credits) and lifted it with Tripo H3.1 (12 credits).
   - It's in `dressing/husk_tripo.glb` and is used twice.
   - Length is 2.5 m, the traced size. Your Tripo brief said 1.1 m: still your call.
3. **The roof is seated on the walls, and the wall pieces are a bit taller.** This is the biggest change tonight.
   - **The problem.** As fitted, the roof's lowest point sat at 6 m, but that point lay outside the walls. The shell was also tilted 11.6°, high over the north-west. At the walls' inner faces its underside started a median 3.4 m above the wall tops, so the room showed a band of void all round. It's the black strip across the top of the earlier plate renders.
   - **What I did, all turn, scale and move:**
     - levelled the roof (11.6°);
     - grew it 1.1× around its sky hole;
     - lowered it 1.25 m, as far as the plate camera (0.45 m under the ceiling) and a 6 m room allow;
     - grew each wall piece's height by 1.19–1.25× until most of its wall tops meet the roof. Tops tucked under the roof are hidden.
   - **I tried all four quarter turns of the roof about its hole.**
     - 270° covers slightly more wall (17% uncovered against 21%), but its rim hides the sky hole from the plate camera, and the render read 10 L darker than the art.
     - The fitted orientation puts the hole where the painting has it, so it stays. `kit.json` records each turn's numbers.
   - **The result**, at the walls' inner faces:
     - median gap from wall top to roof: 3.4 m → 0.1 m;
     - 75th percentile gap: 4.7 m → 1.3 m;
     - wall faces with no roof over them: 30% → 21%.
     - The ceiling now sits at a median 7 m over the floor, rising to the sky hole. The plate-camera frame that sees out of the room went from 7.0% to 0.3%, and the sky hole stays where the painting has it. See `renders/before_after_roof_seat.jpg`.
   - **Switch it off** with `--keep-roof` (roof as fitted) or `--keep-walls` (no wall raise).
4. **Light chosen by scoring.** I rendered 15 lighting variants and scored each against the art, surface by surface (`renders/variants/`). The winner puts:
   - a wider, cooler shaft on the heap;
   - less sky fill on the floor;
   - candles at 55 W.
5. **Heap size.** The heap is back to its plan size, about 4.4 m. The one floor closes the gaps it used to stretch over.
6. **Wall-foot props.** If a prop's plan mark falls inside a generated wall, it steps toward the room until it finds floor.
7. **The heap-to-exit walking view** stands at x 6, y 11, picked by casting sight lines to the R01 arch: 99% of the opening is visible past the heap and the husks.
8. **The dressing GLB went from 16 MB to 5.8 MB.** The husk's mesh and textures are shared, and the dressing textures are capped at 2K.
9. **Props settled.** After each prop drops onto the kit, it settles until it bears on the surface: the brass frame W1 came down 4.6 cm. A contact check (`leaks.json`) finds nothing floating.
10. **The archive is two ZIPs.** It's in `complete levels/Area 2 - The Mended Deep/Plate 01 - The Shard Fall/`, split so each ZIP fits under GitHub's 100 MB file limit:
    - the plate breakdown and its Blender build;
    - the level kit with the map pieces.

    The ID JPG and a manifest of both sit beside them. Unzip both into one folder.

## Open issues for you

1. **The roof model can't seal the room by adjustment alone.**
   - Even seated, 21% of the walls' inner faces have no roof over them. 396 of 33,696 upward leak rays still leave the room other than through the sky hole, down from 3,500 as fitted. 279 of them pass over the north-east and south-east wall tops.
   - The worst spot is the north-east corner (x 20–22, y 15–21), where the roof model doesn't reach the walls. See `renders/roof_seal_map.png`.
   - The plate camera barely sees it. In the walk-through, look up near those walls.
   - The real fix is a roof whose rim follows the room outline and rests flat on the wall tops. The prompt for that is in "A roof brief" below, if you want to regenerate P01-ROOF.
2. **A slot high on the west wall.** Where P01-W meets P01-NW (around x 2.5–3.2, y 15.2–17.4), the leak test finds a slot about 4.5–5.1 m up.
   - P01-NW's west wall dips to about 4.3 m there, under a roof that's higher.
   - You see it as a dark notch at the top of the west wall when you look west from the middle of the room.
   - Closing it would take P01-NW more than the 1.25× height I allowed. That pushes its other walls far up through the roof, so I left it.
   - Fix: a wall piece with a level top, or an artist's nudge.
3. **P01-S side wall.** P01-S has its own wall on its east edge, where the map has open floor (6.7 m along the S|SE seam). Fixing it means trimming the model or regenerating P01-S without side walls. I left it, because you asked for adjustments only.
4. **P01-N ledge.** P01-N's ledge runs north–south along its east edge, not along the wall. It's low (0.5 m), so I left it.
5. **Husk size.** 2.5 m (traced) or 1.1 m (Tripo brief)?
6. **Two dressing materials in the browser.** The hanging roots and the clay-strata parts use texture lookups the glTF exporter couldn't map cleanly (UV sets −1 and 1). three.js falls back to the first UV set.
   - They read fine at walking distance.
   - Blender renders are unaffected.
   - An engine import may want those two materials rebuilt.

## A roof brief (if you regenerate P01-ROOF)

> The cave ceiling over the whole room as one kit piece. Its outer rim follows the room outline in the map exactly and is a flat ring 1.5 m wide at 6 m, where it rests on the wall tops: no overhang beyond the walls and no notch at any corner. From the rim, the underside of heavy red-brown clay lobes and hollows rises to 7–8 m, then to a ragged 4 × 4 m sky hole above the arrival heap, with a pale crazed rim and a short shaft to daylight. Seen from below at three-quarters, plain grey background, no props.

The map image for it is `../pieces/P01-ROOF_map.png`.

To use a new roof:
1. Put it in `../tripo_in/`.
2. Add its file name's last 8 characters to `ID` in `plate01_tripo_kit.py` as `P01-ROOF`, and remove the old one.
3. Rerun the kit script. It fits the roof, then seats it the same way.

## New tools tonight

- `plate01_kit_leaks.py` runs a leak test on the exported GLBs and draws the roof seal map.
- `plate01_kit_report.py` writes this kit's README and sheet from `kit.json`.
- `plate01_tripo_kit.py` gained:
  - the roof seat and wall raise;
  - a plate-camera void measure;
  - the walk grid, which sees the ground under the R01 arch;
  - `--export-only`, `--keep-roof` and `--keep-walls`;
  - `KIT_VARIANTS` for light tuning.
- `plate01_archive.py` now archives the level, kit included.
- The map-breakdown skill gained the lessons from tonight: seating a generated roof, measuring what the player can see out of, scoring light against the art, and walk grids under overhangs.

## Credits used overnight (Higgsfield)

- Husk image: 2.
- Husk 3D model (Tripo H3.1): 12.
- Nothing else.
