#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the roof's shading away from the bend. Why P01-ROOF's normals differ at corners the bend did not move.

The builder shades every piece on its shape (road step 5: plate01_tripo_kit.shading_normals, plate01_creases.shade). Some crease
edges are shaded hard (a normal per side), within one budget per piece: plate01_creases.HARD_SHARE of the piece's interior edges,
spent where splitting a crease removes the most shading error (plate01_creases.pick_hard). The budget is the whole piece's, so new
sharp creases in one part of the roof can take hard edges from another. Each wedge's normal (the corners at a position that no hard
edge separates) is then averaged twice with its neighbours' (plate01_tripo_kit.SHADE_PASSES = 2, plate01_creases.smooth): where a
position's hard edges change, normals can change up to two edges away; where a position moves, its triangles' own normals change,
and normals can change up to three edges away.

This reads P01-ROOF.glb of two kits (every primitive at its node transform, in kit space, Z up; the triangles are kept in file order,
same_shape.json; the positions are the distinct corner positions rounded to 1 micrometre, and each position of one kit is one
position of the other), and reports:
  - the normals: per triangle corner, the angle between its shading normal before and after (as the viewer draws them), and whether
    the corner moved (more than 0.1 mm); for the corners that did not move, how many turned by more than 0.1, 1 and 5 degrees, where,
    and how many of them lie east of x 6.5 m (the bend moved no position east of x 5.82: same_shape.json);
  - the hard edges as each file has them: an interior edge is hard where its two triangles' normals differ at one of its ends or
    both (a hard edge splits the normals at an end where the hard edges cut the triangles round it into groups; nothing else does).
    The interior edges, the budget, the hard edges west and east of x 6.5 (an edge is east when both its ends are), and the edges
    east of x 6.5 that are hard in one kit only, with their extent and their distance from the sky hole's centre (kit.json's circle);
  - a check, the creases found again from each file's triangles with the builder's own functions (plate01_creases.find_creases and
    pick_hard on the positions above): how many of its hard edges are the file's, and the crease edges east of x 6.5 in each kit;
  - for every corner that did not move and turned by more than 0.1, 1 or 5 degrees: how many edges (through the triangles) its
    position is from the nearest end of an edge hard in one kit only (0, 1, 2, 3 or more), and of those 3 or more away, how many
    are within three edges of a position that moved, or (on the whole roof) within two of a crease edge found in one kit only, or
    within three edges of a position that moved by less than the 0.1 mm above but more than 1 micrometre (the draw of road step 9
    moves the free part of the roof by a little everywhere, as rigidly as it can); and how many are none of these (listed, with
    their places and turns, for the 0.1 degree count, with how many edges each is from those four: the caps are 4, 5, 4 and 5,
    meaning none nearer).
    python3 roof_hard_edges.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB, plate01_creases as CR
X_EAST = 6.5


def corners(path):
    """Every triangle corner of a GLB in file order: its position and its shading normal, in kit space (Z up)."""
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); P_, N_ = [], []
    z = lambda Q: np.stack([Q[:, 0], -Q[:, 2], Q[:, 1]], 1)
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); N = WT._acc(J, BIN, pr['attributes']['NORMAL']).astype(np.float64)
            M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; N = N @ np.linalg.inv(M[:3, :3]); N /= np.linalg.norm(N, axis=1, keepdims=True)
            I = WT._acc(J, BIN, pr['indices']).astype(np.int64).reshape(-1)
            P_.append(z(P)[I]); N_.append(z(N)[I])
    return np.concatenate(P_), np.concatenate(N_)


def positions(P):
    """The distinct positions of the corners P (rounded to 1 um), and each corner's position."""
    U, gid = np.unique(np.round(P, 6), axis=0, return_inverse=True); return U, gid.ravel()


def file_hard(G, N, k):
    """The interior edges (as lo * k + hi of their positions), and per edge whether its two triangles' normals (N per corner)
    differ at its lower end and at its upper end."""
    m = len(G); sides = [(0, 1), (1, 2), (2, 0)]
    p = np.concatenate([G[:, i] for i, j in sides]); q = np.concatenate([G[:, j] for i, j in sides])
    ci = np.concatenate([3 * np.arange(m) + i for i, j in sides]); cj = np.concatenate([3 * np.arange(m) + j for i, j in sides])
    key = np.minimum(p, q) * k + np.maximum(p, q); c_lo, c_hi = np.where(p < q, ci, cj), np.where(p < q, cj, ci)
    o = np.argsort(key, kind='stable'); key, c_lo, c_hi = key[o], c_lo[o], c_hi[o]
    u, st, cnt = np.unique(key, return_index=True, return_counts=True); assert (cnt <= 2).all(), 'an edge with more than two triangles'
    a = st[cnt == 2]; b = a + 1
    return u[cnt == 2], (N[c_lo[a]] * N[c_lo[b]]).sum(1) < 1 - 1e-9, (N[c_hi[a]] * N[c_hi[b]]).sum(1) < 1 - 1e-9


