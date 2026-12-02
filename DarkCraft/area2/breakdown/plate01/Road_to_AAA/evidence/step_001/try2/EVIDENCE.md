# Step 1 evidence, try 2

Try 1 was failed (`../../../verdicts/step_001_try_1.json`): the floor and the dressing did not double.

## What changed since try 1

The ten pieces were already at 4096 px colour from their 8K sources in try 1. Two more changes:
- **The floor** colour map now ships at **8192 px**, its full source size (`Map_Pieces/floor/P01-FLOOR_tripo.glb` holds an 8192 px colour map).
- **The dressing** colour maps now ship at up to **4096 px** from their sources (the husk, beeswax and plaster maps); before they were capped at 2048.

Normal and roughness maps are unchanged.

## Files

- **`before/` and `after/`:** walk-through screenshots at 1920 x 1080 from the same cameras. Close-ups 1–1.5 m from the north, west and east walls, the floor at your feet, a husk, the heap and the roof, plus the plate camera.
  - `before` is the 0% baseline kit (git `0e737dc`).
  - `after` is the current kit.
- **`crops_before_left_after_right.png`:** 640 x 320 crops at 1:1, before on the left and after on the right. Rows: north wall gold seam, floor, husk, heap, east wall, roof.
- **`screen_detail.json`:** fine detail per shot, before and after (RMS of the image minus a 1.5 px blur), with mean grey.
- **`scorecard_before.json` and `scorecard_after.json`:** the level measured. Texture sizes and texel density per piece are under `pieces`.
- **`source_detail_floor_husk.json`:** how much detail the floor and husk sources hold.
- **`../source_detail.json`:** the same for three of the 8K piece sources.
- **`upscale_experiment.json`:** AI upscaling was tried and rejected before this try. The numbers are in the file.

The kit itself is `Map_Pieces/kit/P01-*.glb`, and git `0e737dc` has the 0% baseline export.

## Limitation

The generated colour sources hold little fine detail, so their full resolution makes surfaces only slightly sharper on screen. `screen_detail.json` shows +0.1% to +9% fine detail at 1–1.5 m, and about 0% in the plate view. Real new close-up detail is a later road step (44, detail layer).
