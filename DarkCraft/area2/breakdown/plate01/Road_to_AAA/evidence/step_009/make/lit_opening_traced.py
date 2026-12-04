#!/usr/bin/env python3
"""Road step 9: the plate camera's lit opening through the sky hole (art_match_change.json, lit_opening_through_the_sky_hole: the
pixels of the frame's top 30% whose L is over 65 in the builder's render, renders/plate_camera.png, 1376 x 768) shrank by 6%. This
traces the pixels that are over 65 in one kit's render and not in the other's: what each sees, and whether the builder's daylight
reaches it, in each kit.

One ray through each such pixel's centre, from the plate camera (make/plate_void_traced.py's camera: matched_camera.json as the
builder sets it, 60 m up, its lens and shift; here at the render's 1376 x 768), into every GLB of each kit (a mathutils BVH): the
piece it hits first and the point. A pixel sees the same point in both kits when its two hit points are within 1 cm.
The builder's daylight through the hole (plate01_tripo_kit.py) is placed from kit.json's sky_hole (x, y, r, top) and heap_centre:
  - the shaft spot (24 degrees, blend 0.6, soft size 0.4 m), on the line from the heap (0.8 m up) through the hole's top, 16 m up,
    aimed at the heap;
  - the sky area light, a disk of diameter r x 1.8, 0.3 m above the top, facing down.
For each hit point, in each kit with that kit's lights and GLBs: whether it is inside the shaft spot's cone and a ray from it to the
spot meets nothing (the spot's own soft size taken as 9 points over a disk of radius 0.4 m across the beam, so a share from 0 to 1),
and the share of the sky disk it sees (25 points over the disk).
Reported for the pixels lit only before and those lit only after: how many see the same point in both kits, and by piece; the hit
points' extent in each kit, how far each lies from the camera after against before (nearer: something now stands in front of what
it saw), from the hole's axis (kit.json's centre) and how high; and their shaft and sky shares before and after (mean, and how many lose or gain the shaft).
    python3 lit_opening_traced.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate_void_traced as PV
import art_match_change as AM
from mathutils import Vector

W, H = 1376, 768


def ray(px, py):
    xn = (px + 0.5) / W - 0.5 + PV.bp['shift_x']; yn = (0.5 - (py + 0.5) / H) * H / W + PV.bp['shift_y']
    d = PV.R @ np.array([xn * 36.0, yn * 36.0, -PV.bp['lens']]); return d / np.linalg.norm(d)


def lights(kd):
    k = json.load(open(os.path.join(kd, 'kit.json'))); h, hp = k['sky_hole'], k['heap_centre']
    tgt = np.array([hp['x'], hp['y'], 0.8]); thr = np.array([h['x'], h['y'], h['top']]); src = tgt + (thr - tgt) * ((16.0 - 0.8) / max(0.1, thr[2] - 0.8))
    ax = (tgt - src) / np.linalg.norm(tgt - src); u = np.cross(ax, [0, 0, 1.0]); u /= np.linalg.norm(u); v = np.cross(ax, u)
    spot = [src + 0.4 * (a * u + b * v) for a, b in [(0, 0)] + [(np.cos(t), np.sin(t)) for t in np.linspace(0, 2 * np.pi, 9)[:-1]]]
    rr = h['r'] * 0.9; g = np.linspace(-1, 1, 5); disk = [np.array([h['x'] + rr * a, h['y'] + rr * b, h['top'] + 0.3]) for a in g for b in g if a * a + b * b <= 1.0001]
    return {'top_m': h['top'], 'shaft_spot_m': np.round(src, 3).tolist(), 'axis': ax, 'src': src, 'spot': spot, 'disk': disk}


def seen(B, p, n, Ls):
    out = 0
    for q in Ls:
        to = q - p; dist = float(np.linalg.norm(to)); d = to / dist
        out += B.ray_cast(Vector(p + n * 2e-3 + d * 1e-3), Vector(d), dist - 3e-3)[0] is None
    return out / len(Ls)


def trace(B, pix):
    hits = []
    for px, py in pix:
        h = B.ray_cast(Vector(PV.C), Vector(ray(px, py)), 500.0)
        hits.append(None if h[0] is None else (np.array(h[0]), np.array(h[1]), int(h[2]), float(h[3])))
    return hits


def main():
    kb, ka, dest = sys.argv[1:4]
    lit = {}
    for nm, kd in (('before', kb), ('after', ka)):
        F = np.asarray(Image.open(os.path.join(kd, 'renders', 'plate_camera.png')).convert('RGB')).astype(float)
        assert F.shape[:2] == (H, W); m = np.zeros((H, W), bool); m[:int(0.3 * H)] = True; lit[nm] = m & (AM.lab(F)[..., 0] > 65)
    groups = {'lit_only_before': np.argwhere(lit['before'] & ~lit['after']), 'lit_only_after': np.argwhere(lit['after'] & ~lit['before'])}
    K = {}
    for nm, kd in (('before', kb), ('after', ka)):
        names = sorted(f[:-4] for f in os.listdir(kd) if f.startswith('P01-') and f.endswith('.glb'))
        Bs = {p: PV.load(kd, (p,)) for p in names}; K[nm] = {'all': PV.load(kd), 'by': Bs, 'L': lights(kd)}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'lit_pixels_before_after': [int(lit['before'].sum()), int(lit['after'].sum())],
           'lights': {nm: {'sky_hole_top_m': K[nm]['L']['top_m'], 'shaft_spot_m': K[nm]['L']['shaft_spot_m']} for nm in K}}
    for g, yx in groups.items():
        pix = [(int(x), int(y)) for y, x in yx]; rec = {'pixels': len(pix)}; H_ = {nm: trace(K[nm]['all'], pix) for nm in K}
        def piece(nm, h):
            if h is None: return 'nothing'
            best = min(((p, B.ray_cast(Vector(PV.C), Vector((h[0] - PV.C) / np.linalg.norm(h[0] - PV.C)), 500.0)) for p, B in K[nm]['by'].items()),
                       key=lambda t: t[1][3] if t[1][0] is not None else 1e9)
            return best[0]
        same = []; by = {}; pts = []; ptsb = []; shaft = {'before': [], 'after': []}; sky = {'before': [], 'after': []}; dd = []
        for i in range(len(pix)):
            hb, ha = H_['before'][i], H_['after'][i]
            if hb is not None and ha is not None: dd.append(ha[3] - hb[3])
            if hb is not None: ptsb.append(hb[0])
            s = hb is not None and ha is not None and float(np.linalg.norm(hb[0] - ha[0])) <= 0.01; same.append(s)
            key = f"{piece('before', hb)} -> {piece('after', ha)}"; by[key] = by.get(key, 0) + 1
            for nm, h in (('before', hb), ('after', ha)):
                if h is None: shaft[nm].append(np.nan); sky[nm].append(np.nan); continue
                L = K[nm]['L']; p, n = h[0], h[1]
                n = n if n @ (PV.C - p) > 0 else -n
                inc = ((p - L['src']) / np.linalg.norm(p - L['src'])) @ L['axis'] >= np.cos(np.radians(12.0))
                shaft[nm].append(seen(K[nm]['all'], p, n, L['spot']) if inc else 0.0); sky[nm].append(seen(K[nm]['all'], p, n, L['disk']))
            if ha is not None: pts.append(ha[0])
        same = np.array(same); P = np.array(pts) if pts else np.zeros((0, 3)); Pb = np.array(ptsb) if ptsb else np.zeros((0, 3)); dd = np.array(dd)
        hk = json.load(open(os.path.join(ka, 'kit.json')))['sky_hole']; ax_d = lambda Q: np.hypot(Q[:, 0] - hk['x'], Q[:, 1] - hk['y'])
        sb, sa, kb_, ka_ = (np.array(v) for v in (shaft['before'], shaft['after'], sky['before'], sky['after']))
        rec.update({'see_the_same_point_in_both_kits': int(same.sum()), 'piece_before_to_after': dict(sorted(by.items(), key=lambda t: -t[1])),
                    'hit_points_after_extent_m': {k: [round(float(P[:, j].min()), 2), round(float(P[:, j].max()), 2)] for j, k in enumerate('xyz')} if len(P) else None,
                    'hit_points_before_extent_m': {k: [round(float(Pb[:, j].min()), 2), round(float(Pb[:, j].max()), 2)] for j, k in enumerate('xyz')} if len(Pb) else None,
                    'hit_distance_from_the_camera_after_minus_before_m_p10_p50_p90': [round(float(v), 2) for v in np.percentile(dd, [10, 50, 90])] if len(dd) else None,
                    'hit_nearer_after_by_over_1_cm': int((dd < -0.01).sum()), 'hit_farther_after_by_over_1_cm': int((dd > 0.01).sum()),
                    'hit_point_distance_from_the_hole_axis_m_p10_p50_p90_before': [round(float(v), 2) for v in np.percentile(ax_d(Pb), [10, 50, 90])] if len(Pb) else None,
                    'hit_point_distance_from_the_hole_axis_m_p10_p50_p90_after': [round(float(v), 2) for v in np.percentile(ax_d(P), [10, 50, 90])] if len(P) else None,
                    'hit_point_height_m_p10_p50_p90_before_after': [[round(float(v), 2) for v in np.percentile(Pb[:, 2], [10, 50, 90])], [round(float(v), 2) for v in np.percentile(P[:, 2], [10, 50, 90])]] if len(P) and len(Pb) else None,
                    'shaft_share_mean_before_after': [round(float(np.nanmean(sb)), 3), round(float(np.nanmean(sa)), 3)],
                    'shaft_share_fell_by_over_0_1': int((sb - sa > 0.1).sum()), 'shaft_share_rose_by_over_0_1': int((sa - sb > 0.1).sum()),
                    'sky_disk_share_mean_before_after': [round(float(np.nanmean(kb_)), 3), round(float(np.nanmean(ka_)), 3)],
                    'same_point_and_shaft_share_fell_by_over_0_1': int((same & (sb - sa > 0.1)).sum()),
                    'same_point_and_shaft_share_rose_by_over_0_1': int((same & (sa - sb > 0.1)).sum())})
        rep[g] = rec; print(g, json.dumps(rec), flush=True)
    json.dump(rep, open(dest, 'w'), indent=1)


if __name__ == '__main__':
    main()