def found_again(U, gid):
    """The builder's crease edges (position pairs) and which of them are hard, found from the triangles."""
    G = gid.reshape(-1, 3); A, B, C = U[G[:, 0]], U[G[:, 1]], U[G[:, 2]]; fn = np.cross(B - A, C - A); fl = np.linalg.norm(fn, axis=1)
    fn = np.where(fl[:, None] > 1e-20, fn / np.maximum(fl, 1e-30)[:, None], 0.0)
    ce, rec, info = CR.find_creases(U, G, fn, with_lines=True); hm, got = CR.pick_hard(U, G, fn, ce, rec['interior_edges'])
    return ce, hm


def hops(G, src, cap):
    """Edges (through the triangles G) from every position to the nearest of src; cap where none is within cap - 1."""
    k = int(G.max()) + 1; Eg = np.concatenate([G[:, [0, 1]], G[:, [1, 2]], G[:, [2, 0]]]); Eg = np.concatenate([Eg, Eg[:, ::-1]])
    d = np.full(k, cap, np.int64)
    if src: d[np.asarray(sorted(src), np.int64)] = 0
    for h in range(1, cap):
        nb = Eg[d[Eg[:, 0]] == h - 1, 1]; nb = nb[d[nb] > h]; d[nb] = h
    return d


def ext(Q):
    return {a: [round(float(Q[:, k].min()), 2), round(float(Q[:, k].max()), 2)] for k, a in enumerate('xyz')} if len(Q) else None


