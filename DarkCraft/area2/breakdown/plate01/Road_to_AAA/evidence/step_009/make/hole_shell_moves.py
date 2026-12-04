#!/usr/bin/env python3
"""Road step 9: how far the draw moved the roof's shell round the sky hole.

Rule 8 (plate01_roof_draw.py) holds the roof within HOLE_PAD (0.45 m) of the sky hole's opening, the narrowest open area the roof's
plan cover surrounds. The roof's shell round the hole flares out above the opening: its top, up to 9.3 m high, lies further out. This
compares the roof's positions in the two kits (corner by corner: the triangles are the same, in the same file order; same_shape.json)
within 2.8 m (kit.json's sky-hole circle, r 2.35 m, widened by the pad), 3.5 m and 4.5 m of kit.json's sky-hole centre, in plan:
how many distinct positions there are, how many moved by more than 5 mm, the largest move, and the highest roof point there in each
kit. No S-bend acts within 4.5 m of the centre (P01-N's, P01-S's and P01-W's bends move no position there: same_shape.json, steps 6-8),
so these moves are the draw's.
    python3 hole_shell_moves.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import same_shape9 as SS
r3 = lambda v: round(float(v), 3)


def main():
    kb, ka, dest = sys.argv[1:4]; kj = json.load(open(os.path.join(ka, 'kit.json'))); sh = kj['sky_hole']; c = np.array([sh['x'], sh['y']])
    (_, Pb, Fb), = SS.prims(os.path.join(kb, 'P01-ROOF.glb')); (_, Pa, Fa), = SS.prims(os.path.join(ka, 'P01-ROOF.glb'))
    assert len(Fb) == len(Fa)
    Cb, Ca = Pb[Fb].reshape(-1, 3), Pa[Fa].reshape(-1, 3)
    _, u = np.unique(np.round(Cb / 1e-5).astype(np.int64), axis=0, return_index=True); Cb, Ca = Cb[u], Ca[u]   # distinct positions before
    d = np.linalg.norm(Cb[:, :2] - c, axis=1); mv = np.linalg.norm(Ca - Cb, axis=1); out = {}
    for r in (2.8, 3.5, 4.5):
        s = d < r
        out[f'within_{r}_m'] = {'positions': int(s.sum()), 'moved_over_5_mm': int((mv[s] > 0.005).sum()), 'largest_move_mm': round(float(mv[s].max()) * 1000, 1),
                                'highest_roof_point_m_before_after': [r3(Cb[s, 2].max()), r3(Ca[s, 2].max())]}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'sky_hole_centre_kit_json': [float(c[0]), float(c[1])], 'by_radius': out}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps(out))


if __name__ == '__main__':
    main()
