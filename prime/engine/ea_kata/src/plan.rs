//! Target inpainting, the kinematic half: a few targets go in ("right hand there within 15 frames, the pelvis
//! leads"), a whole balanced body comes out every frame. No physics here: `track` makes the muscles follow.
//!
//! API CARD (links are named by index: `spec.find("hand.R")`; ONE CALL OF `step` IS ONE FRAME)
//! - `Target { id, link, pos, window, lead, hold, weight }`: put `link`'s point (`Link::point`: the palm, the
//!   middle of the sole, the joint for the rest) at world `pos` within `window` frames. `lead`: the link that
//!   starts first (None = all start together). `hold`: `Hold::Forever` (until `clear`), `Frames(n)` (n
//!   frames, then let go), `Touch` (let go at once). `weight` 0..1. `Target::new(id, link, pos, window)`
//!   gives lead pelvis, hold Forever, weight 1. A second target with the same id replaces the first.
//! - `Planner::new(&BodySpec)`; `set_floor(y)`.
//! - `set(Target, now: &Pose) -> TargetInfo { reach (metres from the point to the place now), needs_step,
//!   steps, eta_frames (when it will really be met), note (plain words) }`. `now` is the figure's pose now.
//! - `lock(link, now) -> TargetInfo`: hold the link where it is (id = the link's name, window 0, Forever).
//! - `clear(id)`, `clear_all()`: let go; the body blends back to `base` over 20 frames (and walks back if
//!   the planner stepped away from where `base` stands).
//! - `targets() -> Vec<TargetState { id, link, state, error (metres, live), note }>`; `State` is `Reaching`,
//!   `Held`, `Late` (past its window, or as near as it can get) or `Released` (blending back).
//! - `step(dt, base: &Pose, feedback: Option<&Feedback>) -> PlanOut { pose, feet_down, com_ref }`: `base` is
//!   what the figure would do with no targets. With nothing to do the pose given back is `base`, unchanged.
//!   `Feedback { com, com_vel, feet_down }` comes from the physics body: the support is then planned from
//!   the real centre of mass, and a foot is lifted only when the real weight is off it.
//! - `stats() -> PlanStats { goal_evals, clamped, margin, foot_miss, leg_over_deg, slowed, steps_left,
//!   stepping }`: what the last frame had to do (joints pulled back into range, how far inside the feet the
//!   centre of mass is, degrees a leg joint is still past its range: 0 unless no remedy worked...).
//! - `Hold`, `State`, `Feedback`, `PlanOut`, `TargetInfo`, `TargetState`, `PlanStats` are plain data.
//!
//! HOW IT WORKS
//! - Goal pose: a search (damped least squares with numeric slopes, at most 14 rounds) over twelve body
//!   numbers: pelvis shift x and z, drop, turn, forward and side lean; spine and chest bend, turn and lean.
//!   Legs go from the moved pelvis to the planted feet by `kin::limb_to`, the arm to the target by
//!   `kin::limb`. Cost rises in this order: arm (free), spine and chest turn, pelvis shift and turn, lean.
//!   The centre of mass is kept 3 cm inside the feet (1.5 cm is the hard floor), joints inside their ranges.
//! - Steps: when the goal still misses by more than 6 mm, feet are planned toward the place where the target
//!   is at 85 % of the arm's reach with the trunk upright: the foot on the target's side first, the weight
//!   moved over the other foot, a swing of at least 14 frames along an arc 4 cm high, heel first, then the
//!   next. A window too short for that is reported (`eta_frames`, `note`, state `Late`), never faked.
//! - Timing: every joint blends to the goal on an ease curve; each link from `lead` out to the target link
//!   starts 12 % of the window later than the one before. Planted feet and held hands are then solved again
//!   exactly, the centre of mass is checked, and no joint turns more than 12 degrees in a frame (the
//!   planner slows its own clock instead).
//! - Limits are read from `Link::limit` (the angles of `geom::split`). Arms, trunk and a foot in the air are
//!   pulled back into range. A planted leg is never pulled back (that would tilt the foot and slide it):
//!   when one of its joints would pass its range the PELVIS is moved instead, feet where they are. Three
//!   remedies, in this order, each only as far as the joint needs: the pelvis rises (a deep knee bend
//!   folds the ankle); it shifts over the floor the way that helps fastest; on the way to a goal it goes
//!   ahead toward where the goal has it (the last frames before a goal that stands on the edge of a range).
use crate::geom::*;
use crate::kin;
use crate::spec::{hinge_angle, BodySpec, Joint, Pose};
use std::f64::consts::{PI, TAU};

/// How many body numbers the goal search turns
const NV: usize = 12;
/// The centre of mass is never planned nearer than this to the edge of the feet, metres
const MARGIN: f64 = 0.015;
/// How far inside the search likes it to be
const MARGIN_WANT: f64 = 0.03;
/// How far inside the standing foot the weight is put before the other foot lifts
const STANCE_IN: f64 = 0.02;
/// A goal that misses by more than this asks for steps
const TOL_OK: f64 = 0.006;
/// The most a joint is planned to turn in one frame (the hard cap is `JUMP`)
const RATE: f64 = 10.5 * PI / 180.0;
const JUMP: f64 = 11.8 * PI / 180.0;
/// A planted leg's joint this far past its range (radians, 6 millionths of a degree) counts as inside
const OVER_OK: f64 = 1e-7;
const SHIFT_MIN: f64 = 8.0;
const SWING_MIN: f64 = 14.0;
/// Height of the swing foot's arc, metres
const CLEAR: f64 = 0.04;
/// Frames to blend back to `base`
const RELEASE: f64 = 20.0;
/// Longest step, as a share of the leg's length, and the most one foot turns against the other
const STEP_LEN: f64 = 0.30;
/// How far from its own hip a foot may land, as a share of the leg's length
const STEP_REACH: f64 = 0.22;
/// How far from the other hip the other foot may be left once the weight is on the foot that stepped
const STEP_AFTER: f64 = 0.28;
const TURN_MAX: f64 = 0.6;
const MAX_STEPS: usize = 16;
const W_REACH: f64 = 100.0;
const W_COMFY: f64 = 30.0;
const W_LIMIT: f64 = 30.0;
const W_BAL: f64 = 300.0;
const W_CENTRE: f64 = 1.5;
const W_LEG: f64 = 300.0;
/// Where the elbow may point, in the chest's frame for a LEFT arm (x is mirrored for the right)
const POLES: [V3; 4] = [[0.25, -0.6, -1.0], [0.9, -0.8, -0.2], [1.0, 0.1, -0.3], [0.2, -1.0, 0.4]];

/// How long a target is kept once it is met
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// This many frames, then the body blends back
    Frames(u32),
    /// Until `clear`
    Forever,
    /// Let go at once
    Touch,
}

/// One thing asked of the body: see the API card
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    pub link: usize,
    /// World place for the link's point, metres
    pub pos: V3,
    /// Frames until it is there
    pub window: u32,
    /// The link that starts first; the motion runs out from it to `link`
    pub lead: Option<usize>,
    pub hold: Hold,
    /// 0..1
    pub weight: f64,
}

impl Target {
    /// Lead pelvis (link 0), held until cleared, full weight
    pub fn new(id: &str, link: usize, pos: V3, window: u32) -> Target {
        Target { id: id.into(), link, pos, window, lead: Some(0), hold: Hold::Forever, weight: 1.0 }
    }
}

