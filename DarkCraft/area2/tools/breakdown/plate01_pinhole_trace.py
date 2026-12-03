#!/usr/bin/env python3
"""Plate 01 (road step 4): where the empty background in the gap-test captures comes from.

The gap test (plate01_views_report.py) counts magenta pixels in captures made with MAGENTA=1 (the viewer's empty background turned
magenta: R > 200, G < 70, B > 200), as 8-connected blobs: under 30 px a pinhole, 30 px and over a gap. This tool traces each magenta
pixel back into the kit. A float64 ray goes through the pixel's centre, with the viewer's camera for that view, and is tested
exactly (Moller-Trumbore) against every triangle of every kit GLB (the eleven structural pieces and the dressing, at their node
transforms). Each pixel is then one of:

  through a piece   the ray hits the front of a single-sided triangle, or a double-sided one: there is a surface there, yet the
                    capture shows background (a crack the rasterizer let through);
  back faces only   the ray hits only the backs of single-sided triangles (it looks out from inside a piece);
  between pieces    the ray hits no triangle at all: it leaves the room past the pieces, through a gap between them (or the sky hole).

A 'through' pixel is tested once more, because an exact test through the pixel's centre and a rasterizer (fixed-point vertices, fill
rules) can each decide either way about a pixel that straddles a surface's edge. Eight more rays go through points half a pixel from
the centre, evenly round it. If any of them hits no facing surface, the surface ends within half a pixel of the centre and the pixel
is counted as 'at a surface edge' (a silhouette, or a strand thinner than a pixel), not 'through a piece'. A real crack or a
T-junction dropout lies inside a surface, where all eight rays hit, so it stays 'through a piece'. --check runs the same test on the
sampled pixels that do show a surface, to show how many of them it finds inside a surface rather than at an edge.

A 'between pieces' ray that leaves through the sky hole is counted apart, as sky. Seen from straight below, the roof (drawn on a
2 cm grid, its outline filled in) has one opening, at kit.json's sky-hole centre; kit.json's circle is only a stand-in, the opening
reaches beyond it. Which rays went through it is settled in the roof's rock, not in plan, because the hole's rim is jagged and
overhangs. The roof is a closed mesh, so a point is in rock when a vertical line up from it crosses the roof's surface an odd
number of times. Every 2 cm cell centre is tested so for horizontal slices 2 cm apart, over the heights of the rim. In a slice,
the open region holding the sky-hole centre is a ring's inside when rock surrounds it, and the slice kept is the one whose rock
ring is thickest at its thinnest point. Its inside is a lid for the hole whose edge is buried in rock. A ray that hits nothing
can cross that height only in open air, so it went through the hole exactly when it crosses that height inside the ring (taken
4 cm wider, far less than the ring is thick). A ray that slips past a wall top or the roof's outer edge, or through a gap
anywhere else, crosses that height outside the ring, so it is not sky. For pinhole-sized blobs it also reports how close the ray passes to the nearest pieces (the clearance, in mm,
and where along the ray). Things the viewer draws itself (the sky card, the light shaft, the haze) are not in the GLBs and are not
traced. --check N tests the camera the other way: N pixels per view that are not magenta, outside the mini-map box (x 1040-1279,
y 360-719), should almost all have a ray that hits a facing surface (the rest show the viewer's own sky card or light shaft, or sit
on a silhouette). With --kit-only (captures made with KIT_ONLY=1: the viewer's sky meshes and mini-map hidden) the check takes
pixels from the whole frame. Each sampled pixel without a surface is listed (up to 20 a view) with how far, in pixels, its ray
passes from the nearest triangle edges: under a pixel means a silhouette, where the exact test and the rasterizer can disagree.

The camera is the viewer's (Map_Pieces/kit/viewer/index.html): window.shardFall.look(pos, at) puts the camera at pos looking at
at with world up, keeps the horizontal field of view the page set at load (the plate view's, 97.139 degrees), with no lens shift,
on a 1280 x 720 canvas. Kit coordinates are metres, Z up. Pixel (i, j) has its centre at (i + 0.5, j + 0.5), j counted down.

    python3 plate01_pinhole_trace.py CAPTURES SHOTS.json OUT.json [--all-pixels] [--check N] [--kit-only] [--kit KIT_DIR]

CAPTURES holds VIEW_ID.png from plate01_view_capture.js with MAGENTA=1, or is a .npz of their magenta masks written by --pack
(one packed bit array per view: re-tracing needs no browser). SHOTS is the shots.json the captures were made from
(Road_to_AAA/audit/shots.json for the 144 audit views). --all-pixels traces every magenta pixel of every blob (not only the
pinholes'). Pure numpy and scipy; one view at a time, under 2 GB.

    python3 plate01_pinhole_trace.py --pack CAPTURES SHOTS.json MASKS.npz      # the magenta masks of CAPTURES, for the evidence
"""
import argparse, glob, json, math, os, struct, sys
import numpy as np
from PIL import Image
from scipy import ndimage

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
import plate01_collision_check as C
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(HERE))))   # the repository root (HERE is DarkCraft/area2/tools/breakdown)
KIT = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Map_Pieces', 'kit')
W, H, HFOV, NEAR, PIN, EDGE = 1280, 720, 97.139, 0.05, 30, 0.5

