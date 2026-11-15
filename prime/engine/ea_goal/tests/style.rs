//! The style layer (GOAL.md 3.7) against a stand-in engine: an action is built out of phases, the style gives
//! every phase its length, ease and events, body words say what the body does, and the whole action can be
//! mirrored. The numbers of a style are data that may be tuned, so these tests hold the structure and the
//! relations between numbers, not the numbers themselves.

mod common;

use common::{engine, fails, json_of, run};
use ea_goal::{Interp, Json};

fn show(it: &mut Interp, src: &str) -> String {
    format!("{}", run(it, src))
}

fn num(j: &Json) -> f64 {
    j.as_f64().or_else(|| j.as_i64().map(|i| i as f64)).unwrap_or_else(|| panic!("not a number: {}", j.write()))
}

fn clip_of(it: &Interp, name: &str) -> Json {
    let clip = json_of(&it.global_value(name).expect("the action is defined"));
    clip.get("beats").expect("a clip value has beats").clone()
}

fn beats_of(it: &Interp, name: &str) -> Vec<Json> {
    clip_of(it, name).get("beats").and_then(|b| b.as_arr()).expect("the clip object has beats").to_vec()
}

fn names(beats: &[Json]) -> Vec<String> {
    beats.iter().map(|b| b.get("name").and_then(|n| n.as_str()).unwrap_or("?").to_string()).collect()
}

/// The beats a phase or an event made, without the `step` beats a moving foot adds (where it starts to move).
fn phases(beats: &[Json]) -> Vec<String> {
    names(beats).into_iter().filter(|n| n != "step").collect()
}

fn beat<'a>(beats: &'a [Json], name: &str) -> &'a Json {
    beats.iter().find(|b| b.get("name").and_then(|n| n.as_str()) == Some(name)).unwrap_or_else(|| panic!("no beat named {name} in {:?}", names(beats)))
}

fn at(beats: &[Json], name: &str) -> f64 {
    num(beat(beats, name).get("t").expect("a beat has t"))
}

fn target<'a>(b: &'a Json, role: &str) -> &'a Json {
    b.get("targets").and_then(|t| t.get(role)).unwrap_or_else(|| panic!("no target for {role} in {}", b.write()))
}

