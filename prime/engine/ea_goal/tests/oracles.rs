//! Test 6 of the hand-over: the Lisp forms reproduce the engine's own example files, compared as parsed
//! JSON (key order never matters; number kinds do: `20` is not `20.0`).

mod common;

use common::{assert_same, engine, j, json_of, repo_file, run};
use ea_goal::Json;

const HI: &str = r#"
(defclip hi (:rig "mannequin" :units "leg")
  (beat 0 :pose "idle")
  (after 20 :ease "overshoot"
    (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R"))
  (layer breathe :amount 0.5))
"#;

const IDLE: &str = r#"
(defclip idle "idle: breathing and a slow weight shift from foot to foot, a loop"
  (:rig "mannequin" :fps 30 :loop #t :length 96 :feel "natural" :units "leg" :secondary "auto")
  (beat 0 "over_left" :pose "idle" :ease "sine"
    (target pelvis :offset [0.03 0 0] :lean -2.5 :twist 2)
    (target chest :lean 2 :twist -1.5)
    (target head :lean -1))
  (beat 48 "over_right" :ease "sine"
    (target pelvis :offset [-0.03 0 0.005] :lean 2.5 :twist -2)
    (target chest :lean -2 :twist 1.5)
    (target head :lean 1))
  (layer breathe :amount 0.6)
  (layer look_at :target "camera" :weight 0.35))
"#;

const WALK: &str = r#"
(defclip walk "walk cycle: contact, down, passing per side; the hips bob, twist and sway over the stance foot, the arms swing against the legs; a loop with root motion"
  (:rig "mannequin" :fps 30 :loop #t :length 32 :units "leg" :balance "dynamic"
   :feel {:preset "natural" :lift 0.09}
   :root-motion [0 0 1.22]
   :secondary "auto")
  (beat 0 "contactL"
    (target foot.L :pos [0.12 0 0.36] :plant #t)
    (target pelvis :drop 0.045 :twist -6 :lean 0 :offset [0 0 0])
    (target chest :twist 5)
    (target head :bend 3)
    (target hand.L :dir [0.12 -1 -0.32] :reach 0.97 :space "rig:upperarm.L")
    (target hand.R :dir [-0.1 -1 0.42] :reach 0.9 :space "rig:upperarm.R"))
  (beat 3 "toeoffR" (planted foot.R))
  (beat 5 "downL" (target pelvis :drop 0.075 :twist -4 :lean -2 :offset [0.02 0 0]))
  (beat 10 "passL"
    (target pelvis :drop 0.0 :twist 0 :lean -1 :offset [0.035 0 0])
    (target chest :twist 0)
    (target hand.L :dir [0.1 -1 0.04] :reach 0.96 :space "rig:upperarm.L")
    (target hand.R :dir [-0.1 -1 0.04] :reach 0.96 :space "rig:upperarm.R"))
  (beat 16 "contactR"
    (target foot.R :pos [-0.12 0 0.36] :plant #t)
    (target pelvis :drop 0.045 :twist 6 :lean 0 :offset [0 0 0])
    (target chest :twist -5)
    (target hand.L :dir [0.1 -1 0.42] :reach 0.9 :space "rig:upperarm.L")
    (target hand.R :dir [-0.12 -1 -0.32] :reach 0.97 :space "rig:upperarm.R"))
  (beat 19 "toeoffL" (planted foot.L))
  (beat 21 "downR" (target pelvis :drop 0.075 :twist 4 :lean 2 :offset [-0.02 0 0]))
  (beat 26 "passR"
    (target pelvis :drop 0.0 :twist 0 :lean 1 :offset [-0.035 0 0])
    (target chest :twist 0)
    (target hand.L :dir [0.1 -1 0.04] :reach 0.96 :space "rig:upperarm.L")
    (target hand.R :dir [-0.1 -1 0.04] :reach 0.96 :space "rig:upperarm.R"))
  (layer breathe :amount 0.3))
"#;

const GS_OVERHEAD_SMASH: &str = r#"
(defmove gs_overhead_smash (:body "mannequin_h180")
  (weapon :kind "greatsword" :mass_kg 30 :len_m 1.6)
  (windup 22)
  (hold 6    :weapon_tip [0.2 2.4 -0.3])
  (strike 5  :weapon_tip [0.0 0.1 1.5])
  (follow 10)
  (recover 32)
  (stance :feet "wide" :plant all)
  (style :exaggeration 1.2 :commitment 0.9))
"#;

const ENEMY_LUNGE: &str = r#"
(defmove enemy_lunge (:body "mannequin_h180" :body_params {:mass_kg 75})
  (weapon :kind "sword" :mass_kg 4 :len_m 1.0 :hands 1)
  (windup 16)
  (hold 5   :weapon_tip [-0.15 1.15 0.75] :weapon_dir [0.05 0.1 1.0])
  (strike 5 :weapon_tip [-0.05 1.25 1.75] :weapon_dir [0.03 -0.03 1.0] :foot_r [-0.12 0.0 0.62])
  (follow 8)
  (recover 24)
  (stance :feet "normal" :plant (all-but "strike"))
  (style :exaggeration 1.1 :commitment 1.0))
"#;

/// The beats object inside the `wpctl anim.clip.save '{...}'` example line of docs/AGENT_API.md.
fn agent_api_example() -> Json {
    let doc = repo_file("docs/AGENT_API.md");
    let line = doc.lines().find(|l| l.trim_start().starts_with("wpctl anim.clip.save '")).expect("the anim.clip.save example line is in docs/AGENT_API.md");
    let start = line.find('\'').expect("an opening quote") + 1;
    let end = line.rfind('\'').expect("a closing quote");
    j(&line[start..end])
}

fn global_json(it: &ea_goal::Interp, name: &str, key: &str) -> Json {
    let value = it.global_value(name).unwrap_or_else(|| panic!("{name} is not defined"));
    let json = json_of(&value);
    json.get(key).cloned().unwrap_or_else(|| panic!("{name} has no {key}: {}", json.write()))
}

/// The hand-over's `defclip hi` sketch gives exactly the beats object of the AGENT_API.md example.
#[test]
fn defclip_hi_equals_the_agent_api_example() {
    let (mut it, _) = engine();
    run(&mut it, HI);
    let example = agent_api_example();
    assert_same(&global_json(&it, "hi", "beats"), example.get("beats").expect("the example has beats"), true);
    assert_eq!(global_json(&it, "hi", "name"), Json::Str(String::from("hi")));
}

/// The idle clip written in Lisp is the engine's assets/anims/idle.beats.json.
#[test]
fn defclip_idle_equals_the_engine_file() {
    let (mut it, _) = engine();
    run(&mut it, IDLE);
    assert_same(&global_json(&it, "idle", "beats"), &j(&repo_file("assets/anims/idle.beats.json")), true);
}

/// The walk clip written in Lisp is the engine's assets/anims/walk.beats.json.
#[test]
fn defclip_walk_equals_the_engine_file() {
    let (mut it, _) = engine();
    run(&mut it, WALK);
    assert_same(&global_json(&it, "walk", "beats"), &j(&repo_file("assets/anims/walk.beats.json")), true);
}

/// The hand-over's `defmove gs_overhead_smash` sketch is the engine's move file.
#[test]
fn defmove_gs_overhead_smash_equals_the_engine_file() {
    let (mut it, _) = engine();
    run(&mut it, GS_OVERHEAD_SMASH);
    assert_same(&global_json(&it, "gs_overhead_smash", "spec"), &j(&repo_file("assets/animator/moves/gs_overhead_smash.move.json")), true);
}

/// The second move file, with a one-handed weapon, body params, two goals on a beat and all-but.
#[test]
fn defmove_enemy_lunge_equals_the_engine_file() {
    let (mut it, _) = engine();
    run(&mut it, ENEMY_LUNGE);
    assert_same(&global_json(&it, "enemy_lunge", "spec"), &j(&repo_file("assets/animator/moves/enemy_lunge.move.json")), true);
}

/// The oracles are also right with no engine connected: nothing is asked, the roles are simply not checked.
#[test]
fn the_oracles_build_with_no_engine_connected() {
    let mut it = ea_goal::Interp::new();
    let summary = json_of(&run(&mut it, HI));
    assert_eq!(summary.get("defined"), Some(&Json::Str(String::from("hi"))));
    let notes = summary.get("notes").expect("a note says the roles were not checked").write();
    assert!(notes.contains("not checked"), "{notes}");
    assert_same(&global_json(&it, "hi", "beats"), agent_api_example().get("beats").expect("beats"), true);
    run(&mut it, GS_OVERHEAD_SMASH);
    assert_same(&global_json(&it, "gs_overhead_smash", "spec"), &j(&repo_file("assets/animator/moves/gs_overhead_smash.move.json")), true);
}

/// What `(save hi :sheet #t)` puts on the wire is the documented request: name, the same beats object, sheet.
#[test]
fn saving_the_clip_sends_the_documented_request() {
    let (mut it, calls) = engine();
    run(&mut it, HI);
    run(&mut it, "(save hi :sheet #t)");
    let calls = calls.borrow();
    let (method, params) = calls.iter().rev().find(|(m, _)| m == "anim.clip.save").expect("anim.clip.save was called");
    assert_eq!(method, "anim.clip.save");
    let example = agent_api_example();
    assert_same(params.get("beats").expect("beats were sent"), example.get("beats").expect("beats"), false);
    assert_eq!(params.get("name"), Some(&Json::Str(String::from("hi"))));
    assert_eq!(params.get("sheet"), Some(&Json::Bool(true)));
}

/// The move reaches `animator.check` as the `spec` param, with every frame count an integer on the wire.
#[test]
fn checking_the_move_sends_the_spec_with_integer_frames() {
    let (mut it, calls) = engine();
    run(&mut it, GS_OVERHEAD_SMASH);
    run(&mut it, "(check gs_overhead_smash)");
    let calls = calls.borrow();
    let (_, params) = calls.iter().rev().find(|(m, _)| m == "animator.check").expect("animator.check was called");
    let spec = params.get("spec").expect("the spec was sent");
    assert_same(spec, &j(&repo_file("assets/animator/moves/gs_overhead_smash.move.json")), false);
    let Some(Json::Arr(beats)) = spec.get("beats") else { panic!("beats is an array") };
    for b in beats {
        assert!(matches!(b.get("frames"), Some(Json::Int(_))), "frames must be an integer on the wire: {}", b.write());
    }
}
