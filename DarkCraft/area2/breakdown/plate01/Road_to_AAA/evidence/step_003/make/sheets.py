#!/usr/bin/env python3
"""Road step 3 evidence images.
  1. plate_view_before_after_heat.jpg: the plate view before | after | delta-E heat map (blue 0 to red 10 and over; the mini-map box dimmed)
  2. plate_view_crops.jpg: the 4 places where the plate view changed most (31 px mean delta-E, non-overlapping), before | after at 2x
  3. views_most_changed.jpg: the 4 audit views with the highest mean delta-E, before | after | heat
    python3 sheets.py BEFORE_DIR AFTER_DIR VIEWS_REPORT.json OUT_DIR   (capture folders of plate01_view_capture.js)
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', '..', '..', '..', 'tools', 'breakdown'))
import plate01_view_compare as VC

def font(sz):
    for p in ('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf', '/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf'):
        if os.path.exists(p): return ImageFont.truetype(p, sz)
    return ImageFont.load_default()

def heat(dE, mask):
    h = np.clip(dE / 10.0, 0, 1); return Image.fromarray((np.stack([h, h * 0.35, 1 - h], -1) * 255 * np.where(mask, 1, 0.3)[..., None]).astype(np.uint8))

def label(im, txt, sz=22):
    d = ImageDraw.Draw(im); f = font(sz); d.rectangle([0, 0, d.textlength(txt, font=f) + 16, sz + 12], fill=(0, 0, 0)); d.text((8, 5), txt, fill=(255, 255, 255), font=f); return im

def main():
    b, a, rep, out = sys.argv[1:5]; os.makedirs(out, exist_ok=True); R = json.load(open(rep))
    r, A, B, dE, mask = VC.compare(os.path.join(b, 'V_plate.png'), os.path.join(a, 'V_plate.png'))
    w, h = A.size; s = Image.new('RGB', (w * 3, h + 60), (20, 20, 20))
    s.paste(label(A.copy(), 'before: 30,000-triangle pieces'), (0, 60)); s.paste(label(B.copy(), 'after: full density (LOD0)'), (w, 60)); s.paste(label(heat(dE, mask), 'delta-E: blue 0, red 10 and over'), (2 * w, 60))
    ImageDraw.Draw(s).text((12, 14), f"Plate view, 1280 x 720, repository viewer. Region: whole frame minus the mini-map box (dimmed). Mean delta-E {r['delta_e_mean']}, p50/p95/p99 {r['delta_e_p50_p95_p99']}, share over 2/5/10: {r['share_above_2_5_10']}", fill=(235, 235, 235), font=font(24))
    s.resize((s.width * 2 // 3, s.height * 2 // 3), Image.LANCZOS).save(os.path.join(out, 'plate_view_before_after_heat.jpg'), quality=90)
    # where it changed most: 4 windows of 128 px with the highest mean delta-E, apart from each other
    m = ndimage.uniform_filter(np.where(mask, dE, 0), 31); m[~mask] = 0; picks = []
    for _ in range(4):
        y, x = np.unravel_index(np.argmax(m), m.shape); picks.append((x, y)); m[max(0, y - 128):y + 128, max(0, x - 128):x + 128] = 0
    tiles = []
    for x, y in picks:
        x0, y0 = int(np.clip(x - 64, 0, w - 128)), int(np.clip(y - 64, 0, h - 128)); box = (x0, y0, x0 + 128, y0 + 128)
        local = float(dE[y0:y0 + 128, x0:x0 + 128][mask[y0:y0 + 128, x0:x0 + 128]].mean())
        t = Image.new('RGB', (512 + 8, 256 + 40), (20, 20, 20)); t.paste(A.crop(box).resize((256, 256), Image.NEAREST), (0, 40)); t.paste(B.crop(box).resize((256, 256), Image.NEAREST), (264, 40))
        ImageDraw.Draw(t).text((6, 8), f"x {x0}-{x0 + 128}, y {y0}-{y0 + 128}: mean delta-E {local:.2f} (before | after)", fill=(235, 235, 235), font=font(15)); tiles.append(t)
    g = Image.new('RGB', (2 * 520 + 10, 2 * 296 + 10), (20, 20, 20))
    for i, t in enumerate(tiles): g.paste(t, ((i % 2) * 530, (i // 2) * 306))
    g.save(os.path.join(out, 'plate_view_crops.jpg'), quality=92)
    worst = [k for _, k in R['audit_views_delta_e_mean']['worst_5'][:4]]; rows = []
    for k in worst:
        pb, pa = os.path.join(b, k + '.jpg'), os.path.join(a, k + '.jpg'); r2, A2, B2, dE2, m2 = VC.compare(pb, pa); row = Image.new('RGB', (3 * 640, 360 + 34), (20, 20, 20))
        for i, im in enumerate((A2, B2, heat(dE2, m2))): row.paste(im.resize((640, 360), Image.LANCZOS), (i * 640, 34))
        ImageDraw.Draw(row).text((8, 6), f"{k}: mean delta-E {r2['delta_e_mean']} (before | after | heat, blue 0 to red 10)", fill=(235, 235, 235), font=font(20)); rows.append(row)
    sheet = Image.new('RGB', (3 * 640, len(rows) * 394), (20, 20, 20))
    for i, row in enumerate(rows): sheet.paste(row, (0, i * 394))
    sheet.save(os.path.join(out, 'views_most_changed.jpg'), quality=88); print('sheets written', picks)

if __name__ == '__main__': main()
