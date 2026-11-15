//! The rig./anim. methods (docs/AGENT_API.md "anim"): through serve.rs (wpctl) or headless
//! `worldplanner --anim <method> '{json}'`. One call can save, bake, check and sheet a clip (anim.clip.save).
use super::beats::{self, Baked, Clip};
use super::check;
use super::rig::{self, Rig};
use super::sheet;
use serde_json::{json, Value};
use std::path::PathBuf;

pub fn rig_path(name: &str) -> PathBuf {
    if name.ends_with(".json") { super::repo(name) } else { super::repo(&format!("assets/rigs/{name}.rig.json")) }
}

pub fn clip_path(name: &str) -> PathBuf {
    if name.ends_with(".json") { super::repo(name) } else { super::repo(&format!("assets/anims/{name}.beats.json")) }
}

pub fn load_rig(name: &str) -> Result<Rig, String> {
    Rig::load(&rig_path(name))
}

fn s<'a>(p: &'a Value, k: &str) -> Option<&'a str> {
    p.get(k).and_then(|v| v.as_str())
}

fn safe(name: &str) -> Result<(), String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(format!("name \"{name}\": letters, digits, _ and -"));
    }
    Ok(())
}

fn r2(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
}

/// A compact rig summary an AI can author against: roles with their rest positions (body space, metres)
pub fn describe(rig: &Rig) -> Value {
    let roles: serde_json::Map<String, Value> = rig
        .roles
        .iter()
        .map(|(r, &b)| {
            let p = rig.bones[b].p_rest;
            (r.clone(), json!({"bone": rig.bones[b].name, "rest": [r2(p.x), r2(p.y), r2(p.z)]}))
        })
        .collect();
    let reach: serde_json::Map<String, Value> = rig.roles.iter().filter(|(r, _)| r.starts_with("hand.") || r.starts_with("foot.")).map(|(r, &b)| (r.clone(), json!(r2(rig.chain_len(b))))).collect();
    json!({"name": rig.file.name, "source": rig.file.source, "bones": rig.bones.len(), "height_m": r2(rig.height), "leg_m": r2(rig.leg),
           "roles": roles, "limb_len_m": reach, "chains": rig.file.chains, "contacts": rig.contacts.iter().map(|c| c.role.clone()).collect::<Vec<_>>(),
           "sockets": rig.sockets.keys().collect::<Vec<_>>(), "springs": rig.file.springs.keys().collect::<Vec<_>>(),
           "feels": beats::FEELS, "eases": beats::EASES, "spaces": beats::SPACES})
}

/// The clip from params: `beats` (an inline clip object) or `clip` (a name in assets/anims or a path)
fn clip_of(p: &Value) -> Result<Clip, String> {
    if let Some(b) = p.get("beats").filter(|b| b.is_object()) {
        return Clip::parse(b, s(p, "name").unwrap_or("inline"));
    }
    let c = s(p, "clip").ok_or("clip: a beats name (assets/anims/<name>.beats.json) or a path; or beats: {...}")?;
    Clip::load(&clip_path(c))
}

fn bake_check(p: &Value) -> Result<(Rig, Baked, check::Report), String> {
    // a take (take.rs) is named like a clip
    if let Some(d) = s(p, "clip").filter(|_| !p.get("beats").is_some_and(|b| b.is_object())).and_then(super::take::find) {
        let rig = load_rig(s(p, "rig").unwrap_or(&d.rig))?;
        let b = super::take::baked(&rig, &d)?;
        let r = check::check(&rig, &b);
        return Ok((rig, b, r));
    }
    let clip = clip_of(p)?;
    let rig = load_rig(s(p, "rig").unwrap_or(&clip.rig))?;
    let b = beats::bake(&rig, &clip)?;
    let r = check::check(&rig, &b);
    Ok((rig, b, r))
}

fn out_dir(p: &Value, b: &Baked) -> PathBuf {
    match s(p, "out") {
        Some(o) => super::repo(o),
        None => super::repo(&format!("scripts/out/anim/{}.{}", b.name, b.rig)),
    }
}

