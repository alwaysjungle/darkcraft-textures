"""Plate 01 Shard Fall, process step 3: map the scene onto the floor plan.

Every traced stone and every region is cast from the matched camera onto the plan's own surfaces: the floor height
field (floor, bench, lip, heap), the natural walls, the dome roof, the alcove, the sky hole and the R01 opening. Floor
pieces land on the floor; clay, wall and roof pieces land on the walls or roof (never on the floor). Writes the anchors
back into stones.json and regions.json and draws the plan sheet with the camera, openings and neighbours.

    python3 plate01_scene_plan.py -> Foundation/Plan/{Scene_to_Plan.json, Scene_on_Plan.png}
"""
import os, json, math, numpy as np
from matplotlib.path import Path
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
import cam as CAMLIB

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
B = os.path.join(AREA, 'breakdown', 'plate01'); F = os.path.join(B, 'Foundation')
SH = json.load(open(os.path.join(AREA, 'paper', 'shapes.json')))['Shard Fall']; FT = {f['id']: f for f in SH['features']}
BX0 = FT['SF-BENCH']['from'][0]   # bench west end (D11)
MC = json.load(open(os.path.join(B, 'Build/Source/data/matched_camera.json'))); CM = CAMLIB.matched(MC); C0 = np.array(MC['C'])
Z0 = SH['floor']; X0, Y0, X1, Y1 = SH['envelope']; HX0, HY0, HX1, HY1 = FT['SF-HOLE']['core']; ALC = FT['SF-ALC']
OUT = np.array(SH['outline']); ROOM = Path(OUT)
G = 0.02; gx = np.arange(X0 - 3, X1 + 3, G); gy = np.arange(Y0 - 3, Y1 + 3, G); GX, GY = np.meshgrid(gx, gy)
INROOM = ROOM.contains_points(np.c_[GX.ravel(), GY.ravel()]).reshape(GX.shape)

