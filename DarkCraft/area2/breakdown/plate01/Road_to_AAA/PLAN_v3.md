# Road to AAA, plan v3 (the live plan)

You asked for the road to run on the assets you gave, with every decision mine. All 100 steps are done here. Plan v2 (`PLAN_v2.md`) is the audit version it came from.

**Assets.** The ten Tripo structural pieces (Map_Pieces/tripo_in/, about 95,000-98,000 triangles each, 8K colour), the Tripo floor (Map_Pieces/floor/), the Tripo husk (Map_Pieces/dressing/), the doll you gave for the husks (Map_Pieces/dressing/doll/Doll_v1_3_Stuffed_Only_5.fbx: a 1 m stuffed doll, 43,571 triangles with a 4K colour map, and 16 stuffing meshes inside its body parts), the painting, the plan and the plate dressing already in the level.

## Rules

- Only the assets above. No new generated models and no credits.
- The pieces may be edited, not only turned, scaled and moved: deformed (bent, warped, reshaped), welded, displaced from their own textures, used more than once, and trimmed where a part stands where the plan says nothing stands or is hidden inside other geometry.
- Textures may be recoloured, de-lit and given detail made from the pieces' own maps.
- Props the painting shows and the level lacks (shards, cobwebs, rubble, wax, wires) are modelled here, procedurally, with surfaces sampled from the given textures where they exist.
- The doll may be changed in any way (you said so): torn, cut, bent, limbs pulled off, stuffing pulled out, grimed.
- Passed steps stay passed: each step's evidence includes the regression checks of the steps before it, and a step that breaks an earlier one fails.

## Decisions

- **New 3D pieces.** No new models. The roof, walls, heap and exit tunnel are made from the given pieces: walls back to true proportions with the roof bent down to meet them, the roof warped onto the room outline, the heap reshaped into a mound, the tunnel built from wall pieces. You asked for the road to run on the assets you gave.
- **Wall height.** Walls go back to true proportions (height-to-width stretch at most 1.2) and the roof's rim descends to meet each wall top, the way the painting's ceiling curves into its walls. The plan's room height holds over the floor: at least 6 m once 1.5 m in from the wall line, 8 m at the dome. Stretching the walls was smearing the strata and lifting the bench and lip off their plan heights.
- **Husk size.** Match the painting: the painting is the visual target, so the husks take its husk-to-heap proportion.
- **The husks.** Both husks become the doll you gave, each damaged its own way: torn open with its own stuffing spilling out, limbs bent or missing, grimed. Done at steps 43 (swap and size), 44 (damage, pose and seat) and 61 (material), in road order.
- **Strata in relief.** Yes: a displacement pass made from each wall's own strata. It adds triangles (well within a PS5 budget) and changes silhouettes, as the painting's ledges do.
- **Floor plates in relief.** Real geometry where the plates meet (the soil lines sink, the rims lift) made from the floor's own plate pattern, with chips in the normal map; no shader-only parallax, because geometry reads in any engine and in the walk-through. The walk grid stays within 2 cm.
- **Texture density.** A detail layer made from each piece's own maps (its fine grain, tiled small and blended over its own colour), plus 4K normal maps baked from the full-density sources. This is how current games reach 512 px/m, and nothing comes from outside your assets.
- **Floor colour.** Recolour to the painting's white crazed porcelain with dark soil between the plates: done means looking like the painting.

## The PS5 bar

- **Geometry:** Every piece at its Tripo source's full density (about 97,000 triangles; the kit ships 30,000). Smooth shading with no visible facets at 1 m. No gaps, no stretched pieces, the room on the plan.
- **Texture:** At least 512 px per metre on walls and floor at walking distance (now 68-98 on walls, 118 on the floor). 4K normal maps. Physically plausible colour, roughness and metal values.
- **Light:** Global illumination (baked or real-time), reflection probes, a volumetric shaft with dust, soft shadows from every candle, a filmic grade matched to the painting.
- **Dressing:** Every prop the painting shows, at its size, in its material, resting on what it stands on.
- **Engine:** Collision, three LODs, lightmap UVs, navmesh, a spawn and a working exit. Budgets for a 60 fps PS5-class frame: about 2 million triangles and 400 draw calls in view, textures within 1.5 GB block-compressed.

