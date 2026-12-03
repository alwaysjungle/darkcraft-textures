#!/usr/bin/env python3
"""Road step 7: is P01-S's top sealed against the roof? A dense ray test along the wall, before and after (step 6's
north_rim_seal.py, turned to the south wall).

1. Ray fans. For every plan x from 6.7 to 19.7 m every 0.05 m (the bend's 3 m fade past P01-S's west end, x 6.71-9.71; P01-S's span,
   x 9.71-15.21; and the run where the bend stays full along P01-SE's south back rim, x 15.21-19.71), rays in the vertical plane x = const (no x component) from origins in the room in front of the wall (0.75, 2.25, 3.75 and 5.25 m
   north of the plan's wall line at that x, at z 1.6, 3.0 and 4.5 m), toward the south at every 0.25 deg of elevation from -10 to
   +85 deg. An origin is used when it is in open air: the first surface straight below it faces up and the first surface straight
   above it faces down. Each ray is cast against every triangle of every GLB of the kit (a mathutils BVH, no Blender scene); a ray
   that hits nothing within 60 m leaves the room. Reported per kit: rays cast, rays out, and for each ray out its origin, its
   elevation, and the height at which it crosses the plan's wall line. East of x 19.71 (the fade over P01-SE and the skirt at the roof's
   cut-back south-east corner) a plane x = const no longer crosses the room's south side (the outline turns north at x 18.76 and runs
   at y 8.9 to x 19.7), so no fan stands there: the leak test's upward rays, cast from every walkable point in 72 directions, and the
   captures cover it.
2. The roof over the wall top, column by column. For every plan x from 9.7 to 15.2 m every 0.05 m (P01-S's span) and, with P01-SE in
   P01-S's place, from 15.25 to 19.7 m (the run along P01-SE's south back rim), and every 0.02 m of y from 10.0 m down to 0.0 m (from
   the room toward the south): the top of the wall there (the first surface of that piece from above) and the
   lowest P01-ROOF surface above 0.5 m (the first roof surface going up from 0.5 m; the roof alone, so the rock does not stop the ray).
   Per column: whether the roof comes down to or below the wall top somewhere along it (they overlap), by how much at most, and the y
   where the wall's top first reaches 0.3 m under its highest point coming from the room (the top of the wall's face) against the
   first y where the roof reaches the wall top.
    python3 south_rim_seal.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, math, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB
import bpy   # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP
finally: sys.argv = argv
O = np.array(MP.O, float)


def line_y(x):
    """Where the vertical line x crosses the plan's wall line on its south side (the smallest y)."""
    ys = [p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0]) for p, q in zip(O, np.roll(O, -1, 0)) if (p[0] - x) * (q[0] - x) <= 0 and p[0] != q[0]]
    return min(ys) if ys else None


def load(kit_dir, only=None):
    P_, F_, off = [], [], 0
    for f in sorted(os.listdir(kit_dir)):
        if not (f.startswith('P01-') and f.endswith('.glb')) or (only and f[:-4] != only): continue
        J, BIN = WT._glb(os.path.join(kit_dir, f)); Ms = NB.world_matrices(J)
        for ni, nd in enumerate(J['nodes']):
            if 'mesh' not in nd: continue
            for pr in J['meshes'][nd['mesh']]['primitives']:
                if pr.get('mode', 4) != 4: continue
                P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
                P_.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); F_.append(WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3) + off); off += len(P)
    P, F = np.vstack(P_), np.vstack(F_)
    return BVHTree.FromPolygons([tuple(p) for p in P], F.tolist())


def fans(bvh):
    xs = np.round(np.arange(6.7, 19.7 + 1e-9, 0.05), 3); els = np.arange(-10.0, 85.0 + 1e-9, 0.25); out = []; cast = 0; used = 0; skipped = []
    dirs = [Vector((0.0, -math.cos(math.radians(e)), math.sin(math.radians(e)))) for e in els]
    for x in xs:
        ly = line_y(float(x))
        assert ly is not None and ly < 10.0, (x, ly)   # the plane crosses the room's south side
        for dy in (0.75, 2.25, 3.75, 5.25):
            y0 = round(ly + dy, 3)
            for z0 in (1.6, 3.0, 4.5):
                o = Vector((float(x), y0, z0)); dn = bvh.ray_cast(o, Vector((0, 0, -1)), 60.0); up = bvh.ray_cast(o, Vector((0, 0, 1)), 60.0)
                if dn[0] is None or up[0] is None or dn[1].z <= 0 or up[1].z >= 0: skipped.append([float(x), y0, z0]); continue
                used += 1
                for e, d in zip(els, dirs):
                    cast += 1
                    if bvh.ray_cast(o, d, 60.0)[0] is None:
                        t_line = (y0 - ly) / -d.y
                        out.append({'from': [float(x), y0, z0], 'elevation_deg': float(e), 'z_at_the_plan_wall_line': round(z0 + d.z * t_line, 2), 'plan_wall_line_y': round(ly, 2)})
    by_x = {}
    for r in out: by_x.setdefault(r['from'][0], 0); by_x[r['from'][0]] += 1
    span = lambda a, b: sum(n for x, n in by_x.items() if a - 1e-6 <= x <= b + 1e-6)
    return {'columns': len(xs), 'origins_used': used, 'origins_skipped_not_in_open_air': len(skipped), 'rays': cast, 'rays_out': len(out),
            'rays_out_over_P01-S_x_9_71_15_21': span(9.71, 15.21), 'rays_out_x_6_7_9_71': span(6.7, 9.709), 'rays_out_along_P01-SE_x_15_21_19_7': span(15.211, 19.7),
            'rays_out_by_x': {f'{x:g}': n for x, n in sorted(by_x.items())}, 'rays_out_first_20': out[:20], 'origins_skipped': skipped[:40]}


