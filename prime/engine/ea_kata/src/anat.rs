//! What a human body is: sizes, masses, joints, ranges, strengths, volumes and hands, from KATA's own tables
//! (`anat_tables.rs`, each number with its published source). In the style of SKEL (body) and MANO (hand);
//! it contains and copies neither.
//!
//! Public items, in plain words:
//! - `Sex`, `Anat { stature, mass, sex, tweak }`: one person. `Anat::adult(stature, mass, sex)`;
//!   `get(key)` / `set(key, value)` read and write every number by name; `Anat::keys()` lists the names:
//!   "stature", "mass", "sex" (0 man, 1 woman), every proportion of `tables::RATIOS` ("len.thigh",
//!   "girth.shin", "foot.heel"...), "range.<role>.<x|y|z>.<lo|hi>" (radians) and "strength.<role>" (N·m).
//! - `roles()`: the 21 link names of the standard body, in link order.
//! - `humanoid(&Anat) -> BodySpec`: the standard 21-link body of DESIGN.md section 1, standing balanced
//!   with its soles on y = 0, arms hanging, palms toward the thighs.
//! - `com(&BodySpec) -> V3`: the centre of mass of a body in its rest pose.
//! - `JointPrior { kind, axis, range, strength }` and `prior(role, &Anat)`: what a human joint can do, for
//!   every body role and every finger joint role ("digit.index.1.L").
//! - `gains(&BodySpec) -> Vec<(kp, kd, strength)>`: default muscles per link (the formula is at the function).
//! - `envelope(&BodySpec, &Anat) -> Envelope { joints, fit, hands }`: the limits that hold for a body, also
//!   one made from a rig. `joints` is one `EnvJoint { role, kind, axis, twist, range, offset }` per link, in
//!   link order; `fit` is `Fit { score, rows: Vec<FitRow { role, ratio, off_pct, note }>, notes }`: how the
//!   body's proportions sit against a human of that height; `hands` are the two standard hands.
//!   `Envelope::joint(role)`, `Envelope::check_turn(role, q) -> Verdict { ok, clamped, over_deg, why, hint }`
//!   (body links and finger joint roles), `Envelope::hold(&Pose) -> (Pose, how many joints were pulled
//!   back, the worst overshoot in degrees)`.
//! - `tables` (the file anat_tables.rs): every number with its source; `tables::RATIOS` lists the
//!   proportion keys with a plain description of each.
//! - `Hit { a, b, depth, at }`, `collide(spec, pose)`: body parts that have run into each other;
//!   `clear(spec, pose) -> (Pose, hits left)`: the same pose with the offending arm or leg moved out.
//! - `hand(length, side) -> HandSpec`: a standard hand (it rests FLAT: straight fingers, a slight fan).
//!   `hand_on(side, joints) -> Result<HandSpec, String>`: that hand laid on a rig's own finger bones (sized
//!   and turned to the rig's hand as it lies at rest, every joint where the rig has it).
//!   `SYNERGIES`: nine `Synergy { name, angles }` (relaxed, open, spread, fist, point, pinch, hook, knife,
//!   cup), where `angles[digit][joint number] = [bend, spread]` in radians, digits in the order thumb,
//!   index, middle, ring, pinky; `synergy(name)`; `hand_pose(spec, &[(name, weight)]) -> HandPose` (a
//!   weighted sum, filled up to 1 with `relaxed`, held inside the ranges);
//!   `finger_points(spec, pose, digit)`: where a digit's joints and then its tip are in a pose.
//!
//! CONVENTIONS FIXED HERE (other modules build on them)
//! - Space: +x is the figure's left, +y up, +z forward. A positive turn about +x takes up toward forward.
//!   So: a trunk bone bends FORWARD by a positive turn about x; a hanging arm or thigh swings FORWARD by a
//!   NEGATIVE turn about x; a left limb moves out to the side by a positive turn about z, a right one by a
//!   negative turn. `tables::LIMITS` spells out every row.
//! - `Link::limit` rows are the three angles of `geom::split(link.twist, rot)`, in x, y, z order. The right
//!   side is the left side mirrored: rows y and z swap ends and change sign, row x stays.
//! - Hand rest space: fingers point down (-y), the thumb side is forward (+z), the palm faces the body's
//!   middle (-x for a left hand, +x for a right hand). A joint's `flex` axis curls it toward the palm; its
//!   `spread` axis moves it AWAY from the middle finger (the middle finger: toward the index; the thumb:
//!   away from the palm). A joint's turn is "bend first, then spread": qmul(spread turn, bend turn).
//! - Finger joint numbers follow the kit: fingers 0 = palm bone, 1 = knuckle, 2 = middle joint, 3 = end
//!   joint; the thumb has 1, 2, 3.
use crate::geom::*;
use crate::spec::*;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

