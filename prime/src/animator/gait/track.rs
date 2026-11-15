//! gait/track.rs: contacts. A foot is "lowest and still for >= 2 frames". Feet come from named colour seeds the agent
//! picks on the contact sheet (a Max biped's blue/green feet), or from ground-band blobs of the silhouette (any limb
//! count). Still = moving at the ground's image velocity: 0 for a locked camera, the dominant contact velocity for a
//! chase camera or a treadmill. Stances become limbs by phase clustering on the circle.
use crate::animator::see::{frames::Frames, mask::Masks};

#[derive(Clone, Debug)]
pub struct Stance { pub limb: usize, pub f_on: usize, pub f_off: usize, pub t_on: f64, pub dur: f64, pub x: f64 }

pub fn med(mut v: Vec<f64>) -> f64 {
    if v.is_empty() { return 0.0; }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Ground-band blobs of frame f (column runs whose lowest mask pixel lies in the band above the frame's lowest
/// pixel): (x centre, lowest y).
pub fn blobs(ms: &Masks, f: usize, band: f64) -> Vec<(f64, f64)> {
    if ms.area[f] == 0 { return vec![]; }
    let [x0, _, x1, y1] = ms.bbox[f];
    let ylo = (y1 as f64 - band).max(0.0) as usize;
    let mut out = vec![];
    let mut run: Option<(usize, usize, usize)> = None;
    let mut gap = 0;
    for x in x0..x1 {
        let c = (ylo..y1).rev().find(|&y| ms.at(f, x, y));
        match (c, run) {
            (Some(y), None) => { run = Some((x, x, y)); gap = 0; }
            (Some(y), Some((s, _, l))) => { run = Some((s, x, l.max(y))); gap = 0; }
            (None, Some(r)) => { gap += 1; if gap > 2 { out.push(((r.0 + r.1) as f64 / 2.0, r.2 as f64)); run = None; } }
            _ => {}
        }
    }
    if let Some(r) = run { out.push(((r.0 + r.1) as f64 / 2.0, r.2 as f64)); }
    out
}

/// The lowest fifth of the pixels near colour rgb in the lower 55% of the figure box: a named foot's point.
pub fn colour_foot(fr: &Frames, ms: &Masks, f: usize, rgb: [f64; 3], tol: f64) -> Option<(f64, f64)> {
    // rgb with a negative first channel selects a hue class by dominance: [-1,0,0] red, [-2,0,0] green, [-3,0,0] blue
    let class = if rgb[0] < 0.0 { Some((-rgb[0]) as usize - 1) } else { None };
    let [x0, y0, x1, y1] = ms.bbox[f];
    let mx = (x1 - x0) / 5;
    let mut pts = vec![];
    for y in (y0 + (y1 - y0) * 45 / 100)..fr.h {
        for x in x0.saturating_sub(mx)..(x1 + mx).min(fr.w) {
            let p = fr.px(f, x, y);
            let hit = match class {
                Some(c) => { let v = p[c] as f64; (0..3).filter(|&o| o != c).all(|o| v > p[o] as f64 + tol) }
                None => (0..3).map(|c| (p[c] as f64 - rgb[c]).abs()).fold(0.0, f64::max) < tol,
            };
            if hit { pts.push((x as f64, y as f64)); }
        }
    }
    if pts.len() < 3 { return None; }
    pts.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.partial_cmp(&b.0).unwrap()));
    let k = (pts.len() / 5).max(2);
    Some((pts[..k].iter().map(|p| p.0).sum::<f64>() / k as f64, pts[0].1))
}

/// Stances from per-foot point tracks: low (within 3% of H of the foot's own ground) and slow (under 0.35 H/s in
/// the image after removing the ground velocity) for >= min_frames.
pub fn from_tracks(tr: &[Vec<Option<(f64, f64)>>], t: &[f64], h: f64, min_frames: usize) -> (Vec<Stance>, f64) {
    let n = t.len();
    let mut vs = vec![];
    let grounds: Vec<f64> = tr.iter().map(|k| {
        let mut ys: Vec<f64> = k.iter().flatten().map(|p| p.1).collect();
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ys.get(ys.len() * 9 / 10).copied().unwrap_or(0.0)
    }).collect();
    for (li, k) in tr.iter().enumerate() {
        for f in 1..n { if let (Some(a), Some(b)) = (k[f - 1], k[f]) { if b.1 >= grounds[li] - 0.03 * h { vs.push((b.0 - a.0) / (t[f] - t[f - 1])); } } }
    }
    let vg = med(vs);
    let mut st = vec![];
    for (li, k) in tr.iter().enumerate() {
        let on: Vec<bool> = (0..n).map(|f| {
            let Some(p) = k[f] else { return false };
            if p.1 < grounds[li] - 0.03 * h { return false; }
            let (a, b) = (f.saturating_sub(1), (f + 1).min(n - 1));
            match (k[a], k[b]) {
                (Some(pa), Some(pb)) if b > a => {
                    let dt = t[b] - t[a];
                    let (vx, vy) = ((pb.0 - pa.0) / dt - vg, (pb.1 - pa.1) / dt);
                    (vx * vx + vy * vy).sqrt() < 0.35 * h
                }
                _ => true,
            }
        }).collect();
        runs(&on, min_frames, |a, b| st.push(Stance { limb: li, f_on: a, f_off: b, t_on: t[a], dur: 0.0, x: k[a].map(|p| p.0 - vg * t[a]).unwrap_or(0.0) }));
    }
    st.sort_by(|a, b| a.t_on.partial_cmp(&b.t_on).unwrap());
    (st, vg)
}

