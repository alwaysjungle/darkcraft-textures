//! KATA in the engine (engine/ea_kata/KATA.md): a playing figure's physics body, steered from the listener.
//!
//! A `Figure` hangs on an `AnimPlayer` (play.rs). Every frame the player works out the pose the figure would
//! take from its clip and its joint-mods; with physics on, that pose is only the REFERENCE: the body of
//! crate ea_kata follows it with its own muscles under gravity, on a floor with friction, and what is drawn is
//! where the body really is.
//!
//! `Body` is the bridge between the two descriptions of a figure:
//! - `human`: the anatomical body of ea_kata (21 links, arms hanging at rest), made with the RIG'S OWN
//!   proportions (leg, trunk and arm lengths, hip and shoulder width, the foot), so its joints sit where the
//!   rig's do. The solvers run on this one.
//! - `shape`: the same links at the rig's own rest places (a rig may rest with its arms out). It only
//!   carries poses across (`kin::Retarget`: the bones point the same way in both).
//! A pose goes from the kit to KATA with `read` and back with `write`. Both keep the middle of the hips at the
//! same place, and KATA's floor (y = 0) is the plane the rig's soles rest on.
//!
//! Each frame a figure with work to do goes: clip pose (the base) -> the PLANNER bends it toward its targets
//! -> the PHYSICS body follows that with its muscles -> the pose drawn. Both run in whole frames of 1/60 s,
//! whatever the window's frame rate. With physics off the planner's pose is drawn as it is.
//!
//! A figure that is STEERED (`anim.phase`) takes its base from the gait brain of ea_kata instead of its clip:
//! it walks where it is steered, in the style asked for, and its root goes along. The brain is the gait
//! model ("model") unless the phase network is asked for (`brain: "net"`): that network (ea_kata `phase`,
//! read from assets/kata/phase.pfn) has learned the walk from the gait model; it gives the body above the
//! pelvis and the leg in the air, the gait model keeps the clock, the path, the pelvis and the standing leg.
//!
//! A figure's HANDS (kata_hand.rs) are solved apart from its body and laid over the pose last: `anim.hand`
//! closes a hand on a prop or shapes it, `anim.prop` makes the props.
//!
//! Methods (api.rs sends them here): `anim.phys`, `anim.phys.push`, `anim.inpaint`, `anim.phase`,
//! `anim.phase.styles`, `anim.phase.style`, `anim.hand`, `anim.prop`.
use super::rig::{Pose, Rig};
use bevy::math::{Quat, Vec3};
use ea_kata::anat::{self, Anat, Envelope, Sex};
use ea_kata::gait::{self, GaitOut, Steer, Style};
use ea_kata::phase::{Brain, PhaseNet};
use ea_kata::geom::{self, Q4, V3};
use ea_kata::kin::{self, Retarget};
use ea_kata::plan::{Feedback, Hold, Planner, State as PlanState, Target, TargetInfo, TargetState};
use ea_kata::spec::{self, BodySpec};
use ea_kata::track::{PhysOpt, RefHint, Tracker};
use super::kata_hand::Hand;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The solvers run at this many frames a second whatever the window's frame rate is (KATA.md: a frame in a
/// live command is 1/60 of a second)
const TICK: f64 = 1.0 / 60.0;
/// Frames over which a change of brain (clip to gait, gait to clip) is eased in
const FADE: u32 = 20;

/// Gait styles made with `anim.phase.style` (the Lisp word defstyle), by name: eight numbers each
static STYLES: std::sync::Mutex<BTreeMap<String, [f64; 8]>> = std::sync::Mutex::new(BTreeMap::new());

/// A pose where a figure that has walked `home` = [x, z, heading] from its clip's place has it
fn moved(home: [f64; 3], p: &spec::Pose) -> spec::Pose {
    if home == [0.0; 3] {
        return p.clone();
    }
    let q = geom::qaxis(geom::Y, home[2]);
    let at = geom::qrot(q, [p.root[0], 0.0, p.root[2]]);
    let mut out = p.clone();
    out.root = [home[0] + at[0], p.root[1], home[1] + at[2]];
    if let Some(r) = out.rot.first_mut() {
        *r = geom::qnorm(geom::qmul(q, *r));
    }
    out
}

/// `home` and then a walk of `place` (floor place and heading) from there
fn compose(home: [f64; 3], place: ([f64; 2], f64)) -> [f64; 3] {
    let at = geom::qrot(geom::qaxis(geom::Y, home[2]), [place.0[0], 0.0, place.0[1]]);
    [home[0] + at[0], home[1] + at[2], home[2] + place.1]
}

fn dims_json(v: &[f64; 8]) -> Value {
    Value::Object(gait::STYLE_PARTS.iter().zip(v).map(|(k, x)| (k.to_string(), json!(r(*x, 3)))).collect())
}

/// A style from the wire: a name, {name: weight, ...} or eight numbers. Gives the style and how to say it back
fn style_of(v: &Value) -> Result<(Style, Value), String> {
    let custom = STYLES.lock().map_err(|_| "the style table is locked".to_string())?;
    let named = |name: &str| -> Result<[f64; 8], String> {
        if let Some(s) = custom.get(name) {
            return Ok(*s);
        }
        gait::STYLES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s).ok_or_else(|| {
            let mut all: Vec<&str> = gait::STYLES.iter().map(|(n, _)| *n).collect();
            all.extend(custom.keys().map(|k| k.as_str()));
            format!("there is no style called {name}; the styles are: {}", all.join(" "))
        })
    };
    match v {
        Value::String(name) => Ok((Style(named(name)?), json!({ name.as_str(): 1.0 }))),
        Value::Object(parts) => {
            let mut sum = [0.0; 8];
            for (name, w) in parts {
                let w = w.as_f64().filter(|w| w.is_finite()).ok_or_else(|| format!("the weight of the style {name} must be a number"))?;
                for (k, x) in named(name)?.iter().enumerate() {
                    sum[k] += w * x;
                }
            }
            Ok((Style(sum).held(), v.clone()))
        }
        Value::Array(a) if a.len() == 8 => {
            let mut s = [0.0; 8];
            for (k, x) in a.iter().enumerate() {
                s[k] = x.as_f64().filter(|x| x.is_finite()).ok_or("a style given as numbers is eight numbers from -1 to 1")?;
            }
            Ok((Style(s).held(), dims_json(&Style(s).held().0)))
        }
        _ => Err("style: a name (\"exhausted\"), a mix ({\"exhausted\": 0.6, \"proud\": 0.4}) or eight numbers (slump bounce sway arms width cadence lift droop)".into()),
    }
}

/// `anim.phase.styles`: the names of a style's eight parts and every named style
pub fn styles() -> Result<Value, String> {
    let custom = STYLES.lock().map_err(|_| "the style table is locked".to_string())?;
    let mut list: Vec<Value> = gait::STYLES.iter().map(|(n, s)| json!({"name": n, "dims": dims_json(s)})).collect();
    list.extend(custom.iter().map(|(n, s)| json!({"name": n, "dims": dims_json(s), "made": true})));
    Ok(json!({"dims": gait::STYLE_PARTS, "styles": list}))
}

/// `anim.phase.style {id, dims: {slump: 0.7, ...}}`: makes (or changes) a named style; parts left out are 0
pub fn style_put(p: &Value) -> Result<Value, String> {
    let id = p.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).ok_or("id: the style's name")?;
    if gait::STYLES.iter().any(|(n, _)| *n == id) {
        return Err(format!("{id} is one of the built-in styles and cannot be changed: give your style another name"));
    }
    let dims = p.get("dims").and_then(|v| v.as_object()).ok_or("dims: the style's parts, like {\"slump\": 0.7, \"lift\": -0.5}")?;
    let mut s = [0.0; 8];
    for (k, x) in dims {
        let i = gait::STYLE_PARTS.iter().position(|part| part == k).ok_or_else(|| format!("a style has no part called {k}; its parts are: {}", gait::STYLE_PARTS.join(" ")))?;
        s[i] = x.as_f64().filter(|x| (-1.0..=1.0).contains(x)).ok_or_else(|| format!("{k} must be a number from -1 to 1"))?;
    }
    STYLES.lock().map_err(|_| "the style table is locked".to_string())?.insert(id.to_string(), s);
    Ok(json!({"style": {"name": id, "dims": dims_json(&s)}}))
}

pub(super) fn v3(v: Vec3) -> V3 {
    [v.x as f64, v.y as f64, v.z as f64]
}

fn vec3(v: V3) -> Vec3 {
    Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

fn q4(q: Quat) -> Q4 {
    [q.x as f64, q.y as f64, q.z as f64, q.w as f64]
}

pub(super) fn quat(q: Q4) -> Quat {
    Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32).normalize()
}

pub(super) fn r(x: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (x * k).round() / k
}

/// The link whose joint a link's bone runs to (None: the bone ends at its own tip)
fn next_link(name: &str) -> Option<String> {
    let (base, side) = match name.rsplit_once('.') {
        Some((b, s)) if s == "L" || s == "R" => (b, format!(".{s}")),
        _ => (name, String::new()),
    };
    let next = match base {
        "pelvis" => "spine",
        "spine" => "chest",
        "chest" => "neck",
        "neck" => "head",
        "clavicle" => "upperarm",
        "upperarm" => "forearm",
        "forearm" => "hand",
        "thigh" => "shin",
        "shin" => "foot",
        "foot" => "toe",
        _ => return None,
    };
    Some(format!("{next}{side}"))
}

pub struct Body {
    pub human: BodySpec,
    pub shape: BodySpec,
    pub anat: Anat,
    pub env: Envelope,
    to_rig: Retarget,
    from_rig: Retarget,
    /// for each link of `shape`: the rig's bone
    bone: Vec<usize>,
    /// chains whose in-between bones share a turn: (the bone above, the bones between, the bone below)
    spread: Vec<(usize, Vec<usize>, usize)>,
    /// the rig's two hip bones and the human's two thigh links (left, right)
    hip_bone: [usize; 2],
    hip_link: [usize; 2],
    /// a height in the kit's figure space = the same height in KATA's space + lift
    pub lift: f32,
    /// what was not as expected while the body was fitted to the rig
    pub notes: Vec<String>,
}

