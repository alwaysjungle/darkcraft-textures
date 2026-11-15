//! Numbers that can carry derivatives, and the vectors, turns and 3x3 matrices built on them.
//!
//! Physics code is written ONCE against `Scalar` and then runs three ways: with plain `f64` (fast, no
//! derivatives), with `ad::Dual<N>` (the slope toward N inputs, carried along) and with `ad::Var` (every
//! operation written on a tape, so the slope toward every input comes from one sweep backward).
//!
//! PUBLIC ITEMS
//! - `trait Scalar`: Copy, Default (zero), Debug. Operators `+ - * /` and unary `-` between two scalars AND
//!   with a plain `f64` on the right (`x * 0.5`), `+= -= *= /=` the same way, `.sum()` over an iterator.
//!   Comparisons (`<`, `>=`, `==`) look at the VALUE only, against a scalar or a plain `f64` (`x > 0.0`).
//!   Required: `cst(f64)` (a constant: no slope, costs nothing), `val()` (the plain value),
//!   `sqrt sin cos exp ln tanh abs atan2 powi`.
//!   Given for free: `min max` (by value: the smaller or larger operand, with its own slope), `zero() one()
//!   sq() recip() sin_cos() tan() asin() acos() clamp_val(lo, hi) finite() is_zero()`.
//!   Implemented for `f64` here, for `Dual<N>` and `Var` in `ad`.
//! - `Vec3<S>` { x, y, z }: `new zero cst(V3) val() axis(i) dot cross len2 len len_soft(eps) unit scale(f64)
//!   lerp mul_each outer skew get(i) finite()`, operators `+ - neg`, `* S`, `/ S`, `+= -= *=`, `v[i]`.
//! - `Quat<S>` { x, y, z, w } (the crate's order `[x, y, z, w]`; `a * b` = b first, then a, as `geom::qmul`):
//!   `new ident cst(Q4) val() vec() conj norm2 norm unit dot short() rotate(v) to_mat() exp(r) log()
//!   axis(axis, angle) slerp(a, b, t) angle_to(b) between(from, to) finite()`, operators `*` and `neg`.
//!   Default = no turn. For joints: `split(ax)` and `join(ax, v)` (the three limit angles, the generic twins
//!   of `geom::split` / `geom::join`) and `angle_about(axis)` (a hinge's angle, the twin of
//!   `spec::hinge_angle`), all with slopes, so limits can be differentiated.
//! - `Mat3<S>` { m: [[S; 3]; 3] }, `m[row][col]`: `zero ident cst val from_rows from_cols diag row col
//!   transpose mul_vec tmul_vec scale(f64) det trace inverse()`, operators `+ - neg`, `* Mat3`, `* Vec3`, `* S`.
//!
//! THINGS TO KNOW
//! - A plain number on the LEFT (`2.0 * x`) only works for the concrete types; in generic code write
//!   `x * 2.0`. A vector or matrix times a plain number is `.scale(2.0)`; `v * s` takes a scalar `s`.
//! - `Quat::exp` and `Quat::log` are exact at every angle and their slopes are right and finite at and near
//!   zero angle: below a small angle they use a short power series (chosen by value), never a division by
//!   the angle. `log` gives the short way round (angle 0..pi) and does not need a unit quaternion.
//! - `rotate` and `to_mat` expect a unit quaternion (as `geom::qrot` does).
//! - Nothing here stops the program on odd input. `get(i)`, `axis(i)`, `row(i)`, `col(i)` with an index
//!   above 2 give the last part. `v[i]` with an index above 2 is a bug in the caller: a debug build stops
//!   with a message, a release build gives z. `Mat3::inverse` gives an `Err` for a flat matrix.
//! - Where a slope does not exist this crate gives 0 instead of infinity or NaN: `sqrt` at exactly 0, `abs`
//!   at exactly 0, `atan2(0, 0)`. So the length of a zero vector has slope 0. `Vec3::unit` of a zero vector
//!   is the zero vector.
//! - `min`, `max`, `clamp_val` and every "which branch" choice go by value: the slope is that of the branch
//!   taken.

use crate::geom::{Q4, V3};
use std::fmt::Debug;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Div, DivAssign, Index, IndexMut, Mul, MulAssign, Neg, Sub, SubAssign};

