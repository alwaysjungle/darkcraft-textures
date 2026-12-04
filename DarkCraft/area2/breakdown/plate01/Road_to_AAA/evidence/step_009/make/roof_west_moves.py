#!/usr/bin/env python3
"""Road step 9: the roof's moves where rule 8 holds it, and why they are there.

Rule 8 (plate01_roof_draw.py) holds the roof where it is west of x 4 m (HOLD_X) or south of y 8 m (HOLD_Y), and within 0.45 m of
the sky hole (HOLE_PAD; the opening is the largest open area the roof's plan cover surrounds, on a 5 cm raster: its hole_rim). The S-bends of plate01_roof_bend.py run after it (P01-N, P01-S, P01-W) on the drawn roof. So a roof position
in a held part can still move between the kit before this step and this kit if a bend that acts there came out differently on the
drawn roof. P01-W's bend acts at x 0-6 m (its S, the rim let back out, the reach droop), and it reads the roof's underside along each
column across the S; the draw moved the roof east of x 4 m over y 8-26 m.

The roof's triangles keep their file order in all three kits (same_shape.json, here and at step 8: the same triangle count and the
same TEXCOORD_0 at every corner; the corner counts are checked again here), so each corner is compared with itself:
  K7: the kit before step 8 (no P01-W bend), K8: the kit before this step (step 8's), K9: this kit.
For the roof positions (distinct corners, by their place in K8) in each held part: how many moved from K8 to K9 by more than 0.1 mm
(and how far: p50, p95, max, in mm), and of those how many P01-W's bend moved at step 8 (moved from K7 to K8 by more than 0.1 mm).
Also the positions south of y 8, and the positions within 0.45 m of the sky hole's opening, found with the rule's own hole_rim on
the roof of K8 (no bend acts near the hole); and, for the roof that moved near the hole, its distance from the opening: the positions
that moved within kit.json's sky-hole circle widened by 0.45 m (r + 0.45 m about its centre, in plan), and the least distance from the
opening of any position that moved.

    python3 roof_west_moves.py K7_DIR K8_DIR K9_DIR OUT.json
"""
import json, os, sys
import numpy as np
from scipy import ndimage
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import same_shape9 as SS
T = os.path.join(os.path.dirname(os.path.abspath(__file__)), *(['..'] * 5), 'tools', 'breakdown'); sys.path.insert(0, os.path.normpath(T))
import plate01_roof_draw as RD


def corners(kd):
    P, F, _, _ = SS.load(os.path.join(kd, 'P01-ROOF.glb')); return P[F].reshape(-1, 3)


def main():
    k7, k8, k9, dest = sys.argv[1:5]
    C7, C8, C9 = corners(k7), corners(k8), corners(k9)
    assert len(C7) == len(C8) == len(C9), 'the roof has the same corners in file order in all three kits'
    key = np.round(C8 / 1e-6).astype(np.int64); _, iu = np.unique(key, axis=0, return_index=True)   # one corner per distinct place in K8
    P8, P7, P9 = C8[iu], C7[iu], C9[iu]
    d89 = np.linalg.norm(P9 - P8, axis=1); d78 = np.linalg.norm(P8 - P7, axis=1)
    hole = json.load(open(os.path.join(k9, 'kit.json'))).get('sky_hole') or {}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'positions': int(len(iu)), 'sky_hole_circle_kit_json': hole}

    def part(m):
        mv = m & (d89 > 1e-4); r = {'positions': int(m.sum()), 'moved_k8_to_k9_over_0_1_mm': int(mv.sum())}
        if mv.any():
            r['their_move_mm_p50_p95_max'] = [round(float(np.percentile(d89[mv], q)) * 1000, 2) for q in (50, 95, 100)]
            r['of_them_moved_by_P01_W_bend_at_step_8'] = int((mv & (d78 > 1e-4)).sum())
            r['their_extent_m'] = {'x': [round(float(P8[mv, 0].min()), 2), round(float(P8[mv, 0].max()), 2)], 'y': [round(float(P8[mv, 1].min()), 2), round(float(P8[mv, 1].max()), 2)],
                                   'z': [round(float(P8[mv, 2].min()), 2), round(float(P8[mv, 2].max()), 2)]}
            nw = mv & ~(d78 > 1e-4)
            if nw.any(): r['not_moved_at_step_8_move_mm_max'] = round(float(d89[nw].max()) * 1000, 3); r['not_moved_at_step_8_extent_m'] = {'x': [round(float(P8[nw, 0].min()), 2), round(float(P8[nw, 0].max()), 2)], 'y': [round(float(P8[nw, 1].min()), 2), round(float(P8[nw, 1].max()), 2)]}
        return r
    rep['west_of_x_4_m'] = part(P8[:, 0] < 4.0)
    rep['south_of_y_8_m'] = part(P8[:, 1] < 8.0)
    P8a, F8 = SS.load(os.path.join(k8, 'P01-ROOF.glb'))[:2]; Vw, Fw, inv = RD.weld(P8a.astype(np.float64), F8)
    cov, ii, jj, c = RD._plan_cover(Vw, Fw, 0.05); holes = ndimage.binary_fill_holes(cov) & ~cov; lab, n = ndimage.label(holes)
    op = lab == (np.argmax(np.bincount(lab.ravel())[1:]) + 1); dist_w = (ndimage.distance_transform_edt(~op) * c)[jj, ii]
    wi = inv[F8.reshape(-1)][iu]   # each distinct K8 position's welded vertex
    dist = dist_w[wi]; jh, ih = np.nonzero(op)
    rep['sky_hole_opening_rule_8'] = {'cells_5_cm': int(op.sum()), 'area_m2': round(float(op.sum()) * c * c, 2), 'x': [round(ih.min() * c, 2), round((ih.max() + 1) * c, 2)], 'y': [round(jh.min() * c, 2), round((jh.max() + 1) * c, 2)]}
    rep['within_0_45_m_of_the_opening_held_by_rule_8'] = part(dist <= 0.45)
    if hole:
        m_c = np.hypot(P8[:, 0] - hole['x'], P8[:, 1] - hole['y']) < hole['r'] + 0.45; r_c = part(m_c); mv_c = m_c & (d89 > 1e-4)
        if mv_c.any():
            r_c['their_distance_from_the_opening_m_min_p50'] = [round(float(np.min(dist[mv_c])), 3), round(float(np.median(dist[mv_c])), 3)]
            big = mv_c & (d89 > 0.005)
            if big.any(): r_c['moved_over_5_mm'] = {'positions': int(big.sum()), 'distance_from_the_opening_m_min': round(float(dist[big].min()), 3), 'height_m_min_max': [round(float(P8[big, 2].min()), 2), round(float(P8[big, 2].max()), 2)]}
        rep['within_kit_json_circle_widened_0_45_m'] = r_c
    mv_all = d89 > 1e-4; rep['moved_anywhere'] = {'positions': int(mv_all.sum()), 'least_distance_from_the_opening_m': round(float(dist[mv_all].min()), 3)}
    rep['P01_W_bend_moved_at_step_8'] = {'positions': int((d78 > 1e-4).sum()), 'extent_m': {'x': [round(float(P8[d78 > 1e-4, 0].min()), 2), round(float(P8[d78 > 1e-4, 0].max()), 2)]}}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in rep.items() if k != 'what'}, indent=1))


if __name__ == '__main__':
    main()
