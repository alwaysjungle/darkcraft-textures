#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): headroom over the walkable floor, before and after (the draw brings the roof's rim down over P01-NE).

For every cell of the kit's walk grid (Map_Pieces/kit/walk_grid.json, 0.25 m cells) whose ground is under 1.6 m (the scorecard's
walkable cells), the headroom is the height from the ground to the lowest surface above it: every triangle of every GLB of the kit
(the dressing too, at their node transforms, in kit space) that crosses the vertical line through the cell's centre more than 5 cm
above the ground. Reported for each kit: the walkable cells, and those with less than 2.1 m (step 96's limit) and less than 3 m, as
counts, area and where; and the cells whose headroom changed by more than 1 cm between the kits, with the largest changes. For
those that a player can reach (the scorecard's flood from the heap, make/route_change.py's flood, on the render walk grid of the
kit after), also the lowest headroom, where it is, and the piece whose surface is the lowest one over them (before and after).

    python3 headroom.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T, plate01_roof_bend as RB
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import route_change as RC


def headroom(kit_dir):
    g = json.load(open(os.path.join(kit_dir, 'walk_grid.json'))); c, nx, ny = g['cell'], g['nx'], g['ny']
    G = np.array([np.nan if v is None else v for v in g['h']]).reshape(ny, nx); K = T.load_kit(kit_dir); walk = (G < 1.6) & ~np.isnan(G)
    out = np.full((ny, nx), np.inf); who = np.full((ny, nx), -1)
    for k in range(len(K['names'])):   # piece by piece, so the lowest surface's piece is known
        sel = K['piece'] == k; n = int(sel.sum()); P = np.vstack([K['A'][sel], K['B'][sel], K['C'][sel]]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
        Hs = RB.hits(P, F, g['x0'], g['y0'], c, nx, ny); j, i, z = Hs[:, 0].astype(int), Hs[:, 1].astype(int), Hs[:, 2]
        above = walk[j, i] & (z > G[j, i] + 0.05); lo = np.full((ny, nx), np.inf); np.minimum.at(lo, (j[above], i[above]), z[above])
        better = lo < out; out[better] = lo[better]; who[better] = k
    R = np.where(walk, out - G, np.nan); return R, walk, c, np.array(K['names'] + ['none'])[who]


def under_rock(m, Ra, Rb, Wa, c):
    """Over the cells m (where the lowest surface is a structural piece, not a prop): the lowest headroom after, where, and under what."""
    if not m.any(): return {}
    jj, ii = np.nonzero(m); k = int(np.argmin(Ra[m]))
    return {'where_the_lowest_surface_is_a_structural_piece': {'cells': int(m.sum()), 'headroom_after_m_min': round(float(Ra[m][k]), 2),
            'at_x_y_before_after_m': [round((ii[k] + 0.5) * c, 2), round((jj[k] + 0.5) * c, 2), round(float(Rb[jj[k], ii[k]]), 2), round(float(Ra[jj[k], ii[k]]), 2)], 'under': str(Wa[jj[k], ii[k]]),
            'under_2_1_m': int((Ra[m] < 2.1).sum()), 'under_3_m': int((Ra[m] < 3.0).sum())}}


def summary(R, walk, c):
    r = R[walk]; jj, ii = np.nonzero(walk & (R < 2.1))
    return {'walkable_cells': int(walk.sum()), 'headroom_m_min_p1_p50': [round(float(np.min(r)), 2), round(float(np.percentile(r, 1)), 2), round(float(np.median(r)), 2)],
            'cells_under_2_1_m': int((r < 2.1).sum()), 'area_under_2_1_m_m2': round(float((r < 2.1).sum() * c * c), 2), 'cells_under_3_m': int((r < 3.0).sum()),
            'under_2_1_m_at_xy': [[round((i_ + 0.5) * c, 2), round((j_ + 0.5) * c, 2), round(float(R[j_, i_]), 2)] for j_, i_ in zip(jj, ii)]}


def main():
    kb, ka, dest = sys.argv[1:4]; Rb, wb, c, Wb = headroom(kb); Ra, wa, _, Wa = headroom(ka)
    both = wb & wa; d = np.where(both, Ra - Rb, 0.0); ch = both & (np.abs(d) > 0.01); jj, ii = np.nonzero(ch); o = np.argsort(d[ch])
    reach = RC.flood(RC.grid(ka))[1]; reach_b = RC.flood(RC.grid(kb))[1]; cr = ch & reach; jr, ir = np.nonzero(cr); lo = int(np.argmin(Ra[cr])) if cr.any() else None
    pieces = lambda W: {str(k): int(v) for k, v in zip(*np.unique(W[cr], return_counts=True))}
    reach_rep = {'cells': int(cr.sum()), 'lower_after': int((d[cr] < 0).sum()), 'headroom_after_m_min': round(float(Ra[cr].min()), 2) if cr.any() else None,
                 'lowest_at_x_y_before_after_m': [round((ir[lo] + 0.5) * c, 2), round((jr[lo] + 0.5) * c, 2), round(float(Rb[jr[lo], ir[lo]]), 2), round(float(Ra[jr[lo], ir[lo]]), 2)] if cr.any() else None,
                 'lowest_surface_is_a_surface_of': {'before': pieces(Wb), 'after': pieces(Wa)},
                 'where_P01-NE_is_the_lowest_surface_before_and_after_headroom_after_over_before_p5_p50_p95': np.round(np.percentile(np.divide(Ra, Rb, out=np.full_like(Ra, np.nan), where=np.isfinite(Rb) & (Rb > 0))[cr & (Wa == 'P01-NE') & (Wb == 'P01-W')], [5, 50, 95]), 3).tolist() if (cr & (Wa == 'P01-NE') & (Wb == 'P01-W')).any() else None,
                 **under_rock(cr & (Wa != 'P01-DRESSING') & (Wa != 'none'), Ra, Rb, Wa, c),
                 'reachable_cells_under_2_1_m_after': int((reach & wa & (Ra < 2.1)).sum()), 'reachable_cells_under_2_1_m_before': int((reach_b & wb & (Rb < 2.1)).sum()),
                 'reachable_and_under_2_1_m_after_not_before': [{'x': round((i_ + 0.5) * c, 2), 'y': round((j_ + 0.5) * c, 2), 'headroom_after_m': round(float(Ra[j_, i_]), 2),
                     'headroom_before_m': None if not wb[j_, i_] else round(float(Rb[j_, i_]), 2), 'walkable_before': bool(wb[j_, i_]), 'reachable_before': bool(reach_b[j_, i_]),
                     'under_after': str(Wa[j_, i_]), 'under_before': str(Wb[j_, i_])} for j_, i_ in zip(*np.nonzero(reach & wa & (Ra < 2.1) & ~(reach_b & wb & (Rb < 2.1))))]}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': summary(Rb, wb, c), 'after': summary(Ra, wa, c),
           'cells_walkable_in_both': int(both.sum()), 'cells_whose_headroom_changed_over_1_cm': int(ch.sum()),
           'changed_lower_count': int((d[ch] < 0).sum()), 'changed_higher_count': int((d[ch] > 0).sum()),
           'largest_drops_x_y_before_after_m': [[round((ii[k] + 0.5) * c, 2), round((jj[k] + 0.5) * c, 2), round(float(Rb[jj[k], ii[k]]), 2), round(float(Ra[jj[k], ii[k]]), 2)] for k in o[:15]],
           'changed_extent_m': {'x': [round(float(ii.min() * c), 2), round(float((ii.max() + 1) * c), 2)], 'y': [round(float(jj.min() * c), 2), round(float((jj.max() + 1) * c), 2)]} if ch.any() else None,
           'changed_and_reachable_after': reach_rep}
    json.dump(rep, open(dest, 'w'), indent=1)
    for k in ('before', 'after'): print(k, {x: y for x, y in rep[k].items() if x != 'under_2_1_m_at_xy'})
    print({k: rep[k] for k in ('cells_walkable_in_both', 'cells_whose_headroom_changed_over_1_cm', 'changed_lower_count', 'changed_higher_count', 'changed_extent_m')}); print('largest drops', rep['largest_drops_x_y_before_after_m'][:8]); print(json.dumps(reach_rep))


if __name__ == '__main__':
    main()
