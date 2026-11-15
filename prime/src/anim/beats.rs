//! Beats clips (docs/ANIMATION_KIT.md "Clip"): intent per beat (targets by role, named poses, ease, holds,
//! events), baked to a pose track at the clip fps. Every frame each role is interpolated on its own clock (the
//! hips lead, the chest follows, the head drags), hands travel on arcs, feet lift and roll heel-to-toe, plants stay
//! locked in the world, the body is solved by full-body IK with balance, and the layers (breathe, look_at) and the
//! springs are added. Loops bake three cycles and keep the last, so springs and plants are seamless.
use super::laws::{self, Bound, Held, Laws};
use super::rig::{Pose, Rig, World};
use super::solve::{self, Goals, Ik};
use super::spring::Springs;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{PI, TAU};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ease {
    Linear,
    In,
    Out,
    InOut,
    Sine,
    Snap,
    Anticipate,
    Overshoot,
    Settle,
    Step,
}

pub const EASES: &str = "linear, in, out, inout, sine, snap, anticipate, overshoot, settle, step";

impl Ease {
    pub fn parse(s: &str) -> Result<Ease, String> {
        Ok(match s {
            "linear" => Ease::Linear,
            "in" | "slow_in" => Ease::In,
            "out" | "slow_out" => Ease::Out,
            "inout" | "smooth" => Ease::InOut,
            "sine" | "float" => Ease::Sine,
            "snap" | "fast" => Ease::Snap,
            "anticipate" | "back_in" => Ease::Anticipate,
            "overshoot" | "back_out" => Ease::Overshoot,
            "settle" | "spring" => Ease::Settle,
            "step" | "cut" => Ease::Step,
            _ => return Err(format!("ease \"{s}\": {EASES}")),
        })
    }
}

/// A feel preset: the animation principles as numbers
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    /// the default ease of a beat
    pub ease: Ease,
    /// frames the hips lead (the chest leads by half): the spine cascade
    pub lead: f32,
    /// frames the head drags
    pub lag: f32,
    /// overshoot and settle amount (0.1 = 10%)
    pub overshoot: f32,
    /// the backward dip of "anticipate" (0.1 = 10%)
    pub anticip: f32,
    /// hand arcs: bow as a fraction of the distance travelled
    pub arc: f32,
    /// foot lift as a fraction of the step
    pub lift: f32,
    /// heel-to-toe roll, degrees
    pub roll: f32,
    /// secondary motion amount, stiffness and damping (springs)
    pub spring: f32,
    pub stiffness: f32,
    pub damping: f32,
    /// a moving hold drifts this far toward the next beat
    pub drift: f32,
    /// frames a turn takes from one joint of a spine or a neck to the next, on a rig that shares the turn out
    /// along the chain: the joints break one after another instead of all at once
    pub flow: f32,
}

pub const FEELS: &str = "natural, heavy, snap, floaty, bouncy, stiff, drunk";

impl Feel {
    pub fn preset(name: &str) -> Option<Feel> {
        let n = Feel { ease: Ease::InOut, lead: 2.0, lag: 1.0, overshoot: 0.08, anticip: 0.1, arc: 0.12, lift: 0.3, roll: 22.0, spring: 0.6, stiffness: 0.35, damping: 0.45, drift: 0.04, flow: 1.0 };
        Some(match name {
            "natural" | "default" => n,
            "heavy" => Feel { flow: 1.5, lead: 3.0, lag: 2.0, overshoot: 0.05, anticip: 0.14, arc: 0.15, lift: 0.22, spring: 0.9, stiffness: 0.25, damping: 0.4, drift: 0.06, ..n },
            "snap" => Feel { flow: 0.6, ease: Ease::Snap, lead: 1.0, lag: 1.0, overshoot: 0.12, anticip: 0.08, arc: 0.1, spring: 0.8, stiffness: 0.45, damping: 0.4, drift: 0.03, ..n },
            "floaty" => Feel { flow: 2.0, ease: Ease::Sine, lead: 3.0, lag: 3.0, overshoot: 0.03, arc: 0.18, lift: 0.4, spring: 1.1, stiffness: 0.15, damping: 0.35, drift: 0.08, ..n },
            "bouncy" => Feel { ease: Ease::Overshoot, overshoot: 0.22, spring: 1.2, stiffness: 0.3, damping: 0.25, ..n },
            "stiff" => Feel { flow: 0.0, ease: Ease::Linear, lead: 0.0, lag: 0.0, overshoot: 0.0, anticip: 0.0, arc: 0.0, roll: 8.0, spring: 0.1, drift: 0.0, ..n },
            "drunk" => Feel { flow: 2.5, lead: 4.0, lag: 4.0, arc: 0.2, spring: 1.4, stiffness: 0.12, damping: 0.3, drift: 0.1, ..n },
            _ => return None,
        })
    }

    /// A preset name, or `{"preset": "heavy", "lead": 2, ...}` over `base`; an unknown key is an error
    pub fn parse(v: &Value, base: Feel) -> Result<Feel, String> {
        if let Some(s) = v.as_str() {
            return Feel::preset(s).ok_or_else(|| format!("feel \"{s}\": {FEELS}"));
        }
        let Some(o) = v.as_object() else { return Ok(base) };
        let mut f = match o.get("preset").and_then(|p| p.as_str()) {
            Some(p) => Feel::preset(p).ok_or_else(|| format!("feel preset \"{p}\": {FEELS}"))?,
            None => base,
        };
        for (k, x) in o {
            let n = x.as_f64().map(|n| n as f32);
            match (k.as_str(), n) {
                ("preset", _) => {}
                ("ease", _) => f.ease = Ease::parse(x.as_str().unwrap_or(""))?,
                ("lead", Some(n)) => f.lead = n,
                ("lag", Some(n)) => f.lag = n,
                ("overshoot", Some(n)) => f.overshoot = n,
                ("anticipation", Some(n)) | ("anticip", Some(n)) => f.anticip = n,
                ("arc", Some(n)) => f.arc = n,
                ("lift", Some(n)) => f.lift = n,
                ("roll", Some(n)) => f.roll = n,
                ("spring", Some(n)) => f.spring = n,
                ("stiffness", Some(n)) => f.stiffness = n,
                ("damping", Some(n)) => f.damping = n,
                ("drift", Some(n)) => f.drift = n,
                ("flow", Some(n)) => f.flow = n,
                _ => return Err(format!("feel key \"{k}\": preset, ease, lead, lag, overshoot, anticipation, arc, lift, roll, spring, stiffness, damping, drift, flow")),
            }
        }
        Ok(f)
    }

