//! Plain f64 vectors and quaternions, shared by every module that does not need derivatives.
//!
//! A vector is `[x, y, z]`. A quaternion is `[x, y, z, w]` (the engine's order). `qmul(a, b)` is "b first, then
//! a", as in the engine. Angles are radians. `split` and `join` are the Animation Kit's own way of reading a
//! joint's turn as three angles (a twist about the bone and two swings): they are a port of `Rig::split` and
//! `Rig::join` in the engine's src/anim/rig.rs and must stay equal to them, because joint limits are written
//! in those angles.

pub type V3 = [f64; 3];
pub type Q4 = [f64; 4];

pub const ZERO: V3 = [0.0, 0.0, 0.0];
pub const X: V3 = [1.0, 0.0, 0.0];
pub const Y: V3 = [0.0, 1.0, 0.0];
pub const Z: V3 = [0.0, 0.0, 1.0];
pub const IDENT: Q4 = [0.0, 0.0, 0.0, 1.0];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}

pub fn dist(a: V3, b: V3) -> f64 {
    len(sub(a, b))
}

/// The vector at length one; a vector of no length stays zero
pub fn unit(a: V3) -> V3 {
    let l = len(a);
    if l < 1e-12 { ZERO } else { scale(a, 1.0 / l) }
}

pub fn lerp(a: V3, b: V3, t: f64) -> V3 {
    add(a, scale(sub(b, a), t))
}

/// `a` after `b` (Hamilton product)
pub fn qmul(a: Q4, b: Q4) -> Q4 {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// The opposite turn (for a unit quaternion)
pub fn qconj(q: Q4) -> Q4 {
    [-q[0], -q[1], -q[2], q[3]]
}

pub fn qnorm(q: Q4) -> Q4 {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if l < 1e-12 { IDENT } else { [q[0] / l, q[1] / l, q[2] / l, q[3] / l] }
}

/// The vector `v` turned by `q`
pub fn qrot(q: Q4, v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, q[3])), cross(u, t))
}

/// A turn of `angle` about `axis` (the axis is made unit length)
pub fn qaxis(axis: V3, angle: f64) -> Q4 {
    let a = unit(axis);
    let (s, c) = (0.5 * angle).sin_cos();
    [a[0] * s, a[1] * s, a[2] * s, c]
}

/// A rotation vector (axis times angle) as a quaternion
pub fn qexp(r: V3) -> Q4 {
    let th = len(r);
    if th < 1e-9 {
        return qnorm([0.5 * r[0], 0.5 * r[1], 0.5 * r[2], 1.0]);
    }
    let s = (0.5 * th).sin() / th;
    [r[0] * s, r[1] * s, r[2] * s, (0.5 * th).cos()]
}

/// A quaternion as a rotation vector (axis times angle), the short way round (angle 0..pi)
pub fn qlog(q: Q4) -> V3 {
    let q = if q[3] < 0.0 { [-q[0], -q[1], -q[2], -q[3]] } else { q };
    let u = [q[0], q[1], q[2]];
    let s = len(u);
    if s < 1e-9 {
        return scale(u, 2.0);
    }
    scale(u, 2.0 * s.atan2(q[3]) / s)
}

/// From `a` to `b` the short way, `t` in 0..1
pub fn qslerp(a: Q4, b: Q4, t: f64) -> Q4 {
    let d = qmul(b, qconj(a));
    qnorm(qmul(qexp(scale(qlog(d), t)), a))
}

/// The shortest turn that takes direction `from` to direction `to`
pub fn qbetween(from: V3, to: V3) -> Q4 {
    let (a, b) = (unit(from), unit(to));
    let d = dot(a, b);
    if d > 1.0 - 1e-12 {
        return IDENT;
    }
    if d < -1.0 + 1e-12 {
        // opposite: any axis square to `a` will do
        let p = if a[0].abs() < 0.9 { X } else { Y };
        return qaxis(cross(a, p), std::f64::consts::PI);
    }
    let c = cross(a, b);
    qnorm([c[0], c[1], c[2], 1.0 + d])
}

