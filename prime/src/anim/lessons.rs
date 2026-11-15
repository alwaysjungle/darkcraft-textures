//! Lessons: the kit's never-do rules (docs/ANIMATION_KIT.md "Lessons"). A lesson is one bad habit of made-up
//! motion, written down once and locked out for good: an elbow that bends backward, a wrist that spins through
//! the forearm, a planted foot that creeps, a body that leans past its feet and does not fall, a hand like a
//! rake, a figure that stands as still as a photograph.
//!
//! Each lesson is one small Lisp file in `assets/lessons/`, one `(deflesson ...)` form of plain data:
//!
//! ```lisp
//! (deflesson 1 elbow-is-a-hinge
//!   "An elbow is a hinge: it bends one way only, never backward and never sideways."
//!   :class "anatomy"
//!   :rule "hinge"
//!   :on ["forearm"]
//!   :with {:axis "x" :dir -1 :back 0 :side 3 :max 155}
//!   :found {:in "seed library" :on "2026-11-11" :saw "..."}
//!   :cure "...")
//! ```
//!
//! `:rule` names one of the kinds of lockout the solver knows (`RULES`), `:on` the bones it is about (role
//! patterns), `:with` its numbers. The engine reads the folder itself (no Lisp runs for that): every bake, every
//! check and every live joint-mod goes through the lessons that are there. `laws.rs` is where they act.
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

pub const CLASSES: [&str; 6] = ["anatomy", "flip", "leak", "balance", "stiff", "hand"];

/// (rule, the keys `:with` may hold, what the engine does with it)
pub const RULES: [(&str, &str, &str); 14] = [
    ("hinge", "axis dir mirror back side max", "the bones in :on turn about one axis only (axis x, y or z; dir 1 or -1 is the way they bend; mirror flips it on the right side); back and side are the degrees allowed the wrong way and off the axis, max the full bend. The solver puts any other turn back on the hinge"),
    ("range", "x y z slack mirror", "the bones in :on stay inside a range: x, y, z are [low high] in degrees (as a rig's limits; mirror swaps y and z on the right side), or slack is how far past the rig file's own limits a bone may go. Bones the solver poses are clamped; a limb that reaches for a target is turned back and falls short instead"),
    ("flip", "step ratio speed", "no bone jumps: a one-frame spike of more than step degrees that is ratio times the frames around it is taken out, and more than speed degrees in one frame fails the clip"),
    ("floor", "margin_mm", "nothing goes under the floor: a foot in the air whose sole would dip more than margin_mm under it is lifted (its leg bends a little more), and a sole more than a centimetre under fails the clip"),
    ("foot-lock", "slide_mm turn_deg", "a planted foot stays where it is: the legs are solved again after everything else has moved the body, and a slide of more than slide_mm fails the clip"),
    ("support", "margin_cm frames waiver_s", "the centre of mass stays over the feet: more than frames frames further than margin_cm outside the support fails the clip, and a phase marked off balance may last waiver_s seconds at most without a step that catches the weight"),
    ("life", "still breath rate sway_mm tremor blink dart dart_deg lid_deg", "a living figure is never still: breath (amount, rate per minute), a sway of the hips over the feet, a faint drift in every joint, blinks (every blink[0] to blink[1] seconds; lid_deg closes a lid) and small darts of the eyes on a face. No joint may hold still for more than still frames"),
    ("ripple", "twist cross side bend pelvis kick hip lean", "no limb moves alone: a reaching hand turns and bends the chest (twist, cross, side, bend: degrees at full reach) and the hips counter it (pelvis: a share); a lifted leg tips the hips and the trunk (kick, hip, lean). What the clip already wrote the same way is left as it is"),
    ("cushion", "gain settle spike min follow", "no dead stops: a sudden change of speed (spike times the changes around it, at least min degrees a frame) is taken up over settle frames (gain: how much of it), and every stop gets a small overshoot (follow: a share of the speed it came in with)"),
    ("hand-rest", "index middle ring pinky thumb full", "a hand at rest is curled, a little more with every finger from the index to the little finger, the thumb turned in: each finger's three joints in degrees, the thumb's three bones as [x y z] each. full: the bend at which a finger is a made shape and the rest curl has gone"),
    ("tendon", "tip give apart", "fingers are tied together: a tip joint bends between tip[0] and tip[1] times its middle joint (give degrees of play), and neighbouring knuckles differ by at most apart degrees (index-middle, middle-ring, ring-little); the straighter finger is pulled along. A finger target with plant: true is held by a surface and left alone"),
    ("cup", "palm roll", "the palm is not a board: as a finger curls, its palm bone bends toward the palm (palm: degrees for index, middle, ring, little at a full curl) and rolls toward the thumb (roll)"),
    ("whip", "lag swing amount", "the hand trails the arm: the wrist, the palm bones and the fingers follow lag frames behind (one number each), swinging at most swing degrees"),
    ("strike", "speed body window", "a fast hand is led by the body: when a hand passes speed metres a second, the hips and the chest must have turned at least body degrees a frame within the window frames before, and not after the hand"),
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lesson {
    pub id: u32,
    pub name: String,
    pub says: String,
    pub class: String,
    pub rule: String,
    #[serde(default)]
    pub on: Vec<String>,
    #[serde(default)]
    pub with: Map<String, Value>,
    #[serde(default)]
    pub found: Value,
    #[serde(default)]
    pub cure: String,
}

pub struct Library {
    pub lessons: Vec<Lesson>,
    /// files that could not be read as a lesson, and why (a broken file locks nothing out, so it is reported loudly)
    pub errors: Vec<String>,
}

pub fn dir() -> PathBuf {
    super::repo("assets/lessons")
}

pub fn rule_keys(rule: &str) -> Option<&'static str> {
    RULES.iter().find(|r| r.0 == rule).map(|r| r.1)
}

