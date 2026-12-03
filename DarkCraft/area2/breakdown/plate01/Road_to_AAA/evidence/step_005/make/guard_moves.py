#!/usr/bin/env python3
"""Road step 5: what the facing-away guard (tried, left off) did to the normals, read from two exports of the same kit: one built with
--normal-guard (KIT_GUARD) and the kit as shipped (KIT). Per structural piece and the husk: each position (vertices joined by
bit-identical position, as the builder joins them) carries one normal in each export; the positions where the two differ are the
ones the guard moved. Reported: how many, how far they turned (degrees), and how much of the surface the triangles touching them
cover, which is where the shading changed.
    python3 guard_moves.py KIT_GUARD KIT OUT.json
"""
import json, os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.abspath(os.path.join(HERE, *['..'] * 6, 'tools', 'breakdown')))
import plate01_kit_watertight as WT

def per_position(path, husk):
    J, BIN = WT._glb(path); out = []
    def walk(ni):
        nd = J['nodes'][ni]
        if 'mesh' in nd and (not husk or 'husk' in nd.get('name', '').lower()): out.append(J['meshes'][nd['mesh']]['primitives'][0])
        for c in nd.get('children', []): walk(c)
    for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni)
    pr = out[0]; P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float32); N = WT._acc(J, BIN, pr['attributes']['NORMAL']).astype(np.float64)
    F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
    key = np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(); u, first, inv = np.unique(key, return_index=True, return_inverse=True)
    return u, N[first], inv.ravel()[F], P.astype(np.float64)[first]

kg, kf, out = sys.argv[1], sys.argv[2], {'what': __doc__.split('\n    python3')[0].strip(), 'pieces': {}}
for f in sorted(os.listdir(kf)):
    if not (f.startswith('P01-') and f.endswith('.glb')): continue
    pid = f[:-4]; husk = pid == 'P01-DRESSING'
    ug, Ng, Gg, Pg = per_position(os.path.join(kg, f), husk); uf, Nf, Gf, Pf = per_position(os.path.join(kf, f), husk)
    assert np.array_equal(ug, uf) and np.array_equal(Gg, Gf), f'{f}: not the same positions and triangles'
    ang = np.degrees(np.arccos(np.clip((Ng * Nf).sum(1) / np.linalg.norm(Ng, axis=1) / np.linalg.norm(Nf, axis=1), -1, 1))); moved = ang > 0.01
    ar = np.linalg.norm(np.cross(Pf[Gf[:, 1]] - Pf[Gf[:, 0]], Pf[Gf[:, 2]] - Pf[Gf[:, 0]]), axis=1) / 2; touch = moved[Gf].any(1)
    out['pieces']['husk' if husk else pid] = {'positions': int(len(ug)), 'moved_by_the_guard': int(moved.sum()),
        'turn_of_the_moved_normals_deg_p50_p90_max': [round(float(np.percentile(ang[moved], q)), 1) for q in (50, 90)] + [round(float(ang.max()), 1)] if moved.any() else None,
        'triangles_touching_a_moved_position': int(touch.sum()), 'their_share_of_the_surface_area': round(float(ar[touch].sum() / ar.sum()), 4)}
    print(pid, out['pieces']['husk' if husk else pid])
json.dump(out, open(sys.argv[3], 'w'), indent=1)
