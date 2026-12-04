#!/usr/bin/env python3
"""Road step 8: is P01-W's top sealed against the roof? A dense ray test along the wall, before and after (step 7's
south_rim_seal.py, turned to the west wall: the planes are y = const and the rays go west).

The runs come from the builder's record of the bend onto P01-W in the kit after (kit.json pieces.P01-ROOF.rim_bent_onto['P01-W']):
its span (span_plan_y_m), the run where the bend stays full (full_plan_y_m: the span, and past it where the face line runs onto a
neighbour's top), and its fade (fade_m) past each end of that run.
1. Ray fans. For every plan y from the fade's south end to its north end every 0.05 m, rays in the vertical plane y = const (no y
   component) from origins in the room in front of the wall (0.75, 2.25, 3.75 and 5.25 m east of the plan's wall line at that y, at z
   1.6, 3.0 and 4.5 m), toward the west at every 0.25 deg of elevation from -10 to +85 deg. In the count by run, each column counts once:
   in the span when it is in it (its two ends included), else in the run past the span that holds it. An origin is used when it is in open air:
   the first surface straight below it faces up and the first surface straight above it faces down. Each ray is cast against every
   triangle of every GLB of the kit (a mathutils BVH, no Blender scene); a ray that hits nothing within 60 m leaves the room. Reported
   per kit: rays cast, rays out, by run (the span, the full run past it, the fades), and for each ray out its origin, its elevation,
   and the height at which it crosses the plan's wall line.
2. The roof over the wall top, column by column. For every plan y over P01-W's whole top every 0.05 m (from the southmost to the
   northmost of its vertices above 3 m, in either kit: this runs past the span's ends into the fades, where the bend is no longer
   full), and, with the neighbour in P01-W's place, along each run where the bend stays full onto a neighbour's top (P01-SW south of
   y 9.33, P01-NW north of y 15.0), and every
   0.02 m of x from 10.0 m down to 0.0 m (from the room toward the west): the top of the wall there (the first surface of that piece
   from above) and the lowest P01-ROOF surface above 0.5 m (the first roof surface going up from 0.5 m; the roof alone, so the rock
   does not stop the ray). Per column: whether the roof comes down to or below the wall top somewhere along it (they overlap), by how
   much at most, and the x where the wall's top first reaches 0.3 m under its highest point coming from the room (the top of the
   wall's face) against the first x where the roof reaches the wall top.
    python3 west_rim_seal.py KIT_BEFORE KIT_AFTER OUT.json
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
TILE_SPLIT = (9.33, 15.0)   # P01-W's tile in plan y: P01-SW south of it, P01-NW north of it


def line_x(y):
    """Where the horizontal line y crosses the plan's wall line on its west side (the smallest x)."""
    xs = [p[0] + (q[0] - p[0]) * (y - p[1]) / (q[1] - p[1]) for p, q in zip(O, np.roll(O, -1, 0)) if (p[1] - y) * (q[1] - y) <= 0 and p[1] != q[1]]
    return min(xs) if xs else None


def top_y_extent(kit_dir, piece, z=3.0):
    """The plan y extent of a piece's vertices above z (m)."""
    J, BIN = WT._glb(os.path.join(kit_dir, piece + '.glb')); Ms = NB.world_matrices(J); ys = []
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
            ys.append(-P[P[:, 1] > z, 2])
    ys = np.concatenate(ys); return float(ys.min()), float(ys.max())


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


