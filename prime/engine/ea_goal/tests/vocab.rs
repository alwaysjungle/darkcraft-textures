//! The animation vocabulary (GOAL.md Part 3) against a stand-in engine: every word checks what it is
//! given and says how to fix it, and the live words send exactly what the engine documents.

mod common;

use common::{Calls, engine, fails, j, json_of, run};
use ea_goal::{Interp, Json};

fn show(it: &mut Interp, src: &str) -> String {
    format!("{}", run(it, src))
}

fn sent(calls: &Calls, method: &str) -> Vec<Json> {
    calls.borrow().iter().filter(|(m, _)| m == method).map(|(_, p)| p.clone()).collect()
}

fn beats_of(it: &Interp, name: &str) -> Json {
    let clip = json_of(&it.global_value(name).expect("the clip is defined"));
    clip.get("beats").expect("a clip value has beats").clone()
}

fn spec_of(it: &Interp, name: &str) -> Json {
    let mv = json_of(&it.global_value(name).expect("the move is defined"));
    mv.get("spec").expect("a move value has a spec").clone()
}

const HI: &str = r#"(defclip hi (:rig "mannequin" :units "leg")
  (beat 0 :pose "idle")
  (after 20 :ease "overshoot" (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R"))
  (layer breathe :amount 0.5))"#;

const SMASH: &str = r#"(defmove smash (:body "mannequin_h180")
  (weapon :kind "greatsword" :mass_kg 30 :len_m 1.6)
  (windup 22) (hold 6 :weapon_tip [0.2 2.4 -0.3]) (strike 5 :weapon_tip [0.0 0.1 1.5]) (follow 10) (recover 32)
  (stance :feet "wide" :plant all))"#;

// ---- defclip: mistakes are errors with the fix ------------------------------------------------------

/// A misspelt role is an error that names the closest roles; the engine itself would only drop it with a hint.
#[test]
fn a_misspelt_role_is_an_error_that_names_the_closest_roles() {
    let (mut it, _) = engine();
    let e = fails(&mut it, "(defclip a ()\n  (beat 0 :pose \"idle\")\n  (after 10\n    (target hnad.R :pos [0 1 0])))");
    assert_eq!(e.kind_word(), "value");
    assert!(e.message.contains("hnad.R is not a role of the rig mannequin"), "{}", e.message);
    assert!(e.hint.clone().unwrap_or_default().contains("did you mean hand.R"), "{:?}", e.hint);
    assert_eq!((e.line, e.col), (4, 5), "the error points at the (target ...) form");
}

/// The roles are those of the rig the clip names; a rig the engine does not have is the engine's own error.
#[test]
fn the_roles_are_checked_on_the_rig_the_clip_names() {
    let (mut it, calls) = engine();
    let e = fails(&mut it, r#"(defclip a (:rig "ghost") (beat 0 (target head :bend 3)))"#);
    assert!(e.message.contains("ghost") && e.message.contains("os error 2"), "{}", e.message);
    assert_eq!(sent(&calls, "rig.describe")[0].get("rig"), Some(&Json::Str(String::from("ghost"))));
}

/// The rig is asked once, however many clips and targets are defined.
#[test]
fn the_rig_is_asked_only_once() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    run(&mut it, "(defclip b () (beat 0 (target head :bend 3) (target chest :twist 4)))");
    assert_eq!(sent(&calls, "rig.describe").len(), 1);
}

