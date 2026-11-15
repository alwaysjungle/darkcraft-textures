//! Physics run backward: the exact slope of a tracking error toward muscle settings.
//!
//! A ROLLOUT is a start state and one `Control` per frame; `sim::step` carries the body through
//! `substeps` steps of `params.h` seconds a frame, the frame's control held all the way. The LOSS says
//! how far that run stays from a list of reference poses (one per frame) and how hard and how roughly
//! the muscles worked. `grad` gives the slope of that loss toward chosen muscle settings.
//!
//! HOW `grad` WORKS
//! The rollout is first run forward on plain numbers, and the state (with the floor's anchors) before
//! every step is kept. Then it goes back from the last step to the first: the tape is emptied, that one
//! step is worked out again on the tape from its kept state, and one sweep backward gives the slope of
//! everything from that step on toward the step's own state (handed on to the step before) and toward
//! the settings (added up). Only one step is ever on the tape, so memory does not grow with the rollout.
//!
//! PUBLIC ITEMS
//! - `Rollout` { `start` (the state the body starts in), `contacts` (what the floor remembers at the
//!   start: `Contacts::new(points)` for a body just put down), `controls` (one `Control` per frame),
//!   `substeps` (steps per frame) }. `Rollout::new(..)`, `Rollout::follow(spec, &start_pose, &targets,
//!   substeps)` (start in a pose, not moving, and give frame f the target pose `targets[f]`),
//!   `Rollout::from_sim(&sim, controls, substeps)` (go on from where a `Sim` is), `frames()`, `steps()`.
//! - `Loss` { `w_track`, `w_root`, `w_effort`, `w_smooth` }: the weights of the four parts (below).
//!   `Loss::default()` is 1, 10, 0.1, 0.1; `Loss::tracking()` is 1, 10, 0, 0.
//! - `Parts` { `track`, `root`, `effort`, `smooth` }: the four parts of a loss, each already times its
//!   weight; `total()` adds them up.
//! - `Setting`: `Kp`, `Kd`, `Strength`, `Lo(k)`, `Hi(k)` (the low and the high end of the joint's range
//!   in angle k of `geom::split`: 0 x, 1 y, 2 z; a hinge has k = 0 only). `log()` is true for the first
//!   three, `label(hinge)` is its name.
//! - `Wrt` { `items`: a list of (link, `Setting`) }: the settings the slope is asked toward, in the order
//!   the answer comes in. `Wrt::new()`, `.add(link, setting)`, `Wrt::named(spec, &["shin.L", ..],
//!   &["kp", "kd", "strength", "lo", "hi", "limit"])` (link after link in the order given, and for each
//!   link the settings in the order given; "limit" is "lo" then "hi"; a ball joint's "lo" is its three
//!   angles x, y, z), `len()`, `is_empty()`, `names(spec)` ("shin.L.kp", "shin.L.lo", "thigh.L.hi.z"),
//!   `values(&params)`, `shift(&mut params, &by)` (moves every setting: kp, kd and strength are
//!   multiplied by exp(by), range ends have `by` added; one round of plain descent is
//!   `shift(params, -rate * grad)`).
//! - `GradOut` { `loss`, `parts`, `grad` (one slope per item of `Wrt`, in the same order), `names` (in
//!   that order too), `log` (true where the slope is per unit of ln(setting)), `steps`, `tape_nodes`
//!   (the most operations one step wrote on the tape; 0 from the two checkers), `cut_steps`,
//!   `lifted_steps` (in how many steps a muscle was held back by its strength, a floor point was let
//!   go) }. `of("shin.L.kp")` finds a slope by name, `per_doubling()` gives the slopes per doubling.
//! - `grad(spec, &params, &rollout, &reference, &loss, &wrt) -> Result<GradOut, String>`: the slopes, by
//!   running the simulator backward. Its cost does not grow with the number of settings.
//! - `grad_forward(..the same..)`: the same slopes by `Dual`, `FORWARD_AT_ONCE` (8) settings a pass, and
//!   `grad_diff(..the same.., eps)`: by central differences (two rollouts per setting). For checking.
//! - `forward(spec, &params, &rollout, &reference, &loss) -> Result<Forward, String>`: the rollout alone.
//!   `Forward` { `loss`, `parts`, `poses` (the pose at the end of every frame), `end`, `contacts` (the
//!   state and the floor's memory after the last step: where a next rollout starts), `cut_steps`,
//!   `lifted_steps` }.
//! - `SMOOTH_SCALE` (1e-4), `FORWARD_AT_ONCE` (8).
//!
//! THE LOSS (h is `params.h`; frame f is the steps f * substeps up to (f + 1) * substeps - 1)
//! - track: at the END of every frame, `w_track` times the mean over ALL links of the squared angle
//!   (radians) between the link's world orientation and the one it has in `reference[f]`.
//! - root: at the end of every frame, `w_root` times the squared distance (metres) of the root from
//!   `reference[f].root`.
//! - effort: at every step, `w_effort * h` times the mean over the links below the root of
//!   (muscle torque / strength) squared. A link with strength 0 or infinite adds nothing.
//! - smooth: at every step, `w_smooth * h * SMOOTH_SCALE` times the mean over the joints' degrees of
//!   freedom (all but the root's six) of the acceleration squared.
//! The frame parts are summed over the frames and the step parts over time, not averaged: a rollout
//! twice as long has about twice the loss.
//!
//! THE SLOPES
//! - For kp, kd and strength the slope is d loss / d ln(setting): the change of the loss when the
//!   setting grows by the factor e. Per doubling it is that times ln 2 (`GradOut::per_doubling`).
//!   Negative means: raising the setting lowers the loss. For range ends the slope is per radian.
//! - Every other number of `Params` stays as it is while a setting moves. `Params::from_spec` made
//!   `limit_k` from kp once; it does not follow kp here.
//!
//! THINGS TO KNOW
//! - `reference[f]` is the pose the body should be in at the END of frame f, so there are as many
//!   reference poses as frames. A frame's control is usually `Control::from_pose` of that same pose.
//! - The slopes are exact for the road the rollout took. The simulator has corners (a floor point
//!   starting to press, a joint reaching its range, a muscle reaching its strength): at a corner the
//!   loss has no jump but its slope has, and `grad` gives the slope on the side the rollout is on.
//!   Differences taken across a corner are off; that is why `grad_diff` wants a small `eps`
//!   (1e-6 works on the humanoid; tests/grad.rs prints what each `eps` reaches). Not smaller: a
//!   setting that hardly matters (a knee's kp while standing) moves the state by less than the last
//!   digits a number keeps, and at 1e-7 its difference is already 1 % off. `grad` and `grad_forward`
//!   have no such trouble: they agree to 13 digits.
//! - Nothing here stops the program: a list of the wrong length, a setting of the root, a kp of zero
//!   asked in log space or a rollout that blows up gives an `Err` that says what to do.
//! - `grad` empties this thread's tape before every step and when it is done: Vars made before the call
//!   are forgotten.
//! - Measured on the build PC at opt-level 2 (tests/grad.rs prints these lines, "GRAD|"), the 21-link
//!   humanoid: one gradient of 60 frames (480 steps, kp and kd of all 20 joints) takes 0.19 s, 19 times
//!   the plain rollout (10 ms), 0.38 ms a step backward; one step is 40 098 tape nodes (0.96 MB). On the
//!   0.25 s standing, reaching rollout `grad` and `grad_forward` are 1.7e-14 apart and `grad_diff` with
//!   eps 1e-6 is 2.3e-6 from both.
//! - The humanoid tests of tests/grad.rs need the body from `anat`: run them with
//!   `--features "grad anat"`. With `--features grad` alone only the three small-body tests run.
use crate::ad::{Dual, Var, tape};
use crate::body::{JointKind, Model, State};
use crate::geom::{self, Q4, V3};
use crate::math::{Quat, Scalar, Vec3};
use crate::sim::{Contacts, Control, Params, Sim, StepOut, step};
use crate::spec::{BodySpec, Joint, Pose};

