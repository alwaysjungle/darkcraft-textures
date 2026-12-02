#!/usr/bin/env python3
"""Plate 01 road to triple-A, plan v2: the 100 steps rewritten after the visual audit, with a PS5-quality bar.

Each step is one percent. It names the problem the audit's screenshots show (shot ids in Road_to_AAA/audit/shots/), the work,
the acceptance test a fresh critic re-checks, and what it needs:
  here       - can be done in this environment with the kit as it is (adjust-only: turn, scale, move)
  new model  - needs a new 3D piece: the concept image is made here, the model comes from your Tripo (or credits you approve)
  your call  - needs a decision from you first

    python3 plate01_road_plan_v2.py            # writes Road_to_AAA/plan_v2.json and Road_to_AAA/PLAN_v2.md

Nothing here changes the live road (road.json) until the plan is approved; then plate01_road.py takes these steps,
keeping step 1's verdicts.
"""
import json, os

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
ROAD = os.path.join(AREA, 'breakdown', 'plate01', 'Road_to_AAA')

# What "PS5 quality" means for this room: the numbers the steps below test against.
BAR = [
    ('Geometry', 'Every piece at its Tripo source\'s full density (about 97,000 triangles; the kit ships 30,000). Smooth shading with no visible facets at 1 m. No gaps, no stretched pieces, the room on the plan.'),
    ('Texture', 'At least 512 px per metre on walls and floor at walking distance (now 68-98 on walls, 118 on the floor). 4K normal maps. Physically plausible colour, roughness and metal values.'),
    ('Light', 'Global illumination (baked or real-time), reflection probes, a volumetric shaft with dust, soft shadows from every candle, a filmic grade matched to the painting.'),
    ('Dressing', 'Every prop the painting shows, at its size, in its material, resting on what it stands on.'),
    ('Engine', 'Collision, three LODs, lightmap UVs, navmesh, a spawn and a working exit. Budgets for a 60 fps PS5-class frame: about 2 million triangles and 400 draw calls in view, textures within 1.5 GB block-compressed.'),
]

# Phases in road order. Geometry is locked before LODs, lightmap UVs and navmesh, so that work is done once.
PHASES = [
    ('Foundations', 'Already under way.'),
    ('Close the gaps', 'The empty background shows through the room in many walking views. Fixed first, with the pieces as they are.'),
    ('On the plan', 'Pieces moved, turned and scaled onto the plan where that is enough.'),
    ('New pieces', 'Where adjusting can\'t reach the plan or the painting: new roof, south wall, exit tunnel, wall pieces and heap.'),
    ('PS5 geometry', 'Full source density, smooth shading, relief where the painting has it.'),
    ('PS5 surfaces', 'Texture density, materials and colour to the painting.'),
    ('Dressing', 'Everything the painting shows, made properly.'),
    ('Light', 'Lit like the painting, with current-generation features.'),
    ('Engine', 'Game-ready once geometry is locked.'),
    ('Sign-off', 'Checked whole, against the painting and the bar.'),
]

