"""C2 craft texture generators, fabrics: felt (fibre stacking), woven cottons / linen / burlap / denim (analytic warp
and weft with crimp, slubs, twist and hairiness), lace (thread tubes from a lace design), knit (stockinette loops of
plied yarn), wound yarn and thread. Each returns a dict: alb (linear rgb), alpha|None, h (mm), rough, metal."""
import math
import numpy as np
from lib import (F, blur, noise, noise1, smoothstep, wrapd, grid, sample_px, deposit, walk, positions, splat_max,
                 lum, fit_albedo, window1)


def src_colour(srcL, jit=0.07, odd=0.05, odd_amt=0.3):
    def fn(x0, y0, r):
        c = sample_px(srcL, x0, y0)
        k = 1 + jit * r.standard_normal(len(x0))
        o = r.uniform(0, 1, len(x0)) < odd
        k = np.where(o, k * (1 + odd_amt * r.choice([-1.0, 1.0], len(x0))), k)
        return np.clip(c * k[:, None], 0, 1)
    return fn


def mat(shape, r, n, len_px, width_px, colour_fn, step=0.7, curl=0.05, crimp=0.0, crimp_lam=20.0,
        angle_field=None, spread=math.pi, field=None, beta_top=5.0, len_sigma=0.35, chunk=5000):
    """fibre stacking: each fibre adds its own cross-section where it lies (the stacking model of a fibre mat).
    Returns D (coverage in layers), C (top-weighted fibre colour), T (top-weighted cover)"""
    H, W = shape
    D = np.zeros((H, W))
    T = np.zeros((H, W))
    C = np.zeros((H, W, 3))
    m = max(4, int(math.ceil(2.0 * len_px / step)))
    done = 0
    while done < n:
        k = min(chunk, n - done)
        lens = len_px * np.exp(r.normal(0, len_sigma, k))
        st = np.minimum(lens / m, 1.0)
        x0, y0 = positions(r, k, shape, field)
        if angle_field is None:
            th0 = r.uniform(0, 2 * np.pi, k)
        else:
            th0 = angle_field[y0.astype(np.int64) % H, x0.astype(np.int64) % W] + r.uniform(-spread, spread, k)
        x, y, _ = walk(r, k, m, st, x0, y0, th0, curl, crimp, crimp_lam)
        wa = np.repeat((st * width_px)[:, None], m, 1)
        order = (done + np.arange(k)) / max(1, n - 1)
        ow = np.repeat(np.exp(beta_top * (order - 1.0))[:, None], m, 1)
        D += deposit(shape, x, y, wa)
        T += deposit(shape, x, y, wa * ow)
        col = colour_fn(x0, y0, r)
        for c in range(3):
            C[..., c] += deposit(shape, x, y, wa * ow * col[:, c:c + 1])
        done += k
    C = C / np.maximum(T, 1e-12)[..., None]
    return D.astype(F), C.astype(F), T.astype(F)


def pits(shape, r, n, rad_px):
    """n unit-depth gaussian pits (peak 1) at random places"""
    H, W = shape
    d = deposit(shape, r.uniform(0, W, n), r.uniform(0, H, n), np.ones(n))
    return blur(d, rad_px) * (2 * math.pi * rad_px * rad_px)


# ------------------------------------------------------------------ felt
FELT = {
    "wool": dict(d=0.026, L=4.0, cover=4.0, curl=0.09, crimp=0.30, crimp_mm=0.8, form=0.30, lumps=0.035,
                 fuzz=0.05, holes=0, rough=0.96),
    "acrylic": dict(d=0.020, L=6.0, cover=4.5, curl=0.04, crimp=0.12, crimp_mm=1.2, form=0.18, lumps=0.02,
                    fuzz=0.03, holes=900, rough=0.93),
    "needle": dict(d=0.030, L=9.0, cover=3.5, curl=0.06, crimp=0.25, crimp_mm=1.0, form=0.55, lumps=0.11,
                   fuzz=0.08, holes=420, rough=0.97),
}