## What the screenshots show

- **Pinholes.** 3,118 tiny holes through the meshes, in 140 of 144 views. Hard to see in a still; they sparkle in motion. Steps 4, 31.
- **Sky between walls and roof.** Empty background between wall tops and roof in 68 of 108 walking views; 20.6% of wall faces have no roof over them. Steps 35, 37, 36.
- **Black bands at the wall feet.** Not holes: the gap test shows geometry there. The lowest 0.3-0.7 m of the walls gets no direct light and the viewer has almost no bounce light, so it renders near-black next to the bright floor (25.07% of the lower half of W04W). Steps 84, 29.
- **A wall in the open floor.** P01-S puts a flat slab and a pillar in the plan's open floor; seam disagreement 6.7 m. Steps 14, 27.
- **A box, not the plan's room.** From above the room is square with pieces cutting in; the exit is a shallow niche that leads nowhere. Steps 16, 20, 45, 46.
- **Skirts on the floor.** Wall bases lie on the floor as pale, speckled skirts in another texture. Steps 29.
- **Soft clay walls.** Walls at 68-98 px/m (PS5 work is about 512), stretched up to 1.94x, with facets showing at 1 m. Steps 51, 3, 5, 48, 13, 50.
- **Floor unlike the painting.** Flat and beige; the painting's floor is white crazed porcelain with gold and dark soil. Steps 57, 49, 58.
- **Heap and husks.** The heap reads as a low ring; the husks are flat grey and about 2.5 m long. Steps 42, 43, 41, 44, 60, 61.
- **Props look like stand-ins.** Flat yellow fungus, paper-thin shards, grey untextured roots, tiny black candles, a plain wire fence. Steps 71, 74, 76, 77, 78, 64, 63.
- **Light.** West and south walls near black, a white disc for a sky, no candle light, no haze or dust. Steps 85, 87, 89, 84, 91, 80.
- **Not game-ready.** Collision in progress; no LODs, lightmap UVs, navmesh, spawn or exit. Steps 2, 92, 93, 95, 97.

## The 100 steps


### Foundations

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 1 | Sharper textures (passed) | Walls and floor blurred at 1 m. (C04, C10, W13E) | Every structural piece's colour map at 4096 px from its 8K source; floor at 8192 px; dressing up to 4096 px. | Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard). |
| 2 | Collision (in progress) | No collision meshes: a game cannot stand on the render meshes. (W13E, W19E, W14E) | A simplified collision mesh per piece (at most 2,500 triangles), welded at texture seams, weighted to keep walking surfaces. | 95% of render-surface samples within 0.10 m of the collision on every piece. A walk grid from collision matches the render walk grid within 5 cm on 98% of the walkable cells a player can reach from the spawn (the scorecard's reachability rule; grid cells outside the room's walls are reported but not counted). |

### Working base

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 3 | Full-density pieces | The kit ships 30,000 triangles a piece from sources of about 97,000; curves look polygonal. Every later geometry step needs the full-density meshes. (C12, C18, C19, P_C3) | Export every piece at its source's full density as LOD0. | LOD0 triangles at least 95% of the source's on every piece. Plate view otherwise unchanged (delta-E at most 1). |
| 4 | No pinholes | 3,118 pinholes through the meshes show the empty background as specks, in 140 of 144 views. In motion they sparkle. (M_W04W, M_W09S, M_C11, M_W13E) | Weld each piece at export: merge vertices that should coincide and close hairline cracks in the full-density meshes. Shapes do not change. | Gap test: 0 pinholes (empty-background blobs under 30 px) in all 144 views (now 3,118 in 140). |
| 5 | Smooth shading | Facets and dark triangle slivers show on walls at 1 m. (C12, C18, C19, P_C3) | Smooth vertex normals across texture seams; hard edges only on real creases. | Interior edges with a normal break above 40°: at most 2% per piece. No facets in close-ups C12, C18, C19 (critic). |