/// What the squared joint accelerations are multiplied by in the loss, so that a smoothness weight
/// near 1 weighs about as much as a tracking weight near 1 (accelerations run to hundreds of rad/s²)
pub const SMOOTH_SCALE: f64 = 1e-4;

/// How many settings `grad_forward` carries through one pass of the rollout
pub const FORWARD_AT_ONCE: usize = 8;

/// A stretch of simulated time to take the slope over: where the body starts and what it is asked to do
/// in every frame
#[derive(Clone, Debug, PartialEq)]
pub struct Rollout {
    /// The state the body starts in
    pub start: State<f64>,
    /// What the floor remembers at the start (`Contacts::new(points)` for a body just put down)
    pub contacts: Contacts<f64>,
    /// One control per frame, held for all of that frame's steps
    pub controls: Vec<Control<f64>>,
    /// Steps per frame, each `params.h` seconds long (8 steps of 1/480 s make a 60 Hz frame)
    pub substeps: usize,
}

impl Rollout {
    pub fn new(start: State<f64>, contacts: Contacts<f64>, controls: Vec<Control<f64>>, substeps: usize) -> Rollout {
        Rollout { start, contacts, controls, substeps }
    }

    /// The body starts in the pose `start`, not moving, with nothing remembered by the floor (as many
    /// floor points as the body description has), and frame f is asked to turn to `targets[f]`
    pub fn follow(spec: &BodySpec, start: &Pose, targets: &[Pose], substeps: usize) -> Result<Rollout, String> {
        let model = Model::<f64>::new(spec)?;
        let n = model.links.len();
        if let Some(bad) = std::iter::once(start).chain(targets).find(|p| p.rot.len() != n) {
            return Err(format!(
                "a pose has {} turns and the body has {n} links: start from Pose::rest of this body and change that",
                bad.rot.len()
            ));
        }
        Ok(Rollout {
            start: State::from_pose(&model, start),
            contacts: Contacts::new(spec.links.iter().map(|l| l.contacts.len()).sum()),
            controls: targets.iter().map(|p| Control::from_pose(&model, p)).collect(),
            substeps,
        })
    }

    /// Goes on from where a `Sim` is now (its state and what its floor remembers)
    pub fn from_sim(sim: &Sim, controls: Vec<Control<f64>>, substeps: usize) -> Rollout {
        Rollout { start: sim.state.clone(), contacts: sim.contacts.clone(), controls, substeps }
    }

