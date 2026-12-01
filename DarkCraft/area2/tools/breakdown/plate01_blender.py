#!/usr/bin/env python3
"""Plate 01 Shard Fall in Blender, built only from the breakdown (paper/shapes.json + breakdown/plate01 data).

Plan coordinates are Blender world coordinates: x east, y north, z up, 1 u = 1 m (the doll is 1.2). The plan rules
geometry (natural outline, floor -60, dome to 8 at the sky, 4 x 4 sky core, exit R01 at x 20, y 10-14); materials follow
the method-10 recipes and the Dark Craft texture library; the camera is the plate-1 camera.

  python3 plate01_blender.py [--quick]   ->  breakdown/plate01/Build/Plate01_Shard_Fall.blend, Views/Blender_*.png,
                                             Build/Checks/Blender_checks.json
"""
import json, math, os, sys, random
import numpy as np
import bpy, bmesh
from mathutils import Vector, noise
from matplotlib.path import Path
from scipy.spatial import Delaunay

QUICK = '--quick' in sys.argv
HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); REPO = os.path.dirname(os.path.dirname(AREA))
B = os.path.join(AREA, 'breakdown', 'plate01'); SH = json.load(open(os.path.join(AREA, 'paper', 'shapes.json')))['Shard Fall']
Z0 = SH['floor']; feat = {f['id']: f for f in SH['features']}; marks = {m['id']: m for m in SH['marks']}
HX0, HY0, HX1, HY1 = feat['SF-HOLE']['core']; CX, CY = (HX0 + HX1) / 2, (HY0 + HY1) / 2
ALC = feat['SF-ALC']; random.seed(7); rng = np.random.default_rng(7)
LIB = {n: next((os.path.join(REPO, p, n) for p in ('part1', 'part2', 'part3', 'part4') if os.path.exists(os.path.join(REPO, p, n))), None)
       for n in ('plaster_rock_cliff.png', 'clay_earthenware_cracked.png', 'gold_leaf_flaking.png', 'beeswax_dripped.png',
                 'bark_twig_dried.png', 'burlap_coarse_tan.png', 'soil_loam_dry.png', 'ash_soot_charcoal.png')}

bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene


def nz(x, y, z=0.0, s=1.0): return noise.noise(Vector((x * s, y * s, z * s)))
def smooth(a, b, t): t = min(max((t - a) / (b - a), 0), 1); return t * t * (3 - 2 * t)


def obj(name, verts, faces, mat=None, smooth_shade=True):
    me = bpy.data.meshes.new(name); me.from_pydata([tuple(v) for v in verts], [], [tuple(f) for f in faces]); me.validate(); me.update()
    if smooth_shade: me.shade_smooth()
    o = bpy.data.objects.new(name, me); sc.collection.objects.link(o)
    if mat: o.data.materials.append(mat)
    return o


# ------------------------------------------------------------------ materials (method 10 recipes)
def node_mat(name):
    m = bpy.data.materials.new(name); nt = m.node_tree; nt.nodes.clear()
    out = nt.nodes.new('ShaderNodeOutputMaterial'); bs = nt.nodes.new('ShaderNodeBsdfPrincipled'); nt.links.new(bs.outputs[0], out.inputs[0])
    tc = nt.nodes.new('ShaderNodeTexCoord'); return m, nt, bs, tc, out


def img_node(nt, tc, fname, scale):
    mp = nt.nodes.new('ShaderNodeMapping'); mp.inputs['Scale'].default_value = (scale, scale, scale); nt.links.new(tc.outputs['Object'], mp.inputs['Vector'])
    im = nt.nodes.new('ShaderNodeTexImage'); im.projection = 'BOX'; im.projection_blend = 0.35
    if LIB.get(fname): im.image = bpy.data.images.load(LIB[fname], check_existing=True)
    nt.links.new(mp.outputs[0], im.inputs['Vector']); return im


def mix(nt, a, b, fac=1.0, blend='MULTIPLY'):
    m = nt.nodes.new('ShaderNodeMix'); m.data_type = 'RGBA'; m.blend_type = blend; m.inputs[0].default_value = fac
    for i, v in ((6, a), (7, b)):
        if isinstance(v, tuple): m.inputs[i].default_value = (*v, 1)
        else: nt.links.new(v, m.inputs[i])
    return m.outputs[2]


