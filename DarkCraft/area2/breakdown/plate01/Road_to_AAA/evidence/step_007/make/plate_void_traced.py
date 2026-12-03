#!/usr/bin/env python3
"""Road step 7: the plate camera's void, traced. The builder's void render (renders/plate_camera_void.png; the scorecard's
plate_camera_void_share is its share of pixels with alpha under 128) is a Cycles render; this traces the same camera
(Build/Source/data/matched_camera.json, as the builder sets it: 60 m up, its lens and shift, 344 x 192 pixels) with one ray through
each pixel's centre into every GLB of a kit (a mathutils BVH, no Blender scene), and counts the rays that hit nothing within 500 m.
Run on the kit before and the kit after; the pixels void in one kit and not the other are listed, with the plan point where each new
void ray passes over the room's wall line at its height there (the last point along it under any roof).
    python3 plate_void_traced.py KIT_BEFORE KIT_AFTER OUT.json OUT.png"""
import json, os, sys
import numpy as np
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *(['..'] * 8)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB
import bpy  # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree
import importlib.util
for cand in (os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown', 'cam.py'), os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'cam.py')):
    if os.path.exists(cand):
        spec = importlib.util.spec_from_file_location('cam', cand); CAMLIB = importlib.util.module_from_spec(spec); spec.loader.exec_module(CAMLIB); break
MC = json.load(open(os.path.join(REPO, 'DarkCraft/area2/breakdown/plate01/Build/Source/data/matched_camera.json'))); bp = CAMLIB.blender_params(MC)
cols = [np.array(c_[:3], float) for c_ in bp['matrix_cols']]; C = cols[3].copy(); C[2] += 60.0; R = np.stack(cols[:3], 1); W, H = 344, 192


def load(kit, only=None):
    P_, F_, off = [], [], 0
    for f in sorted(os.listdir(kit)):
        if not (f.startswith('P01-') and f.endswith('.glb')) or (only and f[:-4] not in only): continue
        J, BIN = WT._glb(os.path.join(kit, f)); Ms = NB.world_matrices(J)
        for ni, nd in enumerate(J['nodes']):
            if 'mesh' not in nd: continue
            for pr in J['meshes'][nd['mesh']]['primitives']:
                if pr.get('mode', 4) != 4: continue
                P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
                P_.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); F_.append(WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3) + off); off += len(P)
    P, F = np.vstack(P_), np.vstack(F_); return BVHTree.FromPolygons([tuple(p) for p in P], F.tolist())


def ray(px, py):
    xn = (px + 0.5) / W - 0.5 + bp['shift_x']; yn = (0.5 - (py + 0.5) / H) * H / W + bp['shift_y']
    d = R @ np.array([xn * 36.0, yn * 36.0, -bp['lens']]); return d / np.linalg.norm(d)


def void(kit):
    B = load(kit); return {(px, py) for py in range(H) for px in range(W) if B.ray_cast(Vector(C), Vector(ray(px, py)), 500.0)[0] is None}


def main():
    kb, ka, dest, png = sys.argv[1:5]; vb, va = void(kb), void(ka); new, gone = sorted(va - vb), sorted(vb - va)
    roof = load(ka, ('P01-ROOF',)); leave = []
    for px, py in new:   # where each new void ray leaves the roof's cover: the last point along it with roof above it
        d = ray(px, py); last = None
        for t in np.arange(40.0, 120.0, 0.1):
            p = C + t * d; u = roof.ray_cast(Vector((p[0], p[1], -1.0)), Vector((0, 0, 1)), 60.0)
            if u[0] is not None and u[0].z > p[2]: last = [round(float(v_), 2) for v_ in p] + [round(float(u[0].z), 2)]
        leave.append({'px': [px, py], 'leaves_the_roof_cover_at_x_y_z_and_roof_underside_there': last})
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'pixels': W * H, 'camera_m': [round(float(v_), 3) for v_ in C],
           'void_before': {'pixels': len(vb), 'share': round(len(vb) / (W * H), 5)}, 'void_after': {'pixels': len(va), 'share': round(len(va) / (W * H), 5)},
           'void_in_both': len(va & vb), 'void_only_after': len(new), 'void_only_before': len(gone),
           'only_after': leave, 'only_before_px': [list(p) for p in gone]}
    json.dump(rep, open(dest, 'w'), indent=0)
    from PIL import Image
    im = np.full((H, W, 3), 255, np.uint8)
    for p in vb & va: im[p[1], p[0]] = (90, 90, 90)
    for p in gone: im[p[1], p[0]] = (40, 160, 60)
    for p in new: im[p[1], p[0]] = (220, 40, 40)
    Image.fromarray(im).resize((W * 3, H * 3), Image.NEAREST).save(png)
    print(json.dumps({k: v for k, v in rep.items() if k not in ('what', 'only_after', 'only_before_px')}))


if __name__ == '__main__':
    main()
