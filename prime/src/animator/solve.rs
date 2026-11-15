//! Intent in, physics out. A move spec (beats, coarse weapon/feet targets, stance, style) becomes key poses by
//! physics IK; the body then chases those keys through strength-limited joint motors in an XPBD simulation with a
//! weak root assist (pelvis only, never the weapon), so weight, lag, overshoot and follow-through come out of the
//! physics. The result is baked to a 30 fps clip (local joint rotations + root) with a hit-stop on contact, then
//! checked against the FromSoft timing grammar and the motion gates.
use super::body::*;
use super::math::*;
use super::xpbd::*;

pub const HZ: f64 = 120.0;
pub const SUB: usize = 10;
pub const FPS: f64 = 30.0;
pub const STEPS_PER_FRAME: usize = 4;
const GRAV: V3 = v3(0.0, -9.81, 0.0);
const ONE: V3 = v3(1.0, 1.0, 1.0);
const FLAT: V3 = v3(1.0, 0.0, 1.0);
const UP: V3 = v3(0.0, 1.0, 0.0);
/// the root assist's bandwidth (rad/s): pelvis position and orientation springs to the key path, k = M w^2
pub const ROOT_W: f64 = 12.0;

#[derive(Clone, Debug)]
pub struct Beat {
    pub name: String,
    pub frames: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Target {
    pub beat: String,
    pub tip: Option<V3>,
    pub dir: Option<V3>,
    pub pelvis: Option<V3>,
    pub foot_l: Option<V3>,
    pub foot_r: Option<V3>,
    /// the free hand (one-handed weapons): a grab
    pub hand_l: Option<V3>,
    /// a weapon-tip control pose the beat's path bends toward (a wind-up that raises the weapon over the head first)
    pub via: Option<V3>,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub name: String,
    pub body: BodyParams,
    pub weapon: WeaponParams,
    pub beats: Vec<Beat>,
    pub targets: Vec<Target>,
    pub feet: String,
    pub plant: Vec<String>,
    pub exaggeration: f64,
    pub commitment: f64,
    pub hitstop: Option<u32>,
    /// the victim stand-in's feet (a 1.8 m player): strikes aim through it, the head locks on its head
    pub victim: Option<V3>,
    /// kinetic chain: frames between links (feet, hips, chest, shoulder, elbow, wrist) in a strike beat; 0 = off
    pub chain: f64,
    pub persona: Persona,
    /// the attack class the standard keys timing by: quick | heavy | delayed | combo
    pub class: String,
    /// the primary-motion core: "kinematic" (the automatic animator, kine.rs; the default for attacks) or "physics"
    /// (XPBD tracking, simulate; reactions, ragdoll and death in AN-B)
    pub core: String,
    /// measured per-link firing lead in frames before the wrist (feet, hips, chest, shoulder, elbow, wrist), read from
    /// the input; replaces (5 - k) x chain in kine::phase when given
    pub onsets: Option<Vec<f64>>,
}

/// Who swings: the same verb with another persona is another enemy (apply_persona, targets_at, intent::compile).
#[derive(Clone, Debug)]
pub struct Persona {
    /// 0..1: the body throws itself into the blow (lean, step-in, carry, a shorter weapon window)
    pub aggression: f64,
    /// 0..1: drive above human strength, looser joint limits (they don't care about tearing a muscle)
    pub recklessness: f64,
    /// 0..1: the free arm goes loose and low damped, the free arm and the neck twitch
    pub rot: f64,
    /// the free arm hangs dead (one-handed weapons only)
    pub dead_arm: bool,
    /// 0..1: the left leg is weak
    pub limp: f64,
    /// > 1 slower wind-ups and recoveries, < 1 faster (the verb compiler scales the beats)
    pub tempo: f64,
}

impl Default for Persona {
    fn default() -> Persona {
        Persona { aggression: 0.5, recklessness: 0.0, rot: 0.0, dead_arm: false, limp: 0.0, tempo: 1.0 }
    }
}

/// the victim stand-in: a 1.8 m player, head centre at 1.67 m, body radius 0.24 m
pub const VICTIM_HEAD: f64 = 1.67;
pub const VICTIM_R: f64 = 0.24;
pub const CHAIN_LINKS: f64 = 5.0;
/// anticipation: in a wind-up the legs, hips and chest lead the arm by this many frames (x exaggeration) and reach
/// the coil that much earlier (ANIMATION_RULES.md:76 'Wind-ups load from the hips and legs, not the arm alone')
pub const COIL_LEAD: f64 = 1.0;
/// the hold / delay brace: drive gains x this, so the coil stands still after the weapon arrives (Direction 2 item 3)
pub const HOLD_BRACE: f64 = 1.6;
/// how much harder the legs drive in a strike (x commitment): the hips lead the chain from the ground up
pub const LEG_DRIVE: f64 = 2.0;
/// how early (chain steps per link) the legs, hips and chest settle in a strike
pub const HIP_SNAP: f64 = 1.0;
/// the lead-leg block on the hips once they settle in a strike (root stiffness, damping x the assist)
pub const BLOCK_K: f64 = 1.8;
pub const BLOCK_D: f64 = 1.6;
/// the rotting free arm's damping-ratio floor (x rot): its stiffness drops, its damping does not
pub const ROT_DAMP: f64 = 3.0;
/// IK iterations per key for the kinematic core (its keys are blocking poses: the per-frame IK places the limbs)
pub const KINE_IK_ITERS: usize = 120;
/// the aim pass aims the tip this deep inside the victim's radius
pub const AIM_INSIDE: f64 = 0.5;
/// the largest miss (m, outside the victim) the aim pass corrects
pub const AIM_MAX: f64 = 0.15;

/// One norm of the standard: the pass band [lo, hi] and the centre c a clip should sit on.
pub type Band = [f64; 3];

/// The FromSoft standard in code: key -> [lo, hi, centre] (frames at 30 fps, metres, m/s, degrees).
/// assets/animator/standard/fromsoft.json holds the same table with a source per entry (the selftest proves they
/// agree). A `.class` key is looked up by the clip's ATTACK class (quick | heavy | delayed | combo), contact speed by
/// the weapon class (sword | great); a bare key applies to every class.
pub const STANDARD: &[(&str, f64, f64, f64)] = &[
    ("frames_windup.quick", 3.0, 5.0, 4.0),
    ("frames_windup.heavy", 12.0, 20.0, 16.0),
    ("frames_windup.delayed", 12.0, 20.0, 16.0),
    ("frames_windup.combo", 3.0, 5.0, 4.0),
    ("frames_delay.delayed", 4.0, 8.0, 6.0),
    ("delay_at.delayed", 0.4, 0.6, 0.5),
    ("frames_active", 1.0, 2.0, 1.5),
    ("frames_link.combo", 4.0, 7.0, 5.5),
    ("frames_recovery.quick", 7.0, 12.0, 9.5),
    ("frames_recovery.heavy", 14.0, 24.0, 19.0),
    ("frames_recovery.delayed", 14.0, 24.0, 19.0),
    ("frames_recovery.combo", 14.0, 24.0, 19.0),
    ("hitstop_frames.quick", 1.5, 2.0, 2.0),
    ("hitstop_frames.combo", 1.5, 2.0, 2.0),
    ("hitstop_frames.heavy", 3.0, 4.0, 3.5),
    ("hitstop_frames.delayed", 3.0, 4.0, 3.5),
    ("cancel_frac.quick", 0.5, 0.5, 0.5),
    ("cancel_frac.combo", 0.65, 0.65, 0.65),
    ("cancel_frac.heavy", 0.65, 0.65, 0.65),
    ("cancel_frac.delayed", 0.65, 0.65, 0.65),
    ("intent_miss_cm", 0.0, 6.0, 0.0),
    ("intent_contact_mps.sword", 9.0, 30.0, 18.0),
    ("intent_contact_mps.great", 12.0, 30.0, 20.0),
    ("intent_contact_of_peak", 0.6, 1.0, 0.95),
    ("intent_com_push_m", 0.08, 0.8, 0.35),
    ("intent_chain_inversion_frames", 0.0, 1.0, 0.0),
    ("intent_gaze_mean_deg", 0.0, 15.0, 0.0),
    ("intent_gaze_max_deg", 0.0, 60.0, 15.0),
    ("intent_strike_windup_ratio", 3.0, 12.0, 6.0),
    ("chain_lag_frames", 1.0, 2.0, 1.5),
    ("windup_hip_share", 0.3, 0.8, 0.5),
    ("windup_hip_lead_frames", 0.0, 6.0, 2.0),
    ("hold_still_mps", 0.0, 0.6, 0.1),
    ("telegraph_deg_6m", 5.0, 30.0, 12.0),
    ("spacing_drift_into_hold", 0.0, 0.25, 0.0),
    ("spacing_strike_late", 0.0, 0.45, 0.15),
    ("overshoot_m", 0.2, 1.6, 0.6),
    ("settle_frames", 2.0, 8.0, 4.0),
    ("arc_kink_deg", 0.0, 40.0, 0.0),
    ("free_limb_pop_deg", 0.0, 20.0, 6.0),
    ("weapon_pop_deg", 0.0, 45.0, 15.0),
    ("foot_slide_cm", 0.0, 0.3, 0.0),
    ("grip_gap_cm_R", 0.0, 1.5, 0.0),
    ("grip_gap_cm_L", 0.0, 3.0, 0.0),
    ("ground_pen_cm_body", 0.0, 1.0, 0.0),
    ("ground_pen_cm_weapon", 0.0, 2.5, 0.0),
    ("windup_reach_frac", 0.6, 1.5, 0.9),
    ("com_support_cm", 0.0, 12.0, 0.0),
    ("plant_float_cm", 0.0, 0.5, 0.0),
    ("root_from_plants_cm", 0.0, 15.0, 0.0),
    ("torque_ratio", 0.0, 1.0, 0.6),
];

/// The norms table every check and score reads (defaults = STANDARD; overrides from JSON via intent::load_norms).
/// `bar`: a clip reaches the bar when every intent and standard metric is in its band and its score >= bar.
#[derive(Clone, Debug)]
pub struct Norms {
    pub t: std::collections::BTreeMap<String, Band>,
    pub bar: f64,
}

impl Default for Norms {
    fn default() -> Norms {
        Norms { t: STANDARD.iter().map(|&(k, lo, hi, c)| (k.to_string(), [lo, hi, c])).collect(), bar: 0.75 }
    }
}

impl Norms {
    /// the band of a metric for a class: `key.class`, else `key`, else no norm
    pub fn of(&self, k: &str, class: &str) -> Band {
        self.t.get(&format!("{k}.{class}")).or_else(|| self.t.get(k)).copied().unwrap_or([f64::MIN, f64::MAX, 0.0])
    }
}

/// The attack class of a spec without one: a delayed hold -> delayed, flail links -> combo, else by weapon weight.
pub fn attack_class(beats: &[Beat], w: &WeaponParams) -> &'static str {
    if beats.iter().any(|b| b.name == "delay") {
        "delayed"
    } else if beats.iter().any(|b| b.name.starts_with("flail")) {
        "combo"
    } else if grammar(w).class == "greatweapon" {
        "heavy"
    } else {
        "quick"
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    Guard,
    Coil,
    Commit,
}

pub fn role(n: &str) -> Role {
    if is_strike(n) || n == "follow" {
        return Role::Commit;
    }
    match n {
        "windup" | "hold" | "delay" | "cock" | "anticipation" | "coil" => Role::Coil,
        _ => Role::Guard,
    }
}

/// a beat that drives the weapon at the victim (the kinetic chain fires in it): strike, strike2.., flail1.., lunge
pub fn is_strike(n: &str) -> bool {
    n.starts_with("strike") || n.starts_with("flail") || n == "lunge" || n == "active"
}

/// the kinetic-chain link of a joint: 0 feet and legs, 1 hips (the root), 2 chest, 3 shoulder, 4 elbow, 5 wrist + weapon
pub fn link_of(g: Group) -> f64 {
    match g {
        Group::Hip | Group::Knee | Group::Ankle => 0.0,
        Group::Spine | Group::Neck => 2.0,
        Group::Shoulder => 3.0,
        Group::Elbow => 4.0,
        Group::Wrist | Group::Grip => 5.0,
    }
}

/// The FromSoft rhythm per weapon class, in 30 fps frames (FromSoft_RE_Study W3 Table 9: greatweapon windup 25-45,
/// active 5-12, recovery 35-60; humanoid swordsman windup 13+2..8, active 3, recovery +10..25; hitstop <= 0.15 s).
pub struct Grammar {
    pub class: &'static str,
    pub hitstop: u32,
}

pub fn grammar(w: &WeaponParams) -> Grammar {
    if w.mass >= 12.0 || w.len >= 1.4 {
        Grammar { class: "greatweapon", hitstop: 3 }
    } else {
        Grammar { class: "sword", hitstop: 2 }
    }
}

#[derive(Clone, Debug)]
pub struct Key {
    pub px: V3,
    pub pq: Q,
    pub rel: Vec<Q>,
    pub feet: [V3; 2],
    pub feet_q: [Q; 2],
    /// the goal tip (intent) and the tip the IK reached
    pub goal_tip: V3,
    pub tip: V3,
}

impl Key {
    #[allow(dead_code)]
    fn mix(&self, o: &Key, t: f64) -> Key {
        Key {
            px: self.px.lerp(o.px, t),
            pq: self.pq.slerp(o.pq, t),
            rel: self.rel.iter().zip(&o.rel).map(|(a, b)| a.slerp(*b, t)).collect(),
            feet: o.feet,
            feet_q: o.feet_q,
            goal_tip: o.goal_tip,
            tip: self.tip.lerp(o.tip, t),
        }
    }
}

pub struct Plan {
    pub keys: Vec<Key>,
    /// frame of key i (key 0 = frame 0, key i + 1 = end of beat i)
    pub ends: Vec<u32>,
    pub swing: Vec<[bool; 2]>,
    /// per beat: the via key (Target.via), if any
    pub via: Vec<Option<Key>>,
}

pub fn canon(q: Q) -> Q {
    let q = q.norm();
    if q.w < 0.0 { -q } else { q }
}

/// world poses from a root pose and local joint rotations
pub fn fk(m: &Model, px: V3, pq: Q, rel: &[Q]) -> Vec<(V3, Q)> {
    let mut o = vec![(V3::ZERO, Q::ID); m.segs.len()];
    o[PELVIS] = (px, pq);
    for (j, jt) in m.joints.iter().enumerate() {
        let (xp, qp) = o[jt.parent];
        let qc = (qp * rel[j]).norm();
        o[jt.child] = (xp + qp.rot(jt.ap) - qc.rot(jt.ac), qc);
    }
    o
}

fn bodies(m: &Model, pose: &[(V3, Q)]) -> Vec<Rb> {
    m.segs.iter().zip(pose).map(|(s, &(x, q))| Rb::new(x, q, s.mass, s.inertia)).collect()
}

fn rel_of(bs: &[Rb], jt: &Joint) -> Q {
    canon(bs[jt.parent].q.conj() * bs[jt.child].q)
}

fn rel_err(bs: &[Rb], jt: &Joint, target: Q) -> V3 {
    ((bs[jt.parent].q * target).norm() * bs[jt.child].q.conj()).log()
}

fn limit(bs: &mut [Rb], jt: &Joint, h: f64) {
    if let Limit::Weld = jt.limit {
        return;
    }
    let rel = rel_of(bs, jt);
    let ok = jt.limit.project(rel);
    if (ok.conj() * rel).angle() < 1e-7 {
        return;
    }
    let phi = ((bs[jt.parent].q * ok).norm() * bs[jt.child].q.conj()).log();
    turn(bs, Some(jt.parent), jt.child, phi, K::HARD, h);
}

/// the natural prior the IK is pulled toward: soft elbows and knees, arms a little forward
pub fn prior(m: &Model) -> Vec<Q> {
    m.joints
        .iter()
        .map(|jt| {
            let side = if m.segs[jt.child].rest.x < 0.0 { -1.0 } else { 1.0 };
            match (jt.group, jt.limit) {
                (Group::Shoulder, _) => (Q::axis_angle(V3::X, -0.3) * Q::axis_angle(V3::Z, 0.15 * side)).norm(),
                (Group::Elbow, Limit::Hinge { axis, .. }) => Q::axis_angle(axis, 0.45),
                (Group::Knee, Limit::Hinge { axis, .. }) => Q::axis_angle(axis, 0.2),
                (Group::Hip, _) => Q::axis_angle(V3::X, -0.15),
                (Group::Grip, _) => m.weld,
                _ => Q::ID,
            }
        })
        .collect()
}

struct Goals {
    pelvis: V3,
    pelvis_q: Q,
    feet: [V3; 2],
    feet_q: [Q; 2],
    tip: V3,
    grip: V3,
    hand_l: Option<V3>,
}

/// Physics IK: the same bodies and joints with no gravity, pulled toward the goals (tip, grip, pelvis, feet) and a
/// natural prior, with hard joints, limits, both hands on the hilt and the ground. Weights are PBD fractions.
fn ik(m: &Model, pri: &[Q], seed: Option<&[Q]>, g: &Goals, iters: usize) -> Key {
    // seeded from the previous key, the solve stays in that key's branch (an overhead arm stays overhead), so the
    // joint-space path between keys is short; from the prior, a wind-up behind the head found a hyperextended
    // shoulder and the path swung the club down through the floor and back up (a 4 m, 25 m/s loop)
    let mut bs = bodies(m, &fk(m, g.pelvis, g.pelvis_q, seed.unwrap_or(pri)));
    let h = 1.0 / 60.0;
    for it in 0..iters {
        let fin = it + 80 >= iters;
        if !fin {
            for (j, jt) in m.joints.iter().enumerate() {
                if jt.group != Group::Grip {
                    let phi = rel_err(&bs, jt, pri[j]);
                    // wrists stay near neutral, so a fast swing turns the shoulders and elbows, not a snapping wrist
                    let w = if jt.group == Group::Wrist { 0.15 } else { 0.04 };
                    turn(&mut bs, Some(jt.parent), jt.child, phi, K::frac(w), h);
                }
            }
            link(&mut bs, None, g.pelvis, PELVIS, V3::ZERO, K::frac(0.5), h, ONE);
            let phi = (g.pelvis_q * bs[PELVIS].q.conj()).log();
            turn(&mut bs, None, PELVIS, phi, K::frac(0.5), h);
            link(&mut bs, None, g.tip, WEAPON, m.tip, K::frac(0.35), h, ONE);
            link(&mut bs, None, g.grip, WEAPON, m.grip_r, K::frac(0.12), h, ONE);
            if let Some(hl) = g.hand_l {
                link(&mut bs, None, hl, HAND_L, V3::ZERO, K::frac(0.3), h, ONE);
            }
        }
        for f in 0..2 {
            link(&mut bs, None, g.feet[f], m.foot[f], m.sole[f], K::HARD, h, ONE);
            let phi = (g.feet_q[f] * bs[m.foot[f]].q.conj()).log();
            turn(&mut bs, None, m.foot[f], phi, K::frac(0.8), h);
        }
        let jw = m.joints.len() - 1;
        let phi = rel_err(&bs, &m.joints[jw], m.weld);
        turn(&mut bs, Some(HAND_R), WEAPON, phi, K::HARD, h);
        for jt in &m.joints {
            limit(&mut bs, jt, h);
        }
        for jt in &m.joints {
            link(&mut bs, Some(jt.parent), jt.ap, jt.child, jt.ac, K::HARD, h, ONE);
        }
        if let Some(gl) = m.grip_l {
            link(&mut bs, Some(WEAPON), gl, HAND_L, V3::ZERO, K::HARD, h, ONE);
        }
        for t in &m.touches {
            if t.body != m.foot[0] && t.body != m.foot[1] {
                ground(&mut bs, t, h, false);
            }
        }
    }
    Key {
        px: bs[PELVIS].x,
        pq: canon(bs[PELVIS].q),
        rel: m.joints.iter().map(|jt| rel_of(&bs, jt)).collect(),
        feet: g.feet,
        feet_q: g.feet_q,
        goal_tip: g.tip,
        tip: bs[WEAPON].at(m.tip),
    }
}

/// Turn the neck so the head faces `at` (the head's forward is +Z in its rest frame), within the neck's limit.
pub fn look_at(m: &Model, k: &mut Key, at: V3) {
    let Some(nj) = m.joints.iter().position(|j| j.group == Group::Neck) else { return };
    for _ in 0..3 {
        let p = fk(m, k.px, k.pq, &k.rel);
        let (hx, hq) = p[HEAD];
        let (want, have) = ((at - hx).norm(), hq.rot(V3::Z));
        let ax = have.cross(want);
        let sn = ax.len();
        if sn < 1e-6 {
            break;
        }
        let r = Q::axis_angle(ax * (1.0 / sn), sn.atan2(have.dot(want)));
        let qp = p[m.joints[nj].parent].1;
        k.rel[nj] = m.joints[nj].limit.project(canon(qp.conj() * (r * hq).norm()));
    }
}

/// The persona on the body: recklessness loosens the limits and lifts the strength; rot makes the free arm loose and
/// low damped; a dead arm hangs; a limp weakens the left leg.
pub fn apply_persona(m: &mut Model, p: &Persona) {
    let two = m.grip_l.is_some();
    for jt in m.joints.iter_mut() {
        match &mut jt.limit {
            Limit::Ball { max, .. } => *max *= 1.0 + 0.12 * p.recklessness,
            Limit::Hinge { hi, .. } => *hi *= 1.0 + 0.1 * p.recklessness,
            _ => {}
        }
        jt.tau *= 1.0 + 0.3 * p.recklessness;
        let free = !two && jt.name.ends_with(".L") && jt.group.arm();
        if free {
            let r = 1.0 - 0.75 * p.rot;
            // loose (weak, low stiffness) but still damped, so it flops instead of spinning: the damping floor keeps
            // the full damper (and a higher damping ratio, as the stiffness drops) so loose never means popping
            jt.k *= r * r;
            jt.tau *= r;
            jt.omega *= 1.0 + ROT_DAMP * p.rot;
            if p.dead_arm {
                jt.k *= 0.03;
                jt.tau *= 0.05;
                jt.omega *= 0.3;
            }
        }
        if p.limp > 0.0 && jt.name.ends_with(".L") && matches!(jt.group, Group::Hip | Group::Knee | Group::Ankle) {
            jt.tau *= 1.0 - 0.5 * p.limp;
        }
    }
}

/// rot: a dead body's twitch, a deterministic spiky signal per joint (radians about two axes)
pub fn twitch(ft: f64, j: usize) -> (f64, f64) {
    let t = ft / FPS;
    let ph = j as f64 * 1.7;
    let spike = |w: f64, p: f64| {
        let s = (w * t + p).sin();
        s * s.abs().powi(6)
    };
    (spike(7.3, ph) + 0.4 * (2.1 * t + ph).sin(), spike(5.9, ph * 2.3) + 0.3 * (1.3 * t + ph).cos())
}

/// Key poses from intent: one per beat end, each solved by physics IK from the spec's coarse targets plus rules
/// (guard pose, wind-up reaches the hold target, the hold creeps deeper, follow overshoots the strike).
pub fn plan(m: &Model, s: &Spec) -> Plan {
    let h = m.h;
    let e = s.exaggeration;
    let cc = 0.6 + 0.5 * s.commitment;
    let (hw, st) = match s.feet.as_str() {
        "wide" => (0.095, 0.07),
        "narrow" => (0.05, 0.0),
        _ => (0.07, 0.04),
    };
    let mut feet = [v3(-hw * h, 0.0, -st * h + 0.045 * h), v3(hw * h, 0.0, st * h + 0.045 * h)];
    let feet_q = [Q::yaw(-0.3), Q::yaw(0.15)];
    let pr = m.segs[PELVIS].rest;
    let pelvis_for = |r: Role, feet: &[V3; 2]| -> (V3, Q) {
        let base = ((feet[0] + feet[1]) * 0.5).flat() - v3(0.0, 0.0, 0.045 * h) + v3(0.0, pr.y, pr.z);
        let (o, pitch, yaw) = match r {
            Role::Guard => (v3(0.0, -0.04, 0.0), 0.06, 0.0),
            Role::Coil => (v3(0.0, -0.03 - 0.012 * e, -0.03 * e), -0.05 * e, -0.1 * e),
            Role::Commit => (v3(0.0, -0.075 * cc, 0.055 * cc), 0.24 * cc, 0.08),
        };
        (base + o * h, (Q::yaw(yaw) * Q::axis_angle(V3::X, pitch)).norm())
    };
    let ltg = m.tip_from_grip;
    let guard_tip = |px: V3| -> (V3, V3) {
        let (g, d) = if m.two_hand { (v3(-0.01, 0.08, 0.2), v3(0.0, 0.55, 1.0)) } else { (v3(-0.1, 0.07, 0.17), v3(0.08, 0.35, 1.0)) };
        let dir = d.norm();
        (px + g * h + dir * ltg, dir)
    };
    let heur_dir = |tip: V3, px: V3| -> V3 {
        let d = (tip - (px + v3(0.0, 0.07 * h, 0.13 * h))).norm();
        if d.len() < 0.5 { v3(0.0, 0.5, 1.0).norm() } else { d }
    };
    let reach = |grip: V3, px: V3, pq: Q| -> V3 {
        let sc = px + pq.rot(v3(0.0, 0.25 * h, 0.0));
        let r = 0.33 * h;
        let d = grip - sc;
        let g = if d.len() > r { sc + d.norm() * r } else { grip };
        v3(g.x, g.y.max(0.15), g.z)
    };
    let pri = prior(m);
    let hand = std::cell::Cell::new(None::<V3>);
    let free_gaze = std::cell::Cell::new(false);
    let solve = |px: V3, pq: Q, feet: [V3; 2], tip: V3, dir: V3, seed: Option<&Key>| {
        let grip = reach(tip - dir * ltg, px, pq);
        let hand_l = if m.grip_l.is_some() { None } else { hand.get() };
        let mut k = ik(m, &pri, seed.map(|k| k.rel.as_slice()), &Goals { pelvis: px, pelvis_q: pq, feet, feet_q, tip, grip, hand_l }, if s.core == "physics" { 900 } else { KINE_IK_ITERS });
        // the head locks on the victim's head (not in a flail)
        if let Some(v) = s.victim.filter(|_| !free_gaze.get()) {
            look_at(m, &mut k, v + UP * VICTIM_HEAD);
        }
        k
    };
    let (p0, q0) = pelvis_for(Role::Guard, &feet);
    let (t0, d0) = guard_tip(p0);
    let mut keys = vec![solve(p0, q0, feet, t0, d0, None)];
    let mut ends = vec![0u32];
    let mut swing = Vec::new();
    let mut via = Vec::new();
    for (i, b) in s.beats.iter().enumerate() {
        let r = role(&b.name);
        let t = s.targets.iter().find(|t| t.beat == b.name).cloned().unwrap_or_default();
        hand.set(t.hand_l);
        free_gaze.set(b.name.starts_with("flail"));
        let before = feet;
        if let Some(f) = t.foot_r {
            feet[0] = f;
        }
        if let Some(f) = t.foot_l {
            feet[1] = f;
        }
        let (mut px, pq) = pelvis_for(r, &feet);
        if let Some(pp) = t.pelvis {
            px = pp;
        }
        let last = keys.last().unwrap().clone();
        let vk = t.via.map(|vt| {
            let vp = last.px.lerp(px, 0.5);
            solve(vp, last.pq.slerp(pq, 0.5), feet, vt, heur_dir(vt, vp), Some(&last))
        });
        let seed = Some(vk.as_ref().unwrap_or(&last));
        let ahead = s.beats[i..].iter().filter(|x| role(&x.name) == Role::Coil).find_map(|x| s.targets.iter().find(|t| t.beat == x.name && t.tip.is_some()));
        let k = match (t.tip, r) {
            (Some(tp), _) if r == Role::Coil && i > 0 && (tp - last.goal_tip).len() < 1e-9 => last.clone(),
            (Some(tp), _) => solve(px, pq, feet, tp, t.dir.map(|d| d.norm()).unwrap_or_else(|| heur_dir(tp, px)), seed),
            (None, Role::Coil) => match ahead {
                Some(a) => {
                    let tp = a.tip.unwrap();
                    solve(px, pq, feet, tp, a.dir.map(|d| d.norm()).unwrap_or_else(|| heur_dir(tp, px)), seed)
                }
                None => last.clone(),
            },
            (None, Role::Commit) if keys.len() >= 2 => {
                let prev = keys[keys.len() - 2].goal_tip;
                let sd = (last.goal_tip - prev).flat().norm();
                let mut tp = last.goal_tip + sd * (0.18 * e) + v3(0.0, -0.03, 0.0);
                tp.y = tp.y.max(0.06);
                solve(px, pq, feet, tp, heur_dir(tp, px), seed)
            }
            (None, Role::Guard) => {
                let (tp, d) = guard_tip(px);
                solve(px, pq, feet, tp, d, seed)
            }
            _ => solve(px, pq, feet, last.goal_tip, heur_dir(last.goal_tip, px), seed),
        };
        via.push(vk);
        swing.push([(feet[0] - before[0]).len() > 0.02, (feet[1] - before[1]).len() > 0.02]);
        ends.push(ends[i] + b.frames);
        keys.push(k);
    }
    Plan { keys, ends, swing, via }
}

fn ease(name: &str, u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    if is_strike(name) {
        return u.powf(1.5);
    }
    match name {
        "follow" => 1.0 - (1.0 - u) * (1.0 - u),
        "recover" => u * u * u * (u * (u * 6.0 - 15.0) + 10.0),
        // the wind-up arrives at 80% and settles: the weight comes to rest before the hold
        // the wind-up brakes into the hold: a beta(3,4) velocity bell (peak at 40%) that arrives at 85% with zero
        // acceleration, so the drive decelerates the weapon over a long tail instead of slamming it into the hold
        "windup" | "cock" | "coil" | "anticipation" => {
            let x = (u / 0.85).min(1.0);
            x * x * x * (20.0 + x * (-45.0 + x * (36.0 - 10.0 * x)))
        }
        _ => smooth(u),
    }
}

struct Tg {
    rel: Vec<Q>,
    px: V3,
    pq: Q,
    arm: f64,
    spine: f64,
    /// leg drive gain: in a strike the legs turn the hips against the planted foot (the ground reaction), first
    legs: f64,
    swing: [Option<V3>; 2],
    swing_q: [Q; 2],
    role: Role,
    /// the weapon's target grip point and rotation in the chest frame (the arms as one muscle)
    reach: (V3, Q),
    /// target rates: per joint (child in parent frame), the weapon in the chest frame, the root (world)
    rel_w: Vec<V3>,
    reach_v: (V3, V3),
    root_v: (V3, V3),
    /// planted feet (a plant beat, not stepping) and where they are pinned (infinite static friction)
    planted: [bool; 2],
    pin: [Option<V3>; 2],
    /// the weapon tip bit the ground here: pinned (an inelastic impact) until the recovery lifts it
    bite: Option<V3>,
    root_k: f64,
    root_d: f64,
    ff: f64,
    /// the key pose's weapon acceleration in the chest frame (linear, angular)
    reach_a: (V3, V3),
    /// strength above human (recklessness)
    over: f64,
}

struct At {
    blocked: bool,
    legs_u: f64,
    rel: Vec<Q>,
    px: V3,
    pq: Q,
    reach: (V3, Q),
    beat: usize,
}

fn pose_at(m: &Model, s: &Spec, pl: &Plan, ft: f64) -> At {
    let nb = s.beats.len();
    let mut i = 0;
    while i + 1 < nb && ft >= pl.ends[i + 1] as f64 {
        i += 1;
    }
    let (a, b) = (&pl.keys[i], &pl.keys[i + 1]);
    let name = s.beats[i].name.as_str();
    let nf = s.beats[i].frames.max(1) as f64;
    let t = ft - pl.ends[i] as f64;
    let u = (t / nf).clamp(0.0, 1.0);
    // the kinetic chain: in a strike each link fires `chain` frames after the one before it (feet, hips, chest,
    // shoulder, elbow, wrist + weapon) and the body links settle half a step per link before the strike's end, so peak
    // speed runs from the body out to the weapon; the weapon link whips through to contact at full speed
    let chained = s.chain > 0.0 && is_strike(name);
    let w_raw = |k: f64| -> f64 {
        let early = if k <= 2.0 { HIP_SNAP } else { 0.5 };
        ((t - k * s.chain) / (nf - k * s.chain - (CHAIN_LINKS - k) * early * s.chain).max(1.0)).clamp(0.0, 1.0)
    };
    let coil = matches!(name, "windup" | "cock") && nf > 2.0 * COIL_LEAD;
    let w_at = |k: f64| -> f64 {
        if coil {
            let l = COIL_LEAD * (s.exaggeration).clamp(0.5, 1.5);
            return if k <= 2.0 { ease(name, (t / (nf - l)).clamp(0.0, 1.0)) } else { ease(name, ((t - l) / (nf - l)).clamp(0.0, 1.0)) };
        }
        if !chained {
            return ease(name, u);
        }
        // the legs and hips snap first and settle earliest (a full chain step per link before the strike's end:
        // the lead leg blocks the hips and their momentum goes up the chain); the arm links settle half a step each
        let early = if k <= 2.0 { HIP_SNAP } else { 0.5 };
        let uk = (t - k * s.chain) / (nf - k * s.chain - (CHAIN_LINKS - k) * early * s.chain).max(1.0);
        if k >= CHAIN_LINKS { ease(name, uk) } else { smooth(uk.clamp(0.0, 1.0)) }
    };
    // a via key (weapon_via) splits the beat's path in two, so a wind-up can raise the weapon over the head first
    let via = pl.via[i].as_ref();
    // a de Casteljau curve with the via as its control pose: smooth (the drive and its feed-forward never see a
    // corner), and every slerp is between nearby rotations, so nothing wraps past 180 deg
    let qm = |x: Q, v: Option<Q>, y: Q, w: f64| match v {
        Some(v) => x.slerp(v, w).slerp(v.slerp(y, w), w),
        None => x.slerp(y, w),
    };
    let rel: Vec<Q> = m.joints.iter().enumerate().map(|(j, jt)| qm(a.rel[j], via.map(|k| k.rel[j]), b.rel[j], w_at(link_of(jt.group)))).collect();
    let wr = w_at(1.0);
    let px = match via {
        Some(v) => a.px.lerp(v.px, wr).lerp(v.px.lerp(b.px, wr), wr),
        None => a.px.lerp(b.px, wr),
    };
    let pq = qm(a.pq, via.map(|k| k.pq), b.pq, wr);
    let tp = fk(m, px, pq, &rel);
    let (xc, qc) = tp[CHEST];
    let (xw, qw) = tp[WEAPON];
    let reach = (qc.conj().rot(xw + qw.rot(m.grip_r) - xc), (qc.conj() * qw).norm());
    // the hips' link has settled: the lead leg blocks them (a strike only)
    let blocked = chained && t >= nf - (CHAIN_LINKS - 1.0) * HIP_SNAP * s.chain;
    // the step lands on the legs' link: the lead foot plants first, so the hips drive off a planted leg
    let legs_u = if chained { w_raw(0.0) } else { u };
    At { rel, px, pq, reach, beat: i, blocked, legs_u }
}

fn targets_at(m: &Model, s: &Spec, pl: &Plan, ft: f64) -> Tg {
    let now = pose_at(m, s, pl, ft);
    // the key pose's own rates (finite difference over a quarter frame): the motors' damping chases these
    let d = 0.25;
    let nx = pose_at(m, s, pl, ft + d);
    let k = FPS / d;
    let i = now.beat;
    let (a, b) = (&pl.keys[i], &pl.keys[i + 1]);
    let name = s.beats[i].name.as_str();
    let c = s.commitment;
    let pr = &s.persona;
    let rk = 1.0 + 0.25 * pr.recklessness;
    // (arm, spine) drive gains; root (stiffness, damping) x the assist; ff = the planned braking of the weapon.
    // The coil is deliberate and braced (a still, loaded pose). The strike and the follow never brake: the mass goes
    // into the blow and carries past. The stumble and the recovery catch the balance.
    let (arm, spine, root_k, root_d, ff) = if is_strike(name) {
        // the hips drive hard toward their (leading) key, but nothing damps the blow
        // until the lead leg blocks them; then the planted leg and the ground hold the hips at their key and the
        // momentum goes up the chain instead of toppling the hips on past it
        let (rk_, rd_) = if now.blocked { (BLOCK_K, BLOCK_D) } else { (1.2, 0.1) };
        ((1.0 + 1.4 * c.min(1.0)) * rk, (1.0 + 0.6 * c.min(1.0)) * rk, rk_, rd_, 0.0)
    } else if name == "follow" {
        (1.0, 1.0, 0.3, 0.25, 0.0)
    } else if matches!(name, "hold" | "delay") {
        // the still beats brace harder: the arm and the spine catch the weapon's arrival and stand still, loaded
        (1.4 * HOLD_BRACE * rk, 1.2 * HOLD_BRACE * rk, 1.8 * HOLD_BRACE, 1.6 * HOLD_BRACE, 1.0)
    } else if role(name) == Role::Coil {
        (1.4, 1.2, 1.8, 1.6, 1.0)
    } else {
        (1.0, 1.0, 1.0, 1.0, 0.6)
    };
    let legs = if is_strike(name) { (1.0 + LEG_DRIVE * c.min(1.0)) * rk } else { 1.0 };
    let mut rel = now.rel.clone();
    if pr.rot > 0.0 {
        for (j, jt) in m.joints.iter().enumerate() {
            let free = m.grip_l.is_none() && jt.name.ends_with(".L") && jt.group.arm();
            if free || jt.group == Group::Neck {
                let amp = if free { 0.25 } else { 0.05 } * pr.rot;
                let (t1, t2) = twitch(ft, j);
                rel[j] = (rel[j] * Q::axis_angle(V3::X, amp * t1) * Q::axis_angle(V3::Z, amp * t2)).norm();
            }
        }
    }
    let pv = pose_at(m, s, pl, ft - d);
    let w1 = (nx.reach.1 * now.reach.1.conj()).log() * k;
    let w0 = (now.reach.1 * pv.reach.1.conj()).log() * k;
    let reach_a = ((nx.reach.0 - now.reach.0 * 2.0 + pv.reach.0) * (k * k), (w1 - w0) * k);
    let us = now.legs_u;
    let lift = 0.05 * m.h * (std::f64::consts::PI * us).sin();
    let mut swing = [None, None];
    let stepping = [pl.swing[i][0] && us < 1.0, pl.swing[i][1] && us < 1.0];
    for f in 0..2 {
        if stepping[f] {
            swing[f] = Some(a.feet[f].lerp(b.feet[f], smooth(us)) + UP * lift);
        }
    }
    Tg {
        rel_w: now.rel.iter().zip(&nx.rel).map(|(x, y)| (x.conj() * *y).log() * k).collect(),
        reach_v: ((nx.reach.0 - now.reach.0) * k, (now.reach.1.conj() * nx.reach.1).log() * k),
        root_v: ((nx.px - now.px) * k, (nx.pq * now.pq.conj()).log() * k),
        rel,
        px: now.px,
        pq: now.pq,
        reach: now.reach,
        arm,
        spine,
        legs,
        swing,
        swing_q: [a.feet_q[0].slerp(b.feet_q[0], smooth(us)), a.feet_q[1].slerp(b.feet_q[1], smooth(us))],
        role: role(name),
        // physically a foot is either stepping (guided on its arc) or planted; the spec's plant list only says
        // which beats the foot-slide check holds to 0.3 cm
        planted: [!stepping[0], !stepping[1]],
        pin: [None, None],
        bite: None,
        root_k,
        root_d,
        ff,
        reach_a,
        over: 1.0 + 0.6 * pr.recklessness,
    }
}

fn substep(m: &Model, bs: &mut [Rb], tg: &Tg, h: f64, dl: &mut [f64]) {
    // the arms carry the weapon's weight (feed-forward, internal: the chest takes the reaction)
    let wcarry = GRAV * h;
    bs[WEAPON].v -= wcarry;
    let r = m.segs[WEAPON].mass / m.segs[CHEST].mass;
    bs[CHEST].v += wcarry * r;
    let wm = &m.segs[WEAPON];
    let om = 20.0 * tg.arm;
    let (kp, ka) = (wm.mass * om * om, wm.inertia.x * om * om);
    // strength: the arms push at most 2.5 x body weight (FromSoft-strong; more for a reckless enemy), twist at most
    // that on a 0.6 m lever
    let fcap = (kp * 0.35).min(2.5 * tg.over * (m.mass_total - wm.mass) * 9.81);
    let tcap = (ka * 0.6).min(fcap * 0.6);
    if tg.ff > 0.0 {
        // the planned braking: the arms feed the key pose's acceleration forward (strength-capped), so the drive
        // decelerates the weapon into the hold instead of the hold catching an overshoot; the chest takes the reaction
        let (qc, mw, mc) = (bs[CHEST].q, wm.mass, m.segs[CHEST].mass);
        let mut dv = qc.rot(tg.reach_a.0) * (tg.ff * h);
        if dv.len() * mw > fcap * h {
            dv = dv.norm() * (fcap * h / mw);
        }
        bs[WEAPON].v += dv;
        bs[CHEST].v -= dv * (mw / mc);
        let dw = qc.rot(tg.reach_a.1) * (tg.ff * h);
        let (wq, ii) = (bs[WEAPON].q, bs[WEAPON].inv_i);
        let mut l = wq.rot(wq.conj().rot(dw).cmul(v3(1.0 / ii.x, 1.0 / ii.y, 1.0 / ii.z)));
        if l.len() > tcap * h {
            l = l.norm() * (tcap * h);
        }
        let (aw, ac) = (bs[WEAPON].iw(l), bs[CHEST].iw(l));
        bs[WEAPON].w += aw;
        bs[CHEST].w -= ac;
    }
    integrate(bs, GRAV, h);
    // 1. joint motors chase the key pose, strength-limited
    for (j, jt) in m.joints.iter().enumerate() {
        let g = if jt.group.arm() {
            tg.arm
        } else if jt.group == Group::Spine {
            tg.spine
        } else if jt.group.leg() {
            tg.legs
        } else {
            1.0
        };
        let target = if jt.group == Group::Grip { m.weld } else { tg.rel[j] };
        let phi = rel_err(bs, jt, target);
        turn(bs, Some(jt.parent), jt.child, phi, K::drive(jt.k * g * g, jt.tau * g, h), h);
    }
    // 1b. the arms as one muscle: an internal force and torque between the chest and the weapon (equal and
    // opposite, so momentum is kept), strength-limited; it moves the heavy weapon without a long light chain
    let goal = bs[CHEST].q * tg.reach.1;
    let phi = (goal * bs[WEAPON].q.conj()).log();
    turn(bs, Some(CHEST), WEAPON, phi, K::drive(ka, tcap, h), h);
    link(bs, Some(CHEST), tg.reach.0, WEAPON, m.grip_r, K::drive(kp, fcap, h), h, ONE);
    // 2. the weak root assist ("hand of god"): pelvis only, never the weapon
    let mt = m.mass_total;
    let rw2 = ROOT_W * ROOT_W * tg.root_k;
    link(bs, None, tg.px, PELVIS, V3::ZERO, K::soft(1.0 / (mt * rw2)), h, FLAT);
    link(bs, None, tg.px, PELVIS, V3::ZERO, K::soft(1.0 / (mt * ROOT_W * ROOT_W)), h, UP);
    let ka = m.balance_i * rw2;
    let phi = (tg.pq * bs[PELVIS].q.conj()).log();
    turn(bs, None, PELVIS, phi, K::drive(ka, ka * 0.5, h), h);
    // 3. a stepping foot follows its arc
    for f in 0..2 {
        if let Some(p) = tg.swing[f] {
            link(bs, None, p, m.foot[f], m.sole[f], K::soft(1.0 / (mt * 300.0)), h, ONE);
            let phi = (tg.swing_q[f] * bs[m.foot[f]].q.conj()).log();
            turn(bs, None, m.foot[f], phi, K::soft(1.0 / 200.0), h);
        }
    }
    // 4. limits, joints, the grip(s)
    for jt in &m.joints {
        limit(bs, jt, h);
    }
    // four Gauss-Seidel passes over the skeleton, the ground and the planted feet (infinite static friction:
    // a planted sole may lift and roll, never slide) keep the joints tight, so the baked clip plays back clean
    dl.iter_mut().for_each(|d| *d = 0.0);
    for _ in 0..4 {
        for jt in &m.joints {
            if jt.group == Group::Grip {
                // the hand holds the hilt: a weld in position AND angle. As a strength-capped motor the club
                // slipped 50-70 deg in the hand on the strike and the 0.4 kg hand spun between wrist and hilt
                link(bs, Some(jt.parent), jt.ap, jt.child, jt.ac, K::soft(1e-7), h, ONE);
                turn(bs, Some(jt.parent), jt.child, rel_err(bs, jt, m.weld), K::soft(1e-7), h);
            } else {
                link(bs, Some(jt.parent), jt.ap, jt.child, jt.ac, K::HARD, h, ONE);
            }
        }
        if let Some(gl) = m.grip_l {
            link(bs, Some(WEAPON), gl, HAND_L, V3::ZERO, K::soft(1e-6), h, ONE);
        }
        for (i, t) in m.touches.iter().enumerate() {
            dl[i] += ground(bs, t, h, true);
        }
        for f in 0..2 {
            if let Some(p) = tg.pin[f] {
                link(bs, None, p, m.foot[f], m.sole[f], K::HARD, h, FLAT);
            }
        }
        // the blade bit the ground: an inelastic impact, the tip stays where it bit until the recovery lifts it
        if let Some(p) = tg.bite {
            link(bs, None, p, WEAPON, m.tip, K::soft(1e-6), h, ONE);
        }
    }
    velocities(bs, h);
    for (j, jt) in m.joints.iter().enumerate() {
        let g = if jt.group.arm() { tg.arm } else if jt.group.leg() { tg.legs } else { 1.0 };
        let tw = if jt.group == Group::Grip { V3::ZERO } else { bs[jt.parent].q.rot(tg.rel_w[j]) };
        damp(bs, jt.parent, jt.child, 1.4 * jt.omega * g, h, jt.tau.max(jt.dtau) * g * h, tw);
    }
    let qc = bs[CHEST].q;
    damp(bs, CHEST, WEAPON, 2.6 * om, h, tcap * h, qc.rot(tg.reach_v.1));
    damp_lin(bs, CHEST, tg.reach.0, WEAPON, m.grip_r, 2.6 * om, h, fcap * h, qc.rot(tg.reach_v.0));
    damp_body(bs, PELVIS, tg.root_v.0, tg.root_v.1, 1.6 * ROOT_W * tg.root_d, 1.6 * ROOT_W * tg.root_d, h);
    let mut bite = false;
    for (i, t) in m.touches.iter().enumerate() {
        if dl[i] > 0.0 {
            ground_vel(bs, t, dl[i], h);
            bite |= t.body == WEAPON;
        }
    }
    // the blade bites into the earth: a plastic impact, no rubber bounce
    if bite {
        let w = &mut bs[WEAPON];
        w.v = w.v * 0.9;
        w.w = w.w * 0.9;
    }
}

#[derive(Clone, Debug)]
pub struct Frame {
    pub px: V3,
    pub pq: Q,
    pub rel: Vec<Q>,
    /// grip gaps (m): right hand to hilt, left hand to hilt
    pub grip: [f64; 2],
}

fn record(m: &Model, bs: &[Rb]) -> Frame {
    let gw = &m.joints[m.joints.len() - 1];
    let gl = m.grip_l.map(|g| (bs[WEAPON].at(g) - bs[HAND_L].x).len()).unwrap_or(0.0);
    Frame {
        px: bs[PELVIS].x,
        pq: canon(bs[PELVIS].q),
        rel: m.joints.iter().map(|jt| rel_of(bs, jt)).collect(),
        grip: [(bs[HAND_R].at(gw.ap) - bs[WEAPON].at(gw.ac)).len(), gl],
    }
}

/// Run the tracking simulation at 120 Hz (10 substeps) and sample 30 fps frames. Returns the frames and the
/// first frame the weapon touches the ground in a strike/follow beat.
pub fn simulate(m: &Model, s: &Spec, pl: &Plan) -> (Vec<Frame>, Option<usize>) {
    let total = *pl.ends.last().unwrap() as usize;
    let nsteps = total * STEPS_PER_FRAME;
    let k0 = &pl.keys[0];
    let mut bs = bodies(m, &fk(m, k0.px, k0.pq, &k0.rel));
    let h = 1.0 / (HZ * SUB as f64);
    let mut dl = vec![0.0; m.touches.len()];
    let pre = 48usize;
    let mut frames = Vec::new();
    let mut hit = None;
    let mut pins: [Option<V3>; 2] = [None, None];
    let hs = s.hitstop.unwrap_or(grammar(&s.weapon).hitstop) as usize;
    let mut bite: Option<(V3, usize)> = None;
    // WP_ANIMATOR_DEBUG=1 prints the keys and a target-vs-actual trace (tip, pelvis, feet) to stderr
    let dbg = std::env::var("WP_ANIMATOR_DEBUG").is_ok();
    let trace = std::env::var("WP_ANIMATOR_TRACE").is_ok();
    if dbg {
        let jl = |k: &Key| (3..6).map(|j| format!("{:?}", k.rel[j].log().arr().map(|x| (x * 100.0).round() / 100.0))).collect::<Vec<_>>().join(" ");
        for (i, k) in pl.keys.iter().enumerate() {
            eprintln!("arm key{i} {}", jl(k));
            if let Some(Some(v)) = pl.via.get(i) {
                eprintln!("arm via{i} {} tip {:?}", jl(v), v.tip.arr());
            }
        }
        for k in &pl.keys {
            eprintln!("key goal_tip {:?} tip {:?} px {:?}", k.goal_tip.arr().map(|x| (x * 100.0).round() / 100.0), k.tip.arr().map(|x| (x * 100.0).round() / 100.0), k.px.arr().map(|x| (x * 100.0).round() / 100.0));
        }
    }
    for si in 0..=(pre + nsteps) {
        let step = si as i64 - pre as i64;
        if step >= 0 && step as usize % STEPS_PER_FRAME == 0 {
            if dbg && (step as usize / STEPS_PER_FRAME) % 2 == 0 {
                let ft = step as f64 / HZ * FPS;
                let tg = targets_at(m, s, pl, ft);
                let tp = fk(m, tg.px, tg.pq, &tg.rel);
                let tt = tp[WEAPON].0 + tp[WEAPON].1.rot(m.tip);
                let at = bs[WEAPON].at(m.tip);
                let fr = bs[FOOT_R].at(m.sole[0]);
                let fl = bs[FOOT_L].at(m.sole[1]);
                let e = |v: V3| format!("{:6.2}{:6.2}{:6.2}", v.x, v.y, v.z);
                eprintln!("f{:3} tipT {} tip {} | pelT {} pel {} | fR {} fL {}", step as usize / STEPS_PER_FRAME, e(tt), e(at), e(tg.px), e(bs[PELVIS].x), e(fr), e(fl));
            }
            if trace {
                // where the tip speed comes from: the grip point's speed, then the weapon's spin split into the
                // forearm's spin, the wrist's (hand vs forearm) and the slip in the hand (weapon vs hand)
                let gw = &m.joints[m.joints.len() - 1];
                let (wb, hb, fb) = (&bs[WEAPON], &bs[HAND_R], &bs[HAND_R - 1]);
                let (tip, grip) = (wb.at(m.tip), wb.at(gw.ac));
                let vg = wb.v + wb.w.cross(grip - wb.x);
                let arm = tip - grip;
                let sp = |w: V3| w.cross(arm).len();
                let tgn = targets_at(m, s, pl, step as f64 / HZ * FPS);
                let e3 = |v: V3| format!("{:5.1}{:5.1}{:5.1}", v.x, v.y, v.z);
                eprintln!("p{:3} pelvis w tgt {} act {} | footR w {} footL w {} | chest w {} | err {:5.1} deg sw {:?} bite {}", step as usize / STEPS_PER_FRAME, e3(tgn.root_v.1), e3(bs[PELVIS].w), e3(bs[FOOT_R].w), e3(bs[FOOT_L].w), e3(bs[CHEST].w), (tgn.pq * bs[PELVIS].q.conj()).angle().to_degrees(), tgn.swing.map(|x| x.is_some()), bite.is_some());
                eprintln!("t{:3} tip {:5.1} grip {:5.1} | spin fore {:5.1} wrist {:5.1} slip {:5.1} | w {:5.1} slip_deg {:5.1}",
                    step as usize / STEPS_PER_FRAME, (wb.v + wb.w.cross(tip - wb.x)).len(), vg.len(), sp(fb.w), sp(hb.w - fb.w), sp(wb.w - hb.w),
                    wb.w.len(), (m.weld.conj() * rel_of(&bs, gw)).angle().to_degrees());
            }
            frames.push(record(m, &bs));
        }
        if step >= 0 && step as usize == nsteps {
            break;
        }
        let ft = step.max(0) as f64 / HZ * FPS;
        let mut tg = targets_at(m, s, pl, ft);
        for f in 0..2 {
            if tg.planted[f] {
                let p = bs[m.foot[f]].at(m.sole[f]);
                tg.pin[f] = Some(*pins[f].get_or_insert(p));
            } else {
                pins[f] = None;
            }
        }
        if let Some((p, f0)) = bite {
            let kp = fk(m, tg.px, tg.pq, &tg.rel);
            let want = kp[WEAPON].0 + kp[WEAPON].1.rot(m.tip);
            if want.y > p.y + 0.12 && step.max(0) as usize / STEPS_PER_FRAME >= f0 + hs {
                bite = None;
            } else {
                tg.bite = Some(p);
            }
        }
        for _ in 0..SUB {
            substep(m, &mut bs, &tg, h, &mut dl);
        }
        if step >= 0 && hit.is_none() && tg.role == Role::Commit {
            let touching = m.touches.iter().any(|t| t.body == WEAPON && t.pen(bs[WEAPON].x, bs[WEAPON].q) > -0.005);
            if touching {
                hit = Some((step as usize / STEPS_PER_FRAME + 1).min(total));
                bite = Some((bs[WEAPON].at(m.tip), step as usize / STEPS_PER_FRAME));
            }
        }
    }
    (frames, hit)
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub frames: Vec<Frame>,
    /// (name, first frame, end frame exclusive) in the baked timeline
    pub beats: Vec<(String, usize, usize)>,
    pub hit: usize,
    /// playback metadata: hold frame .0 for .1 extra frames (the motion itself is never frozen)
    pub hitstop: (usize, usize),
    /// per frame: [right, left] foot is planted
    pub planted: Vec<[bool; 2]>,
    /// the victim stand-in's feet, if the move aims at one
    pub victim: Option<V3>,
    pub windup_goal: V3,
    pub ground_hit: bool,
}

/// Bake: the sampled frames as they are. The hit-stop is playback metadata (hold frame `hitstop.0` for `hitstop.1`
/// extra frames): a baked freeze always pops on the frame after it, a playback freeze leaves the motion untouched.
/// The hit is where the tip passes through the victim, else where the blade bit the ground, else the strike's end.
pub fn bake(m: &Model, s: &Spec, pl: &Plan, frames: Vec<Frame>, ground: Option<usize>) -> Clip {
    let g = grammar(&s.weapon);
    let hs = s.hitstop.unwrap_or(match s.class.as_str() { "heavy" | "delayed" => 4, "quick" | "combo" => 2, _ => g.hitstop }) as usize;
    let strike_end = s.beats.iter().position(|b| role(&b.name) == Role::Commit).map(|i| pl.ends[i + 1] as usize).unwrap_or(0);
    let n = frames.len();
    let spans: Vec<(usize, usize)> = s.beats.iter().enumerate().filter(|(_, b)| role(&b.name) == Role::Commit).map(|(i, _)| (pl.ends[i] as usize, pl.ends[i + 1] as usize)).collect();
    let contact = s.victim.and_then(|v| {
        let tips: Vec<V3> = frames
            .iter()
            .map(|f| {
                let p = fk(m, f.px, f.pq, &f.rel);
                p[WEAPON].0 + p[WEAPON].1.rot(m.tip)
            })
            .collect();
        let (d, i) = victim_pass(&spans, &tips, v);
        (d < VICTIM_R + 0.06).then_some(i)
    });
    let hf = contact.or(ground).unwrap_or(strike_end).min(n - 1);
    let beats: Vec<(String, usize, usize)> = s.beats.iter().enumerate().map(|(i, b)| (b.name.clone(), pl.ends[i] as usize, pl.ends[i + 1] as usize)).collect();
    let beat_of = |f: usize| s.beats.iter().enumerate().position(|(i, _)| f < pl.ends[i + 1] as usize).unwrap_or(s.beats.len() - 1);
    let planted = (0..n)
        .map(|f| {
            let bi = beat_of(f);
            let p = s.plant.iter().any(|x| *x == s.beats[bi].name);
            [p && !pl.swing[bi][0], p && !pl.swing[bi][1]]
        })
        .collect();
    let wi = s.beats.iter().position(|b| b.name == "windup").map(|i| i + 1).unwrap_or(1).min(pl.keys.len() - 1);
    Clip { frames, beats, hit: hf, hitstop: (hf, hs), planted, windup_goal: pl.keys[wi].tip, ground_hit: ground.is_some(), victim: s.victim }
}

/// The closest the tip path comes to the victim's body axis (knees to head centre) over the given frame spans,
/// sampling each frame's chord (a fast tip moves ~0.7 m a frame). Returns (distance m, frame).
pub fn victim_pass(spans: &[(usize, usize)], tips: &[V3], v: V3) -> (f64, usize) {
    let (a, b) = (v + UP * 0.5, v + UP * VICTIM_HEAD);
    let ab = b - a;
    let seg_d = |p: V3| {
        let t = ((p - a).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
        (p - (a + ab * t)).len()
    };
    let mut best = (f64::MAX, 0usize);
    for &(f0, f1) in spans {
        for i in f0.max(1)..=f1.min(tips.len().saturating_sub(1)) {
            for k in 0..=6 {
                let d = seg_d(tips[i - 1].lerp(tips[i], k as f64 / 6.0));
                if d < best.0 {
                    best = (d, i);
                }
            }
        }
    }
    best
}

pub struct Checks {
    pub pass: bool,
    pub fails: Vec<String>,
    pub numbers: Vec<(&'static str, f64)>,
    pub score: Score,
}

/// What a metric is for: killing intent ("fishing" when out of band), the FromSoft standard (timing and the
/// animation principles), or physical sanity. Intent weighs 2 in the score, standard 1, sanity 0.5.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// the physics judge (Direction 4 item 7): counts for the FromSoft bar like a standard metric
    Physics,
    Intent,
    Standard,
    Sanity,
}

/// One measured metric against its norm band. `score` is 1 at the band's centre, 0.5 at its edge and 0 at twice
/// the half-width outside it (continuous: a clip only scores 1 sitting on the centre); `dist` is the shortfall
/// outside the band in half-widths (0 = in band). `frame`: where the metric is worst (the review flags it).
#[derive(Clone, Debug)]
pub struct Metric {
    pub name: &'static str,
    pub value: f64,
    pub band: Band,
    pub kind: Kind,
    pub intent: bool,
    pub score: f64,
    pub dist: f64,
    pub frame: Option<usize>,
    pub note: String,
}

#[derive(Clone, Debug, Default)]
pub struct Score {
    pub metrics: Vec<Metric>,
    /// the sum of the band shortfalls (0 = every metric in band)
    pub total: f64,
    /// 0..1: the mean score of the intent metrics (1 only with every one on its centre; 0 without a victim)
    pub intent: f64,
    /// 0..1: the weighted mean score of every metric (intent 2, standard 1, sanity 0.5)
    pub score: f64,
    /// the FromSoft bar: every intent and standard metric in band and score >= Norms::bar
    pub bar: bool,
    /// the intent bar: every intent metric in band (not "fishing")
    pub intent_bar: bool,
    /// numbers reported but not judged
    pub info: Vec<(&'static str, f64)>,
}

fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn rd3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// (score, dist) of a value against a band [lo, hi, centre]
pub fn band_score(x: f64, b: Band) -> (f64, f64) {
    let [lo, hi, c] = b;
    let side = if x >= c { hi - c } else { c - lo };
    let side = if side > 1e-9 { side } else { (hi - lo).max(1e-6) };
    let u = (x - c).abs() / side;
    if x >= lo && x <= hi { (1.0 - 0.5 * u.min(1.0), 0.0) } else { ((1.0 - 0.5 * u).max(0.0), (u - 1.0).max(1e-3)) }
}

fn put(v: &mut Vec<Metric>, name: &'static str, value: f64, band: Band, kind: Kind, frame: Option<usize>, note: String) {
    let value = if value.is_finite() { value } else { 1e6 };
    // a whole-frame count resolves to +-0.5 frame at 30 fps: inside that it sits on the centre
    let q = if name.starts_with("frames_") || name == "hitstop_frames" || name == "settle_frames" { 0.5 } else { 0.0 };
    let c = band[2];
    let x = if (value - c).abs() <= q { c } else { value - q * (value - c).signum() };
    let (score, _) = band_score(x, band);
    let (_, dist) = band_score(value, band);
    v.push(Metric { name, value: r2(value), band, kind, intent: kind == Kind::Intent, score: rd3(score), dist: rd3(dist), frame, note });
}

fn unit(d: V3) -> V3 {
    if d.len() < 1e-9 { V3::Z } else { d.norm() }
}

/// Score a clip against the standard: every metric as a band score, the weighted clip score and the bar.
pub fn score(m: &Model, s: &Spec, c: &Clip, nm: &Norms) -> Score {
    let mut v = Vec::new();
    let mut info = Vec::new();
    let poses: Vec<Vec<(V3, Q)>> = c.frames.iter().map(|f| fk(m, f.px, f.pq, &f.rel)).collect();
    let n = poses.len();
    let tips: Vec<V3> = poses.iter().map(|p| p[WEAPON].0 + p[WEAPON].1.rot(m.tip)).collect();
    let cls = s.class.as_str();
    let nb = |k: &str| nm.of(k, cls);
    // foot slide while planted
    for f in 0..2usize {
        let (mut worst, mut wf) = (0.0f64, 0usize);
        let mut anchor = None;
        for i in 0..n {
            let (x, q) = poses[i][m.foot[f]];
            let p = x + q.rot(m.sole[f]);
            if c.planted[i][f] {
                let a = *anchor.get_or_insert(p);
                let d = (p - a).flat().len();
                if d > worst {
                    (worst, wf) = (d, i);
                }
            } else {
                anchor = None;
            }
        }
        let side = if f == 0 { "R" } else { "L" };
        put(&mut v, if f == 0 { "foot_slide_cm_R" } else { "foot_slide_cm_L" }, worst * 100.0, nb("foot_slide_cm"), Kind::Sanity, Some(wf), format!("foot.{side} slides {:.2} cm while planted", worst * 100.0));
    }
    // joint pops: the weapon chain may snap; a free limb (free arm, neck, legs) popping is a fault
    let (mut pw, mut pwj, mut pwf, mut pf, mut pfj, mut pff) = (0.0f64, 0usize, 0usize, 0.0f64, 0usize, 0usize);
    for i in 1..n {
        for (j, jt) in m.joints.iter().enumerate() {
            if jt.group == Group::Grip {
                continue;
            }
            let a = (c.frames[i - 1].rel[j].conj() * c.frames[i].rel[j]).angle().to_degrees();
            let arm = matches!(jt.group, Group::Shoulder | Group::Elbow | Group::Wrist);
            if arm && (jt.name.ends_with(".R") || m.grip_l.is_some()) {
                if a > pw {
                    (pw, pwj, pwf) = (a, j, i);
                }
            } else if a > pf {
                (pf, pfj, pff) = (a, j, i);
            }
        }
    }
    put(&mut v, "weapon_pop_deg", pw, nb("weapon_pop_deg"), Kind::Sanity, Some(pwf), format!("{} turns {pw:.1} deg in frame {pwf}", m.joints[pwj].name));
    put(&mut v, "free_limb_pop_deg", pf, nb("free_limb_pop_deg"), Kind::Standard, Some(pff), format!("{} turns {pf:.1} deg in frame {pff}", m.joints[pfj].name));
    // weapon in hand
    let gr = c.frames.iter().map(|f| f.grip[0]).fold(0.0, f64::max);
    let gl = m.grip_l.map(|g| poses.iter().map(|p| ((p[WEAPON].0 + p[WEAPON].1.rot(g)) - p[HAND_L].0).len()).fold(0.0, f64::max)).unwrap_or(0.0);
    put(&mut v, "grip_gap_cm_R", gr * 100.0, nb("grip_gap_cm_R"), Kind::Sanity, None, format!("hand.R is {:.1} cm off the hilt", gr * 100.0));
    put(&mut v, "grip_gap_cm_L", gl * 100.0, nb("grip_gap_cm_L"), Kind::Sanity, None, format!("hand.L is {:.1} cm off the hilt", gl * 100.0));
    // timing by attack class (beat frames)
    let bf = |i: usize| s.beats[i].frames as f64;
    let nbt = s.beats.len();
    let first = s.beats.iter().position(|b| is_strike(&b.name)).unwrap_or(nbt.saturating_sub(1));
    let last = s.beats.iter().rposition(|b| is_strike(&b.name)).unwrap_or(first);
    let coil: Vec<usize> = (0..first).filter(|&i| role(&s.beats[i].name) == Role::Coil).collect();
    let wtot: f64 = coil.iter().map(|&i| bf(i)).sum();
    put(&mut v, "frames_windup", wtot, nb("frames_windup"), Kind::Standard, None, format!("the {cls} wind-up is {wtot} frames"));
    if let Some(di) = (0..first).find(|&i| s.beats[i].name == "delay") {
        let pre: f64 = coil.iter().filter(|&&i| i < di).map(|&i| bf(i)).sum();
        put(&mut v, "frames_delay", bf(di), nb("frames_delay"), Kind::Standard, None, format!("the hitch holds {} frames", bf(di)));
        let at = pre / (wtot - bf(di)).max(1.0);
        put(&mut v, "delay_at", at, nb("delay_at"), Kind::Standard, None, format!("the hitch comes {:.0}% into the wind-up's motion", at * 100.0));
    }
    let hb = (first..=last).find(|&i| is_strike(&s.beats[i].name) && c.hit >= c.beats[i].1 && c.hit < c.beats[i].2).unwrap_or(first);
    let lead = if s.chain > 0.0 { (s.chain * CHAIN_LINKS).round() } else { 0.0 };
    if cls == "combo" {
        let links: Vec<f64> = (first..=last).filter(|&i| is_strike(&s.beats[i].name)).map(bf).collect();
        let ml = links.iter().sum::<f64>() / links.len().max(1) as f64;
        put(&mut v, "frames_link", ml, nb("frames_link"), Kind::Standard, None, format!("a combo link takes {ml:.1} frames"));
    } else {
        let active = (bf(last) - lead).max(0.0);
        put(&mut v, "frames_active", active, nb("frames_active"), Kind::Standard, None, format!("the weapon's window after the {lead}-frame chain lead is {active} frames"));
    }
    let rec: f64 = (last + 1..nbt).map(bf).sum();
    put(&mut v, "frames_recovery", rec, nb("frames_recovery"), Kind::Standard, None, format!("the recovery is {rec} frames"));
    put(&mut v, "hitstop_frames", c.hitstop.1 as f64, nb("hitstop_frames"), Kind::Standard, None, format!("the hit-stop holds {} frames", c.hitstop.1));
    // measured motion
    let speed = |i: usize| if i == 0 || i >= n { 0.0 } else { (tips[i] - tips[i - 1]).len() * FPS };
    let peak = |a: usize, b: usize| (a.max(1)..b.min(n)).map(speed).fold(0.0, f64::max);
    let ws = coil.first().map(|&i| c.beats[i].1).unwrap_or(0).min(n - 1);
    let we = c.beats.get(first).map(|b| b.1).unwrap_or(n).min(n - 1).max(ws);
    let wu = coil.first().map(|&i| bf(i)).unwrap_or(1.0);
    let d0 = (c.windup_goal - tips[0]).len();
    let reached = (0..n).find(|&i| (tips[i] - c.windup_goal).len() < 0.1 * d0.max(1e-6)).unwrap_or(n);
    put(&mut v, "windup_reach_frac", reached as f64 / wu.max(1.0), nb("windup_reach_frac"), Kind::Sanity, Some(reached.min(n - 1)), format!("the tip reaches its wind-up pose in {reached} of {wu} frames"));
    let moving: Vec<usize> = coil.iter().copied().filter(|&i| !matches!(s.beats[i].name.as_str(), "hold" | "delay")).collect();
    let holds: Vec<usize> = coil.iter().copied().filter(|&i| matches!(s.beats[i].name.as_str(), "hold" | "delay")).collect();
    let vw = moving.iter().map(|&i| peak(c.beats[i].1, c.beats[i].2)).fold(0.0, f64::max);
    let sp = (first..=last).filter(|&i| is_strike(&s.beats[i].name)).map(|i| peak(c.beats[i].1, c.beats[i].2)).fold(0.0, f64::max);
    let fol = s.beats.iter().position(|b| b.name == "follow");
    let vs = sp.max(fol.map(|i| peak(c.beats[i].1, c.beats[i].2)).unwrap_or(0.0).min(sp * 2.0));
    info.push(("tip_peak_windup_mps", r2(vw)));
    info.push(("tip_peak_strike_mps", r2(vs)));
    // the hold is a still, loaded coil
    if !holds.is_empty() {
        let (mut ss, mut k, mut wf, mut wv) = (0.0, 0usize, 0usize, 0.0f64);
        for &h in &holds {
            let settle0 = if c.beats[h].2 - c.beats[h].1 >= 4 { 2 } else { 0 };
            for i in (c.beats[h].1 + 1 + settle0)..c.beats[h].2.min(n) {
                let x = speed(i);
                ss += x * x;
                k += 1;
                if x > wv {
                    (wv, wf) = (x, i);
                }
            }
        }
        let rms = (ss / k.max(1) as f64).sqrt();
        put(&mut v, "hold_still_mps", rms, nb("hold_still_mps"), Kind::Standard, Some(wf), format!("the hold drifts at {rms:.2} m/s RMS (peak {wv:.2} in frame {wf})"));
    }
    // the telegraph reads at 6 m: the angle the wind-up's tip travel subtends
    let (mut td, mut tf) = (0.0f64, ws);
    for i in ws..=we {
        let d = (tips[i] - tips[ws]).len();
        if d > td {
            (td, tf) = (d, i);
        }
    }
    let tdeg = td.atan2(6.0).to_degrees();
    put(&mut v, "telegraph_deg_6m", tdeg, nb("telegraph_deg_6m"), Kind::Standard, Some(tf), format!("the wind-up moves the tip {td:.2} m: {tdeg:.1} deg seen from 6 m"));
    // the wind-up loads from the hips: their share of the coil, and the hips start before the shoulder
    let jn = |name: &str| m.joints.iter().position(|j| j.name == name).unwrap_or(0);
    let js = jn("shoulder.R");
    let lq = |k: usize, i: usize| -> Q {
        match k {
            0 => poses[i][PELVIS].1,
            1 => poses[i][PELVIS].1.conj() * poses[i][CHEST].1,
            _ => c.frames[i].rel[js],
        }
    };
    if we > ws + 1 {
        let net = |k: usize, i: usize| (lq(k, ws).conj() * lq(k, i)).angle();
        let (h0, h1, h2) = (net(0, we), net(1, we), net(2, we));
        let share = (h0 + h1) / (h0 + h1 + h2).max(1e-6);
        let onset = |k: usize, tot: f64| (ws..=we).find(|&i| net(k, i) >= 0.2 * tot).unwrap_or(we);
        let oh = if h0.max(h1) < 0.05 { we } else if h0 >= h1 { onset(0, h0) } else { onset(1, h1) };
        let lead_f = onset(2, h2) as f64 - oh as f64;
        let drop = poses[ws][PELVIS].0.y - (ws..=we).map(|i| poses[i][PELVIS].0.y).fold(f64::MAX, f64::min);
        info.push(("windup_pelvis_drop_cm", r2(drop * 100.0)));
        put(&mut v, "windup_hip_share", share, nb("windup_hip_share"), Kind::Standard, None, format!("in the wind-up the hips turn {:.0} + the chest {:.0} deg against the shoulder's {:.0}", h0.to_degrees(), h1.to_degrees(), h2.to_degrees()));
        put(&mut v, "windup_hip_lead_frames", lead_f, nb("windup_hip_lead_frames"), Kind::Standard, Some(oh), format!("the shoulder starts loading {lead_f} frames after the hips"));
    }
    // spacing: no slow drift into the hold (the wind-up arrives fast or holds), and the strike accelerates late
    if let Some(&w0) = moving.first() {
        let (a, b) = (c.beats[w0].1, c.beats[w0].2.min(n));
        let k = ((0.2 * b.saturating_sub(a) as f64).ceil() as usize).max(1);
        let pk = peak(a, b).max(1e-6);
        let r = (b.saturating_sub(k)..b).map(speed).sum::<f64>() / k as f64 / pk;
        let drift = (r - 0.08).min(0.4 - r).max(0.0) / 0.32;
        put(&mut v, "spacing_drift_into_hold", drift, nb("spacing_drift_into_hold"), Kind::Standard, Some(b.saturating_sub(k)), format!("the last 20% of the wind-up runs at {:.0}% of its peak (hold < 8%, arrive > 40%, between = a drift)", r * 100.0));
    }
    {
        let (a, b) = (c.beats[hb].1, c.beats[hb].2.min(n));
        let pk = peak(a, b).max(1e-6);
        let k = ((0.3 * b.saturating_sub(a) as f64).ceil() as usize).max(1);
        let r = (a..(a + k).min(n)).map(speed).sum::<f64>() / k as f64 / pk;
        put(&mut v, "spacing_strike_late", r, nb("spacing_strike_late"), Kind::Standard, Some(a), format!("the first 30% of the blow runs at {:.0}% of its peak", r * 100.0));
    }
    // overshoot and settle after the blow (a combo: after its last link)
    let hit = c.hit.min(n - 1).max(1);
    let refr = if cls == "combo" { (c.beats[last].1.max(1)..c.beats[last].2.min(n)).fold(c.beats[last].1.max(1), |bi, i| if speed(i) > speed(bi) { i } else { bi }) } else { hit };
    let dir = unit(tips[refr] - tips[refr - 1]);
    let fend = fol.map(|i| c.beats[i].2).unwrap_or(n).min(n).max(refr + 1);
    let over = (refr..fend.min(n)).map(|i| (tips[i] - tips[refr]).dot(dir)).fold(0.0, f64::max);
    put(&mut v, "overshoot_m", over, nb("overshoot_m"), Kind::Standard, Some(refr), format!("the tip carries {over:.2} m past the blow"));
    let vref = speed(refr).max(speed((refr + 1).min(n - 1)));
    let settle = (refr + 1..n).find(|&i| speed(i) < 0.2 * vref).map(|i| i - refr).unwrap_or(n - refr);
    put(&mut v, "settle_frames", settle as f64, nb("settle_frames"), Kind::Standard, Some((refr + settle).min(n - 1)), format!("the tip settles {settle} frames after the blow"));
    // arcs: the tip path into the blow turns smoothly (no kink in its turn rate)
    let ang = |a: V3, b: V3| unit(a).dot(unit(b)).clamp(-1.0, 1.0).acos().to_degrees();
    let (mut kink, mut kf) = (0.0f64, we);
    let fast = 0.3 * vs / FPS;
    for i in (we + 1)..hit.min(n.saturating_sub(2)) {
        let (d1, d2, d3) = (tips[i] - tips[i - 1], tips[i + 1] - tips[i], tips[i + 2] - tips[i + 1]);
        if d1.len() > fast && d2.len() > fast && d3.len() > fast {
            let k = (ang(d2, d3) - ang(d1, d2)).abs();
            if k > kink {
                (kink, kf) = (k, i + 1);
            }
        }
    }
    put(&mut v, "arc_kink_deg", kink, nb("arc_kink_deg"), Kind::Standard, Some(kf), format!("the tip path's turn rate jumps {kink:.0} deg in frame {kf}"));
    // ground interpenetration on the baked (played-back) poses
    let (mut pb, mut pwp) = (0.0f64, 0.0f64);
    for p in &poses {
        for t in &m.touches {
            let d = t.pen(p[t.body].0, p[t.body].1);
            if t.body == WEAPON { pwp = pwp.max(d) } else { pb = pb.max(d) }
        }
    }
    put(&mut v, "ground_pen_cm_body", pb * 100.0, nb("ground_pen_cm_body"), Kind::Sanity, None, format!("the body sinks {:.1} cm into the ground", pb * 100.0));
    put(&mut v, "ground_pen_cm_weapon", pwp * 100.0, nb("ground_pen_cm_weapon"), Kind::Sanity, None, format!("the weapon sinks {:.1} cm into the ground", pwp * 100.0));
    judge(m, s, c, &poses, nm, &mut v);
    if let Some(vt) = c.victim {
        intent(m, s, c, &poses, &tips, vt, sp, vw, nm, &mut v);
    }
    info.push(("hit_frame", c.hit as f64));
    info.push(("frames", n as f64));
    info.push(("root_motion_m", r2((c.frames[n - 1].px - c.frames[0].px).flat().len())));
    let total = rd3(v.iter().map(|x| x.dist).sum::<f64>());
    let wt = |k: Kind| match k {
        Kind::Intent => 2.0,
        Kind::Standard => 1.0,
        Kind::Sanity => 0.5,
        Kind::Physics => 1.0,
    };
    let (num, den) = v.iter().fold((0.0, 0.0), |a, x| (a.0 + wt(x.kind) * x.score, a.1 + wt(x.kind)));
    let sc = rd3(num / f64::max(den, 1e-9));
    let im: Vec<f64> = v.iter().filter(|x| x.intent).map(|x| x.score).collect();
    let intent = if im.is_empty() { 0.0 } else { rd3(im.iter().sum::<f64>() / im.len() as f64) };
    let bar = c.victim.is_some() && v.iter().filter(|x| x.kind != Kind::Sanity).all(|x| x.dist <= 0.0) && sc >= nm.bar;
    let intent_bar = c.victim.is_some() && v.iter().filter(|x| x.intent).all(|x| x.dist <= 0.0);
    Score { metrics: v, total, intent, score: sc, bar, intent_bar, info }
}

/// human peak joint torque (N m at 75 kg): literature-level estimates, no ANIMATION_RULES.md source
fn human_torque(jt: &Joint) -> Option<f64> {
    match jt.group {
        Group::Spine => Some(if jt.name == "lumbar" { 220.0 } else { 180.0 }),
        Group::Neck => Some(40.0),
        Group::Shoulder => Some(110.0),
        Group::Elbow => Some(75.0),
        Group::Wrist => Some(18.0),
        _ => None,
    }
}

/// The physics judge (Direction 4 item 7) on the baked poses: the centre of mass over the support polygon (or a
/// planned step), planted feet exactly on the ground, implied joint torque within strength x recklessness (inverse
/// dynamics of each upper-body subtree; the impact frames are excluded), root motion carried by the foot plants.
fn judge(m: &Model, s: &Spec, c: &Clip, poses: &[Vec<(V3, Q)>], nm: &Norms, v: &mut Vec<Metric>) {
    let n = poses.len();
    if n < 3 {
        return;
    }
    let cls = s.class.as_str();
    let mt: f64 = m.segs.iter().map(|g| g.mass).sum();
    let com = |i: usize| poses[i].iter().zip(&m.segs).fold(V3::ZERO, |a, (p, g)| a + p.0 * g.mass) * (1.0 / mt);
    let sole = |i: usize, f: usize| {
        let (x, q) = poses[i][m.foot[f]];
        (x + q.rot(m.sole[f]), q)
    };
    // support: each planted (or about to land) foot as a heel-toe box, its convex hull on the ground
    let (mut worst, mut wf) = (0.0f64, 0usize);
    for i in 0..n {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for f in 0..2 {
            let j = if c.planted[i][f] { Some(i) } else { (i..n).find(|&k| c.planted[k][f]) };
            let Some(j) = j else { continue };
            let (p, q) = sole(j, f);
            let (fw, sd) = (q.rot(V3::Z).flat(), q.rot(V3::X).flat());
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let e = p + fw * (a * 0.07 * m.h) + sd * (b * 0.03 * m.h);
                pts.push((e.x, e.z));
            }
        }
        if pts.len() < 3 {
            continue;
        }
        pts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
        let mut hull: Vec<(f64, f64)> = Vec::new();
        for pass in 0..2 {
            let start = hull.len();
            let it: Vec<(f64, f64)> = if pass == 0 { pts.clone() } else { pts.iter().rev().copied().collect() };
            for p in it {
                while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
                    hull.pop();
                }
                hull.push(p);
            }
            hull.pop();
        }
        let g = com(i);
        let q = (g.x, g.z);
        let inside = hull.len() >= 3 && (0..hull.len()).all(|k| cross(hull[k], hull[(k + 1) % hull.len()], q) >= 0.0);
        if !inside {
            let d = (0..hull.len()).map(|k| {
                let (a, b) = (hull[k], hull[(k + 1) % hull.len()]);
                let (dx, dz) = (b.0 - a.0, b.1 - a.1);
                let t = (((q.0 - a.0) * dx + (q.1 - a.1) * dz) / (dx * dx + dz * dz).max(1e-12)).clamp(0.0, 1.0);
                ((q.0 - a.0 - t * dx).powi(2) + (q.1 - a.1 - t * dz).powi(2)).sqrt()
            }).fold(f64::MAX, f64::min);
            if d > worst {
                (worst, wf) = (d, i);
            }
        }
    }
    put(v, "com_support_cm", worst * 100.0, nm.of("com_support_cm", cls), Kind::Physics, Some(wf), format!("the centre of mass leaves the feet (or the planned step) by {:.1} cm in frame {wf}", worst * 100.0));
    // planted feet on the ground (not floating)
    let (mut fl, mut ff) = (0.0f64, 0usize);
    for i in 0..n {
        for f in 0..2 {
            if c.planted[i][f] {
                let y = sole(i, f).0.y.abs();
                if y > fl {
                    (fl, ff) = (y, i);
                }
            }
        }
    }
    put(v, "plant_float_cm", fl * 100.0, nm.of("plant_float_cm", cls), Kind::Physics, Some(ff), format!("a planted sole is {:.2} cm off the ground in frame {ff}", fl * 100.0));
    // root motion from the plants: the hips end where the feet carried them
    let mid = |i: usize| (sole(i, 0).0 + sole(i, 1).0) * 0.5;
    let drift = ((poses[n - 1][PELVIS].0 - mid(n - 1)) - (poses[0][PELVIS].0 - mid(0))).flat().len();
    put(v, "root_from_plants_cm", drift * 100.0, nm.of("root_from_plants_cm", cls), Kind::Physics, None, format!("the root ends {:.1} cm off where the foot plants carried it", drift * 100.0));
    // implied torque: Newton-Euler on each upper-body subtree from the baked poses (30 fps central differences)
    let nj = m.joints.len();
    let mut sub: Vec<Vec<usize>> = vec![Vec::new(); nj];
    for j in (0..nj).rev() {
        let mut b = vec![m.joints[j].child];
        for k in 0..nj {
            if m.joints[k].parent == m.joints[j].child {
                b.extend(sub[k].iter().copied());
            }
        }
        sub[j] = b;
    }
    let scale = (s.body.mass / 75.0) * s.body.strength * (1.0 + 1.5 * s.persona.recklessness.clamp(0.0, 1.0));
    let skip = |i: usize| i + 1 >= c.hit && i <= c.hit + 6;
    let g = v3(0.0, -9.81, 0.0);
    let (mut wr, mut wj, mut wfr) = (0.0f64, 0usize, 0usize);
    let iw = |q: Q, inn: V3, x: V3| q.rot(q.conj().rot(x).cmul(inn));
    for i in 1..n - 1 {
        if skip(i) {
            continue;
        }
        for (j, jt) in m.joints.iter().enumerate() {
            let Some(cap) = human_torque(jt) else { continue };
            let (xp, qp) = poses[i][jt.parent];
            let pj = xp + qp.rot(jt.ap);
            let mut tau = V3::ZERO;
            for &b in &sub[j] {
                let (x0, x1, x2) = (poses[i - 1][b].0, poses[i][b].0, poses[i + 1][b].0);
                let (q0, q1, q2) = (poses[i - 1][b].1, poses[i][b].1, poses[i + 1][b].1);
                let a = (x2 - x1 * 2.0 + x0) * (FPS * FPS);
                let (w0, w1) = ((q1 * q0.conj()).log() * FPS, (q2 * q1.conj()).log() * FPS);
                let (w, al) = ((w0 + w1) * 0.5, (w1 - w0) * FPS);
                let (ms, inn) = (m.segs[b].mass, m.segs[b].inertia);
                tau += (x1 - pj).cross((a - g) * ms) + iw(q1, inn, al) + w.cross(iw(q1, inn, w));
            }
            let r = tau.len() / (cap * scale);
            if r > wr {
                (wr, wj, wfr) = (r, j, i);
            }
        }
    }
    put(v, "torque_ratio", wr, nm.of("torque_ratio", cls), Kind::Physics, Some(wfr), format!("{} needs {:.1}x its strength allowance in frame {wfr}", m.joints[wj].name, wr));
}

/// Killing intent: the tip goes through the victim at its peak speed, the mass goes into the blow, the chain whips
/// out from the body, the eyes stay on the victim, the strike snaps after a readable wind-up, and the recovery can
/// be punished. A clip with any of these out of band is "fishing".
#[allow(clippy::too_many_arguments)]
fn intent(m: &Model, s: &Spec, c: &Clip, poses: &[Vec<(V3, Q)>], tips: &[V3], vt: V3, vs: f64, vw: f64, nm: &Norms, v: &mut Vec<Metric>) {
    let n = tips.len();
    let cls = s.class.as_str();
    let wc = if grammar(&s.weapon).class == "greatweapon" { "great" } else { "sword" };
    let spans: Vec<(usize, usize)> = c.beats.iter().filter(|b| role(&b.0) == Role::Commit).map(|b| (b.1, b.2)).collect();
    let (miss, at) = victim_pass(&spans, tips, vt);
    let sp = |i: usize| if i == 0 || i >= n { 0.0 } else { (tips[i] - tips[i - 1]).len() * FPS };
    let vc = sp(at).max(sp((at + 1).min(n - 1)));
    let out = (miss - VICTIM_R).max(0.0);
    put(v, "intent_miss_cm", out * 100.0, nm.of("intent_miss_cm", cls), Kind::Intent, Some(at), format!("the tip passes {:.0} cm outside the victim", out * 100.0));
    put(v, "intent_contact_mps", vc, nm.of("intent_contact_mps", wc), Kind::Intent, Some(at), format!("the tip meets the victim at {vc:.1} m/s"));
    // against the peak of the swing that makes the contact (a combo's other swings do not count)
    let cb = c.beats.iter().find(|b| is_strike(&b.0) && at >= b.1 && at <= b.2).cloned();
    let bp = cb.as_ref().map(|b| (b.1.max(1)..=b.2.min(n - 1)).map(sp).fold(0.0, f64::max)).unwrap_or(0.0);
    let vpk = if bp > 0.0 { bp } else { vs };
    put(v, "intent_contact_of_peak", vc / vpk.max(0.1), nm.of("intent_contact_of_peak", cls), Kind::Intent, Some(at), format!("the contact speed is {:.0}% of the swing's peak", 100.0 * vc / vpk.max(0.1)));
    // the body's centre of mass (the weapon excluded) travels toward the victim over the commit beats
    let mass: Vec<f64> = m.segs.iter().enumerate().map(|(i, sg)| if i == WEAPON { 0.0 } else { sg.mass }).collect();
    let mt: f64 = mass.iter().sum();
    let com = |i: usize| poses[i].iter().zip(&mass).fold(V3::ZERO, |a, (p, &w)| a + p.0 * w) * (1.0 / mt);
    let s0 = spans.first().map(|x| x.0).unwrap_or(0).min(n - 1);
    let s1 = spans.last().map(|x| x.1).unwrap_or(n).min(n - 1);
    let dir = unit((vt - com(s0)).flat());
    let push = (s0..=s1).map(|i| (com(i) - com(s0)).dot(dir)).fold(f64::MIN, f64::max);
    put(v, "intent_com_push_m", push, nm.of("intent_com_push_m", cls), Kind::Intent, None, format!("the centre of mass moves {:.0} cm toward the victim", push * 100.0));
    // the chain, in the blow that lands: each link's own rotation (the hips in the world, the chest on the hips, then
    // the weapon arm's shoulder, elbow and wrist joints) peaks in order, body out to weapon, 1-2 frames apart
    let (f0, f1) = cb.as_ref().map(|b| (b.1, b.2)).or_else(|| c.beats.iter().find(|b| is_strike(&b.0)).map(|b| (b.1, b.2))).unwrap_or((s0, s1));
    let jn = |nm: &str| m.joints.iter().position(|j| j.name == nm).unwrap_or(0);
    let (js, je, jw) = (jn("shoulder.R"), jn("elbow.R"), jn("wrist.R"));
    let link_q = |k: usize, i: usize| -> Q {
        match k {
            0 => poses[i][PELVIS].1,
            1 => poses[i][PELVIS].1.conj() * poses[i][CHEST].1,
            2 => c.frames[i].rel[js],
            3 => c.frames[i].rel[je],
            _ => c.frames[i].rel[jw],
        }
    };
    let ang = |k: usize, i: usize| (link_q(k, i - 1).conj() * link_q(k, i)).angle();
    let lo = f0.max(1);
    let hi = f1.min(n - 1).max(lo);
    let peak_t: Vec<usize> = (0..5).map(|k| (lo..=hi).fold(lo, |best, i| if ang(k, i) > ang(k, best) { i } else { best })).collect();
    let inv = peak_t.windows(2).map(|p| p[0] as f64 - p[1] as f64).fold(0.0, f64::max);
    put(v, "intent_chain_inversion_frames", inv, nm.of("intent_chain_inversion_frames", cls), Kind::Intent, Some(peak_t[4]), format!("peak speeds (hips, chest, upper arm, forearm, hand) at frames {peak_t:?}"));
    let lag = (peak_t[4] as f64 - peak_t[0] as f64) / 4.0;
    put(v, "chain_lag_frames", lag, nm.of("chain_lag_frames", cls), Kind::Standard, Some(peak_t[0]), format!("the chain's links fire {lag:.2} frames apart on average"));
    // the eyes stay on the victim's head (not in a flail)
    let target = vt + UP * VICTIM_HEAD;
    let gz: Vec<(usize, f64)> = (0..n)
        .filter(|&i| !c.beats.iter().any(|b| i >= b.1 && i < b.2 && b.0.starts_with("flail")))
        .map(|i| {
            let (hx, hq) = poses[i][HEAD];
            (i, hq.rot(V3::Z).dot(unit(target - hx)).clamp(-1.0, 1.0).acos().to_degrees())
        })
        .collect();
    let gmean = gz.iter().map(|g| g.1).sum::<f64>() / gz.len().max(1) as f64;
    let (gf, gmax) = gz.iter().cloned().fold((0, 0.0), |a, g| if g.1 > a.1 { g } else { a });
    put(v, "intent_gaze_mean_deg", gmean, nm.of("intent_gaze_mean_deg", cls), Kind::Intent, None, format!("the head is {gmean:.0} deg off the victim on average"));
    put(v, "intent_gaze_max_deg", gmax, nm.of("intent_gaze_max_deg", cls), Kind::Intent, Some(gf), format!("the head turns up to {gmax:.0} deg off the victim (frame {gf})"));
    let ratio = vs / vw.max(0.1);
    put(v, "intent_strike_windup_ratio", ratio, nm.of("intent_strike_windup_ratio", cls), Kind::Intent, None, format!("the strike is {ratio:.1}x the wind-up's tip speed"));
    // the punish window: the frames from the hit until the recovery's cancel window opens
    let cf = nm.of("cancel_frac", cls)[2].clamp(0.0, 1.0);
    let rb = nm.of("frames_recovery", cls);
    let lastb = c.beats.iter().rposition(|b| is_strike(&b.0)).map(|i| c.beats[i].1).unwrap_or(0);
    let punish = n.saturating_sub(c.hit.max(lastb) + 1) as f64 * cf;
    put(v, "intent_punish_frames", punish, [cf * rb[0], cf * rb[1], cf * rb[2]], Kind::Intent, Some(c.hit.min(n - 1)), format!("{punish:.1} frames to punish before the cancel window ({:.0}% of the recovery)", cf * 100.0));
}

/// The gates as a FAIL list (from score): an out-of-band intent metric reads "fishing: ...".
pub fn check(m: &Model, s: &Spec, c: &Clip, nm: &Norms) -> Checks {
    let sc = score(m, s, c, nm);
    let fails: Vec<String> = sc
        .metrics
        .iter()
        .filter(|x| x.dist > 0.0)
        .map(|x| format!("{}{}: {} (band {}..{})", if x.intent { "fishing: " } else { "" }, x.name, x.note, r2(x.band[0]), r2(x.band[1])))
        .collect();
    let mut numbers: Vec<(&'static str, f64)> = sc.metrics.iter().map(|x| (x.name, x.value)).collect();
    numbers.extend(sc.info.iter().cloned());
    if c.victim.is_some() {
        numbers.push(("intent_score", sc.intent));
    }
    numbers.push(("score", sc.score));
    numbers.push(("norm_distance", sc.total));
    Checks { pass: fails.is_empty(), fails, numbers, score: sc }
}

pub struct Solved {
    pub model: Model,
    pub plan: Plan,
    pub clip: Clip,
    pub checks: Checks,
    pub digest: String,
}

pub fn digest(c: &Clip) -> String {
    let mut hsh: u64 = 0xcbf29ce484222325;
    let mut eat = |x: f64| {
        for b in x.to_bits().to_le_bytes() {
            hsh ^= b as u64;
            hsh = hsh.wrapping_mul(0x100000001b3);
        }
    };
    for f in &c.frames {
        f.px.arr().iter().for_each(|&x| eat(x));
        f.pq.arr().iter().for_each(|&x| eat(x));
        for q in &f.rel {
            q.arr().iter().for_each(|&x| eat(x));
        }
    }
    format!("{hsh:016x}")
}


/// Solve a spec and score it against a norms table. Pure and fast (~80 ms): a tuner may call it many times.
/// Solve, then the aim pass: measure where the tip really passed the victim (the physics lags and drifts off the
/// key), shift the strike key that made the pass by that miss and solve once more; keep the closer of the two.
/// Pure: the same spec gives the same two solves.
pub fn run_with(s: &Spec, nm: &Norms) -> Solved {
    let first = solve_once(s, nm);
    let Some((shift, beat)) = aim_shift(&first, s) else { return first };
    let mut s2 = s.clone();
    let Some(t) = s2.targets.iter_mut().find(|t| t.beat == beat && t.tip.is_some()) else { return first };
    t.tip = t.tip.map(|p| p + shift);
    let second = solve_once(&s2, nm);
    // keep the aimed solve only if the whole clip scores better (aim must not cost the blow its speed)
    if second.checks.score.total < first.checks.score.total { second } else { first }
}

/// the aim correction: (the shift that brings the tip's closest pass inside the victim, the strike beat to move)
fn aim_shift(sol: &Solved, s: &Spec) -> Option<(V3, String)> {
    let v = s.victim?;
    let (m, c) = (&sol.model, &sol.clip);
    let tips: Vec<V3> = c.frames.iter().map(|f| fk(m, f.px, f.pq, &f.rel)).map(|p| p[WEAPON].0 + p[WEAPON].1.rot(m.tip)).collect();
    let spans: Vec<(usize, usize)> = c.beats.iter().filter(|b| role(&b.0) == Role::Commit).map(|b| (b.1, b.2)).collect();
    let (d, at) = victim_pass(&spans, &tips, v);
    // an aim error is a few cm of physics lag; a blow that falls far short is fishing, and aim never rescues it
    if d <= VICTIM_R * AIM_INSIDE || d > VICTIM_R + AIM_MAX || at == 0 {
        return None;
    }
    let (a, b) = (v + UP * 0.5, v + UP * VICTIM_HEAD);
    let p = tips[at];
    let q = a + (b - a) * ((p - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
    let gap = q - p;
    let shift = gap * ((gap.len() - VICTIM_R * AIM_INSIDE) / gap.len().max(1e-9));
    // the strike beat that made the pass, or the last strike with a tip key before it
    let beat = c.beats.iter().filter(|x| x.1 <= at && is_strike(&x.0) && s.targets.iter().any(|t| t.beat == x.0 && t.tip.is_some())).last()?.0.clone();
    Some((shift, beat))
}

fn solve_once(s: &Spec, nm: &Norms) -> Solved {
    let mut model = mannequin(&s.body, &s.weapon);
    apply_persona(&mut model, &s.persona);
    let t0 = std::time::Instant::now();
    let mut plan = plan(&model, s);
    let t1 = t0.elapsed().as_secs_f64() * 1e3;
    let (frames, hit) = if s.core == "physics" {
        simulate(&model, s, &plan)
    } else {
        super::kine::shape_keys(&model, s, &mut plan);
        super::kine::animate(&model, s, &plan)
    };
    if std::env::var("WP_KDBG").is_ok() {
        eprintln!("solve {}: plan {t1:.1} ms, motion {:.1} ms", s.name, t0.elapsed().as_secs_f64() * 1e3 - t1);
    }
    let clip = bake(&model, s, &plan, frames, hit);
    let checks = check(&model, s, &clip, nm);
    let digest = digest(&clip);
    Solved { model, plan, clip, checks, digest }
}
