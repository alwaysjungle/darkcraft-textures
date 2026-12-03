#!/usr/bin/env python3
"""Road step 8: does the roof reach anywhere it did not before? Each kit's P01-ROOF.glb triangles drawn in plan (seen from above) into
0.05 m cells (PIL's polygon fill, a cell counted when a triangle covers it) over x -3 to 6 m and y 5 to 20 m, the west side of the kit
(all the roof that the bend onto P01-W moves): the cells roofed after but not before, and how far the farthest of them lies from the
roof before; the cells roofed before but not after; and per 1 m band of y, the westmost roofed x, before and after. The picture: roofed
before and after grey, before only orange, after only red; P01-W's wall line in plan (plate01_map_pieces outline) black.
    python3 roof_reach.py KIT_BEFORE KIT_AFTER OUT.json OUT.png"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
from wall_top_cover import load   # noqa: E402  (same folder)
X0, X1, Y0, Y1, C = -3.0, 6.0, 5.0, 20.0, 0.05


def raster(kit_dir):
    V, F = load(os.path.join(kit_dir, 'P01-ROOF.glb')); T = V[F]
    m = (T[:, :, 0].min(1) < X1) & (T[:, :, 0].max(1) > X0) & (T[:, :, 1].min(1) < Y1) & (T[:, :, 1].max(1) > Y0)
    nx, ny = int(round((X1 - X0) / C)), int(round((Y1 - Y0) / C)); im = Image.new('1', (nx, ny), 0); d = ImageDraw.Draw(im)
    for t in T[m]: d.polygon([((p[0] - X0) / C, (p[1] - Y0) / C) for p in t], fill=1, outline=1)
    return np.array(im, bool)


def main():
    kb, ka, dest, png = sys.argv[1:5]; M0, M1 = raster(kb), raster(ka); new, lost = M1 & ~M0, M0 & ~M1
    dist = ndimage.distance_transform_edt(~M0) * C
    def west(M, j0, j1):
        cols = np.where(M[j0:j1].any(0))[0]; return round(X0 + C * (cols.min() + 0.5), 2) if len(cols) else None
    bands = {}
    for yb in np.arange(6.0, 19.0, 1.0):
        j0, j1 = int(round((yb - Y0) / C)), int(round((yb + 1 - Y0) / C)); bands[f'{yb:g}_to_{yb + 1:g}'] = {'before': west(M0, j0, j1), 'after': west(M1, j0, j1)}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'cell_m': C, 'area_x_y_m': [[X0, X1], [Y0, Y1]],
           'cells_roofed_before': int(M0.sum()), 'cells_roofed_after': int(M1.sum()),
           'cells_roofed_after_not_before': int(new.sum()), 'their_farthest_from_the_roof_before_m': round(float(dist[new].max()), 3) if new.any() else 0.0,
           'cells_roofed_before_not_after': int(lost.sum()), 'their_area_m2': round(float(lost.sum() * C * C), 2),
           'westmost_roofed_x_m_by_1_m_band_of_y': bands}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in rep.items() if k != 'what'}))
    rgb = np.full(M0.shape + (3,), 255, np.uint8); rgb[M0 & M1] = (170, 170, 170); rgb[lost] = (240, 150, 40); rgb[new] = (220, 30, 30)
    argv = sys.argv; sys.argv = sys.argv[:1]
    try: import plate01_map_pieces as MP
    finally: sys.argv = argv
    im = Image.fromarray(rgb[::-1]).resize((rgb.shape[1] * 3, rgb.shape[0] * 3), Image.NEAREST); d = ImageDraw.Draw(im); O = np.array(MP.O, float)
    pts = [((p[0] - X0) / C * 3, (Y1 - p[1]) / C * 3) for p in np.vstack([O, O[:1]])]; d.line(pts, fill=(0, 0, 0), width=2)
    for yv in range(6, 20, 2): d.text((4, (Y1 - yv) / C * 3 - 6), f'y {yv}', fill=(0, 0, 0))
    for xv in range(-2, 6, 2): d.text(((xv - X0) / C * 3 + 2, im.size[1] - 14), f'x {xv}', fill=(0, 0, 0))
    im.save(png)


if __name__ == '__main__':
    main()
