"""C2 craft texture generators, paper and board: fibre-mat papers (kraft liner with flute show-through, grey
chipboard, cartridge, cold-press watercolour, newsprint, translucent tissue and washi), the corrugated flute edge
strip (liners, fluted medium, glue fillets, flute tunnels), printed box board (print-only, hand-tuned height) and
papier-mache (stacked torn strips with fibrous fringes and paste)."""
import math
import numpy as np
from lib import F, blur, noise, noise1, smoothstep, wrapd, grid, sample_px, deposit, lum, fit_albedo
from sets_fabric import mat, src_colour, pits

PAPER = {
    "kraft": dict(Lf=2.8, d=0.035, cover=5.0, curl=0.012, form=0.45, relief=0.30, shives=320, flecks=0,
                  tooth=0.0, tooth_d=0.2, flute=6, flute_amp=0.030, rough=0.76, alpha=0.0),
    "chip": dict(Lf=0.9, d=0.030, cover=6.0, curl=0.030, form=0.35, relief=0.35, shives=900, flecks=2600,
                 tooth=0.006, tooth_d=0.15, flute=0, flute_amp=0.0, rough=0.82, alpha=0.0),
    "cartridge": dict(Lf=1.4, d=0.022, cover=5.0, curl=0.020, form=0.30, relief=0.22, shives=40, flecks=0,
                      tooth=0.014, tooth_d=0.18, flute=0, flute_amp=0.0, rough=0.84, alpha=0.0),
    "watercolour": dict(Lf=2.5, d=0.018, cover=5.0, curl=0.030, form=0.25, relief=0.25, shives=0, flecks=0,
                        tooth=0.075, tooth_d=0.28, flute=0, flute_amp=0.0, rough=0.90, alpha=0.0),
    "newsprint": dict(Lf=1.2, d=0.030, cover=4.0, curl=0.030, form=0.50, relief=0.45, shives=1400, flecks=0,
                      tooth=0.0, tooth_d=0.2, flute=0, flute_amp=0.0, rough=0.86, alpha=0.0),
    "tissue": dict(Lf=1.6, d=0.020, cover=1.1, curl=0.020, form=0.60, relief=0.8, shives=0, flecks=0,
                   tooth=0.0, tooth_d=0.2, flute=0, flute_amp=0.0, rough=0.80, alpha=0.7),
    "washi": dict(Lf=9.0, d=0.032, cover=1.2, curl=0.008, form=0.70, relief=0.8, shives=0, flecks=0,
                  tooth=0.0, tooth_d=0.2, flute=0, flute_amp=0.0, rough=0.75, alpha=0.9),
}


# C2b: hero-density fibres plus the sheet's cockle (low waves) so cartridge, newsprint and tissue read up close
PAPER["cartridge"].update(d=0.032, relief=0.50, fjit=0.09, cockle=0.12, cockle_l=(6.0, 25.0))
PAPER["newsprint"].update(Lf=0.9, d=0.036, relief=0.65, shives=2200, fjit=0.09, cockle=0.15, cockle_l=(6.0, 30.0))
PAPER["tissue"].update(d=0.026, relief=0.9, fjit=0.08, cockle=0.08, cockle_l=(2.0, 10.0), crinkle=0.03)


