#!/usr/bin/env python3
"""Plate 01 Shard Fall in Blender, process steps 5-9: the editable scene built from the plan and the traced outlines.

Layout comes from the plan (paper/shapes.json: natural walls, floor -60, bench, lip, heap at N01, dome roof, 4 x 4 sky,
alcove, outcrop, R01). Visible geometry comes from the trace: every stone outline (Stones/stones.json) is cast from the
matched camera onto the plan surface it belongs to (floor pieces onto the floor and heap, clay onto walls and roof), so its
silhouette from the plate camera is the traced one; how far it stands out comes from its exposed side and cast shadow.
Surfaces take a de-lit albedo projected from the matched camera (art / rendered irradiance, two passes) where they face it,
and procedural clay, porcelain and grit where they do not. Plan coordinates are Blender world coordinates (x east, y north,
z up, 1 u = 1 m).

  blender-free bpy:  python3 plate01_blender.py [--quick] [--final] [--no-calibrate]
  outputs: Build/Plate01_Shard_Fall.blend, Build/Textures/*_proj.png, Build/Checks/Blender_checks.json,
           Views/Blender_Plate_Camera_{preview|final}.png, Views/Blender_Reverse.png, Views/Blender_Top_North_Up.png
"""
import json, math, os, sys, random, time
import numpy as np, cv2
import bpy, bmesh
from mathutils import Vector, Matrix, noise
from mathutils.bvhtree import BVHTree
from matplotlib.path import Path
from scipy.spatial import Delaunay

QUICK = '--quick' in sys.argv; FINAL = '--final' in sys.argv; CALIBRATE = '--no-calibrate' not in sys.argv
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE); import cam as CAMLIB
AREA = os.path.dirname(os.path.dirname(HERE)); REPO = os.path.dirname(os.path.dirname(AREA)); B = os.path.join(AREA, 'breakdown', 'plate01')
F = os.path.join(B, 'Foundation'); TEXD = os.path.join(B, 'Build', 'Textures'); CHK = os.path.join(B, 'Build', 'Checks')
for d in (TEXD, CHK, os.path.join(B, 'Views')): os.makedirs(d, exist_ok=True)
SH = json.load(open(os.path.join(AREA, 'paper', 'shapes.json')))['Shard Fall']; Z0 = SH['floor']
feat = {f['id']: f for f in SH['features']}; marks = {m['id']: m for m in SH['marks']}
HX0, HY0, HX1, HY1 = feat['SF-HOLE']['core']; CX, CY = (HX0 + HX1) / 2, (HY0 + HY1) / 2; ALC = feat['SF-ALC']; OUTC = feat['SF-OUT']
MC = json.load(open(os.path.join(B, 'Build', 'Source', 'data', 'matched_camera.json'))); CM = CAMLIB.matched(MC); W, H = MC['size']; FPX = MC['f']
CW = Vector(MC['C'])
ST = json.load(open(os.path.join(F, 'Stones', 'stones.json'))); RG = json.load(open(os.path.join(F, 'Regions', 'regions.json')))
REF = os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png')
STONE_IDS = cv2.imread(os.path.join(F, 'Stones', 'stone_ids.png'), cv2.IMREAD_UNCHANGED).astype(np.int32)
LIB = {n: next((os.path.join(REPO, p, n) for p in ('part1', 'part2', 'part3', 'part4') if os.path.exists(os.path.join(REPO, p, n))), None)
       for n in ('plaster_rock_cliff.png', 'clay_earthenware_cracked.png', 'beeswax_dripped.png', 'bark_twig_dried.png', 'burlap_coarse_tan.png', 'ash_soot_charcoal.png')}
random.seed(7); rng = np.random.default_rng(7); T0 = time.time()
RES = (688, 384) if QUICK else ((2752, 1536) if FINAL else (1376, 768))
def log(*a): print(f'[{time.time() - T0:6.1f}s]', *a, flush=True)

bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
def nz(x, y, z=0.0, s=1.0): return noise.noise(Vector((x * s, y * s, z * s)))
def smooth(a, b, t): t = min(max((t - a) / (b - a), 0), 1); return t * t * (3 - 2 * t)

def obj(name, verts, faces, mats=(), smooth_shade=True, coll=None):
    me = bpy.data.meshes.new(name); me.from_pydata([tuple(v) for v in verts], [], [tuple(f) for f in faces]); me.validate(); me.update()
    if smooth_shade: me.shade_smooth()
    o = bpy.data.objects.new(name, me); (coll or sc.collection).objects.link(o)
    for m in mats: o.data.materials.append(m)
    return o

def collection(name):
    c = bpy.data.collections.new(name); sc.collection.children.link(c); return c
C_SHELL, C_STONES, C_PROPS, C_LIGHT, C_CAMS = (collection(n) for n in ('Plan shell', 'Traced stones', 'Props', 'Light and atmosphere', 'Cameras'))

# ================================================================== plan shell (layout from the plan)
poly = np.array(SH['outline']); seg = np.r_[0, np.cumsum(np.hypot(*np.diff(np.r_[poly, poly[:1]], axis=0).T))]
N = int(seg[-1] / 0.22); ts = np.linspace(0, seg[-1], N, endpoint=False)
base = np.c_[np.interp(ts, seg, np.r_[poly[:, 0], poly[0, 0]]), np.interp(ts, seg, np.r_[poly[:, 1], poly[0, 1]])]
tan = np.roll(base, -1, 0) - np.roll(base, 1, 0); tan /= np.linalg.norm(tan, axis=1)[:, None]
area_sign = np.sign(np.sum(base[:, 0] * np.roll(base[:, 1], -1) - np.roll(base[:, 0], -1) * base[:, 1]))
nrm = np.c_[tan[:, 1], -tan[:, 0]] * area_sign
def roof_h(x, y):
    rb = max(abs(x - CX), abs(y - CY)) - (HX1 - HX0) / 2
    h = 6.0 + 2.0 * (1 - smooth(0.6, 6.0, rb)) + 0.6 * nz(x, y, 3.0, 0.45) + 0.25 * nz(x, y, 5.0, 1.3)
    if ALC['x'][0] - 0.6 < x < ALC['x'][1] + 0.6 and y < 4.6: h = min(h, ALC['roof'] + 0.6 * smooth(2.0, 4.6, y) * 2)
    return h
in_exit = lambda p: p[0] > 19.7 and 10.15 < p[1] < 13.85
H_EXIT = 3.4; RINGS = 26; rings = []
ARCH_HALF, SPRING, CROWN = 1.85, 2.4, 3.4          # R01 portal: 3.7 clear between the natural jambs, crown 3.4 (plan: 4 wide tunnel)
def arch_top(y, grow=0.0):
    u = (y - 12.0) / (ARCH_HALF + grow); return -1.0 if abs(u) >= 1 else SPRING + grow + (CROWN - SPRING) * math.sqrt(1 - u * u)
def exit_w(p): return 0.0 if p[0] < 18.8 else 1 - smooth(2.15, 2.9, abs(p[1] - 12.0))
for k in range(RINGS + 1):
    t = k / RINGS; ring = []
    for i, (p, n) in enumerate(zip(base, nrm)):
        h = t * roof_h(*p); s = ts[i]
        off = 0.25 * math.exp(-h / 0.35) - 0.6 * t ** 2 + 0.15 * math.sin(h * 5.5 + 2 * nz(s * .3, 0, 0))
        off += 0.5 * nz(s * 0.3, h * 0.7, 7.0) + 0.18 * nz(s * 1.1, h * 1.6, 11.0)
        off *= 1 - exit_w(p) * (1.0 if h < CROWN + 0.9 else 0.5)
        q = p + n * off; ring.append((q[0], q[1], Z0 + h))
    rings.append(ring)
V, Fc = [], []
for ring in rings: V += ring
for k in range(RINGS):
    for i in range(N):
        a, b, c, d = k * N + i, k * N + (i + 1) % N, (k + 1) * N + (i + 1) % N, (k + 1) * N + i
        mid = base[i]; hmid = (k + .5) / RINGS * roof_h(*mid)
        nxt = base[(i + 1) % N]
        if mid[0] > 19.5 and nxt[0] > 19.5 and hmid < max(arch_top(mid[1], 0.18), arch_top(nxt[1], 0.18)): continue   # the frame covers this cut
        Fc.append((a, d, c, b))
walls = obj('SF-WALLS (natural, plan outline)', V, Fc, coll=C_SHELL)

def tri_fill(boundary, step, keep=lambda x, y: True):
    pth = Path(boundary); lo, hi = boundary.min(0), boundary.max(0)
    gx, gy = np.meshgrid(np.arange(lo[0], hi[0], step), np.arange(lo[1], hi[1], step)); g = np.c_[gx.ravel(), gy.ravel()] + rng.uniform(-step * .2, step * .2, (gx.size, 2))
    g = g[pth.contains_points(g, radius=-step * 0.6)]; pts = np.r_[boundary, g]; tri = Delaunay(pts)
    cen = pts[tri.simplices].mean(1); ok = pth.contains_points(cen) & np.array([keep(*c) for c in cen]); return pts, tri.simplices[ok]
def floor_z(x, y):
    z = Z0 + 0.03 * nz(x, y, 0, 1.3)
    b = feat['SF-BENCH']; (ax_, ay), (bx_, by_) = b['from'], b['to']; d = b['depth']
    if (x >= ax_ and y >= ay - d) or (x >= bx_ - d and y >= by_): z += b['height'] * (0.85 + 0.15 * nz(x, y, 2, 1.7))
    (lx0, ly0), (lx1, ly1) = feat['SF-LIP']['at']
    if lx0 <= x <= lx1 and ly0 <= y <= ly1: z += feat['SF-LIP']['height'] * smooth(lx0, lx0 + 0.6, x)
    r = math.hypot(x - CX, y - CY); R = feat['SF-HEAP']['terraces'][0][0]
    if r < R: z += 1.2 * (1 - (r / R) ** 2) ** 0.9 * (0.92 + 0.08 * nz(x, y, 4, 2.5))
    return z
fb = np.array([[v[0], v[1]] for v in rings[0]]); pts, tris = tri_fill(fb, 0.16 if not QUICK else 0.25)
floor = obj('SF-FLOOR (floor, bench, lip, heap at N01)', [(x, y, floor_z(x, y)) for x, y in pts], tris, coll=C_SHELL)
def hole_poly(rim=feat['SF-HOLE']['rim']):
    out = []
    for a in np.linspace(0, 2 * math.pi, 72, endpoint=False):
        c, s = math.cos(a), math.sin(a); r = (HX1 - HX0) / 2 / max(abs(c), abs(s)); r += rim * (0.5 + 0.5 * nz(c * 2, s * 2, 9)); out.append((CX + c * r, CY + s * r))
    return Path(out)
hp = hole_poly(); tb = np.array([[v[0], v[1]] for v in rings[-1]])
def loop_resample(P, step):
    P = np.asarray(P, float); L = np.r_[0, np.cumsum(np.hypot(*np.diff(np.r_[P, P[:1]], axis=0).T))]; t = np.linspace(0, L[-1], max(8, int(L[-1] / step)), endpoint=False)
    return np.c_[np.interp(t, L, np.r_[P[:, 0], P[0, 0]]), np.interp(t, L, np.r_[P[:, 1], P[0, 1]])]
hb = loop_resample(hp.vertices, 0.12); tbp = Path(tb); hpp = Path(hb)
gx_, gy_ = np.meshgrid(np.arange(tb[:, 0].min(), tb[:, 0].max(), 0.25), np.arange(tb[:, 1].min(), tb[:, 1].max(), 0.25))
gg = np.c_[gx_.ravel(), gy_.ravel()] + rng.uniform(-0.05, 0.05, (gx_.size, 2)); gg = gg[tbp.contains_points(gg, radius=-0.15)]
gg = gg[~hpp.contains_points(gg) & (np.min(np.hypot(gg[:, None, 0] - hb[None, :, 0], gg[:, None, 1] - hb[None, :, 1]), axis=1) > 0.1)]
rp = np.r_[tb, hb, gg]; tri = Delaunay(rp); cen = rp[tri.simplices].mean(1); keep = tbp.contains_points(cen) & ~hpp.contains_points(cen)
roofv = [(x, y, Z0 + roof_h(x, y)) for x, y in rp]
for i, (x, y) in enumerate(tb): roofv[i] = rings[-1][i]
roof = obj('SF-ROOF (dome, ragged sky)', roofv, tri.simplices[keep], coll=C_SHELL)
THROAT_TOP = Z0 + 11.6; lv, lf = [], []; lp = loop_resample(hb, 0.18); nL = len(lp); LEV = 10
for li_ in range(LEV + 1):       # the sky throat: the hole rises 3.5 m through crazed clay layers to daylight, tapering as it goes
    t = li_ / LEV
    for x, y in lp:
        zb = Z0 + roof_h(x, y); z = zb + t * (THROAT_TOP - zb)
        sc_ = 0.985 - 0.13 * t + 0.035 * nz(x * 1.7, y * 1.7, z * 2.6, 1.0) + 0.02 * math.sin(z * 11.0)
        lv.append((CX + (x - CX) * sc_, CY + (y - CY) * sc_, z))
