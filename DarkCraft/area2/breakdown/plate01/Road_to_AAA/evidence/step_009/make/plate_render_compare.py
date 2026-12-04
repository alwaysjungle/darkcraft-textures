#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the plate camera's Blender render before and after, both made by today's builder (plate01_tripo_kit.py), the before
one is step 8's kit's own (since step 6 the builder renders the plate camera on every export: the kit before this step's
renders/plate_camera.png and plate_camera_void.png), the after one as the kit is now built. Reports the scorecard's art match
(plate01_road.art_match: region colour difference against the painting, by plan surface) for both, the per-pixel colour change
between them (CIE76 delta-E on the full frame: mean, and the share of pixels that changed by more than 5), the share of the frame that
sees out of the room (the builder's void render: alpha under 128) for both, and writes a sheet: before, after, and the change (white
where delta-E is 10 or more).
    python3 plate_render_compare.py BEFORE_DIR AFTER_DIR OUT.json OUT.jpg
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R


def lab(a):
    a = a / 255.; a = np.where(a > 0.04045, ((a + 0.055) / 1.055) ** 2.4, a / 12.92)
    xyz = a @ np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]).T / np.array([0.9505, 1, 1.089])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116); return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def main():
    b, a, dj, di = sys.argv[1:5]
    B = np.asarray(Image.open(os.path.join(b, 'plate_camera.png')).convert('RGB')).astype(float); A = np.asarray(Image.open(os.path.join(a, 'plate_camera.png')).convert('RGB')).astype(float)
    dE = np.linalg.norm(lab(A) - lab(B), axis=-1)
    void = lambda d: round(float((np.asarray(Image.open(os.path.join(d, 'plate_camera_void.png')).convert('RGBA'))[..., 3] < 128).mean()), 4)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'size_px': list(B.shape[1::-1]),
           'art_match_before': R.art_match(os.path.join(b, 'plate_camera.png')), 'art_match_after': R.art_match(os.path.join(a, 'plate_camera.png')),
           'pixel_dE_mean': round(float(dE.mean()), 2), 'pixel_dE_over_5_share': round(float((dE > 5).mean()), 4), 'pixel_dE_over_10_share': round(float((dE > 10).mean()), 4),
           'void_share_before': void(b), 'void_share_after': void(a)}
    for k in ('art_match_before', 'art_match_after'): rep[k] = {x: rep[k][x] for x in ('weighted_dE', 'weighted_abs_dL', 'frame_dL', 'by_surface')}
    json.dump(rep, open(dj, 'w'), indent=1)
    w, h = B.shape[1], B.shape[0]; s = 0.5; W_, H_ = int(w * s), int(h * s); sheet = Image.new('RGB', (W_ * 3 + 40, H_ + 40), (18, 16, 15)); d = ImageDraw.Draw(sheet)
    for i, (im, t) in enumerate([(B, 'before (step 8: P01-N, P01-S and P01-W at true proportions)'), (A, 'after (P01-NE too, roof rim drawn onto it)'), (np.repeat(np.clip(dE * 25.5, 0, 255)[..., None], 3, -1), 'change: delta-E, white at 10 or more')]):
        sheet.paste(Image.fromarray(im.astype(np.uint8)).resize((W_, H_), Image.LANCZOS), (10 + i * (W_ + 10), 30)); d.text((10 + i * (W_ + 10), 8), t, fill=(235, 235, 235))
    sheet.save(di, quality=90); print(json.dumps({k: v for k, v in rep.items() if not k.startswith('art_match')}), rep['art_match_before']['weighted_dE'], rep['art_match_after']['weighted_dE'])


if __name__ == '__main__':
    main()
