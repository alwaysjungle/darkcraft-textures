#!/usr/bin/env python3
"""Road step 6: is P01-N's top sealed against the roof? A dense ray test along the wall, before and after.

Why it is asked. The leak test's rim measure (leaks.json, rim.by_piece['P01-N'].gap_under_roof_m) reads 0 m before this step and
5.25 m after it. Every 0.25 m along the plan's wall line it takes the highest wall top within -0.6 to +0.8 m of the line and the
roof's underside on the line and 0.5 m inside it (the lower of the two), and calls it a gap where the underside is more than 0.15 m
above the top. Before, the raised wall's top (7.5 m) stood above the roof's underside there. After, P01-N's top is at 4.6 m and its
face stands north of the plan's line (sections.png: the face at y 21.5-21.9, the line at y 21.27), and the bent rim comes down to the
wall top at the face, so on the line and 0.5 m inside it the roof is still 0.4-1.8 m above the wall top. This test asks the question
the gap stands for: can anything get out between the top of the wall and the roof?

1. Ray fans. For every plan x from 7.0 to 18.65 m every 0.05 m (P01-N's span, x 10.0-15.65, and the bend's 3 m fades on either
   side), rays in the vertical plane x = const (no x component) from origins in the room in front of the wall (y 16.0, 17.5, 19.0
   and 20.5 m, z 1.6, 3.0 and 4.5 m), toward the north at every 0.25 deg of elevation from -10 to +85 deg. An origin is used when it
   is in open air: the first surface straight below it faces up and the first surface straight above it faces down. Each ray is
   cast against every triangle of every GLB of the kit (a mathutils BVH, no Blender scene); a ray that hits nothing within 60 m
   leaves the room. Reported per kit: rays cast, rays out, and for each ray out its origin, its elevation, and where it crosses the
   plan's wall line (y 21.27) and z 4.63 m (the wall top after).
2. The roof over the wall top, column by column. For every plan x from 10.0 to 15.65 m every 0.05 m, and every 0.02 m of y from
   20.8 to 23.2 m: the top of P01-N there (the first P01-N surface from above) and the lowest P01-ROOF surface above 0.5 m (the first
   roof surface going up from 0.5 m; the roof alone, so the rock does not stop the ray). Per column: whether the roof comes down to
   or below the wall top somewhere along it (they overlap), by how much at most, and the y where the wall's top first reaches 0.3 m
   under its highest point (the top of the wall's face) against the first y where the roof reaches the wall top.
    python3 north_rim_seal.py KIT_BEFORE KIT_AFTER OUT.json
"""
import json, math, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB
import bpy   # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree
LINE_Y, TOP_AFTER = 21.27, 4.63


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
    xs = np.round(np.arange(7.0, 18.65 + 1e-9, 0.05), 3); els = np.arange(-10.0, 85.0 + 1e-9, 0.25); out = []; cast = 0; used = 0; skipped = []
    dirs = [Vector((0.0, math.cos(math.radians(e)), math.sin(math.radians(e)))) for e in els]
    for x in xs:
        for y0 in (16.0, 17.5, 19.0, 20.5):
            for z0 in (1.6, 3.0, 4.5):
                o = Vector((float(x), y0, z0)); dn = bvh.ray_cast(o, Vector((0, 0, -1)), 60.0); up = bvh.ray_cast(o, Vector((0, 0, 1)), 60.0)
                if dn[0] is None or up[0] is None or dn[1].z <= 0 or up[1].z >= 0: skipped.append([float(x), y0, z0]); continue
                used += 1
                for e, d in zip(els, dirs):
                    cast += 1
                    if bvh.ray_cast(o, d, 60.0)[0] is None:
                        t_line = (LINE_Y - y0) / d.y; t_top = (TOP_AFTER - z0) / d.z if abs(d.z) > 1e-9 else None
                        out.append({'from': [float(x), y0, z0], 'elevation_deg': float(e), 'z_at_the_plan_wall_line': round(z0 + d.z * t_line, 2),
                                    'y_at_z_4_63': round(y0 + d.y * t_top, 2) if t_top and t_top > 0 else None})
    by_x = {}
    for r in out: by_x.setdefault(r['from'][0], 0); by_x[r['from'][0]] += 1
    span = lambda a, b: sum(n for x, n in by_x.items() if a - 1e-6 <= x <= b + 1e-6)
    return {'columns': len(xs), 'origins_used': used, 'origins_skipped_not_in_open_air': len(skipped), 'rays': cast, 'rays_out': len(out),
            'rays_out_over_P01-N_x_10_0_15_65': span(10.0, 15.65), 'rays_out_x_7_0_10_0': span(7.0, 9.999), 'rays_out_x_15_65_18_65': span(15.651, 18.65),
            'rays_out_by_x': {f'{x:g}': n for x, n in sorted(by_x.items())}, 'rays_out_first_20': out[:20], 'origins_skipped': skipped[:40]}


