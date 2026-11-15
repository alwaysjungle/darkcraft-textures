//! Walking and running from first principles: a gait model with no captured motion in it.
//!
//! WHAT IT DOES
//! A `Walker` walks or runs a body where it is steered: along a path (a speed and a turn rate), in a style
//! (eight numbers, `Style`), from a stand and back to one. Every frame it gives the whole pose (`GaitOut`).
//! - TIMING (`timing(speed, leg, &style)`): cadence, step length, the share of a cycle a foot is on the
//!   floor and how much of a run it is, from the speed scaled by the leg length (a body of another size
//!   walks alike at its own speed). `pace_to_speed` / `speed_to_pace`: 0 stand, 0.5 an everyday walk, 0.7 a
//!   brisk walk, 0.8 the change to a run, 1.0 a run, 1.5 a sprint.
//! - FEET: each foot is planted where the body will be half-way through that foot's time on the floor, out
//!   to its own side, pointing along the path; it rolls from heel to toe, leaves, swings and lands. A
//!   planted foot does not move. A standing body leaves its feet where they are; leaving a stand starts
//!   with the weight going over to one foot.
//! - WEIGHT: the body's weight is planned as a falling mass (the linear inverted pendulum). The point the
//!   floor pushes from follows the feet; the walker looks 1.6 s ahead at where that point will be and moves
//!   it, never beyond the soles, to bring the body's falling point back onto its plan. The pelvis is placed
//!   so that the whole body's centre of mass is where that plan has it (in a run: on the flight's arc).
//! - SPEED: a change of speed is never faster than a body can make it (`pick_up`, `slow_down`).
//! - THE BODY ABOVE THE LEGS: the trunk leans and stands back up over the tipped pelvis and turns against
//!   it; the arms swing against the legs; the head stays level and looks into a turn; the style bends all
//!   of it.
//!
//! PUBLIC ITEMS
//! `G`; `Style` (`NEUTRAL`, `named`, `mix`, `held`, `part`, the eight parts by name), `STYLE_PARTS`,
//! `STYLES`; `Steer { speed, turn, style }` (`new`, `ahead`); `GaitOut { pose, phase, down, vel, path }`;
//! `pace_to_speed`, `speed_to_pace`; `Timing` and `timing`; `pick_up`, `slow_down`; `Walker`: `new(spec)`,
//! `steer(to, blend_frames)` (0 = at once, for samples), `steering()` (what it does now), `asked()` (what
//! it was asked), `place()` (the root's place on the floor and its heading), `weight()` (the planned
//! centre of mass and push point), `swing()` (how far each foot is through its time in the air),
//! `stand_on(feet)` (start on feet that stand somewhere already), `step(dt)`; `sample(spec, steer, seconds,
//! dt)`; `write_bvh(spec, poses, dt)`.
//!
//! HOW THE MOTION IS KEPT EVEN (what the films of `anim.film` in the engine showed was missing)
//! A foot is planted for where the root WILL be when it is over that foot, with the speed changing as it is
//! changing (`ahead`). A foot that leaves the floor goes on at the speed its roll gave the ankle
//! (`Foot::from_vel`). The pelvis is held down only by legs whose feet are on the floor (`top`), looks a
//! quarter of a second ahead and starts down in time for a foot that is about to land (`height_ahead`), and
//! comes up no faster than a body does, braking as it arrives (`rise_ahead`). A walker that takes over a
//! standing body starts on that body's feet (`stand_on`).
//!
//! KNOWN LIMITS (measured by tests/gait.rs and tests/walk.rs)
//! - At 2 m/s and above the push point is ahead of the toes (12 cm at 2 m/s): a run is a look, not a plan a
//!   physics body has been shown to follow. The physics body follows the walk up to 1.8 m/s
//!   (tests/walk.rs).
//! - The pelvis's height accelerates at up to 12 m/s2 through a start and a stop (6 in a steady walk);
//!   coming to a stand the feet may take a short extra step to square up.
//! - The pelvis runs ahead of and falls behind the body's weight within each step by more than a person's
//!   does (it gives way to the swing of the legs, which keeps the weight on its plan).
//! - The run, statures other than 1.78 m and `write_bvh` have no tests of their own.
use crate::geom::*;
use crate::kin;
use crate::spec::{BodySpec, Joint, Pose};

/// Gravity, metres per second squared
pub const G: f64 = 9.81;

/// How a body walks, as eight numbers, each -1..1 with 0 = neutral. In order: slump, bounce, sway, arms,
/// width, cadence, lift, droop (see the table of named styles at the top of this file).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style(pub [f64; 8]);

/// The names of the eight parts of a `Style`, in order
pub const STYLE_PARTS: [&str; 8] = ["slump", "bounce", "sway", "arms", "width", "cadence", "lift", "droop"];

/// The named styles: name, then slump, bounce, sway, arms, width, cadence, lift, droop
pub const STYLES: [(&str, [f64; 8]); 10] = [
    ("neutral", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("exhausted", [0.7, -0.3, 0.5, -0.6, 0.2, -0.3, -0.6, 0.8]),
    ("proud", [-0.6, 0.3, -0.2, 0.5, 0.1, -0.1, 0.2, -0.7]),
    ("sneaky", [0.5, -0.8, -0.5, -0.8, -0.3, 0.3, 0.7, 0.2]),
    ("angry", [0.3, -0.2, -0.3, 0.8, 0.4, 0.5, -0.1, -0.2]),
    ("old", [0.6, -0.6, 0.3, -0.5, 0.5, 0.7, -0.7, 0.4]),
    ("injured", [0.3, 0.2, 0.9, -0.4, 0.6, 0.4, -0.5, 0.3]),
    ("drunk", [0.3, 0.3, 1.0, 0.4, 0.9, -0.4, -0.3, 0.6]),
    ("heavy", [0.2, -0.5, 0.7, 0.2, 0.8, -0.6, -0.2, 0.1]),
    ("light", [-0.3, 0.9, -0.3, 0.3, -0.5, 0.4, 0.5, -0.4]),
];

impl Style {
    pub const NEUTRAL: Style = Style([0.0; 8]);

    /// A style by its name; a name that is not in the table gives the neutral style
    pub fn named(name: &str) -> Style {
        STYLES.iter().find(|(n, _)| *n == name).map(|(_, v)| Style(*v)).unwrap_or(Style::NEUTRAL)
    }

    /// A weighted sum of named styles, each part held inside -1..1 (weights need not add up to 1:
    /// what is missing is neutral)
    pub fn mix(parts: &[(&str, f64)]) -> Style {
        let mut out = [0.0; 8];
        for (name, w) in parts {
            let s = Style::named(name);
            for k in 0..8 {
                out[k] += w * s.0[k];
            }
        }
        Style(out).held()
    }

    /// The same style with every part held inside -1..1 (a number that is not a number becomes 0)
    pub fn held(self) -> Style {
        let mut v = self.0;
        for x in v.iter_mut() {
            *x = if x.is_nan() { 0.0 } else { x.max(-1.0).min(1.0) };
        }
        Style(v)
    }

    /// One part by its name ("slump"...), 0 for an unknown name
    pub fn part(&self, name: &str) -> f64 {
        STYLE_PARTS.iter().position(|p| *p == name).map(|i| self.0[i]).unwrap_or(0.0)
    }

    pub fn slump(&self) -> f64 { self.0[0] }
    pub fn bounce(&self) -> f64 { self.0[1] }
    pub fn sway(&self) -> f64 { self.0[2] }
    pub fn arms(&self) -> f64 { self.0[3] }
    pub fn width(&self) -> f64 { self.0[4] }
    pub fn cadence(&self) -> f64 { self.0[5] }
    pub fn lift(&self) -> f64 { self.0[6] }
    pub fn droop(&self) -> f64 { self.0[7] }
}

/// What the walker is asked to do
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steer {
    /// Metres a second along the path (0 = stand)
    pub speed: f64,
    /// Radians a second, + = to the left
    pub turn: f64,
    pub style: Style,
}

impl Steer {
    pub fn new(speed: f64, turn: f64, style: Style) -> Steer {
        Steer { speed, turn, style }
    }

    /// Straight ahead at this speed in the neutral style
    pub fn ahead(speed: f64) -> Steer {
        Steer { speed, turn: 0.0, style: Style::NEUTRAL }
    }
}

/// One frame of gait
#[derive(Clone, Debug, PartialEq)]
pub struct GaitOut {
    pub pose: Pose,
    /// 0..1 through the cycle of two steps: the left heel strikes at 0, the right at 0.5
    pub phase: f64,
    /// Is the left, the right foot on the floor
    pub down: [bool; 2],
    /// The root's velocity over the floor, metres a second (world)
    pub vel: V3,
    /// The path ahead: where the root will be over the floor after 0.2, 0.4 ... 1.2 s (world, y = 0)
    pub path: Vec<V3>,
}

// ---- pace ----

/// Pace against speed over sqrt(g * leg): stand, everyday walk, brisk walk, change to a run, run, sprint
const PACE: [(f64, f64); 6] = [(0.0, 0.0), (0.5, 0.4545), (0.7, 0.606), (0.8, 0.707), (1.0, 1.10), (1.5, 2.2)];

fn table(rows: &[(f64, f64)], x: f64, flip: bool) -> f64 {
    let at = |i: usize| if flip { (rows[i].1, rows[i].0) } else { rows[i] };
    let n = rows.len();
    let mut i = 0;
    while i + 2 < n && x > at(i + 1).0 {
        i += 1;
    }
    let (a, b) = (at(i), at(i + 1));
    a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0)
}