pub fn call(m: &str, p: &Value) -> Result<Value, String> {
    match m {
        "rig.map" => {
            let glb = s(p, "glb").unwrap_or("assets/characters/mannequin.glb");
            let name = match s(p, "name") {
                Some(n) => n.to_string(),
                None => std::path::Path::new(glb).file_stem().and_then(|x| x.to_str()).unwrap_or("rig").to_string(),
            };
            safe(&name)?;
            let f = rig::map(glb, &name)?;
            let out = s(p, "out").map(super::repo).unwrap_or_else(|| rig_path(&name));
            if let Some(d) = out.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::write(&out, serde_json::to_string_pretty(&f).map_err(|e| e.to_string())? + "\n").map_err(|e| format!("{}: {e}", out.display()))?;
            let mut d = describe(&Rig::build(f)?);
            d["path"] = json!(out.to_string_lossy());
            Ok(d)
        }
        "rig.load" | "rig.describe" => Ok(describe(&load_rig(s(p, "rig").unwrap_or("mannequin"))?)),
        "anim.pose" => {
            let rig_name = s(p, "rig").unwrap_or("mannequin");
            let mut beat = json!({"t": 0});
            if let Some(ps) = s(p, "pose") {
                beat["pose"] = json!(ps);
            }
            if let Some(t) = p.get("targets") {
                beat["targets"] = t.clone();
            }
            let clip = Clip::parse(&json!({"rig": rig_name, "units": s(p, "units").unwrap_or("m"), "beats": [beat], "secondary": "off"}), s(p, "name").unwrap_or("pose"))?;
            let rig = load_rig(rig_name)?;
            let b = beats::bake(&rig, &clip)?;
            let r = check::check(&rig, &b);
            let w = rig.fk(&b.frames[0].pose);
            let joints: serde_json::Map<String, Value> = ["pelvis", "chest", "head", "hand.L", "hand.R", "foot.L", "foot.R"].iter().filter_map(|role| rig.role(role).map(|i| (role.to_string(), json!([r2(w.pos[i].x), r2(w.pos[i].y), r2(w.pos[i].z)])))).collect();
            let com = rig.com(&w);
            let mut out = json!({"com": [r2(com.x), r2(com.y), r2(com.z)], "balance_out_cm": r2(b.frames[0].balance_cm), "joints": joints, "check": r.json(&b)});
            if let Some(path) = s(p, "png") {
                let path = super::repo(path);
                sheet::pose_png(&rig, &b, &path)?;
                out["png"] = json!(path.to_string_lossy());
            }
            Ok(out)
        }
        "anim.clip.save" => {
            let name = s(p, "name").ok_or("name: the clip's file name (assets/anims/<name>.beats.json)")?;
            safe(name)?;
            let bv = p.get("beats").filter(|b| b.is_object()).ok_or("beats: the whole clip object {rig, fps, loop, feel, beats: [...], layers}")?;
            Clip::parse(bv, name)?;
            let path = clip_path(name);
            if let Some(d) = path.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, serde_json::to_string_pretty(bv).unwrap_or_default() + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
            let mut out = json!({"path": path.to_string_lossy()});
            let want_check = p.get("check").and_then(|x| x.as_bool()).unwrap_or(true);
            let want_sheet = p.get("sheet").and_then(|x| x.as_bool()).unwrap_or(false);
            if want_check || want_sheet {
                let q = json!({"clip": name, "rig": s(p, "rig"), "out": s(p, "out")});
                let (rig, b, r) = bake_check(&q)?;
                out["check"] = r.json(&b);
                if want_sheet {
                    out["sheet"] = sheet::sheet(&rig, &b, &r, &out_dir(&q, &b), p.get("gif").and_then(|x| x.as_bool()).unwrap_or(true))?;
                }
            }
            Ok(out)
        }
        "anim.check" => {
            let (_, b, r) = bake_check(p)?;
            Ok(r.json(&b))
        }
        "anim.sheet" => {
            let (rig, b, r) = bake_check(p)?;
            let mut out = sheet::sheet(&rig, &b, &r, &out_dir(p, &b), p.get("gif").and_then(|x| x.as_bool()).unwrap_or(true))?;
            out["check"] = r.json(&b);
            Ok(out)
        }
        "anim.film" => {
            // a clip or a take as a film strip with its motion curves (sheet.rs film)
            let (rig, b, r) = bake_check(p)?;
            let mut out = sheet::film(&rig, &b, &r, &out_dir(p, &b), p)?;
            out["score"] = json!(r.score.round());
            out["pass"] = json!(r.pass);
            out["fails"] = json!(r.fails);
            out["hints"] = json!(r.hints.iter().take(8).collect::<Vec<_>>());
            Ok(out)
        }
        // the lessons (never-do rules): anim.lesson.list, .get, .put, .rules
        m if m.starts_with("anim.lesson.") => super::lessons::call(&m[5..], p),
        // motion drafts from an outside model (docs/DRAFT.md): anim.draft, .providers, .list
        m if m == "anim.draft" || m.starts_with("anim.draft.") => super::draft::call(&m[5..], p),
        // the Crucible: a reference motion against the rig: anim.crucible.list, .run, .harvest
        m if m.starts_with("anim.crucible.") => super::crucible::call(&m[5..], p),
        "anim.trace" => {
            // frame by frame, how some bones are turned (as the limits read it) and how far each moved since the
            // frame before: where a pop, a stop or a held joint comes from. raw: true bakes with no lesson in force
            let clip = clip_of(p)?;
            let rig = load_rig(s(p, "rig").unwrap_or(&clip.rig))?;
            let raw = p.get("raw").and_then(|x| x.as_bool()).unwrap_or(false);
            let b = if raw { beats::bake_with(&rig, &clip, &super::laws::Laws::none())? } else { beats::bake(&rig, &clip)? };
            let roles: Vec<String> = p.get("roles").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
            if roles.is_empty() {
                return Err("roles: the bones to trace, by role: [\"forearm.L\", \"shin.R\"]".into());
            }
            let last = b.frames.len().saturating_sub(1);
            let from = (p.get("from").and_then(|x| x.as_u64()).unwrap_or(0) as usize).min(last);
            let to = p.get("to").and_then(|x| x.as_u64()).map(|x| x as usize).unwrap_or(last).min(last);
            let mut out = serde_json::Map::new();
            for role in &roles {
                let i = rig.role(role).ok_or_else(|| format!("the rig {} has no {role}", rig.file.name))?;
                let rows: Vec<Value> = (from..=to)
                    .map(|f| {
                        let (_, v) = rig.split(i, b.frames[f].pose.rot[i]);
                        let st = if f > 0 { super::laws::step_deg(b.frames[f - 1].pose.rot[i], b.frames[f].pose.rot[i]) } else { 0.0 };
                        json!([f, r2(v[0].to_degrees()), r2(v[1].to_degrees()), r2(v[2].to_degrees()), r2(st)])
                    })
                    .collect();
                out.insert(role.clone(), json!(rows));
            }
            Ok(json!({"clip": b.name, "rig": b.rig, "raw": raw, "columns": ["frame", "x", "y", "z", "step"], "roles": out, "beats": b.beats.iter().map(|(t, n)| json!([t, n])).collect::<Vec<_>>()}))
        }
        // KATA's gait styles are plain data: no figure needed
        "anim.phase.styles" => super::kata::styles(),
        "anim.phase.style" => super::kata::style_put(p),
        "anim.play" | "anim.mod" | "anim.clock" | "anim.take" | "anim.phys" | "anim.phys.push" | "anim.inpaint" | "anim.phase" | "anim.hand" | "anim.prop" | "anim.grad" | "anim.muscle" | "anim.anat" | "anim.anat.joint" | "anim.anat.fit" | "anim.anat.check" | "anim.anat.hand" | "anim.export" => Err(format!("{m} needs the running engine: wpctl {m} against worldplanner --serve")),
        _ => Err(format!("no method {m}: rig.map, rig.load, rig.describe, anim.pose, anim.clip.save, anim.check, anim.sheet, anim.film, anim.take, anim.play, anim.lesson.list, anim.lesson.get, anim.lesson.put, anim.lesson.rules, anim.crucible.list, anim.crucible.run, anim.crucible.harvest, anim.mod, anim.trace")),
    }
}

