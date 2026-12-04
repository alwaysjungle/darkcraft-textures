#!/usr/bin/env python3
"""Road step 9: the views the passed steps were judged on, before and after this step. Step 5's close-ups for facets (C12, C18,
C19), and the plan's views for steps 6, 7 and 8 (P01-N: C02, C03, W25N; P01-S: W12S, W16S, W17S; P01-W: C19, C20), from the viewer's
colour captures (plate01_view_capture.js, 1280 x 720, JPEG q92), the kit before this step against the kit after.

Per view: the largest channel difference at any pixel, and how many pixels changed by more than 8 and by more than 24 levels (of 255;
frames_changed.json's measure; differences of a few levels are the JPEG encoder's). Every pixel changed by more than 24 is traced:
one ray through its centre (the viewer's camera, plate01_pinhole_trace.camera and .rays, from the near plane on, as frames_why.py
casts) into every GLB of each kit (a mathutils BVH): the piece it meets first in each kit, and whether it meets the same point in both
(within 1 cm). Reported per view by piece before -> after; and how many of those pixels see the wall of the step that named the view
(P01-N for step 6's views, P01-S for step 7's, P01-W for step 8's) in either kit.

OUT.jpg shows each view with a pixel changed by more than 24: the frame after, the changed pixels outlined in magenta (widened by
2 px to be seen); beside it, before | after, a crop of 160 x 120 px round them, drawn 3 times as large.
    python3 earlier_views_changed.py KIT_BEFORE KIT_AFTER CAP_BEFORE_STD CAP_AFTER_STD SHOTS.json OUT.json OUT.jpg"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from strata_in_view import load_kit, near_origin, T
import bpy  # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree

VIEWS = {'C12': (5, None), 'C18': (5, None), 'C19': (5, None), 'C02': (6, 'P01-N'), 'C03': (6, 'P01-N'), 'W25N': (6, 'P01-N'),
         'W12S': (7, 'P01-S'), 'W16S': (7, 'P01-S'), 'W17S': (7, 'P01-S'), 'C20': (8, 'P01-W')}
STEP8_ALSO = {'C19': 'P01-W'}   # C19 is step 5's close-up and step 8's view


def kit(kd):
    P, F, _, _, piece, names = load_kit(kd)
    return BVHTree.FromPolygons([tuple(p) for p in P], F.tolist(), epsilon=0.0), piece, names


def trace(K, cam, qx, qy):
    bvh, piece, names = K; D = T.rays(cam, qx, qy); out = []
    for d in D:
        h = bvh.ray_cast(Vector(near_origin(cam, d)), Vector(d), 200.0)
        out.append(None if h[2] is None else (names[piece[h[2]]], np.array(h[0])))
    return out


def main():
    kb, ka, cb_dir, ca_dir, shots_path, dest, dest_jpg = sys.argv[1:8]
    shots = {s['id']: s for s in json.load(open(shots_path))}; KB, KA = kit(kb), kit(ka); rep = {}; tiles = []
    for v, (step, wall) in VIEWS.items():
        a = np.asarray(Image.open(os.path.join(cb_dir, v + '.jpg')).convert('RGB')).astype(int)
        b = np.asarray(Image.open(os.path.join(ca_dir, v + '.jpg')).convert('RGB')).astype(int)
        diff = np.abs(a - b).max(2); ch = diff > 24
        rec = {'named_by_step': [step] + ([8] if v in STEP8_ALSO else []), 'largest_change_levels': int(diff.max()),
               'pixels_changed_over_8': int((diff > 8).sum()), 'pixels_changed_over_24': int(ch.sum())}
        walls = [w for w in (wall, STEP8_ALSO.get(v)) if w]
        if ch.any():
            qy, qx = np.nonzero(ch); cam = T.camera(shots[v]['pos'], shots[v]['at']); hb, ha = trace(KB, cam, qx, qy), trace(KA, cam, qx, qy)
            by = {}; same = 0; on_wall = 0
            for x, y in zip(hb, ha):
                key = f"{x[0] if x else 'nothing'} -> {y[0] if y else 'nothing'}"; by[key] = by.get(key, 0) + 1
                same += bool(x and y and float(np.linalg.norm(x[1] - y[1])) <= 0.01)
                on_wall += bool(walls) and ((x and x[0] in walls) or (y and y[0] in walls))
            P = np.array([y[1] for y in ha if y]) if any(ha) else np.zeros((0, 3))
            rec.update({'box_over_24_x0_y0_x1_y1': [int(qx.min()), int(qy.min()), int(qx.max()) + 1, int(qy.max()) + 1],
                        'piece_before_to_after': dict(sorted(by.items(), key=lambda t: -t[1])), 'same_point_in_both_kits': int(same),
                        'hit_points_after_extent_m': {k: [round(float(P[:, j].min()), 2), round(float(P[:, j].max()), 2)] for j, k in enumerate('xyz')} if len(P) else None})
            if walls: rec[f'of_them_seeing_{"_or_".join(walls)}_in_either_kit'] = int(on_wall)
            # the sheet: after with the changed pixels outlined, and a 3x crop before | after
            m = Image.fromarray((ch * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5)); edge = np.asarray(m) > 0
            img = b.astype(np.uint8).copy(); ring = edge & ~ch; img[ring] = (255, 0, 255)
            cx, cy = (qx.min() + qx.max()) // 2, (qy.min() + qy.max()) // 2; x0 = int(np.clip(cx - 80, 0, T.W - 160)); y0 = int(np.clip(cy - 60, 0, T.H - 120))
            crops = [Image.fromarray(f.astype(np.uint8)[y0:y0 + 120, x0:x0 + 160]).resize((480, 360), Image.NEAREST) for f in (a, b)]
            tiles.append((v, step, Image.fromarray(img).resize((640, 360)), crops, (x0, y0)))
        rep[v] = rec; print(v, json.dumps(rec), flush=True)
    out = {'what': __doc__.split('\n    python3')[0].strip(), 'views': rep}
    json.dump(out, open(dest, 'w'), indent=1)
    if tiles:
        S = Image.new('RGB', (640 + 2 * 480, 390 * len(tiles)), (16, 16, 16)); d = ImageDraw.Draw(S)
        for i, (v, step, full, crops, (x0, y0)) in enumerate(tiles):
            S.paste(full, (0, 390 * i + 30)); S.paste(crops[0], (640, 390 * i + 30)); S.paste(crops[1], (1120, 390 * i + 30))
            d.text((6, 390 * i + 8), f'{v} (step {step}): after, pixels changed by over 24 levels outlined in magenta', fill=(255, 255, 255))
            d.text((646, 390 * i + 8), f'before, x {x0}-{x0 + 160}, y {y0}-{y0 + 120}, 3x', fill=(255, 255, 255))
            d.text((1126, 390 * i + 8), 'after, the same crop', fill=(255, 255, 255))
        S.save(dest_jpg, quality=92)


if __name__ == '__main__':
    main()