### Walls true and on the plan

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 6 | P01-N at true proportions | P01-N is stretched 1.94x taller than its model to reach the roof; its strata look smeared. (C02, C03, W25N) | Rescale P01-N from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-N: height-to-width stretch at most 1.2 (now 1.94). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-N and overall. Its strata no longer smeared in its close-ups (critic). |
| 7 | P01-S at true proportions | P01-S is stretched 1.8x taller than its model to reach the roof; its strata look smeared. (W12S, W16S, W17S) | Rescale P01-S from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-S: height-to-width stretch at most 1.2 (now 1.8). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-S and overall. Its strata no longer smeared in its close-ups (critic). |
| 8 | P01-W at true proportions | P01-W is stretched 1.68x taller than its model to reach the roof; its strata look smeared. A slot opens at 4.5-5 m. (C19, C20) | Rescale P01-W from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-W: height-to-width stretch at most 1.2 (now 1.68). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-W and overall. Its strata no longer smeared in its close-ups (critic). |
| 9 | P01-NE at true proportions | P01-NE is stretched 1.56x taller than its model to reach the roof; its strata look smeared. The stretch also lifts the bench to 0.85 m. (C04, C05, W27N) | Rescale P01-NE from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-NE: height-to-width stretch at most 1.2 (now 1.56). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-NE and overall. Its strata no longer smeared in its close-ups (critic). |
| 10 | P01-NW at true proportions | P01-NW is stretched 1.5x taller than its model to reach the roof; its strata look smeared. (C01, C21) | Rescale P01-NW from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-NW: height-to-width stretch at most 1.2 (now 1.5). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-NW and overall. Its strata no longer smeared in its close-ups (critic). |
| 11 | P01-E at true proportions | P01-E is stretched 1.44x taller than its model to reach the roof; its strata look smeared. The stretch also lifts the R01 lip to 0.55 m. (C08, W11E) | Rescale P01-E from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-E: height-to-width stretch at most 1.2 (now 1.44). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-E and overall. Its strata no longer smeared in its close-ups (critic). |
| 12 | P01-SW at true proportions | P01-SW is stretched 1.37x taller than its model to reach the roof; its strata look smeared. (C16, C17) | Rescale P01-SW from its full-density source with its height-to-width stretch at most 1.2, and bend the roof's rim down over it so its wall top still meets the roof. | P01-SW: height-to-width stretch at most 1.2 (now 1.37). Wall faces with no roof over them, upward leak rays and sky pixels in the walking views no worse than before this step, over P01-SW and overall. Its strata no longer smeared in its close-ups (critic). |
| 13 | Walls unstretched | Walls were stretched 1.04-1.94 times taller than their models; strata looked smeared. (C03, C13, W02S) | Check the seven rescaled pieces together and fix what only shows when they meet. | Every wall piece's height-to-width stretch at most 1.2 (scorecard). Wall faces with no roof over them and sky pixels in the walking views no worse than at the start of the road. Side by side with the painting, the strata read as layers, not smears, in eight walking views (critic). |
| 14 | Clear the open floor | A smooth, flat slab and a pillar from P01-S stand in the plan's open floor, south of the heap. (W12S, W12W, W16S, W17S, W08W, V_top_open, V_plate) | Re-fit P01-S (turn, move, scale, bend); where its east side wall still stands in the plan's open floor, fold it into the south wall line or trim it there. | No wall geometry inside the plan's open floor. P01-S keeps its alcove. |
| 15 | South alcove on the plan | The blind alcove is not at the plan's size and place. (C08, W12S) | Fit P01-S's alcove to the plan: 3.4 m wide, 2.6 m high, 1.6 m deep, at its plan place. | Alcove width, height and depth each within 0.3 m of the plan; its opening centre within 0.3 m of the plan's. |
| 16 | Exit arch on the plan | The R01 arch sits about 1 m south of the plan. (C08, W10E, W11E) | Move or bend P01-E so its arch sits on the plan's R01. | Arch centre within 0.3 m of the plan. Seams E\|NE and SE\|E no worse by more than 0.2 m. Passage still walkable. |
| 17 | Exit arch at plan size | The R01 arch reads as a small niche. (C08, W11E, W16E) | Bring the arch opening to the plan's 3.7 m wide by 3.4 m high, reshaping P01-E where scaling alone can't. | Arch opening 3.7 +/- 0.3 m wide and 3.4 +/- 0.3 m high, measured on the mesh. |
| 18 | Bench at plan height | The north-east bench top is 0.85 m; the plan says 0.5 m. (W21N, W22N, W23N, W27N) | Bring the NE bench top to the plan's +0.5 m by placing and reshaping P01-NE. | Bench top 0.5 ± 0.1 m along its run. |
| 19 | Exit lip at plan height | The R01 lip is 0.55 m; the plan says 0.3 m. (C08, W14E) | Bring the R01 lip to the plan's +0.3 m by placing and reshaping P01-E. | Lip 0.3 ± 0.05 m; passage still walkable. |
| 20 | Room outline on the plan | From above the room is a box with pieces cutting in; the plan is rounded. (V_top_open, V_air_SE_open, V_air_NE_open) | Fit and bend the wall pieces so their inner faces follow the plan's rounded outline. | Inner wall faces within 0.5 m of the plan outline on at least 80% of the perimeter (baseline measured at the start). |
| 21 | W\|NW seam | Pieces don't meet: 1.7 m disagreement. (W20W, C19) | Bend the meeting ends of P01-W and P01-NW until they meet. | Seam at most 0.5 m (now 1.7). |
| 22 | NW\|N seam | Disagreement 1.6 m. (C01, C21) | Bend the meeting ends of P01-NW and P01-N until they meet. | Seam at most 0.5 m (now 1.6). |
| 23 | E\|NE seam | Disagreement 2.2 m. (C06, C07) | Bend the meeting ends of P01-E and P01-NE until they meet. | Seam at most 0.5 m (now 2.2). |
| 24 | SE\|E seam | Disagreement 1.8 m. (C09, C10) | Bend the meeting ends of P01-SE and P01-E until they meet. | Seam at most 0.5 m (now 1.8). |
| 25 | SW\|W seam | Disagreement 1.4 m. (C17, C18) | Bend the meeting ends of P01-SW and P01-W until they meet. | Seam at most 0.5 m (now 1.4). |
| 26 | SW\|S seam | Disagreement 1.3 m. (C14, C15) | Bend the meeting ends of P01-SW and P01-S until they meet. | Seam at most 0.5 m (now 1.3). |
| 27 | S\|SE seam | P01-S and P01-SE disagree by 6.7 m along their seam. (V_top_open, W16S) | Bend the meeting ends of P01-S and P01-SE until they meet. | Seam at most 0.5 m (now 6.7). |
| 28 | Seam faces | Wall faces step at the joints. (C04, C11) | Blend the joints in shape: no ledges or steps where two pieces meet. | No step in a wall face larger than 0.3 m at any seam, in eight walking views (critic). |
| 29 | Wall feet into the floor | The base of each wall piece lies on the floor as a pale, speckled skirt in another texture. (W13N, W14N, W15N, W14S, W15S, W21W, W25W, W26W) | Sink each wall piece's skirt under the floor, by placement or by bending the base, keeping its top on the roof. | Wall-piece faces facing up between 1 and 30 cm above the floor, inside the room: at most 0.5 m² in all (baseline measured at the start). Wall-top gap to the roof no worse. |
| 30 | No light leaks at walking height | The west wall has a slot at 4.5-5 m; rays leave the room at walking height. (W20W, W21W, W19W) | Close the west slot and any opening that lets light out at walking height. | 0 level leak rays (now 225). |
| 31 | No see-through joints | Slivers of empty background where two pieces meet, in 16 of 21 wall close-ups. (M_C10, M_C04, C04, C10) | Overlap or bend the pieces at each joint until no background shows through. | Gap test: 0 gaps of 30 px or more in the 21 wall close-ups (now in 16). |

