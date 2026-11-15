//! gait/fit.rs: the merge (Gait Decompiler + phase fold). The input is folded onto 16 phase bins with its TRUE frame
//! times; each bin is compared with our compiled rig rendered through synth at the input camera and size (a
//! height-normalised 48x48 grid, 3x supersampled). Footfall facts (period, duty, phase) stay hard; only the camera,
//! lean, swing, bob phase, proportions and the Fourier style residual are fitted, by a seeded (mu, lambda)-ES (~1500
//! evaluations). see::observe runs first: a parameter whose sigma/4 nudge moves the loss less than 2x the noise
//! floor (the loss spread across input subsets) is frozen at its prior and labelled observed:false.
use super::compile::{self, Mode};
use super::program::Program;
use crate::animator::see::{mask::Masks, observe, signal::{self, Norm}};
use crate::animator::synth::raster::{Raster, View};

pub const NAMES: [&str; 22] = ["cam_yaw", "cam_pitch", "cam_log_scale", "cam_dx_h", "cam_dy_h", "phase_off", "lean_deg", "arm_swing_deg",
    "bob_phase", "girth", "hip_h", "head_r_h", "torso_r_or_thick_h", "st_trunk_a1", "st_trunk_b1", "st_rooty_a2", "st_rooty_b2",
    "st_arm_a1", "st_arm_b1", "st_yaw_a1", "st_yaw_b1", "arm_hold_deg"];
pub const SIGMA: [f64; 22] = [0.35, 0.15, 0.08, 0.06, 0.03, 0.05, 6.0, 12.0, 0.15, 0.25, 0.05, 0.02, 0.03, 0.06, 0.06, 0.01, 0.01, 0.15, 0.15, 0.08, 0.08, 25.0];

pub struct Target { pub gw: usize, pub gh: usize, pub nb: usize, pub bins: Vec<Vec<f32>>, pub subsets: Vec<Vec<Vec<f32>>>, pub top: Vec<f64> }

/// Fold the input masks (frames in the periodic span) onto nb bins of the cycle starting at t0.
pub fn target(ms: &Masks, nm: &Norm, t: &[f64], frames: &[usize], cycle: f64, t0: f64, nb: usize, g: usize) -> Target {
    let grids: Vec<Vec<f32>> = frames.iter().map(|&f| signal::grid(ms, nm, f, g, g)).collect();
    let tt: Vec<f64> = frames.iter().map(|&f| t[f]).collect();
    let fold_of = |sel: &dyn Fn(usize) -> bool| -> Vec<Vec<f32>> {
        let idx: Vec<usize> = (0..frames.len()).filter(|&i| sel(i)).collect();
        let gs: Vec<Vec<f32>> = idx.iter().map(|&i| grids[i].clone()).collect();
        let ts: Vec<f64> = idx.iter().map(|&i| tt[i]).collect();
        signal::fold_grids(&gs, &signal::fold(&ts, cycle, t0, nb))
    };
    let n = frames.len();
    let bins = fold_of(&|_| true);
    let subsets = vec![fold_of(&|i| i % 2 == 0), fold_of(&|i| i % 2 == 1), fold_of(&|i| i < n / 2), fold_of(&|i| i >= n / 2)];
    let top = bins.iter().map(|b| top_of(b, g, g, 1)).collect();
    Target { gw: g, gh: g, nb, bins, subsets, top }
}

/// Height (body heights) of the top occupied row of a grid whose ground row is at 1.15/1.2 of its height.
pub fn top_of(m: &[f32], w: usize, h: usize, ss: usize) -> f64 {
    let rows = h * ss;
    let row = (0..rows).find(|&y| (0..w * ss).any(|x| m[y * w * ss + x] >= 0.5)).unwrap_or(rows);
    (1.15 / 1.2 * rows as f64 - row as f64) / (rows as f64 / 1.2)
}

