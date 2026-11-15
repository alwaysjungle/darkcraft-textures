//! The physics body follows a reference pose with its own muscles and keeps its balance.
//!
//! API CARD
//! - `PhysOpt { assist, gravity, friction, substeps, strength, balance, carry }`: the world and the helper.
//!   `assist` is the helper's cap as a share of the body's weight (0 = muscles only, 0.15 to start with);
//!   `gravity` in m/s2 (9.81); `friction` of the floor against a sole (0.9); `substeps` in one frame (8);
//!   `strength` multiplies every muscle's strength (1); `balance` scales the balance feedback (1; 0 = off);
//!   `carry` (true) works out each joint's load ahead of time, see below.
//! - `RefHint { feet_down, com_ref }`: what the maker of the reference knows: which feet (left, right) are
//!   meant to carry weight, and where the centre of mass should be (None = worked out from the reference).
//! - `Tracker::new(&BodySpec, start: &Pose)`: a body standing in `start`, not moving.
//!   `options(PhysOpt)`; `step(dt, reference, hint) -> Result<Pose, String>` (one frame; the pose the body
//!   is really in afterwards); `push(link, impulse)` (newton-seconds, world axes, given over the next
//!   frame at the link's centre of mass); `reset(&Pose)` (stand it there again, not moving);
//!   `state() -> PhysState`; `muscle(link) -> Muscle`; `set_muscle(link, kp, kd, strength, limit)` (None
//!   leaves a number as it is); `history(frames) -> Vec<Hist>` (the last frames, oldest first, each with the
//!   state before it, the control that was applied and the reference: enough to replay them exactly).
//!   `sim` and `spec` are public for readers (the simulator's own numbers).
//! - `PhysState { time, mass, com, com_vel, feet: [Foot { down, force, cop }; 2] (left, right), margin,
//!   assist_n, assist_pct, assist (the helper's force, world axes), track_deg, fallen,
//!   torques: Vec<(link, N·m, share of its strength)> }`.
//!   `margin` is how far the centre of mass is inside the support under the feet, metres (negative: outside).
//!   `assist_pct` is the helper's force as a percentage of the body's weight (0 = the muscles did it all).
//!   `track_deg` is the root-mean-square turn between the body's joints and the reference's, degrees.
//!
//! HOW IT KEEPS ITS BALANCE
//! 1. Every joint's muscle pulls toward the reference's turn, with the reference's turn rate as the rate to
//!    match (the simulator's stable PD muscles).
//! 1b. Loads ahead (`carry`). A plain muscle spring sags under load by load / kp: a bent knee of the
//!    standard body gives 5 degrees, which tips the whole trunk backward. So the torque each joint needs to
//!    hold the REFERENCE pose still is worked out first (gravity on everything that hangs from the joint,
//!    and the floor's push under the feet that carry weight) and the muscle's target is moved by that
//!    torque / kp. It is knowledge of the reference only, not feedback, so it cannot make the body shake.
//! 2. Feedback at the ankles and hips. The error is how far the centre of mass is from where the reference has it,
//!    both measured from the middle of the feet that carry weight, plus `LOOK` seconds of its speed (where
//!    it is about to be). Each carrying foot's target is tilted by `GAIN * error / height`, at most
//!    `MOST` radians, so the floor pushes the body back: the ankle strategy of a standing person.
//! 3. The HELPER: a spring from the pelvis to the reference's pelvis, capped at `assist` times the body's
//!    weight. `state().assist_pct` says how much of it was used.
//! 4. The reference is LAID OVER THE BODY (`anchor()`): it is moved along the floor so that the feet it
//!    stands on are where the body's own feet stand. A body that has stepped a little short of its
//!    reference, or been pushed along the floor, is therefore not dragged after it by the helper: the helper
//!    and the feedback only hold the body over its own feet the way the reference stands over its feet.
//!    Where the body is in the world is the body's own business; `anchor()` says how far it is from where
//!    the reference would have it.
//! A body pushed past what 1 to 3 can hold falls for real; `state().fallen` says so and `reset` stands it up.
use crate::body::State;
use crate::geom::{self, V3};
use crate::kin;
use crate::math::{Quat, Vec3};
use crate::sim::{Contacts, Control, FrameOut, Sim};
use crate::spec::{BodySpec, Pose};
use std::collections::VecDeque;

