#!/usr/bin/env python3
"""Road step 9: the audit views that never see P01-NE or the moved roof (frames_why.json: none of their rays meets either, in either
kit) and yet changed by more than 24 levels on some pixels. What lies under those pixels: the viewer's sky lights.

The viewer (Map_Pieces/kit/viewer/index.html, placeSky) hangs its daylight from kit.json's sky_hole and heap_centre: a narrow sun spot
(angle 0.13 rad) on the line from the heap (heap_centre, 0.8 m up) through the hole's top (sky_hole x, y, top), placed 6 m beyond the
top and aimed at the heap; a broad sky spot (angle 0.62 rad) 0.6 m above the top, aimed straight down; both cast shadows (2048 px
maps, PCF soft). Two additive beam cones run from the heap to the top (open-ended frusta: radius sky_hole r x 0.75 at the top and
1.5 m at the heap, and r x 1.05 and 2.3 m). The builder sets sky_hole top from the roof (plate01_tripo_kit.find_hole: the highest roof
vertex within the hole's radius plus 1.5 m of its centre), so a roof that changes near the hole moves the sun, the sky spot and the
beams, and changes the shadows of the hole's shell.

For each such view: the pixels whose largest channel difference between the colour captures before and after is over 24 levels
(the same measure as frames_changed.json), and, as a control, every 4th pixel of the frame in x and y. Each pixel's ray (the
viewer's camera, plate01_pinhole_trace.camera and .rays, from the near plane 0.05 m on) is cast into every GLB of the kit after (a
mathutils BVH; these views see the same surfaces in both kits); for its hit point and each kit's lights (from that kit's kit.json):
  - in a beam: the camera ray passes inside either beam cone before its hit point (sampled every 2 cm), in either kit;
  - lit by the sun or the sky spot: the point is inside the spot's cone and a ray from it to the light meets nothing (that kit's
    GLBs, all of which cast shadows in the viewer), in either kit; and whether that changes between the kits;
  - in a spot's cone but shadowed in both kits;
  - none of these.
Reported per view and in total, for the changed pixels and the control. Also every one of these views' largest change, and how many
of the other views that never see P01-NE or the moved roof changed at all.
    python3 never_views_light.py KIT_BEFORE KIT_AFTER CAP_BEFORE_STD CAP_AFTER_STD SHOTS.json FRAMES_WHY.json FRAMES_CHANGED.json OUT.json"""
import json, os, sys
import numpy as np, cv2
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T
import bpy  # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree


def bvh(K):
    n = len(K['A']); P = np.vstack([K['A'], K['B'], K['C']]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
    return BVHTree.FromPolygons([tuple(p) for p in P], F.tolist(), epsilon=0.0)


def lights(kd):
    k = json.load(open(os.path.join(kd, 'kit.json'))); h, hp = k['sky_hole'], k['heap_centre']
    top = np.array([h['x'], h['y'], h['top']], float); heap = np.array([hp['x'], hp['y'], 0.8]); L = np.linalg.norm(top - heap); d = (top - heap) / L
    sun = {'pos': heap + d * (L + 6.0), 'aim': heap, 'angle': 0.13}
    sky = {'pos': np.array([h['x'], h['y'], h['top'] + 0.6]), 'aim': np.array([h['x'], h['y'], 0.0]), 'angle': 0.62}
    beams = [(heap, top, 1.5, h['r'] * 0.75), (heap, top, 2.3, h['r'] * 1.05)]   # (bottom, top, radius at the heap, radius at the top)
    return {'top_m': h['top'], 'sun': sun, 'sky': sky, 'beams': beams}


def in_cone(P, s):
    a = s['aim'] - s['pos']; a = a / np.linalg.norm(a); v = P - s['pos']; v = v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-9)
    return (v @ a) >= np.cos(s['angle'])


def lit(B, P, N, s, inside):
    out = np.zeros(len(P), bool)
    for i in np.flatnonzero(inside):
        to = s['pos'] - P[i]; dist = float(np.linalg.norm(to)); d = to / dist; o = P[i] + d * 1e-3 + N[i] * 1e-3
        h = B.ray_cast(Vector(o), Vector(d), dist - 2e-3); out[i] = h[0] is None
    return out


def in_beam(O, D, t_hit, beams):
    out = np.zeros(len(O), bool)
    for b0, b1, r0, r1 in beams:
        ax = b1 - b0; Lb = np.linalg.norm(ax); ax = ax / Lb
        for i in np.flatnonzero(~out):
            t = np.arange(0.0, min(t_hit[i], 80.0), 0.02); X = O[i] + D[i] * t[:, None]; s = (X - b0) @ ax
            ok = (s >= 0) & (s <= Lb); r = np.linalg.norm((X - b0) - s[:, None] * ax, axis=1)
            out[i] = bool((ok & (r <= r0 + (r1 - r0) * s / Lb)).any())
    return out