    /// How many frames it has
    pub fn frames(&self) -> usize {
        self.controls.len()
    }

    /// How many steps it has
    pub fn steps(&self) -> usize {
        self.controls.len().saturating_mul(self.substeps)
    }
}

/// The weights of the four parts of the loss. See "THE LOSS" at the top of this file
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loss {
    /// On the squared angle between every link's world orientation and the reference's, each frame
    pub w_track: f64,
    /// On the squared distance of the root from the reference's root, each frame
    pub w_root: f64,
    /// On (muscle torque / strength) squared, over time
    pub w_effort: f64,
    /// On the joints' accelerations squared (times `SMOOTH_SCALE`), over time
    pub w_smooth: f64,
}

impl Default for Loss {
    /// Follow the reference first, and do it without strain or jerks: 1, 10, 0.1, 0.1
    fn default() -> Loss {
        Loss { w_track: 1.0, w_root: 10.0, w_effort: 0.1, w_smooth: 0.1 }
    }
}

impl Loss {
    /// Only how well the reference is followed: 1, 10, 0, 0
    pub fn tracking() -> Loss {
        Loss { w_track: 1.0, w_root: 10.0, w_effort: 0.0, w_smooth: 0.0 }
    }

    fn check(&self) -> Result<(), String> {
        let named = [("w_track", self.w_track), ("w_root", self.w_root), ("w_effort", self.w_effort), ("w_smooth", self.w_smooth)];
        for (name, w) in named {
            if !(w >= 0.0 && w.is_finite()) {
                return Err(format!(
                    "the loss weight {name} is {w}: it must be a real number, zero or above (zero leaves that part out)"
                ));
            }
        }
        Ok(())
    }
}

/// The four parts of a loss, each already multiplied by its weight
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Parts {
    pub track: f64,
    pub root: f64,
    pub effort: f64,
    pub smooth: f64,
}

impl Parts {
    /// The loss: the four parts added up
    pub fn total(&self) -> f64 {
        self.track + self.root + self.effort + self.smooth
    }

    fn of(p: [f64; 4]) -> Parts {
        Parts { track: p[0], root: p[1], effort: p[2], smooth: p[3] }
    }
}

/// One number of a link's muscle or range that a slope can be asked toward
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// The muscle's spring (slope per unit of its natural logarithm)
    Kp,
    /// The muscle's damping (slope per unit of its natural logarithm)
    Kd,
    /// The most torque the muscle gives (slope per unit of its natural logarithm)
    Strength,
    /// The low end of the joint's range in angle 0, 1 or 2 of `geom::split` (a hinge: 0 only), per radian
    Lo(usize),
    /// The high end of the joint's range, the same way
    Hi(usize),
}

impl Setting {
    /// True for kp, kd and strength: their slope is per unit of ln(setting), and `Wrt::shift` multiplies
    pub fn log(self) -> bool {
        matches!(self, Setting::Kp | Setting::Kd | Setting::Strength)
    }

    /// Its name: "kp", "kd", "strength"; "lo" and "hi" for a hinge; "lo.x", "hi.z"... for a ball joint
    pub fn label(self, hinge: bool) -> String {
        let angle = |k: usize| ["x", "y", "z"][k.min(2)];
        match self {
            Setting::Kp => "kp".into(),
            Setting::Kd => "kd".into(),
            Setting::Strength => "strength".into(),
            Setting::Lo(_) if hinge => "lo".into(),
            Setting::Hi(_) if hinge => "hi".into(),
            Setting::Lo(k) => format!("lo.{}", angle(k)),
            Setting::Hi(k) => format!("hi.{}", angle(k)),
        }
    }

    /// The setting's number in these params (not a number when the link does not exist)
    fn get<S: Scalar>(self, p: &Params<S>, link: usize) -> S {
        let found = match self {
            Setting::Kp => p.kp.get(link).copied(),
            Setting::Kd => p.kd.get(link).copied(),
            Setting::Strength => p.strength.get(link).copied(),
            Setting::Lo(k) => p.lo.get(link).map(|v| v.get(k.min(2))),
            Setting::Hi(k) => p.hi.get(link).map(|v| v.get(k.min(2))),
        };
        found.unwrap_or(S::cst(f64::NAN))
    }

    /// Writes the setting's number into these params (nothing when the link does not exist)
    fn put<S: Scalar>(self, p: &mut Params<S>, link: usize, x: S) {
        match self {
            Setting::Kp => {
                if let Some(s) = p.kp.get_mut(link) {
                    *s = x;
                }
            }
            Setting::Kd => {
                if let Some(s) = p.kd.get_mut(link) {
                    *s = x;
                }
            }
            Setting::Strength => {
                if let Some(s) = p.strength.get_mut(link) {
                    *s = x;
                }
            }
            Setting::Lo(k) => {
                if let Some(v) = p.lo.get_mut(link) {
                    v[k.min(2)] = x;
                }
            }
            Setting::Hi(k) => {
                if let Some(v) = p.hi.get_mut(link) {
                    v[k.min(2)] = x;
                }
            }
        }
    }
}

/// The settings a slope is asked toward: (link, setting), in the order the slopes come back in
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wrt {
    pub items: Vec<(usize, Setting)>,
}