def paper(ctx, kind):
    p = PAPER[kind]
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    area = (W * px) * (H * px)
    srcL = blur(ctx.src, 1.2)
    field = np.exp(p["form"] * noise(ctx.shape, r, 0.8 / px, 6 / px, 1.2))
    n = int(p["cover"] * area / (p["Lf"] * p["d"]))
    D, C, T = mat(ctx.shape, r, n, p["Lf"] / px, p["d"] / px, src_colour(srcL, p.get("fjit", 0.06), 0.04, 0.25), curl=p["curl"],
                  angle_field=np.zeros(ctx.shape, F), spread=1.25, field=field, beta_top=4.0)
    D = blur(D, max(0.0, 0.4 * p["d"] / px - 0.3))
    h = D * p["d"] * 0.5
    if kind == "washi":
        Dm, Cm, _ = mat(ctx.shape, r, int(2.2 * area / (0.8 * 0.012)), 0.8 / px, 0.012 / px,
                        src_colour(srcL, 0.04), curl=0.03, field=field, beta_top=0.0)
        h = h + Dm * 0.012 * 0.5
        wt = np.clip(T * 1.2, 0, 1)[..., None]
        C = np.where(T[..., None] > 1e-3, C * 1.04, Cm) * wt + Cm * (1 - wt)
        D = D + Dm
    lo = blur(h, 1.2 / px)
    h = lo + p["relief"] * (h - lo)
    if p.get("cockle"):
        ck = noise(ctx.shape, r, p["cockle_l"][0] / px, p["cockle_l"][1] / px, 2.0, stretch=1.5,
                   angle=float(r.uniform(0, np.pi)))
        h = h + p["cockle"] * ck
    if p.get("crinkle"):
        cr = noise(ctx.shape, r, 0.4 / px, 3.0 / px, 1.0, stretch=4.0, angle=float(r.uniform(0, np.pi)))
        h = h + p["crinkle"] * (1 - 2 * np.abs(np.tanh(cr)))
    alb = np.where(T[..., None] > 1e-3, C, srcL)
    if p["shives"]:
        ns = p["shives"]
        Ds, _, _ = mat(ctx.shape, r, ns, 0.9 / px, 0.06 / px, lambda a, b, rr: np.zeros((len(a), 3)),
                       curl=0.01, beta_top=0.0, len_sigma=0.5)
        k = np.clip(Ds * 1.2, 0, 1)[..., None]
        alb = alb * (1 - 0.55 * k)
        h = h + 0.5 * p["relief"] * Ds * 0.03
    if p["flecks"]:
        nf = p["flecks"]
        cols = np.array([[0.05, 0.05, 0.06], [0.10, 0.13, 0.25], [0.30, 0.08, 0.06], [0.70, 0.70, 0.66],
                         [0.18, 0.16, 0.12]], F)
        pick = r.integers(0, len(cols), nf)
        for ci in range(len(cols)):
            sel = pick == ci
            m = blur(deposit(ctx.shape, r.uniform(0, W, sel.sum()), r.uniform(0, H, sel.sum()),
                             np.ones(sel.sum())), 0.045 / px) * (2 * math.pi * (0.045 / px) ** 2)
            m = np.clip(m * 1.5, 0, 1)[..., None]
            alb = alb * (1 - m) + cols[ci] * m
    if p["tooth"]:
        Dt, _, _ = mat(ctx.shape, r, int(2.0 * area / (3.0 * p["tooth_d"])), 3.0 / px, p["tooth_d"] / px,
                       lambda a, b, rr: np.zeros((len(a), 3)), curl=0.06, crimp=0.2, crimp_lam=30, beta_top=0.0)
        t = blur(Dt, 0.4 * p["tooth_d"] / px)
        t = (t - t.mean()) / max(1e-6, t.std())
        h = h - p["tooth"] * t
    if p["flute"]:
        X, _ = grid(ctx.shape)
        ph = noise1(1, H, r, H / 3, H)[0][:, None] * 0.03
        u = X / W * p["flute"] + ph
        h = h + p["flute_amp"] * np.cos(np.pi * u) ** 2
    alpha = None
    mode = "opaque"
    if p["alpha"]:
        alpha = np.clip(1 - np.exp(-p["alpha"] * D), 0.08, 1.0)
        mode = "blend"
    rough = p["rough"] + 0.02 * noise(ctx.shape, r, 3, 80)
    return dict(alb=fit_albedo(alb), alpha=alpha, h=h, rough=rough, metal=0, ao_mm=0.25 + 4 * p["tooth"],
                alpha_mode=mode)


