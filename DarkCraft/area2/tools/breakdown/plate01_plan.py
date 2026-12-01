#!/usr/bin/env python3
"""Plate 01 Shard Fall: convert the reference art's natural shape into the 2D plan (the plan takes precedence).

The art is read for WHERE features sit along the walls (bearings from the real blockout camera, checked on the exit jambs)
and for WHAT kind of shape they are (relative bulge and recess from the traced wall base). The plan keeps HOW FAR: the
16 x 16 envelope, floor -60, roof 8, the 4 x 4 sky at x 10-14 / y 10-14, the 4-wide east exit at y 10-14 and N01.
Natural wall offsets stay inside a +-1.25 u band; every place the art disagrees with the plan is written to `differences`.

  python3 plate01_plan.py   ->  paper/shapes.json (read by paper_map.py and build_level.py)
                                breakdown/plate01/Foundation/Plan/plan.json, Plan_Detail.png
"""
import json, math, os
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(AREA, 'breakdown', 'plate01'); TR = json.load(open(os.path.join(OUT, 'Foundation/Reference/Trace/reviewed_traces.json')))
W, H = 2752, 1536; CAM = np.array([5.5, 16.0]); EYE = 1.2; PITCH = math.atan2(0.6, 14.4)   # blockout camera (refart.py plate 1)
FWD = np.array([13.5, -5.0]) / np.hypot(13.5, 5.0); RIGHT = np.array([FWD[1], -FWD[0]]); FPX = (H / 2) / math.tan(math.radians(32))
X0, Y0, X1, Y1, Z, ROOF = 4, 4, 20, 20, -60, 8; SKY = (10, 10, 14, 14); EXIT = (10, 14); N01 = (12, 12); BAND = 1.25


def bearing(x):
    a = math.atan((x - W / 2) / FPX); return FWD * math.cos(a) + RIGHT * math.sin(a)


def hit(d):
    best = None
    for k, v in ((0, X0), (0, X1), (1, Y0), (1, Y1)):
        if abs(d[k]) < 1e-9: continue
        t = (v - CAM[k]) / d[k]; p = CAM + t * d
        if t > 0 and X0 - 1e-6 <= p[0] <= X1 + 1e-6 and Y0 - 1e-6 <= p[1] <= Y1 + 1e-6 and (best is None or t < best[0]): best = (t, p)
    return best


def floor_dist(y):  # seed-camera ground distance of an image row (art scale, not plan scale)
    a = PITCH + math.atan((y - H / 2) / FPX); return EYE / math.tan(a) if a > 0 else float('inf')


def perim_s(p):  # clockwise from NW corner: north wall west->east, east wall north->south, south east->west, west south->north
    x, y = p
    if abs(y - Y1) < 1e-6: return x - X0
    if abs(x - X1) < 1e-6: return 16 + (Y1 - y)
    if abs(y - Y0) < 1e-6: return 32 + (X1 - x)
    return 48 + (y - Y0)


def rect_pt(s):
    s %= 64
    if s < 16: return np.array([X0 + s, Y1]), np.array([0, 1.0])
    if s < 32: return np.array([X1, Y1 - (s - 16)]), np.array([1.0, 0])
    if s < 48: return np.array([X1 - (s - 32), Y0]), np.array([0, -1.0])
    return np.array([X0, Y0 + (s - 48)]), np.array([-1.0, 0])


tr = {t['id']: t for t in TR['traces']}
# 1. art signal: relative depth of the traced wall base along each bearing (art scale / plan scale, normalised)
samples = []
for tid in ('WB02', 'WB04'):
    for x, y in tr[tid]['points']:
        t, p = hit(bearing(x)); samples.append((perim_s(p), floor_dist(y) / t, tid, x, y))
for x, y in tr['WB06']['points'][:2]:
    t, p = hit(bearing(x)); samples.append((perim_s(p), floor_dist(y) / t, 'WB06', x, y))
med = float(np.median([r for _, r, *_ in samples]))
sig = sorted((s, (r / med - 1)) for s, r, *_ in samples)

# 2. offsets around the perimeter (0.25 u steps): observed where the art sees the wall, inferred elsewhere
S = np.arange(0, 64, 0.25); off = np.zeros_like(S); status = np.array(['inferred'] * len(S), dtype=object)
vis0 = perim_s(hit(bearing(0))[1]); vis1 = perim_s(hit(bearing(W))[1])            # visible arc: north x>=13 .. south x>=10
ss = np.array([s for s, _ in sig]); dv = np.array([d for _, d in sig])
for i, s in enumerate(S):
    if vis0 <= s <= vis1:
        p, _ = rect_pt(s); dplan = np.hypot(*(p - CAM)); off[i] = np.interp(s, ss, dv) * dplan; status[i] = 'observed'
