#!/usr/bin/env python3
"""Road step 4: the sky-hole rule of plate01_pinhole_trace.py checked against a plan-only rule, on the eight views where they matter
most (looking up through the hole: U1, U4, U6; corners and edges of the ceiling: U3, U5; the speck in W08N; two wall views, W16W and
W20E), on both capture sets: the kit-only masks, and the standard gap-test masks of step 3, in which the viewer's sky card covers the
hole, so a background pixel there that a rule calls sky is one the rule gets wrong (or one the card misses).
  lid rule (the tool's)   a ray that hits nothing is sky when it crosses the lid's height (the roof slice whose rock rings the hole
                          most thickly) inside the ring;
  plan-only rule          a ray that hits nothing is sky when it rises and, 5 cm above the roof's highest point, is inside the roof's
                          outline seen from above (the rule tried first, and dropped).
Where they differ, the rays are listed by what they pass: each one's two nearest pieces and its clearance (plate01_pinhole_trace.clearance).
Region: every background pixel of the whole 1280 x 720 frame of each view.
    python3 sky_rule_check.py        (writes sky_rule_check.json)
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); W, H = 1280, 720
REPO = os.path.abspath(os.path.join(E, *(['..'] * 7))); sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_pinhole_trace as T
SHOTS = {s['id']: s for s in json.load(open(os.path.join(E, '..', '..', 'audit', 'shots.json')))}
VIEWS = ['U1', 'U3', 'U4', 'U5', 'U6', 'W08N', 'W16W', 'W20E']
K = T.load_kit(T.KIT); hole = json.load(open(os.path.join(T.KIT, 'kit.json')))['sky_hole']; S = T.roof_openings(K, hole)
SETS = {'kit_only': np.load(os.path.join(E, 'masks_144_kit_only.npz')), 'standard': np.load(os.path.join(E, 'masks_144_after_step3.npz'))}
def plan_rule(cam, qx, qy):
    D = T.rays(cam, qx, qy); o = cam['pos']; up = D[:, 2] > 1e-9; t = (S['top'] + 0.05 - o[2]) / np.where(up, D[:, 2], 1)
    i = np.floor((o[0] + t * D[:, 0] - S['x0']) / S['cell']).astype(np.int64); j = np.floor((o[1] + t * D[:, 1] - S['y0']) / S['cell']).astype(np.int64)
    ok = up & (i >= 0) & (j >= 0) & (i < S['F'].shape[1]) & (j < S['F'].shape[0]); out = np.zeros(len(D), bool); out[ok] = S['F'][j[ok], i[ok]]; return out
rep = {'what': __doc__.split('\n    python3')[0].strip(), 'lid': {'height_m': S['lid_z'], 'rock_ring_at_least_m': round(S['lid_ring_m'], 2), 'm2': round(S['lid_m2'], 2)}, 'kit_only': {}, 'standard': {}}
for name, z in SETS.items():
  for v in VIEWS:
    cam = T.camera(SHOTS[v]['pos'], SHOTS[v]['at']); m = np.unpackbits(z[v])[:W * H].reshape(H, W).astype(bool)
    if not m.any(): rep[name][v] = {'between_px': 0}; continue
    qx, qy, cls, *_ = T.classify(cam, K, m); b = cls == 'between'; qx, qy = qx[b], qy[b]
    lid, plan = T.sky_share(cam, qx, qy, S), plan_rule(cam, qx, qy)
    r = {'camera': SHOTS[v]['pos'], 'between_px': int(b.sum()), 'sky_by_lid': int(lid.sum()), 'sky_by_plan_only': int(plan.sum()),
         'sky_by_plan_only_not_by_lid': int((plan & ~lid).sum()), 'sky_by_lid_not_by_plan_only': int((lid & ~plan).sum())}
    for key, sel in (('plan_only_not_lid_examples', plan & ~lid), ('lid_not_plan_only_examples', lid & ~plan)):
        k = np.nonzero(sel)[0]
        if len(k): r[key] = [{'px': [int(qx[i]), int(qy[i])], 'nearest_pieces_mm_at_m': T.clearance(cam, K, int(qx[i]), int(qy[i]))[:2]} for i in k[:: max(1, len(k) // 4)][:4]]
    rep[name][v] = r; print(name, v, {k: r[k] for k in r if not k.endswith('examples') and k != 'camera'})
json.dump(rep, open(os.path.join(E, 'sky_rule_check.json'), 'w'), indent=1)