impl Wrt {
    /// Nothing yet
    pub fn new() -> Wrt {
        Wrt { items: Vec::new() }
    }

    /// The same list with one more setting at its end
    pub fn add(mut self, link: usize, what: Setting) -> Wrt {
        self.items.push((link, what));
        self
    }

    /// The settings of links by name: link after link in the order given, and for each link the
    /// settings in the order given. Settings are "kp", "kd", "strength", "lo", "hi" and "limit" (lo, then
    /// hi); a ball joint's "lo" and "hi" are three numbers each (x, y, z), a hinge's one
    pub fn named(spec: &BodySpec, links: &[&str], settings: &[&str]) -> Result<Wrt, String> {
        let mut w = Wrt::new();
        for name in links {
            let Some(i) = spec.find(name) else {
                let all: Vec<&str> = spec.links.iter().map(|l| l.name.as_str()).collect();
                return Err(format!("no link is named \"{name}\": this body has {}", all.join(", ")));
            };
            let angles = match spec.links[i].joint {
                Joint::Free => {
                    return Err(format!(
                        "\"{name}\" is the root: it has no muscle and no range, so there is nothing to take a slope \
                         toward. Name the links below it"
                    ));
                }
                Joint::Hinge { .. } => 1,
                Joint::Ball => 3,
            };
            for s in settings {
                match *s {
                    "kp" => w.items.push((i, Setting::Kp)),
                    "kd" => w.items.push((i, Setting::Kd)),
                    "strength" => w.items.push((i, Setting::Strength)),
                    "lo" => w.items.extend((0..angles).map(|k| (i, Setting::Lo(k)))),
                    "hi" => w.items.extend((0..angles).map(|k| (i, Setting::Hi(k)))),
                    "limit" | "limits" => {
                        w.items.extend((0..angles).map(|k| (i, Setting::Lo(k))));
                        w.items.extend((0..angles).map(|k| (i, Setting::Hi(k))));
                    }
                    other => {
                        return Err(format!(
                            "\"{other}\" is not a setting: use \"kp\", \"kd\", \"strength\", \"lo\", \"hi\" or \"limit\" \
                             (lo and hi)"
                        ));
                    }
                }
            }
        }
        Ok(w)
    }

    /// How many settings
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// "<link>.<setting>" for every item, in order: "shin.L.kp", "shin.L.lo", "thigh.L.hi.z"
    pub fn names(&self, spec: &BodySpec) -> Vec<String> {
        self.items
            .iter()
            .map(|&(link, what)| match spec.links.get(link) {
                Some(l) => format!("{}.{}", l.name, what.label(matches!(l.joint, Joint::Hinge { .. }))),
                None => format!("link{link}.{}", what.label(false)),
            })
            .collect()
    }

    /// The settings' numbers in these params, in order (not a number for a link that does not exist)
    pub fn values(&self, params: &Params<f64>) -> Vec<f64> {
        self.items.iter().map(|&(link, what)| what.get(params, link)).collect()
    }

    /// Moves every setting: kp, kd and strength are multiplied by exp(by), range ends have `by` added
    /// (radians). One round of plain descent is `shift(&mut params, &[-rate * slope, ..])`. On an error
    /// nothing is changed
    pub fn shift(&self, params: &mut Params<f64>, by: &[f64]) -> Result<(), String> {
        if by.len() != self.items.len() {
            return Err(format!(
                "{} moves were given for {} settings: give one per setting, in the order of Wrt::items",
                by.len(),
                self.items.len()
            ));
        }
        let mut moved = Vec::with_capacity(by.len());
        for (&(link, what), &d) in self.items.iter().zip(by) {
            let x = what.get(params, link);
            let y = if what.log() { x * d.exp() } else { x + d };
            if !y.is_finite() || (what.log() && !(y > 0.0)) {
                return Err(format!(
                    "moving {} of link {link} from {x} by {d} gives {y}, which is not a number a muscle or a range \
                     can have: the link must exist, the setting must be real (and above zero for kp, kd, strength) \
                     and the move must be a real number",
                    what.label(false)
                ));
            }
            moved.push(y);
        }
        for (&(link, what), y) in self.items.iter().zip(moved) {
            what.put(params, link, y);
        }
        Ok(())
    }

