#!/usr/bin/env python3
"""Road step 8: where the walking views' background past P01-W and P01-NW leaves the room, followed on behind the plan line.

sky_by_piece.py gives every background pixel of a kit-only capture to the wall piece whose rim sample is nearest to where its ray
crosses the plan outline, with the crossings' height and plan extent. This takes the walking views' pixels it gives to P01-W and
P01-NW in one kit, with the same rays (plate01_pinhole_trace.py: the viewer's camera through each pixel's centre; the same masks and
the same classification), and follows each ray on west to the planes x = 1.4, 1.0, 0.6 and 0.0 m (behind the plan line, over the
walls' tops, to the kit's west edge). At each plane it reports the rays' y and z, and the roof there (sky_by_piece.roof_underside:
the lowest roof surface above 0.5 m on a 5 cm grid): how many rays pass under the roof's underside, and how many have no roof over
them (out from under its cover).
    python3 west_background.py MASKS.npz SKY_BY_PIECE.json LEAKS.json KIT_DIR OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate01_pinhole_trace as T
import sky_by_piece as SB
SHOTS = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Road_to_AAA', 'audit', 'shots.json')
PIECES, PLANES = ('P01-W', 'P01-NW'), (1.4, 1.0, 0.6, 0.0)


def main():
    masks, skyp, leaks, kit, dest = sys.argv[1:6]
    shots = {s['id']: s for s in json.load(open(SHOTS))}; A = json.load(open(skyp))
    views = [v for v in SB.WALKING if v in A['views'] and set(A['views'][v].get('outside_by_piece') or {}) & set(PIECES)]
    M = T.masks(masks, views); K = T.load_kit(kit); hole = json.load(open(os.path.join(kit, 'kit.json')))['sky_hole']; S = T.roof_openings(K, hole)
    R = SB.roof_underside(K); rim = json.load(open(leaks))['rim']['samples']; RXY = np.array([(r['x'], r['y']) for r in rim]); RP = np.array([r['piece'] for r in rim])
    O = np.array(SB.MP.O, float); acc = {p: {x: [] for x in PLANES} for p in PIECES}; cross = {p: [] for p in PIECES}; per_view = {}
    for v in views:
        cam = T.camera(shots[v]['pos'], shots[v]['at']); qx, qy, cls, *_ = T.classify(cam, K, M[v]); b = cls == 'between'
        sky = np.zeros(len(qx), bool); sky[b] = T.sky_share(cam, qx[b], qy[b], S); o_ = b & ~sky
        D = T.rays(cam, qx[o_], qy[o_]); o = cam['pos']; t = SB.outline_crossing(o, D, O); X = o[None] + np.where(np.isfinite(t), t, 0)[:, None] * D
        u = SB.under_at(R, X[:, 0], X[:, 1]); below = np.isfinite(t) & (np.isnan(u) | (X[:, 2] < u))
        near = np.argmin(np.hypot(RXY[None, :, 0] - X[:, None, 0], RXY[None, :, 1] - X[:, None, 1]), axis=1)
        who = np.where(below, RP[near], np.where(np.isfinite(t), 'P01-ROOF', 'no crossing')); per_view[v] = {}
        for p in PIECES:
            k = who == p
            if not k.any(): continue
            per_view[v][p] = int(k.sum()); cross[p].append(X[k])
            for xp in PLANES:
                tt = (xp - o[0]) / D[k, 0]; ok = tt > 0; acc[p][xp].append(o[None] + tt[ok, None] * D[k][ok])
    r2 = lambda a: [round(float(a.min()), 2), round(float(a.max()), 2)]
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'masks': os.path.basename(masks), 'sky_by_piece': os.path.basename(skyp), 'kit': kit, 'views': per_view, 'pieces': {}}
    for p in PIECES:
        if not cross[p]: rep['pieces'][p] = None; continue
        C = np.vstack(cross[p]); d = {'px': int(len(C)), 'plan_crossing_x_m': r2(C[:, 0]), 'plan_crossing_y_m': r2(C[:, 1]), 'plan_crossing_z_m': r2(C[:, 2]), 'behind_the_plan_line': {}}
        for xp in PLANES:
            P = np.vstack(acc[p][xp]); uu = SB.under_at(R, P[:, 0], P[:, 1])
            d['behind_the_plan_line'][f'x_{xp}'] = {'rays': int(len(P)), 'y_m': r2(P[:, 1]), 'y_m_p5_p95': [round(float(q), 2) for q in np.percentile(P[:, 1], [5, 95])], 'z_m': r2(P[:, 2]),
                                                    'no_roof_over_them': int(np.isnan(uu).sum()), 'under_the_roofs_underside': int((P[:, 2] < np.nan_to_num(uu, nan=-1e9)).sum())}
        rep['pieces'][p] = d
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps(rep['pieces'], indent=1))


if __name__ == '__main__':
    main()
