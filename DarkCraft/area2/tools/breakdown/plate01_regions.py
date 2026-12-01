"""Plate 01 Shard Fall, process step 4: encode the rest of the plate.

Every pixel joins exactly one region: the traced stones (S####), then props, effects, background and terrain.
Each region keeps its pixel positions (the uint16 label raster, raster order) and its colours (uint8 RGB in
region-major order); rebuild() puts them back and must return the reference bit for bit.

    python3 plate01_regions.py   -> Foundation/Regions/{regions.json, regions.npz, Reconstruct_check.json, Regions_overlay.jpg}
"""
import os, json, hashlib, cv2, numpy as np
from scipy import ndimage as ndi
import plate01_stones as T

OUT = os.path.join(T.F, 'Regions'); os.makedirs(OUT, exist_ok=True)
H, W, L, C, Hh, S7, E, I = T.H, T.W, T.L, T.C, T.Hh, T.S7, T.E, T.I
k, pm = T.k, T.poly_mask
tophat = cv2.morphologyEx(T.Ls, cv2.MORPH_TOPHAT, k(4))
off = lambda pts, dx, dy: [[x + dx, y + dy] for x, y in pts]

PROPS = [  # (class, name, zone polygon in native px, pixel rule inside the zone)
    ('effect', 'candle C1 flame', T.PROPS['C-left'], 'flame'), ('effect', 'candle C2 flame', T.PROPS['C-mid'], 'flame'),
    ('effect', 'candle C3 flame', T.PROPS['C-right'], 'flame'),
    ('prop', 'candle C1 (beeswax stub, runs)', T.PROPS['C-left'], 'wax'), ('prop', 'candle C2 (beeswax stub, runs)', T.PROPS['C-mid'], 'wax'),
    ('prop', 'candle C3 (beeswax stub, runs)', T.PROPS['C-right'], 'wax'),
    ('prop', 'amber fungus F2 (north wall foot)', T.PROPS['F-left'], 'fungus'), ('prop', 'amber fungus F1 (south outcrop)', T.PROPS['F-right'], 'fungus'),
    ('prop', 'doll husk H1 (left, slumped)', off([[335, 125], [390, 118], [430, 150], [425, 200], [400, 215], [385, 250], [388, 300], [360, 330], [300, 350], [250, 365],
                                                 [200, 395], [150, 400], [115, 375], [150, 320], [200, 270], [240, 245], [270, 215], [330, 205], [335, 170]], 1100, 780), 'husk'),
    ('prop', 'doll husk H2 (right, sprawled)', off([[490, 150], [540, 135], [590, 160], [595, 210], [640, 240], [700, 250], [745, 265], [740, 300], [700, 300], [720, 340],
                                                   [800, 400], [840, 430], [830, 470], [790, 480], [740, 450], [690, 410], [640, 400], [600, 380], [560, 350], [520, 330],
                                                   [480, 320], [470, 290], [500, 250], [500, 215]], 1100, 780), 'husk'),
    ('prop', 'brass wire frame W1 (pegs and strung wires)', [[280, 340], [1000, 470], [1010, 820], [300, 820]], 'wire'),
    ('prop', 'hanging roots R1 (through the sky hole)', [[1440, 60], [1990, 60], [1990, 520], [1440, 520]], 'root'),
    ('prop', 'cobwebs, east roof corner', [[2220, 280], [2520, 280], [2520, 580], [2220, 580]], 'web'),
    ('prop', 'cobwebs, exit surround', [[1060, 560], [1300, 560], [1300, 800], [1060, 800]], 'web'),
]
BACKGROUND = [('background', 'sky through the crazed hole', T.TR['SK01'], lambda: L > 82),
              ('background', 'R01 tunnel darkness', T.TR['EX01'], lambda: L < 16),
              ('background', 'blind alcove darkness', [[2080, 1010], [2110, 760], [2200, 660], [2330, 650], [2420, 740], [2450, 1012]], lambda: L < 14)]

