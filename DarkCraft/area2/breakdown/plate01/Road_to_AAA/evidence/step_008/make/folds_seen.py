"""Road step 8 (as step 7 made it): can any view see a roof triangle the bend folds over? The roof's material is single-sided, so a folded triangle (its
normal after against its normal before turned by the S at the triangle, about the wall's axis: plate01_roof_bend.measure) would show
as a see-through sliver. The bend is re-run on the kit before (plate01_roof_bend.bend_roof, as the builder runs it), the folded
triangles are found and matched in the kit after by their corners, and each is tested from every audit view (the 144 of shots.json)
and from the plate camera (the viewer's four overview presets are seen in the captures): 7 points on it (the centroid, and the
corners and edge midpoints pulled 15% toward it); a point is seen when it is in the frame and the first surface of the kit after
along the ray from the camera to it, from the viewer's near plane on (0.05 m along the view axis, which the viewer clips; the
plate camera's ray from the camera itself), is within 3 mm of it. Each folded triangle's area and its narrowest width (twice its area over
its longest edge), before and after, say whether it is a sliver.
The same test is run on the bend's turned-over triangles (plate01_roof_bend.measure's 'triangles_turned_over': moved, with the normal
after against the normal before). The S turns the surface down through 80 degrees, so a facet that already leaned more than 10 degrees
the same way turns past 90 degrees with the surface around it; that is not a fold. For each turned-over triangle: the S's turn at it
(theta, degrees), the angle between its normal after and its normal before turned by theta (under 90 degrees unless it is folded), and
the angle between its normal after and the mean normal after of the roof surface within 0.3 m of it (area-weighted). For every point
of one seen from a view, whether the camera is in front of it (its normal after toward the camera) or behind it: the viewer draws the
roof single-sided, so a triangle seen from behind would not be drawn and would show what is behind it; for each one seen from behind,
its area and its area on that view's screen (in pixels) are listed.
The same test again on the triangles that turn against their neighbours (moved, with the mean of the dot products of its unit normal
with those of the triangles sharing an edge with it under 0 after and over 0 before): a fold in the surface whatever the S's turn.
The point test takes a point as seen when the first surface along its ray is within 3 mm of it, which may be a neighbour lying over
it. So for each triangle seen from behind in one of the 144 views, a ray goes through every pixel of that view whose centre is in
the triangle's screen box (1 px margin), from the near plane, and what each ray meets first is counted: this triangle itself, and
any roof triangle seen from behind (which the viewer leaves undrawn).
    python3 folds_seen.py KIT_BEFORE KIT_AFTER WALL OUT.json"""
import json, math, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7))); BD = os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'); sys.path.insert(0, BD); sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools'))
import importlib, importlib.util; import plate01_roof_bend as RB
import plate01_kit_watertight as WT, plate01_normal_breaks as NB, plate01_pinhole_trace as T
import bpy  # noqa
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from scipy.spatial import cKDTree
AUD = os.path.join(REPO, 'DarkCraft/area2/breakdown/plate01/Road_to_AAA/audit')

def load(path):
    J, BIN = WT._glb(path); Ms = NB.world_matrices(J); Ps, Fs, off = [], [], 0
    for ni, nd in enumerate(J['nodes']):
        if 'mesh' not in nd: continue
        for pr in J['meshes'][nd['mesh']]['primitives']:
            if pr.get('mode', 4) != 4: continue
            P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
            M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]; Ps.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); Fs.append(F + off); off += len(P)
    return np.vstack(Ps), np.vstack(Fs)

