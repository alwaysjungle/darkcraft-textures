# Plate 01 · the road to triple-A

**1%** `░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░`

0% is the level as it stood at the audit, not AAA. 100% is full AAA quality. Each step is 1%: one real fix with an acceptance test.

A step counts only when a **blind critic** passes it. The critic is a fresh reviewer for every step: it sees the goal, the acceptance test and the evidence, but never how the work was done or what the builder thinks of it. If it fails the step, the road stays at that percent until the fix is real. See `CRITIC.md`.

**Next:** step 2, Collision.

Needs: *here* = I can do it in this session; *new model* = a regenerated piece (Higgsfield or your Tripo); *your call* = a decision.

## Where the road starts (0%)

| Measure | At 0% | AAA target |
|---|---|---|
| Wall faces with no roof over them | 21% | 0% |
| Leak rays (level / upward, other than the sky hole) | 225 / 396 | 0 / 0 |
| Worst seam disagreement | 6.7 m | at most 0.5 m |
| Bench, R01 lip, heap top (plan 0.5, 0.3, 1.2 m) | 0.85, 0.55, 0.8 m | plan heights |
| Wall texel density | 68-98 px/m | at least 256 px/m |
| Wall height-to-width scale | up to 1.94 | at most 1.2 |
| Plate camera against the art (region-weighted delta-E) | 11.27 | at most 6 |
| Collision, LODs, lightmap UVs, navmesh | none | all |

## Carried forward from critics

- **For step 8** (from step 1): The roots' bark colour map now ships at 4K but cannot show until its missing UV set is fixed; until then it costs about 85 MB of GPU memory for nothing.
- **For step 57** (from step 1): Uncompressed GPU texture memory doubled to about 2.2 GB, and the floor colour map is 8K (low-end GPUs and three.js r128 downscale it). The texture budget must allow for both.
- **For step 100** (from step 1): The archived Level Kit ZIP under DarkCraft/complete levels/ still holds the 0% GLBs; refresh it at sign-off (or sooner).
- (from step 1) Evidence notes must state the image region they measured (screen_detail.json did not).

## Foundations

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 1 | **Sharper textures**: Export each piece's colour map at 4096 from its 8K source (normal and roughness stay 2048). | Every structural piece's base colour is 4096 px. Texel density at least doubles on every piece (scorecard). The plate view is otherwise unchanged and the walk-through still loads. | here | passed |
| 2 | **Collision**: A simplified collision mesh per piece (at most 2,500 triangles). | 95% of render-surface samples lie within 0.10 m of the collision. A walk grid from collision matches the render walk grid within 5 cm on 98% of walkable cells. | here |  |
| 3 | **LODs**: LOD1 (about 40%) and LOD2 (about 12%) per piece. | Mean surface deviation LOD1 at most 2 cm, LOD2 at most 8 cm. Triangle counts recorded. | here |  |
| 4 | **Lightmap UVs**: A second UV set (UV2) per piece for baked light. | UV2 present on every piece. 0% overlapping area. At least 55% of the UV square used. | here |  |
| 5 | **Navmesh**: A walkable navmesh from collision (agent radius 0.3 m, step 0.45 m, slope 45 degrees). | A path joins the spawn to the exit. Area within 5% of the reachable walk-grid area. No navmesh inside walls. | here |  |
| 6 | **Spawn and exit**: The N01 spawn on the heap and an R01 exit trigger in the passage, exported with the kit. | Spawn stands on walkable ground with at least 2.1 m headroom. The exit volume spans the passage. Path spawn to exit at most 25 m. | here |  |
| 7 | **R01 arch on the plan**: Move P01-E so its arch sits on the plan's R01. | Arch centre within 0.3 m of the plan (now about 1 m south). Seams E\|NE and SE\|E no worse by more than 0.2 m. Passage still walkable. | here |  |
| 8 | **Dressing materials fixed for glTF**: Export the hanging roots and clay-strata parts with valid texture coordinates. | No texture in P01-DRESSING points at a missing UV set. The roots show their texture in the walk-through. | here |  |

