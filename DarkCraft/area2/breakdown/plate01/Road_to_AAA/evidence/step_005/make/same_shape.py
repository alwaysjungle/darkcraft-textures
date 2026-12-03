#!/usr/bin/env python3
"""Road step 5: the re-export changed the shading only. For every mesh of every kit GLB, before (the kit as step 4 left it) and after:
  shape     every triangle as its three corners, each corner its bit-identical float32 position and UV (TEXCOORD_0), the triangle
            turned to start at its smallest corner (winding kept); the sorted lists must be equal: same positions, same triangles,
            same winding, same UVs;
  textures  every image's bytes (SHA-1);
  attributes  which vertex attributes each primitive carries (the step adds TANGENT).
The dressing's coded props (candle stubs, flames, fungus caps, brass pegs and wires, clay posts) are reshaped by this step's
try 2 (rims rounded, fungus caps remade, the flames' node scale moved into the mesh): they are listed apart as 'coded props'
(by the names of the nodes that draw them) and measured in props_shading.py; every other mesh must keep its shape.
    python3 same_shape.py BEFORE_KIT_DIR AFTER_KIT_DIR OUT.json
"""
import glob, hashlib, json, os, re, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_kit_watertight as WT

def corners(J, BIN, pr):
    P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float32); U = WT._acc(J, BIN, pr['attributes']['TEXCOORD_0']).astype(np.float32) if 'TEXCOORD_0' in pr['attributes'] else np.zeros((len(P), 2), np.float32)
    F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3) if 'indices' in pr else np.arange(len(P)).reshape(-1, 3)
    C = np.ascontiguousarray(np.hstack([P, U])).view(np.dtype((np.void, 20))).ravel()   # one 20-byte key per vertex: position and UV
    _, cid = np.unique(C, return_inverse=True); T = cid.ravel()[F]
    r = np.argmin(T, axis=1); T = np.stack([T[np.arange(len(T)), (r + k) % 3] for k in range(3)], 1)   # start at the smallest corner, winding kept
    keys = np.unique(C)   # the corner keys, sorted: compare triangles by their corners' bytes, not by index
    return keys, T[np.lexsort(T.T[::-1])]

def mesh_list(path):
    J, BIN = WT._glb(path); out = {}
    users = {}   # mesh index -> the names of the nodes that draw it (the objects' names: 'C1 candle stub.003')
    for nd in J['nodes']:
        if 'mesh' in nd: users.setdefault(nd['mesh'], []).append(nd.get('name', ''))
    for mi, m in enumerate(J['meshes']):
        for k, pr in enumerate(m['primitives']):
            keys, T = corners(J, BIN, pr); out[f"{m.get('name', mi)} #{k}"] = {'keys': keys, 'T': T, 'attributes': sorted(pr['attributes']), 'nodes': sorted(users.get(mi, []))}
    imgs = []
    for im in J.get('images', []):
        bv = J['bufferViews'][im['bufferView']]; o = bv.get('byteOffset', 0); imgs.append(hashlib.sha1(BIN[o:o + bv['byteLength']]).hexdigest())
    return out, imgs

PROP = re.compile(r'\S+ (candle stub|flame|amber fungus cap|brass peg|brass wire|clay post)(\.\d+)?$')   # the coded props' node names ('C1 candle stub.003')

def main(before, after, dest):
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'files': {}}
    for p in sorted(glob.glob(os.path.join(before, 'P01-*.glb'))):
        f = os.path.basename(p); A, ia = mesh_list(p); B, ib = mesh_list(os.path.join(after, f)); meshes = {}
        for name in sorted(set(A) | set(B)):
            a, b = A.get(name), B.get(name)
            same = a is not None and b is not None and len(a['keys']) == len(b['keys']) and bool((a['keys'] == b['keys']).all()) and a['T'].shape == b['T'].shape and bool((a['T'] == b['T']).all())
            meshes[name] = {'same_triangles_positions_uvs': same, 'triangles': int(len(a['T'])) if a else None, 'attributes_before': a['attributes'] if a else None, 'attributes_after': b['attributes'] if b else None,
                            'nodes': sorted(set((a or {}).get('nodes', [])) | set((b or {}).get('nodes', [])))}
        for name, m in meshes.items(): m['coded_prop'] = any(PROP.match(n) for n in m['nodes'])   # drawn by a coded prop's node
        rep['files'][f] = {'meshes': len(meshes), 'meshes_with_the_same_shape': sum(m['same_triangles_positions_uvs'] for m in meshes.values()),
                           'coded_props': sum(m['coded_prop'] for m in meshes.values()),
                           'other_meshes_with_the_same_shape': sum(m['same_triangles_positions_uvs'] for m in meshes.values() if not m['coded_prop']),
                           'images': len(ia), 'images_identical': sum(x == y for x, y in zip(ia, ib)) if len(ia) == len(ib) else 0,
                           'attributes_added': sorted({x for m in meshes.values() if m['attributes_after'] for x in m['attributes_after']} - {x for m in meshes.values() if m['attributes_before'] for x in m['attributes_before']}),
                           'bytes_before': os.path.getsize(p), 'bytes_after': os.path.getsize(os.path.join(after, f)), 'detail': meshes}
        print(f, {k: v for k, v in rep['files'][f].items() if k != 'detail'})
    rep['all_same_shape'] = all(v['meshes'] == v['meshes_with_the_same_shape'] for v in rep['files'].values())
    rep['all_same_shape_but_the_coded_props'] = all(v['meshes'] - v['coded_props'] == v['other_meshes_with_the_same_shape'] for v in rep['files'].values())
    rep['all_images_identical'] = all(v['images'] == v['images_identical'] for v in rep['files'].values())
    json.dump(rep, open(dest, 'w'), indent=1); print('all same shape:', rep['all_same_shape'], '| all but the coded props:', rep['all_same_shape_but_the_coded_props'], '| all images identical:', rep['all_images_identical'])

if __name__ == '__main__': main(*sys.argv[1:4])
