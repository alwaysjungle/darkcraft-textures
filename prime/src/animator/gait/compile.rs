//! gait/compile.rs: program in, every frame out. A LimbRig is the biped mannequin layout or a rig GENERATED from the
//! limb list (a body box plus n legs, extra arms, held poles) at the program proportions. Footsteps come from phase,
//! duty and stride; stance feet are fixed in the world (plants exact by construction), swings follow a minimum-jerk
//! arc; the COM is the closed-form LIPM (walks) or flight plus spring stance (runs); legs solve two-bone IK with a
//! root assist when a planted foot is out of reach; spine counter-twist, arm swing, head stabilisation and the
//! Fourier style residual sit on top. Baked at 60 fps with per-limb planted flags. Stops settle on the capture point.
use super::lipm;
use super::program::Program;
use crate::animator::math::{v3, V3};
use crate::animator::synth::raster::{Raster, View};
use serde_json::{json, Value};
use std::f64::consts::{PI, TAU};

pub const FPS: f64 = 60.0;
const ANKLE: f64 = 0.035;

pub struct Bone { pub a: usize, pub b: usize, pub r0: f64, pub r1: f64, pub col: [u8; 3] }
pub struct Rig { pub names: Vec<String>, pub bones: Vec<Bone>, pub l1: Vec<f64>, pub l2: Vec<f64>, pub foot_len: f64 }

pub struct Clip { pub period_s: f64, pub frames: Vec<Vec<V3>>, pub planted: Vec<Vec<bool>>, pub assist: Vec<f64>, pub travel: Vec<f64>, pub t: Vec<f64> }

fn ry(v: V3, a: f64) -> V3 { v3(v.x * a.cos() + v.z * a.sin(), v.y, -v.x * a.sin() + v.z * a.cos()) }
fn is_box(p: &Program) -> bool { p.body_kind == "box" }
fn body_y(p: &Program) -> f64 { p.hip_h + 0.5 * p.body_thick_h }

pub fn rig(p: &Program) -> Rig {
    let g = p.girth;
    let bx = is_box(p);
    let mut names: Vec<String> = ["pelvis", "chest", "neck", "head"].iter().map(|s| s.to_string()).collect();
    let tr = if bx { 0.5 * p.body_thick_h * g } else { p.torso_r_h * g };
    let mut bones = vec![Bone { a: 0, b: 1, r0: if bx { tr } else { tr * 0.9 }, r1: tr, col: [150, 152, 160] }];
    if p.head_r_h > 0.0 {
        bones.push(Bone { a: 1, b: 2, r0: 0.045 * g, r1: 0.04 * g, col: [196, 186, 172] });
        bones.push(Bone { a: 2, b: 3, r0: p.head_r_h, r1: p.head_r_h, col: [196, 186, 172] });
    }
    let (mut l1, mut l2) = (vec![], vec![]);
    for (i, l) in p.legs.iter().enumerate() {
        for s in ["hip", "knee", "ankle", "toe"] { names.push(format!("{}_{s}", l.name)); }
        let b = 4 + 4 * i;
        let col = if l.side_h >= 0.0 { [86, 128, 192] } else { [196, 120, 84] };
        let (rt, rs) = if bx { (0.024 * g, 0.018 * g) } else { (0.055 * g, 0.045 * g) };
        bones.push(Bone { a: b, b: b + 1, r0: rt, r1: rt * 0.9, col });
        bones.push(Bone { a: b + 1, b: b + 2, r0: rs, r1: rs * 0.8, col });
        bones.push(Bone { a: b + 2, b: b + 3, r0: 0.03 * g.min(1.5), r1: 0.025 * g.min(1.5), col });
        let reach = if bx { ((p.hip_h - ANKLE).powi(2) + (0.6 * l.side_h).powi(2) + (0.05 * l.fore_h).powi(2)).sqrt() * 1.08 } else { p.hip_h - ANKLE };
        l1.push(0.5 * reach);
        l2.push(0.5 * reach);
    }
    let base = 4 + 4 * p.legs.len();
    for (j, a) in p.arms.iter().enumerate() {
        for s in ["shoulder", "elbow", "wrist", "tip"] { names.push(format!("{}_{s}", a.name)); }
        let b = base + 4 * j;
        let col = if a.side_h >= 0.0 { [86, 128, 192] } else { [196, 120, 84] };
        bones.push(Bone { a: b, b: b + 1, r0: 0.04 * g, r1: 0.036 * g, col });
        bones.push(Bone { a: b + 1, b: b + 2, r0: 0.034 * g, r1: 0.03 * g, col });
        bones.push(Bone { a: b + 2, b: b + 3, r0: if a.pole_h > 0.0 { 0.016 } else { 0.03 * g }, r1: if a.pole_h > 0.0 { 0.014 } else { 0.025 * g }, col: if a.pole_h > 0.0 { [128, 96, 60] } else { col } });
    }
    Rig { names, bones, l1, l2, foot_len: if bx { 0.02 } else { 0.13 } }
}