# ------------------------------------------------------------------ the kit, as the viewer draws it
def _glb(path):
    b = open(path, 'rb').read(); n = struct.unpack('<I', b[12:16])[0]; J = json.loads(b[20:20 + n]); off = 20 + n + (-n) % 4
    blen = struct.unpack('<I', b[off:off + 4])[0]; return J, b[off + 8:off + 8 + blen]

def _acc(J, BIN, i):
    a = J['accessors'][i]; bv = J['bufferViews'][a['bufferView']]; dt = np.dtype(C.CT[a['componentType']]); k = C.NC[a['type']]
    start = bv.get('byteOffset', 0) + a.get('byteOffset', 0); stride = bv.get('byteStride', 0) or dt.itemsize * k
    raw = np.frombuffer(BIN, np.uint8, count=stride * (a['count'] - 1) + dt.itemsize * k, offset=start)
    return np.lib.stride_tricks.as_strided(raw, (a['count'], dt.itemsize * k), (stride, 1)).copy().view(dt).reshape(a['count'], k)

def load_kit(kit=KIT):
    """Every triangle of every P01-*.glb in kit space (Z up): A, B, C (m, 3), and per triangle its piece, its mesh (node), whether its
    material is double-sided, and the sign of its node transform's determinant (a mirrored node flips which side is the front)."""
    As, Bs, Cs, piece, dbl, sgn, names, mesh, mesh_names = [], [], [], [], [], [], [], [], []
    for p in sorted(glob.glob(os.path.join(kit, 'P01-*.glb'))):
        J, BIN = _glb(p); pid = os.path.basename(p)[:-4]; names.append(pid)
        def walk(ni, parent):
            nd = J['nodes'][ni]; M = parent @ C.node_matrix(nd)
            if 'mesh' in nd:
                for pr in J['meshes'][nd['mesh']]['primitives']:
                    if pr.get('mode', 4) != 4: continue
                    P = _acc(J, BIN, pr['attributes']['POSITION']).astype(np.float64) @ M[:3, :3].T + M[:3, 3]
                    P = np.stack([P[:, 0], -P[:, 2], P[:, 1]], 1)   # glTF Y-up -> kit Z-up
                    I = _acc(J, BIN, pr['indices']).ravel().astype(np.int64).reshape(-1, 3) if 'indices' in pr else np.arange(len(P)).reshape(-1, 3)
                    mat = J['materials'][pr['material']] if 'material' in pr else {}
                    As.append(P[I[:, 0]]); Bs.append(P[I[:, 1]]); Cs.append(P[I[:, 2]]); n = len(I)
                    piece.append(np.full(n, len(names) - 1, np.int16)); dbl.append(np.full(n, bool(mat.get('doubleSided', False))))
                    mesh.append(np.full(n, len(mesh_names), np.int32)); mesh_names.append(pid + ': ' + nd.get('name', '?'))
                    sgn.append(np.full(n, 1.0 if np.linalg.det(M[:3, :3]) > 0 else -1.0))
            for c in nd.get('children', []): walk(c, M)
        for ni in J['scenes'][J.get('scene', 0)]['nodes']: walk(ni, np.eye(4))
    return {'A': np.vstack(As), 'B': np.vstack(Bs), 'C': np.vstack(Cs), 'piece': np.concatenate(piece), 'double': np.concatenate(dbl),
            'sign': np.concatenate(sgn), 'names': names, 'mesh': np.concatenate(mesh), 'mesh_names': mesh_names}

# ------------------------------------------------------------------ the viewer's camera
def camera(pos, at):
    pos = np.asarray(pos, float); f = np.asarray(at, float) - pos; f /= np.linalg.norm(f)
    r = np.cross(f, [0.0, 0.0, 1.0]); r /= np.linalg.norm(r); u = np.cross(r, f)
    th = math.tan(math.radians(HFOV / 2)); return {'pos': pos, 'r': r, 'u': u, 'f': f, 'th': th, 'tv': th / (W / H)}

