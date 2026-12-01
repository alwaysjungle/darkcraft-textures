#!/usr/bin/env python3
"""Dark Craft map-breakdown helpers (methods 3-7, 9 and 13 of the skill).

Image coordinates: native pixels, origin top-left, x right, y down, pixel centres at integers.
Plan coordinates: x east, y north, z elevation, in plan units (the doll is 1.2 tall).

  pixel     IMG X Y [--labels labels.npz]           exact RGB, hex, decoded-raster byte offset, layer IDs   (method 3)
  layers    FEATURES.json W H OUT.npz [--svg OUT.svg] four ownership rasters from feature records        (method 4)
  optics    IMG OUTDIR                                luminance, contrast, slopes, texture direction        (method 5)
  profile   IMG "x,y;x,y;..." [--half 14 --step .25]  across-seam brightness profiles + dark-band widths    (method 5/2)
  patches   IMG OUT.npz [--q 16]                      connected tonal patches: ids, bounds, area, mean RGB  (method 6)
  pyramid   IMG OUT.npz [--levels 12] | --restore NPZ PNG   reversible integer Haar pyramid, exact restore  (method 6)
  mesh      IMG OUTDIR [--step 24]                    image-plane triangle mesh (PLY) + signed residual     (method 7)
  camfit    POINTS.json W H OUT.json                  pinhole camera from plan<->image landmarks, residuals (method 13)
  wire      WIRE.json CAMERA.json IMG OUT.png         project plan linework over the artwork                (method 9)

Every command prints a short JSON summary; outputs are machine-readable so later methods can bind to them.
"""
import argparse, hashlib, json, math, os, sys
import numpy as np
from PIL import Image, ImageDraw


def load(path):
    im = Image.open(path).convert('RGB')
    return np.asarray(im, dtype=np.uint8)


def lum(a):
    a = a.astype(np.float32)
    return 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]


def out(d):
    print(json.dumps(d, indent=1, default=lambda o: o.tolist() if hasattr(o, 'tolist') else str(o)))


# ---------------------------------------------------------------- method 3
def cmd_pixel(a):
    img = load(a.img); h, w, c = img.shape; x, y = a.x, a.y
    rgb = [int(v) for v in img[y, x]]
    rec = {'source': os.path.basename(a.img), 'size': [w, h], 'position': [x, y], 'rgb': rgb,
           'hex': '#%02X%02X%02X' % tuple(rgb), 'raster_byte_offset': (y * w + x) * c,
           'note': 'offset into the decoded RGB raster (zero-based); the compressed file offset is a different coordinate',
           'file_sha256': hashlib.sha256(open(a.img, 'rb').read()).hexdigest(),
           'raster_sha256': hashlib.sha256(img.tobytes()).hexdigest()}
    if a.labels:
        L = np.load(a.labels); names = json.loads(str(L['index'])) if 'index' in L.files else {}
        rec['layers'] = {k: names.get(str(int(L[k][y, x])), int(L[k][y, x])) if int(L[k][y, x]) else None for k in L.files if k != 'index'}
    out(rec)


# ---------------------------------------------------------------- method 4
LAYERS = ('context', 'part', 'path', 'optical')


def cmd_layers(a):
    """FEATURES.json: [{"id": "K0021", "layer": "part", "name": "charred timber", "poly": [[x,y],...]} or "path": [[x,y],...] + "width"]."""
    feats = json.load(open(a.features)); W, H = a.w, a.h
    ims = {k: Image.new('I', (W, H), 0) for k in LAYERS}; ids = {}
    for n, f in enumerate(feats, 1):
        layer = f.get('layer', 'part'); d = ImageDraw.Draw(ims[layer]); ids[n] = f['id']
        if 'poly' in f: d.polygon([tuple(p) for p in f['poly']], fill=n)
        else: d.line([tuple(p) for p in f['path']], fill=n, width=int(f.get('width', 3)))
    arrs = {k: np.asarray(v, dtype=np.int32) for k, v in ims.items()}
    np.savez_compressed(a.out, **arrs, index=np.array(json.dumps(ids)))
    if a.svg:
        col = {'context': '#5a6', 'part': '#d84', 'path': '#4bd', 'optical': '#ec5'}
        s = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">']
        for f in feats:
            pts = ' '.join(f'{p[0]},{p[1]}' for p in f.get('poly', f.get('path', [])))
            tag = 'polygon' if 'poly' in f else 'polyline'
            s.append(f'<{tag} id="{f["id"]}" data-layer="{f.get("layer","part")}" points="{pts}" fill="{"none" if tag=="polyline" else col[f.get("layer","part")]}" '
                     f'fill-opacity=".35" stroke="{col[f.get("layer","part")]}" stroke-width="2"/>')
        open(a.svg, 'w').write('\n'.join(s + ['</svg>']))
    out({'features': len(feats), 'per_layer': {k: int(sum(1 for f in feats if f.get('layer', 'part') == k)) for k in LAYERS},
         'note': 'an ID raster stores one owner per pixel; the feature records keep overlaps'})