def bump(nt, bs, height, strength):
    bp = nt.nodes.new('ShaderNodeBump'); bp.inputs['Strength'].default_value = strength; nt.links.new(height, bp.inputs['Height']); nt.links.new(bp.outputs['Normal'], bs.inputs['Normal'])


def clay_mat(name, tint, dark=1.0):  # M02 red clay strata with gold mending veins (M04)
    m, nt, bs, tc, _ = node_mat(name); im = img_node(nt, tc, 'plaster_rock_cliff.png', 0.35)
    wv = nt.nodes.new('ShaderNodeTexWave'); wv.wave_type = 'BANDS'; wv.bands_direction = 'Z'; wv.inputs['Scale'].default_value = 2.2
    wv.inputs['Distortion'].default_value = 6; wv.inputs['Detail'].default_value = 3; nt.links.new(tc.outputs['Object'], wv.inputs['Vector'])
    ramp = nt.nodes.new('ShaderNodeValToRGB'); ramp.color_ramp.elements[0].color = (*[c * 0.55 * dark for c in tint], 1); ramp.color_ramp.elements[1].color = (*[c * dark for c in tint], 1)
    nt.links.new(wv.outputs['Fac'], ramp.inputs['Fac']); col = mix(nt, ramp.outputs['Color'], im.outputs['Color'], 0.85)
    vn = nt.nodes.new('ShaderNodeTexNoise'); vn.inputs['Scale'].default_value = 0.55; vn.inputs['Detail'].default_value = 8; vn.inputs['Distortion'].default_value = 0.4
    nt.links.new(tc.outputs['Object'], vn.inputs['Vector']); gr = nt.nodes.new('ShaderNodeValToRGB'); gr.color_ramp.interpolation = 'CONSTANT'
    gr.color_ramp.elements[0].position = 0.0; gr.color_ramp.elements[1].position = 0.505; gr.color_ramp.elements[0].color = (0, 0, 0, 1); gr.color_ramp.elements[1].color = (1, 1, 1, 1)
    e = gr.color_ramp.elements.new(0.509); e.color = (0, 0, 0, 1); nt.links.new(vn.outputs['Fac'], gr.inputs['Fac'])
    col = mix(nt, col, (0.85, 0.62, 0.22), 1.0, 'MIX'); mixnode = col.node; nt.links.new(gr.outputs['Color'], mixnode.inputs[0])
    nt.links.new(col, bs.inputs['Base Color']); nt.links.new(gr.outputs['Color'], bs.inputs['Metallic']); bs.inputs['Roughness'].default_value = 0.85
    bump(nt, bs, im.outputs['Color'], 0.35); return m


def plate_mat(name, scale, grime=0.35):  # M01 mended plates: cream cells, gold seams on the cell edges
    m, nt, bs, tc, _ = node_mat(name); vo = nt.nodes.new('ShaderNodeTexVoronoi'); vo.feature = 'DISTANCE_TO_EDGE'; vo.inputs['Scale'].default_value = scale
    vo.inputs['Randomness'].default_value = 0.85; nt.links.new(tc.outputs['Object'], vo.inputs['Vector'])
    seam = nt.nodes.new('ShaderNodeMath'); seam.operation = 'LESS_THAN'; seam.inputs[1].default_value = 0.013; nt.links.new(vo.outputs['Distance'], seam.inputs[0])
    im = img_node(nt, tc, 'clay_earthenware_cracked.png', 0.6); cream = mix(nt, (0.46, 0.42, 0.36), im.outputs['Color'], grime)
    col = mix(nt, cream, (0.86, 0.63, 0.22), 1.0, 'MIX'); nt.links.new(seam.outputs[0], col.node.inputs[0]); nt.links.new(col, bs.inputs['Base Color'])
    nt.links.new(seam.outputs[0], bs.inputs['Metallic']); rr = nt.nodes.new('ShaderNodeMapRange'); rr.inputs['To Min'].default_value = 0.35; rr.inputs['To Max'].default_value = 0.25
    nt.links.new(seam.outputs[0], rr.inputs['Value']); nt.links.new(rr.outputs[0], bs.inputs['Roughness'])
    inv = nt.nodes.new('ShaderNodeMath'); inv.operation = 'MINIMUM'; inv.inputs[1].default_value = 0.05; nt.links.new(vo.outputs['Distance'], inv.inputs[0]); bump(nt, bs, inv.outputs[0], 0.6)
    return m


