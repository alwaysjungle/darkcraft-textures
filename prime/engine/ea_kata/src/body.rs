//! The body as a tree of rigid links with mass: what the physics is worked out on. Everything here is
//! generic over `math::Scalar`, so the same code runs on plain numbers, on `Dual` and on the tape. The
//! dynamics (`rnea`, `crba`, `forward`, `jt`, `integrate`) are in `dynamics.rs` and are handed on from here,
//! so `use ea_kata::body::*` gives all of it.
//!
//! THE VELOCITY CONVENTION (the one place it is written down)
//! `State::v` has `Model::nv` numbers, link after link in link order; link i's numbers start at
//! `model.links[i].first`:
//! - link 0, the root (6 numbers): first its TURN RATE, three numbers, written in the ROOT'S OWN frame
//!   (radians per second about the root's own x, y and z axes); then the LINEAR VELOCITY of the root's joint
//!   point, three numbers, in WORLD axes (metres per second).
//! - a Ball joint (3 numbers): the child's turn rate relative to its parent, written in the CHILD'S frame.
//!   So the joint's turn changes as `rot * exp(rate * dt)`: the small turn goes on the RIGHT.
//! - a Hinge (1 number): the rate of its angle about its axis, radians per second.
//! Accelerations (`acc`) are the rates of change of exactly these numbers. Joint forces (`tau`) are the
//! forces that do work on them: for the root a moment about the root's joint point in the root's frame
//! (N·m), then a force in world axes (N); for a Ball a moment in the child's frame; for a Hinge the moment
//! about its axis.
//! Why the root's linear velocity is in world axes and not in the root's own frame (the textbook choice):
//! one step of the simulator adds `acc * dt` to these numbers. In the root's own frame a body that spins
//! while it flies needs a "turn with the frame" term in that sum, and a step of that size leaves a little
//! over every time: the flying speed across the spin axis grows by the factor
//! exp(spin * spin * dt * time / 2), which is 4 % in two seconds for a body turning once a second at 1 ms
//! steps. In world axes there is no such term. (The turn rate stays in the root's frame, where a link's
//! inertia does not change as it turns. This is the free joint of MuJoCo: linear part in the world,
//! turning part in the body.)
//!
//! PUBLIC ITEMS
//! - `GRAVITY` (9.81) and `MIN_THICK` (shapes thinner than 1 mm count as 1 mm thick for their inertia).
//! - `shape_inertia(&Shape, mass) -> [[f64; 3]; 3]`: the turning inertia of a solid capsule, box or ball of
//!   even density about its own middle, in rest axes.
//! - `JointKind`: `Free` (the root), `Ball`, `Hinge`.
//! - `MLink<S>`: one link of the model: `name`, `parent`, `kind`, `axis` (a hinge's unit axis, the same in
//!   the parent's and the link's frame), `offset` (where its joint sits in the PARENT's frame), `anchor`
//!   (its joint at rest, body rest space, plain numbers), `mass`, `com` (centre of mass measured from its
//!   joint, link frame), `mc` (mass times `com`), `inertia` (turning inertia about its JOINT, link frame),
//!   `first` (its first index in the velocity vector), `dof` (6, 3 or 1).
//!   `MLink::momentum(turn, lin)`: its moment of momentum about its joint and its linear momentum.
//! - `Model<S>`: `name`, `links`, `nv` (all the degrees of freedom), `gravity` (a world vector you may
//!   change, (0, -9.81, 0) to start with), `mass`. `Model::new(&BodySpec) -> Result`, `n()`, `find(name)`,
//!   `local(link, rest_point)` (a body-rest-space point as a point of that link's own frame),
//!   `cast::<T>()` (the same model in another number type, all constants: `model.cast::<Var>()`).
//! - `State<S>` { `root_pos`, `root_rot`, `rot`, `v` }: `rot[i]` is link i's turn relative to its parent in
//!   the parent's frame (the `Pose` convention); a hinge's is a pure turn about its axis. `rot[0]` is a COPY
//!   of `root_rot`; the physics reads `root_rot` only, so turn the root with `set_root_rot`.
//!   `State::rest(model)`, `from_pose(model, &Pose)` (velocities zero), `to_pose()`, `check(model)`,
//!   `joint_rot(i)` (link i's own turn: `root_rot` for link 0, `rot[i]` for the rest),
//!   `root_vel()` / `set_root_vel(lin, turn)` (both in WORLD axes), `turn_rate(model, link)` /
//!   `set_turn_rate(model, link, rate)` (a link's turn rate relative to its parent written in the PARENT's
//!   frame, link 0's in the world: the convention of `kin::vel`), `advance(model, d)` (every joint moved on
//!   by its part of `d`, as if `d` were velocity times time), `delta(model, &other)` (the `d` that takes
//!   this state to the other), `numbers()` / `from_numbers(model, &[S])` (the state as one flat list:
//!   root_pos 3, root_rot 4, rot[1..] 4 each, v) and `map(f)` (the same state in another number type,
//!   for example `state.map(Var::input)`; `f` sees the numbers in the order of `numbers()`).
//! - `fk(&Model, &State) -> Kin<S>`: where everything is and how it moves. `Kin` { `pos` (world position of
//!   each link's joint), `rot` (world orientation), `mat` (the same as a matrix: link axes to world axes),
//!   `jmat` (the joint's own turn as a matrix: link axes to the parent's axes), `turn` (the link's whole
//!   turn rate, in its OWN frame), `lin` (the velocity of its joint point, in its OWN frame) }.
//!   `Kin::point(link, local)`, `point_vel(link, local)` (world position and world velocity of a point of
//!   a link), `local(link, world_point)`, `turn_world(link)`.
//! - `com(&Model, &Kin)`: the centre of mass. `momentum(&Model, &Kin) -> (linear, angular about the centre
//!   of mass)`, world axes. `energy(&Model, &Kin) -> (kinetic, potential)`; potential is zero at the
//!   world's origin and grows against gravity.
//! - From `dynamics.rs`: `Ext`, `rnea`, `crba`, `forward`, `jt`, `jt_add`, `integrate`, and the `_kin`
//!   forms that take a `Kin` already worked out.
//!
//! THINGS TO KNOW
//! - Nothing here stops the program. A state or a vector that is too short counts the missing numbers as
//!   zero (a missing turn as no turn), extra numbers are ignored, an index past the last link gives a zero
//!   vector. Use `State::check` on a state that came from outside.
//! - A `Kin` belongs to the state it was made from; make a new one after the state changes.
//! - For the tape build the model with `Model::<Var>::new(spec)`, or with `model.cast::<Var>()` from a
//!   plain one (that carries over a gravity you changed): every number in it is a constant and costs no
//!   node.
use crate::geom::{self, Q4, V3};
use crate::math::{Mat3, Quat, Scalar, Vec3};
use crate::spec::{BodySpec, Joint, Pose, Shape, hinge_angle};
use std::f64::consts::PI;