## Structure

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 9 | **Roof v2 concept**: A new roof concept image from the roof brief. | Rim follows the room outline as a flat seat ring, porous lobed underside, ragged crazed sky hole. Judged against the brief and the art's ceiling. | new model |  |
| 10 | **Roof v2 model**: The roof as a 3D model. | One through-hole (the sky hole), no other hole wider than 0.3 m, at least 6 underside cavities deeper than 0.5 m, colour maps at least 4K. | new model |  |
| 11 | **Roof v2 seated**: Fit and seat the new roof on the walls. | Wall faces with no roof over them at most 5% (now 21%). Median wall-top gap at most 0.1 m. Plate-camera void at most 0.1%. | new model |  |
| 12 | **Roof sealed**: Close every leak above the walls. | Upward leak rays at most 30 of about 33,700 (now 396), none over a wall top. | new model |  |
| 13 | **Sky hole like the art**: The hole's opening placed and sized like the art's. | From the plate camera, the opening's centroid within 3% of frame width of the art's sky opening, area within 25%. | new model |  |
| 14 | **Ceiling cavities**: The underside reads as the art's cavernous ceiling. | Side by side from the plate camera, the ceiling's hollows and lobes read like the art's (critic). | new model |  |
| 15 | **Roots on the new rim**: Re-hang the roots from the new hole rim. | Every strand's top within 5 cm of the rim. No strand passes through the roof. | here |  |
| 16 | **P01-S v2 concept**: P01-S without its east side wall, the blind alcove kept. | Open floor along its east edge, alcove 3.4 x 2.6 x 1.6 m. Judged against the map piece. | new model |  |
| 17 | **P01-S v2 fitted**: Fit the new P01-S. | S\|SE seam disagreement at most 1.0 m (now 6.7). No wall standing in the plan's open floor. | new model |  |
| 18 | **Arrival sightline**: Clear view from the heap to the exit. | From the heap top, at least 90% of the R01 opening is visible (sight-line test). | new model |  |
| 19 | **West wall sealed**: Close the W\|NW seam and its slot. | W\|NW seam at most 0.5 m (now 1.7). Zero level leak rays (now 225). | new model |  |
| 20 | **NW\|N seam**: Make P01-NW and P01-N meet. | Seam at most 0.5 m (now 1.6). | new model |  |
| 21 | **E\|NE seam**: Make P01-E and P01-NE meet. | Seam at most 0.5 m (now 2.2). | new model |  |
| 22 | **SE\|E seam**: Make P01-SE and P01-E meet. | Seam at most 0.5 m (now 1.8). | new model |  |
| 23 | **SW\|W seam**: Make P01-SW and P01-W meet. | Seam at most 0.5 m (now 1.4). | new model |  |
| 24 | **SW\|S seam**: Make P01-SW and P01-S meet. | Seam at most 0.5 m (now 1.3). | new model |  |
| 25 | **Seam faces**: No visible steps where pieces meet. | No step in a wall face larger than 0.3 m at any seam, in eight walking views (critic). | new model |  |
| 26 | **Bench at plan height**: The NE bench at the plan's +0.5 m. | Bench top 0.5 +/- 0.1 m along its run (now about 0.86). | new model |  |
| 27 | **R01 lip at plan height**: The lip at the plan's +0.3 m. | Lip 0.3 +/- 0.05 m (now 0.55). | new model |  |
| 28 | **Heap at plan height**: The heap's terraces up to the plan's +1.2 m. | Heap top 1.2 +/- 0.1 m (now 0.8). | new model |  |
| 29 | **Walls unstretched**: Walls at true proportions. | Every wall piece's height-to-width scale at most 1.2 (now up to 1.94), wall tops still meeting the roof. | new model |  |
| 30 | **P01-N v2**: Regenerate P01-N at true proportions. | Scale ratio at most 1.2, seams with neighbours at most 0.5 m. | new model |  |
| 31 | **P01-NE v2**: Regenerate P01-NE at true proportions. | Scale ratio at most 1.2, seams at most 0.5 m, bench at plan height. | new model |  |
| 32 | **P01-NW v2**: Regenerate P01-NW at true proportions. | Scale ratio at most 1.2, seams at most 0.5 m. | new model |  |
| 33 | **P01-W v2**: Regenerate P01-W at true proportions. | Scale ratio at most 1.2, seams at most 0.5 m. | new model |  |
| 34 | **P01-E v2**: Regenerate P01-E at true proportions. | Scale ratio at most 1.2, arch on the plan, lip at plan height. | new model |  |
| 35 | **P01-SW v2**: Regenerate P01-SW at true proportions, outcrop kept. | Scale ratio at most 1.2, seams at most 0.5 m. | new model |  |
| 36 | **P01-SE v2**: Regenerate P01-SE at true proportions. | Scale ratio at most 1.2, seams at most 0.5 m. | new model |  |
| 37 | **Heap v2 concept**: A mound of white porcelain shards with gold seams, terraced to 1.2 m. | Reads like the art's heap, not a ring round a dais (critic against the art). | new model |  |
| 38 | **Heap v2 fitted**: Fit the new heap at plan size. | Footprint 4.4 m +/- 0.3, top 1.2 +/- 0.1 m. | new model |  |
| 39 | **Husks on the new heap**: Drape the husks over the new heap like the art. | Bearing contact at most 2 cm, poses follow the slope (critic). | here |  |
| 40 | **Husk size**: Decide the husk size and match it to the art. | Husk length to heap width within 15% of the art's ratio. | your call |  |

