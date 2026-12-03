#!/usr/bin/env python3
"""Plate 01 (road step 5): how each kit mesh is shaded, measured from the exported GLBs (pure numpy, no Blender).

Each structural piece (every P01-*.glb but the dressing), and the dressing as one piece: every node in P01-DRESSING.glb that
carries a mesh (the two husks, the coded props and the roots), each instance as drawn, the counts summed over them (and again
with each mesh counted once), with a table per kind and the husk in full. Each mesh is read from its raw float32 attributes, in
its own space when its node transform is a similarity (a rotation and one scale: angles unchanged), else with the node
transform applied (positions by the matrix, normals by its inverse transpose, tangents by the matrix). Vertices whose positions
are bit-identical are joined (the export splits a surface into copies along its UV seams), and every edge
of the joined surface that two triangles share is an interior edge. Per interior edge:
  normal break   at each end of the edge, the angle between the normal one triangle carries there and the normal the other carries
                 there (0 when both use the same vertex); the edge's break is the larger of its two ends. A break is a hard edge:
                 the shading jumps across it. The acceptance counts edges with a break above 40 degrees.
  normal turn    along each triangle's side of the edge, the angle between the normals at the edge's two ends; the larger side.
                 Shading follows the normal, so when it turns by tens of degrees along one short edge, each triangle reads as a
                 facet. The facet measure.
  dihedral       the angle between the two triangles' planes: the shape itself (the normals do not change it).
Per corner: the angle between the vertex normal and its triangle's plane normal (above 90 degrees the corner is shaded as facing away),
and how large the triangles with such a corner are (their share of the surface area, their median area against all triangles').
Seam edges: interior edges whose two triangles use different vertices at either end (a cut in the UV map, or a normal split).
Real creases (structural pieces and the husk; plate01_creases.py: long, smooth lines of edges where the surface turns more than 40 degrees; the geometry decides
them, so they are the same edges whatever the normals): the facet measure again, apart for the edges with an end on a crease and
the edges away from them (the surfaces), and across each crease edge, the angle between the normals at the far corners of its two
triangles (how much of the crease's turn the shading keeps within one triangle each side), beside the crease's dihedral; apart
for the crease edges the builder's method shades hard (plate01_creases.pick_hard, within 1.9% of the interior edges, where one
shared normal would shade worst; decided by the geometry, so the same edges in every export) and the soft ones, with the breaks
found on each and off them.
Tangents, where exported: their length, how far from perpendicular to the normal (MikkTSpace frames are; count above |t . n| 0.001),
and the handedness w.

    python3 plate01_normal_breaks.py [KIT_DIR] [OUT.json]
"""
import glob, json, os, re, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import plate01_kit_watertight as WT
import plate01_collision_check as C
import plate01_creases as CR

LIMIT_DEG, LIMIT_SHARE = 40.0, 0.02   # road step 5: at most 2% of a piece's interior edges with a normal break above 40 degrees

def unit(v): return v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-30)
def angle(a, b): return np.degrees(np.arccos(np.clip((unit(a) * unit(b)).sum(1), -1.0, 1.0)))
def pct(x, qs=(50, 90, 99)): return [round(float(np.percentile(x, q)), 2) for q in qs] if len(x) else None

