#!/usr/bin/env python3
"""Plate 01 Shard Fall, methods 9-12: plan wireframe over the art, material recipes bound to plan surfaces, modules, and the
surface-transfer specification. Also draws Plan_Detail.png (north-up, natural shape, route, camera, art bearings)."""
import json, math, os, sys
import numpy as np
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); sys.path.insert(0, HERE); sys.path.insert(0, os.path.dirname(HERE))
from cam import lookat, project
import paper_map as PM
B = os.path.join(AREA, 'breakdown', 'plate01'); F = os.path.join(B, 'Foundation'); FT = os.path.join(F, 'Full_Translation')
SH = PM.SHAPES['Shard Fall']; Z = SH['floor']; out = np.array(SH['outline']); ART = os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png')
CAM = lookat((5.5, 16, -58.8), (19, 11, -59.4), 64, 2752, 1536)
dome = lambda d: next(h for lim, h in SH['roof_dome'] if d < lim)
feat = {f['id']: f for f in SH['features']}

# ---------------- method 9: plan wireframe (east, north, elevation) and the overlay on the art
segs = []
def add(a, b, kind): segs.append({'a': [round(float(v), 3) for v in a], 'b': [round(float(v), 3) for v in b], 'kind': kind})
o = out[::8]
for p, q in zip(o, np.roll(o, -1, 0)):
    add((*p, Z), (*q, Z), 'floor')
    d = max(abs(p[0] - 12), abs(p[1] - 12)) - 2; add((*p, Z + dome(d)), (*q, Z + dome(d)), 'datum')
for p in o[::6]:
    d = max(abs(p[0] - 12), abs(p[1] - 12)) - 2; add((*p, Z), (*p, Z + dome(d)), 'guide')
a, b_, c, d = feat['SF-HOLE']['core']
for p, q in [((a, b_), (c, b_)), ((c, b_), (c, d)), ((c, d), (a, d)), ((a, d), (a, b_))]: add((*p, Z + 8), (*q, Z + 8), 'datum')
for y in (10, 14): add((20, y, Z), (20, y, Z + 3.5), 'guide')
add((20, 10, Z + 3.5), (20, 14, Z + 3.5), 'guide')
for rad, h in feat['SF-HEAP']['terraces']:
    ang = np.linspace(0, 2 * math.pi, 25)
    for t0, t1 in zip(ang, ang[1:]): add((12 + rad * math.cos(t0), 12 + rad * math.sin(t0), Z + h), (12 + rad * math.cos(t1), 12 + rad * math.sin(t1), Z + h), 'floor')
route = [(12, 12, Z + 1.2), (16, 12, Z), (20, 12, Z), (32, 12, Z - 1)]
for p, q in zip(route, route[1:]): add(p, q, 'route')
json.dump({'segments': segs, 'camera': {'kind': 'blockout camera (refart.py plate 1)', 'cam': [5.5, 16, -58.8], 'at': [19, 11, -59.4], 'fov_y': 64},
           'note': 'bearings verified on the exit jambs (within 0.3 u); depth in the art is not metric (see method 13)'},
          open(os.path.join(F, 'Plan_Wire.json'), 'w'), indent=1)
im = Image.open(ART).convert('RGB'); dr = ImageDraw.Draw(im)
col = {'floor': (90, 220, 255), 'datum': (80, 140, 255), 'guide': (200, 200, 210), 'route': (255, 170, 60)}
for s in segs:
    P, zc = project(CAM, [s['a'], s['b']])
    if (zc > .1).all(): dr.line([tuple(P[0]), tuple(P[1])], fill=col[s['kind']], width=5 if s['kind'] == 'route' else 3)
os.makedirs(os.path.join(B, 'Views'), exist_ok=True); im.save(os.path.join(B, 'Views', 'Plan_Wire_over_Art.jpg'), quality=90)