    pub fn ease(&self, e: Ease, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        let io = |x: f32| if x < 0.5 { 4.0 * x * x * x } else { 1.0 - (-2.0 * x + 2.0).powi(3) / 2.0 };
        match e {
            Ease::Linear => u,
            Ease::In => u * u,
            Ease::Out => 1.0 - (1.0 - u) * (1.0 - u),
            Ease::InOut => {
                if u < 0.5 { 4.0 * u * u * u } else { 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0 }
            }
            Ease::Sine => 0.5 - 0.5 * (PI * u).cos(),
            Ease::Snap => 1.0 - (1.0 - u).powf(2.5),
            Ease::Anticipate => io(u) - self.anticip.max(0.0) * 9.48 * u * (1.0 - u).powi(3),
            Ease::Overshoot => {
                let a = self.overshoot.max(0.0);
                if u < 0.75 { io(u / 0.75) * (1.0 + a) } else { 1.0 + a - a * io((u - 0.75) / 0.25) }
            }
            Ease::Settle => {
                let s = (self.overshoot * 8.0).clamp(0.0, 1.2);
                1.0 - (1.0 - u).powi(2) * ((1.0 - s) + s * (TAU * u).cos())
            }
            Ease::Step => {
                if u >= 1.0 { 1.0 } else { 0.0 }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum Sp {
    #[default]
    Body,
    World,
    Camera,
    Ahead,
    Rig(String),
    Bone(String),
    Socket(String),
    Mark(String),
}

pub const SPACES: &str = "body, world, camera, ahead, rig:<role>, bone:<role>, socket:<name>, target:<name>";

fn space(s: &str) -> Result<Sp, String> {
    Ok(match s {
        "body" => Sp::Body,
        "world" => Sp::World,
        "camera" => Sp::Camera,
        "ahead" => Sp::Ahead,
        _ => match s.split_once(':') {
            Some(("rig", r)) => Sp::Rig(r.into()),
            Some(("bone", r)) => Sp::Bone(r.into()),
            Some(("socket", r)) => Sp::Socket(r.into()),
            Some(("target", r)) | Some(("mark", r)) => Sp::Mark(r.into()),
            _ => return Err(format!("space \"{s}\": {SPACES}")),
        },
    })
}

fn v3(v: &Value) -> Option<Vec3> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some(Vec3::new(a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32))
}

/// One role's target at a beat
#[derive(Clone, Debug)]
pub struct RoleT {
    /// a position, or with `reach` a direction (reach = fraction of the limb's length)
    pub pos: Option<(Vec3, Sp)>,
    pub reach: Option<f32>,
    /// the end bone's orientation, degrees (bend x, twist y, lean z) in body axes
    pub rot: Option<Vec3>,
    pub plant: bool,
    pub pole: Option<Vec3>,
    /// bend (x), twist (y), lean (z) in degrees: pelvis, chest, head, root (twist = facing)
    pub ang: Vec3,
    pub drop: f32,
    pub offset: Vec3,
    pub odeg: Vec3,
    pub look: Option<(Vec3, Sp)>,
    pub weight: f32,
    pub ease: Option<Ease>,
    pub curl: f32,
    pub spread: f32,
    /// the position was given at this beat (not carried from an earlier one)
    pub set: bool,
}

impl Default for RoleT {
    fn default() -> Self {
        RoleT { pos: None, reach: None, rot: None, plant: false, pole: None, ang: Vec3::ZERO, drop: 0.0, offset: Vec3::ZERO, odeg: Vec3::ZERO, look: None, weight: 1.0, ease: None, curl: 0.0, spread: 0.0, set: false }
    }
}

const KEYS: &str = "pos, dir, reach, space, plant, rot, pole, twist, bend, lean, drop, offset, offset_deg, look, weight, ease, curl, spread";

/// Parse one role's target over the carried one; None = "free" (the role goes back to its pose)
fn role_t(role: &str, v: &Value, prev: Option<&RoleT>, k: f32) -> Result<Option<RoleT>, String> {
    let mut r = prev.cloned().unwrap_or_default();
    r.set = false;
    if let Some(s) = v.as_str() {
        return match s {
            "planted" | "plant" => {
                r.plant = true;
                Ok(Some(r))
            }
            "free" | "off" => Ok(None),
            "hold" | "key" => Ok(Some(r)),
            _ => Err(format!("{role}: \"{s}\": use \"planted\", \"free\" or an object of {KEYS}")),
        };
    }
    let o = v.as_object().ok_or_else(|| format!("{role}: a target is \"planted\", \"free\" or an object of {KEYS}"))?;
    let sp = match o.get("space").and_then(|s| s.as_str()) {
        Some(s) => space(s)?,
        None => Sp::Body,
    };
    let plant = o.get("plant").and_then(|p| p.as_bool()).unwrap_or(false);
    for (key, x) in o {
        let num = || x.as_f64().map(|n| n as f32).ok_or_else(|| format!("{role}.{key}: a number"));
        let vec = || v3(x).ok_or_else(|| format!("{role}.{key}: [x, y, z]"));
        match key.as_str() {
            "pos" => {
                r.pos = Some((vec()? * k, sp.clone()));
                r.reach = None;
                r.set = true;
                r.plant = plant;
            }
            "dir" => {
                r.pos = Some((vec()?, sp.clone()));
                r.reach = Some(o.get("reach").and_then(|p| p.as_f64()).unwrap_or(1.0) as f32);
                r.set = true;
                r.plant = plant;
            }
            "reach" | "space" => {}
            "plant" => {
                if !o.contains_key("pos") && !o.contains_key("dir") {
                    r.plant = plant;
                }
            }
            "rot" => r.rot = Some(vec()?),
            "pole" => r.pole = Some(vec()?),
            "bend" => r.ang.x = num()?,
            "twist" => r.ang.y = num()?,
            "lean" => r.ang.z = num()?,
            "drop" => r.drop = num()? * k,
            "offset" => r.offset = vec()? * k,
            "offset_deg" => r.odeg = vec()?,
            "look" => {
                r.look = match x.as_str() {
                    Some("off") | Some("none") => None,
                    Some(s) => Some((Vec3::ZERO, space(s)?)),
                    None => Some((vec()? * k, sp.clone())),
                }
            }
            "weight" => r.weight = num()?,
            "ease" => r.ease = Some(Ease::parse(x.as_str().unwrap_or(""))?),
            "curl" => r.curl = num()?,
            "spread" => r.spread = num()?,
            _ => return Err(format!("{role}: unknown key \"{key}\" ({KEYS})")),
        }
    }
    Ok(Some(r))
}

pub struct BeatSrc {
    pub t: f32,
    pub name: String,
    pub pose: Option<String>,
    pub targets: Map<String, Value>,
    pub ease: Option<Ease>,
    pub hold: f32,
    pub events: Vec<String>,
    pub off_balance: bool,
    pub balance: Option<u8>,
    pub feel: Option<Value>,
}

pub struct Clip {
    pub name: String,
    pub rig: String,
    pub fps: f32,
    pub looped: bool,
    pub length: f32,
    pub feel: Feel,
    pub units: String,
    /// 0 static (the solver keeps the centre of mass over the feet), 1 dynamic (checked over the nearby plants), 2 off
    pub balance: u8,
    pub beats: Vec<BeatSrc>,
    pub layers: Vec<Value>,
    pub secondary: bool,
    pub root_motion: Vec3,
    pub set: Vec<(Vec3, Vec3)>,
    pub marks: BTreeMap<String, Vec3>,
}

const CLIP_KEYS: &str = "rig, fps, loop, length, feel, units, balance, beats, layers, secondary, root_motion, set, marks, about";
const BEAT_KEYS: &str = "t, name, pose, targets, ease, hold, events, off_balance, balance, feel";

fn balance_mode(s: &str) -> Result<u8, String> {
    match s {
        "static" => Ok(0),
        "dynamic" => Ok(1),
        "off" => Ok(2),
        _ => Err(format!("balance \"{s}\": static, dynamic, off")),
    }
}

impl Clip {
    pub fn load(path: &Path) -> Result<Clip, String> {
        let txt = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: Value = serde_json::from_str(&txt).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("clip").trim_end_matches(".json").trim_end_matches(".beats").to_string();
        Clip::parse(&v, &name)
    }

    pub fn parse(v: &Value, name: &str) -> Result<Clip, String> {
        let o = v.as_object().ok_or("a clip is a JSON object")?;
        for k in o.keys() {
            if !CLIP_KEYS.split(", ").any(|x| x == k) {
                return Err(format!("clip key \"{k}\": {CLIP_KEYS}"));
            }
        }
        let fps = o.get("fps").and_then(|x| x.as_f64()).unwrap_or(30.0) as f32;
        if !(1.0..=240.0).contains(&fps) {
            return Err("fps: 1..240".into());
        }
        let natural = Feel::preset("natural").unwrap();
        let feel = match o.get("feel") {
            Some(f) => Feel::parse(f, natural)?,
            None => natural,
        };
        let mut beats = vec![];
        for (i, b) in o.get("beats").and_then(|x| x.as_array()).ok_or("beats: [{t, pose, targets, ease, hold, events}]")?.iter().enumerate() {
            let bo = b.as_object().ok_or_else(|| format!("beat {i}: an object"))?;
            for k in bo.keys() {
                if !BEAT_KEYS.split(", ").any(|x| x == k) {
                    return Err(format!("beat {i}: unknown key \"{k}\" ({BEAT_KEYS})"));
                }
            }
            let t = bo.get("t").and_then(|x| x.as_f64()).ok_or_else(|| format!("beat {i}: t (a frame) is required"))? as f32;
            beats.push(BeatSrc {
                t,
                name: bo.get("name").and_then(|x| x.as_str()).map(String::from).unwrap_or_else(|| format!("t{t}")),
                pose: bo.get("pose").and_then(|x| x.as_str()).map(String::from),
                targets: bo.get("targets").and_then(|x| x.as_object()).cloned().unwrap_or_default(),
                ease: match bo.get("ease").and_then(|x| x.as_str()) {
                    Some(e) => Some(Ease::parse(e)?),
                    None => None,
                },
                hold: bo.get("hold").and_then(|x| x.as_f64()).unwrap_or(0.0) as f32,
                events: bo.get("events").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|e| e.as_str().map(String::from)).collect()).unwrap_or_default(),
                off_balance: bo.get("off_balance").and_then(|x| x.as_bool()).unwrap_or(false),
                balance: match bo.get("balance").and_then(|x| x.as_str()) {
                    Some(s) => Some(balance_mode(s)?),
                    None => None,
                },
                feel: bo.get("feel").cloned(),
            });
        }
        if beats.is_empty() {
            return Err("beats: at least one".into());
        }
        if beats[0].t != 0.0 {
            return Err("the first beat is at t 0".into());
        }
        for w in beats.windows(2) {
            if w[1].t <= w[0].t {
                return Err(format!("beat '{}' (t {}) must come after '{}' (t {})", w[1].name, w[1].t, w[0].name, w[0].t));
            }
        }
        let looped = o.get("loop").and_then(|x| x.as_bool()).unwrap_or(false);
        let last = beats.last().map(|b| b.t).unwrap_or(0.0);
        let length = o.get("length").and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(if looped { last } else { last + 1.0 });
        if looped {
            // a loop's last beat at t = length closes it: it IS beat 0 again
            if beats.len() > 1 && (last - length).abs() < 1e-3 {
                beats.pop();
            }
            if length <= beats.last().map(|b| b.t).unwrap_or(0.0) || length < 2.0 {
                return Err(format!("loop length {length} must be past the last beat"));
            }
        }
        let mut set = vec![];
        for s in o.get("set").and_then(|x| x.as_array()).into_iter().flatten() {
            let (Some(c), Some(sz)) = (s.get("box").and_then(v3), s.get("size").and_then(v3)) else {
                return Err("set: [{\"box\": [x,y,z] centre, \"size\": [x,y,z]}]".into());
            };
            set.push((c, sz));
        }
        let marks = o.get("marks").and_then(|x| x.as_object()).map(|m| m.iter().filter_map(|(k, v)| v3(v).map(|p| (k.clone(), p))).collect()).unwrap_or_default();
        Ok(Clip {
            name: name.into(),
            rig: o.get("rig").and_then(|x| x.as_str()).unwrap_or("mannequin").into(),
            fps,
            looped,
            length,
            feel,
            units: o.get("units").and_then(|x| x.as_str()).unwrap_or("m").into(),
            balance: balance_mode(o.get("balance").and_then(|x| x.as_str()).unwrap_or("static"))?,
            beats,
            layers: o.get("layers").and_then(|x| x.as_array()).cloned().unwrap_or_default(),
            secondary: !matches!(o.get("secondary"), Some(Value::Bool(false))) && o.get("secondary").and_then(|x| x.as_str()) != Some("off"),
            root_motion: o.get("root_motion").and_then(v3).unwrap_or(Vec3::ZERO),
            set,
            marks,
        })
    }
}

fn pose_file(name: &str) -> Result<(Map<String, Value>, String), String> {
    let path = super::repo(&format!("assets/anims/poses/{name}.json"));
    let txt = std::fs::read_to_string(&path).map_err(|_| format!("pose \"{name}\": no {}", path.display()))?;
    let v: Value = serde_json::from_str(&txt).map_err(|e| format!("pose {name}: {e}"))?;
    Ok((v.get("targets").and_then(|t| t.as_object()).cloned().unwrap_or_default(), v.get("units").and_then(|u| u.as_str()).unwrap_or("m").to_string()))
}

#[derive(Clone)]
struct State {
    roles: BTreeMap<String, RoleT>,
    off: bool,
    mode: u8,
}

fn known(rig: &Rig, role: &str) -> bool {
    role == "root" || rig.role(role).is_some() || (role == "chest" && rig.file.chains.contains_key("spine"))
}

fn check_space(rig: &Rig, clip: &Clip, sp: &Sp) -> Result<(), String> {
    match sp {
        Sp::Rig(r) | Sp::Bone(r) if rig.role(r).is_none() => Err(format!("space rig:{r}: no role {r} on rig {} (roles: {})", rig.file.name, rig.roles.keys().cloned().collect::<Vec<_>>().join(", "))),
        Sp::Socket(s) if !rig.sockets.contains_key(s) => Err(format!("socket {s}: not on rig {} (sockets: {})", rig.file.name, rig.sockets.keys().cloned().collect::<Vec<_>>().join(", "))),
        Sp::Mark(m) if !clip.marks.contains_key(m) => Err(format!("target:{m}: not in the clip's marks")),
        _ => Ok(()),
    }
}

/// The resolved target state at each beat: a beat's pose replaces the state (the root carries), its targets
/// overlay it, and anything unsaid carries on from the beat before (for loops, from the end of the cycle)
fn states(rig: &Rig, clip: &Clip, k: f32, warn: &mut BTreeSet<String>) -> Result<Vec<State>, String> {
    let mut prev = State { roles: BTreeMap::new(), off: false, mode: clip.balance };
    let mut out = vec![];
    let passes = if clip.looped { 2 } else { 1 };
    for _ in 0..passes {
        out.clear();
        for b in &clip.beats {
            let ctx = |e: String| format!("beat '{}' (t {}): {e}", b.name, b.t);
            let mut s = prev.clone();
            for r in s.roles.values_mut() {
                r.set = false;
            }
            if let Some(p) = &b.pose {
                let (targets, units) = pose_file(p).map_err(ctx)?;
                let pk = if units == "leg" { rig.leg } else { 1.0 };
                let root = s.roles.remove("root");
                s.roles.clear();
                if let Some(r) = root {
                    s.roles.insert("root".into(), r);
                }
                for (role, v) in &targets {
                    if !known(rig, role) {
                        continue;
                    }
                    if let Some(r) = role_t(role, v, None, pk).map_err(|e| ctx(format!("pose {p}: {e}")))? {
                        s.roles.insert(role.clone(), RoleT { set: true, ..r });
                    }
                }
            }
            s.off = b.off_balance;
            if let Some(m) = b.balance {
                s.mode = m;
            }
            for (role, v) in &b.targets {
                if !known(rig, role) {
                    warn.insert(format!("role {role} is not on rig {}: skipped", rig.file.name));
                    continue;
                }
                let p = s.roles.get(role.as_str()).cloned();
                match role_t(role, v, p.as_ref(), k).map_err(ctx)? {
                    Some(r) => {
                        s.roles.insert(role.clone(), r);
                    }
                    None => {
                        s.roles.remove(role.as_str());
                    }
                }
            }
            for r in s.roles.values() {
                for sp in [r.pos.as_ref().map(|p| &p.1), r.look.as_ref().map(|p| &p.1)].into_iter().flatten() {
                    check_space(rig, clip, sp).map_err(ctx)?;
                }
            }
            out.push(s.clone());
            prev = s;
        }
    }
    Ok(out)
}

pub struct Frame {
    pub pose: Pose,
    /// locked roles this frame and their spots (sole level for contacts)
    pub plants: Vec<(String, Vec3)>,
    pub off: bool,
    pub mode: u8,
    pub limit: Vec<(usize, f32)>,
    /// the beat whose segment this frame is in
    pub beat: usize,
    pub balance_cm: f32,
    /// the lessons' locks that held a bone back this frame
    pub held: Vec<Held>,
}

/// One frame as the solver left it, before the finish (the cushion, the locks, the helper bones)
struct Raw {
    pose: Pose,
    plants: Vec<(String, Vec3)>,
    off: bool,
    mode: u8,
    beat: usize,
    balance_cm: f32,
    /// limbs that stand on a plant in the world: solved again at the end, so the plant holds whatever moved the body
    fixed: Vec<Ik>,
    /// limbs that reach for a goal in the air
    free: Vec<Ik>,
    /// bones the cushion and the locks leave alone: planted limbs, limbs on a socket, both arms of a grip
    hold: Vec<usize>,
    /// the targets set at this frame's beat: (role, where, on a socket)
    set: Vec<(String, Vec3, bool)>,
}

pub struct Reach {
    pub frame: usize,
    pub role: String,
    pub err: f32,
    pub socket: bool,
}

pub struct Baked {
    pub name: String,
    pub rig: String,
    pub fps: f32,
    pub looped: bool,
    pub root_motion: Vec3,
    pub frames: Vec<Frame>,
    pub events: Vec<(usize, String)>,
    pub beats: Vec<(f32, String)>,
    pub reach: Vec<Reach>,
    pub set: Vec<(Vec3, Vec3)>,
    pub warnings: Vec<String>,
}

impl Baked {
    pub fn beat_name(&self, f: usize) -> &str {
        self.frames.get(f).and_then(|x| self.beats.get(x.beat)).map(|b| b.1.as_str()).unwrap_or("?")
    }
}

struct Seg {
    k: usize,
    k1: usize,
    u: f32,
    /// progress through the hold of beat k (negative when past it)
    hold: f32,
}

struct Val {
    a: Option<RoleT>,
    b: Option<RoleT>,
    e: f32,
    seg: Seg,
}

impl Val {
    fn v3(&self, f: impl Fn(&RoleT) -> Vec3) -> Vec3 {
        let a = self.a.as_ref().map(&f).unwrap_or(Vec3::ZERO);
        let b = self.b.as_ref().map(&f).unwrap_or(Vec3::ZERO);
        a.lerp(b, self.e)
    }
    fn f(&self, f: impl Fn(&RoleT) -> f32) -> f32 {
        let a = self.a.as_ref().map(&f).unwrap_or(0.0);
        let b = self.b.as_ref().map(&f).unwrap_or(0.0);
        a + (b - a) * self.e
    }
}

fn euler(ang: Vec3) -> Quat {
    // bend (forward), twist (turn left), lean (to the left)
    Quat::from_euler(EulerRot::YXZ, ang.y.to_radians(), ang.x.to_radians(), (-ang.z).to_radians())
}

struct Ctx<'a> {
    rig: &'a Rig,
    clip: &'a Clip,
    k: f32,
    states: Vec<State>,
    feels: Vec<Feel>,
    ts: Vec<f32>,
    marks: BTreeMap<String, Vec3>,
    /// per role, the beats that key it (beat 0, the pose beats and the beats that name it)
    keys: BTreeMap<String, Vec<usize>>,
}

