#!/usr/bin/env python3
"""Plate 01 kit: where can a player see out of the room? A leak test on the exported kit GLBs.

From walkable points inside the room, rays go out level at three heights (1, 2.5 and 4.5 m) and up at four angles. A level ray
that hits nothing has found a gap in the walls (usually a seam where two pieces' walls do not meet). An upward ray that hits
nothing is fine if it leaves through the sky hole; otherwise it has found a gap in the roof or between the roof and the wall tops.
By piece (road step 6 on, for the walls put back at true proportions): each ray that leaves the room is given to the wall piece whose
rim sample (below) is nearest to where it crosses the room's outline in plan, an upward ray that leaves through the roof inside the
outline to P01-ROOF; and the roof seal is given per wall piece, each wall cell to the piece whose top it is.

    python3 plate01_kit_leaks.py  ->  Map_Pieces/kit/leaks.json, Map_Pieces/kit/renders/{leaks_over_map, roof_seal_map}.png
"""
import json, math, os, sys, glob
import numpy as np, cv2
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); sys.path.insert(0, HERE)
import plate01_map_pieces as MP
KIT = os.path.join(AREA, 'breakdown', 'plate01', 'Map_Pieces', 'kit')

bpy.ops.wm.read_factory_settings(use_empty=True)
SETS = {'all': ([], []), 'roof': ([], []), 'walls': ([], [])}; OWNER = []   # OWNER: (first polygon index in 'walls', piece)
for p in sorted(glob.glob(os.path.join(KIT, 'P01-*.glb'))):
    if 'DRESSING' in p: continue
    pid = os.path.splitext(os.path.basename(p))[0]; before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=p)
    for o in [o for o in bpy.data.objects if o not in before and o.type == 'MESH']:
        M = np.array(o.matrix_world); n = len(o.data.vertices); V = np.zeros(n * 3, np.float32); o.data.vertices.foreach_get('co', V)
        V = V.reshape(-1, 3) @ M[:3, :3].T + M[:3, 3]; polys = [list(pg.vertices) for pg in o.data.polygons]
        for key in ('all', 'roof' if pid == 'P01-ROOF' else 'walls'):
            VV, PP = SETS[key]; off = sum(len(v) for v in VV)
            if key == 'walls': OWNER.append((len(PP), pid))
            VV.append(V); PP += [[off + i for i in pg] for pg in polys]
ALL, ROOF, WALLS = (BVHTree.FromPolygons([tuple(v) for v in np.vstack(SETS[k][0])], SETS[k][1]) for k in ('all', 'roof', 'walls'))
owner = lambda idx: next(pid for start, pid in reversed(OWNER) if idx >= start)
kit = json.load(open(os.path.join(KIT, 'kit.json')))
H = kit.get('sky_hole') or {'x': 11.88, 'y': 11.42, 'r': 1.96, 'top': 11.0}

poly = (np.array(MP.O) * 100).astype(np.float32)   # the room outline, centimetres
inside = lambda x, y: cv2.pointPolygonTest(poly, (float(x * 100), float(y * 100)), False) >= 0
def ground(x, y):
    hit = ALL.ray_cast(Vector((x, y, 5.5)), Vector((0, 0, -1)), 20.0)   # from under the wall tops: a point inside a wall has ground at its top
    return hit[0].z if hit[0] is not None else None
origins = []
for x in np.arange(3.0, 21.01, 1.5):
    for y in np.arange(3.0, 22.01, 1.5):
        g = ground(x, y)
        if g is not None and g < 0.7 and inside(x, y): origins.append((x, y, g))
