"""C2 craft decay masks (tileable, layered over any set): mould and mildew colonies, water-stain tide lines, soot and
char, dust and lint, rust (pits, blooms, runs), moth holes (alpha, grazed rims, loose fibres) and a fraying edge strip
(u along the edge, v from the cloth body out through the loose threads). Each returns mask (0..1), alb (linear),
h (mm, or None)."""
import math
import numpy as np
from lib import F, blur, noise, smoothstep, wrapd, grid, sample_px, deposit, walk, splat_max, gradient, lum
from sets_fabric import mat, pits, weave


def _win(shape, cx, cy, R):
    H, W = shape
    xs = np.arange(int(math.floor(cx - R)) - 1, int(math.ceil(cx + R)) + 2)
    ys = np.arange(int(math.floor(cy - R)) - 1, int(math.ceil(cy + R)) + 2)
    DX, DY = np.meshgrid((xs - cx).astype(F), (ys - cy).astype(F))
    return np.ix_(ys % H, xs % W), DX, DY


def _clustered(r, n_par, n_kids, spread, shape):
    H, W = shape
    px_ = r.uniform(0, W, n_par)
    py_ = r.uniform(0, H, n_par)
    k = r.integers(0, n_par, n_kids)
    return (px_[k] + r.normal(0, spread, n_kids)) % W, (py_[k] + r.normal(0, spread, n_kids)) % H