def felt(ctx, kind):
    p = FELT[kind]
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    area = (W * px) * (H * px)
    n = int(p["cover"] * area / (p["L"] * p["d"]))
    srcL = blur(ctx.src, 1.5)
    field = np.exp(p["form"] * noise(ctx.shape, r, 1.5 / px, 12 / px, 1.0))
    af = noise(ctx.shape, r, 4 / px, 30 / px, 1.5) * math.pi if kind == "needle" else None
    lam = p["crimp_mm"] / px / 0.7
    D, C, T = mat(ctx.shape, r, n, p["L"] / px, p["d"] / px, src_colour(srcL), curl=p["curl"], crimp=p["crimp"],
                  crimp_lam=lam, angle_field=af, spread=0.6, field=field, beta_top=6.0)
    h = D * p["d"] * 0.55 + p["lumps"] * noise(ctx.shape, r, 3 / px, 20 / px, 1.2)
    nf = max(1, int(p["fuzz"] * n))
    Df, Cf, _ = mat(ctx.shape, r, nf, 1.5 * p["L"] / px, p["d"] / px, src_colour(srcL, 0.05), curl=p["curl"] * 1.5,
                    crimp=p["crimp"], crimp_lam=lam, beta_top=0.0)
    h = h + Df * p["d"] * 1.6
    cov = np.clip(Df * 1.5, 0, 1)[..., None] * 0.6
    alb = np.where(T[..., None] > 1e-3, C, srcL) * (1 - cov) + np.clip(Cf * 1.06, 0, 1) * cov
    if p["holes"]:
        h = h - 0.10 * pits(ctx.shape, r, p["holes"], 0.035 / px) - 0.03 * pits(ctx.shape, r, p["holes"], 0.16 / px)
    rough = p["rough"] + 0.015 * noise(ctx.shape, r, 2 / px, 10 / px)
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=0.6)