level, up, level_exit, up_exit = [], [], [], []   # *_exit: where each ray crosses the room outline (plan x, y and its height)
for (x, y, g) in origins:
    for h in (1.0, 2.5, 4.5):
        o = Vector((x, y, g + h))
        for a in range(0, 360, 2):
            d = Vector((math.cos(math.radians(a)), math.sin(math.radians(a)), 0.0))
            if ALL.ray_cast(o, d, 80.0)[0] is None:
                t = 0.0   # where the ray leaves the room outline: the gap
                while t < 40 and inside(o.x + d.x * t, o.y + d.y * t): t += 0.05
                level.append((round(o.x + d.x * t, 2), round(o.y + d.y * t, 2), round(o.z, 2))); level_exit.append((o.x + d.x * t, o.y + d.y * t, o.z))
    o = Vector((x, y, g + 1.6))
    for el in (25, 45, 65, 85):
        for a in range(0, 360, 5):
            d = Vector((math.cos(math.radians(el)) * math.cos(math.radians(a)), math.cos(math.radians(el)) * math.sin(math.radians(a)), math.sin(math.radians(el))))
            if ALL.ray_cast(o, d, 80.0)[0] is not None: continue
            t_h = (H['top'] - o.z) / d.z; hx, hy = o.x + d.x * t_h, o.y + d.y * t_h
            if math.hypot(hx - H['x'], hy - H['y']) < H['r'] + 0.6: continue   # out through the sky hole: as it should be
            t6 = (6.0 - o.z) / d.z; x6, y6 = o.x + d.x * t6, o.y + d.y * t6
            up.append((round(x6, 2), round(y6, 2), 'over a wall top' if not inside(x6, y6) else 'through the roof'))
            t = 0.0
            while t < 80 and inside(o.x + d.x * t, o.y + d.y * t): t += 0.05
            up_exit.append((o.x + d.x * t, o.y + d.y * t, o.z + d.z * t, up[-1][2]))

