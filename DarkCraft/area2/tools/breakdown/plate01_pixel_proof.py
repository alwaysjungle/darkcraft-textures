"""Plate 01 Shard Fall, step 5: prove one pixel end to end.

A pixel on a gold seam between two mended plates is followed through every record: native coordinates, region and stone
ownership, RGB8 and hex from two decoders (OpenCV, Pillow) and a third, hand-written PNG decoder (zlib + scanline
unfilter) that records the row's filter type, the channel predictions and the stored filtered bytes; the image-plane colour
mesh triangle, its interpolated colour and the signed residual that restores RGB8; and the local band width.

    python3 plate01_pixel_proof.py [x y] -> Foundation/Pixel_Proof/{Pixel_Proof.png, pixel_proof.json}
"""
import os, sys, json, zlib, struct, hashlib, cv2, numpy as np
from PIL import Image
HERE = os.path.dirname(os.path.abspath(__file__)); F = os.path.join(os.path.dirname(os.path.dirname(HERE)), 'breakdown', 'plate01', 'Foundation')
REF = os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png'); OUT = os.path.join(F, 'Pixel_Proof'); os.makedirs(OUT, exist_ok=True)

def png_scanline(path, x, y):
    """Decode the PNG by hand up to row y; return the record for pixel (x, y)."""
    data = open(path, 'rb').read(); assert data[:8] == b'\x89PNG\r\n\x1a\n'; pos = 8; idat = b''; ihdr = None
    while pos < len(data):
        n = struct.unpack('>I', data[pos:pos + 4])[0]; typ = data[pos + 4:pos + 8]; body = data[pos + 8:pos + 8 + n]; pos += 12 + n
        if typ == b'IHDR': ihdr = struct.unpack('>IIBBBBB', body)
        elif typ == b'IDAT': idat += body
        elif typ == b'IEND': break
    W, H, depth, ctype, _, _, interlace = ihdr; assert depth == 8 and interlace == 0
    bpp = {2: 3, 6: 4}[ctype]; stride = W * bpp; raw = zlib.decompress(idat); prev = bytearray(stride)
    names = {0: 'None', 1: 'Sub', 2: 'Up', 3: 'Average', 4: 'Paeth'}
    def paeth(a, b, c):
        p = a + b - c; pa, pb, pc = abs(p - a), abs(p - b), abs(p - c); return a if pa <= pb and pa <= pc else (b if pb <= pc else c)
    for r in range(y + 1):
        off = r * (stride + 1); ft = raw[off]; filt = raw[off + 1:off + 1 + stride]; cur = bytearray(stride); preds = {}
        for i in range(stride):
            a = cur[i - bpp] if i >= bpp else 0; b = prev[i]; c = prev[i - bpp] if i >= bpp else 0
            pr = 0 if ft == 0 else a if ft == 1 else b if ft == 2 else (a + b) // 2 if ft == 3 else paeth(a, b, c)
            cur[i] = (filt[i] + pr) & 255
            if r == y and x * bpp <= i < x * bpp + 3: preds[i - x * bpp] = {'left_a': a, 'above_b': b, 'upper_left_c': c, 'prediction': pr, 'stored_filtered_byte': filt[i], 'recovered': cur[i]}
        if r == y:
            return {'ihdr': {'width': W, 'height': H, 'bit_depth': depth, 'colour_type': ctype, 'bytes_per_pixel': bpp},
                    'idat_bytes': len(idat), 'inflated_bytes': len(raw), 'row': y, 'row_filter': {'byte': ft, 'name': names[ft]},
                    'row_offset_in_inflated_stream': off, 'pixel_byte_offset_in_row': x * bpp,
                    'channels': {ch: preds[k] for k, ch in enumerate('RGB')}, 'rgb': [cur[x * bpp + k] for k in range(3)]}
        prev = cur

