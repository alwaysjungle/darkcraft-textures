#!/usr/bin/env python3
"""Plate 01 kit collision: the mesh work behind plate01_collision.py, in plain numpy, scipy and MeshLab (no Blender).

  seal(V, F)        closed, coherently oriented, facing out: no edge shared by three or more triangles, the faces turned to agree across
                    every edge, twisted folds taken out, every open loop capped, each closed part facing out
  decimate(...)     a render mesh to a collision mesh: texture-seam splits welded, MeshLab quadric edge collapse weighted to the walking
                    surfaces and wall feet, cleaned, sealed
  box, upright_box, frame_slab, hull, skin          the dressing's shapes
  fresh(op, V, F, **kw)   runs decimate or skin in a new Python process. MeshLab's quadric collapse keeps state between calls in one
                    process (a collapse with quality weights changes how later collapses behave, even unweighted ones), so every
                    collapse starts clean and its result does not depend on what ran before it.

    python3 plate01_collision_shapes.py OP IN.npz OUT.npz      (the worker that fresh() starts)
"""
import json, math, os, sys
from collections import defaultdict, deque
import numpy as np

W_FEET, W_WALK = float(os.environ.get('COL_FEET', '4')), float(os.environ.get('COL_WALK', '60')); WELD_M = float(os.environ.get('COL_WELD', '0.015')); HOLE_EDGES = int(os.environ.get('COL_HOLES', '30'))
SEAL = os.environ.get('COL_SEAL', '1') == '1'; MODE = os.environ.get('COL_MODE', 'auto'); CLEAN = os.environ.get('COL_CLEAN', '1') == '1'
WALK_SHARE = float(os.environ.get('COL_WALK_SHARE', '0.45')); FLOOR_TOP = 0.03   # the one floor's top (kit.json)

# ---------------------------------------------------------------- sealing (numpy): closed, coherently oriented, facing out
def _half_edges(F): return np.stack([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]], 1).reshape(-1, 2)   # face f owns rows 3f, 3f+1, 3f+2
def _tri_area(V, F): return 0.5 * np.linalg.norm(np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]), axis=1)
def _edge_index(F):
    he = _half_edges(F); _, inv, cnt = np.unique(np.sort(he, 1), axis=0, return_inverse=True, return_counts=True); return he, inv.ravel(), cnt