/// Does the role pattern fit the role? Both are split at the dots; `*` fits any one part; a pattern fits a role
/// that goes on after it ("forearm" fits forearm.L, "digit.*.2" fits digit.index.2.R, "*" fits everything)
pub fn fits(pat: &str, role: &str) -> bool {
    if pat == "*" {
        return true;
    }
    let mut r = role.split('.');
    for p in pat.split('.') {
        match r.next() {
            Some(x) if p == "*" || p == x => {}
            _ => return false,
        }
    }
    true
}

fn is_num_list(v: &Value, n: Option<usize>) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(|x| x.is_number()) && n.is_none_or(|k| a.len() == k))
}

/// A lesson that the engine can act on, or what is wrong with it and how to put it right
pub fn validate(l: &Lesson) -> Result<(), String> {
    if l.id == 0 || l.id > 9999 {
        return Err(format!("lesson {}: the number is 1 to 9999", l.id));
    }
    let ok_name = !l.name.is_empty() && l.name.len() <= 48 && l.name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !l.name.starts_with('-');
    if !ok_name {
        return Err(format!("lesson {}: the name \"{}\" must be short, in small letters, digits and dashes (elbow-is-a-hinge)", l.id, l.name));
    }
    if l.says.trim().len() < 12 {
        return Err(format!("lesson {} {}: say in one plain sentence what must never happen", l.id, l.name));
    }
    if !CLASSES.contains(&l.class.as_str()) {
        return Err(format!("lesson {} {}: :class \"{}\" is not one of {}", l.id, l.name, l.class, CLASSES.join(", ")));
    }
    let Some(keys) = rule_keys(&l.rule) else {
        return Err(format!("lesson {} {}: :rule \"{}\" is not a lockout the engine knows: {}", l.id, l.name, l.rule, RULES.iter().map(|r| r.0).collect::<Vec<_>>().join(", ")));
    };
    for (k, v) in &l.with {
        if !keys.split(' ').any(|x| x == k) {
            return Err(format!("lesson {} {}: :with has no key {k} for the rule {} (its keys: {keys})", l.id, l.name, l.rule));
        }
        let ok = match (l.rule.as_str(), k.as_str()) {
            ("hinge", "axis") => matches!(v.as_str(), Some("x" | "y" | "z")),
            ("hinge", "mirror") | ("range", "mirror") => v.is_boolean(),
            ("hinge", "max") => v.is_number() || is_num_list(v, Some(l.on.len())),
            ("range", "x" | "y" | "z") | ("tendon", "tip") | ("life", "blink" | "dart") => is_num_list(v, Some(2)),
            ("hand-rest", "index" | "middle" | "ring" | "pinky" | "full") | ("tendon", "apart") | ("whip", "lag" | "swing") => is_num_list(v, Some(3)),
            ("hand-rest", "thumb") => v.as_array().is_some_and(|a| a.len() == 3 && a.iter().all(|x| is_num_list(x, Some(3)))),
            ("cup", "palm" | "roll") => is_num_list(v, Some(4)),
            _ => v.is_number(),
        };
        if !ok {
            return Err(format!("lesson {} {}: :with {k} is {v}, which is not what the rule {} takes there (see the rule's text: lesson.rules)", l.id, l.name, l.rule));
        }
    }
    let needs_on = matches!(l.rule.as_str(), "hinge" | "range");
    if needs_on && l.on.is_empty() {
        return Err(format!("lesson {} {}: :on names the bones the rule is about, by role: [\"forearm\"], [\"digit.*.2\"], [\"*\"]", l.id, l.name));
    }
    for p in &l.on {
        if p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '*' || c == '_') {
            return Err(format!("lesson {} {}: :on \"{p}\" is not a role pattern (forearm, digit.*.2, hand.L, *)", l.id, l.name));
        }
    }
    if l.rule == "hinge" && !l.with.contains_key("axis") {
        return Err(format!("lesson {} {}: a hinge needs :with {{:axis \"x\" :dir 1}} (the axis it turns about and the way it bends)", l.id, l.name));
    }
    if l.rule == "range" && !["x", "y", "z", "slack"].iter().any(|k| l.with.contains_key(*k)) {
        return Err(format!("lesson {} {}: a range needs :with {{:x [low high]}} (y, z the same) or {{:slack degrees}}", l.id, l.name));
    }
    if l.cure.trim().len() < 8 {
        return Err(format!("lesson {} {}: :cure says what to change in a clip that runs into this lesson", l.id, l.name));
    }
    Ok(())
}

