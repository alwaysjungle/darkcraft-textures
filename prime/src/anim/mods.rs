//! Joint-mods (docs/ANIMATION_KIT.md "joint-mod"): live changes to the joints of a figure that is playing a
//! clip, set from outside while it plays (GOAL's `joint-mod`). A head that looks at whoever speaks, a hand that
//! reaches for a thing that moves, a wheel that spins. Each one has a mode:
//!
//!   look-at   the bone's front turns toward a point, another figure's bone or the camera (a head shares the
//!             turn with its neck and chest; `max` is the furthest it will turn)
//!   reach     a hand or a foot goes to a point (two-bone solve), by `weight`
//!   rotate    degrees added on top of the clip
//!   set       the bone is put at these degrees instead of the clip's
//!   spin      degrees a second, added and kept turning
//!
//! A joint-mod blends in and out over `blend` seconds. After the joint-mods of a frame the lessons' hard locks run
//! on the pose (laws.rs): what a joint-mod asks past a hinge or a range is not given. A bone that is `set` still
//! drifts a hair, so a joint-mod cannot freeze a living joint.
use super::laws::{Bound, Laws};
use super::rig::{Pose, Rig};
use super::solve::{self, Ik};
use bevy::math::{EulerRot, Quat, Vec3};
use serde_json::{json, Value};

pub const MODES: &str = "look-at, reach, rotate, set, spin";

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Look,
    Reach,
    Rotate,
    Set,
    Spin,
}

/// What a look-at or a reach aims at
#[derive(Clone, Debug, PartialEq)]
pub enum Aim {
    None,
    /// a place in the world
    Point(Vec3),
    /// another playing figure's bone, by the figure's name and the bone's role
    Figure(String, String),
    Camera,
}

#[derive(Clone, Debug)]
pub struct JointMod {
    pub id: String,
    pub role: String,
    pub mode: Mode,
    pub aim: Aim,
    pub deg: Vec3,
    pub weight: f32,
    pub blend: f32,
    pub max: f32,
    /// set to fade out; the joint-mod is dropped when its weight has reached 0
    pub off: bool,
    w: f32,
    at: Option<Vec3>,
    turn: Vec3,
}

fn v3(v: &Value) -> Option<Vec3> {
    let a = v.as_array()?;
    Some(Vec3::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32))
}

impl JointMod {
    /// A new joint-mod from `{id, role, mode, target, deg, weight, blend, max}`, or `old` with the keys given changed
    pub fn parse(p: &Value, old: Option<&JointMod>) -> Result<JointMod, String> {
        let id = p.get("id").and_then(|x| x.as_str()).ok_or("id: a name for this joint-mod (\"aim\", \"wave\"), to change it or switch it off later")?.to_string();
        let mut m = match old {
            Some(o) => o.clone(),
            None => JointMod { id, role: String::new(), mode: Mode::Rotate, aim: Aim::None, deg: Vec3::ZERO, weight: 1.0, blend: 0.25, max: 70.0, off: false, w: 0.0, at: None, turn: Vec3::ZERO },
        };
        m.off = false;
        if let Some(r) = p.get("role").and_then(|x| x.as_str()) {
            m.role = r.to_string();
        }
        if let Some(s) = p.get("mode").and_then(|x| x.as_str()) {
            m.mode = match s {
                "look-at" | "look" => Mode::Look,
                "reach" | "ik" => Mode::Reach,
                "rotate" | "add" => Mode::Rotate,
                "set" => Mode::Set,
                "spin" => Mode::Spin,
                _ => return Err(format!("mode \"{s}\": {MODES}")),
            };
        }
        if let Some(t) = p.get("target") {
            m.aim = match t {
                Value::String(s) if s == "camera" => Aim::Camera,
                Value::Object(o) => Aim::Figure(o.get("name").and_then(|x| x.as_str()).ok_or("target: {name: a playing figure, role: one of its bones}")?.to_string(), o.get("role").and_then(|x| x.as_str()).unwrap_or("head").to_string()),
                x => Aim::Point(v3(x).ok_or("target: [x, y, z] in the world, \"camera\", or {name, role} for another figure's bone")?),
            };
        }
        if let Some(d) = p.get("deg") {
            m.deg = v3(d).ok_or("deg: [x, y, z] degrees")?;
        }
        let num = |k: &str| p.get(k).and_then(|x| x.as_f64()).map(|x| x as f32);
        if let Some(x) = num("weight") {
            m.weight = x.clamp(0.0, 1.0);
        }
        if let Some(x) = num("blend") {
            m.blend = x.max(0.0);
        }
        if let Some(x) = num("max") {
            m.max = x.clamp(1.0, 180.0);
        }
        if m.role.is_empty() {
            return Err("role: the bone this joint-mod turns (head, chest, hand.R, eye.L, digit.index.1.L ...)".into());
        }
        if matches!(m.mode, Mode::Look | Mode::Reach) && m.aim == Aim::None {
            return Err(format!("target: a {} needs something to aim at: [x, y, z], \"camera\" or {{name, role}}", if m.mode == Mode::Look { "look-at" } else { "reach" }));
        }
        if m.mode == Mode::Reach && !(m.role.starts_with("hand.") || m.role.starts_with("foot.")) {
            return Err(format!("reach works on a hand or a foot, and {} is neither", m.role));
        }
        Ok(m)
    }

