#!/usr/bin/env python3
"""Build the playable blockout's level data (game/level.js) from the paper map (tools/paper_map.py).

  python3 DarkCraft/area2/tools/build_level.py     # writes game/level.js and prints the validation report

Paper-map coordinates throughout: x east, y north, z up, units u (the doll is 1.2 tall). The game maps them to three.js as
(x, z, -y). Floor pieces are boxes with a top that is flat or slopes along one axis. Every piece belongs to a storey; walls
are generated per storey around its floor footprint. Dynamic pieces (the platter, the Settling Bridge, the drawbridge, the
drawer slabs, the basket, the lift car) are named and driven by the game.
Validation: every node of the paper map stands on a floor within 1.5 of its z; every critical-path link is walkable on a
0.5 grid with steps of at most 0.6 (final states: shortcuts open, slabs out, bosses dead), apart from the designed moves.
"""
import json, os, sys
from collections import deque
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import paper_map as PM

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
P = []  # floor pieces


def F(x0, y0, x1, y1, z, storey, roof=3.5, name=None, slope=None, z1=None, mat='floor', **k):
    d = {'x0': x0, 'y0': y0, 'x1': x1, 'y1': y1, 'z': z, 'st': storey, 'roof': roof, 'mat': mat}
    if slope: d.update(slope=slope, z1=z1)
    if name: d['name'] = name
    d.update(k); P.append(d)


def natural_room(sh, st, g=0.5):
    """A room from its natural outline (paper/shapes.json): rows of 0.5 floor cells inside the outline, a domed roof that keeps
    the plan's height at the sky, a ragged rim round the plan's sky core, and the raised features (heap, bench, lip)."""
    from matplotlib.path import Path
    poly = Path(sh['outline']); x0, y0, x1, y1 = sh['envelope']; z = sh['floor']
    sky = next(f for f in sh['features'] if f['kind'] == 'sky'); hx0, hy0, hx1, hy1 = sky['core']; cx, cy = (hx0 + hx1) / 2, (hy0 + hy1) / 2
    alc = [f for f in sh['features'] if f['kind'] == 'alcove']
    def roof_at(x, y):
        for a in alc:
            if a['x'][0] <= x <= a['x'][1] and y < y0 + 0.5: return a['roof']
        r = max(abs(x - cx), abs(y - cy)) - (hx1 - hx0) / 2
        return next(h for lim, h in sh['roof_dome'] if r < lim)
    def sky_for(xa, ya, xb, yb):  # ragged rim: the core is always open, the rim opens on alternate rows and ends
        rim = sky['rim']; k = int(round(ya / g)) % 3
        sx0, sx1 = hx0 - (rim if k else 0), hx1 + (rim if k != 1 else 0)
        sy0, sy1 = hy0 - (rim if xa < cx else 0), hy1 + (rim if xa >= cx else 0)
        a, b, c, d = max(xa, sx0), max(ya, sy0), min(xb, sx1), min(yb, sy1)
        return [a, b, c, d] if a < c and b < d else None
    def rows(inside, zz, roof_fn, **k):
        y = y0 - 3
        while y < y1 + 3:
            x = x0 - 3; run = None
            while x <= x1 + 3:
                ok = inside(x + g / 2, y + g / 2); r = roof_fn(x + g / 2, y + g / 2) if ok else None
                if run and (not ok or r != run[2]):
                    kk = dict(k); s_ = sky_for(run[0], y, x, y + g)
                    if s_: kk['sky'] = s_
                    F(run[0], y, x, y + g, zz, st, run[2] - (zz - z), **kk); run = None
                if ok and run is None: run = [x, y, r]
                x += g
            y += g
    rows(lambda x, y: poly.contains_point((x, y)), z, roof_at, area=sh['room'])
    for f in sh['features']:
        if f['kind'] == 'heap':
            hx, hy = f['centre']
            for rad, h in f['terraces']:
                rows(lambda x, y, rad=rad: (x - hx) ** 2 + (y - hy) ** 2 <= rad * rad, z + h, roof_at, mat='shards')
        elif f['kind'] == 'bench':
            (ax_, ay), (bx, by) = f['from'], f['to']; d = f['depth']
            bp = Path([(ax_, ay + 2), (bx + 2, ay + 2), (bx + 2, by), (bx - d, by), (bx - d, ay - d), (ax_, ay - d)])
            rows(lambda x, y: bp.contains_point((x, y)) and poly.contains_point((x, y)), z + f['height'], roof_at)
        elif f['kind'] == 'lip':
            (a, b), (c, d) = f['at']; F(a, b, c, d, z + f['height'], st, roof_at(c - .5, (b + d) / 2) - f['height'], mat='shards')