fn from_form(v: &Value, file: &str) -> Result<Lesson, String> {
    let a = v.as_array().ok_or_else(|| format!("{file}: not a (deflesson ...) form"))?;
    let shape = "(deflesson 7 short-name \"what must never happen\" :class \"anatomy\" :rule \"hinge\" :on [\"forearm\"] :with {...} :found {...} :cure \"...\")";
    let id = a.get(1).and_then(|x| x.as_u64()).ok_or_else(|| format!("{file}: the lesson's number comes first: {shape}"))? as u32;
    let name = a.get(2).and_then(|x| x.as_str()).ok_or_else(|| format!("{file}: the lesson's short name comes second: {shape}"))?.to_string();
    let says = a.get(3).and_then(|x| x.as_str()).ok_or_else(|| format!("{file}: the sentence that says the lesson comes third: {shape}"))?.to_string();
    let mut l = Lesson { id, name, says, class: String::new(), rule: String::new(), on: vec![], with: Map::new(), found: Value::Null, cure: String::new() };
    let rest = &a[4.min(a.len())..];
    if rest.len() % 2 != 0 {
        return Err(format!("{file}: after the sentence come pairs of a key and a value: {shape}"));
    }
    for kv in rest.chunks(2) {
        let k = kv[0].as_str().unwrap_or("");
        let val = &kv[1];
        let bad = || format!("{file}: :{k} is {val}, which is not what belongs there: {shape}");
        match k {
            "class" => l.class = val.as_str().ok_or_else(bad)?.to_string(),
            "rule" => l.rule = val.as_str().ok_or_else(bad)?.to_string(),
            "cure" => l.cure = val.as_str().ok_or_else(bad)?.to_string(),
            "on" => l.on = val.as_array().ok_or_else(bad)?.iter().map(|x| x.as_str().map(|s| s.to_string()).ok_or_else(bad)).collect::<Result<_, _>>()?,
            "with" => l.with = val.as_object().ok_or_else(bad)?.clone(),
            "found" => l.found = val.clone(),
            _ => return Err(format!("{file}: there is no key :{k} in a lesson (the keys: :class :rule :on :with :found :cure)")),
        }
    }
    validate(&l).map_err(|e| format!("{file}: {e}"))?;
    Ok(l)
}

/// One lesson from the text of a lesson file
pub fn parse(text: &str, file: &str) -> Result<Lesson, String> {
    let forms = ea_goal::read::read_all(text, 0).map_err(|e| format!("{file}: {e}"))?;
    let mut found = None;
    for f in &forms {
        let j = ea_goal::convert::to_json(&f.value).map_err(|e| format!("{file}: {e}"))?;
        let v: Value = serde_json::from_str(&j.write()).map_err(|e| format!("{file}: {e}"))?;
        if v.get(0).and_then(|x| x.as_str()) != Some("deflesson") || found.is_some() {
            return Err(format!("{file}: a lesson file holds one (deflesson ...) form and nothing else"));
        }
        found = Some(v);
    }
    from_form(&found.ok_or_else(|| format!("{file}: there is no (deflesson ...) form in it"))?, file)
}