/// What `set` found out about a target
#[derive(Clone, Debug, PartialEq)]
pub struct TargetInfo {
    /// Metres from the link's point to the place, now
    pub reach: f64,
    pub needs_step: bool,
    pub steps: usize,
    /// Frames until it is really met (more than the window when the window is too short)
    pub eta_frames: u32,
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Reaching,
    Held,
    /// Past its window and not there yet, or as near as the body can get
    Late,
    /// Let go; the body is blending back
    Released,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetState {
    pub id: String,
    pub link: usize,
    pub state: State,
    /// Metres from the link's point to the place, in the last frame given out
    pub error: f64,
    pub note: String,
}

/// What the physics body reports
#[derive(Clone, Debug, PartialEq)]
pub struct Feedback {
    pub com: V3,
    pub com_vel: V3,
    /// Left, right: does the foot press on the floor
    pub feet_down: [bool; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlanOut {
    pub pose: Pose,
    /// Left, right: is the foot meant to carry weight in this frame
    pub feet_down: [bool; 2],
    /// Where the centre of mass is in `pose`
    pub com_ref: V3,
}

/// What the last frame had to do
#[derive(Clone, Debug, PartialEq)]
pub struct PlanStats {
    /// Poses tried by the last goal search
    pub goal_evals: usize,
    /// Joints pulled back into their range in the last frame
    pub clamped: usize,
    /// Metres the centre of mass is inside the feet (INFINITY when no foot is down)
    pub margin: f64,
    /// Metres a leg fell short of its planted foot (0 unless the pose is impossible)
    pub foot_miss: f64,
    /// Degrees a leg joint is past its range (legs are never pulled back: that would slide the foot)
    pub leg_over_deg: f64,
    /// True when the planner slowed its clock so that no joint jumps
    pub slowed: bool,
    pub steps_left: usize,
    pub stepping: bool,
}

fn clampf(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

fn ease(u: f64) -> f64 {
    let u = clampf(u, 0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn wrap(a: f64) -> f64 {
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    }
    if a < -PI {
        a += TAU;
    }
    a
}

/// The way a turn faces, as an angle about +Y (0 = +Z, positive = toward +X, the left)
fn yaw_of(q: Q4) -> f64 {
    let f = qrot(q, Z);
    f[0].atan2(f[2])
}

fn mix2(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn only(k: usize) -> [bool; 2] {
    [k == 0, k == 1]
}

fn turn2(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[1] - a[1]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[1] - a[1])
}

/// Convex hull of [x, z] points, counter-clockwise seen from above (the order `kin::margin` reads)
fn hull2(mut pts: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    pts.retain(|p| p[0].is_finite() && p[1].is_finite());
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12);
    if pts.len() < 3 {
        return pts;
    }
    let mut out: Vec<[f64; 2]> = Vec::new();
    for pass in 0..2 {
        let mut half: Vec<[f64; 2]> = Vec::new();
        let n = pts.len();
        for i in 0..n {
            let p = if pass == 0 { pts[i] } else { pts[n - 1 - i] };
            while half.len() >= 2 && turn2(half[half.len() - 2], half[half.len() - 1], p) <= 1e-15 {
                half.pop();
            }
            half.push(p);
        }
        half.pop();
        out.extend(half);
    }
    out
}

/// `p` if it is at least `m` inside the hull, else the nearest point on the way to the hull's middle that is
fn inset(hull: &[[f64; 2]], p: [f64; 2], m: f64) -> [f64; 2] {
    if hull.is_empty() || kin::margin(hull, p) >= m {
        return p;
    }
    let n = hull.len() as f64;
    let c = [hull.iter().map(|v| v[0]).sum::<f64>() / n, hull.iter().map(|v| v[1]).sum::<f64>() / n];
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..30 {
        let t = 0.5 * (lo + hi);
        if kin::margin(hull, mix2(p, c, t)) >= m { hi = t } else { lo = t }
    }
    mix2(p, c, hi)
}

/// The point at least `m` inside the hull that is nearest to `p` (`p` itself when it is that far inside)
fn nearest_in(hull: &[[f64; 2]], p: [f64; 2], m: f64) -> [f64; 2] {
    let mut best = inset(hull, p, m);
    if hull.len() < 3 || kin::margin(hull, p) >= m {
        return best;
    }
    let d2 = |a: [f64; 2]| (a[0] - p[0]).powi(2) + (a[1] - p[1]).powi(2);
    let n = hull.len();
    for i in 0..n {
        let (a, b) = (hull[i], hull[(i + 1) % n]);
        let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
        let l = (ex * ex + ez * ez).sqrt();
        if l < 1e-9 {
            continue;
        }
        // the foot of `p` on this edge, moved `m` to the inside (the inside is to the left of each edge)
        let t = clampf(((p[0] - a[0]) * ex + (p[1] - a[1]) * ez) / (l * l), 0.0, 1.0);
        let q = [a[0] + t * ex + (m + 1e-6) * ez / l, a[1] + t * ez - (m + 1e-6) * ex / l];
        let q = inset(hull, q, m);
        if d2(q) < d2(best) {
            best = q;
        }
    }
    best
}

/// Solves a x = b (a is NV by NV); a row with nothing in it gives 0
fn gauss(mut a: [[f64; NV]; NV], mut b: [f64; NV]) -> [f64; NV] {
    for c in 0..NV {
        let mut p = c;
        for r in c + 1..NV {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        if a[p][c].abs() < 1e-300 {
            continue;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..NV {
            let f = a[r][c] / a[c][c];
            if f != 0.0 {
                for k in c..NV {
                    let v = a[c][k];
                    a[r][k] -= f * v;
                }
                b[r] -= f * b[c];
            }
        }
    }
    let mut x = [0.0; NV];
    for c in (0..NV).rev() {
        let mut s = b[c];
        for k in c + 1..NV {
            s -= a[c][k] * x[k];
        }
        x[c] = if a[c][c].abs() < 1e-300 { 0.0 } else { s / a[c][c] };
    }
    x
}

/// One joint's range, in the angles of `geom::split`
#[derive(Clone, Debug)]
struct Lim {
    /// 0 free, 1 ball, 2 hinge
    kind: u8,
    axis: V3,
    twist: usize,
    range: [[f64; 2]; 3],
}

impl Lim {
    fn angles(&self, q: Q4) -> [f64; 3] {
        split(self.twist, q)
    }

    /// The turn with these angles, each held inside its range
    fn put(&self, v: [f64; 3]) -> Q4 {
        let mut c = v;
        for r in 0..3 {
            c[r] = clampf(c[r], self.range[r][0], self.range[r][1]);
        }
        qnorm(join(self.twist, c))
    }

    /// How far past its range each angle is (0 inside), with the range made `pad` smaller at both ends
    fn over(&self, q: Q4, pad: f64) -> [f64; 3] {
        let out = |v: f64, r: [f64; 2]| {
            let (lo, hi) = (r[0] + pad, r[1] - pad);
            if lo > hi { 0.0 } else { v - clampf(v, lo, hi) }
        };
        match self.kind {
            0 => [0.0; 3],
            2 => [out(hinge_angle(self.axis, q), self.range[0]), 0.0, 0.0],
            _ => {
                let v = self.angles(q);
                [out(v[0], self.range[0]), out(v[1], self.range[1]), out(v[2], self.range[2])]
            }
        }
    }

    fn worst(&self, q: Q4, pad: f64) -> f64 {
        self.over(q, pad).iter().fold(0.0f64, |a, b| a.max(b.abs()))
    }

    /// The nearest turn inside the range
    fn hold(&self, q: Q4) -> Q4 {
        match self.kind {
            0 => q,
            2 => qaxis(self.axis, clampf(hinge_angle(self.axis, q), self.range[0][0], self.range[0][1])),
            _ => self.put(self.angles(q)),
        }
    }
}

/// Where a foot is: its ankle joint and the foot's world orientation
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    ankle: V3,
    rot: Q4,
}

const NOWHERE: Place = Place { ankle: ZERO, rot: IDENT };

/// What the planner adds to `base`: a root offset (in the stance's own heading) and one turn per link
#[derive(Clone, Debug)]
struct Layer {
    root: V3,
    rot: Vec<Q4>,
}

impl Layer {
    fn ident(n: usize) -> Layer {
        Layer { root: ZERO, rot: vec![IDENT; n] }
    }
}

fn capture(pose: &Pose, home: &Pose, yaw: f64) -> Layer {
    Layer {
        root: qrot(qaxis(Y, -yaw), sub(pose.root, home.root)),
        rot: (0..home.rot.len()).map(|i| qnorm(qmul(qconj(home.rot[i]), pose.rot.get(i).copied().unwrap_or(IDENT)))).collect(),
    }
}

fn compose(home: &Pose, lay: &Layer, yaw: f64) -> Pose {
    Pose {
        root: add(home.root, qrot(qaxis(Y, yaw), lay.root)),
        rot: (0..home.rot.len()).map(|i| qnorm(qmul(home.rot[i], lay.rot.get(i).copied().unwrap_or(IDENT)))).collect(),
    }
}

/// Starts each link no later than leaves it the frames it needs (`frac` and the result: shares of `len`)
fn squeeze(frac: &mut [f64], need: &[f64], len: f64) {
    for i in 0..frac.len().min(need.len()) {
        frac[i] = if len > 0.0 { clampf(frac[i].min(1.0 - need[i] / len), 0.0, 0.9) } else { 0.0 };
    }
}

/// A blend of the layer from where it was to the goal, each link with its own start
#[derive(Clone, Debug)]
struct Move {
    from: Layer,
    to: Layer,
    /// When each link starts, as a share of `len`
    start: Vec<f64>,
    len: f64,
    t: f64,
}

impl Move {
    fn at(&self, t: f64) -> Layer {
        if self.len <= 0.0 || t >= self.len {
            return self.to.clone();
        }
        let s = |i: usize| {
            let s0 = self.start.get(i).copied().unwrap_or(0.0).min(0.9) * self.len;
            ease((t - s0) / (self.len - s0).max(1e-9))
        };
        Layer {
            root: lerp(self.from.root, self.to.root, s(0)),
            rot: (0..self.to.rot.len()).map(|i| qslerp(self.from.rot[i], self.to.rot[i], s(i))).collect(),
        }
    }

    fn done(&self) -> bool {
        self.t >= self.len
    }
}

#[derive(Clone, Debug)]
struct Step {
    foot: usize,
    to: Place,
    /// False for a foot that is to stay in the air
    land: bool,
}

/// Steps under way: 1 = the weight moves onto the other foot, 2 = the foot swings
#[derive(Clone, Debug)]
struct Walk {
    steps: Vec<Step>,
    i: usize,
    phase: u8,
    t: f64,
    shift: f64,
    swing: f64,
    from: Place,
    /// The centre of mass at the start of the shift, at lift-off and at landing ([x, z])
    c0: [f64; 2],
    c1: [f64; 2],
    c2: [f64; 2],
    wait: f64,
}

#[derive(Clone, Debug)]
struct Tg {
    t: Target,
    state: State,
    age: f64,
    held: f64,
    err: f64,
    /// For a hand: (side, which elbow pole)
    arm: Option<(usize, usize)>,
    /// For a foot or toe: which leg
    foot: Option<usize>,
    note: String,
    left: f64,
}

/// One point target as the search sees it
#[derive(Clone, Debug)]
struct PT {
    link: usize,
    pos: V3,
    w: f64,
    arm: Option<(usize, usize)>,
}

/// One goal search: the pose it starts from, where the feet are, what is asked
struct Prob {
    home: Pose,
    places: [Place; 2],
    hull: Vec<[f64; 2]>,
    cref: [f64; 2],
    tg: Vec<PT>,
    lo: [f64; NV],
    hi: [f64; NV],
    sp0: [f64; 3],
    ch0: [f64; 3],
    m_hard: f64,
}

struct Eval {
    pose: Pose,
    rows: Vec<f64>,
    miss: Vec<f64>,
    margin: f64,
    leg_miss: f64,
    leg_over: f64,
    arm_over: f64,
    com: V3,
}

struct Goal {
    pose: Pose,
    x: [f64; NV],
    miss: Vec<f64>,
    ok: bool,
}

struct Trial {
    pose: Pose,
    down: [bool; 2],
    com: V3,
    places: [Place; 2],
    home: Pose,
    margin: f64,
    clamped: usize,
    foot_miss: f64,
    leg_over: f64,
}

/// A counter that can be bumped through a shared reference and still be shared between threads (a planner
/// lives in a component of the engine, and those must be shareable)
#[derive(Debug, Default)]
struct Count(std::sync::atomic::AtomicUsize);

impl Clone for Count {
    fn clone(&self) -> Count {
        Count(std::sync::atomic::AtomicUsize::new(self.get()))
    }
}

impl Count {
    fn get(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
    fn set(&self, v: usize) {
        self.0.store(v, std::sync::atomic::Ordering::Relaxed)
    }
}

/// The planner: see the API card at the top of this file
#[derive(Clone, Debug)]
pub struct Planner {
    spec: BodySpec,
    /// The body with each hand's joint moved to its palm, so `kin::limb` puts the PALM on a target
    arm_spec: [BodySpec; 2],
    lim: Vec<Lim>,
    is_leg: Vec<bool>,
    spine: Option<usize>,
    chest: Option<usize>,
    /// Left, right: upper arm, forearm, hand
    arm: [Option<[usize; 3]>; 2],
    /// Left, right: thigh, shin, foot
    leg: [Option<[usize; 3]>; 2],
    toe: [Option<usize>; 2],
    arm_len: [f64; 2],
    leg_len: [f64; 2],
    reg: [f64; NV],
    floor: f64,
    tgs: Vec<Tg>,
    /// The last `base` seen and the last pose given out
    base: Option<Pose>,
    out: Option<Pose>,
    last_com: V3,
    /// True while the planner stands on feet of its own (it has stepped away from where `base` stands)
    own: bool,
    /// How far to the side of the planner's rule each knee of `base` points, radians (`knee_of`)
    knee: [f64; 2],
    plants: [Place; 2],
    air: [bool; 2],
    mv: Option<Move>,
    walk: Option<Walk>,
    goal_x: [f64; NV],
    bias: [f64; 2],
    cool: f64,
    /// Frames lost to slowing down, still to be made up
    debt: f64,
    /// Frames until the plan made last is to be complete
    due: f64,
    /// a counter only (how many goal poses the last frame tried); atomic so a planner can live in a
    /// component of the engine, which must be shareable between threads
    evals: Count,
    stats: PlanStats,
}

impl Planner {
    pub fn new(spec: &BodySpec) -> Planner {
        let n = spec.links.len();
        let lim: Vec<Lim> = spec
            .links
            .iter()
            .map(|l| {
                let (kind, axis) = match &l.joint {
                    Joint::Free => (0, X),
                    Joint::Ball => (1, X),
                    Joint::Hinge { axis } => (2, unit(*axis)),
                };
                Lim { kind, axis, twist: l.twist.min(2), range: l.limit }
            })
            .collect();
        let par = |i: usize| spec.links.get(i).and_then(|l| l.parent).filter(|p| *p < n);
        let hinge = |i: usize| matches!(spec.links[i].joint, Joint::Hinge { .. });
        let mut arm = [None; 2];
        let mut leg = [None; 2];
        let mut toe = [None; 2];
        let mut arm_spec = [spec.clone(), spec.clone()];
        let (mut arm_len, mut leg_len) = ([0.0; 2], [0.0; 2]);
        let mut is_leg = vec![false; n];
        for (k, tag) in [".L", ".R"].iter().enumerate() {
            if let Some(h) = spec.find(&format!("hand{tag}")) {
                if let Some(f) = par(h) {
                    if let (Some(u), true) = (par(f), hinge(f)) {
                        arm[k] = Some([u, f, h]);
                        arm_len[k] = dist(spec.links[u].anchor, spec.links[h].point);
                        arm_spec[k].links[h].anchor = spec.links[h].point;
                    }
                }
            }
            if let Some(ft) = spec.find(&format!("foot{tag}")) {
                if let Some(sh) = par(ft) {
                    if let (Some(th), true) = (par(sh), hinge(sh)) {
                        leg[k] = Some([th, sh, ft]);
                        let l = &spec.links;
                        leg_len[k] = 0.9999 * (dist(l[th].anchor, l[sh].anchor) + dist(l[sh].anchor, l[ft].anchor));
                        toe[k] = spec.find(&format!("toe{tag}")).filter(|t| par(*t) == Some(ft));
                        for i in [th, sh, ft] {
                            is_leg[i] = true;
                        }
                        if let Some(t) = toe[k] {
                            is_leg[t] = true;
                        }
                    }
                }
            }
        }
        Planner {
            spec: spec.clone(),
            arm_spec,
            lim,
            is_leg,
            spine: spec.find("spine"),
            chest: spec.find("chest"),
            arm,
            leg,
            toe,
            arm_len,
            leg_len,
            // what a unit of each body number costs: turns cheap, pelvis shift and turn dearer, leans dearest
            reg: [2.0, 2.0, 3.0, 1.0, 1.8, 1.8, 1.35, 0.5, 1.35, 0.9, 0.5, 0.9],
            floor: 0.0,
            tgs: Vec::new(),
            base: None,
            out: None,
            last_com: ZERO,
            own: false,
            knee: [0.0; 2],
            plants: [NOWHERE; 2],
            air: [false; 2],
            mv: None,
            walk: None,
            goal_x: [0.0; NV],
            bias: [0.0; 2],
            cool: 0.0,
            debt: 0.0,
            due: 0.0,
            evals: Count::default(),
            stats: PlanStats {
                goal_evals: 0,
                clamped: 0,
                margin: f64::INFINITY,
                foot_miss: 0.0,
                leg_over_deg: 0.0,
                slowed: false,
                steps_left: 0,
                stepping: false,
            },
        }
    }

    /// The height of the floor (0 unless told)
    pub fn set_floor(&mut self, y: f64) {
        if y.is_finite() {
            self.floor = y;
        }
    }

    /// What the last frame had to do
    pub fn stats(&self) -> PlanStats {
        self.stats.clone()
    }

    /// The lowest points of foot `k` standing at `pl` (sole corners and toe tips), world
    fn sole(&self, k: usize, pl: &Place, toes: &Pose) -> Vec<V3> {
        let mut out = Vec::new();
        let Some([_, _, ft]) = self.leg[k] else { return out };
        let l = &self.spec.links[ft];
        for c in &l.contacts {
            let p = add(pl.ankle, qrot(pl.rot, sub(c.at, l.anchor)));
            out.push([p[0], p[1] - c.r, p[2]]);
        }
        if let Some(t) = self.toe[k] {
            let tl = &self.spec.links[t];
            let tr = qmul(pl.rot, toes.rot.get(t).copied().unwrap_or(IDENT));
            let tp = add(pl.ankle, qrot(pl.rot, sub(tl.anchor, l.anchor)));
            for c in &tl.contacts {
                let p = add(tp, qrot(tr, sub(c.at, tl.anchor)));
                out.push([p[0], p[1] - c.r, p[2]]);
            }
        }
        out
    }

    /// The support: the hull of the soles of the feet that are down
    fn hull_of(&self, places: &[Place; 2], down: &[bool; 2], toes: &Pose) -> Vec<[f64; 2]> {
        let mut pts = Vec::new();
        for k in 0..2 {
            if down[k] {
                for p in self.sole(k, &places[k], toes) {
                    if p[1] - self.floor <= 0.012 {
                        pts.push([p[0], p[2]]);
                    }
                }
            }
        }
        hull2(pts)
    }

    /// Where a pose has its feet, and whether each is on the floor
    fn feet_of(&self, pose: &Pose) -> ([Place; 2], [bool; 2]) {
        let f = kin::fk(&self.spec, pose);
        let (mut pl, mut down) = ([NOWHERE; 2], [false; 2]);
        for k in 0..2 {
            if let Some([_, _, ft]) = self.leg[k] {
                pl[k] = Place { ankle: f.pos[ft], rot: f.rot[ft] };
                let low = self.sole(k, &pl[k], pose).iter().fold(f64::INFINITY, |a, p| a.min(p[1]));
                down[k] = low - self.floor <= 0.015;
            }
        }
        (pl, down)
    }

    /// `base` carried rigidly to where the feet stand now (and how far it was turned about +Y). With the
    /// feet where `base` has them this is `base` itself.
    fn home_for(&self, base: &Pose, bf: &[Place; 2], pl: &[Place; 2]) -> (Pose, f64) {
        if pl == bf {
            return (base.clone(), 0.0);
        }
        let dy = 0.5 * (wrap(yaw_of(pl[0].rot) - yaw_of(bf[0].rot)) + wrap(yaw_of(pl[1].rot) - yaw_of(bf[1].rot)));
        let r = qaxis(Y, dy);
        let (mb, mp) = (lerp(bf[0].ankle, bf[1].ankle, 0.5), lerp(pl[0].ankle, pl[1].ankle, 0.5));
        let d = qrot(r, sub(base.root, mb));
        let mut h = base.clone();
        h.root = [mp[0] + d[0], base.root[1], mp[2] + d[2]];
        h.rot[0] = qnorm(qmul(r, base.rot[0]));
        (h, dy)
    }

    /// Each hand's palm, as the arm solver needs it, for the wrist turn `base` has
    fn sync_hands(&mut self, base: &Pose) {
        for k in 0..2 {
            if let Some([_, _, h]) = self.arm[k] {
                let l = &self.spec.links[h];
                self.arm_spec[k].links[h].anchor = add(l.anchor, qrot(base.rot[h], sub(l.point, l.anchor)));
            }
        }
    }

    /// Puts both feet at `places`: the pelvis is lowered as far as the legs need, then each leg is solved.
    /// Returns how far each leg fell short, metres. A foot that is not `firm` (one in the air) does not pull
    /// the pelvis down: its leg reaches as far as it can.
    /// The way a knee points by the planner's own rule: as the foot does, a little as the pelvis does (level)
    fn knee_way(&self, foot: Q4, pelvis: Q4) -> V3 {
        let (ff, pf) = (qrot(foot, Z), qrot(pelvis, Z));
        unit([0.7 * ff[0] + 0.3 * pf[0], 0.0, 0.7 * ff[2] + 0.3 * pf[2]])
    }

    /// How far to the side of that rule each knee of `base` points: the angle about the line from hip to
    /// ankle. The leg solver adds it, so a figure whose knees point a little out or in keeps them so, and
    /// its legs do not twitch when the planner starts or stops. Never more than 40 degrees.
    fn knee_of(&self, base: &Pose) -> [f64; 2] {
        let f = kin::fk(&self.spec, base);
        let mut out = [0.0; 2];
        for k in 0..2 {
            let Some([th, _, ft]) = self.leg[k] else { continue };
            let Some(side) = kin::bend_side(&self.spec, base, ft) else { continue };
            let along = sub(f.pos[ft], f.pos[th]);
            if len(along) < 1e-6 {
                continue;
            }
            let along = unit(along);
            let d = self.knee_way(f.rot[ft], base.rot[0]);
            let (rule, real) = (sub(d, scale(along, dot(d, along))), sub(side, scale(along, dot(side, along))));
            if len(rule) < 1e-6 || len(real) < 1e-6 {
                continue;
            }
            let (rule, real) = (unit(rule), unit(real));
            let angle = dot(cross(rule, real), along).atan2(dot(rule, real));
            if angle.is_finite() {
                out[k] = clampf(angle, -0.7, 0.7);
            }
        }
        out
    }

    fn legs(&self, q: &mut Pose, places: &[Place; 2], want_y: f64, firm: &[bool; 2]) -> [f64; 2] {
        let sp = &self.spec;
        let mut y = want_y;
        let mut hips = [ZERO; 2];
        for k in 0..2 {
            let Some([th, _, _]) = self.leg[k] else { continue };
            let o = qrot(q.rot[0], sub(sp.links[th].anchor, sp.links[0].anchor));
            hips[k] = o;
            if !firm[k] {
                continue;
            }
            let a = places[k].ankle;
            let (dx, dz) = (q.root[0] + o[0] - a[0], q.root[2] + o[2] - a[2]);
            let h = (dx * dx + dz * dz).sqrt().min(0.9 * self.leg_len[k]);
            y = y.min(a[1] - o[1] + (self.leg_len[k] * self.leg_len[k] - h * h).sqrt());
        }
        q.root[1] = y;
        let mut miss = [0.0; 2];
        for k in 0..2 {
            let Some([_, _, ft]) = self.leg[k] else { continue };
            let hip = add(q.root, hips[k]);
            let a = places[k].ankle;
            // the knee points the way the foot does, a little the way the pelvis does, and as far to the side
            // of that as `base` has it (`knee`): with nothing to do the legs come out as `base` has them
            let d = self.knee_way(places[k].rot, q.rot[0]);
            let along = unit(sub(a, hip));
            let flat = sub(d, scale(along, dot(d, along)));
            let d = if self.knee[k] != 0.0 && len(flat) > 1e-6 { qrot(qaxis(along, self.knee[k]), unit(flat)) } else { d };
            let pole = [0.5 * (hip[0] + a[0]) + d[0], 0.5 * (hip[1] + a[1]) + d[1], 0.5 * (hip[2] + a[2]) + d[2]];
            miss[k] = kin::limb_to(sp, q, ft, a, pole, Some(places[k].rot));
        }
        miss
    }

    /// Puts the palm of a hand on `at` (upper arm and forearm only). Returns the miss, metres.
    fn reach(&self, q: &mut Pose, side: usize, at: V3, pole: usize) -> f64 {
        let Some([u, _, h]) = self.arm[side] else { return f64::INFINITY };
        let sp = &self.arm_spec[side];
        let f = kin::fk(sp, q);
        let par = sp.links[u].parent.unwrap_or(0);
        // pole 0: the elbow stays on the side it is on now; 1..: a fixed side in the chest's frame
        let p = if pole == 0 {
            f.pos[sp.links[h].parent.unwrap_or(u)]
        } else {
            let c = POLES[(pole - 1).min(POLES.len() - 1)];
            let s = if side == 0 { 1.0 } else { -1.0 };
            add(f.pos[u], qrot(f.rot[par], [c[0] * s, c[1], c[2]]))
        };
        kin::limb(sp, q, h, at, p)
    }

    /// Moves the pelvis sideways (legs solved again each time) until the centre of mass is over `to` ([x, z])
    fn servo(&self, q: &mut Pose, places: &[Place; 2], want_y: f64, to: [f64; 2]) {
        for _ in 0..5 {
            let c = kin::com(&self.spec, &kin::fk(&self.spec, q));
            let (ex, ez) = (to[0] - c[0], to[1] - c[2]);
            if !(ex * ex + ez * ez > 4e-8) {
                break;
            }
            q.root[0] += 1.15 * ex;
            q.root[2] += 1.15 * ez;
            self.legs(q, places, want_y, &[true; 2]);
        }
    }

    /// Solves the arm of every hand target: held ones fully, ones on their way by `w` (0..1)
    fn hands(&self, q: &mut Pose, w: f64) {
        for t in &self.tgs {
            let (Some((side, pole)), true) = (t.arm, t.state != State::Released) else { continue };
            let Some([u, f, _]) = self.arm[side] else { continue };
            let wt = t.t.weight * if t.state == State::Held { 1.0 } else { w };
            if !(wt > 0.0) {
                continue;
            }
            let mut k = q.clone();
            self.reach(&mut k, side, t.t.pos, pole);
            q.rot[u] = qslerp(q.rot[u], k.rot[u], wt.min(1.0));
            q.rot[f] = qslerp(q.rot[f], k.rot[f], wt.min(1.0));
        }
    }

    /// Pulls every joint but the legs' back into its range, or, where `home` itself is outside its range
    /// (a clip may be, by a degree or two), back to as far out as `home` is: never further out than `home`,
    /// and with no jump when what the planner adds to such a joint comes and goes. Returns how many were
    /// pulled back.
    fn hold_free(&self, q: &mut Pose, home: &Pose) -> usize {
        let mut k = 0;
        for i in 1..self.spec.links.len() {
            if self.is_leg[i] {
                continue;
            }
            let o = self.lim[i].worst(q.rot[i], 0.0);
            let allowed = self.lim[i].worst(home.rot[i], 0.0);
            if o > 1e-9 && o > allowed + 1e-9 {
                let inside = self.lim[i].hold(q.rot[i]);
                q.rot[i] = if allowed > 1e-9 { qslerp(inside, q.rot[i], clampf(allowed / o, 0.0, 1.0)) } else { inside };
                k += 1;
            }
        }
        k
    }

    /// Sets up a goal search for a stance
    fn problem(&self, home: &Pose, places: [Place; 2], down: [bool; 2], tg: Vec<PT>) -> Prob {
        let (mut lo, mut hi) = ([0.0; NV], [0.0; NV]);
        if self.leg[0].is_some() && self.leg[1].is_some() {
            (lo[0], hi[0], lo[1], hi[1], hi[2]) = (-0.45, 0.45, -0.45, 0.45, 0.55 * self.leg_len[0]);
        }
        (lo[3], hi[3], lo[4], hi[4], lo[5], hi[5]) = (-1.0, 1.0, -0.25, 1.5, -0.45, 0.45);
        let (mut sp0, mut ch0) = ([0.0; 3], [0.0; 3]);
        for (slot, link, a0) in [(6, self.spine, &mut sp0), (9, self.chest, &mut ch0)] {
            if let Some(i) = link {
                let l = &self.lim[i];
                *a0 = l.angles(home.rot[i]);
                for r in 0..3 {
                    lo[slot + r] = (l.range[r][0] - a0[r]).min(0.0);
                    hi[slot + r] = (l.range[r][1] - a0[r]).max(0.0);
                }
            }
        }
        let hull = self.hull_of(&places, &down, home);
        let mut p = Prob { home: home.clone(), places, hull, cref: [0.0; 2], tg, lo, hi, sp0, ch0, m_hard: MARGIN };
        let e = self.eval(&p, &[0.0; NV]);
        p.cref = inset(&p.hull, [e.com[0], e.com[2]], MARGIN_WANT);
        p.m_hard = MARGIN.min(e.margin);
        p
    }

    /// The pose for one set of body numbers, and how good it is (one row per thing that should be zero)
    fn eval(&self, p: &Prob, x: &[f64; NV]) -> Eval {
        self.evals.set(self.evals.get() + 1);
        let sp = &self.spec;
        let mut q = p.home.clone();
        q.root = [p.home.root[0] + x[0], p.home.root[1] - x[2], p.home.root[2] + x[1]];
        q.rot[0] = qnorm(qmul(qaxis(Y, x[3]), qmul(p.home.rot[0], qexp([x[4], 0.0, x[5]]))));
        if let Some(s) = self.spine {
            q.rot[s] = self.lim[s].put([p.sp0[0] + x[6], p.sp0[1] + x[7], p.sp0[2] + x[8]]);
        }
        if let Some(c) = self.chest {
            q.rot[c] = self.lim[c].put([p.ch0[0] + x[9], p.ch0[1] + x[10], p.ch0[2] + x[11]]);
        }
        let want_y = q.root[1];
        let lm = self.legs(&mut q, &p.places, want_y, &[true; 2]);
        // An arm with nothing to do hangs. It keeps the way it hung in `home`, turned with the body when the
        // body turns, and does not tip over with the trunk (a body that leaned 40 degrees to reach with one
        // hand held the other arm out behind it like a wing)
        let free: Vec<usize> = (0..2).filter(|side| !p.tg.iter().any(|t| t.arm.map(|a| a.0) == Some(*side))).filter_map(|side| self.arm[side].map(|a| a[0])).collect();
        if !free.is_empty() {
            let (fh, fq) = (kin::fk(sp, &p.home), kin::fk(sp, &q));
            for u in free {
                kin::set_world(sp, &mut q, &fq, u, qmul(qaxis(Y, x[3]), fh.rot[u]));
            }
        }
        for t in &p.tg {
            if let Some((side, pole)) = t.arm {
                self.reach(&mut q, side, t.pos, pole);
            }
        }
        let f = kin::fk(sp, &q);
        let c = kin::com(sp, &f);
        let mut rows = Vec::with_capacity(64);
        let mut miss = Vec::with_capacity(p.tg.len());
        let mut arm_over = 0.0f64;
        for t in &p.tg {
            let e = sub(f.point(sp, t.link, sp.links[t.link].point), t.pos);
            miss.push(len(e));
            for k in 0..3 {
                rows.push(W_REACH * t.w * e[k]);
            }
            let Some((side, _)) = t.arm else { continue };
            let Some([u, _, _]) = self.arm[side] else { continue };
            // an arm likes to stay a little bent, and its shoulder inside its range
            rows.push(W_COMFY * t.w * (dist(f.pos[u], t.pos) - 0.95 * self.arm_len[side]).max(0.0));
            let o = self.lim[u].over(q.rot[u], 0.03);
            for k in 0..3 {
                rows.push(W_LIMIT * o[k]);
            }
            arm_over = arm_over.max(self.lim[u].worst(q.rot[u], 0.0));
        }
        let margin = if p.hull.len() >= 3 { kin::margin(&p.hull, [c[0], c[2]]) } else { f64::INFINITY };
        rows.push(if margin.is_finite() { W_BAL * (MARGIN_WANT - margin).max(0.0) } else { 0.0 });
        rows.push(W_CENTRE * (c[0] - p.cref[0]));
        rows.push(W_CENTRE * (c[2] - p.cref[1]));
        let mut leg_over = 0.0f64;
        for k in 0..2 {
            rows.push(W_LEG * lm[k]);
            for j in 0..2 {
                let o = match self.leg[k] {
                    Some(l) => {
                        let i = l[2 * j];
                        leg_over = leg_over.max(self.lim[i].worst(q.rot[i], 0.0));
                        // well inside: on the way to a goal a planted ankle folds a little further than at it
                        self.lim[i].over(q.rot[i], 0.08)
                    }
                    None => [0.0; 3],
                };
                for a in 0..3 {
                    rows.push(W_LIMIT * o[a]);
                }
            }
        }
        for i in 0..NV {
            rows.push(self.reg[i] * x[i]);
        }
        Eval { pose: q, rows, miss, margin, leg_miss: lm[0].max(lm[1]), leg_over, arm_over, com: c }
    }

    /// Damped least squares with numeric slopes: at most 14 rounds, so at most about 260 poses tried
    fn solve(&self, p: &Prob, x0: [f64; NV]) -> ([f64; NV], Eval) {
        let fix = |x: &mut [f64; NV]| {
            for j in 0..NV {
                x[j] = clampf(x[j], p.lo[j], p.hi[j]);
            }
        };
        let cost = |e: &Eval| e.rows.iter().map(|r| r * r).sum::<f64>();
        let mut x = x0;
        fix(&mut x);
        let mut e = self.eval(p, &x);
        let mut c = cost(&e);
        let mut lam = 1e-2;
        for _ in 0..14 {
            let m = e.rows.len();
            let mut jac = vec![0.0; m * NV];
            for j in 0..NV {
                if p.hi[j] - p.lo[j] < 1e-9 {
                    continue;
                }
                let h = if x[j] + 1e-5 <= p.hi[j] { 1e-5 } else { -1e-5 };
                let mut xj = x;
                xj[j] += h;
                let ej = self.eval(p, &xj);
                for i in 0..m.min(ej.rows.len()) {
                    jac[i * NV + j] = (ej.rows[i] - e.rows[i]) / h;
                }
            }
            let mut a = [[0.0; NV]; NV];
            let mut g = [0.0; NV];
            for i in 0..m {
                let row = &jac[i * NV..(i + 1) * NV];
                for j in 0..NV {
                    if row[j] == 0.0 {
                        continue;
                    }
                    g[j] -= row[j] * e.rows[i];
                    for k in 0..NV {
                        a[j][k] += row[j] * row[k];
                    }
                }
            }
            let mut better = false;
            for _ in 0..6 {
                let mut b = a;
                for j in 0..NV {
                    b[j][j] += lam * (a[j][j] + 1e-6) + 1e-12;
                }
                let dx = gauss(b, g);
                let mut xn = x;
                for j in 0..NV {
                    xn[j] += dx[j];
                }
                fix(&mut xn);
                let en = self.eval(p, &xn);
                let cn = cost(&en);
                if cn < c {
                    better = c - cn > 1e-7 * (1.0 + c);
                    (x, e, c) = (xn, en, cn);
                    lam = (lam / 3.0).max(1e-7);
                    break;
                }
                lam *= 5.0;
            }
            if !better {
                break;
            }
        }
        (x, e)
    }

    /// For each hand target, picks the elbow pole that keeps the shoulder best inside its range.
    /// True when one changed.
    fn pick_poles(&self, p: &mut Prob, x: &[f64; NV]) -> bool {
        let mut changed = false;
        for i in 0..p.tg.len() {
            let Some((side, cur)) = p.tg[i].arm else { continue };
            let Some([u, _, _]) = self.arm[side] else { continue };
            let par = self.spec.links[u].parent.unwrap_or(0);
            let s = if side == 0 { 1.0 } else { -1.0 };
            let mut best = (f64::INFINITY, cur);
            for c in 0..=POLES.len() {
                p.tg[i].arm = Some((side, c));
                let e = self.eval(p, x);
                let f = kin::fk(&self.spec, &e.pose);
                // a pole that lies along the arm says nothing about the elbow: a poor pole
                let off = if c == 0 {
                    1.0
                } else {
                    let pv = unit(qrot(f.rot[par], [POLES[c - 1][0] * s, POLES[c - 1][1], POLES[c - 1][2]]));
                    len(cross(unit(sub(p.tg[i].pos, f.pos[u])), pv))
                };
                let score = 20.0 * self.lim[u].worst(e.pose.rot[u], 0.03) + e.miss[i] + 2.0 * (0.45 - off).max(0.0)
                    + 0.002 * c as f64
                    - if c == cur { 0.03 } else { 0.0 };
                if score < best.0 {
                    best = (score, c);
                }
            }
            p.tg[i].arm = Some((side, best.1));
            changed |= best.1 != cur;
        }
        changed
    }

    /// The goal pose for a stance: searched, pulled back until it is balanced and the feet stay put, held
    /// inside the joint ranges, then measured
    fn goal(&self, p: &mut Prob, x0: [f64; NV]) -> Goal {
        self.pick_poles(p, &x0);
        let (mut x, mut e) = self.solve(p, x0);
        if self.pick_poles(p, &x) {
            (x, e) = self.solve(p, x);
        }
        let hard = p.m_hard;
        let over0 = self.eval(p, &[0.0; NV]).leg_over;
        let feas = |e: &Eval| e.leg_miss < 2e-4 && e.leg_over <= over0 + 1e-9 && e.margin >= hard;
        if !feas(&e) {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..12 {
                let f = 0.5 * (lo + hi);
                let mut xf = x;
                for v in xf.iter_mut() {
                    *v *= f;
                }
                if feas(&self.eval(p, &xf)) { lo = f } else { hi = f }
            }
            for v in x.iter_mut() {
                *v *= lo;
            }
            e = self.eval(p, &x);
        }
        let ok_body = feas(&e);
        let _ = e.arm_over;
        let mut pose = e.pose;
        self.hold_free(&mut pose, &p.home);
        let f = kin::fk(&self.spec, &pose);
        let miss: Vec<f64> =
            p.tg.iter().map(|t| t.w * dist(f.point(&self.spec, t.link, self.spec.links[t.link].point), t.pos)).collect();
        let worst = miss.iter().fold(0.0f64, |a, b| a.max(*b));
        Goal { pose, x, miss, ok: ok_body && worst <= TOL_OK }
    }

    /// The joint a reach for `link` starts from, how long the reach is, and how far right and left of
    /// straight ahead the target may be before the body should turn (radians, + = left)
    fn reach_of(&self, link: usize) -> (usize, f64, [f64; 2]) {
        for k in 0..2 {
            if let Some([u, _, h]) = self.arm[k] {
                if h == link {
                    return (u, self.arm_len[k], if k == 0 { [-0.35, 1.75] } else { [-1.75, 0.35] });
                }
            }
        }
        (link, 0.25, [-0.5, 0.5])
    }

    /// Where foot `k` stands when the middle between the feet is at `mid` ([x, z]) and the body faces `yaw`
    fn rest_place(&self, k: usize, mid: [f64; 2], yaw: f64) -> Place {
        let (Some([_, _, ft]), Some([_, _, other])) = (self.leg[k], self.leg[1 - k]) else { return NOWHERE };
        let (a, b) = (self.spec.links[ft].anchor, self.spec.links[other].anchor);
        let r = qaxis(Y, yaw);
        let o = qrot(r, [0.5 * (a[0] - b[0]), 0.0, 0.5 * (a[2] - b[2])]);
        Place { ankle: [mid[0] + o[0], self.floor + a[1], mid[1] + o[2]], rot: r }
    }

    /// Where the feet should stand so that `pos` is comfortably in reach of `link`: at about 85 % of the
    /// reach from the shoulder with the trunk upright, the body turned only as far as it must. Also the turn.
    fn footing(&self, home: &Pose, places: &[Place; 2], link: usize, pos: V3) -> ([Place; 2], f64) {
        let f = kin::fk(&self.spec, home);
        let (from, reach, zone) = self.reach_of(link);
        let mid = lerp(places[0].ankle, places[1].ankle, 0.5);
        let (tx, tz) = (pos[0] - mid[0], pos[2] - mid[2]);
        let alpha = wrap(tx.atan2(tz) - yaw_of(home.rot[0]));
        let close = tx * tx + tz * tz < 0.0625;
        let mut turn = if close {
            0.0
        } else if alpha > zone[1] {
            alpha - zone[1]
        } else if alpha < zone[0] {
            alpha - zone[0]
        } else {
            0.0
        };
        // the shoulder after turning on the spot, then how far the body still has to travel, and which way
        let travel = |turn: f64| {
            let s1 = add(mid, qrot(qaxis(Y, turn), sub(f.pos[from], mid)));
            let (dx, dz, dy) = (pos[0] - s1[0], pos[2] - s1[2], pos[1] - s1[1]);
            let d1 = (dx * dx + dz * dz).sqrt();
            let h = ((0.85 * reach).powi(2) - dy * dy).max((0.3 * reach).powi(2)).sqrt();
            ((d1 - h).max(0.0), if d1 > 1e-9 { [dx / d1, dz / d1] } else { [0.0, 0.0] })
        };
        let (mut go, mut u) = travel(turn);
        if go > 0.35 && !close {
            // a long way: face it and walk there, rather than shuffle sideways
            turn = alpha - 0.25 * (zone[0] + zone[1]);
            (go, u) = travel(turn);
        }
        let y0 = yaw_of(places[0].rot);
        let yaw = y0 + 0.5 * wrap(yaw_of(places[1].rot) - y0) + turn;
        let to = [mid[0] + go * u[0], mid[2] + go * u[1]];
        ([self.rest_place(0, to, yaw), self.rest_place(1, to, yaw)], turn)
    }

    /// Where foot `s` lands on its way to `want`: no further from beside the standing foot than a step
    /// reaches, never across the standing leg, never turned too far against the standing foot
    fn landing(&self, s: usize, cur: &[Place; 2], want: &Place) -> Place {
        let o = &cur[1 - s];
        let (p, gave) = self.step_reach(s, o, [want.ankle[0], want.ankle[2]]);
        let yo = yaw_of(o.rot);
        let dyaw = wrap(yaw_of(want.rot) - yo);
        if !gave && dyaw.abs() <= TURN_MAX {
            return *want;
        }
        Place { ankle: [p[0], want.ankle[1], p[1]], rot: qaxis(Y, yo + clampf(dyaw, -TURN_MAX, TURN_MAX)) }
    }

    /// The place nearest to `want` ([x, z]) that foot `s` can step to while the other foot stands at `o`:
    /// further ahead and back than out to the side (the standing ankle bends less that way), and never
    /// across the standing leg. True when it had to give way.
    fn step_reach(&self, s: usize, o: &Place, want: [f64; 2]) -> ([f64; 2], bool) {
        let (Some([_, _, fs]), Some([_, _, fo])) = (self.leg[s], self.leg[1 - s]) else { return (want, false) };
        let ro = qaxis(Y, yaw_of(o.rot));
        let (fwd, left) = (qrot(ro, Z), qrot(ro, X));
        let lat = self.spec.links[fs].anchor[0] - self.spec.links[fo].anchor[0];
        // in the standing foot's own frame: how far ahead of its ankle, how far to its left
        let d = [want[0] - o.ankle[0], want[1] - o.ankle[2]];
        let (wf0, wl0) = (d[0] * fwd[0] + d[1] * fwd[2], d[0] * left[0] + d[1] * left[2]);
        let (mut wf, mut wl) = (wf0, wl0);
        let leg = self.leg_len[s];
        for _ in 0..3 {
            // while this foot swings the weight is over the standing foot: this leg's hip is half a hip width
            // out from the standing ankle, and as far ahead as the weight can follow the step. The foot lands
            // no further from there than the leg reaches without a deep bend of the standing knee.
            let hip = clampf(0.5 * wf, -0.04, 0.10);
            let (df, dl) = (wf - hip, wl - 0.5 * lat);
            let k = (df * df + dl * dl).sqrt() / (STEP_REACH * leg);
            if k > 1.0 {
                (wf, wl) = (hip + df / k, 0.5 * lat + dl / k);
            }
            // and afterwards, with the weight on this foot, the other one must not be left too far behind
            let (bf, bl) = (wf.abs() - 0.04, wl - (0.5 * lat + 0.02 * lat.signum()));
            let k = (bf * bf + bl * bl).sqrt() / (STEP_AFTER * leg);
            if k > 1.0 {
                (wf, wl) = (wf.signum() * (0.04 + bf / k), 0.5 * lat + 0.02 * lat.signum() + bl / k);
            }
        }
        wf = clampf(wf, -STEP_REACH * leg, STEP_LEN * leg);
        // never across the standing leg
        let least = 0.7 * lat;
        if (lat > 0.0 && wl < least) || (lat < 0.0 && wl > least) {
            wl = least;
        }
        let gave = (wf - wf0).abs() > 1e-9 || (wl - wl0).abs() > 1e-9;
        ([o.ankle[0] + wf * fwd[0] + wl * left[0], o.ankle[2] + wf * fwd[2] + wl * left[2]], gave)
    }

    /// Steps, one foot after the other, that take the feet from `cur` toward `want`. `near` is asked after
    /// each step whether that is far enough.
    fn stride(
        &self,
        cur: &[Place; 2],
        down: &[bool; 2],
        want: &[Place; 2],
        first: usize,
        mut near: impl FnMut(&[Place; 2]) -> bool,
    ) -> Vec<Step> {
        let mut pl = *cur;
        let mut up = [!down[0], !down[1]];
        let mut s = first.min(1);
        let mut out = Vec::new();
        let mut idle = 0;
        while out.len() < MAX_STEPS && idle < 2 {
            let to = self.landing(s, &pl, &want[s]);
            if !up[s] && dist(to.ankle, pl[s].ankle) < 0.004 && qangle(to.rot, pl[s].rot) < 0.01 {
                idle += 1;
                s = 1 - s;
                continue;
            }
            idle = 0;
            out.push(Step { foot: s, to, land: true });
            pl[s] = to;
            up[s] = false;
            s = 1 - s;
            if near(&pl) {
                break;
            }
        }
        out
    }

    /// The one step a foot target asks for: onto the floor there, or held in the air there
    fn foot_step(&self, k: usize, t: &Target, places: &[Place; 2]) -> Step {
        let Some([_, _, ft]) = self.leg[k] else { return Step { foot: k, to: places[k], land: true } };
        let l = &self.spec.links[ft];
        let rot = qaxis(Y, yaw_of(places[k].rot));
        let land = t.pos[1] - self.floor < 0.02;
        let mut ankle = sub(t.pos, qrot(rot, sub(l.point, l.anchor)));
        if land {
            ankle[1] = self.floor + l.anchor[1];
        }
        // no further than a step reaches from the other foot, no higher than half a leg
        let (p, _) = self.step_reach(k, &places[1 - k], [ankle[0], ankle[2]]);
        (ankle[0], ankle[2]) = (p[0], p[1]);
        ankle[1] = ankle[1].min(self.floor + l.anchor[1] + 0.45 * self.leg_len[k]);
        Step { foot: k, to: Place { ankle, rot }, land }
    }

    /// For each link, the fewest frames its part of a blend may take so that it turns no faster than `RATE`
    /// (and the pelvis travels no faster than 3 cm a frame)
    fn need(&self, from: &Layer, to: &Layer) -> Vec<f64> {
        let mut v: Vec<f64> = (0..to.rot.len().min(from.rot.len()))
            .map(|i| if self.is_leg[i] { 0.0 } else { 1.5 * qangle(from.rot[i], to.rot[i]) / RATE })
            .collect();
        if let Some(r) = v.first_mut() {
            *r = r.max(1.5 * dist(from.root, to.root) / 0.03);
        }
        v
    }

    /// Makes the whole plan again from the pose the figure has now: the goal pose, the steps it needs,
    /// and the blend to it. `newest` is the target that was just set (its lead and window time the blend).
    fn replan(&mut self, now: &Pose, newest: Option<usize>, window: f64) -> TargetInfo {
        let n = self.spec.links.len();
        let mut now = now.clone();
        now.rot.resize(n, IDENT);
        let base = self.base.clone().unwrap_or_else(|| now.clone());
        self.sync_hands(&base);
        self.evals.set(0);
        let (bf, bdown) = self.feet_of(&base);
        // a foot in the air finishes its step first; the plan is made for the stance it lands in
        let carry = self.walk.take().filter(|w| w.phase == 2).map(|mut w| {
            w.steps = vec![w.steps[w.i].clone()];
            w.i = 0;
            w
        });
        let now_places = if self.own { self.plants } else { bf };
        let (mut places, mut down) = if self.own { (self.plants, [!self.air[0], !self.air[1]]) } else { (bf, bdown) };
        if let Some(w) = &carry {
            let s = &w.steps[0];
            places[s.foot] = s.to;
            down[s.foot] = s.land;
        }
        let (mut fin, mut fdown) = (places, down);
        let mut pts: Vec<PT> = Vec::new();
        let mut idx: Vec<usize> = Vec::new();
        let mut steps: Vec<Step> = Vec::new();
        let mut foot_asked = false;
        for (i, t) in self.tgs.iter().enumerate() {
            if t.state == State::Released {
                continue;
            }
            match t.foot {
                Some(k) => {
                    foot_asked = true;
                    let s = self.foot_step(k, &t.t, &fin);
                    let there = dist(s.to.ankle, fin[k].ankle) < 0.005 && s.land == fdown[k];
                    if carry.is_none() && !there && fdown[1 - k] {
                        fin[k] = s.to;
                        fdown[k] = s.land;
                        steps.push(s);
                    }
                }
                None => {
                    pts.push(PT { link: t.t.link, pos: t.t.pos, w: t.t.weight, arm: t.arm });
                    idx.push(i);
                }
            }
        }
        let two = self.leg[0].is_some() && self.leg[1].is_some();
        let mut goal: Option<Goal> = None;
        if pts.is_empty() && !foot_asked {
            // nothing is asked any more: back to where `base` stands, on foot if the feet are elsewhere
            if self.own && two {
                let first = if !down[0] {
                    0
                } else if !down[1] {
                    1
                } else if dist(places[0].ankle, bf[0].ankle) >= dist(places[1].ankle, bf[1].ankle) {
                    0
                } else {
                    1
                };
                steps = self.stride(&places, &down, &bf, first, |_| false);
                for s in &steps {
                    fin[s.foot] = s.to;
                    fdown[s.foot] = true;
                }
            }
        } else {
            let h = self.home_for(&base, &bf, &fin).0;
            let mut p = self.problem(&h, fin, fdown, pts.clone());
            let mut g = self.goal(&mut p, self.goal_x);
            pts = p.tg;
            if !g.ok && two && steps.is_empty() && fdown[0] && fdown[1] && !pts.is_empty() {
                // out of reach from here: feet toward where the worst-off target is comfortably in reach
                let worst = (0..g.miss.len()).fold(0, |a, i| if g.miss[i] > g.miss[a] { i } else { a });
                let (want, turn) = self.footing(&h, &fin, pts[worst].link, pts[worst].pos);
                let travel = sub(lerp(want[0].ankle, want[1].ankle, 0.5), lerp(fin[0].ankle, fin[1].ankle, 0.5));
                let left = qrot(h.rot[0], X);
                let lat = travel[0] * left[0] + travel[2] * left[2];
                // the foot on the side the body goes or turns to steps first; else the one under the reaching arm
                let first = match &carry {
                    Some(w) => 1 - w.steps[0].foot,
                    None if turn.abs() > 0.1 => (turn < 0.0) as usize,
                    None if lat.abs() > 0.05 => (lat < 0.0) as usize,
                    None => pts[worst].arm.map(|a| a.0).unwrap_or(1),
                };
                let (from, reach, _) = self.reach_of(pts[worst].link);
                let mut best: Option<(Goal, Vec<PT>)> = None;
                let more = self.stride(&fin, &fdown, &want, first, |pl| {
                    let hh = self.home_for(&base, &bf, pl).0;
                    // not worth a search while the target is still far out of reach
                    if dist(kin::fk(&self.spec, &hh).pos[from], pts[worst].pos) > 1.5 * reach + 0.3 {
                        return false;
                    }
                    let mut pp = self.problem(&hh, *pl, [true; 2], pts.clone());
                    let gg = self.goal(&mut pp, [0.0; NV]);
                    let ok = gg.ok;
                    best = Some((gg, pp.tg));
                    ok
                });
                for s in &more {
                    fin[s.foot] = s.to;
                }
                if !more.is_empty() {
                    match best {
                        Some((gg, tt)) if gg.ok => (g, pts) = (gg, tt),
                        _ => {
                            let hh = self.home_for(&base, &bf, &fin).0;
                            let mut pp = self.problem(&hh, fin, [true; 2], pts.clone());
                            g = self.goal(&mut pp, [0.0; NV]);
                            pts = pp.tg;
                        }
                    }
                }
                steps = more;
            }
            goal = Some(g);
        }
        // the blend to the goal: from the pose as it is, each link on the lead's chain a little later
        let (hn, yn) = self.home_for(&base, &bf, &now_places);
        let (hf, yf) = self.home_for(&base, &bf, &fin);
        let from = capture(&now, &hn, yn);
        let to = match &goal {
            Some(g) => capture(&g.pose, &hf, yf),
            None => Layer::ident(n),
        };
        let mut frac = vec![0.0; n];
        if let Some(t) = newest.and_then(|i| self.tgs.get(i)) {
            if let Some(lead) = t.t.lead {
                let ch = kin::chain(&self.spec, lead, t.t.link);
                if ch.len() > 1 {
                    let st = (0.6 / (ch.len() - 1) as f64).min(0.12);
                    for (k, l) in ch.iter().enumerate() {
                        frac[*l] = k as f64 * st;
                    }
                }
            }
        }
        let stepping = !steps.is_empty() || carry.is_some();
        // after the last step the pelvis stands over the foot that did not move: the reach starts from there
        let mut after = from.clone();
        if let Some(last) = steps.last().or(carry.as_ref().map(|w| &w.steps[0])).filter(|s| s.land) {
            let o = 1 - last.foot;
            let mid = lerp(self.sole_mid(o, &fin[o]), self.sole_mid(last.foot, &last.to), 0.5);
            let c = nearest_in(&self.hull_of(&fin, &only(o), &hf), [mid[0], mid[2]], STANCE_IN);
            let d = qrot(qaxis(Y, -yf), [c[0] - hf.root[0], 0.0, c[1] - hf.root[2]]);
            after.root = [d[0], from.root[1], d[2]];
        }
        let need = self.need(&after, &to);
        let most = need.iter().fold(0.0f64, |a, b| a.max(*b));
        let reach_min = if stepping { (1.1 * most + 2.0).max(10.0) } else { most };
        let walk_min = steps.len() as f64 * (SHIFT_MIN + SWING_MIN);
        // two frames a step are kept in hand for frames in which the planner has to slow down
        let spare = if stepping { 2.0 * (steps.len() + carry.is_some() as usize) as f64 } else { 0.0 };
        let slow = if walk_min > 0.0 { clampf((window - reach_min - spare) / walk_min, 1.0, 2.0) } else { 1.0 };
        let walk_len = walk_min * slow + spare + carry.as_ref().map(|w| (w.swing - w.t).max(0.0)).unwrap_or(0.0);
        let mut rest = 0.0f64;
        for (i, t) in self.tgs.iter().enumerate() {
            if Some(i) != newest && t.state == State::Reaching {
                rest = rest.max(t.t.window as f64 - t.age);
            }
        }
        let len = (window.max(rest) - walk_len).max(reach_min);
        let eta = walk_len + len;
        self.due = eta;
        squeeze(&mut frac, &need, len);
        self.mv = Some(Move { from, to, start: frac, len, t: 0.0 });
        match carry {
            Some(mut w) => {
                w.steps.extend(steps);
                w.shift = SHIFT_MIN * slow;
                self.walk = Some(w);
            }
            None if !steps.is_empty() => {
                if !self.own {
                    self.own = true;
                    self.plants = places;
                    self.air = [!down[0], !down[1]];
                }
                let c = kin::com(&self.spec, &kin::fk(&self.spec, &now));
                let c0 = [c[0], c[2]];
                let c1 = nearest_in(&self.hull_of(&places, &only(1 - steps[0].foot), &hn), c0, STANCE_IN);
                let from = places[steps[0].foot];
                let (shift, swing) = (SHIFT_MIN * slow, SWING_MIN * slow);
                self.walk = Some(Walk { steps, i: 0, phase: 1, t: 0.0, shift, swing, from, c0, c1, c2: c1, wait: 0.0 });
            }
            None => {}
        }
        self.goal_x = goal.as_ref().map(|g| g.x).unwrap_or([0.0; NV]);
        for (j, i) in idx.iter().enumerate() {
            self.tgs[*i].arm = pts[j].arm;
        }
        self.stats.goal_evals = self.evals.get();
        self.cool = 5.0;
        let nst = self.walk.as_ref().map(|w| w.steps.len() - w.i).unwrap_or(0);
        let eta_frames = eta.ceil().max(0.0) as u32;
        let mut info = TargetInfo { reach: 0.0, needs_step: nst > 0, steps: nst, eta_frames, note: String::new() };
        if let Some(i) = newest.filter(|i| *i < self.tgs.len()) {
            let (link, pos) = (self.tgs[i].t.link, self.tgs[i].t.pos);
            let f = kin::fk(&self.spec, &now);
            info.reach = dist(f.point(&self.spec, link, self.spec.links[link].point), pos);
            let miss = idx
                .iter()
                .position(|k| *k == i)
                .and_then(|j| goal.as_ref().and_then(|g| g.miss.get(j).copied()))
                .unwrap_or(0.0);
            let mut note = match nst {
                0 => String::from("in reach from where the feet stand"),
                1 => String::from("needs 1 step"),
                k => format!("needs {k} steps"),
            };
            if eta_frames as f64 > window {
                note += &format!("; a window of {} frames is too short for it: it takes {eta_frames}", window as u32);
            }
            if miss > 0.01 {
                note += &format!("; out of reach: it stops about {:.0} cm short", miss * 100.0);
            }
            if let Some(k) = self.tgs[i].foot {
                let short = dist(self.sole_mid(k, &self.foot_step(k, &self.tgs[i].t, &places).to), pos);
                if short > 0.01 {
                    note += &format!("; further than one step reaches: the foot stops about {:.0} cm short", short * 100.0);
                }
            }
            self.tgs[i].note = note.clone();
            info.note = note;
        }
        info
    }

    fn pose_ok(&self, p: &Pose) -> bool {
        p.root.iter().all(|v| v.is_finite()) && p.rot.iter().all(|q| q.iter().all(|v| v.is_finite()))
    }

    /// Sets (or replaces, by id) a target and plans for it. `now` is the pose the figure has now. Never
    /// panics: a link that does not exist or a place that is not a point comes back in `note`, nothing set.
    pub fn set(&mut self, t: Target, now: &Pose) -> TargetInfo {
        let bad = |why: String| TargetInfo { reach: 0.0, needs_step: false, steps: 0, eta_frames: 0, note: why };
        let n = self.spec.links.len();
        if t.link >= n {
            return bad(format!("not set: this body has no link number {} (it has {n}); look one up with spec.find(\"hand.R\")", t.link));
        }
        if !t.pos.iter().all(|v| v.is_finite()) {
            return bad("not set: the place is not a point, its three numbers must be finite".into());
        }
        if !self.pose_ok(now) {
            return bad("not set: the pose given has numbers that are not finite".into());
        }
        let mut t = t;
        t.weight = if t.weight.is_finite() { clampf(t.weight, 0.0, 1.0) } else { 1.0 };
        t.lead = t.lead.filter(|l| *l < n);
        let mut now = now.clone();
        now.rot.resize(n, IDENT);
        let side = (0..2).find(|k| self.arm[*k].map(|a| a[2] == t.link).unwrap_or(false));
        let foot = (0..2).find(|k| self.leg[*k].map(|l| l[2] == t.link).unwrap_or(false) || self.toe[*k] == Some(t.link));
        let window = t.window as f64;
        let mut tg = Tg { t, state: State::Reaching, age: 0.0, held: 0.0, err: 0.0, arm: side.map(|s| (s, 0)), foot, note: String::new(), left: 0.0 };
        let i = match self.tgs.iter().position(|o| o.t.id == tg.t.id) {
            Some(i) => {
                let o = &self.tgs[i];
                if o.state != State::Released && o.t.link == tg.t.link {
                    tg.arm = o.arm;
                    if o.state == State::Held && dist(o.t.pos, tg.t.pos) <= 0.01 {
                        // it moved less than a centimetre: the plan stands, the arm follows by itself
                        let reach = dist(o.t.pos, tg.t.pos);
                        tg.state = State::Held;
                        tg.note = o.note.clone();
                        self.tgs[i] = tg;
                        return TargetInfo { reach, needs_step: false, steps: 0, eta_frames: 0, note: "held: it moved less than a centimetre, the plan stands".into() };
                    }
                }
                self.tgs[i] = tg;
                i
            }
            None => {
                self.tgs.push(tg);
                self.tgs.len() - 1
            }
        };
        if self.base.is_none() {
            self.base = Some(now.clone());
        }
        self.out = Some(now.clone());
        // already there (a lock): held from this frame on
        let (link, pos) = (self.tgs[i].t.link, self.tgs[i].t.pos);
        if dist(kin::fk(&self.spec, &now).point(&self.spec, link, self.spec.links[link].point), pos) <= 0.001 {
            self.tgs[i].state = State::Held;
        }
        self.replan(&now, Some(i), window)
    }

    /// Holds a link where it is now until `clear`: a target with the link's name as id, window 0
    pub fn lock(&mut self, link: usize, now: &Pose) -> TargetInfo {
        let Some(l) = self.spec.links.get(link) else {
            return TargetInfo { reach: 0.0, needs_step: false, steps: 0, eta_frames: 0, note: format!("not locked: this body has no link number {link}") };
        };
        let mut q = now.clone();
        q.rot.resize(self.spec.links.len(), IDENT);
        let pos = kin::fk(&self.spec, &q).point(&self.spec, link, l.point);
        let t = Target { id: l.name.clone(), link, pos, window: 0, lead: None, hold: Hold::Forever, weight: 1.0 };
        self.set(t, now)
    }

    fn release(&mut self, pick: impl Fn(&Tg) -> bool) {
        let mut any = false;
        for t in self.tgs.iter_mut() {
            if t.state != State::Released && pick(t) {
                t.state = State::Released;
                t.left = RELEASE;
                any = true;
            }
        }
        if any {
            if let Some(now) = self.out.clone().or_else(|| self.base.clone()) {
                self.replan(&now, None, RELEASE);
            }
        }
    }

    /// Lets one target go: the body blends back to `base` (or to what the other targets ask) over 20 frames
    pub fn clear(&mut self, id: &str) {
        self.release(|t| t.t.id == id);
    }

    /// Lets every target go
    pub fn clear_all(&mut self) {
        self.release(|_| true);
    }

    /// Every target with its state and its live error
    pub fn targets(&self) -> Vec<TargetState> {
        self.tgs
            .iter()
            .map(|t| TargetState { id: t.t.id.clone(), link: t.t.link, state: t.state, error: t.err, note: t.note.clone() })
            .collect()
    }

    /// The middle of foot `k`'s sole when it stands at `pl`
    fn sole_mid(&self, k: usize, pl: &Place) -> V3 {
        match self.leg[k] {
            Some([_, _, ft]) => add(pl.ankle, qrot(pl.rot, sub(self.spec.links[ft].point, self.spec.links[ft].anchor))),
            None => pl.ankle,
        }
    }

    /// Where the swinging foot is at `u` (0..1) of its swing: along an arc, toes up toward the end so that
    /// the heel comes down first, never under the floor
    fn swing_place(&self, k: usize, from: &Place, to: &Place, u: f64, toes: &Pose) -> Place {
        if u >= 1.0 {
            return *to;
        }
        let e = ease(u);
        let mut ankle = lerp(from.ankle, to.ankle, e);
        // the lift starts and ends gently: a straight knee bends fast for the first millimetres
        ankle[1] += CLEAR * (PI * clampf(u, 0.0, 1.0)).sin().powi(2);
        let pitch = 0.22 * (PI * clampf((u - 0.4) / 0.6, 0.0, 1.0)).sin();
        let mut p = Place { ankle, rot: qnorm(qmul(qslerp(from.rot, to.rot, e), qaxis(X, -pitch))) };
        let low = self.sole(k, &p, toes).iter().fold(f64::INFINITY, |a, q| a.min(q[1]));
        if low < self.floor {
            p.ankle[1] += self.floor - low;
        }
        p
    }

    /// The pose for the frame that lies `adv` frames ahead (1 = a whole frame). Changes nothing.
    fn trial(&self, base: &Pose, bf: &[Place; 2], bdown: &[bool; 2], prev: &Pose, adv: f64) -> Trial {
        let n = self.spec.links.len();
        let (mut places, mut down) = if self.own { (self.plants, [!self.air[0], !self.air[1]]) } else { (*bf, *bdown) };
        let mut com_goal = None;
        if let Some(w) = &self.walk {
            let st = &w.steps[w.i];
            if w.phase == 1 {
                // eased twice: straight knees unlock gently
                com_goal = Some(mix2(w.c0, w.c1, ease(ease((w.t + adv) / w.shift.max(1e-9)))));
            } else {
                let u = ((w.t + adv) / w.swing.max(1e-9)).min(1.0);
                places[st.foot] = self.swing_place(st.foot, &w.from, &st.to, u, base);
                down[st.foot] = false;
                com_goal = Some(mix2(w.c1, w.c2, ease(u)));
            }
        }
        let walking = self.walk.is_some();
        let (home, yaw) = self.home_for(base, bf, &places);
        let lay = match &self.mv {
            Some(m) if walking => m.from.clone(),
            Some(m) => m.at(m.t + adv),
            None => Layer::ident(n),
        };
        let mut q = compose(&home, &lay, yaw);
        if walking {
            // while stepping the pelvis is carried by the centre of mass, from where it was
            q.root[0] = prev.root[0];
            q.root[2] = prev.root[2];
        }
        let mut want_y = q.root[1];
        // the pelvis comes down as far as either foot needs
        let firm = [true; 2];
        self.legs(&mut q, &places, want_y, &firm);
        if let Some(c) = com_goal {
            self.servo(&mut q, &places, want_y, c);
        }
        // a hand on its way is pulled onto its target over the last tenth of the blend, so it arrives exactly
        // even when `base` moved meanwhile
        let w_ik = match &self.mv {
            Some(_) if walking => 0.0,
            Some(m) if m.len > 0.0 => ease(((m.t + adv) / m.len - 0.9) / 0.1),
            _ => 1.0,
        };
        self.hands(&mut q, w_ik);
        // a held hand out of its arm's reach pulls the pelvis after it (the balance check below has the last word)
        for _ in 0..2 {
            let f = kin::fk(&self.spec, &q);
            let mut pull = ZERO;
            for t in &self.tgs {
                if t.state == State::Held && t.arm.is_some() && t.t.weight >= 1.0 {
                    let e = sub(t.t.pos, f.point(&self.spec, t.t.link, self.spec.links[t.t.link].point));
                    if len(e) > len(pull) {
                        pull = e;
                    }
                }
            }
            if len(pull) < 5e-4 {
                break;
            }
            (q.root[0], q.root[2], want_y) = (q.root[0] + pull[0], q.root[2] + pull[2], want_y + pull[1]);
            self.legs(&mut q, &places, want_y, &firm);
            self.hands(&mut q, w_ik);
        }
        let hull = self.hull_of(&places, &down, &home);
        let measure = |q: &Pose| {
            let c = kin::com(&self.spec, &kin::fk(&self.spec, q));
            let m = if hull.len() >= 3 { kin::margin(&hull, [c[0] + self.bias[0], c[2] + self.bias[1]]) } else { f64::INFINITY };
            (c, m)
        };
        let (mut c, mut margin) = measure(&q);
        // never nearer the edge of the feet than the hard floor (or than `base` itself is)
        let mut least = MARGIN;
        if !self.own {
            let cb = kin::com(&self.spec, &kin::fk(&self.spec, base));
            least = least.min(kin::margin(&hull, [cb[0], cb[2]]));
        }
        if margin < least {
            let to = nearest_in(&hull, [c[0] + self.bias[0], c[2] + self.bias[1]], least + 0.002);
            self.servo(&mut q, &places, want_y, [to[0] - self.bias[0], to[1] - self.bias[1]]);
            self.hands(&mut q, w_ik);
        }
        // a planted leg's joint past its range (a deep knee bend folds the ankle): the pelvis rises as far as
        // the legs let it
        let over = |q: &Pose| {
            let mut o = 0.0f64;
            for k in 0..2 {
                if let (Some(l), true) = (self.leg[k], down[k]) {
                    for i in l {
                        o = o.max(self.lim[i].worst(q.rot[i], 0.0));
                    }
                }
            }
            o
        };
        if over(&q) > 1e-9 {
            let (mut lo, mut hi) = (want_y, want_y + 0.1);
            for _ in 0..7 {
                let y = 0.5 * (lo + hi);
                let mut t = q.clone();
                self.legs(&mut t, &places, y, &firm);
                if over(&t) > 1e-9 { lo = y } else { hi = y }
            }
            want_y = hi;
            self.legs(&mut q, &places, want_y, &firm);
            self.hands(&mut q, w_ik);
        }
        // still past its range with the legs as straight as they go (the back leg of a long stance folds its
        // ankle by the lean of the whole leg, not by the knee, so rising does nothing): the pelvis comes back
        // over that foot, only as far as the joint needs. The feet stay where they are planted.
        // First remedy: the pelvis shifts over the floor the way that brings the joint back fastest (it starts
        // from nothing as the joint reaches its range, so it makes no jump).
        let o0 = over(&q);
        if o0 > OVER_OK {
            let r0 = q.root;
            let at = |dx: f64, dz: f64| {
                let mut t = q.clone();
                t.root[0] = r0[0] + dx;
                t.root[2] = r0[2] + dz;
                self.legs(&mut t, &places, want_y, &firm);
                t
            };
            // the way the pelvis must go for the joint to come back fastest (slopes by trying 2 mm each way)
            let h = 0.002;
            let (gx, gz) = ((over(&at(h, 0.0)) - over(&at(-h, 0.0))) / (2.0 * h), (over(&at(0.0, h)) - over(&at(0.0, -h))) / (2.0 * h));
            let g = (gx * gx + gz * gz).sqrt();
            let mut fixed = None;
            if g > 1e-6 {
                let d = [-gx / g, -gz / g];
                // out along it a centimetre at a time (12 cm at most) until the joint is inside, then close in
                for i in 1..=12 {
                    let s = 0.01 * i as f64;
                    if over(&at(d[0] * s, d[1] * s)) <= OVER_OK {
                        let (mut lo, mut hi) = (s - 0.01, s);
                        for _ in 0..9 {
                            let m = 0.5 * (lo + hi);
                            if over(&at(d[0] * m, d[1] * m)) > OVER_OK { lo = m } else { hi = m }
                        }
                        fixed = Some(at(d[0] * hi, d[1] * hi));
                        break;
                    }
                }
            }
            if let Some(t) = fixed {
                q = t;
                self.hands(&mut q, w_ik);
            }
        }
        // Second remedy, for the last frames before a goal that itself sits on the edge of a range (both legs
        // straight, no shift helps): the pelvis goes ahead toward where the goal has it (there the legs are
        // inside their ranges: the goal search saw to that), only as far as the joint needs.
        if let (Some(m), false, true) = (&self.mv, walking, over(&q) > OVER_OK) {
            let g = compose(&home, &m.to, yaw);
            let (r0, p0, y0) = (q.root, q.rot[0], want_y);
            let at = |f: f64| {
                let mut t = q.clone();
                t.root[0] = r0[0] + f * (g.root[0] - r0[0]);
                t.root[2] = r0[2] + f * (g.root[2] - r0[2]);
                t.rot[0] = qslerp(p0, g.rot[0], f);
                let y = y0 + f * (g.root[1] - y0);
                self.legs(&mut t, &places, y, &firm);
                (t, y)
            };
            let mut found = None;
            for i in 1..=8 {
                let s = i as f64 / 8.0;
                if over(&at(s).0) <= OVER_OK {
                    let (mut lo, mut hi) = (s - 0.125, s);
                    for _ in 0..10 {
                        let mid = 0.5 * (lo + hi);
                        if over(&at(mid).0) > OVER_OK { lo = mid } else { hi = mid }
                    }
                    found = Some(at(hi));
                    break;
                }
            }
            if let Some((t, y)) = found {
                q = t;
                want_y = y;
                self.hands(&mut q, w_ik);
            }
        }
        let clamped = self.hold_free(&mut q, &home);
        // a foot in the air gives up being level before its ankle leaves its range; it still never dips
        // under the floor
        for k in 0..2 {
            let Some([_, _, ft]) = self.leg[k] else { continue };
            if down[k] {
                continue;
            }
            for _ in 0..4 {
                if self.lim[ft].worst(q.rot[ft], 0.0) <= 1e-9 {
                    break;
                }
                q.rot[ft] = self.lim[ft].hold(q.rot[ft]);
                let f = kin::fk(&self.spec, &q);
                let low = self.sole(k, &Place { ankle: f.pos[ft], rot: f.rot[ft] }, base).iter().fold(f64::INFINITY, |a, p| a.min(p[1]));
                if low >= self.floor {
                    break;
                }
                places[k].ankle[1] += self.floor - low + 0.002;
                self.legs(&mut q, &places, want_y, &firm);
            }
            if self.lim[ft].worst(q.rot[ft], 0.0) > 1e-9 {
                q.rot[ft] = self.lim[ft].hold(q.rot[ft]);
            }
        }
        (c, margin) = measure(&q);
        let f = kin::fk(&self.spec, &q);
        let (mut foot_miss, mut leg_over) = (0.0f64, 0.0f64);
        for k in 0..2 {
            if let Some(l) = self.leg[k] {
                foot_miss = foot_miss.max(dist(f.pos[l[2]], places[k].ankle));
                for i in l {
                    leg_over = leg_over.max(self.lim[i].worst(q.rot[i], 0.0));
                }
            }
        }
        Trial { pose: q, down, com: c, places, home, margin, clamped, foot_miss, leg_over }
    }

    /// Moves the planner's clocks on by `adv` frames after the pose `tr` went out: steps begin and land,
    /// targets arrive, are held, run out
    fn commit(&mut self, tr: &Trial, adv: f64, base: &Pose, bf: &[Place; 2], fb: Option<&Feedback>, look: f64) {
        let had_walk = self.walk.is_some();
        let mut walk_done = false;
        let mut spill = 0.0;
        self.due -= 1.0;
        if let Some(mut w) = self.walk.take() {
            w.t += adv;
            let st = w.steps[w.i].clone();
            let (s, o) = (st.foot, 1 - st.foot);
            if w.phase == 1 && w.t >= w.shift {
                // lift only when the weight is off the foot (the physics body has the last word, for 30 frames)
                let stance = self.hull_of(&tr.places, &only(o), &tr.home);
                let ready = match fb {
                    Some(f) if w.wait < 30.0 && stance.len() >= 3 => {
                        kin::margin(&stance, [f.com[0] + look * f.com_vel[0], f.com[2] + look * f.com_vel[2]]) >= 0.0
                    }
                    _ => true,
                };
                if ready {
                    (w.phase, w.t, w.from) = (2, w.t - w.shift, tr.places[s]);
                    w.c2 = if st.land {
                        let mid = lerp(self.sole_mid(o, &tr.places[o]), self.sole_mid(s, &st.to), 0.5);
                        nearest_in(&stance, [mid[0], mid[2]], STANCE_IN)
                    } else {
                        w.c1
                    };
                } else {
                    w.t = w.shift;
                    w.wait += 1.0;
                }
            } else if w.phase == 2 && w.t >= w.swing {
                self.plants[s] = st.to;
                self.air[s] = !st.land;
                w.i += 1;
                spill = w.t - w.swing;
                if w.i >= w.steps.len() {
                    walk_done = true;
                } else {
                    let nx = w.steps[w.i].foot;
                    (w.phase, w.t, w.wait) = (1, spill, 0.0);
                    w.c0 = [tr.com[0], tr.com[2]];
                    w.c1 = nearest_in(&self.hull_of(&self.plants, &only(1 - nx), &tr.home), w.c0, STANCE_IN);
                    w.from = self.plants[nx];
                }
            }
            if !walk_done {
                self.walk = Some(w);
            }
        }
        if walk_done {
            // the steps are done; if the feet are back where `base` has them the planner lets them go
            let same = |a: &Place, b: &Place| dist(a.ankle, b.ankle) < 1e-5 && qangle(a.rot, b.rot) < 1e-5;
            if same(&self.plants[0], &bf[0]) && same(&self.plants[1], &bf[1]) && !self.air[0] && !self.air[1] {
                self.own = false;
            }
            let places = if self.own { self.plants } else { *bf };
            let (h, y) = self.home_for(base, bf, &places);
            if let Some(mut m) = self.mv.take() {
                // the blend to the goal starts here, from the pose as it is now
                // (it ends when it was said to end, unless a joint would have to turn too fast for that)
                m.from = capture(&tr.pose, &h, y);
                m.t = spill.max(0.0);
                let need = self.need(&m.from, &m.to);
                m.len = need.iter().fold(self.due.max(1.0), |a: f64, b| a.max(*b));
                squeeze(&mut m.start, &need, m.len);
                self.mv = Some(m);
            }
        } else if !had_walk {
            if let Some(m) = &mut self.mv {
                m.t += adv;
            }
        }
        let moving = self.walk.is_some() || self.mv.as_ref().map(|m| !m.done()).unwrap_or(false);
        let f = kin::fk(&self.spec, &tr.pose);
        let (mut gone, mut drift) = (false, false);
        for t in self.tgs.iter_mut() {
            t.err = dist(f.point(&self.spec, t.t.link, self.spec.links[t.t.link].point), t.t.pos);
            if t.state == State::Released {
                t.left -= 1.0;
                continue;
            }
            t.age += 1.0;
            if moving {
                if t.state == State::Reaching && t.age > t.t.window as f64 + 0.5 {
                    t.state = State::Late;
                }
                continue;
            }
            if t.state != State::Held {
                // arrived: met, or as near as the body gets
                t.state = if t.err <= 0.01 { State::Held } else { State::Late };
            } else if t.err > 0.012 && self.cool <= 0.0 {
                // `base` moved it off its place: plan again
                (drift, t.state, t.age) = (true, State::Reaching, 0.0);
            }
            let over = match t.t.hold {
                Hold::Forever => false,
                Hold::Touch => true,
                Hold::Frames(k) => {
                    t.held += 1.0;
                    t.held >= k as f64
                }
            };
            if over {
                (t.state, t.left, gone) = (State::Released, RELEASE, true);
            }
        }
        self.cool -= 1.0;
        self.tgs.retain(|t| !(t.state == State::Released && t.left <= 0.0));
        if gone {
            self.replan(&tr.pose, None, RELEASE);
        } else if drift {
            self.replan(&tr.pose, None, 10.0);
        }
        // nothing left to hold and the body is back on `base`: the planner rests
        let live = self.tgs.iter().any(|t| t.state != State::Released);
        if !live && self.walk.is_none() && !self.own && self.mv.as_ref().map(|m| m.done()).unwrap_or(true) {
            self.mv = None;
        }
    }

    /// One frame. `base` is the pose the figure would have with no targets; `feedback` is the physics body's
    /// report when there is one. `dt` (seconds) only switches the feedback's look-ahead on (0 = off): the
    /// planner counts frames, not seconds. A `base` with numbers that are not finite comes back unchanged.
    pub fn step(&mut self, dt: f64, base: &Pose, feedback: Option<&Feedback>) -> PlanOut {
        let n = self.spec.links.len();
        let mut base = base.clone();
        base.rot.resize(n, IDENT);
        if n == 0 || !self.pose_ok(&base) {
            return PlanOut { pose: base, feet_down: [false; 2], com_ref: ZERO };
        }
        self.sync_hands(&base);
        let (bf, bdown) = self.feet_of(&base);
        self.base = Some(base.clone());
        self.knee = self.knee_of(&base);
        let live = self.tgs.iter().any(|t| t.state != State::Released);
        if !live && self.mv.is_none() && self.walk.is_none() && !self.own {
            // nothing to do: `base` goes out as it came
            for t in self.tgs.iter_mut() {
                t.left -= 1.0;
            }
            self.tgs.retain(|t| t.left > 0.0);
            let c = kin::com(&self.spec, &kin::fk(&self.spec, &base));
            let hull = self.hull_of(&bf, &bdown, &base);
            let margin = if hull.len() >= 3 { kin::margin(&hull, [c[0], c[2]]) } else { f64::INFINITY };
            self.out = Some(base.clone());
            self.last_com = c;
            self.bias = [0.0; 2];
            let goal_evals = self.stats.goal_evals;
            self.stats =
                PlanStats { goal_evals, clamped: 0, margin, foot_miss: 0.0, leg_over_deg: 0.0, slowed: false, steps_left: 0, stepping: false };
            return PlanOut { pose: base, feet_down: bdown, com_ref: c };
        }
        // where the physics body's centre of mass is against the planned one: the support is planned from it
        match feedback {
            Some(fb) if fb.com.iter().all(|v| v.is_finite()) => {
                let e = [fb.com[0] - self.last_com[0], fb.com[2] - self.last_com[2]];
                let l = (e[0] * e[0] + e[1] * e[1]).sqrt();
                let k = if l > 0.05 { 0.05 / l } else { 1.0 };
                self.bias = [0.8 * self.bias[0] + 0.2 * k * e[0], 0.8 * self.bias[1] + 0.2 * k * e[1]];
            }
            _ => self.bias = [0.0; 2],
        }
        let mut prev = self.out.clone().unwrap_or_else(|| base.clone());
        prev.rot.resize(n, IDENT);
        // a whole frame; if a joint would jump, half a frame, a quarter, an eighth: the planner slows down
        // (and makes the lost time up, a quarter frame at a time, when nothing would jump)
        let mut adv = 1.0 + self.debt.min(0.25);
        let mut tr = self.trial(&base, &bf, &bdown, &prev, adv);
        for _ in 0..4 {
            if kin::pose_dist(&self.spec, &prev, &tr.pose) <= JUMP {
                break;
            }
            adv = if adv > 1.0 { 1.0 } else { adv * 0.5 };
            tr = self.trial(&base, &bf, &bdown, &prev, adv);
        }
        self.debt = clampf(self.debt + 1.0 - adv, 0.0, 30.0);
        self.out = Some(tr.pose.clone());
        self.last_com = tr.com;
        let look = if dt.is_finite() && dt > 0.0 { 0.1 } else { 0.0 };
        self.commit(&tr, adv, &base, &bf, feedback, look);
        let goal_evals = self.stats.goal_evals;
        self.stats = PlanStats {
            goal_evals,
            clamped: tr.clamped,
            margin: tr.margin,
            foot_miss: tr.foot_miss,
            leg_over_deg: tr.leg_over.to_degrees(),
            slowed: adv < 1.0,
            steps_left: self.walk.as_ref().map(|w| w.steps.len() - w.i).unwrap_or(0),
            stepping: self.walk.is_some(),
        };
        PlanOut { pose: tr.pose, feet_down: tr.down, com_ref: tr.com }
    }
}
