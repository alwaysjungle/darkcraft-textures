//! Walking as one learned function: a phase-functioned network that learns the gait model's walk.
//!
//! WHAT IT IS
//! The gait model (`gait.rs`) works a walk out from rules. `PhaseNet` is a phase-functioned network
//! (`nn::PfNet`, after Holden et al. 2017) that learns the same thing as a function: steering in, pose
//! out, with the gait cycle's phase blending its four weight sets. It is the place where captured motion
//! can be learned later; today its only teacher is the gait model.
//! - Phase: the gait cycle's, 0..1 (the left heel strikes at 0, the right at 0.5).
//! - In (`N_IN` = 10 numbers): the pace (speed over sqrt(g leg), as `gait::speed_to_pace` gives it), the
//!   turn rate (radians a second) and the eight style numbers.
//! - Out (`n_out(links)` numbers): the body seen from its path point. The pelvis's place from the path
//!   point, in the path's own axes and in leg lengths (3); the pelvis's turn against the path's heading and
//!   every other link's joint turn, each as a rotation vector (3 each); the two feet-down flags.
//!   Lengths are in leg lengths and turns are joint turns, so a net trained on one humanoid walks any body
//!   with the same links.
//! - It learns the STEADY cycle: one pose for a phase and a steering. Where the root goes and how fast the
//!   cycle runs is not learned: `Brain` takes that from the gait model, which keeps the clock, the path, the
//!   pelvis and the standing leg (so no planted foot slides). The network gives the rest of every frame:
//!   the body above the pelvis and the leg in the air.
//!
//! PUBLIC ITEMS
//! - `N_IN`, `n_out(links)`, `CHECK_DEG` (4: the held-out error in degrees above which a net is refused).
//! - `features(&steer, leg)`: the network's input. `encode(spec, &pose, down, place)`: a pose as the
//!   network's output numbers, seen from the path point `place` = ([x, z], heading). `decode(spec, &y,
//!   place)`: the pose those numbers stand for (None when they are no pose).
//! - `DataCfg { steers, warm, keep, dt }`: what the gait model is asked to walk for the network to learn
//!   from. `DataCfg::spread(count, lo, hi, turn, seed)` spreads `count` steerings over speeds, turns and
//!   styles (the named ones, mixes of two, neutral), with a few stands; the same seed gives the same list.
//!   `dataset(spec, &cfg)` walks them and gives the rows.
//! - `PhaseNet`: `train(spec, &data, hidden, cfg)`, `pose(spec, &steer, phase, place)`, `save(path)`,
//!   `load(path, spec)` (a net for a body with other links is refused in words), `error(spec, &steers, dt)`
//!   (mean joint error in degrees against the gait model over a cycle of each steering), `check(spec)`
//!   (that error on `held_out()`, an Err above `CHECK_DEG`).
//! - `held_out()`: steerings `DataCfg::spread` does not make, for checking a net.
//! - `Brain`: the gait brain a figure walks with. `new(spec, net)`; without a net, or until `use_net(true)`,
//!   it IS the gait model (`brain()` says "model" or "net"). With the net on, the network gives the body
//!   above the pelvis and the leg in the air; a foot on the floor keeps its whole leg from the gait model,
//!   and so does the pelvis while a foot is down, so a planted foot is exactly where the model plants it.
//!   A leg passes between the two over the first and the last `EASE` of its time in the air. Where the
//!   gait model sets its clock anew (a figure leaving a stand) the pose given last is carried over and let
//!   go over `CARRY` frames. `steer`, `asked`, `steering`, `place` and `step(dt) -> GaitOut` are the
//!   walker's own.
use crate::gait::{self, GaitOut, Steer, Style, Walker};
use crate::geom::*;
use crate::nn::{self, Dataset, PfNet, TrainCfg, TrainLog};
use crate::spec::{BodySpec, Pose};
use std::path::Path;

