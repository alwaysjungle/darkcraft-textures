//! The world the body lives in: a floor with friction that holds, muscles, joint limits, a helper and
//! time. `step` is generic over `math::Scalar` (plain numbers, `Dual`, the tape), so the same physics
//! runs forward and can be run backward; `Sim` is the plain-number wrapper the engine drives.
//!
//! PUBLIC ITEMS
//! - `STEP` (1/480 s, the default step: a 60 Hz frame is 8 steps), `SOFT` (1 mm: the height over which the
//!   floor's push comes on), `KNEE` (0.5: where a smooth cap starts to bend), `HELPER_ARM` (0.3 m).
//! - `soft_cap(size, cap) -> (capped size, slope)`: the one smooth cap used for muscle strength, friction
//!   and the helper. Up to `KNEE * cap` nothing changes; from there to `(2 - KNEE) * cap` it bends over
//!   (a parabola, no jump in slope); above that it is exactly `cap`.
//! - `Point<S>` { `link`, `local` (the point in the link's own frame), `r` (radius), `mu` (its friction) }:
//!   a point that can press on the floor.
//! - `Params<S>`: per link `kp kd strength` (muscle spring N·m/rad, damping N·m·s/rad, most torque N·m),
//!   `lo hi` (the joint's range in the three angles of `geom::split`; a hinge uses `x` only), `twist`,
//!   `limit_k limit_d` (the spring and damper that push a joint back into its range); the floor: `points`,
//!   `kn dn` (push per metre of depth and per m/s, each point), `kt dt_` (friction spring and damper, each
//!   point), `mu` (the floor's grip: every point's own `mu` is multiplied by it, 1 to start with), `floor`
//!   (its height); `gravity`; `h` (step length, a plain number); the helper's springs `helper_kp helper_kd`
//!   (N/m, N·s/m) and `helper_kr helper_dr` (N·m/rad, N·m·s/rad).
//!   `Params::from_spec(&BodySpec)`, `check(&model)`, `cast::<T>()` (the same numbers as constants of
//!   another number type, for the tape).
//! - `Contacts<S>` { `on`, `anchor` }: for every floor point whether it is down and the place (x, z) it
//!   is held to. It is part of the state: carry it from step to step. `Contacts::new(points)`,
//!   `numbers()` (x, z of every point in order), `map(f)`, `cast::<T>()`.
//! - `Push<S>` { `link`, `local`, `force` }: a force from outside (world axes, newtons) on a point of a
//!   link (the link's own frame), so the push moves with the body.
//! - `Control<S>` { `target` (one turn per link, the `Pose` convention; link 0's is not used), `rate`
//!   (empty, or one target turn rate per link: relative to the parent, in the PARENT's frame, the
//!   convention of `kin::vel`), `tau` (empty, or extra joint forces, one per degree of freedom, the
//!   velocity convention of body.rs), `pushes`, `root_target` (place and orientation the helper pulls the
//!   root to), `root_rate` (how that target moves: velocity in world axes, turn rate in the root's own
//!   axes; the helper's dampers work against it, so a walking target is not braked; zero = it stands
//!   still), `helper_cap` (newtons; 0 = helper off) }. `Control::rest(&model)`, `hold(&state)`,
//!   `from_pose(&model, &pose)`, `push(&model, link, rest_point, force)`, `cast::<T>()`.
//! - `step(model, params, state, contacts, control) -> Result<(State, Contacts, StepOut), String>`: one
//!   step of `params.h` seconds.
//! - `StepOut<S>` { `torque` (per link, the muscle's torque in the link's frame; a hinge: axis times its
//!   moment), `limit` (per link, the range spring's torque, same form), `floor` (per floor point, the
//!   world force on the body), `helper_force`, `helper_torque` (world axes), `acc` (accelerations),
//!   `cut` (how many muscles were held back by their strength), `lifted` (how many floor points were let
//!   go so the floor would not pull) }.
//! - `Sim` (plain numbers) { `model`, `params`, `state`, `contacts`, `time`, `last` (the last step's
//!   `StepOut`) }: `Sim::new(&spec)`, `with_params(&spec, params)`, `set_pose(&pose)`, `set_state(state)`,
//!   `pose()`, `rest_control()`, `step(&control)`, `frame(&control, dt, substeps) -> Result<FrameOut>`,
//!   and the readers `foot_force(link) -> (force, centre of pressure)` (the link and what hangs from
//!   it: a foot with its toes), `floor_force()` (all points), `com()`, `com_vel()`, `momentum()`,
//!   `energy() -> (kinetic, potential)`, `torques()` (per link, last step).
//! - `FrameOut` { `time`, `steps`, `torque`, `floor`, `helper_force`, `helper_torque` (each the MEAN over
//!   the frame's steps), `cut`, `lifted` (counted over the frame's steps), `com`, `com_vel` }.
//!
//! ONE STEP, IN ORDER
//! 1. Where everything is (`fk`) and the mass matrix H.
//! 2. Floor. A point at height d above the floor (less its radius) is pushed up by `kn * softplus(-d)`
//!    (softness `SOFT`) plus `dn` times its downward speed, weighted by how far it is in; never downward.
//!    Friction holds: a point that is down remembers where it landed (its anchor) and is pulled back
//!    there by `kt` and `dt_`. That pull is capped smoothly (`soft_cap`) at `mu` times the push; when the
//!    spring alone would pass `(2 - KNEE)` times the cap the anchor is dragged along, so the friction is
//!    then exactly `mu` times the push. A point that stops pressing forgets its anchor. A point with a
//!    radius touches at the lowest point of its ball; when the ball rolls its anchor goes along, so
//!    rolling is free and only sliding is held.
//! 3. A joint outside its range is pulled back along the shortest turn into it by `limit_k`, `limit_d`.
//! 4. Muscles, worked out for the END of the step ("stable PD", Tan et al. 2011). With e the turn still
//!    to go (a ball: the rotation vector of `rot^-1 * target` in the child's frame; a hinge: the angle
//!    still to go), v the joint's rate and a its unknown acceleration, the torque is
//!    `kp * (e - h * (v + h * a)) - kd * (v + h * a - v_target)`. The terms with `a` go to the left:
//!    `(H + h * Kd + h * h * Kp + ...) a = -bias + outside + kp * (e - h * v) - kd * (v - v_target) + ...`.
//! 5. A muscle torque above `KNEE * strength` is cut with `soft_cap` and the step is solved once more
//!    with that torque held along its own direction. Across that direction a ball's muscle keeps a
//!    little of its end-of-step damping (at most 2 % of the inertia its joint turns, as added inertia),
//!    so a light bone on a muscle at its limit (the clavicle about its own line) does not spin. A hinge
//!    gives exactly the capped torque; a ball's can pass its strength by the little that damping adds.
//!    A floor point whose push would turn into a pull by the end of the step is let go in that same
//!    second solve.
//! 6. `integrate`.
//! The dampers of the floor, of the range springs and of the helper are worked out for the end of the
//! step as well (they add to the left side like the muscles do). That is why the lightest links (toes,
//! hands, the clavicle about its own line) stay calm at 480 steps a second, also with limp muscles.
//!
//! THINGS TO KNOW
//! - Gravity comes from `Params::gravity`. `Sim` keeps `model.gravity` equal to it; `step` called with a
//!   model whose gravity differs adds the difference as forces at the links' centres, so the answer is
//!   the same either way (a little slower).
//! - A slope is made by tilting gravity: the floor is always the plane y = `floor`.
//! - `strength` 0 (or below) means no muscle at all; `f64::INFINITY` means never cut.
//! - Every "which case" choice is made by value (pressing or not, inside the range or not, cut or not),
//!   and every case joins the next without a jump, so slopes from `Dual` and the tape are those of the
//!   case taken.
//! - Defaults from `from_spec` for a 75 kg body (scaled by mass / 75): `kn` 8e4, `dn` 600, `kt` 1.2e5,
//!   `dt_` 500 per point; `limit_k` = 4 times the link's `kp` (at least 40), `limit_d` = 0.03 s times
//!   that; the helper is a 2-cycles-a-second spring on the whole body's mass, critically damped.
//! - Nothing here stops the program: a list of the wrong length, a step length that is not above zero or
//!   a state that has blown up gives an `Err` that says what to do. That is why `step` and `Sim::frame`
//!   give a `Result`.
//! - The caps are smooth, not hard walls. A hinge's muscle gives exactly the capped torque. A ball's
//!   muscle and the helper can pass their cap by about 1 % (measured: hip 1.0005 of its strength with
//!   springs asking for 180 times more; helper 201.8 N with a cap of 200 N on a falling body).
//! - A joint with `kp` and `kd` both zero has no damping of its own at all: a limp body's light bones
//!   (hands, toes, the clavicle about its own line) keep turning for seconds (measured on a limp body
//!   falling into a heap: up to 176 rad/s in the fall, a hand still at 18 rad/s after 6 s and 14 rad/s
//!   after 12 s, slowly dying down). Keep some `kd` on joints that should come to rest.
//! - The floor is a spring of `kn` a point: the standing body sinks 0.1 mm, but a body that falls flat
//!   on one pad sinks centimetres for a moment (measured: 57 mm, toppling from standing). For a harder
//!   floor raise `kn` and `dn` together (keep `dn` above `kn * h / 2` and the step stays stable).
//! - Measured on the build PC at opt-level 2 (tests/sim.rs prints these): one step of the 21-link body
//!   standing on 12 floor points takes 19 to 29 microseconds, in empty space 13 to 18; on the tape a
//!   quiet standing step writes 38 600 nodes (0.93 MB), a step with a push, the helper and a muscle at
//!   its strength 51 000.
//! - The standing humanoid (1.78 m, 75 kg) holds its rest pose for 10 s on anat's own muscles: the
//!   pelvis settles 9 mm from where it started (12 mm at most on the way), tilt 1.0 degree, soles slide
//!   0.33 mm while it settles and under 0.001 mm in the last 5 s.
use crate::body::{Ext, GRAVITY, JointKind, Kin, Model, State, com, crba_kin, energy, fk, integrate, momentum, rnea_kin};
use crate::geom::{self, V3};
use crate::linalg::{MatD, solve_spd};
use crate::math::{Quat, Scalar, Vec3};
use crate::spec::{BodySpec, Joint, Pose};
use std::f64::consts::PI;

