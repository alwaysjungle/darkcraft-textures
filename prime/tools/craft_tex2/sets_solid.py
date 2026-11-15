"""C2 craft texture generators, solids: plasticine with real thumbprints (bowls, fingerprint ridges, displaced
rims), woods (balsa, craft stick, matchstick: rings, fibres, elongated pores, rays; painted toy wood: enamel over
grain), agglomerated cork (granules, crevices, lenticels), crumpled foil (multi-octave faceted creases, metal), tinplate
(oil canning, dents, rolling lines, scratches, tarnish; metal) and candle wax (drip runs, ripples, bubbles)."""
import math
import numpy as np
from lib import F, blur, noise, noise1, smoothstep, wrapd, grid, sample_px, deposit, walk, lum, fit_albedo
from sets_fabric import pits


def _lines(shape, r, n, len_px, curl=0.004):
    """n faint straight-ish scratch lines rasterised as a density field (peak ~1)"""
    m = max(8, int(len_px / 0.5))
    H, W = shape
    x, y, _ = walk(r, n, m, 0.5, r.uniform(0, W, n), r.uniform(0, H, n), r.uniform(0, np.pi, n), curl)
    return np.clip(blur(deposit(shape, x, y, np.full(x.shape, 0.5)), 0.6) * 2.2, 0, 1).astype(F)


def clay(ctx, prints=11):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    Wmm, Hmm = W * px, H * px
    Xm, Ym = X * px, Y * px
    h = 0.30 * noise(ctx.shape, r, 3 / px, 25 / px, 1.5) + 0.015 * noise(ctx.shape, r, 1.0 / px, 5 / px, 1.0)
    MN = noise(ctx.shape, r, 0.6 / px, 3.0 / px, 1.0)
    inprint = np.zeros(ctx.shape, F)
    hb = blur(h, 4 / px)
    for k in range(prints):
        cx, cy = r.uniform(0, Wmm), r.uniform(0, Hmm)
        th = r.uniform(0, np.pi)
        a, b = r.uniform(7.0, 9.5), r.uniform(5.5, 7.0)
        depth = r.uniform(0.35, 0.62)
        dx = wrapd(Xm - cx, Wmm)
        dy = wrapd(Ym - cy, Hmm)
        u = dx * math.cos(th) + dy * math.sin(th)
        v = -dx * math.sin(th) + dy * math.cos(th)
        q = (u / a) ** 2 + (v / b) ** 2
        if q.min() > 1.3:
            continue
        href = float(sample_px(hb, np.array([cx / px], F), np.array([cy / px], F))[0])
        cu, cv = r.uniform(-0.25, 0.1) * a, r.uniform(-0.2, 0.2) * b
        ang = np.arctan2(v - cv, u - cu)
        rho = np.sqrt(((u - cu) / 1.0) ** 2 + ((v - cv) / 0.78) ** 2) + 0.45 * np.sin(ang + r.uniform(0, 6.28)) \
            + 0.25 * np.sin(2 * ang + r.uniform(0, 6.28))
        lam = r.uniform(0.44, 0.50)
        mn = sample_px(MN, (u / px + r.uniform(0, W)).astype(F), (v / px + r.uniform(0, H)).astype(F))
        ridge = 0.016 * np.cos(2 * np.pi * rho / lam + 2.4 * mn) * smoothstep(1.0, 0.55, q) * np.clip(0.8 + 0.25 * mn, 0.4, 1.0)
        thumb = href + 0.12 - depth * (1 - np.minimum(q, 1.6)) + ridge
        press = (q < 1.0) & (thumb < h)
        blend = smoothstep(1.0, 0.85, q)
        h = np.where(press, h * (1 - blend) + thumb * blend, h)
        h = h + 0.05 * np.exp(-((np.sqrt(q) - 1.06) / 0.08) ** 2)
        inprint = np.maximum(inprint, press * blend)
    sc = _lines(ctx.shape, r, 7, 18 / px)
    h = h - 0.03 * sc + 0.012 * np.roll(sc, 2, 0)
    h = h + 0.02 * np.clip(pits(ctx.shape, r, 320, 0.05 / px), 0, 1)
    srcL = blur(ctx.src, 8.0 / px)
    mu = srcL.mean((0, 1))
    srcL = mu + 0.35 * (srcL - mu)
    marb = 1 + 0.05 * np.sin(2 * np.pi * (X / W * 6 + 1.6 * noise(ctx.shape, r, 6 / px, 40 / px, 1.4)))
    alb = srcL * marb[..., None] * (1 + 0.02 * noise(ctx.shape, r, 0.4 / px, 3 / px)[..., None])
    rough = 0.56 - 0.09 * inprint + 0.05 * sc + 0.03 * noise(ctx.shape, r, 1 / px, 10 / px)
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=1.2)