/// The network's inputs: pace, turn rate, eight style numbers
pub const N_IN: usize = 10;
/// A net whose mean joint error on steerings it was not shown is above this many degrees is refused
pub const CHECK_DEG: f64 = 4.0;
/// The share of a foot's time in the air, at each end of it, over which its leg passes between the gait
/// model's and the network's
pub const EASE: f64 = 0.3;
/// Frames over which the pose given before a jump of the gait model's clock is let go
pub const CARRY: f64 = 18.0;

/// The network's outputs for a body with this many links
pub fn n_out(links: usize) -> usize {
    3 + 3 * links + 2
}

/// The network's input for a steering, for a body with this leg length
pub fn features(steer: &Steer, leg: f64) -> [f64; N_IN] {
    let mut x = [0.0; N_IN];
    x[0] = gait::speed_to_pace(steer.speed, leg);
    x[1] = steer.turn;
    x[2..].copy_from_slice(&steer.style.0);
    x
}

/// A pose as the network's output numbers: the body seen from the path point `place` = ([x, z], heading)
pub fn encode(spec: &BodySpec, pose: &Pose, down: [bool; 2], place: ([f64; 2], f64)) -> Vec<f64> {
    let n = spec.links.len();
    let leg = spec.leg().max(1e-6);
    let back = qaxis(Y, -place.1);
    let off = qrot(back, [pose.root[0] - place.0[0], pose.root[1], pose.root[2] - place.0[1]]);
    let mut y = Vec::with_capacity(n_out(n));
    y.extend([off[0] / leg, off[1] / leg, off[2] / leg]);
    for i in 0..n {
        let q = pose.rot.get(i).copied().unwrap_or(IDENT);
        y.extend(qlog(qnorm(if i == 0 { qmul(back, q) } else { q })));
    }
    y.extend([down[0] as u8 as f64, down[1] as u8 as f64]);
    y
}

/// The pose the network's output numbers stand for, at the path point `place`, and the feet-down flags.
/// None when there are not `n_out(links)` of them or one is not a number.
pub fn decode(spec: &BodySpec, y: &[f64], place: ([f64; 2], f64)) -> Option<(Pose, [bool; 2])> {
    let n = spec.links.len();
    if y.len() != n_out(n) || y.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let leg = spec.leg();
    let turn = qaxis(Y, place.1);
    let off = qrot(turn, [y[0] * leg, y[1] * leg, y[2] * leg]);
    let mut rot = Vec::with_capacity(n);
    for i in 0..n {
        let q = qexp([y[3 + 3 * i], y[4 + 3 * i], y[5 + 3 * i]]);
        rot.push(qnorm(if i == 0 { qmul(turn, q) } else { q }));
    }
    Some((Pose { root: [place.0[0] + off[0], off[1], place.0[1] + off[2]], rot }, [y[3 + 3 * n] > 0.5, y[4 + 3 * n] > 0.5]))
}

/// What the gait model is asked to walk for the network to learn from
#[derive(Clone, Debug, PartialEq)]
pub struct DataCfg {
    pub steers: Vec<Steer>,
    /// Seconds walked before frames are kept (the cycle settles)
    pub warm: f64,
    /// Seconds kept
    pub keep: f64,
    /// Seconds a frame
    pub dt: f64,
}

/// Numbers in 0..1, the same for the same seed
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

