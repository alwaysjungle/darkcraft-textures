#!/usr/bin/env python3
"""Road step 8 (as step 7 made it): where a player can walk, before and after (the scorecard's reachability rule), on the render walk grid and on the
collision walk grid.

The scorecard (plate01_road.py) takes the kit's walk grid (Map_Pieces/kit/walk_grid.json: ground height per 0.25 m cell), calls a
cell walkable when its ground is under 1.6 m, and floods from the heap (x 12, y 12) to every walkable neighbour (4-connected) that
is less than 0.55 m higher than the cell it is reached from. The same flood is run here on the render walk grid and on the walk
grid computed from the collision meshes (collision/walk_grid_from_collision.npy, written by plate01_collision.py), for both kits.
Reported: walkable and reachable cells and area; the cells reachable before and not after (and the reverse), where they are, their
heights, and the piece whose surface is their ground (the GLB with a triangle within 8 cm of that height on the cell's centre line);
the cells whose ground moved by more than 1 cm; and, on the collision grid, the first cells of the path that reaches the NE bench
(x 18.0, y 21.25) from the heap, where the render and the collision heights differ by more than 5 cm. Writes route.json and
route_change.png (heights before and after with the reachable area outlined in red, and the change in height with the cells no longer
reachable outlined in black).

    python3 route_change.py KIT_BEFORE KIT_AFTER OUT_DIR
"""
import json, os, sys
from collections import deque
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB, plate01_roof_bend as RB
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
C = 0.25


def grid(kit_dir):
    g = json.load(open(os.path.join(kit_dir, 'walk_grid.json'))); return np.array([np.nan if v is None else v for v in g['h']]).reshape(g['ny'], g['nx'])


def flood(H):
    walk = (H < 1.6) & ~np.isnan(H); sy, sx = int(12.0 / C), int(12.0 / C); seen = np.zeros_like(walk); par = {}; q = deque([(sy, sx)]); seen[sy, sx] = True
    while q:
        j_, i_ = q.popleft()
        for dj, di in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            a_, b_ = j_ + dj, i_ + di
            if 0 <= a_ < H.shape[0] and 0 <= b_ < H.shape[1] and walk[a_, b_] and not seen[a_, b_] and H[a_, b_] - H[j_, i_] < 0.55: seen[a_, b_] = True; par[(a_, b_)] = (j_, i_); q.append((a_, b_))
    return walk, seen, par


def owners(kit_dir, cells, Hgrid):
    """Per piece: how many of the cells have a triangle of that piece within 8 cm of the cell's ground height on its centre line."""
    out = {}
    for f in sorted(os.listdir(kit_dir)):
        if not (f.startswith('P01-') and f.endswith('.glb')): continue
        J, BIN = WT._glb(os.path.join(kit_dir, f)); Ms = NB.world_matrices(J); Ps, Fs, off = [], [], 0
        for ni, nd in enumerate(J['nodes']):
            if 'mesh' not in nd: continue
            for pr in J['meshes'][nd['mesh']]['primitives']:
                P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
                Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Fs.append(WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3) + off); off += len(P)
        hs = RB.hits(np.vstack(Ps), np.vstack(Fs), 0.0, 0.0, C, Hgrid.shape[1], Hgrid.shape[0]); at = {}
        for j, i, z in hs: at.setdefault((int(j), int(i)), []).append(z)
        n = sum(1 for (j, i) in cells if any(abs(z - Hgrid[j, i]) < 0.08 for z in at.get((j, i), [])))
        if n: out[f[:-4]] = n
    return out