/// A number physics can be written with: a plain `f64`, or one that carries its slopes along
pub trait Scalar:
    Copy
    + Debug
    + Default
    + PartialOrd
    + PartialOrd<f64>
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
    + Add<f64, Output = Self>
    + Sub<f64, Output = Self>
    + Mul<f64, Output = Self>
    + Div<f64, Output = Self>
    + AddAssign
    + SubAssign
    + MulAssign
    + DivAssign
    + AddAssign<f64>
    + SubAssign<f64>
    + MulAssign<f64>
    + DivAssign<f64>
    + Sum
    + 'static
{
    /// A constant: this value, no slope. Costs nothing (for `Var`: no tape node)
    fn cst(x: f64) -> Self;
    /// The plain value
    fn val(self) -> f64;
    /// Square root. At exactly 0 the slope is given as 0 (it is infinite there)
    fn sqrt(self) -> Self;
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn exp(self) -> Self;
    /// Natural logarithm
    fn ln(self) -> Self;
    fn tanh(self) -> Self;
    /// Size without sign. At exactly 0 the slope is given as 0
    fn abs(self) -> Self;
    /// The angle of the point (x, self), as `f64::atan2`: `y.atan2(x)`. At (0, 0) the slope is given as 0
    fn atan2(self, x: Self) -> Self;
    /// To a whole power (negative powers too)
    fn powi(self, n: i32) -> Self;

    /// The smaller of the two by value (with its own slope); `self` when they are equal
    fn min(self, o: Self) -> Self {
        if o.val() < self.val() { o } else { self }
    }
    /// The larger of the two by value (with its own slope); `self` when they are equal
    fn max(self, o: Self) -> Self {
        if o.val() > self.val() { o } else { self }
    }
    fn zero() -> Self {
        Self::cst(0.0)
    }
    fn one() -> Self {
        Self::cst(1.0)
    }
    /// The square
    fn sq(self) -> Self {
        self * self
    }
    /// One over this
    fn recip(self) -> Self {
        Self::cst(1.0) / self
    }
    fn sin_cos(self) -> (Self, Self) {
        (self.sin(), self.cos())
    }
    fn tan(self) -> Self {
        self.sin() / self.cos()
    }
    /// Inverse sine (for -1..1)
    fn asin(self) -> Self {
        self.atan2((Self::cst(1.0) - self * self).sqrt())
    }
    /// Inverse cosine (for -1..1)
    fn acos(self) -> Self {
        (Self::cst(1.0) - self * self).sqrt().atan2(self)
    }
    /// Held between two plain numbers: below `lo` it is the constant `lo`, above `hi` the constant `hi`
    /// (no slope there), else itself. Never stops the program, whatever the bounds
    fn clamp_val(self, lo: f64, hi: f64) -> Self {
        let v = self.val();
        if v < lo {
            Self::cst(lo)
        } else if v > hi {
            Self::cst(hi)
        } else {
            self
        }
    }
    /// True when the value is a real number (not infinite, not NaN)
    fn finite(self) -> bool {
        self.val().is_finite()
    }
    /// True when this is exactly zero AND has no slope: work on it can be skipped (a structural zero)
    fn is_zero(self) -> bool {
        false
    }
}

impl Scalar for f64 {
    #[inline]
    fn cst(x: f64) -> f64 {
        x
    }
    #[inline]
    fn val(self) -> f64 {
        self
    }
    #[inline]
    fn sqrt(self) -> f64 {
        f64::sqrt(self)
    }
    #[inline]
    fn sin(self) -> f64 {
        f64::sin(self)
    }
    #[inline]
    fn cos(self) -> f64 {
        f64::cos(self)
    }
    #[inline]
    fn exp(self) -> f64 {
        f64::exp(self)
    }
    #[inline]
    fn ln(self) -> f64 {
        f64::ln(self)
    }
    #[inline]
    fn tanh(self) -> f64 {
        f64::tanh(self)
    }
    #[inline]
    fn abs(self) -> f64 {
        f64::abs(self)
    }
    #[inline]
    fn atan2(self, x: f64) -> f64 {
        f64::atan2(self, x)
    }
    #[inline]
    fn powi(self, n: i32) -> f64 {
        f64::powi(self, n)
    }
    #[inline]
    fn min(self, o: f64) -> f64 {
        if o < self { o } else { self }
    }
    #[inline]
    fn max(self, o: f64) -> f64 {
        if o > self { o } else { self }
    }
    #[inline]
    fn recip(self) -> f64 {
        1.0 / self
    }
    #[inline]
    fn is_zero(self) -> bool {
        self == 0.0
    }
}

