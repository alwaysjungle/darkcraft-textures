#!/usr/bin/env python3
"""Road step 5, try 2: why the scorecard's P01-DRESSING area and texel density changed. plate01_road.py piece_stats sums each mesh's
triangle area as stored in the GLB, once per mesh and without its node's transform. Try 1's coded props carried their scale on
their nodes (each clay post is a 1 m cube scaled on its node to 0.34 x 1.75 x 0.34 m, so stored it counts 6 m2; the fungus caps
flattened to 0.06 of their height; the flames stretched 2.6 times); try 2 moved that scale into the meshes, so their stored area is now their drawn area. This sums both
ways, per kind, for try 1's kit and this kit: as stored (the scorecard's way), and as drawn (each node's world transform applied,
every instance counted).
    python3 dressing_area.py TRY1_KIT_DIR KIT_DIR OUT.json
"""
import json, os, re, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB

KINDS = ('candle stub', 'flame', 'amber fungus cap', 'brass peg', 'brass wire', 'clay post')
def kind(name):
    k = re.sub(r'\.\d+$', '', name.split(' ', 1)[1]) if ' ' in name else name
    return k if k in KINDS else ('husk' if 'husk' in name else 'hanging roots' if 'root' in name.lower() else 'other')

def area(P, F):
    return float(0.5 * np.linalg.norm(np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]), axis=1).sum())

def measure(kit):
    J, BIN = WT._glb(os.path.join(kit, 'P01-DRESSING.glb')); Ms = NB.world_matrices(J); stored, drawn, seen = {}, {}, set()
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        k = kind(nd.get('name', ''))
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
            M = Ms[ni]; drawn[k] = drawn.get(k, 0.0) + area(P @ M[:3, :3].T + M[:3, 3], F)
            if nd['mesh'] not in seen: stored[k] = stored.get(k, 0.0) + area(P, F)
        seen.add(nd['mesh'])
    r = lambda d: {k: round(v, 3) for k, v in sorted(d.items())}
    return {'as_stored_once_per_mesh_m2': r(stored), 'as_stored_total_m2': round(sum(stored.values()), 1), 'as_drawn_every_instance_m2': r(drawn), 'as_drawn_total_m2': round(sum(drawn.values()), 1)}

if __name__ == '__main__':
    t1, now, dest = sys.argv[1:4]; rep = {'what': __doc__.split('\n    python3')[0].strip(), 'try_1': measure(t1), 'now': measure(now)}
    json.dump(rep, open(dest, 'w'), indent=1)
    for w in ('try_1', 'now'): print(w, rep[w]['as_stored_total_m2'], rep[w]['as_drawn_total_m2'], rep[w]['as_stored_once_per_mesh_m2'], rep[w]['as_drawn_every_instance_m2'])
