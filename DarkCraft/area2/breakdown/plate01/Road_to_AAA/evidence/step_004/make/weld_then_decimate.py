#!/usr/bin/env python3
"""Road step 4: why the 30k kit had pinholes, and what welding first does. One Tripo source (P01-N's), imported the way the kit
builder imports it, decimated to 30,000 triangles the way the builder did before road step 3: once as it was (split along its UV
seams), once welded first (the builder's --budget path since step 4). Both are exported to OUT_DIR and checked for open edges with
plate01_kit_watertight.py. Blender as a Python module (bpy).
    python3 weld_then_decimate.py OUT_DIR
"""
import json, os, sys
import bpy, bmesh
REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), *(['..'] * 8)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT
MPD = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Map_Pieces')
SRC = os.path.join(MPD, json.load(open(os.path.join(MPD, 'kit', 'kit.json')))['pieces']['P01-N']['source_glb'])
out = sys.argv[1]; os.makedirs(out, exist_ok=True); rep = {'source': os.path.relpath(SRC, REPO), 'budget': 30000}
for tag, weld in (('as_before', False), ('welded_first', True)):
    bpy.ops.wm.read_factory_settings(use_empty=True); bpy.ops.import_scene.gltf(filepath=SRC)
    o = [x for x in bpy.data.objects if x.type == 'MESH'][0]; bpy.context.view_layer.objects.active = o; o.select_set(True)
    n0 = sum(len(p.vertices) - 2 for p in o.data.polygons); v0 = len(o.data.vertices)
    if weld:
        bm = bmesh.new(); bm.from_mesh(o.data); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-6); bm.to_mesh(o.data); bm.free(); o.data.update()
    v1 = len(o.data.vertices); dm = o.modifiers.new('budget', 'DECIMATE'); dm.ratio = 30000 / n0; bpy.ops.object.modifier_apply(modifier=dm.name)
    d = os.path.join(out, tag); os.makedirs(d, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=os.path.join(d, 'P01-N.glb'), use_selection=True, export_format='GLB', export_image_format='NONE', export_apply=True)
    r = WT.check(d)['pieces']['P01-N']; r.update({'source_triangles': n0, 'blender_vertices_imported': v0, 'blender_vertices_after_weld': v1}); rep[tag] = r
    print(tag, {k: r[k] for k in ('source_triangles', 'blender_vertices_imported', 'blender_vertices_after_weld', 'triangles', 'open_edges', 'non_manifold_edges', 'winding_flips', 'closed')}, flush=True)
json.dump(rep, open(os.path.join(out, 'weld_then_decimate.json'), 'w'), indent=1)