impl Body {
    pub fn new(rig: &Rig) -> Result<Body, String> {
        let mut notes = Vec::new();
        let rest = |role: &str| rig.role(role).map(|b| rig.bones[b].p_rest);
        for need in ["pelvis", "thigh.L", "thigh.R", "shin.L", "shin.R", "foot.L", "foot.R"] {
            if rig.role(need).is_none() {
                return Err(format!("the rig {} has no bone with the role {need}: a physics body needs a pelvis and two whole legs (rig.describe lists its roles)", rig.file.name));
            }
        }
        let floor = rig.contacts.iter().map(|c| rig.bones[c.bone].p_rest.y + c.lo.y).fold(f32::INFINITY, f32::min);
        let floor = if floor.is_finite() { floor } else { 0.0 };
        let rough = (rig.height - floor) as f64;
        if !(0.5..=3.0).contains(&rough) {
            return Err(format!("the rig {} stands {rough:.2} m tall: a physics body needs a figure between 0.5 and 3 m", rig.file.name));
        }
        let sex = if rig.file.name.ends_with("_f") { Sex::Female } else { Sex::Male };
        let table = Anat::adult(rough, 70.0, sex);
        let share = |key: &str| table.get(key).unwrap_or(0.1);
        let far = |p: Option<Vec3>, q: Option<Vec3>| p.zip(q).map(|(p, q)| p.distance(q) as f64).filter(|d| d.is_finite() && *d > 1e-3);
        let hips = rest("thigh.L").zip(rest("thigh.R")).map(|(p, q)| (p + q) * 0.5);
        // The pieces of the chain from the floor up to the joint under the skull, in metres, as the rig has
        // them. The anatomy stacks these pieces to make the body and stretches the stack to the stature it is
        // given, so the stature must be the stack's own height: then every joint sits where the rig's does.
        let (chest_up, neck_up) = match (far(rest("chest"), rest("neck")), far(rest("neck"), rest("head"))) {
            (Some(c), Some(n)) => (Some(c), Some(n)),
            // no neck bone: the chest runs to the head joint, shared out as the tables share it
            _ => match far(rest("chest"), rest("head")) {
                Some(d) => {
                    let (c, n) = (share("len.chest"), share("len.neck"));
                    (Some(d * c / (c + n)), Some(d * n / (c + n)))
                }
                None => (None, None),
            },
        };
        let pieces: [(&str, Option<f64>); 7] = [
            ("h.ankle", rest("foot.L").map(|p| (p.y - floor) as f64).filter(|d| *d > 1e-3)),
            ("len.shin", far(rest("shin.L"), rest("foot.L"))),
            ("len.thigh", far(rest("thigh.L"), rest("shin.L"))),
            ("len.pelvis", far(hips, rest("spine"))),
            ("len.spine", far(rest("spine"), rest("chest"))),
            ("len.chest", chest_up),
            ("len.neck", neck_up),
        ];
        let below: f64 = pieces.iter().map(|(k, m)| m.unwrap_or(share(k) * rough)).sum();
        let stature = below / (1.0 - share("len.head"));
        if !(0.5..=3.0).contains(&stature) {
            return Err(format!("the rig {} measures {stature:.2} m from its joints: a physics body needs a figure between 0.5 and 3 m", rig.file.name));
        }
        let mass: f64 = rig.bones.iter().map(|b| b.mass as f64).sum();
        let mass = if (20.0..=250.0).contains(&mass) { mass } else { 22.0 * stature * stature };
        let mut a = Anat::adult(stature, mass, sex);
        // the rig's own proportions, as shares of that height
        // `whole`: the value is in metres and becomes a share of the height; otherwise it is the share itself
        let mut put = |key: &str, value: Option<f64>, whole: bool| {
            if let Some(v) = value.filter(|v| v.is_finite() && *v > 0.0) {
                if let Err(e) = a.set(key, if whole { v / stature } else { v }) {
                    notes.push(format!("{key}: {e}"));
                }
            }
        };
        for (key, m) in pieces {
            put(key, Some(m.unwrap_or(share(key) * rough)), true);
        }
        put("len.head", Some(share("len.head")), false);
        put("len.upperarm", far(rest("upperarm.L"), rest("forearm.L")), true);
        put("len.forearm", far(rest("forearm.L"), rest("hand.L")), true);
        put("wid.hip", far(rest("thigh.L"), rest("thigh.R")), true);
        put("wid.shoulder", far(rest("upperarm.L"), rest("upperarm.R")), true);
        // how far up the chest piece the shoulders sit (0 its base, 1 the neck's base)
        if let (Some(s), Some(c), Some(n)) = (rest("upperarm.L"), rest("chest"), rest("neck").or(rest("head"))) {
            if n.y - c.y > 1e-3 {
                put("h.shoulder", Some((((s.y - c.y) / (n.y - c.y)) as f64).clamp(0.05, 1.0)), false);
            }
        }
        if let Some(c) = rig.contact("foot.L") {
            let len = (c.hi.z - c.lo.z) as f64;
            put("len.foot", Some(len), true);
            put("wid.foot", Some((c.hi.x - c.lo.x) as f64), true);
            if len > 0.05 {
                put("foot.heel", Some(-c.lo.z as f64 / len), false);
                put("foot.ball", rest("toe.L").zip(rest("foot.L")).map(|(t, f)| (t.z - f.z - c.lo.z) as f64 / len), false);
            }
            // how high the toe joint is, so that a foot that rolls over it turns about the rig's own joint
            put("foot.toe_joint", rest("toe.L").zip(rest("foot.L")).filter(|(_, f)| f.y - floor > 1e-3).map(|(t, f)| ((t.y - floor) / (f.y - floor)) as f64), false);
        }
        let human = anat::humanoid(&a);
        human.check()?;
        let env = anat::envelope(&human, &a);
        // the same links at the rig's rest places
        let mut names: Vec<String> = Vec::new();
        let mut bone: Vec<usize> = Vec::new();
        for role in anat::roles() {
            if let Some(b) = rig.role(&role) {
                names.push(role);
                bone.push(b);
            }
        }
        let at = |b: usize| {
            let p = rig.bones[b].p_rest;
            [p.x as f64, (p.y - floor) as f64, p.z as f64]
        };
        let mut links = Vec::new();
        let mut spread = Vec::new();
        for (i, name) in names.iter().enumerate() {
            let Some(h) = human.find(name) else { return Err(format!("the anatomy has no link {name}")) };
            let mut link = human.links[h].clone();
            // the link it hangs from: the nearest bone above that is a link too
            let mut up_bone = rig.bones[bone[i]].parent;
            let mut passed = Vec::new();
            link.parent = None;
            while let Some(b) = up_bone {
                if let Some(k) = bone.iter().position(|&x| x == b) {
                    link.parent = Some(k);
                    break;
                }
                passed.push(b);
                up_bone = rig.bones[b].parent;
            }
            if i > 0 && link.parent.is_none() {
                return Err(format!("the rig {}: the bone of {name} does not hang from the pelvis", rig.file.name));
            }
            if let Some(k) = link.parent {
                if k >= i {
                    return Err(format!("the rig {}: {name} comes before the bone it hangs from", rig.file.name));
                }
                // a spine or neck of several bones shares the turn out over the bones between
                passed.retain(|&b| rig.bones[b].role.as_deref().is_some_and(|r| r.starts_with("spine") || r.starts_with("neck")));
                if !passed.is_empty() {
                    passed.reverse();
                    spread.push((bone[k], passed, bone[i]));
                }
            }
            link.anchor = at(bone[i]);
            let own = geom::sub(human.links[h].end, human.links[h].anchor);
            link.end = match next_link(name).and_then(|n| names.iter().position(|x| *x == n)) {
                // A foot rests the way the human's does, toes or no toes: both stand flat on the floor at
                // rest, and that is what must match. The line from a rig's ankle to its toe joint is not the
                // way its sole lies (the kata rigs' toe joint sits higher and a little further out than the
                // anatomy's), and matching that line instead pitched the rig's feet 4 degrees toes-down, a
                // centimetre into the floor, whenever a solver stood or walked the body
                Some(_) if name.starts_with("foot") => geom::add(link.anchor, own),
                Some(k) => at(bone[k]),
                // a hand points the way its forearm does; a head and the toes rest the way the human's do
                None if name.starts_with("hand") => match link.parent {
                    Some(k) => geom::add(link.anchor, geom::scale(geom::unit(geom::sub(link.anchor, at(bone[k]))), geom::len(own).max(0.05))),
                    None => geom::add(link.anchor, own),
                },
                None => geom::add(link.anchor, own),
            };
            link.point = link.anchor;
            link.com = geom::lerp(link.anchor, link.end, 0.5);
            links.push(link);
        }
        let shape = BodySpec { name: rig.file.name.clone(), links, stature, mass: human.mass };
        let ankle_rig = rest("foot.L").map(|p| p.y - floor).unwrap_or(0.08);
        let ankle_human = human.find("foot.L").map(|f| human.links[f].anchor[1]).unwrap_or(0.08) as f32;
        let link = |n: &str| human.find(n).ok_or_else(|| format!("the anatomy has no link {n}"));
        Ok(Body {
            to_rig: Retarget::new(&human, &shape),
            from_rig: Retarget::new(&shape, &human),
            hip_bone: [rig.role("thigh.L").unwrap(), rig.role("thigh.R").unwrap()],
            hip_link: [link("thigh.L")?, link("thigh.R")?],
            lift: floor + ankle_rig - ankle_human,
            human,
            shape,
            anat: a,
            env,
            bone,
            spread,
            notes,
        })
    }

    /// The kit's pose as a pose of the human body (KATA's space: the floor at y = 0)
    pub fn read(&self, rig: &Rig, pose: &Pose) -> spec::Pose {
        let w = rig.fk(pose);
        let n = self.shape.links.len();
        let turned: Vec<Q4> = (0..n).map(|i| q4(w.rot[self.bone[i]] * rig.bones[self.bone[i]].w_rest.inverse())).collect();
        let mut rot = Vec::with_capacity(n);
        for i in 0..n {
            let above = self.shape.links[i].parent.map(|p| turned[p]).unwrap_or(geom::IDENT);
            rot.push(geom::qnorm(geom::qmul(geom::qconj(above), turned[i])));
        }
        let mut h = self.from_rig.apply(&spec::Pose { root: self.shape.links[0].anchor, rot });
        let mid = (w.pos[self.hip_bone[0]] + w.pos[self.hip_bone[1]]) * 0.5 - Vec3::Y * self.lift;
        let f = kin::fk(&self.human, &h);
        let have = geom::scale(geom::add(f.pos[self.hip_link[0]], f.pos[self.hip_link[1]]), 0.5);
        h.root = geom::add(h.root, geom::sub(v3(mid), have));
        h
    }

    /// Puts a pose of the human body on the kit's pose: the bones that are links are turned, a spine or neck
    /// of several bones shares the turn out, every other bone keeps what it had, the helpers follow again
    /// `carry` = [x, z, heading]: the figure's own root goes there first (a figure that has walked away
    /// from where its clip stands takes its root along, so its camera, its shadow and its bounds stay with it)
    pub fn write(&self, rig: &Rig, pose: &mut Pose, human: &spec::Pose, carry: Option<[f64; 3]>) {
        // A clip does not bend a spine or a neck evenly. How each in-between bone sits against an even share
        // of its chain's turn in the pose as it comes in is kept, so a body pose that is the clip's own goes
        // back on the rig as the clip itself, bone for bone
        let w0 = rig.fk(pose);
        let d0 = |i: usize| w0.rot[i] * rig.bones[i].w_rest.inverse();
        let own: Vec<Vec<Quat>> = self
            .spread
            .iter()
            .map(|(above, between, below)| {
                let (a, b) = (d0(*above), d0(*below));
                let k = between.len() as f32 + 1.0;
                between.iter().enumerate().map(|(j, m)| (a.slerp(b, (j as f32 + 1.0) / k).inverse() * d0(*m)).normalize()).collect()
            })
            .collect();
        if let Some([x, z, heading]) = carry {
            pose.root.x = x as f32;
            pose.root.z = z as f32;
            pose.yaw = heading as f32;
        }
        let s = self.to_rig.apply(human);
        let n = self.shape.links.len();
        let mut turned: Vec<Q4> = Vec::with_capacity(n);
        for i in 0..n {
            let above = self.shape.links[i].parent.map(|p| turned[p]).unwrap_or(geom::IDENT);
            turned.push(geom::qnorm(geom::qmul(above, s.rot[i])));
        }
        let mut want: Vec<Option<Quat>> = vec![None; rig.bones.len()];
        for i in 0..n {
            want[self.bone[i]] = Some(quat(turned[i]));
        }
        for (c, (above, between, below)) in self.spread.iter().enumerate() {
            if let (Some(a), Some(b)) = (want[*above], want[*below]) {
                let k = between.len() as f32 + 1.0;
                for (j, m) in between.iter().enumerate() {
                    want[*m] = Some((a.slerp(b, (j as f32 + 1.0) / k) * own[c][j]).normalize());
                }
            }
        }
        let yaw = Quat::from_rotation_y(pose.yaw);
        let mut world = vec![Quat::IDENTITY; rig.bones.len()];
        for (i, b) in rig.bones.iter().enumerate() {
            let above = b.parent.map(|p| world[p]).unwrap_or(yaw);
            match want[i] {
                Some(d) => {
                    world[i] = (d * b.w_rest).normalize();
                    let local = above.inverse() * world[i];
                    pose.rot[i] = (b.w_rest * (b.rest_r.inverse() * local) * b.w_rest.inverse()).normalize();
                }
                None => world[i] = above * (b.rest_r * (b.w_rest.inverse() * pose.rot[i] * b.w_rest)),
            }
        }
        rig.drive_from(pose, &self.bone);
        let w = rig.fk(pose);
        let have = (w.pos[self.hip_bone[0]] + w.pos[self.hip_bone[1]]) * 0.5;
        let f = kin::fk(&self.human, human);
        let mid = vec3(geom::scale(geom::add(f.pos[self.hip_link[0]], f.pos[self.hip_link[1]]), 0.5)) + Vec3::Y * self.lift;
        pose.hips += yaw.inverse() * (mid - have);
    }
}

/// The gait brain of a figure that is being steered
struct Walk {
    /// the gait model, and on top of it the phase network when it is switched on (ea_kata `phase::Brain`)
    walker: Brain,
    /// the style as it was asked for, to say back
    style: Value,
    last: Option<GaitOut>,
    /// has the phase network passed its check on this figure's body (None: not tried yet)
    checked: Option<Result<f64, String>>,
}

/// The phase network (assets/kata/phase.pfn) for a body with this many links, read once. None when the file is
/// not there or holds no network for such a body
fn phase_net(spec: &BodySpec) -> Option<PhaseNet> {
    static NETS: std::sync::Mutex<BTreeMap<usize, Option<PhaseNet>>> = std::sync::Mutex::new(BTreeMap::new());
    let mut nets = NETS.lock().ok()?;
    nets.entry(spec.links.len()).or_insert_with(|| PhaseNet::load(super::repo("assets/kata/phase.pfn"), spec).ok()).clone()
}

/// What the engine remembers about one inpainting target, for its replies
struct Aim {
    role: String,
    /// the place, KATA's space
    at: V3,
    window: u32,
    lead: Option<String>,
    /// frames it is held once reached; -1 = until released
    hold: i64,
    info: TargetInfo,
}

