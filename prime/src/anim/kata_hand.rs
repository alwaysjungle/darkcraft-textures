//! KATA's hands in the engine (engine/ea_kata/KATA.md 4.3): a hand that closes on things, on the rig's own
//! finger bones, and the props it closes on.
//!
//! A `Hand` is one hand of a playing figure. Its `HandSpec` is ea_kata's standard hand laid on the rig's
//! finger bones (`anat::hand_on`: every joint where the rig has it), so the turns the hand solver gives go
//! straight into the kit's pose of those bones. While a hand has an intent the solver's fingers are drawn
//! in place of the clip's (eased in over ten frames); a hand that has let go and come to rest hands its
//! fingers back to the clip.
//!
//! A `Prop` is a simple surface (cylinder, capsule, box, ball) with a place: in a figure's hand at the
//! natural grip, or standing in the world. The engine draws it: a prop in a hand is a child of the hand's
//! bone, so it goes wherever the hand goes.
//!
//! Methods (kata.rs sends them here): `anim.hand`, `anim.prop`.
//!
//! NOT WIRED YET, and said so in the replies: a grip on a prop that stands in the world, or that rides in
//! another hand, closes the fingers on the prop's shape where the hand is; the arm is not sent to the prop
//! (the planner places a hand, it does not turn the wrist to a handle yet).
use super::kata::{quat, r, v3};
use super::rig::{Pose, Rig};
use bevy::math::{Quat, Vec3};
use bevy::prelude::Entity;
use ea_kata::anat;
use ea_kata::geom::V3;
use ea_kata::hand::{HandSolver, Intent, Order, State, Surface};
use ea_kata::spec::{HandSpec, Side};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Frames a hand's fingers take to pass from the clip to the solver, or back
const TAKE: f32 = 10.0;
/// The fastest a finger joint is shown turning, degrees a second. The solver may throw a joint aside in one
/// frame (a thumb that is in the way of a closing finger was moved 43 degrees between two frames): the joint
/// is shown going there at a finger's own pace
const SLEW: f32 = 720.0;

/// The props, by name
static PROPS: std::sync::Mutex<BTreeMap<String, Prop>> = std::sync::Mutex::new(BTreeMap::new());

/// What a prop is made of: sizes in metres
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Cylinder { r: f64, len: f64 },
    /// `len` is the whole length, round ends and all
    Capsule { r: f64, len: f64 },
    Box { size: [f64; 3] },
    Ball { r: f64 },
}

impl Shape {
    fn parse(v: &Value) -> Result<Shape, String> {
        let help = "shape: {kind: \"cylinder\", r, len}, {kind: \"capsule\", r, len}, {kind: \"box\", size: [x, y, z]} or {kind: \"ball\", r}, in metres";
        let num = |key: &str, most: f64| -> Result<f64, String> {
            v.get(key).and_then(|x| x.as_f64()).filter(|x| x.is_finite() && *x > 0.0 && *x <= most).ok_or_else(|| format!("shape: {key} must be above 0 and at most {most} metres. {help}"))
        };
        match v.get("kind").and_then(|k| k.as_str()) {
            Some("cylinder") => Ok(Shape::Cylinder { r: num("r", 2.0)?, len: num("len", 20.0)? }),
            Some("capsule") => Ok(Shape::Capsule { r: num("r", 2.0)?, len: num("len", 20.0)? }),
            Some("ball") => Ok(Shape::Ball { r: num("r", 5.0)? }),
            Some("box") => {
                let a = v.get("size").and_then(|a| a.as_array()).filter(|a| a.len() == 3).ok_or(help)?;
                let mut size = [0.0; 3];
                for (k, x) in a.iter().enumerate() {
                    size[k] = x.as_f64().filter(|x| x.is_finite() && *x > 0.0 && *x <= 20.0).ok_or(help)?;
                }
                Ok(Shape::Box { size })
            }
            _ => Err(help.into()),
        }
    }