# ---------------------------------------------------------------- method 5
def cmd_optics(a):
    from scipy import ndimage as nd
    img = load(a.img); L = lum(img); os.makedirs(a.outdir, exist_ok=True)
    gx = nd.sobel(L, 1); gy = nd.sobel(L, 0)
    mu = nd.uniform_filter(L, 9); con = np.sqrt(np.maximum(nd.uniform_filter(L * L, 9) - mu * mu, 0))
    jxx, jyy, jxy = (nd.gaussian_filter(v, 2) for v in (gx * gx, gy * gy, gx * gy))
    theta = 0.5 * np.arctan2(2 * jxy, jxx - jyy); coher = np.sqrt((jxx - jyy) ** 2 + 4 * jxy ** 2) / (jxx + jyy + 1e-6)
    warm = np.clip(img[..., 0].astype(np.float32) - img[..., 2], 0, 255) * (L / 255.0)
    np.savez_compressed(os.path.join(a.outdir, 'appearance.npz'), luminance=L, contrast=con, slope_x=gx, slope_y=gy,
                        texture_dir=theta, texture_coherence=coher, warm=warm)
    n = np.dstack([-gx / 255, -gy / 255, np.ones_like(L)]); n /= np.linalg.norm(n, axis=2, keepdims=True)
    Image.fromarray(((n * .5 + .5) * 255).astype(np.uint8)).save(os.path.join(a.outdir, 'normal_proxy.png'))
    rel = nd.gaussian_filter(L, 1) - nd.gaussian_filter(L, 8)
    Image.fromarray(np.clip(128 + rel * 2, 0, 255).astype(np.uint8)).save(os.path.join(a.outdir, 'relief.png'))
    Image.fromarray(np.clip(warm * 2, 0, 255).astype(np.uint8)).save(os.path.join(a.outdir, 'warm_signal.png'))
    fields = {'luminance': 'Rec.709 luma, 0-255', 'contrast': 'local std of luma, 9 px window', 'slope_x/slope_y': 'Sobel gradient of luma per px',
              'texture_dir': 'structure-tensor orientation, radians', 'texture_coherence': '0 isotropic .. 1 strongly directional',
              'warm': '(R-B) weighted by luma: a hot-accent proxy', 'limits': 'image measurements and visualisation proxies only; '
              'physical normals, positions and emissive power need other inputs'}
    json.dump(fields, open(os.path.join(a.outdir, 'fields.json'), 'w'), indent=1)
    out({'outdir': a.outdir, 'fields': list(fields)})


def cmd_profile(a):
    from scipy import ndimage as nd
    L = lum(load(a.img)); L = 255 - L if a.bright else L; pts = [tuple(map(float, p.split(','))) for p in a.path.split(';')]
    rows = []
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        seg = math.hypot(x1 - x0, y1 - y0); tx, ty = (x1 - x0) / seg, (y1 - y0) / seg; nx, ny = -ty, tx
        for s in np.arange(0, seg, a.every):
            cx, cy = x0 + tx * s, y0 + ty * s; off = np.arange(-a.half, a.half + 1e-9, a.step)
            v = nd.map_coordinates(L, [cy + ny * off, cx + nx * off], order=1, mode='nearest')
            base = np.median(v); lo = v.min(); thr = (base + lo) / 2
            dark = v < thr; width = None
            if dark.any() and base - lo > a.min_drop:
                i = int(np.argmin(v)); l = i; r = i
                while l > 0 and dark[l - 1]: l -= 1
                while r < len(v) - 1 and dark[r + 1]: r += 1
                width = (r - l + 1) * a.step
            rows.append({'at': [round(cx, 2), round(cy, 2)], 'base': round(float(base), 1), 'min': round(float(lo), 1),
                         'peak': round(float(v.max()), 1), 'dark_band_px': width})
    ws = [r['dark_band_px'] for r in rows if r['dark_band_px']]
    res = {'samples': len(rows), 'measured': len(ws), 'median_dark_band_px': float(np.median(ws)) if ws else None,
           'step_px': a.step, 'band': 'bright' if a.bright else 'dark', 'limits': 'apparent width in image pixels; depends on light and perspective, not physical depth', 'rows': rows}
    if a.out: json.dump(res, open(a.out, 'w'), indent=1)
    res.pop('rows'); out(res)