def columns(bs, br, xs):
    ys = np.round(np.arange(10.0, -1e-9, -0.02), 3); rows = []
    for x in xs:
        zw, zr = [], []
        for y in ys:
            h = bs.ray_cast(Vector((float(x), float(y), 30.0)), Vector((0, 0, -1)), 60.0); zw.append(h[0].z if h[0] is not None else np.nan)
            u = br.ray_cast(Vector((float(x), float(y), 0.5)), Vector((0, 0, 1)), 60.0); zr.append(u[0].z if u[0] is not None else np.nan)
        zw, zr = np.array(zw), np.array(zr); ok = ~np.isnan(zw) & ~np.isnan(zr); ov = np.where(ok, zw - zr, np.nan)
        top = np.nanmax(zw) if np.isfinite(zw).any() else np.nan
        face = ys[np.nanargmax(zw >= top - 0.3)] if np.isfinite(top) else None
        meet = ys[np.nanargmax(ov >= 0)] if np.nanmax(np.nan_to_num(ov, nan=-9)) >= 0 else None
        ly = line_y(float(x))
        rows.append({'x': float(x), 'wall_top_m': round(float(top), 3) if np.isfinite(top) else None, 'top_of_the_face_y': None if face is None else float(face),
                     'roof_reaches_the_wall_top_from_y': None if meet is None else float(meet),
                     'overlap_m_max': round(float(np.nanmax(ov)), 3) if ok.any() else None, 'plan_wall_line_y': round(ly, 3),
                     'roof_underside_on_the_plan_wall_line_m': round(float(zr[np.argmin(np.abs(ys - ly))]), 3)})
    ovs = np.array([r['overlap_m_max'] if r['overlap_m_max'] is not None else np.nan for r in rows])
    fy = [r['top_of_the_face_y'] for r in rows if r['top_of_the_face_y'] is not None]; my = [r['roof_reaches_the_wall_top_from_y'] for r in rows if r['roof_reaches_the_wall_top_from_y'] is not None]
    return {'columns': len(rows), 'columns_with_both_surfaces': int(np.isfinite(ovs).sum()), 'columns_where_the_roof_reaches_the_wall_top': int(np.sum(ovs >= 0)),
            'overlap_m_min_p50_max': [round(float(np.nanmin(ovs)), 3), round(float(np.nanmedian(ovs)), 3), round(float(np.nanmax(ovs)), 3)],
            'columns_where_the_roof_does_not_reach_the_wall_top': [r['x'] for r in rows if not (r['overlap_m_max'] is not None and r['overlap_m_max'] >= 0)],
            'columns_with_no_top_of_the_piece_between_y_0_and_10': [r['x'] for r in rows if r['top_of_the_face_y'] is None],
            'top_of_the_face_y_min_max': [min(fy), max(fy)] if fy else None, 'roof_reaches_the_wall_top_from_y_min_max': [min(my), max(my)] if my else None,
            'by_column_every_0_25_m': rows[::5]}


def main():
    kb, ka, dest = sys.argv[1:4]; rep = {'what': __doc__.split('\n    python3')[0].strip()}
    for tag, kd in (('before', kb), ('after', ka)):
        bvh = load(kd); rep.setdefault('ray_fans', {})[tag] = fans(bvh); del bvh
        print(tag, json.dumps({k: v for k, v in rep['ray_fans'][tag].items() if k not in ('rays_out_by_x', 'rays_out_first_20', 'origins_skipped')}), flush=True)
        br = load(kd, 'P01-ROOF')
        rep.setdefault('roof_over_the_wall_top', {})[tag] = columns(load(kd, 'P01-S'), br, np.round(np.arange(9.7, 15.2 + 1e-9, 0.05), 3))
        rep.setdefault('roof_over_P01-SE_south_back_rim_along_the_run', {})[tag] = columns(load(kd, 'P01-SE'), br, np.round(np.arange(15.25, 19.7 + 1e-9, 0.05), 3))
        for k in ('roof_over_the_wall_top', 'roof_over_P01-SE_south_back_rim_along_the_run'):
            print(tag, k, json.dumps({k2: v for k2, v in rep[k][tag].items() if k2 != 'by_column_every_0_25_m'}), flush=True)
    json.dump(rep, open(dest, 'w'), indent=1)


if __name__ == '__main__':
    main()