WOOD = {
    "balsa": dict(rings=5, ring_amp=0.004, late=0.10, fibre=0.006, pores=5200, pore_len=0.55, pore_w=0.07,
                  pore_d=0.035, rays=900, rough=0.78, warp=0.10),
    "craftstick": dict(rings=9, ring_amp=0.003, late=0.12, fibre=0.003, pores=9000, pore_len=0.25, pore_w=0.035,
                       pore_d=0.012, rays=650, rough=0.68, warp=0.06),
    "matchstick": dict(rings=4, ring_amp=0.003, late=0.08, fibre=0.008, pores=7000, pore_len=0.3, pore_w=0.04,
                       pore_d=0.015, rays=500, rough=0.76, warp=0.05),
}


def _wood_fields(ctx, p):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    warp = p["warp"] * (W / p["rings"]) * noise(ctx.shape, r, H / 6, H, 1.5, stretch=5.0, angle=math.pi / 2)
    frac = ((X + warp) / (W / p["rings"])) % 1.0
    late = smoothstep(0.62, 0.80, frac) * smoothstep(1.0, 0.86, frac)
    fib = noise(ctx.shape, r, 1.5, 0.6 / px, 0.6, stretch=25.0, angle=math.pi / 2)
    n = p["pores"]
    pd = deposit(ctx.shape, r.uniform(0, W, n), r.uniform(0, H, n), np.ones(n))
    sx, sy = 0.5 * p["pore_w"] / px, 0.5 * p["pore_len"] / px
    pore = np.clip(blur(pd, sx, sy) * (2 * math.pi * sx * sy) * 1.3, 0, 1)
    nr = p["rays"]
    rd = deposit(ctx.shape, r.uniform(0, W, nr), r.uniform(0, H, nr), np.ones(nr))
    rx, ry = 0.25 / px, 0.03 / px
    ray = np.clip(blur(rd, rx, ry) * (2 * math.pi * rx * ry) * 1.2, 0, 1)
    return late, fib, pore, ray


def wood(ctx, kind):
    p = WOOD[kind]
    r = ctx.r
    late, fib, pore, ray = _wood_fields(ctx, p)
    h = p["ring_amp"] * late + p["fibre"] * fib - p["pore_d"] * pore
    srcL = blur(ctx.src, 2.0)
    alb = srcL * (1 - p["late"] * late)[..., None] * (1 - 0.32 * pore)[..., None] * (1 + 0.07 * ray)[..., None] \
        * (1 + 0.025 * fib)[..., None]
    rough = p["rough"] + 0.08 * pore + 0.02 * fib - 0.03 * late
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=0.25)


def toy_paint(ctx):
    """enamel paint over craft wood: the paint film levels the grain to a faint telegraph, brush strokes run along
    the grain, orange peel and a few dust nibs"""
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    p = WOOD["craftstick"]
    late, fib, pore, ray = _wood_fields(ctx, p)
    h = 0.25 * (p["ring_amp"] * late + p["fibre"] * fib - p["pore_d"] * pore)
    h = h + 0.006 * noise(ctx.shape, r, 0.5 / px, 3 / px, 0.8, stretch=8.0, angle=math.pi / 2)
    h = h + 0.0025 * noise(ctx.shape, r, 0.2 / px, 0.8 / px, 0.5)
    h = h + 0.012 * np.clip(pits(ctx.shape, r, 160, 0.05 / px), 0, 1)
    paint = blur(ctx.src, 3.0 / px).mean((0, 1))
    alb = paint[None, None, :] * (1 + 0.02 * noise(ctx.shape, r, 2 / px, 20 / px)[..., None]) \
        * (1 - 0.04 * late[..., None])
    rough = 0.32 + 0.04 * noise(ctx.shape, r, 1 / px, 12 / px) + 0.05 * pore
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=0.2)