/// A misspelt option is an error with the closest name and the whole list.
#[test]
fn a_misspelt_option_names_the_closest_one() {
    let (mut it, _) = engine();
    let e = fails(&mut it, r#"(defclip a (:untis "leg") (beat 0))"#);
    assert!(e.message.contains("there is no option :untis"), "{}", e.message);
    assert!(e.hint.unwrap_or_default().contains("did you mean units?"));
    let e = fails(&mut it, r#"(defclip a () (beat 0 :eaze "out"))"#);
    assert!(e.message.contains(":eaze"), "{}", e.message);
    let e = fails(&mut it, r#"(defclip a () (beat 0 (target hand.R :pso [0 1 0])))"#);
    assert!(e.message.contains(":pso") && e.hint.unwrap_or_default().contains("pos"));
}

/// Eases and feels are different lists; giving a feel as an ease explains the difference.
#[test]
fn a_feel_given_as_an_ease_is_explained() {
    let (mut it, _) = engine();
    let e = fails(&mut it, r#"(defclip a () (beat 0) (after 5 :ease "heavy"))"#);
    assert!(e.message.contains("is a feel"), "{}", e.message);
    let e = fails(&mut it, r#"(defclip a () (beat 0) (after 5 :ease "overshot"))"#);
    assert!(e.hint.unwrap_or_default().contains("did you mean overshoot"));
    let e = fails(&mut it, r#"(defclip a (:feel "bouncey") (beat 0))"#);
    assert!(e.hint.unwrap_or_default().contains("bouncy"));
    let e = fails(&mut it, r#"(defclip a (:feel {:preset "natural" :lfit 0.1}) (beat 0))"#);
    assert!(e.message.contains(":lfit"), "{}", e.message);
}

/// The first beat is at 0 and beats are in time order, as the engine requires; the error comes at definition.
#[test]
fn beat_times_start_at_zero_and_rise() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(defclip a () (beat 5))").message.contains("the first beat is at t 0"));
    assert!(fails(&mut it, "(defclip a () (beat 0) (beat 10) (beat 10))").message.contains("must come after"));
    assert!(fails(&mut it, "(defclip a () (after 10))").message.contains("has no beat before it"));
    assert!(fails(&mut it, "(defclip a () (beat 0) (after 0))").message.contains("must move forward"));
    assert!(fails(&mut it, "(defclip a ())").message.contains("at least one beat"));
}

/// (after n) adds to the beat before it and keeps the number kinds the author wrote.
#[test]
fn after_adds_to_the_beat_before() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defclip a () (beat 0) (after 20 "raise") (after 5.5) (beat 40))"#);
    assert_eq!(beats_of(&it, "a").write(), r#"{"beats":[{"t":0},{"t":20,"name":"raise"},{"t":25.5},{"t":40}]}"#);
}

/// Only what the author wrote is emitted: no defaults, no name key inside the clip, and nil means "leave it out".
#[test]
fn only_the_written_keys_are_emitted_and_nil_is_left_out() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defclip a (:fps nil :units "m") (beat 0 :pose "idle" :ease nil (target head :bend 3 :lean nil)))"#);
    assert_eq!(beats_of(&it, "a").write(), r#"{"units":"m","beats":[{"t":0,"pose":"idle","targets":{"head":{"bend":3}}}]}"#);
}

/// An option may be written with - or _; the engine's spelling goes out.
#[test]
fn hyphen_and_underscore_spell_the_same_option() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defclip a (:loop #t :length 30 :root-motion [0 0 1.2]) (beat 0 :off-balance #t (target forearm.L :offset-deg [0 10 0])))"#);
    let b = beats_of(&it, "a");
    assert_eq!(b.get("root_motion").map(Json::write).as_deref(), Some("[0,0,1.2]"));
    assert_eq!(b.write().matches("off_balance").count(), 1);
    assert_eq!(b.write().matches("offset_deg").count(), 1);
}

/// An option the engine would accept and then ignore is an error; *strict* turns that off.
#[test]
fn an_option_that_would_do_nothing_is_an_error_unless_strict_is_off() {
    let (mut it, _) = engine();
    for (form, word) in [
        ("(target hand.R :bend 3)", ":bend"),
        ("(target pelvis :pos [0 1 0])", ":pos"),
        ("(target chest :drop 0.1)", ":drop"),
        ("(target foot.L :look \"camera\")", ":look"),
        ("(target head :curl 1)", ":curl"),
        ("(target shin.L :twist 3)", ":twist"),
    ] {
        let e = fails(&mut it, &format!("(defclip a () (beat 0 {form}))"));
        assert!(e.message.contains("would do nothing") && e.message.contains(word), "{form}: {}", e.message);
    }
    run(&mut it, "(set! *strict* #f) (defclip a () (beat 0 (target hand.R :bend 3)))");
    assert_eq!(beats_of(&it, "a").write(), r#"{"beats":[{"t":0,"targets":{"hand.R":{"bend":3}}}]}"#);
}

/// Wrong kinds of value are caught: a vector of two, a string for a number, a number for a flag.
#[test]
fn wrong_kinds_of_value_are_refused() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(defclip a () (beat 0 (target hand.R :pos [1 2])))").message.contains("three numbers"));
    assert!(fails(&mut it, "(defclip a () (beat 0 (target hand.R :dir [0 1 0] :reach \"far\")))").message.contains("must be a number"));
    assert!(fails(&mut it, "(defclip a () (beat 0 (target foot.L :pos [0 0 0] :plant 1)))").message.contains("#t or #f"));
    assert!(fails(&mut it, "(defclip a (:fps 500) (beat 0))").message.contains("between 1 and 240"));
    assert!(fails(&mut it, "(defclip a (:units \"feet\") (beat 0))").message.contains("units"));
    assert!(fails(&mut it, "(defclip a (:loop 1) (beat 0))").message.contains("#t or #f"));
    assert!(fails(&mut it, "(defclip a () (beat 0 :events \"step\"))").message.contains("list of strings"));
    assert!(fails(&mut it, "(defclip a () (beat 0 (target hand.R)))").message.contains("say what hand.R does"));
    assert!(fails(&mut it, "(defclip a () (beat 0 (target hand.R \"plnated\")))").hint.unwrap_or_default().contains("planted"));
}

/// A role may only be targeted once in a beat.
#[test]
fn a_role_targeted_twice_in_one_beat_is_refused() {
    let (mut it, _) = engine();
    let e = fails(&mut it, "(defclip a () (beat 0 (target head :bend 3) (target head :lean 2)))");
    assert!(e.message.contains("already has a target"), "{}", e.message);
}

/// Spaces are checked: the role after rig: and bone:, the socket, the mark, and the word itself.
#[test]
fn spaces_are_checked_against_the_rig_and_the_clips_marks() {
    let (mut it, _) = engine();
    let t = |space: &str| format!("(defclip a () (beat 0 (target hand.R :pos [0 0 0] :space \"{space}\")))");
    assert!(fails(&mut it, &t("rig:uperarm.R")).hint.unwrap_or_default().contains("upperarm.R"));
    assert!(fails(&mut it, &t("bone:root")).message.contains("not a role"));
    assert!(fails(&mut it, &t("socket:grip")).hint.unwrap_or_default().contains("grip.L"));
    assert!(fails(&mut it, &t("wrold")).message.contains("is not a space"));
    assert!(fails(&mut it, &t("target:door")).message.contains("names a mark this clip does not have"));
    run(&mut it, "(defclip a () (mark door [0 1 2]) (beat 0 (target hand.R :pos [0 0 0] :space \"target:door\") (target head :look \"mark:door\")))");
    assert_eq!(beats_of(&it, "a").get("marks").map(Json::write).as_deref(), Some(r#"{"door":[0,1,2]}"#));
    for ok in ["body", "world", "camera", "ahead", "rig:upperarm.R", "bone:head", "socket:grip.R"] {
        run(&mut it, &t(ok));
    }
}

/// The loop rules of the engine are checked when the clip is defined.
#[test]
fn a_loop_must_be_longer_than_its_last_beat() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(defclip a (:loop #t :length 10) (beat 0) (beat 12))").message.contains("must be past its last beat"));
    assert!(fails(&mut it, "(defclip a (:loop #t) (beat 0))").message.contains("must be past its last beat"));
    let summary = show(&mut it, "(defclip a (:loop #t :length 24) (beat 0) (beat 12 (target head :bend 4)) (beat 24 (target head :bend 9)))");
    assert!(summary.contains("only closes the loop"), "{summary}");
}

/// Three things do not carry the way people expect; the definition says so in its notes (the clip is still made).
#[test]
fn the_three_carry_traps_are_noted() {
    let (mut it, _) = engine();
    let s = show(&mut it, "(defclip a () (beat 0 (target foot.L :pos [0.1 0 0.3] :plant #t)) (after 10 (target foot.L :pos [0.1 0 0.5])))");
    assert!(s.contains("lets go of the plant"), "{s}");
    let s = show(&mut it, r#"(defclip a () (beat 0 (target hand.R :dir [0 -1 0] :reach 0.9 :space "rig:upperarm.R")) (after 10 (target hand.R :dir [0 -1 0.4])))"#);
    assert!(s.contains(":space does not carry") && s.contains(":reach does not carry"), "{s}");
    let s = show(&mut it, r#"(defclip a () (beat 0 (target hand.R :dir [0 -1 0] :reach 0.9 :space "rig:upperarm.R")) (after 10 (target hand.R :dir [0 -1 0.4] :reach 0.9 :space "rig:upperarm.R")))"#);
    assert!(!s.contains(":notes"), "{s}");
}

/// Words used in the wrong place say where they belong.
#[test]
fn words_in_the_wrong_place_say_where_they_belong() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(target hand.R :pos [0 1 0])").message.contains("nothing to put a target in"));
    assert!(fails(&mut it, "(beat 0)").message.contains("no clip being defined"));
    assert!(fails(&mut it, "(layer breathe)").message.contains("no clip being defined"));
    assert!(fails(&mut it, "(defclip a () (beat 0 (beat 1)))").message.contains("cannot sit inside"));
    assert!(fails(&mut it, "(defclip a () (beat 0 (layer breathe)))").message.contains("belongs to the whole clip"));
    assert!(fails(&mut it, "(windup 10)").message.contains("no move being defined"));
    assert!(fails(&mut it, "(defclip a () (windup 10))").message.contains("no move being defined"));
    assert!(fails(&mut it, "(defclip a () (beat \"start\" 0))").hint.unwrap_or_default().contains("a beat starts with its frame"));
}

/// After a definition fails, nothing of it is left behind: the next one starts clean.
#[test]
fn a_failed_definition_leaves_nothing_behind() {
    let (mut it, _) = engine();
    fails(&mut it, "(defclip a () (beat 0 (target hnad.R :pos [0 1 0])))");
    assert!(fails(&mut it, "(target head :bend 1)").message.contains("nothing to put a target in"));
    assert!(it.global_value("a").is_none(), "a failed defclip defines nothing");
    run(&mut it, HI);
    assert_eq!(beats_of(&it, "hi").get("beats").map(|b| b.write().matches("\"t\"").count()), Some(2));
}

/// Layers and their options are checked (the engine ignores a misspelt layer key).
#[test]
fn layers_are_checked() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(defclip a () (beat 0) (layer breath))").message.contains("no layer kind"));
    assert!(fails(&mut it, "(defclip a () (beat 0) (layer breathe :amuont 1))").message.contains(":amuont"));
    run(&mut it, r#"(defclip a () (beat 0) (layer look-at :target "rig:hand.R" :weight 0.4) (layer breathe :rate 12))"#);
    assert_eq!(beats_of(&it, "a").get("layers").map(Json::write).as_deref(), Some(r#"[{"kind":"look_at","target":"rig:hand.R","weight":0.4},{"kind":"breathe","rate":12}]"#));
}

/// The body of a clip is ordinary Lisp: loops, variables and functions all work, and target* takes a computed role.
#[test]
fn the_body_of_a_clip_is_ordinary_lisp() {
    let (mut it, _) = engine();
    run(&mut it, r#"
      (defun swing (side amount) (target* (str "hand." side) :dir [0 -1 amount] :reach 0.9 :space (str "rig:upperarm." side)))
      (defclip swingy (:units "leg")
        (beat 0 :pose "idle")
        (dotimes (i 3)
          (after 8 (str "s" i)
            (swing "L" (* i 0.1))
            (when (even? i) (swing "R" 0.2)))))"#);
    let b = beats_of(&it, "swingy");
    let Some(Json::Arr(beats)) = b.get("beats") else { panic!("beats") };
    assert_eq!(beats.len(), 4);
    assert_eq!(beats[3].write(), r#"{"t":24,"name":"s2","targets":{"hand.L":{"dir":[0,-1,0.2],"reach":0.9,"space":"rig:upperarm.L"},"hand.R":{"dir":[0,-1,0.2],"reach":0.9,"space":"rig:upperarm.R"}}}"#);
    assert_eq!(beats[2].write(), r#"{"t":16,"name":"s1","targets":{"hand.L":{"dir":[0,-1,0.1],"reach":0.9,"space":"rig:upperarm.L"}}}"#);
}

/// The data forms: targets, layers and marks may be given as maps, and are checked the same way.
#[test]
fn targets_layers_and_marks_may_be_given_as_data() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defclip a (:marks {:door [0 1 2]} :layers [{:kind "breathe" :amount 0.4}])
        (beat 0 :targets {:foot.L "planted" "head" {:bend 3}}))"#);
    assert_eq!(beats_of(&it, "a").write(), r#"{"beats":[{"t":0,"targets":{"foot.L":"planted","head":{"bend":3}}}],"marks":{"door":[0,1,2]},"layers":[{"kind":"breathe","amount":0.4}]}"#);
    assert!(fails(&mut it, r#"(defclip a () (beat 0 :targets {:hnad.R "planted"}))"#).message.contains("not a role"));
}

/// planted, free and pin take several roles and give the engine's one-word targets.
#[test]
fn planted_free_and_pin_give_the_one_word_targets() {
    let (mut it, _) = engine();
    run(&mut it, "(defclip a () (beat 0 (planted foot.L foot.R) (free hand.L) (pin head)))");
    assert_eq!(beats_of(&it, "a").write(), r#"{"beats":[{"t":0,"targets":{"foot.L":"planted","foot.R":"planted","hand.L":"free","head":"hold"}}]}"#);
}

/// A clip's name becomes a file name, so it follows the engine's rule for names.
#[test]
fn a_clip_name_must_be_usable_as_a_file_name() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(defclip my.clip () (beat 0))").message.contains("becomes a file name"));
    run(&mut it, "(defclip my_clip-2 () (beat 0))");
}

/// *rig* is the rig of a clip that names none; it is written into the clip only when it is not the engine's default.
#[test]
fn the_rig_setting_is_used_by_clips_that_name_none() {
    let (mut it, calls) = engine();
    run(&mut it, "(defclip a () (beat 0 (target head :bend 1)))");
    assert_eq!(beats_of(&it, "a").get("rig"), None);
    run(&mut it, r#"(set! *rig* "mannequin_stocky") (defclip b () (beat 0 (target head :bend 1)))"#);
    assert_eq!(beats_of(&it, "b").get("rig"), Some(&Json::Str(String::from("mannequin_stocky"))));
    assert_eq!(sent(&calls, "rig.describe").len(), 2);
}

/// What a definition returns is small: the name, the kind, the counts, and notes when there are any.
#[test]
fn a_definition_returns_a_small_summary() {
    let (mut it, _) = engine();
    assert_eq!(show(&mut it, HI), r#"{:defined "hi" :kind "clip" :rig "mannequin" :beats 2}"#);
    assert_eq!(show(&mut it, SMASH), r#"{:defined "smash" :kind "move" :beats 5 :frames 76}"#);
}

// ---- the live words --------------------------------------------------------------------------------

/// (check clip) sends the clip inline, writes nothing, and returns the numbers and the engine's fix hints.
#[test]
fn check_sends_the_clip_inline_and_returns_the_report() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    let r = json_of(&run(&mut it, "(check hi)"));
    let p = &sent(&calls, "anim.check")[0];
    assert_eq!(p.get("name"), Some(&Json::Str(String::from("hi"))));
    assert!(matches!(p.get("beats"), Some(Json::Obj(_))));
    assert_eq!(r.get("pass"), Some(&Json::Bool(true)));
    assert_eq!(r.get("score"), Some(&Json::Float(96.4)));
    assert!(r.get("hints").map(Json::write).unwrap_or_default().contains("falls 4 cm short"));
    assert!(sent(&calls, "anim.clip.save").is_empty(), "check writes nothing");
}

/// check takes a clip file's name, and extra options go to the engine.
#[test]
fn check_takes_a_file_name_and_passes_options_on() {
    let (mut it, calls) = engine();
    run(&mut it, r#"(check "walk" :rig "mannequin_stocky")"#);
    assert_eq!(sent(&calls, "anim.check")[0].write(), r#"{"clip":"walk","rig":"mannequin_stocky","limit":65536}"#);
    run(&mut it, HI);
    run(&mut it, r#"(check hi :rig "mannequin_stocky")"#);
    assert_eq!(sent(&calls, "anim.check")[1].get("rig"), Some(&Json::Str(String::from("mannequin_stocky"))));
}

/// (sheet clip) renders the contact sheet without the GIF and returns its path with the numbers.
#[test]
fn sheet_returns_the_picture_path_with_the_numbers() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    let r = json_of(&run(&mut it, "(sheet hi)"));
    assert_eq!(sent(&calls, "anim.sheet")[0].get("gif"), Some(&Json::Bool(false)));
    assert!(r.get("sheet").map(Json::write).unwrap_or_default().ends_with("sheet.png\""));
    assert_eq!(r.get("pass"), Some(&Json::Bool(true)));
    assert_eq!(r.get("gif"), None);
    let r = json_of(&run(&mut it, r#"(sheet hi :gif #t :out "scripts/out/mine")"#));
    let p = &sent(&calls, "anim.sheet")[1];
    assert_eq!(p.get("gif"), Some(&Json::Bool(true)));
    assert_eq!(p.get("out"), Some(&Json::Str(String::from("scripts/out/mine"))));
    assert!(r.get("gif").is_some());
}

/// (watch form) evaluates the form and answers with numbers and a picture path in one reply.
#[test]
fn watch_gives_numbers_and_a_picture_in_one_reply() {
    let (mut it, calls) = engine();
    let r = json_of(&run(&mut it, &format!("(watch {HI})")));
    assert!(r.get("sheet").is_some() && r.get("score").is_some() && r.get("hints").is_some(), "{}", r.write());
    assert_eq!(sent(&calls, "anim.sheet").len(), 1);
    let r = json_of(&run(&mut it, "(watch hi)"));
    assert!(r.get("sheet").is_some());
    let r = json_of(&run(&mut it, &format!("(watch {SMASH})")));
    assert!(r.get("sheet").map(Json::write).unwrap_or_default().contains("_sheet.png"), "{}", r.write());
    assert_eq!(sent(&calls, "animator.preview").len(), 1);
    let r = json_of(&run(&mut it, r#"(watch (pose (:pose "idle") (target hand.R :pos [0.35 1.7 -0.2])))"#));
    assert!(r.get("png").is_some());
}

/// (save clip) writes the beats file through the engine, and refuses to replace a file this session did not write.
#[test]
fn save_will_not_replace_a_clip_file_it_did_not_write() {
    let (mut it, calls) = engine();
    run(&mut it, "(defclip walk () (beat 0 :pose \"idle\"))");
    let e = fails(&mut it, "(save walk)");
    assert!(e.message.contains("walk.beats.json already exists"), "{}", e.message);
    assert!(e.hint.unwrap_or_default().contains(":overwrite #t"));
    assert!(sent(&calls, "anim.clip.save").is_empty());
    let r = json_of(&run(&mut it, "(save walk :overwrite #t)"));
    assert!(r.get("path").map(Json::write).unwrap_or_default().contains("walk.beats.json"));
    assert_eq!(sent(&calls, "anim.clip.save").len(), 1);
    assert_eq!(sent(&calls, "anim.clip.save")[0].get("overwrite"), None, "overwrite is the vocabulary's own option");
    run(&mut it, "(save walk)");
    assert_eq!(sent(&calls, "anim.clip.save").len(), 2);
    run(&mut it, HI);
    run(&mut it, "(save hi)");
    assert_eq!(sent(&calls, "anim.clip.save").len(), 3, "a new name needs no flag");
    assert_eq!(show(&mut it, "*saved*"), r#"["walk" "hi"]"#);
}

/// (play clip) saves the clip, starts it in the engine, and from then on redefining the clip saves it again.
#[test]
fn play_makes_a_clip_live_and_redefining_it_saves_it_again() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    assert!(sent(&calls, "anim.clip.save").is_empty(), "defining a clip sends nothing");
    let r = json_of(&run(&mut it, "(play hi :pos [34 2 54] :blend 8)"));
    assert_eq!(sent(&calls, "anim.clip.save").len(), 1);
    assert_eq!(sent(&calls, "anim.play")[0].write(), r#"{"clip":"hi","pos":[34,2,54],"blend":8,"limit":65536}"#);
    assert_eq!(r.get("playing"), Some(&Json::Str(String::from("hi"))));
    assert_eq!(r.get("pass"), Some(&Json::Bool(true)));
    assert_eq!(show(&mut it, "*live*"), r#"{:hi "anim"}"#);
    let summary = json_of(&run(&mut it, &HI.replace("0.72", "0.8")));
    assert_eq!(sent(&calls, "anim.clip.save").len(), 2, "the redefinition is pushed to the engine");
    assert!(sent(&calls, "anim.clip.save")[1].write().contains("0.8"));
    assert_eq!(summary.get("live").and_then(|l| l.get("pass")), Some(&Json::Bool(true)));
    // the engine leaves the first character it spawns standing still, so play swaps it for a fresh one
    // while a stand-in far below the floor keeps the model loaded (see %start-player in prelude.lisp)
    let plays: Vec<String> = sent(&calls, "anim.play").iter().map(Json::write).collect();
    assert_eq!(plays[1], r#"{"clip":"hi","pos":[0,-500,0],"blend":8,"name":"%goal-stand-in","limit":65536}"#);
    assert_eq!(plays[2], r#"{"name":"anim","stop":true,"limit":65536}"#);
    assert_eq!(plays[3], plays[0], "the character is spawned again under the same name");
    assert_eq!(plays[4], r#"{"name":"%goal-stand-in","stop":true,"limit":65536}"#);
    assert_eq!(plays.len(), 5);
    run(&mut it, "(stop)");
    assert_eq!(sent(&calls, "anim.play")[5].write(), r#"{"name":"anim","stop":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "*live*"), "{}");
    run(&mut it, HI);
    assert_eq!(sent(&calls, "anim.clip.save").len(), 2, "after stop a redefinition is not pushed");
}

/// play takes a clip file's name too, and refuses a move.
#[test]
fn play_takes_a_file_name_and_refuses_a_move() {
    let (mut it, calls) = engine();
    run(&mut it, r#"(play "walk" :name "npc")"#);
    assert_eq!(sent(&calls, "anim.play")[0].write(), r#"{"clip":"walk","name":"npc","limit":65536}"#);
    run(&mut it, SMASH);
    assert!(fails(&mut it, "(play smash)").message.contains("only Animation Kit clips play"));
    assert!(fails(&mut it, r#"(play "walk" :speed 2)"#).message.contains(":speed"));
}

/// (events) drains the clip events that fired in the engine.
#[test]
fn events_returns_what_fired() {
    let (mut it, calls) = engine();
    assert_eq!(show(&mut it, "(events)"), r#"[{:clip "walk" :frame 16 :event "step"}]"#);
    assert_eq!(sent(&calls, "anim.play")[0].write(), r#"{"events":true,"limit":65536}"#);
}

/// (pose ...) solves one frame, writes one picture and returns its path with the numbers.
#[test]
fn pose_solves_one_frame_and_names_its_picture() {
    let (mut it, calls) = engine();
    let r = json_of(&run(&mut it, r#"(pose (:pose "idle" :units "leg" :name "reach1") (target hand.R :pos [0.35 1.7 -0.2] :space "body"))"#));
    assert_eq!(sent(&calls, "anim.pose")[0].write(), r#"{"rig":"mannequin","name":"reach1","pose":"idle","units":"leg","targets":{"hand.R":{"pos":[0.35,1.7,-0.2],"space":"body"}},"png":"scripts/out/goal/reach1.png","limit":65536}"#);
    assert!(r.get("png").map(Json::write).unwrap_or_default().contains("reach1.png"));
    assert!(r.get("com").is_some() && r.get("joints").is_some() && r.get("pass").is_some());
    run(&mut it, r#"(pose (:png #f) (target head :bend 10))"#);
    assert_eq!(sent(&calls, "anim.pose")[1].get("png"), None);
    run(&mut it, r#"(pose (target head :bend 10))"#);
    assert_eq!(sent(&calls, "anim.pose")[2].get("png"), Some(&Json::Str(String::from("scripts/out/goal/pose.png"))));
    assert!(fails(&mut it, "(pose (target hnad.R :pos [0 1 0]))").message.contains("not a role"));
}

/// (rig) asks the engine again each time; (roles) lists what a target may name.
#[test]
fn rig_and_roles_ask_the_engine() {
    let (mut it, calls) = engine();
    assert_eq!(show(&mut it, "(-> (rig) leg_m)"), "0.93");
    assert_eq!(show(&mut it, "(length (roles))"), "17");
    assert_eq!(show(&mut it, "(member? \"root\" (roles))"), "#t");
    assert_eq!(sent(&calls, "rig.describe").len(), 3);
}

// ---- defmove ----------------------------------------------------------------------------------------

/// The engine reads frame counts as integers and silently uses 10 for anything else: 22.5 is an error, 22.0 becomes 22.
#[test]
fn a_frame_count_must_be_whole() {
    let (mut it, _) = engine();
    let e = fails(&mut it, "(defmove m () (weapon :kind \"sword\") (windup 22.5))");
    assert!(e.message.contains("the frame count") && e.message.contains("must be a whole number"), "{}", e.message);
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"sword\") (windup 0))").message.contains("between 1 and 600"));
    run(&mut it, "(defmove m () (weapon :kind \"sword\") (windup (* 2 11.0)) (strike 5))");
    assert_eq!(spec_of(&it, "m").get("beats").map(Json::write).as_deref(), Some(r#"[{"name":"windup","frames":22},{"name":"strike","frames":5}]"#));
}

/// Misspelt goals, classes and stance names are errors with the closest name (the engine ignores all three).
#[test]
fn misspelt_names_in_a_move_are_errors() {
    let (mut it, _) = engine();
    let w = "(weapon :kind \"sword\" :mass_kg 4 :len_m 1.0)";
    let e = fails(&mut it, &format!("(defmove m () {w} (strike 5 :weapon_tpi [0 1 1]))"));
    assert!(e.hint.unwrap_or_default().contains("weapon_tip"));
    let e = fails(&mut it, &format!("(defmove m (:class \"heavvy\") {w} (strike 5))"));
    assert!(e.hint.unwrap_or_default().contains("did you mean heavy?"));
    let e = fails(&mut it, &format!("(defmove m () {w} (windup 9) (strike 5) (stance :plant [\"windup\" \"strke\"]))"));
    assert!(e.message.contains("strke") && e.hint.unwrap_or_default().contains("strike"));
    let e = fails(&mut it, &format!("(defmove m () {w} (windup 9) (strike 5) (stance :plant (all-but \"hold\")))"));
    assert!(e.message.contains("hold"), "{}", e.message);
    let e = fails(&mut it, &format!("(defmove m () {w} (strike 5) (stance :feet \"wyde\"))"));
    assert!(e.hint.unwrap_or_default().contains("wide"));
    let e = fails(&mut it, &format!("(defmove m (:bdoy \"mannequin_h180\") {w} (strike 5))"));
    assert!(e.hint.unwrap_or_default().contains("body"));
    let e = fails(&mut it, "(defmove m () (weapon :kind \"sword\" :mass 4) (strike 5))");
    assert!(e.hint.unwrap_or_default().contains("mass_kg"));
}

/// A move needs a weapon and a beat; numbers outside the engine's ranges are errors, not silent clamps.
#[test]
fn a_move_is_checked_as_a_whole() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(defmove m () (strike 5))").message.contains("needs a weapon"));
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"sword\"))").message.contains("at least one beat"));
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"sword\" :mass_kg 500) (strike 5))").message.contains("between 0.2 and 200"));
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"sword\" :hands 3) (strike 5))").message.contains("between 1 and 2"));
    assert!(fails(&mut it, "(defmove m (:hitstop 2.5) (weapon :kind \"sword\") (strike 5))").message.contains("whole number"));
    assert!(fails(&mut it, "(defmove m (:hitstop 12) (weapon :kind \"sword\") (strike 5))").message.contains("between 0 and 8"));
    assert!(fails(&mut it, "(defmove m (:body \"ogre\") (weapon :kind \"sword\") (strike 5))").message.contains("does not say its height"));
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"sword\") (strike 5) (style :exaggeration 9))").message.contains("between 0 and 3"));
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"sword\") (weapon :kind \"axe\") (strike 5))").message.contains("one weapon"));
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"greatsword\" :len_m 1.6) (strike 5 :hand_l [0 1 0]))").message.contains("held in both hands"));
    assert!(fails(&mut it, "(defmove m () (weapon :kind \"sword\") (strike 5 :weapon_tip [0 1 1]) (strike 5 :weapon_tip [0 1 2]))").message.contains("goals are given to two beats named strike"));
    run(&mut it, "(defmove m (:body \"ogre\") (weapon :kind \"sword\") (strike 5) (body-params :height_m 2.4))");
}

/// Options, persona and the generic beat word all land in the spec the engine documents.
#[test]
fn every_part_of_a_move_lands_in_the_spec() {
    let (mut it, _) = engine();
    let summary = show(&mut it, r#"(defmove brute "a slow heavy swing" (:body "mannequin_h200" :class "heavy" :hitstop 4.0 :victim [0 0 1.4] :chain 2 :core "kinematic")
        (weapon :kind "club" :mass_kg 12 :len_m 1.2 :hands 2)
        (persona :aggression 0.9 :dead-arm #f :tempo 1.2)
        (windup 20)
        (beat "strike2" 6 :weapon-tip [0 0.2 1.4] :weapon_via [0.4 1.8 0.6])
        (move-beat "wobble" 12)
        (stance :plant ["windup"]))"#);
    assert_eq!(
        spec_of(&it, "brute").write(),
        r#"{"name":"brute","about":"a slow heavy swing","body":"mannequin_h200","weapon":{"kind":"club","mass_kg":12,"len_m":1.2,"hands":2},"beats":[{"name":"windup","frames":20},{"name":"strike2","frames":6},{"name":"wobble","frames":12}],"targets":[{"beat":"strike2","weapon_tip":[0,0.2,1.4],"weapon_via":[0.4,1.8,0.6]}],"stance":{"plant":["windup"]},"hitstop":4,"victim":[0,0,1.4],"chain":2,"persona":{"aggression":0.9,"dead_arm":false,"tempo":1.2},"class":"heavy","core":"kinematic"}"#
    );
    assert!(summary.contains("wobble") && summary.contains("no special meaning"), "{summary}");
}

/// (check move) writes nothing; (solve move) and (sheet move) write the solved clip and say so by returning its path.
#[test]
fn the_live_words_work_on_moves() {
    let (mut it, calls) = engine();
    run(&mut it, SMASH);
    let r = json_of(&run(&mut it, "(check smash)"));
    assert_eq!(r.get("pass"), Some(&Json::Bool(false)));
    assert_eq!(r.get("score"), Some(&Json::Float(0.81)));
    assert!(r.get("fails").map(Json::write).unwrap_or_default().contains("frames_windup"));
    assert!(matches!(sent(&calls, "animator.check")[0].get("spec"), Some(Json::Obj(_))));
    let r = json_of(&run(&mut it, "(solve smash)"));
    assert!(r.get("clip").map(Json::write).unwrap_or_default().contains(".clip.json"));
    assert_eq!(r.get("frames"), Some(&Json::Int(76)));
    assert_eq!(r.get("pass"), Some(&Json::Bool(true)));
    let r = json_of(&run(&mut it, "(sheet smash)"));
    assert!(r.get("sheet").is_some() && r.get("mp4").is_some() && r.get("clip").is_some());
    run(&mut it, r#"(solve "gs_overhead_smash")"#);
    assert_eq!(sent(&calls, "animator.solve")[1].write(), r#"{"move":"gs_overhead_smash","limit":65536}"#);
    run(&mut it, r#"(check (move-file "enemy_lunge"))"#);
    assert_eq!(sent(&calls, "animator.check")[1].write(), r#"{"move":"enemy_lunge","limit":65536}"#);
    assert_eq!(show(&mut it, "(-> (describe smash) grammar)"), r#""greatweapon""#);
    assert!(fails(&mut it, "(save smash)").message.contains("only a clip"));
}

// ---- the vocabulary as part of the language -------------------------------------------------------------

/// The vocabulary's words are protected like the built-ins, and each explains itself through help.
#[test]
fn the_words_are_protected_and_documented() {
    let (mut it, _) = engine();
    assert!(fails(&mut it, "(define beat 5)").message.contains("cannot be redefined"));
    assert!(fails(&mut it, "(defun check (x) x)").message.contains("cannot be redefined"));
    for word in ["defclip", "defmove", "beat", "after", "target", "planted", "free", "pin", "layer", "mark", "weapon", "windup", "strike", "stance", "style", "persona", "check", "sheet", "save", "play", "stop", "events", "pose", "watch", "solve", "describe", "rig", "roles"] {
        run(&mut it, &format!("(doc '{word})"));
        let text = it.take_output();
        assert!(text.contains(word) && text.len() > 40, "(doc '{word}) printed: {text}");
    }
}

/// The settings are ordinary variables the user may set; the working parts never show up as the user's definitions.
#[test]
fn the_settings_can_be_set_and_only_user_names_count_as_changed() {
    let (mut it, _) = engine();
    it.take_changed();
    run(&mut it, HI);
    run(&mut it, "(set! *strict* #f)");
    let changed: Vec<String> = it.take_changed().iter().map(|s| s.name().to_string()).collect();
    assert_eq!(changed, vec![String::from("hi"), String::from("*strict*")]);
    assert_eq!(j("1"), Json::Int(1));
}

/// (check-all [...]) checks many clips and moves in one go: one short row each, failures first, lowest scores first.
#[test]
fn check_all_reports_many_at_once() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    run(&mut it, SMASH);
    let r = json_of(&run(&mut it, r#"(check-all [hi smash "walk" (clip-file "no_such_clip")])"#));
    assert_eq!(r.get("checked"), Some(&Json::Int(4)));
    assert_eq!(r.get("passed"), Some(&Json::Int(2)));
    assert_eq!(r.get("failed").map(Json::write).as_deref(), Some(r#"["no_such_clip","smash"]"#));
    let Some(Json::Arr(rows)) = r.get("rows") else { panic!("rows") };
    let names: Vec<String> = rows.iter().map(|row| row.get("name").map(Json::write).unwrap_or_default()).collect();
    assert_eq!(names, ["\"no_such_clip\"", "\"smash\"", "\"hi\"", "\"walk\""]);
    assert!(rows[0].get("fails").map(Json::write).unwrap_or_default().contains("os error 2"), "a clip that cannot be checked says why");
    assert_eq!(sent(&calls, "anim.check").len(), 3);
    assert_eq!(sent(&calls, "animator.check").len(), 1);
    assert!(fails(&mut it, "(check-all hi)").message.contains("expected a list"));
}

/// With *swap-first* off, play is exactly one anim.play call (for an engine whose first character moves).
#[test]
fn the_first_character_swap_can_be_switched_off() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    run(&mut it, "(set! *swap-first* #f) (play hi)");
    assert_eq!(sent(&calls, "anim.play").len(), 1);
    assert!(sent(&calls, "engine.status").is_empty());
}

/// Inside the engine a form cannot wait for frames, so play hands the first-character swap to a process,
/// which carries it out 60 frames later.
#[test]
fn inside_the_engine_play_swaps_by_a_process() {
    let (mut it, calls) = engine();
    it.set_host_ticks(true);
    run(&mut it, HI);
    run(&mut it, "(play hi)");
    assert_eq!(sent(&calls, "anim.play").len(), 1);
    assert_eq!(it.process_count(), 1);
    for _ in 0..60 {
        it.tick();
    }
    assert_eq!(sent(&calls, "anim.play").len(), 1, "the swap waits for 60 frames");
    assert!(it.tick().errors.is_empty());
    assert_eq!(sent(&calls, "anim.play").len(), 5, "stand-in, stop, spawn again, stop the stand-in");
    assert_eq!(it.process_count(), 0);
}

/// A rig file can only be changed from the goal program; anywhere else the rig words say so.
#[test]
fn rig_words_need_the_goal_program() {
    let (mut it, _) = engine();
    let e = fails(&mut it, "(set-limit! 'pelvis 'x -20 20)");
    assert!(e.message.contains("goal program"), "{}", e.message);
    assert!(fails(&mut it, "(rig-restore!)").message.contains("goal program"));
}

/// When the engine refuses a changed rig file, the old one is written back and the engine's message is given.
#[test]
fn a_rig_edit_the_engine_refuses_is_put_back() {
    let (mut it, calls) = engine();
    // stand-ins for the goal program's file words: they remember what was written
    run(&mut it, r#"
      (define written [])
      (define rig-data {:name "ghost" :bones [{:name "Hips" :parent nil :role "pelvis" :mass 1.0 :limits {:x [-35.0 35.0]}}]})
      (defun %rig-read (rig-name) {:path "assets/rigs/x.rig.json" :data rig-data})
      (defun %rig-write (rig-name data) (push! written (-> data bones 0 limits x)) "assets/rigs/x.rig.json")"#);
    // the stand-in engine does not know the rig "ghost": its rig.load fails
    let e = fails(&mut it, r#"(set-limit! 'pelvis 'x -20 20 "ghost")"#);
    assert!(e.message.contains("the engine refused the changed rig file") && e.message.contains("os error 2"), "{}", e.message);
    assert_eq!(show(&mut it, "written"), "[[-20.0 20.0] [-35.0 35.0]]", "the change, then the old values again");
    assert_eq!(sent(&calls, "rig.load").len(), 1);
    // a rig the engine accepts: one write, checked
    assert_eq!(show(&mut it, r#"(set! written []) (select-keys (set-limit! 'pelvis 'x -20 20 "mannequin") [:checked :limits])"#), "{:checked #t :limits [-20 20]}");
    assert_eq!(show(&mut it, "written"), "[[-20.0 20.0]]");
}

// ---- findings of the review, each held by a test ------------------------------------------------------

/// Inside the engine the swap is made by a process 60 frames later. By then the player may show another
/// clip: the swap plays what is wanted NOW, never the clip of the play that started it.
#[test]
fn a_later_play_decides_what_the_waiting_swap_plays() {
    let (mut it, calls) = common::engine_with_players();
    it.set_host_ticks(true);
    run(&mut it, HI);
    run(&mut it, "(defclip bye () (beat 0 :pose \"idle\"))");
    run(&mut it, "(play hi) (play bye)");
    assert_eq!(show(&mut it, "*live*"), r#"{:bye "anim"}"#, "hi is not live on a player that bye took over");
    assert_eq!(sent(&calls, "anim.play").len(), 2, "bye switched the player that hi spawned");
    for _ in 0..61 {
        assert!(it.tick().errors.is_empty());
    }
    let plays = sent(&calls, "anim.play");
    assert_eq!(plays.len(), 6, "one swap: stand-in, stop, spawn again, stop the stand-in");
    let clip_of = |p: &Json| p.get("clip").map(Json::write).unwrap_or_default();
    assert_eq!(clip_of(&plays[4]), "\"bye\"", "the swap spawns the clip wanted now");
    assert_eq!(plays[4].get("name"), None, "on the player itself");
    assert!(plays[2..].iter().all(|p| clip_of(p) != "\"hi\""), "hi is not played again");
    assert_eq!(it.process_count(), 0);
}

/// When the later play spawned a character of its own, the earlier swap is called off: one swap, the last.
#[test]
fn only_the_last_spawn_of_a_player_is_swapped() {
    let (mut it, calls) = engine(); // this stand-in never answers `switched`: every play is a spawn
    it.set_host_ticks(true);
    run(&mut it, HI);
    run(&mut it, "(defclip bye () (beat 0 :pose \"idle\"))");
    run(&mut it, "(play hi) (play bye)");
    for _ in 0..61 {
        assert!(it.tick().errors.is_empty());
    }
    let plays = sent(&calls, "anim.play");
    assert_eq!(plays.len(), 6, "two plays and ONE swap");
    assert!(plays[2..].iter().all(|p| p.get("clip") != Some(&Json::Str(String::from("hi")))), "hi is not played again");
    assert_eq!(it.process_count(), 0);
}

/// (stop) calls a waiting swap off, so the character does not come back 60 frames later.
#[test]
fn stop_calls_the_waiting_swap_off() {
    let (mut it, calls) = common::engine_with_players();
    it.set_host_ticks(true);
    run(&mut it, HI);
    run(&mut it, "(play hi) (stop)");
    assert_eq!(sent(&calls, "anim.play").len(), 2);
    for _ in 0..61 {
        assert!(it.tick().errors.is_empty());
    }
    assert_eq!(sent(&calls, "anim.play").len(), 2, "nothing is played after the stop");
    assert_eq!(show(&mut it, "*live*"), "{}");
    assert_eq!(it.process_count(), 0);
}

/// The manual's process example (5.2): play inside a process, clip after clip on one player, then stop.
#[test]
fn a_process_can_play_clips_in_a_row() {
    let (mut it, calls) = common::engine_with_players();
    it.set_host_ticks(true);
    run(&mut it, r#"
      (defstate greeting (npc)
        :code (behavior (clips)
                (dolist (c clips)
                  (play c :name "npc" :blend 8)
                  (dotimes (i 90) (suspend)))
                (stop "npc")))
      (process-spawn greeting ["idle" "wave" "idle"])"#);
    for _ in 0..280 {
        assert!(it.tick().errors.is_empty());
    }
    let shown: Vec<String> = sent(&calls, "anim.play")
        .iter()
        .filter(|p| p.get("name") == Some(&Json::Str(String::from("npc"))))
        .map(|p| p.get("clip").map(Json::write).unwrap_or_else(|| String::from("stop")))
        .collect();
    assert_eq!(shown, ["\"idle\"", "stop", "\"idle\"", "\"wave\"", "\"idle\"", "stop"], "spawn, the swap, two switches, the end");
    assert_eq!(it.process_count(), 0);
}

/// Mark names are data: a mark given in the option list keeps its name, so target:front-door finds it.
#[test]
fn marks_in_the_option_list_keep_their_names() {
    let (mut it, _) = engine();
    run(&mut it, r#"(defclip m (:marks {:front-door [0 1 2]})
      (beat 0 (target hand.R :pos [0 0 0] :space "target:front-door")))"#);
    assert_eq!(beats_of(&it, "m").get("marks").map(Json::write).as_deref(), Some(r#"{"front-door":[0,1,2]}"#));
    assert!(fails(&mut it, "(defclip m (:marks {:door [0 1]}) (beat 0))").message.contains("the mark door must be three numbers"));
}

/// What the engine would ignore on this role, on this rig or in this target is an error (AK 2.4).
#[test]
fn options_the_engine_would_ignore_on_this_role_or_rig_are_errors() {
    let (mut it, _) = engine();
    let clip = |body: &str| format!("(defclip a () (beat 0 {body}))");
    for (body, part) in [
        ("(target hand.R :curl 0.8)", "has none"), // the mannequin has no finger roles
        ("(target foot.L :pos [0.1 0 0] :rot [0 10 0])", "contact"),
        ("(target chest :dir [0 0 1])", "pelvis and chest"),
        ("(target head :pole [0 0 1])", "limbs only"),
        ("(target head :plant #t)", "can be planted"),
        ("(planted chest)", "can be planted"),
        ("(target hand.R :pos [0.3 1.2 0.2] :reach 0.5)", ":reach would do nothing"),
        ("(target hand.R :reach 0.5)", ":reach would do nothing"),
        ("(target hand.R :space \"world\")", ":space would do nothing"),
        ("(target root :pos [0 0 1] :space \"world\")", ":space on root"),
    ] {
        let e = fails(&mut it, &clip(body));
        assert!(e.message.contains("would do nothing") && e.message.contains(part), "{body}: {}", e.message);
        assert!(e.hint.unwrap_or_default().contains("*strict*"), "{body}");
    }
    // what the engine does use still passes
    run(&mut it, &clip("(target hand.R :pos [0.3 1.2 0.2] :rot [0 10 0] :pole [0 -1 0] :plant #t) (planted foot.L pelvis) (target head :look [0 1.6 2] :space \"world\")"));
    run(&mut it, &format!("(set! *strict* #f) {}", clip("(target hand.R :curl 0.8 :reach 0.5)")));
}

/// After a pose beat nothing is known of what the pose file gave a role, so the usual traps are noted with "if".
#[test]
fn a_pose_beat_makes_the_carried_values_unknown() {
    let (mut it, _) = engine();
    let s = show(&mut it, r#"(defclip step (:units "leg")
        (beat 0 :pose "idle")
        (after 12 (target foot.R :pos [-0.13 0 0.3]) (target hand.R :dir [-0.1 -1 0.4])))"#);
    assert!(s.contains("foot.R: a new position without :plant #t lets go of the plant, if the pose"), "{s}");
    assert!(s.contains("hand.R: :dir without :reach and :space"), "{s}");
    let s = show(&mut it, r#"(defclip step (:units "leg")
        (beat 0 :pose "idle")
        (after 12 (target foot.R :pos [-0.13 0 0.3] :plant #t) (target hand.R :dir [-0.1 -1 0.4] :reach 0.9 :space "body")))"#);
    assert!(!s.contains(":notes"), "{s}");
}

/// A role-level ease and the space of a look point are followed; root and a loop's closing beat get no notes.
#[test]
fn eases_and_look_points_are_followed_and_root_and_closing_beats_are_left_alone() {
    let (mut it, _) = engine();
    let s = show(&mut it, r#"(defclip e () (beat 0)
        (after 10 (target hand.R :pos [0.3 1.2 0.2] :ease "snap"))
        (after 10 :ease "out" (target hand.R :pos [0.3 1.3 0.2])))"#);
    assert!(s.contains("hand.R: the role still carries :ease") && s.contains("overrides this beat's :ease"), "{s}");
    let s = show(&mut it, r#"(defclip l () (beat 0 (target head :look [0 1.6 2] :space "world")) (after 10 (target head :look [1 1.6 2])))"#);
    assert!(s.contains("this :look point is in body space"), "{s}");
    let s = show(&mut it, "(defclip r () (beat 0 (target root :pos [0 0 0])) (after 10 (target root :pos [0 0 1])))");
    assert!(!s.contains(":notes"), "{s}");
    let s = show(&mut it, r#"(defclip c (:loop #t :length 20)
        (beat 0 (target hand.R :dir [0 1 0] :reach 0.5 :space "world"))
        (after 10 (target hand.R :dir [0 1 0.2] :reach 0.5 :space "world"))
        (after 10 (target hand.R :dir [0 1 0])))"#);
    assert!(s.contains("only closes the loop") && !s.contains("does not carry"), "{s}");
}

/// Clip options the engine would ignore are errors: travel without a loop, springs in a beat's feel, a space
/// on a look_at layer whose target is not a point.
#[test]
fn clip_options_the_engine_would_ignore_are_errors() {
    let (mut it, _) = engine();
    let e = fails(&mut it, "(defclip a (:root-motion [0 0 1.2]) (beat 0))");
    assert!(e.message.contains(":root-motion would do nothing"), "{}", e.message);
    assert!(e.hint.unwrap_or_default().contains(":loop #t"));
    run(&mut it, "(defclip a (:loop #t :length 20 :root-motion [0 0 1.2]) (beat 0) (after 10))");
    let e = fails(&mut it, "(defclip a () (beat 0 :feel {:preset \"heavy\" :stiffness 40}))");
    assert!(e.message.contains(":stiffness in a beat's :feel would do nothing"), "{}", e.message);
    run(&mut it, "(defclip a (:feel {:preset \"heavy\" :stiffness 40}) (beat 0 :feel {:lag 2}))");
    let e = fails(&mut it, "(defclip a () (beat 0) (layer look_at :target \"camera\" :space \"world\"))");
    assert!(e.message.contains(":space would do nothing"), "{}", e.message);
    run(&mut it, "(defclip a () (beat 0) (layer look_at :target [0 1.6 2] :space \"world\"))");
}

/// The engine ignores a param it does not know: the live words pass only what their method reads.
#[test]
fn the_live_words_refuse_options_the_engine_does_not_read() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    run(&mut it, SMASH);
    for src in ["(sheet hi :giff #t)", "(check hi :rigg \"x\")", "(save hi :sheat #t)", "(solve smash :out \"x\")", "(check smash :rig \"mannequin\")", "(sheet smash :gif #t)"] {
        let e = fails(&mut it, src);
        assert!(e.message.contains("there is no option"), "{src}: {}", e.message);
    }
    assert!(fails(&mut it, "(sheet hi :gif 1)").message.contains(":gif must be #t or #f"));
    assert!(fails(&mut it, "(play hi :pos [1 2])").message.contains(":pos must be three numbers"));
    assert!(fails(&mut it, "(play hi :blend 2.5)").message.contains(":blend must be a whole number"));
    assert!(calls.borrow().iter().all(|(m, _)| m == "rig.describe"), "none of these reached the engine");
    run(&mut it, "(sheet hi :gif #t :out \"scripts/out/x\" :rig \"mannequin_stocky\")");
    run(&mut it, "(sheet smash :out \"scripts/out/x\")");
    run(&mut it, "(solve smash :clip_out \"assets/animator/clips/x.clip.json\")");
}

/// anim.clip.save builds a GIF with every sheet unless told not to: save tells it not to, unless asked.
#[test]
fn save_builds_a_gif_only_when_asked() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    let r = json_of(&run(&mut it, "(save hi :sheet #t)"));
    assert_eq!(sent(&calls, "anim.clip.save")[0].get("gif"), Some(&Json::Bool(false)));
    assert!(r.get("sheet").is_some() && r.get("gif").is_none(), "{}", r.write());
    let r = json_of(&run(&mut it, "(save hi :sheet #t :gif #t)"));
    assert_eq!(sent(&calls, "anim.clip.save")[1].get("gif"), Some(&Json::Bool(true)));
    assert!(r.get("gif").map(Json::write).unwrap_or_default().contains("hi.gif"), "{}", r.write());
    assert!(fails(&mut it, "(save hi :gif #t)").message.contains(":gif would do nothing"));
    run(&mut it, "(save hi)");
    assert_eq!(sent(&calls, "anim.clip.save")[2].get("gif"), None, "without a sheet nothing is said about a GIF");
}

/// animator.describe answers a misspelt move name with a default sword move; describe checks the name first.
#[test]
fn describe_refuses_a_move_name_the_engine_does_not_have() {
    let (mut it, calls) = engine();
    let e = fails(&mut it, r#"(describe "gs_overhed_smash")"#);
    assert!(e.message.contains("gs_overhed_smash") && e.message.contains("cannot be read"), "{}", e.message);
    assert!(sent(&calls, "animator.describe").is_empty());
    assert!(fails(&mut it, r#"(describe (move-file "gs_overhed_smash"))"#).message.contains("cannot be read"));
    run(&mut it, r#"(describe "gs_overhead_smash")"#);
    assert_eq!(sent(&calls, "animator.describe").len(), 1);
}

/// define refuses a built-in word, but only after the whole definition was built: the name is tested first.
#[test]
fn a_clip_or_move_cannot_be_named_after_a_word_of_goal() {
    let (mut it, calls) = engine();
    for src in [
        "(defmove lunge () (weapon :kind \"sword\") (strike 5))",
        "(defmove strike () (weapon :kind \"sword\") (strike 5))",
        "(defclip recover () (beat 0))",
        "(defclip stop () (beat 0))",
        "(defclip hold () (beat 0 (target hnad.R :pos [0 0 0])))",
    ] {
        let e = fails(&mut it, src);
        assert!(e.message.contains("is a word of GOAL"), "{src}: {}", e.message);
        assert!(e.hint.unwrap_or_default().contains("my_"), "{src}");
    }
    assert!(calls.borrow().is_empty(), "the name is refused before anything is built");
    assert_eq!(show(&mut it, "(-> (defclip my_stop () (beat 0)) defined)"), r#""my_stop""#);
    run(&mut it, "(defclip my_stop () (beat 0) (after 5))");
    assert_eq!(show(&mut it, "(-> (stop) stopped)"), "#t", "the word itself is untouched");
}

/// Two beats may share a name: the goals written on one of them are the goals of both, and the summary says so.
#[test]
fn two_beats_of_one_name_share_the_goals_written_on_one_of_them() {
    let (mut it, _) = engine();
    let mv = |beats: &str| format!("(defmove m (:body \"mannequin_h180\") (weapon :kind \"greatsword\" :mass_kg 30 :len_m 1.6) (windup 20) {beats} (recover 30))");
    for beats in ["(strike 5) (strike 4 :weapon_tip [0 0.1 1.5])", "(strike 5 :weapon_tip [0 0.1 1.5]) (strike 4)"] {
        let s = show(&mut it, &mv(beats));
        assert!(s.contains("the beats named strike share one set of goals"), "{beats}: {s}");
        let targets = spec_of(&it, "m").get("targets").map(Json::write).unwrap_or_default();
        assert!(targets.contains(r#""beat":"strike""#) && targets.matches("beat").count() == 1, "{targets}");
    }
    let e = fails(&mut it, &mv("(strike 5 :weapon_tip [0 0.1 1.5]) (strike 4 :weapon_tip [0 0.2 1.5])"));
    assert!(e.message.contains("goals are given to two beats named strike"), "{}", e.message);
    assert!(e.hint.unwrap_or_default().contains("strike2"));
}

/// With no engine every rig question would cost the connect timeout: it is asked once per definition.
#[test]
fn a_missing_engine_is_found_out_once_per_definition() {
    let (mut it, calls) = common::engine_with(|_, _| Err(ea_goal::HostError::new(ea_goal::HostErrorKind::NoServer, "nothing is listening on the port")));
    let s = show(&mut it, r#"(defclip a () (beat 0
        (target hand.R :dir [0 -1 0] :reach 0.9 :space "rig:upperarm.R")
        (target head :bend 3)
        (target foot.L :pos [0.1 0 0.2] :space "socket:grip.L")))"#);
    assert!(s.contains("no engine is connected"), "{s}");
    assert_eq!(sent(&calls, "rig.describe").len(), 1);
    run(&mut it, "(defclip b () (beat 0 (target head :bend 3) (target chest :twist 4)))");
    assert_eq!(sent(&calls, "rig.describe").len(), 2, "the next definition asks again");
}

/// A clip whose RIG file is missing is not a missing clip; a write that failed is not recorded; the hint
/// names the word that was used.
#[test]
fn save_tells_a_missing_rig_from_a_missing_clip_and_records_only_what_it_wrote() {
    let (mut it, calls) = common::engine_with(|method, params| {
        let named = |key: &str, want: &str| params.get(key) == Some(&Json::Str(String::from(want)));
        if method == "anim.check" && named("clip", "lost") {
            return Err(ea_goal::HostError::engine(-32602, "D:\\Engine\\WorldPlannerGoal\\assets/rigs/ghost.rig.json: The system cannot find the file specified. (os error 2)", ""));
        }
        if method == "anim.clip.save" && named("name", "broken") {
            return Err(ea_goal::HostError::engine(-32602, "beats: beat 0: no pose named nowhere", ""));
        }
        common::standard_reply(method, params)
    });
    run(&mut it, "(defclip lost () (beat 0)) (defclip broken () (beat 0)) (defclip walk () (beat 0))");
    let e = fails(&mut it, "(save lost)");
    assert!(e.message.contains("lost.beats.json already exists"), "{}", e.message);
    fails(&mut it, "(save broken)");
    assert_eq!(show(&mut it, "*saved*"), "[]", "a write that failed is not recorded");
    let e = fails(&mut it, "(play walk)");
    assert!(e.hint.unwrap_or_default().contains("(play walk :overwrite #t)"));
    assert!(sent(&calls, "anim.play").is_empty());
}

/// (stop) forgets the live clips before it asks the engine, which may be gone (and then has no players).
#[test]
fn stop_forgets_the_live_clips_even_when_the_engine_is_gone() {
    let down = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = down.clone();
    let (mut it, _) = common::engine_with(move |method, params| {
        if flag.get() {
            return Err(ea_goal::HostError::new(ea_goal::HostErrorKind::NoServer, "nothing is listening on the port"));
        }
        common::standard_reply(method, params)
    });
    run(&mut it, HI);
    run(&mut it, "(play hi)");
    assert_eq!(show(&mut it, "*live*"), r#"{:hi "anim"}"#);
    down.set(true);
    fails(&mut it, "(stop)");
    assert_eq!(show(&mut it, "*live*"), "{}");
}

/// Small messages: a clip's beat inside a move points to move-beat; :secondary takes what the engine reads;
/// a value known by its place is named by its place; the strike note does not guess the core.
#[test]
fn small_messages_say_what_is_meant() {
    let (mut it, _) = engine();
    let e = fails(&mut it, "(defmove m () (weapon :kind \"sword\") (let ((nm \"strike\")) (beat nm 5)))");
    assert!(e.message.contains("is a move") && e.hint.unwrap_or_default().contains("move-beat"), "{}", e.message);
    for v in ["#t", "#f", "\"auto\"", "\"on\"", "\"off\""] {
        run(&mut it, &format!("(defclip a (:secondary {v}) (beat 0))"));
    }
    assert_eq!(beats_of(&it, "a").get("secondary"), Some(&Json::Str(String::from("off"))));
    let e = fails(&mut it, "(defclip a (:secondary \"maybe\") (beat 0))");
    assert!(e.message.contains("#t, #f, \"auto\", \"on\" or \"off\""), "{}", e.message);
    let e = fails(&mut it, "(defmove m () (weapon :kind \"sword\") (strike 2.5))");
    assert!(e.message.contains("the frame count") && !e.message.contains(":frames"), "{}", e.message);
    let e = fails(&mut it, "(defclip a () (beat [0]))");
    assert!(e.message.contains("the frame t") && !e.message.contains(":t "), "{}", e.message);
    let e = fails(&mut it, "(defclip a () (beat 0) (mark door [0 1]))");
    assert!(e.message.contains("the position") && !e.message.contains(":position"), "{}", e.message);
    let s = show(&mut it, "(defmove m (:core \"kinematic\") (weapon :kind \"sword\") (windup 10) (recover 10))");
    assert!(s.contains("no strike beat") && !s.contains("physics core"), "{s}");
    let s = show(&mut it, "(defmove m () (weapon :kind \"sword\") (windup 10) (recover 10))");
    assert!(s.contains("physics core"), "{s}");
}

/// play says so when an option could not do what it says.
#[test]
fn play_says_when_an_option_could_not_take_effect() {
    let (mut it, _) = common::engine_with_players();
    run(&mut it, HI);
    let r = json_of(&run(&mut it, r#"(play hi :rig "mannequin_stocky")"#));
    assert!(r.get("note").map(Json::write).unwrap_or_default().contains("the clip's own rig"), "{}", r.write());
    let r = json_of(&run(&mut it, r#"(play "walk" :pos [1 0 2])"#));
    assert!(r.get("note").map(Json::write).unwrap_or_default().contains("already there"), "{}", r.write());
    let r = json_of(&run(&mut it, r#"(play "walk" :blend 4)"#));
    assert!(r.get("note").is_none(), "{}", r.write());
}

/// A step-limit error runs no `finally`. The definition that was open is closed all the same, so a stray
/// (target ...) or (strike ...) typed next is an error and not a silent write into the dead definition.
#[test]
fn a_limit_error_inside_a_definition_leaves_nothing_open() {
    let (mut it, _calls) = engine();
    it.set_step_budget(2_000_000);
    let e = fails(&mut it, "(defclip stuck () (beat 0 (target hand.R :pos [0 1 0]) (while #t 1)))");
    assert_eq!(e.kind_word(), "limit", "{e}");
    let e = fails(&mut it, "(target hand.R :pos [0 1 0])");
    assert_ne!(e.kind_word(), "limit", "{e}");
    let e = fails(&mut it, "(defmove stuck2 (:body \"mannequin_h180\") (windup 22) (while #t 1))");
    assert_eq!(e.kind_word(), "limit", "{e}");
    let e = fails(&mut it, "(strike 5)");
    assert_ne!(e.kind_word(), "limit", "{e}");
    // and the next definition is a fresh one
    let s = show(&mut it, HI);
    assert!(s.contains("hi"), "{s}");
    assert_eq!(beats_of(&it, "hi").get("beats").and_then(|b| b.as_arr()).map(|b| b.len()), Some(2));
}

const MAKER: &str = r#"
  (defstate maker (thing)
    :code (behavior () (defclip made () (beat 0 (target hand.R :pos [0 1 0]) (while #t 1)))))
  (process-spawn maker)"#;

/// The same for a process: one that is stopped by its step allowance in the middle of a definition leaves
/// nothing open for the next form. First in the engine's own frames, then with the frames run from the prompt.
#[test]
fn a_process_stopped_inside_a_definition_leaves_nothing_open() {
    let (mut it, _calls) = engine();
    it.set_host_ticks(true);
    run(&mut it, MAKER);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("[limit]"), "{}", report.errors[0]);
    let e = fails(&mut it, "(target hand.R :pos [0 1 0])");
    assert_ne!(e.kind_word(), "limit", "{e}");
    assert!(show(&mut it, HI).contains("hi"));

    let (mut it, _calls) = engine();
    run(&mut it, MAKER);
    // the form that runs the frame goes on after the process was stopped, and is not stopped itself
    assert_eq!(show(&mut it, "(begin (tick) (+ 1 2))"), "3");
    assert!(show(&mut it, "(process-errors)").contains("[limit]"));
    let e = fails(&mut it, "(target hand.R :pos [0 1 0])");
    assert_ne!(e.kind_word(), "limit", "{e}");
    assert!(fails(&mut it, "(after 5)").message.contains("no clip being defined"));
    assert!(show(&mut it, HI).contains("hi"));
}

/// Tidying up after such a process disturbs nothing of the form that was running the frames: its own
/// step count, and a definition of its own that it finishes afterwards.
#[test]
fn tidying_up_after_a_stopped_process_leaves_the_running_form_alone() {
    let (mut it, _calls) = engine();
    run(&mut it, MAKER);
    // a macro's expander is run by the interpreter from inside itself, the deepest place a (tick) can
    // come from: the count of that nesting must come back as it was
    run(&mut it, "(defmacro frame-now () (tick) 7)");
    assert_eq!(show(&mut it, "(+ (frame-now) 1)"), "8");
    assert!(show(&mut it, "(process-errors)").contains("[limit]"));
    for _ in 0..3 {
        assert_eq!(show(&mut it, "(when #t (frame-now))"), "7");
    }
    // the same through the host's own way of calling a function
    run(&mut it, "(process-spawn maker) (defun poke () (tick) 5)");
    let poke = it.global_value("poke").expect("poke is defined");
    assert_eq!(format!("{}", it.call(&poke, &[]).expect("poke runs")), "5");
    assert!(show(&mut it, "(process-errors)").contains("[limit]"));
    assert_eq!(show(&mut it, "(when #t (frame-now))"), "7");

    // a definition the running form has open itself is closed with it: the form fails, and says why.
    // (Frames cannot be run inside a definition, so the handler that runs out of steps is an :event.)
    run(&mut it, r#"
      (defstate hogger (thing)
        :event (behavior (from argc message block) (while #t 1))
        :code (behavior () (loop (suspend))))
      (define ph (process-spawn hogger))
      (tick)"#);
    let e = fails(&mut it, r#"(defclip mine () (beat 0 :pose "idle") (try (send-event ph 'now) (catch e nil)) (after 5))"#);
    assert!(e.message.contains("no clip being defined"), "{e}");
    assert!(show(&mut it, "(process-errors)").contains("[limit]"));
    assert!(show(&mut it, HI).contains("hi"));

    // frames cannot be run from inside a definition at all: every process would write into it
    run(&mut it, "(defstate quiet (thing) :code (behavior () (loop (suspend)))) (process-spawn quiet)");
    let e = fails(&mut it, r#"(defclip mine () (beat 0 :pose "idle") (tick) (after 5))"#);
    assert!(e.message.contains("tick: inside defclip mine"), "{e}");
    assert_eq!(show(&mut it, "(list %building (process-errors) (length (processes)))"), "(nil [] 1)");
    // the frames run again afterwards. What failed between two frames (the :event above) is in the report
    // of the next frame, once
    assert!(show(&mut it, "(-> (tick) errors)").contains("hogger"));
    assert_eq!(show(&mut it, "(-> (tick 3) errors)"), "[]");
    assert!(show(&mut it, HI).contains("hi"));
}

/// The swap spawns the character again where, and on the rig, it was first spawned: a later play on the same
/// player (which the engine switches without reading :pos or :rig) must not lose them, and cannot change them.
#[test]
fn the_waiting_swap_keeps_the_place_the_character_was_spawned_at() {
    let (mut it, calls) = common::engine_with_players();
    it.set_host_ticks(true);
    run(&mut it, r#"(play "wave" :name "second" :pos [26.0 2.0 34.0] :rig "mannequin_stocky") (play "idle" :name "second")"#);
    for _ in 0..61 {
        assert!(it.tick().errors.is_empty());
    }
    let plays = |calls: &Calls, who: &str| -> Vec<Json> {
        sent(calls, "anim.play").into_iter().filter(|p| p.get("name") == Some(&Json::Str(String::from(who))) && p.get("stop").is_none()).collect()
    };
    let second = plays(&calls, "second");
    assert_eq!(second.len(), 3, "the spawn, the switch, the swap's spawn");
    let last = &second[2];
    assert_eq!(last.get("clip").map(Json::write).unwrap_or_default(), "\"idle\"", "the clip wanted now");
    let pos = last.get("pos").map(Json::write).unwrap_or_default();
    assert!(pos.contains("26") && pos.contains("34"), "at the place of the first spawn, got {pos:?}");
    assert_eq!(last.get("rig").map(Json::write).unwrap_or_default(), "\"mannequin_stocky\"", "on the rig of the first spawn");

    // a later play that names another place does not move the character either: the engine ignored it
    // (the :note says so), and the swap must not act on it behind the engine's back
    run(&mut it, r#"(play "wave" :name "third") (play "idle" :name "third" :pos [1.0 2.0 3.0])"#);
    for _ in 0..61 {
        assert!(it.tick().errors.is_empty());
    }
    let third = plays(&calls, "third");
    assert_eq!(third.len(), 3, "the spawn, the switch, the swap's spawn");
    assert!(third[2].get("pos").is_none(), "the swap keeps the first place (the default one): {}", third[2].write());
    assert_eq!(third[2].get("clip").map(Json::write).unwrap_or_default(), "\"idle\"");
}

/// A definition is built in one go. A (suspend) in the middle of one would leave it open across frames, for
/// whatever runs next to write into, so it is an error at that place, and the definition is closed.
#[test]
fn a_definition_cannot_wait_for_a_frame() {
    let (mut it, _calls) = engine();
    run(&mut it, r#"
      (defstate slow-clip (thing)
        :code (behavior () (defclip half () (beat 0 :pose "idle") (suspend) (after 5))))
      (defstate slow-move (thing)
        :code (behavior () (defmove halfmove (:body "mannequin_h180") (windup 22) (suspend) (strike 5))))
      (defstate slow-pose (thing)
        :code (behavior () (pose (target hand.R :pos [0.3 1.5 -0.2]) (suspend))))
      (process-spawn slow-clip) (process-spawn slow-move) (process-spawn slow-pose)"#);
    let s = show(&mut it, "(begin (tick) (process-errors))");
    assert!(s.contains("(suspend) inside defclip half"), "{s}");
    assert!(s.contains("(suspend) inside defmove halfmove"), "{s}");
    assert!(s.contains("(suspend) inside pose"), "{s}");
    assert_eq!(show(&mut it, "(length (processes))"), "0");
    // nothing is left open, and nothing was defined
    assert!(fails(&mut it, "(after 5)").message.contains("no clip being defined"));
    assert!(fails(&mut it, "half").message.contains("half"));
    assert_eq!(show(&mut it, "%building"), "nil");

    // a process that defines a clip between its frames is the way to do it, and still works
    run(&mut it, r#"
      (define made 0)
      (defstate steady (thing)
        :code (behavior ()
                (dotimes (i 3)
                  (defclip step_by_step () (beat 0 :pose "idle") (after (+ 5 i)))
                  (set! made (+ made 1))
                  (suspend))))
      (process-spawn steady)
      (tick 4)"#);
    assert_eq!(show(&mut it, "(list made (process-errors))"), "(3 [])");
    // and a definition at the prompt is not disturbed by the guard
    assert!(show(&mut it, HI).contains("hi"));
    assert_eq!(show(&mut it, "%building"), "nil");
}

/// An engine that finds a rig's bones again by itself says so in the reply of a spawn (`rebind`). There is
/// nothing to work round then: play does not swap, outside the engine or inside it.
#[test]
fn an_engine_that_rebinds_is_not_swapped() {
    let fixed = || {
        common::engine_with(|method, params| {
            let spawn = method == "anim.play" && params.get("events").is_none() && params.get("stop").is_none();
            if spawn {
                let name = match params.get("name") {
                    Some(Json::Str(name)) => name.clone(),
                    _ => String::from("anim"),
                };
                return Ok(common::j(&format!(r#"{{"entity": 4294967311, "name": "{name}", "rig": "mannequin", "frames": 21, "loop": false, "fps": 30.0, "rebind": true}}"#)));
            }
            common::standard_reply(method, params)
        })
    };
    // from the goal program: one call, and no waiting for frames
    let (mut it, calls) = fixed();
    run(&mut it, HI);
    run(&mut it, "(play hi)");
    assert_eq!(sent(&calls, "anim.play").len(), 1);
    assert!(sent(&calls, "engine.status").is_empty());

    // inside the engine: no process is left waiting to swap
    let (mut it, calls) = fixed();
    it.set_host_ticks(true);
    run(&mut it, HI);
    run(&mut it, "(play hi)");
    assert_eq!(it.process_count(), 0);
    for _ in 0..70 {
        assert!(it.tick().errors.is_empty());
    }
    assert_eq!(sent(&calls, "anim.play").len(), 1, "the spawn, and nothing after it");
    assert_eq!(show(&mut it, "%swaps"), "{}");
    // the setting still reads as it was: it only matters against an engine without the fix
    assert_eq!(show(&mut it, "*swap-first*"), "#t");
}

/// Results are looked at both ways: play can render the picture sheet in the same call, so one form shows
/// the clip on the character in the engine and brings back the picture.
#[test]
fn play_can_bring_back_the_picture_sheet_as_well() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    // (the stand-in engine has the old first-character fault; its workaround is not what is looked at here)
    run(&mut it, "(set! *swap-first* #f)");
    let r = json_of(&run(&mut it, "(play hi :sheet #t)"));
    assert_eq!(r.get("playing").map(Json::write).unwrap_or_default(), "\"hi\"");
    assert!(r.get("sheet").map(Json::write).unwrap_or_default().contains("sheet.png"), "{}", r.write());
    assert!(r.get("gif").is_none(), "no GIF unless asked: {}", r.write());
    // the engine was asked to play, then for the sheet without a GIF; anim.play got no option it does not read
    let plays = sent(&calls, "anim.play");
    assert_eq!(plays.len(), 1);
    assert!(plays[0].get("sheet").is_none() && plays[0].get("gif").is_none(), "{}", plays[0].write());
    let sheets = sent(&calls, "anim.sheet");
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0].get("gif"), Some(&Json::Bool(false)));
    assert!(sheets[0].get("beats").is_some(), "the clip itself is sent: {}", sheets[0].write());

    // with a GIF, on the rig the play names, and for a clip file by name
    let r = json_of(&run(&mut it, r#"(play "walk" :name "npc" :rig "mannequin_stocky" :sheet #t :gif #t)"#));
    assert!(r.get("gif").map(Json::write).unwrap_or_default().contains(".gif"), "{}", r.write());
    let sheets = sent(&calls, "anim.sheet");
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets[1].get("gif"), Some(&Json::Bool(true)));
    assert_eq!(sheets[1].get("clip"), Some(&Json::Str(String::from("walk"))));
    assert_eq!(sheets[1].get("rig"), Some(&Json::Str(String::from("mannequin_stocky"))));

    // a GIF belongs to the sheet: alone it would do nothing, which is an error
    let e = fails(&mut it, "(play hi :gif #t)");
    assert!(e.message.contains(":gif would do nothing"), "{}", e.message);
    assert!(fails(&mut it, "(play hi :sheet 1)").message.contains(":sheet"));
    // and without :sheet nothing changes: no picture is rendered
    let before = sent(&calls, "anim.sheet").len();
    run(&mut it, "(play hi)");
    assert_eq!(sent(&calls, "anim.sheet").len(), before);
}

/// A pose is a set of targets, so freeing a hand does not put the arm back into the pose: the engine drops it to
/// the rig's rest position and the arm cuts there. A limb that is freed and never placed again gets a note.
#[test]
fn a_limb_that_is_freed_and_not_placed_again_is_noted() {
    let (mut it, _) = engine();
    let up = r#"(after 14 "up" (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R"))"#;
    // freed on the last beat: the wave everybody writes first
    let s = show(&mut it, &format!(r#"(defclip w (:units "leg") (beat 0 "rest" :pose "idle") {up} (after 16 "down" (free hand.R)))"#));
    assert!(s.contains("beat 'down' (t 30), hand.R: freed here and not placed again"), "{s}");
    assert!(s.contains("does not go back to the pose idle"), "{s}");
    assert!(s.contains(r#"(after 16 \"down\" :pose \"idle\")"#), "the note says what to write instead: {s}");
    // the same through the target word, and when the beats after it never name the hand
    let s = show(&mut it, &format!(r#"(defclip w (:units "leg") (beat 0 :pose "idle") {up} (after 16 "down" (target hand.R "off")))"#));
    assert!(s.contains("hand.R: freed here and not placed again"), "{s}");
    let s = show(&mut it, &format!(r#"(defclip w (:units "leg") (beat 0 :pose "idle") {up} (after 10 "drop" (free hand.R))
        (after 10 "nod" (target head :bend 10)) (after 10 "end" (target head :bend 0)))"#));
    assert!(s.contains("beat 'drop' (t 24), hand.R: freed here and not placed again"), "{s}");
    // a hand the clip itself placed, with no pose anywhere: the note names no pose
    let s = show(&mut it, r#"(defclip w () (beat 0 (target hand.L :pos [0.3 1.2 0.2])) (after 10 (free hand.L)))"#);
    assert!(s.contains("hand.L: freed here and not placed again: a freed limb does not go back to the pose, it drops"), "{s}");
    // a foot cuts in the same way, whether the clip or the pose placed it
    let s = show(&mut it, r#"(defclip w (:units "leg") (beat 0 :pose "idle") (after 10 "lift" (target foot.R :pos [-0.13 0.15 0.1] :plant #f)) (after 10 "let" (free foot.R)))"#);
    assert!(s.contains("beat 'let' (t 20), foot.R: freed here and not placed again"), "{s}");
    let s = show(&mut it, r#"(defclip w (:units "leg") (beat 0 :pose "idle") (after 10 "let" (free foot.R)))"#);
    assert!(s.contains("foot.R: freed here and not placed again") && s.contains("under the floor"), "{s}");

    // what keeps the arm's solver on: a pose beat after it, or a later beat that places the hand
    let s = show(&mut it, &format!(r#"(defclip w (:units "leg") (beat 0 :pose "idle") {up} (after 16 "down" (free hand.R)) (after 8 "settle" :pose "idle"))"#));
    assert!(!s.contains(":notes"), "{s}");
    let s = show(&mut it, &format!(r#"(defclip w (:units "leg") (beat 0 :pose "idle") {up} (after 10 "drop" (free hand.R))
        (after 10 "again" (target hand.R :dir [-0.3 0.5 0.4] :reach 0.8 :space "rig:upperarm.R")) (after 10 "end" :pose "idle"))"#));
    assert!(!s.contains("freed here"), "{s}");
    // a loop leads the hand back to beat 0
    let s = show(&mut it, &format!(r#"(defclip w (:units "leg" :loop #t :length 40) (beat 0 :pose "idle") {up} (after 14 "down" (free hand.R)))"#));
    assert!(!s.contains("freed here"), "{s}");
    // a part that is no limb goes back smoothly, and a hand that never had a target has nothing to lose
    let s = show(&mut it, r#"(defclip w (:units "leg") (beat 0 :pose "idle") (after 10 (target chest :bend 20) (target head :look "camera")) (after 10 (free chest) (target head :look "off")))"#);
    assert!(!s.contains("freed here"), "{s}");
    let s = show(&mut it, "(defclip w () (beat 0) (after 10 (free hand.R)))");
    assert!(!s.contains(":notes"), "{s}");
    // freed twice: the second one frees nothing
    let s = show(&mut it, &format!(r#"(defclip w (:units "leg") (beat 0 :pose "idle") {up} (after 10 "a" (free hand.R)) (after 10 "b" (free hand.R)) (after 10 "end" :pose "idle"))"#));
    assert!(!s.contains("freed here"), "{s}");
}

/// The notes of a definition come back with every report of that clip, so `(watch (defclip ...))` does not lose
/// them; a definition without notes clears the ones the clip had.
#[test]
fn the_notes_of_a_definition_come_back_with_every_report() {
    let (mut it, calls) = engine();
    run(&mut it, "(set! *swap-first* #f)");
    let bad = r#"(defclip w (:units "leg") (beat 0 :pose "idle")
        (after 14 "up" (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R")) (after 16 "down" (free hand.R)))"#;
    let s = show(&mut it, &format!("(watch {bad})"));
    assert!(s.contains(":sheet") && s.contains(":notes") && s.contains("freed here and not placed again"), "{s}");
    for word in ["(check w)", "(sheet w)", "(save w)", "(play w)", "(check w :rig \"mannequin_stocky\")"] {
        let r = json_of(&run(&mut it, word));
        let notes = r.get("notes").map(Json::write).unwrap_or_default();
        assert!(notes.contains("freed here and not placed again"), "{word}: {}", r.write());
    }
    // the engine is never sent the notes
    for method in ["anim.check", "anim.sheet", "anim.clip.save", "anim.play"] {
        for p in sent(&calls, method) {
            assert!(p.get("notes").is_none(), "{method}: {}", p.write());
        }
    }
    // a clip file by name has no definition here, so no notes of one
    assert!(json_of(&run(&mut it, r#"(check "walk")"#)).get("notes").is_none());
    // they are kept in *clip-notes*, a variable a session saves (a %name is not saved), under the clip's name
    assert!(show(&mut it, r#"(get *clip-notes* "w")"#).contains("freed here and not placed again"));
    assert!(it.take_changed().iter().any(|s| &*s.name() == "*clip-notes*"), "the definition marks *clip-notes* as changed, for the session");
    // the same clip, defined right: its notes are gone from every report
    let good = r#"(:units "leg") (beat 0 :pose "idle")
        (after 14 "up" (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R")) (after 16 "down" :pose "idle"))"#;
    run(&mut it, &format!("(defclip w {good}"));
    for word in ["(check w)", "(sheet w)", "(save w)", "(play w)"] {
        let r = json_of(&run(&mut it, word));
        assert!(r.get("notes").is_none(), "{word}: {}", r.write());
    }
    assert_eq!(show(&mut it, "*clip-notes*"), "{}");
    // a clip without notes leaves *clip-notes* alone, so it adds nothing to a session
    it.take_changed();
    run(&mut it, &format!("(defclip w2 {good}"));
    let changed: Vec<String> = it.take_changed().iter().map(|s| s.name().to_string()).collect();
    assert!(changed.iter().any(|n| n == "w2") && !changed.iter().any(|n| n == "*clip-notes*"), "{changed:?}");
}

/// `*clip-notes*` is open to the user and is read back from a session file, which may have been edited by hand.
/// Whatever stands in it, a report still comes back, and the next definition puts the variable right.
#[test]
fn a_spoiled_clip_notes_variable_does_not_break_a_report() {
    let (mut it, _calls) = engine();
    let bad = r#"(defclip w (:units "leg") (beat 0 :pose "idle")
        (after 14 "up" (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R")) (after 16 "down" (free hand.R)))"#;
    run(&mut it, bad);
    for (spoiled, want) in [("5", None), (r#"{"w" "one text, not a list"}"#, None), (r#"{"w" 7}"#, None), (r#"{"w" ["kept" 7 nil]}"#, Some(r#"["kept"]"#))] {
        run(&mut it, &format!("(set! *clip-notes* '{spoiled})"));
        let r = json_of(&run(&mut it, "(check w)"));
        assert_eq!(r.get("notes").map(Json::write).as_deref(), want, "*clip-notes* = {spoiled}: {}", r.write());
    }
    run(&mut it, "(set! *clip-notes* 5)");
    let s = show(&mut it, bad);
    assert!(s.contains("freed here and not placed again"), "{s}");
    assert!(show(&mut it, r#"(get *clip-notes* "w")"#).contains("freed here and not placed again"));
    assert!(json_of(&run(&mut it, "(check w)")).get("notes").is_some());
}

/// The engine's hint for hips and legs that never move names a breathe layer, a look_at and secondary, and none of
/// them moves the hips and legs. GOAL adds what does: a weight shift.
#[test]
fn hips_and_legs_that_never_move_get_the_weight_shift_note() {
    let report = |fails: &'static str| {
        common::engine_with(move |method, params| {
            if method == "anim.check" {
                return Ok(common::j(&format!(
                    r#"{{"clip": "wave", "rig": "mannequin", "frames": 55, "fps": 30.0, "loop": false, "score": 80.0, "pass": false,
                        "fails": [{fails}], "hints": [], "numbers": {{"pop_deg": 23.9}}, "events": []}}"#
                )));
            }
            common::standard_reply(method, params)
        })
    };
    let (mut it, _) = report(r#""still pelvis thigh.L thigh.R shin.L shin.R foot.L foot.R""#);
    let r = json_of(&run(&mut it, r#"(check "wave")"#));
    let notes = r.get("notes").map(Json::write).unwrap_or_default();
    assert!(notes.contains("the hips and legs never move") && notes.contains("(target pelvis :offset [0.035 0 0] :drop 0.03 :lean -2)"), "{}", r.write());
    // the engine's own words are left as they are
    assert!(r.get("fails").map(Json::write).unwrap_or_default().contains("still pelvis thigh.L"), "{}", r.write());
    // the pelvis alone (a shift without a lean leaves it still), and a clip made here
    let (mut it, _) = report(r#""still pelvis""#);
    let s = show(&mut it, r#"(check (defclip w (:units "leg") (beat 0 :pose "idle") (after 10 :pose "idle")))"#);
    assert!(s.contains("the hips and legs never move"), "{s}");
    // other parts standing still, and other fails, get no such note
    let (mut it, _) = report(r#""still head", "pop upperarm.R 42 deg at frame 54""#);
    assert!(json_of(&run(&mut it, r#"(check "wave")"#)).get("notes").is_none());
}

/// Each kind of fail the real engine was seen to give gets its cure, in GOAL's own words, once.
#[test]
fn the_fails_of_a_check_get_their_cures() {
    let report = |fails: &'static str| {
        common::engine_with(move |method, params| {
            if method == "anim.check" {
                return Ok(j(&format!(r#"{{"pass": false, "score": 60.0, "fails": {fails}, "hints": [], "frames": 40, "numbers": {{}}}}"#)));
            }
            common::standard_reply(method, params)
        })
    };
    let clip = r#"(defclip c (:units "leg") (beat 0 :pose "idle") (after 12 (target hand.R :dir [0 0 1] :reach 0.9 :space "rig:upperarm.R")) (after 12 :pose "idle"))"#;
    for (fails, needles) in [
        (r#"["pop foot.R 36 deg at frame 24", "pop shin.R 33 deg at frame 25"]"#, vec!["needs ten frames or more", "(planted foot.L)"]),
        (r#"["speed upperarm.R 86 deg/frame"]"#, vec!["more than 60 degrees", "ease it linear", "(torso 30)"]),
        (r#"["socket hand.L 9.3 cm"]"#, vec![":grip [0.16 -0.12 -0.16]", "(sweep ...)"]),
        (r#"["limit upperarm.L 38 deg"]"#, vec!["past its joint limit", "(torso -40)"]),
        (r#"["floor foot.L 3.3 cm"]"#, vec!["under the floor", "(planted foot.L)", ":pos [x 0 z]"]),
        (r#"["balance 10 frames"]"#, vec!["off its balance", ":off-balance #t", "under 16 frames"]),
    ] {
        let (mut it, _) = report(fails);
        run(&mut it, clip);
        let r = json_of(&run(&mut it, "(check c)"));
        let notes = r.get("notes").and_then(|n| n.as_arr()).unwrap_or_else(|| panic!("{fails}: no notes in {}", r.write()));
        assert_eq!(notes.len(), 1, "one note for one kind of fail: {}", r.write());
        for needle in needles {
            assert!(notes[0].as_str().unwrap_or_default().contains(needle), "{fails}: {needle} is not in {}", notes[0].write());
        }
    }
    // a fail GOAL has nothing to add to gets no note, and a pop on an arm is not a foot's
    for fails in [r#"["seam 12.0 deg"]"#, r#"["pop upperarm.R 24 deg at frame 1"]"#, r#"["limit foot.R 25 deg"]"#] {
        let (mut it, _) = report(fails);
        run(&mut it, clip);
        assert!(json_of(&run(&mut it, "(check c)")).get("notes").is_none(), "{fails}");
    }
    // several kinds at once: one note each, in a fixed order
    let (mut it, _) = report(r#"["balance 8 frames", "pop foot.L 30 deg at frame 9", "pop foot.R 31 deg at frame 9", "still pelvis thigh.L"]"#);
    run(&mut it, clip);
    let r = json_of(&run(&mut it, "(check c)"));
    assert_eq!(r.get("notes").and_then(|n| n.as_arr()).map(|n| n.len()), Some(3), "{}", r.write());
}

/// (timeline clip) is the beats of a clip as frames and seconds, with the events they fire.
#[test]
fn timeline_shows_when_things_happen() {
    let (mut it, calls) = engine();
    run(&mut it, r#"(defaction cut (:class "medium") (archetype "slash"))"#);
    let before = calls.borrow().len();
    let rows = json_of(&run(&mut it, "(timeline cut)"));
    assert_eq!(calls.borrow().len(), before, "it asks the engine nothing");
    let rows = rows.as_arr().expect("rows");
    assert_eq!(rows[0].write(), r#"{"frame":0,"s":0.0,"beat":"ready"}"#);
    let hit = rows.iter().find(|r| r.get("beat").and_then(|b| b.as_str()) == Some("hit_on")).expect("the hit_on row");
    assert_eq!(hit.get("events").map(Json::write).as_deref(), Some(r#"["hit_on"]"#));
    assert_eq!(hit.get("s").and_then(|s| s.as_f64()), Some(0.467), "frame 14 at 30 a second: {}", hit.write());
    run(&mut it, r#"(defaction slow (:class "heavy") (archetype "slash"))"#);
    assert!(show(&mut it, "(timeline slow)").contains(":hold 6"));
    let e = fails(&mut it, r#"(timeline "walk")"#);
    assert!(e.message.contains("made by defclip or defaction"), "{}", e.message);
}
