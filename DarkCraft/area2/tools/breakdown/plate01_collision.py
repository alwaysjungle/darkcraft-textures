#!/usr/bin/env python3
"""Plate 01 kit: collision meshes (road to triple-A, step 2; re-run at step 92 on the final pieces).

For every structural piece in Map_Pieces/kit, a simplified collision mesh of at most 2,500 triangles, exported
geometry-only to kit/collision/P01-*_COL.glb. Each is made from the render mesh: the texture-seam splits welded (1.5 cm), holes of up
to 30 edges closed, then MeshLab quadric edge collapse with the walking surfaces (up to 53 degrees, from the floor to 2 m) and the wall
feet weighted so the triangles go where feet land. Two ways of collapsing are tried per piece, in order: the rest of the piece first
on its own and then the whole piece ('rest_first'), and the whole piece in one weighted pass ('weighted'); the first whose surface
fit clears 97% is kept.
The dressing gets one collision mesh for the props that block (the husks, clay posts, candle stubs and brass pegs); the decor that
should not block (candle flames, fungus caps, the hanging roots, the thin brass wire) has none, as in games. Then two checks:
  1. surface fit: 20,000 area-weighted samples on each render mesh, distance to its collision mesh (share within 0.10 m);
  2. walking: a walk grid computed from the collision meshes, compared with the render walk grid (kit/walk_grid.json) on the cells
     a player can reach from the spawn (the scorecard's rule), share within 5 cm; every grid cell under 1.6 m is reported as well.
Writes kit/collision/report.json and walk_grid_from_collision.npy. Run it under the RAM cap:

    python3 DarkCraft/area2/tools/memcap.py -- python3 DarkCraft/area2/tools/breakdown/plate01_collision.py
"""
import json, math, os, sys, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from plate01_collision_check import read_glb, BLOCKING_PROPS, NON_BLOCKING_DECOR   # the same GLB reader and prop list as the independent check
import numpy as np
import bpy, bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
KIT = os.path.join(AREA, 'breakdown', 'plate01', 'Map_Pieces', 'kit'); OUT = os.path.join(KIT, 'collision'); os.makedirs(OUT, exist_ok=True)
MAX_TRIS, FIT_M, WALK_M = 2500, 0.10, 0.05
W_FEET, W_WALK = float(os.environ.get('COL_FEET', '4')), float(os.environ.get('COL_WALK', '60')); WELD_M = float(os.environ.get('COL_WELD', '0.015')); HOLE_EDGES = int(os.environ.get('COL_HOLES', '30'))
MODE = os.environ.get('COL_MODE', 'auto'); CLEAN = os.environ.get('COL_CLEAN', '1') == '1'; FIT_KEEP = 0.97; WALK_SHARE = float(os.environ.get('COL_WALK_SHARE', '0.45')); FLOOR_TOP = 0.03   # the one floor's top (kit.json)
FLOOR_TOP = 0.03   # the one floor's top (kit.json)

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