def classify(B, BB, cam, qx, qy, LB, LA):
    D = T.rays(cam, qx, qy); o = cam['pos']; O = o[None] + D * (T.NEAR / np.maximum(D @ cam['f'], 1e-6))[:, None]
    P = np.full((len(D), 3), np.nan); N = np.zeros((len(D), 3)); th = np.full(len(D), 80.0); hit = np.zeros(len(D), bool)
    for i, (a, d) in enumerate(zip(O, D)):
        h = B.ray_cast(Vector(a), Vector(d), 500.0)
        if h[0] is not None: P[i] = tuple(h[0]); N[i] = tuple(h[1]); th[i] = h[3]; hit[i] = True
    beam = in_beam(O, D, th, LB['beams']) | in_beam(O, D, th, LA['beams'])
    rec = {'pixels': int(len(D)), 'hit_nothing': int((~hit).sum()), 'seen_through_a_beam': int(beam.sum())}
    lit_any = np.zeros(len(D), bool); cone_any = np.zeros(len(D), bool)
    for nm in ('sun', 'sky'):
        cb, ca = np.zeros(len(D), bool), np.zeros(len(D), bool); cb[hit] = in_cone(P[hit], LB[nm]); ca[hit] = in_cone(P[hit], LA[nm])
        lb_, la_ = lit(BB, P, N, LB[nm], cb), lit(B, P, N, LA[nm], ca)
        rec[f'lit_by_the_{nm}_before_after'] = [int(lb_.sum()), int(la_.sum())]; rec[f'lit_by_the_{nm}_in_one_kit_only'] = int((lb_ != la_).sum())
        rec[f'in_the_{nm}_cone_and_shadowed_in_both'] = int(((cb | ca) & ~lb_ & ~la_).sum())
        lit_any |= lb_ | la_; cone_any |= cb | ca
    rec['lit_by_a_sky_light_in_either_kit'] = int(lit_any.sum()); rec['in_a_spot_cone_but_shadowed_in_both'] = int((cone_any & ~lit_any).sum())
    rec['in_a_beam_or_lit_by_a_sky_light'] = int((beam | lit_any).sum()); rec['in_a_beam_or_a_spot_cone'] = int((beam | cone_any).sum())
    rec['none_of_these'] = int((~beam & ~cone_any).sum())
    if hit.any(): rec['hit_points_extent_m'] = {k: [round(float(np.nanmin(P[:, j])), 2), round(float(np.nanmax(P[:, j])), 2)] for j, k in enumerate('xyz')}
    return rec


def main():
    kb, ka, cb_dir, ca_dir, shots_path, fw, fc, dest = sys.argv[1:9]
    shots = {s['id']: s for s in json.load(open(shots_path))}; W_ = json.load(open(fw))['views']; C_ = json.load(open(fc))['colour']
    never = sorted(v for v, r in W_.items() if r['share_on_P01-NE_or_the_moved_roof'] == 0)
    LB, LA = lights(kb), lights(ka); KA, KB = T.load_kit(ka), T.load_kit(kb); BA, BB = bvh(KA), bvh(KB); views = {}; tot = {}
    for v in never:
        a = cv2.imread(os.path.join(cb_dir, v + '.jpg')).astype(int); b = cv2.imread(os.path.join(ca_dir, v + '.jpg')).astype(int)
        diff = np.abs(a - b).max(2); ch = diff > 24
        if not ch.any(): continue
        cam = T.camera(shots[v]['pos'], shots[v]['at']); qy, qx = np.nonzero(ch)
        cy, cx = np.mgrid[0:T.H:4, 0:T.W:4]
        views[v] = {'changed_over_24_px': int(ch.sum()), 'largest_change_levels': int(diff.max()),
                    'changed': classify(BA, BB, cam, qx, qy, LB, LA), 'control_every_4th_pixel': classify(BA, BB, cam, cx.ravel(), cy.ravel(), LB, LA)}
        for k, val in views[v]['changed'].items():
            if isinstance(val, int): tot[k] = tot.get(k, 0) + val
        print(v, json.dumps(views[v]), flush=True)
    rest = [v for v in never if v not in views]
    rep = {'what': __doc__.split('\n    python3')[0].strip(),
           'sky_hole_top_m_before_after': [LB['top_m'], LA['top_m']],
           'sun_position_before_after_m': [np.round(LB['sun']['pos'], 3).tolist(), np.round(LA['sun']['pos'], 3).tolist()],
           'sky_spot_position_before_after_m': [np.round(LB['sky']['pos'], 3).tolist(), np.round(LA['sky']['pos'], 3).tolist()],
           'views_never_seeing_P01-NE_or_the_moved_roof': len(never), 'of_them_changed_over_24_levels': len(views),
           'changed_pixels_total': tot, 'views': views,
           'the_others_largest_change_levels_max': max((C_[v]['max'] for v in rest), default=None),
           'the_others_changed_over_8_levels_share_max': max((C_[v]['over_8'] for v in rest), default=None)}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: rep[k] for k in rep if k not in ('what', 'views')}, indent=1))


if __name__ == '__main__':
    main()