/// Seconds of the centre of mass's speed that count as error (where it is about to be)
pub const LOOK: f64 = 0.25;
/// Ankle feedback: radians of tilt per (metre of error / metre of height)
pub const GAIN: f64 = 1.2;
/// The most the feedback tilts a foot's target, radians
pub const MOST: f64 = 0.16;
/// Seconds over which the feedback's tilt follows the error (keeps it from chattering)
pub const EASE: f64 = 0.04;
/// Hip feedback: radians of trunk lean per (metre of error / metre of height), and the most it leans
pub const HIP_GAIN: f64 = 0.8;
pub const HIP_MOST: f64 = 0.35;
/// The body counts as fallen when its pelvis is tipped this far (radians) from where the reference has it,
/// or is this far below it (a share of the pelvis's standing height)
pub const FALLEN_TIP: f64 = 1.05;
pub const FALLEN_LOW: f64 = 0.4;
/// How much of its muscles' strength a body that is going down lets go
pub const SLACK: f64 = 0.75;
/// How many frames `history` can give back
pub const HISTORY: usize = 240;
/// Seconds over which the reference is laid over the body's own feet
pub const ANCHOR: f64 = 0.08;

/// The world and the helper
#[derive(Clone, Debug, PartialEq)]
pub struct PhysOpt {
    pub assist: f64,
    pub gravity: f64,
    pub friction: f64,
    pub substeps: usize,
    pub strength: f64,
    pub balance: f64,
    /// Work out each joint's load ahead (true to start with); false = plain muscles that sag under load
    pub carry: bool,
}

impl Default for PhysOpt {
    fn default() -> PhysOpt {
        PhysOpt { assist: 0.15, gravity: 9.81, friction: 0.9, substeps: 8, strength: 1.0, balance: 1.0, carry: true }
    }
}

/// What the maker of the reference knows about it
#[derive(Clone, Debug, PartialEq)]
pub struct RefHint {
    /// Which feet are meant to carry weight: left, right
    pub feet_down: [bool; 2],
    /// Where the centre of mass should be (world); None = the reference pose's own
    pub com_ref: Option<V3>,
}

/// One foot on the floor
#[derive(Clone, Debug, PartialEq)]
pub struct Foot {
    pub down: bool,
    /// The floor's upward push on it, newtons
    pub force: f64,
    /// Where that push acts, [x, z]
    pub cop: [f64; 2],
}

/// One joint's muscle
#[derive(Clone, Debug, PartialEq)]
pub struct Muscle {
    pub kp: f64,
    pub kd: f64,
    pub strength: f64,
    /// [lowest, highest] for each of the three angles of `geom::split` (a hinge: row 0 only)
    pub limit: [[f64; 2]; 3],
}

/// What the body is doing, in numbers
#[derive(Clone, Debug, PartialEq)]
pub struct PhysState {
    pub time: f64,
    pub mass: f64,
    pub com: V3,
    pub com_vel: V3,
    pub feet: [Foot; 2],
    pub margin: f64,
    pub assist_n: f64,
    pub assist_pct: f64,
    /// The helper's force itself, newtons in world axes (the mean over the last frame)
    pub assist: V3,
    pub track_deg: f64,
    pub fallen: bool,
    pub torques: Vec<(usize, f64, f64)>,
}

/// One past frame, enough to run it again exactly
#[derive(Clone)]
pub struct Hist {
    /// The body before the frame
    pub state: State<f64>,
    pub contacts: Contacts<f64>,
    /// What was applied during the frame
    pub control: Control<f64>,
    pub reference: Pose,
    pub dt: f64,
    pub substeps: usize,
}