impl Ctx<'_> {
    fn seg(&self, tau: f32) -> Seg {
        let all: Vec<usize> = (0..self.ts.len()).collect();
        self.seg_in(&all, tau)
    }

    /// The segment between the keys (beat indices, ascending, beat 0 first) around time `tau`
    fn seg_in(&self, keys: &[usize], tau: f32) -> Seg {
        let len = self.clip.length;
        let Some(&last) = keys.last() else { return Seg { k: 0, k1: 0, u: 1.0, hold: -1.0 } };
        let looped = self.clip.looped;
        let t = if looped { tau.rem_euclid(len) } else { tau.clamp(0.0, self.ts[last]) };
        let (k, t0, k1, t1) = match keys.iter().rposition(|&b| self.ts[b] <= t) {
            Some(x) if x + 1 < keys.len() => (keys[x], self.ts[keys[x]], keys[x + 1], self.ts[keys[x + 1]]),
            Some(x) if looped => (keys[x], self.ts[keys[x]], keys[0], self.ts[keys[0]] + len),
            Some(x) => (keys[x], self.ts[keys[x]], keys[x], self.ts[keys[x]]),
            None if looped => (last, self.ts[last] - len, keys[0], self.ts[keys[0]]),
            None => (keys[0], self.ts[keys[0]], keys[0], self.ts[keys[0]]),
        };
        if t1 <= t0 {
            return Seg { k, k1, u: 1.0, hold: -1.0 };
        }
        let hold = self.clip.beats[k].hold.clamp(0.0, (t1 - t0) * 0.9);
        if t < t0 + hold {
            return Seg { k, k1, u: 0.0, hold: (t - t0) / hold.max(1e-3) };
        }
        Seg { k, k1, u: ((t - t0 - hold) / (t1 - t0 - hold)).clamp(0.0, 1.0), hold: -1.0 }
    }

    /// True when this limb's target is measured from a bone that another limb places this frame (`moved`: the
    /// hand and forearm of the other limbs): a hand on the other hand's grip, `socket:grip.R` or `bone:hand.R`.
    /// Such a limb is solved after the limb it holds on to. Solved together with it, it would aim at where that
    /// hand was BEFORE its own solve, and a two-handed grip would miss by a hand's width and more.
    fn rides_on(&self, role: &str, tau: f32, moved: &[usize]) -> bool {
        let v = self.val(role, tau);
        [v.a.as_ref(), v.b.as_ref()].into_iter().flatten().filter_map(|r| r.pos.as_ref()).any(|p| match &p.1 {
            Sp::Socket(n) => self.rig.sockets.get(n).is_some_and(|&(b, _)| moved.contains(&b)),
            Sp::Bone(r) | Sp::Rig(r) => self.rig.role(r).is_some_and(|b| moved.contains(&b)),
            _ => false,
        })
    }

    /// A role on its own keys (the beats that name it, plus beat 0 and the pose beats), eased into the arriving key
    fn val(&self, role: &str, tau: f32) -> Val {
        let s = match self.keys.get(role) {
            Some(k) => self.seg_in(k, tau),
            None => self.seg_in(&[0], tau),
        };
        let a = self.states[s.k].roles.get(role).cloned();
        let b = self.states[s.k1].roles.get(role).cloned();
        let f = &self.feels[s.k1];
        let drift = if self.clip.beats[s.k].hold > 0.0 { f.drift } else { 0.0 };
        let e = if s.hold >= 0.0 {
            drift * s.hold
        } else {
            let ez = b.as_ref().and_then(|r| r.ease).or(self.clip.beats[s.k1].ease).unwrap_or(f.ease);
            drift + (1.0 - drift) * f.ease(ez, s.u)
        };
        Val { a, b, e, seg: s }
    }

    fn resolve(&self, w: &World, root: Vec3, yq: Quat, role: &str, p: &(Vec3, Sp), reach: Option<f32>) -> Vec3 {
        let rig = self.rig;
        let v = match reach {
            Some(r) => p.0.normalize_or_zero() * r * rig.role(role).map(|b| rig.chain_len(b)).unwrap_or(0.5),
            None => p.0,
        };
        match &p.1 {
            Sp::Body => root + yq * v,
            Sp::World => v,
            Sp::Camera => root + yq * (Vec3::new(0.9, 1.6, 3.2) * (rig.height / 1.75)),
            Sp::Ahead => root + yq * Vec3::new(0.0, rig.height * 0.9, 8.0),
            Sp::Rig(r) => rig.role(r).map(|b| w.pos[b]).unwrap_or(root) + yq * v,
            Sp::Bone(r) => match rig.role(r) {
                Some(b) => w.pos[b] + rig.dir(w, b, v),
                None => root + yq * v,
            },
            Sp::Socket(n) => match rig.sockets.get(n) {
                Some(&(b, off)) => w.pos[b] + rig.dir(w, b, off) + yq * v,
                None => root + yq * v,
            },
            Sp::Mark(n) => self.marks.get(n).copied().unwrap_or(Vec3::ZERO) + v,
        }
    }

    /// No limb moves alone (the ripple lesson): what the goals of the hands and of the feet in the air ask of the
    /// trunk this frame. The chest's (bend, twist, lean) and the hips' turn, degrees
    fn ripple(&self, w: &World, root: Vec3, yq: Quat, tau: f32, law: &laws::Ripple) -> (Vec3, f32) {
        let rig = self.rig;
        // where a limb's end is going, and how much it is in the air (a foot between two plants: most at mid-step)
        let peek = |role: &str| -> Option<(Vec3, usize, f32)> {
            let end = rig.role(role)?;
            let v = self.val(role, tau);
            let at = |r: &RoleT| r.pos.as_ref().map(|p| self.resolve(w, root, yq, role, p, r.reach));
            let (pa, pb) = (v.a.as_ref().and_then(at), v.b.as_ref().and_then(at));
            let e = v.e.clamp(0.0, 1.0);
            let plants = v.a.as_ref().is_some_and(|r| r.plant) && v.b.as_ref().is_none_or(|r| r.plant);
            let air = if plants { (PI * e).sin() } else { 1.0 };
            match (pa, pb) {
                (Some(a), Some(b)) if !plants || (a - b).length() > 0.02 => Some((a.lerp(b, e), end, air)),
                (Some(a), None) if !plants => Some((a.lerp(w.pos[end], e), end, air)),
                (None, Some(b)) if !plants => Some((w.pos[end].lerp(b, e), end, air)),
                _ => None,
            }
        };
        let mut chest = Vec3::ZERO;
        let mut hip = 0.0f32;
        for (side, sx) in [("L", 1.0f32), ("R", -1.0)] {
            if let Some((g, end, air)) = peek(&format!("hand.{side}")) {
                if let Some(up) = rig.bones[end].parent.and_then(|lo| rig.bones[lo].parent) {
                    let r = yq.inverse() * (g - w.pos[up]) / rig.chain_len(end).max(0.1);
                    // a hand that reaches forward brings its shoulder forward; a hand across the body turns the
                    // chest with it; a hand above the shoulder lengthens that side
                    chest.y += -sx * air * (law.twist * r.z.clamp(-0.6, 1.0) + law.cross * (-sx * r.x).max(0.0));
                    chest.z += -sx * air * law.side * r.y.max(0.0);
                    chest.x += 0.5 * air * law.bend * r.z.max(0.0);
                }
            }
            if let Some((g, end, air)) = peek(&format!("foot.{side}")) {
                if let Some(up) = rig.bones[end].parent.and_then(|lo| rig.bones[lo].parent) {
                    let r = yq.inverse() * (g - w.pos[up]) / rig.chain_len(end).max(0.1);
                    // a leg that swings forward takes its hip with it and the trunk leans back; a leg lifted to
                    // the side tips the trunk the other way
                    chest.x -= air * law.kick * (r.z - 0.25).max(0.0);
                    hip += -sx * air * law.hip * r.z.clamp(-0.5, 1.0);
                    chest.z += -sx * air * law.lean * (sx * r.x - 0.2).max(0.0);
                }
            }
        }
        (chest, hip)
    }

    /// A limb's IK goal this frame (two-bone): plants, arcs, lift and heel-to-toe roll
    #[allow(clippy::too_many_arguments)]
    fn limb(&self, role: &str, tau: f32, w: &World, root: Vec3, yq: Quat, spots: &mut BTreeMap<String, (Vec3, bool)>, planted: &mut Vec<(String, Vec3)>) -> Option<(Ik, bool)> {
        let rig = self.rig;
        let end = rig.role(role)?;
        let lo = rig.bones[end].parent?;
        let up = rig.bones[lo].parent?;
        let ah = rig.ankle_h(role);
        let contact = rig.contact(role).is_some();
        let v = self.val(role, tau);
        let (a, b) = (v.a.as_ref(), v.b.as_ref());
        let none = |r: Option<&RoleT>| r.is_none_or(|r| r.pos.is_none() && !r.plant);
        if none(a) && none(b) {
            spots.remove(role);
            return None;
        }
        let at = |r: &RoleT| r.pos.as_ref().map(|p| self.resolve(w, root, yq, role, p, r.reach));
        let fk_sole = w.pos[end] - Vec3::Y * ah;
        let a_plant = a.is_some_and(|r| r.plant);
        let b_plant = b.is_some_and(|r| r.plant);
        let b_pos = b.and_then(at);
        // where the limb stands now: its live spot. A stale spot is where the last swing STARTED; once that swing
        // has landed on a's plant the limb stands on a's place. Read as the place it stands on, the stale spot
        // made a foot that is placed again (on the same place, or on a new one) swing a second time from where it
        // had stood before the first swing
        let spot_now = match spots.get(role) {
            Some(&(_, false)) if a_plant && a.is_some_and(|r| r.set) => a.and_then(at),
            Some(&(s, _)) => Some(s),
            None => None,
        };
        let moving = b_plant && b.is_some_and(|r| r.set) && matches!((spot_now, b_pos), (Some(s), Some(p)) if (s - p).length() > 0.02);
        let locked = a_plant && ((b_plant && !moving) || v.seg.hold >= 0.0 || v.seg.k == v.seg.k1);
        let f = &self.feels[v.seg.k1];
        let mut pitch = 0.0f32;
        let sole = if locked {
            // a live spot is this plant's; a stale one (the last plant, kept as the swing's start) is replaced
            let s = match spots.get(role) {
                Some(&(s, true)) => s,
                _ => {
                    // a plant with a place of its own keeps it (a step up on a box), snapped to the floor when it
                    // is within 5 cm of it; a plant without one stands on the floor under the foot, however low
                    // the hips are when it is first planted
                    let p = match a.and_then(at) {
                        Some(p) if contact && p.y.abs() < 0.05 => Vec3::new(p.x, 0.0, p.z),
                        Some(p) => p,
                        None if contact => Vec3::new(fk_sole.x, 0.0, fk_sole.z),
                        None => fk_sole,
                    };
                    spots.insert(role.to_string(), (p, true));
                    p
                }
            };
            planted.push((role.to_string(), s));
            s
        } else {
            let from = if a_plant { spot_now.or_else(|| a.and_then(at)).unwrap_or(fk_sole) } else { a.and_then(at).unwrap_or(fk_sole) };
            if a_plant {
                if let Some(s) = spots.get_mut(role) {
                    s.1 = false;
                }
            } else {
                spots.remove(role);
            }
            let to = b_pos.unwrap_or(if b_plant { from } else { fk_sole });
            let e = v.e;
            let ec = e.clamp(0.0, 1.0);
            let d = (to - from).length();
            // two limb-relative targets (dir + reach in one space) swing on a sphere round the limb's root: the
            // natural arc, never a straight cut through the shoulder
            let sph = match (a, b) {
                (Some(ra), Some(rb)) if !a_plant && !b_plant => match (&ra.pos, &rb.pos, ra.reach, rb.reach) {
                    (Some(pa), Some(pb), Some(qa), Some(qb)) if pa.1 == pb.1 => {
                        let da = pa.0.normalize_or_zero();
                        let dd = Quat::IDENTITY.slerp(solve::swing(da, pb.0), e) * da;
                        Some(self.resolve(w, root, yq, role, &(dd, pa.1.clone()), Some(qa + (qb - qa) * e)))
                    }
                    _ => None,
                },
                _ => None,
            };
            let mut p = sph.unwrap_or_else(|| from.lerp(to, e));
            if contact {
                if d > 0.03 {
                    p.y += (f.lift * d).min(0.16 * self.k.max(0.5)) * (PI * ec).sin();
                    let u = v.seg.u;
                    if a_plant && u < 0.5 {
                        pitch = f.roll * (TAU * u).sin().max(0.0);
                    }
                    if b_plant && u > 0.5 {
                        pitch = -0.5 * f.roll * (TAU * (u - 0.5)).sin().max(0.0);
                    }
                }
            } else if sph.is_none() && d > 0.02 && f.arc > 0.0 {
                // hands travel on arcs, bowed away from the chest
                let c = rig.role("chest").map(|b| w.pos[b]).unwrap_or(root);
                let mid = (from + to) * 0.5;
                let ax = (to - from) / d;
                let out = (mid - c) - ax * (mid - c).dot(ax);
                // the bow fades as the path nears the chest, so its side never flips
                p += out / out.length().max(0.15) * (f.arc * d * (PI * ec).sin());
            }
            p
        };
        let side = if role.ends_with(".R") { -1.0 } else { 1.0 };
        let leg = contact || role.starts_with("foot");
        let rot = if contact {
            Some(yq * Quat::from_rotation_x(pitch.to_radians()) * rig.bones[end].w_rest)
        } else {
            match (a.and_then(|r| r.rot), b.and_then(|r| r.rot)) {
                (Some(x), Some(y)) => Some(yq * euler(x.lerp(y, v.e)) * rig.bones[end].w_rest),
                (None, Some(y)) | (Some(y), None) => Some(yq * euler(y) * rig.bones[end].w_rest),
                (None, None) => None,
            }
        };
        let mut ankle = sole + Vec3::Y * ah;
        if let (true, Some(c)) = (pitch.abs() > 0.01, rig.contact(role)) {
            // roll about the toe (heel up) or the heel (toe up), so the sole never digs into the floor
            let piv = Vec3::new((c.lo.x + c.hi.x) * 0.5, c.lo.y, if pitch > 0.0 { c.hi.z } else { c.lo.z });
            let pq = yq * Quat::from_rotation_x(pitch.to_radians());
            ankle = ankle + yq * piv - pq * piv;
        }
        let def = if leg { Vec3::new(0.12 * side, 0.0, 1.0) } else { Vec3::new(0.5 * side, -0.45, -0.55) };
        let pa = a.and_then(|r| r.pole).unwrap_or(def);
        let pb = b.and_then(|r| r.pole).unwrap_or(def);
        let pd = pa.lerp(pb, v.e.clamp(0.0, 1.0)).normalize_or_zero();
        let pole = (w.pos[up] + ankle) * 0.5 + yq * pd * 0.5;
        let socket = matches!(a.and_then(|r| r.pos.as_ref()).map(|p| &p.1), Some(Sp::Socket(_)));
        // a foot leaving the floor relaxes over the first 40% of its move and flattens over the last 40% of a landing
        let ss = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let rot_w = if contact && !locked { (if a_plant { 1.0 - ss(v.seg.u / 0.4) } else { 0.0 }).max(if b_plant { ss((v.seg.u - 0.6) / 0.4) } else { 0.0 }) } else { 1.0 };
        // a relaxed foot needs room under it: it may hang only as far as its height over the floor allows, so a long
        // forefoot never dips its toes through the floor (nor a heel). The room is measured against the foot's length
        let rot_w = match rig.contact(role) {
            Some(c) if contact && !locked => rot_w.max(1.0 - (sole.y / c.hi.z.max(-c.lo.z).max(0.215)).clamp(0.0, 1.0)),
            _ => rot_w,
        };
        Some((Ik { end, pos: ankle, rot, pole, hinge: if leg { Vec3::X } else { Vec3::NEG_X }, rot_w, soft: if leg { 0.0 } else { 0.06 } }, socket))
    }
}