for li_ in range(LEV):
    for j in range(nL): lf.append((li_ * nL + j, li_ * nL + (j + 1) % nL, (li_ + 1) * nL + (j + 1) % nL, (li_ + 1) * nL + j))
rim_lip = obj('SF-THROAT crazed sky shaft (3.5 m to daylight)', lv, lf, coll=C_SHELL)
def arch_profile(grow=0.0, n_jamb=7, n_arc=26):
    yl, yr = 12.0 - ARCH_HALF - grow, 12.0 + ARCH_HALF + grow; sp = SPRING + grow
    pts_ = [(yl, sp * k / (n_jamb - 1)) for k in range(n_jamb)]
    for k in range(1, n_arc): th = math.pi * (1 - k / n_arc); pts_.append((12.0 + (ARCH_HALF + grow) * math.cos(th), sp + (CROWN - SPRING) * math.sin(th)))
    pts_ += [(yr, sp * (1 - k / (n_jamb - 1))) for k in range(n_jamb)]; return pts_
prof = arch_profile(); nP = len(prof); xs_ = np.arange(19.9, 32.01, 0.4); tv, tf = [], []
zfl = lambda x: Z0 - max(0.0, x - 20.0) / 26.0
for x in xs_:
    for k, (y, z) in enumerate(prof):
        e = 0.06 * nz(x * 0.9, y * 1.3, z * 1.1, 1.0) if 0 < k < nP - 1 else 0.0; c_ = Vector((0, y - 12.0, z - SPRING * 0.5)).normalized() * e
        tv.append((x, y + c_.y, zfl(x) + z + c_.z))
for i in range(len(xs_) - 1):
    for k in range(nP - 1): tf.append((i * nP + k, (i + 1) * nP + k, (i + 1) * nP + k + 1, i * nP + k + 1))
base_f = len(tv)                                   # tunnel floor strip (walkable)
for x in xs_:
    for y in np.linspace(12.0 - ARCH_HALF, 12.0 + ARCH_HALF, 5): tv.append((x, y, zfl(x) + 0.02 * nz(x, y, 31, 2.0)))
for i in range(len(xs_) - 1):
    for k in range(4): tf.append((base_f + i * 5 + k, base_f + i * 5 + k + 1, base_f + (i + 1) * 5 + k + 1, base_f + (i + 1) * 5 + k))
cap0 = len(tv); x_end = xs_[-1]                    # end cap far down R01
for y, z in prof: tv.append((x_end + 0.01, y, zfl(x_end) + z))
tf.append(tuple(range(cap0, cap0 + nP)))
fr0 = len(tv); outer = arch_profile(0.5)           # frame ring at the room face, and a sleeve back into the rock
for (y, z), (yo, zo) in zip(prof, outer):
    tv.append((19.9 + 0.03 * nz(y, z, 41, 2.0), y, Z0 + z)); tv.append((19.85 + 0.06 * nz(yo, zo, 43, 1.5), yo, Z0 + zo)); tv.append((20.75, yo, Z0 + zo))
for k in range(nP - 1):
    a0, a1 = fr0 + 3 * k, fr0 + 3 * (k + 1); tf.append((a0, a1, a1 + 1, a0 + 1)); tf.append((a0 + 1, a1 + 1, a1 + 2, a0 + 2))
tunnel = obj('R01 tunnel (arched portal, to N02)', tv, tf, coll=C_SHELL)
bm = bmesh.new(); bm.from_mesh(tunnel.data); bmesh.ops.triangulate(bm, faces=[f_ for f_ in bm.faces if len(f_.verts) > 4], quad_method='BEAUTY', ngon_method='EAR_CLIP'); bm.to_mesh(tunnel.data); bm.free()
ox = (OUTC['x'][0] + OUTC['x'][1]) / 2
bm = bmesh.new(); bmesh.ops.create_icosphere(bm, subdivisions=5, radius=1.0); me = bpy.data.meshes.new('SF-OUT outcrop'); bm.to_mesh(me); bm.free()
for v in me.vertices:
    p = v.co.copy(); p = p * (1 + 0.22 * noise.noise(p * 1.6) + 0.08 * math.sin(p.z * 9)); v.co = Vector((ox + p.x * 1.7, 5.4 + p.y * 1.3, Z0 + 0.9 + p.z * 1.9))
me.shade_smooth(); outcrop = bpy.data.objects.new('SF-OUT outcrop (re-read by the matched camera)', me); C_SHELL.objects.link(outcrop)
SHELL = [walls, floor, roof, tunnel, outcrop, rim_lip]
log('shell', {o.name: len(o.data.vertices) for o in SHELL})

def bvh_of(objs):
    V, P = [], []
    for o in objs:
        mw = o.matrix_world; off = len(V); V += [mw @ v.co for v in o.data.vertices]; P += [[off + i for i in p.vertices] for p in o.data.polygons]
    return BVHTree.FromPolygons(V, P)
BVH_FLOOR = bvh_of([floor]); BVH_WALLS = bvh_of([walls, roof, tunnel, outcrop, rim_lip]); BVH_CLAY = bvh_of([walls, roof, tunnel, outcrop])   # clay caps stop at the sky hole's edge (D8)

# ================================================================== traced stones -> geometry (silhouettes from the matched camera)
def rays(uv): return CAMLIB.rays(CM, np.asarray(uv, float))
def cast(bvh, uv):
    D = rays(uv); out = []
    for d in D:
        loc, nor, idx, dist = bvh.ray_cast(CW, Vector(d), 120.0); out.append(None if loc is None else (loc, nor, dist))
    return D, out
def ray_offset(d, h, t_hit):
    """First point along the camera ray that stands no more than h above the plan floor (keeps the image position)."""
    d = Vector(d); t = max(0.2, t_hit - 3.0)
    while t < t_hit:
        p = CW + d * t
        if p.z - floor_z(p.x, p.y) <= h:
            lo = t - 0.02
            for _ in range(8):
                m_ = (lo + t) / 2; q = CW + d * m_
                if q.z - floor_z(q.x, q.y) <= h: t = m_
                else: lo = m_
            return CW + d * t
        t += 0.02
    return CW + d * t_hit + Vector((0, 0, h))
def resample(o, step):
    o = np.asarray(o, float); L = np.r_[0, np.cumsum(np.hypot(*np.diff(np.r_[o, o[:1]], axis=0).T))]
    n = max(6, int(L[-1] / step)); t = np.linspace(0, L[-1], n, endpoint=False)
    return np.c_[np.interp(t, L, np.r_[o[:, 0], o[0, 0]]), np.interp(t, L, np.r_[o[:, 1], o[0, 1]])]
FLOOR_KINDS = ('floor plate', 'heap shard', 'loose shard', 'pebble')
stone_objs = {}; relief_log = {}
for s in ST['stones']:
    sid = int(s['id'][1:]); area = s['area_px']; kind = s['kind']
    if kind in FLOOR_KINDS:
        o = resample(s['outline'], max(4.0, math.sqrt(area) / 9))
        D, Hh = cast(BVH_FLOOR, o)
        ok = [i for i, h in enumerate(Hh) if h is not None]
        if len(ok) < 4: continue
        dist = float(np.median([Hh[i][2] for i in ok])); mpp = dist / FPX
        side, shadow = s['relief']['side_px'], s['relief']['shadow_px']
        t = float(np.clip(side * mpp * 1.3, 0.03, 0.10 if kind == 'floor plate' else 0.08)); proud = 0.0
        if kind in ('heap shard', 'loose shard'): proud = float(np.clip(shadow * mpp * 0.6, 0.0, 0.10))
        if kind == 'pebble': t = float(np.clip(math.sqrt(area) * mpp * 0.45, 0.04, 0.16))
        top, bot = [], []; fz = np.array([floor_z(Hh[i][0].x, Hh[i][0].y) for i in ok])
        if kind == 'floor plate' and np.max(np.abs(np.diff(np.r_[fz, fz[:1]]))) > 0.25:   # straddles the bench or lip step: an even slab on the level most of its outline sits on
            zc = (fz.min() if np.mean(fz < (fz.min() + fz.max()) / 2) >= 0.5 else fz.max()) + t
            for i in ok:
                d = Vector(D[i]); q = CW + d * ((zc - CW.z) / d.z); top.append(q); bot.append(q - Vector((0, 0, t + 0.03)))
            relief_log.setdefault('_flattened', []).append(s['id'])
        else:
          for i in ok:
            q = ray_offset(D[i], t + proud, Hh[i][2]); top.append(q); bot.append(Vector((q.x, q.y, floor_z(q.x, q.y) - 0.03)))
          a3 = 0.5 * sum((top[i].cross(top[(i + 1) % len(top)]) for i in range(len(top))), Vector()).length; stretch = a3 / max(1e-6, area * mpp * mpp)
          if kind in ('heap shard', 'loose shard') and stretch > 2.0:   # the heap runs along the plate camera's rays here: lay the shard askew in the pile instead of smearing it
              dc = Vector(rays([s['centroid']])[0]); hc = BVH_FLOOR.ray_cast(CW, dc, 120.0)
              if hc[0] is not None:
                  n_s = hc[1] if hc[1].dot(dc) < 0 else -hc[1]; n_p = (n_s - dc).normalized(); P0 = hc[0] + n_s * (0.5 * t + proud); top, bot = [], []
                  for i in ok:
                      d = Vector(D[i]); den = d.dot(n_p); den = den if abs(den) > 1e-4 else -1e-4; q = CW + d * ((P0 - CW).dot(n_p) / den); top.append(q); bot.append(q - n_p * (t + 0.02))
                  relief_log.setdefault('_tilted', []).append(s['id'])
        n = len(top); A = sum((top[i].x * top[(i + 1) % n].y - top[(i + 1) % n].x * top[i].y) for i in range(n))
        if A < 0: top.reverse(); bot.reverse()
        verts = top + bot; faces = [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))] + [(i, n + i, n + (i + 1) % n, (i + 1) % n) for i in range(n)]
        ob = obj(f"{s['id']} {kind}", verts, faces, smooth_shade=False, coll=C_STONES)
        bm = bmesh.new(); bm.from_mesh(ob.data); bmesh.ops.triangulate(bm, faces=bm.faces[:], quad_method='BEAUTY', ngon_method='EAR_CLIP'); bm.to_mesh(ob.data); bm.free()
        relief_log[s['id']] = {'thick_m': round(t, 3), 'proud_m': round(proud, 3), 'dist_m': round(dist, 2)}
    else:  # clay: a relief cap on the wall or roof, raised toward the camera so the outline stays exact
        m = (STONE_IDS == sid).astype(np.uint8)
        x0, y0, x1, y1 = s['bbox']; sub = m[y0:y1, x0:x1]
        if sub.sum() < 50: continue
        edt = cv2.distanceTransform(np.pad(sub, 1), cv2.DIST_L2, 5)[1:-1, 1:-1]
        g = float(np.clip(math.sqrt(area) / 7, 8, 30)); o = resample(s['outline'], g / 1.4)
        gx, gy = np.meshgrid(np.arange(x0 + g / 2, x1, g), np.arange(y0 + g / 2, y1, g)); gp = np.c_[gx.ravel(), gy.ravel()]
        pth = Path(np.array(s['outline'], float)); gp = gp[pth.contains_points(gp, radius=-g * 0.35) if len(gp) else np.zeros(0, bool)]
        P2 = np.r_[o, gp]; ed = np.r_[np.zeros(len(o)), [edt[int(min(max(q[1] - y0, 0), y1 - y0 - 1)), int(min(max(q[0] - x0, 0), x1 - x0 - 1))] for q in gp]]
        D, Hh = cast(BVH_CLAY, P2)
        if sum(h is not None for h in Hh) < 6: continue
        dist = float(np.median([h[2] for h in Hh if h is not None])); mpp = dist / FPX; R = 0.35 * math.sqrt(area)
        depth = float(np.clip(0.12 + s['relief']['shadow_px'] * mpp * 2.0 + 0.04 * math.sqrt(area) * mpp, 0.12, 0.75))
        if s['plan']['surface'] == 'roof': depth *= 0.6
        nsum = Vector()
        for h, d in zip(Hh, D):
            if h is not None: nn = Vector(h[1]); nsum += (-nn if nn.dot(Vector(d)) > 0 else nn)
        nbar = nsum.normalized() if nsum.length > 1e-6 else -Vector(D[0])
        verts, idx = [], {}
        for i, (h, d) in enumerate(zip(Hh, D)):
            if h is None: continue
            k_ = depth * smooth(0, R, ed[i]); idx[i] = len(verts); verts.append(h[0] + nbar * k_)   # bulges out of its wall along the mean normal: holds from every view
        tri = Delaunay(P2); cen = P2[tri.simplices].mean(1); inside = pth.contains_points(cen); lim = max(0.6, 4.0 * g * mpp * 1.5)
        faces = [tuple(idx[j] for j in t_) for t_, ins in zip(tri.simplices, inside) if ins and all(j in idx for j in t_)
                 and max((verts[idx[t_[0]]] - verts[idx[t_[1]]]).length, (verts[idx[t_[1]]] - verts[idx[t_[2]]]).length, (verts[idx[t_[2]]] - verts[idx[t_[0]]]).length) < lim]
        if not faces: continue
        ob = obj(f"{s['id']} clay ({s['plan']['surface']})", verts, faces, coll=C_STONES)
        relief_log[s['id']] = {'depth_m': round(depth, 3), 'dist_m': round(dist, 2)}
    ob.pass_index = sid; stone_objs[s['id']] = ob