pub use crate::dynamics::{Ext, crba, crba_kin, forward, forward_kin, integrate, jt, jt_add, rnea, rnea_kin};

/// Gravity a model starts with, metres per second squared (downward along -Y)
pub const GRAVITY: f64 = 9.81;

/// Metres. A shape thinner than this is given this thickness when its inertia is worked out, so that no
/// link can be turned with no effort at all (the solve would have nothing to divide by)
pub const MIN_THICK: f64 = 1e-3;

/// Number `k` of a list, or zero when the list is too short
pub(crate) fn at<S: Scalar>(x: &[S], k: usize) -> S {
    x.get(k).copied().unwrap_or_else(S::zero)
}

/// Numbers `k`, `k + 1`, `k + 2` of a list as a vector
pub(crate) fn at3<S: Scalar>(x: &[S], k: usize) -> Vec3<S> {
    Vec3::new(at(x, k), at(x, k + 1), at(x, k + 2))
}

/// Writes number `k` of a list; does nothing when the list is too short
pub(crate) fn put<S: Scalar>(out: &mut [S], k: usize, x: S) {
    if let Some(o) = out.get_mut(k) {
        *o = x;
    }
}

pub(crate) fn put3<S: Scalar>(out: &mut [S], k: usize, v: Vec3<S>) {
    put(out, k, v.x);
    put(out, k + 1, v.y);
    put(out, k + 2, v.z);
}

fn real(v: V3) -> bool {
    v.iter().all(|x| x.is_finite())
}

