//! Laws: where the lessons act (lessons.rs holds the files). A `Laws` is the lesson library turned into numbers,
//! a `Bound` is those numbers bound to one rig's bones. The bake (beats.rs) calls into it at fixed places:
//!
//!   1. `hands`     a hand at rest is curled, fingers are tied by their tendons, the palm cups     (before the solve)
//!   2. `life`      breath, sway, a faint drift in every joint, blinks and eye darts               (before the solve)
//!   3. `cushion`   sudden changes of speed are taken up, stops overshoot a little and settle      (after the solve)
//!   4. `unflip`    a one-frame spike is taken out                                                 (after the solve)
//!   5. `lock`      hinges stay hinges, joints stay in their ranges; a reaching limb is aimed again (last)
//!
//! and the check (check.rs) calls `detect`, which looks at the finished frames for what no lock can put right:
//! a body that holds still, a dead stop, a limb that moves alone, a strike the body does not lead, a lean past
//! the feet that goes on too long. `Laws::none()` switches all of it off (the Crucible's raw pass).
use super::beats::Baked;
use super::lessons::{fits, Lesson, Library};
use super::rig::{Pose, Rig, World};
use super::solve::{hull, outside, two_bone, Ik};
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

fn num(l: &Lesson, k: &str, d: f32) -> f32 {
    l.with.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(d)
}

fn list<const N: usize>(v: Option<&serde_json::Value>, d: [f32; N]) -> [f32; N] {
    let mut o = d;
    if let Some(a) = v.and_then(|x| x.as_array()) {
        for (i, x) in a.iter().take(N).enumerate() {
            o[i] = x.as_f64().map(|x| x as f32).unwrap_or(d[i]);
        }
    }
    o
}

#[derive(Clone)]
pub struct Hinge {
    pub id: u32,
    pub on: Vec<String>,
    pub axis: usize,
    pub dir: f32,
    pub mirror: bool,
    pub back: f32,
    pub side: f32,
    pub max: Vec<f32>,
}

#[derive(Clone)]
pub struct Range {
    pub id: u32,
    pub on: Vec<String>,
    pub lim: [Option<[f32; 2]>; 3],
    pub slack: Option<f32>,
    pub mirror: bool,
}

#[derive(Clone, Copy)]
pub struct Flip {
    pub id: u32,
    pub step: f32,
    pub ratio: f32,
    pub speed: f32,
}

#[derive(Clone, Copy)]
pub struct Floor {
    pub id: u32,
    pub margin_mm: f32,
}

#[derive(Clone, Copy)]
pub struct FootLock {
    pub id: u32,
    pub slide_mm: f32,
    pub turn_deg: f32,
}

#[derive(Clone, Copy)]
pub struct Support {
    pub id: u32,
    pub margin_cm: f32,
    pub frames: f32,
    pub waiver_s: f32,
}

#[derive(Clone, Copy)]
pub struct Life {
    pub id: u32,
    pub still: f32,
    pub breath: f32,
    pub rate: f32,
    pub sway_mm: f32,
    pub tremor: f32,
    pub blink: [f32; 2],
    pub dart: [f32; 2],
    pub dart_deg: f32,
    pub lid_deg: f32,
}

#[derive(Clone, Copy)]
pub struct Ripple {
    pub id: u32,
    pub twist: f32,
    pub cross: f32,
    pub side: f32,
    pub bend: f32,
    pub pelvis: f32,
    pub kick: f32,
    pub hip: f32,
    pub lean: f32,
}

#[derive(Clone, Copy)]
pub struct Cushion {
    pub id: u32,
    pub gain: f32,
    pub settle: f32,
    pub spike: f32,
    pub min: f32,
    pub follow: f32,
}

#[derive(Clone, Copy)]
pub struct HandRest {
    pub id: u32,
    /// index, middle, ring, little: knuckle, middle joint, tip joint, degrees
    pub finger: [[f32; 3]; 4],
    /// the thumb's three bones, [x, y, z] each, y and z as "closing is positive"
    pub thumb: [[f32; 3]; 3],
    pub full: [f32; 3],
}

#[derive(Clone, Copy)]
pub struct Tendon {
    pub id: u32,
    pub tip: [f32; 2],
    pub give: f32,
    pub apart: [f32; 3],
}

#[derive(Clone, Copy)]
pub struct Cup {
    pub id: u32,
    pub palm: [f32; 4],
    pub roll: [f32; 4],
}

#[derive(Clone, Copy)]
pub struct Whip {
    pub id: u32,
    pub lag: [f32; 3],
    pub swing: [f32; 3],
    pub amount: f32,
}

#[derive(Clone, Copy)]
pub struct Strike {
    pub id: u32,
    pub speed: f32,
    pub body: f32,
    pub window: f32,
}

/// The lesson library as numbers. Every field is empty or None when no lesson asks for it
#[derive(Clone, Default)]
pub struct Laws {
    pub hinges: Vec<Hinge>,
    pub ranges: Vec<Range>,
    pub flip: Option<Flip>,
    pub floor: Option<Floor>,
    pub foot: Option<FootLock>,
    pub support: Option<Support>,
    pub life: Option<Life>,
    pub ripple: Option<Ripple>,
    pub cushion: Option<Cushion>,
    pub rest: Option<HandRest>,
    pub tendon: Option<Tendon>,
    pub cup: Option<Cup>,
    pub whip: Option<Whip>,
    pub strike: Option<Strike>,
    /// id -> (name, what it says, the cure)
    pub info: BTreeMap<u32, (String, String, String)>,
    /// no lessons on purpose (the Crucible's raw pass): not even the rig file's limits hold a bone
    pub raw: bool,
}

impl Laws {
    /// No lessons at all: the solver as it is without them (the Crucible's raw pass, to see what it would do)
    pub fn none() -> Laws {
        Laws { raw: true, ..Laws::default() }
    }

