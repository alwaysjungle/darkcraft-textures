#!/usr/bin/env python3
"""Plate 01 kit: collision meshes (road to triple-A, step 2; re-run at step 92 on the final pieces).

For every structural piece in Map_Pieces/kit, a simplified collision mesh of at most 2,500 triangles, exported
geometry-only to kit/collision/P01-*_COL.glb. Each is made from the render mesh: the texture-seam splits welded (1.5 cm), holes of up
to 30 edges closed, then MeshLab quadric edge collapse with the walking surfaces (up to 53 degrees, from the floor to 2 m) and the wall
feet weighted so the triangles go where feet land. Two ways of collapsing are tried per piece, in order: the rest of the piece first
on its own and then the whole piece ('rest_first'), and the whole piece in one weighted pass ('weighted'); the first whose surface
fit clears 97% is kept.
Every collision mesh is then sealed: no edge shared by three or more triangles, the faces turned to agree across every edge, every
open loop capped, and each closed part facing out (a closed solid, which engines need for reliable inside and outside tests).
The dressing gets one collision mesh that covers every object in it, each kind with the shape that suits it: the two husks
simplified like the pieces; the clay posts as their own boxes; the brass wire frame (14 taut strands and their pegs, 0.31-1.47 m
high on reachable floor) as one blocking slab from the floor to the top strand; each candle stub as an upright box that takes in
its flame; each amber fungus cap as a simplified convex hull; the hanging roots (126 strands and bundles, 4.8-8.3 m up) as a
closed skin 4 cm outside them, simplified. Then two checks:
  1. surface fit: 20,000 area-weighted samples on each render mesh, distance to its collision mesh (share within 0.10 m);
  2. walking: a walk grid computed from the collision meshes, compared with the render walk grid (kit/walk_grid.json) on the cells
     a player can reach from the spawn (the scorecard's rule), share within 5 cm; every grid cell under 1.6 m is reported as well.
Writes kit/collision/report.json and walk_grid_from_collision.npy. With --measure-only the collision files are kept as they are and only
measured again against the render pieces as they are now (road step 3: the pieces went to full density), and report.json says so.
With COL_ONLY=P01-N,P01-ROOF (road step 6) only those pieces' collision is rebuilt, from the render pieces as they are now; the others'
files are kept and measured again, and report.json lists both under 'rebuilt'.
Run it under the RAM cap:

    python3 DarkCraft/area2/tools/memcap.py -- python3 DarkCraft/area2/tools/breakdown/plate01_collision.py
"""
import json, math, os, sys, glob
from collections import defaultdict, deque
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from plate01_collision_check import read_glb, DRESSING_KINDS   # the same GLB reader and dressing kinds as the independent check
from plate01_collision_shapes import seal, mesh_stats, box, upright_box, frame_slab, hull, joined, fresh, W_FEET, W_WALK, WELD_M, HOLE_EDGES, MODE, FLOOR_TOP   # the mesh work (no Blender)
import numpy as np
import bpy, bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
KIT = os.path.join(AREA, 'breakdown', 'plate01', 'Map_Pieces', 'kit'); OUT = os.path.join(KIT, 'collision'); os.makedirs(OUT, exist_ok=True)
MAX_TRIS, FIT_M, WALK_M = 2500, 0.10, 0.05
ROOTS_TRIS = int(os.environ.get('COL_ROOTS', '900')); FIT_KEEP = 0.97
MEASURE_ONLY = '--measure-only' in sys.argv   # keep the collision files as they are and measure them again against the current render pieces
REBUILD = [p_ for p_ in os.environ.get('COL_ONLY', '').split(',') if p_]   # road step 6: rebuild only these pieces (P01-DRESSING for the dressing); keep the others' files and measure them again
OLD = json.load(open(os.path.join(OUT, 'report.json'))) if (MEASURE_ONLY or REBUILD) else None
keep = lambda pid: MEASURE_ONLY or bool(REBUILD and pid not in REBUILD)   # this piece's collision file is kept as it is

def world_arrays(o):
    me = o.data; n = len(me.vertices); V = np.zeros(n * 3, np.float32); me.vertices.foreach_get('co', V); V = V.reshape(-1, 3)
    M = np.array(o.matrix_world); V = V @ M[:3, :3].T + M[:3, 3]; T = np.array([list(p.vertices) for p in me.polygons]); return V, T

def bvh(objs):
    Vs, Ps = [], []
    for o in objs:
        V, T = world_arrays(o); off = sum(len(v) for v in Vs); Vs.append(V); Ps += [[off + i for i in t] for t in T]
    return BVHTree.FromPolygons([tuple(v) for v in np.vstack(Vs)], Ps)