def report(J, BIN, prim, M=None, creases=True, raw=None):
    """The measures of one primitive. M: its node's world matrix (4 x 4), applied to the positions and, as its inverse transpose,
    to the normals (None: as stored). creases=False leaves out the crease analysis (the dressing's props: their method is not
    crease-based). raw: a dict to receive the per-edge arrays (break, turn, on or next to a crease) for pooling."""
    P = WT._acc(J, BIN, prim['attributes']['POSITION']).astype(np.float64); N = WT._acc(J, BIN, prim['attributes']['NORMAL']).astype(np.float64)
    if M is not None: P = P @ M[:3, :3].T + M[:3, 3]; N = N @ np.linalg.inv(M[:3, :3])   # rows: n' = inv(M)^T n
    P = P.astype(np.float32)   # bit-identical positions stay bit-identical through the same transform
    F = WT._acc(J, BIN, prim['indices']).ravel().astype(np.int64).reshape(-1, 3)
    _, inv = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_inverse=True); inv = inv.ravel()
    # half-edges (triangle side a -> b) keyed by the joined positions of their ends
    hv = np.concatenate([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]); tri = np.tile(np.arange(len(F)), 3); hg = inv[hv]
    key = np.sort(hg, 1); order = np.lexsort((key[:, 1], key[:, 0])); ks = key[order]
    start = np.r_[0, np.flatnonzero((ks[1:] != ks[:-1]).any(1)) + 1]; size = np.diff(np.r_[start, len(ks)])
    two = start[size == 2]; i1, i2 = order[two], order[two + 1]           # the two half-edges of each interior edge
    a1, b1 = hv[i1, 0], hv[i1, 1]; same = inv[hv[i2, 0]] == inv[a1]        # match the other side's ends to this side's
    a2 = np.where(same, hv[i2, 0], hv[i2, 1]); b2 = np.where(same, hv[i2, 1], hv[i2, 0])
    brk = np.maximum(angle(N[a1], N[a2]), angle(N[b1], N[b2])); seam = (a1 != a2) | (b1 != b2)
    turn = np.maximum(angle(N[a1], N[b1]), angle(N[a2], N[b2]))
    X = P.astype(np.float64); fn = unit(np.cross(X[F[:, 1]] - X[F[:, 0]], X[F[:, 2]] - X[F[:, 0]]))
    dih = angle(fn[tri[i1]], fn[tri[i2]]); corner = angle(N[F].reshape(-1, 3), np.repeat(fn, 3, axis=0))
    r = {'triangles': int(len(F)), 'vertices': int(len(P)), 'positions': int(inv.max() + 1), 'interior_edges': int(len(two)),
         'edges_not_shared_by_exactly_two_triangles': int((size != 2).sum()),
         'seam_edges': int(seam.sum()), 'seam_edges_with_a_break_above_0.1_deg': int((seam & (brk > 0.1)).sum()),
         'normal_break_above_1_deg': int((brk > 1).sum()), 'normal_break_above_40_deg': int((brk > LIMIT_DEG).sum()),
         'normal_break_above_40_deg_share': round(float((brk > LIMIT_DEG).mean()), 5), 'normal_break_max_deg': round(float(brk.max()), 2),
         'normal_turn_along_an_edge_deg_p50_p90_p99': pct(turn), 'normal_turn_above_20_deg_share': round(float((turn > 20).mean()), 5),
         'dihedral_deg_p50_p90_p99': pct(dih), 'vertex_normal_vs_its_triangle_deg_p50_p90_p99': pct(corner),
         'corners_shaded_as_facing_away_share': round(float((corner > 90).mean()), 5)}
    near = np.zeros(len(two), bool)
    if creases:
        k = int(inv.max()) + 1; Xj = np.zeros((k, 3)); Xj[inv] = X; G = inv[F]; ce, crec, info = CR.find_creases(Xj, G, fn, with_lines=True)
        hm, _ = CR.pick_hard(Xj, G, fn, ce, crec['interior_edges'])   # the crease edges the builder's method shades hard, decided by the geometry alone
        ekey = ks[two][:, 0] * k + ks[two][:, 1]; isc = np.isin(ekey, ce[:, 0] * k + ce[:, 1]); onc = np.zeros(k, bool); onc[ce.ravel()] = True
        near = onc[ks[two][:, 0]] | onc[ks[two][:, 1]]; t1, t2 = tri[i1], tri[i2]
        far = lambda t, a, b: F[t][(inv[F[t]] != inv[a][:, None]) & (inv[F[t]] != inv[b][:, None])]
        across = angle(N[far(t1[isc], a1[isc], b1[isc])], N[far(t2[isc], a2[isc], b2[isc])]) if isc.any() else np.zeros(0)
        hard = np.isin(ekey[isc], ce[hm][:, 0] * k + ce[hm][:, 1])   # per crease edge (in isc order): one the method shades hard
        def cls(m):
            return {'edges': int(m.sum()), 'share_of_interior_edges': round(float(m.sum()) / max(len(two), 1), 5),
                    'dihedral_deg_p50_p90': pct(dih[isc][m], (50, 90)), 'edges_with_a_break_above_1_deg': int((brk[isc][m] > 1).sum()),
                    'normal_break_deg_p50_p90': pct(brk[isc][m], (50, 90)), 'normal_turn_across_deg_p50_p90': pct(across[m], (50, 90))}
        r['real_creases'] = dict(crec, **{'edges_with_an_end_on_a_crease': int(near.sum()),
            'normal_turn_off_the_creases_deg_p50_p90_p99': pct(turn[~near]), 'normal_turn_off_the_creases_above_20_deg_share': round(float((turn[~near] > 20).mean()), 5),
            'normal_turn_at_the_creases_deg_p50_p90_p99': pct(turn[near]), 'crease_dihedral_deg_p50_p90': pct(dih[isc], (50, 90)),
            'normal_turn_across_a_crease_deg_p50_p90': pct(across, (50, 90)),
            'breaks_above_1_deg_off_the_creases': int(((brk > 1) & ~isc).sum()),
            'hard_creases': cls(hard), 'soft_creases': cls(~hard)})
    ar = np.linalg.norm(np.cross(X[F[:, 1]] - X[F[:, 0]], X[F[:, 2]] - X[F[:, 0]]), axis=1) / 2; fa = (corner > 90).reshape(-1, 3).any(1)
    r['triangles_with_a_corner_facing_away'] = {'count': int(fa.sum()), 'share_of_the_surface_area': round(float(ar[fa].sum() / ar.sum()), 5),
                                                'median_area_vs_all_triangles_median': round(float(np.median(ar[fa]) / np.median(ar)), 3) if fa.any() else None}
    if 'TANGENT' in prim['attributes']:
        T = WT._acc(J, BIN, prim['attributes']['TANGENT']).astype(np.float64)
        if M is not None: T[:, :3] = T[:, :3] @ M[:3, :3].T   # tangents turn with the node (n' . t' = n . t)
        td = np.abs((unit(T[:, :3]) * unit(N)).sum(1))
        r['tangents'] = {'length_error_max': round(float(np.abs(np.linalg.norm(T[:, :3], axis=1) - 1).max()), 5),
                         'tangent_dot_normal_max': round(float(td.max()), 5), 'not_perpendicular_above_0.001': int((td > 1e-3).sum()),
                         'handedness_values': sorted({float(w) for w in np.round(T[:, 3], 3)})}
    else: r['tangents'] = None
    r['passes'] = r['normal_break_above_40_deg_share'] <= LIMIT_SHARE
    if raw is not None: raw.update(brk=brk, turn=turn, near=near, corner=corner)
    return r