/// Knee of a two-bone chain hip-ankle (lengths l1, l2), bending toward `bend`. Out of reach: the chain is straight.
pub fn two_bone(hip: V3, ankle: V3, l1: f64, l2: f64, bend: V3) -> (V3, V3) {
    let d = ankle - hip;
    let dl = d.len().max(1e-9);
    let u = d * (1.0 / dl);
    let dc = dl.clamp((l1 - l2).abs() + 1e-6, l1 + l2 - 1e-6);
    let a = (l1 * l1 - l2 * l2 + dc * dc) / (2.0 * dc);
    let hgt = (l1 * l1 - a * a).max(0.0).sqrt();
    let mut n = bend - u * bend.dot(u);
    if n.len() < 1e-9 { n = v3(1.0, 0.0, 0.0) - u * u.x; }
    let n = n.norm();
    let knee = hip + u * a + n * hgt;
    let reached = hip + u * dc;
    (knee, if dl > l1 + l2 { reached } else { ankle })
}

/// Distinct footfall phases (within 0.06): the step count per cycle.
pub fn groups(p: &Program) -> usize {
    let mut ph: Vec<f64> = vec![];
    for l in &p.legs { if !ph.iter().any(|q| { let d = (q - l.phase).rem_euclid(1.0); d.min(1.0 - d) < 0.06 }) { ph.push(l.phase); } }
    ph.len().max(1)
}

pub struct Mode { pub stop_at: Option<f64> }