def folded(kb, wall='P01-W'):
    kit = json.load(open(os.path.join(kb, 'kit.json')))
    pieces = {pid: load(os.path.join(kb, pid + '.glb')) for pid in kit['pieces'] if pid not in ('P01-ROOF', 'P01-DRESSING', 'P01-FLOOR')}
    s = kit['pieces'][wall]['scale_xyz']; V, F = pieces[wall]; V = V.copy(); V[:, 2] *= RB.true_z_scale(s) / s[2]; pieces[wall] = (V, F)
    RV, RF = load(os.path.join(kb, 'P01-ROOF.glb')); RV1, rep, aux = RB.bend_roof(RV, RF, pieces, wall)
    Rm, Rb = aux['frame']; rot = lambda V_: np.c_[V_[:, :2] @ Rm.T, V_[:, 2]]
    P0, P1 = rot(RV), rot(RV1); m0 = np.cross(P0[RF[:, 1]] - P0[RF[:, 0]], P0[RF[:, 2]] - P0[RF[:, 0]]); m1 = np.cross(P1[RF[:, 1]] - P1[RF[:, 0]], P1[RF[:, 2]] - P1[RF[:, 0]])
    tt = aux['theta'][RF].mean(1); c_, s_ = np.cos(tt), np.sin(tt); m0r = np.c_[m0[:, 0], c_ * m0[:, 1] + s_ * m0[:, 2], -s_ * m0[:, 1] + c_ * m0[:, 2]]
    cosr = (m0r * m1).sum(1) / np.maximum(np.linalg.norm(m0r, axis=1) * np.linalg.norm(m1, axis=1), 1e-12)
    fold = aux['act'][RF].any(1) & (cosr < 0)
    assert np.array_equal(fold, RB._folded(RV, RV1, RF, aux['act'], aux['theta'], Rm))
    moved = aux['act'][RF].any(1); cos0 = (m0 * m1).sum(1) / np.maximum(np.linalg.norm(m0, axis=1) * np.linalg.norm(m1, axis=1), 1e-12)
    flip = moved & (cos0 < 0)   # the measure's 'triangles_turned_over' (plate01_roof_bend.measure, run here on the same arrays)
    rep['measure_here'] = RB.measure(RV, RV1, RF, pieces, wall, aux)
    assert int(flip.sum()) == rep['measure_here']['triangles_turned_over'] and int(fold.sum()) == rep['measure_here']['triangles_folded']
    # the surface around each turned-over triangle after: the area-weighted mean normal of the roof triangles within 0.3 m (centroids)
    cen1 = RV1[RF].mean(1); n1 = np.cross(RV1[RF[:, 1]] - RV1[RF[:, 0]], RV1[RF[:, 2]] - RV1[RF[:, 0]]); tree = cKDTree(cen1); around = []
    for i in np.where(flip)[0]:
        nb = tree.query_ball_point(cen1[i], 0.3); mn = n1[nb].sum(0); around.append(math.degrees(math.acos(np.clip(np.dot(mn, n1[i]) / max(np.linalg.norm(mn) * np.linalg.norm(n1[i]), 1e-12), -1, 1))))
    deg = lambda c: np.degrees(np.arccos(np.clip(c, -1, 1)))
    turned = {'triangles': int(flip.sum()), 'in_the_room': rep['measure_here']['triangles_turned_over_in_the_room'], 'of_them_folded': int((flip & fold).sum()),
              'theta_deg_p5_p50_p95': np.round(np.percentile(np.degrees(tt[flip]), [5, 50, 95]), 1).tolist(),
              'normal_after_to_the_normal_before_turned_by_theta_deg_p50_p99_max_not_folded': np.round(np.percentile(deg(cosr[flip & ~fold]), [50, 99, 100]), 1).tolist(),
              'normal_after_to_the_normal_before_deg_p50_min': np.round([np.median(deg(cos0[flip])), deg(cos0[flip]).min()], 1).tolist(),
              'normal_after_to_the_surface_around_it_after_deg_p50_p99_max': np.round(np.percentile(around, [50, 99, 100]), 1).tolist()}
    # turned against their neighbours: the mean of the unit normal's dot products with the edge neighbours' below 0 after, above 0 before
    E2 = np.sort(np.r_[RF[:, [0, 1]], RF[:, [1, 2]], RF[:, [2, 0]]], axis=1); T3 = np.tile(np.arange(len(RF)), 3)
    key = E2[:, 0].astype(np.int64) * (len(RV) + 1) + E2[:, 1]; o_ = np.argsort(key, kind='stable'); ks, ts = key[o_], T3[o_]
    same = ks[1:] == ks[:-1]; ta, tb = ts[:-1][same], ts[1:][same]
    un = lambda m_: m_ / np.maximum(np.linalg.norm(m_, axis=1, keepdims=True), 1e-15); N0, N1 = un(m0), un(m1)
    s0, s1_, cnt = np.zeros(len(RF)), np.zeros(len(RF)), np.zeros(len(RF)); d0, d1 = (N0[ta] * N0[tb]).sum(1), (N1[ta] * N1[tb]).sum(1)
    for x_ in (ta, tb): np.add.at(s0, x_, d0); np.add.at(s1_, x_, d1); np.add.at(cnt, x_, 1)
    nbf = moved & (cnt > 0) & (s1_ / np.maximum(cnt, 1) < 0) & (s0 / np.maximum(cnt, 1) > 0)
    against = {'triangles': int(nbf.sum()), 'of_them_folded': int((nbf & fold).sum()), 'of_them_turned_over': int((nbf & flip).sum()),
               'within_0_6_m_of_the_outline_or_inside': int((RB._room_inside(cen1[nbf][:, :2]) > -0.6).sum()) if nbf.any() else 0}
    def shape(P, m=fold):   # per triangle: area, and narrowest width (twice the area over the longest edge)
        T3 = P[RF[m]]; a = np.linalg.norm(np.cross(T3[:, 1] - T3[:, 0], T3[:, 2] - T3[:, 0]), axis=1) / 2
        e = np.linalg.norm(T3[:, [1, 2, 0]] - T3, axis=2).max(1); return a, 2 * a / np.maximum(e, 1e-12)
    return RV1[RF[fold]], shape(RV), shape(RV1), rep, RV1[RF[flip]], turned, RV1[RF[nbf]], against

