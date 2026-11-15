//! see/signal.rs: time signals from the masks. Motion energy E(t); a height-normalised shape descriptor per frame;
//! the self-similarity period (mean descriptor distance per lag, the fundamental preferred over its multiples);
//! the PDM period with its theta (Stellingwerf 1978) on the TRUE frame times; and the fold onto phase bins.
use super::frames::Frames;
use super::mask::Masks;

/// Root-relative frame: ground line, figure height, and the root x per frame (a linear fit of the centroid over
/// time, so in-cycle surge and bob survive while travel is removed).
#[derive(Clone, Debug)]
pub struct Norm { pub ground: f64, pub height: f64, pub cx: Vec<f64>, pub vx_px_s: f64 }

pub fn norm(ms: &Masks, t_s: &[f64]) -> Norm {
    let n = ms.m.len();
    let mut hts: Vec<f64> = (0..n).filter(|&f| ms.area[f] > 0).map(|f| (ms.bbox[f][3] - ms.bbox[f][1]) as f64).collect();
    let mut bot: Vec<f64> = (0..n).filter(|&f| ms.area[f] > 0).map(|f| ms.bbox[f][3] as f64).collect();
    hts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    bot.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let height = hts.get(hts.len() / 2).copied().unwrap_or(1.0).max(1.0);
    let ground = bot.get(bot.len() * 3 / 4).copied().unwrap_or(ms.h as f64);
    let c: Vec<f64> = (0..n).map(|f| ms.centroid(f).0).collect();
    let (tm, cm) = (t_s.iter().sum::<f64>() / n as f64, c.iter().sum::<f64>() / n as f64);
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for f in 0..n { sxy += (t_s[f] - tm) * (c[f] - cm); sxx += (t_s[f] - tm) * (t_s[f] - tm); }
    let vx = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    let lin: Vec<f64> = (0..n).map(|f| cm + vx * (t_s[f] - tm)).collect();
    let mut res: Vec<f64> = (0..n).map(|f| (c[f] - lin[f]).abs()).collect();
    res.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let cx = if res[n / 2] > 0.06 * height { c } else { lin };
    Norm { ground, height, cx, vx_px_s: vx }
}

/// Occupancy of frame f on a gw x gh grid over [cx - 0.6H, cx + 0.6H] x [ground - 1.15H, ground + 0.05H].
pub fn grid(ms: &Masks, nm: &Norm, f: usize, gw: usize, gh: usize) -> Vec<f32> {
    let mut g = vec![0f32; gw * gh];
    let (x0, y0) = (nm.cx[f] - 0.6 * nm.height, nm.ground - 1.15 * nm.height);
    let (sx, sy) = (gw as f64 / (1.2 * nm.height), gh as f64 / (1.2 * nm.height));
    let mut cnt = vec![0f32; gw * gh];
    let [bx0, by0, bx1, by1] = [0, 0, ms.w, ms.h];
    for y in by0..by1 {
        let gy = ((y as f64 + 0.5 - y0) * sy).floor();
        if gy < 0.0 || gy >= gh as f64 { continue; }
        for x in bx0..bx1 {
            let gx = ((x as f64 + 0.5 - x0) * sx).floor();
            if gx < 0.0 || gx >= gw as f64 { continue; }
            let i = gy as usize * gw + gx as usize;
            cnt[i] += 1.0;
            if ms.at(f, x, y) { g[i] += 1.0; }
        }
    }
    for i in 0..g.len() { if cnt[i] > 0.0 { g[i] /= cnt[i]; } }
    g
}

/// Mean colour (0..1) of the figure's pixels per grid cell, times occupancy: tells near leg from far leg.
pub fn colour_grid(fr: &Frames, ms: &Masks, nm: &Norm, f: usize, gw: usize, gh: usize) -> Vec<f32> {
    let mut g = vec![0f32; gw * gh * 3];
    let mut cnt = vec![0f32; gw * gh];
    let (x0, y0) = (nm.cx[f] - 0.6 * nm.height, nm.ground - 1.15 * nm.height);
    let s = gw as f64 / (1.2 * nm.height);
    for y in 0..ms.h { for x in 0..ms.w {
        let (gx, gy) = (((x as f64 + 0.5 - x0) * s).floor(), ((y as f64 + 0.5 - y0) * s).floor());
        if gx < 0.0 || gy < 0.0 || gx >= gw as f64 || gy >= gh as f64 { continue; }
        let i = gy as usize * gw + gx as usize;
        cnt[i] += 1.0;
        if ms.at(f, x, y) { let p = fr.px(f, x, y); for c in 0..3 { g[i * 3 + c] += p[c] as f32 / 255.0; } }
    } }
    for i in 0..cnt.len() { if cnt[i] > 0.0 { for c in 0..3 { g[i * 3 + c] /= cnt[i]; } } }
    g
}

/// E(t): changed mask pixels between consecutive frames over the mean area (E[0] = E[1]).
pub fn energy(ms: &Masks) -> Vec<f64> {
    let n = ms.m.len();
    let am = (ms.area.iter().sum::<usize>() as f64 / n.max(1) as f64).max(1.0);
    let mut e: Vec<f64> = (1..n).map(|f| ms.m[f].iter().zip(&ms.m[f - 1]).filter(|(a, b)| a != b).count() as f64 / am).collect();
    if !e.is_empty() { e.insert(0, e[0]); }
    e
}