/// The default step, seconds: 480 steps a second (a 60 Hz frame is 8 steps)
pub const STEP: f64 = 1.0 / 480.0;
/// The floor's softness, metres: a point's push comes on smoothly over about this height
pub const SOFT: f64 = 1e-3;
/// Where a smooth cap starts to bend, as a share of the cap (see `soft_cap`)
pub const KNEE: f64 = 0.5;
/// The helper's torque is capped at its force cap times this many metres
pub const HELPER_ARM: f64 = 0.3;

/// The body the default floor numbers were chosen for, kilograms
const REF_MASS: f64 = 75.0;
const KN: f64 = 8.0e4;
const DN: f64 = 600.0;
const KT: f64 = 1.2e5;
const DT: f64 = 500.0;
/// A range spring is this many times the link's muscle spring, and at least `LIMIT_MIN` (75 kg body)
const LIMIT_STIFF: f64 = 4.0;
const LIMIT_MIN: f64 = 40.0;
/// A range spring's damper, seconds times its stiffness
const LIMIT_DAMP: f64 = 0.03;
/// The range spring's end-of-step part comes on over about this many radians, squared
const LIMIT_EPS2: f64 = 1e-4;
/// A floor point more than this many softnesses above the floor feels nothing at all
const FAR: f64 = 30.0;
/// The helper's spring swings the body at this many cycles a second
const HELPER_FREQ: f64 = 2.0;
/// How many times the strength cut is worked out in a step in which a muscle is over its strength.
/// One: worked out a second time from the first answer, a stiff muscle near its strength answers the
/// state more than once over and rings (measured: the body blew up with muscles 30 times stiffer)
const CUT_PASSES: usize = 1;
/// A cut ball muscle keeps end-of-step damping across its torque's direction worth at most this share
/// of the mean inertia its joint turns: enough to hold a bone that is light about one line (the
/// clavicle), too little to carry real torque past the strength
const CUT_KEEP: f64 = 0.02;

/// The smooth cap: a size `m` (not negative) held under `cap`, and the slope of the result toward `m`.
/// Up to `KNEE * cap` the size is kept (slope 1); between that and `(2 - KNEE) * cap` it bends over
/// along a parabola; above that it is exactly `cap` (slope 0). A cap that is not above zero gives zero
pub fn soft_cap<S: Scalar>(m: S, cap: S) -> (S, S) {
    let c = cap.val();
    let x = m.val();
    if !(c > 0.0) {
        return (S::zero(), S::zero());
    }
    if x <= KNEE * c {
        (m, S::one())
    } else if x < (2.0 - KNEE) * c {
        let over = cap * (2.0 - KNEE) - m;
        let span = cap * (2.0 * (1.0 - KNEE));
        (cap - over * over / (span * 2.0), over / span)
    } else {
        (cap, S::zero())
    }
}

/// A vector under the smooth cap: the share of it that is kept (0 to 1, multiply the vector by it), the
/// slope of the capped length toward the uncapped one, and the vector's direction (zero when nothing is
/// cut: then share and slope are both 1). A cap that is not above zero keeps nothing
fn cap_parts<S: Scalar>(v: Vec3<S>, cap: S) -> (S, S, Vec3<S>) {
    let c = cap.val();
    if !(c > 0.0) {
        return (S::zero(), S::zero(), Vec3::zero());
    }
    let m2 = v.len2();
    let knee = KNEE * c;
    if m2.val() <= knee * knee {
        return (S::one(), S::one(), Vec3::zero());
    }
    let m = m2.sqrt();
    let (g, slope) = soft_cap(m, cap);
    (g / m, slope, v / m)
}

/// Adds the 3 by 3 block `scale * (share * I + (slope - share) * dir dirᵀ)` to `a` at (k, k): how a
/// capped vector answers a change of the uncapped one, times `scale`
fn add_cap_block<S: Scalar>(a: &mut MatD<S>, k: usize, share: S, slope: S, dir: Vec3<S>, scale: S) {
    for r in 0..3 {
        for q in r..3 {
            let mut x = dir.get(r) * dir.get(q) * (slope - share);
            if r == q {
                x = x + share;
            }
            let x = x * scale;
            a.add_at(k + r, k + q, x);
            if r != q {
                a.add_at(k + q, k + r, x);
            }
        }
    }
}

fn g3<S: Scalar>(x: &[S], k: usize) -> Vec3<S> {
    Vec3::new(x[k], x[k + 1], x[k + 2])
}

fn add3<S: Scalar>(x: &mut [S], k: usize, v: Vec3<S>) {
    x[k] += v.x;
    x[k + 1] += v.y;
    x[k + 2] += v.z;
}

/// A point of a link that can press on the floor
#[derive(Clone, Debug, PartialEq)]
pub struct Point<S> {
    pub link: usize,
    /// Where it is in the link's own frame (the middle of its ball)
    pub local: Vec3<S>,
    /// Its radius, metres (0 for a corner of a sole)
    pub r: S,
    /// Its friction against the floor
    pub mu: S,
}

