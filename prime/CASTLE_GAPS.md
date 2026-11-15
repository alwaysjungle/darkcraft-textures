# CL01 castle stress test: what the tools are missing

Test, 2026-11-01: the CL01 "castle silhouette assembly" built only with World Planner's existing tools, through the script player (the same input paths as a user). There were two passes (`scripts/castle_build.wps`, `castle_build2.wps`); shots are in `scripts/out/c2_*`.

## What worked
- Terrain box and rock stamps, with drag-stretching.
- Wide Wall drags.
- Battlements following a wall top (4 of 5).
- Cloister Arcade.
- Grand Stair (3 of 3).
- Stone Bridge.
- Kits placing.
- Markers and lights.

## What the result lacked
It was a blocky fortress of sheer monoliths: no houses, no church, no proper towers, no broken crown. It did not read as CL01.

## Gaps, most important first

### Building at castle scale
1. **Landform / crag tool.** There's no way to make the rock mountain the castle sits on: cliff faces with strata, ledges, overhangs and buttresses. Terrain stamps are boxes, discs, ramps and a blobby Rock, at most 64 x 48 x 64 m per drag.
2. **Terrace / platform tool.** We need a level platform at a typed height that follows an outline, with retaining walls (battered or buttressed) and a parapet or balustrade. Faked with terrain boxes plus separate walls, the heights came out uneven.
3. **Walls along a path.** Curtain walls and the round bastion need polyline and curved walls, buttress runs, batter, and gaps for stairs and gates. Walls are straight stretched stamps only.
4. **Parametric towers.** We need round, square and octagonal towers with radius, height, floors, windows, a wall walk and a roof type. Kits are small fixed prefabs, and stretched columns are solid.
5. **Roofs that find their target.**
   - The Conical Roof and Spire failed on narrow column tops ("aim at the top of a wall").
   - On a terrace top, the Spire became one giant pyramid.
6. **Ruin at building scale ("broken crown").** We need a shattered tower top with exposed floors and sheared walls showing the interiors. The ruin tools are local brushes.
7. **Gothic church generator.**
   - We need a nave, aisles, buttress and flying-buttress runs, pointed and rose windows, and a spire with pinnacles.
   - Dress: Cathedral didn't visibly change a solid block.
8. **House tool plus cluster placer.**
   - **What a house needs:** half-timbered bodies, jettied upper floors, steep slate roofs, dormers and chimneys, and broken roofs.
   - **Clusters:** CL01 has about 25 houses, so we need cluster placement with variation.
   - **Where the current tools fell short:** Dress: Village House didn't produce visible houses from solid blocks. The voxel roof stamps are fixed 45 deg pieces and don't stretch.
9. **Multi-tier arcades.** CL01 needs two-tier galleries, arcade fronts on buildings and arcade bridges between terraces. Cloister Arcade has one tier only.
10. **Opening cutters.** Door, window and arch tools should carve the wall and add the frame in one step. The Gothic Portal only frames an existing hole ("no opening beside the cursor"), and the remove-drag didn't make a hole it accepted.
11. **Stair forms.** We need double-return stairs (two flights and a landing against a wall), stairs along a wall face, and stairs that cut through walls. Grand Stair handles straight point-to-point flights only.
12. **Edge everything.** We need automatic balustrades and parapets along terrace outlines; Stone Balustrade is a manual line.

### Look and realism
13. **Masonry at scale.** Large walls read as flat sheer slabs. We need string courses, plinths, cornices, coursing variation, and staining and streak decals.
14. **Cliff material.** Rock on steep faces shows spiky parallax streaks. We need a cliff shader with strata and water streaks.
15. **Far detail for buildings.** Voxel buildings beyond the stream radius (about 160 m) aren't drawn, so the CL01 silhouette can't be seen from a distance.
16. **Aerial haze.** Distance fog washes the castle out at 100 m and beyond. Fog density and colour need to be tunable per scene.

### Tool workflow (found by the stress test)
17. **Typed dimensions everywhere.** The Shift-lift fails from high or bird's-eye cameras, because the upright plane is seen edge-on. Every stretched stamp, wall and terrace should take typed width, height and depth, SketchUp VCB style.
18. **Snapping to what's built.** Drags depend on where the ray hits, so the ends land short of the intended corners. Stamps need to snap to existing edges, corners and terrace tops.
19. **Build from a plan.** We should be able to import or draw a top-down plan (outlines plus heights) and extrude it into terraces and buildings.
20. **Direct build API for AI and scripts.** Scripts can only aim a simulated mouse. We need commands like "place X from A to B", "fill box", and "query what's there", with errors returned. This is the main thing that would let an AI build reliably.
21. **Round 5 editing tools.** Push/Pull, multi-select and copy arrays are done but not merged yet. They would help with windows, houses and repeated bays.

### Gameplay (Bloodborne routing)
22. **Working route pieces.** We need levers, gates and one-way shortcut doors, elevators that actually move, and ladders.
23. **Route checking.** We need a playtest of reachability and runback time, and a loop map. Markers are only labelled beams.
