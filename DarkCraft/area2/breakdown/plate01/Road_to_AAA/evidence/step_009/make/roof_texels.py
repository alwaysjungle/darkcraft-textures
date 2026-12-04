#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): where the roof's texel density changed. The scorecard's texel density of a piece (plate01_road.py piece_stats) is
sqrt(UV area x base colour pixels / surface area) over the whole piece, so a bend that adds surface under the same map lowers it even
where nothing on show changed. Here P01-ROOF's triangles (its GLB, every primitive at its node transform, kit space, Z up;
make/texel_stretch.py's loader) are split by where they are: the centroid inside the plan's room outline (plate01_map_pieces.O) widened
by 0.6 m, or outside it; and by which way they face: down (the underside, normal z < 0) or up. Per class and per kit: surface area (m2),
UV area, and texel density by the scorecard's formula over that class (base colour 4096 x 4096 px). Also the triangles the bend moved
(any corner moved by more than 0.1 mm; the triangles keep their file order): their area before and after, by class.
    python3 roof_texels.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np, cv2
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import texel_stretch as TS
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP
finally: sys.argv = argv
O = np.array(MP.O, np.float32).reshape(-1, 1, 2); PX = 4096 * 4096; WIDEN = 0.6


def tri(P, U, F):
    a, b, c = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]; n = np.cross(b - a, c - a); A = 0.5 * np.linalg.norm(n, axis=1)
    ua, ub, uc = U[F[:, 0]], U[F[:, 1]], U[F[:, 2]]; d1, d2 = ub - ua, uc - ua; UA = 0.5 * np.abs(d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0])
    return A, UA, n[:, 2] < 0, (a + b + c) / 3


def main():
    kb, ka, dest = sys.argv[1:4]; K = {}
    for tag, kd in (('before', kb), ('after', ka)):
        P, U, F = TS.load(os.path.join(kd, 'P01-ROOF.glb')); K[tag] = (P, F) + tri(P, U, F)
    Pb, Fb, Ab, UAb, Db, Cb = K['before']; Pa, Fa, Aa, UAa, Da, Ca = K['after']
    assert len(Fb) == len(Fa), 'the triangle count changed'
    ins = np.array([cv2.pointPolygonTest(O, (float(x), float(y)), True) >= -WIDEN for x, y in Cb[:, :2]])   # by the place before
    moved = np.zeros(len(Fb), bool)
    for k in range(3): moved |= np.linalg.norm(Pa[Fa[:, k]] - Pb[Fb[:, k]], axis=1) > 1e-4
    dens = lambda A, UA: round(float(np.sqrt(min(UA.sum(), 1.0) * PX / max(A.sum(), 1e-9))), 1)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'triangles': int(len(Fb)), 'triangles_moved': int(moved.sum()), 'classes': {}}
    for lab, m in (('whole_roof', np.ones(len(Fb), bool)), ('in_the_room_facing_down', ins & Db), ('in_the_room_facing_up', ins & ~Db),
                   ('outside_the_room_facing_down', ~ins & Db), ('outside_the_room_facing_up', ~ins & ~Db)):
        rep['classes'][lab] = {'triangles': int(m.sum()), 'of_them_moved': int((m & moved).sum()),
                               'area_m2_before_after': [round(float(Ab[m].sum()), 2), round(float(Aa[m].sum()), 2)],
                               'moved_triangles_area_m2_before_after': [round(float(Ab[m & moved].sum()), 2), round(float(Aa[m & moved].sum()), 2)],
                               'texel_density_px_per_m_before_after': [dens(Ab[m], UAb[m]), dens(Aa[m], UAa[m])]}
    rep['note'] = ('classes by each triangle\'s centroid before the step and its facing before; the UVs are the same in both kits '
                   '(same_shape.json), so a class\'s density changes only with its surface area')
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps(rep['classes'], indent=1))


if __name__ == '__main__':
    main()
