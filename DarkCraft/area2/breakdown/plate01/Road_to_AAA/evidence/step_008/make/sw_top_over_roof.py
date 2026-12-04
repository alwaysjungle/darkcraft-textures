#!/usr/bin/env python3
"""Road step 8: where a wall's top stands above the roof's top, along the bend's south fade over P01-SW.

The bend over P01-W fades out over P01-SW (y 5.3-8.3; kit.json pieces.P01-ROOF.rim_bent_onto['P01-W']), so the roof there comes down
part of the way, onto a wall this step did not touch. Seen from outside (V_aerial, aerial_west_edge.jpg), the clay after shows a block
standing above the roof's top along its west edge. This finds it. On a 0.1 m plan grid over x -0.5 to 3.0 and y 5.0 to 10.0 m, a
vertical line at each cell centre is crossed with every triangle of P01-ROOF, P01-SW and P01-W (every primitive at its node
transform, in kit space, Z up), in each kit: the roof's highest crossing is its top there, its lowest its underside, and a wall's
highest crossing is its top. Reported per kit, for each wall: the cells under the roof (a roof crossing in the line) whose wall top
stands above the roof's top, with their extent, the wall's top there and the roof's top and underside there; and, for the cells
where it does in the kit after, the roof's top there in the kit before.
    python3 sw_top_over_roof.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB

XS = np.round(np.arange(-0.45, 3.0, 0.1), 2); YS = np.round(np.arange(5.05, 10.0, 0.1), 2); WALLS = ('P01-SW', 'P01-W')


def load(path):
    """Every triangle of a GLB in kit space (x, y, z with z up), as (n, 3, 3)."""
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); T = []
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
            P = np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)
            I = WT._acc(J, BIN, pr['indices']).astype(np.int64).reshape(-1, 3) if 'indices' in pr else np.arange(len(P)).reshape(-1, 3)
            T.append(P[I])
    T = np.concatenate(T); lo, hi = T[:, :, :2].min(1), T[:, :, :2].max(1)
    keep = (hi[:, 0] >= XS[0] - 0.1) & (lo[:, 0] <= XS[-1] + 0.1) & (hi[:, 1] >= YS[0] - 0.1) & (lo[:, 1] <= YS[-1] + 0.1)
    return T[keep]


def crossings(T, x, y):
    """The heights where the vertical line at (x, y) crosses the triangles T."""
    a, b, c = T[:, 0], T[:, 1], T[:, 2]
    d = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]); ok = np.abs(d) > 1e-12
    w1 = (b[:, 0] - x) * (c[:, 1] - y) - (b[:, 1] - y) * (c[:, 0] - x)
    w2 = (c[:, 0] - x) * (a[:, 1] - y) - (c[:, 1] - y) * (a[:, 0] - x)
    w3 = (a[:, 0] - x) * (b[:, 1] - y) - (a[:, 1] - y) * (b[:, 0] - x)
    s = np.sign(d); i = np.where(ok & (w1 * s >= 0) & (w2 * s >= 0) & (w3 * s >= 0))[0]
    return (w1[i] * a[i, 2] + w2[i] * b[i, 2] + w3[i] * c[i, 2]) / d[i]


def grids(kit):
    """Per cell: the roof's top and underside, and each wall's top (NaN where the line misses it)."""
    out = {}
    for name in ('P01-ROOF',) + WALLS:
        T = load(os.path.join(kit, name + '.glb')); top = np.full((len(YS), len(XS)), np.nan); bot = top.copy()
        for j, y in enumerate(YS):
            for i, x in enumerate(XS):
                z = crossings(T, x, y)
                if len(z): top[j, i], bot[j, i] = z.max(), z.min()
        out[name] = (top, bot)
    return out


def rng(v):
    v = v[np.isfinite(v)]; return [round(float(v.min()), 2), round(float(v.max()), 2)] if len(v) else None


def main():
    kb, ka, dest = sys.argv[1:4]
    G = {'before': grids(kb), 'after': grids(ka)}; rep = {'what': __doc__.split('\n    python3')[0].strip(), 'grid_m': 0.1,
                                                          'x_m': [float(XS[0]), float(XS[-1])], 'y_m': [float(YS[0]), float(YS[-1])]}
    yy, xx = np.meshgrid(YS, XS, indexing='ij')
    for k, g in G.items():
        rt, rb = g['P01-ROOF']; rep[k] = {}
        for w in WALLS:
            wt = g[w][0]; m = np.isfinite(rt) & np.isfinite(wt) & (wt > rt)
            rep[k][w] = {'cells_under_the_roof_whose_wall_top_stands_above_the_roofs_top': int(m.sum()),
                         'x_m': rng(xx[m]), 'y_m': rng(yy[m]), 'wall_top_m': rng(wt[m]), 'roof_top_m': rng(rt[m]), 'roof_underside_m': rng(rb[m]),
                         'wall_top_over_the_roofs_top_m_max': round(float((wt - rt)[m].max()), 2) if m.any() else None}
    rt0 = G['before']['P01-ROOF'][0]
    for w in WALLS:
        m = np.isfinite(G['after']['P01-ROOF'][0]) & np.isfinite(G['after'][w][0]) & (G['after'][w][0] > G['after']['P01-ROOF'][0])
        rep['after'][w]['the_same_cells_roof_top_before_m'] = rng(rt0[m])
        rep['after'][w]['the_same_cells_wall_top_before_m'] = rng(G['before'][w][0][m])
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in rep.items() if k != 'what'}, indent=1))


if __name__ == '__main__':
    main()
