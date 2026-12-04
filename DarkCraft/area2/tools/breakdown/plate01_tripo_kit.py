#!/usr/bin/env python3
"""Plate 01 Shard Fall: fit the Tripo GLBs of the structural map pieces back onto the 2D map and assemble the plate.

For each GLB (Map_Pieces/tripo_in): square its footprint to the axes (minimum-area rectangle), choose the quarter turn whose
tall geometry best matches the map's walls for its piece, stretch it to the piece's exact footprint (seams butt), put the floor
at z 0 and the wall tops at 6 m (the roof sits there), and place it in plan coordinates (metres, north up). The roof is fitted
to the room's outline. Then: renders (fit over the map, aerial, exploded, walking height, the plate camera) and a game kit
(per-piece GLBs in plan coordinates at their sources' full density as LOD0, 4K colour) with a placement record. --budget N caps
the triangles per piece as the kit did before road step 3 (welding each mesh first, road step 4). After the export every piece is
checked to be one closed, consistently wound surface (plate01_kit_watertight.py, written to kit/watertight.json); the build stops
if one is not. Shading (road step 5): one normal per position, so no seam lines, except across the real creases where one shared
normal would shade worst, which are hard edges; the triangle-scale crumple smoothed out while every real crease stays sharp
(shading_normals, plate01_creases.py). The dressing's coded props (candles, flames, fungus caps, brass pegs and wires, clay
posts) are flat-shaded primitives in the build: after placement their rims are rounded (the fungus caps remade) and each is
shaded with one normal per position, and whatever rests on something is moved back to the exact gap it had (a fungus cap or a
candle stub to the rock, a flame to its candle, each end of a brass wire to its pegs; plate01_prop_shading.py, plate01_mesh_gap.py).
Every exported tangent is made perpendicular to its normal (plate01_glb_tangents.py). The measures go to kit.json under
shading_normals and tangents_made_perpendicular.
Walls at true proportions (road step 6 on): the walls named in KIT_TRUE_WALLS (default P01-N,P01-S,P01-W,P01-NE: step 6 P01-N, step 7 P01-S, step 8 P01-W,
step 9 P01-NE) go back to a height-to-width stretch of at most 1.2 after the raise, and the roof's rim is bent down onto their tops
(plate01_roof_bend.py). Over P01-NE, whose face stands back from the roof's edge, the rim is first drawn out over the wall and down onto
its top, as rigid as possible (plate01_roof_draw.py, rule 8), on the unbent roof; the bends follow (kit.json's pieces record
true_proportions and the roof rim_bent_onto). --raised-walls builds the kit as it was before. --plate-then-export renders
only the plate camera (and its void share), then exports.

    python3 plate01_tripo_kit.py  ->  Map_Pieces/kit/{P01-*.glb, kit.json, watertight.json, renders/*.png, Plate01_Tripo_Kit.blend}
"""
import json, math, os, sys, glob
import numpy as np, cv2
import bpy, bmesh
from mathutils import Vector, Matrix

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); sys.path.insert(0, HERE)
import plate01_map_pieces as MP   # the map raster and piece bounds
import cam as CAMLIB
import plate01_creases as CR   # road step 5: the real creases, and smoothing that stops at them
import plate01_prop_shading as PS   # road step 5: the dressing's coded props, rims rounded and smooth-shaded
B = os.path.join(AREA, 'breakdown', 'plate01'); MPD = os.path.join(B, 'Map_Pieces'); IN = os.path.join(MPD, 'tripo_in')
OUT = os.path.join(MPD, 'kit'); RND = os.environ.get('KIT_RND') or os.path.join(OUT, 'renders'); os.makedirs(RND, exist_ok=True)   # KIT_RND: render elsewhere (comparisons)
PIECES = {p['id']: p for p in json.load(open(os.path.join(MPD, 'pieces.json')))['pieces']}
ID = {'0a5559c5': 'P01-ROOF', '2f8c737a': 'P01-SE', '3b17c9e1': 'P01-E', '889b7ad0': 'P01-SW', '9f3d04af': 'P01-S',
      'abf2b4df': 'P01-NE', 'de545d14': 'P01-C', 'f1bf264e': 'P01-N', 'f785bede': 'P01-NW', 'f8fd0aa9': 'P01-W'}   # identified by eye from the renders
WALL_TOP, TEX = 6.0, 2048; ROOF_RISE = 5.5
BUDGET = int(sys.argv[sys.argv.index('--budget') + 1]) if '--budget' in sys.argv else None   # road step 3: LOD0 ships each source's full density (no cap)
PLATE_THEN_EXPORT = '--plate-then-export' in sys.argv   # road step 6: render the plate camera only (and its void share), then rebuild the GLBs and kit.json
QUICK = '--quick' in sys.argv; ONLY_PLATE = '--only-plate' in sys.argv or PLATE_THEN_EXPORT; EXPORT_ONLY = '--export-only' in sys.argv   # --export-only: keep the renders on disk, rebuild the GLBs and kit.json
def feeds_base_color(n, depth=4):
    """True when an image node's colour reaches a shader's Base Color input, directly or through a few mix or colour nodes."""
    if n.type != 'TEX_IMAGE': return False
    frontier = [n]
    for _ in range(depth):
        nxt = []
        for nd in frontier:
            for out in nd.outputs:
                for l in out.links:
                    if l.to_socket.name == 'Base Color': return True
                    nxt.append(l.to_node)
        frontier = nxt
    return False
def cap_images(obs_, base_cap, other_cap):
    """Shrink images to the size the kit ships, right after import. The 8K sources cost several GB of RAM; the exports are the same."""
    seen = set()
    for o_ in obs_:
        for m in (o_.data.materials if hasattr(o_.data, 'materials') else []):
            for n in (m.node_tree.nodes if m and m.node_tree else []):
                if n.type == 'TEX_IMAGE' and n.image and n.image.name not in seen:
                    seen.add(n.image.name); lim = base_cap if feeds_base_color(n) else other_cap
                    if max(n.image.size) > lim: n.image.scale(lim, lim)
def log(*a): print('[kit]', *a, flush=True)

# ------------------------------------------------------------------ the map's expectation: what is tall in each piece
inside, tun, room, rock = MP.masks(); PPM = MP.PPM
ox = sum(MP.FT['SF-OUT']['x']) / 2; tall_px = (inside == 0).astype(np.uint8)
cv2.ellipse(tall_px, MP.px(ox, 5.4), (int(1.7 * PPM), int(1.3 * PPM)), 0, 0, 360, 1, -1)   # the outcrop stands tall
def expected_tall(b, cell):
    (x0, x1), (y0, y1) = b['x'], b['y']; nx, ny = int(round((x1 - x0) / cell)), int(round((y1 - y0) / cell)); E = np.zeros((ny, nx), bool)
    for j in range(ny):
        for i in range(nx):
            u, v = MP.px(x0 + (i + 0.5) * cell, y0 + (j + 0.5) * cell)
            E[j, i] = tall_px[min(max(v, 0), tall_px.shape[0] - 1), min(max(u, 0), tall_px.shape[1] - 1)] > 0
    return E
def plan_mask(mask_px, b, cell):
    (x0, x1), (y0, y1) = b['x'], b['y']; nx, ny = int(round((x1 - x0) / cell)), int(round((y1 - y0) / cell))
    xs = x0 + (np.arange(nx) + 0.5) * cell; ys = y0 + (np.arange(ny) + 0.5) * cell
    u = np.clip(np.round((xs - MP.X0) * PPM).astype(int), 0, mask_px.shape[1] - 1); v = np.clip(np.round((MP.Y1 - ys) * PPM).astype(int), 0, mask_px.shape[0] - 1)
    return mask_px[v][:, u] > 0
ROOF_B = {'x': [float(MP.O[:, 0].min() - MP.BAND), float(MP.O[:, 0].max() + MP.BAND)], 'y': [float(MP.O[:, 1].min() - MP.BAND), float(MP.O[:, 1].max() + MP.BAND)]}
roof_px = cv2.dilate(inside, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (int(MP.BAND * PPM) * 2 + 1,) * 2))
def expected_roof(b, cell):
    (x0, x1), (y0, y1) = b['x'], b['y']; nx, ny = int(round((x1 - x0) / cell)), int(round((y1 - y0) / cell)); E = np.zeros((ny, nx), bool)
    for j in range(ny):
        for i in range(nx):
            u, v = MP.px(x0 + (i + 0.5) * cell, y0 + (j + 0.5) * cell); E[j, i] = roof_px[min(max(v, 0), roof_px.shape[0] - 1), min(max(u, 0), roof_px.shape[1] - 1)] > 0
    return E

# ------------------------------------------------------------------ fitting
def mesh_arrays(o):
    me = o.data; n = len(me.vertices); V = np.zeros(n * 3, np.float32); me.vertices.foreach_get('co', V); V = V.reshape(-1, 3)
    M = np.array(o.matrix_world); V = V @ M[:3, :3].T + M[:3, 3]
    F = len(me.polygons); Nrm = np.zeros(F * 3, np.float32); me.polygons.foreach_get('normal', Nrm); Ctr = np.zeros(F * 3, np.float32); me.polygons.foreach_get('center', Ctr)
    Ar = np.zeros(F, np.float32); me.polygons.foreach_get('area', Ar); Nrm = (Nrm.reshape(-1, 3) @ M[:3, :3].T); Ctr = Ctr.reshape(-1, 3) @ M[:3, :3].T + M[:3, 3]
    return V, Nrm / np.maximum(np.linalg.norm(Nrm, axis=1, keepdims=True), 1e-9), Ctr, Ar