/// serve.rs entry: anim.play needs the world, the rest are pure
pub fn serve(world: &mut bevy::prelude::World, m: &str, p: &Value) -> Result<Value, String> {
    match m {
        "anim.play" => super::play::start(world, p),
        "anim.mod" => super::play::joint_mod(world, p),
        "anim.clock" => super::play::clock(p),
        "anim.take" => super::take::call(world, p),
        "anim.phys" | "anim.phys.push" | "anim.inpaint" | "anim.phase" | "anim.hand" | "anim.prop" | "anim.grad" | "anim.muscle" | "anim.anat" | "anim.anat.joint" | "anim.anat.fit" | "anim.anat.check" | "anim.anat.hand" | "anim.export" => super::kata::call(world, m, p),
        _ => call(m, p),
    }
}

#[cfg(test)]
mod tests {
    /// The AN1 proof: the 6 beats clips pass check on the mannequin and on the stocky rig, unedited
    #[test]
    fn anim_proof_clips_pass_on_both_rigs() {
        for rig in ["mannequin", "mannequin_stocky"] {
            for c in ["idle", "walk", "jump", "punch_combo", "wave", "sit_stand"] {
                let r = super::call("anim.check", &serde_json::json!({"clip": c, "rig": rig})).unwrap();
                assert!(r["pass"].as_bool().unwrap_or(false), "{c} on {rig}: {r}");
            }
        }
    }

