"""Plate 01 Shard Fall, process step 1: break the reference into code.

Every visible stone gets an ID (S0001..), an outline in native px, surface detail, its cracks and its
seams to neighbouring stones with widths sampled in px. Fissures are the long gold veins on the clay.
Stones here are the mended porcelain plates, the heap shards, the clay blocks and roof lobes (masses
between dark crevices) and the pebbles. Review edits in Stones/review_edits.json are applied last.

    python3 plate01_stones.py        -> Foundation/Stones/{stones.json, stone_ids.png, Overlay.jpg, tiles}
"""
import os, json, cv2, numpy as np
from scipy import ndimage as ndi
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
F = os.path.join(AREA, 'breakdown', 'plate01', 'Foundation'); OUT = os.path.join(F, 'Stones'); os.makedirs(OUT, exist_ok=True)
REF = os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png')
I = cv2.imread(REF); H, W = I.shape[:2]
k = lambda r: cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * r + 1, 2 * r + 1))
lab = cv2.cvtColor(I, cv2.COLOR_BGR2Lab).astype(np.float32)
L = lab[..., 0] * 100 / 255; A_ = lab[..., 1] - 128; B_ = lab[..., 2] - 128
C = np.hypot(A_, B_); Hh = np.degrees(np.arctan2(B_, A_)) % 360
mu = cv2.blur(L, (7, 7)); S7 = np.sqrt(np.maximum(cv2.blur(L * L, (7, 7)) - mu * mu, 0)); E = cv2.GaussianBlur(S7, (0, 0), 6)
Ls = cv2.GaussianBlur(L, (0, 0), 1.0); BH = cv2.morphologyEx(Ls, cv2.MORPH_BLACKHAT, k(7))
YY = np.repeat(np.arange(H, dtype=np.float32)[:, None], W, 1)
TR = {t['id']: t['points'] for t in json.load(open(os.path.join(F, 'Reference', 'Trace', 'reviewed_traces.json')))['traces']}

def poly_mask(pts):
    m = np.zeros((H, W), np.uint8); cv2.fillPoly(m, [np.array(pts, np.int32)], 1); return m.astype(bool)

# ---- zones from the reviewed traces (wall bases, heap, exit, sky rim) and the prop zones
FLOOR = poly_mask(TR['WB01'] + TR['WB03'][1:] + [[1380, 975], [1520, 905], [1660, 865], [1800, 895], [1920, 965], [2020, 975], [2080, 985],
                  [2260, 980], [2440, 985]] + TR['WB06'] + [[0, 1536]])
EXIT = poly_mask(TR['EX01']); SKY = poly_mask(TR['SK01'])
SHAFT = poly_mask([[1560, 200], [1900, 200], [1880, 560], [1820, 860], [1520, 860], [1500, 560]])
WIRES = poly_mask([[300, 365], [1040, 480], [1040, 815], [330, 800]])
PROPS = {'C-left': [[365, 900], [492, 900], [492, 1118], [365, 1118]], 'C-mid': [[1076, 902], [1178, 902], [1178, 1036], [1076, 1036]],
         'C-right': [[1880, 870], [1980, 870], [1980, 998], [1880, 998]], 'F-left': [[425, 1200], [635, 1200], [635, 1322], [425, 1322]],
         'F-right': [[2400, 1140], [2635, 1140], [2635, 1315], [2400, 1315]]}
PROPZ = np.zeros((H, W), bool)
for _p in PROPS.values(): PROPZ |= poly_mask(_p)
HEAPZ = cv2.dilate(poly_mask(TR['HP01']).astype(np.uint8), k(40)).astype(bool)
SUPPORT = poly_mask(TR['WB02'] + TR['WB01'][::-1]) | poly_mask([[2380, 980], [2620, 980], [2620, 1130], [2380, 1130]])
GOLD = (C > 21) & (Hh > 55) & (Hh < 98) & (L > 26); GOLD = cv2.morphologyEx(GOLD.astype(np.uint8), cv2.MORPH_OPEN, k(1)).astype(bool)

def gaps_mask():
    g = np.zeros((H, W), bool)
    for y0, y1, r, t in [(800, 1000, 1, 7), (1000, 1180, 1, 8), (1180, 1320, 2, 9), (1320, 1536, 3, 10)]:
        d = (BH[y0:y1] > t).astype(np.uint8); g[y0:y1] = cv2.morphologyEx(d, cv2.MORPH_OPEN, k(r)).astype(bool)
    return g