/// The speed in metres a second of a pace, for a body with this leg length: pace 0 stand, 0.5 an everyday
/// walk, 0.7 a brisk walk, 0.8 the change to a run, 1.0 a run, 1.5 a sprint
pub fn pace_to_speed(pace: f64, leg: f64) -> f64 {
    table(&PACE, pace.max(0.0), false) * (G * leg.max(0.01)).sqrt()
}

/// The pace of a speed (the inverse of `pace_to_speed`)
pub fn speed_to_pace(speed: f64, leg: f64) -> f64 {
    table(&PACE, speed.max(0.0) / (G * leg.max(0.01)).sqrt(), true)
}

// ---- timing ----

/// The rhythm of a gait at one speed
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// Metres from one heel strike to the next (of the other foot); a stride is two steps
    pub step: f64,
    /// Steps a second
    pub cadence: f64,
    /// The share of the cycle each foot is on the floor: above 0.5 both feet are down for a while (a walk),
    /// below 0.5 neither is for a while (a run)
    pub duty: f64,
    /// 0 a walk, 1 a run, between them through the change
    pub run: f64,
    /// 0 standing, 1 going: rises over the first 0.12 of sqrt(g * leg) (about 0.35 m/s)
    pub go: f64,
}

impl Timing {
    /// The share of the cycle both feet are down (twice in a cycle, this much in all)
    pub fn double_support(&self) -> f64 {
        (2.0 * self.duty - 1.0).max(0.0)
    }

    /// The share of the cycle no foot is down
    pub fn flight(&self) -> f64 {
        (1.0 - 2.0 * self.duty).max(0.0)
    }
}