/// Every number of the world: muscles, joint ranges, the floor, gravity, the step. See the header
#[derive(Clone, Debug, PartialEq)]
pub struct Params<S> {
    /// Muscle spring per link, N·m per radian still to go
    pub kp: Vec<S>,
    /// Muscle damping per link, N·m per radian per second
    pub kd: Vec<S>,
    /// The most torque a link's muscles give, N·m (0 = no muscle, infinity = never cut)
    pub strength: Vec<S>,
    /// The low end of each joint's range, in the three angles of `geom::split` (a hinge: `x` only)
    pub lo: Vec<Vec3<S>>,
    /// The high end of each joint's range
    pub hi: Vec<Vec3<S>>,
    /// Which axis (0 x, 1 y, 2 z) each link's bone lies along: the twist axis of `geom::split`
    pub twist: Vec<usize>,
    /// The spring that pushes a joint back into its range, N·m per radian outside
    pub limit_k: Vec<S>,
    /// Its damper, N·m per radian per second
    pub limit_d: Vec<S>,
    /// The points that can press on the floor
    pub points: Vec<Point<S>>,
    /// The floor's push per metre of depth, each point, N/m
    pub kn: S,
    /// The floor's damping, each point, N per m/s of downward speed
    pub dn: S,
    /// The friction spring that holds a point to its anchor, N/m
    pub kt: S,
    /// The friction damper, N per m/s of sideways speed
    pub dt_: S,
    /// The floor's grip: every point's own `mu` is multiplied by this (1 = a normal floor)
    pub mu: S,
    /// The floor's height, metres
    pub floor: S,
    /// Gravity, world axes, m/s²
    pub gravity: Vec3<S>,
    /// The step length, seconds
    pub h: f64,
    /// The helper's spring on the root's place, N/m
    pub helper_kp: S,
    /// The helper's damper on the root's velocity, N per m/s
    pub helper_kd: S,
    /// The helper's spring on the root's orientation, N·m per radian
    pub helper_kr: S,
    /// The helper's damper on the root's turn rate, N·m per radian per second
    pub helper_dr: S,
}

impl<S: Scalar> Params<S> {
    /// The numbers a body description asks for: its own muscles and ranges, its floor points, and the
    /// default floor, limits and helper scaled to its mass (see the header)
    pub fn from_spec(spec: &BodySpec) -> Params<S> {
        let n = spec.links.len();
        let mass = if spec.mass.is_finite() && spec.mass > 0.0 { spec.mass } else { REF_MASS };
        let tall = if spec.stature.is_finite() && spec.stature > 0.0 { spec.stature } else { 1.75 };
        let scale = mass / REF_MASS;
        let c = |x: f64| S::cst(x);
        let w = 2.0 * PI * HELPER_FREQ;
        let spin = mass * (0.25 * tall) * (0.25 * tall);
        let mut p = Params {
            kp: Vec::with_capacity(n),
            kd: Vec::with_capacity(n),
            strength: Vec::with_capacity(n),
            lo: Vec::with_capacity(n),
            hi: Vec::with_capacity(n),
            twist: Vec::with_capacity(n),
            limit_k: Vec::with_capacity(n),
            limit_d: Vec::with_capacity(n),
            points: Vec::new(),
            kn: c(KN * scale),
            dn: c(DN * scale),
            kt: c(KT * scale),
            dt_: c(DT * scale),
            mu: c(1.0),
            floor: c(0.0),
            gravity: Vec3::cst([0.0, -GRAVITY, 0.0]),
            h: STEP,
            helper_kp: c(mass * w * w),
            helper_kd: c(2.0 * mass * w),
            helper_kr: c(spin * w * w),
            helper_dr: c(2.0 * spin * w),
        };
        for (i, l) in spec.links.iter().enumerate() {
            let free = l.joint == Joint::Free;
            let (kp, kd, strength) = if free { (0.0, 0.0, 0.0) } else { (l.kp, l.kd, l.strength) };
            p.kp.push(c(kp));
            p.kd.push(c(kd));
            p.strength.push(c(strength));
            p.lo.push(Vec3::cst([l.limit[0][0], l.limit[1][0], l.limit[2][0]]));
            p.hi.push(Vec3::cst([l.limit[0][1], l.limit[1][1], l.limit[2][1]]));
            p.twist.push(l.twist.min(2));
            let kl = if free { 0.0 } else { (LIMIT_STIFF * kp).max(LIMIT_MIN * scale) };
            p.limit_k.push(c(kl));
            p.limit_d.push(c(kl * LIMIT_DAMP));
            for ct in &l.contacts {
                p.points.push(Point { link: i, local: Vec3::cst(geom::sub(ct.at, l.anchor)), r: c(ct.r), mu: c(ct.mu) });
            }
        }
        p
    }

    /// The same numbers as constants of another number type (`params.cast::<Var>()`)
    pub fn cast<T: Scalar>(&self) -> Params<T> {
        let c = |x: &S| T::cst(x.val());
        let v = |x: &Vec3<S>| Vec3::<T>::cst(x.val());
        Params {
            kp: self.kp.iter().map(c).collect(),
            kd: self.kd.iter().map(c).collect(),
            strength: self.strength.iter().map(c).collect(),
            lo: self.lo.iter().map(v).collect(),
            hi: self.hi.iter().map(v).collect(),
            twist: self.twist.clone(),
            limit_k: self.limit_k.iter().map(c).collect(),
            limit_d: self.limit_d.iter().map(c).collect(),
            points: self
                .points
                .iter()
                .map(|p| Point { link: p.link, local: v(&p.local), r: c(&p.r), mu: c(&p.mu) })
                .collect(),
            kn: c(&self.kn),
            dn: c(&self.dn),
            kt: c(&self.kt),
            dt_: c(&self.dt_),
            mu: c(&self.mu),
            floor: c(&self.floor),
            gravity: v(&self.gravity),
            h: self.h,
            helper_kp: c(&self.helper_kp),
            helper_kd: c(&self.helper_kd),
            helper_kr: c(&self.helper_kr),
            helper_dr: c(&self.helper_dr),
        }
    }

    /// Ok when every per-link list has one entry per link
    fn fits(&self, links: usize) -> Result<(), String> {
        let lens = [
            self.kp.len(),
            self.kd.len(),
            self.strength.len(),
            self.lo.len(),
            self.hi.len(),
            self.twist.len(),
            self.limit_k.len(),
            self.limit_d.len(),
        ];
        if lens.iter().any(|&x| x != links) {
            return Err(format!(
                "the params are for a body of another size (the body has {links} links; kp, kd, strength, lo, hi, \
                 twist, limit_k and limit_d have {lens:?} entries): make them with Params::from_spec for this body"
            ));
        }
        Ok(())
    }

    /// Says what is wrong with these numbers for this body (sizes, numbers that are not real, negative
    /// springs, a step that is not above zero, a floor point on a link that does not exist), or Ok
    pub fn check(&self, model: &Model<S>) -> Result<(), String> {
        let n = model.links.len();
        self.fits(n)?;
        if !(self.h > 0.0 && self.h.is_finite()) {
            return Err(format!("the step length must be above zero (it is {}): 1/480 s is the usual one", self.h));
        }
        let named: [(&str, &[S]); 5] = [
            ("kp", &self.kp),
            ("kd", &self.kd),
            ("strength", &self.strength),
            ("limit_k", &self.limit_k),
            ("limit_d", &self.limit_d),
        ];
        for (name, list) in named {
            for (i, x) in list.iter().enumerate() {
                let x = x.val();
                let real = if name == "strength" { !x.is_nan() } else { x.is_finite() };
                if !real || x < 0.0 {
                    return Err(format!(
                        "{name} of link {i} \"{}\" is {x}: it must be a real number, zero or above",
                        model.links[i].name
                    ));
                }
            }
        }
        for (i, (lo, hi)) in self.lo.iter().zip(&self.hi).enumerate() {
            if lo.val().iter().chain(hi.val().iter()).any(|x| x.is_nan()) {
                return Err(format!("a range end of link {i} \"{}\" is not a number", model.links[i].name));
            }
        }
        let floor: [(&str, S); 10] = [
            ("kn", self.kn),
            ("dn", self.dn),
            ("kt", self.kt),
            ("dt_", self.dt_),
            ("mu", self.mu),
            ("helper_kp", self.helper_kp),
            ("helper_kd", self.helper_kd),
            ("helper_kr", self.helper_kr),
            ("helper_dr", self.helper_dr),
            ("floor", self.floor),
        ];
        for (name, x) in floor {
            let x = x.val();
            if !x.is_finite() || (x < 0.0 && name != "floor") {
                return Err(format!("{name} is {x}: it must be a real number, zero or above"));
            }
        }
        if !self.gravity.finite() {
            return Err("gravity holds a number that is not real".into());
        }
        for (k, p) in self.points.iter().enumerate() {
            if p.link >= n {
                return Err(format!("floor point {k} sits on link {} and the body has {n} links", p.link));
            }
            if !(p.local.finite() && p.r.val().is_finite() && p.mu.val().is_finite()) || p.r.val() < 0.0 || p.mu.val() < 0.0 {
                return Err(format!(
                    "floor point {k} (link \"{}\") holds a number that is not real, or a radius or friction below zero",
                    model.links[p.link].name
                ));
            }
        }
        Ok(())
    }
}

