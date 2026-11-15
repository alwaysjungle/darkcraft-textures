//! The words for the engine's lessons, the Crucible and the joint-mods, against the stand-in engine: what they
//! send, what they give back, and how they say what is wrong.
mod common;
use common::*;
use ea_goal::Json;

fn show(it: &mut ea_goal::Interp, src: &str) -> String {
    json_of(&run(it, src)).write()
}

fn sent(calls: &Calls, method: &str) -> Vec<Json> {
    calls.borrow().iter().filter(|(m, _)| m == method).map(|(_, p)| p.clone()).collect()
}

#[test]
fn the_lessons_can_be_listed_and_read() {
    let (mut it, calls) = engine();
    let all = json_of(&run(&mut it, "(lessons)"));
    assert_eq!(all.get("count"), Some(&Json::Int(3)));
    let text = all.write();
    assert!(text.contains("elbow-is-a-hinge") && text.contains("never backward"), "{text}");
    assert!(!text.contains("errors"), "no :errors key when every lesson file is sound: {text}");
    let hand = show(&mut it, r#"(lessons "hand")"#);
    assert!(hand.contains("a-resting-hand-is-curled") && !hand.contains("elbow"), "{hand}");
    // every call carries the reply size the bridge asks for (GOAL.md 2.1), as in tests/vocab.rs
    assert_eq!(sent(&calls, "anim.lesson.list")[1].write(), r#"{"class":"hand","limit":65536}"#);
    let one = show(&mut it, "(lesson 1)");
    assert!(one.contains(r#""rule":"hinge""#) && one.contains(r#""cure""#) && one.contains("L001_elbow_is_a_hinge.lisp"), "{one}");
    assert_eq!(show(&mut it, r#"(get (lesson "elbow-is-a-hinge") :id)"#), "1");
    assert!(fails(&mut it, "(lesson 99)").message.contains("no such lesson"));
    assert!(show(&mut it, "(lesson-rules)").contains("range"));
}

#[test]
fn a_lesson_is_written_with_deflesson() {
    let (mut it, calls) = engine();
    let r = show(&mut it, r#"(deflesson 21 no-chicken-wings "An elbow does not point up past the shoulder when the hand is low."
                               :class "anatomy" :rule "range" :on ["upperarm"] :with {:z [-60 150]}
                               :found {:in "crucible kungfu_reverse_punch" :saw "the elbow flew up"}
                               :cure "lower the elbow: move the hand's pole down")"#);
    assert!(r.contains(r#""lesson":21"#) && r.contains("L021_no_chicken_wings.lisp") && r.contains(r#""in-force":4"#), "{r}");
    let put = sent(&calls, "anim.lesson.put")[0].write();
    assert!(put.contains(r#""name":"no-chicken-wings""#) && put.contains(r#""rule":"range""#) && put.contains(r#""on":["upperarm"]"#) && put.contains(r#""z":[-60,150]"#), "{put}");
    // the engine refuses what it cannot act on, and its words reach the user
    let e = fails(&mut it, r#"(deflesson 22 wobble "A thing that must never happen at all." :class "anatomy" :rule "bendy" :cure "do not do it")"#);
    assert!(e.message.contains("not a lockout the engine knows") && e.message.contains("hinge"), "{}", e.message);
    let e = fails(&mut it, r#"(deflesson 22 wobble "A thing that must never happen at all." :klass "anatomy")"#);
    assert!(e.message.contains("klass"), "{}", e.message);
    let e = fails(&mut it, r#"(deflesson "x" wobble 5)"#);
    assert!(e.message.contains("number comes first"), "{}", e.message);
}

#[test]
fn the_crucible_runs_a_track_and_sums_up_the_harvest() {
    let (mut it, calls) = engine();
    let list = show(&mut it, "(crucible)");
    assert!(list.contains(r#""count":2"#) && list.contains("taichi_weight_shift") && list.contains(r#""seconds":8.0"#), "{list}");
    let r = json_of(&run(&mut it, r#"(crucible "kungfu_reverse_punch" :rig "kata_f" :sheet #t)"#));
    assert_eq!(sent(&calls, "anim.crucible.run")[0].write(), r#"{"track":"kungfu_reverse_punch","rig":"kata_f","sheet":true,"limit":65536}"#);
    assert_eq!(r.get("follow").map(Json::write).as_deref(), Some("92.4"));
    let text = r.write();
    assert!(text.contains(r#""caught":["lesson 13 a-living-body-is-never-still (1)"]"#), "{text}");
    assert!(text.contains(r#""uncovered":[]"#) && text.contains("foot.R frames 30-44"), "{text}");
    assert!(text.contains(r#""raw":{"score":61.0"#) && text.contains(r#""locked":{"pass":true,"score":96.0"#), "{text}");
    assert!(fails(&mut it, r#"(crucible "no_such_track")"#).message.contains("anim.crucible.list"));
    assert!(fails(&mut it, r#"(crucible "kungfu_reverse_punch" :speed 2)"#).message.contains("speed"));
    let h = show(&mut it, "(harvest)");
    assert!(h.contains(r#""gaps":1"#) && h.contains("a-living-body-is-never-still"), "{h}");
}

#[test]
fn a_joint_mod_is_set_changed_and_switched_off() {
    let (mut it, calls) = engine();
    let m = show(&mut it, r#"(joint-mod "fighter" "aim" :role "head" :mode "look-at" :target {:name "partner" :role "head"} :max 60)"#);
    assert!(m.contains(r#""mode":"look-at""#) && m.contains(r#""role":"head""#), "{m}");
    assert_eq!(sent(&calls, "anim.mod")[0].write(), r#"{"name":"fighter","id":"aim","role":"head","mode":"look-at","target":{"name":"partner","role":"head"},"max":60,"limit":65536}"#);
    run(&mut it, r#"(joint-mod 'fighter 'aim :role "head" :mode "look-at" :target [22 3.5 34])"#);
    assert!(sent(&calls, "anim.mod")[1].write().contains(r#""target":[22,3.5,34]"#));
    assert_eq!(show(&mut it, r#"(joint-mods "fighter")"#), "[]");
    assert!(show(&mut it, r#"(joint-mod-off "fighter" "aim")"#).contains(r#""off":true"#));
    assert!(fails(&mut it, r#"(joint-mod "nobody" "aim" :role "head")"#).message.contains("no figure named nobody"));
    assert!(fails(&mut it, r#"(joint-mod "fighter" "aim" :role "head" :mode "wiggle")"#).message.contains("look-at, reach, rotate, set, spin"));
    assert!(fails(&mut it, r#"(joint-mod "fighter" "aim" :bone "head")"#).message.contains("bone"));
}

#[test]
fn a_check_shows_what_the_lessons_did() {
    let (mut it, _) = engine_with(|method, params| {
        if method == "anim.check" {
            return Ok(j(r#"{"clip": "t", "rig": "mannequin", "frames": 30, "fps": 30.0, "loop": false, "score": 70.0, "pass": false, "fails": ["stop chest at frame 11"], "hints": ["chest stops dead at frame 11"],
                "numbers": {}, "events": [], "lessons": {"in_force": 19, "held": [{"lesson": 1, "name": "elbow-is-a-hinge", "bone": "forearm.L", "deg": 12.0, "frames": [3, 9]}],
                "broken": [{"lesson": 15, "name": "no-dead-stops", "fail": "stop chest at frame 11"}]}}"#));
        }
        standard_reply(method, params)
    });
    let r = show(&mut it, r#"(check "walk")"#);
    assert!(r.contains(r#""held":["lesson 1 elbow-is-a-hinge held forearm.L back 12.0 deg"]"#), "{r}");
    assert!(r.contains(r#""broken":["lesson 15 no-dead-stops: stop chest at frame 11"]"#), "{r}");
    // a clean check has no :lessons key at all
    let (mut it, _) = engine();
    assert!(!show(&mut it, r#"(check "walk")"#).contains("lessons"));
}

#[test]
fn the_new_words_explain_themselves() {
    let (mut it, _) = engine();
    for word in ["lessons", "lesson", "lesson-rules", "deflesson", "crucible", "harvest", "joint-mod", "joint-mod-off", "joint-mods"] {
        run(&mut it, &format!("(doc '{word})"));
        let text = it.take_output();
        assert!(text.contains(word) && text.len() > 60, "(doc '{word}) printed: {text}");
    }
    assert!(fails(&mut it, "(define lessons 5)").message.contains("cannot be redefined"));
}