/// The pose at time t: joint positions (body heights, x forward, y up, z left), planted flag per leg, root assist.
pub fn pose(p: &Program, rig: &Rig, t: f64, m: &Mode) -> (Vec<V3>, Vec<bool>, f64) {
    let per = p.period_s;
    let phi = t / per;
    let v = p.speed_h_per_s;
    let hm = p.height_m;
    let z0 = p.hip_h * hm;
    let w = lipm::omega(z0);
    let travel = |tt: f64| -> f64 { match m.stop_at { Some(ts) if tt > ts => v * ts + lipm::stop_travel(tt - ts, v * hm, z0) / hm, _ => v * tt } };
    let decay = match m.stop_at { Some(ts) if t > ts => (-w * (t - ts)).exp(), _ => 1.0 };
    let gr = groups(p) as f64;
    let ph0 = p.legs.first().map(|l| l.phase).unwrap_or(0.0);
    let u = ((phi - ph0) * gr).rem_euclid(1.0);
    let ts_step = per / gr;
    let step = v * per / gr;
    let walk = p.gait() == "walk";
    let surge = if walk && p.com_model == "lipm" { lipm::surge(u, ts_step, step * hm, z0) / hm } else { 0.0 };
    let bob = if walk {
        0.5 * p.bob_h * (TAU * (p.bob_freq * phi - p.bob_phase)).cos()
    } else {
        let c = (p.legs.iter().map(|l| l.duty).sum::<f64>() / p.legs.len().max(1) as f64 * gr).clamp(0.05, 0.95);
        let ys: Vec<f64> = (0..32).map(|k| lipm::run_y(k as f64 / 32.0, ts_step, c)).collect();
        let (lo, hi) = (ys.iter().cloned().fold(f64::MAX, f64::min), ys.iter().cloned().fold(f64::MIN, f64::max));
        p.bob_h * ((lipm::run_y(u, ts_step, c) - lo) / (hi - lo).max(1e-9) - 0.5)
    };
    let stance_s = |i: usize| -> f64 {
        let l = &p.legs[i];
        let ui = (phi - l.phase).rem_euclid(1.0);
        if ui < l.duty { (PI * ui / l.duty).sin() } else { 0.0 }
    };
    let limp_st = if p.limp > 0.0 && p.limp_limb < p.legs.len() { stance_s(p.limp_limb) } else { 0.0 };
    let limp_side = p.legs.get(p.limp_limb).map(|l| l.side_h.signum()).unwrap_or(1.0);
    let bx = is_box(p);
    let root_x = travel(t) + (surge + p.style_at(1, phi)) * decay;
    let mut root_y = if bx { body_y(p) } else { p.hip_h - 0.015 } + (bob + p.style_at(0, phi)) * decay - p.limp * 0.035 * limp_st - 0.03 * p.rot;
    let sway = if bx { 0.0 } else { 0.5 * p.sway_h * (TAU * (phi - ph0) - 0.5 * PI).sin() * decay };
    let pitch = (p.lean_deg + 15.0 * p.rot).to_radians() + p.style_at(2, phi);
    let roll = p.roll_deg.to_radians() * (TAU * (phi - ph0)).sin() * decay + p.style_at(3, phi) + p.limp * 0.14 * limp_st * limp_side;
    let yaw_p = p.twist_deg.to_radians() * (TAU * (phi - ph0)).cos() * decay + p.style_at(4, phi);
    // feet: stance fixed in the world, swing on a minimum-jerk arc; stops plant every leg on the capture point
    let x_final = m.stop_at.map(|ts| v * ts + v / w);
    let mut feet = vec![];
    for (i, l) in p.legs.iter().enumerate() {
        let k = (phi - l.phase).floor();
        let ui = phi - l.phase - k;
        let t_td = (k + l.phase) * per;
        let xs = |td: f64| travel(td + 0.5 * l.duty * per) + l.fore_h * if bx { 1.05 } else { 1.0 };
        let fz = if bx { l.side_h * 1.6 } else { l.side_h };
        let first_after = m.stop_at.map(|ts| { let mut td = t_td - per; while td < ts { td += per; } td });
        let (pos, planted, fp) = if let (Some(fa), Some(xf)) = (first_after, x_final).into_tuple() {
            if t >= fa { (v3(xf + l.fore_h, ANKLE, fz), true, 0.0) } else { swing_or_stance(l, ui, xs(t_td), if t_td + per >= fa { xf + l.fore_h } else { xs(t_td + per) }, fz) }
        } else { swing_or_stance(l, ui, xs(t_td), xs(t_td + per), fz) };
        feet.push((pos, planted, fp));
    }
    let hip_of = |ry_root: f64, l: &super::program::Limb| -> V3 {
        if bx { v3(root_x + l.fore_h, ry_root - 0.5 * p.body_thick_h, l.side_h) } else { v3(root_x, ry_root, sway) + ry(v3(l.fore_h, -0.02, l.side_h), yaw_p) }
    };
    let mut assist: f64 = 0.0;
    for (i, l) in p.legs.iter().enumerate() {
        if !feet[i].1 { continue; }
        let hp = hip_of(root_y, l);
        let a = feet[i].0;
        let reach = 0.995 * (rig.l1[i] + rig.l2[i]);
        let dxz2 = (a.x - hp.x).powi(2) + (a.z - hp.z).powi(2);
        let ymax = a.y + (reach * reach - dxz2).max(0.0).sqrt();
        assist = assist.max(hp.y - ymax);
    }
    root_y -= assist.max(0.0);
    let up = v3(pitch.sin(), pitch.cos(), roll.sin()).norm();
    let mut j = vec![V3::ZERO; rig.names.len()];
    if bx {
        j[0] = v3(root_x - 0.5 * p.body_len_h, root_y, 0.0);
        j[1] = v3(root_x + 0.5 * p.body_len_h, root_y, 0.0);
        j[2] = j[1] + v3(0.05, 0.05, 0.0);
        j[3] = j[2] + v3(0.04, 0.03, 0.0);
    } else {
        j[0] = v3(root_x, root_y, sway);
        j[1] = j[0] + up * 0.30;
        j[2] = j[1] + up * 0.08;
        let hp = (1.0 - p.head_stab) * pitch + p.style_at(7, phi) + 0.35 * p.rot;
        j[3] = j[2] + v3(hp.sin(), hp.cos(), 0.0) * (p.head_r_h + 0.015);
    }
    let mut planted = vec![];
    for (i, l) in p.legs.iter().enumerate() {
        let b = 4 + 4 * i;
        let hip = hip_of(root_y, l);
        let bend = if bx { v3(if l.fore_h >= 0.0 { 1.0 } else { -1.0 }, 0.4, 0.0) } else { v3(1.0, 0.0, 0.0) };
        let swing_bend = if feet[i].1 { 0.0 } else { p.style_at(6, phi) };
        let (knee, ankle) = two_bone(hip, feet[i].0, rig.l1[i], rig.l2[i], bend + v3(0.0, -swing_bend, 0.0));
        let fp = feet[i].2;
        let mut toe = ankle + v3(rig.foot_len * fp.cos(), rig.foot_len * fp.sin() - 0.02, 0.0);
        toe.y = toe.y.max(0.005);
        j[b] = hip; j[b + 1] = knee; j[b + 2] = ankle; j[b + 3] = toe;
        planted.push(feet[i].1);
    }
    let base = 4 + 4 * p.legs.len();
    let yaw_c = -0.6 * yaw_p;
    for (k, a) in p.arms.iter().enumerate() {
        let b = base + 4 * k;
        let tier = (k / 2) as f64;
        let sh = if bx { j[1] + v3(0.0, 0.0, a.side_h) } else { j[1] + ry(v3(0.0, -0.03 - 0.07 * tier, a.side_h), yaw_c) };
        let pole = a.pole_h > 0.0;
        let amp = (p.arm_swing_deg * (1.0 - 0.7 * p.rot)).to_radians() * if pole { 0.3 } else { 1.0 };
        let th = (if pole { 0.9 } else { 0.0 }) + p.arm_hold_deg.to_radians() + amp * (TAU * (phi - a.phase)).cos() * decay + p.style_at(5, phi);
        let flex = (p.elbow_deg.to_radians() + if pole { 0.6 } else { 0.0 }) + 0.4 * th.max(0.0);
        let ab: f64 = 0.12;
        let sg = a.side_h.signum();
        let d1 = v3(th.sin() * ab.cos(), -th.cos() * ab.cos(), sg * ab.sin());
        let d2 = v3((th + flex).sin() * ab.cos(), -(th + flex).cos() * ab.cos(), sg * ab.sin());
        j[b] = sh;
        j[b + 1] = sh + d1 * 0.17;
        j[b + 2] = j[b + 1] + d2 * 0.15;
        j[b + 3] = j[b + 2] + d2 * if pole { 0.7 * a.pole_h } else { 0.07 };
    }
    (j, planted, assist.max(0.0))
}