def clusters(pts, cell=1.0):
    bins = {}
    for p in pts: bins.setdefault((int(p[0] // cell), int(p[1] // cell)), []).append(p)
    out = [{'at_m': [round(float(np.mean([q[0] for q in v])), 1), round(float(np.mean([q[1] for q in v])), 1)], 'rays': len(v),
            **({'heights_m': sorted({q[2] for q in v})} if isinstance(v[0][2], float) else {'kind': sorted({q[2] for q in v})})} for v in bins.values()]
    return sorted(out, key=lambda c: -c['rays'])
# the rim: every 0.25 m along the room outline, the top of the wall there (and whose piece it is) against the roof's underside
O_ = np.array(MP.O, float); C_ = np.vstack([O_, O_[:1]]); seg = np.hypot(*np.diff(C_, axis=0).T); cum = np.r_[0, np.cumsum(seg)]; rim = []
for s_ in np.arange(0.125, cum[-1], 0.25):   # evenly along the outline's length (the outline is many short segments)
        k = int(np.searchsorted(cum, s_, side='right') - 1); k = min(k, len(seg) - 1); a, b = C_[k], C_[k + 1]
        if seg[k] < 1e-9: continue
        t_ = (b - a) / seg[k]; nrm = np.array([-t_[1], t_[0]]); q = a + t_ * (s_ - cum[k])
        if not inside(*(q + nrm * 0.3)): nrm = -nrm   # the normal that points into the room
        tops = []
        for off in np.arange(-0.6, 0.81, 0.2):
            x, y = q + nrm * off; hit = WALLS.ray_cast(Vector((x, y, 25.0)), Vector((0, 0, -1)), 40.0)
            if hit[0] is not None: tops.append((hit[0].z, owner(hit[2])))
        if not tops: continue
        top, pid = max(tops); unders = []
        for off in (0.0, 0.5):
            x, y = q + nrm * off; u_ = ROOF.ray_cast(Vector((x, y, 0.5)), Vector((0, 0, 1)), 40.0)
            if u_[0] is not None: unders.append(u_[0].z)
        rim.append((round(float(q[0]), 2), round(float(q[1]), 2), round(float(top), 2), pid, round(min(unders), 2) if unders else None))
per = {}
for x, y, top, pid, under in rim:
    d_ = per.setdefault(pid, {'n': 0, 'tops': [], 'gap': 0, 'open': 0})
    d_['n'] += 1; d_['tops'].append(top)
    if under is None: d_['open'] += 1
    elif under - top > 0.15: d_['gap'] += 1
RIMXY = np.array([(x, y) for x, y, *_ in rim]); RIMP = [p_ for _, _, _, p_, _ in rim]
rim_piece = lambda x, y: RIMP[int(np.argmin(np.hypot(RIMXY[:, 0] - x, RIMXY[:, 1] - y)))]   # the wall piece whose rim sample is nearest
rim_summary = {pid: {'rim_m': d_['n'] * 0.25, 'wall_top_m_p10_p50_p90': [round(float(np.percentile(d_['tops'], q_)), 2) for q_ in (10, 50, 90)],
                     'gap_under_roof_m': d_['gap'] * 0.25, 'no_roof_above_m': d_['open'] * 0.25} for pid, d_ in sorted(per.items())}
res = {'what': 'rays from walkable points inside the room that hit nothing: level rays find gaps in the walls, upward rays gaps in the roof (the sky hole excluded)',
       'origins': len(origins), 'level_rays': len(origins) * 3 * 180, 'upward_rays': len(origins) * 4 * 72,
       'wall_gaps': clusters(level), 'roof_gaps': clusters(up), 'sky_hole': H,
       'rim': {'what': 'along the room outline every 0.25 m: the wall top (its piece) against the roof underside at the wall line or 0.5 m inside, whichever is lower; '
                       'a gap is where the roof starts more than 0.15 m above the wall top', 'by_piece': rim_summary,
               'samples': [{'x': x, 'y': y, 'wall_top': t, 'piece': p_, 'roof_under': u} for x, y, t, p_, u in rim]}}
# the roof seal: over a 0.25 m grid, the wall tops (everything but the roof, seen from above) against the roof's underside (seen from below)
c4 = 0.25; n4 = int(24 / c4); TOP = np.full((n4, n4), np.nan); UND = np.full((n4, n4), np.nan); OWN = np.full((n4, n4), '', object)   # OWN: whose top
for j in range(n4):
    for i in range(n4):
        x, y = (i + 0.5) * c4, (j + 0.5) * c4; h_ = WALLS.ray_cast(Vector((x, y, 30.0)), Vector((0, 0, -1)), 60.0); u_ = ROOF.ray_cast(Vector((x, y, -1.0)), Vector((0, 0, 1)), 60.0)
        if h_[0] is not None: TOP[j, i] = h_[0].z; OWN[j, i] = owner(h_[2])
        if u_[0] is not None: UND[j, i] = u_[0].z
FLO = (TOP < 1.6) & ~np.isnan(TOP); INNER = (TOP > 3.0) & (cv2.dilate(FLO.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0); FULL = INNER & (TOP > 5.5)
G4 = UND - TOP; meets = (G4 <= 0.25) & ~np.isnan(G4)
JJ, II = np.mgrid[0:n4, 0:n4]; XX, YY = (II + 0.5) * c4, (JJ + 0.5) * c4; mm = INNER & ~np.isnan(UND)
(sa, sb, s0), *_ = np.linalg.lstsq(np.c_[XX[mm] - H['x'], YY[mm] - H['y'], np.ones(mm.sum())], UND[mm], rcond=None)
res['roof_seal'] = {'what': 'at the inner face of every wall (grid 0.25 m): does the roof come down to the wall top? gap = roof underside minus wall top',
    'inner_wall_cells': int(INNER.sum()), 'meets_within_0_25m': round(float(meets[INNER].mean()), 3), 'meets_full_height_walls': round(float(meets[FULL].mean()), 3),
    'no_roof_over_the_wall': round(float(np.isnan(UND[INNER]).mean()), 3), 'gap_m_p10_p50_p90': [round(float(v), 2) for v in np.nanpercentile(G4[INNER], [10, 50, 90])],
    'wall_top_m_p10_p50_p90': [round(float(v), 2) for v in np.nanpercentile(TOP[INNER], [10, 50, 90])],
    'roof_underside_over_the_floor_m_p5_p50': [round(float(v), 2) for v in np.nanpercentile(UND[FLO], [5, 50])],
    'floor_without_roof_m2': round(float(np.isnan(UND[FLO]).sum() * c4 * c4), 1), 'sky_hole_m2': round(math.pi * H['r'] ** 2, 1),
    'underside_tilt_at_the_walls_deg': round(math.degrees(math.atan(math.hypot(sa, sb))), 1), 'underside_slope_m_per_m_east_north': [round(float(sa), 3), round(float(sb), 3)]}
res['roof_seal']['by_piece'] = {pid: {'inner_wall_cells': int((INNER & (OWN == pid)).sum()),
    'no_roof_over_the_wall': round(float(np.isnan(UND[INNER & (OWN == pid)]).mean()), 3), 'meets_within_0_25m': round(float(meets[INNER & (OWN == pid)].mean()), 3),
    'gap_m_p10_p50_p90': [round(float(v), 2) for v in np.nanpercentile(G4[INNER & (OWN == pid)], [10, 50, 90])] if (INNER & (OWN == pid) & ~np.isnan(UND)).any() else None,
    'wall_top_m_p10_p50_p90': [round(float(v), 2) for v in np.nanpercentile(TOP[INNER & (OWN == pid)], [10, 50, 90])]} for pid in sorted(set(OWN[INNER]))}
by_piece = {}
for x, y, z in level_exit: by_piece.setdefault(rim_piece(x, y), {'level_rays_out': 0, 'upward_rays_out': 0})['level_rays_out'] += 1
for x, y, z, kind_ in up_exit: by_piece.setdefault('P01-ROOF' if kind_ == 'through the roof' else rim_piece(x, y), {'level_rays_out': 0, 'upward_rays_out': 0})['upward_rays_out'] += 1
res['rays_out_by_piece'] = {'what': 'each ray that hits nothing (the sky hole excluded) given to the wall piece whose rim sample is nearest to where it crosses the room outline in plan; '
                                    'an upward ray that leaves through the roof inside the outline is given to P01-ROOF', 'pieces': dict(sorted(by_piece.items())),
                            'level_rays_out': len(level), 'upward_rays_out': len(up)}
# contacts: each dressing group's lowest point against the kit surface under it (roof left out); the roots hang by design
DG = os.path.join(KIT, 'P01-DRESSING.glb'); contacts = {}
if os.path.exists(DG):
    before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=DG); groups_ = {}
    for o in [o for o in bpy.data.objects if o not in before and o.type == 'MESH']:
        key = o.name.split(' (')[0] if o.name.startswith('doll husk') else o.name.split(' ')[0]
        M = np.array(o.matrix_world); n = len(o.data.vertices); V = np.zeros(n * 3, np.float32); o.data.vertices.foreach_get('co', V); groups_.setdefault(key, []).append(V.reshape(-1, 3) @ M[:3, :3].T + M[:3, 3])
    for key, Vl in sorted(groups_.items()):
        V = np.vstack(Vl); gaps = []   # the clearance under every sampled vertex; its 1st percentile is where the prop bears on the kit
        for v in V[:: max(1, len(V) // 400)]:
            h_ = WALLS.ray_cast(Vector((float(v[0]), float(v[1]), float(v[2]) + 0.05)), Vector((0, 0, -1)), 3.0)
            if h_[0] is not None: gaps.append(float(v[2]) - h_[0].z)
        bear = float(np.percentile(gaps, 1)) if gaps else None
        contacts[key] = {'lowest_z': round(float(V[:, 2].min()), 3), 'gap_to_surface_m': round(bear, 3) if bear is not None else None,
                         'note': 'hangs from the sky hole' if key.startswith('R1') else ('floating' if bear is not None and bear > 0.05 else 'rests on the kit')}
res['contacts'] = contacts
json.dump(res, open(os.path.join(KIT, 'leaks.json'), 'w'), indent=1)
from PIL import Image as _I, ImageDraw as _D
k4 = 9; px4 = np.zeros((n4, n4, 3), np.uint8); has = ~np.isnan(UND); t4 = np.clip((UND - 6) / 6, 0, 1)
px4[has] = np.stack([30 + 160 * t4[has], 50 + 160 * t4[has], 110 + 130 * t4[has]], -1).astype(np.uint8)
px4[FLO & ~has] = (240, 200, 40); px4[INNER & has & ~meets] = (225, 40, 40); px4[INNER & meets] = (40, 200, 70); px4[INNER & ~has] = (255, 0, 255)
im4 = _I.fromarray(px4[::-1]).resize((n4 * k4, n4 * k4), _I.NEAREST); W4 = n4 * k4; canvas = _I.new('RGB', (W4, W4 + 120), (18, 16, 15)); canvas.paste(im4, (0, 0)); d4 = _D.Draw(canvas)
for v in range(0, 25, 2):
    d4.line([(v / c4 * k4, 0), (v / c4 * k4, W4)], fill=(80, 80, 80)); d4.text((v / c4 * k4 + 3, 3), str(v), fill=(235, 235, 235))
    d4.line([(0, W4 - v / c4 * k4), (W4, W4 - v / c4 * k4)], fill=(80, 80, 80)); d4.text((3, W4 - v / c4 * k4 + 3), str(v), fill=(235, 235, 235))
for i_, (col, txt) in enumerate([((225, 40, 40), 'wall face: the roof starts more than 0.25 m above the wall top (you see out)'), ((40, 200, 70), 'wall face: the roof meets the wall'),
                                 ((255, 0, 255), 'wall face: no roof over it'), ((240, 200, 40), 'floor with no roof over it (the sky hole, and gaps)'),
                                 ((110, 140, 220), 'roof underside, dark 6 m to light 12 m (plan metres, north up)')]):
    y4 = W4 + 10 + i_ * 21; d4.rectangle([10, y4, 26, y4 + 14], fill=col); d4.text((34, y4 + 1), txt, fill=(235, 235, 235))
canvas.save(os.path.join(KIT, 'renders', 'roof_seal_map.png'))

img = MP.draw_map(labels=False).convert('RGB'); d = __import__('PIL.ImageDraw', fromlist=['ImageDraw']).Draw(img)
for c in res['wall_gaps']:
    px, py = MP.px(*c['at_m']); r = 6 + min(30, c['rays'] ** 0.5 * 3); d.ellipse([px - r, py - r, px + r, py + r], outline=(220, 30, 30), width=5)
for c in res['roof_gaps']:
    px, py = MP.px(*c['at_m']); r = 6 + min(30, c['rays'] ** 0.5 * 3); d.rectangle([px - r, py - r, px + r, py + r], outline=(30, 90, 230), width=5)
for (x, y, g) in origins:
    px, py = MP.px(x, y); d.ellipse([px - 4, py - 4, px + 4, py + 4], fill=(40, 160, 60))
for x, y, top, pid, under in rim:   # the rim: green where the roof meets the wall, red where it starts above the wall top, black where there is no roof
    px, py = MP.px(x, y); col = (0, 0, 0) if under is None else ((210, 30, 30) if under - top > 0.15 else (40, 170, 60))
    d.ellipse([px - 7, py - 7, px + 7, py + 7], fill=col)
img.save(os.path.join(KIT, 'renders', 'leaks_over_map.png'))
print('[leaks] origins', len(origins), '| wall gaps', len(level), 'rays in', len(res['wall_gaps']), 'spots | roof gaps', len(up), 'rays in', len(res['roof_gaps']), 'spots')
for c in res['wall_gaps'][:12]: print('  wall', c)
for c in res['roof_gaps'][:12]: print('  roof', c)
for pid, v in rim_summary.items(): print('  rim', pid, v)
for pid, v in res['rays_out_by_piece']['pieces'].items(): print('  rays out', pid, v)
for pid, v in res['roof_seal']['by_piece'].items(): print('  seal', pid, v)
print('  roof seal', json.dumps(res['roof_seal']))
for k_, v_ in res['contacts'].items(): print('  contact', k_, v_)
