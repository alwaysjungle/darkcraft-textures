#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the builder's "ceiling over the floor" (kit.json seated_on_walls, after_true_walls: ceiling_over_floor_m_p1_p50; the
kit README's table), made again with numpy and split by where the cells are. The builder's grid (plate01_tripo_kit.py, seal_grids) is
0.25 m cells over x and y 0-24 m. A cell is floor when the highest surface of every piece but the roof there is under 1.6 m, and its
ceiling is the roof's lowest surface above z = -1 (made again here as make/wall_top_cover.py does, with plate01_roof_bend's rasteriser
at the cell centres; the dressing is left out, as the leak test leaves it out). Per kit: the floor cells inside the plan's outline
(plate01_map_pieces.O) and outside it, the 1st and 50th percentiles of the ceiling over each, and the cells under 6 m: how many,
where (x and y extent), the piece whose top the cell is, and the signed distance from the plan wall line (+ inside the outline).
The floor cells 1.5 m or more inside the plan line (the plan's room
height rule, road step 34: 6 m once 1.5 m in from the wall line) are reported the same way.
Between the kits: the cells that are floor in one kit only, and the floor cells whose ceiling moved by more than 1 cm, with the same
split. Those inside the outline are also split by how far in from the plan wall line they are (0-0.5, 0.5-1.5, 1.5-3 and 3 m or
more): per band, how many went down and up by more than 1 cm, the move (min, median, max; down < 0), the lowest ceiling after, the
cells with the largest rise and drop (x, y, ceiling before, after), and where the cells that rose more than 5 cm are. Last, the floor
cells whose ceiling is under 6 m in this kit and was not before (listed with x, y, ceiling after and before, the top there, and the
distance in from the line).
    python3 ceiling_over_floor.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np, cv2
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import wall_top_cover as W
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP
finally: sys.argv = argv
O = np.array(MP.O, np.float32).reshape(-1, 1, 2)


def place(m, X, Y, D):
    if not m.any(): return None
    return {'cells': int(m.sum()), 'x_m': [round(float(X[m].min()), 3), round(float(X[m].max()), 3)], 'y_m': [round(float(Y[m].min()), 3), round(float(Y[m].max()), 3)],
            'in_from_the_plan_wall_line_m_min_max': [round(float(D[m].min()), 2), round(float(D[m].max()), 2)]}


def kit(kd, X, Y, D, IN):
    TOP, OWN, UND, RT, INNER = W.grid(kd); FLO = (TOP < 1.6) & ~np.isnan(TOP); r = {}
    for lab, m in (('all', FLO), ('inside_the_plan_outline', FLO & IN), ('outside_it', FLO & ~IN), ('1_5_m_or_more_inside_the_plan_line', FLO & (D >= 1.5))):
        u = UND[m & ~np.isnan(UND)]
        low = m & ~np.isnan(UND) & (UND < 6.0)
        r[lab] = {'floor_cells': int(m.sum()), 'with_roof_over_them': int(len(u)), 'ceiling_m_p1_p50': [round(float(v), 2) for v in np.percentile(u, [1, 50])] if len(u) else None,
                  'ceiling_m_min': round(float(u.min()), 3) if len(u) else None, 'under_6_m': place(low, X, Y, D),
                  'under_6_m_by_the_piece_whose_top_the_cell_is': {p: int((low & (OWN == p)).sum()) for p in sorted(set(OWN[low]))}}
    return r, TOP, UND, FLO


