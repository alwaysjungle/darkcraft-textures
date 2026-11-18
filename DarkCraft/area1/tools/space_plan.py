#!/usr/bin/env python3
"""Top-down space plan of Area 1, drawn from the six slice files (the plan as it stands).

  python3 tools/space_plan.py --round N      # writes renders/roundN/space_plan.png

Surface: the four quarters stitched on the shared 1600 x 1200 grid (one map char = 25 units),
tinted by the elevation grids and hill-shaded. Left: S1 underground and S2 lift (local grids).
Bottom: the critical-path height profile, from the wake point to the gate, built from the route tables.
"""
import os, re, sys
from PIL import Image, ImageDraw, ImageFont
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FD = '/usr/share/fonts/truetype/dejavu/'
F = lambda n, b=False: ImageFont.truetype(FD + ('DejaVuSans-Bold.ttf' if b else 'DejaVuSans.ttf'), n)
COLS = check.COLS

def lerp(a, b, t): return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))
RAMP = [(-240, (52, 40, 30)), (-170, (92, 70, 48)), (0, (70, 128, 52)), (40, (96, 158, 60)), (100, (128, 182, 72)),
        (180, (156, 186, 96)), (260, (160, 160, 128)), (400, (176, 174, 168)), (500, (214, 212, 206))]
UG = [(0.0, (34, 28, 24)), (0.5, (92, 66, 44)), (1.0, (168, 128, 82))]
REL = None  # (emin, emax) when drawing an underground slice
def ramp(e):
    if REL:
        t = max(0, min(1, (e - REL[0]) / max(1, REL[1] - REL[0])))
        for (t0, c0), (t1, c1) in zip(UG, UG[1:]):
            if t <= t1: return lerp(c0, c1, (t - t0) / (t1 - t0))
        return UG[-1][1]
    for (e0, c0), (e1, c1) in zip(RAMP, RAMP[1:]):
        if e <= e1: return lerp(c0, c1, max(0, min(1, (e - e0) / (e1 - e0))))
    return RAMP[-1][1]

KEYS = [('road|path|lane|trail|track|street|causeway|stair', (222, 202, 150)),
        ('water|river|stream|creek|pool|sea|lake|fen|marsh|shallow|weir|fall', (72, 122, 176)),
        ('cliff|rock|tor|crag|slate|scarp|monolith|basalt|stone|wall|ledge', (104, 106, 100)),
        ('wood|forest|tree|grove|canopy', (44, 96, 46)), ('hedge|bramble|thorn|snare', (58, 110, 50)),
        ('ring|burn|ash|char|scorch|clamp', (52, 46, 42)), ('mine|cave|cellar|tunnel|grotto', (40, 34, 30)),
        ('resin|amber|sap', (214, 140, 40)), ('field|meadow|flower|glade', (150, 196, 86))]
BASE = {'L': (226, 204, 110), '#': (58, 60, 54), '_': (22, 22, 28), '~': (110, 66, 22), '=': (190, 150, 100), '^': (214, 194, 150),
        'H': (132, 92, 56), 'D': (120, 60, 30), 'o': (150, 104, 72), 'x': (236, 196, 60)}

def legend_map(text):
    sec = check.split_sections(text).get(1, [])
    out = {}
    for m in re.finditer(r'`([a-z])`\s*[=:–-]?\s*([^`·;|]+)', '\n'.join(sec)):
        out.setdefault(m.group(1), m.group(2).strip().lower())
    return out

def lower_colour(ch, leg):
    d = leg.get(ch, '')
    for pat, c in KEYS:
        if re.search(pat, d): return c
    return (176, 190, 120)

def names_by_square(text):
    """square -> list of (ID, short name) from structures (6), bosses (9), NPC/pin cushions (10)."""
    out = {}
    sec = check.split_sections(text)
    for n in (6, 9, 10):
        for head, rows in check.tables(sec.get(n, [])):
            h = [x.lower() for x in head]
            if 'square' not in h: continue
            si = h.index('square')
            for r in rows:
                if len(r) <= si: continue
                sq = re.match(r'([A-P]\d{1,2})', r[si] or '')
                if not sq: continue
                txt = next((c for c in r[si + 1:] if len(re.findall(r'[A-Za-z]{2,}', c)) >= 1 and not re.match(r'\s*[-+\d]', c) and not re.fullmatch(r'(rest|reveal|teach|test|twist|yes|no)', c.lower())), '')
                nm = re.split(r'[:,(;]| - | – ', re.sub(r'\*', '', txt))[0].strip()
                out.setdefault(sq.group(1), []).append((r[0], nm[:28]))
    return out

