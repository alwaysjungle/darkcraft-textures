"""Plate 01 Shard Fall, step 6: shape the space and divide it into buildable modules.

Modules come from the plan (paper/shapes.json): wall runs along the natural outline, floor patches (heap, bench, lip and the
main floor by quarter round N01), roof sectors, the R01 portal and the sky throat, landmark parts and the dressing they
carry. Each module records dimensions, local axes, adjoining edges and receiving faces (the traced stones and regions
that land on it, from Scene_to_Plan). Face maps are editable SVGs in each module's local coordinates. The shape-change
record compares this plan with the previous revision (Plan/shapes_rev1_previous.json) at the same scale and orientation.

    python3 plate01_modules.py -> Foundation/Modules/{Modules.json, Face_Maps/*.svg, Shape_Changes.json, Shape_Change.png}
"""
import os, json, math, numpy as np
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
from matplotlib.path import Path
HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); F = os.path.join(AREA, 'breakdown', 'plate01', 'Foundation')
OUT = os.path.join(F, 'Modules'); os.makedirs(os.path.join(OUT, 'Face_Maps'), exist_ok=True)
SH = json.load(open(os.path.join(AREA, 'paper', 'shapes.json')))['Shard Fall']; OLD = json.load(open(os.path.join(F, 'Plan', 'shapes_rev1_previous.json')))['Shard Fall']
FT = {f['id']: f for f in SH['features']}; Z0 = SH['floor']; O = np.array(SH['outline']); NO = len(O)
S = np.arange(NO) / NO * 64.0                                    # perimeter coordinate of the envelope, clockwise from the NW corner
ALC, OUTC = FT['SF-ALC']['x'], FT['SF-OUT']['x']
RUNS = [('W-N1', 'north wall, west', 0, 9), ('W-N2', 'north wall behind the bench', 9, 16), ('W-E1', 'east wall north of R01', 16, 22),
        ('W-E-R01', 'R01 portal wall', 22, 26), ('W-E2', 'east wall south of R01', 26, 32), ('W-S1', 'south wall east of the alcove', 32, 32 + 20 - ALC[1]),
        ('W-S-ALC', 'blind alcove SF-ALC', 32 + 20 - ALC[1], 32 + 20 - ALC[0]), ('W-S-OUT', 'outcrop SF-OUT', 32 + 20 - OUTC[1], 32 + 20 - OUTC[0]),
        ('W-S2', 'south wall, west', 32 + 20 - OUTC[0], 48), ('W-W1', 'west wall, south', 48, 56), ('W-W2', 'west wall, north', 56, 64)]
def roof_at(x, y):
    rb = max(abs(x - 12), abs(y - 12)) - 2.0; t = min(max((rb - 0.6) / 5.4, 0), 1); return 6 + 2 * (1 - t * t * (3 - 2 * t))

def classify(xyz, surface):
    x, y, z = xyz; a = math.degrees(math.atan2(y - 12, x - 12)); r = math.hypot(x - 12, y - 12)
    if surface in ('sky hole',): return 'O-SKY'
    if surface == 'R01 opening': return 'O-R01'
    if surface in ('roof',):
        if r < 3.2: return 'R-RIM'
        return 'R-DOME-' + ('E' if -45 <= a < 45 else 'N' if 45 <= a < 135 else 'S' if -135 <= a < -45 else 'W')
    if surface in ('heap (N01)',): return 'F-HEAP'
    if surface == 'bench': return 'F-BENCH'
    if surface == 'lip': return 'F-LIP'
    if surface == 'floor': return 'F-MAIN-' + ('E' if -45 <= a < 45 else 'N' if 45 <= a < 135 else 'S' if -135 <= a < -45 else 'W')
    if surface == 'alcove': return 'W-S-ALC'
    if surface == 'outcrop': return 'W-S-OUT'
    i = int(np.argmin(np.hypot(O[:, 0] - x, O[:, 1] - y))); s = S[i]
    for mid, _, s0, s1 in RUNS:
        if s0 <= s < s1: return mid
    return 'W-W2'

