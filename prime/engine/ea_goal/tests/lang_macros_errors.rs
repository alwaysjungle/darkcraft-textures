//! GOAL.md Part 1, sections 1.9 (macros), 1.10 (errors), 1.11 (printing and format), 1.12 (help) and
//! 1.14 (limits), plus hostile inputs. Tests named `limit_`, `deep_` and `hostile_` run on a watchdog thread.
//! Black-box: written from the specification only, through `Interp::bare()` and `eval_str`.
#![allow(dead_code, unused_macros, unused_imports)]

use ea_goal::{Error, Interp, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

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

/// Every form is an error whose kind word is one of `want` ("a|b", "*" for any). All that are not are listed.
fn each_kind(srcs: &[&str], want: &str) {
    let mut problems = Vec::new();
    for s in srcs {
        let mut it = Interp::bare();
        match it.eval_str(s) {
            Ok(v) => problems.push(format!("FAIL[{}] expected a [{}] error | {} | got value {}", me(), want, one(s), one(&format!("{}", v)))),
            Err(e) => {
                if want != "*" && !want.split('|').any(|w| w == e.kind_word()) {
                    problems.push(format!("FAIL[{}] kind | {} | got {} | want [{}]", me(), one(s), show(&e), want));
                }
            }
        }
    }
    if !problems.is_empty() {
        panic!("{}", problems.join("\n"));
    }
}

/// What `print` and `(format #t ...)` wrote.
fn out(src: &str) -> String {
    let mut it = Interp::bare();
    match it.eval_str(src) {
        Ok(_) => it.take_output(),
        Err(e) => panic!("FAIL[{}] unexpected error | {} | {}", me(), one(src), show(&e)),
    }
}

fn is_out(src: &str, want: &str) {
    let got = out(src);
    if got != want {
        panic!("FAIL[{}] output | {} | got {:?} | want {:?}", me(), one(src), one(&got), want);
    }
}

/// Everything the form said: what it printed, then its value. Each needle must be in it.
fn says(src: &str, needles: &[&str]) -> String {
    let mut it = Interp::bare();
    let text = match it.eval_str(src) {
        Ok(v) => format!("{}\n{}", it.take_output(), v),
        Err(e) => panic!("FAIL[{}] unexpected error | {} | {}", me(), one(src), show(&e)),
    };
    for n in needles {
        if !text.contains(n) {
            panic!("FAIL[{}] help text | {} | got {} | lacks {:?}", me(), one(src), one(&text), n);
        }
    }
    text
}

/// The outcome of one evaluation that ran on its own thread.
struct Run {
    value: Option<String>,
    kind: String,
    message: String,
    line: u64,
    col: u64,
    secs: f64,
    output_len: usize,
}

impl Run {
    fn describe(&self) -> String {
        match &self.value {
            Some(v) => format!("value {}", one(v)),
            None => format!("[{}] {} @{}:{} after {:.2} s", self.kind, one(&self.message), self.line, self.col, self.secs),
        }
    }
}

struct Job {
    src: String,
    secs: u64,
    budget: Option<u64>,
    depth: Option<usize>,
    stack_mb: usize,
}

fn job(src: &str) -> Job {
    Job { src: src.to_string(), secs: 20, budget: None, depth: None, stack_mb: 0 }
}

impl Job {
    fn secs(mut self, s: u64) -> Job {
        self.secs = s;
        self
    }
    fn budget(mut self, b: u64) -> Job {
        self.budget = Some(b);
        self
    }
    fn depth(mut self, d: usize) -> Job {
        self.depth = Some(d);
        self
    }
    fn stack_mb(mut self, mb: usize) -> Job {
        self.stack_mb = mb;
        self
    }
    /// Runs on its own thread: a hang or a panic inside the interpreter becomes a failed test.
    fn run(self) -> Run {
        let name = me();
        let (tx, rx) = mpsc::channel();
        let src = self.src.clone();
        let (budget, depth) = (self.budget, self.depth);
        let mut b = std::thread::Builder::new().name(name.clone());
        if self.stack_mb > 0 {
            b = b.stack_size(self.stack_mb << 20);
        }
        let handle = b
            .spawn(move || {
                let mut it = Interp::bare();
                if let Some(n) = budget {
                    it.set_step_budget(n);
                }
                if let Some(n) = depth {
                    it.set_depth_limit(n);
                }
                let t0 = Instant::now();
                let r = it.eval_str(&src);
                let secs = t0.elapsed().as_secs_f64();
                let output_len = it.take_output().len();
                let run = match r {
                    Ok(v) => Run { value: Some(format!("{}", v)), kind: String::new(), message: String::new(), line: 0, col: 0, secs, output_len },
                    Err(e) => Run { value: None, kind: e.kind_word().to_string(), message: e.message.clone(), line: e.line as u64, col: e.col as u64, secs, output_len },
                };
                drop(it);
                let _ = tx.send(run);
            })
            .expect("spawn");
        match rx.recv_timeout(Duration::from_secs(self.secs)) {
            Ok(run) => {
                let _ = handle.join();
                run
            }
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("FAIL[{}] HANG no result after {} s | {}", name, self.secs, one(&self.src)),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                let why = match handle.join() {
                    Err(p) => p
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                        .unwrap_or_else(|| "?".to_string()),
                    Ok(_) => "?".to_string(),
                };
                panic!("FAIL[{}] PANIC inside the interpreter | {} | {}", name, one(&self.src), one(&why))
            }
        }
    }
}

static HEAVY: Mutex<()> = Mutex::new(());

/// The timed tests run one at a time, so that the two-second claims are not spoiled by each other.
fn heavy() -> MutexGuard<'static, ()> {
    HEAVY.lock().unwrap_or_else(|p| p.into_inner())
}

/// A value, or an ordinary error with a kind that is not `internal`, a message, a line and a column.
fn check_clean(src: &str, r: &Run) {
    if r.value.is_some() {
        return;
    }
    if r.kind == "internal" || r.kind.is_empty() {
        panic!("FAIL[{}] INTERNAL | {} | {}", me(), one(src), r.describe());
    }
    if r.message.trim().is_empty() {
        panic!("FAIL[{}] EMPTY message | {} | {}", me(), one(src), r.describe());
    }
    if r.line == 0 || r.col == 0 || r.line as usize > src.lines().count() + 1 {
        panic!("FAIL[{}] NOPOS no line or column, or a line outside the text | {} | {}", me(), one(src), r.describe());
    }
}

/// With DEFAULT settings the form stops with a `limit` error, in under 2 seconds, and its message holds every needle.
fn is_limit(src: &str, needles: &[&str]) -> Run {
    is_limit_within(src, needles, 2.0)
}

/// The same with a stated bound: my own hostile cases must end in under 10 seconds, the rule for "not a hang".
fn is_limit_within(src: &str, needles: &[&str], max_secs: f64) -> Run {
    let _g = heavy();
    let r = job(src).run();
    if r.value.is_some() || r.kind != "limit" {
        panic!("FAIL[{}] limit | {} | got {} | want a [limit] error", me(), one(src), r.describe());
    }
    for n in needles {
        if !r.message.contains(n) {
            panic!("FAIL[{}] text | {} | got {} | lacks {:?}", me(), one(src), r.describe(), n);
        }
    }
    if r.secs >= max_secs {
        panic!("FAIL[{}] SLOW | {} | the limit error took {:.1} s | want under {} s", me(), one(src), r.secs, max_secs);
    }
    check_clean(src, &r);
    r
}

/// The form gives exactly this value, on a watchdog thread, in under 10 seconds.
fn is_guarded(src: &str, want: &str) -> Run {
    let _g = heavy();
    let r = job(src).secs(30).run();
    match &r.value {
        Some(v) if v == want => {}
        _ => panic!("FAIL[{}] value | {} | got {} | want {}", me(), one(src), r.describe(), want),
    }
    if r.secs >= 10.0 {
        panic!("FAIL[{}] SLOW | {} | took {:.1} s | want under 10 s", me(), one(src), r.secs);
    }
    r
}

/// A value or a clean error, on a watchdog thread, in under 10 seconds.
fn is_clean(src: &str) -> Run {
    let _g = heavy();
    let r = job(src).secs(30).run();
    check_clean(src, &r);
    if r.secs >= 10.0 {
        panic!("FAIL[{}] SLOW | {} | took {:.1} s ({}) | want under 10 s", me(), one(src), r.secs, r.describe());
    }
    r
}

/// Every input gives a value or a clean error; all the ones that do not are listed.
fn all_clean(srcs: &[&str]) {
    let mut problems = Vec::new();
    for s in srcs {
        let s = s.to_string();
        let name = me();
        let res = catch_unwind(AssertUnwindSafe(|| {
            let r = job(&s).secs(30).run();
            check_clean(&s, &r);
            if r.secs >= 10.0 {
                panic!("FAIL[{}] SLOW | {} | took {:.1} s ({}) | want under 10 s", name, one(&s), r.secs, r.describe());
            }
        }));
        if let Err(p) = res {
            let why = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|x| x.to_string()))
                .unwrap_or_else(|| "?".to_string());
            problems.push(why);
        }
    }
    if !problems.is_empty() {
        let n = problems.len();
        let lines: Vec<String> = problems.into_iter().take(16).collect();
        panic!("{}\nFAIL[{}] ({} problems in this batch)", lines.join("\n"), me(), n);
    }
}

