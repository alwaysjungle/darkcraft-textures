//! KATA's backward physics in the engine (engine/ea_kata/KATA.md 4.2): the slope of the tracking error toward
//! muscle settings, and the muscle settings themselves as joint-mods.
//!
//! - `anim.grad` runs a figure's last frames of physics again, backward (ea_kata `grad::grad`): the same
//!   start, the same muscle targets and helper targets frame by frame, and gives the exact slope of the
//!   loss toward every setting asked for. The work is done on a thread of its own, beside the engine's
//!   frames: the call that starts it gives a job number, later calls with that number give the answer when
//!   it is there.
//! - `anim.mod` with `mode: "muscle"` (kp, kd, strength) or `mode: "limit"` (range) hot-patches one muscle
//!   or one joint's range while the figure moves. Given a RIG's name in place of a figure's, it holds for
//!   every figure of that rig, those playing now and those made later. A range is never wider than the
//!   body's own envelope (the reply's `anat` says when it was held).
//! - `anim.muscle` lists the muscles; `save` writes them to `assets/muscles/<rig>.lisp` as joint-mod forms
//!   (code that is also data), `load` reads that file again. A rig's file is loaded for every figure of that
//!   rig when its body is made.
//!
//! WHAT THE SLOPES ARE NOT: the replay holds every frame's targets as they were, so a slope does not know
//! that the balance feedback and the planner would have answered a changed muscle differently. It is the
//! slope of "the same commands, other muscles".
use super::kata::{r, Figure};
use ea_kata::grad::{self, Loss, Rollout, Wrt};
use ea_kata::spec::{Joint, Pose as BodyPose};
use ea_kata::track::Muscle;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// Gradient jobs by number: None while the thread works, then its answer until it is fetched
static JOBS: Mutex<BTreeMap<u64, Option<Result<Value, String>>>> = Mutex::new(BTreeMap::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

/// One muscle's settings given for a whole rig: role -> (kp, kd, strength, range in radians)
type RigMod = (Option<f64>, Option<f64>, Option<f64>, Option<[[f64; 2]; 3]>);
static RIG_MODS: Mutex<BTreeMap<String, BTreeMap<String, RigMod>>> = Mutex::new(BTreeMap::new());
/// The rigs whose muscle file has been looked for
static RIG_FILES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn muscle_file(rig: &str) -> std::path::PathBuf {
    super::repo(&format!("assets/muscles/{rig}.lisp"))
}

fn range_json(limit: &[[f64; 2]; 3], hinge: bool) -> Value {
    let deg = |x: f64| r(x.to_degrees(), 1);
    if hinge {
        json!([deg(limit[0][0]), deg(limit[0][1])])
    } else {
        json!({"x": [deg(limit[0][0]), deg(limit[0][1])], "y": [deg(limit[1][0]), deg(limit[1][1])], "z": [deg(limit[2][0]), deg(limit[2][1])]})
    }
}

fn muscle_json(role: &str, m: &Muscle, hinge: bool) -> Value {
    json!({"role": role, "kp": r(m.kp, 2), "kd": r(m.kd, 3), "strength": if m.strength.is_finite() { json!(r(m.strength, 1)) } else { Value::Null }, "range": range_json(&m.limit, hinge)})
}

/// A range from the wire, degrees, laid over the range the joint has (radians): `[lo, hi]` for a hinge,
/// `{x: [lo, hi], y: .., z: ..}` otherwise (the angles not named stay)
fn range_of(v: &Value, now: [[f64; 2]; 3], hinge: bool) -> Result<[[f64; 2]; 3], String> {
    let help = "range: [lo, hi] in degrees for a hinge, {x: [lo, hi], y: [lo, hi], z: [lo, hi]} otherwise";
    let pair = |v: &Value| -> Result<[f64; 2], String> {
        let a = v.as_array().filter(|a| a.len() == 2).ok_or(help)?;
        let (lo, hi) = (a[0].as_f64().filter(|x| x.is_finite()).ok_or(help)?, a[1].as_f64().filter(|x| x.is_finite()).ok_or(help)?);
        if lo > hi {
            return Err(format!("range: the low end ({lo}) is above the high end ({hi})"));
        }
        Ok([lo.to_radians(), hi.to_radians()])
    };
    let mut out = now;
    match v {
        Value::Array(_) if hinge => out[0] = pair(v)?,
        Value::Array(_) => return Err(format!("this joint is not a hinge: it has three angles. {help}")),
        Value::Object(o) => {
            for (row, key) in ["x", "y", "z"].iter().enumerate() {
                if let Some(p) = o.get(*key) {
                    out[row] = pair(p)?;
                }
            }
        }
        _ => return Err(help.into()),
    }
    Ok(out)
}

impl Figure {
    fn is_hinge(&self, link: usize) -> bool {
        matches!(self.body.human.links[link].joint, Joint::Hinge { .. })
    }

    fn joint_names(&self) -> String {
        self.body.human.links.iter().skip(1).map(|l| l.name.as_str()).collect::<Vec<_>>().join(" ")
    }

    /// `anim.grad` with a figure: starts the job and gives its number
    pub fn grad_start(&self, p: &Value) -> Result<Value, String> {
        if !self.on {
            return Err("physics is off for this figure, so there is nothing to run backward: (physics :on), let it move, then ask".into());
        }
        let frames = match p.get("frames") {
            None | Some(Value::Null) => 60,
            Some(v) => v.as_u64().filter(|n| (2..=3600).contains(n)).ok_or("frames: a whole number from 2 to 3600")? as usize,
        };
        let hist = self.tracker.history(frames);
        if hist.len() < 2 {
            return Err(format!("the physics body has {} frames behind it: let it run a little, then ask", hist.len()));
        }
        let spec = self.body.human.clone();
        let links: Vec<usize> = match p.get("roles") {
            None | Some(Value::Null) => (1..spec.links.len()).collect(),
            Some(Value::String(s)) if s == "all" => (1..spec.links.len()).collect(),
            Some(Value::Array(a)) if !a.is_empty() => {
                let mut out = Vec::with_capacity(a.len());
                for x in a {
                    let role = x.as_str().ok_or("roles: \"all\" or a list of the body's joints, like [\"shin.L\", \"shin.R\"]")?;
                    out.push(spec.find(role).filter(|i| *i > 0).ok_or_else(|| format!("the physics body has no joint called {role}; its joints are: {}", self.joint_names()))?);
                }
                out
            }
            _ => return Err("roles: \"all\" or a list of the body's joints, like [\"shin.L\", \"shin.R\"]".into()),
        };
        let settings: Vec<String> = match p.get("wrt") {
            None | Some(Value::Null) => vec!["kp".into(), "kd".into()],
            Some(Value::Array(a)) if !a.is_empty() => {
                let mut out = Vec::with_capacity(a.len());
                for x in a {
                    match x.as_str() {
                        Some(s) if ["kp", "kd", "strength", "limit"].contains(&s) => out.push(s.to_string()),
                        _ => return Err("wrt: a list of \"kp\", \"kd\", \"strength\", \"limit\"".into()),
                    }
                }
                out
            }
            _ => return Err("wrt: a list of \"kp\", \"kd\", \"strength\", \"limit\"".into()),
        };
        let names: Vec<&str> = links.iter().map(|&i| spec.links[i].name.as_str()).collect();
        let wrt = Wrt::named(&spec, &names, &settings.iter().map(|s| s.as_str()).collect::<Vec<_>>())?;
        let params = self.tracker.sim.params.clone();
        let rollout = Rollout::new(hist[0].state.clone(), hist[0].contacts.clone(), hist.iter().map(|h| h.control.clone()).collect(), hist[0].substeps);
        let reference: Vec<BodyPose> = hist.iter().map(|h| h.reference.clone()).collect();
        let mut values = Map::new();
        for &i in &links {
            if let Some(m) = self.tracker.muscle(i) {
                values.insert(spec.links[i].name.clone(), muscle_json(&spec.links[i].name, &m, self.is_hinge(i)));
            }
        }
        let n = hist.len();
        let job = NEXT.fetch_add(1, Ordering::Relaxed);
        JOBS.lock().map_err(|_| "the job table is locked".to_string())?.insert(job, None);
        let work = move || {
            let t0 = std::time::Instant::now();
            let run = || grad::grad(&spec, &params, &rollout, &reference, &Loss::default(), &wrt);
            // a job never hangs: if the physics stops on an error of its own, the answer says so
            let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_else(|_| Err("the gradient stopped on an error inside the physics; ask for fewer frames".into()));
            let out = ran.map(|g| {
                let per = g.per_doubling();
                let mut by_role: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
                for (k, (link, what)) in wrt.items.iter().enumerate() {
                    let hinge = matches!(spec.links[*link].joint, Joint::Hinge { .. });
                    let slope = per.get(k).copied().filter(|x| x.is_finite()).unwrap_or(0.0);
                    by_role.entry(spec.links[*link].name.clone()).or_default().insert(what.label(hinge), json!(slope));
                }
                json!({
                    "job": job, "done": true, "loss": g.loss,
                    "parts": {"track": g.parts.track, "root": g.parts.root, "effort": g.parts.effort, "smooth": g.parts.smooth},
                    "grad": by_role, "values": values, "frames": n, "steps": g.steps, "cut_steps": g.cut_steps,
                    "ms": t0.elapsed().as_millis() as u64,
                })
            });
            if let Ok(mut jobs) = JOBS.lock() {
                jobs.insert(job, Some(out));
            }
        };
        if std::thread::Builder::new().name(format!("kata-grad-{job}")).stack_size(64 << 20).spawn(work).is_err() {
            if let Ok(mut jobs) = JOBS.lock() {
                jobs.remove(&job);
            }
            return Err("the engine could not start a thread for the gradient".into());
        }
        Ok(json!({"job": job, "done": false}))
    }

    /// One muscle's settings as they are now, for a reply
    fn muscle_reply(&self, link: usize) -> Value {
        let role = &self.body.human.links[link].name;
        self.tracker.muscle(link).map(|m| muscle_json(role, &m, self.is_hinge(link))).unwrap_or(Value::Null)
    }

    /// Sets one muscle (None leaves a number as it is); the range is held to the body's envelope. Gives the
    /// `anat` verdict
    fn muscle_set(&mut self, link: usize, set: &RigMod) -> Result<Value, String> {
        let role = self.body.human.links[link].name.clone();
        let (kp, kd, strength, range) = *set;
        let mut anat = json!({"ok": true, "clamped": [], "why": ""});
        let range = match range {
            None => None,
            Some(mut want) => {
                // an end that was not given stays as the joint has it
                let now = self.tracker.muscle(link).map(|m| m.limit).unwrap_or([[0.0; 2]; 3]);
                for row in 0..3 {
                    for end in 0..2 {
                        if !want[row][end].is_finite() {
                            want[row][end] = now[row][end];
                        }
                    }
                }
                if let Some(j) = self.body.env.joint(&role) {
                    let rows = if self.is_hinge(link) { 1 } else { 3 };
                    let mut clamped = Vec::new();
                    for row in 0..rows {
                        let (lo, hi) = (j.range[row][0], j.range[row][1]);
                        if !(lo.is_finite() && hi.is_finite()) {
                            continue;
                        }
                        let held = [want[row][0].clamp(lo, hi), want[row][1].clamp(lo, hi)];
                        if (held[0] - want[row][0]).abs() > 1e-9 || (held[1] - want[row][1]).abs() > 1e-9 {
                            let (angle, asked) = (["x", "y", "z"][row], want[row]);
                            clamped.push(json!({"angle": angle, "asked": [r(asked[0].to_degrees(), 1), r(asked[1].to_degrees(), 1)], "held": [r(held[0].to_degrees(), 1), r(held[1].to_degrees(), 1)]}));
                            want[row] = held;
                        }
                    }
                    if !clamped.is_empty() {
                        anat = json!({"ok": false, "clamped": clamped, "why": format!("{role}'s range cannot be wider than the body's own: it was held to that")});
                    }
                }
                Some(want)
            }
        };
        self.tracker.set_muscle(link, kp, kd, strength, range)?;
        Ok(anat)
    }

    /// `anim.mod` with `mode: "muscle"` or `"limit"`: one muscle, or one joint's range, hot-patched.
    /// Gives (the reply, what was set: for a rig-wide change)
    pub fn muscle_mod(&mut self, p: &Value) -> Result<(Value, String, RigMod), String> {
        let role = p.get("role").and_then(|v| v.as_str()).ok_or("role: the joint whose muscle this is, like \"shin.R\"")?;
        let link = self.body.human.find(role).filter(|i| *i > 0).ok_or_else(|| format!("the physics body has no joint called {role}; its joints are: {}", self.joint_names()))?;
        let num = |key: &str| -> Result<Option<f64>, String> {
            match p.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v.as_f64().filter(|x| x.is_finite() && *x >= 0.0).map(Some).ok_or_else(|| format!("{key}: a number that is zero or above")),
            }
        };
        let mode = p.get("mode").and_then(|v| v.as_str()).unwrap_or("");
        let set: RigMod = match mode {
            "muscle" => {
                let (kp, kd, strength) = (num("kp")?, num("kd")?, num("strength")?);
                if kp.is_none() && kd.is_none() && strength.is_none() {
                    return Err("a muscle joint-mod changes :kp (how stiff), :kd (how damped) or :strength (its greatest torque, newton-metres): give at least one".into());
                }
                (kp, kd, strength, None)
            }
            "limit" => {
                let now = self.tracker.muscle(link).map(|m| m.limit).unwrap_or([[0.0; 2]; 3]);
                let want = range_of(p.get("range").unwrap_or(&Value::Null), now, self.is_hinge(link))?;
                (None, None, None, Some(want))
            }
            other => return Err(format!("mode \"{other}\": a muscle joint-mod has mode \"muscle\" or \"limit\"")),
        };
        let anat = self.muscle_set(link, &set)?;
        let mut m = self.muscle_reply(link);
        m["id"] = p.get("id").cloned().unwrap_or(Value::Null);
        m["mode"] = json!(mode);
        Ok((json!({"mod": m, "anat": anat}), role.to_string(), set))
    }

    /// What was given for this figure's whole rig is put on its muscles (when its body is made, and when a
    /// rig-wide joint-mod is given)
    pub fn rig_mods(&mut self, rig: &str) {
        load_rig_file(rig);
        let Some(table) = RIG_MODS.lock().ok().and_then(|t| t.get(rig).cloned()) else { return };
        for (role, set) in table {
            if let Some(link) = self.body.human.find(&role).filter(|i| *i > 0) {
                let _ = self.muscle_set(link, &set);
            }
        }
    }

    /// `anim.muscle`: the muscles; with `save` they are written to the rig's file, with `load` read from it
    pub fn muscles(&mut self, rig: &str, p: &Value) -> Result<Value, String> {
        let flag = |k: &str| p.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        if flag("load") {
            let path = muscle_file(rig);
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e} ((muscles-save) writes it)", path.display()))?;
            let table = parse_forms(&text)?;
            if let Ok(mut all) = RIG_MODS.lock() {
                all.insert(rig.to_string(), table);
            }
            self.rig_mods(rig);
        }
        let list: Vec<Value> = (1..self.body.human.links.len()).map(|i| self.muscle_reply(i)).collect();
        if flag("save") {
            let mut forms = Vec::with_capacity(2 * list.len());
            for i in 1..self.body.human.links.len() {
                let (role, hinge) = (self.body.human.links[i].name.clone(), self.is_hinge(i));
                let Some(m) = self.tracker.muscle(i) else { continue };
                let strength = if m.strength.is_finite() { format!(" :strength {}", r(m.strength, 2)) } else { String::new() };
                forms.push(format!("(joint-mod \"{rig}\" \"muscle.{role}\" :role \"{role}\" :mode \"muscle\" :kp {} :kd {}{strength})", r(m.kp, 3), r(m.kd, 4)));
                let deg = |x: f64| r(x.to_degrees(), 2);
                let range = if hinge {
                    format!("[{} {}]", deg(m.limit[0][0]), deg(m.limit[0][1]))
                } else {
                    format!("{{:x [{} {}] :y [{} {}] :z [{} {}]}}", deg(m.limit[0][0]), deg(m.limit[0][1]), deg(m.limit[1][0]), deg(m.limit[1][1]), deg(m.limit[2][0]), deg(m.limit[2][1]))
                };
                forms.push(format!("(joint-mod \"{rig}\" \"limit.{role}\" :role \"{role}\" :mode \"limit\" :range {range})"));
            }
            let path = muscle_file(rig);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            let text = format!(";; The muscles of the rig {rig}: KATA's physics body (engine/ea_kata/KATA.md 4.2).\n;; Written by (muscles-save); the engine loads it for every figure of this rig. Each line is a joint-mod form.\n{}\n", forms.join("\n"));
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            return Ok(json!({"rig": rig, "file": format!("assets/muscles/{rig}.lisp"), "forms": forms, "muscles": list}));
        }
        Ok(json!({"rig": rig, "muscles": list}))
    }
}