def mould(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    EN = noise(ctx.shape, r, 1.5, 0.8 / px, 0.6)
    n = 460
    xs, ys = _clustered(r, 26, n, 9.0 / px, ctx.shape)
    rad = np.exp(r.uniform(math.log(0.6), math.log(14.0), n)) / px
    order = np.argsort(-rad)
    acc = np.zeros(ctx.shape, F)
    top = np.full(ctx.shape, -1, np.int32)
    h = np.zeros(ctx.shape, F)
    srcL = blur(ctx.src, 0.5 / px)
    for k in order:
        R = rad[k]
        ix, DX, DY = _win(ctx.shape, xs[k], ys[k], 1.35 * R)
        rho = np.sqrt(DX * DX + DY * DY) / R
        en = EN[ix]
        dens = smoothstep(1.0 + 0.22 * en, 0.25, rho) * (0.78 + 0.22 * np.cos(2 * np.pi * rho * r.uniform(2, 5)))
        dens = np.clip(dens * (0.85 + 0.25 * en), 0, 1)
        acc[ix] = 1 - (1 - acc[ix]) * (1 - 0.97 * dens)
        top[ix] = np.where(dens > 0.35, k, top[ix])
        h[ix] = h[ix] + 0.12 * dens * (0.6 + 0.4 * r.uniform())
    cols = sample_px(srcL, xs.astype(F), ys.astype(F)) * (1 + 0.15 * r.standard_normal((n, 1)))
    fuzz = r.uniform(0, 1, n) < 0.25
    cols[fuzz] = np.array([0.55, 0.56, 0.52], F) * (1 + 0.1 * r.standard_normal((int(fuzz.sum()), 1)))
    alb = np.where((top >= 0)[..., None], np.clip(cols[np.maximum(top, 0)], 0.01, 0.8), srcL.mean((0, 1)))
    return dict(mask=np.clip(acc, 0, 1), alb=alb, h=h)


def stain(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    mask = np.zeros(ctx.shape, F)
    tide_all = np.zeros(ctx.shape, F)
    for k in range(7):
        nk = noise(ctx.shape, r, 25 / px, 160 / px, 1.6) + 0.12 * noise(ctx.shape, r, 2 / px, 12 / px, 1.0)
        t = r.uniform(0.7, 1.4)
        gx, gy = gradient(nk, px)
        g = np.sqrt(gx * gx + gy * gy) + 1e-4
        for m, amp in ((0, 1.0), (1, 0.55), (2, 0.32)):
            d = (nk - (t + 0.18 * m)) / g
            w = r.uniform(0.5, 1.3)
            tide = np.where(d > 0, np.exp(-np.maximum(d, 0) / w), 0.0) * amp
            tide_all = np.maximum(tide_all, tide)
        wash = np.where(nk > t, 0.22 * smoothstep(0, 6.0, (nk - t) / g), 0.0)
        mask = np.maximum(mask, wash)
    mask = np.clip(np.maximum(mask, 0.9 * tide_all), 0, 1)
    wash_c = np.array([0.105, 0.052, 0.016], F)
    tide_c = np.array([0.055, 0.026, 0.008], F)
    f = np.clip(tide_all / np.maximum(mask, 1e-3), 0, 1)[..., None]
    alb = wash_c * (1 - f) + tide_c * f
    return dict(mask=mask, alb=alb.astype(F), h=None)


def soot(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    base = smoothstep(-0.3, 1.0, noise(ctx.shape, r, 20 / px, 200 / px, 1.6))
    streak = smoothstep(-0.4, 1.0, noise(ctx.shape, r, 3 / px, 40 / px, 1.2, stretch=8.0, angle=math.pi / 2))
    char = smoothstep(0.8, 1.6, noise(ctx.shape, r, 5 / px, 60 / px, 1.4))
    speck = noise(ctx.shape, r, 1.5, 0.5 / px, 0.3)
    mask = np.clip((0.7 * base * (0.4 + 0.6 * streak) + char) * (0.88 + 0.12 * speck), 0, 1)
    brown = np.array([0.060, 0.036, 0.020], F)
    black = np.array([0.018, 0.017, 0.016], F)
    t = smoothstep(0.2, 0.9, mask)[..., None]
    alb = brown * (1 - t) + black * t
    h = 0.03 * char + 0.004 * speck * mask
    return dict(mask=mask, alb=alb, h=h)


def dust(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    acc = smoothstep(-0.6, 1.2, noise(ctx.shape, r, 30 / px, 200 / px, 1.5))
    n = 60000
    sp = np.clip(blur(deposit(ctx.shape, r.uniform(0, W, n), r.uniform(0, H, n), r.uniform(0.3, 1.0, n)),
                      0.07 / px) * (2 * math.pi * (0.07 / px) ** 2), 0, 1)
    area = (W * px) * (H * px)
    Dl, Cl, _ = mat(ctx.shape, r, int(0.02 * area / (3.0 * 0.015)), 3.0 / px, 0.015 / px,
                    lambda a, b, rr: np.clip(np.array([0.5, 0.48, 0.45]) * (1 + 0.35 * rr.standard_normal((len(a), 3))),
                                             0.05, 0.9), curl=0.06, beta_top=0.0)
    lint = np.clip(Dl * 2.0, 0, 1)
    mask = np.clip(acc * (0.45 + 0.7 * sp) + 0.8 * lint * (0.3 + 0.7 * acc), 0, 1)
    grey = np.array([0.42, 0.40, 0.36], F)
    li = lint[..., None]
    alb = grey * (1 - li) + np.where(li > 0, Cl, grey) * li
    h = 0.02 * sp + 0.012 * lint
    return dict(mask=mask, alb=alb.astype(F), h=h)


def rust(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    n = 1300
    xs, ys = _clustered(r, 40, n, 6.0 / px, ctx.shape)
    bloom = np.zeros(ctx.shape, F)
    pit = np.zeros(ctx.shape, F)
    EN = noise(ctx.shape, r, 1.5, 1.0 / px, 0.6)
    for k in range(n):
        R = math.exp(r.uniform(math.log(1.0), math.log(6.0))) / px
        ix, DX, DY = _win(ctx.shape, xs[k], ys[k], 1.4 * R)
        rho = np.sqrt(DX * DX + DY * DY) / R
        bloom[ix] = np.maximum(bloom[ix], smoothstep(1.0 + 0.3 * EN[ix], 0.1, rho))
        pr = r.uniform(0.1, 0.6) / px / R
        pit[ix] = np.maximum(pit[ix], smoothstep(pr, 0.0, rho))
    patch = smoothstep(0.2, 1.2, noise(ctx.shape, r, 10 / px, 120 / px, 1.5)) * \
        smoothstep(-0.5, 1.0, noise(ctx.shape, r, 1 / px, 10 / px, 1.0))
    runs = np.zeros(ctx.shape, F)
    src = bloom * 0.8
    for s in range(1, 40):
        src = np.roll(src, 2, 0) * 0.94
        runs = np.maximum(runs, src)
    runs = runs * smoothstep(-0.3, 0.8, noise(ctx.shape, r, 1 / px, 15 / px, 1.0, stretch=10.0, angle=math.pi / 2))
    mask = np.clip(np.maximum(np.maximum(patch, bloom), 0.6 * runs), 0, 1)
    srcL = blur(ctx.src, 0.6 / px)
    alb = srcL * (1 - 0.45 * pit[..., None])
    h = 0.10 * bloom * EN.clip(0, None) + 0.05 * patch - 0.15 * pit
    return dict(mask=mask, alb=np.clip(alb, 0.01, 0.8), h=h)


def moth(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    EN = noise(ctx.shape, r, 0.3 / px, 3.0 / px, 0.9)
    area = (W * px) * (H * px)
    Df, _, _ = mat(ctx.shape, r, int(1.5 * area / (2.0 * 0.025)), 2.0 / px, 0.025 / px,
                   lambda a, b, rr: np.zeros((len(a), 3)), curl=0.05, beta_top=0.0)
    fib = np.clip(Df / max(1e-6, float(np.percentile(Df, 97))), 0, 1)
    sdf = np.full(ctx.shape, 1e9, F)
    xs, ys = _clustered(r, 18, 110, 7.0 / px, ctx.shape)
    for k in range(len(xs)):
        R = math.exp(r.uniform(math.log(0.5), math.log(5.0))) / px
        ix, DX, DY = _win(ctx.shape, xs[k], ys[k], R + 2.5 / px)
        d = (np.sqrt(DX * DX + DY * DY) - R) * px + 0.35 * R * px * EN[ix]
        sdf[ix] = np.minimum(sdf[ix], d)
    for k in range(260):
        R = r.uniform(0.15, 0.4) / px
        cx, cy = r.uniform(0, W), r.uniform(0, H)
        ix, DX, DY = _win(ctx.shape, cx, cy, R + 4)
        d = (np.sqrt(DX * DX + DY * DY) - R) * px
        sdf[ix] = np.minimum(sdf[ix], d)
    hole = smoothstep(0.05, -0.05, sdf)
    grazed = np.where(sdf > 0, 0.55 * smoothstep(1.6, 0.0, sdf) * (0.5 + 0.5 * fib), 0.0)
    strands = np.where((sdf < 0) & (sdf > -1.2), fib * smoothstep(-1.2, 0.0, sdf), 0.0)
    mask = np.clip(np.maximum(hole * (1 - 0.8 * strands), grazed), 0, 1)
    alb = np.full(ctx.shape + (3,), 0.44, F) * np.array([1.0, 0.97, 0.92], F)
    h = -0.3 * grazed
    return dict(mask=mask, alb=alb, h=h)


def fray(ctx):
    """edge strip: u (x) along the cut edge, v (y) down from the cloth body (top) out through the loose threads"""
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    nx = int(round(W * px / 2.1))
    nx += nx % 2
    ny = int(round(H * px / 2.1))
    ny += ny % 2
    h, kind, tid = weave(ctx, nx, ny, "plain", (0.66, 0.62), (0.40, 0.38), 0.24, 0.3, (4.0, 25.0), 0.1, 24, 2.4,
                         0.2, 0.1, 0, 7.0, 0.05, 0.5)
    X, Y = grid(ctx.shape)
    edge = 0.36 * H + (2.5 / px) * noise(ctx.shape, r, W / 12, W, 1.4)[0:1, :]
    body = Y < edge
    alpha = np.where(body & (kind != 2), 1.0, 0.0).astype(F)
    hb = np.where(body, h, -1e9).astype(F)
    Ib = np.zeros(ctx.shape, np.int32)
    pw = W / nx
    for i in range(nx):
        if r.uniform() < 0.25:
            continue
        L = min(H * 0.6, (1.0 + r.exponential(5.0)) / px)
        m = max(8, int(L / 0.6))
        x0 = np.array([(i + 0.5) * pw])
        y0 = np.array([float(edge[0, int(x0[0]) % W]) - 0.5 / px])
        x, y, _ = walk(r, 1, m, L / m, x0, y0, np.array([math.pi / 2 + r.normal(0, 0.15)]), 0.035, 0.25, 40)
        unr = np.linspace(1.0, 1.9, m)
        rad = 0.5 * 0.62 * pw * np.ones(m) / unr
        z = 0.25 * np.ones(m)
        splat_max(hb, Ib, x[0], y[0], z, rad, 0.35 / unr, i + 1)
    loose = Ib > 0
    alpha = np.where(loose, 1.0, alpha)
    Dt, _, _ = mat(ctx.shape, r, 900, 2.5 / px, 0.03 / px, lambda a, b, rr: np.zeros((len(a), 3)), curl=0.05,
                   beta_top=0.0)
    tips = np.clip(Dt * 1.5, 0, 1) * smoothstep(edge - 0.5 / px, edge + 6 / px, Y)
    alpha = np.maximum(alpha, 0.85 * tips * (Y > edge))
    hb = np.where(hb < -1e8, -0.6, hb)
    alb = np.full(ctx.shape + (3,), 0.5, F) * (1 + 0.06 * (kind == 0))[..., None]
    return dict(mask=alpha.astype(F), alb=alb, h=hb)
