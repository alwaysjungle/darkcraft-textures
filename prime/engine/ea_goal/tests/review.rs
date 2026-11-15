//! Corner cases found by the independent review of the interpreter: the places of `set!`, forms that
//! evaluate forms, and what happens after a limit error.

use ea_goal::{Error, Interp, Native, Value};

fn show(it: &mut Interp, src: &str) -> String {
    match it.eval_str(src) {
        Ok(v) => format!("{v}"),
        Err(e) => panic!("evaluation failed: [{}] {e}\n--- source ---\n{src}", e.kind_word()),
    }
}

fn fails(it: &mut Interp, src: &str) -> Error {
    match it.eval_str(src) {
        Ok(v) => panic!("expected an error, got {v}\n--- source ---\n{src}"),
        Err(e) => e,
    }
}

#[test]
fn push_appends_to_vectors_lists_and_nested_places() {
    let mut it = Interp::bare();
    assert_eq!(show(&mut it, "(define v [1]) (push! v 2) v"), "[1 2]");
    assert_eq!(show(&mut it, "(define l '(1)) (push! l 2) l"), "(1 2)");
    assert_eq!(show(&mut it, "(define m {:xs [1]}) (push! (-> m xs) 2) m"), "{:xs [1 2]}");
}

#[test]
fn a_failed_append_leaves_the_vector_as_it_was() {
    let mut it = Interp::bare();
    show(&mut it, "(define v [1 2]) (define w v)");
    let e = fails(&mut it, "(set! (-> v (%end) :k) 1)");
    assert_eq!(e.kind_word(), "type", "{e}");
    assert_eq!(show(&mut it, "v"), "[1 2]", "no nil was left behind");
    assert_eq!(show(&mut it, "w"), "[1 2]");
}

#[test]
fn the_end_mark_is_an_ordinary_value_outside_a_place() {
    let mut it = Interp::bare();
    assert_eq!(show(&mut it, "(define x (%end)) (nil? x)"), "#f", "a name defined with it can be read");
    assert_eq!(show(&mut it, "(defun f (&optional a) a) (nil? (f (%end)))"), "#f", "it is an argument like any other");
    let e = fails(&mut it, "(-> [1 2] (%end))");
    assert_eq!(e.kind_word(), "value", "{e}");
}

#[test]
fn the_smallest_whole_number_is_an_index_out_of_range_not_an_append() {
    let mut it = Interp::bare();
    show(&mut it, "(define v [1 2])");
    let e = fails(&mut it, "(set! (-> v (- -9223372036854775807 1)) 9)");
    assert_eq!(e.kind_word(), "value", "{e}");
    assert!(e.message.contains("out of range"), "{e}");
    assert_eq!(show(&mut it, "v"), "[1 2]");
}

#[test]
fn a_sequence_indexed_by_itself_is_a_type_error() {
    let mut it = Interp::bare();
    show(&mut it, "(define v [1 2])");
    let e = fails(&mut it, "(set! (-> v v) 1)");
    assert_eq!(e.kind_word(), "type", "{e}");
    assert!(e.message.contains("read by index"), "{e}");
    assert_eq!(show(&mut it, "v"), "[1 2]");
    // on a map the same word is a key
    assert_eq!(show(&mut it, "(define m {:m 1}) (set! (-> m m) 2) m"), "{:m 2}");
}

static AGAIN: Native = Native::new("again", "(again)", "Test: evaluates a form from inside a form.", 0, 0, |it, _| it.eval_str("(+ 1 2)"));
static DEEPER: Native = Native::new("deeper", "(deeper)", "Test: evaluates a form that calls it again.", 0, 0, |it, _| it.eval_str("(deeper)"));

/// A form evaluated from inside a running form (what `load` does) draws on the same step budget.
#[test]
fn forms_evaluated_inside_a_form_share_its_budget() {
    let mut it = Interp::bare();
    it.add_native(&AGAIN);
    it.set_step_budget(50_000);
    assert_eq!(show(&mut it, "(again)"), "3");
    let started = std::time::Instant::now();
    let e = fails(&mut it, "(while #t (again))");
    assert_eq!(e.kind_word(), "limit", "{e}");
    assert!(started.elapsed().as_secs_f64() < 5.0);
    assert_eq!(show(&mut it, "(+ 1 1)"), "2", "the next form starts with a full budget");
}

#[test]
fn forms_that_evaluate_forms_without_end_are_stopped() {
    let mut it = Interp::bare();
    it.add_native(&DEEPER);
    let e = fails(&mut it, "(deeper)");
    assert_eq!(e.kind_word(), "limit", "{e}");
    assert!(e.message.contains("nested more than 16 deep"), "{e}");
    assert_eq!(show(&mut it, "(+ 1 1)"), "2");
}

/// A limit error runs no `finally`; the image gets one small chance to put its own state back.
#[test]
fn the_image_can_tidy_up_after_a_limit_error() {
    let mut it = Interp::bare();
    show(&mut it, r#"(define %building nil) (defun %on-limit () (set! %building nil))"#);
    let e = fails(&mut it, r#"(begin (set! %building "a clip") (while #t 1))"#);
    assert_eq!(e.kind_word(), "limit", "{e}");
    assert_eq!(show(&mut it, "%building"), "nil");
    // an ordinary error does not call it
    show(&mut it, r#"(set! %building "kept")"#);
    fails(&mut it, "(car 5)");
    assert_eq!(show(&mut it, "%building"), "\"kept\"");
    // a hook that runs away itself cannot hang the listener
    show(&mut it, "(defun %on-limit () (while #t 1))");
    let started = std::time::Instant::now();
    fails(&mut it, "(while #t 1)");
    assert!(started.elapsed().as_secs_f64() < 5.0);
    assert_eq!(show(&mut it, "(+ 1 1)"), "2");
    let _ = Value::Nil;
}
