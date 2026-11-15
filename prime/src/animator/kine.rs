//! The kinematic core (Direction 4): an automatic animator that follows the craft's own process.
//! - Blocking: the IK key poses of `solve::plan` (warm-started from the previous key). `shape_keys` then sizes the
//!   wind-up to the standard's telegraph and coils the hips and the chest into it, carrying the weapon (the wind-up
//!   loads from the hips and the chest, ANIMATION_RULES.md:76).
//! - Breakdowns, inserted automatically: the anticipation dip before the wind-up, the weapon arc apex (the spec's
//!   via), the snap (the hand leads, the weapon lags most just before contact and whips through) and the overshoot
//!   past the follow key (a damped spring).
//! - Spacing per beat, persona-driven: an effortful wind-up, a moving hold (creep + undead twitch), a late
//!   exponential strike whose rate is solved so contact lands at peak speed on the persona's contact speed, a damped
//!   overshoot, a heavy settle. A strike chained into another strike peaks AT contact and brakes into its key.
//! - Overlap: per-link phases on the same curves (hips, chest, shoulder, elbow, wrist + weapon): in a strike each link
//!   peaks `chain` frames before the next, so the chain lag is exact by construction.
//! - Arcs: the weapon tip and grip run on centripetal Catmull-Rom splines through the key and breakdown positions;
//!   per frame, analytic two-bone IK puts the hand on them (the twist nearest the interpolated pose, i.e. swing-twist
//!   shortest path) and the feet exactly on their plants (the hips drop where a leg would over-stretch).
//! It bakes the same Frame list as `solve::simulate`, so bake, checks, score, review and moveset are unchanged.

use super::body::*;
use super::math::*;
use super::solve::*;

const UP: V3 = v3(0.0, 1.0, 0.0);
const SAMPLES: usize = 24;
/// how much of the secondary layer's result replaces the primary rotation of the free arm and the head
pub const SECONDARY_MIX: f64 = 0.6;

/// The persona as curve shape: aggression and recklessness = a bigger anticipation, a later and harder snap, more
/// overshoot and a longer carry; rot = twitch in the holds; exaggeration scales the coil, the dip and the telegraph.
#[derive(Clone, Debug)]
pub struct Shape {
    /// the anticipation dip of the weapon (m) and the hips' sink in it (m)
    pub dip: f64,
    pub sink: f64,
    /// the strike's contact speed as a multiple of the standard's centre (the rate k is solved from it)
    pub hard: f64,
    /// 1 = the late exponential (contact at peak), 0 = a smoothstep that decelerates into contact (fishing)
    pub snap_mix: f64,
    /// the follow: frames for the tip to fall to 20 % of its contact speed, and the spring's damping ratio
    pub settle: f64,
    pub zeta: f64,
    /// the moving hold: creep (m) along the wind-up, twitch amplitude (m) of the tip
    pub drift: f64,
    pub twitch: f64,
    /// the wind-up coil (rad) of the hips + chest, how many frames the hips finish ahead of the arm, and the
    /// telegraph as a multiple of the standard's centre
    pub coil_yaw: f64,
    pub coil_pitch: f64,
    pub coil_lead: f64,
    pub tele: f64,
    /// the wind-up's ramp-up and ramp-down shares (a smaller ramp-down arrives harder)
    pub ramp_up: f64,
    pub ramp_dn: f64,
    /// frames the blade's rotation trails the tip in a strike (the whip)
    pub drag: f64,
}

pub fn shape(s: &Spec) -> Shape {
    let p = &s.persona;
    let (a, r, e) = (p.aggression.clamp(0.0, 1.0), p.recklessness.clamp(0.0, 1.0), s.exaggeration.clamp(0.3, 2.0));
    let h = s.body.height;
    Shape {
        dip: h * (0.006 + 0.016 * a + 0.014 * r) * e,
        sink: h * (0.004 + 0.01 * a + 0.008 * r) * e,
        hard: 0.8 + 0.25 * a + 0.2 * r,
        snap_mix: smooth(((a - 0.15) / 0.45).clamp(0.0, 1.0)),
        settle: 2.5 + 1.0 * a + 2.0 * r,
        zeta: 0.95 - 0.2 * a - 0.25 * r,
        drift: 0.004 + 0.01 * a,
        twitch: 0.008 * p.rot,
        coil_yaw: (0.3 + 0.25 * a + 0.15 * r) * e,
        coil_pitch: (0.15 + 0.12 * a + 0.1 * r) * e,
        coil_lead: (1.0 + a) * e.clamp(0.5, 1.5),
        tele: 0.8 + 0.1 * a + 0.1 * r,
        ramp_up: 0.22,
        ramp_dn: 0.2 - 0.08 * a,
        drag: 0.4 + 0.6 * a,
    }
}

/// centripetal Catmull-Rom (Barry-Goldman) between p1 and p2
fn cr(p0: V3, p1: V3, p2: V3, p3: V3, t: f64) -> V3 {
    let k = |a: V3, b: V3| (b - a).len().sqrt().max(1e-4);
    let (t0, t1) = (0.0, k(p0, p1));
    let t2 = t1 + k(p1, p2);
    let t3 = t2 + k(p2, p3);
    let u = t1 + (t2 - t1) * t;
    let l = |a: V3, b: V3, ta: f64, tb: f64| a * ((tb - u) / (tb - ta)) + b * ((u - ta) / (tb - ta));
    let (a1, a2, a3) = (l(p0, p1, t0, t1), l(p1, p2, t1, t2), l(p2, p3, t2, t3));
    let (b1, b2) = (l(a1, a2, t0, t2), l(a2, a3, t1, t3));
    l(b1, b2, t1, t2)
}

