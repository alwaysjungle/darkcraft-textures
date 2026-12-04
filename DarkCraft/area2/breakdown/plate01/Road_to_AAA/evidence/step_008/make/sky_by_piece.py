#!/usr/bin/env python3
"""Road step 8 (as step 6 made it): the empty background in the views, overall and by the piece it leaves the room past.

Every magenta pixel of a set of kit-only captures (plate01_view_capture.js with KIT_ONLY=1 MAGENTA=1: every pixel the kit's GLBs do
not cover is magenta) is traced as plate01_pinhole_trace.py traces it: a float64 ray through the pixel's centre, with the viewer's
camera, tested exactly against every triangle of every kit GLB. A pixel whose ray hits nothing is background; it is sky when the ray
leaves through the sky hole (the trace's lid rule), and otherwise it is background outside the sky hole: the room seen out of.
(Pixels whose ray hits a surface, or only back faces, are reported apart: they are the trace's 'through' and 'back' classes.)

Each background ray is then followed to where it crosses the room's outline in plan (plate01_map_pieces.O, the plan's wall line; the
first crossing when the camera is inside the outline, the last when it is outside) and given to a piece:
  - when it crosses below the roof's underside there (the lowest roof surface above 0.5 m on a 5 cm grid, or no roof there), it
    leaves between a wall's top and the roof or through a wall, and it is given to the wall piece whose rim sample is nearest to the
    crossing (the rim samples of the leak test of the same kit, Map_Pieces/kit/leaks.json: every 0.25 m along the outline, the
    wall piece whose top is highest there);
  - when it crosses above the roof's underside, it went through or over the roof: it is given to P01-ROOF.
Per view and piece, the crossings' height (min, median, max) and their plan x and y extent are reported. Sky through the hole is given to no piece. The walking views are the 108 views W01N to W27W of Road_to_AAA/audit/shots.json; the
other views of a shots file are reported apart.

    python3 sky_by_piece.py MASKS.npz|CAPTURE_DIR SHOTS.json LEAKS.json KIT_DIR OUT.json
"""
import json, math, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
TOOLS = os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'); sys.path.insert(0, TOOLS)
import plate01_pinhole_trace as T, plate01_roof_bend as RB
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP   # it reads sys.argv when imported
finally: sys.argv = argv
WALKING = [f'W{i:02d}{d}' for i in range(1, 28) for d in 'NESW']


def outline_crossing(o, D, O):
    """Per ray (origin o, unit directions D): the ray parameter t where it crosses the outline O (closed polygon), the first crossing
    when o is inside the outline, the last when it is outside; inf when it crosses none."""
    a = O; b = np.roll(O, -1, axis=0); e = b - a; inside = MP_inside(o[:2]); out = np.full(len(D), np.inf)
    for s in range(0, len(D), 2000):
        d = D[s:s + 2000, :2]; den = d[:, 0:1] * e[None, :, 1] - d[:, 1:2] * e[None, :, 0]   # cross(d, e)
        w = a[None] - o[None, None, :2]; ok = np.abs(den) > 1e-12; den = np.where(ok, den, 1.0)
        t = (w[..., 0] * e[None, :, 1] - w[..., 1] * e[None, :, 0]) / den   # along the ray (its plan part)
        u = (w[..., 0] * d[:, 1:2] - w[..., 1] * d[:, 0:1]) / den           # along the edge
        hit = ok & (t > 1e-9) & (u >= 0) & (u < 1)
        tt = np.where(hit, t, np.inf if inside else -np.inf)
        r = tt.min(1) if inside else tt.max(1); out[s:s + 2000] = np.where(np.isfinite(r), r, np.inf)
    return out


_POLY = None
def MP_inside(xy):
    import cv2
    global _POLY
    if _POLY is None: _POLY = (np.array(MP.O) * 100).astype(np.float32)
    return cv2.pointPolygonTest(_POLY, (float(xy[0] * 100), float(xy[1] * 100)), False) >= 0


