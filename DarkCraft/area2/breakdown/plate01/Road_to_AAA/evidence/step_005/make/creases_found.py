#!/usr/bin/env python3
"""Road step 5: what the crease finder (plate01_creases.py) keeps, drawn from the kit's GLBs (each piece in its own frame, metres;
plan = x across, z down the page; elevation = x across, y up). Grey: the piece's positions (a sample of 60,000). Blue: every edge
whose faces meet at more than 40 degrees (the candidates; most are the crumple). Red and orange: the lines kept as real creases
(long and smooth); the shading normals are averaged up to them, not across them. Red: the crease edges shaded as hard edges
(plate01_creases.pick_hard: within 1.9% of the piece's interior edges, where one shared normal would shade worst); orange: the
soft ones (one normal per position).
    python3 creases_found.py KIT_DIR OUT.jpg
"""
import os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.abspath(os.path.join(HERE, *['..'] * 6, 'tools', 'breakdown')))
import plate01_kit_watertight as WT, plate01_creases as CR
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
from matplotlib.collections import LineCollection
kit, out = sys.argv[1], sys.argv[2]
PANELS = [('P01-FLOOR', (0, 2), 'plan'), ('P01-ROOF', (0, 2), 'plan'), ('P01-NW', (0, 2), 'plan'), ('P01-NW', (0, 1), 'elevation')]
fig, axs = plt.subplots(2, 2, figsize=(18, 18), dpi=60); cache = {}
for ax, (pid, (i, j), view) in zip(axs.ravel(), PANELS):
    if pid not in cache:
        J, BIN = WT._glb(os.path.join(kit, pid + '.glb')); pr = J['meshes'][J['nodes'][0]['mesh']]['primitives'][0]
        P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float32); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
        _, first, gid = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_index=True, return_inverse=True); G = gid.ravel()[F]; X = P[first].astype(np.float64)
        fn = np.cross(X[G[:, 1]] - X[G[:, 0]], X[G[:, 2]] - X[G[:, 0]]); fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-30)
        e, t1, t2 = CR.interior_edges(G); cand = e[np.degrees(np.arccos(np.clip((fn[t1] * fn[t2]).sum(1), -1, 1))) > CR.A_MIN]
        ce, rec = CR.find_creases(X, G, fn); hm, got = CR.pick_hard(X, G, fn, ce, rec['interior_edges']); cache[pid] = (X, cand, ce, rec, hm, got)
    X, cand, ce, rec, hm, got = cache[pid]; sub = X[np.random.default_rng(0).choice(len(X), min(60000, len(X)), replace=False)]
    ax.scatter(sub[:, i], sub[:, j], s=0.15, c='0.72'); seg = lambda E_: np.stack([X[E_[:, 0]][:, [i, j]], X[E_[:, 1]][:, [i, j]]], 1)
    ax.add_collection(LineCollection(seg(cand), colors='tab:blue', linewidths=0.35)); ax.add_collection(LineCollection(seg(ce[~hm]), colors='darkorange', linewidths=1.0))
    ax.add_collection(LineCollection(seg(ce[hm]), colors='red', linewidths=1.4))
    ax.set_aspect('equal')
    if view == 'plan': ax.invert_yaxis()
    ax.set_title(f"{pid} {view}: {rec['candidate_edges_above_40_deg']:,} edges over 40° (blue)\n{rec['crease_lines']} crease lines, {rec['crease_length_m']:g} m: "
                 f"{hm.sum():,} edges hard ({hm.sum() / rec['interior_edges']:.2%} of interior edges, red),\n{(~hm).sum():,} soft (orange); "
                 f"{got:.0%} of the creases' shading error removed by the hard ones", fontsize=12)
fig.tight_layout(); fig.savefig(out, pil_kwargs={'quality': 85}); print('ok')