def rays(cam, px, py):
    """Unit directions through the centres of pixels (px, py)."""
    xn = (np.asarray(px) + 0.5) / W * 2 - 1; yn = 1 - (np.asarray(py) + 0.5) / H * 2
    d = cam['f'][None] + (xn * cam['th'])[:, None] * cam['r'][None] + (yn * cam['tv'])[:, None] * cam['u'][None]
    return d / np.linalg.norm(d, axis=1, keepdims=True)

def screen(cam, X):
    """Screen position (continuous pixels, y down) and depth of points X (n, 3)."""
    Y = X - cam['pos']; z = Y @ cam['f']; zz = np.where(z > 1e-9, z, 1e-9)
    return (Y @ cam['r'] / zz / cam['th'] + 1) / 2 * W, (1 - Y @ cam['u'] / zz / cam['tv']) / 2 * H, z

# ------------------------------------------------------------------ candidates: triangles whose screen box holds a queried pixel
def candidate_pairs(cam, K, qmask, margin=0.0):
    """(pixel index into the query list, triangle) pairs: every triangle that could cover each queried pixel's centre. A triangle's
    screen box is taken over the part of it beyond the near plane (its corners there and where its edges cross the plane), widened by
    margin pixels; triangles wholly in front of the near plane are skipped. The exact 3D test then decides."""
    Z = [(V - cam['pos']) @ cam['f'] for V in (K['A'], K['B'], K['C'])]; Vs = (K['A'], K['B'], K['C'])
    pts, valid = [], []
    for i in range(3):   # the corners beyond the near plane
        pts.append(Vs[i]); valid.append(Z[i] > NEAR)
    for i, j in ((0, 1), (1, 2), (2, 0)):   # where an edge crosses the near plane
        cr = (Z[i] - NEAR) * (Z[j] - NEAR) < 0; t = np.where(cr, (NEAR - Z[i]) / np.where(cr, Z[j] - Z[i], 1.0), 0.0)
        pts.append(Vs[i] + t[:, None] * (Vs[j] - Vs[i])); valid.append(cr)
    inf = np.inf; sxmin = sxmax = symin = symax = None
    for P_, ok_ in zip(pts, valid):
        a, b, _ = screen(cam, P_); a_lo, a_hi = np.where(ok_, a, inf), np.where(ok_, a, -inf); b_lo, b_hi = np.where(ok_, b, inf), np.where(ok_, b, -inf)
        sxmin = a_lo if sxmin is None else np.minimum(sxmin, a_lo); sxmax = a_hi if sxmax is None else np.maximum(sxmax, a_hi)
        symin = b_lo if symin is None else np.minimum(symin, b_lo); symax = b_hi if symax is None else np.maximum(symax, b_hi)
    seen = np.isfinite(sxmin); cross = seen & ~((Z[0] > NEAR) & (Z[1] > NEAR) & (Z[2] > NEAR))
    big = 1e9; sxmin, sxmax, symin, symax = (np.clip(np.where(seen, v, 0), -big, big) for v in (sxmin, sxmax, symin, symax))
    x0 = np.floor(sxmin - 0.5 - margin).astype(np.int64); x1 = np.ceil(sxmax - 0.5 + margin).astype(np.int64)
    y0 = np.floor(symin - 0.5 - margin).astype(np.int64); y1 = np.ceil(symax - 0.5 + margin).astype(np.int64)
    ok = seen & (x1 >= 0) & (x0 <= W - 1) & (y1 >= 0) & (y0 <= H - 1)
    x0, y0 = np.clip(x0, 0, W - 1), np.clip(y0, 0, H - 1); x1, y1 = np.clip(x1, 0, W - 1), np.clip(y1, 0, H - 1)
    S = np.zeros((H + 1, W + 1), np.int64); S[1:, 1:] = qmask.cumsum(0).cumsum(1)   # summed-area table of the query mask
    idx = np.nonzero(ok)[0]; cnt = S[y1[idx] + 1, x1[idx] + 1] - S[y0[idx], x1[idx] + 1] - S[y1[idx] + 1, x0[idx]] + S[y0[idx], x0[idx]]
    idx = idx[cnt > 0]; qid = -np.ones((H, W), np.int64); qy, qx = np.nonzero(qmask); qid[qy, qx] = np.arange(len(qy))
    P, T = [], []
    area = (x1[idx] - x0[idx] + 1) * (y1[idx] - y0[idx] + 1); order = np.argsort(area); idx = idx[order]; area = area[order]
    s = 0
    while s < len(idx):   # chunks of about 4 million box pixels
        e = s + max(1, int(np.searchsorted(np.cumsum(area[s:]), 4_000_000)))
        t = idx[s:e]; n = (x1[t] - x0[t] + 1) * (y1[t] - y0[t] + 1); tri = np.repeat(t, n); k = np.arange(n.sum()) - np.repeat(np.cumsum(n) - n, n)
        wbox = np.repeat(x1[t] - x0[t] + 1, n); xx = np.repeat(x0[t], n) + k % wbox; yy = np.repeat(y0[t], n) + k // wbox
        q = qid[yy, xx]; keep = q >= 0; P.append(q[keep]); T.append(tri[keep]); s = e
    return (np.concatenate(P) if P else np.zeros(0, np.int64)), (np.concatenate(T) if T else np.zeros(0, np.int64)), qx, qy, int((cross & ok).sum())

