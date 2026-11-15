//! The face and finger words (GOAL.md 3.8) against a stand-in engine that knows a rig with a screen face and
//! fingers, kata_m. The words write turns for small bones; these tests hold which bones a word touches, which way
//! they turn, and what a mistake is told. The sizes of the turns are data that may be tuned.

mod common;

use common::{engine, fails, j, json_of, run};
use ea_goal::{Interp, Json};

/// An interpreter whose engine knows kata_m and kata_f (the standard stand-in does).
fn with_kata() -> Interp {
    engine().0
}

fn num(j: &Json) -> f64 {
    j.as_f64().or_else(|| j.as_i64().map(|i| i as f64)).unwrap_or_else(|| panic!("not a number: {}", j.write()))
}

/// The targets of a clip's beat, by the beat's name.
fn targets(it: &Interp, clip: &str, beat: &str) -> Json {
    let c = json_of(&it.global_value(clip).expect("the clip is defined"));
    let beats = c.get("beats").and_then(|b| b.get("beats")).and_then(|b| b.as_arr()).expect("beats").to_vec();
    let b = beats.iter().find(|b| b.get("name").and_then(|n| n.as_str()) == Some(beat)).unwrap_or_else(|| panic!("no beat {beat}"));
    b.get("targets").cloned().unwrap_or_else(|| j("{}"))
}

/// A role's turn in a beat: [x, y, z] degrees, or None when the beat does not touch the role.
fn turn(t: &Json, role: &str) -> Option<[f64; 3]> {
    let v = t.get(role)?.get("offset_deg")?.as_arr()?.to_vec();
    Some([num(&v[0]), num(&v[1]), num(&v[2])])
}

const FACE: [&str; 27] = [
    "brow.in.L", "brow.mid.L", "brow.out.L", "lid.in.L", "lid.mid.L", "lid.out.L", "lid.low.in.L", "lid.low.mid.L", "lid.low.out.L", "mouth.L", "lip.up.L", "lip.low.L",
    "brow.in.R", "brow.mid.R", "brow.out.R", "lid.in.R", "lid.mid.R", "lid.out.R", "lid.low.in.R", "lid.low.mid.R", "lid.low.out.R", "mouth.R", "lip.up.R", "lip.low.R",
    "jaw", "lip.up", "lip.low",
];

/// (face "smile") says the whole face: every face bone gets a turn, the mouth's corners rise and part, and a later
/// (face) alone puts everything back.
#[test]
fn a_face_is_said_whole() {
    let mut it = with_kata();
    run(&mut it, r#"(defclip grin "a smile comes and goes" (:rig "kata_m" :length 30)
                      (beat 0 "plain" (face))
                      (after 8 "smile" (face "smile"))
                      (after 8 "half" (face "smile" 0.5))
                      (after 8 "gone" (face)))"#);
    let smile = targets(&it, "grin", "smile");
    for role in FACE {
        assert!(turn(&smile, role).is_some(), "{role} is said by (face ...)");
    }
    assert!(turn(&smile, "eye.L").is_none(), "the eyes stay as they were unless :gaze is given");
    let (l, r) = (turn(&smile, "mouth.L").unwrap(), turn(&smile, "mouth.R").unwrap());
    assert!(l[0] < 0.0 && r[0] < 0.0, "x below zero turns a piece up: the corners rise");
    assert!(l[1] > 0.0 && r[1] < 0.0 && (l[1] + r[1]).abs() < 1e-9, "the corners part, one the mirror of the other");
    let (lin, lmid) = (turn(&smile, "lid.low.in.L").unwrap()[0], turn(&smile, "lid.low.mid.L").unwrap()[0]);
    assert!(lmid < lin && lin < 0.0, "a smile lifts the lower lids, most in the middle: the arch of a smiling eye");
    assert!(turn(&smile, "lip.up.L").unwrap()[0] < 0.0 && turn(&smile, "lip.up.L").unwrap()[0] > l[0], "the lip half way to a corner rises part of the way");
    // half strength is half the turn
    let half = targets(&it, "grin", "half");
    assert!((turn(&half, "mouth.L").unwrap()[0] * 2.0 - l[0]).abs() < 0.01);
    // (face) alone is the neutral face
    for name in ["plain", "gone"] {
        let t = targets(&it, "grin", name);
        for role in FACE {
            assert_eq!(turn(&t, role), Some([0.0, 0.0, 0.0]), "{role} at {name}");
        }
    }
}