/// The share of a chest bend the hips take (a hip hinge, not a folding spine)
const HINGE: f32 = 0.35;

fn chain_of(rig: &Rig, name: &str) -> Vec<usize> {
    rig.file.chains.get(name).map(|c| c.iter().filter_map(|n| rig.bones.iter().position(|b| &b.name == n)).collect()).unwrap_or_default()
}

/// `at(d)`: the chest's turn as it was `d` frames ago
fn spine_bend(rig: &Rig, pose: &mut Pose, at: &dyn Fn(f32) -> Vec3, flow: f32) {
    let mut chain = chain_of(rig, "spine");
    if chain.is_empty() {
        chain.extend(rig.role("chest"));
    }
    // a rig may say how each axis of the turn is shared out along the chain: a waist bends, the ribs twist
    if let Some(sh) = rig.shares("spine", chain.len()) {
        for (i, &b) in chain.iter().enumerate() {
            // the turn arrives a little later at each joint up the spine
            let a = at(flow * i as f32);
            pose.rot[b] *= euler(Vec3::new(a.x * sh[0][i], a.y * sh[1][i], a.z * sh[2][i]));
        }
        return;
    }
    let q = euler(at(0.0));
    let tot: f32 = (1..=chain.len()).map(|i| i as f32).sum();
    for (i, &b) in chain.iter().enumerate() {
        pose.rot[b] *= Quat::IDENTITY.slerp(q, (i + 1) as f32 / tot);
    }
}

