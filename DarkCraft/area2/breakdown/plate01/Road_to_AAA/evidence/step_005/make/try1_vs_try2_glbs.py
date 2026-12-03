#!/usr/bin/env python3
"""Road step 5, try 2: what changed in each kit GLB from try 1's kit to this one, attribute by attribute.
For every GLB and every primitive of every mesh (matched by mesh name and primitive index): whether each vertex attribute
(POSITION, NORMAL, TANGENT, TEXCOORD_0, ...) and the indices are byte-identical; where they are not but the vertex counts match,
how many vertices differ and by how much (the largest angle between the two directions for NORMAL and TANGENT, with any flip of
the tangent's handedness counted; the largest distance for the others). Images are compared by their bytes (SHA-1).
Meshes are listed with the names of the nodes that draw them. The dressing's coded props are expected to change (try 2 reshaped
them); everything else is expected to be try 1's.
    python3 try1_vs_try2_glbs.py TRY1_KIT_DIR TRY2_KIT_DIR OUT.json
"""
import glob, hashlib, json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_kit_watertight as WT

def raw(J, BIN, ai):
    v = np.ascontiguousarray(WT._acc(J, BIN, ai)); return v, hashlib.sha1(v.tobytes()).hexdigest()

def prims(path):
    J, BIN = WT._glb(path); users = {}; out = {}
    for nd in J['nodes']:
        if 'mesh' in nd: users.setdefault(nd['mesh'], []).append(nd.get('name', ''))
    for mi, m in enumerate(J['meshes']):
        for k, pr in enumerate(m['primitives']):
            at = {n: raw(J, BIN, ai) for n, ai in pr['attributes'].items()}
            if 'indices' in pr: at['indices'] = raw(J, BIN, pr['indices'])
            out[f"{m.get('name', mi)} #{k}"] = {'nodes': sorted(users.get(mi, [])), 'attr': at}
    imgs = []
    for im in J.get('images', []):
        bv = J['bufferViews'][im['bufferView']]; o = bv.get('byteOffset', 0); imgs.append(hashlib.sha1(BIN[o:o + bv['byteLength']]).hexdigest())
    return out, imgs

def ang(a, b):
    a = a / np.maximum(np.linalg.norm(a, axis=1, keepdims=True), 1e-30); b = b / np.maximum(np.linalg.norm(b, axis=1, keepdims=True), 1e-30)
    return np.degrees(np.arccos(np.clip((a * b).sum(1), -1, 1)))

def main(t1, t2, dest):
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'files': {}}
    for p in sorted(glob.glob(os.path.join(t2, 'P01-*.glb'))):
        f = os.path.basename(p); A, ia = prims(os.path.join(t1, f)); B, ib = prims(p); rows = {}
        for name in sorted(set(A) | set(B)):
            a, b = A.get(name), B.get(name); r = {'nodes': (b or a)['nodes']}
            if a is None or b is None: r['only_in'] = 'try 2' if a is None else 'try 1'; rows[name] = r; continue
            same, diff = [], {}
            for n in sorted(set(a['attr']) | set(b['attr'])):
                x, y = a['attr'].get(n), b['attr'].get(n)
                if x is None or y is None: diff[n] = 'only in ' + ('try 2' if x is None else 'try 1'); continue
                if x[1] == y[1]: same.append(n); continue
                X, Y = x[0].astype(np.float64), y[0].astype(np.float64)
                if X.shape != Y.shape: diff[n] = {'count_try1': int(len(X)), 'count_try2': int(len(Y))}; continue
                if n == 'indices': diff[n] = {'indices_differing': int((X != Y).sum())}; continue
                X2, Y2 = X.reshape(len(X), -1), Y.reshape(len(Y), -1); dv = np.any(X2 != Y2, axis=1)
                d = {'vertices_differing': int(dv.sum()), 'of': int(len(X))}
                if n in ('NORMAL', 'TANGENT'):
                    d['largest_angle_deg'] = round(float(ang(X2[dv, :3], Y2[dv, :3]).max()), 4) if dv.any() else 0.0
                    if n == 'TANGENT': d['handedness_flips'] = int((np.sign(X2[:, 3]) != np.sign(Y2[:, 3])).sum())
                else: d['largest_distance'] = round(float(np.abs(X2 - Y2).max()), 6)
                diff[n] = d
            r.update({'identical': sorted(same), 'changed': diff}); rows[name] = r
        changed = {k: v for k, v in rows.items() if v.get('changed') or v.get('only_in')}
        rep['files'][f] = {'meshes': len(rows), 'meshes_identical': len(rows) - len(changed), 'images': len(ib), 'images_identical': sum(x == y for x, y in zip(ia, ib)) if len(ia) == len(ib) else 0,
                           'bytes_try1': os.path.getsize(os.path.join(t1, f)), 'bytes_try2': os.path.getsize(p), 'changed': changed}
        print(f, {k: v for k, v in rep['files'][f].items() if k != 'changed'}, '' if len(changed) > 3 else json.dumps(changed)[:600])
    json.dump(rep, open(dest, 'w'), indent=1)

if __name__ == '__main__': main(*sys.argv[1:4])