def walk_grid(B, x0=0.0, y0=0.0, cell=0.25, nx=97, ny=97):
    """The kit's walk grid rule: ground from above; under an overhang the ground below counts when it faces up, has 1.8 m of headroom
    and the sides round it face in (not away, as inside an open-bottomed wall shell)."""
    H = []
    for j in range(ny):
        for i in range(nx):
            x, y = x0 + (i + 0.5) * cell, y0 + (j + 0.5) * cell; hit = B.ray_cast(Vector((x, y, 12.0)), Vector((0, 0, -1)), 30.0)
            g = hit[0].z if hit[0] is not None else None
            if g is not None and g > 1.6:
                lo = B.ray_cast(Vector((x, y, 2.2)), Vector((0, 0, -1)), 5.0)
                if lo[0] is not None and lo[1].z > 0.5 and lo[0].z < 1.6 and B.ray_cast(lo[0] + Vector((0, 0, 0.05)), Vector((0, 0, 1)), 1.8)[0] is None:
                    o_ = lo[0] + Vector((0, 0, 1.0)); n_hit = n_back = 0
                    for a in range(0, 360, 45):
                        d = Vector((math.cos(math.radians(a)), math.sin(math.radians(a)), 0.0)); h2 = B.ray_cast(o_, d, 6.0)
                        if h2[0] is not None: n_hit += 1; n_back += h2[1].dot(d) > 0
                    if n_hit == 0 or n_back / n_hit < 0.5: g = lo[0].z
            H.append(g)
    return np.array([np.nan if v is None else v for v in H]).reshape(ny, nx)

bpy.ops.wm.read_factory_settings(use_empty=True); render, coll, report = {}, {}, {'pieces': {}}
for p in sorted(glob.glob(os.path.join(KIT, 'P01-*.glb'))):
    pid = os.path.basename(p)[:-4]
    if pid == 'P01-DRESSING': continue
    before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=p)
    o = [x for x in bpy.data.objects if x not in before and x.type == 'MESH'][0]; o.name = pid
    for im in list(bpy.data.images): bpy.data.images.remove(im)   # collision needs no textures: free their RAM
    render[pid] = o
    n0 = sum(len(pg.vertices) - 2 for pg in o.data.polygons)
    V0, T0 = world_arrays(o); F0 = np.array([t[:3] for t in T0 if len(t) == 3] + [[t[0], t[i], t[i + 1]] for t in T0 if len(t) > 3 for i in range(1, len(t) - 1)])
    # candidates in order of preference; the first whose own surface fit clears FIT_KEEP is kept (MODE=auto: rest-first, then weighted)
    V, T = world_arrays(o); tri = np.array([t[:3] for t in T if len(t) >= 3]); A_, B_, C_ = V[tri[:, 0]], V[tri[:, 1]], V[tri[:, 2]]
    area = 0.5 * np.linalg.norm(np.cross(B_ - A_, C_ - A_), axis=1); rng = np.random.default_rng(1); ns = 20000
    k = rng.choice(len(tri), ns, p=area / area.sum()); u, v = rng.random(ns), rng.random(ns); f = u + v > 1; u[f], v[f] = 1 - u[f], 1 - v[f]
    S = A_[k] + (B_[k] - A_[k]) * u[:, None] + (C_[k] - A_[k]) * v[:, None]
    modes = [OLD['pieces'][pid]['method']] if keep(pid) else (['rest_first', 'weighted'] if MODE == 'auto' else [MODE])
    for mi, mode in enumerate(modes):
        V2, F2, tgt = V0, F0, MAX_TRIS - 30
        for _ in range(0 if keep(pid) else 4):   # the clean-up closes holes, which adds triangles: aim lower until the piece is within budget
            if len(F0) <= MAX_TRIS: break
            V2, F2 = fresh('decimate', V0, F0, target=tgt, floor_piece=pid == 'P01-FLOOR', mode=mode)
            if len(F2) <= MAX_TRIS: break
            tgt -= len(F2) - MAX_TRIS + 20
        if keep(pid): V2, F2 = read_glb(os.path.join(OUT, pid + '_COL.glb'))[:2]   # the file as it is
        me = bpy.data.meshes.new(pid + '_COL'); me.from_pydata([tuple(v) for v in V2], [], [tuple(int(i) for i in f) for f in F2]); me.update()
        c = bpy.data.objects.new(pid + '_COL', me); CB = bvh([c])
        d = np.array([CB.find_nearest(Vector(s_))[3] for s_ in S])
        if (d <= FIT_M).mean() >= FIT_KEEP or mi == len(modes) - 1: break
        bpy.data.objects.remove(c); bpy.data.meshes.remove(me)
    bpy.context.scene.collection.objects.link(c); coll[pid] = c
    tris = sum(len(pg.vertices) - 2 for pg in c.data.polygons)
    report['pieces'][pid] = {'render_tris': n0, 'collision_tris': tris, 'method': mode, 'topology': mesh_stats(V2, F2), 'within_0_10_m': round(float((d <= FIT_M).mean()), 4),
                             'distance_m_p50_p95_max': [round(float(np.percentile(d, 50)), 3), round(float(np.percentile(d, 95)), 3), round(float(d.max()), 3)]}
    print('[collision]', pid, report['pieces'][pid], flush=True)
    bpy.ops.object.select_all(action='DESELECT'); c.select_set(True); bpy.context.view_layer.objects.active = c
    if not keep(pid): bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, pid + '_COL.glb'), use_selection=True, export_format='GLB', export_materials='NONE',
                                  export_texcoords=False, export_normals=False, export_apply=True)   # positions only: the file shares its vertices
    Vf, Ff, _ = read_glb(os.path.join(OUT, pid + '_COL.glb')); report['pieces'][pid].update({'collision_tris': int(len(Ff)), 'file_vertices': int(len(Vf))})   # what the file holds
    assert len(Ff) == len(F2), f'{pid}: the file holds {len(Ff)} triangles, the mesh built has {len(F2)}'
