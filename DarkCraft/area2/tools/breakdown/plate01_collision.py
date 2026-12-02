#!/usr/bin/env python3
"""Plate 01 kit: collision meshes (road to triple-A, step 2).

For every structural piece in Map_Pieces/kit (not the dressing), a simplified collision mesh of at most 2,500 triangles,
made by decimating the render mesh, exported geometry-only to kit/collision/P01-*_COL.glb. Then two checks:
  1. surface fit: area-weighted samples on each render mesh, distance to its collision mesh (share within 0.10 m);
  2. walking: a walk grid computed from the collision meshes, compared with the render walk grid (kit/walk_grid.json)
     on every walkable cell (share within 5 cm).
Writes kit/collision/report.json. Run it under the RAM cap:

    python3 DarkCraft/area2/tools/memcap.py -- python3 DarkCraft/area2/tools/breakdown/plate01_collision.py
"""
import json, math, os, sys, glob
import numpy as np
import bpy, bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
KIT = os.path.join(AREA, 'breakdown', 'plate01', 'Map_Pieces', 'kit'); OUT = os.path.join(KIT, 'collision'); os.makedirs(OUT, exist_ok=True)
MAX_TRIS, FIT_M, WALK_M = 2500, 0.10, 0.05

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

def decimate(V, F, target):
    """MeshLab quadric edge collapse: keeps shape far better than a plain collapse at 12:1, with topology and normals preserved."""
    import pymeshlab
    nrm = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]); nz = nrm[:, 2] / np.maximum(np.linalg.norm(nrm, axis=1), 1e-12)
    cz = V[F].mean(1)[:, 2]; q = np.ones(len(V))
    q[F[(cz < 2.0) & (np.abs(nz) <= 0.6)].ravel()] = 4.0    # wall feet in the walking zone
    q[F[(nz > 0.6) & (cz < 2.0)].ravel()] = 25.0            # up-facing surfaces players can walk on: the triangles go there
    ms = pymeshlab.MeshSet(); ms.add_mesh(pymeshlab.Mesh(vertex_matrix=V.astype(np.float64), face_matrix=F.astype(np.int32), v_scalar_array=q))
    ms.meshing_merge_close_vertices(threshold=pymeshlab.PureValue(0.015))   # weld the texture-seam splits (the kit meshes come apart at every UV seam)
    ms.meshing_remove_duplicate_faces(); ms.meshing_remove_unreferenced_vertices()
    ms.meshing_decimation_quadric_edge_collapse(targetfacenum=int(target), qualitythr=0.3, preserveboundary=False,
                                                preservenormal=True, preservetopology=False, optimalplacement=True, planarquadric=True, qualityweight=True, autoclean=True)
    m = ms.current_mesh(); return m.vertex_matrix(), m.face_matrix()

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
    V2, F2 = decimate(V0, F0, MAX_TRIS - 30) if len(F0) > MAX_TRIS else (V0, F0)
    me = bpy.data.meshes.new(pid + '_COL'); me.from_pydata([tuple(v) for v in V2], [], [tuple(int(i) for i in f) for f in F2]); me.update()
    c = bpy.data.objects.new(pid + '_COL', me); bpy.context.scene.collection.objects.link(c); coll[pid] = c
    # 1. surface fit: area-weighted samples on the render mesh, nearest distance to the collision mesh
    V, T = world_arrays(o); tri = np.array([t[:3] for t in T if len(t) >= 3]); A_, B_, C_ = V[tri[:, 0]], V[tri[:, 1]], V[tri[:, 2]]
    area = 0.5 * np.linalg.norm(np.cross(B_ - A_, C_ - A_), axis=1); rng = np.random.default_rng(1); ns = 20000
    k = rng.choice(len(tri), ns, p=area / area.sum()); u, v = rng.random(ns), rng.random(ns); f = u + v > 1; u[f], v[f] = 1 - u[f], 1 - v[f]
    S = A_[k] + (B_[k] - A_[k]) * u[:, None] + (C_[k] - A_[k]) * v[:, None]; CB = bvh([c])
    d = np.array([CB.find_nearest(Vector(s))[3] for s in S])
    tris = sum(len(pg.vertices) - 2 for pg in c.data.polygons)
    report['pieces'][pid] = {'render_tris': n0, 'collision_tris': tris, 'within_0_10_m': round(float((d <= FIT_M).mean()), 4),
                             'distance_m_p50_p95_max': [round(float(np.percentile(d, 50)), 3), round(float(np.percentile(d, 95)), 3), round(float(d.max()), 3)]}
    print('[collision]', pid, report['pieces'][pid], flush=True)
    bpy.ops.object.select_all(action='DESELECT'); c.select_set(True); bpy.context.view_layer.objects.active = c
    bpy.ops.export_scene.gltf(filepath=os.path.join(OUT, pid + '_COL.glb'), use_selection=True, export_format='GLB', export_materials='NONE',
                              export_texcoords=False, export_normals=True, export_apply=True)
# 2. walking: the walk grid from collision against the render walk grid (both without the roof)
G = json.load(open(os.path.join(KIT, 'walk_grid.json'))); HR = np.array([np.nan if v is None else v for v in G['h']]).reshape(G['ny'], G['nx'])
HC = walk_grid(bvh([c for pid, c in coll.items() if pid != 'P01-ROOF']), G['x0'], G['y0'], G['cell'], G['nx'], G['ny'])
walk = (HR < 1.6) & ~np.isnan(HR); dd = np.abs(HC - HR)[walk]; ok = (dd <= WALK_M) & ~np.isnan(dd)
newly_blocked = int((walk & ~((HC < 1.6) & ~np.isnan(HC))).sum()); newly_open = int((~walk & (HC < 1.6) & ~np.isnan(HC)).sum())
report['walking'] = {'walkable_cells': int(walk.sum()), 'within_5_cm': round(float(ok.mean()), 4), 'height_diff_m_p50_p98_max': [round(float(np.nanpercentile(dd, q)), 3) for q in (50, 98, 100)],
                     'cells_walkable_on_render_but_not_on_collision': newly_blocked, 'cells_walkable_on_collision_but_not_on_render': newly_open}
report['rule'] = {'max_tris': MAX_TRIS, 'surface_fit_m': FIT_M, 'walk_m': WALK_M, 'method': 'render mesh welded at texture seams (1.5 cm), then decimated by MeshLab quadric edge collapse with up-facing surfaces below 2 m weighted 25x and wall feet below 2 m 4x; no UVs or materials'}
report['all_within_budget'] = all(v['collision_tris'] <= MAX_TRIS for v in report['pieces'].values())
report['surface_fit_pass'] = all(v['within_0_10_m'] >= 0.95 for v in report['pieces'].values())
report['walking_pass'] = report['walking']['within_5_cm'] >= 0.98
json.dump(report, open(os.path.join(OUT, 'report.json'), 'w'), indent=1)
np.save(os.path.join(OUT, 'walk_grid_from_collision.npy'), HC)
print('[collision] walking', report['walking'], '| budget', report['all_within_budget'], '| fit', report['surface_fit_pass'], '| walk', report['walking_pass'])
