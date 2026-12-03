#!/usr/bin/env python3
"""Compare two screenshots of the same view: colour difference (CIE76 delta-E in Lab, D65) and fine-detail change.

Region measured: the whole frame minus the viewer's mini-map box (x 1040-1280, y 360-720 of a 1280 x 720 viewer shot), unless --full.
Reports mean, p50, p95 and p99 delta-E, the share of pixels above 2, 5 and 10, the mean Lab shift, and the fine-detail RMS
(image minus its 5 px Gaussian blur, on luminance) of each image. With --sheet, writes before | after | delta-E heat map.
With --scales, also the delta-E with the finest detail taken out (Gaussian blur of 1-8 px, 8-32 px tile means) and the delta-E
of the region's mean colour: at what size on screen the difference lives.

    python3 plate01_view_compare.py BEFORE AFTER [--full] [--scales] [--sheet OUT.jpg] [--json OUT.json]
"""
import argparse, json, sys
import numpy as np
from PIL import Image, ImageFilter

def lab(rgb8):
    c = rgb8.astype(np.float64) / 255.0; c = np.where(c > 0.04045, ((c + 0.055) / 1.055) ** 2.4, c / 12.92)
    M = np.array([[0.4124564, 0.3575761, 0.1804375], [0.2126729, 0.7151522, 0.0721750], [0.0193339, 0.1191920, 0.9503041]])
    xyz = c @ M.T / np.array([0.95047, 1.0, 1.08883]); f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)

def detail(img, mask):
    g = img.convert('L'); a = np.asarray(g, np.float64); b = np.asarray(g.filter(ImageFilter.GaussianBlur(5)), np.float64)
    return float(np.sqrt(((a - b) ** 2)[mask].mean()))

def compare(p0, p1, full=False):
    A, B = Image.open(p0).convert('RGB'), Image.open(p1).convert('RGB')
    if A.size != B.size: raise SystemExit(f'sizes differ: {A.size} {B.size}')
    a, b = np.asarray(A), np.asarray(B); h, w = a.shape[:2]; mask = np.ones((h, w), bool)
    if not full and (w, h) == (1280, 720): mask[360:, 1040:] = False   # the mini-map
    La, Lb = lab(a), lab(b); dE = np.linalg.norm(La - Lb, axis=2); d = dE[mask]
    out = {'region': 'whole frame' if full or (w, h) != (1280, 720) else 'whole frame minus the mini-map (x 1040-1280, y 360-720)', 'pixels': int(mask.sum()),
           'delta_e_mean': round(float(d.mean()), 3), 'delta_e_p50_p95_p99': [round(float(np.percentile(d, q)), 2) for q in (50, 95, 99)],
           'share_above_2_5_10': [round(float((d > t).mean()), 4) for t in (2, 5, 10)],
           'mean_lab_shift': [round(float((Lb - La)[mask][:, k].mean()), 3) for k in range(3)],
           'fine_detail_rms_before_after': [round(detail(A, mask), 3), round(detail(B, mask), 3)]}
    return out, A, B, dE, mask

def by_scale(A, B, mask, sigmas=(1, 2, 4, 8), tiles=(8, 16, 32)):
    """Delta-E with the finest detail taken out: both images blurred (Gaussian, sigma in px) or averaged over square tiles (Lab mean per
    tile; a tile counts only if all its pixels are in the region). Says at what size on screen the difference lives."""
    out = {'blur_sigma_px_mean_p95': {}, 'tile_px_mean_p95': {}}
    for s in sigmas:
        d = np.linalg.norm(lab(np.asarray(A.filter(ImageFilter.GaussianBlur(s)))) - lab(np.asarray(B.filter(ImageFilter.GaussianBlur(s)))), axis=2)[mask]
        out['blur_sigma_px_mean_p95'][s] = [round(float(d.mean()), 3), round(float(np.percentile(d, 95)), 2)]
    la, lb = lab(np.asarray(A)), lab(np.asarray(B)); h, w = la.shape[:2]
    for t in tiles:
        H, W = h // t, w // t; ta, tb = (x[:H * t, :W * t].reshape(H, t, W, t, 3).mean((1, 3)) for x in (la, lb)); keep = mask[:H * t, :W * t].reshape(H, t, W, t).all((1, 3))
        d = np.linalg.norm(ta - tb, axis=2)[keep]; out['tile_px_mean_p95'][t] = [round(float(d.mean()), 3), round(float(np.percentile(d, 95)), 2)]
    out['frame_mean_colour_delta_e'] = round(float(np.linalg.norm(la[mask].mean(0) - lb[mask].mean(0))), 3)
    return out

if __name__ == '__main__':
    ap = argparse.ArgumentParser(); ap.add_argument('before'); ap.add_argument('after'); ap.add_argument('--full', action='store_true')
    ap.add_argument('--sheet'); ap.add_argument('--json'); ap.add_argument('--scales', action='store_true', help='also delta-E with the finest detail taken out (by_scale)'); a = ap.parse_args()
    out, A, B, dE, mask = compare(a.before, a.after, a.full)
    if a.scales: out['by_scale'] = by_scale(A, B, mask)
    print(json.dumps(out))
    if a.json: json.dump(out, open(a.json, 'w'), indent=1)
    if a.sheet:
        heat = np.clip(dE / 10.0, 0, 1); hm = (np.stack([heat, heat * 0.35, 1 - heat], -1) * 255 * np.where(mask, 1, 0.3)[..., None]).astype(np.uint8)
        w, h = A.size; s = Image.new('RGB', (w * 3, h)); s.paste(A, (0, 0)); s.paste(B, (w, 0)); s.paste(Image.fromarray(hm), (2 * w, 0))
        s.resize((w * 3 // 2, h // 2), Image.LANCZOS).save(a.sheet, quality=90)