# 1b. the dressing: one collision mesh that covers every object in it (the whole piece is measured), each kind with the shape that suits it
before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=os.path.join(KIT, 'P01-DRESSING.glb'))
for im in list(bpy.data.images): bpy.data.images.remove(im)
def tris_of(o):
    V, T = world_arrays(o); return V.astype(np.float64), np.array([[t[0], t[i], t[i + 1]] for t in T for i in range(1, len(t) - 1)], np.int64)
DR = {o.name: tris_of(o) for o in bpy.data.objects if o not in before and o.type == 'MESH'}
KIND = {n: next((k for k, words in DRESSING_KINDS.items() if any(w in n for w in words)), 'other') for n in DR}
of = lambda k: [n for n in sorted(DR) if KIND[n] == k]
parts = defaultdict(list)
if not keep('P01-DRESSING'):
    for n in of('clay post'):   # their own boxes, their texture-seam splits joined
        V, F = DR[n]; _, i_, inv_ = np.unique(np.round(V / 1e-5).astype(np.int64), axis=0, return_index=True, return_inverse=True); parts['clay post'].append(seal(V[i_], inv_.ravel()[F])[:2])
    if of('wire frame'):   # one slab: the strands and pegs block as the fence they are, from the floor (the posts' foot) up
        floor = min([DR[n][0][:, 2].min() for n in of('clay post')] or [FLOOR_TOP - 0.03])
        parts['wire frame'].append(frame_slab(np.vstack([DR[n][0] for n in of('wire frame')]), floor))
    stubs = [n for n in of('candle') if 'flame' not in n]; flames = [n for n in of('candle') if 'flame' in n]
    for n in stubs:   # each stub's box takes in the flame standing on it (the flame nearest to the stub in plan)
        mine = [f for f in flames if min(stubs, key=lambda t: np.linalg.norm(DR[f][0][:, :2].mean(0) - DR[t][0][:, :2].mean(0))) == n]
        parts['candle'].append(upright_box(np.vstack([DR[n][0]] + [DR[f][0] for f in mine])))
    for n in of('fungus'): parts['fungus'].append(hull(DR[n][0], 32))
    nfix = sum(len(F) for k in parts for _, F in parts[k]); r_t = ROOTS_TRIS if of('roots') else 0
    nh = max(len(of('husk')) + len(of('other')), 1); h_t = (MAX_TRIS - 30 - nfix - r_t) // nh
    for _ in range(5):   # the husks take what the budget leaves; the seal can add a few triangles, so aim lower until all is within budget
        flex = {'roots': [fresh('skin', *joined([DR[n] for n in of('roots')]), target=r_t)] if r_t else [],
                'husk': [fresh('decimate', *DR[n], target=h_t, mode='weighted') for n in of('husk')], 'other': [fresh('decimate', *DR[n], target=h_t, mode='weighted') for n in of('other')]}
        total = nfix + sum(len(F) for k in flex for _, F in flex[k])
        if total <= MAX_TRIS: break
        h_t -= (total - MAX_TRIS + 10) // nh + 1
    for k, v in flex.items(): parts[k] += v
    V2, F2 = joined([vf for k in parts for vf in parts[k]])   # each part is closed and faces out on its own; parts may overlap (the slab runs into the posts)