    pub fn from(lib: &Library) -> Laws {
        let mut w = Laws::default();
        for l in &lib.lessons {
            w.info.insert(l.id, (l.name.clone(), l.says.clone(), l.cure.clone()));
            let g = |k: &str| l.with.get(k);
            match l.rule.as_str() {
                "hinge" => {
                    let axis = match g("axis").and_then(|x| x.as_str()) {
                        Some("y") => 1,
                        Some("z") => 2,
                        _ => 0,
                    };
                    let max = match g("max") {
                        Some(v) if v.is_array() => v.as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(160.0) as f32).collect()).unwrap_or_default(),
                        Some(v) => vec![v.as_f64().unwrap_or(160.0) as f32],
                        None => vec![160.0],
                    };
                    w.hinges.push(Hinge { id: l.id, on: l.on.clone(), axis, dir: if num(l, "dir", 1.0) < 0.0 { -1.0 } else { 1.0 }, mirror: g("mirror").and_then(|x| x.as_bool()).unwrap_or(false), back: num(l, "back", 0.0), side: num(l, "side", 3.0), max });
                }
                "range" => {
                    let ax = |k: &str| g(k).map(|v| list(Some(v), [0.0f32; 2]));
                    w.ranges.push(Range { id: l.id, on: l.on.clone(), lim: [ax("x"), ax("y"), ax("z")], slack: g("slack").and_then(|x| x.as_f64()).map(|x| x as f32), mirror: g("mirror").and_then(|x| x.as_bool()).unwrap_or(false) });
                }
                "flip" => w.flip = Some(Flip { id: l.id, step: num(l, "step", 25.0), ratio: num(l, "ratio", 2.5), speed: num(l, "speed", 60.0) }),
                "floor" => w.floor = Some(Floor { id: l.id, margin_mm: num(l, "margin_mm", 2.0) }),
                "foot-lock" => w.foot = Some(FootLock { id: l.id, slide_mm: num(l, "slide_mm", 10.0), turn_deg: num(l, "turn_deg", 2.0) }),
                "support" => w.support = Some(Support { id: l.id, margin_cm: num(l, "margin_cm", 1.5), frames: num(l, "frames", 2.0), waiver_s: num(l, "waiver_s", 0.6) }),
                "life" => w.life = Some(Life { id: l.id, still: num(l, "still", 3.0), breath: num(l, "breath", 0.35), rate: num(l, "rate", 14.0), sway_mm: num(l, "sway_mm", 2.5), tremor: num(l, "tremor", 0.03), blink: list(g("blink"), [2.5, 5.5]), dart: list(g("dart"), [0.7, 2.2]), dart_deg: num(l, "dart_deg", 0.5), lid_deg: num(l, "lid_deg", 12.4) }),
                "ripple" => w.ripple = Some(Ripple { id: l.id, twist: num(l, "twist", 14.0), cross: num(l, "cross", 8.0), side: num(l, "side", 6.0), bend: num(l, "bend", 5.0), pelvis: num(l, "pelvis", 0.25), kick: num(l, "kick", 10.0), hip: num(l, "hip", 10.0), lean: num(l, "lean", 12.0) }),
                "cushion" => w.cushion = Some(Cushion { id: l.id, gain: num(l, "gain", 0.7), settle: num(l, "settle", 8.0).max(2.0), spike: num(l, "spike", 0.65), min: num(l, "min", 0.8), follow: num(l, "follow", 0.12) }),
                "hand-rest" => w.rest = Some(HandRest { id: l.id, finger: [list(g("index"), [14.0, 22.0, 10.0]), list(g("middle"), [18.0, 27.0, 12.0]), list(g("ring"), [23.0, 32.0, 15.0]), list(g("pinky"), [28.0, 37.0, 18.0])], thumb: {
                    let d = [[5.6, 10.6, 5.9], [0.0, 6.6, 1.7], [0.0, 8.3, 1.7]];
                    let a = g("thumb").and_then(|x| x.as_array());
                    [list(a.and_then(|a| a.first()), d[0]), list(a.and_then(|a| a.get(1)), d[1]), list(a.and_then(|a| a.get(2)), d[2])]
                }, full: list(g("full"), [75.0, 95.0, 60.0]) }),
                "tendon" => w.tendon = Some(Tendon { id: l.id, tip: list(g("tip"), [0.4, 0.72]), give: num(l, "give", 6.0), apart: list(g("apart"), [70.0, 45.0, 35.0]) }),
                "cup" => w.cup = Some(Cup { id: l.id, palm: list(g("palm"), [3.0, 2.0, 11.0, 20.0]), roll: list(g("roll"), [0.0, 0.0, 6.0, 12.0]) }),
                "whip" => w.whip = Some(Whip { id: l.id, lag: list(g("lag"), [2.0, 3.0, 4.0]), swing: list(g("swing"), [10.0, 6.0, 8.0]), amount: num(l, "amount", 0.8) }),
                "strike" => w.strike = Some(Strike { id: l.id, speed: num(l, "speed", 2.5), body: num(l, "body", 1.2), window: num(l, "window", 12.0) }),
                _ => {}
            }
        }
        w
    }

    /// The lessons that are in `assets/lessons/` now
    pub fn current() -> Laws {
        Laws::from(&super::lessons::library())
    }

    pub fn is_none(&self) -> bool {
        self.info.is_empty()
    }
}

/// A lock that held a bone back: the lesson, the bone, by how many degrees
#[derive(Clone, Debug)]
pub struct Held {
    pub lesson: u32,
    pub bone: usize,
    pub deg: f32,
}

/// Something in the finished frames that breaks a lesson
pub struct Broken {
    pub lesson: u32,
    /// the fail line ("stiff forearm.L", "stop hand.R at frame 31")
    pub fail: String,
    pub hint: String,
}

struct HingeB {
    id: u32,
    /// the axis the bend is positive about (rest-world, signed)
    h: Vec3,
    axis: usize,
    back: f32,
    side: f32,
    max: f32,
}

struct RangeB {
    id: u32,
    lim: [[f32; 2]; 3],
    /// how far past it a reaching limb may go (radians): only when the range is the rig file's own
    slack: f32,
}

const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];

/// The bones of one hand's fingers: `[finger][joint]`, joint 0 the palm bone
struct HandB {
    side: f32,
    /// the hand's own bone
    hand: Option<usize>,
    bone: [[Option<usize>; 4]; 5],
    role: [[String; 4]; 5],
    /// the axis each finger bone closes about (closing is a positive turn), square to the bone
    axis: [[Vec3; 4]; 5],
}

/// The laws bound to one rig
pub struct Bound {
    pub laws: Laws,
    hinge: Vec<Option<HingeB>>,
    range: Vec<Option<RangeB>>,
    /// the faint drift of each bone, degrees (0: a helper that only follows, or a bone the solver places)
    amp: Vec<f32>,
    /// the drift turns this bone about z only (a finger joint)
    curl: Vec<bool>,
    /// the bones the cushion acts on (the body, not fingers, toes, a face or helpers)
    body: Vec<bool>,
    /// helper bones that a rig's drivers move
    pub driven: Vec<bool>,
    hands: Vec<HandB>,
    lids: Vec<usize>,
    eyes: Vec<usize>,
    /// per bone, the limb end (a contact's or a hand's bone) whose chain it is in
    limb: Vec<Option<usize>>,
    spine: Vec<usize>,
}

fn kind(role: &str) -> &str {
    role.split('.').next().unwrap_or("")
}

fn is_right(role: &str) -> bool {
    role.ends_with(".R")
}

/// A turn about the hinge `h` and what is left off it: (bend, the rest's axis, the rest's angle), radians
fn hinge_split(q: Quat, h: Vec3) -> (f32, Vec3, f32) {
    let q = if q.w < 0.0 { -q } else { q };
    let s = Vec3::new(q.x, q.y, q.z).dot(h);
    let tw = if s * s + q.w * q.w < 1e-12 { Quat::IDENTITY } else { Quat::from_xyzw(h.x * s, h.y * s, h.z * s, q.w).normalize() };
    let mut rem = q * tw.inverse();
    if rem.w < 0.0 {
        rem = -rem;
    }
    let (ax, al) = rem.to_axis_angle();
    (2.0 * s.atan2(q.w), ax, al)
}

/// The last degrees before a joint's limit give way more and more slowly (radians)
const BAND: f32 = 0.087;

/// A soft stop at both ends of a range: inside it nothing changes until `band` before a limit; from there the
/// value nears the limit and never passes it. A joint that is driven into its limit slows into it
fn soft_clamp(x: f32, lo: f32, hi: f32, band: f32) -> f32 {
    let b = band.min((hi - lo) / 3.0).max(1e-5);
    if x > hi - b {
        hi - b * (-(x - (hi - b)) / b).exp()
    } else if x < lo + b {
        lo + b * ((x - (lo + b)) / b).exp()
    } else {
        x
    }
}

/// The small turn from `a` to `b`, degrees (exact for tiny angles, where acos of a dot product is not)
pub fn step_deg(a: Quat, b: Quat) -> f32 {
    let d = a.inverse() * b;
    (2.0 * Vec3::new(d.x, d.y, d.z).length().atan2(d.w.abs())).to_degrees()
}

/// The turn from `a` to `b` as a rotation vector, degrees
fn rot_vec(a: Quat, b: Quat) -> Vec3 {
    let d = b * a.inverse();
    let d = if d.w < 0.0 { -d } else { d };
    d.to_scaled_axis() * (180.0 / std::f32::consts::PI)
}

fn hash01(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77).rotate_left(13);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x as f32) / (u32::MAX as f32)
}