pub struct Tracker {
    pub spec: BodySpec,
    pub sim: Sim,
    /// How much of the reference's own accelerations the muscles are told ahead: 0 = only the weight they
    /// carry (what is used), 1 = all of it. MEASURED: telling them all of it makes a walk worse, not better
    /// (the body at 1.2 m/s falls with it and walks without it), because the accelerations of a reference
    /// are known a frame and a half late and change sign within a tenth of a second where the feet change
    /// over. Kept for experiments and for the tuner
    pub lead: f64,
    opt: PhysOpt,
    base_strength: Vec<f64>,
    pending: Vec<(usize, V3)>,
    last_ref: Option<(Pose, V3)>,
    hist: VecDeque<Hist>,
    out: Option<FrameOut>,
    fallen: bool,
    track_deg: f64,
    rest_root_y: f64,
    feet: [Option<usize>; 2],
    /// the balance error, eased: [sideways, forward], metres
    err: [f64; 2],
    tilt: [f64; 2],
    hip: f64,
    /// 0 = holding its pose, 1 = going down or down: the muscles are slack
    slack: f64,
    /// how far the reference is moved along the floor to lie over the body's feet: [x, z], metres
    anchor: [f64; 2],
    /// where each link's centre of mass was in the last two reference frames, and each link's acceleration
    /// in the reference worked out from them (eased)
    ref_coms: VecDeque<Vec<V3>>,
    acc: Vec<V3>,
}

impl Tracker {
    pub fn new(spec: &BodySpec, start: &Pose) -> Result<Tracker, String> {
        let mut sim = Sim::new(spec)?;
        if start.rot.len() < spec.links.len() {
            return Err(format!("the start pose has {} turns but the body has {} links: give one turn per link", start.rot.len(), spec.links.len()));
        }
        sim.set_pose(start);
        let base_strength = sim.params.strength.clone();
        let mut t = Tracker {
            spec: spec.clone(),
            sim,
            lead: 0.0,
            opt: PhysOpt::default(),
            base_strength,
            pending: Vec::new(),
            last_ref: None,
            hist: VecDeque::new(),
            out: None,
            fallen: false,
            track_deg: 0.0,
            rest_root_y: spec.links[0].anchor[1],
            feet: [spec.find("foot.L"), spec.find("foot.R")],
            err: [0.0, 0.0],
            tilt: [0.0, 0.0],
            hip: 0.0,
            slack: 0.0,
            anchor: [0.0, 0.0],
            ref_coms: VecDeque::new(),
            acc: Vec::new(),
        };
        t.options(PhysOpt::default());
        Ok(t)
    }

    /// Sets the world and the helper. Numbers that make no sense are brought to the nearest that do
    pub fn options(&mut self, opt: PhysOpt) {
        let ok = |x: f64, d: f64| if x.is_finite() { x } else { d };
        let opt = PhysOpt {
            assist: ok(opt.assist, 0.15).clamp(0.0, 10.0),
            gravity: ok(opt.gravity, 9.81).clamp(0.0, 100.0),
            friction: ok(opt.friction, 0.9).clamp(0.0, 5.0),
            substeps: opt.substeps.clamp(1, 64),
            strength: ok(opt.strength, 1.0).clamp(0.0, 100.0),
            balance: ok(opt.balance, 1.0).clamp(0.0, 10.0),
            carry: opt.carry,
        };
        self.sim.params.gravity = Vec3::new(0.0, -opt.gravity, 0.0);
        // a sole's own friction is 0.9 (spec::Contact::mu); the floor's grip multiplies it
        self.sim.params.mu = opt.friction / 0.9;
        self.opt = opt;
        self.strengths();
    }

    /// Every muscle's strength as the simulator has it: its own, times the setting, less what a falling body
    /// lets go
    fn strengths(&mut self) {
        let k = self.opt.strength * (1.0 - SLACK * self.slack);
        for (i, s) in self.base_strength.iter().enumerate() {
            self.sim.params.strength[i] = s * k;
        }
    }

    pub fn opt(&self) -> &PhysOpt {
        &self.opt
    }

    /// The ankle feedback's tilt now, radians: [sideways, forward]
    pub fn feedback(&self) -> [f64; 2] {
        self.tilt
    }

    /// A shove: newton-seconds in world axes, given over the next frame at the link's centre of mass
    pub fn push(&mut self, link: usize, impulse: V3) {
        if link < self.spec.links.len() && impulse.iter().all(|x| x.is_finite()) {
            self.pending.push((link, impulse));
        }
    }

    /// Stands the body in this pose again, not moving
    pub fn reset(&mut self, pose: &Pose) {
        self.sim.set_pose(pose);
        self.pending.clear();
        self.last_ref = None;
        self.hist.clear();
        self.out = None;
        self.fallen = false;
        self.track_deg = 0.0;
        self.err = [0.0, 0.0];
        self.tilt = [0.0, 0.0];
        self.hip = 0.0;
        self.slack = 0.0;
        self.anchor = [0.0, 0.0];
        self.ref_coms.clear();
        self.acc.clear();
        self.strengths();
    }

