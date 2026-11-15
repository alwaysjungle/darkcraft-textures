//! XPBD rigid bodies (after Mueller et al. 2020, "Detailed Rigid Body Simulation with XPBD"), std only:
//! positional links, angular turns (drives and limits), ground contact with static and dynamic friction, and
//! joint damping. One iteration per substep in a fixed order, so a solve is bit-deterministic.
use super::math::*;

#[derive(Clone, Copy, Debug)]
pub struct Rb {
    pub x: V3,
    pub q: Q,
    pub v: V3,
    pub w: V3,
    pub xp: V3,
    pub qp: Q,
    pub inv_m: f64,
    /// inverse inertia, body frame (diagonal)
    pub inv_i: V3,
}

impl Rb {
    pub fn new(x: V3, q: Q, m: f64, i: V3) -> Rb {
        Rb { x, q, v: V3::ZERO, w: V3::ZERO, xp: x, qp: q, inv_m: 1.0 / m, inv_i: v3(1.0 / i.x, 1.0 / i.y, 1.0 / i.z) }
    }
    /// world inverse inertia times v
    pub fn iw(&self, v: V3) -> V3 {
        self.q.rot(self.q.conj().rot(v).cmul(self.inv_i))
    }
    /// a body-local point in the world
    pub fn at(&self, l: V3) -> V3 {
        self.x + self.q.rot(l)
    }
    fn gw(&self, r: V3, n: V3) -> f64 {
        let rn = r.cross(n);
        self.inv_m + rn.dot(self.iw(rn))
    }
    fn push(&mut self, r: V3, p: V3) {
        self.x += p * self.inv_m;
        let d = self.iw(r.cross(p));
        self.q = self.q.integrate(d);
    }
    fn spin(&mut self, p: V3) {
        let d = self.iw(p);
        self.q = self.q.integrate(d);
    }
}

/// Constraint softness: XPBD compliance (m/N, or rad/(N m)), a cap on |dlambda| per substep (0 = none; a torque or
/// force limit times h^2), and a PBD fraction (1 = full step; the IK uses fractions as weights).
#[derive(Clone, Copy)]
pub struct K {
    pub comp: f64,
    pub cap: f64,
    pub frac: f64,
}

impl K {
    pub const HARD: K = K { comp: 0.0, cap: 0.0, frac: 1.0 };
    pub fn soft(comp: f64) -> K {
        K { comp, cap: 0.0, frac: 1.0 }
    }
    pub fn frac(f: f64) -> K {
        K { comp: 0.0, cap: 0.0, frac: f }
    }
    /// a joint motor: stiffness k (N m/rad) with a strength limit tau (N m)
    pub fn drive(k: f64, tau: f64, h: f64) -> K {
        K { comp: 1.0 / k.max(1e-9), cap: tau * h * h, frac: 1.0 }
    }
    fn dl(&self, c: f64, w: f64, h: f64) -> f64 {
        let d = self.frac * c / (w + self.comp / (h * h));
        if self.cap > 0.0 { d.min(self.cap) } else { d }
    }
}

/// Pull point `la` of body `a` (or the world point `la` when `a` is None) and point `lb` of body `b` together,
/// along the axes kept by `mask`. Returns |dlambda|.
pub fn link(bs: &mut [Rb], a: Option<usize>, la: V3, b: usize, lb: V3, k: K, h: f64, mask: V3) -> f64 {
    let (pa, ra) = match a {
        Some(i) => {
            let r = bs[i].q.rot(la);
            (bs[i].x + r, r)
        }
        None => (la, V3::ZERO),
    };
    let rb = bs[b].q.rot(lb);
    let d = (pa - (bs[b].x + rb)).cmul(mask);
    let c = d.len();
    if c < 1e-11 {
        return 0.0;
    }
    let n = d * (1.0 / c);
    let wa = a.map(|i| bs[i].gw(ra, n)).unwrap_or(0.0);
    let wb = bs[b].gw(rb, n);
    let dl = k.dl(c, wa + wb, h);
    let p = n * dl;
    if let Some(i) = a {
        bs[i].push(ra, -p);
    }
    bs[b].push(rb, p);
    dl
}

/// Rotate body `b` by the world rotation vector `phi` (counter-rotating `a`, if any), as far as `k` allows.
pub fn turn(bs: &mut [Rb], a: Option<usize>, b: usize, phi: V3, k: K, h: f64) -> f64 {
    let th = phi.len();
    if th < 1e-11 {
        return 0.0;
    }
    let n = phi * (1.0 / th);
    let wa = a.map(|i| n.dot(bs[i].iw(n))).unwrap_or(0.0);
    let wb = n.dot(bs[b].iw(n));
    let dl = k.dl(th, wa + wb, h);
    let p = n * dl;
    bs[b].spin(p);
    if let Some(i) = a {
        bs[i].spin(-p);
    }
    dl
}

pub fn integrate(bs: &mut [Rb], g: V3, h: f64) {
    for r in bs.iter_mut() {
        r.xp = r.x;
        r.qp = r.q;
        r.v += g * h;
        r.x += r.v * h;
        r.q = r.q.integrate(r.w * h);
    }
}