# (phase, title, problem the audit shows, work, acceptance, needs, shots, old step number in plan v1 or None)
STEPS = [
    # ---- Foundations
    ('Foundations', 'Sharper textures', 'Walls and floor blurred at 1 m.',
     'Every structural piece\'s colour map at 4096 px from its 8K source; floor at 8192 px; dressing up to 4096 px.',
     'Every structural piece\'s base colour is 4096 px and texel density at least doubles (scorecard).', 'here', ['C04', 'C10', 'W13E'], 1),
    ('Foundations', 'Collision', 'No collision meshes: a game cannot stand on the render meshes.',
     'A simplified collision mesh per piece (at most 2,500 triangles), welded at texture seams, weighted to keep walking surfaces.',
     '95% of render-surface samples within 0.10 m of the collision on every piece. A walk grid from collision matches the render walk grid within 5 cm on 98% of walkable cells.',
     'here', ['W13E', 'W19E', 'W14E'], 2),
    # ---- Close the gaps
    ('Close the gaps', 'No pinholes', '{pinholes} pinholes through the meshes show the empty background as specks, in {pinhole_views} of 144 views. In motion they sparkle.',
     'Weld each piece at export: merge vertices that should coincide and close hairline cracks. Shapes do not change.',
     'Gap test: 0 pinholes (empty-background blobs under 30 px) in all 144 views (now {pinholes} in {pinhole_views}).',
     'here', ['M_W04W', 'M_W09S', 'M_C11', 'M_W13E'], None),
    ('Close the gaps', 'Wall feet into the floor', 'The base of each wall piece lies on the floor as a pale, speckled skirt in another texture.',
     'Lower each wall piece until its skirt is under the floor; raise the wall height to keep the tops on the roof.',
     'Wall-piece faces facing up between 1 and 30 cm above the floor, inside the room: at most 0.5 m² in all (baseline measured at the start). Wall-top gap to the roof no worse.',
     'here', ['W13N', 'W14N', 'W15N', 'W14S', 'W15S', 'W21W', 'W25W', 'W26W'], None),
    ('Close the gaps', 'Wall tops meet the roof', 'Empty background shows between wall tops and the roof in {tops_walk} of 108 walking views ({tops_walk_500} of them over 500 pixels); 20.6% of wall faces have no roof over them.',
     'Raise walls (height scale up to 1.25) and re-seat the roof, north-east corner first, within adjust-only limits.',
     'Walking views with an empty-background gap in the upper half: at most 20 (now {tops_walk}). Wall faces without roof at most 10%. The full fix is the new roof (steps 17-20).',
     'here', ['M_W16S', 'M_W21S', 'W16S', 'W17S', 'W22S', 'W26S', 'W19W'], None),
    ('Close the gaps', 'Ceiling closed at the edges', 'Black gaps at the edge of the ceiling.',
     'Roof seat and wall raise adjusted for the room edge.',
     '0 empty-background gaps in the six ceiling views outside the sky hole (now {U3_gap_pct}% of U3 and {U5_gap_pct}% of U5).', 'here', ['M_U5', 'M_U3', 'U3', 'U5'], None),
    ('Close the gaps', 'No light leaks at walking height', 'The west wall has a slot at 4.5-5 m; rays leave the room at walking height.',
     'Close the slot by re-seating the west pieces (W, NW) within adjust-only limits.',
     '0 level leak rays (now 225).', 'here', ['W20W', 'W21W', 'W19W'], None),
    ('Close the gaps', 'No see-through joints', 'Slivers of empty background where two pieces meet, in {closeups_with_slivers} of 21 wall close-ups.',
     'Overlap the pieces at each joint by moving or scaling them.',
     'Gap test: 0 gaps of 30 px or more in the 21 wall close-ups (now in {closeups_with_slivers}).', 'here', ['M_C10', 'M_C04', 'C04', 'C10'], None),
    # ---- On the plan
    ('On the plan', 'Clear the open floor', 'A smooth, flat slab and a pillar from P01-S stand in the plan\'s open floor, south of the heap.',
     'Re-fit P01-S (turn, move, scale) so it lines the south wall and leaves the open floor clear.',
     'No wall geometry inside the plan\'s open floor. S|SE seam at most 2.0 m (now 6.7). If no fit does it, the new south wall (steps 24-25) does.',
     'here', ['W12S', 'W12W', 'W16S', 'W17S', 'W08W', 'V_top_open', 'V_plate'], None),
    ('On the plan', 'Exit arch on the plan', 'The R01 arch sits about 1 m south of the plan.',
     'Move the east piece to put the arch on the plan.',
     'Arch centre within 0.3 m of the plan. Seams E|NE and SE|E no worse by more than 0.2 m. Passage still walkable.', 'here', ['C08', 'W10E', 'W11E'], 7),
    ('On the plan', 'Bench at plan height', 'The north-east bench top is 0.85 m; the plan says 0.5 m.',
     'Lower P01-NE; raise its height scale so the wall top still meets the roof.',
     'Bench top 0.5 ± 0.1 m along its run.', 'here', ['W21N', 'W22N', 'W23N', 'W27N'], 26),
    ('On the plan', 'Exit lip at plan height', 'The R01 lip is 0.55 m; the plan says 0.3 m.', 'Lower the lip by moving P01-E.',
     'Lip 0.3 ± 0.05 m; passage still walkable.', 'here', ['C08', 'W14E'], 27),
    ('On the plan', 'Heap at plan height', 'The heap top is 0.8 m; the plan says 1.2 m, and it reads as a low ring.', 'Scale the heap to its plan height.',
     'Heap top 1.2 ± 0.1 m; husks still resting on it.', 'here', ['W10N', 'W11N', 'W15E', 'V_plate'], 28),
    ('On the plan', 'Room outline on the plan', 'From above the room is a box with pieces cutting in; the plan is rounded.',
     'Fit pass of all wall pieces against the plan outline, inside adjust-only limits.',
     'Inner wall faces within 0.5 m of the plan outline on at least 80% of the perimeter (baseline measured at the start).', 'here',
     ['V_top_open', 'V_air_SE_open', 'V_air_NE_open'], None),
    ('On the plan', 'Arrival sightline', 'From the heap the exit is hard to see.', 'Clear the line from the heap top to the R01 opening.',
     'From the heap top, at least 90% of the R01 opening is visible (sight-line test).', 'here', ['W14E', 'W15E', 'W16E'], 18),
    ('On the plan', 'Husk size', 'The husks are about 2.5 m long and dominate the heap.', 'Set the husk scale from the painting\'s husk-to-heap ratio.',
     'Husk length to heap width within 15% of the painting\'s ratio.', 'your call', ['P_doll_husk_H1', 'P_doll_husk_H2', 'W10N', 'W15E'], 40),
    # ---- New pieces
    ('New pieces', 'Roof v2 concept', 'The roof is a flat slab with a ring; the painting\'s ceiling is porous with deep hollows.',
     'Concept image: rim following the room outline as a flat seat ring, porous lobed underside, ragged sky hole.',
     'Judged against the painting\'s ceiling and the brief (critic).', 'new model', ['V_plate', 'V_plate_art', 'U2', 'U4', 'U6'], 9),
    ('New pieces', 'Roof v2 model', 'As above.', 'New roof model from the concept.',
     'One through-hole (the sky hole), no other hole wider than 0.3 m, at least 6 underside hollows deeper than 0.5 m, colour maps at least 4K.', 'new model', ['U1', 'U6'], 10),
    ('New pieces', 'Roof v2 seated', 'Wall tops and roof don\'t meet everywhere.', 'Seat the new roof on the wall tops.',
     'Wall faces with no roof over them at most 5% (now 20.6%). Median wall-top gap at most 0.1 m. Plate-camera void at most 0.1%. 0 empty-background pixels in the upper half of the walking views.',
     'new model', ['W16S', 'W21S', 'W26S'], 11),
    ('New pieces', 'Roof sealed', 'Light leaks upward through the roof.', 'Close the roof against the walls.',
     'Upward leak rays at most 30 of about 33,700 (now 396), none over a wall top.', 'new model', ['U3', 'U5'], 12),
    ('New pieces', 'Sky hole like the painting', 'The hole is round and centred; the painting\'s is ragged and placed high.',
     'Shape and place the opening.', 'From the plate camera, the opening\'s centroid within 3% of frame width of the painting\'s, area within 25%.', 'new model', ['V_plate_art', 'U1'], 13),
    ('New pieces', 'Ceiling hollows', 'No hollows or lobes overhead.', 'The new roof\'s underside.',
     'Side by side from the plate camera, the ceiling\'s hollows and lobes read like the painting\'s (critic).', 'new model', ['V_plate', 'U2', 'U4'], 14),
    ('New pieces', 'Roots on the new rim', 'Roots hang from the old rim.', 'Re-hang every root strand on the new rim.',
     'Every strand\'s top within 5 cm of the rim; no strand passes through the roof.', 'here', ['P_R1', 'U1'], 15),
    ('New pieces', 'South wall v2 concept', 'P01-S cannot line the south wall and leave the open floor clear (only if step 9 fails).',
     'Concept image of a south wall with an alcove and open floor along its east edge.',
     'Open floor along its east edge, alcove 3.4 x 2.6 x 1.6 m. Judged against the map piece (critic).', 'new model', ['W12S', 'W16S', 'W17S'], 16),
    ('New pieces', 'South wall v2 fitted', 'As above.', 'Fit the new south wall.',
     'S|SE seam at most 1.0 m (now 6.7). No wall standing in the plan\'s open floor.', 'new model', ['V_top_open'], 17),
    ('New pieces', 'Exit tunnel concept', 'R01 is a shallow niche that leads nowhere; the painting shows a dark tunnel.',
     'Concept image of a tunnel mouth and the first 4 m of passage, as dark and rough as the painting\'s right-hand opening.',
     'Judged against the painting\'s tunnel (critic).', 'new model', ['C08', 'W10E', 'W16E', 'V_plate_art'], None),
    ('New pieces', 'Exit tunnel fitted', 'As above.', 'Fit the tunnel behind the arch; exit volume inside it.',
     'A walkable passage at least 4 m deep behind the arch, 2.1 m headroom, no leak rays, exit volume inside.', 'new model', ['C08'], None),
    ('New pieces', 'W|NW seam', 'Pieces don\'t meet: 1.7 m disagreement.', 'Seam closed by a new or refitted piece.', 'Seam at most 0.5 m (now 1.7). Zero level leak rays.', 'new model', ['W20W', 'C19'], 19),
    ('New pieces', 'NW|N seam', 'Disagreement 1.6 m.', 'As above.', 'Seam at most 0.5 m (now 1.6).', 'new model', ['C01', 'C21'], 20),
    ('New pieces', 'E|NE seam', 'Disagreement 2.2 m.', 'As above.', 'Seam at most 0.5 m (now 2.2).', 'new model', ['C06', 'C07'], 21),
    ('New pieces', 'SE|E seam', 'Disagreement 1.8 m.', 'As above.', 'Seam at most 0.5 m (now 1.8).', 'new model', ['C09', 'C10'], 22),
    ('New pieces', 'SW|W seam', 'Disagreement 1.4 m.', 'As above.', 'Seam at most 0.5 m (now 1.4).', 'new model', ['C17', 'C18'], 23),
    ('New pieces', 'SW|S seam', 'Disagreement 1.3 m.', 'As above.', 'Seam at most 0.5 m (now 1.3).', 'new model', ['C14', 'C15'], 24),
    ('New pieces', 'Seam faces', 'Wall faces step at the joints.', 'Joints blended in shape and texture.',
     'No step in a wall face larger than 0.3 m at any seam, in eight walking views (critic).', 'new model', ['C04', 'C11'], 25),
    ('New pieces', 'Walls unstretched', 'Walls are stretched 1.04-1.94 times taller than their models to reach the roof; strata look smeared.',
     'Pieces made at the right height instead of stretched.', 'Every wall piece\'s height-to-width scale at most 1.2, wall tops still meeting the roof.', 'new model', ['C03', 'C13', 'W02S'], 29),
    ('New pieces', 'P01-N v2', 'Stretched 1.94x.', 'New north wall at true height.', 'Scale ratio at most 1.2; seams with neighbours at most 0.5 m.', 'new model', ['C02', 'C03', 'W25N'], 30),
    ('New pieces', 'P01-NE v2', 'Stretched 1.56x; bench too high.', 'New north-east wall with the bench at plan height.', 'Scale ratio at most 1.2; seams at most 0.5 m; bench at plan height.', 'new model', ['C04', 'C05', 'W27N'], 31),
    ('New pieces', 'P01-NW v2', 'Stretched 1.5x.', 'New north-west wall.', 'Scale ratio at most 1.2; seams at most 0.5 m.', 'new model', ['C01', 'C21'], 32),
    ('New pieces', 'P01-W v2', 'Stretched 1.68x; slot at 4.5-5 m.', 'New west wall.', 'Scale ratio at most 1.2; seams at most 0.5 m; zero level leaks.', 'new model', ['C19', 'C20'], 33),
    ('New pieces', 'P01-E v2', 'Stretched 1.44x; arch niche too small.', 'New east wall carrying the arch.', 'Scale ratio at most 1.2; arch on the plan; lip at plan height.', 'new model', ['C08', 'W11E'], 34),
    ('New pieces', 'P01-SW v2', 'Stretched 1.37x.', 'New south-west wall.', 'Scale ratio at most 1.2; seams at most 0.5 m.', 'new model', ['C16', 'C17'], 35),
    ('New pieces', 'P01-SE v2', 'Corner seams open.', 'New south-east wall.', 'Scale ratio at most 1.2; seams at most 0.5 m.', 'new model', ['C10', 'C11'], 36),
    ('New pieces', 'Heap v2 concept', 'The heap reads as a ring round a dais; the painting\'s is a mound of porcelain shards.',
     'Concept image of the heap.', 'Reads like the painting\'s heap, not a ring round a dais (critic against the painting).', 'new model', ['V_plate', 'W13E', 'W22S'], 37),
    ('New pieces', 'Heap v2 fitted', 'As above.', 'Fit the new heap.', 'Footprint 4.4 ± 0.3 m, top 1.2 ± 0.1 m.', 'new model', ['W10N', 'W11N'], 38),
    ('New pieces', 'Husks on the new heap', 'Husks lie on the old heap.', 'Pose and seat the husks.',
     'Bearing contact at most 2 cm; poses follow the slope (critic).', 'here', ['P_doll_husk_H1', 'P_doll_husk_H2'], 39),
    # ---- PS5 geometry
    ('PS5 geometry', 'Full-density pieces', 'The kit ships 30,000 triangles a piece from sources of about 97,000; curves look polygonal.',
     'Export every piece at its source\'s full density as LOD0.',
     'LOD0 triangles at least 95% of the source\'s on every piece. Plate view otherwise unchanged (delta-E at most 1).', 'here', ['C12', 'C18', 'C19', 'P_C3'], None),
    ('PS5 geometry', 'Smooth shading', 'Facets and dark triangle slivers show on walls at 1 m.',
     'Smooth vertex normals across texture seams; hard edges only on real creases.',
     'Interior edges with a normal break above 40°: at most 2% per piece. No facets in close-ups C12, C18, C19 (critic).', 'here', ['C12', 'C18', 'C19', 'P_C3'], None),
    ('PS5 geometry', 'Strata in relief', 'The strata are painted on smooth walls; the painting\'s are ledges.',
     'Ledges in the geometry: from the new wall pieces, or a displacement pass from the strata.',
     'Walls read as layered ledges at 2 m (critic against the painting); at least 5 cm of relief on 30% of the wall area.', 'your call', ['C03', 'C10', 'W02S'], None),
    ('PS5 geometry', 'Floor plates in relief', 'The floor is flat; the painting\'s plates have thickness and chipped edges.',
     'Plate edges raised and chipped by parallax/height map or geometry.', 'Plates show at least 1 cm of relief at their edges in walking views (critic); walk grid unchanged within 2 cm.',
     'your call', ['W14S', 'W19N', 'P_F1'], None),
    ('PS5 geometry', 'Clean silhouettes', 'Edges of the bench, the arch and the wall tops show straight polygon runs.',
     'Silhouette edges refined where the full-density mesh still shows corners.', 'No polygon corners on curved silhouettes in the 21 close-ups and 8 walking views (critic).', 'here', ['C04', 'C08', 'W27N'], None),
    # ---- PS5 surfaces
    ('PS5 surfaces', 'Texture density for PS5', 'Walls 68-98 px/m, floor 118, roof 49: soft clay up close. PS5-class work is about 512.',
     'A detail layer (tiled rock micro-detail blended over each piece\'s own colour) or new higher-detail textures.',
     'Effective texel density at least 512 px/m on walls and floor at walking distance; fine-detail energy in close-ups at least 2x today (screen_detail measure).', 'your call',
     ['C01', 'C10', 'C16', 'W14N'], 44),
    ('PS5 surfaces', 'One rock palette', 'Wall pieces differ in colour from each other.', 'Colour-match the pieces to one palette taken from the painting\'s walls.',
     'Each wall piece\'s median albedo within delta-E 5 of the target.', 'here', ['W09N', 'W14N'], 41),
    ('PS5 surfaces', 'De-lit colour', 'Baked-in highlights and shadows in the colour maps.', 'Remove baked light from the colour maps.',
     'Albedo brightness versus each mesh\'s own occlusion: correlation at most 0.2.', 'here', ['C07', 'C12'], 42),
    ('PS5 surfaces', 'Seam colour', 'Colour jumps at joints.', 'Blend colour across joints.', 'Mean delta-E across each seam at most 3.', 'here', ['C11'], 43),
    ('PS5 surfaces', 'Strata read', 'Strata read faintly.', 'Strata colour and relief tuned to the painting.', 'Side by side with the painting, the walls read as layered strata (critic).', 'new model', ['C05', 'C10'], 45),
    ('PS5 surfaces', 'Gold seams', 'Gold seams are flat painted lines.', 'Gold texels made metal with low roughness and a faint glow.',
     'Gold texels metallic at least 0.9, roughness at most 0.35, glow visible in dark areas.', 'here', ['C04', 'C06', 'C07'], 46),
    ('PS5 surfaces', 'Floor like porcelain', 'The floor is beige and even; the painting\'s is white crazed porcelain with dark soil between plates.',
     'Floor colour and soil between plates to the painting.', 'Floor region within delta-E 6 of the painting (now 13.3).', 'your call', ['V_plate', 'V_plate_art', 'W19N'], 47),
    ('PS5 surfaces', 'Crazed rims', 'No crackle on the plate rims.', 'Crackle in the floor\'s colour and normal maps.', 'Crackle visible at walking distance (critic against the painting).', 'here', ['W19N', 'W14S'], 48),
    ('PS5 surfaces', 'Ceiling material', 'The ceiling is smooth and plain.', 'Ceiling material to the painting.', 'Reads like the painting\'s ceiling (critic).', 'here', ['U2', 'U6'], 49),
    ('PS5 surfaces', 'Heap porcelain', 'The heap reads as grey rubble.', 'Glazed porcelain shards: white, glossy, chipped.', 'Reads like the painting\'s shards (critic).', 'here', ['W10N', 'W22S'], 50),
    ('PS5 surfaces', 'Husk material', 'The husks are flat grey.', 'Knitted wool material from the painting: grey-brown, fibrous.', 'Reads like the painting\'s dolls at walking distance (critic).', 'here', ['P_doll_husk_H1', 'P_doll_husk_H2'], 51),
    ('PS5 surfaces', 'Brass', 'Brass reads as flat colour.', 'Brass material on the loom pins and candle holders.', 'Metallic at least 0.9 on brass; reads as brass in the walking views.', 'here', ['P_W1'], 52),
    ('PS5 surfaces', 'Candle wax', 'Candles are small and dark.', 'White wax that lets light through at the edges; emissive flames.', 'Wax lets light through at the edges, flames emissive (critic).', 'here', ['P_C1', 'P_C2'], 53),
    ('PS5 surfaces', 'Fungus material', 'Fungus are flat yellow cut-outs.', 'Glowing orange shelf fungus from the painting.', 'Colour within delta-E 8 of the painting\'s fungus; glow visible.', 'here', ['P_F1', 'P_F2'], 54),
    ('PS5 surfaces', 'Normal maps consistent', 'Some faces light from the wrong side.', 'Fix normal map handedness and seams.', 'No lighting inversion on any piece under a moving light.', 'here', ['C12', 'C18'], 55),
    ('PS5 surfaces', 'Roughness and metal sane', 'Some surfaces shine like plastic.', 'Clamp material values to physical ranges.', 'Metallic at most 0.05 on clay, rock and porcelain; roughness within measured ranges.', 'here', ['C07'], 56),
    ('PS5 surfaces', 'Grime and wear', 'Surfaces are clean and even: no soot, damp or dust.', 'Decals and a dust layer where the painting has them.',
     'Soot above candles, damp at wall feet, dust on ledges, present where the painting has them (critic).', 'here', ['W22N', 'W26E'], None),
    ('PS5 surfaces', 'Texture memory', 'No budget recorded.', 'Block-compressed textures with mips, recorded per piece.',
     'Total at most 1.5 GB block-compressed with mips, recorded per piece.', 'here', [], 57),
    ('PS5 surfaces', 'Materials engine-ready', 'Material list unchecked.', 'One material list: no duplicates, every texture used.', 'Material list complete, no duplicates, every texture used.', 'here', [], 58),
    # ---- Dressing
    ('Dressing', 'Shards round the heap', 'Few shards round the heap.', 'Scatter porcelain shards from the painting.', 'Density within 25% of the painting\'s in the plate view.', 'here', ['V_plate', 'W13E'], 59),
    ('Dressing', 'Shards at wall bases', 'Shards at the walls look like paper scraps.', 'Thick porcelain shards with chipped edges.', 'Present where the painting has them; at least 5 mm thick (critic).', 'here', ['P_C1', 'P_C2'], 60),
    ('Dressing', 'Cobwebs', 'No cobwebs.', 'Cobwebs at the painting\'s places.', 'At least 4 visible in the plate view, at the painting\'s places.', 'here', ['V_plate_art'], 61),
    ('Dressing', 'Rubble and dust', 'Wall feet meet the floor in a clean line.', 'Rubble and dust along the wall feet.', 'Wall bases no longer meet the floor in a clean line (critic).', 'here', ['W09W', 'W24E'], 62),
    ('Dressing', 'Candles as in the painting', 'Candles are tiny and black.', 'White candles on bone-hand holders at the painting\'s places.', 'Every candle the painting shows, within 0.5 m of its traced place, at its size.', 'here', ['P_C1', 'P_C2', 'W22N'], 63),
    ('Dressing', 'Wax drips', 'No drips.', 'Drips under every candle.', 'Present under every candle (critic).', 'here', ['P_C1'], 64),
    ('Dressing', 'Fungus clusters', 'Flat yellow shapes on floor and wall.', 'Shelf fungus clusters in 3D.', 'Cluster sizes within 20% of the painting-derived sizes.', 'here', ['P_F1', 'P_F2'], 65),
    ('Dressing', 'Wire loom', 'A plain fence of straight lines on two posts.', 'Loom of fine wires on brass pins, on the ledge where the painting has it.', 'Strand count and layout match the painting (critic).', 'here', ['P_W1', 'W27E', 'W22E'], 66),
    ('Dressing', 'Roots', 'Roots render as flat grey strips.', 'Textured roots with tendrils, hanging from the rim.', 'Strand count and lengths within 25% of the painting\'s; textured in the walking views.', 'here', ['P_R1', 'V_plate'], 67),
    ('Dressing', 'Alcove contents', 'The alcove is empty.', 'Alcove items from the painting.', 'Matches the painting (critic).', 'here', ['C08'], 68),
    ('Dressing', 'Dust in the shaft', 'The shaft is empty.', 'Dust motes drifting in the light.', 'Visible in the shaft in the plate view (critic).', 'here', ['V_plate', 'W05N'], 70),
    ('Dressing', 'Prop sizes and contacts', 'Some props float or sink.', 'Sizes from the painting; every prop seated.', 'Every prop within 10% of its painting-derived size; none floating more than 1 cm or sunk more than 3 cm.', 'here', ['P_C1', 'P_F1'], 71),
    ('Dressing', 'Dressing budget', 'No budget recorded.', 'Merge and instance the dressing.', 'Dressing at most 150k triangles and 60 draw calls.', 'here', [], 73),
    ('Dressing', 'Dressing like the painting', 'The room looks bare next to the painting.', 'Final dressing pass against the painting.', 'Side by side, the dressing reads like the painting (critic); nothing blocks the walking route.', 'here', ['V_plate', 'V_plate_art'], 74),
    # ---- Light
    ('Light', 'Global illumination and probes', 'No bounce light: the lowest 0.3-0.7 m of the walls renders near-black beside the bright floor (not holes: the gap test shows geometry there), and gold and porcelain reflect nothing.',
     'Baked GI (lightmaps), light probes for props, reflection probes for gold and porcelain.',
     'Near-black pixels in the lower half of the walking views at most 0.5% (now {near_black_walk_mean}% on average, {near_black_W04W}% in W04W). Lightmaps on every static piece; at least 4 reflection probes; gold reflects the shaft (critic).',
     'here', ['W04W', 'W01E', 'W09S', 'W04S', 'W03S'], None),
    ('Light', 'Candle light', 'Candles cast no visible light.', 'Point lights with soft shadows at each candle.', 'Wall brightness near each candle within 6 L of the painting.', 'here', ['P_C1', 'W22N'], 76),
    ('Light', 'Shaft', 'The shaft is close but soft-edged.', 'Shaft angle and strength to the painting; volumetric.', 'Beam region within 6 L of the painting; angle within 5°.', 'here', ['V_plate', 'W01N'], 77),
    ('Light', 'Sky in the opening', 'The sky hole is a blown-out white disc.', 'A sky image with the roots in silhouette, with bloom.', 'Sky opening region within 8 L of the painting; not clipped white (critic).', 'here', ['U1', 'U6'], 78),
    ('Light', 'Fungus light', 'No glow from the fungus.', 'Small glow lights at each cluster.', 'Pools visible; fungus regions within 8 L of the painting.', 'here', ['P_F1', 'P_F2'], 79),
    ('Light', 'Dark walls lifted', 'The west and south walls are near black.', 'Bounce light and fill so walls read as in the painting.', 'Every wall region within 6 L of the painting (now -6 to -19).', 'here', ['C13', 'C16', 'C17', 'C19', 'C21'], 80),
    ('Light', 'Floor and heap lit', 'Floor too bright, heap too dark.', 'Balance floor and heap light.', 'Floor within 6 L, heap within 5 L of the painting.', 'here', ['V_plate'], 81),
    ('Light', 'Grade, haze and contact shadows', 'Flat contrast, no haze.', 'Filmic grade, haze and contact shadows matched to the painting.',
     'Frame mean colour within delta-E 4; luminance histogram within 10% (earth mover distance on L); visible contact shadows (critic).', 'here', ['V_plate'], 83),
    # ---- Engine
    ('Engine', 'Collision for the final pieces', 'Collision made in step 2 is for today\'s pieces.', 'Re-run the step 2 tool on the locked geometry.',
     'Same acceptance as step 2, on the final pieces.', 'here', [], None),
    ('Engine', 'LODs and lightmap UVs', 'No LODs, no lightmap UVs.', 'Three LODs per piece with baked normal maps; UV2 for lightmaps.',
     'LOD1 deviation at most 2 cm, LOD2 at most 8 cm; UV2 on every piece, 0% overlap, at least 55% of the square used.', 'here', [], 3),
    ('Engine', 'LOD transitions', 'Not tested.', 'Set switch distances so LOD changes can\'t be seen.',
     'Fly-through frames show no visible popping (critic); switch distances recorded.', 'here', [], 94),
    ('Engine', 'Navmesh, spawn and exit', 'No navmesh, spawn or exit volume.', 'Navmesh from the walk grid; spawn in the south alcove; exit volume in the tunnel.',
     'A path joins spawn to exit in at most 25 m; navmesh area within 5% of the reachable walk-grid area; spawn has 2.1 m headroom.', 'here', [], 5),
    ('Engine', 'No invisible walls', 'Not tested.', 'Compare collision with what is drawn; walk the golden path for headroom.',
     'No collision where nothing is drawn; no drawn walking surface without collision; at least 2.1 m headroom over every walkable cell (now 0.8 m\u00b2 under 2.1 m, lowest 1.48 m under a roof lobe at x 13.9, y 6.4).', 'here', [], 90),
    ('Engine', 'Golden path and performance', 'Not tested.', 'Walk the route; measure the frame.',
     'Spawn to exit with no stuck point in at most 20 s; at most 2 million triangles and 400 draw calls in view; glTF valid with 0 errors.', 'here', [], 88),
    # ---- Sign-off
    ('Sign-off', 'Colour and structure match', 'Region-weighted delta-E 11.3 against the painting.', 'Final match pass.',
     'Region-weighted delta-E at most 6; edge overlap with the painting at least 0.6.', 'here', ['V_plate', 'V_plate_art'], 97),
    ('Sign-off', 'Blind panel', 'Not judged.', 'Three fresh judges compare the painting, the plate view and the walking views.',
     'All three judge it the same scene at PS5 quality.', 'here', [], 99),
    ('Sign-off', 'PS5 sign-off', 'Not judged.', 'A fresh critic checks the whole level against the bar at the top of this plan.',
     'A fresh critic signs off the walking views, a fly-through and the archive against every line of the PS5 bar.', 'here', [], 100),
]