def roof_underside(K, cell=0.05):
    sel = K['piece'] == K['names'].index('P01-ROOF'); A, B, C = K['A'][sel], K['B'][sel], K['C'][sel]; n = len(A)
    P = np.vstack([A, B, C]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
    x0, y0 = np.floor(P[:, :2].min(0)) - 1; x1, y1 = np.ceil(P[:, :2].max(0)) + 1; nx, ny = int((x1 - x0) / cell), int((y1 - y0) / cell)
    U = RB.first_above(RB.hits(P, F, x0, y0, cell, nx, ny), ny, nx, 0.5)
    return {'U': U, 'x0': float(x0), 'y0': float(y0), 'cell': cell}


def under_at(R, x, y):
    i = np.floor((x - R['x0']) / R['cell']).astype(np.int64); j = np.floor((y - R['y0']) / R['cell']).astype(np.int64); H_, W_ = R['U'].shape
    ok = (i >= 0) & (j >= 0) & (i < W_) & (j < H_); out = np.full(len(x), np.nan); out[ok] = R['U'][j[ok], i[ok]]; return out


def main():
    src, shots_path, leaks_path, kit_dir, dest = sys.argv[1:6]
    shots = {s['id']: s for s in json.load(open(shots_path))}; ids = sorted(shots)
    M = T.masks(src, ids); K = T.load_kit(kit_dir); hole = json.load(open(os.path.join(kit_dir, 'kit.json')))['sky_hole']; S = T.roof_openings(K, hole)
    R = roof_underside(K); rim = json.load(open(leaks_path))['rim']['samples']; RXY = np.array([(r['x'], r['y']) for r in rim]); RP = np.array([r['piece'] for r in rim])
    O = np.array(MP.O, float); views = {}
    for v in ids:
        if v not in M: continue
        m = M[v]; rec = {'magenta_px': int(m.sum())}
        if m.any():
            cam = T.camera(shots[v]['pos'], shots[v]['at']); qx, qy, cls, *_ = T.classify(cam, K, m); b = cls == 'between'
            sky = np.zeros(len(qx), bool); sky[b] = T.sky_share(cam, qx[b], qy[b], S); out = b & ~sky
            rec.update({'hits_a_surface_px': int((cls == 'through').sum()), 'back_faces_only_px': int((cls == 'back').sum()), 'sky_px': int(sky.sum()), 'outside_sky_hole_px': int(out.sum())})
            if out.any():
                D = T.rays(cam, qx[out], qy[out]); o = cam['pos']; t = outline_crossing(o, D, O); X = o[None] + np.where(np.isfinite(t), t, 0)[:, None] * D
                u = under_at(R, X[:, 0], X[:, 1]); below = np.isfinite(t) & (np.isnan(u) | (X[:, 2] < u))
                near = np.argmin(np.hypot(RXY[None, :, 0] - X[:, None, 0], RXY[None, :, 1] - X[:, None, 1]), axis=1) if len(RXY) else np.zeros(len(X), int)
                who = np.where(below, RP[near], np.where(np.isfinite(t), 'P01-ROOF', 'no crossing'))
                rec['outside_by_piece'] = {}
                for p_ in sorted(set(who)):
                    k = who == p_; z = X[k, 2]
                    f = np.isfinite(t[k]).any(); r2 = lambda a: [round(float(a.min()), 2), round(float(a.max()), 2)]
                    rec['outside_by_piece'][p_] = {'px': int(k.sum()), 'crossing_height_m_min_p50_max': [round(float(z.min()), 2), round(float(np.median(z)), 2), round(float(z.max()), 2)] if f else None,
                                                   'crossing_x_m_min_max': r2(X[k, 0]) if f else None, 'crossing_y_m_min_max': r2(X[k, 1]) if f else None}
        views[v] = rec
        print(v, json.dumps(rec), flush=True)

    def total(vs):
        t = {'views': len(vs), 'views_with_background': sum(1 for v in vs if views[v]['magenta_px']), 'magenta_px': sum(views[v]['magenta_px'] for v in vs)}
        for k in ('hits_a_surface_px', 'back_faces_only_px', 'sky_px', 'outside_sky_hole_px'): t[k] = sum(views[v].get(k, 0) for v in vs)
        bp = {}
        for v in vs:
            for p_, r in views[v].get('outside_by_piece', {}).items():
                d = bp.setdefault(p_, {'px': 0, 'views': []}); d['px'] += r['px']; d['views'].append(v)
        t['outside_by_piece'] = dict(sorted(bp.items())); return t
    walk = [v for v in WALKING if v in views]; other = [v for v in views if v not in WALKING]
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'captures': os.path.abspath(src) if not src.endswith('.npz') else os.path.basename(src), 'shots': os.path.relpath(os.path.abspath(shots_path), REPO),
           'leaks': os.path.basename(leaks_path), 'sky_hole_lid_z_m': S['lid_z'], 'walking_views': total(walk), 'other_views': total(other) if other else None, 'views': views}
    json.dump(rep, open(dest, 'w'), indent=1)
    print('walking', json.dumps(rep['walking_views'])[:2000]); print('other', json.dumps(rep['other_views'])[:2000])


if __name__ == '__main__':
    main()