    fn json(&self) -> Value {
        match *self {
            Shape::Cylinder { r, len } => json!({"kind": "cylinder", "r": r, "len": len}),
            Shape::Capsule { r, len } => json!({"kind": "capsule", "r": r, "len": len}),
            Shape::Box { size } => json!({"kind": "box", "size": size}),
            Shape::Ball { r } => json!({"kind": "ball", "r": r}),
        }
    }

    /// The shape lying in this hand at the natural grip (hand rest space)
    pub fn in_hand(&self, spec: &HandSpec) -> Surface {
        match *self {
            Shape::Cylinder { r, len } => Surface::handle(spec, r, len),
            Shape::Capsule { r, len } => match Surface::handle(spec, r, (len - 2.0 * r).max(0.01)) {
                Surface::Cylinder { a, b, r } => Surface::Capsule { a, b, r },
                other => other,
            },
            Shape::Ball { r } => Surface::ball_in(spec, r),
            Shape::Box { size } => {
                // held by its thinnest side: that one out of the palm, the longest across it
                let mut s = size;
                s.sort_by(f64::total_cmp);
                Surface::block_in(spec, s[0], s[1], s[2])
            }
        }
    }
}

/// Where a prop is
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// in this figure's hand
    In { name: String, right: bool },
    /// standing in the world: its middle and the way its long side points
    At { at: V3, along: V3 },
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub id: String,
    pub shape: Shape,
    pub place: Place,
    /// kilograms
    pub mass: f64,
    pub show: bool,
    /// the entity that draws it
    pub entity: Option<Entity>,
}

impl Prop {
    fn json(&self) -> Value {
        let mut out = json!({"id": self.id, "shape": self.shape.json(), "mass": self.mass, "show": self.show});
        match &self.place {
            Place::In { name, right } => out["in"] = json!({"name": name, "hand": if *right { "R" } else { "L" }}),
            Place::At { at, along } => {
                out["at"] = json!([r(at[0], 3), r(at[1], 3), r(at[2], 3)]);
                out["along"] = json!([r(along[0], 3), r(along[1], 3), r(along[2], 3)]);
            }
        }
        out
    }
}

/// The prop with this name, if there is one
pub fn prop_named(id: &str) -> Option<Prop> {
    PROPS.lock().ok()?.get(id).cloned()
}

/// Puts a prop in the table (in place of one of the same name) and gives back the one it replaced
pub fn prop_put(p: Prop) -> Option<Prop> {
    PROPS.lock().ok()?.insert(p.id.clone(), p)
}

fn prop_names() -> String {
    let names: Vec<String> = PROPS.lock().map(|t| t.keys().cloned().collect()).unwrap_or_default();
    if names.is_empty() { "there are no props yet: (defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand) makes one".into() } else { format!("the props are: {}", names.join(" ")) }
}

/// One hand of a figure
pub struct Hand {
    pub spec: HandSpec,
    pub solver: HandSolver,
    right: bool,
    /// the rig's bone for each joint of each digit
    bones: Vec<Vec<usize>>,
    /// 0..1: how far the solver's fingers have taken over from the clip's
    weight: f32,
    /// true while the solver has the fingers; false lets them ease back to the clip's
    on: bool,
    /// the prop it closes on
    prop: Option<String>,
    /// the intent as it was last given
    last: Intent,
    note: Option<String>,
    /// the solver's turn of each joint as it was last shown (`SLEW`)
    shown: Vec<Vec<Option<Quat>>>,
}