def prop_mask(rule, zone):
    if rule == 'flame': m = (L > 78) & (Hh > 60) & (Hh < 110)
    elif rule == 'wax': m = (C < 34) & (L > 30) & (Hh > 55) & (Hh < 105)
    elif rule == 'fungus': m = (C > 28) & (Hh > 50) & (Hh < 95) & (L > 35)
    elif rule == 'husk': m = (E > 7.5) & (C < 16)
    elif rule == 'wire': m = (tophat > 7) & (C > 6) & (L > 22)
    elif rule == 'root': m = (tophat > 6) & (C < 18) & (L > 30)
    elif rule == 'web': m = (tophat > 3.5) & (C < 10) & (L > 8)
    m &= zone
    m = cv2.morphologyEx(m.astype(np.uint8), cv2.MORPH_CLOSE, k(1 if rule in ('wire', 'root', 'web') else 2)).astype(bool) & zone
    if rule in ('flame', 'wax', 'fungus', 'husk'):  # keep the main blobs
        n, cl, st, _ = cv2.connectedComponentsWithStats(m.astype(np.uint8), 8)
        keep = np.zeros(n, bool); keep[1:] = st[1:, 4] >= max(40, 0.08 * st[1:, 4].max() if n > 1 else 0); m = keep[cl]
        if rule in ('husk',): m = ndi.binary_fill_holes(cv2.morphologyEx(m.astype(np.uint8), cv2.MORPH_CLOSE, k(5)).astype(bool)) & zone
    return m