/// Parts by name, for one side or both, and names that add up.
#[test]
fn parts_can_be_said_by_name() {
    let mut it = with_kata();
    run(&mut it, r#"(defclip parts "parts" (:rig "kata_m" :length 40)
                      (beat 0 "smirk" (face :smile-l 0.8))
                      (after 8 "mixed" (face "angry" 0.5 "smile" 0.5))
                      (after 8 "stern" (face "smile" :smile -0.5))
                      (after 8 "wide" (face :lids 1 :brows 1 :open 0.5))
                      (after 8 "shut" (face :lids -1)))"#);
    let smirk = targets(&it, "parts", "smirk");
    assert!(turn(&smirk, "mouth.L").unwrap()[0] < 0.0, "the left corner rises");
    assert_eq!(turn(&smirk, "mouth.R"), Some([0.0, 0.0, 0.0]), "the right corner stays");
    // a part by name replaces what the named faces said for it
    let stern = targets(&it, "parts", "stern");
    assert!(turn(&stern, "mouth.L").unwrap()[0] > 0.0, "the corners go down");
    assert!(turn(&stern, "lid.low.mid.L").unwrap()[0] < 0.0, "the rest of the smile stays");
    // names add up: an angry brow with half a smile
    let mixed = targets(&it, "parts", "mixed");
    assert!(turn(&mixed, "brow.in.L").unwrap()[0] > 0.0 && turn(&mixed, "lid.in.L").unwrap()[0] > turn(&mixed, "lid.out.L").unwrap()[0], "the brow's inner end and the lid's inner end come down");
    // wide eyes, raised brows, a dropped jaw
    let wide = targets(&it, "parts", "wide");
    assert!(turn(&wide, "lid.in.L").unwrap()[0] < 0.0 && turn(&wide, "brow.out.R").unwrap()[0] < 0.0 && turn(&wide, "jaw").unwrap()[0] > 0.0);
    // closed lids travel much further than open ones
    let shut = targets(&it, "parts", "shut");
    assert!(turn(&shut, "lid.in.L").unwrap()[0] > 10.0 && turn(&shut, "lid.out.R").unwrap()[0] > 10.0);
}

/// (gaze ...) and (lids ...) change only their own bones, so they ride on top of a face.
#[test]
fn eyes_and_lids_move_on_their_own() {
    let mut it = with_kata();
    run(&mut it, r#"(defclip look "a look and a blink" (:rig "kata_m" :length 30)
                      (beat 0 "start" (face "smile") (gaze 0))
                      (after 3 "dart" (gaze 0.5 -0.2))
                      (after 6 "shut" (lids -1))
                      (after 3 "open" (lids 0))
                      (after 6 "aside" (face "smile" :gaze [-1 0])))"#);
    let dart = targets(&it, "look", "dart");
    let (l, r) = (turn(&dart, "eye.L").unwrap(), turn(&dart, "eye.R").unwrap());
    assert_eq!(l, r, "both eyes look the same way");
    assert!(l[1] > 0.0 && l[0] > 0.0, "+x looks toward the figure's left (a turn about y), -y down (a turn about +x)");
    assert!(turn(&dart, "mouth.L").is_none(), "gaze says nothing about the mouth: the smile stays");
    let shut = targets(&it, "look", "shut");
    assert!(turn(&shut, "lid.in.L").unwrap()[0] > 10.0);
    assert!(turn(&shut, "eye.L").is_none() && turn(&shut, "brow.in.L").is_none());
    assert_eq!(turn(&targets(&it, "look", "open"), "lid.out.R"), Some([0.0, 0.0, 0.0]));
    // :gaze inside face moves the eyes with the face
    assert!(turn(&targets(&it, "look", "aside"), "eye.R").unwrap()[1] < 0.0);
}