def mesh_triangle(x, y):
    m = os.path.join(F, 'Full_Translation', 'Mesh'); lines = open(os.path.join(m, 'image_plane.ply')).read().split('\n')
    nv = int(next(l for l in lines if l.startswith('element vertex')).split()[-1]); h = lines.index('end_header') + 1
    V = np.array([l.split() for l in lines[h:h + nv]], float); P = np.c_[V[:, 0], -V[:, 1]]; Cc = V[:, 3:6]
    T = np.array([l.split()[1:] for l in lines[h + nv:] if l.strip()], int)
    a, b, c = P[T[:, 0]], P[T[:, 1]], P[T[:, 2]]; q = np.array([x, y], float)
    d = (b[:, 1] - c[:, 1]) * (a[:, 0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (a[:, 1] - c[:, 1])
    l1 = ((b[:, 1] - c[:, 1]) * (q[0] - c[:, 0]) + (c[:, 0] - b[:, 0]) * (q[1] - c[:, 1])) / d
    l2 = ((c[:, 1] - a[:, 1]) * (q[0] - c[:, 0]) + (a[:, 0] - c[:, 0]) * (q[1] - c[:, 1])) / d; l3 = 1 - l1 - l2
    k = int(np.nonzero((l1 >= -1e-9) & (l2 >= -1e-9) & (l3 >= -1e-9))[0][0]); bc = np.array([l1[k], l2[k], l3[k]])
    interp = bc @ Cc[T[k]]; resid = np.load(os.path.join(m, 'mesh_residual.npz'))['residual'][y, x].astype(int)
    base = np.clip(np.rint(interp), 0, 255).astype(int)
    return {'triangle_id': k, 'vertices': [{'id': int(v), 'xy': P[v].tolist(), 'rgb': Cc[v].astype(int).tolist()} for v in T[k]],
            'barycentric': bc.round(6).tolist(), 'interpolated_rgb': interp.round(3).tolist(), 'rounded_base': base.tolist(),
            'signed_residual': resid.tolist(), 'base_plus_residual': (base + resid).tolist()}

def pick():
    st = json.load(open(os.path.join(F, 'Stones', 'stones.json'))); K = {s['id']: s['kind'] for s in st['stones']}
    gold = [j for j in st['seams'] if j['kind'] == 'gold seam' and j['art_median_px'] >= 8 and all(K[b] == 'floor plate' for b in j['between'])]
    j = max(gold, key=lambda j: (j['art_median_px'], len(j['path']))); p = np.array(j['path'])[len(j['path']) // 2]
    I = cv2.imread(REF); lab = cv2.cvtColor(I, cv2.COLOR_BGR2Lab).astype(np.float32); C = np.hypot(lab[..., 1] - 128, lab[..., 2] - 128)
    x0, y0 = int(p[0]), int(p[1]); win = C[y0 - 6:y0 + 7, x0 - 6:x0 + 7]; dy, dx = np.unravel_index(np.argmax(win), win.shape)
    return x0 - 6 + dx, y0 - 6 + dy, j

def main():
    if len(sys.argv) >= 3: x, y = int(sys.argv[1]), int(sys.argv[2]); seam = None
    else: x, y, seam = pick(); x, y = int(x), int(y)
    cv_rgb = cv2.imread(REF, cv2.IMREAD_UNCHANGED)[y, x, :3][::-1].tolist(); pil_rgb = list(Image.open(REF).convert('RGB').getpixel((x, y)))
    sc = png_scanline(REF, x, y)
    lab = np.load(os.path.join(F, 'Regions', 'regions.npz'))['label']; rid = int(lab[y, x]); rg = {r['id']: r for r in json.load(open(os.path.join(F, 'Regions', 'regions.json')))['regions']}
    region = rg[f'R{rid:04d}']; sid = int(cv2.imread(os.path.join(F, 'Stones', 'stone_ids.png'), cv2.IMREAD_UNCHANGED)[y, x])
    mesh = mesh_triangle(x, y)
    # local band width: run of seam-coloured pixels through (x, y) across the seam direction
    I = cv2.imread(REF); L = cv2.cvtColor(I, cv2.COLOR_BGR2Lab).astype(np.float32); Cm = np.hypot(L[..., 1] - 128, L[..., 2] - 128)
    if seam:
        P = np.array(seam['path']); k = int(np.argmin(np.hypot(*(P - [x, y]).T))); t = P[min(k + 1, len(P) - 1)] - P[max(k - 1, 0)]; n = np.array([-t[1], t[0]]) / np.hypot(*t)
    else: n = np.array([0.0, 1.0])
    band = 0
    for sgn in (1, -1):
        for s_ in range(1, 40):
            q = np.rint([x + sgn * s_ * n[0], y + sgn * s_ * n[1]]).astype(int)
            if Cm[q[1], q[0]] < 18: break
            band += 1
    band += 1
    rec = {'pixel': [x, y], 'why': 'gold seam between two mended plates' + (f" ({seam['id']}, {seam['between'][0]} / {seam['between'][1]})" if seam else ''),
           'region': {'id': region['id'], 'class': region['class'], 'name': region['name']}, 'stone': f'S{sid:04d}' if sid else None,
           'rgb8': cv_rgb, 'hex': '#%02X%02X%02X' % tuple(cv_rgb), 'decoders_agree': cv_rgb == pil_rgb == sc['rgb'],
           'decoders': {'opencv': cv_rgb, 'pillow': pil_rgb, 'hand_png_unfilter': sc['rgb']},
           'raster_byte_offset': (y * 2752 + x) * 3, 'png': sc, 'mesh': mesh, 'mesh_restores_rgb8': mesh['base_plus_residual'] == cv_rgb,
           'band_width_px': {'chromatic_run_across_seam': band, 'seam_art_median_px': seam['art_median_px'] if seam else None},
           'source_sha256': hashlib.sha256(open(REF, 'rb').read()).hexdigest(), 'format': 'PNG, 8-bit RGB, non-interlaced (the native reference; no JPEG stage)'}
    json.dump(rec, open(os.path.join(OUT, 'pixel_proof.json'), 'w'), indent=1, default=lambda o: o.item() if hasattr(o, 'item') else str(o))
    board(I, x, y, rec)
    print(json.dumps({k: rec[k] for k in ('pixel', 'hex', 'decoders_agree', 'mesh_restores_rgb8')}), rec['png']['row_filter'], rec['region']['name'], rec['band_width_px'])

def board(I, x, y, rec):
    H, W = I.shape[:2]; full = cv2.resize(I, (1100, int(1100 * H / W))); s = 1100 / W
    cv2.circle(full, (int(x * s), int(y * s)), 14, (0, 0, 255), 2); cv2.rectangle(full, (int((x - 100) * s), int((y - 60) * s)), (int((x + 100) * s), int((y + 60) * s)), (0, 220, 255), 1)
    crop = cv2.resize(I[y - 60:y + 60, x - 100:x + 100], (500, 300), interpolation=cv2.INTER_CUBIC); cv2.rectangle(crop, (int(97.5 * 2.5), int(57.5 * 2.5)), (int(102.5 * 2.5), int(62.5 * 2.5)), (0, 0, 255), 2)
    z = I[y - 7:y + 8, x - 7:x + 8]; zoom = cv2.resize(z, (15 * 20, 15 * 20), interpolation=cv2.INTER_NEAREST)
    for k in range(16): cv2.line(zoom, (k * 20, 0), (k * 20, 300), (30, 30, 30), 1); cv2.line(zoom, (0, k * 20), (300, k * 20), (30, 30, 30), 1)
    cv2.rectangle(zoom, (140, 140), (160, 160), (0, 0, 255), 2)
    panel = np.full((full.shape[0] + 340, 1100, 3), 18, np.uint8); panel[:full.shape[0]] = full; y0 = full.shape[0] + 20
    panel[y0:y0 + 300, 10:510] = crop; panel[y0:y0 + 300, 530:830] = zoom
    m = rec['mesh']; p = rec['png']; ch = p['channels']
    lines = [f"pixel ({x}, {y})  RGB8 {tuple(rec['rgb8'])}  {rec['hex']}", f"region {rec['region']['id']} {rec['region']['name'][:34]}",
             f"PNG row {p['row']} filter {p['row_filter']['byte']} ({p['row_filter']['name']})"] + \
            [f"{c}: stored {ch[c]['stored_filtered_byte']:3d} + pred {ch[c]['prediction']:3d} = {ch[c]['recovered']:3d}" for c in 'RGB'] + \
            [f"decoders agree: {rec['decoders_agree']}", f"mesh tri {m['triangle_id']}  interp {tuple(round(v, 1) for v in m['interpolated_rgb'])}",
             f"residual {tuple(m['signed_residual'])} -> {tuple(m['base_plus_residual'])}", f"band width {rec['band_width_px']['chromatic_run_across_seam']} px"]
    for k, t in enumerate(lines): cv2.putText(panel, t, (845, y0 + 18 + k * 24), cv2.FONT_HERSHEY_SIMPLEX, 0.42, (230, 225, 215), 1, cv2.LINE_AA)
    cv2.putText(panel, 'Plate 01 - one pixel end to end (step 5)', (12, 28), cv2.FONT_HERSHEY_SIMPLEX, 0.8, (255, 255, 255), 2, cv2.LINE_AA)
    cv2.imwrite(os.path.join(OUT, 'Pixel_Proof.png'), panel)

if __name__ == '__main__':
    main()
