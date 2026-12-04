#!/usr/bin/env python3
"""Road step 8 (as step 7 made it): where the camera sees the back of a triangle, before and after this step.

The viewer (Map_Pieces/kit/viewer, three.js) draws every kit material single-sided, as glTF asks (no material sets doubleSided):
a triangle seen from behind is not drawn, and the pixel shows whatever lies behind it. The roof's bend turns some of the roof's
triangles over (folds_seen.py), so this counts, in every audit view, the pixels whose first surface is seen from behind.

For each of the 144 audit views (Road_to_AAA/audit/shots.json, the viewer's camera of plate01_pinhole_trace.py: 1280 x 720), a ray
goes through the centre of every 2nd pixel in x and y (640 x 360 rays) into every GLB of the kit (every primitive at its node
transform, in kit space; a mathutils BVH tree, no Blender scene), from the near plane (0.05 m) on. The first triangle it meets is seen
from behind when the ray runs along its normal (the normal from its winding, as glTF and the viewer take it). For each such ray, the
ray is followed on to the first triangle met from the front, which is what the viewer draws there: its piece and how far behind
the back face it lies; a ray that meets no front face within 200 m shows the empty background, which the captures' magenta masks
(sky_by_piece.py, plate01_pinhole_trace.py) already count.
Reported per kit and per view: the rays seen from behind, by piece (and for P01-ROOF those inside the box where the bend moved the
roof: the plan extent of the roof's moved positions, same_shape.json's P01-ROOF moved_plan_extent_m), and what shows through them:
the piece and the distance behind (p50, p95, max).
    python3 backfaces_in_view.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate01_pinhole_trace as T
from strata_in_view import load_kit
import bpy   # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree
STEP = 2
_ext = json.load(open(os.path.join(E, 'same_shape.json')))['pieces']['P01-ROOF']['moved_plan_extent_m']; BOX = (*_ext['x'], *_ext['y'])
SHOTS = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Road_to_AAA', 'audit', 'shots.json')


def run(kit_dir, shots):
    P, F, _, _, piece, names = load_kit(kit_dir)
    N = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])
    bvh = BVHTree.FromPolygons([tuple(p) for p in P], F.tolist(), epsilon=0.0)
    xs, ys = np.meshgrid(np.arange(0, T.W, STEP), np.arange(0, T.H, STEP)); xs, ys = xs.ravel(), ys.ravel()
    roof = names.index('P01-ROOF'); res = {}
    for s in shots:
        cam = T.camera(s['pos'], s['at']); D = T.rays(cam, xs, ys); o = np.asarray(cam['pos'], float); f = np.asarray(cam['f'], float)
        ORG = o + D * (T.NEAR / np.maximum(D @ f, 1e-6))[:, None]; back = []   # from the near plane on
        for org, d in zip(ORG.tolist(), D.tolist()):
            hit = bvh.ray_cast(Vector(org), Vector(d), 200.0)
            if hit[2] is None: continue
            n_ = N[hit[2]]
            if n_[0] * d[0] + n_[1] * d[1] + n_[2] * d[2] <= 0: continue   # seen from the front
            d = np.asarray(d); k = int(hit[2]); q = np.asarray(hit[0], float); behind = None; pc = q
            for _ in range(64):                                           # on to the first front face behind it
                h2 = bvh.ray_cast(Vector(pc + d * 1e-5), Vector(d), 200.0)
                if h2[2] is None: break
                if float(N[h2[2]] @ d) < 0: behind = (int(h2[2]), float(np.linalg.norm(np.asarray(h2[0]) - q))); break
                pc = np.asarray(h2[0], float)
            back.append((k, q, behind))
        r = {'rays': int(xs.size), 'seen_from_behind': len(back), 'by_piece': {}}
        for k, q, b in back:
            r['by_piece'][names[piece[k]]] = r['by_piece'].get(names[piece[k]], 0) + 1
        rb = [(k, q, b) for k, q, b in back if piece[k] == roof and BOX[0] <= q[0] <= BOX[1] and BOX[2] <= q[1] <= BOX[3]]
        r['P01-ROOF_in_the_bend_box'] = len(rb)
        shows = {}; gaps = []
        for k, q, b in back:
            if b is None: shows['the background'] = shows.get('the background', 0) + 1
            else: nm = names[piece[b[0]]]; shows[nm] = shows.get(nm, 0) + 1; gaps.append(b[1])
        r['what_shows_through_by_piece'] = shows
        r['distance_behind_m_p50_p95_max'] = [round(float(np.percentile(gaps, 50)), 3), round(float(np.percentile(gaps, 95)), 3), round(float(max(gaps)), 3)] if gaps else None
        r['roof_in_the_box_points_x_y_z_min_max'] = [np.round(np.min([q for _, q, _ in rb], 0), 2).tolist(), np.round(np.max([q for _, q, _ in rb], 0), 2).tolist()] if rb else None
        res[s['id']] = r
        if len(res) % 24 == 0: print(os.path.basename(kit_dir.rstrip('/')), len(res), 'views', sum(x['seen_from_behind'] for x in res.values()), 'seen from behind so far', flush=True)
    del bvh
    tot = {'rays': sum(r['rays'] for r in res.values()), 'seen_from_behind': sum(r['seen_from_behind'] for r in res.values()),
           'P01-ROOF_in_the_bend_box': sum(r['P01-ROOF_in_the_bend_box'] for r in res.values()), 'by_piece': {}, 'what_shows_through_by_piece': {}}
    for r in res.values():
        for key in ('by_piece', 'what_shows_through_by_piece'):
            for a, n in r[key].items(): tot[key][a] = tot[key].get(a, 0) + n
    tot['views_with_any'] = sum(1 for r in res.values() if r['seen_from_behind'])
    return {'total': tot, 'views': res}


def main():
    kb, ka, dest = sys.argv[1:4]; shots = json.load(open(SHOTS))
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': run(kb, shots), 'after': run(ka, shots)}
    ch = {v: [rep['before']['views'][v]['seen_from_behind'], rep['after']['views'][v]['seen_from_behind']] for v in rep['after']['views']
          if rep['before']['views'][v]['seen_from_behind'] != rep['after']['views'][v]['seen_from_behind']}
    rep['views_whose_count_changed_before_after'] = dict(sorted(ch.items(), key=lambda t: -(t[1][1] - t[1][0])))
    json.dump(rep, open(dest, 'w'), indent=1)
    for tag in ('before', 'after'): print(tag, json.dumps(rep[tag]['total']))
    print('changed', json.dumps(rep['views_whose_count_changed_before_after'])[:1500])


if __name__ == '__main__':
    main()