pub fn velocities(bs: &mut [Rb], h: f64) {
    for r in bs.iter_mut() {
        r.v = (r.x - r.xp) * (1.0 / h);
        let mut d = r.q * r.qp.conj();
        if d.w < 0.0 {
            d = -d;
        }
        r.w = d.v() * (2.0 / h);
    }
}

/// Joint damping: take a share min(mu h, 1) out of the relative angular velocity's error against `target` (the key
/// pose's own rate, so the motor leads instead of lagging), the impulse capped at `cap`.
pub fn damp(bs: &mut [Rb], a: usize, b: usize, mu: f64, h: f64, cap: f64, target: V3) {
    let dw = bs[b].w - bs[a].w - target;
    let m = dw.len();
    if m < 1e-11 {
        return;
    }
    let n = dw * (1.0 / m);
    let ws = n.dot(bs[a].iw(n)) + n.dot(bs[b].iw(n));
    let p = ((mu * h).min(1.0) * m / ws).min(cap);
    let pv = n * p;
    let (db, da) = (bs[b].iw(pv), bs[a].iw(pv));
    bs[b].w -= db;
    bs[a].w += da;
}

/// Linear damping between point `la` of body `a` and point `lb` of body `b` (relative velocity), capped impulse.
pub fn damp_lin(bs: &mut [Rb], a: usize, la: V3, b: usize, lb: V3, mu: f64, h: f64, cap: f64, target: V3) {
    let (ra, rb) = (bs[a].q.rot(la), bs[b].q.rot(lb));
    let dv = (bs[b].v + bs[b].w.cross(rb)) - (bs[a].v + bs[a].w.cross(ra)) - target;
    let m = dv.len();
    if m < 1e-11 {
        return;
    }
    let n = dv * (1.0 / m);
    let ws = bs[a].gw(ra, n) + bs[b].gw(rb, n);
    let p = n * ((mu * h).min(1.0) * m / ws).min(cap);
    let (da, db) = (bs[a].iw(ra.cross(p)), bs[b].iw(rb.cross(p)));
    bs[b].v -= p * bs[b].inv_m;
    bs[b].w -= db;
    bs[a].v += p * bs[a].inv_m;
    bs[a].w += da;
}

/// Damp one body's velocity toward a world target velocity (the root assist's damper).
pub fn damp_body(bs: &mut [Rb], b: usize, v: V3, w: V3, mu_v: f64, mu_w: f64, h: f64) {
    let r = &mut bs[b];
    r.v += (v - r.v) * (mu_v * h).min(1.0);
    r.w += (w - r.w) * (mu_w * h).min(1.0);
}

/// A ground contact sphere: a body-local centre, a radius and a static friction coefficient.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub body: usize,
    pub local: V3,
    pub r: f64,
    pub mu: f64,
}

impl Touch {
    /// how deep the sphere is below the ground plane y = 0 (negative = clear)
    pub fn pen(&self, x: V3, q: Q) -> f64 {
        self.r - (x + q.rot(self.local)).y
    }
}

/// Ground plane y = 0: push the sphere out, then static friction (undo the point's sideways motion over this
/// substep while it stays inside the friction cone). Returns the normal dlambda (0 = no contact).
pub fn ground(bs: &mut [Rb], t: &Touch, h: f64, friction: bool) -> f64 {
    let _ = h;
    let b = bs[t.body];
    let r = b.q.rot(t.local);
    let pen = t.r - (b.x + r).y;
    if pen <= 0.0 {
        return 0.0;
    }
    let dln = pen / b.gw(r, V3::Y);
    bs[t.body].push(r, V3::Y * dln);
    if friction {
        let b2 = bs[t.body];
        let r2 = b2.q.rot(t.local);
        let dt = ((b2.x + r2) - (b2.xp + b2.qp.rot(t.local))).flat();
        let lt = dt.len();
        if lt > 1e-12 {
            let n = dt * (1.0 / lt);
            let dlt = lt / b2.gw(r2, n);
            if dlt <= t.mu * dln {
                bs[t.body].push(r2, -n * dlt);
            }
        }
    }
    dln
}

/// Velocity pass for a touching sphere: no bounce (normal velocity removed), dynamic friction 0.8 mu.
pub fn ground_vel(bs: &mut [Rb], t: &Touch, dln: f64, h: f64) {
    let b = bs[t.body];
    let r = b.q.rot(t.local);
    let v = b.v + b.w.cross(r);
    let mut p = V3::ZERO;
    if v.y.abs() > 1e-9 {
        p += V3::Y * (-v.y / b.gw(r, V3::Y));
    }
    let vt = v.flat();
    let m = vt.len();
    if m > 1e-9 {
        let n = vt * (1.0 / m);
        let dv = (0.8 * t.mu * dln / h).min(m);
        p += n * (-dv / b.gw(r, n));
    }
    let bb = &mut bs[t.body];
    bb.v += p * bb.inv_m;
    let d = bb.iw(r.cross(p));
    bb.w += d;
}