def manifold_edges(V, F):
    """Drop the smallest triangles on any edge shared by three or more, until no edge is."""
    for _ in range(10):
        he, inv, cnt = _edge_index(F); bad = np.nonzero(cnt > 2)[0]
        if not len(bad): break
        A = _tri_area(V, F); drop = set()
        for k in bad: drop.update(sorted(set((np.nonzero(inv == k)[0] // 3).tolist()) - drop, key=lambda f: -A[f])[2:])
        F = np.delete(F, sorted(drop), 0)
    return F

def orient(F):
    """Flip faces so that every edge two faces share is used in opposite directions, breadth-first over each connected part.
    Returns the faces, each face's part, and the faces of any twist that cannot be oriented (a fold left by the collapse)."""
    F = F.copy(); he, inv, cnt = _edge_index(F); pair = defaultdict(list)
    for r in np.nonzero(cnt[inv] == 2)[0]: pair[inv[r]].append(r)
    nb = defaultdict(list)
    for r1, r2 in pair.values(): nb[r1 // 3].append((r2 // 3, r1, r2)); nb[r2 // 3].append((r1 // 3, r2, r1))
    flip = np.zeros(len(F), bool); seen = np.zeros(len(F), bool); part = np.full(len(F), -1); bad = set(); c = 0
    for s0 in range(len(F)):
        if seen[s0]: continue
        seen[s0] = True; part[s0] = c; q = deque([s0])
        while q:
            f = q.popleft()
            for g, rf, rg in nb[f]:
                e = tuple(he[rf][::-1]) if flip[f] else tuple(he[rf])
                if not seen[g]: seen[g] = True; part[g] = c; flip[g] = tuple(he[rg]) == e; q.append(g)
                elif (tuple(he[rg][::-1]) if flip[g] else tuple(he[rg])) == e: bad.update((f, g))
        c += 1
    F[flip] = F[flip][:, ::-1]; return F, part, bad

def open_loops(F):
    """The open loops, each in the direction its cap must run (against the open edges' own faces)."""
    he, inv, cnt = _edge_index(F); out_e = defaultdict(list); bnd = [tuple(he[r][::-1]) for r in np.nonzero(cnt[inv] == 1)[0]]
    for a, b in bnd: out_e[a].append(b)
    used, res = set(), []
    for a, b in bnd:
        if (a, b) in used: continue
        L, cur = [a], (a, b)
        while True:
            used.add(cur); v = cur[1]
            if v == L[0]: break
            L.append(v); nxt = [w for w in out_e[v] if (v, w) not in used]
            if not nxt: L = None; break
            cur = (v, nxt[0])
        if L and len(L) >= 3: res.append(L)
    return res

def cap_loops(V, F, max_edges=400):
    """Cap each open loop: one triangle for three edges, else a fan from the loop's centroid (one new vertex)."""
    Vn, newF, n = [V], [], len(V)
    for L in open_loops(F):
        if len(L) > max_edges: continue
        if len(L) == 3: newF.append(L); continue
        Vn.append(V[L].mean(0)[None]); newF += [[L[i], L[(i + 1) % len(L)], n] for i in range(len(L))]; n += 1
    return np.vstack(Vn), (np.vstack([F, np.array(newF, np.int64)]) if newF else F)

def mesh_stats(V, F):
    he, inv, cnt = _edge_index(F); _, hc = np.unique(he, axis=0, return_counts=True); _, tc = np.unique(np.sort(F, 1), axis=0, return_counts=True)
    return {'triangles': int(len(F)), 'open_edges': int((cnt == 1).sum()), 'non_manifold_edges': int((cnt > 2).sum()),
            'edges_used_twice_in_one_direction': int((hc > 1).sum()), 'triangles_sharing_their_three_corners': int((tc > 1).sum()),
            'triangles_under_1_mm2': int((_tri_area(V, F) < 1e-6).sum())}

def seal(V, F, rounds=6):
    """Closed, coherently oriented, facing out: (V, F, info)."""
    V, F = np.asarray(V, np.float64), np.asarray(F, np.int64); info = {'before': mesh_stats(V, F)}; removed = dropped = 0
    def small_parts(F, part):   # a closed solid needs four triangles at least: a stray triangle or two would only be capped by its own reverse
        return np.bincount(part)[part] < 4
    for r in range(rounds):
        F = manifold_edges(V, F); F, part, bad = orient(F)
        if bad: F = np.delete(F, sorted(bad), 0); removed += len(bad); F, part, bad = orient(F)
        sm = small_parts(F, part)
        if sm.any(): F = F[~sm]; dropped += int(sm.sum()); F, part, bad = orient(F)
        V, F = cap_loops(V, F); F = manifold_edges(V, F); F, part, bad = orient(F)
        sm = small_parts(F, part)
        if sm.any(): F = F[~sm]; dropped += int(sm.sum()); F, part, bad = orient(F)
        st = mesh_stats(V, F)
        if not bad and st['open_edges'] == 0 and st['non_manifold_edges'] == 0 and st['edges_used_twice_in_one_direction'] == 0 and st['triangles_sharing_their_three_corners'] == 0: break
    vol = np.einsum('ij,ij->i', V[F[:, 0]], np.cross(V[F[:, 1]], V[F[:, 2]]))
    inward = [c for c in np.unique(part) if vol[part == c].sum() < 0]
    for c in inward: F[part == c] = F[part == c][:, ::-1]
    keep = np.unique(F); remap = -np.ones(len(V), np.int64); remap[keep] = np.arange(len(keep)); V, F = V[keep], remap[F]
    info.update(after=mesh_stats(V, F), parts=int(part.max() + 1) if len(part) else 0, parts_turned_outward=len(inward), twisted_triangles_removed=removed, stray_triangles_dropped=dropped)
    return V, F, info

def decimate(V, F, target, floor_piece=False, mode=None):
    mode = mode or MODE
    """MeshLab quadric edge collapse, after welding the texture-seam splits and closing pinholes, with quadric weights that send the
    triangles to the walking surfaces (up to 53 degrees, from the one floor to 2 m) and the wall feet below 2.2 m."""
    import pymeshlab
    ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=V.astype(np.float64), face_matrix=F.astype(np.int32)))
    ms.meshing_merge_close_vertices(threshold=pymeshlab.PureValue(WELD_M))   # weld the texture-seam splits (the kit meshes come apart at every UV seam)
    ms.meshing_remove_duplicate_faces(); ms.meshing_remove_unreferenced_vertices()
    if HOLE_EDGES:
        try: ms.meshing_repair_non_manifold_edges(); ms.meshing_close_holes(maxholesize=HOLE_EDGES, newfaceselected=False)   # pinholes would let a player's feet or a ray through
        except Exception as e: print('[collision] hole closing skipped:', e)
    m = ms.current_mesh(); V1, F1 = m.vertex_matrix(), m.face_matrix()
    nrm = np.cross(V1[F1[:, 1]] - V1[F1[:, 0]], V1[F1[:, 2]] - V1[F1[:, 0]]); nz = nrm[:, 2] / np.maximum(np.linalg.norm(nrm, axis=1), 1e-12); cz = V1[F1].mean(1)[:, 2]
    q = np.ones(len(V1))
    q[F1[(cz >= -0.05) & (cz < 2.2) & (np.abs(nz) <= 0.6)].ravel()] = W_FEET   # wall feet and overhangs in the walking zone
    q[F1[(nz > 0.6) & (cz >= -0.05) & (cz < 2.0)].ravel()] = W_WALK           # up-facing surfaces players can walk on: the triangles go there
    walk = (nz > 0.6) & (cz >= (-0.05 if floor_piece else FLOOR_TOP + 0.005)) & (cz < 2.0)
    kw = dict(qualitythr=0.3, preservenormal=True, preservetopology=False, optimalplacement=True, planarquadric=True, autoclean=True)
    if mode == 'split':     # walking surfaces and the rest simplified as two meshes, boundaries kept, then joined
        out_v, out_f = [], []
        for sel, share in ((walk, WALK_SHARE), (~walk, 1 - WALK_SHARE)):
            if not sel.any(): continue
            ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=V1, face_matrix=F1[sel])); ms.meshing_remove_unreferenced_vertices()
            if ms.current_mesh().face_number() > target * share:
                ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target * share), preserveboundary=True, boundaryweight=2.0, qualityweight=False, **kw)
            m = ms.current_mesh(); out_f.append(m.face_matrix() + sum(len(v) for v in out_v)); out_v.append(m.vertex_matrix())
        return np.vstack(out_v), np.vstack(out_f)
    ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=V1, face_matrix=F1, v_scalar_array=q, f_scalar_array=walk.astype(float)))
    if mode == 'rest_first' and (~walk).sum() > target:   # the rest first, on its own (selected faces only), then the whole piece
        ms.compute_selection_by_condition_per_face(condselect='fq < 0.5')
        ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target), preserveboundary=False, qualityweight=False, selected=True, **kw)
        ms.set_selection_none()
    ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target), preserveboundary=False, qualityweight=bool(q.max() > q.min()), **kw)   # MeshLab rescales weights to their range: uniform weights must not be used
    if CLEAN:   # no null or collapsed triangles, no edges shared by three or more triangles (fins), and the small holes that leaves closed
        ms.meshing_remove_null_faces(); ms.meshing_remove_duplicate_faces(); ms.meshing_remove_unreferenced_vertices()
        try: ms.meshing_repair_non_manifold_edges(); ms.meshing_close_holes(maxholesize=HOLE_EDGES or 30, newfaceselected=False); ms.meshing_remove_unreferenced_vertices()
        except Exception as e: print('[collision] clean-up skipped:', e)
    m = ms.current_mesh(); V3, F3 = m.vertex_matrix(), m.face_matrix()
    a3 = 0.5 * np.linalg.norm(np.cross(V3[F3[:, 1]] - V3[F3[:, 0]], V3[F3[:, 2]] - V3[F3[:, 0]]), axis=1)
    keep = (a3 > 1e-10) & (F3[:, 0] != F3[:, 1]) & (F3[:, 1] != F3[:, 2]) & (F3[:, 2] != F3[:, 0]); V3, F3 = V3, F3[keep]
    if SEAL: V3, F3, _ = seal(V3, F3)   # closed, coherently oriented, facing out (the holes the clean-up could not close are capped here)
    return V3, F3

