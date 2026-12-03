#!/usr/bin/env python3
"""Road step 5: notes this step found for later steps, added to road.json's 'carried' list (once; a note already there is skipped).
The figures are read from the step 5 evidence files.
    python3 carry_notes.py
"""
import json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
J = lambda f: json.load(open(os.path.join(E, f)))
SW = J('side_wedges.json')['pieces']; now = {k: v['now'] for k, v in SW.items()}
big, off, pre = (sum(v[f] for v in now.values()) for f in ('big_triangle_corners_over_45_deg', 'of_those_off_the_creases', 'of_those_already_over_45_deg_before_the_averaging'))
top = sorted(now, key=lambda k: -now[k]['big_triangle_corners_over_45_deg'])[:4]; tops = ', '.join(f"{k} ({now[k]['big_triangle_corners_over_45_deg']:,})" for k in top)
NM = J('normal_map_flatness.json')['pieces']; rng = lambda i: f"{min(v['tilt_deg_p50_p90_p99'][i] for v in NM.values()):g}-{max(v['tilt_deg_p50_p90_p99'][i] for v in NM.values()):g}°"
WT = J('watertight_after.json')['pieces']; dup = {k: (v['duplicate_vertices'], v['vertices']) for k, v in WT.items() if k != 'P01-DRESSING'}
worst = max(dup, key=lambda k: dup[k][0] / dup[k][1])
NB = {k: v for k, v in J('normal_breaks_after.json')['pieces'].items() if not k.startswith('P01-DRESSING')}; oth = [k for k in NB if k != 'P01-C']
dih = lambda k: NB[k]['dihedral_deg_p50_p90_p99'][0]; o20 = lambda k: NB[k]['real_creases']['normal_turn_off_the_creases_above_20_deg_share']
notes = [
    (5, 50, f"Sharp points one vertex normal cannot follow: after step 5, {big:,} corners of triangles over 100 cm² carry a normal more than 45° from their own triangle's plane "
            f"({off:,} of them off the creases; {pre:,} were that far already with their own faces' angle-weighted mean, before any averaging), most on "
            f"{tops} "
            "(evidence/step_005/side_wedges.json). They shade as soft rounding where the surface has a point, or a fold shorter than the crease finder's 0.4 m. "
            "Where corners are refined, re-export and re-measure them with evidence/step_005/make/side_wedges.py and plate01_normal_breaks.py."),
    (5, 65, "Since step 5 the GLBs carry MikkTSpace tangents (made perpendicular to their normals by plate01_glb_tangents.py) and shading normals made from the kit's own geometry, "
            "no longer the sources' own, while the normal maps were made for the sources' normals. The maps are nearly flat (tilt from straight out of the surface "
            f"p50 {rng(0)}, p90 {rng(1)}, p99 {rng(2)} by piece; evidence/step_005/normal_map_flatness.json), so their effect is small, but check their handedness and seams "
            "against the step 5 normals and tangents."),
    (5, 93, "Give every LOD its own shading normals with plate01_creases.shade (creases found on the LOD itself, hard edges within 1.9% of its interior edges, "
            "a side's normals never averaged with a shared one), then MikkTSpace tangents and plate01_glb_tangents.fix, and check each LOD with plate01_normal_breaks.py "
            "(at most 2% of interior edges with a normal break above 40°). Decimation moves the crease edges, so the full-density normals cannot be carried over as they are."),
    (5, 97, f"Separate mesh vertices at one position that match in every attribute: up to {dup[worst][0] / dup[worst][1]:.1%} of a piece's vertices "
            f"({worst}: {dup[worst][0]:,} of {dup[worst][1]:,}; evidence/step_005/watertight_after.json, duplicate_vertices). They draw as one vertex; "
            "merge them at export to save that many."),
    (5, 41, f"P01-C, the heap, is the most crumpled piece: its neighbouring faces meet at {dih('P01-C'):g}° at the median (the other pieces "
            f"{min(dih(k) for k in oth):g}-{max(dih(k) for k in oth):g}°), and after step 5's two passes of averaging {o20('P01-C'):.1%} of its edges off the creases "
            f"still turn the shading normal more than 20° (the other pieces {min(o20(k) for k in oth):.1%}-{max(o20(k) for k in oth):.1%}; "
            "evidence/step_005/normal_breaks_after.json). Step 41 reshapes it, and the builder re-shades it on export (plate01_creases.shade): re-measure it with "
            "plate01_normal_breaks.py and look at it in clay (plate01_view_capture.js with CLAY=1)."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
    print(t, ':', note, '\n')
R.save(r); R.readme(r); print('added', n, 'notes')
