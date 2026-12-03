#!/usr/bin/env python3
"""Road step 5: how much the viewer's plate-camera view (V_plate, 1280 x 720, colour as players see it) changed, before against after:
CIE76 delta-E per pixel (sRGB to Lab, D65), over the whole frame and over the frame without the mini-map box (x 1040-1279, y 360-719).
    python3 plate_view_change.py BEFORE.png AFTER.png [OUT.json]
"""
import json, sys
import numpy as np
from PIL import Image
def lab(p):
    c = np.asarray(Image.open(p).convert('RGB'), np.float64) / 255.0; c = np.where(c > 0.04045, ((c + 0.055) / 1.055) ** 2.4, c / 12.92)
    xyz = c @ np.array([[0.4124564, 0.3575761, 0.1804375], [0.2126729, 0.7151522, 0.0721750], [0.0193339, 0.1191920, 0.9503041]]).T / np.array([0.95047, 1.0, 1.08883])
    f = np.where(xyz > (6 / 29) ** 3, np.cbrt(xyz), xyz / (3 * (6 / 29) ** 2) + 4 / 29)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)
d = np.linalg.norm(lab(sys.argv[1]) - lab(sys.argv[2]), axis=2); m = np.ones_like(d, bool); m[360:, 1040:] = False
r = {'what': __doc__.split('\n    python3')[0].strip(), 'whole_frame': {'mean': round(float(d.mean()), 2), 'p95': round(float(np.percentile(d, 95)), 2), 'max': round(float(d.max()), 1)},
     'without_the_mini_map': {'mean': round(float(d[m].mean()), 2), 'p95': round(float(np.percentile(d[m], 95)), 2), 'share_above_2': round(float((d[m] > 2).mean()), 4), 'share_above_5': round(float((d[m] > 5).mean()), 4)}}
print(r)
if len(sys.argv) > 3: json.dump(r, open(sys.argv[3], 'w'), indent=1)