/// What the floor remembers between steps: for every floor point whether it is down and the place it is
/// held to. Part of the state: the next step needs the one this step gave back
#[derive(Clone, Debug, PartialEq)]
pub struct Contacts<S> {
    /// True for a point that pressed on the floor in the last step
    pub on: Vec<bool>,
    /// Where such a point is held: world x and z (zeros for a point that is up)
    pub anchor: Vec<[S; 2]>,
}

impl<S: Scalar> Contacts<S> {
    /// Nothing is down yet
    pub fn new(points: usize) -> Contacts<S> {
        Contacts { on: vec![false; points], anchor: vec![[S::zero(); 2]; points] }
    }

    /// The anchors as one flat list: x and z of every point, in order
    pub fn numbers(&self) -> Vec<S> {
        self.anchor.iter().flat_map(|a| [a[0], a[1]]).collect()
    }

    /// The same contacts in another number type; `f` sees the numbers in the order of `numbers()`
    pub fn map<T: Scalar>(&self, mut f: impl FnMut(S) -> T) -> Contacts<T> {
        Contacts { on: self.on.clone(), anchor: self.anchor.iter().map(|a| [f(a[0]), f(a[1])]).collect() }
    }

    /// The same contacts as constants of another number type
    pub fn cast<T: Scalar>(&self) -> Contacts<T> {
        self.map(|x| T::cst(x.val()))
    }
}

/// A force from outside on a point of a link. The point is given in the link's own frame, so the push
/// stays on the same spot of the body while it moves; the force is in world axes, newtons
#[derive(Clone, Debug, PartialEq)]
pub struct Push<S> {
    pub link: usize,
    pub local: Vec3<S>,
    pub force: Vec3<S>,
}

/// What is asked of the body during a step: where every joint should turn to, extra joint forces, pushes
/// and the helper. See the header
#[derive(Clone, Debug, PartialEq)]
pub struct Control<S> {
    /// One target turn per link, relative to its parent in the parent's frame (the `Pose` convention).
    /// Link 0's is not used: the root has no muscle
    pub target: Vec<Quat<S>>,
    /// Empty (targets stand still), or one target turn rate per link: relative to the parent, written in
    /// the parent's frame, radians per second (what `kin::vel` gives)
    pub rate: Vec<Vec3<S>>,
    /// Empty, or extra joint forces added as they are: one per degree of freedom, the velocity
    /// convention of body.rs. They are not cut by the muscles' strength
    pub tau: Vec<S>,
    /// Forces from outside
    pub pushes: Vec<Push<S>>,
    /// Where the helper pulls the root: its place and its orientation in the world
    pub root_target: (Vec3<S>, Quat<S>),
    /// How that target is itself moving: its velocity (world axes, m/s) and its turn rate (the root's own
    /// axes, rad/s). The helper's dampers work on the root's velocity AGAINST THIS, so a target that walks
    /// along is followed and not braked. Zero = a target that stands still
    pub root_rate: (Vec3<S>, Vec3<S>),
    /// The most force the helper gives, newtons (its torque: this times `HELPER_ARM`). 0 = no helper
    pub helper_cap: S,
}

impl<S: Scalar> Control<S> {
    /// Hold the rest pose: every target is "no turn", no pushes, no helper (its target is the rest place)
    pub fn rest(model: &Model<S>) -> Control<S> {
        let root = model.links.first().map(|l| l.anchor).unwrap_or(geom::ZERO);
        Control {
            target: vec![Quat::ident(); model.links.len()],
            rate: Vec::new(),
            tau: Vec::new(),
            pushes: Vec::new(),
            root_target: (Vec3::cst(root), Quat::ident()),
            root_rate: (Vec3::zero(), Vec3::zero()),
            helper_cap: S::zero(),
        }
    }

    /// Hold the pose of this state (the helper's target is where its root is; the helper stays off)
    pub fn hold(state: &State<S>) -> Control<S> {
        let mut target = state.rot.clone();
        if let Some(t) = target.first_mut() {
            *t = state.root_rot;
        }
        Control {
            target,
            rate: Vec::new(),
            tau: Vec::new(),
            pushes: Vec::new(),
            root_target: (state.root_pos, state.root_rot),
            root_rate: (Vec3::zero(), Vec3::zero()),
            helper_cap: S::zero(),
        }
    }

    /// Hold this pose (turns brought to unit length, a hinge keeps its turn about its axis)
    pub fn from_pose(model: &Model<S>, pose: &Pose) -> Control<S> {
        Control::hold(&State::from_pose(model, pose))
    }

    /// Adds a push: `force` (world axes, newtons) on the point of `link` that is at `rest_point` in body
    /// rest space
    pub fn push(&mut self, model: &Model<S>, link: usize, rest_point: V3, force: V3) {
        self.pushes.push(Push { link, local: model.local(link, rest_point), force: Vec3::cst(force) });
    }

    /// The same control as constants of another number type
    pub fn cast<T: Scalar>(&self) -> Control<T> {
        Control {
            target: self.target.iter().map(|q| Quat::cst(q.val())).collect(),
            rate: self.rate.iter().map(|v| Vec3::cst(v.val())).collect(),
            tau: self.tau.iter().map(|x| T::cst(x.val())).collect(),
            pushes: self
                .pushes
                .iter()
                .map(|p| Push { link: p.link, local: Vec3::cst(p.local.val()), force: Vec3::cst(p.force.val()) })
                .collect(),
            root_target: (Vec3::cst(self.root_target.0.val()), Quat::cst(self.root_target.1.val())),
            root_rate: (Vec3::cst(self.root_rate.0.val()), Vec3::cst(self.root_rate.1.val())),
            helper_cap: T::cst(self.helper_cap.val()),
        }
    }
}

/// What one step did, besides moving the body
#[derive(Clone, Debug, PartialEq)]
pub struct StepOut<S> {
    /// Per link, the torque its muscles gave (after the strength cut), in the link's own frame; for a
    /// hinge its axis times the moment about it. Zero for the root
    pub torque: Vec<Vec3<S>>,
    /// Per link, the torque of the spring that keeps the joint in its range, in the same form
    pub limit: Vec<Vec3<S>>,
    /// Per floor point, the force of the floor on the body, world axes, newtons
    pub floor: Vec<Vec3<S>>,
    /// The helper's force on the root, world axes
    pub helper_force: Vec3<S>,
    /// The helper's torque on the root, world axes
    pub helper_torque: Vec3<S>,
    /// The accelerations of the step (the velocity convention of body.rs)
    pub acc: Vec<S>,
    /// How many muscles were held back by their strength
    pub cut: usize,
    /// How many floor points were let go so that the floor would not pull
    pub lifted: usize,
}