log('stones built', len(stone_objs))

# ================================================================== props at the plan marks, and the husks from their traced outlines
BVH_GROUND = bvh_of([floor] + [o for k, o in stone_objs.items() if 'clay' not in o.name])
def ground(x, y, z0=None):
    loc, *_ = BVH_GROUND.ray_cast(Vector((x, y, (z0 if z0 is not None else Z0 + 4))), Vector((0, 0, -1)), 30.0); return loc.z if loc else floor_z(x, y)
def near_wall(pt):
    i = int(np.argmin(np.hypot(*(base - np.array(pt)).T))); return base[i], nrm[i]
PROPS = []
def add(o): C_PROPS.objects.link(o) if o.name not in C_PROPS.objects else None; PROPS.append(o); return o
def prim(kind, name, **kw):
    getattr(bpy.ops.mesh, kind)(**kw); o = bpy.context.active_object; o.name = name
    for c in o.users_collection: c.objects.unlink(o)
    C_PROPS.objects.link(o); PROPS.append(o); return o
for cid in ('C1', 'C2', 'C3'):
    x, y = marks[cid]['at']; z = ground(x, y)
    for j in range(4):
        dx, dy = random.uniform(-.1, .1), random.uniform(-.1, .1); hgt = random.uniform(.12, .32); r = random.uniform(.035, .055)
        c = prim('primitive_cylinder_add', f'{cid} candle stub', vertices=16, radius=r, depth=hgt, location=(x + dx, y + dy, z + hgt / 2))
        f = prim('primitive_uv_sphere_add', f'{cid} flame', segments=10, ring_count=8, radius=.018, location=(x + dx, y + dy, z + hgt + .035)); f.scale = (1, 1, 2.6)
    li = bpy.data.lights.new(f'{cid} candle light', 'POINT'); li.energy = 40; li.color = (1.0, 0.55, 0.24); li.shadow_soft_size = 0.04
    lo = bpy.data.objects.new(f'{cid} candle light', li); lo.location = (x, y, z + .42); C_LIGHT.objects.link(lo)
LABEL = np.load(os.path.join(F, 'Regions', 'regions.npz'))['label'].astype(np.int32); ART_L = cv2.cvtColor(cv2.imread(REF), cv2.COLOR_BGR2LAB)[:, :, 0]
def fungus_caps(fid):   # one shelf per bright cap traced in the art: Otsu on lightness inside the fungus region, then its parts
    r = next(r for r in RG['regions'] if r['name'].startswith(f'amber fungus {fid}')); rid = int(r['id'][1:]); x0, y0, x1, y1 = r['bbox']
    m = LABEL[y0:y1, x0:x1] == rid; l = ART_L[y0:y1, x0:x1]; th, _ = cv2.threshold(l[m].astype(np.uint8), 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)
    b = cv2.morphologyEx(((l > th) & m).astype(np.uint8), cv2.MORPH_OPEN, np.ones((3, 3), np.uint8)); n_, _, st_, ce_ = cv2.connectedComponentsWithStats(b)
    return sorted([((float(ce_[i, 0] + x0), float(ce_[i, 1] + y0)), int(st_[i, 2])) for i in range(1, n_) if st_[i, 4] > 0.03 * m.sum()], key=lambda c: -c[1])
fungus_log = {}
for fid in ('F1', 'F2'):   # each cap grows where its traced pixel's camera ray meets the built surface (bench face, outcrop, wall)
    cen, nhs = [], []
    for (u, v), wpx in fungus_caps(fid):
        d = Vector(rays([[u, v]])[0]); hits = [h for h in (BVH_WALLS.ray_cast(CW, d, 120.0), BVH_FLOOR.ray_cast(CW, d, 120.0)) if h[0] is not None]
        if not hits: continue
        loc, nor, _, th = min(hits, key=lambda h: h[3]); nh = Vector((d.x, d.y, 0)); dh = nh.length; nh.normalize()
        e1, e2 = rays([[u - wpx / 2, v], [u + wpx / 2, v]]); w = 2 * th * math.sin(math.acos(min(1.0, float(np.dot(e1, e2)))) / 2)   # width from the edge rays (off-axis safe)
        if nor.z > 0.7: q = loc + Vector((0, 0, 0.04)); on = 'floor'          # a cap on the ground at the face's foot
        else: back = max(0.08, 0.45 * w / 2 - 0.04); q = CW + d * (th - back / max(dh, 0.3)); on = 'face'   # back edge sinks 4 cm into the face
        ph = random.uniform(0, 6.28); o = prim('primitive_cylinder_add', f'{fid} amber fungus cap', vertices=40, radius=1.0, depth=1.0, location=q)
        for vt in o.data.vertices:
            a = math.atan2(vt.co.y, vt.co.x); rr = 1 + 0.10 * math.sin(3 * a + ph) + 0.05 * math.sin(7 * a + 2 * ph); vt.co.x *= rr; vt.co.y *= rr; vt.co.z += 0.33 * math.sin(5 * a + ph)
        o.scale = (0.45 * w / 2, w / 2, 0.06); o.rotation_euler = (random.uniform(-.06, .06), random.uniform(-.10, .03), math.atan2(nh.y, nh.x)); cen.append(q); nhs.append(nh)
        fungus_log.setdefault(fid, []).append({'image_px': [round(u), round(v)], 'width_m': round(w, 2), 'at': [round(q.x, 2), round(q.y, 2), round(q.z, 2)], 'on': on})
    if not cen: continue
    c_ = sum(cen, Vector()) / len(cen) - (sum(nhs, Vector()) / len(nhs)) * 0.6 + Vector((0, 0, 0.2))   # lights the floor and face round the cluster
    li = bpy.data.lights.new(f'{fid} fungus glow', 'POINT'); li.energy = 15; li.color = (1, .55, .15); lo = bpy.data.objects.new(f'{fid} fungus glow', li)
    lo.location = c_; C_LIGHT.objects.link(lo)
log('fungus caps from the art', fungus_log)
# husks: sphere-swept from the traced silhouette. Each disc of the region's medial axis becomes a ball resting on the heap along its own
# camera ray, so the plate camera sees the traced silhouette and every other view sees round, stuffed knit limbs (not a camera-facing shell).
def husk_balls(rid, bbox):
    x0, y0, x1, y1 = bbox; sub = (LABEL[y0:y1, x0:x1] == rid).astype(np.uint8) * 255
    sub = (cv2.GaussianBlur(np.pad(sub, 12), (0, 0), 3.0) > 127).astype(np.uint8); edt = cv2.distanceTransform(sub, cv2.DIST_L2, 5)
    ridge = np.zeros(edt.shape, bool)
    for dy, dx in ((0, 1), (1, 0), (1, 1), (1, -1)):   # medial axis: a ridge across at least one direction
        a_ = np.roll(edt, (dy, dx), (0, 1)); b_ = np.roll(edt, (-dy, -dx), (0, 1)); ridge |= (edt >= a_) & (edt >= b_) & ((edt > a_) | (edt > b_))
    ridge &= edt >= 3.5; ys, xs = np.nonzero(ridge); rr_ = edt[ys, xs]; keep = []
    for i in np.argsort(-rr_):
        if all((xs[i] - xs[j]) ** 2 + (ys[i] - ys[j]) ** 2 > (0.4 * max(rr_[i], rr_[j])) ** 2 for j in keep): keep.append(i)
    return sub, [(float(xs[i] + x0 - 12), float(ys[i] + y0 - 12), float(rr_[i])) for i in keep]
def husk_mesh(name, balls_px, k):
    mbd = bpy.data.metaballs.new(name); mbd.resolution = 0.05; mbd.render_resolution = 0.03; mbd.threshold = 0.6
    mo = bpy.data.objects.new(name + ' (balls)', mbd); C_PROPS.objects.link(mo); out = []
    for u, v, rp in balls_px:
        d = Vector(rays([[u, v]])[0]); loc, _, _, th = BVH_GROUND.ray_cast(CW, d, 120.0)
        if loc is None: continue
        R = rp * th / FPX
        for _ in range(2): c = ray_offset(d, R, th); R = rp * (c - CW).length / FPX
        el = mbd.elements.new(); el.co = c; el.radius = R * k / 0.575; el.stiffness = 2.0; out.append((c, R))
    dg = bpy.context.evaluated_depsgraph_get(); me = bpy.data.meshes.new_from_object(mo.evaluated_get(dg)); bpy.data.objects.remove(mo); bpy.data.metaballs.remove(mbd)
    me.name = name; return me, out
def mesh_silhouette(me):
    P = np.array([v.co for v in me.vertices]); uv, dep = CAMLIB.project(CM, P); m = np.zeros((H, W), np.uint8)
    tris = [p.vertices[:] for p in me.polygons]; cv2.fillPoly(m, [np.round(uv[list(t)]).astype(np.int32) for t in tris], 1); return m
husk_log = {}
for r in RG['regions']:
    if not r['name'].startswith('doll husk'): continue
    rid = int(r['id'][1:]); sub, balls_px = husk_balls(rid, r['bbox']); target = (LABEL == rid); k = 0.80
    for it in range(3):   # calibrate the ball radii so the plate-camera silhouette has the traced area
        me, balls = husk_mesh(r['name'], balls_px, k); sil = mesh_silhouette(me) > 0; ratio = target.sum() / max(1, sil.sum())
        iou = float((sil & target).sum() / max(1, (sil | target).sum()))
        if abs(ratio - 1) < 0.06 or it == 2: break
        bpy.data.meshes.remove(me); k *= ratio ** 0.8
    for pg in me.polygons: pg.use_smooth = True
    ho = bpy.data.objects.new(r['name'], me); C_PROPS.objects.link(ho); ho.pass_index = 400 + rid; PROPS.append(ho)
    span = max((a[0] - b[0]).length for a in balls for b in balls) if len(balls) > 1 else 0
    husk_log[r['name']] = {'balls': len(balls), 'k': round(k, 3), 'silhouette_iou': round(iou, 3), 'area_ratio': round(float(ratio), 3), 'length_m': round(span + 2 * max(R for _, R in balls), 2), 'faces': len(me.polygons)}
log('husks sphere-swept from the trace', husk_log)
# brass wire frame W1 at its plan mark, real size (3 x 1.5 m, Tripo brief): two clay posts, 7 brass pegs each, wires crossing and parallel.
# The art draws it 4.8 m tall at the plan's depth (D10), so the plan's size and place win over the traced silhouette here.
p, n = near_wall(marks['W1']['at']); tg = np.array([-n[1], n[0]]); zb = floor_z(*marks['W1']['at']); POSTS = []; pegs = []; wires = 0
for side in (-1.5, 1.5):
    c = p - n * 0.35 + tg * side
    po = prim('primitive_cube_add', 'W1 clay post', size=1, location=(c[0], c[1], zb + 0.85)); po.scale = (0.34, 0.34, 1.75); po.rotation_euler = (0, 0, math.atan2(tg[1], tg[0])); POSTS.append(po)
    q = c - n * 0.2; pegs.append([Vector((q[0], q[1], zb + 0.30 + k * 0.19)) for k in range(7)])
    for e in pegs[-1]: prim('primitive_cylinder_add', 'W1 brass peg', vertices=8, radius=.022, depth=.12, location=e).rotation_euler = (math.pi / 2, 0, math.atan2(n[1], n[0]))
for k in range(7):
    for a_, b_ in ((pegs[0][k], pegs[1][6 - k]), (pegs[0][k], pegs[1][k])):
        d = b_ - a_; w = prim('primitive_cylinder_add', 'W1 brass wire', vertices=6, radius=.006, depth=d.length, location=(a_ + b_) / 2)
        w.rotation_mode = 'QUATERNION'; w.rotation_quaternion = d.to_track_quat('Z', 'Y'); wires += 1