def main():
    kb, ka, wall, dest = sys.argv[1:5]; TR, (a0, w0), (a1, w1), brep, TF, turned, TN, against = folded(kb, wall); n = len(TR); AREA = a1
    mk = json.load(open(os.path.join(ka, 'kit.json')))['pieces']['P01-ROOF'].get('rim_bent_onto', {}).get(wall, {}).get('measure', {})
    turned['the_builders_record_in_the_kit_after'] = {k_: mk.get(k_) for k_ in ('triangles_turned_over', 'triangles_turned_over_in_the_room', 'triangles_folded', 'triangles_folded_in_the_room')}
    nf = len(TR); nt = len(TF); TR = np.concatenate([TR, TF, TN]); n = len(TR); cen = TR.mean(1)   # the folded triangles, the turned-over ones, those turned against their neighbours
    NRM = np.cross(TR[:, 1] - TR[:, 0], TR[:, 2] - TR[:, 0]); NRM /= np.maximum(np.linalg.norm(NRM, axis=1, keepdims=True), 1e-12)
    # match them in the kit after (its roof's triangles by their corners)
    AV, AF = load(os.path.join(ka, 'P01-ROOF.glb')); ac = AV[AF].mean(1); d, j = cKDTree(ac).query(cen)
    corner = np.array([np.abs(np.sort(AV[AF[jj]], axis=0) - np.sort(t, axis=0)).max() for jj, t in zip(j, TR)])
    # the kit after, every GLB
    P_, F_, off = [], [], 0; fr = {}; nfc = 0
    for f in sorted(os.listdir(ka)):
        if f.startswith('P01-') and f.endswith('.glb'):
            V, F = load(os.path.join(ka, f)); P_.append(V); F_.append(F + off); off += len(V); fr[f[:-4]] = (nfc, nfc + len(F)); nfc += len(F)
    P, F = np.vstack(P_), np.vstack(F_); B = BVHTree.FromPolygons([tuple(p) for p in P], F.tolist())
    k = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [.5, .5, 0], [0, .5, .5], [.5, 0, .5]], float)
    S = np.concatenate([cen[:, None], 0.85 * np.einsum('kc,ncd->nkd', k, TR) + 0.15 * cen[:, None]], 1)   # n x 7 x 3
    shots = json.load(open(os.path.join(AUD, 'shots.json')))
    seen = {}; behind = {}; pts_in_frame = 0; pts_cast = 0
    def test(name, o, inframe, f=None):   # f: the view axis; the ray then starts at the viewer's near plane (T.NEAR along f)
        nonlocal pts_in_frame, pts_cast
        for i in range(n):
            for q in S[i]:
                if not inframe(q): continue
                pts_in_frame += 1; v = q - o; L = float(np.linalg.norm(v)); u = v / L; s0 = T.NEAR / max(float(u @ f), 1e-6) if f is not None else 0.0
                h = B.ray_cast(Vector(o + u * s0), Vector(u), L - s0 + 0.01); pts_cast += 1
                if h[0] is not None and h[3] >= L - s0 - 0.003:
                    seen.setdefault(name, set()).add(i)
                    if float(np.dot(NRM[i], o - q)) <= 0: behind.setdefault(name, set()).add(i)
    px_area = {}   # view -> function giving a triangle's area on screen, in pixels
    for s in shots:
        cam = T.camera(s['pos'], s['at']); o = np.array(cam['pos'], float)
        def inf(q, cam=cam):
            sx, sy, z = T.screen(cam, q[None]); return bool(z[0] > T.NEAR and 0 <= sx[0] < T.W and 0 <= sy[0] < T.H)
        def area(t3, cam=cam):
            sx, sy, _ = T.screen(cam, t3); return 0.5 * abs((sx[1] - sx[0]) * (sy[2] - sy[0]) - (sx[2] - sx[0]) * (sy[1] - sy[0]))
        px_area[s['id']] = area
        test(s['id'], o, inf, np.asarray(cam['f'], float))
    spec = importlib.util.spec_from_file_location('cam', os.path.join(BD, 'cam.py') if os.path.exists(os.path.join(BD, 'cam.py')) else os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'cam.py'))
    CAM = importlib.util.module_from_spec(spec); spec.loader.exec_module(CAM)
    MC = json.load(open(os.path.join(REPO, 'DarkCraft/area2/breakdown/plate01/Build/Source/data/matched_camera.json'))); bp = CAM.blender_params(MC)
    cols = [np.array(c_[:3], float) for c_ in bp['matrix_cols']]; C = cols[3].copy(); C[2] += 60.0; R = np.stack(cols[:3], 1); PW, PH = 344, 192
    def inplate(q):
        v = R.T @ (q - C)
        if v[2] >= -0.05: return False
        xn = v[0] / -v[2] * bp['lens'] / 36.0 - bp['shift_x']; yn = v[1] / -v[2] * bp['lens'] / 36.0 - bp['shift_y']
        px = (xn + 0.5) * PW - 0.5; py = (0.5 - yn * PW / PH) * PH - 0.5; return bool(0 <= px < PW and 0 <= py < PH)
    def plate_px(q):
        v = R.T @ (q - C); xn = v[0] / -v[2] * bp['lens'] / 36.0 - bp['shift_x']; yn = v[1] / -v[2] * bp['lens'] / 36.0 - bp['shift_y']
        return (xn + 0.5) * PW - 0.5, (0.5 - yn * PW / PH) * PH - 0.5
    def plate_area(t3):
        (x0, y0), (x1, y1), (x2, y2) = [plate_px(q) for q in t3]; return 0.5 * abs((x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0))
    px_area['plate_camera'] = plate_area
    test('plate_camera', C, inplate)
    CAMS = {s['id']: T.camera(s['pos'], s['at']) for s in shots}; r0 = fr['P01-ROOF'][0]
    FN = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])   # each face's normal, from its winding
    def pix(v, i):
        """Every pixel of view v whose centre is in triangle i's screen box (1 px margin): what a ray through it meets first."""
        if v not in CAMS: return {'pixels_in_its_screen_box': None}
        cam = CAMS[v]; sx, sy, _ = T.screen(cam, TR[i])
        x0, x1 = max(int(np.floor(sx.min())) - 1, 0), min(int(np.ceil(sx.max())) + 1, T.W - 1); y0, y1 = max(int(np.floor(sy.min())) - 1, 0), min(int(np.ceil(sy.max())) + 1, T.H - 1)
        qx, qy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1)); D = T.rays(cam, qx.ravel(), qy.ravel()); o = np.asarray(cam['pos'], float)
        its = back_roof = 0
        for d in D:
            h = B.ray_cast(Vector(o + d * (T.NEAR / max(float(d @ cam['f']), 1e-6))), Vector(d), 200.0)
            if h[0] is None: continue
            fi = int(h[2]); its += int(fi == r0 + int(j[i])); back_roof += int(fr['P01-ROOF'][0] <= fi < fr['P01-ROOF'][1] and float(FN[fi] @ d) > 0)
        return {'pixels_in_its_screen_box': int(len(D)), 'pixels_whose_first_surface_is_it': its, 'pixels_whose_first_surface_is_a_roof_triangle_seen_from_behind': back_roof}
    behind_detail = [{'view': v, 'centroid_x_y_z': np.round(cen[i], 2).tolist(), 'area_cm2': round(float(np.linalg.norm(np.cross(TR[i][1] - TR[i][0], TR[i][2] - TR[i][0])) / 2 * 1e4), 2),
                      'area_on_screen_px': round(float(px_area[v](TR[i])), 3), 'screen_px': '344 x 192' if v == 'plate_camera' else '1280 x 720', **pix(v, i)}
                     for v, s_ in sorted(behind.items()) for i in sorted(s_) if nf <= i < nf + nt]
    TO = lambda i: nf <= i < nf + nt; AG = lambda i: i >= nf + nt
    behind_ag = [{'view': v, 'centroid_x_y_z': np.round(cen[i], 2).tolist(), 'area_cm2': round(float(np.linalg.norm(np.cross(TR[i][1] - TR[i][0], TR[i][2] - TR[i][0])) / 2 * 1e4), 2),
                  'area_on_screen_px': round(float(px_area[v](TR[i])), 3), 'screen_px': '344 x 192' if v == 'plate_camera' else '1280 x 720', **pix(v, i)}
                 for v, s_ in sorted(behind.items()) for i in sorted(s_) if AG(i)]
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'wall': wall, 'fade': brep.get('fade'), 'folded_triangles': nf, 'area_m2': round(float(AREA.sum()), 4),
           'per_triangle_area_cm2_before_after': [[round(float(x_) * 1e4, 2), round(float(y_) * 1e4, 2)] for x_, y_ in zip(a0, a1)],
           'per_triangle_narrowest_width_mm_before_after': [[round(float(x_) * 1e3, 2), round(float(y_) * 1e3, 2)] for x_, y_ in zip(w0, w1)],
           'matched_in_the_kit_after_centroid_m_max': round(float(d.max()), 5), 'matched_corner_m_max': round(float(corner.max()), 5),
           'views': len(shots) + 1, 'points_in_frame': pts_in_frame, 'rays_cast': pts_cast,
           'views_that_see_a_folded_triangle': {v: sorted(int(i) for i in s if i < nf) for v, s in sorted(seen.items()) if any(i < nf for i in s)},
           'folded_triangles_seen_from_any_view': len({i for s in seen.values() for i in s if i < nf}),
           'folded_triangles_seen_from_behind_from_any_view': len({i for s in behind.values() for i in s if i < nf}),
           'folded_centroids_x_y_z': np.round(cen[:nf], 2).tolist(),
           'turned_over': {**turned, 'seen_from_any_view': len({i for s in seen.values() for i in s if TO(i)}),
                           'views_that_see_one': {v: len([i for i in s if TO(i)]) for v, s in sorted(seen.items()) if any(TO(i) for i in s)},
                           'seen_from_behind_from_any_view': len({i for s in behind.values() for i in s if TO(i)}),
                           'views_that_see_one_from_behind': {v: len([i for i in s if TO(i)]) for v, s in sorted(behind.items()) if any(TO(i) for i in s)},
                           'seen_from_behind_each': behind_detail,
                           'seen_from_behind_area_on_screen_px_max': max([b['area_on_screen_px'] for b in behind_detail], default=0.0),
                           'centroids_x_y_z_min_max': [np.round(cen[nf:nf + nt].min(0), 2).tolist(), np.round(cen[nf:nf + nt].max(0), 2).tolist()] if nt else None},
           'turned_against_their_neighbours': {**against, 'seen_from_any_view': len({i for s in seen.values() for i in s if AG(i)}),
                           'views_that_see_one': {v: len([i for i in s if AG(i)]) for v, s in sorted(seen.items()) if any(AG(i) for i in s)},
                           'seen_from_behind_from_any_view': len({i for s in behind.values() for i in s if AG(i)}),
                           'views_that_see_one_from_behind': {v: len([i for i in s if AG(i)]) for v, s in sorted(behind.items()) if any(AG(i) for i in s)},
                           'seen_from_behind_each': behind_ag,
                           'seen_from_behind_area_on_screen_px_max': max([b['area_on_screen_px'] for b in behind_ag], default=0.0),
                           'centroids_x_y_z': np.round(cen[nf + nt:], 2).tolist()}}
    json.dump(rep, open(dest, 'w'), indent=0); print(json.dumps({k: v for k, v in rep.items() if k not in ('folded_centroids_x_y_z', 'what')})[:3000])

if __name__ == '__main__':
    main()