    /// How far the body is, along the floor, from where the reference would have it: [x, z] in metres. The
    /// reference is laid over the body's own feet by this much (see the header, 4)
    pub fn anchor(&self) -> [f64; 2] {
        self.anchor
    }

    /// Has the body gone down (it stays so until `reset`)
    pub fn fallen(&self) -> bool {
        self.fallen
    }

    /// The balance feedback as it stands: how far the body's weight is off (metres, along the world's x and
    /// z), the tilt that gives the feet (radians: for its weight being off to its own left, to its own front)
    /// and the lean it gives the hips (radians)
    pub fn balance(&self) -> ([f64; 2], [f64; 2], f64) {
        (self.err, self.tilt, self.hip)
    }

    /// Takes the body's distance from its reference as given: the caller has moved the reference by it
    pub fn clear_anchor(&mut self) {
        self.anchor = [0.0, 0.0];
    }

    pub fn muscle(&self, link: usize) -> Option<Muscle> {
        if link >= self.spec.links.len() {
            return None;
        }
        let p = &self.sim.params;
        let (lo, hi) = (p.lo[link].val(), p.hi[link].val());
        Some(Muscle { kp: p.kp[link], kd: p.kd[link], strength: self.base_strength[link], limit: [[lo[0], hi[0]], [lo[1], hi[1]], [lo[2], hi[2]]] })
    }

    /// Changes one joint's muscle; None leaves a number as it is. Numbers below zero or not real are refused
    pub fn set_muscle(&mut self, link: usize, kp: Option<f64>, kd: Option<f64>, strength: Option<f64>, limit: Option<[[f64; 2]; 3]>) -> Result<Muscle, String> {
        if link == 0 || link >= self.spec.links.len() {
            return Err(format!("link {link} has no muscle: the body's joints are links 1 to {}", self.spec.links.len().saturating_sub(1)));
        }
        for (name, v) in [("kp", kp), ("kd", kd), ("strength", strength)] {
            if let Some(x) = v {
                if !(x >= 0.0) || (x.is_infinite() && name != "strength") {
                    return Err(format!("{name} must be a number that is zero or above (got {x})"));
                }
            }
        }
        if let Some(l) = limit {
            if l.iter().any(|r| !(r[0] <= r[1]) || !r[0].is_finite() || !r[1].is_finite()) {
                return Err("a limit is [lowest, highest] in radians with lowest not above highest, for each of the three angles".into());
            }
            self.sim.params.lo[link] = Vec3::new(l[0][0], l[1][0], l[2][0]);
            self.sim.params.hi[link] = Vec3::new(l[0][1], l[1][1], l[2][1]);
        }
        if let Some(x) = kp {
            self.sim.params.kp[link] = x;
        }
        if let Some(x) = kd {
            self.sim.params.kd[link] = x;
        }
        if let Some(x) = strength {
            self.base_strength[link] = x;
            self.strengths();
        }
        Ok(self.muscle(link).unwrap())
    }

    /// The last frames, oldest first (at most `HISTORY`)
    pub fn history(&self, frames: usize) -> Vec<Hist> {
        let skip = self.hist.len().saturating_sub(frames);
        self.hist.iter().skip(skip).cloned().collect()
    }

    /// The middle of the soles of the feet that count, on the floor plane: [x, z]
    fn feet_middle(&self, frame: &kin::Frame, which: [bool; 2]) -> Option<[f64; 2]> {
        let (mut s, mut n) = ([0.0, 0.0], 0.0);
        for (k, f) in self.feet.iter().enumerate() {
            if let (Some(f), true) = (f, which[k]) {
                let p = frame.point(&self.spec, *f, self.spec.links[*f].point);
                s = [s[0] + p[0], s[1] + p[2]];
                n += 1.0;
            }
        }
        if n > 0.0 { Some([s[0] / n, s[1] / n]) } else { None }
    }

