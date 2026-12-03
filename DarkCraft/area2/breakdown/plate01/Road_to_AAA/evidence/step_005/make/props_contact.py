#!/usr/bin/env python3
"""Road step 5, try 2: do the coded props still touch what they stood or hung on? For each prop node of the dressing, before (try 1's
kit) and after (this kit), in kit space (Z up).
The props that stand on the rock (fungus caps, candle stubs, clay posts): the exact smallest distance between the prop's triangles
and the 11 structural pieces' triangles near it (plate01_mesh_gap.mesh_gap, see below; the rock's triangles whose bounding box comes
within 15 cm of the prop's, widened to 50 cm and 2 m when the gap is larger than that, so the answer is exact), and which piece the
nearest point is on. 0 mm means the prop meets or cuts into the rock; a prop that touched before and shows a gap after has come loose.
Every prop also gets the gap sampled from its surface (vertices, edge midpoints and triangle centroids) to the rock, exact to each
point's 24 nearest structural triangles (by centroid; scipy cKDTree), and the share of those points within 5 mm of the rock (how
much of it lies against the rock). For props that rest on other props or hang (flames, pegs, wires) the gap to the rock is where
they stand, not a contact.
Props that rest on other props are measured against those exactly, triangle to triangle (plate01_mesh_gap.mesh_gap: every vertex
of each against every triangle of the other, every edge against every edge, and every edge through every triangle; points sampled
on two small meshes can miss their nearest pair by millimetres, a wire's triangles running its whole 3 m length): each flame against
the candle stubs, each brass peg against the clay posts (those whose bounding box comes within 15 cm of the prop's), and each end of
each brass wire against the brass pegs within 15 cm of that end's tip (the wire's tip along its axis); for a wire end it also gives
where along the wire the contact is, from its tip.
    python3 props_contact.py BEFORE_KIT_DIR AFTER_KIT_DIR OUT.json
"""
import glob, json, os, sys
import numpy as np
from scipy.spatial import cKDTree
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import props_shading as PSH   # nodes(), kind(), samples(), tri_dist()
REPO = os.path.abspath(os.path.join(E, *(['..'] * 7))); sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_mesh_gap as MG
NB, WT = PSH.NB, PSH.WT

ON = {'flame': ('candle stub',), 'brass peg': ('clay post',), 'brass wire': ('brass peg',)}   # what each rests on (flames and wires as plate01_prop_shading.RESTS_ON)
ROCK_KINDS = ('amber fungus cap', 'candle stub', 'clay post')   # what stands on the rock

def joined(nodes_):
    V, F, off = [], [], 0
    for n in nodes_: V.append(n['K']); F.append(n['F'] + off); off += len(n['K'])
    return np.vstack(V), np.vstack(F)

def exact(a, bs):
    """The smallest distance between node a's surface and the nodes bs' (plate01_mesh_gap.mesh_gap), and the point on a where it is reached."""
    d, pa, _ = MG.mesh_gap(a['K'], a['F'], *joined(bs)); return d, pa

def rock(kit):
    """Every structural triangle of the kit, in kit space, with the piece it belongs to."""
    A, B, C, who, names = [], [], [], [], []
    for p in sorted(glob.glob(os.path.join(kit, 'P01-*.glb'))):
        pid = os.path.basename(p)[:-4]
        if pid == 'P01-DRESSING': continue
        J, BIN = WT._glb(p); Ms = NB.world_matrices(J)
        for ni, nd in enumerate(J['nodes']):
            if 'mesh' not in nd: continue
            for pr in J['meshes'][nd['mesh']]['primitives']:
                P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
                P = np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
                A.append(P[F[:, 0]]); B.append(P[F[:, 1]]); C.append(P[F[:, 2]]); who.append(np.full(len(F), len(names))); names.append(pid)
    return np.vstack(A), np.vstack(B), np.vstack(C), np.concatenate(who), names