## Surfaces

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 41 | **One rock palette**: Bring every wall piece to one shared clay palette. | Each wall piece's median albedo within delta-E 5 of a target taken from the art's walls. | here |  |
| 42 | **De-lit albedo**: Remove the shading baked into the colour maps. | Albedo brightness versus each mesh's own occlusion: correlation at most 0.2. | here |  |
| 43 | **Seam colour**: No colour jump where pieces meet. | Mean delta-E across each seam at most 3. | here |  |
| 44 | **Close-up detail**: A detail layer for walking distance. | Effective texel density at least 256 px/m on walls. | here |  |
| 45 | **Strata read**: Horizontal clay strata on the walls as in the art. | Side by side with the art, the walls read as layered strata (critic). | new model |  |
| 46 | **Gold seams**: Kintsugi seams as gold metal with a faint glow. | Gold texels metallic at least 0.9, roughness at most 0.35, glow visible in dark areas. | here |  |
| 47 | **Floor tone**: Keep your P01-SE floor pattern, match the art's floor value and colour. | Floor region within delta-E 6 of the art. | your call |  |
| 48 | **Crazed rims**: Fine crackle on the hole rim, the alcove lip and the shards. | Crackle visible at walking distance (critic against the art). | here |  |
| 49 | **Ceiling material**: Porous clay with crackle on the roof underside. | Reads like the art's ceiling (critic). | here |  |
| 50 | **Heap porcelain**: White glaze with gold seams on the heap. | Reads like the art's shards (critic). | here |  |
| 51 | **Husk material**: Knitted or burlap husks with stitching like the art. | Reads like the art's dolls at walking distance (critic). | here |  |
| 52 | **Brass**: The wire frame as aged brass. | Metallic at least 0.9 on brass, reads as brass in the walk-through. | here |  |
| 53 | **Candle wax**: Translucent wax and real flames. | Wax lets light through at the edges, flames emissive (critic). | here |  |
| 54 | **Fungus**: Amber translucent fungus with glow. | Matches the art's fungus colour within delta-E 8, glow visible. | here |  |
| 55 | **Normal maps consistent**: One tangent-space convention across the kit. | No lighting inversion on any piece in a test render under a moving light. | here |  |
| 56 | **Roughness and metal sane**: Physically sensible values everywhere. | Metallic at most 0.05 on clay, rock and porcelain. | here |  |
| 57 | **Texture memory**: A texture budget for the room. | Total at most 512 MB block-compressed, recorded per piece. | here |  |
| 58 | **Materials engine-ready**: One material per surface type, named for engine import. | Material list complete, no duplicates, every texture used. | here |  |