def fans(bvh, runs):
    y0_, y1_ = runs['fade_south'][0], runs['fade_north'][1]
    ys = np.round(np.arange(y0_, y1_ + 1e-9, 0.05), 3); els = np.arange(-10.0, 85.0 + 1e-9, 0.25); out = []; cast = 0; used = 0; skipped = []
    dirs = [Vector((-math.cos(math.radians(e)), 0.0, math.sin(math.radians(e)))) for e in els]
    for y in ys:
        lx = line_x(float(y))
        assert lx is not None and lx < 6.0, (y, lx)   # the plane crosses the room's west side
        for dx in (0.75, 2.25, 3.75, 5.25):
            x0 = round(lx + dx, 3)
            for z0 in (1.6, 3.0, 4.5):
                o = Vector((x0, float(y), z0)); dn = bvh.ray_cast(o, Vector((0, 0, -1)), 60.0); up = bvh.ray_cast(o, Vector((0, 0, 1)), 60.0)
                if dn[0] is None or up[0] is None or dn[1].z <= 0 or up[1].z >= 0: skipped.append([x0, float(y), z0]); continue
                used += 1
                for e, d in zip(els, dirs):
                    cast += 1
                    if bvh.ray_cast(o, d, 60.0)[0] is None:
                        t_line = (x0 - lx) / -d.x
                        out.append({'from': [x0, float(y), z0], 'elevation_deg': float(e), 'z_at_the_plan_wall_line': round(z0 + d.z * t_line, 2), 'plan_wall_line_x': round(lx, 2)})
    by_y = {}
    for r in out: by_y.setdefault(r['from'][1], 0); by_y[r['from'][1]] += 1
    owner = {}   # each column counts once: in the span when it is in it (its ends included), else in the run past it that holds it
    for k in ('span', 'full_south_of_the_span', 'full_north_of_the_span', 'fade_south', 'fade_north'):
        a, b = runs[k]
        for y in ys:
            if float(y) not in owner and a - 1e-6 <= y <= b + 1e-6: owner[float(y)] = k
    by_run = {k: {'plan_y_m': v, 'columns': sum(1 for o in owner.values() if o == k), 'rays_out': sum(n for y, n in by_y.items() if owner.get(y) == k)} for k, v in runs.items()}
    return {'columns': len(ys), 'origins_used': used, 'origins_skipped_not_in_open_air': len(skipped), 'rays': cast, 'rays_out': len(out),
            'rays_out_by_run': by_run,
            'rays_out_by_y': {f'{y:g}': n for y, n in sorted(by_y.items())}, 'rays_out_first_20': out[:20], 'origins_skipped': skipped}


def columns(bs, br, ys):
    xs = np.round(np.arange(10.0, -1e-9, -0.02), 3); rows = []
    for y in ys:
        zw, zr = [], []
        for x in xs:
            h = bs.ray_cast(Vector((float(x), float(y), 30.0)), Vector((0, 0, -1)), 60.0); zw.append(h[0].z if h[0] is not None else np.nan)
            u = br.ray_cast(Vector((float(x), float(y), 0.5)), Vector((0, 0, 1)), 60.0); zr.append(u[0].z if u[0] is not None else np.nan)
        zw, zr = np.array(zw), np.array(zr); ok = ~np.isnan(zw) & ~np.isnan(zr); ov = np.where(ok, zw - zr, np.nan)
        top = np.nanmax(zw) if np.isfinite(zw).any() else np.nan
        face = xs[np.nanargmax(zw >= top - 0.3)] if np.isfinite(top) else None
        meet = xs[np.nanargmax(ov >= 0)] if np.nanmax(np.nan_to_num(ov, nan=-9)) >= 0 else None
        lx = line_x(float(y))
        rows.append({'y': float(y), 'wall_top_m': round(float(top), 3) if np.isfinite(top) else None, 'top_of_the_face_x': None if face is None else float(face),
                     'roof_reaches_the_wall_top_from_x': None if meet is None else float(meet),
                     'overlap_m_max': round(float(np.nanmax(ov)), 3) if ok.any() else None, 'plan_wall_line_x': round(lx, 3),
                     'roof_underside_on_the_plan_wall_line_m': round(float(zr[np.argmin(np.abs(xs - lx))]), 3)})
    ovs = np.array([r['overlap_m_max'] if r['overlap_m_max'] is not None else np.nan for r in rows])
    fx = [r['top_of_the_face_x'] for r in rows if r['top_of_the_face_x'] is not None]; mx = [r['roof_reaches_the_wall_top_from_x'] for r in rows if r['roof_reaches_the_wall_top_from_x'] is not None]
    return {'columns': len(rows), 'columns_with_both_surfaces': int(np.isfinite(ovs).sum()), 'columns_where_the_roof_reaches_the_wall_top': int(np.sum(ovs >= 0)),
            'overlap_m_min_p50_max': [round(float(np.nanmin(ovs)), 3), round(float(np.nanmedian(ovs)), 3), round(float(np.nanmax(ovs)), 3)] if np.isfinite(ovs).any() else None,
            'columns_where_the_roof_does_not_reach_the_wall_top': [r['y'] for r in rows if not (r['overlap_m_max'] is not None and r['overlap_m_max'] >= 0)],
            'columns_with_no_top_of_the_piece_between_x_0_and_10': [r['y'] for r in rows if r['top_of_the_face_x'] is None],
            'top_of_the_face_x_min_max': [min(fx), max(fx)] if fx else None, 'roof_reaches_the_wall_top_from_x_min_max': [min(mx), max(mx)] if mx else None,
            'by_column_every_0_25_m': rows[::5], 'by_column': rows}


