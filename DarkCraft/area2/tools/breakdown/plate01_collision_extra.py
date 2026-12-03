#!/usr/bin/env python3
"""Three checks of the Plate 01 collision beyond road step 2's acceptance (numpy only, no Blender).

1. The other way round (--reverse N, every piece). The acceptance measures how far the render surface lies from the collision. This
   measures how far the collision surface lies from the render: N area-weighted samples on each collision mesh, exact distance to the
   nearest render triangle. Collision far from any render surface is an invisible wall (or floor). For each piece: the share within
   0.10 m, p50/p95/p99/max, and the samples over 0.10 m (how many lie below 2 m, their height range, and the kind of dressing object
   whose render surface is nearest to each).

2. One-sided engines (--rays N, the dressing). The dressing's collision encloses thin things (the hanging roots' strands, wicks and
   flames, fungus gills) in closed shapes that face out. Render surfaces inside such a shape face every way, so "collision area facing
   like the render beside it" (plate01_collision_check.py) says little there. What an engine that collides one-sided needs is that
   whatever comes from outside meets a front face. For each kind of dressing object (DRESSING_KINDS): rays aimed at points of its
   render surface from 1.5 m out, along the surface's own facing tilted up to 60 degrees at random. A start inside a collision solid is
   dropped (an odd number of crossings on at least two of three rays from it). Reports the share of hits whose first collision triangle
   is a front face; how far past the render point the first hit lies (negative: the collision stands outside the render); the rays with
   no hit within 0.6 m past the render point (render sticking out past the collision, met at a grazing angle); and each ray whose first
   hit is a back face.

3. The dressing's facing measure by kind (--facing N). plate01_collision_check.py reports, for the whole dressing, the share of collision
   area that faces the same side as the render surface beside it. This splits it by kind: N samples on each kind's render surface; each
   collision triangle takes the samples whose nearest collision triangle it is; the share of the area those triangles cover that faces
   like the render. It also counts each kind's render objects that are open (open edges after a 0.5 mm weld).

    python3 plate01_collision_extra.py OUT.json [--reverse 3000] [--reverse-seed 11] [--rays 500] [--seed 5] [--facing 4000] [--facing-seed 3]
    (0 skips a part; the reverse part takes about 9 minutes, the rays part about 5, the facing part about 1)
"""
import argparse, glob, json, os, sys, time
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate01_collision_check as C

def reverse(n, seed):
    rng = np.random.default_rng(seed); out = {}; t0 = time.time()
    for cp in sorted(glob.glob(os.path.join(C.KIT, 'collision', 'P01-*_COL.glb'))):
        pid = os.path.basename(cp)[:-8]; Vc, Fc, _ = C.read_glb(cp)
        if pid == 'P01-DRESSING':   # the render in kind order, so each nearest triangle names its kind
            parts = [(kd,) + C.read_glb(os.path.join(C.KIT, pid + '.glb'), words)[:2] for kd, words in C.DRESSING_KINDS.items()]
            Vr = np.vstack([p[1] for p in parts]); off = np.cumsum([0] + [len(p[1]) for p in parts]); Fr = np.vstack([p[2] + o for p, o in zip(parts, off)])
            kind_of = np.concatenate([[p[0]] * len(p[2]) for p in parts]); nr, _, _ = C.read_glb(os.path.join(C.KIT, pid + '.glb'))
            assert len(nr) == len(Vr), 'the dressing has objects outside DRESSING_KINDS'
        else:
            Vr, Fr, _ = C.read_glb(os.path.join(C.KIT, pid + '.glb')); kind_of = None
        P, _ = C.sample_surface(Vc, Fc, n, rng); d, k = C.point_tri_dist(P, Vr[Fr[:, 0]], Vr[Fr[:, 1]], Vr[Fr[:, 2]]); far = d > 0.10
        r = {'samples': int(n), 'within_0_10_m': round(float((~far).mean()), 4), 'distance_m_p50_p95_p99_max': [round(float(np.percentile(d, q)), 3) for q in (50, 95, 99)] + [round(float(d.max()), 3)],
             'samples_over_0_10_m': int(far.sum()), 'of_those_below_2_m': int((far & (P[:, 2] < 2.0)).sum())}
        if far.any(): r['their_height_range_m'] = [round(float(P[far, 2].min()), 2), round(float(P[far, 2].max()), 2)]
        if kind_of is not None:
            r['by_nearest_kind'] = {kd: {'samples': int((kind_of[k] == kd).sum()), 'over_0_10_m': int((far & (kind_of[k] == kd)).sum()),
                                         'max_m': round(float(d[kind_of[k] == kd].max()), 3) if (kind_of[k] == kd).any() else None} for kd in C.DRESSING_KINDS}
        out[pid] = r; print(pid, r, f'{time.time() - t0:.0f}s', flush=True)
    return out