#[path = "anat_tables.rs"]
pub mod tables;
use tables as tb;
pub use tables::{SYNERGIES, Synergy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sex {
    Male,
    Female,
}

/// One person: how tall, how heavy, which tables, and any number changed by hand
#[derive(Clone, Debug, PartialEq)]
pub struct Anat {
    /// Standing height, metres
    pub stature: f64,
    /// Kilograms
    pub mass: f64,
    pub sex: Sex,
    /// Numbers set by hand, by key (see `Anat::keys`); a key that is absent uses the table
    pub tweak: BTreeMap<String, f64>,
}

/// The standard body's links in order: (role without its side, +1 left / -1 right / 0 middle, parent)
static BODY: [(&str, i8, usize); 21] = [
    ("pelvis", 0, 0),
    ("spine", 0, 0),
    ("chest", 0, 1),
    ("neck", 0, 2),
    ("head", 0, 3),
    ("clavicle", 1, 2),
    ("upperarm", 1, 5),
    ("forearm", 1, 6),
    ("hand", 1, 7),
    ("clavicle", -1, 2),
    ("upperarm", -1, 9),
    ("forearm", -1, 10),
    ("hand", -1, 11),
    ("thigh", 1, 0),
    ("shin", 1, 13),
    ("foot", 1, 14),
    ("toe", 1, 15),
    ("thigh", -1, 0),
    ("shin", -1, 17),
    ("foot", -1, 18),
    ("toe", -1, 19),
];
const AXES: [&str; 3] = ["x", "y", "z"];
const MIN_STATURE: f64 = 0.9;
const MAX_STATURE: f64 = 2.5;
const MIN_MASS: f64 = 15.0;
const MAX_MASS: f64 = 300.0;

/// `v` held between `lo` and `hi`; unlike f64::clamp it never panics on a bad pair
fn clampf(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

fn fix(v: f64, lo: f64, hi: f64, or: f64) -> f64 {
    if v.is_finite() { clampf(v, lo, hi) } else { or }
}

/// The 21 link names of the standard body, in link order
pub fn roles() -> Vec<String> {
    BODY.iter().map(|b| format!("{}{}", b.0, match b.1 { 1 => ".L", -1 => ".R", _ => "" })).collect()
}

/// A role without its ".L" or ".R"
fn base_of(role: &str) -> &str {
    role.strip_suffix(".L").or_else(|| role.strip_suffix(".R")).unwrap_or(role)
}

/// A body role as (its table name, +1 for left or middle / -1 for right); None when it is not a body role
fn role_parts(role: &str) -> Option<(&'static str, f64)> {
    let (base, side) = if let Some(b) = role.strip_suffix(".L") {
        (b, 1.0)
    } else if let Some(b) = role.strip_suffix(".R") {
        (b, -1.0)
    } else {
        (role, 0.0)
    };
    let row = BODY.iter().find(|r| r.0 == base)?;
    if (row.1 == 0) != (side == 0.0) {
        return None;
    }
    Some((row.0, if side == 0.0 { 1.0 } else { side }))
}

/// The one axis of the body's hinges (bending is a positive turn about it)
fn hinge_axis(base: &str) -> Option<V3> {
    match base {
        "forearm" | "toe" => Some([-1.0, 0.0, 0.0]),
        "shin" => Some(X),
        _ => None,
    }
}

/// Which axis the bone lies along in the standard body (the twist axis of its limit)
fn twist_of(base: &str) -> usize {
    match base {
        "clavicle" => 0,
        "foot" | "toe" => 2,
        _ => 1,
    }
}

/// "range.thigh.L.x.lo" as (role, row 0..2, 0 for lo / 1 for hi)
fn range_key(key: &str) -> Option<(&str, usize, usize)> {
    let rest = key.strip_prefix("range.")?;
    let (rest, end) = if let Some(r) = rest.strip_suffix(".lo") { (r, 0) } else { (rest.strip_suffix(".hi")?, 1) };
    let (role, ax) = rest.rsplit_once('.')?;
    Some((role, AXES.iter().position(|a| *a == ax)?, end))
}

/// 1 = a proportion, 2 = a joint range bound, 3 = a joint strength; None = no such key
fn key_kind(key: &str) -> Option<u8> {
    if tb::RATIOS.iter().any(|r| r.0 == key) {
        return Some(1);
    }
    if let Some((role, row, _)) = range_key(key) {
        let base = role_parts(role)?.0;
        return if base == "pelvis" || (hinge_axis(base).is_some() && row > 0) { None } else { Some(2) };
    }
    let role = key.strip_prefix("strength.")?;
    if role_parts(role)?.0 == "pelvis" { None } else { Some(3) }
}

fn key_help() -> String {
    let plain: Vec<&str> = ["stature", "mass", "sex"].into_iter().chain(tb::RATIOS.iter().map(|r| r.0)).collect();
    format!(
        "The keys are: {}; and for each joint range.<role>.<x|y|z>.<lo|hi> (radians; a hinge has x only) and \
         strength.<role> (newton metres), where <role> is one of: {}",
        plain.join(", "),
        roles()[1..].join(", ")
    )
}

impl Anat {
    /// An adult of this height (m) and mass (kg). Values outside 0.9..2.5 m and 15..300 kg are pulled in.
    pub fn adult(stature: f64, mass: f64, sex: Sex) -> Anat {
        Anat {
            stature: fix(stature, MIN_STATURE, MAX_STATURE, tb::REF_STATURE),
            mass: fix(mass, MIN_MASS, MAX_MASS, tb::REF_MASS),
            sex,
            tweak: BTreeMap::new(),
        }
    }

    /// Height and mass made safe to build with (the fields are public, so they can hold anything)
    fn sane(&self) -> (f64, f64) {
        (fix(self.stature, MIN_STATURE, MAX_STATURE, tb::REF_STATURE), fix(self.mass, MIN_MASS, MAX_MASS, tb::REF_MASS))
    }

    /// How thick this body is for its height: 1 for the reference build (75 kg at 1.78 m)
    fn build(&self) -> f64 {
        let (h, m) = self.sane();
        ((m / (h * h)) / (tb::REF_MASS / (tb::REF_STATURE * tb::REF_STATURE))).sqrt()
    }

    /// Mass times height against the reference man's: what strengths scale by
    fn size(&self) -> f64 {
        let (h, m) = self.sane();
        m * h / (tb::REF_MASS * tb::REF_STATURE)
    }

    /// A proportion: the hand-set value, or the table's
    fn ratio(&self, key: &str) -> f64 {
        if let Some(v) = self.tweak.get(key) {
            if v.is_finite() && *v > 0.0 {
                return *v;
            }
        }
        tb::RATIOS.iter().find(|r| r.0 == key).map(|r| r.1).unwrap_or(0.0)
    }

    /// Every key `get` and `set` know
    pub fn keys() -> Vec<String> {
        let mut k: Vec<String> = ["stature", "mass", "sex"].iter().map(|s| s.to_string()).collect();
        k.extend(tb::RATIOS.iter().map(|r| r.0.to_string()));
        let all = roles();
        for role in all.iter().skip(1) {
            let rows = if hinge_axis(base_of(role)).is_some() { 1 } else { 3 };
            for ax in AXES.iter().take(rows) {
                k.push(format!("range.{role}.{ax}.lo"));
                k.push(format!("range.{role}.{ax}.hi"));
            }
        }
        k.extend(all.iter().skip(1).map(|role| format!("strength.{role}")));
        k
    }

    /// The number under this key as it stands now (hand-set or from the tables); None for an unknown key
    pub fn get(&self, key: &str) -> Option<f64> {
        match key {
            "stature" => Some(self.stature),
            "mass" => Some(self.mass),
            "sex" => Some(if self.sex == Sex::Male { 0.0 } else { 1.0 }),
            _ => match key_kind(key)? {
                1 => Some(self.ratio(key)),
                2 => {
                    let (role, row, end) = range_key(key)?;
                    prior(role, self).map(|p| p.range[row][end])
                }
                _ => prior(key.strip_prefix("strength.")?, self).map(|p| p.strength),
            },
        }
    }

    /// Set one number by key. An unknown key or a value that makes no sense is refused with the reason.
    pub fn set(&mut self, key: &str, value: f64) -> Result<(), String> {
        if !value.is_finite() {
            return Err(format!("{key} needs a number; it was given {value}"));
        }
        let within = |lo: f64, hi: f64, what: &str| {
            if value >= lo && value <= hi {
                Ok(())
            } else {
                Err(format!("{key} is {what}: give a value from {lo} to {hi} (it was given {value})"))
            }
        };
        match key {
            "stature" => {
                within(MIN_STATURE, MAX_STATURE, "the standing height in metres")?;
                self.stature = value;
            }
            "mass" => {
                within(MIN_MASS, MAX_MASS, "the body's mass in kilograms")?;
                self.mass = value;
            }
            "sex" => {
                if value != 0.0 && value != 1.0 {
                    return Err(format!("sex is 0 for a man's tables or 1 for a woman's (it was given {value})"));
                }
                self.sex = if value == 0.0 { Sex::Male } else { Sex::Female };
            }
            _ => {
                match key_kind(key) {
                    Some(1) => within(0.001, 2.0, "a share of the standing height (or of the foot's length)")?,
                    Some(2) => within(-PI, PI, "a joint range bound in radians")?,
                    Some(3) => within(0.0, 5000.0, "a joint's strength in newton metres")?,
                    _ => return Err(format!("there is no key \"{key}\". {}", key_help())),
                }
                self.tweak.insert(key.to_string(), value);
            }
        }
        Ok(())
    }
}

/// What a human joint can do
#[derive(Clone, Debug, PartialEq)]
pub struct JointPrior {
    /// "hinge" (one axis), "ball" (three), "saddle" or "condyloid" (two: bend and spread)
    pub kind: &'static str,
    /// A hinge's axis; for a ball the axis its bone lies along (the twist axis of `range`); for a finger
    /// joint the axis it bends about (hand rest space)
    pub axis: V3,
    /// Radians, [lowest, highest]. A ball: the three angles of `geom::split` about x, y, z. A hinge: row 0
    /// is the bend about `axis`. A finger joint: row 0 the bend, row 1 the sideways spread, row 2 unused.
    pub range: [[f64; 2]; 3],
    /// The most torque its muscles give, N·m, for this person
    pub strength: f64,
}

fn sex_share(anat: &Anat, upper: bool) -> f64 {
    match (anat.sex, upper) {
        (Sex::Male, _) => 1.0,
        (Sex::Female, true) => tb::FEMALE_UPPER,
        (Sex::Female, false) => tb::FEMALE_LOWER,
    }
}

fn strength_of(role: &str, base: &str, anat: &Anat) -> f64 {
    if let Some(v) = anat.tweak.get(&format!("strength.{role}")) {
        if v.is_finite() && *v >= 0.0 {
            return *v;
        }
    }
    match tb::STRENGTH.iter().find(|s| s.0 == base) {
        Some(row) => row.1 * anat.size() * sex_share(anat, row.2),
        None => 0.0,
    }
}

/// What a human joint of this role can do, for this person. Body roles ("thigh.L") and finger joint roles
/// ("digit.index.1.L") are known; anything else gives None. The pelvis is free: it comes back as a ball
/// with a full turn of range and no strength.
pub fn prior(role: &str, anat: &Anat) -> Option<JointPrior> {
    if role.starts_with("digit.") {
        return digit_prior(role, anat);
    }
    let (base, side) = role_parts(role)?;
    if base == "pelvis" {
        return Some(JointPrior { kind: "ball", axis: Y, range: [[-PI, PI]; 3], strength: 0.0 });
    }
    let deg = tb::LIMITS.iter().find(|r| r.0 == base)?.1;
    let hinge = hinge_axis(base);
    let mut range = [[0.0; 2]; 3];
    for row in 0..(if hinge.is_some() { 1 } else { 3 }) {
        let (lo, hi) = (deg[row][0].to_radians(), deg[row][1].to_radians());
        // the right side is the left side in a mirror: turns about y and z change sign, turns about x do not
        range[row] = if side < 0.0 && row > 0 { [-hi, -lo] } else { [lo, hi] };
        for (end, tag) in ["lo", "hi"].iter().enumerate() {
            if let Some(v) = anat.tweak.get(&format!("range.{role}.{}.{tag}", AXES[row])) {
                if v.is_finite() {
                    range[row][end] = clampf(*v, -PI, PI);
                }
            }
        }
        if range[row][0] > range[row][1] {
            range[row].swap(0, 1);
        }
    }
    let (kind, axis) = match hinge {
        Some(a) => ("hinge", a),
        None => ("ball", [X, Y, Z][twist_of(base)]),
    };
    Some(JointPrior { kind, axis, range, strength: strength_of(role, base, anat) })
}

/// The centre of mass of a body in its rest pose
pub fn com(spec: &BodySpec) -> V3 {
    let mut sum = ZERO;
    let mut m = 0.0;
    for l in &spec.links {
        sum = add(sum, scale(l.com, l.mass));
        m += l.mass;
    }
    if m > 0.0 { scale(sum, 1.0 / m) } else { ZERO }
}

/// The standard body: 21 links (DESIGN.md section 1) for this person, standing in body rest space with the
/// soles on y = 0, legs straight, feet pointing forward, arms hanging, palms toward the thighs.
///
/// Lengths are the tables' shares of the height (the eight that stack from floor to crown are rescaled so
/// the body stands exactly `stature` tall); masses are the tables' shares of `mass` (they sum to it);
/// radii come from the girths, thicker for a heavier build. The ankle sits `foot.heel` of the foot's
/// length in front of the heel so that the centre of mass is over the middle of the soles: the rest pose
/// balances.
pub fn humanoid(anat: &Anat) -> BodySpec {
    let (h, mass) = anat.sane();
    let r = |k: &str| anat.ratio(k);
    let male = anat.sex == Sex::Male;
    let pick = |a: f64, b: f64| if male { a } else { b };
    let total: f64 = tb::CHAIN.iter().map(|k| r(*k)).sum();
    let mut y = [0.0; 8];
    let mut up = 0.0;
    for (i, k) in tb::CHAIN.iter().enumerate() {
        up += r(*k) / total * h;
        y[i] = up;
    }
    let [ankle, knee, hip, lumbar, chestj, neckj, headj, _] = y;
    let top = h;
    let fat = anat.build();
    let rad = |k: &str| r(k) * h * fat / TAU;
    let share = |base: &str| tb::MASS.iter().find(|x| x.0 == base).map(|x| pick(x.1, x.2)).unwrap_or(0.0);
    let all: f64 = BODY.iter().map(|b| share(b.0)).sum();
    let kg = |base: &str| share(base) / all * mass;
    let along = |base: &str| tb::COM.iter().find(|x| x.0 == base).map(|x| pick(x.1, x.2)).unwrap_or(0.5);
    // a trunk piece: a rod lying across the body, as deep as the body is front to back
    let slab = |yc: f64, depth: &str, breadth: &str| {
        let (d, b) = (r(depth) * h * fat, r(breadth) * h * fat);
        let half = ((b - d) * 0.5).max(0.0);
        ([-half, yc, 0.0], [half, yc, 0.0], d * 0.5)
    };
    let shy = chestj + r("h.shoulder").min(1.0) * (neckj - chestj);
    let (lu, lf, lh) = (r("len.upperarm") * h, r("len.forearm") * h, r("len.hand") * h);
    let (elbow, wrist) = (shy - lu, shy - lu - lf);
    let (foot_l, foot_w) = (r("len.foot") * h, r("wid.foot") * h);
    let heel = clampf(r("foot.heel"), 0.05, 0.6);
    let ball = clampf(r("foot.ball"), heel + 0.2, 0.95);
    let (zh, zb, zt) = (-heel * foot_l, (ball - heel) * foot_l, (1.0 - heel) * foot_l);
    let toe_y = clampf(r("foot.toe_joint"), 0.02, 0.6) * ankle;
    let rh = r("girth.head") * h / TAU;
    let cap = |a: V3, b: V3, rr: f64| Shape::Capsule { a, b, r: rr };
    let pad = |at: V3, rr: f64, mu: f64| Contact { at, r: rr, mu };

    let mut links: Vec<Link> = Vec::with_capacity(BODY.len());
    for &(base, side, parent) in BODY.iter() {
        let s = side as f64;
        let name = format!("{base}{}", match side { 1 => ".L", -1 => ".R", _ => "" });
        let (hx, sx) = (s * r("wid.hip") * h * 0.5, s * r("wid.shoulder") * h * 0.5);
        let hinge = |ax: f64| Joint::Hinge { axis: [ax, 0.0, 0.0] };
        // joint, where it is, where the bone ends, volume, floor contacts, the point a target means (None =
        // the joint itself), centre of mass (None = along the bone by the table)
        type Row = (Joint, V3, V3, Shape, Vec<Contact>, Option<V3>, Option<V3>);
        let (joint, anchor, end, shape, contacts, point, mid): Row = match base {
            "pelvis" => {
                let (a, b, rr) = slab(hip + 0.45 * (lumbar - hip), "depth.pelvis", "breadth.pelvis");
                let c = lerp(a, b, 0.5);
                (Joint::Free, [0.0, hip, 0.0], [0.0, lumbar, 0.0], cap(a, b, rr), vec![pad(c, rr, 0.6)], None, None)
            }
            "spine" => {
                let (a, b, rr) = slab(0.5 * (lumbar + chestj), "depth.spine", "breadth.spine");
                (Joint::Ball, [0.0, lumbar, 0.0], [0.0, chestj, 0.0], cap(a, b, rr), vec![], None, None)
            }
            "chest" => {
                let (a, b, rr) = slab(0.5 * (chestj + neckj), "depth.chest", "breadth.chest");
                let c = lerp(a, b, 0.5);
                (Joint::Ball, [0.0, chestj, 0.0], [0.0, neckj, 0.0], cap(a, b, rr), vec![pad(c, rr, 0.6)], None, None)
            }
            "neck" => {
                let (a, e) = ([0.0, neckj, 0.0], [0.0, headj, 0.0]);
                (Joint::Ball, a, e, cap(a, e, rad("girth.neck")), vec![], None, None)
            }
            "head" => {
                let c = [0.0, top - rh, 0.0];
                // the head's own centre of mass, placed so head and neck together match de Leva's one piece
                let (mh, mn) = (kg("head"), kg("neck"));
                let both = top - pick(tb::HEAD_NECK_COM.0, tb::HEAD_NECK_COM.1) * (top - neckj);
                let yh = clampf((both * (mh + mn) - mn * 0.5 * (neckj + headj)) / mh, headj, top);
                let shape = Shape::Ball { c, r: rh };
                (Joint::Ball, [0.0, headj, 0.0], [0.0, top, 0.0], shape, vec![pad(c, rh, 0.6)], Some(c), Some([0.0, yh, 0.0]))
            }
            "clavicle" => {
                let (a, e) = ([s * tb::CLAV_X * h, shy + tb::CLAV_UP * h, 0.0], [sx, shy, 0.0]);
                (Joint::Ball, a, e, cap(a, e, tb::CLAV_R * h * fat), vec![], None, None)
            }
            "upperarm" => {
                let (a, e) = ([sx, shy, 0.0], [sx, elbow, 0.0]);
                (Joint::Ball, a, e, cap(a, e, rad("girth.upperarm")), vec![], None, None)
            }
            "forearm" => {
                let (a, e) = ([sx, elbow, 0.0], [sx, wrist, 0.0]);
                let rr = rad("girth.forearm");
                (hinge(-1.0), a, e, cap(a, e, rr), vec![pad(a, rr, 0.6)], None, None)
            }
            "hand" => {
                let (a, e) = ([sx, wrist, 0.0], [sx, wrist - lh, 0.0]);
                let rr = 0.18 * lh;
                let palm = add(a, hand(lh, if side > 0 { Side::Left } else { Side::Right }).palm);
                let shape = cap([sx, wrist - rr, 0.0], [sx, wrist - lh + rr, 0.0], rr);
                (Joint::Ball, a, e, shape, vec![pad(palm, 0.03, 0.6)], Some(palm), None)
            }
            "thigh" => {
                let (a, e) = ([hx, hip, 0.0], [hx, knee, 0.0]);
                (Joint::Ball, a, e, cap(a, e, rad("girth.thigh")), vec![], None, None)
            }
            "shin" => {
                let (a, e) = ([hx, knee, 0.0], [hx, ankle, 0.0]);
                let rr = rad("girth.shin");
                (hinge(1.0), a, e, cap(a, e, rr), vec![pad(a, rr, 0.6)], None, None)
            }
            "foot" => {
                let (x0, x1) = (hx - 0.5 * foot_w, hx + 0.5 * foot_w);
                // the foot's own centre of mass, placed so foot and toes together match de Leva's one piece
                let (mf, mt) = (kg("foot"), kg("toe"));
                let both = zh + pick(tb::FOOT_COM.0, tb::FOOT_COM.1) * foot_l;
                let zc = clampf((both * (mf + mt) - mt * 0.5 * (zb + zt)) / mf, zh, zb);
                let sole = vec![
                    pad([x0, 0.0, zh], 0.0, 0.9),
                    pad([x1, 0.0, zh], 0.0, 0.9),
                    pad([x0, 0.0, zb], 0.0, 0.9),
                    pad([x1, 0.0, zb], 0.0, 0.9),
                ];
                let shape = Shape::Box { lo: [x0, 0.0, zh], hi: [x1, ankle, zb] };
                let middle = [hx, 0.0, 0.5 * (zh + zb)];
                (Joint::Ball, [hx, ankle, 0.0], [hx, toe_y, zb], shape, sole, Some(middle), Some([hx, 0.45 * ankle, zc]))
            }
            _ => {
                let (x0, x1) = (hx - 0.5 * foot_w, hx + 0.5 * foot_w);
                let tips = vec![pad([hx - 0.4 * foot_w, 0.0, zt], 0.0, 0.9), pad([hx + 0.4 * foot_w, 0.0, zt], 0.0, 0.9)];
                let shape = Shape::Box { lo: [x0, 0.0, zb], hi: [x1, 2.0 * toe_y, zt] };
                (hinge(-1.0), [hx, toe_y, zb], [hx, toe_y, zt], shape, tips, None, None)
            }
        };
        let limit = prior(&name, anat).map(|p| p.range).unwrap_or([[-PI, PI]; 3]);
        links.push(Link {
            name,
            parent: if base == "pelvis" { None } else { Some(parent) },
            joint,
            anchor,
            end,
            point: point.unwrap_or(anchor),
            mass: kg(base),
            com: mid.unwrap_or_else(|| lerp(anchor, end, along(base))),
            shape,
            twist: dominant(sub(end, anchor)),
            limit,
            kp: 0.0,
            kd: 0.0,
            strength: 0.0,
            contacts,
        });
    }
    let mut spec = BodySpec { name: "humanoid".into(), links, stature: h, mass: 0.0 };
    spec.mass = spec.links.iter().map(|l| l.mass).sum();
    let g = gains(&spec);
    for (i, l) in spec.links.iter_mut().enumerate() {
        l.kp = g[i].0;
        l.kd = g[i].1;
        l.strength = prior(&l.name, anat).map(|p| p.strength).unwrap_or(g[i].2);
    }
    spec
}

/// How spread out a link is about its own centre (mean squared distance, square metres), from its volume
fn spread2(s: &Shape) -> f64 {
    match s {
        Shape::Capsule { a, b, r } => {
            let long = dist(*a, *b) + r;
            long * long / 12.0 + r * r * 0.5
        }
        Shape::Box { lo, hi } => {
            let d = sub(*hi, *lo);
            dot(d, d) / 18.0
        }
        Shape::Ball { r, .. } => 0.4 * r * r,
    }
}

/// A link's parent, when it is a link that exists
fn parent_of(spec: &BodySpec, i: usize) -> Option<usize> {
    spec.links[i].parent.filter(|p| *p < spec.links.len() && *p != i)
}

/// True when link `k` is link `i` or hangs from it
fn under(spec: &BodySpec, i: usize, k: usize) -> bool {
    let mut at = Some(k);
    for _ in 0..=spec.links.len() {
        match at {
            Some(c) if c == i => return true,
            Some(c) => at = parent_of(spec, c),
            None => return false,
        }
    }
    false
}

/// Default muscles for every link: (kp in N·m per radian, kd in N·m·s per radian, strength in N·m).
///
/// THE FORMULA (the tuner refines the numbers, this gives it a sane start):
/// - `hang` = the turning inertia of everything that hangs from the joint, about the joint:
///   the sum over those links of mass times (distance from the joint to the link's centre, squared, plus
///   the link's own spread). So kp grows with mass times length squared of what the joint moves.
/// - kp = (2 pi f)^2 * hang, with f = 4 cycles a second for the arms and 3 for the trunk and the legs: left
///   alone, the joint would swing what hangs from it at about that rate.
/// - A leg joint (hip, knee, ankle) also has to hold up the body that stands on it. The weight above it
///   topples with a torque of (mass above) * g * (height above) per radian, so its kp is at least `STAND`
///   (1.5) times that: two legs give three times what standing needs, one leg one and a half.
/// - No kp is below `KP_MIN` (20, scaled by mass times height): toes and wrists move almost nothing.
/// - kd = kp / (pi f): the damping that stops the joint without ringing (damping ratio 1 at f).
/// - strength = the table's peak torque for a 75 kg, 1.78 m man times this body's mass times height over
///   his (a man's values: `humanoid` and `prior` apply the woman's share). A link the table does not know
///   gets 0.6 of its kp (the torque of 0.6 radians of error).
/// The root link is free and has no muscle: (0, 0, 0).
pub fn gains(spec: &BodySpec) -> Vec<(f64, f64, f64)> {
    let size = spec.mass * spec.stature / (tb::REF_MASS * tb::REF_STATURE);
    let size = if size.is_finite() && size > 0.0 { size } else { 1.0 };
    let n = spec.links.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let l = &spec.links[i];
        if l.joint == Joint::Free {
            out.push((0.0, 0.0, 0.0));
            continue;
        }
        let base = base_of(&l.name);
        let (mut hang, mut above) = (0.0, 0.0);
        for k in 0..n {
            let o = &spec.links[k];
            if under(spec, i, k) {
                let d = sub(o.com, l.anchor);
                hang += o.mass * (dot(d, d) + spread2(&o.shape));
            } else if o.com[1] > l.anchor[1] {
                above += o.mass * (o.com[1] - l.anchor[1]);
            }
        }
        let arm = matches!(base, "clavicle" | "upperarm" | "forearm" | "hand");
        let f = if arm { tb::FREQ_ARM } else { tb::FREQ_BODY };
        let mut kp = (TAU * f) * (TAU * f) * hang;
        if matches!(base, "thigh" | "shin" | "foot") {
            kp = kp.max(tb::STAND * above * tb::GRAVITY);
        }
        kp = kp.max(tb::KP_MIN * size);
        let strength = tb::STRENGTH.iter().find(|s| s.0 == base).map(|s| s.1 * size).unwrap_or(0.6 * kp);
        out.push((kp, kp / (PI * f), strength));
    }
    out
}

// ---- volumes: which parts of the body have run into each other ----

/// Two parts of the body that have run into each other
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The two links (a < b)
    pub a: usize,
    pub b: usize,
    /// How far they are into each other, metres, beyond what the rest pose itself has
    pub depth: f64,
    /// Where: the middle between the two nearest points of their centre lines, world
    pub at: V3,
}