fn band(it: &mut Interp, class: &str, phase: &str) -> (f64, f64) {
    let v = json_of(&run(it, &format!(r#"(get (get (get (get (style-data "souls") :classes) "{class}") :frames) "{phase}")"#)));
    let a = v.as_arr().expect("a band is a pair");
    (num(&a[0]), num(&a[1]))
}

const SLASH: &str = r#"(defaction cut (:class "medium") (archetype "slash"))"#;

/// One line makes a whole action: the stance, a windup, the hit with its events, the carry-through, the
/// recovery and a quiet tail, as an ordinary clip.
#[test]
fn one_line_makes_a_whole_action() {
    let (mut it, _) = engine();
    let summary = show(&mut it, SLASH);
    assert!(summary.contains(r#":defined "cut""#) && summary.contains(r#":kind "clip""#), "{summary}");
    assert!(!summary.contains(":notes"), "an action the style wrote needs no notes: {summary}");
    let beats = beats_of(&it, "cut");
    assert_eq!(phases(&beats), ["ready", "windup", "hit_on", "strike", "hit_off", "follow", "recover", "end"]);
    assert_eq!(at(&beats, "ready"), 0.0);
    // every phase lasts what the style's band for the class allows
    let (lo, hi) = band(&mut it, "medium", "windup");
    assert!(at(&beats, "windup") >= lo && at(&beats, "windup") <= hi);
    let (lo, hi) = band(&mut it, "medium", "strike");
    let strike = at(&beats, "strike") - at(&beats, "windup");
    assert!(strike >= lo && strike <= hi, "the strike lasts {strike}");
    let (lo, hi) = band(&mut it, "medium", "recover");
    let recover = at(&beats, "recover") - at(&beats, "follow");
    assert!(recover >= lo && recover <= hi, "the recovery lasts {recover}");
    // the events the game needs: the hit opens one frame into the strike and closes two frames after it lands
    assert_eq!(beat(&beats, "hit_on").get("events").map(Json::write).as_deref(), Some(r#"["hit_on"]"#));
    assert_eq!(at(&beats, "hit_on"), at(&beats, "windup") + 1.0);
    assert_eq!(at(&beats, "hit_off"), at(&beats, "strike") + 2.0);
    assert_eq!(beat(&beats, "recover").get("events").map(Json::write).as_deref(), Some(r#"["cancel_ok"]"#));
    // it starts from the stance and returns to it: a pose beat with both feet planted and both hands placed
    for name in ["ready", "recover", "end"] {
        let b = beat(&beats, name);
        assert_eq!(b.get("pose").and_then(|p| p.as_str()), Some("idle"), "{name}");
        for role in ["foot.L", "foot.R"] {
            assert_eq!(target(b, role).get("plant"), Some(&Json::Bool(true)), "{name} {role}");
        }
        for role in ["pelvis", "chest", "hand.R", "hand.L"] {
            target(b, role);
        }
    }
    // it ends where it began: every role the stance places is back on its stance value
    for (role, value) in beat(&beats, "end").get("targets").and_then(|t| t.as_obj()).expect("the end beat has targets") {
        assert_eq!(target(beat(&beats, "ready"), role), value, "{role}");
    }
    // the clip around the beats
    let clip = clip_of(&it, "cut");
    assert_eq!(clip.get("units").and_then(|u| u.as_str()), Some("leg"));
    assert_eq!(clip.get("balance").and_then(|u| u.as_str()), Some("dynamic"));
    assert_eq!(clip.get("secondary").and_then(|u| u.as_str()), Some("auto"));
    let layers = clip.get("layers").map(Json::write).unwrap_or_default();
    assert!(layers.contains("breathe") && layers.contains("look_at"), "{layers}");
    // and it is a clip like any other
    let r = json_of(&run(&mut it, "(check cut)"));
    assert_eq!(r.get("pass"), Some(&Json::Bool(true)), "{}", r.write());
}

/// A frame count outside the style's band is an error that names the band, the reason and the ways out.
#[test]
fn a_count_outside_the_band_is_an_error_that_names_the_band() {
    let (mut it, _) = engine();
    let (lo, hi) = band(&mut it, "heavy", "windup");
    let src = r#"(defaction a (:class "heavy") (phase ready) (phase windup 5 (torso -30)) (phase strike auto (torso 20)) (phase recover auto))"#;
    let e = fails(&mut it, src);
    assert!(e.message.contains("phase windup: 5 frames is outside the style souls"), "{}", e.message);
    assert!(e.message.contains(&format!("{lo} to {hi} frames")), "{}", e.message);
    assert!(e.message.contains("telegraph"), "the reason is given: {}", e.message);
    let hint = e.hint.clone().unwrap_or_default();
    assert!(hint.contains(&format!("use {lo} to {hi} frames")) && hint.contains("(phase windup auto ...)") && hint.contains("light medium heavy colossal"), "{hint}");
    assert!(it.global_value("a").is_none(), "nothing is defined by a failed action");
    // with the strict checks off the band is a note and the action is made
    run(&mut it, "(set! *strict* #f)");
    let s = show(&mut it, src);
    assert!(s.contains(":notes") && s.contains("outside the style souls"), "{s}");
}

/// auto is the middle of the band, and the bands grow with the weight class.
#[test]
fn auto_is_the_middle_of_the_band_and_classes_differ() {
    let (mut it, _) = engine();
    let mut last = 0.0;
    for class in ["light", "medium", "heavy", "colossal"] {
        run(&mut it, &format!(r#"(defaction w (:class "{class}") (phase ready) (phase windup auto (torso -30)) (phase strike auto (torso 20)) (phase recover auto))"#));
        let (lo, hi) = band(&mut it, class, "windup");
        let t = at(&beats_of(&it, "w"), "windup");
        assert_eq!(t, ((lo + hi) / 2.0).floor(), "{class}");
        assert!(t > last, "a heavier class winds up longer: {class} {t}");
        last = t;
    }
}

/// hold keeps the pose before it (the engine's :hold on that beat) and what follows lands that much later.
#[test]
fn hold_keeps_the_pose_and_moves_what_follows() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defaction h (:class "heavy") (phase ready) (phase windup 20 (torso -30)) (phase hold 6) (phase strike 6 (torso 20)) (phase recover auto))"#);
    let beats = beats_of(&it, "h");
    assert_eq!(num(beat(&beats, "windup").get("hold").expect("the windup holds")), 6.0);
    assert_eq!(at(&beats, "hit_on"), 27.0, "one frame after the hold ends");
    assert_eq!(at(&beats, "strike"), 32.0, "20 + 6 held + 6");
    assert!(!names(&beats).contains(&String::from("hold")), "hold is no beat of its own");
}

/// The body words of one beat are written out as one target per role, in a plain clip as well.
#[test]
fn the_body_words_of_a_beat_become_one_target_per_role() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defaction b (:class "medium") (phase ready) (phase windup auto (torso -30 :bend 5) (sink 0.1) (weight "back" 0.06) (hands [-0.6 0.3 0.4] 0.8 :pole [0 -1 0]))
        (phase strike auto (torso 20) (weight [0.02 0 0.05])) (phase recover auto))"#);
    let beats = beats_of(&it, "b");
    let w = beat(&beats, "windup");
    assert_eq!(target(w, "pelvis").write(), r#"{"twist":-12.0,"drop":0.1,"offset":[0,0,-0.06]}"#);
    assert_eq!(target(w, "chest").write(), r#"{"twist":-18.0,"bend":5}"#);
    assert_eq!(target(w, "hand.R").write(), r#"{"dir":[-0.6,0.3,0.4],"reach":0.8,"space":"rig:upperarm.R","pole":[0,-1,0]}"#);
    assert_eq!(target(beat(&beats, "strike"), "pelvis").get("offset").map(Json::write).as_deref(), Some("[0.02,0,0.05]"));
    // in a plain clip
    run(&mut it, r#"(defclip p () (beat 0 :pose "idle") (after 10 "hit" (hands [0 0 1] 0.9) (offhand [0.3 0 0.8] 0.6) (torso 20) (sink 0.05) (target head :bend 4)))"#);
    let hit = beat(&beats_of(&it, "p"), "hit").clone();
    for role in ["hand.R", "hand.L", "pelvis", "chest", "head"] {
        target(&hit, role);
    }
    assert_eq!(target(&hit, "hand.L").get("space").and_then(|s| s.as_str()), Some("rig:upperarm.L"));
    // one role, one way, in one beat
    let e = fails(&mut it, r#"(defclip q () (beat 0 :pose "idle") (after 10 "hit" (target pelvis :drop 0.1) (sink 0.05)))"#);
    assert!(e.message.contains("pelvis is given twice in this beat"), "{}", e.message);
    assert!(e.hint.clone().unwrap_or_default().contains("one role one way"), "{:?}", e.hint);
}

/// A body word outside a beat, or a stride outside an action, says where it belongs.
#[test]
fn a_body_word_in_the_wrong_place_says_where_it_goes() {
    let (mut it, _) = engine();
    for word in ["(torso 30)", "(sink 0.1)", "(weight \"back\")", "(hands [0 0 1] 0.9)", "(offhand [0 0 1] 0.9)"] {
        let e = fails(&mut it, word);
        assert!(e.message.contains("there is no beat to put it in"), "{word}: {}", e.message);
        assert!(e.hint.clone().unwrap_or_default().contains("inside a beat or a phase"), "{word}: {:?}", e.hint);
    }
    let e = fails(&mut it, r#"(defclip s () (beat 0 :pose "idle") (after 10 (stride 0.2)))"#);
    assert!(e.message.contains("stride: there is no action being defined"), "{}", e.message);
    assert!(e.hint.clone().unwrap_or_default().contains("(target root :pos"), "{:?}", e.hint);
    let e = fails(&mut it, "(phase windup 12)");
    assert!(e.message.contains("phase: there is no action being defined"), "{}", e.message);
    let e = fails(&mut it, r#"(archetype "slash")"#);
    assert!(e.message.contains("archetype: there is no action being defined"), "{}", e.message);
    // a value of the wrong kind or out of range is an error at the word
    let e = fails(&mut it, r#"(defaction x () (phase ready) (phase windup auto (hands [0 1] 0.9)) (phase strike auto) (phase recover auto))"#);
    assert!(e.message.contains("three numbers"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction x () (phase ready) (phase windup auto (weight "up")) (phase strike auto) (phase recover auto))"#);
    assert!(e.message.contains("up") && e.hint.clone().unwrap_or_default().contains("front"), "{} {:?}", e.message, e.hint);
    let e = fails(&mut it, r#"(defaction x () (phase ready) (phase windup auto (torso 20 :twist 4)) (phase strike auto) (phase recover auto))"#);
    assert!(e.message.contains("twist"), "{}", e.message);
}

/// stride moves the body and steps with it, and keys what starts to move on the beat before, so that nothing
/// slides before the step begins. The foot left behind comes up when the action recovers, or where (gather) says.
#[test]
fn stride_travels_and_keys_what_moves_on_the_beat_before() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defaction s (:class "medium") (phase ready) (phase windup auto (torso -30) (stride 0.2))
        (phase strike auto (torso 20)) (phase follow auto (torso 30)) (phase recover auto))"#);
    let beats = beats_of(&it, "s");
    let spot = |b: &Json, role: &str| -> Vec<f64> { target(b, role).get("pos").and_then(|p| p.as_arr()).unwrap().iter().map(num).collect() };
    let ready = beat(&beats, "ready");
    let windup = beat(&beats, "windup");
    assert_eq!(target(windup, "root").write(), r#"{"pos":[0,0,0.2]}"#);
    // the leading foot lands on its stance spot under the body's NEW place. The place is given in the clip's
    // world: measured from the body it would be measured from a body that is still moving
    let (home, landed) = (spot(ready, "foot.L"), spot(windup, "foot.L"));
    assert_eq!((landed[0], landed[1]), (home[0], home[1]));
    assert!((landed[2] - (home[2] + 0.2)).abs() < 1e-9, "{landed:?}");
    let lead = target(windup, "foot.L");
    assert_eq!((lead.get("space").and_then(|s| s.as_str()), lead.get("plant"), lead.get("ease").and_then(|e| e.as_str())), (Some("world"), Some(&Json::Bool(true)), Some("inout")));
    assert!(windup.get("targets").and_then(|t| t.get("foot.R")).is_none(), "the rear foot stays where it stands");
    // the beat before holds the body where it was until the step begins
    assert_eq!(target(ready, "root").write(), r#"{"pos":[0,0,0]}"#);
    // the foot left behind stays through the hit and comes up as the action recovers: held until the beat
    // before, then placed under the body
    assert!(beat(&beats, "strike").get("targets").and_then(|t| t.get("foot.R")).is_none());
    assert_eq!(target(beat(&beats, "follow"), "foot.R").as_str(), Some("planted"));
    let rec = beat(&beats, "recover");
    let (home, landed) = (spot(ready, "foot.R"), spot(rec, "foot.R"));
    assert!((landed[2] - (home[2] + 0.2)).abs() < 1e-9, "{landed:?}");
    assert!(rec.get("targets").and_then(|t| t.get("root")).is_none(), "the body stays where the stride took it");
    // (gather) brings it up in a phase of your choice, and a second stride adds to the first
    run(&mut it, r#"(defaction g (:class "heavy") (phase ready) (phase windup 16 (torso -30) (stride 0.2))
        (phase strike auto (torso 20)) (phase follow 12 (torso 30) (gather)) (phase recover 24 (stride 0.1)))"#);
    let beats = beats_of(&it, "g");
    assert!((spot(beat(&beats, "follow"), "foot.R")[2] - (home[2] + 0.2)).abs() < 1e-9);
    assert_eq!(target(beat(&beats, "recover"), "root").write(), r#"{"pos":[0,0,0.3]}"#);
    // a step that would last a whole long phase takes its last 14 frames: a body on one foot for longer is off
    // its balance. The beat named step holds the foot and the body until then
    let step = beats.iter().rev().find(|b| b.get("name").and_then(|n| n.as_str()) == Some("step")).expect("a step beat");
    assert_eq!(num(step.get("t").unwrap()), at(&beats, "recover") - 14.0);
    assert_eq!(target(step, "foot.L").as_str(), Some("planted"));
    assert_eq!(target(step, "root").write(), r#"{"pos":[0,0,0.2]}"#);
    // a foot needs ten frames to move: a stride or a gather in a shorter phase is an error with the fix
    let e = fails(&mut it, r#"(defaction f (:class "medium") (phase ready) (phase windup auto (torso -30)) (phase strike auto (torso 20) (stride 0.2)) (phase recover auto))"#);
    assert!(e.message.contains("stride moves a foot in 3 frames") && e.message.contains("snaps as it lands"), "{}", e.message);
    assert!(e.hint.clone().unwrap_or_default().contains("put (stride ...) in the windup"), "{:?}", e.hint);
    let e = fails(&mut it, r#"(defaction f (:class "medium") (phase ready) (phase windup auto (torso -30) (stride 0.2)) (phase strike auto (torso 20)) (phase follow auto (gather)) (phase recover auto))"#);
    assert!(e.message.contains("gather moves a foot in"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction f (:class "medium") (phase ready) (phase windup auto (torso -30) (gather)) (phase strike auto (torso 20)) (phase recover auto))"#);
    assert!(e.message.contains("gather has no foot to bring up"), "{}", e.message);
    // backwards it is the rear foot that steps; :feet "both" moves both and leaves none behind
    run(&mut it, r#"(defaction k (:class "medium" :kind "hit") (phase ready) (phase impact auto (torso -6 :bend -10)) (phase reel auto (stride -0.2)) (phase recover auto))"#);
    let beats = beats_of(&it, "k");
    let reel = beat(&beats, "reel");
    assert_eq!(target(reel, "root").write(), r#"{"pos":[0,0,-0.2]}"#);
    assert!((spot(reel, "foot.R")[2] - (home[2] - 0.2)).abs() < 1e-9);
    assert_eq!(target(reel, "foot.L").as_str(), Some("planted"), "the leading foot waits for the recovery: {}", reel.write());
    assert_eq!((beat(&beats, "impact").get("off_balance"), reel.get("off_balance")), (Some(&Json::Bool(true)), Some(&Json::Bool(true))), "a body that was just hit is off its balance");
    run(&mut it, r#"(defaction d (:class "light" :kind "dodge") (phase ready) (phase burst auto (stride -0.4 :feet "both")) (phase recover auto))"#);
    let burst = beat(&beats_of(&it, "d"), "burst").clone();
    assert!(spot(&burst, "foot.R")[2] < 0.0 && spot(&burst, "foot.L")[2] < 0.0, "{}", burst.write());
}

/// :hand "L" mirrors the finished action; defmirror does the same to any clip, and twice gives the first back.
#[test]
fn the_left_hand_is_the_mirror_of_the_right() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defaction r (:class "medium") (archetype "slash"))"#);
    run(&mut it, r#"(defaction l (:class "medium" :hand "L") (archetype "slash"))"#);
    let (r, l) = (beats_of(&it, "r"), beats_of(&it, "l"));
    assert_eq!(names(&r), names(&l));
    assert!(target(beat(&r, "windup"), "foot.L").get("pos").is_some(), "this action steps in during its windup");
    for name in ["ready", "windup", "strike", "follow", "recover"] {
        let (br, bl) = (beat(&r, name), beat(&l, name));
        let (hr, hl) = (target(br, "hand.R"), target(bl, "hand.L"));
        let (dr, dl) = (hr.get("dir").and_then(|d| d.as_arr()).unwrap(), hl.get("dir").and_then(|d| d.as_arr()).unwrap());
        assert_eq!(num(&dl[0]), -num(&dr[0]), "{name}: x changes sign");
        assert_eq!((num(&dl[1]), num(&dl[2])), (num(&dr[1]), num(&dr[2])), "{name}: y and z stay");
        assert_eq!(hl.get("space").and_then(|s| s.as_str()), Some("rig:upperarm.L"), "{name}");
        assert_eq!(num(target(bl, "pelvis").get("twist").unwrap()), -num(target(br, "pelvis").get("twist").unwrap()), "{name}: the turn changes sign");
    }
    assert_eq!(target(beat(&l, "windup"), "foot.R").get("plant"), Some(&Json::Bool(true)), "the other foot leads");
    // defmirror on any clip
    let s = show(&mut it, "(defmirror r2 r)");
    assert!(s.contains(r#":defined "r2""#) && s.contains("not mirrored (idle)"), "{s}");
    assert_eq!(clip_of(&it, "r2").get("beats"), clip_of(&it, "l").get("beats"), "the mirror of the right-handed action is the left-handed one");
    run(&mut it, "(defmirror r3 r2)");
    assert_eq!(clip_of(&it, "r3"), clip_of(&it, "r"), "mirrored twice is the clip itself");
    // marks, the look target, the set and root travel are mirrored too
    run(&mut it, r#"(defclip m (:marks {:door [1 0 2]} :set [{:box [0.5 0 1] :size [1 1 1]}])
        (beat 0 :pose "idle") (after 10 (target root :pos [0.3 0 1] :twist 20) (target hand.L :pos [0 1 0] :space "target:door") (target hand.R :rot [10 20 30]))
        (layer look_at :target [0.4 1.5 3] :space "body"))"#);
    run(&mut it, "(defmirror m2 m)");
    let m2 = clip_of(&it, "m2");
    assert_eq!(m2.get("marks").map(Json::write).as_deref(), Some(r#"{"door":[-1,0,2]}"#));
    assert!(m2.get("set").map(Json::write).unwrap_or_default().contains(r#""box":[-0.5,0,1]"#));
    assert!(m2.get("layers").map(Json::write).unwrap_or_default().contains("[-0.4,1.5,3]"));
    let b = m2.get("beats").and_then(|b| b.as_arr()).unwrap()[1].clone();
    assert_eq!(target(&b, "root").write(), r#"{"pos":[-0.3,0,1],"twist":-20}"#);
    assert_eq!(target(&b, "hand.R").write(), r#"{"pos":[0,1,0],"space":"target:door"}"#);
    assert_eq!(target(&b, "hand.L").write(), r#"{"rot":[10,-20,-30]}"#);
    // a clip FILE has no beats here
    let e = fails(&mut it, r#"(defmirror m3 "walk")"#);
    assert!(e.message.contains("made by defclip or defaction"), "{}", e.message);
}

/// In a two-handed action the other hand rides the weapon hand's grip, until offhand takes it away.
#[test]
fn the_two_handed_grip_rides_the_weapon_hand() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defaction g (:class "heavy" :grip 2) (phase ready) (phase windup auto (hands [0 0.6 0.5] 0.55) (torso -30))
        (phase strike auto (hands [0.4 -0.1 0.85] 0.8) (torso 20)) (phase follow auto (hands [0.5 -0.4 0.6] 0.7) (offhand [0.5 -0.2 0.6] 0.6)) (phase recover auto))"#);
    let beats = beats_of(&it, "g");
    for name in ["ready", "windup", "strike", "recover", "end"] {
        let l = target(beat(&beats, name), "hand.L");
        assert_eq!(l.get("space").and_then(|s| s.as_str()), Some("socket:grip.R"), "{name}: {}", l.write());
        assert!(l.get("pos").is_some() && l.get("dir").is_none(), "{name}: {}", l.write());
    }
    let l = target(beat(&beats, "follow"), "hand.L");
    assert_eq!(l.get("space").and_then(|s| s.as_str()), Some("rig:upperarm.L"), "{}", l.write());
    assert!(l.get("dir").is_some() && l.get("pos").is_none(), "{}", l.write());
    // one hand: the other hand keeps what the stance gave it
    run(&mut it, r#"(defaction o (:class "medium") (phase ready) (phase windup auto (hands [0 0.6 0.5] 0.55)) (phase strike auto (torso 20)) (phase recover auto))"#);
    assert!(beat(&beats_of(&it, "o"), "windup").get("targets").and_then(|t| t.get("hand.L")).is_none());
}

/// A dodge and a hit reaction have phases and events of their own.
#[test]
fn a_dodge_and_a_hit_have_their_own_phases_and_events() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defaction step (:class "light") (archetype "backstep"))"#);
    let beats = beats_of(&it, "step");
    assert_eq!(phases(&beats), ["ready", "dip", "iframes_on", "burst", "land", "recover", "end"]);
    assert_eq!(beat(&beats, "land").get("events").map(Json::write).as_deref(), Some(r#"["iframes_off"]"#));
    let z = num(&target(beat(&beats, "burst"), "root").get("pos").and_then(|p| p.as_arr()).unwrap()[2]);
    assert!(z < 0.0, "a backstep travels backwards: {z}");
    run(&mut it, r#"(defaction ouch (:class "medium") (archetype "stagger"))"#);
    let beats = beats_of(&it, "ouch");
    assert_eq!(phases(&beats), ["ready", "impact", "reel", "recover", "end"]);
    assert!(beats.iter().all(|b| !b.get("events").map(Json::write).unwrap_or_default().contains("hit_o")), "a hit reaction opens no hit window");
    assert_eq!(show(&mut it, "(archetypes)"), r#"["slash" "overhead" "thrust" "rising" "low" "backstep" "stagger"]"#);
    // every shape makes an attack with its three needed phases, in one hand and in two
    for shape in ["slash", "overhead", "thrust", "rising", "low"] {
        for grip in [1, 2] {
            run(&mut it, &format!(r#"(defaction a (:class "heavy" :grip {grip}) (archetype "{shape}"))"#));
            let got = phases(&beats_of(&it, "a"));
            assert_eq!(got, ["ready", "windup", "hit_on", "strike", "hit_off", "follow", "recover", "end"], "{shape} grip {grip}");
        }
    }
}

/// What an action must have, and the mistakes around it.
#[test]
fn an_action_needs_its_phases() {
    let (mut it, _) = engine();
    let e = fails(&mut it, "(defaction a ())");
    assert!(e.message.contains("an action is made of phases, and this one has none"), "{}", e.message);
    assert!(e.hint.clone().unwrap_or_default().contains("(archetype \"slash\")"), "{:?}", e.hint);
    let e = fails(&mut it, "(defaction a () (phase windup auto))");
    assert!(e.message.contains("starts from its stance, (phase ready)"), "{}", e.message);
    let e = fails(&mut it, "(defaction a () (phase ready) (phase windup auto) (phase ready))");
    assert!(e.message.contains("comes first"), "{}", e.message);
    let e = fails(&mut it, "(defaction a () (phase ready 4))");
    assert!(e.message.contains("takes no frame count"), "{}", e.message);
    let e = fails(&mut it, "(defaction a () (phase ready) (phase windup auto (torso -20)) (phase strike auto (torso 20)))");
    assert!(e.message.contains("this attack has no recover phase") && e.message.contains("price of the hit"), "{}", e.message);
    assert!(e.hint.clone().unwrap_or_default().contains("ready windup hold strike follow recover"), "{:?}", e.hint);
    let e = fails(&mut it, "(defaction a () (phase ready) (phase strike auto (torso 20)) (phase recover auto))");
    assert!(e.message.contains("this attack has no windup phase") && e.message.contains("telegraph"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction a () (phase ready) (phase windup auto) (archetype "slash"))"#);
    assert!(e.message.contains("writes the whole action, and this one already has phases"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction a () (archetype "uppercut"))"#);
    assert!(e.hint.clone().unwrap_or_default().contains("slash"), "{} {:?}", e.message, e.hint);
    let e = fails(&mut it, r#"(defaction a (:class "giant") (archetype "slash"))"#);
    assert!(e.hint.clone().unwrap_or_default().contains("colossal"), "{} {:?}", e.message, e.hint);
    let e = fails(&mut it, r#"(defaction a (:units "m") (archetype "slash"))"#);
    assert!(e.message.contains("written in leg lengths"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction a (:loop #t :length 30) (archetype "slash"))"#);
    assert!(e.message.contains("not a loop"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction a (:style "anime") (archetype "slash"))"#);
    assert!(e.message.contains("there is no style named anime") && e.hint.clone().unwrap_or_default().contains("souls"), "{} {:?}", e.message, e.hint);
    let e = fails(&mut it, r#"(defaction phase () (archetype "slash"))"#);
    assert!(e.message.contains("is a word of GOAL"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction a () (phase ready) (phase swing auto) (phase recover auto))"#);
    assert!(e.message.contains("no frame band for a phase named swing") && e.hint.clone().unwrap_or_default().contains("(phase swing 12 ...)"), "{} {:?}", e.message, e.hint);
    // a phase of your own name takes a count, an ease and events like a beat
    run(&mut it, r#"(defaction mine (:kind "hit") (phase ready) (phase impact auto (torso -5 :bend -10)) (phase gasp 9 :ease "sine" :events ["gasp"] (sink 0.1)) (phase recover auto))"#);
    let gasp = beat(&beats_of(&it, "mine"), "gasp").clone();
    assert_eq!((gasp.get("ease").and_then(|e| e.as_str()), gasp.get("events").map(Json::write)), (Some("sine"), Some(String::from(r#"["gasp"]"#))));
    // nothing of a failed action is left behind
    assert!(it.global_value("a").is_none());
    run(&mut it, r#"(defclip after_it () (beat 0 :pose "idle") (after 10 (torso 10)))"#);
}

/// defstyle lays your numbers over a style; the session keeps what it made.
#[test]
fn defstyle_lays_your_numbers_over_a_style() {
    let (mut it, _) = engine();
    let quick = r#"(defaction q (:class "light") (phase ready) (phase windup 4 (torso -20)) (phase strike auto (torso 20)) (phase recover auto))"#;
    assert!(fails(&mut it, quick).message.contains("outside the style souls"));
    it.take_changed();
    let s = show(&mut it, r#"(defstyle "brisk" {:classes {:light {:frames {:windup [3 5]}}}})"#);
    assert!(s.contains(r#":defined "brisk""#) && s.contains(r#":kind "style""#), "{s}");
    assert!(it.take_changed().iter().any(|n| &*n.name() == "*styles*"), "a session saves the new style");
    assert_eq!(show(&mut it, "(styles)"), r#"["souls" "brisk"]"#);
    // the rest of the style is the one it came from
    assert_eq!(show(&mut it, r#"(= (get (style-data "brisk") :stance) (get (style-data "souls") :stance))"#), "#t");
    assert_eq!(show(&mut it, r#"(get (get (get (get (style-data "brisk") :classes) :light) :frames) :windup)"#), "[3 5]");
    // used by name, or as the style in force
    assert!(fails(&mut it, quick).message.contains("outside the style souls"), "the style in force is still souls");
    run(&mut it, &quick.replace(r#"(:class "light")"#, r#"(:class "light" :style "brisk")"#));
    run(&mut it, r#"(set! *style* "brisk")"#);
    run(&mut it, quick);
    assert_eq!(at(&beats_of(&it, "q"), "windup"), 4.0);
    // mistakes
    let e = fails(&mut it, r#"(defstyle "souls" {})"#);
    assert!(e.message.contains("built-in style"), "{}", e.message);
    let e = fails(&mut it, r#"(defstyle "bad" {:classes {:light {:frames {:windup [9 3]}}}})"#);
    assert!(e.message.contains("two whole numbers [low high]"), "{}", e.message);
    let e = fails(&mut it, r#"(defstyle "bad" 5)"#);
    assert!(e.message.contains("a map"), "{}", e.message);
    let e = fails(&mut it, r#"(defstyle "bad" {:from "nowhere"})"#);
    assert!(e.message.contains("there is no style named nowhere"), "{}", e.message);
}

/// The new words explain themselves.
#[test]
fn the_style_words_have_help() {
    let (mut it, _) = engine();
    for (word, needle) in [("defaction", "phases"), ("phase", "auto"), ("archetype", "slash"), ("hands", "shoulder"), ("offhand", "other hand"),
        ("torso", "hips first"), ("sink", "hips"), ("weight", "front"), ("stride", "travels"), ("defstyle", ":from"), ("defmirror", "left for right"),
        ("styles", "defstyle"), ("style-data", "band"), ("archetypes", "backstep"), ("*style*", "souls"), ("combo", "chain_ok")] {
        run(&mut it, &format!("(help '{word})"));
        let s = it.take_output();
        assert!(s.contains(needle), "{word}: {s}");
    }
}

/// action* is defaction for programs: the name and the options are values.
#[test]
fn action_star_makes_actions_by_program() {
    let (mut it, _) = engine();
    let s = show(&mut it, r#"(vec (map (lambda (c) (get (action* (str "cut_" c) {:class c} (lambda () (archetype "slash"))) :defined)) ["light" "heavy"]))"#);
    assert_eq!(s, r#"["cut_light" "cut_heavy"]"#);
    assert!(at(&beats_of(&it, "cut_heavy"), "windup") > at(&beats_of(&it, "cut_light"), "windup"));
    assert_eq!(json_of(&run(&mut it, "(check cut_heavy)")).get("pass"), Some(&Json::Bool(true)));
    let e = fails(&mut it, r#"(action* "phase" {} (lambda () (archetype "slash")))"#);
    assert!(e.message.contains("is a word of GOAL"), "{}", e.message);
    let e = fails(&mut it, r#"(action* "x" 5 (lambda () nil))"#);
    assert!(e.message.contains("the options are a map"), "{}", e.message);
}

/// sweep finds numbers instead of guessing them: every combination of a grid is built and checked by the
/// engine, on every rig asked for, and the action is defined with the best one.
#[test]
fn sweep_finds_the_numbers_and_keeps_the_best() {
    let (mut it, calls) = common::engine_with(|method, params| {
        if method == "anim.check" && params.get("beats").is_some() {
            // this stand-in likes a longer stride better, and fails the longest one on the stocky rig
            let text = params.write();
            let stride = if text.contains(r#""root":{"pos":[0,0,0.3]}"#) { 3 } else if text.contains(r#""root":{"pos":[0,0,0.2]}"#) { 2 } else { 1 };
            let stocky = params.get("rig").and_then(|r| r.as_str()) == Some("mannequin_stocky");
            let (pass, score, fails) = match (stride, stocky) {
                (3, true) => (false, 70.0, r#"["floor foot.L 3.0 cm"]"#),
                (3, false) => (true, 99.0, "[]"),
                (2, _) => (true, 96.0, "[]"),
                _ => (true, 90.0, "[]"),
            };
            return Ok(common::j(&format!(r#"{{"pass": {pass}, "score": {score:.1}, "fails": {fails}, "hints": [], "frames": 40, "numbers": {{}}}}"#)));
        }
        common::standard_reply(method, params)
    });
    let src = r#"(sweep "my_cut" {:class "medium"} {:stride [0.1 0.2 0.3]}
        (lambda (p) (phase ready) (phase windup auto (torso -30) (stride (get p :stride))) (phase strike auto (torso 20)) (phase recover auto))
        :rigs ["mannequin" "mannequin_stocky"])"#;
    let r = json_of(&run(&mut it, src));
    assert_eq!(r.get("defined").and_then(|d| d.as_str()), Some("my_cut"), "{}", r.write());
    assert_eq!((r.get("tried").map(Json::write).as_deref(), r.get("passed").map(Json::write).as_deref()), (Some("3"), Some("2")));
    assert_eq!(r.get("kept").map(Json::write).as_deref(), Some(r#"{"stride":0.2}"#), "the best that passes on BOTH rigs");
    assert_eq!(r.get("pass"), Some(&Json::Bool(true)));
    // the rows, best first: 0.2 (96 on both rigs), 0.1 (90), then 0.3, which fails on one rig; the rig is named
    let rows = r.get("rows").and_then(|x| x.as_arr()).expect("rows");
    let order: Vec<String> = rows.iter().map(|x| x.get("params").map(Json::write).unwrap_or_default()).collect();
    assert_eq!(order, [r#"{"stride":0.2}"#, r#"{"stride":0.1}"#, r#"{"stride":0.3}"#]);
    assert_eq!(rows[2].get("fails").map(Json::write).as_deref(), Some(r#"["mannequin_stocky: floor foot.L 3.0 cm"]"#));
    assert_eq!(num(rows[2].get("score").unwrap()), 70.0, "the lowest score over the rigs");
    // the action is defined with the numbers it kept, and is a clip like any other
    assert_eq!(target(beat(&beats_of(&it, "my_cut"), "windup"), "root").write(), r#"{"pos":[0,0,0.2]}"#);
    assert_eq!(calls.borrow().iter().filter(|(m, _)| m == "anim.check").count(), 6, "three candidates on two rigs");
    // mistakes
    let e = fails(&mut it, r#"(sweep "x" {} {:a 5} (lambda (p) nil))"#);
    assert!(e.message.contains("needs a list of values to try"), "{}", e.message);
    let e = fails(&mut it, r#"(sweep "x" {} {:a [1 2 3 4 5 6 7] :b [1 2 3 4 5 6 7]} (lambda (p) nil))"#);
    assert!(e.message.contains("49 combinations") && e.message.contains("at most 48"), "{}", e.message);
    let e = fails(&mut it, r#"(sweep "x" {} {:a [1 2]} (lambda (p) (phase windup auto)))"#);
    assert!(e.message.contains("no combination could be built") && e.message.contains("starts from its stance"), "{}", e.message);
    let e = fails(&mut it, r#"(sweep "x" {} {:a [1 2]} (lambda (p) (archetype "slash")) :rig "mannequin")"#);
    assert!(e.message.contains("rig"), "{}", e.message);
    assert!(it.global_value("x").is_none(), "a sweep that fails defines nothing");
}

/// A stride may go sideways: [x z], x to the fighter's left. The foot on that side leads.
#[test]
fn a_stride_may_go_to_the_side() {
    let (mut it, _) = engine();
    let spot = |b: &Json, role: &str| -> Vec<f64> { target(b, role).get("pos").and_then(|p| p.as_arr()).unwrap().iter().map(num).collect() };
    run(&mut it, r#"(defaction side (:class "light" :kind "dodge") (phase ready) (phase dip auto (sink 0.1))
        (phase burst auto (stride [0.6 0] :feet "both") (sink 0.05)) (phase land auto (sink 0.1)) (phase recover auto))"#);
    let beats = beats_of(&it, "side");
    let (ready, burst) = (beat(&beats, "ready"), beat(&beats, "burst"));
    assert_eq!(target(burst, "root").write(), r#"{"pos":[0.6,0,0]}"#);
    for foot in ["foot.L", "foot.R"] {
        assert!((spot(burst, foot)[0] - (spot(ready, foot)[0] + 0.6)).abs() < 1e-9, "{foot}");
        assert_eq!(spot(burst, foot)[2], spot(ready, foot)[2], "{foot}");
    }
    // to the right and a little forward: the right foot leads and the left one comes up at the recovery
    run(&mut it, r#"(defaction diag (:class "medium") (phase ready) (phase windup auto (torso -30) (stride [-0.15 0.1]))
        (phase strike auto (torso 20)) (phase recover auto))"#);
    let beats = beats_of(&it, "diag");
    let (ready, windup, rec) = (beat(&beats, "ready"), beat(&beats, "windup"), beat(&beats, "recover"));
    assert_eq!(target(windup, "root").write(), r#"{"pos":[-0.15,0,0.1]}"#);
    assert!((spot(windup, "foot.R")[0] - (spot(ready, "foot.R")[0] - 0.15)).abs() < 1e-9);
    assert!(windup.get("targets").and_then(|t| t.get("foot.L")).is_none(), "the left foot stays");
    assert!((spot(rec, "foot.L")[0] - (spot(ready, "foot.L")[0] - 0.15)).abs() < 1e-9, "and follows at the recovery");
    let e = fails(&mut it, r#"(defaction bad (:class "medium") (phase ready) (phase windup auto (stride [1 2 3])) (phase strike auto) (phase recover auto))"#);
    assert!(e.message.contains("a number, forward in leg lengths, or [x z]"), "{}", e.message);
}

/// A chain of attacks is one action: every hit has its windup, its strike with the hit events and its
/// carry-through; the feet step and gather in turn; the style marks where the next hit may be asked for.
#[test]
fn a_chain_of_hits_is_one_action() {
    let (mut it, _) = engine();
    let summary = show(&mut it, r#"(defaction chain (:class "medium") (combo "slash" "thrust" "overhead"))"#);
    assert!(!summary.contains(":notes"), "a chain is in order: {summary}");
    let beats = beats_of(&it, "chain");
    assert_eq!(phases(&beats), ["ready", "windup", "hit_on", "strike", "hit_off", "follow", "windup2", "hit_on2", "strike2", "hit_off2",
        "follow2", "windup3", "hit_on3", "strike3", "hit_off3", "follow3", "recover", "end"]);
    let events: Vec<String> = beats.iter().flat_map(|b| b.get("events").and_then(|e| e.as_arr()).map(|e| e.to_vec()).unwrap_or_default())
        .map(|e| e.as_str().unwrap_or("?").to_string()).collect();
    assert_eq!(events, ["hit_on", "hit_off", "chain_ok", "hit_on", "hit_off", "chain_ok", "hit_on", "hit_off", "cancel_ok"]);
    // a hit that follows another winds up for the middle of the band, never under ten frames, and does not hold
    let (lo, hi) = band(&mut it, "medium", "windup");
    assert_eq!(at(&beats, "windup2") - at(&beats, "follow"), ((lo + hi) / 2.0).floor().max(10.0).min(hi));
    run(&mut it, r#"(defaction quick (:class "light") (combo "slash" "thrust"))"#);
    let quick = beats_of(&it, "quick");
    assert_eq!(at(&quick, "windup2") - at(&quick, "follow"), 10.0, "a light arm still needs ten frames to come back");
    assert!(beats.iter().all(|b| b.get("hold").is_none()), "a medium chain holds nowhere");
    // the feet take turns: the first hit steps in, the second brings the rear foot up, the third steps again
    let stride = num(&json_of(&run(&mut it, r#"(get (get (get (style-data "souls") :classes) "medium") :stride)"#)));
    let z = |b: &Json, role: &str| num(&target(b, role).get("pos").and_then(|p| p.as_arr()).expect("a place")[2]);
    assert!((z(beat(&beats, "windup"), "root") - stride).abs() < 1e-9);
    assert!(beat(&beats, "windup").get("targets").and_then(|t| t.get("foot.R")).is_none(), "the rear foot stays for the first hit");
    assert!(beat(&beats, "windup2").get("targets").and_then(|t| t.get("root")).is_none(), "the body does not travel in the second");
    assert!((z(beat(&beats, "windup2"), "foot.R") - (z(beat(&beats, "ready"), "foot.R") + stride)).abs() < 1e-9, "the rear foot comes up");
    assert!((z(beat(&beats, "windup3"), "root") - 2.0 * stride).abs() < 1e-9, "and the third hit steps in again");
    // a heavy chain holds before its first hit only, and a vector of shapes works as well
    run(&mut it, r#"(defaction slow (:class "heavy" :grip 2) (combo ["overhead" "slash"]))"#);
    let holds = beats_of(&it, "slow").iter().filter(|b| b.get("hold").is_some()).count();
    assert_eq!(holds, 1);
    // a chain written by hand: a new windup after the carry-through starts the next hit, without a note
    let summary = show(&mut it, r#"(defaction mine (:class "light") (phase ready)
        (phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso -26)) (phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso 20))
        (phase follow auto (hands [0.7 -0.3 0.6] 0.85) (torso 26))
        (phase windup auto (hands [-0.2 0.95 0.15] 0.8) (torso -9)) (phase strike auto (hands [0.05 -0.2 0.97] 0.95) (torso 8 :bend 24))
        (phase recover auto))"#);
    assert!(!summary.contains(":notes"), "{summary}");
    assert_eq!(phases(&beats_of(&it, "mine")), ["ready", "windup", "hit_on", "strike", "hit_off", "follow", "windup2", "hit_on2", "strike2", "hit_off2", "recover", "end"]);
    // what is not a chain says so
    let e = fails(&mut it, r#"(defaction one (:class "medium") (combo "slash"))"#);
    assert!(e.message.contains("a chain has two to four hits"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction five (:class "medium") (combo "slash" "slash" "slash" "slash" "slash"))"#);
    assert!(e.message.contains("two to four hits") && e.hint.as_deref().unwrap_or_default().contains("chain_ok"), "{} / {:?}", e.message, e.hint);
    let e = fails(&mut it, r#"(defaction two (:class "medium") (combo "slash" "backstep"))"#);
    assert!(e.message.contains("combo"), "{}", e.message);
    let e = fails(&mut it, r#"(defaction three (:class "medium") (phase ready) (combo "slash" "thrust"))"#);
    assert!(e.message.contains("already has phases"), "{}", e.message);
}

/// A foot that steps forward under low hips dips its toes through the floor (found on the real engine). So a
/// phase that steps and says no sink rises a little; a sink the animator wrote is kept.
#[test]
fn a_forward_step_keeps_the_hips_up() {
    let (mut it, _) = engine();
    let drop = |b: &Json| num(target(b, "pelvis").get("drop").expect("the pelvis has a drop"));
    // no (sink ...) in the phase that strides: the hips rise from the stance's drop, and no note is needed
    let summary = show(&mut it, r#"(defaction plain (:class "medium") (phase ready)
        (phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso -34) (weight "back") (stride 0.2))
        (phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso 27 :bend 10) (weight "front")) (phase recover auto))"#);
    assert!(!summary.contains(":notes"), "{summary}");
    let beats = beats_of(&it, "plain");
    assert!(drop(beat(&beats, "windup")) < drop(beat(&beats, "ready")), "the step rises");
    assert!(drop(beat(&beats, "windup")) <= 0.06);
    // a sink the animator wrote is kept, without a note: the engine keeps a loose foot off the floor by itself
    let summary = show(&mut it, r#"(defaction deep (:class "medium") (phase ready)
        (phase windup auto (torso -34) (sink 0.12) (stride 0.2)) (phase strike auto (torso 27)) (phase recover auto))"#);
    assert_eq!(drop(beat(&beats_of(&it, "deep"), "windup")), 0.12);
    assert!(!summary.contains(":notes"), "{summary}");
    // a step back and a phase without a step are left alone
    let summary = show(&mut it, r#"(defaction back (:class "medium" :kind "hit") (phase ready)
        (phase impact auto (torso -10)) (phase reel auto (sink 0.12) (stride -0.24)) (phase recover auto))"#);
    assert!(!summary.contains(":notes"), "{summary}");
    // every shape the tool writes keeps its own rule, in every class
    for class in ["light", "medium", "heavy", "colossal"] {
        for shape in ["slash", "overhead", "thrust", "rising", "low"] {
            let summary = show(&mut it, &format!(r#"(defaction a (:class "{class}") (archetype "{shape}"))"#));
            assert!(!summary.contains(":notes"), "{class} {shape}: {summary}");
            assert!(drop(beat(&beats_of(&it, "a"), "windup")) <= 0.06, "{class} {shape}");
        }
    }
    // a short step is a step like any other
    let summary = show(&mut it, r#"(defaction shuffle (:class "medium") (phase ready)
        (phase windup auto (torso -34) (stride 0.08)) (phase strike auto (torso 27)) (phase recover auto))"#);
    assert!(!summary.contains(":notes"), "{summary}");
}