def main():
    st = json.load(open(os.path.join(F, 'Stones', 'stones.json'))); rg = json.load(open(os.path.join(F, 'Regions', 'regions.json')))['regions']
    recv = {}
    for s_ in st['stones']: recv.setdefault(classify(s_['plan']['xyz'], s_['plan']['surface']), {'stones': [], 'regions': []})['stones'].append(s_['id'])
    for r in rg:
        if 'plan' in r: recv.setdefault(classify(r['plan']['xyz'], r['plan']['surface']), {'stones': [], 'regions': []})['regions'].append(r['id'])
    mods = []
    for k, (mid, name, s0, s1) in enumerate(RUNS):
        m = (S >= s0) & (S < s1); P = O[m]; L = float(np.hypot(*np.diff(P, axis=0).T).sum()) if len(P) > 1 else 0.0
        t = P[-1] - P[0]; t = t / (np.hypot(*t) + 1e-9); n = np.array([-t[1], t[0]])            # inward for a clockwise outline
        h = float(np.mean([roof_at(*p) for p in P[::16]])) if len(P) else 6.0
        mods.append({'id': mid, 'kind': 'wall run', 'name': name, 'perimeter_s': [round(s0, 2), round(s1, 2)], 'from': P[0].round(2).tolist(), 'to': P[-1].round(2).tolist(),
                     'dims': {'length_u': round(L, 2), 'height_u': round(h, 2), 'floor_z': Z0}, 'local_axes': {'u': t.round(3).tolist() + [0], 'v': [0, 0, 1], 'n_inward': n.round(3).tolist() + [0]},
                     'adjoins': [RUNS[k - 1][0], RUNS[(k + 1) % len(RUNS)][0], 'floor below', 'roof above'],
                     'shape': 'natural: varied cross-section from the strata offsets, undercut foot, roof lean' if mid not in ('W-E-R01',) else 'architectural: straight portal wall, arched R01 opening 3.7 x 3.4 with frame and sleeve',
                     'observed': bool(SH['observed_arc'][0] <= (s0 + s1) / 2 <= SH['observed_arc'][1])})
    floors = [('F-HEAP', 'shard heap at N01 (arrival)', {'centre': [12, 12], 'radius_u': 2.2, 'top_rise_u': 1.2, 'terraces': FT['SF-HEAP']['terraces']}),
              ('F-BENCH', 'clay bench, north and NE', {'from': FT['SF-BENCH']['from'], 'to': FT['SF-BENCH']['to'], 'depth_u': 2.0, 'rise_u': 0.5}),
              ('F-LIP', 'rubble lip before R01', {'x': [18.6, 20], 'y': [10, 14], 'rise_u': 0.3}),
              ('F-MAIN-N', 'mended floor, north quarter', {'quarter': 'N of N01'}), ('F-MAIN-E', 'mended floor, east quarter (route to R01)', {'quarter': 'E of N01'}),
              ('F-MAIN-S', 'mended floor, south quarter', {'quarter': 'S of N01'}), ('F-MAIN-W', 'mended floor, west quarter', {'quarter': 'W of N01'})]
    for mid, name, dims in floors:
        mods.append({'id': mid, 'kind': 'floor patch', 'name': name, 'dims': {**dims, 'floor_z': Z0}, 'local_axes': {'u': [1, 0, 0], 'v': [0, 1, 0], 'n': [0, 0, 1]},
                     'adjoins': ['F-HEAP' if mid != 'F-HEAP' else 'F-MAIN-*', 'wall runs on its edge'], 'shape': 'walkable; steps 0.6 or less'})
    for mid, name in (('R-DOME-N', 'dome, north'), ('R-DOME-E', 'dome, east'), ('R-DOME-S', 'dome, south'), ('R-DOME-W', 'dome, west'), ('R-RIM', 'crazed rim round the sky'),
                      ('R-ALC', 'alcove ceiling')):
        mods.append({'id': mid, 'kind': 'roof sector', 'name': name, 'dims': {'height_u': 2.6 if mid == 'R-ALC' else ('8 at the hole' if mid == 'R-RIM' else '6 at the walls to 7'), 'thickness_u': 1.0},
                     'local_axes': {'u': [1, 0, 0], 'v': [0, 1, 0], 'n': [0, 0, -1]}, 'adjoins': ['wall runs below', 'R-RIM' if mid != 'R-RIM' else 'O-SKY'], 'shape': 'dome with collapsed pockets painted from the art'})
    mods += [{'id': 'O-R01', 'kind': 'opening', 'name': 'R01 portal to N02', 'dims': {'clear_width_u': 3.7, 'crown_u': 3.4, 'spring_u': 2.4, 'tunnel': '4 wide, 26 u, falls 1 in 26'},
              'local_axes': {'u': [0, 1, 0], 'v': [0, 0, 1], 'n': [1, 0, 0]}, 'adjoins': ['W-E-R01', 'F-LIP', 'R01 tunnel'], 'link': {'edge': 'R01', 'to': 'N02', 'two_way': True}},
             {'id': 'O-SKY', 'kind': 'opening', 'name': 'crazed sky hole and throat (arrival from above)', 'dims': {'core_u': [10, 10, 14, 14], 'rim_u': 0.5, 'throat_u': 3.5},
              'local_axes': {'u': [1, 0, 0], 'v': [0, 1, 0], 'n': [0, 0, -1]}, 'adjoins': ['R-RIM'], 'link': {'arrival': 'the doll falls through onto F-HEAP (N01)'}},
             {'id': 'L-OUTCROP', 'kind': 'landmark part', 'name': 'clay outcrop boulder', 'dims': {'x_u': OUTC, 'into_room_u': FT['SF-OUT']['into_room']}, 'adjoins': ['W-S-OUT', 'F-MAIN-S']}]
    attach = {'C1': 'F-BENCH', 'C2': 'O-R01', 'C3': 'W-S1', 'F1': 'W-S-OUT', 'F2': 'F-BENCH', 'W1': 'W-E1', 'H1': 'F-HEAP', 'R1': 'O-SKY'}
    dressing = [{'id': m['id'], 'kind': m['kind'], 'at': m['at'], 'carried_by': attach.get(m['id'])} for m in SH['marks']]
    for m in mods: m['receives'] = {k: v for k, v in recv.get(m['id'], {'stones': [], 'regions': []}).items()}; m['receives_counts'] = {k: len(v) for k, v in m['receives'].items()}
    gameplay = {'node': 'N01', 'start': True, 'start_state': json.load(open(os.path.join(AREA, 'paper', 'ledger.json')))['starts'][0]['values'],
                'respawn': 'death before CP01 returns the doll to N01', 'approach': 'from above through O-SKY onto F-HEAP', 'exit': 'O-R01 -> R01 -> N02 (two-way)',
                'rewards': [], 'gates': [], 'shortcuts': [], 'state_changes': []}
    doc = {'plate': 1, 'room': 'Shard Fall', 'revision': 2, 'modules': mods, 'dressing': dressing, 'gameplay': gameplay}
    json.dump(doc, open(os.path.join(OUT, 'Modules.json'), 'w'), indent=1)
    face_maps(st, mods); changes()
    print(json.dumps({'modules': len(mods), 'by_kind': {k: sum(m['kind'] == k for m in mods) for k in sorted({m['kind'] for m in mods})},
                      'receiving': {m['id']: m['receives_counts']['stones'] for m in mods if m['receives_counts']['stones']}}))