/// The turning inertia (kg·m²) of a solid shape of even density and this mass about its own middle, in
/// rest axes. A capsule is a rod with round ends along its own line from `a` to `b`; a box is square to
/// the axes; a ball is a ball. Shapes thinner than `MIN_THICK` count as that thick.
pub fn shape_inertia(shape: &Shape, mass: f64) -> [[f64; 3]; 3] {
    let mut out = [[0.0; 3]; 3];
    match shape {
        Shape::Capsule { a, b, r } => {
            let r = r.abs().max(MIN_THICK);
            let d = geom::sub(*b, *a);
            let l = geom::len(d);
            // the straight part and the two round ends (together one ball) share the mass by volume
            let v_rod = PI * r * r * l;
            let v_ball = 4.0 / 3.0 * PI * r * r * r;
            let m_rod = mass * v_rod / (v_rod + v_ball);
            let m_ball = mass * v_ball / (v_rod + v_ball);
            // about the capsule's own line, and about any line across it through its middle
            let along = 0.5 * m_rod * r * r + 0.4 * m_ball * r * r;
            let across = m_rod * (r * r / 4.0 + l * l / 12.0) + m_ball * (0.4 * r * r + l * l / 4.0 + 0.375 * r * l);
            let e = geom::unit(d);
            for i in 0..3 {
                for j in 0..3 {
                    // e[i] * e[j] first, so that the table comes out exactly symmetric
                    out[i][j] = (along - across) * (e[i] * e[j]) + if i == j { across } else { 0.0 };
                }
            }
        }
        Shape::Box { lo, hi } => {
            let s = [0, 1, 2].map(|i| (hi[i] - lo[i]).abs().max(MIN_THICK));
            out[0][0] = mass / 12.0 * (s[1] * s[1] + s[2] * s[2]);
            out[1][1] = mass / 12.0 * (s[0] * s[0] + s[2] * s[2]);
            out[2][2] = mass / 12.0 * (s[0] * s[0] + s[1] * s[1]);
        }
        Shape::Ball { r, .. } => {
            let r = r.abs().max(MIN_THICK);
            for (i, row) in out.iter_mut().enumerate() {
                row[i] = 0.4 * mass * r * r;
            }
        }
    }
    out
}

/// How a link of the model is joined to its parent
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointKind {
    /// The root: free in space, 6 numbers (see the velocity convention at the top of this file)
    Free,
    /// Turns any way, 3 numbers
    Ball,
    /// Turns about `MLink::axis` only, 1 number
    Hinge,
}

/// One rigid link of the model. Vectors are in the link's own frame unless said otherwise: origin at the
/// link's joint, axes parallel to the world's when the body is in its rest pose
#[derive(Clone, Debug, PartialEq)]
pub struct MLink<S> {
    pub name: String,
    /// The link it hangs from (always an earlier link); `None` for link 0
    pub parent: Option<usize>,
    pub kind: JointKind,
    /// A hinge's axis, unit length: the same in the parent's frame and in the link's own. Zero for the rest
    pub axis: Vec3<S>,
    /// Where its joint sits, measured from the parent's joint in the PARENT's frame. Zero for link 0
    pub offset: Vec3<S>,
    /// Its joint at rest, body rest space (plain numbers: for `Model::local`)
    pub anchor: V3,
    /// Kilograms
    pub mass: S,
    /// Its centre of mass, measured from its joint
    pub com: Vec3<S>,
    /// `mass` times `com`
    pub mc: Vec3<S>,
    /// Its turning inertia about its JOINT (not about its centre of mass), kg·m²
    pub inertia: Mat3<S>,
    /// Its first index in the velocity vector
    pub first: usize,
    /// How many numbers of the velocity vector are its own: 6 (root), 3 (ball) or 1 (hinge)
    pub dof: usize,
}

impl<S: Scalar> MLink<S> {
    /// What the link carries when it turns at `turn` and its joint point moves at `lin` (both in the link's
    /// frame): its moment of momentum about its joint, and its linear momentum
    pub fn momentum(&self, turn: Vec3<S>, lin: Vec3<S>) -> (Vec3<S>, Vec3<S>) {
        (self.inertia * turn + self.mc.cross(lin), lin * self.mass + turn.cross(self.mc))
    }
}

/// The whole body as the physics sees it
#[derive(Clone, Debug, PartialEq)]
pub struct Model<S> {
    /// The name of the `BodySpec` it was made from
    pub name: String,
    /// Parents come before children; link 0 is the root
    pub links: Vec<MLink<S>>,
    /// The number of degrees of freedom: the length of every velocity, acceleration and joint-force vector
    pub nv: usize,
    /// Gravity as a world vector, (0, -9.81, 0) from `Model::new`. Set it to zero for a body in space
    pub gravity: Vec3<S>,
    /// Kilograms, all links together
    pub mass: S,
}

