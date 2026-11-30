#!/usr/bin/env python3
"""Build the Area 2 3D map viewer (viewer/index.html) from slices/S1.md and slices/S2.md.

  python3 DarkCraft/area2/tools/viewer_build.py

Everything shown is derived from the plan: the map and elev blocks, the route table, and the sheet rows
(enemies, hazards, items, secrets). Floor heights follow the route table's station elevations along each
leg; rooms and side branches take the heights listed in OVR below (from the cross-sections and sheet 6).
1 map character = 5 units; x runs east, z runs south, y is elevation.
"""
import json, os, re
from collections import deque
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
COLS = 'ABCDEFGH'
WALK = set('.^=DoE$?>+N@xbBTOsrwH')
SOLID = set('#lgf')

# Route waypoints: (x, y, elev, station id or None). Stations match sheet 3; None = a turning point.
ROUTE = {
 'S1': [(5,25,-20,'R01'),(10,25,-21,'R02'),(11,29,-23,'R03'),(13,29,-24,None),(13,30,-26.5,'R04'),(15,30,-25.3,None),
        (15,29,-24,'R05'),(15,27,-25,'R06'),(13,24,-25,'R07'),(16,25,-26,'R08'),(18,25,-26,'R09'),(19,23,-27,'R10'),
        (18,21,-27,'R11'),(20,22,-28,'R12'),(24,21,-30,'R13'),(24,17,-30,'R14'),(24,14,-31,'R15'),(24,12,-31,'R16'),
        (21,10,-32,'R17'),(16,11,-32,'R18'),(12,11,-32,'R19'),(9,13,-34,'R20'),(8,7,-36,'R21'),(6,4,-36,'R22'),
        (6,2,-38,'R23'),(13,0,-45,'R24')],
 'S2': [(13,31,-45,None),(13,30,-45,'R01'),(13,26,-46,'R02'),(13,25,-46,'R03'),(9,24,-46,'R04'),(5,24,-48,'R05'),
        (5,21,-52,'R06'),(5,18,-50,'R07'),(5,16,-48,'R08'),(5,15,-48,'R09'),(5,13,-49,'R10'),(5,9,-52,'R11'),
        (8,9,-54,'R12'),(11,8,-54,'R13'),(14,9,-54,'R14'),(18,9,-50,'R15'),(20,9,-53,'R16'),(20,10,-55,None),(21,10,-56,'R17'),
        (21,7,-60,'R18'),(20,5,-60,'R19'),(22,3,-60,'R20'),(23,2,-60,'R21')]}
NAMES = {
 'S1': {'R01':'Rag Heap (wake)','R02':'Sorting Run','R03':'Sorting Troughs','R04':'Sub-Hollow','R05':'Ramp Out','R06':'Dark Steps',
        'R07':'Husk Gallery','R08':'Woven Curtain','R09':'Broken Ward-Line','R10':'Live Deadfall','R11':"Sorters' Rest",
        'R12':'Haulage Gallery','R13':'Buffer Bend','R14':'Woven Drop','R15':'Roof Peel','R16':'Batting Drift','R17':'Shaft Lip (glimpse)',
        'R18':'The Run','R19':'West Lip','R20':'Tally Steps','R21':'Tally Hall Veil','R22':'The Tallyman','R23':'Barricade Door','R24':'Stair to P1'},
 'S2': {'R01':'Lace Throat','R02':'Moving Shapes','R03':'Shrouded Bank','R04':'West Turn','R05':'Frass Dunes','R06':'Cocoon Gallery',
        'R07':'Spool Ramp',"R08":"Wardens' Line",'R09':'Wicket Gate','R10':"Wardens' Chapel",'R11':'North Turn','R12':'The Larder',
        'R13':'The Gullet',"R14":"Larder's End",'R15':'Frass Ridge (glimpse)','R16':'Stair Down','R17':'The Last Light','R18':'Lamp Hall Veil',
        'R19':'The Mothmother','R20':'Silk Veil','R21':'Moth Road Foot','R22':'The Moth Door'}}
