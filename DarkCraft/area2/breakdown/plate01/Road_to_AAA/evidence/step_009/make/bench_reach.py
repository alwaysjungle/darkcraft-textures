#!/usr/bin/env python3
"""Road step 9: the north-east bench on the render walk grid, before and after this step. Step 6's note for step 18 (road.json
carried) found the NE bench not reachable since step 6: its top (1.4-1.6 m, x 16.5-22.25, y 20.75-21.75) and its south step
(0.83-0.97 m, x 20.25-20.75, y 14-16) were reached only from P01-N's lip, which came down at step 6. The scorecard's bench_NE reads
the median ground of the walkable cells under 2 m over x 15-19.5, y 19.5-21.5.

For each of these three boxes, on each kit's walk_grid.json (the builder's render walk grid, 0.25 m cells) with
plate01_collision_check.reachable (the scorecard's rule: ground under 1.6 m, steps up under 0.55 m, from the spawn at x 12, y 12):
its cells, how many are walkable and reachable in each kit, and the ground of its reachable cells (p10, p50, p90) in each kit.
    python3 bench_reach.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
REPO = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), *(['..'] * 8)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
from plate01_collision_check import reachable

BOXES = {"step 6's note: the bench top": (16.5, 22.25, 20.75, 21.75), "step 6's note: the bench's south step": (20.25, 20.75, 14.0, 16.0),
         "the scorecard's bench_NE zone": (15.0, 19.5, 19.5, 21.5)}


def load(kd):
    G = json.load(open(os.path.join(kd, 'walk_grid.json'))); H = np.array([np.nan if v is None else v for v in G['h']], float).reshape(G['ny'], G['nx'])
    w, s = reachable(H, G['cell']); c = G['cell']
    X, Y = np.meshgrid(G['x0'] + (np.arange(G['nx']) + 0.5) * c, G['y0'] + (np.arange(G['ny']) + 0.5) * c)
    return H, w, s, X, Y


def pct(v):
    return [round(float(q), 2) for q in np.percentile(v, [10, 50, 90])] if len(v) else None


def main():
    kb, ka, dest = sys.argv[1:4]; K = {'before': load(kb), 'after': load(ka)}; rep = {'what': __doc__.split('\n    python3')[0].strip(), 'boxes': {}}
    for name, (x0, x1, y0, y1) in BOXES.items():
        rec = {'box_x_y_m': [x0, x1, y0, y1]}
        for tag, (H, w, s, X, Y) in K.items():
            m = (X >= x0) & (X <= x1) & (Y >= y0) & (Y <= y1)
            rec[tag] = {'cells': int(m.sum()), 'walkable': int((w & m).sum()), 'reachable': int((s & m).sum()),
                        'ground_of_reachable_m_p10_p50_p90': pct(H[s & m]), 'ground_of_walkable_m_p10_p50_p90': pct(H[w & m])}
        rep['boxes'][name] = rec; print(name, json.dumps(rec))
    json.dump(rep, open(dest, 'w'), indent=1)


if __name__ == '__main__':
    main()
