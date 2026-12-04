#!/usr/bin/env python3
"""Road step 9: where P01-NE's faces stand, and how high its ledges in the room are, in each kit.

On the 0.25 m grid of make/wall_top_cover.py (x and y 0-24 m; per cell, the highest surface of every piece but the roof and the
dressing, and the piece it belongs to), with P01-NE's highest top in the kit:
  - the north arm's face: per column of x from 15.5 to 22.2 m, the first cell going north from y 20 m that is P01-NE's and whose top is
    within 0.6 m of that highest top (plate01_roof_bend's BAND), as cell centres: min, median, max of its y;
  - the east arm's face: per row of y from 16 to 21.75 m, the first such cell going east from x 19 m: min, median, max of its x;
  - the ledges: P01-NE's cells inside the plan's outline (plate01_map_pieces.O), all of them under 2.5 m high in both kits: how many,
    where (x, y extent of the cell centres), and their tops' p10, p50 and p90.
    python3 ne_faces_ledges.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np, cv2
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import wall_top_cover as W, ceiling_over_floor as C
r3 = lambda v: round(float(v), 3)


def one(kd, D):
    TOP, OWN, UND, RT, INNER = W.grid(kd); c, n = W.C4, W.N4; ne = OWN == 'P01-NE'; hi = float(np.nanmax(np.where(ne, TOP, np.nan))); band = hi - 0.6
    nc = [(j, i) for i in range(int(15.5 / c), int(22.2 / c)) for j in [next((j for j in range(int(20 / c), n) if ne[j, i] and TOP[j, i] > band), None)] if j is not None]
    ec = [(j, i) for j in range(int(16 / c), int(21.75 / c)) for i in [next((i for i in range(int(19 / c), n) if ne[j, i] and TOP[j, i] > band), None)] if i is not None]
    north = [(j + 0.5) * c for j, i in nc]; east = [(i + 0.5) * c for j, i in ec]
    behind = lambda cells: [r3(-max(D[j, i] for j, i in cells)), r3(-min(D[j, i] for j, i in cells))]
    J, I = np.mgrid[0:n, 0:n]; X, Y = (I + 0.5) * c, (J + 0.5) * c; led = ne & (D > 0)
    return {'P01_NE_top_m_max': r3(hi),
            'north_arm_face_y_m_min_p50_max': [r3(min(north)), r3(np.median(north)), r3(max(north))], 'north_arm_columns': len(north), 'north_arm_face_behind_the_plan_line_m_min_max': behind(nc),
            'east_arm_face_x_m_min_p50_max': [r3(min(east)), r3(np.median(east)), r3(max(east))], 'east_arm_rows': len(east), 'east_arm_face_behind_the_plan_line_m_min_max': behind(ec),
            'ledges_inside_the_plan_outline': {'cells': int(led.sum()), 'x_m': [r3(X[led].min()), r3(X[led].max())], 'y_m': [r3(Y[led].min()), r3(Y[led].max())],
                                               'top_m_max': r3(TOP[led].max()), 'top_m_p10_p50_p90': [r3(v) for v in np.percentile(TOP[led], [10, 50, 90])]}}


def main():
    kb, ka, dest = sys.argv[1:4]; c, n = W.C4, W.N4; J, I = np.mgrid[0:n, 0:n]; X, Y = (I + 0.5) * c, (J + 0.5) * c
    D = np.array([[cv2.pointPolygonTest(C.O, (float(x), float(y)), True) for x, y in zip(rx, ry)] for rx, ry in zip(X, Y)])
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': one(kb, D), 'after': one(ka, D)}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: rep[k] for k in ('before', 'after')}))


if __name__ == '__main__':
    main()
