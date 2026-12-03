#!/usr/bin/env python3
"""Road step 3: how big the pieces' triangles are on screen in the viewer's plate view (1280 x 720), before and after.

The plate camera is the viewer's PLATE preset (Map_Pieces/kit/viewer/index.html: position, right, up, back, horizontal fov 97.139
degrees; plan coordinates, which are the kit's). Every triangle of the eleven structural pieces with all three corners at least
0.3 m in front of the camera and its centre within 100 px of the frame is projected (no occlusion test, so hidden triangles count
too). Reports sqrt(screen area) in pixels: the median triangle, and the median and 90th percentile weighted by screen area (half of
the projected surface is covered by triangles at least the weighted median in size).
    python3 plate_view_triangle_size.py OUT.json [--before-rev 9f57f0e]
"""
import json, os, subprocess, sys, tempfile
import numpy as np
REPO = subprocess.check_output(['git', '-C', os.path.dirname(os.path.abspath(__file__)), 'rev-parse', '--show-toplevel'], text=True).strip()
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_collision_check as C
KIT = os.path.join(REPO, 'DarkCraft', 'area2', 'breakdown', 'plate01', 'Map_Pieces', 'kit')
PIECES = ['P01-NW', 'P01-N', 'P01-NE', 'P01-W', 'P01-C', 'P01-E', 'P01-SW', 'P01-S', 'P01-SE', 'P01-FLOOR', 'P01-ROOF']
POS = np.array([4.9069, 18.396, 5.6513]); RIGHT = np.array([-0.56173, -0.82446, 0.06868]); UP = np.array([0.05331, 0.04677, 0.99748]); BACK = np.array([-0.8256, 0.56398, 0.01768])
W, H = 1280, 720; FOCAL = (W / 2) / np.tan(np.radians(97.139 / 2))

def sizes(kit):
    out = []
    for pid in PIECES:
        V, F, _ = C.read_glb(os.path.join(kit, pid + '.glb')); X = V - POS; xc, yc, zc = X @ RIGHT, X @ UP, -(X @ BACK)
        px, py = W / 2 + FOCAL * xc / np.maximum(zc, 1e-6), H / 2 - FOCAL * yc / np.maximum(zc, 1e-6); a, b, c = F.T
        ok = (zc[a] > 0.3) & (zc[b] > 0.3) & (zc[c] > 0.3); cx, cy = (px[a] + px[b] + px[c]) / 3, (py[a] + py[b] + py[c]) / 3
        ok &= (cx > -100) & (cx < W + 100) & (cy > -100) & (cy < H + 100)
        out.append(0.5 * np.abs((px[b] - px[a]) * (py[c] - py[a]) - (px[c] - px[a]) * (py[b] - py[a]))[ok])
    A = np.concatenate(out); s = np.sqrt(A); o = np.argsort(s); cw = np.cumsum(A[o]) / A.sum()
    return {'triangles_in_view': int(len(A)), 'median_px': round(float(np.median(s)), 1), 'area_weighted_median_px': round(float(s[o][np.searchsorted(cw, 0.5)]), 1),
            'area_weighted_p90_px': round(float(s[o][np.searchsorted(cw, 0.9)]), 1)}

if __name__ == '__main__':
    out = sys.argv[1]; rev = sys.argv[sys.argv.index('--before-rev') + 1] if '--before-rev' in sys.argv else '9f57f0e'
    before = tempfile.mkdtemp(prefix='kit_before_')
    for pid in PIECES:
        open(os.path.join(before, pid + '.glb'), 'wb').write(subprocess.check_output(['git', '-C', REPO, 'show', f'{rev}:' + os.path.relpath(os.path.join(KIT, pid + '.glb'), REPO)]))
    r = {'what': 'sqrt(screen area) of the structural pieces\' triangles in the viewer plate view, 1280 x 720, pixels', 'before_rev': rev, 'before': sizes(before), 'after': sizes(KIT)}
    json.dump(r, open(out, 'w'), indent=1); print(json.dumps(r))