def hit_pairs(o, D, K, pix, tri, f):
    """Exact ray-triangle tests for pairs; returns t (inf where no hit) and whether the hit face is a front (or double-sided) face.
    A hit counts only beyond the near plane (depth along the view axis f at least NEAR), as the rasterizer draws it."""
    A, B, Cc = K['A'][tri], K['B'][tri], K['C'][tri]; d = D[pix]; e1, e2 = B - A, Cc - A
    p = np.cross(d, e2); det = (e1 * p).sum(1); ok = np.abs(det) > 1e-18; inv = np.where(ok, 1.0 / np.where(ok, det, 1.0), 0.0)
    s = o - A; u = (s * p).sum(1) * inv; q = np.cross(s, e1); v = (q * d).sum(1) * inv; t = (e2 * q).sum(1) * inv
    hit = ok & (u >= 0) & (v >= 0) & (u + v <= 1) & (t * (d @ f) >= NEAR)
    facing = K['double'][tri] | ((np.cross(e1, e2) * d).sum(1) * K['sign'][tri] < 0)
    return np.where(hit, t, np.inf), facing

def classify(cam, K, qmask):
    """Every queried pixel: 'through' (first facing hit exists), 'back' (only back faces hit), 'between' (no hit)."""
    pix, tri, qx, qy, ncross = candidate_pairs(cam, K, qmask); D = rays(cam, qx, qy); n = len(qx)
    tf, tb = np.full(n, np.inf), np.full(n, np.inf); tp = np.full(n, -1, np.int64)
    for s in range(0, len(pix), 3_000_000):
        p_, t_ = pix[s:s + 3_000_000], tri[s:s + 3_000_000]; t, fc = hit_pairs(cam['pos'], D, K, p_, t_, cam['f'])
        m = np.isfinite(t) & fc
        if m.any():
            o = np.lexsort((t[m], p_[m])); pp, tt, tri_ = p_[m][o], t[m][o], t_[m][o]; first = np.r_[True, pp[1:] != pp[:-1]]
            better = tt[first] < tf[pp[first]]; tf[pp[first][better]] = tt[first][better]; tp[pp[first][better]] = tri_[first][better]
        m = np.isfinite(t) & ~fc
        if m.any(): np.minimum.at(tb, p_[m], t[m])
    cls = np.where(np.isfinite(tf), 'through', np.where(np.isfinite(tb), 'back', 'between'))
    return qx, qy, cls, tf, tp, len(pix), ncross

def edge_test(cam, K, xs, ys, r=EDGE, n=8):
    """For pixels whose centre ray hits a facing surface: per pixel, how many of n rays through points r pixels from its centre (evenly
    round a circle) hit no facing surface. Any at all means a surface ends within r pixels of the centre: the pixel straddles an
    edge, where an exact test and a rasterizer (fixed-point vertices, fill rules) can each decide either way. Returns {(x, y): count}."""
    q = np.zeros((H, W), bool); q[np.asarray(ys), np.asarray(xs)] = True; pix, tri, qx, qy, _ = candidate_pairs(cam, K, q, margin=r + 0.5)
    a = np.arange(n) * 2 * np.pi / n; D = rays(cam, (qx[:, None] + r * np.cos(a)).ravel(), (qy[:, None] + r * np.sin(a)).ravel())
    hit = np.zeros(len(qx) * n, bool)
    for s0 in range(0, len(pix), 400_000):
        P = (pix[s0:s0 + 400_000, None] * n + np.arange(n)).ravel(); Tt = np.repeat(tri[s0:s0 + 400_000], n)
        t, fc = hit_pairs(cam['pos'], D, K, P, Tt, cam['f']); np.logical_or.at(hit, P, np.isfinite(t) & fc)
    miss = (~hit).reshape(-1, n).sum(1); return {(int(x), int(y)): int(k) for x, y, k in zip(qx, qy, miss)}

