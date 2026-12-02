# Road to AAA, plan v2 (PS5 bar), for review

Rewritten after the visual audit (155 screenshots in `audit/shots/`). One step is one percent. Nothing in the live road changes until you approve.

## The PS5 bar

- **Geometry:** Every piece at its Tripo source's full density (about 97,000 triangles; the kit ships 30,000). Smooth shading with no visible facets at 1 m. No gaps, no stretched pieces, the room on the plan.
- **Texture:** At least 512 px per metre on walls and floor at walking distance (now 68-98 on walls, 118 on the floor). 4K normal maps. Physically plausible colour, roughness and metal values.
- **Light:** Global illumination (baked or real-time), reflection probes, a volumetric shaft with dust, soft shadows from every candle, a filmic grade matched to the painting.
- **Dressing:** Every prop the painting shows, at its size, in its material, resting on what it stands on.
- **Engine:** Collision, three LODs, lightmap UVs, navmesh, a spawn and a working exit. Budgets for a 60 fps PS5-class frame: about 2 million triangles and 400 draw calls in view, textures within 1.5 GB block-compressed.

## What the screenshots show

- **Pinholes.** 3,118 tiny holes through the meshes, in 140 of 144 views. Hard to see in a still; they sparkle in motion. Fixed by steps 3, 8.
- **Sky between walls and roof.** Empty background between wall tops and roof in 68 of 108 walking views; 20.6% of wall faces have no roof over them. Fixed by steps 5, 6, 19, 20.
- **Black bands at the wall feet.** Not holes: the gap test shows geometry there. The lowest 0.3-0.7 m of the walls gets no direct light and the viewer has almost no bounce light, so it renders near-black next to the bright floor (25.07% of the lower half of W04W). Fixed by steps 84, 4.
- **A wall in the open floor.** P01-S puts a flat slab and a pillar in the plan's open floor; seam disagreement 6.7 m. Fixed by steps 9, 24, 25.
- **A box, not the plan's room.** From above the room is square with pieces cutting in; the exit is a shallow niche that leads nowhere. Fixed by steps 10, 14, 26, 27.
- **Skirts on the floor.** Wall bases lie on the floor as pale, speckled skirts in another texture. Fixed by steps 4.
- **Soft clay walls.** Walls at 68-98 px/m (PS5 work is about 512), stretched up to 1.94x, with facets showing at 1 m. Fixed by steps 51, 46, 47, 48, 35, 50.
- **Floor unlike the painting.** Flat and beige; the painting's floor is white crazed porcelain with gold and dark soil. Fixed by steps 57, 49, 58.
- **Heap and husks.** The heap reads as a low ring; the husks are flat grey and about 2.5 m long. Fixed by steps 13, 16, 43, 44, 45, 60, 61.
- **Props look like stand-ins.** Flat yellow fungus, paper-thin shards, grey untextured roots, tiny black candles, a plain wire fence. Fixed by steps 71, 74, 76, 77, 78, 64, 63.
- **Light.** West and south walls near black, a white disc for a sky, no candle light, no haze or dust. Fixed by steps 85, 87, 89, 84, 91, 80.
- **Not game-ready.** Collision in progress; no LODs, lightmap UVs, navmesh, spawn or exit. Fixed by steps 2, 92, 93, 95, 97.

## The 100 steps (67 here, 28 need a new model, 5 need your call)


### Foundations

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 1 | Sharper textures (passed) | Walls and floor blurred at 1 m. (C04, C10, W13E) | Every structural piece's base colour is 4096 px and texel density at least doubles (scorecard). | here |
| 2 | Collision (in progress) | No collision meshes: a game cannot stand on the render meshes. (W13E, W19E, W14E) | 95% of render-surface samples within 0.10 m of the collision on every piece. A walk grid from collision matches the render walk grid within 5 cm on 98% of walkable cells. | here |