### Roof

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 32 | Roof rim on the wall line | The roof is a flat slab with a ring; 20.6% of wall faces have no roof over them. (V_air_SW, V_air_NE, W16S) | Warp the roof in plan so its rim follows the room outline and covers every wall top. | Wall faces with no roof over them at most 5% (now 20.6%), measured by the roof-seal map. |
| 33 | Roof whole | The roof model has holes besides the sky hole. (U1, U6) | Close every hole in the roof except the sky hole, from the roof's own surface. | One through-hole (the sky hole); no other hole wider than 0.3 m; colour maps at least 4K. |
| 34 | Ceiling at plan height | The ceiling's height over the floor drifts from the plan. (U2, U4) | Shape the roof's underside to the plan's dome: 6 m once in from the walls, 8 m at the dome. | Ceiling at least 6 m over 95% of the floor more than 1.5 m from the wall line, 8 +/- 0.5 m under the dome; at least 2.1 m over every walkable cell. |
| 35 | Wall tops meet the roof | Empty background shows between wall tops and the roof in 68 of 108 walking views (45 of them over 500 pixels); 20.6% of wall faces have no roof over them. (M_W16S, M_W21S, W16S, W17S, W22S, W26S, W19W) | Bend the roof's rim and the wall tops until they meet everywhere. | 0 empty-background gaps in the upper half of the 108 walking views (now 68). Median wall-top gap at most 0.1 m. Plate-camera void at most 0.1%. |
| 36 | Roof sealed | Light leaks upward through the roof. (U3, U5) | Close the roof against the walls. | Upward leak rays at most 30 of about 33,700 (now 396), none over a wall top. |
| 37 | Ceiling closed at the edges | Black gaps at the edge of the ceiling. (M_U5, M_U3, U3, U5) | Close the ceiling against the walls round the whole room. | 0 empty-background gaps in the six ceiling views outside the sky hole (now 4.63% of U3 and 12.27% of U5). |
| 38 | Sky hole like the painting | The hole is round and centred; the painting's is ragged and placed high. (V_plate_art, U1) | Warp the roof so its opening takes the painting's ragged shape and place. | From the plate camera, the opening's centroid within 3% of frame width of the painting's, area within 25%. |
| 39 | Ceiling hollows | No hollows or lobes overhead. (V_plate, U2, U4) | Deepen the roof's underside into hollows and lobes with displacement made from its own surface. | At least 6 underside hollows deeper than 0.5 m. Side by side from the plate camera, the ceiling's hollows and lobes read like the painting's (critic). |
| 40 | Roots on the new rim | Roots hang from the old rim. (P_R1, U1) | Re-hang every root strand on the new rim. | Every strand's top within 5 cm of the rim; no strand passes through the roof. |