/// A vector of three scalars: a position, a direction, a force, a turn rate
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3<S> {
    pub x: S,
    pub y: S,
    pub z: S,
}

impl<S: Scalar> Vec3<S> {
    pub fn new(x: S, y: S, z: S) -> Self {
        Vec3 { x, y, z }
    }

    pub fn zero() -> Self {
        Vec3 { x: S::zero(), y: S::zero(), z: S::zero() }
    }

    /// A plain vector as constants (no slope)
    pub fn cst(v: V3) -> Self {
        Vec3 { x: S::cst(v[0]), y: S::cst(v[1]), z: S::cst(v[2]) }
    }

    /// The plain values
    pub fn val(self) -> V3 {
        [self.x.val(), self.y.val(), self.z.val()]
    }

    /// The unit vector along x (0), y (1) or z (2 and above)
    pub fn axis(i: usize) -> Self {
        match i {
            0 => Self::cst([1.0, 0.0, 0.0]),
            1 => Self::cst([0.0, 1.0, 0.0]),
            _ => Self::cst([0.0, 0.0, 1.0]),
        }
    }

    /// Part 0 (x), 1 (y) or 2 and above (z)
    pub fn get(self, i: usize) -> S {
        match i {
            0 => self.x,
            1 => self.y,
            _ => self.z,
        }
    }

    pub fn dot(self, o: Self) -> S {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Vec3 {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }

    /// The length squared (smooth everywhere)
    pub fn len2(self) -> S {
        self.dot(self)
    }

    /// The length. A zero vector has length 0 with slope 0
    pub fn len(self) -> S {
        self.len2().sqrt()
    }

    /// A length that never reaches zero: sqrt(length squared + eps squared). Smooth everywhere; use it
    /// where a slope through zero length is needed (sliding speed, distances that can vanish)
    pub fn len_soft(self, eps: f64) -> S {
        (self.len2() + eps * eps).sqrt()
    }

    /// The vector at length one; a vector of no length (under 1e-12) becomes the zero vector
    pub fn unit(self) -> Self {
        let l = self.len();
        if l.val() < 1e-12 {
            return Self::zero();
        }
        let k = l.recip();
        Vec3 { x: self.x * k, y: self.y * k, z: self.z * k }
    }

    /// Times a plain number
    pub fn scale(self, k: f64) -> Self {
        Vec3 { x: self.x * k, y: self.y * k, z: self.z * k }
    }

    /// From `self` (t = 0) to `o` (t = 1) in a straight line
    pub fn lerp(self, o: Self, t: S) -> Self {
        self + (o - self) * t
    }

    /// Part by part: (x * x, y * y, z * z)
    pub fn mul_each(self, o: Self) -> Self {
        Vec3 { x: self.x * o.x, y: self.y * o.y, z: self.z * o.z }
    }

    /// The matrix `self * o^T` (entry [i][j] = self[i] * o[j])
    pub fn outer(self, o: Self) -> Mat3<S> {
        Mat3 {
            m: [
                [self.x * o.x, self.x * o.y, self.x * o.z],
                [self.y * o.x, self.y * o.y, self.y * o.z],
                [self.z * o.x, self.z * o.y, self.z * o.z],
            ],
        }
    }

    /// The matrix that does a cross product: `v.skew() * w == v.cross(w)`
    pub fn skew(self) -> Mat3<S> {
        let o = S::zero();
        Mat3 { m: [[o, -self.z, self.y], [self.z, o, -self.x], [-self.y, self.x, o]] }
    }

    /// True when all three values are real numbers
    pub fn finite(self) -> bool {
        self.x.finite() && self.y.finite() && self.z.finite()
    }
}

impl<S: Scalar> Add for Vec3<S> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Vec3 { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z }
    }
}

impl<S: Scalar> Sub for Vec3<S> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Vec3 { x: self.x - o.x, y: self.y - o.y, z: self.z - o.z }
    }
}

impl<S: Scalar> Neg for Vec3<S> {
    type Output = Self;
    fn neg(self) -> Self {
        Vec3 { x: -self.x, y: -self.y, z: -self.z }
    }
}

