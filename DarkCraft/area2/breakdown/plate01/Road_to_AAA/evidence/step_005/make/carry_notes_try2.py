#!/usr/bin/env python3
"""Road step 5, try 2: what the try 1 critic found that this step does not fix (its notes, not its acceptance), and the props' seating
that try 2 measured and kept as it was, carried to the steps that will meet them; added to road.json's 'carried' list (once; a note
already there is skipped). The figures are read from the step 5 evidence files and the try 1 verdict.
    python3 carry_notes_try2.py
"""
import json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
J = lambda f: json.load(open(os.path.join(E, f)))
PC = J('props_contact.json'); ob = PC['objects']; on = PC['on_other_props']
short = lambda n: n.split(' ', 1)[0] + ' ' + n.split(' ', 1)[1].replace('amber fungus cap', 'cap')
caps = sorted(((v['after']['gap_mm'], k) for k, v in ob.items() if v['kind'] == 'amber fungus cap'), reverse=True)
float_caps = [(g, k) for g, k in caps if g > 10]; low = [(g, k) for g, k in caps if g <= 10]
cand = [v['after']['gap_mm'] for v in ob.values() if v['kind'] == 'candle stub']
pegs = [v['after']['gap_mm'] for v in on.values() if v['kind'] == 'brass peg']
wires = [r['after'][e]['gap_mm'] for r in on.values() if r['kind'] == 'brass wire' for e in ('end_plus', 'end_minus') if r['after'][e]['gap_mm'] is not None]
fl = [v['after']['gap_mm'] for v in on.values() if v['kind'] == 'flame']
rng = lambda xs: f'{min(xs):.1f}' if round(min(xs), 1) == round(max(xs), 1) else f'{min(xs):.1f}-{max(xs):.1f}'
KR = J('kit_shading_record.json')['shading_normals']['props']['kinds']; sides = {k: KR[k]['rims_bevelled'] // 2 for k in ('brass wire', 'brass peg', 'candle stub')}
NBD = J('normal_breaks_after.json')['pieces']['P01-DRESSING']; SC = J('scorecard_after.json')['pieces']['P01-DRESSING']; DA = J('dressing_area.json')['now']
notes = [
    (5, 81, "Seat the coded props. Step 5 kept every gap as it found it (exact gaps, triangle to triangle: evidence/step_005/props_contact.json, "
            f"plate01_mesh_gap.py): {len(float_caps)} of the {len(caps)} fungus caps stand off the rock by more than 1 cm ("
            + ', '.join(f"{short(k)} {g:.0f} mm" for g, k in float_caps) + f"; the other {len(low)} within {max(g for g, _ in low):.1f} mm); "
            f"the {len(pegs)} brass pegs sit {rng(pegs)} mm off the clay posts that hold them; the {len(cand)} candle stubs stand {rng(cand)} mm "
            f"above the rock. The flames touch their candles and the brass wires their pegs (gap {max(fl + wires):g} mm). "
            "Re-measure with evidence/step_005/make/props_contact.py (it takes the kit before and after)."),
    (5, 65, "Dark specks at the bottom of concave folds, in two of C19's crevices (step 5 critic, try 1; evidence/step_005/crevice_specks.jpg rows 1-2). "
            "They are corners whose smoothed normal faces more than 90 deg from their own triangle, so they are shaded as lit from behind "
            "(0.24-2.30% of corners per piece; evidence/step_005/tables.md T2b). Under step 65's moving light, look at those crevices; a fix that turns such "
            "normals toward their triangles must not darken smooth surfaces, as step 5's guard did (it turned normals by up to 172.6 deg and re-shaded "
            "1.4-9.3% of each piece's surface; guard_change.jpg)."),
    (5, 50, "Hard crease runs are short: median 0.28-0.56 m by piece, and 8-32% of the hard edges sit in runs under 0.4 m (step 5 critic, try 1), so a crisp line "
            "can stop in a short kink where its run ends. plate01_creases.pick_hard spends the 1.9% hard-edge budget position by position; where corners "
            "and silhouettes are refined, prefer whole runs, and re-measure with plate01_normal_breaks.py (at most 2% of interior edges with a break above 40 deg)."),
    (5, 51, "Faint polygonal tonal contours on the large near triangles under C18's boulder (P01-W; seen under contrast stretch; step 5 critic, try 1): "
            "the shading normals are interpolated across large triangles there (the wedge under the boulder: its two largest are 255.7 and 128.5 cm2; "
            "evidence/step_005/side_wedges.json). The detail layer and the 4K normal maps this step adds should carry the surface between the vertices; "
            "look at C18 in clay (plate01_view_capture.js with CLAY=1) after it."),
    (5, 50, f"The coded props' rounds have few sides: the brass wires {sides['brass wire']}, the brass pegs {sides['brass peg']}, the candle stubs {sides['candle stub']} "
            "(evidence/step_005 T6). Step 5 shades them smooth, so each reads as one rounded tone, but their outlines are still polygons of those sides "
            "(props_crops.jpg). Where step 50 refines curved silhouettes, give them enough sides that no corner shows in the close-ups, and keep their rims "
            "rounded and their contacts (plate01_prop_shading.py; re-measure with evidence/step_005/make/props_shading.py and props_contact.py)."),
    (5, 82, f"plate01_road.py piece_stats counts P01-DRESSING as stored: each mesh once, without its node's transform. So the scorecard's dressing "
            f"triangles ({SC['tris']:,}) leave out the second husk, which shares the first one's mesh ({NBD['triangles']:,} triangles are drawn: "
            f"{NBD['instances']} mesh instances of {NBD['meshes']} meshes, normal_breaks_after.json), and its area ({SC['area_m2']} m2; drawn {DA['as_drawn_total_m2']} m2, "
            f"evidence/step_005/dressing_area.json) leaves out the husk's node scale and the second husk (the husk mesh is {DA['as_stored_once_per_mesh_m2']['husk']} m2 stored, "
            f"{DA['as_drawn_every_instance_m2']['husk']} m2 drawn), so its texel density is not the drawn one either. Count the budget as drawn."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
    print(t, ':', note, '\n')
R.save(r); R.readme(r); print('added', n, 'notes')
