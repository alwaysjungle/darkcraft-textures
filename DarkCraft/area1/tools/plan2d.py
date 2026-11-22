#!/usr/bin/env python3
"""Detailed 2D level plans drawn from the round-5 plan (the user's reference), for the level-design team.

  python3 tools/plan2d.py PLAN.md [--slice S1] [--out DIR]

Per slice: Sx_plan.png (plan sheet) and Sx_key.png (callout key + cross-sections).
Per named place (plates/plates_src.py): places/NN_<slice>_<name>.png (detail sheet).
Everything is drawn from the plan text: the ```map, ```elev, the route, structure, hazard, enemy,
item, secret, vista, dressing and pin-cushion tables, and the cross-sections. Nothing is invented.
"""
import os, re, sys, json, textwrap
from collections import deque
from PIL import Image, ImageDraw, ImageFont

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FT = '/usr/share/fonts/truetype/dejavu/'
def font(sz, bold=False, mono=False):
    n = 'DejaVuSansMono.ttf' if mono else ('DejaVuSans-Bold.ttf' if bold else 'DejaVuSans.ttf')
    return ImageFont.truetype(FT + n, sz)

SL = {'S1': ('The Wake', 12, 10), 'S2': ('The Web Warren', 8, 20), 'S3': ('The Glow-Water Caves', 8, 20),
      'S4': ('The Needle Keep Shaft', 8, 20), 'S5': ('The Sunken Belfry', 8, 20), 'S6': ('The Lift and the Reveal', 8, 10)}
COLS = 'ABCDEFGHIJKL'
SQ_RE = r'[A-L](?:1[0-2]|[1-9])'
BASE = {'.': 'walkable ground', '#': 'solid rock', '_': 'drop / chasm', '~': 'water / liquid', '=': 'bridge / boardwalk',
        '^': 'stairs / ramp', 'H': 'ladder / lift shaft', 'D': 'door / gate', 'o': 'building interior', 'E': 'enemy',
        'T': 'trap / hazard', '$': 'item', '?': 'secret / hidden path', '>': 'port', 'x': 'lift landing / lift house',
        '@': 'wake point', '+': 'pin cushion (rest)', 'N': 'friendly NPC', 'b': 'elite / mini-boss arena',
        'B': 'area boss arena', 'L': 'landmark footprint', 'O': 'side area entrance'}
TYPE = {'R': 'Route beats', 'A': 'Structures and landmarks', 'Q': 'Secrets and side routes', 'V': 'Sightlines and vistas',
        'E': 'Enemy placements', 'I': 'Items', 'H': 'Hazards and traps', 'D': 'Dressing and story'}
TCOL = {'A': (255, 214, 64), 'Q': (196, 120, 255), 'V': (120, 220, 255), 'E': (255, 70, 70), 'I': (255, 200, 40),
        'H': (255, 140, 30), 'D': (200, 200, 200), 'R': (255, 60, 60)}
OVR = {'S4': {'L': 'castle 187 (the Needle Keep) footprint; its levels stack, see sections'}}
PORTS = {'S1': [('P1', 'F1', -580, 'out to S2')], 'S2': [('P1', 'D8', -580, 'in from S1'), ('P2', 'H4', -540, 'out to S3')], 'S3': [('P2', 'A4', -540, 'in from S2'), ('P3', 'E1', -500, 'out to S4')], 'S4': [('P3', 'D8', -500, 'in from S3'), ('P4', 'E1', -380, 'out to S5')], 'S5': [('P4', 'D8', -380, 'in from S4'), ('P5', 'D1', -360, 'out to S6')], 'S6': [('P5', 'D8', -360, 'in from S5')]}
BG, INK, SOLID = (24, 24, 26), (232, 232, 232), (52, 52, 56)


# ---------------------------------------------------------------- parsing
def sections(t):
    out = {}
    for m in re.finditer(r'^### (\d+)\.(S\d) .*?\n(.*?)(?=^### |^## |\Z)', t, re.S | re.M):
        out[(int(m.group(1)), m.group(2))] = m.group(3)
    return out

def clean(x):
    return re.sub(r'\s+', ' ', x.replace('**', '').replace('`', '')).strip()

