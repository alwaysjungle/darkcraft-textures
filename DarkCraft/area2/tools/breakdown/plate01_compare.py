"""Plate 01 Shard Fall, process step 8/9: reference on the left, Blender on the right, full frame and matching close-ups,
with the differences measured: region colour (CIE76 dE on region means), edge alignment (px from each art edge to the
nearest render edge), luminance SSIM, and gold seam widths re-measured in the render along the traced seams.

    python3 plate01_compare.py <render.png> <tag>   -> Views/Compare_<tag>_full.jpg, Views/Compare_<tag>_closeups.jpg,
                                                        Build/Checks/Compare_<tag>.json
"""
import os, sys, json, cv2, numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); B = os.path.join(os.path.dirname(os.path.dirname(HERE)), 'breakdown', 'plate01'); F = os.path.join(B, 'Foundation')
CROPS = [('heap and husks', (1150, 820, 2000, 1260)), ('foreground plates and gold seams', (380, 1250, 1180, 1536)),
         ('left candle, bench and wire frame', (250, 350, 1100, 1100)), ('right arch, outcrop and fungus', (1950, 600, 2752, 1400))]

def label(img, text, scale=1.0):
    cv2.rectangle(img, (0, 0), (int(16 + 13 * len(text) * scale), int(34 * scale)), (18, 16, 15), -1)
    cv2.putText(img, text, (8, int(24 * scale)), cv2.FONT_HERSHEY_SIMPLEX, 0.7 * scale, (235, 230, 220), 1, cv2.LINE_AA); return img

def ssim(a, b):
    a = a.astype(np.float32); b = b.astype(np.float32); g = lambda x: cv2.GaussianBlur(x, (0, 0), 1.5)
    ma, mb = g(a), g(b); va, vb, cab = g(a * a) - ma * ma, g(b * b) - mb * mb, g(a * b) - ma * mb
    c1, c2 = (0.01 * 255) ** 2, (0.03 * 255) ** 2; return float((((2 * ma * mb + c1) * (2 * cab + c2)) / ((ma * ma + mb * mb + c1) * (va + vb + c2))).mean())