def corrugated_edge(ctx):
    """the cut edge of single-wall C-flute board, seen straight on: u along the edge (6 flutes per 50 mm),
    v across the 4 mm board: top liner, sinusoid medium with glue fillets at its tips, bottom liner"""
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    Hmm = H * px
    tl, tm = 0.28, 0.20
    A = 0.5 * (Hmm - 2 * tl - tm)
    pitch_px = W / 6.0
    ph = 0.05 * noise1(1, W, r, W / 3, W)[0][None, :]
    k = 2 * np.pi / pitch_px
    yc = 0.5 * H + (A / px) * np.cos(k * X + ph * 2 * np.pi)
    slope = (A / px) * k
    dist_med = np.abs(Y - yc) / np.sqrt(1 + (slope * np.sin(k * X + ph * 2 * np.pi)) ** 2) * px
    top = Y * px < tl
    bot = (H - 1 - Y) * px < tl
    med = dist_med < 0.5 * tm
    near_top = np.cos(k * X + ph * 2 * np.pi) < 0
    gap_to_liner = np.where(near_top, (yc - 0.5 * tm / px) * px - tl, (H - (yc + 0.5 * tm / px)) * px - tl)
    glue = (~top) & (~bot) & (~med) & (gap_to_liner < 0.22) & (np.minimum(Y * px - tl, (H - Y) * px - tl) < 0.22) \
        & (dist_med < 0.55)
    solid = top | bot | med | glue
    wall = np.minimum(np.minimum(np.abs(Y * px - tl), np.abs((H - Y) * px - tl)), np.abs(dist_med - 0.5 * tm))
    tunnel = -np.minimum(2.2, 1.6 * np.sqrt(np.maximum(wall, 0) * 1.2))
    fibre = noise(ctx.shape, r, 1.2, 0.25 / px, 0.5, stretch=4.0, angle=0.0)
    crush = noise(ctx.shape, r, 3, 1.5 / px, 1.0)
    h = np.where(solid, 0.012 * fibre + 0.02 * crush, tunnel)
    fe = pits(ctx.shape, r, 1800, 0.012 / px)
    h = h + np.where(solid, 0.02 * np.clip(fe, 0, 1), 0)
    base = blur(ctx.src, 4.0).mean((0, 1))
    liner_c = base * 0.86
    med_c = np.clip(base * 0.92 + 0.03, 0, 1)
    glue_c = base * 0.72
    alb = np.where(top[..., None] | bot[..., None], liner_c, np.where(med[..., None], med_c,
                   np.where(glue[..., None], glue_c, med_c * 0.9)))
    alb = alb * (1 + 0.05 * fibre[..., None] + 0.03 * crush[..., None])
    rough = np.where(glue, 0.6, 0.86) + 0.02 * fibre
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=1.2)


def boxboard(ctx):
    """printed packaging board: the print is the source; height is hand tuned (ink film over a clay-coated board)"""
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    prt = blur(ctx.src, 0.5)
    area = (W * px) * (H * px)
    D, _, _ = mat(ctx.shape, r, int(3.0 * area / (1.5 * 0.03)), 1.5 / px, 0.03 / px,
                  lambda a, b, rr: np.zeros((len(a), 3)), curl=0.02, beta_top=0.0)
    fib = blur(D, 0.8)
    fib = (fib - fib.mean()) / max(1e-6, fib.std())
    ink = 1 - lum(prt) / max(1e-3, float(lum(prt).max()))
    h = 0.0035 * ink + 0.0025 * fib + 0.004 * noise(ctx.shape, r, 0.5 / px, 6 / px, 1.0)
    alb = prt * (1 + 0.015 * fib[..., None])
    rough = 0.50 - 0.08 * ink + 0.02 * fib
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=0.2)