def decimate(V, F, target, floor_piece=False, mode=None):
    mode = mode or MODE
    """MeshLab quadric edge collapse, after welding the texture-seam splits and closing pinholes, with quadric weights that send the
    triangles to the walking surfaces (up to 53 degrees, from the one floor to 2 m) and the wall feet below 2.2 m."""
    import pymeshlab
    ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=V.astype(np.float64), face_matrix=F.astype(np.int32)))
    ms.meshing_merge_close_vertices(threshold=pymeshlab.PureValue(WELD_M))   # weld the texture-seam splits (the kit meshes come apart at every UV seam)
    ms.meshing_remove_duplicate_faces(); ms.meshing_remove_unreferenced_vertices()
    if HOLE_EDGES:
        try: ms.meshing_repair_non_manifold_edges(); ms.meshing_close_holes(maxholesize=HOLE_EDGES, newfaceselected=False)   # pinholes would let a player's feet or a ray through
        except Exception as e: print('[collision] hole closing skipped:', e)
    m = ms.current_mesh(); V1, F1 = m.vertex_matrix(), m.face_matrix()
    nrm = np.cross(V1[F1[:, 1]] - V1[F1[:, 0]], V1[F1[:, 2]] - V1[F1[:, 0]]); nz = nrm[:, 2] / np.maximum(np.linalg.norm(nrm, axis=1), 1e-12); cz = V1[F1].mean(1)[:, 2]
    q = np.ones(len(V1))
    q[F1[(cz >= -0.05) & (cz < 2.2) & (np.abs(nz) <= 0.6)].ravel()] = W_FEET   # wall feet and overhangs in the walking zone
    q[F1[(nz > 0.6) & (cz >= -0.05) & (cz < 2.0)].ravel()] = W_WALK           # up-facing surfaces players can walk on: the triangles go there
    walk = (nz > 0.6) & (cz >= (-0.05 if floor_piece else FLOOR_TOP + 0.005)) & (cz < 2.0)
    kw = dict(qualitythr=0.3, preservenormal=True, preservetopology=False, optimalplacement=True, planarquadric=True, autoclean=True)
    if mode == 'split':     # walking surfaces and the rest simplified as two meshes, boundaries kept, then joined
        out_v, out_f = [], []
        for sel, share in ((walk, WALK_SHARE), (~walk, 1 - WALK_SHARE)):
            if not sel.any(): continue
            ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=V1, face_matrix=F1[sel])); ms.meshing_remove_unreferenced_vertices()
            if ms.current_mesh().face_number() > target * share:
                ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target * share), preserveboundary=True, boundaryweight=2.0, qualityweight=False, **kw)
            m = ms.current_mesh(); out_f.append(m.face_matrix() + sum(len(v) for v in out_v)); out_v.append(m.vertex_matrix())
        return np.vstack(out_v), np.vstack(out_f)
    ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=V1, face_matrix=F1, v_scalar_array=q, f_scalar_array=walk.astype(float)))
    if mode == 'rest_first' and (~walk).sum() > target:   # the rest first, on its own (selected faces only), then the whole piece
        ms.compute_selection_by_condition_per_face(condselect='fq < 0.5')
        ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target), preserveboundary=False, qualityweight=False, selected=True, **kw)
        ms.set_selection_none()
    ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target), preserveboundary=False, qualityweight=bool(q.max() > q.min()), **kw)   # MeshLab rescales weights to their range: uniform weights must not be used
    if CLEAN:   # no null or collapsed triangles, no edges shared by three or more triangles (fins), and the small holes that leaves closed
        ms.meshing_remove_null_faces(); ms.meshing_remove_duplicate_faces(); ms.meshing_remove_unreferenced_vertices()
        try: ms.meshing_repair_non_manifold_edges(); ms.meshing_close_holes(maxholesize=HOLE_EDGES or 30, newfaceselected=False); ms.meshing_remove_unreferenced_vertices()
        except Exception as e: print('[collision] clean-up skipped:', e)
    m = ms.current_mesh(); V3, F3 = m.vertex_matrix(), m.face_matrix()
    a3 = 0.5 * np.linalg.norm(np.cross(V3[F3[:, 1]] - V3[F3[:, 0]], V3[F3[:, 2]] - V3[F3[:, 0]]), axis=1)
    keep = (a3 > 1e-10) & (F3[:, 0] != F3[:, 1]) & (F3[:, 1] != F3[:, 2]) & (F3[:, 2] != F3[:, 0]); return V3, F3[keep]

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
    modes = ['rest_first', 'weighted'] if MODE == 'auto' else [MODE]
    for mi, mode in enumerate(modes):
        V2, F2, tgt = V0, F0, MAX_TRIS - 30
        for _ in range(4):   # the clean-up closes holes, which adds triangles: aim lower until the piece is within budget
            if len(F0) <= MAX_TRIS: break
            V2, F2 = decimate(V0, F0, tgt, pid == 'P01-FLOOR', mode)
            if len(F2) <= MAX_TRIS: break
            tgt -= len(F2) - MAX_TRIS + 20
        me = bpy.data.meshes.new(pid + '_COL'); me.from_pydata([tuple(v) for v in V2], [], [tuple(int(i) for i in f) for f in F2]); me.update()
        c = bpy.data.objects.new(pid + '_COL', me); CB = bvh([c])
        d = np.array([CB.find_nearest(Vector(s_))[3] for s_ in S])
        if (d <= FIT_M).mean() >= FIT_KEEP or mi == len(modes) - 1: break
        bpy.data.objects.remove(c); bpy.data.meshes.remove(me)
    bpy.context.scene.collection.objects.link(c); coll[pid] = c
    tris = sum(len(pg.vertices) - 2 for pg in c.data.polygons)
    report['pieces'][pid] = {'render_tris': n0, 'collision_tris': tris, 'method': mode, 'within_0_10_m': round(float((d <= FIT_M).mean()), 4),
                             'distance_m_p50_p95_max': [round(float(np.percentile(d, 50)), 3), round(float(np.percentile(d, 95)), 3), round(float(d.max()), 3)]}
    print('[collision]', pid, report['pieces'][pid], flush=True)
    bpy.ops.object.select_all(action='DESELECT'); c.select_set(True); bpy.context.view_layer.objects.active = c
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, pid + '_COL.glb'), use_selection=True, export_format='GLB', export_materials='NONE',
                              export_texcoords=False, export_normals=False, export_apply=True)   # positions only: the file shares its vertices
    Vf, Ff, _ = read_glb(os.path.join(OUT, pid + '_COL.glb')); report['pieces'][pid].update({'collision_tris': int(len(Ff)), 'file_vertices': int(len(Vf))})   # what the file holds
# 1b. the dressing: one collision mesh for the props that block (the husks, clay posts, candle stubs and brass pegs), decimated together;
# the decor that should not block (flames, fungus caps, hanging roots, the thin brass wire) has none
before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=os.path.join(KIT, 'P01-DRESSING.glb'))
for im in list(bpy.data.images): bpy.data.images.remove(im)
props = [o for o in bpy.data.objects if o not in before and o.type == 'MESH' and any(b in o.name for b in BLOCKING_PROPS)]
def merge(objs):
    Vs, Fs = [], []
    for o in objs:
        V, T = world_arrays(o); Fs.append(np.array([[t[0], t[i], t[i + 1]] for t in T for i in range(1, len(t) - 1)]) + sum(len(v) for v in Vs)); Vs.append(V)
    return (np.vstack(Vs), np.vstack(Fs)) if Vs else (np.zeros((0, 3)), np.zeros((0, 3), int))
