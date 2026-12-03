#!/usr/bin/env python3
"""Road step 4: what the standard gap test cannot see. The same 144 views, captured twice from the same kit (byte-identical GLBs):
  standard   MAGENTA=1 (the step 3 gap-test captures): the viewer draws its sky card over the hole, two light-shaft cones and the
             mini-map (x 1040-1279, y 360-719) on top of the kit;
  kit only   MAGENTA=1 KIT_ONLY=1: those are hidden, so every pixel the kit's GLBs do not cover is magenta.
Per view, from the packed masks: magenta px in each; the empty background the standard capture hides, split into what lies under
the mini-map box and what lies elsewhere (under the sky card or a light-shaft cone); and px magenta in the standard capture but not in
the kit-only one. Those last should all be edge pixels: the viewer renders with multisampling, so a pixel on a surface's edge blends
surface and background, and the light-shaft cones add light, which can lift such a blend over the magenta threshold (R > 200,
G < 70, B > 200) in the standard capture only. Each of them is traced: a ray through its centre and eight rays half a pixel out
(plate01_pinhole_trace.edge_test). A pixel is on a surface edge when those nine rays disagree (some hit a surface, some do not). The
kit-only trace says how much of each view's background rises through the sky hole: of the kit-only background, the px whose ray hits nothing and leaves through the roof's opening; the px whose ray hits nothing
and does not (outside the sky hole: gaps); and the px on a surface's edge (counted apart, not as gaps). Region: the whole 1280 x 720 frame.
    python3 blind_spots.py        (reads masks_144_after_step3.npz, masks_144_kit_only.npz, trace_144_kit_only.json; writes blind_spots.json)
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); W, H = 1280, 720
REPO = os.path.abspath(os.path.join(E, *(['..'] * 7))); sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_pinhole_trace as T
SHOTS = {s['id']: s for s in json.load(open(os.path.join(E, '..', '..', 'audit', 'shots.json')))}; K = None
std, kit = np.load(os.path.join(E, 'masks_144_after_step3.npz')), np.load(os.path.join(E, 'masks_144_kit_only.npz'))
KT = json.load(open(os.path.join(E, 'trace_144_kit_only.json')))['views']
M = lambda z, v: np.unpackbits(z[v])[:W * H].reshape(H, W).astype(bool)
box = np.zeros((H, W), bool); box[360:, 1040:] = True
views, tot = {}, {'views': 0, 'standard_px': 0, 'kit_only_px': 0, 'standard_not_kit_only_px': 0, 'hidden_under_minimap_px': 0, 'hidden_elsewhere_px': 0,
                  'kit_only_through_sky_hole_px': 0, 'kit_only_outside_sky_hole_px': 0, 'kit_only_on_a_surface_edge_px': 0, 'views_with_background_outside_sky_hole': 0,
                  'views_whose_background_the_standard_test_misses_entirely': [], 'standard_not_kit_only_on_a_surface_edge': 0,
                  'standard_not_kit_only_inside_a_surface': 0, 'standard_not_kit_only_no_surface_within_half_a_pixel': 0}
for v in sorted(kit.files):
    a, b = M(std, v), M(kit, v); hid = b & ~a; sky = KT[v].get('between_through_sky_hole_px', 0)
    r = {'standard_px': int(a.sum()), 'kit_only_px': int(b.sum()), 'standard_not_kit_only_px': int((a & ~b).sum()),
         'hidden_under_minimap_px': int((hid & box).sum()), 'hidden_elsewhere_px': int((hid & ~box).sum()),
         'kit_only_through_sky_hole_px': int(sky), 'kit_only_outside_sky_hole_px': int(KT[v].get('between_px', 0)) - int(sky), 'kit_only_on_a_surface_edge_px': int(KT[v].get('edge_px', 0))}
    odd = a & ~b
    if odd.any():   # trace them: centre ray, then the edge test
        if K is None: K = T.load_kit()
        cam = T.camera(SHOTS[v]['pos'], SHOTS[v]['at']); qx, qy, cls, *_ = T.classify(cam, K, odd); et = T.edge_test(cam, K, qx, qy)
        miss = np.array([et[(int(x), int(y))] for x, y in zip(qx, qy)]); hit = cls == 'through'   # rays half a pixel out that hit nothing (of 8)
        r['standard_not_kit_only_on_a_surface_edge'] = int((hit & (miss > 0)).sum() + (~hit & (miss < 8)).sum())   # a surface edge within half a pixel
        r['standard_not_kit_only_inside_a_surface'] = int((hit & (miss == 0)).sum()); r['standard_not_kit_only_no_surface_within_half_a_pixel'] = int((~hit & (miss == 8)).sum())
    views[v] = r; tot['views'] += 1
    for k in r: tot[k] = tot.get(k, 0) + r[k]
    tot['views_with_background_outside_sky_hole'] += int(r['kit_only_outside_sky_hole_px'] > 0)
    if r['kit_only_outside_sky_hole_px'] > 0 and r['standard_px'] == 0: tot['views_whose_background_the_standard_test_misses_entirely'].append(v)
json.dump({'what': __doc__.split('\n    python3')[0].strip(), 'total': tot, 'views': views}, open(os.path.join(E, 'blind_spots.json'), 'w'), indent=1)
print(json.dumps(tot, indent=1))
