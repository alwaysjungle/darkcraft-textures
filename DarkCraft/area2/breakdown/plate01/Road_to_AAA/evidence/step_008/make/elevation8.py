#!/usr/bin/env python3
"""Road step 8: P01-W's colour drawn flat at true scale, before and after this step (pure numpy, no Blender).

An orthographic view of P01-W alone (its GLB: every triangle at its node transform, in kit space, Z up), 1 px = 1 cm, z 0 on the
same row in every panel:
  the wall seen from the room   looking west (-x) at y 7.9-15.8 (north on the right): the whole piece, its wall (x 0.3-4, the face
                                at x 2.5-4) and the low floor apron it carries in front of it (x 4-8.2, z under 0.4 m, seen edge on).
Each pixel takes the first surface along its ray (a z-buffer over every triangle) and the base colour image's texel at that point's
UV (nearest texel; glTF puts v = 0 at the image's top). No light: the colour as painted, drawn at the piece's own proportions.

The texture's streaks, measured on each panel: the mean absolute luminance step between neighbouring pixels along the horizontal
(G_h) and along the vertical (G_v), over the pairs where both pixels are on the surface. Horizontal bands (strata) make G_v larger;
vertical streaks make G_h larger. A texture drawn s times as tall lowers G_v by about s, so G_h/G_v grows by about s.
    python3 elevation8.py KIT_BEFORE KIT_AFTER OUT.jpg OUT.json
"""
import io, json, os, sys
import numpy as np
from PIL import Image, ImageDraw
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate01_kit_watertight as WT
import texel_stretch as TS
PX = 0.01; Z0, Z1 = -2.4, 7.7
VIEWS = {'wall': {'look': 'west (-x), north on the right', 'h': 1, 'depth': 0, 'h0': 7.9, 'h1': 15.8, 'flip': False}}


def base_colour(glb):
    J, BIN = WT._glb(glb); m = J['materials'][0]; img = J['images'][J['textures'][m['pbrMetallicRoughness']['baseColorTexture']['index']]['source']]
    bv = J['bufferViews'][img['bufferView']]; o = bv.get('byteOffset', 0)
    return np.asarray(Image.open(io.BytesIO(bytes(BIN[o:o + bv['byteLength']]))).convert('RGB'))


def elevation(P, UV, F, IMG, v):
    """z-buffered orthographic render: returns the colour (H, W, 3) and a mask of covered pixels."""
    h, dp = v['h'], v['depth']; W = int(round((v['h1'] - v['h0']) / PX)); H = int(round((Z1 - Z0) / PX))
    zbuf = np.full((H, W), -np.inf); uvb = np.zeros((H, W, 2))
    A, B, C = P[F[:, 0]], P[F[:, 1]], P[F[:, 2]]
    for t in range(len(F)):
        a, b, c = A[t], B[t], C[t]
        xs = np.array([a[h], b[h], c[h]]); zs = np.array([a[2], b[2], c[2]])
        c0 = int(np.floor((xs.min() - v['h0']) / PX)); c1 = int(np.ceil((xs.max() - v['h0']) / PX))
        r0 = int(np.floor((Z1 - zs.max()) / PX)); r1 = int(np.ceil((Z1 - zs.min()) / PX))
        c0, c1, r0, r1 = max(c0, 0), min(c1, W - 1), max(r0, 0), min(r1, H - 1)
        if c0 > c1 or r0 > r1: continue
        det = (xs[1] - xs[0]) * (zs[2] - zs[0]) - (xs[2] - xs[0]) * (zs[1] - zs[0])
        if abs(det) < 1e-12: continue
        cc, rr = np.meshgrid(np.arange(c0, c1 + 1), np.arange(r0, r1 + 1))
        px = v['h0'] + (cc + 0.5) * PX; pz = Z1 - (rr + 0.5) * PX
        l1 = ((px - xs[0]) * (zs[2] - zs[0]) - (xs[2] - xs[0]) * (pz - zs[0])) / det
        l2 = ((xs[1] - xs[0]) * (pz - zs[0]) - (px - xs[0]) * (zs[1] - zs[0])) / det; l0 = 1 - l1 - l2
        ins = (l0 >= -1e-9) & (l1 >= -1e-9) & (l2 >= -1e-9)
        if not ins.any(): continue
        d = l0 * a[dp] + l1 * b[dp] + l2 * c[dp]; rr, cc, d, l0, l1, l2 = rr[ins], cc[ins], d[ins], l0[ins], l1[ins], l2[ins]
        nearer = d > zbuf[rr, cc]
        if not nearer.any(): continue
        rr, cc = rr[nearer], cc[nearer]; zbuf[rr, cc] = d[nearer]
        uvb[rr, cc] = l0[nearer, None] * UV[F[t, 0]] + l1[nearer, None] * UV[F[t, 1]] + l2[nearer, None] * UV[F[t, 2]]
    mask = np.isfinite(zbuf)
    if v['flip']: zbuf, uvb, mask = zbuf[:, ::-1], uvb[:, ::-1], mask[:, ::-1]   # looking south: east (+x) on the left, as a person sees it
    ih, iw = IMG.shape[:2]; u = np.clip((uvb[..., 0] % 1.0) * iw, 0, iw - 1).astype(int); w = np.clip((uvb[..., 1] % 1.0) * ih, 0, ih - 1).astype(int)
    col = IMG[w, u]; col[~mask] = 255
    return col, mask