const HIT_TOL: f64 = 1e-4;
const CLEAR_ROUNDS: usize = 160;
/// A shoulder or hip can do nothing about a hit nearer to it than this (metres): turning it hardly moves it
const MIN_LEVER: f64 = 0.04;

/// Where every link's joint is and how every link is turned, in the world, for a pose (see spec.rs, POSE)
fn frames(spec: &BodySpec, pose: &Pose) -> (Vec<V3>, Vec<Q4>) {
    let n = spec.links.len();
    let (mut pos, mut rot) = (vec![ZERO; n], vec![IDENT; n]);
    for i in 0..n {
        let q = pose.rot.get(i).copied().map(qnorm).unwrap_or(IDENT);
        match spec.links[i].parent.filter(|p| *p < i) {
            Some(p) => {
                pos[i] = add(pos[p], qrot(rot[p], sub(spec.links[i].anchor, spec.links[p].anchor)));
                rot[i] = qnorm(qmul(rot[p], q));
            }
            None => {
                pos[i] = if i == 0 { pose.root } else { spec.links[i].anchor };
                rot[i] = q;
            }
        }
    }
    (pos, rot)
}

/// A link's volume as a rod with round ends, in rest space: (one end, other end, radius). A box becomes
/// the rod along its longest side, as thick as its thinnest side.
fn rod(s: &Shape) -> (V3, V3, f64) {
    match s {
        Shape::Capsule { a, b, r } => (*a, *b, *r),
        Shape::Ball { c, r } => (*c, *c, *r),
        Shape::Box { lo, hi } => {
            let d = sub(*hi, *lo);
            let k = dominant(d);
            let r = 0.5 * (0..3).filter(|i| *i != k).map(|i| d[i].abs()).fold(f64::MAX, f64::min);
            let c = scale(add(*lo, *hi), 0.5);
            let half = (0.5 * d[k].abs() - r).max(0.0);
            let (mut a, mut b) = (c, c);
            a[k] -= half;
            b[k] += half;
            (a, b, r)
        }
    }
}

