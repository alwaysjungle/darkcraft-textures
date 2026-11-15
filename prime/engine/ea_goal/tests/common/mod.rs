//! Shared by the test files: a stand-in for the engine that records every call and answers with
//! replies shaped like the real ones, and a JSON comparison that names the first difference.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use ea_goal::{Host, HostError, Interp, Json, Value};

/// Every call the Lisp made, oldest first: (method, params).
pub type Calls = Rc<RefCell<Vec<(String, Json)>>>;

/// A host that records calls and answers from a function.
pub struct Mock {
    pub calls: Calls,
    pub reply: Box<dyn FnMut(&str, &Json) -> Result<Json, HostError>>,
}

impl Host for Mock {
    fn call(&mut self, method: &str, params: Json) -> Result<Json, HostError> {
        self.calls.borrow_mut().push((method.to_string(), params.clone()));
        (self.reply)(method, &params)
    }

    fn describe(&self) -> String {
        String::from("a test double")
    }
}

/// An interpreter (language plus vocabulary) wired to a mock that answers with `reply`.
pub fn engine_with(reply: impl FnMut(&str, &Json) -> Result<Json, HostError> + 'static) -> (Interp, Calls) {
    let calls: Calls = Rc::new(RefCell::new(Vec::new()));
    let mut it = Interp::new();
    it.set_host(Box::new(Mock { calls: calls.clone(), reply: Box::new(reply) }));
    (it, calls)
}

/// An interpreter wired to a mock that behaves like the engine with its mannequin rig, and that remembers
/// what the KATA words set (figures, physics, targets, props, muscles, hands, gait, anatomy, the clock).
pub fn engine() -> (Interp, Calls) {
    let mut kata = Kata::new();
    engine_with(move |method, params| kata.reply(method, params))
}

