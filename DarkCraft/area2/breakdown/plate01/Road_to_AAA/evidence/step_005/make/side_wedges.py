#!/usr/bin/env python3
"""Road step 5: the fix after the eighth export. Export 8 had the same hard edges as the kit now, but a hard crease's side normals
(the wedges of a position the hard edges split) were averaged along the crease with whatever wedge the crease edge led to, also
the one shared normal of a crease position left whole (a hard line's ends): that normal is both sides' mean, so the side in shadow
was turned toward the lit side again (C18: the bright wedge under the boulder). Now a side wedge takes nothing from such a normal.
Both rules are run here on the kit's own geometry (plate01_creases.shade; export 8's rule by calling its smooth without `keep`),
per structural piece and the husk:
  side_wedges                          wedges of split positions (hard crease sides)
  side_wedges_turned_over_20_deg       of them, turned more than 20 degrees away from their own faces' angle-weighted mean by the averaging
  big_triangle_corners_over_45_deg     corners of triangles over 100 cm2 whose normal is more than 45 degrees from their own triangle's
                                       plane, at side wedges (where the bright or dark wedge shows), and at all wedges; of those, how
                                       many are off the creases, and how many were already that far with each wedge's own faces'
                                       angle-weighted mean (before the averaging)
  corners_changed                      corners whose normal differs by more than 0.01 degrees between the rules; off_the_creases: of
                                       them, corners at positions on no crease (expected 0: the rule touches crease wedges only)
and the wedge under C18's boulder (P01-W, the position at plan x 3.04, y 8.54, z 1.67: the dark side of the 82-degree hard crease there).
    python3 side_wedges.py [KIT_DIR] [OUT.json]
"""
import json, os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); E = os.path.dirname(HERE)
sys.path.insert(0, os.path.abspath(os.path.join(HERE, *['..'] * 6, 'tools', 'breakdown')))
import plate01_creases as CR, plate01_kit_watertight as WT, plate01_glb_tangents as GT
kit = sys.argv[1] if len(sys.argv) > 1 else WT.KIT; out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(E, 'side_wedges.json')
SMOOTH = CR.smooth
def run(X, G, fn, rule):
    CR.smooth = SMOOTH if rule == 'now' else (lambda n0, E_, passes, crease_edges=None, keep=None: SMOOTH(n0, E_, passes, crease_edges))
    try: return CR.shade(X, G, fn, 2, True)
    finally: CR.smooth = SMOOTH
def mesh(path):
    b = bytearray(open(path, 'rb').read()); n_ = int.from_bytes(b[12:16], 'little'); J = json.loads(bytes(b[20:20 + n_])); bin0 = 20 + n_ + (-n_) % 4 + 8; arr = np.frombuffer(b, np.uint8)
    husk = os.path.basename(path) == 'P01-DRESSING.glb'; prims = []
    def walk(ni):
        nd = J['nodes'][ni]
        if 'mesh' in nd and (not husk or 'husk' in nd.get('name', '').lower()): prims.append(J['meshes'][nd['mesh']]['primitives'][0])
        for c in nd.get('children', []): walk(c)
    for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni)
    at = prims[0]['attributes']; P = GT._read(J, arr, bin0, at['POSITION']).astype(np.float32); F = GT._read(J, arr, bin0, prims[0]['indices']).reshape(-1, 3).astype(np.int64)
    _, first, gid = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_index=True, return_inverse=True); G = gid.ravel()[F]; X = P[first].astype(np.float64)
    fn = np.cross(X[G[:, 1]] - X[G[:, 0]], X[G[:, 2]] - X[G[:, 0]]); fl = np.linalg.norm(fn, axis=1); fn = np.where(fl[:, None] > 1e-20, fn / np.maximum(fl, 1e-30)[:, None], 0.0)
    return X, G, fn, fl / 2
deg = lambda u, v: np.degrees(np.arccos(np.clip((u * v).sum(-1), -1, 1)))
rep = {'what': __doc__.split('\n    python3')[0].strip(), 'kit': os.path.relpath(kit), 'pieces': {}}
for f in sorted(x for x in os.listdir(kit) if x.startswith('P01-') and x.endswith('.glb')):
    key = 'husk' if f == 'P01-DRESSING.glb' else f[:-4]; X, G, fn, A = mesh(os.path.join(kit, f)); k = len(X); r = {}
    ce, _ = CR.find_creases(X, G, fn); onc = np.zeros(k, bool); onc[ce.ravel()] = True
    res = {rule: run(X, G, fn, rule) for rule in ('export_8', 'now')}
    for rule, (n, W, rec, n0) in res.items():
        used = np.unique(W.ravel()); wpos = np.arange(len(n)); wpos[W.ravel()] = G.ravel(); per = np.bincount(wpos[used], minlength=k); side = np.zeros(len(n), bool); side[used] = per[wpos[used]] > 1
        turned = side & (deg(n, n0) > 20); dc = deg(n[W], fn[:, None, :]); big = (A > 0.01)[:, None] & (dc > 45); d0 = deg(n0[W], fn[:, None, :])
        r[rule] = {'side_wedges': int(side.sum()), 'side_wedges_turned_over_20_deg': int(turned.sum()),
                   'big_triangle_corners_over_45_deg_at_side_wedges': int((big & side[W]).sum()), 'big_triangle_corners_over_45_deg': int(big.sum()),
                   'of_those_off_the_creases': int((big & ~onc[G]).sum()), 'of_those_already_over_45_deg_before_the_averaging': int((big & (d0 > 45)).sum())}
    (n8, W8, _, _), (n1, W1, _, _) = res['export_8'], res['now']; ch = deg(n8[W8], n1[W1]) > 0.01
    r['corners_changed'] = int(ch.sum()); r['corners_changed_off_the_creases'] = int((ch & ~onc[G]).sum()); r['corners'] = int(G.size)
    rep['pieces'][key] = r; print(key, r, flush=True)
    if key == 'P01-W':   # C18: the dark side of the hard crease under the boulder
        X0 = np.array([-1.193, 3.95, 3.301]); p = int(np.argmin(np.linalg.norm(X - X0, axis=1))); ts = np.flatnonzero((G == p).any(1)); big2 = ts[np.argsort(-A[ts])[:2]]
        c18 = {'position_in_the_glb_frame_m': np.round(X[p], 3).tolist(), 'its_two_largest_triangles_cm2': [round(float(A[t] * 1e4), 1) for t in big2]}
        for rule, (n, W, rec, n0) in res.items():
            w = W[big2, np.argmax(G[big2] == p, axis=1)]; assert w[0] == w[1]
            c18[rule] = {'angle_to_those_triangles_deg': [round(float(deg(n[w[0]], fn[t])), 1) for t in big2], 'turned_by_the_averaging_deg': round(float(deg(n[w[0]], n0[w[0]])), 1)}
        rep['c18_wedge_under_the_boulder'] = c18; print('C18', c18, flush=True)
json.dump(rep, open(out, 'w'), indent=1)