# The question behind each 'your call' step, as put to you on the review page.
ASKS = {
    'Husk size': 'The husks are about 2.5 m long. Shrink them to the painting\'s husk-to-heap proportion, or keep them large on purpose?',
    'Strata in relief': 'Ledges need geometry. If new wall pieces don\'t come, may I add a displacement pass made from each wall\'s own strata? It adds triangles and changes silhouettes.',
    'Floor plates in relief': 'Plate edges with thickness: parallax from a height map (a shader effect, no new geometry) or a new floor model with real plate edges?',
    'Texture density for PS5': 'PS5 density needs one of two things: a tiled rock micro-detail layer blended over each piece\'s own colour (standard in current games, but it is a tiled texture, which your rules have kept out so far), or new higher-detail textures for every piece. Which do you want?',
    'Floor like porcelain': 'The painting\'s floor is white crazed porcelain with dark soil between plates; ours is beige. Recolour the floor to the painting?',
}

FINDINGS = [
    ('Pinholes', '{pinholes} tiny holes through the meshes, in {pinhole_views} of 144 views. Hard to see in a still; they sparkle in motion.', None,
     ['No pinholes', 'No see-through joints']),
    ('Sky between walls and roof', 'Empty background between wall tops and roof in {tops_walk} of 108 walking views; 20.6% of wall faces have no roof over them.', None,
     ['Wall tops meet the roof', 'Ceiling closed at the edges', 'Roof v2 seated', 'Roof sealed']),
    ('Black bands at the wall feet', 'Not holes: the gap test shows geometry there. The lowest 0.3-0.7 m of the walls gets no direct light and the viewer has almost no bounce light, so it renders near-black next to the bright floor ({near_black_W04W}% of the lower half of W04W).', None,
     ['Global illumination and probes', 'Wall feet into the floor']),
    ('A wall in the open floor', 'P01-S puts a flat slab and a pillar in the plan\'s open floor; seam disagreement 6.7 m.', None,
     ['Clear the open floor', 'South wall v2 concept', 'South wall v2 fitted']),
    ('A box, not the plan\'s room', 'From above the room is square with pieces cutting in; the exit is a shallow niche that leads nowhere.', None,
     ['Exit arch on the plan', 'Room outline on the plan', 'Exit tunnel concept', 'Exit tunnel fitted']),
    ('Skirts on the floor', 'Wall bases lie on the floor as pale, speckled skirts in another texture.', None, ['Wall feet into the floor']),
    ('Soft clay walls', 'Walls at 68-98 px/m (PS5 work is about 512), stretched up to 1.94x, with facets showing at 1 m.', None,
     ['Texture density for PS5', 'Full-density pieces', 'Smooth shading', 'Strata in relief', 'Walls unstretched', 'Clean silhouettes']),
    ('Floor unlike the painting', 'Flat and beige; the painting\'s floor is white crazed porcelain with gold and dark soil.', None,
     ['Floor like porcelain', 'Floor plates in relief', 'Crazed rims']),
    ('Heap and husks', 'The heap reads as a low ring; the husks are flat grey and about 2.5 m long.', None,
     ['Heap at plan height', 'Husk size', 'Heap v2 concept', 'Heap v2 fitted', 'Husks on the new heap', 'Heap porcelain', 'Husk material']),
    ('Props look like stand-ins', 'Flat yellow fungus, paper-thin shards, grey untextured roots, tiny black candles, a plain wire fence.', None,
     ['Shards at wall bases', 'Candles as in the painting', 'Fungus clusters', 'Wire loom', 'Roots', 'Fungus material', 'Candle wax']),
    ('Light', 'West and south walls near black, a white disc for a sky, no candle light, no haze or dust.', None,
     ['Candle light', 'Sky in the opening', 'Dark walls lifted', 'Global illumination and probes', 'Grade, haze and contact shadows', 'Dust in the shaft']),
    ('Not game-ready', 'Collision in progress; no LODs, lightmap UVs, navmesh, spawn or exit.', None,
     ['Collision', 'Collision for the final pieces', 'LODs and lightmap UVs', 'Navmesh, spawn and exit', 'Golden path and performance']),
]

