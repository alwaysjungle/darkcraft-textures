//! f64 vectors and quaternions for the animator (std only, so a solve is bit-deterministic on one build).
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub const fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub const X: V3 = v3(1.0, 0.0, 0.0);
    pub const Y: V3 = v3(0.0, 1.0, 0.0);
    pub const Z: V3 = v3(0.0, 0.0, 1.0);
    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 1e-12 { self * (1.0 / l) } else { V3::ZERO }
    }
    pub fn cmul(self, o: V3) -> V3 {
        v3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
    pub fn lerp(self, o: V3, t: f64) -> V3 {
        self + (o - self) * t
    }
    /// the horizontal part (y = 0)
    pub fn flat(self) -> V3 {
        v3(self.x, 0.0, self.z)
    }
    pub fn arr(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f64> for V3 {
    type Output = V3;
    fn mul(self, s: f64) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}
impl SubAssign for V3 {
    fn sub_assign(&mut self, o: V3) {
        *self = *self - o;
    }
}

/// A unit quaternion (Hamilton product, rotates column vectors: `q.rot(v)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Q {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Default for Q {
    fn default() -> Q {
        Q::ID
    }
}

impl Q {
    pub const ID: Q = Q { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
    pub fn axis_angle(axis: V3, a: f64) -> Q {
        let n = axis.norm();
        let (s, c) = (a * 0.5).sin_cos();
        Q { x: n.x * s, y: n.y * s, z: n.z * s, w: c }
    }
    /// rotation about +Y (yaw 0 faces +Z, positive turns +Z toward +X)
    pub fn yaw(a: f64) -> Q {
        Q::axis_angle(V3::Y, a)
    }
    /// rotation vector -> quaternion
    pub fn exp(r: V3) -> Q {
        let a = r.len();
        if a < 1e-12 { Q { x: r.x * 0.5, y: r.y * 0.5, z: r.z * 0.5, w: 1.0 }.norm() } else { Q::axis_angle(r, a) }
    }
    pub fn v(self) -> V3 {
        v3(self.x, self.y, self.z)
    }
    /// quaternion -> rotation vector (shortest arc)
    pub fn log(self) -> V3 {
        let q = if self.w < 0.0 { -self } else { self };
        let s = q.v().len();
        if s < 1e-12 { q.v() * 2.0 } else { q.v() * (2.0 * s.atan2(q.w) / s) }
    }
    pub fn angle(self) -> f64 {
        self.log().len()
    }
    pub fn conj(self) -> Q {
        Q { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }
    pub fn dot(self, o: Q) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }
    pub fn norm(self) -> Q {
        let l = self.dot(self).sqrt();
        if l < 1e-12 { Q::ID } else { Q { x: self.x / l, y: self.y / l, z: self.z / l, w: self.w / l } }
    }
    pub fn rot(self, v: V3) -> V3 {
        let u = self.v();
        let t = u.cross(v) * 2.0;
        v + t * self.w + u.cross(t)
    }
    /// shortest-path slerp; t outside 0..1 extrapolates (used for exaggeration)
    pub fn slerp(self, o: Q, t: f64) -> Q {
        (self * Q::exp((self.conj() * o).log() * t)).norm()
    }
    /// q + 0.5 [r, 0] q, renormalised: applies a small world rotation vector r
    pub fn integrate(self, r: V3) -> Q {
        let d = Q { x: r.x, y: r.y, z: r.z, w: 0.0 } * self;
        Q { x: self.x + 0.5 * d.x, y: self.y + 0.5 * d.y, z: self.z + 0.5 * d.z, w: self.w + 0.5 * d.w }.norm()
    }
    pub fn arr(self) -> [f64; 4] {
        [self.x, self.y, self.z, self.w]
    }
}

impl Mul for Q {
    type Output = Q;
    fn mul(self, b: Q) -> Q {
        let a = self;
        Q {
            w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
            x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        }
    }
}
impl Neg for Q {
    type Output = Q;
    fn neg(self) -> Q {
        Q { x: -self.x, y: -self.y, z: -self.z, w: -self.w }
    }
}

pub fn smooth(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
