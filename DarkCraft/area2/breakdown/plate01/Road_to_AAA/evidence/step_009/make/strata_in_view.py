#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): how stretched P01-NE's texture is where the camera sees it, view by view, before and after.

For each view (Road_to_AAA/audit/shots.json: its pos and at, with the viewer's camera of plate01_pinhole_trace.py: 1280 x 720,
horizontal field of view 97.139 deg), a ray goes through the centre of every 4th pixel in x and y (320 x 180 rays) and finds the
first triangle it hits among all the kit's GLBs (every primitive at its node transform, in kit space, Z up; a mathutils BVH tree,
no Blender scene), from the viewer's near plane on (0.05 m along the view axis: the viewer clips anything nearer). A ray that hits P01-NE on a wall face (a triangle whose normal is within 30 degrees of level) takes that
triangle's vertical texture stretch: the texture's scale along the face's horizontal over its scale along the face's vertical
(UV units per metre each way, from the triangle's positions and TEXCOORD_0), as texel_stretch.py measures it per piece: 1 where a
texel is drawn as tall as it is wide, 2 where it is drawn twice as tall. Reported per view and kit: the rays that hit P01-NE, those
on its wall faces, and the stretch over them (p25, p50, p75: per ray, so each surface counts by how much of the frame it fills),
against the source model's own (texel_stretch.py on tripo_in's GLB: area-weighted median 0.978). Writes a sheet per view: the
viewer's colour capture of that view (before | after) with every P01-NE wall pixel tinted by its stretch (blue under 1.1, green
1.1-1.4, yellow 1.4-1.7, red over 1.7), and a JSON of the numbers.
The same rays also give, per view, which piece each one sees first, before and after: the share of the rays on each piece, and
every change of piece between the kits (for instance P01-NE -> P01-ROOF where the roof's drawn rim now fills what was the top of the
wall). pieces_changed.jpg shows, for the views where at least 0.5% of the rays changed piece, the after frame with those rays
marked by the piece they see now (P01-ROOF blue, P01-NE red, P01-E orange, P01-N yellow, anything else white), at half size.

    python3 strata_in_view.py KIT_BEFORE KIT_AFTER CAP_BEFORE_STD CAP_AFTER_STD OUT_DIR [VIEW ...]
