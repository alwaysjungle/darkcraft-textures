#!/usr/bin/env python3
"""Plate 01 (road step 5): the real creases of a full-density piece, and shading normals smoothed without crossing them (pure numpy).

The generated surfaces are crumpled at the scale of their triangles (on the walls neighbouring faces meet at a median 8-16 degrees,
folding at random), and normals that follow every fold draw each triangle as a facet. Averaging normals with their neighbours
takes the crumple out, but it also blurs the real creases: the joints of the floor's flagstones, the lips of the wall strata, the
rims of the roof and of its oculus. A real crease is told from the crumple by its shape, not by its angle alone (the crumple has
sharp folds too, 4-14% of a wall's edges fold more than 60 degrees): it is a long, smooth line of sharp edges, where the crumple's
sharp folds are short or tangled.

find_creases: every interior edge whose two faces meet at more than A_MIN degrees is a candidate; the candidates are cut into
chains at every vertex where other than two of them meet; at such a junction two chains whose directions run on (within JOIN_DEV
degrees, measured over the chains' first PROBE metres) are joined into one line; a line is a real crease when it is at least L_MIN
long and, over every stretch of WIN metres along it, its length is at most ARC_OVER_CHORD times the straight distance between the
stretch's ends (for at least KEEP of those stretches): a straight or gently curving line, not a zigzag.

shade (with pick_hard, wedges and smooth): shading normals per triangle corner. Some crease edges, within HARD_SHARE of the piece's
interior edges (the road's limit on hard edges is 2%), are hard edges: the corners on either side get their own normals (a wedge
per side), so the shading of the side in shadow does not take light from the lit side. pick_hard spends that budget where one
shared normal shades worst: at the crease positions where the area of the triangles round them times their shading error drops
most when split (sharp creases on large triangles first). The other crease edges are soft: one normal per position. Every normal is the angle-weighted mean of its
wedge's faces, then averaged with its neighbours, but never across a crease: a wedge on a crease averages only along its crease
(a hard crease's wedges each along their own side, taking nothing from the one shared normal of a crease position left whole, such
as a hard line's ends, which is both sides' mean), and the other wedges only with wedges off the creases. So across a soft
crease the shading turns within the triangles that touch it (a bevel one triangle wide, about 5-20 cm here) instead of over the
2-3 rings the plain averaging spreads it across, across a hard crease it turns at the crease itself, and the surfaces on either
side are still smoothed. Away from the hard creases there is one normal per position, so no seam lines along UV seams.

    python3 plate01_creases.py KIT_DIR [OUT.json]     the creases of every structural piece and the husk, as counts and lengths,
                                                      and how many of their edges are shaded hard
"""
import glob, json, os, sys
from collections import defaultdict
import numpy as np

A_MIN, L_MIN, WIN, ARC_OVER_CHORD, KEEP, JOIN_DEV, PROBE = 40.0, 0.4, 0.25, 1.12, 0.9, 30.0, 0.1
HARD_SHARE = 0.019

def interior_edges(G):
    """Edges (position pairs, sorted) with exactly two triangles, and those two triangles."""
    he = np.concatenate([G[:, [0, 1]], G[:, [1, 2]], G[:, [2, 0]]]); tri = np.tile(np.arange(len(G)), 3); key = np.sort(he, 1)
    real = key[:, 0] != key[:, 1]; key, tri = key[real], tri[real]   # a triangle with two corners at one position has no such edge
    o = np.lexsort((key[:, 1], key[:, 0])); ks = key[o]; st = np.r_[0, np.flatnonzero((ks[1:] != ks[:-1]).any(1)) + 1]; sz = np.diff(np.r_[st, len(ks)])
    two = st[sz == 2]; return ks[two], tri[o[two]], tri[o[two + 1]]