def gaps(X, R, tree, k=24):
    A, B, C = R[0], R[1], R[2]; _, idx = tree.query(X, k=k); best = np.full(len(X), np.inf); arg = np.zeros(len(X), np.int64)
    for j in range(k):   # each point against its own j-th candidate triangle
        t = idx[:, j]; d = one_to_one(X, A[t], B[t], C[t]); m = d < best; best[m] = d[m]; arg[m] = t[m]
    return best, arg

def one_to_one(p, a, b, c):
    """Distance from each point p[i] to its own triangle (a[i], b[i], c[i])."""
    ab, ac, ap = b - a, c - a, p - a; d1 = (ab * ap).sum(1); d2 = (ac * ap).sum(1); bp = p - b; d3 = (ab * bp).sum(1); d4 = (ac * bp).sum(1)
    cp = p - c; d5 = (ab * cp).sum(1); d6 = (ac * cp).sum(1); va = d3 * d6 - d5 * d4; vb = d5 * d2 - d1 * d6; vc = d1 * d4 - d3 * d2
    den = np.where(np.abs(va + vb + vc) < 1e-30, 1e-30, va + vb + vc); v = vb / den; w = vc / den; inside = (va >= 0) & (vb >= 0) & (vc >= 0)
    q = a + ab * v[:, None] + ac * w[:, None]
    def seg(e0, e1):
        d = e1 - e0; t = np.clip(((p - e0) * d).sum(1) / np.maximum((d * d).sum(1), 1e-30), 0, 1); return np.linalg.norm(p - (e0 + d * t[:, None]), axis=1)
    return np.where(inside, np.linalg.norm(p - q, axis=1), np.minimum(np.minimum(seg(a, b), seg(b, c)), seg(c, a)))