/// Every link's rod in the world
fn rods(spec: &BodySpec, pos: &[V3], rot: &[Q4]) -> Vec<(V3, V3, f64)> {
    spec.links
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let (a, b, r) = rod(&l.shape);
            (add(pos[i], qrot(rot[i], sub(a, l.anchor))), add(pos[i], qrot(rot[i], sub(b, l.anchor))), r)
        })
        .collect()
}

/// The nearest points of two straight pieces p1..q1 and p2..q2
fn seg_closest(p1: V3, q1: V3, p2: V3, q2: V3) -> (V3, V3) {
    let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let tiny = 1e-12;
    let (s, t) = if a <= tiny && e <= tiny {
        (0.0, 0.0)
    } else if a <= tiny {
        (0.0, clampf(f / e, 0.0, 1.0))
    } else {
        let c = dot(d1, r);
        if e <= tiny {
            (clampf(-c / a, 0.0, 1.0), 0.0)
        } else {
            let b = dot(d1, d2);
            let den = a * e - b * b;
            let s0 = if den > tiny { clampf((b * f - c * e) / den, 0.0, 1.0) } else { 0.0 };
            let t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                (clampf(-c / a, 0.0, 1.0), 0.0)
            } else if t0 > 1.0 {
                (clampf((b - c) / a, 0.0, 1.0), 1.0)
            } else {
                (s0, t0)
            }
        }
    };
    (add(p1, scale(d1, s)), add(p2, scale(d2, t)))
}

/// Do these two links count for `collide`? Not a link and its parent (they always touch at the joint), and
/// not the collar bones (they lie inside the shoulders).
fn pair_counts(spec: &BodySpec, a: usize, b: usize) -> bool {
    let (la, lb) = (&spec.links[a], &spec.links[b]);
    la.parent != Some(b) && lb.parent != Some(a) && base_of(&la.name) != "clavicle" && base_of(&lb.name) != "clavicle"
}