def find_creases(X, G, fn, a_min=A_MIN, l_min=L_MIN, win=WIN, arc_over_chord=ARC_OVER_CHORD, keep=KEEP, join_dev=JOIN_DEV, probe=PROBE, with_lines=False):
    """X positions (k x 3, one row per position: G's indices index X), G triangles as position indices, fn unit face normals.
    Returns the crease edges (m x 2, sorted pairs) and a record: candidates, lines accepted, their total length."""
    assert len(X) == int(G.max()) + 1, 'X must hold one row per position that G indexes'
    e, t1, t2 = interior_edges(G); dih = np.degrees(np.arccos(np.clip((fn[t1] * fn[t2]).sum(1), -1, 1)))
    dih[~((np.abs(fn[t1]).sum(1) > 0) & (np.abs(fn[t2]).sum(1) > 0))] = 0.0   # a face with no area has no normal (fn 0): no crease there
    cand = e[dih > a_min]
    adj = defaultdict(list)
    for i, (u, v) in enumerate(cand.tolist()): adj[u].append((v, i)); adj[v].append((u, i))
    used = np.zeros(len(cand), bool); chains = []
    def walk(s, v, ei):
        path, eds = [s, v], [ei]; used[ei] = True
        while len(adj[v]) == 2:
            (a, ea), (b, eb) = adj[v]; nxt, en = (a, ea) if not used[ea] else (b, eb)
            if used[en]: break
            used[en] = True; path.append(nxt); eds.append(en); v = nxt
        return path, eds
    for s in list(adj):
        if len(adj[s]) != 2:
            for v, ei in adj[s]:
                if not used[ei]: chains.append(walk(s, v, ei))
    for i in range(len(cand)):   # closed loops, every vertex on two candidates
        if not used[i]: u, v = cand[i].tolist(); chains.append(walk(u, v, i))
    ends = defaultdict(list)
    for c, (path, _) in enumerate(chains):
        for w, v in ((0, path[0]), (1, path[-1])):
            if len(adj[v]) >= 3: ends[v].append((c, w))
    def direction(c, w):   # unit direction leaving the junction along chain c, over its first `probe` metres
        path = chains[c][0]; P = X[path if w == 0 else path[::-1]]; cum = np.cumsum(np.linalg.norm(np.diff(P, axis=0), axis=1))
        j = min(int(np.searchsorted(cum, probe)) + 1, len(P) - 1); d = P[j] - P[0]; return d / max(np.linalg.norm(d), 1e-12)
    link = {}
    for v, lst in ends.items():
        D = [direction(c, w) for c, w in lst]; pairs = []
        for i in range(len(lst)):
            for j in range(i + 1, len(lst)):
                if lst[i][0] == lst[j][0]: continue
                dev = np.degrees(np.arccos(np.clip(-(D[i] @ D[j]), -1, 1)))
                if dev < join_dev: pairs.append((dev, i, j))
        taken = set()
        for dev, i, j in sorted(pairs):   # the straightest run-ons first
            if i in taken or j in taken: continue
            taken |= {i, j}; link[lst[i]] = lst[j]; link[lst[j]] = lst[i]
    seen = np.zeros(len(chains), bool); lines = []
    def follow(c, w_in):
        vs, es = [], []
        while True:
            seen[c] = True; path, eds = chains[c]; p = path if w_in == 0 else path[::-1]; ed = eds if w_in == 0 else eds[::-1]
            vs.extend(p if not vs else p[1:]); es.extend(ed); nxt = link.get((c, 1 - w_in))
            if nxt is None or seen[nxt[0]]: break
            c, w_in = nxt
        return vs, es
    for c in range(len(chains)):
        for w in (0, 1):
            if not seen[c] and (c, w) not in link: lines.append(follow(c, w))
    for c in range(len(chains)):
        if not seen[c]: lines.append(follow(c, 0))
    keep_e = np.zeros(len(cand), bool); lengths = []; line_of = -np.ones(len(cand), np.int64); dih_c = dih[dih > a_min]; line_dih = []
    for vs, es in lines:
        P = X[vs]; seg = np.linalg.norm(np.diff(P, axis=0), axis=1); L = float(seg.sum())
        if L < l_min: continue
        cum = np.r_[0, np.cumsum(seg)]; j = np.searchsorted(cum, cum + win); ok = j < len(cum)
        if not ok.any(): good = L / max(float(np.linalg.norm(P[-1] - P[0])), 1e-9) <= arc_over_chord
        else:
            i_ = np.flatnonzero(ok); jj = j[ok]; arc = cum[jj] - cum[i_]; chord = np.linalg.norm(P[jj] - P[i_], axis=1)
            good = (arc / np.maximum(chord, 1e-9) <= arc_over_chord).mean() >= keep
        if good: keep_e[es] = True; line_of[es] = len(lengths); lengths.append(L); line_dih.append(float(np.median(dih_c[es])))
    ce = cand[keep_e]; info = {'line': line_of[keep_e], 'length_m': np.array(lengths), 'dihedral_p50': np.array(line_dih), 'dihedral': dih_c[keep_e]}
    rec_ = {'interior_edges': int(len(e)), 'candidate_edges_above_%g_deg' % a_min: int(len(cand)), 'crease_lines': len(lengths),
                'crease_edges': int(len(ce)), 'crease_edge_share': round(len(ce) / max(len(e), 1), 4), 'crease_length_m': round(float(np.sum(lengths)), 1),
                'crease_line_length_m_p50_max': [round(float(np.median(lengths)), 2), round(float(np.max(lengths)), 2)] if lengths else None}
    return (ce, rec_, info) if with_lines else (ce, rec_)