def route(text):
    sec = check.split_sections(text).get(3, [])
    for head, rows in check.tables(sec):
        h = [x.lower() for x in head]
        if 'square' in h and 'cumulative distance' in h:
            si, ei, ci = h.index('square'), h.index('elev') if 'elev' in h else None, h.index('cumulative distance')
            out = []
            for r in rows:
                try:
                    sq = re.match(r'([A-P])(\d{1,2})', r[si]); cd = float(re.findall(r'-?\d+\.?\d*', r[ci])[0])
                    el = float(re.findall(r'-?\d+\.?\d*', r[ei])[0]) if ei is not None else None
                    out.append((sq.group(1), int(sq.group(2)), el, cd, r[0], r[h.index('what happens')] if 'what happens' in h else ''))
                except Exception:
                    pass
            return out
    return []

def outlined(dr, xy, s, font, fill=(255, 255, 255), w=2):
    x, y = xy
    for dx in range(-w, w + 1):
        for dy in range(-w, w + 1):
            if dx or dy: dr.text((x + dx, y + dy), s, font=font, fill=(10, 10, 10))
    dr.text(xy, s, font=font, fill=fill)

def glyph(dr, ch, x, y, c):
    r = c // 2; m = (x + r, y + r)
    if ch == 'E': dr.ellipse([m[0] - 3, m[1] - 3, m[0] + 3, m[1] + 3], fill=(214, 40, 40))
    elif ch == 'T': dr.polygon([(m[0], m[1] - 5), (m[0] - 5, m[1] + 4), (m[0] + 5, m[1] + 4)], fill=(250, 140, 20), outline=(60, 30, 0))
    elif ch == '$': dr.polygon([(m[0], m[1] - 5), (m[0] + 5, m[1]), (m[0], m[1] + 5), (m[0] - 5, m[1])], fill=(255, 214, 40), outline=(90, 60, 0))
    elif ch == '?': dr.text((x + 3, y - 1), '?', font=F(c - 2, True), fill=(200, 120, 255))
    elif ch == '+': dr.ellipse([m[0] - 7, m[1] - 7, m[0] + 7, m[1] + 7], fill=(255, 150, 190), outline=(255, 255, 255), width=2)
    elif ch == 'N': dr.ellipse([m[0] - 6, m[1] - 6, m[0] + 6, m[1] + 6], fill=(60, 220, 230), outline=(0, 60, 70), width=2)
    elif ch == 'b': dr.ellipse([m[0] - 8, m[1] - 8, m[0] + 8, m[1] + 8], outline=(230, 30, 30), width=3)
    elif ch == 'B': dr.ellipse([m[0] - 11, m[1] - 11, m[0] + 11, m[1] + 11], fill=(150, 0, 20), outline=(255, 60, 60), width=3)
    elif ch == 'L':
        import math
        pts = [(m[0] + (9 if k % 2 == 0 else 4) * math.cos(math.pi / 2 + k * math.pi / 5), m[1] - (9 if k % 2 == 0 else 4) * math.sin(math.pi / 2 + k * math.pi / 5)) for k in range(10)]
        dr.polygon(pts, fill=(255, 240, 80), outline=(80, 60, 0))
    elif ch == 'O': dr.rectangle([m[0] - 6, m[1] - 6, m[0] + 6, m[1] + 6], fill=(10, 10, 10), outline=(255, 255, 255), width=2)
    elif ch == '>': dr.polygon([(m[0] - 5, m[1] - 5), (m[0] + 6, m[1]), (m[0] - 5, m[1] + 5)], fill=(255, 255, 255), outline=(0, 0, 0))
    elif ch == '@': dr.ellipse([m[0] - 7, m[1] - 7, m[0] + 7, m[1] + 7], fill=(120, 255, 120), outline=(0, 0, 0), width=2)

