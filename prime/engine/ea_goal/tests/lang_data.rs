//! GOAL.md Part 1, sections 1.8 (lists, vectors, maps, strings) and 1.13 (JSON), with the value rule of 1.5.
//! Every function of every table appears with a normal case and an edge or error case.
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

/// Every form is an error whose kind word is one of `want` ("a|b"). All the forms that are not are listed.
fn each_kind(srcs: &[&str], want: &str) {
    let mut problems = Vec::new();
    for s in srcs {
        let mut it = Interp::bare();
        match it.eval_str(s) {
            Ok(v) => problems.push(format!("FAIL[{}] expected a [{}] error | {} | got value {}", me(), want, one(s), one(&format!("{}", v)))),
            Err(e) => {
                if !want.split('|').any(|w| w == e.kind_word()) {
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

/// The JSON text of the value of `expr`, with all whitespace taken out, is `want`.
fn is_json(expr: &str, want: &str) {
    let src = format!("(print (json {}))", expr);
    let got: String = out(&src).chars().filter(|c| !c.is_whitespace()).collect();
    if got != want {
        panic!("FAIL[{}] json | {} | got {} | want {}", me(), one(&src), one(&got), want);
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

/// Every input gives a value or an ordinary error (kind not `internal`, a message, a line and a column), never
/// a panic or a hang, and no value prints as an infinity or a not-a-number.
fn all_clean(srcs: &[&str]) {
    let list: Vec<String> = srcs.iter().map(|s| s.to_string()).collect();
    let problems: Vec<String> = guarded(120, "a batch of hostile inputs", move || {
        let mut problems = Vec::new();
        for s in &list {
            match catch_unwind(AssertUnwindSafe(|| eval_once(s))) {
                Err(_) => problems.push(format!("PANIC inside the interpreter | {}", one(s))),
                Ok(Ok(v)) => {
                    let low = v.to_lowercase();
                    if low == "inf" || low == "+inf" || low == "-inf" || low == "nan" {
                        problems.push(format!("NOT FINITE | {} | got value {}", one(s), v));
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
    ($( $(#[$m:meta])* $name:ident : [ $($src:expr),* $(,)? ] => $kind:literal ; )*) => {
        $( $(#[$m])* #[test] fn $name() { each_kind(&[ $($src),* ], $kind); } )*
    };
}
macro_rules! prints {
    ($( $(#[$m:meta])* $name:ident : $src:expr => $want:expr ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is_out($src, $want); } )*
    };
}

// ------------------------------------------------------------------ 1.8 sequences: build, take apart

val! {
    /// 1.8: list builds a list, also an empty one
    list_builds_a_list: "(list (list 1 2 3) (list))" => "((1 2 3) ())";
    /// 1.8: vector builds a vector, also an empty one
    vector_builds_a_vector: "(list (vector 1 2) (vector))" => "([1 2] [])";
    /// 1.8: vec turns any sequence into a vector
    vec_turns_a_sequence_into_a_vector: "(list (vec '(1 2)) (vec [3]) (vec '()))" => "([1 2] [3] [])";
    /// 1.8: list->vector and vector->list convert
    list_to_vector_and_vector_to_list_convert: "(list (list->vector '(1 2)) (vector->list [1 2]) (vector->list []) (list->vector '()))" => "([1 2] (1 2) () [])";
    /// 1.8: cons gives a LIST with a in front, whatever kind of sequence it was given
    cons_gives_a_list_with_the_element_in_front: "(list (cons 1 '(2 3)) (cons 1 '()) (cons 1 [2 3]))" => "((1 2 3) (1) (1 2 3))";
    /// 1.8: (cons a b) with b not a sequence is a dotted pair
    cons_onto_a_non_sequence_is_a_dotted_pair: "(list (cons 1 2) (cons 'a 'b))" => "((1 . 2) (a . b))";
    /// 1.8: car and first give the first element of a list or a vector
    car_and_first_give_the_first_element: "(list (car '(1 2)) (first [3 4]) (first '(5)) (car [6]))" => "(1 3 5 6)";
    /// 1.8: cdr and rest give the rest, in the kind they were given
    cdr_and_rest_give_the_rest_in_the_same_kind: "(list (cdr '(1 2 3)) (rest [1 2 3]) (rest '(1 2)) (cdr [1 2]))" => "((2 3) [2 3] (2) [2])";
    /// 1.8: cdr of an empty sequence is empty
    cdr_of_an_empty_sequence_is_empty: "(list (cdr '()) (cdr []) (rest '()) (cdr '(1)) (rest [1]))" => "(() [] () () [])";
    /// 1.8: car and cdr take a dotted pair apart
    car_and_cdr_take_a_dotted_pair_apart: "(list (car '(1 . 2)) (cdr '(1 . 2)))" => "(1 2)";
    /// 1.8: the entry that (assoc key alist) gives is a pair; its value is read with cdr
    assoc_entry_value_is_read_with_cdr: "(cdr (assoc 'b '((a . 1) (b . 2))))" => "2";
    /// 1.8: cadr and second give the second element
    cadr_and_second_give_the_second_element: "(list (cadr '(1 2 3)) (second [1 2 3]))" => "(2 2)";
    /// 1.8: caddr and third give the third element
    caddr_and_third_give_the_third_element: "(list (caddr '(1 2 3)) (third [1 2 3]))" => "(3 3)";
    /// 1.8: cddr drops two elements and keeps the kind; past the end it is empty
    cddr_drops_two_elements: "(list (cddr '(1 2 3)) (cddr [1 2 3]) (cddr '(1)))" => "((3) [3] ())";
    /// 1.8: last gives the last ELEMENT
    last_gives_the_last_element: "(list (last '(1 2 3)) (last [1 2 3]) (last '(7)))" => "(3 3 7)";
    /// 1.8: nth counts from 0 and takes its arguments in either order
    nth_takes_either_argument_order: "(list (nth '(a b c) 1) (nth 1 '(a b c)) (nth [10 20 30] 0) (nth 2 [10 20 30]))" => "(b b 10 30)";
    /// 1.8: ref gives element i, counting from 0
    ref_gives_element_i: "(list (ref [10 20 30] 2) (ref '(a b) 0))" => "(30 a)";
    /// 1.8: length counts elements of a sequence, entries of a map, characters of a string
    length_counts_elements_entries_and_characters: r#"(list (length '(1 2 3)) (length [1 2]) (length {:a 1 :b 2}) (length "hello") (length '()) (length ""))"# => "(3 2 2 5 0 0)";
    /// 1.8: length of a string counts characters, not bytes
    length_of_a_string_counts_characters: "(length \"h\u{e9}llo\")" => "5";
    /// 1.8: empty? is #t for (), [], {}, "" and nil
    empty_test_is_true_for_empty_things_and_nil: r#"(list (empty? '()) (empty? []) (empty? {}) (empty? "") (empty? nil))"# => "(#t #t #t #t #t)";
    /// 1.8: empty? is #f for anything that holds something
    empty_test_is_false_for_things_that_hold_something: r#"(list (empty? '(1)) (empty? [1]) (empty? {:a 1}) (empty? "a"))"# => "(#f #f #f #f)";
    /// 1.8: null? is #t for () and for nil, #f for a list that holds something
    null_test_is_true_for_the_empty_list_and_nil: "(list (null? '()) (null? nil) (null? '(1)))" => "(#t #t #f)";
    /// 1.8: append joins sequences into a new one
    append_joins_sequences: "(list (append '(1 2) '(3)) (append '(1) '(2) '(3 4)) (append '() '()) (append '(1) '()))" => "((1 2 3) (1 2 3 4) () (1))";
    /// 1.8: for several inputs the result has the kind of the first
    append_gives_the_kind_of_the_first: "(list (append [1] '(2)) (append '(1) [2]))" => "([1 2] (1 2))";
    /// 1.8: reverse gives a new sequence of the same kind
    reverse_keeps_the_kind: "(list (reverse '(1 2 3)) (reverse [1 2 3]) (reverse '()))" => "((3 2 1) [3 2 1] ())";
    /// 1.8: take and drop give new sequences of the same kind
    take_and_drop_keep_the_kind: "(list (take '(1 2 3) 2) (take [1 2 3] 2) (take '(1 2 3) 0) (drop '(1 2 3) 1) (drop [1 2 3] 2) (drop '(1 2 3) 3))" => "((1 2) [1 2] () (2 3) [3] ())";
    /// 1.8: slice takes a start and an optional end, and keeps the kind
    slice_takes_start_and_optional_end: "(list (slice '(1 2 3 4) 1) (slice [1 2 3 4] 1 3) (slice '(1 2 3) 0 0) (slice [1 2 3] 3))" => "((2 3 4) [2 3] () [])";
    /// 1.8: range gives a list from a (default 0) up to but not including b
    range_counts_up_to_but_not_including_b: "(list (range 4) (range 2 5) (range 0 10 3) (range 0) (range 5 2))" => "((0 1 2 3) (2 3 4) (0 3 6 9) () ())";
    /// 1.8: range gives a list, not a vector
    range_gives_a_list: "(list? (range 3))" => "#t";
    /// 1.8: a negative step counts down toward b
    range_with_a_negative_step_counts_down: "(range 5 0 -2)" => "(5 3 1)";
    /// 1.8: member gives the rest of s starting at the first x, or #f
    member_gives_the_rest_from_the_first_match: "(list (member 2 '(1 2 3)) (member 9 '(1 2 3)) (member 2 [1 2 3]))" => "((2 3) #f [2 3])";
    /// 1.8: member? gives #t or #f; index-of gives the position or #f
    member_test_and_index_of: "(list (member? 2 '(1 2)) (member? 5 [1 2]) (index-of '(a b c) 'b) (index-of [1 2] 9) (index-of [5 6 5] 5))" => "(#t #f 1 #f 0)";
    /// 1.8: delete gives s without the first x only
    delete_removes_the_first_match_only: "(list (delete 2 '(1 2 3 2)) (delete 9 '(1 2)) (delete 1 [1 2]))" => "((1 3 2) (1 2) [2])";
}

bad! {
    /// 1.8: car of an empty sequence is an error
    car_of_an_empty_sequence_is_an_error: ["(car '())", "(car [])", "(first '())", "(first [])"] => "value|type";
    /// 1.8: second and third past the end are errors, like car of an empty sequence
    second_and_third_past_the_end_are_errors: ["(cadr '(1))", "(second [1])", "(third '(1 2))", "(caddr [1])"] => "value|type";
    /// 1.8: last of an empty sequence is an error
    last_of_an_empty_sequence_is_an_error: ["(last '())", "(last [])"] => "value|type";
    /// 1.8: the sequence functions refuse values that are not sequences
    sequence_functions_refuse_non_sequences: ["(car 5)", "(cdr 5)", "(length 5)", "(reverse 5)", "(map 1+ 5)", "(filter odd? 5)", "(vec 5)", "(vector->list 5)", "(last 5)", "(nth 5 5)", "(take 5 1)", "(sort 5)", "(sum 5)", "(apply + 1 2)", "(reduce + 0 5)", "(for-each 1+ 5)", r#"(car "abc")"#, "(list->vector 5)", "(member 1 5)", "(delete 1 5)"] => "type";
    /// 1.8: the functions that take a function refuse anything else
    functions_that_take_a_function_refuse_other_values: ["(map 5 '(1 2))", "(filter 5 '(1))", "(reduce 5 0 '(1))", "(apply 5 '(1))", "(sort '(2 1) 5)", "(sort-by 5 '(2 1))", "(find 5 '(1))", "(any? 5 '(1))", "(every? 5 '(1))", "(count 5 '(1))", "(for-each 5 '(1))", "(remove 5 '(1))"] => "type";
    /// 1.8: sort without less? is for numbers or strings
    sort_by_default_refuses_mixed_or_other_values: [r#"(sort '(1 "a"))"#, "(sort '((1) (2)))"] => "type";
    /// 1.8: a wrong number of arguments is an arity error
    sequence_functions_check_their_argument_count: ["(car)", "(car '(1) '(2))", "(cons 1)", "(nth '(1))", "(length)", "(reverse)", "(take '(1))", "(range)", "(member 1)", "(repeat 1)", "(apply)", "(last)", "(slice '(1))"] => "arity";
    /// 1.7 + 1.8: sum of integers past 64 bits is an overflow error
    sum_past_64_bits_is_an_overflow_error: ["(sum (list 9223372036854775807 1))", "(sum [9223372036854775807 9223372036854775807])"] => "value";
    /// 1.7 + 1.8: sum of floats past the float range is an error, not an infinity
    sum_past_the_float_range_is_an_error: ["(sum (list 1e308 1e308))", "(sum [1e308 1e308 1e308])"] => "value";
}

/// 1.8: nth out of range is an error that says the length
#[test]
fn nth_out_of_range_says_the_length() {
    is_kind("(nth '(a b c) 5)", "value", &["3"]);
    is_kind("(nth 7 '(a b c))", "value", &["3"]);
    is_kind("(nth '(a b c) -1)", "value", &["3"]);
}

/// 1.8: ref out of range is an error that says the length
#[test]
fn ref_out_of_range_says_the_length() {
    is_kind("(ref [10 20] 2)", "value", &["2"]);
    is_kind("(ref '() 0)", "value", &["0"]);
}

// ------------------------------------------------------------------ 1.8 sequences: functions over them

val! {
    /// 1.8: map returns the kind it was given
    map_returns_the_kind_it_was_given: "(list (map 1+ '(1 2 3)) (map 1+ [1 2]) (map (lambda (x) (* x x)) '()))" => "((2 3 4) [2 3] ())";
    /// 1.8: map over several sequences stops at the shortest and has the kind of the first
    map_over_several_sequences_stops_at_the_shortest: "(list (map + '(1 2 3) '(10 20)) (map + [1 2] '(10 20 30)) (map list '(1 2) '(a b) '(x y)))" => "((11 22) [11 22] ((1 a x) (2 b y)))";
    /// 1.8: filter keeps and remove drops the elements that satisfy f, in the kind given
    filter_keeps_and_remove_drops: "(list (filter odd? '(1 2 3)) (filter odd? [1 2 3]) (remove odd? '(1 2 3)) (remove odd? [1 2 3]) (filter odd? '()))" => "((1 3) [1 3] (2) [2] ())";
    /// 1.8: for-each calls f on each element in order
    for_each_calls_f_on_each_element_in_order: "(define acc '()) (for-each (lambda (x) (push! acc (* x 2))) '(1 2 3)) acc" => "(2 4 6)";
    /// 1.8: for-each takes several sequences and stops at the shortest
    for_each_takes_several_sequences: "(define acc '()) (for-each (lambda (a b) (push! acc (+ a b))) '(1 2 3) [10 20]) acc" => "(11 22)";
    /// 1.8: reduce with and without an init
    reduce_with_and_without_init: "(list (reduce + 0 '(1 2 3)) (reduce + '(1 2 3)) (reduce + [1 2 3]) (reduce + 5 '()))" => "(6 6 6 5)";
    /// 1.8: reduce folds from the left
    reduce_folds_from_the_left: "(list (reduce - 10 '(1 2 3)) (reduce list '(1 2 3)) (reduce (lambda (acc x) (cons x acc)) '() '(1 2 3)))" => "(4 ((1 2) 3) (3 2 1))";
    /// 1.8: find gives the first element that satisfies f, or #f
    find_gives_the_first_match_or_false: "(list (find even? '(1 2 3 4)) (find even? '(1 3)) (find even? [3 6]))" => "(2 #f 6)";
    /// 1.8: any? and every? test the elements
    any_and_every_test_the_elements: "(list (any? even? '(1 2)) (any? even? '(1 3)) (any? even? '()) (every? even? '(2 4)) (every? even? [2 3]) (every? even? '()))" => "(#t #f #f #t #f #t)";
    /// 1.8: count says how many satisfy f
    count_says_how_many_satisfy: "(list (count even? '(1 2 4)) (count even? []) (count even? [1 3]))" => "(2 0 0)";
    /// 1.8: sort orders numbers or strings by default and keeps the kind
    sort_orders_numbers_or_strings_by_default: r#"(list (sort '(3 1 2)) (sort [3 1 2]) (sort '("b" "c" "a")) (sort '()) (sort '(2 1.5 1)))"# => r#"((1 2 3) [1 2 3] ("a" "b" "c") () (1 1.5 2))"#;
    /// 1.8: sort takes a less? function
    sort_takes_a_less_function: "(list (sort '(3 1 2) >) (sort [1 3 2] (lambda (a b) (> a b))))" => "((3 2 1) [3 2 1])";
    /// 1.8: sort is stable
    sort_is_stable: "(sort '((1 b) (0 x) (1 a) (0 y)) (lambda (p q) (< (car p) (car q))))" => "((0 x) (0 y) (1 b) (1 a))";
    /// 1.8: sort-by orders by the value of f
    sort_by_orders_by_a_key_function: "(sort-by car '((2 a) (1 b) (3 c)))" => "((1 b) (2 a) (3 c))";
    /// 1.8: sort-by works on a vector of maps and keeps the kind
    sort_by_works_on_a_vector_of_maps: "(sort-by (lambda (m) (-> m age)) [{:n 1 :age 3} {:n 2 :age 1}])" => "[{:n 2 :age 1} {:n 1 :age 3}]";
    /// 1.8: sort-by is stable
    sort_by_is_stable: "(sort-by car '((1 b) (0 x) (1 a) (0 y)))" => "((0 x) (0 y) (1 b) (1 a))";
    /// 1.8: apply calls f with the last argument spread out
    apply_spreads_the_last_argument: "(list (apply + '(1 2 3)) (apply + 1 2 '(3 4)) (apply list 1 [2 3]) (apply + '()))" => "(6 10 (1 2 3) 0)";
    /// 1.8: flatten takes out all nesting and keeps the outer kind
    flatten_takes_out_all_nesting: "(list (flatten '(1 (2 (3 4)) 5)) (flatten [1 [2 [3]]]) (flatten '()))" => "((1 2 3 4 5) [1 2 3] ())";
    /// 1.8: distinct drops repeated elements and keeps the first of each
    distinct_drops_repeated_elements: "(list (distinct '(1 2 1 3 2)) (distinct [1 1]) (distinct '()))" => "((1 2 3) [1] ())";
    /// 1.8: zip pairs up the elements of two sequences and stops at the shortest
    zip_pairs_up_two_sequences: "(let ((z (zip '(1 2 3) '(a b)))) (list (length z) (first (first z)) (second (first z)) (first (second z)) (second (second z))))" => "(2 1 a 2 b)";
    /// 1.8: (repeat n x) gives n times x
    repeat_gives_n_times_x: "(list (repeat 3 'x) (repeat 0 1) (length (repeat 100 0)))" => "((x x x) () 100)";
    /// 1.8: sum adds up a sequence and keeps the kind of the numbers
    sum_adds_up_a_sequence: "(list (sum '(1 2 3)) (sum [1.5 2.5]) (sum '()))" => "(6 4.0 0)";
    /// 1.8: (assoc key alist) is GOAL's: the entry of a list of pairs, or #f
    assoc_on_a_list_of_pairs_gives_the_entry: "(list (assoc 'b '((a . 1) (b . 2))) (assoc 'z '((a . 1))) (assoc 2 '((1 one) (2 two))))" => "((b . 2) #f (2 two))";
    /// 1.5 + 1.8: the functions give NEW sequences and leave the one they were given alone
    sequence_functions_leave_their_argument_alone: "(define v [3 1 2]) (sort v) (reverse v) (append v [4]) (map 1+ v) (delete 3 v) (take v 1) v" => "[3 1 2]";
}

// ------------------------------------------------------------------ 1.8 maps

val! {
    /// 1.8: hash-map builds a map
    hash_map_builds_a_map: "(list (hash-map :a 1 :b 2) (hash-map))" => "({:a 1 :b 2} {})";
    /// 1.8: hash-map evaluates its keys
    hash_map_evaluates_its_keys: r#"(define k :x) (list (hash-map k 1) (hash-map (str "a" "b") 2))"# => "({:x 1} {:ab 2})";
    /// 1.8: get gives the value, or the default, or nil when the key is absent
    get_gives_the_value_or_the_default_or_nil: r#"(list (get {:a 1} :a) (get {:a 1} :b) (get {:a 1} :b 0) (get {:a 1} "a") (get {:a 1} :a 0))"# => "(1 nil 0 1 1)";
    /// 1.8: get also indexes a sequence
    get_also_indexes_a_sequence: "(list (get [10 20] 1) (get '(10 20) 0) (get [10 20] 5) (get [10 20] 5 'none))" => "(20 10 nil none)";
    /// 1.8: -> walks inward, one step per word, through maps and vectors
    arrow_walks_inward_one_step_per_word: "(-> {:a {:b [10 20 {:c 5}]}} a b 2 c)" => "5";
    /// 1.8: on a map a bare symbol names the key directly; it is not evaluated
    arrow_bare_symbol_on_a_map_is_not_evaluated: "(define a :b) (-> {:a 1 :b 2} a)" => "1";
    /// 1.8: on a map a keyword or a string names the key directly
    arrow_keyword_and_string_steps_name_the_key: r#"(list (-> {:a 1} :a) (-> {:a 1} "a"))"# => "(1 1)";
    /// 1.8: on a map any other form is evaluated to get the key
    arrow_other_forms_on_a_map_are_evaluated_for_the_key: r#"(define k :b) (list (-> {:a 1 :b 2} (begin k)) (-> {:ab 7} (str "a" "b")))"# => "(2 7)";
    /// 1.8: on a list or vector the step is evaluated and is an integer index
    arrow_step_on_a_sequence_is_evaluated_as_an_index: "(define i 1) (list (-> [10 20 30] i) (-> '(10 20) 0) (-> [1 2] (+ 0 1)))" => "(20 10 2)";
    /// 1.8: the example of the text: (-> joints i pos)
    arrow_example_from_the_text: "(define joints [{:pos 1} {:pos 2}]) (define i 1) (-> joints i pos)" => "2";
    /// 1.8: (-> x) is x
    arrow_without_steps_is_the_base: "(list (-> 5) (-> {:a 1}))" => "(5 {:a 1})";
    /// 1.8: the base of -> is an ordinary evaluated form
    arrow_base_is_evaluated: "(-> (hash-map :a (list 1 2)) a 1)" => "2";
    /// 1.8: assoc on a map gives a new map with the keys set
    assoc_on_a_map_sets_keys: r#"(list (assoc {:a 1} :b 2) (assoc {:a 1} :a 5) (assoc {:a 1} :b 2 :c 3) (assoc {} "k" 1))"# => "({:a 1 :b 2} {:a 5} {:a 1 :b 2 :c 3} {:k 1})";
    /// 1.8: entry order is kept when a value is replaced
    assoc_keeps_the_entry_order: "(assoc {:b 1 :a 2} :b 9)" => "{:b 9 :a 2}";
    /// 1.5 + 1.8: assoc gives a NEW map; the variable keeps the old one
    assoc_leaves_the_original_map_alone: "(define m {:a 1}) (assoc m :a 2) (dissoc m :a) (merge m {:z 1}) (update m :a 1+) m" => "{:a 1}";
    /// 1.8: dissoc gives a new map without the keys
    dissoc_takes_keys_out: "(list (dissoc {:a 1 :b 2} :a) (dissoc {:a 1 :b 2 :c 3} :a :c) (dissoc {:a 1} :zz))" => "({:b 2} {:b 2} {:a 1})";
    /// 1.8: merge joins maps; later values win; entry order is kept
    merge_joins_maps_and_later_values_win: "(list (merge {:a 1} {:b 2}) (merge {:a 1 :b 2} {:a 9}) (merge {:a 1} {:b 2} {:a 3}) (merge {:a 1}))" => "({:a 1 :b 2} {:a 9 :b 2} {:a 3 :b 2} {:a 1})";
    /// 1.8: get-in follows a path, with an optional default
    get_in_follows_a_path: "(list (get-in {:a {:b 5}} [:a :b]) (get-in {:a {:b 5}} [:a :z]) (get-in {:a {:b 5}} [:a :z] 0) (get-in {:a [10 20]} [:a 1]))" => "(5 nil 0 20)";
    /// 1.8: assoc-in sets a value by path
    assoc_in_sets_a_value_by_path: "(list (assoc-in {:a {:b 1}} [:a :b] 2) (assoc-in {:a {:b 1}} [:a :c] 3))" => "({:a {:b 2}} {:a {:b 1 :c 3}})";
    /// 1.8: assoc-in makes the maps on the path that are not there yet
    assoc_in_makes_missing_levels: "(assoc-in {} [:a :b] 1)" => "{:a {:b 1}}";
    /// 1.8: update replaces the value by (f old arg...)
    update_replaces_the_value_by_f_of_old: "(list (update {:n 1} :n 1+) (update {:n 1} :n + 10) (update {:n 1 :k 2} :n * 2 3))" => "({:n 2} {:n 11} {:n 6 :k 2})";
    /// 1.8: update-in does the same by path
    update_in_replaces_the_value_by_path: "(list (update-in {:a {:n 1}} [:a :n] * 5) (update-in {:a {:n 1}} [:a :n] 1+))" => "({:a {:n 5}} {:a {:n 2}})";
    /// 1.8: keys, vals and entries give lists; keys as keywords; entries as [key value] vectors
    keys_vals_and_entries: r#"(list (keys {:a 1 :b 2}) (vals {:a 1 :b 2}) (entries {:a 1 :b 2}) (keys {"x" 1}) (keys {}))"# => "((:a :b) (1 2) ([:a 1] [:b 2]) (:x) ())";
    /// 1.8: keys, vals and entries are lists, and each entry is a vector
    keys_vals_and_entries_are_lists: "(list (list? (keys {:a 1})) (list? (vals {:a 1})) (list? (entries {:a 1})) (vector? (first (entries {:a 1}))))" => "(#t #t #t #t)";
    /// 1.8: has-key? tells whether the key is there, also when its value is nil
    has_key_tells_whether_the_key_is_there: r#"(list (has-key? {:a 1} :a) (has-key? {:a 1} "a") (has-key? {:a 1} :b) (has-key? {:a nil} :a))"# => "(#t #t #f #t)";
    /// 1.8: select-keys gives a map with only the listed keys that exist
    select_keys_keeps_the_listed_keys: "(list (select-keys {:a 1 :b 2 :c 3} [:a :c]) (select-keys {:a 1} [:z]) (select-keys {:a 1} []))" => "({:a 1 :c 3} {} {})";
    /// 1.8: map? is true for maps only
    map_test_is_true_for_maps_only: "(list (map? {}) (map? {:a 1}) (map? []) (map? '()) (map? nil))" => "(#t #t #f #f #f)";
}

bad! {
    /// 1.8: a step on anything that is not a map, list or vector is an error
    arrow_step_on_something_else_is_an_error: ["(-> 5 a)", r#"(-> "abc" 0)"#, "(-> nil a)", "(-> 'sym a)", "(-> {:a 1} a b)"] => "type|value";
    /// 1.8: -> is not Clojure's threading arrow
    arrow_is_not_a_threading_arrow: ["(-> 5 (+ 1))", "(-> '(3 1 2) (sort))"] => "type|arity";
    /// 1.8: a step on a list or vector must be an integer index
    arrow_index_must_be_an_integer: [r#"(-> [1 2] "a")"#, "(-> [1 2] :a)", "(-> '(1 2) 'x)"] => "type";
    /// 1.8: an index outside the list or vector is an error
    arrow_index_out_of_range_is_an_error: ["(-> [1 2] 5)", "(-> '(1 2) 2)", "(-> [1 2] -1)"] => "value";
    /// 1.8: on a list or vector a symbol step is evaluated, so an unknown name is an unbound error
    arrow_symbol_step_on_a_sequence_is_evaluated: ["(-> [1 2] nosuchindex)"] => "unbound";
    /// 1.8: the map functions refuse values that are not maps
    map_functions_refuse_non_maps: ["(keys 5)", "(vals '(1 2))", "(get 5 :a)", "(merge {:a 1} 5)", "(dissoc 5 :a)", "(has-key? 5 :a)", r#"(entries "abc")"#, "(select-keys 5 [:a])", "(update 5 :a 1+)"] => "type";
    /// 1.8: keys and values come in pairs
    map_builders_refuse_a_key_without_a_value: ["(hash-map :a)", "(assoc {:a 1} :b)", "(hash-map :a 1 :b)"] => "arity|value|syntax";
}

/// 1.8: a missing key in -> is an ERROR that lists the keys there
#[test]
fn arrow_missing_key_is_an_error_that_lists_the_keys() {
    is_kind("(define m {:alpha 1 :beta 2}) (-> m gamma)", "value", &["alpha", "beta"]);
    is_kind("(define m {:outer {:inner-one 1 :inner-two 2}}) (-> m outer nosuch)", "value", &["inner-one", "inner-two"]);
}

// ------------------------------------------------------------------ 1.8 strings

val! {
    /// 1.8: str joins everything as text: strings without quotes, other values as printed
    str_joins_everything_as_text: r#"(list (str "a" "b") (str) (str "x" 1 'b :c 1.5 #t nil))"# => r#"("ab" "" "x1b:c1.5#tnil")"#;
    /// 1.8: string-append joins strings
    string_append_joins_strings: r#"(list (string-append "a" "b" "c") (string-append) (string-append "a"))"# => r#"("abc" "" "a")"#;
    /// 1.8: string-length counts characters
    string_length_counts_characters: "(list (string-length \"hello\") (string-length \"\") (string-length \"h\u{e9}llo\"))" => "(5 0 5)";
    /// 1.8: substring takes a start and an optional end, counting from 0
    substring_takes_start_and_optional_end: r#"(list (substring "hello" 1) (substring "hello" 1 3) (substring "hello" 0 0) (substring "hello" 5))"# => r#"("ello" "el" "" "")"#;
    /// 1.8: positions count characters, not bytes
    substring_positions_count_characters: "(substring \"h\u{e9}llo\" 1 3)" => "\"\u{e9}l\"";
    /// 1.8 + 1.1: string-ref gives the character at a position, and a character is its integer code
    string_ref_gives_the_character_code: r#"(list (string-ref "abc" 0) (string-ref "abc" 2))"# => "(97 99)";
    /// 1.8: string-upcase and string-downcase
    string_upcase_and_downcase: r#"(list (string-upcase "abc") (string-downcase "ABC") (string-upcase "") (string-downcase "MiXed 1"))"# => r#"("ABC" "abc" "" "mixed 1")"#;
    /// 1.8: string-trim takes the whitespace off both ends
    string_trim_takes_whitespace_off_both_ends: r#"(list (string-trim "  a b  ") (string-trim "x") (string-trim "   ") (string-trim "\t a \n"))"# => r#"("a b" "x" "" "a")"#;
    /// 1.8: string-replace replaces every occurrence
    string_replace_replaces_every_occurrence: r#"(list (string-replace "a-b-c" "-" "+") (string-replace "abc" "x" "y") (string-replace "aaa" "a" "bb"))"# => r#"("a+b+c" "abc" "bbbbbb")"#;
    /// 1.8: string-split cuts at the separator; string-join puts back together
    string_split_and_join_are_opposites: r#"(list (string-join (string-split "a,b,c" ",") "-") (length (string-split "a,b,c" ",")) (first (string-split "a,b,c" ",")) (length (string-split "abc" ",")))"# => r#"("a-b-c" 3 "a" 1)"#;
    /// 1.8: string-join takes a list or a vector
    string_join_takes_a_list_or_a_vector: r#"(list (string-join '("a" "b") ", ") (string-join ["a" "b"] "") (string-join '() ",") (string-join '("solo") ","))"# => r#"("a, b" "ab" "" "solo")"#;
    /// 1.8: string-contains?, string-starts-with? and string-ends-with?
    string_contains_starts_and_ends_tests: r#"(list (string-contains? "hello" "ell") (string-contains? "hello" "z") (string-starts-with? "hello" "he") (string-starts-with? "hello" "lo") (string-ends-with? "hello" "lo") (string-ends-with? "hello" "he"))"# => "(#t #f #t #f #t #f)";
    /// 1.8: string-index gives the position, or #f when absent; positions count characters
    string_index_gives_the_position_or_false: "(list (string-index \"hello\" \"l\") (string-index \"hello\" \"z\") (string-index \"hello\" \"hello\") (string-index \"h\u{e9}llo\" \"l\"))" => "(2 #f 0 2)";
    /// 1.8: string=? and string<? compare strings
    string_equal_and_less_tests: r#"(list (string=? "a" "a") (string=? "a" "b") (string<? "a" "b") (string<? "b" "a") (string<? "a" "a"))"# => "(#t #f #t #f #f)";
    /// 1.8: string->number gives the number, or #f when the text is not one
    string_to_number_gives_the_number_or_false: r#"(list (string->number "42") (string->number "1.5") (string->number "-7") (string->number "abc") (string->number "") (string->number "12abc"))"# => "(42 1.5 -7 #f #f #f)";
    /// 1.8: string->number keeps the two kinds of number apart
    string_to_number_keeps_the_kinds_apart: r#"(list (integer? (string->number "42")) (float? (string->number "1.5")) (float? (string->number "1e3")))"# => "(#t #t #t)";
    /// 1.8: number->string gives the printed text of a number
    number_to_string_gives_the_printed_text: r#"(list (number->string 42) (number->string 1.5) (number->string 2.0) (number->string -7))"# => r#"("42" "1.5" "2.0" "-7")"#;
    /// 1.8: string->symbol and symbol->string convert
    string_and_symbol_convert: r#"(list (string->symbol "abc") (symbol? (string->symbol "abc")) (symbol->string 'abc) (= (string->symbol "abc") 'abc))"# => r#"(abc #t "abc" #t)"#;
    /// 1.8: string->keyword and keyword->string convert; the string has no colon
    string_and_keyword_convert: r#"(list (string->keyword "abc") (keyword? (string->keyword "abc")) (keyword->string :abc) (= (string->keyword "abc") :abc))"# => r#"(:abc #t "abc" #t)"#;
    /// 1.8: (format #f ...) builds a string
    format_false_builds_a_string: r#"(list (format #f "x=~D" 5) (string? (format #f "plain")))"# => r#"("x=5" #t)"#;
    /// 1.8: strings are immutable: the string functions give new strings
    string_functions_leave_their_argument_alone: r#"(define s "abc") (string-upcase s) (string-append s "d") (string-replace s "a" "z") (string-trim s) s"# => r#""abc""#;
}

prints! {
    /// 1.8: inside a list or vector str shows strings as printed, with their quotes
    str_shows_other_values_as_printed: r#"(print (str '(1 "x") ["y"] {:k "v"}))"# => "(1 \"x\")[\"y\"]{:k \"v\"}\n";
}

bad! {
    /// 1.8: string-append takes strings only
    string_append_takes_strings_only: [r#"(string-append "a" 1)"#, r#"(string-append "a" 'b)"#, "(string-append nil)"] => "type";
    /// 1.8: the string functions refuse values that are not strings
    string_functions_refuse_non_strings: ["(string-length 5)", "(string-upcase 5)", "(substring 5 0)", "(string-trim 'a)", r#"(string=? "a" 1)"#, r#"(string<? 1 "a")"#, r#"(string-split 5 ",")"#, "(string->number 5)", "(string->symbol 5)", r#"(string-contains? "a" 5)"#, "(string-ref 5 0)", r#"(string-replace "a" 1 "b")"#, r#"(string-index 5 "a")"#] => "type";
    /// 1.8: positions outside the string are errors
    string_positions_out_of_range_are_errors: [r#"(substring "abc" 5)"#, r#"(substring "abc" 2 1)"#, r#"(substring "abc" 0 9)"#, r#"(string-ref "abc" 5)"#, r#"(string-ref "abc" -1)"#, r#"(substring "abc" -1)"#, r#"(string-ref "" 0)"#] => "value";
}

/// 1.8: "inf", "nan" and the like are not numbers of this language, so string->number gives #f
#[test]
fn string_to_number_does_not_make_infinities() {
    for text in ["inf", "-inf", "+inf", "infinity", "nan", "NaN", "Infinity"] {
        is(&format!("(string->number \"{}\")", text), "#f");
    }
    for text in ["1e999", "-1e999"] {
        if let Ok(v) = eval_once(&format!("(string->number \"{}\")", text)) {
            let low = v.to_lowercase();
            if low.contains("inf") || low.contains("nan") {
                panic!("FAIL[{}] value | (string->number \"{}\") | got {} | want #f, an error or a finite number", me(), text, v);
            }
        }
    }
}

// ------------------------------------------------------------------ 1.8 type tests

val! {
    /// 1.8: string?, symbol? and keyword? tell the three kinds of name apart
    string_symbol_and_keyword_tests: r#"(list (string? "a") (string? 'a) (symbol? 'a) (symbol? "a") (keyword? :a) (keyword? 'a) (symbol? :a))"# => "(#t #f #t #f #t #f #f)";
    /// 1.8: boolean? is for #t and #f; nil? is for nil only
    boolean_and_nil_tests: "(list (boolean? #t) (boolean? #f) (boolean? nil) (boolean? 0) (nil? nil) (nil? #f) (nil? '()))" => "(#t #t #f #f #t #f #f)";
    /// 1.8: list? is for lists; pair? is for a list that holds something and for a dotted pair
    list_and_pair_tests: "(list (list? '(1)) (list? '()) (list? [1]) (pair? '(1 2)) (pair? '()) (pair? '(1 . 2)) (pair? [1]))" => "(#t #t #f #t #f #t #f)";
    /// 1.8: vector? is for vectors; seq? is for lists and vectors
    vector_and_seq_tests: r#"(list (vector? [1]) (vector? '(1)) (seq? '(1)) (seq? [1]) (seq? "abc") (seq? {}))"# => "(#t #f #t #t #f #f)";
    /// 1.8: function? is for built-in functions and lambdas
    function_test: "(list (function? car) (function? (lambda (x) x)) (function? 'car) (function? 5))" => "(#t #t #f #f)";
    /// 1.8: macro? is for macros
    macro_test: "(defmacro mm (x) x) (defun ff (x) x) (list (macro? mm) (macro? ff) (macro? car))" => "(#t #f #f)";
    /// 1.8: type-of gives the kind as a symbol
    type_of_names_each_kind: r#"(list (type-of 1) (type-of 1.5) (type-of "a") (type-of 'a) (type-of :a) (type-of #t) (type-of nil) (type-of '(1)) (type-of [1]) (type-of {}) (type-of car))"# => "(int float string symbol keyword boolean nil list vector map function)";
    /// 1.8: type-of for a macro, a lambda, the empty list, #f and a character
    type_of_names_the_remaining_kinds: r"(defmacro mm (x) x) (list (type-of mm) (type-of (lambda () 1)) (type-of '()) (type-of #f) (type-of #\a))" => "(macro function list boolean int)";
    /// 1.8: the result of type-of is a symbol
    type_of_gives_a_symbol: "(symbol? (type-of 1))" => "#t";
}

// ------------------------------------------------------------------ 1.13 JSON

prints! {
    /// 1.13: nil is null; booleans, numbers and strings are themselves
    json_of_simple_values: r#"(print (json nil) (json #t) (json #f) (json 42) (json -7) (json 1.5) (json "a"))"# => "null true false 42 -7 1.5 \"a\"\n";
    /// 1.13: symbols and keywords become strings, a keyword without its colon
    json_of_symbols_and_keywords: "(print (json 'sym) (json :key))" => "\"sym\" \"key\"\n";
    /// 1.13: quotes and line breaks inside a string are escaped
    json_escapes_quotes_and_line_breaks: r#"(print (json "a\"b\nc"))"# => "\"a\\\"b\\nc\"\n";
}

val! {
    /// 1.13: (json x) gives the JSON text, a string
    json_gives_a_string: "(string? (json 5))" => "#t";
    /// 1.13: parse-json reads the simple values back
    parse_json_reads_simple_values: r#"(list (parse-json "null") (parse-json "true") (parse-json "false") (parse-json "42") (parse-json "-1.5") (parse-json "\"a\""))"# => r#"(nil #t #f 42 -1.5 "a")"#;
    /// 1.13: parse-json reads arrays and objects
    parse_json_reads_arrays_and_objects: r#"(list (= (parse-json "[1, 2, [3]]") [1 2 [3]]) (parse-json "{\"a\": 1, \"b\": {\"c\": null}}"))"# => "(#t {:a 1 :b {:c nil}})";
    /// 1.13: parse-json keeps integers and floats apart
    parse_json_keeps_the_kinds_of_number_apart: r#"(list (integer? (parse-json "1")) (float? (parse-json "1.0")) (float? (parse-json "1e2")))"# => "(#t #t #t)";
    /// 1.13: parse-json takes whitespace and string escapes
    parse_json_takes_whitespace_and_escapes: r#"(list (= (parse-json " [ 1 ,
 2 ] ") [1 2]) (= (parse-json "\"\\u00e9\\n\\\"\"") "\u00e9\n\""))"# => "(#t #t)";
    /// 1.13 + 1.1: an object key read by parse-json is the same key as the keyword
    parse_json_keys_are_found_by_keyword: r#"(-> (parse-json "{\"name\": 5}") name)"# => "5";
    /// 1.13: json-pretty gives text that reads back to the same value
    json_pretty_reads_back: r#"(define x {:a 1 :b [1 2 {:c "x"}] :d nil}) (= (parse-json (json-pretty x)) x)"# => "#t";
}

/// 1.13: lists and vectors are arrays
#[test]
fn json_of_lists_and_vectors_is_an_array() {
    is_json("'(1 2 3)", "[1,2,3]");
    is_json("[1 2 3]", "[1,2,3]");
    is_json("'()", "[]");
    is_json("[]", "[]");
}

/// 1.13: maps are objects, in entry order
#[test]
fn json_of_maps_is_an_object_in_entry_order() {
    is_json(r#"{:a 1 :b "x"}"#, r#"{"a":1,"b":"x"}"#);
    is_json("{}", "{}");
    is_json("{:b 1 :a 2}", r#"{"b":1,"a":2}"#);
    is_json(r#"{"k" 1}"#, r#"{"k":1}"#);
}

/// 1.13: nested values keep their structure
#[test]
fn json_of_nested_values() {
    is_json("{:a [1 {:b nil}] :c '(#t #f)}", r#"{"a":[1,{"b":null}],"c":[true,false]}"#);
    is_json("'(a :b (c))", r#"["a","b",["c"]]"#);
}

/// 1.13: json-pretty is the indented form of the same text
#[test]
fn json_pretty_is_indented() {
    let pretty = out("(print (json-pretty {:a 1 :b [1 2]}))");
    let stripped: String = pretty.chars().filter(|c| !c.is_whitespace()).collect();
    if !(pretty.trim_end().contains('\n') && stripped == r#"{"a":1,"b":[1,2]}"#) {
        panic!("FAIL[{}] output | (json-pretty {{:a 1 :b [1 2]}}) | got {} | want several indented lines of the same JSON", me(), one(&pretty));
    }
}

/// 1.13: json then parse-json gives the value back
#[test]
fn json_round_trips() {
    for x in [
        r#"{:a 1 :b [1 2 {:c "x"}] :d nil :e #t :f 1.5}"#,
        "[]",
        "{}",
        r#""a\"b\\c\n\t""#,
        "\"\u{e9}\u{2603} text\"",
        "[1 [2 [3 [4]]]]",
        "-0.5",
        r#""""#,
        r#"{:k ""}"#,
        "(list 1 2 3)",
        r#""\0\c1f""#,
        "1e21",
        "9223372036854775807",
        "-9223372036854775808",
        r#"[#t #f nil "nil"]"#,
    ] {
        is(&format!("(= (parse-json (json {})) {})", x, x), "#t");
    }
}

bad! {
    /// 1.13: a function cannot be turned into JSON
    json_refuses_a_function: ["(json car)", "(json (lambda (x) x))", "(json [1 car])", "(json {:f car})", "(json-pretty car)"] => "type|value";
    /// 1.13: a dotted pair cannot be turned into JSON
    json_refuses_a_dotted_pair: ["(json (cons 1 2))", "(json [1 (cons 1 2)])", "(json '(1 2 . 3))"] => "type|value";
    /// 1.13: a non-finite number cannot be turned into JSON
    json_refuses_a_non_finite_number: ["(json (sum (list 1e308 1e308)))", "(json [(sum (list 1e308 1e308))])"] => "type|value";
    /// 1.13: text that is not JSON is an error
    parse_json_refuses_bad_text: [r#"(parse-json "{")"#, r#"(parse-json "[1,]")"#, r#"(parse-json "")"#, r#"(parse-json "nul")"#, r#"(parse-json "[1 2]")"#, r#"(parse-json "{\"a\" 1}")"#, r#"(parse-json "1 2")"#, r#"(parse-json "'a'")"#, r#"(parse-json "{a: 1}")"#, r#"(parse-json "\"abc")"#] => "value|read|syntax";
    /// 1.13: parse-json takes a string
    parse_json_refuses_a_non_string: ["(parse-json 5)", "(parse-json '(1))"] => "type";
}

// ------------------------------------------------------------------ hostile data

/// 1.8 hostile: odd arguments to the sequence functions give a value or a clean error, never a panic or a hang
#[test]
fn hostile_sequence_arguments_are_clean() {
    all_clean(&[
        "(range 0 10 0)", "(range 0 1 1e-320)", "(range 9223372036854775806 9223372036854775807 2)",
        "(range -9223372036854775808 9223372036854775807)", "(range 0 10 -1)", "(range 0.5)", "(range 1 2 3 4)",
        r#"(range "a")"#, "(range 0 9223372036854775807 4611686018427387904)", "(range 1e308 -1e308 -1e308)",
        "(repeat -1 0)", "(repeat 9223372036854775807 0)", "(repeat 2.5 0)", "(take '(1 2) -1)", "(take '(1 2) 5)",
        "(drop '(1 2) -1)", "(drop '(1 2) 5)", "(slice '(1 2 3) 2 1)", "(slice '(1 2 3) -1)", "(slice '(1 2 3) 1 99)",
        "(take '(1 2) 9223372036854775807)", "(drop '(1 2) -9223372036854775808)", "(nth '(1 2) 1.0)", "(nth 1 2)",
        "(nth '(1) '(1))", "(nth '(1 2) 9223372036854775807)", r#"(sum '(1 "a"))"#,
        "(sort (range 100) (lambda (a b) #t))", r#"(sort (range 100) (lambda (a b) (error "cmp")))"#,
        "(sort (range 50) (lambda (a b) 5))", "(sort '(3 1 2) (lambda (a) #t))", "(sort (range 200) (lambda (a b) (= 0 (mod (+ a b) 3))))",
        "(sort-by (lambda (x) (list x)) '(2 1))", "(sort-by (lambda (x) nil) '(2 1))", "(apply apply (list + (list 1 2)))",
        "(map map (list 1+) (list (list 1 2)))", "(reduce + '())", "(zip '(1) 5)", "(zip)", "(flatten 5)",
        "(flatten '(1 . 2))", "(length '(1 . 2))", "(reverse '(1 2 . 3))", "(map 1+ '(1 2 . 3))", "(append '(1 . 2) '(3))",
        "(last '(1 2 . 3))", "(nth '(1 2 . 3) 2)", "(sort '(2 1 . 3))", "(vec '(1 . 2))", "(assoc 'a 5)", "(assoc 'a '(1 2))",
        "(cons 1 nil)", "(append nil '(1))", "(length nil)", "(first nil)", "(rest nil)", "(reverse nil)", "(map 1+ nil)",
        "(str (cons 1 nil))", "(member 1 nil)", "(index-of nil 1)", "(distinct '((1) (1) [1]))", "(distinct '(1 1.0))",
        "(index-of '(1.0) 1)", "(member? 1 '(1.0))", "(delete 1 '(1.0 1))", "(empty? 0)", "(null? [])", "(null? \"\")",
        "(for-each (lambda (x) (break)) '(1 2))", "(map (lambda (x) (return x)) '(1 2))", "(dolist (x '(1 2)) (map (lambda (y) (break y)) '(1)))",
        "(define v [1 2 3]) (dolist (x v) (push! v x)) (length v)", "(define l '(1 2 3)) (map (lambda (x) (set! l '())) l)",
    ]);
}

/// 1.8 hostile: odd arguments to the map and string functions give a value or a clean error
#[test]
fn hostile_map_and_string_arguments_are_clean() {
    all_clean(&[
        "(get {:a 1} 5)", "(get {:a 1} nil)", "(get {:a 1} 'a)", "(-> {:a 1} 0)", "(-> {:a 1} nil)", "(-> )",
        "(hash-map 1 2)", "(hash-map 'a 1)", "(hash-map nil 1)", "(assoc {:a 1} 5 6)", "(merge)", "(merge nil {:a 1})",
        "(keys nil)", "(update {} :n 1+)", "(update {:n 1} :n 5)", "(get-in {:a 1} [:a :b])", "(get-in {:a 1} :a)",
        "(assoc-in {:a 1} [] 2)", "(assoc-in {:a 1} [:a :b] 2)", "(update-in {} [] 1+)", "(select-keys {:a 1} :a)",
        "(dissoc {:a 1})", "(hash-map :a 1 :a 2)", r#"(hash-map :a 1 "a" 2)"#, r#"(hash-map "" 1)"#, r#"{"" 1}"#,
        r#"{"a b" 1}"#, r#"(keys {"a b" 1 ":c" 2})"#, r#"(get {":a" 1} :a)"#, r#"(str {"a b" 1})"#,
        r#"(string-replace "aaa" "" "x")"#, r#"(string-split "abc" "")"#, r#"(string-split "" ",")"#,
        r#"(string-index "abc" "")"#, r#"(string-join '(1 2) ",")"#, r#"(string-join '("a") 5)"#,
        "(string-upcase \"\u{df}\")", "(string-downcase \"\u{130}\")", "(string-ref \"\u{e9}\" 0)",
        "(string-length \"\u{1f600}\")", "(substring \"\u{1f600}x\" 1)", r#"(string->symbol "")"#,
        r#"(string->symbol "a b")"#, r#"(string->symbol "(")"#, r#"(string->keyword "")"#, r#"(string->keyword ":a")"#,
        r#"(string->symbol "1")"#, r#"(symbol->string (string->symbol "a b"))"#, r#"(eval (string->symbol "if"))"#,
        r#"(eval (list (string->symbol "if") 1 2 3))"#, "(number->string 1e21)", r#"(number->string "a")"#,
        r##"(string->number "#x1f")"##, r#"(string->number " 42 ")"#, r#"(string->number "+5")"#, r#"(string->number "1.")"#,
        r#"(string->number "9223372036854775808")"#, r#"(string->number "1e")"#, r#"(string->number "--1")"#,
        r#"(string-trim 5)"#, r#"(str)"#, r#"(string-append)"#, r#"(substring "abc" 1.0)"#, r#"(substring "abc" 1 2.5)"#,
        r#"(string<? "a" "B")"#, r#"(string=? "a")"#, r#"(format #f)"#, r#"(format)"#, r#"(format 5 "x")"#,
    ]);
}

/// 1.13 hostile: odd JSON gives a value or a clean error, and never an infinity
#[test]
fn hostile_json_is_clean() {
    all_clean(&[
        r#"(parse-json "9223372036854775808")"#, r#"(parse-json "-9223372036854775809")"#, r#"(parse-json "1e999")"#,
        r#"(parse-json "-1e999")"#, r#"(parse-json "-0")"#, r#"(parse-json "01")"#, r#"(parse-json "1.")"#,
        r#"(parse-json ".5")"#, r#"(parse-json "+1")"#, r#"(parse-json "NaN")"#, r#"(parse-json "Infinity")"#,
        r#"(parse-json "\"\\ud83d\\ude00\"")"#, r#"(parse-json "\"\\ud800\"")"#, r#"(parse-json "\"\\x41\"")"#,
        r#"(parse-json "{\"a\":1,\"a\":2}")"#, r#"(parse-json "{\"\":1}")"#, r#"(parse-json "{\"a b\":1}")"#,
        r#"(parse-json "[")"#, r#"(parse-json "]")"#, r#"(parse-json "{\"a\":}")"#, r#"(parse-json "tru")"#,
        r#"(parse-json "\"a\nb\"")"#, r#"(parse-json "[1,2,3,]")"#, r#"(parse-json "// c\n1")"#,
        r#"(json (string->symbol "a\"b"))"#, r#"(json {"a\"b" 1})"#, r#"(json "\0\c01\c1f")"#, r#"(json 1e21)"#,
        r#"(json 1e-7)"#, r#"(json 2.0)"#, r#"(json (list 'quote 'x))"#, r#"(json ''x)"#, r#"(json)"#, r#"(json 1 2)"#,
        r#"(json-pretty)"#, r#"(json-pretty [])"#, r#"(json-pretty {})"#, r#"(json-pretty [[] {} [[]]])"#,
        r#"(parse-json (json (parse-json "{\"a\":[1,2,{\"b\":null}]}")))"#, r#"(json (defmacro mm () 1))"#,
        r#"(json (type-of 1))"#, r#"(json #\a)"#, "(json \"\u{1f600}\")", "(parse-json (json \"\u{1f600}\"))",
    ]);
}

/// 1.13 hostile: JSON arrays nested 100000 deep give a value or a clean error, not a crash
#[test]
fn hostile_parse_json_nested_100000_deep_is_clean() {
    let src = format!("(length (parse-json \"{}{}\"))", "[".repeat(100_000), "]".repeat(100_000));
    all_clean(&[&src]);
}

/// 1.13 hostile: JSON objects nested 100000 deep give a value or a clean error, not a crash
#[test]
fn hostile_parse_json_objects_nested_100000_deep_is_clean() {
    let src = format!("(length (parse-json \"{}1{}\"))", "{\\\"a\\\":".repeat(100_000), "}".repeat(100_000));
    all_clean(&[&src]);
}

// ------------------------------------------------------------------ found while hunting

val! {
    /// 1.8: range counts up to but not including b, also right below the largest integer
    range_just_below_the_largest_integer: "(range 9223372036854775805 9223372036854775807)" => "(9223372036854775805 9223372036854775806)";
    /// 1.8: the entry that (assoc key alist) gives is a pair; its key is read with car
    assoc_entry_key_is_read_with_car: "(car (assoc 'b '((a . 1) (b . 2))))" => "b";
    /// 1.8: car of a pair made by cons is its first half, as cdr is its second
    car_of_a_pair_made_by_cons_is_its_first_half: "(list (car (cons 1 2)) (cdr (cons 1 2)))" => "(1 2)";
}