def smooth(n0, E, passes, crease_edges=None, keep=None):
    """`passes` rounds of averaging each unit normal (k x 3) with its edge neighbours' (E: m x 2 position pairs, each edge once).
    With crease_edges, positions on a crease average only along their crease, the others only with positions off the creases.
    With keep (k booleans), a marked normal takes nothing from an unmarked neighbour (the neighbour still takes from it)."""
    unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-30); k = len(n0); n = n0.copy(); W = E
    if crease_edges is not None and len(crease_edges):
        onc = np.zeros(k, bool); onc[crease_edges.ravel()] = True; W = np.concatenate([E[~onc[E[:, 0]] & ~onc[E[:, 1]]], crease_edges])
    D = np.concatenate([W, W[:, ::-1]])   # (taker, giver)
    if keep is not None: D = D[~(keep[D[:, 0]] & ~keep[D[:, 1]])]
    for _ in range(passes):
        s = n.copy()
        for c in range(3): s[:, c] += np.bincount(D[:, 0], weights=n[D[:, 1], c], minlength=k)
        n = unit(s)
    return n

def shading_error(X, G, fn, W, nw):
    """Per position: the shading error of its corners, the area of each triangle round it (m^2) times the angle (radians) between
    the normal the corner is shaded with and the triangle's own plane, with each wedge (W, nw as wedges() gives them) shaded by the
    angle-weighted mean of its faces' normals."""
    k = len(X); a_, b_, c_ = X[G[:, 0]], X[G[:, 1]], X[G[:, 2]]; A = np.linalg.norm(np.cross(b_ - a_, c_ - a_), axis=1) / 2
    ang = lambda u, v: np.arctan2(np.linalg.norm(np.cross(u, v), axis=1), (u * v).sum(1)); wts = (ang(b_ - a_, c_ - a_), ang(c_ - b_, a_ - b_), ang(a_ - c_, b_ - c_))
    acc = np.zeros((nw, 3))
    for j in range(3):
        for c in range(3): acc[:, c] += np.bincount(W[:, j], weights=fn[:, c] * wts[j], minlength=nw)
    n = acc / np.maximum(np.linalg.norm(acc, axis=1, keepdims=True), 1e-30); e = np.zeros(k)
    for j in range(3): e += np.bincount(G[:, j], weights=A * np.arccos(np.clip((n[W[:, j]] * fn).sum(1), -1, 1)), minlength=k)
    return e

def pick_hard(X, G, fn, ce, n_interior, share=HARD_SHARE):
    """Which crease edges to shade as hard edges, within `share` of the piece's interior edges. One shared normal at a sharp crease
    is a compromise between the two sides, and the triangles round the position take light from the wrong side (a bevel one
    triangle wide; on large triangles a bright or dark wedge). Splitting the position along its crease edges (a normal per side)
    removes that error. Per crease position, the error removed (shading_error with one wedge per position, less with every
    crease edge hard) is larger where the crease is sharper and its triangles larger; the positions are taken in that order, each
    with its crease edges (a position is split when two or more of its edges are hard), while the hard edges fit the budget.
    Returns a mask over the crease edges, and the share of the error removable by all creases that the pick removes."""
    k = len(X)
    if not len(ce): return np.zeros(0, bool), None
    Wh, nwh = wedges(G, ce); gain = shading_error(X, G, fn, G, k) - shading_error(X, G, fn, Wh, nwh)
    ends = np.r_[ce[:, 0], ce[:, 1]]; o = np.argsort(ends, kind='stable'); vs, es = ends[o], np.r_[np.arange(len(ce)), np.arange(len(ce))][o]
    st, en = np.searchsorted(vs, np.arange(k)), np.searchsorted(vs, np.arange(k), side='right')
    hard = np.zeros(len(ce), bool); used = 0; budget = int(share * n_interior)
    for v in np.argsort(-gain, kind='stable'):
        if en[v] - st[v] < 2 or gain[v] <= 0: continue
        e_ = es[st[v]:en[v]]; new = e_[~hard[e_]]
        if used + len(new) <= budget: hard[new] = True; used += len(new)
    split = np.zeros(k, bool); hv = np.r_[ce[hard, 0], ce[hard, 1]]; split[np.flatnonzero(np.bincount(hv, minlength=k) >= 2)] = True
    pos = gain > 0; return hard, round(float(gain[split & pos].sum() / max(gain[pos].sum(), 1e-30)), 3)