def _worley(X, Y, W, cells, seeds):
    cw = W / cells
    gx = np.floor(X / cw).astype(np.int64)
    gy = np.floor(Y / cw).astype(np.int64)
    F1 = np.full(X.shape, 1e9, F)
    F2 = np.full(X.shape, 1e9, F)
    idx = np.zeros(X.shape, np.int64)
    for oy in (-1, 0, 1):
        for ox in (-1, 0, 1):
            cx, cy = gx + ox, gy + oy
            s = seeds[cy % cells, cx % cells]
            d = np.sqrt((X - (cx + s[..., 0]) * cw) ** 2 + (Y - (cy + s[..., 1]) * cw) ** 2)
            closer = d < F1
            F2 = np.where(closer, F1, np.minimum(F2, d))
            idx = np.where(closer, (cy % cells) * cells + (cx % cells), idx)
            F1 = np.where(closer, d, F1)
    return F1 / cw, F2 / cw, idx


def cork(ctx):
    """agglomerated cork, cut and sanded (C2b): three size classes of irregular granules packed in depth (lumpy caps
    with 2/3/5-lobe outlines, each its own tone, cell grain and growth bands); the board's cut plane makes flat faces,
    PU binder fills the shallow gaps and seams the joints, and real voids stay open where the packing left holes
    (deep, the granules below showing: AO darkens them, the albedo does not)"""
    from lib import F as F_, blur as blur_, noise as noise_, grid as grid_, sample_px as sp_, fit_albedo as fa_
    from lib import wrapd as wrapd_
    from sets_fabric import pits as pits_
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    Wmm, Hmm = W * px, H * px
    cl = ((1.05, 0.28, 30.0), (0.58, 0.16, 66.0), (0.28, 0.08, 200.0))  # radius mm, spread, granules per cm^2
    cx, cy, rad, rv, z0 = [], [], [], [], []
    for rm, rs, dens in cl:
        n = int(dens * Wmm * Hmm / 100.0)
        cx.append(r.uniform(0, W, n))
        cy.append(r.uniform(0, H, n))
        rr = np.clip(r.lognormal(np.log(rm), rs / rm, n), 0.4 * rm, 2.2 * rm)
        rad.append(rr)
        rv.append(rr * r.uniform(0.5, 0.95, n))
        z0.append(-rr * r.uniform(0.2, 1.6, n))
    cx, cy, rad, rv, z0 = (np.concatenate(a) for a in (cx, cy, rad, rv, z0))
    ng = len(cx)
    harm = r.standard_normal((ng, 3)) * np.array([0.10, 0.08, 0.05])
    phs = r.uniform(0, 2 * np.pi, (ng, 3))
    Hb = np.full(ctx.shape, -9.0, np.float32)
    Ib = np.zeros(ctx.shape, np.int32)
    for g in range(ng):
        R = int(np.ceil(rad[g] * 1.35 / px)) + 1
        ox = np.arange(-R, R + 1)
        ix, iy = int(cx[g]), int(cy[g])
        dx = ((ox + ix) - cx[g])[None, :] * px
        dy = ((ox + iy) - cy[g])[:, None] * px
        th = np.arctan2(dy, dx)
        rr = rad[g] * np.maximum(0.3, 1 + harm[g, 0] * np.cos(2 * th + phs[g, 0]) + harm[g, 1] * np.cos(3 * th + phs[g, 1])
                                 + harm[g, 2] * np.cos(5 * th + phs[g, 2]))
        d2 = (dx * dx + dy * dy) / (rr * rr)
        cap = (z0[g] + rv[g] * np.sqrt(np.clip(1 - d2, 0, 1))).astype(np.float32)
        sel = np.ix_((ox + iy) % H, (ox + ix) % W)
        sub = Hb[sel]
        up = (d2 < 1) & (cap > sub)
        Hb[sel] = np.where(up, cap, sub)
        Ib[sel] = np.where(up, g, Ib[sel])
    cut = float(np.percentile(Hb, 14))
    Hb = np.maximum(Hb, cut - 0.6)
    gd = cut - Hb
    face = gd <= 0
    void = (gd > 0.20) & (noise_(ctx.shape, r, 0.6 / px, 3 / px, 1.0) > -0.2)
    binder = (~face) & (~void) & (gd > 0.05)
    h = np.where(face, cut, np.where(void, Hb, np.maximum(Hb, cut - 0.05 - 0.03 * np.clip(gd - 0.05, 0, 0.3) / 0.3)))
    seam = face & ((Ib != np.roll(Ib, 1, 0)) | (Ib != np.roll(Ib, 1, 1)))
    seam = np.clip(blur_(seam.astype(F_), 0.7) * 2.2, 0, 1)
    micro = noise_(ctx.shape, r, 1.2, 4.0, 0.4)
    lent = np.clip(pits_(ctx.shape, r, int(0.9 * Wmm * Hmm), 0.028 / px), 0, 1)
    X, Y = grid_(ctx.shape)
    phi, lam = r.uniform(0, np.pi, ng), r.uniform(0.25, 0.7, ng)
    u = (wrapd_(X - cx[Ib], W) * np.cos(phi[Ib]) + wrapd_(Y - cy[Ib], H) * np.sin(phi[Ib])) * px
    band = 0.5 + 0.5 * np.sin(2 * np.pi * u / lam[Ib])
    h = h + np.where(face, 0.004 * micro - 0.002 * band - 0.035 * lent - 0.012 * seam, 0.0)
    srcL = blur_(ctx.src, 0.25 / px)
    gcol = sp_(srcL, cx.astype(F_), cy.astype(F_)) * (1 + 0.13 * r.standard_normal((ng, 1)))
    gcol[r.uniform(0, 1, ng) < 0.12] *= 0.62
    gcol = np.clip(gcol, 0, 1)
    bcol = srcL.mean((0, 1)) * 0.40
    a = gcol[Ib] * (1 + 0.045 * micro[..., None]) * (1 - 0.06 * band[..., None]) * (1 - 0.45 * lent[..., None])
    a = np.where(face[..., None], a * (1 - 0.42 * seam[..., None]), a)
    a = np.where(binder[..., None], bcol, a)
    a = np.where(void[..., None], gcol[Ib] * 0.8, a)
    rough = np.where(face, 0.86 + 0.03 * micro, np.where(binder, 0.62, 0.9))
    return dict(alb=fa_(a), alpha=None, h=h.astype(np.float64), rough=rough, metal=0, ao_mm=0.5)