### Close the gaps

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 3 | No pinholes | 3,118 pinholes through the meshes show the empty background as specks, in 140 of 144 views. In motion they sparkle. (M_W04W, M_W09S, M_C11, M_W13E) | Gap test: 0 pinholes (empty-background blobs under 30 px) in all 144 views (now 3,118 in 140). | here |
| 4 | Wall feet into the floor | The base of each wall piece lies on the floor as a pale, speckled skirt in another texture. (W13N, W14N, W15N, W14S, W15S, W21W, W25W, W26W) | Wall-piece faces facing up between 1 and 30 cm above the floor, inside the room: at most 0.5 m² in all (baseline measured at the start). Wall-top gap to the roof no worse. | here |
| 5 | Wall tops meet the roof | Empty background shows between wall tops and the roof in 68 of 108 walking views (45 of them over 500 pixels); 20.6% of wall faces have no roof over them. (M_W16S, M_W21S, W16S, W17S, W22S, W26S, W19W) | Walking views with an empty-background gap in the upper half: at most 20 (now 68). Wall faces without roof at most 10%. The full fix is the new roof (steps 17-20). | here |
| 6 | Ceiling closed at the edges | Black gaps at the edge of the ceiling. (M_U5, M_U3, U3, U5) | 0 empty-background gaps in the six ceiling views outside the sky hole (now 4.63% of U3 and 12.27% of U5). | here |
| 7 | No light leaks at walking height | The west wall has a slot at 4.5-5 m; rays leave the room at walking height. (W20W, W21W, W19W) | 0 level leak rays (now 225). | here |
| 8 | No see-through joints | Slivers of empty background where two pieces meet, in 16 of 21 wall close-ups. (M_C10, M_C04, C04, C10) | Gap test: 0 gaps of 30 px or more in the 21 wall close-ups (now in 16). | here |

### On the plan

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 9 | Clear the open floor | A smooth, flat slab and a pillar from P01-S stand in the plan's open floor, south of the heap. (W12S, W12W, W16S, W17S, W08W, V_top_open, V_plate) | No wall geometry inside the plan's open floor. S\|SE seam at most 2.0 m (now 6.7). If no fit does it, the new south wall (steps 24-25) does. | here |
| 10 | Exit arch on the plan | The R01 arch sits about 1 m south of the plan. (C08, W10E, W11E) | Arch centre within 0.3 m of the plan. Seams E\|NE and SE\|E no worse by more than 0.2 m. Passage still walkable. | here |
| 11 | Bench at plan height | The north-east bench top is 0.85 m; the plan says 0.5 m. (W21N, W22N, W23N, W27N) | Bench top 0.5 ± 0.1 m along its run. | here |
| 12 | Exit lip at plan height | The R01 lip is 0.55 m; the plan says 0.3 m. (C08, W14E) | Lip 0.3 ± 0.05 m; passage still walkable. | here |
| 13 | Heap at plan height | The heap top is 0.8 m; the plan says 1.2 m, and it reads as a low ring. (W10N, W11N, W15E, V_plate) | Heap top 1.2 ± 0.1 m; husks still resting on it. | here |
| 14 | Room outline on the plan | From above the room is a box with pieces cutting in; the plan is rounded. (V_top_open, V_air_SE_open, V_air_NE_open) | Inner wall faces within 0.5 m of the plan outline on at least 80% of the perimeter (baseline measured at the start). | here |
| 15 | Arrival sightline | From the heap the exit is hard to see. (W14E, W15E, W16E) | From the heap top, at least 90% of the R01 opening is visible (sight-line test). | here |
| 16 | Husk size | The husks are about 2.5 m long and dominate the heap. (P_doll_husk_H1, P_doll_husk_H2, W10N, W15E) | Husk length to heap width within 15% of the painting's ratio. | your call |