/// The parts of the body that have run into each other in this pose, deepest first. Each link's volume is
/// taken as a rod with round ends. A link and its parent never count, nor do the collar bones. Only depth
/// beyond what the rest pose itself has counts, so the rest pose has no hits.
pub fn collide(spec: &BodySpec, pose: &Pose) -> Vec<Hit> {
    let n = spec.links.len();
    let (pos, rot) = frames(spec, pose);
    let now = rods(spec, &pos, &rot);
    let rest: Vec<(V3, V3, f64)> = spec.links.iter().map(|l| rod(&l.shape)).collect();
    let mut hits = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            if !pair_counts(spec, a, b) {
                continue;
            }
            let (pa, pb) = seg_closest(now[a].0, now[a].1, now[b].0, now[b].1);
            let into = now[a].2 + now[b].2 - dist(pa, pb);
            if !(into > 0.0) {
                continue;
            }
            let (ra, rb) = seg_closest(rest[a].0, rest[a].1, rest[b].0, rest[b].1);
            let depth = into - (rest[a].2 + rest[b].2 - dist(ra, rb)).max(0.0);
            if depth > HIT_TOL {
                hits.push(Hit { a, b, depth, at: lerp(pa, pb, 0.5) });
            }
        }
    }
    hits.sort_by(|x, y| y.depth.partial_cmp(&x.depth).unwrap_or(std::cmp::Ordering::Equal));
    hits
}

/// The shoulder or hip a link hangs from (the upper arm or thigh above it, or itself); None for the trunk
fn limb_root(spec: &BodySpec, i: usize) -> Option<usize> {
    let mut at = Some(i);
    for _ in 0..=spec.links.len() {
        let c = at?;
        if matches!(base_of(&spec.links[c].name), "upperarm" | "thigh") {
            return Some(c);
        }
        at = parent_of(spec, c);
    }
    None
}

/// The same pose with every limb that has run into the body (or into another limb) moved out: the
/// shoulder or the hip of the offending limb is turned, a little at a time, until it is free; so it moves
/// the least that frees it. A limb that only touches is turned straight away from what it touches; a limb
/// that is deep inside (an arm through the chest) is turned back the way its shoulder came. When two limbs
/// meet, the one whose shoulder or hip is further from rest gives way. Only shoulders and hips are turned;
/// joint ranges are not looked at here (hold the result with `Envelope::hold` if the pose came from
/// outside). Also returns the hits that are left: none when all is clear. Hits between trunk parts, hits
/// inside one limb (a hand on its own upper arm) and hits right at a shoulder or hip cannot be cleared by
/// turning that joint and stay.
pub fn clear(spec: &BodySpec, pose: &Pose) -> (Pose, Vec<Hit>) {
    let mut p = pose.clone();
    p.rot.resize(spec.links.len(), IDENT);
    let mut hits = collide(spec, &p);
    // the last step taken: (which shoulder or hip, its turn before the step, the step as a rotation vector)
    let mut last: Option<(usize, Q4, V3)> = None;
    for round in 0..CLEAR_ROUNDS {
        if hits.is_empty() {
            break;
        }
        let (pos, rot) = frames(spec, &p);
        let now = rods(spec, &pos, &rot);
        // The deepest hit that a limb can get out of, and the limb that gives way: one whose shoulder (hip)
        // can move the point at all (the point is not at the joint itself), and of two such limbs the one
        // whose shoulder (hip) is further from rest. A hit inside one limb is not for its shoulder to solve.
        let mut job = None;
        for h in &hits {
            let (ra, rb) = (limb_root(spec, h.a), limb_root(spec, h.b));
            if ra.is_some() && ra == rb {
                continue;
            }
            let (pa, pb) = seg_closest(now[h.a].0, now[h.a].1, now[h.b].0, now[h.b].1);
            type Cand = (usize, usize, usize, V3, V3);
            let able = |c: &Cand| dist(c.3, pos[c.0]) >= MIN_LEVER;
            let further = |x: Cand, y: Cand| if qangle(IDENT, p.rot[x.0]) >= qangle(IDENT, p.rot[y.0]) { x } else { y };
            let ca: Option<Cand> = ra.map(|r| (r, h.a, h.b, pa, pb));
            let cb: Option<Cand> = rb.map(|r| (r, h.b, h.a, pb, pa));
            let pick = match (ca.filter(able), cb.filter(able)) {
                (Some(x), Some(y)) => Some((further(x, y), false)),
                (Some(x), None) | (None, Some(x)) => Some((x, false)),
                // neither can move its point: the one further from rest goes back the way it came
                (None, None) => match (ca, cb) {
                    (Some(x), Some(y)) => Some((further(x, y), true)),
                    (Some(x), None) | (None, Some(x)) => Some((x, true)),
                    (None, None) => None,
                },
            };
            if let Some((c, home)) = pick {
                // going back is no use to a shoulder (hip) that is at rest already
                if home && qangle(IDENT, p.rot[c.0]) < 1e-6 {
                    continue;
                }
                job = Some((c, h.depth, home));
                break;
            }
        }
        let Some(((root, mine, other, cm, co), depth, home)) = job else { break };
        let par = parent_of(spec, root).map(|k| rot[k]).unwrap_or(IDENT);
        let lever = sub(cm, pos[root]);
        // The shortest way out: turn the shoulder (hip) so the limb's point moves straight away from the
        // other part's centre line.
        let mut gap = sub(cm, co);
        let near = clampf(len(gap) / (now[mine].2 + now[other].2).max(1e-9), 0.0, 1.0);
        if len(gap) < 1e-9 {
            gap = sub(cm, lerp(now[other].0, now[other].1, 0.5));
        }
        if len(gap) < 1e-9 {
            gap = [if spec.links[root].anchor[0] < 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0];
        }
        let short = unit(cross(lever, unit(gap)));
        // The way back: undo the shoulder's (hip's) own turn, so the limb leaves the way it came in.
        let back = unit(qrot(par, scale(qlog(p.rot[root]), -1.0)));
        // A shallow hit (`near` close to 1) takes the shortest way. A deep one, where the centre lines nearly
        // cross and the shortest way may be out the far side of the body, takes the way back. In between, a mix.
        let mut axis = add(scale(short, near), scale(back, 1.0 - near));
        if len(axis) < 1e-9 {
            axis = if len(short) > 0.5 { short } else { back };
        }
        if len(axis) < 1e-9 {
            axis = cross(lever, Z);
        }
        if len(axis) < 1e-9 {
            axis = X;
        }
        let mut angle = clampf((depth + 0.002) / len(lever).max(MIN_LEVER), 0.004, 0.2);
        // After half the rounds stop looking for the shortest way (two parts may be squeezing the limb
        // between them): go back the way the shoulder (hip) came, and not past its rest.
        if (home || round >= CLEAR_ROUNDS / 2) && len(back) > 0.5 {
            axis = back;
            angle = angle.min(qangle(IDENT, p.rot[root]));
        }
        // the turn is in the world; the pose wants it in the frame of the limb's parent
        let step = qmul(qconj(par), qmul(qaxis(axis, angle), par));
        last = Some((root, p.rot[root], qlog(step)));
        p.rot[root] = qnorm(qmul(step, p.rot[root]));
        hits = collide(spec, &p);
    }
    // The last step usually went a little too far. Keep the smallest part of it that still frees the limb
    // (found by halving ten times), so the limb ends just clear and a slowly changing pose gives a slowly
    // changing answer.
    if hits.is_empty() {
        if let Some((root, before, whole)) = last {
            let part = |share: f64| qnorm(qmul(qexp(scale(whole, share)), before));
            let (mut still_in, mut free) = (0.0, 1.0);
            for _ in 0..10 {
                let mid = 0.5 * (still_in + free);
                let mut trial = p.clone();
                trial.rot[root] = part(mid);
                if collide(spec, &trial).is_empty() {
                    free = mid;
                } else {
                    still_in = mid;
                }
            }
            p.rot[root] = part(free);
        }
    }
    (p, hits)
}

// ---- hands ----