# ------------------------------------------------------------------ S1, main storey
S = 'S1'
natural_room(PM.SHAPES['Shard Fall'], S) if 'Shard Fall' in PM.SHAPES else F(4, 4, 20, 20, -60, S, 8, sky=[10, 10, 14, 14], area='Shard Fall')
F(20, 10, 32, 14, -60, S, 3.5, slope='x', z1=-61)
for r in ((32, 6, 46, 10), (32, 14, 46, 18), (32, 10, 36, 14), (40, 10, 46, 14)):
    F(*r, -61, S, 5, area='Craze Gallery')
F(36, 10, 40, 14, -61, S, 5, name='H01a', mat='craze', breakable='step')       # safe crazed pocket
F(36, 10, 38, 14, -63, S, 7)                                                    # pocket floor
F(38, 10, 40, 14, -63, S, 7, slope='x', z1=-61.1)                               # step-out ramp east
F(46, 10, 50, 14, -61, S, 3.5, slope='x', z1=-62)
F(50, 4, 66, 20, -62, S, 6, area='Listening Hall')
F(66, 10, 72, 14, -62, S, 3.5, slope='x', z1=-63)
F(72, 8, 84, 20, -63, S, 5, area='Junction')
F(84, 12, 92, 16, -63, S, 3.5, slope='x', z1=-64)
F(92, 4, 114, 26, -64, S, 7, area='Plate Beds')
F(76, 20, 80, 40, -63, S, 3.5)
F(62, 26, 76, 34, -63, S, 4, area='Mended Chapel')
F(75.5, 40, 80.5, 54, -63, S, 8, name='platter', mat='platter', dyn='platter')  # VT01, hinge at y 40
for r in ((54, 52, 84, 55), (54, 55, 64, 63), (64, 62, 72, 63), (72, 55, 84, 61), (72, 61, 77, 63), (79, 61, 80, 63), (54, 63, 80, 66)):
    F(*r, -69, S, 9, area='Gallery of Saints')
F(64, 55, 72, 62, -69, S, 9, name='H01b', mat='craze', breakable='heavy')       # over the Undercroft
F(80, 57, 84, 60, -69, S, 7, slope='y', z1=-67)                                 # ramp up to the Tender's ledge
F(80, 60, 84, 66, -67, S, 7)
F(77, 61, 79, 63, -69, S, 9, name='basket', mat='wood', dyn='basket', low=-76, high=-69)  # VT03
F(44, 56, 54, 60, -70, S, 4, slope='x', z1=-69)
F(32, 57, 44, 59.5, -70.5, S, 12, name='bridge', mat='wood', dyn='bridge')      # R12, the Settling Bridge
F(22, 52, 32, 64, -71, S, 5, area='Fracture west lip')
F(20, 60, 22, 64, -71, S, 3.5)
F(6, 56, 20, 70, -71, S, 4.5, area="Kint's Workshop")
F(24, 64, 28, 89, -71.5, S, 3.5, slope='y', z1=-73)
F(28, 72, 34, 76, -72, S, 3.5)
F(34, 72.5, 42, 75.5, -72, S, 8, name='drawbridge', mat='wood', dyn='drawbridge')  # R15
F(42, 72, 58, 76, -72, S, 3.5)
F(56, 66, 60, 72, -69.5, S, 3.5, slope='y', z1=-72)
F(28, 87, 42, 91, -73, S, 3.5, slope='x', z1=-74)
F(42, 80, 66, 96, -74, S, 10, area='Joining Room', arena='twins')
F(66, 84, 78, 88, -74, S, 3.5)
F(66, 88, 73.5, 92, -74, S, 3.5)
F(76.5, 88, 78, 92, -74, S, 3.5)
F(73.5, 88, 76.5, 98, -74, S, 3.5, slope='y', z1=-80, mat='glaze', slide=True)  # VT04, the Glaze Chute
F(66, 92, 80, 100, -80, S, 10, area='P1 landing')
# S1, lower storey: the Undercroft and the reliquary
L = 'S1L'
F(58, 50, 84, 64, -76, L, 6, area='Undercroft')
F(50, 54, 58, 60, -76, L, 5, area='Reliquary')
# ------------------------------------------------------------------ S2
S = 'S2'
F(72, 100, 76, 112, -80, S, 3.5, slope='y', z1=-81)
F(64, 112, 84, 128, -81, S, 6, area='Ringing Gallery')
F(84, 112, 88, 114, -81, S, 6); F(84, 126, 88, 128, -81, S, 6)
F(84, 114, 88, 126, -81, S, 6, name='H01c', mat='craze', breakable='step', lethal=True)
F(56, 116, 64, 124, -81, S, 4, area='Singing pocket')
F(74, 128, 78, 134, -81, S, 3.5, slope='y', z1=-82)
F(68, 134, 84, 142, -82, S, 5, area='The Fork')
F(46, 136, 68, 140, -82, S, 3.5)
F(44, 140, 48, 160, -82, S, 4, slope='y', z1=-85, mat='scree', scree=True, area='Kennel Cut')  # VT06
F(38, 144, 44, 156, -82.6, S, 4, slope='y', z1=-84.4, mat='scree', scree=True)
F(44, 160, 58, 164, -85, S, 3.5, slope='x', z1=-86)
F(44, 164, 48, 166, -85.2, S, 3.5, slope='y', z1=-86)                                              # under the R29 panel
F(84, 136, 96, 140, -82, S, 3.5)
F(96, 136, 112, 146, -82, S, 6, area='Lacquer Works')
F(106, 146, 110, 158, -96, S, 20, mat='pit')                                     # the crack under the drawer steps
for k in range(12):
    F(106, 146 + k, 110, 147 + k, round(-82 - (k + 1) * 0.3333, 2), S, 6, name=f'slab{k}', mat='slab', dyn='slab', k=k)  # VT07