fn lisp(v: &Value) -> String {
    match v {
        Value::Null => "nil".into(),
        Value::Bool(b) => if *b { "#t".into() } else { "#f".into() },
        Value::Number(n) => match n.as_i64() {
            Some(i) => i.to_string(),
            None => {
                let f = n.as_f64().unwrap_or(0.0);
                if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{}", (f * 10000.0).round() / 10000.0) }
            }
        },
        Value::String(s) => format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"")),
        Value::Array(a) => format!("[{}]", a.iter().map(lisp).collect::<Vec<_>>().join(" ")),
        Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, x)| format!(":{k} {}", lisp(x))).collect::<Vec<_>>().join(" ")),
    }
}

/// The lesson as the text of its file
pub fn text(l: &Lesson) -> String {
    let mut s = format!(";; Lesson {}: {} ({})\n(deflesson {} {}\n  {}\n  :class {}\n  :rule {}", l.id, l.name, l.class, l.id, l.name, lisp(&json!(l.says)), lisp(&json!(l.class)), lisp(&json!(l.rule)));
    if !l.on.is_empty() {
        s += &format!("\n  :on {}", lisp(&json!(l.on)));
    }
    if !l.with.is_empty() {
        s += &format!("\n  :with {}", lisp(&Value::Object(l.with.clone())));
    }
    if !l.found.is_null() {
        s += &format!("\n  :found {}", lisp(&l.found));
    }
    s += &format!("\n  :cure {})\n", lisp(&json!(l.cure)));
    s
}

pub fn file_name(l: &Lesson) -> String {
    format!("L{:03}_{}.lisp", l.id, l.name.replace('-', "_"))
}

type Stamp = Vec<(PathBuf, Option<SystemTime>)>;

fn stamp() -> Stamp {
    let mut v: Stamp = match std::fs::read_dir(dir()) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "lisp")).map(|p| (p.clone(), std::fs::metadata(&p).and_then(|m| m.modified()).ok())).collect(),
        Err(_) => vec![],
    };
    v.sort();
    v
}

fn load(st: &Stamp) -> Library {
    let mut lessons: Vec<Lesson> = vec![];
    let mut errors = vec![];
    for (p, _) in st {
        let file = p.file_name().and_then(|x| x.to_str()).unwrap_or("?").to_string();
        match std::fs::read_to_string(p).map_err(|e| format!("{file}: {e}")).and_then(|t| parse(&t, &file)) {
            Ok(l) => match lessons.iter().find(|o| o.id == l.id) {
                Some(o) => errors.push(format!("{file}: lesson {} is already taken by {} (one number, one lesson)", l.id, o.name)),
                None => lessons.push(l),
            },
            Err(e) => errors.push(e),
        }
    }
    lessons.sort_by_key(|l| l.id);
    Library { lessons, errors }
}

static CACHE: Mutex<Option<(Instant, Stamp, Arc<Library>)>> = Mutex::new(None);

/// The lessons in `assets/lessons/`, read again when a file there changes (looked at twice a second at most)
pub fn library() -> Arc<Library> {
    let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, _, lib)) = g.as_ref() {
        if at.elapsed().as_millis() < 400 {
            return lib.clone();
        }
    }
    let st = stamp();
    let lib = match g.as_ref() {
        Some((_, old, lib)) if *old == st => lib.clone(),
        _ => Arc::new(load(&st)),
    };
    *g = Some((Instant::now(), st, lib.clone()));
    lib
}