def clearance(cam, K, px, py, margin=4.0):
    """For one pixel whose ray hits nothing: the nearest pieces, as (piece, clearance in mm, distance along the ray in m)."""
    q = np.zeros((H, W), bool); q[py, px] = True; pix, tri, _, _, _ = candidate_pairs(cam, K, q, margin=margin)
    if not len(tri): return []
    o = cam['pos']; d = rays(cam, [px], [py])[0]; best = {}
    for P0, P1 in ((K['A'], K['B']), (K['B'], K['C']), (K['C'], K['A'])):
        a, b = P0[tri], P1[tri]; u = b - a; w0 = o - a; bb = u @ d; c = (u * u).sum(1); dd = w0 @ d; e = (u * w0).sum(1)
        den = c - bb * bb; t = np.clip(np.where(den > 1e-15, (e - bb * dd) / np.where(den > 1e-15, den, 1), 0), 0, 1)
        for _ in range(2):   # alternate projections: the segment parameter, then the ray parameter, clamped
            s = np.maximum(((a + t[:, None] * u) - o) @ d, 0); t = np.clip((((o + s[:, None] * d) - a) * u).sum(1) / np.maximum(c, 1e-20), 0, 1)
        dist = np.linalg.norm(a + t[:, None] * u - (o + s[:, None] * d), axis=1)
        for i in np.argsort(dist)[:400]:
            nm = K['names'][K['piece'][tri[i]]]
            if nm not in best or dist[i] < best[nm][0]: best[nm] = (float(dist[i]), float(s[i]))
    return [(k, round(v[0] * 1000, 1), round(v[1], 2)) for k, v in sorted(best.items(), key=lambda kv: kv[1][0])[:3]]

# ------------------------------------------------------------------ main
def magenta(path):
    a = np.asarray(Image.open(path).convert('RGB')).astype(np.int16); return (a[..., 0] > 200) & (a[..., 1] < 70) & (a[..., 2] > 200)

def masks(captures, ids):
    """{view id: magenta mask} from a capture folder (VIEW_ID.png) or a .npz written by --pack."""
    if captures.endswith('.npz'):
        z = np.load(captures); return {v: np.unpackbits(z[v])[:W * H].reshape(H, W).astype(bool) for v in ids if v in z.files}
    return {v: magenta(os.path.join(captures, v + '.png')) for v in ids if os.path.exists(os.path.join(captures, v + '.png'))}

def blobs(m):
    lab, n = ndimage.label(m, structure=np.ones((3, 3))); sz = ndimage.sum(m, lab, range(1, n + 1)) if n else np.zeros(0)
    return m, lab, sz

