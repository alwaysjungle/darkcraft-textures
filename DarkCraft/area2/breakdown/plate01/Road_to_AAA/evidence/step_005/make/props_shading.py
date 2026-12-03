#!/usr/bin/env python3
"""Road step 5, try 2: the dressing's coded props, before (try 1's kit) and after (this kit), per node, in world space (each node's
transform applied: try 1 kept the props' scale on their nodes, this kit has it in the meshes).

  shading   the exported normals against one normal per joined position recomputed from the exported positions (the mean of the
            triangles' normals round it, weighted by area times corner angle: plate01_prop_shading.position_normals, here in numpy
            from the GLB), the largest angle between them; and the normal breaks (normal_breaks: the largest, and how many above 40).
  shape     how far each surface moved: the distance from points on the after surface (vertices, edge midpoints and triangle
            centroids) to the before surface, and from points on the before surface to the after surface (the max and the 99th
            percentile, mm). For a rounded rim the most is the old corner's distance to the round, about 0.41 of the bevel width.
  place     the lowest point (z) and the plan centre (the middle of its x, y extent) of each prop, before and after, in kit space
            (Z up: the GLB's Y-up positions turned as Blender's importer turns them, x, -z, y): a prop stands where it stood.
  triangles before and after.
    python3 props_shading.py BEFORE_KIT_DIR AFTER_KIT_DIR OUT.json
"""
import json, os, re, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT
import plate01_normal_breaks as NB

KINDS = ('candle stub', 'flame', 'amber fungus cap', 'brass peg', 'brass wire', 'clay post')
def kind(name):
    k = re.sub(r'\.\d+$', '', name.split(' ', 1)[1]) if ' ' in name else name
    return k if k in KINDS else None

def nodes(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); out = {}
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd or not kind(nd.get('name', '')): continue
        pr = J['meshes'][nd['mesh']]['primitives'][0]; M = Ms[ni]
        P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); N = WT._acc(J, BIN, pr['attributes']['NORMAL']).astype(np.float64)
        F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
        Pw = P @ M[:3, :3].T + M[:3, 3]; Nw = N @ np.linalg.inv(M[:3, :3]); Nw /= np.linalg.norm(Nw, axis=1, keepdims=True)
        K = np.stack([Pw[:, 0], -Pw[:, 2], Pw[:, 1]], 1)   # glTF Y-up -> kit Z-up
        out[nd['name']] = {'P': Pw, 'K': K, 'N': Nw, 'F': F, 'pr': pr, 'J': J, 'BIN': BIN, 'M': M}
    return out

def tri_dist(X, A, B, C):
    """Distance from each point X (n x 3) to the nearest of the triangles (A, B, C: m x 3 each), exact (closest point on a triangle)."""
    best = np.full(len(X), np.inf)
    for s in range(0, len(A), 256):
        a, b, c = A[s:s + 256][None], B[s:s + 256][None], C[s:s + 256][None]; p = X[:, None]
        ab, ac, ap = b - a, c - a, p - a; d1 = (ab * ap).sum(-1); d2 = (ac * ap).sum(-1)
        bp = p - b; d3 = (ab * bp).sum(-1); d4 = (ac * bp).sum(-1); cp = p - c; d5 = (ab * cp).sum(-1); d6 = (ac * cp).sum(-1)
        va = d3 * d6 - d5 * d4; vb = d5 * d2 - d1 * d6; vc = d1 * d4 - d3 * d2
        den = np.where(np.abs(va + vb + vc) < 1e-30, 1e-30, va + vb + vc); v = vb / den; w = vc / den
        q = a + ab * v[..., None] + ac * w[..., None]   # inside the face
        def edge(e0, e1, t): return e0 + (e1 - e0) * np.clip(t, 0, 1)[..., None]
        def proj(e0, e1):
            d = e1 - e0; return edge(e0, e1, ((p - e0) * d).sum(-1) / np.maximum((d * d).sum(-1), 1e-30))
        on_edges = [proj(a, b), proj(b, c), proj(c, a)]
        inside = (va >= 0) & (vb >= 0) & (vc >= 0)
        cand = np.stack([np.linalg.norm(p - x, axis=-1) for x in on_edges], 0).min(0)
        dd = np.where(inside, np.linalg.norm(p - q, axis=-1), cand)
        best = np.minimum(best, dd.min(1))
    return best

def samples(P, F):
    a, b, c = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]
    return np.vstack([P, (a + b) / 2, (b + c) / 2, (c + a) / 2, (a + b + c) / 3])

