//! GOAL.md Part 1, sections 1.3 (true and false), 1.4 (definitions), 1.5 (variables) and 1.6 (control).
//! Black-box: written from the specification only, through `Interp::bare()` and `eval_str`.
#![allow(dead_code, unused_macros, unused_imports)]

use ea_goal::{Error, Interp, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::time::Duration;

// ------------------------------------------------------------------ helpers

fn me() -> String {
    std::thread::current().name().unwrap_or("?").to_string()
}

/// One line, clipped, for failure messages.
fn one(s: &str) -> String {
    let flat = s.replace('\r', "\\r").replace('\n', "\\n");
    if flat.chars().count() > 240 {
        let head: String = flat.chars().take(240).collect();
        format!("{}...[{} chars]", head, flat.chars().count())
    } else {
        flat
    }
}

fn show(e: &Error) -> String {
    format!(
        "[{}] {} (hint: {}) @{}:{}",
        e.kind_word(),
        one(&e.message),
        one(&e.hint.clone().unwrap_or_default()),
        e.line,
        e.col
    )
}

/// Evaluates `src` in a fresh interpreter; panics with the error text if it fails, else gives the printed value.
fn ok(src: &str) -> String {
    let mut it = Interp::bare();
    match it.eval_str(src) {
        Ok(v) => format!("{}", v),
        Err(e) => panic!("FAIL[{}] unexpected error | {} | {}", me(), one(src), show(&e)),
    }
}

/// Evaluates `src` in a fresh interpreter; panics if it succeeds, else gives the error.
fn err(src: &str) -> Error {
    let mut it = Interp::bare();
    match it.eval_str(src) {
        Ok(v) => panic!("FAIL[{}] expected an error | {} | got value {}", me(), one(src), one(&format!("{}", v))),
        Err(e) => e,
    }
}

fn kind(src: &str) -> String {
    err(src).kind_word().to_string()
}

fn is(src: &str, want: &str) {
    let got = ok(src);
    if got != want {
        panic!("FAIL[{}] value | {} | got {} | want {}", me(), one(src), one(&got), one(want));
    }
}

/// The kind word is one of `want` ("a|b", "*" for any) and message plus hint hold every needle.
fn is_kind(src: &str, want: &str, needles: &[&str]) {
    let e = err(src);
    let k = e.kind_word().to_string();
    if want != "*" && !want.split('|').any(|w| w == k) {
        panic!("FAIL[{}] kind | {} | got {} | want [{}]", me(), one(src), show(&e), want);
    }
    let text = format!("{} {}", e.message, e.hint.clone().unwrap_or_default());
    for n in needles {
        if !text.contains(n) {
            panic!("FAIL[{}] text | {} | got {} | lacks {:?}", me(), one(src), show(&e), n);
        }
    }
}

type Outcome = Result<String, (String, String, u64, u64)>;

fn eval_once(src: &str) -> Outcome {
    let mut it = Interp::bare();
    match it.eval_str(src) {
        Ok(v) => Ok(format!("{}", v)),
        Err(e) => Err((e.kind_word().to_string(), e.message.clone(), e.line as u64, e.col as u64)),
    }
}

/// Runs `f` on its own thread so that a hang or a panic becomes a failed test, not a stuck binary.
fn guarded<T: Send + 'static>(secs: u64, what: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let name = me();
    let (tx, rx) = mpsc::channel();
    let handle = std::thread::Builder::new()
        .name(name.clone())
        .spawn(move || { let _ = tx.send(f()); })
        .expect("spawn");
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(v) => {
            let _ = handle.join();
            v
        }
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("FAIL[{}] HANG no result after {} s | {}", name, secs, one(what)),
        Err(mpsc::RecvTimeoutError::Disconnected) => panic!("FAIL[{}] PANIC inside the interpreter | {}", name, one(what)),
    }
}

/// Every input gives a value or an ordinary error (kind not `internal`, a message, a line and a column),
/// never a panic or a hang. `want`: "" = a value is fine too; "a|b" or "*" = must be an error of such a kind.
fn all_clean(srcs: &[&str], want: &str) {
    let list: Vec<String> = srcs.iter().map(|s| s.to_string()).collect();
    let want = want.to_string();
    let problems: Vec<String> = guarded(120, "a batch of hostile inputs", move || {
        let mut problems = Vec::new();
        for s in &list {
            match catch_unwind(AssertUnwindSafe(|| eval_once(s))) {
                Err(_) => problems.push(format!("PANIC inside the interpreter | {}", one(s))),
                Ok(Ok(v)) => {
                    if !want.is_empty() {
                        problems.push(format!("expected a [{}] error | {} | got value {}", want, one(s), one(&v)));
                    }
                }
                Ok(Err((k, m, l, c))) => {
                    let shown = format!("[{}] {} @{}:{}", k, one(&m), l, c);
                    if k == "internal" || k.is_empty() {
                        problems.push(format!("INTERNAL | {} | {}", one(s), shown));
                    } else if m.trim().is_empty() {
                        problems.push(format!("EMPTY message | {} | {}", one(s), shown));
                    } else if l == 0 || c == 0 || l as usize > s.lines().count() + 1 {
                        problems.push(format!("NOPOS no line or column, or a line outside the text | {} | {}", one(s), shown));
                    } else if !want.is_empty() && want != "*" && !want.split('|').any(|w| w == k) {
                        problems.push(format!("kind | {} | got {} | want [{}]", one(s), shown, want));
                    }
                }
            }
        }
        problems
    });
    if !problems.is_empty() {
        let n = problems.len();
        let lines: Vec<String> = problems.iter().take(14).map(|p| format!("FAIL[{}] {}", me(), p)).collect();
        panic!("{}\nFAIL[{}] ({} problems in this batch)", lines.join("\n"), me(), n);
    }
}

