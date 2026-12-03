#!/usr/bin/env python3
"""Plate 01 kit: two versions of the kit's GLBs compared, piece by piece (numpy, scipy and Pillow only; no Blender).

For each piece in the after-kit's kit.json:
  - triangles in its source GLB (kit.json's source_glb), before and after, and the after-kit's share of the source;
  - whether the two files are identical byte for byte;
  - the shape change both ways: N area-weighted samples on one mesh, distance to the other mesh. Candidates are the triangles of
    the 16 nearest of 1.5 million surface points of the other mesh (plus every triangle centre); the exact distance to them is never
    below the true distance. Every sample whose candidate distance is over 5 mm is then measured by brute force against every
    triangle, so all distances over 5 mm are exact (the rest are at most 5 mm). A brute-force self-test on 300 more samples
    (the 150 farthest and 150 at random) is reported for each piece and direction;
  - node transforms, and every embedded image (pixel size, SHA-1 of its bytes): textures changed or not.

    python3 plate01_kit_compare.py OUT.json --before-rev GIT_REV [--after-dir KIT] [--samples 20000] [--seed 13]
    python3 plate01_kit_compare.py OUT.json --before-dir OLD_KIT [--after-dir KIT] ...
(--before-rev reads the before-kit's GLBs from git, e.g. the commit before a change; the after-kit defaults to Map_Pieces/kit.)
"""
import argparse, hashlib, io, json, os, struct, subprocess, sys, tempfile
import numpy as np
from scipy.spatial import cKDTree
from PIL import Image
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import plate01_collision_check as C
MPD = os.path.normpath(os.path.join(HERE, '..', '..', 'breakdown', 'plate01', 'Map_Pieces')); REPO = os.path.normpath(os.path.join(HERE, '..', '..', '..'))

def glb_parts(path):
    b = open(path, 'rb').read(); n = struct.unpack_from('<I', b, 12)[0]; J = json.loads(b[20:20 + n]); o = 20 + n
    bn = struct.unpack_from('<I', b, o)[0]; return J, b[o + 8:o + 8 + bn]

def images(path):
    J, B = glb_parts(path); out = []
    for im in J.get('images', []):
        bv = J['bufferViews'][im['bufferView']]; s = bv.get('byteOffset', 0); data = B[s:s + bv['byteLength']]
        w, h = Image.open(io.BytesIO(data)).size; out.append({'name': im.get('name'), 'px': [w, h], 'sha1': hashlib.sha1(data).hexdigest()[:16], 'kb': round(len(data) / 1024)})
    return out

def nodes(path):
    J, _ = glb_parts(path); return [{k: nd.get(k) for k in ('name', 'translation', 'rotation', 'scale', 'matrix') if k in nd} for nd in J.get('nodes', [])]

def pair_dist(p, A, B, Cc):
    """Exact distance from each point p (N,3) to the nearest of its candidate triangles A, B, C (N,k,3) (closest point on a triangle, Ericson)."""
    p = p[:, None, :]; AB, AC = B - A, Cc - A
    d1, d2 = (AB * (p - A)).sum(-1), (AC * (p - A)).sum(-1); d3, d4 = (AB * (p - B)).sum(-1), (AC * (p - B)).sum(-1); d5, d6 = (AB * (p - Cc)).sum(-1), (AC * (p - Cc)).sum(-1)
    va, vb, vc = d3 * d6 - d5 * d4, d5 * d2 - d1 * d6, d1 * d4 - d3 * d2
    den = np.where(np.abs(va + vb + vc) < 1e-30, 1e-30, va + vb + vc); Q = A + (vb / den)[..., None] * AB + (vc / den)[..., None] * AC   # inside the triangle
    def put(m, X):
        nonlocal Q; Q = np.where(m[..., None], X, Q)
    t = (d4 - d3) / np.maximum((d4 - d3) + (d5 - d6), 1e-30); put((va <= 0) & (d4 - d3 >= 0) & (d5 - d6 >= 0), B + t[..., None] * (Cc - B))
    t = d2 / np.where(np.abs(d2 - d6) < 1e-30, 1e-30, d2 - d6); put((vb <= 0) & (d2 >= 0) & (d6 <= 0), A + t[..., None] * AC)
    t = d1 / np.where(np.abs(d1 - d3) < 1e-30, 1e-30, d1 - d3); put((vc <= 0) & (d1 >= 0) & (d3 <= 0), A + t[..., None] * AB)
    put((d6 >= 0) & (d5 <= d6), Cc); put((d3 >= 0) & (d4 <= d3), B); put((d1 <= 0) & (d2 <= 0), A)
    return np.linalg.norm(p - Q, axis=-1).min(1)