def simple(name, rgb, rough=0.6, metal=0.0, emit=None, strength=0.0, tex=None, tscale=1.0):
    m, nt, bs, tc, _ = node_mat(name); bs.inputs['Base Color'].default_value = (*rgb, 1); bs.inputs['Roughness'].default_value = rough; bs.inputs['Metallic'].default_value = metal
    if tex: im = img_node(nt, tc, tex, tscale); nt.links.new(mix(nt, rgb, im.outputs['Color'], 0.8), bs.inputs['Base Color'])
    if emit: bs.inputs['Emission Color'].default_value = (*emit, 1); bs.inputs['Emission Strength'].default_value = strength
    return m


M = {'clay': clay_mat('M02 Red clay strata', (0.62, 0.27, 0.17)), 'roof': clay_mat('M05 Dark crumbling roof', (0.42, 0.22, 0.15), 0.7),
     'floor': plate_mat('M01 Mended plate floor', 1.15, 0.6), 'heap': plate_mat('M03 Shard heap', 3.0, 0.5), 'grit': simple('Grit', (0.16, 0.14, 0.13), 0.95, tex='ash_soot_charcoal.png', tscale=5),
     'wax': simple('M07 Candle wax', (0.86, 0.72, 0.48), 0.5, tex='beeswax_dripped.png', tscale=4), 'flame': simple('Flame', (1, .6, .25), emit=(1, .55, .2), strength=40),
     'fungus': simple('M06 Amber fungus', (0.9, 0.5, 0.12), 0.35, emit=(1.0, 0.55, 0.12), strength=4),
     'brass': simple('Brass', (0.72, 0.52, 0.26), 0.38, 1.0), 'roots': simple('M08 Hanging roots', (0.62, 0.56, 0.52), 0.8, tex='bark_twig_dried.png', tscale=3),
     'husk': simple('Burlap husk', (0.40, 0.37, 0.33), 0.95, tex='burlap_coarse_tan.png', tscale=6), 'tunnel': clay_mat('Tunnel clay', (0.45, 0.2, 0.13), 0.6)}

# ------------------------------------------------------------------ walls (method 11 SF-WALL-*), floor, roof
poly = np.array(SH['outline']); seg = np.r_[0, np.cumsum(np.hypot(*np.diff(np.r_[poly, poly[:1]], axis=0).T))]
N = int(seg[-1] / 0.22); ts = np.linspace(0, seg[-1], N, endpoint=False)
bx = np.interp(ts, seg, np.r_[poly[:, 0], poly[0, 0]]); by = np.interp(ts, seg, np.r_[poly[:, 1], poly[0, 1]]); base = np.c_[bx, by]
tan = np.roll(base, -1, 0) - np.roll(base, 1, 0); tan /= np.linalg.norm(tan, axis=1)[:, None]
area_sign = np.sign(np.sum(base[:, 0] * np.roll(base[:, 1], -1) - np.roll(base[:, 0], -1) * base[:, 1]))
nrm = np.c_[tan[:, 1], -tan[:, 0]] * area_sign                                       # outward
def roof_h(x, y):
    rb = max(abs(x - CX), abs(y - CY)) - (HX1 - HX0) / 2
    h = 6.0 + 2.0 * (1 - smooth(0.6, 6.0, rb)) + 0.9 * nz(x, y, 3.0, 0.45) + 0.35 * nz(x, y, 5.0, 1.3)
    if ALC['x'][0] - 0.6 < x < ALC['x'][1] + 0.6 and y < 4.6: h = min(h, ALC['roof'] + 0.6 * smooth(2.0, 4.6, y) * 2)
    return h