## Dressing

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 59 | **Shards round the heap**: Scatter porcelain shards round the heap like the art. | Density within 25% of the art's in the plate view. | here |  |
| 60 | **Shards at wall bases**: Shards along the wall bases and the bench. | Present where the art has them (critic). | here |  |
| 61 | **Cobwebs**: Cobwebs where the art has them. | At least 4 visible in the plate view, at the art's places. | here |  |
| 62 | **Rubble and dust**: Small rubble and dust at wall bases. | Wall bases no longer meet the floor in a clean line (critic). | here |  |
| 63 | **Candles as in the art**: Candle count and places from the art. | Every candle the art shows, within 0.5 m of its traced place. | here |  |
| 64 | **Wax drips**: Drips and puddles under the candles. | Present under every candle (critic). | here |  |
| 65 | **Fungus clusters**: F1 and F2 at the art's sizes. | Cluster sizes within 20% of the art-derived sizes. | here |  |
| 66 | **Wire loom**: The W1 loom's strands and pegs as in the art. | Strand count and layout match the art (critic). | here |  |
| 67 | **Roots**: Root density and length as in the art. | Strand count within 25% of the art's, lengths within 25%. | here |  |
| 68 | **Alcove contents**: The alcove and niches dressed as in the art. | Matches the art (critic). | here |  |
| 69 | **Soot and stains**: Soot above the candles, stains on the walls. | Present above every candle (critic). | here |  |
| 70 | **Dust in the shaft**: Dust motes in the light shaft. | Visible in the shaft in the plate view (critic). | here |  |
| 71 | **Prop sizes**: Every prop at its art-derived size. | Every prop within 10% of its art-derived size. | here |  |
| 72 | **Contacts**: Every prop sits properly. | No prop floating more than 1 cm or sunk more than 3 cm. | here |  |
| 73 | **Dressing budget**: Triangle and draw-call budget for the dressing. | Dressing at most 150k triangles and 60 draw calls. | here |  |
| 74 | **Dressing like the art**: Plate-view dressing pass. | Side by side, the dressing reads like the art (critic). | here |  |
| 75 | **Dressing clear of the route**: Walking views read intentional. | Nothing blocks the golden path; no clutter in the walking views (critic). | here |  |

## Light

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 76 | **Candle pools**: Warm candle light on the walls like the art. | Wall brightness near each candle within 6 L of the art. | here |  |
| 77 | **Shaft**: The beam's angle, width and brightness like the art. | Beam region within 6 L of the art; angle within 5 degrees. | here |  |
| 78 | **Sky opening**: Sky brightness and bloom like the art. | Sky opening region within 8 L of the art. | here |  |
| 79 | **Fungus light**: Light pools round the fungus. | Pools visible, fungus regions within 8 L of the art. | here |  |
| 80 | **Walls lit like the art**: Wall light by region. | Every wall region within 6 L of the art (now -6 to -12). | here |  |
| 81 | **Floor lit like the art**: Floor light. | Floor region within 6 L of the art (now about +9). | here |  |
| 82 | **Heap lit like the art**: Heap light. | Heap region within 5 L of the art. | here |  |
| 83 | **Grade**: Colour grade. | Frame mean colour within delta-E 4 of the art. | here |  |
| 84 | **Contrast and vignette**: Contrast and vignette like the art. | Luminance histogram within 10% of the art (earth mover distance on L). | here |  |
| 85 | **Haze**: Depth haze like the art. | Far-wall contrast within 15% of the art (critic). | here |  |
| 86 | **Contact shadows**: Occlusion at wall bases and under props. | Visible contact shadows (critic). | here |  |
| 87 | **Engine lighting spec**: Baked-light settings, light list and probes, exported. | Spec file complete; lights match the renders. | here |  |

## Play and engine

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 88 | **Golden path**: A bot walks spawn to exit. | Reaches the exit with no stuck point, in at most 20 s at walking speed. | here |  |
| 89 | **Coverage**: Every walkable cell checked. | Every walkable cell reachable or deliberately blocked, with a report. | here |  |
| 90 | **No invisible walls**: Collision against render. | No collision where nothing is drawn; no drawn floor without collision. | here |  |
| 91 | **Headroom**: Clearance along the route. | At least 2.1 m headroom along the whole golden path. | here |  |
| 92 | **The exit reads**: Landmarking. | From the spawn, the exit lies within 30 degrees of the forward view and is lit. | here |  |
| 93 | **Performance**: Room budget. | At the plate camera: at most 500k visible triangles and 200 draw calls. | here |  |
| 94 | **LOD transitions**: No popping. | Flythrough frames show no visible popping (critic). | here |  |
| 95 | **glTF valid**: Validator clean. | 0 errors across every kit file. | here |  |
| 96 | **Naming and pivots**: Engine conventions. | Names, pivots and folders follow one documented convention. | here |  |

## Sign-off

| % | Step | Acceptance | Needs | Status |
|---|---|---|---|---|
| 97 | **Colour match**: Plate camera against the art. | Region-weighted delta-E at most 6 (now about 10). | here |  |
| 98 | **Structure match**: Edges against the art through the overlay. | Edge overlap with the art at least 0.6. | here |  |
| 99 | **Blind panel**: Three fresh critics compare the render with the art. | All three judge it the same scene at AAA quality. | here |  |
| 100 | **AAA sign-off**: Final review set and archive. | A fresh critic signs off the walking views, the GIF and the archive. | here |  |