    /// For every link, the turn (a rotation vector in the link's own frame) to add to its muscle's target so
    /// the muscle gives, at the reference pose, the torque the reference's own motion needs: against
    /// gravity, and to speed up and slow down everything that hangs from the joint the way the reference
    /// does (`acc` is each link's centre of mass's acceleration in the reference), with the floor carrying
    /// the body through the feet in `carrying`. The floor's push is what that motion needs as a whole (the
    /// body's mass times its acceleration, less gravity) and acts where it must for the body not to tip
    /// (at most 12 cm from the soles' middle); each foot's share of it follows where that point is between
    /// the feet. With no foot carrying there is no push: a body in the air only moves its limbs against
    /// each other.
    fn holding(&self, frame: &kin::Frame, acc: &[V3], carrying: [bool; 2]) -> Vec<V3> {
        let n = self.spec.links.len();
        let mut out = vec![geom::ZERO; n];
        let weight = self.spec.mass * self.opt.gravity;
        let floor = self.sim.params.floor;
        if !(weight > 0.0) {
            return out;
        }
        // what gravity and the link's own change of speed ask of each link (the force that would have to
        // act on it is the opposite), its sum and its moment about the world's origin
        let mut force = vec![geom::ZERO; n];
        let mut moment = vec![geom::ZERO; n];
        let (mut all, mut turn) = (geom::ZERO, geom::ZERO);
        for (i, l) in self.spec.links.iter().enumerate() {
            let a = acc.get(i).copied().unwrap_or(geom::ZERO);
            let w = [-l.mass * a[0], -l.mass * (self.opt.gravity + a[1]), -l.mass * a[2]];
            force[i] = w;
            moment[i] = geom::cross(frame.point(&self.spec, i, l.com), w);
            all = geom::add(all, w);
            turn = geom::add(turn, moment[i]);
        }
        let soles: Vec<(usize, V3)> = self
            .feet
            .iter()
            .enumerate()
            .filter_map(|(k, f)| f.filter(|_| carrying[k]).map(|f| (f, frame.point(&self.spec, f, self.spec.links[f].point))))
            .collect();
        // the floor's push: the opposite of all that, as long as it is a push (a floor cannot pull)
        let push = geom::scale(all, -1.0);
        if !soles.is_empty() && push[1] > 0.05 * weight {
            // where it acts on the floor so that the body does not tip: p x push = -turn, with p on the floor
            let at = [(floor * push[0] - turn[2]) / push[1], (floor * push[2] + turn[0]) / push[1]];
            let share: Vec<f64> = if soles.len() == 2 {
                let (a, b) = (soles[0].1, soles[1].1);
                let d = [b[0] - a[0], b[2] - a[2]];
                let l2 = d[0] * d[0] + d[1] * d[1];
                let t = if l2 > 1e-9 { (((at[0] - a[0]) * d[0] + (at[1] - a[2]) * d[1]) / l2).clamp(0.0, 1.0) } else { 0.5 };
                vec![1.0 - t, t]
            } else {
                vec![1.0]
            };
            let mid = soles.iter().zip(&share).fold([0.0, 0.0], |m, (s, w)| [m[0] + w * s.1[0], m[1] + w * s.1[2]]);
            let mut off = [at[0] - mid[0], at[1] - mid[1]];
            let far = off[0].hypot(off[1]);
            if far > 0.12 {
                off = [off[0] * 0.12 / far, off[1] * 0.12 / far];
            }
            for ((f, s), w) in soles.iter().zip(&share) {
                let part = geom::scale(push, *w);
                force[*f] = geom::add(force[*f], part);
                moment[*f] = geom::add(moment[*f], geom::cross([s[0] + off[0], floor, s[2] + off[1]], part));
            }
        }
        for i in (1..n).rev() {
            if let Some(p) = self.spec.links[i].parent {
                force[p] = geom::add(force[p], force[i]);
                moment[p] = geom::add(moment[p], moment[i]);
            }
        }
        for i in 1..n {
            let kp = self.sim.params.kp[i];
            let strength = self.sim.params.strength[i];
            if !(kp > 0.0) || !(strength > 0.0) {
                continue;
            }
            // what the outside turns this branch with, about its joint; the muscle gives the opposite
            let about = geom::sub(moment[i], geom::cross(frame.pos[i], force[i]));
            let mut turn = geom::scale(geom::qrot(geom::qconj(frame.rot[i]), about), -1.0 / kp);
            if let crate::spec::Joint::Hinge { axis } = &self.spec.links[i].joint {
                turn = geom::scale(*axis, geom::dot(turn, *axis));
            }
            let most = (strength / kp).min(0.5);
            let size = geom::len(turn);
            if size > most {
                turn = geom::scale(turn, most / size);
            }
            out[i] = turn;
        }
        out
    }

