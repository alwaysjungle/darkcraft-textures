#!/usr/bin/env python3
"""Road step 4, after the critic passed it: count pinhole-sized blobs (8-connected, under 30 px) in the 200 random kit-only views
whose pixels' rays do not leave through the sky hole (the lid rule of plate01_pinhole_trace.py).
    python3 pinholes_outside_sky_hole.py > ../after_critic_pinholes_outside_sky_hole_200_views.json
"""
import json, os, sys
import numpy as np
E0 = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E0, *(['..'] * 7))); sys.path.insert(0, os.path.join(REPO, 'DarkCraft/area2/tools/breakdown')); import plate01_pinhole_trace as T
E = os.path.join(REPO, 'DarkCraft/area2/breakdown/plate01/Road_to_AAA/evidence/step_004')
shots = {s['id']: s for s in json.load(open(os.path.join(E, 'extra_shots.json')))}
M = T.masks(os.path.join(E, 'masks_200_more_views.npz'), list(shots))
K = T.load_kit(); hole = json.load(open(os.path.join(T.KIT, 'kit.json')))['sky_hole']; S = T.roof_openings(K, hole)
out = []; views = set(); px = 0
for vid in sorted(M):
    m, lab, sz = T.blobs(M[vid]); cam = T.camera(shots[vid]['pos'], shots[vid]['at'])
    for i, s in enumerate(sz, 1):
        if s >= T.PIN: continue
        ys, xs = np.nonzero(lab == i); sky = T.sky_share(cam, xs.astype(float), ys.astype(float), S)
        if not sky.all():
            out.append({'view': vid, 'px': int(s), 'px_not_sky': int((~sky).sum()), 'at': [round(float(xs.mean())), round(float(ys.mean()))]}); views.add(vid); px += int(s)
print(json.dumps({'blobs_outside_sky_hole': len(out), 'px': px, 'views': len(views), 'list': out}, indent=0))
