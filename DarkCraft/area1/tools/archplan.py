#!/usr/bin/env python3
"""Architectural / tunnel-engineering drawing set for Area 1, drawn from the round-5 plan.

  python3 tools/archplan.py [--slice S1,S2] [--places]

Per area (slice), into drawings/:
  Sx-01_GA_plan.png      general arrangement plan: tunnel walls traced over hatched rock, centreline with chainage,
                         stations, named spaces with floor levels (FL), width dimensions, stair/drop/ladder/door/liquid
                         symbols, section cuts, ports, north point, scale, title block
  Sx-02_profile.png      longitudinal profile along the centreline (FL vs chainage, gradients) and the station schedule
  Sx-03_sections.png     typical cross-sections at the cut marks, dimensioned from the plan's stated widths and heights
Per named place (plates/plates_src.py), into drawings/places/: an enlarged, dimensioned detail plan.
Nothing is invented: geometry comes from the ```map and ```elev blocks (1 cell = 5 u); names, widths and heights
from the plan's own text. Where the plan states no height, the drawing says so.
"""
import os, re, sys, math
from PIL import Image, ImageDraw
_argv = sys.argv; sys.argv = ['plan2d']
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
exec(open(os.path.join(ROOT, 'tools', 'plan2d.py')).read().split("if __name__ == '__main__':")[0])
sys.argv = _argv

OUT = os.path.join(ROOT, 'drawings')
PAPER, LINE, ROCK, HATCH, THIN = (250, 249, 244), (20, 20, 20), (226, 223, 214), (178, 172, 160), (110, 110, 110)
RED, BLUE, CYAN = (190, 30, 30), (60, 110, 170), (0, 150, 180)
U = 5.0  # units per map cell


def open_cell(ch, lg):  # inside the tunnel envelope (drops are open air, not floor)
    return ch != '#' and not (blocked(ch, lg) and ch != '_')

def is_struct(ch, lg):
    return ch in 'Lko' and not open_cell(ch, lg) or ch == 'o'


def route_cells(s, D):
    """Chained centreline through the route beats, and the cell index where each beat sits."""
    n = SL[s][1]; grid = D['map']; lg = D['legend']; k = len(grid) // n
    route = sorted([v for v in D['ids'].values() if v['type'] == 'R' and v['sq']], key=lambda v: int(v['id'].split('.R')[1]))
    path, at, last = [], {}, None
    for i, v in enumerate(route):
        cells = sq_cells(s, v['sq'][0], n, k)
        if last is None:
            ok = [c for c in cells if open_cell(grid[c[0]][c[1]], lg)]
            last = min(ok, key=lambda p: (p[0] - (cells[0][0] + k / 2)) ** 2 + (p[1] - (cells[0][1] + k / 2)) ** 2) if ok else cells[0]
            path.append(last); at[v['id']] = 0; continue
        p = route_path(grid, lg, [last], cells)
        if p: path += p[1:]; last = p[-1]
        else:
            ok = [c for c in cells if open_cell(grid[c[0]][c[1]], lg)] or cells
            last = ok[0]; path.append(None); path.append(last)  # break: vertical move (ladder, lift, drop)
        at[v['id']] = len(path) - 1
    return route, path, at


def cumulative(v):
    nums = re.findall(r'(?:^|\|)\s*(-?\d+(?:\.\d+)?)\s*(?=\||$)', v['text'])
    return float(nums[-1]) if nums else None


def chainage(route, path, at):
    """Chainage (u) at every path point: the plan's cumulative route distances at the beats, interpolated between."""
    seglen = [0.0]
    for a, b in zip(path, path[1:]):
        seglen.append(seglen[-1] + (U if a and b else 0.0))
    pts = sorted((at[v['id']], cumulative(v)) for v in route if cumulative(v) is not None)
    ch = []
    for i in range(len(path)):
        lo = max([p for p in pts if p[0] <= i], default=pts[0]); hi = min([p for p in pts if p[0] >= i], default=pts[-1])
        if hi[0] == lo[0]: ch.append(lo[1]); continue
        f = (seglen[i] - seglen[lo[0]]) / max(1e-6, seglen[hi[0]] - seglen[lo[0]])
        ch.append(lo[1] + f * (hi[1] - lo[1]))
    return ch


def width_across(grid, lg, r, c, dr, dc):
    """Open run through (r, c) perpendicular to the path direction (dr, dc), in cells."""
    pr, pc = -dc, dr; n = 1
    for sgn in (1, -1):
        rr, cc = r, c
        while True:
            rr += pr * sgn; cc += pc * sgn
            if not (0 <= rr < len(grid) and 0 <= cc < len(grid[0])) or not open_cell(grid[rr][cc], lg) or grid[rr][cc] == '_': break
            n += 1
    return n, (pr, pc)


def stated_dims(text):
    w = re.search(r'(\d+(?:\.\d+)?)\s*wide', text); h = re.search(r'(\d+(?:\.\d+)?)\s*(?:high|tall)\b|roof (\d+(?:\.\d+)?)', text)
    box = re.search(r'\((\d+(?:\.\d+)?)\s*x\s*(\d+(?:\.\d+)?)', text)
    return (float(w.group(1)) if w else None, float(next(g for g in h.groups() if g)) if h else None,
            (float(box.group(1)), float(box.group(2))) if box else None)


def space_name(v):
    t = v['text'].split('|')[0]
    m = re.match(r"(?:LANDMARK[:,]?\s*)?(?:the\s+)?([A-Z][\w' -]{2,40}?)(?:[:(,.]|\s-\s|$)", t)
    return m.group(1).strip() if m else None


# ------------------------------------------------------------------ drawing primitives
def arrow(d, a, b, col=LINE, w=2, head=10):
    d.line([a, b], fill=col, width=w); ang = math.atan2(b[1] - a[1], b[0] - a[0])
    for s in (2.6, -2.6):
        d.line([b, (b[0] + head * math.cos(ang + s), b[1] + head * math.sin(ang + s))], fill=col, width=w)

