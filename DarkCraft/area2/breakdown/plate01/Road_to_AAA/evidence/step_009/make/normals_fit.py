#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): do the shading normals of the pieces this step reshaped fit their new surfaces?

P01-NE's height is scaled (the export applies the scale to its positions) and the roof's rim is drawn and bent, and the builder shades each
piece on its shape in kit space (step 5's smoothing: plate01_creases.py), so their NORMAL attributes differ from the kit before
(same_shape.json, other_data). This measures, per piece and kit, how well each triangle corner's shading normal fits its triangle: the normal as the
viewer draws it (the NORMAL attribute through the inverse transpose of the node's world matrix, then normalised, in kit space)
against the triangle's own normal in kit space (from its three corners). Reported over every corner of every primitive: the angle
between them, p50, p90 and p99, the share over 60 degrees and the share over 90 degrees (a normal facing away from its triangle).
Equal figures before and after: the normals were made for the shape they are drawn on. For P01-NE it also gives the same angles
for the normals of the kit before drawn on the shape after (each triangle corner's old normal kept, the triangles matched in file
order), to show what the recompute changed.
    python3 normals_fit.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB
K = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)  # GLB (Y up) to kit (X, -Z, Y)


def corners(path, normals_from=None):
    """Per triangle corner, in kit space: the triangle's own unit normal and the drawn shading normal. normals_from: another GLB
    of the same piece whose NORMAL attributes (same primitives, same vertex counts) are drawn instead."""
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); FN, SN = [], []
    if normals_from: J2, BIN2 = WT._glb(normals_from)
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        M = Ms[ni][:3, :3]; NM = np.linalg.inv(M).T
        for pi, pr in enumerate(J['meshes'][nd['mesh']]['primitives']):
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64) @ M.T @ K.T
            F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
            if normals_from:  # the other GLB's normal at each triangle corner, the triangles in file order (the export keeps it)
                pr2 = J2['meshes'][nd['mesh']]['primitives'][pi]; F2 = WT._acc(J2, BIN2, pr2['indices']).ravel().astype(np.int64).reshape(-1, 3)
                if len(F2) != len(F): return None
                C = WT._acc(J2, BIN2, pr2['attributes']['NORMAL']).astype(np.float64)[F2.ravel()]
            else: C = WT._acc(J, BIN, pr['attributes']['NORMAL']).astype(np.float64)[F.ravel()]
            C = C @ NM.T @ K.T; C /= np.linalg.norm(C, axis=1, keepdims=True)
            fn = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]]); ln = np.linalg.norm(fn, axis=1); ok = ln > 1e-12
            fn = fn[ok] / ln[ok, None]; keep = np.repeat(ok, 3)
            FN.append(np.repeat(fn, 3, axis=0)); SN.append(C[keep])
    return np.vstack(FN), np.vstack(SN)


def stats(c):
    if c is None: return None
    fn, sn = c; a = np.degrees(np.arccos(np.clip((fn * sn).sum(1), -1, 1)))
    return {'corners': int(len(a)), 'angle_deg_p50_p90_p99': [round(float(v), 2) for v in np.percentile(a, [50, 90, 99])],
            'share_over_60_deg': round(float((a > 60).mean()), 5), 'share_over_90_deg': round(float((a > 90).mean()), 6)}


def main():
    kb, ka, dest = sys.argv[1:4]; rep = {'what': __doc__.split('\n    python3')[0].strip(), 'pieces': {}}
    for p in ('P01-NE', 'P01-ROOF'):
        r = {'before': stats(corners(os.path.join(kb, p + '.glb'))), 'after': stats(corners(os.path.join(ka, p + '.glb')))}
        if p == 'P01-NE':
            r['normals_before_drawn_on_the_shape_after'] = stats(corners(os.path.join(ka, p + '.glb'), normals_from=os.path.join(kb, p + '.glb'))) \
                or 'not comparable: the triangle counts differ'
        rep['pieces'][p] = r; print(p, json.dumps(r))
    json.dump(rep, open(dest, 'w'), indent=1)


if __name__ == '__main__':
    main()