/// a point path sampled by arc length: the spline through the control points, tangents from the neighbours
struct Path {
    pts: Vec<V3>,
    cum: Vec<f64>,
}

impl Path {
    fn new(ctrl: &[V3], before: Option<V3>, after: Option<V3>) -> Path {
        let mut c: Vec<V3> = Vec::new();
        for &p in ctrl {
            if c.last().map(|q: &V3| (*q - p).len() > 1e-3).unwrap_or(true) {
                c.push(p);
            }
        }
        let n = c.len();
        if n < 2 {
            return Path { pts: c, cum: vec![0.0] };
        }
        let b = before.filter(|q| (*q - c[0]).len() > 1e-3).unwrap_or(c[0] * 2.0 - c[1]);
        let a = after.filter(|q| (*q - c[n - 1]).len() > 1e-3).unwrap_or(c[n - 1] * 2.0 - c[n - 2]);
        let mut ext = vec![b];
        ext.extend(c.iter().copied());
        ext.push(a);
        let mut pts = vec![c[0]];
        for i in 1..n {
            for k in 1..=SAMPLES {
                pts.push(cr(ext[i - 1], ext[i], ext[i + 1], ext[i + 2], k as f64 / SAMPLES as f64));
            }
        }
        let mut cum = vec![0.0];
        for i in 1..pts.len() {
            cum.push(cum[i - 1] + (pts[i] - pts[i - 1]).len());
        }
        Path { pts, cum }
    }
    fn len(&self) -> f64 {
        *self.cum.last().unwrap()
    }
    /// the point at arc-length fraction s; past either end it runs on along the end tangent (overshoot)
    fn at(&self, s: f64) -> V3 {
        let (n, l) = (self.pts.len(), self.len());
        if n < 2 || l < 1e-9 {
            return self.pts[0];
        }
        if s <= 0.0 {
            return self.pts[0] + (self.pts[1] - self.pts[0]).norm() * (s * l);
        }
        if s >= 1.0 {
            return self.pts[n - 1] + (self.pts[n - 1] - self.pts[n - 2]).norm() * ((s - 1.0) * l);
        }
        let x = s * l;
        let (mut lo, mut hi) = (0usize, n - 1);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.cum[mid] <= x { lo = mid } else { hi = mid }
        }
        self.pts[lo].lerp(self.pts[hi], (x - self.cum[lo]) / (self.cum[hi] - self.cum[lo]).max(1e-12))
    }
    /// the arc fraction where the path comes closest to the victim's body axis, and that distance
    fn contact(&self, v: V3) -> (f64, f64) {
        let (a, b) = (v + UP * 0.5, v + UP * VICTIM_HEAD);
        let ab = b - a;
        let l = self.len().max(1e-9);
        self.pts.iter().zip(&self.cum).fold((1.0, f64::MAX), |best, (p, c)| {
            let t = ((*p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
            let d = (*p - (a + ab * t)).len();
            if d < best.1 { (c / l, d) } else { best }
        })
    }
}

/// bell speed u^p (1 - c u) normalised, peaking at rho (p from rho), ending at (1 - c) of its scale
fn bell(u: f64, rho: f64, c: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    let rc = (rho * c).clamp(0.05, 0.98);
    let p = rc / (1.0 - rc);
    let f = |x: f64| x.powf(p + 1.0) / (p + 1.0) - c * x.powf(p + 2.0) / (p + 2.0);
    f(u) / f(1.0)
}

fn expo(u: f64, k: f64) -> f64 {
    ((k * u.clamp(0.0, 1.0)).exp() - 1.0) / (k.exp() - 1.0)
}

fn sstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// the effortful wind-up: a plateau speed with smooth ramps (ramp shares of the beat), integrated
fn effort(u: f64, up: f64, dn: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    let v = |x: f64| sstep(x / up) * sstep((1.0 - x) / dn);
    let n = 40;
    let integ = |b: f64| (0..n).map(|i| v((i as f64 + 0.5) / n as f64 * b)).sum::<f64>() * b / n as f64;
    integ(u) / integ(1.0)
}

/// the follow's damped spring in frames: starts at speed v0 (path fractions per frame), settles on 1 with the
/// persona's damping; the residual at the beat's end is folded in with a cubic so the next beat starts on its key
fn follow_table(v0: f64, nf: usize, settle: f64, zeta: f64) -> Vec<f64> {
    let lam = (5.0f64).ln() / settle.max(1.0);
    let w = lam / zeta.max(0.2);
    let (k, c) = (w * w, 2.0 * zeta * w);
    let sub = 16;
    let (mut x, mut v) = (0.0f64, v0);
    let mut out = vec![0.0];
    for _ in 0..nf {
        for _ in 0..sub {
            let h = 1.0 / sub as f64;
            v += (k * (1.0 - x) - c * v) * h;
            x += v * h;
        }
        out.push(x);
    }
    let r = 1.0 - out[nf];
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f64 / nf.max(1) as f64;
        *o += r * t * t * t;
    }
    out
}

fn table_at(t: &[f64], f: f64) -> f64 {
    let n = t.len() - 1;
    let f = f.clamp(0.0, n as f64);
    let i = (f.floor() as usize).min(n.saturating_sub(1));
    t[i] + (t[(i + 1).min(n)] - t[i]) * (f - i as f64)
}

/// the minimal rotation taking direction a to direction b
pub fn from_to(a: V3, b: V3) -> Q {
    let (a, b) = (a.norm(), b.norm());
    let c = a.cross(b);
    let s = c.len();
    if s < 1e-9 {
        if a.dot(b) > 0.0 {
            return Q::ID;
        }
        let o = if a.x.abs() < 0.9 { V3::X } else { V3::Y };
        return Q::axis_angle(a.cross(o).norm(), std::f64::consts::PI);
    }
    Q::axis_angle(c * (1.0 / s), s.atan2(a.dot(b)))
}

