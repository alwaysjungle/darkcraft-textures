#!/usr/bin/env python3
"""Road step 8: the west slot, row by row, before and after. The plan's row for this step says "A slot opens at 4.5-5 m": the leak
test's level rays leave the room there (plate01_kit_leaks.py; step 30, "No light leaks at walking height", owns them). It is where
P01-W's north end meets P01-NW's low south end, under the roof's west edge.

On the leak test's grid (0.25 m cells, read at each cell's centre; make/roof_seal_room.py's grid: a cell's top is the highest surface of
every GLB but P01-ROOF and P01-DRESSING, its roof the lowest P01-ROOF surface above z = -1), for every row of cells from y 14.5 to 19 m,
over the cells west of x 2.75 (behind the plan's wall line there, which runs at x 2.37-3.81 over these rows): the highest wall top in the
row (its piece and x) and the lowest roof underside in the row. Where the lowest roof underside is above the highest wall top, the row
has an open band of that height: a line of sight from the room can pass west over every wall top in the row and under the whole roof,
out past the kit's west edge (x 0). Where it is below, the roof comes down at least to the wall's highest top somewhere in the row.
It is a coarse test (the highest top and the lowest underside need not stand at the same x); the leak test's level rays and
make/west_rim_seal.py's ray fans are the direct ones.
    python3 west_slot.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import roof_seal_room as RS

X_MAX, Y0, Y1 = 2.75, 14.5, 19.0


def rows(kd):
    TOP, UND, RTOP, OWN = RS.grid(kd); i1 = int(X_MAX / RS.C4); out = []
    for j in range(int(Y0 / RS.C4), int(Y1 / RS.C4)):
        t, u = TOP[j, :i1], UND[j, :i1]; k = int(np.nanargmax(t)); um = float(np.nanmin(u)) if np.isfinite(u).any() else None
        out.append({'y': round(float(RS.Y[j, 0]), 3), 'wall_top_max_m': round(float(t[k]), 2), 'its_piece': OWN[j, k], 'at_x': round(float(RS.X[j, k]), 3),
                    'roof_underside_min_m': None if um is None else round(um, 2), 'open_band_m': None if um is None else round(um - float(t[k]), 2)})
    return out


def summary(R):
    op = [r for r in R if r['open_band_m'] is not None and r['open_band_m'] > 0]
    return {'rows_open': len(op), 'open_rows_y_m': [op[0]['y'], op[-1]['y']] if op else None,
            'open_band_m_min_max': [min(r['open_band_m'] for r in op), max(r['open_band_m'] for r in op)] if op else None,
            'their_wall_top_m_min_max': [min(r['wall_top_max_m'] for r in op), max(r['wall_top_max_m'] for r in op)] if op else None,
            'their_roof_underside_m_min_max': [min(r['roof_underside_min_m'] for r in op), max(r['roof_underside_min_m'] for r in op)] if op else None,
            'their_pieces': sorted({r['its_piece'] for r in op})}


def main():
    kb, ka, dest = sys.argv[1:4]; B, A = rows(kb), rows(ka)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': summary(B), 'after': summary(A), 'rows_before': B, 'rows_after': A}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: rep[k] for k in ('before', 'after')}, indent=1))


if __name__ == '__main__':
    main()
