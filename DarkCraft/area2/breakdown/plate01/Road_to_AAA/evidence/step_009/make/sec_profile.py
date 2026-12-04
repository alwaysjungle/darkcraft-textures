#!/usr/bin/env python3
"""Road step 9: the numbers behind sections.png. Along the same seven cuts across P01-NE (x 15.0 and 16.6 m, looking west; y 15.0,
16.5, 18.0, 20.0 and 21.0 m, looking north), every 0.1 m: the signed distance from the plan's room outline (plate01_map_pieces.O,
cv2.pointPolygonTest: positive inside the room), every crossing of P01-ROOF above 0.5 m with the vertical line there (the lowest is
the roof's underside, the highest its top surface), and the highest crossing of P01-NE, P01-N and P01-E (each wall's top there).
The lines are 5 cm wide columns of plate01_roof_bend.hits (every primitive at its node transform, kit space), as roof_behind_ne.py
takes them. At the end, for each cut: where it crosses the plan line (the distance changes sign, linearly between samples), and the
roof's underside there and at the sample nearest 1.5 m back along the cut (the dotted line in sections.png).
    python3 sec_profile.py KIT > OUT.txt"""
import os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T, plate01_roof_bend as RB
argv = sys.argv; sys.argv = sys.argv[:1]
import plate01_map_pieces as MP
sys.argv = argv
import cv2
O = np.array(MP.O, np.float32)


def cross(K, nm, X0, Y0, NX, NY):
    sel = np.array(K['names'])[K['piece']] == nm; n = int(sel.sum())
    P = np.vstack([K['A'][sel], K['B'][sel], K['C'][sel]]); F = np.c_[np.arange(n), np.arange(n) + n, np.arange(n) + 2 * n]
    out = {}
    for j, i, z in RB.hits(P, F, X0, Y0, 0.05, NX, NY): out.setdefault((int(j), int(i)), []).append(float(z))
    return {k: sorted(v) for k, v in out.items()}


ROWS = {}


def prof(K, axis, val, lo, hi, step):
    n = int(round((hi - lo) / 0.05))
    X0, Y0, NX, NY = (val - 0.025, lo, 1, n) if axis == 'x' else (lo, val - 0.025, n, 1)
    C = {nm: cross(K, nm, X0, Y0, NX, NY) for nm in ('P01-ROOF', 'P01-NE', 'P01-N', 'P01-E')}
    print(f'== {axis} = {val}')
    for k in range(0, n, int(round(step / 0.05))):
        key = (k, 0) if axis == 'x' else (0, k); pos = lo + (k + 0.5) * 0.05
        px, py = (val, pos) if axis == 'x' else (pos, val)
        d = cv2.pointPolygonTest(O, (float(px), float(py)), True)
        r = [z for z in C['P01-ROOF'].get(key, []) if z > 0.5]; ROWS.setdefault(f'{axis} = {val}', []).append((pos, d, r))
        s = f'{pos:6.2f} in {d:5.2f}  roof ' + ','.join(f'{z:.2f}' for z in r)
        for nm in ('P01-NE', 'P01-N', 'P01-E'):
            w = C[nm].get(key, [])
            if w: s += f'  {nm[4:]} top {max(w):.2f}'
        print(s)


def main():
    K = T.load_kit(sys.argv[1])
    prof(K, 'x', 15.0, 19.5, 23.3, 0.1); prof(K, 'x', 16.6, 19.5, 23.3, 0.1)
    for y in (15.0, 16.5, 18.0, 20.0, 21.0): prof(K, 'y', y, 17.5, 23.6, 0.1)
    print('== the plan line and the line 1.5 m in, per cut: where the cut crosses the plan line; the underside at the sample nearest it; the sample nearest 1.5 m back and its underside')
    for k, rows in ROWS.items():
        a, b = next((a, b) for a, b in zip(rows, rows[1:]) if a[1] >= 0 > b[1]); c = a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1])
        at = min(rows, key=lambda q: abs(q[0] - c)); r15 = min(rows, key=lambda q: abs(q[0] - (c - 1.5)))
        u = lambda q: f'{q[2][0]:.2f}' if q[2] else 'none (no roof)'
        print(f'{k}: plan line at {c:.2f}, underside {u(at)}; 1.5 m in at {r15[0]:.2f}, underside {u(r15)}')


if __name__ == '__main__':
    main()