    pub fn json(&self) -> Value {
        let mode = match self.mode {
            Mode::Look => "look-at",
            Mode::Reach => "reach",
            Mode::Rotate => "rotate",
            Mode::Set => "set",
            Mode::Spin => "spin",
        };
        let target = match &self.aim {
            Aim::None => Value::Null,
            Aim::Point(p) => json!([p.x, p.y, p.z]),
            Aim::Figure(n, r) => json!({"name": n, "role": r}),
            Aim::Camera => json!("camera"),
        };
        json!({"id": self.id, "role": self.role, "mode": mode, "target": target, "deg": [self.deg.x, self.deg.y, self.deg.z], "weight": self.weight, "blend": self.blend, "max": self.max, "now": (self.w * 100.0).round() / 100.0, "off": self.off})
    }
}

fn xyz(d: Vec3) -> Quat {
    Quat::from_euler(EulerRot::XYZ, d.x.to_radians(), d.y.to_radians(), d.z.to_radians())
}

/// One frame of a figure's joint-mods on its pose. `find`: where an aim is, in the figure's own space (the world
/// less the figure's origin). `time`: seconds, for the drift of a bone that is set. Returns how many are at work
pub fn apply(rig: &Rig, pose: &mut Pose, mods: &mut Vec<JointMod>, dt: f32, time: f32, find: &dyn Fn(&Aim) -> Option<Vec3>) -> usize {
    if mods.is_empty() {
        return 0;
    }
    let bound = Bound::new(&Laws::current(), rig);
    let mut touched: Vec<usize> = vec![];
    let mut reach: Vec<usize> = vec![];
    let chest = rig.role("chest");
    let neck: Vec<usize> = rig.file.chains.get("neck").map(|c| c.iter().filter_map(|n| rig.bones.iter().position(|b| &b.name == n)).collect()).unwrap_or_default();
    for m in mods.iter_mut() {
        let goal = if m.off { 0.0 } else { m.weight };
        let rate = if m.blend > 0.001 { dt / m.blend } else { 1.0 };
        m.w += (goal - m.w).clamp(-rate, rate);
        if m.w <= 0.0 {
            continue;
        }
        let Some(b) = rig.role(&m.role) else { continue };
        match m.mode {
            Mode::Rotate => {
                pose.rot[b] *= xyz(m.deg * m.w);
                touched.push(b);
            }
            Mode::Set => {
                pose.rot[b] = pose.rot[b].slerp(xyz(m.deg) * bound.tremor(b, time), m.w);
                touched.push(b);
            }
            Mode::Spin => {
                m.turn += m.deg * dt;
                m.turn = Vec3::new(m.turn.x.rem_euclid(360.0), m.turn.y.rem_euclid(360.0), m.turn.z.rem_euclid(360.0));
                pose.rot[b] *= xyz(m.turn);
                touched.push(b);
            }
            Mode::Look | Mode::Reach => {
                let Some(t) = find(&m.aim) else { continue };
                // the aim is followed smoothly, so a target that jumps does not snap the joint
                let k = 1.0 - (-dt / 0.12).exp();
                let at = match m.at {
                    Some(a) => a.lerp(t, k),
                    None => t,
                };
                m.at = Some(at);
                let w = rig.fk(pose);
                if m.mode == Mode::Look {
                    let fwd = rig.dir(&w, b, Vec3::Z);
                    let ang = fwd.angle_between(at - w.pos[b]).to_degrees();
                    let wt = m.w * if ang > m.max { m.max / ang.max(1e-3) } else { 1.0 };
                    if neck.last() == Some(&b) {
                        let joints: Vec<usize> = neck.iter().copied().filter(|&k| k != b).collect();
                        solve::look(rig, pose, b, chest, &joints, at, wt);
                        touched.extend(joints);
                        touched.extend(chest);
                    } else {
                        let q = Quat::IDENTITY.slerp(solve::swing(fwd, at - w.pos[b]), wt.clamp(0.0, 1.0));
                        rig.set_world(pose, &w, b, q * w.rot[b]);
                    }
                    touched.push(b);
                } else {
                    let Some(lo) = rig.bones[b].parent else { continue };
                    let Some(up) = rig.bones[lo].parent else { continue };
                    let leg = m.role.starts_with("foot.");
                    let side = if m.role.ends_with(".R") { -1.0 } else { 1.0 };
                    let pd = if leg { Vec3::new(0.12 * side, 0.0, 1.0) } else { Vec3::new(0.5 * side, -0.45, -0.55) }.normalize();
                    let to = w.pos[b].lerp(at, m.w.clamp(0.0, 1.0));
                    let pole = (w.pos[up] + to) * 0.5 + Quat::from_rotation_y(pose.yaw) * pd * 0.5;
                    solve::two_bone(rig, pose, &Ik { end: b, pos: to, rot: None, pole, hinge: if leg { Vec3::X } else { Vec3::NEG_X }, rot_w: 0.0, soft: 0.06 });
                    touched.extend([b, lo, up]);
                    reach.extend([b, lo, up]);
                }
            }
        }
    }
    let live = mods.iter().filter(|m| m.w > 0.0).count();
    mods.retain(|m| !(m.off && m.w <= 0.0));
    if touched.is_empty() {
        return live;
    }
    // the lessons' hard locks hold a live joint as they hold a baked one
    bound.lock(rig, pose, &[], &reach, &mut vec![]);
    // the helper bones of what was turned follow again
    rig.drive_from(pose, &touched);
    live
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::api::load_rig;

    #[test]
    fn a_look_at_turns_the_head_and_no_further_than_its_range() {
        let rig = load_rig("mannequin").unwrap();
        let head = rig.role("head").unwrap();
        let mut pose = Pose::rest(rig.bones.len());
        let mut mods = vec![JointMod::parse(&json!({"id": "aim", "role": "head", "mode": "look-at", "target": [3.0, 1.6, 0.5], "blend": 0, "max": 170}), None).unwrap()];
        apply(&rig, &mut pose, &mut mods, 1.0 / 60.0, 0.0, &|a| match a {
            Aim::Point(p) => Some(*p),
            _ => None,
        });
        let w = rig.fk(&pose);
        let fwd = rig.dir(&w, head, Vec3::Z);
        assert!(fwd.x > 0.5, "the head turns to its left, toward the target: {fwd}");
        // the head's own turn stays inside the rig's range (80 degrees), whatever the target asks
        let (_, v) = rig.split(head, pose.rot[head]);
        assert!(v[1].to_degrees().abs() < 80.5, "{}", v[1].to_degrees());
    }

    #[test]
    fn a_joint_mod_cannot_bend_an_elbow_backward() {
        let rig = load_rig("mannequin").unwrap();
        let i = rig.role("forearm.L").unwrap();
        let mut pose = Pose::rest(rig.bones.len());
        let mut mods = vec![JointMod::parse(&json!({"id": "bad", "role": "forearm.L", "mode": "set", "deg": [50, 0, 0], "blend": 0}), None).unwrap()];
        apply(&rig, &mut pose, &mut mods, 1.0 / 60.0, 0.0, &|_| None);
        let q = pose.rot[i];
        let q = if q.w < 0.0 { -q } else { q };
        let back = 2.0 * (-q.x).atan2(q.w);
        assert!(back.to_degrees() > -0.5, "{}", back.to_degrees());
    }

    #[test]
    fn a_joint_mod_fades_out_and_is_dropped() {
        let rig = load_rig("mannequin").unwrap();
        let mut pose = Pose::rest(rig.bones.len());
        let mut mods = vec![JointMod::parse(&json!({"id": "a", "role": "chest", "mode": "rotate", "deg": [0, 20, 0], "blend": 0.1}), None).unwrap()];
        for _ in 0..12 {
            apply(&rig, &mut pose, &mut mods, 1.0 / 60.0, 0.0, &|_| None);
        }
        assert_eq!(mods.len(), 1);
        mods[0].off = true;
        for _ in 0..12 {
            apply(&rig, &mut pose, &mut mods, 1.0 / 60.0, 0.0, &|_| None);
        }
        assert!(mods.is_empty());
        assert!(JointMod::parse(&json!({"id": "x", "role": "head", "mode": "look-at"}), None).unwrap_err().contains("needs something to aim at"));
    }
}