def dim_line(d, a, b, label, f, col=LINE):
    """Architectural dimension: line with 45-degree ticks and the value centred."""
    d.line([a, b], fill=col, width=1)
    for p in (a, b): d.line([(p[0] - 5, p[1] + 5), (p[0] + 5, p[1] - 5)], fill=col, width=2)
    mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2; tw = d.textlength(label, font=f)
    d.rectangle([mx - tw / 2 - 3, my - f.size / 2 - 2, mx + tw / 2 + 3, my + f.size / 2 + 2], fill=PAPER)
    d.text((mx, my), label, font=f, fill=col, anchor='mm')

def dashed(d, a, b, col, w=2, on=8, off=6):
    L = math.dist(a, b)
    if L == 0: return
    t = 0
    while t < L:
        t1 = min(L, t + on); p = (a[0] + (b[0] - a[0]) * t / L, a[1] + (b[1] - a[1]) * t / L); q = (a[0] + (b[0] - a[0]) * t1 / L, a[1] + (b[1] - a[1]) * t1 / L)
        d.line([p, q], fill=col, width=w); t = t1 + off


def draw_ga(s, D, C, ox, oy, im, window=None, detail=False, clean=False):
    """Plan drawing. C = px per cell. window = (r0, r1, c0, c1) in cells, or None for the whole slice."""
    d = ImageDraw.Draw(im); grid = D['map']; lg = D['legend']; n = SL[s][1]; k = len(grid) // n; ev = D['elev']
    H, W = len(grid), len(grid[0]); r0, r1, c0, c1 = window or (0, H, 0, W)
    X = lambda c: ox + (c - c0) * C; Y = lambda r: oy + (r - r0) * C
    g = lambda r, c: grid[r][c] if 0 <= r < H and 0 <= c < W and c < len(grid[r]) else '#'
    # rock: light fill with 45-degree earth hatch
    d.rectangle([X(c0), Y(r0), X(c1), Y(r1)], fill=ROCK)
    step = max(8, int(C / 3))
    hpx, xl, xr = (r1 - r0) * C, X(c0), X(c1)
    for t in range(-int(hpx), int((c1 - c0) * C), step):
        xa, ya, xb, yb = xl + t, Y(r1), xl + t + hpx, Y(r0)
        if xa < xl: ya -= (xl - xa); xa = xl
        if xb > xr: yb += (xb - xr); xb = xr
        if xa < xb: d.line([(xa, ya), (xb, yb)], fill=HATCH, width=1)
    # tunnel interior
    for r in range(r0, r1):
        for c in range(c0, c1):
            ch = g(r, c)
            if not open_cell(ch, lg): continue
            fill = PAPER
            if ch == '_': fill = (60, 60, 64)
            elif ch in '~' or cls_liquid(ch, lg): fill = (214, 228, 240)
            d.rectangle([X(c), Y(r), X(c + 1), Y(r + 1)], fill=fill)
    # symbols
    f_s = font(max(10, int(C / 3.6)), True)
    for r in range(r0, r1):
        for c in range(c0, c1):
            ch = g(r, c); x0, y0, x1, y1 = X(c), Y(r), X(c + 1), Y(r + 1)
            if not open_cell(ch, lg): continue
            if ch == '_':
                for t in range(0, int(C), 6): d.line([(x0 + t, y0), (x0, y0 + t)], fill=(110, 110, 116))
            elif ch == '~' or cls_liquid(ch, lg):
                for yy in (y0 + C / 3, y0 + 2 * C / 3):
                    d.line([(x0 + 4 + j, yy + 3 * math.sin(j / 4)) for j in range(0, int(C) - 8, 2)], fill=BLUE, width=1)
            elif ch == '^':
                up = stair_dir(r, c, grid, ev, k)
                for t in range(1, 5):
                    if up[0]: d.line([(x0 + 2, y0 + t * C / 5), (x1 - 2, y0 + t * C / 5)], fill=LINE, width=1)
                    else: d.line([(x0 + t * C / 5, y0 + 2), (x0 + t * C / 5, y1 - 2)], fill=LINE, width=1)
            elif ch == 'H':
                d.line([(x0 + C / 3, y0), (x0 + C / 3, y1)], fill=LINE, width=2); d.line([(x1 - C / 3, y0), (x1 - C / 3, y1)], fill=LINE, width=2)
                for t in range(1, 4): d.line([(x0 + C / 3, y0 + t * C / 4), (x1 - C / 3, y0 + t * C / 4)], fill=LINE, width=1)
            elif ch == '=':
                for t in range(1, 4): d.line([(x0, y0 + t * C / 4), (x1, y0 + t * C / 4)], fill=(120, 90, 60), width=1)
                d.line([(x0, y0 + 2), (x1, y0 + 2)], fill=LINE, width=2); d.line([(x0, y1 - 2), (x1, y1 - 2)], fill=LINE, width=2)
            elif ch == 'D':
                horiz = open_cell(g(r, c - 1), lg) or open_cell(g(r, c + 1), lg)
                if horiz: d.arc([x0, y0 - C / 2, x1 + C - 2, y1 - C / 2], 90, 180, fill=LINE, width=1); d.line([(x0, y0 + C / 2), (x0 + C * 0.9, y0 + C / 2)], fill=LINE, width=3)
                else: d.arc([x0 - C / 2, y0, x1 - C / 2, y1 + C - 2], 0, 90, fill=LINE, width=1); d.line([(x0 + C / 2, y0), (x0 + C / 2, y0 + C * 0.9)], fill=LINE, width=3)
            elif ch in 'Lo' or (ch == 'k'):
                for t in range(0, int(C) * 2, 7): d.line([(x0 + t, y0), (x0, y0 + t)], fill=(150, 130, 90)); d.line([(x1 - t, y0), (x1, y0 + t)], fill=(150, 130, 90))
    # walls: heavy line on every open/solid boundary; dashed edge where floor meets a drop
    for r in range(r0, r1):
        for c in range(c0, c1):
            a = g(r, c)
            for dr, dc in ((0, 1), (1, 0)):
                b = g(r + dr, c + dc); oa, ob = open_cell(a, lg), open_cell(b, lg)
                if dr == 0: seg = ((X(c + 1), Y(r)), (X(c + 1), Y(r + 1)))
                else: seg = ((X(c), Y(r + 1)), (X(c + 1), Y(r + 1)))
                if (r + dr >= r1 or c + dc >= c1): continue
                if oa != ob: d.line(seg, fill=LINE, width=max(3, int(C / 9)))
                elif oa and ob and (a == '_') != (b == '_'): dashed(d, *seg, LINE, 2, 6, 4)
            if r == r0 and open_cell(a, lg) and r > 0 and not open_cell(g(r - 1, c), lg): d.line([(X(c), Y(r)), (X(c + 1), Y(r))], fill=LINE, width=max(3, int(C / 9)))
            if c == c0 and open_cell(a, lg) and c > 0 and not open_cell(g(r, c - 1), lg): d.line([(X(c), Y(r)), (X(c), Y(r + 1))], fill=LINE, width=max(3, int(C / 9)))
    if clean: return X, Y
    # structural grid (squares) as thin chain lines with bubbles
    f_g = font(18, True)
    for i in range(n + 1):
        cc = i * k
        if c0 <= cc <= c1: dashed(d, (X(cc), Y(r0)), (X(cc), Y(r1)), (150, 150, 200), 1, 14, 5)
        rr = i * k
        if r0 <= rr <= r1: dashed(d, (X(c0), Y(rr)), (X(c1), Y(rr)), (150, 150, 200), 1, 14, 5)
    for i in range(n):
        cx = X(i * k + k / 2)
        if X(c0) <= cx <= X(c1):
            for yy in (Y(r0) - 26, Y(r1) + 26): d.ellipse([cx - 16, yy - 16, cx + 16, yy + 16], outline=(90, 90, 160), width=2); d.text((cx, yy), COLS[i], font=f_g, fill=(60, 60, 140), anchor='mm')
        cy = Y(i * k + k / 2)
        if Y(r0) <= cy <= Y(r1):
            for xx in (X(c0) - 26, X(c1) + 26): d.ellipse([xx - 16, cy - 16, xx + 16, cy + 16], outline=(90, 90, 160), width=2); d.text((xx, cy), str(i + 1), font=f_g, fill=(60, 60, 140), anchor='mm')
    # floor levels per square (FL)
    f_fl = font(max(11, int(C / 4.2)))
    for sr in range(n):
        for sc in range(n):
            cells = [(sr * k + i, sc * k + j) for i in range(k) for j in range(k)]
            cells = [p for p in cells if r0 <= p[0] < r1 and c0 <= p[1] < c1 and open_cell(g(*p), lg) and g(*p) != '_']
            if not cells: continue
            p = cells[0]; lab = f'FL {ev[sr][sc]:+.0f}'
            x, y = X(p[1]) + 3, Y(p[0]) + 3; tw = d.textlength(lab, font=f_fl)
            d.rectangle([x, y, x + tw + 6, y + f_fl.size + 4], fill=PAPER, outline=THIN); d.text((x + 3, y + 2), lab, font=f_fl, fill=LINE)
    return X, Y