rng = np.random.default_rng(1)                                                    # inferred: same spread, smooth, seeded
spread = float(np.std(off[status == 'observed'])) or 0.6
noise = np.convolve(rng.normal(0, 1, len(S) * 3), np.ones(12) / 12, 'same')[len(S):2 * len(S)]
noise = noise / (np.std(noise) + 1e-9) * spread
off[status == 'inferred'] = noise[status == 'inferred']
off = np.clip(np.convolve(np.r_[off[-8:], off, off[:8]], np.ones(9) / 9, 'same')[8:-8], -BAND, BAND)

features, diffs = [], []
def band(s0, s1, value, why, kind, taper=1.0):
    w = np.clip(np.minimum(S - (s0 - taper), (s1 + taper) - S) / taper, 0, 1); w = 0.5 - 0.5 * np.cos(np.pi * w)
    m = (S >= s0) & (S <= s1); off[:] = off * (1 - w) + value * w; status[m] = kind
    return m
# exit: plan precedence, flush and straight, natural jambs taper in 1 u either side
ex0, ex1 = 16 + (Y1 - EXIT[1]), 16 + (Y1 - EXIT[0])
band(ex0, ex1, 0.0, 'exit', 'plan'); off[(S > ex0 - 1) & (S < ex0)] *= 0.3; off[(S > ex1) & (S < ex1 + 1)] *= 0.3
# south alcove where the art shows a tunnel the plan does not have
a0, a1 = 32 + (X1 - hit(bearing(2080))[1][0]), 32 + (X1 - hit(bearing(2440))[1][0])
band(a0, a1, 1.6, 'alcove', 'observed')
features.append({'id': 'SF-ALC', 'kind': 'alcove', 'wall': 'south', 'x': [round(X1 - (a1 - 32), 2), round(X1 - (a0 - 32), 2)], 'depth': 1.6, 'roof': 2.6})
diffs.append({'id': 'D1', 'art': 'a second tunnel mouth in the south wall (image x 2080-2440)', 'plan': 'no exit there',
              'resolution': 'blind alcove 1.6 deep, roof 2.6, kept dark; the only exit stays R01 east'})
# outcrop: the big foreground rock on the right of the frame
o0, o1 = 32 + (X1 - 11.5), 32 + (X1 - 8.5)
band(o0, o1, -2.0, 'outcrop', 'observed')
features.append({'id': 'SF-OUT', 'kind': 'outcrop', 'wall': 'south', 'x': [8.5, 11.5], 'into_room': 2.0})
diffs.append({'id': 'D2', 'art': 'a large clay outcrop fills the right foreground', 'plan': 'south wall straight at y 4',
              'resolution': 'outcrop pushes the wall 2.0 into the room at x 8.5-11.5, outside the route and the arrival heap'})

# 3. polygon: built radially from the room centre (no corner ears), smoothed, with clearances, the exit kept straight
CEN = np.array([12.0, 12.0])
base = np.array([rect_pt(s_)[0] for s_ in S]); ang = np.arctan2(base[:, 1] - CEN[1], base[:, 0] - CEN[0])
rad = np.hypot(*(base - CEN).T)
nrm = np.array([rect_pt(s_)[1] for s_ in S]); u = np.c_[np.cos(ang), np.sin(ang)]
radial_off = off / np.maximum(np.abs((nrm * u).sum(1)), 0.35)            # offset along the wall normal, expressed radially
r = rad + radial_off
k = 6; r = np.convolve(np.r_[r[-k:], r, r[:k]], np.hanning(2 * k + 1) / np.hanning(2 * k + 1).sum(), 'same')[k:-k]
rmin = rad - BAND - 0.8                                                     # keep the plan's character: no deeper than band + rounding
for q, clear in (((5.5, 16), 0.8), ((12, 12), 2.2 + 1.2)):                 # plate camera; heap plus a walking ring
    qd = np.hypot(q[0] - CEN[0], q[1] - CEN[1]); qa = math.atan2(q[1] - CEN[1], q[0] - CEN[0])
    near = np.abs((ang - qa + np.pi) % (2 * np.pi) - np.pi) < 0.35
    r[near] = np.maximum(r[near], qd + clear)
r = np.maximum(r, rmin)
pts = CEN + u * r[:, None]
for _ in range(3):
    q = []
    for a, b in zip(pts, np.roll(pts, -1, 0)): q += [0.75 * a + 0.25 * b, 0.25 * a + 0.75 * b]
    pts = np.array(q)
ea = np.arctan2(pts[:, 1] - CEN[1], pts[:, 0] - CEN[0]); lo, hi = math.atan2(EXIT[0] - 12, 8), math.atan2(EXIT[1] - 12, 8)
win = (ea >= lo - 0.02) & (ea <= hi + 0.02); pts[win, 0] = X1; pts[win, 1] = 12 + 8 * np.tan(ea[win])
jam = ((ea > lo - 0.18) & (ea < lo - 0.02)) | ((ea > hi + 0.02) & (ea < hi + 0.18)); pts[jam, 0] = np.maximum(pts[jam, 0], X1 - 0.4)
poly = [[round(float(x), 3), round(float(y), 3)] for x, y in pts]