fn weapon_q(m: &Model, k: &Key) -> Q {
    fk(m, k.px, k.pq, &k.rel)[WEAPON].1
}

fn fk_tip(m: &Model, k: &Key) -> V3 {
    let p = fk(m, k.px, k.pq, &k.rel);
    p[WEAPON].0 + p[WEAPON].1.rot(m.tip)
}

fn wind(n: &str) -> bool {
    matches!(n, "windup" | "cock" | "coil" | "anticipation")
}

/// Blocking pass on the plan's keys (before `animate` and `bake`): the weapon welded in the hand; the wind-up sized to
/// the persona's telegraph (the coil keys' tips scaled toward the guard tip); the hips and the chest coiled against
/// the blow, carrying the weapon.
pub fn shape_keys(m: &Model, s: &Spec, pl: &mut Plan) {
    let sh = shape(s);
    let gj = m.joints.len() - 1;
    for k in pl.keys.iter_mut().chain(pl.via.iter_mut().flatten()) {
        k.rel[gj] = m.weld;
    }
    let Some(fi) = s.beats.iter().position(|b| role(&b.name) == Role::Commit) else { return };
    for i in 0..fi {
        if role(&s.beats[i].name) == Role::Coil {
            pl.via[i] = None;
        }
    }
    let (hold_tip, strike_tip) = (pl.keys[fi].tip, pl.keys[fi + 1].goal_tip);
    let tx = ((hold_tip.x - strike_tip.x) / 0.35).tanh();
    let yaw = sh.coil_yaw * (0.8 * tx - 0.4 * (1.0 - tx.abs()));
    let pitch = -sh.coil_pitch * ((hold_tip.y - strike_tip.y) / 0.6).tanh();
    let coil = |k: &mut Key, w: f64| {
        k.pq = canon(Q::yaw(0.4 * yaw * w) * Q::axis_angle(V3::X, 0.4 * pitch * w) * k.pq);
        for j in 0..2 {
            k.rel[j] = (k.rel[j] * Q::axis_angle(V3::Y, 0.3 * yaw * w) * Q::axis_angle(V3::X, 0.3 * pitch * w)).norm();
        }
    };
    let t0 = pl.keys[0].tip;
    let nm = Norms::default();
    // the telegraph: the persona's, but no bigger than the strike/wind-up ratio allows (a wind-up path of
    // 1.2 x its chord at 1.2 x its mean speed must stay under the contact speed / 4.5)
    let moving: f64 = (0..fi).filter(|&i| wind(&s.beats[i].name)).map(|i| s.beats[i].frames as f64 - dip_lead(s, &sh, i)).sum();
    let chord = contact_speed(s, &sh) / 4.5 * (moving / FPS) / (1.2 * 1.2);
    let tel = (6.0 * (nm.of("telegraph_deg_6m", &s.class)[2] * sh.tele).to_radians().tan()).min(chord).max(6.0 * (nm.of("telegraph_deg_6m", &s.class)[0] * 1.15).to_radians().tan());
    let arm: Vec<usize> = m.joints.iter().enumerate().filter(|(_, j)| j.group.arm() && j.name.ends_with(".R")).map(|(i, _)| i).collect();
    let guard = pl.keys[0].rel.clone();
    let size = |k: &mut Key, base: &[Q], sg: f64| {
        for &j in &arm {
            k.rel[j] = canon(guard[j].slerp(base[j], sg));
        }
    };
    let mut hold = pl.keys[fi].clone();
    coil(&mut hold, 1.0);
    let base = hold.rel.clone();
    let js = arm[0];
    let share = 0.42 + 0.12 * s.persona.aggression.clamp(0.0, 1.0);
    let mut cw = 1.0f64;
    let mut sig = 1.0;
    for _ in 0..2 {
        let (mut lo, mut hi) = (0.25f64, 1.4f64);
        for _ in 0..24 {
            let mid = 0.5 * (lo + hi);
            let mut h = pl.keys[fi].clone();
            coil(&mut h, cw);
            size(&mut h, &base, mid);
            if (fk_tip(m, &h) - t0).len() < tel { lo = mid } else { hi = mid }
        }
        sig = 0.5 * (lo + hi);
        let mut h = pl.keys[fi].clone();
        size(&mut h, &base, sig);
        let h2 = (guard[js].conj() * h.rel[js]).angle();
        let own = (pl.keys[0].pq.conj() * pl.keys[fi].pq).angle();
        let want = (share / (1.0 - share) * h2 - own).max(0.0);
        cw = (want / (yaw * yaw + pitch * pitch).sqrt().max(1e-3)).clamp(0.2, 2.0);
    }
    let _ = &mut hold;
    for i in 0..fi {
        if role(&s.beats[i].name) != Role::Coil {
            continue;
        }
        let k = &mut pl.keys[i + 1];
        coil(k, cw);
        let b = k.rel.clone();
        size(k, &b, sig);
        k.tip = fk_tip(m, k);
        k.goal_tip = k.tip;
        if let Some(v) = pl.via[i].as_mut() {
            coil(v, 0.5 * cw);
            let b = v.rel.clone();
            size(v, &b, sig);
            v.tip = fk_tip(m, v);
            v.goal_tip = v.tip;
        }
    }
}