impl<S: Scalar> StepOut<S> {
    /// A step in which nothing happened, for a body of this size
    pub fn quiet(links: usize, nv: usize, points: usize) -> StepOut<S> {
        StepOut {
            torque: vec![Vec3::zero(); links],
            limit: vec![Vec3::zero(); links],
            floor: vec![Vec3::zero(); points],
            helper_force: Vec3::zero(),
            helper_torque: Vec3::zero(),
            acc: vec![S::zero(); nv],
            cut: 0,
            lifted: 0,
        }
    }
}

/// One muscle during a step
struct Muscle<S> {
    link: usize,
    first: usize,
    ball: bool,
    /// The part of its torque that is known before the solve
    p: Vec3<S>,
    /// What its torque loses per unit of the joint's acceleration
    d: S,
    cap: S,
    /// The most end-of-step damping it keeps across its torque's direction when it is cut (as added
    /// inertia): `CUT_KEEP` of the mean inertia of what the joint turns. Zero for a hinge
    keep: S,
    /// When it was cut: the cut torque, the end-of-step damping kept across it, its direction, and the
    /// joint's acceleration in the answer the cut was worked out from
    cut: Option<(Vec3<S>, S, Vec3<S>, Vec3<S>)>,
}

/// One floor point that presses during a step
struct Press<S> {
    point: usize,
    /// Its columns in `cols`
    from: usize,
    to: usize,
    /// End-of-step damping: up, and sideways as [txx txz; txz tzz] on (x, z)
    cn: S,
    txx: S,
    txz: S,
    tzz: S,
    /// The push worked out from the state at the start of the step
    push: S,
    lifted: bool,
}

/// How the cut muscle's torque answers a change `x` of its uncut torque: `share` of it across the
/// torque's direction, `slope` of it along
fn cut_answer<S: Scalar>(share: S, slope: S, dir: Vec3<S>, x: Vec3<S>) -> Vec3<S> {
    x * share + dir * ((slope - share) * dir.dot(x))
}

/// For a point `at` (world) of `link`: its world velocity per unit of each degree of freedom on the way
/// from the link up to the root, added to `out` as (index in the velocity vector, velocity)
fn chain_cols<S: Scalar>(model: &Model<S>, kin: &Kin<S>, link: usize, at: Vec3<S>, out: &mut Vec<(usize, Vec3<S>)>) {
    let mut k = link;
    loop {
        let l = &model.links[k];
        let r = at - kin.pos[k];
        match l.kind {
            JointKind::Free => {
                for j in 0..3 {
                    out.push((l.first + j, kin.mat[k].col(j).cross(r)));
                }
                for j in 0..3 {
                    out.push((l.first + 3 + j, Vec3::axis(j)));
                }
            }
            JointKind::Ball => {
                for j in 0..3 {
                    out.push((l.first + j, kin.mat[k].col(j).cross(r)));
                }
            }
            JointKind::Hinge => out.push((l.first, (kin.mat[k] * l.axis).cross(r))),
        }
        match l.parent {
            Some(p) if p < k => k = p,
            _ => break,
        }
    }
}

fn solve<S: Scalar>(a: &MatD<S>, b: &[S]) -> Result<Vec<S>, String> {
    solve_spd(a, b).map_err(|e| {
        format!(
            "the step could not be worked out because the body's equations could not be solved. That happens when \
             the state holds numbers that are not real (the simulation has blown up: start again from a good pose) \
             or a link has no mass. The solver says: {e}"
        )
    })
}

/// Sizes that must agree before a step can be worked out
fn fits<S: Scalar>(
    model: &Model<S>,
    params: &Params<S>,
    state: &State<S>,
    contacts: &Contacts<S>,
    control: &Control<S>,
) -> Result<(), String> {
    let n = model.links.len();
    if n == 0 || model.nv < 6 || !model.sound() {
        return Err("the body has no links, or its model was changed by hand and no longer adds up: make it with \
                    Model::new"
            .into());
    }
    params.fits(n)?;
    if !(params.h > 0.0 && params.h.is_finite()) {
        return Err(format!("the step length must be above zero (it is {}): 1/480 s is the usual one", params.h));
    }
    if state.rot.len() != n || state.v.len() != model.nv {
        return Err(format!(
            "the state is for another body ({} turns and {} velocities; this body has {n} links and {} degrees of \
             freedom): make it with State::rest or State::from_pose for this body",
            state.rot.len(),
            state.v.len(),
            model.nv
        ));
    }
    if control.target.len() != n {
        return Err(format!(
            "the control has {} target turns and the body has {n} links: make it with Control::rest, Control::hold or \
             Control::from_pose for this body",
            control.target.len()
        ));
    }
    if !control.rate.is_empty() && control.rate.len() != n {
        return Err(format!(
            "the control has {} target turn rates and the body has {n} links: give one per link, or none",
            control.rate.len()
        ));
    }
    if !control.tau.is_empty() && control.tau.len() != model.nv {
        return Err(format!(
            "the control has {} extra joint forces and the body has {} degrees of freedom: give one per degree of \
             freedom, or none",
            control.tau.len(),
            model.nv
        ));
    }
    let np = params.points.len();
    if contacts.on.len() != np || contacts.anchor.len() != np {
        return Err(format!(
            "the contacts are for {} floor points and the params have {np}: start with Contacts::new({np}) and then \
             pass on what each step gives back",
            contacts.on.len()
        ));
    }
    Ok(())
}