impl<S: Scalar> Mul<S> for Vec3<S> {
    type Output = Self;
    fn mul(self, k: S) -> Self {
        Vec3 { x: self.x * k, y: self.y * k, z: self.z * k }
    }
}

impl<S: Scalar> Div<S> for Vec3<S> {
    type Output = Self;
    fn div(self, k: S) -> Self {
        let r = k.recip();
        Vec3 { x: self.x * r, y: self.y * r, z: self.z * r }
    }
}

impl<S: Scalar> AddAssign for Vec3<S> {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl<S: Scalar> SubAssign for Vec3<S> {
    fn sub_assign(&mut self, o: Self) {
        *self = *self - o;
    }
}

impl<S: Scalar> MulAssign<S> for Vec3<S> {
    fn mul_assign(&mut self, k: S) {
        *self = *self * k;
    }
}

impl<S: Scalar> Sum for Vec3<S> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::zero(), |a, b| a + b)
    }
}

/// `v[0]`, `v[1]`, `v[2]`. Any other index is a bug in the caller: a debug build stops with a message, a
/// release build gives z (as `get` does)
impl<S> Index<usize> for Vec3<S> {
    type Output = S;
    fn index(&self, i: usize) -> &S {
        debug_assert!(i < 3, "a Vec3 has parts 0, 1 and 2, not {i}");
        match i {
            0 => &self.x,
            1 => &self.y,
            _ => &self.z,
        }
    }
}

impl<S> IndexMut<usize> for Vec3<S> {
    fn index_mut(&mut self, i: usize) -> &mut S {
        debug_assert!(i < 3, "a Vec3 has parts 0, 1 and 2, not {i}");
        match i {
            0 => &mut self.x,
            1 => &mut self.y,
            _ => &mut self.z,
        }
    }
}

/// Below this (angle squared for `exp`, tangent of the half angle squared for `log`) the power series is
/// used. At 1e-6 the terms left out are under 1e-24 of the result, far below what an f64 can hold, and
/// the closed form above it is still exact, so both branches agree to the last digit where they meet.
const SERIES_BELOW: f64 = 1e-6;

/// A turn in space as a quaternion `[x, y, z, w]`. `a * b` means "b first, then a" (as `geom::qmul`)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat<S> {
    pub x: S,
    pub y: S,
    pub z: S,
    pub w: S,
}

/// No turn
impl<S: Scalar> Default for Quat<S> {
    fn default() -> Self {
        Self::ident()
    }
}

impl<S: Scalar> Quat<S> {
    pub fn new(x: S, y: S, z: S, w: S) -> Self {
        Quat { x, y, z, w }
    }

    /// No turn
    pub fn ident() -> Self {
        Quat { x: S::zero(), y: S::zero(), z: S::zero(), w: S::one() }
    }

    /// A plain quaternion `[x, y, z, w]` as constants (no slope)
    pub fn cst(q: Q4) -> Self {
        Quat { x: S::cst(q[0]), y: S::cst(q[1]), z: S::cst(q[2]), w: S::cst(q[3]) }
    }

    /// The plain values `[x, y, z, w]`
    pub fn val(self) -> Q4 {
        [self.x.val(), self.y.val(), self.z.val(), self.w.val()]
    }

    /// The vector part (x, y, z)
    pub fn vec(self) -> Vec3<S> {
        Vec3 { x: self.x, y: self.y, z: self.z }
    }