def main():
    kb, ka, dest = sys.argv[1:4]
    Pb, Nb = corners(os.path.join(kb, 'P01-ROOF.glb')); Pa, Na = corners(os.path.join(ka, 'P01-ROOF.glb'))
    assert Pb.shape == Pa.shape, 'the triangles must be kept in file order'
    moved = np.linalg.norm(Pa - Pb, axis=1) > 1e-4; ang = np.degrees(np.arccos(np.clip((Na * Nb).sum(1), -1, 1)))
    east = Pb[:, 0] > X_EAST
    Ub, gb = positions(Pb); Ua, ga = positions(Pa); k = len(Ub)
    pairs = np.unique(np.stack([gb, ga], 1), axis=0); assert len(pairs) == len(Ub) == len(Ua), 'each position must be one position of the other kit'
    to_b = np.empty(len(Ua), np.int64); to_b[pairs[:, 1]] = pairs[:, 0]
    G = gb.reshape(-1, 3)   # both kits' triangles, as the before kit's positions
    ub, lb, hb = file_hard(G, Nb, k); ua, la, ha = file_hard(G, Na, k); assert (ub == ua).all(), 'the same interior edges'
    Hb, Ha = set(ub[lb | hb].tolist()), set(ua[la | ha].tolist())
    east_pos = Ub[:, 0] > X_EAST; is_east = lambda q: bool(east_pos[q // k] and east_pos[q % k])
    eb, ea = {q for q in Hb if is_east(q)}, {q for q in Ha if is_east(q)}
    hole = json.load(open(os.path.join(ka, 'kit.json')))['sky_hole']; hc = np.array([hole['x'], hole['y']], float)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'corners': int(len(Pb)), 'corners_moved_over_0_1_mm': int(moved.sum()),
           'positions': int(k), 'positions_moved_over_0_1_mm': int(len(np.unique(gb[moved]))), 'sky_hole_circle': hole}
    n_int = int(len(ub))
    rep['hard_edges'] = {'interior_edges': n_int, 'budget': int(CR.HARD_SHARE * n_int), 'hard_before_after': [len(Hb), len(Ha)],
                         'hard_splitting_both_ends_before_after': [int((lb & hb).sum()), int((la & ha).sum())],
                         'hard_in_one_kit_only': len(Hb ^ Ha),
                         'hard_west_of_x_6_5_before_after': [len(Hb) - len(eb), len(Ha) - len(ea)],
                         'hard_east_of_x_6_5_before_after': [len(eb), len(ea)]}
    for lab, S in (('east_of_x_6_5_hard_only_before', eb - ea), ('east_of_x_6_5_hard_only_after', ea - eb)):
        Q = np.array([(Ub[q // k] + Ub[q % k]) / 2 for q in S]) if S else np.zeros((0, 3)); r = np.hypot(Q[:, 0] - hc[0], Q[:, 1] - hc[1]) if len(Q) else np.zeros(0)
        rep['hard_edges'][lab] = {'edges': len(S), 'midpoints_extent_m': ext(Q),
                                  'distance_from_the_sky_hole_centre_m_p10_p50_p90': [round(float(v), 2) for v in np.percentile(r, [10, 50, 90])] if len(r) else None,
                                  'within_3_5_m_of_the_sky_hole_centre': int((r < 3.5).sum())}
    # the check: the creases found again with the builder's functions
    ceb, hmb = found_again(Ub, gb); cea, hma = found_again(Ua, ga)
    key = lambda E_: set((np.sort(E_, 1)[:, 0] * k + np.sort(E_, 1)[:, 1]).tolist()) if len(E_) else set()
    Fb, Fa, Cb, Ca = key(ceb[hmb]), key(to_b[cea[hma]]), key(ceb), key(to_b[cea])
    rep['found_again'] = {'hard_before_after': [len(Fb), len(Fa)], 'of_them_hard_in_the_file_before_after': [len(Fb & Hb), len(Fa & Ha)],
                          'crease_edges_before_after': [len(Cb), len(Ca)], 'crease_edges_in_one_kit_only': len(Cb ^ Ca),
                          'crease_edges_east_of_x_6_5_before_after': [sum(map(is_east, Cb)), sum(map(is_east, Ca))],
                          'crease_edges_east_of_x_6_5_in_one_kit_only': sum(map(is_east, Cb ^ Ca))}
    # how far each corner is, in edges, from an end of an edge hard in one kit only, from a moved position, and from a crease found in one kit only
    ends = lambda S: {q // k for q in S} | {q % k for q in S}
    ds = hops(G, ends(Hb ^ Ha), 4)[gb]; dm = hops(G, set(np.unique(gb[moved]).tolist()), 5)[gb]; dc = hops(G, ends(Cb ^ Ca), 4)[gb]
    tiny = (np.linalg.norm(Pa - Pb, axis=1) > 1e-6) & ~moved; dt = hops(G, set(np.unique(gb[tiny]).tolist()), 5)[gb]
    rep['positions_moved_by_1_um_to_0_1_mm'] = int(len(np.unique(gb[tiny])))
    rep['positions_on_an_edge_hard_in_one_kit_only'] = len(ends(Hb ^ Ha)); rep['normals'] = {}
    for thr in (0.1, 1.0, 5.0):
        d = ang > thr; still = d & ~moved; se = still & east
        rec = {'corners': int(d.sum()), 'of_them_not_moved': int(still.sum()), 'not_moved_extent_m': ext(Pb[still]),
               'not_moved_east_of_x_6_5': int(se.sum()), 'not_moved_east_of_x_6_5_extent_m': ext(Pb[se]),
               'not_moved_east_of_x_6_5_turn_deg_p50_p99_max': [round(float(v), 2) for v in np.percentile(ang[se], [50, 99, 100])] if se.any() else None}
        for lab, m in (('not_moved_east_of_x_6_5', se), ('not_moved', still)):
            far = m & (ds >= 3); near_m = far & (dm <= 3); near_c = far & (dm > 3) & (dc <= 2)
            rec[lab + '_edges_from_an_edge_hard_in_one_kit_only_0_1_2_3plus'] = [int((m & (ds == h)).sum()) for h in (0, 1, 2)] + [int(far.sum())]
            rec[lab + '_of_the_3plus_within_3_edges_of_a_moved_position'] = int(near_m.sum())
            rec[lab + '_of_the_rest_within_2_edges_of_a_crease_found_in_one_kit_only'] = int(near_c.sum())
            near_t = far & (dm > 3) & (dc > 2) & (dt <= 3); none = far & (dm > 3) & (dc > 2) & (dt > 3)
            rec[lab + '_of_the_rest_within_3_edges_of_a_position_moved_by_1_um_to_0_1_mm'] = int(near_t.sum())
            rec[lab + '_none_of_these'] = int(none.sum())
            if lab == 'not_moved' and thr == 0.1 and none.any():
                rec['none_of_these_each_x_y_z_turn_deg_and_edges_from_a_hard_edge_change_a_move_a_crease_change_a_small_move'] = [
                    [round(float(v), 3) for v in Pb[i]] + [round(float(ang[i]), 2), int(ds[i]), int(dm[i]), int(dc[i]), int(dt[i])] for i in np.nonzero(none)[0][:40]]
        rep['normals'][f'turned_over_{thr}_deg'] = rec
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k_: v for k_, v in rep.items() if k_ != 'what'}, indent=1))


if __name__ == '__main__':
    main()