# ---------------- method 10: recipes (donor crop + native RGB) bound to plan surfaces, paired with library textures
art = np.asarray(Image.open(ART).convert('RGB'))
def rgb(bx): x0, y0, x1, y1 = bx; return [int(v) for v in art[y0:y1, x0:x1].reshape(-1, 3).mean(0)]
R = [
 ('M01', 'Mended plate floor', [900, 1300, 1300, 1500], [{'kind': 'floor', 'surface': 'SF-FLOOR', 'bind': 'outline'}], 'clay_earthenware_cracked.png + gold_leaf_flaking.png (seams)'),
 ('M02', 'Red clay strata walls', [2460, 380, 2720, 700], [{'kind': 'wall', 'surface': w} for w in ('SF-WALL-N', 'SF-WALL-E', 'SF-WALL-S', 'SF-WALL-W')], 'plaster_rock_cliff.png tinted by the donor RGB'),
 ('M03', 'Shard heap', [1500, 1020, 1900, 1200], [{'kind': 'feature', 'surface': 'SF-HEAP', 'bind': 'feature'}], 'clay_earthenware_cracked.png broken into shards + ash_soot_charcoal.png grit'),
 ('M04', 'Gold mending seams', [740, 1250, 900, 1330], [{'kind': 'trim', 'surface': 'SF-FLOOR joints and wall veins'}], 'gold_leaf_flaking.png'),
 ('M05', 'Dark crumbling roof', [400, 0, 1200, 250], [{'kind': 'roof', 'surface': 'SF-ROOF'}], 'papier_mache_bark.png + soil_loam_dry.png'),
 ('M06', 'Amber shelf fungus (emissive)', [460, 1210, 620, 1300], [{'kind': 'mark', 'surface': 'F1, F2'}], 'moss_lichen_dried.png shape, emissive amber from the donor'),
 ('M07', 'Candle wax', [380, 900, 460, 1010], [{'kind': 'mark', 'surface': 'C1, C2, C3'}], 'beeswax_dripped.png'),
 ('M08', 'Hanging roots', [1480, 100, 1700, 450], [{'kind': 'mark', 'surface': 'R1 (sky rim)'}], 'bark_twig_dried.png'),
 ('M09', 'Cobweb', [1100, 560, 1300, 760], [{'kind': 'mark', 'surface': 'EX01 exit mouth, SF-ALC'}], 'cobweb_filament.png')]
recipes = [{'id': i, 'name': n, 'donor_crop': bx, 'donor_rgb': rgb(bx), 'targets': t, 'library': lib,
            'corrections': 'donor RGB carries the art lighting (warm candle key, cold shaft); use it for hue and value targets only'} for i, n, bx, t, lib in R]
json.dump(recipes, open(os.path.join(F, 'Material_Recipes.json'), 'w'), indent=1)
md = ['# Plate 01 Shard Fall: art to plan', '', 'Each recipe binds a donor crop of the reference (native px) to the plan surfaces that receive it,',
      'paired with a texture from the Dark Craft library (part1-4). Sampled RGB includes the art lighting.', '',
      '| id | material | donor crop (x0,y0,x1,y1) | donor RGB | receives | library |', '|---|---|---|---|---|---|']
md += [f"| {r['id']} | {r['name']} | {r['donor_crop']} | {r['donor_rgb']} | {', '.join(t['surface'] for t in r['targets'])} | {r['library']} |" for r in recipes]
open(os.path.join(F, 'Art_to_Plan.md'), 'w').write('\n'.join(md) + '\n')