def main():
    kb, ka, dest = sys.argv[1:4]; rec = json.load(open(os.path.join(ka, 'kit.json')))['pieces']['P01-ROOF']['rim_bent_onto']['P01-W']
    span = rec['span_plan_y_m']; full = rec.get('full_plan_y_m', span); fade = rec['fade_m']
    runs = {'fade_south': [round(full[0] - fade, 2), full[0]], 'full_south_of_the_span': [full[0], span[0]], 'span': span,
            'full_north_of_the_span': [span[1], full[1]], 'fade_north': [full[1], round(full[1] + fade, 2)]}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'runs_plan_y_m': runs}
    onto = [r for r in (rec.get('face_line') or {}).get('onto_the_neighbours_top', []) if r[1] - r[0] > 0.3]
    ext = [top_y_extent(kd, 'P01-W') for kd in (kb, ka)]; y_lo, y_hi = min(e[0] for e in ext), max(e[1] for e in ext)
    ys_w = np.round(np.arange(math.floor(y_lo / 0.05) * 0.05, y_hi + 1e-9, 0.05), 3)
    rep['P01-W_top_above_3_m_plan_y_m'] = {'before': [round(v, 3) for v in ext[0]], 'after': [round(v, 3) for v in ext[1]], 'columns_from_to': [float(ys_w[0]), float(ys_w[-1])]}
    for tag, kd in (('before', kb), ('after', ka)):
        bvh = load(kd); rep.setdefault('ray_fans', {})[tag] = fans(bvh, runs); del bvh
        print(tag, json.dumps({k: v for k, v in rep['ray_fans'][tag].items() if k not in ('rays_out_by_y', 'rays_out_first_20', 'origins_skipped')}), flush=True)
        br = load(kd, 'P01-ROOF')
        rep.setdefault('roof_over_the_wall_top', {})[tag] = columns(load(kd, 'P01-W'), br, ys_w)
        rows = rep['roof_over_the_wall_top'][tag]
        rows['columns_past_the_span_south_and_north'] = [int(np.sum(ys_w < span[0] - 1e-6)), int(np.sum(ys_w > span[1] + 1e-6))]
        rows['of_them_where_the_roof_does_not_reach_the_wall_top'] = [y for y in rows['columns_where_the_roof_does_not_reach_the_wall_top'] if y < span[0] - 1e-6 or y > span[1] + 1e-6]
        print(tag, 'roof_over_the_wall_top', json.dumps({k2: v for k2, v in rep['roof_over_the_wall_top'][tag].items() if k2 not in ('by_column_every_0_25_m', 'by_column')}), flush=True)
        for a, b in onto:   # the runs where the bend stays full onto a neighbour's top
            nb = 'P01-SW' if b <= TILE_SPLIT[0] + 1e-6 else 'P01-NW' if a >= TILE_SPLIT[1] - 1e-6 else None
            if nb is None: continue
            k = f'roof_over_{nb}_top_along_the_run_y_{a:g}_{b:g}'
            rep.setdefault(k, {})[tag] = columns(load(kd, nb), br, np.round(np.arange(a, b + 1e-9, 0.05), 3))
            print(tag, k, json.dumps({k2: v for k2, v in rep[k][tag].items() if k2 not in ('by_column_every_0_25_m', 'by_column')}), flush=True)
    json.dump(rep, open(dest, 'w'), indent=1)


if __name__ == '__main__':
    main()