def build(void=None):
    void = void or {}
    keys = ('pinholes', 'pinhole_views', 'tops_walk', 'tops_walk_500', 'closeups_with_slivers', 'U3_gap_pct', 'U5_gap_pct', 'near_black_walk_mean', 'near_black_W04W')
    fill = {k: (format(void[k], ',') if isinstance(void.get(k), int) else void.get(k, '?')) for k in keys}
    assert len(STEPS) == 100, len(STEPS)
    steps = []
    for n, (ph, title, prob, work, acc, needs, shots, old) in enumerate(STEPS, 1):
        steps.append({'n': n, 'phase': ph, 'title': title, 'problem': prob.format(**fill), 'work': work, 'accept': acc.format(**fill),
                      'needs': needs, 'ask': ASKS.get(title), 'shots': shots, 'v1_step': old, 'status': 'passed' if n == 1 else ('in progress' if n == 2 else 'to do')})
    names = {s['n']: s['title'] for s in steps}; num = {t: k for k, t in names.items()}
    assert len(num) == 100, 'step titles must be unique'
    assert all(t in num and num[t] and steps[num[t] - 1]['needs'] == 'your call' for t in ASKS) and sum(s['needs'] == 'your call' for s in steps) == len(ASKS)
    # step numbers quoted inside the step texts
    assert names[17] == 'Roof v2 concept' and names[20] == 'Roof sealed' and names[24] == 'South wall v2 concept' and names[25] == 'South wall v2 fitted'
    finds = []
    for title, text, key, titles in FINDINGS:
        f = {'title': title, 'text': text.format(**fill), 'steps': [num[t] for t in titles], 'step_titles': titles}
        finds.append(f)
    return {'bar': [{'area': a, 'target': t} for a, t in BAR], 'phases': [{'name': a, 'why': b} for a, b in PHASES],
            'findings': finds, 'steps': steps, 'counts': {k: sum(s['needs'] == k for s in steps) for k in ('here', 'new model', 'your call')}}

