"""Road step 9: did this step turn any roof triangle over, or fold the roof's surface, where a view can see it?

The roof's triangles keep their file order through the step (checked here: the same count, and the same TEXCOORD_0 at every corner), so
each triangle of the roof after is compared with itself before:
  - turned over by this step: its normal after points against its normal before (more than 90 degrees apart);
  - turned against its neighbours (a fold in the surface, whatever the step's motion): the mean of the dot products of its unit normal
    with those of the triangles sharing an edge with it is below 0. Counted in both kits; the ones new after this step are those that
    were not so before.
The roof is single-sided in the viewer, so a turned-over or folded triangle seen from behind would show what is behind it. Every one of
them (turned over by this step, and every triangle turned against its neighbours after) is tested from every audit view (the 144 of
shots.json) and from the plate camera: 7 points on it (the centroid, and the corners and edge midpoints pulled 15% toward it); a point
is seen when it is in the frame and the first surface of the kit after along the ray from the camera to it, from the viewer's near
plane on (0.05 m along the view axis, which the viewer clips; the plate camera's ray from the camera itself), is within 3 mm of it; and
seen from behind when the camera is on its back side. For each one seen from behind in one of the 144 views, a ray goes through every
pixel of that view whose centre is in the triangle's screen box (1 px margin), from the near plane, and what each ray meets first is
counted: the triangle itself, and any roof triangle seen from behind (which the viewer leaves undrawn).
The builder's own records are copied beside: the draw's (rule 8, kit.json rim_bent_onto['P01-NE']: turned over after its solve and
after its unfold) and each S-bend's measure (folded and turned-over triangles, in the room), before and after.
    python3 folds_seen9.py KIT_BEFORE KIT_AFTER OUT.json"""
import json, math, os, sys, importlib.util
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7))); BD = os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'); sys.path.insert(0, BD)
import plate01_roof_bend as RB, plate01_kit_watertight as WT, plate01_normal_breaks as NB, plate01_pinhole_trace as T
import bpy  # noqa
from mathutils import Vector
from mathutils.bvhtree import BVHTree
AUD = os.path.join(REPO, 'DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit')


def load(path, uv=False):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Fs, Us, off = [], [], [], 0
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            if pr.get('mode', 4) != 4: continue
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
            M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Fs.append(F + off); off += len(P)
            if uv: Us.append(WT._acc(J, BIN, pr['attributes']['TEXCOORD_0']).astype(np.float64))
    return (np.vstack(Ps), np.vstack(Fs)) + ((np.vstack(Us),) if uv else ())


def against(V, F):
    """Per triangle: the mean dot product of its unit normal with its edge neighbours' (nan with none), and its unit normal."""
    m = np.cross(V[F[:, 1]] - V[F[:, 0]], V[F[:, 2]] - V[F[:, 0]]); N = m / np.maximum(np.linalg.norm(m, axis=1, keepdims=True), 1e-15)
    q = np.round(V / 1e-5).astype(np.int64); _, inv = np.unique(q, axis=0, return_inverse=True); W = inv.ravel()[F]   # by position (UV seams split vertices)
    E2 = np.sort(np.r_[W[:, [0, 1]], W[:, [1, 2]], W[:, [2, 0]]], axis=1); T3 = np.tile(np.arange(len(F)), 3)
    key = E2[:, 0].astype(np.int64) * (W.max() + 2) + E2[:, 1]; o_ = np.argsort(key, kind='stable'); ks, ts = key[o_], T3[o_]
    same = ks[1:] == ks[:-1]; ta, tb = ts[:-1][same], ts[1:][same]; d = (N[ta] * N[tb]).sum(1)
    s, c = np.zeros(len(F)), np.zeros(len(F))
    for x_ in (ta, tb): np.add.at(s, x_, d); np.add.at(c, x_, 1)
    return np.where(c > 0, s / np.maximum(c, 1), np.nan), N


