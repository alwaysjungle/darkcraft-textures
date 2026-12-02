#!/usr/bin/env python3
"""Plate 01 Shard Fall: fit the Tripo GLBs of the structural map pieces back onto the 2D map and assemble the plate.

For each GLB (Map_Pieces/tripo_in): square its footprint to the axes (minimum-area rectangle), choose the quarter turn whose
tall geometry best matches the map's walls for its piece, stretch it to the piece's exact footprint (seams butt), put the floor
at z 0 and the wall tops at 6 m (the roof sits there), and place it in plan coordinates (metres, north up). The roof is fitted
to the room's outline. Then: renders (fit over the map, aerial, exploded, walking height, the plate camera) and a game kit
(per-piece GLBs in plan coordinates, decimated to a budget, 2K textures) with a placement record.

    python3 plate01_tripo_kit.py  ->  Map_Pieces/kit/{P01-*.glb, kit.json, renders/*.png, Plate01_Tripo_Kit.blend}
"""
import json, math, os, sys, glob
import numpy as np, cv2
import bpy, bmesh
from mathutils import Vector, Matrix

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); sys.path.insert(0, HERE)
import plate01_map_pieces as MP   # the map raster and piece bounds
import cam as CAMLIB
B = os.path.join(AREA, 'breakdown', 'plate01'); MPD = os.path.join(B, 'Map_Pieces'); IN = os.path.join(MPD, 'tripo_in')
OUT = os.path.join(MPD, 'kit'); RND = os.path.join(OUT, 'renders'); os.makedirs(RND, exist_ok=True)
PIECES = {p['id']: p for p in json.load(open(os.path.join(MPD, 'pieces.json')))['pieces']}
ID = {'0a5559c5': 'P01-ROOF', '2f8c737a': 'P01-SE', '3b17c9e1': 'P01-E', '889b7ad0': 'P01-SW', '9f3d04af': 'P01-S',
      'abf2b4df': 'P01-NE', 'de545d14': 'P01-C', 'f1bf264e': 'P01-N', 'f785bede': 'P01-NW', 'f8fd0aa9': 'P01-W'}   # identified by eye from the renders
WALL_TOP, BUDGET, TEX = 6.0, 30000, 2048
QUICK = '--quick' in sys.argv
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
    sz = s_xy if (roof or pid == 'P01-C' or zt - zf < 1e-6) else WALL_TOP / (zt - zf)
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
objs, fits, G_by = {}, {}, {}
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
    if pid == 'P01-C': deferred = (o, p); objs[pid] = o; continue
    info, G, E = fit(o, pid); info['source_glb'] = os.path.relpath(p, MPD); info['tris_in'] = sum(len(pg.vertices) - 2 for pg in o.data.polygons)
    imgs = sorted({n.image.name: n.image.size[:] for m in o.data.materials if m and m.node_tree for n in m.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image}.items())
    info['textures_in'] = [list(s) for _, s in imgs]; fits[pid] = info; objs[pid] = o; G_by[pid] = G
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
    imgs = sorted({n.image.name: n.image.size[:] for m in o.data.materials if m and m.node_tree for n in m.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image}.items())
    info['textures_in'] = [list(s_) for _, s_ in imgs]; fits['P01-C'] = info; log('P01-C', json.dumps({k: v for k, v in info.items() if k not in ('bounds_m', 'textures_in', 'source_glb')}, default=float))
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
render(os.path.join(RND, 'top_raw.png'), topc, (tw, th_), spp, hide=[roof] if roof else [])
sc.render.film_transparent = False
# 2. aerial three-quarter (no roof) and 3. exploded with the roof lifted
bg.inputs[0].default_value = (0.32, 0.31, 0.30, 1); bg.inputs[1].default_value = 1.0
aer = cam_obj('Aerial from the south-west', (-6.0, -9.0, 24.0), (12.5, 12.0, 0.0), lens=30)
render(os.path.join(RND, 'aerial_no_roof.png'), aer, R(1600, 1000), spp, hide=[roof] if roof else [])
if roof:
    roof.location.z += 8.0; exc = cam_obj('Exploded', (-16.0, -20.0, 25.0), (12.0, 12.0, 8.0), lens=26)
    render(os.path.join(RND, 'exploded_roof_lifted.png'), exc, R(1600, 1000), spp); roof.location.z -= 8.0
