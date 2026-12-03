#!/usr/bin/env python3
"""Road step 7: vertical sections across the south wall, before and after.

Each panel is the kit cut by a vertical plane x = const (plan metres, looking east: south to the left, the room to the right), drawn
from the GLBs' triangles (every triangle that crosses the plane gives one segment, at its node transform, turned to kit space, Z up).
The before kit is drawn in grey under the after kit in colour (P01-S red, P01-SW and P01-SE orange, P01-C purple, P01-ROOF blue, the
floor green). Marked: the plan's wall line where the section crosses it on the south side (dashed), the line 1.5 m inside it, and 6 m
(dotted), the room height the plan asks for from 1.5 m in. Where the plane crosses the outline only north of the panel (x 20.2 and 20.8:
the outline turns north at x 18.76) or not at all (east of x 20.9), the panel says so instead. The default sections: in the fade past P01-S's west end (over P01-SW, x
6.71-9.71); in P01-S's span (x 9.71-15.21): its west part, its alcove, the bay's east side, and its east side wall (the part standing in
the open floor, x 13.71-15.21); along the run where the bend stays full onto P01-SE's south back rim (x 15.21-19.71); in the fade past
it (x 19.71-22.71); and across the roof's cut-back south-east corner, where the roof's edge stops short of the face line and droops
(the skirt, edge points x 20.54-22.39).

    python3 sections.py KIT_BEFORE KIT_AFTER OUT.png [x ...]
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
PIECES = {'P01-S': '#d33', 'P01-SW': '#e98a1c', 'P01-SE': '#e98a1c', 'P01-C': '#8a4fc2', 'P01-ROOF': '#2a6fd6', 'P01-FLOOR': '#3a9a4a'}


def tris(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); out = []
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; P = np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)
            F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3); out.append(P[F])
    return np.vstack(out)


def cut(T, x):
    """Segments (y0, z0, y1, z1) where the plane x crosses each triangle."""
    d = T[:, :, 0] - x; s = np.sign(d); m = ~((s > 0).all(1) | (s < 0).all(1)); T, d = T[m], d[m]; segs = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        da, db = d[:, a], d[:, b]; cr = (da * db < 0); t = np.where(cr, da / np.where(cr, da - db, 1), 0)
        segs.append((cr, T[:, a] + (T[:, b] - T[:, a]) * t[:, None]))
    P = []
    for i in range(len(T)):
        pts = [p[i] for cr, p in segs if cr[i]]
        if len(pts) >= 2: P.append((pts[0][1], pts[0][2], pts[1][1], pts[1][2]))
    return np.array(P) if P else np.zeros((0, 4))


def wall_line_y(x):
    """Where the vertical line x crosses the plan outline on its south side (the smallest y)."""
    O = np.array(MP.O, float); a, b = O, np.roll(O, -1, 0); ys = []
    for p, q in zip(a, b):
        if (p[0] - x) * (q[0] - x) <= 0 and p[0] != q[0]: ys.append(p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0]))
    return min(ys) if ys else None


def main():
    kb, ka, dest = sys.argv[1:4]; xs = [float(v) for v in sys.argv[4:]] or [8.2, 10.4, 11.6, 12.8, 13.7, 14.4, 15.0, 15.8, 17.5, 19.2, 20.2, 20.8, 21.4, 22.0]
    B = {p: tris(os.path.join(kb, p + '.glb')) for p in PIECES}; A = {p: tris(os.path.join(ka, p + '.glb')) for p in PIECES}
    nr = (len(xs) + 1) // 2; fig, axs = plt.subplots(nr, 2, figsize=(14, 5.2 * nr), dpi=100); axs = np.atleast_1d(axs).ravel()
    for ax in axs[len(xs):]: ax.axis('off')
    for ax, x in zip(axs, xs):
        for p in PIECES:
            for s in cut(B[p], x): ax.plot([s[0], s[2]], [s[1], s[3]], color='#b9b9b9', lw=1.0)
        for p, c in PIECES.items():
            for s in cut(A[p], x): ax.plot([s[0], s[2]], [s[1], s[3]], color=c, lw=0.8)
        yw = wall_line_y(x)
        if yw is not None and yw + 1.5 < 11:
            ax.axvline(yw, color='k', ls='--', lw=0.8); ax.axvline(yw + 1.5, color='k', ls=':', lw=0.8)
            ax.text(yw - 1.6, 0.3, 'plan wall line', fontsize=8); ax.text(yw + 1.55, 0.3, '1.5 m in', fontsize=8)
        else:   # the plane does not cross the room's south outline in the panel: say where it does cross the outline, if anywhere
            ax.text(-1.3, 9.9, 'no plan wall line in this panel: the plan outline crosses x = %g only at y %s' % (x, f'{yw:.2f} and north' if yw is not None else '(nowhere)') if yw is not None
                    else 'no plan wall line: x = %g is east of the plan outline (outside the room)' % x, fontsize=7.5)
        ax.axhline(6.0, color='k', ls=':', lw=0.8); ax.text(-1.4, 6.08, '6 m', fontsize=8)
        ax.set_xlim(-1.5, 11); ax.set_ylim(-0.5, 10.5); ax.set_aspect('equal'); ax.set_title(f'section at x = {x:g} m (looking east; south to the left)', fontsize=10)
        ax.set_xlabel('y (m, plan north)', fontsize=8); ax.set_ylabel('z (m)', fontsize=8); ax.tick_params(labelsize=8)
    fig.suptitle('Before (grey) and after: P01-S red, P01-SW / P01-SE orange, P01-C purple, P01-ROOF blue, floor green', fontsize=11)
    fig.tight_layout(); fig.savefig(dest); print('wrote', dest)


if __name__ == '__main__':
    main()