def main():
    kb, ka, dest = sys.argv[1:4]
    V0, F0, U0 = load(os.path.join(kb, 'P01-ROOF.glb'), True); V1, F1, U1 = load(os.path.join(ka, 'P01-ROOF.glb'), True)
    assert len(F0) == len(F1), (len(F0), len(F1))
    uv_same = float(np.abs(U0[F0] - U1[F1]).max())
    a0, N0 = against(V0, F0); a1, N1 = against(V1, F1); cos = (N0 * N1).sum(1)
    turned = cos < 0; fold1 = a1 < 0; fold0 = a0 < 0; new_fold = fold1 & ~fold0
    cen = V1[F1].mean(1); inside = RB._room_inside(cen[:, :2])
    reg = lambda m: {'triangles': int(m.sum()), 'within_0_6_m_of_the_outline_or_inside': int((m & (inside > -0.6)).sum()),
                     'centroids_x_y_z_min_max': [np.round(cen[m].min(0), 2).tolist(), np.round(cen[m].max(0), 2).tolist()] if m.any() else None}
    moved = np.any(np.abs(V1[F1] - V0[F0]).max(2) > 1e-4, 1)
    sel = np.where(turned | fold1)[0]; TR = V1[F1[sel]]; c3 = TR.mean(1); NRM = N1[sel]; n = len(sel)
    # the kit after, every GLB
    P_, F_, off = [], [], 0; fr = {}; nfc = 0
    for f in sorted(os.listdir(ka)):
        if f.startswith('P01-') and f.endswith('.glb'):
            V, F = load(os.path.join(ka, f)); P_.append(V); F_.append(F + off); off += len(V); fr[f[:-4]] = (nfc, nfc + len(F)); nfc += len(F)
    P, F = np.vstack(P_), np.vstack(F_); B = BVHTree.FromPolygons([tuple(p) for p in P], F.tolist()); FN = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])
    k = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [.5, .5, 0], [0, .5, .5], [.5, 0, .5]], float)
    S = np.concatenate([c3[:, None], 0.85 * np.einsum('kc,ncd->nkd', k, TR) + 0.15 * c3[:, None]], 1)
    shots = json.load(open(os.path.join(AUD, 'shots.json'))); seen, behind = {}, {}; cnt = {'points_in_frame': 0}

    def test(name, o, inframe, f=None):
        for i in range(n):
            for q in S[i]:
                if not inframe(q): continue
                cnt['points_in_frame'] += 1; v = q - o; L = float(np.linalg.norm(v)); u = v / L; s0 = T.NEAR / max(float(u @ f), 1e-6) if f is not None else 0.0
                h = B.ray_cast(Vector(o + u * s0), Vector(u), L - s0 + 0.01)
                if h[0] is not None and h[3] >= L - s0 - 0.003:
                    seen.setdefault(name, set()).add(i)
                    if float(np.dot(NRM[i], o - q)) <= 0: behind.setdefault(name, set()).add(i)
    CAMS = {}
    for s in shots:
        cam = T.camera(s['pos'], s['at']); CAMS[s['id']] = cam
        def inf(q, cam=cam):
            sx, sy, z = T.screen(cam, q[None]); return bool(z[0] > T.NEAR and 0 <= sx[0] < T.W and 0 <= sy[0] < T.H)
        test(s['id'], np.array(cam['pos'], float), inf, np.asarray(cam['f'], float))
    spec = importlib.util.spec_from_file_location('cam', os.path.join(BD, 'cam.py') if os.path.exists(os.path.join(BD, 'cam.py')) else os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'cam.py'))
    CAM = importlib.util.module_from_spec(spec); spec.loader.exec_module(CAM)
    MC = json.load(open(os.path.join(REPO, 'DarkCraft/area2/breakdown/plate01/Build/Source/data/matched_camera.json'))); bp = CAM.blender_params(MC)
    cols = [np.array(c_[:3], float) for c_ in bp['matrix_cols']]; C = cols[3].copy(); C[2] += 60.0; R = np.stack(cols[:3], 1); PW, PH = 344, 192

    def inplate(q):
        v = R.T @ (q - C)
        if v[2] >= -0.05: return False
        xn = v[0] / -v[2] * bp['lens'] / 36.0 - bp['shift_x']; yn = v[1] / -v[2] * bp['lens'] / 36.0 - bp['shift_y']
        px = (xn + 0.5) * PW - 0.5; py = (0.5 - yn * PW / PH) * PH - 0.5; return bool(0 <= px < PW and 0 <= py < PH)
    test('plate_camera', C, inplate)
    r0 = fr['P01-ROOF'][0]

    def pix(v, i):
        if v not in CAMS: return {'pixels_in_its_screen_box': None}
        cam = CAMS[v]; sx, sy, _ = T.screen(cam, TR[i])
        x0, x1 = max(int(np.floor(sx.min())) - 1, 0), min(int(np.ceil(sx.max())) + 1, T.W - 1); y0, y1 = max(int(np.floor(sy.min())) - 1, 0), min(int(np.ceil(sy.max())) + 1, T.H - 1)
        qx, qy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1)); D = T.rays(cam, qx.ravel(), qy.ravel()); o = np.asarray(cam['pos'], float); its = back_roof = 0
        for d in D:
            h = B.ray_cast(Vector(o + d * (T.NEAR / max(float(d @ cam['f']), 1e-6))), Vector(d), 200.0)
            if h[0] is None: continue
            fi = int(h[2]); its += int(fi == r0 + int(sel[i])); back_roof += int(fr['P01-ROOF'][0] <= fi < fr['P01-ROOF'][1] and float(FN[fi] @ d) > 0)
        return {'pixels_in_its_screen_box': int(len(D)), 'pixels_whose_first_surface_is_it': its, 'pixels_whose_first_surface_is_a_roof_triangle_seen_from_behind': back_roof}
    kind = lambda i: ('turned over by this step' if turned[sel[i]] else '') + (' and ' if turned[sel[i]] and fold1[sel[i]] else '') + ('turned against its neighbours' if fold1[sel[i]] else '')
    detail = [{'view': v, 'triangle': int(sel[i]), 'kind': kind(i), 'new_after_this_step': bool(turned[sel[i]] or new_fold[sel[i]]), 'centroid_x_y_z': np.round(c3[i], 2).tolist(),
               'area_cm2': round(float(np.linalg.norm(np.cross(TR[i][1] - TR[i][0], TR[i][2] - TR[i][0])) / 2 * 1e4), 2), **pix(v, i)}
              for v, s_ in sorted(behind.items()) for i in sorted(s_)]
    KA = json.load(open(os.path.join(ka, 'kit.json')))['pieces']['P01-ROOF'].get('rim_bent_onto', {}); KB = json.load(open(os.path.join(kb, 'kit.json')))['pieces']['P01-ROOF'].get('rim_bent_onto', {})
    keys = ('triangles_folded', 'triangles_folded_in_the_room', 'triangles_turned_over', 'triangles_turned_over_in_the_room')
    rec = {w: {'before': {k_: KB.get(w, {}).get('measure', {}).get(k_) for k_ in keys}, 'after': {k_: KA.get(w, {}).get('measure', {}).get(k_) for k_ in keys}} for w in ('P01-N', 'P01-S', 'P01-W')}
    dr = KA.get('P01-NE', {}); rec['P01-NE (rule 8, the draw)'] = {'after_the_solve': dr.get('after_the_solve'), 'unfold_turned_over_by_round': dr.get('unfold_turned_over_by_round'), 'after_the_unfold': dr.get('after_the_unfold')}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'roof_triangles': int(len(F1)), 'texcoord_same_at_every_corner_max_abs_diff': uv_same,
           'triangles_moved_more_than_0_1_mm': int(moved.sum()),
           'turned_over_by_this_step': reg(turned), 'turned_against_their_neighbours_before': reg(fold0), 'turned_against_their_neighbours_after': reg(fold1),
           'turned_against_their_neighbours_new_after_this_step': reg(new_fold), 'turned_against_their_neighbours_no_longer': reg(fold0 & ~fold1),
           'tested': n, 'views': len(shots) + 1, 'points_in_frame': cnt['points_in_frame'],
           'seen_from_any_view': {'turned_over_by_this_step': len({i for s_ in seen.values() for i in s_ if turned[sel[i]]}),
                                  'turned_against_their_neighbours_after': len({i for s_ in seen.values() for i in s_ if fold1[sel[i]]}),
                                  'of_them_new_after_this_step': len({i for s_ in seen.values() for i in s_ if new_fold[sel[i]]})},
           'seen_from_behind_from_any_view': {'turned_over_by_this_step': len({i for s_ in behind.values() for i in s_ if turned[sel[i]]}),
                                              'turned_against_their_neighbours_after': len({i for s_ in behind.values() for i in s_ if fold1[sel[i]]}),
                                              'of_them_new_after_this_step': len({i for s_ in behind.values() for i in s_ if new_fold[sel[i]]})},
           'views_that_see_one': {v: len(s_) for v, s_ in sorted(seen.items())}, 'views_that_see_one_from_behind': {v: len(s_) for v, s_ in sorted(behind.items())},
           'seen_from_behind_each': detail, 'the_builders_records': rec}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k_: v_ for k_, v_ in rep.items() if k_ not in ('what', 'seen_from_behind_each')})[:3000])


if __name__ == '__main__':
    main()
