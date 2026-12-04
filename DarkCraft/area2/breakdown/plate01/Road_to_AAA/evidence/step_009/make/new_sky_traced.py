#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the background pixels that are new after this step, traced. A new pixel is one that is magenta in a kit-only capture
of the kit after this step and not in the same view of the kit before (masks_144_before.npz, masks_144_after.npz: the 144 audit views,
plate01_view_capture.js with MAGENTA=1 KIT_ONLY=1). Each new pixel's ray (the viewer's camera through the pixel's centre:
plate01_pinhole_trace.camera and .rays) is cast into every GLB of each kit (a mathutils BVH, no Blender scene), from the viewer's
near plane on (0.05 m along the view axis: the viewer clips anything nearer):
- in the kit before: what it hit there (the piece, the point and the distance): the surface that covered the pixel before;
- in the kit after: whether it hits anything (the capture's pixels are anti-aliased, so a pixel on a surface's edge can be magenta while
  the ray through its centre hits), and, by make/sky_by_piece.py's own rule, where it leaves the room: the point where it crosses the
  plan outline, given to P01-ROOF when it crosses above the roof's underside there, else to the piece of the nearest rim sample of the
  kit's leak test (leaks_after.json);
- in the kit before with P01-NE taken out: whether it hits anything. A ray that hits nothing there looks through a gap that was
  already open in the kit before, which P01-NE covered from that camera.
A pixel whose ray through its centre hits nothing in the kit before was not magenta there all the same. The viewer draws with
multisampling (antialias: true), so a surface's edge that covers part of a pixel and misses its centre still tints it. For each such
pixel, 16 more rays (a 4 x 4 grid inside the pixel) are cast into the kit before, and the pixels are counted by how many of the 16 hit
a surface, and by the piece the first of them hits.
Reported per view and in total: the new pixels; what they hit before, by piece, with the extent of the hit points; and where they leave
after, by piece, with the extent of the crossing points; and how many get out in the kit before without P01-NE.
    python3 new_sky_traced.py KIT_BEFORE KIT_AFTER MASKS_BEFORE.npz MASKS_AFTER.npz SHOTS.json LEAKS_AFTER.json OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate01_pinhole_trace as T