impl<S: Scalar> Model<S> {
    /// The model of a body. Fails, with a message that says which link, when the description does not pass
    /// `BodySpec::check` or holds a number that is infinite or not a number
    pub fn new(spec: &BodySpec) -> Result<Model<S>, String> {
        spec.check()?;
        let mut links = Vec::with_capacity(spec.links.len());
        let (mut nv, mut total) = (0, 0.0);
        for l in &spec.links {
            let shape_ok = match &l.shape {
                Shape::Capsule { a, b, r } => real(*a) && real(*b) && r.is_finite(),
                Shape::Box { lo, hi } => real(*lo) && real(*hi),
                Shape::Ball { c, r } => real(*c) && r.is_finite(),
            };
            if !(real(l.anchor) && real(l.com) && l.mass.is_finite() && shape_ok) {
                return Err(format!(
                    "link \"{}\": its anchor, centre of mass, mass and shape must all be real numbers, and one of them \
                     is infinite or not a number. Look at the body description (or the rig) it was made from",
                    l.name
                ));
            }
            // inertia about the shape's middle, moved to the joint with the centre of mass the spec gives
            let c = geom::sub(l.com, l.anchor);
            let cc = geom::dot(c, c);
            let mut inertia = shape_inertia(&l.shape, l.mass);
            for i in 0..3 {
                for j in 0..3 {
                    let d = if i == j { cc } else { 0.0 };
                    inertia[i][j] += l.mass * (d - c[i] * c[j]);
                }
            }
            let (kind, axis) = match &l.joint {
                Joint::Free => (JointKind::Free, geom::ZERO),
                Joint::Ball => (JointKind::Ball, geom::ZERO),
                Joint::Hinge { axis } => (JointKind::Hinge, geom::unit(*axis)),
            };
            let offset = match l.parent {
                Some(p) => geom::sub(l.anchor, spec.links[p].anchor),
                None => geom::ZERO,
            };
            let dof = l.joint.dof();
            links.push(MLink {
                name: l.name.clone(),
                parent: l.parent,
                kind,
                axis: Vec3::cst(axis),
                offset: Vec3::cst(offset),
                anchor: l.anchor,
                mass: S::cst(l.mass),
                com: Vec3::cst(c),
                mc: Vec3::cst(geom::scale(c, l.mass)),
                inertia: Mat3::cst(inertia),
                first: nv,
                dof,
            });
            nv += dof;
            total += l.mass;
        }
        Ok(Model { name: spec.name.clone(), links, nv, gravity: Vec3::cst([0.0, -GRAVITY, 0.0]), mass: S::cst(total) })
    }

    /// The same model in another number type, every number of it a constant. `model.cast::<Var>()` is the
    /// model for the tape with whatever was changed by hand (gravity, a mass) carried over
    pub fn cast<T: Scalar>(&self) -> Model<T> {
        let v = |x: Vec3<S>| Vec3::<T>::cst(x.val());
        Model {
            name: self.name.clone(),
            links: self
                .links
                .iter()
                .map(|l| MLink {
                    name: l.name.clone(),
                    parent: l.parent,
                    kind: l.kind,
                    axis: v(l.axis),
                    offset: v(l.offset),
                    anchor: l.anchor,
                    mass: T::cst(l.mass.val()),
                    com: v(l.com),
                    mc: v(l.mc),
                    inertia: Mat3::cst(l.inertia.val()),
                    first: l.first,
                    dof: l.dof,
                })
                .collect(),
            nv: self.nv,
            gravity: v(self.gravity),
            mass: T::cst(self.mass.val()),
        }
    }

    /// How many links
    pub fn n(&self) -> usize {
        self.links.len()
    }

    /// The index of the link with this name
    pub fn find(&self, name: &str) -> Option<usize> {
        self.links.iter().position(|l| l.name == name)
    }

    /// A point given in body rest space (a contact of the `BodySpec`, a link's `point`) as a point of that
    /// link's own frame: what `Kin::point` and `Kin::point_vel` take. Zero for a link that does not exist
    pub fn local(&self, link: usize, rest_point: V3) -> Vec3<S> {
        match self.links.get(link) {
            Some(l) => Vec3::cst(geom::sub(rest_point, l.anchor)),
            None => Vec3::zero(),
        }
    }

    /// The parent of link `i`, when it is an earlier link (which `Model::new` makes sure of)
    pub(crate) fn parent(&self, i: usize) -> Option<usize> {
        self.links.get(i).and_then(|l| l.parent).filter(|&p| p < i)
    }

    /// True when every link's numbers lie inside the velocity vector (always so for a model from
    /// `Model::new`; a model changed by hand may not be)
    pub(crate) fn sound(&self) -> bool {
        self.links.iter().enumerate().all(|(i, l)| {
            let own = if self.parent(i).is_none() {
                6
            } else if l.kind == JointKind::Hinge {
                1
            } else {
                3
            };
            l.first + own <= self.nv
        })
    }
}