if __name__ == '__main__':
    vp = os.path.join(ROAD, 'audit', 'void_summary.json'); void = json.load(open(vp)) if os.path.exists(vp) else None
    plan = build(void); json.dump(plan, open(os.path.join(ROAD, 'plan_v2.json'), 'w'), indent=1)
    L = ['# Road to AAA, plan v2 (PS5 bar), for review', '',
         'Rewritten after the visual audit (155 screenshots in `audit/shots/`). One step is one percent. Nothing in the live road changes until you approve.', '',
         '## The PS5 bar', '']
    L += [f'- **{b["area"]}:** {b["target"]}' for b in plan['bar']]
    L += ['', '## What the screenshots show', '']
    for f in plan['findings']:
        L.append(f'- **{f["title"]}.** {f["text"]} Fixed by steps {", ".join(str(k) for k in f["steps"])}.')
    L += ['', f'## The 100 steps ({plan["counts"]["here"]} here, {plan["counts"]["new model"]} need a new model, {plan["counts"]["your call"]} need your call)', '']
    cur = None
    for s in plan['steps']:
        if s['phase'] != cur:
            cur = s['phase']; L += ['', f'### {cur}', '', '| % | Step | Problem (shots) | Acceptance | Needs |', '|---|---|---|---|---|']
        esc = lambda t: t.replace('|', '\\|')
        shots = ', '.join(s['shots'])
        L.append(f'| {s["n"]} | {esc(s["title"])}{" (passed)" if s["status"] == "passed" else (" (in progress)" if s["status"] == "in progress" else "")} | {esc(s["problem"])}{" (" + shots + ")" if shots else ""} | {esc(s["accept"])} | {s["needs"]} |')
    open(os.path.join(ROAD, 'PLAN_v2.md'), 'w').write('\n'.join(L) + '\n')
    print('plan v2:', plan['counts'], '| findings', len(plan['findings']))
