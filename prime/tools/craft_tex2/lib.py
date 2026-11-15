"""C2 craft texture baker, core (tools/craft_tex2/lib.py): deterministic numpy, every field periodic (the tile wraps).
Units: lengths in REAL millimetres. Craft scale: 1 real mm = 1 game cm (CRAFT_SCALE 10), so tile_m = phys_mm / 100.
Height, normal and AO come from the micro-geometry the generators rasterise (fibres, threads, plies, flutes, strips,
prints in clay), never from the albedo, except the print-only sets (printed box board), which are tuned by hand.
Normal maps: OpenGL / glTF / Bevy convention (+X right, +Y up the image), true physical slopes (no gain)."""
import math
import zlib
import numpy as np
from PIL import Image, ImageDraw

F = np.float32
CRAFT_SCALE = 10.0


def rng(name, salt=0):
    return np.random.default_rng(zlib.crc32(f"{name}/{salt}".encode()))


def s2l(c):
    c = np.asarray(c, F)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4).astype(F)


def l2s(c):
    c = np.clip(np.asarray(c, F), 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * np.power(c, 1 / 2.4) - 0.055).astype(F)


def lum(a):
    return (a[..., 0] * 0.2126 + a[..., 1] * 0.7152 + a[..., 2] * 0.0722).astype(F)


def _fr(shape):
    H, W = shape
    return np.fft.rfftfreq(W)[None, :], np.fft.fftfreq(H)[:, None]


def fftf(a, filt):
    shape = a.shape[:2]
    if a.ndim == 2:
        return np.fft.irfft2(np.fft.rfft2(a) * filt, s=shape).astype(F)
    return np.stack([np.fft.irfft2(np.fft.rfft2(a[..., c]) * filt, s=shape) for c in range(a.shape[2])], -1).astype(F)


def blur(a, sx, sy=None):
    """periodic gaussian blur, sigma in px (sx along columns, sy along rows)"""
    sy = sx if sy is None else sy
    if sx <= 0 and sy <= 0:
        return np.asarray(a, F)
    fx, fy = _fr(a.shape[:2])
    return fftf(a, np.exp(-2 * np.pi ** 2 * ((sx * fx) ** 2 + (sy * fy) ** 2)))


def noise(shape, r, lmin, lmax, beta=1.0, stretch=1.0, angle=0.0):
    """periodic band-limited noise, unit std: wavelengths lmin..lmax px, amplitude ~ f^-beta;
    stretch > 1 elongates the features along `angle` (radians from +x, rows down)"""
    fx, fy = _fr(shape)
    c, s = math.cos(angle), math.sin(angle)
    u = (fx * c + fy * s) * stretch
    v = -fx * s + fy * c
    f = np.sqrt(u * u + v * v)
    amp = np.where((f >= 1.0 / lmax) & (f <= 1.0 / lmin), np.maximum(f, 1e-9) ** (-beta), 0.0)
    out = np.fft.irfft2(np.fft.rfft2(r.standard_normal(shape)) * amp, s=shape)
    out -= out.mean()
    sd = out.std()
    return (out / (sd if sd > 1e-12 else 1.0)).astype(F)


def noise1(rows, n, r, lmin, lmax, beta=1.0):
    """`rows` independent periodic 1D noises of n samples (unit std each)"""
    f = np.fft.rfftfreq(n)[None, :]
    amp = np.where((f >= 1.0 / lmax) & (f <= 1.0 / lmin), np.maximum(f, 1e-9) ** (-beta), 0.0)
    out = np.fft.irfft(np.fft.rfft(r.standard_normal((rows, n)), axis=1) * amp, n=n, axis=1)
    out -= out.mean(1, keepdims=True)
    out /= np.maximum(out.std(1, keepdims=True), 1e-12)
    return out.astype(F)