in_exit = lambda p: p[0] > 19.7 and 10.15 < p[1] < 13.85
H_EXIT = 3.4; RINGS = 26
rings = []
for k in range(RINGS + 1):
    t = k / RINGS; ring = []
    for i, (p, n) in enumerate(zip(base, nrm)):
        top = roof_h(*p); h = t * top; s = ts[i]
        off = 0.32 * math.exp(-h / 0.35) - 0.75 * t ** 2 + 0.22 * math.sin(h * 5.5 + 2 * nz(s * .3, 0, 0)) * (0.4 + 0.6 * abs(nz(s * .25, h * .6, 1)))
        off += 0.85 * nz(s * 0.3, h * 0.7, 7.0) + 0.3 * nz(s * 1.1, h * 1.6, 11.0) + 0.45 * smooth(0.2, 0.5, (h * 1.25 + 0.4 * nz(s * .2, 0, 3)) % 1.0)
        if in_exit(p): off = 0.0 if h < H_EXIT + 0.2 else off * 0.5
        q = p + n * off; ring.append((q[0], q[1], Z0 + h))
    rings.append(ring)
V, Fc = [], []
for ring in rings: V += ring
for k in range(RINGS):
    for i in range(N):
        a, b, c, d = k * N + i, k * N + (i + 1) % N, (k + 1) * N + (i + 1) % N, (k + 1) * N + i
        mid = base[i]; hmid = (k + .5) / RINGS * roof_h(*mid)
        if in_exit(mid) and in_exit(base[(i + 1) % N]) and hmid < H_EXIT - 0.35 * abs(nz(mid[1] * 1.5, 0, 5)) - 0.5 * smooth(11.2, 10.15, mid[1]) - 0.5 * smooth(12.8, 13.85, mid[1]): continue      # the R01 opening, ragged arch
        Fc.append((a, d, c, b))
walls = obj('SF-WALLS (natural strata)', V, Fc, M['clay'])

def tri_fill(boundary, step, keep=lambda x, y: True):
    pth = Path(boundary); lo, hi = boundary.min(0), boundary.max(0)
    gx, gy = np.meshgrid(np.arange(lo[0], hi[0], step), np.arange(lo[1], hi[1], step)); g = np.c_[gx.ravel(), gy.ravel()] + rng.uniform(-step * .2, step * .2, (gx.size, 2))
    g = g[pth.contains_points(g, radius=-step * 0.6)]; pts = np.r_[boundary, g]; tri = Delaunay(pts)
    cen = pts[tri.simplices].mean(1); ok = pth.contains_points(cen) & np.array([keep(*c) for c in cen]); return pts, tri.simplices[ok]

def floor_z(x, y):
    z = Z0 + 0.04 * nz(x, y, 0, 1.3)
    b = feat['SF-BENCH']; (ax_, ay), (bx_, by_) = b['from'], b['to']; d = b['depth']
    inb = (x >= ax_ and y >= ay - d) or (x >= bx_ - d and y >= by_)
    if inb: z += b['height'] * (0.85 + 0.15 * nz(x, y, 2, 1.7))
    (lx0, ly0), (lx1, ly1) = feat['SF-LIP']['at']
    if lx0 <= x <= lx1 and ly0 <= y <= ly1: z += feat['SF-LIP']['height'] * smooth(lx0, lx0 + 0.6, x)
    r = math.hypot(x - CX, y - CY); R = feat['SF-HEAP']['terraces'][0][0]
    if r < R: z += 1.2 * (1 - (r / R) ** 2) ** 0.9 * (0.92 + 0.08 * nz(x, y, 4, 2.5))
    return z
fb = np.array([[v[0], v[1]] for v in rings[0]]); pts, tris = tri_fill(fb, 0.2)
floor = obj('SF-FLOOR (mended plates, heap, bench, lip)', [(x, y, floor_z(x, y)) for x, y in pts], tris, M['floor'])

def hole_poly(rim=feat['SF-HOLE']['rim']):
    out = []
    for a in np.linspace(0, 2 * math.pi, 64, endpoint=False):
        c, s = math.cos(a), math.sin(a); r = (HX1 - HX0) / 2 / max(abs(c), abs(s)); r += rim * (0.5 + 0.5 * nz(c * 2, s * 2, 9))
        out.append((CX + c * r, CY + s * r))
    return Path(out)
