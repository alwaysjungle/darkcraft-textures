#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the roof over P01-NE's top, before and after this step. Over the leak test's 0.25 m grid (plate01_kit_leaks.py's roof
seal, made again here with numpy: plate01_roof_bend.hits / top_of / first_above rasterise each GLB's triangles at the cell centres):
TOP, the highest surface of every piece but the roof and the dressing; per cell, the roof's lowest surface above z = -1 (the leak
test's UND) and its highest surface. Each cell whose highest piece is P01-NE, P01-E or P01-N, with its top over 3 m (a wall's top),
is (a) without roof: no roof surface over the cell; (b) under the wall's top: roof over the cell, all of it below the wall's top (the
rim runs inside the wall's body there, and the wall's top is the outer surface); or (c) roof above it: the roof's highest surface over
the cell is above the wall's top. Counted for every such cell, for the leak test's inner wall cells (INNER: over 3 m and next to a
cell under 1.6 m), and for P01-NE by its two arms (the east arm, y under 21.75, its face near x 22.2; the north arm, y 21.75 and over,
its face near y 22).
The leak test's own counts (no roof over an inner wall cell) are made again from the same grid, as a check on it.
    python3 wall_top_cover.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np, cv2
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB, plate01_roof_bend as RB
C4, N4 = 0.25, 96
WALLS = ('P01-NE', 'P01-E', 'P01-N')


def load(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Fs, off = [], [], 0
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            if pr.get('mode', 4) != 4: continue
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
            M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Fs.append(F + off); off += len(P)
    return np.vstack(Ps), np.vstack(Fs)


def grid(kit_dir):
    TOP = np.full((N4, N4), -np.inf); OWN = np.full((N4, N4), '', object)
    for f in sorted(os.listdir(kit_dir)):
        if not (f.startswith('P01-') and f.endswith('.glb')) or f in ('P01-ROOF.glb', 'P01-DRESSING.glb'): continue
        P, F = load(os.path.join(kit_dir, f)); t = RB.top_of(RB.hits(P, F, 0.0, 0.0, C4, N4, N4), N4, N4); up = ~np.isnan(t) & (t > TOP); TOP[up] = t[up]; OWN[up] = f[:-4]
    TOP[np.isinf(TOP)] = np.nan
    RV, RF = load(os.path.join(kit_dir, 'P01-ROOF.glb')); H = RB.hits(RV, RF, 0.0, 0.0, C4, N4, N4)
    UND, RT = RB.first_above(H, N4, N4, -1.0), RB.top_of(H, N4, N4)
    FLO = (TOP < 1.6) & ~np.isnan(TOP); INNER = (TOP > 3.0) & (cv2.dilate(FLO.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0)
    return TOP, OWN, UND, RT, INNER


def classes(TOP, UND, RT, m):
    none = m & np.isnan(UND); above = m & ~np.isnan(RT) & (RT > TOP); under = m & ~np.isnan(UND) & ~above
    return {'cells': int(m.sum()), 'without_roof': int(none.sum()), 'roof_under_the_wall_top': int(under.sum()), 'roof_above_the_wall_top': int(above.sum())}


def main():
    kb, ka, dest = sys.argv[1:4]; J, I = np.mgrid[0:N4, 0:N4]; X = (I + 0.5) * C4; Y = (J + 0.5) * C4; out = {'what': __doc__.split('\n    python3')[0].strip()}
    for tag, kd in (('before', kb), ('after', ka)):
        TOP, OWN, UND, RT, INNER = grid(kd); r = {}
        for w in WALLS:
            m = (OWN == w) & (TOP > 3.0)
            r[w] = {'all_top_cells': classes(TOP, UND, RT, m), 'inner_cells': classes(TOP, UND, RT, m & INNER)}
            if w == 'P01-NE':
                r[w]['by_arm'] = {lab: classes(TOP, UND, RT, m & mb) for lab, mb in (('east_arm_y_under_21_75', Y < 21.75), ('north_arm_y_21_75_and_over', Y >= 21.75))}
        r['leak_test_inner_wall_cells_without_roof_made_again'] = {'all_walls': int((INNER & np.isnan(UND)).sum()), 'of': int(INNER.sum()),
                                                                   'by_piece': {p: int((INNER & np.isnan(UND) & (OWN == p)).sum()) for p in sorted(set(OWN[INNER]))}}
        out[tag] = r; print(tag, json.dumps(r)[:1500], flush=True)
    json.dump(out, open(dest, 'w'), indent=1)


if __name__ == '__main__':
    main()
