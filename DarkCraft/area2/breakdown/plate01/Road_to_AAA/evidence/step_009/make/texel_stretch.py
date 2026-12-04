#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): how much a piece's texture is stretched up its walls, against its source model.

For every triangle of the piece (its GLB's POSITION and TEXCOORD_0, every primitive at its node transform, turned to kit space, Z up)
the map from texture space to the surface is linear: two edge vectors in metres against the same two edges in UV. On the wall faces
(triangles whose normal is within 30 degrees of level), the texture's scale is taken along the face's horizontal (normal x up) and
along its vertical (the up direction kept in the face): UV units per metre each way. Their ratio, horizontal over vertical, is the
texture's vertical stretch: 1 where a texel is as tall as it is wide, 2 where the texture is drawn twice as tall as wide. The area-
weighted median over the wall faces is reported for the piece as the kit has it and for its source model as generated (the same
measure on tripo_in's GLB, Z up as the kit builder imports it), and their ratio: how much the kit stretches the source's strata.

    python3 texel_stretch.py KIT_DIR PIECE [SOURCE_GLB]  ->  JSON on stdout
"""
import json, math, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB


def load(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Us, Fs, off = [], [], [], 0
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            if 'TEXCOORD_0' not in pr['attributes']: continue
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
            Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Us.append(WT._acc(J, BIN, pr['attributes']['TEXCOORD_0']).astype(np.float64))
            Fs.append(WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3) + off); off += len(P)
    return np.vstack(Ps), np.vstack(Us), np.vstack(Fs)


def stretch(P, UV, F):
    A, B, C = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]; e1, e2 = B - A, C - A; n = np.cross(e1, e2); ar = 0.5 * np.linalg.norm(n, axis=1)
    nn = n / np.maximum(2 * ar[:, None], 1e-15); wall = (np.abs(nn[:, 2]) < math.sin(math.radians(30))) & (ar > 1e-10)
    du1, du2 = UV[F[:, 1]] - UV[F[:, 0]], UV[F[:, 2]] - UV[F[:, 0]]
    h = np.cross(nn, [0.0, 0.0, 1.0]); h /= np.maximum(np.linalg.norm(h, axis=1, keepdims=True), 1e-12)   # the face's horizontal
    v = np.cross(h, nn); v *= np.sign(v[:, 2:3] + 1e-12); v /= np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-12)   # its vertical, pointing up
    # a direction d in the face is d = a e1 + b e2; its UV step is a du1 + b du2. Solve (a, b) by least squares in the face's own 2-D basis.
    def uv_per_m(d):
        G = np.stack([np.einsum('ij,ij->i', e1, e1), np.einsum('ij,ij->i', e1, e2), np.einsum('ij,ij->i', e2, e2)], 1)
        r1, r2 = np.einsum('ij,ij->i', e1, d), np.einsum('ij,ij->i', e2, d); det = G[:, 0] * G[:, 2] - G[:, 1] ** 2; ok = np.abs(det) > 1e-20; det = np.where(ok, det, 1.0)
        a = (r1 * G[:, 2] - r2 * G[:, 1]) / det; b = (r2 * G[:, 0] - r1 * G[:, 1]) / det
        return np.linalg.norm(a[:, None] * du1 + b[:, None] * du2, axis=1), ok
    sh, ok1 = uv_per_m(h); sv, ok2 = uv_per_m(v); good = wall & ok1 & ok2 & (sv > 1e-12) & (sh > 1e-12)
    r = sh[good] / sv[good]; w = ar[good]; o = np.argsort(r); cw = np.cumsum(w[o]) / w.sum()
    q = lambda p: float(r[o][np.searchsorted(cw, p)])
    return {'wall_faces': int(good.sum()), 'wall_area_m2': round(float(w.sum()), 2), 'vertical_stretch_area_weighted_p25_p50_p75': [round(q(0.25), 3), round(q(0.5), 3), round(q(0.75), 3)]}


if __name__ == '__main__':
    kit_dir, pid = sys.argv[1:3]; kj = json.load(open(os.path.join(kit_dir, 'kit.json')))['pieces'][pid]
    src = sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(kit_dir), kj['source_glb'])
    s_kit = stretch(*load(os.path.join(kit_dir, pid + '.glb'))); s_src = stretch(*load(src))
    out = {'piece': pid, 'scale_xyz': kj['scale_xyz'], 'kit': s_kit, 'source': s_src, 'source_glb': os.path.relpath(src, REPO),
           'kit_over_source_p50': round(s_kit['vertical_stretch_area_weighted_p25_p50_p75'][1] / s_src['vertical_stretch_area_weighted_p25_p50_p75'][1], 3)}
    print(json.dumps(out))