def cls_liquid(ch, lg):
    dsc = lg.get(ch, '').lower()
    return ch in 'swc~' and any(w in dsc for w in ('sludge', 'resin', 'water', 'seep', 'pool')) and 'dry' not in dsc and 'grate' not in dsc

def stair_dir(r, c, grid, ev, k):
    """Return (runs north-south?, up toward +row?) from neighbouring floor levels."""
    H, W = len(grid), len(grid[0]); e = ev[r // k][c // k]
    ns = [ev[min(H - 1, max(0, r + d)) // k][c // k] for d in (-k, k)]; we = [ev[r // k][min(W - 1, max(0, c + d)) // k] for d in (-k, k)]
    if abs(ns[0] - ns[1]) >= abs(we[0] - we[1]): return (True, ns[1] > ns[0])
    return (False, we[1] > we[0])


def centreline(d, X, Y, C, route, path, at, ch, window=None, f=None):
    r0, r1, c0, c1 = window or (-1, 10 ** 6, -1, 10 ** 6)
    inside = lambda p: p and r0 <= p[0] < r1 and c0 <= p[1] < c1
    P = lambda p: (X(p[1]) + C / 2, Y(p[0]) + C / 2)
    for a, b in zip(path, path[1:]):
        if a and b and inside(a) and inside(b): dashed(d, P(a), P(b), RED, 2, 16, 4); d.line([P(a), P(b)], fill=RED, width=1)
    f = f or font(13, True); last = -1e9
    for i, p in enumerate(path):
        if not inside(p): continue
        if ch[i] - last >= 10 or i == 0:
            tick = int(ch[i] // 10) * 10
            if tick > last:
                last = tick; x, y = P(p); d.ellipse([x - 3, y - 3, x + 3, y + 3], fill=RED)
                if tick % 50 == 0: d.text((x + 6, y - 16), f'CH {tick // 1000}+{tick % 1000:03d}', font=f, fill=RED)
    # stations (route beats)
    fs = font(max(12, int(C / 3.6)), True)
    for v in route:
        i = at[v['id']]; p = path[i]
        if not inside(p): continue
        x, y = P(p); lab = v['id'].split('.')[1]
        d.polygon([(x, y - 9), (x + 9, y), (x, y + 9), (x - 9, y)], fill=RED, outline=LINE)
        d.text((x + 12, y + 2), lab, font=fs, fill=RED)


def widths(d, X, Y, C, D, route, path, at, window=None, f=None):
    grid = D['map']; lg = D['legend']; r0, r1, c0, c1 = window or (0, 10 ** 6, 0, 10 ** 6); f = f or font(13, True)
    for v in route:
        i = at[v['id']]; p = path[i]
        if not p or not (r0 <= p[0] < r1 and c0 <= p[1] < c1): continue
        q = next((path[j] for j in (i + 1, i - 1) if 0 <= j < len(path) and path[j]), None)
        if not q: continue
        dr, dc = q[0] - p[0], q[1] - p[1]
        nwid, (pr, pc) = width_across(grid, lg, p[0], p[1], dr, dc)
        # find run ends
        ends = []
        for sgn in (1, -1):
            rr, cc = p
            while True:
                r2, c2 = rr + pr * sgn, cc + pc * sgn
                if not (0 <= r2 < len(grid) and 0 <= c2 < len(grid[0])) or not open_cell(grid[r2][c2], lg) or grid[r2][c2] == '_': break
                rr, cc = r2, c2
            ends.append((rr, cc))
        (ra, ca), (rb, cb) = ends
        off = C * 0.25
        if pr == 0:  # run is horizontal
            y = Y(p[0]) + off; dim_line(d, (X(min(ca, cb)), y), (X(max(ca, cb) + 1), y), f'{nwid * U:.0f}', f, BLUE)
        else:
            x = X(p[1]) + off; dim_line(d, (x, Y(min(ra, rb))), (x, Y(max(ra, rb) + 1)), f'{nwid * U:.0f}', f, BLUE)


def place_labels(d, X, Y, C, s, D, P_, SQ, window=None):
    n = SL[s][1]; k = len(D['map']) // n; r0, r1, c0, c1 = window or (0, 10 ** 6, 0, 10 ** 6)
    f = font(max(14, int(C / 3.2)), True); fs = font(max(11, int(C / 4.4)))
    placed = []
    for i, (sl, t, _) in enumerate(P_):
        q = SQ.get(t)
        if sl != s or not q: continue
        col, row = COLS.index(q[0]), int(q[1:]) - 1
        cx, cy = X(col * k + k / 2), Y(row * k + k / 2)
        if not (r0 <= row * k < r1 and c0 <= col * k < c1): continue
        lab = t.upper().replace(' (PIN CUSHION)', ' (REST)'); sub = f'{i + 1:02d}  {q}  FL {D["elev"][row][col]:+.0f}'
        tw = max(d.textlength(lab, font=f), d.textlength(sub, font=fs)) + 12; th = f.size + fs.size + 10
        lx, ly = cx + C * 0.6, cy - C * 1.2
        while any(abs(ly - py) < th + 4 and abs(lx - px) < tw for px, py in placed): ly += th + 6
        placed.append((lx, ly))
        d.line([(cx, cy), (lx, ly + th / 2)], fill=LINE, width=1); d.ellipse([cx - 4, cy - 4, cx + 4, cy + 4], fill=LINE)
        d.rectangle([lx, ly, lx + tw, ly + th], fill=(255, 255, 255), outline=LINE, width=2)
        d.text((lx + 6, ly + 4), lab, font=f, fill=LINE); d.text((lx + 6, ly + 6 + f.size), sub, font=fs, fill=(80, 80, 80))


def section_marks(d, X, Y, C, s, D, window=None):
    n = SL[s][1]; k = len(D['map']) // n; f = font(16, True); seen = set(); r0, r1, c0, c1 = window or (0, 10 ** 6, 0, 10 ** 6); out = []
    for blk in D['xs']:
        for m in re.finditer(r'(S\d\.C\d+)\b(.{0,160})', blk, re.S):
            mq = re.search(SQ_RE, m.group(2))
            if not mq or m.group(1) in seen: continue
            seen.add(m.group(1)); q = mq.group(0); col, row = COLS.index(q[0]), int(q[1:]) - 1
            look = re.search(r'looking (\w+)', m.group(2)); look = look.group(1) if look else ''
            if not (r0 <= row * k < r1 and c0 <= col * k < c1): continue
            tag = m.group(1).split('.')[1]; x0, x1 = X(col * k) - 10, X(col * k + k) + 10; y = Y(row * k + k / 2)
            vertical = look in ('east', 'west')
            if vertical: x = X(col * k + k / 2); a, b = (x, Y(row * k) - 10), (x, Y(row * k + k) + 10)
            else: a, b = (x0, y), (x1, y)
            dashed(d, a, b, (40, 40, 40), 2, 18, 4)
            for p in (a, b):
                d.ellipse([p[0] - 16, p[1] - 16, p[0] + 16, p[1] + 16], fill=(255, 255, 255), outline=LINE, width=2)
                d.text(p, tag, font=font(11, True), fill=LINE, anchor='mm')
            out.append((tag, q, look))
    return out


def title(d, x, y, w, h, s, sheet, scale_txt):
    name = SL[s][0]
    d.rectangle([x, y, x + w, y + h], outline=LINE, width=3)
    d.line([x + w - 520, y, x + w - 520, y + h], fill=LINE, width=2)
    d.text((x + 18, y + 14), f'DARKCRAFT  -  AREA 1  -  {s}  {name.upper()}', font=font(30, True), fill=LINE)
    d.text((x + 18, y + 58), sheet, font=font(24, True), fill=(60, 60, 60))
    d.text((x + 18, y + 96), 'Drawn from plan round 5 (user reference). Geometry: map 1 cell = 5 u, levels from the elevation grid; '
           'widths and heights quoted from the plan text. Units: game units (u). Doll 1.2 u.', font=font(17), fill=(90, 90, 90))
    xx = x + w - 505
    for i, (a, b) in enumerate([('SCALE', scale_txt), ('NORTH', 'up'), ('REV', 'A  2026-11-22'), ('STATUS', 'for review')]):
        d.text((xx, y + 12 + i * 32), a, font=font(15, True), fill=(90, 90, 90)); d.text((xx + 110, y + 10 + i * 32), b, font=font(20), fill=LINE)


def scalebar(d, x, y, C, maxw=560):
    L = next(v for v in (50, 25, 20, 10, 5) if C / U * v <= maxw); px = C / U * L
    for i in range(5): d.rectangle([x + i * px / 5, y, x + (i + 1) * px / 5, y + 12], fill=LINE if i % 2 == 0 else PAPER, outline=LINE)
    for j in range(6): d.text((x + j * px / 5, y + 18), f'{L * j / 5:g}', font=font(15), fill=LINE, anchor='ma')
    d.text((x + px + 10, y - 4), 'u', font=font(18), fill=LINE)
    nx = x + px + 80; d.polygon([(nx, y - 34), (nx - 13, y + 10), (nx, y + 2), (nx + 13, y + 10)], fill=LINE); d.text((nx, y + 16), 'N', font=font(18, True), fill=LINE, anchor='ma')


def legend_box(d, x, y):
    f = font(17); items = [('wall', 'tunnel wall (cut), heavy line; hatched = rock'), ('drop', 'drop / chasm (dashed edge, dark)'),
                           ('liq', 'liquid: water, resin, sludge'), ('stair', 'stairs / ramp (treads)'), ('ladder', 'ladder or shaft'),
                           ('bridge', 'bridge / boardwalk'), ('door', 'door or gate (swing)'), ('struct', 'built structure footprint'),
                           ('cl', 'centreline of the critical path, chainage CH every 10 u'), ('st', 'station: route beat Rnn'),
                           ('dim', 'clear width across the path at a station (u)'), ('sec', 'section cut, see sheet 03'), ('fl', 'floor level of the square (u)')]
    d.text((x, y), 'LEGEND', font=font(20, True), fill=LINE); y += 32
    for key, txt in items:
        b = (x, y, x + 40, y + 24)
        if key == 'wall': d.rectangle(b, fill=ROCK); d.line([(x, y + 12), (x + 40, y + 12)], fill=LINE, width=5)
        elif key == 'drop': d.rectangle(b, fill=(60, 60, 64)); dashed(d, (x, y), (x + 40, y), LINE, 2, 6, 4)
        elif key == 'liq': d.rectangle(b, fill=(214, 228, 240)); d.line([(x + j, y + 12 + 3 * math.sin(j / 4)) for j in range(0, 40, 2)], fill=BLUE)
        elif key == 'stair': d.rectangle(b, outline=LINE); [d.line([(x + t * 8, y), (x + t * 8, y + 24)], fill=LINE) for t in range(1, 5)]
        elif key == 'ladder': d.line([(x + 13, y), (x + 13, y + 24)], fill=LINE, width=2); d.line([(x + 27, y), (x + 27, y + 24)], fill=LINE, width=2); [d.line([(x + 13, y + t * 6), (x + 27, y + t * 6)], fill=LINE) for t in range(1, 4)]
        elif key == 'bridge': d.rectangle(b, outline=LINE); [d.line([(x, y + t * 6), (x + 40, y + t * 6)], fill=(120, 90, 60)) for t in range(1, 4)]
        elif key == 'door': d.arc([x, y - 12, x + 48, y + 36], 90, 180, fill=LINE); d.line([(x, y + 12), (x + 22, y + 12)], fill=LINE, width=3)
        elif key == 'struct': d.rectangle(b, outline=LINE); [d.line([(x + t, y), (x + t - 24, y + 24)], fill=(150, 130, 90)) for t in range(0, 64, 7)]
        elif key == 'cl': dashed(d, (x, y + 12), (x + 40, y + 12), RED, 2, 10, 3)
        elif key == 'st': d.polygon([(x + 20, y + 3), (x + 29, y + 12), (x + 20, y + 21), (x + 11, y + 12)], fill=RED, outline=LINE)
        elif key == 'dim': dim_line(d, (x, y + 12), (x + 40, y + 12), '', f, BLUE)
        elif key == 'sec': d.ellipse([x + 6, y, x + 30, y + 24], outline=LINE, width=2); d.text((x + 18, y + 12), 'C', font=font(12, True), fill=LINE, anchor='mm')
        elif key == 'fl': d.rectangle([x, y + 2, x + 40, y + 22], outline=THIN); d.text((x + 20, y + 12), 'FL', font=font(12), fill=LINE, anchor='mm')
        d.text((x + 52, y + 2), txt, font=f, fill=LINE); y += 34
    return y


# ------------------------------------------------------------------ sheets
def sheet_ga(s, D, P_, SQ):
    grid = D['map']; W, H = len(grid[0]), len(grid); C = int(min(2200 / W, 2000 / H))
    route, path, at = route_cells(s, D); ch = chainage(route, path, at)
    Wt, Ht = W * C + 1000, H * C + 360
    im = Image.new('RGB', (Wt, Ht), PAPER); d = ImageDraw.Draw(im)
    d.rectangle([8, 8, Wt - 8, Ht - 8], outline=LINE, width=4)
    X, Y = draw_ga(s, D, C, 80, 230, im)
    centreline(d, X, Y, C, route, path, at, ch); widths(d, X, Y, C, D, route, path, at)
    secs = section_marks(d, X, Y, C, s, D); place_labels(d, X, Y, C, s, D, P_, SQ)
    fp = font(20, True)
    for nm, q, el, what in PORTS[s]:
        n = SL[s][1]; k = len(grid) // n; col, row = COLS.index(q[0]), int(q[1:]) - 1
        cx, cy = X(col * k + k / 2), (Y(0) - 60 if row == 0 else Y(H) + 60) if q[0] not in 'AH' or row in (0, n - 1) else Y(row * k + k / 2)
        if q[0] in 'AH' and 0 < row < n - 1: cx = X(0) - 70 if q[0] == 'A' else X(W) + 70
        lab = f'PORTAL {nm}  FL {el:+d}  ({what})'; tw = d.textlength(lab, font=fp)
        d.rectangle([cx - tw / 2 - 8, cy - 16, cx + tw / 2 + 8, cy + 16], fill=(255, 236, 150), outline=LINE, width=2); d.text((cx, cy), lab, font=fp, fill=LINE, anchor='mm')
    title(d, 24, 24, Wt - 48, 140, s, f'SHEET {s}-01   GENERAL ARRANGEMENT PLAN', f'1 cell = 5 u ({C / U:.0f} px/u)')
    x = W * C + 180; y = legend_box(d, x, 240); scalebar(d, x, y + 40, C)
    pcs = ', '.join(v.split('.')[1] for v in D['pcs']) or 'none (see S5)'
    notes = [f'Rest points (pin cushions) at stations {pcs}.', 'Chainage follows the plan route table (cumulative distance); between stations it is interpolated along the drawn centreline.',
             'Clear widths are measured on the map grid (5 u steps) across the path at each station.', 'Levels are per 20 u square (10 u in S1 and S6); intermediate grades: see the profile, sheet 02.']
    if s == 'S4': notes.append('The keep stacks several levels inside its squares: this plan shows the main surface; the stacked levels are in the sections, sheet 03.')
    y += 110; d.text((x, y), 'NOTES', font=font(20, True), fill=LINE); y += 30
    for t in notes:
        for ln in wrap(d, '- ' + t, font(16), 780): d.text((x, y), ln, font=font(16), fill=LINE); y += 22
    return im, (route, path, at, ch)


def sheet_profile(s, D, rt):
    route, path, at, ch = rt; ev = D['elev']; n = SL[s][1]; k = len(D['map']) // n
    pts = [(ch[i], ev[p[0] // k][p[1] // k]) for i, p in enumerate(path) if p]
    L = max(c for c, _ in pts); zl, zh = min(z for _, z in pts), max(z for _, z in pts)
    if s == 'S6': zh = max(zh, 40)
    zl -= 5; zh += 8; Wt = 3000; gx0, gx1 = 140, Wt - 120; gy0, gy1 = 220, 900; vex = (gx1 - gx0) / L / ((gy1 - gy0) / (zh - zl))
    im = Image.new('RGB', (Wt, 2100), PAPER); d = ImageDraw.Draw(im); d.rectangle([8, 8, Wt - 8, 2092], outline=LINE, width=4)
    title(d, 24, 24, Wt - 48, 140, s, f'SHEET {s}-02   LONGITUDINAL PROFILE AND STATION SCHEDULE', f'H 1:1, V x{1 / vex:.1f}' if vex else '')
    PX = lambda c: gx0 + (c / L) * (gx1 - gx0); PY = lambda z: gy1 - (z - zl) / (zh - zl) * (gy1 - gy0)
    f = font(15)
    for z in range(int(math.ceil(zl / 10) * 10), int(zh) + 1, 10):
        d.line([(gx0, PY(z)), (gx1, PY(z))], fill=(215, 215, 210)); d.text((gx0 - 10, PY(z)), f'{z:+d}', font=f, fill=LINE, anchor='rm')
    for c in range(0, int(L) + 1, 50):
        d.line([(PX(c), gy0), (PX(c), gy1)], fill=(215, 215, 210)); d.text((PX(c), gy1 + 10), f'{c // 1000}+{c % 1000:03d}', font=f, fill=LINE, anchor='ma')
    # ground (rock) below the invert, then the invert line
    poly = [(PX(c), PY(z)) for c, z in pts]
    d.polygon(poly + [(poly[-1][0], gy1), (poly[0][0], gy1)], fill=ROCK)
    d.line(poly, fill=LINE, width=4)
    # roof where the plan states a height
    f_b = font(14, True); prev = None
    for v in route:
        i = at[v['id']]; p = path[i]
        if not p: continue
        c = ch[i]; z = ev[p[0] // k][p[1] // k]; wv, hv, box = stated_dims(v['text'])
        d.line([(PX(c), PY(z)), (PX(c), PY(z) - 30)], fill=RED, width=2); d.text((PX(c), PY(z) - 34), v['id'].split('.')[1], font=f_b, fill=RED, anchor='mb')
        if hv: d.line([(PX(c) - 14, PY(z + hv)), (PX(c) + 14, PY(z + hv))], fill=BLUE, width=3); d.text((PX(c) + 16, PY(z + hv)), f'roof +{hv:g}', font=font(12), fill=BLUE, anchor='lm')
        if prev and c > prev[0]:
            gr = (z - prev[1]) / (c - prev[0]) * 100
            if abs(gr) >= 0.5: d.text(((PX(c) + PX(prev[0])) / 2, (PY(z) + PY(prev[1])) / 2 + 22), f'{gr:+.1f}%', font=font(12), fill=(90, 90, 90), anchor='mm')
        prev = (c, z)
    d.text((gx0, gy0 - 30), 'Invert (floor) level along the centreline. Blue ticks: roof heights where the plan states them. Gradients between stations in %.', font=font(17), fill=LINE)
    # station schedule
    y = 1000; cols = [(140, 'STN'), (230, 'CH'), (330, 'SQ'), (400, 'FL'), (480, 'WIDTH'), (570, 'BEAT'), (660, 'DESCRIPTION (plan route table)')]
    for x, h in cols: d.text((x, y), h, font=font(16, True), fill=LINE)
    d.line([(130, y + 26), (Wt - 130, y + 26)], fill=LINE, width=2); y += 34; fr = font(15)
    for v in route:
        i = at[v['id']]; p = path[i]; parts = [x.strip() for x in v['text'].split('|')]
        beat = parts[1] if len(parts) > 1 else ''
        q = next((path[j] for j in (i + 1, i - 1) if 0 <= j < len(path) and path[j]), None) if p else None
        wd = f'{width_across(D["map"], D["legend"], p[0], p[1], q[0] - p[0], q[1] - p[1])[0] * U:.0f}' if p and q else '-'
        row = [v['id'].split('.')[1], f'{ch[i]:.0f}', v['sq'][0], f'{v["elev"]:+.0f}' if v['elev'] is not None else '', wd, beat]
        for (x, _), val in zip(cols, row): d.text((x, y), val, font=fr, fill=LINE)
        ln = wrap(d, parts[0], fr, Wt - 660 - 150)
        for j, l in enumerate(ln[:2]): d.text((660, y + j * 20), l, font=fr, fill=LINE)
        y += 20 * min(2, len(ln)) + 6
        if y > 2060: break
    return im.crop((0, 0, Wt, min(2100, y + 40)))


def sheet_sections(s, D, rt):
    """Typical cross-sections at the stations: the tunnel's own stated width and height (route table text),
    else the width measured on the map; floor level from the elevation grid. One scale for the whole sheet."""
    route, path, at, ch = rt; grid = D['map']; lg = D['legend']; n = SL[s][1]; k = len(grid) // n; ev = D['elev']
    secs = []
    for v in route:
        txt = v['text'].split('|')[0]; wv, hv, box = stated_dims(txt)
        i = at[v['id']]; p = path[i]
        q = next((path[j] for j in (i + 1, i - 1) if 0 <= j < len(path) and path[j]), None) if p else None
        mw = width_across(grid, lg, p[0], p[1], q[0] - p[0], q[1] - p[1])[0] * U if p and q else None
        src = 'stated' if wv else 'map'
        if box and not wv: wv = min(box); src = f'room {box[0]:g} x {box[1]:g}'
        if not (wv or hv): continue
        secs.append((v, wv or mw, src if wv else 'map', hv, ev[p[0] // k][p[1] // k] if p else v['elev'], ch[i]))
    Wt = 3000; cols = 4; pw, ph = 690, 520
    rows_n = max(1, math.ceil(len(secs) / cols)); Ht = 220 + rows_n * (ph + 20) + 40
    xs_lines = sum(len(b.split('\n')) + 1 for b in D['xs']); Ht += 60 + xs_lines * 19
    im = Image.new('RGB', (Wt, Ht), PAPER); d = ImageDraw.Draw(im); d.rectangle([8, 8, Wt - 8, Ht - 8], outline=LINE, width=4)
    maxw = max([w for _, w, _, _, _, _ in secs] + [1]); maxh = max([h for *_, h, _, _ in [(a, b, c, d_, e, f) for a, b, c, d_, e, f in secs] if h] + [3])
    pxu = min(48, (pw - 220) / maxw, (ph - 190) / (maxh + 1.2))
    title(d, 24, 24, Wt - 48, 140, s, f'SHEET {s}-03   TYPICAL CROSS-SECTIONS AT STATIONS', f'all sections 1 u = {pxu:.0f} px')
    f = font(15, True); fs = font(13)
    for idx, (v, w, src, h, fl, c) in enumerate(secs):
        x0 = 40 + (idx % cols) * (pw + 15); y0 = 200 + (idx // cols) * (ph + 20)
        d.rectangle([x0, y0, x0 + pw, y0 + ph], outline=(200, 200, 200))
        gy = y0 + ph - 120; cx = x0 + pw / 2; bw = w * pxu; bh = (h or 3.0) * pxu
        top = gy - bh - 40
        d.rectangle([cx - bw / 2 - 60, top, cx + bw / 2 + 60, gy + 40], fill=ROCK)
        for tt in range(0, int(bw + 120 + bh + 80), 10):
            xa, ya, xb, yb = cx - bw / 2 - 60 + tt, gy + 40, cx - bw / 2 - 60 + tt - (bh + 80), top
            xl = cx - bw / 2 - 60
            if xb < xl: yb = ya - (xa - xl); xb = xl
            if xa > cx + bw / 2 + 60: ya -= xa - (cx + bw / 2 + 60); xa = cx + bw / 2 + 60
            if xa > xb: d.line([(xa, ya), (xb, yb)], fill=HATCH)
        d.rectangle([cx - bw / 2, gy - bh, cx + bw / 2, gy], fill=PAPER)
        d.line([(cx - bw / 2, gy - bh), (cx - bw / 2, gy), (cx + bw / 2, gy), (cx + bw / 2, gy - bh)], fill=LINE, width=4)
        if h: d.line([(cx - bw / 2, gy - bh), (cx + bw / 2, gy - bh)], fill=LINE, width=4)
        else:
            dashed(d, (cx - bw / 2, gy - bh), (cx + bw / 2, gy - bh), (120, 120, 120), 2, 8, 6)
            d.text((cx, gy - bh - 6), 'roof height not stated', font=fs, fill=(120, 120, 120), anchor='mb')
        dim_line(d, (cx - bw / 2, gy + 18), (cx + bw / 2, gy + 18), f'{w:g}' + ('' if src == 'stated' else f' ({src})'), f, BLUE)
        if h: dim_line(d, (cx + bw / 2 + 22, gy), (cx + bw / 2 + 22, gy - bh), f'{h:g}', f, BLUE)
        # doll for scale (1.2 u)
        dh = 1.2 * pxu; d.rectangle([cx - bw / 2 + 6, gy - dh, cx - bw / 2 + 6 + 0.5 * pxu, gy], outline=(90, 90, 90))
        d.text((x0 + 12, y0 + 10), f"SECTION AT {v['id'].split('.')[1]}   {v['sq'][0]}   CH {c:.0f}   FL {fl:+.0f}", font=font(17, True), fill=LINE)
        for j, l in enumerate(wrap(d, v['text'].split('|')[0], fs, pw - 24)[:3]): d.text((x0 + 12, gy + 46 + j * 17), l, font=fs, fill=(70, 70, 70))
    y = 200 + rows_n * (ph + 20) + 20
    d.text((60, y), 'Sections use the tunnel size the plan states for that station; "(map)" marks a width measured on the 5 u map grid. '
           'The small outline is the doll (1.2 u) for scale.', font=font(16), fill=LINE); y += 36
    d.text((60, y), "THE PLAN'S OWN SECTION NOTES (verbatim)", font=font(20, True), fill=LINE); y += 32
    for blk in D['xs']:
        for ln in blk.split('\n'): d.text((60, y), ln, font=font(15, mono=True), fill=LINE); y += 19
        y += 19
    return im


def sheet_place(i, s, t, q, D, rt, P_, SQ):
    route, path, at, ch = rt; n = SL[s][1]; grid = D['map']; k = len(grid) // n
    col, row = COLS.index(q[0]), int(q[1:]) - 1; r = 2 if k == 2 else 1
    win = (max(0, (row - r) * k), min(len(grid), (row + r + 1) * k), max(0, (col - r) * k), min(len(grid[0]), (col + r + 1) * k))
    C = int(min(1500 / (win[3] - win[2]), 1300 / (win[1] - win[0])))
    Wt, Ht = (win[3] - win[2]) * C + 1100, (win[1] - win[0]) * C + 360
    im = Image.new('RGB', (Wt, Ht), PAPER); d = ImageDraw.Draw(im); d.rectangle([8, 8, Wt - 8, Ht - 8], outline=LINE, width=4)
    X, Y = draw_ga(s, D, C, 80, 240, im, window=win, detail=True)
    centreline(d, X, Y, C, route, path, at, ch, window=win); widths(d, X, Y, C, D, route, path, at, window=win, f=font(16, True))
    section_marks(d, X, Y, C, s, D, window=win)
    d.rectangle([X(col * k) - 4, Y(row * k) - 4, X(col * k + k) + 4, Y(row * k + k) + 4], outline=CYAN, width=5)
    title(d, 24, 24, Wt - 48, 150, s, f'DETAIL {i + 1:02d}   {t.upper()}   (square {q})', f'1 cell = 5 u ({C / U:.0f} px/u)')
    x = (win[3] - win[2]) * C + 170; y = 250; f = font(16)
    d.text((x, y), 'SCHEDULE (plan text)', font=font(20, True), fill=LINE); y += 34
    sqs = {f'{COLS[c]}{rr + 1}' for c in range(win[2] // k, win[3] // k) for rr in range(win[0] // k, win[1] // k)}
    items = sorted([v for v in D['ids'].values() if v['type'] in 'RAQHVD' and v['sq'] and v['sq'][0] in sqs], key=lambda v: (v['sq'][0] != q, v['id']))
    for v in items:
        if y > Ht - 140: d.text((x, y), '(continued on the area key)', font=f, fill=LINE); break
        lines = wrap(d, v['text'].split(' | ')[0], f, 800)[:3 if v['sq'][0] == q else 1]
        d.text((x, y), f"{v['id'].split('.')[1]}  {v['sq'][0]}", font=font(15, True), fill=RED if v['type'] == 'R' else LINE)
        for j, l in enumerate(lines): d.text((x + 110, y + j * 20), l, font=f, fill=LINE if v['sq'][0] == q else (110, 110, 110))
        y += 20 * len(lines) + 6
    scalebar(d, 90, Ht - 80, C)
    return im


def ref_plan(s, t, q, D, out):
    """Clean, text-free detail plan for image references: walls, rock hatch, symbols, the place outlined."""
    n = SL[s][1]; grid = D['map']; k = len(grid) // n
    col, row = COLS.index(q[0]), int(q[1:]) - 1; r = 2 if k == 2 else 1
    win = (max(0, (row - r) * k), min(len(grid), (row + r + 1) * k), max(0, (col - r) * k), min(len(grid[0]), (col + r + 1) * k))
    C = int(min(1400 / (win[3] - win[2]), 1400 / (win[1] - win[0])))
    im = Image.new('RGB', ((win[3] - win[2]) * C + 40, (win[1] - win[0]) * C + 40), PAPER); d = ImageDraw.Draw(im)
    X, Y = draw_ga(s, D, C, 20, 20, im, window=win, clean=True)
    d.rectangle([X(col * k) - 4, Y(row * k) - 4, X(col * k + k) + 4, Y(row * k + k) + 4], outline=CYAN, width=6)
    im.save(out)


if __name__ == '__main__':
    data = load(os.path.join(ROOT, 'plans2d', 'PLAN_round5.md'))
    ns = {}; exec(open(os.path.join(ROOT, 'plates', 'plates_src.py')).read(), ns); P_, SQ = ns['P'], ns['SQ']
    only = sys.argv[sys.argv.index('--slice') + 1].split(',') if '--slice' in sys.argv else list(SL)
    os.makedirs(OUT, exist_ok=True); os.makedirs(os.path.join(OUT, 'places'), exist_ok=True)
    for s in only:
        D = data[s]
        ga, rt = sheet_ga(s, D, P_, SQ); ga.save(os.path.join(OUT, f'{s}-01_GA_plan.png'))
        sheet_profile(s, D, rt).save(os.path.join(OUT, f'{s}-02_profile.png'))
        sheet_sections(s, D, rt).save(os.path.join(OUT, f'{s}-03_sections.png'))
        if '--places' in sys.argv:
            for i, (sl, t, _) in enumerate(P_):
                if sl != s or not SQ.get(t): continue
                sheet_place(i, s, t, SQ[t], D, rt, P_, SQ).save(os.path.join(OUT, 'places', f"{i + 1:02d}_{s}_{re.sub(r'[^A-Za-z0-9]+', '_', t).strip('_')}.png"))
        if '--refs' in sys.argv:
            os.makedirs(os.path.join(ROOT, 'plates', 'refviews'), exist_ok=True)
            for i, (sl, t_, _) in enumerate(P_):
                if sl == s and SQ.get(t_): ref_plan(s, t_, SQ[t_], D, os.path.join(ROOT, 'plates', 'refviews', f'{i + 1:02d}_plan.png'))
        print(s, 'done')