/// Where a body is and how it moves. See the velocity convention at the top of this file
#[derive(Clone, Debug, PartialEq)]
pub struct State<S> {
    /// World position of the root's joint, metres
    pub root_pos: Vec3<S>,
    /// The root's orientation in the world
    pub root_rot: Quat<S>,
    /// One turn per link, relative to its parent, in the parent's frame (the `Pose` convention); a hinge's
    /// is a pure turn about its axis. `rot[0]` is a copy of `root_rot` and is not read by the physics
    pub rot: Vec<Quat<S>>,
    /// `Model::nv` numbers: see the velocity convention
    pub v: Vec<S>,
}

impl<S: Scalar> State<S> {
    /// The rest pose, standing where the body was described, not moving
    pub fn rest(model: &Model<S>) -> State<S> {
        let root = model.links.first().map(|l| l.anchor).unwrap_or(geom::ZERO);
        State {
            root_pos: Vec3::cst(root),
            root_rot: Quat::ident(),
            rot: vec![Quat::ident(); model.links.len()],
            v: vec![S::zero(); model.nv],
        }
    }

    /// A pose as a state that is not moving. Turns are brought to unit length, a turn the pose does not
    /// have (or one that is not a number) counts as no turn, and a hinge keeps only its turn about its axis
    pub fn from_pose(model: &Model<S>, pose: &Pose) -> State<S> {
        let mut rot = Vec::with_capacity(model.links.len());
        for (i, l) in model.links.iter().enumerate() {
            let q = pose.rot.get(i).copied().unwrap_or(geom::IDENT);
            let q = if q.iter().all(|x| x.is_finite()) { geom::qnorm(q) } else { geom::IDENT };
            let q = match l.kind {
                JointKind::Hinge => {
                    let axis = l.axis.val();
                    geom::qaxis(axis, hinge_angle(axis, q))
                }
                _ => q,
            };
            rot.push(Quat::cst(q));
        }
        let root = if real(pose.root) { pose.root } else { geom::ZERO };
        State {
            root_pos: Vec3::cst(root),
            root_rot: rot.first().copied().unwrap_or_else(Quat::ident),
            rot,
            v: vec![S::zero(); model.nv],
        }
    }

    /// The pose of this state (velocities are left behind)
    pub fn to_pose(&self) -> Pose {
        let mut rot: Vec<Q4> = self.rot.iter().map(|q| q.val()).collect();
        if let Some(r) = rot.first_mut() {
            *r = self.root_rot.val();
        }
        Pose { root: self.root_pos.val(), rot }
    }

    /// Says what is wrong with a state for this model (sizes, numbers that are not real, turns that are
    /// not unit length), or Ok
    pub fn check(&self, model: &Model<S>) -> Result<(), String> {
        if self.rot.len() != model.links.len() {
            return Err(format!(
                "the state has {} turns and the body has {} links: make the state with State::from_pose or State::rest \
                 for this body",
                self.rot.len(),
                model.links.len()
            ));
        }
        if self.v.len() != model.nv {
            return Err(format!(
                "the state has {} velocity numbers and the body has {} degrees of freedom: make the state with \
                 State::from_pose or State::rest for this body",
                self.v.len(),
                model.nv
            ));
        }
        if !(self.root_pos.finite() && self.root_rot.finite() && self.v.iter().all(|x| x.finite())) {
            return Err("the state holds a number that is infinite or not a number (the simulation has blown up, or \
                        the pose it was made from was bad): start again from a good pose"
                .into());
        }
        let mut turns = vec![(0usize, self.root_rot)];
        turns.extend(self.rot.iter().copied().enumerate().skip(1));
        for (i, q) in turns {
            if !q.finite() || (q.norm2().val() - 1.0).abs() > 1e-6 {
                return Err(format!(
                    "the turn of link {i} \"{}\" is not unit length (its length squared is {}): bring it back with \
                     Quat::unit, or make the state with State::from_pose",
                    model.links[i].name,
                    q.norm2().val()
                ));
            }
        }
        Ok(())
    }

    /// Turns the root (and keeps the copy in `rot[0]` equal)
    pub fn set_root_rot(&mut self, q: Quat<S>) {
        self.root_rot = q;
        if let Some(r) = self.rot.first_mut() {
            *r = q;
        }
    }

    /// The root's velocity in WORLD axes: (velocity of the root's joint point, the root's turn rate)
    pub fn root_vel(&self) -> (Vec3<S>, Vec3<S>) {
        (at3(&self.v, 3), self.root_rot.rotate(at3(&self.v, 0)))
    }

