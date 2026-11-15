//! The KATA words (engine/ea_kata/KATA.md, sections 3 and 4) against the stand-in engine: what each word
//! sends, what it gives back, and how it says what is wrong and what to write instead.
mod common;
use common::*;
use ea_goal::Json;

fn show(it: &mut ea_goal::Interp, src: &str) -> String {
    json_of(&run(it, src)).write()
}

fn sent(calls: &Calls, method: &str) -> Vec<Json> {
    calls.borrow().iter().filter(|(m, _)| m == method).map(|(_, p)| p.clone()).collect()
}

/// The params of the newest call of a method, as text.
fn last(calls: &Calls, method: &str) -> String {
    match sent(calls, method).last() {
        Some(p) => p.write(),
        None => panic!("{method} was never called"),
    }
}

fn hint(e: &ea_goal::Error) -> String {
    e.hint.clone().unwrap_or_default()
}

/// An interpreter with the figure "hero" on the rig kata_m in the world, chosen as the current figure.
fn stage() -> (ea_goal::Interp, Calls) {
    let (mut it, calls) = engine();
    run(&mut it, r#"(figure "hero" :rig "kata_m" :at [21.5 2.0 32.5])"#);
    (it, calls)
}

#[test]
fn figure_puts_a_figure_in_the_world_and_chooses_it() {
    let (mut it, calls) = engine();
    assert_eq!(show(&mut it, "*figure*"), "null");
    let made = show(&mut it, r#"(figure "hero" :rig "kata_m" :at [21.5 2.0 32.5])"#);
    assert_eq!(made, r#"{"figure":"hero","rig":"kata_m","new":true,"at":[21.5,2.0,32.5]}"#);
    assert_eq!(sent(&calls, "anim.play")[0].write(), r#"{"name":"hero","clip":"idle","rig":"kata_m","pos":[21.5,2,32.5],"limit":65536}"#);
    assert_eq!(show(&mut it, "*figure*"), r#""hero""#);
    // (world x y z) is the same place; with no :at the engine chooses where
    run(&mut it, r#"(figure "second" :rig "kata_f" :at (world 24 2 30))"#);
    assert_eq!(last(&calls, "anim.play"), r#"{"name":"second","clip":"idle","rig":"kata_f","pos":[24,2,30],"limit":65536}"#);
    run(&mut it, r#"(figure "third" :rig "kata_f")"#);
    assert_eq!(last(&calls, "anim.play"), r#"{"name":"third","clip":"idle","rig":"kata_f","limit":65536}"#);
    // only choosing: the engine is asked whether the figure is there
    assert_eq!(show(&mut it, r#"(figure "fighter")"#), r#"{"figure":"fighter"}"#);
    assert_eq!(last(&calls, "anim.mod"), r#"{"name":"fighter","limit":65536}"#);
    assert_eq!(show(&mut it, "*figure*"), r#""fighter""#);
    assert_eq!(show(&mut it, r#"(figure "hero")"#), r#"{"figure":"hero","rig":"kata_m"}"#);
    assert_eq!(show(&mut it, "(figure)"), r#"{"figure":"hero","rig":"kata_m"}"#);
    // a misspelt name fails at once, and the current figure stays
    let e = fails(&mut it, r#"(figure "heroo")"#);
    assert!(e.message.contains("there is no figure named heroo"), "{}", e.message);
    assert!(hint(&e).contains(r#"(figure "heroo" :rig "kata_m""#), "{}", hint(&e));
    assert_eq!(show(&mut it, "*figure*"), r#""hero""#);
    let e = fails(&mut it, r#"(figure "x" :at [1 2 3])"#);
    assert!(e.message.contains("needs :rig"), "{}", e.message);
    let e = fails(&mut it, r#"(figure "x" :rig "kata_m" :at (pos 1 2 3))"#);
    assert!(e.message.contains("placed in the world") && hint(&e).contains("(world"), "{} / {}", e.message, hint(&e));
    let e = fails(&mut it, r#"(figure "x" :rigg "kata_m")"#);
    assert!(e.message.contains("rigg") && hint(&e).contains("rig"), "{} / {}", e.message, hint(&e));
}

#[test]
fn a_figure_that_is_already_there_is_only_chosen() {
    let (mut it, _) = engine_with_players();
    assert!(show(&mut it, r#"(figure "hero" :rig "kata_m")"#).contains(r#""new":true"#));
    let again = show(&mut it, r#"(figure "hero" :rig "kata_f" :at [1 2 3])"#);
    assert!(again.contains(r#""new":false"#) && again.contains("already in the world") && again.contains(r#"(stop \"hero\")"#), "{again}");
    assert_eq!(show(&mut it, "*figure*"), r#""hero""#);
}

#[test]
fn with_no_figure_chosen_every_word_says_how_to_choose_one() {
    let (mut it, calls) = engine();
    for form in [
        "(physics :on)",
        "(physics-state)",
        "(physics-reset)",
        "(push :chest [0 0 -40])",
        "(inpaint-target :r-hand (pos 120 80 40))",
        "(inpaint-lock :l-hand)",
        "(inpaint-release)",
        "(inpaint-targets)",
        "(physics-grad)",
        "(auto-tune)",
        "(muscles)",
        "(muscles-save)",
        "(muscles-load)",
        "(hand-intent :left :form 'fist)",
        "(hand-state :left)",
        "(steer-phase :pace 0.7)",
        "(phase-state)",
        "(skel)",
        "(skel-fit)",
        "(mano :left)",
        "(figure)",
        "(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand)",
    ] {
        let e = fails(&mut it, form);
        assert!(e.message.contains("no figure is chosen") && e.message.contains(r#"(figure "name" :rig "kata_m")"#), "{form}: {}", e.message);
    }
    assert!(calls.borrow().is_empty(), "nothing is sent while nobody is chosen: {:?}", calls.borrow().iter().map(|c| c.0.clone()).collect::<Vec<_>>());
}

#[test]
fn a_string_in_the_first_place_names_the_figure() {
    let (mut it, calls) = stage();
    run(&mut it, "(physics :on)");
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"hero","on":true,"limit":65536}"#);
    run(&mut it, r#"(physics "fighter" :on)"#);
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"fighter","on":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "*figure*"), r#""hero""#, "naming a figure for one word does not choose it");
    // the engine's own words reach the user when the figure is not there
    assert!(fails(&mut it, r#"(physics "nobody" :on)"#).message.contains("no figure named nobody"));
    // a bone written as a string in the first place would be taken for a figure: it is refused, with the fix
    let before = sent(&calls, "anim.phys").len() + sent(&calls, "anim.inpaint").len();
    let e = fails(&mut it, r#"(inpaint-target "hand.R" (pos 120 80 40))"#);
    assert!(e.message.contains("is the figure's name") && e.message.contains("is a bone"), "{}", e.message);
    assert!(hint(&e).contains(":r-hand"), "{}", hint(&e));
    assert!(fails(&mut it, r#"(physics "r-hand" :on)"#).message.contains("is a bone"));
    assert_eq!(sent(&calls, "anim.phys").len() + sent(&calls, "anim.inpaint").len(), before);
}

#[test]
fn a_bone_is_a_keyword_or_a_kit_role() {
    let (mut it, _) = engine();
    for (bone, role) in [
        (":r-hand", "hand.R"),
        (":hand-r", "hand.R"),
        (":right-hand", "hand.R"),
        (":l-hand", "hand.L"),
        (":left-hand", "hand.L"),
        (":r-foot", "foot.R"),
        (":l-foot", "foot.L"),
        (":pelvis", "pelvis"),
        (":chest", "chest"),
        (":head", "head"),
        (":spine", "spine"),
        (":neck", "neck"),
        (":r-shoulder", "upperarm.R"),
        (":l-shoulder", "upperarm.L"),
        (":r-elbow", "forearm.R"),
        (":l-elbow", "forearm.L"),
        (":r-wrist", "hand.R"),
        (":r-hip", "thigh.R"),
        (":l-hip", "thigh.L"),
        (":r-knee", "shin.R"),
        (":l-knee", "shin.L"),
        (":r-ankle", "foot.R"),
        (":l-ankle", "foot.L"),
        ("'r-knee", "shin.R"),
        ("\"hand.R\"", "hand.R"),
        ("\"r-hand\"", "hand.R"),
        ("\"digit.index.1.L\"", "digit.index.1.L"),
        ("'forearm.L", "forearm.L"),
        ("\"jaw\"", "jaw"),
    ] {
        assert_eq!(show(&mut it, &format!("(get (bone-of \"partner\" {bone}) :role)")), format!("\"{role}\""), "{bone}");
    }
    let e = fails(&mut it, r#"(bone-of "partner" :r-hnd)"#);
    assert!(e.message.contains("r-hnd is not a bone"), "{}", e.message);
    let h = hint(&e);
    assert!(h.contains("r-hand") && h.contains("pelvis") && h.contains("r-elbow") && h.contains("l-ankle") && h.contains("\"hand.R\""), "{h}");
    assert!(fails(&mut it, r#"(bone-of "partner" :jaw)"#).message.contains("jaw is not a bone"));
    assert!(fails(&mut it, r#"(bone-of "partner" 5)"#).message.contains("is not a bone"));
    assert!(fails(&mut it, r#"(bone-of "partner" "left hand")"#).message.contains("is not a bone"));
}

#[test]
fn a_place_says_its_unit() {
    let (mut it, _) = engine();
    assert_eq!(show(&mut it, "(pos 120 80 40)"), r#"{"space":"figure","unit":"cm","at":[120,80,40]}"#);
    assert_eq!(show(&mut it, "(world 22.0 3.0 33.0)"), r#"{"space":"world","unit":"m","at":[22.0,3.0,33.0]}"#);
    assert_eq!(show(&mut it, r#"(bone-of "partner" :head)"#), r#"{"name":"partner","role":"head"}"#);
    assert!(fails(&mut it, r#"(pos "a" 2 3)"#).message.contains("must be a number"));
    assert!(fails(&mut it, "(world 1 2 :up)").message.contains("must be a number"));
    assert!(fails(&mut it, "(pos 1 2)").message.contains("pos"));
}

#[test]
fn physics_goes_on_and_off_and_takes_settings() {
    let (mut it, calls) = stage();
    let on = json_of(&run(&mut it, "(physics :on)"));
    assert_eq!(on.get("on"), Some(&Json::Bool(true)));
    for key in ["mass_kg", "com", "com_vel", "support", "assist_n", "assist_pct", "track_deg", "fallen", "torque"] {
        assert!(on.get(key).is_some(), "the reply has :{key}: {}", on.write());
    }
    assert_eq!(show(&mut it, "(-> (physics-state) support left down)"), "true");
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"hero","limit":65536}"#);
    run(&mut it, r#"(physics "fighter" :on :assist 0.15 :friction 0.9 :gravity 9.81 :strength 1.0 :show #t)"#);
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"fighter","on":true,"assist":0.15,"friction":0.9,"gravity":9.81,"strength":1,"show":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(get (physics :off) :on)"), "false");
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"hero","on":false,"limit":65536}"#);
    // a setting alone changes that setting and nothing else
    run(&mut it, "(physics :assist 0.3 :substeps 4)");
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"hero","assist":0.3,"substeps":4,"limit":65536}"#);
    run(&mut it, "(physics :on #t)");
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"hero","on":true,"limit":65536}"#);
    let count = sent(&calls, "anim.phys").len();
    let e = fails(&mut it, "(physics :on :asist 0.2)");
    assert!(e.message.contains("there is no option :asist") && hint(&e).contains("assist"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(physics :assist 2)").message.contains("between 0 and 1"));
    assert!(fails(&mut it, "(physics :show 1)").message.contains("#t or #f"));
    assert!(fails(&mut it, "(physics :substeps 2.5)").message.contains("whole number"));
    assert!(fails(&mut it, "(physics :gravity \"low\")").message.contains("must be a number"));
    assert!(fails(&mut it, "(physics :on :on #f)").message.contains("twice"));
    assert!(fails(&mut it, "(physics-state :now)").message.contains("takes nothing more"));
    assert_eq!(sent(&calls, "anim.phys").len(), count, "a refused command sends nothing");
}

#[test]
fn a_push_knocks_a_figure_over_and_a_reset_stands_it_up() {
    let (mut it, calls) = stage();
    let p = show(&mut it, "(push :chest [0 0 -40])");
    assert!(p.contains(r#""role":"chest""#) && p.contains(r#""impulse_world":[0.0,0.0,-40.0]"#), "{p}");
    assert_eq!(last(&calls, "anim.phys.push"), r#"{"name":"hero","role":"chest","impulse":[0,0,-40],"space":"figure","limit":65536}"#);
    assert_eq!(show(&mut it, "(get (physics-state) :fallen)"), "false");
    run(&mut it, r#"(push "fighter" :pelvis [250 0 0] :space :world)"#);
    assert_eq!(last(&calls, "anim.phys.push"), r#"{"name":"fighter","role":"pelvis","impulse":[250,0,0],"space":"world","limit":65536}"#);
    assert_eq!(show(&mut it, r#"(get (physics-state "fighter") :fallen)"#), "true");
    assert_eq!(show(&mut it, r#"(get (physics-reset "fighter") :fallen)"#), "false");
    assert_eq!(last(&calls, "anim.phys"), r#"{"name":"fighter","reset":true,"limit":65536}"#);
    let count = sent(&calls, "anim.phys.push").len();
    // a shove is three numbers in newton-seconds, not a place
    let e = fails(&mut it, "(push :chest (pos 0 0 -40))");
    assert!(e.message.contains("not a place") && hint(&e).contains("[0 0 -40]"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(push :chest [0 0])").message.contains("three numbers"));
    assert!(fails(&mut it, "(push :chest)").message.contains("give the bone, then the shove"));
    assert!(fails(&mut it, "(push :chst [0 0 -40])").message.contains("chst is not a bone"));
    assert!(fails(&mut it, "(push :chest [0 0 -40] :space :sideways)").message.contains("sideways"));
    assert!(fails(&mut it, "(push :chest [0 0 -40] :frame :world)").message.contains("there is no option :frame"));
    assert_eq!(sent(&calls, "anim.phys.push").len(), count);
}

#[test]
fn the_owners_inpaint_target_form_works_as_written() {
    let (mut it, calls) = stage();
    let t = json_of(&run(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :frame-window 15 :lead-bone :pelvis)"));
    assert_eq!(
        last(&calls, "anim.inpaint"),
        r#"{"name":"hero","role":"hand.R","place":{"space":"figure","unit":"cm","at":[120,80,40]},"window":15,"lead":"pelvis","limit":65536}"#
    );
    // the reply repeats the place in world metres: 120 80 40 cm from a figure that stands at 21.5 2.0 32.5
    assert_eq!(t.get("world").map(Json::write).as_deref(), Some("[22.7,2.8,32.9]"));
    assert_eq!(t.get("id").map(Json::write).as_deref(), Some(r#""hand.R""#));
    assert_eq!(t.get("window"), Some(&Json::Int(15)));
    assert_eq!(t.get("hold"), Some(&Json::Int(-1)));
    assert_eq!(t.get("state").map(Json::write).as_deref(), Some(r#""reaching""#));
    for key in ["role", "window_s", "lead", "error_cm", "reach", "note"] {
        assert!(t.get(key).is_some(), "the target has :{key}: {}", t.write());
    }
    assert_eq!(show(&mut it, "(-> (first (inpaint-targets)) reach needs_step)"), "true");
    // the second form of KATA.md: another figure, a touch and let go
    run(&mut it, r#"(inpaint-target "fighter" :l-foot (pos 30 0 60) :frame-window 40 :hold 0)"#);
    assert_eq!(
        last(&calls, "anim.inpaint"),
        r#"{"name":"fighter","role":"foot.L","place":{"space":"figure","unit":"cm","at":[30,0,60]},"window":40,"hold":0,"limit":65536}"#
    );
    // every kind of place, and every option
    run(&mut it, r#"(inpaint-target :l-hand (world 22.0 3.0 33.0) :hold #t :weight 0.5 :id "reach1")"#);
    assert_eq!(
        last(&calls, "anim.inpaint"),
        r#"{"name":"hero","role":"hand.L","place":{"space":"world","unit":"m","at":[22,3,33]},"hold":-1,"weight":0.5,"id":"reach1","limit":65536}"#
    );
    run(&mut it, r#"(inpaint-target :head (bone-of "partner" :r-hand) :hold 20)"#);
    assert_eq!(last(&calls, "anim.inpaint"), r#"{"name":"hero","role":"head","place":{"name":"partner","role":"hand.R"},"hold":20,"limit":65536}"#);
    run(&mut it, r#"(inpaint-target :r-elbow (pos 40 120 10) :hold #f)"#);
    assert!(last(&calls, "anim.inpaint").contains(r#""role":"forearm.R""#) && last(&calls, "anim.inpaint").contains(r#""hold":0"#));
}

#[test]
fn targets_are_locked_listed_and_released() {
    let (mut it, calls) = stage();
    run(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :frame-window 15)");
    let held = show(&mut it, "(inpaint-lock :l-hand)");
    assert!(held.contains(r#""state":"held""#) && held.contains(r#""role":"hand.L""#), "{held}");
    assert_eq!(last(&calls, "anim.inpaint"), r#"{"name":"hero","role":"hand.L","lock":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(vec (map (lambda (t) (get t :id)) (inpaint-targets)))"), r#"["hand.R","hand.L"]"#);
    assert_eq!(last(&calls, "anim.inpaint"), r#"{"name":"hero","limit":65536}"#);
    // a second target with the same id replaces the first
    run(&mut it, "(inpaint-target :r-hand (pos 60 100 30))");
    assert_eq!(show(&mut it, "(length (inpaint-targets))"), "2");
    assert_eq!(show(&mut it, r#"(inpaint-targets "fighter")"#), "[]");
    let gone = show(&mut it, "(inpaint-release :r-hand)");
    assert!(gone.contains(r#""state":"released""#) && gone.contains(r#""id":"hand.R""#), "{gone}");
    assert_eq!(last(&calls, "anim.inpaint"), r#"{"name":"hero","role":"hand.R","off":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(length (inpaint-targets))"), "1");
    run(&mut it, r#"(inpaint-release :id "hand.L")"#);
    assert_eq!(last(&calls, "anim.inpaint"), r#"{"name":"hero","id":"hand.L","off":true,"limit":65536}"#);
    run(&mut it, "(inpaint-lock :l-foot) (inpaint-lock :r-foot)");
    assert_eq!(show(&mut it, "(inpaint-release)"), "[]");
    assert_eq!(last(&calls, "anim.inpaint"), r#"{"name":"hero","off":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(inpaint-targets)"), "[]");
    // what the engine refuses reaches the user in its own words
    assert!(fails(&mut it, "(inpaint-release :r-hand)").message.contains("no target with the id hand.R"));
}

#[test]
fn a_wrong_target_says_what_is_wrong_and_what_to_write() {
    let (mut it, calls) = stage();
    let e = fails(&mut it, "(inpaint-target :r-hnd (pos 120 80 40))");
    assert!(e.message.contains("inpaint-target: r-hnd is not a bone") && hint(&e).contains("r-hand"), "{} / {}", e.message, hint(&e));
    // bare numbers do not say their unit
    let e = fails(&mut it, "(inpaint-target :r-hand [120 80 40])");
    assert!(e.message.contains("bare numbers") && e.message.contains("unit"), "{}", e.message);
    assert!(hint(&e).contains("(pos 120 80 40)") && hint(&e).contains("(world 22.0 3.0 33.0)") && hint(&e).contains("bone-of"), "{}", hint(&e));
    // a place written by hand in the wrong unit
    let e = fails(&mut it, r#"(inpaint-target :r-hand {:space "figure" :unit "m" :at [1.2 0.8 0.4]})"#);
    assert!(e.message.contains("the figure's own space is in cm and the world is in m"), "{}", e.message);
    assert!(fails(&mut it, "(inpaint-target :r-hand 5)").message.contains("must be a place"));
    let e = fails(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :frames 15)");
    assert!(e.message.contains("there is no option :frames") && hint(&e).contains("frame_window"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :frame-window 1.5)").message.contains("whole number"));
    assert!(fails(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :frame-window 0)").message.contains("between 1 and"));
    assert!(fails(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :hold \"long\")").message.contains("whole number"));
    assert!(fails(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :weight 3)").message.contains("between 0 and 1"));
    assert!(fails(&mut it, "(inpaint-target :r-hand (pos 120 80 40) :lead-bone :hips)").message.contains("hips is not a bone"));
    assert!(fails(&mut it, "(inpaint-target :r-hand)").message.contains("give the bone, then the place"));
    assert!(fails(&mut it, "(inpaint-lock)").message.contains("which bone"));
    assert!(fails(&mut it, "(inpaint-lock :l-hand :r-hand)").message.contains("takes nothing more"));
    assert!(fails(&mut it, "(inpaint-release :id)").message.contains("needs the target's name"));
    assert!(sent(&calls, "anim.inpaint").is_empty(), "a refused command sends nothing");
}

#[test]
fn physics_grad_asks_until_the_job_is_done() {
    let (mut it, calls) = stage();
    let g = json_of(&run(&mut it, "(physics-grad :joints [:r-knee :l-knee] :wrt [:kp :kd] :frames 60)"));
    // the start, then two polls: the stand-in's first poll is still not done
    let asked: Vec<String> = sent(&calls, "anim.grad").iter().map(Json::write).collect();
    assert_eq!(
        asked,
        [r#"{"name":"hero","roles":["shin.R","shin.L"],"wrt":["kp","kd"],"frames":60,"limit":65536}"#, r#"{"job":1,"limit":65536}"#, r#"{"job":1,"limit":65536}"#]
    );
    assert_eq!(g.get("done"), Some(&Json::Bool(true)));
    for key in ["loss", "parts", "grad", "values", "frames", "ms"] {
        assert!(g.get(key).is_some(), "the reply has :{key}: {}", g.write());
    }
    run(&mut it, "(define g (physics-grad :joints [:r-knee] :wrt [:kp :kd :strength :limit] :frames 30))");
    assert_eq!(show(&mut it, "(< 0.040 (get g :loss) 0.042)"), "true");
    assert_eq!(show(&mut it, "(keys (get g :grad))"), r#"["shin.R"]"#);
    assert_eq!(show(&mut it, "(-> g grad shin.R kp)"), "-0.02");
    assert_eq!(show(&mut it, "(sort (map name (keys (-> g grad shin.R))))"), r#"["hi","kd","kp","lo","strength"]"#);
    assert_eq!(show(&mut it, "(-> g values shin.R)"), r#"{"kp":420.0,"kd":38.0,"strength":240.0,"range":[0.0,140.0]}"#);
    assert_eq!(show(&mut it, "(keys (get g :parts))"), r#"["track","effort","smooth"]"#);
    // what is left out: every joint, :kp and :kd, 60 frames
    run(&mut it, "(physics-grad)");
    assert_eq!(sent(&calls, "anim.grad")[6].write(), r#"{"name":"hero","roles":"all","wrt":["kp","kd"],"frames":60,"limit":65536}"#);
    run(&mut it, r#"(physics-grad "fighter" :joints :all :wrt [:strength])"#);
    assert_eq!(sent(&calls, "anim.grad")[9].write(), r#"{"name":"fighter","roles":"all","wrt":["strength"],"frames":60,"limit":65536}"#);
    // a job that is not done within :tries asks can be asked for again
    let e = fails(&mut it, "(physics-grad :tries 1)");
    assert!(e.message.contains("still working on job 5 after 1 polls"), "{}", e.message);
    assert!(hint(&e).contains("(physics-grad :job 5)"), "{}", hint(&e));
    assert_eq!(show(&mut it, "(get (physics-grad :job 5) :done)"), "true");
    let count = sent(&calls, "anim.grad").len();
    let e = fails(&mut it, "(physics-grad :wrt [:kq])");
    assert!(e.message.contains("kq") && hint(&e).contains("kp"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(physics-grad :wrt :kp)").message.contains(":wrt is a list of settings"));
    assert!(fails(&mut it, "(physics-grad :joints 5)").message.contains(":joints is :all or a list of bones"));
    assert!(fails(&mut it, "(physics-grad :joints [:r-knee :l-nee])").message.contains("l-nee is not a bone"));
    assert!(fails(&mut it, "(physics-grad :frames 0)").message.contains("between 1 and"));
    assert!(fails(&mut it, "(physics-grad :joint [:r-knee])").message.contains("there is no option :joint"));
    assert_eq!(sent(&calls, "anim.grad").len(), count);
}

#[test]
fn inside_a_process_physics_grad_waits_a_frame_between_two_asks() {
    let (mut it, calls) = stage();
    run(
        &mut it,
        r#"(define got nil)
           (defstate tuner (thing)
             :code (behavior ()
                     (set! got (physics-grad "fighter" :joints [:r-knee] :wrt [:kp] :frames 30))))
           (process-spawn tuner)"#,
    );
    assert_eq!(sent(&calls, "anim.grad").len(), 0, "nothing runs before the first frame");
    assert_eq!(show(&mut it, "(get (tick) :errors)"), "[]");
    assert_eq!(sent(&calls, "anim.grad").len(), 1, "frame 1: the job is started, then the process waits");
    assert_eq!(show(&mut it, "got"), "null");
    assert_eq!(show(&mut it, "(get (tick) :errors)"), "[]");
    assert_eq!(sent(&calls, "anim.grad").len(), 2, "frame 2: the first ask, still not done");
    assert_eq!(show(&mut it, "got"), "null");
    assert_eq!(show(&mut it, "(get (tick) :errors)"), "[]");
    assert_eq!(sent(&calls, "anim.grad").len(), 3, "frame 3: the second ask, done");
    assert_eq!(show(&mut it, "(get got :done)"), "true");
    assert_eq!(show(&mut it, "(keys (get got :grad))"), r#"["shin.R"]"#);
}

#[test]
fn a_gradient_rule_is_a_lisp_function() {
    let (mut it, _) = stage();
    let made = show(&mut it, "(defgrad-rule careful (role param value slope) (* value (exp (* -0.3 (max -1 (min 1 slope))))))");
    assert_eq!(made, r#"{"defined":"careful","kind":"grad-rule"}"#);
    // the rule is also an ordinary function, to try by hand
    assert_eq!(show(&mut it, r#"(< (abs (- (careful "shin.R" :kp 100 -1) 134.9859)) 0.001)"#), "true");
    // the built-in rule: new = value * exp(-rate * clamp(slope / scale, -1, 1)), rate 0.35
    assert_eq!(show(&mut it, r#"(< (abs (- (descend "shin.R" :kp 100 -1) 141.9068)) 0.001)"#), "true");
    assert_eq!(show(&mut it, r#"(< (abs (- (descend "shin.R" :kp 100 5) 70.4688)) 0.001)"#), "true");
    assert_eq!(show(&mut it, r#"(descend "shin.R" :kp 420 0)"#), "420.0");
    assert_eq!(show(&mut it, r#"(begin (set! *grad-scale* 0.5) (< (abs (- (descend "shin.R" :kp 100 -0.25) 119.1246)) 0.001))"#), "true");
    run(&mut it, "(doc 'descend)");
    let text = it.take_output();
    assert!(text.contains("new = value * exp(-rate * clamp(slope / scale, -1, 1))") && text.contains("0.35"), "{text}");
    assert!(fails(&mut it, "(defgrad-rule 5 (role param value slope) value)").message.contains("written bare"));
    assert!(fails(&mut it, "(defgrad-rule short (value slope) value)").message.contains("four things"));
    assert!(fails(&mut it, "(defgrad-rule empty (role param value slope))").message.contains("no body"));
    assert!(fails(&mut it, "(defgrad-rule descend (role param value slope) value)").message.contains("is a word of GOAL"));
    let e = fails(&mut it, "(auto-tune :rule 'carefull)");
    assert!(e.message.contains("there is no gradient rule named carefull"), "{}", e.message);
    assert!(hint(&e).contains("careful") && hint(&e).contains("descend") && hint(&e).contains("defgrad-rule"), "{}", hint(&e));
    assert!(fails(&mut it, "(auto-tune :rule 5)").message.contains(":rule is the name of a gradient rule"));
}

#[test]
fn auto_tune_lowers_the_loss_with_joint_mod_forms() {
    let (mut it, calls) = stage();
    run(&mut it, "(define r (auto-tune :joints :all :wrt [:kp :kd] :rounds 8 :frames 60 :rule 'descend))");
    assert_eq!(show(&mut it, "(sort (map name (keys r)))").replace(r#""note","#, ""), r#"["after","before","file","forms","rounds"]"#);
    assert_eq!(show(&mut it, "(< 0.040 (get r :before) 0.042)"), "true");
    assert_eq!(show(&mut it, "(< (get r :after) (* 0.5 (get r :before)))"), "true", "the loss is at least halved");
    assert_eq!(show(&mut it, "(get r :rounds)"), "8");
    assert_eq!(show(&mut it, "(get r :file)"), "null");
    // every form is a joint-mod call on the figure itself, written as data
    assert_eq!(show(&mut it, "(length (get r :forms))"), "6");
    assert_eq!(
        show(&mut it, r#"(every? (lambda (f) (and (list? f) (= (car f) 'joint-mod) (= (nth f 1) "hero") (= (nth f 2) (str "muscle." (nth f 4))) (= (nth f 3) :role) (= (nth f 6) "muscle"))) (get r :forms))"#),
        "true"
    );
    let first = show(&mut it, "(format #f \"~A\" (first (get r :forms)))");
    assert!(first.contains(r#"(joint-mod \"hero\" \"muscle.shin.R\" :role \"shin.R\" :mode \"muscle\" :kp "#) && first.contains(" :kd "), "{first}");
    // the engine was told with anim.mod, and the muscles it holds are the ones the forms give
    let mods = sent(&calls, "anim.mod");
    assert!(mods.len() >= 12, "at least one form a joint in the first two rounds: {}", mods.len());
    assert!(mods.iter().all(|m| m.write().starts_with(r#"{"name":"hero","id":"muscle."#) && m.write().contains(r#""mode":"muscle""#)), "{}", mods[0].write());
    assert_eq!(show(&mut it, "(= (get (physics-grad) :loss) (get r :after))"), "true", "the figure is left in the state :after was measured in");
    // the forms are valid joint-mod calls: evaluated again they are accepted, and change nothing
    let before = sent(&calls, "anim.mod").len();
    run(&mut it, "(dolist (f (get r :forms)) (eval f))");
    assert_eq!(sent(&calls, "anim.mod").len(), before + 6);
    assert_eq!(show(&mut it, "(= (get (physics-grad) :loss) (get r :after))"), "true");
    assert_eq!(show(&mut it, "(= (-> (muscles) muscles 0 kp) (nth (first (get r :forms)) 8))"), "true");
}

#[test]
fn auto_tune_saves_to_the_rig_and_never_ends_worse_than_it_began() {
    let (mut it, calls) = stage();
    // :save #t: the forms are given to the figure's RIG, and the table is written to the rig's file
    run(&mut it, "(define r (auto-tune :rounds 2 :save #t))");
    assert_eq!(show(&mut it, "(get r :file)"), r#""assets/muscles/kata_m.lisp""#);
    assert_eq!(show(&mut it, r#"(every? (lambda (f) (= (nth f 1) "kata_m")) (get r :forms))"#), "true");
    assert_eq!(show(&mut it, "(< (get r :after) (get r :before))"), "true");
    assert!(sent(&calls, "anim.mod").iter().all(|m| m.write().starts_with(r#"{"name":"kata_m","id":"muscle."#)));
    assert_eq!(last(&calls, "anim.muscle"), r#"{"name":"hero","save":true,"limit":65536}"#);
    // a figure the Lisp did not make: the engine is asked for its rig
    run(&mut it, r#"(muscles-load) (define r2 (auto-tune "fighter" :joints [:r-knee] :wrt [:kp] :rounds 1 :save #t))"#);
    assert_eq!(show(&mut it, "(length (get r2 :forms))"), "1", "one joint was asked for, so one form");
    assert_eq!(show(&mut it, r#"(take (first (get r2 :forms)) 8)"#), r#"["joint-mod","kata_m","muscle.shin.R","role","shin.R","mode","muscle","kp"]"#);
    assert_eq!(show(&mut it, "(< (get r2 :after) (get r2 :before))"), "true");
    assert!(sent(&calls, "anim.muscle").iter().any(|m| m.write() == r#"{"name":"fighter","limit":65536}"#));
    // a rule that changes nothing: no forms, nothing sent to anim.mod
    run(&mut it, "(muscles-load) (defgrad-rule lazy (role param value slope) value)");
    let count = sent(&calls, "anim.mod").len();
    run(&mut it, "(define r3 (auto-tune :rule 'lazy :rounds 2))");
    assert_eq!(show(&mut it, "(list (get r3 :forms) (= (get r3 :before) (get r3 :after)))"), "[[],true]");
    assert_eq!(sent(&calls, "anim.mod").len(), count);
    // a rule that makes things worse: the muscles are put back as they were
    run(&mut it, "(defgrad-rule wrong (role param value slope) (* value 3)) (define r4 (auto-tune :rule 'wrong :rounds 2))");
    assert_eq!(show(&mut it, "(list (get r4 :forms) (= (get r4 :before) (get r4 :after)))"), "[[],true]");
    assert!(show(&mut it, "(get r4 :note)").contains("put back"));
    assert_eq!(show(&mut it, "(= (get (physics-grad) :loss) (get r4 :before))"), "true");
    assert_eq!(show(&mut it, "(-> (muscles) muscles 0 kp)"), "420.0");
    // a rule must give a number, and a muscle's setting stays above 0
    run(&mut it, "(defgrad-rule silly (role param value slope) \"big\") (defgrad-rule minus (role param value slope) (- value))");
    assert!(fails(&mut it, "(auto-tune :rule 'silly)").message.contains("a rule gives the setting's new value, a number"));
    assert!(fails(&mut it, "(auto-tune :rule 'minus)").message.contains("stays above 0"));
    assert!(fails(&mut it, "(auto-tune :rounds 0)").message.contains("between 1 and"));
    assert!(fails(&mut it, "(auto-tune :save 1)").message.contains("#t or #f"));
    assert!(fails(&mut it, "(auto-tune :round 3)").message.contains("there is no option :round"));
}

#[test]
fn auto_tune_can_change_a_joints_range_and_runs_inside_a_process() {
    let (mut it, calls) = stage();
    // :wrt [:limit]: the rule is given the two ends of the range as :lo and :hi, and the change is a "limit" form
    run(&mut it, "(defgrad-rule widen (role param value slope) (if (= param :hi) (+ value 5) value))");
    run(&mut it, "(define r (auto-tune :joints [:r-knee] :wrt [:limit] :rounds 1 :rule 'widen))");
    assert_eq!(sent(&calls, "anim.grad")[0].write(), r#"{"name":"hero","roles":["shin.R"],"wrt":["limit"],"frames":60,"limit":65536}"#);
    // a wider knee does not lower the stand-in's loss, so the range is put back: the round's form, then its undoing
    let mods: Vec<String> = sent(&calls, "anim.mod").iter().map(Json::write).collect();
    assert_eq!(
        mods,
        [
            r#"{"name":"hero","id":"limit.shin.R","role":"shin.R","mode":"limit","range":[0,145],"limit":65536}"#,
            r#"{"name":"hero","id":"limit.shin.R","role":"shin.R","mode":"limit","range":[0,140],"limit":65536}"#
        ]
    );
    assert_eq!(show(&mut it, "(get r :forms)"), "[]");
    assert!(show(&mut it, "(get r :note)").contains("put back"));
    assert_eq!(show(&mut it, "(-> (muscles) muscles 0 range)"), "[0.0,140.0]");
    // inside a process every ask of the gradient waits a frame, and the forms are given between the rounds
    run(
        &mut it,
        r#"(define got nil)
           (defstate tuner (thing)
             :code (behavior ()
                     (set! got (auto-tune "fighter" :joints [:l-knee] :wrt [:kp] :rounds 1))))
           (process-spawn tuner)"#,
    );
    let before = sent(&calls, "anim.grad").len();
    // frame 1 starts the first job, 2 and 3 ask for it; frame 3 also gives the form and starts the second job
    for (frame, asked) in [(1, 1), (2, 2), (3, 4), (4, 5), (5, 6)] {
        assert_eq!(show(&mut it, "got"), "null", "still at work before frame {frame}");
        assert_eq!(show(&mut it, "(get (tick) :errors)"), "[]");
        assert_eq!(sent(&calls, "anim.grad").len(), before + asked, "frame {frame}");
    }
    assert_eq!(show(&mut it, "(list (length (get got :forms)) (< (get got :after) (get got :before)))"), "[1,true]");
    assert_eq!(last(&calls, "anim.mod"), r#"{"name":"fighter","id":"muscle.shin.L","role":"shin.L","mode":"muscle","kp":498.1,"limit":65536}"#);
}

#[test]
fn a_muscle_and_a_limit_are_set_with_joint_mod() {
    let (mut it, calls) = stage();
    let table = json_of(&run(&mut it, "(muscles)"));
    assert_eq!(table.get("rig").map(Json::write).as_deref(), Some(r#""kata_m""#));
    assert_eq!(last(&calls, "anim.muscle"), r#"{"name":"hero","limit":65536}"#);
    assert_eq!(show(&mut it, "(-> (muscles) muscles 0)"), r#"{"role":"shin.R","kp":420.0,"kd":38.0,"strength":240.0,"range":[0.0,140.0]}"#);
    let m = show(&mut it, r#"(joint-mod "hero" "muscle.shin.R" :role "shin.R" :mode "muscle" :kp 431 :kd 36.2)"#);
    assert_eq!(last(&calls, "anim.mod"), r#"{"name":"hero","id":"muscle.shin.R","role":"shin.R","mode":"muscle","kp":431,"kd":36.2,"limit":65536}"#);
    assert!(m.contains(r#""kp":431.0"#) && m.contains(r#""kd":36.2"#) && m.contains(r#""anat":{"ok":true"#), "{m}");
    // a rig's name in place of the figure's, and a bone keyword for the role
    run(&mut it, r#"(joint-mod "kata_m" "limit.shin.R" :role :r-knee :mode "limit" :range [0 135])"#);
    assert_eq!(last(&calls, "anim.mod"), r#"{"name":"kata_m","id":"limit.shin.R","role":"shin.R","mode":"limit","range":[0,135],"limit":65536}"#);
    run(&mut it, r#"(joint-mod "hero" "muscle.thigh.L" :role :l-hip :mode :muscle :strength 320)"#);
    assert_eq!(last(&calls, "anim.mod"), r#"{"name":"hero","id":"muscle.thigh.L","role":"thigh.L","mode":"muscle","strength":320,"limit":65536}"#);
    // a role that is no bone word is a kit role, as it always was
    run(&mut it, r#"(joint-mod "hero" "j" :role :jaw :mode "rotate" :deg [5 0 0])"#);
    assert_eq!(last(&calls, "anim.mod"), r#"{"name":"hero","id":"j","role":"jaw","mode":"rotate","deg":[5,0,0],"limit":65536}"#);
    // set, then list: the table holds what was set
    assert_eq!(show(&mut it, "(-> (muscles) muscles 0)"), r#"{"role":"shin.R","kp":431.0,"kd":36.2,"strength":240.0,"range":[0.0,135.0]}"#);
    assert_eq!(show(&mut it, "(muscles-save)"), r#"{"file":"assets/muscles/kata_m.lisp","forms":6}"#);
    assert_eq!(last(&calls, "anim.muscle"), r#"{"name":"hero","save":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(-> (muscles-load) muscles 0 kp)"), "420.0");
    assert_eq!(last(&calls, "anim.muscle"), r#"{"name":"hero","load":true,"limit":65536}"#);
    let count = sent(&calls, "anim.mod").len();
    let e = fails(&mut it, r#"(joint-mod "hero" "m" :role "shin.R" :kp 400)"#);
    assert!(e.message.contains(":kp is a muscle's number, so it needs :mode \"muscle\"") && hint(&e).contains(":mode \"muscle\" :kp 420"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, r#"(joint-mod "hero" "m" :role "shin.R" :mode "muscle")"#).message.contains("give :kp, :kd or :strength"));
    assert!(fails(&mut it, r#"(joint-mod "hero" "m" :role "shin.R" :mode "muscle" :kp -5)"#).message.contains("must be above 0"));
    assert!(fails(&mut it, r#"(joint-mod "hero" "m" :role "shin.R" :mode "muscle" :kd "soft")"#).message.contains("must be a number"));
    assert!(fails(&mut it, r#"(joint-mod "hero" "l" :role "shin.R" :mode "limit" :range [140 0])"#).message.contains("the lower number first"));
    assert!(fails(&mut it, r#"(joint-mod "hero" "l" :role "shin.R" :mode "limit")"#).message.contains("give :range"));
    assert!(fails(&mut it, r#"(joint-mod "hero" "l" :role "shin.R" :mode "rotate" :range [0 140])"#).message.contains("needs :mode \"limit\""));
    assert!(fails(&mut it, r#"(joint-mod "hero" "l" :role :r-nee :mode "limit" :range [0 140])"#).message.contains("r-nee is not a bone"));
    assert!(fails(&mut it, "(muscles :all)").message.contains("takes nothing more"));
    assert_eq!(sent(&calls, "anim.mod").len(), count);
    // the engine refuses a rig or a figure it does not have
    assert!(fails(&mut it, r#"(joint-mod "kata_x" "m" :role "shin.R" :mode "muscle" :kp 400)"#).message.contains("no figure named kata_x"));
}

#[test]
fn the_anatomy_answers_a_joint_mod_and_checks_one_without_giving_it() {
    let (mut it, calls) = stage();
    // a side bend on a hinge: the joint-mod's reply says what the anatomy held back
    run(&mut it, r#"(define m (joint-mod "hero" "bad" :role "forearm.R" :mode "rotate" :deg [0 0 25]))"#);
    assert_eq!(show(&mut it, "(-> m anat ok)"), "false");
    assert_eq!(show(&mut it, "(-> m anat why)"), r#""forearm.R is a hinge: it bends about one axis only; this asks 25 degrees of side bend""#);
    assert_eq!(show(&mut it, "(-> m anat clamped)"), r#"["forearm.R z 25 -> 0"]"#);
    assert_eq!(show(&mut it, "(list (get m :id) (get m :role) (get m :mode))"), r#"["bad","forearm.R","rotate"]"#);
    assert_eq!(show(&mut it, r#"(-> (joint-mod "hero" "bend" :role :r-elbow :mode "rotate" :deg [40 0 0]) anat ok)"#), "true");
    assert_eq!(show(&mut it, r#"(-> (joint-mod "hero" "knee" :role "shin.L" :mode "set" :deg [10 15 0]) anat why)"#), r#""shin.L is a hinge: it bends about one axis only; this asks 15 degrees of twist""#);
    assert_eq!(show(&mut it, r#"(-> (joint-mod "hero" "aim" :role "head" :mode "look-at" :target "camera") anat ok)"#), "true");
    // anat-check asks first, and gives nothing to the figure
    let count = sent(&calls, "anim.mod").len();
    let c = show(&mut it, r#"(anat-check '(joint-mod "fighter" "bad" :role "forearm.R" :mode "rotate" :deg [0 0 25]))"#);
    assert_eq!(
        c,
        r#"{"ok":false,"why":"forearm.R is a hinge: it bends about one axis only; this asks 25 degrees of side bend","hint":"bend it with :deg [x 0 0], or turn the hand instead","clamped":["forearm.R z 25 -> 0"]}"#
    );
    assert_eq!(last(&calls, "anim.anat.check"), r#"{"name":"fighter","mod":{"id":"bad","role":"forearm.R","mode":"rotate","deg":[0,0,25]},"limit":65536}"#);
    assert_eq!(show(&mut it, r#"(get (anat-check '(joint-mod "fighter" "ok" :role :r-knee :mode "rotate" :deg [20 0 0])) :ok)"#), "true");
    assert!(last(&calls, "anim.anat.check").contains(r#""role":"shin.R""#));
    // the form is read as it would be run: what stands in it is evaluated
    run(&mut it, r#"(define side 25) (anat-check (list 'joint-mod "fighter" "bad" :role "shin.R" :mode "rotate" :deg '(vector 0 0 side)))"#);
    assert!(last(&calls, "anim.anat.check").contains(r#""deg":[0,0,25]"#), "{}", last(&calls, "anim.anat.check"));
    assert_eq!(sent(&calls, "anim.mod").len(), count, "anat-check gives no joint-mod");
    let e = fails(&mut it, "(anat-check 5)");
    assert!(e.message.contains("give a joint-mod form with a quote in front") && hint(&e).contains("(anat-check '(joint-mod"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, r#"(anat-check '(play "walk"))"#).message.contains("give a joint-mod form"));
    assert!(fails(&mut it, r#"(anat-check '(joint-mod "fighter" "x" :bone "head"))"#).message.contains("there is no option :bone"));
    assert!(fails(&mut it, r#"(anat-check '(joint-mod "nobody" "x" :role "head" :mode "rotate" :deg [0 5 0]))"#).message.contains("no figure named nobody"));
}

#[test]
fn defprop_defines_the_symbol_and_tells_the_engine() {
    let (mut it, calls) = stage();
    assert_eq!(show(&mut it, "(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand :mass 1.2)"), r#"{"prop":"prop-sword"}"#);
    assert_eq!(show(&mut it, "prop-sword"), r#"{"prop":"prop-sword"}"#);
    assert_eq!(
        last(&calls, "anim.prop"),
        r#"{"id":"prop-sword","shape":{"kind":"cylinder","r":0.016,"len":0.26},"in":{"name":"hero","hand":"R"},"mass":1.2,"limit":65536}"#
    );
    run(&mut it, "(defprop rail (cylinder :r 0.02 :len 1.2) :at (world 22.0 3.0 33.0) :along [1 0 0])");
    assert_eq!(
        last(&calls, "anim.prop"),
        r#"{"id":"rail","shape":{"kind":"cylinder","r":0.02,"len":1.2},"at":{"space":"world","unit":"m","at":[22,3,33]},"along":[1,0,0],"limit":65536}"#
    );
    run(&mut it, r#"(defprop melon (ball :r 0.11) :in (bone-of "fighter" :left-hand) :show #f)"#);
    assert_eq!(last(&calls, "anim.prop"), r#"{"id":"melon","shape":{"kind":"ball","r":0.11},"in":{"name":"fighter","hand":"L"},"show":false,"limit":65536}"#);
    assert_eq!(show(&mut it, "(capsule :r 0.02 :len 0.3)"), r#"{"kind":"capsule","r":0.02,"len":0.3}"#);
    assert_eq!(show(&mut it, "(box :size [0.3 0.2 0.1])"), r#"{"kind":"box","size":[0.3,0.2,0.1]}"#);
    // set, then list; and a prop is a place
    assert_eq!(show(&mut it, "(vec (map (lambda (p) (get p :id)) (props)))"), r#"["prop-sword","rail","melon"]"#);
    run(&mut it, "(inpaint-target :l-hand rail :frame-window 20)");
    assert_eq!(last(&calls, "anim.inpaint"), r#"{"name":"hero","role":"hand.L","place":{"prop":"rail"},"window":20,"limit":65536}"#);
    assert_eq!(show(&mut it, "(-> (first (inpaint-targets)) world)"), "[22.0,3.0,33.0]");
    assert!(show(&mut it, "(props :off melon)").contains(r#""off":true"#));
    assert_eq!(last(&calls, "anim.prop"), r#"{"id":"melon","off":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(length (props))"), "2");
    // defining it again replaces it
    run(&mut it, "(defprop rail (capsule :r 0.03 :len 2.0) :at (world 20 3 30))");
    assert_eq!(show(&mut it, "(length (props))"), "2");
    let count = sent(&calls, "anim.prop").len();
    // sizes are in metres
    let e = fails(&mut it, "(cylinder :r 16 :len 26)");
    assert!(e.message.contains("in METRES") && hint(&e).contains("0.016"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(cylinder :r 0.016)").message.contains(":len is missing"));
    assert!(fails(&mut it, "(box :size [1 2])").message.contains("three numbers"));
    assert!(fails(&mut it, "(ball :radius 0.1)").message.contains("there is no option :radius"));
    assert!(fails(&mut it, r#"(defprop "sword" (ball :r 0.1) :in :r-hand)"#).message.contains("written bare"));
    assert!(fails(&mut it, "(defprop box (ball :r 0.1) :in :r-hand)").message.contains("is a word of GOAL"));
    assert!(fails(&mut it, "(defprop thing (ball :r 0.1))").message.contains("say where the prop is"));
    assert!(fails(&mut it, "(defprop thing (ball :r 0.1) :in :r-foot)").message.contains("a prop rides in a hand"));
    assert!(fails(&mut it, "(defprop thing (ball :r 0.1) :in :r-hand :at (world 1 2 3))").message.contains("give one"));
    assert!(fails(&mut it, "(defprop thing 5 :in :r-hand)").message.contains("the shape comes after the name"));
    assert!(fails(&mut it, "(defprop thing (ball :r 0.1) :at [22 3 33])").message.contains("bare numbers"));
    assert!(fails(&mut it, "(defprop thing (ball :r 0.1) :in :r-hand :mass \"heavy\")").message.contains("must be a number"));
    assert!(fails(&mut it, "(defprop thing (ball :r 0.1) :in :r-hand :colour \"red\")").message.contains("there is no option :colour"));
    assert!(fails(&mut it, "(props :off 5)").message.contains("takes a prop made with defprop"));
    assert_eq!(sent(&calls, "anim.prop").len(), count);
    assert!(fails(&mut it, "thing").message.contains("thing"), "a refused defprop defines nothing");
}

#[test]
fn the_owners_hand_intent_form_works_as_written() {
    let (mut it, calls) = stage();
    run(&mut it, "(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :l-hand :mass 1.2)");
    let h = show(&mut it, "(hand-intent :left :grip-surface prop-sword :tension 0.85 :cascade-lag 3)");
    assert_eq!(last(&calls, "anim.hand"), r#"{"name":"hero","side":"left","grip":"prop-sword","tension":0.85,"lag":3,"limit":65536}"#);
    assert!(h.contains(r#""side":"left""#) && h.contains(r#""intent":"grip""#) && h.contains(r#""state":"closing""#), "{h}");
    // the state, a moment later
    let s = json_of(&run(&mut it, "(hand-state :left)"));
    assert_eq!(last(&calls, "anim.hand"), r#"{"name":"hero","side":"left","limit":65536}"#);
    assert_eq!(s.get("state").map(Json::write).as_deref(), Some(r#""holding""#));
    assert_eq!(s.get("contacts"), Some(&Json::Int(11)));
    assert_eq!(s.get("holds"), Some(&Json::Bool(true)));
    assert_eq!(s.get("tendon").map(Json::write).as_deref(), Some(r#"{"index":0.0,"middle":0.2,"ring":0.5,"pinky":0.7}"#));
    for key in ["intent", "arch_deg", "grip_n", "slip_margin"] {
        assert!(s.get(key).is_some(), "the hand has :{key}: {}", s.write());
    }
    // the other forms of KATA.md
    run(&mut it, "(hand-intent :right :form 'fist :tension 0.6)");
    assert_eq!(last(&calls, "anim.hand"), r#"{"name":"hero","side":"right","form":"fist","tension":0.6,"limit":65536}"#);
    assert_eq!(show(&mut it, "(get (hand-intent :left :release #t) :state)"), r#""opening""#);
    assert_eq!(last(&calls, "anim.hand"), r#"{"name":"hero","side":"left","release":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(get (hand-state :left) :state)"), r#""free""#);
    // both hands, every option, the prop by its name, another figure
    let both = show(&mut it, r#"(hand-intent "fighter" :both :form :open :order 'pinky-first :frames 12)"#);
    assert_eq!(last(&calls, "anim.hand"), r#"{"name":"fighter","side":"both","form":"open","order":"pinky-first","frames":12,"limit":65536}"#);
    assert!(both.starts_with(r#"{"left":{"side":"left","intent":"open""#) && both.contains(r#""right":{"side":"right""#), "{both}");
    run(&mut it, r#"(hand-intent :right :grip-surface "prop-sword")"#);
    assert_eq!(last(&calls, "anim.hand"), r#"{"name":"hero","side":"right","grip":"prop-sword","limit":65536}"#);
    assert_eq!(show(&mut it, "(sort (map name (keys (hand-state))))"), r#"["left","right"]"#);
    assert_eq!(last(&calls, "anim.hand"), r#"{"name":"hero","side":"both","limit":65536}"#);
    let count = sent(&calls, "anim.hand").len();
    let e = fails(&mut it, "(hand-intent :left :grip-surface 5)");
    assert!(e.message.contains(":grip-surface takes a prop made with defprop") && e.message.contains("got 5"), "{}", e.message);
    assert!(hint(&e).contains("(defprop prop-sword"), "{}", hint(&e));
    assert!(fails(&mut it, "(hand-intent :left :grip-surface (pos 10 100 30))").message.contains(":grip-surface takes a prop made with defprop"));
    assert!(fails(&mut it, "(hand-intent :left :grip-surface 'prop-sword)").message.contains(":grip-surface takes a prop made with defprop"));
    let e = fails(&mut it, "(hand-intent :left :form 'fits)");
    assert!(e.message.contains("fits") && hint(&e).contains("fist") && hint(&e).contains("knife"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(hand-intent :left :tension 85)").message.contains("between 0 and 1"));
    assert!(fails(&mut it, "(hand-intent :left :cascade-lag 1.5)").message.contains("whole number"));
    assert!(fails(&mut it, "(hand-intent :left :order 'thumb-first)").message.contains("thumb-first"));
    let e = fails(&mut it, "(hand-intent :middle :form 'fist)");
    assert!(e.message.contains("the hand comes first") && hint(&e).contains(":left, :right, :both"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(hand-intent :left)").message.contains("say what the hand is to do"));
    assert!(fails(&mut it, "(hand-intent)").message.contains("the hand comes first"));
    assert!(fails(&mut it, "(hand-intent :left :grip prop-sword)").message.contains("there is no option :grip"));
    assert!(fails(&mut it, "(hand-state :left :now)").message.contains("takes nothing more"));
    assert_eq!(sent(&calls, "anim.hand").len(), count);
    // a prop the engine does not have
    assert!(fails(&mut it, r#"(hand-intent :left :grip-surface "ghost")"#).message.contains("there is no prop named ghost"));
}

#[test]
fn the_owners_steer_phase_form_works_as_written() {
    let (mut it, calls) = stage();
    let g = json_of(&run(&mut it, "(steer-phase :pace 0.7 :style-vector 'exhausted :turn-arc 45.0)"));
    assert_eq!(last(&calls, "anim.phase"), r#"{"name":"hero","pace":0.7,"style":"exhausted","turn":45,"limit":65536}"#);
    assert_eq!(
        g.write(),
        r#"{"on":true,"phase":0.37,"pace":0.7,"speed_mps":1.89,"cadence_hz":1.055,"stride_m":1.791469,"heading_deg":12.0,"turn_dps":45.0,"style":{"exhausted":1.0},"brain":"net","feet":{"left":true,"right":false},"path":[[21.5,32.5],[21.689,33.445],[22.067,34.39]]}"#
    );
    // the other forms of KATA.md
    run(&mut it, r#"(steer-phase "fighter" :pace 0.35 :style-vector {"exhausted" 0.6 "proud" 0.4} :toward (world 30 2 40) :blend 30)"#);
    assert_eq!(
        last(&calls, "anim.phase"),
        r#"{"name":"fighter","pace":0.35,"style":{"exhausted":0.6,"proud":0.4},"toward":{"space":"world","unit":"m","at":[30,2,40]},"blend":30,"limit":65536}"#
    );
    assert_eq!(show(&mut it, r#"(get (phase-state "fighter") :style)"#), r#"{"exhausted":0.6,"proud":0.4}"#);
    assert_eq!(show(&mut it, "(select-keys (steer-phase :pace 0) [:on :pace :speed_mps])"), r#"{"on":true,"pace":0.0,"speed_mps":0.0}"#);
    assert_eq!(show(&mut it, "(get (steer-phase :off #t) :on)"), "false");
    assert_eq!(last(&calls, "anim.phase"), r#"{"name":"hero","off":true,"limit":65536}"#);
    assert_eq!(show(&mut it, "(get (phase-state) :on)"), "false");
    assert_eq!(last(&calls, "anim.phase"), r#"{"name":"hero","limit":65536}"#);
    // eight numbers, a speed, the brain
    run(&mut it, "(steer-phase :speed 1.4 :style-vector [0.7 0 0.4 -0.6 0 -0.25 -0.5 0.6] :brain 'model)");
    assert_eq!(last(&calls, "anim.phase"), r#"{"name":"hero","speed":1.4,"style":[0.7,0,0.4,-0.6,0,-0.25,-0.5,0.6],"brain":"model","limit":65536}"#);
    assert_eq!(show(&mut it, "(get (phase-state) :brain)"), r#""model""#);
    // the names of the styles were asked for once
    assert_eq!(sent(&calls, "anim.phase.styles").len(), 1);
    let count = sent(&calls, "anim.phase").len();
    let e = fails(&mut it, "(steer-phase :pace 0.7 :style-vector 'exhaustd)");
    assert!(e.message.contains("steer-phase: there is no gait style named exhaustd"), "{}", e.message);
    assert!(hint(&e).contains("exhausted") && hint(&e).contains("proud") && hint(&e).contains("(styles :gait)") && hint(&e).contains("defstyle"), "{}", hint(&e));
    assert!(fails(&mut it, r#"(steer-phase :style-vector {"exhausted" 0.6 "prowd" 0.4})"#).message.contains("there is no gait style named prowd"));
    assert!(fails(&mut it, r#"(steer-phase :style-vector {"exhausted" 6})"#).message.contains("between 0 and 1"));
    assert!(fails(&mut it, "(steer-phase :style-vector [1 2 3])").message.contains("eight numbers"));
    assert!(fails(&mut it, "(steer-phase :style-vector [0 0 0 0 0 0 0 3])").message.contains("between -1 and 1"));
    assert!(fails(&mut it, "(steer-phase :pace 0.7 :speed 2)").message.contains("give one"));
    assert!(fails(&mut it, "(steer-phase :pace 7)").message.contains("between 0 and 2"));
    let e = fails(&mut it, "(steer-phase :turn 45)");
    assert!(e.message.contains("there is no option :turn") && hint(&e).contains("turn_arc"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(steer-phase :toward [30 2 40])").message.contains("bare numbers"));
    assert!(fails(&mut it, "(steer-phase :blend 2.5)").message.contains("whole number"));
    assert!(fails(&mut it, "(steer-phase :brain 'gpt)").message.contains("gpt"));
    assert!(fails(&mut it, "(steer-phase)").message.contains("say what to change"));
    assert!(fails(&mut it, "(phase-state :now)").message.contains("takes nothing more"));
    assert_eq!(sent(&calls, "anim.phase").len(), count, "a refused command sends nothing");
}

#[test]
fn gait_styles_are_listed_and_made_beside_the_action_styles() {
    let (mut it, calls) = stage();
    let all = json_of(&run(&mut it, "(styles :gait)"));
    assert_eq!(all.get("dims").map(Json::write).as_deref(), Some(r#"["slump","bounce","sway","arms","width","cadence","lift","droop"]"#));
    assert_eq!(show(&mut it, "(vec (map (lambda (s) (get s :name)) (get (styles :gait) :styles)))"), r#"["neutral","exhausted","proud"]"#);
    let made = show(&mut it, "(defstyle weary :slump 0.7 :cadence -0.25 :lift -0.5 :sway 0.4 :arms -0.6 :droop 0.6)");
    assert_eq!(
        last(&calls, "anim.phase.style"),
        r#"{"id":"weary","dims":{"slump":0.7,"cadence":-0.25,"lift":-0.5,"sway":0.4,"arms":-0.6,"droop":0.6},"limit":65536}"#
    );
    assert_eq!(made, r#"{"name":"weary","dims":{"slump":0.7,"bounce":0.0,"sway":0.4,"arms":-0.6,"width":0.0,"cadence":-0.25,"lift":-0.5,"droop":0.6}}"#);
    // the new style can be walked in at once, and is listed
    assert_eq!(show(&mut it, "(get (steer-phase :style-vector 'weary) :style)"), r#"{"weary":1.0}"#);
    assert_eq!(show(&mut it, "(length (get (styles :gait) :styles))"), "4");
    // the styles of defaction are another thing, and stay as they were
    assert_eq!(show(&mut it, "(styles)"), r#"["souls"]"#);
    let s = show(&mut it, r#"(defstyle "brisk" {:classes {:light {:frames {:windup [3 5]}}}})"#);
    assert!(s.contains(r#""defined":"brisk""#) && s.contains(r#""kind":"style""#), "{s}");
    assert_eq!(show(&mut it, "(styles)"), r#"["souls","brisk"]"#);
    assert_eq!(show(&mut it, "(styles :action)"), r#"["souls","brisk"]"#);
    assert_eq!(sent(&calls, "anim.phase.style").len(), 1);
    let e = fails(&mut it, "(defstyle weary :slumpp 0.7)");
    assert!(e.message.contains("defstyle weary: there is no option :slumpp") && hint(&e).contains("slump"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(defstyle weary :slump 7)").message.contains("between -1 and 1"));
    assert!(fails(&mut it, "(defstyle weary)").message.contains("at least one of its eight numbers"));
    assert!(fails(&mut it, "(defstyle weary :slump)").message.contains("has no value"));
    assert!(fails(&mut it, "(styles :walk)").message.contains("two kinds of style"));
    assert_eq!(sent(&calls, "anim.phase.style").len(), 1);
}

#[test]
fn the_body_is_read_and_changed() {
    let (mut it, calls) = stage();
    let body = json_of(&run(&mut it, "(skel)"));
    assert_eq!(last(&calls, "anim.anat"), r#"{"name":"hero","limit":65536}"#);
    for key in ["stature_m", "mass_kg", "sex", "segments", "joints"] {
        assert!(body.get(key).is_some(), "the body has :{key}");
    }
    assert_eq!(show(&mut it, "(-> (skel) joints forearm.R kind)"), r#""hinge""#);
    assert_eq!(show(&mut it, "(skel :stature)"), "1.77");
    assert_eq!(last(&calls, "anim.anat"), r#"{"name":"hero","key":"stature","limit":65536}"#);
    assert_eq!(show(&mut it, "(skel :stature 1.75)"), r#"{"key":"stature","value":1.75}"#);
    assert_eq!(last(&calls, "anim.anat"), r#"{"name":"hero","key":"stature","value":1.75,"limit":65536}"#);
    assert_eq!(show(&mut it, "(skel :stature)"), "1.75", "set, then read");
    assert_eq!(show(&mut it, r#"(skel "fighter" :mass)"#), "78.0");
    assert_eq!(show(&mut it, "(get (skel :mass 80) :value)"), "80.0");
    assert_eq!(show(&mut it, "(get (skel :sex 'f) :value)"), r#""f""#);
    // one joint
    assert_eq!(show(&mut it, "(skel :joint :r-elbow)"), r#"{"role":"forearm.R","kind":"hinge","axis":[-1,0,0],"range":[0,150],"strength_nm":72.0}"#);
    assert_eq!(last(&calls, "anim.anat.joint"), r#"{"name":"hero","role":"forearm.R","limit":65536}"#);
    assert_eq!(show(&mut it, "(get (skel :joint :r-elbow :range [0 145]) :range)"), "[0,145]");
    assert_eq!(last(&calls, "anim.anat.joint"), r#"{"name":"hero","role":"forearm.R","range":[0,145],"limit":65536}"#);
    assert_eq!(show(&mut it, "(get (skel :joint \"forearm.R\") :range)"), "[0,145]", "set, then read");
    run(&mut it, "(skel :joint :r-shoulder :range {:x [-50 170] :y [-80 80] :z [-30 120]} :strength 95)");
    assert_eq!(last(&calls, "anim.anat.joint"), r#"{"name":"hero","role":"upperarm.R","range":{"x":[-50,170],"y":[-80,80],"z":[-30,120]},"strength":95,"limit":65536}"#);
    // a rig with no figure
    run(&mut it, r#"(skel :rig "kata_f")"#);
    assert_eq!(last(&calls, "anim.anat"), r#"{"rig":"kata_f","limit":65536}"#);
    run(&mut it, r#"(skel :rig "kata_f" :joint :l-knee)"#);
    assert_eq!(last(&calls, "anim.anat.joint"), r#"{"rig":"kata_f","role":"shin.L","limit":65536}"#);
    // how the rig sits against a person
    let fit = show(&mut it, "(skel-fit)");
    assert!(fit.contains(r#""score":93.0"#) && fit.contains(r#""notes":["#) && fit.contains(r#""forearm.R":{"ratio":1.04,"off_pct":4.0}"#), "{fit}");
    assert_eq!(last(&calls, "anim.anat.fit"), r#"{"name":"hero","limit":65536}"#);
    run(&mut it, r#"(skel-fit :rig "kata_f")"#);
    assert_eq!(last(&calls, "anim.anat.fit"), r#"{"rig":"kata_f","limit":65536}"#);
    // the hand
    let hand = json_of(&run(&mut it, "(mano :left)"));
    assert_eq!(last(&calls, "anim.anat.hand"), r#"{"name":"hero","side":"left","limit":65536}"#);
    for key in ["length_m", "digits", "pose", "synergies"] {
        assert!(hand.get(key).is_some(), "the hand has :{key}");
    }
    assert_eq!(show(&mut it, r#"(get (mano :left :pose {"fist" 0.6 "spread" 0.2}) :pose)"#), r#"{"fist":0.6,"spread":0.2}"#);
    assert_eq!(last(&calls, "anim.anat.hand"), r#"{"name":"hero","side":"left","pose":{"fist":0.6,"spread":0.2},"limit":65536}"#);
    assert_eq!(show(&mut it, "(get (mano :left) :pose)"), r#"{"fist":0.6,"spread":0.2}"#, "set, then read");
    run(&mut it, r#"(mano :rig "kata_m" :right)"#);
    assert_eq!(last(&calls, "anim.anat.hand"), r#"{"rig":"kata_m","side":"right","limit":65536}"#);
    let count = calls.borrow().len();
    // a stature is in metres
    let e = fails(&mut it, "(skel :stature 175)");
    assert!(e.message.contains(":stature is in METRES") && hint(&e).contains("(skel :stature 1.75)"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(skel :mass 3)").message.contains("KILOGRAMS"));
    let e = fails(&mut it, "(skel :height)");
    assert!(e.message.contains("height") && hint(&e).contains("stature"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(skel :stature 1.7 1.8)").message.contains("one number at a time"));
    assert!(fails(&mut it, "(skel :joint)").message.contains(":joint needs the joint's bone"));
    assert!(fails(&mut it, "(skel :joint :r-elbw)").message.contains("r-elbw is not a bone"));
    assert!(fails(&mut it, "(skel :joint :r-elbow :range [150 0])").message.contains("the lower number first"));
    assert!(fails(&mut it, "(skel :joint :r-elbow :rnge [0 145])").message.contains("there is no option :rnge"));
    assert!(fails(&mut it, "(skel :joint :r-elbow :strength 0)").message.contains("must be above 0"));
    assert!(fails(&mut it, "(skel :rig)").message.contains(":rig needs the rig's name"));
    assert!(fails(&mut it, "(skel-fit :now)").message.contains("takes nothing more"));
    assert!(fails(&mut it, "(mano)").message.contains("the hand comes first"));
    assert!(fails(&mut it, "(mano :both)").message.contains("the hand comes first"));
    assert!(fails(&mut it, "(mano :left :pose 5)").message.contains(":pose is a map of hand shapes"));
    assert!(fails(&mut it, r#"(mano :left :pose {"fist" 6})"#).message.contains("between 0 and 1"));
    assert!(fails(&mut it, "(mano :left :shape 5)").message.contains("there is no option :shape"));
    assert_eq!(calls.borrow().len(), count, "a refused command sends nothing");
    // what the engine refuses reaches the user in its own words
    assert!(fails(&mut it, r#"(skel :rig "nope")"#).message.contains("nope.rig.json"));
    assert!(fails(&mut it, r#"(mano :left :pose {"claw" 0.5})"#).message.contains("claw is not a hand shape"));
}

#[test]
fn a_clip_is_written_to_a_glb() {
    let (mut it, calls) = engine();
    assert_eq!(
        show(&mut it, r#"(export-clip "walk" :to "exports/walk.glb")"#),
        r#"{"path":"exports/walk.glb","frames":21,"bones":143,"gate":{"ok":true,"held":3,"worst":"forearm.R 4.0 deg at frame 12"}}"#
    );
    assert_eq!(last(&calls, "anim.export"), r#"{"clip":"walk","out":"exports/walk.glb","limit":65536}"#);
    run(&mut it, r#"(export-clip "walk" :to "exports/walk_m.glb" :rig "kata_m" :fps 30)"#);
    assert_eq!(last(&calls, "anim.export"), r#"{"clip":"walk","rig":"kata_m","out":"exports/walk_m.glb","fps":30,"limit":65536}"#);
    assert_eq!(show(&mut it, r#"(get (export-clip (clip-file "wave")) :path)"#), r#""exports/wave.glb""#);
    assert_eq!(last(&calls, "anim.export"), r#"{"clip":"wave","limit":65536}"#);
    // a clip made here is sent whole
    run(&mut it, r#"(defclip my_still (beat 0 :pose "idle") (beat 10 :pose "idle"))"#);
    assert_eq!(show(&mut it, r#"(get (export-clip my_still :to "exports/my_still.glb") :path)"#), r#""exports/my_still.glb""#);
    let made = last(&calls, "anim.export");
    assert!(made.starts_with(r#"{"beats":{"#) && made.contains(r#""name":"my_still""#) && made.contains(r#""out":"exports/my_still.glb""#), "{made}");
    let count = sent(&calls, "anim.export").len();
    let e = fails(&mut it, r#"(export-clip "walk" :to "exports/walk.fbx")"#);
    assert!(e.message.contains("ends in .glb") && hint(&e).contains("exports/walk.glb"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, r#"(export-clip "walk" :out "exports/walk.glb")"#).message.contains("there is no option :out"));
    assert!(fails(&mut it, r#"(export-clip "walk" :fps 29.97)"#).message.contains("whole number"));
    assert!(fails(&mut it, "(export-clip 5)").message.contains("expected a clip"));
    assert_eq!(sent(&calls, "anim.export").len(), count);
    assert!(fails(&mut it, r#"(export-clip "ks_smash" :to "exports/ks_smash.glb")"#).message.contains("ks_smash.beats.json"));
}

#[test]
fn the_clock_is_stepped_by_hand_for_a_recording() {
    let (mut it, calls) = engine();
    assert_eq!(show(&mut it, "(anim-clock)"), r#"{"manual":false,"time_s":12.5}"#);
    assert_eq!(last(&calls, "anim.clock"), r#"{"limit":65536}"#);
    assert_eq!(show(&mut it, "(anim-clock :manual #t)"), r#"{"manual":true,"time_s":12.5}"#);
    assert_eq!(last(&calls, "anim.clock"), r#"{"manual":true,"limit":65536}"#);
    // the form of KATA.md: a fraction, as it is written
    assert_eq!(show(&mut it, "(anim-step 1/30)"), r#"{"manual":true,"time_s":12.533333}"#);
    let step = match sent(&calls, "anim.clock").last().and_then(|p| p.get("step").cloned()) {
        Some(Json::Float(x)) => x,
        other => panic!("the step is a number of seconds: {other:?}"),
    };
    assert!((step - 1.0 / 30.0).abs() < 1e-12, "{step}");
    // a number, and a value
    assert_eq!(show(&mut it, "(get (anim-step 0.05) :time_s)"), "12.583333");
    assert_eq!(show(&mut it, "(begin (define dt (/ 1 60.0)) (get (anim-step dt) :time_s))"), "12.6");
    assert_eq!(show(&mut it, "(get (anim-step (* 2 dt)) :time_s)"), "12.633333");
    assert_eq!(show(&mut it, "(get (anim-clock) :time_s)"), "12.633333", "set, then read");
    let count = sent(&calls, "anim.clock").len();
    let e = fails(&mut it, "(anim-step 33)");
    assert!(e.message.contains("the step is in SECONDS") && hint(&e).contains("(anim-step 1/30)"), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, "(anim-step 0)").message.contains("SECONDS"));
    assert!(fails(&mut it, "(anim-step \"a frame\")").message.contains("must be a number"));
    assert!(fails(&mut it, "(anim-clock :manual 1)").message.contains("#t or #f"));
    assert!(fails(&mut it, "(anim-clock :auto #t)").message.contains("there is no option :auto"));
    assert_eq!(sent(&calls, "anim.clock").len(), count);
    // back on real time the engine refuses a step, in its own words
    assert_eq!(show(&mut it, "(get (anim-clock :manual #f) :manual)"), "false");
    assert!(fails(&mut it, "(anim-step 1/30)").message.contains("the clock follows real time"));
}

#[test]
fn a_take_records_a_figure_and_is_then_a_clip() {
    let (mut it, calls) = stage();
    // started: it says that it records, and what was sent is what was said
    assert_eq!(show(&mut it, r#"(get (take "hero" :as "tired_walk" :seconds 2) :state)"#), r#""recording""#);
    let sent_take = last(&calls, "anim.take");
    assert!(sent_take.contains(r#""name":"hero""#) && sent_take.contains(r#""as":"tired_walk""#) && sent_take.contains(r#""seconds":2"#), "{sent_take}");
    assert!(!sent_take.contains("fps") && !sent_take.contains("place"), "what is not said is not sent: {sent_take}");
    // asked after: still recording, then done, with its frames
    assert_eq!(show(&mut it, r#"(get (take-state "tired_walk") :state)"#), r#""recording""#);
    let done = show(&mut it, r#"(take-state "tired_walk")"#);
    assert!(done.contains(r#""state":"done""#) && done.contains(r#""frames":61"#) && done.contains(r#""figure":"hero""#), "{done}");
    // a take that waits answers when it is done; the options go through
    let waited = show(&mut it, r#"(take "hero" :as "t2" :seconds 1 :fps 60 :place #t :wait #t)"#);
    assert!(waited.contains(r#""state":"done""#) && waited.contains(r#""name":"t2""#), "{waited}");
    let started = sent(&calls, "anim.take").iter().map(|p| p.write()).find(|p| p.contains(r#""as":"t2""#) && p.contains("seconds")).unwrap();
    assert!(started.contains(r#""fps":60"#) && started.contains(r#""place":true"#) && !started.contains("wait"), "{started}");
    // the takes there are
    assert_eq!(show(&mut it, "(length (get (takes) :takes))"), "2");
    assert_eq!(show(&mut it, r#"(get (first (get (takes) :takes)) :name)"#), r#""tired_walk""#);
    // a finished take is a clip: it is filmed (and checked, drawn and played) by its name
    let film = show(&mut it, r#"(film "t2" :cells 8 :from 10)"#);
    assert!(film.contains("film_0_60.png") && film.contains(r#""hitch_mm""#) && film.contains(r#""fails""#), "{film}");
    let sent_film = last(&calls, "anim.film");
    assert!(sent_film.contains(r#""clip":"t2""#) && sent_film.contains(r#""cells":8"#) && sent_film.contains(r#""from":10"#), "{sent_film}");
    assert!(show(&mut it, r#"(get (film "walk" :out "films/walk") :film)"#).contains("films/walk/film_0_60.png"));
    // stopped early: what it has is kept
    run(&mut it, r#"(take "hero" :as "t3" :seconds 30)"#);
    assert_eq!(show(&mut it, r#"(get (take "hero" :stop #t) :state)"#), r#""done""#);
    assert!(fails(&mut it, r#"(take "hero" :stop #t)"#).message.contains("is not being recorded"));
    // saved and dropped
    assert_eq!(show(&mut it, r#"(get (save-take "t2") :path)"#), r#""assets/anims/takes/t2.take.json""#);
    assert_eq!(show(&mut it, r#"(get (drop-take "t2") :dropped)"#), "true");
    assert!(fails(&mut it, r#"(take-state "t2")"#).message.contains("there is no take named t2"));
    assert_eq!(show(&mut it, r#"(get (drop-take "t2") :dropped)"#), "false");
    // what is wrong is said, with what to write instead, and nothing is sent
    let count = sent(&calls, "anim.take").len() + sent(&calls, "anim.film").len();
    let e = fails(&mut it, r#"(take "hero" :seconds 2)"#);
    assert!(e.message.contains("needs a name") && hint(&e).contains(r#":as "tired_walk""#), "{} / {}", e.message, hint(&e));
    assert!(fails(&mut it, r#"(take "hero" :as "x")"#).message.contains("how long"));
    assert!(fails(&mut it, r#"(take "hero" :as "x" :seconds 0)"#).message.contains("seconds"));
    assert!(fails(&mut it, r#"(take "hero" :as "x" :seconds 2 :frames 60)"#).message.contains("there is no option :frames"));
    assert!(fails(&mut it, r#"(take "hero" :as "" :seconds 2)"#).message.contains("name is empty"));
    assert!(fails(&mut it, "(film 5)").message.contains("expected a clip"));
    assert!(fails(&mut it, r#"(film "walk" :cels 8)"#).message.contains("there is no option :cels"));
    assert!(fails(&mut it, r#"(film "walk" :cells 1.5)"#).message.contains("whole number"));
    assert_eq!(sent(&calls, "anim.take").len() + sent(&calls, "anim.film").len(), count);
    // the engine's own refusals come through in its words
    assert!(fails(&mut it, r#"(take "hero" :as "walk" :seconds 2)"#).message.contains("there is a clip file named walk already"));
    assert!(fails(&mut it, r#"(take "nobody" :as "x" :seconds 2)"#).message.contains("no figure named nobody"));
    assert!(fails(&mut it, r#"(film "no_such")"#).message.contains("no_such.beats.json"));
}

#[test]
fn the_kata_words_explain_themselves() {
    let (mut it, _) = engine();
    let words = [
        "take", "takes", "take-state", "save-take", "drop-take", "film",
        "figure", "pos", "world", "bone-of", "physics", "physics-state", "push", "physics-reset", "inpaint-target", "inpaint-lock", "inpaint-release",
        "inpaint-targets", "physics-grad", "defgrad-rule", "auto-tune", "muscles", "muscles-save", "muscles-load", "defprop", "cylinder", "capsule", "box", "ball",
        "props", "hand-intent", "hand-state", "steer-phase", "phase-state", "styles", "defstyle", "skel", "skel-fit", "mano", "anat-check", "export-clip",
        "anim-clock", "anim-step", "joint-mod", "descend", "*figure*", "*grad-rate*", "*grad-scale*",
    ];
    for word in words {
        run(&mut it, &format!("(doc '{word})"));
        let text = it.take_output();
        assert!(text.contains(word) && text.len() > 100, "(doc '{word}) printed: {text}");
        // one example each: a form that starts with the word, or uses it
        let shown = if word.starts_with('*') { String::from("(") } else { format!("({word}") };
        assert!(text.contains(&shown), "(doc '{word}) shows no example: {text}");
    }
    run(&mut it, "(help)");
    let help = it.take_output();
    for word in words {
        assert!(help.contains(word), "(help) does not list {word}");
    }
    // the words are the system's own: a definition cannot replace one by accident
    for word in ["pos", "world", "figure", "physics", "push", "box", "ball", "skel", "props", "descend"] {
        assert!(fails(&mut it, &format!("(define {word} 5)")).message.contains("cannot be redefined"), "{word}");
    }
    // the settings can be set
    assert_eq!(show(&mut it, r#"(begin (set! *figure* "fighter") (set! *grad-rate* 0.2) (list *figure* *grad-rate*))"#), r#"["fighter",0.2]"#);
    assert_eq!(show(&mut it, r#"(get (physics-state) :on)"#), "false");
}