# hanging roots R1: the traced strands themselves (every pixel of the art's root region), inflated into round ribbons on a plane
# through the sky hole that faces the camera, so the silhouette is the art's from the plate camera
rr = next(r for r in RG['regions'] if r['name'].startswith('hanging roots')); rid = int(rr['id'][1:]); x0, y0, x1, y1 = rr['bbox']
sub = (LABEL[y0:y1, x0:x1] == rid).astype(np.uint8); edt = cv2.distanceTransform(np.pad(sub, 1), cv2.DIST_L2, 5)[1:-1, 1:-1]
cs, _ = cv2.findContours(sub, cv2.RETR_LIST, cv2.CHAIN_APPROX_NONE); cont = [resample(c_[:, 0].astype(float) + [x0, y0], 2.0) for c_ in cs if len(c_) >= 8]
cont = np.vstack(cont) if cont else np.zeros((0, 2)); gx, gy = np.meshgrid(np.arange(x0 + 0.5, x1, 2.0), np.arange(y0 + 0.5, y1, 2.0)); gp = np.c_[gx.ravel(), gy.ravel()]
ei = edt[(gp[:, 1] - y0).astype(int).clip(0, y1 - y0 - 1), (gp[:, 0] - x0).astype(int).clip(0, x1 - x0 - 1)]; gp = gp[ei >= 1.5]; ei = ei[ei >= 1.5]
P2 = np.r_[cont, gp]; ed = np.r_[np.zeros(len(cont)), ei]; pn = Vector((CX - CW.x, CY - CW.y, 0)).normalized(); pc = Vector((CX, CY, Z0 + 6.5)); rverts = []
for d, e in zip(rays(P2), ed):
    d = Vector(d); t_ = (pc - CW).dot(pn) / max(1e-6, d.dot(pn)); rverts.append(CW + d * (t_ - e * t_ / FPX))   # pulled toward the camera by its local radius
tri = Delaunay(P2); sm = tri.simplices; cen = P2[sm].mean(1)
ins = sub[(cen[:, 1] - y0).astype(int).clip(0, y1 - y0 - 1), (cen[:, 0] - x0).astype(int).clip(0, x1 - x0 - 1)] > 0
el = np.max(np.linalg.norm(P2[sm] - P2[np.roll(sm, 1, 1)], axis=2), axis=1); keep = ins & (el < 6.0)
ro = obj('R1 hanging roots (traced strands)', rverts, [tuple(int(j) for j in t_) for t_ in sm[keep]], coll=C_PROPS); PROPS.append(ro); roots = int(keep.sum())
log('props', {'wires': wires, 'roots': roots, 'objects': len(PROPS)})