fn add_rot(rig: &Rig, pose: &mut Pose, role: &str, x: f32, z: f32) {
    if let Some(b) = rig.role(role) {
        pose.rot[b] *= Quat::from_euler(EulerRot::XYZ, x.to_radians(), 0.0, z.to_radians());
    }
}

/// The breathe layer: chest and spine rise, the shoulders and hands trail, the head counters
fn breathe(rig: &Rig, pose: &mut Pose, amount: f32, phase: f32) {
    let s = phase.sin();
    let s2 = (phase - 0.6).sin();
    add_rot(rig, pose, "spine", -1.0 * amount * s, 0.0);
    add_rot(rig, pose, "chest", -2.0 * amount * s, 0.0);
    add_rot(rig, pose, "head", 1.6 * amount * s, 0.0);
    for (side, sx) in [("L", 1.0), ("R", -1.0)] {
        add_rot(rig, pose, &format!("clavicle.{side}"), 0.0, 1.5 * amount * s2 * sx);
        add_rot(rig, pose, &format!("upperarm.{side}"), 0.0, 1.2 * amount * s2 * sx);
        add_rot(rig, pose, &format!("hand.{side}"), 1.5 * amount * s2, 0.0);
        // a rig with ribs: they swing out and up as the breath comes in
        add_rot(rig, pose, &format!("ribs.{side}"), 0.0, 2.2 * amount * s * sx);
    }
    // the breast bone lifts and the belly comes out
    add_rot(rig, pose, "sternum", -1.6 * amount * s, 0.0);
    add_rot(rig, pose, "belly", -2.0 * amount * s, 0.0);
    pose.hips.y += 0.004 * amount * s;
}

/// Bake a clip on a rig
pub fn bake(rig: &Rig, clip: &Clip) -> Result<Baked, String> {
    bake_with(rig, clip, &Laws::current())
}

