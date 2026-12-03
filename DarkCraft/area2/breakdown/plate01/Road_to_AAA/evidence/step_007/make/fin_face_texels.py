#!/usr/bin/env python3
"""Road step 7: how densely the texture is drawn on the fin's flat east face, against the rest of P01-S's wall (pure numpy).

The fin's east face is P01-S's triangles whose centroid lies east of x 15.15 and whose normal points east (its x part over 0.9):
the flat cut at x 15.21, the tile boundary. The rest of the wall is P01-S's other wall faces (normal within 30 degrees of level)
south of y 5.6. For each triangle, as texel_stretch.py measures it: the texture's scale along the face's horizontal and along its
vertical, in UV units per metre, times the base colour image's 4096 px: texels per metre each way. Reported per kit (before, after):
the triangles, their area and extent, and the area-weighted median texels per metre across and up, and their ratio (the vertical
stretch: 1 where a texel is drawn as tall as it is wide).
    python3 fin_face_texels.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import texel_stretch as TS
IMG_PX = 4096


def measure(glb):
    P, UV, F = TS.load(glb)
    A, B, C = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]; e1, e2 = B - A, C - A; n = np.cross(e1, e2); ar = 0.5 * np.linalg.norm(n, axis=1)
    nn = n / np.maximum(2 * ar[:, None], 1e-15); cen = (A + B + C) / 3
    du1, du2 = UV[F[:, 1]] - UV[F[:, 0]], UV[F[:, 2]] - UV[F[:, 0]]
    h = np.cross(nn, [0.0, 0.0, 1.0]); h /= np.maximum(np.linalg.norm(h, axis=1, keepdims=True), 1e-12)
    v = np.cross(h, nn); v *= np.sign(v[:, 2:3] + 1e-12); v /= np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-12)
    G = np.stack([np.einsum('ij,ij->i', e1, e1), np.einsum('ij,ij->i', e1, e2), np.einsum('ij,ij->i', e2, e2)], 1)
    det = G[:, 0] * G[:, 2] - G[:, 1] ** 2; det = np.where(np.abs(det) > 1e-20, det, 1.0)
    def uv_per_m(d):
        r1, r2 = np.einsum('ij,ij->i', e1, d), np.einsum('ij,ij->i', e2, d)
        a = (r1 * G[:, 2] - r2 * G[:, 1]) / det; b = (r2 * G[:, 0] - r1 * G[:, 1]) / det
        return np.linalg.norm(a[:, None] * du1 + b[:, None] * du2, axis=1)
    sh, sv = uv_per_m(h), uv_per_m(v); ok = (ar > 1e-8) & (sh > 1e-12) & (sv > 1e-12)
    face = ok & (cen[:, 0] > 15.15) & (nn[:, 0] > 0.9)
    rest = ok & (np.abs(nn[:, 2]) < 0.5) & ~face & (cen[:, 1] < 5.6)
    out = {}
    for name, s in (('the_fins_east_face', face), ('the_rest_of_the_wall_south_of_y_5_6', rest)):
        w = ar[s]
        def wq(x):
            o = np.argsort(x); cw = np.cumsum(w[o]) / w.sum(); return float(x[o][np.searchsorted(cw, 0.5)])
        out[name] = {'triangles': int(s.sum()), 'area_m2': round(float(w.sum()), 2),
                     'centroids_x_y_z_min_max': [np.round(cen[s].min(0), 2).tolist(), np.round(cen[s].max(0), 2).tolist()],
                     'texels_per_m_across_p50': round(wq(sh[s] * IMG_PX), 1), 'texels_per_m_up_p50': round(wq(sv[s] * IMG_PX), 1),
                     'vertical_stretch_p50': round(wq(sh[s] / sv[s]), 3)}
    return out


def main():
    kb, ka, dest = sys.argv[1:4]
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': measure(os.path.join(kb, 'P01-S.glb')), 'after': measure(os.path.join(ka, 'P01-S.glb'))}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: rep[k] for k in ('before', 'after')}))


if __name__ == '__main__':
    main()