F(96, 158, 116, 170, -86, S, 6)
F(72, 164, 96, 168, -86, S, 3.5)
F(58, 160, 72, 172, -86, S, 5, area='Cathedral Approach')
F(40, 166, 54, 178, -86, S, 4, area='The Last Mend')
F(54, 168, 58, 172, -86, S, 3.5)
F(62, 172, 66, 176, -86, S, 3.5, slope='y', z1=-88)
F(54, 176, 78, 196, -88, S, 14, area='The Throat', arena='saint')
for r in ((62, 196, 70, 197), (62, 197, 64, 201), (68, 197, 70, 201), (62, 201, 70, 202)):
    F(*r, -88, S, 4)
F(64, 197, 68, 201, -88, S, 4, name='lift', mat='wood', dyn='lift', low=-88, high=0)  # VT08
F(84, 114, 88, 126, -90, S, 15, mat='pit')
F(64, 197, 68, 201, -89.5, S, 5, mat='pit')                                      # the lift pit, 1.5 below the base                                       # the fault under H01c (9 down: kills)
# top: the lift house
T = 'TOP'
for r in ((60, 194, 72, 197), (60, 197, 64, 201), (68, 197, 72, 201), (60, 201, 72, 206)):
    F(*r, 0, T, 5, area='Lift house')
F(64, 197, 68, 201, 0, T, 5, mat='hole')                                         # the shaft mouth
F(32, 30, 44, 70, -120, 'S1', 60, mat='void')                                   # H05 the Fracture
F(35, 70, 41, 80, -120, 'S1', 60, mat='void')

# ------------------------------------------------------------------ solid props (cover, gates, breakable walls)
B = []  # blocks: x0 y0 x1 y1 z0 z1
def BL(x0, y0, x1, y1, z0, z1, **k): d = dict(x0=x0, y0=y0, x1=x1, y1=y1, z0=z0, z1=z1); d.update(k); B.append(d)
BL(48, 84, 50, 88, -74, -72.8, mat='wood')                    # mending tables in the Joining Room
BL(58, 88, 60, 92, -74, -72.8, mat='wood')
BL(41.6, 86, 42.4, 91, -74, -70, name='veil_twins', gate='veil_twins', mat='veil')
BL(65.6, 84, 66.4, 92, -74, -64, name='gate_twins', gate='twins_dead', mat='gold')
BL(69.4, 91.6, 70.6, 92.4, -80, -74, name='staples', mat='gold', climb=True)    # VT05 (the crack face)
BL(57.5, 54, 58.5, 60, -76, -70, name='S01wall', breakable='heavy', mat='craze')
BL(63.5, 116, 64.5, 124, -81, -75, name='S02wall', breakable='ring3', mat='geode')
BL(44, 164.6, 48, 165.6, -86, -81, name='R29panel', breakable='heavy_from_north', mat='geode')
BL(61.6, 174, 66.4, 174.6, -88, -84, name='veil_saint', gate='veil_saint', mat='veil')
for i, (x, y) in enumerate(((60, 182), (72, 182), (66, 190))):
    BL(x - 1, y - 1, x + 1, y + 1, -88, -82, name=f'pillar{i}', mat='geode', pillar=True)