SHADE_PASSES = 2   # one pass left faint facets on large triangles under a raking light (road step 5, C18 and C19); three start to soften form
NORMAL_GUARD = '--normal-guard' in sys.argv   # road step 5: off (see shading_normals)
def shading_normals(me, passes=SHADE_PASSES, guard=NORMAL_GUARD, creases=True):
    """Road step 5: normals for smooth shading, set as the mesh's custom normals per corner (the exporter writes them, and its
    tangents follow them). The import splits each mesh along its UV seams, and the copies at a seam carried different normals, so
    every seam showed as a hard line; here the corners at one position share one normal (a wedge), except across a hard crease.
    A wedge's normal is the mean of its faces weighted by their corner angles (independent of how the surface is cut into
    triangles), then averaged `passes` times with its neighbours', which takes out the triangle-scale crumple of the generated
    surfaces: on the walls neighbouring faces meet at a median 8-16 degrees, folding at random, and normals that followed every
    fold drew each triangle as a facet. The averaging never crosses a real crease (with creases=True): the long, smooth lines of
    sharp edges that plate01_creases.py finds (flagstone joints, strata lips, the roof's rims). Some crease edges, within
    plate01_creases.HARD_SHARE of the interior edges (under the road's 2% limit on hard edges), are hard edges: each side keeps
    its own normals, so the shading of the side in shadow does not take light from the lit side. They are spent where one shared
    normal would shade worst (plate01_creases.pick_hard: sharp creases on large triangles first). The other crease edges are
    soft: one normal per position, which turns the shading across the crease within the triangles touching it (a bevel one
    triangle wide, 5-20 cm here). The normals are stored as free (float) normals per corner, exactly. Returns the measures of the change,
    among them the share of corners shaded as facing away (normal more than 90 degrees from its own triangle): averaging across a
    sharp fold turns some, on small triangles that cover 0.1-1.4% of a piece's surface. With guard=True (--normal-guard) such
    normals are moved back, by the smallest step that clears them, toward the wedge's unsmoothed normal or the centre of the
    smallest cone holding its triangles' normals. Road step 5 tried it (on one normal per position, averaged everywhere) and left
    it off: it cleared most of those corners, but it turned normals by up to 172 degrees over 1.4-9.3% of each piece's surface
    (the triangles round the moved vertices), and there the shading went dark (the step 5 evidence, guard_change.jpg)."""
    nv = len(me.vertices); P = np.zeros(nv * 3, np.float32); me.vertices.foreach_get('co', P); P = P.reshape(-1, 3)
    me.calc_loop_triangles(); m = len(me.loop_triangles); T = np.zeros(m * 3, np.int32); me.loop_triangles.foreach_get('vertices', T); T = T.reshape(-1, 3).astype(np.int64)
    L = np.zeros(m * 3, np.int32); me.loop_triangles.foreach_get('loops', L); L = L.reshape(-1, 3)
    assert len(me.loops) == 3 * m and len(np.unique(L)) == 3 * m, 'shading_normals expects a mesh of triangles'   # one corner per loop
    _, gid = np.unique(np.ascontiguousarray(P).view(np.dtype((np.void, 12))).ravel(), return_inverse=True); gid = gid.ravel(); k = int(gid.max()) + 1; G = gid[T]
    X = P.astype(np.float64); A, B_, C = X[T[:, 0]], X[T[:, 1]], X[T[:, 2]]
    fn = np.cross(B_ - A, C - A); fl = np.linalg.norm(fn, axis=1); fn = np.where(fl[:, None] > 1e-20, fn / np.maximum(fl, 1e-30)[:, None], 0.0)
    Xg = np.zeros((k, 3)); Xg[gid] = X   # one row per position: the crease finder walks positions, not mesh vertices
    n, W, crec, n0 = CR.shade(Xg, G, fn, passes, creases)
    # corners facing away, and the guard (off unless guard=True): no corner left facing away from its own triangle where one wedge normal can face them all
    cw = W.ravel(); ct = np.repeat(np.arange(m), 3); keep = fl[ct] > 1e-20; cw, ct = cw[keep], ct[keep]
    away = lambda v: float(((v[cw] * fn[ct]).sum(1) < 0).mean())
    md = np.full(len(n), np.inf); np.minimum.at(md, cw, (n[cw] * fn[ct]).sum(1)); flag = np.flatnonzero(md < 0) if guard else np.zeros(0, np.int64); away_smoothed = away(n)
    o_ = np.argsort(cw, kind='stable'); cws, cts = cw[o_], ct[o_]; lo_, hi_ = np.searchsorted(cws, flag), np.searchsorted(cws, flag, side='right')
    def centre(Fn, c):   # the centre of the smallest cone holding the unit vectors Fn (Badoiu-Clarkson steps toward the farthest)
        for it in range(60): f = Fn[np.argmin(Fn @ c)]; c = c + (f - c) / (it + 2); c = c / np.linalg.norm(c)
        return c
    no_fit = 0
    for i, p in enumerate(flag):
        Fn = fn[cts[lo_[i]:hi_[i]]]; best = None
        for tgt in (n0[p], None):
            tgt = centre(Fn, n0[p].copy()) if tgt is None else tgt
            for a in np.linspace(0.1, 1.0, 10):
                c = (1 - a) * n[p] + a * tgt; c = c / np.linalg.norm(c)
                if (Fn @ c).min() >= 0: best = c; break
            if best is not None: break
        if best is None: no_fit += 1; best = tgt if (Fn @ tgt).min() > (Fn @ n[p]).min() else n[p]
        n[p] = best
    if 'custom_normal' in me.attributes: me.attributes.remove(me.attributes['custom_normal'])   # the import's custom normals (compressed per corner)
    cn = np.zeros((3 * m, 3), np.float32); cn[L.ravel()] = n[W.ravel()]
    a_ = me.attributes.new('custom_normal', 'FLOAT_VECTOR', 'CORNER'); a_.data.foreach_set('vector', cn.ravel()); me.update()   # free normals per corner, exact
    Nc = n[W]; turn = np.degrees(np.arccos(np.clip(np.concatenate([(Nc[:, i] * Nc[:, j]).sum(1) for i, j in ((0, 1), (1, 2), (2, 0))]), -1, 1)))
    return {'positions': k, 'vertices': nv, 'wedges': int(len(np.unique(cw))), 'passes': passes, 'creases': crec,
            'normal_turn_along_a_triangle_side_deg_p50_p99': [round(float(np.percentile(turn, q)), 2) for q in (50, 99)],
            'corners_facing_away_share': {'unsmoothed': round(away(n0), 5), 'smoothed': round(away_smoothed, 5), 'exported': round(away(n), 5)},
            'wedges_with_a_corner_facing_away': int((md < 0).sum()), 'guard': 'on' if guard else 'off',
            'wedges_moved_by_the_guard': int(len(flag)), 'wedges_no_single_normal_can_face_all_their_triangles': no_fit}