pub struct Figure {
    pub body: Body,
    pub tracker: Tracker,
    pub planner: Planner,
    pub on: bool,
    pub show: bool,
    /// the last reference: what the figure would do with no targets and no physics (KATA's space)
    base: Option<spec::Pose>,
    /// where the solvers have the figure after their latest frame (KATA's space)
    now: spec::Pose,
    /// where they had it one solver frame before that, and where the root was carried then and now. What is
    /// DRAWN lies between the two frames, by how much of the next solver frame has gone by: the solvers run at
    /// 60 frames a second, a window at whatever it likes, and without this a window frame that falls between
    /// two solver frames shows the same pose twice and the next one jumps
    prev: spec::Pose,
    carried: [Option<[f64; 3]>; 2],
    /// time not yet spent on a solver frame, seconds
    spare: f64,
    aims: BTreeMap<String, Aim>,
    /// the gait brain, while phase steering is on
    walk: Option<Walk>,
    /// where the figure has walked to from where its clip stands: [x, z, heading]
    home: [f64; 3],
    /// a change of brain is eased in from the pose before it: that pose and the frames still to go
    fade: Option<(spec::Pose, u32)>,
    /// why physics switched itself off, if it did
    pub error: Option<String>,
    /// the hand solvers (kata_hand.rs), made the first time a hand is named: [left, right]
    hands: [Option<Hand>; 2],
}

impl Figure {
    /// A figure's body, standing in `pose` (None: the body's rest pose)
    pub fn new(rig: &Rig, pose: Option<&Pose>) -> Result<Figure, String> {
        let body = Body::new(rig)?;
        let start = match pose {
            // the clip's own pose is the animator's: it goes through as it is, also where it is a few degrees
            // outside the anatomy's limits (those hold what the solvers ADD, not the clip)
            Some(p) => body.read(rig, p),
            None => spec::Pose::rest(&body.human),
        };
        let tracker = Tracker::new(&body.human, &start)?;
        let mut planner = Planner::new(&body.human);
        planner.set_floor(0.0);
        let mut fig = Figure { body, tracker, planner, on: false, show: false, base: Some(start.clone()), prev: start.clone(), carried: [None, None], now: start, spare: 0.0, aims: BTreeMap::new(), walk: None, home: [0.0; 3], fade: None, error: None, hands: [None, None] };
        // the muscles given for this figure's whole rig (kata_grad.rs: a rig-wide joint-mod, the rig's file)
        fig.rig_mods(&rig.file.name);
        Ok(fig)
    }

    /// True while a solver has work: physics is on, a target is being reached, held or let go, the figure is
    /// being steered, or it has walked away from where its clip stands
    pub fn active(&self) -> bool {
        self.on || !self.planner.targets().is_empty() || self.walk.is_some() || self.fade.is_some() || self.home != [0.0; 3]
    }

    /// Before a command: while no solver is at work the figure is wherever its clip has it
    pub fn sync(&mut self, rig: &Rig, kit: Option<&Pose>) {
        if !self.active() {
            if let Some(p) = kit {
                self.now = self.body.read(rig, p);
                self.prev = self.now.clone();
                self.carried = [None, None];
                self.base = Some(self.now.clone());
                self.spare = 0.0;
            }
        }
    }

    /// One engine frame. `pose` comes in as what the figure would do by itself (its clip, its joint-mods).
    /// The planner bends that toward its targets, the physics body follows the result with its muscles, and
    /// `pose` goes out as where the figure really is. The solvers run in whole frames of 1/60 s.
    pub fn step(&mut self, rig: &Rig, pose: &mut Pose, dt: f32) {
        self.body_step(rig, pose, dt);
        // the hands come last: their fingers go over whatever the body did
        for h in self.hands.iter_mut().flatten() {
            h.step(pose, dt);
        }
    }

    fn body_step(&mut self, rig: &Rig, pose: &mut Pose, dt: f32) {
        if !self.active() {
            self.spare = 0.0;
            return;
        }
        let clip = moved(self.home, &self.body.read(rig, pose));
        let mut base = clip.clone();
        self.spare = (self.spare + dt as f64).min(0.1);
        while self.spare >= TICK {
            self.spare -= TICK;
            self.prev = self.now.clone();
            // 1. the base: the gait brain when the figure is steered, its clip otherwise
            let mut feet = None;
            let down = self.on && self.tracker.fallen();
            base = match self.walk.as_mut() {
                // a body that has gone down is not walked away from: the gait brain stops where it was
                Some(w) if down => {
                    if w.walker.asked().speed > 0.0 || w.walker.steering().speed > 0.0 {
                        let style = w.walker.asked().style;
                        w.walker.steer(Steer::new(0.0, 0.0, style), 0);
                    }
                    self.base.clone().unwrap_or_else(|| clip.clone())
                }
                Some(w) => {
                    let out = w.walker.step(TICK);
                    let p = self.body.env.hold(&moved(self.home, &out.pose)).0;
                    feet = Some(out.down);
                    w.last = Some(out);
                    p
                }
                None => clip.clone(),
            };
            if let Some((from, left)) = self.fade.take() {
                let s = 1.0 - left as f64 / FADE as f64;
                base = kin::blend(&from, &base, s * s * (3.0 - 2.0 * s));
                if left > 1 {
                    self.fade = Some((from, left - 1));
                }
            }
            // 2. the planner bends it toward its targets
            let planning = !self.planner.targets().is_empty();
            let felt = if self.on && planning {
                let s = self.tracker.state();
                Some(Feedback { com: s.com, com_vel: s.com_vel, feet_down: [s.feet[0].down, s.feet[1].down] })
            } else {
                None
            };
            let (want, hint) = if planning {
                let out = self.planner.step(TICK, &base, felt.as_ref());
                (out.pose, Some(RefHint { feet_down: out.feet_down, com_ref: Some(out.com_ref) }))
            } else {
                (base.clone(), feet.map(|f| RefHint { feet_down: f, com_ref: None }))
            };
            if self.on {
                match self.tracker.step(TICK, &want, hint.as_ref()) {
                    Ok(p) => self.now = p,
                    Err(e) => {
                        self.error = Some(e);
                        self.on = false;
                        self.now = want;
                    }
                }
            } else {
                self.now = want;
            }
            // the figure's root goes where the body really is: where the gait brain has it, plus how far the
            // physics body has got from that on its own feet
            let off = if self.on { self.tracker.anchor() } else { [0.0, 0.0] };
            let carry = match &self.walk {
                Some(w) => Some(compose(self.home, w.walker.place())),
                None if self.home != [0.0; 3] => Some(self.home),
                // a figure that has not walked keeps its clip's own root; its body's small shift shows at the hips
                None => None,
            }
            .map(|c| [c[0] + off[0], c[1] + off[1], c[2]]);
            self.carried = [self.carried[1].or(carry), carry];
        }
        // targets the planner has finished with are forgotten
        let live: Vec<String> = self.planner.targets().into_iter().map(|t| t.id).collect();
        self.aims.retain(|id, _| live.contains(id));
        self.base = Some(base);
        // what is drawn: between the last two solver frames, by the share of the next one that has gone by
        let a = (self.spare / TICK).clamp(0.0, 1.0);
        let shown = kin::blend(&self.prev, &self.now, a);
        let carry = match self.carried {
            [Some(p), Some(n)] => {
                let turn = (n[2] - p[2] + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                Some([p[0] + (n[0] - p[0]) * a, p[1] + (n[1] - p[1]) * a, p[2] + turn * a])
            }
            [_, n] => n,
        };
        self.body.write(rig, pose, &shown, carry);
    }

    /// Stands the body in the pose the figure would have without physics, at rest
    pub fn reset(&mut self) {
        let pose = self.base.clone().unwrap_or_else(|| spec::Pose::rest(&self.body.human));
        self.tracker.reset(&pose);
        self.prev = pose.clone();
        self.now = pose;
        self.error = None;
    }

    /// A place in KATA's space as world metres
    fn world(&self, origin: Vec3, v: V3) -> Value {
        json!([r(origin.x as f64 + v[0], 3), r(origin.y as f64 + self.body.lift as f64 + v[1], 3), r(origin.z as f64 + v[2], 3)])
    }

    /// A `place` from the wire as a point in KATA's space. Figure space is centimetres from the floor under
    /// the pelvis as the figure stands now: x to its left, y up, z the way it faces
    fn place(&self, v: &Value, origin: Vec3) -> Result<V3, String> {
        let help = "a place is {\"space\": \"figure\", \"unit\": \"cm\", \"at\": [x, y, z]} or {\"space\": \"world\", \"unit\": \"m\", \"at\": [x, y, z]}";
        if v.get("prop").is_some() || v.get("name").is_some() {
            return Err("a place on a prop or on another figure's bone is not wired into the engine yet: give the place as (pos x y z) or (world x y z)".into());
        }
        let a = v.get("at").and_then(|a| a.as_array()).filter(|a| a.len() == 3).ok_or(help)?;
        let mut p = [0.0f64; 3];
        for (k, x) in a.iter().enumerate() {
            p[k] = x.as_f64().filter(|x| x.is_finite()).ok_or(help)?;
        }
        let unit = match v.get("unit").and_then(|u| u.as_str()).unwrap_or("m") {
            "cm" => 0.01,
            "m" => 1.0,
            other => return Err(format!("unit {other}: a place is in \"cm\" or \"m\"")),
        };
        let p = geom::scale(p, unit);
        match v.get("space").and_then(|s| s.as_str()).unwrap_or("world") {
            "world" => Ok([p[0] - origin.x as f64, p[1] - origin.y as f64 - self.body.lift as f64, p[2] - origin.z as f64]),
            "figure" => {
                let f = geom::qrot(self.now.rot[0], geom::Z);
                let h = f[0].atan2(f[2]);
                let (s, c) = h.sin_cos();
                Ok([self.now.root[0] + p[0] * c + p[2] * s, p[1], self.now.root[2] - p[0] * s + p[2] * c])
            }
            other => Err(format!("space {other}: a place is in the \"figure\" space or the \"world\" space")),
        }
    }

    fn target_json(&self, t: &TargetState, origin: Vec3) -> Value {
        let state = match t.state {
            PlanState::Reaching => "reaching",
            PlanState::Held => "held",
            PlanState::Late => "late",
            PlanState::Released => "released",
        };
        let role = self.body.human.links.get(t.link).map(|l| l.name.clone()).unwrap_or_default();
        // the error is how far the bone REALLY is from its place in the pose that is drawn (with physics on
        // that is where the muscles have got it to, not where the planner wants it)
        let error = match (self.aims.get(&t.id), self.body.human.links.get(t.link)) {
            (Some(a), Some(l)) if t.state != PlanState::Released => geom::dist(kin::fk(&self.body.human, &self.now).point(&self.body.human, t.link, l.point), a.at),
            _ => t.error,
        };
        let mut out = json!({"id": t.id, "role": role, "state": state, "error_cm": r(error * 100.0, 1), "note": t.note});
        if let Some(a) = self.aims.get(&t.id) {
            out["world"] = self.world(origin, a.at);
            out["window"] = json!(a.window);
            out["window_s"] = json!(r(a.window as f64 * TICK, 2));
            out["lead"] = json!(a.lead);
            out["hold"] = json!(a.hold);
            out["reach"] = json!({"dist_m": r(a.info.reach, 3), "needs_step": a.info.needs_step, "steps": a.info.steps, "eta_frames": a.info.eta_frames});
            if !a.info.note.is_empty() && t.note.is_empty() {
                out["note"] = json!(a.info.note);
            }
        }
        out
    }

    fn link_of(&self, p: &Value, key: &str) -> Result<usize, String> {
        let role = p.get(key).and_then(|v| v.as_str()).ok_or_else(|| format!("{key}: a body part, like \"hand.R\""))?;
        self.body.human.find(role).ok_or_else(|| format!("the body has no part called {role}; its parts are: {}", self.body.human.links.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(" ")))
    }

    /// `anim.inpaint`: set a target, lock a bone where it is, let go, or list
    pub fn inpaint(&mut self, p: &Value, origin: Vec3) -> Result<Value, String> {
        let flag = |k: &str| p.get(k).and_then(|v| v.as_bool()) == Some(true);
        if flag("off") {
            let gone: Vec<Value> = match p.get("id").and_then(|v| v.as_str()).map(String::from).or_else(|| p.get("role").and_then(|v| v.as_str()).map(String::from)) {
                Some(id) => {
                    let found: Vec<TargetState> = self.planner.targets().into_iter().filter(|t| t.id == id).collect();
                    if found.is_empty() {
                        return Err(format!("no target called {id} is set on this figure ((inpaint-targets) lists them)"));
                    }
                    self.planner.clear(&id);
                    found.iter().map(|t| self.target_json(t, origin)).collect()
                }
                None => {
                    let all = self.planner.targets();
                    self.planner.clear_all();
                    all.iter().map(|t| self.target_json(t, origin)).collect()
                }
            };
            return Ok(json!({"released": gone.len(), "targets": gone}));
        }
        if p.get("role").is_none() {
            let list: Vec<Value> = self.planner.targets().iter().map(|t| self.target_json(t, origin)).collect();
            return Ok(json!({"targets": list}));
        }
        let link = self.link_of(p, "role")?;
        let role = self.body.human.links[link].name.clone();
        let (id, aim) = if flag("lock") {
            let info = self.planner.lock(link, &self.now);
            let f = kin::fk(&self.body.human, &self.now);
            let at = f.point(&self.body.human, link, self.body.human.links[link].point);
            (role.clone(), Aim { role: role.clone(), at, window: 0, lead: None, hold: -1, info })
        } else {
            let at = self.place(p.get("place").ok_or("place: where the bone must be")?, origin)?;
            let window = match p.get("window") {
                None | Some(Value::Null) => 30,
                Some(v) => v.as_u64().filter(|w| (1..=36000).contains(w)).ok_or("window: frames until the bone is there, 1 to 36000")? as u32,
            };
            let id = p.get("id").and_then(|v| v.as_str()).unwrap_or(&role).to_string();
            let mut t = Target::new(&id, link, at, window);
            let mut lead = self.body.human.links.first().map(|l| l.name.clone());
            if p.get("lead").is_some_and(|v| !v.is_null()) {
                let l = self.link_of(p, "lead")?;
                t.lead = Some(l);
                lead = Some(self.body.human.links[l].name.clone());
            }
            let hold = p.get("hold").and_then(|v| v.as_i64()).unwrap_or(-1);
            t.hold = match hold {
                h if h < 0 => Hold::Forever,
                0 => Hold::Touch,
                h => Hold::Frames(h.min(1_000_000) as u32),
            };
            if let Some(w) = p.get("weight").and_then(|v| v.as_f64()) {
                if !(0.0..=1.0).contains(&w) {
                    return Err(format!("weight must be from 0 to 1 (got {w})"));
                }
                t.weight = w;
            }
            let info = self.planner.set(t, &self.now);
            (id, Aim { role: role.clone(), at, window, lead, hold, info })
        };
        self.aims.insert(id.clone(), aim);
        let t = self.planner.targets().into_iter().find(|t| t.id == id).ok_or_else(|| format!("the planner did not take the target {id}"))?;
        Ok(json!({"target": self.target_json(&t, origin)}))
    }

    /// `anim.phase`: steer the figure's walk (pace or speed, turn, style), stop steering, or read the state
    pub fn phase(&mut self, p: &Value, origin: Vec3) -> Result<Value, String> {
        let leg = self.body.human.leg();
        if p.get("off").and_then(|v| v.as_bool()) == Some(true) {
            if let Some(w) = self.walk.take() {
                // the figure stays where it has walked to and eases back into its clip there
                self.home = compose(self.home, w.walker.place());
                self.fade = Some((self.now.clone(), FADE));
            }
            return Ok(json!({ "phase": self.phase_state(origin) }));
        }
        let num = |k: &str, lo: f64, hi: f64| -> Result<Option<f64>, String> {
            match p.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => match v.as_f64() {
                    Some(x) if (lo..=hi).contains(&x) => Ok(Some(x)),
                    _ => Err(format!("{k} must be a number from {lo} to {hi} (got {v})")),
                },
            }
        };
        let (pace, speed, turn, blend) = (num("pace", 0.0, 2.0)?, num("speed", 0.0, 9.0)?, num("turn", -360.0, 360.0)?, num("blend", 0.0, 600.0)?);
        if p.get("toward").is_some_and(|v| !v.is_null()) {
            return Err("steering toward a place is not wired into the engine yet: steer with turn (degrees a second) for now".into());
        }
        let style = match p.get("style") {
            None | Some(Value::Null) => None,
            Some(v) => Some(style_of(v)?),
        };
        if pace.is_none() && speed.is_none() && turn.is_none() && style.is_none() && p.get("brain").is_none_or(|v| v.is_null()) {
            return Ok(json!({ "phase": self.phase_state(origin) }));
        }
        if self.walk.is_none() {
            // from its clip into the gait brain: eased in from the pose it is in now
            self.fade = Some((self.now.clone(), FADE));
            let mut brain = Brain::new(&self.body.human, phase_net(&self.body.human));
            // The gait brain starts on the feet the figure stands on. (Left to its own idea of a stand it
            // slid the feet there while the fade ran: 4 cm from the idle clip's stance, and a foot went under
            // the floor on the way.) Its own space is the figure's with `home` taken off.
            let f = kin::fk(&self.body.human, &self.now);
            let back = geom::qaxis(geom::Y, -self.home[2]);
            let foot = |name: &str| {
                self.body.human.find(name).map(|k| {
                    let at = geom::qrot(back, [f.pos[k][0] - self.home[0], 0.0, f.pos[k][2] - self.home[1]]);
                    let ahead = geom::qrot(geom::qmul(back, f.rot[k]), geom::Z);
                    ([at[0], at[2]], ahead[0].atan2(ahead[2]))
                })
            };
            if let (Some(l), Some(r)) = (foot("foot.L"), foot("foot.R")) {
                brain.stand_on([l, r]);
            }
            self.walk = Some(Walk { walker: brain, style: json!({"neutral": 1.0}), last: None, checked: None });
        }
        let w = self.walk.as_mut().unwrap();
        // what is not said stays as it was last asked
        let mut to = w.walker.asked();
        if let Some(v) = speed.or(pace.map(|x| gait::pace_to_speed(x, leg))) {
            to.speed = v;
        }
        if let Some(t) = turn {
            to.turn = t.to_radians();
        } else if to.speed == 0.0 && (speed.is_some() || pace.is_some()) {
            // told to stand and nothing said about turning: a stand is a stand. (A turn on the spot is asked
            // for in words: pace 0 with a turn.)
            to.turn = 0.0;
        }
        if let Some((s, said)) = style {
            to.style = s;
            w.style = said;
        }
        // never "at once": a body picks its speed up and loses it as a body can
        w.walker.steer(Steer::new(to.speed, to.turn, to.style), (blend.unwrap_or(20.0) as u32).max(1));
        let mut notes: Vec<String> = Vec::new();
        // which brain gives the pose: the gait model, or the phase network that learned from it. The
        // network is used on a body only after it has passed its check there (once)
        let was = w.walker.brain();
        match p.get("brain").and_then(|v| v.as_str()) {
            None => {}
            Some("model") => {
                let _ = w.walker.use_net(false);
            }
            Some("net") => {
                if w.checked.is_none() {
                    w.checked = Some(match w.walker.net() {
                        Some(net) => net.check(&self.body.human),
                        None => Err("there is no phase network for this body (assets/kata/phase.pfn is not there, or is for another kind of body)".into()),
                    });
                }
                match w.checked.as_ref().unwrap() {
                    Ok(_) => {
                        let _ = w.walker.use_net(true);
                    }
                    Err(e) => notes.push(format!("{e}: the gait model walks")),
                }
            }
            Some(other) => return Err(format!("brain: \"net\" (the phase network) or \"model\" (the gait model it learned from), not {other}")),
        }
        if w.walker.brain() != was {
            // a change of brain is eased in from the pose before it
            self.fade = Some((self.now.clone(), FADE));
        }
        let mut out = self.phase_state(origin);
        if self.on && to.speed > 1.85 {
            notes.push("physics is on: the physics body has only been shown to walk up to 1.8 m/s (a brisk walk); in a run it may fall".into());
        }
        if !notes.is_empty() {
            out["note"] = json!(notes.join("; "));
        }
        Ok(json!({ "phase": out }))
    }