else:   # the file as it is
    V2, F2 = read_glb(os.path.join(OUT, 'P01-DRESSING_COL.glb'))[:2]
r_t = ROOTS_TRIS if of('roots') else 0
me = bpy.data.meshes.new('P01-DRESSING_COL'); me.from_pydata([tuple(v) for v in V2], [], [tuple(int(i) for i in f) for f in F2]); me.update()
c = bpy.data.objects.new('P01-DRESSING_COL', me); bpy.context.scene.collection.objects.link(c); CB = bvh([c])
# fit on the whole dressing: 20,000 samples over every object's surface (area-weighted), and the share within 10 cm for each kind
names = sorted(DR); V0, F0 = joined([DR[n] for n in names]); fk = np.concatenate([[KIND[n]] * len(DR[n][1]) for n in names])
A_, B_, C_ = V0[F0[:, 0]], V0[F0[:, 1]], V0[F0[:, 2]]; area = 0.5 * np.linalg.norm(np.cross(B_ - A_, C_ - A_), axis=1); rng = np.random.default_rng(1)
k = rng.choice(len(F0), 20000, p=area / area.sum()); u, v = rng.random(20000), rng.random(20000); f = u + v > 1; u[f], v[f] = 1 - u[f], 1 - v[f]
S = A_[k] + (B_[k] - A_[k]) * u[:, None] + (C_[k] - A_[k]) * v[:, None]; d = np.array([CB.find_nearest(Vector(s_))[3] for s_ in S]); ks = fk[k]
by_kind = {}
for kd in sorted(set(KIND.values())):
    m_ = ks == kd; objs_ = of(kd)
    by_kind[kd] = {'objects': len(objs_), 'render_tris': int(sum(len(DR[n][1]) for n in objs_)), 'area_share': round(float(area[fk == kd].sum() / area.sum()), 4),
                   'collision_tris': OLD['pieces']['P01-DRESSING']['by_kind'][kd]['collision_tris'] if keep('P01-DRESSING') else int(sum(len(F) for _, F in parts[kd])), 'samples': int(m_.sum()), 'within_0_10_m': round(float((d[m_] <= FIT_M).mean()), 4) if m_.any() else None,
                   'shape': {'husk': 'simplified like the pieces, sealed', 'clay post': 'its own box', 'wire frame': 'one blocking slab, floor to top strand, strands and pegs inside',
                             'candle': 'an upright box per stub, taking in its flame', 'fungus': 'a convex hull per cap, simplified to 32 triangles',
                             'roots': f'a closed skin 4 cm outside the strands, simplified to {r_t} triangles', 'other': 'simplified like the pieces'}.get(kd, '')}
bpy.ops.object.select_all(action='DESELECT'); c.select_set(True); bpy.context.view_layer.objects.active = c
if not keep('P01-DRESSING'): bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, 'P01-DRESSING_COL.glb'), use_selection=True, export_format='GLB', export_materials='NONE', export_texcoords=False, export_normals=False, export_apply=True)
Vf, Ff, _ = read_glb(os.path.join(OUT, 'P01-DRESSING_COL.glb')); assert len(Ff) == len(F2), f'P01-DRESSING: the file holds {len(Ff)} triangles, the mesh built has {len(F2)}'
report['pieces']['P01-DRESSING'] = {'render_tris': int(len(F0)), 'collision_tris': int(len(Ff)), 'file_vertices': int(len(Vf)), 'method': 'per kind (see by_kind)',
                                    'within_0_10_m': round(float((d <= FIT_M).mean()), 4), 'distance_m_p50_p95_max': [round(float(np.percentile(d, 50)), 3), round(float(np.percentile(d, 95)), 3), round(float(d.max()), 3)],
                                    'covers': f'every object of the dressing ({len(DR)}); the fit is measured on the whole piece', 'by_kind': by_kind, 'topology': mesh_stats(V2, F2)}
