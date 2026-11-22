#!/usr/bin/env python3
"""Local reference views per place for Nano Banana 2.1 (accuracy, not a broad map).

  python3 tools/refviews.py [--only 01,02]   # writes plates/refviews/NN_{top,sec,iso_se,iso_sw}.png and a contact sheet NN_all.png

For each named place (plates/plates_src.py) and its square, from the round-5 map and elevation grid:
  top     close top-down plan of the place and its neighbours, the place ringed in cyan
  sec     two true-scale side sections through the place: west-east and south-north
  iso_se  isometric cutaway blockout seen from the south-east
  iso_sw  the same blockout seen from the south-west
Geometry only: no text, no figures, no gameplay markers, so the generator has nothing to copy but shape.
"""
import os, sys
from PIL import Image, ImageDraw
sys.argv_saved = sys.argv; sys.argv = ['plan2d']
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
src = open(os.path.join(ROOT, 'tools', 'plan2d.py')).read().split("if __name__ == '__main__':")[0]
exec(src)
sys.argv = sys.argv_saved

OUT = os.path.join(ROOT, 'plates', 'refviews')
# material classes for the blockout: (top colour, height above local floor, floor offset)
def cls(ch, lg):
    if ch == '#': return 'rock'
    if ch == '_': return 'drop'
    if ch in '~sw' and ('sludge' in lg.get(ch, '') or 'resin' in lg.get(ch, '') or 'water' in lg.get(ch, '') or 'seep' in lg.get(ch, '') or ch == '~'): return 'liquid'
    if ch == '=': return 'bridge'
    if ch in 'kLo': return 'structure'
    if ch == 'H': return 'shaft'
    if ch == 'D': return 'door'
    if ch in 'bB': return 'arena'
    if ch == '^': return 'stairs'
    if blocked(ch, lg): return 'rock'
    return 'floor'

COL = {'rock': (70, 70, 76), 'drop': (10, 10, 12), 'liquid': (60, 140, 200), 'bridge': (140, 96, 56), 'structure': (190, 160, 80),
       'shaft': (220, 220, 200), 'door': (235, 235, 235), 'arena': (170, 80, 60), 'stairs': (150, 120, 90), 'floor': (128, 100, 72)}