### Heap and exit

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 41 | Heap reshaped into a mound | The heap reads as a ring round a dais; the painting's is a mound of porcelain shards. (V_plate, W13E, W22S) | Reshape P01-C into a terraced mound of its own shards. | Reads like the painting's heap, not a ring round a dais (critic against the painting). |
| 42 | Heap at plan size | The heap top is 0.8 m; the plan says terraces to 1.2 m. (W10N, W11N) | Scale and shape the heap to its plan footprint and height. | Footprint 4.4 +/- 0.3 m; top 1.2 +/- 0.1 m; husks still resting on it. |
| 43 | Husk size | The husks are about 2.5 m long and dominate the heap. (P_doll_husk_H1, P_doll_husk_H2, W10N, W15E) | Replace both Tripo husks with the doll you gave (dressing/doll/Doll_v1_3_Stuffed_Only_5.fbx) and set its scale from the painting's husk-to-heap ratio. | Both husks are the given doll. Husk length to heap width within 15% of the painting's ratio. |
| 44 | Husks on the heap | Husks lie on the old heap. (P_doll_husk_H1, P_doll_husk_H2) | Damage, pose and seat the two dolls: each torn open its own way with its stuffing spilling out, limbs bent or missing, lying along the heap's slope. | Bearing contact at most 2 cm; poses follow the slope; the two dolls are damaged differently and the stuffing reads as stuffing (critic). |
| 45 | Exit tunnel built | R01 is a shallow niche that leads nowhere; the painting shows a dark tunnel. (C08, W10E, W16E, V_plate_art) | Build the first 4 m of the R01 passage behind the arch from the given wall pieces, bent along the passage, roofed with the roof's own surface. | Side by side with the painting's right-hand tunnel, it reads as a dark, rough tunnel (critic). |
| 46 | Exit tunnel closed and walkable | The passage has no ceiling or walls beyond the arch. (C08) | Close the tunnel and put the exit volume inside it. | A walkable passage at least 4 m deep behind the arch, 2.1 m headroom, no leak rays, exit volume inside. |
| 47 | Arrival sightline | From the heap the exit is hard to see. (W14E, W15E, W16E) | Clear the line from the heap top to the R01 opening. | From the heap top, at least 90% of the R01 opening is visible (sight-line test). |