### New pieces

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 17 | Roof v2 concept | The roof is a flat slab with a ring; the painting's ceiling is porous with deep hollows. (V_plate, V_plate_art, U2, U4, U6) | Judged against the painting's ceiling and the brief (critic). | new model |
| 18 | Roof v2 model | As above. (U1, U6) | One through-hole (the sky hole), no other hole wider than 0.3 m, at least 6 underside hollows deeper than 0.5 m, colour maps at least 4K. | new model |
| 19 | Roof v2 seated | Wall tops and roof don't meet everywhere. (W16S, W21S, W26S) | Wall faces with no roof over them at most 5% (now 20.6%). Median wall-top gap at most 0.1 m. Plate-camera void at most 0.1%. 0 empty-background pixels in the upper half of the walking views. | new model |
| 20 | Roof sealed | Light leaks upward through the roof. (U3, U5) | Upward leak rays at most 30 of about 33,700 (now 396), none over a wall top. | new model |
| 21 | Sky hole like the painting | The hole is round and centred; the painting's is ragged and placed high. (V_plate_art, U1) | From the plate camera, the opening's centroid within 3% of frame width of the painting's, area within 25%. | new model |
| 22 | Ceiling hollows | No hollows or lobes overhead. (V_plate, U2, U4) | Side by side from the plate camera, the ceiling's hollows and lobes read like the painting's (critic). | new model |
| 23 | Roots on the new rim | Roots hang from the old rim. (P_R1, U1) | Every strand's top within 5 cm of the rim; no strand passes through the roof. | here |
| 24 | South wall v2 concept | P01-S cannot line the south wall and leave the open floor clear (only if step 9 fails). (W12S, W16S, W17S) | Open floor along its east edge, alcove 3.4 x 2.6 x 1.6 m. Judged against the map piece (critic). | new model |
| 25 | South wall v2 fitted | As above. (V_top_open) | S\|SE seam at most 1.0 m (now 6.7). No wall standing in the plan's open floor. | new model |
| 26 | Exit tunnel concept | R01 is a shallow niche that leads nowhere; the painting shows a dark tunnel. (C08, W10E, W16E, V_plate_art) | Judged against the painting's tunnel (critic). | new model |
| 27 | Exit tunnel fitted | As above. (C08) | A walkable passage at least 4 m deep behind the arch, 2.1 m headroom, no leak rays, exit volume inside. | new model |
| 28 | W\|NW seam | Pieces don't meet: 1.7 m disagreement. (W20W, C19) | Seam at most 0.5 m (now 1.7). Zero level leak rays. | new model |
| 29 | NW\|N seam | Disagreement 1.6 m. (C01, C21) | Seam at most 0.5 m (now 1.6). | new model |
| 30 | E\|NE seam | Disagreement 2.2 m. (C06, C07) | Seam at most 0.5 m (now 2.2). | new model |
| 31 | SE\|E seam | Disagreement 1.8 m. (C09, C10) | Seam at most 0.5 m (now 1.8). | new model |
| 32 | SW\|W seam | Disagreement 1.4 m. (C17, C18) | Seam at most 0.5 m (now 1.4). | new model |
| 33 | SW\|S seam | Disagreement 1.3 m. (C14, C15) | Seam at most 0.5 m (now 1.3). | new model |
| 34 | Seam faces | Wall faces step at the joints. (C04, C11) | No step in a wall face larger than 0.3 m at any seam, in eight walking views (critic). | new model |
| 35 | Walls unstretched | Walls are stretched 1.04-1.94 times taller than their models to reach the roof; strata look smeared. (C03, C13, W02S) | Every wall piece's height-to-width scale at most 1.2, wall tops still meeting the roof. | new model |
| 36 | P01-N v2 | Stretched 1.94x. (C02, C03, W25N) | Scale ratio at most 1.2; seams with neighbours at most 0.5 m. | new model |
| 37 | P01-NE v2 | Stretched 1.56x; bench too high. (C04, C05, W27N) | Scale ratio at most 1.2; seams at most 0.5 m; bench at plan height. | new model |
| 38 | P01-NW v2 | Stretched 1.5x. (C01, C21) | Scale ratio at most 1.2; seams at most 0.5 m. | new model |
| 39 | P01-W v2 | Stretched 1.68x; slot at 4.5-5 m. (C19, C20) | Scale ratio at most 1.2; seams at most 0.5 m; zero level leaks. | new model |
| 40 | P01-E v2 | Stretched 1.44x; arch niche too small. (C08, W11E) | Scale ratio at most 1.2; arch on the plan; lip at plan height. | new model |
| 41 | P01-SW v2 | Stretched 1.37x. (C16, C17) | Scale ratio at most 1.2; seams at most 0.5 m. | new model |
| 42 | P01-SE v2 | Corner seams open. (C10, C11) | Scale ratio at most 1.2; seams at most 0.5 m. | new model |
| 43 | Heap v2 concept | The heap reads as a ring round a dais; the painting's is a mound of porcelain shards. (V_plate, W13E, W22S) | Reads like the painting's heap, not a ring round a dais (critic against the painting). | new model |
| 44 | Heap v2 fitted | As above. (W10N, W11N) | Footprint 4.4 ± 0.3 m, top 1.2 ± 0.1 m. | new model |
| 45 | Husks on the new heap | Husks lie on the old heap. (P_doll_husk_H1, P_doll_husk_H2) | Bearing contact at most 2 cm; poses follow the slope (critic). | here |

### PS5 geometry

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 46 | Full-density pieces | The kit ships 30,000 triangles a piece from sources of about 97,000; curves look polygonal. (C12, C18, C19, P_C3) | LOD0 triangles at least 95% of the source's on every piece. Plate view otherwise unchanged (delta-E at most 1). | here |
| 47 | Smooth shading | Facets and dark triangle slivers show on walls at 1 m. (C12, C18, C19, P_C3) | Interior edges with a normal break above 40°: at most 2% per piece. No facets in close-ups C12, C18, C19 (critic). | here |
| 48 | Strata in relief | The strata are painted on smooth walls; the painting's are ledges. (C03, C10, W02S) | Walls read as layered ledges at 2 m (critic against the painting); at least 5 cm of relief on 30% of the wall area. | your call |
| 49 | Floor plates in relief | The floor is flat; the painting's plates have thickness and chipped edges. (W14S, W19N, P_F1) | Plates show at least 1 cm of relief at their edges in walking views (critic); walk grid unchanged within 2 cm. | your call |
| 50 | Clean silhouettes | Edges of the bench, the arch and the wall tops show straight polygon runs. (C04, C08, W27N) | No polygon corners on curved silhouettes in the 21 close-ups and 8 walking views (critic). | here |

