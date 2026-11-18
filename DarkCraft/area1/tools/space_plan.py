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
def ramp(e):
    for (e0, c0), (e1, c1) in zip(RAMP, RAMP[1:]):
        if e <= e1: return lerp(c0, c1, max(0, min(1, (e - e0) / (e1 - e0))))
    return RAMP[-1][1]

KEYS = [('road|path|lane|trail|track|street|causeway|stair', (222, 202, 150)),
        ('water|river|stream|creek|pool|sea|lake|fen|marsh|shallow|weir|fall', (72, 122, 176)),
        ('cliff|rock|tor|crag|slate|scarp|monolith|basalt|stone|wall|ledge', (104, 106, 100)),
        ('wood|forest|tree|grove|canopy', (44, 96, 46)), ('hedge|bramble|thorn|snare', (58, 110, 50)),
        ('ring|burn|ash|char|scorch|clamp', (52, 46, 42)), ('mine|cave|cellar|tunnel|grotto', (40, 34, 30)),
        ('resin|amber|sap', (214, 140, 40)), ('field|meadow|flower|glade', (150, 196, 86))]
BASE = {'L': (226, 204, 110), '#': (58, 60, 54), '_': (22, 22, 28), '~': (64, 112, 168), '=': (190, 150, 100), '^': (214, 194, 150),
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
    rnd = sys.argv[sys.argv.index('--round') + 1] if '--round' in sys.argv else '0'
    T = {s: check.read(s) for s in ('S1', 'S2', 'S3', 'S4', 'S5', 'S6')}
    D = {s: check.parse(s, t, []) for s, t in T.items() if t}
    names = {s: (re.search(r'^# S\d: (.+)$', T[s] or '', re.M) or [None, s])[1].strip() for s in T}
    c = 18; SX, SY = 470, 104; LW = 16
    W, Hh = SX + 64 * c + 40, SY + 48 * c + 330
    img = Image.new('RGB', (W, Hh), (24, 26, 24)); dr = ImageDraw.Draw(img)
    outlined(dr, (20, 16), f'DarkCraft Area 1: space plan (round {rnd}, the plan as it stands)', F(28, True))
    dr.text((22, 52), 'Drawn from the six slice files (maps, elevation grids, route tables). Surface: 1600 x 1200 units, squares of 100. '
            'S1 and S2 sit below the surface on their own local grids.', font=F(14), fill=(200, 200, 190))
    # surface composite
    rows = [[' '] * 64 for _ in range(48)]; elev = [[0] * 16 for _ in range(12)]; legs = {}
    for s in ('S3', 'S4', 'S5', 'S6'):
        d = D.get(s) or {}; cf = check.cfg(s); c0, r0 = COLS.index(cf['col0']), cf['row0'] - 1
        legs[s] = legend_map(T[s] or '')
        for i, line in enumerate(d.get('map') or []):
            for j, ch in enumerate(line[:32]): rows[r0 * 4 + i][c0 * 4 + j] = ch
        for i, row in enumerate(d.get('elev') or []):
            for j, v in enumerate(row[:8]): elev[r0 + i][c0 + j] = v
    # per-quarter legend for lowercase: draw quarter by quarter so each uses its own legend
    for s in ('S3', 'S4', 'S5', 'S6'):
        cf = check.cfg(s); c0, r0 = COLS.index(cf['col0']), cf['row0'] - 1
        sub = [''.join(rows[r0 * 4 + i][c0 * 4:c0 * 4 + 32]) for i in range(24)]
        sube = [elev[r0 + i][c0:c0 + 8] for i in range(6)]
        draw_grid_map(dr, SX + c0 * 4 * c, SY + r0 * 4 * c, sub, sube, 4, c, legs[s], COLS[:8], 6)
    for k in range(16): outlined(dr, (SX + k * 4 * c + 30, SY - 22), COLS[k], F(15, True), (230, 230, 220))
    for k in range(12): outlined(dr, (SX - 24, SY + k * 4 * c + 28), str(k + 1), F(15, True), (230, 230, 220))
    dr.rectangle([SX, SY, SX + 64 * c, SY + 48 * c], outline=(240, 240, 230), width=3)
    dr.line([SX + 32 * c, SY, SX + 32 * c, SY + 48 * c], fill=(255, 255, 255), width=4)
    dr.line([SX, SY + 24 * c, SX + 64 * c, SY + 24 * c], fill=(255, 255, 255), width=4)
    for s, (qx, qy) in {'S6': (0, 0), 'S5': (1, 0), 'S3': (0, 1), 'S4': (1, 1)}.items():
        outlined(dr, (SX + qx * 32 * c + 10, SY + qy * 24 * c + 8), f'{s}  {names[s]}', F(17, True), (255, 245, 200))
    # routes on the surface
    def sqc(col, row): return (SX + COLS.index(col) * 4 * c + 2 * c, SY + (row - 1) * 4 * c + 2 * c)
    for s, colr, wd in (('S4', (255, 170, 40), 3), ('S5', (255, 170, 40), 3), ('S3', (255, 40, 40), 5), ('S6', (255, 40, 40), 5)):
        pts = [sqc(a, b) for a, b, *_ in route(T[s] or '')]
        pts = [p for k, p in enumerate(pts) if k == 0 or p != pts[k - 1]]
        if len(pts) > 1: dr.line(pts, fill=colr, width=wd, joint='curve')
    # one marker and one label per connected cluster of special cells
    for s in ('S3', 'S4', 'S5', 'S6'):
        cf = check.cfg(s); c0, r0 = COLS.index(cf['col0']), cf['row0'] - 1
        clusters(dr, (D.get(s) or {}).get('map') or [], SX + c0 * 4 * c, SY + r0 * 4 * c, c, 4,
                 lambda j, i: f'{COLS[c0 + j // 4]}{r0 + i // 4 + 1}', names_by_square(T[s] or ''))
    # left column: S1 and S2
    for s, oy, cc in (('S1', 90, 15), ('S2', 520, 15)):
        d = D.get(s) or {}; cf = check.cfg(s)
        rws = d.get('map') or []; ev = d.get('elev') or [[0]]
        outlined(dr, (20, oy - 4), f'{s}  {names[s]}', F(16, True), (255, 245, 200))
        dr.text((20, oy + 18), f'local grid {cf["cols"]} x {cf["rows"]} squares of 10 units; elevation {min(min(r) for r in ev)} to {max(max(r) for r in ev)}',
                font=F(12), fill=(200, 200, 190))
        if rws:
            k = len(rws) // cf['rows']
            draw_grid_map(dr, 20, oy + 40, rws, ev, k, cc, legend_map(T[s] or ''), COLS[:cf['cols']], cf['rows'])
            clusters(dr, rws, 20, oy + 40, cc, k, lambda j, i, k=k: f'{COLS[j // k]}{i // k + 1}', names_by_square(T[s] or ''), small=True)
    outlined(dr, (20, 800), 'S2 lift: rises 220 units (-180 to +40) and opens', F(13, True), (255, 230, 120))
    outlined(dr, (20, 818), 'into the lift house in surface square D10 (yellow).', F(13, True), (255, 230, 120))
    dr.line([300, 840, SX + 3 * 4 * c + 2 * c, SY + 9 * 4 * c + 2 * c], fill=(255, 220, 60), width=3)
    # legend
    ly = 860; items = [('+', 'pin cushion'), ('E', 'enemy'), ('T', 'trap / hazard'), ('$', 'item'), ('?', 'secret / hidden path'),
                       ('N', 'friendly NPC'), ('b', 'field boss / tutorial elite'), ('B', 'gate boss'), ('L', 'landmark'), ('O', 'optional dungeon'),
                       ('>', 'port / slice exit'), ('@', 'wake point (S1)')]
    outlined(dr, (20, ly), 'Key', F(15, True))
    for k, (ch, t) in enumerate(items):
        x, y = 20 + (k % 2) * 215, ly + 26 + (k // 2) * 26
        glyph(dr, ch, x, y, 18); dr.text((x + 26, y), t, font=F(13), fill=(225, 225, 215))
    y = ly + 26 + 6 * 26 + 4
    for col, t in (((22, 22, 28), 'drop / chasm'), ((58, 60, 54), 'impassable'), ((64, 112, 168), 'water'), ((222, 202, 150), 'road / path (lane legend)'),
                   ((150, 104, 72), 'building / interior')):
        dr.rectangle([20, y, 38, y + 16], fill=col, outline=(200, 200, 200)); dr.text((46, y), t, font=F(13), fill=(225, 225, 215)); y += 22
    dr.line([20, y + 8, 60, y + 8], fill=(255, 40, 40), width=5); dr.text((68, y), 'critical path (route-table squares)', font=F(13), fill=(225, 225, 215)); y += 22
    dr.line([20, y + 8, 60, y + 8], fill=(255, 170, 40), width=3); dr.text((68, y), 'optional quarter loops (S4, S5)', font=F(13), fill=(225, 225, 215)); y += 22
    dr.text((20, y + 4), 'Ground tint = elevation (green low, grey-stone high), hill-shaded.', font=F(12), fill=(180, 180, 170))
    # critical-path height profile
    px0, py0, pw, ph = SX, SY + 48 * c + 60, 64 * c, 220
    outlined(dr, (px0, py0 - 34), 'Critical path height profile: wake (S1) > lift (S2) > highland (S3) > gate ridge (S6) > gate', F(16, True), (255, 245, 200))
    seq, off = [], 0
    for s in ('S1', 'S2', 'S3', 'S6'):
        rt = [r for r in route(T[s] or '') if r[2] is not None]
        if not rt: continue
        for r in rt: seq.append((off + r[3], r[2], s))
        off += rt[-1][3] + 10
    if seq:
        emin, emax, dmax = -240, 470, seq[-1][0]
        X = lambda d: px0 + d / dmax * pw; Y = lambda e: py0 + ph - (e - emin) / (emax - emin) * ph
        dr.rectangle([px0, py0, px0 + pw, py0 + ph], fill=(32, 34, 32), outline=(120, 120, 110))
        for e in (-200, -100, 0, 100, 200, 300, 400):
            dr.line([px0, Y(e), px0 + pw, Y(e)], fill=(58, 60, 56)); dr.text((px0 - 42, Y(e) - 8), f'{e:+d}', font=F(11), fill=(170, 170, 160))
        dr.line([px0, Y(0), px0 + pw, Y(0)], fill=(110, 160, 90), width=2); dr.text((px0 + 4, Y(0) - 16), 'surface 0', font=F(11), fill=(150, 200, 120))
        dr.line([(X(d), Y(e)) for d, e, _ in seq], fill=(255, 70, 60), width=3)
        last = None
        for d, e, s in seq:
            if s != last:
                dr.line([X(d), py0, X(d), py0 + ph], fill=(140, 140, 130)); outlined(dr, (X(d) + 4, py0 + 4), s, F(13, True), (255, 245, 200)); last = s
        gx = X(seq[-1][0]); dr.line([gx, Y(seq[-1][1]), gx, Y(455)], fill=(255, 240, 80), width=2)
        outlined(dr, (gx - 210, Y(455) - 6), 'gate fortress keep spire +455', F(12, True), (255, 240, 80))
        dr.text((px0, py0 + ph + 6), f'route length from wake to gate along the route tables: {int(dmax)} units (horizontal axis not to scale with height)',
                font=F(12), fill=(180, 180, 170))
    out = os.path.join(ROOT, 'renders', f'round{rnd}'); os.makedirs(out, exist_ok=True)
    p = os.path.join(out, 'space_plan.png'); img.save(p, optimize=True); print('saved', p, img.size)

if __name__ == '__main__':
    main()
