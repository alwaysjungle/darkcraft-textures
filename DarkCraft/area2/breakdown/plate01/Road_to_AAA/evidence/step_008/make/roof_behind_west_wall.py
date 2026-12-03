#!/usr/bin/env python3
"""Road step 8: the roof behind P01-W's face, before and after: where the roof's surface stands in open air behind the wall rather than
inside its rock. Rule 6 of plate01_roof_bend.py lets the rim that the S pulled in back out toward where it ended before the bend, through
the wall's body; this finds where any of it comes out of the wall again, on P01-W's back face, outside the room.

On a 0.05 m grid over x -0.5 to 3.0 and y 7.5 to 16.5 (vertical lines through the cell centres; plate01_roof_bend.hits, every primitive
at its node transform, kit space), every crossing of a P01-ROOF triangle with a cell's line is tested against the wall pieces (P01-W,
P01-SW, P01-NW: every crossing of their triangles with the same line): it is inside rock when an odd number of wall crossings lie above it
(the wall meshes are closed: watertight.json), tested piece by piece, since the pieces overlap one another: inside rock when it is inside
any one of them, else in open air. Reported per kit, for the roof crossings west of P01-W's face (x under FACE_X, here 2.0 m: behind the
face's top all along the span, as sections.png shows it) and below 6.0 m: how many cells have such a crossing in open air, their area, x, y
and z extent; split into those with no wall in their line at all (behind the wall's back face, or where no piece stands) and those with
wall rock above them in their line (under an overhang); and the same per 1 m band of y. Crossings above every wall crossing in their line
(the roof over the wall's top) are counted apart, as covering the top. Also each kit's westmost roof crossing per 1 m band of y, and P01-W's
westmost crossing at that band's height of it.
    python3 roof_behind_west_wall.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T, plate01_roof_bend as RB

CELL, X0, Y0, NX, NY = 0.05, -0.5, 7.5, 70, 180
FACE_X, Z_MAX = 2.0, 6.0
WALLS = ('P01-W', 'P01-SW', 'P01-NW')


def crossings(K, names):
    sel = np.isin(np.array(K['names'])[K['piece']], names); n = int(sel.sum())
    P = np.vstack([K['A'][sel], K['B'][sel], K['C'][sel]]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
    H = RB.hits(P, F, X0, Y0, CELL, NX, NY); out = {}
    for j, i, z in H: out.setdefault((int(j), int(i)), []).append(float(z))
    return {k: np.sort(v) for k, v in out.items()}


def kit(kd):
    K = T.load_kit(kd); R = crossings(K, ['P01-ROOF']); Wp = {p: crossings(K, [p]) for p in WALLS}; Wonly = Wp['P01-W']
    air, air_open, air_under, over = [], [], [], []
    for (j, i), zs in R.items():
        x, y = X0 + (i + 0.5) * CELL, Y0 + (j + 0.5) * CELL
        if x >= FACE_X: continue
        ws = [Wp[p].get((j, i), np.array([])) for p in WALLS]; anyw = any(len(w) for w in ws)
        for z in zs:
            if any(int((w > z).sum()) % 2 == 1 for w in ws): continue
            if anyw and all(int((w > z).sum()) == 0 for w in ws): over.append((x, y, z)); continue
            if z < Z_MAX:
                air.append((x, y, z)); (air_under if anyw and any(int((w > z).sum()) for w in ws) else air_open).append((x, y, z))
    def ext(L):
        if not L: return None
        a = np.array(L); cells = {(round(p[0], 3), round(p[1], 3)) for p in L}
        return {'cells': len(cells), 'area_m2': round(len(cells) * CELL * CELL, 3), 'x_m': [round(float(a[:, 0].min()), 3), round(float(a[:, 0].max()), 3)],
                'y_m': [round(float(a[:, 1].min()), 3), round(float(a[:, 1].max()), 3)], 'z_m': [round(float(a[:, 2].min()), 3), round(float(a[:, 2].max()), 3)]}
    band = {}
    for y0 in range(8, 16):
        L = [p for p in air if y0 <= p[1] < y0 + 1]; band[f'{y0}_to_{y0 + 1}'] = ext(L)
    west = {}
    for y0 in range(8, 16):
        pts = [(X0 + (i + 0.5) * CELL, zs) for (j, i), zs in R.items() if y0 <= Y0 + (j + 0.5) * CELL < y0 + 1]
        if not pts: continue
        xw, zw = min(pts, key=lambda p: p[0]); ww = [X0 + (i + 0.5) * CELL for (j, i), zs in Wonly.items() if y0 <= Y0 + (j + 0.5) * CELL < y0 + 1
                                                  and ((zs > float(zw.min())).sum() % 2 == 1)]
        west[f'{y0}_to_{y0 + 1}'] = {'roof_westmost_x_m': round(float(xw), 3), 'roof_z_there_m': [round(float(zw.min()), 3), round(float(zw.max()), 3)],
                                     'P01-W_westmost_x_m_at_that_height': round(float(min(ww)), 3) if ww else None}
    split = {}
    for y0 in range(8, 16):
        split[f'{y0}_to_{y0 + 1}'] = {'no_wall_in_its_line': ext([p for p in air_open if y0 <= p[1] < y0 + 1]),
                                      'wall_rock_above_it': ext([p for p in air_under if y0 <= p[1] < y0 + 1])}
    return {'roof_in_open_air_behind_the_face_below_6_m': ext(air), 'of_it_with_no_wall_in_its_line': ext(air_open),
            'of_it_with_wall_rock_above_it': ext(air_under), 'by_1_m_band_of_y': band, 'split_by_1_m_band_of_y': split,
            'roof_over_the_walls_top_behind_the_face': ext(over), 'westmost_by_1_m_band_of_y': west}


def main():
    kb, ka, dest = sys.argv[1:4]
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'before': kit(kb), 'after': kit(ka)}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps(rep, indent=1)[:6000])


if __name__ == '__main__':
    main()