### PS5 geometry

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 48 | Strata in relief | The strata are painted on smooth walls; the painting's are ledges. (C03, C10, W02S) | A displacement pass on each wall made from its own strata. | Walls read as layered ledges at 2 m (critic against the painting); at least 5 cm of relief on 30% of the wall area. |
| 49 | Floor plates in relief | The floor is flat; the painting's plates have thickness and chipped edges. (W14S, W19N, P_F1) | Floor geometry from its own plate pattern: soil lines sunk, rims lifted; chips in the normal map. | Plates show at least 1 cm of relief at their edges in walking views (critic); walk grid unchanged within 2 cm. |
| 50 | Clean silhouettes | Edges of the bench, the arch and the wall tops show straight polygon runs. (C04, C08, W27N) | Silhouette edges refined where the full-density mesh still shows corners. | No polygon corners on curved silhouettes in the 21 close-ups and 8 walking views (critic). |

### PS5 surfaces

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 51 | Texture density for PS5 | Walls 68-98 px/m, floor 118, roof 49: soft clay up close. PS5-class work is about 512. (C01, C10, C16, W14N) | A detail layer made from each piece's own maps, tiled small and blended over its own colour; 4K normal maps baked from the full-density sources. | Effective texel density at least 512 px/m on walls and floor at walking distance; fine-detail energy in close-ups at least 2x today (screen_detail measure). |
| 52 | One rock palette | Wall pieces differ in colour from each other. (W09N, W14N) | Colour-match the pieces to one palette taken from the painting's walls. | Each wall piece's median albedo within delta-E 5 of the target. |
| 53 | De-lit colour | Baked-in highlights and shadows in the colour maps. (C07, C12) | Remove baked light from the colour maps. | Albedo brightness versus each mesh's own occlusion: correlation at most 0.2. |
| 54 | Seam colour | Colour jumps at joints. (C11) | Blend colour across joints. | Mean delta-E across each seam at most 3. |
| 55 | Strata read | Strata read faintly. (C05, C10) | Strata colour and relief tuned to the painting. | Side by side with the painting, the walls read as layered strata (critic). |
| 56 | Gold seams | Gold seams are flat painted lines. (C04, C06, C07) | Gold texels made metal with low roughness and a faint glow. | Gold texels metallic at least 0.9, roughness at most 0.35, glow visible in dark areas. |
| 57 | Floor like porcelain | The floor is beige and even; the painting's is white crazed porcelain with dark soil between plates. (V_plate, V_plate_art, W19N) | Floor colour and soil between plates to the painting. | Floor region within delta-E 6 of the painting (now 13.3). |
| 58 | Crazed rims | No crackle on the plate rims. (W19N, W14S) | Crackle in the floor's colour and normal maps. | Crackle visible at walking distance (critic against the painting). |
| 59 | Ceiling material | The ceiling is smooth and plain. (U2, U6) | Ceiling material to the painting. | Reads like the painting's ceiling (critic). |
| 60 | Heap porcelain | The heap reads as grey rubble. (W10N, W22S) | Glazed porcelain shards: white, glossy, chipped. | Reads like the painting's shards (critic). |
| 61 | Husk material | The husks are flat grey. (P_doll_husk_H1, P_doll_husk_H2) | The doll's own colour map aged toward the painting's husks: grey-brown, grimy and fibrous, the stuffing soiled where it spills. | Reads like the painting's dolls at walking distance (critic). |
| 62 | Brass | Brass reads as flat colour. (P_W1) | Brass material on the loom pins and candle holders. | Metallic at least 0.9 on brass; reads as brass in the walking views. |
| 63 | Candle wax | Candles are small and dark. (P_C1, P_C2) | White wax that lets light through at the edges; emissive flames. | Wax lets light through at the edges, flames emissive (critic). |
| 64 | Fungus material | Fungus are flat yellow cut-outs. (P_F1, P_F2) | Glowing orange shelf fungus from the painting. | Colour within delta-E 8 of the painting's fungus; glow visible. |
| 65 | Normal maps consistent | Some faces light from the wrong side. (C12, C18) | Fix normal map handedness and seams. | No lighting inversion on any piece under a moving light. |
| 66 | Roughness and metal sane | Some surfaces shine like plastic. (C07) | Clamp material values to physical ranges. | Metallic at most 0.05 on clay, rock and porcelain; roughness within measured ranges. |
| 67 | Grime and wear | Surfaces are clean and even: no soot, damp or dust. (W22N, W26E) | Decals and a dust layer where the painting has them. | Soot above candles, damp at wall feet, dust on ledges, present where the painting has them (critic). |
| 68 | Texture memory | No budget recorded. | Block-compressed textures with mips, recorded per piece. | Total at most 1.5 GB block-compressed with mips, recorded per piece. |
| 69 | Materials engine-ready | Material list unchecked. | One material list: no duplicates, every texture used. | Material list complete, no duplicates, every texture used. |