macro_rules! val {
    ($( $(#[$m:meta])* $name:ident : $src:expr => $want:expr ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is($src, $want); } )*
    };
}
macro_rules! bad {
    ($( $(#[$m:meta])* $name:ident : $src:expr => $kind:literal $([ $($needle:expr),* ])? ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is_kind($src, $kind, &[ $($($needle),*)? ]); } )*
    };
}

const COUNTER: &str = "(define make-counter (lambda () (let ((n 0)) (lambda () (set! n (+ n 1)) n))))";

// ------------------------------------------------------------------ 1.3 true and false

val! {
    /// 1.3: 0 is true
    truth_zero_is_true: "(if 0 'yes 'no)" => "yes";
    /// 1.3: 0.0 is true
    truth_float_zero_is_true: "(if 0.0 'yes 'no)" => "yes";
    /// 1.3: the empty string is true
    truth_empty_string_is_true: r#"(if "" 'yes 'no)"# => "yes";
    /// 1.3: the empty list is true
    truth_empty_list_is_true: "(if '() 'yes 'no)" => "yes";
    /// 1.3: the empty vector is true
    truth_empty_vector_is_true: "(if [] 'yes 'no)" => "yes";
    /// 1.3: everything else is true, the empty map too
    truth_empty_map_is_true: "(if {} 'yes 'no)" => "yes";
    /// 1.3: #f is false
    truth_false_is_false: "(if #f 'yes 'no)" => "no";
    /// 1.3: nil is false
    truth_nil_is_false: "(if nil 'yes 'no)" => "no";
    /// 1.3: null? tests for the empty list
    truth_null_test_finds_the_empty_list: "(list (null? '()) (null? '(1)))" => "(#t #f)";
    /// 1.3: empty? tests for the empty list
    truth_empty_test_finds_the_empty_list: "(list (empty? '()) (empty? '(1)))" => "(#t #f)";
    /// 1.3: zero? tests a number
    truth_zero_test_finds_zero: "(list (zero? 0) (zero? 5))" => "(#t #f)";
    /// 1.3: `not` of a true value such as 0 is #f
    truth_not_of_zero_is_false: "(not 0)" => "#f";
    /// 1.3: `when` runs its body for an empty string
    truth_when_runs_for_an_empty_string: r#"(when "" 'ran)"# => "ran";
}

// ------------------------------------------------------------------ 1.4 definitions

val! {
    /// 1.4: define returns the value
    define_returns_the_value: "(define x 5)" => "5";
    /// 1.4: define makes a variable
    define_makes_a_variable: "(define x 5) x" => "5";
    /// 1.4: with three parts the middle one is a doc string and the last the value
    define_with_doc_string_takes_the_last_part_as_value: r#"(define x "the answer" 42) x"# => "42";
    /// 1.4: with two parts a string is the value, not a doc string
    define_with_two_parts_can_hold_a_string: r#"(define s "hello") s"# => r#""hello""#;
    /// 1.4: define replaces an existing global
    define_replaces_an_earlier_value: "(define x 1) (define x 2) x" => "2";
    /// 1.4: define makes a GLOBAL also when written inside a function
    define_inside_a_function_makes_a_global: "(defun f () (define g 7) 0) (f) g" => "7";
    /// 1.4: define makes a GLOBAL also when written inside a let
    define_inside_let_makes_a_global: "(let ((a 1)) (define b (+ a 1))) b" => "2";
    /// 1.4: define inside a let makes the global, it does not change the local of the same name
    define_inside_let_leaves_the_local_alone: "(let ((x 1)) (define x 2) x)" => "1";
    /// 1.4: defconstant makes a global
    defconstant_defines_a_global: "(defconstant LIMIT 5) LIMIT" => "5";
    /// 1.4: defun returns the function
    defun_returns_the_function: "(defun sq (x) (* x x))" => "#<function sq>";
    /// 1.4: the value of the last body form is the result
    defun_result_is_the_last_body_form: "(defun f (x) 1 2 (* x 3)) (f 2)" => "6";
    /// 1.4: the doc string is optional and is not the result
    defun_doc_string_is_skipped: r#"(defun f (x) "Triples x." (* x 3)) (f 2)"# => "6";
    /// 1.4: a body of a single string is the result, not a doc string
    defun_body_of_one_string_is_the_result: r#"(defun f () "only") (f)"# => r#""only""#;
    /// 1.4: a user function can be defined again
    defun_can_be_redefined: "(defun f () 1) (defun f () 2) (f)" => "2";
    /// 1.4: a global function can call itself
    defun_can_call_itself: "(defun fact (n) (if (< n 2) 1 (* n (fact (- n 1))))) (fact 10)" => "3628800";
    /// 1.4: defun defines a GLOBAL function also when written inside a function
    defun_inside_a_function_defines_a_global_function: "(defun outer () (defun inner () 5) 0) (outer) (inner)" => "5";
    /// 1.4: lambda is a function value
    lambda_is_a_function_value: "((lambda (x y) (+ x y)) 1 2)" => "3";
    /// 1.4: the value of the last body form of a lambda is the result
    lambda_result_is_the_last_body_form: "((lambda () 1 2 3))" => "3";
    /// 1.4: a lambda can read the local variables around it
    lambda_reads_the_locals_around_it: "(define add-n (lambda (n) (lambda (x) (+ x n)))) ((add-n 5) 1)" => "6";
    /// 1.4: a lambda can set! the local variables around it
    lambda_sets_the_locals_around_it: &[COUNTER, "(define c (make-counter)) (c) (c) (c)"].concat() => "3";
    /// 1.4: two closures made by the same code keep separate locals
    lambda_closures_keep_separate_locals: &[COUNTER, "(define c1 (make-counter)) (define c2 (make-counter)) (c1) (c1) (list (c1) (c2))"].concat() => "(3 1)";
    /// 1.4: a macro receives its argument forms unevaluated
    defmacro_receives_forms_unevaluated: "(defmacro as-data (x) (list 'quote x)) (as-data (+ 1 2))" => "(+ 1 2)";
    /// 1.4: the form a macro returns is evaluated in its place
    defmacro_result_is_evaluated_in_place: "(defmacro add1 (x) (list '+ x 1)) (add1 (* 2 3))" => "7";
    /// 1.4: a macro may have a doc string
    defmacro_doc_string_is_skipped: r#"(defmacro add1 (x) "Adds one." (list '+ x 1)) (add1 2)"# => "3";
}

bad! {
    /// 1.4: a constant cannot be changed with set!
    defconstant_refuses_set: "(defconstant LIMIT 5) (set! LIMIT 6)" => "*";
    /// 1.4: a constant cannot be changed with define
    defconstant_refuses_define: "(defconstant LIMIT 5) (define LIMIT 6)" => "*";
}

/// 1.4: a constant keeps its value after a refused set! and a refused define
#[test]
fn defconstant_keeps_its_value_after_refused_changes() {
    let mut it = Interp::bare();
    let _ = it.eval_str("(defconstant LIMIT 5)");
    let a = it.eval_str("(set! LIMIT 6)").is_err();
    let b = it.eval_str("(define LIMIT 7)").is_err();
    let v = it.eval_str("LIMIT").map(|v| format!("{}", v)).unwrap_or_else(|e| show(&e));
    if !(a && b && v == "5") {
        panic!("FAIL[{}] value | defconstant LIMIT, then set! and define | set! refused: {}, define refused: {}, LIMIT = {} | want both refused and 5", me(), a, b, v);
    }
}

/// 1.4 + 1.11: a lambda prints as a function
#[test]
fn lambda_prints_as_a_function() {
    let s = ok("(lambda (x) x)");
    if !(s.starts_with("#<function") && s.ends_with('>')) {
        panic!("FAIL[{}] value | (lambda (x) x) | got {} | want #<function ...>", me(), s);
    }
}

// ------------------------------------------------------------------ 1.4 parameter lists

val! {
    /// 1.4: (x float) accepts an integer and turns it into a float
    param_typed_float_turns_an_integer_into_a_float: "(defun chk ((x float)) x) (chk 2)" => "2.0";
    /// 1.4: (x float) keeps a float
    param_typed_float_keeps_a_float: "(defun chk ((x float)) x) (chk 2.5)" => "2.5";
    /// 1.4: (x int) accepts a whole float such as 22.0 and turns it into 22
    param_typed_int_turns_a_whole_float_into_an_integer: "(defun chk ((x int)) x) (chk 22.0)" => "22";
    /// 1.4: (x int) keeps an integer
    param_typed_int_keeps_an_integer: "(defun chk ((x int)) x) (chk 7)" => "7";
    /// 1.4: (x number) changes nothing
    param_typed_number_changes_nothing: "(defun chk ((x number)) x) (list (chk 2) (chk 2.0))" => "(2 2.0)";
    /// 1.4: (x object) accepts anything and changes nothing
    param_typed_object_accepts_anything_unchanged: r#"(defun chk ((x object)) x) (list (chk 1) (chk 2.0) (chk "a") (chk nil) (chk '(1)))"# => r#"(1 2.0 "a" nil (1))"#;
    /// 1.4: (x string) accepts a string
    param_typed_string_accepts_a_string: r#"(defun chk ((x string)) x) (chk "a")"# => r#""a""#;
    /// 1.4: (x symbol) accepts a symbol
    param_typed_symbol_accepts_a_symbol: "(defun chk ((x symbol)) x) (chk 'a)" => "a";
    /// 1.4: (x keyword) accepts a keyword
    param_typed_keyword_accepts_a_keyword: "(defun chk ((x keyword)) x) (chk :a)" => ":a";
    /// 1.4: (x boolean) accepts #t and #f
    param_typed_boolean_accepts_true_and_false: "(defun chk ((x boolean)) x) (list (chk #t) (chk #f))" => "(#t #f)";
    /// 1.4: (x list) accepts a list, also the empty one
    param_typed_list_accepts_a_list: "(defun chk ((x list)) x) (list (chk '(1 2)) (chk '()))" => "((1 2) ())";
    /// 1.4: (x vector) accepts a vector
    param_typed_vector_accepts_a_vector: "(defun chk ((x vector)) x) (chk [1 2])" => "[1 2]";
    /// 1.4: (x seq) accepts a list or a vector
    param_typed_seq_accepts_list_and_vector: "(defun chk ((x seq)) x) (list (chk '(1)) (chk [2]))" => "((1) [2])";
    /// 1.4: (x map) accepts a map
    param_typed_map_accepts_a_map: "(defun chk ((x map)) x) (chk {:a 1})" => "{:a 1}";
    /// 1.4: (x function) accepts a built-in function and a lambda
    param_typed_function_accepts_builtin_and_lambda: "(defun chk ((x function)) (x 1)) (list (chk 1+) (chk (lambda (n) (* n 10))))" => "(2 10)";
    /// 1.4: typed parameters work in lambda too
    param_typed_works_in_lambda: "((lambda ((x float)) x) 3)" => "3.0";
    /// 1.4: typed and plain parameters mix
    param_typed_and_plain_mix: "(defun chk (a (b int) c) (list a b c)) (chk 1 2.0 3)" => "(1 2 3)";
    /// 1.4: an &optional argument without a default is nil when left out
    param_optional_without_default_is_nil: "(defun f (a &optional b) (list a b)) (f 1)" => "(1 nil)";
    /// 1.4: an &optional argument takes the value that is passed
    param_optional_takes_a_passed_value: "(defun f (a &optional b) (list a b)) (f 1 2)" => "(1 2)";
    /// 1.4: an &optional argument with a default uses it when left out
    param_optional_default_is_used: "(defun f (a &optional (b 10)) (list a b)) (f 1)" => "(1 10)";
    /// 1.4: a passed value beats the default
    param_optional_default_is_overridden: "(defun f (a &optional (b 10)) (list a b)) (f 1 2)" => "(1 2)";
    /// 1.4: several optional arguments follow one &optional marker
    param_optional_several_after_one_marker: "(defun f (&optional a (b 2) c) (list a b c)) (list (f) (f 7 8 9))" => "((nil 2 nil) (7 8 9))";
    /// 1.4: a &key argument without a default is nil when left out
    param_key_without_default_is_nil: "(defun f (a &key b) (list a b)) (f 1)" => "(1 nil)";
    /// 1.4: a &key argument is passed as :k value after the positional ones
    param_key_is_passed_by_name: "(defun f (a &key b) (list a b)) (f 1 :b 2)" => "(1 2)";
    /// 1.4: a &key argument with a default uses it, or the passed value
    param_key_default_is_used_or_overridden: "(defun f (&key (size 3)) size) (list (f) (f :size 9))" => "(3 9)";
    /// 1.4: named arguments may come in any order
    param_keys_come_in_any_order: "(defun f (a &key b (c 3)) (list a b c)) (f 1 :c 5 :b 2)" => "(1 2 5)";
    /// 1.4: every name after &key is a key until the next & marker
    param_every_name_after_key_is_a_key: "(defun f (&key a b c) (list a b c)) (f :c 3 :a 1)" => "(1 nil 3)";
    /// 1.4: writing &key again before each one, as in GOAL, also works
    param_key_marker_may_be_repeated: "(defun f (&key a &key (b 2)) (list a b)) (f :b 5 :a 1)" => "(1 5)";
    /// 1.4: &rest takes all remaining positional arguments as a list
    param_rest_collects_the_remaining_arguments: "(defun f (a &rest r) r) (f 1 2 3)" => "(2 3)";
    /// 1.4: &rest is the empty list when nothing remains
    param_rest_is_empty_when_nothing_remains: "(defun f (a &rest r) r) (f 1)" => "()";
    /// 1.4: &keys takes the named arguments that are not listed after &key, as a map
    param_keys_map_collects_unlisted_names: "(defun f (&key a &keys m) (list a m)) (f :a 1 :b 2 :c 3)" => "(1 {:b 2 :c 3})";
    /// 1.4: &keys is an empty map when no named argument is passed
    param_keys_map_is_empty_without_named_arguments: "(defun g (&keys m) m) (g)" => "{}";
    /// 1.4: &keys alone takes every named argument
    param_keys_map_alone_takes_every_named_argument: "(defun g (&keys m) m) (g :x 1 :y 2)" => "{:x 1 :y 2}";
    /// 1.4: default forms are evaluated at call time
    param_default_is_evaluated_at_call_time: "(define n 1) (defun f (&optional (x n)) x) (set! n 5) (f)" => "5";
    /// 1.4: a default form may use an earlier parameter
    param_default_may_use_an_earlier_parameter: "(defun f (a &optional (b (* a 2))) (list a b)) (f 3)" => "(3 6)";
    /// 1.4: defaults are evaluated left to right, each seeing the ones before
    param_key_defaults_run_left_to_right: "(defun f (a &key (b (+ a 1)) (c (+ b 1))) (list a b c)) (list (f 1) (f 1 :b 10))" => "((1 2 3) (1 10 11))";
    /// 1.4: a default form is not evaluated when the argument is passed
    param_default_is_not_evaluated_when_passed: r#"(defun f (&optional (x (error "not needed"))) x) (f 1)"# => "1";
    /// 1.4: a function without &key and &keys treats keywords as ordinary positional values
    param_keywords_are_positional_without_key: "(defun f (a b) (list a b)) (f :x 1)" => "(:x 1)";
    /// 1.4: keywords land in &rest when the function has no &key
    param_keywords_land_in_rest_without_key: "(defun f (&rest r) r) (f :a 1)" => "(:a 1)";
    /// 1.4: lambda takes &key like defun
    param_key_works_in_lambda: "((lambda (a &key (b 2)) (+ a b)) 1 :b 5)" => "6";
    /// 1.4: defmacro takes &rest like defun
    param_rest_works_in_defmacro: "(defmacro my-when (test &rest body) `(if ,test (begin ,@body) #f)) (my-when #t 1 2)" => "2";
    /// 1.4: positional, optional and named arguments combine
    param_optional_then_key_combine: "(defun f (a &optional (b 2) &key (c 3)) (list a b c)) (f 1 5 :c 9)" => "(1 5 9)";
    /// 1.4: required, optional and rest combine
    param_optional_then_rest_combine: "(defun f (a &optional (b 2) &rest r) (list a b r)) (list (f 1) (f 1 5 6 7))" => "((1 2 ()) (1 5 (6 7)))";
}

bad! {
    /// 1.4: a wrong type is an error that names the function and the argument (int given a fraction)
    param_typed_int_refuses_a_fractional_float: "(defun scale-by ((factor int)) factor) (scale-by 22.5)" => "type" ["scale-by", "factor"];
    /// 1.4: a wrong type is an error that names the function and the argument (int given a string)
    param_typed_int_refuses_a_string: r#"(defun scale-by ((factor int)) factor) (scale-by "2")"# => "type" ["scale-by", "factor"];
    /// 1.4: a wrong type is an error that names the function and the argument (float given a string)
    param_typed_float_refuses_a_string: r#"(defun area ((radius float)) radius) (area "big")"# => "type" ["area", "radius"];
    /// 1.4: (x number) refuses a string
    param_typed_number_refuses_a_string: r#"(defun chk ((x number)) x) (chk "1")"# => "type";
    /// 1.4: (x string) refuses a symbol
    param_typed_string_refuses_a_symbol: "(defun chk ((x string)) x) (chk 'a)" => "type";
    /// 1.4: (x symbol) refuses a string
    param_typed_symbol_refuses_a_string: r#"(defun chk ((x symbol)) x) (chk "a")"# => "type";
    /// 1.4: (x keyword) refuses a symbol
    param_typed_keyword_refuses_a_symbol: "(defun chk ((x keyword)) x) (chk 'a)" => "type";
    /// 1.4: (x boolean) refuses a number
    param_typed_boolean_refuses_a_number: "(defun chk ((x boolean)) x) (chk 0)" => "type";
    /// 1.4: (x list) refuses a vector
    param_typed_list_refuses_a_vector: "(defun chk ((x list)) x) (chk [1])" => "type";
    /// 1.4: (x vector) refuses a list
    param_typed_vector_refuses_a_list: "(defun chk ((x vector)) x) (chk '(1))" => "type";
    /// 1.4: (x seq) refuses a string
    param_typed_seq_refuses_a_string: r#"(defun chk ((x seq)) x) (chk "abc")"# => "type";
    /// 1.4: (x map) refuses a vector
    param_typed_map_refuses_a_vector: "(defun chk ((x map)) x) (chk [1])" => "type";
    /// 1.4: (x function) refuses a number
    param_typed_function_refuses_a_number: "(defun chk ((x function)) x) (chk 5)" => "type";
    /// 1.4: too few arguments is an error that shows the parameter list
    too_few_arguments_shows_the_parameter_list: "(defun walk-toward (target speed) target) (walk-toward 1)" => "arity" ["target", "speed"];
    /// 1.4: too many arguments is an error that shows the parameter list
    too_many_arguments_shows_the_parameter_list: "(defun walk-toward (target speed) target) (walk-toward 1 2 3)" => "arity" ["target", "speed"];
    /// 1.4: a lambda called with too few arguments shows its parameter list
    lambda_with_too_few_arguments_shows_the_parameter_list: "((lambda (alpha beta) alpha) 1)" => "arity" ["alpha", "beta"];
    /// 1.4: more arguments than required plus optional is an error
    param_optional_does_not_take_extra_arguments: "(defun f (a &optional b) a) (f 1 2 3)" => "arity";
    /// 1.4: a named argument the function does not list is an error showing the names it accepts and the closest
    param_unknown_named_argument_lists_the_accepted_names: "(defun make-unit (&key health armor) health) (make-unit :helth 5)" => "arity|value|type" ["health", "armor"];
    /// 1.4: a named argument without its value is an error
    param_named_argument_without_a_value_is_an_error: "(defun f (&key a) a) (f :a)" => "*";
    /// 1.4: a type that is not in the list of types is an error
    param_unknown_type_name_is_an_error: "(defun f ((x frobnicate)) x) (f 1)" => "*";
}

// ------------------------------------------------------------------ 1.4 protected names

val! {
    /// 1.4: unprotect! lets a built-in function be replaced
    unprotect_lets_a_builtin_function_be_redefined: "(unprotect! 'length) (defun length (x) 99) (length '(1 2))" => "99";
    /// 1.4: unprotect! lets a system word be defined again
    unprotect_lets_a_system_word_be_defined: "(unprotect! 'PI) (define PI 3) PI" => "3";
    /// 1.4: only special forms and macros are barred as variable names, so a local may reuse a function name
    local_may_reuse_the_name_of_a_builtin_function: "(let ((list 5)) list)" => "5";
    /// 1.4: a parameter may reuse the name of a built-in function
    parameter_may_reuse_the_name_of_a_builtin_function: "(defun f (count) (+ count 1)) (f 1)" => "2";
}

bad! {
    /// 1.4: a built-in function cannot be redefined with define
    protected_builtin_refuses_define: "(define car 5)" => "*";
    /// 1.4: a built-in function cannot be redefined with defun
    protected_builtin_refuses_defun: "(defun car (x) x)" => "*";
    /// 1.4: a built-in function cannot be set!
    protected_builtin_refuses_set: "(set! car 5)" => "*";
    /// 1.4: a built-in function cannot be replaced by a macro
    protected_builtin_refuses_defmacro: "(defmacro car (x) x)" => "*";
    /// 1.4: a word defined by the system (PI) cannot be redefined
    protected_system_word_refuses_define: "(define PI 3)" => "*";
    /// 1.4: a word defined by the system (PI) cannot be set!
    protected_system_word_refuses_set: "(set! PI 3)" => "*";
    /// 1.4: `true` is listed in the file, so it is protected
    protected_word_true_refuses_define: "(define true 5)" => "*";
    /// 1.4: a variable cannot be given the name of a special form (define)
    special_form_name_refuses_define: "(define if 5)" => "*";
    /// 1.4: a function cannot be given the name of a special form
    special_form_name_refuses_defun: "(defun while () 1)" => "*";
    /// 1.4: a local variable cannot be given the name of a special form
    special_form_name_refuses_let: "(let ((if 1)) if)" => "*";
    /// 1.4: a parameter cannot be given the name of a special form
    special_form_name_refuses_parameter: "(defun f (when) when) (f 1)" => "*";
    /// 1.4: a local variable cannot be given the name of one of the system's macros
    system_macro_name_refuses_let: "(let ((case 5)) case)" => "syntax";
    /// 1.4: a parameter cannot be given the name of one of the system's macros
    system_macro_name_refuses_parameter: "(defun f (push!) push!) (f 1)" => "syntax";
    /// 1.4: a loop variable cannot be given the name of one of the system's macros
    system_macro_name_refuses_loop_variable: "(dotimes (case 3) case)" => "syntax";
    /// 1.4: unprotect! lifts the protection for one name only
    unprotect_is_for_one_name_only: "(unprotect! 'car) (define cdr 5)" => "*";
}

/// 1.4: a built-in still works after a refused redefinition
#[test]
fn protected_builtin_still_works_after_a_refused_define() {
    let mut it = Interp::bare();
    let refused = it.eval_str("(define car 5)").is_err();
    let v = it.eval_str("(car '(1 2))").map(|v| format!("{}", v)).unwrap_or_else(|e| show(&e));
    if !(refused && v == "1") {
        panic!("FAIL[{}] value | (define car 5) then (car '(1 2)) | refused: {}, got {} | want refused and 1", me(), refused, v);
    }
}

// ------------------------------------------------------------------ 1.5 variables

val! {
    /// 1.5: let makes local variables
    let_binds_local_variables: "(let ((a 1) (b 2)) (+ a b))" => "3";
    /// 1.5: all value forms are evaluated first: b's form sees the outer a, not the new one
    let_value_forms_do_not_see_earlier_names: "(define a 10) (let ((a 1) (b a)) b)" => "10";
    /// 1.5: a name alone starts as nil
    let_name_alone_starts_as_nil: "(let (a) a)" => "nil";
    /// 1.5: a name alone may stand next to ordinary pairs
    let_name_alone_mixes_with_pairs: "(let (a (b 2)) (list a b))" => "(nil 2)";
    /// 1.5: the value of a let is the value of its last body form
    let_value_is_the_last_body_form: "(let ((a 1)) 5 6 a)" => "1";
    /// 1.5: a local hides a global only inside the let
    let_shadow_ends_with_the_let: "(define x 1) (let ((x 2)) x) x" => "1";
    /// 1.5: an inner let hides an outer one
    let_inner_hides_outer: "(let ((x 1)) (let ((x 2)) x))" => "2";
    /// 1.5: let* binds one after another, each form sees the names before it
    let_star_sees_earlier_names: "(let* ((a 1) (b (+ a 1))) b)" => "2";
    /// 1.5: let* may bind the same name twice, the later form sees the earlier value
    let_star_rebinding_sees_the_earlier_value: "(let* ((a 1) (a (+ a 1))) a)" => "2";
    /// 1.5: let* takes a name alone, like let
    let_star_name_alone_starts_as_nil: "(let* (a (b 2)) (list a b))" => "(nil 2)";
    /// 1.5: set! returns the value
    set_returns_the_value: "(define x 1) (set! x 5)" => "5";
    /// 1.5: set! changes an existing global
    set_changes_a_global: "(define x 1) (set! x 5) x" => "5";
    /// 1.5: set! changes an existing local
    set_changes_a_local: "(let ((a 1)) (set! a 2) a)" => "2";
    /// 1.5: set! on a local leaves a global of the same name alone
    set_on_a_local_leaves_the_global_alone: "(define a 1) (let ((a 5)) (set! a 6)) a" => "1";
    /// 1.5: set! inside a function changes a global
    set_inside_a_function_changes_a_global: "(define total 0) (defun bump () (set! total (+ total 1))) (bump) (bump) total" => "2";
    /// 1.5: set! on a -> place changes one key of the map held by a variable
    set_changes_one_key_of_a_map: "(define m {:a 1 :b 2}) (set! (-> m a) 5) m" => "{:a 5 :b 2}";
    /// 1.5: set! on a -> place returns the value
    set_on_a_place_returns_the_value: "(define m {:a 1}) (set! (-> m a) 5)" => "5";
    /// 1.5: set! reaches a nested key
    set_changes_a_nested_key: "(define m {:a {:b 1}}) (set! (-> m a b) 2) m" => "{:a {:b 2}}";
    /// 1.5: set! on a -> place changes one element of a vector
    set_changes_one_element_of_a_vector: "(define v [1 2 3]) (set! (-> v 1) 9) v" => "[1 9 3]";
    /// 1.5: set! walks through maps and vectors in one place
    set_changes_a_place_through_maps_and_vectors: "(define m {:pts [{:x 1} {:x 2}]}) (set! (-> m pts 1 x) 7) m" => "{:pts [{:x 1} {:x 7}]}";
    /// 1.5 + 1.8: an index in a place may be a variable
    set_place_index_may_be_a_variable: "(define v [1 2 3]) (define i 2) (set! (-> v i) 0) v" => "[1 2 0]";
    /// 1.5: a place may start at a local variable
    set_changes_a_place_in_a_local: "(let ((m {:a 1})) (set! (-> m a) 2) m)" => "{:a 2}";
    /// 1.5: set! on a key the map does not have yet adds it
    set_on_a_new_key_adds_it: "(define m {:a 1}) (set! (-> m b) 2) m" => "{:a 1 :b 2}";
    /// 1.5: +! adds every n to the place
    plus_bang_adds_to_the_place: "(define x 1) (+! x 2 3) x" => "6";
    /// 1.5: +! is a set!, so it returns the new value
    plus_bang_returns_the_new_value: "(define x 1) (+! x 2)" => "3";
    /// 1.5: -! subtracts from the place
    minus_bang_subtracts_from_the_place: "(define x 10) (-! x 3) x" => "7";
    /// 1.5: *! multiplies the place
    times_bang_multiplies_the_place: "(define x 4) (*! x 3) x" => "12";
    /// 1.5: /! divides the place, exactly when it can
    divide_bang_divides_the_place: "(define x 12) (/! x 4) x" => "3";
    /// 1.5: /! follows (/ a b), so 7 by 2 gives a float
    divide_bang_gives_a_float_when_not_exact: "(define x 7) (/! x 2) x" => "3.5";
    /// 1.5: 1+! adds one in place
    one_plus_bang_adds_one: "(define x 1) (1+! x) x" => "2";
    /// 1.5: 1-! subtracts one in place
    one_minus_bang_subtracts_one: "(define x 1) (1-! x) x" => "0";
    /// 1.5: +! works on a -> place
    plus_bang_works_on_a_map_place: "(define m {:hp 10}) (+! (-> m hp) 5) m" => "{:hp 15}";
    /// 1.5: 1+! works on a -> place in a vector
    one_plus_bang_works_on_a_vector_place: "(define v [1 2]) (1+! (-> v 0)) v" => "[2 2]";
    /// 1.5: the place forms work on a local variable
    plus_bang_works_on_a_local: "(let ((n 1)) (+! n 4) n)" => "5";
    /// 1.5: seek! moves the place toward the target by at most the step
    seek_bang_moves_toward_the_target: "(define x 0) (seek! x 10 3) x" => "3";
    /// 1.5: seek! never overshoots
    seek_bang_does_not_overshoot: "(define x 9) (seek! x 10 3) x" => "10";
    /// 1.5: seek! works on a -> place
    seek_bang_works_on_a_map_place: "(define m {:v 0}) (seek! (-> m v) 10 4) m" => "{:v 4}";
    /// 1.5: push! appends to the END of the list held by the place
    push_bang_appends_to_a_list: "(define l '(1 2)) (push! l 3) l" => "(1 2 3)";
    /// 1.5: push! appends to the end of a vector
    push_bang_appends_to_a_vector: "(define v [1 2]) (push! v 3) v" => "[1 2 3]";
    /// 1.5: push! works on a -> place
    push_bang_works_on_a_map_place: "(define m {:items [1]}) (push! (-> m items) 2) m" => "{:items [1 2]}";
    /// 1.5: push! onto an empty list
    push_bang_onto_an_empty_list: "(define l '()) (push! l 1) l" => "(1)";
    /// 1.5: cons! puts x on the FRONT of the list held by the place
    cons_bang_puts_on_the_front: "(define l '(2 3)) (cons! l 1) l" => "(1 2 3)";
    /// 1.5: cons! works on a -> place
    cons_bang_works_on_a_map_place: "(define m {:q '(2)}) (cons! (-> m q) 1) m" => "{:q (1 2)}";
    /// 1.5: maps are values: changing b's map does not change a's
    value_semantics_map_copy_is_independent: "(define a {:x 1}) (define b a) (set! (-> b x) 2) (list a b)" => "({:x 1} {:x 2})";
    /// 1.5: vectors are values: push! on b does not change a
    value_semantics_vector_copy_is_independent: "(define a [1]) (define b a) (push! b 2) (list a b)" => "([1] [1 2])";
    /// 1.5: lists are values: cons! on b does not change a
    value_semantics_list_copy_is_independent: "(define a '(1)) (define b a) (cons! b 0) (list a b)" => "((1) (0 1))";
    /// 1.5: a function that changes the map it was given does not change the caller's variable
    value_semantics_argument_is_not_changed_by_the_callee: "(defun f (m) (set! (-> m x) 99) m) (define a {:x 1}) (f a) a" => "{:x 1}";
    /// 1.5: the callee does see and return its own updated copy
    value_semantics_callee_returns_its_updated_copy: "(defun f (m) (set! (-> m x) 99) m) (define a {:x 1}) (f a)" => "{:x 99}";
    /// 1.5: a map taken out of another map is a value of its own
    value_semantics_inner_map_is_independent: "(define a {:in {:x 1}}) (define b (-> a in)) (set! (-> b x) 5) a" => "{:in {:x 1}}";
    /// 1.5: a map stored inside a vector is not changed through the variable it came from
    value_semantics_map_inside_vector_is_independent: "(define m {:x 1}) (define v [m]) (set! (-> m x) 2) v" => "[{:x 1}]";
}

bad! {
    /// 1.5: b's value form cannot see a, so with no outer a it is an unknown name
    let_sibling_name_is_unbound_in_a_value_form: "(let ((p 1) (q p)) q)" => "unbound";
    /// 1.5: setting a name that does not exist is an error
    set_on_a_missing_name_is_an_error: "(set! nosuchvar 1)" => "unbound";
    /// 1.5: a local is gone after its let, so set! on it is an error
    set_on_a_local_after_its_let_is_an_error: "(let ((gone 1)) gone) (set! gone 2)" => "unbound";
    /// 1.5: a place is a variable name or a (-> name key...) form, nothing else
    set_on_a_call_form_is_an_error: "(define l '(1 2)) (set! (car l) 5)" => "syntax|type|value";
    /// 1.5: a number is not a place
    plus_bang_on_a_number_is_an_error: "(+! 5 1)" => "*";
    /// 1.5: an index past the end of the vector in a place is an error
    set_on_a_vector_index_out_of_range_is_an_error: "(define v [1 2]) (set! (-> v 5) 0)" => "value";
    /// 1.5: +! on a variable that does not exist is an error
    plus_bang_on_a_missing_name_is_an_error: "(+! nosuchvar 1)" => "unbound";
}

// ------------------------------------------------------------------ 1.6 control

val! {
    /// 1.6: if with a true test gives the then form
    if_true_gives_the_then_form: "(if #t 1 2)" => "1";
    /// 1.6: if with a false test gives the else form
    if_false_gives_the_else_form: "(if #f 1 2)" => "2";
    /// 1.6: without an else, a false test gives #f
    if_false_without_else_gives_false: "(if #f 1)" => "#f";
    /// 1.6: without an else, a nil test also gives #f
    if_nil_without_else_gives_false: "(if nil 1)" => "#f";
    /// 1.6: if evaluates only the branch it takes
    if_evaluates_only_the_taken_branch: r#"(if #t 1 (error "not taken"))"# => "1";
    /// 1.6: cond: the first true test wins
    cond_first_true_test_wins: "(cond (#f 1) (#t 2) (#t 3))" => "2";
    /// 1.6: cond gives the value of the last body form of the clause
    cond_gives_the_last_body_form: "(cond (#t 1 2 3))" => "3";
    /// 1.6: a cond clause with no body gives the test's value
    cond_clause_without_body_gives_the_test_value: "(cond (#f 1) (5))" => "5";
    /// 1.6: cond takes the else clause when nothing else matched
    cond_else_is_taken_last: "(cond (#f 1) (else 9))" => "9";
    /// 1.6: cond with no match gives #f
    cond_without_match_gives_false: "(cond (#f 1) (nil 2))" => "#f";
    /// 1.6: cond does not evaluate the tests after the winning one
    cond_stops_at_the_winning_clause: r#"(cond (#t 1) ((error "not reached") 2))"# => "1";
    /// 1.6: case picks the clause whose key list holds the value
    case_picks_the_clause_with_the_key: "(case 2 ((1 2) 'low) ((3) 'three) (else 'other))" => "low";
    /// 1.6: case goes on to later clauses
    case_picks_a_later_clause: "(case 3 ((1 2) 'low) ((3) 'three) (else 'other))" => "three";
    /// 1.6: case falls to else
    case_falls_to_else: "(case 9 ((1 2) 'low) ((3) 'three) (else 'other))" => "other";
    /// 1.6: case with no match gives #f
    case_without_match_gives_false: "(case 9 ((1) 'a))" => "#f";
    /// 1.6: case KEYS ARE EVALUATED, so a variable works as a key
    case_keys_are_evaluated: "(define k 5) (case 5 ((k) 'five) (else 'no))" => "five";
    /// 1.6: symbols as case keys are written quoted
    case_takes_quoted_symbols_in_a_key_list: "(case 'walk (('idle 'walk) 'moving) (else 'other))" => "moving";
    /// 1.6: a single string key may be written without its list
    case_single_string_key_without_its_list: r#"(case "idle" ("idle" 1) (else 2))"# => "1";
    /// 1.6: a single quoted symbol key may be written without its list
    case_single_quoted_symbol_key_without_its_list: "(case 'idle ('idle 1) (else 2))" => "1";
    /// 1.6: a single number key may be written without its list
    case_single_number_key_without_its_list: "(case 3 (3 'three) (else 'no))" => "three";
    /// 1.6: case compares with =, so 1.0 matches the key 1
    case_compares_with_equals: "(case 1.0 ((1) 'one) (else 'no))" => "one";
    /// 1.6: case compares strings by text
    case_compares_strings_by_text: r#"(case (str "id" "le") (("idle") 'y) (else 'n))"# => "y";
    /// 1.6: the value of case is evaluated once
    case_evaluates_its_value_once: "(define n 0) (case (begin (set! n (+ n 1)) n) ((5) 'a) ((6) 'b) (else 'c)) n" => "1";
    /// 1.6: case gives the value of the last body form
    case_gives_the_last_body_form: "(case 1 ((1) 'a 'b))" => "b";
    /// 1.6: when runs its body for a true test and gives the last form
    when_true_gives_the_last_form: "(when #t 1 2)" => "2";
    /// 1.6: when with a false test gives #f
    when_false_gives_false: "(when #f 1)" => "#f";
    /// 1.6: unless runs its body for a false test and gives the last form
    unless_false_gives_the_last_form: "(unless #f 1 2)" => "2";
    /// 1.6: unless with a true test gives #f
    unless_true_gives_false: "(unless #t 1)" => "#f";
    /// 1.6: and gives the last value when all are true
    and_gives_the_last_value: "(and 1 2 3)" => "3";
    /// 1.6: and gives the first false value (#f)
    and_gives_the_first_false_value: "(and 1 #f 3)" => "#f";
    /// 1.6: and gives the first false value (nil stays nil)
    and_gives_nil_when_nil_is_the_first_false_value: "(and 1 nil 3)" => "nil";
    /// 1.6: and stops early
    and_stops_at_the_first_false_value: r#"(and #f (error "not reached"))"# => "#f";
    /// 1.6: (and) is #t
    and_of_nothing_is_true: "(and)" => "#t";
    /// 1.6: or gives the first true value
    or_gives_the_first_true_value: "(or #f 2 3)" => "2";
    /// 1.6: or gives the last value when none is true (#f last)
    or_gives_the_last_value_false: "(or nil #f)" => "#f";
    /// 1.6: or gives the last value when none is true (nil last)
    or_gives_the_last_value_nil: "(or #f nil)" => "nil";
    /// 1.6: or stops early
    or_stops_at_the_first_true_value: r#"(or 1 (error "not reached"))"# => "1";
    /// 1.6: (or) is #f
    or_of_nothing_is_false: "(or)" => "#f";
    /// 1.6: 0 is true, so or gives it back
    or_gives_zero_because_zero_is_true: "(or 0 1)" => "0";
    /// 1.6: not gives #t for #f and for nil, else #f
    not_gives_true_only_for_false_values: "(list (not #f) (not nil) (not 5) (not '()))" => "(#t #t #f #f)";
    /// 1.6: not is a function, so it can be passed to map
    not_is_a_function: "(map not (list #t #f nil))" => "(#f #t #t)";
    /// 1.6: begin runs in order and gives the last value
    begin_gives_the_last_value: "(define x 0) (begin (set! x 1) (set! x (+ x 1)) x)" => "2";
    /// 1.6: (begin) is nil
    begin_of_nothing_is_nil: "(begin)" => "nil";
    /// 1.6: while has the value #f
    while_has_the_value_false: "(define i 0) (while (< i 3) (set! i (+ i 1)))" => "#f";
    /// 1.6: while tests first, so a false test never runs the body
    while_tests_before_the_body: "(define n 0) (while #f (set! n 1)) n" => "0";
    /// 1.6: while repeats while the test is true
    while_repeats_while_true: "(define i 0) (while (< i 3) (set! i (+ i 1))) i" => "3";
    /// 1.6: until runs its BODY FIRST, so it runs once even when the test is true at once
    until_runs_the_body_before_the_first_test: "(define n 0) (until #t (set! n (+ n 1))) n" => "1";
    /// 1.6: until repeats while the test is false
    until_repeats_while_the_test_is_false: "(define n 0) (until (>= n 3) (set! n (+ n 1))) n" => "3";
    /// 1.6: until has the value #f
    until_has_the_value_false: "(define n 0) (until (>= n 3) (set! n (+ n 1)))" => "#f";
    /// 1.6: loop runs forever until a break, and then has the break's value
    loop_is_left_with_break: "(define i 0) (loop (set! i (+ i 1)) (when (> i 4) (break i)))" => "5";
    /// 1.6: loop is left with return inside a function
    loop_is_left_with_return: "(defun f () (let ((i 0)) (loop (set! i (+ i 1)) (when (= i 3) (return i))))) (f)" => "3";
    /// 1.6: dotimes counts i from 0 to n-1
    dotimes_counts_from_zero: "(define acc '()) (dotimes (i 4) (push! acc i)) acc" => "(0 1 2 3)";
    /// 1.6: dotimes without a result form has the value #f
    dotimes_without_result_gives_false: "(dotimes (i 3) i)" => "#f";
    /// 1.6: dotimes gives its result form
    dotimes_gives_the_result_form: "(dotimes (i 3 'done) i)" => "done";
    /// 1.6: n is evaluated once
    dotimes_evaluates_n_once: "(define n 3) (define c 0) (dotimes (i n) (set! n 10) (set! c (+ c 1))) c" => "3";
    /// 1.6: dotimes with n = 0 does not run
    dotimes_of_zero_does_not_run: "(define c 0) (dotimes (i 0) (set! c 1)) c" => "0";
    /// 1.6: countdown counts i from n-1 down to 0
    countdown_counts_down_to_zero: "(define acc '()) (countdown (i 3) (push! acc i)) acc" => "(2 1 0)";
    /// 1.6: countdown with n = 0 does not run
    countdown_of_zero_does_not_run: "(define c 0) (countdown (i 0) (set! c 1)) c" => "0";
    /// 1.6: dolist visits each element of a list
    dolist_visits_a_list: "(define acc '()) (dolist (x '(1 2 3)) (push! acc (* x 10))) acc" => "(10 20 30)";
    /// 1.6: dolist visits each element of a vector
    dolist_visits_a_vector: "(define acc '()) (dolist (x [1 2 3]) (push! acc x)) acc" => "(1 2 3)";
    /// 1.6: dolist gives its result form
    dolist_gives_the_result_form: "(dolist (x '(1 2) 'done) x)" => "done";
    /// 1.6: dolist without a result form has the value #f
    dolist_without_result_gives_false: "(dolist (x '(1 2)) x)" => "#f";
    /// 1.6: dolist over an empty list does not run
    dolist_of_empty_list_does_not_run: "(define c 0) (dolist (x '()) (set! c 1)) c" => "0";
    /// 1.6: (break) leaves the loop, which then has the value #f
    break_without_value_gives_false: "(loop (break))" => "#f";
    /// 1.6: (break value) leaves the loop, which then has that value
    break_with_value_gives_the_value: "(while #t (break 5))" => "5";
    /// 1.6: break leaves a dotimes
    break_leaves_dotimes: "(dotimes (i 10) (when (= i 3) (break i)))" => "3";
    /// 1.6: break leaves a dolist
    break_leaves_dolist: "(dolist (x '(1 2 3)) (when (= x 2) (break 'found)))" => "found";
    /// 1.6: break leaves an until
    break_leaves_until: "(until #f (break 'out))" => "out";
    /// 1.6: break leaves a countdown
    break_leaves_countdown: "(countdown (i 5) (when (= i 2) (break i)))" => "2";
    /// 1.6: after a break the loop has the break's value, not its result form
    break_value_beats_the_result_form: "(dotimes (i 3 'r) (break 9))" => "9";
    /// 1.6: break leaves the NEAREST loop only
    break_leaves_only_the_nearest_loop: "(define acc '()) (dotimes (i 2) (dotimes (j 5) (when (= j 1) (break)) (push! acc j))) acc" => "(0 0)";
    /// 1.6: continue skips to the next pass of a dotimes
    continue_skips_to_the_next_pass_of_dotimes: "(define s 0) (dotimes (i 5) (when (odd? i) (continue)) (set! s (+ s i))) s" => "6";
    /// 1.6: continue in a while goes back to the test
    continue_in_while_goes_back_to_the_test: "(define i 0) (define s 0) (while (< i 5) (set! i (+ i 1)) (when (even? i) (continue)) (set! s (+ s i))) s" => "9";
    /// 1.6: continue skips to the next element of a dolist
    continue_skips_to_the_next_element_of_dolist: "(define acc '()) (dolist (x '(1 2 3)) (when (= x 2) (continue)) (push! acc x)) acc" => "(1 3)";
    /// 1.6: continue in an until goes on to the test
    continue_in_until_goes_on_to_the_test: r#"(define i 0) (until (>= i 3) (set! i (+ i 1)) (continue) (error "skipped")) i"# => "3";
    /// 1.6: a block has the value of its last form
    block_gives_the_last_form: "(block b 1 2)" => "2";
    /// 1.6: return-from leaves the block with the value
    return_from_leaves_the_block_with_the_value: "(block b 1 (return-from b 2) 3)" => "2";
    /// 1.6: (return-from name) returns nil
    return_from_without_value_gives_nil: "(block b (return-from b) 3)" => "nil";
    /// 1.6: return-from can leave an outer block from inside an inner one
    return_from_leaves_an_outer_block: "(block outer (block inner (return-from outer 1) 2) 3)" => "1";
    /// 1.6: return-from an inner block lets the outer one go on
    return_from_inner_block_lets_the_outer_go_on: "(block outer (block inner (return-from inner 1) 2) 3)" => "3";
    /// 1.6: return-from leaves a loop inside the block
    return_from_leaves_a_loop_inside_the_block: "(block found (dolist (x '(1 2 3)) (when (= x 2) (return-from found x))) 'none)" => "2";
    /// 1.6: return leaves the current function with the value
    return_leaves_the_function_with_the_value: "(defun f (x) (when (> x 0) (return 'pos)) 'non) (list (f 1) (f -1))" => "(pos non)";
    /// 1.6: return leaves the function from inside a loop
    return_leaves_the_function_from_inside_a_loop: "(defun first-even (s) (dolist (x s) (when (even? x) (return x))) 'none) (first-even '(1 3 4 5))" => "4";
    /// 1.6: (return) leaves the function; by analogy with (return-from name) the value is nil
    return_without_value_gives_nil: "(defun f () (return) 5) (f)" => "nil";
    /// 1.6: return leaves the CURRENT function: inside a lambda it leaves only the lambda
    return_inside_a_lambda_leaves_only_the_lambda: "(defun f () ((lambda () (return 1))) 2) (f)" => "2";
}

bad! {
    /// 1.6: an if with more than three parts is an error
    if_with_four_parts_is_an_error: "(if 1 2 3 4)" => "syntax";
    /// 1.6: else must be last in a cond
    cond_else_must_be_last: "(cond (else 1) (#t 2))" => "syntax";
    /// 1.6: break outside a loop is an error
    break_outside_a_loop_is_an_error: "(break)" => "*";
    /// 1.6: continue outside a loop is an error
    continue_outside_a_loop_is_an_error: "(continue)" => "*";
    /// 1.6: return-from a block that does not exist is an error
    return_from_an_unknown_block_is_an_error: "(return-from nowhere 1)" => "*";
    /// 1.6: return-from after its block has ended is an error
    return_from_after_the_block_ended_is_an_error: "(block done 1) (return-from done 2)" => "*";
    /// 1.6: return outside a function is an error
    return_outside_a_function_is_an_error: "(return 1)" => "*";
    /// 1.6: an error raised inside a loop body ends the loop
    error_inside_a_loop_ends_it: r#"(dotimes (i 3) (error "stop ~D" i))"# => "user" ["stop 0"];
}

// ------------------------------------------------------------------ hostile forms

/// 1.4-1.6 hostile: malformed definitions give a clean error or a value, never a panic
#[test]
fn hostile_malformed_definitions_are_clean() {
    all_clean(
        &[
            "(define)", "(define x)", "(define 5 1)", "(define \"x\" 1)", "(define x 1 2 3)", "(defun)", "(defun f)",
            "(defun 5 () 1)", "(defun f x x)", "(defun f (a a) a) (f 1 2)", "(defun f (&rest) 1) (f)",
            "(defun f (&key) 1) (f)", "(defun f (&optional) 1) (f)", "(defun f (&rest a b) a) (f 1)",
            "(defun f (&rest a &rest b) a) (f 1)", "(defun f ((x)) x) (f 1)", "(defun f ((x int float)) x) (f 1)",
            "(defun f (5) 1) (f 1)", "(defun f (\"a\") 1) (f 1)", "(defun f (:a) 1) (f 1)",
            "(defun f (x . y) x) (f 1 2)", "(defun f (&bogus x) x) (f 1)", "(defun f (&key a) a) (f :a 1 :a 2)",
            "(defun f (&key a) a) (f 1)", "(defun f (a &key b) a) (f :b 1)", "(defun f (&keys) 1) (f)",
            "(defun f (&optional (a 1 2)) a) (f)", "(defun f (&key (a)) a) (f)", "(lambda)", "(lambda x x)",
            "((lambda (x x) x) 1 2)", "(defmacro)", "(defmacro m)", "(defmacro m x x) (m 1)", "(defconstant)",
            "(defconstant K)", "(defconstant K 1 2 3)", "(unprotect!)", "(unprotect! 'nosuchname)", "(unprotect! 5)",
            "(unprotect! 'if) (define if 1) (if 1 2 3)", "(unprotect! 'define) (define define 1)", "(defun f ()) (f)",
            "(defun f () (defun f () 2) 1) (list (f) (f))",
        ],
        "",
    );
}

/// 1.5-1.6 hostile: malformed variable and control forms give a clean error or a value, never a panic
#[test]
fn hostile_malformed_control_forms_are_clean() {
    all_clean(
        &[
            "(let)", "(let x)", "(let ((1 2)) 1)", "(let ((a 1 2)) a)", "(let (((a) 1)) a)", "(let ((a)) a)",
            "(let ((a 1)))", "(let* ((a 1 2)) a)", "(set!)", "(set! x)", "(set! 5 1)", "(set! (-> ) 1)",
            "(define m {:a 1}) (set! (-> m) 5) m", "(define m 5) (set! (-> m a) 1)", "(define l '(1 2 3)) (set! (-> l 0) 9) l",
            "(define s \"abc\") (set! (-> s 0) 1)", "(define v [1]) (push! v)", "(push! 5 1)", "(cons! 5 1)",
            "(define v 5) (push! v 1)", "(1+! 5)", "(seek! 5 1 1)", "(if)", "(if 1)", "(cond 5)", "(cond ())",
            "(cond (else))", "(case)", "(case 1 5)", "(case 1 (else))", "(case 1 ())", "(when)", "(unless)",
            "(while)", "(until)", "(dotimes)", "(dotimes (i) 1)", "(dotimes (5 3) 1)", "(dotimes (i \"a\") 1)",
            "(dotimes i 1)", "(dotimes (i 3 4 5) 1)", "(dotimes (i 2.5) i)", "(countdown (i -3) i)", "(dolist (x 5) x)",
            "(dolist (x) x)", "(dolist x)", "(dolist (x {:a 1}) x)", "(dolist (x \"abc\") x)", "(block)", "(block 5 1)",
            "(return-from)", "(return-from 5)", "(while #t (break 1 2))", "(dotimes (i 2) (continue 1))",
            "(defun f () (return 1 2)) (f)", "(begin . 1)", "(if . #t)", "(+ . 1)", "(+ 1 . 2)", "(quote . x)",
            "(let . 1)", "(defun f . 1)", "(1 . 2)", "(else 1)", "(catch e 1)", "(finally 1)", "(&rest 1)",
            "(loop (break) (break))", "(while #t (break (break 1)))", "(dotimes (i 3) (dotimes (i 3) (break i)))",
            "(defun f () (break)) (while #t (f))", "(defun f () (continue)) (dotimes (i 3) (f))",
            "(dotimes (i 3) ((lambda () (break))))", "(block b ((lambda () (return-from b 1))))",
            "(define b 1) (return-from b 1)", "(block b (block b (return-from b 1)) 2)",
        ],
        "",
    );
}

/// 1.4 hostile: names that collide with special forms and constants give a clean error or a value
#[test]
fn hostile_names_that_collide_with_special_forms_are_clean() {
    all_clean(
        &[
            "(define if 1)", "(defun let () 1)", "(let ((define 1)) define)", "((lambda (quote) quote) 1)",
            "(defun f (lambda) lambda) (f 1)", "(define else 1)", "(let ((else 1)) (cond (else 2)))", "(define nil 1)",
            "(define #t 1)", "(define :k 1)", "(set! nil 1)", "(set! :k 1)", "(let ((nil 1)) nil)", "(let ((:k 1)) :k)",
            "(defun nil () 1)", "(define define 1)", "(define quote 1)", "(set! if 1)", "(set! quote 1)",
            "(defmacro if (x) x)", "(defmacro quote (x) x)", "(define &rest 1)", "(define &key 1)", "(define -> 1)",
            "(let ((-> 1)) ->)", "(define break 1)", "(define return 1)", "(dotimes (if 3) if)", "(dolist (let '(1)) let)",
            "(define catch 1)", "(define finally 1)", "(let ((catch 1)) catch)", "(defun else () 1) (cond (else 2))",
            "(define . 1)", "(define else 5) (case 1 (else 2))", "(let ((true 1)) true)", "(defun f (PI) PI) (f 1)",
        ],
        "",
    );
}

// ------------------------------------------------------------------ scope, found while hunting

val! {
    /// 1.4: a closure sees a later set! of the variable it closed over
    closure_sees_a_later_set_of_its_variable: "(let ((a 1)) (let ((g (lambda () a))) (set! a 2) (g)))" => "2";
    /// 1.2: a parameter hides a global of the same name, and set! on it leaves the global alone
    parameter_hides_a_global_of_the_same_name: "(define x 10) (defun f (x) (set! x (+ x 1)) x) (list (f 1) x)" => "(2 10)";
    /// 1.5: values are copied all the way down: a change two levels deep does not reach the other variable
    value_semantics_reach_nested_levels: "(define a [[1 2] [3 4]]) (define b a) (set! (-> b 0 0) 9) (list a b)" => "([[1 2] [3 4]] [[9 2] [3 4]])";
    /// 1.5 + 1.6: dolist walks the value it was given, also when the body changes the variable
    dolist_walks_the_value_it_was_given: "(define l '(1 2 3)) (dolist (x l) (push! l x)) l" => "(1 2 3 1 2 3)";
}

bad! {
    /// 1.2: local first, then global: a function does not see the local variables of its caller
    function_does_not_see_the_locals_of_its_caller: "(defun show-x () x) (let ((x 2)) (show-x))" => "unbound";
    /// 1.5: let is not recursive: the value form of f cannot see f itself
    let_bound_lambda_cannot_call_itself_by_name: "(let ((f (lambda (n) (if (= n 0) 0 (f (- n 1)))))) (f 3))" => "unbound";
}

/// 1.4: a macro of your own may be replaced by a variable with define (decided after the first test run:
/// only the system's words are protected)
#[test]
fn your_own_macro_may_be_replaced_by_define() {
    assert_eq!(ok("(defmacro mm () 1) (define mm 5) mm"), "5");
}

/// 1.4: a local variable with the name of one of your own macros hides the macro inside its scope
#[test]
fn a_local_hides_your_own_macro() {
    assert_eq!(ok("(defmacro mm () 1) (let ((mm 5)) mm)"), "5");
    assert_eq!(ok("(defmacro mm () 1) (list (let ((mm 5)) mm) (mm))"), "(5 1)");
}