### PS5 surfaces

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 51 | Texture density for PS5 | Walls 68-98 px/m, floor 118, roof 49: soft clay up close. PS5-class work is about 512. (C01, C10, C16, W14N) | Effective texel density at least 512 px/m on walls and floor at walking distance; fine-detail energy in close-ups at least 2x today (screen_detail measure). | your call |
| 52 | One rock palette | Wall pieces differ in colour from each other. (W09N, W14N) | Each wall piece's median albedo within delta-E 5 of the target. | here |
| 53 | De-lit colour | Baked-in highlights and shadows in the colour maps. (C07, C12) | Albedo brightness versus each mesh's own occlusion: correlation at most 0.2. | here |
| 54 | Seam colour | Colour jumps at joints. (C11) | Mean delta-E across each seam at most 3. | here |
| 55 | Strata read | Strata read faintly. (C05, C10) | Side by side with the painting, the walls read as layered strata (critic). | new model |
| 56 | Gold seams | Gold seams are flat painted lines. (C04, C06, C07) | Gold texels metallic at least 0.9, roughness at most 0.35, glow visible in dark areas. | here |
| 57 | Floor like porcelain | The floor is beige and even; the painting's is white crazed porcelain with dark soil between plates. (V_plate, V_plate_art, W19N) | Floor region within delta-E 6 of the painting (now 13.3). | your call |
| 58 | Crazed rims | No crackle on the plate rims. (W19N, W14S) | Crackle visible at walking distance (critic against the painting). | here |
| 59 | Ceiling material | The ceiling is smooth and plain. (U2, U6) | Reads like the painting's ceiling (critic). | here |
| 60 | Heap porcelain | The heap reads as grey rubble. (W10N, W22S) | Reads like the painting's shards (critic). | here |
| 61 | Husk material | The husks are flat grey. (P_doll_husk_H1, P_doll_husk_H2) | Reads like the painting's dolls at walking distance (critic). | here |
| 62 | Brass | Brass reads as flat colour. (P_W1) | Metallic at least 0.9 on brass; reads as brass in the walking views. | here |
| 63 | Candle wax | Candles are small and dark. (P_C1, P_C2) | Wax lets light through at the edges, flames emissive (critic). | here |
| 64 | Fungus material | Fungus are flat yellow cut-outs. (P_F1, P_F2) | Colour within delta-E 8 of the painting's fungus; glow visible. | here |
| 65 | Normal maps consistent | Some faces light from the wrong side. (C12, C18) | No lighting inversion on any piece under a moving light. | here |
| 66 | Roughness and metal sane | Some surfaces shine like plastic. (C07) | Metallic at most 0.05 on clay, rock and porcelain; roughness within measured ranges. | here |
| 67 | Grime and wear | Surfaces are clean and even: no soot, damp or dust. (W22N, W26E) | Soot above candles, damp at wall feet, dust on ledges, present where the painting has them (critic). | here |
| 68 | Texture memory | No budget recorded. | Total at most 1.5 GB block-compressed with mips, recorded per piece. | here |
| 69 | Materials engine-ready | Material list unchecked. | Material list complete, no duplicates, every texture used. | here |