### Dressing

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 70 | Shards round the heap | Few shards round the heap. (V_plate, W13E) | Scatter porcelain shards from the painting. | Density within 25% of the painting's in the plate view. |
| 71 | Shards at wall bases | Shards at the walls look like paper scraps. (P_C1, P_C2) | Thick porcelain shards with chipped edges. | Present where the painting has them; at least 5 mm thick (critic). |
| 72 | Cobwebs | No cobwebs. (V_plate_art) | Cobwebs at the painting's places. | At least 4 visible in the plate view, at the painting's places. |
| 73 | Rubble and dust | Wall feet meet the floor in a clean line. (W09W, W24E) | Rubble and dust along the wall feet. | Wall bases no longer meet the floor in a clean line (critic). |
| 74 | Candles as in the painting | Candles are tiny and black. (P_C1, P_C2, W22N) | White candles on bone-hand holders at the painting's places. | Every candle the painting shows, within 0.5 m of its traced place, at its size. |
| 75 | Wax drips | No drips. (P_C1) | Drips under every candle. | Present under every candle (critic). |
| 76 | Fungus clusters | Flat yellow shapes on floor and wall. (P_F1, P_F2) | Shelf fungus clusters in 3D. | Cluster sizes within 20% of the painting-derived sizes. |
| 77 | Wire loom | A plain fence of straight lines on two posts. (P_W1, W27E, W22E) | Loom of fine wires on brass pins, on the ledge where the painting has it. | Strand count and layout match the painting (critic). |
| 78 | Roots | Roots render as flat grey strips. (P_R1, V_plate) | Textured roots with tendrils, hanging from the rim. | Strand count and lengths within 25% of the painting's; textured in the walking views. |
| 79 | Alcove contents | The alcove is empty. (C08) | Alcove items from the painting. | Matches the painting (critic). |
| 80 | Dust in the shaft | The shaft is empty. (V_plate, W05N) | Dust motes drifting in the light. | Visible in the shaft in the plate view (critic). |
| 81 | Prop sizes and contacts | Some props float or sink. (P_C1, P_F1) | Sizes from the painting; every prop seated. | Every prop within 10% of its painting-derived size; none floating more than 1 cm or sunk more than 3 cm. |
| 82 | Dressing budget | No budget recorded. | Merge and instance the dressing. | Dressing at most 150k triangles and 60 draw calls. |
| 83 | Dressing like the painting | The room looks bare next to the painting. (V_plate, V_plate_art) | Final dressing pass against the painting. | Side by side, the dressing reads like the painting (critic); nothing blocks the walking route. |