/// the contact speed the strike is solved for: the standard's centre x the persona's hardness; a quick attack snaps
/// harder (its 3-5 frame wind-up must still read 3x slower), capped inside the band
pub fn contact_speed(s: &Spec, sh: &Shape) -> f64 {
    let nm = Norms::default();
    let wc = if grammar(&s.weapon).class == "greatweapon" { "great" } else { "sword" };
    let b = nm.of("intent_contact_mps", wc);
    let q = if matches!(s.class.as_str(), "quick") { 1.25 } else { 1.0 };
    (b[2] * sh.hard * q).min(0.95 * b[1])
}

/// the frames the weapon's anticipation dip takes at the start of a wind-up (none in a wind-up under 6 frames: a
/// quick attack has no time to spare against its strike/wind-up ratio)
fn dip_lead(s: &Spec, sh: &Shape, i: usize) -> f64 {
    let nf = s.beats[i].frames as f64;
    if nf < 6.0 { 0.0 } else { sh.coil_lead.min(nf / 4.0) }
}

/// one beat's motion: tip and grip paths (the dip, if any, is its own sub-path), the strike's rate and contact
struct BeatPlan {
    tip: Path,
    /// the weapon's world rotation at the beat's start, via and end keys (the roll and the blade direction)
    wq: (Q, Option<Q>, Q),
    dip: Option<Path>,
    follow: Option<Vec<f64>>,
    hold: bool,
    /// a strike: Some(k) = the late exponential with rate k into the follow; None + rho = a chained strike whose
    /// weapon peaks at rho of the beat (its contact) and brakes into its key
    k: Option<f64>,
    rho: f64,
}

pub struct Kine {
    beats: Vec<BeatPlan>,
    sh: Shape,
}

/// Breakdowns + spacing: per beat the tip/grip paths, the strike rates solved from the contact speed, the follows.
fn prepare(m: &Model, s: &Spec, pl: &Plan) -> Kine {
    let sh = shape(s);
    let nb = s.beats.len();
    let gl = |k: &Key, commit: bool| if commit { k.goal_tip } else { k.tip };
    let first_wind = s.beats.iter().position(|b| wind(&b.name));
    let mut ctl: Vec<(Vec<V3>, Vec<V3>, bool)> = Vec::new();
    let mut dips = Vec::new();
    let mut start_t = pl.keys[0].tip;
    for i in 0..nb {
        let name = s.beats[i].name.as_str();
        let hold = matches!(name, "hold" | "delay");
        let et = gl(&pl.keys[i + 1], role(name) == Role::Commit);
        let mut ct = vec![start_t];
        if let Some(v) = pl.via[i].as_ref() {
            ct.push(v.tip);
        }
        let et = if hold && (et - start_t).len() < 0.02 {
            // the moving hold creeps on along the wind-up's arrival
            let back = ctl.last().and_then(|c: &(Vec<V3>, Vec<V3>, bool)| c.0.iter().rev().nth(1).copied()).unwrap_or(start_t);
            let d = (start_t - back).len();
            start_t + if d > 1e-4 { (start_t - back) * (sh.drift / d) } else { V3::ZERO }
        } else {
            et
        };
        ct.push(et);
        let lead = dip_lead(s, &sh, i);
        let dip = (Some(i) == first_wind && sh.dip > 1e-4 && lead > 0.0).then(|| {
            let away = (start_t - ct[1]).norm();
            let dt = start_t + (away * 0.3 - UP).norm() * sh.sink;
            ct[0] = dt;
            Path::new(&[start_t, dt], None, None)
        });
        dips.push(dip);
        ctl.push((ct, Vec::new(), hold));
        start_t = et;
    }
    // tangents run on through the beat ends (not into or out of a hold, not out of a dip)
    let mut beats: Vec<BeatPlan> = Vec::new();
    for i in 0..nb {
        let hold = ctl[i].2;
        let pick = |j: usize, c: usize, back: bool| -> Option<V3> {
            let v = &ctl[j].0;
            let _ = c;
            if back { v.iter().rev().nth(1).copied() } else { v.get(1).copied() }
        };
        let before = |c: usize| if i > 0 && !hold && !ctl[i - 1].2 && dips[i].is_none() { pick(i - 1, c, true) } else { None };
        let after = |c: usize| if i + 1 < nb && !hold && !ctl[i + 1].2 { pick(i + 1, c, false) } else { None };
        let tip = Path::new(&ctl[i].0, before(0), after(0));
        let wq = (weapon_q(m, &pl.keys[i]), pl.via[i].as_ref().map(|v| weapon_q(m, v)), weapon_q(m, &pl.keys[i + 1]));
        beats.push(BeatPlan { tip, wq, dip: None, follow: None, hold, k: None, rho: 0.6 });
    }
    for (b, d) in beats.iter_mut().zip(dips) {
        b.dip = d;
    }
    // strikes: the rate that lands the contact on the persona's contact speed (the standard's centre x hard)
    let vt = contact_speed(s, &sh);
    for i in 0..nb {
        if !is_strike(&s.beats[i].name) {
            continue;
        }
        let nf = (s.beats[i].frames.max(2) - 1) as f64;
        let into_strike = i + 1 < nb && is_strike(&s.beats[i + 1].name);
        let (sc, dist) = s.victim.map(|v| beats[i].tip.contact(v)).unwrap_or((1.0, f64::MAX));
        if into_strike {
            // the weapon peaks where it passes the victim, then brakes into the swing's end
            let target = if dist < VICTIM_R + 0.06 { sc.clamp(0.2, 0.9) } else { 0.6 };
            let (mut lo, mut hi) = (0.15f64, 0.95f64);
            for _ in 0..30 {
                let mid = 0.5 * (lo + hi);
                if bell(mid, mid, 1.0) < target { lo = mid } else { hi = mid }
            }
            beats[i].rho = 0.5 * (lo + hi);
        } else {
            let need = vt / (beats[i].tip.len().max(1e-3) * FPS);
            let (mut lo, mut hi) = (0.05f64, 14.0f64);
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if 1.0 - expo(1.0 - 1.0 / nf, mid) < need { lo = mid } else { hi = mid }
            }
            // a snap concentrated into one frame pops the arm: the rate stops at 7 (the contact speed gives way)
            beats[i].k = Some((0.5 * (lo + hi)).min(7.0));
        }
    }
    // the follow: the tip and the grip leave the strike at its end speed and settle on the follow key
    for i in 1..nb {
        let Some(k) = beats[i - 1].k else { continue };
        let k: f64 = k;
        if s.beats[i].name != "follow" {
            continue;
        }
        let ns = (s.beats[i - 1].frames.max(2) - 1) as f64;
        let nf = s.beats[i].frames.max(1) as usize + 1;
        let ends = |ps: &Path, pf: &Path, rate: f64| (ps.len() * rate / ns / pf.len().max(1e-3)).min(2.0);
        // the blow lands: the follow leaves at 90 % of the strike's last-frame speed (contact stays the peak)
        let last = sh.snap_mix * (1.0 - expo(1.0 - 1.0 / ns, k)) + (1.0 - sh.snap_mix) * (1.0 - sstep(1.0 - 1.0 / ns));
        let ft = follow_table(ends(&beats[i - 1].tip, &beats[i].tip, 0.9 * last * ns), nf, sh.settle, sh.zeta);
        beats[i].follow = Some(ft);
    }
    Kine { beats, sh }
}

