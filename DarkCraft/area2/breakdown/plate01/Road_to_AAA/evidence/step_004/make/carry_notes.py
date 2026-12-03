#!/usr/bin/env python3
"""Road step 4: notes this step found for later steps, added to road.json's 'carried' list (once; a note already there is skipped).
The figures are read from the step 4 evidence files.
    python3 carry_notes.py
"""
import json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
B = json.load(open(os.path.join(E, 'blind_spots.json')))['views']; X = json.load(open(os.path.join(E, 'trace_200_more_views.json')))['total']
G = json.load(open(os.path.join(E, 'leak_geography.json')))['west_below_4m']
L = json.load(open(os.path.join(E, 'trace_144_kit_only.json')))['sky_hole']; U3_PLAN = 6469   # U3's background px that the plan-only rule counted as sky (EVIDENCE.md, item 5)
blind = ("The standard gap test (the viewer's sky meshes and mini-map shown) misses empty background: where the light-shaft cones add light to it "
         f"(W20E: {B['W20E']['hidden_elsewhere_px']:,} px), under the sky card, and under the mini-map (U5: {B['U5']['hidden_under_minimap_px']:,} px). "
         "Count gaps on captures made with KIT_ONLY=1 (plate01_view_capture.js), by ray (plate01_pinhole_trace.py --kit-only).")
notes = [(4, t, blind) for t in (31, 35, 37)] + [
    (4, 37, f"Count the sky hole by the lid in the roof's rock, as plate01_pinhole_trace.py does: the horizontal slice where rock rings the hole most thickly "
            f"({L['lid_height_m']} m after step 3, ring at least {L['lid_rock_ring_at_least_m']} m wide); a ray that hits nothing is sky when it crosses that height inside the ring. "
            f"Not kit.json's circle (the hole reaches {L['sky_hole_reach_from_kit_json_centre_m']} m from its centre; its radius is {L['kit_json_circle']['r']} m), and not the roof's "
            f"outline from above (rays that come in over the roof's outer edge end above the roof inside it: {U3_PLAN:,} px in U3)."),
    (4, 30, f"The west slot shows empty background in {len(G['views'])} west-facing audit views ({', '.join(G['views'])}): {G['px']:,} background px have rays "
            f"that leave the kit westward below 4 m (leak_geography.json). They cross x = 3.0 m at y {G['at_x_3.0']['y_m'][0]}-{G['at_x_3.0']['y_m'][1]} m, "
            f"{G['at_x_3.0']['z_m'][0]}-{G['at_x_3.0']['z_m'][1]} m up, and x = 2.5 m at y {G['at_x_2.5']['y_m'][0]}-{G['at_x_2.5']['y_m'][1]} m, {G['at_x_2.5']['z_m'][0]}-{G['at_x_2.5']['z_m'][1]} m up: "
            "lower than the 4.5-5.1 m where leaks.json's level rays (cast at 1, 2.5 and 4.5 m only) met the slot. Close it over its full height, and check it with these views as well as the level rays."),
    (4, 78, f"The hanging-root strands are thinner than a pixel at walking distance: in step 4's 200 random views, {X['edge']} background pixels have a ray "
            "that hits a strand within half a pixel of its edge. They will shimmer; give the strands a minimum on-screen width, or cards with coverage."),
    (4, 93, "Decimate only welded meshes (the builder's --budget path welds first since step 4) and run plate01_kit_watertight.py on every LOD: "
            "decimating P01-N's source split at its UV seams left 10,069 open edges, welded first 0."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
R.save(r); R.readme(r); print('added', n, 'notes')