    /// Says what is wrong with this list for this body and these params, or Ok
    fn check(&self, model: &Model<f64>, params: &Params<f64>) -> Result<(), String> {
        let n = model.links.len();
        for (at, &(link, what)) in self.items.iter().enumerate() {
            if link == 0 || link >= n {
                return Err(format!(
                    "a slope was asked toward a setting of link {link}: the root (link 0) has no muscle and no range, \
                     and this body's other links are 1 to {}",
                    n.saturating_sub(1)
                ));
            }
            let l = &model.links[link];
            let hinge = l.kind == JointKind::Hinge;
            if self.items[..at].contains(&(link, what)) {
                return Err(format!("{} of link \"{}\" is asked for twice: name every setting once", what.label(hinge), l.name));
            }
            match what {
                Setting::Lo(k) | Setting::Hi(k) => {
                    if k > 2 || (hinge && k > 0) {
                        return Err(format!(
                            "range angle {k} of link \"{}\" does not exist: a hinge has angle 0 only, a ball joint 0, 1 \
                             and 2 (x, y, z of geom::split)",
                            l.name
                        ));
                    }
                }
                _ => {
                    let x = what.get(params, link);
                    if !(x > 0.0 && x.is_finite()) {
                        return Err(format!(
                            "{} of link \"{}\" is {x}: the slope is taken per doubling, and a setting that is zero or \
                             infinite has none. Leave it out, or give it a real value above zero first",
                            what.label(hinge),
                            l.name
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

/// A loss and its slopes toward the settings of a `Wrt`
#[derive(Clone, Debug, PartialEq)]
pub struct GradOut {
    /// The loss of the rollout
    pub loss: f64,
    /// Its four parts
    pub parts: Parts,
    /// One slope per item of the `Wrt`, in its order: per unit of ln(setting) for kp, kd and strength,
    /// per radian for range ends
    pub grad: Vec<f64>,
    /// "<link>.<setting>" for every slope, in the same order
    pub names: Vec<String>,
    /// True where the slope is per unit of ln(setting)
    pub log: Vec<bool>,
    /// How many steps the rollout has
    pub steps: usize,
    /// The most operations one step wrote on the tape (0 from `grad_forward` and `grad_diff`)
    pub tape_nodes: usize,
    /// In how many steps a muscle was held back by its strength
    pub cut_steps: usize,
    /// In how many steps a floor point was let go so that the floor would not pull
    pub lifted_steps: usize,
}

impl GradOut {
    /// The slope with this name ("shin.L.kp"), if it was asked for
    pub fn of(&self, name: &str) -> Option<f64> {
        self.names.iter().position(|n| n == name).and_then(|i| self.grad.get(i).copied())
    }

    /// The slopes as "change of the loss per doubling" for kp, kd and strength (range ends stay per
    /// radian)
    pub fn per_doubling(&self) -> Vec<f64> {
        self.grad
            .iter()
            .enumerate()
            .map(|(i, g)| if self.log.get(i).copied().unwrap_or(false) { g * std::f64::consts::LN_2 } else { *g })
            .collect()
    }
}

/// What a rollout did, on plain numbers
#[derive(Clone, Debug, PartialEq)]
pub struct Forward {
    pub loss: f64,
    pub parts: Parts,
    /// The pose at the end of every frame
    pub poses: Vec<Pose>,
    /// The state after the last step
    pub end: State<f64>,
    /// What the floor remembers after the last step
    pub contacts: Contacts<f64>,
    /// In how many steps a muscle was held back by its strength
    pub cut_steps: usize,
    /// In how many steps a floor point was let go
    pub lifted_steps: usize,
}

/// A reference pose as the loss reads it: where the root should be and every link's world orientation
struct RefFrame {
    root: V3,
    world: Vec<Q4>,
}

/// What every way of running a rollout needs first
struct Job {
    model: Model<f64>,
    refs: Vec<RefFrame>,
}

/// Checks everything that came from outside and makes the model and the reference frames
fn prepare(
    spec: &BodySpec,
    params: &Params<f64>,
    rollout: &Rollout,
    reference: &[Pose],
    loss: &Loss,
    wrt: Option<&Wrt>,
) -> Result<Job, String> {
    let mut model = Model::<f64>::new(spec)?;
    params.check(&model)?;
    model.gravity = params.gravity;
    loss.check()?;
    let n = model.links.len();
    if rollout.substeps == 0 {
        return Err("the rollout has 0 steps a frame: give at least one (8 steps of 1/480 s make a 60 Hz frame)".into());
    }
    if rollout.controls.is_empty() {
        return Err("the rollout has no frames: give one Control per frame".into());
    }
    rollout.start.check(&model)?;
    let np = params.points.len();
    if rollout.contacts.on.len() != np || rollout.contacts.anchor.len() != np {
        return Err(format!(
            "the rollout's contacts are for {} floor points and the params have {np}: start with Contacts::new({np}), \
             or take them from the Sim the start state came from",
            rollout.contacts.on.len()
        ));
    }
    if rollout.contacts.anchor.iter().any(|a| !(a[0].is_finite() && a[1].is_finite())) {
        return Err("the rollout's contacts hold a number that is not real: start with Contacts::new".into());
    }
    for (f, c) in rollout.controls.iter().enumerate() {
        if c.target.len() != n {
            return Err(format!(
                "the control of frame {f} has {} target turns and the body has {n} links: make it with \
                 Control::from_pose or Control::hold for this body",
                c.target.len()
            ));
        }
    }
    if reference.len() != rollout.controls.len() {
        return Err(format!(
            "there are {} reference poses and {} frames: give one reference pose per frame, the pose the body \
             should be in at the END of that frame",
            reference.len(),
            rollout.controls.len()
        ));
    }
    let mut refs = Vec::with_capacity(reference.len());
    for (f, pose) in reference.iter().enumerate() {
        if pose.rot.len() != n {
            return Err(format!(
                "reference pose {f} has {} turns and the body has {n} links: it must be a pose of this body",
                pose.rot.len()
            ));
        }
        let real = pose.root.iter().all(|x| x.is_finite()) && pose.rot.iter().all(|q| q.iter().all(|x| x.is_finite()));
        if !real {
            return Err(format!("reference pose {f} holds a number that is not real"));
        }
        let mut world: Vec<Q4> = Vec::with_capacity(n);
        for (i, l) in model.links.iter().enumerate() {
            let own = geom::qnorm(pose.rot[i]);
            let q = match l.parent {
                Some(p) if p < i => geom::qmul(world[p], own),
                _ => own,
            };
            world.push(q);
        }
        refs.push(RefFrame { root: pose.root, world });
    }
    if let Some(w) = wrt {
        w.check(&model, params)?;
    }
    Ok(Job { model, refs })
}

/// True when every number of the state is real
fn real<S: Scalar>(s: &State<S>) -> bool {
    s.root_pos.finite() && s.root_rot.finite() && s.rot.iter().all(|q| q.finite()) && s.v.iter().all(|x| x.finite())
}

/// The mean over all links of the squared angle between the link's world orientation and the reference's
fn track_term<S: Scalar>(model: &Model<S>, state: &State<S>, r: &RefFrame) -> S {
    let n = model.links.len();
    let mut world: Vec<Quat<S>> = Vec::with_capacity(n);
    let mut sum = S::zero();
    for (i, l) in model.links.iter().enumerate() {
        let own = state.joint_rot(i);
        let q = match l.parent {
            Some(p) if p < i => world[p] * own,
            _ => own,
        };
        let want = r.world.get(i).copied().unwrap_or(geom::IDENT);
        // the turn still between the two, as a rotation vector: its length is the angle
        sum += (q.conj() * Quat::cst(want)).log().len2();
        world.push(q);
    }
    sum / (n.max(1) as f64)
}

/// The four parts of the loss that one step adds, each times its weight: [track, root, effort, smooth].
/// `next` and `out` are what the step gave; `frame` is the reference when the step ends a frame
fn step_terms<S: Scalar>(
    model: &Model<S>,
    params: &Params<S>,
    next: &State<S>,
    out: &StepOut<S>,
    loss: &Loss,
    frame: Option<&RefFrame>,
) -> [S; 4] {
    let mut t = [S::zero(); 4];
    if let Some(r) = frame {
        if loss.w_track != 0.0 {
            t[0] = track_term(model, next, r) * loss.w_track;
        }
        if loss.w_root != 0.0 {
            t[1] = (next.root_pos - Vec3::cst(r.root)).len2() * loss.w_root;
        }
    }
    let h = params.h;
    if loss.w_effort != 0.0 {
        let n = model.links.len();
        let mut sum = S::zero();
        for i in 1..n {
            let (Some(torque), Some(strength)) = (out.torque.get(i), params.strength.get(i)) else { continue };
            let s = strength.val();
            if s > 0.0 && s.is_finite() {
                sum += torque.len2() / (*strength * *strength);
            }
        }
        t[2] = sum * (loss.w_effort * h / (n.saturating_sub(1).max(1) as f64));
    }
    if loss.w_smooth != 0.0 {
        let mut sum = S::zero();
        for a in out.acc.iter().skip(6) {
            sum += *a * *a;
        }
        t[3] = sum * (loss.w_smooth * h * SMOOTH_SCALE / (model.nv.saturating_sub(6).max(1) as f64));
    }
    t
}

fn total<S: Scalar>(p: [S; 4]) -> S {
    p[0] + p[1] + p[2] + p[3]
}

/// What a forward pass leaves behind
struct Ran<S> {
    parts: [S; 4],
    end: State<S>,
    contacts: Contacts<S>,
    cut_steps: usize,
    lifted_steps: usize,
}

/// The rollout, forward, in any number type. `each` is shown the step's number and the state and the
/// contacts every step starts from
#[allow(clippy::too_many_arguments)]
fn run<S: Scalar>(
    model: &Model<S>,
    params: &Params<S>,
    start: State<S>,
    contacts: Contacts<S>,
    controls: &[Control<S>],
    substeps: usize,
    refs: &[RefFrame],
    loss: &Loss,
    mut each: impl FnMut(usize, &State<S>, &Contacts<S>),
) -> Result<Ran<S>, String> {
    let mut state = start;
    let mut contacts = contacts;
    let mut parts = [S::zero(); 4];
    let (mut cut_steps, mut lifted_steps) = (0, 0);
    let mut k = 0;
    for (f, control) in controls.iter().enumerate() {
        for sub in 0..substeps {
            each(k, &state, &contacts);
            let (next, next_contacts, out) = step(model, params, &state, &contacts, control)
                .map_err(|e| format!("step {k} (frame {f}) of the rollout could not be worked out: {e}"))?;
            if !real(&next) {
                return Err(format!(
                    "step {k} (frame {f}) of the rollout gave numbers that are not real (the simulation has blown up): \
                     start from a good pose, or use a shorter step or softer muscles"
                ));
            }
            let frame = if sub + 1 == substeps { refs.get(f) } else { None };
            let t = step_terms(model, params, &next, &out, loss, frame);
            for j in 0..4 {
                parts[j] += t[j];
            }
            cut_steps += usize::from(out.cut > 0);
            lifted_steps += usize::from(out.lifted > 0);
            state = next;
            contacts = next_contacts;
            k += 1;
        }
    }
    Ok(Ran { parts, end: state, contacts, cut_steps, lifted_steps })
}

/// The rollout on plain numbers: its loss, the pose at the end of every frame and where it ends
pub fn forward(
    spec: &BodySpec,
    params: &Params<f64>,
    rollout: &Rollout,
    reference: &[Pose],
    loss: &Loss,
) -> Result<Forward, String> {
    let job = prepare(spec, params, rollout, reference, loss, None)?;
    let sub = rollout.substeps;
    let mut poses: Vec<Pose> = Vec::with_capacity(rollout.frames());
    let ran = run(
        &job.model,
        params,
        rollout.start.clone(),
        rollout.contacts.clone(),
        &rollout.controls,
        sub,
        &job.refs,
        loss,
        |k, s, _| {
            if k > 0 && k % sub == 0 {
                poses.push(s.to_pose());
            }
        },
    )?;
    poses.push(ran.end.to_pose());
    Ok(Forward {
        loss: total(ran.parts),
        parts: Parts::of(ran.parts),
        poses,
        end: ran.end,
        contacts: ran.contacts,
        cut_steps: ran.cut_steps,
        lifted_steps: ran.lifted_steps,
    })
}

/// The loss of a rollout and its exact slope toward every setting of `wrt`, by running the simulator
/// backward. `reference[f]` is the pose the body should be in at the end of frame f. See the top of this
/// file for the loss, the meaning of the slopes and how it is done
pub fn grad(
    spec: &BodySpec,
    params: &Params<f64>,
    rollout: &Rollout,
    reference: &[Pose],
    loss: &Loss,
    wrt: &Wrt,
) -> Result<GradOut, String> {
    let job = prepare(spec, params, rollout, reference, loss, Some(wrt))?;
    let model = &job.model;
    let steps = rollout.steps();
    let sub = rollout.substeps;

    // forward on plain numbers, keeping what every step started from
    let mut before: Vec<(State<f64>, Contacts<f64>)> = Vec::with_capacity(steps);
    let ran = run(
        model,
        params,
        rollout.start.clone(),
        rollout.contacts.clone(),
        &rollout.controls,
        sub,
        &job.refs,
        loss,
        |_, s, c| before.push((s.clone(), c.clone())),
    )?;

    let values = wrt.values(params);
    let mut slopes = vec![0.0; wrt.len()];
    let mut most = 0usize;
    if !wrt.is_empty() {
        // everything but the step's state, its anchors and the chosen settings is a constant on the tape
        let model_v = model.cast::<Var>();
        let mut params_v = params.cast::<Var>();
        let controls_v: Vec<Control<Var>> = rollout.controls.iter().map(|c| c.cast::<Var>()).collect();
        // the slope of everything after the step in hand toward the state and the anchors it hands on
        let mut to_state = vec![0.0; ran.end.numbers().len()];
        let mut to_anchors = vec![0.0; ran.contacts.numbers().len()];
        let mut seeds: Vec<(Var, f64)> = Vec::with_capacity(to_state.len() + to_anchors.len() + 4);
        let mut inputs: Vec<Var> = Vec::with_capacity(wrt.len());
        for k in (0..steps).rev() {
            let f = k / sub;
            let (s0, c0) = &before[k];
            let after = if k + 1 < steps { &before[k + 1].0 } else { &ran.end };
            tape::reset();
            let s_in = s0.map(Var::input);
            let c_in = c0.map(Var::input);
            inputs.clear();
            for (&(link, what), &x) in wrt.items.iter().zip(&values) {
                let v = Var::input(x);
                what.put(&mut params_v, link, v);
                inputs.push(v);
            }
            let (next, c_next, out) = step(&model_v, &params_v, &s_in, &c_in, &controls_v[f])
                .map_err(|e| format!("step {k} of the rollout could not be worked out again on the tape: {e}"))?;
            // the step on the tape must have gone the very way the forward pass went
            let got = next.numbers();
            let want = after.numbers();
            let same = got.len() == want.len()
                && got.iter().zip(&want).all(|(a, b)| (a.val() - b).abs() <= 1e-9 * (1.0 + b.abs()));
            if !same {
                tape::reset();
                return Err(format!(
                    "step {k} of the rollout came out differently on the tape than on plain numbers, so its slopes \
                     would be those of another road. This is a fault inside KATA (sim::step must give the same \
                     numbers in every number type): please report it"
                ));
            }
            let frame = if (k + 1) % sub == 0 { job.refs.get(f) } else { None };
            let terms = step_terms(&model_v, &params_v, &next, &out, loss, frame);
            seeds.clear();
            for (x, w) in got.iter().zip(&to_state) {
                if *w != 0.0 && !x.is_cst() {
                    seeds.push((*x, *w));
                }
            }
            for (x, w) in c_next.numbers().iter().zip(&to_anchors) {
                if *w != 0.0 && !x.is_cst() {
                    seeds.push((*x, *w));
                }
            }
            for t in terms {
                if !t.is_cst() {
                    seeds.push((t, 1.0));
                }
            }
            most = most.max(tape::len());
            let adj = tape::backward(&seeds);
            if tape::stale() != 0 {
                tape::reset();
                return Err("a number from an earlier step was used on the tape of a later one, so the slopes would \
                            miss a part. This is a fault inside KATA: please report it"
                    .into());
            }
            to_state = adj.of_all(&s_in.numbers());
            to_anchors = adj.of_all(&c_in.numbers());
            for (g, x) in slopes.iter_mut().zip(&inputs) {
                *g += adj.of(*x);
            }
        }
        tape::reset();
    }
    // kp, kd and strength: per unit of the natural logarithm, d/d ln(x) = x * d/dx
    for ((g, &(_, what)), x) in slopes.iter_mut().zip(&wrt.items).zip(&values) {
        if what.log() {
            *g *= x;
        }
    }
    Ok(GradOut {
        loss: total(ran.parts),
        parts: Parts::of(ran.parts),
        grad: slopes,
        names: wrt.names(spec),
        log: wrt.items.iter().map(|i| i.1.log()).collect(),
        steps,
        tape_nodes: most,
        cut_steps: ran.cut_steps,
        lifted_steps: ran.lifted_steps,
    })
}

/// The same loss and slopes as `grad`, by carrying the slopes forward through the whole rollout on
/// `Dual` numbers, `FORWARD_AT_ONCE` settings a pass. For checking `grad`: it needs a pass for every
/// eight settings, each several times the cost of a plain rollout
pub fn grad_forward(
    spec: &BodySpec,
    params: &Params<f64>,
    rollout: &Rollout,
    reference: &[Pose],
    loss: &Loss,
    wrt: &Wrt,
) -> Result<GradOut, String> {
    const N: usize = FORWARD_AT_ONCE;
    let job = prepare(spec, params, rollout, reference, loss, Some(wrt))?;
    let sub = rollout.substeps;
    let plain =
        run(&job.model, params, rollout.start.clone(), rollout.contacts.clone(), &rollout.controls, sub, &job.refs, loss, |_, _, _| {})?;
    let model_d = job.model.cast::<Dual<N>>();
    let controls_d: Vec<Control<Dual<N>>> = rollout.controls.iter().map(|c| c.cast::<Dual<N>>()).collect();
    let mut slopes = Vec::with_capacity(wrt.len());
    for chunk in wrt.items.chunks(N) {
        let mut p = params.cast::<Dual<N>>();
        for (j, &(link, what)) in chunk.iter().enumerate() {
            what.put(&mut p, link, Dual::<N>::input(what.get(params, link), j));
        }
        let ran = run(
            &model_d,
            &p,
            rollout.start.map(Dual::<N>::cst),
            rollout.contacts.cast::<Dual<N>>(),
            &controls_d,
            sub,
            &job.refs,
            loss,
            |_, _, _| {},
        )?;
        let all = total(ran.parts);
        for (j, &(link, what)) in chunk.iter().enumerate() {
            let scale = if what.log() { what.get(params, link) } else { 1.0 };
            slopes.push(all.d[j] * scale);
        }
    }
    Ok(GradOut {
        loss: total(plain.parts),
        parts: Parts::of(plain.parts),
        grad: slopes,
        names: wrt.names(spec),
        log: wrt.items.iter().map(|i| i.1.log()).collect(),
        steps: rollout.steps(),
        tape_nodes: 0,
        cut_steps: plain.cut_steps,
        lifted_steps: plain.lifted_steps,
    })
}

/// The same loss and slopes as `grad`, by central differences on plain numbers: every setting is moved
/// up and down by `eps` (kp, kd and strength by the factor exp(eps), range ends by `eps` radians) and
/// the rollout is run for each. For checking `grad`. Keep `eps` small (1e-6): the simulator has corners
/// (see the top of this file) and a difference taken across one is off
pub fn grad_diff(
    spec: &BodySpec,
    params: &Params<f64>,
    rollout: &Rollout,
    reference: &[Pose],
    loss: &Loss,
    wrt: &Wrt,
    eps: f64,
) -> Result<GradOut, String> {
    if !(eps > 0.0 && eps.is_finite()) {
        return Err(format!("the step of the differences is {eps}: it must be above zero (1e-6 is a good one)"));
    }
    let job = prepare(spec, params, rollout, reference, loss, Some(wrt))?;
    let sub = rollout.substeps;
    let go = |p: &Params<f64>| {
        run(&job.model, p, rollout.start.clone(), rollout.contacts.clone(), &rollout.controls, sub, &job.refs, loss, |_, _, _| {})
    };
    let plain = go(params)?;
    let mut slopes = Vec::with_capacity(wrt.len());
    for &(link, what) in &wrt.items {
        let x = what.get(params, link);
        let mut side = [0.0; 2];
        for (s, sign) in side.iter_mut().zip([1.0, -1.0]) {
            let mut p = params.clone();
            what.put(&mut p, link, if what.log() { x * (sign * eps).exp() } else { x + sign * eps });
            *s = total(go(&p)?.parts);
        }
        slopes.push((side[0] - side[1]) / (2.0 * eps));
    }
    Ok(GradOut {
        loss: total(plain.parts),
        parts: Parts::of(plain.parts),
        grad: slopes,
        names: wrt.names(spec),
        log: wrt.items.iter().map(|i| i.1.log()).collect(),
        steps: rollout.steps(),
        tape_nodes: 0,
        cut_steps: plain.cut_steps,
        lifted_steps: plain.lifted_steps,
    })
}