/// the phase of link k (0 legs, 1 hips, 2 chest + neck, 3 shoulder, 4 elbow / grip, 5 wrist / weapon) at beat-local
/// time t: the beat's spacing curve with the link's overlap
fn phase(s: &Spec, sh: &Shape, bp: &BeatPlan, i: usize, k: usize, t: f64) -> f64 {
    let b = &s.beats[i];
    let nf = b.frames.max(1) as f64;
    let u = (t / nf).clamp(0.0, 1.0);
    let name = b.name.as_str();
    if let (Some(ft), true) = (&bp.follow, k >= 5) {
        return table_at(ft, t + 1.0);
    }
    if is_strike(name) {
        let lag = s.chain.min((nf - 1.0) / 4.0).max(0.0);
        let kk = k.max(1) as f64;
        let lead = s.onsets.as_ref().and_then(|o| o.get(k).copied()).map(|x| x.clamp(0.0, (nf - 1.0) * (5.0 - kk) / 4.0)).unwrap_or((5.0 - kk) * lag);
        return match bp.k {
            Some(rate) => {
                let uc = (t / (nf - 1.0).max(1.0)).clamp(0.0, 1.0);
                if k >= 5 {
                    return sh.snap_mix * expo(uc, rate) + (1.0 - sh.snap_mix) * sstep(uc);
                }
                // each link peaks (5 - k) x lag frames before the weapon's contact; the arm links still move at the end
                let rho = ((nf - 1.0 - lead) / nf).clamp(0.2, 0.97);
                bell(u, rho, if k >= 3 { 0.9 } else { 1.0 })
            }
            None => {
                let rho = (bp.rho - lead / nf).clamp(0.12, 0.95);
                bell(u, rho, 1.0)
            }
        };
    }
    if wind(name) {
        // the hips and the chest lead: they finish the coil `coil_lead` frames before the arm
        let lead = dip_lead(s, sh, i);
        let w = if bp.dip.is_some() { if k <= 2 { ((t - 0.5 * lead) / (nf - 0.5 * lead)).clamp(0.0, 1.0) } else { ((t - lead) / (nf - lead)).clamp(0.0, 1.0) } } else { u };
        return effort(w, sh.ramp_up, sh.ramp_dn);
    }
    if name == "recover" {
        // the heavy settle: slow out of the follow, the weight sinks into the guard
        return u * u * u * (u * (u * 6.0 - 15.0) + 10.0);
    }
    sstep(u)
}

/// Two-bone IK from the joint point s0 to the end point `target`: the new world rotation of the upper bone and the
/// hinge angle. The twist about the root-to-target axis is the one nearest the interpolated rotation `qa0` (the
/// swing-twist shortest path), else the previous frame's.
#[allow(clippy::too_many_arguments)]
fn two_bone(s0: V3, target: V3, qa0: Q, u_vec: V3, f_vec: V3, axis: V3, hi: f64, prev: Option<Q>) -> (Q, f64, bool) {
    let (l1, l2) = (u_vec.len(), f_vec.len());
    let want = target - s0;
    let dmax = 0.9995 * (l1 + l2);
    let dmin = (l1 * l1 + l2 * l2 + 2.0 * l1 * l2 * hi.cos()).max(0.0).sqrt() * 1.0005;
    let d = want.len();
    let dc = d.clamp(dmin, dmax);
    let th = ((dc * dc - l1 * l1 - l2 * l2) / (2.0 * l1 * l2)).clamp(-1.0, 1.0).acos().clamp(0.0, hi);
    let w_loc = u_vec + Q::axis_angle(axis, th).rot(f_vec);
    let q1 = (from_to(qa0.rot(w_loc), want) * qa0).norm();
    let n = want.norm();
    let twist = |r: Q| -> Option<f64> {
        let (a, b) = (r.v().dot(n), r.w);
        (a * a + b * b > 0.02).then(|| 2.0 * a.atan2(b))
    };
    let pole = prev.map(|p| p.slerp(qa0, 0.3)).unwrap_or(qa0);
    let tw = twist((pole * q1.conj()).norm()).or_else(|| twist((qa0 * q1.conj()).norm())).unwrap_or(0.0);
    ((Q::axis_angle(n, tw) * q1).norm(), th, d <= dmax)
}

