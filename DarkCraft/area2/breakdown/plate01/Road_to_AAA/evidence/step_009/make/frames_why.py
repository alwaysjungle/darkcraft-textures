#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): why each frame changed. Only P01-NE and the roof moved in the GLBs, apart from what same_shape.json
lists besides (EVIDENCE.md says what that is). So a view's frame can change where it sees P01-NE or the moved part of the roof, where
what it sees changed piece, or where their light and shadow fall.

For each of the 144 audit views (Road_to_AAA/audit/shots.json, the viewer's camera of plate01_pinhole_trace.py: 1280 x 720), a ray
goes through the centre of every 4th pixel in x and y (320 x 180 rays) into every GLB of each kit (a mathutils BVH, no Blender
scene), from the viewer's near plane on (0.05 m along the view axis: the viewer clips anything nearer). Reported per view: the share of rays that see P01-NE, or P01-ROOF inside the box where the draw and the bends moved it (the plan extent
of the roof's moved positions, same_shape.json's P01-ROOF moved_plan_extent_m), in either kit (the union), and the share whose first piece differs between the kits; with frames_changed.json's share of
the frame changed by more than 24 levels, for comparison.
    python3 frames_why.py KIT_BEFORE KIT_AFTER FRAMES_CHANGED.json OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate01_pinhole_trace as T
from strata_in_view import load_kit, near_origin
import bpy   # noqa: F401
from mathutils import Vector
from mathutils.bvhtree import BVHTree
STEP = 4
_ext = json.load(open(os.path.join(E, 'same_shape.json')))['pieces']['P01-ROOF']['moved_plan_extent_m']; BOX = (*_ext['x'], *_ext['y'])
SHOTS = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Road_to_AAA', 'audit', 'shots.json')


def see(kit_dir, shots):
    P, F, _, _, piece, names = load_kit(kit_dir); bvh = BVHTree.FromPolygons([tuple(p) for p in P], F.tolist())
    s_, r_ = names.index('P01-NE'), names.index('P01-ROOF'); xs, ys = np.meshgrid(np.arange(0, T.W, STEP), np.arange(0, T.H, STEP)); out = {}
    for s in shots:
        cam = T.camera(s['pos'], s['at']); D = T.rays(cam, xs.ravel(), ys.ravel()); o = Vector(cam['pos'])
        pid = np.full(len(D), -1, np.int16); moved = np.zeros(len(D), bool)
        for i, d in enumerate(D.tolist()):
            h = bvh.ray_cast(Vector(near_origin(cam, d)), Vector(d), 200.0)   # from the near plane on
            if h[2] is None: continue
            pid[i] = piece[h[2]]
            moved[i] = pid[i] == s_ or (pid[i] == r_ and BOX[0] <= h[0].x <= BOX[1] and BOX[2] <= h[0].y <= BOX[3])
        out[s['id']] = (pid, moved)
    return out, names


def main():
    kb, ka, fcp, dest = sys.argv[1:5]; shots = json.load(open(SHOTS)); fc = json.load(open(fcp))['colour']
    B, names = see(kb, shots); A, _ = see(ka, shots); rep = {'what': __doc__.split('\n    python3')[0].strip(), 'views': {}}
    for s in shots:
        v = s['id']; (pb, mb), (pa, ma) = B[v], A[v]
        rep['views'][v] = {'share_on_P01-NE_or_the_moved_roof': round(float((mb | ma).mean()), 4), 'share_whose_piece_changed': round(float((pb != pa).mean()), 4),
                           'frame_changed_over_24': fc.get(v, {}).get('over_24')}
    V = rep['views']; big = [v for v in V if (V[v]['frame_changed_over_24'] or 0) >= 0.01]
    rep['views_changed_on_1_percent_or_more'] = len(big)
    rep['of_them_seeing_P01-NE_or_the_moved_roof_on_1_percent_or_more_of_rays'] = sorted(v for v in big if V[v]['share_on_P01-NE_or_the_moved_roof'] >= 0.01)
    rep['of_them_not'] = {v: V[v] for v in big if V[v]['share_on_P01-NE_or_the_moved_roof'] < 0.01}
    small = [v for v in V if (V[v]['frame_changed_over_24'] or 0) < 0.001]
    rep['views_changed_on_under_0_1_percent_that_see_P01-NE_or_the_moved_roof_on_1_percent_or_more'] = {v: V[v] for v in small if V[v]['share_on_P01-NE_or_the_moved_roof'] >= 0.01}
    json.dump(rep, open(dest, 'w'), indent=1)
    print(json.dumps({k: rep[k] for k in rep if k not in ('what', 'views')})[:3000])


if __name__ == '__main__':
    main()
