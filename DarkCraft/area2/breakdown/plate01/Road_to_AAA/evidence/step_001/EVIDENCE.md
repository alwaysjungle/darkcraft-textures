# Step 1 evidence

- `before/` and `after/`: walk-through screenshots (three.js viewer, 1280 x 760) from the same cameras. Close-ups about 2 m from the north, west and east walls, the heap, and the roof, plus the plate camera. `before` uses the previous kit export, `after` the new one.
- `before_after_sheet.jpg`: the same shots side by side.
- `scorecard_before.json`, `scorecard_after.json`: the level measured before and after (texture sizes and texel density per piece are under `pieces`).
- `source_detail.json`: how much fine detail the 8K source colour maps hold.
- The kit files themselves: `DarkCraft/area2/breakdown/plate01/Map_Pieces/kit/P01-*.glb`. The previous export is in git (`git show HEAD:<path>`).
- The floor (`P01-FLOOR`) was not changed.

**Correction after the critic's review (try 1).** The line above first said the floor's source has no 8K map. That was wrong:
- `Map_Pieces/floor/P01-FLOOR_tripo.glb` holds an 8192 px colour map, and it ships at 4096.
- The dressing's husk, beeswax and plaster colour maps have 4096 px sources and ship at 2048.
