#!/usr/bin/env python3
"""Plate 01 (road step 4): is every kit mesh one closed, consistently wound surface? Pure numpy and scipy, no Blender.

For each mesh of each kit GLB (each glTF mesh once, however many nodes use it), from its raw float32 positions:
  open edges           edges with one triangle, after joining vertices whose positions are bit-identical (a crack or a hole);
  non-manifold edges   edges with three or more triangles;
  winding flips        directed edges used twice (two neighbours wound opposite ways);
  volume               signed volume in kit space (the node's transform applied): positive when the faces point out;
  near misses          pairs of distinct positions closer than 0.1 mm (vertices that should coincide but don't: hairline cracks);
  degenerate           triangles with less than 1e-12 m^2 of area;
  duplicates           vertices identical in every attribute (position, normal, UVs, colours): mergeable, harmless.

A structural piece (every P01-*.glb but the dressing) passes when it has no open edges, non-manifold edges, winding flips or near
misses and its volume is positive. In the dressing only the Tripo husk mesh is held to that; the props built in code (candles,
flames, pegs, wire, fungus caps, roots) are double-sided and reported as they are.

The kit builder (plate01_tripo_kit.py) runs this after every export, writes kit/watertight.json and stops if a piece fails.
    python3 plate01_kit_watertight.py [KIT_DIR] [OUT.json]    (exit status 1 if a piece fails)
"""
import glob, json, os, struct, sys
import numpy as np
from scipy.spatial import cKDTree

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import plate01_collision_check as C
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(HERE))))
KIT = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Map_Pieces', 'kit')

def _glb(path):
    b = open(path, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; J = json.loads(b[20:20 + n]); off = 20 + n + (-n) % 4
    blen = struct.unpack('<I', b[off:off + 4])[0]; return J, b[off + 8:off + 8 + blen]

def _acc(J, BIN, i):
    a = J['accessors'][i]; bv = J['bufferViews'][a['bufferView']]; dt = np.dtype(C.CT[a['componentType']]); k = C.NC[a['type']]
    start = bv.get('byteOffset', 0) + a.get('byteOffset', 0); stride = bv.get('byteStride', 0) or dt.itemsize * k
    raw = np.frombuffer(BIN, np.uint8, count=stride * (a['count'] - 1) + dt.itemsize * k, offset=start)
    return np.lib.stride_tricks.as_strided(raw, (a['count'], dt.itemsize * k), (stride, 1)).copy().view(dt).reshape(a['count'], k)

def mesh_report(J, BIN, prim, M):
    P = _acc(J, BIN, prim['attributes']['POSITION']).astype(np.float32)
    F = _acc(J, BIN, prim['indices']).ravel().astype(np.int64).reshape(-1, 3) if 'indices' in prim else np.arange(len(P)).reshape(-1, 3)
    _, inv = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_inverse=True); inv = inv.ravel(); G = inv[F]
    D = np.concatenate([G[:, [0, 1]], G[:, [1, 2]], G[:, [2, 0]]]); _, cnt = np.unique(np.sort(D, 1), axis=0, return_counts=True)
    _, dcnt = np.unique(D, axis=0, return_counts=True)
    Pw = P.astype(np.float64) @ M[:3, :3].T + M[:3, 3]; Pw = np.stack([Pw[:, 0], -Pw[:, 2], Pw[:, 1]], 1)   # kit space, Z up
    vol = float(np.einsum('ij,ij->i', Pw[F[:, 0]], np.cross(Pw[F[:, 1]], Pw[F[:, 2]])).sum() / 6)
    area = 0.5 * np.linalg.norm(np.cross(Pw[F[:, 1]] - Pw[F[:, 0]], Pw[F[:, 2]] - Pw[F[:, 0]]), axis=1)
    U = Pw[np.unique(inv, return_index=True)[1]]; near = len(cKDTree(U).query_pairs(1e-4, output_type='ndarray'))
    cols = [P] + [_acc(J, BIN, i).astype(np.float32).reshape(len(P), -1) for k, i in sorted(prim['attributes'].items()) if k != 'POSITION']
    A = np.ascontiguousarray(np.hstack(cols)); dup = int(len(P) - len(np.unique(A.view(np.dtype((np.void, A.shape[1] * 4))).ravel())))
    return {'triangles': int(len(F)), 'vertices': int(len(P)), 'positions': int(len(U)), 'open_edges': int((cnt == 1).sum()),
            'non_manifold_edges': int((cnt > 2).sum()), 'winding_flips': int((dcnt > 1).sum()), 'volume_m3': round(vol, 4),
            'near_misses_under_0.1mm': int(near), 'degenerate_triangles': int((area < 1e-12).sum()), 'duplicate_vertices': dup,
            'double_sided': bool((J['materials'][prim['material']] if 'material' in prim else {}).get('doubleSided', False))}

def check(kit=KIT):
    out = {'what': 'every kit mesh: open edges, non-manifold edges, winding flips, volume, near misses under 0.1 mm (see plate01_kit_watertight.py)', 'pieces': {}, 'failures': []}
    for p in sorted(glob.glob(os.path.join(kit, 'P01-*.glb'))):
        pid = os.path.basename(p)[:-4]; J, BIN = _glb(p); done = set(); meshes = {}
        def walk(ni, parent):
            nd = J['nodes'][ni]; M = parent @ C.node_matrix(nd)
            if 'mesh' in nd and nd['mesh'] not in done:
                done.add(nd['mesh'])
                for k, pr in enumerate(J['meshes'][nd['mesh']]['primitives']):
                    if pr.get('mode', 4) == 4: meshes[nd.get('name', str(ni)) + ('' if k == 0 else f' #{k}')] = mesh_report(J, BIN, pr, M)
            for c in nd.get('children', []): walk(c, M)
        for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni, np.eye(4))
        for name, r in meshes.items():
            held = pid != 'P01-DRESSING' or 'husk' in name.lower()
            r['held_to_closed'] = held
            r['closed'] = r['open_edges'] == 0 and r['non_manifold_edges'] == 0 and r['winding_flips'] == 0 and r['near_misses_under_0.1mm'] == 0 and r['volume_m3'] > 0
            if held and not r['closed']: out['failures'].append(f'{pid}: {name}')
        out['pieces'][pid] = meshes if pid == 'P01-DRESSING' else next(iter(meshes.values()))
    out['all_closed'] = not out['failures']
    return out

if __name__ == '__main__':
    kit = sys.argv[1] if len(sys.argv) > 1 else KIT; rep = check(kit)
    dest = sys.argv[2] if len(sys.argv) > 2 else os.path.join(kit, 'watertight.json'); json.dump(rep, open(dest, 'w'), indent=1)
    for pid, r in rep['pieces'].items():
        if pid != 'P01-DRESSING': print(pid, {k: v for k, v in r.items() if k not in ('double_sided', 'held_to_closed')})
        else: print(pid, {n: ('closed' if v['closed'] else f"open {v['open_edges']}") for n, v in r.items() if v['held_to_closed']}, f"and {sum(not v['held_to_closed'] for v in r.values())} double-sided props")
    print('all closed:', rep['all_closed'], rep['failures'] or ''); sys.exit(0 if rep['all_closed'] else 1)
