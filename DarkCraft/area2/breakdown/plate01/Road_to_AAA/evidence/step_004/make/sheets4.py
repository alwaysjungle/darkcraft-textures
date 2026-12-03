#!/usr/bin/env python3
"""Road step 4 evidence images.
  1. pinhole_specks.jpg: each pinhole-sized speck left after step 3: the gap-test capture (magenta background) | the same view as the
     viewer shows it, 160 x 120 px around the speck at 3x, with what the ray trace found (from trace_144_after_step3.json).
  2. extra_views_sheet.jpg: 24 of the 200 random views (every eighth), magenta captures at 1/4 size, with their background pixel count.
    python3 sheets4.py MAG_DIR VIEWER_DIR EXTRA_MAG_DIR EVIDENCE_DIR
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont

def font(sz):
    for p in ('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf', '/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf'):
        if os.path.exists(p): return ImageFont.truetype(p, sz)
    return ImageFont.load_default()

def main():
    mag, nor, xmag, E = sys.argv[1:5]; T = json.load(open(os.path.join(E, 'trace_144_after_step3.json'))); tiles = []
    for vid, v in sorted(T['views'].items()):
        for b in v.get('pinhole_list', []):
            cx, cy = b['at']; x0, y0 = int(np.clip(cx - 80, 0, 1280 - 160)), int(np.clip(cy - 60, 0, 720 - 120))
            a = Image.open(os.path.join(mag, vid + '.png')).convert('RGB').crop((x0, y0, x0 + 160, y0 + 120)).resize((480, 360), Image.NEAREST)
            n = Image.open(os.path.join(nor, vid + '.jpg')).convert('RGB').crop((x0, y0, x0 + 160, y0 + 120)).resize((480, 360), Image.NEAREST)
            t = Image.new('RGB', (970, 430), (20, 20, 20)); t.paste(a, (0, 70)); t.paste(n, (490, 70)); d = ImageDraw.Draw(t)
            near = '; '.join(f'{p} {mm} mm at {m} m' for p, mm, m in (b['nearest_pieces_mm_at_m'] or []))
            d.text((6, 4), f"{vid}: {b['px']} px at {tuple(b['at'])}{' (on the frame edge)' if b['touches_frame_edge'] else ''}. Crop x {x0}, y {y0}, at 3x.", fill=(240, 240, 240), font=font(17))
            d.text((6, 26), f"Ray trace: {b['kind']}. The ray passes {near}.", fill=(240, 220, 150), font=font(15))
            d.text((6, 47), 'left: gap-test capture (empty background magenta) | right: the viewer as it shows it', fill=(190, 190, 190), font=font(14)); tiles.append(t)
    s = Image.new('RGB', (970 * 2 + 10, 440 * ((len(tiles) + 1) // 2)), (0, 0, 0))
    for i, t in enumerate(tiles): s.paste(t, ((i % 2) * 980, (i // 2) * 440))
    s.save(os.path.join(E, 'pinhole_specks.jpg'), quality=88)
    X = json.load(open(os.path.join(E, 'trace_200_more_views.json'))); ids = sorted(X['views'])[::8][:24]; g = Image.new('RGB', (4 * 320 + 30, 6 * 205 + 50), (15, 15, 15))
    ImageDraw.Draw(g).text((8, 12), f"24 of the 200 random views (every eighth), gap-test captures at 1/4 size; magenta is empty background. Over all 200: {X['total']['magenta_px']:,} background px, {X['total']['through']} through a piece.", fill=(235, 235, 235), font=font(16))
    for i, vid in enumerate(ids):
        im = Image.open(os.path.join(xmag, vid + '.png')).convert('RGB').resize((320, 180), Image.LANCZOS); x, y = (i % 4) * 330, 50 + (i // 4) * 205
        g.paste(im, (x, y)); ImageDraw.Draw(g).text((x + 2, y + 182), f"{vid}: {X['views'][vid]['magenta_px']:,} px background", fill=(220, 220, 220), font=font(13))
    g.save(os.path.join(E, 'extra_views_sheet.jpg'), quality=85); print('sheets written:', len(tiles), 'specks;', len(ids), 'extra views')

if __name__ == '__main__': main()
