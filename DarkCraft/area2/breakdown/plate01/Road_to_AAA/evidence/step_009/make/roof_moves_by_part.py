#!/usr/bin/env python3
"""Road step 9: where the roof moved, by part: the ceiling players see (the underside over the room) and the roof's hidden top.

The draw (rule 8, plate01_roof_draw.py) pulls the roof's rim east over P01-NE and down onto its top, and the rest of the roof follows
as rigidly as it can. Held are the roof west of x 4 or south of y 8, and within 0.45 m of the sky hole's opening. Nothing holds the
rest in plan; the weak spring holds only the height of the ceiling's vertices. So where the roof is free, it slides east in plan
rather than stretching. This measures that per triangle of P01-ROOF, between the two kits' GLBs (kit space; the triangles are the same
and in the same file order in both, same_shape.json). A triangle's place is its centroid before the step. Its facing is its normal
before: down (normal z below -0.3, the underside), up (above 0.3, the top), or steep (between). Its distance in from the plan wall
line is the signed distance of its centroid before from the plan's outline (plate01_map_pieces.O; + inside).

- by_part: per class of place and facing, the triangles and their area, how many moved more than 1 cm, the length of the centroid's
  move (p50/p95/max), and the median and p5/p95 of its x and z moves.
- ceiling_inside_the_outline_by_2_m_cell: the underside inside the outline (facing down, in from the line > 0), per 2 m cell of the
  plan (by centroid before): the triangles, and the median x, y and z moves of their centroids.
- ceiling_edges_inside_the_outline: every edge of those triangles, its length after over before (p1/p50/p99/max), how many are
  stretched over 1.2 and 1.3, and where those over 1.3 are (their midpoints before, x and y extent, and in from the line).
- ceiling_triangles_inside_the_outline_by_their_most_stretched_edge: the same triangles, each by its edge stretched the most (length
  after over before); for 1.3, 1.5 and 2.0: how many have an edge stretched over it, their area before and after, where their
  centroids are before (x, y and z extent, in from the line, distance in plan from kit.json's sky-hole centre), and how many lie at
  x 17 m or more (each one over 2.0 is listed); and the most any triangle west of x 17 is stretched.

    python3 roof_moves_by_part.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np, cv2
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import same_shape9 as SS
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP
finally: sys.argv = argv
O = np.array(MP.O, np.float32).reshape(-1, 1, 2)
r3 = lambda v: round(float(v), 3)


def main():
    kb, ka, dest = sys.argv[1:4]
    (_, Pb, Fb), = SS.prims(os.path.join(kb, 'P01-ROOF.glb')); (_, Pa, Fa), = SS.prims(os.path.join(ka, 'P01-ROOF.glb'))
    assert len(Fb) == len(Fa)
    Tb, Ta = Pb[Fb], Pa[Fa]   # corners in file order (the export splits vertices differently in the two files; the triangles are the same)
    Nb = np.cross(Tb[:, 1] - Tb[:, 0], Tb[:, 2] - Tb[:, 0]); A = 0.5 * np.linalg.norm(Nb, axis=1); Nb = Nb / np.maximum(2 * A[:, None], 1e-12)
    Cb, Ca = Tb.mean(1), Ta.mean(1); d = Ca - Cb; L = np.linalg.norm(d, axis=1)
    D = np.array([cv2.pointPolygonTest(O, (float(x), float(y)), True) for x, y in Cb[:, :2]])
    down, up = Nb[:, 2] < -0.3, Nb[:, 2] > 0.3
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'triangles': int(len(Fb)), 'by_part': {}}
    for lab, m in (('ceiling_inside_the_outline_1_5_m_or_more_in', down & (D >= 1.5)), ('ceiling_inside_the_outline_0_to_1_5_m_in', down & (D > 0) & (D < 1.5)),
                   ('underside_outside_the_outline', down & (D <= 0)), ('top_inside_the_outline', up & (D > 0)), ('top_outside_the_outline', up & (D <= 0)),
                   ('steep_inside_the_outline', ~down & ~up & (D > 0)), ('steep_outside_the_outline', ~down & ~up & (D <= 0))):
        rep['by_part'][lab] = {'triangles': int(m.sum()), 'area_m2': round(float(A[m].sum()), 1), 'moved_over_1_cm': int((L[m] > 0.01).sum()),
                               'move_m_p50_p95_max': [r3(np.percentile(L[m], q)) for q in (50, 95, 100)],
                               'median_move_x_y_z_m': [r3(v) for v in np.median(d[m], 0)],
                               'x_move_m_p5_p95': [r3(np.percentile(d[m, 0], q)) for q in (5, 95)], 'z_move_m_p5_p95': [r3(np.percentile(d[m, 2], q)) for q in (5, 95)]}
    ceil = down & (D > 0); cells = {}
    for x0 in range(0, 24, 2):
        for y0 in range(0, 26, 2):
            k = ceil & (Cb[:, 0] >= x0) & (Cb[:, 0] < x0 + 2) & (Cb[:, 1] >= y0) & (Cb[:, 1] < y0 + 2)
            if k.sum() >= 20: cells[f'x {x0}-{x0 + 2}, y {y0}-{y0 + 2}'] = {'triangles': int(k.sum()), 'median_move_x_y_z_m': [r3(v) for v in np.median(d[k], 0)]}
    rep['ceiling_inside_the_outline_by_2_m_cell'] = cells
    # the ceiling's edges inside the outline: each triangle's three edges (an edge shared by two such triangles counts twice)
    e_b = np.concatenate([np.linalg.norm(Tb[ceil][:, (i + 1) % 3] - Tb[ceil][:, i], axis=1) for i in range(3)])
    e_a = np.concatenate([np.linalg.norm(Ta[ceil][:, (i + 1) % 3] - Ta[ceil][:, i], axis=1) for i in range(3)])
    mid = np.concatenate([0.5 * (Tb[ceil][:, (i + 1) % 3] + Tb[ceil][:, i]) for i in range(3)]); Dm = np.concatenate([D[ceil]] * 3)
    ok = e_b > 1e-6; ratio = e_a[ok] / e_b[ok]; mid, Dm = mid[ok], Dm[ok]; over = ratio > 1.3
    rep['ceiling_edges_inside_the_outline'] = {'edges': int(ok.sum()), 'length_after_over_before_p1_p50_p99_max': [r3(np.percentile(ratio, q)) for q in (1, 50, 99, 100)],
                                               'over_1_2': int((ratio > 1.2).sum()), 'over_1_3': int(over.sum()),
                                               'over_1_3_at_x_m': [r3(mid[over, 0].min()), r3(mid[over, 0].max())] if over.any() else None,
                                               'over_1_3_at_y_m': [r3(mid[over, 1].min()), r3(mid[over, 1].max())] if over.any() else None,
                                               'over_1_3_in_from_the_plan_wall_line_m_min_max': [r3(Dm[over].min()), r3(Dm[over].max())] if over.any() else None}
    # the same triangles, each by its most stretched edge
    ix = np.nonzero(ceil)[0]
    rmax = np.stack([np.linalg.norm(Ta[ix][:, (i + 1) % 3] - Ta[ix][:, i], axis=1) / np.maximum(np.linalg.norm(Tb[ix][:, (i + 1) % 3] - Tb[ix][:, i], axis=1), 1e-9)
                     for i in range(3)], 1).max(1)
    Aa = 0.5 * np.linalg.norm(np.cross(Ta[:, 1] - Ta[:, 0], Ta[:, 2] - Ta[:, 0]), axis=1)
    SH = json.load(open(os.path.join(kb, 'kit.json')))['sky_hole']; hole = np.array([SH['x'], SH['y']], float)
    tri = {}
    for thr in (1.3, 1.5, 2.0):
        k = rmax > thr; c = Cb[ix][k]; r2 = lambda v: round(float(v), 2)
        tri[f'over_{thr}'] = {'triangles': int(k.sum()), 'area_m2_before_after': [r3(A[ix][k].sum()), r3(Aa[ix][k].sum())],
                              'of_them_at_x_17_m_or_more': int((c[:, 0] >= 17).sum()) if k.any() else 0,
                              'centroids_before_extent_m': {n: [r2(c[:, j].min()), r2(c[:, j].max())] for j, n in enumerate('xyz')} if k.any() else None,
                              'in_from_the_plan_wall_line_m_min_max': [r2(D[ix][k].min()), r2(D[ix][k].max())] if k.any() else None,
                              'from_the_sky_hole_centre_m_min_max': [r2(np.linalg.norm(c[:, :2] - hole, axis=1).min()), r2(np.linalg.norm(c[:, :2] - hole, axis=1).max())] if k.any() else None}
    k = np.nonzero(rmax > 2.0)[0]
    tri['over_2.0']['each_stretch_area_cm2_before_after_centroid_before_m'] = [[r3(rmax[j]), round(float(A[ix[j]]) * 1e4, 1), round(float(Aa[ix[j]]) * 1e4, 1),
                                                                                 [round(float(v), 2) for v in Cb[ix[j]]]] for j in k[np.argsort(-rmax[k])]]
    west = Cb[ix][:, 0] < 17
    tri['most_stretched_edge_west_of_x_17'] = r3(rmax[west].max()) if west.any() else None
    rep['ceiling_triangles_inside_the_outline_by_their_most_stretched_edge'] = tri
    json.dump(rep, open(dest, 'w'), indent=1)
    print(json.dumps(rep['by_part'], indent=1)); print(json.dumps(rep['ceiling_edges_inside_the_outline'])); print(json.dumps(tri))
    xs = list(range(0, 24, 2))
    for comp, name in ((0, 'x'), (2, 'z')):
        print(f'ceiling inside the outline: median {name} move per 2 m cell (rows y, top = north)'); print('       ' + ' '.join(f'{x:>5}' for x in xs))
        for y0 in range(24, -1, -2):
            print(f'y{y0:>3}  ' + ' '.join(f"{cells[k]['median_move_x_y_z_m'][comp]:5.2f}" if (k := f'x {x}-{x + 2}, y {y0}-{y0 + 2}') in cells else '   . ' for x in xs))


if __name__ == '__main__':
    main()