def window(s, D, q):
    name, n, sqsz = SL[s]; grid = D['map']; k = len(grid) // n
    col, row = COLS.index(q[0]), int(q[1:]) - 1; r = 2 if k == 2 else 1
    c0, c1, r0, r1 = max(0, col - r), min(n, col + r + 1), max(0, row - r), min(n, row + r + 1)
    cells = []
    for rr in range(r0 * k, r1 * k):
        line = []
        for cc in range(c0 * k, c1 * k):
            ch = grid[rr][cc] if cc < len(grid[rr]) else '#'
            line.append((ch, D['elev'][rr // k][cc // k]))
        cells.append(line)
    sel = ((row - r0) * k, (row - r0 + 1) * k, (col - c0) * k, (col - c0 + 1) * k)
    return cells, sel, k


def heights(cells, lg):
    """Per-cell (base, top, class): true-scale units (1 cell = 5 u)."""
    H, W = len(cells), len(cells[0]); out = [[None] * W for _ in range(H)]
    floors = [e for row in cells for ch, e in row if cls(ch, lg) not in ('rock', 'drop')]
    lo = min(floors) if floors else min(e for row in cells for _, e in row)
    for r in range(H):
        for c in range(W):
            ch, e = cells[r][c]; k = cls(ch, lg)
            nb = [cells[rr][cc][1] for rr in range(max(0, r - 1), min(H, r + 2)) for cc in range(max(0, c - 1), min(W, c + 2))
                  if cls(cells[rr][cc][0], lg) not in ('rock', 'drop')]
            if k == 'rock': top = (min(nb) if nb else e) + 3.0  # cutaway: rock stands 3 u above its lowest open neighbour
            elif k == 'drop': top = (min(nb) if nb else e) - 12.0
            elif k == 'liquid': top = e - 0.6
            elif k == 'structure': top = e + 7.0
            elif k == 'shaft': top = e + 10.0
            elif k == 'door': top = e + 3.2
            else: top = e
            out[r][c] = (lo - 16.0, top, k)
    return out


def top_view(cells, sel, lg, px=48):
    H, W = len(cells), len(cells[0]); im = Image.new('RGB', (W * px, H * px), (20, 20, 22)); d = ImageDraw.Draw(im)
    es = [e for row in cells for ch, e in row]; lo, hi = min(es), max(es)
    for r in range(H):
        for c in range(W):
            ch, e = cells[r][c]; draw_cell(d, ch, c * px, r * px, px, elev_col(e, lo, hi), lg)
    r0, r1, c0, c1 = sel
    d.rectangle([c0 * px - 3, r0 * px - 3, c1 * px + 3, r1 * px + 3], outline=(0, 255, 255), width=6)
    return im


def sec_view(cells, sel, lg, px=40, vscale=1.0):
    hs = heights(cells, lg); H, W = len(cells), len(cells[0])
    rmid = (sel[0] + sel[1]) // 2; cmid = (sel[2] + sel[3]) // 2
    profiles = [[hs[rmid][c] for c in range(W)], [hs[r][cmid] for r in range(H - 1, -1, -1)]]  # W->E, S->N
    allz = [z for p in profiles for b, t, k in p for z in (b, t)]; zlo, zhi = min(allz), max(allz) + 6
    ph = int((zhi - zlo) / 5 * px * vscale) + 20; im = Image.new('RGB', (max(W, H) * px + 20, 2 * ph + 30), (232, 232, 228)); d = ImageDraw.Draw(im)
    for i, p in enumerate(profiles):
        oy = 10 + i * (ph + 10); Z = lambda z: oy + ph - 10 - (z - zlo) / 5 * px * vscale
        d.rectangle([10, oy, 10 + len(p) * px, oy + ph], outline=(120, 120, 120))
        for j, (b, t, k) in enumerate(p):
            x0, x1 = 10 + j * px, 10 + (j + 1) * px
            if k == 'rock':
                d.rectangle([x0, Z(zhi), x1, Z(zlo)], fill=(60, 60, 66))  # solid rock fills the whole section
            else:
                d.rectangle([x0, Z(t), x1, Z(zlo)], fill=(110, 86, 62) if k != 'drop' else (25, 25, 28))
                if k == 'liquid': d.rectangle([x0, Z(t + 0.6), x1, Z(t)], fill=COL['liquid'])
                if k in ('structure', 'shaft', 'door'): d.rectangle([x0 + 2, Z(t), x1 - 2, Z(t - (t - b) + 16)], fill=COL[k])
        if i == 0:
            j0, j1 = sel[2], sel[3]
        else:
            j0, j1 = H - sel[1], H - sel[0]
        d.rectangle([10 + j0 * px, oy + 2, 10 + j1 * px, oy + ph - 2], outline=(0, 200, 220), width=4)
    return im


def iso_view(cells, sel, lg, rot=0, tw=56):
    hs = heights(cells, lg); H, W = len(cells), len(cells[0])
    mark = [[sel[0] <= r < sel[1] and sel[2] <= c < sel[3] for c in range(W)] for r in range(H)]
    for _ in range(rot):  # rotate the grid 90 deg counter-clockwise: the south-east view of the rotated grid = SW of the original
        hs = [list(x) for x in zip(*hs)][::-1]; mark = [list(x) for x in zip(*mark)][::-1]; H, W = W, H
    th = tw // 2; zs = tw / 5 * 0.82  # true scale: one cell is 5 u
    zmin = min(b for row in hs for b, t, k in row); zmax = max(t for row in hs for b, t, k in row)
    Wi = (W + H) * tw // 2 + 40; Hi = int((W + H) * th // 2 + (zmax - zmin) * zs) + 60
    im = Image.new('RGB', (Wi, Hi), (236, 236, 232)); d = ImageDraw.Draw(im)
    ox = H * tw // 2 + 20; oy = int((zmax - zmin) * zs) + 30
    def P(r, c, z): return (ox + (c - r) * tw / 2, oy + (c + r) * th / 2 - (z - zmin) * zs)
    shade = lambda col, f: tuple(int(v * f) for v in col)
    for s_ in range(H + W - 1):  # painter: back (small r+c) to front
        for r in range(H):
            c = s_ - r
            if not 0 <= c < W: continue
            b, t, k = hs[r][c]; col = COL[k]
            if mark[r][c] and k not in ('rock', 'drop'): col = tuple(min(255, int(v * 0.6 + 100 * (i > 0))) for i, v in enumerate(col))
            a, bb, cc, dd = P(r, c, t), P(r, c + 1, t), P(r + 1, c + 1, t), P(r + 1, c, t)
            # south face (r+1 edge) and east face (c+1 edge), both visible from the south-east
            d.polygon([dd, cc, P(r + 1, c + 1, b), P(r + 1, c, b)], fill=shade(col, 0.62), outline=shade(col, 0.45))
            d.polygon([bb, cc, P(r + 1, c + 1, b), P(r, c + 1, b)], fill=shade(col, 0.8), outline=shade(col, 0.55))
            d.polygon([a, bb, cc, dd], fill=col, outline=shade(col, 0.7))
    # ring the place on the top surface
    r0 = min(r for r in range(H) for c in range(W) if mark[r][c]); r1 = max(r for r in range(H) for c in range(W) if mark[r][c]) + 1
    c0 = min(c for r in range(H) for c in range(W) if mark[r][c]); c1 = max(c for r in range(H) for c in range(W) if mark[r][c]) + 1
    zt = max(t for r in range(r0, r1) for c in range(c0, c1) for b, t, k in [hs[r][c]] if k != 'rock') if any(
        hs[r][c][2] != 'rock' for r in range(r0, r1) for c in range(c0, c1)) else zmax
    d.line([P(r0, c0, zt), P(r0, c1, zt), P(r1, c1, zt), P(r1, c0, zt), P(r0, c0, zt)], fill=(0, 200, 220), width=4)
    return im


if __name__ == '__main__':
    data = load(os.path.join(ROOT, 'plans2d', 'PLAN_round5.md'))
    ns = {}; exec(open(os.path.join(ROOT, 'plates', 'plates_src.py')).read(), ns); P_, SQ = ns['P'], ns['SQ']
    only = sys.argv[sys.argv.index('--only') + 1].split(',') if '--only' in sys.argv else None
    os.makedirs(OUT, exist_ok=True); n = 0
    for i, (s, t, _) in enumerate(P_):
        key = f'{i + 1:02d}'
        if only and key not in only: continue
        q = SQ.get(t)
        if not q: continue
        D = data[s]; cells, sel, k = window(s, D, q); lg = D['legend']
        views = {'top': top_view(cells, sel, lg), 'sec': sec_view(cells, sel, lg),
                 'iso_se': iso_view(cells, sel, lg, 0), 'iso_sw': iso_view(cells, sel, lg, 1)}
        for v, im in views.items(): im.save(os.path.join(OUT, f'{key}_{v}.png'))
        # one contact sheet per place for human review only (not uploaded)
        ims = list(views.values()); w = sum(min(800, x.width) for x in ims) + 50
        sheet = Image.new('RGB', (w, 820), (40, 40, 40)); x = 10
        for im in ims:
            im2 = im.copy(); im2.thumbnail((800, 800)); sheet.paste(im2, (x, 10)); x += im2.width + 10
        sheet.save(os.path.join(OUT, f'{key}_all.jpg')); n += 1
    print('places', n)
