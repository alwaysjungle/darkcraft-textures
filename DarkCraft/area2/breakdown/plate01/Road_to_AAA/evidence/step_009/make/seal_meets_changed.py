#!/usr/bin/env python3
"""Road step 9: which of the leak test's inner wall cells changed between "the roof meets the wall" and not, piece by piece.

The leak test (plate01_kit_leaks.py, its roof seal) counts an inner wall cell as meeting the roof when the roof's underside over it is
no more than 0.25 m above the wall's top (gap = underside minus top <= 0.25; a cell with no roof over it does not meet). The grid, the
tops, the underside and the inner cells are made again from the GLBs with make/roof_seal_room.py's functions (its counts equal the leak
test's in both kits: roof_seal_room.json). For each piece: its inner cells and those that meet, in each kit; and every cell that is an
inner wall cell in either kit and meets in one kit but not the other: its place, its top, the underside and the gap in each kit, and its
distance from the plan's room outline (negative inside).
    python3 seal_meets_changed.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import roof_seal_room as RS
r2 = lambda v: None if v is None or np.isnan(v) else round(float(v), 2)


def main():
    kb, ka, dest = sys.argv[1:4]
    K = {}
    for lab, kd in (('before', kb), ('after', ka)):
        TOP, UND, RTOP, OWN = RS.grid(kd); FLO, R = RS.rules(TOP); G = UND - TOP
        K[lab] = dict(TOP=TOP, UND=UND, OWN=OWN, IN=R['the_leak_test'], G=G, M=(G <= 0.25) & ~np.isnan(G))
    b, a = K['before'], K['after']; pieces = sorted(set(b['OWN'][b['IN']]) | set(a['OWN'][a['IN']]))
    out = {'what': __doc__.split('\n    python3')[0].strip(), 'by_piece': {}}
    for p in pieces:
        ib, ia = b['IN'] & (b['OWN'] == p), a['IN'] & (a['OWN'] == p)
        mb, ma = ib & b['M'], ia & a['M']; ch = (ib | ia) & (mb != ma); cells = []
        for j, i in zip(*np.nonzero(ch)):
            cells.append({'x': float(RS.X[j, i]), 'y': float(RS.Y[j, i]), 'meets': {'before': bool(mb[j, i]), 'after': bool(ma[j, i])},
                          'inner': {'before': bool(ib[j, i]), 'after': bool(ia[j, i])},
                          'top_m': [r2(b['TOP'][j, i]), r2(a['TOP'][j, i])], 'underside_m': [r2(b['UND'][j, i]), r2(a['UND'][j, i])],
                          'gap_m': [r2(b['G'][j, i]), r2(a['G'][j, i])], 'distance_from_the_room_outline_m': round(float(RS.DIST[j, i]), 2)})
        out['by_piece'][p] = {'inner_cells_before_after': [int(ib.sum()), int(ia.sum())], 'meet_before_after': [int(mb.sum()), int(ma.sum())],
                              'meet_only_before': sum(c['meets']['before'] for c in cells), 'meet_only_after': sum(c['meets']['after'] for c in cells),
                              'cells_that_changed_x_y_top_underside_gap_before_and_after_in_from_the_line': cells}
    json.dump(out, open(dest, 'w'), indent=1)
    for p, v in out['by_piece'].items():
        print(p, v['inner_cells_before_after'], v['meet_before_after'], 'only before', v['meet_only_before'], 'only after', v['meet_only_after'])
        for c in v['cells_that_changed_x_y_top_underside_gap_before_and_after_in_from_the_line']:
            print('   ', c['x'], c['y'], 'meets', c['meets']['before'], '->', c['meets']['after'], 'inner', c['inner']['before'], c['inner']['after'],
                  'top', c['top_m'], 'under', c['underside_m'], 'gap', c['gap_m'], 'dist', c['distance_from_the_room_outline_m'])


if __name__ == '__main__':
    main()