def main(before, after, dest):
    out = {'what': __doc__.split('\n    python3')[0].strip(), 'objects': {}, 'by_kind': {}, 'on_other_props': {}, 'on_other_props_by_kind': {}}
    for when, kit in (('before', before), ('after', after)):
        R = rock(kit); tree = cKDTree((R[0] + R[1] + R[2]) / 3); nodes = PSH.nodes(os.path.join(kit, 'P01-DRESSING.glb'))
        lo, hi = np.minimum(np.minimum(R[0], R[1]), R[2]), np.maximum(np.maximum(R[0], R[1]), R[2])
        for name, nd in sorted(nodes.items()):
            K = nd['K']; X = PSH.samples(K, nd['F']); d, t = gaps(X, R, tree); i = int(np.argmin(d))
            row = {'gap_mm_sampled': round(float(d[i]) * 1000, 2), 'nearest_piece_sampled': R[4][R[3][t[i]]], 'share_of_its_surface_points_within_5_mm': round(float((d <= 0.005).mean()), 4)}
            if PSH.kind(name) in ROCK_KINDS:
                b = MG.box(K)
                for reach in (0.15, 0.5, 2.0):
                    m = np.all(hi >= b[0] - reach, 1) & np.all(lo <= b[1] + reach, 1)
                    if not m.any(): continue
                    T = np.stack([R[0][m], R[1][m], R[2][m]], 1); g, pa, pr = MG.mesh_gap(K, nd['F'], T.reshape(-1, 3), np.arange(3 * len(T)).reshape(-1, 3))
                    if g <= reach: break
                _, dq = MG.point_tri(np.repeat(pr[None], len(T), 0), T[:, 0], T[:, 1], T[:, 2]); who = np.flatnonzero(m)[int(np.argmin(dq))]
                row.update(gap_mm=round(g * 1000, 2), nearest_piece=R[4][R[3][who]], rock_triangles_searched=int(m.sum()))
            out['objects'].setdefault(name, {'kind': PSH.kind(name)})[when] = row
        for name, nd in sorted(nodes.items()):
            on = ON.get(PSH.kind(name))
            if not on: continue
            under = [n for k, n in nodes.items() if PSH.kind(k) in on]; row = out['on_other_props'].setdefault(name, {'kind': PSH.kind(name), 'rests_on': ' or '.join(on)})
            boxes = [MG.box(n['K']) for n in under]
            if PSH.kind(name) != 'brass wire':
                near = [under[i] for i in MG.near(boxes, MG.box(nd['K']), 0.15)]
                row[when] = {'gap_mm': round(exact(nd, near)[0] * 1000, 2) if near else None, 'supports_near': len(near)}; continue
            K = nd['K']; c = K.mean(0); a = np.linalg.svd(K - c, full_matrices=False)[2][0]; t = (K - c) @ a; r = {}
            for e, lab in ((1, 'end_plus'), (-1, 'end_minus')):
                tip = c + a * e * (e * t).max(); near = [under[i] for i in MG.near(boxes, (tip, tip), 0.15)]
                if not near: r[lab] = {'gap_mm': None, 'pegs_near': 0}; continue
                d, pa = exact(nd, near); r[lab] = {'gap_mm': round(d * 1000, 2), 'pegs_near': len(near), 'contact_from_the_tip_mm': round(float(e * ((tip - pa) @ a)) * 1000, 1)}
            row[when] = r
    for name, r in out['on_other_props'].items():
        g = out['on_other_props_by_kind'].setdefault(r['kind'], {'objects': 0, 'rests_on': r['rests_on'], 'contacts': 0, 'gap_mm_before_max': 0.0, 'gap_mm_after_max': 0.0, 'gap_grew_by_mm_max': 0.0, 'touching_before': 0, 'touching_after': 0})
        g['objects'] += 1
        pairs = [(r['before'][k]['gap_mm'], r['after'][k]['gap_mm']) for k in ('end_plus', 'end_minus')] if r['kind'] == 'brass wire' else [(r['before']['gap_mm'], r['after']['gap_mm'])]
        pairs = [(b, a_) for b, a_ in pairs if b is not None and a_ is not None]
        for b, a_ in pairs:
            g['contacts'] += 1; g['gap_mm_before_max'] = max(g['gap_mm_before_max'], b); g['gap_mm_after_max'] = max(g['gap_mm_after_max'], a_); g['gap_grew_by_mm_max'] = round(max(g['gap_grew_by_mm_max'], a_ - b), 2)
            g['touching_before'] += b <= 1.0; g['touching_after'] += a_ <= 1.0
    for name, r in out['objects'].items():
        if r['kind'] not in ROCK_KINDS: continue
        g = out['by_kind'].setdefault(r['kind'], {'objects': 0, 'gap_mm_before_max': 0.0, 'gap_mm_after_max': 0.0, 'gap_grew_by_mm_max': 0.0, 'gap_shrank_by_mm_max': 0.0,
                                                  'touching_before': 0, 'touching_after': 0, 'came_loose': []})
        g['objects'] += 1; g['gap_mm_before_max'] = max(g['gap_mm_before_max'], r['before']['gap_mm']); g['gap_mm_after_max'] = max(g['gap_mm_after_max'], r['after']['gap_mm'])
        g['gap_grew_by_mm_max'] = round(max(g['gap_grew_by_mm_max'], r['after']['gap_mm'] - r['before']['gap_mm']), 2); g['gap_shrank_by_mm_max'] = round(max(g['gap_shrank_by_mm_max'], r['before']['gap_mm'] - r['after']['gap_mm']), 2)
        g['touching_before'] += r['before']['gap_mm'] <= 1.0; g['touching_after'] += r['after']['gap_mm'] <= 1.0
        if r['before']['gap_mm'] <= 1.0 < r['after']['gap_mm']: g['came_loose'].append(name)
    out['by_kind'] = dict(sorted(out['by_kind'].items())); out['came_loose'] = sorted(n for g in out['by_kind'].values() for n in g['came_loose'])
    json.dump(out, open(dest, 'w'), indent=1)
    for k, g in out['by_kind'].items(): print(k, g)
    for k, g in out['on_other_props_by_kind'].items(): print('on other props:', k, g)
    print('came loose:', out['came_loose'])

if __name__ == '__main__': main(*sys.argv[1:4])
