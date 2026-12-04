#!/usr/bin/env python3
"""Road step 9 (as step 8's make/roof_behind_west_wall.py does it for P01-W): the roof behind P01-NE's faces, before and after: where the
roof's surface stands in open air behind the walls rather than inside their rock. Rule 8 (plate01_roof_draw.py) draws the roof's rim out
over P01-NE and down into its body, held 0.1 m short of the wall's far side; this finds where any of it is in open air behind the faces:
out through a wall's back, or under an overhang.

On a 0.05 m grid over x 14.0 to 24.5 and y 10.0 to 24.5 (vertical lines through the cell centres; plate01_roof_bend.hits, every
primitive at its node transform, kit space), every crossing of a P01-ROOF triangle with a cell's line is tested against every other
piece but P01-DRESSING (every crossing of its triangles with the same line), piece by piece, since the pieces overlap one another: it is
inside rock when an odd number of that piece's crossings lie above it (the meshes are closed: watertight.json), else in open air.
"Behind the faces" is east of x 22.4 m (behind P01-NE's east face, whose 5 cm cells stand at x 22.18-22.38: rule 8's record; and well
behind P01-E's, at x 20.2-21.0 where the roof met it, y 14.5-16.4) or north of y 22.4 m (behind P01-NE's north face, at y 22.125-22.375
on the 0.25 m grid: ne_faces_ledges.json). Reported per kit, for the roof crossings behind the faces: those in rock; those above every
other piece's crossing in their line (the roof over the walls' tops); and those in open air, split into those with no other piece in
their line at all (past a wall's back face, or where no piece stands) and those with rock above them in their line (under an overhang):
cells, area, x, y and z extent, and the same per part (behind the east face, behind the north face, and behind both at the corner), and
the open-air crossings per 1 m band along the face (of y behind the east face, of x behind the north face). Also, per 1 m band of y from 14 to
22, the roof's eastmost crossing, and per 1 m band of x from 15 to 23, its northmost, with P01-NE's own eastmost (northmost) cell at that
crossing's height (a cell whose line has an odd number of P01-NE crossings above that height).
    python3 roof_behind_ne.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T, plate01_roof_bend as RB

CELL, X0, Y0, NX, NY = 0.05, 14.0, 10.0, 210, 290
EAST_X, NORTH_Y = 22.4, 22.4


def crossings(K, names):
    sel = np.isin(np.array(K['names'])[K['piece']], names); n = int(sel.sum())
    P = np.vstack([K['A'][sel], K['B'][sel], K['C'][sel]]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
    H = RB.hits(P, F, X0, Y0, CELL, NX, NY); out = {}
    for j, i, z in H: out.setdefault((int(j), int(i)), []).append(float(z))
    return {k: np.sort(v) for k, v in out.items()}


def ext(L):
    if not L: return None
    a = np.array(L); cells = {(round(p[0], 3), round(p[1], 3)) for p in L}
    return {'cells': len(cells), 'area_m2': round(len(cells) * CELL * CELL, 3), 'x_m': [round(float(a[:, 0].min()), 3), round(float(a[:, 0].max()), 3)],
            'y_m': [round(float(a[:, 1].min()), 3), round(float(a[:, 1].max()), 3)], 'z_m': [round(float(a[:, 2].min()), 3), round(float(a[:, 2].max()), 3)]}


def kit(kd):
    K = T.load_kit(kd); others = [p for p in K['names'] if p not in ('P01-ROOF', 'P01-DRESSING')]
    R = crossings(K, ['P01-ROOF']); Wp = {p: crossings(K, [p]) for p in others}; NE = Wp['P01-NE']
    cls = {'in_rock': [], 'over_the_walls_tops': [], 'open_air_no_piece_in_its_line': [], 'open_air_under_rock': []}; part = {}
    for (j, i), zs in R.items():
        x, y = X0 + (i + 0.5) * CELL, Y0 + (j + 0.5) * CELL
        if not (x >= EAST_X or y >= NORTH_Y): continue
        where = 'behind_the_east_face' if x >= EAST_X and y < NORTH_Y else ('behind_the_north_face' if y >= NORTH_Y and x < EAST_X else 'behind_both_the_corner')
        ws = [w for w in (Wp[p].get((j, i), np.array([])) for p in others) if len(w)]
        for z in zs:
            if any(int((w > z).sum()) % 2 == 1 for w in ws): c = 'in_rock'
            elif ws and all(int((w > z).sum()) == 0 for w in ws): c = 'over_the_walls_tops'
            elif not ws: c = 'open_air_no_piece_in_its_line'
            else: c = 'open_air_under_rock'
            cls[c].append((x, y, z)); part.setdefault(where, {}).setdefault(c, []).append((x, y, z))
    out = {k: ext(v) for k, v in cls.items()}
    out['by_part'] = {w: {k: ext(v) for k, v in d.items()} for w, d in sorted(part.items())}
    band = {}
    for c in ('open_air_no_piece_in_its_line', 'open_air_under_rock'):
        for w, d in sorted(part.items()):
            L = d.get(c, [])
            if not L: continue
            k_, lo, hi = (1, 10, 24) if w == 'behind_the_east_face' else (0, 14, 25)
            band.setdefault(c, {})[w] = {f'{"y" if k_ else "x"}_{b}_to_{b + 1}': ext([p for p in L if b <= p[k_] < b + 1]) for b in range(lo, hi)
                                         if any(b <= p[k_] < b + 1 for p in L)}
    out['open_air_by_1_m_band_along_the_face'] = band
    far = {}
    for y0 in range(14, 22):
        pts = [(X0 + (i + 0.5) * CELL, zs) for (j, i), zs in R.items() if y0 <= Y0 + (j + 0.5) * CELL < y0 + 1]
        if not pts: continue
        xe, ze = max(pts, key=lambda p: p[0]); zlo = float(ze.min())
        ne = [X0 + (i + 0.5) * CELL for (j, i), zs in NE.items() if y0 <= Y0 + (j + 0.5) * CELL < y0 + 1 and (zs > zlo).sum() % 2 == 1]
        far[f'y_{y0}_to_{y0 + 1}'] = {'roof_eastmost_x_m': round(float(xe), 3), 'roof_z_there_m': [round(zlo, 3), round(float(ze.max()), 3)],
                                      'P01-NE_eastmost_x_m_at_that_height': round(float(max(ne)), 3) if ne else None}
    for x0 in range(15, 23):
        pts = [(Y0 + (j + 0.5) * CELL, zs) for (j, i), zs in R.items() if x0 <= X0 + (i + 0.5) * CELL < x0 + 1]
        if not pts: continue
        yn, zn = max(pts, key=lambda p: p[0]); zlo = float(zn.min())
        ne = [Y0 + (j + 0.5) * CELL for (j, i), zs in NE.items() if x0 <= X0 + (i + 0.5) * CELL < x0 + 1 and (zs > zlo).sum() % 2 == 1]
        far[f'x_{x0}_to_{x0 + 1}'] = {'roof_northmost_y_m': round(float(yn), 3), 'roof_z_there_m': [round(zlo, 3), round(float(zn.max()), 3)],
                                      'P01-NE_northmost_y_m_at_that_height': round(float(max(ne)), 3) if ne else None}
    out['roof_furthest_out_by_1_m_band'] = far
    return out


def main():
    kb, ka, dest = sys.argv[1:4]
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': kit(kb), 'after': kit(ka)}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: rep[k] for k in ('before', 'after')}, indent=1)[:9000])


if __name__ == '__main__':
    main()