### Dressing

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 70 | Shards round the heap | Few shards round the heap. (V_plate, W13E) | Density within 25% of the painting's in the plate view. | here |
| 71 | Shards at wall bases | Shards at the walls look like paper scraps. (P_C1, P_C2) | Present where the painting has them; at least 5 mm thick (critic). | here |
| 72 | Cobwebs | No cobwebs. (V_plate_art) | At least 4 visible in the plate view, at the painting's places. | here |
| 73 | Rubble and dust | Wall feet meet the floor in a clean line. (W09W, W24E) | Wall bases no longer meet the floor in a clean line (critic). | here |
| 74 | Candles as in the painting | Candles are tiny and black. (P_C1, P_C2, W22N) | Every candle the painting shows, within 0.5 m of its traced place, at its size. | here |
| 75 | Wax drips | No drips. (P_C1) | Present under every candle (critic). | here |
| 76 | Fungus clusters | Flat yellow shapes on floor and wall. (P_F1, P_F2) | Cluster sizes within 20% of the painting-derived sizes. | here |
| 77 | Wire loom | A plain fence of straight lines on two posts. (P_W1, W27E, W22E) | Strand count and layout match the painting (critic). | here |
| 78 | Roots | Roots render as flat grey strips. (P_R1, V_plate) | Strand count and lengths within 25% of the painting's; textured in the walking views. | here |
| 79 | Alcove contents | The alcove is empty. (C08) | Matches the painting (critic). | here |
| 80 | Dust in the shaft | The shaft is empty. (V_plate, W05N) | Visible in the shaft in the plate view (critic). | here |
| 81 | Prop sizes and contacts | Some props float or sink. (P_C1, P_F1) | Every prop within 10% of its painting-derived size; none floating more than 1 cm or sunk more than 3 cm. | here |
| 82 | Dressing budget | No budget recorded. | Dressing at most 150k triangles and 60 draw calls. | here |
| 83 | Dressing like the painting | The room looks bare next to the painting. (V_plate, V_plate_art) | Side by side, the dressing reads like the painting (critic); nothing blocks the walking route. | here |

### Light

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 84 | Global illumination and probes | No bounce light: the lowest 0.3-0.7 m of the walls renders near-black beside the bright floor (not holes: the gap test shows geometry there), and gold and porcelain reflect nothing. (W04W, W01E, W09S, W04S, W03S) | Near-black pixels in the lower half of the walking views at most 0.5% (now 2.17% on average, 25.07% in W04W). Lightmaps on every static piece; at least 4 reflection probes; gold reflects the shaft (critic). | here |
| 85 | Candle light | Candles cast no visible light. (P_C1, W22N) | Wall brightness near each candle within 6 L of the painting. | here |
| 86 | Shaft | The shaft is close but soft-edged. (V_plate, W01N) | Beam region within 6 L of the painting; angle within 5°. | here |
| 87 | Sky in the opening | The sky hole is a blown-out white disc. (U1, U6) | Sky opening region within 8 L of the painting; not clipped white (critic). | here |
| 88 | Fungus light | No glow from the fungus. (P_F1, P_F2) | Pools visible; fungus regions within 8 L of the painting. | here |
| 89 | Dark walls lifted | The west and south walls are near black. (C13, C16, C17, C19, C21) | Every wall region within 6 L of the painting (now -6 to -19). | here |
| 90 | Floor and heap lit | Floor too bright, heap too dark. (V_plate) | Floor within 6 L, heap within 5 L of the painting. | here |
| 91 | Grade, haze and contact shadows | Flat contrast, no haze. (V_plate) | Frame mean colour within delta-E 4; luminance histogram within 10% (earth mover distance on L); visible contact shadows (critic). | here |

### Engine

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 92 | Collision for the final pieces | Collision made in step 2 is for today's pieces. | Same acceptance as step 2, on the final pieces. | here |
| 93 | LODs and lightmap UVs | No LODs, no lightmap UVs. | LOD1 deviation at most 2 cm, LOD2 at most 8 cm; UV2 on every piece, 0% overlap, at least 55% of the square used. | here |
| 94 | LOD transitions | Not tested. | Fly-through frames show no visible popping (critic); switch distances recorded. | here |
| 95 | Navmesh, spawn and exit | No navmesh, spawn or exit volume. | A path joins spawn to exit in at most 25 m; navmesh area within 5% of the reachable walk-grid area; spawn has 2.1 m headroom. | here |
| 96 | No invisible walls | Not tested. | No collision where nothing is drawn; no drawn walking surface without collision; at least 2.1 m headroom over every walkable cell (now 0.8 m² under 2.1 m, lowest 1.48 m under a roof lobe at x 13.9, y 6.4). | here |
| 97 | Golden path and performance | Not tested. | Spawn to exit with no stuck point in at most 20 s; at most 2 million triangles and 400 draw calls in view; glTF valid with 0 errors. | here |

### Sign-off

| % | Step | Problem (shots) | Acceptance | Needs |
|---|---|---|---|---|
| 98 | Colour and structure match | Region-weighted delta-E 11.3 against the painting. (V_plate, V_plate_art) | Region-weighted delta-E at most 6; edge overlap with the painting at least 0.6. | here |
| 99 | Blind panel | Not judged. | All three judge it the same scene at PS5 quality. | here |
| 100 | PS5 sign-off | Not judged. | A fresh critic signs off the walking views, a fly-through and the archive against every line of the PS5 bar. | here |