# 2. walking: the walk grid from collision against the render walk grid (both without the roof and the dressing, as walk_grid.json)
G = json.load(open(os.path.join(KIT, 'walk_grid.json'))); HR = np.array([np.nan if v is None else v for v in G['h']]).reshape(G['ny'], G['nx'])
HC = walk_grid(bvh([c for pid, c in coll.items() if pid not in ('P01-ROOF', 'P01-DRESSING')]), G['x0'], G['y0'], G['cell'], G['nx'], G['ny'])
walk = (HR < 1.6) & ~np.isnan(HR); dd = np.abs(HC - HR)[walk]; ok = (dd <= WALK_M) & ~np.isnan(dd)
newly_blocked = int((walk & ~((HC < 1.6) & ~np.isnan(HC))).sum()); newly_open = int((~walk & (HC < 1.6) & ~np.isnan(HC)).sum())
# the cells a player can reach: the scorecard's rule (flood from the heap at x 12, y 12 on the render walk grid, steps up under 0.55 m);
# the rest of the 'walkable' cells lie outside the room's walls at the grid's edge, below the floor, where nobody can stand
from collections import deque
c_ = G['cell']; seen = np.zeros_like(walk); q_ = deque([(int(12.0 / c_), int(12.0 / c_))]); seen[q_[0]] = True
while q_:
    j_, i_ = q_.popleft()
    for dj, di in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        a_, b_ = j_ + dj, i_ + di
        if 0 <= a_ < HR.shape[0] and 0 <= b_ < HR.shape[1] and walk[a_, b_] and not seen[a_, b_] and HR[a_, b_] - HR[j_, i_] < 0.55: seen[a_, b_] = True; q_.append((a_, b_))
okr = (np.abs(HC - HR) <= WALK_M)[seen]
report['walking'] = {'reachable_cells': int(seen.sum()), 'reachable_within_5_cm': round(float(okr.mean()), 4), 'reachable_cells_off': int((~okr).sum()),
                     'walkable_cells': int(walk.sum()), 'within_5_cm': round(float(ok.mean()), 4), 'height_diff_m_p50_p98_max': [round(float(np.nanpercentile(dd, q)), 3) for q in (50, 98, 100)],
                     'cells_walkable_on_render_but_not_on_collision': newly_blocked, 'cells_walkable_on_collision_but_not_on_render': newly_open}
report['rule'] = {'max_tris': MAX_TRIS, 'surface_fit_m': FIT_M, 'walk_m': WALK_M, 'method': f'render mesh welded at texture seams ({WELD_M * 1000:g} mm), holes of up to {HOLE_EDGES} edges closed, then MeshLab quadric edge collapse with up-facing surfaces from the floor to 2 m weighted {W_WALK:g}x and wall feet below 2.2 m {W_FEET:g}x; then null, collapsed and fin triangles removed and the small holes closed; then sealed (no edge shared by three or more triangles, faces turned to agree across every edge, twisted folds taken out, every open loop capped, each closed part facing out); positions only, shared vertices, no normals, UVs or materials. The dressing: every object covered, each kind with its own shape (by_kind)'}
report['all_within_budget'] = all(v['collision_tris'] <= MAX_TRIS for v in report['pieces'].values())
report['surface_fit_pass'] = all(v['within_0_10_m'] >= 0.95 for v in report['pieces'].values())
report['walking_pass'] = report['walking']['reachable_within_5_cm'] >= 0.98   # on the cells a player can reach; all grid cells under 1.6 m are reported too
if MEASURE_ONLY: report['measured_again'] = {'collision_built': OLD.get('measured_again', {}).get('collision_built') or 'road step 2, from the pieces as exported then (about 30,000 triangles each)', 'measured_against': 'the render pieces as they are now (kit/P01-*.glb)'}
if REBUILD and not MEASURE_ONLY:
    report['rebuilt'] = {'pieces': REBUILD, 'from': 'the render pieces as they are now (kit/P01-*.glb, full density)',
                         'kept_as_they_were_and_measured_again': sorted(p_ for p_ in report['pieces'] if p_ not in REBUILD),
                         'the_kept_were_built': (OLD.get('rebuilt', {}).get('the_kept_were_built') or OLD.get('measured_again', {}).get('collision_built') or 'road step 2'),
                         'earlier_rebuilds': OLD.get('rebuilt_history', [])}
    report['rebuilt_history'] = OLD.get('rebuilt_history', []) + [{'pieces': REBUILD, 'kept': report['rebuilt']['kept_as_they_were_and_measured_again']}]
json.dump(report, open(os.path.join(OUT, 'report.json'), 'w'), indent=1)
np.save(os.path.join(OUT, 'walk_grid_from_collision.npy'), HC)
print('[collision] walking', report['walking'], '| budget', report['all_within_budget'], '| fit', report['surface_fit_pass'], '| walk', report['walking_pass'])