NEED = None
def fit(o, pid):
    V, Nrm, Ctr, Ar = mesh_arrays(o); roof = pid == 'P01-ROOF'
    s = 1000.0 / max(np.ptp(V[:, 0]), np.ptp(V[:, 1])); hull = cv2.convexHull((V[:, :2] * s).astype(np.float32))
    (cx, cy), (rw, rh), ang = cv2.minAreaRect(hull); cx, cy, rw, rh = cx / s, cy / s, rw / s, rh / s; th0 = math.radians(ang)
    up = Nrm[:, 2] > 0.85; zt = float(np.percentile(V[:, 2], 98))
    if roof: zf = float(V[:, 2].min())
    else:
        zs, ws = Ctr[up, 2], Ar[up]; low = zs < V[:, 2].min() + 0.6 * (zt - V[:, 2].min()); h, e = np.histogram(zs[low], bins=200, weights=ws[low]); zf = float(e[np.argmax(h)] + (e[1] - e[0]) / 2)
    b = ROOF_B if roof else PIECES[pid]['bounds_m']; cell = 0.25 if roof else 0.1
    E = expected_roof(b, cell) if roof else expected_tall(b, cell); best = None
    for k in range(4):
        th = -th0 + k * math.pi / 2; c, sn = math.cos(th), math.sin(th); X = V[:, 0] - cx; Y = V[:, 1] - cy; U = c * X - sn * Y; W = sn * X + c * Y
        lu, lw = (rw, rh) if k % 2 == 0 else (rh, rw); (x0, x1), (y0, y1) = b['x'], b['y']; sx, sy = (x1 - x0) / lu, (y1 - y0) / lw
        PX = x0 + (U + lu / 2) * sx; PY = y0 + (W + lw / 2) * sy; ny, nx = E.shape
        ii = np.clip(((PX - x0) / cell).astype(int), 0, nx - 1); jj = np.clip(((PY - y0) / cell).astype(int), 0, ny - 1)
        if roof: G = np.zeros_like(E); G[jj, ii] = True; G = cv2.dilate(G.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0
        else:
            Hm = np.full(E.shape, -1e9); np.maximum.at(Hm, (jj, ii), V[:, 2]); G = Hm > zf + 0.4 * (zt - zf)
        iou = float((G & E).sum() / max(1, (G | E).sum())) if E.any() else float(G.sum() == 0)
        if best is None or iou > best['iou']: best = {'k': k, 'th': th, 'sx': sx, 'sy': sy, 'lu': lu, 'lw': lw, 'iou': iou, 'G': G}
    # adjust, don't distort: one uniform scale for x and y (the model keeps its proportions), placed where its walls best meet the
    # plan's walls and its floor best covers its piece of the map; pieces may overlap their neighbours a little
    th = best['th']; c, sn = math.cos(th), math.sin(th); X = V[:, 0] - cx; Y = V[:, 1] - cy; U = c * X - sn * Y; W = sn * X + c * Y
    (x0, x1), (y0, y1) = b['x'], b['y']; s0 = math.sqrt(best['sx'] * best['sy']); tcx, tcy = (x0 + x1) / 2, (y0 + y1) / 2; pad = 2.0
    win = {'x': [x0 - pad, x1 + pad], 'y': [y0 - pad, y1 + pad]}; cw = 0.2
    Ew = plan_mask(roof_px if roof else tall_px, win, cw); Fw = plan_mask(inside, win, cw) & plan_mask(np.ones_like(inside), win, cw)
    (wx0, wx1), (wy0, wy1) = win['x'], win['y']; tile = np.zeros_like(Ew); tile[int(pad / cw):int((pad + y1 - y0) / cw), int(pad / cw):int((pad + x1 - x0) / cw)] = True
    Fw = Fw & tile; Ew_t = Ew & cv2.dilate(tile.astype(np.uint8), np.ones((9, 9), np.uint8)).astype(bool); ny, nx = Ew.shape
    last = NEED is not None and pid == 'P01-C'
    if last:   # placed last: cover its own floor and whatever floor the placed neighbours leave open around it
        ys_ = ((wy0 + (np.arange(ny) + 0.5) * cw - MP.Y0) / 0.2).astype(int); xs_ = ((wx0 + (np.arange(nx) + 0.5) * cw - MP.X0) / 0.2).astype(int)
        Fw = Fw | NEED[np.clip(ys_, 0, NEED.shape[0] - 1)][:, np.clip(xs_, 0, NEED.shape[1] - 1)]
    thr = zf + 0.4 * (zt - zf); hi = V[:, 2] > thr; step = max(1, len(U) // 30000)
    Ua, Wa, Ut, Wt = U[::step], W[::step], U[hi][::max(1, int(hi.sum()) // 15000)], W[hi][::max(1, int(hi.sum()) // 15000)]
    def grid(PU, PW):
        ii = ((PU - wx0) / cw).astype(int); jj = ((PW - wy0) / cw).astype(int); ok = (ii >= 0) & (ii < nx) & (jj >= 0) & (jj < ny); G_ = np.zeros((ny, nx), bool); G_[jj[ok], ii[ok]] = True
        return G_
    near = cv2.dilate(tile.astype(np.uint8), np.ones((5, 5), np.uint8)).astype(bool); rbest = None
    for ax in s0 * np.linspace(0.85, 1.4 if last else 1.25, 12 if last else 9):
        for ay in s0 * np.linspace(0.85, 1.4 if last else 1.25, 12 if last else 9):
            if max(ax, ay) / min(ax, ay) > 1.2: continue          # a mild stretch at most: the model keeps its look
            for dx in np.arange(-1.5, 1.51, 0.3):
                for dy in np.arange(-1.5, 1.51, 0.3):
                    foot = grid(tcx + dx + ax * Ua, tcy + dy + ay * Wa)
                    if roof: score = float((foot & Ew).sum() / max(1, (foot | Ew).sum()))
                    else:
                        tall = grid(tcx + dx + ax * Ut, tcy + dy + ay * Wt) if len(Ut) else np.zeros_like(foot)
                        cov = float((foot & Fw).sum() / max(1, Fw.sum())); spill = float((foot & ~near).sum() / max(1, tile.sum()))
                        iou_w = float((tall & Ew_t).sum() / max(1, (tall | Ew_t).sum())) if Ew_t.any() else 0.0
                        score = iou_w + 0.8 * cov - (0.02 if last else 0.15) * spill
                    if rbest is None or score > rbest[0]: rbest = (score, ax, ay, dx, dy)
    score, s_x, s_y, dx, dy = rbest; s_xy = math.sqrt(s_x * s_y)
    sz = (ROOF_RISE / max(1e-6, zt - zf)) if roof else (s_xy if (pid == 'P01-C' or zt - zf < 1e-6) else WALL_TOP / (zt - zf))   # the roof: 6 m at its foot to about 11.5 m at the hole rim
    i_, j_ = next(((i, j) for (i, j), n in MP.NAMES.items() if f'P01-{n}' == pid), (0, 0)); zoff = 0.012 * ((i_ + j_) % 2)   # overlapping floors never share a plane
    T0 = Matrix.Translation((-cx, -cy, -zf)); Rz = Matrix.Rotation(th, 4, 'Z'); Sm = Matrix.Diagonal((s_x, s_y, sz, 1.0))
    T1 = Matrix.Translation((tcx + dx, tcy + dy, WALL_TOP if roof else zoff)); o.matrix_world = T1 @ Sm @ Rz @ T0 @ o.matrix_world
    info = {'quarter_turns': best['k'], 'rotation_deg': round(math.degrees(th) % 360, 2), 'scale_xyz': [round(float(s_x), 3), round(float(s_y), 3), round(float(sz), 3)], 'stretch_xy': round(float(max(s_x, s_y) / min(s_x, s_y)), 3),
            'offset_from_piece_centre_m': [round(float(dx), 2), round(float(dy), 2)], 'fit_score': round(score, 3), 'floor_lift_m': zoff,
            'floor_model_z': round(zf, 4), 'top_model_z': round(zt, 4), 'bounds_m': b}
    return info, None, E

def seams(G_by, cell=0.1):
    """Wall agreement along each internal seam: metres of seam where one side is wall and the other is open floor."""
    out = {}
    for (a, bb, axis, val) in [('P01-NW', 'P01-N', 'x', 9.33), ('P01-N', 'P01-NE', 'x', 14.67), ('P01-W', 'P01-C', 'x', 9.33), ('P01-C', 'P01-E', 'x', 14.67),
                              ('P01-SW', 'P01-S', 'x', 9.33), ('P01-S', 'P01-SE', 'x', 14.67), ('P01-SW', 'P01-W', 'y', 9.33), ('P01-W', 'P01-NW', 'y', 15.0),
                              ('P01-S', 'P01-C', 'y', 9.33), ('P01-C', 'P01-N', 'y', 15.0), ('P01-SE', 'P01-E', 'y', 9.33), ('P01-E', 'P01-NE', 'y', 15.0)]:
        if a not in G_by or bb not in G_by: continue
        Ga, Gb = G_by[a], G_by[bb]
        if axis == 'x': pa, pb = Ga[:, -2:].any(1), Gb[:, :2].any(1)
        else: pa, pb = Ga[-2:, :].any(0), Gb[:2, :].any(0)
        n = min(len(pa), len(pb)); out[f'{a}|{bb}'] = round(float((pa[:n] != pb[:n]).sum() * cell), 2)
    return out

# ------------------------------------------------------------------ scene
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
objs, fits, G_by, SRC_TEX = {}, {}, {}, {}
for p in sorted(glob.glob(os.path.join(IN, '*.glb'))):
    key = os.path.splitext(os.path.basename(p))[0][-8:]; pid = ID.get(key)
    if not pid: log('unidentified', p); continue
    before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=p); new = [o for o in bpy.data.objects if o not in before and o.type == 'MESH']
    for o in [o for o in bpy.data.objects if o not in before and o.type != 'MESH']:
        for ch in o.children: mw_ = ch.matrix_world.copy(); ch.parent = None; ch.matrix_world = mw_
        bpy.data.objects.remove(o)
    if len(new) > 1:
        bpy.ops.object.select_all(action='DESELECT')
        for o in new: o.select_set(True)
        bpy.context.view_layer.objects.active = new[0]; bpy.ops.object.join()
    o = new[0]; o.name = pid; o.data.name = pid
    SRC_TEX[pid] = [list(s_) for _, s_ in sorted({n.image.name: n.image.size[:] for m in o.data.materials if m and m.node_tree for n in m.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image}.items())]   # the source's own sizes, recorded before the cap
    cap_images([o], 4096, TEX)   # RAM: ship sizes from the start
    if pid == 'P01-C' and not os.path.exists(os.path.join(MPD, 'floor', 'P01-FLOOR_tripo.glb')): deferred = (o, p); objs[pid] = o; continue   # with the one floor the heap no longer fills gaps: it keeps its plan size
    info, G, E = fit(o, pid); info['source_glb'] = os.path.relpath(p, MPD); info['tris_in'] = sum(len(pg.vertices) - 2 for pg in o.data.polygons)
    info['textures_in'] = SRC_TEX[pid]; fits[pid] = info; objs[pid] = o; G_by[pid] = G
    log(pid, json.dumps({k: v for k, v in info.items() if k not in ('bounds_m',)}, default=float))
def open_floor():
    nyy, nxx = int(round((MP.Y1 - MP.Y0) / 0.2)), int(round((MP.X1 - MP.X0) / 0.2)); cov_ = np.zeros((nyy, nxx), bool)
    for pid_, o_ in objs.items():
        if pid_ in ('P01-ROOF', 'P01-C'): continue
        V_ = mesh_arrays(o_)[0]; ii = ((V_[:, 0] - MP.X0) / 0.2).astype(int); jj = ((V_[:, 1] - MP.Y0) / 0.2).astype(int); ok = (ii >= 0) & (ii < nxx) & (jj >= 0) & (jj < nyy); cov_[jj[ok], ii[ok]] = True
    return plan_mask(inside, {'x': [MP.X0, MP.X1], 'y': [MP.Y0, MP.Y1]}, 0.2) & ~cov_
if 'deferred' in dir():
    o, p = deferred; NEED = open_floor(); log('open floor before the heap piece (m2)', round(float(NEED.sum() * 0.04), 2))
    info, G, E = fit(o, 'P01-C'); info['source_glb'] = os.path.relpath(p, MPD); info['tris_in'] = sum(len(pg.vertices) - 2 for pg in o.data.polygons); info['placed_last'] = 'covers its piece and the open floor round it'
    info['textures_in'] = SRC_TEX['P01-C']; fits['P01-C'] = info; log('P01-C', json.dumps({k: v for k, v in info.items() if k not in ('bounds_m', 'textures_in', 'source_glb')}, default=float))
def footprint_tall(pid, b, cell=0.1):
    (x0, x1), (y0, y1) = b['x'], b['y']; nx, ny = int(round((x1 - x0) / cell)), int(round((y1 - y0) / cell)); V = mesh_arrays(objs[pid])[0]
    ii = ((V[:, 0] - x0) / cell).astype(int); jj = ((V[:, 1] - y0) / cell).astype(int); ok = (ii >= 0) & (ii < nx) & (jj >= 0) & (jj < ny)
    Hm = np.full((ny, nx), -1e9); np.maximum.at(Hm, (jj[ok], ii[ok]), V[ok, 2]); F_ = Hm > -1e8
    return Hm > 0.4 * WALL_TOP, cv2.dilate(F_.astype(np.uint8), np.ones((3, 3), np.uint8)).astype(bool)
G_by = {pid: footprint_tall(pid, PIECES[pid]['bounds_m'])[0] for pid in objs if pid in PIECES and pid != 'P01-ROOF'}
seam_gap = seams(G_by); log('seams (m of disagreement)', seam_gap)
allb = {'x': [MP.X0, MP.X1], 'y': [MP.Y0, MP.Y1]}; cover = np.zeros((int(round((MP.Y1 - MP.Y0) / 0.1)), int(round((MP.X1 - MP.X0) / 0.1))), np.int32)
for pid in G_by: cover += footprint_tall(pid, allb)[1]
room_c = plan_mask(inside, allb, 0.1); floor_gaps = round(float(((cover == 0) & room_c).sum() * 0.01), 2); overlap = round(float(((cover > 1) & room_c).sum() * 0.01), 2)
log('floor not covered by any piece (m2)', floor_gaps, '| floor covered twice (m2)', overlap, '| room floor (m2)', round(float(room_c.sum() * 0.01), 1))

# ------------------------------------------------------------------ one floor for the whole room (the user's choice of the P01-SE style), if it has been made
FLOOR_GLB = os.path.join(MPD, 'floor', 'P01-FLOOR_tripo.glb'); FLOOR_SIZE, FLOOR_T, FLOOR_TOP = 19.0, 0.30, 0.03
if os.path.exists(FLOOR_GLB):
    before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=FLOOR_GLB); new = [o for o in bpy.data.objects if o not in before and o.type == 'MESH']
    for o in [o for o in bpy.data.objects if o not in before and o.type != 'MESH']:
        for ch in o.children: mw_ = ch.matrix_world.copy(); ch.parent = None; ch.matrix_world = mw_
        bpy.data.objects.remove(o)
    fo_ = new[0]; fo_.name = fo_.data.name = 'P01-FLOOR'; cap_images([fo_], 8192, 4096); V, Nrm, Ctr, Ar = mesh_arrays(fo_)
    s_ = 1000.0 / max(np.ptp(V[:, 0]), np.ptp(V[:, 1])); (cx, cy), (rw, rh), ang = cv2.minAreaRect(cv2.convexHull((V[:, :2] * s_).astype(np.float32))); cx, cy, rw, rh = cx / s_, cy / s_, rw / s_, rh / s_
    up = Nrm[:, 2] > 0.85; h, e = np.histogram(Ctr[up, 2], bins=200, weights=Ar[up]); ztop = float(e[np.argmax(h)] + (e[1] - e[0]) / 2); zmin = float(V[:, 2].min())
    sx, sy, sz = FLOOR_SIZE / rw, FLOOR_SIZE / rh, FLOOR_T / max(1e-6, ztop - zmin)
    fx, fy = 20.0 - FLOOR_SIZE / 2, (MP.O[:, 1].min() + MP.O[:, 1].max()) / 2   # east edge on the arch line (x 20), so the R01 passage keeps its own floor
    fo_.matrix_world = Matrix.Translation((fx, fy, FLOOR_TOP)) @ Matrix.Diagonal((sx, sy, sz, 1.0)) @ Matrix.Rotation(-math.radians(ang), 4, 'Z') @ Matrix.Translation((-cx, -cy, -ztop)) @ fo_.matrix_world
    objs['P01-FLOOR'] = fo_
    fits['P01-FLOOR'] = {'source_glb': os.path.relpath(FLOOR_GLB, MPD), 'tris_in': sum(len(pg.vertices) - 2 for pg in fo_.data.polygons), 'scale_xyz': [round(sx, 3), round(sy, 3), round(sz, 3)],
                         'size_m': [FLOOR_SIZE, FLOOR_SIZE, FLOOR_T], 'centre_m': [round(fx, 2), round(fy, 2)], 'top_z': FLOOR_TOP,
                         'what': 'one floor for the whole room (P01-SE style); its top sits 3 cm over the pieces own floors, walls, bench, lip and heap rise through it'}
    log('single floor', json.dumps(fits['P01-FLOOR'], default=float))

# ------------------------------------------------------------------ seat the roof on the walls (turn, scale, move only)
# The fitted roof sat with its lowest point at 6 m, but that point is outside the walls, the shell was tilted 11.5 degrees (high over the
# north-west) and at the walls' inner faces its underside started a median 3.4 m above the wall tops: a band of void all round. Level its
# underside at the walls, let it grow up to 1.1x round the sky hole, and lower it as far as the plate camera and the room allow.
from mathutils.bvhtree import BVHTree
def find_hole(rf):
    RV = mesh_arrays(rf)[0]; c4 = 0.2; rx0, ry0 = RV[:, 0].min(), RV[:, 1].min(); nx4, ny4 = int(np.ptp(RV[:, 0]) / c4) + 3, int(np.ptp(RV[:, 1]) / c4) + 3
    F4 = np.zeros((ny4, nx4), np.uint8); F4[((RV[:, 1] - ry0) / c4).astype(int) + 1, ((RV[:, 0] - rx0) / c4).astype(int) + 1] = 255; F4 = cv2.morphologyEx(F4, cv2.MORPH_CLOSE, np.ones((5, 5), np.uint8))
    cs4, hi4 = cv2.findContours(F4, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE); holes = [c for c, h in zip(cs4, hi4[0]) if h[3] >= 0] if hi4 is not None else []
    hx, hy, hr = 12.0, 12.0, 2.0
    if holes:
        hc = max(holes, key=cv2.contourArea); (hx_, hy_), _ = cv2.minEnclosingCircle(hc); hx, hy = rx0 + (hx_ - 1) * c4, ry0 + (hy_ - 1) * c4; hr = math.sqrt(cv2.contourArea(hc) / math.pi) * c4
    near_h = np.hypot(RV[:, 0] - hx, RV[:, 1] - hy) < hr + 1.5; return float(hx), float(hy), float(hr), float(RV[near_h, 2].max()) if near_h.any() else float(RV[:, 2].max())
def bvh_of(obs_):
    Vs_, Ps_ = [], []
    for o_ in obs_:
        V_ = mesh_arrays(o_)[0]; off = sum(len(v) for v in Vs_); Vs_.append(V_); Ps_ += [[off + i for i in pg.vertices] for pg in o_.data.polygons]
    return BVHTree.FromPolygons([tuple(v) for v in np.vstack(Vs_)], Ps_)
C5 = 0.25; N5 = int(24 / C5); JJ5, II5 = np.mgrid[0:N5, 0:N5]; XX5, YY5 = (II5 + 0.5) * C5, (JJ5 + 0.5) * C5
def seal_grids(rf):
    WB, RB = bvh_of([o_ for p_, o_ in objs.items() if p_ != 'P01-ROOF']), bvh_of([rf]); T_ = np.full((N5, N5), np.nan); U_ = np.full((N5, N5), np.nan)
    for j in range(N5):
        for i in range(N5):
            x, y = (i + 0.5) * C5, (j + 0.5) * C5; h_ = WB.ray_cast(Vector((x, y, 30.0)), Vector((0, 0, -1)), 60.0); u_ = RB.ray_cast(Vector((x, y, -1.0)), Vector((0, 0, 1)), 60.0)
            if h_[0] is not None: T_[j, i] = h_[0].z
            if u_[0] is not None: U_[j, i] = u_[0].z
    F_ = (T_ < 1.6) & ~np.isnan(T_); I_ = (T_ > 3.0) & (cv2.dilate(F_.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0); return T_, U_, F_, I_
def seal_stats(T_, U_, F_, I_):
    g_ = np.clip(U_ - T_, 0, None)
    return {'gap_m_p25_p50_p75': [round(float(v), 2) for v in np.nanpercentile(g_[I_], [25, 50, 75])], 'no_roof_over_wall_faces': round(float(np.isnan(U_[I_]).mean()), 3),
            'ceiling_over_floor_m_p1_p50': [round(float(v), 2) for v in np.nanpercentile(U_[F_], [1, 50])]}
MC0 = json.load(open(os.path.join(B, 'Build', 'Source', 'data', 'matched_camera.json'))); CAM0 = [float(v) for v in CAMLIB.blender_params(MC0)['matrix_cols'][3][:3]]; CAM0[2] += 60.0
rf = objs.get('P01-ROOF')
if rf is not None and '--keep-roof' not in sys.argv:
    M_fit = rf.matrix_world.copy(); T5, U5, F5, I5 = seal_grids(rf); before_ = seal_stats(T5, U5, F5, I5); hx5, hy5, hr5, _ = find_hole(rf)
    near5 = F5 & (np.hypot(XX5 - CAM0[0], YY5 - CAM0[1]) < 6.0); best5 = None; turns5 = {}
    TURN = lambda t_: Matrix.Translation((hx5, hy5, 0)) @ Matrix.Rotation(math.radians(t_), 4, 'Z') @ Matrix.Translation((-hx5, -hy5, 0))
    for turn5 in (0, 90, 180, 270):   # each quarter turn about the sky hole (the hole stays over the heap), each levelled, grown and lowered
        rf.matrix_world = TURN(turn5) @ M_fit; bpy.context.view_layer.update(); U_ = seal_grids(rf)[1] if turn5 else U5
        mm_ = I5 & ~np.isnan(U_)
        if mm_.sum() < 20: continue
        (sa_, sb_, s0_), *_ = np.linalg.lstsq(np.c_[XX5[mm_] - hx5, YY5[mm_] - hy5, np.ones(mm_.sum())], U_[mm_], rcond=None); tb = None
        for f5 in (1.0, 1.05, 1.1):
            x0 = hx5 + (XX5 - hx5) / f5; y0 = hy5 + (YY5 - hy5) / f5; U0 = U_[np.clip((y0 / C5).astype(int), 0, N5 - 1), np.clip((x0 / C5).astype(int), 0, N5 - 1)] - (sa_ * (XX5 - hx5) + sb_ * (YY5 - hy5))
            for dz5 in np.arange(-3.0, 0.51, 0.125):
                U1 = U0 + dz5
                if np.nanmin(U1[near5]) < CAM0[2] + 0.45 or np.nanpercentile(U1[F5], 1) < 5.9: continue   # keep the plate camera under the ceiling and the room 5.9 m tall
                gm = float(np.nanmedian(np.clip(U1 - T5, 0, None)[I5])); nr = float(np.isnan(U1[I5]).mean()); sc5 = gm + 6.0 * nr   # the wall raise can close a gap, not a missing roof
                if tb is None or sc5 < tb[0]: tb = (sc5, f5, float(dz5), turn5, sa_, sb_, s0_, gm, nr)
        if tb:
            turns5[turn5] = {'score': round(tb[0], 3), 'gap_median_m': round(tb[7], 2), 'no_roof_over_wall_faces': round(tb[8], 3), '_cand': tb}
    # the plate camera must still see the sky hole, as the painting does: of the turns whose seat keeps at least 70% of the hole in sight and in frame, the best score wins
    MC5 = CAMLIB.blender_params(MC0); cols5 = [Vector(c_[:3]) for c_ in MC5['matrix_cols']]; CP5 = Vector(CAM0); th5 = 18.0 / MC5['lens']; asp5 = 1376 / 768
    def seat_matrix(c_):
        _, f_, dz_, t_, sa_, sb_, s0_ = c_[:7]; n_ = Vector((-sa_, -sb_, 1.0)).normalized(); R_ = n_.rotation_difference(Vector((0, 0, 1))).to_matrix().to_4x4(); P_ = Vector((hx5, hy5, s0_))
        return Matrix.Translation((0, 0, dz_)) @ Matrix.Translation(P_) @ Matrix.Diagonal((f_, f_, 1.0, 1.0)) @ R_ @ Matrix.Translation(-P_) @ TURN(t_) @ M_fit, n_
    def hole_in_view():   # the hole's opening in the underside (what the camera sees from the room): in frame, and not hidden by the roof's own lobes
        hx_, hy_, hr_, _ = find_hole(rf); RV_ = mesh_arrays(rf)[0]; rr_ = np.hypot(RV_[:, 0] - hx_, RV_[:, 1] - hy_); ring_ = (rr_ > hr_) & (rr_ < hr_ + 1.0)
        zo_ = float(np.percentile(RV_[ring_, 2], 10)) if ring_.any() else float(RV_[:, 2].min()); ht_ = zo_ - 0.1   # just under the opening
        RB_ = bvh_of([rf]); seen = 0; pts = [(0.0, 0.0)] + [(0.6 * hr_ * math.cos(a_), 0.6 * hr_ * math.sin(a_)) for a_ in np.linspace(0, 2 * math.pi, 12, endpoint=False)]
        for ox, oy in pts:
            q_ = Vector((hx_ + ox, hy_ + oy, ht_)); d_ = q_ - CP5; h_ = RB_.ray_cast(CP5, d_.normalized(), d_.length - 0.05)
            if h_[0] is None: seen += 1
        v_ = Vector((hx_, hy_, ht_)) - CP5; zc = -v_.dot(cols5[2]); nx_ = (v_.dot(cols5[0]) / zc) / th5 - 2 * MC5['shift_x']; ny_ = (v_.dot(cols5[1]) / zc) / (th5 / asp5) - 2 * MC5['shift_y'] * asp5
        return seen / len(pts), (zc > 0 and abs(nx_) < 0.95 and abs(ny_) < 0.92), round(ny_, 3)
    for t_, d_ in sorted(turns5.items(), key=lambda kv: kv[1]['score']):
        rf.matrix_world = seat_matrix(d_['_cand'])[0]; bpy.context.view_layer.update(); vis_, inf_, ny_ = hole_in_view()
        d_['plate_camera_sees_hole'] = round(vis_, 2); d_['hole_in_frame'] = bool(inf_); d_['hole_frame_y'] = ny_
    # the fitted orientation puts the hole where the painting has it; another turn wins only if it covers clearly more wall (3 points) and keeps the hole in view
    best5 = turns5[0]['_cand'] if 0 in turns5 else None
    for t_, d_ in sorted(turns5.items(), key=lambda kv: kv[1]['score']):
        if t_ and 0 in turns5 and d_['plate_camera_sees_hole'] >= 0.7 and d_['hole_in_frame'] and turns5[0]['no_roof_over_wall_faces'] - d_['no_roof_over_wall_faces'] >= 0.03:
            best5 = d_['_cand']; break
    for d_ in turns5.values(): d_.pop('_cand', None)
    rf.matrix_world = M_fit; bpy.context.view_layer.update()
    if best5:
        _, f5, dz5, turn5 = best5[:4]; M5, nrm5 = seat_matrix(best5); rf.matrix_world = M5
        bpy.context.view_layer.update(); after_ = seal_stats(*seal_grids(rf))
        fits['P01-ROOF']['seated_on_walls'] = {'quarter_turn_deg': turn5, 'levelled_deg': round(math.degrees(math.acos(max(-1.0, min(1.0, nrm5.z)))), 2), 'grown_xy': f5, 'lowered_m': round(-dz5, 3),
                                               'before': before_, 'after': after_, 'turns_tried': turns5,
                                               'rule': 'each quarter turn about the sky hole, its underside levelled at the walls, grown at most 1.1x and lowered until the gap to the wall tops '
                                                       '(plus six times the share of wall faces with no roof: the wall raise closes gaps, not missing roof) is least; the fitted orientation stays unless another turn covers 3 points more wall and keeps 70% of the opening of the hole in the sight and frame of the plate camera, while the plate camera keeps 0.45 m under the ceiling and the room 5.9 m'}
        log('roof seated on the walls', json.dumps(fits['P01-ROOF']['seated_on_walls'], default=float))
    # then each wall piece grows in height (about its floor) until most of its wall tops meet the roof, by a quarter at most: tops tucked under the roof are hidden
    if best5 and '--keep-walls' not in sys.argv:
        T5, U5, F5, I5 = seal_grids(rf); raised = {}
        for pid_, o_ in objs.items():
            if pid_ in ('P01-ROOF', 'P01-FLOOR', 'P01-C'): continue
            PB = bvh_of([o_]); Tp = np.full((N5, N5), np.nan)
            for j in range(N5):
                for i in range(N5):
                    h_ = PB.ray_cast(Vector(((i + 0.5) * C5, (j + 0.5) * C5, 30.0)), Vector((0, 0, -1)), 60.0)
                    if h_[0] is not None: Tp[j, i] = h_[0].z
            own = I5 & (np.abs(Tp - T5) < 0.05) & ~np.isnan(U5)
            if own.sum() < 8: continue
            need = float(np.percentile(np.clip(U5[own] - T5[own], 0, None), 60)); t_med = float(np.median(T5[own]))
            k_ = min(1.25, (t_med + need) / t_med) if need > 0.1 else 1.0
            if k_ > 1.001:
                o_.matrix_world = Matrix.Diagonal((1.0, 1.0, k_, 1.0)) @ o_.matrix_world; fits[pid_]['scale_xyz'][2] = round(fits[pid_]['scale_xyz'][2] * k_, 3)
                fits[pid_]['raised_to_the_roof'] = round(k_, 3); raised[pid_] = round(k_, 3)
        bpy.context.view_layer.update(); fits['P01-ROOF']['seated_on_walls']['walls_raised_by'] = raised; fits['P01-ROOF']['seated_on_walls']['after_walls_raised'] = seal_stats(*seal_grids(rf))
        log('walls raised to meet the roof', raised, fits['P01-ROOF']['seated_on_walls']['after_walls_raised'])

# ------------------------------------------------------------------ road steps 6-12: walls back at true proportions, the roof's rim bent down onto them
# The raise above stretched the walls up to the roof (P01-N to 1.94 times its mean plan scale in height), which smeared their strata. Each
# wall in KIT_TRUE_WALLS (P01-N at step 6, P01-S at step 7, P01-W at step 8, P01-NE at step 9; the later steps add the others) goes back to a height scale of at most 1.2
# times its mean plan scale, about the floor (z 0) as the raise was, and the roof's rim is bent down onto its top: an S-bend that keeps the
# roof underside's length where it shows (plate01_roof_bend.py). A wall in plate01_roof_draw.WALLS (P01-NE), whose face stands back from the
# roof's edge, has the rim drawn out over it and down onto its top instead, as rigid as possible (rule 8); that runs first, on the unbent
# roof, and the bends follow. --raised-walls keeps the raise (the kit as it was before road step 6).
TRUE_WALLS = [w_ for w_ in os.environ.get('KIT_TRUE_WALLS', 'P01-N,P01-S,P01-W,P01-NE').split(',') if w_ in objs]
OLD_WALLS, RIDE_ = {}, {}   # the true walls before their rescale; the props moved back onto their rock (in the dressing below)
if rf is not None and TRUE_WALLS and '--keep-roof' not in sys.argv and '--keep-walls' not in sys.argv and '--raised-walls' not in sys.argv:
    import plate01_roof_bend as RBEND, plate01_roof_draw as RDRAW
    def world_vf(o_):   # world positions (float64) and the polygons fan-triangulated, as indices of the mesh's own vertices
        F_ = np.array([(pg.vertices[0], pg.vertices[k], pg.vertices[k + 1]) for pg in o_.data.polygons for k in range(1, len(pg.vertices) - 1)], np.int64)
        return mesh_arrays(o_)[0].astype(np.float64), F_
    for pid_ in TRUE_WALLS:
        o_ = objs[pid_]; OLD_WALLS[pid_] = o_.copy(); OLD_WALLS[pid_].data = o_.data.copy()   # the wall as it was (not in the scene): the rock its props stood on
        s_rec = list(fits[pid_]['scale_xyz']); s_act = [float(v_) for v_ in np.linalg.norm(np.array(o_.matrix_world)[:3, :3], axis=1)]   # the world scale per axis as built (kit.json keeps 3 decimals)
        assert max(abs(a_ - b_) for a_, b_ in zip(s_act, s_rec)) < 0.002, (pid_, s_act, s_rec)
        sz_ = min(RBEND.true_z_scale(s_rec), RBEND.true_z_scale(s_act)); k_ = sz_ / s_act[2]
        o_.matrix_world = Matrix.Diagonal((1.0, 1.0, k_, 1.0)) @ o_.matrix_world; fits[pid_]['scale_xyz'][2] = round(sz_, 3)
        fits[pid_]['true_proportions'] = {'height_scale_before': s_rec[2], 'height_scale': round(sz_, 3), 'stretch_before': round(RBEND.stretch(s_rec), 3), 'stretch': round(RBEND.stretch(fits[pid_]['scale_xyz']), 4),
                                          'height_scaled_by': round(k_, 4), 'about': 'the floor (z 0), as the raise was', 'replaces': 'raised_to_the_roof',
                                          'rule': 'the height scale at most 1.2 times the mean of the two plan scales (road plan v3, steps 6-12)'}
        log('wall at true proportions', pid_, fits[pid_]['true_proportions'])
    bpy.context.view_layer.update(); bent = {}
    DRAWN_ = [w_ for w_ in TRUE_WALLS if w_ in RDRAW.WALLS]   # rule 8 first, on the unbent roof; then the S-bends
    for pid_ in DRAWN_ + [w_ for w_ in TRUE_WALLS if w_ not in DRAWN_]:
        others_ = {p_: world_vf(o_) for p_, o_ in objs.items() if p_ not in ('P01-ROOF', 'P01-FLOOR')}
        RV0_, RF_ = world_vf(rf)
        if pid_ in DRAWN_: RV1_, rep_ = RDRAW.draw_rim(RV0_, RF_, others_, pid_)
        else:
            RV1_, rep_, aux_ = RBEND.bend_roof(RV0_, RF_, others_, pid_)
            rep_['measure'] = RBEND.measure(RV0_, RV1_, RF_, others_, pid_, aux_)
        mv_ = np.any(RV1_ != RV0_, axis=1); Mi_ = np.array(rf.matrix_world.inverted()); n_ = len(rf.data.vertices)
        co_ = np.zeros(n_ * 3, np.float32); rf.data.vertices.foreach_get('co', co_); co_ = co_.reshape(-1, 3)
        co_[mv_] = RV1_[mv_] @ Mi_[:3, :3].T + Mi_[:3, 3]   # only the vertices the bend moved are written (the others keep their exact positions)
        rf.data.vertices.foreach_set('co', co_.ravel()); rf.data.update(); bpy.context.view_layer.update()
        rep_['roof_vertices_written'] = int(mv_.sum()); bent[pid_] = rep_
        log('roof rim bent onto' if pid_ not in DRAWN_ else 'roof rim drawn onto', pid_, json.dumps({k2_: v2_ for k2_, v2_ in rep_.items() if k2_ != 'measure'}, default=float))
        if 'measure' in rep_: log('  measured', json.dumps(rep_['measure'], default=float))
    fits['P01-ROOF']['rim_bent_onto'] = bent
    if 'seated_on_walls' in fits['P01-ROOF']: fits['P01-ROOF']['seated_on_walls']['after_true_walls'] = seal_stats(*seal_grids(rf)); log('roof seal after the true walls', fits['P01-ROOF']['seated_on_walls']['after_true_walls'])

# ------------------------------------------------------------------ dressing: the plate's props at their plan marks, dropped onto the kit
BUILD_BLEND = os.path.join(B, 'Build', 'Plate01_Shard_Fall.blend'); DRESS = {}; dress_log = {}; PROPS_SHADED = {}
DRESS_PREFIX = ('C1', 'C2', 'C3', 'F1', 'F2', 'W1', 'doll husk', 'R1 hanging roots')
if os.path.exists(BUILD_BLEND) and '--no-dressing' not in sys.argv:
    with bpy.data.libraries.load(BUILD_BLEND, link=False) as (src, dst): dst.objects = [n for n in src.objects if n.startswith(DRESS_PREFIX)]
    bdir = os.path.dirname(BUILD_BLEND)
    for im in bpy.data.images:
        if im.filepath.startswith('//'): im.filepath = os.path.normpath(os.path.join(bdir, im.filepath[2:]))
    def kit_bvh(exclude=()):
        Vs, Ps = [], []
        for pid_, o_ in objs.items():
            if pid_ in exclude: continue
            V_ = mesh_arrays(o_)[0]; off = sum(len(v) for v in Vs); Vs.append(V_)
            Ps += [[off + i for i in pg.vertices] for pg in o_.data.polygons]
        return BVHTree.FromPolygons([tuple(v) for v in np.vstack(Vs)], Ps)
    KB = kit_bvh(exclude=('P01-ROOF',))
    def ground(x, y, top=12.0):
        hit = KB.ray_cast(Vector((x, y, top)), Vector((0, 0, -1)), 30.0); return hit[0].z if hit[0] is not None else 0.0
    groups = {}
    cap_images([o for o in dst.objects if o is not None and o.type in ('MESH', 'CURVE')], 4096, TEX)   # RAM: the library masters are up to 47 MB each
    for o in dst.objects:
        if o is None: continue
        sc.collection.objects.link(o); o.location.z += 60.0; key = next(p_ for p_ in DRESS_PREFIX if o.name.startswith(p_))
        if key == 'doll husk': key = o.name.split(' (')[0]   # each husk rests on its own
        groups.setdefault(key, []).append(o)
    bpy.context.view_layer.update()
    for key, obs in groups.items():
        meshes = [o for o in obs if o.type in ('MESH', 'CURVE')]
        if not meshes: continue
        if key == 'R1 hanging roots': dress_log[key] = {'objects': len(obs), 'note': 'hangs from the sky hole, kept at its plan height'}; continue
        if key.startswith('doll husk'):   # rest the husk on the heap: lower it until its lowest sample touches the kit
            o = meshes[0]; V_ = mesh_arrays(o)[0][::25]; gaps = np.array([vz - ground(vx, vy, vz + 3.0) for vx, vy, vz in V_])
            dz = -float(np.percentile(gaps, 2)) + 0.02
            dxy = (0.0, 0.0)
        else:   # candles, fungus, frame: the foot sits on the kit floor or bench under its centre; a mark inside a generated wall steps out toward the room
            pts = np.vstack([np.array([tuple(o.matrix_world @ Vector(c)) for c in o.bound_box]) for o in meshes]); cx_, cy_ = pts[:, :2].mean(0); zlow = pts[:, 2].min()
            to_c = Vector((12.0 - cx_, 12.0 - cy_)); to_c = to_c.normalized() if to_c.length > 1e-6 else Vector((0, 0)); dxy = (0.0, 0.0); gz = None
            for k_ in range(0, 31):
                x_, y_ = cx_ + to_c.x * 0.1 * k_, cy_ + to_c.y * 0.1 * k_; g_ = ground(x_, y_, 1.2)
                if g_ < 0.65: gz = g_; dxy = (x_ - cx_, y_ - cy_); break
            if gz is None: gz = ground(cx_, cy_, zlow + 0.6)
            dz = gz - zlow + 0.005
        for o in obs: o.location.x += dxy[0]; o.location.y += dxy[1]; o.location.z += dz
        settle = 0.0
        if not key.startswith('doll husk'):   # settle: close the gap where the prop actually bears on the kit (1st percentile of the clearance under its vertices)
            bpy.context.view_layer.update(); Vg = [mesh_arrays(o)[0] for o in obs if o.type == 'MESH']
            if Vg:
                Vg = np.vstack(Vg); cl = []
                for v in Vg[:: max(1, len(Vg) // 400)]:
                    h_ = KB.ray_cast(Vector((float(v[0]), float(v[1]), float(v[2]) + 0.05)), Vector((0, 0, -1)), 3.0)
                    if h_[0] is not None: cl.append(float(v[2]) - h_[0].z)
                if cl and abs(float(np.percentile(cl, 1)) - 0.003) > 0.01:
                    settle = -(float(np.percentile(cl, 1)) - 0.003)
                    for o in obs: o.location.z += settle
        dress_log[key] = {'objects': len(obs), 'dropped_m': round(float(dz + settle), 3), 'moved_xy_m': [round(float(dxy[0]), 2), round(float(dxy[1]), 2)], **({'settled_m': round(settle, 3)} if settle else {})}
    HUSK_GLB = os.path.join(MPD, 'dressing', 'husk_tripo.glb'); HUSK_LEN = 2.5
    if os.path.exists(HUSK_GLB):   # the generated husk model replaces the sphere-swept stand-ins: same place and long axis, head toward the heap top
        hb2 = objs.get('P01-C'); hcx, hcy = (np.array([tuple(hb2.matrix_world @ Vector(c)) for c in hb2.bound_box])[:, :2].mean(0) if hb2 else (12.0, 12.0))
        for key in [k for k in list(groups) if k.startswith('doll husk')]:
            old_o = groups[key][0]; P_ = mesh_arrays(old_o)[0]; c2 = P_[:, :2].mean(0); ev, evec = np.linalg.eigh(np.cov((P_[:, :2] - c2).T)); ax = evec[:, np.argmax(ev)]
            ends = [c2 + ax * 2.0, c2 - ax * 2.0]; head_dir = ax if np.hypot(*(ends[0] - (hcx, hcy))) < np.hypot(*(ends[1] - (hcx, hcy))) else -ax
            if 'husk_src' not in dir():   # import once; every husk shares its mesh and textures
                before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=HUSK_GLB); newh = [o for o in bpy.data.objects if o not in before and o.type == 'MESH']
                for o in [o for o in bpy.data.objects if o not in before and o.type != 'MESH']:
                    for ch in o.children: mw_ = ch.matrix_world.copy(); ch.parent = None; ch.matrix_world = mw_
                    bpy.data.objects.remove(o)
                husk_src = newh[0]; husk_src.hide_render = True; husk_src.hide_set(True); cap_images([husk_src], 4096, TEX)
            h = husk_src.copy(); sc.collection.objects.link(h); h.hide_render = False; h.name = key + ' (Tripo husk)'; HV = mesh_arrays(h)[0]; hc_ = (HV.min(0) + HV.max(0)) / 2; L_ = np.ptp(HV[:, 0])
            hx_end = 1.0 if HV[HV[:, 0] > hc_[0] + 0.3 * L_, 2].max() > HV[HV[:, 0] < hc_[0] - 0.3 * L_, 2].max() else -1.0   # the head is the taller end
            sc_h = HUSK_LEN / L_; yaw = math.atan2(head_dir[1], head_dir[0]) - (0.0 if hx_end > 0 else math.pi)
            M0 = Matrix.Translation((c2[0], c2[1], 0.0)) @ Matrix.Rotation(yaw, 4, 'Z') @ Matrix.Diagonal((sc_h, sc_h, sc_h, 1.0)) @ Matrix.Translation((-hc_[0], -hc_[1], -HV[:, 2].min()))
            h.matrix_world = M0 @ h.matrix_world; HV2 = mesh_arrays(h)[0]
            S_ = [(x, y, ground(x, y, 8.0)) for x, y in HV2[:, :2][::max(1, len(HV2) // 200)]]; S_ = np.array(S_)
            A_ = np.c_[S_[:, 0], S_[:, 1], np.ones(len(S_))]; (ga, gb, gc), *_ = np.linalg.lstsq(A_, S_[:, 2], rcond=None); nrm = Vector((-ga, -gb, 1.0)).normalized()
            tilt = Vector((0, 0, 1)).rotation_difference(nrm).to_matrix().to_4x4(); piv = Vector((c2[0], c2[1], 0.0))
            h.matrix_world = Matrix.Translation(piv) @ tilt @ Matrix.Translation(-piv) @ h.matrix_world; HV3 = mesh_arrays(h)[0][::7]
            gaps = np.array([vz - ground(vx, vy, vz + 2.0) for vx, vy, vz in HV3]); h.location.z -= float(np.percentile(gaps, 1)) - 0.01
            for o in groups[key]: bpy.data.objects.remove(o)
            groups[key] = [h]; dress_log[key] = {'model': os.path.relpath(HUSK_GLB, MPD), 'length_m': HUSK_LEN, 'yaw_deg': round(math.degrees(yaw) % 360, 1), 'slope_deg': round(math.degrees(math.acos(max(-1, min(1, nrm.z)))), 1)}
    if 'husk_src' in dir(): bpy.data.objects.remove(husk_src)
    DRESS = groups; log('dressing', dress_log)
    pro_ = [o for obs in DRESS.values() for o in obs if o.type == 'MESH' and PS.prop_kind(o.name)]   # road step 5: after placement, so every prop keeps its place
    pro_.sort(key=lambda o: PS.RESTS_ON.get(PS.prop_kind(o.name)) != 'rock')   # what stands on the rock first, so a flame follows its candle
    ROCK_ = PS.Rock(list(objs.values()))   # every structural piece: the rock a fungus cap or a candle stands on
    rock_ = lambda o: PS.RESTS_ON[PS.prop_kind(o.name)] == 'rock'
    on_ = lambda o: [] if rock_(o) else [p for p in pro_ if PS.prop_kind(p.name) in PS.RESTS_ON[PS.prop_kind(o.name)]]
    wire_ = lambda o: PS.prop_kind(o.name) == 'brass wire'   # held at both ends: each end keeps its own contact
    if OLD_WALLS:   # road step 6: a prop that stood on a wall now back at true proportions (the rock under it lowered) is moved back to the gap it had
        ROCK_OLD_ = PS.Rock([OLD_WALLS.get(p_, o_) for p_, o_ in objs.items()]); kept_ = [o for o in pro_ if PS.prop_kind(o.name) in PS.RESTS_ON]
        on_old_ = {o.name: PS.gap(o, None, on_(o)) for o in kept_ if not rock_(o) and not wire_(o)}   # a flame's gap to its candle, before its candle moves
        for o in [o for o in kept_ if rock_(o)]:
            g_old_ = PS.gap(o, ROCK_OLD_); g_new_ = PS.gap(o, ROCK_)
            if g_new_[0] > g_old_[0] + 5e-4: RIDE_[o.name] = {'gap_mm_to_the_rock_as_it_was': round(g_old_[0] * 1000, 2), **PS.keep_contact(o, g_old_, ROCK_)}
        for o in [o for o in kept_ if o.name in on_old_]:
            g_ = PS.gap(o, None, on_(o))
            if g_[0] > on_old_[o.name][0] + 5e-4: RIDE_[o.name] = {'follows': 'what it rests on', **PS.keep_contact(o, on_old_[o.name], None, on_(o))}
        if RIDE_: log('props kept on the rock of the walls at true proportions', RIDE_)
    g0_ = {o.name: PS.end_gaps(o, on_(o)) if wire_(o) else PS.gap(o, ROCK_ if rock_(o) else None, on_(o)) for o in pro_ if PS.prop_kind(o.name) in PS.RESTS_ON}   # each gap before anything is rounded
    for o in pro_: PROPS_SHADED[o.name] = PS.shade_prop(o)
    for o in pro_:   # then each is moved back by what the rounding added to its gap (what it rests on is rounded too)
        if o.name not in g0_: continue
        ct_ = dict(object=o.name, rests_on='rock' if rock_(o) else ' or '.join(PS.RESTS_ON[PS.prop_kind(o.name)]),
                   **(PS.keep_ends(o, g0_[o.name], on_(o)) if wire_(o) else PS.keep_contact(o, g0_[o.name], ROCK_ if rock_(o) else None, on_(o))))
        if 'remade' in PROPS_SHADED[o.name]: PROPS_SHADED[o.name]['remade'].update(object=o.name, contact=ct_)
        PROPS_SHADED[o.name]['contact'] = ct_
    bpy.context.view_layer.update()

# ------------------------------------------------------------------ renders
for o in objs.values(): o.data.shade_smooth() if hasattr(o.data, 'shade_smooth') else None
sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.use_denoising = True; sc.view_settings.view_transform = 'Standard'
for vt_ in ('AgX', 'Filmic'):
    try: sc.view_settings.view_transform = vt_; break
    except TypeError: pass
sc.cycles.max_bounces = 4
w = bpy.data.worlds.new('World'); sc.world = w; w.use_nodes = True; bg = w.node_tree.nodes['Background']
sun = bpy.data.lights.new('Sun', 'SUN'); sun.energy = 3.5; sun.angle = math.radians(3); suno = bpy.data.objects.new('Sun', sun); sc.collection.objects.link(suno)
def cam_obj(name, loc, at, lens=35, ortho=None):
    c = bpy.data.cameras.new(name); co = bpy.data.objects.new(name, c); sc.collection.objects.link(co); co.location = loc
    co.rotation_euler = (Vector(at) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler(); c.lens = lens; c.clip_end = 400
    if ortho: c.type = 'ORTHO'; c.ortho_scale = ortho
    return co
def render(path, cam, res, spp, hide=()):
    if EXPORT_ONLY: return
    for o in hide: o.hide_render = True
    sc.camera = cam; sc.render.resolution_x, sc.render.resolution_y = res; sc.cycles.samples = spp; sc.render.filepath = path; bpy.ops.render.render(write_still=True)
    for o in hide: o.hide_render = False
    log('rendered', os.path.relpath(path, MPD), res, spp)
roof = objs.get('P01-ROOF'); spp = 24 if QUICK else 96; scl = 0.5 if QUICK else 1.0
R = lambda w_, h_: (int(w_ * scl), int(h_ * scl))
# 1. top-down over the map (pieces only, transparent background; the map's wall line and seams are drawn on afterwards)
bg.inputs[0].default_value = (0.6, 0.6, 0.6, 1); bg.inputs[1].default_value = 0.8; suno.rotation_euler = (math.radians(30), math.radians(-15), math.radians(20))
sc.render.film_transparent = True; cx_, cy_ = (MP.X0 + MP.X1) / 2, (MP.Y0 + MP.Y1) / 2
topc = cam_obj('Top (north up)', (cx_, cy_, 60), (cx_, cy_ + 1e-4, 0), ortho=MP.X1 - MP.X0)
tw, th_ = R(1100, int(1100 * (MP.Y1 - MP.Y0) / (MP.X1 - MP.X0)))
ROOTS = DRESS.get('R1 hanging roots', [])
if not ONLY_PLATE: render(os.path.join(RND, 'top_raw.png'), topc, (tw, th_), spp, hide=([roof] if roof else []) + ROOTS)
sc.render.film_transparent = False
# 2. aerial three-quarter (no roof) and 3. exploded with the roof lifted
bg.inputs[0].default_value = (0.32, 0.31, 0.30, 1); bg.inputs[1].default_value = 1.0
aer = cam_obj('Aerial from the south-west', (-6.0, -9.0, 24.0), (12.5, 12.0, 0.0), lens=30)
if not ONLY_PLATE: render(os.path.join(RND, 'aerial_no_roof.png'), aer, R(1600, 1000), spp, hide=([roof] if roof else []) + ROOTS)
if roof and not ONLY_PLATE:
    roof.location.z += 8.0; exc = cam_obj('Exploded', (-16.0, -20.0, 25.0), (12.0, 12.0, 8.0), lens=26)
    render(os.path.join(RND, 'exploded_roof_lifted.png'), exc, R(1600, 1000), spp); roof.location.z -= 8.0
# 4. walking height inside (roof on): from the heap's west foot looking east to the R01 arch; 5. the plate camera
bg.inputs[0].default_value = (0.03, 0.03, 0.032, 1); bg.inputs[1].default_value = 0.7   # light chosen by scoring render variants against the art (variant o)
suno.rotation_euler = (math.radians(14), math.radians(-9), 0); sun.energy = 6.0; sun.color = (0.92, 0.94, 1.0)   # daylight down the throat
HX, HY = 12.0, 12.0; heap = objs.get('P01-C')
if heap: hb_ = np.array([tuple(heap.matrix_world @ Vector(c)) for c in heap.bound_box]); HX, HY = float(hb_[:, 0].mean()), float(hb_[:, 1].mean())
HOLE_X, HOLE_Y, HOLE_R, ROOF_TOP = 12.0, 12.0, 2.0, 8.0
if roof:   # where the fitted roof really has its sky hole: the largest gap enclosed by its footprint
    HOLE_X, HOLE_Y, HOLE_R, ROOF_TOP = find_hole(roof)
    log('sky hole in the fitted roof', {'centre': [round(HOLE_X, 2), round(HOLE_Y, 2)], 'radius_m': round(HOLE_R, 2), 'rim_top_z': round(ROOF_TOP, 2)})
skc_me = bpy.data.meshes.new('Sky card'); r_ = HOLE_R * 3.0; z_ = ROOF_TOP + 1.5
skc_me.from_pydata([(HOLE_X - r_, HOLE_Y - r_, z_), (HOLE_X + r_, HOLE_Y - r_, z_), (HOLE_X + r_, HOLE_Y + r_, z_), (HOLE_X - r_, HOLE_Y + r_, z_)], [], [(0, 1, 2, 3)])
skc = bpy.data.objects.new('Sky card (daylight seen up the hole)', skc_me); sc.collection.objects.link(skc); skm = bpy.data.materials.new('Sky'); skm.use_nodes = True
skm.node_tree.nodes['Principled BSDF'].inputs['Emission Color'].default_value = (0.85, 0.9, 1.0, 1); skm.node_tree.nodes['Principled BSDF'].inputs['Emission Strength'].default_value = 4.0
skc.data.materials.append(skm); skc.visible_shadow = False
skyl = bpy.data.lights.new('Sky through the hole', 'AREA'); skyl.shape = 'DISK'; skyl.size = HOLE_R * 1.8; skyl.energy = 900 * ((ROOF_TOP + 0.3) / 11.3) ** 2; skyl.color = (0.85, 0.9, 1.0)   # tuned with the hole rim at 11 m: the same light on the floor wherever the seated roof puts it
sko = bpy.data.objects.new('Sky through the hole', skyl); sc.collection.objects.link(sko); sko.location = (HOLE_X, HOLE_Y, ROOF_TOP + 0.3)
sp_ = bpy.data.lights.new('Shaft (sun through the hole)', 'SPOT'); sp_.energy = 28000; sp_.spot_size = math.radians(24); sp_.spot_blend = 0.6; sp_.shadow_soft_size = 0.4; sp_.color = (0.9, 0.94, 1.0)
tgt_ = Vector((HX, HY, 0.8)); thr_ = Vector((HOLE_X, HOLE_Y, ROOF_TOP)); src_ = tgt_ + (thr_ - tgt_) * ((16.0 - tgt_.z) / max(0.1, thr_.z - tgt_.z))   # above the hole, on the line from the heap through it
spo_ = bpy.data.objects.new('Shaft spot', sp_); sc.collection.objects.link(spo_); spo_.location = src_; spo_.rotation_euler = (tgt_ - src_).to_track_quat('-Z', 'Y').to_euler()
hz_me = bpy.data.meshes.new('Room haze'); hz_me.from_pydata([(x, y, z) for z in (-0.2, 8.5) for x, y in ((2.0, 2.0), (21.5, 2.0), (21.5, 22.0), (2.0, 22.0))], [], [(0, 1, 2, 3), (4, 7, 6, 5), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)])
hz = bpy.data.objects.new('Room haze', hz_me); sc.collection.objects.link(hz); hm_ = bpy.data.materials.new('Haze'); hm_.use_nodes = True; nt_ = hm_.node_tree; nt_.nodes.remove(nt_.nodes['Principled BSDF'])
pvh = nt_.nodes.new('ShaderNodeVolumePrincipled'); pvh.inputs['Density'].default_value = 0.007; pvh.inputs['Anisotropy'].default_value = 0.35; nt_.links.new(pvh.outputs[0], nt_.nodes['Material Output'].inputs['Volume']); hz.data.materials.append(hm_)
LEN_ = (thr_ - tgt_).length; cone = bmesh.new(); bmesh.ops.create_cone(cone, cap_ends=True, segments=32, radius1=1.9, radius2=HOLE_R * 0.7, depth=LEN_); cme = bpy.data.meshes.new('Shaft haze'); cone.to_mesh(cme); cone.free()
sho = bpy.data.objects.new('Shaft haze (beam column)', cme); sc.collection.objects.link(sho); sho.location = (tgt_ + thr_) / 2; sho.rotation_euler = (thr_ - tgt_).to_track_quat('Z', 'Y').to_euler()
bmat = bpy.data.materials.new('Shaft haze'); bmat.use_nodes = True; nt3 = bmat.node_tree; nt3.nodes.remove(nt3.nodes['Principled BSDF']); pv3 = nt3.nodes.new('ShaderNodeVolumePrincipled'); pv3.inputs['Anisotropy'].default_value = 0.3
tc3 = nt3.nodes.new('ShaderNodeTexCoord'); sx3 = nt3.nodes.new('ShaderNodeSeparateXYZ'); nt3.links.new(tc3.outputs['Object'], sx3.inputs[0]); cxy3 = nt3.nodes.new('ShaderNodeCombineXYZ')
nt3.links.new(sx3.outputs['X'], cxy3.inputs['X']); nt3.links.new(sx3.outputs['Y'], cxy3.inputs['Y']); rho3 = nt3.nodes.new('ShaderNodeVectorMath'); rho3.operation = 'LENGTH'; nt3.links.new(cxy3.outputs[0], rho3.inputs[0])
rz3 = nt3.nodes.new('ShaderNodeMapRange'); rz3.inputs['From Min'].default_value = -LEN_ / 2; rz3.inputs['From Max'].default_value = LEN_ / 2; rz3.inputs['To Min'].default_value = 1.9; rz3.inputs['To Max'].default_value = HOLE_R * 0.7; nt3.links.new(sx3.outputs['Z'], rz3.inputs['Value'])
dv3 = nt3.nodes.new('ShaderNodeMath'); dv3.operation = 'DIVIDE'; nt3.links.new(rho3.outputs['Value'], dv3.inputs[0]); nt3.links.new(rz3.outputs['Result'], dv3.inputs[1])
fo3 = nt3.nodes.new('ShaderNodeMapRange'); fo3.interpolation_type = 'SMOOTHSTEP'; fo3.inputs['From Min'].default_value = 0.2; fo3.inputs['From Max'].default_value = 1.0; fo3.inputs['To Min'].default_value = 0.09; fo3.inputs['To Max'].default_value = 0.0
nt3.links.new(dv3.outputs[0], fo3.inputs['Value']); nt3.links.new(fo3.outputs['Result'], pv3.inputs['Density']); nt3.links.new(pv3.outputs[0], nt3.nodes['Material Output'].inputs['Volume']); sho.data.materials.append(bmat)
bm_l = bpy.data.lights.new('Shaft beam (lights only the haze column)', 'SPOT'); bm_l.energy = 60000; bm_l.spot_size = math.radians(18); bm_l.spot_blend = 0.7; bm_l.shadow_soft_size = 0.4; bm_l.color = (0.97, 0.95, 0.92)
bmo_ = bpy.data.objects.new('Shaft beam (haze only)', bm_l); sc.collection.objects.link(bmo_); bmo_.location = src_; bmo_.rotation_euler = spo_.rotation_euler.copy()
rx_ = bpy.data.collections.new('Shaft beam receivers'); rx_.objects.link(sho); bmo_.light_linking.receiver_collection = rx_
pvh.inputs['Density'].default_value = 0.0035
fill = bpy.data.lights.new('Warm bounce', 'AREA'); fill.energy = 110; fill.size = 6.0; fill.color = (1.0, 0.72, 0.5); fo = bpy.data.objects.new('Warm bounce', fill); sc.collection.objects.link(fo); fo.location = (HX, HY, 0.6); fo.rotation_euler = (math.radians(180), 0, 0)
for obs in DRESS.values():   # candle pools: warmer and a little stronger than in the plate build
    for o in obs:
        if o.type == 'LIGHT' and 'candle' in o.name: o.data.energy = 55; o.data.color = (1.0, 0.5, 0.2); o.data.shadow_soft_size = 0.05
for lk in ('AgX - Punchy', 'Punchy', 'High Contrast', 'Medium High Contrast'):
    try: sc.view_settings.look = lk; break
    except TypeError: pass
walk = cam_obj('Walking height, N01 to R01', (6.0, 11.0, 1.7), (20.4, 12.3, 1.5), lens=22)   # chosen by sight lines: it sees 99% of the arch opening past the heap and husks
if not ONLY_PLATE: render(os.path.join(RND, 'walk_N01_to_R01.png'), walk, R(1600, 900), spp)
walk2 = cam_obj('Walking height, R01 back to N01', (18.6, 12.3, 1.7), (6.0, 13.0, 1.4), lens=22)
if not ONLY_PLATE: render(os.path.join(RND, 'walk_R01_to_N01.png'), walk2, R(1600, 900), spp)
MC = json.load(open(os.path.join(B, 'Build', 'Source', 'data', 'matched_camera.json'))); bp = CAMLIB.blender_params(MC)
pc = bpy.data.cameras.new('Plate camera'); pco = bpy.data.objects.new('Plate camera (matched to the art)', pc); sc.collection.objects.link(pco)
cols = [Vector(c_) for c_ in bp['matrix_cols']]; Mw = Matrix(((cols[0].x, cols[1].x, cols[2].x, cols[3].x), (cols[0].y, cols[1].y, cols[2].y, cols[3].y), (cols[0].z, cols[1].z, cols[2].z, cols[3].z + 60.0), (0, 0, 0, 1)))
pco.matrix_world = Mw; pc.lens = bp['lens']; pc.sensor_width = 36; pc.sensor_fit = 'HORIZONTAL'; pc.shift_x = bp['shift_x']; pc.shift_y = bp['shift_y']; pc.clip_end = 400
render(os.path.join(RND, 'plate_camera.png'), pco, R(1376, 768), spp)
PLATE_VOID = None
if EXPORT_ONLY and os.path.exists(os.path.join(OUT, 'kit.json')): PLATE_VOID = json.load(open(os.path.join(OUT, 'kit.json'))).get('plate_camera_void_share')   # renders kept: keep their measure
if not EXPORT_ONLY:   # how much of the plate frame sees out of the room (the world shows through): a quick transparent-film render
    sc.render.film_transparent = True; sc.render.image_settings.color_mode = 'RGBA'; sc.render.resolution_x, sc.render.resolution_y = (344, 192); sc.cycles.samples = 4
    sc.render.filepath = os.path.join(RND, 'plate_camera_void.png'); bpy.ops.render.render(write_still=True); sc.render.film_transparent = False
    from PIL import Image as _PI
    PLATE_VOID = round(float((np.asarray(_PI.open(sc.render.filepath).convert('RGBA'))[..., 3] < 128).mean()), 4); log('plate camera: share of the frame that sees out of the room', PLATE_VOID)
VARIANTS = json.loads(os.environ.get('KIT_VARIANTS', '[]'))   # light tuning: each variant re-renders the plate camera small, for scoring against the art
for v_ in VARIANTS:
    for lk_ in ((v_['look'], v_['look'].replace('AgX - ', '')) if 'look' in v_ else ()):
        try: sc.view_settings.look = lk_; break
        except TypeError: pass
    if 'exposure' in v_: sc.view_settings.exposure = v_['exposure']
    if 'world' in v_: bg.inputs[0].default_value = (*v_['world'][:3], 1); bg.inputs[1].default_value = v_['world'][3]
    if 'bounce' in v_: fill.energy = v_['bounce'][0]; fill.color = v_['bounce'][1]
    if 'haze' in v_: pvh.inputs['Density'].default_value = v_['haze']
    if 'sky' in v_: skyl.energy = v_['sky']
    if 'shaft' in v_: sp_.energy = v_['shaft']
    if 'shaft_deg' in v_: sp_.spot_size = math.radians(v_['shaft_deg'])
    if 'shaft_color' in v_: sp_.color = v_['shaft_color']
    if 'sky_color' in v_: skyl.color = v_['sky_color']
    if 'fungus' in v_:
        for obs in DRESS.values():
            for o in obs:
                if o.type == 'LIGHT' and 'fungus' in o.name: o.data.energy = v_['fungus']
    if 'candle' in v_:
        for obs in DRESS.values():
            for o in obs:
                if o.type == 'LIGHT' and 'candle' in o.name: o.data.energy = v_['candle']
    os.makedirs(os.path.join(RND, 'variants'), exist_ok=True); sc.view_settings.view_transform = sc.view_settings.view_transform
    sc.camera = pco; sc.render.resolution_x, sc.render.resolution_y = (688, 384); sc.cycles.samples = 16; sc.render.filepath = os.path.join(RND, 'variants', f"plate_{v_['name']}.png"); bpy.ops.render.render(write_still=True)
    log('variant', v_)
if VARIANTS: sys.exit(0)

if ONLY_PLATE and not PLATE_THEN_EXPORT: log('plate camera only: done'); sys.exit(0)
# ------------------------------------------------------------------ the fit sheet: pieces over the map's wall line and seams
from PIL import Image, ImageDraw
top = Image.open(os.path.join(RND, 'top_raw.png')).convert('RGBA'); mp = MP.draw_map(labels=False).convert('RGBA').resize(top.size)
base = Image.blend(mp, Image.new('RGBA', top.size, (255, 255, 255, 255)), 0.35); base.alpha_composite(top); d = ImageDraw.Draw(base)
k_ = top.size[0] / MP.WPX; pts = [tuple(v * k_ for v in MP.px(x, y)) for x, y in MP.O]
d.line(pts + [pts[0]], fill=(255, 214, 40, 255), width=3)
for x in MP.XS[1:-1]: d.line([(MP.px(x, 0)[0] * k_, 0), (MP.px(x, 0)[0] * k_, top.size[1])], fill=(220, 40, 40, 255), width=2)
for y in MP.YS[1:-1]: d.line([(0, MP.px(0, y)[1] * k_), (top.size[0], MP.px(0, y)[1] * k_)], fill=(220, 40, 40, 255), width=2)
base.convert('RGB').save(os.path.join(RND, 'fit_over_map.png'))

# ------------------------------------------------------------------ game kit: per-piece GLBs in plan coordinates, full density (LOD0), 4K colour
import plate01_glb_tangents as GT
kit, shade_, tan_ = {}, {}, {}
for pid, o in objs.items():
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    n0 = sum(len(pg.vertices) - 2 for pg in o.data.polygons)
    bud_ = (2 * BUDGET if pid == 'P01-ROOF' else BUDGET) if BUDGET else None   # with a cap, the roof gets twice: it spans the room and its thin shell decimates to pinholes
    if bud_ and n0 > bud_:
        # road step 4: weld first. The imported mesh is split along its UV seams (the copies share bit-identical positions);
        # decimated split, each side of a seam collapses on its own and the seam opens into cracks (the 30k kit's 3,118 pinholes).
        bm_ = bmesh.new(); bm_.from_mesh(o.data); bmesh.ops.remove_doubles(bm_, verts=bm_.verts, dist=1e-6); bm_.to_mesh(o.data); bm_.free(); o.data.update()
        dm = o.modifiers.new('budget', 'DECIMATE'); dm.ratio = bud_ / n0; bpy.ops.object.modifier_apply(modifier=dm.name)
    shade_[pid] = shading_normals(o.data)   # road step 5: one normal per position (no seam lines), the crumple smoothed out
    for m in o.data.materials:
        for n in (m.node_tree.nodes if m and m.node_tree else []):
            # colour maps keep 4K (road step 1: the 8K sources were cut to 2K, 68-98 px/m on the walls); normal and roughness stay at TEX.
            # The one floor spans 19 m: all its maps keep 4K.
            base_ = feeds_base_color(n)
            lim_ = (8192 if base_ else 4096) if pid == 'P01-FLOOR' else (4096 if base_ else TEX)   # the floor's colour keeps its full 8K source
            if n.type == 'TEX_IMAGE' and n.image and max(n.image.size) > lim_: n.image.scale(lim_, lim_)
    path = os.path.join(OUT, f'{pid}.glb')
    bpy.ops.export_scene.gltf(filepath=path, use_selection=True, export_format='GLB', export_image_format='JPEG', export_jpeg_quality=88, export_apply=True, export_tangents=True)
    tan_[pid] = GT.fix(path)   # road step 5: MikkTSpace leaves tangents off the perpendicular where a vertex's triangles have no UV area
    tris = sum(len(pg.vertices) - 2 for pg in o.data.polygons)
    kit[pid] = {'glb': os.path.relpath(path, MPD), 'tris': tris, 'mb': round(os.path.getsize(path) / 1e6, 2), 'placed_at_origin_of': 'plan (x east, y north, floor z 0 = plan -60)', **fits[pid]}
dm_objs = [o for obs in DRESS.values() for o in obs if o.type in ('MESH', 'CURVE')]
if dm_objs:   # the dressing as one GLB, placed (the candle and fungus lights are listed in kit.json)
    for o in dm_objs:
        for m in (o.data.materials if hasattr(o.data, 'materials') else []):
            for n in (m.node_tree.nodes if m and m.node_tree else []):
                lim_ = 4096 if feeds_base_color(n) else TEX   # dressing colour maps keep up to 4K from their sources (husk, beeswax, plaster)
                if n.type == 'TEX_IMAGE' and n.image and max(n.image.size) > lim_: n.image.scale(lim_, lim_)
    bpy.ops.object.select_all(action='DESELECT')
    for o in dm_objs: o.select_set(True)
    for me_ in {o.data for o in dm_objs if o.name.endswith('(Tripo husk)')}: shade_['husk'] = shading_normals(me_)   # the husks share one generated mesh
    if PROPS_SHADED:   # the coded props (shaded after placement, PS.shade_prop): per kind, how many, the change to each, and the spread of the measures
        by_ = {}
        for nm_, r_ in PROPS_SHADED.items(): by_.setdefault(r_['kind'], []).append(r_)
        shade_['props'] = {'method': PS.__doc__.split('\n\n')[1].replace('\n', ' '), 'kinds': {k_: {'objects': len(v_), 'hard_edges': sum(x['hard_edges'] for x in v_),
            'triangles_before': sum(x['triangles_before'] for x in v_), 'triangles': sum(x['triangles'] for x in v_),
            **{f_: v_[0][f_] for f_ in ('bevel_width_m', 'bevel_segments', 'rims_bevelled', 'caps_poked') if f_ in v_[0]},
            **({'remade': [x['remade'] for x in v_]} if 'remade' in v_[0] else {}),
            **({'contact_kept': [x['contact'] for x in v_ if 'contact' in x and 'remade' not in x]} if any('contact' in x and 'remade' not in x for x in v_) else {}),
            'normal_lean_from_its_triangle_deg_p99_max_over_objects': max(x['normal_lean_from_its_triangle_deg_p50_p99_max'][1] for x in v_),
            'normal_turn_along_a_triangle_side_deg_p99_max_over_objects': max(x['normal_turn_along_a_triangle_side_deg_p50_p99'][1] for x in v_)} for k_, v_ in sorted(by_.items())}}
    bpy.context.view_layer.objects.active = dm_objs[0]; path = os.path.join(OUT, 'P01-DRESSING.glb')
    bpy.ops.export_scene.gltf(filepath=path, use_selection=True, export_format='GLB', export_image_format='JPEG', export_jpeg_quality=88, export_apply=True, export_tangents=True)
    tan_['P01-DRESSING'] = GT.fix(path)
    kit['P01-DRESSING'] = {'glb': os.path.relpath(path, MPD), 'mb': round(os.path.getsize(path) / 1e6, 2), 'groups': dress_log,
                           **({'props_kept_on_the_rock_of_true_walls': RIDE_} if RIDE_ else {}),
                           'lights': [{'name': o.name, 'type': o.data.type, 'energy_w': round(o.data.energy, 1), 'at': [round(v, 2) for v in o.location]} for obs in DRESS.values() for o in obs if o.type == 'LIGHT']}
if 'KB' in dir():   # a walk grid for the browser viewer: ground height every 0.25 m (the roof left out); above 1.6 m is wall
    WG = {'x0': 0.0, 'y0': 0.0, 'cell': 0.25, 'nx': 97, 'ny': 97, 'note': 'ground z per cell, row-major from (x0, y0) going east then north; null = no ground; above 1.6 m = wall (under an overhang the ground below counts when it faces up with 1.8 m headroom and the sides round it face in, not away as inside a wall shell)', 'h': []}
    for j_ in range(WG['ny']):
        for i_ in range(WG['nx']):
            x_, y_ = WG['x0'] + (i_ + 0.5) * WG['cell'], WG['y0'] + (j_ + 0.5) * WG['cell']; hit_ = KB.ray_cast(Vector((x_, y_, 12.0)), Vector((0, 0, -1)), 30.0)
            g_ = hit_[0].z if hit_[0] is not None else None
            if g_ is not None and g_ > 1.6:   # something tall: a wall, or an overhang such as the R01 arch. Ground under it counts if it faces up and has headroom
                lo_ = KB.ray_cast(Vector((x_, y_, 2.2)), Vector((0, 0, -1)), 5.0)
                if lo_[0] is not None and lo_[1].z > 0.5 and lo_[0].z < 1.6:
                    up_ = KB.ray_cast(lo_[0] + Vector((0, 0, 0.05)), Vector((0, 0, 1)), 1.8)
                    if up_[0] is None:   # inside an open-bottomed wall shell the sides face away (back faces); under an arch they face in
                        o_ = lo_[0] + Vector((0, 0, 1.0)); n_hit = n_back = 0
                        for a_ in range(0, 360, 45):
                            d_ = Vector((math.cos(math.radians(a_)), math.sin(math.radians(a_)), 0.0)); h2_ = KB.ray_cast(o_, d_, 6.0)
                            if h2_[0] is not None: n_hit += 1; n_back += h2_[1].dot(d_) > 0
                        if n_hit == 0 or n_back / n_hit < 0.5: g_ = lo_[0].z
            WG['h'].append(round(g_, 3) if g_ is not None else None)   # to the millimetre (the collision check compares against it)
    json.dump(WG, open(os.path.join(OUT, 'walk_grid.json'), 'w'), separators=(',', ':'))
json.dump({'plate': 1, 'room': 'Shard Fall', 'units': 'metres', 'floor_z': 0.0, 'plan_datum_z': -60.0, 'wall_top_z': WALL_TOP, 'budget_tris_per_piece': BUDGET or 'none: each source at full density (LOD0)', 'texture_px': TEX,
           'method': 'adjustments only: quarter turn, one uniform x-y scale, wall height to 6 m, position searched so walls meet the plan; no geometry cut or added. Road step 6 on: '
                     'the walls in KIT_TRUE_WALLS back at a height-to-width stretch of at most 1.2 and the roof\'s rim bent down onto their tops (plate01_roof_bend.py; '
                     'over P01-NE drawn out over it and down onto its top first, plate01_roof_draw.py)', 'true_walls': TRUE_WALLS if 'bent' in dir() else [],
           'seam_disagreement_m': seam_gap, 'floor_gaps_m2': floor_gaps, 'floor_overlap_m2': overlap,
           'sky_hole': {'x': round(HOLE_X, 2), 'y': round(HOLE_Y, 2), 'r': round(HOLE_R, 2), 'top': round(ROOF_TOP, 2)}, 'heap_centre': {'x': round(HX, 2), 'y': round(HY, 2)}, 'plate_camera_void_share': PLATE_VOID, 'shading_normals': shade_, 'tangents_made_perpendicular': tan_, 'pieces': kit}, open(os.path.join(OUT, 'kit.json'), 'w'), indent=1, default=float)
if '--blend' in sys.argv: bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, 'Plate01_Tripo_Kit.blend'), compress=True)   # ~100 MB with the packed 8K maps: local only
import plate01_kit_watertight as WT   # road step 4: every structural piece (and the husk) leaves the exporter closed and consistently wound
wt_ = WT.check(OUT); json.dump(wt_, open(os.path.join(OUT, 'watertight.json'), 'w'), indent=1)
if not wt_['all_closed']: log('NOT WATERTIGHT: the export is not usable', wt_['failures']); sys.exit(1)
log('done', {k: (v.get('tris'), v['mb'], v.get('fit_score'), v.get('scale_xyz')) for k, v in kit.items()}, 'watertight: every piece closed')