def face_maps(st, mods):
    by = {}
    for s_ in st['stones']: by.setdefault(classify(s_['plan']['xyz'], s_['plan']['surface']), []).append(s_)
    col = {'floor plate': '#2aa6c8', 'heap shard': '#c79a1e', 'loose shard': '#3fae66', 'clay': '#c8603c', 'pebble': '#9a4dc8'}
    for m in mods:
        ss = by.get(m['id'], [])
        if not ss: continue
        wall = m['kind'] == 'wall run'; polys = []
        for s_ in ss:
            P = np.array(s_['plan']['outline_xyz'])
            if wall:
                i0 = np.argmin(np.hypot(O[:, 0, None] - P[None, :, 0], O[:, 1, None] - P[None, :, 1]), axis=0); uv = np.c_[S[i0] * (m['dims']['length_u'] / max(1e-6, m['perimeter_s'][1] - m['perimeter_s'][0])), P[:, 2] - Z0]
            else: uv = P[:, :2]
            polys.append((s_, uv))
        allp = np.vstack([p for _, p in polys]); lo, hi = allp.min(0) - 0.5, allp.max(0) + 0.5; sc = 60.0; Wd, Hd = (hi - lo) * sc
        tf = lambda p: f'{(p[0] - lo[0]) * sc:.1f},{(hi[1] - p[1]) * sc:.1f}'
        out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {Wd:.0f} {Hd:.0f}" width="{Wd:.0f}" height="{Hd:.0f}"><rect width="100%" height="100%" fill="#1c1a18"/>',
               f'<text x="10" y="22" fill="#ece6dc" font-family="sans-serif" font-size="16">{m["id"]} · {m["name"]} · local {"(s along wall, z up)" if wall else "(x east, y north)"} · 1 u = {sc:.0f} px</text>']
        for s_, uv in polys:
            out.append(f'<polygon id="{s_["id"]}" data-kind="{s_["kind"]}" fill="{col[s_["kind"]]}" fill-opacity="0.35" stroke="{col[s_["kind"]]}" stroke-width="1.5" points="{" ".join(tf(p) for p in uv)}"/>')
            c = uv.mean(0); out.append(f'<text x="{tf(c).split(",")[0]}" y="{tf(c).split(",")[1]}" fill="#fff" font-size="9" font-family="monospace">{s_["id"]}</text>')
        out.append('</svg>'); open(os.path.join(OUT, 'Face_Maps', f'{m["id"]}.svg'), 'w').write('\n'.join(out))