def _facets(ctx, n, amp, r):
    H, W = ctx.shape
    X, Y = grid(ctx.shape)
    wx = 0.35 * (W / n) * noise(ctx.shape, r, W / n * 0.8, W / n * 4, 1.0)
    wy = 0.35 * (H / n) * noise(ctx.shape, r, W / n * 0.8, W / n * 4, 1.0)
    u = (X + wx) / W * n
    v = (Y + wy) / H * n
    i = np.floor(u).astype(np.int64)
    j = np.floor(v).astype(np.int64)
    fu, fv = u - i, v - j
    z = (r.standard_normal((n, n)) * amp).astype(F)
    dg = r.integers(0, 2, (n, n))
    i0, j0, i1, j1 = i % n, j % n, (i + 1) % n, (j + 1) % n
    z00, z10, z01, z11 = z[j0, i0], z[j0, i1], z[j1, i0], z[j1, i1]
    d0 = np.where(fu > fv, z00 + (z10 - z00) * fu + (z11 - z10) * fv, z00 + (z11 - z01) * fu + (z01 - z00) * fv)
    d1 = np.where(fu + fv < 1, z00 + (z10 - z00) * fu + (z01 - z00) * fv,
                  z11 + (z01 - z11) * (1 - fu) + (z10 - z11) * (1 - fv))
    return np.where(dg[j0, i0] == 0, d0, d1).astype(F)