def papier_mache(ctx, K=30):
    """papier-mache (C2b): torn strips of plain papers pasted in overlapping layers over a lumpy body. Every strip
    edge is a real tear: a continuous meandering line (1-D noise along each edge, never gravel), a feathered fringe
    0.25-0.6 mm wide where the sheet thins into loose fibre ends combed outward (a tooth per ~0.09 mm, each its own
    reach and lean), lighter where thinned; strips 0.07-0.1 mm thick with paste wrinkles; the paste film softens steps"""
    H, W = ctx.shape
    px, r = ctx.px, ctx.r
    X, Y = grid(ctx.shape)
    Wmm, Hmm = W * px, H * px
    Xm, Ym = X * px, Y * px
    srcL = blur(ctx.src, 2.0 / px)
    area = Wmm * Hmm
    Df, _, _ = mat(ctx.shape, r, int(2.0 * area / (1.2 * 0.035)), 1.2 / px, 0.035 / px,
                   lambda a, b, rr: np.zeros((len(a), 3)), curl=0.03, beta_top=0.0)
    fib = np.clip(blur(Df, 0.6) / max(1e-6, float(np.percentile(Df, 99))), 0, 1)
    h = 0.12 * noise(ctx.shape, r, 6 / px, 40 / px, 1.4)
    top = np.full(ctx.shape, -1, np.int32)
    thin = np.zeros(ctx.shape, F)
    layers = np.zeros(ctx.shape, F)
    cols = np.clip(sample_px(srcL, r.uniform(0, W, K).astype(F), r.uniform(0, H, K).astype(F))
                   * (1 + 0.05 * r.standard_normal((K, 1))), 0, 1)
    STEP, NT, TT = 0.2, 1024, 8192
    idx = np.arange(NT)

    def look(T, row, s):
        return np.interp(s / STEP, idx, T[row], period=NT)
    for k in range(K):
        cx, cy = r.uniform(0, Wmm), r.uniform(0, Hmm)
        th = r.uniform(0, np.pi)
        a, b = r.uniform(7.0, 12.0), r.uniform(18.0, 36.0)
        t = r.uniform(0.07, 0.10)
        e = 0.6 * noise1(4, NT, r, 1.5 / STEP, 12 / STEP) + 0.12 * noise1(4, NT, r, 0.3 / STEP, 1.2 / STEP)
        wfn = 0.42 + 0.15 * noise1(4, NT, r, 1.0 / STEP, 8 / STEP)
        tl = r.uniform(0.1, 1.0, TT) ** 0.6
        tw = r.uniform(0.22, 0.42, TT)
        lean = r.uniform(-0.6, 0.6)
        wr = noise1(1, 128, r, 6, 40)[0]
        dx, dy = wrapd(Xm - cx, Wmm), wrapd(Ym - cy, Hmm)
        u = dx * math.cos(th) + dy * math.sin(th)
        v = -dx * math.sin(th) + dy * math.cos(th)
        dv = np.abs(v) - a - np.where(v >= 0, look(e, 0, u), look(e, 1, u))
        du = np.abs(u) - b - np.where(u >= 0, look(e, 2, v), look(e, 3, v))
        sdf = np.maximum(du, dv)
        if sdf.min() > 1.0:
            continue
        lg = dv >= du
        s = np.where(lg, u + np.where(v >= 0, 0.0, 300.0), v + np.where(u >= 0, 600.0, 900.0))
        wf = np.clip(np.where(lg, np.where(v >= 0, look(wfn, 0, u), look(wfn, 1, u)),
                              np.where(u >= 0, look(wfn, 2, v), look(wfn, 3, v))), 0.2, 0.7)
        q = (s + lean * np.maximum(sdf, 0)) / 0.09
        qi = np.floor(q).astype(np.int64) % TT
        qf = q - np.floor(q)
        f = np.clip(sdf / wf, 0, None)
        core = sdf < 0
        fr = (~core) & (f < tl[qi]) & (np.abs(qf - 0.5) < tw[qi])
        edge_t = np.clip(1 + sdf / 0.25, 0, 1)
        hs = np.where(core, t * (1 - 0.35 * edge_t), 0.0) + np.where(fr, t * 0.45 * (1 - f / np.maximum(tl[qi], 1e-3)), 0.0)
        wrinkle = 0.025 * np.interp((u % 25.6) / 0.2, np.arange(128), wr, period=128)
        h = h + hs + np.where(core, wrinkle, 0.0)
        layers += core
        thin = np.where(core, 0.5 * edge_t, np.where(fr, 0.5 + 0.5 * f, thin))
        top = np.where(core | fr, k, top)
    under = srcL.mean((0, 1)) * 0.88
    alb = np.where((top >= 0)[..., None], cols[np.maximum(top, 0)], under)
    alb = alb * (1 + 0.06 * (fib[..., None] - 0.5))
    alb = np.clip(alb * (1 + 0.16 * thin[..., None]), 0, 1)
    alb = alb * (1 - 0.03 * np.clip(layers - 1, 0, 5)[..., None])
    h = blur(h, 0.025 / px) + 0.006 * (fib - 0.5)
    rough = np.clip(0.86 - 0.04 * np.clip(layers - 1, 0, 4), 0.6, 0.9) + 0.02 * noise(ctx.shape, r, 3, 60)
    return dict(alb=fit_albedo(alb), alpha=None, h=h, rough=rough, metal=0, ao_mm=0.5)