fn runs(on: &[bool], min: usize, mut emit: impl FnMut(usize, usize)) {
    let mut s: Option<usize> = None;
    for i in 0..=on.len() {
        let v = i < on.len() && on[i];
        match (s, v) { (None, true) => s = Some(i), (Some(a), false) => { if i - a >= min { emit(a, i - 1); } s = None; } _ => {} }
    }
}

/// Stances from ground-band blobs: link blobs frame to frame to get the ground velocity (median), then a stance is
/// a blob staying at one ground x (within 3.5% of H) for >= min_frames.
pub fn from_blobs(ms: &Masks, t: &[f64], h: f64, min_frames: usize) -> (Vec<Stance>, f64) {
    let n = t.len();
    let band = (0.04 * h).max(2.0);
    let bl: Vec<Vec<(f64, f64)>> = (0..n).map(|f| blobs(ms, f, band)).collect();
    let mut vs = vec![];
    for f in 1..n {
        for b in &bl[f] {
            if let Some(a) = bl[f - 1].iter().min_by(|p, q| (p.0 - b.0).abs().partial_cmp(&(q.0 - b.0).abs()).unwrap()) {
                if (a.0 - b.0).abs() < 0.1 * h { vs.push((b.0 - a.0) / (t[f] - t[f - 1])); }
            }
        }
    }
    let vg = med(vs);
    let tol = 0.02 * h + 1.0;
    let mut active: Vec<(usize, usize, f64, f64)> = vec![];
    let mut st = vec![];
    for f in 0..n {
        let mut used = vec![false; bl[f].len()];
        let mut next = vec![];
        for &(on, last, gx, x0) in &active {
            let best = bl[f].iter().enumerate().filter(|(i, _)| !used[*i])
                .map(|(i, b)| (i, (b.0 - vg * t[f] - gx).abs(), b.0 - vg * t[f])).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
            match best {
                Some((i, d, nx)) if d < tol && (nx - x0).abs() < 0.15 * h => { used[i] = true; next.push((on, f, nx, x0)); }
                _ => if last + 1 - on >= min_frames { st.push(Stance { limb: 0, f_on: on, f_off: last, t_on: t[on], dur: 0.0, x: gx }); },
            }
        }
        for (i, b) in bl[f].iter().enumerate() { if !used[i] { next.push((f, f, b.0 - vg * t[f], b.0 - vg * t[f])); } }
        active = next;
    }
    for (on, last, gx, _) in active { if last + 1 - on >= min_frames { st.push(Stance { limb: 0, f_on: on, f_off: last, t_on: t[on], dur: 0.0, x: gx }); } }
    st.sort_by(|a, b| a.t_on.partial_cmp(&b.t_on).unwrap());
    (st, vg)
}

/// Circular k-means of phases: (label per phase, centre per cluster), centres seeded at ph[0] + i/k.
pub fn cluster(ph: &[f64], k: usize) -> (Vec<usize>, Vec<f64>) {
    let tau = std::f64::consts::TAU;
    let mut c: Vec<f64> = (0..k).map(|i| (ph.first().copied().unwrap_or(0.0) + i as f64 / k as f64).rem_euclid(1.0)).collect();
    let cd = |a: f64, b: f64| { let d = (a - b).rem_euclid(1.0); d.min(1.0 - d) };
    let mut lab = vec![0; ph.len()];
    for _ in 0..30 {
        for (i, &p) in ph.iter().enumerate() { lab[i] = (0..k).min_by(|&a, &b| cd(p, c[a]).partial_cmp(&cd(p, c[b])).unwrap()).unwrap_or(0); }
        for j in 0..k {
            let (s, co) = ph.iter().zip(&lab).filter(|(_, l)| **l == j).fold((0.0f64, 0.0f64), |a, (p, _)| (a.0 + (tau * p).sin(), a.1 + (tau * p).cos()));
            if s != 0.0 || co != 0.0 { c[j] = (s.atan2(co) / tau).rem_euclid(1.0); }
        }
    }
    (lab, c)
}