/// The angle between two orientations (0..pi)
pub fn qangle(a: Q4, b: Q4) -> f64 {
    len(qlog(qmul(b, qconj(a))))
}

/// Which of x, y, z a direction mostly points along (0, 1, 2)
pub fn dominant(axis: V3) -> usize {
    let (x, y, z) = (axis[0].abs(), axis[1].abs(), axis[2].abs());
    if x >= y && x >= z {
        0
    } else if y >= z {
        1
    } else {
        2
    }
}

/// A joint's turn as three angles: the one at index `ax` is the twist about that axis, the other two are the
/// swing's rotation-vector parts. Big turns never flip the way Euler angles do. (Port of the kit's `Rig::split`.)
pub fn split(ax: usize, q: Q4) -> [f64; 3] {
    let q = if q[3] < 0.0 { [-q[0], -q[1], -q[2], -q[3]] } else { q };
    let e = [X, Y, Z][ax];
    let s = q[0] * e[0] + q[1] * e[1] + q[2] * e[2];
    let twist = if s * s + q[3] * q[3] < 1e-12 { IDENT } else { qnorm([e[0] * s, e[1] * s, e[2] * s, q[3]]) };
    let swing = qmul(q, qconj(twist));
    let mut v = qlog(swing);
    v[ax] = 2.0 * s.atan2(q[3]);
    v
}

/// The turn that `split` reads as `v` (port of the kit's `Rig::join`)
pub fn join(ax: usize, v: [f64; 3]) -> Q4 {
    let e = [X, Y, Z][ax];
    let mut r = v;
    r[ax] = 0.0;
    qmul(qexp(r), qaxis(e, v[ax]))
}

/// A small seeded random source (xorshift): the crate never asks the system for randomness
#[derive(Clone, Debug)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// 0 up to (not including) 1
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// Bell-shaped, mean 0, spread 1
    pub fn gauss(&mut self) -> f64 {
        let (a, b) = (self.unit().max(1e-300), self.unit());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: V3, b: V3, eps: f64) -> bool {
        dist(a, b) < eps
    }

    #[test]
    fn a_quarter_turn_about_y_takes_z_to_x() {
        let q = qaxis(Y, std::f64::consts::FRAC_PI_2);
        assert!(near(qrot(q, Z), X, 1e-12));
        assert!(near(qrot(qmul(q, q), Z), scale(Z, -1.0), 1e-12));
    }

    #[test]
    fn exp_and_log_undo_each_other() {
        let mut r = Rng::new(7);
        for _ in 0..200 {
            let v = [r.range(-1.5, 1.5), r.range(-1.5, 1.5), r.range(-1.5, 1.5)];
            assert!(near(qlog(qexp(v)), v, 1e-9));
        }
        assert!(near(qlog(qexp([1e-11, 0.0, 0.0])), [1e-11, 0.0, 0.0], 1e-15));
    }

    #[test]
    fn split_and_join_undo_each_other() {
        let mut r = Rng::new(11);
        for ax in 0..3 {
            for _ in 0..200 {
                let v = [r.range(-1.2, 1.2), r.range(-1.2, 1.2), r.range(-1.2, 1.2)];
                let back = split(ax, join(ax, v));
                assert!(near(back, v, 1e-9), "axis {ax}: {v:?} came back as {back:?}");
            }
        }
    }

    #[test]
    fn between_and_slerp() {
        let q = qbetween(Y, X);
        assert!(near(qrot(q, Y), X, 1e-12));
        assert!(near(qrot(qbetween(Y, scale(Y, -1.0)), Y), scale(Y, -1.0), 1e-9));
        let h = qslerp(IDENT, q, 0.5);
        assert!((qangle(IDENT, h) - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
    }
}
