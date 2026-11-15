//! KATA's anatomy in the engine (engine/ea_kata/KATA.md 4.5): what a figure's body is, and the hard clamp on
//! what joint-mods add.
//!
//! Every figure with a KATA body has an ENVELOPE (ea_kata `anat::Envelope`): for each joint its kind (a hinge
//! bends about one axis only), its range, made from the human tables and the rig's own limits. The clip's
//! own pose is the animator's and goes through as it is. What a JOINT-MOD adds on top is held to the
//! envelope, every frame, before the bones are drawn: a link that joint-mods turned to outside it is put
//! back on its edge (`Figure::hold_mods`, called by play.rs right after the joint-mods are applied). When a
//! joint-mod is GIVEN the reply says what the anatomy makes of it (`verdict`), and `anim.anat.check` asks
//! that without giving it.
//!
//! Methods (kata.rs sends them here): `anim.anat`, `anim.anat.joint`, `anim.anat.fit`, `anim.anat.check`.
//!
//! NOT WIRED YET, and said so in the replies: writing a body number (`skel :stature 1.75`), narrowing one
//! joint's range, `anim.anat.hand` (the Lisp word mano) and `anim.export`. Finger bones are not in the
//! body's envelope: a joint-mod on a finger is not judged here (the hand solver keeps its own ranges).
use super::kata::{r, Figure};
use super::mods::{self, JointMod, Mode};
use super::rig::{Pose, Rig};
use ea_kata::anat::{Anat, Sex, Verdict};
use ea_kata::geom;
use ea_kata::spec::Joint;
use serde_json::{json, Value};

/// A link counts as turned by the joint-mods when it is this far (radians) from where the clip has it
const TURNED: f64 = 2e-4;

impl Figure {
    /// The links that joint-mods turned (`after` against `before`) to further outside the envelope than the
    /// clip itself is there: (link, the verdict on where it now is, the turn it is held to). A clip may be a
    /// degree or two outside by itself; that much is the animator's and stays, so the hold has no jump in it
    /// when a joint-mod comes in or goes out.
    fn judge_mods(&self, rig: &Rig, before: &Pose, after: &Pose) -> Vec<(usize, Verdict, geom::Q4)> {
        let (a, b) = (self.body.read(rig, before), self.body.read(rig, after));
        let mut out = Vec::new();
        for i in 1..a.rot.len().min(b.rot.len()).min(self.body.human.links.len()) {
            if geom::qangle(a.rot[i], b.rot[i]) <= TURNED {
                continue;
            }
            let role = &self.body.human.links[i].name;
            let now = self.body.env.check_turn(role, b.rot[i]);
            if now.ok {
                continue;
            }
            let own = self.body.env.check_turn(role, a.rot[i]).over_deg;
            if now.over_deg > own + 0.01 {
                let to = if own > 0.0 { geom::qslerp(now.clamped, b.rot[i], (own / now.over_deg).clamp(0.0, 1.0)) } else { now.clamped };
                out.push((i, now, to));
            }
        }
        out
    }

    /// The hard clamp. `before` is the pose without the joint-mods, `after` the pose with them: every link
    /// they turned to outside the envelope is put back on its edge (or as far out as the clip itself is
    /// there). Returns how many were. A pose the joint-mods left inside the envelope is not touched at all.
    pub fn hold_mods(&self, rig: &Rig, before: &Pose, after: &mut Pose) -> usize {
        let out = self.judge_mods(rig, before, after);
        if out.is_empty() {
            return 0;
        }
        let mut held = self.body.read(rig, after);
        for (i, _, to) in &out {
            held.rot[*i] = *to;
        }
        self.body.write(rig, after, &held, None);
        out.len()
    }

    /// What the anatomy makes of one joint-mod, were it added in full to `pose`: `{ok, why, hint, clamped}`.
    /// A joint-mod that aims at something (look-at, reach) depends on where that thing is, so it is not
    /// judged when it is given: it is held every frame like the rest.
    pub fn verdict(&self, rig: &Rig, pose: &Pose, m: &JointMod) -> Value {
        if !matches!(m.mode, Mode::Rotate | Mode::Set) {
            return json!({"ok": true, "why": "", "hint": "", "clamped": [], "note": "a joint-mod that aims at something is held to the anatomy every frame, where its target has it then"});
        }
        if rig.role(&m.role).is_some() && self.body.human.find(&m.role).is_none() {
            return json!({"ok": true, "why": "", "hint": "", "clamped": [], "note": format!("{} is no part of the body's envelope (the body has: {}); it is not judged", m.role, self.body.human.links.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(" "))});
        }
        let mut with = pose.clone();
        let mut one = vec![m.clone()];
        one[0].off = false;
        // a long frame: the joint-mod is in at its full weight
        mods::apply(rig, &mut with, &mut one, 1.0e4, 0.0, &|_| None);
        let out = self.judge_mods(rig, pose, &with);
        let name = |i: usize| self.body.human.links[i].name.clone();
        json!({
            "ok": out.is_empty(),
            "why": out.iter().map(|(_, v, _)| v.why.clone()).collect::<Vec<_>>().join("; "),
            "hint": out.iter().map(|(_, v, _)| v.hint.clone()).filter(|h| !h.is_empty()).collect::<Vec<_>>().join("; "),
            "clamped": out.iter().map(|(i, v, _)| json!({"role": name(*i), "over_deg": r(v.over_deg, 1)})).collect::<Vec<_>>(),
        })
    }