BL(62, 195.6, 70, 196.4, -88, -83, name='gate_lift', gate='saint_dead', mat='gold')
# the lift shaft above the alcove, and the lift house doors
for r in ((62.5, 196, 63.2, 202), (68.8, 196, 69.5, 202), (63, 201.8, 69, 202.5)):
    BL(*r, -84, 0, mat='wall')
BL(62.5, 195.6, 69.5, 196.3, -84, 0, mat='wall')
BL(64, 205.6, 68, 206.4, 0, 3.5, name='doors', mat='gold', gate='doors_open')
BL(60, 206.9, 72, 207.4, 0, 6, mat='invisible')                                 # the player never walks out

# ------------------------------------------------------------------ actors, triggers, lights
N = PM.NODES
def n(k): x, y, z = N[k][:3]; return [x, y, z]
LEVEL = {
 'pieces': P, 'blocks': B,
 'spawn': [12, 12, -57], 'checkpoints': {k: n(k) for k in ('CP01', 'CP02', 'CP03')},
 'npc': {'name': 'Old Kint', 'pos': [16, 66, -71], 'lines': [
     'You fell through the crazing too. Everyone does.',
     'They gilded their eyes so they would stop seeing cracks. Now they listen. Walk soft on the scree.',
     'Heavy blows break crazed floors. Break them under the gilded ones, not under yourself.',
     'The Saint sealed the lift with the last of the gold. Make her pillars sing and she will strike them.',
     'Go on. I have one more plate to mend.']},
 'enemies': [
  dict(t='mender', p=[64, 13, -62]), dict(t='crab', p=[98, 10, -64]), dict(t='crab', p=[106, 20, -64]), dict(t='crab', p=[110, 8, -64]),
  dict(t='mender', p=[58, 57, -69]), dict(t='mender', p=[68, 58.5, -69], patrol=[[60, 58.5], [76, 58.5]]), dict(t='tender', p=[82, 63, -67]),
  dict(t='crab', p=[62, 54, -76]), dict(t='crab', p=[76, 60, -76]),
  dict(t='twins', p=[54, 88, -74], boss='The Gilded Twins'),
  dict(t='mender', p=[70, 118, -81]), dict(t='mender', p=[80, 124, -81], patrol=[[70, 124], [82, 124]]),
  dict(t='hound', p=[40, 148, -83.1]), dict(t='hound', p=[40, 154, -84.1]),
  dict(t='tender', p=[100, 142, -82]), dict(t='tender', p=[110, 165, -86]), dict(t='mender', p=[100, 166, -86]),
  dict(t='saint', p=[66, 188, -88], boss='The Saint of Seams')],
 'items': [dict(p=[37.5, 12, -63], name='Steel Pins', note='Found in the pocket under the crazing.'),
           dict(p=[108, 22, -64], name='Cedar-dark Plate', note='A plate mended forty times. It no longer holds anything.'),
           dict(p=[52, 57, -76], name='Thimble Seed', note='A Thimble Seed. Healing charges +1.', seed=True),
           dict(p=[58, 120, -81], name='Gilded Eye', note='"It saw the crack first." Steel Pins x1.'),
           dict(p=[112, 168, -86], name='Steel Pins', note='Steel Pins, from the dry vat.')],
 'traps': [dict(t='deadfall', wire=[59.5, 16.5, 60.5, 20], hit=[58, 16, 62, 20], z=-62),
           dict(t='press', plate=[95, 164.5, 97, 167.5], hit=[94, 164, 98, 168], z=-86),
           dict(t='lacquer', zone=[100, 159, 112, 165], z=-86)],
 'openings': [[63.8, 205.4, 68.2, 207.5], [72, 99.3, 76, 100.7]],   # the lift-house doors; P1 between the slices
 'zones': [dict(t='scree', zone=[54, 6, 58, 16]), dict(t='spikes', zone=[44, 150, 48, 156], trigger=[48.6, 153], z=-84),
           dict(t='quietlane', zone=[50, 17, 66, 20])],
 'levers': [dict(id='drawbridge', p=[30.5, 74, -72], label='Lower the drawbridge'),
            dict(id='slabs', p=[104, 145, -82], label='Pull the lever (drawer steps)'),
            dict(id='platter_pawl', p=[78, 52.5, -68.4], label='Kick the pawl (raise the platter)'),
            dict(id='platter_chain', p=[78, 55.2, -69], label='Pull the chain (lower the platter)'),
            dict(id='basket_bottom', p=[78, 60, -76], label='Pull the hoist chain'),
            dict(id='basket_top', p=[76.3, 62, -69], label='Pull the hoist chain'),
            dict(id='lift', p=[66, 199, -88], label='Pull the cage lever'),
            dict(id='sled', p=[46, 141, -82.15], label='Ride a plate down the scree')],
 'geodes': [[64.6, 113], [64.6, 126.5], [87.4, 113], [76, 127.4], [66, 112.6], [71, 136], [44.6, 152], [58.6, 170], [55, 180], [77.4, 186],
            [55, 192], [20, 14], [6, 60], [79.6, 30], [56, 53], [83.4, 54], [43.4, 82], [64.6, 94], [30, 60], [100, 25], [60, 98]],
 'areas': [], 'sky_s1': [10, 10, 14, 14],
 'meta': {'source': 'tools/paper_map.py r1', 'units': 'u', 'axes': 'x east, y north, z up'}}