def main(render_path, tag):
    ref = cv2.imread(os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png')); H, W = ref.shape[:2]
    ren = cv2.imread(render_path); ren = cv2.resize(ren, (W, H), interpolation=cv2.INTER_LANCZOS4) if ren.shape[:2] != (H, W) else ren
    lab = np.load(os.path.join(F, 'Regions', 'regions.npz'))['label'].astype(np.int32); rg = json.load(open(os.path.join(F, 'Regions', 'regions.json')))['regions']
    LA = cv2.cvtColor(ref, cv2.COLOR_BGR2Lab).astype(np.float32); LB = cv2.cvtColor(ren, cv2.COLOR_BGR2Lab).astype(np.float32)
    LA[..., 0] *= 100 / 255; LB[..., 0] *= 100 / 255; LA[..., 1:] -= 128; LB[..., 1:] -= 128
    n = lab.max() + 1; cnt = np.bincount(lab.ravel(), minlength=n).astype(np.float64)
    ma = np.stack([np.bincount(lab.ravel(), LA[..., c].ravel(), n) for c in range(3)], 1) / np.maximum(cnt, 1)[:, None]
    mb = np.stack([np.bincount(lab.ravel(), LB[..., c].ravel(), n) for c in range(3)], 1) / np.maximum(cnt, 1)[:, None]
    dE = np.linalg.norm(ma - mb, axis=1); per = {}
    for r in rg:
        i = int(r['id'][1:]); per.setdefault(r['class'], []).append((float(dE[i]), r['id'], r['name'], int(cnt[i])))
    colour = {c: {'regions': len(v), 'median_dE': round(float(np.median([x[0] for x in v])), 2), 'area_weighted_dE': round(float(np.average([x[0] for x in v], weights=[x[3] for x in v])), 2)} for c, v in per.items()}
    worst = sorted([x for v in per.values() for x in v if x[3] > 3000], key=lambda x: -x[0])[:12]
    ga, gb = cv2.GaussianBlur(cv2.cvtColor(ref, cv2.COLOR_BGR2GRAY), (0, 0), 2), cv2.GaussianBlur(cv2.cvtColor(ren, cv2.COLOR_BGR2GRAY), (0, 0), 2)
    ea, eb = cv2.Canny(ga, 30, 80) > 0, cv2.Canny(gb, 30, 80) > 0
    dist = cv2.distanceTransform((~eb).astype(np.uint8), cv2.DIST_L2, 5); dpx = dist[ea]
    edges = {'art_edge_px': int(ea.sum()), 'render_edge_px': int(eb.sum()), 'median_px': round(float(np.median(dpx)), 2), 'p90_px': round(float(np.percentile(dpx, 90)), 2),
             'within_3px': round(float((dpx <= 3).mean()), 3)}
    s_full = ssim(cv2.resize(ga, (W // 2, H // 2)), cv2.resize(gb, (W // 2, H // 2)))
    # gold seam widths in the render, measured the same way as in the art (strongest edge either side, along the seam normal)
    st = json.load(open(os.path.join(F, 'Stones', 'stones.json'))); sid = cv2.imread(os.path.join(F, 'Stones', 'stone_ids.png'), cv2.IMREAD_UNCHANGED).astype(np.int32)
    G = np.hypot(cv2.Sobel(gb.astype(np.float32), cv2.CV_32F, 1, 0), cv2.Sobel(gb.astype(np.float32), cv2.CV_32F, 0, 1))
    import plate01_stones as T
    diffs = []
    for s in st['seams']:
        if s['kind'] != 'gold seam': continue
        a, b = (int(x[1:]) for x in s['between']); rw = [v for v in T.seam_in_art(s['path'], a, b, sid, G) if v is not None]
        aw = [v for v in s['art_widths_px'] if v is not None]
        if rw and aw: diffs.append(abs(float(np.median(rw)) - float(np.median(aw))))
    seams = {'gold_seams_compared': len(diffs), 'median_abs_width_diff_px': round(float(np.median(diffs)), 2) if diffs else None}
    out = {'render': os.path.relpath(render_path, B), 'colour_dE': colour, 'worst_regions': [{'id': w[1], 'name': w[2], 'dE': round(w[0], 1)} for w in worst],
           'edges': edges, 'ssim_luma_half_res': round(s_full, 3), 'seams': seams}
    json.dump(out, open(os.path.join(B, 'Build', 'Checks', f'Compare_{tag}.json'), 'w'), indent=1)
    side = np.concatenate([label(ref.copy(), 'Reference (plate 01, native)', 2.0), np.full((H, 24, 3), 18, np.uint8), label(ren.copy(), f'Blender ({tag}, matched camera)', 2.0)], 1)
    cv2.imwrite(os.path.join(B, 'Views', f'Compare_{tag}_full.jpg'), side, [cv2.IMWRITE_JPEG_QUALITY, 90])
    rows = []
    for name, (x0, y0, x1, y1) in CROPS:
        a = ref[y0:y1, x0:x1]; b = ren[y0:y1, x0:x1]; s_ = 900 / a.shape[1]; a = cv2.resize(a, None, fx=s_, fy=s_); b = cv2.resize(b, None, fx=s_, fy=s_)
        rows.append(np.concatenate([label(a, 'Ref: ' + name), np.full((a.shape[0], 12, 3), 18, np.uint8), label(b, 'Blender: ' + name)], 1))
    wmax = max(r_.shape[1] for r_ in rows); rows = [np.pad(r_, ((0, 12), (0, wmax - r_.shape[1]), (0, 0)), constant_values=18) for r_ in rows]
    cv2.imwrite(os.path.join(B, 'Views', f'Compare_{tag}_closeups.jpg'), np.concatenate(rows, 0), [cv2.IMWRITE_JPEG_QUALITY, 88])
    print(json.dumps({k: out[k] for k in ('colour_dE', 'edges', 'ssim_luma_half_res', 'seams')}))

if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
