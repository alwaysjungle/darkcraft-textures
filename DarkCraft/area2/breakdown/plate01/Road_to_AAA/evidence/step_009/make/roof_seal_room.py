#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the leak test's roof seal, cell by cell: which wall cells have no roof over them, before and after, and where they stand
against the room.

The grid is plate01_kit_leaks.py's, made again from the GLBs as step 7's make/roof_seal_cells.py makes it (0.25 m cells over x 0-24,
y 0-24, read at each cell's centre; every triangle crossed with the vertical line through the centre, plate01_roof_bend.hits). A cell's
top is the highest surface of every GLB but P01-ROOF and P01-DRESSING (its piece is the cell's owner); its roof is the lowest P01-ROOF
surface above z = -1. Floor cells have their top under 1.6 m; inner wall cells (the leak test's "inner face of every wall") have their top
above 3 m and touch a floor cell (3 x 3); a wall cell has no roof over it when no P01-ROOF surface crosses its vertical line.

The leak test's floor rule takes any cell whose top is under 1.6 m for floor, outside the room as well as in it. So it also counts, as an
inner wall cell, a wall-top cell beside the bottom of a wall's back face where that face leans out past the kit's edge, below the room's
floor. Reported per kit, overall and per piece:
1. the leak test's counts (inner wall cells, those with no roof over them), made again here, beside the leak test's own (leaks.json);
2. the same with the floor taken only inside the plan's room outline (plate01_map_pieces.O), or within 0.5 m or 1.0 m of it (the room's
   wall faces: a wall cell that touches the room's floor);
3. every inner wall cell whose roof changed between the kits (roof over it in one kit, none in the other): its place, piece, top, roof in
   each kit, the floor cells it touches (their tops) and their distance from the room outline (negative inside);
4. the roof over each true-proportion wall's top (P01-N, P01-S, P01-W, P01-NE: every cell of the piece's top above 3 m): cells with a roof
   surface above the top, cells with roof only below the top (the roof's rim inside the wall's body), and cells with no roof surface.
5. the leak test's "floor without roof" (its floor cells with no P01-ROOF surface over them, in m2), made again here, inside and outside
   the room outline; and every cell that is floor without roof in one kit and not in the other: its place, piece, top and roof in each
   kit, and its distance from the room outline.
A map (OUT.png): the east side of the grid, x 14-24, y 10-24, after this step: inner wall cells by their roof, the floor cells (inside or
outside the room outline), the room outline, and the cells that changed.
    python3 roof_seal_room.py KIT_BEFORE KIT_AFTER LEAKS_BEFORE.json LEAKS_AFTER.json OUT.json OUT.png
"""
import json, os, sys
import numpy as np, cv2
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T, plate01_roof_bend as RB
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP
finally: sys.argv = argv
from matplotlib.path import Path as MPath
C4, N4 = 0.25, 96
O = np.array(MP.O, float)
TRUE_WALLS = ('P01-N', 'P01-S', 'P01-W', 'P01-NE')


def grid(kit_dir):
    K = T.load_kit(kit_dir); names = K['names']; TOP = np.full((N4, N4), -np.inf); OWN = np.full((N4, N4), '', object); UND = np.full((N4, N4), np.nan)
    RTOP = np.full((N4, N4), np.nan)
    for k, nm in enumerate(names):
        if nm == 'P01-DRESSING': continue
        sel = K['piece'] == k; n = int(sel.sum()); P = np.vstack([K['A'][sel], K['B'][sel], K['C'][sel]]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
        H = RB.hits(P, F, 0.0, 0.0, C4, N4, N4)
        if nm == 'P01-ROOF': UND = RB.first_above(H, N4, N4, -1.0); RTOP = RB.top_of(H, N4, N4); continue
        t = RB.top_of(H, N4, N4); up = ~np.isnan(t) & (t > TOP); TOP[up] = t[up]; OWN[up] = nm
    TOP[np.isinf(TOP)] = np.nan
    return TOP, UND, RTOP, OWN


def outline_distance(X, Y):
    """Signed distance (m) from each point to the room outline: negative inside."""
    P = np.c_[X.ravel(), Y.ravel()]; d = np.full(len(P), np.inf)
    for a, b in zip(O, np.roll(O, -1, 0)):
        ab = b - a; t = np.clip(((P - a) @ ab) / max(ab @ ab, 1e-12), 0, 1); d = np.minimum(d, np.hypot(*(P - (a + t[:, None] * ab)).T))
    inside = MPath(O).contains_points(P)
    return np.where(inside, -d, d).reshape(X.shape)


JJ, II = np.mgrid[0:N4, 0:N4]; X, Y = (II + 0.5) * C4, (JJ + 0.5) * C4; DIST = outline_distance(X, Y)
K3 = np.ones((3, 3), np.uint8)


def rules(TOP):
    FLO = (TOP < 1.6) & ~np.isnan(TOP); wall = (TOP > 3.0)
    inner = lambda floor: wall & (cv2.dilate(floor.astype(np.uint8), K3) > 0)
    return FLO, {'the_leak_test': inner(FLO), 'floor_inside_the_room_outline': inner(FLO & (DIST <= 0)),
                 'floor_within_0_5_m_of_the_room_outline': inner(FLO & (DIST <= 0.5)), 'floor_within_1_0_m_of_the_room_outline': inner(FLO & (DIST <= 1.0))}


def counts(sel, UND, OWN):
    by = {p: [int((sel & (OWN == p)).sum()), int((sel & (OWN == p) & np.isnan(UND)).sum())] for p in sorted(set(OWN[sel]))}
    return {'inner_wall_cells': int(sel.sum()), 'with_no_roof_over_them': int((sel & np.isnan(UND)).sum()),
            'by_piece_inner_cells_and_with_no_roof': by}


def cover(TOP, UND, RTOP, OWN, pid):
    m = (OWN == pid) & (TOP > 3.0); none = m & np.isnan(UND); above = m & ~np.isnan(RTOP) & (RTOP > TOP); below = m & ~none & ~above
    return {'top_cells_over_3_m': int(m.sum()), 'roof_surface_above_the_top': int(above.sum()), 'roof_only_below_the_top': int(below.sum()),
            'no_roof_surface': int(none.sum()), 'no_roof_surface_x_m': [float(X[none].min()), float(X[none].max())] if none.any() else None,
            'no_roof_surface_y_m': [float(Y[none].min()), float(Y[none].max())] if none.any() else None,
            'no_roof_surface_distance_from_the_room_outline_m_min_max': [round(float(DIST[none].min()), 2), round(float(DIST[none].max()), 2)] if none.any() else None}


def kit(kit_dir, leaks_path):
    TOP, UND, RTOP, OWN = grid(kit_dir); FLO, R = rules(TOP); L = json.load(open(leaks_path))['roof_seal']
    out = {'the_leak_test_gives': {'inner_wall_cells': L['inner_wall_cells'], 'no_roof_over_the_wall_share': L['no_roof_over_the_wall'],
                                   'by_piece_inner_cells_and_no_roof_share': {p: [v['inner_wall_cells'], v['no_roof_over_the_wall']] for p, v in L['by_piece'].items()}},
           'made_again_here': {k: counts(sel, UND, OWN) for k, sel in R.items()},
           'the_roof_over_each_true_proportion_walls_top': {p: cover(TOP, UND, RTOP, OWN, p) for p in TRUE_WALLS}}
    nf = FLO & np.isnan(UND)
    out['floor_without_roof'] = {'the_leak_test_gives_m2': L['floor_without_roof_m2'], 'cells': int(nf.sum()), 'm2': round(float(nf.sum() * C4 * C4), 2),
                                 'cells_inside_the_room_outline': int((nf & (DIST <= 0)).sum()), 'cells_outside_it': int((nf & (DIST > 0)).sum())}
    return out, (TOP, UND, OWN, FLO, R)


def main():
    kb, ka, lb, la, dest, png = sys.argv[1:7]
    rep = {'what': __doc__.split('\n    python3')[0].strip()}
    rb, (TOPb, UNDb, OWNb, FLOb, Rb) = kit(kb, lb); ra, (TOPa, UNDa, OWNa, FLOa, Ra) = kit(ka, la); rep['before'], rep['after'] = rb, ra
    IN = Rb['the_leak_test'] | Ra['the_leak_test']; ch = IN & (np.isnan(UNDb) != np.isnan(UNDa)); cells = []
    for j, i in zip(*np.nonzero(ch)):
        nb = [(jj, ii) for jj in range(max(j - 1, 0), min(j + 2, N4)) for ii in range(max(i - 1, 0), min(i + 2, N4)) if (jj, ii) != (j, i)]
        fl = lambda FLO, TOP: [[float(X[jj, ii]), float(Y[jj, ii]), round(float(TOP[jj, ii]), 2), round(float(DIST[jj, ii]), 2)] for jj, ii in nb if FLO[jj, ii]]
        r_ = lambda U: None if np.isnan(U[j, i]) else round(float(U[j, i]), 2)
        cells.append({'x': float(X[j, i]), 'y': float(Y[j, i]), 'piece': {'before': OWNb[j, i], 'after': OWNa[j, i]},
                      'top_m': {'before': round(float(TOPb[j, i]), 2), 'after': round(float(TOPa[j, i]), 2)},
                      'roof_m': {'before': r_(UNDb), 'after': r_(UNDa)}, 'inner_by_the_leak_test': {'before': bool(Rb['the_leak_test'][j, i]), 'after': bool(Ra['the_leak_test'][j, i])},
                      'distance_from_the_room_outline_m': round(float(DIST[j, i]), 2),
                      'floor_cells_it_touches_x_y_top_distance_from_the_outline': {'before': fl(FLOb, TOPb), 'after': fl(FLOa, TOPa)}})
    rep['inner_wall_cells_whose_roof_changed'] = {'roof_before_none_after': [c for c in cells if c['roof_m']['before'] is not None],
                                                  'none_before_roof_after': [c for c in cells if c['roof_m']['before'] is None]}
    gone = rep['inner_wall_cells_whose_roof_changed']['roof_before_none_after']
    rep['summary'] = {
        'no_roof_by_rule_before_after': {k: [rb['made_again_here'][k]['with_no_roof_over_them'], ra['made_again_here'][k]['with_no_roof_over_them']] for k in Rb},
        'inner_cells_by_rule_before_after': {k: [rb['made_again_here'][k]['inner_wall_cells'], ra['made_again_here'][k]['inner_wall_cells']] for k in Rb},
        'cells_that_lost_their_roof': len(gone),
        'their_distance_from_the_room_outline_m_min_max': [min(c['distance_from_the_room_outline_m'] for c in gone), max(c['distance_from_the_room_outline_m'] for c in gone)] if gone else None,
        'their_floor_cells_distance_from_the_outline_m_min': min((f[3] for c in gone for f in c['floor_cells_it_touches_x_y_top_distance_from_the_outline']['after']), default=None),
        'their_floor_cells_top_m_min_max': [min(f[2] for c in gone for f in c['floor_cells_it_touches_x_y_top_distance_from_the_outline']['after']),
                                            max(f[2] for c in gone for f in c['floor_cells_it_touches_x_y_top_distance_from_the_outline']['after'])] if gone else None,
        'cells_that_gained_a_roof': len(rep['inner_wall_cells_whose_roof_changed']['none_before_roof_after'])}
    NFb, NFa = FLOb & np.isnan(UNDb), FLOa & np.isnan(UNDa); fc = []
    v_ = lambda A, j, i: None if np.isnan(A[j, i]) else round(float(A[j, i]), 2)
    for j, i in zip(*np.nonzero(NFb != NFa)):
        fc.append({'x': float(X[j, i]), 'y': float(Y[j, i]), 'floor_without_roof': {'before': bool(NFb[j, i]), 'after': bool(NFa[j, i])},
                   'piece': {'before': OWNb[j, i], 'after': OWNa[j, i]}, 'top_m': {'before': v_(TOPb, j, i), 'after': v_(TOPa, j, i)},
                   'roof_m': {'before': v_(UNDb, j, i), 'after': v_(UNDa, j, i)}, 'distance_from_the_room_outline_m': round(float(DIST[j, i]), 2)})
    rep['floor_cells_without_roof_that_changed'] = fc
    new_, old_ = [c for c in fc if c['floor_without_roof']['after']], [c for c in fc if c['floor_without_roof']['before']]
    ext = lambda L_, k: [min(c[k] for c in L_), max(c[k] for c in L_)] if L_ else None
    rep['summary']['floor_without_roof'] = {
        'cells_before_after': [int(NFb.sum()), int(NFa.sum())], 'm2_before_after': [round(float(NFb.sum() * C4 * C4), 2), round(float(NFa.sum() * C4 * C4), 2)],
        'the_leak_test_gives_m2_before_after': [rb['floor_without_roof']['the_leak_test_gives_m2'], ra['floor_without_roof']['the_leak_test_gives_m2']],
        'cells_only_after': len(new_), 'cells_only_before': len(old_),
        'only_after_x_y_m': [ext(new_, 'x'), ext(new_, 'y')], 'only_after_distance_from_the_room_outline_m_min_max': ext(new_, 'distance_from_the_room_outline_m'),
        'only_after_pieces': sorted({c['piece']['after'] for c in new_}),
        'only_before_x_y_m': [ext(old_, 'x'), ext(old_, 'y')], 'only_before_distance_from_the_room_outline_m_min_max': ext(old_, 'distance_from_the_room_outline_m')}
    json.dump(rep, open(dest, 'w'), indent=1)
    print(json.dumps(rep['summary'], indent=1))
    for t in ('before', 'after'):
        print(t, json.dumps(rep[t]['made_again_here']['the_leak_test']), '\n   room-floor rules', json.dumps({k: v['with_no_roof_over_them'] for k, v in rep[t]['made_again_here'].items()}),
              '\n   cover', json.dumps(rep[t]['the_roof_over_each_true_proportion_walls_top']))
    # the map: the east side, after this step
    import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
    from matplotlib.patches import Rectangle
    fig, ax = plt.subplots(figsize=(9.5, 13), dpi=110); x0, x1, y0, y1 = 14.0, 24.0, 10.0, 24.0
    INa = Ra['the_leak_test']; room = Ra['floor_within_1_0_m_of_the_room_outline']
    for j, i in zip(*np.nonzero((X >= x0) & (X <= x1) & (Y >= y0) & (Y <= y1))):
        c = None
        if FLOa[j, i]: c = '#cfe8cf' if DIST[j, i] <= 1.0 else '#f3d9a6'
        if INa[j, i]: c = '#5b8fd6' if not np.isnan(UNDa[j, i]) else ('#d94040' if room[j, i] else '#ff9a3c')
        elif (TOPa[j, i] > 3.0) and not np.isnan(TOPa[j, i]): c = '#bdbdbd' if not np.isnan(UNDa[j, i]) else '#e9e9e9'
        if c: ax.add_patch(Rectangle((X[j, i] - C4 / 2, Y[j, i] - C4 / 2), C4, C4, facecolor=c, edgecolor='white', lw=0.3))
    for c in gone: ax.add_patch(Rectangle((c['x'] - C4 / 2, c['y'] - C4 / 2), C4, C4, fill=False, edgecolor='k', lw=1.6))
    ax.plot(*np.r_[O, O[:1]].T, color='k', lw=1.2)
    ax.set_xlim(x0, x1); ax.set_ylim(y0, y1); ax.set_aspect('equal'); ax.set_xlabel('x (m)'); ax.set_ylabel('y (m)')
    ax.set_title('The roof seal on the east side after step 9 (0.25 m cells)\n'
                 'blue: inner wall cell with roof over it; red: one with none, touching the room\'s floor;\n'
                 'orange: one with none whose only floor is outside the room (more than 1 m out); grey / light grey: other wall-top cells with / without roof;\n'
                 'green: floor cells in or within 1 m of the room outline (black line); tan: "floor" cells farther out; black box: lost its roof at this step', fontsize=7.5)
    fig.tight_layout(); fig.savefig(png); print('wrote', png)


if __name__ == '__main__':
    main()