/// One step of `params.h` seconds: the new state, the new contacts, and what happened. See "ONE STEP,
/// IN ORDER" in the header
pub fn step<S: Scalar>(
    model: &Model<S>,
    params: &Params<S>,
    state: &State<S>,
    contacts: &Contacts<S>,
    control: &Control<S>,
) -> Result<(State<S>, Contacts<S>, StepOut<S>), String> {
    fits(model, params, state, contacts, control)?;
    let n = model.links.len();
    let nv = model.nv;
    let h = params.h;
    let np = params.points.len();

    // 1. where everything is, and the mass matrix. `a` grows into the left side, `rhs` into the right
    let kin = fk(model, state);
    let mut a = crba_kin(model, &kin);
    // the mass matrix's own diagonal: the inertia each degree of freedom turns or moves
    let own: Vec<S> = (0..nv).map(|k| a.get(k, k)).collect();
    let mut rhs = vec![S::zero(); nv];
    let mut ext: Vec<Ext<S>> = Vec::with_capacity(np + control.pushes.len());

    // gravity the model does not already have
    let more = params.gravity - model.gravity;
    if more.val() != geom::ZERO {
        for (i, l) in model.links.iter().enumerate() {
            ext.push((i, kin.point(i, l.com), more * l.mass));
        }
    }

    // 2. the floor
    let mut next_contacts = Contacts::new(np);
    let mut floor = vec![Vec3::zero(); np];
    let mut cols: Vec<(usize, Vec3<S>)> = Vec::new();
    let mut presses: Vec<Press<S>> = Vec::new();
    for (k, pt) in params.points.iter().enumerate() {
        if pt.link >= n {
            continue;
        }
        let centre = kin.point(pt.link, pt.local);
        let d = centre.y - params.floor - pt.r;
        let u = -d / SOFT;
        if !(u.val() > -FAR) {
            continue;
        }
        // how deep it is, softly, and how much of the damper is in
        let (deep, w) = if u.val() > FAR {
            (-d, S::one())
        } else {
            let e = u.exp();
            ((e + 1.0).ln() * SOFT, e / (e + 1.0))
        };
        // the point of the body that touches: the lowest point of the ball
        let mut vel = kin.point_vel(pt.link, pt.local);
        let mut at = centre;
        // how fast the touching point travels over the floor by rolling alone (a corner does not roll)
        let mut roll = Vec3::zero();
        if pt.r.val() > 0.0 {
            let down = Vec3::new(S::zero(), -pt.r, S::zero());
            roll = down.cross(kin.turn_world(pt.link));
            vel = vel - roll;
            at = centre + down;
        }
        let cn = params.dn * w;
        let push = params.kn * deep - cn * vel.y;
        if !(push.val() > 0.0) {
            continue;
        }
        // friction that holds
        let grip = pt.mu * params.mu * push;
        let (mut fx, mut fz) = (S::zero(), S::zero());
        // the sideways damper as it stands after the cap: [txx txz; txz tzz] on (x, z)
        let (mut txx, mut txz, mut tzz) = (S::zero(), S::zero(), S::zero());
        let (mut dx, mut dz) = (S::zero(), S::zero());
        if grip.val() > 0.0 {
            if contacts.on[k] {
                dx = at.x - contacts.anchor[k][0];
                dz = at.z - contacts.anchor[k][1];
                if params.kt.val() > 0.0 {
                    let reach = grip * (2.0 - KNEE) / params.kt;
                    let d2 = dx * dx + dz * dz;
                    if d2.val() > reach.val() * reach.val() {
                        let s = reach / d2.sqrt();
                        dx = dx * s;
                        dz = dz * s;
                    }
                }
            }
            let tx = -(params.kt * dx) - params.dt_ * vel.x;
            let tz = -(params.kt * dz) - params.dt_ * vel.z;
            let (share, slope, dir) = cap_parts(Vec3::new(tx, S::zero(), tz), grip);
            fx = tx * share;
            fz = tz * share;
            let along = slope - share;
            txx = params.dt_ * (share + along * dir.x * dir.x);
            txz = params.dt_ * (along * dir.x * dir.z);
            tzz = params.dt_ * (share + along * dir.z * dir.z);
        }
        next_contacts.on[k] = true;
        // the anchor stays where it is, less what it was dragged; a rolling ball takes it along
        next_contacts.anchor[k] = [at.x - dx + roll.x * h, at.z - dz + roll.z * h];
        let force = Vec3::new(fx, push, fz);
        ext.push((pt.link, at, force));
        floor[k] = force;
        // the dampers, worked out for the end of the step: they go to the left side
        let from = cols.len();
        chain_cols(model, &kin, pt.link, at, &mut cols);
        let to = cols.len();
        for i in from..to {
            let (ia, ca) = cols[i];
            let da = Vec3::new(txx * ca.x + txz * ca.z, cn * ca.y, txz * ca.x + tzz * ca.z).scale(h);
            for j in i..to {
                let (ib, cb) = cols[j];
                let v = da.dot(cb);
                a.add_at(ia, ib, v);
                if ia != ib {
                    a.add_at(ib, ia, v);
                }
            }
        }
        presses.push(Press { point: k, from, to, cn, txx, txz, tzz, push, lifted: false });
    }

    // pushes from outside
    for p in &control.pushes {
        if p.link < n {
            ext.push((p.link, kin.point(p.link, p.local), p.force));
        }
    }

    // the helper: a spring on the root, capped; its damper is worked out for the end of the step
    let (mut help_f, mut help_t) = (Vec3::zero(), Vec3::zero());
    // how each cap answers: (share kept, slope along, direction); nothing while the helper is off
    let mut help_fc = (S::zero(), S::zero(), Vec3::zero());
    let mut help_tc = (S::zero(), S::zero(), Vec3::zero());
    if control.helper_cap.val() > 0.0 {
        let cap = control.helper_cap;
        let (place, facing) = control.root_target;
        let (going, turning) = control.root_rate;
        let raw = (place - state.root_pos) * params.helper_kp - (g3(&state.v, 3) - going) * params.helper_kd;
        help_fc = cap_parts(raw, cap);
        help_f = raw * help_fc.0;
        let turn = (state.root_rot.conj() * facing).log();
        let raw = turn * params.helper_kr - (g3(&state.v, 0) - turning) * params.helper_dr;
        help_tc = cap_parts(raw, cap * HELPER_ARM);
        help_t = raw * help_tc.0;
        add3(&mut rhs, 0, help_t);
        add3(&mut rhs, 3, help_f);
        add_cap_block(&mut a, 0, help_tc.0, help_tc.1, help_tc.2, params.helper_dr * h);
        add_cap_block(&mut a, 3, help_fc.0, help_fc.1, help_fc.2, params.helper_kd * h);
    }

    // 3. and 4. range springs and muscles, joint by joint
    let mut muscles: Vec<Muscle<S>> = Vec::with_capacity(n);
    let mut limits: Vec<(usize, Vec3<S>, S, S)> = Vec::new();
    for i in 1..n {
        let l = &model.links[i];
        let k = l.first;
        let rot = state.rot[i];
        let (kp, kd, cap) = (params.kp[i], params.kd[i], params.strength[i]);
        let driven = cap.val() > 0.0 && (kp.val() > 0.0 || kd.val() > 0.0);
        let kl = params.limit_k[i];
        let dl = params.limit_d[i];
        match l.kind {
            JointKind::Free => {}
            JointKind::Hinge => {
                let ang = rot.angle_about(l.axis);
                let v = state.v[k];
                if kl.val() > 0.0 || dl.val() > 0.0 {
                    let (lo, hi) = (params.lo[i].x, params.hi[i].x);
                    let e = if ang.val() < lo.val() {
                        Some(lo - ang)
                    } else if ang.val() > hi.val() {
                        Some(hi - ang)
                    } else {
                        None
                    };
                    if let Some(e) = e {
                        let c = (kl * h + dl) / (e * e + LIMIT_EPS2);
                        rhs[k] += e * (kl - c * e * v);
                        a.add_at(k, k, c * e * e * h);
                        limits.push((i, Vec3::new(e, S::zero(), S::zero()), kl, c));
                    }
                }
                if driven {
                    let mut e = control.target[i].angle_about(l.axis) - ang;
                    if e.val() > PI {
                        e -= 2.0 * PI;
                    } else if e.val() < -PI {
                        e += 2.0 * PI;
                    }
                    let vt = if control.rate.is_empty() { S::zero() } else { l.axis.dot(control.rate[i]) };
                    let p = kp * (e - v * h) - kd * (v - vt);
                    let d = kd * h + kp * (h * h);
                    rhs[k] += p;
                    a.add_at(k, k, d);
                    muscles.push(Muscle {
                        link: i,
                        first: k,
                        ball: false,
                        p: Vec3::new(p, S::zero(), S::zero()),
                        d,
                        cap,
                        keep: S::zero(),
                        cut: None,
                    });
                }
            }
            JointKind::Ball => {
                let v = g3(&state.v, k);
                if kl.val() > 0.0 || dl.val() > 0.0 {
                    // looked at in plain numbers first: a joint inside its range costs nothing
                    let tw = params.twist[i].min(2);
                    let now = geom::split(tw, rot.val());
                    let (lo, hi) = (params.lo[i], params.hi[i]);
                    if (0..3).any(|j| now[j] < lo.get(j).val() || now[j] > hi.get(j).val()) {
                        let ang = rot.split(tw);
                        let mut held = ang;
                        for j in 0..3 {
                            if ang.get(j).val() < lo.get(j).val() {
                                held[j] = lo.get(j);
                            } else if ang.get(j).val() > hi.get(j).val() {
                                held[j] = hi.get(j);
                            }
                        }
                        let e = (rot.conj() * Quat::join(tw, held)).log();
                        let c = (kl * h + dl) / (e.len2() + LIMIT_EPS2);
                        add3(&mut rhs, k, e * (kl - c * e.dot(v)));
                        for r in 0..3 {
                            for q in r..3 {
                                let x = c * e.get(r) * e.get(q) * h;
                                a.add_at(k + r, k + q, x);
                                if r != q {
                                    a.add_at(k + q, k + r, x);
                                }
                            }
                        }
                        limits.push((i, e, kl, c));
                    }
                }
                if driven {
                    let e = (rot.conj() * control.target[i]).log();
                    let vt = if control.rate.is_empty() { Vec3::zero() } else { rot.conj().rotate(control.rate[i]) };
                    let p = (e - v.scale(h)) * kp - (v - vt) * kd;
                    let d = kd * h + kp * (h * h);
                    add3(&mut rhs, k, p);
                    for j in 0..3 {
                        a.add_at(k + j, k + j, d);
                    }
                    let keep = (own[k] + own[k + 1] + own[k + 2]) * (CUT_KEEP / 3.0);
                    muscles.push(Muscle { link: i, first: k, ball: true, p, d, cap, keep, cut: None });
                }
            }
        }
    }

    // extra joint forces, as they are
    for (k, t) in control.tau.iter().enumerate() {
        rhs[k] += *t;
    }

    // what gravity, the body's own motion and the outside forces ask of the joints
    let bias = rnea_kin(model, state, &kin, &[], &ext);
    for k in 0..nv {
        rhs[k] -= bias[k];
    }
    let first = solve(&a, &rhs)?;

    // 5. a second look. First the floor: a point whose push would turn into a pull by the end of the
    // step is let go
    let mut base: Option<(MatD<S>, Vec<S>)> = None;
    let mut lifted = 0;
    for pr in presses.iter_mut() {
        let mut rise = S::zero();
        for &(idx, col) in &cols[pr.from..pr.to] {
            rise += col.y * first[idx];
        }
        if (pr.push - pr.cn * rise * h).val() < 0.0 {
            // take its push and its upward damper out again: the floor does not pull
            let (a2, r2) = base.get_or_insert_with(|| (a.clone(), rhs.clone()));
            let cnh = pr.cn * h;
            for i in pr.from..pr.to {
                let (ia, ca) = cols[i];
                r2[ia] -= ca.y * pr.push;
                let da = ca.y * cnh;
                for j in i..pr.to {
                    let (ib, cb) = cols[j];
                    let v = -(da * cb.y);
                    a2.add_at(ia, ib, v);
                    if ia != ib {
                        a2.add_at(ib, ia, v);
                    }
                }
            }
            pr.lifted = true;
            lifted += 1;
        }
    }
    // Then the muscles. One whose torque (as the first answer has it) passes KNEE * strength is cut to the
    // smooth cap and held at that along its own direction; across that direction it keeps a little of
    // its end-of-step damping (`Muscle::keep`), so a light bone on a cut muscle is still held. Then the
    // step is solved again
    let mut acc = first;
    let mut solved = base.is_none();
    let mut cut = 0;
    for _ in 0..CUT_PASSES {
        let mut marks: Vec<Option<(Vec3<S>, S, Vec3<S>, Vec3<S>)>> = Vec::with_capacity(muscles.len());
        let mut any = 0;
        for m in &muscles {
            let k = m.first;
            let at = if m.ball { g3(&acc, k) } else { Vec3::new(acc[k], S::zero(), S::zero()) };
            let t = m.p - at * m.d;
            let size2 = t.len2();
            let knee = KNEE * m.cap.val();
            if size2.val() > knee * knee {
                let size = size2.sqrt();
                let share = soft_cap(size, m.cap).0 / size;
                marks.push(Some((t * share, m.d.min(m.keep) * share, t / size, at)));
                any += 1;
            } else {
                marks.push(None);
            }
        }
        if any == 0 {
            break;
        }
        let (mut a2, mut r2) = match &base {
            Some((ab, rb)) => (ab.clone(), rb.clone()),
            None => (a.clone(), rhs.clone()),
        };
        for (m, mark) in muscles.iter().zip(&marks) {
            let Some((f, across, dir, at)) = *mark else { continue };
            let k = m.first;
            let more = f - m.p + cut_answer(S::one(), S::zero(), dir, at) * across;
            if m.ball {
                add3(&mut r2, k, more);
                for r in 0..3 {
                    for q in r..3 {
                        let mut x = -(dir.get(r) * dir.get(q) * across);
                        if r == q {
                            x = x + (across - m.d);
                        }
                        a2.add_at(k + r, k + q, x);
                        if r != q {
                            a2.add_at(k + q, k + r, x);
                        }
                    }
                }
            } else {
                r2[k] += more.x;
                a2.add_at(k, k, -m.d);
            }
        }
        acc = solve(&a2, &r2)?;
        for (m, mark) in muscles.iter_mut().zip(marks) {
            m.cut = mark;
        }
        cut = any;
        solved = true;
    }
    if !solved {
        if let Some((ab, rb)) = &base {
            acc = solve(ab, rb)?;
        }
    }

    // what was given, as it stands at the end of the step
    let mut torque = vec![Vec3::zero(); n];
    for m in &muscles {
        let k = m.first;
        let aj = if m.ball { g3(&acc, k) } else { Vec3::new(acc[k], S::zero(), S::zero()) };
        let t = match m.cut {
            None => m.p - aj * m.d,
            Some((f, across, dir, at)) => f - cut_answer(S::one(), S::zero(), dir, aj - at) * across,
        };
        torque[m.link] = if m.ball { t } else { model.links[m.link].axis * t.x };
    }
    let mut limit = vec![Vec3::zero(); n];
    for &(i, e, kl, c) in &limits {
        let l = &model.links[i];
        let k = l.first;
        let ball = l.kind == JointKind::Ball;
        let v = if ball {
            g3(&state.v, k) + g3(&acc, k).scale(h)
        } else {
            Vec3::new(state.v[k] + acc[k] * h, S::zero(), S::zero())
        };
        let t = e * (kl - c * e.dot(v));
        limit[i] = if ball { t } else { l.axis * t.x };
    }
    for pr in &presses {
        let mut dv = Vec3::zero();
        for &(idx, col) in &cols[pr.from..pr.to] {
            dv = dv + col * acc[idx];
        }
        let f = floor[pr.point];
        let up = if pr.lifted { S::zero() } else { f.y - pr.cn * dv.y * h };
        floor[pr.point] =
            Vec3::new(f.x - (pr.txx * dv.x + pr.txz * dv.z) * h, up, f.z - (pr.txz * dv.x + pr.tzz * dv.z) * h);
    }
    let helper_force = help_f - cut_answer(help_fc.0, help_fc.1, help_fc.2, g3(&acc, 3)) * (params.helper_kd * h);
    let helper_torque =
        state.root_rot.rotate(help_t - cut_answer(help_tc.0, help_tc.1, help_tc.2, g3(&acc, 0)) * (params.helper_dr * h));

    // 6. on in time
    let next = integrate(model, state, &acc, h);
    Ok((next, next_contacts, StepOut { torque, limit, floor, helper_force, helper_torque, acc, cut, lifted }))
}

