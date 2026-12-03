#!/usr/bin/env python3
"""Road step 6: what changed in the kit's GLBs, piece by piece, between the kit before this step and after it.

  - every GLB: its SHA-1 before and after (equal: the piece is byte for byte the same);
  - each changed piece: its triangle corners in kit space (Z up, every primitive at its node transform) against the before ones, in
    file order (the export keeps the triangles' order; the vertex count can change where the export splits vertices by normal, so
    corners are compared, not vertices), with its triangle, vertex and UV-set counts; a vertex position moved is counted once (the
    distinct positions of the moved corners);
  - P01-N: the after corners against the before ones with their height scaled by the step's factor about the floor (z 0), the
    rescale this step makes: the largest difference, in metres;
  - P01-ROOF: how many positions moved (by more than 0.1 mm), how far (p50, p99, max), and where (their plan extent);
  - P01-DRESSING (its vertex counts kept): per node primitive, the vertices moved by index, and for the others whether their
    triangles are the same set of corner positions when the file lists them in another order.

    python3 same_shape6.py KIT_BEFORE KIT_AFTER OUT.json
"""
import hashlib, json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB


def load(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Fs, nt, uvs, off = [], [], 0, set(), 0
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
            Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); nt += J['accessors'][pr['indices']]['count'] // 3
            Fs.append(WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3) + off); off += len(P)
            uvs |= {k for k in pr['attributes'] if k.startswith('TEXCOORD')}
    return np.vstack(Ps), np.vstack(Fs), nt, sorted(uvs)


def sha(p): return hashlib.sha1(open(p, 'rb').read()).hexdigest()


def prims(path):
    """Per node and primitive (in file order): its name, positions (kit space) and triangles."""
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); out = []
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for k, pr in enumerate(J['meshes'][nd['mesh']]['primitives']):
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
            out.append((nd.get('name', '?') + (f' #{k}' if k else ''), np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1), WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)))
    return out


def tri_set(P, F):
    C = np.round(P[F] / 1e-6).astype(np.int64); C = np.sort(C.view([('', C.dtype)] * 3).reshape(len(F), 3), axis=1)   # each triangle's corners in a fixed order
    return set(map(bytes, C.view(np.uint8).reshape(len(F), -1)))


def per_primitive(kb, ka, f):
    """For a piece whose primitives keep their vertex counts: per primitive, the vertices moved (by index) and whether its triangles,
    as sets of corner positions, are the same (an export can list a primitive's triangles in another order)."""
    B, A = prims(os.path.join(kb, f)), prims(os.path.join(ka, f)); moved, reordered, other = {}, [], []
    for (nb, Pb, Fb), (na, Pa, Fa) in zip(B, A):
        if nb != na or len(Pb) != len(Pa) or len(Fb) != len(Fa): other.append(nb); continue
        d = np.linalg.norm(Pa - Pb, axis=1); mv = d > 1e-4
        if mv.any(): moved[nb] = {'vertices_moved': int(mv.sum()), 'of': int(len(d)), 'moved_mm_max': round(float(d.max()) * 1000, 1), 'move_mm_xyz_at_the_largest': [round(float(v) * 1000, 1) for v in (Pa - Pb)[d.argmax()]],
                                  'same_triangles_by_index': bool((Fa == Fb).all())}
        elif not (Fa == Fb).all(): reordered.append(nb) if tri_set(Pb, Fb) == tri_set(Pa, Fa) else other.append(nb)
    return {'primitives': len(B), 'moved': moved, 'same_vertices_triangles_listed_in_another_order': reordered, 'not_comparable_or_other_change': other}


def main():
    kb, ka, dest = sys.argv[1:4]; ja = json.load(open(os.path.join(ka, 'kit.json'))); rep = {'what': __doc__.split('\n    python3')[0].strip(), 'pieces': {}}
    for f in sorted(os.listdir(ka)):
        if not (f.startswith('P01-') and f.endswith('.glb')): continue
        pid = f[:-4]; r = {'sha1_before': sha(os.path.join(kb, f)), 'sha1_after': sha(os.path.join(ka, f))}; r['byte_identical'] = r['sha1_before'] == r['sha1_after']
        if not r['byte_identical']:
            Pb, Fb, tb, ub = load(os.path.join(kb, f)); Pa, Fa, ta, ua = load(os.path.join(ka, f))
            r.update({'vertices_before_after': [len(Pb), len(Pa)], 'triangles_before_after': [tb, ta], 'uv_sets_before_after': [ub, ua]})
            if len(Pb) == len(Pa) and pid == 'P01-DRESSING': r['by_primitive'] = per_primitive(kb, ka, f)
            elif len(Fb) == len(Fa):
                Cb, Ca = Pb[Fb].reshape(-1, 3), Pa[Fa].reshape(-1, 3); d = np.linalg.norm(Ca - Cb, axis=1); mv = d > 1e-4
                ub_, iu = np.unique(np.round(Cb[mv] / 1e-6).astype(np.int64), axis=0, return_index=True); dm = d[mv][iu]
                r.update({'corners_moved_over_0_1_mm': int(mv.sum()), 'positions_moved_over_0_1_mm': int(len(iu)),
                          'moved_m_p50_p99_max': [round(float(np.percentile(dm, q)), 4) for q in (50, 99, 100)] if mv.any() else None})
                if mv.any(): r['moved_plan_extent_m'] = {'x': [round(float(Cb[mv, 0].min()), 2), round(float(Cb[mv, 0].max()), 2)], 'y': [round(float(Cb[mv, 1].min()), 2), round(float(Cb[mv, 1].max()), 2)], 'z_before': [round(float(Cb[mv, 2].min()), 2), round(float(Cb[mv, 2].max()), 2)]}
                tp = ja['pieces'].get(pid, {}).get('true_proportions')
                if tp:
                    k_exact = tp['height_scaled_by']; Q = Cb.copy(); Q[:, 2] *= k_exact
                    r['rescaled_about_the_floor'] = {'factor_recorded_4_decimals': k_exact, 'factor_fitted': round(float((Ca[:, 2] @ Cb[:, 2]) / (Cb[:, 2] @ Cb[:, 2])), 6),
                                                     'largest_difference_from_the_recorded_factor_m': round(float(np.abs(Ca - Q).max()), 5),
                                                     'largest_xy_difference_m': round(float(np.abs(Ca[:, :2] - Cb[:, :2]).max()), 6),
                                                     'height_before_m_max': round(float(Cb[:, 2].max()), 3), 'height_after_m_max': round(float(Ca[:, 2].max()), 3)}
        rep['pieces'][pid] = r; print(pid, json.dumps(r)[:400])
    rep['identical'] = sorted(p for p, r in rep['pieces'].items() if r['byte_identical']); rep['changed'] = sorted(p for p, r in rep['pieces'].items() if not r['byte_identical'])
    json.dump(rep, open(dest, 'w'), indent=1); print('identical', rep['identical']); print('changed', rep['changed'])


if __name__ == '__main__':
    main()