def main():
    kb, ka, dest = sys.argv[1:4]; J, I = np.mgrid[0:W.N4, 0:W.N4]; X, Y = (I + 0.5) * W.C4, (J + 0.5) * W.C4
    D = np.array([[cv2.pointPolygonTest(O, (float(x), float(y)), True) for x, y in zip(rx, ry)] for rx, ry in zip(X, Y)]); IN = D > 0
    rep = {'what': __doc__.split('\n    python3')[0].strip()}
    rb, Tb, Ub, Fb = kit(kb, X, Y, D, IN); ra, Ta, Ua, Fa = kit(ka, X, Y, D, IN); rep['before'], rep['after'] = rb, ra
    both = Fb & Fa; mv = both & ~(np.isnan(Ub) & np.isnan(Ua)) & ~(np.abs(np.nan_to_num(Ua, nan=99.0) - np.nan_to_num(Ub, nan=99.0)) <= 0.01)
    ch = {'floor_in_the_kit_before_only': place(Fb & ~Fa, X, Y, D), 'floor_in_the_kit_after_only': place(Fa & ~Fb, X, Y, D),
          'floor_in_both_ceiling_moved_over_1_cm': {'inside_the_plan_outline': place(mv & IN, X, Y, D), 'outside_it': place(mv & ~IN, X, Y, D)}}
    for lab, m in (('inside_the_plan_outline', mv & IN), ('outside_it', mv & ~IN)):
        if m.any():
            d = Ua[m] - Ub[m]; ch['floor_in_both_ceiling_moved_over_1_cm'][lab].update({
                'ceiling_before_m_min': round(float(np.nanmin(Ub[m])), 3), 'ceiling_after_m_min': round(float(np.nanmin(Ua[m])), 3),
                'moved_m_min_max': [round(float(np.nanmin(d)), 3), round(float(np.nanmax(d)), 3)] if np.isfinite(d).any() else None,
                'roof_over_them_before_after': [int((~np.isnan(Ub[m])).sum()), int((~np.isnan(Ua[m])).sum())]})
    # inside the outline, by how far in from the plan wall line the cell is: how the ceiling moved (down < 0, up > 0)
    bands = {}
    for lab, lo, hi in (('0_to_0_5_m_in', 0.0, 0.5), ('0_5_to_1_5_m_in', 0.5, 1.5), ('1_5_to_3_m_in', 1.5, 3.0), ('3_m_or_more_in', 3.0, 99.0)):
        m = mv & IN & (D > lo) & (D <= hi) & ~np.isnan(Ub) & ~np.isnan(Ua)
        if not m.any(): bands[lab] = None; continue
        d = Ua[m] - Ub[m]; jj, ii = np.where(m); k_up, k_dn = int(np.argmax(d)), int(np.argmin(d))
        bands[lab] = {'cells': int(m.sum()), 'down_over_1_cm': int((d < -0.01).sum()), 'up_over_1_cm': int((d > 0.01).sum()),
                      'moved_m_min_p50_max': [round(float(d.min()), 3), round(float(np.median(d)), 3), round(float(d.max()), 3)],
                      'ceiling_after_m_min': round(float(Ua[m].min()), 3),
                      'largest_rise_at_x_y_before_after_m': [round(float(X[jj[k_up], ii[k_up]]), 3), round(float(Y[jj[k_up], ii[k_up]]), 3), round(float(Ub[jj[k_up], ii[k_up]]), 3), round(float(Ua[jj[k_up], ii[k_up]]), 3)],
                      'largest_drop_at_x_y_before_after_m': [round(float(X[jj[k_dn], ii[k_dn]]), 3), round(float(Y[jj[k_dn], ii[k_dn]]), 3), round(float(Ub[jj[k_dn], ii[k_dn]]), 3), round(float(Ua[jj[k_dn], ii[k_dn]]), 3)]}
        up5 = d > 0.05
        if up5.any(): bands[lab]['up_over_5_cm'] = {'cells': int(up5.sum()), 'x_m': [round(float(X[m][up5].min()), 3), round(float(X[m][up5].max()), 3)], 'y_m': [round(float(Y[m][up5].min()), 3), round(float(Y[m][up5].max()), 3)]}
    ch['floor_in_both_ceiling_moved_over_1_cm']['inside_the_plan_outline_by_how_far_in_from_the_plan_wall_line'] = bands
    new_low = Fa & ~np.isnan(Ua) & (Ua < 6.0) & ~(Fb & ~np.isnan(Ub) & (Ub < 6.0))
    ch['floor_cells_under_6_m_after_and_not_before'] = {'inside_the_plan_outline': place(new_low & IN, X, Y, D), 'outside_it': place(new_low & ~IN, X, Y, D),
                                                        'list_x_y_ceiling_after_before_top_after_in_from_the_line': [
                                                            [round(float(X[j, i]), 3), round(float(Y[j, i]), 3), round(float(Ua[j, i]), 3), None if np.isnan(Ub[j, i]) else round(float(Ub[j, i]), 3),
                                                             round(float(Ta[j, i]), 3), round(float(D[j, i]), 2)] for j, i in zip(*np.where(new_low))][:80]}
    rep['between_the_kits'] = ch
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: rep[k] for k in ('before', 'after', 'between_the_kits')})[:4000])


if __name__ == '__main__':
    main()
