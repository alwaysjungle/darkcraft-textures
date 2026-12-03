#!/usr/bin/env python3
"""Road step 4: where the empty background outside the sky hole leaves the kit, for step 37's count and for step 30.
Every background pixel of the 144 kit-only captures whose ray hits nothing and does not pass through the sky hole (the lid rule of
plate01_pinhole_trace.py) is traced again here, and the ray is followed to where it leaves the kit's bounding box (all GLBs' triangles):
through its top, or through a side (east, west, north, south) below or above 4 m. Rays that leave sideways below 4 m are listed per
side; those leaving west are also located where they cross the planes x = 3.0 m and x = 2.5 m (the west wall's line), to compare with
plan v3's west slot (leaks.json: wall gaps at x 2.5-3.2, y 15.2-17.4). Region: the whole 1280 x 720 frame of every view.
    python3 leak_geography.py        (reads masks_144_kit_only.npz; writes leak_geography.json)
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); W, H = 1280, 720
REPO = os.path.abspath(os.path.join(E, *(['..'] * 7))); sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_pinhole_trace as T
SHOTS = {s['id']: s for s in json.load(open(os.path.join(E, '..', '..', 'audit', 'shots.json')))}
K = T.load_kit(T.KIT); hole = json.load(open(os.path.join(T.KIT, 'kit.json')))['sky_hole']; S = T.roof_openings(K, hole)
P = np.vstack([K['A'], K['B'], K['C']]); lo, hi = P.min(0), P.max(0)
kit = np.load(os.path.join(E, 'masks_144_kit_only.npz')); views, tot = {}, {'views_with_background_outside_sky_hole': 0, 'outside_px': 0, 'leaves_by': {}}
west = {'views': [], 'px': 0, 'at_x_3.0': None, 'at_x_2.5': None}
for v in sorted(kit.files):
    m = np.unpackbits(kit[v])[:W * H].reshape(H, W).astype(bool)
    if not m.any(): continue
    cam = T.camera(SHOTS[v]['pos'], SHOTS[v]['at']); qx, qy, cls, *_ = T.classify(cam, K, m); b = cls == 'between'
    out = b.copy(); out[b] = ~T.sky_share(cam, qx[b], qy[b], S)
    if not out.any(): continue
    D = T.rays(cam, qx[out], qy[out]); o = cam['pos']
    with np.errstate(divide='ignore', invalid='ignore'):
        tb = np.stack([np.where(D[:, i] > 0, (hi[i] - o[i]) / D[:, i], np.where(D[:, i] < 0, (lo[i] - o[i]) / D[:, i], np.inf)) for i in range(3)])
    ax = np.argmin(tb, 0); t = tb[ax, np.arange(len(D))]; X = o + t[:, None] * D
    side = np.where(ax == 2, np.where(D[:, 2] > 0, 'top', 'bottom'), np.where(ax == 0, np.where(D[:, 0] > 0, 'east', 'west'), np.where(D[:, 1] > 0, 'north', 'south')))
    low = (ax != 2) & (X[:, 2] < 4.0); key = np.where(ax == 2, side, np.char.add(side, np.where(low, ' below 4 m', ' at 4 m or above')))
    r = {'outside_px': int(out.sum()), 'leaves_by': {k: int((key == k).sum()) for k in sorted(set(key.tolist()))}}
    views[v] = r; tot['views_with_background_outside_sky_hole'] += 1; tot['outside_px'] += r['outside_px']
    for k, n in r['leaves_by'].items(): tot['leaves_by'][k] = tot['leaves_by'].get(k, 0) + n
    wl = (side == 'west') & low
    if wl.any():
        west['views'].append(v); west['px'] += int(wl.sum())
        for xw in (3.0, 2.5):
            tt = (xw - o[0]) / D[wl, 0]; Y = o + tt[:, None] * D[wl]; k = f'at_x_{xw}'; cur = west[k]
            box = [float(Y[:, 1].min()), float(Y[:, 1].max()), float(Y[:, 2].min()), float(Y[:, 2].max())]
            west[k] = box if cur is None else [min(cur[0], box[0]), max(cur[1], box[1]), min(cur[2], box[2]), max(cur[3], box[3])]
for k in ('at_x_3.0', 'at_x_2.5'):
    if west[k]: west[k] = {'y_m': [round(west[k][0], 2), round(west[k][1], 2)], 'z_m': [round(west[k][2], 2), round(west[k][3], 2)]}
rep = {'what': __doc__.split('\n    python3')[0].strip(), 'kit_bounding_box_m': {'min': lo.round(3).tolist(), 'max': hi.round(3).tolist()}, 'sky_hole_lid_m': S['lid_z'],
       'total': tot, 'west_below_4m': west, 'views': views}
json.dump(rep, open(os.path.join(E, 'leak_geography.json'), 'w'), indent=1)
print(json.dumps({'total': tot, 'west_below_4m': west}, indent=1))