trait IntoTuple<A, B> { fn into_tuple(self) -> (Option<A>, Option<B>); }
impl<A, B> IntoTuple<A, B> for (Option<A>, Option<B>) { fn into_tuple(self) -> (Option<A>, Option<B>) { self } }

/// A leg at limb phase ui: stance (planted at x_lo) or swing from x_lo to x_next. Returns (ankle, planted, pitch).
fn swing_or_stance(l: &super::program::Limb, ui: f64, x_lo: f64, x_next: f64, fz: f64) -> (V3, bool, f64) {
    if ui < l.duty { return (v3(x_lo, ANKLE, fz), true, 0.0); }
    let s = ((ui - l.duty) / (1.0 - l.duty).max(1e-6)).clamp(0.0, 1.0);
    let hmj = s * s * s * (10.0 - 15.0 * s + 6.0 * s * s);
    let lift = l.clearance_h * 16.0 * s * s * (1.0 - s) * (1.0 - s);
    let fp = match l.plant.as_str() { "drag" => -0.4, "flat" => 0.0, _ => -0.5 * (1.0 - s) * (1.0 - s) + 0.25 * s * s };
    (v3(x_lo + (x_next - x_lo) * hmj, ANKLE + lift, fz), false, fp)
}

/// Bake: "cycle" (period rounded to whole 60 fps frames, seam 0), "stop" (one cycle, then a capture-point stop),
/// "start" (the stop reversed in time and mirrored in x: the LIPM is time-reversible).
pub fn compile(p0: &Program, mode: &str) -> (Program, Clip) {
    let mut p = p0.clone();
    let n = (p.period_s * FPS).round().max(8.0) as usize;
    p.period_s = n as f64 / FPS;
    let rg = rig(&p);
    let (nf, m) = match mode {
        "cycle" => (n, Mode { stop_at: None }),
        _ => (n + ((1.5 * p.period_s + 0.5) * FPS) as usize, Mode { stop_at: Some(p.period_s) }),
    };
    let mut c = Clip { period_s: p.period_s, frames: vec![], planted: vec![], assist: vec![], travel: vec![], t: vec![] };
    for k in 0..nf {
        let t = k as f64 / FPS;
        let (j, pl, a) = pose(&p, &rg, t, &m);
        c.frames.push(j); c.planted.push(pl); c.assist.push(a); c.t.push(t);
        c.travel.push(match m.stop_at { Some(ts) if t > ts => p.speed_h_per_s * ts + lipm::stop_travel(t - ts, p.speed_h_per_s * p.height_m, p.hip_h * p.height_m) / p.height_m, _ => p.speed_h_per_s * t });
    }
    if mode == "start" {
        c.frames.reverse(); c.planted.reverse(); c.assist.reverse(); c.travel.reverse();
        let x_end = c.frames[0][0].x;
        for f in c.frames.iter_mut() { for q in f.iter_mut() { q.x = x_end - q.x; } }
        let t0 = c.travel[0];
        for tr in c.travel.iter_mut() { *tr = t0 - *tr; }
    }
    (p, c)
}