def world_matrices(J):
    """Each node's world matrix (4 x 4): its translation, rotation (x, y, z, w) and scale, or its matrix, through its parents."""
    def local(nd):
        if 'matrix' in nd: return np.array(nd['matrix'], float).reshape(4, 4).T
        x, y, z, w = nd.get('rotation', [0, 0, 0, 1]); R = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        M = np.eye(4); M[:3, :3] = R * np.array(nd.get('scale', [1, 1, 1]), float); M[:3, 3] = nd.get('translation', [0, 0, 0]); return M
    out = {}
    def walk(ni, Mp):
        M = Mp @ local(J['nodes'][ni]); out[ni] = M
        for c in J['nodes'][ni].get('children', []): walk(c, M)
    for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni, np.eye(4))
    return out

def as_drawn(M):
    """The node transform to measure a mesh with: None (its own space) when the transform is a similarity (a rotation and one
    scale: every angle unchanged, and the crease finder's lengths in the units the builder shaded it in), else M itself."""
    L = M[:3, :3]; G = L.T @ L; return None if np.allclose(G, G[0, 0] * np.eye(3), rtol=1e-6, atol=1e-9) else M

def kind_of(name):
    """A dressing node's kind: 'C1 candle stub.003' -> 'candle stub', 'doll husk H1 (Tripo husk)' -> 'husk'."""
    if 'husk' in name.lower(): return 'husk'
    k = name.split(' ', 1)[1] if ' ' in name else name
    return re.sub(r'\.\d+$', '', k.split(' (')[0])