hp = hole_poly(); tb = np.array([[v[0], v[1]] for v in rings[-1]])
pts, tris = tri_fill(tb, 0.3, keep=lambda x, y: not hp.contains_point((x, y)))
roofv = [(x, y, Z0 + roof_h(x, y)) for x, y in pts]
for i, (x, y) in enumerate(tb): roofv[i] = rings[-1][i]
roof = obj('SF-ROOF (dome, ragged sky)', roofv, tris, M['roof'])
sol = roof.modifiers.new('thickness', 'SOLIDIFY'); sol.thickness = 1.0; sol.offset = 1

# exit tunnel R01 (x 20-32, y 10-14, floor -60 to -61, roof 3.5)
tv, tf = [], []
for i, x in enumerate(np.arange(20, 32.01, 0.5)):
    zf = Z0 - (x - 20) / 12
    for y, z in ((10, zf), (14, zf), (14, zf + 3.5), (10, zf + 3.5)):
        tv.append((x, y + 0.12 * nz(x, y, z, .8) * (y == 10 and -1 or 1), z))
for i in range(len(tv) // 4 - 1):
    a = i * 4; b = a + 4
    tf += [(a, a + 1, b + 1, b), (a + 1, a + 2, b + 2, b + 1), (a + 2, a + 3, b + 3, b + 2), (a + 3, a, b, b + 3)]
L4 = len(tv) - 4; tf.append((L4, L4 + 1, L4 + 2, L4 + 3))
obj('R01 tunnel stub', tv, tf, M['tunnel'], smooth_shade=False)

# outcrop boulder (SF-OUT): clay mass against the south wall
bpy.ops.mesh.primitive_ico_sphere_add(subdivisions=5, radius=1, location=(10.0, 6.3, Z0 + 1.0)); bo = bpy.context.active_object; bo.name = 'SF-OUT outcrop'
bo.scale = (1.7, 1.2, 1.9); bo.data.materials.append(M['clay'])
for v in bo.data.vertices:
    p = v.co; v.co = p * (1 + 0.22 * noise.noise(p * 1.6) + 0.08 * math.sin(p.z * 9))
bo.data.shade_smooth()

# ------------------------------------------------------------------ props (marks), from the plan
def near_wall(pt):
    i = int(np.argmin(np.hypot(*(base - np.array(pt)).T))); return base[i], nrm[i]
# shard scatter on the heap (M03)
sv, sf = [], []
for k in range(420 if not QUICK else 120):
    r = 2.1 * math.sqrt(random.random()); a = random.random() * 2 * math.pi; x, y = CX + r * math.cos(a), CY + r * math.sin(a); z = floor_z(x, y) + 0.02
    rad = random.uniform(0.05, 0.36) if k % 3 else random.uniform(0.02, 0.06); n = random.randint(5, 7); rot = random.random() * 6.3; tilt = (random.uniform(-.6, .6), random.uniform(-.6, .6))
    o = len(sv); ring = []
    for j in range(n):
        aa = rot + j * 2 * math.pi / n + random.uniform(-.3, .3); rr = rad * random.uniform(.6, 1.0); dx, dy = rr * math.cos(aa), rr * math.sin(aa)
        ring.append((x + dx, y + dy, z + tilt[0] * dx + tilt[1] * dy))
    sv += ring + [(p[0], p[1], p[2] + 0.025) for p in ring]
    sf += [tuple(range(o, o + n)), tuple(range(o + 2 * n - 1, o + n - 1, -1))] + [(o + j, o + (j + 1) % n, o + n + (j + 1) % n, o + n + j) for j in range(n)]
ho = obj('SF-HEAP shards', sv, sf, M['heap'], smooth_shade=False); ho.data.materials.append(M['grit'])
for pi, pg in enumerate(ho.data.polygons): pg.material_index = 1 if (pi // 8) % 3 == 0 else 0
# doll husks (H1): lifeless burlap props slumped on the heap
for (hx, hy, yaw) in ((11.3, 12.7, 0.6), (12.9, 11.3, -0.9)):
    parts = [((0, 0, .18), (.34, .22, .16)), ((.42, 0, .22), (.16, .16, .15)), ((-.1, .25, .12), (.28, .07, .07)), ((-.1, -.25, .12), (.28, .07, .07)),
             ((-.45, .1, .1), (.3, .08, .08)), ((-.45, -.12, .1), (.3, .08, .08))]
    for (dx, dy, dz), s in parts:
        c, si = math.cos(yaw), math.sin(yaw); x = hx + dx * c - dy * si; y = hy + dx * si + dy * c
        bpy.ops.mesh.primitive_uv_sphere_add(segments=16, ring_count=10, location=(x, y, floor_z(hx, hy) + dz)); o = bpy.context.active_object
        o.scale = s; o.rotation_euler = (0, 0, yaw); o.data.materials.append(M['husk']); o.name = 'H1 husk part'; o.data.shade_smooth()
# candles (C1-C3) with point lights
for cid in ('C1', 'C2', 'C3'):
    x, y = marks[cid]['at']; z = floor_z(x, y)
    for j in range(4):
        dx, dy = random.uniform(-.12, .12), random.uniform(-.12, .12); hgt = random.uniform(.12, .3); r = random.uniform(.03, .05)
        bpy.ops.mesh.primitive_cylinder_add(vertices=14, radius=r, depth=hgt, location=(x + dx, y + dy, z + hgt / 2)); c = bpy.context.active_object; c.data.materials.append(M['wax']); c.name = f'{cid} candle'
        bpy.ops.mesh.primitive_uv_sphere_add(segments=8, ring_count=6, radius=.016, location=(x + dx, y + dy, z + hgt + .03)); f = bpy.context.active_object; f.scale = (1, 1, 2.6); f.data.materials.append(M['flame']); f.name = f'{cid} flame'
    li = bpy.data.lights.new(f'{cid} light', 'POINT'); li.energy = 45; li.color = (1.0, 0.56, 0.26); li.shadow_soft_size = 0.05
    lo = bpy.data.objects.new(f'{cid} light', li); lo.location = (x, y, z + .45); sc.collection.objects.link(lo)
# amber fungus (F1, F2) on the wall face
for fid in ('F1', 'F2'):
    p, n = near_wall(marks[fid]['at'])
    for j in range(6):
        h = .25 + j * .11; q = p - n * (0.18 + .04 * j % 3); bpy.ops.mesh.primitive_cylinder_add(vertices=20, radius=random.uniform(.09, .2), depth=.035, location=(q[0] + random.uniform(-.2, .2) * n[1], q[1] - random.uniform(-.2, .2) * n[0], Z0 + h))
        o = bpy.context.active_object; o.scale = (1, .6, 1); o.rotation_euler = (0, 0, math.atan2(n[1], n[0])); o.data.materials.append(M['fungus']); o.name = f'{fid} fungus'
    li = bpy.data.lights.new(f'{fid} glow', 'POINT'); li.energy = 30; li.color = (1, .55, .15); lo = bpy.data.objects.new(f'{fid} glow', li); q = p - n * .6; lo.location = (q[0], q[1], Z0 + .5); sc.collection.objects.link(lo)
# brass wire frame (W1) on the north wall
p, n = near_wall(marks['W1']['at']); t = np.array([-n[1], n[0]]); pegs = []
for side in (-1.4, 1.4):
    c = p - n * .15 + t * side; bpy.ops.mesh.primitive_cube_add(size=1, location=(c[0], c[1], Z0 + 2.3)); o = bpy.context.active_object; o.scale = (.12, .12, .5); o.rotation_euler = (0, 0, math.atan2(t[1], t[0])); o.data.materials.append(M['clay'])
    pegs.append([(c[0] - n[0] * .1, c[1] - n[1] * .1, Z0 + 1.9 + k * .12) for k in range(7)])
for k in range(7):
    for a_, b_ in ((pegs[0][k], pegs[1][6 - k]), (pegs[0][k], pegs[1][k])):
        va, vb = Vector(a_), Vector(b_); d = vb - va; bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=.006, depth=d.length, location=(va + vb) / 2)
        o = bpy.context.active_object; o.rotation_mode = 'QUATERNION'; o.rotation_quaternion = d.to_track_quat('Z', 'Y'); o.data.materials.append(M['brass']); o.name = 'W1 wire'
# hanging roots (R1) from the sky rim
for k in range(16):
    a = random.random() * 2 * math.pi; r = 2.4 + random.uniform(0, .5); x0, y0 = CX + r * math.cos(a), CY + r * math.sin(a); z0 = Z0 + roof_h(x0, y0)
    cu = bpy.data.curves.new('root', 'CURVE'); cu.dimensions = '3D'; cu.bevel_depth = random.uniform(.012, .035); sp = cu.splines.new('BEZIER'); L = random.uniform(1.2, 3.0); n_ = 5
    sp.bezier_points.add(n_ - 1)
    for j, bp in enumerate(sp.bezier_points):
        z = z0 - L * j / (n_ - 1); bp.co = (x0 + random.uniform(-.25, .25) * j / 2, y0 + random.uniform(-.25, .25) * j / 2, z); bp.handle_left_type = bp.handle_right_type = 'AUTO'
    o = bpy.data.objects.new('R1 root', cu); o.data.materials.append(M['roots']); sc.collection.objects.link(o)

# ------------------------------------------------------------------ light: sky through the hole, haze in the shaft, dark world
w = bpy.data.worlds.new('Deep'); sc.world = w; w.node_tree.nodes['Background'].inputs[0].default_value = (0.002, 0.0015, 0.0015, 1)
sky = bpy.data.lights.new('Sky through the crazed hole', 'SPOT'); sky.spot_size = math.radians(38); sky.spot_blend = 0.35; sky.energy = 9000; sky.shadow_soft_size = 1.2; sky.color = (0.86, 0.9, 1.0)
so = bpy.data.objects.new('Sky light', sky); so.location = (CX, CY, Z0 + 12.0); sc.collection.objects.link(so)
sf_ = bpy.data.lights.new('Sky fill', 'AREA'); sf_.size = 4; sf_.energy = 350; sf_.color = (0.8, 0.86, 1.0); sfo = bpy.data.objects.new('Sky fill', sf_); sfo.location = (CX, CY, Z0 + 9.2); sc.collection.objects.link(sfo)
bpy.ops.mesh.primitive_cube_add(size=1, location=(CX, CY, Z0 + 4.2)); hz = bpy.context.active_object; hz.name = 'Shaft haze'; hz.scale = (4.2, 4.2, 8.4)
vm = bpy.data.materials.new('Haze'); nt = vm.node_tree; nt.nodes.remove(nt.nodes['Principled BSDF'])
pv = nt.nodes.new('ShaderNodeVolumePrincipled'); pv.inputs['Density'].default_value = 0.05; pv.inputs['Anisotropy'].default_value = 0.55
nt.links.new(pv.outputs[0], nt.nodes['Material Output'].inputs['Volume']); hz.data.materials.append(vm)
fill = bpy.data.lights.new('Warm bounce', 'AREA'); fill.size = 6; fill.energy = 90; fill.color = (1, .55, .35)
fo = bpy.data.objects.new('Warm bounce', fill); fo.location = (9, 17, Z0 + 2.5); fo.rotation_euler = (math.radians(70), 0, math.radians(-110)); sc.collection.objects.link(fo)

# ------------------------------------------------------------------ camera (plate 1) and render
def camera(name, loc, at, fov=64, sens='VERTICAL'):
    cd = bpy.data.cameras.new(name); cd.sensor_fit = sens; cd.angle = math.radians(fov); cd.clip_start = .05; cd.clip_end = 200
    co = bpy.data.objects.new(name, cd); co.location = loc; co.rotation_euler = (Vector(at) - Vector(loc)).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(co); return co
cam = camera('Plate 1 camera', (5.5, 16, -58.8), (19, 11, -59.4))
cut = camera('Cutaway camera', (-4, -6, -44), (12.5, 12.5, -59.5), 50)
hero = camera('Hero camera (elevated, art-like)', (6.2, 15.6, -56.2), (16.5, 11.2, -59.7), 60)
top = camera('Top camera (north up)', (12.5, 12, -40), (12.5, 12.001, -60), 60); top.data.type = 'ORTHO'; top.data.ortho_scale = 24
try:
    sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'AgX - Medium High Contrast'
except Exception: pass
sc.view_settings.exposure = -0.2
sc.camera = cam; r = sc.render; r.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = 24 if QUICK else 96
sc.cycles.use_denoising = True; sc.cycles.max_bounces = 5; sc.cycles.volume_bounces = 1; sc.cycles.caustics_reflective = sc.cycles.caustics_refractive = False
r.resolution_x, r.resolution_y = (688, 384) if QUICK else (1376, 768); r.image_settings.file_format = 'PNG'
os.makedirs(os.path.join(B, 'Build'), exist_ok=True); os.makedirs(os.path.join(B, 'Views'), exist_ok=True)
blend = os.path.join(B, 'Build', 'Plate01_Shard_Fall.blend')
bpy.ops.wm.save_as_mainfile(filepath=blend); bpy.ops.file.make_paths_relative(); bpy.ops.wm.save_mainfile()

# ------------------------------------------------------------------ method 14 in Blender: route and headroom probes
dg = bpy.context.evaluated_depsgraph_get(); res = {'route': [], 'cells': {'probed': 0, 'floor': 0, 'headroom_ok': 0}}
route = [(12, 12), (16, 12), (20, 12), (31.5, 12)]; pts_r = []
for (a0, b0), (a1, b1) in zip(route, route[1:]):
    for t in np.linspace(0, 1, 100, endpoint=False): pts_r.append((a0 + (a1 - a0) * t, b0 + (b1 - b0) * t))
prev = None; fails = 0; mx = 0
for x, y in pts_r:
    oz = (prev if prev is not None else -58.8) + 1.0
    hit, loc, *_ = sc.ray_cast(dg, Vector((x, y, oz)), Vector((0, 0, -1)))
    up = sc.ray_cast(dg, Vector((x, y, loc.z + .02)), Vector((0, 0, 1))) if hit else (False,)
    head = (up[1].z - loc.z) if up[0] else 99; st = abs(loc.z - prev) if (hit and prev is not None) else 0; mx = max(mx, st)
    ok = bool(hit) and st <= 0.6 and head >= 1.6; fails += not ok; res['route'].append({'x': round(x, 2), 'y': round(y, 2), 'floor': round(loc.z, 3) if hit else None, 'headroom': round(head, 2), 'ok': ok})
    if hit: prev = loc.z
res['route_summary'] = {'samples': len(pts_r), 'passed': len(pts_r) - fails, 'max_step': round(mx, 2)}
fp = Path(fb)
for x in np.arange(2, 22, .5):
    for y in np.arange(2, 22, .5):
        if not fp.contains_point((x, y)) or np.min(np.hypot(*(fb - (x, y)).T)) < 0.8: continue   # >= 0.8 u from the wall foot (walls lean in above)
        res['cells']['probed'] += 1; hit, loc, *_ = sc.ray_cast(dg, Vector((x, y, floor_z(x, y) + 1.0)), Vector((0, 0, -1)))
        if hit:
            res['cells']['floor'] += 1; up = sc.ray_cast(dg, Vector((x, y, loc.z + .02)), Vector((0, 0, 1)))
            res['cells']['headroom_ok'] += (not up[0]) or (up[1].z - loc.z >= 1.6)
json.dump(res, open(os.path.join(B, 'Build', 'Checks', 'Blender_checks.json'), 'w'), indent=1)
print(json.dumps({'blend': blend, 'route': res['route_summary'], 'cells': res['cells'], 'verts': {o.name: len(o.data.vertices) for o in (walls, floor, roof)}}))

# renders
sun = bpy.data.lights.new('Plan sun', 'SUN'); sun.energy = 2.5; sun.angle = 0.3; suo = bpy.data.objects.new('Plan sun', sun); sc.collection.objects.link(suo); suo.hide_render = True
for cobj, name, hide_roof in ((cam, 'Blender_Plate_Camera', False), (hero, 'Blender_Hero_View', False), (top, 'Blender_Top_North_Up', True)):
    sc.camera = cobj; roof.visible_camera = not hide_roof; hz.hide_render = hide_roof; suo.hide_render = not hide_roof
    if hide_roof: r.resolution_x, r.resolution_y = (480, 480) if QUICK else (1000, 1000); sc.cycles.samples = 16 if QUICK else 40
    r.filepath = os.path.join(B, 'Views', name + ('_quick' if QUICK else '') + '.png'); bpy.ops.render.render(write_still=True); print('rendered', r.filepath)
roof.visible_camera = True; hz.hide_render = False; suo.hide_render = True; sc.camera = cam; bpy.ops.wm.save_mainfile()