/// `anim.grad` with a job number: `{job, done: false}` while it works, then the answer (once)
pub fn grad_poll(p: &Value) -> Result<Value, String> {
    let job = p.get("job").and_then(|v| v.as_u64()).ok_or("job: the number anim.grad gave when it started")?;
    let mut jobs = JOBS.lock().map_err(|_| "the job table is locked".to_string())?;
    match jobs.get(&job) {
        None => Err(format!("there is no gradient job {job} (a job is forgotten once its answer has been fetched)")),
        Some(None) => Ok(json!({"job": job, "done": false})),
        Some(Some(_)) => jobs.remove(&job).flatten().unwrap_or_else(|| Err("the job's answer is gone".into())),
    }
}

/// A rig-wide muscle setting is remembered for the figures of that rig made later
pub fn rig_mod_put(rig: &str, role: &str, set: RigMod) {
    if let Ok(mut all) = RIG_MODS.lock() {
        let slot = all.entry(rig.to_string()).or_default().entry(role.to_string()).or_insert((None, None, None, None));
        *slot = (set.0.or(slot.0), set.1.or(slot.1), set.2.or(slot.2), set.3.or(slot.3));
    }
}

/// Reads a rig's muscle file once (if it is there)
fn load_rig_file(rig: &str) {
    {
        let Ok(mut seen) = RIG_FILES.lock() else { return };
        if seen.iter().any(|s| s == rig) {
            return;
        }
        seen.push(rig.to_string());
    }
    if let Ok(text) = std::fs::read_to_string(muscle_file(rig)) {
        if let Ok(table) = parse_forms(&text) {
            if let Ok(mut all) = RIG_MODS.lock() {
                let slot = all.entry(rig.to_string()).or_default();
                for (role, set) in table {
                    slot.entry(role).or_insert(set);
                }
            }
        }
    }
}