def one_sided(n, seed):
    Vc, Fc, _ = C.read_glb(os.path.join(C.KIT, 'collision', 'P01-DRESSING_COL.glb')); A, B, Cc = Vc[Fc[:, 0]], Vc[Fc[:, 1]], Vc[Fc[:, 2]]; N, _ = C.tri_normals(Vc, Fc)
    e1, e2 = B - A, Cc - A

    def hits(o, d, maxd):
        pv = np.cross(d, e2); det = (e1 * pv).sum(1); ok = np.abs(det) > 1e-14; inv = 1 / np.where(ok, det, 1); tv = o - A
        u = (tv * pv).sum(1) * inv; qv = np.cross(tv, e1); v = (qv * d).sum(1) * inv; t = (qv * e2).sum(1) * inv
        m = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t > 1e-7) & (t <= maxd); return t[m], np.nonzero(m)[0]

    AXES = (np.array([0.0, 0.0, 1.0]), np.array([0.6, 0.8, 0.0]), np.array([-0.8, 0.0, 0.6]))
    rng = np.random.default_rng(seed); out = {}
    for kd, words in C.DRESSING_KINDS.items():
        Vk, Fk, _ = C.read_glb(os.path.join(C.KIT, 'P01-DRESSING.glb'), words); P, Nr = C.sample_surface(Vk, Fk, n, rng)
        rays = front = miss = inside = 0; past, back = [], []
        for p, nr in zip(P, Nr):
            g = rng.normal(size=3); g -= nr * (g @ nr); g /= np.linalg.norm(g) + 1e-12; ang = np.radians(rng.uniform(0, 60)); dr = nr * np.cos(ang) + g * np.sin(ang)
            o = p + dr * 1.5
            if sum(len(hits(o, ax, 50.0)[0]) % 2 for ax in AXES) >= 2: inside += 1; continue
            t, f = hits(o, -dr, 1.5 + 0.6); rays += 1
            if not len(t): miss += 1; continue
            k = t.argmin(); fr = int(N[f[k]] @ -dr < 0); front += fr; past.append(t[k] - 1.5)
            if not fr: back.append([round(float(v), 3) for v in (*o, *p)] + [round(float(t[k] - 1.5), 3)])
        past = np.array(past); hit = rays - miss
        out[kd] = {'rays': rays, 'rays_that_hit': hit, 'first_hit_front_face_share_of_hits': round(front / max(hit, 1), 4),
                   'hit_distance_past_render_point_m_p50_p95_max': [round(float(np.percentile(past, q)), 3) for q in (50, 95)] + [round(float(past.max()), 3)],
                   'no_hit_within_0_6_m_past_render_point': miss, 'starts_inside_a_solid_dropped': inside, 'back_face_first_start_xyz_render_point_xyz_past_m': back}
        print(kd, {k_: v for k_, v in out[kd].items() if not k_.startswith('back_face')}, 'back-face first:', len(back), flush=True)
    return out

def facing_by_kind(n, seed):
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import plate01_collision_shapes as SH
    Vc, Fc, _ = C.read_glb(os.path.join(C.KIT, 'collision', 'P01-DRESSING_COL.glb')); Nc, Ac = C.tri_normals(Vc, Fc); rng = np.random.default_rng(seed); out = {}
    for kd, words in C.DRESSING_KINDS.items():
        Vk, Fk, _ = C.read_glb(os.path.join(C.KIT, 'P01-DRESSING.glb'), words); P, Nr = C.sample_surface(Vk, Fk, n, rng)
        d, k = C.point_tri_dist(P, Vc[Fc[:, 0]], Vc[Fc[:, 1]], Vc[Fc[:, 2]]); agree = (Nc[k] * Nr).sum(1) > 0
        fa = np.zeros(len(Fc)); fn = np.zeros(len(Fc)); np.add.at(fa, k, agree); np.add.at(fn, k, 1); has = fn > 0
        q = np.round(Vk / 0.0005).astype(np.int64); _, idx, inv = np.unique(q, axis=0, return_index=True, return_inverse=True); st = SH.mesh_stats(Vk[idx], inv.ravel()[Fk])
        out[kd] = {'samples': int(n), 'samples_facing_like_their_nearest_collision_triangle': round(float(agree.mean()), 4),
                   'collision_area_these_samples_land_on_m2': round(float(Ac[has].sum()), 2),
                   'of_it_facing_like_the_render': round(float((Ac[has] * (fa[has] / fn[has] >= 0.5)).sum() / Ac[has].sum()), 4),
                   'render_open_edges_after_0_5_mm_weld': int(st['open_edges'])}
        print(kd, out[kd], flush=True)
    return out

def main():
    ap = argparse.ArgumentParser(); ap.add_argument('out'); ap.add_argument('--reverse', type=int, default=3000); ap.add_argument('--reverse-seed', type=int, default=11)
    ap.add_argument('--rays', type=int, default=500); ap.add_argument('--seed', type=int, default=5)
    ap.add_argument('--facing', type=int, default=4000); ap.add_argument('--facing-seed', type=int, default=3); a = ap.parse_args()
    rep = {'tool': 'plate01_collision_extra.py (numpy; no Blender)'}
    if a.reverse: rep['collision_to_render'] = {'seed': a.reverse_seed, 'pieces': reverse(a.reverse, a.reverse_seed)}
    if a.rays: rep['dressing_one_sided'] = {'seed': a.seed, 'by_kind': one_sided(a.rays, a.seed)}
    if a.facing: rep['dressing_facing_by_kind'] = {'seed': a.facing_seed, 'by_kind': facing_by_kind(a.facing, a.facing_seed)}
    json.dump(rep, open(a.out, 'w'), indent=1)

if __name__ == '__main__': main()
