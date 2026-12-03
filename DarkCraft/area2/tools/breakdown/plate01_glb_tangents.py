#!/usr/bin/env python3
"""Plate 01 (road step 5): make every exported tangent perpendicular to its vertex normal, in place in a GLB (pure numpy).

The glTF exporter's tangents come from MikkTSpace, which builds each one from its triangles' texture directions and makes it
perpendicular to the vertex normal. Where every triangle round a vertex has zero area in UV (its three UVs on one line or on one
point) there is no texture direction, and the exporter writes a tangent that is not perpendicular to the normal, up to almost
parallel to it (5 to 35 vertices on each wall piece, none on the roof, floor or husk). A renderer that builds the normal-map
frame from the vertex tangent gets a collapsed frame there: the bitangent (normal x tangent) goes to zero. Here every tangent t
of a vertex with normal n becomes t - n (n . t), normalized; where that is (near) zero, the unit vector perpendicular to n
nearest the coordinate axis least aligned with n (the texture has no direction there to follow). The handedness w is kept
(set to 1 if it is neither 1 nor -1). Tangents already perpendicular to their normals are left as they are, bit for bit.

    python3 plate01_glb_tangents.py GLB...          report only
    python3 plate01_glb_tangents.py --fix GLB...    rewrite the tangents in place
"""
import json, struct, sys
import numpy as np

TOL = 1e-3   # |t . n| above this counts as not perpendicular (MikkTSpace's own frames are within about 1e-4 after float32 rounding)

def _view(J, i):
    a = J['accessors'][i]; bv = J['bufferViews'][a['bufferView']]; k = {'VEC3': 3, 'VEC4': 4}[a['type']]
    assert a['componentType'] == 5126 and 'sparse' not in a and not a.get('normalized', False), 'float32 accessors only'
    return bv.get('byteOffset', 0) + a.get('byteOffset', 0), bv.get('byteStride', 0) or 4 * k, a['count'], k

def _read(J, arr, bin0, i):   # any accessor (indices, UVs) as a (count, k) array
    a = J['accessors'][i]; bv = J['bufferViews'][a['bufferView']]; dt = np.dtype({5121: '<u1', 5123: '<u2', 5125: '<u4', 5126: '<f4'}[a['componentType']])
    k = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}[a['type']]; start = bv.get('byteOffset', 0) + a.get('byteOffset', 0); stride = bv.get('byteStride', 0) or dt.itemsize * k
    raw = np.lib.stride_tricks.as_strided(arr[bin0 + start:], (a['count'], dt.itemsize * k), (stride, 1))
    return raw.copy().view(dt).reshape(a['count'], k)

def _rows(arr, bin0, view):   # a writable (count, 4k) byte view of one accessor's elements, honouring the stride
    start, stride, cnt, k = view
    return np.lib.stride_tricks.as_strided(arr[bin0 + start:], (cnt, 4 * k), (stride, 1))

def fix(path, write=True):
    b = bytearray(open(path, 'rb').read()); n = struct.unpack('<I', b[12:16])[0]; J = json.loads(bytes(b[20:20 + n]))
    bin0 = 20 + n + (-n) % 4 + 8; arr = np.frombuffer(b, np.uint8)
    rep = {'primitives_with_tangents': 0, 'vertices': 0, 'not_perpendicular': 0, 'of_them_on_triangles_all_with_zero_uv_area': 0, 'near_parallel': 0,
           'max_abs_dot_before': 0.0, 'max_abs_dot_after': 0.0}
    for m in J.get('meshes', []):
        for pr in m['primitives']:
            at = pr['attributes']
            if 'TANGENT' not in at or 'NORMAL' not in at: continue
            vt = _view(J, at['TANGENT']); rt = _rows(arr, bin0, vt)
            N = _rows(arr, bin0, _view(J, at['NORMAL'])).copy().view('<f4').reshape(-1, 3).astype(np.float64)
            T = rt.copy().view('<f4').reshape(-1, 4).astype(np.float64)
            N /= np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-30)
            d = (T[:, :3] * N).sum(1); bad = np.abs(d) > TOL
            rep['primitives_with_tangents'] += 1; rep['vertices'] += len(T); rep['not_perpendicular'] += int(bad.sum())
            rep['max_abs_dot_before'] = max(rep['max_abs_dot_before'], float(np.abs(d).max()))
            if bad.any() and 'indices' in pr and 'TEXCOORD_0' in at:   # the cause: every triangle round the vertex has zero area in UV
                F = _read(J, arr, bin0, pr['indices']).reshape(-1, 3).astype(np.int64); U = _read(J, arr, bin0, at['TEXCOORD_0']).astype(np.float64)[F]
                za = np.abs((U[:, 1, 0] - U[:, 0, 0]) * (U[:, 2, 1] - U[:, 0, 1]) - (U[:, 2, 0] - U[:, 0, 0]) * (U[:, 1, 1] - U[:, 0, 1])) < 1e-14
                nz = np.zeros(len(T), bool); nz[F[~za].ravel()] = True   # vertices used by a triangle with UV area
                rep['of_them_on_triangles_all_with_zero_uv_area'] += int((bad & ~nz).sum())
            if bad.any():
                t = T[bad, :3] - N[bad] * d[bad, None]; nb = N[bad]; ln = np.linalg.norm(t, axis=1); par = ln < 1e-4
                if par.any():   # (near) parallel: the axis least aligned with n, made perpendicular to it
                    e = np.eye(3)[np.argmin(np.abs(nb[par]), axis=1)]; t[par] = e - nb[par] * (nb[par] * e).sum(1, keepdims=True); ln[par] = np.linalg.norm(t[par], axis=1)
                rep['near_parallel'] += int(par.sum())
                T[bad, :3] = t / ln[:, None]; w = T[bad, 3]; T[bad, 3] = np.where(np.isin(w, (-1.0, 1.0)), w, 1.0)
                new = T[bad].astype('<f4')
                if write: rt[np.flatnonzero(bad)] = new.view(np.uint8).reshape(-1, 16)
            dd = np.abs((T[:, :3] * N).sum(1)); rep['max_abs_dot_after'] = max(rep['max_abs_dot_after'], float(dd.max()))
    rep['max_abs_dot_before'] = round(rep['max_abs_dot_before'], 5); rep['max_abs_dot_after'] = round(rep['max_abs_dot_after'], 5)
    if write and rep['not_perpendicular']: open(path, 'wb').write(bytes(b))
    return rep

if __name__ == '__main__':
    w = '--fix' in sys.argv
    for p in [a for a in sys.argv[1:] if a != '--fix']: print(p, fix(p, write=w))
