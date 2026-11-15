//! gait/graph.rs: the body facts the silhouette shows, normalised by height: bob (amplitude, phase, harmonic), lean,
//! arm-swing extremes, head stabilisation, body width; and the Hildebrand diagram.
use crate::animator::see::{mask::Masks, pack::Img, signal::{self, Norm}};

#[derive(Clone, Debug, Default)]
pub struct Shape { pub bob_h: f64, pub bob_phase: f64, pub bob_freq: f64, pub lean_deg: f64, pub arm_amp_h: f64,
    pub head_stab: f64, pub width_h: f64, pub head_w_h: f64, pub top: Vec<f64> }

/// Fourier coefficient k of a curve sampled at bin centres: (a, b) with y ~ a cos + b sin.
pub fn harm(y: &[f64], k: f64) -> (f64, f64) {
    let n = y.len() as f64;
    let tau = std::f64::consts::TAU;
    y.iter().enumerate().fold((0.0, 0.0), |s, (i, v)| { let p = (i as f64 + 0.5) / n; (s.0 + 2.0 * v * (tau * k * p).cos() / n, s.1 + 2.0 * v * (tau * k * p).sin() / n) })
}

/// Fold a per-frame value onto nb bins (empty bins borrow the next filled one).
pub fn fold_vals(v: &[f64], t: &[f64], period: f64, t0: f64, nb: usize) -> Vec<f64> {
    let bins = signal::fold(t, period, t0, nb);
    let mut out: Vec<f64> = bins.iter().map(|b| if b.is_empty() { f64::NAN } else { b.iter().map(|&i| v[i]).sum::<f64>() / b.len() as f64 }).collect();
    for i in 0..nb { if out[i].is_nan() { out[i] = (1..nb).map(|d| out[(i + d) % nb]).find(|x| !x.is_nan()).unwrap_or(0.0); } }
    out
}

/// Bob of a folded top-height curve: (peak-to-peak, phase of the dominant harmonic's crest, harmonic).
pub fn bob_of(top: &[f64]) -> (f64, f64, f64) {
    let m = top.iter().sum::<f64>() / top.len() as f64;
    let c: Vec<f64> = top.iter().map(|v| v - m).collect();
    let (k, (a, b)) = [1.0, 2.0, 3.0].iter().map(|&k| (k, harm(&c, k))).max_by(|x, y| (x.1.0.hypot(x.1.1)).partial_cmp(&(y.1.0.hypot(y.1.1))).unwrap()).unwrap();
    (top.iter().cloned().fold(f64::MIN, f64::max) - top.iter().cloned().fold(f64::MAX, f64::min), (b.atan2(a) / std::f64::consts::TAU).rem_euclid(1.0), k)
}

pub fn measure(ms: &Masks, nm: &Norm, t: &[f64], period: f64, t0: f64, nb: usize, dir: f64, frames: &[usize]) -> Shape {
    let h = nm.height;
    let tt: Vec<f64> = frames.iter().map(|&f| t[f]).collect();
    let top = fold_vals(&frames.iter().map(|&f| (nm.ground - ms.bbox[f][1] as f64) / h).collect::<Vec<_>>(), &tt, period, t0, nb);
    let (bob_h, bob_phase, bob_freq) = bob_of(&top);
    let band = |f: usize, lo: f64, hi: f64| -> Option<(f64, f64, f64)> {
        let (ya, yb) = ((nm.ground - hi * h).max(0.0) as usize, (nm.ground - lo * h).max(0.0) as usize);
        let (mut s, mut n, mut mn, mut mx) = (0.0, 0.0, f64::MAX, f64::MIN);
        for y in ya..yb.min(ms.h) { for x in 0..ms.w { if ms.at(f, x, y) { s += x as f64; n += 1.0; mn = mn.min(x as f64); mx = mx.max(x as f64); } } }
        if n > 0.0 { Some((s / n, mn, mx)) } else { None }
    };
    let leans: Vec<f64> = frames.iter().filter_map(|&f| {
        let (u, m) = (band(f, 0.75, 0.95)?, band(f, 0.45, 0.6)?);
        Some((dir * (u.0 - m.0)).atan2(0.3 * h).to_degrees())
    }).collect();
    let arm = fold_vals(&frames.iter().map(|&f| match (band(f, 0.45, 0.7), band(f, 0.72, 0.85)) {
        (Some(a), Some(c)) => if dir > 0.0 { (a.2 - c.0) / h } else { (c.0 - a.1) / h }, _ => 0.0 }).collect::<Vec<_>>(), &tt, period, t0, nb);
    let head_y: Vec<f64> = frames.iter().map(|&f| ms.bbox[f][1] as f64 / h).collect();
    let mid_y: Vec<f64> = frames.iter().map(|&f| ms.centroid(f).1 / h).collect();
    let sd = |v: &[f64]| { let m = v.iter().sum::<f64>() / v.len() as f64; (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64).sqrt() };
    let widths: Vec<f64> = frames.iter().map(|&f| (ms.bbox[f][2] - ms.bbox[f][0]) as f64 / h).collect();
    let hw: Vec<f64> = frames.iter().filter_map(|&f| band(f, 0.88, 1.0).map(|b| (b.2 - b.1) / h)).collect();
    Shape {
        bob_h, bob_phase, bob_freq,
        lean_deg: super::track::med(leans),
        arm_amp_h: arm.iter().cloned().fold(f64::MIN, f64::max) - arm.iter().cloned().fold(f64::MAX, f64::min),
        head_stab: 1.0 - (sd(&head_y) / sd(&mid_y).max(1e-9)).min(2.0) / 2.0,
        width_h: super::track::med(widths), head_w_h: super::track::med(hw), top,
    }
}

/// Hildebrand diagram: one row per limb over two cycles; the program's stances (blue) under the input's (red).
pub fn hildebrand(names: &[String], prog: &[(f64, f64)], input: &[Vec<(f64, f64)>], w: usize, title: &str) -> Img {
    let rh = 14;
    let mut o = Img::new(w, 18 + rh * names.len().max(1) + 4, [22, 22, 26]);
    o.text(4, 3, 2, title, [220, 220, 220]);
    let x = |p: f64| 40.0 + p * (w as f64 - 44.0) / 2.0;
    for (i, nm) in names.iter().enumerate() {
        let y = (18 + i * rh) as i64;
        o.text(2, y + 2, 2, &nm.chars().take(4).collect::<String>(), [200, 200, 200]);
        for c in 0..3 {
            let off = c as f64 - 1.0;
            if let Some(&(ph, duty)) = prog.get(i) {
                let (a, b) = ((ph + off).max(0.0), (ph + off + duty).min(2.0));
                if b > a { o.rect(x(a) as i64, y + 1, (x(b) - x(a)).max(1.0) as i64, rh as i64 - 3, [90, 150, 230]); }
            }
            for &(ph, d) in input.get(i).map(|v| v.as_slice()).unwrap_or(&[]) {
                let (a, b) = ((ph + off).max(0.0), (ph + off + d).min(2.0));
                if b > a { o.rect(x(a) as i64, y + 4, (x(b) - x(a)).max(1.0) as i64, 4, [235, 70, 60]); }
            }
        }
    }
    for k in 0..=8 { let xx = x(k as f64 * 0.25) as i64; for yy in 16..o.h as i64 { if yy % 2 == 0 { o.set(xx, yy, [90, 90, 90]); } } }
    o
}