def changes():
    fo = {f['id']: f for f in OLD['features']}; mo = {m['id']: m for m in OLD['marks']}; mn = {m['id']: m for m in SH['marks']}
    feat = [{'id': k, 'before': {kk: fo[k].get(kk) for kk in ('x', 'into_room', 'depth', 'roof', 'from') if kk in fo[k]}, 'after': {kk: FT[k].get(kk) for kk in ('x', 'into_room', 'depth', 'roof', 'from') if kk in FT[k]}}
            for k in FT if k in fo and fo[k] != FT[k]]
    marks = [{'id': k, 'before': mo[k]['at'], 'after': mn[k]['at'], 'moved_u': round(math.hypot(mo[k]['at'][0] - mn[k]['at'][0], mo[k]['at'][1] - mn[k]['at'][1]), 2)} for k in mn if k in mo and mo[k]['at'] != mn[k]['at']]
    A, Bo = np.array(OLD['outline']), O; area = lambda P: 0.5 * abs(np.dot(P[:, 0], np.roll(P[:, 1], 1)) - np.dot(P[:, 1], np.roll(P[:, 0], 1)))
    d = np.min(np.hypot(Bo[:, None, 0] - A[None, ::4, 0], Bo[:, None, 1] - A[None, ::4, 1]), axis=1)
    rec = {'revision': {'from': 1, 'to': 2, 'prompted_by': 'the matched camera (process step 6/8): art-derived features re-read through it; written plan items unchanged. The bench west end was re-read after the first final render (D11: x 13 -> 14), because the plan split the corner plates across its step'},
           'unchanged': ['envelope 4-20 x 4-20', 'floor -60', 'roof 8 at the sky, 6 at the walls', 'sky core 10-14', 'R01 at x 20, y 10-14', 'N01 (12, 12)'],
           'features': feat, 'dressing_carried': marks, 'outline': {'area_before_u2': round(area(A), 2), 'area_after_u2': round(area(Bo), 2), 'max_shift_u': round(float(d.max()), 2), 'mean_shift_u': round(float(d.mean()), 2)}}
    json.dump(rec, open(os.path.join(OUT, 'Shape_Changes.json'), 'w'), indent=1)
    fig, ax = plt.subplots(figsize=(8, 8), dpi=130); fig.patch.set_facecolor('#151311'); ax.set_facecolor('#1c1a18')
    ax.plot(*np.r_[A, A[:1]].T, '--', color='#8f877c', lw=1.4, label='revision 1 (before)'); ax.plot(*np.r_[Bo, Bo[:1]].T, '-', color='#ffcf4a', lw=1.8, label='revision 2 (matched camera)')
    for m in marks:
        ax.annotate('', xy=m['after'], xytext=m['before'], arrowprops=dict(arrowstyle='->', color='#5ae6ff', lw=1)); ax.text(*m['after'], ' ' + m['id'], color='#5ae6ff', fontsize=8)
    for f_ in feat:
        if 'x' in f_['before']: ax.plot(f_['before']['x'], [3.0, 3.0], color='#8f877c', lw=4); ax.plot(f_['after']['x'], [2.6, 2.6], color='#ffcf4a', lw=4); ax.text(f_['after']['x'][0], 2.1, f_['id'], color='#ffcf4a', fontsize=8)
    ax.plot(12, 12, 'w+', ms=10); ax.text(12.2, 12.2, 'N01', color='w', fontsize=9); ax.annotate('R01', xy=(20, 12), xytext=(21.6, 12), color='#ffcf4a', arrowprops=dict(arrowstyle='<-', color='#ffcf4a'))
    ax.set_aspect('equal'); ax.set_xlim(1.5, 23.5); ax.set_ylim(1.5, 23); ax.grid(color='#38332d', lw=0.5); ax.tick_params(colors='#a59c8f'); ax.legend(facecolor='#1c1a18', labelcolor='#ece6dc', loc='upper left')
    ax.set_title('Plate 01 shape change, north up, same scale (1 u = 1 m)', color='#ece6dc'); fig.savefig(os.path.join(OUT, 'Shape_Change.png'), facecolor=fig.get_facecolor(), bbox_inches='tight'); plt.close(fig)

if __name__ == '__main__':
    main()