/// A standard human hand of this length (wrist to the tip of the middle finger, metres; a length that is
/// not a positive number gives the reference man's 0.192), in hand rest space: the wrist at the origin,
/// fingers pointing down, the thumb side forward, the palm facing the body's middle. Five digits (thumb,
/// index, middle, ring, pinky); each finger has its palm bone first, then knuckle, middle joint, end joint;
/// the thumb has three joints. Bone lengths are Buchholz's shares of the hand's length. See the header for
/// which way `flex` and `spread` turn.
pub fn hand(length: f64, side: Side) -> HandSpec {
    let l = if length.is_finite() && length > 0.0 { length } else { 0.108 * tb::REF_STATURE };
    let normal = if side == Side::Left { [-1.0, 0.0, 0.0] } else { X };
    let across = Z;
    let down = [0.0, -1.0, 0.0];
    // a place given as (down the hand, toward the index side, out of the palm), in hand lengths
    let place = |p: [f64; 3]| add(add(scale(down, p[0] * l), scale(across, p[1] * l)), scale(normal, p[2] * l));
    let lean = |deg: f64| {
        let a = deg.to_radians();
        unit(add(scale(down, a.cos()), scale(across, a.sin())))
    };
    let mut digits = Vec::with_capacity(5);
    for d in 0..5 {
        let thumb = d == 0;
        let finger_dir = if thumb { unit(place(tb::THUMB_DIR)) } else { lean(tb::FINGER_FAN[d]) };
        // the way the digit's pad faces: out of the palm for a finger, across the palm for the thumb
        let pad = if thumb {
            let u = add(scale(normal, 0.6), scale(across, -0.8));
            unit(sub(u, scale(finger_dir, dot(u, finger_dir))))
        } else {
            normal
        };
        let mut at = place(tb::BASE[d]);
        let mut joints = Vec::with_capacity(4);
        for n in (if thumb { 1 } else { 0 })..4 {
            let dir = if !thumb && n == 0 { lean(tb::PALM_FAN[d]) } else { finger_dir };
            let spread_range = [tb::SPREAD[d][n][0].to_radians(), tb::SPREAD[d][n][1].to_radians()];
            let spread = if spread_range == [0.0, 0.0] {
                ZERO
            } else if thumb {
                // about the way the pad faces; the sign makes a positive turn lift the thumb off the palm
                // on either hand (an axis mirrors as a turn does, the pad's facing as a place does)
                scale(pad, if side == Side::Left { 1.0 } else { -1.0 })
            } else {
                scale(unit(cross(dir, across)), if d <= 2 { 1.0 } else { -1.0 })
            };
            joints.push(HandJoint {
                name: format!("digit.{}.{n}{}", tb::DIGITS[d], side.tag()),
                at,
                flex: unit(cross(dir, pad)),
                spread,
                flex_range: [tb::FLEX[d][n][0].to_radians(), tb::FLEX[d][n][1].to_radians()],
                spread_range,
                r: tb::RADIUS[d][n] * l,
            });
            at = add(at, scale(dir, tb::BONES[d][n] * l));
        }
        digits.push(Digit { name: tb::DIGITS[d].to_string(), joints, tip: at, palm_bone: !thumb });
    }
    HandSpec { side, digits, palm: place(tb::PALM), normal, across, length: l }
}

/// A hand laid on a rig's hand: the standard hand, sized and turned to lie as the rig's hand lies at rest,
/// with every joint the rig has put where the rig has it and its axes turned along the rig's finger bones.
/// `joints`: for each finger bone of the rig, the kit's role ("digit.index.1.L"), where its joint is at rest,
/// from the wrist, in the rig's rest axes (metres), and the bone's length (0 when not known: the standard
/// hand's is taken). Joints of the standard hand that the rig lacks are left out: a rig without palm bones
/// gets fingers without them. Err, in words, when the rig lacks a joint the hand solver cannot do without:
/// each of the five digits needs its three joints from the knuckle on.
pub fn hand_on(side: Side, joints: &[(String, V3, f64)]) -> Result<HandSpec, String> {
    let tag = side.tag();
    let rig = |digit: &str, n: usize| -> Option<(V3, f64)> {
        let role = format!("digit.{digit}.{n}{tag}");
        joints.iter().find(|j| j.0 == role).map(|j| (j.1, j.2))
    };
    for d in tb::DIGITS {
        for n in 1..4 {
            match rig(d, n) {
                Some((p, _)) if p.iter().all(|x| x.is_finite()) => {}
                _ => {
                    return Err(format!(
                        "the rig's hand has no bone with the role digit.{d}.{n}{tag} (or its place is not a number): the hand solver needs the three joints of every finger and of the thumb, from the knuckle on"
                    ))
                }
            }
        }
    }
    let plain = hand(0.0, side);
    let of = |h: &HandSpec, digit: &str, n: usize| -> V3 {
        h.digits.iter().find(|d| d.name == digit).and_then(|d| d.joints.iter().find(|j| joint_number(&j.name) == Some(n))).map(|j| j.at).unwrap_or(ZERO)
    };
    // the hand's size: the middle finger from the wrist to its end joint, against the standard hand's
    let reach = |at: &dyn Fn(usize) -> V3| len(at(1)) + dist(at(1), at(2)) + dist(at(2), at(3));
    let size = reach(&|n| rig("middle", n).map(|p| p.0).unwrap_or(ZERO)) / reach(&|n| of(&plain, "middle", n));
    if !(size.is_finite() && size > 0.2 && size < 5.0) {
        return Err(format!("the rig's middle finger measures {size:.2} times a grown hand's: that is no hand the hand solver can close"));
    }
    let std = hand(plain.length * size, side);
    // how a hand lies: down it (wrist to the middle finger's knuckle) and across it (from the little finger's
    // knuckle to the index finger's, squared to `down`)
    let lie = |at: &dyn Fn(&str) -> V3| -> Option<(V3, V3)> {
        let down = at("middle");
        if len(down) < 1e-6 {
            return None;
        }
        let down = unit(down);
        let a = sub(at("index"), at("pinky"));
        let across = sub(a, scale(down, dot(a, down)));
        if len(across) < 1e-6 {
            return None;
        }
        Some((down, unit(across)))
    };
    let flat = format!("the rig's knuckles (digit.index.1{tag}, digit.middle.1{tag}, digit.pinky.1{tag}) lie on one line with the wrist: there is no telling how the hand lies");
    let (d0, a0) = lie(&|d| of(&std, d, 1)).ok_or_else(|| flat.clone())?;
    let (d1, a1) = lie(&|d| rig(d, 1).map(|p| p.0).unwrap_or(ZERO)).ok_or(flat)?;
    let first = qbetween(d0, d1);
    let a0 = qrot(first, a0);
    let twist = dot(cross(a0, a1), d1).atan2(dot(a0, a1));
    let turn = qnorm(qmul(qaxis(d1, twist), first));
    let mut digits = Vec::with_capacity(5);
    for d in &std.digits {
        // the joints of this digit that the rig has, in order: (which joint of the standard digit, where, how long)
        let have: Vec<(usize, V3, f64)> = d.joints.iter().enumerate().filter_map(|(k, j)| rig(&d.name, joint_number(&j.name)?).map(|(p, l)| (k, p, l))).collect();
        let mut out = Vec::with_capacity(have.len());
        let mut tip = ZERO;
        for (i, &(k, p, l)) in have.iter().enumerate() {
            let j = &d.joints[k];
            // the standard bone, turned to the rig's lie
            let std_to = d.joints.get(k + 1).map(|n| n.at).unwrap_or(d.tip);
            let std_bone = qrot(turn, sub(std_to, j.at));
            // the rig's bone: to the next joint, or (the last one) straight on from the bone before it
            let to = match have.get(i + 1) {
                Some(next) => next.1,
                None => {
                    let before = if i > 0 { sub(p, have[i - 1].1) } else { std_bone };
                    let dir = if len(before) > 1e-6 { unit(before) } else { unit(std_bone) };
                    add(p, scale(dir, if l.is_finite() && l > 1e-4 { l } else { len(std_bone) }))
                }
            };
            let fit = if dist(to, p) > 1e-6 && len(std_bone) > 1e-9 { qnorm(qmul(qbetween(unit(std_bone), unit(sub(to, p))), turn)) } else { turn };
            out.push(HandJoint {
                name: j.name.clone(),
                at: p,
                flex: unit(qrot(fit, j.flex)),
                spread: if len(j.spread) > 0.5 { unit(qrot(fit, j.spread)) } else { ZERO },
                flex_range: j.flex_range,
                spread_range: j.spread_range,
                r: j.r,
            });
            tip = to;
        }
        let palm_bone = d.palm_bone && have.first().map(|h| h.0 == 0).unwrap_or(false);
        digits.push(Digit { name: d.name.clone(), joints: out, tip, palm_bone });
    }
    Ok(HandSpec { side, digits, palm: qrot(turn, std.palm), normal: unit(qrot(turn, std.normal)), across: unit(qrot(turn, std.across)), length: std.length })
}

/// The whole-hand shape with this name (one of `SYNERGIES`)
pub fn synergy(name: &str) -> Option<&'static Synergy> {
    SYNERGIES.iter().find(|s| s.name == name)
}

/// The joint number in a finger joint's role: "digit.index.2.L" is 2
fn joint_number(name: &str) -> Option<usize> {
    name.split('.').nth(2)?.parse::<usize>().ok().filter(|n| *n < 4)
}

/// A finger joint's turn for a bend and a spread, each held inside the joint's range: bend, then spread
fn joint_turn(j: &HandJoint, bend: f64, spread: f64) -> Q4 {
    let b = if len(j.flex) > 0.5 { qaxis(j.flex, clampf(bend, j.flex_range[0], j.flex_range[1])) } else { IDENT };
    if len(j.spread) > 0.5 {
        qmul(qaxis(j.spread, clampf(spread, j.spread_range[0], j.spread_range[1])), b)
    } else {
        b
    }
}