    /// The opposite turn (for a unit quaternion)
    pub fn conj(self) -> Self {
        Quat { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }

    pub fn dot(self, o: Self) -> S {
        self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w
    }

    /// Length squared (1 for a turn)
    pub fn norm2(self) -> S {
        self.dot(self)
    }

    pub fn norm(self) -> S {
        self.norm2().sqrt()
    }

    /// Brought back to length one (a quaternion of no length becomes "no turn")
    pub fn unit(self) -> Self {
        let l = self.norm();
        if l.val() < 1e-12 {
            return Self::ident();
        }
        let k = l.recip();
        Quat { x: self.x * k, y: self.y * k, z: self.z * k, w: self.w * k }
    }

    /// The same turn written with w >= 0 (q and -q are the same turn)
    pub fn short(self) -> Self {
        if self.w.val() < 0.0 { -self } else { self }
    }

    /// The vector `v` turned by this (unit) quaternion
    pub fn rotate(self, v: Vec3<S>) -> Vec3<S> {
        let u = self.vec();
        let t = u.cross(v).scale(2.0);
        v + t * self.w + u.cross(t)
    }

    /// The same turn as a matrix: `q.to_mat() * v == q.rotate(v)` (for a unit quaternion)
    pub fn to_mat(self) -> Mat3<S> {
        let (x, y, z, w) = (self.x, self.y, self.z, self.w);
        let (x2, y2, z2) = (x + x, y + y, z + z);
        let (xx, yy, zz) = (x * x2, y * y2, z * z2);
        let (xy, xz, yz) = (x * y2, x * z2, y * z2);
        let (wx, wy, wz) = (w * x2, w * y2, w * z2);
        let one = S::one();
        Mat3 {
            m: [
                [one - (yy + zz), xy - wz, xz + wy],
                [xy + wz, one - (xx + zz), yz - wx],
                [xz - wy, yz + wx, one - (xx + yy)],
            ],
        }
    }

    /// A rotation vector (axis times angle, radians) as a quaternion. Exact at every angle; the slope is
    /// right and finite at zero angle too
    pub fn exp(r: Vec3<S>) -> Self {
        let t = r.len2();
        // s = sin(angle / 2) / angle and c = cos(angle / 2), both smooth functions of t = angle squared
        let (s, c) = if t.val() < SERIES_BELOW {
            (
                ((t * (-1.0 / 645120.0) + 1.0 / 3840.0) * t - 1.0 / 48.0) * t + 0.5,
                ((t * (-1.0 / 46080.0) + 1.0 / 384.0) * t - 0.125) * t + 1.0,
            )
        } else {
            let th = t.sqrt();
            let h = th * 0.5;
            (h.sin() / th, h.cos())
        };
        Quat { x: r.x * s, y: r.y * s, z: r.z * s, w: c }
    }

    /// A quaternion as a rotation vector (axis times angle), the short way round (angle 0..pi). Exact at
    /// every angle, slope right and finite at zero angle. The length of the quaternion does not matter
    pub fn log(self) -> Vec3<S> {
        let q = self.short();
        let t = q.x * q.x + q.y * q.y + q.z * q.z;
        let (tv, wv) = (t.val(), q.w.val());
        if tv == 0.0 && wv == 0.0 {
            return Vec3::zero();
        }
        // k = angle / |vector part| = 2 atan2(|u|, w) / |u|
        let k = if tv <= SERIES_BELOW * wv * wv {
            // 2 atan(z) / z in powers of zz = (|u| / w) squared, with no division by |u|
            let wi = q.w.recip();
            let zz = t * wi * wi;
            (((zz * (-1.0 / 7.0) + 0.2) * zz - 1.0 / 3.0) * zz + 1.0) * wi * 2.0
        } else {
            let s = t.sqrt();
            s.atan2(q.w) * 2.0 / s
        };
        Vec3 { x: q.x * k, y: q.y * k, z: q.z * k }
    }

    /// A turn of `angle` radians about `axis` (the axis is made unit length first)
    pub fn axis(axis: Vec3<S>, angle: S) -> Self {
        let a = axis.unit();
        let (s, c) = (angle * 0.5).sin_cos();
        Quat { x: a.x * s, y: a.y * s, z: a.z * s, w: c }
    }

    /// From `a` (t = 0) to `b` (t = 1) the short way, at a steady rate
    pub fn slerp(a: Self, b: Self, t: S) -> Self {
        let d = b * a.conj();
        (Quat::exp(d.log() * t) * a).unit()
    }

    /// The angle between two orientations (0..pi)
    pub fn angle_to(self, o: Self) -> S {
        (o * self.conj()).log().len()
    }

    /// The shortest turn that takes direction `from` to direction `to` (as `geom::qbetween`)
    pub fn between(from: Vec3<S>, to: Vec3<S>) -> Self {
        let (a, b) = (from.unit(), to.unit());
        let d = a.dot(b);
        if d.val() > 1.0 - 1e-12 {
            return Self::ident();
        }
        if d.val() < -1.0 + 1e-12 {
            // opposite: any axis square to `a` will do
            let p = if a.x.val().abs() < 0.9 { Vec3::axis(0) } else { Vec3::axis(1) };
            return Self::axis(a.cross(p), S::cst(std::f64::consts::PI));
        }
        let c = a.cross(b);
        Quat { x: c.x, y: c.y, z: c.z, w: d + 1.0 }.unit()
    }

    /// How far this turn goes about `axis` (unit length), radians, -pi..pi: what a hinge about that axis
    /// reads (as `spec::hinge_angle`)
    pub fn angle_about(self, axis: Vec3<S>) -> S {
        let q = self.short();
        q.vec().dot(axis).atan2(q.w) * 2.0
    }

    /// The turn as the three angles joint limits are written in (as `geom::split`): the one at index `ax`
    /// (0 x, 1 y, 2 and above z) is the twist about that axis, the other two are the swing's
    /// rotation-vector parts. Slopes are right and finite at no turn (the rest pose of every joint)
    pub fn split(self, ax: usize) -> Vec3<S> {
        let ax = ax.min(2);
        let q = self.short();
        let s = q.vec().get(ax);
        let n2 = s * s + q.w * q.w;
        let twist = if n2.val() < 1e-12 {
            Self::ident()
        } else {
            let l = n2.sqrt();
            let mut u = Vec3::<S>::zero();
            u[ax] = s / l;
            Quat { x: u.x, y: u.y, z: u.z, w: q.w / l }
        };
        let mut v = (q * twist.conj()).log();
        v[ax] = s.atan2(q.w) * 2.0;
        v
    }

    /// The turn that `split` reads as `v` (as `geom::join`)
    pub fn join(ax: usize, v: Vec3<S>) -> Self {
        let ax = ax.min(2);
        let mut r = v;
        r[ax] = S::zero();
        Quat::exp(r) * Quat::axis(Vec3::axis(ax), v.get(ax))
    }

    /// True when all four values are real numbers
    pub fn finite(self) -> bool {
        self.x.finite() && self.y.finite() && self.z.finite() && self.w.finite()
    }
}

/// `a * b`: turn by `b` first, then by `a` (Hamilton product, the same as `geom::qmul(a, b)`)
impl<S: Scalar> Mul for Quat<S> {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        let a = self;
        Quat {
            x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
            w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        }
    }
}