def main():
    stones = json.load(open(os.path.join(T.OUT, 'stones.json')))
    sid = cv2.imread(os.path.join(T.OUT, 'stone_ids.png'), cv2.IMREAD_UNCHANGED).astype(np.int32)
    lab = np.zeros((H, W), np.int32); meta = []
    def claim(mask, cls, name, extra=None):
        m = mask & (lab == 0)
        if m.sum() < 12: return None
        meta.append(dict(cls=cls, name=name, **(extra or {}))); lab[m] = len(meta); return len(meta)
    # props and their effects first: they sit in front of the stones
    for cls, name, zone, rule in PROPS:
        claim(prop_mask(rule, pm(zone)), cls, name)
    # stones
    for s in stones['stones']:
        claim(sid == int(s['id'][1:]), 'stone', f"{s['kind']} {s['id']}", {'stone': s['id']})
    # effects: the light shaft where the haze dominates, the sky-rim glare
    shaft = T.SHAFT & (C < 12) & (L > cv2.GaussianBlur(L, (0, 0), 30) + 2)
    shaft = cv2.morphologyEx(shaft.astype(np.uint8), cv2.MORPH_OPEN, k(2)).astype(bool)
    claim(shaft, 'effect', 'light shaft from the sky hole (haze, motes)')
    for cls, name, poly, rule in BACKGROUND: claim(pm(poly) & rule(), cls, name)
    # roof cavities: large deep-shadow voids above the walls
    void = (L < 7) & ~T.FLOOR
    n, cl, st, _ = cv2.connectedComponentsWithStats(cv2.morphologyEx(void.astype(np.uint8), cv2.MORPH_OPEN, k(3)), 8)
    for i in np.argsort(-st[:, 4])[:40]:
        if i == 0 or st[i, 4] < 4000: continue
        claim(cl == i, 'background', f'deep shadow void {len([m for m in meta if m["name"].startswith("deep shadow")]) + 1}')
    # terrain: the rest, by material class, in compact patches (seeds on a grid, nearest seed wins)
    rest = lab == 0
    cls_map = np.select([T.FLOOR & T.GOLD, T.FLOOR & ((T.GAP) | (L < 9)), T.FLOOR & (E > 7), T.FLOOR, (L < 9)],
                        [1, 2, 3, 4, 5], 6)
    names = {1: 'gold seam band', 2: 'dark seam and gap', 3: 'grit and gravel', 4: 'floor surface between pieces', 5: 'clay crevice and deep shadow', 6: 'clay wall and roof surface'}
    gy, gx = np.mgrid[0:H, 0:W]
    for c_, nm in names.items():
        m = rest & (cls_map == c_)
        if m.sum() == 0: continue
        step = 210 if c_ in (1, 2) else 330
        cell = (gy // step) * 1000 + (gx // step)
        cm = np.where(m, cell, -1)
        for cv_ in np.unique(cm[cm >= 0]):
            mm = cm == cv_
            if mm.sum() < 150: continue
            claim(mm, 'terrain', f'{nm}, cell r{cv_ // 1000}c{cv_ % 1000}')
    # leftovers (tiny bits) join the nearest region
    if (lab == 0).any():
        _, (iy, ix) = ndi.distance_transform_edt(lab == 0, return_indices=True); lab = lab[iy, ix]
    finish(lab, meta)

def finish(lab, meta):
    n = len(meta); flat = lab.ravel(); rgb = I.reshape(-1, 3)[:, ::-1]
    order = np.argsort(flat, kind='stable'); counts = np.bincount(flat, minlength=n + 1)
    offsets = np.r_[0, np.cumsum(counts[1:])]; colours = rgb[order]
    np.savez_compressed(os.path.join(OUT, 'regions.npz'), label=lab.astype(np.uint16), rgb=colours.astype(np.uint8), offsets=offsets.astype(np.int64))
    ok, digest = rebuild_check()
    objs = ndi.find_objects(lab); regions = []
    for i in range(1, n + 1):
        sl = objs[i - 1]; m = lab[sl] == i; y0, x0 = sl[0].start, sl[1].start
        cs, _ = cv2.findContours(m.astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
        cs = sorted(cs, key=cv2.contourArea, reverse=True)[:6]
        outl = [(cv2.approxPolyDP(c, 1.5, True)[:, 0] + [x0, y0]).tolist() for c in cs if len(c) >= 3]
        pix = colours[offsets[i - 1]:offsets[i]]
        r = {'id': f'R{i:04d}', 'class': meta[i - 1]['cls'], 'name': meta[i - 1]['name'], 'bbox': [int(x0), int(y0), int(sl[1].stop), int(sl[0].stop)],
             'area_px': int(counts[i]), 'rgb_mean': pix.mean(0).round(1).tolist(), 'rgb_std': pix.std(0).round(1).tolist(), 'outline': outl}
        if 'stone' in meta[i - 1]: r['stone'] = meta[i - 1]['stone']
        regions.append(r)
    cnt = {'regions': n, 'by_class': {c: sum(r['class'] == c for r in regions) for c in ('stone', 'prop', 'effect', 'background', 'terrain')}}
    json.dump({'source': 'Plate 01 Shard Fall, native 2752x1536', 'positions': 'regions.npz label (uint16, raster order)',
               'colours': 'regions.npz rgb (uint8, region-major, raster order inside a region), offsets', 'counts': cnt, 'regions': regions},
              open(os.path.join(OUT, 'regions.json'), 'w'), separators=(',', ':'))
    json.dump({'exact': ok, 'sha256_reference_pixels': digest[0], 'sha256_rebuilt_pixels': digest[1], 'regions': n,
               'pixels': int(H * W), 'method': 'rebuild(): for each region place its colours at its label positions in raster order'},
              open(os.path.join(OUT, 'Reconstruct_check.json'), 'w'), indent=1)
    print(json.dumps(cnt), 'exact rebuild', ok)
    pal = {'stone': (255, 255, 255), 'prop': (60, 200, 255), 'effect': (255, 200, 120), 'background': (255, 120, 190), 'terrain': (120, 220, 140)}
    vis = (I * 0.6).astype(np.uint8); ids_cls = np.array([None] + [r['class'] for r in regions])
    edge = cv2.morphologyEx(lab.astype(np.float32), cv2.MORPH_GRADIENT, np.ones((3, 3))) > 0
    for c_, col in pal.items():
        m = edge & np.isin(lab, [i + 1 for i, r in enumerate(regions) if r['class'] == c_]); vis[m] = col[::-1]
    cv2.imwrite(os.path.join(OUT, 'Regions_overlay.jpg'), vis, [cv2.IMWRITE_JPEG_QUALITY, 86])

def rebuild(npz_path=os.path.join(OUT, 'regions.npz')):
    z = np.load(npz_path); lab = z['label'].astype(np.int64); flat = lab.ravel()
    order = np.argsort(flat, kind='stable'); out = np.zeros((flat.size, 3), np.uint8); out[order] = z['rgb']
    return out.reshape(lab.shape[0], lab.shape[1], 3)

def rebuild_check():
    ref = cv2.cvtColor(cv2.imread(T.REF, cv2.IMREAD_UNCHANGED), cv2.COLOR_BGR2RGB); got = rebuild()
    return bool(np.array_equal(ref, got)), (hashlib.sha256(ref.tobytes()).hexdigest(), hashlib.sha256(got.tobytes()).hexdigest())

if __name__ == '__main__':
    main()