GAP = gaps_mask()

def watershed(markers, nm, dom, grad):
    mk = markers.astype(np.int32).copy(); mk[~dom] = nm + 1
    g8 = np.clip(grad, 0, 255).astype(np.uint8); cv2.watershed(cv2.merge([g8, g8, g8]), mk)
    mk[(mk == nm + 1) | (mk <= 0) | ~dom] = 0; return mk

# ---- porcelain: smooth low-chroma cores, crazing filled, grown to the seam edge, then crazing splits merged
def porcelain():
    colour = (C < 20) & (((Hh > 50) & (Hh < 120)) | (C < 6)) & (L > 11) & ~GOLD & FLOOR
    colour |= HEAPZ & FLOOR & (C < 20) & (((Hh > 50) & (Hh < 120)) | (C < 6)) & (L > 9) & ~GOLD
    core = cv2.morphologyEx((colour & ((S7 < 4.0) | (HEAPZ & (S7 < 5.5)))).astype(np.uint8), cv2.MORPH_OPEN, k(1))
    n, lb, st, _ = cv2.connectedComponentsWithStats(core, 8); core = (st[:, 4] >= 30)[lb] & (lb > 0)
    inv = (~core).astype(np.uint8); n, lb, st, _ = cv2.connectedComponentsWithStats(inv, 4); ix = np.arange(n)
    fill = (st[:, 4] < 2500) & (ndi.mean(GOLD.astype(float), lb, ix) < 0.2) & (ndi.mean(L, lb, ix) > 14) & (ndi.mean(E, lb, ix) < 9)
    fill[0] = False; fill[np.unique(np.r_[lb[0], lb[-1], lb[:, 0], lb[:, -1]])] = False
    filled = core | fill[lb]
    dom = (filled | (colour & cv2.dilate(core.astype(np.uint8), k(5)).astype(bool))) & ~GOLD & ~(GAP & ~filled)
    dt = cv2.distanceTransform((core & ~GAP).astype(np.uint8), cv2.DIST_L2, 5)
    nm, mk = cv2.connectedComponents((dt > 2.2).astype(np.uint8), connectivity=8)
    g = np.hypot(cv2.Sobel(Ls, cv2.CV_32F, 1, 0), cv2.Sobel(Ls, cv2.CV_32F, 0, 1)) * 4
    lb = watershed(mk, nm, dom, g)
    lb = cv2.morphologyEx(lb.astype(np.float32), cv2.MORPH_OPEN, k(1)).astype(np.int32)
    ids, cnt = np.unique(lb, return_counts=True); cy = ndi.mean(YY, lb, ids)
    minA = lambda y: 70 if y < 1000 else (140 if y < 1250 else 450)
    good = [i for i, c, y in zip(ids, cnt, cy) if i > 0 and c >= minA(y)]
    lb = np.where(np.isin(lb, good), lb, 0)
    return merge_crazing(lb)

def contacts(lb, r=3):
    big = 10 ** 7; mx = cv2.dilate(lb.astype(np.float32), k(r)).astype(np.int64)
    mn = (-cv2.dilate(-np.where(lb > 0, lb, big).astype(np.float32), k(r))).astype(np.int64)
    m = (mx != mn) & (mn < big) & (mx > 0); ys, xs = np.nonzero(m); bd = defaultdict(list)
    for a, b, y, x in zip(mn[m], mx[m], ys, xs): bd[(int(a), int(b))].append((y, x))
    return bd

def merge_crazing(lb):
    ids = np.unique(lb); ids = ids[ids > 0]; mL = dict(zip(ids, ndi.mean(L, lb, ids))); Ar = dict(zip(ids, ndi.sum(np.ones_like(L), lb, ids)))
    par = {i: i for i in ids}
    def f(i):
        while par[i] != i: par[i] = par[par[i]]; i = par[i]
        return i
    for (a, b), P in contacts(lb).items():
        if a not in par or b not in par or len(P) < 20: continue
        P = np.array(P)
        if GOLD[P[:, 0], P[:, 1]].mean() < 0.06 and abs(mL[a] - mL[b]) < 6 and np.median(BH[P[:, 0], P[:, 1]]) < 11 \
                and len(P) > 0.5 * np.sqrt(min(Ar[a], Ar[b])):
            ra, rb = f(a), f(b)
            if ra != rb: par[rb] = ra
    lut = np.zeros(lb.max() + 1, np.int32)
    for i in ids: lut[i] = f(i)
    return lut[lb]

