//! Pose line-up: up to 6 distinct rig poses that explain one input mask, for the agent to pick from.
//! (a) camera and root grid: scale from the mask height, elevation {0,10,20,35}, 16 facing bins, crouch;
//! (b) a chain beam (32 states) over the rig's own joint tree: per bone 24 clock bins x foreshortening {0,0.5,0.87}
//!     x depth sign, projected into the joint limits; a partial is scored by its new bone's distance outside the mask
//!     minus the mask pixels it newly explains; (c) the weapon is searched as the bone the wrist holds (the grip sits
//!     on the hand, the length is rig truth); (d) snap: the full two-way cost plus a +-1 bin descent; (e) K = 6 modes
//!     more than 20 degrees apart, with the top1/top2 margin. Deterministic (fixed partitions, total-order sorts).
use super::super::body::*;
use super::super::kine::from_to;
use super::super::math::*;
use super::super::solve::{fk, prior};
use super::super::synth::cost::{self, Fit};
use super::super::synth::raster::{self, Look, Raster, View};
use super::par_map;

pub const CLOCK: i32 = 24;
const LAMBDA: f64 = 1.0;
const BEAM: usize = 32;
const PER_PARENT: usize = 6;
pub const LETTERS: [&str; 6] = ["A", "B", "C", "D", "E", "F"];

/// A bone direction in the camera frame: clock bin (0 = screen right, counter-clockwise) and d: 0 in plane,
/// 1/2 = 30 degrees toward/away from the camera, 3/4 = 60 degrees toward/away.
pub fn dir_of(v: &View, clock: i32, d: i32) -> V3 {
    let (r, u, t) = v.axes();
    let th = clock.rem_euclid(CLOCK) as f64 * std::f64::consts::TAU / CLOCK as f64;
    let (f, sg) = match d {
        0 => (0.0, 1.0),
        1 => (0.5, 1.0),
        2 => (0.5, -1.0),
        3 => (0.87, 1.0),
        _ => (0.87, -1.0),
    };
    let c = (1.0f64 - f * f).sqrt();
    (r * (c * th.cos()) + u * (c * th.sin()) + t * (f * sg)).norm()
}

pub struct Rig<'a> {
    pub m: &'a Model,
    pub prior: Vec<Q>,
    /// per segment: the unit bone axis in segment-local coordinates (joint anchor to child anchor or far cap end)
    pub axis: Vec<V3>,
    /// joints the beam sets, in tree order (the weld joint is set through the wrist that holds the weapon)
    pub order: Vec<usize>,
    pub grip: Option<usize>,
    pub weapon_wrist: Option<usize>,
    pub weapon_seg: Option<usize>,
}

pub fn rig(m: &Model) -> Rig<'_> {
    let n = m.segs.len();
    let mut axis = vec![V3::Y; n];
    for s in 0..n {
        let start = m.joints.iter().find(|j| j.child == s).map(|j| j.ac).unwrap_or(V3::ZERO);
        let end = match m.joints.iter().find(|j| j.parent == s && !matches!(j.group, Group::Grip)) {
            Some(c) => c.ap,
            None => {
                let mut best = (0.0, start + V3::Y * 0.1);
                for c in &m.segs[s].caps {
                    for p in [c.a, c.b] {
                        let d = (p - start).len();
                        if d > best.0 {
                            best = (d, p);
                        }
                    }
                }
                best.1
            }
        };
        let a = end - start;
        axis[s] = if a.len() > 1e-6 { a.norm() } else { V3::Y };
    }
    let grip = m.joints.iter().position(|j| matches!(j.group, Group::Grip));
    let weapon_wrist = grip.and_then(|g| m.joints.iter().position(|j| j.child == m.joints[g].parent));
    let weapon_seg = grip.map(|g| m.joints[g].child);
    let order = (0..m.joints.len()).filter(|&j| Some(j) != grip).collect();
    Rig { m, prior: prior(m), axis, order, grip, weapon_wrist, weapon_seg }
}

/// Segments whose directions define a reading (exam errors, mode distance): spine, upper arms, forearms, thighs,
/// shins and the weapon.
pub fn major(rg: &Rig) -> Vec<usize> {
    let m = rg.m;
    (0..m.segs.len())
        .filter(|&s| m.joints.iter().find(|j| j.child == s).map(|j| matches!(j.group, Group::Spine | Group::Shoulder | Group::Elbow | Group::Hip | Group::Knee | Group::Grip)).unwrap_or(false))
        .collect()
}

