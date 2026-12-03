#!/usr/bin/env python3
"""Road step 5, "hard edges only on real creases": are there real creases, i.e. long lines of sharp edges, in the full-density pieces?
Per structural piece and the husk (vertices joined by bit-identical position): every interior edge whose two triangles meet at a
dihedral angle above A (60 and 90 degrees), joined into lines wherever two such edges share a vertex. A real crease (a block's
edge, a plate's rim, a ledge's lip) is one long line; the crumple of a generated surface is many short ones. Reported per piece:
sharp edges (count, share), lines, and line lengths (median, p99, the longest, in metres); and for every line longer than 0.5 m its
length over its extent (the diagonal of its bounding box): about 1 for a straight crease, more for a bent one, far more for a tangle.
    python3 crease_lines.py [KIT_DIR] [OUT.json]
"""
import glob, json, os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.abspath(os.path.join(HERE, *['..'] * 6, 'tools', 'breakdown')))
import plate01_kit_watertight as WT

def lines(P, F, A):
    _, inv = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_inverse=True); inv = inv.ravel(); G = inv[F]; X = np.zeros((inv.max() + 1, 3)); X[inv] = P
    fn = np.cross(X[G[:, 1]] - X[G[:, 0]], X[G[:, 2]] - X[G[:, 0]]); fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-30)
    he = np.concatenate([G[:, [0, 1]], G[:, [1, 2]], G[:, [2, 0]]]); tri = np.tile(np.arange(len(G)), 3); key = np.sort(he, 1)
    o = np.lexsort((key[:, 1], key[:, 0])); ks = key[o]; st = np.r_[0, np.flatnonzero((ks[1:] != ks[:-1]).any(1)) + 1]; sz = np.diff(np.r_[st, len(ks)])
    two = st[sz == 2]; e = ks[two]; t1, t2 = tri[o[two]], tri[o[two + 1]]
    dih = np.degrees(np.arccos(np.clip((fn[t1] * fn[t2]).sum(1), -1, 1))); out = {'interior_edges': int(len(e))}
    for a in A:
        s = e[dih > a]; L = np.linalg.norm(X[s[:, 0]] - X[s[:, 1]], axis=1)
        par = np.arange(len(X))   # union-find over the vertices of the sharp edges
        def find(i):
            r = i
            while par[r] != r: r = par[r]
            while par[i] != r: par[i], i = r, par[i]
            return r
        for u, v in s:
            ru, rv = find(u), find(v)
            if ru != rv: par[ru] = rv
        root = np.array([find(u) for u in s[:, 0]]) if len(s) else np.zeros(0, int); _, lab = np.unique(root, return_inverse=True)
        ln = np.bincount(lab, weights=L) if len(s) else np.zeros(0); ratio = []
        for c in np.flatnonzero(ln > 0.5):   # length over extent of each line longer than 0.5 m
            Q = X[np.unique(s[lab == c])]; ratio.append(ln[c] / max(float(np.linalg.norm(Q.max(0) - Q.min(0))), 1e-9))
        big = int(np.argmax(ln)) if len(ln) else None; rb = None
        if big is not None: Q = X[np.unique(s[lab == big])]; rb = round(float(ln[big] / max(float(np.linalg.norm(Q.max(0) - Q.min(0))), 1e-9)), 1)
        out[f'dihedral_above_{a}'] = {'edges': int(len(s)), 'share': round(len(s) / len(e), 4), 'lines': int(len(ln)),
            'line_length_m_p50_p99_max': [round(float(np.percentile(ln, 50)), 3), round(float(np.percentile(ln, 99)), 3), round(float(ln.max()), 2)] if len(ln) else None,
            'lines_longer_than_0.5_m': int((ln > 0.5).sum()),
            'their_length_over_extent_p10_p50_p90': [round(float(np.percentile(ratio, q)), 2) for q in (10, 50, 90)] if ratio else None,
            'of_them_nearly_straight_(length_over_extent_under_1.5)': int((np.array(ratio) < 1.5).sum()) if ratio else 0, 'longest_line_length_over_extent': rb}
    return out

kit = sys.argv[1] if len(sys.argv) > 1 else WT.KIT; res = {'what': __doc__.split('\n    python3')[0].strip(), 'pieces': {}}
for p in sorted(glob.glob(os.path.join(kit, 'P01-*.glb'))):
    pid = os.path.basename(p)[:-4]; J, BIN = WT._glb(p); prims = []
    def walk(ni):
        nd = J['nodes'][ni]
        if 'mesh' in nd and (pid != 'P01-DRESSING' or 'husk' in nd.get('name', '').lower()): prims.append(J['meshes'][nd['mesh']]['primitives'][0])
        for c in nd.get('children', []): walk(c)
    for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni)
    pr = prims[0]; P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float32); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
    k = 'husk' if pid == 'P01-DRESSING' else pid; res['pieces'][k] = lines(P, F, (60, 90)); print(k, res['pieces'][k])
if len(sys.argv) > 2: json.dump(res, open(sys.argv[2], 'w'), indent=1)