impl Hand {
    /// The hand solver laid on the rig's own finger bones
    pub fn new(rig: &Rig, right: bool) -> Result<Hand, String> {
        let side = if right { Side::Right } else { Side::Left };
        let tag = side.tag();
        let wrist = rig.role(&format!("hand{tag}")).ok_or_else(|| format!("the rig {} has no bone with the role hand{tag}: there is no hand to close (rig.describe lists its roles)", rig.file.name))?;
        let origin = rig.bones[wrist].p_rest;
        let mut joints = Vec::new();
        for d in ["thumb", "index", "middle", "ring", "pinky"] {
            for n in 0..4 {
                let role = format!("digit.{d}.{n}{tag}");
                if let Some(b) = rig.role(&role) {
                    joints.push((role, v3(rig.bones[b].p_rest - origin), rig.bones[b].len as f64));
                }
            }
        }
        let spec = anat::hand_on(side, &joints).map_err(|e| format!("{e} (the rig is {}; rig.describe lists its roles)", rig.file.name))?;
        let mut bones = Vec::with_capacity(spec.digits.len());
        for d in &spec.digits {
            let mut row = Vec::with_capacity(d.joints.len());
            for j in &d.joints {
                row.push(rig.role(&j.name).ok_or_else(|| format!("the rig {} has no bone with the role {}", rig.file.name, j.name))?);
            }
            bones.push(row);
        }
        let shown = bones.iter().map(|row| vec![None; row.len()]).collect();
        Ok(Hand { solver: HandSolver::new(spec.clone()), spec, right, bones, weight: 0.0, on: false, prop: None, last: Intent::default(), note: None, shown })
    }

    /// True while the solver's fingers are drawn, wholly or in part
    pub fn active(&self) -> bool {
        self.on || self.weight > 0.0
    }

