//! Test 4 of the hand-over: the bridge with a stand-in for the engine. A dotted call must produce the
//! exact method name and params; the engine's errors must come back with their code, message and hint.

mod common;

use common::{Calls, engine, engine_with, fails, j, run};
use ea_goal::{HostError, HostErrorKind, Interp, Json};

fn last(calls: &Calls) -> (String, Json) {
    calls.borrow().last().cloned().expect("an engine call was made")
}

fn echo() -> (Interp, Calls) {
    engine_with(|_, params| Ok(params.clone()))
}

/// (rig.describe :rig "mannequin") is the method rig.describe with params {"rig": "mannequin"} plus the reply limit.
#[test]
fn a_dotted_call_sends_the_method_name_and_its_named_arguments() {
    let (mut it, calls) = echo();
    run(&mut it, r#"(rig.describe :rig "mannequin")"#);
    let (method, params) = last(&calls);
    assert_eq!(method, "rig.describe");
    assert_eq!(params.write(), r#"{"rig":"mannequin","limit":65536}"#);
}

/// A call with no arguments still sends a params object.
#[test]
fn a_call_without_arguments_sends_only_the_reply_limit() {
    let (mut it, calls) = echo();
    run(&mut it, "(engine.ping)");
    assert_eq!(last(&calls), (String::from("engine.ping"), j(r#"{"limit":65536}"#)));
}

/// The hand-over's anim.pose example: maps become objects, vectors arrays, keywords strings.
#[test]
fn maps_vectors_and_keywords_become_json() {
    let (mut it, calls) = echo();
    run(&mut it, r#"(anim.pose :rig "mannequin" :targets {:hand.R {:pos [0.35 1.7 -0.2] :space "body"}} :png "scripts/out/pose.png")"#);
    let (method, params) = last(&calls);
    assert_eq!(method, "anim.pose");
    assert_eq!(params.write(), r#"{"rig":"mannequin","targets":{"hand.R":{"pos":[0.35,1.7,-0.2],"space":"body"}},"png":"scripts/out/pose.png","limit":65536}"#);
}

/// Symbols and keywords are sent as their names, lists as arrays, #t and #f as true and false, an inner nil as null.
#[test]
fn every_kind_of_value_has_its_json_form() {
    let (mut it, calls) = echo();
    run(&mut it, r#"(x.y :sym 'idle :kw :walk :list '(1 2 3) :yes #t :no #f :inner [1 nil "s"] :text "a \"q\" \\ b")"#);
    let (_, params) = last(&calls);
    assert_eq!(params.write(), r#"{"sym":"idle","kw":"walk","list":[1,2,3],"yes":true,"no":false,"inner":[1,null,"s"],"text":"a \"q\" \\ b","limit":65536}"#);
}

/// The engine reads counts with as_u64, which silently ignores 22.0: a whole float goes out as an integer, everywhere.
#[test]
fn whole_floats_are_written_as_integers_on_the_wire() {
    let (mut it, calls) = echo();
    run(&mut it, "(x.y :frames 22.0 :ratio 0.5 :nested {:n 3.0 :list [1.0 2.5 -4.0]} :computed (* 2 11.0))");
    let (_, params) = last(&calls);
    assert_eq!(params.write(), r#"{"frames":22,"ratio":0.5,"nested":{"n":3,"list":[1,2.5,-4]},"computed":22,"limit":65536}"#);
}

/// nil as a named argument means "leave this parameter out".
#[test]
fn a_nil_argument_is_left_out() {
    let (mut it, calls) = echo();
    run(&mut it, "(x.y :a nil :b 1)");
    assert_eq!(last(&calls).1.write(), r#"{"b":1,"limit":65536}"#);
}

/// A map given first is the params object; named arguments after it add to it and win.
#[test]
fn a_leading_map_is_merged_with_the_named_arguments() {
    let (mut it, calls) = echo();
    run(&mut it, "(define base {:a 1 :b 2}) (x.y base :b 3 :c 4)");
    let (_, params) = last(&calls);
    assert_eq!(params.get("a"), Some(&Json::Int(1)));
    assert_eq!(params.get("b"), Some(&Json::Int(3)));
    assert_eq!(params.get("c"), Some(&Json::Int(4)));
}

/// The bridge asks for the largest reply the engine allows, unless the caller says otherwise.
#[test]
fn the_reply_limit_is_added_once_and_the_callers_own_wins() {
    let (mut it, calls) = echo();
    run(&mut it, "(x.y :limit 8192)");
    assert_eq!(last(&calls).1.write(), r#"{"limit":8192}"#);
    run(&mut it, "(x.y {:limit 4096})");
    assert_eq!(last(&calls).1.write(), r#"{"limit":4096}"#);
}

/// scene.digest uses "limit" for something else (a marker count), so nothing is added there.
#[test]
fn scene_digest_keeps_its_own_meaning_of_limit() {
    let (mut it, calls) = echo();
    run(&mut it, "(scene.digest)");
    assert_eq!(last(&calls).1.write(), "{}");
    run(&mut it, "(scene.digest :limit 5)");
    assert_eq!(last(&calls).1.write(), r#"{"limit":5}"#);
}

/// The automatic limit can be switched off by the host program.
#[test]
fn the_automatic_limit_can_be_switched_off() {
    let (mut it, calls) = echo();
    it.set_auto_limit(false);
    run(&mut it, r#"(rig.describe :rig "mannequin")"#);
    assert_eq!(last(&calls).1.write(), r#"{"rig":"mannequin"}"#);
}

/// (engine "name" ...) is the same call with the method name as data, so the name can be computed.
#[test]
fn the_engine_function_calls_a_method_by_name() {
    let (mut it, calls) = echo();
    run(&mut it, r#"(engine "rig.describe" {:rig "mannequin"})"#);
    assert_eq!(last(&calls), (String::from("rig.describe"), j(r#"{"rig":"mannequin","limit":65536}"#)));
    run(&mut it, r#"(engine (str "anim." "check") :clip "walk")"#);
    assert_eq!(last(&calls), (String::from("anim.check"), j(r#"{"clip":"walk","limit":65536}"#)));
}

/// The engine's result comes back as Lisp data: objects are maps, arrays vectors, null is nil, integers stay exact.
#[test]
fn the_reply_comes_back_as_lisp_data() {
    let (mut it, _) = engine_with(|_, _| Ok(j(r#"{"pong": true, "n": 3, "f": 1.5, "list": [1, null, "s"], "entity": 4294967311, "path": "D:\\a\\b.png"}"#)));
    let v = run(&mut it, "(engine.ping)");
    assert_eq!(format!("{v}"), r#"{:pong #t :n 3 :f 1.5 :list [1 nil "s"] :entity 4294967311 :path "D:\\a\\b.png"}"#);
    assert_eq!(format!("{}", run(&mut it, "(-> (engine.ping) list 2)")), r#""s""#);
    assert_eq!(format!("{}", run(&mut it, "(nil? (-> (engine.ping) list 1))")), "#t");
}

/// An engine error is a Lisp error that keeps the engine's code, message and hint unchanged, and says where it was raised.
#[test]
fn an_engine_error_keeps_its_code_message_and_hint() {
    let (mut it, _) = engine_with(|m, _| {
        Err(HostError::engine(-32602, format!("no method {m}: rig.map, rig.load, rig.describe, anim.pose, anim.clip.save, anim.check, anim.sheet, anim.play"), "docs/ANIMATION_KIT.md; start with rig.describe {\"rig\": \"mannequin\"}"))
    });
    let e = fails(&mut it, "(define x 1)\n  (anim.nope :clip \"walk\")");
    assert_eq!(e.kind_word(), "engine");
    assert_eq!(e.code, Some(-32602));
    assert_eq!(e.message, "no method anim.nope: rig.map, rig.load, rig.describe, anim.pose, anim.clip.save, anim.check, anim.sheet, anim.play");
    assert_eq!(e.hint.as_deref(), Some("docs/ANIMATION_KIT.md; start with rig.describe {\"rig\": \"mannequin\"}"));
    assert_eq!(e.method.as_deref(), Some("anim.nope"));
    assert_eq!((e.line, e.col), (2, 3));
}

/// try/catch receives the same error as a map: kind, code, message, hint, method.
#[test]
fn a_caught_engine_error_is_a_map_with_the_engines_fields() {
    let (mut it, _) = engine_with(|_, _| Err(HostError::engine(-32602, "clip: a beats name", "start with rig.describe")));
    let v = run(&mut it, "(try (anim.check) (catch e [(-> e kind) (-> e code) (-> e message) (-> e hint) (-> e method)]))");
    assert_eq!(format!("{v}"), r#"["engine" -32602 "clip: a beats name" "start with rig.describe" "anim.check"]"#);
}

/// The reply cap error is special: the method already ran. The message says so, so nobody runs it twice.
#[test]
fn an_over_cap_reply_says_that_the_method_did_run() {
    let (mut it, _) = engine_with(|_, _| Err(HostError::engine(-32001, "reply is 70112 bytes, over the 65536 byte cap", "pass \"limit\": <bytes> (up to 65536) or ask for less")));
    let e = fails(&mut it, r#"(anim.clip.save :name "big")"#);
    assert_eq!(e.code, Some(-32001));
    assert_eq!(e.message, "reply is 70112 bytes, over the 65536 byte cap");
    let hint = e.hint.expect("a hint");
    assert!(hint.starts_with("pass \"limit\": <bytes> (up to 65536) or ask for less"), "{hint}");
    assert!(hint.contains("the method DID run"), "{hint}");
}

/// An empty engine hint is no hint at all.
#[test]
fn an_empty_engine_hint_is_dropped() {
    let (mut it, _) = engine_with(|_, _| Err(HostError::engine(-32600, "no method", "")));
    assert_eq!(fails(&mut it, "(x.y)").hint, None);
}

/// Connection failures have their own kinds, so a script can tell "the engine said no" from "there is no engine".
#[test]
fn connection_failures_have_their_own_kind_words() {
    for (kind, word) in [
        (HostErrorKind::NoServer, "no-server"),
        (HostErrorKind::Gone, "gone"),
        (HostErrorKind::Timeout, "timeout"),
        (HostErrorKind::BadReply, "bad-reply"),
        (HostErrorKind::Io, "io"),
        (HostErrorKind::Unsupported, "unsupported"),
    ] {
        let (mut it, _) = engine_with(move |_, _| Err(HostError::new(kind, "it failed").with_hint("do this")));
        let e = fails(&mut it, "(engine.ping)");
        assert_eq!(e.kind_word(), word);
        assert_eq!(e.message, "it failed");
        assert_eq!(e.hint.as_deref(), Some("do this"));
        let v = run(&mut it, "(try (engine.ping) (catch e (-> e kind)))");
        assert_eq!(format!("{v}"), format!("\"{word}\""));
    }
}

/// With no engine connected at all, a call fails at once with a message that says so.
#[test]
fn with_no_engine_connected_a_call_says_so() {
    let mut it = Interp::new();
    let e = fails(&mut it, "(engine.ping)");
    assert_eq!(e.kind_word(), "unsupported");
    assert_eq!(e.message, "engine.ping: no engine is connected");
    assert!(e.hint.is_some());
}

/// Engine calls take named arguments only; a positional one is refused before anything is sent.
#[test]
fn a_positional_argument_is_refused_with_the_fix() {
    let (mut it, calls) = echo();
    let e = fails(&mut it, r#"(rig.describe "mannequin")"#);
    assert_eq!(e.kind_word(), "arity");
    assert!(e.message.contains("rig.describe") && e.message.contains("named arguments"), "{}", e.message);
    assert!(calls.borrow().is_empty(), "nothing may be sent");
}

/// A name without a value, and a name given twice, are refused before anything is sent.
#[test]
fn a_named_argument_without_a_value_or_given_twice_is_refused() {
    let (mut it, calls) = echo();
    assert!(fails(&mut it, "(x.y :a)").message.contains(":a has no value"));
    assert!(fails(&mut it, "(x.y :a 1 :a 2)").message.contains(":a is given twice"));
    assert!(calls.borrow().is_empty());
}

/// A value that has no JSON form (a function) is refused, and the message names the argument.
#[test]
fn a_value_without_a_json_form_is_refused_and_the_argument_is_named() {
    let (mut it, calls) = echo();
    let e = fails(&mut it, "(x.y :callback (lambda (x) x))");
    assert!(e.message.contains("x.y :callback"), "{}", e.message);
    assert!(calls.borrow().is_empty());
}

/// A dotted name that has a value is an ordinary function, not an engine call.
#[test]
fn a_dotted_name_with_a_value_is_an_ordinary_function() {
    let (mut it, calls) = echo();
    let v = run(&mut it, "(defun my.double (x) (* 2 x)) (my.double 21)");
    assert_eq!(format!("{v}"), "42");
    assert!(calls.borrow().is_empty());
}

/// Reading an engine method as if it were a variable explains that methods are called.
#[test]
fn reading_a_method_name_as_a_variable_explains_itself() {
    let (mut it, _) = echo();
    let e = fails(&mut it, "(list anim.check)");
    assert_eq!(e.kind_word(), "unbound");
    assert!(e.hint.unwrap_or_default().contains("is called, not read"));
}

/// Engine calls work anywhere code runs: inside loops, functions, let, argument lists.
#[test]
fn engine_calls_work_inside_loops_and_functions() {
    let mut n = 0;
    let (mut it, calls) = engine_with(move |_, _| {
        n += 1;
        Ok(Json::Obj(vec![(String::from("n"), Json::Int(n))]))
    });
    let v = run(&mut it, "(defun next () (-> (x.count) n)) (let ((total 0)) (dotimes (i 4) (+! total (next))) (list total (+ (next) (next))))");
    assert_eq!(format!("{v}"), "(10 11)");
    assert_eq!(calls.borrow().len(), 6);
}

/// map and friends are written in Lisp, so a function that calls the engine can be mapped over a list.
#[test]
fn engine_calls_work_inside_map_and_sort() {
    let (mut it, calls) = engine_with(|_, params| Ok(params.get("x").cloned().unwrap_or(Json::Null)));
    let v = run(&mut it, "(map (lambda (x) (x.echo :x (* x 10))) [1 2 3])");
    assert_eq!(format!("{v}"), "[10 20 30]");
    assert_eq!(calls.borrow().len(), 3);
}

/// The stand-in engine of these tests answers like the real one for the methods the vocabulary uses.
#[test]
fn the_standard_stand_in_answers_ping_and_describe() {
    let (mut it, _) = engine();
    assert_eq!(format!("{}", run(&mut it, "(-> (engine.ping) pong)")), "#t");
    assert_eq!(format!("{}", run(&mut it, r#"(-> (rig.describe :rig "mannequin") roles hand.R bone)"#)), r#""RightHand""#);
}
