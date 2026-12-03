#!/usr/bin/env python3
"""Road step 4: 200 more camera views, at random, for the pinhole trace beyond the 144 audit views (same shots.json format).

Positions: walk-grid cells reachable from the heap (the scorecard's flood fill: ground under 1.6 m, steps under 0.55 m), eye 1.68 m
above the ground, at least 0.25 m from every surface and outside every piece (a vertical ray crosses each piece an even number of
times). Directions: yaw uniform; pitch -40 to -20 degrees (a fifth), -20 to 20 (half), 20 to 65 (the rest, towards wall tops and
the ceiling). Seed 4.
    python3 extra_shots.py OUT.json
"""
import json, math, os, sys
import numpy as np
from collections import deque
from scipy.spatial import cKDTree
REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), *(['..'] * 8)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T, plate01_collision_check as C
KIT = T.KIT; g = json.load(open(os.path.join(KIT, 'walk_grid.json'))); c = g['cell']
Hh = np.array([np.nan if v is None else v for v in g['h']]).reshape(g['ny'], g['nx']); walk = (Hh < 1.6) & ~np.isnan(Hh)
sy, sx = int(12.0 / c), int(12.0 / c); seen = np.zeros_like(walk); q = deque([(sy, sx)]); seen[sy, sx] = True
while q:
    j, i = q.popleft()
    for dj, di in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        a, b = j + dj, i + di
        if 0 <= a < Hh.shape[0] and 0 <= b < Hh.shape[1] and walk[a, b] and not seen[a, b] and Hh[a, b] - Hh[j, i] < 0.55: seen[a, b] = True; q.append((a, b))
K = T.load_kit(); rng = np.random.default_rng(4)
A, B, Cc = K['A'], K['B'], K['C']; ar = 0.5 * np.linalg.norm(np.cross(B - A, Cc - A), axis=1)
k = rng.choice(len(A), 3_000_000, p=ar / ar.sum()); r1 = np.sqrt(rng.random(len(k))); r2 = rng.random(len(k))
tree = cKDTree(A[k] * (1 - r1)[:, None] + B[k] * (r1 * (1 - r2))[:, None] + Cc[k] * (r1 * r2)[:, None])
cells = np.argwhere(seen); out = []; tried = 0
while len(out) < 200:
    tried += 1; j, i = cells[rng.integers(len(cells))]; x, y = (i + rng.random()) * c, (j + rng.random()) * c
    jj, ii = int(y / c), int(x / c)
    if not seen[jj, ii]: continue
    eye = np.array([x, y, Hh[jj, ii] + 1.68])
    if tree.query(eye)[0] < 0.25: continue
    up = np.array([0.0, 0.0, 1.0]); e1, e2 = B - A, Cc - A; p = np.cross(up, e2); det = (e1 * p).sum(1); ok = np.abs(det) > 1e-18
    inv = np.where(ok, 1 / np.where(ok, det, 1), 0); s = eye - A; u = (s * p).sum(1) * inv; qq = np.cross(s, e1); v = (qq @ up) * inv; t = (e2 * qq).sum(1) * inv
    hit = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0)
    if any(np.count_nonzero(hit & (K['piece'] == pi)) % 2 for pi in range(len(K['names'])) if K['names'][pi] != 'P01-DRESSING'): continue
    yaw = rng.random() * 2 * math.pi; z = rng.random(); pitch = math.radians(-40 + 20 * rng.random() if z < 0.2 else (-20 + 40 * rng.random() if z < 0.7 else 20 + 45 * rng.random()))
    d = np.array([math.cos(yaw) * math.cos(pitch), math.sin(yaw) * math.cos(pitch), math.sin(pitch)]); at = eye + 6 * d
    out.append({'group': 'extra', 'id': f'X{len(out) + 1:03d}', 'pos': [round(float(v), 3) for v in eye], 'at': [round(float(v), 3) for v in at],
                'note': f'random view {len(out) + 1}: x {x:.2f}, y {y:.2f}, yaw {math.degrees(yaw):.0f}, pitch {math.degrees(pitch):.0f}'})
json.dump(out, open(sys.argv[1], 'w'), indent=0); print(len(out), 'views from', tried, 'tries;', int(seen.sum()), 'reachable cells')