# 4. raised features read from the art, sized by the plan
features += [
 {'id': 'SF-HEAP', 'kind': 'heap', 'centre': list(N01), 'terraces': [[2.2, 0.4], [1.5, 0.8], [0.8, 1.2]],
  'note': 'the shard heap the doll lands on; centred on N01 (art bearing matches N01 to 2 px)'},
 {'id': 'SF-BENCH', 'kind': 'bench', 'wall': 'north and NE corner', 'from': [13.0, 20], 'to': [20, 14.5], 'depth': 2.0, 'height': 0.5},
 {'id': 'SF-LIP', 'kind': 'lip', 'at': [[18.6, 10], [20, 14]], 'height': 0.3},
 {'id': 'SF-HOLE', 'kind': 'sky', 'core': list(SKY), 'rim': 0.5, 'note': 'ragged rim outside the plan core, core stays 4 x 4'}]
diffs += [
 {'id': 'D3', 'art': 'the heap sits nearer the camera than N01 (back-projects about 3 u west)', 'plan': 'N01 (12, 12)',
  'resolution': 'heap centred on N01: its bearing in the art matches N01 to 2 px, only the depth disagrees'},
 {'id': 'D4', 'art': 'a deep ledge along the north and north-east walls (about 6 u at plan scale)', 'plan': 'flat floor',
  'resolution': 'bench 2 u deep, 0.5 high (one step, walkable), from x 13 on the north wall round to the exit jamb'},
 {'id': 'D5', 'art': 'a raised sill, about 1 u, under the exit with a candle', 'plan': 'R01 leaves flush at z -60',
  'resolution': 'a 0.3 rubble lip, walkable; the candle moves to the north jamb'},
 {'id': 'D6', 'art': 'the roof reads low (5-6 u) with collapsed pockets, the hole larger and ragged', 'plan': 'roof 8, sky 4 x 4',
  'resolution': 'dome: 8 within 3 u of the hole, 7 to 6 u out, 6 at the walls; ragged rim 0.5 outside the 4 x 4 core'},
 {'id': 'D7', 'art': 'camera fit from six landmarks lands at roof height outside the room (RMS 19 px)', 'plan': 'eye-height camera at (5.5, 16)',
  'resolution': 'generated art is not metric; depths are taken from the plan, bearings and relative shape from the art'}]
marks = [{'id': 'C1', 'kind': 'candle', 'at': [17.9, 19.6]}, {'id': 'C2', 'kind': 'candle', 'at': [19.6, 14.4]},
         {'id': 'C3', 'kind': 'candle', 'at': [17.7, 4.5]}, {'id': 'F1', 'kind': 'fungus', 'at': [11.7, 4.6]},
         {'id': 'F2', 'kind': 'fungus', 'at': [9.0, 19.4]}, {'id': 'W1', 'kind': 'brass wire frame', 'at': [17.5, 19.9]},
         {'id': 'R1', 'kind': 'roots', 'at': [12, 12]}, {'id': 'H1', 'kind': 'doll husks (2)', 'at': [12.6, 11.4]}]

shape = {'room': 'Shard Fall', 'slice': 'S1', 'node': 'N01', 'envelope': [X0, Y0, X1, Y1], 'floor': Z, 'roof': ROOF, 'band': BAND,
         'roof_dome': [[3, 8], [6, 7], [99, 6]], 'outline': poly, 'features': features, 'marks': marks,
         'observed_arc': [round(vis0, 2), round(vis1, 2)], 'source': 'breakdown/plate01 (tools/breakdown/plate01_plan.py)'}
sp = os.path.join(AREA, 'paper', 'shapes.json'); allS = json.load(open(sp)) if os.path.exists(sp) else {}
allS['Shard Fall'] = shape; json.dump(allS, open(sp, 'w'), indent=1)
os.makedirs(os.path.join(OUT, 'Foundation/Plan'), exist_ok=True)
plan = {'plate': 1, 'feature': 'N01', 'name': 'Shard Fall', 'slice': 'S1', 'datum_FL': Z, 'roof': ROOF, 'envelope': [X0, Y0, X1, Y1],
        'sky': list(SKY), 'exit': {'link': 'R01', 'wall': 'east', 'y': list(EXIT), 'floor': Z},
        'schedule': [{'id': 'N01', 'text': 'A heap of shattered plates under the crazed hole the doll fell through, with gold seams in the walls.'}],
        'art_signal': [{'s': round(s, 2), 'rel_depth': round(d, 3)} for s, d in sig], 'median_ratio': round(med, 3),
        'differences': diffs, 'natural_shape': 'paper/shapes.json#Shard Fall'}
json.dump(plan, open(os.path.join(OUT, 'Foundation/Plan/plan.json'), 'w'), indent=1)
print(json.dumps({'outline_pts': len(poly), 'observed_arc': shape['observed_arc'], 'offset_range': [round(float(off.min()), 2), round(float(off.max()), 2)],
                  'observed_pct': round(float((status == 'observed').mean() * 100)), 'differences': len(diffs), 'median_ratio': med}))
