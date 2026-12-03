#!/usr/bin/env python3
"""Road step 8: the 200 more random views (step 4's extra_shots.json), traced on this kit, against the same views traced at step 4 and step 7.
Per view: pinholes (magenta blobs under 30 px), their kinds, and the magenta count.
    python3 trace200_compare.py TRACE_STEP4.json TRACE_STEP7.json TRACE_NOW.json OUT.json
"""
import json, sys
s4, s7, now = (json.load(open(f)) for f in sys.argv[1:4])
KINDS = ('pinholes', 'pinholes_through_a_piece', 'pinholes_at_a_surface_edge', 'pinholes_back_faces_only', 'pinholes_between_pieces')


def per_view(t):
    return {v: (d.get('pinholes', 0), d.get('magenta_px', 0)) for v, d in t['views'].items()}


def against(old, new, name):
    po, pn = per_view(old), per_view(new)
    assert set(po) == set(pn), 'not the same views'
    ph = sorted(v for v in po if po[v][0] != pn[v][0])
    mg = {v: pn[v][1] - po[v][1] for v in po if pn[v][1] != po[v][1]}
    d = sorted(mg.values())
    return {'against': name,
            'views_whose_pinhole_count_changed': [{'view': v, 'before': po[v][0], 'after': pn[v][0]} for v in ph],
            'views_whose_magenta_px_changed': len(mg),
            'magenta_px_change_min_max': [d[0], d[-1]] if d else [0, 0],
            'magenta_px_change_by_view': dict(sorted(mg.items()))}


out = {'what': __doc__.strip().splitlines()[0],
       'now': {k: now['total'][k] for k in now['total']},
       'step_4': {k: s4['total'].get(k) for k in KINDS + ('magenta_px', 'through')},
       'step_7': {k: s7['total'].get(k) for k in KINDS + ('magenta_px', 'through')},
       'against_step_4': against(s4, now, 'step 4 (../step_004/trace_200_more_views.json)'),
       'against_step_7': against(s7, now, 'step 7 (../step_007/trace_200_after.json)')}
json.dump(out, open(sys.argv[4], 'w'), indent=1)
for k in ('against_step_4', 'against_step_7'):
    a = out[k]
    print(k, ': pinhole count changed in', len(a['views_whose_pinhole_count_changed']), 'views', a['views_whose_pinhole_count_changed'][:10],
          '| magenta changed in', a['views_whose_magenta_px_changed'], 'views, by', a['magenta_px_change_min_max'])
print('now', {k: out['now'][k] for k in KINDS + ('magenta_px', 'through')})