# ================================================================== camera (process step 6: the matched camera) and the check cameras
def camera(name, loc=None, at=None, fov=60, matrix=None, lens=None, shift=(0, 0)):
    cd = bpy.data.cameras.new(name); cd.clip_start = .05; cd.clip_end = 200
    if lens: cd.sensor_fit = 'HORIZONTAL'; cd.sensor_width = 36.0; cd.lens = lens; cd.shift_x, cd.shift_y = shift
    else: cd.sensor_fit = 'HORIZONTAL'; cd.angle = math.radians(fov)
    co = bpy.data.objects.new(name, cd); C_CAMS.objects.link(co)
    if matrix is not None: co.matrix_world = matrix
    else: co.location = loc; co.rotation_euler = (Vector(at) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler()
    return co
bp = MC['blender']; cols = [Vector(c) for c in bp['matrix_cols']]
Mw = Matrix(((cols[0].x, cols[1].x, cols[2].x, cols[3].x), (cols[0].y, cols[1].y, cols[2].y, cols[3].y), (cols[0].z, cols[1].z, cols[2].z, cols[3].z), (0, 0, 0, 1)))
cam = camera('Plate 01 matched camera', matrix=Mw, lens=bp['lens'], shift=(bp['shift_x'], bp['shift_y']))
rev = camera('Check: reverse (from the exit)', (19.0, 9.0, Z0 + 2.2), (8.0, 15.5, Z0 + 0.8), 75)
side = camera('Check: south-west, low (unseen returns)', (6.2, 9.8, Z0 + 1.6), (14.5, 13.5, Z0 + 0.8), 78)
top = camera('Check: top (north up)', (12.0, 12.0, Z0 + 30), (12.0, 12.001, Z0), 60); top.data.type = 'ORTHO'; top.data.ortho_scale = 22
sc.camera = cam; r = sc.render; r.resolution_x, r.resolution_y = W, H
from bpy_extras.object_utils import world_to_camera_view
LMK = {'exit N jamb floor': (20, 14, -60), 'exit S jamb floor': (20, 10, -60), 'exit N jamb head': (20, 14, -56.5), 'exit S jamb head': (20, 10, -56.5), 'N01 heap centre': (12, 12, -60), 'sky hole centre': (12, 12, -52)}
cam_check = {}
for k, p in LMK.items():
    v = world_to_camera_view(sc, cam, Vector(p)); bl = (v.x * W, (1 - v.y) * H); mo = CAMLIB.project(CM, [p])[0][0]
    cam_check[k] = {'blender_px': [round(bl[0], 1), round(bl[1], 1)], 'model_px': [round(float(mo[0]), 1), round(float(mo[1]), 1)], 'diff_px': round(math.hypot(bl[0] - mo[0], bl[1] - mo[1]), 2)}
log('camera check max diff px', max(v['diff_px'] for v in cam_check.values()))

# ================================================================== projection UVs and the 'seen' weight (faces the plate camera and is not hidden)
RECEIVERS = [o for o in SHELL if o is not rim_lip] + list(stone_objs.values()) + [o for o in PROPS if o.name.startswith('doll husk') or o.name.startswith('W1 clay post')]
BVH_ALL = bvh_of(RECEIVERS + [o for o in PROPS if o.type == 'MESH' and not o.name.startswith('doll husk')])
for o in RECEIVERS:
    me = o.data; P = np.array([o.matrix_world @ v.co for v in me.vertices]); uv, depth = CAMLIB.project(CM, P)
    uvl = me.uv_layers.new(name='proj'); vi = np.array([l.vertex_index for l in me.loops])
    uvl.data.foreach_set('uv', np.c_[uv[vi, 0] / W, 1 - uv[vi, 1] / H].ravel().astype(np.float32))
    me.calc_normals_split() if hasattr(me, 'calc_normals_split') else None
    nm = np.array([o.matrix_world.to_3x3() @ v.normal for v in me.vertices]); tc = np.array(MC['C']) - P; dist = np.linalg.norm(tc, axis=1); tc /= dist[:, None]
    cosv = np.abs((nm * tc).sum(1)); face = np.clip((cosv - 0.15) / 0.30, 0, 1); face = face * face * (3 - 2 * face); inframe = (uv[:, 0] >= 0) & (uv[:, 0] < W) & (uv[:, 1] >= 0) & (uv[:, 1] < H) & (depth > 0)
    vis = np.zeros(len(P))
    for i in np.nonzero(inframe & (face > 0))[0]:
        p = Vector(P[i]); d = Vector(tc[i]); loc, *_ = BVH_ALL.ray_cast(p + d * 0.03, d, float(dist[i]) - 0.08); vis[i] = 1.0 if loc is None else 0.0
    w = face * vis * inframe; at = me.color_attributes.new('seen', 'FLOAT_COLOR', 'POINT'); at.data.foreach_set('color', np.repeat(w, 4).astype(np.float32))
log('projection uvs + seen weights on', len(RECEIVERS), 'objects')

# ================================================================== materials: projected de-lit albedo where seen, procedural elsewhere
def img(path, colorspace='Non-Color'):
    im = bpy.data.images.load(path, check_existing=True); im.colorspace_settings.name = colorspace; return im
def node_mat(name):
    m = bpy.data.materials.new(name); nt = m.node_tree; nt.nodes.clear(); out = nt.nodes.new('ShaderNodeOutputMaterial'); bs = nt.nodes.new('ShaderNodeBsdfPrincipled')
    nt.links.new(bs.outputs[0], out.inputs[0]); return m, nt, bs, out
def lib(nt, fname, scale):
    tc = nt.nodes.new('ShaderNodeTexCoord'); mp = nt.nodes.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (scale,) * 3; nt.links.new(tc.outputs['Object'], mp.inputs['Vector'])
    im = nt.nodes.new('ShaderNodeTexImage'); im.projection = 'BOX'; im.projection_blend = 0.35
    if LIB.get(fname): im.image = bpy.data.images.load(LIB[fname], check_existing=True)
    nt.links.new(mp.outputs[0], im.inputs['Vector']); return im
PGOLD_PATH = os.path.join(TEXD, 'floor_gold_plan.png'); ALB_PATH = os.path.join(TEXD, 'albedo_proj.png'); GOLD_PATH = os.path.join(TEXD, 'gold_proj.png'); BUMP_PATH = os.path.join(TEXD, 'detail_proj.png')
PLATE_C = tuple(float(v) for v in MC['C'])
def view_w(nt, seen):
    """The art is a camera map for the matched view only: its weight is seen x smoothstep(dot(incoming ray, direction to the plate camera)),
    so any other camera (walking views, sides, cutaway) shows the scene's own materials instead of the painting stretched off-axis."""
    geo = nt.nodes.new('ShaderNodeNewGeometry'); vc = nt.nodes.new('ShaderNodeVectorMath'); vc.operation = 'SUBTRACT'; vc.inputs[0].default_value = PLATE_C
    nt.links.new(geo.outputs['Position'], vc.inputs[1]); vn = nt.nodes.new('ShaderNodeVectorMath'); vn.operation = 'NORMALIZE'; nt.links.new(vc.outputs[0], vn.inputs[0])
    dp = nt.nodes.new('ShaderNodeVectorMath'); dp.operation = 'DOT_PRODUCT'; nt.links.new(geo.outputs['Incoming'], dp.inputs[0]); nt.links.new(vn.outputs[0], dp.inputs[1])
    mr = nt.nodes.new('ShaderNodeMapRange'); mr.name = 'VIEW_FADE'; mr.interpolation_type = 'SMOOTHSTEP'; mr.inputs['From Min'].default_value = 0.990; mr.inputs['From Max'].default_value = 0.999
    nt.links.new(dp.outputs['Value'], mr.inputs['Value']); w = nt.nodes.new('ShaderNodeMath'); w.name = 'VIEW_W'; w.operation = 'MULTIPLY'
    nt.links.new(seen.outputs['Fac'], w.inputs[0]); nt.links.new(mr.outputs['Result'], w.inputs[1]); return w
def proj_mat(name, proc_rgb, tex, tscale, rough, gold=True, bump=0.25):
    m, nt, bs, _ = node_mat(name)
    uvn = nt.nodes.new('ShaderNodeUVMap'); uvn.uv_map = 'proj'
    alb = nt.nodes.new('ShaderNodeTexImage'); alb.name = 'ALBEDO'; alb.extension = 'CLIP'; nt.links.new(uvn.outputs[0], alb.inputs[0])
    if os.path.exists(ALB_PATH): alb.image = img(ALB_PATH, 'sRGB')
    seen = nt.nodes.new('ShaderNodeAttribute'); seen.attribute_name = 'seen'; wv = view_w(nt, seen)   # wv: seen x (ray comes from the plate camera)
    li = lib(nt, tex, tscale); pm = nt.nodes.new('ShaderNodeMix'); pm.name = 'PROC'; pm.data_type = 'RGBA'; pm.blend_type = 'MULTIPLY'; pm.inputs[0].default_value = 0.85
    pm.inputs[6].default_value = (*proc_rgb, 1); nt.links.new(li.outputs['Color'], pm.inputs[7]); m['lib_tex'] = tex
    mx = nt.nodes.new('ShaderNodeMix'); mx.name = 'PROJ_MIX'; mx.data_type = 'RGBA'; nt.links.new(wv.outputs[0], mx.inputs[0]); nt.links.new(pm.outputs[2], mx.inputs[6]); nt.links.new(alb.outputs['Color'], mx.inputs[7])
    nt.links.new(mx.outputs[2], bs.inputs['Base Color']); bs.inputs['Roughness'].default_value = rough
    if gold and os.path.exists(GOLD_PATH):
        gm = nt.nodes.new('ShaderNodeTexImage'); gm.image = img(GOLD_PATH); gm.extension = 'CLIP'; nt.links.new(uvn.outputs[0], gm.inputs[0])
        gw = nt.nodes.new('ShaderNodeMath'); gw.operation = 'MULTIPLY'; nt.links.new(gm.outputs['Color'], gw.inputs[0]); nt.links.new(wv.outputs[0], gw.inputs[1])
        nt.links.new(gw.outputs[0], bs.inputs['Metallic']); rr = nt.nodes.new('ShaderNodeMapRange'); rr.inputs['To Min'].default_value = rough; rr.inputs['To Max'].default_value = 0.3
        nt.links.new(gw.outputs[0], rr.inputs['Value']); nt.links.new(rr.outputs[0], bs.inputs['Roughness'])
    if bump and os.path.exists(BUMP_PATH):
        dm = nt.nodes.new('ShaderNodeTexImage'); dm.image = img(BUMP_PATH); dm.extension = 'CLIP'; nt.links.new(uvn.outputs[0], dm.inputs[0])
        bb = nt.nodes.new('ShaderNodeBump'); bb.inputs['Distance'].default_value = 0.004; nt.links.new(dm.outputs['Color'], bb.inputs['Height'])
        bw = nt.nodes.new('ShaderNodeMath'); bw.operation = 'MULTIPLY'; bw.inputs[1].default_value = bump; nt.links.new(wv.outputs[0], bw.inputs[0]); nt.links.new(bw.outputs[0], bb.inputs['Strength'])
        nt.links.new(bb.outputs['Normal'], bs.inputs['Normal'])
    return m
def simple(name, rgb, rough=0.6, metal=0.0, emit=None, strength=0.0, tex=None, tscale=1.0):
    m, nt, bs, _ = node_mat(name); bs.inputs['Base Color'].default_value = (*rgb, 1); bs.inputs['Roughness'].default_value = rough; bs.inputs['Metallic'].default_value = metal
    if tex:
        li = lib(nt, tex, tscale); mx = nt.nodes.new('ShaderNodeMix'); mx.data_type = 'RGBA'; mx.blend_type = 'MULTIPLY'; mx.inputs[0].default_value = 0.8
        mx.inputs[6].default_value = (*rgb, 1); nt.links.new(li.outputs['Color'], mx.inputs[7]); nt.links.new(mx.outputs[2], bs.inputs['Base Color'])
    if emit: bs.inputs['Emission Color'].default_value = (*emit, 1); bs.inputs['Emission Strength'].default_value = strength
    return m
def fungus_mat():   # amber shelf caps: the glow lives on the upper faces, rims and undersides fall dark so stacked caps separate (as in the art)
    m, nt, bs, _ = node_mat('M06 Amber fungus'); geo = nt.nodes.new('ShaderNodeNewGeometry'); sep = nt.nodes.new('ShaderNodeSeparateXYZ'); nt.links.new(geo.outputs['Normal'], sep.inputs[0])
    mr = nt.nodes.new('ShaderNodeMapRange'); mr.inputs['From Min'].default_value = -0.3; mr.inputs['From Max'].default_value = 0.95; mr.inputs['To Min'].default_value = 0.08; mr.inputs['To Max'].default_value = 1.0
    nt.links.new(sep.outputs['Z'], mr.inputs['Value']); bs.inputs['Base Color'].default_value = (0.30, 0.14, 0.03, 1); bs.inputs['Roughness'].default_value = 0.3
    bs.inputs['Emission Color'].default_value = (1.0, 0.46, 0.07, 1); nt.links.new(mr.outputs['Result'], bs.inputs['Emission Strength']); return m
def throat_mat():  # crazed pale clay layers rising to daylight (procedural: the throat is above the art's view)
    m, nt, bs, _ = node_mat('M10 Crazed sky throat'); tc = nt.nodes.new('ShaderNodeTexCoord')
    wv = nt.nodes.new('ShaderNodeTexWave'); wv.wave_type = 'BANDS'; wv.bands_direction = 'Z'; wv.inputs['Scale'].default_value = 1.1; wv.inputs['Distortion'].default_value = 7.0
    nt.links.new(tc.outputs['Object'], wv.inputs['Vector']); rp = nt.nodes.new('ShaderNodeValToRGB'); rp.color_ramp.elements[0].color = (0.46, 0.38, 0.32, 1); rp.color_ramp.elements[1].color = (0.66, 0.57, 0.49, 1)   # soft tiers, as in the art
    nt.links.new(wv.outputs['Fac'], rp.inputs['Fac']); vo = nt.nodes.new('ShaderNodeTexVoronoi'); vo.feature = 'DISTANCE_TO_EDGE'; vo.inputs['Scale'].default_value = 7.0; nt.links.new(tc.outputs['Object'], vo.inputs['Vector'])
    cr = nt.nodes.new('ShaderNodeMapRange'); cr.inputs['From Min'].default_value = 0.0; cr.inputs['From Max'].default_value = 0.04; cr.inputs['To Min'].default_value = 0.35; cr.inputs['To Max'].default_value = 1.0
    nt.links.new(vo.outputs['Distance'], cr.inputs['Value']); mx = nt.nodes.new('ShaderNodeMix'); mx.data_type = 'RGBA'; mx.blend_type = 'MULTIPLY'; mx.inputs[0].default_value = 1.0
    nt.links.new(rp.outputs['Color'], mx.inputs[6]); nt.links.new(cr.outputs[0], mx.inputs[7]); nt.links.new(mx.outputs[2], bs.inputs['Base Color']); bs.inputs['Roughness'].default_value = 0.9
    bb = nt.nodes.new('ShaderNodeBump'); bb.inputs['Strength'].default_value = 0.5; nt.links.new(wv.outputs['Fac'], bb.inputs['Height']); nt.links.new(bb.outputs['Normal'], bs.inputs['Normal']); return m
def build_materials():
    M = {'clay': proj_mat('M02 Red clay strata (projected albedo)', (0.30, 0.12, 0.07), 'plaster_rock_cliff.png', 0.35, 0.85),
         'roof': proj_mat('M05 Crumbling roof (projected albedo)', (0.20, 0.10, 0.06), 'plaster_rock_cliff.png', 0.35, 0.9, gold=False),
         'floor': proj_mat('M03 Grit floor and gold seams (projected albedo)', (0.10, 0.09, 0.08), 'ash_soot_charcoal.png', 2.0, 0.92),
         'plate': proj_mat('M01 Mended porcelain (projected albedo)', (0.55, 0.50, 0.43), 'clay_earthenware_cracked.png', 0.8, 0.32, bump=0.35),
         'husk': proj_mat('M09 Burlap husk (projected albedo)', (0.22, 0.20, 0.18), 'burlap_coarse_tan.png', 6.0, 0.95, gold=False, bump=0.6),
         'tunnel': proj_mat('Tunnel clay (projected albedo)', (0.12, 0.06, 0.04), 'plaster_rock_cliff.png', 0.5, 0.9, gold=False),
         'wax': simple('M07 Beeswax', (0.80, 0.66, 0.44), 0.45, tex='beeswax_dripped.png', tscale=4),
         'flame': simple('Flame', (1, .6, .25), emit=(1, .55, .2), strength=60),
         'fungus': fungus_mat(),
         'throat': throat_mat(), 'brass': simple('Brass', (0.72, 0.52, 0.26), 0.35, 1.0), 'roots': simple('M08 Hanging roots', (0.80, 0.72, 0.62), 0.85, emit=(0.85, 0.80, 0.74), strength=0.35, tex='bark_twig_dried.png', tscale=3)}
    return M
def assign(M):
    for o in (walls, outcrop): o.data.materials.clear(); o.data.materials.append(M['clay'])
    roof.data.materials.clear(); roof.data.materials.append(M['roof']); rim_lip.data.materials.clear(); rim_lip.data.materials.append(M['throat']); floor.data.materials.clear(); floor.data.materials.append(M['floor'])
    tunnel.data.materials.clear(); tunnel.data.materials.append(M['tunnel'])
    for k, o in stone_objs.items(): o.data.materials.clear(); o.data.materials.append(M['clay'] if 'clay' in o.name else M['plate'])
    for o in PROPS:
        if o.type not in ('MESH', 'CURVE'): continue
        o.data.materials.clear()
        if o.name.startswith('W1 clay post'): o.data.materials.append(M['clay']); continue
        key = 'husk' if o.name.startswith('doll husk') else 'wax' if 'candle stub' in o.name else 'flame' if 'flame' in o.name else 'fungus' if 'fungus' in o.name else 'brass' if o.name.startswith('W1') else 'roots'
        o.data.materials.append(M[key])
roof_sol = roof.modifiers.new('thickness', 'SOLIDIFY'); roof_sol.thickness = 1.0; roof_sol.offset = 1

# ================================================================== light and atmosphere
w_ = bpy.data.worlds.new('Deep'); sc.world = w_; w_.node_tree.nodes['Background'].inputs[0].default_value = (0.0015, 0.0011, 0.001, 1)
sky = bpy.data.lights.new('Sky through the crazed hole', 'AREA'); sky.shape = 'SQUARE'; sky.size = 3.6; sky.energy = 1100; sky.color = (0.96, 0.95, 0.98)
so = bpy.data.objects.new('Sky (area at the top of the throat)', sky); so.location = (CX, CY, THROAT_TOP - 0.2); C_LIGHT.objects.link(so)
sun = bpy.data.lights.new('Shaft (sun through the hole)', 'SUN'); sun.energy = 0.0; sun.angle = math.radians(1.5); sun.color = (0.9, 0.93, 1.0)
suo = bpy.data.objects.new('Shaft sun', sun); suo.rotation_euler = (math.radians(14), math.radians(-9), 0); C_LIGHT.objects.link(suo)
skyc = obj('Sky card (seen through the throat)', [(CX - 4, CY - 4, THROAT_TOP + 0.6), (CX + 4, CY - 4, THROAT_TOP + 0.6), (CX + 4, CY + 4, THROAT_TOP + 0.6), (CX - 4, CY + 4, THROAT_TOP + 0.6)], [(0, 1, 2, 3)], coll=C_LIGHT)
skym = simple('Sky', (1, 1, 1), emit=(0.85, 0.9, 1.0), strength=2.5); skyc.data.materials.append(skym); skyc.visible_shadow = False
hzb = obj('Room haze', [(x, y, z) for z in (Z0 - .5, Z0 + 5.5) for x, y in ((3.5, 3.5), (20.5, 3.5), (20.5, 20.5), (3.5, 20.5))], [(0, 1, 2, 3), (4, 7, 6, 5), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], smooth_shade=False, coll=C_LIGHT)
vm = bpy.data.materials.new('Haze'); nt = vm.node_tree; nt.nodes.remove(nt.nodes['Principled BSDF']); pv = nt.nodes.new('ShaderNodeVolumePrincipled')
pv.inputs['Density'].default_value = 0.004; pv.inputs['Anisotropy'].default_value = 0.6; nt.links.new(pv.outputs[0], nt.nodes['Material Output'].inputs['Volume']); hzb.data.materials.append(vm)
spot = bpy.data.lights.new('Shaft spot (sky through the hole)', 'SPOT'); spot.energy = 5200; spot.spot_size = math.radians(15); spot.spot_blend = 0.7; spot.shadow_soft_size = 0.6; spot.color = (0.97, 0.95, 0.92)
def ray_plane_z(u, v, z):
    d = Vector(rays([[u, v]])[0]); return CW + d * ((z - CW.z) / d.z)
TGT = ray_offset(rays([[1530, 900]])[0], 0.0, 30.0) if False else None
d_t = Vector(rays([[1530, 900]])[0]); tt = 0.0
while tt < 40 and (CW + d_t * tt).z > floor_z((CW + d_t * tt).x, (CW + d_t * tt).y): tt += 0.01
TGT = CW + d_t * tt; THT = Vector((CX, CY, THROAT_TOP))   # the beam enters at the throat top's centre, so the throat never shadows it
SRC = TGT + (THT - TGT) * ((Z0 + 14 - TGT.z) / (THT.z - TGT.z)); HOLEPT = TGT + (THT - TGT) * ((Z0 + 8.0 - TGT.z) / (THT.z - TGT.z))
spo = bpy.data.objects.new('Shaft spot', spot); spo.location = SRC; C_LIGHT.objects.link(spo)
aim = TGT - spo.location; spo.rotation_euler = aim.to_track_quat('-Z', 'Y').to_euler()
bm = bmesh.new(); bmesh.ops.create_cone(bm, cap_ends=True, segments=24, radius1=1.7, radius2=0.9, depth=(THT - TGT).length); shaft_me = bpy.data.meshes.new('Shaft haze'); bm.to_mesh(shaft_me); bm.free()
shaft_o = bpy.data.objects.new('Shaft haze (denser column)', shaft_me); C_LIGHT.objects.link(shaft_o)
shaft_o.location = TGT + (THT - TGT) * 0.5; shaft_o.rotation_euler = (THT - TGT).to_track_quat('Z', 'Y').to_euler()   # the column runs up the throat
sm_ = bpy.data.materials.new('Shaft haze'); nt2 = sm_.node_tree; nt2.nodes.remove(nt2.nodes['Principled BSDF']); pv2 = nt2.nodes.new('ShaderNodeVolumePrincipled')
pv2.inputs['Density'].default_value = 0.05; pv2.inputs['Anisotropy'].default_value = 0.3; nt2.links.new(pv2.outputs[0], nt2.nodes['Material Output'].inputs['Volume']); shaft_o.data.materials.append(sm_)
tc2 = nt2.nodes.new('ShaderNodeTexCoord'); sx2 = nt2.nodes.new('ShaderNodeSeparateXYZ'); nt2.links.new(tc2.outputs['Object'], sx2.inputs[0]); LEN_ = (THT - TGT).length   # radial falloff
rho = nt2.nodes.new('ShaderNodeVectorMath'); rho.operation = 'LENGTH'; cxy = nt2.nodes.new('ShaderNodeCombineXYZ'); nt2.links.new(sx2.outputs['X'], cxy.inputs['X']); nt2.links.new(sx2.outputs['Y'], cxy.inputs['Y']); nt2.links.new(cxy.outputs[0], rho.inputs[0])
rz = nt2.nodes.new('ShaderNodeMapRange'); rz.inputs['From Min'].default_value = -LEN_ / 2; rz.inputs['From Max'].default_value = LEN_ / 2; rz.inputs['To Min'].default_value = 1.7; rz.inputs['To Max'].default_value = 0.9; nt2.links.new(sx2.outputs['Z'], rz.inputs['Value'])
dv2 = nt2.nodes.new('ShaderNodeMath'); dv2.operation = 'DIVIDE'; nt2.links.new(rho.outputs['Value'], dv2.inputs[0]); nt2.links.new(rz.outputs['Result'], dv2.inputs[1])
fo2 = nt2.nodes.new('ShaderNodeMapRange'); fo2.interpolation_type = 'SMOOTHSTEP'; fo2.inputs['From Min'].default_value = 0.25; fo2.inputs['From Max'].default_value = 1.0; fo2.inputs['To Min'].default_value = 0.1; fo2.inputs['To Max'].default_value = 0.0
nt2.links.new(dv2.outputs[0], fo2.inputs['Value']); nt2.links.new(fo2.outputs['Result'], pv2.inputs['Density'])   # 0.1 on the axis, 0 at the rim
beam = bpy.data.lights.new('Shaft beam (lights only the haze column)', 'SPOT'); beam.energy = 55000; beam.spot_size = math.radians(15); beam.spot_blend = 0.7; beam.shadow_soft_size = 0.6; beam.color = (0.97, 0.95, 0.92)
bmo = bpy.data.objects.new('Shaft beam (haze only, light-linked)', beam); bmo.location = SRC; bmo.rotation_euler = spo.rotation_euler.copy(); C_LIGHT.objects.link(bmo)
beam_rx = bpy.data.collections.new('Shaft beam receivers'); beam_rx.objects.link(shaft_o); bmo.light_linking.receiver_collection = beam_rx   # the beam reads in the air as in the art without over-lighting the heap
fill = bpy.data.lights.new('Warm bounce', 'AREA'); fill.size = 6; fill.energy = 60; fill.color = (1, .55, .35)
fo = bpy.data.objects.new('Warm bounce', fill); fo.location = (15, 17, Z0 + 1.5); fo.rotation_euler = (math.radians(75), 0, math.radians(140)); C_LIGHT.objects.link(fo)

# ================================================================== render setup
sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.max_bounces = 5; sc.cycles.volume_bounces = 1; sc.cycles.caustics_reflective = sc.cycles.caustics_refractive = False
sc.cycles.volume_step_rate = 2.0 if not FINAL else 1.0; sc.cycles.use_denoising = True
try: sc.cycles.denoiser = 'OPENIMAGEDENOISE'
except Exception: pass
sc.view_settings.view_transform = 'Standard'; sc.view_settings.look = 'None'; sc.view_settings.exposure = 0.0; sc.render.image_settings.file_format = 'PNG'
def render(path, res, samples, camera_obj=cam, override=None, hide=()):
    sc.camera = camera_obj; r.resolution_x, r.resolution_y = res; r.resolution_percentage = 100; sc.cycles.samples = samples
    bpy.context.view_layer.material_override = override; hidden = []
    for o in hide: hidden.append((o, o.hide_render)); o.hide_render = True
    r.filepath = path; bpy.ops.render.render(write_still=True)
    for o, hflag in hidden: o.hide_render = hflag
    bpy.context.view_layer.material_override = None; log('rendered', os.path.basename(path), res, samples)

# ================================================================== albedo calibration (art / rendered irradiance, then one correction pass)
def srgb2lin(a): a = a.astype(np.float32) / 255.0; return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
def art_clean():
    art = cv2.imread(REF); lab = LABEL; names = {int(r['id'][1:]): r['name'] for r in RG['regions']}
    drop = [i for i, n in names.items() if any(n.startswith(p) for p in ('candle', 'amber fungus', 'brass wire', 'hanging roots', 'light shaft', 'sky through'))]
    m = np.isin(lab, drop).astype(np.uint8); m = cv2.dilate(m, np.ones((7, 7), np.uint8))
    clean = cv2.inpaint(art, m, 9, cv2.INPAINT_TELEA); return clean, m
def write_aux():
    art = cv2.imread(REF); lab_ = cv2.cvtColor(art, cv2.COLOR_BGR2Lab).astype(np.float32); L = lab_[..., 0] * 100 / 255
    a_, b_ = lab_[..., 1] - 128, lab_[..., 2] - 128; C = np.hypot(a_, b_); h = np.degrees(np.arctan2(b_, a_)) % 360
    gold = ((C > 21) & (h > 55) & (h < 98) & (L > 26)).astype(np.float32); gold = cv2.GaussianBlur(gold, (0, 0), 1.0)
    cv2.imwrite(GOLD_PATH, (gold * 255).astype(np.uint8))
    hp = L - cv2.GaussianBlur(L, (0, 0), 6); det = np.clip(0.5 + hp / 40, 0, 1); cv2.imwrite(BUMP_PATH, (det * 255).astype(np.uint8))
def calibrate():
    clean, _ = art_clean(); A = srgb2lin(clean[..., ::-1])
    lw = (RES[0] // 2, RES[1] // 2) if not QUICK else RES; spp = 24
    white = simple('Calibration white', (0.8, 0.8, 0.8), 0.8); p1 = os.path.join(CHK, 'calib_irradiance.png')
    render(p1, lw, spp, override=white, hide=[hzb, skyc, shaft_o])
    E = srgb2lin(cv2.imread(p1)[..., ::-1]) / 0.8; E = cv2.resize(E, (W, H), interpolation=cv2.INTER_LINEAR); E = cv2.GaussianBlur(E, (0, 0), 3)
    alb = np.clip(A / np.maximum(E, 0.004), 0, 0.92); save_alb(alb); reload_alb()
    p2 = os.path.join(CHK, 'calib_pass2.png'); render(p2, lw, spp, hide=[hzb, shaft_o])
    R2 = srgb2lin(cv2.imread(p2)[..., ::-1]); R2 = cv2.GaussianBlur(cv2.resize(R2, (W, H), interpolation=cv2.INTER_LINEAR), (0, 0), 3)
    ratio = np.clip(A / np.maximum(R2, 0.003), 0.25, 4.0); alb = np.clip(alb * ratio ** 0.85, 0, 0.92); save_alb(alb); reload_alb()
    return {'pass1_irradiance': os.path.relpath(p1, B), 'pass2': os.path.relpath(p2, B), 'median_ratio_pass2': [round(float(np.median(ratio[..., c])), 3) for c in range(3)]}
def save_alb(alb):  # 8-bit sRGB-encoded (Blender linearises it on load)
    a = np.clip(alb[..., ::-1], 0, 1); a = np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055); cv2.imwrite(ALB_PATH, (a * 255 + 0.5).astype(np.uint8))
def reload_alb():
    for im in bpy.data.images:
        if im.filepath and os.path.basename(bpy.path.abspath(im.filepath)) == 'albedo_proj.png': im.reload()

calib = None; write_aux()
if not os.path.exists(ALB_PATH): save_alb(np.full((H, W, 3), 0.18, np.float32))
def add_strata(mat, scale=2.2):
    """Layered clay (the art's horizontal strata) on the procedural side: distorted bands along z, darken-only."""
    nt = mat.node_tree; pm = nt.nodes['PROC']; mx = nt.nodes['PROJ_MIX']; tc = nt.nodes.new('ShaderNodeTexCoord'); wv_ = nt.nodes.new('ShaderNodeTexWave')
    wv_.wave_type = 'BANDS'; wv_.bands_direction = 'Z'; wv_.inputs['Scale'].default_value = scale; wv_.inputs['Distortion'].default_value = 6.0; wv_.inputs['Detail'].default_value = 3.0
    nt.links.new(tc.outputs['Object'], wv_.inputs['Vector']); rp = nt.nodes.new('ShaderNodeValToRGB'); rp.color_ramp.elements[0].color = (0.62, 0.6, 0.6, 1); rp.color_ramp.elements[1].color = (1, 1, 1, 1)
    nt.links.new(wv_.outputs['Fac'], rp.inputs['Fac']); sm = nt.nodes.new('ShaderNodeMix'); sm.data_type = 'RGBA'; sm.blend_type = 'MULTIPLY'; sm.inputs[0].default_value = 1.0
    src = mx.inputs[6].links[0].from_socket; nt.links.new(src, sm.inputs[6]); nt.links.new(rp.outputs['Color'], sm.inputs[7]); nt.links.new(sm.outputs[2], mx.inputs[6]); mat['strata_mean'] = 0.81
def lib_mean(fname):
    if not LIB.get(fname): return np.array([0.5, 0.5, 0.5])
    t = cv2.imread(LIB[fname])[..., ::-1].astype(np.float32) / 255; t = np.where(t <= 0.04045, t / 12.92, ((t + 0.055) / 1.055) ** 2.4); return t.reshape(-1, 3).mean(0)
def auto_proc_colours(M):
    """Unseen faces and every non-plate view use the procedural branch, so its colour is the median de-lit albedo of that material's seen faces."""
    A = cv2.imread(ALB_PATH)[..., ::-1].astype(np.float32) / 255; A = np.where(A <= 0.04045, A / 12.92, ((A + 0.055) / 1.055) ** 2.4); ah, aw = A.shape[:2]; out = {}
    for key, mat in M.items():
        node = mat.node_tree.nodes.get('PROC') if mat.node_tree else None
        if node is None: continue
        samp = []
        for o in RECEIVERS:
            if not o.data.materials or o.data.materials[0] != mat or 'seen' not in o.data.color_attributes: continue
            sv = np.zeros(len(o.data.vertices) * 4, np.float32); o.data.color_attributes['seen'].data.foreach_get('color', sv); sv = sv[0::4]
            P = np.array([o.matrix_world @ v.co for v in o.data.vertices]); uv, dep = CAMLIB.project(CM, P); ok = (sv > 0.6) & (dep > 0)
            ui = np.clip((uv[ok, 0] * aw / W).astype(int), 0, aw - 1); vi = np.clip((uv[ok, 1] * ah / H).astype(int), 0, ah - 1); samp.append(A[vi, ui])
        if not samp or sum(len(x) for x in samp) < 50: continue
        T = np.median(np.vstack(samp), 0); rgb = T / (0.15 + 0.85 * lib_mean(mat.get('lib_tex', ''))) / float(mat.get('strata_mean', 1.0)); rgb = np.clip(rgb * min(1.0, 0.9 / max(rgb.max(), 1e-6)), 0.02, 0.9)
        node.inputs[6].default_value = (*[float(c) for c in rgb], 1); out[key] = {'median_albedo': [round(float(c), 3) for c in T], 'proc_rgb': [round(float(c), 3) for c in rgb]}
    return out
def floor_gold_mask():
    """Gold where the floor shows between mended plates (the kintsugi seams), rasterised top-down from the built plates, so it holds from every view."""
    x0, y0, x1, y1, res = 3.5, 3.5, 20.5, 20.5, 0.01; U = np.zeros((int((y1 - y0) / res), int((x1 - x0) / res)), np.uint8)
    for k, o in stone_objs.items():
        if 'floor plate' not in o.name: continue
        n = len(o.data.vertices) // 2; P = np.array([(o.matrix_world @ v.co)[:2] for v in o.data.vertices[:n]])
        cv2.fillPoly(U, [np.round(np.c_[(P[:, 0] - x0) / res, (y1 - P[:, 1]) / res]).astype(np.int32)], 255)
    Cm = cv2.morphologyEx(U, cv2.MORPH_CLOSE, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (9, 9)))
    G = cv2.GaussianBlur(((Cm > 0) & (U == 0)).astype(np.float32), (0, 0), 0.8); cv2.imwrite(PGOLD_PATH, (np.clip(G * 1.4, 0, 1) * 255).astype(np.uint8))
    return {'bounds': [x0, y0, x1, y1], 'res_m': res, 'gold_cm2': int((G > 0.5).sum())}