big = [o for o in props if len(o.data.polygons) > 1000]; small = [o for o in props if o not in big]   # the husks are simplified; the small props are low-poly already and kept whole
Vb, Fb = merge(big); Vs_, Fs_ = merge(small); V0, F0 = merge(props)
if len(Vs_):   # the small props: only their exact duplicate vertices (the texture-seam splits) are joined, so their shapes stay as they are
    _, i_, inv_ = np.unique(np.round(Vs_ / 1e-5).astype(np.int64), axis=0, return_index=True, return_inverse=True); Vs_, Fs_ = Vs_[i_], inv_.ravel()[Fs_]
    Fs_ = Fs_[(Fs_[:, 0] != Fs_[:, 1]) & (Fs_[:, 1] != Fs_[:, 2]) & (Fs_[:, 2] != Fs_[:, 0])]
V2, F2, tgt = Vb, Fb, MAX_TRIS - 30 - len(Fs_)
for _ in range(4):
    if len(Fb) + len(Fs_) <= MAX_TRIS: break
    V2, F2 = decimate(Vb, Fb, tgt, False, 'weighted')
    if len(F2) + len(Fs_) <= MAX_TRIS: break
    tgt -= len(F2) + len(Fs_) - MAX_TRIS + 20
V2, F2 = np.vstack([V2, Vs_]), np.vstack([F2, Fs_ + len(V2)])
me = bpy.data.meshes.new('P01-DRESSING_COL'); me.from_pydata([tuple(v) for v in V2], [], [tuple(int(i) for i in f) for f in F2]); me.update()
c = bpy.data.objects.new('P01-DRESSING_COL', me); bpy.context.scene.collection.objects.link(c); CB = bvh([c])
tri = F0; A_, B_, C_ = V0[tri[:, 0]], V0[tri[:, 1]], V0[tri[:, 2]]; area = 0.5 * np.linalg.norm(np.cross(B_ - A_, C_ - A_), axis=1); rng = np.random.default_rng(1)
k = rng.choice(len(tri), 20000, p=area / area.sum()); u, v = rng.random(20000), rng.random(20000); f = u + v > 1; u[f], v[f] = 1 - u[f], 1 - v[f]
S = A_[k] + (B_[k] - A_[k]) * u[:, None] + (C_[k] - A_[k]) * v[:, None]; d = np.array([CB.find_nearest(Vector(s_))[3] for s_ in S])
bpy.ops.object.select_all(action='DESELECT'); c.select_set(True); bpy.context.view_layer.objects.active = c
bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, 'P01-DRESSING_COL.glb'), use_selection=True, export_format='GLB', export_materials='NONE', export_texcoords=False, export_normals=False, export_apply=True)
Vf, Ff, _ = read_glb(os.path.join(OUT, 'P01-DRESSING_COL.glb'))
report['pieces']['P01-DRESSING'] = {'render_tris': int(len(F0)), 'collision_tris': int(len(Ff)), 'file_vertices': int(len(Vf)), 'method': 'weighted', 'within_0_10_m': round(float((d <= FIT_M).mean()), 4),
                                    'distance_m_p50_p95_max': [round(float(np.percentile(d, 50)), 3), round(float(np.percentile(d, 95)), 3), round(float(d.max()), 3)],
                                    'covers': f'{len(props)} props that block: ' + ', '.join(BLOCKING_PROPS) + ' (render_tris counts these only)', 'no_collision_by_design': ', '.join(NON_BLOCKING_DECOR)}
print('[collision] P01-DRESSING', report['pieces']['P01-DRESSING'], flush=True)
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
report['rule'] = {'max_tris': MAX_TRIS, 'surface_fit_m': FIT_M, 'walk_m': WALK_M, 'method': f'render mesh welded at texture seams ({WELD_M * 1000:g} mm), holes of up to {HOLE_EDGES} edges closed, then MeshLab quadric edge collapse with up-facing surfaces from the floor to 2 m weighted {W_WALK:g}x and wall feet below 2.2 m {W_FEET:g}x; then null, collapsed and fin triangles removed and the small holes closed; positions only, shared vertices, no normals, UVs or materials'}
report['all_within_budget'] = all(v['collision_tris'] <= MAX_TRIS for v in report['pieces'].values())
report['surface_fit_pass'] = all(v['within_0_10_m'] >= 0.95 for v in report['pieces'].values())
report['walking_pass'] = report['walking']['reachable_within_5_cm'] >= 0.98   # on the cells a player can reach; all grid cells under 1.6 m are reported too
json.dump(report, open(os.path.join(OUT, 'report.json'), 'w'), indent=1)
np.save(os.path.join(OUT, 'walk_grid_from_collision.npy'), HC)
print('[collision] walking', report['walking'], '| budget', report['all_within_budget'], '| fit', report['surface_fit_pass'], '| walk', report['walking_pass'])
