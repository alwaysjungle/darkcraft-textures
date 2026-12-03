#!/usr/bin/env python3
"""Road step 4 evidence images.
  1. pinhole_specks.jpg: each pinhole-sized speck left after step 3: the gap-test capture (magenta background) | the same view as the
     viewer shows it, 160 x 120 px around the speck at 3x, with what the ray trace found (from trace_144_after_step3.json).
  2. extra_views_sheet.jpg: 24 of the 200 random views (every eighth), kit-only captures at 1/4 size, with their background pixel count.
  3. background_outside_sky_hole.jpg: the 24 audit views with the most background outside the sky hole (step 37's count), kit-only
     captures at 1/4 size: red where a background pixel's ray hits nothing and does not leave through the roof's opening, blue where
     it does (the sky hole). Each view is traced again here (plate01_pinhole_trace), so the colours are the trace's, not a guess.
    python3 sheets4.py MAG_DIR VIEWER_DIR EXTRA_KIT_ONLY_DIR KIT_ONLY_144_DIR EVIDENCE_DIR
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont

def font(sz):
    for p in ('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf', '/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf'):
        if os.path.exists(p): return ImageFont.truetype(p, sz)
    return ImageFont.load_default()

def main():
    mag, nor, xmag, k144, E = sys.argv[1:6]; T = json.load(open(os.path.join(E, 'trace_144_after_step3.json'))); tiles = []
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
    ImageDraw.Draw(g).text((8, 12), f"24 of the 200 random views (every eighth), kit-only captures at 1/4 size; magenta is empty background. Over all 200: {X['total']['magenta_px']:,} background px, "
                           f"{X['total']['through']} through a piece, {X['total']['edge']} on a surface's edge.", fill=(235, 235, 235), font=font(16))
    for i, vid in enumerate(ids):
        im = Image.open(os.path.join(xmag, vid + '.png')).convert('RGB').resize((320, 180), Image.LANCZOS); x, y = (i % 4) * 330, 50 + (i // 4) * 205
        g.paste(im, (x, y)); ImageDraw.Draw(g).text((x + 2, y + 182), f"{vid}: {X['views'][vid]['magenta_px']:,} px background", fill=(220, 220, 220), font=font(13))
    g.save(os.path.join(E, 'extra_views_sheet.jpg'), quality=85)
    # 3. background outside the sky hole (step 37's count), traced again here
    REPO = os.path.abspath(os.path.join(E, *(['..'] * 7))); sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_pinhole_trace as PT
    KT = json.load(open(os.path.join(E, 'trace_144_kit_only.json'))); out = lambda v: v.get('between_px', 0) - v.get('between_through_sky_hole_px', 0)
    ids = [v for v in sorted(KT['views'], key=lambda v: -out(KT['views'][v])) if out(KT['views'][v]) > 0][:24]
    shots = {s_['id']: s_ for s_ in json.load(open(os.path.join(E, '..', '..', 'audit', 'shots.json')))}; K = PT.load_kit(); S = PT.roof_openings(K, KT['sky_hole']['kit_json_circle'])
    M = PT.masks(os.path.join(E, 'masks_144_kit_only.npz'), ids); g = Image.new('RGB', (4 * 320 + 30, 6 * 205 + 50), (15, 15, 15)); tot = KT['total']
    ImageDraw.Draw(g).text((8, 12), f"Background outside the sky hole (red) and through it (blue), kit-only captures, the 24 audit views with the most red. All 144: {tot['between'] - tot['between_through_sky_hole']:,} px red, {tot['between_through_sky_hole']:,} px blue.", fill=(235, 235, 235), font=font(16))
    for i, vid in enumerate(ids):
        cam = PT.camera(shots[vid]['pos'], shots[vid]['at']); qx, qy, cls, *_ = PT.classify(cam, K, M[vid]); sky = PT.sky_share(cam, qx, qy, S) & (cls == 'between'); red = (cls == 'between') & ~sky
        a = np.asarray(Image.open(os.path.join(k144, vid + '.png')).convert('RGB')).copy(); a[qy[red], qx[red]] = (255, 40, 40); a[qy[sky], qx[sky]] = (60, 140, 255)
        assert int(red.sum()) == out(KT['views'][vid]), (vid, int(red.sum()), out(KT['views'][vid]))
        x, y = (i % 4) * 330, 50 + (i // 4) * 205; g.paste(Image.fromarray(a).resize((320, 180), Image.LANCZOS), (x, y))
        ImageDraw.Draw(g).text((x + 2, y + 182), f"{vid}: {int(red.sum()):,} px red, {int(sky.sum()):,} px blue", fill=(220, 220, 220), font=font(13))
    g.save(os.path.join(E, 'background_outside_sky_hole.jpg'), quality=85); print('sheets written:', len(tiles), 'specks; 24 extra views;', len(ids), 'views with background outside the sky hole')

if __name__ == '__main__': main()