# ---------------- method 11: modules with plan dimensions; plate faces become donor shapes for the floor chart
geo = json.load(open(os.path.join(F, 'Reference', 'Trace', 'geometry.json')))
s0, s1 = SH['observed_arc']
def obs(a, b_): return round(max(0, min(b_, s1) - max(a, s0)) / (b_ - a), 2)
area = 0.5 * abs(np.dot(out[:, 0], np.roll(out[:, 1], -1)) - np.dot(out[:, 1], np.roll(out[:, 0], -1)))
mods = [
 {'id': 'SF-FLOOR', 'kind': 'floor', 'z': Z, 'area_u2': round(float(area), 1), 'bbox': [round(float(v), 2) for v in (*out.min(0), *out.max(0))], 'recipe': 'M01', 'chart': 'physical'},
 {'id': 'SF-WALL-N', 'kind': 'wall', 'perimeter_s': [0, 16], 'height': 6, 'observed': obs(0, 16), 'recipe': 'M02'},
 {'id': 'SF-WALL-E', 'kind': 'wall', 'perimeter_s': [16, 32], 'height': 6, 'observed': obs(16, 32), 'recipe': 'M02', 'opening': 'SF-EXIT'},
 {'id': 'SF-WALL-S', 'kind': 'wall', 'perimeter_s': [32, 48], 'height': 6, 'observed': obs(32, 48), 'recipe': 'M02', 'includes': ['SF-ALC', 'SF-OUT']},
 {'id': 'SF-WALL-W', 'kind': 'wall', 'perimeter_s': [48, 64], 'height': 6, 'observed': obs(48, 64), 'recipe': 'M02'},
 {'id': 'SF-ROOF', 'kind': 'roof', 'dome': SH['roof_dome'], 'recipe': 'M05'},
 {'id': 'SF-SKY', 'kind': 'sky', 'core': feat['SF-HOLE']['core'], 'rim': feat['SF-HOLE']['rim'], 'recipe': 'M08 roots at the rim'},
 {'id': 'SF-EXIT', 'kind': 'portal', 'link': 'R01', 'x': 20, 'y': [10, 14], 'size': [4, 3.5], 'recipe': 'M09 cobweb'},
 {'id': 'SF-HEAP', 'kind': 'mound', 'centre': feat['SF-HEAP']['centre'], 'terraces': feat['SF-HEAP']['terraces'], 'recipe': 'M03'},
 {'id': 'SF-BENCH', 'kind': 'bench', 'depth': 2.0, 'height': 0.5, 'from': feat['SF-BENCH']['from'], 'to': feat['SF-BENCH']['to'], 'recipe': 'M02 top, M01 scatter'},
 {'id': 'SF-LIP', 'kind': 'lip', 'at': feat['SF-LIP']['at'], 'height': 0.3, 'recipe': 'M03'},
 {'id': 'SF-ALC', 'kind': 'alcove', 'x': feat['SF-ALC']['x'], 'depth': 1.6, 'roof': 2.6, 'recipe': 'M02, M09'},
 {'id': 'SF-OUT', 'kind': 'outcrop', 'x': [8.5, 11.5], 'into_room': 2.0, 'recipe': 'M02'}]
placements = [{'ref_id': f['id'], 'module': 'SF-FLOOR', 'use': 'donor plate shape for the floor pattern (normalised chart)', 'area_px': f['area_px']} for f in geo['faces']]
placements += [{'ref_id': j['id'], 'module': 'SF-FLOOR', 'use': f"gold seam, apparent width {j['median_px']} px", 'recipe': 'M04'} for j in geo['joints']]
placements += [{'ref_id': m['id'], 'module': 'marks', 'kind': m['kind'], 'at': m['at']} for m in SH['marks']]
os.makedirs(os.path.join(FT, 'Modular_Plan'), exist_ok=True)
json.dump({'modules': mods, 'placements': placements, 'totals': {'modules': len(mods), 'placements': len(placements),
           'reference_ids': len(geo['faces']) + len(geo['joints']) + len(SH['marks'])}}, open(os.path.join(FT, 'Modular_Plan', 'Modules.json'), 'w'), indent=1)

