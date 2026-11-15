//! GOAL.md Part 1, section 1.7 (numbers): every sentence of the section is at least one test.
//! Black-box: written from the specification only, through `Interp::bare()` and `eval_str`.
#![allow(dead_code, unused_macros, unused_imports)]

use ea_goal::{Error, Interp, Value};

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

/// Every form is an error, or a value that does not print as an infinity or a not-a-number.
fn each_finite(srcs: &[&str]) {
    let mut problems = Vec::new();
    for s in srcs {
        let mut it = Interp::bare();
        match it.eval_str(s) {
            Ok(v) => {
                let text = format!("{}", v).to_lowercase();
                if text.contains("inf") || text.contains("nan") {
                    problems.push(format!("FAIL[{}] value | {} | got {} | want an error: the result is not a finite number", me(), one(s), text));
                }
            }
            Err(e) => {
                if e.kind_word() == "internal" || e.line as u64 == 0 {
                    problems.push(format!("FAIL[{}] unclean error | {} | {}", me(), one(s), show(&e)));
                }
            }
        }
    }
    if !problems.is_empty() {
        panic!("{}", problems.join("\n"));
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

// ------------------------------------------------------------------ kinds and overflow

val! {
    /// 1.7: (+ 1 2) is 3: integers stay integers
    add_of_integers_is_an_integer: "(+ 1 2)" => "3";
    /// 1.7: (+ 1 2.0) is 3.0: a float makes the result a float
    add_of_integer_and_float_is_a_float: "(+ 1 2.0)" => "3.0";
    /// 1.7: (* 2 0.5) is 1.0
    multiply_of_integer_and_float_is_a_float: "(* 2 0.5)" => "1.0";
    /// 1.7: subtraction keeps the kinds apart in the same way
    subtract_keeps_the_kind: "(list (- 5 3) (- 5.0 3) (- 10 1 2 3))" => "(2 2.0 4)";
    /// 1.7: multiplication of integers is an integer
    multiply_of_integers_is_an_integer: "(* 2 3 4)" => "24";
    /// 1.7: a float stays a float also when its value is whole
    whole_float_results_stay_floats: "(list (+ 1.5 1.5) (- 5.0 5) (* 2.0 3))" => "(3.0 0.0 6.0)";
    /// 1.7: arithmetic right up to the largest integer is fine
    add_up_to_the_largest_integer_is_fine: "(+ 9223372036854775806 1)" => "9223372036854775807";
    /// 1.7: arithmetic right down to the smallest integer is fine
    subtract_down_to_the_smallest_integer_is_fine: "(- -9223372036854775807 1)" => "-9223372036854775808";
    /// 1.7: adding a float to the largest integer gives a float, not an overflow
    largest_integer_plus_a_float_is_a_float: "(float? (+ 9223372036854775807 1.0))" => "#t";
}

bad! {
    /// 1.7: integer overflow is an error (every integer operation that can overflow)
    integer_overflow_is_an_error: [
        "(+ 9223372036854775807 1)",
        "(* 4611686018427387904 2)",
        "(- -9223372036854775808 1)",
        "(- -9223372036854775808)",
        "(abs -9223372036854775808)",
        "(1+ 9223372036854775807)",
        "(1- -9223372036854775808)",
        "(quotient -9223372036854775808 -1)",
        "(* 3037000500 3037000500)",
        "(+ 1 2 3 9223372036854775807)",
    ] => "value";
    /// 1.5 + 1.7: integer overflow through a place form is an error too
    integer_overflow_through_a_place_form_is_an_error: [
        "(define x 9223372036854775807) (1+! x)",
        "(define x 9223372036854775807) (+! x 1)",
        "(define x 4611686018427387904) (*! x 2)",
    ] => "value";
}

// ------------------------------------------------------------------ division

val! {
    /// 1.7: (/ 6 3) is 2: exact when it can be
    divide_is_exact_when_it_can_be: "(/ 6 3)" => "2";
    /// 1.7: (/ 7 2) is 3.5: otherwise a float
    divide_gives_a_float_when_not_exact: "(/ 7 2)" => "3.5";
    /// 1.7: an inexact division of a negative number is a float
    divide_of_a_negative_gives_a_float: "(/ -7 2)" => "-3.5";
    /// 1.7: a float operand gives a float also when the division is exact
    divide_with_a_float_gives_a_float: "(/ 6.0 3)" => "2.0";
    /// 1.7: division takes several divisors
    divide_takes_several_divisors: "(/ 12 2 3)" => "2";
    /// 1.7: zero divided by a number is exact
    divide_zero_by_a_number_is_zero: "(/ 0 5)" => "0";
    /// 1.7: (quotient 7 2) is 3, the whole part
    quotient_gives_the_whole_part: "(quotient 7 2)" => "3";
    /// 1.7: the whole part of a negative quotient is cut toward zero
    quotient_of_a_negative_cuts_toward_zero: "(list (quotient -7 2) (quotient 7 -2))" => "(-3 -3)";
    /// 1.7: (mod -7 3) is 2, the sign of the divisor
    mod_takes_the_sign_of_the_divisor: "(mod -7 3)" => "2";
    /// 1.7: mod with a negative divisor is negative or zero
    mod_with_a_negative_divisor_is_negative: "(list (mod 7 -3) (mod -7 -3) (mod 6 -3))" => "(-2 -1 0)";
    /// 1.7: mod of positive numbers is the plain remainder
    mod_of_positive_numbers: "(mod 7 3)" => "1";
    /// 1.7: (rem -7 3) is -1
    rem_takes_the_sign_of_the_dividend: "(rem -7 3)" => "-1";
    /// 1.7: rem with a negative divisor keeps the sign of the dividend
    rem_with_a_negative_divisor: "(list (rem 7 -3) (rem 7 3))" => "(1 1)";
    /// 1.7: (+) is 0
    add_of_nothing_is_zero: "(+)" => "0";
    /// 1.7: (*) is 1
    multiply_of_nothing_is_one: "(*)" => "1";
    /// 1.7: (- x) negates and keeps the kind
    minus_with_one_argument_negates: "(list (- 5) (- 2.5) (- -3))" => "(-5 -2.5 3)";
    /// 1.7: (/ x) is the reciprocal
    divide_with_one_argument_is_the_reciprocal: "(list (/ 4) (/ 0.5))" => "(0.25 2.0)";
    /// 1.7: the reciprocal of 1 is exact
    reciprocal_of_one_is_exact: "(/ 1)" => "1";
    /// 1.7: (+ x) and (* x) with one argument give it back
    add_and_multiply_of_one_argument: "(list (+ 5) (* 5) (+ 2.5))" => "(5 5 2.5)";
}

bad! {
    /// 1.7: dividing by zero is an error
    divide_by_zero_is_an_error: ["(/ 1 0)", "(/ 1.0 0)", "(/ 1 0.0)", "(/ 0 0)", "(/ 0)", "(/ 12 3 0)"] => "value";
    /// 1.7: quotient, mod and rem by zero are errors too
    quotient_mod_rem_by_zero_are_errors: ["(quotient 1 0)", "(mod 1 0)", "(rem 1 0)"] => "value";
    /// 1.5 + 1.7: dividing a place by zero is an error
    divide_bang_by_zero_is_an_error: ["(define x 4) (/! x 0)"] => "value";
}

// ------------------------------------------------------------------ equality and order

val! {
    /// 1.7: numbers are equal by value: (= 1 1.0) is #t
    equals_compares_numbers_by_value: "(= 1 1.0)" => "#t";
    /// 1.7: different numbers are not equal
    equals_is_false_for_different_numbers: "(= 1 2)" => "#f";
    /// 1.7: strings are equal by text
    equals_compares_strings_by_text: r#"(list (= "ab" (str "a" "b")) (= "a" "b"))"# => "(#t #f)";
    /// 1.7: lists are equal by content
    equals_compares_lists_by_content: "(list (= '(1 2 (3)) (list 1 2 (list 3))) (= '(1 2) '(1 3)) (= '(1 2) '(1 2 3)))" => "(#t #f #f)";
    /// 1.7: vectors are equal by content
    equals_compares_vectors_by_content: "(list (= [1 2] [1 2]) (= [1 2] [2 1]))" => "(#t #f)";
    /// 1.7: a list and a vector with the same elements are equal
    equals_list_and_vector_with_the_same_elements: "(= '(1 2 3) [1 2 3])" => "#t";
    /// 1.7: that also holds for nested lists and vectors
    equals_nested_list_and_vector: "(= [1 [2 3]] '(1 (2 3)))" => "#t";
    /// 1.7: maps are equal by content; key order does not matter
    equals_maps_ignore_key_order: "(= {:a 1 :b 2} {:b 2 :a 1})" => "#t";
    /// 1.7: maps with different values or keys are not equal
    equals_maps_with_different_content: "(list (= {:a 1} {:a 2}) (= {:a 1} {:b 1}) (= {:a 1} {:a 1 :b 2}))" => "(#f #f #f)";
    /// 1.7: numbers inside structures are still compared by value
    equals_numbers_by_value_inside_structures: "(list (= '(1 2) '(1.0 2.0)) (= {:a 1} {:a 1.0}))" => "(#t #t)";
    /// 1.7: (= a b...) takes more than two values
    equals_takes_more_than_two_values: "(list (= 1 1 1) (= 1 1 2))" => "(#t #f)";
    /// 1.7: symbols, keywords and booleans are the same when they are the same
    equals_symbols_keywords_and_booleans: "(list (= 'a 'a) (= 'a 'b) (= :k :k) (= :k :j) (= #t #t) (= #t #f))" => "(#t #f #t #f #t #f)";
    /// 1.7: eq? is the same function as =
    eq_is_the_same_function: "(list (eq? '(1 2) '(1 2)) (eq? 1 1.0) (eq? 1 2))" => "(#t #t #f)";
    /// 1.7: equal? is the same function as =
    equal_is_the_same_function: r#"(list (equal? '(1 2) [1 2]) (equal? 1 1.0) (equal? "a" "b"))"# => "(#t #t #f)";
    /// 1.7: (!= a b) is the opposite of =
    not_equals_is_the_opposite: "(list (!= 1 2) (!= 1 1.0) (!= '(1) '(1)) (!= \"a\" \"b\"))" => "(#t #f #f #t)";
    /// 1.7: < reads as a chain
    less_than_reads_as_a_chain: "(list (< 1 2 3) (< 1 3 2) (< 1 1))" => "(#t #f #f)";
    /// 1.7: > reads as a chain
    greater_than_reads_as_a_chain: "(list (> 3 2 1) (> 3 1 2) (> 1 1))" => "(#t #f #f)";
    /// 1.7: <= reads as a chain
    less_or_equal_reads_as_a_chain: "(list (<= 1 1 2) (<= 2 1) (<= 1 2 2 1))" => "(#t #f #f)";
    /// 1.7: >= reads as a chain
    greater_or_equal_reads_as_a_chain: "(list (>= 3 3 2) (>= 1 2) (>= 3 2 2 3))" => "(#t #f #f)";
    /// 1.7: comparisons mix integers and floats
    comparisons_mix_integers_and_floats: "(list (< 1 2.5) (> 2.5 2) (<= 2 2.0) (>= 2.0 2))" => "(#t #t #t #t)";
    /// 1.7: comparisons take any count of numbers
    comparison_takes_five_numbers: "(< 1 2 3 4 5)" => "#t";
    /// 1.7: "any count" includes one number, where the chain holds trivially
    comparison_of_one_number_is_true: "(< 5)" => "#t";
}

bad! {
    /// 1.7: the order comparisons are for numbers only
    comparisons_refuse_values_that_are_not_numbers: [r#"(< "a" "b")"#, r#"(< 1 "b")"#, "(> 'a 1)", "(<= 1 2 'c)", "(>= nil 1)", "(< '(1) '(2))"] => "type";
}

// ------------------------------------------------------------------ min, max, abs, clamp, rounding

val! {
    /// 1.7: min and max of integers are integers
    min_and_max_keep_integers: "(list (min 3 1 2) (max 3 1 2))" => "(1 3)";
    /// 1.7: min and max of floats are floats
    min_and_max_keep_floats: "(list (min 1.5 2.5) (max 1.5 2.5))" => "(1.5 2.5)";
    /// 1.7: abs keeps the kind of its argument
    abs_keeps_the_kind: "(list (abs -3) (abs 3) (abs -3.5))" => "(3 3 3.5)";
    /// 1.7: "keep the kind of their arguments": with mixed kinds each result is the argument itself
    min_and_max_of_mixed_kinds_give_the_argument_itself: "(list (min 1 2.0) (max 1 2.0))" => "(1 2.0)";
    /// 1.7: (clamp x lo hi) holds x between lo and hi
    clamp_holds_a_number_in_range: "(list (clamp 5 0 3) (clamp -1 0 3) (clamp 2 0 3))" => "(3 0 2)";
    /// 1.7: clamp works on floats
    clamp_works_on_floats: "(list (clamp 2.5 0.0 3.0) (clamp 9.5 0.0 3.0))" => "(2.5 3.0)";
    /// 1.7: minmax is the same as clamp
    minmax_is_the_same_as_clamp: "(list (minmax 5 0 3) (minmax -1 0 3) (minmax 2 0 3))" => "(3 0 2)";
    /// 1.7: floor gives an INTEGER, rounding down
    floor_rounds_down_to_an_integer: "(list (floor 2.7) (floor -2.7) (floor 2.0))" => "(2 -3 2)";
    /// 1.7: ceil gives an INTEGER, rounding up
    ceil_rounds_up_to_an_integer: "(list (ceil 2.1) (ceil -2.1) (ceil 2.0))" => "(3 -2 2)";
    /// 1.7: round rounds halves away from zero
    round_rounds_halves_away_from_zero: "(list (round 2.5) (round -2.5) (round 0.5) (round -0.5) (round 1.5) (round 3.5))" => "(3 -3 1 -1 2 4)";
    /// 1.7: round goes to the nearest integer otherwise
    round_goes_to_the_nearest_integer: "(list (round 2.4) (round 2.6) (round -2.4) (round -2.6))" => "(2 3 -2 -3)";
    /// 1.7: trunc gives an INTEGER, cutting toward zero
    trunc_cuts_toward_zero: "(list (trunc 2.7) (trunc -2.7))" => "(2 -2)";
    /// 1.7: all four give a value of the integer kind
    rounding_functions_give_the_integer_kind: "(list (integer? (floor 2.5)) (integer? (ceil 2.5)) (integer? (round 2.5)) (integer? (trunc 2.5)))" => "(#t #t #t #t)";
    /// 1.7: an integer goes through the four unchanged
    rounding_functions_keep_an_integer: "(list (floor 5) (ceil 5) (round 5) (trunc -5))" => "(5 5 5 -5)";
    /// 1.7: (the int x) cuts a float to an integer, toward zero
    the_int_cuts_toward_zero: "(list (the int 2.9) (the int -2.9) (the int 5))" => "(2 -2 5)";
    /// 1.7: (the float x) turns an integer into a float
    the_float_turns_an_integer_into_a_float: "(list (the float 2) (the float 2.5))" => "(2.0 2.5)";
    /// 1.7: (1+ x) and (1- x) return a value
    one_plus_and_one_minus_return_a_value: "(list (1+ 5) (1- 5) (1+ 1.5))" => "(6 4 2.5)";
    /// 1.7: (1+ x) and (1- x) are plain functions and change nothing
    one_plus_and_one_minus_change_nothing: "(define x 5) (1+ x) (1- x) x" => "5";
    /// 1.7: 1+ is a function value that can be passed around
    one_plus_is_a_plain_function: "(map 1+ '(1 2 3))" => "(2 3 4)";
}

bad! {
    /// 1.7: a float too large for an integer cannot be rounded to one
    rounding_a_float_past_the_integer_range_is_an_error: ["(round 1e30)", "(floor 1e30)", "(ceil -1e30)", "(trunc 1e30)", "(the int 1e30)"] => "value";
}

// ------------------------------------------------------------------ the math functions

val! {
    /// 1.7: sqrt gives a float
    sqrt_gives_a_float: "(list (sqrt 4) (sqrt 2.25))" => "(2.0 1.5)";
    /// 1.7: pow gives a float
    pow_gives_a_float: "(list (pow 2 3) (pow 4 0.5) (pow 2 -1))" => "(8.0 2.0 0.5)";
    /// 1.7: exp and log give floats
    exp_and_log_give_floats: "(list (exp 0) (log 1))" => "(1.0 0.0)";
    /// 1.7: log is the natural logarithm, the inverse of exp
    log_is_the_inverse_of_exp: "(< (abs (- (log (exp 1)) 1)) 1e-12)" => "#t";
    /// 1.7: sin, cos and tan of 0
    sin_cos_tan_of_zero: "(list (sin 0) (cos 0) (tan 0))" => "(0.0 1.0 0.0)";
    /// 1.7: sin, cos and tan work in radians
    sin_cos_tan_work_in_radians: "(list (< (abs (- (sin (/ PI 2)) 1)) 1e-12) (< (abs (+ (cos PI) 1)) 1e-12) (< (abs (- (tan (/ PI 4)) 1)) 1e-12))" => "(#t #t #t)";
    /// 1.7: asin and acos give radians
    asin_and_acos_give_radians: "(list (acos 1) (asin 0) (< (abs (- (asin 1) (/ PI 2))) 1e-12) (< (abs (- (acos 0) (/ PI 2))) 1e-12))" => "(0.0 0.0 #t #t)";
    /// 1.7: (atan y) with one argument
    atan_with_one_argument: "(list (atan 0) (< (abs (- (atan 1) (/ PI 4))) 1e-12))" => "(0.0 #t)";
    /// 1.7: (atan y x) with two arguments knows the quadrant; y comes first
    atan_with_two_arguments_knows_the_quadrant: "(list (< (abs (- (atan 1 1) (/ PI 4))) 1e-12) (< (abs (- (atan 1 -1) (* 3 (/ PI 4)))) 1e-12) (< (abs (- (atan 0 -1) PI)) 1e-12) (< (abs (+ (atan -1 0) (/ PI 2))) 1e-12))" => "(#t #t #t #t)";
    /// 1.7: deg->rad and rad->deg convert
    deg_rad_conversions: "(list (< (abs (- (deg->rad 180) PI)) 1e-12) (< (abs (- (rad->deg PI) 180)) 1e-9) (< (abs (- (rad->deg (deg->rad 37)) 37)) 1e-9))" => "(#t #t #t)";
    /// 1.7: PI is defined
    pi_is_defined: "PI" => "3.141592653589793";
    /// 1.7: the math functions give floats also for integer arguments
    math_functions_give_floats_for_integers: "(list (float? (sqrt 4)) (float? (pow 2 2)) (float? (exp 0)) (float? (log 1)) (float? (sin 0)) (float? (cos 0)) (float? (atan 1 1)))" => "(#t #t #t #t #t #t #t)";
}

bad! {
    /// 1.7: a result that is not a finite number is an error: square root of a negative
    sqrt_of_a_negative_is_an_error: ["(sqrt -1)", "(sqrt -0.5)"] => "value";
    /// 1.7: a result that is not a finite number is an error: overflow in the math functions
    math_overflow_is_an_error: ["(exp 1000)", "(pow 10 400)", "(pow 2.0 5000)"] => "value";
    /// 1.7: a result that is not a finite number is an error: logarithms of zero and of negatives
    log_of_zero_or_a_negative_is_an_error: ["(log 0)", "(log -1)"] => "value";
    /// 1.7: a result that is not a finite number is an error: asin and acos outside -1..1
    asin_and_acos_out_of_range_are_errors: ["(asin 2)", "(acos 2)", "(acos -1.5)"] => "value";
    /// 1.7: a result that is not a finite number is an error: a negative base with a fractional power, zero to a negative power
    pow_without_a_finite_result_is_an_error: ["(pow -8 0.5)", "(pow 0 -1)"] => "value";
    /// 1.7: a result that is not a finite number is an error also in plain float arithmetic
    float_overflow_in_plain_arithmetic_is_an_error: ["(* 1e308 10)", "(+ 1e308 1e308)", "(- -1e308 1e308)", "(/ 1e308 1e-308)"] => "value";
}

/// 1.7 hostile: no form can produce an infinity or a not-a-number as a value
#[test]
fn hostile_no_form_gives_an_infinity_or_a_not_a_number() {
    each_finite(&[
        "(lerp-scale 0.0 1.0 5.0 3.0 3.0)",
        "(lerp-scale 0 1 3 3 3)",
        "(/ 0.0 0.0)",
        "(lerp 1e308 -1e308 2.0)",
        "(lerp-clamp -1e308 1e308 0.5)",
        "(rad->deg 1e308)",
        "(* 1e200 1e200)",
        "(- (* 1e200 1e200) (* 1e200 1e200))",
        "(/ 1 1e-320)",
        "(exp 710)",
        "(pow 2 1024)",
        "(reduce * 1.0 (repeat 400 10.0))",
        "(sum (list 1e308 1e308))",
        "(apply + (list 1e308 1e308))",
        "(mod 5 0.0)",
        "(mod 5.5 0.0)",
        "(rem 5.5 0)",
        "(quotient 5.5 0.0)",
        "(tan (/ PI 2))",
        "(atan 0 0)",
        "(sqrt -0.0)",
        "(pow 0 0)",
        "(pow -1 0.5)",
        "(log 0.0)",
        "(seek 1e308 -1e308 1e308)",
        "(seek -1e308 1e308 1.7e308)",
        "(abs -1e308)",
        "(max 1e308 (* 1e308 1))",
        "(define x 1e308) (*! x 10) x",
        "(define x 1e308) (+! x 1e308) x",
        "(the float 9223372036854775807)",
        "(clamp 1e308 -1e308 1e308)",
        "(- 1e308 -1e308)",
        "(1+ 1.7976931348623157e308)",
        "(* 2 1.7976931348623157e308)",
    ]);
}

// ------------------------------------------------------------------ seek and the lerps

val! {
    /// 1.7: seek moves x toward the target by at most the step
    seek_moves_by_at_most_the_step: "(seek 0 10 3)" => "3";
    /// 1.7: seek never overshoots, upward or downward
    seek_never_overshoots: "(list (seek 9 10 3) (seek 1 0 3))" => "(10 0)";
    /// 1.7: seek moves down when the target is lower
    seek_moves_down_toward_a_lower_target: "(seek 10 0 3)" => "7";
    /// 1.7: seek at the target stays there
    seek_at_the_target_stays: "(seek 5 5 1)" => "5";
    /// 1.7: seek works on floats
    seek_works_on_floats: "(list (seek 0.0 1.0 0.25) (seek 1.0 0.0 0.25) (seek 0.9 1.0 0.25))" => "(0.25 0.75 1.0)";
    /// 1.7: the order is CURRENT, TARGET, STEP
    seek_order_is_current_target_step: "(seek 2 100 5)" => "7";
    /// 1.7: (lerp a b t) is a + t*(b-a)
    lerp_follows_its_formula: "(list (lerp 0.0 10.0 0.5) (lerp 0.0 10.0 0.0) (lerp 0.0 10.0 1.0) (lerp 10.0 20.0 0.25))" => "(5.0 0.0 10.0 12.5)";
    /// 1.7: lerp is not clamped
    lerp_is_not_clamped: "(list (lerp 0.0 10.0 2.0) (lerp 0.0 10.0 -1.0))" => "(20.0 -10.0)";
    /// 1.7: lerp of integers follows the same formula
    lerp_of_integers_has_the_formula_value: "(list (= (lerp 0 10 2) 20) (= (lerp 10 20 0.5) 15))" => "(#t #t)";
    /// 1.7: lerp-clamp holds t in 0..1
    lerp_clamp_holds_t_in_range: "(list (lerp-clamp 0.0 10.0 2.0) (lerp-clamp 0.0 10.0 -1.0) (lerp-clamp 0.0 10.0 0.5))" => "(10.0 0.0 5.0)";
    /// 1.7: lerp-scale maps x from the IN range to the OUT range
    lerp_scale_maps_in_range_to_out_range: "(lerp-scale 0.0 100.0 5.0 0.0 10.0)" => "50.0";
    /// 1.7: lerp-scale is clamped at both ends
    lerp_scale_is_clamped: "(list (lerp-scale 0.0 100.0 20.0 0.0 10.0) (lerp-scale 0.0 100.0 -5.0 0.0 10.0))" => "(100.0 0.0)";
    /// 1.7: the argument order of lerp-scale is out-lo out-hi x in-lo in-hi
    lerp_scale_takes_the_out_range_first: "(lerp-scale 100.0 200.0 2.5 0.0 10.0)" => "125.0";
}

// ------------------------------------------------------------------ tests and aliases

val! {
    /// 1.7: zero? and nonzero?
    zero_and_nonzero_tests: "(list (zero? 0) (zero? 0.0) (zero? 1) (nonzero? 1) (nonzero? 0) (nonzero? 0.5))" => "(#t #t #f #t #f #t)";
    /// 1.7: positive? and negative?
    positive_and_negative_tests: "(list (positive? 1) (positive? 0) (positive? -1) (negative? -1) (negative? 0) (negative? 1.5) (positive? 0.5))" => "(#t #f #f #t #f #f #t)";
    /// 1.7: even? and odd?, also for negative numbers
    even_and_odd_tests: "(list (even? 2) (even? 3) (even? 0) (odd? 3) (odd? 2) (odd? -3) (even? -2))" => "(#t #f #t #t #f #t #t)";
    /// 1.7: number? is true for integers and floats only
    number_test: r#"(list (number? 1) (number? 1.5) (number? "1") (number? 'a) (number? nil))"# => "(#t #t #f #f #f)";
    /// 1.7: integers and floats are different kinds
    integer_and_float_tests_tell_the_kinds_apart: "(list (integer? 1) (integer? 1.0) (float? 1.0) (float? 1))" => "(#t #f #t #f)";
    /// 1.7: integer? and float? are false for things that are not numbers
    integer_and_float_tests_are_false_for_other_values: r#"(list (integer? "1") (float? "1.0") (integer? nil))"# => "(#f #f #f)";
    /// 1.7: int? is integer?
    int_test_is_the_integer_test: r#"(list (int? 1) (int? 1.5) (int? "1"))"# => "(#t #f #f)";
    /// 1.7: fmin, fmax and fabs are other names for min, max and abs
    fmin_fmax_fabs_are_aliases: "(list (fmin 1 2) (fmax 1 2) (fabs -2) (fabs -2.5) (fmin 1.5 2.5) (fmax 1.5 2.5))" => "(1 2 2 2.5 1.5 2.5)";
    /// 1.11: a float always shows a dot, also when its value is whole
    whole_floats_print_with_a_dot: "(list (* 1.0 100) (/ 9.0 3) (+ 0.5 0.5) (- 0.5 0.5))" => "(100.0 3.0 1.0 0.0)";
}

/// 1.11: very large and very small floats still show a dot or an exponent
#[test]
fn large_and_small_floats_print_with_a_dot_or_an_exponent() {
    for src in ["1e21", "1e100", "1e-7", "1.5e300", "(* 1e10 1e10)", "(/ 1.0 3)", "123456789012345680000.0", "-1e21"] {
        let s = ok(src);
        if !(s.contains('.') || s.contains('e') || s.contains('E')) {
            panic!("FAIL[{}] value | {} | got {} | want a dot or an exponent", me(), src, s);
        }
    }
}

/// 1.1 + 1.11: a float printed by the interpreter reads back as the same float
#[test]
fn printed_floats_read_back_as_the_same_number() {
    for src in ["0.1", "1e21", "1e-7", "1.5e300", "123456.789", "(/ 1.0 3)", "(sqrt 2)", "-2.5e-10"] {
        let printed = ok(src);
        is(&format!("(= {} {})", printed, src), "#t");
    }
}

bad! {
    /// 1.7: arithmetic is for numbers only
    arithmetic_refuses_values_that_are_not_numbers: [r#"(+ 1 "a")"#, "(* 'a 2)", "(- nil)", r#"(/ "6" 3)"#, "(+ 1 '(2))", "(+ 1 #t)"] => "type";
    /// 1.7: the number functions refuse values that are not numbers
    number_functions_refuse_values_that_are_not_numbers: [r#"(sqrt "x")"#, r#"(zero? "a")"#, "(abs nil)", r#"(min 1 "a")"#, "(floor 'a)", r#"(even? "2")"#, "(seek 'a 1 1)", r#"(lerp 0 "1" 0.5)"#, "(1+ nil)", r#"(mod "7" 3)"#, "(sin :a)", "(clamp 1 'a 3)"] => "type";
    /// 1.7: a wrong number of arguments is an arity error
    number_functions_check_their_argument_count: ["(abs)", "(abs 1 2)", "(clamp 1 2)", "(seek 1 2)", "(-)", "(/)", "(sqrt)", "(sqrt 1 2)", "(lerp 1 2)", "(1+)", "(1+ 1 2)", "(quotient 1)", "(mod 1)", "(pow 2)", "(lerp-scale 1 2 3 4)", "(zero?)", "(atan 1 2 3)", "(floor)"] => "arity";
    /// 1.7: (the type x) knows int and float; another target type is an error
    the_with_an_unknown_type_is_an_error: ["(the string 5)", "(the 5 5)"] => "type|syntax|value";
}