def rows(txt, s):
    """Table rows whose first cell carries a plan id of this slice."""
    out = []
    for line in txt.split('\n'):
        if not line.startswith('|'): continue
        cells = [c.strip() for c in line.strip().strip('|').split('|')]
        m = re.match(rf'\**({s}\.[A-Z]+\d+)\**(.*)$', cells[0])
        if not m: continue
        cid = m.group(1); extra = clean(m.group(2))
        sq, el, rest = [], None, []
        for c in cells[1:]:
            cc = clean(c)
            if not sq and re.match(rf'^({SQ_RE})(\s*(,|/|-|and|to)\s*{SQ_RE})*(\s*\(.*\))?$', cc):
                sq = re.findall(SQ_RE, cc.split('(')[0]); continue
            if el is None and re.match(r'^-?\d+(\.\d+)?$', cc) and sq:
                el = float(cc); continue
            rest.append(cc)
        if not sq:  # square given inside the text, e.g. "| S5.A01 | Sunken Belfry | D2 |"
            for c in cells[1:3]:
                if re.match(rf'^{SQ_RE}$', clean(c)): sq = [clean(c)]
        body = ' | '.join(x for x in ([extra] if extra else []) + rest if x)
        out.append({'id': cid, 'type': re.match(rf'{s}\.([A-Z]+)', cid).group(1), 'sq': sq, 'elev': el, 'text': body})
    return out

def code(txt, kind):
    m = re.search(rf'```{kind}\n(.*?)```', txt, re.S)
    return m.group(1).rstrip('\n').split('\n') if m else None

def legend(txt):
    prose = re.sub(r'```.*?```', '', txt, flags=re.S)
    lg = {}
    for m in re.finditer(r'`(.)`(?!\))\s*(?:=\s*)?([^`·;]*?)(?=\s*(?:·|;|,\s*`|\.\s|\.$|`|$))', prose, re.M):
        c, d = m.group(1), clean(m.group(2)).strip(' ,.;')
        d = re.sub(r'^(is|=)\s+', '', d)
        if c in lg: continue
        if d in ('and', 'or', ''): pend = c; lg[c] = None; continue
        lg[c] = d[:90]
        for kk in [k for k, v in lg.items() if v is None]: lg[kk] = d[:90]
    return {k: v for k, v in lg.items() if v}

def load(planfile):
    t = open(planfile, encoding='utf-8').read()
    sec = sections(t); data = {}
    for s in SL:
        mp = code(sec[(1, s)], 'map'); ev = code(sec[(1, s)], 'elev')
        ids = {}
        for k in range(2, 16):
            for r in rows(sec.get((k, s), ''), s):
                if r['id'] not in ids: ids[r['id']] = r
        pcs = []
        for line in sec.get((10, s), '').split('\n'):
            m = re.search(rf'({s}\.R\d+)', line)
            if m and line.startswith('|'): pcs.append(m.group(1))
        xs = [x for x in re.sub(r'```\w*\n?', '', sec.get((2, s), '')).strip().split('\n\n') if x.strip()]
        boss = clean(sec.get((9, s), ''))[:1400]
        data[s] = {'map': mp, 'elev': [[float(v) for v in r.split()] for r in ev] if ev else None, 'ids': ids,
                   'legend': {**BASE, **legend(sec[(1, s)]), **OVR.get(s, {})}, 'pcs': pcs, 'xs': xs, 'boss': boss}
    return data


# ---------------------------------------------------------------- geometry
def blocked(c, lg):
    d = lg.get(c, '')
    return c in '#_' or any(w in d.lower() for w in ('impassable', 'sight only', 'never walked', 'wall'))

def sq_cells(s, sq, n, k):
    col, row = COLS.index(sq[0]), int(sq[1:]) - 1
    return [(row * k + i, col * k + j) for i in range(k) for j in range(k)]

def route_path(grid, lg, a, b):
    H, W = len(grid), len(grid[0]); ok = lambda r, c: 0 <= r < H and 0 <= c < W and not blocked(grid[r][c], lg)
    src = [p for p in a if ok(*p)]; dst = set(p for p in b if ok(*p))
    if not src or not dst: return None
    prev = {p: None for p in src}; q = deque(src)
    while q:
        p = q.popleft()
        if p in dst:
            path = []
            while p: path.append(p); p = prev[p]
            return path[::-1]
        for dr, dc in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            n2 = (p[0] + dr, p[1] + dc)
            if n2 not in prev and ok(*n2): prev[n2] = p; q.append(n2)
    return None