fn d2(a: &[f32], b: &[f32]) -> f64 { a.iter().zip(b).map(|(x, y)| ((x - y) * (x - y)) as f64).sum() }

/// Self-similarity: cost(L) = mean_i |f_i - f_{i+L}|^2 for lags in [lmin, lmax] frames. Returns the refined lag of
/// the first local minimum within 15% of the best (the fundamental, not a multiple) and the curve.
pub fn ss_period(feats: &[Vec<f32>], lmin: usize, lmax: usize) -> (f64, Vec<f64>) {
    let n = feats.len();
    let lmax = lmax.min(n.saturating_sub(3)).max(lmin + 2);
    let cost: Vec<f64> = (0..=lmax).map(|l| {
        if l < lmin || l >= n { return f64::NAN; }
        (0..n - l).map(|i| d2(&feats[i], &feats[i + l])).sum::<f64>() / (n - l) as f64
    }).collect();
    let best = cost.iter().filter(|c| c.is_finite()).fold(f64::MAX, |a, &b| a.min(b));
    let mut pick = lmin;
    for l in lmin..=lmax {
        let c = cost[l];
        if !c.is_finite() { continue; }
        let left = if l > lmin { cost[l - 1] } else { f64::MAX };
        let right = if l < lmax { cost[l + 1] } else { f64::MAX };
        if c <= left && c <= right && c <= 1.15 * best { pick = l; break; }
    }
    let mut lag = pick as f64;
    if pick > lmin && pick < lmax {
        let (a, b, c) = (cost[pick - 1], cost[pick], cost[pick + 1]);
        let den = a - 2.0 * b + c;
        if den > 1e-12 { lag += (0.5 * (a - c) / den).clamp(-0.5, 0.5); }
    }
    (lag, cost)
}

/// PDM theta for one trial period on the true times (nb bins): within-bin variance over total variance.
pub fn pdm_theta(feats: &[Vec<f32>], t_s: &[f64], period: f64, nb: usize) -> f64 {
    let n = feats.len();
    let k = feats[0].len();
    let mut mean = vec![0f64; k];
    for f in feats { for j in 0..k { mean[j] += f[j] as f64 / n as f64; } }
    let tot: f64 = feats.iter().map(|f| (0..k).map(|j| (f[j] as f64 - mean[j]).powi(2)).sum::<f64>()).sum::<f64>() / (n - 1).max(1) as f64;
    let bins = fold(t_s, period, 0.0, nb);
    let (mut within, mut dof) = (0.0, 0isize);
    for b in &bins {
        if b.len() < 2 { continue; }
        let mut bm = vec![0f64; k];
        for &i in b { for j in 0..k { bm[j] += feats[i][j] as f64 / b.len() as f64; } }
        within += b.iter().map(|&i| (0..k).map(|j| (feats[i][j] as f64 - bm[j]).powi(2)).sum::<f64>()).sum::<f64>();
        dof += b.len() as isize - 1;
    }
    if dof <= 0 || tot <= 0.0 { return 1.0; }
    (within / dof as f64) / tot
}

/// PDM search over [lo, hi] seconds (steps of 0.1%): the best period and its theta.
pub fn pdm(feats: &[Vec<f32>], t_s: &[f64], lo: f64, hi: f64, nb: usize) -> (f64, f64) {
    let mut best = (lo, f64::MAX);
    let mut p = lo;
    while p <= hi {
        let th = pdm_theta(feats, t_s, p, nb);
        if th < best.1 { best = (p, th); }
        p *= 1.001;
    }
    best
}

pub fn phase(t: f64, period: f64, t0: f64) -> f64 { ((t - t0) / period).rem_euclid(1.0) }

/// Frame indices per phase bin (bin b covers [b/nb, (b+1)/nb)).
pub fn fold(t_s: &[f64], period: f64, t0: f64, nb: usize) -> Vec<Vec<usize>> {
    let mut bins = vec![vec![]; nb];
    for (i, &t) in t_s.iter().enumerate() { bins[((phase(t, period, t0) * nb as f64) as usize).min(nb - 1)].push(i); }
    bins
}

/// Mean occupancy grid per phase bin (empty bins borrow the nearest filled one).
pub fn fold_grids(grids: &[Vec<f32>], bins: &[Vec<usize>]) -> Vec<Vec<f32>> {
    let k = grids[0].len();
    let mut out: Vec<Option<Vec<f32>>> = bins.iter().map(|b| {
        if b.is_empty() { return None; }
        let mut m = vec![0f32; k];
        for &i in b { for j in 0..k { m[j] += grids[i][j] / b.len() as f32; } }
        Some(m)
    }).collect();
    let nb = out.len();
    for b in 0..nb {
        if out[b].is_some() { continue; }
        for d in 1..nb { let c = (b + d) % nb; if let Some(m) = out[c].clone() { out[b] = Some(m); break; } }
    }
    out.into_iter().map(|m| m.unwrap_or_else(|| vec![0.0; k])).collect()
}

/// IoU of two occupancy grids binarised at 0.5.
pub fn iou(a: &[f32], b: &[f32]) -> f64 {
    let (mut i, mut u) = (0usize, 0usize);
    for (x, y) in a.iter().zip(b) { let (p, q) = (*x >= 0.5, *y >= 0.5); if p && q { i += 1; } if p || q { u += 1; } }
    if u == 0 { 1.0 } else { i as f64 / u as f64 }
}