# ---- clay: lit masses between dark crevices (blocks, ledges, roof lobes), plus compact pebbles
def clay():
    Lg = cv2.GaussianBlur(L, (0, 0), 2.5); Lm = cv2.GaussianBlur(L, (0, 0), 40)
    area = ~FLOOR & ~EXIT & ~SKY & ~PROPZ
    claycol = ((Hh < 62) & (C > 9)) | (L < 22)
    core = (area & claycol & (Lg > np.maximum(9, 0.85 * Lm)) & ~GOLD & ~(SHAFT & (C < 10))).astype(np.uint8)
    core = cv2.morphologyEx(core, cv2.MORPH_OPEN, k(3))
    dt = cv2.distanceTransform(core, cv2.DIST_L2, 5)
    nm, mk = cv2.connectedComponents((dt > 9).astype(np.uint8), connectivity=8)
    lb = watershed(mk, nm, area & (Lg > 5), 255 - Lg * 3)
    ids, cnt = np.unique(lb, return_counts=True); ix = ids
    dtm = ndi.maximum(cv2.distanceTransform((lb > 0).astype(np.uint8), cv2.DIST_L2, 5), lb, ix)
    mc = ndi.mean(C, lb, ix); ml = ndi.mean(L, lb, ix)
    keep = (ids > 0) & (cnt >= 1500) & (dtm >= 7) & ((mc >= 9) | (ml < 12))
    clay_lb = np.where(np.isin(lb, ids[keep]), lb, 0)
    # pebbles: compact blobs on the bench and ledges that the mass pass left out
    small = (area & claycol & (Lg > np.maximum(10, 0.95 * Lm))).astype(np.uint8)
    small[clay_lb > 0] = 0; small = cv2.morphologyEx(small, cv2.MORPH_OPEN, k(2))
    n, pl, st, _ = cv2.connectedComponentsWithStats(small, 8); peb = np.zeros_like(pl)
    for i in range(1, n):
        a = st[i, 4]
        if not 250 <= a <= 3500: continue
        cnts, _ = cv2.findContours((pl[st[i, 1]:st[i, 1] + st[i, 3], st[i, 0]:st[i, 0] + st[i, 2]] == i).astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
        hull = cv2.contourArea(cv2.convexHull(cnts[0])) + 1e-6
        cy_, cx_ = int(st[i, 1] + st[i, 3] / 2), int(st[i, 0] + st[i, 2] / 2)
        if not SUPPORT[cy_, cx_]: continue
        blob = pl == i; ring = cv2.dilate(blob.astype(np.uint8), k(9)).astype(bool) & ~cv2.dilate(blob.astype(np.uint8), k(3)).astype(bool)
        if abs(L[blob].mean() - L[ring].mean()) < 6: continue
        if a / hull > 0.86 and max(st[i, 2], st[i, 3]) < 3.2 * min(st[i, 2], st[i, 3]): peb[blob] = i
    return clay_lb, peb

def tighten(lab_all, band, r=6):
    """Grow every stone up to r px into unclaimed, non-seam pixels so traced gaps match the visible band."""
    near = cv2.dilate((lab_all > 0).astype(np.uint8), k(r)).astype(bool)
    dom = (lab_all > 0) | (near & ~band)
    g = np.hypot(cv2.Sobel(Ls, cv2.CV_32F, 1, 0), cv2.Sobel(Ls, cv2.CV_32F, 0, 1)) * 4
    nm = int(lab_all.max()); out = watershed(lab_all, nm, dom, g)
    out[(lab_all > 0)] = lab_all[lab_all > 0]; return out

def skeleton(mask, it=3):
    sk = np.zeros_like(mask, np.uint8); A = mask.astype(np.uint8)
    for _ in range(it):
        op = cv2.morphologyEx(A, cv2.MORPH_OPEN, k(1)); sk |= (A & ~op); A = cv2.erode(A, k(1))
        if not A.any(): break
    return sk | A

def polys(mask, eps, minlen):
    cs, _ = cv2.findContours(mask.astype(np.uint8), cv2.RETR_LIST, cv2.CHAIN_APPROX_NONE); out = []
    for c in cs:
        if cv2.arcLength(c, False) < minlen: continue
        out.append(cv2.approxPolyDP(c, eps, False)[:, 0].tolist())
    return out

def main():
    edits = json.load(open(os.path.join(OUT, 'review_edits.json'))) if os.path.exists(os.path.join(OUT, 'review_edits.json')) else {}
    pl = porcelain(); cl, pb = clay()
    lab_all = np.zeros((H, W), np.int32); kinds = {}; nid = 0
    for src, kind in [(pl, 'porcelain'), (cl, 'clay'), (pb, 'pebble')]:
        for i in np.unique(src):
            if i == 0: continue
            nid += 1; lab_all[(src == i) & (lab_all == 0)] = nid; kinds[nid] = kind
    for add in edits.get('add', []):  # reviewed additions: polygon + kind
        nid += 1; m = poly_mask(add['outline']) & (lab_all == 0); lab_all[m] = nid; kinds[nid] = add['kind']
    BAND = GOLD | GAP | (L < 9) | ((C >= 20) & FLOOR)
    lab_all = tighten(lab_all, BAND)
    for _ in range(2):  # review fix: trace the stones missing from wide gaps (shadowed shards between traced ones)
        lab_all, nid, added = fill_gaps(lab_all, nid, kinds)
        if not added: break
        lab_all = tighten(lab_all, BAND)
    lab_all = snap_half_max(lab_all, kinds)
    lab_all = fill_pockets(lab_all, kinds)
    # renumber: porcelain on the floor first (top-left to bottom-right by rows), then clay, pebbles
    ids = np.unique(lab_all); ids = ids[ids > 0]
    cy = ndi.mean(YY, lab_all, ids); cx = ndi.mean(np.repeat(np.arange(W, dtype=np.float32)[None], H, 0), lab_all, ids)
    order = sorted(ids, key=lambda i: ({'porcelain': 0, 'pebble': 2}.get(kinds[i], 1), round(cy[np.searchsorted(ids, i)] / 120), cx[np.searchsorted(ids, i)]))
    lut = np.zeros(lab_all.max() + 1, np.int32); kind_of = {}
    for n, i in enumerate(order, 1): lut[i] = n; kind_of[n] = kinds[i]
    lab_all = lut[lab_all]
    drop = set(edits.get('delete', []))
    for sid in drop: lab_all[lab_all == int(sid[1:])] = 0
    for a, b in edits.get('merge', []): lab_all[lab_all == int(b[1:])] = int(a[1:])
    cv2.imwrite(os.path.join(OUT, 'stone_ids.png'), lab_all.astype(np.uint16))
    describe(lab_all, kind_of)

def fill_gaps(lab_all, nid, kinds):
    dist = ndi.distance_transform_edt(lab_all == 0)
    gapz = FLOOR & (lab_all == 0) & (dist <= 24) & ~PROPZ
    cand = gapz & (C < 20) & (((Hh > 50) & (Hh < 120)) | (C < 6)) & (L > 7) & (S7 < 6) & ~GOLD
    cand = cv2.morphologyEx(cand.astype(np.uint8), cv2.MORPH_OPEN, k(1))
    n, cl, st, _ = cv2.connectedComponentsWithStats(cand, 8); added = 0
    for i in range(1, n):
        x, y, w_, h_, a = st[i]
        inheap = HEAPZ[int(y + h_ / 2), int(x + w_ / 2)]
        if inheap:
            if a >= (60 if y < 1000 else 120) and min(w_, h_) >= 6 and E[y:y + h_, x:x + w_][cl[y:y + h_, x:x + w_] == i].mean() < 9:
                nid += 1; lab_all[cl == i] = nid; kinds[nid] = 'porcelain'; added += 1
            continue
        if a < (60 if y < 1000 else 160 if y < 1250 else 700) or min(w_, h_) < 6: continue
        blob = cl[y:y + h_, x:x + w_] == i; pad = 10; ys0, xs0 = max(0, y - pad), max(0, x - pad)
        win = cl[ys0:y + h_ + pad, xs0:x + w_ + pad] == i
        ring = cv2.dilate(win.astype(np.uint8), k(7)).astype(bool) & ~win & (lab_all[ys0:y + h_ + pad, xs0:x + w_ + pad] == 0)
        Lw = L[ys0:y + h_ + pad, xs0:x + w_ + pad]
        if ring.sum() < 10 or Lw[win].mean() < Lw[ring].mean() + 4 or E[y:y + h_, x:x + w_][blob].mean() > 7: continue
        nid += 1; lab_all[cl == i] = nid; kinds[nid] = 'porcelain'; added += 1
    print('gap fill added', added); return lab_all, nid, added

def snap_half_max(lab_all, kinds, it=6):
    """Move porcelain outlines out to the half-brightness point between the face and the seam (the art's edge)."""
    objs = ndi.find_objects(lab_all); grown = 0
    for i, sl in enumerate(objs, 1):
        if sl is None or kinds.get(i) != 'porcelain': continue
        y0, y1 = max(0, sl[0].start - 10), min(H, sl[0].stop + 10); x0, x1 = max(0, sl[1].start - 10), min(W, sl[1].stop + 10)
        win = lab_all[y0:y1, x0:x1]; Lw = L[y0:y1, x0:x1]; gw = GOLD[y0:y1, x0:x1]; m = win == i
        face = np.median(Lw[m]); ring = cv2.dilate(m.astype(np.uint8), k(5)).astype(bool) & ~m & (win == 0)
        if ring.sum() < 5: continue
        gapL = np.percentile(Lw[ring], 15); thr = 0.5 * (face + gapL)
        for _ in range(it):
            r1 = cv2.dilate(m.astype(np.uint8), np.ones((3, 3), np.uint8)).astype(bool) & ~m & (win == 0) & ~gw & (Lw > thr)
            if not r1.any(): break
            win[r1] = i; m |= r1; grown += int(r1.sum())
    print('half-max snap grew px', grown); return lab_all

def fill_pockets(lab_all, kinds):
    """Review fix: an unclaimed pocket bordered by one porcelain stone (plus seam pixels) belongs to that stone."""
    free = (FLOOR & (lab_all == 0) & ~GOLD & (L >= 9)).astype(np.uint8)
    n, cl, st, _ = cv2.connectedComponentsWithStats(free, 4); objs = ndi.find_objects(cl); took = 0
    areas = np.bincount(lab_all.ravel())
    for i, sl in enumerate(objs, 1):
        if sl is None or st[i, 4] > 6000: continue
        y0, y1 = max(0, sl[0].start - 3), min(H, sl[0].stop + 3); x0, x1 = max(0, sl[1].start - 3), min(W, sl[1].stop + 3)
        m = cl[y0:y1, x0:x1] == i; ring = cv2.dilate(m.astype(np.uint8), k(2)).astype(bool) & ~m
        nb = lab_all[y0:y1, x0:x1][ring]; owners = np.unique(nb[nb > 0])
        if len(owners) != 1 or kinds.get(int(owners[0])) != 'porcelain': continue
        if (nb > 0).mean() < 0.55 or st[i, 4] > 0.6 * areas[owners[0]]: continue
        lab_all[y0:y1, x0:x1][m] = owners[0]; took += 1
    print('pockets returned to their stone', took); return lab_all

def heap_zone():
    return poly_mask(TR['HP01'])

def seam_in_art(path, a, b, lab_all, G):
    """Width of the seam as the art draws it: along the seam normal, the strongest edge near each traced edge."""
    P = np.array(path, float); out = []
    for j in range(len(P)):
        t = P[min(j + 1, len(P) - 1)] - P[max(j - 1, 0)]
        if np.hypot(*t) < 1e-6: out.append(None); continue
        n = np.array([-t[1], t[0]]) / np.hypot(*t); tot = 0.0; ok = True
        for sgn, sid in ((1, a), (-1, b)):
            dtr = None
            for s_ in range(0, 40):
                x, y = (P[j] + sgn * s_ * n).round().astype(int)
                if not (0 <= x < W and 0 <= y < H): break
                if lab_all[y, x] == sid: dtr = s_; break
            if dtr is None:
                for s_ in range(0, 40):
                    x, y = (P[j] - sgn * s_ * n).round().astype(int)
                    if 0 <= x < W and 0 <= y < H and lab_all[y, x] == sid: dtr = s_; sgn = -sgn; break
            if dtr is None: ok = False; break
            ss = np.arange(max(0, dtr - 7), dtr + 4); pts = (P[j][None] + sgn * ss[:, None] * n[None]).round().astype(int)
            pts[:, 0] = pts[:, 0].clip(0, W - 1); pts[:, 1] = pts[:, 1].clip(0, H - 1)
            tot += ss[int(np.argmax(G[pts[:, 1], pts[:, 0]]))]
        out.append(round(tot * 4) / 4 if ok else None)
    return out

def describe(lab_all, kind_of):
    G = np.hypot(cv2.Sobel(Ls, cv2.CV_32F, 1, 0), cv2.Sobel(Ls, cv2.CV_32F, 0, 1))
    ids = np.unique(lab_all); ids = ids[ids > 0]; HEAP = heap_zone()
    dist, (iy, ix) = ndi.distance_transform_edt(lab_all == 0, return_indices=True); near = lab_all[iy, ix]
    # ---- seams: Voronoi boundary between nearest stones, width = gap edge to edge, sampled along the seam
    seam_pts = defaultdict(list)
    for dy, dx in [(0, 1), (1, 0)]:
        a = near[:H - dy, :W - dx]; b = near[dy:, dx:]; da = dist[:H - dy, :W - dx]; db = dist[dy:, dx:]
        m = (a != b) & (a > 0) & (b > 0) & (da + db <= 46)
        ys, xs = np.nonzero(m)
        for p, q, y, x, w in zip(a[m], b[m], ys, xs, (da + db)[m]): seam_pts[(min(p, q), max(p, q))].append((x, y, w))
    band_gold = GOLD; band_dark = GAP | (L < 9)
    seams = []; by_stone = defaultdict(list)
    for (a, b), P in seam_pts.items():
        if len(P) < 8: continue
        P = np.array(P, np.float32); xy = P[:, :2]; w = P[:, 2]
        c = xy.mean(0); u, s, vt = np.linalg.svd(xy - c, full_matrices=False); t = (xy - c) @ vt[0]; o = np.argsort(t)
        xy, w, t = xy[o], w[o], t[o]; span = t[-1] - t[0]
        if span < 6: continue
        step = max(4.0, span / 40); bins = ((t - t[0]) // step).astype(int)
        path, widths, art = [], [], []
        for bi in np.unique(bins):
            sel = bins == bi; px, py = xy[sel].mean(0); path.append([round(float(px), 1), round(float(py), 1)])
            widths.append(round(float(np.median(w[sel])) * 4) / 4)
        art = seam_in_art(path, a, b, lab_all, G)
        yi, xi = xy[:, 1].astype(int), xy[:, 0].astype(int)
        gf = float(band_gold[yi, xi].mean()); dk = float(band_dark[yi, xi].mean())
        ka, kb = kind_of[a], kind_of[b]
        kind = 'gold seam' if gf > 0.3 else ('crevice' if 'clay' in (ka, kb) else ('dark gap' if dk > 0.4 else 'grit'))
        med = float(np.median(widths)); av = [v for v in art if v is not None]; amed = float(np.median(av)) if av else med
        mended = 'clay' not in (ka, kb) and kind in ('gold seam', 'dark gap')
        flag = 'gap too wide' if mended and med > amed + 4 else ''
        if kind == 'grit': kind = 'apart on grit'
        seams.append({'id': None, 'between': [int(a), int(b)], 'kind': kind, 'path': path, 'widths_px': widths, 'median_px': med,
                      'min_px': float(min(widths)), 'max_px': float(max(widths)), 'art_widths_px': art, 'art_median_px': amed, 'flag': flag})
    seams.sort(key=lambda s: (s['between'][0], s['between'][1]))
    for n, s in enumerate(seams, 1):
        s['id'] = f'J{n:04d}'; s['between'] = [f'S{s["between"][0]:04d}', f'S{s["between"][1]:04d}']
        for sid in s['between']: by_stone[sid].append(s['id'])
    # ---- fissures: long gold veins on the clay (outside the floor and the wire frame)
    vein = GOLD & ~FLOOR & ~WIRES & (L < 80)
    n, vl, st, _ = cv2.connectedComponentsWithStats(vein.astype(np.uint8), 8); fiss = []
    vd = ndi.distance_transform_edt(vein)
    for i in range(1, n):
        x, y, w_, h_, a = st[i]
        if max(w_, h_) < 70 or a > 25000 or a / max(w_, h_) > 22: continue
        m = vl[y:y + h_, x:x + w_] == i; sk = skeleton(m, 4)
        ys, xs = np.nonzero(sk)
        if len(xs) < 30: continue
        pts = np.c_[xs + x, ys + y]; c = pts.mean(0); _, _, vt = np.linalg.svd(pts - c, full_matrices=False); o = np.argsort((pts - c) @ vt[0])
        pts = pts[o][::max(1, len(o) // 40)]
        fiss.append({'id': None, 'kind': 'gold vein', 'path': pts.tolist(), 'length_px': float(np.hypot(*np.diff(pts, axis=0).T).sum()),
                     'width_px': round(float(2 * np.median(vd[y:y + h_, x:x + w_][sk.astype(bool)])), 2), 'bbox': [int(x), int(y), int(x + w_), int(y + h_)]})
    fiss.sort(key=lambda f: -f['length_px'])
    for n_, f in enumerate(fiss, 1): f['id'] = f'F{n_:02d}'
    # ---- per-stone description
    crack_mask = (BH > 5) & ~GOLD; stones = []; SID = {x['id']: x for x in seams}
    seam_by_id = lambda l: [SID[j] for j in l]
    objs = ndi.find_objects(lab_all)
    for i in ids:
        sl = objs[i - 1]; y0, x0 = sl[0].start, sl[1].start; m = lab_all[sl] == i
        ms = cv2.morphologyEx(cv2.morphologyEx(m.astype(np.uint8), cv2.MORPH_CLOSE, np.ones((3, 3), np.uint8)), cv2.MORPH_OPEN, np.ones((3, 3), np.uint8))
        cs, _ = cv2.findContours(ms if ms.any() else m.astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE); c = max(cs, key=cv2.contourArea)
        outline = (cv2.approxPolyDP(c, 1.0, True)[:, 0] + [x0, y0]).tolist()  # raster contour, 3x3 smoothed, Douglas-Peucker 1 px
        area = int(m.sum()); hull = cv2.contourArea(cv2.convexHull(c)) + 1e-6
        Lm_ = L[sl][m]; rgb = I[sl][m][:, ::-1].astype(float)
        inner = cv2.erode(m.astype(np.uint8), k(3)).astype(bool)
        cr = skeleton(crack_mask[sl] & inner, 3); cracks = [[[p[0] + x0, p[1] + y0] for p in pl_] for pl_ in polys(cr, 1.5, 14)]
        crack_len = float(cr.sum())
        ys, xs = np.nonzero(m); cxy = [float(xs.mean() + x0), float(ys.mean() + y0)]
        cov = np.cov(np.c_[xs, ys].T) if area > 2 else np.eye(2); ev, evec = np.linalg.eigh(cov)
        ang = float(np.degrees(np.arctan2(evec[1, 1], evec[0, 1]))); elong = float(np.sqrt(max(ev[1], 1e-6) / max(ev[0], 1e-6)))
        # relief cues: visible side strip at the lower edge (inside) and cast shadow below (outside)
        face = float(np.median(Lm_)); low = []
        for xx in np.unique(xs)[::max(1, len(np.unique(xs)) // 24)]:
            col = np.nonzero(m[:, xx])[0]; yb = col.max() + y0; xg = xx + x0
            inside = L[max(0, yb - 15):yb + 1, xg][::-1]; below = L[yb + 1:min(H, yb + 31), xg]
            if len(below) < 30 or lab_all[min(H - 1, yb + 2), xg] not in (0, i): continue
            side = 0
            for v in inside:
                if abs(v - face) > 0.15 * max(face, 8): side += 1
                else: break
            bg = np.median(below[20:]); sh = 0
            for v in below:
                if v < 0.6 * bg: sh += 1
                else: break
            low.append((side, sh))
        side_px, shadow_px = (np.median(np.array(low), 0).tolist() if low else [0.0, 0.0])
        kind = kind_of[i]
        if kind == 'porcelain':
            gold_nb = any(sm['kind'] == 'gold seam' for sm in seam_by_id(by_stone.get(f'S{i:04d}', [])))
            kind = 'heap shard' if HEAP[int(cxy[1]), int(cxy[0])] else ('floor plate' if gold_nb or area > 6000 or not HEAPZ[int(cxy[1]), int(cxy[0])] else 'loose shard')
        stones.append({'id': f'S{i:04d}', 'kind': kind, 'outline': outline, 'bbox': [int(x0), int(y0), int(sl[1].stop), int(sl[0].stop)],
                       'centroid': [round(cxy[0], 1), round(cxy[1], 1)], 'area_px': area, 'perimeter_px': round(float(cv2.arcLength(c, True)), 1),
                       'solidity': round(area / hull, 3), 'axis_deg': round(ang, 1), 'elongation': round(elong, 2),
                       'detail': {'rgb_mean': [round(v, 1) for v in rgb.mean(0)], 'rgb_p10': np.percentile(rgb, 10, 0).round(1).tolist(),
                                  'rgb_p90': np.percentile(rgb, 90, 0).round(1).tolist(), 'L_p10_p50_p90': np.percentile(Lm_, [10, 50, 90]).round(1).tolist(),
                                  'chroma': round(float(C[sl][m].mean()), 1), 'texture': round(float(S7[sl][m].mean()), 2),
                                  'gloss_frac': round(float((Lm_ > max(85, np.percentile(Lm_, 90) + 12)).mean()), 4),
                                  'gold_frac': round(float(GOLD[sl][m].mean()), 4)},
                       'cracks': cracks[:40], 'crack_count': len(cracks), 'crack_len_px': round(crack_len, 1),
                       'crack_density': round(crack_len / max(area, 1), 4),
                       'relief': {'side_px': round(float(side_px), 1), 'shadow_px': round(float(shadow_px), 1)},
                       'seams': by_stone.get(f'S{i:04d}', [])})
    flagged = [s['id'] for s in seams if s['flag']]
    out = {'source': 'Plate 01 Shard Fall, native 2752x1536', 'units': 'native image px, origin top-left', 'raster': 'stone_ids.png (uint16, 0 = not a stone)',
           'counts': {'stones': len(stones), 'by_kind': {k_: sum(s['kind'] == k_ for s in stones) for k_ in sorted({s['kind'] for s in stones})},
                      'seams': len(seams), 'by_seam_kind': {k_: sum(s['kind'] == k_ for s in seams) for k_ in sorted({s['kind'] for s in seams})},
                      'fissures': len(fiss), 'seams_flagged_too_wide': len(flagged)},
           'stones': stones, 'seams': seams, 'fissures': fiss}
    json.dump(out, open(os.path.join(OUT, 'stones.json'), 'w'), separators=(',', ':'))
    print(json.dumps(out['counts']))
    overlay(lab_all, stones, seams, fiss)

def overlay(lab_all, stones, seams, fiss):
    col = {'floor plate': (90, 230, 255), 'heap shard': (255, 210, 90), 'loose shard': (120, 255, 160), 'clay': (120, 160, 255), 'pebble': (200, 120, 255)}
    vis = (I * 0.55).astype(np.uint8)
    for s in stones:
        cv2.polylines(vis, [np.array(s['outline'], np.int32)], True, col.get(s['kind'], (255, 255, 255)), 2, cv2.LINE_AA)
    for s in seams:
        cc = (0, 200, 255) if s['kind'] == 'gold seam' else (0, 0, 255) if s['flag'] else (180, 180, 180)
        cv2.polylines(vis, [np.array(s['path'], np.int32)], False, cc, 1, cv2.LINE_AA)
    for f in fiss: cv2.polylines(vis, [np.array(f['path'], np.int32)], False, (60, 60, 255), 3, cv2.LINE_AA)
    for s in stones:
        x, y = map(int, s['centroid']); cv2.putText(vis, s['id'][1:], (x - 14, y + 4), cv2.FONT_HERSHEY_SIMPLEX, 0.38, (255, 255, 255), 1, cv2.LINE_AA)
    cv2.imwrite(os.path.join(OUT, 'Overlay.jpg'), vis, [cv2.IMWRITE_JPEG_QUALITY, 88])
    td = os.path.join(OUT, 'review_tiles'); os.makedirs(td, exist_ok=True)
    for r in range(2):
        for c in range(3):
            x0, y0 = c * 917, r * 768
            cv2.imwrite(os.path.join(td, f'tile_r{r}c{c}.jpg'), vis[y0:y0 + 768, x0:x0 + 918], [cv2.IMWRITE_JPEG_QUALITY, 80])

if __name__ == '__main__':
    main()