    /// One engine frame: the solver moves on and its fingers are laid over the pose's
    pub fn step(&mut self, pose: &mut Pose, dt: f32) {
        if !self.active() {
            for row in &mut self.shown {
                row.fill(None);
            }
            return;
        }
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 };
        let hp = self.solver.step(dt as f64);
        // a hand that has let go and come to rest hands its fingers back to the clip
        if self.on && self.last.release && self.solver.report().state == State::Free {
            self.on = false;
        }
        let rate = dt * 60.0 / TAKE;
        self.weight = if self.on { (self.weight + rate).min(1.0) } else { (self.weight - rate).max(0.0) };
        let w = self.weight * self.weight * (3.0 - 2.0 * self.weight);
        let most = (SLEW * dt).to_radians();
        for (d, row) in self.bones.iter().enumerate() {
            for (j, &b) in row.iter().enumerate() {
                if let (Some(q), Some(slot)) = (hp.rot.get(d).and_then(|x| x.get(j)), pose.rot.get_mut(b)) {
                    let want = quat(*q);
                    let shown = match self.shown[d][j] {
                        Some(was) => {
                            let far = was.angle_between(want);
                            if far > most { was.slerp(want, if far > 1e-6 { most / far } else { 1.0 }) } else { want }
                        }
                        None => want,
                    };
                    self.shown[d][j] = Some(shown);
                    *slot = slot.slerp(shown, w);
                }
            }
        }
    }

    /// A new intent from the wire (`anim.hand` with more than a side). `me` is the figure's name
    pub fn intent(&mut self, p: &Value, me: &str) -> Result<(), String> {
        let num = |key: &str, lo: f64, hi: f64| -> Result<Option<f64>, String> {
            match p.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v.as_f64().filter(|x| x.is_finite() && *x >= lo && *x <= hi).map(Some).ok_or_else(|| format!("{key}: a number from {lo} to {hi}")),
            }
        };
        let (tension, lag, frames) = (num("tension", 0.0, 1.0)?, num("lag", 0.0, 120.0)?, num("frames", 1.0, 3600.0)?);
        let order = match p.get("order").and_then(|v| v.as_str()) {
            None => None,
            Some("pinky-first") => Some(Order::PinkyFirst),
            Some("index-first") => Some(Order::IndexFirst),
            Some(other) => return Err(format!("order: \"pinky-first\" or \"index-first\", not {other}")),
        };
        let release = p.get("release").and_then(|v| v.as_bool()).unwrap_or(false);
        let mut note = None;
        let mut it = if release {
            // open, and stay out of what it held
            Intent { release: true, grip: self.last.grip.clone(), form: None, ..self.last.clone() }
        } else if let Some(id) = p.get("grip").and_then(|v| v.as_str()) {
            let prop = prop_named(id).ok_or_else(|| format!("there is no prop named {id}; {}", prop_names()))?;
            match &prop.place {
                Place::In { name, right } if name == me && *right == self.right => {}
                Place::In { name, right } => {
                    note = Some(format!(
                        "{id} rides in {name}'s {} hand: this hand closes on its shape where the hand is. Bringing a second hand to a prop is not wired yet",
                        if *right { "right" } else { "left" }
                    ))
                }
                Place::At { .. } => note = Some(format!("{id} stands in the world: this hand closes on its shape where the hand is. Sending the arm to a prop is not wired yet")),
            }
            self.solver.carry(prop.mass, 0.0);
            self.prop = Some(id.to_string());
            Intent { grip: Some(prop.shape.in_hand(&self.spec)), form: None, release: false, ..self.last.clone() }
        } else if let Some(form) = p.get("form").and_then(|v| v.as_str()) {
            self.prop = None;
            Intent { grip: None, form: Some(form.to_string()), release: false, ..self.last.clone() }
        } else {
            // only numbers: the same intent, harder or softer, faster or slower
            self.last.clone()
        };
        if release {
            self.prop = None;
        }
        if let Some(t) = tension {
            it.tension = t;
        }
        if let Some(l) = lag {
            it.lag = l;
        }
        if let Some(o) = order {
            it.order = o;
        }
        if let Some(f) = frames {
            it.close_frames = f;
        }
        self.solver.set(it.clone())?;
        self.last = it;
        self.note = note;
        self.on = true;
        Ok(())
    }

    /// The hand's state, for `hand-state`
    pub fn state(&self) -> Value {
        let rep = self.solver.report();
        let tendon = |name: &str| self.spec.digits.iter().position(|d| d.name == name).and_then(|i| rep.tendon.get(i)).map(|x| r(*x, 2)).unwrap_or(0.0);
        let mut out = json!({
            "side": if self.right { "right" } else { "left" },
            "intent": if self.active() { rep.intent } else { "relaxed" },
            "state": if self.active() { rep.state.name() } else { "free" },
            "contacts": rep.contacts.len(),
            "arch_deg": r(rep.arch, 1),
            "grip_n": r(rep.grip_force, 0),
            "holds": rep.holds,
            "slip_margin": r(rep.slip_margin.min(999.0), 1),
            "tendon": {"index": tendon("index"), "middle": tendon("middle"), "ring": tendon("ring"), "pinky": tendon("pinky")},
            "tension": r(self.last.tension, 2),
            "lag": r(self.last.lag, 1),
        });
        if let Some(p) = &self.prop {
            out["prop"] = json!(p);
        }
        if let Some(n) = &self.note {
            out["note"] = json!(n);
        }
        out
    }
}

/// How a surface in hand rest space sits under the hand's bone: (place, turn, scale) for a child of that
/// bone's entity, and the mesh's sizes
fn under_bone(rig: &Rig, wrist: usize, s: &Surface) -> (Vec3, Quat, f32) {
    let b = &rig.bones[wrist];
    let (c, q) = match s {
        Surface::Cylinder { a, b, .. } | Surface::Capsule { a, b, .. } => {
            let (a, b) = (Vec3::new(a[0] as f32, a[1] as f32, a[2] as f32), Vec3::new(b[0] as f32, b[1] as f32, b[2] as f32));
            ((a + b) * 0.5, Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)))
        }
        Surface::Box { c, rot, .. } => (Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32), quat(*rot)),
        Surface::Ball { c, .. } => (Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32), Quat::IDENTITY),
    };
    let inv = b.w_rest.inverse();
    let size = if b.size.is_finite() && b.size > 1e-6 { b.size } else { 1.0 };
    (inv * c / size, inv * q, 1.0 / size)
}