### Light

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 84 | Global illumination and probes | No bounce light: the lowest 0.3-0.7 m of the walls renders near-black beside the bright floor (not holes: the gap test shows geometry there), and gold and porcelain reflect nothing. (W04W, W01E, W09S, W04S, W03S) | Baked GI (lightmaps), light probes for props, reflection probes for gold and porcelain. | Near-black pixels in the lower half of the walking views at most 0.5% (now 2.17% on average, 25.07% in W04W). Lightmaps on every static piece; at least 4 reflection probes; gold reflects the shaft (critic). |
| 85 | Candle light | Candles cast no visible light. (P_C1, W22N) | Point lights with soft shadows at each candle. | Wall brightness near each candle within 6 L of the painting. |
| 86 | Shaft | The shaft is close but soft-edged. (V_plate, W01N) | Shaft angle and strength to the painting; volumetric. | Beam region within 6 L of the painting; angle within 5°. |
| 87 | Sky in the opening | The sky hole is a blown-out white disc. (U1, U6) | A sky image with the roots in silhouette, with bloom. | Sky opening region within 8 L of the painting; not clipped white (critic). |
| 88 | Fungus light | No glow from the fungus. (P_F1, P_F2) | Small glow lights at each cluster. | Pools visible; fungus regions within 8 L of the painting. |
| 89 | Dark walls lifted | The west and south walls are near black. (C13, C16, C17, C19, C21) | Bounce light and fill so walls read as in the painting. | Every wall region within 6 L of the painting (now -6 to -19). |
| 90 | Floor and heap lit | Floor too bright, heap too dark. (V_plate) | Balance floor and heap light. | Floor within 6 L, heap within 5 L of the painting. |
| 91 | Grade, haze and contact shadows | Flat contrast, no haze. (V_plate) | Filmic grade, haze and contact shadows matched to the painting. | Frame mean colour within delta-E 4; luminance histogram within 10% (earth mover distance on L); visible contact shadows (critic). |

### Engine

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 92 | Collision for the final pieces | Collision made in step 2 is for today's pieces. | Re-run the step 2 tool on the locked geometry. | Same acceptance as step 2, on the final pieces. |
| 93 | LODs and lightmap UVs | No LODs, no lightmap UVs. | Three LODs per piece with baked normal maps; UV2 for lightmaps. | LOD1 deviation at most 2 cm, LOD2 at most 8 cm; UV2 on every piece, 0% overlap, at least 55% of the square used. |
| 94 | LOD transitions | Not tested. | Set switch distances so LOD changes can't be seen. | Fly-through frames show no visible popping (critic); switch distances recorded. |
| 95 | Navmesh, spawn and exit | No navmesh, spawn or exit volume. | Navmesh from the walk grid; spawn in the south alcove; exit volume in the tunnel. | A path joins spawn to exit in at most 25 m; navmesh area within 5% of the reachable walk-grid area; spawn has 2.1 m headroom. |
| 96 | No invisible walls | Not tested. | Compare collision with what is drawn; walk the golden path for headroom. | No collision where nothing is drawn; no drawn walking surface without collision; at least 2.1 m headroom over every walkable cell (now 0.8 m² under 2.1 m, lowest 1.48 m under a roof lobe at x 13.9, y 6.4). |
| 97 | Golden path and performance | Not tested. | Walk the route; measure the frame. | Spawn to exit with no stuck point in at most 20 s; at most 2 million triangles and 400 draw calls in view; glTF valid with 0 errors. |

### Sign-off

| % | Step | Problem (shots) | Work | Acceptance |
|---|---|---|---|---|
| 98 | Colour and structure match | Region-weighted delta-E 11.3 against the painting. (V_plate, V_plate_art) | Final match pass. | Region-weighted delta-E at most 6; edge overlap with the painting at least 0.6. |
| 99 | Blind panel | Not judged. | Three fresh judges compare the painting, the plate view and the walking views. | All three judge it the same scene at PS5 quality. |
| 100 | PS5 sign-off | Not judged. | A fresh critic checks the whole level against the bar at the top of this plan. | A fresh critic signs off the walking views, a fly-through and the archive against every line of the PS5 bar. |