pub fn seg_name(rg: &Rig, s: usize) -> String {
    rg.m.segs[s].name.to_string()
}

/// Set joint j so its child's bone (for the weapon wrist: the weapon) points along `d`, inside the joint's limit.
pub fn set_joint(rg: &Rig, pose: &mut [(V3, Q)], rel: &mut [Q], j: usize, d: V3) {
    let m = rg.m;
    let jt = &m.joints[j];
    let (xp, qp) = pose[jt.parent];
    let q0 = (qp * rg.prior[j]).norm();
    let qc = match (Some(j) == rg.weapon_wrist, rg.grip, rg.weapon_seg) {
        (true, Some(g), Some(ws)) => {
            let wq0 = (q0 * rel[g]).norm();
            let wq = (from_to(wq0.rot(rg.axis[ws]), d) * wq0).norm();
            (wq * rel[g].conj()).norm()
        }
        _ => (from_to(q0.rot(rg.axis[jt.child]), d) * q0).norm(),
    };
    let r = jt.limit.project((qp.conj() * qc).norm());
    rel[j] = r;
    let qc = (qp * r).norm();
    pose[jt.child] = (xp + qp.rot(jt.ap) - qc.rot(jt.ac), qc);
    if let (true, Some(g)) = (Some(j) == rg.weapon_wrist, rg.grip) {
        let gj = &m.joints[g];
        let qw = (qc * rel[g]).norm();
        pose[gj.child] = (pose[jt.child].0 + qc.rot(gj.ap) - qw.rot(gj.ac), qw);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Root {
    pub view: View,
    pub px: V3,
    pub pq: Q,
    pub facing: i32,
}

#[derive(Clone)]
pub struct Mode {
    pub root: Root,
    pub bins: Vec<(i32, i32)>,
    pub rel: Vec<Q>,
    pub pose: Vec<(V3, Q)>,
    pub cost: f64,
}

pub fn pose_from(rg: &Rig, root: &Root, bins: &[(i32, i32)]) -> (Vec<Q>, Vec<(V3, Q)>) {
    let mut rel = rg.prior.clone();
    let mut pose = fk(rg.m, root.px, root.pq, &rel);
    for (k, &j) in rg.order.iter().enumerate() {
        set_joint(rg, &mut pose, &mut rel, j, dir_of(&root.view, bins[k].0, bins[k].1));
    }
    let pose = fk(rg.m, root.px, root.pq, &rel);
    (rel, pose)
}

fn cap_px(v: &View, a: V3, b: V3, r: f64, w: usize, h: usize, f: &mut dyn FnMut(usize)) {
    let (xa, ya, _) = v.project(a);
    let (xb, yb, _) = v.project(b);
    let s = r * v.scale;
    let x0 = (xa.min(xb) - s - 1.0).floor().max(0.0) as usize;
    let y0 = (ya.min(yb) - s - 1.0).floor().max(0.0) as usize;
    let x1 = (xa.max(xb) + s + 1.0).ceil().min(w as f64 - 1.0);
    let y1 = (ya.max(yb) + s + 1.0).ceil().min(h as f64 - 1.0);
    if x1 < 0.0 || y1 < 0.0 {
        return;
    }
    let (dx, dy) = (xb - xa, yb - ya);
    let l2 = dx * dx + dy * dy;
    for py in y0..=(y1 as usize) {
        for px in x0..=(x1 as usize) {
            let (qx, qy) = (px as f64 + 0.5 - xa, py as f64 + 0.5 - ya);
            let t = if l2 > 1e-12 { ((qx * dx + qy * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (ex, ey) = (qx - t * dx, qy - t * dy);
            if ex * ex + ey * ey <= s * s {
                f(py * w + px);
            }
        }
    }
}

pub fn seg_px(v: &View, m: &Model, s: usize, ps: (V3, Q), w: usize, h: usize, f: &mut dyn FnMut(usize)) {
    for c in &m.segs[s].caps {
        cap_px(v, ps.0 + ps.1.rot(c.a), ps.0 + ps.1.rot(c.b), c.r, w, h, f);
    }
}

pub struct Opts {
    pub garment_px: f64,
    /// (segment, +1 toward the camera | -1 away): the answer "C; r_forearm toward"
    pub constraints: Vec<(usize, i32)>,
    /// clicked extremities: (segment, local point, x, y) in work pixels
    pub points: Vec<(usize, V3, f64, f64)>,
    /// a fixed camera (pitch rad, scale px/m) for every key of one video
    pub fix_view: Option<(f64, f64)>,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts { garment_px: 3.0, constraints: Vec::new(), points: Vec::new(), fix_view: None }
    }
}

pub struct Lineup {
    pub modes: Vec<Mode>,
    pub margin: f64,
    pub ms: f64,
    pub hpx: f64,
}

#[derive(Clone)]
struct St {
    root: Root,
    bins: Vec<(i32, i32)>,
    rel: Vec<Q>,
    pose: Vec<(V3, Q)>,
    score: f64,
    cov: Vec<u64>,
}

pub fn full_cost(rg: &Rig, fit: &Fit, root: &Root, pose: &[(V3, Q)], o: &Opts) -> f64 {
    let r = raster::render(rg.m, pose, &root.view, &Look { seg_cols: false, robe: None, shade: false }, [0, 0, 0]);
    let mut c = cost::two_way(fit, &r.seg, o.garment_px) + 0.5 * cost::chamfer(fit, &r.seg);
    if !o.points.is_empty() {
        let pts: Vec<(f64, f64)> = o.points.iter().map(|p| (p.2, p.3)).collect();
        let proj: Vec<(f64, f64)> = o
            .points
            .iter()
            .map(|p| {
                let (x, q) = pose[p.0];
                let (sx, sy, _) = root.view.project(x + q.rot(p.1));
                (sx, sy)
            })
            .collect();
        c += 2.0 * cost::point_term(&pts, &proj, fit.hpx);
    }
    c
}

/// Camera-frame unit directions of the major bones.
pub fn bone_dirs(rg: &Rig, pose: &[(V3, Q)], v: &View) -> Vec<V3> {
    let (r, u, t) = v.axes();
    major(rg)
        .iter()
        .map(|&s| {
            let d = pose[s].1.rot(rg.axis[s]);
            v3(d.dot(r), d.dot(u), d.dot(t))
        })
        .collect()
}

pub fn ang(a: V3, b: V3) -> f64 {
    a.norm().dot(b.norm()).clamp(-1.0, 1.0).acos().to_degrees()
}

pub fn search(rg: &Rig, mask: &[u8], w: usize, h: usize, o: &Opts) -> Lineup {
    let t0 = std::time::Instant::now();
    let m = rg.m;
    let fit = Fit::new(mask, w, h);
    let bb = fit.bbox;
    let hpx = fit.hpx;
    let pel_h = m.segs[0].rest.y;
    // (a) root grid
    let mut combos: Vec<(f64, f64, f64)> = Vec::new();
    match o.fix_view {
        Some((pitch, scale)) => {
            for cr in [1.0, 0.88, 0.76] {
                combos.push((pitch, scale, cr));
            }
        }
        None => {
            for e in [0.0f64, 10.0, 20.0, 35.0] {
                for f in [0.8, 0.95, 1.1, 1.3] {
                    for cr in [1.0, 0.85] {
                        combos.push((e.to_radians(), hpx / (m.h * f), cr));
                    }
                }
            }
        }
    }
    let spine: Vec<usize> = (0..m.segs.len()).filter(|&s| s == 0).collect();
    let roots: Vec<Vec<(f64, Root)>> = par_map(combos.len(), |ci| {
        let (pitch, scale, cr) = combos[ci];
        let px = v3(0.0, pel_h * cr, 0.0);
        let sy = bb[3] as f64 - scale * pel_h * cr * pitch.cos();
        let (mut sxs, mut n) = (0.0, 0.0);
        let band = (0.05 * hpx).max(2.0);
        for y in ((sy - band).max(0.0) as usize)..((sy + band).min(h as f64 - 1.0).max(0.0) as usize) {
            for x in 0..w {
                if fit.mask[y * w + x] != 0 {
                    sxs += x as f64 + 0.5;
                    n += 1.0;
                }
            }
        }
        let sx = if n > 0.0 { sxs / n } else { (bb[0] + bb[2]) as f64 * 0.5 };
        let mut v = View { w, h, yaw: 0.0, pitch, scale, cx: 0.0, cy: 0.0 };
        let (r, u, _) = v.axes();
        v.cx = sx - scale * px.dot(r);
        v.cy = sy + scale * px.dot(u);
        (0..16)
            .map(|f| {
                let pq = Q::yaw(f as f64 * std::f64::consts::TAU / 16.0);
                let pose = fk(m, px, pq, &rg.prior);
                let mut stamp = vec![false; w * h];
                let (mut out, mut new) = (0.0, 0.0);
                for &s in &spine {
                    seg_px(&v, m, s, pose[s], w, h, &mut |i| {
                        if !stamp[i] {
                            stamp[i] = true;
                            out += fit.dmask[i];
                            if fit.mask[i] != 0 {
                                new += 1.0;
                            }
                        }
                    });
                }
                (out - LAMBDA * new, Root { view: v, px, pq, facing: f })
            })
            .collect()
    });
    let mut best_combo: Vec<(f64, usize)> = roots.iter().enumerate().map(|(i, r)| (r.iter().map(|x| x.0).fold(f64::MAX, f64::min), i)).collect();
    best_combo.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let nb = rg.order.len();
    let words = (w * h + 63) / 64;
    let mut beam: Vec<St> = Vec::new();
    for &(_, ci) in best_combo.iter().take(2) {
        for (sc, root) in &roots[ci] {
            let pose = fk(m, root.px, root.pq, &rg.prior);
            let mut cov = vec![0u64; words];
            seg_px(&root.view, m, 0, pose[0], w, h, &mut |i| {
                if fit.mask[i] != 0 {
                    cov[i >> 6] |= 1u64 << (i & 63);
                }
            });
            beam.push(St { root: *root, bins: vec![(6, 0); nb], rel: rg.prior.clone(), pose, score: *sc, cov });
        }
    }
    // (b, c) the chain beam
    for (k, &j) in rg.order.iter().enumerate() {
        let jt = &m.joints[j];
        let mut segs = vec![jt.child];
        if Some(j) == rg.weapon_wrist {
            if let Some(ws) = rg.weapon_seg {
                segs.push(ws);
            }
        }
        let cons: Option<i32> = o.constraints.iter().find(|c| c.0 == jt.child || (Some(j) == rg.weapon_wrist && Some(c.0) == rg.weapon_seg)).map(|c| c.1);
        let cands: Vec<Vec<(f64, usize, i32, i32)>> = par_map(beam.len(), |si| {
            let st = &beam[si];
            let mut stamp = vec![0u32; w * h];
            let mut gn = 0u32;
            let mut v = Vec::with_capacity(120);
            for clock in 0..CLOCK {
                for d in 0..5 {
                    if let Some(sg) = cons {
                        if (sg > 0 && !(d == 1 || d == 3)) || (sg < 0 && !(d == 2 || d == 4)) {
                            continue;
                        }
                    }
                    let mut pose = st.pose.clone();
                    let mut rel = st.rel.clone();
                    set_joint(rg, &mut pose, &mut rel, j, dir_of(&st.root.view, clock, d));
                    gn += 1;
                    let (mut out, mut new) = (0.0, 0.0);
                    for &s in &segs {
                        seg_px(&st.root.view, m, s, pose[s], w, h, &mut |i| {
                            if stamp[i] != gn {
                                stamp[i] = gn;
                                out += fit.dmask[i];
                                if fit.mask[i] != 0 && (st.cov[i >> 6] >> (i & 63)) & 1 == 0 {
                                    new += 1.0;
                                }
                            }
                        });
                    }
                    v.push((st.score + out - LAMBDA * new, si, clock, d));
                }
            }
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
            v.truncate(PER_PARENT);
            v
        });
        let mut all: Vec<(f64, usize, i32, i32)> = cands.into_iter().flatten().collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3)));
        all.truncate(BEAM);
        beam = all
            .iter()
            .map(|&(sc, si, clock, d)| {
                let mut st = beam[si].clone();
                set_joint(rg, &mut st.pose, &mut st.rel, j, dir_of(&st.root.view, clock, d));
                st.bins[k] = (clock, d);
                st.score = sc;
                let mut cov = st.cov.clone();
                for &s in &segs {
                    seg_px(&st.root.view, m, s, st.pose[s], w, h, &mut |i| {
                        if fit.mask[i] != 0 {
                            cov[i >> 6] |= 1u64 << (i & 63);
                        }
                    });
                }
                st.cov = cov;
                st
            })
            .collect();
    }
    // (d) snap: full cost and one +-1 bin descent sweep over the best 12
    let mut finals: Vec<Mode> = par_map(beam.len(), |si| {
        let st = &beam[si];
        let (rel, pose) = pose_from(rg, &st.root, &st.bins);
        let mut best = Mode { root: st.root, bins: st.bins.clone(), rel, pose, cost: 0.0 };
        best.cost = full_cost(rg, &fit, &best.root, &best.pose, o);
        if si < 12 {
            for k in 0..nb {
                let (c0, d0) = best.bins[k];
                let alts: Vec<(i32, i32)> = {
                    let mut a = vec![((c0 + 1).rem_euclid(CLOCK), d0), ((c0 - 1).rem_euclid(CLOCK), d0)];
                    let ds: &[i32] = match d0 {
                        0 => &[1, 2],
                        1 => &[0, 3, 2],
                        2 => &[0, 4, 1],
                        3 => &[1, 4],
                        _ => &[2, 3],
                    };
                    for &d in ds {
                        a.push((c0, d));
                    }
                    a
                };
                for (c, d) in alts {
                    let jc = m.joints[rg.order[k]].child;
                    if let Some(&(_, sg)) = o.constraints.iter().find(|x| x.0 == jc) {
                        if (sg > 0 && !(d == 1 || d == 3)) || (sg < 0 && !(d == 2 || d == 4)) {
                            continue;
                        }
                    }
                    let mut bins = best.bins.clone();
                    bins[k] = (c, d);
                    let (rel, pose) = pose_from(rg, &best.root, &bins);
                    let cst = full_cost(rg, &fit, &best.root, &pose, o);
                    if cst < best.cost - 1e-12 {
                        best = Mode { root: best.root, bins, rel, pose, cost: cst };
                    }
                }
            }
        }
        best
    });
    finals.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    // (e) modes more than 20 degrees apart
    let mut modes: Vec<Mode> = Vec::new();
    let mut dirs: Vec<Vec<V3>> = Vec::new();
    for f in finals {
        let d = bone_dirs(rg, &f.pose, &f.root.view);
        let far = dirs.iter().all(|e| e.iter().zip(&d).map(|(a, b)| ang(*a, *b)).fold(0.0, f64::max) > 20.0);
        if far {
            dirs.push(d);
            modes.push(f);
            if modes.len() == 6 {
                break;
            }
        }
    }
    let margin = if modes.len() >= 2 { (modes[1].cost - modes[0].cost) / modes[0].cost.max(1e-9) } else { 1.0 };
    Lineup { modes, margin, ms: t0.elapsed().as_secs_f64() * 1e3, hpx }
}

/// The view of a work-resolution View scaled to a t x t tile.
pub fn scaled(v: &View, k: f64, t: usize) -> View {
    View { w: t, h: t, scale: v.scale * k, cx: v.cx * k, cy: v.cy * k, ..*v }
}

/// One line-up row: label | source | tiles A-F over the faded source with a side view under each | NONE.
/// `src` is the source (rgb, sw x sw square) the work mask (work x work) was made from. Row height = 14 + t + t / 2.
pub fn sheet_row(sheet: &mut Raster, y0: usize, label: &str, src: &[u8], sw: usize, work: usize, rg: &Rig, lu: &Lineup, t: usize) {
    let srt = raster::resample(src, sw, sw, t, t);
    sheet.text(4, y0 + 2, label, 2, [0, 0, 0]);
    sheet.blit_rgb(&srt, t, t, 0, y0 + 14);
    let faded: Vec<u8> = srt.iter().map(|&c| 255 - ((255 - c as u32) * 35 / 100) as u8).collect();
    let k = t as f64 / work as f64;
    for (i, md) in lu.modes.iter().enumerate() {
        let x0 = (i + 1) * t;
        let mut tile = Raster::new(t, t, [255, 255, 255]);
        tile.blit_rgb(&faded, t, t, 0, 0);
        let r = raster::render(rg.m, &md.pose, &scaled(&md.root.view, k, t), &Look { seg_cols: true, robe: None, shade: true }, [255, 255, 255]);
        tile.over(&r, 0, 0, 0.8);
        sheet.blit(&tile, x0, y0 + 14);
        let pts: Vec<V3> = md.pose.iter().map(|p| p.0).collect();
        let sv = View::frame(t, t / 2, md.root.view.yaw + std::f64::consts::FRAC_PI_2, 0.0, &pts, 0.08);
        let side = raster::render(rg.m, &md.pose, &sv, &Look { seg_cols: true, robe: None, shade: true }, [236, 236, 236]);
        sheet.blit(&side, x0, y0 + 14 + t);
        sheet.text(x0 + 4, y0 + 2, &format!("{} {:.3}", LETTERS[i], md.cost), 2, [0, 0, 160]);
        sheet.rect(x0, y0 + 14, 1, t + t / 2, [120, 120, 120]);
    }
    let xn = 7 * t;
    sheet.text(xn + 8, y0 + 14 + t / 2, "NONE", 3, [160, 0, 0]);
    sheet.text(xn + 8, y0 + 14 + t / 2 + 24, &format!("M {:.2}", lu.margin), 2, [80, 80, 80]);
}