def main():
    kb, ka, out = sys.argv[1:4]; os.makedirs(out, exist_ok=True); rep = {'what': __doc__.split('\n    python3')[0].strip()}; S = {}
    for tag, kd in (('before', kb), ('after', ka)):
        Hr = grid(kd); Hc = np.load(os.path.join(kd, 'collision', 'walk_grid_from_collision.npy')); wr, sr, _ = flood(Hr); wc, sc, pc = flood(Hc); S[tag] = (Hr, Hc, sr, sc, pc)
        rep[tag] = {'render_grid': {'walkable_cells': int(wr.sum()), 'reachable_cells': int(sr.sum()), 'walkable_m2': round(float(wr.sum() * C * C), 1), 'reachable_m2': round(float(sr.sum() * C * C), 1)},
                    'collision_grid': {'walkable_cells': int(wc.sum()), 'reachable_cells': int(sc.sum()), 'reachable_m2': round(float(sc.sum() * C * C), 1),
                                       'reachable_on_collision_not_on_render': int((sc & ~sr).sum()), 'reachable_on_render_not_on_collision': int((sr & ~sc).sum())}}
    Hb, _, sb, _, _ = S['before']; Ha, Hca, sa, sca, pca = S['after']; lost = sb & ~sa; got = sa & ~sb
    moved = ~((Hb == Ha) | (np.isnan(Hb) & np.isnan(Ha))) & (np.abs(np.nan_to_num(Ha - Hb, nan=9)) > 0.01)
    def where(m, H):
        jj, ii = np.nonzero(m)
        return {'cells': int(m.sum()), 'area_m2': round(float(m.sum() * C * C), 2), 'x': [float(ii.min() * C), float((ii.max() + 1) * C)], 'y': [float(jj.min() * C), float((jj.max() + 1) * C)],
                'ground_m_min_p50_max': [round(float(np.nanmin(H[m])), 2), round(float(np.nanmedian(H[m])), 2), round(float(np.nanmax(H[m])), 2)]} if m.any() else {'cells': 0}
    rep['no_longer_reachable_on_the_render_grid'] = where(lost, Ha); rep['newly_reachable_on_the_render_grid'] = where(got, Ha)
    rep['no_longer_reachable_on_the_render_grid']['their_ground_is_a_surface_of'] = owners(ka, list(zip(*np.nonzero(lost))), Ha)
    rep['ground_moved_over_1_cm'] = where(moved, Ha); rep['ground_moved_over_1_cm']['their_ground_after_is_a_surface_of'] = owners(ka, list(zip(*np.nonzero(moved))), Ha)
    k = (int(21.25 / C), int(18.0 / C)); path = [k]
    while path[-1] in pca: path.append(pca[path[-1]])
    rep['after_collision_grid_path_onto_the_bench'] = [{'x': (i + 0.5) * C, 'y': (j + 0.5) * C, 'collision_m': round(float(Hca[j, i]), 2), 'render_m': round(float(Ha[j, i]), 2), 'reachable_on_render': bool(sa[j, i])}
                                                       for j, i in path[::-1] if abs(Hca[j, i] - Ha[j, i]) > 0.05][:8] if sca[k] else None
    json.dump(rep, open(os.path.join(out, 'route.json'), 'w'), indent=1)
    fig, axs = plt.subplots(1, 3, figsize=(21, 7.2), dpi=90); ext = (0, Hb.shape[1] * C, 0, Hb.shape[0] * C); cc = np.arange(Hb.shape[0]) * C + C / 2
    for ax, H, s, t in ((axs[0], Hb, sb, 'before'), (axs[1], Ha, sa, 'after')):
        im = ax.imshow(np.clip(H, 0, 3), origin='lower', extent=ext, cmap='viridis', vmin=0, vmax=3); ax.contour(cc, cc, s.astype(float), [0.5], colors='r', linewidths=1)
        ax.set_title(f'{t}: ground height (m), reachable from the heap outlined red ({s.sum() * C * C:.1f} m2)', fontsize=9); plt.colorbar(im, ax=ax, fraction=0.04)
    D = np.where(np.isnan(Ha) | np.isnan(Hb), np.nan, Ha - Hb); im = axs[2].imshow(D, origin='lower', extent=ext, cmap='coolwarm', vmin=-0.6, vmax=0.6)
    axs[2].contour(cc, cc, lost.astype(float), [0.5], colors='k', linewidths=1.2); axs[2].set_title('ground after minus before (m); no longer reachable outlined black', fontsize=9); plt.colorbar(im, ax=axs[2], fraction=0.04)
    for ax in axs: ax.set_xlim(4, 25); ax.set_ylim(4, 25.5); ax.set_xlabel('x (m, plan east)', fontsize=8); ax.set_ylabel('y (m, plan north)', fontsize=8)
    fig.tight_layout(); fig.savefig(os.path.join(out, 'route_change.png'))
    print(json.dumps({x: rep[x] for x in ('before', 'after', 'no_longer_reachable_on_the_render_grid', 'newly_reachable_on_the_render_grid')})); print(rep['after_collision_grid_path_onto_the_bench'])


if __name__ == '__main__':
    main()