def elev_col(v, lo, hi):
    f = 0 if hi == lo else (v - lo) / (hi - lo)
    a, b = (58, 46, 40), (176, 128, 74)  # dark low -> warm high
    return tuple(int(a[i] + (b[i] - a[i]) * f) for i in range(3))


# ---------------------------------------------------------------- plan drawing

def draw_glyph(d, ch, x0, y0, cell, lg):
    x1, y1 = x0 + cell, y0 + cell
    cx, cy, rr = (x0 + x1) // 2, (y0 + y1) // 2, cell // 3
    f_g = font(max(10, cell // 2), True); f_s = font(max(9, cell // 3))
    if ch == 'E': d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=(220, 40, 40), outline=(0, 0, 0))
    elif ch == 'T': d.polygon([(cx, cy - rr), (cx - rr, cy + rr), (cx + rr, cy + rr)], fill=(255, 140, 30), outline=(0, 0, 0))
    elif ch == '$': d.polygon([(cx, cy - rr), (cx + rr, cy), (cx, cy + rr), (cx - rr, cy)], fill=(255, 205, 40), outline=(0, 0, 0))
    elif ch == '?': d.text((cx, cy), '?', font=f_g, fill=(205, 130, 255), anchor='mm')
    elif ch == '+': d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=(255, 150, 190), outline=(0, 0, 0), width=2)
    elif ch == 'N': d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=(60, 220, 230), outline=(0, 0, 0))
    elif ch == '@': d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=(90, 230, 110), outline=(0, 0, 0))
    elif ch == '>': d.polygon([(x0 + 3, y0 + 3), (x1 - 3, cy), (x0 + 3, y1 - 3)], fill=(255, 255, 255))
    elif ch == 'x': d.rectangle([x0 + 3, y0 + 3, x1 - 3, y1 - 3], outline=(255, 220, 60), width=3)
    elif ch == 'O': d.rectangle([x0 + 4, y0 + 4, x1 - 4, y1 - 4], outline=(255, 255, 255), width=2)
    elif ch.islower() and ch not in 'bo': d.text((cx, cy), ch, font=f_s, fill=(255, 255, 255), anchor='mm')