def wedges(G, hard):
    """The corners round a position that no hard edge separates share one normal (a wedge). G (m x 3) triangles as position
    indices, hard (h x 2) sorted position pairs. Returns the wedge of every corner (m x 3) and the number of wedges: a position
    with no hard edge is one wedge, numbered as the position; at a position on a hard edge the corners are joined across each
    edge through it that is not hard, and each group is a wedge numbered from k (the positions' count) up."""
    m = len(G); k = int(G.max()) + 1; W = G.copy()
    if not len(hard): return W, k
    onh = np.zeros(k, bool); onh[hard.ravel()] = True
    e, t1, t2 = interior_edges(G); key = e[:, 0] * k + e[:, 1]; ish = np.isin(key, hard[:, 0] * k + hard[:, 1])
    corner = lambda t, p: 3 * t + np.argmax(G[t] == p[:, None], axis=1)
    pairs = np.concatenate([np.stack([corner(t1[s_], e[s_, j]), corner(t2[s_], e[s_, j])], 1) for j in (0, 1) for s_ in [np.flatnonzero(~ish & onh[e[:, j]])]])
    lab = np.arange(3 * m)
    while True:   # each corner takes the smallest label in its group (min-label propagation with pointer jumping)
        l = np.minimum(lab[pairs[:, 0]], lab[pairs[:, 1]]); new = lab.copy(); np.minimum.at(new, pairs[:, 0], l); np.minimum.at(new, pairs[:, 1], l); new = new[new]
        if (new == lab).all(): break
        lab = new
    hc = np.flatnonzero(onh[G.ravel()]); _, grp = np.unique(lab[hc], return_inverse=True); Wf = W.ravel(); Wf[hc] = k + grp.ravel()
    return Wf.reshape(m, 3), k + int(grp.max()) + 1