    fn phase_state(&self, origin: Vec3) -> Value {
        let leg = self.body.human.leg();
        let Some(w) = &self.walk else {
            return json!({"on": false, "brain": "clip", "heading_deg": r(self.home[2].to_degrees(), 1)});
        };
        // `st` is what was asked for, `now` what the body is doing on its way there
        let (st, now) = (w.walker.asked(), w.walker.steering());
        let tm = gait::timing(st.speed, leg, &st.style);
        let tm_now = gait::timing(now.speed, leg, &now.style);
        let off = if self.on { self.tracker.anchor() } else { [0.0, 0.0] };
        let mut at = compose(self.home, w.walker.place());
        at = [at[0] + off[0], at[1] + off[1], at[2]];
        let (phase, down) = w.last.as_ref().map(|o| (o.phase, o.down)).unwrap_or((0.0, [true, true]));
        let path: Vec<Value> = w
            .last
            .as_ref()
            .map(|o| {
                o.path
                    .iter()
                    .map(|q| {
                        let m = compose(self.home, ([q[0], q[2]], 0.0));
                        json!([r(origin.x as f64 + m[0], 2), r(origin.z as f64 + m[1], 2)])
                    })
                    .collect()
            })
            .unwrap_or_default();
        json!({
            "on": true, "phase": r(phase, 3), "pace": r(gait::speed_to_pace(st.speed, leg), 2), "speed_mps": r(st.speed, 2),
            "cadence_hz": r(0.5 * tm.cadence, 2), "stride_m": r(2.0 * tm.step, 2), "heading_deg": r(at[2].to_degrees(), 1),
            "turn_dps": r(st.turn.to_degrees(), 1), "style": w.style, "brain": w.walker.brain(), "feet": {"left": down[0], "right": down[1]},
            "at": [r(origin.x as f64 + at[0], 2), r(origin.z as f64 + at[1], 2)], "path": path,
            "now": {"speed_mps": r(now.speed, 2), "cadence_hz": r(0.5 * tm_now.cadence, 2), "stride_m": r(2.0 * tm_now.step, 2), "turn_dps": r(now.turn.to_degrees(), 1)},
        })
    }