# ---------------------------------------------------------------- the dressing's shapes
def box(c, ax):
    """A box from its centre and three half-axis vectors: 8 corners, 12 triangles facing out."""
    sg = np.array([[i, j, k] for i in (-1, 1) for j in (-1, 1) for k in (-1, 1)], float); V = np.asarray(c, float) + sg @ np.array(ax, float)
    F = np.array([[0, 1, 3], [0, 3, 2], [4, 6, 7], [4, 7, 5], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]])
    if np.linalg.det(np.array(ax, float)) < 0: F = F[:, ::-1]
    return V, F

def upright_box(P, pad=0.003):
    """The smallest upright box round the points (its turn found to the degree), padded by 3 mm."""
    m0 = P[:, :2].mean(0); xy = P[:, :2] - m0; best = None
    for deg in range(90):
        t = math.radians(deg); e = np.array([math.cos(t), math.sin(t)]); n = np.array([-e[1], e[0]]); a_, b_ = xy @ e, xy @ n
        if best is None or np.ptp(a_) * np.ptp(b_) < best[0]: best = (np.ptp(a_) * np.ptp(b_), e, n, a_.min(), a_.max(), b_.min(), b_.max())
    _, e, n, a0, a1, b0, b1 = best; m = m0 + e * (a0 + a1) / 2 + n * (b0 + b1) / 2; z0, z1 = P[:, 2].min(), P[:, 2].max()
    return box([m[0], m[1], (z0 + z1) / 2], [[e[0] * ((a1 - a0) / 2 + pad), e[1] * ((a1 - a0) / 2 + pad), 0], [n[0] * ((b1 - b0) / 2 + pad), n[1] * ((b1 - b0) / 2 + pad), 0], [0, 0, (z1 - z0) / 2 + pad]])

