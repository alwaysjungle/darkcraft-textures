#!/usr/bin/env python3
"""Road step 9: step 2's walking match, cell by cell. plate01_collision_check.py compares the walk grid made from the collision GLBs
with the kit's render walk grid (walk_grid.json) on the cells a player can reach from the spawn (its reachable(): ground under 1.6 m,
steps up under 0.55 m); a cell is off when the two grounds differ by more than 5 cm. Its report gives counts only, and it measures
only the repository's kit.

Here the collision walk grid of each kit is made again the check's own way (plate01_collision_check.read_glb and Caster, on the
kit's collision/P01-*_COL.glb, every piece but the roof and the dressing, on walk_grid.json's grid). Given the check's output folders
as well, its saved grids (walk_grid_collision_numpy.npy) are compared with these. Listed: every reachable cell that is off in one kit
and not the other, where it is, its render and collision ground in both kits, whether it became reachable at this step, and whether
its render ground moved (by more than 1 cm; the ground moved on P01-NE's cells: route.json).
    python3 walk_match_cells.py KIT_BEFORE KIT_AFTER OUT.json [COLCHECK_BEFORE COLCHECK_AFTER]"""
import glob, json, os, sys
import numpy as np
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *(['..'] * 8)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
from plate01_collision_check import reachable, read_glb, Caster


def load(kd):
    G = json.load(open(os.path.join(kd, 'walk_grid.json'))); Hr = np.array([np.nan if v is None else v for v in G['h']], float).reshape(G['ny'], G['nx'])
    Vs, Fs, b = [], [], 0
    for cp in sorted(glob.glob(os.path.join(kd, 'collision', 'P01-*_COL.glb'))):
        if os.path.basename(cp)[:-8] in ('P01-ROOF', 'P01-DRESSING'): continue
        V, F, _ = read_glb(cp); Vs.append(V); Fs.append(F + b); b += len(V)
    Hc = Caster(np.vstack(Vs), np.vstack(Fs), G['x0'], G['y0'], G['cell'], G['nx'], G['ny']).grid(); _, seen = reachable(Hr, G['cell'])
    return G, Hr, Hc, seen, seen & ~(np.abs(Hc - Hr) <= 0.05)


def r(v):
    return None if np.isnan(v) else round(float(v), 3)


def main():
    kb, ka, dest = sys.argv[1:4]; cc = sys.argv[4:6]
    Gb, Hrb, Hcb, sb, ob = load(kb); Ga, Hra, Hca, sa, oa = load(ka)
    assert (Gb['cell'], Gb['x0'], Gb['y0'], Gb['nx'], Gb['ny']) == (Ga['cell'], Ga['x0'], Ga['y0'], Ga['nx'], Ga['ny'])
    c, x0, y0 = Ga['cell'], Ga['x0'], Ga['y0']; newr = sa & ~sb; moved = np.abs(np.nan_to_num(Hra, nan=99) - np.nan_to_num(Hrb, nan=99)) > 0.01

    def cells(m):
        return [{'x': round(x0 + (i + 0.5) * c, 3), 'y': round(y0 + (j + 0.5) * c, 3), 'render_ground_before_after_m': [r(Hrb[j, i]), r(Hra[j, i])],
                 'collision_ground_before_after_m': [r(Hcb[j, i]), r(Hca[j, i])], 'reachable_before': bool(sb[j, i]), 'reachable_after': bool(sa[j, i]),
                 'render_ground_moved': bool(moved[j, i])} for j, i in zip(*np.nonzero(m))]
    oa_only, ob_only = oa & ~ob, ob & ~oa
    rep = {'what': __doc__.split('\n    python3')[0].strip(),
           'before': {'reachable_cells': int(sb.sum()), 'off': int(ob.sum()), 'within_5_cm': round(float(1 - ob.sum() / sb.sum()), 4)},
           'after': {'reachable_cells': int(sa.sum()), 'off': int(oa.sum()), 'within_5_cm': round(float(1 - oa.sum() / sa.sum()), 4),
                     'allowed_off_at_98_percent': int(np.floor(0.02 * sa.sum()))},
           'newly_reachable': int(newr.sum()), 'off_in_both': int((oa & ob).sum()),
           'off_only_after': {'cells': int(oa_only.sum()), 'of_them_newly_reachable': int((oa_only & newr).sum()),
                              'of_them_render_ground_moved': int((oa_only & moved).sum()), 'list': cells(oa_only)},
           'off_only_before': {'cells': int(ob_only.sum()), 'of_them_render_ground_moved': int((ob_only & moved).sum()), 'list': cells(ob_only)}}
    if len(cc) == 2:
        rep['the_checks_own_collision_grids'] = {}
        for tag, d, H in (('before', cc[0], Hcb), ('after', cc[1], Hca)):
            S = np.load(os.path.join(d, 'walk_grid_collision_numpy.npy')); both = ~np.isnan(S) & ~np.isnan(H)
            rep['the_checks_own_collision_grids'][tag] = {'cells_same_within_1_mm': round(float((np.abs(S - H)[both] <= 0.001).mean()), 4),
                                                          'cells_nan_differs': int((np.isnan(S) != np.isnan(H)).sum())}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in rep.items() if k != 'what'})[:3000])


if __name__ == '__main__':
    main()