/// All four parts negated: the same turn, written the other way
impl<S: Scalar> Neg for Quat<S> {
    type Output = Self;
    fn neg(self) -> Self {
        Quat { x: -self.x, y: -self.y, z: -self.z, w: -self.w }
    }
}

/// A 3x3 matrix, `m[row][col]`: a turn as a matrix, an inertia
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3<S> {
    pub m: [[S; 3]; 3],
}

/// All zeros
impl<S: Scalar> Default for Mat3<S> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<S: Scalar> Mat3<S> {
    pub fn zero() -> Self {
        Mat3 { m: [[S::zero(); 3]; 3] }
    }

    /// The matrix that changes nothing
    pub fn ident() -> Self {
        Self::diag(Vec3::new(S::one(), S::one(), S::one()))
    }

    /// A plain matrix as constants (no slope)
    pub fn cst(a: [[f64; 3]; 3]) -> Self {
        Mat3 { m: a.map(|r| r.map(S::cst)) }
    }

    /// The plain values
    pub fn val(self) -> [[f64; 3]; 3] {
        self.m.map(|r| r.map(|x| x.val()))
    }

    pub fn from_rows(a: Vec3<S>, b: Vec3<S>, c: Vec3<S>) -> Self {
        Mat3 { m: [[a.x, a.y, a.z], [b.x, b.y, b.z], [c.x, c.y, c.z]] }
    }

    pub fn from_cols(a: Vec3<S>, b: Vec3<S>, c: Vec3<S>) -> Self {
        Mat3 { m: [[a.x, b.x, c.x], [a.y, b.y, c.y], [a.z, b.z, c.z]] }
    }

    /// Zero except the diagonal, which is `d`
    pub fn diag(d: Vec3<S>) -> Self {
        let o = S::zero();
        Mat3 { m: [[d.x, o, o], [o, d.y, o], [o, o, d.z]] }
    }

    /// Row 0, 1 or 2 (above 2: row 2)
    pub fn row(self, i: usize) -> Vec3<S> {
        let r = self.m[i.min(2)];
        Vec3 { x: r[0], y: r[1], z: r[2] }
    }