def roof_openings(K, hole, cell=0.02):
    """The roof on a cell-sized grid in plan, and the sky hole two ways.
    From above: where the roof's triangles lie (drawn with PIL), its outline filled in, and the uncovered regions inside the outline:
    the roof's openings. The one at kit.json's sky-hole centre is the sky hole as seen from straight below (area, and how far it reaches).
    Sliced: the roof is a closed mesh, so a point is inside its rock when a vertical line from the point upwards crosses the roof's
    surface an odd number of times. That is tested at every cell centre for horizontal slices 2 cm apart, from the lowest to the
    highest roof vertex near the opening. In a slice, the open region that holds the sky-hole centre is the ring's inside when rock
    surrounds it (it does not reach the grid's edge). The slice kept is the one whose rock ring is thickest at its thinnest point:
    a horizontal disc there, the open region E, is the lid of the hole (its edge is buried in rock)."""
    from PIL import ImageDraw
    sel = K['piece'] == K['names'].index('P01-ROOF'); A, B, Cc = K['A'][sel], K['B'][sel], K['C'][sel]; P = np.vstack([A, B, Cc])
    x0, y0 = np.floor(P[:, :2].min(0)) - 1; x1, y1 = np.ceil(P[:, :2].max(0)) + 1; nx, ny = int(round((x1 - x0) / cell)), int(round((y1 - y0) / cell))
    img = Image.new('1', (nx, ny), 0); d = ImageDraw.Draw(img)
    for a, b, c in zip(A, B, Cc): d.polygon([((a[0] - x0) / cell, (a[1] - y0) / cell), ((b[0] - x0) / cell, (b[1] - y0) / cell), ((c[0] - x0) / cell, (c[1] - y0) / cell)], fill=1, outline=1)
    cov = np.asarray(img, bool); F = ndimage.binary_fill_holes(cov); lab, n = ndimage.label(F & ~cov)
    areas = [round(float(a) * cell * cell, 3) for a in ndimage.sum(F & ~cov, lab, range(1, n + 1))] if n else []
    hc = (int((hole['y'] - y0) / cell), int((hole['x'] - x0) / cell)); sky = int(lab[hc]); R = lab == sky if sky else np.zeros_like(cov)
    reach = None
    if sky: jj, ii = np.nonzero(R); reach = float(np.hypot(x0 + (ii + 0.5) * cell - hole['x'], y0 + (jj + 0.5) * cell - hole['y']).max())
    out = {'x0': float(x0), 'y0': float(y0), 'cell': cell, 'F': F, 'R': R, 'top': float(P[:, 2].max()), 'openings_m2': areas,
           'sky_hole_m2': areas[sky - 1] if sky else None, 'sky_hole_reach_m': reach, 'lid_z': None}
    if not sky: return out
    # the heights where a vertical line through each cell centre crosses the roof's surface
    lo = (np.minimum(np.minimum(A[:, :2], B[:, :2]), Cc[:, :2]) - [x0, y0]) / cell - 0.5; hi = (np.maximum(np.maximum(A[:, :2], B[:, :2]), Cc[:, :2]) - [x0, y0]) / cell - 0.5
    i0, j0, i1, j1 = np.ceil(lo[:, 0]).astype(np.int64), np.ceil(lo[:, 1]).astype(np.int64), np.floor(hi[:, 0]).astype(np.int64), np.floor(hi[:, 1]).astype(np.int64)
    w, h = np.maximum(i1 - i0 + 1, 0), np.maximum(j1 - j0 + 1, 0); m = w * h; k = np.arange(m.sum()) - np.repeat(np.cumsum(m) - m, m)
    tri = np.repeat(np.arange(len(A)), m); jj = np.repeat(j0, m) + k // np.repeat(np.maximum(w, 1), m); ii = np.repeat(i0, m) + k % np.repeat(np.maximum(w, 1), m)
    a, b, c = A[tri], B[tri], Cc[tri]; v0, v1 = b[:, :2] - a[:, :2], c[:, :2] - a[:, :2]; v2 = np.stack([x0 + (ii + 0.5) * cell, y0 + (jj + 0.5) * cell], 1) - a[:, :2]
    den = v0[:, 0] * v1[:, 1] - v1[:, 0] * v0[:, 1]; ok = np.abs(den) > 1e-14; den = np.where(ok, den, 1)
    u = (v2[:, 0] * v1[:, 1] - v1[:, 0] * v2[:, 1]) / den; v = (v0[:, 0] * v2[:, 1] - v2[:, 0] * v0[:, 1]) / den; ins = ok & (u >= 0) & (v >= 0) & (u + v <= 1)
    zc = (a[:, 2] + u * (b[:, 2] - a[:, 2]) + v * (c[:, 2] - a[:, 2]))[ins]; cid = (jj * nx + ii)[ins]; del a, b, c, v0, v1, v2, u, v, tri, jj, ii
    odd = int((np.bincount(cid, minlength=nx * ny) % 2).sum())   # 0 for a closed mesh
    dist = ndimage.distance_transform_edt(~R) * cell; pi = np.clip(((P[:, 0] - x0) / cell).astype(int), 0, nx - 1); pj = np.clip(((P[:, 1] - y0) / cell).astype(int), 0, ny - 1)
    zr = P[dist[pj, pi] <= 0.10, 2]; best = None
    for z in np.arange(np.floor(zr.min() * 50) / 50, zr.max() + 0.02, 0.02):
        rock = (np.bincount(cid, weights=zc > z, minlength=nx * ny) % 2 == 1).reshape(ny, nx); lab, _ = ndimage.label(~rock, structure=np.ones((3, 3)))
        if lab[hc] == 0: continue
        E = lab == lab[hc]
        if E[0].any() or E[-1].any() or E[:, 0].any() or E[:, -1].any(): continue   # open to the rest of the slice: not a ring
        O = ~rock & ~E; ring = float(ndimage.distance_transform_edt(~O)[ndimage.binary_dilation(E) & ~E].min() * cell)
        if best is None or ring > best[1]: best = (float(z), ring, E)
    if best:
        out.update({'lid_z': round(best[0], 2), 'lid_ring_m': best[1], 'lid_m2': float(best[2].sum() * cell * cell),
                    'E': ndimage.binary_dilation(best[2], iterations=2), 'odd_columns': odd})
    return out

def sky_share(cam, qx, qy, S):
    """Which rays (that hit nothing) leave through the sky hole: those that cross the lid's height inside the lid, E (taken 2 cells,
    4 cm, wider: a ray that hits nothing is in open air there, and the rock ring is far thicker than that). A ray that rises past the
    roof's outer edge, or through a gap anywhere else, crosses that height outside the ring."""
    D = rays(cam, qx, qy); out = np.zeros(len(D), bool)
    if S['lid_z'] is None: return out
    o = cam['pos']; dz = D[:, 2]; t = (S['lid_z'] - o[2]) / np.where(np.abs(dz) > 1e-12, dz, np.inf); ok = t > 0
    i = np.floor((o[0] + t * D[:, 0] - S['x0']) / S['cell']); j = np.floor((o[1] + t * D[:, 1] - S['y0']) / S['cell']); H_, W_ = S['E'].shape
    ok &= (i >= 0) & (j >= 0) & (i < W_) & (j < H_); i, j = np.where(ok, i, 0).astype(np.int64), np.where(ok, j, 0).astype(np.int64)
    out[ok] = S['E'][j[ok], i[ok]]
    return out