    /// `anim.anat.check`: `{mod: {id, role, mode, deg, ..}}` judged against the figure as it stands in `pose`
    pub fn anat_check(&self, rig: &Rig, pose: &Pose, p: &Value) -> Result<Value, String> {
        let m = JointMod::parse(p.get("mod").ok_or("mod: the joint-mod to look at, {id, role, mode, deg, ..}")?, None)?;
        if rig.role(&m.role).is_none() {
            return Err(format!("the rig {} has no bone with the role {} (rig.describe lists its roles)", rig.file.name, m.role));
        }
        Ok(self.verdict(rig, pose, &m))
    }

    fn joint_json(&self, i: usize) -> Value {
        let link = &self.body.human.links[i];
        let Some(j) = self.body.env.joint(&link.name) else { return Value::Null };
        let deg = |x: f64| r(x.to_degrees(), 1);
        let range = if j.kind == "hinge" { json!([deg(j.range[0][0]), deg(j.range[0][1])]) } else { json!({"x": [deg(j.range[0][0]), deg(j.range[0][1])], "y": [deg(j.range[1][0]), deg(j.range[1][1])], "z": [deg(j.range[2][0]), deg(j.range[2][1])]}) };
        let axis = match link.joint {
            Joint::Hinge { axis } => json!([r(axis[0], 3), r(axis[1], 3), r(axis[2], 3)]),
            _ => Value::Null,
        };
        let strength = self.tracker.muscle(i).map(|m| r(m.strength, 0));
        json!({"role": link.name, "kind": j.kind, "axis": axis, "range": range, "strength_nm": strength})
    }

    /// `anim.anat`: the body (stature, mass, segments, joints), or with `key` one of its numbers
    pub fn anat(&self, p: &Value) -> Result<Value, String> {
        let a = &self.body.anat;
        if let Some(key) = p.get("key").and_then(|k| k.as_str()) {
            if p.get("value").is_some_and(|v| !v.is_null()) {
                return Err(format!("changing a body's numbers while it plays is not wired into the engine yet ({key} stays {}): the body is made from the rig's own proportions when the figure is made", a.get(key).map(|v| r(v, 4).to_string()).unwrap_or_else(|| "unknown".into())));
            }
            let v = a.get(key).ok_or_else(|| format!("the anatomy has no number called {key}. Its numbers: stature mass sex, a segment's share such as len.thigh, a range end such as range.shin.L.x.hi, a strength such as strength.shin.L ({} in all)", Anat::keys().len()))?;
            return Ok(json!({"key": key, "value": r(v, 5)}));
        }
        let spec = &self.body.human;
        let (mut segments, mut joints) = (serde_json::Map::new(), serde_json::Map::new());
        for (i, l) in spec.links.iter().enumerate() {
            segments.insert(l.name.clone(), json!({"length_m": r(geom::dist(l.anchor, l.end), 3), "mass_kg": r(l.mass, 2)}));
            if i > 0 {
                joints.insert(l.name.clone(), self.joint_json(i));
            }
        }
        Ok(json!({"anat": {
            "stature_m": r(a.stature, 3),
            "mass_kg": r(spec.mass, 1),
            "sex": if a.sex == Sex::Male { "male" } else { "female" },
            "links": spec.links.len(),
            "segments": segments,
            "joints": joints,
            "notes": self.body.notes,
        }}))
    }

    /// `anim.anat.joint`: one joint of the envelope
    pub fn anat_joint(&self, p: &Value) -> Result<Value, String> {
        let role = p.get("role").and_then(|v| v.as_str()).ok_or("role: the joint's bone, like \"forearm.R\"")?;
        let i = self.body.human.find(role).filter(|i| *i > 0).ok_or_else(|| {
            format!("the body has no joint called {role}; its joints are: {}", self.body.human.links.iter().skip(1).map(|l| l.name.as_str()).collect::<Vec<_>>().join(" "))
        })?;
        if ["range", "strength"].iter().any(|k| p.get(*k).is_some_and(|v| !v.is_null())) {
            return Err(format!("narrowing a joint through the anatomy is not wired into the engine yet; (joint-mod name \"limit.{role}\" :role \"{role}\" :mode \"limit\" :range [lo hi]) and :mode \"muscle\" are the way"));
        }
        Ok(json!({ "joint": self.joint_json(i) }))
    }

    /// `anim.anat.fit`: how the rig's proportions sit against a human of its height
    pub fn anat_fit(&self) -> Value {
        let fit = &self.body.env.fit;
        let segments: serde_json::Map<String, Value> = fit.rows.iter().map(|row| (row.role.clone(), json!({"ratio": r(row.ratio, 3), "off_pct": r(row.off_pct, 1)}))).collect();
        json!({"fit": {"score": r(fit.score, 2), "notes": fit.notes, "segments": segments}})
    }
}