import sky_by_piece as SB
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
    kb, ka, mb_path, ma_path, shots_path, leaks_path, dest = sys.argv[1:8]
    shots = {s['id']: s for s in json.load(open(shots_path))}; ids = sorted(shots)
    MB, MA = T.masks(mb_path, ids), T.masks(ma_path, ids)
    KB, KA = T.load_kit(kb), T.load_kit(ka); BB, BA = bvh(KB), bvh(KA)
    keep = KB['piece'] != KB['names'].index('P01-NE'); BBS = bvh({k: KB[k][keep] for k in ('A', 'B', 'C')}); nos = []
    R = SB.roof_underside(KA); rim = json.load(open(leaks_path))['rim']['samples']; RXY = np.array([(r['x'], r['y']) for r in rim]); RP = np.array([r['piece'] for r in rim])
    O = np.array(SB.MP.O, float); views = {}; allb, alla = [], []
    for v in ids:
        if v not in MB or v not in MA: continue
        new = MA[v] & ~MB[v]
        if not new.any(): continue
        qy, qx = np.nonzero(new); cam = T.camera(shots[v]['pos'], shots[v]['at']); D = T.rays(cam, qx, qy); o = cam['pos']
        hb, ha = [], []
        ON = o[None] + D * (T.NEAR / np.maximum(D @ cam['f'], 1e-6))[:, None]   # each ray from the viewer's near plane on
        for d, on in zip(D, ON):
            h = BB.ray_cast(Vector(on), Vector(d), 500.0); hb.append((KB['names'][KB['piece'][h[2]]], h[0][0], h[0][1], h[0][2], h[3] + float(np.linalg.norm(on - o))) if h[0] is not None else ('nothing', np.nan, np.nan, np.nan, np.nan))
            g = BA.ray_cast(Vector(on), Vector(d), 500.0); ha.append(KA['names'][KA['piece'][g[2]]] if g[0] is not None else 'nothing')
            nos.append(BBS.ray_cast(Vector(on), Vector(d), 500.0)[0] is None)
        t = SB.outline_crossing(o, D, O); X = o[None] + np.where(np.isfinite(t), t, 0)[:, None] * D
        u = SB.under_at(R, X[:, 0], X[:, 1]); below = np.isfinite(t) & (np.isnan(u) | (X[:, 2] < u))
        near = np.argmin(np.hypot(RXY[None, :, 0] - X[:, None, 0], RXY[None, :, 1] - X[:, None, 1]), axis=1)
        who = np.where(below, RP[near], np.where(np.isfinite(t), 'P01-ROOF', 'no crossing')); ha = np.array(ha)
        pb = np.array([r[0] for r in hb]); XB = np.array([r[1:4] for r in hb], float); dist = np.array([r[4] for r in hb], float)
        out_bs = int(np.sum(nos[-len(D):]))
        sub = {}
        for i in np.nonzero(pb == 'nothing')[0]:
            g = (np.arange(4) + 0.5) / 4 - 0.5; gx, gy = np.meshgrid(g, g); DS = T.rays(cam, qx[i] + gx.ravel(), qy[i] + gy.ravel())
            OS = o[None] + DS * (T.NEAR / np.maximum(DS @ cam['f'], 1e-6))[:, None]
            hs = [BB.ray_cast(Vector(a), Vector(b), 500.0) for a, b in zip(OS, DS)]; n_hit = sum(h[0] is not None for h in hs)
            first = next((KB['names'][KB['piece'][h[2]]] for h in hs if h[0] is not None), 'none')
            k = 'none of the 16' if n_hit == 0 else f'{n_hit} of 16'; sub.setdefault(first, {}).setdefault(k, 0); sub[first][k] += 1
        rec = {'new_px': int(new.sum()), 'rays_through_their_centres_that_hit_a_surface_in_the_kit_after': int((ha != 'nothing').sum()),
               'rays_that_hit_nothing_in_the_kit_before_with_P01-NE_taken_out': out_bs,
               'hit_before': {p_: {'px': int((pb == p_).sum()), **(ext(XB[pb == p_]) if p_ != 'nothing' else {}),
                                   'distance_m_min_max': [round(float(np.nanmin(dist[pb == p_])), 2), round(float(np.nanmax(dist[pb == p_])), 2)] if p_ != 'nothing' else None}
                              for p_ in sorted(set(pb))},
               'hit_nothing_before_through_the_centre_by_the_piece_on_part_of_the_pixel_and_sub_rays_that_hit': sub,
               'leave_after_by_sky_by_piece_rule': {p_: {'px': int((who == p_).sum()), **(ext(X[(who == p_) & np.isfinite(t)]) if ((who == p_) & np.isfinite(t)).any() else {})}
                                                    for p_ in sorted(set(who))}}
        views[v] = rec; allb.append(pb); alla.append(who); print(v, json.dumps(rec), flush=True)
    pb = np.concatenate(allb) if allb else np.array([]); who = np.concatenate(alla) if alla else np.array([])
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'views_with_new_px': len(views), 'new_px': int(sum(r['new_px'] for r in views.values())),
           'hit_before_by_piece_px': {p_: int((pb == p_).sum()) for p_ in sorted(set(pb))}, 'leave_after_by_piece_px': {p_: int((who == p_).sum()) for p_ in sorted(set(who))},
           'rays_that_hit_nothing_in_the_kit_before_with_P01-NE_taken_out': int(sum(nos)),
           'hit_nothing_before_through_the_centre_by_the_piece_on_part_of_the_pixel': {},
           'views': views}
    for r in views.values():
        for p_, c in r['hit_nothing_before_through_the_centre_by_the_piece_on_part_of_the_pixel_and_sub_rays_that_hit'].items():
            t_ = rep['hit_nothing_before_through_the_centre_by_the_piece_on_part_of_the_pixel']; t_[p_] = t_.get(p_, 0) + sum(c.values())
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in rep.items() if k not in ('views', 'what')}))


if __name__ == '__main__':
    main()
