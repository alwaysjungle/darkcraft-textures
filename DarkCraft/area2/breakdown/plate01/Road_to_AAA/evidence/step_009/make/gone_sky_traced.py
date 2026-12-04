#!/usr/bin/env python3
"""Road step 9: the background pixels that are gone after this step, traced: what covers each of them now. A gone pixel is one that is
magenta in a kit-only capture of the kit before this step and not in the same view of the kit after (masks_144_before.npz,
masks_144_after.npz: the 144 audit views, plate01_view_capture.js with MAGENTA=1 KIT_ONLY=1). Each gone pixel's ray (the viewer's
camera through the pixel's centre: plate01_pinhole_trace.camera and .rays) is cast into every GLB of the kit after (a mathutils BVH, no
Blender scene), from the viewer's near plane on (0.05 m along the view axis: the viewer clips anything nearer): the piece it hits first,
the point and the distance. The capture's pixels are anti-aliased (antialias: true), so a surface's edge over part of a pixel stops it
being magenta while the ray through its centre misses; for each pixel whose centre ray hits nothing, 16 more rays (a 4 x 4 grid inside
the pixel) are cast, and the pixel is counted by how many of the 16 hit, and by the piece the first of them hits.
Reported per view and in total: the gone pixels; the piece now hit through their centres, with the extent of the hit points and the
distance; and those whose centre ray hits nothing, by the piece on part of the pixel.
    python3 gone_sky_traced.py KIT_AFTER MASKS_BEFORE.npz MASKS_AFTER.npz SHOTS.json OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T
import bpy  # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree


def bvh(K):
    n = len(K['A']); P = np.vstack([K['A'], K['B'], K['C']]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
    return BVHTree.FromPolygons([tuple(p) for p in P], F.tolist(), epsilon=0.0)


def ext(X):
    return {'x': [round(float(X[:, 0].min()), 2), round(float(X[:, 0].max()), 2)], 'y': [round(float(X[:, 1].min()), 2), round(float(X[:, 1].max()), 2)],
            'z': [round(float(X[:, 2].min()), 2), round(float(X[:, 2].max()), 2)]}


def main():
    ka, mb_path, ma_path, shots_path, dest = sys.argv[1:6]
    shots = {s['id']: s for s in json.load(open(shots_path))}; ids = sorted(shots)
    MB, MA = T.masks(mb_path, ids), T.masks(ma_path, ids)
    KA = T.load_kit(ka); BA = bvh(KA); views = {}; tot = {}; tot_sub = {}
    for v in ids:
        if v not in MB or v not in MA: continue
        gone = MB[v] & ~MA[v]
        if not gone.any(): continue
        qy, qx = np.nonzero(gone); cam = T.camera(shots[v]['pos'], shots[v]['at']); D = T.rays(cam, qx, qy); o = cam['pos']
        ON = o[None] + D * (T.NEAR / np.maximum(D @ cam['f'], 1e-6))[:, None]
        hit = []
        for d, on in zip(D, ON):
            h = BA.ray_cast(Vector(on), Vector(d), 500.0)
            hit.append((KA['names'][KA['piece'][h[2]]], h[0][0], h[0][1], h[0][2], h[3] + float(np.linalg.norm(on - o))) if h[0] is not None else ('nothing', np.nan, np.nan, np.nan, np.nan))
        pa = np.array([r[0] for r in hit]); XA = np.array([r[1:4] for r in hit], float); dist = np.array([r[4] for r in hit], float); sub = {}
        for i in np.nonzero(pa == 'nothing')[0]:
            g = (np.arange(4) + 0.5) / 4 - 0.5; gx, gy = np.meshgrid(g, g); DS = T.rays(cam, qx[i] + gx.ravel(), qy[i] + gy.ravel())
            OS = o[None] + DS * (T.NEAR / np.maximum(DS @ cam['f'], 1e-6))[:, None]
            hs = [BA.ray_cast(Vector(a), Vector(b), 500.0) for a, b in zip(OS, DS)]; n_hit = sum(h[0] is not None for h in hs)
            first = next((KA['names'][KA['piece'][h[2]]] for h in hs if h[0] is not None), 'none')
            k = 'none of the 16' if n_hit == 0 else f'{n_hit} of 16'; sub.setdefault(first, {}).setdefault(k, 0); sub[first][k] += 1
            tot_sub[first] = tot_sub.get(first, 0) + 1
        rec = {'gone_px': int(gone.sum()),
               'hit_after_through_the_centre': {p_: {'px': int((pa == p_).sum()), **(ext(XA[pa == p_]) if p_ != 'nothing' else {}),
                                                     'distance_m_min_max': [round(float(np.nanmin(dist[pa == p_])), 2), round(float(np.nanmax(dist[pa == p_])), 2)] if p_ != 'nothing' else None}
                                                for p_ in sorted(set(pa))},
               'hit_nothing_through_the_centre_by_the_piece_on_part_of_the_pixel_and_sub_rays_that_hit': sub}
        for p_ in set(pa): tot[p_] = tot.get(p_, 0) + int((pa == p_).sum())
        views[v] = rec; print(v, json.dumps(rec), flush=True)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'views_with_gone_px': len(views), 'gone_px': int(sum(r['gone_px'] for r in views.values())),
           'hit_after_through_the_centre_by_piece_px': dict(sorted(tot.items())), 'hit_nothing_through_the_centre_by_the_piece_on_part_of_the_pixel': dict(sorted(tot_sub.items())),
           'views': views}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in rep.items() if k not in ('views', 'what')}))


if __name__ == '__main__':
    main()