    /// Which feet press on the floor now (before the first frame: both)
    fn feet_pressing(&self) -> [bool; 2] {
        if self.out.is_none() {
            return [true, true];
        }
        let weight = self.spec.mass * self.opt.gravity;
        let mut down = [false, false];
        for (k, f) in self.feet.iter().enumerate() {
            if let Some(f) = f {
                down[k] = self.sim.foot_force(*f).0[1] > 0.02 * weight;
            }
        }
        down
    }

    /// One frame of `dt` seconds toward `reference`. Gives the pose the body is really in afterwards
    pub fn step(&mut self, dt: f64, reference: &Pose, hint: Option<&RefHint>) -> Result<Pose, String> {
        let n = self.spec.links.len();
        if reference.rot.len() < n {
            return Err(format!("the reference pose has {} turns but the body has {n} links: give one turn per link", reference.rot.len()));
        }
        if !(dt > 0.0 && dt.is_finite()) {
            return Err(format!("a frame needs a length above zero (got {dt} s)"));
        }
        let mut control = Control::from_pose(&self.sim.model, reference);
        let ref_frame = kin::fk(&self.spec, reference);
        let com_ref = hint.and_then(|h| h.com_ref).unwrap_or_else(|| kin::com(&self.spec, &ref_frame));
        let mut com_ref_vel = geom::ZERO;
        if let Some((prev, prev_com)) = &self.last_ref {
            let v = kin::vel(&self.spec, prev, reference, dt);
            control.rate = v.turn.iter().map(|t| Vec3::cst(*t)).collect();
            com_ref_vel = geom::scale(geom::sub(com_ref, *prev_com), 1.0 / dt);
            // the helper goes along with a reference that walks: its dampers work on what the pelvis does
            // against the reference's pelvis, not against the world
            control.root_rate = (Vec3::cst(v.root), Vec3::cst(geom::qrot(geom::qconj(reference.rot[0]), v.turn[0])));
        }
        // which feet the reference stands on: the hint, or the feet whose soles are on the floor in it
        let carrying = match hint {
            Some(h) => h.feet_down,
            None => {
                let mut down = [false, false];
                for (k, f) in self.feet.iter().enumerate() {
                    if let Some(f) = f {
                        down[k] = ref_frame.point(&self.spec, *f, self.spec.links[*f].point)[1] < self.sim.params.floor + 0.03;
                    }
                }
                down
            }
        };
        // 4. the reference is laid over the body: the feet both stand on (the reference by its plan, the body
        // by the floor's push) are brought together
        let pressing = self.feet_pressing();
        let body = self.sim.pose();
        let frame = kin::fk(&self.spec, &body);
        let shared = [carrying[0] && pressing[0], carrying[1] && pressing[1]];
        if self.out.is_some() {
            if let (Some(s), Some(s_ref)) = (self.feet_middle(&frame, shared), self.feet_middle(&ref_frame, shared)) {
                let a = (dt / ANCHOR).min(1.0);
                self.anchor = [self.anchor[0] + (s[0] - s_ref[0] - self.anchor[0]) * a, self.anchor[1] + (s[1] - s_ref[1] - self.anchor[1]) * a];
            }
        }
        // 2. ankle feedback, measured from the feet both stand on
        if self.opt.balance > 0.0 && (pressing[0] || pressing[1]) {
            let which = if shared[0] || shared[1] { Some(shared) } else if !(carrying[0] || carrying[1]) { Some(pressing) } else { None };
            let both = which.and_then(|w| Some((self.feet_middle(&frame, w)?, self.feet_middle(&ref_frame, w)?)));
            if both.is_none() {
                // the body stands on a foot the reference has in the air: nothing to measure from, so the
                // feedback fades
                let a = (dt / EASE).min(1.0);
                self.err = [self.err[0] * (1.0 - a), self.err[1] * (1.0 - a)];
            }
            if let Some((s, s_ref)) = both {
                let (c, v) = (self.sim.com(), self.sim.com_vel());
                let ex = (c[0] - s[0]) - (com_ref[0] - s_ref[0]) + LOOK * (v[0] - com_ref_vel[0]);
                let ez = (c[2] - s[1]) - (com_ref[2] - s_ref[1]) + LOOK * (v[2] - com_ref_vel[2]);
                let a = (dt / EASE).min(1.0);
                self.err = [self.err[0] + (ex - self.err[0]) * a, self.err[1] + (ez - self.err[1]) * a];
            }
            {
                let height = (self.sim.com()[1] - self.sim.params.floor).max(0.2);
                let k = self.opt.balance / height;
                // the error is kept along the world's axes; the feet and the hips answer along the BODY's own:
                // how far its weight is off to its left and to its front, whichever way it faces
                let ahead = geom::qrot(body.rot[0], geom::Z);
                let size = ahead[0].hypot(ahead[2]);
                let (c, s) = if size > 0.3 { (ahead[2] / size, ahead[0] / size) } else { (1.0, 0.0) };
                let off = [self.err[0] * c - self.err[1] * s, self.err[0] * s + self.err[1] * c];
                self.tilt = [(GAIN * k * off[0]).clamp(-MOST, MOST), (GAIN * k * off[1]).clamp(-MOST, MOST)];
                // too far forward (its +z): toes down, so the floor pushes the body back; too far left (its
                // +x): the sole's left edge down, so it is pushed to the right
                let delta = geom::qmul(geom::qaxis(geom::X, self.tilt[1]), geom::qaxis(geom::Z, -self.tilt[0]));
                for (k, f) in self.feet.iter().enumerate() {
                    if let (Some(f), true) = (f, pressing[k]) {
                        let q = control.target[*f].val();
                        control.target[*f] = Quat::cst(geom::qnorm(geom::qmul(q, delta)));
                    }
                }
                // the hips: too far forward, the trunk leans back over the legs (and the other way round), which
                // moves the body's mass itself and not only the place the floor pushes
                self.hip = (HIP_GAIN * k * off[1]).clamp(-HIP_MOST, HIP_MOST);
                let lean = geom::qaxis(geom::X, self.hip);
                for name in ["thigh.L", "thigh.R"] {
                    if let Some(i) = self.spec.find(name) {
                        let q = control.target[i].val();
                        control.target[i] = Quat::cst(geom::qnorm(geom::qmul(q, lean)));
                    }
                }
            }
        } else {
            self.err = [0.0, 0.0];
            self.tilt = [0.0, 0.0];
            self.hip = 0.0;
        }
        // 1b. the load each joint carries in the reference pose is worked out ahead and its muscle's target
        // is moved by load / kp, so a loaded joint does not sag (a bent knee carries the body at the height
        // the reference asks for, a raised arm stays up)
        // each link's acceleration in the reference, from its last three frames (a frame late, eased, and cut
        // at 3 g: a reference that jumps must not kick)
        let coms: Vec<V3> = (0..n).map(|i| ref_frame.point(&self.spec, i, self.spec.links[i].com)).collect();
        if self.acc.len() != n {
            self.acc = vec![geom::ZERO; n];
        }
        if let (Some(a), Some(b)) = (self.ref_coms.front(), self.ref_coms.back()) {
            if self.ref_coms.len() == 2 && a.len() == n && b.len() == n {
                for i in 0..n {
                    let mut x = geom::scale(geom::add(geom::sub(coms[i], geom::scale(b[i], 2.0)), a[i]), 1.0 / (dt * dt));
                    let size = geom::len(x);
                    if size > 30.0 {
                        x = geom::scale(x, 30.0 / size);
                    }
                    self.acc[i] = geom::scale(geom::add(self.acc[i], x), 0.5);
                }
            }
        }
        self.ref_coms.push_back(coms);
        while self.ref_coms.len() > 2 {
            self.ref_coms.pop_front();
        }
        if self.opt.carry && !self.fallen {
            let lead: Vec<V3> = self.acc.iter().map(|a| geom::scale(*a, self.lead)).collect();
            let ahead = self.holding(&ref_frame, &lead, carrying);
            for i in 1..n {
                if ahead[i] != geom::ZERO {
                    let q = control.target[i].val();
                    control.target[i] = Quat::cst(geom::qnorm(geom::qmul(q, geom::qexp(ahead[i]))));
                }
            }
        }
        // 3. the helper (it lets go of a body that is going down)
        let over = [reference.root[0] + self.anchor[0], reference.root[1], reference.root[2] + self.anchor[1]];
        control.root_target = (Vec3::cst(over), Quat::cst(geom::qnorm(reference.rot[0])));
        control.helper_cap = self.opt.assist * self.spec.mass * self.opt.gravity * (1.0 - self.slack);
        for (link, impulse) in std::mem::take(&mut self.pending) {
            control.push(&self.sim.model, link, self.spec.links[link].com, geom::scale(impulse, 1.0 / dt));
        }
        let before = (self.sim.state.clone(), self.sim.contacts.clone());
        let out = self.sim.frame(&control, dt, self.opt.substeps)?;
        self.hist.push_back(Hist { state: before.0, contacts: before.1, control, reference: reference.clone(), dt, substeps: self.opt.substeps });
        while self.hist.len() > HISTORY {
            self.hist.pop_front();
        }
        self.out = Some(out);
        self.last_ref = Some((reference.clone(), com_ref));
        let pose = self.sim.pose();
        let mut sum = 0.0;
        for i in 1..n {
            let a = geom::qangle(pose.rot[i], reference.rot[i]);
            sum += a * a;
        }
        self.track_deg = if n > 1 { (sum / (n - 1) as f64).sqrt().to_degrees() } else { 0.0 };
        // Falling is judged against the reference (a reference that bows or lies down is not a fall): how far
        // the pelvis is tipped from where the reference has it, and how far below it, as a share of the
        // pelvis's standing height
        let (up, ref_up) = (geom::qrot(pose.rot[0], geom::Y), geom::qrot(reference.rot[0], geom::Y));
        let tipped = geom::dot(up, ref_up).clamp(-1.0, 1.0).acos();
        let below = (reference.root[1] - pose.root[1]) / self.rest_root_y.max(0.1);
        if tipped > FALLEN_TIP || below > FALLEN_LOW {
            self.fallen = true;
        }
        // a body that is going down, or is down, stops straining to hold its pose: its muscles go slack over
        // a fifth of a second and it lands and lies like a body, not like a plank
        let going = self.fallen || tipped > 0.5 * FALLEN_TIP || below > 0.5 * FALLEN_LOW;
        self.slack += ((if going { 1.0 } else { 0.0 }) - self.slack) * (dt / 0.2).min(1.0);
        self.strengths();
        Ok(pose)
    }