# ------------------------------------------------------------------ weave
def _state(pattern, i, j):
    if pattern == "plain":
        return np.where(((i + j) % 2) == 0, 1.0, -1.0).astype(F)
    if pattern == "twill31":
        return np.where(((j - i) % 4) != 3, 1.0, -1.0).astype(F)
    return np.where(((i // 2 + j // 2) % 2) == 0, 1.0, -1.0).astype(F)


def _period(length_px, lam_px):
    return length_px / max(1, round(length_px / lam_px))


def weave(ctx, nx, ny, pattern="plain", cover=(0.85, 0.85), thick=(0.12, 0.12), crimp=0.05, slub=0.15,
          slub_mm=(2.0, 10.0), wander=0.06, twist_deg=30.0, twist_mm=0.5, groove=0.10, fibre=0.06,
          hair=0, hair_mm=4.0, hair_d=0.04, flat=0.6):
    """analytic woven surface: warp along y (nx threads), weft along x (ny threads). Returns height (mm),
    kind (0 warp, 1 weft, 2 gap, 3 hair), thread id"""
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    xi, yi = X.astype(np.int64), Y.astype(np.int64)
    pw, pf = W / nx, H / ny
    WX = noise1(nx, H, r, H / 16, H / 2) * wander * pw
    WS = np.exp(slub * noise1(nx, H, r, slub_mm[0] / px, slub_mm[1] / px))
    FY = noise1(ny, W, r, W / 16, W / 2) * wander * pf
    FS = np.exp(slub * noise1(ny, W, r, slub_mm[0] / px, slub_mm[1] / px))
    Nv = noise(ctx.shape, r, 1.5, twist_mm / px * 3, 0.5, stretch=6.0, angle=math.pi / 2)
    Nh = noise(ctx.shape, r, 1.5, twist_mm / px * 3, 0.5, stretch=6.0, angle=0.0)
    tw = math.tan(math.radians(twist_deg))
    lam_y = _period(H, twist_mm / px)
    lam_x = _period(W, twist_mm / px)
    best = np.full(ctx.shape, -1e9, F)
    kind = np.full(ctx.shape, 2, np.int8)
    tid = np.zeros(ctx.shape, np.int32)
    i0 = np.floor(X / pw).astype(np.int64)
    jy = Y / pf - 0.5
    j0 = np.floor(jy).astype(np.int64)
    ty = smoothstep(0, 1, jy - j0)
    for di in (-1, 0, 1):
        i = (i0 + di) % nx
        dx = wrapd(X - ((i0 + di + 0.5) * pw + WX[i, yi]), W)
        ws = WS[i, yi]
        u = dx / (0.5 * cover[0] * pw * ws)
        zc = crimp * ((1 - ty) * _state(pattern, i, j0 % ny) + ty * _state(pattern, i, (j0 + 1) % ny))
        prof = np.power(np.clip(1 - u * u, 0, 1), flat)
        ph = 2 * np.pi * (Y + dx * tw) / lam_y
        surf = zc + thick[0] * np.sqrt(ws) * prof * (1 - groove * 0.5 * (1 + np.cos(ph))) + fibre * thick[0] * Nv * prof
        win = (np.abs(u) < 1) & (surf > best)
        best = np.where(win, surf, best)
        kind = np.where(win, 0, kind)
        tid = np.where(win, i, tid)
    j0b = np.floor(Y / pf).astype(np.int64)
    ix = X / pw - 0.5
    i0b = np.floor(ix).astype(np.int64)
    tx = smoothstep(0, 1, ix - i0b)
    for dj in (-1, 0, 1):
        j = (j0b + dj) % ny
        dy = wrapd(Y - ((j0b + dj + 0.5) * pf + FY[j, xi]), H)
        fs = FS[j, xi]
        u = dy / (0.5 * cover[1] * pf * fs)
        zc = -crimp * ((1 - tx) * _state(pattern, i0b % nx, j) + tx * _state(pattern, (i0b + 1) % nx, j))
        prof = np.power(np.clip(1 - u * u, 0, 1), flat)
        ph = 2 * np.pi * (X + dy * tw) / lam_x
        surf = zc + thick[1] * np.sqrt(fs) * prof * (1 - groove * 0.5 * (1 + np.cos(ph))) + fibre * thick[1] * Nh * prof
        win = (np.abs(u) < 1) & (surf > best)
        best = np.where(win, surf, best)
        kind = np.where(win, 1, kind)
        tid = np.where(win, j, tid)
    floor = -crimp - 0.9 * max(thick)
    best = np.maximum(best, floor + 0.02 * max(thick) * noise(ctx.shape, r, 2, 12))
    if hair:
        m = max(4, int(2 * hair_mm / px / 0.7))
        lens = hair_mm / px * np.exp(r.normal(0, 0.4, hair))
        st = np.minimum(lens / m, 1.0)
        x0, y0 = r.uniform(0, W, hair), r.uniform(0, H, hair)
        x, y, _ = walk(r, hair, m, st, x0, y0, r.uniform(0, 2 * np.pi, hair), 0.035)
        z = sample_px(blur(best, 0.6 / px), x, y) + 0.5 * hair_d + 0.3 * max(thick)
        Ib = np.zeros(ctx.shape, np.int32)
        splat_max(best, Ib, x, y, z, max(0.7, 0.5 * hair_d / px), 0.5 * hair_d, 1)
        kind = np.where(Ib > 0, 3, kind)
    return best.astype(F), kind, tid


def weave_colour(ctx, kind, tid, TW, TF, hair_c, gap_c):
    X, Y = grid(ctx.shape)
    xi, yi = X.astype(np.int64), Y.astype(np.int64)
    out = np.empty(ctx.shape + (3,), F)
    out[:] = gap_c
    m = kind == 0
    out[m] = TW[tid[m], yi[m]]
    m = kind == 1
    out[m] = TF[tid[m], xi[m]]
    m = kind == 3
    out[m] = hair_c
    return out


def thread_table(n, length, r, base, var=0.06, lam=(20, 400), streak=0.0):
    """per-thread colour table (n, length, 3): base (n,3) times slow along-thread variation (+ light streaks)"""
    v = 1 + var * noise1(n, length, r, lam[0], lam[1])
    t = base[:, None, :] * v[..., None]
    if streak:
        s = np.clip(noise1(n, length, r, lam[0] * 0.5, lam[1] * 0.5), 0, 2.5) / 2.5 * streak
        t = t * (1 - s[..., None]) + s[..., None] * np.array([0.75, 0.73, 0.68], F)
    return np.clip(t, 0, 1).astype(F)


def per_thread(n, r, srcL, along_x, var=0.05):
    """thread base colours sampled from the source along each thread's line"""
    H, W = srcL.shape[:2]
    if along_x:
        base = srcL.mean(axis=1)[(np.arange(n) * H // n)]
    else:
        base = srcL.mean(axis=0)[(np.arange(n) * W // n)]
    return np.clip(base * (1 + var * r.standard_normal((n, 1))), 0, 1).astype(F)


WOVEN = {
    "linen": dict(n=(90, 90), pattern="plain", cover=(0.84, 0.80), thick=(0.11, 0.10), crimp=0.05, slub=0.34,
                  slub_mm=(1.5, 9.0), wander=0.07, twist_deg=28, twist_mm=0.55, groove=0.08, fibre=0.07, hair=700,
                  hair_mm=2.5, hair_d=0.03, rough=0.80, flat=0.55),
    "burlap": dict(n=(48, 48), pattern="plain", cover=(0.64, 0.60), thick=(0.42, 0.40), crimp=0.26, slub=0.30,
                   slub_mm=(4.0, 25.0), wander=0.12, twist_deg=24, twist_mm=2.4, groove=0.20, fibre=0.10,
                   hair=4200, hair_mm=7.0, hair_d=0.05, rough=0.92, flat=0.5),
    "denim": dict(n=(140, 92), pattern="twill31", cover=(1.22, 0.74), thick=(0.14, 0.08), crimp=0.06, slub=0.16,
                  slub_mm=(2.0, 14.0), wander=0.04, twist_deg=24, twist_mm=0.45, groove=0.10, fibre=0.06, hair=400,
                  hair_mm=2.0, hair_d=0.025, rough=0.82, flat=0.55),
    "quilt": dict(n=(256, 256), pattern="plain", cover=(0.90, 0.88), thick=(0.07, 0.065), crimp=0.03, slub=0.08,
                  slub_mm=(1.0, 8.0), wander=0.03, twist_deg=30, twist_mm=0.30, groove=0.06, fibre=0.05, hair=260,
                  hair_mm=1.5, hair_d=0.02, rough=0.86, flat=0.6),
}


def woven(ctx, kind, print_mode=None):
    p = WOVEN[kind]
    r = ctx.r
    H, W = ctx.shape
    nx, ny = p["n"]
    h, k, tid = weave(ctx, nx, ny, p["pattern"], p["cover"], p["thick"], p["crimp"], p["slub"], p["slub_mm"],
                      p["wander"], p["twist_deg"], p["twist_mm"], p["groove"], p["fibre"], p["hair"], p["hair_mm"],
                      p["hair_d"], p["flat"])
    srcL = blur(ctx.src, max(2.0, 1.2 * W / nx))
    if kind == "denim":
        L = lum(srcL)
        indigo = srcL[L <= np.percentile(L, 35)].mean(0)
        TW = thread_table(nx, H, r, np.tile(indigo, (nx, 1)) * (1 + 0.05 * r.standard_normal((nx, 1))), 0.07,
                          (10, 300), streak=0.22)
        # C2b: the undyed weft is dulled and stained by the warp's indigo (few, soft weft specks)
        ecru = 0.62 * np.array([0.40, 0.41, 0.42], F) + 0.38 * indigo
        TF = thread_table(ny, W, r, np.tile(ecru, (ny, 1)), 0.04, (20, 300))
        alb = weave_colour(ctx, k, tid, TW, TF, indigo * 1.5, indigo * 0.8)
        # ring-dyed warp: indigo only in the yarn's skin; wear on the twill ridges (float crowns) opens the pale core
        lo = blur(h, 0.9 * W / nx)
        hc = h - lo
        crown = np.clip(hc / max(1e-6, float(np.percentile(hc[k == 0], 97))), 0, 1)
        fade = np.clip(0.55 + 0.45 * noise(ctx.shape, r, 4 / ctx.px, 30 / ctx.px, 1.3), 0, 1)
        wear = (k == 0) * crown ** 1.6 * fade
        core = np.clip(indigo * 0.35 + np.array([0.42, 0.47, 0.55], F), 0, 1)
        alb = alb * (1 - 0.7 * wear[..., None]) + core * (0.7 * wear[..., None])
    elif print_mode == "gingham":
        L = lum(srcL)
        blue = srcL[L <= np.percentile(L, 20)].mean(0)
        white = srcL[L >= np.percentile(L, 85)].mean(0)
        band = 16
        bw = np.array([blue if (i // band) % 2 == 0 else white for i in range(nx)], F)
        bf = np.array([blue if (j // band) % 2 == 0 else white for j in range(ny)], F)
        TW = thread_table(nx, H, r, bw * (1 + 0.03 * r.standard_normal((nx, 1))), 0.04)
        TF = thread_table(ny, W, r, bf * (1 + 0.03 * r.standard_normal((ny, 1))), 0.04)
        alb = weave_colour(ctx, k, tid, TW, TF, white, 0.5 * (blue + white))
    elif print_mode == "print":
        one = np.ones((max(nx, ny), 3), F)
        TW = thread_table(nx, H, r, one[:nx] * (1 + 0.035 * r.standard_normal((nx, 1))), 0.04)
        TF = thread_table(ny, W, r, one[:ny] * (1 + 0.035 * r.standard_normal((ny, 1))), 0.04)
        mult = weave_colour(ctx, k, tid, TW, TF, np.array([1.08, 1.08, 1.08], F), np.array([0.97, 0.97, 0.97], F))
        alb = blur(ctx.src, 0.6) * mult
    else:
        TW = thread_table(nx, H, r, per_thread(nx, r, srcL, False, 0.06), 0.07, (8, 200))
        TF = thread_table(ny, W, r, per_thread(ny, r, srcL, True, 0.06), 0.07, (8, 200))
        hair_c = np.clip(srcL.mean((0, 1)) * 1.12, 0, 1)
        alb = weave_colour(ctx, k, tid, TW, TF, hair_c, srcL.mean((0, 1)) * 0.85)
    rough = p["rough"] + 0.03 * noise(ctx.shape, r, 2, 40) - 0.04 * (k == 3)
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=1.2 * max(p["thick"]) + 0.2)


# ------------------------------------------------------------------ distance tools (lace)
def dist_in(mask, rmax):
    """octagonal (alternating 4/8-neighbour erosion) distance inside a boolean mask, px, capped at rmax"""
    d = np.zeros(mask.shape, F)
    cur = mask.copy()
    for k in range(int(rmax)):
        d += cur
        nb = cur & np.roll(cur, 1, 0) & np.roll(cur, -1, 0) & np.roll(cur, 1, 1) & np.roll(cur, -1, 1)
        if k % 2 == 1:
            nb &= (np.roll(cur, (1, 1), (0, 1)) & np.roll(cur, (1, -1), (0, 1)) & np.roll(cur, (-1, 1), (0, 1))
                   & np.roll(cur, (-1, -1), (0, 1)))
        cur = nb
        if not cur.any():
            break
    return d


def maxfilter(a, it):
    for _ in range(it):
        a = np.maximum.reduce([a, np.roll(a, 1, 0), np.roll(a, -1, 0), np.roll(a, 1, 1), np.roll(a, -1, 1)])
    return a


def otsu(L):
    hist, edges = np.histogram(L, 256, (0, 1))
    w = np.cumsum(hist)
    mu = np.cumsum(hist * edges[:-1])
    tot = w[-1]
    mt = mu[-1]
    w1 = tot - w
    var = np.where((w > 0) & (w1 > 0), (mt * w / tot - mu) ** 2 / np.maximum(w * w1, 1), 0)
    return float(edges[int(np.argmax(var))])


def lace(ctx):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    L = lum(blur(ctx.raw, 0.8))
    m = L > otsu(L)
    cap = 48
    sdf = dist_in(m, cap) - dist_in(~m, cap)
    ro = np.roll(sdf, (H // 2, W // 2), (0, 1))
    w = np.minimum(window1(H, 0.2)[:, None], window1(W, 0.2)[None, :])
    sdf = sdf * w + ro * (1 - w)
    alpha = smoothstep(-0.9, 0.9, sdf)
    m2 = sdf > 0
    d = dist_in(m2, 40)
    Rl = np.maximum(maxfilter(d, 10), 1.0)
    q = np.clip(d / Rl, 0, 1)
    tw = noise(ctx.shape, r, 1.5, 0.4 / px, 0.3)
    h = (Rl * px) * np.sqrt(q * (2 - q)) * (1 + 0.10 * tw) * m2
    ivory = ctx.raw[m].mean(0) if m.any() else np.array([0.8, 0.78, 0.72], F)
    ivory = np.clip(ivory * (0.80 / max(1e-3, float(lum(ivory[None, :])[0]))), 0, 0.9)
    alb = ivory[None, None, :] * (0.95 + 0.04 * noise(ctx.shape, r, 3, 60)[..., None] + 0.03 * tw[..., None])
    rough = 0.85 + 0.03 * tw
    return dict(alb=fit_albedo(alb), alpha=alpha, h=h, rough=rough, metal=0, ao_mm=0.5, alpha_mode="cutout")


# ------------------------------------------------------------------ knit, wound yarn, thread
def _ply(phi, plies_mod=0.20, sharp=0.6):
    return (1 - plies_mod) + plies_mod * np.power(np.abs(np.sin(phi * 0.5)), sharp)


def knit(ctx, cols=18, rows=24, yarn=0.46, plies=4, ply_deg=35.0):
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    sw, rh = W / cols, H / rows
    R = 0.5 * yarn * sw
    Rmm = R * px
    jit = r.normal(0, 1, (rows, cols, 6)).astype(F)
    c0 = np.floor(X / sw).astype(np.int64)
    r0 = np.floor(Y / rh).astype(np.int64)
    best = np.full(ctx.shape, -1e9, F)
    bid = np.zeros(ctx.shape, np.int32)
    bph = np.zeros(ctx.shape, F)
    fib = noise(ctx.shape, r, 1.5, R * 0.6, 0.4)
    lam = 1.15 * R
    tpd = math.tan(math.radians(ply_deg))
    ts = np.linspace(0, 1, 18, dtype=F)
    for dr in (-1, 0, 1):
        for dc in (-1, 0, 1):
            cc, rr = c0 + dc, r0 + dr
            J = jit[rr % rows, cc % cols]
            cx = (cc + 0.5) * sw + 0.04 * sw * J[..., 0]
            yt = rr * rh + 0.04 * rh * J[..., 1]
            yb = yt + rh
            for side in (-1.0, 1.0):
                p0 = (cx + side * 0.05 * sw, yb + 0.32 * rh)
                p1 = (cx + side * (0.30 + 0.03 * J[..., 2]) * sw, yb - 0.45 * rh)
                p2 = (cx + side * (0.43 + 0.02 * J[..., 3]) * sw, yt - 0.30 * rh)
                dmin = np.full(ctx.shape, np.inf, F)
                tmin = np.zeros(ctx.shape, F)
                for t in ts:
                    bx = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0]
                    by = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1]
                    d2 = (X - bx) ** 2 + (Y - by) ** 2
                    b = d2 < dmin
                    dmin = np.where(b, d2, dmin)
                    tmin = np.where(b, t, tmin)
                t = tmin
                ax, ay = p1[0] - p0[0], p1[1] - p0[1]
                bx2, by2 = p2[0] - p1[0], p2[1] - p1[1]
                for _ in range(2):
                    Bx = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0]
                    By = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1]
                    dBx = 2 * (1 - t) * ax + 2 * t * bx2
                    dBy = 2 * (1 - t) * ay + 2 * t * by2
                    ddx, ddy = 2 * (bx2 - ax), 2 * (by2 - ay)
                    f = (Bx - X) * dBx + (By - Y) * dBy
                    fp = dBx * dBx + dBy * dBy + (Bx - X) * ddx + (By - Y) * ddy
                    t = np.clip(t - f / np.where(np.abs(fp) < 1e-6, 1e-6, fp), 0, 1)
                Bx = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t * t * p2[0]
                By = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t * t * p2[1]
                dBx = 2 * (1 - t) * ax + 2 * t * bx2
                dBy = 2 * (1 - t) * ay + 2 * t * by2
                ln = np.sqrt(dBx * dBx + dBy * dBy) + 1e-6
                ex, ey = X - Bx, Y - By
                d = np.sqrt(ex * ex + ey * ey)
                a = (dBx * ey - dBy * ex) / ln
                s = t * np.sqrt((p2[0] - p0[0]) ** 2 + (p2[1] - p0[1]) ** 2) * 1.08
                Rj = R * (1 + 0.04 * J[..., 4])
                prof = np.sqrt(np.clip(1 - (d / Rj) ** 2, 0, 1))
                phi = 2 * np.pi * (s + side * a * tpd) / lam
                z = Rmm * (0.55 * np.power(np.sin(np.pi * t), 0.7) - 0.35) + 0.05 * Rmm * J[..., 5]
                surf = z + Rmm * prof * _ply(phi) + 0.03 * Rmm * fib * prof
                win = (d < Rj) & (surf > best)
                best = np.where(win, surf, best)
                bid = np.where(win, ((rr % rows) * cols + (cc % cols)) * 2 + (side > 0), bid)
                bph = np.where(win, phi, bph)
    back = best < -0.9e9
    best = np.where(back, -0.6 * Rmm, best)
    srcL = blur(ctx.src, 0.8 * sw)
    st = bid // 2
    cy = (st // cols + 0.5) * rh
    cxx = (st % cols + 0.5) * sw
    sj = (1 + 0.05 * r.standard_normal(rows * cols)).astype(F)
    base = sample_px(srcL, cxx.astype(F), cy.astype(F)) * sj[st][..., None]
    ply_i = np.floor(bph / (2 * np.pi)).astype(np.int64) % plies
    tones = (1 + 0.07 * r.standard_normal(plies)).astype(F)
    alb = base * tones[ply_i][..., None] * (1 + 0.04 * fib[..., None])
    alb = np.where(back[..., None], srcL * 0.9, alb)
    hb = best.copy()
    nh = 900
    mm = max(4, int(2 * 3.0 / px / 0.7))
    x0, y0 = r.uniform(0, W, nh), r.uniform(0, H, nh)
    x, y, _ = walk(r, nh, mm, np.minimum(3.0 / px * np.exp(r.normal(0, 0.4, nh)) / mm, 1.0), x0, y0,
                   r.uniform(0, 2 * np.pi, nh), 0.05, 0.2, 12)
    z = sample_px(blur(best, 0.8 / px), x, y) + 0.12 * Rmm
    Ib = np.zeros(ctx.shape, np.int32)
    splat_max(hb, Ib, x, y, z, 0.7, 0.006, 1)
    alb = np.where((Ib > 0)[..., None], np.clip(base * 1.06, 0, 1), alb)
    rough = 0.94 + 0.02 * fib
    return dict(alb=fit_albedo(alb), alpha=None, h=hb, rough=rough, metal=0, ao_mm=0.6 * Rmm + 0.3)


def wound(ctx, n, plies, ply_deg, cover=1.04, wander=0.05, rough=0.9, cross=0, ply_mod=0.2):
    """parallel wound strands along x (yarn wrapped on a post, thread on a spool), plied, with crossing strands"""
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    xi = X.astype(np.int64)
    p = H / n
    R = 0.5 * cover * p
    Rmm = R * px
    WY = noise1(n, W, r, W / 8, W / 1.5) * wander * p
    RS = np.exp(0.06 * noise1(n, W, r, W / 20, W / 3))
    lam = _period(W, 1.15 * R)
    tpd = math.tan(math.radians(ply_deg))
    fib = noise(ctx.shape, r, 1.5, R * 0.5, 0.4, stretch=3.0, angle=0.0)
    best = np.full(ctx.shape, -1e9, F)
    sid = np.zeros(ctx.shape, np.int32)
    bph = np.zeros(ctx.shape, F)
    j0 = np.floor(Y / p).astype(np.int64)
    for dj in (-1, 0, 1):
        j = (j0 + dj) % n
        a = wrapd(Y - ((j0 + dj + 0.5) * p + WY[j, xi]), H)
        Rj = R * RS[j, xi]
        prof = np.sqrt(np.clip(1 - (a / Rj) ** 2, 0, 1))
        phi = 2 * np.pi * (X + a * tpd) / lam
        surf = Rmm * RS[j, xi] * prof * _ply(phi, ply_mod) + 0.03 * Rmm * fib * prof
        win = (np.abs(a) < Rj) & (surf > best)
        best = np.where(win, surf, best)
        sid = np.where(win, j, sid)
        bph = np.where(win, phi, bph)
    best = np.where(best < -0.9e9, -0.5 * Rmm, best)
    srcL = blur(ctx.src, 2.5 * p)
    base = per_thread(n, r, srcL, True, 0.05)
    tones = (1 + 0.06 * r.standard_normal(plies)).astype(F)
    ply_i = np.floor(bph / (2 * np.pi)).astype(np.int64) % plies
    alb = base[sid] * tones[ply_i][..., None] * (1 + 0.03 * fib[..., None])
    if cross:
        Ib = np.zeros(ctx.shape, np.int32)
        for c in range(cross):
            x0 = r.uniform(0, W)
            y0 = r.uniform(0, H)
            sl = r.uniform(-0.09, 0.09)
            ln = r.uniform(0.35, 0.7) * W
            tt = np.arange(0, ln, 0.6)
            xs = x0 + tt
            ys = y0 + sl * tt + 0.3 * p * np.sin(tt / ln * np.pi)
            z = Rmm * (1.1 + 0.6 * np.sin(np.pi * tt / ln)) - 0.6 * Rmm
            splat_max(best, Ib, xs, ys, z, R * 0.95, Rmm, c + 1)
        col = np.clip(base.mean(0) * (1 + 0.05 * r.standard_normal(3)), 0, 1)
        alb = np.where((Ib > 0)[..., None], col, alb)
    return dict(alb=fit_albedo(alb), alpha=None, h=best, rough=rough + 0.02 * fib, metal=0, ao_mm=0.8 * Rmm + 0.1)