def smoothstep(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return (t * t * (3 - 2 * t)).astype(F)


def wrapd(d, period):
    """wrap a coordinate difference into [-period/2, period/2)"""
    return (d + 0.5 * period) % period - 0.5 * period


def grid(shape):
    H, W = shape
    return np.meshgrid(np.arange(W, dtype=F), np.arange(H, dtype=F))


def sample_px(img, x, y):
    """bilinear periodic sample of img (H,W[,C]) at px coords (pixel centres at integers)"""
    H, W = img.shape[:2]
    x0 = np.floor(x)
    y0 = np.floor(y)
    fx = (x - x0).astype(F)
    fy = (y - y0).astype(F)
    xi = x0.astype(np.int64) % W
    yi = y0.astype(np.int64) % H
    xj = (xi + 1) % W
    yj = (yi + 1) % H
    if img.ndim == 3:
        fx = fx[..., None]
        fy = fy[..., None]
    return (img[yi, xi] * (1 - fx) * (1 - fy) + img[yi, xj] * fx * (1 - fy)
            + img[yj, xi] * (1 - fx) * fy + img[yj, xj] * fx * fy).astype(F)


def shift(a, ox, oy):
    """periodic bilinear shift: out[y, x] = a[y + oy, x + ox]"""
    x0, y0 = math.floor(ox), math.floor(oy)
    fx, fy = ox - x0, oy - y0
    r00 = np.roll(a, (-y0, -x0), (0, 1))
    r01 = np.roll(r00, -1, 1)
    r10 = np.roll(r00, -1, 0)
    r11 = np.roll(r10, -1, 1)
    return (r00 * (1 - fx) * (1 - fy) + r01 * fx * (1 - fy) + r10 * (1 - fx) * fy + r11 * fx * fy).astype(F)


# ---------------------------------------------------------------- deposition (stacking model)
def deposit(shape, x, y, w):
    """bilinear additive splat (periodic) of points at px coords with weights -> float64 (H, W)"""
    H, W = shape
    x = np.asarray(x, np.float64).ravel()
    y = np.asarray(y, np.float64).ravel()
    w = np.asarray(w, np.float64).ravel()
    x0 = np.floor(x)
    y0 = np.floor(y)
    fx = x - x0
    fy = y - y0
    xi = x0.astype(np.int64) % W
    yi = y0.astype(np.int64) % H
    xj = (xi + 1) % W
    yj = (yi + 1) % H
    out = np.zeros(H * W)
    for yy, xx, ww in ((yi, xi, (1 - fx) * (1 - fy)), (yi, xj, fx * (1 - fy)),
                       (yj, xi, (1 - fx) * fy), (yj, xj, fx * fy)):
        out += np.bincount(yy * W + xx, weights=w * ww, minlength=H * W)
    return out.reshape(H, W)


def walk(r, n, m, step, x0, y0, th0, curl, crimp=0.0, crimp_lam=20.0):
    """n fibre centrelines of m points: random-walk curvature (rad per point) plus a sinusoidal crimp"""
    th = th0[:, None] + np.cumsum(r.normal(0, curl, (n, m)), 1)
    if crimp:
        k = np.arange(m)[None, :]
        th = th + crimp * np.sin(2 * np.pi * k / crimp_lam + r.uniform(0, 2 * np.pi, (n, 1)))
    st = step if np.ndim(step) == 0 else np.asarray(step)[:, None]
    x = x0[:, None] + np.cumsum(st * np.cos(th), 1)
    y = y0[:, None] + np.cumsum(st * np.sin(th), 1)
    return x, y, th


def positions(r, n, shape, field=None):
    """n start points, uniform or by rejection against a positive density field (formation)"""
    H, W = shape
    if field is None:
        return r.uniform(0, W, n), r.uniform(0, H, n)
    fmax = float(field.max())
    xs, ys = [], []
    got = 0
    while got < n:
        x = r.uniform(0, W, 2 * n)
        y = r.uniform(0, H, 2 * n)
        keep = r.uniform(0, fmax, 2 * n) < field[y.astype(np.int64) % H, x.astype(np.int64) % W]
        xs.append(x[keep])
        ys.append(y[keep])
        got += int(keep.sum())
    return np.concatenate(xs)[:n], np.concatenate(ys)[:n]


def fibre_mat(shape, r, n, len_px, width_px, colour_fn=None, step=0.7, curl=0.05, crimp=0.0, crimp_lam=20.0,
              angle=None, spread=math.pi, field=None, beta_top=5.0, len_sigma=0.35, chunk=12000):
    """Stack n fibres (stacking model: each fibre adds its own cross-section where it lies). Returns
    D: coverage in fibre layers (H,W); C: top-weighted fibre colour (H,W,3) or None; T: top-layer coverage."""
    H, W = shape
    D = np.zeros((H, W))
    T = np.zeros((H, W))
    C = np.zeros((H, W, 3)) if colour_fn is not None else None
    m = max(4, int(math.ceil(2.0 * len_px / step)))
    done = 0
    while done < n:
        k = min(chunk, n - done)
        lens = len_px * np.exp(r.normal(0, len_sigma, k))
        st = np.minimum(lens / m, 1.0)
        x0, y0 = positions(r, k, shape, field)
        th0 = r.uniform(0, 2 * np.pi, k) if angle is None else angle + r.uniform(-spread, spread, k)
        x, y, _ = walk(r, k, m, st, x0, y0, th0, curl, crimp, crimp_lam)
        wa = (st * width_px)[:, None] * np.ones((1, m))
        order = (done + np.arange(k)) / max(1, n - 1)
        ow = np.exp(beta_top * (order - 1.0))[:, None] * np.ones((1, m))
        D += deposit(shape, x, y, wa)
        T += deposit(shape, x, y, wa * ow)
        if C is not None:
            col = colour_fn(x0, y0, r)
            for c in range(3):
                C[..., c] += deposit(shape, x, y, wa * ow * col[:, c:c + 1])
        done += k
    if C is not None:
        C = C / np.maximum(T, 1e-9)[..., None]
    return D.astype(F), (None if C is None else C.astype(F)), T.astype(F)


def splat_max(Hb, Ib, x, y, z, rad_px, rad_mm, ids):
    """max-composite round tube samples into Hb (top height, mm) and Ib (winner id): sample i at px (x, y) with
    centre height z, radius rad_px (px) and half-thickness rad_mm (mm); pixel centres at integer px"""
    Hh, Ww = Hb.shape
    x = np.asarray(x, np.float64).ravel()
    y = np.asarray(y, np.float64).ravel()
    def _b(v, dt=np.float64):
        v = np.asarray(v, dt)
        return v.ravel() if v.size == x.size else np.broadcast_to(v.ravel() if v.size == 1 else v, x.shape).ravel()
    z = _b(z)
    rp = _b(rad_px)
    rm = _b(rad_mm)
    ids = _b(ids, np.asarray(ids).dtype)
    R = int(math.ceil(rp.max())) + 1
    xf = np.floor(x).astype(np.int64)
    yf = np.floor(y).astype(np.int64)
    fx = x - xf
    fy = y - yf
    flat = Hb.ravel()
    fid = Ib.ravel()
    offs = [(ox, oy) for oy in range(-R, R + 1) for ox in range(-R, R + 1)]
    for pas in (0, 1):
        for ox, oy in offs:
            d2 = (ox - fx) ** 2 + (oy - fy) ** 2
            ok = d2 < rp * rp
            if not ok.any():
                continue
            idx = ((yf[ok] + oy) % Hh) * Ww + (xf[ok] + ox) % Ww
            val = (z[ok] + rm[ok] * np.sqrt(np.maximum(0.0, 1.0 - d2[ok] / (rp[ok] * rp[ok])))).astype(F)
            if pas == 0:
                np.maximum.at(flat, idx, val)
            else:
                win = val >= flat[idx] - 1e-7
                fid[idx[win]] = ids[ok][win]
    return Hb, Ib


# ---------------------------------------------------------------- maps from geometry
def gradient(h, pxx, pxy=None):
    pxy = pxx if pxy is None else pxy
    gx = (np.roll(h, -1, 1) - np.roll(h, 1, 1)) / (2 * pxx)
    gy = (np.roll(h, -1, 0) - np.roll(h, 1, 0)) / (2 * pxy)
    return gx.astype(F), gy.astype(F)


def normal_map(h, pxx, pxy=None, pre=0.5):
    """unit normals (H,W,3), OpenGL +Y up; h in mm, pixel pitch in mm; true slopes"""
    gx, gy = gradient(blur(h, pre), pxx, pxy)
    n = np.stack([-gx, gy, np.ones_like(gx)], -1)
    return (n / np.linalg.norm(n, axis=-1, keepdims=True)).astype(F)


def ao_map(h, pxx, rmax_mm, ndir=12, pxy=None):
    """horizon AO against the local tangent plane, cosine weighted per slice (cos^2 of the horizon elevation)"""
    pxy = pxx if pxy is None else pxy
    gx, gy = gradient(blur(h, 1.0), pxx, pxy)
    rmax = max(2.0, rmax_mm / min(pxx, pxy))
    radii = sorted(set([1.0, 1.5, 2.0, 3.0] + list(np.geomspace(4.0, max(4.0, min(rmax, 96.0)), 8))))
    acc = np.zeros_like(h, dtype=F)
    for k in range(ndir):
        a = 2 * math.pi * (k + 0.5) / ndir
        cx, cy = math.cos(a), math.sin(a)
        best = np.zeros_like(h, dtype=F)
        for rr in radii:
            ox, oy = rr * cx, rr * cy
            dist = math.hypot(ox * pxx, oy * pxy)
            ex = shift(h, ox, oy) - h - (gx * ox * pxx + gy * oy * pxy)
            np.maximum(best, ex / dist, out=best)
        acc += 1.0 / (1.0 + best * best)
    return (acc / ndir).astype(F)


def to_u8(a):
    return (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)


# ---------------------------------------------------------------- sources (Higgsfield albedo, colour only)
def window1(n, band):
    i = np.arange(n, dtype=F)
    d = np.minimum(i + 0.5, n - i - 0.5) / (band * n)
    return smoothstep(0, 1, d)


def seamless(img, band=0.22):
    """offset crossfade against the half-rolled copy (whose edges are the original's continuous interior);
    variance preserving, so the blend band keeps its contrast"""
    H, W = img.shape[:2]
    ro = np.roll(img, (H // 2, W // 2), (0, 1))
    w = np.minimum(window1(H, band)[:, None], window1(W, band)[None, :])
    if img.ndim == 3:
        w = w[..., None]
    m = img.mean(axis=(0, 1), keepdims=True)
    k = np.sqrt(w * w + (1 - w) * (1 - w))
    return (m + ((img - m) * w + (ro - m) * (1 - w)) / k).astype(F)


def load_source(path, shape, delight=0.6, band=0.22, crop=0.0):
    """sRGB file -> linear, border cropped (crop fraction per side), resized to shape, de-lit (large-scale
    luminance flattened), seam-fixed"""
    im = Image.open(path).convert("RGB")
    if crop:
        w, h = im.size
        im = im.crop((int(w * crop), int(h * crop), int(w * (1 - crop)), int(h * (1 - crop))))
    im = im.resize((shape[1], shape[0]), Image.LANCZOS)
    a = np.asarray(im, F) / 255.0
    a = s2l(a)
    L = lum(a)
    low = blur(L, shape[1] / 7.0)
    g = np.clip((L.mean() / np.maximum(low, 1e-4)) ** delight, 0.7, 1.45)
    a = a * g[..., None]
    a = seamless(a, band)
    return np.clip(a, 0.0, 1.0).astype(F)


def fit_albedo(a, lo=0.012, hi=0.86):
    """keep a dielectric albedo in sane linear ranges (sRGB ~28..240) without hue rotation"""
    L = lum(a)[..., None]
    scale = np.where(L > hi, hi / np.maximum(L, 1e-6), 1.0) * np.where(L < lo, lo / np.maximum(L, 1e-6), 1.0)
    return np.clip(a * scale, 0, 1).astype(F)


# ---------------------------------------------------------------- previews: material balls, tiling sheets
def _nrm(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


KEY = _nrm(np.array([-0.5, 0.62, 0.6]))
FILL = _nrm(np.array([0.8, 0.1, 0.5]))


class Tex:
    def __init__(self, alb, alpha, nrm, rough, ao, metal):
        H, W = alb.shape[:2]
        al = np.ones((H, W, 1), F) if alpha is None else alpha[..., None]
        st = np.concatenate([alb, al, nrm, rough[..., None], ao[..., None]], -1).astype(F)
        self.levels = [st]
        while True:
            a = self.levels[-1]
            h, w = a.shape[:2]
            if h < 8 or w < 8 or h % 2 or w % 2:
                break
            self.levels.append(0.25 * (a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2]))
        self.metal = metal
        self.H, self.W = H, W

    def _bil(self, A, u, v):
        h, w = A.shape[:2]
        x = u * w - 0.5
        y = v * h - 0.5
        x0 = np.floor(x)
        y0 = np.floor(y)
        fx = (x - x0)[:, None]
        fy = (y - y0)[:, None]
        xi = x0.astype(np.int64) % w
        yi = y0.astype(np.int64) % h
        xj = (xi + 1) % w
        yj = (yi + 1) % h
        return A[yi, xi] * (1 - fx) * (1 - fy) + A[yi, xj] * fx * (1 - fy) + A[yj, xi] * (1 - fx) * fy + A[yj, xj] * fx * fy

    def sample(self, u, v, lod):
        nl = len(self.levels)
        lod = np.clip(lod, 0, nl - 1)
        l0 = np.floor(lod).astype(int)
        t = (lod - l0)[:, None]
        out = np.zeros((u.size, 9), F)
        for L in range(nl):
            m = l0 == L
            if m.any():
                a = self._bil(self.levels[L], u[m], v[m])
                b = self._bil(self.levels[min(L + 1, nl - 1)], u[m], v[m])
                out[m] = a * (1 - t[m]) + b * t[m]
        return out


def _shade(tex, P, N, T, B, u, v, eye, hit, S, back):
    """u, v in tile units (S x S arrays); returns linear rgb (S, S, 3)"""
    du_x, du_y = np.gradient(u * tex.W)
    dv_x, dv_y = np.gradient(v * tex.H)
    fp = np.sqrt(np.maximum(du_x ** 2 + dv_x ** 2, du_y ** 2 + dv_y ** 2))
    lod = np.log2(np.maximum(fp, 1e-6))
    img = np.tile(back, (S, S, 1)).astype(F)
    m = hit.ravel()
    if not m.any():
        return img
    s = tex.sample(u.ravel()[m] % 1.0, v.ravel()[m] % 1.0, lod.ravel()[m])
    alb, al, nt, rough, ao = s[:, :3], s[:, 3:4], _nrm(s[:, 4:7] * 2 - 1), np.clip(s[:, 7:8], 0.03, 1), s[:, 8:9]
    Nn, Tt, Bb = N.reshape(-1, 3)[m], T.reshape(-1, 3)[m], B.reshape(-1, 3)[m]
    Nw = _nrm(Tt * nt[:, :1] + Bb * nt[:, 1:2] + Nn * nt[:, 2:3])
    V = _nrm(eye - P.reshape(-1, 3)[m])
    a2 = (rough * rough) ** 2
    nv = np.clip((Nw * V).sum(-1, keepdims=True), 1e-3, 1)
    f0 = alb if tex.metal else np.full_like(alb, 0.04)
    diff = np.zeros_like(alb) if tex.metal else alb
    col = np.zeros_like(alb)
    for L, c in ((KEY, 2.4), (FILL, 0.55)):
        nl = np.clip((Nw * L).sum(-1, keepdims=True), 0, 1)
        Hh = _nrm(L[None, :] + V)
        nh = np.clip((Nw * Hh).sum(-1, keepdims=True), 0, 1)
        vh = np.clip((V * Hh).sum(-1, keepdims=True), 0, 1)
        D = a2 / (np.pi * (nh * nh * (a2 - 1) + 1) ** 2)
        k = (rough + 1) ** 2 / 8
        G = (nv / (nv * (1 - k) + k)) * (nl / (nl * (1 - k) + k))
        Fr = f0 + (1 - f0) * (1 - vh) ** 5
        col += c * nl * (diff / np.pi + D * G * Fr / np.maximum(4 * nv * nl, 1e-3))
    R = 2 * (Nw * V).sum(-1, keepdims=True) * Nw - V
    sky = 0.12 + 0.55 * np.clip(R[:, 1:2] * 0.5 + 0.5, 0, 1) ** (1 + 2 * rough)
    col += ao * (diff * 0.42 + (f0 + (1 - f0) * (1 - nv) ** 5) * sky * (1 - rough) ** 2 * (1.0 if tex.metal else 0.5))
    col = col * al + back[None, :] * (1 - al)
    img.reshape(-1, 3)[m] = col
    return img


def _rays(S, eye, look, fov=34.0):
    fw = _nrm(look - eye)
    rt = _nrm(np.cross(fw, [0.0, 1.0, 0.0]))
    up = np.cross(rt, fw)
    t = math.tan(math.radians(fov) / 2)
    j, i = np.mgrid[0:S, 0:S]
    x = ((i + 0.5) / S * 2 - 1) * t
    y = (1 - (j + 0.5) / S * 2) * t
    return _nrm(fw[None, None] + x[..., None] * rt + y[..., None] * up)


def render_sphere(tex, size_m, tile_m, S, back):
    eye = np.array([0.0, 0.0, 3.4])
    d = _rays(S, eye, np.zeros(3))
    b = (d * eye).sum(-1)
    disc = b * b - (eye @ eye - 1.0)
    hit = disc > 0
    t = -b - np.sqrt(np.maximum(disc, 0))
    P = eye + t[..., None] * d
    N = _nrm(P)
    phi = np.arctan2(N[..., 0], N[..., 2])
    th = np.arccos(np.clip(N[..., 1], -1, 1))
    T = np.stack([np.cos(phi), np.zeros_like(phi), -np.sin(phi)], -1)
    dth = np.stack([np.cos(th) * np.sin(phi), -np.sin(th), np.cos(th) * np.cos(phi)], -1)
    B = -_nrm(dth)
    u = (phi / (2 * np.pi) + 0.5) * (math.pi * size_m / tile_m)
    v = (th / np.pi) * (0.5 * math.pi * size_m / tile_m)
    return _shade(tex, P, N, T, B, u, v, eye, hit, S, back)


def render_cube(tex, size_m, tile_m, S, back):
    eye = np.array([0.0, 0.0, 3.4])
    d = _rays(S, eye, np.zeros(3))
    ya, pa = math.radians(35), math.radians(28)
    Ry = np.array([[math.cos(ya), 0, math.sin(ya)], [0, 1, 0], [-math.sin(ya), 0, math.cos(ya)]])
    Rx = np.array([[1, 0, 0], [0, math.cos(pa), -math.sin(pa)], [0, math.sin(pa), math.cos(pa)]])
    Rm = Rx @ Ry                       # object -> world
    o = Rm.T @ eye
    dl = d @ Rm                        # world dir -> object (row vectors times Rm == Rm.T @ d)
    a = 0.66
    inv = 1.0 / np.where(np.abs(dl) < 1e-9, 1e-9, dl)
    t1 = (-a - o) * inv
    t2 = (a - o) * inv
    tn = np.minimum(t1, t2).max(-1)
    tf = np.maximum(t1, t2).min(-1)
    hit = (tn < tf) & (tf > 0)
    Pl = o + tn[..., None] * dl
    ax = np.argmax(np.abs(Pl) / a, -1)
    sg = np.sign(np.take_along_axis(Pl, ax[..., None], -1)[..., 0])
    S3 = (S, S, 3)
    Nl = np.zeros(S3)
    Tl = np.zeros(S3)
    Bl = np.zeros(S3)
    uu = np.zeros((S, S))
    vv = np.zeros((S, S))
    for k in range(3):
        for sgn in (-1.0, 1.0):
            m = (ax == k) & (sg == sgn)
            n = np.zeros(3)
            n[k] = sgn
            upv = np.array([0.0, 1.0, 0.0]) if k != 1 else np.array([0.0, 0.0, -sgn])
            tv = np.cross(upv, n)
            Nl[m], Tl[m], Bl[m] = n, tv, upv
            uu[m] = (Pl[m] @ tv + a) / (2 * a)
            vv[m] = (a - Pl[m] @ upv) / (2 * a)
    rep = size_m / tile_m
    P = Pl @ Rm.T
    return _shade(tex, P, Nl @ Rm.T, Tl @ Rm.T, Bl @ Rm.T, uu * rep, vv * rep, eye, hit, S, back)


def _drape_h(x, z):
    return (0.30 * np.exp(-((x + 0.3) ** 2 + (z + 0.25) ** 2) / 0.22) + 0.07 * np.sin(3.1 * x + 1.4 * z)
            + 0.05 * np.sin(5.7 * z - 0.8 * x) + 0.10 * np.exp(-((x - 0.55) ** 2) / 0.02) * (0.6 + 0.4 * np.sin(4 * z)))


def render_drape(tex, size_m, tile_m, S, back):
    eye = np.array([0.0, 2.1, 2.5])
    d = _rays(S, eye, np.array([0.0, 0.0, 0.0]), fov=38.0)
    ts = np.linspace(1.2, 6.5, 160)
    prev = None
    tlo = np.full((S, S), np.nan)
    for i, t in enumerate(ts):
        p = eye + t * d
        f = p[..., 1] - _drape_h(p[..., 0], p[..., 2])
        inside = (np.abs(p[..., 0]) < 1.2) & (np.abs(p[..., 2]) < 1.2)
        if prev is not None:
            cross = (prev > 0) & (f <= 0) & inside & np.isnan(tlo)
            tlo[cross] = ts[i - 1]
        prev = np.where(inside, f, 1.0)
    hit = ~np.isnan(tlo)
    a = np.where(hit, tlo, 1.2)
    b = a + (ts[1] - ts[0])
    for _ in range(10):
        c = 0.5 * (a + b)
        p = eye + c[..., None] * d
        f = p[..., 1] - _drape_h(p[..., 0], p[..., 2])
        a = np.where(f > 0, c, a)
        b = np.where(f > 0, b, c)
    P = eye + a[..., None] * d
    x, z = P[..., 0], P[..., 2]
    e = 1e-3
    hx = (_drape_h(x + e, z) - _drape_h(x - e, z)) / (2 * e)
    hz = (_drape_h(x, z + e) - _drape_h(x, z - e)) / (2 * e)
    N = _nrm(np.stack([-hx, np.ones_like(hx), -hz], -1))
    T = _nrm(np.stack([np.ones_like(hx), hx, np.zeros_like(hx)], -1))
    B = -_nrm(np.stack([np.zeros_like(hx), hz, np.ones_like(hx)], -1))
    T = _nrm(T - N * (T * N).sum(-1, keepdims=True))
    B = _nrm(B - N * (B * N).sum(-1, keepdims=True))
    rep = size_m / tile_m
    return _shade(tex, P, N, T, B, (x + 1.2) / 2.4 * rep, (z + 1.2) / 2.4 * rep, eye, hit, S, back)


def render_flat(tex, S, grazing=True):
    """1:1 texel crop of mip 0 under a grazing key: the close-up (0.3 m) read of the micro-geometry"""
    lv = tex.levels[0]
    h, w = lv.shape[:2]
    cut = lv[:min(S, h), :min(S, w)]
    alb, al, nt, ao = cut[..., :3], cut[..., 3:4], _nrm(cut[..., 4:7] * 2 - 1), cut[..., 8:9]
    L = _nrm(np.array([-0.75, 0.35, 0.42])) if grazing else KEY
    Lt = np.array([L[0], L[1], L[2]])
    nl = np.clip((nt * Lt).sum(-1, keepdims=True), 0, 1)
    base = alb if not tex.metal else alb * 0.6
    col = base * (2.2 * nl / np.pi + 0.35 * ao)
    col = col * al + 0.03 * (1 - al)
    return col


def tone(img):
    x = img * 1.6
    return to_u8(l2s(x / (1 + x)))


def ball_sheet(path, title, tex, tile_m, scales=(0.25, 1.0, 4.0), S=288, strip=False):
    back = np.array([0.16, 0.16, 0.165], F)
    rows = []
    for sc in scales:
        if strip:
            panels = [tone(render_flat(tex, S * 2, grazing=g))[::2, ::2] for g in (True, False)]
            panels = [np.pad(p, ((0, S - p.shape[0]), (0, S - p.shape[1]), (0, 0))) for p in panels]
            panels.append(np.zeros((S, S, 3), np.uint8))
        else:
            panels = []
            for fn in (render_sphere, render_cube, render_drape):
                im = fn(tex, sc, tile_m, 2 * S, back)
                im = 0.25 * (im[0::2, 0::2] + im[1::2, 0::2] + im[0::2, 1::2] + im[1::2, 1::2])
                panels.append(tone(im))
        fl = tone(render_flat(tex, S))
        fl = np.pad(fl, ((0, S - fl.shape[0]), (0, S - fl.shape[1]), (0, 0)))
        panels.append(fl)
        rows.append(np.concatenate(panels, 1))
    sheet = np.concatenate(rows, 0)
    top = np.full((26, sheet.shape[1], 3), 24, np.uint8)
    im = Image.fromarray(np.concatenate([top, sheet], 0))
    dr = ImageDraw.Draw(im)
    dr.text((6, 6), f"{title}   tile {tile_m} m   rows: object {scales[0]} / {scales[1]} / {scales[2]} m   "
                    f"cols: sphere, cube, drape, 1:1 texels grazing key", fill=(230, 230, 230))
    im.save(path, quality=90)
    return np.concatenate(rows[1:2], 0)


def tiling_sheet(path, alb_s8, nrm8, h8):
    def t2(a):
        im = Image.fromarray(a)
        w, h = im.size
        k = 512 / max(w, h)
        im = im.resize((max(1, int(w * k)), max(1, int(h * k))), Image.LANCZOS)
        b = np.asarray(im)
        return np.concatenate([np.concatenate([b, b], 1)] * 2, 0)
    parts = [t2(alb_s8[..., :3]), t2(nrm8), t2(np.repeat(h8[..., None], 3, -1))]
    Image.fromarray(np.concatenate(parts, 1)).save(path, quality=88)