/// `anim.prop`: makes, lists or removes props
pub fn prop(world: &mut bevy::prelude::World, p: &Value) -> Result<Value, String> {
    use super::play::{AnimPlayer, AnimRig};
    use bevy::prelude::{Assets, Capsule3d, ChildOf, Color, Cuboid, Cylinder, Mesh, Mesh3d, MeshMaterial3d, Name, Sphere, StandardMaterial, Transform, Visibility};
    let Some(id) = p.get("id").and_then(|v| v.as_str()) else {
        // a prop whose figure has gone is forgotten
        let mut table = PROPS.lock().map_err(|_| "the prop table is locked".to_string())?;
        table.retain(|_, pr| pr.entity.map(|e| world.get_entity(e).is_ok()).unwrap_or(true));
        return Ok(json!({"props": table.values().map(|pr| pr.json()).collect::<Vec<_>>()}));
    };
    if id.is_empty() || id.len() > 64 {
        return Err("id: the prop's name, 1 to 64 letters".into());
    }
    if p.get("off").and_then(|v| v.as_bool()).unwrap_or(false) {
        let gone = PROPS.lock().map_err(|_| "the prop table is locked".to_string())?.remove(id);
        let Some(gone) = gone else { return Err(format!("there is no prop named {id}; {}", prop_names())) };
        if let Some(e) = gone.entity {
            let _ = world.despawn(e);
        }
        return Ok(json!({"prop": gone.json(), "off": true}));
    }
    let shape = Shape::parse(p.get("shape").unwrap_or(&Value::Null))?;
    let mass = match p.get("mass") {
        None | Some(Value::Null) => 1.0,
        Some(v) => v.as_f64().filter(|m| m.is_finite() && *m > 0.0 && *m <= 500.0).ok_or("mass: kilograms, above 0 and at most 500")?,
    };
    let show = p.get("show").and_then(|v| v.as_bool()).unwrap_or(true);
    // where it is, and where its picture hangs: (the entity it is a child of, its place, turn and scale there)
    let (place, hang): (Place, (Option<Entity>, Vec3, Quat, f32, Surface)) = if let Some(holder) = p.get("in").filter(|v| !v.is_null()) {
        let name = holder.get("name").and_then(|v| v.as_str()).ok_or("in: {name: the figure, hand: \"L\" or \"R\"}")?;
        let right = match holder.get("hand").and_then(|v| v.as_str()) {
            Some("R") => true,
            Some("L") => false,
            _ => return Err("in: {name: the figure, hand: \"L\" or \"R\"}".into()),
        };
        let mut q = world.query::<(&Name, &AnimRig, &mut AnimPlayer)>();
        let Some((_, rig, mut pl)) = q.iter_mut(world).find(|(n, _, _)| n.as_str() == name) else {
            return Err(format!("no figure named {name} is playing, so there is no hand to put {id} in (anim.play {{name, clip}} starts one)"));
        };
        if pl.kata.is_none() {
            pl.kata = Some(Box::new(super::kata::Figure::new(&rig.rig, pl.pose.as_ref())?));
        }
        let fig = pl.kata.as_mut().unwrap();
        let surface = shape.in_hand(&fig.hand_of(&rig.rig, right)?.spec);
        let wrist = rig.rig.role(if right { "hand.R" } else { "hand.L" }).ok_or("the rig has no hand bone")?;
        let bone = rig.bones.get(wrist).copied().flatten();
        if show && bone.is_none() {
            return Err(format!("{name}'s bones are not in the scene yet, so {id} cannot be hung on its hand: try again in a moment"));
        }
        let (at, turn, scale) = under_bone(&rig.rig, wrist, &surface);
        (Place::In { name: name.to_string(), right }, (bone, at, turn, scale, surface))
    } else if let Some(at) = p.get("at").filter(|v| !v.is_null()) {
        let help = "at: a place in the world, {\"space\": \"world\", \"unit\": \"m\", \"at\": [x, y, z]} (the Lisp word is (world x y z))";
        if at.get("space").and_then(|s| s.as_str()).unwrap_or("world") != "world" {
            return Err(format!("a prop that stands in the world needs a place in the world, not one in a figure's space. {help}"));
        }
        let a = at.get("at").and_then(|a| a.as_array()).filter(|a| a.len() == 3).ok_or(help)?;
        let mut c = [0.0f64; 3];
        for (k, x) in a.iter().enumerate() {
            c[k] = x.as_f64().filter(|x| x.is_finite()).ok_or(help)?;
        }
        let mut along = [0.0, 1.0, 0.0];
        if let Some(v) = p.get("along").filter(|v| !v.is_null()) {
            let a = v.as_array().filter(|a| a.len() == 3).ok_or("along: [x, y, z], the way the prop's long side points")?;
            for (k, x) in a.iter().enumerate() {
                along[k] = x.as_f64().filter(|x| x.is_finite()).ok_or("along: three numbers")?;
            }
            let size = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
            if size < 1e-6 {
                return Err("along: [0 0 0] points nowhere".into());
            }
            along = [along[0] / size, along[1] / size, along[2] / size];
        }
        let dir = Vec3::new(along[0] as f32, along[1] as f32, along[2] as f32);
        let (half, r) = match shape {
            Shape::Cylinder { r, len } => (0.5 * len, r),
            Shape::Capsule { r, len } => (0.5 * (len - 2.0 * r).max(0.01), r),
            Shape::Box { .. } | Shape::Ball { .. } => (0.0, 0.0),
        };
        let surface = match shape {
            Shape::Cylinder { .. } => Surface::Cylinder { a: [0.0, -half, 0.0], b: [0.0, half, 0.0], r },
            Shape::Capsule { .. } => Surface::Capsule { a: [0.0, -half, 0.0], b: [0.0, half, 0.0], r },
            Shape::Box { size } => Surface::Box { c: [0.0; 3], half: [0.5 * size[0], 0.5 * size[1], 0.5 * size[2]], rot: [0.0, 0.0, 0.0, 1.0] },
            Shape::Ball { r } => Surface::Ball { c: [0.0; 3], r },
        };
        (Place::At { at: c, along }, (None, Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32), Quat::from_rotation_arc(Vec3::Y, dir), 1.0, surface))
    } else {
        return Err("say where the prop is: in: {name, hand: \"L\" or \"R\"}, or at: a place in the world with along: [x, y, z]".into());
    };
    let old = PROPS.lock().map_err(|_| "the prop table is locked".to_string())?.remove(id);
    if let Some(e) = old.and_then(|o| o.entity) {
        let _ = world.despawn(e);
    }
    let entity = if show {
        let (parent, at, turn, scale, surface) = hang;
        let mesh = match &surface {
            Surface::Cylinder { a, b, r } => Mesh::from(Cylinder::new(*r as f32, ea_kata::geom::dist(*a, *b) as f32)),
            Surface::Capsule { a, b, r } => Mesh::from(Capsule3d::new(*r as f32, ea_kata::geom::dist(*a, *b) as f32)),
            Surface::Box { half, .. } => Mesh::from(Cuboid::new(2.0 * half[0] as f32, 2.0 * half[1] as f32, 2.0 * half[2] as f32)),
            Surface::Ball { r, .. } => Mesh::from(Sphere::new(*r as f32)),
        };
        let mh = world.resource_mut::<Assets<Mesh>>().add(mesh);
        let mt = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color: Color::srgb(0.80, 0.78, 0.72), metallic: 0.6, perceptual_roughness: 0.38, ..Default::default() });
        let tf = Transform { translation: at, rotation: turn, scale: Vec3::splat(scale) };
        let mut e = world.spawn((Name::new(format!("prop {id}")), Mesh3d(mh), MeshMaterial3d(mt), tf, Visibility::default()));
        if let Some(parent) = parent {
            e.insert(ChildOf(parent));
        }
        Some(e.id())
    } else {
        None
    };
    let made = Prop { id: id.to_string(), shape, place, mass, show, entity };
    let out = made.json();
    prop_put(made);
    Ok(json!({ "prop": out }))
}
