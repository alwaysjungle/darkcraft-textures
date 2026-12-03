#!/usr/bin/env python3
"""Road step 4: the plan revision, applied to road.json once (the old text is kept in each step's 'revisions').

Step 4 asked for 0 pinholes (empty-background blobs under 30 px) in all 144 views, by welding. After step 3 there is nothing left to
weld: every piece is closed. The 9 specks left were traced by ray, and every one leaves the room between two pieces: the thin ends
of gaps that only the sealing steps (31 to 37) can close, after steps 6 to 12 reshape the walls. So step 4 keeps what welding can
deliver (no hole in any piece, checked on every export, and no background seen through a piece in any view), and the specks between
pieces move to step 37, which is made stricter: no background pixel of any size outside the sky hole in any of the 144 views.
The figures in the new text are read from the step 4 evidence files, not typed: the specks from trace_144_after_step3.json (the step 3
gap-test captures), the step 37 baseline from trace_144_kit_only.json (captures with the viewer's sky meshes and mini-map hidden, so
every pixel the kit does not cover is background).
    python3 revise_road.py
"""
import datetime, json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
T144 = json.load(open(os.path.join(E, 'trace_144_after_step3.json'))); t144 = T144['total']     # the step 3 gap-test captures: the specks
K144 = json.load(open(os.path.join(E, 'trace_144_kit_only.json'))); k144 = K144['total']          # kit-only captures: every background pixel
out_px = k144['between'] - k144['between_through_sky_hole']                                       # rays that hit nothing and miss the sky hole
out_views = sum(1 for v in K144['views'].values() if v.get('between_px', 0) - v.get('between_through_sky_hole_px', 0) > 0)
r = R.load(); s4, s37 = r['steps'][3], r['steps'][36]; assert s4['id'] == 4 and s37['id'] == 37
if any(rv['at_step'] == 4 for rv in s4.get('revisions', [])): sys.exit('already revised')
when = datetime.date.today().isoformat()
new4 = {'work': 'Weld each piece at export: merge vertices that should coincide and close hairline cracks, so every piece leaves the exporter as one '
                'closed, consistently wound surface, checked on every export. Shapes do not change. Trace every speck of background left in the views to its cause.',
        'accept': 'Every structural piece and the husk mesh closed and consistently wound: 0 open edges, 0 non-manifold edges, 0 winding flips, no two '
                  'distinct vertex positions within 0.1 mm; the exporter checks this on every export. 0 pinholes through a piece: every empty-background '
                  'pixel in the 144 views and in 200 more random views is traced by ray, and none crosses a piece. Background seen between pieces '
                  f"(the {t144['pinholes']} pinhole-sized specks left after step 3 among it) is counted at step 37."}
why4 = (f"After step 3 every full-density piece was already closed, so there was nothing left to weld. The {t144['pinholes']} specks left "
        f"({t144['pinhole_px']} px in {t144['pinholes']} of the 144 views) were traced by ray: each leaves the room between two pieces, at the thin end of a "
        'gap where a wall top or joint does not meet the roof or the next wall. Only the sealing steps (31 to 37) close those gaps, after steps 6 to 12 '
        'reshape the walls. Closing them now would be undone. So this step keeps what welding delivers (no hole in any piece, checked on every export, '
        'and no background seen through a piece in any view), and the specks between pieces move to step 37, which is made stricter.')
new37 = s37['accept'] + (f" As the last sealing step: 0 pixels of empty background outside the sky hole in all 144 views, blobs of any size, counted by ray "
                         "on captures that show only the kit (plate01_view_capture.js KIT_ONLY=1, plate01_pinhole_trace.py --kit-only: a background pixel whose "
                         "ray hits nothing and does not pass through the sky hole, judged by the hole's lid, the roof slice where rock rings the hole). "
                         f"After step 3: {out_px:,} px in {out_views} views, the {t144['pinholes']} "
                         "pinhole-sized specks from step 4 among them.")
why37 = (f"Takes over the {t144['pinholes']} pinhole-sized specks between pieces from step 4. The sealing steps before it count only gaps of 30 px and over "
         'in some of the views. This step, the last of them, must leave no empty background outside the sky hole in any of the 144 views, whatever its size. '
         "Count it on captures with the viewer's sky meshes and mini-map hidden (plate01_view_capture.js KIT_ONLY=1) or by ray (plate01_pinhole_trace.py): "
         'in the standard captures the sky card, the light-shaft cones and the mini-map hide some of it.')
s4.setdefault('revisions', []).append({'at_step': 4, 'when': when, 'was': {'work': s4['work'], 'accept': s4['accept']}, 'why': why4})
s37.setdefault('revisions', []).append({'at_step': 4, 'when': when, 'was': {'work': s37['work'], 'accept': s37['accept']}, 'why': why37})
s4.update(new4); s37['accept'] = new37
R.save(r); R.readme(r)
json.dump({'step_4': {'was': s4['revisions'][-1]['was'], 'now': new4, 'why': why4}, 'step_37': {'was': s37['revisions'][-1]['was'], 'now': {'work': s37['work'], 'accept': new37}, 'why': why37}},
          open(os.path.join(E, 'road_revision.json'), 'w'), indent=1)
print(json.dumps({'4': new4['accept'], '37': new37}, indent=1))