    pub fn state(&self) -> PhysState {
        let weight = self.spec.mass * self.opt.gravity;
        let frame = kin::fk(&self.spec, &self.sim.pose());
        let com = self.sim.com();
        let hull = kin::support(&self.spec, &frame, self.sim.params.floor, 0.01);
        let foot = |f: Option<usize>| match f {
            Some(f) => {
                let (force, at) = self.sim.foot_force(f);
                Foot { down: force[1] > 0.02 * weight.max(1e-9), force: force[1], cop: [at[0], at[2]] }
            }
            None => Foot { down: false, force: 0.0, cop: [0.0, 0.0] },
        };
        let assist_n = self.out.as_ref().map(|o| geom::len(o.helper_force)).unwrap_or(0.0);
        let torques = self
            .sim
            .torques()
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, t)| {
                let (nm, s) = (geom::len(*t), self.sim.params.strength[i]);
                (i, nm, if s > 0.0 && s.is_finite() { nm / s } else { 0.0 })
            })
            .collect();
        PhysState {
            time: self.sim.time,
            mass: self.spec.mass,
            com,
            com_vel: self.sim.com_vel(),
            feet: [foot(self.feet[0]), foot(self.feet[1])],
            margin: kin::margin(&hull, [com[0], com[2]]),
            assist_n,
            assist_pct: if weight > 0.0 { 100.0 * assist_n / weight } else { 0.0 },
            assist: self.out.as_ref().map(|o| o.helper_force).unwrap_or(geom::ZERO),
            track_deg: self.track_deg,
            fallen: self.fallen,
            torques,
        }
    }
}