/// The hand's pose for a blend of named shapes: each joint's angles are the weighted sum of the shapes'.
/// When the weights add up to less than 1 the rest is the `relaxed` hand, so no weights at all give the
/// relaxed hand and a hand is never flat unless `open` is asked for in full. Unknown names and weights that
/// are not positive numbers are left out. Every angle is held inside its joint's range. Works on any
/// `HandSpec` whose joints carry the kit's role names (a rig's hand with fewer joints too).
pub fn hand_pose(spec: &HandSpec, weights: &[(&str, f64)]) -> HandPose {
    let mut mix: Vec<(&Synergy, f64)> = Vec::new();
    let mut sum = 0.0;
    for (name, w) in weights {
        if let Some(shape) = synergy(name) {
            if w.is_finite() && *w > 0.0 {
                mix.push((shape, *w));
                sum += *w;
            }
        }
    }
    if sum < 1.0 {
        mix.push((&SYNERGIES[0], 1.0 - sum));
    }
    let rot = spec
        .digits
        .iter()
        .map(|dg| {
            let d = tb::DIGITS.iter().position(|x| *x == dg.name);
            dg.joints
                .iter()
                .map(|j| {
                    let (Some(d), Some(n)) = (d, joint_number(&j.name)) else { return IDENT };
                    let (mut bend, mut spread) = (0.0, 0.0);
                    for (shape, w) in &mix {
                        bend += w * shape.angles[d][n][0];
                        spread += w * shape.angles[d][n][1];
                    }
                    joint_turn(j, bend, spread)
                })
                .collect()
        })
        .collect();
    HandPose { rot }
}

/// Where a digit's joints and then its tip are in a pose (hand rest space), from the palm outward. Empty
/// for a digit the hand does not have.
pub fn finger_points(spec: &HandSpec, pose: &HandPose, digit: usize) -> Vec<V3> {
    let Some(dg) = spec.digits.get(digit) else { return Vec::new() };
    let Some(first) = dg.joints.first() else { return vec![dg.tip] };
    let mut out = Vec::with_capacity(dg.joints.len() + 1);
    let (mut q, mut at) = (IDENT, first.at);
    for (k, j) in dg.joints.iter().enumerate() {
        out.push(at);
        let turn = pose.rot.get(digit).and_then(|r| r.get(k)).copied().map(qnorm).unwrap_or(IDENT);
        q = qnorm(qmul(q, turn));
        let next = dg.joints.get(k + 1).map(|x| x.at).unwrap_or(dg.tip);
        at = add(at, qrot(q, sub(next, j.at)));
    }
    out.push(at);
    out
}

/// What a human finger joint can do: its kind, the axis it bends about, bend and spread ranges, strength
fn digit_prior(role: &str, anat: &Anat) -> Option<JointPrior> {
    let side = if role.ends_with(".L") {
        Side::Left
    } else if role.ends_with(".R") {
        Side::Right
    } else {
        return None;
    };
    let n = joint_number(role)?;
    let spec = hand(anat.ratio("len.hand") * anat.sane().0, side);
    for (d, dg) in spec.digits.iter().enumerate() {
        if let Some(j) = dg.joints.iter().find(|j| j.name == role) {
            return Some(JointPrior {
                kind: tb::KIND[d][n],
                axis: j.flex,
                range: [j.flex_range, j.spread_range, [0.0, 0.0]],
                strength: tb::FINGER_STRENGTH[d][n] * anat.size() * sex_share(anat, true),
            });
        }
    }
    None
}

// ---- the envelope: the limits that hold for a body, also one made from a rig ----

/// One joint of an envelope
#[derive(Clone, Debug, PartialEq)]
pub struct EnvJoint {
    /// The link's name
    pub role: String,
    /// "free" (the root), "hinge" or "ball"
    pub kind: &'static str,
    /// A hinge's axis; for a ball the axis `range` twists about
    pub axis: V3,
    /// Which axis (0 x, 1 y, 2 z) the twist row of `range` is about
    pub twist: usize,
    /// Radians [lowest, highest]: a ball's three `geom::split` angles; a hinge's bend in row 0
    pub range: [[f64; 2]; 3],
    /// Identity when this body's bone rests the way the standard body's does. Otherwise (a rig that rests
    /// with its arms out) the turn from the standard rest direction to this body's: `range` is then the
    /// human range and a turn is read as `qmul(turn, offset)`.
    pub offset: Q4,
}

/// How one segment's length sits against a human's of the same height
#[derive(Clone, Debug, PartialEq)]
pub struct FitRow {
    pub role: String,
    /// This body's length over the human's
    pub ratio: f64,
    /// The same as percent off (+ longer, - shorter)
    pub off_pct: f64,
    /// A plain sentence when it is more than 12 % off
    pub note: Option<String>,
}

/// How a body's proportions sit against a human of that height
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// 1 = human proportions, 0 = 25 % or more off on average
    pub score: f64,
    pub rows: Vec<FitRow>,
    /// The sentences of the rows that are more than 12 % off
    pub notes: Vec<String>,
}

/// The limits that hold for one body: `joints` in the body's link order, the fit, and the two standard
/// hands (left, right) that finger joint roles are checked against
#[derive(Clone, Debug, PartialEq)]
pub struct Envelope {
    pub joints: Vec<EnvJoint>,
    pub fit: Fit,
    pub hands: [HandSpec; 2],
}

/// What `Envelope::check_turn` found
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    /// True when the turn is inside the envelope
    pub ok: bool,
    /// The nearest turn that is inside (the turn itself when `ok`)
    pub clamped: Q4,
    /// How far outside, degrees (0 when `ok`)
    pub over_deg: f64,
    /// What is wrong, in plain words (empty when `ok`)
    pub why: String,
    /// What to do instead (empty when `ok`)
    pub hint: String,
}

/// A rig may be this much wider than a human, no more
const WIDER: f64 = 1.15;
/// A turn this far outside (radians) still counts as inside: rounding
const TOL: f64 = 1e-6;
/// A hinge may be this far off its axis (radians, about half a degree) before it is refused
const OFF_TOL: f64 = 0.01;

/// The body's own range where it has one (finite, lowest below highest), the human range where it has
/// none, and never wider than the human range times `WIDER`
fn merge(own: [f64; 2], human: [f64; 2]) -> [f64; 2] {
    if !(own[0].is_finite() && own[1].is_finite() && own[0] < own[1]) {
        return human;
    }
    let lo = own[0].max(human[0] - (WIDER - 1.0) * human[0].abs());
    let hi = own[1].min(human[1] + (WIDER - 1.0) * human[1].abs());
    if lo <= hi { [lo, hi] } else { human }
}

/// The limits that apply to this body, and how its proportions sit against a human of `anat`'s height.
/// Per joint: the body's own limit where it has one, the human prior where it has none, never wider than
/// the prior times 1.15. A link whose rest direction differs from the standard body's (a rig resting with
/// its arms out) is held to the human range through the turn between the two rest directions; its own
/// numbers are then not used, because they are in other axes. A ball joint where a human has a hinge
/// (elbow, knee, toe) is held as that hinge. A link the tables do not know keeps its own limits.
pub fn envelope(spec: &BodySpec, anat: &Anat) -> Envelope {
    let human = humanoid(anat);
    let wide = [-PI, PI];
    let mut joints = Vec::with_capacity(spec.links.len());
    let mut rows = Vec::new();
    for l in &spec.links {
        let p = prior(&l.name, anat);
        let std = human.find(&l.name).map(|i| &human.links[i]);
        let twist = l.twist.min(2);
        let mut j = EnvJoint { role: l.name.clone(), kind: "ball", axis: [X, Y, Z][twist], twist, range: [wide; 3], offset: IDENT };
        match (&l.joint, &p) {
            (Joint::Free, _) => j.kind = "free",
            (Joint::Hinge { axis }, _) => {
                j.kind = "hinge";
                j.axis = unit(*axis);
                let human_row = p.as_ref().filter(|p| p.kind == "hinge").map(|p| p.range[0]).unwrap_or(wide);
                j.range = [merge(l.limit[0], human_row), [0.0, 0.0], [0.0, 0.0]];
            }
            (Joint::Ball, Some(p)) if p.kind == "hinge" => {
                j.kind = "hinge";
                // the human hinge's axis, carried over to the way this body's bone rests
                let dr = sub(l.end, l.anchor);
                let dh = std.map(|s| sub(s.end, s.anchor)).unwrap_or(dr);
                j.axis = if len(dr) < 1e-9 || len(dh) < 1e-9 { p.axis } else { unit(qrot(qbetween(dh, dr), p.axis)) };
                j.range = p.range;
            }
            (Joint::Ball, Some(p)) => {
                let dr = sub(l.end, l.anchor);
                let dh = std.map(|s| sub(s.end, s.anchor)).unwrap_or(dr);
                let same_way = len(dr) < 1e-9 || len(dh) < 1e-9 || dot(unit(dr), unit(dh)) > 0.9986;
                let human_twist = std.map(|s| s.twist).unwrap_or(twist);
                if same_way && human_twist == twist {
                    for row in 0..3 {
                        j.range[row] = merge(l.limit[row], p.range[row]);
                    }
                } else {
                    j.twist = human_twist;
                    j.axis = [X, Y, Z][human_twist];
                    j.range = p.range;
                    j.offset = if same_way { IDENT } else { qbetween(dh, dr) };
                }
            }
            (Joint::Ball, None) => {
                for row in 0..3 {
                    j.range[row] = merge(l.limit[row], wide);
                }
            }
        }
        joints.push(j);
        if let Some(s) = std {
            let (mine, theirs) = (dist(l.anchor, l.end), dist(s.anchor, s.end));
            if theirs > 1e-6 && mine.is_finite() {
                let off = (mine / theirs - 1.0) * 100.0;
                let note = (off.abs() > 12.0).then(|| {
                    format!(
                        "{} is {:.0} % {} than a human's at this height ({:.3} m against {:.3} m)",
                        l.name,
                        off.abs(),
                        if off > 0.0 { "longer" } else { "shorter" },
                        mine,
                        theirs
                    )
                });
                rows.push(FitRow { role: l.name.clone(), ratio: mine / theirs, off_pct: off, note });
            }
        }
    }
    let mean = if rows.is_empty() { 0.0 } else { rows.iter().map(|r| r.off_pct.abs()).sum::<f64>() / rows.len() as f64 };
    let notes = rows.iter().filter_map(|r| r.note.clone()).collect();
    let hand_len = anat.ratio("len.hand") * anat.sane().0;
    Envelope {
        joints,
        fit: Fit { score: clampf(1.0 - mean / 25.0, 0.0, 1.0), rows, notes },
        hands: [hand(hand_len, Side::Left), hand(hand_len, Side::Right)],
    }
}