POIS = {'S1': [(29,13,'Mother Darn','S1.Q02'),(21,19,'Payroom (secret)','S1.Q01'),(9,15,'Shortcut panel','S1.A06'),(25,17,'Woven ledge','S1.A04')],
        'S2': [(17,13,'Brother Lint','S2.Q02'),(14,17,'Encased Warden','S2.E12'),(8,13,'Undercroft way','S2.Q01'),(18,8,'Glimpse hole','S2.V01')]}
LADDERS = {'S1': [], 'S2': [(9,13,-58,-52),(16,15,-58,-54)]}
# (x0,y0,x1,y1, floor or None, roof above floor for first person)
OVR = {
 'S1': [(4,24,6,26,-20,4),(12,30,14,30,-26.5,2.6),(15,30,15,30,-25.3,2.6),(13,24,15,26,-25,3.5),(17,20,19,22,-27,3.5),(18,26,18,26,-26,2.6),
        (8,12,10,14,-34,3.5),(5,3,8,6,-36,10),(25,13,30,14,-31,3.5),(28,12,30,12,-31,3.5),(21,18,22,20,-28,2.6),(19,10,23,11,-32,5),
        (25,18,26,18,-34,6),(25,17,26,17,-28.5,4),(20,21,24,22,None,3.2)],
 'S2': [(4,20,6,22,-52,5),(4,16,6,16,-48,3.5),(4,19,4,19,-50.5,3),(6,18,6,18,-50,3),(4,12,6,14,-49,4),(7,13,8,13,-49,3),(9,13,9,13,-52,3),
        (9,14,9,17,-58,3),(10,17,12,17,-58,3),(13,16,16,19,-58,6),(16,15,16,15,-58,3),(16,12,18,14,-54,4),(17,11,17,11,-52,3),
        (8,8,13,10,-54,6),(16,10,18,10,-50.5,4),(20,10,22,11,-56,3.5),(18,3,21,6,-60,14),(4,27,5,27,-63,5)]}
PITS = {'S1': {'_': -75}, 'S2': {'_': -63}}
CHIMNEY = {'S2': {'cells': (23,1,26,4), 'cx': 125, 'cz': 15, 'rin': 7.5, 'rout': 10, 'wall': 12.5, 'y0': -60, 'y1': 0, 'turns': 5.25, 'a0': 3.14159265}}


def blocks(t, tag): return re.findall(r'```' + tag + r'\n(.*?)```', t, re.S)


def sq(x, y): return f'{COLS[x // 4]}{y // 4 + 1}'


def clean(s): return re.sub(r'\*\*|`', '', s).strip()


def tables(t):
    rows, head = [], None
    lines = t.split('\n')
    for i, l in enumerate(lines):
        if not l.startswith('|'): head = None; continue
        cells = [c.strip() for c in l.strip().strip('|').split('|')]
        if i + 1 < len(lines) and re.match(r'^\|[-| ]+\|$', lines[i + 1].strip()): head = cells; continue
        if re.match(r'^[-| ]+$', l.strip('|').strip()) or not head: continue
        rows.append((head, cells))
    return rows


def bfs_path(g, a, b):
    q = deque([a]); prev = {a: None}
    while q:
        c = q.popleft()
        if c == b: break
        for dx, dy in ((1,0),(-1,0),(0,1),(0,-1)):
            n = (c[0] + dx, c[1] + dy)
            if 0 <= n[0] < 32 and 0 <= n[1] < 32 and n not in prev and g[n[1]][n[0]] in WALK:
                prev[n] = c; q.append(n)
    p, c = [], b
    while c is not None: p.append(c); c = prev[c]
    return p[::-1]