(the strata sheets are written for the views named in STRATA_SHEETS, comma-separated, default C04,C05,W27N: the plan's views for
this step, when they are among the views)
"""
import json, math, os, sys
import numpy as np
from PIL import Image, ImageDraw
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB, plate01_pinhole_trace as T
import bpy   # noqa: F401  (the bpy module provides mathutils)
from mathutils import Vector
from mathutils.bvhtree import BVHTree
STEP, PIECE = 4, 'P01-NE'
SOURCE_P50 = 0.978   # texel_stretch.py on P01-NE's tripo_in GLB (tripo_convert_93c4a39c...abf2b4df.glb): area-weighted median
SHEETS = [v for v in os.environ.get('STRATA_SHEETS', 'C04,C05,W27N').split(',') if v]
SHOTS = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Road_to_AAA', 'audit', 'shots.json')
BANDS = [(0.0, 1.1, (40, 110, 255)), (1.1, 1.4, (40, 200, 60)), (1.4, 1.7, (255, 215, 0)), (1.7, 99.0, (240, 40, 40))]


def load_kit(kit_dir):
    """All triangles of every P01-*.glb: positions (kit space), UV0 where there is one, and the piece of each triangle."""
    P_, F_, U_, has_uv, piece, off = [], [], [], [], [], 0
    names = sorted(f[:-4] for f in os.listdir(kit_dir) if f.startswith('P01-') and f.endswith('.glb'))
    for k, pid in enumerate(names):
        J, BIN = WT._glb(os.path.join(kit_dir, pid + '.glb')); Ms = NB.world_matrices(J)
        for ni, nd in enumerate(J['nodes']):
            if 'mesh' not in nd: continue
            for pr in J['meshes'][nd['mesh']]['primitives']:
                if pr.get('mode', 4) != 4: continue
                P = WT._acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64); M = Ms[ni]; P = P @ M[:3, :3].T + M[:3, 3]
                P_.append(np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)); F = WT._acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3)
                F_.append(F + off); off += len(P); piece.append(np.full(len(F), k, np.int16))
                uv = 'TEXCOORD_0' in pr['attributes']; has_uv.append(np.full(len(F), uv))
                U_.append(WT._acc(J, BIN, pr['attributes']['TEXCOORD_0']).astype(np.float64) if uv else np.zeros((len(P), 2)))
    return np.vstack(P_), np.vstack(F_), np.vstack(U_), np.concatenate(has_uv), np.concatenate(piece), names


def tri_stretch(P, UV, F):
    """Per triangle: is it a wall face, and its vertical texture stretch (horizontal UV/m over vertical UV/m; nan where undefined)."""
    A, B, C = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]; e1, e2 = B - A, C - A; n = np.cross(e1, e2); ar = 0.5 * np.linalg.norm(n, axis=1)
    nn = n / np.maximum(2 * ar[:, None], 1e-15); wall = (np.abs(nn[:, 2]) < math.sin(math.radians(30))) & (ar > 1e-10)
    du1, du2 = UV[F[:, 1]] - UV[F[:, 0]], UV[F[:, 2]] - UV[F[:, 0]]
    h = np.cross(nn, [0.0, 0.0, 1.0]); h /= np.maximum(np.linalg.norm(h, axis=1, keepdims=True), 1e-12)
    v = np.cross(h, nn); v *= np.sign(v[:, 2:3] + 1e-12); v /= np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-12)
    G = np.stack([np.einsum('ij,ij->i', e1, e1), np.einsum('ij,ij->i', e1, e2), np.einsum('ij,ij->i', e2, e2)], 1); det = G[:, 0] * G[:, 2] - G[:, 1] ** 2
    ok = np.abs(det) > 1e-20; det = np.where(ok, det, 1.0)
    def uv_per_m(d):
        r1, r2 = np.einsum('ij,ij->i', e1, d), np.einsum('ij,ij->i', e2, d); a = (r1 * G[:, 2] - r2 * G[:, 1]) / det; b = (r2 * G[:, 0] - r1 * G[:, 1]) / det
        return np.linalg.norm(a[:, None] * du1 + b[:, None] * du2, axis=1)
    sh, sv = uv_per_m(h), uv_per_m(v); good = ok & (sh > 1e-12) & (sv > 1e-12)
    return wall, np.where(good, sh / np.where(good, sv, 1.0), np.nan)


def near_origin(cam, d):
    """Where the ray through direction d (unit) crosses the viewer's near plane: the camera's position plus d times NEAR over d's
    component along the view axis. The viewer clips everything nearer, so a ray is cast from there (as plate01_pinhole_trace counts)."""
    d = np.asarray(d, float); return cam['pos'] + d * (T.NEAR / max(float(d @ cam['f']), 1e-6))


def view_map(bvh, tri_piece, k_piece, wall, st, shot):
    cam = T.camera(shot['pos'], shot['at']); xs, ys = np.meshgrid(np.arange(0, T.W, STEP), np.arange(0, T.H, STEP)); D = T.rays(cam, xs.ravel(), ys.ravel())
    o = Vector(cam['pos']); out = np.full(xs.size, np.nan); on = np.zeros(xs.size, bool); onw = np.zeros(xs.size, bool); pid = np.full(xs.size, -1, np.int16)
    for i, d in enumerate(D):
        hit = bvh.ray_cast(Vector(near_origin(cam, d)), Vector(d), 200.0)   # from the near plane on
        if hit[2] is None: continue
        pid[i] = tri_piece[hit[2]]
        if pid[i] != k_piece: continue
        on[i] = True
        if wall[hit[2]]: onw[i] = True; out[i] = st[hit[2]]
    return out.reshape(xs.shape), on.reshape(xs.shape), onw.reshape(xs.shape), pid.reshape(xs.shape)


def tint(img, M, onw):
    a = np.asarray(img.convert('RGB'), np.float32).copy(); big = np.kron(M, np.ones((STEP, STEP)))[:T.H, :T.W]; bw = np.kron(onw, np.ones((STEP, STEP), bool))[:T.H, :T.W]
    for lo, hi, col in BANDS:
        m = bw & (big >= lo) & (big < hi); a[m] = a[m] * 0.45 + np.array(col, np.float32) * 0.55
    return Image.fromarray(a.clip(0, 255).astype(np.uint8))


def main():
    kb, ka, capb, capa, out = sys.argv[1:6]; views = sys.argv[6:] or SHEETS; os.makedirs(out, exist_ok=True)
    shots = {s['id']: s for s in json.load(open(SHOTS))}; rep = {'what': __doc__.split('\n    python3')[0].strip(), 'views': {}}; maps = {}
    for tag, kd in (('before', kb), ('after', ka)):
        P, F, UV, has_uv, tp, names = load_kit(kd); k = names.index(PIECE); wall, st = tri_stretch(P, UV, F); wall &= has_uv
        bvh = BVHTree.FromPolygons([tuple(p) for p in P], F.tolist())
        for v in views:
            M, on, onw, pid = view_map(bvh, tp, k, wall, st, shots[v]); maps[(tag, v)] = (M, onw, pid); s = M[onw & np.isfinite(M)]
            rep['views'].setdefault(v, {})[tag] = {'rays': int(M.size), 'rays_on_P01-NE': int(on.sum()), 'rays_on_its_wall_faces': int(onw.sum()),
                'vertical_stretch_p25_p50_p75': [round(float(np.percentile(s, q)), 3) for q in (25, 50, 75)] if s.size else None,
                'share_over_1_4': round(float((s > 1.4).mean()), 3) if s.size else None, 'share_over_1_7': round(float((s > 1.7).mean()), 3) if s.size else None,
                'share_of_rays_by_piece': {('nothing' if i < 0 else names[i]): round(float((pid == i).mean()), 4) for i in sorted(set(pid.ravel().tolist()))}}
            print(tag, v, {x: y for x, y in rep['views'][v][tag].items() if x != 'share_of_rays_by_piece'}, flush=True)
        del bvh
    nm = lambda i: 'nothing' if i < 0 else names[i]
    for v in views:
        a, b = maps[('before', v)][2], maps[('after', v)][2]; ch = a != b; tr = {}
        for x, y in zip(a[ch], b[ch]): tr[f'{nm(x)} -> {nm(y)}'] = tr.get(f'{nm(x)} -> {nm(y)}', 0) + 1
        rep['views'][v]['rays_that_see_another_piece'] = {'rays': int(ch.sum()), 'share': round(float(ch.mean()), 4), 'from_to': dict(sorted(tr.items(), key=lambda t: -t[1]))}
    rep['source_area_weighted_median'] = SOURCE_P50
    json.dump(rep, open(os.path.join(out, 'strata_in_view.json'), 'w'), indent=1)
    COL = {'P01-ROOF': (40, 110, 255), 'P01-NE': (240, 40, 40), 'P01-E': (255, 150, 0), 'P01-N': (255, 235, 0)}
    big = [v for v in views if rep['views'][v]['rays_that_see_another_piece']['share'] >= 0.005]
    if big:
        S = Image.new('RGB', (1286, ((len(big) + 1) // 2) * 366), (255, 255, 255)); d = ImageDraw.Draw(S)
        for n_, v in enumerate(big):
            im = np.asarray(Image.open(os.path.join(capa, v + '.jpg')).convert('RGB'), np.float32).copy(); a, b = maps[('before', v)][2], maps[('after', v)][2]
            ch = np.kron(a != b, np.ones((STEP, STEP), bool))[:T.H, :T.W]; bb = np.kron(b, np.ones((STEP, STEP), np.int16))[:T.H, :T.W]
            for i in sorted(set(b[a != b].tolist())):
                m = ch & (bb == i); im[m] = im[m] * 0.4 + np.array(COL.get(nm(i), (255, 255, 255)), np.float32) * 0.6
            x0, y0 = (n_ % 2) * 646, (n_ // 2) * 366; S.paste(Image.fromarray(im.astype(np.uint8)).resize((640, 360), Image.LANCZOS), (x0, y0))
            t = rep['views'][v]['rays_that_see_another_piece']; d.rectangle((x0, y0, x0 + 636, y0 + 17), fill=(0, 0, 0))
            d.text((x0 + 4, y0 + 3), f'{v} after: {t["share"] * 100:.1f}% of rays see another piece: ' + ', '.join(f'{k_} {n}' for k_, n in list(t['from_to'].items())[:3]), fill=(255, 230, 0))
        S.save(os.path.join(out, 'pieces_changed.jpg'), quality=88)
    for v in [v for v in views if v in SHEETS]:
        S = Image.new('RGB', (1280 * 2 + 10, 720 + 60), (20, 18, 16)); d = ImageDraw.Draw(S)
        for c, (tag, cap) in enumerate((('before', capb), ('after', capa))):
            p = os.path.join(cap, v + '.jpg'); M, onw, _ = maps[(tag, v)]
            S.paste(tint(Image.open(p), M, onw), (c * 1290, 30)); r = rep['views'][v][tag]
            d.text((c * 1290 + 6, 8), f'{v} {tag}: P01-NE wall pixels tinted by vertical texture stretch, p25/p50/p75 {r["vertical_stretch_p25_p50_p75"]} (source model {SOURCE_P50})', fill=(240, 240, 240))
        x = 6
        for lo, hi, col in BANDS:
            d.rectangle((x, 760, x + 14, 774), fill=col); t = f'{lo:g}-{hi:g}' if hi < 99 else f'over {lo:g}'; d.text((x + 20, 761), t, fill=(240, 240, 240)); x += 120
        S.save(os.path.join(out, f'strata_{v}.jpg'), quality=90)


if __name__ == '__main__':
    main()