impl DataCfg {
    /// `count` steerings: speeds spread evenly over `lo..hi` metres a second, turns up to `turn` radians a
    /// second either way (four in ten walk straight), styles (three in ten neutral, the rest a named style
    /// at part or full weight or a mix of two), and one stand for every twelve. The same seed gives the
    /// same list.
    pub fn spread(count: usize, lo: f64, hi: f64, turn: f64, seed: u64) -> DataCfg {
        let mut dice = Dice(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03);
        let names: Vec<&str> = gait::STYLES.iter().map(|s| s.0).filter(|n| *n != "neutral").collect();
        let mut steers = Vec::with_capacity(count + count / 12 + 1);
        for i in 0..count {
            let speed = lo + (hi - lo) * (i as f64 + dice.roll()) / count.max(1) as f64;
            let bend = if dice.roll() < 0.4 { 0.0 } else { (2.0 * dice.roll() - 1.0) * turn };
            let pick = |d: &mut Dice| names[((d.roll() * names.len() as f64) as usize).min(names.len().saturating_sub(1))];
            let kind = dice.roll();
            let style = if names.is_empty() || kind < 0.3 {
                Style::NEUTRAL
            } else if kind < 0.65 {
                Style::mix(&[(pick(&mut dice), 0.3 + 0.7 * dice.roll())])
            } else {
                let w = 0.2 + 0.6 * dice.roll();
                Style::mix(&[(pick(&mut dice), w), (pick(&mut dice), 1.0 - w)])
            };
            steers.push(Steer::new(speed, bend, style));
            if i % 12 == 0 {
                steers.push(Steer::new(0.0, 0.0, style));
            }
        }
        DataCfg { steers, warm: 3.0, keep: 1.4, dt: 1.0 / 60.0 }
    }
}

/// The gait model walks every steering of `cfg` and each kept frame becomes a row: the steering and the
/// phase in, the pose out. A stand has no phase of its own, so its rows are spread over all phases.
pub fn dataset(spec: &BodySpec, cfg: &DataCfg) -> Result<Dataset, String> {
    if !(cfg.dt > 0.0 && cfg.dt.is_finite() && cfg.warm >= 0.0 && cfg.keep > 0.0) {
        return Err("a data set needs a frame length above zero, a warm-up that is not negative and some seconds to keep".into());
    }
    let leg = spec.leg();
    let mut data = Dataset::new(N_IN, n_out(spec.links.len()));
    let (warm, keep) = ((cfg.warm / cfg.dt).round() as usize, (cfg.keep / cfg.dt).round().max(1.0) as usize);
    for s in &cfg.steers {
        let mut w = Walker::new(spec);
        w.steer(*s, 0);
        for f in 0..warm + keep {
            let g = w.step(cfg.dt);
            if f >= warm {
                let now = w.steering();
                let phase = if now.speed < 1e-6 { (f as f64 * 0.618_033_988_75).fract() } else { g.phase };
                data.push(&features(&now, leg), &encode(spec, &g.pose, g.down, w.place()), phase)?;
            }
        }
    }
    Ok(data)
}

/// Steerings `DataCfg::spread` does not make (its styles are whole names or two-name mixes, its turns
/// random): for checking a net against the gait model
pub fn held_out() -> Vec<Steer> {
    vec![
        Steer::new(1.15, 0.2, Style::mix(&[("proud", 0.5)])),
        Steer::new(0.7, -0.35, Style::NEUTRAL),
        Steer::new(1.5, 0.0, Style::mix(&[("exhausted", 0.6), ("old", 0.3)])),
        Steer::new(1.0, 0.3, Style::mix(&[("sneaky", 0.4), ("heavy", 0.4)])),
    ]
}

/// The phase-functioned network of a body with `links` links
#[derive(Clone, Debug, PartialEq)]
pub struct PhaseNet {
    pub net: PfNet,
    links: usize,
}

impl PhaseNet {
    /// A new network with two hidden layers of these sizes, trained on `data`
    pub fn train(spec: &BodySpec, data: &Dataset, hidden: [usize; 2], cfg: TrainCfg) -> Result<(PhaseNet, TrainLog), String> {
        let links = spec.links.len();
        if data.n_in != N_IN || data.n_out != n_out(links) {
            return Err(format!("the data has {} numbers in and {} out; this body's network takes {N_IN} in and {} out", data.n_in, data.n_out, n_out(links)));
        }
        let mut net = PfNet::new(N_IN, hidden, n_out(links), cfg.seed)?;
        let log = nn::train(&mut net, data, cfg)?;
        Ok((PhaseNet { net, links }, log))
    }

    /// The network's output numbers for a steering and a phase (`decode` makes the pose of them)
    pub fn numbers(&self, spec: &BodySpec, steer: &Steer, phase: f64) -> Result<Vec<f64>, String> {
        if spec.links.len() != self.links {
            return Err(format!("this network walks a body of {} links; the body given has {}", self.links, spec.links.len()));
        }
        self.net.0.run(&features(steer, spec.leg()), phase.rem_euclid(1.0))
    }