def columns(bn, br):
    xs = np.round(np.arange(10.0, 15.65 + 1e-9, 0.05), 3); ys = np.round(np.arange(20.8, 23.2 + 1e-9, 0.02), 3); rows = []
    for x in xs:
        zw, zr = [], []
        for y in ys:
            h = bn.ray_cast(Vector((float(x), float(y), 30.0)), Vector((0, 0, -1)), 60.0); zw.append(h[0].z if h[0] is not None else np.nan)
            u = br.ray_cast(Vector((float(x), float(y), 0.5)), Vector((0, 0, 1)), 60.0); zr.append(u[0].z if u[0] is not None else np.nan)
        zw, zr = np.array(zw), np.array(zr); ok = ~np.isnan(zw) & ~np.isnan(zr); ov = np.where(ok, zw - zr, np.nan)
        top = np.nanmax(zw) if np.isfinite(zw).any() else np.nan
        face = ys[np.nanargmax(zw >= top - 0.3)] if np.isfinite(top) else None
        meet = ys[np.nanargmax(ov >= 0)] if np.nanmax(np.nan_to_num(ov, nan=-9)) >= 0 else None
        rows.append({'x': float(x), 'wall_top_m': round(float(top), 3) if np.isfinite(top) else None, 'top_of_the_face_y': None if face is None else float(face),
                     'roof_reaches_the_wall_top_from_y': None if meet is None else float(meet),
                     'overlap_m_max': round(float(np.nanmax(ov)), 3) if ok.any() else None,
                     'roof_underside_on_the_plan_wall_line_m': round(float(zr[np.argmin(np.abs(ys - LINE_Y))]), 3)})
    ovs = np.array([r['overlap_m_max'] if r['overlap_m_max'] is not None else np.nan for r in rows])
    return {'columns': len(rows), 'columns_with_both_surfaces': int(np.isfinite(ovs).sum()), 'columns_where_the_roof_reaches_the_wall_top': int(np.sum(ovs >= 0)),
            'overlap_m_min_p50_max': [round(float(np.nanmin(ovs)), 3), round(float(np.nanmedian(ovs)), 3), round(float(np.nanmax(ovs)), 3)],
            'columns_with_no_P01-N_top_between_y_20_8_and_23_2': [r['x'] for r in rows if r['top_of_the_face_y'] is None],
            'top_of_the_face_y_min_max': [min(r['top_of_the_face_y'] for r in rows if r['top_of_the_face_y'] is not None), max(r['top_of_the_face_y'] for r in rows if r['top_of_the_face_y'] is not None)],
            'roof_reaches_the_wall_top_from_y_min_max': [min(r['roof_reaches_the_wall_top_from_y'] for r in rows if r['roof_reaches_the_wall_top_from_y'] is not None),
                                                         max(r['roof_reaches_the_wall_top_from_y'] for r in rows if r['roof_reaches_the_wall_top_from_y'] is not None)] if any(r['roof_reaches_the_wall_top_from_y'] is not None for r in rows) else None,
            'by_column_every_0_25_m': rows[::5]}


def main():
    kb, ka, dest = sys.argv[1:4]; rep = {'what': __doc__.split('\n    python3')[0].strip()}
    for tag, kd in (('before', kb), ('after', ka)):
        bvh = load(kd); rep.setdefault('ray_fans', {})[tag] = fans(bvh); del bvh
        print(tag, json.dumps({k: v for k, v in rep['ray_fans'][tag].items() if k not in ('rays_out_by_x', 'rays_out_first_20', 'origins_skipped')}), flush=True)
        rep.setdefault('roof_over_the_wall_top', {})[tag] = columns(load(kd, 'P01-N'), load(kd, 'P01-ROOF'))
        print(tag, json.dumps({k: v for k, v in rep['roof_over_the_wall_top'][tag].items() if k != 'by_column_every_0_25_m'}), flush=True)
    json.dump(rep, open(dest, 'w'), indent=1)


if __name__ == '__main__':
    main()
