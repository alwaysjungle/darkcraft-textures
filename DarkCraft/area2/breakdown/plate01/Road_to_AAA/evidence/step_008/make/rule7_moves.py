#!/usr/bin/env python3
"""Road step 8: what rule 7 (the let-back held inside P01-W's back face) changed, against the step's first build. The roof GLBs of the two
builds (the first, commit 3411216, and the kit as kept) are read with every primitive at its node transform, in kit space (Z up), and
their distinct vertex positions (rounded to 1 micrometre) are matched: a position of one build with no position of the other within
0.1 mm is one that moved. Reported for each build: how many, and their x, y and z extent; and for each moved position of the kit as kept,
its x less the x of the first build's moved position nearest to it in y and z (how far east, into the wall, rule 7 put it).
    git show 3411216:DarkCraft/area2/breakdown/plate01/Map_Pieces/kit/P01-ROOF.glb > first_build_roof.glb
    python3 rule7_moves.py first_build_roof.glb KA/P01-ROOF.glb OUT.json"""
import json, os, sys
import numpy as np
from scipy.spatial import cKDTree
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB


def load(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps = []
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
            Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1))
    return np.unique(np.round(np.vstack(Ps), 6), axis=0)


def main():
    first, kept, dest = sys.argv[1:4]
    A, B = load(first), load(kept); dA = cKDTree(B).query(A)[0]; dB = cKDTree(A).query(B)[0]
    ext = lambda Q: {a: [round(float(Q[:, k].min()), 3), round(float(Q[:, k].max()), 3)] for k, a in enumerate('xyz')}
    rep = {'what': __doc__.split('\n    git show')[0].strip(), 'distinct_positions': [int(len(A)), int(len(B))]}
    for lab, P, d in (('moved_first_build', A, dA), ('moved_kept', B, dB)):
        m = d > 1e-4; rep[lab] = {'positions': int(m.sum()), **(ext(P[m]) if m.any() else {})}
    mA, mB = A[dA > 1e-4], B[dB > 1e-4]
    if len(mA) and len(mB):
        t = cKDTree(mA[:, 1:]).query(mB[:, 1:])[1]; dx = mB[:, 0] - mA[t, 0]
        rep['kept_x_less_first_build_x_m_p5_p50_max'] = [round(float(v), 3) for v in np.percentile(dx, [5, 50, 100])]
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps(rep, indent=1))


if __name__ == '__main__':
    main()