    /// Sets the root's velocity from WORLD axes: the velocity of the root's joint point and its turn rate
    pub fn set_root_vel(&mut self, lin: Vec3<S>, turn: Vec3<S>) {
        if self.v.len() < 6 {
            self.v.resize(6, S::zero());
        }
        put3(&mut self.v, 0, self.root_rot.conj().rotate(turn));
        put3(&mut self.v, 3, lin);
    }

    /// A link's turn rate relative to its parent, written in the PARENT's frame (link 0: relative to the
    /// world, in world axes), radians per second: the convention of `Pose` and of `kin::vel`
    pub fn turn_rate(&self, model: &Model<S>, link: usize) -> Vec3<S> {
        let Some(l) = model.links.get(link) else { return Vec3::zero() };
        match l.kind {
            JointKind::Free => self.root_rot.rotate(at3(&self.v, l.first)),
            JointKind::Ball => self.joint_rot(link).rotate(at3(&self.v, l.first)),
            JointKind::Hinge => l.axis * at(&self.v, l.first),
        }
    }

    /// Sets a link's part of the velocity vector from its turn rate relative to its parent written in the
    /// PARENT's frame (link 0: in world axes). A hinge takes the part about its axis
    pub fn set_turn_rate(&mut self, model: &Model<S>, link: usize, rate: Vec3<S>) {
        let Some(l) = model.links.get(link) else { return };
        if self.v.len() < model.nv {
            self.v.resize(model.nv, S::zero());
        }
        match l.kind {
            JointKind::Free => put3(&mut self.v, l.first, self.root_rot.conj().rotate(rate)),
            JointKind::Ball => {
                let own = self.joint_rot(link).conj().rotate(rate);
                put3(&mut self.v, l.first, own);
            }
            JointKind::Hinge => put(&mut self.v, l.first, l.axis.dot(rate)),
        }
    }

    /// Link i's own turn: `root_rot` for link 0, `rot[i]` for the rest, no turn when the list is too short
    pub fn joint_rot(&self, i: usize) -> Quat<S> {
        if i == 0 { self.root_rot } else { self.rot.get(i).copied().unwrap_or_else(Quat::ident) }
    }

    /// The state with every joint moved on by its part of `d`, as if `d` were velocity times time (see the
    /// velocity convention): the root turns by `d[0..3]` about its own axes and moves by `d[3..6]` in the
    /// world, a ball turns by its three numbers about its own axes, a hinge by its one number about its
    /// axis. Velocities are kept as they are. Turns come out at unit length; a hinge stays an exact turn
    /// about its axis
    pub fn advance(&self, model: &Model<S>, d: &[S]) -> State<S> {
        let mut out = State {
            root_pos: self.root_pos,
            root_rot: self.root_rot,
            rot: Vec::with_capacity(model.links.len()),
            v: self.v.clone(),
        };
        for (i, l) in model.links.iter().enumerate() {
            let k = l.first;
            match l.kind {
                JointKind::Free => {
                    out.root_rot = (self.root_rot * Quat::exp(at3(d, k))).unit();
                    out.root_pos = self.root_pos + at3(d, k + 3);
                    out.rot.push(out.root_rot);
                }
                JointKind::Ball => out.rot.push((self.joint_rot(i) * Quat::exp(at3(d, k))).unit()),
                JointKind::Hinge => out.rot.push(Quat::axis(l.axis, self.joint_rot(i).angle_about(l.axis) + at(d, k))),
            }
        }
        out
    }

    /// The `d` for which `self.advance(model, &d)` is the pose of `to` (the short way round for every
    /// joint). Velocities play no part
    pub fn delta(&self, model: &Model<S>, to: &State<S>) -> Vec<S> {
        let mut d = vec![S::zero(); model.nv];
        for (i, l) in model.links.iter().enumerate() {
            let k = l.first;
            match l.kind {
                JointKind::Free => {
                    put3(&mut d, k, (self.root_rot.conj() * to.root_rot).log());
                    put3(&mut d, k + 3, to.root_pos - self.root_pos);
                }
                JointKind::Ball => put3(&mut d, k, (self.joint_rot(i).conj() * to.joint_rot(i)).log()),
                JointKind::Hinge => {
                    let mut a = to.joint_rot(i).angle_about(l.axis) - self.joint_rot(i).angle_about(l.axis);
                    if a.val() > PI {
                        a -= 2.0 * PI;
                    } else if a.val() < -PI {
                        a += 2.0 * PI;
                    }
                    put(&mut d, k, a);
                }
            }
        }
        d
    }