/// What a frame (several steps) did. The forces and torques are the MEAN over the frame's steps
#[derive(Clone, Debug, PartialEq)]
pub struct FrameOut {
    /// The simulated time after this frame, seconds
    pub time: f64,
    /// How many steps it took
    pub steps: usize,
    /// Per link, the muscle torque (see `StepOut::torque`)
    pub torque: Vec<V3>,
    /// Per floor point, the floor's force on the body, world axes
    pub floor: Vec<V3>,
    /// The helper's force and torque on the root, world axes
    pub helper_force: V3,
    pub helper_torque: V3,
    /// How many times a muscle was held back by its strength, over all the steps
    pub cut: usize,
    /// How many times a floor point was let go so the floor would not pull, over all the steps
    pub lifted: usize,
    /// The centre of mass and its velocity after the frame
    pub com: V3,
    pub com_vel: V3,
}

/// The simulator in plain numbers: a body, its world and where it is now
#[derive(Clone, Debug)]
pub struct Sim {
    pub model: Model<f64>,
    pub params: Params<f64>,
    pub state: State<f64>,
    pub contacts: Contacts<f64>,
    /// Simulated time so far, seconds
    pub time: f64,
    /// What the last step did
    pub last: StepOut<f64>,
}

impl Sim {
    /// A body standing in its rest pose, with the default world of `Params::from_spec`
    pub fn new(spec: &BodySpec) -> Result<Sim, String> {
        Sim::with_params(spec, Params::from_spec(spec))
    }