fn inside(q: Q4) -> Verdict {
    Verdict { ok: true, clamped: q, over_deg: 0.0, why: String::new(), hint: String::new() }
}

/// What a row of a ball joint's range means, in plain words
fn motion(base: &str, row: usize, twist: usize) -> &'static str {
    if row == twist {
        return "twist along the bone";
    }
    match (base, row) {
        ("thigh" | "upperarm", 0) => "swing forward or back",
        ("thigh" | "upperarm", _) => "swing out to the side or across the body",
        ("spine" | "chest" | "neck" | "head", 0) => "bend forward or back",
        ("spine" | "chest" | "neck" | "head", _) => "lean to the side",
        ("hand", 0) => "tilt toward the thumb or the little finger",
        ("hand", _) => "bend toward the palm or the back of the hand",
        ("foot", 0) => "toes up or down",
        ("foot", _) => "toes in or out",
        ("clavicle", 1) => "shoulder forward or back",
        ("clavicle", _) => "shoulder up or down",
        _ => "turn",
    }
}

/// A joint that bends about `flex` and (when `spread` is not zero) spreads about `spread`, and does nothing
/// else: is `q` such a turn inside the two ranges, and the nearest one that is
fn check_axes(role: &str, q: Q4, flex: V3, spread: V3, fr: [f64; 2], sr: [f64; 2]) -> Verdict {
    let q = if q[3] < 0.0 { [-q[0], -q[1], -q[2], -q[3]] } else { q };
    let two = len(spread) > 0.5;
    let bend = 2.0 * dot([q[0], q[1], q[2]], flex).atan2(q[3]);
    let rest = qlog(qmul(q, qconj(qaxis(flex, bend))));
    let side = if two { dot(rest, spread) } else { 0.0 };
    let off = len(sub(rest, scale(spread, side)));
    let (bc, sc) = (clampf(bend, fr[0], fr[1]), clampf(side, sr[0], sr[1]));
    let (db, ds) = ((bend - bc).abs(), (side - sc).abs());
    if off <= OFF_TOL && db <= TOL && ds <= TOL {
        return inside(q);
    }
    let clamped = if two { qmul(qaxis(spread, sc), qaxis(flex, bc)) } else { qaxis(flex, bc) };
    let (lo, hi) = (fr[0].to_degrees(), fr[1].to_degrees());
    let next = match base_of(role) {
        "forearm" => "hand",
        "shin" | "toe" => "foot",
        _ => "joint next to it",
    };
    let (why, hint) = if off > OFF_TOL && off >= db.max(ds) {
        if two {
            (
                format!("{role} bends and spreads but does not twist; this asks {:.0} degrees of twist", off.to_degrees()),
                format!("bend it ({lo:.0} to {hi:.0} degrees) and spread it only, or turn the {next} instead"),
            )
        } else {
            (
                format!(
                    "{role} is a hinge: it bends about one axis only; this asks {:.0} degrees of side bend or twist",
                    off.to_degrees()
                ),
                format!("bend it about its own axis only ({lo:.0} to {hi:.0} degrees), or turn the {next} instead"),
            )
        }
    } else if db >= ds {
        (
            format!("{role} is bent {:.0} degrees; its range is {lo:.0} to {hi:.0}", bend.to_degrees()),
            format!("keep its bend between {lo:.0} and {hi:.0} degrees"),
        )
    } else {
        let (slo, shi) = (sr[0].to_degrees(), sr[1].to_degrees());
        (
            format!("{role} is spread {:.0} degrees to the side; its range is {slo:.0} to {shi:.0}", side.to_degrees()),
            format!("keep its spread between {slo:.0} and {shi:.0} degrees"),
        )
    };
    Verdict { ok: false, clamped, over_deg: off.max(db).max(ds).to_degrees(), why, hint }
}

fn check_ball(j: &EnvJoint, q: Q4) -> Verdict {
    let v = split(j.twist, qmul(q, j.offset));
    let mut c = v;
    let (mut over, mut worst) = (0.0, 0);
    for row in 0..3 {
        c[row] = clampf(v[row], j.range[row][0], j.range[row][1]);
        if (v[row] - c[row]).abs() > over {
            over = (v[row] - c[row]).abs();
            worst = row;
        }
    }
    if over <= TOL {
        return inside(q);
    }
    let (lo, hi) = (j.range[worst][0].to_degrees(), j.range[worst][1].to_degrees());
    Verdict {
        ok: false,
        clamped: qnorm(qmul(join(j.twist, c), qconj(j.offset))),
        over_deg: over.to_degrees(),
        why: format!(
            "{}: its {} is {:.0} degrees; the range there is {lo:.0} to {hi:.0}",
            j.role,
            motion(base_of(&j.role), worst, j.twist),
            v[worst].to_degrees()
        ),
        hint: format!("keep that turn between {lo:.0} and {hi:.0} degrees, or let the joint next to it take part of it"),
    }
}

impl Envelope {
    /// The joint with this link name
    pub fn joint(&self, role: &str) -> Option<&EnvJoint> {
        self.joints.iter().find(|j| j.role == role)
    }

    fn check_joint(j: &EnvJoint, q: Q4) -> Verdict {
        match j.kind {
            "free" => inside(q),
            "hinge" => check_axes(&j.role, q, j.axis, ZERO, j.range[0], [0.0, 0.0]),
            _ => check_ball(j, q),
        }
    }

    /// Is this joint turn (relative to the parent, identity at rest: a `Pose::rot` entry) inside the
    /// envelope, and the nearest turn that is. A hinge turns about its one axis only. `role` is a link of
    /// the body or a finger joint role ("digit.index.2.L": checked against the standard hand). An unknown
    /// role or a turn that is not a quaternion comes back not ok, with the reason.
    pub fn check_turn(&self, role: &str, q: Q4) -> Verdict {
        let norm2: f64 = q.iter().map(|v| v * v).sum();
        if !(norm2.is_finite() && norm2 > 1e-12) {
            return Verdict {
                ok: false,
                clamped: IDENT,
                over_deg: 0.0,
                why: format!("the turn given for {role} is not a turn: its four numbers must be finite and not all zero"),
                hint: "give a quaternion [x y z w]; [0 0 0 1] is no turn at all".into(),
            };
        }
        let q = qnorm(q);
        if let Some(j) = self.joint(role) {
            return Envelope::check_joint(j, q);
        }
        for h in &self.hands {
            for dg in &h.digits {
                if let Some(j) = dg.joints.iter().find(|j| j.name == role) {
                    return check_axes(role, q, j.flex, j.spread, j.flex_range, j.spread_range);
                }
            }
        }
        let names: Vec<&str> = self.joints.iter().map(|j| j.role.as_str()).collect();
        Verdict {
            ok: false,
            clamped: q,
            over_deg: 0.0,
            why: format!("this body has no joint named \"{role}\""),
            hint: format!("its joints are: {}; finger joints are digit.<thumb|index|middle|ring|pinky>.<n>.<L|R>", names.join(", ")),
        }
    }

    /// A whole pose held to the envelope: every joint turn that is outside is replaced by the nearest one
    /// inside. `pose` must be a pose of the body the envelope was made for (same link order). Returns the
    /// held pose, how many joints were pulled back and the worst overshoot in degrees.
    pub fn hold(&self, pose: &Pose) -> (Pose, usize, f64) {
        let mut out = pose.clone();
        let (mut held, mut worst) = (0, 0.0f64);
        for (i, j) in self.joints.iter().enumerate() {
            let Some(q) = out.rot.get(i).copied() else { break };
            let v = self.check_turn(&j.role, q);
            if !v.ok {
                out.rot[i] = v.clamped;
                held += 1;
                worst = worst.max(v.over_deg);
            }
        }
        (out, held, worst)
    }
}