# ---------------- method 12: carry surfaces round the room; stop at real openings; mark the unseen as inferred
xfer = [{'surface': m['id'], 'from': m.get('recipe'), 'status': 'observed' if m.get('observed', 1) >= .5 else 'inferred', 'observed_fraction': m.get('observed'),
         'axis': 'strata horizontal, seams follow the plate pattern' if m['kind'] == 'wall' else 'plan',
         'stops_at': ['SF-EXIT'] if m['id'] == 'SF-WALL-E' else ['SF-ALC mouth'] if m['id'] == 'SF-WALL-S' else []} for m in mods if m['kind'] in ('wall', 'floor', 'roof')]
xfer += [{'surface': 'SF-ROOF underside beyond the frame', 'from': 'M05', 'status': 'inferred', 'axis': 'plan'},
         {'surface': 'SF-ALC interior', 'from': 'M02', 'status': 'inferred', 'note': 'the art shows a tunnel mouth only'}]
json.dump(xfer, open(os.path.join(FT, 'Surface_Transfer.json'), 'w'), indent=1)

# ---------------- Plan_Detail.png: north-up detail, natural shape, envelope, route, camera, art bearings
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
fig, ax = plt.subplots(figsize=(11, 9.6), dpi=140); fig.patch.set_facecolor('#fbf8f2')
PM.gridded(ax, (0, 34), (0, 24)) if hasattr(PM, 'gridded') else None
PM.draw_shape(ax, SH, detail=True)
ax.add_patch(matplotlib.patches.Rectangle((20, 10), 12, 4, fc=PM.ROOMF, ec=PM.ROOME, lw=1.1, zorder=2))
ax.plot([p[0] for p in route], [p[1] for p in route], color='#d08a2c', lw=3, zorder=6, solid_capstyle='round')
ax.plot(5.5, 16, marker='o', color='#2c6f8f', ms=7, zorder=8); ax.annotate('plate 1 camera', (5.5, 16), (1.0, 22.6), fontsize=9, color='#2c6f8f', arrowprops=dict(arrowstyle='-', color='#2c6f8f'))
for xi in (0, 1095, 1400, 2080, 2440, 2752):
    a_ = math.atan((xi - 1376) / CAM['K'][0, 0]); fw = np.array([13.5, -5.0]) / np.hypot(13.5, 5); rt = np.array([fw[1], -fw[0]]); dd = fw * math.cos(a_) + rt * math.sin(a_)
    ax.plot([5.5, 5.5 + dd[0] * 16], [16, 16 + dd[1] * 16], color='#2c6f8f', lw=.6, ls=(0, (3, 3)), zorder=5)
ax.text(12, 12, 'N01', ha='center', va='center', fontsize=10, weight='bold', zorder=9)
import textwrap
yy = .80; fig.text(.62, .86, 'Art vs plan: resolved for the plan', fontsize=10, weight='bold', color='#3b342e')
for dfi in json.load(open(os.path.join(F, 'Plan', 'plan.json')))['differences']:
    t = textwrap.fill(f"{dfi['id']}  {dfi['resolution']}", 52); fig.text(.62, yy, t, fontsize=7.6, color='#5b524a', va='top'); yy -= .022 * (t.count(chr(10)) + 1) + .018
ax.set_xlim(0, 34); ax.set_ylim(0, 24); ax.set_aspect('equal')
fig.text(.04, .95, 'Plate 01 Shard Fall: natural shape returned to the plan', fontsize=13, weight='bold'); fig.text(.04, .925, 'Plan rules: envelope (dashed), floor -60, roof 8, sky 4 x 4, exit R01, N01. Bearings from the art.', fontsize=9, color='#5b524a')
fig.subplots_adjust(right=.6)
os.makedirs(os.path.join(F, 'Plan'), exist_ok=True); fig.savefig(os.path.join(F, 'Plan', 'Plan_Detail.png'), facecolor=fig.get_facecolor()); plt.close(fig)
print(json.dumps({'wire_segments': len(segs), 'recipes': len(recipes), 'modules': len(mods), 'placements': len(placements), 'transfer_rules': len(xfer), 'floor_area_u2': round(float(area), 1)}))