# 4. walking height inside (roof on): from the heap's west foot looking east to the R01 arch; 5. the plate camera
bg.inputs[0].default_value = (0.02, 0.018, 0.016, 1); bg.inputs[1].default_value = 1.0
suno.rotation_euler = (math.radians(12), math.radians(-6), 0); sun.energy = 6.0
fill = bpy.data.lights.new('Warm fill', 'POINT'); fill.energy = 900; fill.color = (1.0, 0.62, 0.38); fill.shadow_soft_size = 1.5; fo = bpy.data.objects.new('Warm fill', fill); sc.collection.objects.link(fo); fo.location = (12, 12, 4.0)
walk = cam_obj('Walking height, N01 to R01', (8.6, 11.6, 1.7), (20.5, 12.0, 1.6), lens=22)
render(os.path.join(RND, 'walk_N01_to_R01.png'), walk, R(1600, 900), spp)
walk2 = cam_obj('Walking height, R01 back to N01', (18.6, 12.3, 1.7), (6.0, 13.0, 1.4), lens=22)
render(os.path.join(RND, 'walk_R01_to_N01.png'), walk2, R(1600, 900), spp)
MC = json.load(open(os.path.join(B, 'Build', 'Source', 'data', 'matched_camera.json'))); bp = CAMLIB.blender_params(MC)
pc = bpy.data.cameras.new('Plate camera'); pco = bpy.data.objects.new('Plate camera (matched to the art)', pc); sc.collection.objects.link(pco)
cols = [Vector(c_) for c_ in bp['matrix_cols']]; Mw = Matrix(((cols[0].x, cols[1].x, cols[2].x, cols[3].x), (cols[0].y, cols[1].y, cols[2].y, cols[3].y), (cols[0].z, cols[1].z, cols[2].z, cols[3].z + 60.0), (0, 0, 0, 1)))
pco.matrix_world = Mw; pc.lens = bp['lens']; pc.sensor_width = 36; pc.sensor_fit = 'HORIZONTAL'; pc.shift_x = bp['shift_x']; pc.shift_y = bp['shift_y']; pc.clip_end = 400
render(os.path.join(RND, 'plate_camera.png'), pco, R(1376, 768), spp)

# ------------------------------------------------------------------ the fit sheet: pieces over the map's wall line and seams
from PIL import Image, ImageDraw
top = Image.open(os.path.join(RND, 'top_raw.png')).convert('RGBA'); mp = MP.draw_map(labels=False).convert('RGBA').resize(top.size)
base = Image.blend(mp, Image.new('RGBA', top.size, (255, 255, 255, 255)), 0.35); base.alpha_composite(top); d = ImageDraw.Draw(base)
k_ = top.size[0] / MP.WPX; pts = [tuple(v * k_ for v in MP.px(x, y)) for x, y in MP.O]
d.line(pts + [pts[0]], fill=(255, 214, 40, 255), width=3)
for x in MP.XS[1:-1]: d.line([(MP.px(x, 0)[0] * k_, 0), (MP.px(x, 0)[0] * k_, top.size[1])], fill=(220, 40, 40, 255), width=2)
for y in MP.YS[1:-1]: d.line([(0, MP.px(0, y)[1] * k_), (top.size[0], MP.px(0, y)[1] * k_)], fill=(220, 40, 40, 255), width=2)
base.convert('RGB').save(os.path.join(RND, 'fit_over_map.png'))

# ------------------------------------------------------------------ game kit: per-piece GLBs in plan coordinates, decimated, 2K textures
kit = {}
for pid, o in objs.items():
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    n0 = sum(len(pg.vertices) - 2 for pg in o.data.polygons)
    if n0 > BUDGET:
        dm = o.modifiers.new('budget', 'DECIMATE'); dm.ratio = BUDGET / n0; bpy.ops.object.modifier_apply(modifier=dm.name)
    for m in o.data.materials:
        for n in (m.node_tree.nodes if m and m.node_tree else []):
            if n.type == 'TEX_IMAGE' and n.image and max(n.image.size) > TEX: n.image.scale(TEX, TEX)
    path = os.path.join(OUT, f'{pid}.glb')
    bpy.ops.export_scene.gltf(filepath=path, use_selection=True, export_format='GLB', export_image_format='JPEG', export_jpeg_quality=88, export_apply=True)
    tris = sum(len(pg.vertices) - 2 for pg in o.data.polygons)
    kit[pid] = {'glb': os.path.relpath(path, MPD), 'tris': tris, 'mb': round(os.path.getsize(path) / 1e6, 2), 'placed_at_origin_of': 'plan (x east, y north, floor z 0 = plan -60)', **fits[pid]}
json.dump({'plate': 1, 'room': 'Shard Fall', 'units': 'metres', 'floor_z': 0.0, 'plan_datum_z': -60.0, 'wall_top_z': WALL_TOP, 'budget_tris_per_piece': BUDGET, 'texture_px': TEX,
           'method': 'adjustments only: quarter turn, one uniform x-y scale, wall height to 6 m, position searched so walls meet the plan; no geometry cut or added',
           'seam_disagreement_m': seam_gap, 'floor_gaps_m2': floor_gaps, 'floor_overlap_m2': overlap, 'pieces': kit}, open(os.path.join(OUT, 'kit.json'), 'w'), indent=1, default=float)
if '--blend' in sys.argv: bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, 'Plate01_Tripo_Kit.blend'), compress=True)   # ~100 MB with the packed 8K maps: local only
log('done', {k: (v['tris'], v['mb'], v.get('fit_score'), v.get('scale_xyz')) for k, v in kit.items()})