    /// The pose for a steering and a phase, at the path point `place`, and the feet-down flags
    pub fn pose(&self, spec: &BodySpec, steer: &Steer, phase: f64, place: ([f64; 2], f64)) -> Result<(Pose, [bool; 2]), String> {
        let y = self.numbers(spec, steer, phase)?;
        decode(spec, &y, place).ok_or_else(|| "the network gave numbers that are no pose".to_string())
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        self.net.0.save(path)
    }

    /// Reads a network for `spec`'s kind of body; one made for a body with other links is refused
    pub fn load(path: impl AsRef<Path>, spec: &BodySpec) -> Result<PhaseNet, String> {
        let net = PfNet::load(path)?;
        let links = spec.links.len();
        if net.0.n_in() != N_IN || net.0.n_out() != n_out(links) {
            return Err(format!(
                "this file's network takes {} numbers in and gives {} out; a phase network for a body of {links} links takes {N_IN} in and gives {} out",
                net.0.n_in(),
                net.0.n_out(),
                n_out(links)
            ));
        }
        Ok(PhaseNet { net, links })
    }

    /// How far the network is from the gait model: the mean over the frames of a walk of each steering (3 s
    /// to settle, then 1.2 s) of the mean angle between the network's joints and the model's, degrees
    pub fn error(&self, spec: &BodySpec, steers: &[Steer], dt: f64) -> Result<f64, String> {
        if !(dt > 0.0 && dt.is_finite()) {
            return Err("a frame needs a length above zero".into());
        }
        let (mut sum, mut frames) = (0.0, 0.0);
        for s in steers {
            let mut w = Walker::new(spec);
            w.steer(*s, 0);
            let (warm, keep) = ((3.0 / dt).round() as usize, (1.2 / dt).round() as usize);
            for f in 0..warm + keep {
                let g = w.step(dt);
                if f < warm {
                    continue;
                }
                let (pose, _) = self.pose(spec, &w.steering(), g.phase, w.place())?;
                let n = pose.rot.len().min(g.pose.rot.len()).max(1);
                sum += (0..n).map(|i| qangle(pose.rot[i], g.pose.rot[i])).sum::<f64>() / n as f64;
                frames += 1.0;
            }
        }
        Ok(if frames > 0.0 { (sum / frames).to_degrees() } else { 0.0 })
    }

    /// The network's error on `held_out()`; an Err, in words, when it is above `CHECK_DEG`
    pub fn check(&self, spec: &BodySpec) -> Result<f64, String> {
        let e = self.error(spec, &held_out(), 1.0 / 60.0)?;
        if e.is_finite() && e <= CHECK_DEG {
            Ok(e)
        } else {
            Err(format!("this phase network is {e:.1} degrees a joint from the gait model on walks it was not shown; more than {CHECK_DEG} is not used"))
        }
    }
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The gait brain a figure walks with: the gait model, and on top of it the phase network when there is one
/// and it is switched on
#[derive(Clone, Debug)]
pub struct Brain {
    pub walker: Walker,
    spec: BodySpec,
    net: Option<PhaseNet>,
    on: bool,
    /// The links of the left and of the right leg (thigh, shin, foot, toes)
    legs: [Vec<usize>; 2],
    /// The network's numbers as they were given out last frame, and the phase then
    last: Option<(Vec<f64>, f64)>,
    /// What is carried over a jump of the clock: the numbers' difference there, and the frames gone since
    carry: Option<(Vec<f64>, f64)>,
}

impl Brain {
    /// A brain for this body. It starts as the gait model; `use_net(true)` switches the network on
    pub fn new(spec: &BodySpec, net: Option<PhaseNet>) -> Brain {
        let leg = |tag: &str| -> Vec<usize> { ["thigh", "shin", "foot", "toe"].iter().filter_map(|part| spec.find(&format!("{part}.{tag}"))).collect() };
        Brain { walker: Walker::new(spec), spec: spec.clone(), net, on: false, legs: [leg("L"), leg("R")], last: None, carry: None }
    }

