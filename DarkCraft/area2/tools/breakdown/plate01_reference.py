#!/usr/bin/env python3
"""Plate 01 Shard Fall, methods 1, 2 and 4: candidate plate faces from the art, the review decisions, gold-seam joints with
widths, and the four ownership rasters. Native pixels of Foundation/Reference/Plate01_Shard_Fall.png (2752 x 1536)."""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
F = os.path.join(AREA, 'breakdown', 'plate01', 'Foundation'); T = os.path.join(F, 'Reference', 'Trace'); G = os.path.join(F, 'Full_Translation', 'Geometry')
img = np.asarray(Image.open(os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png')).convert('RGB')).astype(np.float32) / 255
H, W, _ = img.shape; r, g, b = img[..., 0], img[..., 1], img[..., 2]
mx, mn = img.max(2), img.min(2); sat = (mx - mn) / (mx + 1e-6); v = mx; L = (0.2126 * r + 0.7152 * g + 0.0722 * b) * 255
hue = np.degrees(np.arctan2(np.sqrt(3) * (g - b), 2 * r - g - b)) % 360
gold = (sat > 0.42) & (v > 0.42) & (hue > 30) & (hue < 62)
clay = (sat > 0.30) & (v > 0.12) & ((hue < 32) | (hue > 340)) & (r > g * 1.15)
plate = (sat < 0.24) & (v > 0.40)
crack = L < nd.uniform_filter(L, 15) - 22
floor_zone = np.zeros((H, W), bool); floor_zone[1150:, :] = True; floor_zone[990:1150, 1000:2450] = True

# ---- method 1: candidates = connected plate pieces separated by gold seams and cracks; review by recorded criteria
sep = nd.binary_dilation(gold | crack, iterations=2)
cand_mask = nd.binary_opening(plate & ~sep & floor_zone, iterations=2)
lab, n = nd.label(cand_mask); objs = nd.find_objects(lab); area = nd.sum(np.ones_like(lab), lab, np.arange(1, n + 1))
edge_support = nd.binary_dilation(gold | crack | ~plate, iterations=3)
cands, faces, opens = [], [], []
for i, sl in enumerate(objs, 1):
    if area[i - 1] < 600: continue
    m = lab[sl] == i; bd = m & ~nd.binary_erosion(m); sup = float(edge_support[sl][bd].mean()) if bd.any() else 0
    hull_fill = float(m.sum() / ((sl[0].stop - sl[0].start) * (sl[1].stop - sl[1].start)))
    touches_frame = sl[0].stop >= H - 1 or sl[1].start <= 0 or sl[1].stop >= W - 1
    if area[i - 1] >= 2500 and sup >= 0.55 and hull_fill >= 0.35 and not touches_frame: dec, why = 'keep_face', 'perimeter supported by seams or cracks'
    elif area[i - 1] >= 2500: dec, why = 'open_edge', 'cut by the frame' if touches_frame else 'perimeter partly unsupported (shadow or heap overlap)'
    else: dec, why = 'reject', 'too small to read as a plate'
    ys, xs = np.nonzero(m); cid = f'C{len(cands) + 1:04d}'
    rec = {'id': cid, 'label': i, 'area_px': int(area[i - 1]), 'support': round(sup, 3), 'fill': round(hull_fill, 3), 'decision': dec, 'why': why,
           'bbox': [int(sl[1].start), int(sl[0].start), int(sl[1].stop - 1), int(sl[0].stop - 1)]}
    cands.append(rec)
    if dec == 'keep_face': faces.append(rec)
    elif dec == 'open_edge': opens.append(rec)

face_ids = np.zeros((H, W), np.int32); outlines = []
import cv2
for k, f in enumerate(faces, 1):
    f['face'] = f'P{k:03d}'; m = (lab == f['label']).astype(np.uint8); face_ids[m > 0] = k
    cs, _ = cv2.findContours(m, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE); c = max(cs, key=cv2.contourArea)
    c = cv2.approxPolyDP(c, 2.0, True)[:, 0, :]; outlines.append({'id': f['face'], 'candidate': f['id'], 'outline': c.tolist(), 'bbox': f['bbox'], 'area_px': f['area_px']})

# ---- method 2: joints = gold seam pixels between two kept faces; widths across the seam (bright band, 0.25 px steps)
def widths_along(mask_pts, Lb, step=0.25, half=10):
    ys, xs = mask_pts; P = np.c_[xs, ys].astype(float); c = P.mean(0); u, s_, vt = np.linalg.svd(P - c, full_matrices=False)
    t = vt[0]; nrm = np.array([-t[1], t[0]]); proj = (P - c) @ t; out = []
    for s in np.linspace(proj.min(), proj.max(), max(3, int((proj.max() - proj.min()) / 6))):
        q = c + t * s; off = np.arange(-half, half + 1e-9, step)
        vals = nd.map_coordinates(Lb, [q[1] + nrm[1] * off, q[0] + nrm[0] * off], order=1, mode='nearest')
        base, pk = np.median(vals), vals.max(); thr = (base + pk) / 2; hi = vals > thr
        if pk - base > 18 and hi.any():
            i = int(np.argmax(vals)); l = rr = i
            while l > 0 and hi[l - 1]: l -= 1
            while rr < len(vals) - 1 and hi[rr + 1]: rr += 1
            out.append(round((rr - l + 1) * step, 2))
    return out, (c - t * (proj.max() - proj.min()) / 2).tolist(), (c + t * (proj.max() - proj.min()) / 2).tolist()

joints = []; dil = {k: nd.binary_dilation(face_ids == k, iterations=14) for k in range(1, len(faces) + 1)}
for a in range(1, len(faces) + 1):
    for bb in range(a + 1, len(faces) + 1):
        zone = dil[a] & dil[bb] & (gold | (crack & ~plate))
        if zone.sum() < 30: continue
        w, p0, p1 = widths_along(np.nonzero(zone), L)
        if len(w) < 2: continue
        joints.append({'id': f'J{len(joints) + 1:03d}', 'between': [faces[a - 1]['face'], faces[bb - 1]['face']], 'kind': 'gold seam',
                       'path': [[round(p0[0], 1), round(p0[1], 1)], [round(p1[0], 1), round(p1[1], 1)]], 'widths_px': w,
                       'median_px': float(np.median(w)), 'step_px': 0.25})

os.makedirs(T, exist_ok=True)
json.dump(cands, open(os.path.join(T, 'Candidate_Review.json'), 'w'), indent=1)
rb = {'candidates': len(cands), 'faces': len(faces), 'joints': len(joints), 'open_edges': len(opens),
      'rejected': sum(c['decision'] == 'reject' for c in cands),
      'criteria': 'keep_face: area >= 2500 px, seam/crack support >= 0.55 of the perimeter, fill >= 0.35, not cut by the frame; '
                  'open_edge: large but cut by the frame or partly unsupported; reject: < 2500 px. Reviewed by eye on the board.'}
json.dump(rb, open(os.path.join(T, 'Review_Readback.json'), 'w'), indent=1)
json.dump({'faces': outlines, 'joints': joints, 'raster': 'stone_ids.png', 'units': 'native image px'}, open(os.path.join(T, 'geometry.json'), 'w'), indent=1)
Image.fromarray((face_ids * 37 % 251 + (face_ids > 0) * 4).astype(np.uint8)).save(os.path.join(T, 'stone_ids.png'))

# ---- method 4: four ownership rasters + feature records (context from material classes, parts from traces and faces)
tr = json.load(open(os.path.join(T, 'reviewed_traces.json')))['traces']
ctx = np.zeros((H, W), np.int32); names = {}
for k, (nm, m) in enumerate([('clay walls and roof', clay), ('mended plate floor', plate & floor_zone), ('gravel floor', (sat < .25) & (v <= .4) & (v > .08) & floor_zone),
                             ('void and deep shadow', v <= .08), ('light shaft and sky', (v > .55) & (sat < .2) & ~floor_zone)], 1):
    ctx[m & (ctx == 0)] = k; names[str(k)] = 'X%02d %s' % (k, nm)
feats = [{'id': 'X%02d' % k, 'layer': 'context', 'name': nm.split(' ', 1)[1]} for k, nm in enumerate(names.values(), 1)]
part_im = Image.new('I', (W, H), 0); path_im = Image.new('I', (W, H), 0); opt_im = Image.new('I', (W, H), 0)
pid = {}; dp, dl, do = ImageDraw.Draw(part_im), ImageDraw.Draw(path_im), ImageDraw.Draw(opt_im)
def add(layer, rid, nm, pts, width=None):
    k = len(pid) + 1; pid[str(k)] = rid
    (dp if layer == 'part' else do if layer == 'optical' else dl).__getattribute__('line' if width else 'polygon')([tuple(p) for p in pts], **({'fill': k, 'width': width} if width else {'fill': k}))
    feats.append({'id': rid, 'layer': layer, 'name': nm, ('path' if width else 'poly'): pts, **({'width': width} if width else {})})
for t in tr:
    if t['kind'] == 'heap_outline': add('part', 'HP01', 'shard heap with two doll husks', t['points'])
    elif t['kind'] == 'exit_opening': add('part', 'EX01', 'exit R01 (dark, cobwebbed)', t['points'])
    elif t['kind'] == 'roof_hole_rim': add('part', 'SK01', 'crazed sky hole', t['points'])
    elif t['kind'] in ('wall_base', 'opening'): add('path', t['id'], t['side'], t['points'], 6)
for o in outlines: add('part', o['id'], 'mended plate', o['outline'])
for j in joints: add('path', j['id'], 'gold seam', j['path'], 4)
warm = (r - b) * v
for k, (nm, m) in enumerate([('candle and fungus glow', (warm > .28) & (v > .6)), ('shaft light', (v > .62) & (sat < .15) & ~floor_zone)], 1):
    lab2, n2 = nd.label(nd.binary_opening(m, iterations=2))
    for j, sl in enumerate(nd.find_objects(lab2), 1):
        if (lab2[sl] == j).sum() < 150: continue
        y0, y1, x0, x1 = sl[0].start, sl[0].stop, sl[1].start, sl[1].stop
        add('optical', f'O{k}{j:03d}', nm, [[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
arrs = {'context': ctx, 'part': np.asarray(part_im, np.int32), 'path': np.asarray(path_im, np.int32), 'optical': np.asarray(opt_im, np.int32)}
idx = {**{f'context:{k}': v for k, v in names.items()}, **pid}
np.savez_compressed(os.path.join(G, 'labels.npz'), **arrs, index=np.array(json.dumps(pid)))
json.dump(feats, open(os.path.join(G, 'features.json'), 'w'), indent=1)
counts = {k: sum(f['layer'] == k for f in feats) for k in ('context', 'part', 'path', 'optical')}
print(json.dumps({'candidates': len(cands), 'faces': len(faces), 'joints': len(joints), 'open_edges': len(opens), 'rejected': rb['rejected'],
                  'joint_median_px': float(np.median([j['median_px'] for j in joints])) if joints else None, 'layers': counts}))