def main():
    ap = argparse.ArgumentParser(); ap.add_argument('captures'); ap.add_argument('shots'); ap.add_argument('out')
    ap.add_argument('--all-pixels', action='store_true'); ap.add_argument('--check', type=int, default=0); ap.add_argument('--kit-only', action='store_true'); ap.add_argument('--kit', default=KIT)
    ap.add_argument('--pack', action='store_true'); a = ap.parse_args()
    shots = {s['id']: s for s in json.load(open(a.shots))}
    if a.pack:   # the magenta masks only, one packed bit array per view (a 1280 x 720 mask is 115,200 bytes before compression)
        M = masks(a.captures, sorted(shots)); np.savez_compressed(a.out, **{v: np.packbits(m.ravel()) for v, m in M.items()})
        print('packed', len(M), 'views,', sum(int(m.sum()) for m in M.values()), 'magenta px ->', a.out, os.path.getsize(a.out), 'bytes'); return
    K = load_kit(a.kit); hole = json.load(open(os.path.join(a.kit, 'kit.json')))['sky_hole']; S = roof_openings(K, hole)
    rep = {'what': __doc__.split('\n\n')[1].replace('\n', ' '), 'kit': os.path.relpath(a.kit, REPO), 'triangles': int(len(K['A'])), 'pieces': K['names'],
           'camera': {'hfov_deg': HFOV, 'size': [W, H], 'near_m': NEAR, 'up': 'kit +Z'}, 'pinhole_px_under': PIN, 'sky_hole': {'kit_json_circle': hole, 'roof_openings_m2': S['openings_m2'], 'sky_hole_m2': S['sky_hole_m2'], 'sky_hole_reach_from_kit_json_centre_m': round(S['sky_hole_reach_m'], 2) if S['sky_hole_reach_m'] else None,
           'roof_top_m': round(S['top'], 3), 'lid_height_m': S['lid_z'], 'lid_rock_ring_at_least_m': round(S['lid_ring_m'], 2) if S['lid_z'] else None,
           'lid_m2': round(S['lid_m2'], 2) if S['lid_z'] else None, 'roof_columns_crossing_its_surface_an_odd_number_of_times': S.get('odd_columns'),
           'how': "the roof sliced horizontally every 2 cm (a point is in rock when a vertical line from it crosses the roof's surface an odd number of times, tested at 2 cm cell centres); the slice whose rock rings the sky hole's centre most thickly is the lid. A ray that hits nothing is sky when it crosses the lid's height inside the ring"}, 'captures_kit_only': a.kit_only, 'views': {}}
    tot = {'views': 0, 'views_with_magenta': 0, 'magenta_px': 0, 'traced_px': 0, 'through': 0, 'edge': 0, 'back': 0, 'between': 0, 'between_through_sky_hole': 0, 'pinholes': 0, 'pinhole_px': 0,
           'pinholes_through_a_piece': 0, 'pinholes_at_a_surface_edge': 0, 'pinholes_back_faces_only': 0, 'pinholes_between_pieces': 0, 'check_px': 0, 'check_px_hitting_a_surface': 0, 'check_px_inside_a_surface': 0}
    rng = np.random.default_rng(1)
    M = masks(a.captures, sorted(shots)); rep['captures'] = os.path.basename(a.captures.rstrip('/'))
    for vid in sorted(M):
        m, lab, sz = blobs(M[vid]); tot['views'] += 1; tot['magenta_px'] += int(m.sum()); tot['views_with_magenta'] += int(m.any())
        small = [i + 1 for i, s in enumerate(sz) if s < PIN]; q = np.isin(lab, small) if not a.all_pixels else m
        v = {'magenta_px': int(m.sum()), 'blobs': int(len(sz)), 'pinholes': len(small)}; cam = camera(shots[vid]['pos'], shots[vid]['at'])
        if a.check:   # the camera the other way round: pixels that show something should have a surface on their ray
            cy, cx = np.nonzero(~m); keep = ~((cx >= 1040) & (cy >= 360)) | a.kit_only; cy, cx = cy[keep], cx[keep]; pick = rng.choice(len(cx), min(a.check, len(cx)), replace=False)
            cm = np.zeros((H, W), bool); cm[cy[pick], cx[pick]] = True; cqx, cqy, ccls, _, _, _, _ = classify(cam, K, cm)
            v['check_px'] = int(len(ccls)); v['check_px_hitting_a_surface'] = int((ccls == 'through').sum()); tot['check_px'] += v['check_px']; tot['check_px_hitting_a_surface'] += v['check_px_hitting_a_surface']
            hs = np.nonzero(ccls == 'through')[0]   # the same edge test on them: how many lie inside a surface, as a crack would
            et = edge_test(cam, K, cqx[hs], cqy[hs]) if len(hs) else {}; v['check_px_inside_a_surface'] = sum(1 for k in et.values() if k == 0); tot['check_px_inside_a_surface'] += v['check_px_inside_a_surface']
            fpx = W / 2 / cam['th']   # pixels per radian at the centre of the frame
            miss = [(int(x), int(y), str(c)) for x, y, c in zip(cqx, cqy, ccls) if c != 'through'][:20]   # what a sampled pixel without a surface sits next to
            v['check_misses'] = [{'px': [x, y], 'ray': c, 'nearest_edges_px': [(nm, round(mm / 1000 / max(dm, 1e-6) * fpx, 2)) for nm, mm, dm in clearance(cam, K, x, y)]} for x, y, c in miss]
        if q.any():
            qx, qy, cls, tf, tp, npairs, ncross = classify(cam, K, q); cls = cls.astype('<U8'); edge_ex = []
            th_ = np.nonzero(cls == 'through')[0]
            if len(th_):   # a facing hit at the centre: inside the surface, or at its edge?
                et = edge_test(cam, K, qx[th_], qy[th_])
                for i in th_:
                    k = et[(int(qx[i]), int(qy[i]))]
                    if k:
                        cls[i] = 'edge'
                        if len(edge_ex) < 20: edge_ex.append({'px': [int(qx[i]), int(qy[i])], 'hit_m': round(float(tf[i]), 3), 'mesh': K['mesh_names'][K['mesh'][tp[i]]], 'rays_half_a_pixel_out_hitting_nothing': f'{k} of 8'})
            if edge_ex: v['edge_examples'] = edge_ex
            for c in ('through', 'edge', 'back', 'between'): tot[c] += int((cls == c).sum()); v[c + '_px'] = int((cls == c).sum())
            sky = sky_share(cam, qx, qy, S) & (cls == 'between'); v['between_through_sky_hole_px'] = int(sky.sum()); tot['between_through_sky_hole'] += int(sky.sum())
            tot['traced_px'] += int(len(qx)); v['pairs_tested'] = int(npairs); v['triangles_crossing_near_plane'] = ncross
            look = {(int(x), int(y)): c for x, y, c in zip(qx, qy, cls)}; pl = []
            for b in small:
                ys, xs = np.nonzero(lab == b); cs = [look[(int(x), int(y))] for x, y in zip(xs, ys)]
                kind = 'through a piece' if 'through' in cs else ('back faces only' if 'back' in cs else ('at a surface edge' if 'edge' in cs else 'between pieces'))
                mid = len(xs) // 2; pl.append({'px': int(len(xs)), 'at': [int(xs.mean().round()), int(ys.mean().round())],
                                               'touches_frame_edge': bool(xs.min() == 0 or ys.min() == 0 or xs.max() == W - 1 or ys.max() == H - 1),
                                               'pixels': {c: cs.count(c) for c in set(cs)}, 'kind': kind,
                                               'nearest_pieces_mm_at_m': clearance(cam, K, int(xs[mid]), int(ys[mid])) if kind == 'between pieces' else None})
                tot['pinholes'] += 1; tot['pinhole_px'] += int(len(xs)); tot['pinholes_' + kind.replace(' ', '_')] += 1
            v['pinhole_list'] = pl
            if ((cls == 'through') | (cls == 'back')).any():
                bad = np.nonzero((cls == 'through') | (cls == 'back'))[0][:20]; v['not_between_examples'] = [[int(qx[i]), int(qy[i]), str(cls[i]), round(float(tf[i]), 3), K['names'][K['piece'][tp[i]]] if tp[i] >= 0 else None] for i in bad]
        rep['views'][vid] = v
        if v.get('pinholes') or v.get('through_px') or v.get('edge_px') or v.get('back_px'): print(vid, {k: x for k, x in v.items() if k != 'pinhole_list'}, [(b['px'], b['at'], b['kind'], b['nearest_pieces_mm_at_m']) for b in v.get('pinhole_list', [])], flush=True)
    rep['total'] = tot; json.dump(rep, open(a.out, 'w'), indent=1); print(json.dumps(tot))

if __name__ == '__main__':
    main()