def candidate_dist(P, V, F, rng, dense=1_500_000, k=16, chunk=20000):
    A, B, Cc = V[F[:, 0]], V[F[:, 1]], V[F[:, 2]]; ar = 0.5 * np.linalg.norm(np.cross(B - A, Cc - A), axis=1)
    idx = rng.choice(len(F), size=dense, p=ar / ar.sum()); r1 = np.sqrt(rng.random(dense)); r2 = rng.random(dense)
    S = np.vstack([A[idx] * (1 - r1)[:, None] + B[idx] * (r1 * (1 - r2))[:, None] + Cc[idx] * (r1 * r2)[:, None], (A + B + Cc) / 3])
    tri = np.concatenate([idx, np.arange(len(F))]); tree = cKDTree(S); out = np.empty(len(P))
    for s in range(0, len(P), chunk):
        _, nn = tree.query(P[s:s + chunk], k=k); t = tri[nn]; out[s:s + chunk] = pair_dist(P[s:s + chunk], A[t], B[t], Cc[t])
    return out

def brute(P, V, F):
    return C.point_tri_dist(P, V[F[:, 0]], V[F[:, 1]], V[F[:, 2]], chunk=24)[0]

def shape_change(Vx, Fx, Vy, Fy, n, rng):
    P, _ = C.sample_surface(Vx, Fx, n, rng); d0 = candidate_dist(P, Vy, Fy, rng); hi = d0 > 0.005; d = d0.copy(); d[hi] = brute(P[hi], Vy, Fy)
    r = {'p50_p95_p99_max_m': [round(float(np.percentile(d, q)), 4) for q in (50, 95, 99)] + [round(float(d.max()), 4)],
         'within_1_2_5_cm': [round(float((d <= t).mean()), 4) for t in (0.01, 0.02, 0.05)], 'exact_samples': int(hi.sum()),
         'farthest_samples_xyz_m': [[round(float(v), 2) for v in P[i]] + [round(float(d[i]), 3)] for i in np.argsort(d)[-5:][::-1]]}
    sel = np.concatenate([np.argsort(d0)[-150:], rng.choice(len(P), 150, replace=False)]); e = d0[sel] - brute(P[sel], Vy, Fy)
    r['self_test_candidate_minus_exact_m'] = [round(float(e.min()), 7), round(float(e.max()), 5)]   # never below 0: candidates never undercut the truth
    return r

def main():
    ap = argparse.ArgumentParser(); ap.add_argument('out'); g = ap.add_mutually_exclusive_group(required=True); g.add_argument('--before-rev'); g.add_argument('--before-dir')
    ap.add_argument('--after-dir', default=os.path.join(MPD, 'kit')); ap.add_argument('--samples', type=int, default=20000); ap.add_argument('--seed', type=int, default=13); a = ap.parse_args()
    before = a.before_dir
    if a.before_rev:
        before = tempfile.mkdtemp(prefix='kit_before_'); rel = os.path.relpath(os.path.join(MPD, 'kit'), REPO)
        for name in subprocess.check_output(['git', '-C', REPO, 'ls-tree', '--name-only', a.before_rev, rel + '/'], text=True).split():
            if name.endswith('.glb'): open(os.path.join(before, os.path.basename(name)), 'wb').write(subprocess.check_output(['git', '-C', REPO, 'show', f'{a.before_rev}:{name}']))
    kit = json.load(open(os.path.join(a.after_dir, 'kit.json'))); rng = np.random.default_rng(a.seed)
    rep = {'tool': 'plate01_kit_compare.py (numpy, scipy, Pillow; no Blender)', 'before': a.before_rev or a.before_dir, 'after': a.after_dir, 'samples_per_piece_each_way': a.samples, 'seed': a.seed, 'pieces': {}}
    for pid in sorted(kit['pieces']):
        pb, pa = os.path.join(before, pid + '.glb'), os.path.join(a.after_dir, pid + '.glb'); r = {}
        Vb, Fb, _ = C.read_glb(pb); Va, Fa, _ = C.read_glb(pa); r['tris_before_after'] = [int(len(Fb)), int(len(Fa))]
        src = kit['pieces'][pid].get('source_glb')
        if src:
            Fs = C.read_glb(os.path.join(MPD, src))[1]; r.update(source=src, source_tris=int(len(Fs)), after_share_of_source=round(len(Fa) / len(Fs), 4), before_share_of_source=round(len(Fb) / len(Fs), 4))
        r['bytes_identical'] = open(pb, 'rb').read() == open(pa, 'rb').read()
        if not r['bytes_identical']:
            r['after_to_before'] = shape_change(Va, Fa, Vb, Fb, a.samples, rng); r['before_to_after'] = shape_change(Vb, Fb, Va, Fa, a.samples, rng)
        r['bounds_before_after_m'] = [[[round(float(x), 3) for x in V.min(0)], [round(float(x), 3) for x in V.max(0)]] for V in (Vb, Va)]
        r['nodes_identical'] = nodes(pb) == nodes(pa); r['nodes_after'] = nodes(pa)
        ib, ia = images(pb), images(pa); r['images_after'] = ia; r['images_identical'] = [x['sha1'] for x in ib] == [x['sha1'] for x in ia]
        rep['pieces'][pid] = r
        print(pid, r['tris_before_after'], r.get('after_share_of_source'), 'identical bytes' if r['bytes_identical'] else
              (r['after_to_before']['p50_p95_p99_max_m'], r['before_to_after']['p50_p95_p99_max_m']), '| images identical:', r['images_identical'], '| nodes identical:', r['nodes_identical'], flush=True)
    json.dump(rep, open(a.out, 'w'), indent=1)

if __name__ == '__main__': main()