def recomputed(P, F):
    _, first, inv = np.unique(np.ascontiguousarray(P.astype(np.float32)).view(np.dtype((np.void, 12))).ravel(), return_index=True, return_inverse=True); inv = inv.ravel()
    X = P[first]; G = inv[F]; A, B, C = X[G[:, 0]], X[G[:, 1]], X[G[:, 2]]; cr = np.cross(B - A, C - A); ar = np.linalg.norm(cr, axis=1) / 2; fn = cr / np.maximum(2 * ar, 1e-30)[:, None]
    ang = lambda u, v: np.arctan2(np.linalg.norm(np.cross(u, v), axis=1), (u * v).sum(1)); acc = np.zeros((len(X), 3))
    for j, a in enumerate((ang(B - A, C - A), ang(C - B, A - B), ang(A - C, B - C))):
        for c in range(3): acc[:, c] += np.bincount(G[:, j], weights=fn[:, c] * ar * a, minlength=len(X))
    n = acc / np.linalg.norm(acc, axis=1, keepdims=True); return n[inv]

def main(before, after, dest):
    A_, B_ = nodes(os.path.join(before, 'P01-DRESSING.glb')), nodes(os.path.join(after, 'P01-DRESSING.glb'))
    assert set(A_) == set(B_), 'the same prop nodes before and after'
    rows = {}
    for name in sorted(B_):
        a, b = A_[name], B_[name]; k = kind(name)
        da = tri_dist(samples(b['P'], b['F']), a['P'][a['F'][:, 0]], a['P'][a['F'][:, 1]], a['P'][a['F'][:, 2]])   # after -> before
        db = tri_dist(samples(a['P'], a['F']), b['P'][b['F'][:, 0]], b['P'][b['F'][:, 1]], b['P'][b['F'][:, 2]])   # before -> after
        nr = recomputed(b['P'], b['F']); dev = np.degrees(np.arccos(np.clip((nr * b['N']).sum(1), -1, 1)))
        rep = NB.report(b['J'], b['BIN'], b['pr'], NB.as_drawn(b['M']), creases=False)
        ctr = lambda P: [round(float(v), 4) for v in (P[:, :2].min(0) + P[:, :2].max(0)) / 2]
        rows[name] = {'kind': k, 'triangles_before': int(len(a['F'])), 'triangles_after': int(len(b['F'])),
                      'exported_normal_vs_recomputed_deg_max': round(float(dev.max()), 4),
                      'normal_break_max_deg': rep['normal_break_max_deg'], 'normal_break_above_40_deg': rep['normal_break_above_40_deg'], 'interior_edges': rep['interior_edges'],
                      'moved_mm_after_to_before_max_p99': [round(float(da.max()) * 1000, 2), round(float(np.percentile(da, 99)) * 1000, 2)],
                      'moved_mm_before_to_after_max_p99': [round(float(db.max()) * 1000, 2), round(float(np.percentile(db, 99)) * 1000, 2)],
                      'lowest_z_m_before_after': [round(float(a['K'][:, 2].min()), 4), round(float(b['K'][:, 2].min()), 4)],
                      'plan_centre_m_before_after': [ctr(a['K']), ctr(b['K'])], 'tangents': rep['tangents']}
    by = {}
    for r in rows.values():
        g = by.setdefault(r['kind'], {'objects': 0, 'triangles_before': 0, 'triangles_after': 0, 'interior_edges': 0, 'normal_break_above_40_deg': 0, 'normal_break_max_deg': 0.0,
                                      'exported_normal_vs_recomputed_deg_max': 0.0, 'moved_mm_after_to_before_max': 0.0, 'moved_mm_before_to_after_max': 0.0,
                                      'lowest_z_change_mm_max': 0.0, 'plan_centre_change_mm_max': 0.0})
        g['objects'] += 1; g['triangles_before'] += r['triangles_before']; g['triangles_after'] += r['triangles_after']; g['interior_edges'] += r['interior_edges']
        g['normal_break_above_40_deg'] += r['normal_break_above_40_deg']; g['normal_break_max_deg'] = max(g['normal_break_max_deg'], r['normal_break_max_deg'])
        g['exported_normal_vs_recomputed_deg_max'] = max(g['exported_normal_vs_recomputed_deg_max'], r['exported_normal_vs_recomputed_deg_max'])
        g['moved_mm_after_to_before_max'] = max(g['moved_mm_after_to_before_max'], r['moved_mm_after_to_before_max_p99'][0])
        g['moved_mm_before_to_after_max'] = max(g['moved_mm_before_to_after_max'], r['moved_mm_before_to_after_max_p99'][0])
        g['lowest_z_change_mm_max'] = round(max(g['lowest_z_change_mm_max'], abs(r['lowest_z_m_before_after'][1] - r['lowest_z_m_before_after'][0]) * 1000), 2)
        g['plan_centre_change_mm_max'] = round(max(g['plan_centre_change_mm_max'], float(np.hypot(*np.subtract(*r['plan_centre_m_before_after']))) * 1000), 2)
    out = {'what': __doc__.split('\n    python3')[0].strip(), 'by_kind': dict(sorted(by.items())), 'objects': rows}
    json.dump(out, open(dest, 'w'), indent=1)
    for k, g in sorted(by.items()): print(k, g)

if __name__ == '__main__': main(*sys.argv[1:4])