def build(s):
    t = open(os.path.join(ROOT, 'slices', s + '.md'), encoding='utf-8').read()
    g = blocks(t, 'map')[0].rstrip('\n').split('\n')
    ev = [[float(v) for v in r.split()] for r in blocks(t, 'elev')[0].strip().split('\n')]
    ch = CHIMNEY.get(s)
    inchim = lambda x, y: ch and ch['cells'][0] <= x <= ch['cells'][2] and ch['cells'][1] <= y <= ch['cells'][3]
    H = [[None] * 32 for _ in range(32)]; R = [[3.0] * 32 for _ in range(32)]; fixed = set()
    # route heights, leg by leg
    rc, legs, maxstep, steps = [], [], 0.0, []
    W = ROUTE[s]
    for i in range(1, len(W)):
        a, b = W[i - 1], W[i]
        p = bfs_path(g, (a[0], a[1]), (b[0], b[1])); n = max(1, len(p) - 1)
        for k, c in enumerate(p if i == 1 else p[1:]):
            kk = k if i == 1 else k + 1
            h = a[2] + (b[2] - a[2]) * kk / n
            rc.append((c[0], c[1], round(h, 2)))
    for x, y, h in rc:
        if H[y][x] is None: H[y][x] = h
    for j in range(1, len(rc)):  # where the route doubles back over a cell, it walks on that cell's floor
        x, y, _ = rc[j]; rc[j] = (x, y, H[y][x])
    rc[0] = (rc[0][0], rc[0][1], H[rc[0][1]][rc[0][0]])
    for j in range(1, len(rc)):
        d = abs(rc[j][2] - rc[j - 1][2]); steps.append(d)
    # overrides (rooms, side branches)
    for x0, y0, x1, y1, h, roof in OVR[s]:
        for y in range(y0, y1 + 1):
            for x in range(x0, x1 + 1):
                if g[y][x] in WALK or g[y][x] == '_':
                    if h is not None and (x, y) not in {(c[0], c[1]) for c in rc}: H[y][x] = h; fixed.add((x, y))
                    R[y][x] = roof
    # pits
    for y in range(32):
        for x in range(32):
            if g[y][x] == '_' and not inchim(x, y) and H[y][x] is None: H[y][x] = PITS[s]['_']
    # S2 dunes: a slope down to the west and south, under the route
    if s == 'S2':
        for y in range(23, 28):
            for x in range(4, 8):
                if g[y][x] in WALK and H[y][x] is None: H[y][x] = round(-47 - (7 - x) * 1.0 - (y - 23) * 0.5, 2)
                R[y][x] = 5
    # every other walkable cell: the height of the nearest known cell (no stepping through ladders)
    q = deque((x, y) for y in range(32) for x in range(32) if H[y][x] is not None and g[y][x] in WALK)
    while q:
        x, y = q.popleft()
        for dx, dy in ((1,0),(-1,0),(0,1),(0,-1)):
            nx, ny = x + dx, y + dy
            if 0 <= nx < 32 and 0 <= ny < 32 and H[ny][nx] is None and g[ny][nx] in WALK and not inchim(nx, ny) and g[y][x] != 'H':
                H[ny][nx] = H[y][x]; R[ny][nx] = R[y][x]; q.append((nx, ny))
    if ch:
        for y in range(ch['cells'][1], ch['cells'][3] + 1):
            for x in range(ch['cells'][0], ch['cells'][2] + 1): H[y][x] = None
    # bridge cells: shaft roof 12 above the deck
    for y in range(32):
        for x in range(32):
            if g[y][x] in '=_' and s == 'S1' and 13 <= x <= 18 and 9 <= y <= 14: R[y][x] = 12 if g[y][x] == '=' else 55
    route = [[c[0] * 5 + 2.5, c[1] * 5 + 2.5, c[2]] for c in rc]
    if ch:  # the Moth Road spiral, then the Moth Door
        import math
        r = (ch['rin'] + ch['rout']) / 2; N = 220
        for k in range(N + 1):
            u = k / N; a = ch['a0'] + u * ch['turns'] * 2 * math.pi
            route.append([round(ch['cx'] + r * math.cos(a), 2), round(ch['cz'] + r * math.sin(a), 2), round(ch['y0'] + u * (ch['y1'] - ch['y0']), 2)])
        route.append([ch['cx'], ch['cz'] - 13.5, 0.0])
    # sheet rows
    ent, rrows = [], {}
    etname = {}
    for head, cells in tables(t):
        m = re.match(rf'^\*?\*?({s}\.(ET|[A-Z])(\d+))', cells[0])
        if not m: continue
        iid = m.group(1)
        if m.group(2) == 'ET': etname[iid] = re.sub(r'\s*\(.*', '', cells[1]); continue
        sqcols = [i for i, h in enumerate(head) if 'square' in h.lower()]
        sqs = sorted({q for i in sqcols if i < len(cells) for q in re.findall(r'[A-H][1-8]\b', cells[i])})
        if m.group(2) == 'R':
            rrows[iid.split('.')[1]] = {'sq': cells[1], 'elev': cells[2], 'what': clean(cells[3]), 'beat': cells[4], 'cum': cells[6]}
            continue
        body = [clean(c) for i, c in enumerate(cells[1:], 1) if i not in sqcols]
        ent.append({'id': iid, 'kind': m.group(2), 'sq': sqs, 'text': ' · '.join(b for b in body if b)})
    for e in ent:
        if e['kind'] == 'E':
            e['text'] = re.sub(rf'{s}\.ET\d+', lambda mm: etname.get(mm.group(0), mm.group(0)), e['text'])
    want = {'E': 'E', 'T': 'H', '$': 'I', '?': 'Q', 'g': 'A'}
    marks = []
    for y in range(32):
        for x in range(32):
            c = g[y][x]
            if c in 'ET$?+N@>Omg':
                q = sq(x, y); es = [e for e in ent if e['kind'] == want.get(c) and q in e['sq']]
                h = H[y][x]
                if h is None:  # wall-set features take the floor in front of them
                    nb = [H[y + dy][x + dx] for dx, dy in ((1,0),(-1,0),(0,1),(0,-1)) if 0 <= x + dx < 32 and 0 <= y + dy < 32 and H[y + dy][x + dx] is not None]
                    h = max(nb) if nb else (0.0 if c == 'm' else -50)
                if c == 'm': h = 0.0
                marks.append({'ch': c, 'x': x * 5 + 2.5, 'z': y * 5 + 2.5, 'y': h, 'sq': q, 'e': [[e['id'], e['text'][:300]] for e in es]})
    st = []
    wi = 0
    for x, y, e, sid in W:
        if sid: st.append({'id': sid, 'name': NAMES[s][sid], 'x': x * 5 + 2.5, 'z': y * 5 + 2.5, 'y': e, **rrows.get(sid, {})})
    if ch:
        st.append({'id': 'R22', 'name': NAMES[s]['R22'], 'x': ch['cx'], 'z': ch['cz'] - 13.5, 'y': 0.0, **rrows.get('R22', {})})
    pois = []
    for x, y, name, iid in POIS[s]:
        e = next((e for e in ent if e['id'] == iid), None)
        pois.append({'name': name, 'x': x * 5 + 2.5, 'z': y * 5 + 2.5, 'y': H[y][x] if H[y][x] is not None else -50, 'id': iid, 'text': (e['text'][:300] if e else '')})
    big = [d for d in steps if d > 1.6]
    return {'grid': g, 'h': H, 'roof': R, 'route': route, 'stations': st, 'marks': marks, 'pois': pois,
            'ladders': [{'x': x * 5 + 2.5, 'z': y * 5 + 2.5, 'y0': a, 'y1': b} for x, y, a, b in LADDERS[s]],
            'chimney': ch and {k: v for k, v in ch.items() if k != 'cells'}, 'chimcells': ch and ch['cells'],
            'stats': {'route_cells': len(rc), 'max_step': round(max(steps), 2), 'big_steps': len(big),
                      'max_step_ex_fall': round(max(d for d in steps if d < 2.4), 2)}}


if __name__ == '__main__':
    data = {'slices': {s: build(s) for s in ('S1', 'S2')}, 'offset': {'S1': [0, 0], 'S2': [0, -160]}}
    tpl = open(os.path.join(ROOT, 'viewer', 'template.html'), encoding='utf-8').read()
    out = tpl.replace('/*DATA*/null', json.dumps(data, separators=(',', ':')))
    open(os.path.join(ROOT, 'viewer', 'index.html'), 'w', encoding='utf-8').write(out)
    for s, d in data['slices'].items():
        print(s, d['stats'], 'stations', len(d['stations']), 'marks', len(d['marks']), 'route pts', len(d['route']))
    print('bytes', len(json.dumps(data, separators=(',', ':'))))