    /// The whole state as one flat list: root_pos (3), root_rot (x, y, z, w), then `rot[1]`, `rot[2]`...
    /// (x, y, z, w each), then `v`. Good for making tape inputs and for reading slopes back
    pub fn numbers(&self) -> Vec<S> {
        let mut out = Vec::with_capacity(3 + 4 * self.rot.len().max(1) + self.v.len());
        out.extend([self.root_pos.x, self.root_pos.y, self.root_pos.z]);
        out.extend([self.root_rot.x, self.root_rot.y, self.root_rot.z, self.root_rot.w]);
        for q in self.rot.iter().skip(1) {
            out.extend([q.x, q.y, q.z, q.w]);
        }
        out.extend(self.v.iter().copied());
        out
    }

    /// A state from the flat list of `numbers()`. Nothing is changed: turns are NOT brought to unit length
    pub fn from_numbers(model: &Model<S>, x: &[S]) -> Result<State<S>, String> {
        let n = model.links.len().max(1);
        let want = 3 + 4 * n + model.nv;
        if x.len() != want {
            return Err(format!(
                "a state of this body is {want} numbers (3 for the root's position, 4 for each of {n} turns, {} \
                 velocities) and {} were given: take the list from State::numbers of a state of the same body",
                model.nv,
                x.len()
            ));
        }
        let q = |k: usize| Quat::new(x[k], x[k + 1], x[k + 2], x[k + 3]);
        Ok(State {
            root_pos: Vec3::new(x[0], x[1], x[2]),
            root_rot: q(3),
            rot: (0..model.links.len()).map(|i| q(3 + 4 * i)).collect(),
            v: x[3 + 4 * n..].to_vec(),
        })
    }

    /// The same state in another number type: `f` is given every number in the order of `numbers()`.
    /// `state.map(Var::input)` puts a state on the tape, `state.map(|x| x.val())` takes it off
    pub fn map<T: Scalar>(&self, mut f: impl FnMut(S) -> T) -> State<T> {
        let root_pos = Vec3::new(f(self.root_pos.x), f(self.root_pos.y), f(self.root_pos.z));
        let root_rot = Quat::new(f(self.root_rot.x), f(self.root_rot.y), f(self.root_rot.z), f(self.root_rot.w));
        let mut rot = Vec::with_capacity(self.rot.len());
        if !self.rot.is_empty() {
            rot.push(root_rot);
        }
        for q in self.rot.iter().skip(1) {
            rot.push(Quat::new(f(q.x), f(q.y), f(q.z), f(q.w)));
        }
        let v = self.v.iter().map(|&x| f(x)).collect();
        State { root_pos, root_rot, rot, v }
    }
}

/// Where every link is and how it moves, worked out from a `State` by `fk`
#[derive(Clone, Debug, PartialEq)]
pub struct Kin<S> {
    /// World position of each link's joint
    pub pos: Vec<Vec3<S>>,
    /// World orientation of each link
    pub rot: Vec<Quat<S>>,
    /// The same as a matrix: it takes a vector in the link's axes to world axes
    pub mat: Vec<Mat3<S>>,
    /// The link's own joint turn as a matrix: it takes a vector in the link's axes to its PARENT's axes
    /// (for link 0 this is `mat[0]`)
    pub jmat: Vec<Mat3<S>>,
    /// Each link's whole turn rate (not the joint's alone), written in the link's OWN frame
    pub turn: Vec<Vec3<S>>,
    /// The velocity of each link's joint point, written in the link's OWN frame
    pub lin: Vec<Vec3<S>>,
}

impl<S: Scalar> Kin<S> {
    /// How many links
    pub fn n(&self) -> usize {
        self.pos.len()
    }

    /// True when this was made for a body of `n` links
    pub(crate) fn fits(&self, n: usize) -> bool {
        self.pos.len() == n
            && self.rot.len() == n
            && self.mat.len() == n
            && self.jmat.len() == n
            && self.turn.len() == n
            && self.lin.len() == n
    }

    /// Where a point of a link is in the world. `local` is in the link's own frame (`Model::local` makes
    /// one from a rest-space point)
    pub fn point(&self, link: usize, local: Vec3<S>) -> Vec3<S> {
        if link >= self.pos.len().min(self.mat.len()) {
            return Vec3::zero();
        }
        self.pos[link] + self.mat[link] * local
    }

    /// The world velocity of a point of a link (`local` in the link's own frame)
    pub fn point_vel(&self, link: usize, local: Vec3<S>) -> Vec3<S> {
        if link >= self.mat.len().min(self.turn.len()).min(self.lin.len()) {
            return Vec3::zero();
        }
        self.mat[link] * (self.lin[link] + self.turn[link].cross(local))
    }