def draw_grid_map(dr, ox, oy, rows, elev, sq_chars, c, leg, cols, nrows):
    """rows: map lines; elev: 2-D list per square; sq_chars: chars per square side."""
    H, W = len(rows), max(len(r) for r in rows)
    def e_at(i, j):  # bilinear between square centres
        fi, fj = (i + .5) / sq_chars - .5, (j + .5) / sq_chars - .5
        i0, j0 = int(max(0, min(len(elev) - 1, fi // 1))), int(max(0, min(len(elev[0]) - 1, fj // 1)))
        i1, j1 = min(len(elev) - 1, i0 + 1), min(len(elev[0]) - 1, j0 + 1)
        ti, tj = max(0, min(1, fi - i0)), max(0, min(1, fj - j0))
        a = elev[i0][j0] * (1 - tj) + elev[i0][j1] * tj; b = elev[i1][j0] * (1 - tj) + elev[i1][j1] * tj
        return a * (1 - ti) + b * ti
    E = [[e_at(i, j) for j in range(W)] for i in range(H)]
    span = max(1, max(max(r) for r in E) - min(min(r) for r in E))
    for i, line in enumerate(rows):
        for j, ch in enumerate(line.ljust(W)):
            e = E[i][j]
            gx = E[i][min(W - 1, j + 1)] - E[i][max(0, j - 1)]; gy = E[min(H - 1, i + 1)][j] - E[max(0, i - 1)][j]
            shade = max(.7, min(1.25, 1 + (gy - gx) * 6 / span))
            col = BASE.get(ch) or (lower_colour(ch, leg) if ch.islower() and ch != 'x' and ch != 'o' else ramp(e))
            col = tuple(max(0, min(255, int(v * (shade if ch in '.EToN$?+bBL>@' or ch.islower() else 1)))) for v in col)
            x, y = ox + j * c, oy + i * c
            dr.rectangle([x, y, x + c - 1, y + c - 1], fill=col)
            if ch == '#': dr.line([x, y + c - 1, x + c - 1, y], fill=(40, 42, 38))
            if ch == '^': dr.line([x + 3, y + c - 4, x + c // 2, y + 3, x + c - 4, y + c - 4], fill=(120, 100, 70), width=2)
    for i, line in enumerate(rows):
        for j, ch in enumerate(line):
            if ch in 'ET$?+N>@': glyph(dr, ch, ox + j * c, oy + i * c, c)
    # square grid
    s = sq_chars * c
    for k in range(len(cols) + 1): dr.line([ox + k * s, oy, ox + k * s, oy + H * c], fill=(255, 255, 255, 60) if False else (30, 30, 30), width=1)
    for k in range(nrows + 1): dr.line([ox, oy + k * s, ox + W * c, oy + k * s], fill=(30, 30, 30), width=1)

TAG = {'L': 'landmark', 'b': 'field boss', 'B': 'GATE BOSS', 'N': 'NPC', 'O': 'dungeon', 'x': 'lift house'}
PREF = {'L': '.A', 'b': '.E', 'B': '.E', 'N': '.N', 'O': '.A', 'x': '.A'}

def clusters(dr, rows, ox, oy, c, k, sqname, nb, small=False):
    seen = set()
    for i, line in enumerate(rows):
        for j, ch in enumerate(line):
            if ch not in 'LbBNOx' or (i, j) in seen: continue
            st, cl = [(i, j)], []
            seen.add((i, j))
            while st:
                a, b = st.pop(); cl.append((a, b))
                for da, db in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    u, v = a + da, b + db
                    if 0 <= u < len(rows) and 0 <= v < len(rows[u]) and rows[u][v] == ch and (u, v) not in seen:
                        seen.add((u, v)); st.append((u, v))
            ci = sum(a for a, _ in cl) / len(cl); cj = sum(b for _, b in cl) / len(cl)
            x, y = ox + cj * c, oy + ci * c
            if ch != 'N': glyph(dr, ch, int(x), int(y), c)
            sqs = {sqname(b, a) for a, b in cl}
            cand = [n for q in sqs for n in nb.get(q, [])]
            nm = next((n for i_, n in cand if PREF[ch] in i_ and n), '')
            if small: continue
            outlined(dr, (int(x) + c + 2, int(y) - 2), f'{TAG[ch]}: {nm}' if nm else TAG[ch], F(12, True))

def main():
    global REL
    rnd = sys.argv[sys.argv.index('--round') + 1] if '--round' in sys.argv else '0'
    ORDER = ['S1', 'S2', 'S3', 'S4', 'S5', 'S6']
    T = {s: check.read(s) for s in ORDER}
    D = {s: check.parse(s, t, []) for s, t in T.items() if t}
    names = {s: (re.search(r'^# S\d: (.+)$', T[s] or '', re.M) or [None, s])[1].strip() for s in ORDER}
    TILE, GX, GY, TOP = 480, 560, 600, 110
    W, Hh = 40 + 3 * GX, TOP + 2 * GY + 420
    img = Image.new('RGB', (W, Hh), (22, 22, 22)); dr = ImageDraw.Draw(img)
    outlined(dr, (20, 16), f'DarkCraft Area 1: space plan (round {rnd}, the plan as it stands)', F(28, True))
    dr.text((22, 54), 'All six slices are underground, in route order, each on its own grid (drawn from the slice maps, elevation grids and route tables). '
            'Ground tint is elevation within each slice: dark low, warm high. Red is the critical path; > marks a port.', font=F(14), fill=(200, 200, 190))
    pos = {}
    for k, s in enumerate(ORDER):
        ox, oy = 40 + (k % 3) * GX, TOP + (k // 3) * GY
        d = D.get(s) or {}; cf = check.cfg(s); rws = d.get('map') or []; ev = d.get('elev') or [[0]]
        lo, hi = min(min(r) for r in ev), max(max(r) for r in ev)
        outlined(dr, (ox, oy - 4), f'{s}  {names[s]}', F(17, True), (255, 236, 190))
        dr.text((ox, oy + 20), f'{cf["cols"]} x {cf["rows"]} squares of {cf["sq"]} units ({cf["cols"] * cf["sq"]} x {cf["rows"] * cf["sq"]}); ground {lo} to {hi}', font=F(12), fill=(190, 190, 180))
        if not rws:
            dr.rectangle([ox, oy + 42, ox + TILE, oy + 42 + TILE], outline=(90, 90, 90)); dr.text((ox + 20, oy + 60), '(not designed yet)', font=F(14), fill=(160, 160, 160)); continue
        c = TILE // len(rws); kk = len(rws) // cf['rows']
        REL = (lo, hi)
        draw_grid_map(dr, ox, oy + 42, rws, ev, kk, c, legend_map(T[s] or ''), COLS[:cf['cols']], cf['rows'])
        clusters(dr, rws, ox, oy + 42, c, kk, lambda j, i, kk=kk: f'{COLS[j // kk]}{i // kk + 1}', names_by_square(T[s] or ''))
        for k2 in range(cf['cols']): dr.text((ox + k2 * kk * c + kk * c // 2 - 4, oy + 44 + TILE), COLS[k2], font=F(11), fill=(200, 200, 190))
        rt = route(T[s] or '')
        pts = [(ox + COLS.index(a) * kk * c + kk * c // 2, oy + 42 + (b - 1) * kk * c + kk * c // 2) for a, b, *_ in rt]
        pts = [p for i, p in enumerate(pts) if i == 0 or p != pts[i - 1]]
        if len(pts) > 1: dr.line(pts, fill=(255, 50, 40), width=4, joint='curve')
        dr.rectangle([ox, oy + 42, ox + len(rws[0]) * c, oy + 42 + len(rws) * c], outline=(230, 230, 220), width=2)
        pos[s] = (ox, oy)
    REL = None
    # port links between tiles
    for a, b, lab in (('S1', 'S2', 'P1 -580'), ('S2', 'S3', 'P2 -540'), ('S3', 'S4', 'P3 -500'), ('S4', 'S5', 'P4 -380'), ('S5', 'S6', 'P5 -360')):
        if a in pos and b in pos:
            (ax, ay), (bx, by) = pos[a], pos[b]
            if ay == by: x0, y0, x1, y1 = ax + TILE + 6, ay + 42 + TILE // 2, bx - 6, by + 42 + TILE // 2
            else: x0, y0, x1, y1 = ax + TILE // 2, ay + 42 + TILE + 18, bx + TILE // 2, by - 30
            dr.line([x0, y0, x1, y1], fill=(255, 220, 90), width=3); outlined(dr, ((x0 + x1) // 2 - 28, (y0 + y1) // 2 - 18), lab, F(12, True), (255, 220, 90))
    # legend
    ly = TOP + 2 * GY - 40; items = [('@', 'wake point'), ('+', 'pin cushion'), ('E', 'enemy'), ('T', 'trap / hazard'), ('$', 'item'), ('?', 'secret'),
                                    ('N', 'friendly NPC'), ('b', 'elite / mini-boss'), ('B', 'area boss'), ('L', 'landmark'), ('O', 'side area'), ('>', 'port')]
    for k, (ch, t) in enumerate(items):
        x, y = 40 + (k % 6) * 140, ly + (k // 6) * 24
        glyph(dr, ch, x, y, 18); dr.text((x + 24, y), t, font=F(12), fill=(220, 220, 210))
    x = 40 + 6 * 140
    for col, t in (((22, 22, 28), 'drop'), ((58, 60, 54), 'solid'), ((110, 66, 22), 'resin'), ((150, 104, 72), 'building'), ((236, 196, 60), 'lift')):
        dr.rectangle([x, ly, x + 16, ly + 16], fill=col, outline=(200, 200, 200)); dr.text((x + 22, ly), t, font=F(12), fill=(220, 220, 210)); x += 100
    # critical-path height profile S1..S6
    px0, py0, pw, ph = 80, TOP + 2 * GY + 40, W - 140, 250
    outlined(dr, (px0, py0 - 32), 'Critical path height profile: wake (S1) to the lift-house doors (S6) and the reveal', F(16, True), (255, 236, 190))
    seq, off = [], 0
    for s in ORDER:
        rt = [r for r in route(T[s] or '') if r[2] is not None]
        if not rt: continue
        for r in rt: seq.append((off + r[3], r[2], s))
        off += rt[-1][3] + 10
    dr.rectangle([px0, py0, px0 + pw, py0 + ph], fill=(30, 30, 30), outline=(120, 120, 110))
    if seq:
        emin, emax, dmax = -650, 80, max(1, seq[-1][0])
        X = lambda d: px0 + d / dmax * pw; Y = lambda e: py0 + ph - (e - emin) / (emax - emin) * ph
        for e in (-600, -500, -400, -300, -200, -100, 0):
            dr.line([px0, Y(e), px0 + pw, Y(e)], fill=(55, 55, 52)); dr.text((px0 - 46, Y(e) - 8), f'{e:+d}', font=F(11), fill=(170, 170, 160))
        dr.line([px0, Y(0), px0 + pw, Y(0)], fill=(110, 170, 90), width=2); dr.text((px0 + 4, Y(0) - 16), 'surface 0: the reveal', font=F(11), fill=(150, 210, 120))
        dr.line([(X(d), Y(e)) for d, e, _ in seq], fill=(255, 70, 60), width=3)
        last = None
        for d, e, s in seq:
            if s != last:
                dr.line([X(d), py0, X(d), py0 + ph], fill=(120, 120, 110)); outlined(dr, (X(d) + 4, py0 + 4), s, F(13, True), (255, 236, 190)); last = s
        dr.text((px0, py0 + ph + 6), f'route length along the route tables: {int(dmax)} units (horizontal not to scale with height)', font=F(12), fill=(180, 180, 170))
    out = os.path.join(ROOT, 'renders', f'round{rnd}'); os.makedirs(out, exist_ok=True)
    p = os.path.join(out, 'space_plan.png'); img.save(p, optimize=True); print('saved', p, img.size)

if __name__ == '__main__':
    main()
