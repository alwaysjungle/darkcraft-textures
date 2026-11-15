"""Edge overlay for the target-match loop (round C3c): the target's edges (red) and an engine
render's edges (cyan) over the dimmed target, white where they agree within `tol` px, plus a 10%
grid with u/v labels so layout errors read as distances in frame units.

    python tools/target_match/overlay.py <target.png> <render.png> <out.png> [--tol 6] [--q 0.9]

Prints JSON: edge precision (render edges near a target edge), recall (target edges near a render
edge) and their F score. Edges are thinned Sobel maxima of a blurred luma at 800x450, so they are
the big shapes (silhouettes, bank lines, wall tops), not felt fibres.
"""
import json
import sys

import numpy as np
from PIL import Image, ImageDraw

W, H = 1600, 900


def load(p, size):
    im = Image.open(p).convert('RGB')
    w, h = im.size
    a = size[0] / size[1]
    if w / h > a:
        nw = int(round(h * a))
        x0 = (w - nw) // 2
        im = im.crop((x0, 0, x0 + nw, h))
    else:
        nh = int(round(w / a))
        y0 = (h - nh) // 2
        im = im.crop((0, y0, w, y0 + nh))
    return np.asarray(im.resize(size, Image.LANCZOS), dtype=np.float32) / 255.0


def blur(g, n):
    for _ in range(n):
        p = np.pad(g, 1, mode='edge')
        g = (p[:-2, :-2] + 2 * p[:-2, 1:-1] + p[:-2, 2:] + 2 * p[1:-1, :-2] + 4 * p[1:-1, 1:-1] + 2 * p[1:-1, 2:]
             + p[2:, :-2] + 2 * p[2:, 1:-1] + p[2:, 2:]) / 16.0
    return g


def edges(rgb, q):
    g = blur(rgb @ np.array([0.299, 0.587, 0.114], dtype=np.float32), 3)
    p = np.pad(g, 1, mode='edge')
    gx = (p[:-2, 2:] + 2 * p[1:-1, 2:] + p[2:, 2:]) - (p[:-2, :-2] + 2 * p[1:-1, :-2] + p[2:, :-2])
    gy = (p[2:, :-2] + 2 * p[2:, 1:-1] + p[2:, 2:]) - (p[:-2, :-2] + 2 * p[:-2, 1:-1] + p[:-2, 2:])
    m = np.hypot(gx, gy)
    ang = (np.round(np.arctan2(gy, gx) / (np.pi / 4)) % 4).astype(int)
    mp = np.pad(m, 1)
    hh, ww = m.shape
    keep = np.zeros(m.shape, dtype=bool)
    for k, ((a1, b1), (a2, b2)) in {0: ((0, 1), (0, -1)), 1: ((1, 1), (-1, -1)), 2: ((1, 0), (-1, 0)), 3: ((1, -1), (-1, 1))}.items():
        n1 = mp[1 + a1:hh + 1 + a1, 1 + b1:ww + 1 + b1]
        n2 = mp[1 + a2:hh + 1 + a2, 1 + b2:ww + 1 + b2]
        keep |= (ang == k) & (m >= n1) & (m >= n2)
    return keep & (m > np.quantile(m, q))


def dilate(e, r):
    d = e.copy()
    for _ in range(r):
        p = np.pad(d, 1)
        d = p[1:-1, 1:-1] | p[:-2, 1:-1] | p[2:, 1:-1] | p[1:-1, :-2] | p[1:-1, 2:]
    return d


def up(e):
    return np.asarray(Image.fromarray(e.astype(np.uint8) * 255).resize((W, H), Image.NEAREST)) > 0


def main(a):
    tol = int(a[a.index('--tol') + 1]) if '--tol' in a else 6
    q = float(a[a.index('--q') + 1]) if '--q' in a else 0.9
    tgt, ren = load(a[0], (800, 450)), load(a[1], (800, 450))
    et, er = edges(tgt, q), edges(ren, q)
    t2 = tol // 2
    near_t, near_r = dilate(et, t2), dilate(er, t2)
    prec = float(near_t[er].mean()) if er.any() else 0.0
    rec = float(near_r[et].mean()) if et.any() else 0.0
    f = 2 * prec * rec / max(prec + rec, 1e-9)
    bg = load(a[0], (W, H)) * 0.42
    ET, ER = dilate(up(et), 1), dilate(up(er), 1)
    out = (bg * 255).astype(np.uint8)
    out[ET] = (255, 70, 60)
    out[ER] = (0, 225, 255)
    out[ET & ER] = (255, 255, 255)
    im = Image.fromarray(out)
    d = ImageDraw.Draw(im)
    for i in range(1, 10):
        x, y = W * i // 10, H * i // 10
        d.line([(x, 0), (x, H)], fill=(90, 90, 90), width=1)
        d.line([(0, y), (W, y)], fill=(90, 90, 90), width=1)
        d.text((x + 3, 3), f'u{i / 10:.1f}', fill=(230, 230, 120))
        d.text((3, y + 2), f'v{i / 10:.1f}', fill=(230, 230, 120))
    d.text((8, H - 18), f'red target edges | cyan engine edges | white agree ({tol}px)  P {prec:.3f} R {rec:.3f} F {f:.3f}', fill=(255, 255, 255))
    im.save(a[2])
    print(json.dumps({'out': a[2], 'precision': round(prec, 4), 'recall': round(rec, 4), 'f': round(f, 4), 'tol_px': tol}))


if __name__ == '__main__':
    main(sys.argv[1:])