    /// The same with your own numbers
    pub fn with_params(spec: &BodySpec, params: Params<f64>) -> Result<Sim, String> {
        let mut model = Model::<f64>::new(spec)?;
        params.check(&model)?;
        model.gravity = params.gravity;
        let state = State::rest(&model);
        let contacts = Contacts::new(params.points.len());
        let last = StepOut::quiet(model.links.len(), model.nv, params.points.len());
        Ok(Sim { model, params, state, contacts, time: 0.0, last })
    }

    /// Puts the body in this pose, not moving; the floor forgets where the points were held
    pub fn set_pose(&mut self, pose: &Pose) {
        self.state = State::from_pose(&self.model, pose);
        self.contacts = Contacts::new(self.params.points.len());
    }

    /// Puts the body in this state (checked first); the floor forgets where the points were held
    pub fn set_state(&mut self, state: State<f64>) -> Result<(), String> {
        state.check(&self.model)?;
        self.state = state;
        self.contacts = Contacts::new(self.params.points.len());
        Ok(())
    }

    /// The pose the body is in
    pub fn pose(&self) -> Pose {
        self.state.to_pose()
    }

    /// The control that holds the rest pose
    pub fn rest_control(&self) -> Control<f64> {
        Control::rest(&self.model)
    }

    /// One step of `params.h` seconds. On an error the body is left as it was before the step
    pub fn step(&mut self, control: &Control<f64>) -> Result<(), String> {
        if self.model.gravity != self.params.gravity {
            self.model.gravity = self.params.gravity;
        }
        let (next, contacts, out) = step(&self.model, &self.params, &self.state, &self.contacts, control)?;
        let real = next.root_pos.finite()
            && next.root_rot.finite()
            && next.rot.iter().all(|q| q.finite())
            && next.v.iter().all(|x| x.is_finite());
        if !real {
            return Err("the step gave numbers that are not real (the simulation has blown up): the body was left as \
                        it was before the step. Start again from a good pose, or use a shorter step or softer muscles"
                .into());
        }
        self.state = next;
        self.contacts = contacts;
        self.last = out;
        self.time += self.params.h;
        Ok(())
    }

    /// A frame of `dt` seconds in `substeps` steps (a 60 Hz frame: `frame(&control, 1.0 / 60.0, 8)`). The
    /// step length becomes `dt / substeps`. The control is held for the whole frame
    pub fn frame(&mut self, control: &Control<f64>, dt: f64, substeps: usize) -> Result<FrameOut, String> {
        if !(dt > 0.0 && dt.is_finite()) || substeps == 0 {
            return Err(format!(
                "a frame needs a length above zero and at least one step (got {dt} s in {substeps} steps): a 60 Hz \
                 frame is frame(&control, 1.0 / 60.0, 8)"
            ));
        }
        self.params.h = dt / substeps as f64;
        let mut out = FrameOut {
            time: self.time,
            steps: 0,
            torque: vec![geom::ZERO; self.model.links.len()],
            floor: vec![geom::ZERO; self.params.points.len()],
            helper_force: geom::ZERO,
            helper_torque: geom::ZERO,
            cut: 0,
            lifted: 0,
            com: geom::ZERO,
            com_vel: geom::ZERO,
        };
        let share = 1.0 / substeps as f64;
        for _ in 0..substeps {
            self.step(control)?;
            for (sum, t) in out.torque.iter_mut().zip(&self.last.torque) {
                *sum = geom::add(*sum, geom::scale(t.val(), share));
            }
            for (sum, f) in out.floor.iter_mut().zip(&self.last.floor) {
                *sum = geom::add(*sum, geom::scale(f.val(), share));
            }
            out.helper_force = geom::add(out.helper_force, geom::scale(self.last.helper_force.val(), share));
            out.helper_torque = geom::add(out.helper_torque, geom::scale(self.last.helper_torque.val(), share));
            out.cut += self.last.cut;
            out.lifted += self.last.lifted;
            out.steps += 1;
        }
        out.time = self.time;
        out.com = self.com();
        out.com_vel = self.com_vel();
        Ok(out)
    }

    /// True when link `k` is `link` or hangs from it
    fn under(&self, mut k: usize, link: usize) -> bool {
        loop {
            if k == link {
                return true;
            }
            match self.model.links.get(k).and_then(|l| l.parent) {
                Some(p) if p < k => k = p,
                _ => return false,
            }
        }
    }

    /// The floor's force (world axes, newtons, last step) on a link and everything that hangs from it (a
    /// foot with its toes), and the centre of pressure: the point of the floor that force acts through.
    /// With no load the centre is the middle of the link's floor points
    pub fn foot_force(&self, link: usize) -> (V3, V3) {
        let kin = fk(&self.model, &self.state);
        let (mut force, mut load, mut centre, mut middle, mut count) = (geom::ZERO, 0.0, geom::ZERO, geom::ZERO, 0usize);
        for (k, pt) in self.params.points.iter().enumerate() {
            if !self.under(pt.link, link) {
                continue;
            }
            let p = kin.point(pt.link, pt.local).val();
            let f = self.last.floor.get(k).map(|f| f.val()).unwrap_or(geom::ZERO);
            force = geom::add(force, f);
            let up = f[1].max(0.0);
            load += up;
            centre = geom::add(centre, geom::scale(p, up));
            middle = geom::add(middle, p);
            count += 1;
        }
        let at = if load > 1e-9 {
            geom::scale(centre, 1.0 / load)
        } else if count > 0 {
            geom::scale(middle, 1.0 / count as f64)
        } else {
            kin.pos.get(link).map(|p| p.val()).unwrap_or(geom::ZERO)
        };
        (force, [at[0], self.params.floor, at[2]])
    }

    /// The floor's whole force on the body in the last step, world axes
    pub fn floor_force(&self) -> V3 {
        self.last.floor.iter().fold(geom::ZERO, |sum, f| geom::add(sum, f.val()))
    }

    /// The centre of mass, world
    pub fn com(&self) -> V3 {
        com(&self.model, &fk(&self.model, &self.state)).val()
    }

    /// The velocity of the centre of mass, world
    pub fn com_vel(&self) -> V3 {
        let (lin, _) = momentum(&self.model, &fk(&self.model, &self.state));
        if self.model.mass > 0.0 { geom::scale(lin.val(), 1.0 / self.model.mass) } else { geom::ZERO }
    }

    /// Linear momentum and angular momentum about the centre of mass, world axes
    pub fn momentum(&self) -> (V3, V3) {
        let (lin, ang) = momentum(&self.model, &fk(&self.model, &self.state));
        (lin.val(), ang.val())
    }

    /// Energy of motion and of height (zero height at the world's origin), joules
    pub fn energy(&self) -> (f64, f64) {
        let kin = fk(&self.model, &self.state);
        let (kinetic, _) = energy(&self.model, &kin);
        let along = geom::dot(self.params.gravity.val(), com(&self.model, &kin).val());
        (kinetic, -self.model.mass * along)
    }

    /// The muscle torque of every link in the last step (see `StepOut::torque`)
    pub fn torques(&self) -> Vec<V3> {
        self.last.torque.iter().map(|t| t.val()).collect()
    }
}
