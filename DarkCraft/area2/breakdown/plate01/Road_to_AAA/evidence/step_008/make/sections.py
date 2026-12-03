#!/usr/bin/env python3
"""Road step 8: vertical sections across the west wall, before and after.

Each panel is the kit cut by a vertical plane y = const (plan metres, looking north: west to the left, the room to the right), drawn
from the GLBs' triangles (every triangle that crosses the plane gives one segment, at its node transform, turned to kit space, Z up).
The before kit is drawn in grey under the after kit in colour (P01-W red, P01-SW and P01-NW orange, P01-C purple, P01-ROOF blue, the
floor green). Marked: the plan's wall line where the section crosses it on the west side (dashed), the line 1.5 m inside it, and 6 m
(dotted), the room height the plan asks for from 1.5 m in. The sections are given on the command line (y in plan metres); EVIDENCE.md
says where each one stands against P01-W's span and the bend's fades (the builder's record, roof_bend_record.json).

    python3 sections.py KIT_BEFORE KIT_AFTER OUT.png y [y ...]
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
PIECES = {'P01-W': '#d33', 'P01-SW': '#e98a1c', 'P01-NW': '#e98a1c', 'P01-C': '#8a4fc2', 'P01-ROOF': '#2a6fd6', 'P01-FLOOR': '#3a9a4a'}


def tris(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); out = []
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; P = np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)
            F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3); out.append(P[F])
    return np.vstack(out)


def cut(T, y):
    """Segments (x0, z0, x1, z1) where the plane y crosses each triangle."""
    d = T[:, :, 1] - y; s = np.sign(d); m = ~((s > 0).all(1) | (s < 0).all(1)); T, d = T[m], d[m]; segs = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        da, db = d[:, a], d[:, b]; cr = (da * db < 0); t = np.where(cr, da / np.where(cr, da - db, 1), 0)
        segs.append((cr, T[:, a] + (T[:, b] - T[:, a]) * t[:, None]))
    P = []
    for i in range(len(T)):
        pts = [p[i] for cr, p in segs if cr[i]]
        if len(pts) >= 2: P.append((pts[0][0], pts[0][2], pts[1][0], pts[1][2]))
    return np.array(P) if P else np.zeros((0, 4))


def wall_line_x(y):
    """Where the horizontal line y crosses the plan outline on its west side (the smallest x)."""
    O = np.array(MP.O, float); a, b = O, np.roll(O, -1, 0); xs = []
    for p, q in zip(a, b):
        if (p[1] - y) * (q[1] - y) <= 0 and p[1] != q[1]: xs.append(p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]))
    return min(xs) if xs else None


def main():
    kb, ka, dest = sys.argv[1:4]; ys = [float(v) for v in sys.argv[4:]]
    B = {p: tris(os.path.join(kb, p + '.glb')) for p in PIECES}; A = {p: tris(os.path.join(ka, p + '.glb')) for p in PIECES}
    nr = (len(ys) + 1) // 2; fig, axs = plt.subplots(nr, 2, figsize=(14, 5.2 * nr), dpi=100); axs = np.atleast_1d(axs).ravel()
    for ax in axs[len(ys):]: ax.axis('off')
    for ax, y in zip(axs, ys):
        for p in PIECES:
            for s in cut(B[p], y): ax.plot([s[0], s[2]], [s[1], s[3]], color='#b9b9b9', lw=1.0)
        for p, c in PIECES.items():
            for s in cut(A[p], y): ax.plot([s[0], s[2]], [s[1], s[3]], color=c, lw=0.8)
        xw = wall_line_x(y)
        if xw is not None and xw + 1.5 < 12:
            ax.axvline(xw, color='k', ls='--', lw=0.8); ax.axvline(xw + 1.5, color='k', ls=':', lw=0.8)
            ax.text(xw - 1.6, 0.3, 'plan wall line', fontsize=8); ax.text(xw + 1.55, 0.3, '1.5 m in', fontsize=8)
        else: ax.text(-0.3, 9.9, 'no plan wall line: y = %g does not cross the plan outline' % y, fontsize=7.5)
        ax.axhline(6.0, color='k', ls=':', lw=0.8); ax.text(-0.4, 6.08, '6 m', fontsize=8)
        ax.set_xlim(-0.5, 12); ax.set_ylim(-0.5, 10.5); ax.set_aspect('equal'); ax.set_title(f'section at y = {y:g} m (looking north; west to the left)', fontsize=10)
        ax.set_xlabel('x (m, plan east)', fontsize=8); ax.set_ylabel('z (m)', fontsize=8); ax.tick_params(labelsize=8)
    fig.suptitle('Before (grey) and after: P01-W red, P01-SW / P01-NW orange, P01-C purple, P01-ROOF blue, floor green', fontsize=11)
    fig.tight_layout(); fig.savefig(dest); print('wrote', dest)


if __name__ == '__main__':
    main()