def smooth(a, b, t): t = np.clip((t - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)
def floor_z(x, y):
    z = np.full_like(x, Z0, dtype=float)
    z += 0.5 * (((x >= BX0) & (y >= 18)) | ((x >= 18) & (y >= 14.5)))
    z += 0.3 * ((x >= 18.6) & (x <= 20) & (y >= 10) & (y <= 14)) * smooth(18.6, 19.2, x)
    r = np.hypot(x - 12, y - 12); z += np.where(r < 2.2, 1.2 * np.clip(1 - (r / 2.2) ** 2, 0, 1) ** 0.9, 0); return z
def roof_z(x, y):
    rb = np.maximum(abs(x - 12), abs(y - 12)) - 2.0; z = Z0 + 6 + 2 * (1 - smooth(0.6, 6.0, rb))
    alc = (x > ALC['x'][0]) & (x < ALC['x'][1]) & (y < 4.6); return np.where(alc, np.minimum(z, Z0 + ALC['roof']), z)
FLOORZ = floor_z(GX, GY); ROOFZ = roof_z(GX, GY)
HOLE = (np.maximum(abs(GX - 12), abs(GY - 12)) < 2.0 + 0.25)

def look(p):
    i = np.clip(((p[:, 1] - gy[0]) / G).astype(int), 0, len(gy) - 1); j = np.clip(((p[:, 0] - gx[0]) / G).astype(int), 0, len(gx) - 1); return i, j

def cast(uv, floor_ok=True, tmax=40.0, step=0.02):
    """March rays from the matched camera; returns (xyz, surface name, distance)."""
    d = CAMLIB.rays(CM, uv); n = len(d); hit = np.zeros(n, bool); P = np.zeros((n, 3)); what = np.array(['none'] * n, dtype=object); T = np.zeros(n)
    t = 0.0
    while t < tmax and not hit.all():
        idx = np.nonzero(~hit)[0]; p = C0 + d[idx] * t; i, j = look(p)
        out = ~INROOM[i, j]; ex = out & (p[:, 0] > X1 - 0.6) & (p[:, 1] > 10) & (p[:, 1] < 14) & (p[:, 2] < Z0 + 3.4)
        fl = (p[:, 2] <= FLOORZ[i, j]) & INROOM[i, j] & floor_ok; up = (p[:, 2] >= ROOFZ[i, j]) & INROOM[i, j]
        sky = up & HOLE[i, j]; rf = up & ~HOLE[i, j]
        for m, name in ((ex, 'R01 opening'), (out & ~ex, 'wall'), (fl, 'floor'), (sky, 'sky hole'), (rf, 'roof')):
            k = idx[m & ~hit[idx]]
            if len(k): hit[k] = True; P[k] = C0 + d[k] * t; what[k] = name; T[k] = t
        t += step
    # name the floor and wall hits by the plan part they belong to
    for k in range(n):
        x, y, z = P[k]
        if what[k] == 'floor':
            r = math.hypot(x - 12, y - 12)
            what[k] = 'heap (N01)' if r < 2.2 else 'bench' if (x >= BX0 and y >= 18) or (x >= 18 and y >= 14.5) else 'lip' if (18.6 <= x <= 20 and 10 <= y <= 14) else 'floor'
        elif what[k] == 'wall':
            if ALC['x'][0] - 0.2 < x < ALC['x'][1] + 0.2 and y < 4.8 and z < Z0 + ALC['roof']: what[k] = 'alcove'
            elif FT['SF-OUT']['x'][0] - 0.3 < x < FT['SF-OUT']['x'][1] + 0.3 and y < 6.6: what[k] = 'outcrop'
            else:
                a = math.degrees(math.atan2(y - 12, x - 12)); what[k] = 'east wall' if -45 <= a < 45 else 'north wall' if 45 <= a < 135 else 'south wall' if -135 <= a < -45 else 'west wall'
    return P, what, T

def main():
    sj = json.load(open(os.path.join(F, 'Stones', 'stones.json'))); rj = json.load(open(os.path.join(F, 'Regions', 'regions.json')))
    f_px = MC['f']; anchors = {}
    floor_kinds = ('floor plate', 'heap shard', 'loose shard', 'pebble')
    for s in sj['stones']:
        o = np.array(s['outline'], float); o = o[np.linspace(0, len(o) - 1, min(len(o), 24)).astype(int)]
        pts = np.r_[np.array([s['centroid']]), o]; P, what, T = cast(pts, floor_ok=s['kind'] in floor_kinds)
        s['plan'] = {'surface': str(what[0]), 'xyz': P[0].round(3).tolist(), 'dist': round(float(T[0]), 2), 'm_per_px': round(float(T[0] / f_px), 5),
                     'outline_xyz': P[1:].round(3).tolist()}
        anchors[s['id']] = {k: v for k, v in s['plan'].items() if k != 'outline_xyz'}
    cen = []
    for r in rj['regions']:
        o = np.array(max(r['outline'], key=len), float) if r['outline'] else np.array([[(r['bbox'][0] + r['bbox'][2]) / 2, (r['bbox'][1] + r['bbox'][3]) / 2]])
        cen.append(o.mean(0))
    floor_ok = np.array([r['class'] == 'stone' and any(k in r['name'] for k in floor_kinds) or (r['class'] in ('terrain', 'prop', 'effect') and any(k in r['name'] for k in ('gold seam', 'dark seam', 'grit', 'floor surface', 'husk', 'candle', 'fungus')))
                         for r in rj['regions']])
    P1, W1, T1 = cast(np.array(cen), floor_ok=True); P2, W2, T2 = cast(np.array(cen), floor_ok=False)
    for i, r in enumerate(rj['regions']):
        P, Wn, T = (P1, W1, T1) if floor_ok[i] else (P2, W2, T2)
        r['plan'] = {'surface': str(Wn[i]), 'xyz': P[i].round(3).tolist(), 'dist': round(float(T[i]), 2)}
        anchors[r['id']] = r['plan']
    json.dump(sj, open(os.path.join(F, 'Stones', 'stones.json'), 'w'), separators=(',', ':'))
    json.dump(rj, open(os.path.join(F, 'Regions', 'regions.json'), 'w'), separators=(',', ':'))
    surf = {}
    for k, v in anchors.items(): surf.setdefault(v['surface'], 0); surf[v['surface']] += 1
    doc = {'plate': 1, 'room': 'Shard Fall', 'node': 'N01', 'camera': 'Build/Source/data/matched_camera.json',
           'walls': {'outline': 'paper/shapes.json Shard Fall outline (2048 pts)', 'envelope': SH['envelope'], 'band': SH['band']},
           'openings': [{'id': 'R01', 'wall': 'east', 'x': 20, 'y': [10, 14], 'height': 3.4, 'leads_to': 'N02 (crazed pocket H01a), Shard Galleries'},
                        {'id': 'sky hole', 'roof': 'core 10-14 x 10-14 at +8', 'leads_to': 'arrival from above: the doll falls through onto the heap at N01'},
                        {'id': 'SF-ALC', 'wall': 'south', 'x': ALC['x'], 'depth': ALC['depth'], 'roof': ALC['roof'], 'leads_to': 'blind (art tunnel, plan alcove)'}],
           'floor_heights': {'floor': Z0, 'bench': Z0 + 0.5, 'lip': Z0 + 0.3, 'heap top (N01)': Z0 + 1.2, 'roof at walls': Z0 + 6, 'roof at hole': Z0 + 8},
           'neighbours': {'east': 'R01 -> N02', 'above': 'sky hole (arrival)', 'recovery': 'death before CP01 returns to N01'},
           'marks': SH['marks'], 'counts_by_surface': dict(sorted(surf.items(), key=lambda kv: -kv[1])), 'anchors': anchors}
    json.dump(doc, open(os.path.join(F, 'Plan', 'Scene_to_Plan.json'), 'w'), indent=None, separators=(',', ':'))
    print(json.dumps(doc['counts_by_surface']))
    sheet(sj, rj)

def sheet(sj, rj):
    fig, ax = plt.subplots(figsize=(11, 11), dpi=140); fig.patch.set_facecolor('#151311'); ax.set_facecolor('#1c1a18')
    ax.add_patch(plt.Polygon(OUT, closed=True, fc='#2a2622', ec='#e9dfcf', lw=1.6))
    ax.add_patch(plt.Rectangle((BX0, 18), 20 - BX0, 2.2, fc='#3a332b', ec='none')); ax.add_patch(plt.Rectangle((18, 14.5), 2.2, 3.5, fc='#3a332b', ec='none'))
    ax.add_patch(plt.Rectangle((18.6, 10), 1.4, 4, fc='#332d27', ec='none')); ax.add_patch(plt.Circle((12, 12), 2.2, fc='#4b443b', ec='#a99c88', lw=0.8))
    ax.add_patch(plt.Rectangle((10, 10), 4, 4, fc='none', ec='#8fc7ff', lw=1.4, ls='--')); ax.text(12, 14.25, 'sky hole (arrival)', color='#8fc7ff', ha='center', fontsize=8)
    col = {'floor plate': '#5ae6ff', 'heap shard': '#ffd25a', 'loose shard': '#7dffa0', 'pebble': '#d27cff', 'clay': '#ff9f78'}
    for s in sj['stones']:
        o = np.array(s['plan']['outline_xyz'])[:, :2]
        if s['plan']['surface'] in ('floor', 'heap (N01)', 'bench', 'lip'):
            ax.add_patch(plt.Polygon(o, closed=True, fc=col[s['kind']], alpha=0.35, ec=col[s['kind']], lw=0.4))
        else:
            ax.plot(*s['plan']['xyz'][:2], 'o', ms=2.2, color=col.get(s['kind'], '#fff'), alpha=0.8)
    for m in SH['marks']:
        ax.plot(*m['at'], marker='*', ms=10, color='#ffcf4a', mec='#000'); ax.text(m['at'][0] + 0.2, m['at'][1] + 0.2, m['id'], color='#ffcf4a', fontsize=8)
    c = C0[:2]; ax.plot(*c, 's', ms=8, color='#fff'); W, H = MC['size']
    for u in (0, W - 1):
        d = CAMLIB.rays(CM, [[u, H * 0.75]])[0][:2]; d /= np.hypot(*d); ax.plot([c[0], c[0] + d[0] * 18], [c[1], c[1] + d[1] * 18], color='#ffffff', lw=0.8, alpha=0.6)
    ax.text(c[0] + 0.2, c[1] + 0.35, 'matched camera', color='#fff', fontsize=8)
    ax.annotate('R01 -> N02', xy=(20, 12), xytext=(21.3, 12), color='#ffcf4a', fontsize=9, va='center', arrowprops=dict(arrowstyle='<-', color='#ffcf4a'))
    ax.text(12, 11.9, 'N01', color='#fff', ha='center', fontsize=10, weight='bold')
    for f in SH['features']:
        if f['kind'] in ('alcove', 'outcrop'):
            x0, x1 = f['x']; ax.text((x0 + x1) / 2, 3.2, f['id'], color='#ff9f78', ha='center', fontsize=8)
    ax.set_xlim(2.5, 23.5); ax.set_ylim(2.5, 22); ax.set_aspect('equal'); ax.tick_params(colors='#a59c8f'); [s_.set_color('#38332d') for s_ in ax.spines.values()]
    ax.set_xticks(range(4, 21, 2)); ax.set_yticks(range(4, 21, 2)); ax.grid(color='#38332d', lw=0.5)
    ax.set_title('Plate 01 · Shard Fall mapped onto the plan (north up, 1 u = 1 m)', color='#ece6dc', fontsize=12)
    fig.savefig(os.path.join(F, 'Plan', 'Scene_on_Plan.png'), facecolor=fig.get_facecolor(), bbox_inches='tight'); plt.close(fig)

if __name__ == '__main__':
    main()
