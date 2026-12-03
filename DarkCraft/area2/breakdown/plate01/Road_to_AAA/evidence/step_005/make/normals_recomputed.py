#!/usr/bin/env python3
"""Road step 5: are the kit's normals the method's, and do the method's other modes reproduce the two exports this step replaced?
  1. recompute_normals.py in mode 'creases' (the shipped method) against every structural piece and the husk: the angle between
     each GLB vertex's normal and the recomputed normal of every corner that uses it.
  2. Modes 'soft' and 'plain' write copies of the kit's GLBs carrying those modes' normals (into a temporary folder), measured with
     plate01_normal_breaks.py and compared value by value with the measures of the real exports (normal_breaks_soft_creases.json,
     normal_breaks_plain_averaging.json). Expected differences: the vertex count and the seam edges (the copies keep the shipped
     kit's vertices, which are split along its hard creases) and the tangent fields (the copies' tangents are projected, not
     MikkTSpace's); every other value should match, up to float rounding. The husk is compared under one name ('husk') in both.
    python3 normals_recomputed.py [KIT_DIR] [OUT.json]
"""
import json, os, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__)); E = os.path.dirname(HERE); sys.path.insert(0, HERE)
sys.path.insert(0, os.path.abspath(os.path.join(HERE, *['..'] * 6, 'tools', 'breakdown')))
import recompute_normals as RN, plate01_normal_breaks as NB, plate01_kit_watertight as WT
kit = sys.argv[1] if len(sys.argv) > 1 else WT.KIT; out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(E, 'normals_recomputed.json')
GLBS = sorted(f for f in os.listdir(kit) if f.startswith('P01-') and f.endswith('.glb')); key = lambda f: 'husk' if f == 'P01-DRESSING.glb' else f[:-4]
def husk_apart(p):
    """The husk's own measure under 'husk': try 1's plate01_normal_breaks.py named it 'P01-DRESSING: doll husk ...'; try 2's keeps it in
    P01-DRESSING's 'husk' and measures the whole dressing as well, which the replaced exports' files have no measure of (so it is left out)."""
    p = dict(p)
    for k in [k for k in p if k.startswith('P01-DRESSING:')]: p['husk'] = p.pop(k)
    d = p.pop('P01-DRESSING', None)
    if d and 'husk' in d: p['husk'] = d['husk']
    return p
def flat(d, p=''):
    if isinstance(d, dict): return {k2: v2 for k, v in d.items() for k2, v2 in flat(v, p + '/' + str(k)).items()}
    if isinstance(d, list): return {k2: v2 for i, v in enumerate(d) for k2, v2 in flat(v, p + '/' + str(i)).items()}
    return {p: d}
rep = {'what': __doc__.split('\n    python3')[0].strip(), 'kit': os.path.relpath(kit), 'creases_mode_against_the_kit': {}}
for f in GLBS: rep['creases_mode_against_the_kit'][key(f)] = RN.recompute(os.path.join(kit, f), 'creases'); print(key(f), rep['creases_mode_against_the_kit'][key(f)], flush=True)
for mode, ref in (('soft', 'normal_breaks_soft_creases.json'), ('plain', 'normal_breaks_plain_averaging.json')):
    with tempfile.TemporaryDirectory() as tmp:
        for f in GLBS: RN.recompute(os.path.join(kit, f), mode, os.path.join(tmp, f))
        got = NB.check(tmp)['pieces']
    a, b = flat(husk_apart(json.load(open(os.path.join(E, ref)))['pieces'])), flat(husk_apart(got)); ks = sorted(set(a) & set(b))
    num = lambda x: isinstance(x, (int, float)) and not isinstance(x, bool)
    same = [k for k in ks if a[k] == b[k]]; close = [k for k in ks if a[k] != b[k] and num(a[k]) and num(b[k]) and abs(a[k] - b[k]) <= 0.02 * max(abs(a[k]), abs(b[k]), 1e-9)]
    other = [k for k in ks if a[k] != b[k] and k not in close]; field = lambda k: k.rsplit('/', 2)[-2] + '/' + k.rsplit('/', 1)[-1] if '/tangents/' in k else k.rsplit('/', 1)[-1]
    kinds = sorted({field(k) for k in other}); expected = {'vertices', 'seam_edges', 'tangents/length_error_max', 'tangents/tangent_dot_normal_max'}
    rep[f'{mode}_mode_reproduces_{ref[:-5]}'] = {'values_compared': len(ks), 'identical': len(same), 'within_2_percent': len(close), 'other': len(other),
        'fields_of_the_other_values': kinds, 'all_other_values_are_layout_or_tangent_fields': set(kinds) <= expected,
        'other_values': {k: [a[k], b[k]] for k in other},
        'fields_of_the_values_within_2_percent': sorted({field(k) for k in close}), 'values_within_2_percent': {k: [a[k], b[k]] for k in close}}
    print(mode, {k: v for k, v in rep[f'{mode}_mode_reproduces_{ref[:-5]}'].items() if k != 'other_values'}, flush=True)
json.dump(rep, open(out, 'w'), indent=1)