fn hinge(l: &Limit) -> (V3, f64) {
    match *l {
        Limit::Hinge { axis, hi, .. } => (axis, hi),
        _ => (V3::X, 2.5),
    }
}

/// Animate: the frames (0..=total) and the first frame the weapon touches the ground in a commit beat.
pub fn animate(m: &Model, s: &Spec, pl: &Plan) -> (Vec<Frame>, Option<usize>) {
    let kn = prepare(m, s, pl);
    let sh = &kn.sh;
    let total = *pl.ends.last().unwrap() as usize;
    let nb = s.beats.len();
    let jn = |name: &str| m.joints.iter().position(|j| j.name == name).unwrap_or(0);
    let arms = [(jn("shoulder.R"), jn("elbow.R"), jn("wrist.R")), (jn("shoulder.L"), jn("elbow.L"), jn("wrist.L"))];
    let legs = [(jn("hip.R"), jn("knee.R"), jn("ankle.R")), (jn("hip.L"), jn("knee.L"), jn("ankle.L"))];
    let gj = m.joints.len() - 1;
    let ac_g = m.joints[gj].ac;
    let mut prev_a: [Option<Q>; 2] = [None, None];
    let mut prev_l: [Option<Q>; 2] = [None, None];
    let mut frames: Vec<Frame> = Vec::with_capacity(total + 1);
    let mut ground = None;
    let trace = std::env::var("WP_ANIMATOR_TRACE").is_ok();
    // one limb: the end point `target` for the chain (j0 -> j1 -> j2) under the pose; sets the 3 rels
    let limb = |pose: &[(V3, Q)], rel: &mut Vec<Q>, (j0, j1, j2): (usize, usize, usize), target: V3, end_q: Q, prev: &mut Option<Q>| -> bool {
        let (xp, qp) = pose[m.joints[j0].parent];
        let s0 = xp + qp.rot(m.joints[j0].ap);
        let (ax, hi) = hinge(&m.joints[j1].limit);
        let (qu, th, ok) = two_bone(s0, target, pose[m.joints[j0].child].1, m.joints[j1].ap - m.joints[j0].ac, m.joints[j2].ap - m.joints[j1].ac, ax, hi, *prev);
        *prev = Some(qu);
        let qlo = (qu * Q::axis_angle(ax, th)).norm();
        rel[j0] = canon(qp.conj() * qu);
        rel[j1] = canon(Q::axis_angle(ax, th));
        rel[j2] = canon(qlo.conj() * end_q);
        ok
    };
    for f in 0..=total {
        let ft = f as f64;
        let mut i = 0;
        while i + 1 < nb && ft >= pl.ends[i + 1] as f64 {
            i += 1;
        }
        let t = ft - pl.ends[i] as f64;
        let nf = s.beats[i].frames.max(1) as f64;
        let u = (t / nf).clamp(0.0, 1.0);
        let name = s.beats[i].name.as_str();
        let (a, b) = (&pl.keys[i], &pl.keys[i + 1]);
        let via = pl.via[i].as_ref();
        let bp = &kn.beats[i];
        let ph: Vec<f64> = (0..6).map(|k| phase(s, sh, bp, i, k, t)).collect();
        let qm = |x: Q, v: Option<Q>, y: Q, w: f64| match v {
            Some(v) => x.slerp(v, w).slerp(v.slerp(y, w), w),
            None => x.slerp(y, w),
        };
        let mut rel: Vec<Q> = m.joints.iter().enumerate().map(|(j, jt)| qm(a.rel[j], via.map(|k| k.rel[j]), b.rel[j], ph[(link_of(jt.group) as usize).min(5)])).collect();
        rel[gj] = m.weld;
        let w1 = ph[1];
        let mut px = match via {
            Some(v) => a.px.lerp(v.px, w1).lerp(v.px.lerp(b.px, w1), w1),
            None => a.px.lerp(b.px, w1),
        };
        let pq = canon(qm(a.pq, via.map(|k| k.pq), b.pq, w1));
        if bp.dip.is_some() {
            // the hips sink into the anticipation and rise out of it into the coil
            let lead = dip_lead(s, sh, i);
            px.y -= sh.sink * if t < lead { sstep(t / lead) } else { 1.0 - sstep((t - lead) / (nf - lead).max(1.0)) };
        }
        // feet: planted on their key, or stepping on an arc over the legs' phase
        let mut feet = [(a.feet[0], a.feet_q[0]), (a.feet[1], a.feet_q[1])];
        for (fo, ft_) in feet.iter_mut().enumerate() {
            if pl.swing[i][fo] {
                let w = if is_strike(name) { sstep(u / 0.7) } else { ph[0] };
                let lift = 0.05 * m.h * (std::f64::consts::PI * w).sin();
                *ft_ = (a.feet[fo].lerp(b.feet[fo], w) + UP * lift, a.feet_q[fo].slerp(b.feet_q[fo], w));
            }
        }
        let ankle = |fo: usize| {
            let (sp, sq) = feet[fo];
            let xf = sp - sq.rot(m.sole[fo]);
            (xf + sq.rot(m.joints[legs[fo].2].ac), sq)
        };
        // the weapon: tip and grip on their paths (the dip first), the roll from the interpolated weapon
        // the weapon drags: in a strike its rotation runs up to `drag` frames behind the tip and snaps through at
        // contact (the snap pose: the blade lags most just before the blow)
        let drag = if bp.k.is_some() { sh.drag * (std::f64::consts::PI * u.powf(1.5)).sin().max(0.0) } else { 0.0 };
        let (mut tip, wph) = if let Some(dt) = &bp.dip {
            let lead = dip_lead(s, sh, i);
            if t < lead { (dt.at(sstep(t / lead)), 0.0) } else { (bp.tip.at(ph[5]), ph[5]) }
        } else if let Some(ftb) = &bp.follow {
            let x = table_at(ftb, t + 1.0);
            (bp.tip.at(x), x)
        } else if bp.hold {
            let tw = if sh.twitch > 0.0 {
                let (t1, t2) = twitch(ft, 7);
                (v3(t1, 0.0, t2) * sh.twitch) * (std::f64::consts::PI * u).sin()
            } else {
                V3::ZERO
            };
            (bp.tip.at(sstep(u)) + tw, sstep(u))
        } else {
            (bp.tip.at(ph[5]), if drag > 0.0 { phase(s, sh, bp, i, 5, (t - drag).max(0.0)) } else { ph[5] })
        };
        tip.y = tip.y.max(0.02);
        let _ = (wph, &bp.wq);
        let qw0 = fk(m, px, pq, &rel)[WEAPON].1;
        let weapon = |tip: V3| -> (V3, Q) { (tip - qw0.rot(m.tip), qw0) };
        let (mut xw, mut qw) = weapon(tip);
        {
            // reach: the hips carry the shoulder toward a hand the arm cannot reach (up to 0.3 m), then the legs
            let (j0, j1, j2) = arms[0];
            let qh = (qw * m.weld.conj()).norm();
            let wp = xw + qw.rot(ac_g) + qh.rot(m.joints[j2].ac);
            let pose0 = fk(m, px, pq, &rel);
            let (xp, qp) = pose0[m.joints[j0].parent];
            let sp = xp + qp.rot(m.joints[j0].ap);
            let lmax = 0.97 * ((m.joints[j1].ap - m.joints[j0].ac).len() + (m.joints[j2].ap - m.joints[j1].ac).len());
            let ex = (wp - sp).len() - lmax;
            if ex > 0.0 {
                let d = (wp - sp).norm();
                px += v3(d.x, 0.4 * d.y, d.z) * ex.min(0.3);
            }
        }
        // the hips drop where a leg would over-stretch (the feet stay exact; no locked knees)
        let mut drop = 0.0f64;
        for (fo, lg) in legs.iter().enumerate() {
            let (jh, jk, ja) = *lg;
            let lmax = 0.985 * ((m.joints[jk].ap - m.joints[jh].ac).len() + (m.joints[ja].ap - m.joints[jk].ac).len());
            let hp = px + pq.rot(m.joints[jh].ap);
            let (ap, _) = ankle(fo);
            let hz = (hp - ap).flat().len();
            if hz < lmax {
                drop = drop.max(hp.y - (ap.y + (lmax * lmax - hz * hz).sqrt()));
            }
        }
        px.y -= drop.clamp(0.0, 0.3);
        let pose = fk(m, px, pq, &rel);
        let arm_r = |rel: &mut Vec<Q>, xw: V3, qw: Q, prev: &mut Option<Q>| {
            let qh = (qw * m.weld.conj()).norm();
            let xh = xw + qw.rot(ac_g);
            limb(&pose, rel, arms[0], xh + qh.rot(m.joints[arms[0].2].ac), qh, prev)
        };
        let mut reach = arm_r(&mut rel, xw, qw, &mut prev_a[0]);
        // the ground: the weapon rests on it, never in it (a contact, not a clamp on the motion)
        let pen = m.touches.iter().filter(|tc| tc.body == WEAPON).map(|tc| tc.pen(xw, qw)).fold(f64::MIN, f64::max);
        if pen > 0.0 {
            tip.y += pen + 0.002;
            (xw, qw) = weapon(tip);
            reach = arm_r(&mut rel, xw, qw, &mut prev_a[0]);
        }
        if ground.is_none() && role(name) == Role::Commit && m.touches.iter().any(|tc| tc.body == WEAPON && tc.pen(xw, qw) > -0.005) {
            ground = Some(f);
        }
        // the second hand on the hilt
        if let Some(gl) = m.grip_l {
            let p2 = fk(m, px, pq, &rel);
            let qhl = p2[HAND_L].1;
            limb(&p2, &mut rel, arms[1], xw + qw.rot(gl) + qhl.rot(m.joints[arms[1].2].ac), qhl, &mut prev_a[1]);
        }
        // the legs: the feet exactly on their plants
        for (fo, lg) in legs.iter().enumerate() {
            let (ap, sq) = ankle(fo);
            limb(&pose, &mut rel, *lg, ap, sq, &mut prev_l[fo]);
        }
        // the eyes on the victim's head (not in a flail)
        let mut key = Key { px, pq, rel, feet: a.feet, feet_q: a.feet_q, goal_tip: tip, tip };
        if let Some(v) = s.victim {
            look_at(m, &mut key, v + UP * VICTIM_HEAD);
        }
        let gap_l = m.grip_l.map(|g| {
            let p = fk(m, key.px, key.pq, &key.rel);
            ((p[WEAPON].0 + p[WEAPON].1.rot(g)) - p[HAND_L].0).len()
        });
        if trace {
            let p = fk(m, key.px, key.pq, &key.rel);
            let at = p[WEAPON].0 + p[WEAPON].1.rot(m.tip);
            let d = |j: usize| frames.last().map(|fr| (fr.rel[j].conj() * key.rel[j]).angle().to_degrees()).unwrap_or(0.0);
            let e = |v: V3| format!("{:5.2}{:5.2}{:5.2}", v.x, v.y, v.z);
            let sp = frames.last().map(|fr| {
                let q = fk(m, fr.px, fr.pq, &fr.rel);
                (at - (q[WEAPON].0 + q[WEAPON].1.rot(m.tip))).len() * FPS
            });
            eprintln!("k{f:3} {name:8} ph {:4.2} {:4.2} {:4.2} tip {} v {:5.1} err {:4.2} reach {} | dS {:5.1} dE {:5.1} dW {:5.1} dSL {:5.1} dEL {:5.1} dN {:5.1} dHR {:5.1}",
                ph[1], ph[4], ph[5], e(at), sp.unwrap_or(0.0), (at - tip).len(), reach as u8, d(arms[0].0), d(arms[0].1), d(arms[0].2), d(arms[1].0), d(arms[1].1), d(2), d(legs[0].0));
        }
        frames.push(Frame { px: key.px, pq: key.pq, rel: key.rel, grip: [0.0, gap_l.unwrap_or(0.0)] });
    }
    secondary(m, s, &mut frames);
    (frames, ground)
}