pub fn apply(p0: &Program, x: &[f64]) -> (Program, f64) {
    let mut p = p0.clone();
    p.cam = [x[0], x[1].clamp(-0.7, 0.7), x[2].clamp(-0.4, 0.4).exp(), x[3], x[4]];
    p.lean_deg = x[6].clamp(-35.0, 45.0);
    p.arm_swing_deg = x[7].clamp(0.0, 70.0);
    p.bob_phase = x[8];
    p.girth = x[9].clamp(0.12, 3.0);
    p.hip_h = x[10].clamp(0.25, 0.8);
    if p.head_r_h > 0.0 { p.head_r_h = x[11].clamp(0.02, 0.25); }
    if p.body_kind == "box" { p.body_thick_h = x[12].clamp(0.05, 0.6); } else { p.torso_r_h = x[12].clamp(0.04, 0.3); }
    p.style[2][0] = x[13]; p.style[2][1] = x[14];
    p.style[0][2] = x[15]; p.style[0][3] = x[16];
    p.style[5][0] = x[17]; p.style[5][1] = x[18];
    p.style[4][0] = x[19]; p.style[4][1] = x[20];
    p.arm_hold_deg = x[21].clamp(-120.0, 150.0);
    (p, x[5])
}

pub fn x_of(p: &Program) -> Vec<f64> {
    vec![p.cam[0], p.cam[1], p.cam[2].ln(), p.cam[3], p.cam[4], 0.0, p.lean_deg, p.arm_swing_deg, p.bob_phase, p.girth, p.hip_h, p.head_r_h,
         if p.body_kind == "box" { p.body_thick_h } else { p.torso_r_h }, p.style[2][0], p.style[2][1], p.style[0][2], p.style[0][3],
         p.style[5][0], p.style[5][1], p.style[4][0], p.style[4][1], p.arm_hold_deg]
}

/// Our rig per bin (travel removed), rendered at the program camera into the normalised grid: (occupancy grids, tops).
pub fn model_bins(p: &Program, nb: usize, g: usize, phase_off: f64) -> (Vec<Vec<f32>>, Vec<f64>) {
    let ss = 3;
    let n = g * ss;
    let rg = compile::rig(p);
    let scale = n as f64 / 1.2 * p.cam[2];
    let v = View { w: n, h: n, yaw: p.cam[0], pitch: p.cam[1], scale, cx: n as f64 / 2.0 + p.cam[3] * scale, cy: 1.15 / 1.2 * n as f64 + p.cam[4] * scale };
    let mut grids = vec![];
    let mut tops = vec![];
    for b in 0..nb {
        let t = ((b as f64 + 0.5) / nb as f64 + phase_off) * p.period_s;
        let (j, _, _) = compile::pose(p, &rg, t, &Mode { stop_at: None });
        let mut r = Raster::new(n, n, [0, 0, 0]);
        compile::draw(&mut r, &v, &rg, &j, p.speed_h_per_s * t, Some([255, 255, 255]));
        let m = r.mask();
        let mut o = vec![0f32; g * g];
        for y in 0..n { for x in 0..n { if m[y * n + x] != 0 { o[(y / ss) * g + x / ss] += 1.0 / (ss * ss) as f32; } } }
        tops.push(top_of(&m.iter().map(|&q| q as f32).collect::<Vec<_>>(), g, g, ss));
        grids.push(o);
    }
    (grids, tops)
}

pub fn soft_iou(a: &[f32], b: &[f32]) -> f64 {
    let (mut i, mut u) = (0.0f64, 0.0f64);
    for (x, y) in a.iter().zip(b) { i += x.min(*y) as f64; u += x.max(*y) as f64; }
    if u <= 0.0 { 1.0 } else { i / u }
}

fn loss_vs(bins: &[Vec<f32>], model: &[Vec<f32>]) -> f64 { 1.0 - bins.iter().zip(model).map(|(a, b)| soft_iou(a, b)).sum::<f64>() / bins.len() as f64 }