/// An interpreter wired to a mock that also remembers which players exist, as the engine does: `anim.play`
/// for a player that is already there answers `{entity, name, switched, frames}` and spawns nothing.
pub fn engine_with_players() -> (Interp, Calls) {
    let mut players: Vec<String> = Vec::new();
    engine_with(move |method, params| {
        if method == "anim.play" && !matches!(params.get("events"), Some(Json::Bool(true))) {
            let name = text_of(params, "name").unwrap_or_else(|| String::from("anim"));
            if matches!(params.get("stop"), Some(Json::Bool(true))) {
                players.retain(|p| p != &name);
            } else if players.contains(&name) {
                let clip = text_of(params, "clip").unwrap_or_default();
                return Ok(j(&format!(r#"{{"entity": 4294967311, "name": "{name}", "switched": "{clip}", "frames": 21}}"#)));
            } else {
                players.push(name);
            }
        }
        standard_reply(method, params)
    })
}

pub fn j(text: &str) -> Json {
    match Json::parse(text) {
        Ok(v) => v,
        Err(e) => panic!("test JSON does not parse: {e}\n{text}"),
    }
}

fn text_of(params: &Json, key: &str) -> Option<String> {
    match params.get(key) {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

/// What `rig.describe {"rig": "mannequin"}` answers (shape and names from the engine; the numbers are stand-ins).
pub fn mannequin() -> Json {
    j(r#"{
      "name": "mannequin", "source": "assets/characters/mannequin.glb", "bones": 16, "height_m": 1.75, "leg_m": 0.93,
      "roles": {
        "pelvis": {"bone": "Hips", "rest": [0.0, 0.93, 0.0]}, "spine": {"bone": "Spine", "rest": [0.0, 1.05, 0.0]},
        "chest": {"bone": "Chest", "rest": [0.0, 1.25, 0.0]}, "head": {"bone": "Head", "rest": [0.0, 1.55, 0.0]},
        "upperarm.L": {"bone": "LeftUpperArm", "rest": [0.25, 1.42, 0.0]}, "upperarm.R": {"bone": "RightUpperArm", "rest": [-0.25, 1.42, 0.0]},
        "forearm.L": {"bone": "LeftForearm", "rest": [0.45, 1.42, 0.0]}, "forearm.R": {"bone": "RightForearm", "rest": [-0.45, 1.42, 0.0]},
        "hand.L": {"bone": "LeftHand", "rest": [0.7, 1.42, 0.0]}, "hand.R": {"bone": "RightHand", "rest": [-0.7, 1.42, 0.0]},
        "thigh.L": {"bone": "LeftThigh", "rest": [0.1, 0.9, 0.0]}, "thigh.R": {"bone": "RightThigh", "rest": [-0.1, 0.9, 0.0]},
        "shin.L": {"bone": "LeftShin", "rest": [0.1, 0.5, 0.0]}, "shin.R": {"bone": "RightShin", "rest": [-0.1, 0.5, 0.0]},
        "foot.L": {"bone": "LeftFoot", "rest": [0.1, 0.08, 0.0]}, "foot.R": {"bone": "RightFoot", "rest": [-0.1, 0.08, 0.0]}
      },
      "limb_len_m": {"hand.L": 0.52, "hand.R": 0.52, "foot.L": 0.82, "foot.R": 0.82},
      "chains": {"arm.L": ["LeftUpperArm", "LeftForearm", "LeftHand"], "arm.R": ["RightUpperArm", "RightForearm", "RightHand"],
                 "leg.L": ["LeftThigh", "LeftShin", "LeftFoot"], "leg.R": ["RightThigh", "RightShin", "RightFoot"],
                 "neck": ["Head"], "spine": ["Spine", "Chest"]},
      "contacts": ["foot.L", "foot.R"], "sockets": ["grip.L", "grip.R"], "springs": [],
      "feels": "natural, heavy, snap, floaty, bouncy, stiff, drunk",
      "eases": "linear, in, out, inout, sine, snap, anticipate, overshoot, settle, step",
      "spaces": "body, world, camera, ahead, rig:<role>, bone:<role>, socket:<name>, target:<name>"
    }"#)
}

/// What `rig.describe` answers for kata_m and kata_f: the mannequin's roles and those of a longer spine, a neck, a
/// screen face, fingers and toes (the names are the engine's; the numbers are stand-ins).
pub fn kata() -> Json {
    let mut roles = String::from(
        r#""pelvis": {"bone": "Hips", "rest": [0.0, 0.95, 0.0]}, "spine": {"bone": "Spine1", "rest": [0.0, 1.0, 0.0]},
        "spine.2": {"bone": "Spine2", "rest": [0.0, 1.07, 0.0]}, "chest": {"bone": "Chest", "rest": [0.0, 1.36, 0.0]},
        "neck": {"bone": "Neck1", "rest": [0.0, 1.53, 0.0]}, "head": {"bone": "Head", "rest": [0.0, 1.65, 0.0]},
        "upperarm.L": {"bone": "LeftUpperArm", "rest": [0.19, 1.44, 0.0]}, "upperarm.R": {"bone": "RightUpperArm", "rest": [-0.19, 1.44, 0.0]},
        "forearm.L": {"bone": "LeftForearm", "rest": [0.23, 1.14, 0.0]}, "forearm.R": {"bone": "RightForearm", "rest": [-0.23, 1.14, 0.0]},
        "hand.L": {"bone": "LeftHand", "rest": [0.26, 0.89, 0.03]}, "hand.R": {"bone": "RightHand", "rest": [-0.26, 0.89, 0.03]},
        "thigh.L": {"bone": "LeftThigh", "rest": [0.09, 0.94, 0.0]}, "thigh.R": {"bone": "RightThigh", "rest": [-0.09, 0.94, 0.0]},
        "shin.L": {"bone": "LeftShin", "rest": [0.08, 0.5, 0.0]}, "shin.R": {"bone": "RightShin", "rest": [-0.08, 0.5, 0.0]},
        "foot.L": {"bone": "LeftFoot", "rest": [0.08, 0.08, 0.0]}, "foot.R": {"bone": "RightFoot", "rest": [-0.08, 0.08, 0.0]}"#,
    );
    let mut add = |role: String| roles.push_str(&format!(r#", "{role}": {{"bone": "B", "rest": [0.0, 1.6, 0.0]}}"#));
    for side in ["L", "R"] {
        for base in ["eye", "lid.in", "lid.mid", "lid.out", "lid.low.in", "lid.low.mid", "lid.low.out", "brow.in", "brow.mid", "brow.out", "mouth", "lip.up", "lip.low", "clavicle", "toe"] {
            add(format!("{base}.{side}"));
        }
        for finger in ["thumb", "index", "middle", "ring", "pinky"] {
            for joint in 1..=3 {
                add(format!("digit.{finger}.{joint}.{side}"));
            }
        }
    }
    for role in ["lip.up", "lip.low", "jaw", "neck.2", "spine.3", "spine.4", "spine.5"] {
        add(String::from(role));
    }
    j(&format!(
        r#"{{"name": "kata_m", "source": "assets/characters/kata_m.glb", "bones": 143, "height_m": 1.77, "leg_m": 0.94,
        "roles": {{{roles}}},
        "limb_len_m": {{"hand.L": 0.56, "hand.R": 0.56, "foot.L": 0.86, "foot.R": 0.86}},
        "chains": {{"arm.L": ["LeftClavicle", "LeftUpperArm", "LeftForearm", "LeftHand"], "arm.R": ["RightClavicle", "RightUpperArm", "RightForearm", "RightHand"],
                   "leg.L": ["LeftThigh", "LeftShin", "LeftFoot", "LeftToe"], "leg.R": ["RightThigh", "RightShin", "RightFoot", "RightToe"],
                   "neck": ["Neck1", "Neck2", "Head"], "spine": ["Spine1", "Spine2", "Spine3", "Spine4", "Spine5", "Chest"]}},
        "contacts": ["foot.L", "foot.R"], "sockets": ["grip.L", "grip.R"], "springs": [],
        "feels": "natural, heavy, snap, floaty, bouncy, stiff, drunk",
        "eases": "linear, in, out, inout, sine, snap, anticipate, overshoot, settle, step",
        "spaces": "body, world, camera, ahead, rig:<role>, bone:<role>, socket:<name>, target:<name>"}}"#
    ))
}

/// A check report as `anim.check` gives it.
pub fn check_report(clip: &str) -> Json {
    j(&format!(
        r#"{{"clip": "{clip}", "rig": "mannequin", "frames": 21, "fps": 30.0, "loop": false, "score": 96.4, "pass": true,
            "fails": [], "hints": ["hand.R falls 4 cm short of its target at frame 20 (beat 't20'): out of reach; bring it closer, use reach under 1, or bend the chest toward it"],
            "numbers": {{"slide_cm": 0.0, "floor_cm": 0.0, "pop_deg": 11.2, "pop_bone": "RightForearm", "pop_frame": 9, "spikes": 0,
                        "limit_max_deg": 0.0, "limit_bones": 0, "balance_frames": 0, "balance_cm": 0.0, "seam_deg": 0.0, "still": [],
                        "reach_cm": 4.0, "socket_cm": 0.0}},
            "events": []}}"#
    ))
}

fn engine_error(message: &str) -> HostError {
    HostError::engine(-32602, message, "docs/ANIMATION_KIT.md; start with rig.describe {\"rig\": \"mannequin\"}")
}

/// The move files the stand-in engine "has" (assets/animator/moves/<name>.move.json).
const MOVE_FILES: [&str; 2] = ["gs_overhead_smash", "enemy_lunge"];

/// Replies shaped like the engine's, for the methods the vocabulary uses. The clip files `idle`, `walk` and
/// `wave` "exist"; any other clip file name is not found. The same for the move files in `MOVE_FILES`, which
/// `animator.check` reports as missing (`animator.describe` never does: the engine falls back in silence).
pub fn standard_reply(method: &str, params: &Json) -> Result<Json, HostError> {
    match method {
        "engine.ping" => Ok(j(r#"{"pong": true}"#)),
        "engine.status" => {
            // every call is a later frame, as with the real engine
            static FRAME: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(100);
            let frame = FRAME.fetch_add(25, std::sync::atomic::Ordering::SeqCst);
            Ok(j(&format!(r#"{{"map": "maps/platform", "state": "editor", "frame": {frame}, "fps": 60.0, "ready": {{"all": true}}, "busy": null, "queued": 0}}"#)))
        }
        "rig.describe" | "rig.load" => {
            let rig = text_of(params, "rig").unwrap_or_else(|| String::from("mannequin"));
            if rig == "mannequin" || rig == "mannequin_stocky" {
                Ok(mannequin())
            } else if rig == "kata_m" || rig == "kata_f" {
                Ok(kata())
            } else {
                Err(engine_error(&format!("D:\\Engine\\WorldPlannerGoal\\assets/rigs/{rig}.rig.json: The system cannot find the file specified. (os error 2)")))
            }
        }
        "anim.check" => {
            if matches!(params.get("beats"), Some(Json::Obj(_))) {
                return Ok(check_report(&text_of(params, "name").unwrap_or_else(|| String::from("inline"))));
            }
            match text_of(params, "clip") {
                Some(clip) if ["idle", "walk", "wave"].contains(&clip.as_str()) => Ok(check_report(&clip)),
                Some(clip) => Err(engine_error(&format!("D:\\Engine\\WorldPlannerGoal\\assets/anims/{clip}.beats.json: The system cannot find the file specified. (os error 2)"))),
                None => Err(engine_error("clip: a beats name (assets/anims/<name>.beats.json) or a path; or beats: {...}")),
            }
        }
        "anim.sheet" => {
            let name = text_of(params, "name").or_else(|| text_of(params, "clip")).unwrap_or_else(|| String::from("inline"));
            let gif = match params.get("gif") {
                Some(Json::Bool(false)) => Json::Null,
                _ => Json::Str(format!("D:\\Engine\\WorldPlannerGoal\\scripts/out/anim/{name}.mannequin\\{name}.gif")),
            };
            Ok(Json::Obj(vec![
                (String::from("sheet"), Json::Str(format!("D:\\Engine\\WorldPlannerGoal\\scripts/out/anim/{name}.mannequin\\sheet.png"))),
                (String::from("gif"), gif),
                (String::from("key_frame"), Json::Int(20)),
                (String::from("frames"), Json::Int(21)),
                (String::from("check"), check_report(&name)),
            ]))
        }
        "anim.clip.save" => {
            let Some(name) = text_of(params, "name") else {
                return Err(engine_error("name: the clip's file name (assets/anims/<name>.beats.json)"));
            };
            let mut reply = vec![(String::from("path"), Json::Str(format!("D:\\Engine\\WorldPlannerGoal\\assets/anims/{name}.beats.json")))];
            if !matches!(params.get("check"), Some(Json::Bool(false))) {
                reply.push((String::from("check"), check_report(&name)));
            }
            if matches!(params.get("sheet"), Some(Json::Bool(true))) {
                // as the engine: the GIF is built with the sheet unless `gif` is false
                let gif = match params.get("gif") {
                    Some(Json::Bool(false)) => Json::Null,
                    _ => Json::Str(format!("D:\\Engine\\WorldPlannerGoal\\scripts/out/anim/{name}.mannequin\\{name}.gif")),
                };
                reply.push((
                    String::from("sheet"),
                    Json::Obj(vec![
                        (String::from("sheet"), Json::Str(format!("D:\\Engine\\WorldPlannerGoal\\scripts/out/anim/{name}.mannequin\\sheet.png"))),
                        (String::from("gif"), gif),
                        (String::from("key_frame"), Json::Int(20)),
                        (String::from("frames"), Json::Int(21)),
                    ]),
                ));
            }
            Ok(Json::Obj(reply))
        }
        "anim.lesson.list" => {
            let all = [
                r#"{"id": 1, "name": "elbow-is-a-hinge", "class": "anatomy", "rule": "hinge", "says": "An elbow is a hinge: it bends one way only, never backward and never sideways.", "on": ["forearm"]}"#,
                r#"{"id": 13, "name": "a-living-body-is-never-still", "class": "stiff", "rule": "life", "says": "A living body is never still.", "on": []}"#,
                r#"{"id": 16, "name": "a-resting-hand-is-curled", "class": "hand", "rule": "hand-rest", "says": "A hand at rest is not flat.", "on": []}"#,
            ];
            let class = text_of(params, "class");
            let rows: Vec<&str> = all.iter().copied().filter(|l| class.as_ref().is_none_or(|c| l.contains(&format!("\"class\": \"{c}\"")))).collect();
            Ok(j(&format!(r#"{{"count": {}, "dir": "D:\\Engine\\WorldPlannerGoal\\assets/lessons", "lessons": [{}], "errors": []}}"#, rows.len(), rows.join(", "))))
        }
        "anim.lesson.get" => {
            if matches!(params.get("id"), Some(Json::Int(1))) || text_of(params, "name").as_deref() == Some("elbow-is-a-hinge") {
                Ok(j(r#"{"id": 1, "name": "elbow-is-a-hinge", "class": "anatomy", "rule": "hinge", "says": "An elbow is a hinge: it bends one way only, never backward and never sideways.", "on": ["forearm"], "with": {"axis": "x", "dir": -1, "back": 0, "side": 3, "max": 155}, "found": {"in": "seed library", "on": "2026-11-11"}, "cure": "take the offset off the forearm, or move the hand's target so the elbow bends the way it can", "does": "the bones in :on turn about one axis only", "file": "D:\\Engine\\WorldPlannerGoal\\assets/lessons\\L001_elbow_is_a_hinge.lisp", "text": ""}"#))
            } else {
                Err(engine_error("there is no such lesson; lesson.list shows the 3 there are"))
            }
        }
        "anim.lesson.rules" => Ok(j(r#"{"classes": ["anatomy", "flip", "leak", "balance", "stiff", "hand"], "rules": [{"rule": "hinge", "with": ["axis", "dir", "mirror", "back", "side", "max"], "does": "the bones in :on turn about one axis only"}, {"rule": "range", "with": ["x", "y", "z", "slack", "mirror"], "does": "the bones in :on stay inside a range"}]}"#)),
        "anim.lesson.put" => {
            let rule = text_of(params, "rule").unwrap_or_default();
            let name = text_of(params, "name").unwrap_or_default();
            let id = match params.get("id") {
                Some(Json::Int(i)) => *i,
                _ => 0,
            };
            if !["hinge", "range", "flip", "foot-lock", "support", "life", "ripple", "cushion", "hand-rest", "tendon", "cup", "whip", "strike"].contains(&rule.as_str()) {
                return Err(engine_error(&format!("lesson {id} {name}: :rule \"{rule}\" is not a lockout the engine knows: hinge, range, flip, foot-lock, support, life, ripple, cushion, hand-rest, tendon, cup, whip, strike")));
            }
            Ok(j(&format!(r#"{{"path": "D:\\Engine\\WorldPlannerGoal\\assets/lessons\\L{id:03}_{}.lisp", "replaced": false, "lesson": {{"id": {id}, "name": "{name}"}}, "count": 4}}"#, name.replace('-', "_"))))
        }
        "anim.crucible.list" => Ok(j(r#"{"dir": "D:\\Engine\\WorldPlannerGoal\\assets/crucible/reference", "count": 2, "tracks": [{"track": "kungfu_reverse_punch", "discipline": "kungfu", "about": "a reverse punch from a horse stance, driven by the hip", "source": "synthetic", "frames": 75, "fps": 30.0, "seconds": 2.5}, {"track": "taichi_weight_shift", "discipline": "taichi", "about": "the weight goes slowly from the back leg to the front leg and back", "source": "synthetic", "frames": 240, "fps": 30.0, "seconds": 8.0}]}"#)),
        "anim.crucible.run" => {
            let track = text_of(params, "track").unwrap_or_default();
            if !["kungfu_reverse_punch", "taichi_weight_shift"].contains(&track.as_str()) {
                return Err(engine_error(&format!("D:\\Engine\\WorldPlannerGoal\\assets/crucible/reference\\{track}.track.json: The system cannot find the file specified. (os error 2) (anim.crucible.list shows the tracks there are)")));
            }
            let rig = text_of(params, "rig").unwrap_or_else(|| String::from("kata_m"));
            Ok(j(&format!(r#"{{"track": "{track}", "discipline": "kungfu", "rig": "{rig}", "date": "2026-11-11", "frames": 75, "fps": 30.0,
                "raw": {{"score": 61.0, "pass": false, "fails": ["still pelvis"], "follow": {{"score": 93.1}}, "would_hold": [], "would_break": []}},
                "locked": {{"score": 96.0, "pass": true, "fails": [], "hints": [], "follow": {{"score": 92.4}}, "lessons": {{"in_force": 19, "held": [], "broken": []}}}},
                "caught": [{{"lesson": 13, "name": "a-living-body-is-never-still", "what": ["the raw pass broke it (stiff pelvis); with the lesson in force it does not"], "times": 1}}],
                "uncovered": [], "gaps": [{{"segment": "foot.R", "frames": [30, 44], "max_deg": 21.5, "why": "the foot does not point or roll as the reference's does"}}], "notes": [],
                "path": "D:\\Engine\\WorldPlannerGoal\\assets/crucible/harvest\\{track}.{rig}.json"}}"#)))
        }
        "anim.crucible.harvest" => Ok(j(r#"{"dir": "D:\\Engine\\WorldPlannerGoal\\assets/crucible/harvest", "runs": [{"track": "kungfu_reverse_punch", "rig": "kata_m", "date": "2026-11-11", "raw_score": 61.0, "score": 96.0, "pass": true, "follow": 92.4, "caught": 1, "uncovered": 0, "gaps": 1}], "caught": [{"lesson": 13, "name": "a-living-body-is-never-still", "times": 1}], "uncovered": [], "gaps": 1}"#)),
        "anim.mod" => {
            let name = text_of(params, "name").unwrap_or_default();
            if name != "anim" && name != "fighter" && name != "partner" {
                return Err(engine_error(&format!("no figure named {name} is playing (anim.play {{name, clip}} starts one)")));
            }
            let Some(id) = text_of(params, "id") else {
                return Ok(j(&format!(r#"{{"name": "{name}", "mods": []}}"#)));
            };
            if matches!(params.get("off"), Some(Json::Bool(true))) {
                return Ok(j(&format!(r#"{{"name": "{name}", "id": "{id}", "off": true}}"#)));
            }
            let mode = text_of(params, "mode").unwrap_or_else(|| String::from("rotate"));
            if !["look-at", "look", "reach", "ik", "rotate", "add", "set", "spin"].contains(&mode.as_str()) {
                return Err(engine_error(&format!("mode \"{mode}\": look-at, reach, rotate, set, spin")));
            }
            let Some(role) = text_of(params, "role") else {
                return Err(engine_error("role: the bone this joint-mod turns (head, chest, hand.R, eye.L, digit.index.1.L ...)"));
            };
            Ok(j(&format!(r#"{{"name": "{name}", "mod": {{"id": "{id}", "role": "{role}", "mode": "{mode}", "weight": 1.0, "blend": 0.25, "max": 70.0, "now": 0.0, "off": false}}, "count": 1}}"#)))
        }
        "anim.play" => {
            if matches!(params.get("events"), Some(Json::Bool(true))) {
                return Ok(j(r#"{"events": [{"clip": "walk", "frame": 16, "event": "step"}]}"#));
            }
            if matches!(params.get("stop"), Some(Json::Bool(true))) {
                return Ok(j(r#"{"stopped": true}"#));
            }
            let name = text_of(params, "name").unwrap_or_else(|| String::from("anim"));
            Ok(j(&format!(r#"{{"entity": 4294967311, "name": "{name}", "rig": "mannequin", "frames": 21, "loop": false, "fps": 30.0}}"#)))
        }
        "anim.pose" => {
            let mut reply = vec![
                (String::from("com"), j("[0.01, 0.98, 0.02]")),
                (String::from("balance_out_cm"), Json::Float(0.0)),
                (String::from("joints"), j(r#"{"pelvis": [0.0, 0.93, 0.0], "head": [0.0, 1.55, 0.0], "hand.R": [-0.35, 1.7, -0.2]}"#)),
                (String::from("check"), check_report("pose")),
            ];
            if let Some(png) = text_of(params, "png") {
                reply.push((String::from("png"), Json::Str(format!("D:\\Engine\\WorldPlannerGoal\\{png}"))));
            }
            Ok(Json::Obj(reply))
        }
        "animator.check" if params.get("spec").is_none() && text_of(params, "move").is_some_and(|m| !MOVE_FILES.contains(&m.as_str())) => {
            let name = text_of(params, "move").unwrap_or_default();
            Err(engine_error(&format!("D:\\Engine\\WorldPlannerGoal\\assets/animator/moves/{name}.move.json: The system cannot find the file specified. (os error 2)")))
        }
        "animator.check" => Ok(j(r#"{"checks": {"pass": false, "fails": ["frames_windup: the heavy wind-up is 28 frames (band 12..20)"],
                                     "numbers": {"frames_windup": 28.0, "score": 0.81, "norm_distance": 0.4}}, "digest": "4e9c3a795d7a5d8f"}"#)),
        "animator.solve" => Ok(j(r#"{"clip": "D:\\Engine\\WorldPlannerGoal\\assets/animator/clips/gs_overhead_smash.clip.json", "frames": 76, "fps": 30.0,
                                     "hit": 33, "hitstop": [33, 4], "ground_hit": true,
                                     "beats": [["windup", 0, 22], ["hold", 22, 28], ["strike", 28, 33], ["follow", 33, 43], ["recover", 43, 75]],
                                     "checks": {"pass": true, "fails": [], "numbers": {"score": 0.9}}, "digest": "4e9c3a795d7a5d8f"}"#)),
        "animator.preview" => Ok(j(r#"{"mp4": "D:\\Engine\\WorldPlannerGoal\\scripts/out/animator/gs_overhead_smash\\gs_overhead_smash.mp4",
                                       "sheet": "D:\\Engine\\WorldPlannerGoal\\scripts/out/animator/gs_overhead_smash\\gs_overhead_smash_sheet.png",
                                       "clip": "D:\\Engine\\WorldPlannerGoal\\assets/animator/clips/gs_overhead_smash.clip.json", "frames": 76,
                                       "checks": {"pass": true, "fails": [], "numbers": {"score": 0.9}}}"#)),
        "animator.describe" => Ok(j(r#"{"height_m": 1.8, "mass_kg": 110.0, "weapon": "greatsword", "two_hand": true, "segments": [["pelvis", 11.36]],
                                        "joints": [["lumbar", 1234.0, 740.0]], "grammar": "greatweapon"}"#)),
        other => Err(HostError::engine(-32601, format!("no method {other}"), "docs/AGENT_API.md lists the methods")),
    }
}

/// Evaluates Lisp text; panics with the full error when it fails.
pub fn run(it: &mut Interp, src: &str) -> Value {
    match it.eval_str(src) {
        Ok(v) => v,
        Err(e) => panic!("evaluation failed: [{}] {e}\n--- source ---\n{src}", e.kind_word()),
    }
}

/// Evaluates Lisp text that must fail; returns the error.
pub fn fails(it: &mut Interp, src: &str) -> ea_goal::Error {
    match it.eval_str(src) {
        Ok(v) => panic!("expected an error, got {v}\n--- source ---\n{src}"),
        Err(e) => e,
    }
}

/// The value as JSON, exactly as the Lisp holds it (number kinds kept).
pub fn json_of(v: &Value) -> Json {
    match ea_goal::convert::to_json(v) {
        Ok(json) => json,
        Err(e) => panic!("the value has no JSON form: {e}"),
    }
}

/// The first place two JSON values differ, as a path, or None when they are the same. Object key order
/// never matters. With `kinds` an integer and a float of the same value differ (`20` versus `20.0`).
pub fn difference(a: &Json, b: &Json, kinds: bool, path: &str) -> Option<String> {
    match (a, b) {
        (Json::Obj(x), Json::Obj(y)) => {
            for (k, v) in x {
                match y.iter().find(|(k2, _)| k2 == k) {
                    Some((_, v2)) => {
                        if let Some(d) = difference(v, v2, kinds, &format!("{path}.{k}")) {
                            return Some(d);
                        }
                    }
                    None => return Some(format!("{path}.{k}: only on the left ({})", v.write())),
                }
            }
            y.iter().find(|(k, _)| !x.iter().any(|(k2, _)| k2 == k)).map(|(k, v)| format!("{path}.{k}: only on the right ({})", v.write()))
        }
        (Json::Arr(x), Json::Arr(y)) => {
            if x.len() != y.len() {
                return Some(format!("{path}: {} elements versus {}", x.len(), y.len()));
            }
            x.iter().zip(y).enumerate().find_map(|(i, (v, v2))| difference(v, v2, kinds, &format!("{path}[{i}]")))
        }
        (Json::Int(x), Json::Float(y)) | (Json::Float(y), Json::Int(x)) if !kinds => {
            if (*x as f64 - *y).abs() < 1e-9 { None } else { Some(format!("{path}: {} versus {}", a.write(), b.write())) }
        }
        (Json::Float(x), Json::Float(y)) => {
            if (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0) { None } else { Some(format!("{path}: {x} versus {y}")) }
        }
        _ => {
            if a == b { None } else { Some(format!("{path}: {} versus {}", a.write(), b.write())) }
        }
    }
}

/// Panics with the first difference when two JSON values are not the same.
pub fn assert_same(got: &Json, want: &Json, kinds: bool) {
    if let Some(d) = difference(got, want, kinds, "$") {
        panic!("JSON differs at {d}\n--- got ---\n{}\n--- want ---\n{}", got.write_pretty(), want.write_pretty());
    }
}

/// A file of the engine repository this crate lives in (`engine/ea_goal` is two levels down).
pub fn repo_file(relative: &str) -> String {
    let path = format!("{}/../../{relative}", env!("CARGO_MANIFEST_DIR"));
    match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) => panic!("cannot read the engine's own file {path}: {e}"),
    }
}

// ---------------------------------------------------------------------------------------------------
// KATA (engine/ea_kata/KATA.md). The stand-in remembers what the words set, as the engine does between
// calls, and answers with replies of the shapes KATA.md gives. The numbers are stand-ins.

/// One muscle of the stand-in's physics body.
#[derive(Clone)]
struct Muscle {
    role: String,
    kp: f64,
    kd: f64,
    strength: f64,
    range: [f64; 2],
}

/// A figure's gait as `anim.phase` steers it.
#[derive(Clone)]
struct Gait {
    on: bool,
    pace: f64,
    turn: f64,
    style: String,
    brain: String,
}

/// The muscles a figure starts with: role, kp, kd, strength, range in degrees.
const MUSCLES: [(&str, f64, f64, f64, [f64; 2]); 6] = [
    ("shin.R", 420.0, 38.0, 240.0, [0.0, 140.0]),
    ("shin.L", 420.0, 38.0, 240.0, [0.0, 140.0]),
    ("thigh.R", 520.0, 46.0, 300.0, [-20.0, 120.0]),
    ("thigh.L", 520.0, 46.0, 300.0, [-20.0, 120.0]),
    ("forearm.R", 160.0, 14.0, 72.0, [0.0, 150.0]),
    ("forearm.L", 160.0, 14.0, 72.0, [0.0, 150.0]),
];
/// The eight numbers of a gait style, in the engine's order.
const GAIT_DIMS: [&str; 8] = ["slump", "bounce", "sway", "arms", "width", "cadence", "lift", "droop"];
/// The gait styles the stand-in starts with.
const GAIT_STYLES: [(&str, [f64; 8]); 3] = [
    ("neutral", [0.0; 8]),
    ("exhausted", [0.8, -0.4, 0.5, -0.6, 0.1, -0.5, -0.6, 0.7]),
    ("proud", [-0.6, 0.3, 0.1, 0.4, 0.2, 0.1, 0.3, -0.5]),
];
const HAND_FORMS: [&str; 9] = ["relaxed", "open", "spread", "fist", "point", "pinch", "hook", "knife", "cup"];
/// The roles the stand-in's anatomy knows.
const BODY_ROLES: [&str; 17] = [
    "pelvis", "spine", "chest", "neck", "head", "upperarm.L", "upperarm.R", "forearm.L", "forearm.R", "hand.L", "hand.R", "thigh.L", "thigh.R", "shin.L",
    "shin.R", "foot.L", "foot.R",
];
const RIGS: [&str; 3] = ["kata_m", "kata_f", "mannequin"];
const PLACE_SHAPE: &str = "place: {space: \"figure\", unit: \"cm\", at: [x, y, z]}, {space: \"world\", unit: \"m\", at: [x, y, z]}, {name, role} or {prop}";

fn start_muscles() -> Vec<Muscle> {
    MUSCLES.iter().map(|m| Muscle { role: m.0.to_string(), kp: m.1, kd: m.2, strength: m.3, range: m.4 }).collect()
}

fn num_of(params: &Json, key: &str) -> Option<f64> {
    match params.get(key) {
        Some(Json::Int(i)) => Some(*i as f64),
        Some(Json::Float(x)) => Some(*x),
        _ => None,
    }
}

fn int_of(params: &Json, key: &str) -> Option<i64> {
    match params.get(key) {
        Some(Json::Int(i)) => Some(*i),
        Some(Json::Float(x)) if x.fract() == 0.0 => Some(*x as i64),
        _ => None,
    }
}

fn flag(params: &Json, key: &str) -> bool {
    matches!(params.get(key), Some(Json::Bool(true)))
}

/// An array of exactly `len` numbers.
fn numbers(v: Option<&Json>, len: usize) -> Option<Vec<f64>> {
    let Some(Json::Arr(a)) = v else {
        return None;
    };
    if a.len() != len {
        return None;
    }
    a.iter()
        .map(|x| match x {
            Json::Int(i) => Some(*i as f64),
            Json::Float(f) => Some(*f),
            _ => None,
        })
        .collect()
}

/// A number as JSON text with six decimals, so that a float stays a float.
fn n(x: f64) -> String {
    format!("{x:.6}")
}

/// A number as a person writes it: 25, not 25.0.
fn whole(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") }
}

/// Puts a value under a key of an object, replacing the one that is there.
fn set(obj: &mut Json, key: &str, value: Json) {
    if let Json::Obj(entries) = obj {
        match entries.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value,
            None => entries.push((key.to_string(), value)),
        }
    }
}

/// A hinge (an elbow, a knee) turns about one axis only. What the anatomy says to a joint-mod that asks such
/// a joint for a twist or a side bend: (why, hint, what was held back). None when the mod is sound.
fn hinge_refusal(m: &Json) -> Option<(String, String, String)> {
    let role = text_of(m, "role")?;
    if !(role.starts_with("forearm.") || role.starts_with("shin.")) {
        return None;
    }
    let mode = text_of(m, "mode").unwrap_or_else(|| String::from("rotate"));
    if !["rotate", "add", "set"].contains(&mode.as_str()) {
        return None;
    }
    let deg = numbers(m.get("deg"), 3)?;
    let (what, axis, asked) = if deg[2] != 0.0 {
        ("side bend", "z", deg[2])
    } else if deg[1] != 0.0 {
        ("twist", "y", deg[1])
    } else {
        return None;
    };
    let next = if role.starts_with("forearm.") { "hand" } else { "foot" };
    Some((
        format!("{role} is a hinge: it bends about one axis only; this asks {} degrees of {what}", whole(asked.abs())),
        format!("bend it with :deg [x 0 0], or turn the {next} instead"),
        format!("{role} {axis} {} -> 0", whole(asked)),
    ))
}

/// What the stand-in remembers of KATA.
pub struct Kata {
    /// The figures `anim.play` started: name, rig, where it stands.
    figures: Vec<(String, String, [f64; 3])>,
    /// Physics bodies: figure, on, fallen.
    physics: Vec<(String, bool, bool)>,
    /// Inpainting targets: figure, the target.
    targets: Vec<(String, Json)>,
    props: Vec<Json>,
    muscles: Vec<Muscle>,
    /// Gradient jobs: job, polls so far, roles, wrt, frames.
    jobs: Vec<(i64, i64, Vec<String>, Vec<String>, i64)>,
    /// Hands: figure, side, intent, state.
    hands: Vec<(String, String, String, String)>,
    gaits: Vec<(String, Gait)>,
    styles: Vec<(String, [f64; 8])>,
    stature: f64,
    mass: f64,
    sex: String,
    /// Joints changed with `anim.anat.joint`: role, range (as JSON text), strength.
    joints: Vec<(String, String, f64)>,
    /// Hand poses: side, pose (as JSON text).
    poses: Vec<(String, String)>,
    manual: bool,
    time_s: f64,
    /// Takes: name, figure, seconds, and how often it was asked after (it is done from the second time on,
    /// or when it is stopped).
    takes: Vec<(String, String, f64, i64)>,
}

/// A take as `anim.take` answers it: still recording, or done.
fn take_row(t: &(String, String, f64, i64)) -> String {
    if t.3 >= 2 {
        format!(
            r#"{{"name": "{}", "state": "done", "figure": "{}", "rig": "kata_m", "fps": 30.0, "frames": {}, "seconds": {}, "moved_m": {}, "path_m": {}, "turned_deg": 0.0, "loop": false}}"#,
            t.0,
            t.1,
            n((t.2 * 30.0).round() + 1.0),
            n(t.2),
            n(1.25 * t.2),
            n(1.25 * t.2)
        )
    } else {
        format!(r#"{{"name": "{}", "state": "recording", "figure": "{}", "fps": 30.0, "seconds": {}, "so_far_s": {}}}"#, t.0, t.1, n(t.2), n(0.5 * t.2 * t.3 as f64))
    }
}

impl Kata {
    pub fn new() -> Self {
        Kata {
            figures: Vec::new(),
            physics: Vec::new(),
            targets: Vec::new(),
            props: Vec::new(),
            muscles: start_muscles(),
            jobs: Vec::new(),
            hands: Vec::new(),
            gaits: Vec::new(),
            styles: GAIT_STYLES.iter().map(|s| (s.0.to_string(), s.1)).collect(),
            stature: 1.77,
            mass: 78.0,
            sex: String::from("m"),
            joints: Vec::new(),
            poses: Vec::new(),
            manual: false,
            time_s: 12.5,
            takes: Vec::new(),
        }
    }

    /// `anim.take`: start, ask after, stop, list, save, drop.
    fn take(&mut self, params: &Json) -> Result<Json, HostError> {
        let flag = |k: &str| matches!(params.get(k), Some(Json::Bool(true)));
        let kept = text_of(params, "as");
        let Some(who) = text_of(params, "name") else {
            let Some(name) = kept else {
                let done: Vec<String> = self.takes.iter().filter(|t| t.3 >= 2).map(take_row).collect();
                let going: Vec<String> = self.takes.iter().filter(|t| t.3 < 2).map(take_row).collect();
                return Ok(j(&format!(r#"{{"takes": [{}], "recording": [{}]}}"#, done.join(", "), going.join(", "))));
            };
            if flag("drop") {
                let had = self.takes.iter().any(|t| t.0 == name);
                self.takes.retain(|t| t.0 != name);
                return Ok(j(&format!(r#"{{"dropped": {had}, "name": "{name}"}}"#)));
            }
            let Some(t) = self.takes.iter_mut().find(|t| t.0 == name) else {
                return Err(engine_error(&format!("there is no take named {name}: (takes) lists them, and (take \"a figure\" :as \"{name}\" :seconds 2) records one")));
            };
            t.3 += 1;
            let row = take_row(t);
            if flag("save") {
                // the path goes into the take's own row
                return Ok(j(&format!(r#"{{"take": {}, "path": "assets/anims/takes/{name}.take.json"}}}}"#, row.trim_end_matches('}'))));
            }
            return Ok(j(&format!(r#"{{"take": {row}}}"#)));
        };
        if !self.knows(&who) {
            return Err(engine_error(&format!("no figure named {who} is playing: start one with (figure \"{who}\")")));
        }
        if flag("stop") {
            let Some(t) = self.takes.iter_mut().find(|t| t.1 == who && t.3 < 2) else {
                return Err(engine_error(&format!("{who} is not being recorded")));
            };
            t.3 = 2;
            return Ok(j(&format!(r#"{{"take": {}}}"#, take_row(t))));
        }
        let Some(name) = kept else {
            return Err(engine_error("as: the name the take is kept under, like a clip's name: (take \"hero\" :as \"tired_walk\" :seconds 2)"));
        };
        if ["idle", "walk", "wave"].contains(&name.as_str()) {
            return Err(engine_error(&format!("there is a clip file named {name} already (assets/anims/{name}.beats.json): give the take another name")));
        }
        let Some(secs) = num_of(params, "seconds").filter(|s| *s > 0.0 && *s <= 60.0) else {
            return Err(engine_error("seconds: how long to record, above 0 and at most 60"));
        };
        self.takes.retain(|t| t.0 != name);
        self.takes.push((name, who, secs, 0));
        Ok(j(&format!(r#"{{"take": {}}}"#, take_row(self.takes.last().unwrap()))))
    }

    /// `anim.film`: a clip file or a finished take.
    fn film(&self, params: &Json) -> Result<Json, HostError> {
        let Some(clip) = text_of(params, "clip") else {
            return Err(engine_error("clip: a beats name (assets/anims/<name>.beats.json) or a path; or beats: {...}"));
        };
        if !["idle", "walk", "wave"].contains(&clip.as_str()) && !self.takes.iter().any(|t| t.0 == clip && t.3 >= 2) {
            return Err(engine_error(&format!("D:\\Engine\\WorldPlannerGoal\\assets/anims/{clip}.beats.json: The system cannot find the file specified. (os error 2)")));
        }
        let out = text_of(params, "out").unwrap_or_else(|| format!("scripts/out/anim/{clip}.kata_m"));
        Ok(j(&format!(
            r#"{{"film": "{out}/film_0_60.png", "frames": [0, 60], "cells": [0, 30, 60],
                "numbers": {{"pelvis_cm": [89.7, 92.8], "bob_cm": 3.13, "rise_mm": [6.58, 39], "hitch_mm": [4.06, 25], "speed_mps": [0.97, 1.59, 1.25], "weight_speed_mps": [1.1, 1.4],
                             "turn_deg": [21.76, 23, "toe.R"], "flight_frames": 0, "one_foot_frames": 47, "both_feet_frames": 14}},
                "score": 87.0, "pass": false, "fails": ["stiff toe.L toe.R"], "hints": ["toe.L, toe.R hold dead still"]}}"#
        )))
    }

    /// Answers one call: the KATA methods from what this stand-in remembers, every other one as `standard_reply`.
    pub fn reply(&mut self, method: &str, params: &Json) -> Result<Json, HostError> {
        match method {
            "anim.play" => {
                if !flag(params, "events") {
                    let name = text_of(params, "name").unwrap_or_else(|| String::from("anim"));
                    if flag(params, "stop") {
                        self.figures.retain(|f| f.0 != name);
                    } else if !self.figures.iter().any(|f| f.0 == name) {
                        let rig = text_of(params, "rig").unwrap_or_else(|| String::from("mannequin"));
                        let at = numbers(params.get("pos"), 3).map(|v| [v[0], v[1], v[2]]).unwrap_or([21.5, 2.0, 32.5]);
                        self.figures.push((name, rig, at));
                    }
                }
                standard_reply(method, params)
            }
            "anim.mod" => self.joint_mod(params),
            "anim.phys" => self.phys(params),
            "anim.phys.push" => self.push(params),
            "anim.inpaint" => self.inpaint(params),
            "anim.grad" => self.grad(params),
            "anim.muscle" => self.muscle(params),
            "anim.prop" => self.prop(params),
            "anim.hand" => self.hand(params),
            "anim.phase" => self.phase(params),
            "anim.phase.styles" => Ok(self.styles_reply()),
            "anim.phase.style" => self.style_put(params),
            "anim.anat" => self.anat(params),
            "anim.anat.joint" => self.anat_joint(params),
            "anim.anat.fit" => {
                self.body(params)?;
                Ok(j(r#"{"fit": {"score": 93.0, "notes": ["the forearms are 4 percent longer than a person's of this stature"],
                    "segments": {"forearm.R": {"ratio": 1.04, "off_pct": 4.0}, "forearm.L": {"ratio": 1.04, "off_pct": 4.0}, "thigh.R": {"ratio": 0.99, "off_pct": -1.0}}}}"#))
            }
            "anim.anat.hand" => self.anat_hand(params),
            "anim.anat.check" => {
                self.body(params)?;
                let Some(m @ Json::Obj(_)) = params.get("mod") else {
                    return Err(engine_error("mod: {role, mode, deg, ..}, a joint-mod as anim.mod takes it"));
                };
                Ok(match hinge_refusal(m) {
                    Some((why, hint, held)) => j(&format!(r#"{{"ok": false, "why": "{why}", "hint": "{hint}", "clamped": ["{held}"]}}"#)),
                    None => j(r#"{"ok": true, "why": "", "hint": "", "clamped": []}"#),
                })
            }
            "anim.export" => {
                let clip = match (text_of(params, "clip"), params.get("beats")) {
                    (Some(clip), _) if ["idle", "walk", "wave"].contains(&clip.as_str()) => clip,
                    (Some(clip), _) => return Err(engine_error(&format!("D:\\Engine\\WorldPlannerGoal\\assets/anims/{clip}.beats.json: The system cannot find the file specified. (os error 2)"))),
                    (None, Some(Json::Obj(_))) => text_of(params, "name").unwrap_or_else(|| String::from("inline")),
                    _ => return Err(engine_error("clip: a beats name (assets/anims/<name>.beats.json); or beats: {...}")),
                };
                let out = text_of(params, "out").unwrap_or_else(|| format!("exports/{clip}.glb"));
                Ok(j(&format!(r#"{{"path": "{out}", "frames": 21, "bones": 143, "gate": {{"ok": true, "held": 3, "worst": "forearm.R 4.0 deg at frame 12"}}}}"#)))
            }
            "anim.clock" => {
                if let Some(Json::Bool(manual)) = params.get("manual") {
                    self.manual = *manual;
                }
                if let Some(step) = num_of(params, "step") {
                    if !self.manual {
                        return Err(engine_error("the clock follows real time; anim.clock {manual: true} first, then step"));
                    }
                    self.time_s += step;
                }
                Ok(j(&format!(r#"{{"clock": {{"manual": {}, "time_s": {}}}}}"#, self.manual, n(self.time_s))))
            }
            "anim.take" => self.take(params),
            "anim.film" => self.film(params),
            _ => standard_reply(method, params),
        }
    }

    fn knows(&self, name: &str) -> bool {
        ["anim", "fighter", "partner"].contains(&name) || self.figures.iter().any(|f| f.0 == name)
    }

    fn rig_of(&self, name: &str) -> String {
        match self.figures.iter().find(|f| f.0 == name) {
            Some(f) => f.1.clone(),
            None => String::from(if name == "anim" { "mannequin" } else { "kata_m" }),
        }
    }

    fn origin(&self, name: &str) -> [f64; 3] {
        self.figures.iter().find(|f| f.0 == name).map(|f| f.2).unwrap_or([21.5, 2.0, 32.5])
    }

    fn no_figure(name: &str) -> HostError {
        engine_error(&format!("no figure named {name} is playing (anim.play {{name, clip}} starts one)"))
    }

    /// The figure a method is for, or the engine's refusal.
    fn figure(&self, params: &Json) -> Result<String, HostError> {
        let Some(name) = text_of(params, "name") else {
            return Err(engine_error("name: the figure (the name given to anim.play)"));
        };
        if self.knows(&name) { Ok(name) } else { Err(Self::no_figure(&name)) }
    }

    /// The anatomy methods take a figure (`name`) or a rig (`rig`).
    fn body(&self, params: &Json) -> Result<(), HostError> {
        match text_of(params, "rig") {
            Some(rig) if RIGS.contains(&rig.as_str()) => Ok(()),
            Some(rig) => Err(engine_error(&format!("D:\\Engine\\WorldPlannerGoal\\assets/rigs/{rig}.rig.json: The system cannot find the file specified. (os error 2)"))),
            None => self.figure(params).map(|_| ()),
        }
    }

    /// A place on the wire, in world metres.
    fn place(&self, figure: &str, place: Option<&Json>) -> Result<[f64; 3], HostError> {
        let Some(p @ Json::Obj(_)) = place else {
            return Err(engine_error(PLACE_SHAPE));
        };
        if let Some(id) = text_of(p, "prop") {
            return match self.props.iter().find(|q| text_of(q, "id").as_deref() == Some(id.as_str())) {
                Some(q) => Ok(numbers(q.get("world"), 3).map(|v| [v[0], v[1], v[2]]).unwrap_or([22.0, 3.0, 33.0])),
                None => Err(engine_error(&format!("there is no prop named {id} (anim.prop lists them)"))),
            };
        }
        if let Some(other) = text_of(p, "name") {
            if !self.knows(&other) {
                return Err(Self::no_figure(&other));
            }
            let o = self.origin(&other);
            return Ok([o[0], o[1] + 1.6, o[2]]);
        }
        let Some(at) = numbers(p.get("at"), 3) else {
            return Err(engine_error(PLACE_SHAPE));
        };
        match (text_of(p, "space").as_deref(), text_of(p, "unit").as_deref()) {
            (Some("figure"), Some("cm")) => {
                let o = self.origin(figure);
                Ok([o[0] + at[0] / 100.0, o[1] + at[1] / 100.0, o[2] + at[2] / 100.0])
            }
            (Some("world"), Some("m")) => Ok([at[0], at[1], at[2]]),
            _ => Err(engine_error(PLACE_SHAPE)),
        }
    }

    /// `anim.mod`: the modes that turn a joint answer as the stateless stand-in does, for any figure this one
    /// knows, with what the anatomy made of it; "muscle" and "limit" change the physics body.
    fn joint_mod(&mut self, params: &Json) -> Result<Json, HostError> {
        let name = text_of(params, "name").unwrap_or_default();
        let mode = text_of(params, "mode").unwrap_or_default();
        if mode == "muscle" || mode == "limit" {
            if !RIGS.contains(&name.as_str()) && !self.knows(&name) {
                return Err(engine_error(&format!("no figure named {name} is playing, and there is no rig of that name (anim.play {{name, clip}} starts a figure)")));
            }
            let (Some(id), Some(role)) = (text_of(params, "id"), text_of(params, "role")) else {
                return Err(engine_error("id and role: the joint-mod's name and the bone it is about"));
            };
            let at = match self.muscles.iter().position(|m| m.role == role) {
                Some(i) => i,
                None => {
                    if !BODY_ROLES.contains(&role.as_str()) {
                        return Err(engine_error(&format!("the rig kata_m has no bone with the role {role} (rig.describe lists its roles)")));
                    }
                    self.muscles.push(Muscle { role: role.clone(), kp: 200.0, kd: 20.0, strength: 100.0, range: [-90.0, 90.0] });
                    self.muscles.len() - 1
                }
            };
            let m = &mut self.muscles[at];
            let body = if mode == "muscle" {
                for (key, slot) in [("kp", &mut m.kp), ("kd", &mut m.kd), ("strength", &mut m.strength)] {
                    if let Some(v) = num_of(params, key) {
                        *slot = v;
                    }
                }
                format!(r#""kp": {}, "kd": {}, "strength": {}"#, n(m.kp), n(m.kd), n(m.strength))
            } else {
                let Some(range) = numbers(params.get("range"), 2) else {
                    return Err(engine_error("range: [lo, hi] in degrees for a hinge"));
                };
                m.range = [range[0], range[1]];
                format!(r#""range": [{}, {}]"#, n(m.range[0]), n(m.range[1]))
            };
            return Ok(j(&format!(
                r#"{{"name": "{name}", "mod": {{"id": "{id}", "role": "{role}", "mode": "{mode}", {body}}}, "anat": {{"ok": true, "clamped": [], "why": ""}}, "count": 1}}"#
            )));
        }
        let mut asked = params.clone();
        if self.knows(&name) {
            set(&mut asked, "name", Json::Str(String::from("fighter")));
        }
        let mut reply = standard_reply("anim.mod", &asked)?;
        set(&mut reply, "name", Json::Str(name));
        if reply.get("mod").is_some() {
            // every joint-mod is checked against the anatomy when it is given: the reply says what was held back
            let anat = match hinge_refusal(params) {
                Some((why, _, held)) => j(&format!(r#"{{"ok": false, "clamped": ["{held}"], "why": "{why}"}}"#)),
                None => j(r#"{"ok": true, "clamped": [], "why": ""}"#),
            };
            set(&mut reply, "anat", anat);
        }
        Ok(reply)
    }

    fn phys(&mut self, params: &Json) -> Result<Json, HostError> {
        let name = self.figure(params)?;
        let at = match self.physics.iter().position(|p| p.0 == name) {
            Some(i) => i,
            None => {
                self.physics.push((name.clone(), false, false));
                self.physics.len() - 1
            }
        };
        if let Some(Json::Bool(on)) = params.get("on") {
            self.physics[at].1 = *on;
        }
        if flag(params, "reset") {
            self.physics[at].2 = false;
        }
        let (on, fallen) = (self.physics[at].1, self.physics[at].2);
        let o = self.origin(&name);
        Ok(j(&format!(
            r#"{{"physics": {{"on": {on}, "mass_kg": {}, "com": [{}, {}, {}], "com_vel": [0.0, 0.0, 0.0],
                "support": {{"margin_cm": 9.5, "left": {{"down": true, "force_n": 383.0, "cop": [{}, {}]}}, "right": {{"down": true, "force_n": 382.0, "cop": [{}, {}]}}}},
                "assist_n": {}, "assist_pct": {}, "track_deg": 2.1, "fallen": {fallen},
                "torque": [["shin.R", 41.0, 0.18], ["thigh.R", 36.5, 0.16], ["spine", 22.0, 0.1]]}}}}"#,
            n(self.mass),
            n(o[0]),
            n(o[1] + if fallen { 0.25 } else { 0.98 }),
            n(o[2]),
            n(o[0] + 0.09),
            n(o[2] + 0.02),
            n(o[0] - 0.09),
            n(o[2] + 0.02),
            if on { "12.0" } else { "0.0" },
            if on { "1.6" } else { "0.0" },
        )))
    }

    fn push(&mut self, params: &Json) -> Result<Json, HostError> {
        let name = self.figure(params)?;
        let Some(role) = text_of(params, "role") else {
            return Err(engine_error("role: the bone that is pushed"));
        };
        let Some(v) = numbers(params.get("impulse"), 3) else {
            return Err(engine_error("impulse: [x, y, z] in newton-seconds"));
        };
        let space = text_of(params, "space").unwrap_or_else(|| String::from("figure"));
        if space != "figure" && space != "world" {
            return Err(engine_error("space: \"figure\" or \"world\""));
        }
        // a shove of 200 newton-seconds or more knocks the stand-in over
        if (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() >= 200.0 {
            match self.physics.iter_mut().find(|p| p.0 == name) {
                Some(p) => p.2 = true,
                None => self.physics.push((name.clone(), false, true)),
            }
        }
        Ok(j(&format!(r#"{{"pushed": {{"role": "{role}", "impulse_world": [{}, {}, {}]}}}}"#, n(v[0]), n(v[1]), n(v[2]))))
    }

    fn inpaint(&mut self, params: &Json) -> Result<Json, HostError> {
        let name = self.figure(params)?;
        let role = text_of(params, "role");
        if flag(params, "off") {
            let Some(id) = text_of(params, "id").or(role) else {
                self.targets.retain(|t| t.0 != name);
                return Ok(j(r#"{"targets": []}"#));
            };
            let Some(at) = self.targets.iter().position(|t| t.0 == name && text_of(&t.1, "id").as_deref() == Some(id.as_str())) else {
                return Err(engine_error(&format!("{name} has no target with the id {id} (anim.inpaint {{name}} lists them)")));
            };
            let (_, mut t) = self.targets.remove(at);
            set(&mut t, "state", Json::Str(String::from("released")));
            return Ok(Json::Obj(vec![(String::from("target"), t)]));
        }
        let Some(role) = role else {
            let list: Vec<Json> = self.targets.iter().filter(|t| t.0 == name).map(|t| t.1.clone()).collect();
            return Ok(Json::Obj(vec![(String::from("targets"), Json::Arr(list))]));
        };
        let o = self.origin(&name);
        let lock = flag(params, "lock");
        let world = if lock { [o[0] + 0.26, o[1] + 0.89, o[2] + 0.03] } else { self.place(&name, params.get("place"))? };
        let id = text_of(params, "id").unwrap_or_else(|| role.clone());
        let window = if lock { 0 } else { int_of(params, "window").unwrap_or(30) };
        let lead = text_of(params, "lead").unwrap_or_else(|| String::from("pelvis"));
        let hold = int_of(params, "hold").unwrap_or(-1);
        let dist = ((world[0] - o[0]).powi(2) + (world[1] - o[1] - 1.0).powi(2) + (world[2] - o[2]).powi(2)).sqrt();
        let needs_step = dist > 0.8;
        let t = j(&format!(
            r#"{{"id": "{id}", "role": "{role}", "world": [{}, {}, {}], "window": {window}, "window_s": {}, "lead": "{lead}", "hold": {hold},
                "state": "{}", "error_cm": {}, "reach": {{"dist_m": {}, "needs_step": {needs_step}, "steps": {}, "eta_frames": {window}}}, "note": "{}"}}"#,
            n(world[0]),
            n(world[1]),
            n(world[2]),
            n(window as f64 / 60.0),
            if lock { "held" } else { "reaching" },
            n(if lock { 0.0 } else { dist * 100.0 }),
            n(dist),
            if needs_step { 1 } else { 0 },
            if needs_step { "out of arm's reach from here: the figure takes a step" } else { "" },
        ));
        self.targets.retain(|q| !(q.0 == name && text_of(&q.1, "id").as_deref() == Some(id.as_str())));
        self.targets.push((name, t.clone()));
        Ok(Json::Obj(vec![(String::from("target"), t)]))
    }

    /// `anim.grad`: a start answers `{job, done: false}`; the first poll of a job is still not done, the
    /// second is.
    fn grad(&mut self, params: &Json) -> Result<Json, HostError> {
        if let Some(job) = int_of(params, "job") {
            let Some(at) = self.jobs.iter().position(|q| q.0 == job) else {
                return Err(engine_error(&format!("there is no gradient job {job} (anim.grad {{name, roles, wrt, frames}} starts one)")));
            };
            self.jobs[at].1 += 1;
            if self.jobs[at].1 < 2 {
                return Ok(j(&format!(r#"{{"job": {job}, "done": false}}"#)));
            }
            let (_, _, roles, wrt, frames) = self.jobs[at].clone();
            return Ok(self.grad_done(job, &roles, &wrt, frames));
        }
        self.figure(params)?;
        let texts = |v: &Json| -> Vec<String> {
            match v {
                Json::Arr(a) => a.iter().filter_map(|x| if let Json::Str(s) = x { Some(s.clone()) } else { None }).collect(),
                _ => Vec::new(),
            }
        };
        let roles: Vec<String> = match params.get("roles") {
            Some(Json::Str(s)) if s == "all" => self.muscles.iter().map(|m| m.role.clone()).collect(),
            Some(list @ Json::Arr(_)) => texts(list),
            _ => return Err(engine_error("roles: a list of roles, or \"all\"")),
        };
        if let Some(r) = roles.iter().find(|r| !self.muscles.iter().any(|m| m.role == **r)) {
            return Err(engine_error(&format!("the physics body has no muscle for the role {r} (anim.muscle lists them)")));
        }
        let wrt: Vec<String> = match params.get("wrt") {
            Some(list @ Json::Arr(_)) => texts(list),
            _ => return Err(engine_error("wrt: a list of \"kp\", \"kd\", \"strength\", \"limit\"")),
        };
        if wrt.is_empty() || wrt.iter().any(|w| !["kp", "kd", "strength", "limit"].contains(&w.as_str())) {
            return Err(engine_error("wrt: a list of \"kp\", \"kd\", \"strength\", \"limit\""));
        }
        let frames = int_of(params, "frames").unwrap_or(60);
        let job = self.jobs.len() as i64 + 1;
        self.jobs.push((job, 0, roles, wrt, frames));
        Ok(j(&format!(r#"{{"job": {job}, "done": false}}"#)))
    }

    /// The finished gradient. The stand-in's loss is lowest where every kp is 2^0.5 times its starting value
    /// and every kd 2^-0.29 times; a slope is the change of the loss for one doubling of the setting.
    fn grad_done(&self, job: i64, roles: &[String], wrt: &[String], frames: i64) -> Json {
        let mut track = 0.0;
        let (mut grad, mut values) = (Vec::new(), Vec::new());
        for m in &self.muscles {
            let (dkp, dkd) = match MUSCLES.iter().find(|s| s.0 == m.role) {
                Some(s) => ((m.kp / (s.1 * 2f64.powf(0.5))).log2(), (m.kd / (s.2 * 2f64.powf(-0.29))).log2()),
                None => (0.0, 0.0),
            };
            track += 0.02 * dkp * dkp + 0.01 * dkd * dkd;
            if roles.contains(&m.role) {
                let mut g = Vec::new();
                for w in wrt {
                    match w.as_str() {
                        "kp" => g.push(format!(r#""kp": {}"#, n(0.04 * dkp))),
                        "kd" => g.push(format!(r#""kd": {}"#, n(0.02 * dkd))),
                        "strength" => g.push(String::from(r#""strength": 0.0"#)),
                        _ => g.push(String::from(r#""lo": 0.0, "hi": 0.0"#)),
                    }
                }
                grad.push(format!(r#""{}": {{{}}}"#, m.role, g.join(", ")));
                values.push(format!(
                    r#""{}": {{"kp": {}, "kd": {}, "strength": {}, "range": [{}, {}]}}"#,
                    m.role,
                    n(m.kp),
                    n(m.kd),
                    n(m.strength),
                    n(m.range[0]),
                    n(m.range[1])
                ));
            }
        }
        j(&format!(
            r#"{{"job": {job}, "done": true, "loss": {}, "parts": {{"track": {}, "effort": 0.004, "smooth": 0.002}}, "grad": {{{}}}, "values": {{{}}}, "frames": {frames}, "ms": 41.5}}"#,
            n(0.006 + track),
            n(track),
            grad.join(", "),
            values.join(", ")
        ))
    }

    fn muscle(&mut self, params: &Json) -> Result<Json, HostError> {
        let name = self.figure(params)?;
        let rig = self.rig_of(&name);
        if flag(params, "save") {
            return Ok(j(&format!(r#"{{"file": "assets/muscles/{rig}.lisp", "forms": {}}}"#, self.muscles.len())));
        }
        if flag(params, "load") {
            self.muscles = start_muscles();
        }
        let rows: Vec<String> = self
            .muscles
            .iter()
            .map(|m| {
                format!(
                    r#"{{"role": "{}", "kp": {}, "kd": {}, "strength": {}, "range": [{}, {}]}}"#,
                    m.role,
                    n(m.kp),
                    n(m.kd),
                    n(m.strength),
                    n(m.range[0]),
                    n(m.range[1])
                )
            })
            .collect();
        Ok(j(&format!(r#"{{"rig": "{rig}", "muscles": [{}]}}"#, rows.join(", "))))
    }

    fn prop(&mut self, params: &Json) -> Result<Json, HostError> {
        let Some(id) = text_of(params, "id") else {
            return Ok(Json::Obj(vec![(String::from("props"), Json::Arr(self.props.clone()))]));
        };
        let same = |p: &Json| text_of(p, "id").as_deref() == Some(id.as_str());
        if flag(params, "off") {
            if !self.props.iter().any(same) {
                return Err(engine_error(&format!("there is no prop named {id} (anim.prop lists them)")));
            }
            self.props.retain(|p| !same(p));
            return Ok(j(&format!(r#"{{"prop": {{"id": "{id}", "off": true}}}}"#)));
        }
        let shape = match params.get("shape") {
            Some(shape @ Json::Obj(_)) if ["cylinder", "capsule", "box", "ball"].contains(&text_of(shape, "kind").unwrap_or_default().as_str()) => shape.clone(),
            _ => return Err(engine_error("shape: {kind: \"cylinder\"/\"capsule\"/\"box\"/\"ball\", r, len, size}")),
        };
        let mut entries = vec![(String::from("id"), Json::Str(id.clone())), (String::from("shape"), shape)];
        let world = match (params.get("in"), params.get("at")) {
            (Some(held @ Json::Obj(_)), _) => {
                let holder = text_of(held, "name").unwrap_or_default();
                let hand = text_of(held, "hand").unwrap_or_default();
                if !self.knows(&holder) {
                    return Err(Self::no_figure(&holder));
                }
                if hand != "L" && hand != "R" {
                    return Err(engine_error("in: {name, hand: \"L\" or \"R\"}"));
                }
                entries.push((String::from("in"), held.clone()));
                let o = self.origin(&holder);
                [o[0] + if hand == "L" { 0.26 } else { -0.26 }, o[1] + 0.89, o[2] + 0.03]
            }
            (None, Some(at)) => {
                let world = self.place("", Some(at))?;
                entries.push((String::from("at"), at.clone()));
                if let Some(along) = params.get("along") {
                    entries.push((String::from("along"), along.clone()));
                }
                world
            }
            _ => return Err(engine_error("in: {name, hand: \"L\"/\"R\"}, or at: a place and along: [x, y, z]")),
        };
        if let Some(mass) = params.get("mass") {
            entries.push((String::from("mass"), mass.clone()));
        }
        entries.push((String::from("world"), j(&format!("[{}, {}, {}]", n(world[0]), n(world[1]), n(world[2])))));
        let prop = Json::Obj(entries);
        self.props.retain(|p| !same(p));
        self.props.push(prop.clone());
        Ok(Json::Obj(vec![(String::from("prop"), prop)]))
    }

    fn hand(&mut self, params: &Json) -> Result<Json, HostError> {
        let name = self.figure(params)?;
        let side = text_of(params, "side").unwrap_or_default();
        let sides: Vec<&str> = match side.as_str() {
            "left" => vec!["left"],
            "right" => vec!["right"],
            "both" => vec!["left", "right"],
            _ => return Err(engine_error("side: \"left\", \"right\" or \"both\"")),
        };
        // what is asked of the hand: to let go, to grip a prop, to take a form; or nothing, and only its state
        let asked: Option<(String, &str)> = if flag(params, "release") {
            Some((String::from("release"), "opening"))
        } else if let Some(prop) = text_of(params, "grip") {
            if !self.props.iter().any(|p| text_of(p, "id").as_deref() == Some(prop.as_str())) {
                return Err(engine_error(&format!("there is no prop named {prop} (anim.prop lists them)")));
            }
            Some((String::from("grip"), "closing"))
        } else if let Some(form) = text_of(params, "form") {
            if !HAND_FORMS.contains(&form.as_str()) {
                return Err(engine_error(&format!("form \"{form}\": {}", HAND_FORMS.join(", "))));
            }
            Some((form, "closing"))
        } else {
            None
        };
        let mut out = Vec::new();
        for s in sides {
            let at = match self.hands.iter().position(|h| h.0 == name && h.1 == s) {
                Some(i) => i,
                None => {
                    self.hands.push((name.clone(), s.to_string(), String::from("relaxed"), String::from("free")));
                    self.hands.len() - 1
                }
            };
            match &asked {
                Some((intent, state)) => {
                    self.hands[at].2 = intent.clone();
                    self.hands[at].3 = state.to_string();
                }
                // by the time it is asked about, a hand that was closing holds and one that was opening is free
                None => {
                    let settled = match self.hands[at].3.as_str() {
                        "closing" => "holding",
                        "opening" => "free",
                        other => other,
                    }
                    .to_string();
                    self.hands[at].3 = settled;
                }
            }
            let (intent, state) = (self.hands[at].2.clone(), self.hands[at].3.clone());
            let grip = intent == "grip";
            out.push((
                s.to_string(),
                j(&format!(
                    r#"{{"side": "{s}", "intent": "{intent}", "state": "{state}", "contacts": {}, "arch_deg": {}, "grip_n": {}, "holds": {grip}, "slip_margin": {},
                        "tendon": {{"index": 0.0, "middle": 0.2, "ring": 0.5, "pinky": 0.7}}}}"#,
                    if grip { 11 } else { 0 },
                    if grip { "14.0" } else { "4.0" },
                    if grip { "290.0" } else { "0.0" },
                    if grip { "2.4" } else { "0.0" },
                )),
            ));
        }
        Ok(if side == "both" {
            Json::Obj(vec![(String::from("hands"), Json::Obj(out))])
        } else {
            Json::Obj(vec![(String::from("hand"), out.remove(0).1)])
        })
    }

    fn phase(&mut self, params: &Json) -> Result<Json, HostError> {
        let name = self.figure(params)?;
        let at = match self.gaits.iter().position(|g| g.0 == name) {
            Some(i) => i,
            None => {
                let gait = Gait { on: false, pace: 0.5, turn: 0.0, style: String::from(r#"{"neutral": 1.0}"#), brain: String::from("net") };
                self.gaits.push((name.clone(), gait));
                self.gaits.len() - 1
            }
        };
        let mut g = self.gaits[at].1.clone();
        let unknown = |s: &str| engine_error(&format!("there is no style named \"{s}\" (anim.phase.styles lists them)"));
        if ["pace", "speed", "style", "turn", "toward", "blend", "brain"].iter().any(|k| params.get(k).is_some()) {
            g.on = true;
        }
        if let Some(pace) = num_of(params, "pace") {
            g.pace = pace;
        }
        if let Some(speed) = num_of(params, "speed") {
            g.pace = speed / 2.7;
        }
        if let Some(turn) = num_of(params, "turn") {
            g.turn = turn;
        }
        match params.get("style") {
            None => {}
            Some(Json::Str(s)) => {
                if !self.styles.iter().any(|x| &x.0 == s) {
                    return Err(unknown(s));
                }
                g.style = format!(r#"{{"{s}": 1.0}}"#);
            }
            Some(mix @ Json::Obj(parts)) => {
                if let Some((s, _)) = parts.iter().find(|(k, _)| !self.styles.iter().any(|x| &x.0 == k)) {
                    return Err(unknown(s));
                }
                g.style = mix.write();
            }
            Some(v) => {
                if numbers(Some(v), 8).is_none() {
                    return Err(engine_error("style: a name, {name: weight} or 8 numbers"));
                }
                g.style = String::from(r#"{"custom": 1.0}"#);
            }
        }
        if let Some(brain) = text_of(params, "brain") {
            if brain != "net" && brain != "model" {
                return Err(engine_error("brain: \"net\" or \"model\""));
            }
            g.brain = brain;
        }
        if params.get("toward").is_some() {
            self.place(&name, params.get("toward"))?;
        }
        if flag(params, "off") {
            g.on = false;
        }
        self.gaits[at].1 = g.clone();
        let o = self.origin(&name);
        let speed = g.pace * 2.7;
        let cadence = if g.pace > 0.0 { 0.6 + 0.65 * g.pace } else { 0.0 };
        Ok(j(&format!(
            r#"{{"phase": {{"on": {}, "phase": 0.37, "pace": {}, "speed_mps": {}, "cadence_hz": {}, "stride_m": {}, "heading_deg": 12.0, "turn_dps": {},
                "style": {}, "brain": "{}", "feet": {{"left": true, "right": {}}}, "path": [[{}, {}], [{}, {}], [{}, {}]]}}}}"#,
            g.on,
            n(g.pace),
            n(speed),
            n(cadence),
            n(if cadence > 0.0 { speed / cadence } else { 0.0 }),
            n(g.turn),
            g.style,
            g.brain,
            g.pace == 0.0,
            n(o[0]),
            n(o[2]),
            n(o[0] + 0.1 * speed),
            n(o[2] + 0.5 * speed),
            n(o[0] + 0.3 * speed),
            n(o[2] + 1.0 * speed),
        )))
    }

    fn style_json(name: &str, dims: &[f64; 8]) -> String {
        let parts: Vec<String> = GAIT_DIMS.iter().zip(dims).map(|(k, v)| format!(r#""{k}": {}"#, n(*v))).collect();
        format!(r#"{{"name": "{name}", "dims": {{{}}}}}"#, parts.join(", "))
    }

    fn styles_reply(&self) -> Json {
        let names: Vec<String> = GAIT_DIMS.iter().map(|d| format!("\"{d}\"")).collect();
        let rows: Vec<String> = self.styles.iter().map(|s| Self::style_json(&s.0, &s.1)).collect();
        j(&format!(r#"{{"dims": [{}], "styles": [{}]}}"#, names.join(", "), rows.join(", ")))
    }

    fn style_put(&mut self, params: &Json) -> Result<Json, HostError> {
        let (Some(id), Some(Json::Obj(given))) = (text_of(params, "id"), params.get("dims")) else {
            return Err(engine_error("id: the style's name, and dims: {slump: 0.7, ..}"));
        };
        let mut dims = [0.0; 8];
        for (k, v) in given {
            let x = match v {
                Json::Int(i) => Some(*i as f64),
                Json::Float(f) => Some(*f),
                _ => None,
            };
            let (Some(i), Some(x)) = (GAIT_DIMS.iter().position(|d| *d == k.as_str()), x) else {
                return Err(engine_error(&format!("dims: {k} is not one of {}, each a number", GAIT_DIMS.join(", "))));
            };
            dims[i] = x;
        }
        self.styles.retain(|s| s.0 != id);
        self.styles.push((id.clone(), dims));
        Ok(j(&format!(r#"{{"style": {}}}"#, Self::style_json(&id, &dims))))
    }

    /// One joint as `anim.anat.joint` answers it. Inside `anim.anat` the role is the key, so it is left out.
    fn joint_json(&self, role: &str) -> String {
        format!(r#"{{"role": "{role}", {}}}"#, self.joint_fields(role))
    }

    fn joint_fields(&self, role: &str) -> String {
        let elbow = role.starts_with("forearm.");
        let hinge = elbow || role.starts_with("shin.");
        let (range, strength) = match self.joints.iter().find(|q| q.0 == role) {
            Some(q) => (q.1.clone(), q.2),
            None => (
                String::from(if elbow {
                    "[0, 150]"
                } else if hinge {
                    "[0, 140]"
                } else {
                    r#"{"x": [-60, 120], "y": [-45, 45], "z": [-40, 40]}"#
                }),
                if elbow { 72.0 } else { 180.0 },
            ),
        };
        format!(
            r#""kind": "{}", "axis": {}, "range": {range}, "strength_nm": {}"#,
            if hinge { "hinge" } else { "ball" },
            if elbow {
                "[-1, 0, 0]"
            } else if hinge {
                "[1, 0, 0]"
            } else {
                "[0, 0, 0]"
            },
            n(strength)
        )
    }

    fn anat(&mut self, params: &Json) -> Result<Json, HostError> {
        self.body(params)?;
        if let Some(key) = text_of(params, "key") {
            if !["stature", "mass", "sex"].contains(&key.as_str()) {
                return Err(engine_error("key: stature, mass or sex"));
            }
            if params.get("value").is_some() {
                match (key.as_str(), num_of(params, "value"), text_of(params, "value")) {
                    ("stature", Some(x), _) => self.stature = x,
                    ("mass", Some(x), _) => self.mass = x,
                    ("sex", _, Some(s)) => self.sex = s,
                    _ => return Err(engine_error(&format!("value: {key} takes {}", if key == "sex" { "\"m\" or \"f\"" } else { "a number" }))),
                }
            }
            let value = match key.as_str() {
                "stature" => n(self.stature),
                "mass" => n(self.mass),
                _ => format!("\"{}\"", self.sex),
            };
            return Ok(j(&format!(r#"{{"key": "{key}", "value": {value}}}"#)));
        }
        let joints: Vec<String> = BODY_ROLES.iter().map(|r| format!(r#""{r}": {{{}}}"#, self.joint_fields(r))).collect();
        Ok(j(&format!(
            r#"{{"anat": {{"stature_m": {}, "mass_kg": {}, "sex": "{}",
                "segments": {{"thigh.R": {{"length_m": 0.44, "radius_m": 0.08, "mass_kg": {}}}, "shin.R": {{"length_m": 0.42, "radius_m": 0.055, "mass_kg": {}}},
                             "forearm.R": {{"length_m": 0.27, "radius_m": 0.04, "mass_kg": {}}}}},
                "joints": {{{}}}}}}}"#,
            n(self.stature),
            n(self.mass),
            self.sex,
            n(self.mass * 0.1),
            n(self.mass * 0.0465),
            n(self.mass * 0.016),
            joints.join(", ")
        )))
    }

    fn anat_joint(&mut self, params: &Json) -> Result<Json, HostError> {
        self.body(params)?;
        let Some(role) = text_of(params, "role") else {
            return Err(engine_error("role: the joint's bone"));
        };
        if !BODY_ROLES.contains(&role.as_str()) {
            return Err(engine_error(&format!("the rig kata_m has no bone with the role {role} (rig.describe lists its roles)")));
        }
        if params.get("range").is_some() || params.get("strength").is_some() {
            let now = j(&self.joint_json(&role));
            let range = params.get("range").or(now.get("range")).map(Json::write).unwrap_or_default();
            let strength = num_of(params, "strength").or(num_of(&now, "strength_nm")).unwrap_or(72.0);
            self.joints.retain(|q| q.0 != role);
            self.joints.push((role.clone(), range, strength));
        }
        Ok(j(&format!(r#"{{"joint": {}}}"#, self.joint_json(&role))))
    }

    fn anat_hand(&mut self, params: &Json) -> Result<Json, HostError> {
        self.body(params)?;
        let side = text_of(params, "side").unwrap_or_default();
        if side != "left" && side != "right" {
            return Err(engine_error("side: \"left\" or \"right\""));
        }
        if let Some(pose @ Json::Obj(parts)) = params.get("pose") {
            if let Some((k, _)) = parts.iter().find(|(k, _)| !HAND_FORMS.contains(&k.as_str())) {
                return Err(engine_error(&format!("pose: {k} is not a hand shape: {}", HAND_FORMS.join(", "))));
            }
            self.poses.retain(|p| p.0 != side);
            self.poses.push((side.clone(), pose.write()));
        }
        let pose = self.poses.iter().find(|p| p.0 == side).map(|p| p.1.clone()).unwrap_or_else(|| String::from(r#"{"relaxed": 1.0}"#));
        let forms: Vec<String> = HAND_FORMS.iter().map(|f| format!("\"{f}\"")).collect();
        Ok(j(&format!(
            r#"{{"hand": {{"length_m": 0.19, "digits": {{"thumb": {{"lengths_m": [0.046, 0.034, 0.027], "ranges": [[-20, 45], [0, 55], [0, 80]]}},
                "index": {{"lengths_m": [0.045, 0.026, 0.019], "ranges": [[-20, 90], [0, 110], [0, 80]]}}}}, "pose": {pose}, "synergies": [{}]}}}}"#,
            forms.join(", ")
        )))
    }
}