# ---------------------------------------------------------------- method 6
def cmd_patches(a):
    from scipy import ndimage as nd
    img = load(a.img); q = (img // a.q).astype(np.int32)
    key = (q[..., 0] * 4096 + q[..., 1] * 64 + q[..., 2])
    ids = np.zeros(key.shape, np.int32); nxt = 0
    for k in np.unique(key):
        lab, n = nd.label(key == k)
        m = lab > 0; ids[m] = lab[m] + nxt; nxt += n
    idx = np.arange(1, nxt + 1); area = nd.sum(np.ones_like(ids), ids, idx)
    mean = np.stack([nd.mean(img[..., c].astype(np.float32), ids, idx) for c in range(3)], 1)
    sl = nd.find_objects(ids)
    bounds = np.array([[s[1].start, s[0].start, s[1].stop - 1, s[0].stop - 1] for s in sl], np.int32)
    np.savez_compressed(a.out, ids=ids, area=area.astype(np.int32), mean_rgb=mean.astype(np.float32), bounds=bounds)
    out({'patches': int(nxt), 'quantum': a.q, 'largest_area': int(area.max()), 'median_area': float(np.median(area)),
         'note': 'tonal patches group related colours; one stone or timber can hold many patches'})


def _haar_fwd(x):
    a, b = x[0::2], x[1::2]; d = a - b; s = b + (d >> 1); return s, d


def _haar_inv(s, d):
    b = s - (d >> 1); a = d + b; x = np.empty((a.shape[0] * 2,) + a.shape[1:], a.dtype); x[0::2] = a; x[1::2] = b; return x


def cmd_pyramid(a):
    if a.restore:
        z = np.load(a.restore); n = int(z['levels']); ll = z['ll']
        for k in range(n - 1, -1, -1):
            lh, hl, hh = z[f'h{k}'], z[f'v{k}'], z[f'd{k}']
            lo = _haar_inv(ll.swapaxes(0, 1), hl.swapaxes(0, 1)).swapaxes(0, 1)
            hi = _haar_inv(lh.swapaxes(0, 1), hh.swapaxes(0, 1)).swapaxes(0, 1)
            h, w = z[f's{k}']; ll = _haar_inv(lo, hi)[:h, :w]
        img = ll.astype(np.uint8); Image.fromarray(img).save(a.out)
        out({'restored': a.out, 'exact': hashlib.sha256(img.tobytes()).hexdigest() == str(z['raster_sha256'])}); return
    img = load(a.img); ll = img.astype(np.int32); store = {}
    for k in range(a.levels):
        h, w = ll.shape[:2]; store[f's{k}'] = np.array([h, w])
        ll = np.pad(ll, ((0, h % 2), (0, w % 2), (0, 0)), mode='edge')
        lo, hi = _haar_fwd(ll)
        ll, hl = (v.swapaxes(0, 1) for v in _haar_fwd(lo.swapaxes(0, 1)))
        lh, hh = (v.swapaxes(0, 1) for v in _haar_fwd(hi.swapaxes(0, 1)))
        store[f'h{k}'], store[f'v{k}'], store[f'd{k}'] = lh, hl, hh
    np.savez_compressed(a.out, ll=ll, levels=a.levels, raster_sha256=hashlib.sha256(img.tobytes()).hexdigest(), **store)
    out({'levels': a.levels, 'coarsest': list(ll.shape), 'bands_per_level': ['horizontal', 'vertical', 'diagonal'],
         'note': 'integer lifting Haar; decode in reverse order (--restore) for an exact raster'})


# ---------------------------------------------------------------- method 7
def cmd_mesh(a):
    from scipy.spatial import Delaunay
    from scipy import ndimage as nd
    img = load(a.img); H, W, _ = img.shape; L = lum(img); os.makedirs(a.outdir, exist_ok=True)
    gs = np.hypot(nd.sobel(L, 0), nd.sobel(L, 1)); g = a.step
    ys, xs = np.mgrid[0:H:g, 0:W:g]; pts = list(zip(xs.ravel(), ys.ravel()))
    pts += [(W - 1, y) for y in range(0, H, g)] + [(x, H - 1) for x in range(0, W, g)] + [(W - 1, H - 1)]
    thr = np.percentile(gs, 99.2); ey, ex = np.nonzero(gs > thr); keep = np.random.default_rng(0).permutation(len(ex))[: (W * H) // (g * g)]
    pts += list(zip(ex[keep], ey[keep])); pts = np.unique(np.array(pts, np.float64), axis=0)
    tri = Delaunay(pts); col = img[pts[:, 1].astype(int), pts[:, 0].astype(int)].astype(np.float32)
    yy, xx = np.mgrid[0:H, 0:W]; q = np.c_[xx.ravel(), yy.ravel()].astype(np.float64)
    s = tri.find_simplex(q); T = tri.transform[s]; bc = np.einsum('nij,nj->ni', T[:, :2], q - T[:, 2]); bc = np.c_[bc, 1 - bc.sum(1)]
    interp = np.einsum('ni,nic->nc', bc, col[tri.simplices[s]]).reshape(H, W, 3)
    base = np.clip(np.rint(interp), 0, 255).astype(np.int16); resid = img.astype(np.int16) - base
    np.savez_compressed(os.path.join(a.outdir, 'mesh_residual.npz'), residual=resid)
    with open(os.path.join(a.outdir, 'image_plane.ply'), 'w') as f:
        f.write(f'ply\nformat ascii 1.0\nelement vertex {len(pts)}\nproperty float x\nproperty float y\nproperty float z\n'
                f'property uchar red\nproperty uchar green\nproperty uchar blue\nelement face {len(tri.simplices)}\nproperty list uchar int vertex_indices\nend_header\n')
        for (x, y), c in zip(pts, col.astype(int)): f.write(f'{x} {-y} 0 {c[0]} {c[1]} {c[2]}\n')
        for t in tri.simplices: f.write(f'3 {t[0]} {t[1]} {t[2]}\n')
    exact = bool(np.array_equal((base + resid).astype(np.uint8), img))
    json.dump({'vertices': len(pts), 'triangles': int(len(tri.simplices)), 'exact_replay': exact}, open(os.path.join(a.outdir, 'Replay.json'), 'w'), indent=1)
    out({'vertices': len(pts), 'triangles': int(len(tri.simplices)), 'exact_replay': exact,
         'note': 'a 2D image-plane mesh: edit vertex colours, keep the residual for fine detail; not metric 3D geometry'})


# ---------------------------------------------------------------- methods 9 and 13
def _K(f, W, H): return np.array([[f, 0, W / 2], [0, f, H / 2], [0, 0, 1]], np.float64)


def cmd_camfit(a):
    """POINTS.json: [{"name": "crown", "plan": [x_east, y_north, z_up], "image": [u, v]}, ...] (at least 4, better 6+)."""
    import cv2
    P = json.load(open(a.points)); W, H = a.w, a.h
    obj = np.array([p['plan'] for p in P], np.float64); img = np.array([p['image'] for p in P], np.float64)
    best = None
    for fov in np.arange(20, 110, 0.5):
        f = (H / 2) / math.tan(math.radians(fov) / 2); K = _K(f, W, H)
        ok, rv, tv = cv2.solvePnP(obj, img, K, None, flags=cv2.SOLVEPNP_SQPNP if len(P) >= 3 else cv2.SOLVEPNP_ITERATIVE)
        if not ok: continue
        ok, rv, tv = cv2.solvePnP(obj, img, K, None, rv, tv, True, cv2.SOLVEPNP_ITERATIVE)
        proj, _ = cv2.projectPoints(obj, rv, tv, K, None); err = np.linalg.norm(proj.reshape(-1, 2) - img, axis=1)
        rms = float(np.sqrt((err ** 2).mean()))
        if best is None or rms < best[0]: best = (rms, fov, f, rv, tv, err)
    rms, fov, f, rv, tv, err = best; R, _ = cv2.Rodrigues(rv); C = (-R.T @ tv).ravel()
    res = {'image_size': [W, H], 'fov_y_deg': float(fov), 'focal_px': float(f), 'rvec': rv.ravel(), 'tvec': tv.ravel(),
           'camera_plan_position': C, 'rms_px': rms, 'residuals': [{'name': p['name'], 'px': round(float(e), 2)} for p, e in zip(P, err)],
           'note': 'pinhole fit in plan units; large residuals usually mean the art and the plan disagree, not a bad fit'}
    json.dump(res, open(a.out, 'w'), indent=1, default=lambda o: o.tolist()); out(res)


def cmd_wire(a):
    """WIRE.json: {"segments": [{"a": [x,y,z], "b": [x,y,z], "kind": "floor|datum|liquid|route|guide"}]}; CAMERA.json from camfit."""
    import cv2
    W = json.load(open(a.wire)); C = json.load(open(a.camera)); im = Image.open(a.img).convert('RGB'); d = ImageDraw.Draw(im)
    K = _K(C['focal_px'], *C['image_size']); rv = np.array(C['rvec']); tv = np.array(C['tvec'])
    col = {'floor': (90, 220, 255), 'datum': (80, 140, 255), 'liquid': (60, 120, 255), 'route': (255, 170, 60), 'guide': (200, 200, 200)}
    n = 0
    for s in W['segments']:
        p, _ = cv2.projectPoints(np.array([s['a'], s['b']], np.float64), rv, tv, K, None); p = p.reshape(-1, 2)
        R, _ = cv2.Rodrigues(rv); z = (R @ np.array([s['a'], s['b']]).T + tv.reshape(3, 1))[2]
        if (z <= 0).any(): continue
        d.line([tuple(p[0]), tuple(p[1])], fill=col.get(s.get('kind', 'floor'), (255, 255, 255)), width=3 if s.get('kind') == 'route' else 2); n += 1
    im.save(a.out); out({'drawn': n, 'of': len(W['segments']), 'out': a.out})


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter); sp = p.add_subparsers(dest='cmd', required=True)
    s = sp.add_parser('pixel'); s.add_argument('img'); s.add_argument('x', type=int); s.add_argument('y', type=int); s.add_argument('--labels')
    s = sp.add_parser('layers'); s.add_argument('features'); s.add_argument('w', type=int); s.add_argument('h', type=int); s.add_argument('out'); s.add_argument('--svg')
    s = sp.add_parser('optics'); s.add_argument('img'); s.add_argument('outdir')
    s = sp.add_parser('profile'); s.add_argument('img'); s.add_argument('path'); s.add_argument('--half', type=float, default=14); s.add_argument('--step', type=float, default=.25)
    s.add_argument('--every', type=float, default=6); s.add_argument('--bright', action='store_true', help='measure a bright seam (gold) instead of a dark joint'); s.add_argument('--min-drop', dest='min_drop', type=float, default=12); s.add_argument('--out')
    s = sp.add_parser('patches'); s.add_argument('img'); s.add_argument('out'); s.add_argument('--q', type=int, default=16)
    s = sp.add_parser('pyramid'); s.add_argument('img', nargs='?'); s.add_argument('out'); s.add_argument('--levels', type=int, default=12); s.add_argument('--restore')
    s = sp.add_parser('mesh'); s.add_argument('img'); s.add_argument('outdir'); s.add_argument('--step', type=int, default=24)
    s = sp.add_parser('camfit'); s.add_argument('points'); s.add_argument('w', type=int); s.add_argument('h', type=int); s.add_argument('out')
    s = sp.add_parser('wire'); s.add_argument('wire'); s.add_argument('camera'); s.add_argument('img'); s.add_argument('out')
    a = p.parse_args(); globals()['cmd_' + a.cmd](a)


if __name__ == '__main__':
    main()