/// (fingers ...) shapes a hand: a finger closes toward the palm, which is the other way round on the other hand.
#[test]
fn fingers_shape_a_hand() {
    let mut it = with_kata();
    run(&mut it, r#"(defclip hand "hands" (:rig "kata_m" :length 40)
                      (beat 0 "fist" (fingers "R" "fist"))
                      (after 8 "both" (fingers "both" "fist"))
                      (after 8 "point" (fingers "R" "point"))
                      (after 8 "open" (fingers "L" "open"))
                      (after 8 "own" (fingers "L" :curl [0 1 0.5 0 0] :spread 0)))"#);
    let fist = targets(&it, "hand", "fist");
    for finger in ["thumb", "index", "middle", "ring", "pinky"] {
        for joint in 1..=3 {
            assert!(turn(&fist, &format!("digit.{finger}.{joint}.R")).is_some(), "{finger} {joint}");
        }
    }
    assert!(turn(&fist, "digit.index.1.L").is_none(), "the left hand is not touched");
    assert!(turn(&fist, "digit.index.2.R").unwrap()[2] > 60.0, "the right hand's fingers close about +z");
    let both = targets(&it, "hand", "both");
    assert_eq!(turn(&both, "digit.ring.2.L").unwrap()[2], -turn(&both, "digit.ring.2.R").unwrap()[2], "the left hand is the mirror");
    // pointing: the index stays out, the others close
    let point = targets(&it, "hand", "point");
    assert!(turn(&point, "digit.index.1.R").unwrap()[2] <= 0.0 && turn(&point, "digit.middle.1.R").unwrap()[2] > 60.0);
    // an open hand fans its fingers: index and little finger turn opposite ways about x
    let open = targets(&it, "hand", "open");
    assert!(turn(&open, "digit.index.1.L").unwrap()[0] * turn(&open, "digit.pinky.1.L").unwrap()[0] < 0.0);
    // numbers of your own
    let own = targets(&it, "hand", "own");
    assert_eq!(turn(&own, "digit.index.1.L").unwrap()[2], -75.0);
    assert_eq!(turn(&own, "digit.middle.1.L").unwrap()[2], -37.5);
    assert_eq!(turn(&own, "digit.ring.1.L"), Some([0.0, 0.0, 0.0]));
}