/// The secondary layer (Direction 4 item 6): XPBD on top of the primary motion for the free arm (one-handed weapons)
/// and the head. The chest is kinematic (the primary pose, interpolated per substep); each joint is a compliant
/// angular spring toward its primary rotation (plus the rot twitch) with a damping-ratio floor, so the limbs lag,
/// overshoot and jiggle but never spin or pop. No gravity: the primary pose already carries the weight.
pub fn secondary(m: &Model, s: &Spec, frames: &mut [Frame]) {
    use super::xpbd::{damp, integrate, link, turn, velocities, Rb, K as XK};
    if frames.len() < 3 {
        return;
    }
    let free_arm = m.grip_l.is_none();
    let js: Vec<usize> = m.joints.iter().enumerate().filter(|(_, j)| j.group == Group::Neck || (free_arm && matches!(j.group, Group::Shoulder | Group::Elbow) && j.name.ends_with(".L"))).map(|(i, _)| i).collect();
    let rot = s.persona.rot.clamp(0.0, 1.0);
    // natural frequency (Hz) and the damping-ratio floor: rot loosens the spring, never the damper
    let spec = |j: usize| -> (f64, f64) {
        if m.joints[j].group == Group::Neck { (11.0 - 3.0 * rot, 0.8) } else { ((7.0 - 3.5 * rot) * if s.persona.dead_arm { 0.5 } else { 1.0 }, 0.7) }
    };
    let pose_of = |f: &Frame| fk(m, f.px, f.pq, &f.rel);
    let p0 = pose_of(&frames[0]);
    let mut bs: Vec<Rb> = m.segs.iter().zip(&p0).map(|(sg, &(x, q))| Rb::new(x, q, sg.mass.max(1e-3), sg.inertia)).collect();
    let dynamic: Vec<usize> = js.iter().map(|&j| m.joints[j].child).collect();
    for (b, r) in bs.iter_mut().enumerate() {
        if !dynamic.contains(&b) {
            r.inv_m = 0.0;
            r.inv_i = V3::ZERO;
        }
    }
    let sub = 16usize;
    let h = 1.0 / (FPS * sub as f64);
    let one = v3(1.0, 1.0, 1.0);
    for f in 0..frames.len() - 1 {
        let (pa, pb) = (pose_of(&frames[f]), pose_of(&frames[f + 1]));
        for k in 0..sub {
            let a = (k + 1) as f64 / sub as f64;
            integrate(&mut bs, V3::ZERO, h);
            for (b, r) in bs.iter_mut().enumerate() {
                if !dynamic.contains(&b) {
                    r.x = pa[b].0.lerp(pb[b].0, a);
                    r.q = pa[b].1.slerp(pb[b].1, a);
                }
            }
            for &j in &js {
                let jt = &m.joints[j];
                link(&mut bs, Some(jt.parent), jt.ap, jt.child, jt.ac, XK::HARD, h, one);
            }
            for &j in &js {
                let jt = &m.joints[j];
                let mut target = frames[f].rel[j].slerp(frames[f + 1].rel[j], a);
                if rot > 0.0 {
                    let (t1, t2) = twitch(f as f64 + a, j);
                    let amp = if jt.group == Group::Neck { 0.04 } else { 0.18 } * rot;
                    target = (target * Q::axis_angle(V3::X, amp * t1) * Q::axis_angle(V3::Z, amp * t2)).norm();
                }
                let want = bs[jt.parent].q * target;
                let phi = (want * bs[jt.child].q.conj()).log();
                let (hz, _) = spec(j);
                let w = 2.0 * std::f64::consts::PI * hz;
                let ii = m.segs[jt.child].inertia;
                let kk = ii.x.max(ii.y).max(ii.z) * w * w * 3.0;
                turn(&mut bs, Some(jt.parent), jt.child, phi, XK::soft(1.0 / kk.max(1e-6)), h);
            }
            velocities(&mut bs, h);
            for &j in &js {
                let jt = &m.joints[j];
                let (hz, zeta) = spec(j);
                let mu = 2.0 * zeta * 2.0 * std::f64::consts::PI * hz;
                damp(&mut bs, jt.parent, jt.child, mu, h, f64::MAX, V3::ZERO);
            }
        }
        for &j in &js {
            let jt = &m.joints[j];
            frames[f + 1].rel[j] = canon(frames[f + 1].rel[j].slerp(bs[jt.parent].q.conj() * bs[jt.child].q, SECONDARY_MIX));
        }
    }
}
