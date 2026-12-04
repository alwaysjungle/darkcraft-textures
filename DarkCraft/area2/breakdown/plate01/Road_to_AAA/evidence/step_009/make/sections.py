#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): vertical sections across P01-NE and the roof over it, before and after.

Each panel is the kit cut by a vertical plane, x = const or y = const (plan metres), drawn from the GLBs' triangles (every triangle that
crosses the plane gives one segment, at its node transform, turned to kit space, Z up). A plane y = const is seen looking north (west
to the left, P01-NE's east arm and P01-E to the right); a plane x = const is seen looking west (south to the left, P01-NE's north arm
and P01-N to the right). The before kit is drawn in grey under the after kit in colour (P01-NE red, P01-E and P01-N orange, P01-SE and
P01-C purple, P01-ROOF blue, the floor green). Marked: the plan's wall line where the section crosses it on the east side (y = const)
or the north side (x = const) (dashed), the line 1.5 m inside it (dotted), and 6 m (dotted), the room height the plan asks for from
1.5 m in. The sections are given on the command line as x=VALUE or y=VALUE; EVIDENCE.md says where each one stands.

    python3 sections.py KIT_BEFORE KIT_AFTER OUT.png y=16.5 x=15.0 ...
"""
import os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP
finally: sys.argv = argv
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
PIECES = {'P01-NE': '#d33', 'P01-E': '#e98a1c', 'P01-N': '#e98a1c', 'P01-SE': '#8a4fc2', 'P01-C': '#8a4fc2', 'P01-ROOF': '#2a6fd6', 'P01-FLOOR': '#3a9a4a'}


def tris(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); out = []
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; P = np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)
            F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3); out.append(P[F])
    return np.vstack(out)


def cut(T, ax_, v):
    """Segments (h0, z0, h1, z1) where the plane (x or y) = v crosses each triangle; h is the other plan axis."""
    k = 0 if ax_ == 'x' else 1; h = 1 - k
    d = T[:, :, k] - v; s = np.sign(d); m = ~((s > 0).all(1) | (s < 0).all(1)); T, d = T[m], d[m]; segs = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        da, db = d[:, a], d[:, b]; cr = (da * db < 0); t = np.where(cr, da / np.where(cr, da - db, 1), 0)
        segs.append((cr, T[:, a] + (T[:, b] - T[:, a]) * t[:, None]))
    P = []
    for i in range(len(T)):
        pts = [p[i] for cr, p in segs if cr[i]]
        if len(pts) >= 2: P.append((pts[0][h], pts[0][2], pts[1][h], pts[1][2]))
    return np.array(P) if P else np.zeros((0, 4))


def wall_line(ax_, v):
    """Where the line (x or y) = v crosses the plan outline on its far side: the largest y (x = const, the north side) or the largest x
    (y = const, the east side)."""
    O = np.array(MP.O, float); a, b = O, np.roll(O, -1, 0); k = 0 if ax_ == 'x' else 1; h = 1 - k; hs = []
    for p, q in zip(a, b):
        if (p[k] - v) * (q[k] - v) <= 0 and p[k] != q[k]: hs.append(p[h] + (q[h] - p[h]) * (v - p[k]) / (q[k] - p[k]))
    return max(hs) if hs else None


def main():
    kb, ka, dest = sys.argv[1:4]; cuts = [(a.split('=')[0], float(a.split('=')[1])) for a in sys.argv[4:]]
    B = {p: tris(os.path.join(kb, p + '.glb')) for p in PIECES}; A = {p: tris(os.path.join(ka, p + '.glb')) for p in PIECES}
    nr = (len(cuts) + 1) // 2; fig, axs = plt.subplots(nr, 2, figsize=(14, 5.6 * nr), dpi=100); axs = np.atleast_1d(axs).ravel()
    for ax in axs[len(cuts):]: ax.axis('off')
    H0, H1 = 11.5, 25.0
    for ax, (a_, v) in zip(axs, cuts):
        for p in PIECES:
            for s in cut(B[p], a_, v): ax.plot([s[0], s[2]], [s[1], s[3]], color='#b9b9b9', lw=1.0)
        for p, c in PIECES.items():
            for s in cut(A[p], a_, v): ax.plot([s[0], s[2]], [s[1], s[3]], color=c, lw=0.8)
        hw = wall_line(a_, v)
        if hw is not None and H0 < hw - 1.5:
            ax.axvline(hw, color='k', ls='--', lw=0.8); ax.axvline(hw - 1.5, color='k', ls=':', lw=0.8)
            ax.text(hw + 0.05, 0.3, 'plan wall line', fontsize=8); ax.text(hw - 1.45, 0.3, '1.5 m in', fontsize=8)
        else: ax.text(H0 + 0.2, 9.9, 'no plan wall line here', fontsize=7.5)
        ax.axhline(6.0, color='k', ls=':', lw=0.8); ax.text(H0 + 0.1, 6.08, '6 m', fontsize=8)
        ax.set_xlim(H0, H1); ax.set_ylim(-0.5, 10.5); ax.set_aspect('equal')
        ax.set_title(f'section at {a_} = {v:g} m (' + ('looking north; west to the left)' if a_ == 'y' else 'looking west; south to the left)'), fontsize=10)
        ax.set_xlabel(('x (m, plan east)' if a_ == 'y' else 'y (m, plan north)'), fontsize=8); ax.set_ylabel('z (m)', fontsize=8); ax.tick_params(labelsize=8)
    fig.suptitle('Before (grey) and after: P01-NE red, P01-E / P01-N orange, P01-SE / P01-C purple, P01-ROOF blue, floor green', fontsize=11)
    fig.tight_layout(rect=(0, 0, 1, 1 - 0.5 / (5.6 * nr))); fig.savefig(dest); print('wrote', dest)   # room at the top for the title


if __name__ == '__main__':
    main()