pub fn seed_of(name: &str) -> u32 {
    name.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

impl Bound {
    pub fn new(laws: &Laws, rig: &Rig) -> Bound {
        let n = rig.bones.len();
        let mut hinge: Vec<Option<HingeB>> = (0..n).map(|_| None).collect();
        let mut range: Vec<Option<RangeB>> = (0..n).map(|_| None).collect();
        let driven: Vec<bool> = (0..n).map(|i| rig.drivers.iter().any(|d| d.bone == i)).collect();
        for (i, b) in rig.bones.iter().enumerate() {
            let Some(role) = b.role.as_deref() else { continue };
            let right = is_right(role);
            for hl in &laws.hinges {
                if let Some(k) = hl.on.iter().position(|p| fits(p, role)) {
                    let dir = if hl.mirror && right { -hl.dir } else { hl.dir };
                    // a hinge's axis is square to the limb it sits on: on a rig whose arms hang a little outward
                    // the elbow's axis is tilted with them (the limb solver does the same)
                    let mut h = [Vec3::X, Vec3::Y, Vec3::Z][hl.axis] * dir;
                    if let Some(up) = b.parent {
                        let a0 = (b.p_rest - rig.bones[up].p_rest).normalize_or_zero();
                        h = (h - a0 * h.dot(a0)).try_normalize().unwrap_or(h);
                    }
                    let max = hl.max.get(k).or(hl.max.first()).copied().unwrap_or(160.0);
                    // the rig's own build is not counted against it: a forearm modelled a few degrees out of the
                    // plane its elbow bends in turns that much off the hinge whenever the limb solver bends it
                    let built = b.axis.normalize_or_zero().dot(h).abs().min(1.0).asin();
                    hinge[i] = Some(HingeB { id: hl.id, h, axis: hl.axis, back: hl.back.to_radians(), side: hl.side.to_radians() + built, max: max.to_radians() });
                }
            }
            for rl in &laws.ranges {
                if !rl.on.iter().any(|p| fits(p, role)) {
                    continue;
                }
                let mirror = rl.mirror && right;
                let explicit = |k: usize| rl.lim[k].map(|a| if mirror && k > 0 { [-a[1], -a[0]] } else { a }).map(|a| [a[0].to_radians(), a[1].to_radians()]);
                let old = range[i].as_ref().map(|r| r.lim);
                let base = old.or(b.lim);
                let any_explicit = rl.lim.iter().any(|a| a.is_some());
                let Some(base) = base.or(if any_explicit { Some([[-TAU, TAU]; 3]) } else { None }) else { continue };
                let lim = [explicit(0).unwrap_or(base[0]), explicit(1).unwrap_or(base[1]), explicit(2).unwrap_or(base[2])];
                let slack = if any_explicit { 0.0 } else { rl.slack.unwrap_or(0.0).to_radians() };
                range[i] = Some(RangeB { id: rl.id, lim, slack });
            }
        }
        if laws.ranges.is_empty() && !laws.raw {
            // a library without a range lesson: the rig file's limits hold all the same, as they did before lessons
            for (i, b) in rig.bones.iter().enumerate() {
                if let Some(lim) = b.lim {
                    range[i] = Some(RangeB { id: 0, lim, slack: 20f32.to_radians() });
                }
            }
        }
        // the faint drift of life: by the kind of bone
        let t = laws.life.map(|l| l.tremor).unwrap_or(0.0);
        let mut amp = vec![0.0f32; n];
        let mut curl = vec![false; n];
        let mut body = vec![false; n];
        for (i, b) in rig.bones.iter().enumerate() {
            let Some(role) = b.role.as_deref() else { continue };
            if driven[i] {
                continue;
            }
            let k = kind(role);
            body[i] = matches!(k, "pelvis" | "spine" | "chest" | "neck" | "head" | "clavicle" | "upperarm" | "forearm" | "hand" | "thigh" | "shin" | "foot");
            let palm = k == "digit" && role.split('.').nth(2) == Some("0");
            amp[i] = t * match k {
                "pelvis" | "spine" | "chest" => 1.5,
                "neck" => 3.0,
                "head" => 5.0,
                "clavicle" => 2.0,
                "upperarm" => 4.0,
                "forearm" => 5.0,
                "hand" => 8.0,
                "digit" | "finger" => if palm { 3.0 } else { 14.0 },
                "thigh" | "shin" | "foot" | "arch" => 3.0,
                "toe" | "toes" => 5.0,
                "eye" => 2.0,
                "lid" | "brow" | "mouth" | "lip" | "jaw" | "ear" => 1.0,
                _ => 1.0,
            };
            curl[i] = k == "digit" && !palm && role.split('.').nth(1) != Some("thumb");
        }
        let mut hands = vec![];
        for (side, sz) in [("L", -1.0f32), ("R", 1.0)] {
            let role: [[String; 4]; 5] = std::array::from_fn(|f| std::array::from_fn(|j| format!("digit.{}.{j}.{side}", FINGERS[f])));
            let bone: [[Option<usize>; 4]; 5] = std::array::from_fn(|f| std::array::from_fn(|j| rig.role(&role[f][j])));
            if bone.iter().flatten().any(|b| b.is_some()) {
                let axis: [[Vec3; 4]; 5] = std::array::from_fn(|f| {
                    std::array::from_fn(|j| match bone[f][j] {
                        Some(b) => match &hinge[b] {
                            Some(h) => h.h,
                            None => {
                                let d = rig.bones[b].axis.normalize_or_zero();
                                let z = Vec3::Z * sz;
                                (z - d * z.dot(d)).try_normalize().unwrap_or(z)
                            }
                        },
                        None => Vec3::Z * sz,
                    })
                });
                hands.push(HandB { side: sz, hand: rig.role(&format!("hand.{side}")), bone, role, axis });
            }
        }
        let lids = ["lid.in.L", "lid.mid.L", "lid.out.L", "lid.in.R", "lid.mid.R", "lid.out.R"].iter().filter_map(|r| rig.role(r)).collect();
        let eyes = ["eye.L", "eye.R"].iter().filter_map(|r| rig.role(r)).collect();
        let mut limb = vec![None; n];
        for (r, &e) in &rig.roles {
            if rig.contact(r).is_some() || r.starts_with("hand.") || r.starts_with("foot.") {
                let lo = rig.bones[e].parent;
                let up = lo.and_then(|k| rig.bones[k].parent);
                for k in [Some(e), lo, up].into_iter().flatten() {
                    limb[k] = Some(e);
                }
            }
        }
        let mut spine: Vec<usize> = rig.file.chains.get("spine").map(|c| c.iter().filter_map(|n| rig.bones.iter().position(|b| &b.name == n)).collect()).unwrap_or_default();
        spine.extend(rig.role("pelvis"));
        if spine.len() < 2 {
            spine.extend(rig.role("chest"));
            spine.extend(rig.role("spine"));
        }
        Bound { laws: laws.clone(), hinge, range, amp, curl, body, driven, hands, lids, eyes, limb, spine }
    }

    pub fn is_hinge(&self, bone: usize) -> bool {
        self.hinge[bone].is_some()
    }

    /// How far each bone is past the rig file's own limits, degrees (over 0.5): what the check's "limits" reads.
    /// A hinge is measured as a hinge (its bend, and what is off its axis), so a deep bend is never misread as a
    /// sideways turn
    pub fn soft(&self, rig: &Rig, p: &Pose) -> Vec<(usize, f32)> {
        let mut hits = vec![];
        for (i, b) in rig.bones.iter().enumerate() {
            let Some(l) = b.lim else { continue };
            let ex = match &self.hinge[i] {
                Some(h) => {
                    let (th, _, al) = hinge_split(p.rot[i], h.h);
                    let v = th * h.h[h.axis].signum();
                    ((v - v.clamp(l[h.axis][0], l[h.axis][1])).abs()).max(al - h.side.max(0.35)).to_degrees()
                }
                None => {
                    let (_, v) = rig.split(i, p.rot[i]);
                    (0..3).map(|k| (v[k] - v[k].clamp(l[k][0], l[k][1])).abs()).fold(0.0f32, f32::max).to_degrees()
                }
            };
            if ex > 0.5 {
                hits.push((i, ex));
            }
        }
        hits
    }

    /// The hard locks. `fixed`: bones of limbs that stand on a plant or hold a socket (measured by the check,
    /// never moved here: moving them would break the plant). `reach`: bones of limbs that reach for a goal (they
    /// may pass a rig limit by the lesson's slack). Returns the reaching bones that were turned back
    pub fn lock(&self, rig: &Rig, p: &mut Pose, fixed: &[usize], reach: &[usize], out: &mut Vec<Held>) -> Vec<usize> {
        let mut changed = vec![];
        for i in 0..rig.bones.len() {
            if fixed.contains(&i) {
                continue;
            }
            if let Some(h) = &self.hinge[i] {
                let (th, ax, al) = hinge_split(p.rot[i], h.h);
                let (th2, al2) = (soft_clamp(th, -h.back, h.max, BAND), al.min(h.side));
                // how far past the hinge's own limits it was (the soft stop's last degrees do not count as held)
                let ex = (th - th.clamp(-h.back, h.max)).abs().max(al - al2).to_degrees();
                if (th - th2).abs() > 1e-5 || al > al2 {
                    p.rot[i] = (Quat::from_axis_angle(ax, al2) * Quat::from_axis_angle(h.h, th2)).normalize();
                }
                if ex > 0.5 {
                    if reach.contains(&i) {
                        changed.push(i);
                    }
                    out.push(Held { lesson: h.id, bone: i, deg: ex });
                }
                continue;
            }
            if let Some(r) = &self.range[i] {
                let s = if reach.contains(&i) { r.slack } else { 0.0 };
                let (ax, v) = rig.split(i, p.rot[i]);
                let c: [f32; 3] = std::array::from_fn(|k| soft_clamp(v[k], r.lim[k][0] - s, r.lim[k][1] + s, BAND));
                let ex = (0..3).map(|k| (v[k] - v[k].clamp(r.lim[k][0] - s, r.lim[k][1] + s)).abs()).fold(0.0f32, f32::max).to_degrees();
                if (0..3).any(|k| (v[k] - c[k]).abs() > 1e-5) {
                    p.rot[i] = Rig::join(ax, c);
                }
                if ex > 0.5 {
                    if reach.contains(&i) {
                        changed.push(i);
                    }
                    out.push(Held { lesson: r.id, bone: i, deg: ex });
                }
            }
        }
        changed
    }

    /// Nothing goes under the floor (the floor lesson): a foot in the air whose sole would dip under it is lifted,
    /// its leg bending a little more. `planted`: the roles that stand on a plant this frame (they are on the floor)
    pub fn floor(&self, rig: &Rig, p: &mut Pose, planted: &[(String, Vec3)], out: &mut Vec<Held>) {
        let Some(law) = self.laws.floor else { return };
        for c in &rig.contacts {
            if planted.iter().any(|(r, _)| r == &c.role) {
                continue;
            }
            let Some(lo) = rig.bones[c.bone].parent else { continue };
            let Some(up) = rig.bones[lo].parent else { continue };
            let w = rig.fk(p);
            let low = rig.sole(c, w.pos[c.bone], w.rot[c.bone]).iter().map(|q| q.y).fold(f32::MAX, f32::min);
            if low < -law.margin_mm * 0.001 {
                let (knee, mid) = (w.pos[lo], (w.pos[up] + w.pos[c.bone]) * 0.5);
                let pole = knee + (knee - mid).normalize_or_zero() * 0.4;
                two_bone(rig, p, &Ik { end: c.bone, pos: w.pos[c.bone] - Vec3::Y * low, rot: Some(w.rot[c.bone]), pole, hinge: Vec3::X, rot_w: 1.0, soft: 0.0 });
                // (held in centimetres here, not degrees)
                out.push(Held { lesson: law.id, bone: c.bone, deg: -low * 100.0 });
            }
        }
    }

    /// For the whip lesson: each hand's bone and the finger bones that trail it, as (bone, the axis it closes
    /// about, which joint of the finger: 0 the palm bone, 1 the knuckle, 2 the middle joint)
    pub fn fingers(&self) -> Vec<(usize, Vec<(usize, Vec3, usize)>)> {
        self.hands
            .iter()
            .filter_map(|hd| {
                let mut v = vec![];
                for f in 1..5 {
                    for j in 0..3 {
                        if let Some(b) = hd.bone[f][j] {
                            v.push((b, hd.axis[f][j], j));
                        }
                    }
                }
                Some((hd.hand?, v))
            })
            .collect()
    }

    /// A reaching limb whose upper bone was turned back: its middle joint bends, as a hinge, as near to the goal
    /// as it can. The end falls short of the goal rather than a joint leaving its range
    pub fn reaim(&self, rig: &Rig, p: &mut Pose, ik: &Ik) {
        let Some(lo) = rig.bones[ik.end].parent else { return };
        let Some(up) = rig.bones[lo].parent else { return };
        let w = rig.fk(p);
        let d_up = w.rot[up] * rig.bones[up].w_rest.inverse();
        let v0 = rig.bones[ik.end].p_rest - rig.bones[lo].p_rest;
        let (h, back, max) = match &self.hinge[lo] {
            Some(hb) => (hb.h, hb.back, hb.max),
            None => (ik.hinge.normalize_or_zero(), 0.0, 170.0f32.to_radians()),
        };
        let g = d_up.inverse() * (ik.pos - w.pos[lo]);
        let (a, b) = (v0 - h * v0.dot(h), g - h * g.dot(h));
        if a.length() < 1e-5 || b.length() < 1e-5 {
            return;
        }
        let th = h.dot(a.cross(b)).atan2(a.dot(b)).clamp(-back, max);
        p.rot[lo] = Quat::from_axis_angle(h, th);
        if let Some(q) = ik.rot {
            let w = rig.fk(p);
            rig.set_world(p, &w, ik.end, w.rot[ik.end].slerp(q, ik.rot_w.clamp(0.0, 1.0)));
        }
    }

    /// The hand laws on one frame: a rest curl under every finger, the tip tied to the middle joint, neighbours
    /// tied to each other, the palm cupping as the fingers close. `get(role)`: what the clip wrote on that bone
    /// (offset_deg) and whether a surface holds it (plant)
    pub fn hands(&self, rig: &Rig, p: &mut Pose, get: &dyn Fn(&str) -> (Vec3, bool)) {
        let (rest, tendon, cup) = (self.laws.rest, self.laws.tendon, self.laws.cup);
        if rest.is_none() && tendon.is_none() && cup.is_none() {
            return;
        }
        let full = rest.map(|r| r.full).unwrap_or([75.0, 95.0, 60.0]);
        for hd in &self.hands {
            let sz = hd.side;
            // what the clip wrote: [finger][joint] (x, y, z) and held-by-a-surface
            let wrote: [[(Vec3, bool); 4]; 5] = std::array::from_fn(|f| std::array::from_fn(|j| if hd.bone[f][j].is_some() { get(&hd.role[f][j]) } else { (Vec3::ZERO, false) }));
            // fingers: the curl of the three joints, closing positive
            let mut c = [[0.0f32; 4]; 5];
            let mut heldf = [false; 5];
            for f in 1..5 {
                heldf[f] = (1..4).any(|j| wrote[f][j].1);
                for j in 1..4 {
                    let a = sz * wrote[f][j].0.z;
                    let r = rest.map(|r| r.finger[f - 1][j - 1]).unwrap_or(0.0);
                    c[f][j] = a + r * (1.0 - (a / full[j - 1]).clamp(0.0, 1.0));
                }
            }
            if let Some(t) = tendon {
                // neighbours: the straighter finger is pulled along (twice, so a pull passes down the row)
                for _ in 0..2 {
                    for (k, (a, b)) in [(1usize, 2usize), (2, 3), (3, 4)].into_iter().enumerate() {
                        for (j, wide) in [(1usize, 1.0f32), (2, 1.3)] {
                            let cap = t.apart[k] * wide;
                            let (lo, hi) = if c[a][j] < c[b][j] { (a, b) } else { (b, a) };
                            if c[hi][j] - c[lo][j] > cap && !heldf[lo] {
                                c[lo][j] = c[hi][j] - cap;
                            }
                        }
                    }
                }
                // a tip joint bends with its middle joint, not alone
                for f in 1..5 {
                    if !heldf[f] {
                        c[f][3] = c[f][3].clamp(t.tip[0] * c[f][2] - t.give, t.tip[1] * c[f][2] + t.give);
                    }
                }
            }
            for f in 1..5 {
                for j in 1..4 {
                    if let Some(b) = hd.bone[f][j] {
                        // a finger joint closes about its own axis, square to the finger (the little finger does not
                        // point straight down the hand); a knuckle may spread as well
                        let a = wrote[f][j].0;
                        let curl = Quat::from_axis_angle(hd.axis[f][j], c[f][j].to_radians());
                        p.rot[b] = if self.hinge[b].is_some() { curl } else { Quat::from_euler(EulerRot::XYZ, a.x.to_radians(), a.y.to_radians(), 0.0) * curl };
                    }
                }
                // the palm bone bends toward the palm and rolls toward the thumb as its finger closes
                if let (Some(cu), Some(b)) = (cup, hd.bone[f][0]) {
                    let g = ((c[f][1] + c[f][2]) / (full[0] + full[1])).clamp(0.0, 1.0);
                    let a = wrote[f][0].0;
                    p.rot[b] = Quat::from_euler(EulerRot::XYZ, a.x.to_radians(), (a.y - sz * cu.roll[f - 1] * g).to_radians(), (a.z + sz * cu.palm[f - 1] * g).to_radians());
                }
            }
            // the thumb: turned in a little at rest, fading as the clip closes it
            if let Some(r) = rest {
                for j in 1..4 {
                    if let Some(b) = hd.bone[0][j] {
                        let a = wrote[0][j].0;
                        let k = 1.0 - (a.y.abs() / 24.0).clamp(0.0, 1.0);
                        let t = r.thumb[j - 1];
                        p.rot[b] = Quat::from_euler(EulerRot::XYZ, (a.x + t[0] * k).to_radians(), (a.y + sz * t[1] * k).to_radians(), (a.z + sz * t[2] * k).to_radians());
                    }
                }
            }
        }
    }

    /// The faint drift of life in every joint and the sway of the hips, at frame `tau`. `period`: the loop's
    /// length in frames (the drift then closes over the loop)
    pub fn life(&self, rig: &Rig, p: &mut Pose, tau: f32, fps: f32, period: Option<f32>, seed: u32) {
        let Some(l) = self.laws.life else { return };
        let t = tau / fps;
        let cyc = |hz: f32| match period {
            Some(n) if n > 1.0 => (hz * n / fps).round().max(1.0) * fps / n,
            _ => hz,
        };
        let wave = |i: u32, ax: u32| {
            let (f1, f2) = (cyc(0.17 + 0.25 * hash01(seed ^ i, ax * 7 + 1)), cyc(0.55 + 0.45 * hash01(seed ^ i, ax * 7 + 2)));
            0.6 * (TAU * (f1 * t + hash01(seed ^ i, ax * 7 + 3))).sin() + 0.4 * (TAU * (f2 * t + hash01(seed ^ i, ax * 7 + 4))).sin()
        };
        for i in 0..rig.bones.len() {
            let a = self.amp[i];
            if a <= 0.0 {
                continue;
            }
            if let Some(h) = &self.hinge[i] {
                // a hinge drifts the way it bends, never backward
                p.rot[i] *= Quat::from_axis_angle(h.h, (a * (1.0 + wave(i as u32, 0))).to_radians());
                continue;
            }
            let v = if self.curl[i] { Vec3::new(0.0, 0.0, wave(i as u32, 2)) } else { Vec3::new(wave(i as u32, 0), wave(i as u32, 1), wave(i as u32, 2)) } * a;
            p.rot[i] *= Quat::from_euler(EulerRot::XYZ, v.x.to_radians(), v.y.to_radians(), v.z.to_radians());
        }
        let s = l.sway_mm * 0.001;
        p.hips += Vec3::new(s * wave(9001, 0), 0.0, s * wave(9001, 2));
    }

    /// A slow wave between 0 and 1 (the give of standing knees)
    pub fn pulse(&self, tau: f32, fps: f32, period: Option<f32>, seed: u32) -> f32 {
        let hz = match period {
            Some(n) if n > 1.0 => (0.23 * n / fps).round().max(1.0) * fps / n,
            _ => 0.23,
        };
        0.5 + 0.5 * (TAU * (hz * tau / fps + hash01(seed, 9100))).sin()
    }

    /// The drift of one bone at a time in seconds (for a live joint-mod that sets a bone: it still lives)
    pub fn tremor(&self, bone: usize, t: f32) -> Quat {
        let a = self.amp.get(bone).copied().unwrap_or(0.0);
        if a <= 0.0 {
            return Quat::IDENTITY;
        }
        let w = |ax: u32| (TAU * ((0.2 + 0.5 * hash01(bone as u32, ax + 60)) * t + hash01(bone as u32, ax + 70))).sin();
        if let Some(h) = &self.hinge[bone] {
            return Quat::from_axis_angle(h.h, (a * (1.0 + w(0))).to_radians());
        }
        Quat::from_euler(EulerRot::XYZ, (a * w(0)).to_radians(), (a * w(1)).to_radians(), (a * w(2)).to_radians())
    }

    /// The small wander of a reaching hand's goal, metres
    pub fn goal_drift(&self, bone: usize, tau: f32, fps: f32, period: Option<f32>, seed: u32) -> Vec3 {
        if self.laws.life.is_none() {
            return Vec3::ZERO;
        }
        let t = tau / fps;
        let cyc = |hz: f32| match period {
            Some(n) if n > 1.0 => (hz * n / fps).round().max(1.0) * fps / n,
            _ => hz,
        };
        let w = |ax: u32| (TAU * (cyc(0.3 + 0.3 * hash01(seed ^ bone as u32, ax + 40)) * t + hash01(seed ^ bone as u32, ax + 50))).sin();
        Vec3::new(w(0), w(1), w(2)) * 0.0012
    }

    /// Blinks and small darts of the eyes on a rig with a screen face. `lid_x`: what the clip wrote on the upper
    /// lids (degrees about x), so a blink closes from wherever they are. `span`: the frames the schedule covers
    /// (a loop's length, or the clip's)
    pub fn face(&self, p: &mut Pose, tau: f32, fps: f32, span: f32, looped: bool, lid_x: f32, seed: u32) {
        let Some(l) = self.laws.life else { return };
        if self.lids.is_empty() && self.eyes.is_empty() {
            return;
        }
        let t = if looped { tau.rem_euclid(span.max(1.0)) } else { tau };
        // blinks: one every blink[0]..blink[1] seconds, on a fixed schedule that starts from the clip's name
        let shape = [0.55f32, 1.0, 1.0, 0.72, 0.42, 0.16, 0.0];
        let mut at = (0.4 + 0.6 * hash01(seed, 77)) * l.blink[0] * fps;
        let mut k = 0u32;
        let mut close = 0.0f32;
        while at <= t {
            // in a loop a blink must be over before the seam
            if looped && at + 8.0 >= span {
                break;
            }
            let d = t - at;
            if d < 6.0 {
                let i = d.floor() as usize;
                close = shape[i] + (shape[i + 1] - shape[i]) * d.fract();
            }
            k += 1;
            at += (l.blink[0] + (l.blink[1] - l.blink[0]) * hash01(seed ^ k, 78)) * fps;
        }
        if close > 0.0 && lid_x < 0.6 * l.lid_deg {
            let q = Quat::from_rotation_x((close * (l.lid_deg - lid_x)).to_radians());
            for &b in &self.lids {
                p.rot[b] = q * p.rot[b];
            }
        }
        // darts: the eyes jump a little and rest, both together
        let mut at = 0.0f32;
        let mut k = 0u32;
        let mut d = Vec2::ZERO;
        loop {
            let next = at + (l.dart[0] + (l.dart[1] - l.dart[0]) * hash01(seed ^ k, 79)) * fps;
            if next > t || (looped && next > span - 2.0) {
                break;
            }
            at = next;
            k += 1;
            d = Vec2::new(hash01(seed ^ k, 80) - 0.5, hash01(seed ^ k, 81) - 0.5) * 2.0 * l.dart_deg;
        }
        if d != Vec2::ZERO {
            let q = Quat::from_euler(EulerRot::XYZ, d.x.to_radians(), d.y.to_radians(), 0.0);
            for &b in &self.eyes {
                p.rot[b] *= q;
            }
        }
    }

    /// No dead stops (run over all frames, in order). A sudden change of a bone's speed is taken up by an offset
    /// that starts with the speed that was lost and dies away, so the bone runs on a little and settles; every
    /// stop gets a small overshoot. `hold[t]`: bones the solver pins at frame t (they are left alone)
    pub fn cushion(&self, rig: &Rig, poses: &mut [Pose], hold: &[Vec<usize>]) {
        let Some(law) = self.laws.cushion else { return };
        let n = poses.len();
        if n < 4 {
            return;
        }
        // a little springy (damping 0.6), so the run-on is round: it slows, passes its end, comes back
        let (wn, zeta) = (3.6 / law.settle, 0.6);
        let run = |vel: &[Vec3], held: &dyn Fn(usize) -> bool, min: f32| -> Vec<Vec3> {
            let mut jump = vec![Vec3::ZERO; n];
            for t in 1..n {
                if !held(t) && !held(t - 1) {
                    jump[t] = vel[t] - vel[t - 1];
                }
            }
            let mut off = vec![Vec3::ZERO; n];
            let (mut o, mut ov) = (Vec3::ZERO, Vec3::ZERO);
            let mut peak = 0.0f32;
            let mut dir = Vec3::ZERO;
            for t in 1..n {
                if held(t) {
                    o = Vec3::ZERO;
                    ov = Vec3::ZERO;
                    peak = 0.0;
                    continue;
                }
                let near = (jump[t - 1] + if t + 1 < n { jump[t + 1] } else { Vec3::ZERO }) * 0.5;
                let ex = jump[t] - near;
                let mut hit = false;
                if ex.length() > min.max(law.spike * jump[t].length()) {
                    ov -= ex * law.gain;
                    hit = true;
                    peak = 0.0;
                }
                // a stop: the speed has fallen under a seventh of what it was a moment ago
                let s = vel[t].length();
                if s > peak {
                    peak = s;
                    dir = vel[t] / s.max(1e-6);
                }
                if peak > min * 1.5 && s < 0.15 * peak {
                    if !hit {
                        // what came in carries on a little: at least a third of the last frame's speed
                        let last = vel[t - 1];
                        let d = if last.length() > 1e-4 { last.normalize() } else { dir };
                        ov += d * (peak * law.follow).max(0.35 * last.length());
                    }
                    peak = 0.0;
                } else {
                    peak *= 0.9;
                }
                for _ in 0..4 {
                    let a = -2.0 * zeta * wn * ov - wn * wn * o;
                    ov += a * 0.25;
                    o += ov * 0.25;
                }
                off[t] = o;
            }
            off
        };
        for b in 0..rig.bones.len() {
            if !self.body[b] {
                continue;
            }
            if let Some(h) = &self.hinge[b] {
                // a hinge cannot run on past straight, so it cannot overshoot. Its way INTO a stop is re-timed
                // over the six frames before: it runs a little ahead, then slows, and arrives on the frame it was
                // written for with no speed left. Its way out of a start is re-timed the other way round. The frame
                // of the stop or the start keeps its bend exactly, and a quick turn-round (a jab that goes out and
                // comes straight back) is left alone: that is no stop
                let th: Vec<f32> = (0..n).map(|t| hinge_split(poses[t].rot[b], h.h).0.to_degrees()).collect();
                let v = |t: usize| if t >= 1 && t < n { th[t] - th[t - 1] } else { 0.0 };
                let free = |a: usize, z: usize| (a..=z).all(|t| t < n && !hold[t].contains(&b));
                let at = |x: f32| {
                    let i = (x.floor().max(0.0) as usize).min(n - 1);
                    let j = (i + 1).min(n - 1);
                    th[i] + (th[j] - th[i]) * (x - i as f32).clamp(0.0, 1.0)
                };
                // 0..1 -> 0..1: as fast as the clock at first, a third faster on the way, standing at the end
                let warp = |u: f32| u + u * u - u * u * u;
                let k = 6usize;
                let mut add = vec![0.0f32; n];
                for t0 in k..n.saturating_sub(k) {
                    let (vin, vout) = (v(t0), v(t0 + 1));
                    if vin.abs() > law.min * 2.0 && vout.abs() < 0.15 * vin.abs() && v(t0 + 2).abs() < 0.15 * vin.abs() && free(t0 - k, t0) {
                        for t in t0 - k + 1..t0 {
                            let u = (t - (t0 - k)) as f32 / k as f32;
                            add[t] += at((t0 - k) as f32 + k as f32 * warp(u)) - th[t];
                        }
                    }
                    if vout.abs() > law.min * 2.0 && vin.abs() < 0.15 * vout.abs() && v(t0 - 1).abs() < 0.15 * vout.abs() && free(t0, t0 + k) {
                        for t in t0 + 1..t0 + k {
                            let u = (t - t0) as f32 / k as f32;
                            add[t] += at(t0 as f32 + k as f32 * (1.0 - warp(1.0 - u))) - th[t];
                        }
                    }
                }
                for t in 0..n {
                    if add[t].abs() > 1e-3 {
                        poses[t].rot[b] = (poses[t].rot[b] * Quat::from_axis_angle(h.h, add[t].to_radians())).normalize();
                    }
                }
                continue;
            }
            let mut vel = vec![Vec3::ZERO; n];
            for t in 1..n {
                vel[t] = rot_vec(poses[t - 1].rot[b], poses[t].rot[b]);
            }
            let off = run(&vel, &|t| hold[t].contains(&b), law.min);
            for t in 1..n {
                if off[t].length() > 1e-4 {
                    poses[t].rot[b] = (Quat::from_scaled_axis(off[t] * (std::f32::consts::PI / 180.0)) * poses[t].rot[b]).normalize();
                }
            }
        }
        // the hips' place, the same way (millimetres stand in for degrees)
        let mut vel = vec![Vec3::ZERO; n];
        for t in 1..n {
            vel[t] = (poses[t].hips - poses[t - 1].hips) * 1000.0;
        }
        let off = run(&vel, &|_| false, law.min * 2.0);
        for t in 1..n {
            poses[t].hips += off[t] * 0.001;
        }
    }

    /// A one-frame spike (a flip that is there for one frame and gone the next) is taken out: the bone goes
    /// half way between the frames around it
    pub fn unflip(&self, poses: &mut [Pose], hold: &[Vec<usize>], out: &mut [Vec<Held>]) {
        let Some(law) = self.laws.flip else { return };
        let n = poses.len();
        if n < 3 {
            return;
        }
        for t in 1..n - 1 {
            for b in 0..poses[t].rot.len() {
                if self.driven[b] || hold[t].contains(&b) {
                    continue;
                }
                let (a, c) = (poses[t - 1].rot[b], poses[t + 1].rot[b]);
                let (d0, d1, skip) = (step_deg(a, poses[t].rot[b]), step_deg(poses[t].rot[b], c), step_deg(a, c));
                if d0 > law.step && d1 > law.step && skip < 0.5 * d0.min(d1) {
                    poses[t].rot[b] = a.slerp(c, 0.5);
                    out[t].push(Held { lesson: law.id, bone: b, deg: d0.min(d1) });
                }
            }
        }
    }

    /// What the finished frames still do that a lesson forbids and no lock can put right
    pub fn detect(&self, rig: &Rig, b: &Baked, ws: &[World]) -> Vec<Broken> {
        let mut out = vec![];
        let n = b.frames.len();
        if n < 6 {
            return out;
        }
        let label = |i: usize| rig.bones[i].role.clone().unwrap_or_else(|| rig.bones[i].name.clone());
        let step = |i: usize, t: usize| step_deg(b.frames[t - 1].pose.rot[i], b.frames[t].pose.rot[i]);
        let cure = |id: u32| self.laws.info.get(&id).map(|x| x.2.clone()).unwrap_or_default();
        let planted_now = |t: usize, end: usize| b.frames[t].plants.iter().any(|(r, _)| rig.role(r) == Some(end));
        // life: no joint holds still for more than `still` frames
        if let Some(l) = self.laws.life {
            let mut dead: Vec<(String, usize, usize)> = vec![];
            for i in 0..rig.bones.len() {
                if self.driven[i] || rig.bones[i].role.is_none() {
                    continue;
                }
                let (mut run, mut worst, mut at) = (0usize, 0usize, 0usize);
                for t in 1..n {
                    if step(i, t) < 2e-4 {
                        run += 1;
                        if run > worst {
                            worst = run;
                            at = t + 1 - run;
                        }
                    } else {
                        run = 0;
                    }
                }
                if worst as f32 > l.still {
                    dead.push((label(i), worst, at));
                }
            }
            if !dead.is_empty() {
                dead.sort_by(|x, y| y.1.cmp(&x.1));
                let names: Vec<String> = dead.iter().take(6).map(|d| d.0.clone()).collect();
                let more = if dead.len() > 6 { format!(" and {} more", dead.len() - 6) } else { String::new() };
                out.push(Broken { lesson: l.id, fail: format!("stiff {}", names.join(" ")), hint: format!("{}{more} hold dead still (the longest: {} for {} frames from frame {}): {}", names.join(", "), dead[0].0, dead[0].1, dead[0].2, cure(l.id)) });
            }
        }
        // cushion: no dead stop (a bone at speed one frame, still the next), unless its limb has just landed
        if let Some(c) = self.laws.cushion {
            let mut stops: Vec<(usize, usize, f32)> = vec![];
            for i in 0..rig.bones.len() {
                if !self.body[i] {
                    continue;
                }
                for t in 3..n - 1 {
                    let (sp, s0, s1, s2) = (step(i, t - 2), step(i, t - 1), step(i, t), step(i, t + 1));
                    // at speed (not already braking), then two frames of nothing (a turn-round passes through
                    // nothing for one frame only)
                    if s0 > 2.5f32.max(2.0 * c.min) && s0 > 0.6 * sp && s1 < 0.1 * s0 && s2 < 0.1 * s0 {
                        let landed = self.limb[i].is_some_and(|e| planted_now(t, e) || planted_now(t - 1, e));
                        if !landed {
                            stops.push((i, t, s0));
                        }
                    }
                }
            }
            stops.sort_by(|x, y| y.2.total_cmp(&x.2));
            if let Some(&(i, t, s)) = stops.first() {
                out.push(Broken { lesson: c.id, fail: format!("stop {} at frame {t}", label(i)), hint: format!("{} stops dead at frame {t} (beat '{}'): {s:.1} deg a frame, then nothing ({} such stops in the clip): {}", label(i), b.beat_name(t), stops.len(), cure(c.id)) });
            }
        }
        // the trunk's turning, degrees a frame
        let trunk: Vec<f32> = (0..n).map(|t| if t == 0 { 0.0 } else { self.spine.iter().map(|&i| step(i, t)).sum() }).collect();
        let pelvis = rig.role("pelvis").unwrap_or(0);
        // ripple: no limb moves alone
        if let Some(r) = self.laws.ripple {
            for (role, &e) in rig.roles.iter().filter(|(r, _)| r.starts_with("hand.") || r.starts_with("foot.")) {
                let rel = |t: usize| ws[t].pos[e] - ws[t].pos[pelvis];
                let fast: Vec<bool> = (0..n).map(|t| t > 0 && !planted_now(t, e) && (rel(t) - rel(t - 1)).length() * b.fps > 0.6).collect();
                let mut t = 1;
                while t < n {
                    if !fast[t] {
                        t += 1;
                        continue;
                    }
                    let a = t;
                    while t < n && fast[t] {
                        t += 1;
                    }
                    if t - a >= 4 && (a..t).map(|k| trunk[k]).fold(0.0f32, f32::max) < 0.05 {
                        out.push(Broken { lesson: r.id, fail: format!("alone {role}"), hint: format!("{role} moves alone, frames {a}-{} (beat '{}'): the spine and the hips do not answer it: {}", t - 1, b.beat_name(a), cure(r.id)) });
                        break;
                    }
                }
            }
        }
        // strike: a fast hand is led by the body
        if let Some(s) = self.laws.strike {
            let w = s.window.max(2.0) as usize;
            for (role, &e) in rig.roles.iter().filter(|(r, _)| r.starts_with("hand.")) {
                let sp: Vec<f32> = (0..n).map(|t| if t == 0 { 0.0 } else { ((ws[t].pos[e] - b.frames[t].pose.root) - (ws[t - 1].pos[e] - b.frames[t - 1].pose.root)).length() * b.fps }).collect();
                for t in 2..n.saturating_sub(1) {
                    let top = sp[t] >= s.speed && sp[t] >= sp[t - 1] && sp[t] > sp[t + 1] && (t.saturating_sub(3)..(t + 4).min(n)).all(|k| sp[k] <= sp[t]);
                    if !top {
                        continue;
                    }
                    let a = t.saturating_sub(w).max(1);
                    let body = (a..=t).map(|k| trunk[k]).fold(0.0f32, f32::max);
                    if body < s.body {
                        out.push(Broken { lesson: s.id, fail: format!("strike {role} at frame {t}"), hint: format!("{role} strikes at frame {t} (beat '{}', {:.1} m/s) and the body does not drive it: the hips and the chest turn {body:.1} deg a frame at most in the {w} frames before: {}", b.beat_name(t), sp[t], cure(s.id)) });
                        break;
                    }
                }
            }
        }
        // support: a phase marked off balance may not lean past the feet for longer than the waiver
        if let Some(s) = self.laws.support {
            let lim = (s.waiver_s * b.fps).round().max(1.0) as usize;
            let (mut run, mut from, mut worst) = (0usize, 0usize, 0.0f32);
            let mut roles: Vec<String> = vec![];
            let mut found: Option<(usize, usize, f32)> = None;
            for t in 0..n {
                let fr = &b.frames[t];
                let now: Vec<String> = fr.plants.iter().map(|(r, _)| r.clone()).collect();
                let mut pts = vec![];
                let yq = Quat::from_rotation_y(fr.pose.yaw);
                for (role, sp) in &fr.plants {
                    if let Some(c) = rig.contact(role) {
                        for q in rig.sole(c, *sp + Vec3::Y * rig.ankle_h(role), yq * rig.bones[c.bone].w_rest) {
                            pts.push(Vec2::new(q.x, q.z));
                        }
                        let reach = rig.toe_reach(c);
                        for x in [c.lo.x, c.hi.x] {
                            let q = *sp + yq * Vec3::new(x, 0.0, c.hi.z + reach);
                            pts.push(Vec2::new(q.x, q.z));
                        }
                    }
                }
                let waived = fr.off || fr.mode == 2;
                let d = if waived && !pts.is_empty() {
                    let com = rig.com(&ws[t]);
                    outside(&hull(pts), Vec2::new(com.x, com.z)).0 * 100.0
                } else {
                    0.0
                };
                if d > s.margin_cm * 2.0 && (run == 0 || now == roles) {
                    if run == 0 {
                        from = t;
                        worst = 0.0;
                    }
                    run += 1;
                    worst = worst.max(d);
                    if run > lim && found.is_none_or(|f| run > f.1) {
                        found = Some((from, run, worst));
                    }
                } else {
                    run = 0;
                }
                roles = now;
            }
            if let Some((from, run, worst)) = found {
                out.push(Broken { lesson: s.id, fail: format!("tip {run} frames"), hint: format!("the body leans up to {worst:.0} cm past its feet for {run} frames from frame {from} (beat '{}') with no step to catch it: marked off balance or not, it would fall: {}", b.beat_name(from), cure(s.id)) });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hinge_is_put_back_on_its_axis() {
        let h = Vec3::NEG_X;
        // 30 degrees backward and 20 off the axis
        let q = Quat::from_axis_angle(Vec3::Z, 20f32.to_radians()) * Quat::from_axis_angle(h, -30f32.to_radians());
        let (th, _, al) = hinge_split(q, h);
        assert!((th.to_degrees() + 30.0).abs() < 0.5 && (al.to_degrees() - 20.0).abs() < 0.5, "{} {}", th.to_degrees(), al.to_degrees());
        // a deep bend is a bend, not a sideways turn
        let q = Quat::from_axis_angle(h, 150f32.to_radians());
        let (th, _, al) = hinge_split(q, h);
        assert!((th.to_degrees() - 150.0).abs() < 0.01 && al.to_degrees() < 0.01);
    }

    #[test]
    fn tiny_turns_are_measured_exactly() {
        let a = Quat::from_rotation_x(0.3);
        let b = Quat::from_rotation_x(0.3 + 1e-5);
        let d = step_deg(a, b);
        assert!((d - 1e-5f32.to_degrees()).abs() < 2e-5, "{d}");
        assert_eq!(step_deg(a, a), 0.0);
    }
}

#[cfg(test)]
mod rig_tests {
    use super::*;
    use crate::anim::api::load_rig;
    use crate::anim::beats::{bake_with, Clip};
    use crate::anim::check::check_with;
    use serde_json::json;

    fn clip(v: serde_json::Value) -> Clip {
        Clip::parse(&v, "t").unwrap()
    }

    /// Lesson 1: an elbow written backward comes out straight; the raw solver shows what was held back
    #[test]
    fn an_elbow_never_bends_backward() {
        let rig = load_rig("mannequin").unwrap();
        let c = clip(json!({"rig": "mannequin", "fps": 30, "length": 24, "units": "m", "beats": [
            {"t": 0, "targets": {"foot.L": "planted", "foot.R": "planted"}},
            {"t": 12, "targets": {"forearm.L": {"offset_deg": [40, 0, 0]}}}]}));
        let i = rig.role("forearm.L").unwrap();
        let bend = |b: &Baked, f: usize| hinge_split(b.frames[f].pose.rot[i], Vec3::NEG_X).0.to_degrees();
        let raw = bake_with(&rig, &c, &Laws::none()).unwrap();
        assert!(bend(&raw, 20) < -30.0, "the raw solver bends it backward: {}", bend(&raw, 20));
        let b = bake_with(&rig, &c, &Laws::current()).unwrap();
        for f in 0..b.frames.len() {
            assert!(bend(&b, f) > -0.5, "frame {f}: {}", bend(&b, f));
        }
        assert!(b.frames[20].held.iter().any(|h| h.bone == i && h.deg > 30.0), "{:?}", b.frames[20].held);
    }

    /// Lesson 4: a hand asked to turn most of the way round stops at a quarter turn
    #[test]
    fn a_wrist_never_spins_through_the_forearm() {
        let rig = load_rig("mannequin").unwrap();
        let c = clip(json!({"rig": "mannequin", "fps": 30, "length": 20, "units": "m", "beats": [
            {"t": 0, "targets": {"foot.L": "planted", "foot.R": "planted"}},
            {"t": 10, "targets": {"hand.L": {"offset_deg": [0, 170, 0]}}}]}));
        let i = rig.role("hand.L").unwrap();
        let b = bake_with(&rig, &c, &Laws::current()).unwrap();
        for f in 0..b.frames.len() {
            let (_, v) = rig.split(i, b.frames[f].pose.rot[i]);
            let most = v.iter().fold(0.0f32, |m, x| m.max(x.to_degrees().abs()));
            assert!(most < 86.0, "frame {f}: {most}");
        }
    }

    /// Lesson 15: a move that runs on a straight line into a hold does not stop dead
    #[test]
    fn a_dead_stop_is_cushioned() {
        let rig = load_rig("mannequin").unwrap();
        let c = clip(json!({"rig": "mannequin", "fps": 30, "length": 40, "units": "m", "feel": "stiff", "beats": [
            {"t": 0, "targets": {"foot.L": "planted", "foot.R": "planted", "chest": {"twist": 0}}},
            {"t": 10, "ease": "linear", "targets": {"chest": {"twist": 45}}},
            {"t": 39, "targets": {"chest": {"twist": 45}}}]}));
        let now = Laws::current();
        let bound = Bound::new(&now, &rig);
        let stops = |b: &Baked| {
            let ws: Vec<World> = b.frames.iter().map(|f| rig.fk(&f.pose)).collect();
            bound.detect(&rig, b, &ws).iter().any(|x| x.fail.starts_with("stop"))
        };
        let raw = bake_with(&rig, &c, &Laws::none()).unwrap();
        assert!(stops(&raw), "the raw solver stops dead");
        let b = bake_with(&rig, &c, &now).unwrap();
        assert!(!stops(&b), "with the lesson in force the stop is cushioned");
    }

    /// Lesson 14: a hand that reaches turns the chest; the raw solver leaves the trunk frozen
    #[test]
    fn a_reaching_hand_turns_the_chest() {
        let rig = load_rig("mannequin").unwrap();
        let c = clip(json!({"rig": "mannequin", "fps": 30, "length": 30, "units": "m", "beats": [
            {"t": 0, "targets": {"foot.L": "planted", "foot.R": "planted"}},
            {"t": 15, "targets": {"hand.R": {"pos": [-0.2, 1.35, 0.6]}}},
            {"t": 29, "targets": {"hand.R": {"pos": [-0.2, 1.35, 0.6]}}}]}));
        let ch = rig.role("chest").unwrap();
        let turn = |b: &Baked| rig.dir(&rig.fk(&b.frames[22].pose), ch, Vec3::Z).x;
        let raw = bake_with(&rig, &c, &Laws::none()).unwrap();
        let b = bake_with(&rig, &c, &Laws::current()).unwrap();
        assert!(turn(&raw).abs() < 0.03, "raw: {}", turn(&raw));
        assert!(turn(&b) > 0.08, "with the lesson the chest turns toward the reach: {}", turn(&b));
    }

    /// Lessons 13 and 10: a held pose is alive, and its planted feet do not creep
    #[test]
    fn a_held_pose_is_alive_and_its_feet_stay() {
        let rig = load_rig("mannequin").unwrap();
        let c = clip(json!({"rig": "mannequin", "fps": 30, "length": 60, "units": "m", "beats": [
            {"t": 0, "targets": {"foot.L": "planted", "foot.R": "planted"}},
            {"t": 59, "targets": {"foot.L": "planted", "foot.R": "planted"}}]}));
        let now = Laws::current();
        let b = bake_with(&rig, &c, &now).unwrap();
        let r = check_with(&rig, &b, &now);
        assert!(!r.fails.iter().any(|f| f.starts_with("stiff") || f.starts_with("slide")), "{:?} {:?}", r.fails, r.hints);
        assert!(r.nums["slide_cm"].as_f64().unwrap() < 0.2, "{}", r.nums);
        // the same pose with no lesson in force is a photograph: the lesson's detector says so
        let raw = bake_with(&rig, &c, &Laws::none()).unwrap();
        let ws: Vec<World> = raw.frames.iter().map(|f| rig.fk(&f.pose)).collect();
        assert!(Bound::new(&now, &rig).detect(&rig, &raw, &ws).iter().any(|x| x.fail.starts_with("stiff")));
    }

    /// Lessons 16 and 17: a hand nobody shaped is curled, more toward the little finger; a tip never bends alone
    #[test]
    fn a_resting_hand_is_curled_and_tied() {
        let rig = load_rig("kata_m").unwrap();
        let c = clip(json!({"rig": "kata_m", "units": "m", "secondary": "off", "beats": [{"t": 0, "targets": {"digit.index.3.L": {"offset_deg": [0, 0, -70]}}}]}));
        let z = |b: &Baked, role: &str| {
            let i = rig.role(role).unwrap();
            -rig.split(i, b.frames[0].pose.rot[i]).1[2].to_degrees()
        };
        let b = bake_with(&rig, &c, &Laws::current()).unwrap();
        // the rest curl grows from the index to the little finger (on the left hand closing is -z)
        assert!(z(&b, "digit.middle.1.L") > 10.0 && z(&b, "digit.pinky.1.L") > z(&b, "digit.middle.1.L") + 5.0, "{} {}", z(&b, "digit.middle.1.L"), z(&b, "digit.pinky.1.L"));
        // the index tip was written to 70 degrees on a finger that is nearly straight: it gets what its middle joint allows
        assert!(z(&b, "digit.index.3.L") < 0.72 * z(&b, "digit.index.2.L") + 6.5, "{} {}", z(&b, "digit.index.3.L"), z(&b, "digit.index.2.L"));
        let raw = bake_with(&rig, &c, &Laws::none()).unwrap();
        assert!(z(&raw, "digit.index.3.L") > 60.0, "the raw solver bends the tip alone: {}", z(&raw, "digit.index.3.L"));
    }
}
