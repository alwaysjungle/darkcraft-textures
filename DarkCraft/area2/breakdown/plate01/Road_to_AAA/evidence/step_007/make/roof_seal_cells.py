#!/usr/bin/env python3
"""Road step 7: the leak test's roof seal, cell by cell, to find where its median gap changed. After this step the scorecard's median
wall-top gap (leaks.json roof_seal.gap_m_p10_p50_p90, the middle value) reads 0.37 m (0.09 before) and P01-S's cells that meet the roof
0.267 (0.773 before). leaks.json keeps only the summaries, so this script makes the seal's grid again from the GLBs and splits it.

The grid is plate01_kit_leaks.py's: 0.25 m cells over x 0-24, y 0-24, read at each cell's centre. A cell's top is the highest surface
of every GLB but P01-ROOF and P01-DRESSING (its piece is the cell's owner); its roof underside is the lowest P01-ROOF surface above
z = -1. Floor cells have their top under 1.6 m; inner wall cells have their top above 3 m and touch a floor cell (3 x 3); a cell meets
when its gap (roof underside minus top) is at most 0.25 m. The leak test casts BVH rays; this script crosses the same vertical lines
with every triangle (plate01_roof_bend.hits, as make/fin_under_roof.py), so a line that grazes a triangle's edge can fall either way:
the counts it gives are printed beside the leak test's.

Reported per kit: the summaries as the leak test gives them, made again here; P01-S's inner wall cells split into the fin (P01-S's east
side wall, the cells between x 13.4 and 15.5, from the south wall north: make/fin_under_roof.py) and the rest, with their gaps; and the overall median gap and share
that meets without the fin's cells.
    python3 roof_seal_cells.py KIT_BEFORE KIT_AFTER LEAKS_BEFORE.json LEAKS_AFTER.json OUT.json
"""
import json, os, sys
import numpy as np, cv2
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T, plate01_roof_bend as RB
C4, N4 = 0.25, 96


def grid(kit_dir):
    K = T.load_kit(kit_dir); names = K['names']; TOP = np.full((N4, N4), -np.inf); OWN = np.full((N4, N4), '', object); UND = np.full((N4, N4), np.nan)
    for k, nm in enumerate(names):
        if nm == 'P01-DRESSING': continue
        sel = K['piece'] == k; n = int(sel.sum()); P = np.vstack([K['A'][sel], K['B'][sel], K['C'][sel]]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
        H = RB.hits(P, F, 0.0, 0.0, C4, N4, N4)
        if nm == 'P01-ROOF': UND = RB.first_above(H, N4, N4, -1.0); continue
        t = RB.top_of(H, N4, N4); up = ~np.isnan(t) & (t > TOP); TOP[up] = t[up]; OWN[up] = nm
    TOP[np.isinf(TOP)] = np.nan
    FLO = (TOP < 1.6) & ~np.isnan(TOP); INNER = (TOP > 3.0) & (cv2.dilate(FLO.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0)
    G = UND - TOP; meets = (G <= 0.25) & ~np.isnan(G); JJ, II = np.mgrid[0:N4, 0:N4]; X, Y = (II + 0.5) * C4, (JJ + 0.5) * C4
    return TOP, UND, OWN, INNER, G, meets, X, Y


def summ(sel, G, meets, TOP, UND):
    g = G[sel & ~np.isnan(G)]
    return {'inner_wall_cells': int(sel.sum()), 'meets_within_0_25m': round(float(meets[sel].mean()), 3) if sel.any() else None,
            'no_roof_over_the_wall': round(float(np.isnan(UND[sel]).mean()), 3) if sel.any() else None,
            'gap_m_p10_p50_p90': [round(float(v), 2) for v in np.percentile(g, [10, 50, 90])] if len(g) else None,
            'wall_top_m_p10_p50_p90': [round(float(v), 2) for v in np.percentile(TOP[sel], [10, 50, 90])] if sel.any() else None}


def kit(kit_dir, leaks_path):
    TOP, UND, OWN, INNER, G, meets, X, Y = grid(kit_dir); L = json.load(open(leaks_path))['roof_seal']
    S = INNER & (OWN == 'P01-S'); FIN = S & (X >= 13.4) & (X <= 15.5)
    out = {'made_again_here': {'all': summ(INNER, G, meets, TOP, UND), 'P01-S': summ(S, G, meets, TOP, UND)},
           'the_leak_test_gives': {'all': {k: L[k] for k in ('inner_wall_cells', 'meets_within_0_25m', 'no_roof_over_the_wall', 'gap_m_p10_p50_p90', 'wall_top_m_p10_p50_p90')},
                                   'P01-S': L['by_piece'].get('P01-S')},
           'P01-S_the_fin': {**summ(FIN, G, meets, TOP, UND), 'x_m': [float(X[FIN].min()), float(X[FIN].max())] if FIN.any() else None,
                             'y_m': [float(Y[FIN].min()), float(Y[FIN].max())] if FIN.any() else None},
           'P01-S_the_rest': {**summ(S & ~FIN, G, meets, TOP, UND), 'x_m': [float(X[S & ~FIN].min()), float(X[S & ~FIN].max())] if (S & ~FIN).any() else None},
           'all_but_the_fin': summ(INNER & ~FIN, G, meets, TOP, UND),
           'P01-S_the_rest_cells_that_do_not_meet': [[float(X[j, i]), float(Y[j, i]), round(float(TOP[j, i]), 2), None if np.isnan(UND[j, i]) else round(float(UND[j, i]), 2)]
                                                    for j, i in zip(*np.nonzero(S & ~FIN & ~meets))]}
    return out


def main():
    kb, ka, lb, la, dest = sys.argv[1:6]
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': kit(kb, lb), 'after': kit(ka, la)}
    json.dump(rep, open(dest, 'w'), indent=1)
    for t in ('before', 'after'):
        print(t); [print('  ', k, json.dumps(v)) for k, v in rep[t].items()]


if __name__ == '__main__':
    main()