    /// `anim.phys`: settings in, the body's state out. `origin` and `yaw` say where the figure stands
    pub fn phys(&mut self, p: &Value, origin: Vec3) -> Result<Value, String> {
        let mut opt: PhysOpt = self.tracker.opt().clone();
        let num = |k: &str, lo: f64, hi: f64| -> Result<Option<f64>, String> {
            match p.get(k) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => match v.as_f64() {
                    Some(x) if (lo..=hi).contains(&x) => Ok(Some(x)),
                    _ => Err(format!("{k} must be a number from {lo} to {hi} (got {v})")),
                },
            }
        };
        if let Some(x) = num("assist", 0.0, 1.0)? {
            opt.assist = x;
        }
        if let Some(x) = num("friction", 0.0, 4.0)? {
            opt.friction = x;
        }
        if let Some(x) = num("gravity", 0.0, 40.0)? {
            opt.gravity = x;
        }
        if let Some(x) = num("strength", 0.0, 10.0)? {
            opt.strength = x;
        }
        if let Some(x) = num("substeps", 1.0, 64.0)? {
            opt.substeps = x as usize;
        }
        self.tracker.options(opt);
        if let Some(s) = p.get("show").and_then(|v| v.as_bool()) {
            self.show = s;
        }
        let was = self.on;
        if let Some(on) = p.get("on").and_then(|v| v.as_bool()) {
            self.on = on;
        }
        if was && !self.on {
            // the figure stays where its physics body got to (a body that only swayed on the spot goes back to
            // its clip's place)
            let off = self.tracker.anchor();
            if off[0].hypot(off[1]) > 0.02 || self.home != [0.0; 3] || self.walk.is_some() {
                self.home = [self.home[0] + off[0], self.home[1] + off[1], self.home[2]];
            }
            self.tracker.clear_anchor();
        }
        if p.get("reset").and_then(|v| v.as_bool()) == Some(true) || (self.on && !was) {
            self.reset();
        }
        Ok(json!({ "physics": self.state(origin) }))
    }

    /// The body in numbers; places in world metres
    pub fn state(&self, origin: Vec3) -> Value {
        let s = self.tracker.state();
        let place = |v: V3| json!([r(origin.x as f64 + v[0], 3), r(origin.y as f64 + self.body.lift as f64 + v[1], 3), r(origin.z as f64 + v[2], 3)]);
        let foot = |f: &ea_kata::track::Foot| json!({"down": f.down, "force_n": r(f.force, 1), "cop": [r(origin.x as f64 + f.cop[0], 3), r(origin.z as f64 + f.cop[1], 3)]});
        let mut torque: Vec<(String, f64, f64)> = s.torques.iter().map(|(i, nm, share)| (self.body.human.links[*i].name.clone(), *nm, *share)).collect();
        torque.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
        torque.truncate(8);
        let o = self.tracker.opt();
        let mut out = json!({
            "on": self.on, "mass_kg": r(s.mass, 1), "com": place(s.com), "com_vel": [r(s.com_vel[0], 3), r(s.com_vel[1], 3), r(s.com_vel[2], 3)],
            "support": {"margin_cm": r(s.margin * 100.0, 1), "left": foot(&s.feet[0]), "right": foot(&s.feet[1])},
            "assist_n": r(s.assist_n, 1), "assist_pct": r(s.assist_pct, 1), "track_deg": r(s.track_deg, 2), "fallen": s.fallen,
            "torque": torque.iter().map(|(n, nm, share)| json!([n, r(*nm, 1), r(*share, 2)])).collect::<Vec<_>>(),
            "settings": {"assist": o.assist, "friction": o.friction, "gravity": o.gravity, "strength": o.strength, "substeps": o.substeps, "show": self.show},
            "body": {"stature_m": r(self.body.human.stature, 3), "leg_m": r(self.body.human.leg(), 3), "links": self.body.human.links.len()},
        });
        if let Some(e) = &self.error {
            out["error"] = json!(e);
        }
        if !self.body.notes.is_empty() {
            out["notes"] = json!(self.body.notes);
        }
        out
    }

    /// This figure's hand solver, made on the rig's finger bones the first time it is asked for
    pub fn hand_of(&mut self, rig: &Rig, right: bool) -> Result<&mut Hand, String> {
        let k = right as usize;
        if self.hands[k].is_none() {
            self.hands[k] = Some(Hand::new(rig, right)?);
        }
        Ok(self.hands[k].as_mut().unwrap())
    }

    /// `anim.hand`: what a hand is to do (grip a prop, take a shape, let go), or with a side alone its state.
    /// `me` is the figure's name
    pub fn hand(&mut self, rig: &Rig, p: &Value, me: &str) -> Result<Value, String> {
        let sides: &[bool] = match p.get("side").and_then(|v| v.as_str()).unwrap_or("both") {
            "left" => &[false],
            "right" => &[true],
            "both" => &[false, true],
            other => return Err(format!("side: \"left\", \"right\" or \"both\", not {other}")),
        };
        let does = ["grip", "form", "tension", "lag", "order", "frames", "release"].iter().any(|k| p.get(*k).is_some_and(|v| !v.is_null()));
        let mut out = Vec::with_capacity(2);
        for &right in sides {
            let h = self.hand_of(rig, right)?;
            if does {
                h.intent(p, me)?;
            }
            out.push(h.state());
        }
        Ok(if out.len() == 1 { json!({ "hand": out.remove(0) }) } else { json!({"hands": {"left": out[0], "right": out[1]}}) })
    }

    /// `anim.phys.push`: a shove on the body part with this role
    pub fn push(&mut self, p: &Value, yaw: f32) -> Result<Value, String> {
        if !self.on {
            return Err("physics is off for this figure, so a push has nothing to move: (physics :on) first".into());
        }
        let role = p.get("role").and_then(|v| v.as_str()).ok_or("role: the body part to shove, like \"chest\"")?;
        let link = self.body.human.find(role).ok_or_else(|| {
            format!("the physics body has no part called {role}; its parts are: {}", self.body.human.links.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(" "))
        })?;
        let a = p.get("impulse").and_then(|v| v.as_array()).filter(|a| a.len() == 3).ok_or("impulse: [x, y, z] in newton-seconds")?;
        let mut v = [0.0f32; 3];
        for (k, x) in a.iter().enumerate() {
            v[k] = x.as_f64().filter(|x| x.is_finite() && x.abs() <= 2000.0).ok_or("impulse: three numbers, each at most 2000 newton-seconds")? as f32;
        }
        let mut imp = Vec3::from_array(v);
        if p.get("space").and_then(|v| v.as_str()).unwrap_or("figure") != "world" {
            imp = Quat::from_rotation_y(yaw) * imp;
        }
        self.tracker.push(link, v3(imp));
        Ok(json!({"pushed": {"role": role, "impulse_world": [r(imp.x as f64, 2), r(imp.y as f64, 2), r(imp.z as f64, 2)]}}))
    }
}

/// serve.rs entry (through api.rs): the KATA methods need the playing figure
pub fn call(world: &mut bevy::prelude::World, m: &str, p: &Value) -> Result<Value, String> {
    use super::play::{AnimPlayer, AnimRig};
    use bevy::prelude::Name;
    if m == "anim.prop" {
        return super::kata_hand::prop(world, p);
    }
    if m == "anim.grad" && p.get("job").is_some_and(|v| !v.is_null()) {
        return super::kata_grad::grad_poll(p);
    }
    if m == "anim.export" || m == "anim.anat.hand" {
        return Err(format!("{m} is not wired into the engine yet (KATA.md 4.5 lists what is): the anatomy's methods are anim.anat, anim.anat.joint, anim.anat.fit and anim.anat.check"));
    }
    if m.starts_with("anim.anat") && p.get("name").is_none_or(|v| v.is_null()) {
        // a rig by itself: its body as it rests
        let which = p.get("rig").and_then(|v| v.as_str()).ok_or("name: a playing figure, or rig: a rig's name (\"kata_m\")")?;
        let rig = super::api::load_rig(which)?;
        let fig = Figure::new(&rig, None)?;
        return match m {
            "anim.anat" => fig.anat(p),
            "anim.anat.joint" => fig.anat_joint(p),
            "anim.anat.fit" => Ok(fig.anat_fit()),
            "anim.anat.check" => fig.anat_check(&rig, &Pose::rest(rig.bones.len()), p),
            _ => Err(format!("{m} is not wired into the engine yet: the anatomy's methods are anim.anat, anim.anat.joint, anim.anat.fit and anim.anat.check")),
        };
    }
    let name = p.get("name").and_then(|v| v.as_str()).ok_or("name: the playing figure (the name given to anim.play)")?;
    let mut q = world.query::<(&Name, &AnimRig, &mut AnimPlayer)>();
    let Some((_, rig, mut pl)) = q.iter_mut(world).find(|(n, _, _)| n.as_str() == name) else {
        return Err(format!("no figure named {name} is playing (anim.play {{name, clip}} starts one)"));
    };
    if pl.kata.is_none() {
        let fig = Figure::new(&rig.rig, pl.pose.as_ref())?;
        pl.kata = Some(Box::new(fig));
    }
    let (origin, yaw) = (pl.origin, pl.pose.as_ref().map(|p| p.yaw).unwrap_or(0.0));
    let (kit, rig) = (pl.pose.clone(), rig.rig.clone());
    let fig = pl.kata.as_mut().unwrap();
    fig.sync(&rig, kit.as_ref());
    match m {
        "anim.phys" => fig.phys(p, origin),
        "anim.phys.push" => fig.push(p, yaw),
        "anim.inpaint" => fig.inpaint(p, origin),
        "anim.phase" => fig.phase(p, origin),
        "anim.hand" => fig.hand(&rig, p, name),
        "anim.grad" => fig.grad_start(p),
        "anim.muscle" => fig.muscles(&rig.file.name, p),
        "anim.anat" => fig.anat(p),
        "anim.anat.joint" => fig.anat_joint(p),
        "anim.anat.fit" => Ok(fig.anat_fit()),
        "anim.anat.check" => match kit.as_ref() {
            Some(pose) => fig.anat_check(&rig, pose, p),
            None => Err(format!("{name} has not been drawn yet: try again in a moment")),
        },
        _ => Err(format!("no method {m}: the KATA methods are anim.phys, anim.phys.push, anim.inpaint, anim.phase, anim.hand and anim.prop")),
    }
}