    /// A foot that a beat places and the next beat places again on the same spot stays there. It used to swing a
    /// second time, from the spot it had stood on before the first swing: a jump back in one frame (a pop), and
    /// a foot in the air for as long as the second beat lasted.
    #[test]
    fn a_foot_placed_twice_on_one_place_does_not_swing_again() {
        for rig in ["mannequin", "mannequin_stocky"] {
            let down = serde_json::json!({"pos": [-0.1, 0.0, 0.3], "plant": true, "ease": "inout"});
            let clip = serde_json::json!({"name": "foot_twice_test", "rig": rig, "beats": {"units": "leg", "balance": "dynamic", "beats": [
                {"t": 0, "pose": "idle"},
                {"t": 8, "targets": {"foot.R": "planted", "pelvis": {"drop": 0.04, "offset": [0.03, 0.0, 0.0], "lean": -2.0}}},
                {"t": 22, "targets": {"foot.R": down}},
                {"t": 40, "targets": {"foot.R": down, "pelvis": {"drop": 0.06}}},
                {"t": 52, "targets": {"foot.R": "planted"}}]}});
            let r = super::call("anim.check", &clip).unwrap();
            let fails = r["fails"].to_string();
            assert!(!fails.contains("pop") && !fails.contains("balance"), "{rig}: the foot swings a second time: {r}");
        }
    }

    /// A hand that holds on to the other hand (a two-handed grip, `socket:grip.R`) is solved after it, so it
    /// reaches the grip where that hand IS in this frame. Solved together with it, it aimed at where the other
    /// hand had been before its own solve and missed the grip by 20 to 30 cm.
    #[test]
    fn a_hand_reaches_the_other_hands_grip() {
        for rig in ["mannequin", "mannequin_stocky"] {
            let grip = serde_json::json!({"pos": [0.0, 0.0, 0.0], "space": "socket:grip.R"});
            let clip = serde_json::json!({"name": "two_hand_grip_test", "rig": rig, "beats": {"units": "leg", "beats": [
                {"t": 0, "pose": "idle", "targets": {
                    "hand.R": {"dir": [0.3, -0.5, 0.8], "reach": 0.6, "space": "rig:upperarm.R"}, "hand.L": grip}},
                {"t": 14, "targets": {
                    "hand.R": {"dir": [0.25, 0.45, 0.75], "reach": 0.6, "space": "rig:upperarm.R"}, "hand.L": grip,
                    "pelvis": {"drop": 0.05, "offset": [0.03, 0.0, 0.0], "lean": -2.0}}},
                {"t": 30, "pose": "idle", "targets": {
                    "hand.R": {"dir": [0.3, -0.5, 0.8], "reach": 0.6, "space": "rig:upperarm.R"}, "hand.L": grip}}]}});
            let r = super::call("anim.check", &clip).unwrap();
            let miss = r["numbers"]["socket_cm"].as_f64().unwrap_or(99.0);
            assert!(miss <= 2.0, "{rig}: the left hand misses the right hand's grip by {miss} cm: {r}");
        }
    }
}