/// Bake under a given set of laws. `Laws::none()` is the solver with no lesson in force: only the Crucible uses
/// it, to see what the solver would do if nothing held it back
pub fn bake_with(rig: &Rig, clip: &Clip, laws: &Laws) -> Result<Baked, String> {
    let bound = Bound::new(laws, rig);
    let seed = laws::seed_of(&clip.name);
    let k = if clip.units == "leg" { rig.leg } else { 1.0 };
    let mut warn = BTreeSet::new();
    let states = states(rig, clip, k, &mut warn)?;
    let feels = clip.beats.iter().map(|b| match &b.feel {
        Some(v) => Feel::parse(v, clip.feel).map_err(|e| format!("beat '{}': {e}", b.name)),
        None => Ok(clip.feel),
    });
    let feels = feels.collect::<Result<Vec<_>, _>>()?;
    let mut keyset: BTreeSet<String> = ["root", "pelvis", "chest", "head"].iter().map(|s| s.to_string()).collect();
    keyset.extend(rig.roles.keys().cloned());
    for s in &states {
        keyset.extend(s.roles.keys().cloned());
    }
    let keys: BTreeMap<String, Vec<usize>> = keyset
        .into_iter()
        .map(|r| {
            let v = (0..clip.beats.len()).filter(|&i| i == 0 || clip.beats[i].pose.is_some() || clip.beats[i].targets.contains_key(&r)).collect();
            (r, v)
        })
        .collect();
    let cx = Ctx { rig, clip, k, states, feels, ts: clip.beats.iter().map(|b| b.t).collect(), marks: clip.marks.iter().map(|(n, p)| (n.clone(), *p * k)).collect(), keys };
    let n = clip.length.round().max(1.0) as usize;
    let (total, keep0) = if clip.looped { (3 * n, 2 * n) } else { (n, 0) };
    let rm = clip.root_motion * k;
    let dt = 1.0 / clip.fps;
    let mut springs = Springs::new(rig, clip.secondary, clip.feel.spring, clip.feel.stiffness, clip.feel.damping);
    // a living clip (more than one frame, the life lesson in force) breathes, sways and drifts
    let alive = n > 1 && laws.life.is_some();
    let period = if clip.looped { Some(clip.length) } else { None };
    if let (Some(wh), true) = (laws.whip, clip.secondary && n > 1 && rig.roles.keys().any(|r| r.starts_with("digit."))) {
        // the hand trails the arm on a spring; the palm bones and the fingers take a share of the wrist's whip, each
        // a little later (springs of their own on bones this short only flap)
        let (d1, d2) = (((wh.lag[1] - wh.lag[0]).round().max(1.0)) as usize, ((wh.lag[2] - wh.lag[0]).round().max(1.0)) as usize);
        for (hand, bones) in bound.fingers() {
            springs.add(hand, 1.2 * clip.fps / wh.lag[0].max(0.5), 0.6, wh.swing[0], wh.amount);
            springs.trail(hand, bones.iter().map(|&(b, ax, j)| match j {
                0 => (b, ax, d1, 0.3, wh.swing[1]),
                1 => (b, ax, d2, 0.6, wh.swing[2]),
                _ => (b, ax, d2 + 1, 0.4, wh.swing[2] * 0.7),
            }).collect());
        }
    }
    // each hand's bone with everything that hangs on it (a hand that holds on keeps its fingers still)
    let hand_tree: Vec<(usize, Vec<usize>)> = rig
        .roles
        .iter()
        .filter(|(r, _)| r.starts_with("hand."))
        .map(|(_, &h)| {
            let mut all = vec![h];
            let mut todo = rig.bones[h].children.clone();
            while let Some(c) = todo.pop() {
                all.push(c);
                todo.extend(rig.bones[c].children.iter().copied());
            }
            (h, all)
        })
        .collect();
    let chain3 = |e: usize| {
        let lo = rig.bones[e].parent.unwrap_or(e);
        [e, lo, rig.bones[lo].parent.unwrap_or(lo)]
    };
    let mut spots: BTreeMap<String, (Vec3, bool)> = BTreeMap::new();
    let mut frames = vec![];
    let mut reach = vec![];
    let mut raws: Vec<Raw> = vec![];
    // the roles in play
    let mut roles: BTreeSet<String> = BTreeSet::new();
    for s in &cx.states {
        roles.extend(s.roles.keys().cloned());
    }
    let mut limbs: Vec<String> = rig.contacts.iter().map(|c| c.role.clone()).collect();
    for r in rig.roles.keys() {
        if (r.starts_with("hand.") || r.starts_with("foot.")) && !limbs.contains(r) {
            limbs.push(r.clone());
        }
    }
    let others: Vec<String> = roles.iter().filter(|r| !limbs.contains(r) && !["root", "pelvis", "chest"].contains(&r.as_str()) && cx.states.iter().any(|s| s.roles.get(*r).is_some_and(|t| t.pos.is_some()))).cloned().collect();
    let odeg: Vec<String> = roles.iter().filter(|r| cx.states.iter().any(|s| s.roles.get(*r).is_some_and(|t| t.odeg != Vec3::ZERO))).cloned().collect();
    let mut layers = vec![];
    for l in &clip.layers {
        let kind = l.get("kind").and_then(|x| x.as_str()).unwrap_or("");
        if !["breathe", "look_at"].contains(&kind) {
            return Err(format!("layer kind \"{kind}\": breathe {{amount, rate}}, look_at {{target, space, weight}}"));
        }
        layers.push(l.clone());
    }
    let head = rig.role("head");
    let chest = rig.role("chest").or_else(|| rig.file.chains.get("spine").and_then(|c| c.last()).and_then(|n| rig.bones.iter().position(|b| &b.name == n)));
    for g in 0..total {
        let tau = g as f32;
        let mut pose = Pose::rest(rig.bones.len());
        // root (loops add the root motion over the cycle)
        let rv = cx.val("root", tau);
        pose.root = rv.v3(|r| r.pos.as_ref().map(|p| p.0).unwrap_or(Vec3::ZERO)) + if clip.looped { rm * (tau / clip.length) } else { Vec3::ZERO };
        pose.yaw = rv.f(|r| r.ang.y).to_radians();
        let yq = Quat::from_rotation_y(pose.yaw);
        let seg = cx.seg(tau);
        let lead = cx.feels[seg.k1].lead;
        // the spine cascade: the hips lead, the chest follows by half, the head drags
        let pv = cx.val("pelvis", tau + lead);
        pose.hips = pv.v3(|r| r.offset) - Vec3::Y * pv.f(|r| r.drop);
        if let Some(b) = rig.role("pelvis") {
            pose.rot[b] = euler(pv.v3(|r| r.ang));
        }
        let cv = cx.val("chest", tau + lead * 0.5);
        let ca = cv.v3(|r| r.ang);
        if let Some(b) = rig.role("pelvis") {
            pose.rot[b] = Quat::from_rotation_x((ca.x * HINGE).to_radians()) * pose.rot[b];
        }
        let chest_at = |d: f32| {
            let c = cx.val("chest", tau + lead * 0.5 - d).v3(|r| r.ang);
            Vec3::new(c.x * (1.0 - HINGE), c.y, c.z)
        };
        spine_bend(rig, &mut pose, &chest_at, cx.feels[seg.k1].flow);
        let hv = cx.val("head", tau - cx.feels[seg.k1].lag);
        let neck = chain_of(rig, "neck");
        if let Some(b) = head {
            let a = hv.v3(|r| r.ang);
            match rig.shares("neck", neck.len()) {
                Some(sh) if neck.last() == Some(&b) => {
                    for (i, &k) in neck.iter().enumerate() {
                        // and up the neck: the head arrives last
                        let a = cx.val("head", tau - cx.feels[seg.k1].lag - cx.feels[seg.k1].flow * i as f32).v3(|r| r.ang);
                        pose.rot[k] *= euler(Vec3::new(a.x * sh[0][i], a.y * sh[1][i], a.z * sh[2][i]));
                    }
                }
                _ => pose.rot[b] *= euler(a),
            }
        }
        for role in &odeg {
            let d = cx.val(role, tau).v3(|r| r.odeg);
            if let Some(b) = rig.role(role) {
                pose.rot[b] *= Quat::from_euler(EulerRot::XYZ, d.x.to_radians(), d.y.to_radians(), d.z.to_radians());
            }
        }
        // fingers: curl and spread from the hand's target
        for (r, &b) in &rig.roles {
            if let Some(rest) = r.strip_prefix("finger.") {
                let side = rest.rsplit('.').next().unwrap_or("L");
                let hv = cx.val(&format!("hand.{side}"), tau);
                let (c, s) = (hv.f(|r| r.curl), hv.f(|r| r.spread));
                if c != 0.0 || s != 0.0 {
                    pose.rot[b] *= Quat::from_euler(EulerRot::XYZ, (-70.0 * c).to_radians(), 0.0, (12.0 * s).to_radians());
                }
            }
        }
        // the hand laws: a rest curl, tendons, a cupping palm, on what the clip wrote on the finger bones
        bound.hands(rig, &mut pose, &|role: &str| {
            let v = cx.val(role, tau);
            (v.v3(|r| r.odeg), v.a.as_ref().is_some_and(|r| r.plant) || v.b.as_ref().is_some_and(|r| r.plant))
        });
        if alive {
            bound.life(rig, &mut pose, tau, clip.fps, period, seed);
            let lid = cx.val("lid.mid.L", tau).v3(|r| r.odeg).x;
            bound.face(&mut pose, tau, clip.fps, if clip.looped { clip.length } else { total as f32 }, clip.looped, lid, seed);
        }
        let mut breath = None;
        for l in &layers {
            if l.get("kind").and_then(|x| x.as_str()) == Some("breathe") {
                let amount = l.get("amount").and_then(|x| x.as_f64()).unwrap_or(0.5) as f32;
                let rate = l.get("rate").and_then(|x| x.as_f64()).unwrap_or(16.0) as f32;
                let mut period = clip.fps * 60.0 / rate.max(1.0);
                if clip.looped {
                    period = clip.length / (clip.length / period).round().max(1.0);
                }
                breathe(rig, &mut pose, amount, TAU * tau / period);
                breath = Some((amount, TAU * tau / period));
            }
        }
        if let (None, true, Some(l)) = (breath, alive, laws.life) {
            // a clip without a breathe layer breathes all the same
            let mut per = clip.fps * 60.0 / l.rate.max(1.0);
            if clip.looped {
                per = clip.length / (clip.length / per).round().max(1.0);
            }
            breathe(rig, &mut pose, l.breath, TAU * tau / per);
            breath = Some((l.breath, TAU * tau / per));
        }
        if let Some(rl) = laws.ripple {
            // no limb moves alone: the trunk answers where the hands and the feet in the air are going. What the
            // clip already wrote the same way stays as it is
            let wr = rig.fk(&pose);
            let (auto, hip) = cx.ripple(&wr, pose.root, yq, tau, &rl);
            let fill = |auto: f32, wrote: f32| if wrote.abs() < 0.5 { auto } else if wrote * auto > 0.0 { (auto.abs() - wrote.abs()).max(0.0) * auto.signum() } else { 0.0 };
            let e = Vec3::new(fill(auto.x, ca.x), fill(auto.y, ca.y), fill(auto.z, ca.z));
            let hy = fill(hip, pv.f(|r| r.ang.y));
            let py = hy - rl.pelvis * e.y;
            if e.length() > 0.01 || py.abs() > 0.01 {
                spine_bend(rig, &mut pose, &|_| Vec3::new(e.x, e.y * (1.0 + rl.pelvis) - 0.7 * hy, e.z), 0.0);
                if let Some(b) = rig.role("pelvis") {
                    pose.rot[b] = Quat::from_rotation_y(py.to_radians()) * pose.rot[b];
                }
            }
        }
        // stage 1: legs, reach and balance
        let mut planted: Vec<(String, Vec3)> = vec![];
        let mut fixed: Vec<Ik> = vec![];
        let mut free: Vec<Ik> = vec![];
        let mut hold: Vec<usize> = vec![];
        let mut pinned: Vec<usize> = vec![];
        let mut goals = Goals { drop: true, ..Default::default() };
        if alive {
            goals.slack = 0.001 + 0.0025 * bound.pulse(tau, clip.fps, period, seed);
        }
        let w0 = rig.fk(&pose);
        let mut targets: Vec<(String, Vec3, bool)> = vec![];
        for role in limbs.iter().filter(|r| rig.contact(r).is_some() || r.starts_with("foot")) {
            if let Some((ik, sock)) = cx.limb(role, tau, &w0, pose.root, yq, &mut spots, &mut planted) {
                pinned.extend([ik.end, rig.bones[ik.end].parent.unwrap_or(ik.end), rig.bones[rig.bones[ik.end].parent.unwrap_or(ik.end)].parent.unwrap_or(ik.end)]);
                targets.push((role.clone(), ik.pos, sock));
                if planted.iter().any(|(r, _)| r == role) {
                    hold.extend(chain3(ik.end));
                    fixed.push(ik.clone());
                } else if sock {
                    hold.extend(chain3(ik.end));
                } else {
                    free.push(ik.clone());
                }
                goals.ik.push(ik);
            }
        }
        let pl = cx.val("pelvis", tau);
        if pl.a.as_ref().is_some_and(|r| r.plant) && pl.b.as_ref().is_some_and(|r| r.plant) {
            // a seat: the planted pelvis joins the support
            let p = w0.pos[rig.role("pelvis").unwrap_or(0)];
            let s = spots.entry("pelvis".into()).or_insert((Vec3::new(p.x, 0.0, p.z), true)).0;
            planted.push(("pelvis".into(), s));
        } else {
            spots.remove("pelvis");
        }
        for (role, s) in &planted {
            if role == "pelvis" {
                for d in [Vec2::new(0.18, 0.15), Vec2::new(-0.18, 0.15), Vec2::new(0.18, -0.15), Vec2::new(-0.18, -0.15)] {
                    goals.support.push(Vec2::new(s.x, s.z) + d * self_scale(k));
                }
            } else if let Some(c) = rig.contact(role) {
                for p in rig.sole(c, *s + Vec3::Y * rig.ankle_h(role), yq * rig.bones[c.bone].w_rest) {
                    goals.support.push(Vec2::new(p.x, p.z));
                }
                // toes carry weight too: the support reaches as far forward as they do
                let reach = rig.toe_reach(c);
                if reach > 0.0 {
                    for x in [c.lo.x, c.hi.x] {
                        let p = *s + yq * Vec3::new(x, 0.0, c.hi.z + reach);
                        goals.support.push(Vec2::new(p.x, p.z));
                    }
                }
            }
        }
        let st = &cx.states[seg.k];
        let off = st.off || cx.states[seg.k1].off;
        goals.balance = st.mode == 0 && !off;
        let info = solve::solve(rig, &mut pose, &goals);
        // the toes stay on the floor when the heel lifts: a foot that points down near the floor rolls over its
        // ball (the front edge of its sole box), and its toes lie flat
        for c in &rig.contacts {
            let right = c.role.ends_with(".R");
            let Some(toe) = rig.role(if right { "toe.R" } else { "toe.L" }) else { continue };
            // the ball of the foot hangs on the foot, or on the foot's arch bone
            let arch = rig.role(if right { "arch.R" } else { "arch.L" }).filter(|&a| rig.bones[a].parent == Some(c.bone) && rig.bones[toe].parent == Some(a));
            if rig.bones[toe].parent != Some(c.bone) && arch.is_none() {
                continue;
            }
            let w = rig.fk(&pose);
            let fwd = rig.dir(&w, c.bone, Vec3::Z);
            let near = 1.0 - ((w.pos[toe].y - rig.bones[toe].p_rest.y) / 0.07).clamp(0.0, 1.0);
            let k = ((-fwd.y) / 0.12).clamp(0.0, 1.0) * near;
            if k > 0.001 {
                let flat = Quat::from_rotation_y(fwd.x.atan2(fwd.z)) * rig.bones[toe].w_rest;
                rig.set_world(&mut pose, &w, toe, w.rot[toe].slerp(flat, k));
            }
            // a foot in the air that points down points all the way: the arch bends and the toes follow
            if let Some(a) = arch {
                let (_, v) = rig.split(c.bone, pose.rot[c.bone]);
                let point = ((v[0].to_degrees() - 15.0) / 40.0).clamp(0.0, 1.0) * (1.0 - near);
                if point > 0.001 {
                    pose.rot[a] = Quat::from_rotation_x((22.0 * point).to_radians()) * pose.rot[a];
                    pose.rot[toe] = Quat::from_rotation_x((25.0 * point).to_radians()) * pose.rot[toe];
                }
            }
        }
        if let Some(hb) = head {
            let w = rig.fk(&pose);
            let la = cx.val("head", tau - cx.feels[seg.k1].lag);
            let lt = |r: &RoleT| r.look.as_ref().map(|p| (cx.resolve(&w, pose.root, yq, "head", p, None), r.weight));
            let mut look = match (la.a.as_ref().and_then(lt), la.b.as_ref().and_then(lt)) {
                (Some((a, wa)), Some((b, wb))) => Some((a.lerp(b, la.e), wa + (wb - wa) * la.e)),
                (Some((a, wa)), None) => Some((a, wa * (1.0 - la.e))),
                (None, Some((b, wb))) => Some((b, wb * la.e)),
                (None, None) => None,
            };
            if look.is_none() {
                for l in &layers {
                    if l.get("kind").and_then(|x| x.as_str()) == Some("look_at") {
                        let sp = match l.get("target") {
                            Some(Value::String(s)) => (Vec3::ZERO, space(s)?),
                            Some(x) => (v3(x).unwrap_or(Vec3::ZERO) * k, space(l.get("space").and_then(|s| s.as_str()).unwrap_or("body"))?),
                            None => (Vec3::ZERO, Sp::Camera),
                        };
                        look = Some((cx.resolve(&w, pose.root, yq, "head", &sp, None), l.get("weight").and_then(|x| x.as_f64()).unwrap_or(0.5) as f32));
                    }
                }
            }
            if let Some((t, wt)) = look {
                let joints: Vec<usize> = if rig.shares("neck", neck.len()).is_some() { neck.iter().copied().filter(|&k| k != hb).collect() } else { vec![] };
                solve::look(rig, &mut pose, hb, chest, &joints, t, wt);
            }
        }
        // stage 2: hands (their rig: spaces see the solved legs), other reaches, look
        let w1 = rig.fk(&pose);
        let mut g2 = Goals::default();
        // a hand that holds on to another hand (a two-handed grip) is solved after it, against the pose that
        // hand's solve left. Two hands that hold on to each other have no order: they are solved together
        let hands: Vec<&String> = limbs.iter().filter(|r| rig.contact(r).is_none() && !r.starts_with("foot")).collect();
        let arm = |r: &str| -> Vec<usize> { rig.role(r).map(|end| [Some(end), rig.bones[end].parent].into_iter().flatten().collect()).unwrap_or_default() };
        let mut riders: Vec<&String> = vec![];
        for r in &hands {
            let moved: Vec<usize> = hands.iter().filter(|o| o.as_str() != r.as_str()).flat_map(|o| arm(o.as_str())).collect();
            if cx.rides_on(r.as_str(), tau, &moved) {
                riders.push(*r);
            }
        }
        if riders.len() == hands.len() {
            riders.clear();
        }
        // the collar bones go with the arms: a shoulder rises as its hand's goal rises and comes forward as it
        // reaches. It is set from where the hand is going, before the arm is solved, so the arm is solved once.
        // A clip that turns a collar bone itself keeps what it wrote
        let shrug = |pose: &mut Pose, role: &str, goal: Vec3, w: &World| {
            let (side, sx) = if role.ends_with(".R") { ("R", -1.0f32) } else { ("L", 1.0) };
            let (Some(cl), Some(up), Some(ch)) = (rig.role(&format!("clavicle.{side}")), rig.role(&format!("upperarm.{side}")), chest) else { return };
            if !role.starts_with("hand.") || odeg.iter().any(|r| r == &format!("clavicle.{side}")) {
                return;
            }
            let u = (goal - w.pos[up]).normalize_or_zero();
            let (lift, fwd) = (u.dot(rig.dir(w, ch, Vec3::Y)), u.dot(rig.dir(w, ch, Vec3::Z)));
            let s = ((lift + 0.35) / 1.35).clamp(0.0, 1.0);
            pose.rot[cl] *= Quat::from_euler(EulerRot::XYZ, 0.0, (-sx * 12.0 * fwd.clamp(-0.6, 1.0)).to_radians(), (sx * 26.0 * s * s * (3.0 - 2.0 * s)).to_radians());
        };
        for role in &hands {
            if riders.contains(role) {
                continue;
            }
            if let Some((mut ik, sock)) = cx.limb(role.as_str(), tau, &w1, pose.root, yq, &mut spots, &mut planted) {
                if planted.iter().any(|(r, _)| r.as_str() == role.as_str()) {
                    hold.extend(chain3(ik.end));
                    fixed.push(ik.clone());
                } else if sock {
                    hold.extend(chain3(ik.end));
                } else {
                    if alive {
                        // a reaching hand is never nailed to a point in the air
                        ik.pos += bound.goal_drift(ik.end, tau, clip.fps, period, seed);
                    }
                    free.push(ik.clone());
                }
                shrug(&mut pose, role.as_str(), ik.pos, &w1);
                pinned.extend([ik.end, rig.bones[ik.end].parent.unwrap_or(ik.end), rig.bones[rig.bones[ik.end].parent.unwrap_or(ik.end)].parent.unwrap_or(ik.end)]);
                targets.push((role.to_string(), ik.pos, sock));
                g2.ik.push(ik);
            }
        }
        solve::solve(rig, &mut pose, &g2);
        let mut g3 = Goals::default();
        if !riders.is_empty() {
            let w2 = rig.fk(&pose);
            for role in &riders {
                if let Some((ik, sock)) = cx.limb(role.as_str(), tau, &w2, pose.root, yq, &mut spots, &mut planted) {
                    // a hand that holds on to the other hand: both arms keep the grip exactly as it was solved
                    hold.extend(chain3(ik.end));
                    for k in &free {
                        if hand_tree.iter().any(|(h, _)| *h == k.end) {
                            hold.extend(chain3(k.end));
                        }
                    }
                    shrug(&mut pose, role.as_str(), ik.pos, &w2);
                    pinned.extend([ik.end, rig.bones[ik.end].parent.unwrap_or(ik.end), rig.bones[rig.bones[ik.end].parent.unwrap_or(ik.end)].parent.unwrap_or(ik.end)]);
                    targets.push((role.to_string(), ik.pos, sock));
                    g3.ik.push(ik);
                }
            }
            solve::solve(rig, &mut pose, &g3);
        }
        if let Some((amt, ph)) = breath {
            for side in ["L", "R"] {
                // the elbow gives with the breath, the way it bends (a straight arm never bends backward)
                add_rot(rig, &mut pose, &format!("forearm.{side}"), -1.2 * amt * (1.0 + (ph - 0.6).sin()), 0.0);
            }
        }
        for role in &others {
            let v = cx.val(role, tau);
            let w = rig.fk(&pose);
            let pa = v.a.as_ref().and_then(|r| r.pos.as_ref().map(|p| cx.resolve(&w, pose.root, yq, role, p, r.reach)));
            let pb = v.b.as_ref().and_then(|r| r.pos.as_ref().map(|p| cx.resolve(&w, pose.root, yq, role, p, r.reach)));
            let Some(end) = rig.role(role) else { continue };
            let t = match (pa, pb) {
                (Some(a), Some(b)) => a.lerp(b, v.e),
                (Some(a), None) => a.lerp(w.pos[end], v.e),
                (None, Some(b)) => w.pos[end].lerp(b, v.e),
                (None, None) => continue,
            };
            solve::ccd(rig, &mut pose, end, t, 3, 6);
        }
        // secondary: springs (planted feet are pinned; a hand that holds on to something keeps its fingers still)
        let mut pinned_s: Vec<usize> = planted.iter().filter_map(|(r, _)| rig.role(r)).collect();
        for (h, all) in &hand_tree {
            if hold.contains(h) {
                pinned_s.extend(all.iter().copied());
            }
        }
        springs.step(rig, &mut pose, dt, &|b| if pinned_s.contains(&b) { 0.0 } else { 1.0 });
        let at_key = (tau.rem_euclid(clip.length.max(1.0)) - cx.ts[seg.k]).abs() < 1e-3 || (!clip.looped && (tau - cx.ts[seg.k]).abs() < 1e-3);
        let set: Vec<(String, Vec3, bool)> = if at_key { targets.iter().filter(|(role, _, _)| cx.states[seg.k].roles.get(role).is_some_and(|r| r.set && !r.plant)).cloned().collect() } else { vec![] };
        raws.push(Raw { pose, plants: planted, off, mode: st.mode, beat: seg.k, balance_cm: info.out_cm, fixed, free, hold, set });
    }
    // the finish. Over the whole run: the cushion (no dead stops) and one-frame spikes out. Then frame by frame:
    // the plants are solved again (so nothing above has moved a planted foot), the hard locks, a reaching limb that
    // was turned back is aimed again, and the helper bones follow last
    let mut poses: Vec<Pose> = raws.iter().map(|r| r.pose.clone()).collect();
    let holds: Vec<Vec<usize>> = raws.iter().map(|r| r.hold.clone()).collect();
    let mut held: Vec<Vec<Held>> = vec![vec![]; raws.len()];
    if n > 1 {
        bound.cushion(rig, &mut poses, &holds);
        bound.unflip(&mut poses, &holds, &mut held);
    }
    for (g, raw) in raws.iter().enumerate().skip(keep0) {
        let mut pose = poses[g].clone();
        for ik in &raw.fixed {
            solve::two_bone(rig, &mut pose, ik);
        }
        let limit = bound.soft(rig, &pose);
        let reach_b: Vec<usize> = raw.free.iter().flat_map(|ik| chain3(ik.end)).collect();
        let mut hd = std::mem::take(&mut held[g]);
        let turned = bound.lock(rig, &mut pose, &raw.hold, &reach_b, &mut hd);
        if !turned.is_empty() {
            for ik in raw.free.iter().filter(|ik| chain3(ik.end).iter().any(|b| turned.contains(b))) {
                bound.reaim(rig, &mut pose, ik);
            }
            bound.lock(rig, &mut pose, &raw.hold, &reach_b, &mut vec![]);
        }
        bound.floor(rig, &mut pose, &raw.plants, &mut hd);
        rig.drive(&mut pose);
        let shift = if clip.looped { rm * 2.0 } else { Vec3::ZERO };
        let f = g - keep0;
        if !raw.set.is_empty() {
            let w = rig.fk(&pose);
            for (role, t, sock) in &raw.set {
                if let Some(b) = rig.role(role) {
                    reach.push(Reach { frame: f, role: role.clone(), err: (w.pos[b] - *t).length(), socket: *sock });
                }
            }
        }
        pose.root -= shift;
        frames.push(Frame { pose, plants: raw.plants.iter().map(|(r, s)| (r.clone(), *s - shift)).collect(), off: raw.off, mode: raw.mode, limit, beat: raw.beat, balance_cm: raw.balance_cm, held: hd });
    }
    let mut events = vec![];
    for b in &clip.beats {
        for e in &b.events {
            events.push((b.t.round() as usize, e.clone()));
        }
    }
    Ok(Baked {
        name: clip.name.clone(),
        rig: rig.file.name.clone(),
        fps: clip.fps,
        looped: clip.looped,
        root_motion: rm,
        frames,
        events,
        beats: clip.beats.iter().map(|b| (b.t, b.name.clone())).collect(),
        reach,
        set: clip.set.iter().map(|(c, s)| (*c * k, *s * k)).collect(),
        warnings: warn.into_iter().collect(),
    })
}

fn self_scale(k: f32) -> f32 {
    k.clamp(0.5, 1.5)
}

/// Load and bake a beats file
pub fn bake_file(rig: &Rig, path: &Path) -> Result<Baked, String> {
    bake(rig, &Clip::load(path)?)
}
