#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): which of the 144 audit views look at P01-NE, so the clay captures and the picture sheets take those views.

For each view (Road_to_AAA/audit/shots.json, the viewer's camera of plate01_pinhole_trace.py: 1280 x 720), a ray goes through the
centre of every 8th pixel in x and y (160 x 90 rays) into every GLB of each kit (a mathutils BVH, no Blender scene; strata_in_view.py's
load_kit). A view is taken when at least 1% of its rays see P01-NE first, in the kit before or the kit after. Reported per view: the
share of rays on P01-NE in each kit; and the list of views taken, ordered by the larger share.
Each ray starts at the viewer's near plane (plate01_pinhole_trace.NEAR, 0.05 m along the view axis), as the viewer draws and the
trace counts: a surface nearer than that is clipped. (P_R1's camera is 8 mm from a prop, which the viewer clips.)
    python3 ne_views.py KIT_BEFORE KIT_AFTER OUT.json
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
STEP, PIECE, MIN_SHARE = 8, 'P01-NE', 0.01
SHOTS = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Road_to_AAA', 'audit', 'shots.json')


def shares(kit_dir, shots):
    P, F, _, _, piece, names = load_kit(kit_dir); bvh = BVHTree.FromPolygons([tuple(p) for p in P], F.tolist()); k = names.index(PIECE)
    xs, ys = np.meshgrid(np.arange(STEP // 2, T.W, STEP), np.arange(STEP // 2, T.H, STEP)); out = {}
    for s in shots:
        cam = T.camera(s['pos'], s['at']); D = T.rays(cam, xs.ravel(), ys.ravel()); o = Vector(cam['pos']); n = 0
        for d in D.tolist():
            h = bvh.ray_cast(Vector(near_origin(cam, d)), Vector(d), 200.0)   # from the near plane on
            if h[2] is not None and piece[h[2]] == k: n += 1
        out[s['id']] = round(n / len(D), 4)
    return out


def main():
    kb, ka, dest = sys.argv[1:4]; shots = json.load(open(SHOTS)); B = shares(kb, shots); A = shares(ka, shots)
    views = {v: {'before': B[v], 'after': A[v]} for v in B}
    taken = sorted((v for v in views if max(views[v].values()) >= MIN_SHARE), key=lambda v: -max(views[v].values()))
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'min_share': MIN_SHARE, 'views_taken': taken, 'views': views}
    json.dump(rep, open(dest, 'w'), indent=1); print(len(taken), ','.join(taken))


if __name__ == '__main__':
    main()
