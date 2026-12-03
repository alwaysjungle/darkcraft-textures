#!/usr/bin/env python3
"""Road step 7: P01-S's east side wall (the 'fin', x 13.71-15.21, running north from the south wall to y 9.5, the part of P01-S that
stands in the plan's open floor, step 14's subject) under the roof, before and after this step.

The leak test's roof seal (leaks_*.json roof_seal.by_piece['P01-S']) finds P01-S's inner wall cells (wall top above 3 m, next to the
floor) and asks whether the roof comes down to within 0.25 m of each one's top. Its share fell from 0.773 to 0.267 and the gap's
median over P01-S's cells rose from -0.02 to 2.24 m; roof_seal_map_after.png draws the fin's two sides red. This script measures the
fin directly from the GLBs: on a 0.1 m grid over x 13.0-16.0, y 0-10.5 (vertical lines through the cell centres, every triangle of
each GLB at its node transform, in kit space), P01-S's top (its highest surface) and the roof's underside (the lowest P01-ROOF surface
above 0.5 m). The fin's cells are those where P01-S's top is above 3 m between x 13.6 and 15.3. Each is placed against the plan's
outline (plate01_roof_bend._room_inside: metres into the room from the wall line; negative is outside). Reported per kit: the fin's
cells inside and outside the outline; their top, the roof's underside over them and the gap between (p5/p50/p95); and, every 1 m of
y, the fin's highest top, the roof's lowest underside over it and the cells with no roof over them.
    python3 fin_under_roof.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB, plate01_roof_bend as RB
X0, Y0, CELL, NX, NY = 13.0, 0.0, 0.1, 30, 105


def load(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Fs, off = [], [], 0
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            if pr.get('mode', 4) != 4: continue
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
            M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Fs.append(F + off); off += len(P)
    return np.vstack(Ps), np.vstack(Fs)


def fin(kit_dir):
    SV, SF = load(os.path.join(kit_dir, 'P01-S.glb')); RV, RF = load(os.path.join(kit_dir, 'P01-ROOF.glb'))
    top = RB.top_of(RB.hits(SV, SF, X0, Y0, CELL, NX, NY), NY, NX); und = RB.first_above(RB.hits(RV, RF, X0, Y0, CELL, NX, NY), NY, NX, 0.5)
    xs = X0 + (np.arange(NX) + 0.5) * CELL; ys = Y0 + (np.arange(NY) + 0.5) * CELL; XX, YY = np.meshgrid(xs, ys)
    m = (top > 3.0) & (XX >= 13.6) & (XX <= 15.3); ins = np.full((NY, NX), np.nan); ins[m] = RB._room_inside(np.c_[XX[m], YY[m]])
    pc = lambda a: [round(float(v), 2) for v in np.percentile(a, [5, 50, 95])] if len(a) else None
    out = {}
    for tag, sel in (('inside_the_plan_outline', m & (ins > 0)), ('outside_it', m & (ins <= 0))):
        t, u = top[sel], und[sel]; ok = ~np.isnan(u)
        out[tag] = {'cells': int(sel.sum()), 'y_m_min_max': [round(float(YY[sel].min()), 2), round(float(YY[sel].max()), 2)] if sel.any() else None,
                    'fin_top_m_p5_p50_p95': pc(t), 'roof_underside_m_p5_p50_p95': pc(u[ok]), 'gap_m_p5_p50_p95': pc((u - t)[ok]), 'cells_with_no_roof_over_them': int((~ok).sum())}
    rows = []
    for y in range(0, 11):
        sel = m & (YY >= y) & (YY < y + 1)
        if not sel.any(): continue
        u = und[sel]; rows.append({'y_m': [y, y + 1], 'cells': int(sel.sum()), 'fin_top_m_max': round(float(top[sel].max()), 2),
                                   'roof_underside_m_min': round(float(np.nanmin(u)), 2) if np.isfinite(u).any() else None, 'cells_with_no_roof': int(np.isnan(u).sum()),
                                   'inside_the_outline_cells': int((ins[sel] > 0).sum())})
    out['every_1_m_of_y'] = rows; return out


def main():
    kb, ka, dest = sys.argv[1:4]; rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': fin(kb), 'after': fin(ka)}
    json.dump(rep, open(dest, 'w'), indent=1)
    for t in ('before', 'after'): print(t, json.dumps({k: v for k, v in rep[t].items() if k != 'every_1_m_of_y'}))


if __name__ == '__main__':
    main()
