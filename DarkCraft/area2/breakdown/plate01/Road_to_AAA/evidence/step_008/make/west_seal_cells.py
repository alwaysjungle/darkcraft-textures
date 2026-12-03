#!/usr/bin/env python3
"""Road step 8: the leak test's roof seal over P01-W, cell by cell, before and after: why its share of inner wall cells where the roof
"meets within 0.25 m" changed.

The grid is the leak test's (plate01_kit_leaks.py, roof_seal), made again from the GLBs by make/roof_seal_room.py (0.25 m cells over
x 0-24, y 0-24, read at each cell's centre). A cell's top is the highest surface of every GLB but P01-ROOF and P01-DRESSING (its piece
owns the cell); its roof is the lowest P01-ROOF surface above z = -1; its gap is roof minus top. Floor cells have their top under 1.6 m;
inner wall cells have their top above 3 m and touch a floor cell (3 x 3). The leak test counts a cell as meeting the roof when its gap is at
most 0.25 m (the roof's lowest surface over it at most 0.25 m above its top, or below it).

For each kit, every inner wall cell that P01-W owns: its place, top, roof, gap, whether it meets, its signed distance from the plan's room
outline (negative inside; roof_seal_room.outline_distance), the floor cells it touches (how many, their lowest and highest top, and
whether any is inside the outline), and its class:
  - face top: its top within 0.6 m of P01-W's highest top in its row of cells (the same y), so it is the top of the wall's face;
  - ledge: lower than that, a step of the wall standing in front of the face.
Reported per kit and class: the cells, those that meet, those with no roof, and the gap p10/p50/p90; and the cells that are inner wall
cells in one kit only, or meet in one kit only, listed.
    python3 west_seal_cells.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np, cv2
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import roof_seal_room as RS

PID = 'P01-W'


def cells(kd):
    TOP, UND, RTOP, OWN = RS.grid(kd); FLO, R = RS.rules(TOP); INNER = R['the_leak_test']
    m = INNER & (OWN == PID); out = {}
    rowmax = {j: np.nanmax(np.where(OWN[j] == PID, TOP[j], np.nan)) for j in set(np.where(m)[0])}
    for j, i in zip(*np.where(m)):
        top, und = float(TOP[j, i]), UND[j, i]; gap = None if np.isnan(und) else float(und - top)
        nb = FLO[max(j - 1, 0):j + 2, max(i - 1, 0):i + 2]; nt = TOP[max(j - 1, 0):j + 2, max(i - 1, 0):i + 2][nb]
        nd = RS.DIST[max(j - 1, 0):j + 2, max(i - 1, 0):i + 2][nb]
        out[(int(j), int(i))] = {'x': round(float(RS.X[j, i]), 3), 'y': round(float(RS.Y[j, i]), 3), 'top_m': round(top, 3),
                                 'roof_m': None if gap is None else round(float(und), 3), 'gap_m': None if gap is None else round(gap, 3),
                                 'meets': gap is not None and gap <= 0.25, 'from_the_room_outline_m': round(float(RS.DIST[j, i]), 2),
                                 'class': 'face top' if top >= rowmax[j] - 0.6 else 'ledge',
                                 'its_rows_highest_P01-W_top_m': round(float(rowmax[j]), 3),
                                 'floor_cells_touched': int(nb.sum()), 'their_top_m_min_max': [round(float(nt.min()), 2), round(float(nt.max()), 2)],
                                 'any_of_them_inside_the_outline': bool((nd <= 0).any())}
    return out


def summary(C):
    r = {}
    for cl in ('face top', 'ledge', 'all'):
        v = [c for c in C.values() if cl == 'all' or c['class'] == cl]; g = [c['gap_m'] for c in v if c['gap_m'] is not None]
        r[cl] = {'cells': len(v), 'meet': sum(c['meets'] for c in v), 'no_roof': sum(c['gap_m'] is None for c in v),
                 'gap_m_p10_p50_p90': [round(float(q), 2) for q in np.percentile(g, [10, 50, 90])] if g else None,
                 'top_m_min_max': [min(c['top_m'] for c in v), max(c['top_m'] for c in v)] if v else None,
                 'y_m_min_max': [min(c['y'] for c in v), max(c['y'] for c in v)] if v else None}
    return r


def main():
    kb, ka, dest = sys.argv[1:4]
    B, A = cells(kb), cells(ka)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': summary(B), 'after': summary(A)}
    key = lambda c: (c['y'], c['x'])
    rep['inner_cells_before_only'] = sorted((B[k] for k in B if k not in A), key=key)
    rep['inner_cells_after_only'] = sorted((A[k] for k in A if k not in B), key=key)
    both = [k for k in A if k in B]
    rep['meet_before_not_after'] = sorted(({'before': B[k], 'after': A[k]} for k in both if B[k]['meets'] and not A[k]['meets']), key=lambda d: key(d['after']))
    rep['meet_after_not_before'] = sorted(({'before': B[k], 'after': A[k]} for k in both if A[k]['meets'] and not B[k]['meets']), key=lambda d: key(d['after']))
    rep['cells_before'] = sorted(B.values(), key=key); rep['cells_after'] = sorted(A.values(), key=key)
    json.dump(rep, open(dest, 'w'), indent=1)
    print(json.dumps({k: rep[k] for k in ('before', 'after')}, indent=1))
    for k in ('inner_cells_before_only', 'inner_cells_after_only'):
        print(k, [(c['x'], c['y'], c['top_m'], c['gap_m'], c['class']) for c in rep[k]])
    for k in ('meet_before_not_after', 'meet_after_not_before'):
        print(k, [(d['after']['x'], d['after']['y'], d['before']['top_m'], d['before']['gap_m'], d['after']['top_m'], d['after']['gap_m'], d['after']['class']) for d in rep[k]])


if __name__ == '__main__':
    main()