def dressing(J, BIN):
    """P01-DRESSING as one piece: every node that carries a mesh, each instance as drawn (its node transform applied when that
    changes angles, as_drawn); the two husks share one mesh, so 'each_mesh_once' also counts each mesh once. The husk is measured
    with the crease analysis (its method is the structural pieces'); the coded props and the roots without (their normals are one
    per position)."""
    Ms = world_matrices(J); per, raws, done, husk = [], [], set(), None
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd or ni not in Ms: continue
        name = nd.get('name', str(ni)); kd = kind_of(name)
        for pr in J['meshes'][nd['mesh']]['primitives']:
            rw = {}; r = report(J, BIN, pr, as_drawn(Ms[ni]), creases=(kd == 'husk'), raw=rw)
            per.append((name, kd, nd['mesh'], r)); raws.append(rw)
            if kd == 'husk' and husk is None: husk = dict(r, node=name, mesh=nd['mesh'])
    tot = lambda rows, f: int(sum(r[f] for *_, r in rows))
    once, seen = [], set()
    for row in per:
        if row[2] not in seen: seen.add(row[2]); once.append(row)
    brk = np.concatenate([w['brk'] for w in raws]); turn = np.concatenate([w['turn'] for w in raws]); near = np.concatenate([w['near'] for w in raws])
    corner = np.concatenate([w['corner'] for w in raws])
    by = {}
    for (name, kd, mi, r), w in zip(per, raws):
        b = by.setdefault(kd, {'instances': 0, 'interior_edges': 0, 'normal_break_above_40_deg': 0, 'normal_break_max_deg': 0.0, 'triangles': 0, '_turn': []})
        b['instances'] += 1; b['interior_edges'] += r['interior_edges']; b['normal_break_above_40_deg'] += r['normal_break_above_40_deg']; b['triangles'] += r['triangles']
        b['normal_break_max_deg'] = max(b['normal_break_max_deg'], r['normal_break_max_deg']); b['_turn'].append(w['turn'])
    for b in by.values():
        t_ = np.concatenate(b.pop('_turn')); b['normal_break_above_40_deg_share'] = round(b['normal_break_above_40_deg'] / max(b['interior_edges'], 1), 5)
        b['normal_turn_along_an_edge_deg_p50_p90_p99'] = pct(t_); b['normal_turn_above_20_deg_share'] = round(float((t_ > 20).mean()), 5)
    ie, nb = tot(per, 'interior_edges'), tot(per, 'normal_break_above_40_deg'); ie1, nb1 = tot(once, 'interior_edges'), tot(once, 'normal_break_above_40_deg')
    r = {'what': 'the whole dressing as one piece: every node with a mesh, its node transform applied to positions and normals', 'instances': len(per), 'meshes': len(once),
         'triangles': tot(per, 'triangles'), 'interior_edges': ie, 'normal_break_above_40_deg': nb, 'normal_break_above_40_deg_share': round(nb / max(ie, 1), 5),
         'normal_break_above_1_deg': int((brk > 1).sum()), 'normal_break_max_deg': round(float(brk.max()), 2) if len(brk) else 0.0,
         'each_mesh_once': {'interior_edges': ie1, 'normal_break_above_40_deg': nb1, 'normal_break_above_40_deg_share': round(nb1 / max(ie1, 1), 5)},
         'normal_turn_along_an_edge_deg_p50_p90_p99': pct(turn), 'normal_turn_above_20_deg_share': round(float((turn > 20).mean()), 5),
         'corners_shaded_as_facing_away_share': round(float((corner > 90).mean()), 5),
         'real_creases': {'note': 'crease analysis on the husk only (the props and roots carry one normal per position)',
                          'normal_turn_off_the_creases_deg_p50_p90_p99': pct(turn[~near]), 'normal_turn_off_the_creases_above_20_deg_share': round(float((turn[~near] > 20).mean()), 5)},
         'by_kind': dict(sorted(by.items())), 'husk': husk,
         'tangents': {'meshes': len(once), 'meshes_with_tangents': sum(1 for *_, x in once if x['tangents']), 'meshes_without': sorted(n for n, _, _, x in once if not x['tangents']),
                      'instances_with_tangents': sum(1 for *_, x in per if x['tangents']), 'not_perpendicular_above_0.001': sum(x['tangents']['not_perpendicular_above_0.001'] for *_, x in once if x['tangents'])}}
    r['passes'] = r['normal_break_above_40_deg_share'] <= LIMIT_SHARE and r['each_mesh_once']['normal_break_above_40_deg_share'] <= LIMIT_SHARE
    return r

