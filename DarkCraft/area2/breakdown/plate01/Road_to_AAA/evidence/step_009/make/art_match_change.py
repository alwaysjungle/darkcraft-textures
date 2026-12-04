#!/usr/bin/env python3
"""Road step 9: where the plate camera's render changed, by the art match's own surfaces.

The scorecard's art match (plate01_road.art_match) compares the mean colour of the render with the painting's over each plan surface:
the painting's regions (Foundation/Regions/regions.npz, every 4th pixel), grouped by their plan surface, with the render resized onto
that grid (box filter). This takes the same grid and the same groups, and for each surface gives:
  - its grid pixels, and the share of the frame they are;
  - the render's mean Lab over them before and after, the painting's, and the art match's dL and dE for each kit (as the scorecard);
  - per grid pixel, the change between the two renders (CIE76 delta-E): its mean, and the share of the surface's pixels that changed by
    more than 5 and by more than 10;
  - where those changed by more than 10 are: their box on the frame (fractions of its width and height, 0 at the top left) and the
    share of them in each third of the frame across (left, middle, right);
  - the change of mean L that the pixels changed by more than 10 make (their share times their mean dL), against the surface's whole
    change of mean L.
Last, the lit opening seen through the sky hole, on the full frame (1376 x 768): the pixels of the frame's top 30% whose L is over 65
(and over 75), in each render: how many, their centroid and their box (pixels, and fractions of the frame's width and height). The
shaft's sunlit far wall is the brightest surface there.
The plate camera looks south-east across the room from its north-west (the kit's renders/plate_camera.png); P01-NE and the drawn
roof over it are at the left of its frame.
    python3 art_match_change.py BEFORE_PNG AFTER_PNG OUT.json"""
import json, os, sys
from collections import defaultdict
import numpy as np
from PIL import Image
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
r2 = lambda v: round(float(v), 2)


def lab(a):
    a = a / 255.; a = np.where(a > 0.04045, ((a + 0.055) / 1.055) ** 2.4, a / 12.92)
    xyz = a @ np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]).T / np.array([0.9505, 1, 1.089])
    f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116); return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def main():
    pb, pa, dest = sys.argv[1:4]
    L = np.load(os.path.join(R.B, 'Foundation', 'Regions', 'regions.npz'))['label'][::4, ::4]
    regs = json.load(open(os.path.join(R.B, 'Foundation', 'Regions', 'regions.json')))['regions']
    size = (L.shape[1], L.shape[0])
    ref = np.asarray(Image.open(os.path.join(R.B, 'Foundation', 'Reference', 'Plate01_Shard_Fall.png')).convert('RGB').resize(size, Image.BOX)).astype(float)
    B = np.asarray(Image.open(pb).convert('RGB').resize(size, Image.BOX)).astype(float); A = np.asarray(Image.open(pa).convert('RGB').resize(size, Image.BOX)).astype(float)
    lB, lA = lab(B), lab(A); dE = np.linalg.norm(lA - lB, axis=-1); dL = lA[..., 0] - lB[..., 0]
    grp = defaultdict(list)
    for i, it in enumerate(regs): grp[(it.get('plan') or {}).get('surface') or it['class']].append(i + 1)
    H, W = L.shape; YY, XX = np.mgrid[0:H, 0:W]; out = {}
    for s, ids in sorted(grp.items()):
        m = np.isin(L, ids)
        if m.sum() < 120: continue
        a = lab(ref[m].mean(0)); cb, ca = lab(B[m].mean(0)), lab(A[m].mean(0)); big = m & (dE > 10)
        r = {'grid_pixels': int(m.sum()), 'share_of_the_frame': round(float(m.mean()), 4),
             'render_mean_L_before_after': [r2(cb[0]), r2(ca[0])], 'painting_mean_L': r2(a[0]),
             'art_match_dL_dE_before': [r2(cb[0] - a[0]), r2(np.linalg.norm(cb - a))], 'art_match_dL_dE_after': [r2(ca[0] - a[0]), r2(np.linalg.norm(ca - a))],
             'pixel_dE_mean': r2(dE[m].mean()), 'changed_over_5_share': round(float((dE[m] > 5).mean()), 4), 'changed_over_10_share': round(float((dE[m] > 10).mean()), 4)}
        if big.any():
            r['changed_over_10_box_x_y_fraction_of_frame'] = [[r2(XX[big].min() / W), r2(XX[big].max() / W)], [r2(YY[big].min() / H), r2(YY[big].max() / H)]]
            r['changed_over_10_share_left_middle_right_third'] = [round(float(((XX[big] * 3) // W == k).mean()), 3) for k in range(3)]
            r['mean_L_change_of_the_surface'] = r2(dL[m].mean())
            r['of_it_from_the_pixels_changed_over_10'] = r2(dL[big].sum() / m.sum())
        out[s] = r
    lit = {}
    for th in (65, 75):
        for nm, p in (('before', pb), ('after', pa)):
            F = np.asarray(Image.open(p).convert('RGB')).astype(float); Hf, Wf = F.shape[:2]; m = np.zeros((Hf, Wf), bool); m[:int(0.3 * Hf)] = True
            m &= lab(F)[..., 0] > th; yy, xx = np.nonzero(m)
            lit.setdefault(f'L_over_{th}', {})[nm] = {'pixels': int(m.sum()), 'centroid_x_y_fraction': [round(float(xx.mean() / Wf), 4), round(float(yy.mean() / Hf), 4)],
                                                     'box_x_px': [int(xx.min()), int(xx.max())], 'box_y_px': [int(yy.min()), int(yy.max())]}
        d = lit[f'L_over_{th}']; d['pixels_after_over_before'] = round(d['after']['pixels'] / d['before']['pixels'], 4)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'grid_px': [W, H], 'frame_pixel_dE_mean': r2(dE.mean()),
           'frame_changed_over_10_share': round(float((dE > 10).mean()), 4), 'by_surface': out, 'lit_opening_through_the_sky_hole': lit}
    json.dump(rep, open(dest, 'w'), indent=1)
    print(json.dumps(lit))
    for s, r in out.items(): print(f"{s:14s} {r['share_of_the_frame']:.3f}  L {r['render_mean_L_before_after']}  dE {r['art_match_dL_dE_before']}->{r['art_match_dL_dE_after']}  chg>10 {r['changed_over_10_share']}  box {r.get('changed_over_10_box_x_y_fraction_of_frame')}  thirds {r.get('changed_over_10_share_left_middle_right_third')}  dL {r.get('mean_L_change_of_the_surface')} from>10 {r.get('of_it_from_the_pixels_changed_over_10')}")


if __name__ == '__main__':
    main()
