#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the plate camera's void, traced. The builder's void render (renders/plate_camera_void.png; the scorecard's
plate_camera_void_share is its share of pixels with alpha under 128) is a Cycles render; this traces the same camera
(Build/Source/data/matched_camera.json, as the builder sets it: 60 m up, its lens and shift, 344 x 192 pixels) with one ray through
each pixel's centre into every GLB of a kit (a mathutils BVH, no Blender scene), and counts the rays that hit nothing within 500 m.
Run on the kit before and the kit after; the pixels void in one kit and not the other are listed, with the plan point where each new
void ray leaves the roof's cover (the last point along it with the roof above it), and what each changed pixel's ray hits in the
other kit (the piece and the point, by piece), and how many of the new void rays hit nothing in the kit before with P01-NE taken out:
such a ray looks through a gap that was already open in the kit before, which P01-NE covered from this camera.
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
    def hits(kit, pxs):   # what each ray hits in a kit: the piece and the point, summarised by piece
        out = {}
        for nm in sorted(f[:-4] for f in os.listdir(kit) if f.startswith('P01-') and f.endswith('.glb')):
            B = load(kit, (nm,))
            for px, py in pxs:
                h = B.ray_cast(Vector(C), Vector(ray(px, py)), 500.0)
                if h[0] is not None and (px, py) not in out or (h[0] is not None and h[3] < out[(px, py)][1]): out[(px, py)] = (nm, h[3], list(h[0]))
        by = {}
        for (px, py), (nm, dist, q) in out.items():
            e = by.setdefault(nm, {'px': 0, 'x': [99, -99], 'y': [99, -99], 'z': [99, -99], 'distance_m': [999, -1]})
            e['px'] += 1
            for k_, v_ in zip('xyz', q): e[k_] = [round(min(e[k_][0], v_), 2), round(max(e[k_][1], v_), 2)]
            e['distance_m'] = [round(min(e['distance_m'][0], dist), 2), round(max(e['distance_m'][1], dist), 2)]
        return by
    new_hit_before, gone_hit_after = hits(kb, new), hits(ka, gone)
    names_b = sorted(f[:-4] for f in os.listdir(kb) if f.startswith('P01-') and f.endswith('.glb'))
    BBS = load(kb, tuple(n for n in names_b if n != 'P01-NE'))
    new_void_without_S = sum(1 for px, py in new if BBS.ray_cast(Vector(C), Vector(ray(px, py)), 500.0)[0] is None); del BBS
    roof = load(ka, ('P01-ROOF',)); leave = []
    for px, py in new:   # where each new void ray leaves the roof's cover: the last point along it with roof above it
        d = ray(px, py); last = None
        for t in np.arange(0.5, 120.0, 0.05):   # from the camera (in the room, 5.65 m up) outward
            p = C + t * d; u = roof.ray_cast(Vector((p[0], p[1], -1.0)), Vector((0, 0, 1)), 60.0)
            if u[0] is not None and u[0].z > p[2]: last = [round(float(v_), 2) for v_ in p] + [round(float(u[0].z), 2)]
        leave.append({'px': [px, py], 'leaves_the_roof_cover_at_x_y_z_and_roof_underside_there': last})
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'pixels': W * H, 'camera_m': [round(float(v_), 3) for v_ in C],
           'void_before': {'pixels': len(vb), 'share': round(len(vb) / (W * H), 5)}, 'void_after': {'pixels': len(va), 'share': round(len(va) / (W * H), 5)},
           'void_in_both': len(va & vb), 'void_only_after': len(new), 'void_only_before': len(gone),
           'only_after': leave, 'only_after_hit_in_the_kit_before_by_piece': new_hit_before,
           'only_after_void_in_the_kit_before_with_P01-NE_taken_out': new_void_without_S,
           'only_before_px': [list(p) for p in gone], 'only_before_hit_in_the_kit_after_by_piece': gone_hit_after}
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