/// The joint-mod forms of a muscle file, as (muscles-save) writes them: role -> what is set
fn parse_forms(text: &str) -> Result<BTreeMap<String, RigMod>, String> {
    let mut out: BTreeMap<String, RigMod> = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let bad = |what: &str| format!("line {}: {what}: {line}", n + 1);
        if !line.starts_with("(joint-mod ") {
            return Err(bad("a muscle file holds joint-mod forms only"));
        }
        // the words of the form: strings, numbers and brackets apart
        let toks: Vec<String> = line.replace(['(', ')', '[', ']', '{', '}'], " ").split_whitespace().map(|s| s.trim_matches('"').to_string()).collect();
        let after = |key: &str| toks.iter().position(|t| t == key).and_then(|i| toks.get(i + 1));
        let num = |key: &str| after(key).and_then(|s| s.parse::<f64>().ok()).filter(|x| x.is_finite());
        let role = after(":role").ok_or_else(|| bad("no :role"))?.clone();
        let slot = out.entry(role).or_insert((None, None, None, None));
        match after(":mode").map(|s| s.as_str()) {
            Some("muscle") => {
                *slot = (num(":kp").or(slot.0), num(":kd").or(slot.1), num(":strength").or(slot.2), slot.3);
            }
            Some("limit") => {
                let pair = |key: &str| -> Option<[f64; 2]> {
                    let i = toks.iter().position(|t| t == key)?;
                    Some([toks.get(i + 1)?.parse::<f64>().ok()?.to_radians(), toks.get(i + 2)?.parse::<f64>().ok()?.to_radians()])
                };
                let mut range = slot.3.unwrap_or([[f64::NEG_INFINITY, f64::INFINITY]; 3]);
                if toks.iter().any(|t| t == ":x" || t == ":y" || t == ":z") {
                    for (row, key) in [":x", ":y", ":z"].iter().enumerate() {
                        if let Some(p) = pair(key) {
                            range[row] = p;
                        }
                    }
                } else {
                    range[0] = pair(":range").ok_or_else(|| bad("no two numbers after :range"))?;
                }
                slot.3 = Some(range);
            }
            _ => return Err(bad("the :mode is \"muscle\" or \"limit\"")),
        }
    }
    Ok(out)
}