/// `anim.mod` with `mode: "muscle"` or `"limit"` (play.rs sends those here): one muscle or one joint's range
/// of a playing figure; or, given a rig's name, of every figure of that rig, now and later
pub fn muscle_mod(world: &mut bevy::prelude::World, p: &Value) -> Result<Value, String> {
    use super::play::{AnimPlayer, AnimRig};
    use bevy::prelude::Name;
    let name = p.get("name").and_then(|v| v.as_str()).ok_or("name: a playing figure, or a rig's name for every figure of that rig")?;
    let mut q = world.query::<(&Name, &AnimRig, &mut AnimPlayer)>();
    if let Some((_, rig, mut pl)) = q.iter_mut(world).find(|(n, _, _)| n.as_str() == name) {
        if pl.kata.is_none() {
            pl.kata = Some(Box::new(Figure::new(&rig.rig, pl.pose.as_ref())?));
        }
        let (mut reply, _, _) = pl.kata.as_mut().unwrap().muscle_mod(p)?;
        reply["name"] = json!(name);
        return Ok(reply);
    }
    // no figure of that name: a rig's name. It is tried on the rig's body first, then given to every figure
    // of that rig that is playing, and remembered for the ones made later
    let rig = super::api::load_rig(name).map_err(|e| format!("no figure named {name} is playing, and no rig has that name ({e})"))?;
    let (mut reply, role, set) = Figure::new(&rig, None)?.muscle_mod(p)?;
    super::kata_grad::rig_mod_put(name, &role, set);
    let mut given = 0;
    for (_, r, mut pl) in q.iter_mut(world) {
        if r.rig.file.name == name {
            if let Some(k) = pl.kata.as_mut() {
                if k.muscle_mod(p).is_ok() {
                    given += 1;
                }
            }
        }
    }
    reply["rig"] = json!(name);
    reply["figures"] = json!(given);
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::api::{clip_path, load_rig};
    use crate::anim::beats::{self, Clip};

    fn idle(rig: &Rig) -> Pose {
        let clip = Clip::load(&clip_path("idle")).unwrap();
        beats::bake(rig, &clip).unwrap().frames[0].pose.clone()
    }

    /// KATA round 1: the body made for a rig has the rig's proportions, and a pose carried to it and back
    /// lands where it was
    #[test]
    fn a_pose_goes_to_the_physics_body_and_comes_back() {
        for name in ["kata_m", "kata_f", "mannequin"] {
            let rig = load_rig(name).unwrap();
            let body = Body::new(&rig).unwrap();
            let pose = idle(&rig);
            let human = body.read(&rig, &pose);
            let mut back = pose.clone();
            body.write(&rig, &mut back, &human, None);
            let (a, b) = (rig.fk(&pose), rig.fk(&back));
            let (mut far, mut turn) = (0.0f32, 0.0f32);
            for role in ["pelvis", "chest", "head", "hand.L", "hand.R", "foot.L", "foot.R", "shin.L", "forearm.R"] {
                let Some(i) = rig.role(role) else { continue };
                far = far.max(a.pos[i].distance(b.pos[i]));
                turn = turn.max(a.rot[i].angle_between(b.rot[i]).to_degrees());
            }
            // and bone for bone: the pose that comes back is the pose that went, also in the bones between two
            // links (a spine's own share of a bend)
            let (mut bone_turn, mut which) = (0.0f32, 0);
            for i in 0..pose.rot.len() {
                let d = if pose.rot[i].dot(back.rot[i]) < 0.0 { pose.rot[i] + back.rot[i] } else { pose.rot[i] - back.rot[i] };
                let t = (2.0 * (0.5 * d.length()).min(1.0).asin()).to_degrees();
                if t > bone_turn {
                    (bone_turn, which) = (t, i);
                }
            }
            println!("KATA| {name}: there and back, the bone that turns most is {} by {bone_turn:.4} deg", rig.bones[which].name);
            assert!(bone_turn < 0.02, "{name}: {} comes back {bone_turn} degrees from where it went", rig.bones[which].name);
            let f = kin::fk(&body.human, &human);
            let ankle = body.human.find("foot.L").unwrap();
            let kit_ankle = a.pos[rig.role("foot.L").unwrap()];
            let off = (vec3(f.pos[ankle]) + Vec3::Y * body.lift).distance(kit_ankle);
            println!(
                "KATA| {name}: body {:.2} m, {:.1} kg, leg {:.3} m (rig leg {:.3}), lift {:.3} m, {} links on {} bones, notes {:?}; idle pose there and back: joints move {:.1} mm, turn {:.2} deg; the body's left ankle is {:.1} mm from the rig's",
                body.human.stature, body.human.mass, body.human.leg(), rig.leg, body.lift, body.shape.links.len(), rig.bones.len(), body.notes,
                far * 1e3, turn, off * 1e3
            );
            assert!(far < 0.02 && turn < 2.0, "{name}: the pose came back {far} m and {turn} degrees off");
            assert!(off < 0.02, "{name}: the body's ankle is {off} m from the rig's");
        }
    }

    /// KATA round 1: with physics on a figure in its idle pose stays on its feet, its soles stay on the floor,
    /// a hard shove knocks it down and a reset stands it up again
    #[test]
    fn a_figure_stands_on_its_own_muscles_and_falls_when_shoved() {
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let mut fig = Figure::new(&rig, Some(&base)).unwrap();
        let s = fig.phys(&json!({"on": true, "assist": 0.15}), Vec3::new(10.0, 2.0, 5.0)).unwrap();
        assert_eq!(s["physics"]["on"], json!(true));
        let floor = rig.contacts.iter().map(|c| rig.bones[c.bone].p_rest.y + c.lo.y).fold(f32::INFINITY, f32::min);
        let (mut high, mut low, mut moved) = (0.0f32, 0.0f32, 0.0f32);
        let mut pose = base.clone();
        for _ in 0..300 {
            pose = base.clone();
            fig.step(&rig, &mut pose, 1.0 / 60.0);
            let w = rig.fk(&pose);
            for c in &rig.contacts {
                let y = w.pos[c.bone].y + c.lo.y - floor;
                high = high.max(y);
                low = low.min(y);
            }
            let p = rig.role("pelvis").unwrap();
            moved = moved.max(w.pos[p].distance(rig.fk(&base).pos[p]));
        }
        let st = fig.state(Vec3::ZERO);
        println!("KATA| kata_m, idle, physics on 5 s: pelvis at most {:.1} mm from the clip's, ankles' soles between {:.1} and {:.1} mm off the floor, state {st}", moved * 1e3, low * 1e3, high * 1e3);
        assert!(fig.error.is_none(), "physics switched itself off: {:?}", fig.error);
        assert_eq!(st["fallen"], json!(false));
        assert!(moved < 0.05 && high < 0.02 && low > -0.02);
        assert!(pose.rot.iter().all(|q| q.is_finite()) && pose.hips.is_finite());
        // a hard shove from the front
        fig.push(&json!({"role": "chest", "impulse": [0, 0, -160]}), 0.0).unwrap();
        for _ in 0..240 {
            pose = base.clone();
            fig.step(&rig, &mut pose, 1.0 / 60.0);
        }
        let st = fig.state(Vec3::ZERO);
        let pelvis = rig.fk(&pose).pos[rig.role("pelvis").unwrap()].y - floor;
        println!("KATA| after a 160 N s shove at the chest: fallen {}, pelvis {:.2} m above the floor", st["fallen"], pelvis);
        assert_eq!(st["fallen"], json!(true));
        assert!(pelvis < 0.6);
        let st = fig.phys(&json!({"reset": true}), Vec3::ZERO).unwrap();
        assert_eq!(st["physics"]["fallen"], json!(false));
        assert!(fig.push(&json!({"role": "elbow", "impulse": [0, 0, 1]}), 0.0).is_err());
        assert!(fig.phys(&json!({"assist": 7}), Vec3::ZERO).is_err());
    }

    /// KATA round 2: a hand target is reached with physics off and with it on, the owner's own example (a
    /// place 1.2 m to the left) is answered with the steps it needs, and letting go gives the figure back to
    /// its clip
    #[test]
    fn a_hand_goes_where_inpaint_target_says() {
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let origin = Vec3::new(10.0, 2.0, 5.0);
        let mut fig = Figure::new(&rig, Some(&base)).unwrap();
        let run = |fig: &mut Figure, frames: usize| {
            let mut pose = base.clone();
            for _ in 0..frames {
                pose = base.clone();
                fig.step(&rig, &mut pose, 1.0 / 60.0);
            }
            pose
        };
        fig.sync(&rig, Some(&base));
        // the right hand 40 cm in front of the body, at chest height, a little to the right
        let set = fig.inpaint(&json!({"role": "hand.R", "place": {"space": "figure", "unit": "cm", "at": [-20, 125, 40]}, "window": 20, "lead": "pelvis"}), origin).unwrap();
        println!("KATA| target set: {set}");
        assert_eq!(set["target"]["role"], json!("hand.R"));
        let want = set["target"]["world"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect::<Vec<_>>();
        let pose = run(&mut fig, 45);
        let list = fig.inpaint(&json!({}), origin).unwrap();
        let wrist = origin + rig.fk(&pose).pos[rig.role("hand.R").unwrap()];
        let off = wrist.distance(Vec3::new(want[0], want[1], want[2]));
        println!("KATA| 45 frames on, physics off: {} ; the rig's wrist is {:.1} cm from the place", list["targets"][0], off * 100.0);
        assert!(list["targets"][0]["error_cm"].as_f64().unwrap() < 1.5);
        assert!(off < 0.16, "the rig's wrist is {off} m from the target: the hand did not go there");
        // the same with the physics body carrying it
        fig.phys(&json!({"on": true}), origin).unwrap();
        run(&mut fig, 150);
        let list = fig.inpaint(&json!({}), origin).unwrap();
        let st = fig.state(origin);
        println!("KATA| 150 frames with physics on: {} ; fallen {}, helper {} %", list["targets"][0], st["fallen"], st["assist_pct"]);
        assert_eq!(st["fallen"], json!(false));
        assert!(list["targets"][0]["error_cm"].as_f64().unwrap() < 8.0);
        fig.phys(&json!({"on": false}), origin).unwrap();
        // letting go: the figure is its clip again
        let gone = fig.inpaint(&json!({"off": true}), origin).unwrap();
        assert_eq!(gone["released"], json!(1));
        // (the angle between two turns that are almost the same, without the rounding of an arc cosine)
        let one = |x: &Quat, y: &Quat| {
            let d = if x.dot(*y) < 0.0 { *x + *y } else { *x - *y };
            2.0 * (0.5 * d.length()).min(1.0).asin()
        };
        let apart = |a: &Pose, b: &Pose| a.rot.iter().zip(&b.rot).map(|(x, y)| one(x, y)).fold(0.0f32, f32::max).to_degrees();
        let (mut before, mut last, mut frames) = (base.clone(), base.clone(), 0);
        while fig.active() && frames < 200 {
            before = last;
            last = base.clone();
            fig.step(&rig, &mut last, 1.0 / 60.0);
            frames += 1;
        }
        assert!(!fig.active(), "a released target must finish blending back");
        // the blend eases into the clip: its last step (onto the clip itself) is no bigger than the one before
        let (end, prior) = (apart(&last, &base), apart(&before, &last));
        let worst = (0..last.rot.len()).max_by(|a, b| one(&last.rot[*a], &base.rot[*a]).total_cmp(&one(&last.rot[*b], &base.rot[*b]))).unwrap();
        let held = fig.body.env.hold(&fig.body.read(&rig, &base));
        println!(
            "KATA| released: back on the clip after {frames} frames; the last two steps of the blend are {prior:.3} and {end:.3} deg (the bone furthest off at the end: {}); the anatomy's limits pull {} joints of the idle pose back, the worst by {:.2} deg",
            rig.bones[worst].name, held.1, held.2
        );
        assert!(end <= prior + 0.05, "the blend back ends with a step of {end} degrees after one of {prior}: that would show as a jump");
        let pose = run(&mut fig, 2);
        assert!(pose.rot == base.rot && pose.hips == base.hips && pose.root == base.root, "with nothing to do the figure must be its clip, untouched; it is {} degrees off", apart(&pose, &base));
        // the owner's example: the right hand 1.2 m to the LEFT, within 15 frames, the pelvis leading
        fig.sync(&rig, Some(&base));
        let far = fig.inpaint(&json!({"role": "hand.R", "place": {"space": "figure", "unit": "cm", "at": [120, 80, 40]}, "window": 15, "lead": "pelvis"}), origin).unwrap();
        println!("KATA| (inpaint-target :r-hand (pos 120 80 40) :frame-window 15 :lead-bone :pelvis) -> {far}");
        let pose = run(&mut fig, 240);
        let list = fig.inpaint(&json!({}), origin).unwrap();
        println!("KATA| 240 frames on: {}", list["targets"][0]);
        assert!(pose.rot.iter().all(|q| q.is_finite()) && pose.hips.is_finite());
        assert!(fig.inpaint(&json!({"role": "hand.R", "place": {"prop": "prop-sword"}}), origin).is_err());
        assert!(fig.inpaint(&json!({"role": "tail", "place": {"space": "world", "unit": "m", "at": [0, 0, 0]}}), origin).is_err());
        assert!(fig.inpaint(&json!({"id": "nothing", "off": true}), origin).is_err());
    }

    /// KATA round 3: a steered figure walks: it covers the ground its speed says, its root goes with it, its
    /// planted feet stay put on the floor, a turn bends its path, a style changes its walk, and when the
    /// steering stops it stays where it walked to
    #[test]
    fn a_steered_figure_walks_where_it_is_steered() {
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let origin = Vec3::new(10.0, 2.0, 5.0);
        let floor = rig.contacts.iter().map(|c| rig.bones[c.bone].p_rest.y + c.lo.y).fold(f32::INFINITY, f32::min);
        let mut fig = Figure::new(&rig, Some(&base)).unwrap();
        fig.sync(&rig, Some(&base));
        let set = fig.phase(&json!({"pace": 0.5, "style": "neutral"}), origin).unwrap();
        println!("KATA| steer set: {set}");
        assert_eq!(set["phase"]["on"], json!(true));
        assert_eq!(set["phase"]["brain"], json!("model"));
        let speed = set["phase"]["speed_mps"].as_f64().unwrap() as f32;
        // 6 s of walking (the first 3 s it picks its speed up as a body can): where the root goes in the last
        // 3 s, and how far each sole slides while it is on the floor
        let (mut slide, mut low, mut pose) = (0.0f32, 0.0f32, base.clone());
        let mut planted: [Option<Vec3>; 2] = [None, None];
        let feet = [rig.role("foot.L").unwrap(), rig.role("foot.R").unwrap()];
        let mut start = Vec3::ZERO;
        for f in 0..360 {
            pose = base.clone();
            fig.step(&rig, &mut pose, 1.0 / 60.0);
            let w = rig.fk(&pose);
            if f == 180 {
                start = pose.root;
            }
            for (k, b) in feet.iter().enumerate() {
                let c = rig.contact(if k == 0 { "foot.L" } else { "foot.R" }).unwrap();
                let sole = w.pos[*b].y + c.lo.y - floor;
                low = low.min(sole);
                if f > 180 && sole < 0.004 {
                    if let Some(p) = planted[k] {
                        slide = slide.max(Vec3::new(w.pos[*b].x - p.x, 0.0, w.pos[*b].z - p.z).length());
                    } else {
                        planted[k] = Some(w.pos[*b]);
                    }
                } else {
                    planted[k] = None;
                }
            }
        }
        let went = (pose.root - start).length();
        let st = fig.phase(&json!({}), origin).unwrap();
        println!(
            "KATA| walked 6 s at pace 0.5 ({speed:.2} m/s): the root went {went:.2} m in the last 3 s, the ankles slid at most {:.1} mm while flat on the floor, the lowest sole was {:.1} mm under it; state {st}",
            slide * 1e3,
            low * 1e3
        );
        assert!(speed > 1.2 && speed < 1.5, "pace 0.5 on this body is {speed} m/s");
        assert_eq!(set["phase"]["now"]["speed_mps"], json!(0.0));
        assert!((went - speed * 3.0).abs() < 0.06 * speed * 3.0, "the root went {went} m in 3 s at {speed} m/s");
        assert!(slide < 0.012 && low > -0.012, "a planted foot slid {slide} m or sank to {low} m");
        assert!(pose.rot.iter().all(|q| q.is_finite()) && pose.hips.length() < 0.25, "the root must carry the figure: hips offset {}", pose.hips.length());
        // a turn and a style
        let yaw0 = pose.yaw;
        fig.phase(&json!({"turn": 45.0, "style": {"exhausted": 1.0}, "blend": 30}), origin).unwrap();
        for _ in 0..240 {
            pose = base.clone();
            fig.step(&rig, &mut pose, 1.0 / 60.0);
        }
        let turned = (pose.yaw - yaw0).to_degrees();
        let chest = rig.fk(&pose).rot[rig.role("chest").unwrap()];
        println!("KATA| 4 s at 45 degrees a second to the left, exhausted: the heading turned {turned:.0} degrees; state {}", fig.phase(&json!({}), origin).unwrap()["phase"]["style"]);
        assert!((turned - 180.0).abs() < 40.0, "4 s at 45 degrees a second turned the figure {turned} degrees");
        assert!(chest.is_finite());
        // a style of the user's own, and a name that does not exist
        let made = style_put(&json!({"id": "weary", "dims": {"slump": 0.7, "cadence": -0.25, "lift": -0.5}})).unwrap();
        assert_eq!(made["style"]["dims"]["slump"], json!(0.7));
        assert!(fig.phase(&json!({"style": "weary"}), origin).is_ok());
        assert!(fig.phase(&json!({"style": "no-such-style"}), origin).is_err());
        assert!(style_put(&json!({"id": "proud", "dims": {"slump": 0.1}})).is_err());
        assert!(styles().unwrap()["styles"].as_array().unwrap().len() >= 11);
        // stop steering: it stays where it walked to, back in its clip
        let before = pose.root;
        fig.phase(&json!({"off": true}), origin).unwrap();
        for _ in 0..60 {
            pose = base.clone();
            fig.step(&rig, &mut pose, 1.0 / 60.0);
        }
        let jumped = (pose.root - before).length();
        println!("KATA| steering off: 1 s later the root is {jumped:.2} m from where the walk ended, heading {:.0} degrees", pose.yaw.to_degrees());
        assert!(jumped < 0.6, "the figure went back {jumped} m when the steering stopped");
        assert_eq!(fig.phase(&json!({}), origin).unwrap()["phase"]["on"], json!(false));
    }

    /// KATA round 3: the same walk with the physics body carrying it: it does not fall at an everyday walk,
    /// it gets where the walk goes, its root goes with the body, and switching physics off does not make
    /// the figure jump
    #[test]
    fn a_steered_figure_walks_on_its_physics_body() {
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let origin = Vec3::new(10.0, 2.0, 5.0);
        let mut fig = Figure::new(&rig, Some(&base)).unwrap();
        fig.sync(&rig, Some(&base));
        fig.phys(&json!({"on": true}), origin).unwrap();
        let mut pose = base.clone();
        let mut run = |fig: &mut Figure, frames: usize, pose: &mut Pose| {
            for _ in 0..frames {
                *pose = base.clone();
                fig.step(&rig, pose, 1.0 / 60.0);
            }
        };
        run(&mut fig, 60, &mut pose);
        let set = fig.phase(&json!({"pace": 0.45}), origin).unwrap();
        let speed = set["phase"]["speed_mps"].as_f64().unwrap() as f32;
        run(&mut fig, 180, &mut pose);
        let mid = pose.root;
        let (mut help, mut worst) = (0.0f64, 0.0f64);
        for _ in 0..180 {
            run(&mut fig, 1, &mut pose);
            let st = fig.state(origin);
            help += st["assist_pct"].as_f64().unwrap() / 180.0;
            worst = worst.max(st["track_deg"].as_f64().unwrap());
        }
        let st = fig.state(origin);
        let went = (pose.root - mid).length();
        println!(
            "KATA| physics on, pace 0.45 ({speed:.2} m/s), 6 s: fallen {}, the root went {went:.2} m in the last 3 s, hips {:.1} cm from the root, helper {help:.1} % of weight on average, joints at most {worst:.1} deg rms from the walk",
            st["fallen"],
            pose.hips.length() * 100.0
        );
        assert_eq!(st["fallen"], json!(false), "the physics body fell at an everyday walk");
        assert!((went - speed * 3.0).abs() < 0.12 * speed * 3.0, "the root went {went} m in 3 s at {speed} m/s");
        assert!(pose.hips.length() < 0.25, "the root must go with the body: hips offset {}", pose.hips.length());
        // physics off in mid-walk: the figure goes on from where its body is
        let before = pose.root;
        fig.phys(&json!({"on": false}), origin).unwrap();
        run(&mut fig, 1, &mut pose);
        let jumped = (pose.root - before).length();
        assert!(jumped < 0.08, "the figure jumped {jumped} m when physics was switched off");
        // faster than it has been shown to walk: the reply says so
        fig.phys(&json!({"on": true}), origin).unwrap();
        let fast = fig.phase(&json!({"pace": 1.0}), origin).unwrap();
        assert!(fast["phase"]["note"].as_str().unwrap_or("").contains("1.8 m/s"), "no warning for a run under physics: {fast}");
    }

    /// KATA's hands: a prop rides in a hand and the hand closes on it with the rig's own finger bones; the
    /// owner's example line, (hand-intent :left :grip-surface prop-sword :tension 0.85 :cascade-lag 3)
    #[test]
    fn a_hand_closes_on_a_prop_with_the_rigs_own_fingers() {
        use crate::anim::kata_hand::{prop_put, Place, Prop, Shape};
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let mut fig = Figure::new(&rig, Some(&base)).unwrap();
        prop_put(Prop { id: "test-sword".into(), shape: Shape::Cylinder { r: 0.016, len: 0.26 }, place: Place::In { name: "hero".into(), right: false }, mass: 1.2, show: false, entity: None });
        let run = |fig: &mut Figure, frames: usize| -> Pose {
            let mut pose = base.clone();
            for _ in 0..frames {
                pose = base.clone();
                fig.step(&rig, &mut pose, 1.0 / 60.0);
            }
            pose
        };
        let fingers = |tag: &str| -> Vec<usize> { rig.bones.iter().enumerate().filter(|(_, b)| b.role.as_deref().is_some_and(|r| r.starts_with("digit.") && r.ends_with(tag))).map(|(i, _)| i).collect() };
        let (left, right) = (fingers(".L"), fingers(".R"));
        assert!(left.len() >= 15 && right.len() == left.len(), "kata_m has {} and {} finger bones", left.len(), right.len());
        let set = fig.hand(&rig, &json!({"side": "left", "grip": "test-sword", "tension": 0.85, "lag": 3}), "hero").unwrap();
        println!("KATA| (hand-intent :left :grip-surface prop-sword :tension 0.85 :cascade-lag 3) -> {set}");
        assert_eq!(set["hand"]["state"], json!("closing"));
        assert!(!fig.active(), "a hand at work is no reason to run the body's solvers");
        let pose = run(&mut fig, 120);
        let st = fig.hand(&rig, &json!({"side": "left"}), "hero").unwrap();
        println!("KATA| 120 frames on: {st}");
        assert_eq!(st["hand"]["state"], json!("holding"));
        assert_eq!(st["hand"]["intent"], json!("grip"));
        assert!(st["hand"]["contacts"].as_u64().unwrap() >= 8, "only {} pads are on the handle", st["hand"]["contacts"]);
        assert_eq!(st["hand"]["holds"], json!(true), "the grip does not hold the prop's 1.2 kg");
        assert!(st["hand"].get("note").is_none(), "{st}");
        // the rig's finger bones are where the solver's hand has its joints, seen from the wrist
        let hand = fig.hands[0].as_ref().unwrap();
        let hp = hand.solver.pose();
        let world = rig.fk(&pose);
        let wrist = rig.role("hand.L").unwrap();
        let undo = (world.rot[wrist] * rig.bones[wrist].w_rest.inverse()).inverse();
        let (mut worst, mut bent) = (0.0f32, 0.0f32);
        for (d, digit) in hand.spec.digits.iter().enumerate() {
            let pts = anat::finger_points(&hand.spec, &hp, d);
            for (j, joint) in digit.joints.iter().enumerate() {
                let b = rig.role(&joint.name).unwrap();
                let seen = undo * (world.pos[b] - world.pos[wrist]);
                worst = worst.max(seen.distance(vec3(pts[j])));
                bent = bent.max(pose.rot[b].angle_between(base.rot[b]).to_degrees());
            }
        }
        println!("KATA| the rig's finger joints are at most {:.2} mm from the solver's; the most bent finger bone turned {bent:.0} degrees from the clip", worst * 1000.0);
        assert!(worst < 0.0015, "the rig's fingers are {worst} m from where the hand solver has them");
        assert!(bent > 40.0, "the fingers hardly closed: {bent} degrees");
        // nothing but the left hand's fingers moved
        for (i, (q, q0)) in pose.rot.iter().zip(&base.rot).enumerate() {
            assert!(left.contains(&i) || q == q0, "{} moved and is no finger of the left hand", rig.bones[i].name);
        }
        assert!(pose.hips == base.hips && pose.root == base.root);
        // letting go: the hand opens, and when it has come to rest the fingers are the clip's again
        fig.hand(&rig, &json!({"side": "left", "release": true}), "hero").unwrap();
        let pose = run(&mut fig, 150);
        let st = fig.hand(&rig, &json!({"side": "left"}), "hero").unwrap();
        println!("KATA| released, 150 frames on: {st}");
        assert_eq!(st["hand"]["state"], json!("free"));
        assert!(pose.rot == base.rot, "after letting go the figure must be its clip again");
        // both hands to a fist
        let both = fig.hand(&rig, &json!({"side": "both", "form": "fist", "tension": 0.6}), "hero").unwrap();
        assert!(both["hands"]["left"].is_object() && both["hands"]["right"].is_object(), "{both}");
        let pose = run(&mut fig, 90);
        for side in [&left, &right] {
            let most = side.iter().map(|&b| pose.rot[b].angle_between(base.rot[b]).to_degrees()).fold(0.0f32, f32::max);
            assert!(most > 50.0, "a fist bends a finger bone only {most} degrees");
        }
        // what cannot be done is said in words
        let e = fig.hand(&rig, &json!({"side": "left", "grip": "no-such-prop"}), "hero").unwrap_err();
        assert!(e.contains("no-such-prop") && e.contains("test-sword"), "{e}");
        assert!(fig.hand(&rig, &json!({"side": "middle"}), "hero").is_err());
        assert!(fig.hand(&rig, &json!({"side": "left", "form": "claw"}), "hero").is_err());
        // a prop in the other hand: the fingers close, and the reply says the hand was not brought to it
        let other = fig.hand(&rig, &json!({"side": "right", "grip": "test-sword"}), "hero").unwrap();
        assert!(other["hand"]["note"].as_str().unwrap_or("").contains("not wired"), "{other}");
        // a rig without finger bones says so
        let plain = load_rig("mannequin").unwrap();
        let mut dummy = Figure::new(&plain, None).unwrap();
        let e = dummy.hand(&plain, &json!({"side": "left", "form": "fist"}), "dummy").unwrap_err();
        println!("KATA| a rig without fingers: {e}");
        assert!(e.contains("digit.") || e.contains("no hand"), "{e}");
    }

    /// KATA's anatomy: a joint-mod is judged when it is given, and what it adds is held to the body's
    /// envelope every frame; the clip itself is never touched
    #[test]
    fn a_joint_mod_is_judged_and_held_by_the_anatomy() {
        use crate::anim::mods::{self, JointMod};
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let fig = Figure::new(&rig, Some(&base)).unwrap();
        // an elbow is a hinge: 25 degrees of side bend is not something a forearm does
        let bad = JointMod::parse(&json!({"id": "bad", "role": "forearm.R", "mode": "rotate", "deg": [0, 0, 25], "blend": 0}), None).unwrap();
        let v = fig.verdict(&rig, &base, &bad);
        println!("KATA| the anatomy on (joint-mod .. :role \"forearm.R\" :mode \"rotate\" :deg [0 0 25]): {v}");
        assert_eq!(v["ok"], json!(false), "{v}");
        assert!(v["why"].as_str().unwrap().contains("forearm.R"), "{v}");
        assert_eq!(v["clamped"][0]["role"], json!("forearm.R"));
        let over = v["clamped"][0]["over_deg"].as_f64().unwrap() as f32;
        assert!(over > 2.0, "{v}");
        // a head turned 15 degrees is fine
        let good = JointMod::parse(&json!({"id": "fine", "role": "head", "mode": "rotate", "deg": [0, 15, 0], "blend": 0}), None).unwrap();
        let v = fig.verdict(&rig, &base, &good);
        assert_eq!(v["ok"], json!(true), "{v}");
        // every frame: the pose with the bad joint-mod is held, the pose with the good one is not touched
        for (m, held) in [(bad, true), (good, false)] {
            let mut with = base.clone();
            let mut list = vec![m];
            mods::apply(&rig, &mut with, &mut list, 1.0e4, 0.0, &|_| None);
            let raw = with.clone();
            let n = fig.hold_mods(&rig, &base, &mut with);
            assert_eq!(n > 0, held, "{n} links held");
            if held {
                assert_eq!(fig.hold_mods(&rig, &base, &mut with.clone()), 0, "held once, it must be inside");
                let b = rig.role("forearm.R").unwrap();
                let back = with.rot[b].angle_between(raw.rot[b]).to_degrees();
                println!("KATA| the hold turned the forearm back by {back:.1} degrees (of the 25 asked, {over:.1} were off its hinge)");
                assert!(back > 0.5 * over && back < 1.5 * over, "the forearm was turned back by {back} degrees, {over} were off its hinge");
            } else {
                assert!(with.rot == raw.rot && with.hips == raw.hips, "a joint-mod inside the envelope must not be touched");
            }
        }
        // the clip is the animator's: with no joint-mod nothing is held, though the idle clip has joints a
        // degree or two outside the envelope
        let mut same = base.clone();
        assert_eq!(fig.hold_mods(&rig, &base, &mut same), 0);
        assert!(same.rot == base.rot);
        // skel, skel :joint, skel-fit, anat-check
        let a = fig.anat(&json!({})).unwrap();
        println!("KATA| skel: stature {} m, mass {} kg, {} links; forearm.R {}; shin.L {}", a["anat"]["stature_m"], a["anat"]["mass_kg"], a["anat"]["links"], a["anat"]["joints"]["forearm.R"], a["anat"]["joints"]["shin.L"]);
        assert_eq!(a["anat"]["joints"]["forearm.R"]["kind"], json!("hinge"));
        assert!((a["anat"]["stature_m"].as_f64().unwrap() - 1.81).abs() < 0.05);
        assert_eq!(fig.anat(&json!({"key": "stature"})).unwrap()["key"], json!("stature"));
        assert!(fig.anat(&json!({"key": "stature", "value": 1.7})).unwrap_err().contains("not wired"));
        assert!(fig.anat(&json!({"key": "no.such.number"})).is_err());
        assert!(fig.anat_joint(&json!({"role": "shin.L"})).unwrap()["joint"]["range"].is_array());
        assert!(fig.anat_joint(&json!({"role": "tail"})).unwrap_err().contains("shin.L"));
        let fit = fig.anat_fit();
        println!("KATA| skel-fit: {}", fit["fit"]);
        assert!(fit["fit"]["score"].as_f64().unwrap() > 0.3);
        let c = fig.anat_check(&rig, &base, &json!({"mod": {"id": "bad", "role": "forearm.R", "mode": "rotate", "deg": [0, 0, 25]}})).unwrap();
        assert_eq!(c["ok"], json!(false), "{c}");
        assert!(fig.anat_check(&rig, &base, &json!({"mod": {"id": "x", "role": "tail", "mode": "rotate", "deg": [0, 0, 5]}})).is_err());
    }

    /// KATA's backward physics: the slope of the tracking error toward muscle settings of the figure's last
    /// frames, a muscle and a range hot-patched as joint-mods, and the muscle table written and read back
    #[test]
    fn slopes_toward_the_muscles_and_muscles_as_joint_mods() {
        use crate::anim::kata_grad::grad_poll;
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let origin = Vec3::new(10.0, 2.0, 5.0);
        let mut fig = Figure::new(&rig, Some(&base)).unwrap();
        fig.sync(&rig, Some(&base));
        assert!(fig.grad_start(&json!({})).unwrap_err().contains("physics is off"));
        fig.phys(&json!({"on": true}), origin).unwrap();
        // something for the muscles to do: the right hand goes forward
        fig.inpaint(&json!({"role": "hand.R", "place": {"space": "figure", "unit": "cm", "at": [-20, 125, 40]}, "window": 20}), origin).unwrap();
        for _ in 0..90 {
            let mut pose = base.clone();
            fig.step(&rig, &mut pose, 1.0 / 60.0);
        }
        assert!(fig.grad_start(&json!({"roles": ["tail"]})).unwrap_err().contains("shin.L"));
        assert!(fig.grad_start(&json!({"wrt": ["mass"]})).is_err());
        let start = fig.grad_start(&json!({"roles": ["shin.R", "shin.L", "forearm.R", "upperarm.R"], "wrt": ["kp", "kd", "limit"], "frames": 30})).unwrap();
        assert_eq!(start["done"], json!(false));
        let job = start["job"].as_u64().unwrap();
        let t0 = std::time::Instant::now();
        let out = loop {
            let r = grad_poll(&json!({"job": job})).unwrap();
            if r["done"] == json!(true) {
                break r;
            }
            assert!(t0.elapsed().as_secs() < 240, "the gradient job did not finish in four minutes");
            std::thread::sleep(std::time::Duration::from_millis(20));
        };
        println!(
            "KATA| physics-grad over {} frames ({} steps) for 4 joints, kp kd limit: loss {:.5}, parts {}, in {} ms (waited {} ms); slopes per doubling: {}",
            out["frames"], out["steps"], out["loss"].as_f64().unwrap(), out["parts"], out["ms"], t0.elapsed().as_millis(), out["grad"]
        );
        assert!(out["loss"].as_f64().unwrap() > 0.0 && out["loss"].as_f64().unwrap().is_finite());
        assert_eq!(out["frames"], json!(30));
        for role in ["shin.R", "shin.L", "forearm.R", "upperarm.R"] {
            assert!(out["grad"][role]["kp"].is_number() && out["grad"][role]["kd"].is_number(), "{role}: {}", out["grad"][role]);
            assert!(out["values"][role]["kp"].as_f64().unwrap() > 0.0);
        }
        assert!(out["grad"]["shin.R"]["lo"].is_number() && out["grad"]["upperarm.R"]["hi.z"].is_number(), "{}", out["grad"]);
        let some = ["forearm.R", "upperarm.R"].iter().any(|r| out["grad"][*r]["kp"].as_f64().unwrap().abs() > 1e-12);
        assert!(some, "the arm that reached has no slope at all toward its muscles: {}", out["grad"]);
        assert!(grad_poll(&json!({"job": job})).is_err(), "an answer is fetched once");
        // one muscle hot-patched: the form auto-tune writes
        let (reply, role, _) = fig.muscle_mod(&json!({"id": "muscle.shin.R", "role": "shin.R", "mode": "muscle", "kp": 431.0, "kd": 36.2})).unwrap();
        println!("KATA| (joint-mod .. \"muscle.shin.R\" :role \"shin.R\" :mode \"muscle\" :kp 431.0 :kd 36.2) -> {reply}");
        assert_eq!((reply["mod"]["kp"].as_f64(), reply["mod"]["kd"].as_f64(), role.as_str()), (Some(431.0), Some(36.2), "shin.R"));
        assert_eq!(reply["anat"]["ok"], json!(true));
        // a range wider than the body's own is held to it, and the reply says so; a narrower one is taken
        let (wide, _, _) = fig.muscle_mod(&json!({"id": "limit.shin.R", "role": "shin.R", "mode": "limit", "range": [-30, 200]})).unwrap();
        println!("KATA| a knee asked to bend from -30 to 200 degrees: {wide}");
        assert_eq!(wide["anat"]["ok"], json!(false));
        let (narrow, _, _) = fig.muscle_mod(&json!({"id": "limit.shin.R", "role": "shin.R", "mode": "limit", "range": [0, 120]})).unwrap();
        assert_eq!(narrow["anat"]["ok"], json!(true));
        assert_eq!(narrow["mod"]["range"], json!([0.0, 120.0]));
        assert!(fig.muscle_mod(&json!({"id": "x", "role": "shin.R", "mode": "muscle"})).is_err());
        assert!(fig.muscle_mod(&json!({"id": "x", "role": "tail", "mode": "muscle", "kp": 5})).is_err());
        assert!(fig.muscle_mod(&json!({"id": "x", "role": "shin.R", "mode": "limit", "range": [90, 10]})).is_err());
        // the table, written as joint-mod forms and read back (under a name no rig has)
        let rig_name = "kata_unit_test_rig";
        let saved = fig.muscles(rig_name, &json!({"save": true})).unwrap();
        let forms = saved["forms"].as_array().unwrap();
        println!("KATA| muscles-save: {} forms, the first two: {} | {}", forms.len(), forms[0], forms[1]);
        assert!(forms.iter().any(|f| f.as_str().unwrap().contains("\"muscle.shin.R\"") && f.as_str().unwrap().contains(":kp 431")));
        fig.muscle_mod(&json!({"id": "muscle.shin.R", "role": "shin.R", "mode": "muscle", "kp": 100.0, "kd": 5.0})).unwrap();
        let loaded = fig.muscles(rig_name, &json!({"load": true})).unwrap();
        let shin = loaded["muscles"].as_array().unwrap().iter().find(|m| m["role"] == json!("shin.R")).unwrap().clone();
        assert_eq!((shin["kp"].as_f64(), shin["kd"].as_f64(), shin["range"].clone()), (Some(431.0), Some(36.2), json!([0.0, 120.0])), "{shin}");
        let _ = std::fs::remove_file(crate::anim::repo(&format!("assets/muscles/{rig_name}.lisp")));
        let _ = std::fs::remove_dir(crate::anim::repo("assets/muscles"));
    }

    /// KATA's phase network: asked for with brain "net" it gives the walk, on the gait model's path and
    /// planted feet; without its weights file the reply says so and the gait model walks
    #[test]
    fn the_phase_network_walks_the_figure_when_it_is_asked_for() {
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let origin = Vec3::new(10.0, 2.0, 5.0);
        let make = || {
            let mut f = Figure::new(&rig, Some(&base)).unwrap();
            f.sync(&rig, Some(&base));
            f
        };
        let (mut fig, mut twin) = (make(), make());
        let step = |f: &mut Figure| -> Pose {
            let mut pose = base.clone();
            f.step(&rig, &mut pose, 1.0 / 60.0);
            pose
        };
        let set = fig.phase(&json!({"pace": 0.5, "brain": "net"}), origin).unwrap();
        if phase_net(&fig.body.human).is_none() {
            println!("KATA| assets/kata/phase.pfn is not there: {}", set["phase"]["note"]);
            assert_eq!(set["phase"]["brain"], json!("model"));
            assert!(set["phase"]["note"].as_str().unwrap_or("").contains("no phase network"), "{set}");
            return;
        }
        assert_eq!(set["phase"]["brain"], json!("net"), "{set}");
        twin.phase(&json!({"pace": 0.5}), origin).unwrap();
        let feet = [rig.role("foot.L").unwrap(), rig.role("foot.R").unwrap()];
        let (mut foot, mut root, mut apart, mut most, mut n, mut worst) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, String::new());
        for f in 0..420 {
            if f == 180 {
                for who in [&mut fig, &mut twin] {
                    who.phase(&json!({"style": "exhausted", "turn": 30.0}), origin).unwrap();
                }
            }
            let (a, b) = (step(&mut fig), step(&mut twin));
            if f < 40 {
                continue;
            }
            let (wa, wb) = (rig.fk(&a), rig.fk(&b));
            // a walk always has a foot on the floor, and that foot is the gait model's
            foot = foot.max(feet.iter().map(|&i| wa.pos[i].distance(wb.pos[i])).fold(f32::INFINITY, f32::min));
            root = root.max((a.root - b.root).length());
            let (which, turn) = a.rot.iter().zip(&b.rot).map(|(x, y)| x.angle_between(*y).to_degrees()).enumerate().fold((0, 0.0f32), |m, (i, t)| if t > m.1 { (i, t) } else { m });
            if turn > most {
                (most, worst) = (turn, format!("{} at {:.2} s", rig.bones[which].name, f as f32 / 60.0));
            }
            (apart, n) = (apart + turn, n + 1.0);
        }
        println!(
            "KATA| the phase network walking kata_m for 7 s with a change of style and a turn, against the gait model: the planted foot at most {:.2} mm off, the root {:.2} mm, the bone that differs most {:.1} deg on average and {most:.1} deg at worst ({worst})",
            foot * 1000.0,
            root * 1000.0,
            apart / n
        );
        assert!(foot < 0.002, "the network's walk has its planted foot {foot} m from the gait model's");
        assert!(root < 0.002, "the network's walk has its root {root} m from the gait model's");
        assert!(apart / n > 0.02, "this is the gait model again, not the network");
        // The network has learned the steady stride. While a walk starts or changes, the gait model's leg in
        // the air does a smaller, starting step and the network's a whole one: there the two may differ by
        // tens of degrees in one knee, and both are a step
        assert!(apart / n < 6.0 && most < 70.0, "the network's walk is {} degrees from the gait model's on average, {most} at worst ({worst})", apart / n);
        let back = fig.phase(&json!({"brain": "model"}), origin).unwrap();
        assert_eq!(back["phase"]["brain"], json!("model"));
        assert!(fig.phase(&json!({"brain": "magic"}), origin).is_err());
    }

    /// Found live on 2026-11-12: a figure that had walked round to face the other way fell to a light shove,
    /// because its balance worked along the world's axes. It works along the body's own front and side: the
    /// same shove is ridden out whichever way the figure faces
    #[test]
    fn a_light_shove_is_ridden_out_whichever_way_it_faces() {
        let rig = load_rig("kata_m").unwrap();
        let base = idle(&rig);
        let origin = Vec3::new(10.0, 2.0, 5.0);
        for turn in [0.0f32, 55.0] {
            let mut fig = Figure::new(&rig, Some(&base)).unwrap();
            fig.sync(&rig, Some(&base));
            let mut pose = base.clone();
            let run = |fig: &mut Figure, frames: usize, pose: &mut Pose| {
                for _ in 0..frames {
                    *pose = base.clone();
                    fig.step(&rig, pose, 1.0 / 60.0);
                }
            };
            // a walk round a bend as plain animation, then a stand facing the new way
            fig.phase(&json!({"pace": 0.4, "turn": turn}), origin).unwrap();
            run(&mut fig, 200, &mut pose);
            fig.phase(&json!({"pace": 0.0, "turn": 0.0}), origin).unwrap();
            run(&mut fig, 150, &mut pose);
            let facing = pose.yaw.to_degrees();
            fig.phys(&json!({"on": true}), origin).unwrap();
            run(&mut fig, 60, &mut pose);
            for shove in [[0, 0, -25], [0, 0, 25], [15, 0, 0]] {
                fig.push(&json!({"role": "chest", "impulse": shove}), pose.yaw).unwrap();
                run(&mut fig, 180, &mut pose);
                let st = fig.state(origin);
                println!("KATA| standing after a walk, facing {facing:.0} degrees, a shove of {shove:?} N s at the chest: fallen {}, helper {} %, joints {} deg off", st["fallen"], st["assist_pct"], st["track_deg"]);
                assert_eq!(st["fallen"], json!(false), "facing {facing} degrees a light shove of {shove:?} N s knocked the figure down");
            }
        }
    }
}