def streaks(col, mask):
    L = col.astype(np.float64) @ np.array([0.2126, 0.7152, 0.0722])
    mh = mask[:, 1:] & mask[:, :-1]; mv = mask[1:, :] & mask[:-1, :]
    gh = float(np.abs(np.diff(L, axis=1))[mh].mean()); gv = float(np.abs(np.diff(L, axis=0))[mv].mean())
    return {'covered_m2': round(float(mask.sum()) * PX * PX, 2), 'G_h': round(gh, 3), 'G_v': round(gv, 3), 'G_h_over_G_v': round(gh / gv, 3)}


def main():
    kb, ka, out_jpg, out_json = sys.argv[1:5]; rep = {'what': __doc__.split('\n    python3')[0].strip(), 'px_m': PX, 'panels': {}}; panels = []
    for tag, kit in (('before', kb), ('after', ka)):
        glb = os.path.join(kit, 'P01-W.glb'); P, UV, F = TS.load(glb); IMG = base_colour(glb)
        for name, v in VIEWS.items():
            col, mask = elevation(P, UV, F, IMG, v); rep['panels'][f'{name}_{tag}'] = {'looking': v['look'], **streaks(col, mask)}
            rows = np.nonzero(mask.any(1))[0]; rep['panels'][f'{name}_{tag}']['z_top_m'] = round(Z1 - rows.min() * PX, 2)
            panels.append((f'{name.replace("_", " ")}, {tag}', col)); print(name, tag, rep['panels'][f'{name}_{tag}'], flush=True)
    order = [0, 1]   # wall before, wall after
    gap = 16; Ht = panels[0][1].shape[0] + 28; Wt = sum(panels[i][1].shape[1] for i in order) + gap * (len(order) - 1)
    sheet = Image.new('RGB', (Wt, Ht), (255, 255, 255)); dr = ImageDraw.Draw(sheet); x = 0
    for i in order:
        lab, col = panels[i]; sheet.paste(Image.fromarray(col), (x, 28)); dr.text((x + 4, 6), lab, fill=(0, 0, 0))
        zr = 28 + int(round((Z1 - 0.0) / PX)); dr.line([(x, zr), (x + col.shape[1], zr)], fill=(0, 120, 255), width=2)   # z = 0
        x += col.shape[1] + gap
    sheet.save(out_jpg, quality=90)
    json.dump(rep, open(out_json, 'w'), indent=1)


if __name__ == '__main__':
    main()