    pub fn has_net(&self) -> bool {
        self.net.is_some()
    }

    /// The network, when there is one (to check it against this body before it is switched on)
    pub fn net(&self) -> Option<&PhaseNet> {
        self.net.as_ref()
    }

    /// Switches the network on or off. Err when it is asked for and there is none
    pub fn use_net(&mut self, on: bool) -> Result<(), String> {
        if on && self.net.is_none() {
            return Err("there is no phase network for this body: the gait model walks".into());
        }
        self.on = on;
        Ok(())
    }

    /// "net" or "model": which one gives the pose
    pub fn brain(&self) -> &'static str {
        if self.on && self.net.is_some() { "net" } else { "model" }
    }

    /// Stands the brain's walker on these feet (`Walker::stand_on`): for a brain that takes over a body
    /// which stands somewhere already
    pub fn stand_on(&mut self, feet: [([f64; 2], f64); 2]) {
        self.walker.stand_on(feet);
    }

    pub fn steer(&mut self, to: Steer, blend_frames: u32) {
        self.walker.steer(to, blend_frames);
    }

    pub fn asked(&self) -> Steer {
        self.walker.asked()
    }

    pub fn steering(&self) -> Steer {
        self.walker.steering()
    }

    pub fn place(&self) -> ([f64; 2], f64) {
        self.walker.place()
    }

    /// One frame. The gait model keeps the clock, the path, the pelvis and the standing leg; with the
    /// network on, the leg in the air and everything above the pelvis are the network's
    pub fn step(&mut self, dt: f64) -> GaitOut {
        let mut g = self.walker.step(dt);
        let (Some(net), true) = (&self.net, self.on) else {
            self.last = None;
            self.carry = None;
            return g;
        };
        let Ok(mut y) = net.numbers(&self.spec, &self.walker.steering(), g.phase) else { return g };
        // The gait model sets its clock anew when a figure leaves a stand. The network's pose hangs on that
        // clock, so where the clock jumps the pose given last is carried over and let go over CARRY frames
        if let Some((before, phase)) = &self.last {
            let d = (g.phase - phase).rem_euclid(1.0);
            if d.min(1.0 - d) > 0.2 && before.len() == y.len() {
                self.carry = Some((before.iter().zip(&y).map(|(a, b)| a - b).collect(), 0.0));
            }
        }
        if let Some((off, gone)) = &mut self.carry {
            *gone += dt * 60.0;
            let k = 1.0 - smooth(*gone / CARRY);
            if k > 0.0 {
                for (a, b) in y.iter_mut().zip(off.iter()) {
                    *a += *b * k;
                }
            } else {
                self.carry = None;
            }
        }
        let Some((mut pose, _)) = decode(&self.spec, &y, self.walker.place()) else { return g };
        self.last = Some((y, g.phase));
        // The planted feet are the gait model's. A foot on the floor takes its whole leg from the model, and
        // so does the pelvis while a foot is down; a foot in the air has the network's leg, eased over to the
        // model's toward both ends of its time in the air. Nothing is solved here, so nothing can jump, and a
        // planted foot is exactly where the model plants it.
        let swing = self.walker.swing();
        let hold = |u: Option<f64>| match u {
            None => 1.0,
            Some(u) => 1.0 - smooth(u / EASE) * smooth((1.0 - u) / EASE),
        };
        let w = [hold(swing[0]), hold(swing[1])];
        let both = w[0].max(w[1]);
        if g.pose.rot.len() == pose.rot.len() && !pose.rot.is_empty() {
            pose.root = lerp(pose.root, g.pose.root, both);
            pose.rot[0] = qslerp(pose.rot[0], g.pose.rot[0], both);
            for k in 0..2 {
                for &i in &self.legs[k] {
                    pose.rot[i] = qslerp(pose.rot[i], g.pose.rot[i], w[k]);
                }
            }
            g.pose = pose;
        }
        g
    }
}