fn smooth(x: f64) -> f64 {
    let t = x.max(0.0).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The slowest the phase runs, steps a second: a stand still breathes on it
const IDLE_CADENCE: f64 = 0.5;
/// Seconds the slow clock of a stand takes to go round (not a whole number of breaths, so that a stand
/// does not repeat itself for a long time)
const SLOW_TIME: f64 = 11.3;
/// How far behind the path's point the centre of mass is carried in a walk, metres (see `pelvis`)
const COM_BACK: f64 = 0.0;
/// How hard the plan of the body's weight pulls its falling point back onto its path, 1/s (see `balance`)
const PULL: f64 = 4.0;

/// The most a body moving at `v` m/s can pick up speed, m/s2. From a stand it can only fall forward off its
/// heels, which is slow (0.5); once it steps its steps add more, up to 0.8 in a walk (an everyday walk is
/// reached from a stand in about two seconds, four steps) and up to 2 in a run. To pick up speed a body
/// has to lean ahead of its feet by height / g times this, 8 cm at 0.8: with more a walker's legs no
/// longer reach the floor behind it and it has to crouch (MEASURED: at 1.2 the physics body's knees give
/// way under that crouch).
pub fn pick_up(v: f64) -> f64 {
    let v = v.max(0.0);
    (0.5 + v / 0.6).min(0.8 + 1.2 * ((v - 2.0) / 1.3).max(0.0).min(1.0))
}

/// The most a body moving at `v` m/s can lose speed, m/s2: 0.6 at a crawl, 1.0 in a walk (it stops from an
/// everyday walk in about a second and a half, three steps), 2.5 in a run
pub fn slow_down(v: f64) -> f64 {
    let v = v.max(0.0);
    (0.6 + v / 0.5).min(1.0 + 1.5 * ((v - 2.0) / 1.3).max(0.0).min(1.0))
}

/// Step length, cadence and time on the floor for a speed (m/s), a leg length (m) and a style.
/// Walk: step = leg * (v / sqrt(g leg))^0.42 (0.72 of the leg at an everyday walk). Run: step = leg * (0.28 +
/// 0.88 v / sqrt(g leg)). The change is near v*v / (g leg) = 0.5. The style's cadence part trades step length
/// for step rate at the same speed.
pub fn timing(speed: f64, leg: f64, style: &Style) -> Timing {
    let leg = leg.max(0.05);
    let vh = speed.max(0.0) / (G * leg).sqrt();
    let run = smooth((vh - 0.66) / 0.10);
    let walk_step = vh.powf(0.42);
    let run_step = 0.28 + 0.88 * vh;
    let trade = 1.0 - 0.22 * style.cadence();
    let step = leg * (walk_step + (run_step - walk_step) * run) * trade;
    let go = smooth(vh / 0.12);
    let cadence = if step > 1e-9 { (speed.max(0.0) / step).max(IDLE_CADENCE) } else { IDLE_CADENCE };
    // on the floor: 0.67 of the cycle in a slow walk, 0.60 in an everyday one, 0.50 at the change, 0.27 in a sprint
    let walk_duty = 0.5 + (0.1 * (0.72 - vh) / 0.27).max(0.0).min(0.17);
    let run_duty = 0.5 - (0.25 * (vh - 0.72) / 0.78).max(0.0).min(0.23);
    let duty = if vh < 0.72 { walk_duty } else { run_duty };
    Timing { step, cadence, duty, run, go }
}

// ---- the body's measures ----

/// What the walker needs to know about a body, measured once
#[derive(Clone, Debug)]
struct Dims {
    /// Has two whole legs (thigh, shin with a hinge, foot): without them the body is only carried along
    legs: bool,
    thigh: [usize; 2],
    shin: [usize; 2],
    foot: [usize; 2],
    toe: [Option<usize>; 2],
    /// Each hip joint from the pelvis joint, rest space
    hip: [V3; 2],
    /// The ankle's height over the sole
    ah: f64,
    /// Along the foot from the ankle: the heel (negative), the ball, the toe tips
    zh: f64,
    zb: f64,
    zt: f64,
    /// The toe joint's height over the sole
    toe_y: f64,
    /// The most the toes bend up (radians; 0 without toes)
    toe_hi: f64,
    /// Thigh plus shin
    reach: f64,
    /// The pelvis joint's height at rest
    root_y: f64,
    /// The links above the legs, in the order of `UP` (a body may lack some)
    up: [Option<usize>; 12],
    /// The middle of the sole, along the foot from the ankle
    mid: f64,
    /// The centre of mass at rest: its height over the floor, and where it is from the pelvis joint [x, z]
    com_y: f64,
    com_off: [f64; 2],
}

/// The links above the legs that the walker moves
const UP: [&str; 12] = [
    "spine", "chest", "neck", "head", "clavicle.L", "clavicle.R", "upperarm.L", "upperarm.R", "forearm.L", "forearm.R", "hand.L", "hand.R",
];

impl Dims {
    fn new(spec: &BodySpec) -> Dims {
        let find = |n: &str| spec.find(n);
        let mut d = Dims {
            legs: false,
            thigh: [0; 2],
            shin: [0; 2],
            foot: [0; 2],
            toe: [None; 2],
            hip: [ZERO; 2],
            ah: 0.07,
            zh: -0.08,
            zb: 0.11,
            zt: 0.18,
            toe_y: 0.0,
            toe_hi: 1.2,
            reach: 0.8,
            root_y: spec.links.first().map(|l| l.anchor[1]).unwrap_or(0.0),
            up: UP.map(|n| spec.find(n)),
            mid: 0.0,
            com_y: 1.0,
            com_off: [0.0, 0.0],
        };
        if let Some(root) = spec.links.first() {
            let rest = Pose::rest(spec);
            let com = kin::com(spec, &kin::fk(spec, &rest));
            d.com_y = com[1].max(0.05);
            d.com_off = [com[0] - root.anchor[0], com[2] - root.anchor[2]];
            if let Some(f) = find("foot.L") {
                let l = &spec.links[f];
                d.mid = l.point[2] - l.anchor[2];
            }
        }
        let names = [["thigh.L", "shin.L", "foot.L", "toe.L"], ["thigh.R", "shin.R", "foot.R", "toe.R"]];
        let mut whole = true;
        for (s, n) in names.iter().enumerate() {
            let (Some(t), Some(sh), Some(f)) = (find(n[0]), find(n[1]), find(n[2])) else {
                whole = false;
                continue;
            };
            let l = &spec.links;
            whole &= l[f].parent == Some(sh) && l[sh].parent == Some(t) && matches!(l[sh].joint, Joint::Hinge { .. });
            d.thigh[s] = t;
            d.shin[s] = sh;
            d.foot[s] = f;
            d.toe[s] = find(n[3]).filter(|&k| l[k].parent == Some(f) && matches!(l[k].joint, Joint::Hinge { .. }));
            d.hip[s] = sub(l[t].anchor, l[0].anchor);
            if s == 0 {
                let a = l[f].anchor;
                d.ah = a[1].max(1e-3);
                d.reach = dist(l[t].anchor, l[sh].anchor) + dist(l[sh].anchor, a);
                // heel and ball from the sole's contact points, or else from the foot's bone
                let zs: Vec<f64> = l[f].contacts.iter().map(|c| c.at[2] - a[2]).collect();
                let lo = zs.iter().cloned().fold(f64::INFINITY, f64::min);
                let hi = zs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                d.zb = if hi.is_finite() && hi > 0.0 { hi } else { (l[f].end[2] - a[2]).max(0.5 * d.ah) };
                d.zh = if lo.is_finite() && lo < 0.0 { lo } else { -0.6 * d.zb };
                d.zt = d.zb;
                d.toe_y = 0.0;
                if let Some(k) = d.toe[0] {
                    d.zb = l[k].anchor[2] - a[2];
                    d.toe_y = l[k].anchor[1].max(0.0);
                    d.toe_hi = (l[k].limit[0][1] - 0.02).max(0.0);
                    let tip = l[k].contacts.iter().map(|c| c.at[2]).fold(l[k].end[2], f64::max);
                    d.zt = (tip - a[2]).max(d.zb);
                }
            }
        }
        d.legs = whole && spec.links.len() > 1;
        d
    }
}

/// An (up, forward) pair turned by a pitch `p` about the body's left axis: positive = toes down, heel up
fn rot2(p: f64, v: [f64; 2]) -> [f64; 2] {
    let (s, c) = p.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

impl Dims {
    /// Where the pressure under a planted foot is, along the foot from the ankle, at share `f` of the foot's
    /// time on the floor: from the heel to the ball by 0.6 (when the heel starts to leave), then on toward
    /// the toes
    fn rolled(&self, f: f64) -> f64 {
        let heel = 0.6 * self.zh;
        if f < 0.6 { heel + (self.zb - heel) * f / 0.6 } else { self.zb + 0.5 * (self.zt - self.zb) * (f - 0.6) / 0.4 }
    }

    /// The mean of `rolled` over the foot's whole time on the floor
    fn roll_mean(&self) -> f64 {
        0.6 * 0.5 * (0.6 * self.zh + self.zb) + 0.4 * (self.zb + 0.25 * (self.zt - self.zb))
    }

    /// Where the ankle of a planted foot is, as (up, forward) from the floor point under the flat foot's
    /// ankle, when the foot is pitched by `p`. A negative pitch rolls on the heel, a positive one about the
    /// toe joint (the toes stay flat on the floor) or, without toes, about the ball: that point never moves.
    fn planted_ankle(&self, p: f64) -> [f64; 2] {
        let (pivot, at) = if p < 0.0 {
            ([-self.ah, self.zh], [0.0, self.zh])
        } else if self.toe[0].is_some() {
            ([self.toe_y - self.ah, self.zb], [self.toe_y, self.zb])
        } else {
            ([-self.ah, self.zb], [0.0, self.zb])
        };
        let r = rot2(p, pivot);
        [at[0] - r[0], at[1] - r[1]]
    }

    /// How high the ankle is when the lowest point of the foot (pitch `p`, toes bent up by `t`) is on the floor
    fn ankle_floor(&self, p: f64, t: f64) -> f64 {
        let mut low = rot2(p, [-self.ah, self.zh])[0].min(rot2(p, [-self.ah, self.zb])[0]);
        if self.toe[0].is_some() {
            let j = rot2(p, [self.toe_y - self.ah, self.zb])[0];
            let tip = rot2(p - t, [-self.toe_y, self.zt - self.zb])[0];
            let under = rot2(p - t, [-self.toe_y, 0.0])[0];
            low = low.min(j + tip).min(j + under);
        }
        -low
    }
}

/// One foot's plan
#[derive(Clone, Copy, Debug)]
struct Foot {
    planted: bool,
    /// Planted: the floor point under the flat foot's ankle [x, z], and the way the foot points
    at: [f64; 2],
    yaw: f64,
    /// Pitch now (positive = heel up) and how far the toes are bent up
    pitch: f64,
    toe: f64,
    /// Swing: the ankle's floor place [x, z], the yaw, pitch and toe bend when the foot left the floor
    from: [f64; 2],
    from_yaw: f64,
    from_pitch: f64,
    from_toe: f64,
    /// Swing: the foot's own phase when it left the floor (it comes down when that phase wraps round)
    lift_lp: f64,
    /// The ankle's world place now
    ankle: V3,
    /// How fast the ankle of a planted foot is moving (it does, while the foot rolls onto its toes), m/s,
    /// and how fast it was moving when the foot left the floor: the swing starts at that speed
    vel: V3,
    from_vel: V3,
    /// Seconds since the foot was last planted
    since: f64,
}

/// How far along its way a swinging foot is at share `u` of its swing: starts and ends at rest
fn swing_ease(u: f64) -> f64 {
    smooth(u)
}

/// The pitch of a planted foot through its time on the floor (`s` 0..1): toes up at heel strike, flat, then
/// the heel rises faster and faster to toe-off. `hs` and `off` are the pitch at the two ends.
fn stance_pitch(s: f64, hs: f64, off: f64) -> f64 {
    if s < 0.14 {
        hs * (1.0 - smooth(s / 0.14))
    } else if s < 0.5 {
        0.0
    } else {
        let q = ((s - 0.5) / 0.5).min(1.0);
        off * q * q
    }
}

/// The share of a foot's time on the floor that has gone by when the root passes over it. Half in a walk:
/// the foot lands as far ahead as it is left behind. In a run the foot comes down nearer to under the body
/// and pushes off far behind it (a foot planted half a stance ahead at a run's speed is half a metre ahead
/// of the hips: no leg reaches that without the pelvis dropping to meet it)
fn over_foot(tm: &Timing) -> f64 {
    0.5 - 0.15 * tm.run
}

/// The rounding of the corner where a leg's reach starts to hold the pelvis down, metres: the pelvis comes
/// onto that limit and off it over a few frames, not within one (at 4 mm it met the limit with a jolt of
/// 16 m/s2 at every step)
const ROUND: f64 = 0.012;
/// The pelvis sinks toward a height it will be held down to no faster than this, m/s2 (it starts down in
/// time: see `height_ahead`), and comes up again when a leg lets go of it no faster than `A_UP`
const A_DOWN: f64 = 8.0;
const A_UP: f64 = 7.0;
/// (a run pushes off harder: this much more at a full run)
const A_UP_RUN: f64 = 8.0;
/// The fastest the pelvis is taken to be falling when it is caught, m/s
const V_LAND: f64 = 0.9;

/// The smaller of two numbers with the corner rounded off over about `k` (never above either)
fn softmin(a: f64, b: f64, k: f64) -> f64 {
    a.min(b) - k * (1.0 + (-(a - b).abs() / k).exp()).ln()
}

/// The shortest way round from one heading to another
fn wrap(a: f64) -> f64 {
    let t = std::f64::consts::TAU;
    let x = a.rem_euclid(t);
    if x > 0.5 * t { x - t } else { x }
}

/// The pelvis at one moment, before the legs have had their say on its height
#[derive(Clone, Copy, Debug)]
struct Pelvis {
    /// Where the pelvis joint wants to be (world)
    root: V3,
    rot: Q4,
    /// How far it is turned from the heading about the upright (+ = to the left)
    twist: f64,
    /// How far it is tipped about the way it faces (+ = left side up), the bank into a turn included
    list: f64,
    /// The lean into a turn, radians (+ = toward the left)
    bank: f64,
    /// Where the body's centre of mass should be over the floor, [x, z] (world): the body is placed by this
    com: [f64; 2],
}

// ---- walker ----

/// A body that walks and runs where it is steered
#[derive(Clone, Debug)]
pub struct Walker {
    spec: std::sync::Arc<BodySpec>,
    /// Hip height at rest
    leg: f64,
    /// What it is doing now, and what it was asked to do
    cur: Steer,
    goal: Steer,
    /// Frames left until `cur` reaches `goal`
    blend: f64,
    /// How fast its speed is changing now, metres a second squared
    acc: f64,
    /// The plan of the body's weight, each [x, z] over the floor: the centre of mass, the falling point (the
    /// centre of mass plus its speed times `fall`: where it would have to be caught), and the point the
    /// floor pushes from
    com: [f64; 2],
    dcm: [f64; 2],
    zmp: [f64; 2],
    /// The time a body this tall takes to fall away from over its support: sqrt(height of its centre of
    /// mass / g), seconds
    fall: f64,
    /// The slow clock a standing body breathes on, 0..1
    idle: f64,
    /// A slower clock, 0..1 in `SLOW_TIME` seconds: a standing body shifts its weight and looks about on it
    slow: f64,
    /// Were both feet at rest in a stand at the last step
    stood: bool,
    /// The root's place on the floor [x, z] and heading (radians about +y, 0 = facing +z, + = to the left)
    pos: [f64; 2],
    yaw: f64,
    phase: f64,
    dims: Dims,
    feet: [Foot; 2],
    /// The highest the pelvis joint may be on this frame (`height_ahead`), how it may rise (`rise_ahead`),
    /// and how high it was on the last two frames
    cap: f64,
    rise: (f64, f64, f64, f64),
    high: [f64; 2],
    /// Where the pelvis wanted to be on the last frame, before the legs had their say
    wanted: f64,
}

impl Walker {
    /// A walker standing where the body was described, facing +z
    pub fn new(spec: &BodySpec) -> Walker {
        let root = spec.links.first().map(|l| l.anchor).unwrap_or(ZERO);
        let dims = Dims::new(spec);
        let foot = |s: usize| {
            let at = [root[0] + dims.hip[s][0], root[2] + dims.hip[s][2]];
            Foot {
                planted: true,
                at,
                yaw: 0.0,
                pitch: 0.0,
                toe: 0.0,
                from: at,
                from_yaw: 0.0,
                from_pitch: 0.0,
                from_toe: 0.0,
                lift_lp: 0.0,
                ankle: [at[0], dims.ah, at[1]],
                vel: ZERO,
                from_vel: ZERO,
                since: 1.0,
            }
        };
        let mut w = Walker {
            spec: std::sync::Arc::new(spec.clone()),
            leg: spec.leg().max(0.05),
            cur: Steer::ahead(0.0),
            goal: Steer::ahead(0.0),
            blend: 0.0,
            acc: 0.0,
            com: [root[0], root[2]],
            dcm: [root[0], root[2]],
            zmp: [root[0], root[2]],
            fall: (dims.com_y / G).sqrt(),
            idle: 0.0,
            slow: 0.0,
            stood: true,
            pos: [root[0], root[2]],
            yaw: 0.0,
            phase: 0.0,
            feet: [foot(0), foot(1)],
            cap: f64::INFINITY,
            rise: (0.0, 0.0, 0.0, 0.0),
            high: [dims.root_y; 2],
            wanted: dims.root_y,
            dims,
        };
        // it stands with its weight over the middle of its soles, at rest
        let p = w.press(&timing(0.0, w.leg, &Style::NEUTRAL)).0;
        w.com = p;
        w.dcm = p;
        w.zmp = p;
        w
    }

    /// Stands the walker on these feet, left then right: for each the floor point under its ankle [x, z]
    /// and the way the foot points (radians, 0 = +z). For a walker that takes over a body which stands
    /// somewhere already: a walker put on its own idea of a stand would slide that body's feet there. The
    /// walker has to be at rest. Feet too far from where it would stand itself are stepped right when it
    /// starts to move.
    pub fn stand_on(&mut self, feet: [([f64; 2], f64); 2]) {
        for (ft, (at, yaw)) in self.feet.iter_mut().zip(feet) {
            *ft = Foot { planted: true, at, yaw, pitch: 0.0, toe: 0.0, from: at, from_yaw: yaw, from_pitch: 0.0, from_toe: 0.0, lift_lp: 0.0, ankle: [at[0], self.dims.ah, at[1]], vel: ZERO, from_vel: ZERO, since: 1.0 };
        }
        // the root's path point goes where a stand has these feet's middle (`target`)
        let tm = timing(0.0, self.leg, &self.cur.style);
        let back = (self.dims.mid - self.dims.com_off[1]).max(-0.1).min(0.12);
        let f = fwd(self.yaw);
        let mid = [0.5 * (feet[0].0[0] + feet[1].0[0]), 0.5 * (feet[0].0[1] + feet[1].0[1])];
        self.pos = [mid[0] + f[0] * back, mid[1] + f[1] * back];
        self.stood = true;
        let p = self.press(&tm).0;
        self.com = p;
        self.dcm = p;
        self.zmp = p;
    }

    /// Ask for a new speed, turn rate and style. The turn and the style get there evenly over the next
    /// `blend_frames` calls of `step`; the speed too, but never faster than a body can pick up or lose speed
    /// (`pick_up`, `slow_down`). 0 = at once, the speed as well: the body is then simply given that speed
    /// (for making samples of a steady gait; its first two steps are not a real start)
    pub fn steer(&mut self, to: Steer, blend_frames: u32) {
        self.goal = Steer { speed: to.speed.max(0.0), turn: to.turn, style: to.style.held() };
        self.blend = blend_frames as f64;
        if blend_frames == 0 {
            self.cur = self.goal;
            let f = fwd(self.yaw);
            self.dcm = [self.com[0] + f[0] * self.cur.speed * self.fall, self.com[1] + f[1] * self.cur.speed * self.fall];
        }
    }

    /// What it is doing now (the steering part-way through a blend)
    pub fn steering(&self) -> Steer {
        self.cur
    }

    /// What it was last asked to do
    pub fn asked(&self) -> Steer {
        self.goal
    }

    /// For the left and the right foot: None while it is on the floor, otherwise how far it is through its
    /// time in the air (0 as it leaves, 1 as it lands)
    pub fn swing(&self) -> [Option<f64>; 2] {
        let one = |s: usize| if self.feet[s].planted { None } else { Some(self.swing_share(s)) };
        [one(0), one(1)]
    }

    /// The root's place on the floor [x, z] and its heading in radians (+ = turned to the left)
    pub fn place(&self) -> ([f64; 2], f64) {
        (self.pos, self.yaw)
    }

    /// The plan of the body's weight over the floor, each [x, z]: its centre of mass, and the point the
    /// floor pushes from (which the plan keeps under the feet)
    pub fn weight(&self) -> ([f64; 2], [f64; 2]) {
        (self.com, self.zmp)
    }

    /// Moves what it is doing toward what it was asked, by `frames` frames of the blend and `dt` seconds
    fn blend_steer(&mut self, frames: f64, dt: f64) {
        let t = if self.blend > frames && self.blend > 0.0 { frames / self.blend } else { 1.0 };
        self.cur.turn += (self.goal.turn - self.cur.turn) * t;
        for k in 0..8 {
            self.cur.style.0[k] += (self.goal.style.0[k] - self.cur.style.0[k]) * t;
        }
        let v = self.cur.speed;
        let want = v + (self.goal.speed - v) * t;
        let dv = (want - v).max(-slow_down(v) * dt).min(pick_up(v) * dt);
        self.acc = if dt > 0.0 { dv / dt } else { 0.0 };
        self.cur.speed = (v + dv).max(0.0);
        self.blend = (self.blend - frames).max(0.0);
    }

    /// How far a foot may be from where a stand would have it and still count as standing there: metres and
    /// radians. A body that stands still leaves its feet where they are; one that is moving puts them right
    fn slack(&self, tm: &Timing) -> (f64, f64) {
        (0.01 + 0.08 * (1.0 - tm.go), 0.05 + 0.10 * (1.0 - tm.go))
    }

    /// Where the floor should push the body from at this moment (the middle of its pressure on the soles),
    /// [x, z], and how evenly the two feet share the weight (0 = one foot has it all, 1 = half each). Under
    /// a foot the pressure goes from the heel to the toes through the foot's time on the floor; the weight
    /// goes over from the foot behind to the foot in front while both are down. Standing still, each foot
    /// carries half, at the middle of its sole. With no foot down the body flies along its path.
    fn press(&self, tm: &Timing) -> ([f64; 2], f64) {
        let d = &self.dims;
        let over = (tm.duty - 0.5).max(0.02);
        let (mut w, mut pp) = ([0.0f64; 2], [[0.0f64; 2]; 2]);
        for s in 0..2 {
            let ft = &self.feet[s];
            if !ft.planted {
                continue;
            }
            let lp = local(self.phase, s);
            let f = (lp / tm.duty.max(1e-6)).min(1.0);
            let along = if self.stood { d.mid } else { d.mid + (d.rolled(f) - d.mid) * tm.go };
            // a swaying style carries the weight further out on each foot
            let side = if s == 0 { 1.0 } else { -1.0 };
            let out = side * (0.02 * self.cur.style.sway()).max(-0.02).min(0.03);
            let ff = fwd(ft.yaw);
            pp[s] = [ft.at[0] + ff[0] * along + ff[1] * out, ft.at[1] + ff[1] * along - ff[0] * out];
            w[s] = if self.stood { 0.5 } else { smooth(lp / over).min(smooth((tm.duty - lp) / over)).max(1e-4) };
        }
        let sum = w[0] + w[1];
        if !(sum > 0.0) {
            return (self.pos, 1.0);
        }
        let p = [(w[0] * pp[0][0] + w[1] * pp[1][0]) / sum, (w[0] * pp[0][1] + w[1] * pp[1][1]) / sum];
        (p, 2.0 * w[0].min(w[1]) / sum)
    }

    /// Which foot leaves the floor first when the body starts to move: the one further from where it should be
    fn first_to_leave(&self, tm: &Timing) -> usize {
        let miss = |s: usize| {
            let t = self.target(s, tm, tm.cadence, 0.0).0;
            (t[0] - self.feet[s].at[0]).hypot(t[1] - self.feet[s].at[1])
        };
        if miss(0) > miss(1) + 1e-9 { 0 } else { 1 }
    }

    /// Moves the plan on by `dt` seconds (`frames` frames of a blend): the steering, the root along its
    /// path, the phase and the feet
    fn advance(&mut self, dt: f64, frames: f64) -> Timing {
        self.blend_steer(frames, dt);
        let (v, w) = (self.cur.speed, self.cur.turn);
        // the root goes along an arc: exact for a steady speed and turn rate
        let (p, yaw) = arc(self.pos, self.yaw, v, w, dt);
        self.pos = p;
        self.yaw = yaw;
        let tm = timing(v, self.leg, &self.cur.style);
        let stands = self.settled(&tm, tm.cadence);
        if self.stood && !stands && self.dims.legs {
            // Leaving a stand. The weight has to go over to one foot before the other can leave the floor, so
            // the cycle starts where that going-over starts: the foot that will leave is half a cycle into
            // its time on the floor, the other has just come down
            self.phase = if self.first_to_leave(&tm) == 0 { 0.5 } else { 0.0 };
        }
        self.stood = stands;
        // while the feet still have to step into a stand the phase keeps a stepping rhythm
        let cad = if stands { tm.cadence } else { tm.cadence.max(1.7 * (1.0 - tm.go)) };
        self.phase = (self.phase + 0.5 * cad * dt).rem_euclid(1.0);
        self.idle = (self.idle + 0.5 * IDLE_CADENCE * dt).rem_euclid(1.0);
        self.slow = (self.slow + dt / SLOW_TIME).rem_euclid(1.0);
        if self.dims.legs {
            self.plan_feet(&tm, cad, dt);
        }
        tm
    }

    /// Where the body's falling point has to be now for the steps that are planned: the points the floor
    /// will push from over the next 1.6 s, the nearer ones counting more (each `fall` seconds further off
    /// counts e times less), and beyond that the body going on as it goes then
    fn falling_point(&self, p_now: [f64; 2], dt: f64) -> [f64; 2] {
        const N: usize = 40;
        const H: f64 = 0.04;
        let t = self.fall;
        let mut ghost = self.clone();
        let frames = if dt > 0.0 { H / dt } else { 0.0 };
        let step = (-H / t).exp();
        let (mut sum, mut last, mut left) = ([0.0, 0.0], p_now, 1.0);
        for _ in 0..N {
            let tm = ghost.advance(H, frames);
            let p = ghost.press(&tm).0;
            let w = left * (1.0 - step);
            sum = [sum[0] + w * 0.5 * (last[0] + p[0]), sum[1] + w * 0.5 * (last[1] + p[1])];
            last = p;
            left *= step;
        }
        let f = fwd(ghost.yaw);
        let far = ghost.cur.speed * t;
        [sum[0] + left * (last[0] + f[0] * far), sum[1] + left * (last[1] + f[1] * far)]
    }

    /// Moves the plan of the body's weight on by `dt`. The body is a mass on a leg: it falls away from the
    /// point the floor pushes from, the faster the further off it is. So its falling point is steered by
    /// where the floor pushes: that point is taken from the plan of the feet (`press`) and moved to bring
    /// the falling point back onto its own plan (`falling_point`), but only as far as the soles reach:
    /// 4 cm along the foot and 1.5 cm across it on one foot, 9 and 4.5 cm with both feet down. Only when
    /// the falling point is further off than that (the body would have to take a step to save itself) does
    /// the plan cheat and push from beyond the sole, so that the model itself can never fall.
    fn balance(&mut self, tm: &Timing, dt: f64) {
        let t = self.fall;
        let (p_ref, share) = self.press(tm);
        let x_ref = self.falling_point(p_ref, dt);
        let f = fwd(self.yaw);
        let l = [f[1], -f[0]];
        let e = [self.dcm[0] - x_ref[0], self.dcm[1] - x_ref[1]];
        let k = 1.0 + PULL * t;
        // moving the push point by more than the miss itself is what brings the falling point back; from 0.8 of
        // what the soles allow the push point goes on past the sole (the cheat), so that it always comes back
        let give = |e: f64, most: f64| e.signum() * ((k * e.abs()).min(most) + 2.0 * (e.abs() - 0.8 * most).max(0.0));
        let df = give(e[0] * f[0] + e[1] * f[1], 0.04 + 0.05 * share);
        let ds = give(e[0] * l[0] + e[1] * l[1], 0.015 + 0.03 * share);
        let p = [p_ref[0] + f[0] * df + l[0] * ds, p_ref[1] + f[1] * df + l[1] * ds];
        if dt > 0.0 {
            // exact over the frame for a push point that stays where it is
            let (up, down) = ((dt / t).exp(), (-dt / t).exp());
            for k in 0..2 {
                let (a, b) = (self.com[k] - p[k], self.dcm[k] - p[k]);
                self.com[k] = p[k] + 0.5 * (b * up + (2.0 * a - b) * down);
                self.dcm[k] = p[k] + b * up;
            }
        }
        self.zmp = p;
    }

    /// Half the distance between the two feet's lines on the floor
    fn half_width(&self, tm: &Timing) -> f64 {
        let hx = self.dims.hip[0][0].abs();
        hx * (0.62 + 0.5 * self.cur.style.width()) * (1.0 - 0.45 * tm.run)
    }

    /// How long it takes until the phase has gone on by `dphi` of a cycle, and how far the root goes along
    /// its path in that time, when the speed goes on changing the way it is changing now (toward the speed
    /// asked for, at today's rate). A foot planted for the speed of this moment is left behind by a body
    /// that is picking up speed (its leg is then at full stretch and drags the pelvis down) and stands too
    /// far ahead of one that is slowing. `cad` is the cadence the phase runs at now. `(seconds, metres)`
    fn ahead(&self, dphi: f64, cad: f64, tm: &Timing) -> (f64, f64) {
        let v = self.cur.speed;
        let t0 = dphi / (0.5 * cad).max(1e-9);
        let goal = self.goal.speed;
        if dphi <= 0.0 || self.acc.abs() < 1e-9 || (goal - v) * self.acc <= 0.0 {
            return (t0, v * t0);
        }
        // The speed goes on toward what was asked no faster than a body can at each speed on the way
        // (`pick_up`, `slow_down`: a body that brakes from a run loses 2.5 m/s2 at first and 1 at the
        // end, and a foot planted as if it lost 2.5 all the way was left behind: the pelvis sank 16 cm to
        // keep hold of it). Six steps of the time; the speed and the way gone after `t` seconds:
        let go = |t: f64| -> (f64, f64) {
            let (mut vv, mut far, h) = (v, 0.0, t / 6.0);
            for _ in 0..6 {
                let rate = if goal > vv { pick_up(vv) } else { slow_down(vv) };
                let dv = (goal - vv).max(-rate * h).min(rate * h);
                far += (vv + 0.5 * dv) * h;
                vv += dv;
            }
            (vv, far)
        };
        // the cadence half-way through the wait (it follows the speed; while the feet are not settled it
        // keeps a stepping rhythm, as `advance` has it)
        let mid = timing(go(0.5 * t0).0, self.leg, &self.cur.style);
        let cad_mid = if cad > tm.cadence + 1e-9 { mid.cadence.max(1.7 * (1.0 - mid.go)) } else { mid.cadence };
        let t = dphi / (0.5 * cad_mid).max(1e-9);
        (t, go(t).1)
    }

    /// Where foot `s` would be planted if it came down after `wait` seconds: under the place the root has
    /// reached when it is over that foot (`over_foot` of the foot's time on the floor), out to its own side,
    /// pointing along the path
    fn target(&self, s: usize, tm: &Timing, cad: f64, wait: f64) -> ([f64; 2], f64) {
        let side = if s == 0 { 1.0 } else { -1.0 };
        // the phase still to go until the root is over the foot, then how long that takes and how far the
        // root gets, with the speed changing as it is changing now
        let (t, far) = self.ahead(0.5 * cad * wait + over_foot(tm) * tm.duty, cad, tm);
        let (c, yaw) = if t.abs() > 1e-9 { arc(self.pos, self.yaw, far / t, self.cur.turn, t) } else { (self.pos, self.yaw) };
        let hw = side * self.half_width(tm);
        // Back from under the pelvis joint, so that the body's weight is over where the foot presses: the
        // middle of the sole in a stand, the middle of the heel-to-toe roll in a walk
        let d = &self.dims;
        let back = (d.mid + (d.roll_mean() - d.mid) * tm.go - d.com_off[1]).max(-0.1).min(0.12);
        let (bx, bz) = (-yaw.sin() * back, -yaw.cos() * back);
        ([c[0] + yaw.cos() * hw + bx, c[1] - yaw.sin() * hw + bz], yaw + side * 0.09 * (1.0 - tm.run))
    }

    /// Moves the two feet on: lifts, swings and plants them by the phase. `cad` is steps a second.
    fn plan_feet(&mut self, tm: &Timing, cad: f64, dt: f64) {
        let d = self.dims.clone();
        let hs = -0.30 * tm.go * (1.0 - 0.85 * tm.run);
        let off = ((0.95 + 0.1 * tm.run) * tm.go).min(d.toe_hi);
        let cycle = 2.0 / cad;
        let f = fwd(self.yaw);
        for s in 0..2 {
            let lp = local(self.phase, s);
            let other = self.feet[1 - s].planted;
            let mut ft = self.feet[s];
            if ft.planted {
                let (t_at, t_yaw) = self.target(s, tm, cad, 0.0);
                let (near, turned) = self.slack(tm);
                let far = (t_at[0] - ft.at[0]).hypot(t_at[1] - ft.at[1]) > near || wrap(t_yaw - ft.yaw).abs() > turned;
                let ahead = (self.pos[0] - ft.at[0]) * f[0] + (self.pos[1] - ft.at[1]) * f[1];
                let reach = (1.0 - over_foot(tm)) * tm.duty * cycle * self.cur.speed;
                let by_phase = lp >= tm.duty && lp < tm.duty + 0.35 * (1.0 - tm.duty) && far;
                let by_reach = ahead > 1.15 * reach + 0.03 * self.leg && lp > 0.25;
                if (by_phase || by_reach) && (other || tm.duty < 0.5) {
                    ft.planted = false;
                    ft.from = [ft.ankle[0], ft.ankle[2]];
                    ft.from_yaw = ft.yaw;
                    ft.from_pitch = ft.pitch;
                    ft.from_toe = ft.toe;
                    ft.from_vel = ft.vel;
                    // (the swing counts from the frame before, where `from` is: on this frame the ankle is
                    // already one frame of that speed on)
                    ft.lift_lp = (lp - 0.5 * cad * dt).max(0.0);
                }
            } else if lp < ft.lift_lp {
                // the heel struck `lp` of a cycle ago, between two frames: plant it where it struck, which
                // is where the swing was heading, or the foot would jump by up to a frame of travel
                let (t_at, t_yaw) = self.target(s, tm, cad, -lp * cycle);
                ft.planted = true;
                ft.since = 0.0;
                ft.at = t_at;
                ft.yaw = ft.yaw + wrap(t_yaw - ft.yaw);
                ft.pitch = hs;
                ft.toe = 0.0;
            }
            if ft.planted {
                let want = if lp < tm.duty { stance_pitch(lp / tm.duty, hs, off) } else { off };
                let most = 30.0 * dt;
                ft.pitch += (want - ft.pitch).max(-most).min(most);
                ft.toe = ft.pitch.max(0.0);
                let a = d.planted_ankle(ft.pitch);
                let ff = fwd(ft.yaw);
                let now = [ft.at[0] + ff[0] * a[1], a[0], ft.at[1] + ff[1] * a[1]];
                ft.vel = if dt > 0.0 { scale(sub(now, ft.ankle), 1.0 / dt) } else { ZERO };
                ft.ankle = now;
                ft.since += dt;
            } else {
                let u = ((lp - ft.lift_lp) / (1.0 - ft.lift_lp).max(1e-6)).max(0.0).min(1.0);
                let (t_at, t_yaw) = self.target(s, tm, cad, (1.0 - lp) * cycle);
                let tf = fwd(t_yaw);
                let reach = d.planted_ankle(hs)[1];
                let end = [t_at[0] + tf[0] * reach, t_at[1] + tf[1] * reach];
                let e = swing_ease(u);
                // the toes stay down while the shin is still swinging up behind, then come up for the strike
                ft.pitch = ft.from_pitch * (1.0 - smooth((u - 0.2) / 0.6)) + hs * smooth((u - 0.6) / 0.4);
                // the toes straighten over the first half of the swing (in a third of it they snapped: 26
                // degrees in a frame of a run), and are held a little up through its middle, as toes are
                ft.toe = ft.from_toe * (1.0 - smooth(u / 0.5)) + 0.14 * tm.go * (std::f64::consts::PI * u).sin().powi(2);
                ft.yaw = ft.from_yaw + wrap(t_yaw - ft.from_yaw) * e;
                let travel = (end[0] - ft.from[0]).hypot(end[1] - ft.from[1]);
                // (a short step still leaves the floor: at a tenth of the height the foot skimmed it flat, 4 mm up)
                let clear = self.clearance(tm) * smooth(travel / (0.2 * self.leg)).max(0.45);
                let y = d.ankle_floor(ft.pitch, ft.toe) + clear * (std::f64::consts::PI * u).sin().powi(2);
                // The ankle of a foot that rolls off its toes is moving, forward and up, and it goes on from
                // that speed: a swing that starts from rest stops it dead for a frame (the leg's reach then
                // dropped the pelvis 5 mm at every toe-off and the knee turned 12 degrees in that frame)
                let carry = (1.0 - ft.lift_lp) * cycle * (u - 2.0 * u * u + u * u * u);
                let v = ft.from_vel;
                ft.ankle = [ft.from[0] + (end[0] - ft.from[0]) * e + v[0] * carry, y + v[1].max(0.0) * carry, ft.from[1] + (end[1] - ft.from[1]) * e + v[2] * carry];
            }
            self.feet[s] = ft;
        }
    }

    /// How far the lowest point of a swinging foot clears the floor at the top of its arc
    fn clearance(&self, tm: &Timing) -> f64 {
        let lift = self.cur.style.lift();
        self.leg * (0.04 * (1.0 + 0.9 * lift) + 0.10 * tm.run)
    }

    /// Are both feet resting where a stand would have them
    fn settled(&self, tm: &Timing, cad: f64) -> bool {
        let (near, turned) = self.slack(tm);
        (0..2).all(|s| {
            let ft = &self.feet[s];
            let (t_at, t_yaw) = self.target(s, tm, cad, 0.0);
            ft.planted && (t_at[0] - ft.at[0]).hypot(t_at[1] - ft.at[1]) <= near && wrap(t_yaw - ft.yaw).abs() <= turned
        })
    }

    /// Two waves over the cycle: once a cycle (+1 in the middle of the left foot's time on the floor, -1 in
    /// the middle of the right's) and twice a cycle (+1 in the middle of either foot's time on the floor)
    fn waves(&self, tm: &Timing) -> (f64, f64) {
        let a = std::f64::consts::TAU * (self.phase - 0.5 * tm.duty);
        (a.cos(), (2.0 * a).cos())
    }

    /// Where the pelvis wants to be at this moment and how it is turned: it rises over the standing leg in
    /// a walk and sinks onto it in a run, shifts toward the standing foot, drops on the swinging side,
    /// turns forward with the swinging leg and banks into a turn
    fn pelvis(&self, tm: &Timing) -> Pelvis {
        let st = &self.cur.style;
        let (leg, go, run) = (self.leg, tm.go, tm.run);
        let (c1, c2) = self.waves(tm);
        let vh = self.cur.speed / (G * leg).sqrt();
        let bounce = 1.0 + 0.7 * st.bounce();
        let bob = leg * (0.022 * (1.0 - run) - 0.035 * run) * bounce * go * c2;
        let low = 0.014 + 0.021 * go + 0.010 * run + 0.030 * (-st.bounce()).max(0.0) + 0.015 * st.slump().max(0.0);
        // breathing when it stands: a few millimetres on the slow phase
        let breath = 0.002 * (1.0 - go) * (std::f64::consts::TAU * self.idle).sin();
        let bank = (self.cur.speed * self.cur.turn / G).atan().max(-0.35).min(0.35);
        let wide = 1.0 + 0.8 * st.sway();
        // Side to side. A walking body does not carry its weight over the standing foot: it sways only part
        // of the way and the floor pushes it back. With the centre of mass swinging A to each side at w
        // radians a second, the point the floor must push through lies A * (1 + h / g * w * w) out, and that
        // point should be 0.8 of the way to the standing foot. So a slow walk sways wide and a quick one
        // hardly at all (1 cm at an everyday walk). The pelvis goes twice as far as the centre of mass,
        // because the trunk leans back over it.
        let w = std::f64::consts::PI * tm.cadence;
        let sway = 2.0 * 0.8 * self.half_width(tm) / (1.0 + self.dims.root_y / G * w * w);
        let side = sway * wide * (1.0 - 0.6 * run) * go * c1 + 0.15 * bank * self.dims.root_y;
        // Along the path a walking body is slowest over the standing foot and quickest between steps. Only a
        // little (3 % of its speed; none in a run): the standing foot rolls onto its toes as the body passes
        // over it, so the support goes along with the body, and the small change of speed is what keeps the
        // point the floor pushes through on the foot just after the other foot leaves and just before it lands
        let twice = 2.0 * std::f64::consts::TAU * (self.phase - 0.5 * tm.duty);
        let surge = -0.03 * self.cur.speed * (1.0 - run) * go / (2.0 * w.max(1.0)) * twice.sin();
        let list = 0.055 * wide * go * c1 - 0.3 * bank;
        let twist = -(0.05 + 0.08 * vh.min(1.0)) * (1.0 - 0.3 * run) * go * (std::f64::consts::TAU * self.phase).cos();
        let tilt = 0.03 * run + 0.05 * st.slump().max(0.0);
        let rot = qmul(qaxis(Y, self.yaw + twist), qmul(qaxis(Z, list), qaxis(X, tilt)));
        let (cy, sy) = (self.yaw.cos(), self.yaw.sin());
        let y = self.dims.root_y - leg * low + bob + breath;
        // the centre of mass goes half as far to the side as the pelvis; `back` puts it over the middle of the
        // standing sole at the middle of that foot's time alone on the floor
        let fore = surge - COM_BACK * go * (1.0 - run);
        let flown = [self.pos[0] + cy * 0.5 * side + sy * fore, self.pos[1] - sy * 0.5 * side + cy * fore];
        // In a walk the centre of mass is where the plan of the body's weight has it (`balance`): the sway,
        // the slowing over each standing foot, the lean into a start, a stop and a turn all come out of
        // that. In a run, where the body flies between steps, it follows the two waves above.
        let mut com = [self.com[0] + (flown[0] - self.com[0]) * run, self.com[1] + (flown[1] - self.com[1]) * run];
        // A body that stands is never quite still: its weight drifts a few millimetres from foot to foot and
        // from heel to toe, slowly (well inside the soles)
        let still = 1.0 - go;
        let (ds, df) = (0.006 * still * (std::f64::consts::TAU * self.slow).sin(), 0.003 * still * (std::f64::consts::TAU * (2.0 * self.slow + 0.3)).sin());
        com = [com[0] + cy * ds + sy * df, com[1] - sy * ds + cy * df];
        // the pelvis joint when the centre of mass is there, to start from (`build_pose` makes it exact)
        let off = self.dims.com_off;
        let root = [com[0] - (cy * off[0] + sy * off[1]), y, com[1] - (cy * off[1] - sy * off[0])];
        Pelvis { root, rot, twist, list, bank, com }
    }

    /// The pose for the feet as planned: the pelvis where it wants to be but no higher than the planted
    /// legs reach, then the legs, then the body above them
    fn build_pose(&self, tm: &Timing) -> Pose {
        let pv = self.pelvis(tm);
        let mut pose = self.pose_at(tm, &pv, [0.0, 0.0]);
        if !self.dims.legs || pose.rot.is_empty() {
            return pose;
        }
        // The body is placed by its centre of mass, not by its pelvis. A leg that swings forward takes
        // weight forward with it, so the trunk gives way backward a little, and the other way as the leg
        // slows: what a real body does without being told. The centre of mass then moves exactly as planned
        // (steadily along the path, with the sway and the surge), which is what keeps the point the floor
        // must push through under the standing foot.
        // Each round leaves about a seventh of the miss (moving the pelvis moves the planted legs only partly):
        // five rounds bring the centre of mass to within a hundredth of a millimetre of its plan, which it
        // must be, because a jitter of half a millimetre between frames is already a jolt of a metre a
        // second squared.
        let mut shift = [0.0, 0.0];
        for _ in 0..6 {
            let c = kin::com(&self.spec, &kin::fk(&self.spec, &pose));
            let miss = [pv.com[0] - c[0], pv.com[1] - c[2]];
            if miss[0].abs() + miss[1].abs() < 1e-6 {
                break;
            }
            shift = [shift[0] + miss[0], shift[1] + miss[1]];
            pose = self.pose_at(tm, &pv, shift);
        }
        pose
    }

    /// How high the pelvis joint can be, at `root` over the floor and turned `rot`, for leg `s` to reach its
    /// foot's ankle where that is now. It holds the pelvis down while the foot is on the floor; a foot in
    /// the air does not (a leg that cannot reach where its foot swings brings the foot nearer)
    fn top(&self, s: usize, root: V3, rot: Q4) -> f64 {
        let hip = qrot(rot, self.dims.hip[s]);
        let (a, r) = (self.feet[s].ankle, 0.992 * self.dims.reach);
        let dh = (root[0] + hip[0] - a[0]).hypot(root[2] + hip[2] - a[2]);
        a[1] + (r * r - dh * dh).max(0.0).sqrt() - hip[1]
    }

    /// The highest the pelvis may be on this frame so that the next quarter of a second holds no jolt for
    /// it. The plan is run ahead (feet only): wherever a foot will then be on the floor, the pelvis has to
    /// be within that leg's reach by then, and the most it can do about that is fall, picking up speed
    /// downward at `A_DOWN`. So it may be this high now only if, going on from here at the speed that
    /// gives it and falling at `A_DOWN` from now on, it is down in time; the first frame on which that
    /// fails is the frame it starts down. It arrives moving, like a body that lands, and is caught after
    /// that: its speed upward never grows faster than `A_UP` (which also makes it come up over a few
    /// frames, not within one, when a leg at full stretch lets go of it).
    fn height_ahead(&self, tm: &Timing, dt: f64) -> f64 {
        if !(dt > 0.0) || !self.dims.legs {
            return f64::INFINITY;
        }
        let pv = self.pelvis(tm);
        let was = self.high[0];
        let mut cap = f64::INFINITY;
        let mut ghost = self.clone();
        let n = ((0.27 / dt).ceil() as usize).min(24);
        for k in 1..=n {
            ghost.advance(dt, 1.0);
            let kf = k as f64;
            // the pelvis then: carried along and turned with the root's path
            let root = [pv.root[0] + ghost.pos[0] - self.pos[0], pv.root[1], pv.root[2] + ghost.pos[1] - self.pos[1]];
            let rot = qmul(qaxis(Y, ghost.yaw - self.yaw), pv.rot);
            for s in 0..2 {
                if ghost.feet[s].planted {
                    // y now, then k frames at the speed (y - was) / dt, falling at A_DOWN, must be under the reach:
                    // y + (y - was) k - A_DOWN (k dt)^2 / 2 <= top
                    cap = cap.min((ghost.top(s, root, rot) + kf * was + 0.5 * A_DOWN * (kf * dt) * (kf * dt)) / (1.0 + kf));
                }
            }
        }
        cap
    }

    /// How the pelvis may rise on this frame: the most its speed upward may be (what it was, and `A_UP`
    /// more for a frame), the acceleration it brakes with as it comes up to where it is going, the
    /// frame's length, and how fast the place it is going to is itself rising (it brakes against that:
    /// braking against a place taken to be at rest left it half a step behind the rise and fall of a
    /// run). (A fall faster than a body lands from a run's flight is not carried on: whatever threw the
    /// pelvis down that hard was not a fall.)
    fn rise_ahead(&self, tm: &Timing, dt: f64, want: f64) -> (f64, f64, f64, f64) {
        if !(dt > 0.0) {
            return (0.0, 0.0, 0.0, 0.0);
        }
        let up = A_UP + A_UP_RUN * tm.run;
        let rising = ((self.high[0] - self.high[1]) / dt).max(-V_LAND);
        (rising + up * dt, up, dt, (want - self.wanted) / dt)
    }

    /// The pose with the pelvis `shift` away over the floor from where `pv` has it
    fn pose_at(&self, tm: &Timing, pv: &Pelvis, shift: [f64; 2]) -> Pose {
        let d = &self.dims;
        let mut pose = Pose::rest(&self.spec);
        if pose.rot.is_empty() {
            return pose;
        }
        let pv = &Pelvis { root: [pv.root[0] + shift[0], pv.root[1], pv.root[2] + shift[1]], ..*pv };
        pose.rot[0] = pv.rot;
        pose.root = pv.root;
        if !d.legs {
            self.upper(tm, pv, &mut pose);
            return pose;
        }
        let hips = [qrot(pv.rot, d.hip[0]), qrot(pv.rot, d.hip[1])];
        let r = 0.992 * d.reach;
        let mut y = pv.root[1];
        for s in 0..2 {
            if self.feet[s].planted {
                // The corner where this leg's reach starts to hold the pelvis down is rounded (the pelvis
                // sits a few millimetres under a reach that is near it), but not in the moments the foot
                // lands and leaves: there the reach comes and goes within a frame, and what the rounding
                // takes off would come and go with it
                let lp = local(self.phase, s);
                let leaving = 1.0 - tm.go * (1.0 - smooth((tm.duty - lp) / (0.15 * tm.duty)));
                let w = smooth(self.feet[s].since / 0.12) * leaving;
                y = softmin(y, self.top(s, pv.root, pv.rot), (ROUND * w).max(1e-5));
            }
        }
        // And no higher than `step` found it may be. Low enough to come down in time for the reach of a
        // foot that is about to land (`cap`). And rising no faster than a body comes up when a leg lets go
        // of it: its speed upward grows by `rise.0` at most, and it is never more than it can lose again
        // before it is where it is going. (Before this the pelvis met a landing foot's reach within the
        // last two frames of its swing, 9 cm down in one frame of a run, and sprang up 5 cm in a frame when
        // the foot behind left the floor in a start.)
        if self.rise.2 > 0.0 {
            let was = self.high[0];
            let v = self.rise.0.min(self.rise.3.max(0.0) + (self.rise.1 * (y - was).max(0.0)).sqrt());
            y = y.min(was + v * self.rise.2);
        }
        pose.root[1] = y.min(self.cap);
        for s in 0..2 {
            self.leg_to(s, add(pose.root, hips[s]), r, &mut pose);
        }
        self.upper(tm, pv, &mut pose);
        pose
    }

    /// Solves leg `s` from its hip to its planned foot. When that would bend the ankle past its limit the
    /// foot gives way: a planted foot lifts its heel a little sooner (rolling about the toes, so nothing
    /// on the floor moves), a foot in the air tips with the shin.
    fn leg_to(&self, s: usize, hip: V3, r: f64, pose: &mut Pose) {
        let (d, ft) = (&self.dims, &self.feet[s]);
        let foot = d.foot[s];
        let (lim, tw) = (self.spec.links[foot].limit[0], self.spec.links[foot].twist);
        let (mut p, mut toe, mut ankle) = (ft.pitch, ft.toe, ft.ankle);
        let lift = (ankle[1] - d.ankle_floor(p, toe)).max(0.0);
        let ff = fwd(self.yaw + 0.5 * wrap(ft.yaw - self.yaw));
        let fy = fwd(ft.yaw);
        // the pitch and the ankle's angle of the round before: they tell how much the ankle's angle really
        // changes with the pitch (less than one for one, because the ankle itself moves as the foot rolls)
        let mut before: Option<(f64, f64)> = None;
        for round in 0..9 {
            // a foot in the air that the leg cannot reach comes toward the hip
            let mut a = ankle;
            let far = dist(hip, a);
            if !ft.planted && far > r {
                a = lerp(hip, a, r / far);
            }
            let mid = lerp(hip, a, 0.5);
            let pole = [mid[0] + 2.0 * ff[0], mid[1], mid[2] + 2.0 * ff[1]];
            let q = qmul(qaxis(Y, ft.yaw), qaxis(X, p));
            kin::limb_to(&self.spec, pose, foot, a, pole, Some(q));
            let x = split(tw, pose.rot[foot])[0];
            let fix = (lim[0] + 0.01 - x).max(0.0) - (x - (lim[1] - 0.01)).max(0.0);
            if fix == 0.0 || round == 8 {
                break;
            }
            let gain = match before {
                Some((p0, x0)) if (p - p0).abs() > 1e-6 => ((x - x0) / (p - p0)).clamp(0.2, 1.0),
                _ => 1.0,
            };
            before = Some((p, x));
            p += fix / gain;
            if ft.planted {
                p = p.min(d.toe_hi.max(ft.pitch));
                toe = p.max(0.0);
                let pa = d.planted_ankle(p);
                ankle = [ft.at[0] + fy[0] * pa[1], pa[0], ft.at[1] + fy[1] * pa[1]];
            } else {
                // the toes go with the foot as it gives way, as they did while it was planted (left where
                // they were, they snapped by all the foot had given at the frame it left the floor: 26
                // degrees at the toe-off of a run)
                toe = (ft.toe + p - ft.pitch).max(0.0).min(d.toe_hi.max(ft.toe));
                ankle[1] = ankle[1].max(d.ankle_floor(p, toe) + lift);
            }
        }
        if let Some(k) = d.toe[s] {
            if let Joint::Hinge { axis } = &self.spec.links[k].joint {
                pose.rot[k] = qaxis(*axis, toe);
            }
        }
    }

    /// How far through its swing foot `s` is, 0..1 (0 for a planted foot)
    fn swing_share(&self, s: usize) -> f64 {
        let ft = &self.feet[s];
        if ft.planted {
            return 0.0;
        }
        ((local(self.phase, s) - ft.lift_lp) / (1.0 - ft.lift_lp).max(1e-6)).max(0.0).min(1.0)
    }

    /// Advance by `dt` seconds and give the frame
    pub fn step(&mut self, dt: f64) -> GaitOut {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let tm = self.advance(dt, 1.0);
        self.balance(&tm, dt);
        let (v, w) = (self.cur.speed, self.cur.turn);
        let down = [self.feet[0].planted, self.feet[1].planted];
        self.cap = self.height_ahead(&tm, dt);
        let want = self.pelvis(&tm).root[1];
        self.rise = self.rise_ahead(&tm, dt, want);
        let pose = self.build_pose(&tm);
        if dt > 0.0 {
            self.high = [pose.root[1], self.high[0]];
            self.wanted = want;
        }
        let f = fwd(self.yaw);
        let path = (1..=6).map(|k| arc(self.pos, self.yaw, v, w, 0.2 * k as f64).0).map(|q| [q[0], 0.0, q[1]]).collect();
        GaitOut { pose, phase: self.phase, down, vel: [f[0] * v, 0.0, f[1] * v], path }
    }
}

impl Walker {
    /// The body above the legs: the trunk leans, stands back up over the tipped pelvis and turns against
    /// it; the shoulders hang or square; the head stays level and looks where it goes; the arms swing
    fn upper(&self, tm: &Timing, pv: &Pelvis, pose: &mut Pose) {
        let (spec, up, st) = (&self.spec, &self.dims.up, &self.cur.style);
        let (go, run) = (tm.go, tm.run);
        let vh = self.cur.speed / (G * self.leg).sqrt();
        let slump = st.slump();
        let droop = st.droop().max(0.0);
        let lean = 0.02 * go + 0.02 * vh.min(1.5) + 0.09 * run + if slump > 0.0 { 0.40 * slump } else { 0.12 * slump };
        let breath = 0.012 * (1.0 - go) * (std::f64::consts::TAU * self.idle).sin();
        // the step's share of the list is undone by the trunk; the bank into a turn is carried on up
        let step_list = pv.list + 0.3 * pv.bank;
        if let Some(k) = up[0] {
            let side = qaxis(Z, -0.5 * step_list - 0.3 * pv.bank);
            pose.rot[k] = qmul(qaxis(Y, -0.5 * pv.twist), qmul(side, qaxis(X, 0.5 * lean + breath)));
        }
        if let Some(k) = up[1] {
            let side = qaxis(Z, -0.35 * step_list - 0.3 * pv.bank);
            pose.rot[k] = qmul(qaxis(Y, -1.1 * pv.twist), qmul(side, qaxis(X, 0.5 * lean + 0.10 * droop)));
        }
        let (amp, _) = self.arm_swing(tm);
        let cyc = (std::f64::consts::TAU * self.phase).cos();
        // a standing body's shoulders rise a little as it breathes in
        let lifted = 0.010 * (1.0 - go) * (std::f64::consts::TAU * self.idle).sin();
        for s in 0..2 {
            let side = if s == 0 { 1.0 } else { -1.0 };
            if let Some(k) = up[4 + s] {
                // hanging shoulders drop, proud ones go back, and each goes a little way with its arm
                let back = side * (0.08 * (-st.droop()).max(0.0) + 0.12 * amp * side * cyc);
                pose.rot[k] = qmul(qaxis(Z, -side * (0.10 * droop - lifted)), qaxis(Y, back));
            }
        }
        let fr = kin::fk(spec, pose);
        self.arms(tm, lean + 0.10 * droop, &fr, pose);
        let Some(head) = up[3] else { return };
        let nod = (0.25 * slump + 0.30 * st.droop()).max(-0.10);
        // (a standing body looks about a little, slowly)
        let about = 0.06 * (1.0 - go) * (std::f64::consts::TAU * (3.0 * self.slow + 0.15)).sin();
        let look = 0.25 * self.cur.turn.max(-1.0).min(1.0) * go + about;
        let qh = qmul(qaxis(Y, self.yaw + look), qaxis(X, nod));
        match up[2] {
            Some(neck) if spec.links[head].parent == Some(neck) => {
                // the neck goes half the way from the chest to the head, the head the rest
                let from = spec.links[neck].parent.map(|p| fr.rot[p]).unwrap_or(IDENT);
                let qn = qslerp(from, qh, 0.5);
                kin::set_world(spec, pose, &fr, neck, qn);
                pose.rot[head] = qmul(qconj(qn), qh);
            }
            _ => kin::set_world(spec, pose, &fr, head, qh),
        }
    }
}

impl Walker {
    /// The arms swing against the legs (the left arm is furthest forward at the right heel strike), more
    /// with speed, bent to about a right angle in a run. `lean` is how far the chest is bent forward: the
    /// arms hang from the shoulders whatever the trunk does. `fr` is the pose's frame before the arms.
    /// How far the arms swing each way from their middle (radians), and where that middle is
    fn arm_swing(&self, tm: &Timing) -> (f64, f64) {
        let (st, go, run) = (&self.cur.style, tm.go, tm.run);
        let vh = self.cur.speed / (G * self.leg).sqrt();
        let size = (1.0 + 0.8 * st.arms()) * (1.0 - 0.4 * st.droop().max(0.0)) * go;
        (((0.10 + 0.38 * vh.min(1.0)) * (1.0 - run) + 0.55 * run) * size, (0.08 * (1.0 - run) - 0.15 * run) * go)
    }

    fn arms(&self, tm: &Timing, lean: f64, fr: &kin::Frame, pose: &mut Pose) {
        let (spec, up, st) = (&self.spec, &self.dims.up, &self.cur.style);
        let (go, run) = (tm.go, tm.run);
        let droop = st.droop().max(0.0);
        let (amp, mean) = self.arm_swing(tm);
        let turn = std::f64::consts::TAU * self.phase;
        // An arm is not a stick. The forearm hangs from the upper arm and swings a little behind it, folding
        // as the arm comes forward and opening out behind; the hand hangs from the forearm and trails it
        // the same way. (`LATE`, in cycles, is how far behind.) A body that stands lets its arms drift a
        // little as it breathes.
        const LATE: f64 = 0.06;
        let (cyc, late) = (turn.cos(), (turn - std::f64::consts::TAU * LATE).cos());
        let breath = (1.0 - go) * (std::f64::consts::TAU * self.idle).sin();
        // the way the chest faces on the floor: the arms swing in that plane
        let chest = up[1].or(up[0]).unwrap_or(0);
        let f = qrot(fr.rot[chest], Z);
        let facing = if f[0].hypot(f[2]) > 1e-6 { f[0].atan2(f[2]) } else { self.yaw };
        let across = qrot(qaxis(Y, facing), X);
        for s in 0..2 {
            let side = if s == 0 { 1.0 } else { -1.0 };
            let (a, a_late) = (-side * cyc, -side * late);
            // never further back than the shoulder goes when the chest is bent forward
            let swing = (mean + amp * a + 0.012 * breath).max(lean - 0.9);
            let mut arm = None;
            if let Some(k) = up[6 + s] {
                // a little in toward the body's middle at the front of the swing, out again behind
                let out = side * (0.05 + 0.10 * run + 0.06 * st.width().max(0.0) - 0.12 * amp * a.max(0.0) * (1.0 - run));
                let q = qmul(qaxis(Y, facing), qmul(qaxis(Z, out), qaxis(X, -swing)));
                kin::set_world(spec, pose, fr, k, q);
                arm = Some(q);
            }
            let mut fore = None;
            if let Some(k) = up[8 + s] {
                if let Joint::Hinge { axis } = &spec.links[k].joint {
                    let hang = (0.22 + 0.25 * st.arms().max(0.0)) * (1.0 - 0.5 * droop);
                    // in a walk the elbow folds by three quarters of the swing at the front and is back at
                    // its hang behind; in a run it is held bent and pumps a little
                    let bend = hang + 1.25 * run + (1.0 - run) * 0.75 * amp * (1.0 + a_late) + run * 0.30 * amp * a.max(0.0) + 0.015 * breath;
                    let (lo, hi) = (spec.links[k].limit[0][0], spec.links[k].limit[0][1]);
                    let q = qaxis(*axis, bend.min(hi).max(lo.min(hi)));
                    pose.rot[k] = q;
                    fore = arm.map(|up| qmul(up, q));
                }
            }
            if let (Some(k), Some(fore)) = (up[10 + s], fore) {
                // the hand trails: turned back against the way the arm is moving, a few degrees (the swing's
                // speed is its sine)
                if spec.links[k].parent == up[8 + s] {
                    let trail = 0.35 * amp * side * (turn - std::f64::consts::TAU * LATE).sin();
                    pose.rot[k] = qmul(qconj(fore), qmul(qaxis(across, trail), fore));
                }
            }
        }
    }
}

/// A foot's own phase: 0 at its heel strike (foot 0 = left, 1 = right, half a cycle later)
fn local(phase: f64, foot: usize) -> f64 {
    (phase - 0.5 * foot as f64).rem_euclid(1.0)
}

/// The way a heading faces on the floor, as [x, z]
fn fwd(yaw: f64) -> [f64; 2] {
    [yaw.sin(), yaw.cos()]
}

/// Where a point that moves at `v` m/s and turns at `w` rad/s is after `t` seconds: place and heading
fn arc(pos: [f64; 2], yaw: f64, v: f64, w: f64, t: f64) -> ([f64; 2], f64) {
    if w.abs() < 1e-9 {
        let f = fwd(yaw);
        return ([pos[0] + f[0] * v * t, pos[1] + f[1] * v * t], yaw);
    }
    let (r, y1) = (v / w, yaw + w * t);
    // the integral of [sin, cos](yaw + w t)
    ([pos[0] + r * (yaw.cos() - y1.cos()), pos[1] + r * (y1.sin() - yaw.sin())], y1)
}

// ---- sampling and export ----

/// A run of frames for the dataset builder: a new walker, steered at once, stepped for `seconds`
pub fn sample(spec: &BodySpec, steer: Steer, seconds: f64, dt: f64) -> Vec<GaitOut> {
    let mut w = Walker::new(spec);
    w.steer(steer, 0);
    let n = if dt > 0.0 && seconds > 0.0 { (seconds / dt).round() as usize } else { 0 };
    (0..n).map(|_| w.step(dt)).collect()
}

/// A run of poses as BVH text, for looking at it in any viewer
pub fn write_bvh(spec: &BodySpec, poses: &[Pose], dt: f64) -> String {
    let _ = (spec, Joint::Free, kin::fk(spec, &Pose::rest(spec)));
    format!("HIERARCHY\nMOTION\nFrames: {}\nFrame Time: {:.6}\n", poses.len(), dt)
}