def add_plan_gold(mat, b):
    nt = mat.node_tree; pm = nt.nodes['PROC']; mx = nt.nodes['PROJ_MIX']; wv = nt.nodes['VIEW_W']; bs = next(n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED')
    tc = nt.nodes.new('ShaderNodeTexCoord'); mp = nt.nodes.new('ShaderNodeMapping'); Wx, Wy = b[2] - b[0], b[3] - b[1]
    mp.inputs['Scale'].default_value = (1 / Wx, 1 / Wy, 1); mp.inputs['Location'].default_value = (-b[0] / Wx, -b[1] / Wy, 0); nt.links.new(tc.outputs['Object'], mp.inputs['Vector'])
    gi = nt.nodes.new('ShaderNodeTexImage'); gi.image = img(PGOLD_PATH); gi.extension = 'CLIP'; nt.links.new(mp.outputs[0], gi.inputs[0])
    gm = nt.nodes.new('ShaderNodeMix'); gm.data_type = 'RGBA'; nt.links.new(gi.outputs['Color'], gm.inputs[0]); nt.links.new(pm.outputs[2], gm.inputs[6]); gm.inputs[7].default_value = (0.62, 0.42, 0.14, 1)
    nt.links.new(gm.outputs[2], mx.inputs[6])   # procedural side only: the matched view keeps the art's own gold
    one = nt.nodes.new('ShaderNodeMath'); one.operation = 'SUBTRACT'; one.inputs[0].default_value = 1.0; nt.links.new(wv.outputs[0], one.inputs[1])
    mul = nt.nodes.new('ShaderNodeMath'); mul.operation = 'MULTIPLY'; nt.links.new(gi.outputs['Color'], mul.inputs[0]); nt.links.new(one.outputs[0], mul.inputs[1])
    lk = next((l for l in nt.links if l.to_socket == bs.inputs['Metallic']), None); mxm = nt.nodes.new('ShaderNodeMath'); mxm.operation = 'MAXIMUM'; nt.links.new(mul.outputs[0], mxm.inputs[0])
    if lk:
        src = lk.from_socket; nt.links.remove(lk); nt.links.new(src, mxm.inputs[1])
        for n in nt.nodes:
            if n.type == 'MAP_RANGE' and n.name != 'VIEW_FADE' and n.inputs['Value'].is_linked and n.inputs['Value'].links[0].from_socket == src: nt.links.remove(n.inputs['Value'].links[0]); nt.links.new(mxm.outputs[0], n.inputs['Value'])
    nt.links.new(mxm.outputs[0], bs.inputs['Metallic'])
plan_gold = floor_gold_mask(); log('plan gold under the plate field', plan_gold)
M = build_materials(); add_plan_gold(M['floor'], plan_gold['bounds']); [add_strata(M[k_]) for k_ in ('clay', 'roof', 'tunnel')]; assign(M)
if CALIBRATE: calib = calibrate()
proc_colours = auto_proc_colours(M); log('procedural colours from the seen albedo', proc_colours)
log('calibration', calib)

# ================================================================== process step 6 checks: silhouettes, floating, intersections, gaps
def index_pass(res):
    m, nt, bs, out = node_mat('ID override'); nt.nodes.remove(bs); oi = nt.nodes.new('ShaderNodeObjectInfo'); em = nt.nodes.new('ShaderNodeEmission')
    md = nt.nodes.new('ShaderNodeMath'); md.operation = 'MODULO'; md.inputs[1].default_value = 256; nt.links.new(oi.outputs['Object Index'], md.inputs[0])
    dv = nt.nodes.new('ShaderNodeMath'); dv.operation = 'DIVIDE'; dv.inputs[1].default_value = 256; nt.links.new(oi.outputs['Object Index'], dv.inputs[0])
    fl = nt.nodes.new('ShaderNodeMath'); fl.operation = 'FLOOR'; nt.links.new(dv.outputs[0], fl.inputs[0])
    cc = nt.nodes.new('ShaderNodeCombineColor')
    for src, ch in ((md, 0), (fl, 1)):
        sc_ = nt.nodes.new('ShaderNodeMath'); sc_.operation = 'DIVIDE'; sc_.inputs[1].default_value = 255; nt.links.new(src.outputs[0], sc_.inputs[0]); nt.links.new(sc_.outputs[0], cc.inputs[ch])
    nt.links.new(cc.outputs[0], em.inputs['Color']); nt.links.new(em.outputs[0], out.inputs[0])
    vt, fw, dn, mb = sc.view_settings.view_transform, sc.cycles.filter_width, sc.cycles.use_denoising, sc.cycles.max_bounces
    di = r.dither_intensity; sc.view_settings.view_transform = 'Raw'; sc.cycles.filter_width = 0.01; sc.cycles.use_denoising = False; sc.cycles.max_bounces = 0; r.dither_intensity = 0
    p = os.path.join(CHK, 'index_pass.png'); render(p, res, 1, override=m, hide=[hzb, skyc, shaft_o])
    sc.view_settings.view_transform = vt; sc.cycles.filter_width = fw; sc.cycles.use_denoising = dn; sc.cycles.max_bounces = mb; r.dither_intensity = di
    im = cv2.imread(p); return im[..., 2].astype(np.int32) + 256 * im[..., 1].astype(np.int32)
def checks():
    res = (1376, 768); idx = index_pass(res); ref = cv2.resize(STONE_IDS.astype(np.float32), res, interpolation=cv2.INTER_NEAREST).astype(np.int32)
    ious = {}
    for s in ST['stones']:
        sid = int(s['id'][1:]); a = ref == sid; b = idx == sid
        if a.sum() < 15 or s['id'] not in stone_objs: continue
        ious[s['id']] = round(float((a & b).sum() / max((a | b).sum(), 1)), 3)
    v = np.array(list(ious.values())); occluded = [k for k, x in ious.items() if x < 0.5]
    # floating: bottom of every floor stone against the ground beneath it
    BVH_G = bvh_of([floor, walls, outcrop]); floating = []
    for k, o in stone_objs.items():
        if 'clay' in o.name: continue
        zs = [(o.matrix_world @ vv.co) for vv in o.data.vertices]; low = sorted(zs, key=lambda p: p.z)[:3]
        gaps = []
        for p in low:
            loc, *_ = BVH_G.ray_cast(p + Vector((0, 0, 1.0)), Vector((0, 0, -1)), 4.0); gaps.append((p.z - loc.z) if loc else 9)   # from 1 m up: an edge tucked under the bench step reads as embedded
        if min(gaps) > 0.03: floating.append([k, round(min(gaps), 3)])
    # intersections between neighbouring floor stones
    trees = {k: bvh_of([o]) for k, o in stone_objs.items() if 'clay' not in o.name}; keys = list(trees); boxes = {}
    for k in keys:
        pts_ = np.array([stone_objs[k].matrix_world @ vv.co for vv in stone_objs[k].data.vertices]); boxes[k] = (pts_.min(0), pts_.max(0))
    inter = 0
    for i, a in enumerate(keys):
        for b in keys[i + 1:]:
            if np.all(boxes[a][1] >= boxes[b][0]) and np.all(boxes[b][1] >= boxes[a][0]) and trees[a].overlap(trees[b]): inter += 1
    # gaps: rays from inside the room that leave without hitting anything except through the sky hole or R01
    BVH_E = bvh_of(SHELL); leaks = 0; total = 0; fp = Path(fb)
    for x in np.arange(5, 20, 1.5):
        for y in np.arange(5, 20, 1.5):
            if not fp.contains_point((x, y)): continue
            o_ = Vector((x, y, floor_z(x, y) + 1.2))
            for k in range(48):
                th = math.acos(1 - 2 * (k + .5) / 48); ph = math.pi * (1 + 5 ** .5) * k; d = Vector((math.sin(th) * math.cos(ph), math.sin(th) * math.sin(ph), math.cos(th)))
                loc, *_ = BVH_E.ray_cast(o_, d, 80.0); total += 1
                if loc is None:
                    through_hole = d.z > 0.05 and any(hp.contains_point(((o_ + d * ((Z0 + zz - o_.z) / d.z)).x, (o_ + d * ((Z0 + zz - o_.z) / d.z)).y)) for zz in (6.0, 7.0, 8.0, 9.0))
                    through_exit = d.x > 0.3 and abs(d.z) < 0.6
                    leaks += not (through_hole or through_exit)
    return {'camera': cam_check, 'silhouette_iou': {'stones': len(ious), 'median': round(float(np.median(v)), 3), 'p10': round(float(np.percentile(v, 10)), 3),
            'below_0.5': len(occluded), 'below_0.5_ids': occluded[:40]}, 'floating_stones': floating, 'intersecting_stone_pairs': inter,
            'enclosure': {'rays': total, 'leaks': leaks}, 'relief': relief_log}

# ================================================================== method 14 probes (route and headroom) on the built scene
def probes():
    WALK = bvh_of([floor, walls, roof, tunnel, outcrop] + [o for o in stone_objs.values() if 'clay' not in o.name]); out = {'route': [], 'cells': {'probed': 0, 'floor': 0, 'headroom_ok': 0}}
    def ray(o_, d_):
        loc, *_ = WALK.ray_cast(o_, d_, 60.0); return (loc is not None, loc)
    route = [(12, 12), (16, 12), (20, 12), (31.5, 12)]; pr = []
    for (a0, b0), (a1, b1) in zip(route, route[1:]):
        for t in np.linspace(0, 1, 100, endpoint=False): pr.append((a0 + (a1 - a0) * t, b0 + (b1 - b0) * t))
    prev = None; fails = 0; mx = 0
    for x, y in pr:
        oz = (prev if prev is not None else -58.8) + 1.0; hit, loc = ray(Vector((x, y, oz)), Vector((0, 0, -1)))
        up = ray(Vector((x, y, loc.z + .02)), Vector((0, 0, 1))) if hit else (False, None)
        head = (up[1].z - loc.z) if up[0] else 99; st = abs(loc.z - prev) if (hit and prev is not None) else 0; mx = max(mx, st)
        ok = bool(hit) and st <= 0.6 and head >= 1.6; fails += not ok
        if hit: prev = loc.z
    out['route_summary'] = {'samples': len(pr), 'passed': len(pr) - fails, 'max_step': round(mx, 2)}
    fp = Path(fb)
    for x in np.arange(2, 22, .5):
        for y in np.arange(2, 22, .5):
            if not fp.contains_point((x, y)) or np.min(np.hypot(*(fb - (x, y)).T)) < 0.8: continue
            out['cells']['probed'] += 1; hit, loc = ray(Vector((x, y, floor_z(x, y) + 1.0)), Vector((0, 0, -1)))
            if hit:
                out['cells']['floor'] += 1; up = ray(Vector((x, y, loc.z + .02)), Vector((0, 0, 1)))
                out['cells']['headroom_ok'] += (not up[0]) or (up[1].z - loc.z >= 1.6)
    del out['route']; return out

# ================================================================== steps 7 and 9 records: source IDs on objects, source-to-face map, assets, material list
MODS = json.load(open(os.path.join(F, 'Modules', 'Modules.json'))); stone_mod = {sid: m['id'] for m in MODS['modules'] for sid in m['receives']['stones']}
s2f = []
for s in ST['stones']:
    ob = stone_objs.get(s['id'])
    if ob is None: s2f.append({'source_id': s['id'], 'kind': s['kind'], 'object': None, 'why': 'no plan surface behind enough of its outline'}); continue
    ob['source_id'] = s['id']; ob['module_face'] = stone_mod.get(s['id'], ''); ob['inferred'] = 'depth (from side strip and cast shadow); unseen back and underside'
    ob['relief'] = json.dumps(relief_log.get(s['id'], {})); ob['plan_surface'] = s['plan']['surface']
    s2f.append({'source_id': s['id'], 'kind': s['kind'], 'object': ob.name, 'module_face': ob['module_face'], 'plan_surface': s['plan']['surface'], 'plan_xyz': s['plan']['xyz'],
                'relief': relief_log.get(s['id'], {}), 'observed': 'outline (native px), colour, cracks', 'inferred': ['depth', 'back and underside']})
for o, mid in ((walls, 'W-* wall runs'), (floor, 'F-* floor patches'), (roof, 'R-* roof sectors'), (tunnel, 'O-R01 + R01 tunnel'), (outcrop, 'L-OUTCROP'), (rim_lip, 'O-SKY throat')):
    o['module_face'] = mid; o['inferred'] = 'unseen returns: plan geometry with procedural material'
for o in PROPS:
    o['inferred'] = 'placed at the plan mark; shape modelled' if not o.name.startswith('doll husk') else 'traced outline inflated onto the heap; thickness inferred'
json.dump({'plate': 1, 'mapping': s2f, 'objects_without_source': [o.name for o in SHELL + PROPS if 'source_id' not in o.keys()][:40]},
          open(os.path.join(B, 'Build', 'Source_to_Face.json'), 'w'), indent=1)
import hashlib
deps = []
for im in bpy.data.images:
    if im.filepath:
        pth = bpy.path.abspath(im.filepath)
        if os.path.exists(pth): deps.append({'image': im.name, 'file': os.path.relpath(pth, REPO), 'bytes': os.path.getsize(pth), 'colorspace': im.colorspace_settings.name})
json.dump({'blender_python': bpy.app.version_string, 'images': deps, 'data': ['paper/shapes.json', 'Foundation/Stones/stones.json', 'Foundation/Stones/stone_ids.png', 'Foundation/Regions/regions.json',
           'Foundation/Regions/regions.npz', 'Foundation/Modules/Modules.json', 'Build/Source/data/matched_camera.json']}, open(os.path.join(B, 'Build', 'Asset_Dependencies.json'), 'w'), indent=1)
MATLIST = [
 {'id': 'M01', 'material': 'Mended porcelain', 'source': 'projected de-lit albedo (art / irradiance, 2 passes) where seen; clay_earthenware_cracked.png x cream elsewhere', 'receives': 'floor plates, heap and loose shards, pebbles (F-*)', 'use': 'the mended plates and shards', 'scale': 'library 0.8 per u, box projected', 'roughness': '0.32; 0.3 on gold', 'relief': 'detail bump from the art 0.35, gold seams metallic from the art gold mask'},
 {'id': 'M02', 'material': 'Red clay strata', 'source': 'projected albedo; plaster_rock_cliff.png x red clay elsewhere', 'receives': 'wall runs W-*, clay relief caps, outcrop, W1 posts', 'use': 'walls, pillars, ledges', 'scale': '0.35 per u, box projected', 'roughness': '0.85', 'relief': 'detail bump 0.25, gold veins metallic'},
 {'id': 'M03', 'material': 'Grit floor and gold seams', 'source': 'projected albedo; ash_soot_charcoal.png elsewhere', 'receives': 'F-* floor surface between pieces, heap mound', 'use': 'grit, the gold lacquer in the seams', 'scale': '2 per u', 'roughness': '0.92; 0.3 on gold', 'relief': 'detail bump 0.25'},
 {'id': 'M05', 'material': 'Crumbling roof', 'source': 'projected albedo; plaster_rock_cliff.png x dark clay elsewhere', 'receives': 'R-DOME-*, R-RIM, R-ALC', 'use': 'the dome and its pockets', 'scale': '0.35 per u', 'roughness': '0.9', 'relief': 'detail bump 0.25'},
 {'id': 'M06', 'material': 'Amber fungus', 'source': 'procedural, emissive 0.7 (the art\'s cap colour), caps traced and sized from the art', 'receives': 'F1, F2 caps', 'use': 'warm glow at the wall foot', 'scale': '-', 'roughness': '0.3', 'relief': '-'},
 {'id': 'M07', 'material': 'Beeswax', 'source': 'beeswax_dripped.png x honey cream', 'receives': 'C1-C3 stubs', 'use': 'candles', 'scale': '4 per u', 'roughness': '0.45', 'relief': '-'},
 {'id': 'M08', 'material': 'Hanging roots', 'source': 'bark_twig_dried.png x pale root; emission 0.35 stands in for the sky backlighting thin roots', 'receives': 'R1 traced strands', 'use': 'roots through the sky', 'scale': '3 per u', 'roughness': '0.85', 'relief': '-'},
 {'id': 'M09', 'material': 'Burlap husk', 'source': 'projected albedo (the art knit); burlap_coarse_tan.png elsewhere', 'receives': 'H1 husks', 'use': 'the two lifeless doll husks', 'scale': '6 per u', 'roughness': '0.95', 'relief': 'detail bump 0.6'},
 {'id': 'M10', 'material': 'Crazed sky throat', 'source': 'procedural layers and crazing', 'receives': 'O-SKY throat', 'use': 'the shaft up to daylight', 'scale': 'bands 1.1 per u, crazing 7 per u', 'roughness': '0.9', 'relief': 'band bump 0.5'},
 {'id': 'M11', 'material': 'Tunnel clay', 'source': 'projected albedo; plaster_rock_cliff.png x dark clay', 'receives': 'O-R01 portal and the R01 tunnel', 'use': 'the exit', 'scale': '0.5 per u', 'roughness': '0.9', 'relief': '-'},
 {'id': 'M12', 'material': 'Brass', 'source': 'procedural metal', 'receives': 'W1 pegs and wires', 'use': 'the wire frame', 'scale': '-', 'roughness': '0.35', 'relief': '-'},
 {'id': 'FX', 'material': 'Flames, sky, haze', 'source': 'emission and principled volume', 'receives': 'candle flames, sky card, room haze 0.004, shaft column 0.05, anisotropy 0.3 (spot 5200 W down the throat, plus a 55 kW beam light-linked to the column only)', 'use': 'light and atmosphere', 'scale': '-', 'roughness': '-', 'relief': '-'}]
json.dump({'plate': 1, 'materials': MATLIST, 'lights': [{'name': l.name, 'type': l.type, 'energy_w': l.energy, 'colour': list(l.color)} for l in bpy.data.lights]},
          open(os.path.join(B, 'Build', 'Material_List.json'), 'w'), indent=1)

# ================================================================== step 10: trace one rendered pixel to its hit mesh, face, world position and source
def pixel_trace(u, v):
    d = Vector(rays([[u, v]])[0]); objs = [o for o in RECEIVERS + [rim_lip] + PROPS if o.type == 'MESH']; V_, P_, own = [], [], []
    for o in objs:
        mw = o.matrix_world; off = len(V_); V_ += [mw @ vv.co for vv in o.data.vertices]
        for p_ in o.data.polygons: P_.append([off + i for i in p_.vertices]); own.append((o, p_.index))
    loc, nor, k, _ = BVHTree.FromPolygons(V_, P_).ray_cast(CW, d, 200.0)
    if loc is None: return {'pixel': [u, v], 'hit': None}
    ob, fi = own[k]
    me = ob.data; poly = me.polygons[fi] if ob.type == 'MESH' and fi < len(me.polygons) else None; uvp = None
    if poly is not None and 'proj' in me.uv_layers:
        uvp = np.mean([me.uv_layers['proj'].data[li].uv[:] for li in poly.loop_indices], axis=0).round(5).tolist()
    mat = ob.material_slots[poly.material_index].material.name if poly is not None and ob.material_slots else None
    return {'pixel': [u, v], 'object': ob.name, 'face_index': fi, 'world_xyz': [round(c, 4) for c in loc], 'normal': [round(c, 3) for c in nor], 'distance_u': round((loc - CW).length, 3),
            'material': mat, 'proj_uv_face_mean': uvp, 'source_id': ob.get('source_id'), 'module_face': ob.get('module_face'), 'plan_surface': ob.get('plan_surface'),
            'stone_raster_id_at_pixel': int(STONE_IDS[int(v), int(u)]), 'region_at_pixel': int(LABEL[int(v), int(u)])}
proof_px = (1180, 1320)                                  # centre of the big foreground plate S0104/S0120 area
pix = pixel_trace(*proof_px); json.dump(pix, open(os.path.join(CHK, 'Rendered_Pixel_Proof.json'), 'w'), indent=1); log('rendered pixel proof', pix.get('object'), pix.get('source_id'))

hzb.hide_viewport = False
blend = os.path.join(B, 'Build', 'Plate01_Shard_Fall.blend')
bpy.ops.wm.save_as_mainfile(filepath=blend); bpy.ops.file.make_paths_relative(); bpy.ops.wm.save_mainfile()
report = {'camera_check': cam_check, 'calibration': calib, 'stones_built': len(stone_objs), 'props': len(PROPS)}
report.update(checks()); report['probes'] = probes()
json.dump(report, open(os.path.join(CHK, 'Blender_checks.json'), 'w'), indent=1)
log('checks', json.dumps({k: report[k] for k in ('silhouette_iou', 'intersecting_stone_pairs', 'enclosure', 'probes')}), 'floating', len(report['floating_stones']))

tag = 'final' if FINAL else ('quick' if QUICK else 'preview')
spp = 128 if FINAL else (24 if QUICK else 64)
render(os.path.join(B, 'Views', f'Blender_Plate_Camera_{tag}.png'), RES, spp)
REVIEW = '--review' in sys.argv or FINAL
if REVIEW:  # step 11 review set (elevated cutaway, opposing walking views, four sides, sections, oblique returns, north-up route map)
    RV = os.path.join(B, 'Views', 'Review'); os.makedirs(RV, exist_ok=True); rres = (640, 360) if QUICK else (1280, 720); rspp = 10 if QUICK else 40
    def cam2(name, loc, at, fov=60, ortho=None, clip=0.05):
        c = camera(name, loc, at, fov)
        if ortho: c.data.type = 'ORTHO'; c.data.ortho_scale = ortho
        c.data.clip_start = clip; return c
    hide_top = [roof, rim_lip, skyc, hzb, shaft_o] + [o for o in stone_objs.values() if '(roof)' in o.name or '(sky hole)' in o.name] + [o for o in PROPS if o.name.startswith('R1 hanging roots')]
    shots = [('Cutaway_Elevated', cam2('Review: elevated cutaway', (25.0, -1.0, Z0 + 17.0), (12.0, 12.5, Z0 + 0.5), 52), hide_top),
             ('Walk_N01_to_R01', cam2('Review: walking height, N01 to R01', (14.6, 12.2, floor_z(14.6, 12.2) + 1.0), (20.5, 12.0, Z0 + 1.3), 70), []),
             ('Walk_R01_to_N01', cam2('Review: walking height, R01 back to N01', (19.3, 11.8, Z0 + 1.35), (8.0, 12.6, Z0 + 1.0), 70), []),
             ('Side_North_looking_S', cam2('Review: north side', (12.0, 34.0, Z0 + 3.5), (12.0, 0.0, Z0 + 3.5), ortho=22, clip=14.4), [skyc]),
             ('Side_East_looking_W', cam2('Review: east side', (34.0, 12.0, Z0 + 3.5), (0.0, 12.0, Z0 + 3.5), ortho=22, clip=14.4), [skyc]),
             ('Side_South_looking_N', cam2('Review: south side', (12.0, -10.0, Z0 + 3.5), (12.0, 24.0, Z0 + 3.5), ortho=22, clip=14.4), [skyc]),
             ('Side_West_looking_E', cam2('Review: west side', (-10.0, 12.0, Z0 + 3.5), (24.0, 12.0, Z0 + 3.5), ortho=22, clip=14.4), [skyc]),
             ('Section_AA_y12_looking_N', cam2('Review: section A-A at y 12', (12.0, -20.0, Z0 + 4.0), (12.0, 40.0, Z0 + 4.0), ortho=24, clip=32.0), [skyc]),
             ('Section_BB_x12_looking_E', cam2('Review: section B-B at x 12', (-20.0, 12.0, Z0 + 4.0), (40.0, 12.0, Z0 + 4.0), ortho=24, clip=32.0), [skyc]),
             ('Oblique_Unseen_Returns', side, [])]
    insp = bpy.data.lights.new('Inspection sun (review only)', 'SUN'); insp.energy = 2.2; insp.angle = math.radians(20); inso = bpy.data.objects.new('Inspection sun (review only)', insp)
    C_LIGHT.objects.link(inso); inso.rotation_euler = (math.radians(38), math.radians(-22), math.radians(30)); wbg = w_.node_tree.nodes['Background']
    def inspection(on):
        inso.hide_render = not on; wbg.inputs[0].default_value = (0.35, 0.33, 0.31, 1) if on else (0.0015, 0.0011, 0.001, 1); wbg.inputs[1].default_value = 1.0
    for name, cobj, hide in shots:
        inspection(name.startswith(('Cutaway', 'Side', 'Section'))); render(os.path.join(RV, f'{name}.png'), rres, rspp, camera_obj=cobj, hide=hide)
    inspection(True)
    mapc = cam2('Review: north-up route map', (14.0, 12.0, Z0 + 30.0), (14.0, 12.001, Z0), ortho=24); fill_sun = bpy.data.lights.new('Map fill', 'SUN'); fill_sun.energy = 1.6
    fso = bpy.data.objects.new('Map fill', fill_sun); C_LIGHT.objects.link(fso); fso.rotation_euler = (math.radians(25), math.radians(10), 0)
    render(os.path.join(RV, 'North_Up_Map_base.png'), (900, 900) if QUICK else (1600, 1600), rspp, camera_obj=mapc, hide=hide_top)
    fso.hide_render = True; inspection(False)
    json.dump({'map_camera': {'centre_xy': [14.0, 12.0], 'ortho_scale_u': 24, 'north': 'up'}, 'shots': [n for n, _, _ in shots] + ['North_Up_Map_base']}, open(os.path.join(RV, 'review_cameras.json'), 'w'), indent=1)
if not FINAL:
    render(os.path.join(B, 'Views', 'Blender_Reverse.png'), (960, 540) if not QUICK else (480, 270), 32 if not QUICK else 12, camera_obj=rev)
    render(os.path.join(B, 'Views', 'Blender_Southwest_Low.png'), (960, 540) if not QUICK else (480, 270), 32 if not QUICK else 12, camera_obj=side)
    roof.hide_render = True; hzb.hide_render = True; shaft_o.hide_render = True
    render(os.path.join(B, 'Views', 'Blender_Top_North_Up.png'), (900, 900) if not QUICK else (450, 450), 24 if not QUICK else 8, camera_obj=top)
    roof.hide_render = False; hzb.hide_render = False; shaft_o.hide_render = False
sc.camera = cam; r.resolution_x, r.resolution_y = W, H; bpy.ops.wm.save_mainfile(); log('saved', blend)