    /// A world point as a point of a link's own frame (the opposite of `point`)
    pub fn local(&self, link: usize, world_point: Vec3<S>) -> Vec3<S> {
        if link >= self.pos.len().min(self.mat.len()) {
            return Vec3::zero();
        }
        self.mat[link].tmul_vec(world_point - self.pos[link])
    }

    /// A link's whole turn rate in world axes
    pub fn turn_world(&self, link: usize) -> Vec3<S> {
        if link >= self.mat.len().min(self.turn.len()) {
            return Vec3::zero();
        }
        self.mat[link] * self.turn[link]
    }
}

/// Where every link of the body is and how it moves, from the state
pub fn fk<S: Scalar>(model: &Model<S>, state: &State<S>) -> Kin<S> {
    let n = model.links.len();
    let mut k = Kin {
        pos: Vec::with_capacity(n),
        rot: Vec::with_capacity(n),
        mat: Vec::with_capacity(n),
        jmat: Vec::with_capacity(n),
        turn: Vec::with_capacity(n),
        lin: Vec::with_capacity(n),
    };
    for (i, l) in model.links.iter().enumerate() {
        let f = l.first;
        match model.parent(i) {
            None => {
                let m = state.root_rot.to_mat();
                k.pos.push(state.root_pos);
                k.rot.push(state.root_rot);
                k.mat.push(m);
                k.jmat.push(m);
                k.turn.push(at3(&state.v, f));
                // the root's linear velocity is kept in world axes: bring it into the root's frame
                k.lin.push(m.tmul_vec(at3(&state.v, f + 3)));
            }
            Some(p) => {
                let q = state.joint_rot(i);
                let j = q.to_mat();
                let world = k.rot[p] * q;
                let own = match l.kind {
                    JointKind::Hinge => l.axis * at(&state.v, f),
                    _ => at3(&state.v, f),
                };
                k.pos.push(k.pos[p] + k.mat[p] * l.offset);
                k.rot.push(world);
                k.mat.push(world.to_mat());
                k.jmat.push(j);
                k.turn.push(j.tmul_vec(k.turn[p]) + own);
                k.lin.push(j.tmul_vec(k.lin[p] + k.turn[p].cross(l.offset)));
            }
        }
    }
    k
}

/// The body's centre of mass, world
pub fn com<S: Scalar>(model: &Model<S>, kin: &Kin<S>) -> Vec3<S> {
    let mut sum = Vec3::zero();
    let mut mass = S::zero();
    for (i, l) in model.links.iter().enumerate().take(kin.n().min(kin.mat.len())) {
        sum += kin.pos[i] * l.mass + kin.mat[i] * l.mc;
        mass += l.mass;
    }
    if mass.val() > 0.0 { sum / mass } else { sum }
}

/// The body's momentum in world axes: linear (kg·m/s), and angular about its centre of mass (kg·m²/s)
pub fn momentum<S: Scalar>(model: &Model<S>, kin: &Kin<S>) -> (Vec3<S>, Vec3<S>) {
    let (mut linear, mut angular) = (Vec3::zero(), Vec3::zero());
    if !kin.fits(model.links.len()) {
        return (linear, angular);
    }
    let centre = com(model, kin);
    for (i, l) in model.links.iter().enumerate() {
        let (about_joint, lin) = l.momentum(kin.turn[i], kin.lin[i]);
        let lin = kin.mat[i] * lin;
        linear += lin;
        angular += kin.mat[i] * about_joint + (kin.pos[i] - centre).cross(lin);
    }
    (linear, angular)
}

/// The body's energy, joules: (kinetic, potential). The potential is zero with the centre of mass at the
/// world's origin and grows as the body is lifted against `model.gravity`
pub fn energy<S: Scalar>(model: &Model<S>, kin: &Kin<S>) -> (S, S) {
    let (mut kinetic, mut lifted) = (S::zero(), Vec3::zero());
    if !kin.fits(model.links.len()) {
        return (kinetic, S::zero());
    }
    for (i, l) in model.links.iter().enumerate() {
        let (about_joint, lin) = l.momentum(kin.turn[i], kin.lin[i]);
        kinetic += kin.turn[i].dot(about_joint) + kin.lin[i].dot(lin);
        lifted += kin.pos[i] * l.mass + kin.mat[i] * l.mc;
    }
    (kinetic * 0.5, -model.gravity.dot(lifted))
}