def shade(X, G, fn, passes, creases=True, hard_share=HARD_SHARE):
    """Shading normals per corner (m x 3 x 3) for a piece: X positions (one row per position), G triangles as position indices,
    fn unit face normals (0 for a face with no area). Each wedge's normal is the mean of its faces weighted by their corner angles,
    then averaged `passes` times with its neighbours (the wedges its triangles link it to), but never across a real crease: a wedge
    on a crease averages only along its crease (a hard crease's side wedges never taking from a crease position's single, shared
    normal), and the others only with wedges off the creases. The crease edges pick_hard
    chooses, within hard_share of the interior edges, are hard: each side has its own wedges, so neither side's shading spills
    across. The other crease edges are soft: one normal per position, so the shading turns across them within the triangles
    touching them. Returns the wedges' normals (n[W] gives each corner's), the wedge of every
    corner (W, m x 3), a record, and the wedges' normals before the averaging."""
    m, k = len(G), len(X); unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-30)
    if creases: ce, rec, info = find_creases(X, G, fn, with_lines=True); hm, got = pick_hard(X, G, fn, ce, rec['interior_edges'], hard_share)
    else: ce, rec, hm = np.zeros((0, 2), np.int64), None, np.zeros(0, bool)
    hard, soft = ce[hm], ce[~hm]; W, nw = wedges(G, hard)
    A, B, C = X[G[:, 0]], X[G[:, 1]], X[G[:, 2]]; ang = lambda u, v: np.arctan2(np.linalg.norm(np.cross(u, v), axis=1), (u * v).sum(1))
    acc = np.zeros((nw, 3))
    for j, a in enumerate((ang(B - A, C - A), ang(C - B, A - B), ang(A - C, B - C))):
        for c in range(3): acc[:, c] += np.bincount(W[:, j], weights=fn[:, c] * a, minlength=nw)
    n0 = unit(acc)
    sides = [(0, 1), (1, 2), (2, 0)]; Ew = np.concatenate([W[:, [i, j]] for i, j in sides]); Ep = np.sort(np.concatenate([G[:, [i, j]] for i, j in sides]), 1)
    ok = Ew[:, 0] != Ew[:, 1]; Ew, Ep = np.sort(Ew[ok], 1), Ep[ok]
    wpos = np.arange(nw); wpos[W.ravel()] = G.ravel(); split = np.bincount(wpos[np.unique(W.ravel())], minlength=k) > 1   # positions a hard crease splits
    if len(ce):   # a wedge on a crease averages only along its crease (a hard crease's wedges each along their own side); the others only off the creases
        onc = np.zeros(k, bool); onc[ce.ravel()] = True; cw = onc[wpos]
        along = np.isin(Ep[:, 0] * k + Ep[:, 1], ce[:, 0] * k + ce[:, 1])
        Ew = Ew[(~cw[Ew[:, 0]] & ~cw[Ew[:, 1]]) | along]
    # a side's wedge takes nothing from the one normal of a crease position left whole (a hard line's ends, soft creases): that normal
    # is both sides' mean, and averaging it in would turn the side in shadow toward the lit side again
    Ew = np.unique(Ew, axis=0); n = smooth(n0, Ew, passes, keep=split[wpos])
    bad = np.linalg.norm(acc, axis=1) < 1e-20; n[bad] = (0.0, 0.0, 1.0)
    if rec is not None:
        split = int(split.sum())
        rec = dict(rec, hard_share_limit=hard_share, hard_edges=int(hm.sum()), hard_edge_share=round(float(hm.sum()) / max(rec['interior_edges'], 1), 4),
                   hard_dihedral_deg_p10_p50=[round(float(np.percentile(info['dihedral'][hm], q)), 1) for q in (10, 50)] if hm.any() else None,
                   soft_edges=int((~hm).sum()), soft_dihedral_deg_p50_p90=[round(float(np.percentile(info['dihedral'][~hm], q)), 1) for q in (50, 90)] if (~hm).any() else None,
                   positions_split=split, crease_shading_error_removed_share=got)
    return n, W, rec, n0

if __name__ == '__main__':
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import plate01_kit_watertight as WT
    kit = sys.argv[1]; res = {'what': __doc__.split('\n\n')[0], 'parameters': {'A_MIN': A_MIN, 'L_MIN': L_MIN, 'WIN': WIN, 'ARC_OVER_CHORD': ARC_OVER_CHORD, 'KEEP': KEEP, 'JOIN_DEV': JOIN_DEV, 'PROBE': PROBE, 'HARD_SHARE': HARD_SHARE}, 'pieces': {}}
    for p in sorted(glob.glob(os.path.join(kit, 'P01-*.glb'))):
        pid = os.path.basename(p)[:-4]; J, BIN = WT._glb(p); prims = []
        def walk(ni):
            nd = J['nodes'][ni]
            if 'mesh' in nd and (pid != 'P01-DRESSING' or 'husk' in nd.get('name', '').lower()): prims.append(J['meshes'][nd['mesh']]['primitives'][0])
            for c in nd.get('children', []): walk(c)
        for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni)
        pr = prims[0]; P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float32); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
        _, first, gid = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_index=True, return_inverse=True); G = gid.ravel()[F]; X = P[first].astype(np.float64)
        fn = np.cross(X[G[:, 1]] - X[G[:, 0]], X[G[:, 2]] - X[G[:, 0]]); fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-30)
        ce, rec = find_creases(X, G, fn); hm, got = pick_hard(X, G, fn, ce, rec['interior_edges'])
        rec.update(hard_edges=int(hm.sum()), hard_edge_share=round(float(hm.sum()) / max(rec['interior_edges'], 1), 4), crease_shading_error_removed_share=got)
        k = 'husk' if pid == 'P01-DRESSING' else pid; res['pieces'][k] = rec; print(k, rec)
    if len(sys.argv) > 2: json.dump(res, open(sys.argv[2], 'w'), indent=1)