/// A mistake is told with what to write instead.
#[test]
fn mistakes_are_told_with_their_cure() {
    // a rig without a face
    let (mut plain, _) = engine();
    let e = fails(&mut plain, r#"(defclip a "x" (:length 10) (beat 0 (face "smile")))"#);
    assert!(e.message.contains("has no face"), "{}", e.message);
    assert!(e.hint.as_deref().unwrap_or("").contains("kata_m"), "{:?}", e.hint);
    let e = fails(&mut plain, r#"(defclip a "x" (:length 10) (beat 0 (fingers "R" "fist")))"#);
    assert!(e.message.contains("has no fingers"), "{}", e.message);
    let mut it = with_kata();
    let clip = |body: &str| format!(r#"(defclip a "x" (:rig "kata_m" :length 10) (beat 0 {body}))"#);
    let e = fails(&mut it, &clip(r#"(face "happy")"#));
    assert!(e.message.contains("no face named") && e.hint.as_deref().unwrap_or("").contains("smile"), "{} / {:?}", e.message, e.hint);
    let e = fails(&mut it, &clip("(face :grin 1)"));
    assert!(e.message.contains("no part") && e.hint.as_deref().unwrap_or("").contains("squint"), "{} / {:?}", e.message, e.hint);
    let e = fails(&mut it, &clip("(face :smile 3)"));
    assert!(e.message.contains("smile"), "{}", e.message);
    let e = fails(&mut it, &clip("(face :open-l 1)"));
    assert!(e.message.contains("no part"), "the jaw has no sides: {}", e.message);
    // the finer parts: the middle of a brow, one side of the upper lip, the lower lip
    run(&mut it, r#"(defclip fine "x" (:rig "kata_m" :length 10) (beat 0 "a" (face :arch 1 :lip-l 1 :pout 1)))"#);
    let t = targets(&it, "fine", "a");
    assert!(turn(&t, "brow.mid.L").unwrap()[0] < 0.0 && turn(&t, "brow.in.L") == Some([0.0, 0.0, 0.0]));
    assert!(turn(&t, "lip.up.L").unwrap()[0] < 0.0 && turn(&t, "lip.up.R") == Some([0.0, 0.0, 0.0]));
    assert!(turn(&t, "lip.low").unwrap()[0] < 0.0);
    let e = fails(&mut it, &clip("(face :smile)"));
    assert!(e.message.contains("no value"), "{}", e.message);
    let e = fails(&mut it, &clip("(gaze 2 0)"));
    assert!(e.message.contains("gaze"), "{}", e.message);
    let e = fails(&mut it, &clip(r#"(fingers "R" "paw")"#));
    assert!(e.message.contains("no shape") && e.hint.as_deref().unwrap_or("").contains("fist"), "{} / {:?}", e.message, e.hint);
    let e = fails(&mut it, &clip(r#"(fingers "R" :curl [1 1 1])"#));
    assert!(e.message.contains("one number or five"), "{}", e.message);
    let e = fails(&mut it, &clip(r#"(fingers "X" "fist")"#));
    assert!(e.message.contains("side"), "{}", e.message);
    // outside a beat the words say where they belong
    let e = fails(&mut it, r#"(face "smile")"#);
    assert!(e.message.contains("beat") || e.hint.as_deref().unwrap_or("").contains("beat"), "{} / {:?}", e.message, e.hint);
}

/// The words explain themselves, and (faces) lists what there is.
#[test]
fn the_words_explain_themselves() {
    let mut it = with_kata();
    for word in ["face", "gaze", "lids", "fingers", "faces"] {
        run(&mut it, &format!("(help '{word})"));
        let text = it.take_output();
        assert!(text.len() > 80, "{word}: {text}");
    }
    let all = json_of(&run(&mut it, "(faces)"));
    for name in ["neutral", "smile", "angry", "sad", "surprised", "afraid", "disgust", "smirk", "blink", "wink"] {
        assert!(all.get(name).is_some(), "{name}");
    }
}

/// A two-handed grip is written for the mannequin's wide shoulders; on a narrower fighter the hands come closer.
#[test]
fn a_narrow_fighter_holds_closer() {
    let mut it = with_kata();
    run(&mut it, r#"(defaction wide (:class "medium" :grip 2) (archetype "slash"))"#);
    run(&mut it, r#"(defaction narrow (:class "medium" :grip 2 :rig "kata_m") (archetype "slash"))"#);
    let grip = |it: &Interp, clip: &str| -> [f64; 3] {
        let t = targets(it, clip, "ready");
        let v = t.get("hand.L").and_then(|h| h.get("pos")).and_then(|p| p.as_arr()).expect("the other hand holds on").to_vec();
        [num(&v[0]), num(&v[1]), num(&v[2])]
    };
    let (w, n) = (grip(&it, "wide"), grip(&it, "narrow"));
    assert!(n[0] < w[0] && n[0] > 0.0, "closer sideways, and still on its own side: {n:?} against {w:?}");
    assert!(n[1].abs() <= w[1].abs() && n[2].abs() <= w[2].abs());
}