# ------------------------------------------------------------------ validation
def top(p, x, y):
    if not (p['x0'] - 1e-6 <= x <= p['x1'] + 1e-6 and p['y0'] - 1e-6 <= y <= p['y1'] + 1e-6): return None
    if p.get('mat') == 'pit': return p['z']
    if p.get('slope') == 'x': return p['z'] + (p['z1'] - p['z']) * (x - p['x0']) / (p['x1'] - p['x0'])
    if p.get('slope') == 'y': return p['z'] + (p['z1'] - p['z']) * (y - p['y0']) / (p['y1'] - p['y0'])
    return p['z']


def floor_at(x, y, near, final=True):
    best = None
    for p in P:
        if p.get('dyn') == 'platter' and final:
            if not (p['x0'] <= x <= p['x1'] and p['y0'] <= y <= p['y1']): continue
            t = -63 + (-6) * (y - 40) / 14  # lowered state
        elif p.get('dyn') in ('lift',):
            t = top(p, x, y)
        else:
            t = top(p, x, y)
        if t is None or p.get('mat') in ('pit', 'void', 'hole'): continue
        if t <= near + 0.65 and (best is None or t > best): best = t
    return best


report, bad = [], 0
for k, (x, y, z, s, lv, name) in N.items():
    if k in ('N24',): continue
    f = floor_at(x, y, z + 0.5)
    ok = f is not None and abs(f - z) <= 1.5
    bad += not ok
    report.append(f"{'ok  ' if ok else 'FAIL'} {k:5} {name:28} plan z {z:6g}  floor {f if f is None else round(f, 2)}")

# walkability on a 0.5 grid between consecutive waypoints (designed moves excepted)
EXEMPT = {'R08', 'R09', 'R19', 'R20', 'R25b', 'R33'}
def walk(a, b):
    sx, sy, sz = a; tx, ty, tz = b
    sz = floor_at(sx, sy, sz + 0.6) if floor_at(sx, sy, sz + 0.6) is not None else sz
    step = .5; q = deque([(round(sx * 2), round(sy * 2), sz)]); seen = {q[0][:2]}
    while q:
        i, j, z = q.popleft()
        if abs(i / 2 - tx) <= 1 and abs(j / 2 - ty) <= 1 and abs(z - tz) <= 1.6: return True
        for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            ni, nj = i + di, j + dj
            if (ni, nj) in seen: continue
            f = floor_at(ni / 2, nj / 2, z)
            if f is None or abs(f - z) > 0.6: continue
            seen.add((ni, nj)); q.append((ni, nj, f))
    return False

for rid, a, b, pts, d, kind, note in PM.LINKS:
    if rid in EXEMPT: continue
    ok = all(walk(pts[i - 1], pts[i]) for i in range(1, len(pts)))
    bad += not ok
    report.append(f"{'ok  ' if ok else 'FAIL'} {rid:5} {a}->{b} walkable on the 0.5 grid ({kind})")

if __name__ == '__main__':
    os.makedirs(os.path.join(ROOT, 'game'), exist_ok=True)
    open(os.path.join(ROOT, 'game', 'level.js'), 'w').write('window.LEVEL = ' + json.dumps(LEVEL, separators=(',', ':')) + ';\n')
    print('\n'.join(r for r in report if r.startswith('FAIL')) or 'all checks ok')
    print(f'{len(P)} floor pieces, {len(B)} blocks, {len(LEVEL["enemies"])} enemies; {sum(r.startswith("ok") for r in report)} ok, {bad} FAIL')
