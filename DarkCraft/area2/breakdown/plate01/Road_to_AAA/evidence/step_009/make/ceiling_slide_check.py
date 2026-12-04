#!/usr/bin/env python3
"""Road step 9: is the change of the ceiling's height over a floor cell the slide (the ceiling's hollows and lobes moved past the cell
in plan), or the ceiling coming down?

`ceiling_over_floor.json` reads the ceiling over each floor cell of the builder's 0.25 m grid (the roof's lowest surface above z = -1,
at the cell's centre) in both kits. Where the draw moved the ceiling sideways, that reading changes even if the ceiling kept its
height, because another part of its lumpy underside is now over the cell. This takes the floor cells inside the plan outline whose
ceiling moved by more than 5 cm (`ceiling_over_floor.py`'s grid and floor rule, made again with the same functions), and for each:
  - the local slide: the median plan move (x, y) of the roof's down-facing triangles (normal z below -0.3 before the step) whose
    centroids, after the step, lie within 0.4 m of the cell's centre (the triangles are the same in both kits, in the same file order;
    `same_shape.json`);
  - the ceiling before, read where the slide came from: the roof before, rasterised every 5 cm (the same rasteriser, lowest surface
    above z = -1), at the cell's centre less that move (nearest 5 cm cell);
  - so three heights: before at the cell, after at the cell, and before where the slide came from.
For the cells by how far in from the plan wall line (under 1.5 m, 1.5 m or more), it reports |after - before at the cell| and
|after - before where the slide came from| (p50, p90, max), how many cells each is over 5 cm and over 10 cm, and the cells where
following the slide still leaves more than 10 cm (x, y, the three heights, the slide, in from the line).
    python3 ceiling_slide_check.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np, cv2
from scipy.spatial import cKDTree
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import wall_top_cover as W, ceiling_over_floor as C, same_shape9 as SS
RB = W.RB
r3 = lambda v: round(float(v), 3)
FX0, FY0, FC, FN = 0.0, 0.0, 0.05, 480   # the fine raster of the roof before: x and y 0-24 m every 5 cm


def main():
    kb, ka, dest = sys.argv[1:4]
    J, I = np.mgrid[0:W.N4, 0:W.N4]; X, Y = (I + 0.5) * W.C4, (J + 0.5) * W.C4
    D = np.array([[cv2.pointPolygonTest(C.O, (float(x), float(y)), True) for x, y in zip(rx, ry)] for rx, ry in zip(X, Y)])
    Tb_, _, Ub, Fb_, _ = (lambda g: (g[0], g[1], g[2], (g[0] < 1.6) & ~np.isnan(g[0]), g[4]))(W.grid(kb))
    Ta_, _, Ua, Fa_, _ = (lambda g: (g[0], g[1], g[2], (g[0] < 1.6) & ~np.isnan(g[0]), g[4]))(W.grid(ka))
    m = Fb_ & Fa_ & (D > 0) & ~np.isnan(Ub) & ~np.isnan(Ua) & (np.abs(Ua - Ub) > 0.05)
    (_, Pb, Fb), = SS.prims(os.path.join(kb, 'P01-ROOF.glb')); (_, Pa, Fa), = SS.prims(os.path.join(ka, 'P01-ROOF.glb'))
    Tb, Ta = Pb[Fb], Pa[Fa]; Nb = np.cross(Tb[:, 1] - Tb[:, 0], Tb[:, 2] - Tb[:, 0]); Nb /= np.maximum(np.linalg.norm(Nb, axis=1, keepdims=True), 1e-12)
    down = Nb[:, 2] < -0.3; Ca = Ta[down].mean(1); mv = (Ta[down] - Tb[down]).mean(1); tree = cKDTree(Ca[:, :2])
    RV, RF = W.load(os.path.join(kb, 'P01-ROOF.glb')); UF = RB.first_above(RB.hits(RV, RF, FX0, FY0, FC, FN, FN), FN, FN, -1.0)
    rows = []
    for j, i in zip(*np.where(m)):
        x, y = X[j, i], Y[j, i]; k = tree.query_ball_point([x, y], 0.4)
        if not k: continue
        dx, dy = np.median(mv[k, 0]), np.median(mv[k, 1]); fi, fj = int((x - dx - FX0) / FC), int((y - dy - FY0) / FC)
        if not (0 <= fi < FN and 0 <= fj < FN) or np.isnan(UF[fj, fi]): continue
        rows.append((x, y, Ub[j, i], Ua[j, i], UF[fj, fi], dx, dy, D[j, i]))
    R = np.array(rows); out = {'what': __doc__.split('\n    python3')[0].strip(), 'floor_cells_inside_the_outline_ceiling_moved_over_5_cm': int(m.sum()), 'with_a_slide_found': len(R)}
    for lab, sel in (('under_1_5_m_in', R[:, 7] < 1.5), ('1_5_m_or_more_in', R[:, 7] >= 1.5)):
        S = R[sel]
        if not len(S): out[lab] = None; continue
        a, b = np.abs(S[:, 3] - S[:, 2]), np.abs(S[:, 3] - S[:, 4]); left = b > 0.10
        out[lab] = {'cells': int(len(S)), 'slide_m_x_p50_y_p50': [r3(np.median(S[:, 5])), r3(np.median(S[:, 6]))],
                    'after_minus_before_at_the_cell_abs_m_p50_p90_max': [r3(np.percentile(a, q)) for q in (50, 90, 100)],
                    'after_minus_before_where_the_slide_came_from_abs_m_p50_p90_max': [r3(np.percentile(b, q)) for q in (50, 90, 100)],
                    'over_5_cm_at_the_cell_and_where_the_slide_came_from': [int((a > 0.05).sum()), int((b > 0.05).sum())],
                    'over_10_cm_at_the_cell_and_where_the_slide_came_from': [int((a > 0.10).sum()), int((b > 0.10).sum())],
                    'still_over_10_cm_x_y_before_after_before_where_from_slide_x_y_in_from_the_line': [[r3(v) for v in s] for s in S[left]][:40]}
    json.dump(out, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in out.items() if k != 'what'})[:3000])


if __name__ == '__main__':
    main()