/// Hard gates: planted skate (cm), seam (cm, cycles), pops (deg/s of any bone direction), root assist (cm).
pub fn checks(p: &Program, rg: &Rig, c: &Clip, cycle: bool) -> Value {
    let hm = p.height_m * 100.0;
    let mut skate: f64 = 0.0;
    for k in 1..c.frames.len() {
        for i in 0..p.legs.len() {
            if c.planted[k][i] && c.planted[k - 1][i] {
                let (a, b) = (c.frames[k - 1][4 + 4 * i + 2], c.frames[k][4 + 4 * i + 2]);
                skate = skate.max(((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt() * hm);
            }
        }
    }
    let mut pop: f64 = 0.0;
    for k in 1..c.frames.len() {
        for b in &rg.bones {
            let (d0, d1) = ((c.frames[k - 1][b.b] - c.frames[k - 1][b.a]).norm(), (c.frames[k][b.b] - c.frames[k][b.a]).norm());
            pop = pop.max(d0.dot(d1).clamp(-1.0, 1.0).acos().to_degrees() * FPS);
        }
    }
    let seam = if cycle {
        let (j0, _, _) = pose(p, rg, 0.0, &Mode { stop_at: None });
        let (j1, _, _) = pose(p, rg, p.period_s, &Mode { stop_at: None });
        let tr = p.speed_h_per_s * p.period_s;
        j0.iter().zip(&j1).map(|(a, b)| ((b.x - tr - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()).fold(0.0, f64::max) * hm
    } else { 0.0 };
    let assist = c.assist.iter().cloned().fold(0.0, f64::max) * hm;
    json!({"skate_cm": skate, "seam_cm": seam, "pop_deg_s": pop, "root_assist_cm": assist, "frames": c.frames.len(),
           "pass": skate <= 0.3 && seam < 1e-6 + if cycle { 0.0 } else { f64::MAX } && pop <= 1440.0})
}

pub fn clip_json(p: &Program, rg: &Rig, c: &Clip, mode: &str, checks: &Value) -> Value {
    json!({"format": "gait.clip/1", "mode": mode, "fps": FPS, "period_s": c.period_s, "height_m": p.height_m, "joints": rg.names,
        "bones": rg.bones.iter().map(|b| json!([b.a, b.b, b.r0, b.r1])).collect::<Vec<_>>(),
        "frames": c.frames.iter().map(|f| f.iter().flat_map(|q| [q.x, q.y, q.z]).map(|x| (x * 1e4).round() / 1e4).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "planted": c.planted.iter().map(|f| f.iter().map(|&b| b as u8).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "root_travel_h": c.travel, "checks": checks})
}

/// Draw one pose (root travel removed) into a raster.
pub fn draw(r: &mut Raster, v: &View, rg: &Rig, j: &[V3], dx: f64, col: Option<[u8; 3]>) {
    for (i, b) in rg.bones.iter().enumerate() {
        let off = v3(dx, 0.0, 0.0);
        r.cone(v, j[b.a] - off, j[b.b] - off, b.r0, b.r1, col.unwrap_or(b.col), (i + 1).min(240) as u8, col.is_none());
    }
}

/// Field: 0.6x / 1.0x / 1.5x Froude (stride ~ Fr^0.3, Alexander; duty falls with speed; walk-run switch at Fr 0.5).
pub fn field_program(p: &Program, k: f64) -> Program {
    let mut q = p.clone();
    let l = p.hip_h * p.height_m;
    let v = p.speed_h_per_s * p.height_m;
    let fr = v * v / (lipm::G * l) * k;
    q.speed_h_per_s = p.speed_h_per_s * k.sqrt();
    q.period_s = p.period_s * k.powf(-0.2);
    for leg in q.legs.iter_mut() {
        leg.duty = (leg.duty - 0.12 * (k.sqrt() - 1.0)).clamp(0.3, 0.8);
        if fr > 0.5 && p.gait() == "walk" { leg.duty = leg.duty.min(0.42); }
    }
    if q.gait() == "run" { q.com_model = "slip".into(); q.bob_h = q.bob_h.max(0.03); }
    q
}