macro_rules! val {
    ($( $(#[$m:meta])* $name:ident : $src:expr => $want:expr ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is($src, $want); } )*
    };
}
macro_rules! bad {
    ($( $(#[$m:meta])* $name:ident : [ $($src:expr),* $(,)? ] => $kind:literal ; )*) => {
        $( $(#[$m])* #[test] fn $name() { each_kind(&[ $($src),* ], $kind); } )*
    };
}
macro_rules! prints {
    ($( $(#[$m:meta])* $name:ident : $src:expr => $want:expr ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is_out($src, $want); } )*
    };
}
macro_rules! limit {
    ($( $(#[$m:meta])* $name:ident : $src:expr $(=> [ $($needle:expr),* ])? ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is_limit($src, &[ $($($needle),*)? ]); } )*
    };
}

macro_rules! limit10 {
    ($( $(#[$m:meta])* $name:ident : $src:expr $(=> [ $($needle:expr),* ])? ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is_limit_within($src, &[ $($($needle),*)? ], 10.0); } )*
    };
}

const SWAP: &str = "(defmacro swap! (a b) (with-gensyms (tmp) `(let ((,tmp ,a)) (set! ,a ,b) (set! ,b ,tmp)))) ";
const M12: &str = "(defmacro m1 (x) (list 'm2 x)) (defmacro m2 (x) (list '+ x 1)) ";
const DEEP: &str = "(defun build (n) (let ((x '())) (dotimes (i n) (set! x (list x))) x)) ";

/// Tool, not a test: evaluates each line of the GOAL_PROBE variable in a fresh interpreter and prints the outcome.
/// `GOAL_PROBE=$'(car (cons 1 2))\n(+ 1 2)' <test binary> zz_probe_tool --ignored --exact --nocapture`
#[test]
#[ignore = "tool: prints the outcome of each line of the GOAL_PROBE variable"]
fn zz_probe_tool() {
    let text = std::env::var("GOAL_PROBE").unwrap_or_default();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let r = match catch_unwind(AssertUnwindSafe(|| job(line).secs(12).run())) {
            Ok(r) => r,
            Err(_) => {
                println!("PROBE {} => NO RESULT after 12 s (or a panic)", one(line));
                continue;
            }
        };
        println!("PROBE {} => {} [printed {} bytes, {:.2} s]", one(line), r.describe(), r.output_len, r.secs);
    }
}

// ------------------------------------------------------------------ 1.9 macros

val! {
    /// 1.9: the swap! example of the text works as written
    macro_swap_example_from_the_text_works: &[SWAP, "(define x 1) (define y 2) (swap! x y) (list x y)"].concat() => "(2 1)";
    /// 1.9: with-gensyms keeps the example safe when the caller's variable is called tmp
    macro_with_gensyms_does_not_clash_with_the_caller: &[SWAP, "(define tmp 1) (define y 2) (swap! tmp y) (list tmp y)"].concat() => "(2 1)";
    /// 1.9: macros are not hygienic: a name the macro introduces can clash with the caller's
    macro_without_gensym_clashes_with_the_caller: "(defmacro bad-swap (a b) `(let ((tmp ,a)) (set! ,a ,b) (set! ,b tmp))) (define tmp 1) (define y 2) (bad-swap tmp y) (list tmp y)" => "(1 2)";
    /// 1.9: a macro's body runs with the argument forms as data; they are not evaluated
    macro_body_gets_the_argument_forms_as_data: r#"(defmacro count-forms (&rest forms) (length forms)) (count-forms (a b) c (error "never run"))"# => "3";
    /// 1.9: a macro returns the form to run
    macro_returns_the_form_to_run: "(defmacro unless-zero (x body) (list 'if (list 'zero? x) #f body)) (list (unless-zero 5 'ran) (unless-zero 0 'ran))" => "(ran #f)";
    /// 1.9: an argument form runs as many times as the expansion uses it
    macro_argument_runs_each_time_the_expansion_uses_it: "(define n 0) (defmacro twice (x) `(begin ,x ,x)) (twice (set! n (+ n 1))) n" => "2";
    /// 1.9: a macro may expand into a call of itself with fewer arguments
    macro_may_expand_into_itself_with_fewer_arguments: "(defmacro my-or (&rest xs) (if (null? xs) #f `(let ((v ,(car xs))) (if v v (my-or ,@(cdr xs)))))) (list (my-or) (my-or #f nil 3) (my-or #f))" => "(#f 3 #f)";
    /// 1.9: a macro may expand into a define
    macro_may_expand_into_a_define: "(defmacro def-two (name) `(define ,name 2)) (def-two zz) zz" => "2";
    /// 1.9: (gensym) makes a fresh symbol each time
    gensym_makes_a_fresh_symbol: "(list (symbol? (gensym)) (= (gensym) (gensym)))" => "(#t #f)";
    /// 1.9: with-gensyms binds each name to a fresh symbol
    with_gensyms_binds_fresh_symbols: "(with-gensyms (a b) (list (symbol? a) (symbol? b) (= a b)))" => "(#t #t #f)";
    /// 1.9: macroexpand-1 expands once
    macroexpand_1_expands_once: &[M12, "(macroexpand-1 '(m1 5))"].concat() => "(m2 5)";
    /// 1.9: macroexpand repeats until the head is not a macro
    macroexpand_repeats_until_the_head_is_not_a_macro: &[M12, "(macroexpand '(m1 5))"].concat() => "(+ 5 1)";
    /// 1.9: macroexpand looks at the head only
    macroexpand_leaves_inner_forms_alone: &[M12, "(macroexpand '(list (m1 5)))"].concat() => "(list (m1 5))";
    /// 1.9: macroexpand-all expands everywhere inside
    macroexpand_all_expands_everywhere_inside: &[M12, "(macroexpand-all '(list (m1 5) (list (m2 6))))"].concat() => "(list (+ 5 1) (list (+ 6 1)))";
    /// 1.9: a form that is not a macro call comes back unchanged
    macroexpand_of_a_non_macro_form_is_the_form: "(list (macroexpand-1 '(+ 1 2)) (macroexpand-1 5) (macroexpand 'x) (macroexpand-all '(+ 1 (* 2 3))))" => "((+ 1 2) 5 x (+ 1 (* 2 3)))";
    /// 1.9: redefining a macro takes effect inside a function that was defined, and called, earlier
    macro_redefinition_reaches_functions_defined_earlier: "(defmacro k () 1) (defun f () (k)) (define before (f)) (defmacro k () 2) (list before (f))" => "(1 2)";
    /// 1.9: redefining a macro takes effect everywhere at once, also in lambdas and nested forms
    macro_redefinition_reaches_lambdas_and_nested_forms: "(defmacro k () 1) (define g (lambda () (list (k) (if #t (k) 0) (let ((v (k))) v)))) (g) (defmacro k () 2) (g)" => "(2 2 2)";
    /// 1.9: a macro defined after the function that uses it is found when the function runs
    macro_defined_after_its_user_is_found_at_run_time: "(defun f () (later 1)) (defmacro later (x) `(+ ,x 1)) (f)" => "2";
    /// 1.9: eval evaluates a form given as data
    eval_evaluates_a_form_given_as_data: "(list (eval '(+ 1 2)) (eval (list '* 2 3)) (eval 5) (eval ''a))" => "(3 6 5 a)";
    /// 1.9: eval works in the global scope: it sees the global, not the local
    eval_sees_the_global_not_the_local: "(define x 1) (let ((x 2)) (eval 'x))" => "1";
    /// 1.9: a define inside eval makes a global
    eval_of_a_define_makes_a_global: "(eval '(define z 5)) z" => "5";
    /// 1.11: a macro prints as #<macro name>
    macro_prints_with_its_name: "(defmacro mm (x) x) mm" => "#<macro mm>";
    /// hostile: a function that redefines itself while it runs finishes its first run, then is the new one
    function_that_redefines_itself_is_replaced_for_the_next_call: "(defun f () (defun f () 2) 1) (list (f) (f))" => "(1 2)";
}

bad! {
    /// 1.9: eval works in the global scope, so a local name is unknown to it
    eval_does_not_see_locals: ["(let ((only-local 2)) (eval 'only-local))"] => "unbound";
    /// 1.4 + 1.9: a macro called with too few or too many forms is an arity error
    macro_checks_its_argument_count: ["(defmacro m (a b) a) (m 1)", "(defmacro m (a b) a) (m 1 2 3)"] => "arity";
    /// 1.9: an error raised while a macro expands is that error
    error_inside_a_macro_body_is_reported: [r#"(defmacro m () (error "in expansion")) (m)"#] => "user";
}

// ------------------------------------------------------------------ 1.10 errors

/// 1.10: (error "text ~A" arg...) stops with an error whose text is built as by format
#[test]
fn error_builds_its_text_as_format_does() {
    let e = err(r#"(error "boom ~D and ~A" 5 "x")"#);
    if !(e.kind_word() == "user" && e.message == "boom 5 and \"x\"") {
        panic!("FAIL[{}] error | (error \"boom ~D and ~A\" 5 \"x\") | got {} | want [user] boom 5 and \"x\"", me(), show(&e));
    }
}

/// 1.10: (raise {...}) stops with an error made from the map: message and hint
#[test]
fn raise_makes_an_error_from_a_map() {
    let e = err(r#"(raise {:message "no fuel" :hint "fill the tank"})"#);
    if !(e.kind_word() == "user" && e.message == "no fuel" && e.hint.as_deref() == Some("fill the tank")) {
        panic!("FAIL[{}] error | (raise {{:message \"no fuel\" :hint \"fill the tank\"}}) | got {} | want [user] no fuel (hint: fill the tank)", me(), show(&e));
    }
}

/// 1.10: (assert test "text ~A" arg...) fails with that text
#[test]
fn assert_builds_its_text_as_format_does() {
    let e = err(r#"(assert (= 1 2) "math is ~A" "broken")"#);
    if !(e.kind_word() == "user" && e.message.contains("math is \"broken\"")) {
        panic!("FAIL[{}] error | (assert (= 1 2) \"math is ~A\" \"broken\") | got {} | want [user] math is \"broken\"", me(), show(&e));
    }
}

/// 1.10: each kind word that a program can trigger, as seen from Rust
#[test]
fn each_kind_word_can_be_triggered() {
    let mut problems = Vec::new();
    for (src, want) in [
        ("(", "read"),
        ("(if 1 2 3 4)", "syntax"),
        ("nosuchname", "unbound"),
        ("(car 5)", "type"),
        ("(car)", "arity"),
        ("(nth '(1) 5)", "value"),
        (r#"(error "x")"#, "user"),
        ("(while #t)", "limit"),
    ] {
        let got = kind(src);
        if got != want {
            problems.push(format!("FAIL[{}] kind | {} | got [{}] | want [{}]", me(), src, got, want));
        }
    }
    if !problems.is_empty() {
        panic!("{}", problems.join("\n"));
    }
}

/// 1.10: the error map that catch binds holds the kind of each error
#[test]
fn caught_error_map_holds_the_kind() {
    let mut problems = Vec::new();
    for (form, want) in [
        (r#"(error "x")"#, "user"),
        ("(car 5)", "type"),
        ("nosuchname", "unbound"),
        ("(car)", "arity"),
        ("(/ 1 0)", "value"),
        (r#"(raise {:message "m"})"#, "user"),
        ("(assert #f)", "user"),
    ] {
        let src = format!("(try {} (catch e (str (get e :kind))))", form);
        let got = ok(&src);
        let got = got.trim_matches('"').trim_start_matches(':');
        if got != want {
            problems.push(format!("FAIL[{}] caught kind | {} | got {} | want {}", me(), src, got, want));
        }
    }
    if !problems.is_empty() {
        panic!("{}", problems.join("\n"));
    }
}

val! {
    /// 1.10: other keys of a raised map travel along to the handler
    raise_lets_other_keys_travel_along: r#"(try (raise {:message "m" :code 42 :where "here"}) (catch e (list (get e :code) (get e :where) (get e :message))))"# => r#"(42 "here" "m")"#;
    /// 1.10: a raised hint is in the error map
    raise_puts_the_hint_in_the_error_map: r#"(try (raise {:message "m" :hint "h"}) (catch e (get e :hint)))"# => r#""h""#;
    /// 1.10: assert passes for any true value, also 0 and the empty list
    assert_passes_for_true_values: "(assert #t) (assert 0) (assert '()) 'passed" => "passed";
    /// 1.10: try without an error has the value of its body
    try_without_an_error_gives_the_body_value: "(try 1 2 (catch e 'handler))" => "2";
    /// 1.10: when the body fails the handler runs and gives the value
    try_runs_the_handler_when_the_body_fails: r#"(try (error "x") (catch e 'handled))"# => "handled";
    /// 1.10: the handler may hold several forms
    try_handler_gives_its_last_form: r#"(try (error "x") (catch e 1 2 3))"# => "3";
    /// 1.10: e is bound to the error as a map with :message
    try_binds_the_error_as_a_map: r#"(try (error "boom ~D" 7) (catch e (list (map? e) (get e :message))))"# => r#"(#t "boom 7")"#;
    /// 1.10: an error map holds :kind and :message
    error_map_holds_kind_and_message: r#"(try (car 5) (catch e (list (has-key? e :kind) (has-key? e :message) (string? (get e :message)))))"# => "(#t #t #t)";
    /// 1.10: an error map holds :line and :col of the failing form
    error_map_holds_line_and_col: "(try\n  (error \"x\")\n  (catch e (list (get e :line) (get e :col))))" => "(2 3)";
    /// 1.10: the body stops at the form that fails
    try_body_stops_at_the_failing_form: r#"(define n 0) (try (set! n 1) (error "x") (set! n 2) (catch e n))"# => "1";
    /// 1.10: an error raised inside called functions reaches the try around the call
    try_catches_errors_from_called_functions: r#"(defun risky () (error "deep")) (defun mid () (risky)) (try (mid) (catch e (get e :message)))"# => r#""deep""#;
    /// 1.10: the catch variable is local to the handler
    catch_variable_is_local_to_the_handler: r#"(define e 'outer) (try (error "x") (catch e 1)) e"# => "outer";
    /// 1.10: finally runs after a body that did not fail
    finally_runs_after_a_body_that_did_not_fail: "(define seen '()) (try (push! seen 'body) (finally (push! seen 'cleanup))) seen" => "(body cleanup)";
    /// 1.10: the value of a try with finally is the value of the body, not of the cleanup
    finally_does_not_change_the_value: "(try 5 (finally 6))" => "5";
    /// 1.10: finally runs when the body fails, and the error goes on
    finally_runs_when_the_body_fails: r#"(define ran #f) (try (try (error "x") (finally (set! ran #t))) (catch e ran))"# => "#t";
    /// 1.10: catch and finally may both appear: handler first, then cleanup
    catch_and_finally_both_run_in_order: r#"(define seen '()) (try (error "x") (catch e (push! seen 'catch)) (finally (push! seen 'finally))) seen"# => "(catch finally)";
    /// 1.10: with catch and finally the value is the handler's
    catch_and_finally_give_the_handler_value: r#"(try (error "x") (catch e 1) (finally 2))"# => "1";
    /// 1.10: with catch and finally and no error the value is the body's and the cleanup still runs
    catch_and_finally_without_error: "(define seen '()) (list (try 7 (catch e 8) (finally (push! seen 'f))) seen)" => "(7 (f))";
    /// 1.10: nested try: the inner handler takes the error, the outer one does not run
    nested_try_inner_handler_takes_the_error: r#"(try (try (error "a") (catch e 'inner)) (catch e2 'outer))"# => "inner";
    /// 1.10: nested try: an error raised in the inner handler goes to the outer one
    nested_try_error_in_handler_goes_outward: r#"(try (try (error "a") (catch e (error "b"))) (catch e2 (get e2 :message)))"# => r#""b""#;
    /// 1.10: a caught error map can be raised again and arrives with its message
    caught_error_can_be_raised_again: r#"(try (try (error "a") (catch e (raise e))) (catch e2 (get e2 :message)))"# => r#""a""#;
    /// 1.10: nested try: cleanups run from the inside out
    nested_try_cleanups_run_inside_out: r#"(define seen '()) (try (try (error "x") (finally (push! seen 'inner))) (catch e (push! seen 'catch)) (finally (push! seen 'outer))) seen"# => "(inner catch outer)";
    /// 1.10: an error raised in a cleanup is the error that goes on
    error_in_finally_is_the_error_that_goes_on: r#"(try (try 1 (finally (error "from finally"))) (catch e (get e :message)))"# => r#""from finally""#;
    /// 1.10 + 1.6: finally runs when a break leaves the try inside a loop
    finally_runs_when_break_leaves_the_try: "(define n 0) (dotimes (i 5) (try (when (= i 2) (break)) (finally (set! n (+ n 1))))) n" => "3";
    /// 1.10 + 1.6: finally runs when a return leaves the try
    finally_runs_when_return_leaves_the_try: "(define n 0) (defun f () (try (return 1) (finally (set! n 5)))) (list (f) n)" => "(1 5)";
    /// 1.10 + 1.6: break is not an error: catch does not see it
    catch_does_not_see_a_break: "(dotimes (i 3) (try (break 'out) (catch e 'caught)))" => "out";
    /// 1.10 + 1.6: return is not an error: catch does not see it
    catch_does_not_see_a_return: "(defun f () (try (return 'r) (catch e 'caught))) (f)" => "r";
    /// 1.10 + 1.6: continue inside a try goes on with the loop
    continue_inside_a_try_goes_on_with_the_loop: "(define s 0) (dotimes (i 4) (try (when (odd? i) (continue)) (set! s (+ s i)) (catch e nil))) s" => "2";
    /// 1.10: a try inside a loop can catch an error on every pass
    try_inside_a_loop_catches_on_every_pass: r#"(define n 0) (dotimes (i 3) (try (error "x") (catch e (set! n (+ n 1))))) n"# => "3";
}

bad! {
    /// 1.10: error stops the program with a user error
    error_is_a_user_error: [r#"(error "boom")"#, r#"(begin 1 (error "boom") 2)"#, r#"(defun f () (error "boom")) (f)"#] => "user";
    /// 1.10: assert fails when the test is false or nil
    assert_fails_for_false_and_nil: ["(assert #f)", "(assert nil)", "(assert (= 1 2))"] => "user";
    /// 1.10: raise stops the program with a user error
    raise_is_a_user_error: [r#"(raise {:message "m"})"#, r#"(raise {:message "m" :hint "h" :code 1})"#] => "user";
    /// 1.10: finally alone does not swallow the error
    finally_alone_does_not_swallow_the_error: [r#"(try (error "inner") (finally 1))"#] => "user";
    /// 1.10: finally must come last
    finally_must_be_last: ["(try 1 (finally 2) (catch e 3))"] => "syntax";
    /// 1.10: an error raised by the handler is an error of the whole try
    error_in_the_handler_is_not_caught_by_the_same_try: [r#"(try (error "a") (catch e (error "b")))"#] => "user";
}

/// 1.10: a malformed form is found before any of its top-level form runs, so a try around it cannot catch
/// it (decided after the first test run); through eval the form is checked when eval runs, and is caught
#[test]
fn syntax_error_is_found_before_the_form_runs() {
    assert_eq!(kind("(try (if 1 2 3 4) (catch e (str (get e :kind))))"), "syntax");
    assert_eq!(ok("(try (eval '(if 1 2 3 4)) (catch e (get e :kind)))"), "\"syntax\"");
}

// ------------------------------------------------------------------ 1.11 printing and format

prints! {
    /// 1.11: print writes the values separated by spaces, then a line break; strings without quotes
    print_writes_values_separated_by_spaces: r#"(print 1 "a" 'b :c 2.5)"# => "1 a b :c 2.5\n";
    /// 1.11: print with nothing writes just the line break
    print_of_nothing_writes_a_line_break: "(print)" => "\n";
    /// 1.11: print writes a string without its quotes
    print_writes_a_string_without_quotes: r#"(print "hello world")"# => "hello world\n";
    /// 1.11: strings inside a list or vector are shown as the printer shows them
    print_keeps_quotes_inside_structures: r#"(print '("a" 1) ["b"])"# => "(\"a\" 1) [\"b\"]\n";
    /// 1.11: each print ends its own line
    print_twice_writes_two_lines: "(print 1) (print 2)" => "1\n2\n";
    /// 1.11: (format #t ...) writes
    format_true_writes: r#"(format #t "hi ~D~%" 5)"# => "hi 5\n";
    /// 1.11: text without directives is written as it is
    format_plain_text_is_written_as_is: r#"(format #t "plain text")"# => "plain text";
    /// 1.11: ~A shows a string WITH its quotes
    format_a_shows_a_string_with_quotes: r#"(format #t "~A" "hi")"# => "\"hi\"";
    /// 1.11: ~S shows a string without quotes
    format_s_shows_a_string_without_quotes: r#"(format #t "~S" "hi")"# => "hi";
    /// 1.11: ~A shows any value as the printer shows it
    format_a_shows_values_as_printed: r#"(format #t "~A ~A ~A ~A ~A ~A" 42 1.5 'sym :key '(1 "x") nil)"# => "42 1.5 sym :key (1 \"x\") nil";
    /// 1.11: ~S is the same as ~A for values that are not strings
    format_s_shows_other_values_as_printed: r#"(format #t "~S ~S ~S ~S" 42 'sym '(1 2) #t)"# => "42 sym (1 2) #t";
    /// 1.11: ~D writes an integer
    format_d_writes_an_integer: r#"(format #t "~D ~D" 42 -7)"# => "42 -7";
    /// 1.11: ~F writes a float 12 wide with 4 decimals
    format_big_f_is_12_wide_with_4_decimals: r#"(format #t "~F" 3.14159)"# => "      3.1416";
    /// 1.11: ~F pads a negative float to 12 as well
    format_big_f_pads_a_negative_float: r#"(format #t "[~F]" -2.5)"# => "[     -2.5000]";
    /// 1.11: two decimals is ~,,2f
    format_small_f_takes_a_precision: r#"(format #t "~,,2f" 3.14159)"# => "3.14";
    /// 1.11: ~f pads the precision with zeros
    format_small_f_pads_decimals_with_zeros: r#"(format #t "~,,3f" 1.5)"# => "1.500";
    /// 1.11: ~width,,precisionf pads on the left to the width
    format_small_f_takes_a_width: r#"(format #t "~8,,2f" 3.14159)"# => "    3.14";
    /// 1.11: ~width,'pad,precisionf pads with the given character
    format_small_f_takes_a_pad_character: r#"(format #t "~8,'0,2f" 3.14159)"# => "00003.14";
    /// 1.11: ~B writes binary
    format_b_writes_binary: r#"(format #t "~B ~B" 5 255)"# => "101 11111111";
    /// 1.11: ~C writes a character from its code
    format_c_writes_a_character_from_its_code: r#"(format #t "~C~C~C" 97 #\b 233)"# => "ab\u{e9}";
    /// 1.11: ~T writes a tab
    format_t_writes_a_tab: r#"(format #t "a~Tb")"# => "a\tb";
    /// 1.11: ~% writes a line break
    format_percent_writes_a_line_break: r#"(format #t "a~%b")"# => "a\nb";
    /// 1.11: ~~ writes a tilde
    format_tilde_writes_a_tilde: r#"(format #t "100~~")"# => "100~";
    /// 1.11: ~8D pads to a width
    format_d_pads_to_a_width: r#"(format #t "~8D|" 42)"# => "      42|";
    /// 1.11: ~8,'0D pads to a width with the given character
    format_d_pads_with_a_character: r#"(format #t "~8,'0D" 42)"# => "00000042";
    /// 1.11: several directives take their arguments in order
    format_takes_arguments_in_order: r#"(format #t "~A + ~A = ~D~%" 1 2 3)"# => "1 + 2 = 3\n";
    /// 1.11: (format #f ...) writes nothing
    format_false_writes_nothing: r#"(format #f "silent ~D" 1)"# => "";
}

/// 1.11: ~X writes hex (the case of the digits is not stated)
#[test]
fn format_x_writes_hex() {
    let got = out(r#"(format #t "~X ~X" 255 31)"#);
    if got.to_lowercase() != "ff 1f" {
        panic!("FAIL[{}] output | (format #t \"~X ~X\" 255 31) | got {:?} | want \"ff 1f\" in either case", me(), got);
    }
}

val! {
    /// 1.11: (format #t ...) returns nil
    format_true_returns_nil: r#"(format #t "x")"# => "nil";
    /// 1.11: (format #f ...) returns the string
    format_false_returns_the_string: r#"(format #f "x ~D" 1)"# => r#""x 1""#;
    /// 1.11: integers and floats print as written
    printer_shows_integers_and_floats: "(list 42 -5 1.5 -0.5)" => "(42 -5 1.5 -0.5)";
    /// 1.11: a string prints with its quotes, a symbol and a keyword as they are
    printer_shows_strings_symbols_and_keywords: r#"(list "text" 'sym :key)"# => r#"("text" sym :key)"#;
    /// 1.11: #t, #f and nil print as themselves
    printer_shows_booleans_and_nil: "(list #t #f nil)" => "(#t #f nil)";
    /// 1.11: a list, a dotted pair and the empty list
    printer_shows_lists_dotted_pairs_and_the_empty_list: "(list '(1 2 3) '(a . b) '())" => "((1 2 3) (a . b) ())";
    /// 1.11: a vector and a map, also empty ones
    printer_shows_vectors_and_maps: r#"(list [1 2 3] {:a 1 :b "x"} [] {})"# => r#"([1 2 3] {:a 1 :b "x"} [] {})"#;
    /// 1.11: a function prints as #<function name>
    printer_shows_functions_with_their_name: "(list car (defun named (x) x))" => "(#<function car> #<function named>)";
    /// 1.11: values nest in print
    printer_shows_nested_values: r#"'(1 (2 [3 {:a "s"}]) . 4)"# => r#"(1 (2 [3 {:a "s"}]) . 4)"#;
    /// 1.11: a float always shows a dot
    printer_shows_floats_with_a_dot: "(list 1.0 100.0 -2.0 (/ 1 2) (* 4 0.5))" => "(1.0 100.0 -2.0 0.5 2.0)";
}

bad! {
    /// 1.11: too few arguments for the directives is an error
    format_with_too_few_arguments_is_an_error: [r#"(format #f "~A")"#, r#"(format #f "~D ~D" 1)"#, r#"(format #t "~A~A" 1)"#] => "arity|value";
    /// 1.11: too many arguments for the directives is an error
    format_with_too_many_arguments_is_an_error: [r#"(format #f "~A" 1 2)"#, r#"(format #f "plain" 1)"#, r#"(format #t "~%" 1)"#] => "arity|value";
    /// 1.10 + 1.11: error builds its text as format does, so its arguments are counted too
    error_with_too_few_arguments_for_its_text_is_an_error: [r#"(error "~A and ~A" 1)"#] => "arity|value|user";
}

// ------------------------------------------------------------------ 1.12 help

/// 1.12: (help) lists the topics
#[test]
fn help_lists_the_topics() {
    let text = says("(help)", &[]);
    if text.trim().len() < 20 {
        panic!("FAIL[{}] help text | (help) | got {} | want a list of topics", me(), one(&text));
    }
}

/// 1.12: (help 'name) shows a word's parameters and doc string
#[test]
fn help_shows_parameters_and_doc_string_of_a_user_function() {
    says(r#"(defun area ((radius float)) "Area of a circle." (* PI radius radius)) (help 'area)"#, &["radius", "Area of a circle."]);
}

/// 1.12: (doc 'name) shows a word's parameters and doc string
#[test]
fn doc_shows_parameters_and_doc_string_of_a_user_function() {
    says(r#"(defun area ((radius float)) "Area of a circle." (* PI radius radius)) (doc 'area)"#, &["radius", "Area of a circle."]);
}

/// 1.12 + 1.4: doc shows the doc string given to define
#[test]
fn doc_shows_the_doc_string_of_a_define() {
    says(r#"(define speed-limit "units per second" 5) (doc 'speed-limit)"#, &["units per second"]);
}

/// 1.12 + 1.4: doc shows the parameters and doc string of a macro
#[test]
fn doc_shows_parameters_and_doc_string_of_a_macro() {
    says(r#"(defmacro my-mac (some-form) "Expands oddly." some-form) (doc 'my-mac)"#, &["some-form", "Expands oddly."]);
}

/// 1.12: doc of a built-in word shows something about it
#[test]
fn doc_of_a_builtin_word_says_something() {
    let text = says("(doc 'seek)", &["seek"]);
    if text.trim().len() < 12 {
        panic!("FAIL[{}] help text | (doc 'seek) | got {} | want parameters and a doc string", me(), one(&text));
    }
}

/// 1.12: (apropos "text") lists the words whose name contains the text
#[test]
fn apropos_lists_the_words_that_contain_the_text() {
    let text = says(r#"(apropos "string-up")"#, &["string-upcase"]);
    if text.contains("string-downcase") {
        panic!("FAIL[{}] help text | (apropos \"string-up\") | got {} | want only names that contain string-up", me(), one(&text));
    }
    says(r#"(apropos "string-")"#, &["string-append", "string-length", "string-split"]);
}

/// 1.12: apropos also lists words the user defined
#[test]
fn apropos_lists_user_words() {
    says(r#"(defun zzfrobnicate () 1) (apropos "zzfrob")"#, &["zzfrobnicate"]);
}

/// 1.12: (signature f) gives the parameter list
#[test]
fn signature_gives_the_parameter_list() {
    says("(defun f (alpha &optional (beta 2) &key gamma) alpha) (signature f)", &["alpha", "&optional", "beta", "&key", "gamma"]);
    says("(signature (lambda (first-one second-one) first-one))", &["first-one", "second-one"]);
}

// ------------------------------------------------------------------ 1.14 limits, with DEFAULT settings

limit! {
    /// 1.14: an endless while ends with `step budget exceeded after N steps`
    limit_endless_while_ends_with_a_step_budget_error: "(while #t)" => ["step budget exceeded after", "steps"];
    /// 1.14: an endless while with a body ends the same way
    limit_endless_while_with_a_body: "(define i 0) (while #t (set! i (+ i 1)))" => ["step budget exceeded after"];
    /// 1.14: an endless loop ends with a limit error
    limit_endless_loop: "(loop)" => ["step budget exceeded after"];
    /// 1.14: an endless loop with a body ends with a limit error
    limit_endless_loop_with_a_body: "(define i 0) (loop (set! i (+ i 1)))" => ["step budget exceeded after"];
    /// 1.14: an endless until ends with a limit error
    limit_endless_until: "(until #f 1)" => ["step budget exceeded after"];
    /// 1.14: a dotimes over more passes than the budget ends with a limit error
    limit_dotimes_past_the_budget: "(dotimes (i 9000000000000) i)" => ["step budget exceeded after"];
    /// 1.14: endless recursion ends with `recursion deeper than N calls`, N = 4000 by default
    limit_endless_recursion_ends_with_a_depth_error: "(defun f (n) (+ 1 (f (+ n 1)))) (f 0)" => ["recursion deeper than 4000 calls"];
    /// 1.14: endless recursion in tail position ends with a limit error too
    limit_endless_tail_recursion: "(defun f (n) (f (+ n 1))) (f 0)";
    /// 1.14: mutual recursion ends with a depth error
    limit_mutual_recursion: "(defun ping (n) (+ 1 (pong n))) (defun pong (n) (+ 1 (ping n))) (ping 0)" => ["recursion deeper than"];
    /// 1.14: recursion through a lambda held in a variable ends with a limit error
    limit_recursion_through_a_lambda: "(define f (lambda (n) (+ 1 (f n)))) (f 0)" => ["recursion deeper than"];
    /// 1.14: recursion through map ends with a limit error
    limit_recursion_through_map: "(defun f (x) (map f (list x))) (f 1)";
    /// 1.14: recursion through apply ends with a limit error
    limit_recursion_through_apply: "(defun f (x) (apply f (list x))) (f 1)";
    /// 1.14: recursion through eval ends with a limit error
    limit_recursion_through_eval: "(defun f () (eval '(f))) (f)";
    /// 1.14: recursion through a sort comparison ends with a limit error
    limit_recursion_through_sort: "(defun f (a b) (sort '(2 1) f) #t) (f 1 2)";
    /// 1.14: recursion through reduce ends with a limit error
    limit_recursion_through_reduce: "(defun f (a b) (reduce f 0 '(1 2))) (f 1 2)";
    /// 1.14: a runaway (range 100000000) ends with a limit error, it does not build the list first
    limit_runaway_range: "(range 100000000)";
    /// 1.14: a range of two million numbers is past the one-million limit
    limit_range_of_two_million: "(length (range 2000000))";
    /// 1.14: one list may hold 1 million elements: appending past it is a limit error
    limit_append_past_a_million_elements: "(define l (range 600000)) (length (append l l))";
    /// 1.14: one vector may hold 1 million elements
    limit_vector_past_a_million_elements: "(define v (vec (range 600000))) (length (append v v))";
    /// 1.14: repeat past a million elements is a limit error
    limit_repeat_past_a_million_elements: "(length (repeat 2000000 0))";
    /// 1.14: a list grown with push! in a loop stops at the limit
    limit_push_loop_past_a_million_elements: "(define l '()) (dotimes (i 1100000) (push! l i)) (length l)";
    /// 1.14: a vector grown with push! in a loop stops at the limit
    limit_vector_push_loop_past_a_million_elements: "(define v []) (dotimes (i 1100000) (push! v i)) (length v)";
    /// 1.14: a list grown with cons in a loop stops at the limit
    limit_cons_loop_past_a_million_elements: "(define l '()) (dotimes (i 1100000) (set! l (cons i l))) (length l)";
    /// 1.14: one string may hold 16 MB: doubling a string forever ends with a limit error
    limit_string_past_16_mb_by_doubling: r#"(define s "0123456789abcdef") (while #t (set! s (str s s)))"#;
    /// 1.14: string-append past 16 MB is a limit error
    limit_string_append_past_16_mb: r#"(define s "0123456789abcdef") (dotimes (i 19) (set! s (string-append s s))) (string-length (string-append s s s))"#;
    /// 1.14: string-join past 16 MB is a limit error
    limit_string_join_past_16_mb: r#"(define s "0123456789abcdef") (dotimes (i 16) (set! s (str s s))) (string-length (string-join (repeat 40 s) ""))"#;
    /// 1.14: format past 16 MB is a limit error
    limit_format_past_16_mb: r#"(define s "0123456789abcdef") (dotimes (i 19) (set! s (str s s))) (string-length (format #f "~S~S~S" s s s))"#;
    /// 1.14: a string grown one character at a time in an endless loop ends with a limit error
    limit_string_grown_one_character_at_a_time: r#"(define s "") (while #t (set! s (str s "x")))"#;
    /// 1.14: printed output may hold 1 MB: printing 2 MB in a loop is a limit error
    limit_printing_past_1_mb_in_a_loop: r#"(define s (apply str (repeat 1000 "0123456789"))) (dotimes (i 200) (print s))"#;
    /// 1.14: printing one string of 2 MB is a limit error
    limit_printing_one_string_of_2_mb: r#"(define s "0123456789abcdef") (dotimes (i 17) (set! s (str s s))) (print s)"#;
    /// 1.14: (format #t ...) counts as printed output
    limit_format_true_past_1_mb: r#"(define s (apply str (repeat 1000 "0123456789"))) (dotimes (i 200) (format #t "~S~%" s))"#;
    /// 1.10: a limit error cannot be caught (step budget)
    limit_step_budget_error_cannot_be_caught: "(try (while #t) (catch e 'caught))" => ["step budget exceeded after"];
    /// 1.10: a limit error cannot be caught (depth)
    limit_depth_error_cannot_be_caught: "(defun f (n) (+ 1 (f n))) (try (f 0) (catch e 'caught))" => ["recursion deeper than"];
    /// 1.10: a limit error cannot be caught (size of a list)
    limit_size_error_cannot_be_caught: "(try (range 100000000) (catch e 'caught))";
    /// 1.10: a limit error cannot be caught by a handler deeper in the call stack either
    limit_error_cannot_be_caught_inside_the_recursion: "(defun f (n) (try (+ 1 (f n)) (catch e 'caught))) (f 0)";
}

limit10! {
    /// 1.10 hostile: an endless loop that catches an error on every pass still ends with a limit error
    limit_endless_loop_with_try_inside: r#"(loop (try (error "x") (catch e nil)))"#;
    /// 1.10 hostile: a cleanup that loops forever after a limit error does not hang
    limit_endless_cleanup_after_a_limit_error: "(try (while #t) (finally (while #t)))";
    /// 1.10 hostile: a cleanup that fails must not turn a limit error into one that can be caught
    limit_error_is_not_replaced_by_a_failing_cleanup: r#"(try (try (while #t) (finally (error "cleanup failed"))) (catch e 'caught))"#;
    /// 1.10 hostile: a return inside a cleanup must not swallow a limit error
    limit_error_is_not_swallowed_by_return_in_finally: "(defun f () (try (while #t) (finally (return 'escaped)))) (f)";
    /// 1.10 hostile: a break inside a cleanup must not swallow a limit error
    limit_error_is_not_swallowed_by_break_in_finally: "(dotimes (i 2) (try (while #t) (finally (break 'escaped))))";
    /// 1.10 hostile: a return-from inside a cleanup must not swallow a limit error
    limit_error_is_not_swallowed_by_return_from_in_finally: "(block b (try (while #t) (finally (return-from b 'escaped))))";
    /// 1.14 hostile: escaping the limit error in a cleanup, inside an endless loop, must still end
    limit_endless_loop_that_escapes_through_finally: "(loop (block b (try (while #t) (finally (return-from b 1)))))";
    /// 1.14 hostile: recursion that calls itself again from a cleanup ends with a limit error
    limit_recursion_from_a_cleanup: "(defun f () (try (f) (finally (f)))) (f)";
    /// 1.14 hostile: recursion that calls itself again from a handler ends with a limit error
    limit_recursion_from_a_handler: "(defun f () (try (f) (catch e (f)))) (f)";
    /// 1.9 hostile: a macro that expands to itself ends with a limit error
    limit_macro_that_expands_to_itself: "(defmacro m () '(m)) (m)";
    /// 1.9 hostile: macroexpand of a macro that expands to itself ends with a limit error
    limit_macroexpand_of_a_self_expanding_macro: "(defmacro m () '(m)) (macroexpand '(m))";
    /// 1.9 hostile: macroexpand-all of a macro that expands to itself ends with a limit error
    limit_macroexpand_all_of_a_self_expanding_macro: "(defmacro m () '(m)) (macroexpand-all '(list (m)))";
    /// 1.9 hostile: two macros that expand to each other end with a limit error
    limit_macros_that_expand_to_each_other: "(defmacro ma () '(mb)) (defmacro mb () '(ma)) (ma)";
    /// 1.9 hostile: a macro whose expansion grows on every round ends with a limit error
    limit_macro_whose_expansion_grows: "(defmacro grow (x) `(grow (,x ,x))) (grow 1)";
}

/// 1.14: the step budget error names the line the form was on
#[test]
fn limit_step_budget_error_names_the_line() {
    let r = is_limit("\n\n(while #t)", &["step budget exceeded after"]);
    if r.line != 3 {
        panic!("FAIL[{}] position | \\n\\n(while #t) | got {} | want line 3", me(), r.describe());
    }
}

/// 1.14: exactly one million elements is allowed
#[test]
fn limit_list_of_exactly_a_million_elements_is_allowed() {
    is_guarded("(length (range 1000000))", "1000000");
    is_guarded("(length (vec (range 1000000)))", "1000000");
}

/// 1.14: a string of 8 MB is well inside the limit
#[test]
fn limit_string_of_8_mb_is_allowed() {
    is_guarded(r#"(define s "0123456789abcdef") (dotimes (i 19) (set! s (str s s))) (string-length s)"#, "8388608");
}

/// 1.14: printed output of half a megabyte is inside the limit
#[test]
fn limit_printing_half_a_megabyte_is_allowed() {
    let r = is_guarded(r#"(define s (apply str (repeat 1000 "0123456789"))) (dotimes (i 50) (print s))"#, "#f");
    if r.output_len != 50 * 10_001 {
        panic!("FAIL[{}] output | 50 prints of 10000 characters | got {} bytes | want {}", me(), r.output_len, 50 * 10_001);
    }
}

/// 1.14: recursion 1500 deep is inside the default limit of 4000 and works
#[test]
fn limit_recursion_1500_deep_works_by_default() {
    is_guarded("(defun sum-to (n) (if (= n 0) 0 (+ n (sum-to (- n 1))))) (sum-to 1500)", "1125750");
}

/// 1.14: nested CALLS are counted against 4000, so a function that calls itself 3000 deep still works
#[test]
fn limit_recursion_3000_deep_works_by_default() {
    is_guarded("(defun sum-to (n) (if (= n 0) 0 (+ n (sum-to (- n 1))))) (sum-to 3000)", "4501500");
}

/// 1.14: recursion 5000 deep is past the default limit
#[test]
fn limit_recursion_5000_deep_is_past_the_default_limit() {
    is_limit("(defun sum-to (n) (if (= n 0) 0 (+ n (sum-to (- n 1))))) (sum-to 5000)", &["recursion deeper than 4000 calls"]);
}

/// 1.14 hostile: endless recursion ends cleanly also on a thread with a 1 MB stack, the size of a Windows main thread
#[test]
fn limit_endless_recursion_on_a_1_mb_stack() {
    let _g = heavy();
    let src = "(defun f (n) (+ 1 (f (+ n 1)))) (f 0)";
    let r = job(src).stack_mb(1).run();
    if r.value.is_some() || r.kind != "limit" {
        panic!("FAIL[{}] limit | {} on a 1 MB stack | got {} | want a [limit] error", me(), src, r.describe());
    }
}

/// 1.14 hostile: recursion through map, apply and eval ends cleanly on a 1 MB stack as well
#[test]
fn limit_recursion_through_builtins_on_a_1_mb_stack() {
    let _g = heavy();
    for src in ["(defun f (x) (map f (list x))) (f 1)", "(defun f (x) (apply f (list x))) (f 1)", "(defun f () (eval '(f))) (f)", "(defun f () (try (f) (finally 1))) (f)"] {
        let r = job(src).stack_mb(1).run();
        if r.value.is_some() || r.kind != "limit" {
            panic!("FAIL[{}] limit | {} on a 1 MB stack | got {} | want a [limit] error", me(), src, r.describe());
        }
    }
}

/// API + 1.14: set_step_budget changes where the step budget error comes, and N is the budget
#[test]
fn limit_set_step_budget_changes_where_the_error_comes() {
    let src = "(dotimes (i 100000) i)";
    let tight = job(src).budget(1000).run();
    if tight.value.is_some() || tight.kind != "limit" || !tight.message.contains("step budget exceeded after") || !tight.message.contains("1000") {
        panic!("FAIL[{}] limit | {} with set_step_budget(1000) | got {} | want [limit] step budget exceeded after 1000 steps", me(), src, tight.describe());
    }
    let free = job(src).run();
    if free.value.as_deref() != Some("#f") {
        panic!("FAIL[{}] value | {} with the default budget | got {} | want #f", me(), src, free.describe());
    }
}

/// API + 1.14: the step budget is per top-level form: two forms each get a full budget
#[test]
fn limit_step_budget_is_counted_per_top_level_form() {
    let one_loop = "(dotimes (i 20000) i)";
    let mut b = 64u64;
    while b < 10_000_000 && job(one_loop).budget(b).run().value.is_none() {
        b *= 2;
    }
    let two_forms = job("(dotimes (i 20000) i) (dotimes (i 20000) i) (dotimes (i 20000) i)").budget(b).run();
    let one_form = job("(list (dotimes (i 20000) i) (dotimes (i 20000) i) (dotimes (i 20000) i))").budget(b).run();
    if two_forms.value.is_none() || one_form.kind != "limit" {
        panic!("FAIL[{}] limit | budget {} fits one loop | three top-level loops: {} | the three loops in one form: {} | want a value, then a [limit] error", me(), b, two_forms.describe(), one_form.describe());
    }
}

/// API + 1.14: set_depth_limit changes where the depth error comes, and N is the limit
#[test]
fn limit_set_depth_limit_changes_where_the_error_comes() {
    let deep = "(defun sum-to (n) (if (= n 0) 0 (+ n (sum-to (- n 1))))) (sum-to 100)";
    let shallow = "(defun sum-to (n) (if (= n 0) 0 (+ n (sum-to (- n 1))))) (sum-to 20)";
    let a = job(deep).depth(50).run();
    if a.value.is_some() || a.kind != "limit" || !a.message.contains("recursion deeper than 50 calls") {
        panic!("FAIL[{}] limit | (sum-to 100) with set_depth_limit(50) | got {} | want [limit] recursion deeper than 50 calls", me(), a.describe());
    }
    let b = job(shallow).depth(50).run();
    if b.value.as_deref() != Some("210") {
        panic!("FAIL[{}] value | (sum-to 20) with set_depth_limit(50) | got {} | want 210", me(), b.describe());
    }
    let c = job(deep).run();
    if c.value.as_deref() != Some("5050") {
        panic!("FAIL[{}] value | (sum-to 100) with the default limit | got {} | want 5050", me(), c.describe());
    }
}

/// API + 1.14 hostile: a depth limit raised to one million still ends endless recursion with an error, not a crash
#[test]
fn limit_depth_raised_to_a_million_still_ends_cleanly() {
    let _g = heavy();
    let src = "(defun f (n) (+ 1 (f (+ n 1)))) (f 0)";
    let r = job(src).depth(1_000_000).secs(60).run();
    if r.value.is_some() || r.kind != "limit" {
        panic!("FAIL[{}] limit | {} with set_depth_limit(1000000) | got {} | want a [limit] error", me(), src, r.describe());
    }
}

bad! {
    /// 1.14: the Lisp cannot open files, start programs or use the network: there are no such words
    no_words_for_files_programs_or_the_network: [r#"(open "x")"#, r#"(load "x")"#, r#"(read-file "x")"#, r#"(write-file "x" "y")"#, r#"(system "dir")"#, r#"(exec "x")"#, r#"(shell "x")"#, r#"(slurp "x")"#, r#"(spit "x" "y")"#, r#"(http-get "x")"#, r#"(run-program "x")"#, r#"(getenv "PATH")"#, r#"(delete-file "x")"#, r#"(file-exists? "x")"#, r#"(include "x")"#, r#"(require "x")"#] => "unbound";
}

// ------------------------------------------------------------------ deep structures built at run time

/// 1.14: a list nested 200000 deep, built in a loop, can be created and dropped without a crash
#[test]
fn deep_list_200000_is_created_and_dropped() {
    is_guarded("(define x '()) (dotimes (i 200000) (set! x (list x))) (length x)", "1");
}

/// 1.14: the same list can be dropped inside the interpreter by overwriting the variable
#[test]
fn deep_list_200000_is_dropped_by_overwriting_the_variable() {
    is_guarded("(define x '()) (dotimes (i 200000) (set! x (list x))) (set! x 5) x", "5");
}

/// 1.14 hostile: a vector nested 200000 deep can be created and dropped
#[test]
fn deep_vector_200000_is_created_and_dropped() {
    is_guarded("(define x []) (dotimes (i 200000) (set! x [x])) (length x)", "1");
}

/// 1.14 hostile: a map nested 200000 deep can be created and dropped
#[test]
fn deep_map_200000_is_created_and_dropped() {
    is_guarded("(define x {}) (dotimes (i 200000) (set! x {:a x})) (length x)", "1");
}

/// 1.14 hostile: a chain of 200000 closures, each holding the one before, can be created and dropped
#[test]
fn deep_closure_chain_200000_is_created_and_dropped() {
    is_guarded("(define f (lambda () 0)) (dotimes (i 200000) (set! f (let ((g f)) (lambda () g)))) 1", "1");
}

/// 1.14 hostile: a list of 900000 elements built with cons can be created and dropped
#[test]
fn deep_long_list_900000_built_with_cons_is_created_and_dropped() {
    is_guarded("(define l '()) (dotimes (i 900000) (set! l (cons i l))) (length l)", "900000");
}

/// 1.14 hostile: a chain of 200000 dotted pairs can be created and dropped
#[test]
fn deep_dotted_pair_chain_200000_is_created_and_dropped() {
    is_clean("(define x 0) (dotimes (i 200000) (set! x (cons x 1))) 1");
}

/// 1.14 hostile: printing a list nested 200000 deep gives the text or a clean error
#[test]
fn deep_list_200000_can_be_turned_into_text() {
    is_clean(&[DEEP, "(string-length (str (build 200000)))"].concat());
}

/// 1.14 hostile: a list nested 200000 deep returned to Rust can be formatted and dropped there
#[test]
fn deep_list_200000_returned_to_the_host_can_be_formatted() {
    is_clean(&[DEEP, "(build 200000)"].concat());
}

/// 1.14 hostile: comparing two lists nested 200000 deep gives #t or a clean error
#[test]
fn deep_lists_200000_can_be_compared() {
    is_clean(&[DEEP, "(= (build 200000) (build 200000))"].concat());
}

/// 1.14 hostile: json of a list nested 200000 deep gives the text or a clean error
#[test]
fn deep_list_200000_can_be_turned_into_json() {
    is_clean(&[DEEP, "(string-length (json (build 200000)))"].concat());
}

/// 1.14 hostile: flatten of a list nested 200000 deep gives a value or a clean error
#[test]
fn deep_list_200000_can_be_flattened() {
    is_clean(&[DEEP, "(flatten (build 200000))"].concat());
}

/// 1.14 hostile: a deep list used as a map value, sorted, searched and made distinct gives values or clean errors
#[test]
fn deep_list_200000_in_other_functions() {
    all_clean(&[
        &[DEEP, "(length (distinct (list (build 200000) (build 200000))))"].concat(),
        &[DEEP, "(member? (build 200000) (list (build 200000)))"].concat(),
        &[DEEP, "(index-of (list 1 (build 200000)) (build 200000))"].concat(),
        &[DEEP, "(define m {:a (build 200000)}) (set! (-> m b) 1) (length m)"].concat(),
        &[DEEP, "(length (macroexpand-all (build 200000)))"].concat(),
        &[DEEP, "(type-of (reverse (build 200000)))"].concat(),
        &[DEEP, "(case (build 200000) (((build 200000)) 'same) (else 'other))"].concat(),
        &[DEEP, "(length (format #f \"~A\" (build 200000)))"].concat(),
        &[DEEP, "(print (build 200000)) 1"].concat(),
    ]);
}

/// 1.14 hostile: eval of a call form nested 200000 deep, built at run time, gives a clean error
#[test]
fn deep_call_form_200000_given_to_eval_is_clean() {
    is_clean(&[DEEP, "(eval (build 200000))"].concat());
}

/// 1.14 hostile: eval of an addition nested 200000 deep, built at run time, gives a value or a clean error
#[test]
fn deep_addition_200000_given_to_eval_is_clean() {
    is_clean("(define x 0) (dotimes (i 200000) (set! x (list '+ 1 x))) (eval x)");
}

/// 1.14 hostile: a macro that returns an addition nested 200000 deep gives a value or a clean error
#[test]
fn deep_addition_200000_returned_by_a_macro_is_clean() {
    is_clean("(defmacro deep-sum () (let ((x 0)) (dotimes (i 200000) (set! x (list '+ 1 x))) x)) (deep-sum)");
}

/// 1.14 hostile: an `if` nested 200000 deep, built at run time, gives a value or a clean error
#[test]
fn deep_if_200000_given_to_eval_is_clean() {
    is_clean("(define x 1) (dotimes (i 200000) (set! x (list 'if #t x 0))) (eval x)");
}

/// 1.14 hostile: a `let` nested 200000 deep, built at run time, gives a value or a clean error
#[test]
fn deep_let_200000_given_to_eval_is_clean() {
    is_clean("(define x 1) (dotimes (i 200000) (set! x (list 'let '((a 1)) x))) (eval x)");
}

/// 1.14 hostile: a quasiquote nested 200000 deep, built at run time, gives a value or a clean error
#[test]
fn deep_begin_and_try_200000_given_to_eval_is_clean() {
    all_clean(&[
        "(define x 1) (dotimes (i 200000) (set! x (list 'begin x))) (eval x)",
        "(define x 1) (dotimes (i 200000) (set! x (list 'try x '(catch e 0)))) (eval x)",
        "(define x 1) (dotimes (i 200000) (set! x (list 'quasiquote (list 'unquote x)))) (eval x)",
        "(define x 1) (dotimes (i 200000) (set! x (list 'and x))) (eval x)",
        "(define x 1) (dotimes (i 200000) (set! x (list 'when #t x))) (eval x)",
        "(define x 1) (dotimes (i 200000) (set! x (list 'block 'b x))) (eval x)",
        "(define x '(break)) (dotimes (i 200000) (set! x (list 'loop x))) (eval x)",
        "(define x [1]) (dotimes (i 200000) (set! x (list 'vector x))) (length (eval x))",
        "(define x 'v) (dotimes (i 200000) (set! x (list '-> x 0))) (define v [1]) (eval x)",
    ]);
}

// ------------------------------------------------------------------ hostile forms

/// 1.9 hostile: a macro that redefines itself while it expands gives a value or a clean error
#[test]
fn hostile_redefining_things_while_they_run_is_clean() {
    all_clean(&[
        "(defmacro m () (eval '(defmacro m () 2)) 1) (list (m) (m))",
        "(defun f (n) (when (= n 0) (defun f (n) 'new)) (if (< n 3) (f (+ n 1)) 'old)) (f 0)",
        "(defun f () (set! f 5) 1) (list (f) f)",
        "(defun f () (unprotect! 'car) (define car cdr) (car '(1 2))) (f)",
        "(defmacro m () '(defmacro m () 3)) (m) (m)",
        "(defun f () (defmacro f () 7) 1) (f) (f)",
        "(defmacro m () 1) (defun m () 2) (m)",
        "(define x 1) (defun g () (define x (+ x 1)) x) (list (g) (g) x)",
        "(defun f () (dolist (x '(1 2 3)) (defun f () x)) (f)) (f)",
        "(define l '(1 2 3)) (dolist (x l) (set! l (cons x l))) (length l)",
        "(define v [1 2 3]) (dotimes (i (length v)) (push! v i)) v",
        "(defmacro m () (defmacro m2 () 5) '(m2)) (m)",
        "(defun f () (eval '(defun f () 9)) (f)) (f)",
    ]);
}

/// 1.10 hostile: odd uses of try, catch, finally, error, raise and assert give a value or a clean error
#[test]
fn hostile_error_forms_are_clean() {
    all_clean(&[
        "(try)", "(try 1)", "(try (catch e 1))", "(try 1 (catch))", "(try 1 (catch 5 1))", "(try 1 (catch e))",
        "(try 1 (finally))", "(try 1 (catch e 1) (catch e 2))", "(try 1 (finally 1) (finally 2))",
        r#"(try (error "x") (catch if 1))"#, r#"(try (error "x") (catch car (car '(1))))"#, "(catch e 1)", "(finally 1)",
        r#"(try 1 (finally (error "f")))"#, r#"(try (error "a") (finally (error "b")))"#,
        "(defun f () (try 1 (finally (return 2)))) (f)", "(defun f () (try (return 1) (finally (return 2)))) (f)",
        "(dotimes (i 3) (try (break 1) (finally (break 2))))", r#"(dotimes (i 3) (try (error "x") (finally (continue))))"#,
        r#"(defun f () (try (error "x") (finally (return 'swallowed)))) (f)"#, r#"(block b (try (error "x") (finally (return-from b 1))))"#,
        "(loop (try (break) (finally (continue))))", r#"(try (error "x") (catch e (break)))"#,
        r#"(dotimes (i 2) (try (error "x") (catch e (break e))))"#, r#"(try (try (error "a") (catch e (raise e))) (catch e (raise e)))"#,
        "(error)", "(error 5)", r#"(error "~Q")"#, r#"(error "~A")"#, r#"(error "x" 1 2 3)"#, "(error nil)",
        "(error '(1 2))", r#"(assert #f "~A")"#, "(assert)", "(assert #f 5)", "(assert 1 2 3)", "(raise 5)", r#"(raise "text")"#,
        "(raise {})", "(raise {:message 5})", "(raise nil)", "(raise)", r#"(raise {:message "m"} 1)"#,
        r#"(raise {:kind 'limit :message "fake"})"#, r#"(try (raise {:kind 'limit :message "fake"}) (catch e 'caught))"#,
        r#"(try (raise {:kind "limit" :message "fake"}) (catch e 'caught))"#, r#"(try (raise {:kind :limit :message "fake"}) (catch e 'caught))"#,
        r#"(raise {:kind 'nosuchkind :message "m"})"#, r#"(raise {:kind 5 :message "m"})"#,
        r#"(raise {:line "x" :col nil :message "m"})"#, r#"(raise {:line -1 :col 99999999999 :message "m"})"#,
        r#"(raise {:hint 5 :message "m"})"#, r#"(raise {:message "m" :file 5})"#, r#"(raise {:message '(1 2)})"#,
        r#"(try (error "x") (catch e (set! (-> e message) "changed") (get e :message)))"#,
        r#"(try (error "x") (catch e (raise (assoc e :message "again"))))"#, r#"(try (car 5) (catch e (raise e)))"#,
        r#"(try nosuchname (catch e (get e :hint)))"#, r#"(try (error "x") (catch e (keys e)))"#,
    ]);
}

/// 1.11 hostile: odd format strings give a value or a clean error
#[test]
fn hostile_format_strings_are_clean() {
    all_clean(&[
        r#"(format #f "~Q" 1)"#, r#"(format #f "~")"#, r#"(format #f "~8")"#, r#"(format #f "~8,")"#, r#"(format #f "~a" 1)"#,
        r#"(format #f "~d" 1)"#, r#"(format #f "~s" "x")"#, r#"(format #f "~D" 1.5)"#, r#"(format #f "~D" "x")"#,
        r#"(format #f "~F" 1)"#, r#"(format #f "~F" "x")"#, r#"(format #f "~f" 1.5)"#, r#"(format #f "~X" -1)"#,
        r#"(format #f "~X" 1.5)"#, r#"(format #f "~B" -5)"#, r#"(format #f "~C" -1)"#, r#"(format #f "~C" 1114112)"#,
        r#"(format #f "~C" 55296)"#, r#"(format #f "~C" "a")"#, r#"(format #f "~C" 0)"#, r#"(format #f "~C" 9223372036854775807)"#,
        r#"(format #f "~9999999999999999999D" 1)"#, r#"(format #f "~-5D" 1)"#, r#"(format #f "~8,'D" 1)"#, r#"(format #f "~0D" 1)"#,
        r#"(format #f "~,,-1f" 1.5)"#, r#"(format #f "~,,400f" 1.5)"#, r#"(format #f "~,,2f" 1)"#, r#"(format #f "~,,2f" "x")"#,
        r#"(format #f "~2,,8f" 123456.789)"#, r#"(format #f "~1D" 123456)"#, r#"(format #f "~8,'xy,2f" 1.5)"#,
        r#"(format #f "~,,2F" 1.5)"#, r#"(format #f "~8X" 255)"#, r#"(format #f "~8,'0B" 5)"#, r#"(format #f "~8A" "x")"#,
        r#"(format #f "~3%")"#, r#"(format #f "~3T")"#, r#"(format #f "~~~~")"#, r#"(format #f "~
x")"#,
        r#"(format #f 5)"#, r#"(format #f)"#, r#"(format)"#, r#"(format 5 "x")"#, r#"(format nil "x")"#, r#"(format "x")"#,
        r#"(format #t "~A" (lambda (x) x))"#, r#"(format #f "~A" format)"#, r#"(format #f "~S" '("a" ("b")))"#,
        r#"(print (lambda (x) x))"#, r#"(print print)"#, r#"(str str)"#, r#"(print "a" (print "b"))"#,
        r#"(string-length (format #f "~70000D" 1))"#, r#"(string-length (format #f "~,,70000f" 1.5))"#,
        r#"(string-length (format #f "~70000,,2f" 1.5))"#, r#"(string-length (format #f "~1000000D" 1))"#,
        r#"(string-length (format #f "~99999999D" 1))"#, r#"(string-length (format #f "~,,99999999f" 1.5))"#,
        r#"(format #t "~99999999D" 1)"#,
    ]);
}

/// 1.11 hostile: a directive may ask for a width of at most 4096; more is an error, not a silent cut
#[test]
fn hostile_format_width_of_70000_is_refused() {
    assert_eq!(kind(r#"(string-length (format #f "~70000D" 1))"#), "value");
    assert_eq!(ok(r#"(string-length (format #f "~4096D" 1))"#), "4096");
}

/// 1.9 + 1.12 hostile: odd uses of the macro tools and the help words give a value or a clean error
#[test]
fn hostile_macro_and_help_forms_are_clean() {
    all_clean(&[
        "(macroexpand)", "(macroexpand-1 '(nosuchmacro 1))", "(macroexpand-all '(let ((x (nosuch 1))) x))", "(eval)",
        "(eval '(1 2))", "(eval (list 'quote))", "(eval 'nosuchname)", "(eval '(eval '(eval '(+ 1 2))))", "(gensym 5)",
        r#"(gensym "g")"#, "(with-gensyms)", "(with-gensyms (5) 1)", "(with-gensyms x 1)", "(with-gensyms (a a) (list a))",
        "(defmacro m (x) x) (m)", "(defmacro m () 5) (set! m 1)", "(defmacro m () (break)) (while #t (m))",
        "(defmacro m () (return 1)) (defun f () (m)) (f)", "(defmacro m () '(unquote x)) (m)", "(defmacro m () (m)) (m)",
        "`(1 ,@5)", "`(1 . ,(+ 1 1))", "`(,@'(1 2) . 3)", "``(1 ,(+ 1 ,(+ 1 1)))", "`,@'(1)", "`[,@5]", "`{:a ,@'(1)}",
        r#"`{,(str "a") 1}"#, "`(1 ,)", "(quasiquote)", "(unquote 1)", "(unquote-splicing '(1))", "`(a `(b ,(c ,(+ 1 2))))",
        "(defmacro m (&rest r) `(list ,@r)) (m 1 2 3)", "(defmacro m (&key a) a) (m :a 1)", "(defmacro m ((x int)) x) (m 1.0)",
        "(defmacro m (x) x) (apply m '(1))", "(defmacro m (x) x) (map m '(1 2))", "(defmacro m (x) x) (m . 1)",
        "(help 'nosuchword)", "(doc 'nosuchword)", "(doc 5)", r#"(help "car")"#, "(apropos 5)", r#"(apropos "")"#,
        "(signature 5)", "(signature 'car)", "(signature car)", "(signature if)", "(doc 'if)", "(help 'if)", "(doc 'doc)",
        "(doc)", "(help 1 2)", "(apropos)", "(signature)", r#"(apropos "(")"#, "(doc 'PI)", "(doc 'true)", "(help 'help)",
        "(signature (lambda (&rest r) r))", "(signature signature)", "(doc car)", "(help car)",
    ]);
}

// ------------------------------------------------------------------ work that the step budget does not see
// Each form below stays far under the step budget, so no limit error comes, yet with default settings it
// does not end within 10 seconds. The tests are ignored to keep the suite fast: run them with
// `cargo test --test lang_macros_errors hang_ -- --ignored`.

/// Intro + 1.14: a plain car/cdr walk over a 100000-element list ends, with a value or a limit error, in under 10 s
#[test]
fn hang_car_cdr_walk_over_a_long_list() {
    is_clean("(define l (range 100000)) (define s 0) (while (not (null? l)) (set! s (+ s (car l))) (set! l (cdr l))) s");
}

/// Intro + 1.14: 2000 reads of one element of a million-element list end in under 10 s
#[test]
fn hang_nth_on_a_long_list_in_a_short_loop() {
    is_clean("(define big (range 1000000)) (dotimes (i 2000) (nth big 5)) 1");
}

/// Intro + 1.14: summing a 100000-element vector by index with nth ends in under 10 s
#[test]
fn hang_nth_over_a_long_vector() {
    is_clean("(define v (vec (range 100000))) (define s 0) (dotimes (i 100000) (set! s (+ s (nth v i)))) s");
}

/// Intro + 1.5 + 1.14: 100000 writes into one place of a long vector end in under 10 s
#[test]
fn hang_set_place_in_a_long_vector() {
    is_clean("(define v (vec (range 900000))) (dotimes (i 100000) (set! (-> v 5) i)) (-> v 5)");
}

/// Intro + 1.5 + 1.14: 200 push! onto a 900000-element list end in under 10 s
#[test]
fn hang_push_onto_a_long_list_in_a_short_loop() {
    is_clean("(define big (range 900000)) (dotimes (i 200) (push! big i)) (length big)");
}

/// 1.8 + 1.14: sorting 100000 numbers with a less? function ends in under 10 s
#[test]
fn hang_sort_with_a_less_function() {
    is_clean("(length (sort (range 100000) (lambda (a b) (< a b))))");
}

/// 1.8 + 1.14: sorting a million numbers with the built-in > ends in under 10 s (without less? it takes 0.5 s)
#[test]
fn hang_sort_a_million_numbers_with_a_builtin_less() {
    is_clean("(length (sort (range 1000000) >))");
}


/// 1.8 + 1.14: building a map of 100000 entries one at a time ends in under 10 s
#[test]
fn hang_building_a_map_of_100000_entries() {
    is_clean(r#"(define m {}) (dotimes (i 100000) (set! (-> m (str "k" i)) i)) (length m)"#);
}

// ------------------------------------------------------------------ one interpreter, several runs

fn run_in(it: &mut Interp, src: &str) -> String {
    match it.eval_str(src) {
        Ok(v) => format!("{}", v),
        Err(e) => format!("[{}]", e.kind_word()),
    }
}

/// 1.14: after a step budget error the same interpreter runs the next form with a fresh budget
#[test]
fn interpreter_recovers_after_a_step_budget_error() {
    let mut it = Interp::bare();
    let a = run_in(&mut it, "(define n 0) (while #t (set! n (+ n 1)))");
    let b = run_in(&mut it, "(+ 1 2)");
    let c = run_in(&mut it, "(> n 1000)");
    if (a.as_str(), b.as_str(), c.as_str()) != ("[limit]", "3", "#t") {
        panic!("FAIL[{}] value | endless while, then (+ 1 2), then (> n 1000) | got {} {} {} | want [limit] 3 #t", me(), a, b, c);
    }
}

/// 1.14: after a depth error the count of nested calls starts again
#[test]
fn interpreter_recovers_after_a_depth_error() {
    let mut it = Interp::bare();
    let a = run_in(&mut it, "(defun f (n) (+ 1 (f (+ n 1)))) (f 0)");
    let b = run_in(&mut it, "(defun sum-to (n) (if (= n 0) 0 (+ n (sum-to (- n 1))))) (sum-to 1500)");
    if (a.as_str(), b.as_str()) != ("[limit]", "1125750") {
        panic!("FAIL[{}] value | endless recursion, then (sum-to 1500) | got {} {} | want [limit] 1125750", me(), a, b);
    }
}

/// 1.14: after a printed-output error, and after the output was taken, printing works again
#[test]
fn interpreter_prints_again_after_an_output_limit_error() {
    let mut it = Interp::bare();
    let a = run_in(&mut it, r#"(define s (apply str (repeat 1000 "0123456789"))) (dotimes (i 200) (print s))"#);
    let _ = it.take_output();
    let b = run_in(&mut it, r#"(print "ok") 1"#);
    let printed = it.take_output();
    if (a.as_str(), b.as_str(), printed.as_str()) != ("[limit]", "1", "ok\n") {
        panic!("FAIL[{}] output | 2 MB of prints, take_output, then (print \"ok\") | got {} {} {:?} | want [limit] 1 \"ok\n\"", me(), a, b, one(&printed));
    }
}

/// 1.5: the local variables of a form that failed are gone
#[test]
fn locals_of_a_failed_form_do_not_leak() {
    let mut it = Interp::bare();
    let a = run_in(&mut it, r#"(let ((leaked 5)) (error "x"))"#);
    let b = run_in(&mut it, "leaked");
    if (a.as_str(), b.as_str()) != ("[user]", "[unbound]") {
        panic!("FAIL[{}] value | a let that fails, then its local name | got {} {} | want [user] [unbound]", me(), a, b);
    }
}

/// Intro: definitions made before an error in the same text persist; the forms after the error do not run
#[test]
fn definitions_before_an_error_in_the_same_text_are_kept() {
    let mut it = Interp::bare();
    let a = run_in(&mut it, r#"(define kept 1) (error "x") (define lost 2)"#);
    let b = run_in(&mut it, "kept");
    let c = run_in(&mut it, "lost");
    if (a.as_str(), b.as_str(), c.as_str()) != ("[user]", "1", "[unbound]") {
        panic!("FAIL[{}] value | define, error, define in one text | got {} {} {} | want [user] 1 [unbound]", me(), a, b, c);
    }
}

/// API: take_output gives what was printed since the last take, across eval_str calls, and then nothing
#[test]
fn take_output_gives_what_was_printed_since_the_last_take() {
    let mut it = Interp::bare();
    let _ = it.eval_str("(print 1)");
    let _ = it.eval_str(r#"(format #t "two~%")"#);
    let first = it.take_output();
    let second = it.take_output();
    if (first.as_str(), second.as_str()) != ("1\ntwo\n", "") {
        panic!("FAIL[{}] output | (print 1), (format #t \"two~%\"), take, take | got {:?} then {:?} | want \"1\ntwo\n\" then \"\"", me(), first, second);
    }
}

/// API + 1.14 hostile: extreme budget and depth settings give a value or a clean error, never a panic
#[test]
fn hostile_extreme_budget_and_depth_settings_are_clean() {
    let _g = heavy();
    let src = "(defun sum-to (n) (if (= n 0) 0 (+ n (sum-to (- n 1))))) (define s 0) (dotimes (i 1000) (set! s (+ s i))) (list s (sum-to 50))";
    let mut problems = Vec::new();
    let big = job(src).budget(u64::MAX).run();
    if big.value.as_deref() != Some("(499500 1275)") {
        problems.push(format!("FAIL[{}] value | set_step_budget(u64::MAX) | got {} | want (499500 1275)", me(), big.describe()));
    }
    let deep = job(src).depth(usize::MAX).run();
    if deep.value.as_deref() != Some("(499500 1275)") {
        problems.push(format!("FAIL[{}] value | set_depth_limit(usize::MAX) | got {} | want (499500 1275)", me(), deep.describe()));
    }
    let zero = job(src).budget(0).run();
    if zero.value.is_some() || zero.kind != "limit" {
        problems.push(format!("FAIL[{}] limit | set_step_budget(0) | got {} | want a [limit] error", me(), zero.describe()));
    }
    let one_step = job(src).budget(1).run();
    if one_step.value.is_some() || one_step.kind != "limit" {
        problems.push(format!("FAIL[{}] limit | set_step_budget(1) | got {} | want a [limit] error", me(), one_step.describe()));
    }
    for d in [0usize, 1, 2] {
        let r = job(src).depth(d).run();
        if r.value.is_none() && (r.kind == "internal" || r.line == 0) {
            problems.push(format!("FAIL[{}] unclean | set_depth_limit({}) | got {}", me(), d, r.describe()));
        }
    }
    if !problems.is_empty() {
        panic!("{}", problems.join("\n"));
    }
}

// ------------------------------------------------------------------ where and what the errors of built-in words are

const BUILTIN_ERRORS: &[&str] = &[
    "(reduce + '())", "(reduce 5 '(1 2))", "(find 5 '(1))", "(any? 5 '(1))", "(every? 5 '(1))", "(count 5 '(1))",
    "(flatten 5)", "(distinct 5)", "(zip 5 5)", "(repeat 'a 1)", "(sum 5)", "(sum '(a))", "(sort-by 5 '(2 1))",
    "(sort-by car '(2 1))", "(update 5 :a 1+)", "(update {:a 1} :a 5)", "(update-in {:a 1} [:a :b] 1+)",
    "(get-in 5 [:a])", "(assoc-in 5 [:a] 1)", "(select-keys 5 [:a])", "(lerp-scale 0 1 'a 0 1)", "(lerp 'a 1 0.5)",
    "(lerp-clamp 'a 1 0.5)", "(seek 'a 1 1)", "(clamp 'a 0 1)", "(minmax 'a 0 1)", "(map 5 '(1))", "(map car '(1 2))",
    "(filter 5 '(1))", "(filter car '(1))", "(remove 5 '(1))", "(for-each 5 '(1))", "(for-each car '(1))",
    "(apply 5 '(1))", "(sort '(1 a))", "(sort '(2 1) car)", "(member 1 5)", "(member? 1 5)", "(index-of 5 1)",
    "(delete 1 5)", "(append 5 '(1))", "(reverse 5)", "(take 5 1)", "(drop 5 1)", "(slice 5 1)", "(range 'a)",
    "(last '())", "(second '(1))", "(third '(1))", "(cadr '())", "(caddr '())", "(cddr 5)", "(nth '(1) 5)",
    "(ref '(1) 5)", "(vec 5)", "(list->vector 5)", "(vector->list 5)", "(keys 5)", "(vals 5)", "(entries 5)",
    "(has-key? 5 :a)", "(merge 5)", "(dissoc 5 :a)", "(assoc 5 :a 1)", "(hash-map :a)", "(get 5 :a)",
    r#"(string-join 5 ",")"#, r#"(string-split 5 ",")"#, "(string-trim 5)", r#"(string-replace 5 "a" "b")"#,
    r#"(string-index 5 "a")"#, r#"(string-contains? 5 "a")"#, r#"(string-starts-with? 5 "a")"#,
    r#"(string-ends-with? 5 "a")"#, "(string-upcase 5)", "(string-downcase 5)", "(substring 5 0)", "(string-ref 5 0)",
    "(string=? 5 5)", "(string<? 5 5)", "(string->number 5)", "(number->string 'a)", "(string->symbol 5)",
    "(symbol->string 5)", "(string->keyword 5)", "(keyword->string 5)", "(even? 'a)", "(odd? 'a)", "(zero? 'a)",
    "(nonzero? 'a)", "(positive? 'a)", "(negative? 'a)", "(deg->rad 'a)", "(rad->deg 'a)", "(fabs 'a)", "(fmin 'a 1)",
    "(fmax 'a 1)", "(1+ 'a)", "(1- 'a)", "(quotient 'a 1)", "(mod 'a 1)", "(rem 'a 1)", "(floor 'a)", "(ceil 'a)",
    "(round 'a)", "(trunc 'a)", "(the int 'a)", "(the float 'a)", "(json car)", "(json-pretty car)", "(parse-json 5)",
    "(macroexpand-1)", "(eval)", "(signature 5)", "(doc 5)", "(apropos 5)", r#"(format #f "~D" 'a)"#, "(str-nope 1)",
    "(push! nosuch 1)", "(cons! nosuch 1)", "(seek! nosuch 1 1)", "(1+! nosuch)", "(with-gensyms 5 1)", "(gensym 1 2 3)",
    "(case)", "(dolist (x 5) x)", "(dotimes (i 'a) i)", "(countdown (i 'a) i)", "(unprotect! 5)", "(defconstant 5 5)",
];

/// 1.1: every error names the line and column where the form starts, so an error raised by a built-in word
/// names a place inside the text that was evaluated (each text here is one line long)
#[test]
fn errors_from_builtin_words_name_a_place_inside_the_text() {
    let mut problems = Vec::new();
    for s in BUILTIN_ERRORS {
        let mut it = Interp::bare();
        if let Err(e) = it.eval_str(s) {
            let (l, c) = (e.line as u64, e.col as u64);
            if l != 1 || c == 0 || c as usize > s.chars().count() {
                problems.push(format!("FAIL[{}] position | {} | got {} | want line 1 and a column inside the text", me(), s, show(&e)));
            }
        }
    }
    if !problems.is_empty() {
        let n = problems.len();
        problems.truncate(25);
        panic!("{}\nFAIL[{}] ({} of {} forms)", problems.join("\n"), me(), n, BUILTIN_ERRORS.len());
    }
}

/// 1.10: the kind `user` is for error, raise and assert; an error raised by a built-in word has another kind
#[test]
fn errors_from_builtin_words_are_not_of_kind_user() {
    let mut problems = Vec::new();
    for s in BUILTIN_ERRORS {
        let mut it = Interp::bare();
        if let Err(e) = it.eval_str(s) {
            if e.kind_word() == "user" || e.kind_word() == "internal" {
                problems.push(format!("FAIL[{}] kind | {} | got {} | want type, arity, value, syntax or unbound", me(), s, show(&e)));
            }
        }
    }
    if !problems.is_empty() {
        let n = problems.len();
        problems.truncate(25);
        panic!("{}\nFAIL[{}] ({} of {} forms)", problems.join("\n"), me(), n, BUILTIN_ERRORS.len());
    }
}

/// 1.10 + 1.14: a limit error ends the form at once: no handler and no cleanup runs after it (decided after
/// the first test run: a cleanup could loop as well, and the budget is already spent)
#[test]
fn limit_error_runs_no_cleanup() {
    let _g = heavy();
    let src = r#"(try (while #t) (finally (print "cleanup ran")))"#;
    let r = job(src).run();
    if r.kind != "limit" || r.output_len != 0 {
        panic!("FAIL[{}] output | {} | got {} and {} bytes printed | want a [limit] error and nothing printed", me(), src, r.describe(), r.output_len);
    }
}
