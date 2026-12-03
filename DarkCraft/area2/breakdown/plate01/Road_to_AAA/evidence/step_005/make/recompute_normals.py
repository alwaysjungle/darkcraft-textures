#!/usr/bin/env python3
"""Road step 5: recompute a kit's shading normals from its geometry alone (pure numpy, no Blender) and compare them with the normals
its GLBs carry. Per structural piece and the husk: positions joined where bit-identical, and plate01_creases.shade, as the
builder's shading_normals calls it (the angle-weighted normal of each wedge, then 2 passes of averaging with its neighbours), in
one of three modes:
  creases   the shipped method: the averaging never crosses a real crease; the sharpest creases, within 1.9% of the interior
            edges, are hard edges (each side its own normals), the others soft (one normal per position)
  soft      every real crease soft (this step's second export, replaced: one normal per position spilled the lit side's shading
            across the sharp creases into the side in shadow)
  plain     every normal averaged with all its neighbours, creases or not (this step's first export, replaced: it blurred the creases)
Reported per mesh: the angle between each vertex's GLB normal and the recomputed normal of each corner that uses the vertex
(p50, p99, max, in degrees), and how many vertices are used by corners that this mode gives different normals (a vertex can
carry only one: 0 when the GLB's vertices are split wherever the mode needs). With OUT_DIR, copies of the GLBs carrying the
recomputed normals (and each tangent made perpendicular to its new normal, handedness kept) are written there, so
plate01_normal_breaks.py can measure them.
    python3 recompute_normals.py KIT_DIR MODE [OUT_DIR] [OUT.json]
"""
import json, os, struct, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.abspath(os.path.join(HERE, *['..'] * 6, 'tools', 'breakdown')))
import plate01_glb_tangents as GT, plate01_creases as CR

def recompute(path, mode, out_path=None):
    b = bytearray(open(path, 'rb').read()); n_ = struct.unpack('<I', b[12:16])[0]; J = json.loads(bytes(b[20:20 + n_])); bin0 = 20 + n_ + (-n_) % 4 + 8; arr = np.frombuffer(b, np.uint8)
    husk = os.path.basename(path) == 'P01-DRESSING.glb'; prims = []
    def walk(ni):
        nd = J['nodes'][ni]
        if 'mesh' in nd and (not husk or 'husk' in nd.get('name', '').lower()): prims.append(J['meshes'][nd['mesh']]['primitives'][0])
        for c in nd.get('children', []): walk(c)
    for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni)
    at = prims[0]['attributes']
    P = GT._read(J, arr, bin0, at['POSITION']).astype(np.float32); F = GT._read(J, arr, bin0, prims[0]['indices']).reshape(-1, 3).astype(np.int64)
    N = GT._read(J, arr, bin0, at['NORMAL']).astype(np.float64); N /= np.linalg.norm(N, axis=1, keepdims=True)
    _, first, gid = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_index=True, return_inverse=True); gid = gid.ravel()
    G = gid[F]; X = P[first].astype(np.float64); k = len(X)
    fn = np.cross(X[G[:, 1]] - X[G[:, 0]], X[G[:, 2]] - X[G[:, 0]]); fl = np.linalg.norm(fn, axis=1); fn = np.where(fl[:, None] > 1e-20, fn / np.maximum(fl, 1e-30)[:, None], 0.0)
    n, W, rec, _ = CR.shade(X, G, fn, 2, creases=mode != 'plain', hard_share=0.0 if mode == 'soft' else CR.HARD_SHARE)
    Nc = n[W].reshape(-1, 3); v = F.ravel(); d = np.degrees(np.arccos(np.clip((N[v] * Nc).sum(1), -1, 1)))   # per corner: its vertex's GLB normal against the recomputed
    Nn = np.zeros_like(N); Nn[v] = Nc; conflict = np.zeros(len(N), bool); np.logical_or.at(conflict, v, np.abs(Nn[v] - Nc).max(1) > 1e-9)
    if out_path:
        GT._rows(arr, bin0, GT._view(J, at['NORMAL']))[:] = Nn.astype('<f4').view(np.uint8).reshape(-1, 12)
        if 'TANGENT' in at:
            rt = GT._rows(arr, bin0, GT._view(J, at['TANGENT'])); T = rt.copy().view('<f4').reshape(-1, 4).astype(np.float64)
            t = T[:, :3] - Nn * (T[:, :3] * Nn).sum(1, keepdims=True); ln = np.linalg.norm(t, axis=1); par = ln < 1e-4
            if par.any(): e_ = np.eye(3)[np.argmin(np.abs(Nn[par]), axis=1)]; t[par] = e_ - Nn[par] * (Nn[par] * e_).sum(1, keepdims=True); ln[par] = np.linalg.norm(t[par], axis=1)
            T[:, :3] = t / ln[:, None]; rt[:] = T.astype('<f4').view(np.uint8).reshape(-1, 16)
        open(out_path, 'wb').write(bytes(b))
    dv = np.zeros(len(N)); np.maximum.at(dv, v, d)
    return {'vertices': int(len(N)), 'crease_edges': rec['crease_edges'] if rec else None, 'hard_edges': rec['hard_edges'] if rec else None,
            'glb_normal_vs_recomputed_deg_p50_p99_max': [round(float(np.percentile(dv, 50)), 4), round(float(np.percentile(dv, 99)), 4), round(float(dv.max()), 4)],
            'vertices_differing_by_more_than_0.1_deg': int((dv > 0.1).sum()), 'vertices_whose_corners_this_mode_shades_apart': int(conflict.sum())}

if __name__ == '__main__':
    kit, mode = sys.argv[1], sys.argv[2]; out = sys.argv[3] if len(sys.argv) > 3 else None; assert mode in ('creases', 'soft', 'plain')
    if out: os.makedirs(out, exist_ok=True)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'kit': kit, 'mode': mode, 'pieces': {}}
    for f in sorted(os.listdir(kit)):
        if f.startswith('P01-') and f.endswith('.glb'):
            rep['pieces']['husk' if f == 'P01-DRESSING.glb' else f[:-4]] = r = recompute(os.path.join(kit, f), mode, os.path.join(out, f) if out else None); print(f[:-4], r, flush=True)
    if len(sys.argv) > 4: json.dump(rep, open(sys.argv[4], 'w'), indent=1)