def draw_cell(d, ch, x0, y0, cell, base, lg):
    x1, y1 = x0 + cell, y0 + cell
    if ch == '#':
        d.rectangle([x0, y0, x1, y1], fill=SOLID)
        for o in range(0, cell, max(4, cell // 4)): d.line([x0 + o, y1, x0, y1 - o], fill=(66, 66, 72))
        return
    fill = {'_': (8, 8, 10), '~': (40, 90, 150), '=': (120, 84, 50), 'o': (150, 120, 90)}.get(ch, base)
    if blocked(ch, lg) and ch != '_': fill = (70, 64, 60)
    if ch in 'bB': fill = (min(255, int(base[0] * 0.7) + 50), int(base[1] * 0.6), int(base[2] * 0.6))
    if ch == 'L': fill = (120, 104, 40)
    d.rectangle([x0, y0, x1, y1], fill=fill)
    if ch == '_':
        for o in range(0, cell, max(3, cell // 5)): d.line([x0, y0 + o, x0 + o, y0], fill=(60, 20, 20))
    elif ch == '^':
        for o in (cell // 4, cell // 2, 3 * cell // 4): d.line([x0 + 3, y0 + o, x1 - 3, y0 + o], fill=(30, 22, 18), width=2)
    elif ch == 'H':
        d.line([x0 + cell // 3, y0, x0 + cell // 3, y1], fill=(240, 230, 200), width=2)
        d.line([x1 - cell // 3, y0, x1 - cell // 3, y1], fill=(240, 230, 200), width=2)
        for o in range(cell // 5, cell, max(2, cell // 4)): d.line([x0 + cell // 3, y0 + o, x1 - cell // 3, y0 + o], fill=(240, 230, 200))
    elif ch == 'D':
        d.rectangle([x0 + 2, y0 + cell // 3, x1 - 2, y1 - cell // 3], fill=(230, 230, 230))

def draw_plan(s, D, cell, marks=True):
    name, n, sqsz = SL[s]; grid = D['map']; lg = D['legend']
    k = len(grid) // n; H, W = len(grid), len(grid[0]); ev = D['elev']
    flat = [v for r in ev for v in r]; lo, hi = min(flat), max(flat)
    pad = 60; im = Image.new('RGB', (W * cell + 2 * pad, H * cell + 2 * pad), BG); d = ImageDraw.Draw(im)
    X = lambda c: pad + c * cell; Y = lambda r: pad + r * cell
    f_g = font(max(10, cell // 2), True); f_s = font(max(9, cell // 3))
    for r in range(H):
        for c in range(W):
            ch = grid[r][c] if c < len(grid[r]) else '#'
            draw_cell(d, ch, X(c), Y(r), cell, elev_col(ev[r // k][c // k], lo, hi), lg)
    # square grid, coordinates, spot heights
    for i in range(n + 1):
        d.line([X(i * k), Y(0), X(i * k), Y(H)], fill=(150, 150, 150), width=2)
        d.line([X(0), Y(i * k), X(W), Y(i * k)], fill=(150, 150, 150), width=2)
    f_c = font(22, True); f_e = font(max(11, cell // 3))
    for i in range(n):
        d.text((X(i * k + k / 2), pad / 2), COLS[i], font=f_c, fill=INK, anchor='mm')
        d.text((X(i * k + k / 2), Y(H) + pad / 2), COLS[i], font=f_c, fill=INK, anchor='mm')
        d.text((pad / 2, Y(i * k + k / 2)), str(i + 1), font=f_c, fill=INK, anchor='mm')
        d.text((X(W) + pad / 2, Y(i * k + k / 2)), str(i + 1), font=f_c, fill=INK, anchor='mm')
    for r in range(n):
        for c in range(n):
            if all(blocked(grid[r * k + i][c * k + j], lg) for i in range(k) for j in range(k)): continue
            d.text((X(c * k) + 4, Y(r * k) + 3), f'{ev[r][c]:+.0f}', font=f_e, fill=(255, 255, 200))
    return im, pad, k


def overlay(s, D, im, pad, k, cell, sel=None):
    """Critical path, route beats and per-square callout tags."""
    d = ImageDraw.Draw(im); grid = D['map']; lg = D['legend']; n = SL[s][1]
    X = lambda c: pad + c * cell; Y = lambda r: pad + r * cell
    route = sorted([v for v in D['ids'].values() if v['type'] == 'R' and v['sq']], key=lambda v: int(v['id'].split('.R')[1]))
    pts = []; last = None
    for a, b in zip(route, route[1:]):
        src = [last] if last else sq_cells(s, a['sq'][0], n, k)
        p = route_path(grid, lg, src, sq_cells(s, b['sq'][0], n, k))
        if p: last = p[-1]
        else: last = None
        if p: seg = [(X(c) + cell / 2, Y(r) + cell / 2) for r, c in p]; d.line(seg, fill=(255, 50, 50), width=max(3, cell // 7))
        else:
            ca, cb = [(X(COLS.index(q[0]) * k + k / 2), Y((int(q[1:]) - 1) * k + k / 2)) for q in (a['sq'][0], b['sq'][0])]
            dash(d, ca, cb, (255, 50, 50), max(3, cell // 7))
    for r in range(len(grid)):
        for c in range(len(grid[0])):
            ch = grid[r][c] if c < len(grid[r]) else '#'
            if ch != '#': draw_glyph(d, ch, X(c), Y(r), cell, lg)
    # route beat numbers (stacked per square)
    f_r = font(max(11, int(cell * (0.34 if k == 2 else 0.42))), True); per = {}
    for v in route:
        q = v['sq'][0]; i = per.get(q, 0); per[q] = i + 1
        col, row = COLS.index(q[0]), int(q[1:]) - 1
        st = cell * (0.72 if k == 2 else 0.9); cx = X(col * k) + cell * k - (i % 3 + 0.5) * st; cy = Y(row * k) + cell * k - (i // 3 + 0.5) * st
        rr = cell * (0.34 if k == 2 else 0.42)
        d.ellipse([cx - rr, cy - rr, cx + rr, cy + rr], fill=(200, 30, 30), outline=(255, 255, 255), width=2)
        d.text((cx, cy), v['id'].split('.R')[1].lstrip('0') or '0', font=f_r, fill=(255, 255, 255), anchor='mm')
    # callout tags per square (everything but route beats)
    tags = {}
    for v in D['ids'].values():
        if v['type'] in ('R', 'ET', 'M', 'C', 'K') or v['type'] not in TCOL: continue
        for q in v['sq'][:1]: tags.setdefault(q, []).append(v)
    f_t = font(max(11, cell // 3 + 1), True)
    for q, vs in tags.items():
        col, row = COLS.index(q[0]), int(q[1:]) - 1
        x0, y0 = X(col * k) + 3, Y(row * k) + cell * 0.75
        for j, v in enumerate(sorted(vs, key=lambda v: 'AQVEIHD'.index(v['type']) if v['type'] in 'AQVEIHD' else 9)):
            lab = v['id'].split('.')[1]; tw = d.textlength(lab, font=f_t) + 8; th = f_t.size + 4
            yy = y0 + j * (th + 1)
            if yy + th > Y(row * k + k): x0 += 0; break
            d.rectangle([x0, yy, x0 + tw, yy + th], fill=(0, 0, 0), outline=TCOL[v['type']])
            d.text((x0 + 4, yy + 2), lab, font=f_t, fill=TCOL[v['type']])
    f_p = font(20, True)
    for nm, q, el, what in PORTS[s]:
        col, row = COLS.index(q[0]), int(q[1:]) - 1
        cx = X(col * k + k / 2); cy = Y(row * k) - 18 if row == 0 else Y(row * k + k) + 18
        if q[0] in 'AH' and 0 < row < n - 1: cx = X(0) - 4 if q[0] == 'A' else X(col * k + k) + 4; cy = Y(row * k + k / 2)
        lab = f'{nm} {el:+d}'; tw = d.textlength(lab, font=f_p)
        d.rectangle([cx - tw / 2 - 6, cy - 14, cx + tw / 2 + 6, cy + 14], fill=(255, 220, 60))
        d.text((cx, cy), lab, font=f_p, fill=(0, 0, 0), anchor='mm')
    f_x = font(max(12, cell // 3), True); seen_x = set()
    for blk in D['xs']:
        for m in re.finditer(r'(S\d\.C\d+)\b(.{0,160})', blk, re.S):
            mq = re.search(SQ_RE, m.group(2))
            if not mq or m.group(1) in seen_x: continue
            seen_x.add(m.group(1)); cid, q = m.group(1).split('.')[1], mq.group(0); col, row = COLS.index(q[0]), int(q[1:]) - 1
            x0, y0 = X(col * k + k) - cell * 0.95, Y(row * k) + 2
            tw = d.textlength(cid, font=f_x) + 8
            d.rectangle([x0 - tw + cell * 0.9, y0, x0 + cell * 0.9, y0 + f_x.size + 4], fill=(255, 255, 255))
            d.text((x0 + cell * 0.9 - 4, y0 + 2), cid, font=f_x, fill=(0, 0, 0), anchor='ra')
    if sel:
        col, row = COLS.index(sel[0]), int(sel[1:]) - 1
        d.rectangle([X(col * k) - 3, Y(row * k) - 3, X(col * k + k) + 3, Y(row * k + k) + 3], outline=(0, 255, 255), width=6)


def dash(d, a, b, col, w):
    import math
    L = math.dist(a, b); n = max(1, int(L // 14))
    for i in range(0, n, 2):
        t0, t1 = i / n, min(1, (i + 1) / n)
        d.line([(a[0] + (b[0] - a[0]) * t0, a[1] + (b[1] - a[1]) * t0), (a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1)], fill=col, width=w)


def title_block(d, x, y, w, s, sub):
    name, n, sqsz = SL[s]
    d.rectangle([x, y, x + w, y + 150], outline=INK, width=2)
    d.text((x + 16, y + 12), f'DARKCRAFT  /  AREA 1  /  {s}  {name.upper()}', font=font(30, True), fill=INK)
    d.text((x + 16, y + 56), sub, font=font(22), fill=(200, 200, 200))
    d.text((x + 16, y + 92), f'Source: plan round 5 (user reference). Grid {n} x {n} squares of {sqsz} u; 1 map cell = 5 u; north up. '
           f'Doll 1.2 u tall. Spot heights: ground elevation per square.   Rev A  2026-11-22  status: for review', font=font(17), fill=(170, 170, 170))


def legend_panel(d, x, y, D, s):
    f = font(19); fb = font(21, True); yy = y
    d.text((x, yy), 'LEGEND', font=fb, fill=INK); yy += 34
    used = sorted(set(ch for r in D['map'] for ch in r))
    sw = 26
    def swatch(kind, fill=None):
        if kind == 'box': d.rectangle([x, yy, x + sw, yy + sw], fill=fill, outline=(120, 120, 120))
    items = []
    for ch in used:
        items.append((ch, D['legend'].get(ch, '?')))
    for ch, desc in items:
        sample = Image.new('RGB', (1, 1))
        draw_cell(d, ch, x, yy, sw, (120, 92, 60), D['legend']); draw_glyph(d, ch, x, yy, sw, D['legend'])
        d.rectangle([x, yy, x + sw, yy + sw], outline=(120, 120, 120))
        d.text((x + sw + 12, yy + 2), f'`{ch}`  {desc}', font=f, fill=(210, 210, 210)); yy += sw + 8
    yy += 10
    d.text((x, yy), 'OVERLAYS', font=fb, fill=INK); yy += 34
    d.line([x, yy + 12, x + sw, yy + 12], fill=(255, 50, 50), width=5); d.text((x + sw + 12, yy), 'critical path (routed on walkable cells; dashed = vertical / no flat path)', font=f, fill=(210, 210, 210)); yy += 34
    d.ellipse([x, yy, x + sw, yy + sw], fill=(200, 30, 30), outline=(255, 255, 255)); d.text((x + sw + 12, yy + 2), 'route beat number (route table Rnn)', font=f, fill=(210, 210, 210)); yy += 34
    for t, nm in TYPE.items():
        if t == 'R': continue
        d.rectangle([x, yy, x + sw + 20, yy + sw], fill=(0, 0, 0), outline=TCOL[t]); d.text((x + 4, yy + 3), t + 'nn', font=font(15, True), fill=TCOL[t])
        d.text((x + sw + 32, yy + 2), f'{nm} (see key sheet)', font=f, fill=(210, 210, 210)); yy += 34
    d.rectangle([x, yy, x + sw, yy + sw], outline=(0, 255, 255), width=4); d.text((x + sw + 12, yy + 2), 'selected place (detail sheets)', font=f, fill=(210, 210, 210)); yy += 34
    d.rectangle([x, yy, x + 70, yy + sw], fill=(255, 220, 60)); d.text((x + 35, yy + sw / 2), 'P1 -580', font=font(14, True), fill=(0, 0, 0), anchor='mm'); d.text((x + 82, yy + 2), 'port to the next slice, with its elevation', font=f, fill=(210, 210, 210)); yy += 34
    d.rectangle([x, yy, x + 46, yy + sw], fill=(255, 255, 255)); d.text((x + 23, yy + sw / 2), 'C01', font=font(14, True), fill=(0, 0, 0), anchor='mm'); d.text((x + 58, yy + 2), 'cross-section cut (drawn on the key sheet)', font=f, fill=(210, 210, 210)); yy += 40
    ev = [v for r in D['elev'] for v in r]; lo, hi = min(ev), max(ev)
    d.text((x, yy), f'GROUND ELEVATION  {lo:+.0f} to {hi:+.0f} u', font=fb, fill=INK); yy += 32
    for i in range(300): d.line([x + i, yy, x + i, yy + 22], fill=elev_col(lo + (hi - lo) * i / 299, lo, hi))
    d.text((x, yy + 28), f'{lo:+.0f}', font=f, fill=INK); d.text((x + 300, yy + 28), f'{hi:+.0f}', font=f, fill=INK, anchor='ra'); yy += 70
    return yy


def scale_bar(d, x, y, cell):
    d.text((x, y), 'SCALE', font=font(21, True), fill=INK); y += 32
    px = cell * 10  # 50 units
    for i in range(5):
        d.rectangle([x + i * px / 5, y, x + (i + 1) * px / 5, y + 14], fill=INK if i % 2 == 0 else BG, outline=INK)
    for v in (0, 10, 20, 30, 40, 50): d.text((x + v * px / 50, y + 20), str(v), font=font(16), fill=INK, anchor='ma')
    d.text((x + px + 12, y - 4), 'units', font=font(18), fill=INK)
    # north arrow
    nx = x + px + 120; d.polygon([(nx, y - 30), (nx - 14, y + 14), (nx, y + 4), (nx + 14, y + 14)], fill=INK)
    d.text((nx, y + 24), 'N', font=font(20, True), fill=INK, anchor='ma')
    return y + 60


def wrap(d, text, f, width):
    out = []
    for para in text.split('\n'):
        line = ''
        for w in para.split(' '):
            t = (line + ' ' + w).strip()
            if d.textlength(t, font=f) <= width: line = t
            else: out.append(line); line = w
        out.append(line)
    return out


def plan_sheet(s, D, out):
    name, n, sqsz = SL[s]; Wc = len(D['map'][0]); cell = max(40, min(104, 1700 // Wc))
    plan, pad, k = draw_plan(s, D, cell); overlay(s, D, plan, pad, k, cell)
    Wt = plan.width + 980; Ht = max(plan.height + 200, 2000)
    im = Image.new('RGB', (Wt, Ht), BG); im.paste(plan, (0, 190)); d = ImageDraw.Draw(im)
    title_block(d, 20, 20, Wt - 40, s, 'LEVEL PLAN (sheet 1 of 2): layout, critical path, callouts. Key and sections on sheet 2.')
    x = plan.width + 40; y = legend_panel(d, x, 210, D, s); y = scale_bar(d, x, y + 10, cell)
    pcs = ', '.join(D['pcs']) or 'none'
    ports = [v for v in D['ids'].values()]
    notes = [f'Pin cushions at route beats: {pcs}.', 'Route beats follow the route table in order; numbers stack in the square they occur in.',
             'Tags sit in the square each id names first; full text on the key sheet.']
    yy = y + 10; d.text((x, yy), 'NOTES', font=font(21, True), fill=INK); yy += 32
    for t in notes:
        for ln in wrap(d, '- ' + t, font(18), 900): d.text((x, yy), ln, font=font(18), fill=(200, 200, 200)); yy += 24
    im.save(out); return cell


def key_sheet(s, D, out):
    name = SL[s][0]; Wt = 3000; f = font(17); fb = font(22, True); fm = font(15, mono=True)
    lines = []
    groups = {}
    for v in D['ids'].values():
        if v['type'] in TYPE: groups.setdefault(v['type'], []).append(v)
    tmp = ImageDraw.Draw(Image.new('RGB', (10, 10)))
    blocks = []
    for t in 'RAQVEIHD':
        if t not in groups: continue
        blocks.append(('h', f'{TYPE[t].upper()}  ({len(groups[t])})', TCOL[t]))
        for v in sorted(groups[t], key=lambda v: int(re.sub(r'\D', '', v['id'].split('.')[1]) or 0)):
            ev_s = '' if v['elev'] is None else (f"{v['elev']:.0f}u" if v['type'] == 'V' else '%+.0f' % v['elev'])
            head = f"{v['id'].split('.')[1]:<5} {','.join(v['sq']) or '-':<10} {ev_s:>6}  "
            body = wrap(tmp, v['text'], f, 1300 - 330)
            if v['id'] in D['pcs']: body[0] = '[PIN CUSHION] ' + body[0]
            blocks.append(('r', head, body, TCOL[t]))
    # two columns
    colw = 1440; x0s = [30, 30 + colw + 40]; y = 200; ci = 0; ymax = 0
    heights = []
    for b in blocks: heights.append(40 if b[0] == 'h' else 24 * len(b[2]) + 6)
    total = sum(heights); per = total / 2 + 400
    im = Image.new('RGB', (Wt, int(max(per, 1500) + 300 + 60 * len(D['xs']) * 6)), BG); d = ImageDraw.Draw(im)
    title_block(d, 20, 20, Wt - 40, s, 'CALLOUT KEY AND SECTIONS (sheet 2 of 2): every plan id with square, elevation and description.')
    for b, h in zip(blocks, heights):
        if y + h > per + 200 and ci == 0: ci = 1; y = 200
        x = x0s[ci]
        if b[0] == 'h': d.text((x, y + 8), b[1], font=fb, fill=b[2]); y += h; continue
        d.text((x, y), b[1], font=fm, fill=b[3])
        for j, ln in enumerate(b[2]): d.text((x + 330, y + j * 24), ln, font=f, fill=(215, 215, 215))
        y += h; ymax = max(ymax, y)
    y = int(max(ymax, per + 200)) + 30
    if D['xs']:
        d.text((30, y), 'CROSS-SECTIONS (from the plan, verbatim)', font=fb, fill=INK); y += 40
        for blk in D['xs']:
            for ln in blk.split('\n'):
                d.text((30, y), ln, font=fm, fill=(200, 220, 200)); y += 20
            y += 16
    im = im.crop((0, 0, Wt, y + 40)); im.save(out)


def place_sheets(data, outdir, cellz=72):
    ns = {}; exec(open(os.path.join(ROOT, 'plates', 'plates_src.py')).read(), ns); P, SQ = ns['P'], ns['SQ']
    os.makedirs(outdir, exist_ok=True); made = 0
    cache = {}
    for i, (s, t, scene) in enumerate(P):
        q = SQ.get(t)
        if not q: continue
        D = data[s]; n = SL[s][1]
        if s not in cache:
            Wc = len(D['map'][0]); cell = max(cellz, 1700 // Wc)
            plan, pad, k = draw_plan(s, D, cell); cache[s] = (cell, pad, k)
        cell, pad, k = cache[s]
        plan, pad, k = draw_plan(s, D, cell); overlay(s, D, plan, pad, k, cell, sel=q)
        col, row = COLS.index(q[0]), int(q[1:]) - 1; r = 3 if n == 12 else 2
        c0, c1, r0, r1 = max(0, col - r), min(n, col + r + 1), max(0, row - r), min(n, row + r + 1)
        crop = plan.crop((pad + c0 * k * cell - 40, pad + r0 * k * cell - 40, pad + c1 * k * cell + 40, pad + r1 * k * cell + 40))
        ids_here = [v for v in D['ids'].values() if v['type'] in TYPE and v['sq'] and v['sq'][0] in
                    {f'{COLS[c]}{rr + 1}' for c in range(c0, c1) for rr in range(r0, r1)}]
        Wt = crop.width + 1160; Ht = max(crop.height + 260, 1400)
        im = Image.new('RGB', (Wt, Ht), BG); ox, oy = 60, 230; im.paste(crop, (ox, oy)); d = ImageDraw.Draw(im)
        fc = font(22, True)
        for c in range(c0, c1):
            d.text((ox + 40 + (c - c0 + 0.5) * k * cell, oy - 20), COLS[c], font=fc, fill=INK, anchor='mm')
        for rr in range(r0, r1):
            d.text((ox - 28, oy + 40 + (rr - r0 + 0.5) * k * cell), str(rr + 1), font=fc, fill=INK, anchor='mm')
        title_block(d, 20, 20, Wt - 40, s, f'PLACE {i + 1:02d}: {t.upper()}   square {q}   (detail plan, squares {COLS[c0]}{r0 + 1}-{COLS[c1 - 1]}{r1})')
        x = ox + crop.width + 30; y = 230; f = font(17); fm = font(15, mono=True)
        d.text((x, y), 'IN THIS VIEW', font=font(22, True), fill=INK); y += 36
        main = [v for v in ids_here if v['sq'][0] == q]; rest = [v for v in ids_here if v['sq'][0] != q]
        for v in sorted(main, key=lambda v: v['id']) + sorted(rest, key=lambda v: v['id']):
            if y > Ht - 60: d.text((x, y), '... more on the key sheet', font=f, fill=INK); break
            d.text((x, y), f"{v['id'].split('.')[1]:<5}{','.join(v['sq'][:2]):<7}", font=fm, fill=TCOL.get(v['type'], INK))
            for j, ln in enumerate(wrap(d, v['text'], f, 900)[:3 if v['sq'][0] == q else 1]):
                d.text((x + 120, y + j * 22), ln, font=f, fill=(225, 225, 225) if v['sq'][0] == q else (160, 160, 160))
            y += 22 * min(len(wrap(d, v['text'], f, 900)), 3 if v['sq'][0] == q else 1) + 6
        scale_bar(d, 30, Ht - 90, cell)
        fn = os.path.join(outdir, f"{i + 1:02d}_{s}_{re.sub(r'[^A-Za-z0-9]+', '_', t).strip('_')}.png")
        im.save(fn); made += 1
    return made


if __name__ == '__main__':
    planfile = sys.argv[1]; a = sys.argv[2:]
    out = a[a.index('--out') + 1] if '--out' in a else os.path.join(ROOT, 'plans2d')
    only = a[a.index('--slice') + 1].split(',') if '--slice' in a else list(SL)
    data = load(planfile); os.makedirs(out, exist_ok=True)
    json.dump({s: {'ids': len(data[s]['ids']), 'legend': data[s]['legend'], 'pcs': data[s]['pcs']} for s in data},
              open(os.path.join(out, 'parse_report.json'), 'w'), indent=1)
    for s in only:
        plan_sheet(s, data[s], os.path.join(out, f'{s}_plan.png')); key_sheet(s, data[s], os.path.join(out, f'{s}_key.png'))
        print(s, 'ids', len(data[s]['ids']), 'pcs', data[s]['pcs'])
    if '--places' in a: print('place sheets', place_sheets(data, os.path.join(out, 'places')))