fn forget() {
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn brief(l: &Lesson) -> Value {
    json!({"id": l.id, "name": l.name, "class": l.class, "rule": l.rule, "says": l.says, "on": l.on})
}

/// `lesson.list`, `lesson.get {id | name}`, `lesson.put {id, name, says, class, rule, on, with, found, cure}`,
/// `lesson.rules`
pub fn call(m: &str, p: &Value) -> Result<Value, String> {
    match m {
        "lesson.list" => {
            let lib = library();
            let class = p.get("class").and_then(|x| x.as_str());
            let ls: Vec<Value> = lib.lessons.iter().filter(|l| class.is_none_or(|c| c == l.class)).map(brief).collect();
            Ok(json!({"count": ls.len(), "dir": dir().to_string_lossy(), "lessons": ls, "errors": lib.errors}))
        }
        "lesson.get" => {
            let lib = library();
            let l = match (p.get("id").and_then(|x| x.as_u64()), p.get("name").and_then(|x| x.as_str())) {
                (Some(id), _) => lib.lessons.iter().find(|l| l.id as u64 == id),
                (None, Some(n)) => lib.lessons.iter().find(|l| l.name == n),
                _ => return Err("id: the lesson's number, or name: its short name".into()),
            };
            let l = l.ok_or_else(|| format!("there is no such lesson; lesson.list shows the {} there are", lib.lessons.len()))?;
            let mut v = serde_json::to_value(l).map_err(|e| e.to_string())?;
            v["file"] = json!(dir().join(file_name(l)).to_string_lossy());
            v["text"] = json!(text(l));
            v["does"] = json!(RULES.iter().find(|r| r.0 == l.rule).map(|r| r.2).unwrap_or(""));
            Ok(v)
        }
        "lesson.put" => {
            let l: Lesson = serde_json::from_value(p.clone()).map_err(|e| format!("a lesson is {{id, name, says, class, rule, on, with, found, cure}}: {e}"))?;
            validate(&l)?;
            let d = dir();
            std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
            // one number, one file: the older file of this number goes when the name changed
            let mut replaced = false;
            let prefix = format!("L{:03}_", l.id);
            if let Ok(rd) = std::fs::read_dir(&d) {
                for e in rd.filter_map(|e| e.ok()) {
                    let n = e.file_name().to_string_lossy().to_string();
                    if n.starts_with(&prefix) && n.ends_with(".lisp") {
                        replaced = true;
                        if n != file_name(&l) {
                            std::fs::remove_file(e.path()).map_err(|x| format!("{n}: {x}"))?;
                        }
                    }
                }
            }
            let path = d.join(file_name(&l));
            std::fs::write(&path, text(&l)).map_err(|e| format!("{}: {e}", path.display()))?;
            forget();
            Ok(json!({"path": path.to_string_lossy(), "replaced": replaced, "lesson": brief(&l), "count": library().lessons.len()}))
        }
        "lesson.rules" => Ok(json!({"classes": CLASSES, "rules": RULES.iter().map(|r| json!({"rule": r.0, "with": r.1.split(' ').collect::<Vec<_>>(), "does": r.2})).collect::<Vec<_>>()})),
        _ => Err(format!("no method {m}: lesson.list, lesson.get, lesson.put, lesson.rules")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ELBOW: &str = ";; a comment\n(deflesson 1 elbow-is-a-hinge\n  \"An elbow is a hinge: it bends one way only.\"\n  :class \"anatomy\"\n  :rule \"hinge\"\n  :on [\"forearm\"]\n  :with {:axis \"x\" :dir -1 :back 0 :side 3 :max 155}\n  :found {:in \"seed library\" :on \"2026-11-11\"}\n  :cure \"take the offset off the joint\")\n";

    #[test]
    fn a_lesson_file_reads_and_writes_back_the_same() {
        let l = parse(ELBOW, "t.lisp").unwrap();
        assert_eq!((l.id, l.name.as_str(), l.rule.as_str()), (1, "elbow-is-a-hinge", "hinge"));
        assert_eq!(l.with["dir"], json!(-1));
        let again = parse(&text(&l), "t2.lisp").unwrap();
        assert_eq!(l, again);
        assert_eq!(file_name(&l), "L001_elbow_is_a_hinge.lisp");
    }

    #[test]
    fn a_wrong_lesson_says_what_is_wrong() {
        let e = parse(&ELBOW.replace("\"hinge\"", "\"bendy\""), "t.lisp").unwrap_err();
        assert!(e.contains("not a lockout the engine knows") && e.contains("hinge"), "{e}");
        let e = parse(&ELBOW.replace(":back 0", ":backward 0"), "t.lisp").unwrap_err();
        assert!(e.contains("no key backward") && e.contains("axis dir mirror back side max"), "{e}");
        let e = parse(&ELBOW.replace(":axis \"x\" ", ""), "t.lisp").unwrap_err();
        assert!(e.contains("a hinge needs"), "{e}");
        let e = parse("(define x 1)", "t.lisp").unwrap_err();
        assert!(e.contains("one (deflesson ...) form"), "{e}");
    }

    #[test]
    fn role_patterns_fit_roles() {
        assert!(fits("forearm", "forearm.L") && fits("digit.*.2", "digit.index.2.R") && fits("*", "anything") && fits("spine", "spine.4"));
        assert!(!fits("digit.*.2", "digit.index.3.R") && !fits("hand", "handle") && !fits("forearm.L", "forearm.R"));
    }

    #[test]
    fn every_lesson_file_in_the_library_is_sound() {
        let lib = load(&stamp());
        assert!(lib.errors.is_empty(), "{:?}", lib.errors);
    }
}