    /// Column 0, 1 or 2 (above 2: column 2)
    pub fn col(self, j: usize) -> Vec3<S> {
        let j = j.min(2);
        Vec3 { x: self.m[0][j], y: self.m[1][j], z: self.m[2][j] }
    }

    pub fn transpose(self) -> Self {
        let m = self.m;
        Mat3 { m: [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]] }
    }

    /// The matrix times a vector
    pub fn mul_vec(self, v: Vec3<S>) -> Vec3<S> {
        let m = self.m;
        Vec3 {
            x: m[0][0] * v.x + m[0][1] * v.y + m[0][2] * v.z,
            y: m[1][0] * v.x + m[1][1] * v.y + m[1][2] * v.z,
            z: m[2][0] * v.x + m[2][1] * v.y + m[2][2] * v.z,
        }
    }

    /// The transposed matrix times a vector (for a turn: the vector turned back)
    pub fn tmul_vec(self, v: Vec3<S>) -> Vec3<S> {
        let m = self.m;
        Vec3 {
            x: m[0][0] * v.x + m[1][0] * v.y + m[2][0] * v.z,
            y: m[0][1] * v.x + m[1][1] * v.y + m[2][1] * v.z,
            z: m[0][2] * v.x + m[1][2] * v.y + m[2][2] * v.z,
        }
    }

    /// Times a plain number
    pub fn scale(self, k: f64) -> Self {
        Mat3 { m: self.m.map(|r| r.map(|x| x * k)) }
    }

    pub fn trace(self) -> S {
        self.m[0][0] + self.m[1][1] + self.m[2][2]
    }

    pub fn det(self) -> S {
        self.row(0).dot(self.row(1).cross(self.row(2)))
    }

    /// The matrix that undoes this one, or an error when it has none (it squashes space flat)
    pub fn inverse(self) -> Result<Self, String> {
        let (a, b, c) = (self.row(0), self.row(1), self.row(2));
        // the columns of the inverse are the cross products of the rows, over the determinant
        let (bc, ca, ab) = (b.cross(c), c.cross(a), a.cross(b));
        let det = a.dot(bc);
        let size = self.m.iter().flatten().fold(0.0f64, |s, x| s.max(x.val().abs()));
        let dv = det.val();
        if !dv.is_finite() || dv.abs() <= 1e-13 * size * size * size {
            return Err(format!(
                "this 3x3 matrix cannot be inverted: its determinant is {dv:.3e} (entries up to {size:.3e}), so it \
                 squashes space flat. Check that the shape or inertia it came from has thickness in every direction"
            ));
        }
        let k = det.recip();
        Ok(Mat3::from_cols(bc * k, ca * k, ab * k))
    }
}

impl<S: Scalar> Add for Mat3<S> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        let mut r = self;
        for i in 0..3 {
            for j in 0..3 {
                r.m[i][j] = self.m[i][j] + o.m[i][j];
            }
        }
        r
    }
}

impl<S: Scalar> Sub for Mat3<S> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        let mut r = self;
        for i in 0..3 {
            for j in 0..3 {
                r.m[i][j] = self.m[i][j] - o.m[i][j];
            }
        }
        r
    }
}

impl<S: Scalar> Neg for Mat3<S> {
    type Output = Self;
    fn neg(self) -> Self {
        Mat3 { m: self.m.map(|r| r.map(|x| -x)) }
    }
}

/// Matrix times matrix: `(a * b) * v == a * (b * v)`
impl<S: Scalar> Mul for Mat3<S> {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        let mut r = Self::zero();
        for i in 0..3 {
            for j in 0..3 {
                r.m[i][j] = self.m[i][0] * o.m[0][j] + self.m[i][1] * o.m[1][j] + self.m[i][2] * o.m[2][j];
            }
        }
        r
    }
}

impl<S: Scalar> Mul<Vec3<S>> for Mat3<S> {
    type Output = Vec3<S>;
    fn mul(self, v: Vec3<S>) -> Vec3<S> {
        self.mul_vec(v)
    }
}

/// Every entry times a scalar
impl<S: Scalar> Mul<S> for Mat3<S> {
    type Output = Self;
    fn mul(self, k: S) -> Self {
        Mat3 { m: self.m.map(|r| r.map(|x| x * k)) }
    }
}
