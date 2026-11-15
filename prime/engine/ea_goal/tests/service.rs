//! The Lisp on its own thread (stage B's foundation): a host program evaluates code in a persistent
//! world and answers the engine calls the code makes.

mod common;

use common::{j, standard_reply};
use ea_goal::{HostError, HostErrorKind, Json, Native, Reply, Service};

/// Drives one evaluation to its end, answering engine calls with the stand-in engine. Returns the result
/// and the calls that were made.
fn drive(service: &mut Service, code: &str) -> (Json, Vec<(String, Json)>) {
    let mut calls = Vec::new();
    let mut reply = service.eval(code, None);
    loop {
        match reply {
            Reply::Call { method, params } => {
                let answer = standard_reply(&method, &params);
                calls.push((method, params));
                reply = service.resume(answer);
            }
            Reply::Done(result) => return (result, calls),
        }
    }
}

/// A value comes back as {"value": ...}.
#[test]
fn a_value_comes_back_as_json() {
    let mut s = Service::start().expect("the Lisp thread starts");
    assert_eq!(drive(&mut s, "(+ 1 2)").0, j(r#"{"value": 3}"#));
    assert_eq!(drive(&mut s, r#"{:a [1 2.5 "x"] :b nil}"#).0, j(r#"{"value": {"a": [1, 2.5, "x"], "b": null}}"#));
}

/// Definitions live as long as the service: the world is persistent between evaluations.
#[test]
fn the_world_persists_between_evaluations() {
    let mut s = Service::start().expect("start");
    drive(&mut s, "(defun twice (x) (* 2 x)) (define n 20)");
    assert_eq!(drive(&mut s, "(set! n (+ n 1)) (twice n)").0, j(r#"{"value": 42}"#));
    assert_eq!(drive(&mut s, "n").0, j(r#"{"value": 21}"#));
}

/// An engine call made by the Lisp reaches the host as a method name and params; the answer flows back in.
#[test]
fn an_engine_call_is_handed_to_the_host_and_its_answer_comes_back() {
    let mut s = Service::start().expect("start");
    let reply = s.eval(r#"(-> (rig.describe :rig "mannequin") leg_m)"#, None);
    let Reply::Call { method, params } = reply else { panic!("expected a call, got {reply:?}") };
    assert_eq!(method, "rig.describe");
    assert_eq!(params.write(), r#"{"rig":"mannequin"}"#, "inside the engine no reply limit is added");
    assert!(s.is_waiting());
    let reply = s.resume(standard_reply(&method, &params));
    assert_eq!(reply, Reply::Done(j(r#"{"value": 0.93}"#)));
    assert!(!s.is_waiting());
}

/// Several calls in one evaluation, also from inside loops and the vocabulary.
#[test]
fn many_calls_in_one_evaluation() {
    let mut s = Service::start().expect("start");
    let (result, calls) = drive(&mut s, r#"
      (defclip hi (:units "leg") (beat 0 :pose "idle") (after 20 (target hand.R :dir [0 1 0] :reach 0.7 :space "rig:upperarm.R")))
      (-> (check hi) score)"#);
    assert_eq!(result, j(r#"{"value": 96.4}"#));
    let methods: Vec<&str> = calls.iter().map(|(m, _)| m.as_str()).collect();
    assert_eq!(methods, ["rig.describe", "anim.check"]);
}

/// A failing form comes back as {"error": {...}} with kind, message, hint and place; the world stays usable.
#[test]
fn an_error_comes_back_as_json_and_the_world_survives() {
    let mut s = Service::start().expect("start");
    let (result, _) = drive(&mut s, "(define ok 1)\n(car 5)");
    let e = result.get("error").expect("an error");
    assert_eq!(e.get("kind"), Some(&Json::Str(String::from("type"))));
    assert_eq!(e.get("line"), Some(&Json::Int(2)));
    assert!(e.get("message").is_some() && result.get("value").is_none());
    assert_eq!(drive(&mut s, "ok").0, j(r#"{"value": 1}"#));
}

/// An engine error is a Lisp error with the engine's code, message and hint; try/catch can handle it.
#[test]
fn an_engine_error_reaches_the_lisp() {
    let mut s = Service::start().expect("start");
    let (result, _) = drive(&mut s, r#"(anim.check :clip "nope")"#);
    let e = result.get("error").expect("an error");
    assert_eq!(e.get("kind"), Some(&Json::Str(String::from("engine"))));
    assert_eq!(e.get("code"), Some(&Json::Int(-32602)));
    assert_eq!(e.get("method"), Some(&Json::Str(String::from("anim.check"))));
    let (result, _) = drive(&mut s, r#"(try (anim.check :clip "nope") (catch e (-> e code)))"#);
    assert_eq!(result, j(r#"{"value": -32602}"#));
}

/// What the code prints is returned next to the value.
#[test]
fn printed_text_is_returned() {
    let mut s = Service::start().expect("start");
    assert_eq!(drive(&mut s, r#"(print "frame" 12) 7"#).0, j(r#"{"value": 7, "printed": "frame 12\n"}"#));
}

/// The step budget inside a host is small, so a runaway form cannot stall the host for long; it can be raised per call.
#[test]
fn the_step_budget_protects_the_host() {
    let mut s = Service::start().expect("start");
    let started = std::time::Instant::now();
    let (result, _) = drive(&mut s, "(while #t 1)");
    assert!(started.elapsed().as_secs_f64() < 1.0, "an endless loop must stop quickly inside a host");
    assert_eq!(result.get("error").and_then(|e| e.get("kind")), Some(&Json::Str(String::from("limit"))));
    let Reply::Done(result) = s.eval("(let ((n 0)) (dotimes (i 300000) (set! n (+ n i))) n)", Some(50_000_000)) else { panic!("no calls expected") };
    assert_eq!(result, j(r#"{"value": 44999850000}"#));
    let Reply::Done(result) = s.eval("(let ((n 0)) (dotimes (i 300000) (set! n (+ n i))) n)", Some(1000)) else { panic!("no calls expected") };
    assert!(result.get("error").is_some());
}

/// reset throws the world away.
#[test]
fn reset_starts_a_fresh_world() {
    let mut s = Service::start().expect("start");
    drive(&mut s, "(define a 1)");
    assert_eq!(s.reset(), Reply::Done(j(r#"{"reset": true}"#)));
    assert!(drive(&mut s, "a").0.get("error").is_some());
}

/// A new evaluation while a call is unanswered first ends the old evaluation; nothing hangs and nothing leaks across.
#[test]
fn a_new_evaluation_abandons_an_unanswered_call() {
    let mut s = Service::start().expect("start");
    let reply = s.eval("(define first-part 1) (engine.ping) (define second-part 2)", None);
    assert!(matches!(reply, Reply::Call { .. }));
    let (result, _) = drive(&mut s, "(list first-part (try second-part (catch e 'not-defined)))");
    assert_eq!(result, j(r#"{"value": [1, "not-defined"]}"#));
}

/// The host may fail a call with any kind of host error; the Lisp sees that kind.
#[test]
fn the_host_can_refuse_a_method() {
    let mut s = Service::start().expect("start");
    let reply = s.eval("(try (script.run :ops \"x\") (catch e [(-> e kind) (-> e message)]))", None);
    let Reply::Call { method, .. } = reply else { panic!("a call") };
    let reply = s.resume(Err(HostError::new(HostErrorKind::Unsupported, format!("{method} takes more than one frame; call it directly, not from Lisp"))));
    assert_eq!(reply, Reply::Done(j(r#"{"value": ["unsupported", "script.run takes more than one frame; call it directly, not from Lisp"]}"#)));
}

/// The handle can be moved to another thread and kept behind a Mutex: that is what a static in the engine needs.
#[test]
fn the_handle_can_live_behind_a_mutex_on_any_thread() {
    let service = std::sync::Arc::new(std::sync::Mutex::new(Service::start().expect("start")));
    let other = service.clone();
    std::thread::spawn(move || {
        let mut s = other.lock().expect("lock");
        assert_eq!(drive(&mut s, "(define from-thread 5)").0.get("value"), Some(&Json::Int(5)));
    })
    .join()
    .expect("the thread ends");
    let mut s = service.lock().expect("lock");
    assert_eq!(drive(&mut s, "(* from-thread 2)").0, j(r#"{"value": 10}"#));
}

// ---- added after the independent review -------------------------------------------------------------------

/// However the code catches the failed call and tries again, an abandoned evaluation ends, and the next
/// request gets its own answer (not a late one of the evaluation before it).
#[test]
fn an_abandoned_evaluation_that_keeps_calling_still_ends() {
    let mut s = Service::start().expect("start");
    let reply = s.eval("(define tries 0) (while #t (try (engine.ping) (catch e (set! tries (+ tries 1)))))", None);
    assert!(matches!(reply, Reply::Call { .. }));
    let (result, calls) = drive(&mut s, "(> tries 10000)");
    assert_eq!(result, j(r#"{"value": true}"#), "it ran until its step budget ended");
    assert!(calls.is_empty());
    assert!(!s.is_stopped() && !s.is_waiting());
    assert_eq!(drive(&mut s, "(-> (engine.ping) pong)").0, j(r#"{"value": true}"#), "engine calls work again afterwards");
}

static BOOM: Native = Native::new("boom", "(boom)", "Test: a fault inside a built-in.", 0, 0, |_, _| panic!("a fault inside a built-in (this test expects it)"));

/// A fault inside the interpreter costs the world it happened in, not the thread: the host is told, and
/// the next evaluation finds a fresh world with the host's own words in it.
#[test]
fn a_fault_inside_the_lisp_does_not_take_the_thread_down() {
    let mut s = Service::start_with(|it| {
        it.add_native(&BOOM);
    })
    .expect("start");
    drive(&mut s, "(define kept 1)");
    let (result, _) = drive(&mut s, "(boom)");
    assert_eq!(result.get("error").and_then(|e| e.get("kind")).and_then(|k| k.as_str()), Some("internal"), "{}", result.write());
    assert!(!s.is_stopped());
    assert_eq!(drive(&mut s, "(try kept (catch e 'gone))").0, j(r#"{"value": "gone"}"#));
    assert!(drive(&mut s, "(boom)").0.get("error").is_some(), "the host's words are in the fresh world too");
    assert_eq!(drive(&mut s, "(+ 1 2)").0, j(r#"{"value": 3}"#));
}