def check(kit=WT.KIT):
    out = {'what': __doc__.split('\n    python3')[0].strip(), 'limit': f'at most {LIMIT_SHARE:.0%} of interior edges with a normal break above {LIMIT_DEG:g} degrees, per piece', 'pieces': {}}
    for p in sorted(glob.glob(os.path.join(kit, 'P01-*.glb'))):
        pid = os.path.basename(p)[:-4]; J, BIN = WT._glb(p)
        if pid == 'P01-DRESSING': out['pieces'][pid] = dressing(J, BIN); continue
        Ms = world_matrices(J); nodes = [ni for ni, nd in enumerate(J['nodes']) if 'mesh' in nd and ni in Ms]
        assert len(nodes) == 1, f'{pid}: one mesh node expected'
        out['pieces'][pid] = report(J, BIN, J['meshes'][J['nodes'][nodes[0]]['mesh']]['primitives'][0], as_drawn(Ms[nodes[0]]))
    out['all_pass'] = all(r['passes'] for r in out['pieces'].values())
    return out

if __name__ == '__main__':
    kit = sys.argv[1] if len(sys.argv) > 1 else WT.KIT; rep = check(kit)
    if len(sys.argv) > 2: json.dump(rep, open(sys.argv[2], 'w'), indent=1)
    for k, r in rep['pieces'].items():
        if k == 'P01-DRESSING':
            e1 = r['each_mesh_once']
            print(f"{k} (whole: {r['instances']} instances of {r['meshes']} meshes): breaks >40 {r['normal_break_above_40_deg']} of {r['interior_edges']} ({r['normal_break_above_40_deg_share']:.3%}); "
                  f"each mesh once {e1['normal_break_above_40_deg']} of {e1['interior_edges']} ({e1['normal_break_above_40_deg_share']:.3%}); turn p50/p90/p99 {r['normal_turn_along_an_edge_deg_p50_p90_p99']}")
            for kd, b in r['by_kind'].items(): print(f"    {kd}: {b['instances']} x, breaks >40 {b['normal_break_above_40_deg']} of {b['interior_edges']} (max {b['normal_break_max_deg']} deg), turn p50/p90/p99 {b['normal_turn_along_an_edge_deg_p50_p90_p99']}")
            continue
        print(f"{k}: breaks >40 {r['normal_break_above_40_deg']} ({r['normal_break_above_40_deg_share']:.3%}), >1 {r['normal_break_above_1_deg']}, seam edges {r['seam_edges']} "
              f"(broken {r['seam_edges_with_a_break_above_0.1_deg']}); turn p50/p90/p99 {r['normal_turn_along_an_edge_deg_p50_p90_p99']}, >20 {r['normal_turn_above_20_deg_share']:.2%}; "
              f"facing away {r['corners_shaded_as_facing_away_share']:.2%}; tangents {'yes' if r['tangents'] else 'no'}; creases {r['real_creases']['crease_edges']} edges, "
              f"turn off them {r['real_creases']['normal_turn_off_the_creases_deg_p50_p90_p99']}, across them {r['real_creases']['normal_turn_across_a_crease_deg_p50_p90']} (dihedral {r['real_creases']['crease_dihedral_deg_p50_p90']})")
    print('all pass:', rep['all_pass'])