def frame_slab(P, floor):
    """The wire frame's blocking volume: a box in the strands' own (vertical) plane, from the floor to the top strand, as long and as thick
    as the strands and their pegs."""
    c = P.mean(0); X = P - c; n = np.linalg.svd(X, full_matrices=False)[2][2]; n = np.array([n[0], n[1], 0.0]); n /= np.linalg.norm(n)
    u = np.cross([0.0, 0.0, 1.0], n); s_, w_ = X @ u, X @ n; z1 = P[:, 2].max() + 0.01
    cc = c + u * (s_.min() + s_.max()) / 2 + n * (w_.min() + w_.max()) / 2; cc[2] = (floor + z1) / 2
    return box(cc, [u * (np.ptp(s_) / 2 + 0.01), n * (np.ptp(w_) / 2 + 0.005), [0, 0, (z1 - floor) / 2]])

def hull(P, target=32):
    """A convex hull round the points with at most `target` triangles: the hull of the hull's own corners thinned by farthest-point
    picking to target / 2 + 2 of them (a hull of k corners has at most 2k - 4 triangles), sealed and facing out."""
    from scipy.spatial import ConvexHull
    P = np.asarray(P, np.float64); H = P[ConvexHull(P).vertices]; k = target // 2 + 2
    if len(H) > k:
        pick = [int(np.argmax(np.linalg.norm(H - H.mean(0), axis=1)))]; d = np.linalg.norm(H - H[pick[0]], axis=1)
        while len(pick) < k: pick.append(int(np.argmax(d))); d = np.minimum(d, np.linalg.norm(H - H[pick[-1]], axis=1))
        H = H[pick]
    ch = ConvexHull(H); return seal(H, ch.simplices)[:2]

def skin(V, F, target, cell=0.03, offset=0.04):
    """A closed skin `offset` outside the surface (MeshLab's uniform resampling of the distance field), simplified to `target`, sealed."""
    import pymeshlab
    ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=np.asarray(V, np.float64), face_matrix=np.asarray(F, np.int32)))
    ms.generate_resampled_uniform_mesh(cellsize=pymeshlab.PureValue(cell), offset=pymeshlab.PureValue(offset), mergeclosevert=True, discretize=False, multisample=True, absdist=True)
    ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target), preserveboundary=True, qualitythr=0.3, preservenormal=True, preservetopology=True, optimalplacement=True, planarquadric=True, autoclean=True)
    m = ms.current_mesh(); return seal(m.vertex_matrix(), m.face_matrix())[:2]

def joined(parts):
    Vs, Fs, b = [], [], 0
    for V, F in parts: Vs.append(V); Fs.append(np.asarray(F, np.int64) + b); b += len(V)
    return (np.vstack(Vs), np.vstack(Fs)) if Vs else (np.zeros((0, 3)), np.zeros((0, 3), np.int64))

# ---------------------------------------------------------------- one MeshLab job per process
def fresh(op, V, F, **kw):
    """Run decimate or skin in a new Python process and return its (V, F)."""
    import subprocess, tempfile
    with tempfile.TemporaryDirectory() as td:
        a, b = os.path.join(td, 'in.npz'), os.path.join(td, 'out.npz')
        np.savez(a, V=np.asarray(V, np.float64), F=np.asarray(F, np.int64), kw=np.array(json.dumps(kw)))
        r = subprocess.run([sys.executable, os.path.abspath(__file__), op, a, b], capture_output=True, text=True)
        if r.returncode: raise RuntimeError(f'{op} failed:\n{r.stdout[-1500:]}\n{r.stderr[-3000:]}')
        if r.stdout.strip(): print(r.stdout.strip(), flush=True)
        z = np.load(b); return z['V'], z['F']

if __name__ == '__main__':
    op, src, dst = sys.argv[1:4]; z = np.load(src); kw = json.loads(str(z['kw']))
    Vo, Fo = {'decimate': decimate, 'skin': skin}[op](z['V'], z['F'], **kw); np.savez(dst, V=np.asarray(Vo, np.float64), F=np.asarray(Fo, np.int64))