pub struct FitOut { pub prog: Program, pub obs: Vec<observe::Obs>, pub iou: Vec<f64>, pub model: Vec<Vec<f32>>, pub tops: Vec<f64>,
    pub loss0: f64, pub loss: f64, pub floor: f64, pub evals: usize, pub phase_off: f64 }

struct Rng(u64);
impl Rng {
    fn u(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    fn g(&mut self) -> f64 { let (a, b) = (self.u().max(1e-12), self.u()); (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos() }
}

pub fn fit(p0: &Program, tg: &Target, seed: u64, budget: usize, fit_cam: bool) -> FitOut {
    let (nb, g) = (tg.nb, tg.gw);
    let mut evals = 0usize;
    let mut loss = |x: &[f64], bins: &[Vec<f32>]| -> f64 { let (p, po) = apply(p0, x); loss_vs(bins, &model_bins(&p, nb, g, po).0) };
    let mut x = x_of(p0);
    // coarse camera: 16 yaws x 2 pitches
    if fit_cam {
        let mut best = (f64::MAX, x.clone());
        for k in 0..16 { for pi in [0.0, 0.3] {
            let mut y = x.clone();
            y[0] = k as f64 * std::f64::consts::PI / 8.0;
            y[1] = pi;
            let l = loss(&y, &tg.bins);
            evals += 1;
            if l < best.0 { best = (l, y); }
        } }
        x = best.1;
    }
    let loss0 = loss(&x, &tg.bins);
    let subs: Vec<f64> = tg.subsets.iter().take(2).map(|s| loss(&x, s)).collect();
    let floor = observe::floor_of(&subs).max(0.002);
    let names: Vec<&str> = NAMES.to_vec();
    let mut lf = |y: &[f64]| loss(y, &tg.bins);
    let obs0 = observe::observe(&names, &x, &SIGMA, floor, &mut lf);
    evals += 2 * NAMES.len() + 4;
    let free: Vec<usize> = (0..NAMES.len()).filter(|&i| obs0[i].observed && (fit_cam || i > 4)).collect();
    let (mu, lam) = (5usize, 20usize);
    let gens = budget.saturating_sub(evals) / lam;
    let mut rng = Rng(seed);
    let mut mean = x.clone();
    let mut best = (loss0, x.clone());
    let mut sg = 0.8;
    let w: Vec<f64> = (0..mu).map(|i| ((mu as f64 + 0.5).ln() - ((i + 1) as f64).ln())).collect();
    let ws: f64 = w.iter().sum();
    for _ in 0..gens {
        let mut pop: Vec<(f64, Vec<f64>)> = (0..lam).map(|_| {
            let mut y = mean.clone();
            for &i in &free { y[i] += sg * SIGMA[i] * rng.g(); }
            (0.0, y)
        }).collect();
        for e in pop.iter_mut() { e.0 = loss(&e.1, &tg.bins); }
        evals += lam;
        pop.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for &i in &free { mean[i] = (0..mu).map(|k| w[k] * pop[k].1[i]).sum::<f64>() / ws; }
        if pop[0].0 < best.0 { best = (pop[0].0, pop[0].1.clone()); sg *= 1.08; } else { sg *= 0.9; }
        sg = sg.clamp(0.03, 1.5);
    }
    let xb = best.1;
    let mut lf2 = |y: &[f64]| loss(y, &tg.bins);
    let mut obs = observe::observe(&names, &xb, &SIGMA, floor, &mut lf2);
    for (o, o0) in obs.iter_mut().zip(&obs0) { o.observed = o0.observed; }
    let (pb, po) = apply(p0, &xb);
    let (model, tops) = model_bins(&pb, nb, g, po);
    let iou = tg.bins.iter().zip(&model).map(|(a, b)| signal::iou(a, b)).collect();
    FitOut { prog: pb, obs, iou, model, tops, loss0, loss: best.0, floor, evals, phase_off: po }
}