def foil(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    h = np.zeros(ctx.shape, F)
    for n, a in ((5, 0.60), (11, 0.30), (23, 0.14), (47, 0.06), (97, 0.025)):
        h += _facets(ctx, n, a, r)
    h = h + 0.0015 * noise(ctx.shape, r, 1.5, 0.8 / px, 0.5, stretch=40.0, angle=0.0)
    sc = _lines(ctx.shape, r, 30, 12 / px)
    h = h - 0.003 * sc
    lap = np.abs(4 * h - np.roll(h, 1, 0) - np.roll(h, -1, 0) - np.roll(h, 1, 1) - np.roll(h, -1, 1))
    crease = np.clip(blur(lap, 1.0) / max(1e-9, float(np.percentile(lap, 98))), 0, 1)
    dull = smoothstep(0.3, 1.2, noise(ctx.shape, r, 3 / px, 30 / px, 1.2))
    tint = blur(ctx.src, 6 / px)
    tint = tint / np.maximum(lum(tint)[..., None], 1e-4)
    tint = 1 + 0.03 * (tint - tint.mean((0, 1)))
    alb = np.array([0.91, 0.92, 0.92], F) * tint * (1 - 0.07 * dull[..., None])
    rough = 0.15 + 0.12 * crease + 0.10 * dull + 0.05 * sc
    return dict(alb=np.clip(alb, 0, 0.95), alpha=None, h=h, rough=rough, metal=1, ao_mm=2.0)


def tin(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    h = 0.05 * noise(ctx.shape, r, 10 / px, 60 / px, 1.5)
    h = h + 0.0008 * noise(ctx.shape, r, 1.5, 1.0 / px, 0.4, stretch=60.0, angle=0.0)
    for _ in range(3):
        n = 22
        rad = r.uniform(0.5, 3.0) / px
        h = h - r.uniform(0.02, 0.08) * np.clip(pits(ctx.shape, r, n, rad), 0, 1.5)
    sc = _lines(ctx.shape, r, 45, 25 / px, 0.002)
    h = h - 0.004 * sc
    tar = smoothstep(-0.2, 1.1, noise(ctx.shape, r, 2 / px, 30 / px, 1.3)) * \
        smoothstep(-0.5, 0.8, noise(ctx.shape, r, 0.5 / px, 6 / px, 1.0))
    tint = blur(ctx.src, 4 / px)
    tint = tint / np.maximum(lum(tint)[..., None], 1e-4)
    tint = 1 + 0.04 * (tint - tint.mean((0, 1)))
    clean = np.array([0.76, 0.76, 0.75], F)
    dark = np.array([0.42, 0.40, 0.35], F)
    alb = (clean * (1 - tar[..., None]) + dark * tar[..., None]) * tint
    rough = 0.26 + 0.28 * tar + 0.10 * sc
    return dict(alb=np.clip(alb, 0, 0.95), alpha=None, h=h, rough=rough, metal=1, ao_mm=1.0)


def wax(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    n = noise(ctx.shape, r, 1 / px, 8 / px, 1.2, stretch=6.0, angle=math.pi / 2)
    ridge = (1 - np.abs(np.tanh(n))) ** 3
    h = 0.12 * ridge + 0.15 * noise(ctx.shape, r, 8 / px, 50 / px, 1.5)
    rip = noise1(1, H, r, 0.6 / px, 3 / px)[0][:, None]
    h = h + 0.02 * np.sin(2 * np.pi * Y / (H / max(1, round(H * px / 1.3))) + 2.0 * rip) * \
        smoothstep(-0.3, 0.6, noise(ctx.shape, r, 3 / px, 20 / px, 1.0))
    h = h - 0.03 * np.clip(pits(ctx.shape, r, 220, 0.08 / px), 0, 1)
    h = h - 0.002 * _lines(ctx.shape, r, 6, 10 / px)
    srcL = blur(ctx.src, 1.0 / px)
    alb = srcL * (1 + 0.03 * noise(ctx.shape, r, 1 / px, 10 / px)[..., None])
    rough = 0.40 + 0.05 * noise(ctx.shape, r, 1 / px, 10 / px) - 0.08 * ridge
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=0.8)
