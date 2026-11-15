//! GOAL.md Part 1, sections 1.1 (the reader) and 1.2 (how a form is evaluated).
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

/// The error names this line and column (both counted from 1).
fn is_at(src: &str, line: u64, col: u64) {
    let e = err(src);
    if (e.line as u64, e.col as u64) != (line, col) {
        panic!("FAIL[{}] position | {} | got {} | want @{}:{}", me(), one(src), show(&e), line, col);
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
fn guarded<T: Send + 'static>(secs: u64, stack_mb: usize, what: &str, f: impl FnOnce() -> T + Send + 'static) -> T {
    let name = me();
    let (tx, rx) = mpsc::channel();
    let mut b = std::thread::Builder::new().name(name.clone());
    if stack_mb > 0 {
        b = b.stack_size(stack_mb << 20);
    }
    let handle = b.spawn(move || { let _ = tx.send(f()); }).expect("spawn");
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(v) => {
            let _ = handle.join();
            v
        }
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("FAIL[{}] HANG no result after {} s | {}", name, secs, one(what)),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            let why = match handle.join() {
                Err(p) => p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "?".to_string()),
                Ok(_) => "?".to_string(),
            };
            panic!("FAIL[{}] PANIC inside the interpreter | {} | {}", name, one(what), one(&why))
        }
    }
}

/// Every input gives a value or an ordinary error (kind not `internal`, a message, a line and a column),
/// never a panic or a hang. `want`: "" = a value is fine too; "read|syntax" = must be an error of such a kind.
fn all_clean(srcs: &[String], want: &str) {
    let list: Vec<String> = srcs.to_vec();
    let want = want.to_string();
    let problems: Vec<String> = guarded(90, 0, "a batch of hostile inputs", move || {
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

fn strs(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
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
macro_rules! prints {
    ($( $(#[$m:meta])* $name:ident : $src:expr => $want:expr ; )*) => {
        $( $(#[$m])* #[test] fn $name() { is_out($src, $want); } )*
    };
}

// ------------------------------------------------------------------ 1.1 numbers

val! {
    /// 1.1: a run of digits is an integer
    integer_plain_digits_read_as_integer: "42" => "42";
    /// 1.1: a leading minus sign gives a negative integer
    integer_with_minus_sign_reads: "-7" => "-7";
    /// 1.1: a leading plus sign is accepted
    integer_with_plus_sign_reads: "+5" => "5";
    /// 1.1: #x reads a hexadecimal integer
    integer_hex_reads: "#x1f" => "31";
    /// 1.1: #b reads a binary integer
    integer_binary_reads: "#b1010" => "10";
    /// 1.1: integers are 64-bit signed, so the largest one reads
    integer_largest_64_bit_reads: "9223372036854775807" => "9223372036854775807";
    /// 1.1: integers are 64-bit signed, so the smallest one reads
    integer_smallest_64_bit_reads: "-9223372036854775808" => "-9223372036854775808";
    /// 1.1: the largest 64-bit value also reads in hex
    integer_largest_hex_reads: "#x7fffffffffffffff" => "9223372036854775807";
    /// 1.1: hex and binary literals are ordinary integers
    integer_hex_and_binary_add_up: "(+ #x10 #b11)" => "19";
    /// 1.1: a literal without dot or exponent is of the integer kind
    integer_literal_is_integer_kind: "(integer? 42)" => "#t";
    /// 1.1: a number without a dot or exponent is not a float
    integer_literal_is_not_a_float: "(float? 42)" => "#f";
    /// 1.1: digits, a dot and decimals are a float
    float_plain_reads: "1.0" => "1.0";
    /// 1.1: a trailing dot is enough to make a float
    float_with_trailing_dot_reads: "1." => "1.0";
    /// 1.1: a leading dot is enough to make a float
    float_with_leading_dot_reads: ".5" => "0.5";
    /// 1.1: a negative float reads
    float_negative_reads: "-0.25" => "-0.25";
    /// 1.1: a float with a negative exponent reads
    float_with_negative_exponent_reads: "2.5e-3" => "0.0025";
    /// 1.1: an exponent alone, without a dot, makes a float
    float_exponent_without_dot_is_float_kind: "(float? 1e3)" => "#t";
    /// 1.1: 1e3 is one thousand
    float_exponent_has_the_right_value: "(= 1e3 1000)" => "#t";
    /// 1.1: a trailing-dot number is of the float kind
    float_trailing_dot_is_float_kind: "(float? 1.)" => "#t";
}

/// 1.1 + 1.11: a float written as 1e3 still prints with a dot or an exponent
#[test]
fn float_written_with_exponent_prints_as_a_float() {
    let s = ok("1e3");
    if !(s.contains('.') || s.contains('e') || s.contains('E')) {
        panic!("FAIL[{}] value | 1e3 | got {} | want a dot or an exponent", me(), s);
    }
}

bad! {
    /// 1.1: overflow of a 64-bit integer literal is an error
    integer_literal_past_64_bits_is_an_error: "9223372036854775808" => "read|value";
    /// 1.1: overflow below the smallest 64-bit integer is an error
    integer_negative_literal_past_64_bits_is_an_error: "-9223372036854775809" => "read|value";
    /// 1.1: overflow of a hex literal is an error
    integer_hex_literal_past_64_bits_is_an_error: "#x8000000000000000" => "read|value";
    /// 1.1: overflow of a binary literal (64 ones) is an error
    integer_binary_literal_past_64_bits_is_an_error: &format!("#b{}", "1".repeat(64)) => "read|value";
}

// ------------------------------------------------------------------ 1.1 strings

val! {
    /// 1.1 + 1.11: a string reads and prints with its quotes
    string_plain_reads: r#""text""# => r#""text""#;
    /// 1.1: the empty string reads
    string_empty_reads: r#""""# => r#""""#;
    /// 1.1: the \n escape is one character
    string_escape_n_is_one_character: r#"(string-length "\n")"# => "1";
    /// 1.1: the \t escape is one character
    string_escape_t_is_one_character: r#"(string-length "\t")"# => "1";
    /// 1.1: the \\ escape is one character
    string_escape_backslash_is_one_character: r#"(string-length "\\")"# => "1";
    /// 1.1: the \" escape is one character
    string_escape_quote_is_one_character: r#"(string-length "\"")"# => "1";
    /// 1.1: the \0 escape is one character
    string_escape_zero_is_one_character: r#"(string-length "\0")"# => "1";
    /// 1.1: the \uXXXX escape is one character
    string_escape_u_is_one_character: r#"(string-length "\u00e9")"# => "1";
    /// 1.1: GOAL's \cXX escape (two hex digits) is one character
    string_escape_c_is_one_character: r#"(string-length "\c41")"# => "1";
    /// 1.1: \c41 is the letter A
    string_escape_c_gives_the_character_with_that_code: r#"(= "\c41" "A")"# => "#t";
    /// 1.1: \u0041 is the letter A
    string_escape_u_gives_the_character_with_that_code: r#"(= "\u0041" "A")"# => "#t";
    /// 1.1: \uXXXX accepts upper-case hex digits
    string_escape_u_accepts_upper_case_hex: r#"(= "\u00E9" "\u00e9")"# => "#t";
    /// 1.1: a raw line break inside a string is kept
    string_raw_line_break_is_kept: "(string-length \"a\nb\")" => "3";
    /// 1.1: a raw line break is the same character as \n
    string_raw_line_break_equals_the_escape: "(= \"a\nb\" \"a\\nb\")" => "#t";
    /// 1.1: all eight escapes together make eight characters
    string_with_every_escape_has_eight_characters: r#"(string-length "\n\t\r\\\"\0\u0041\c41")"# => "8";
    /// 1.1: a semicolon inside a string is text, not a comment
    string_keeps_a_semicolon: r#"(string-length "a;b")"# => "3";
    /// 1.1: a block-comment opener inside a string is text
    string_keeps_a_block_comment_opener: r##"(string-length "#| x")"## => "4";
    /// 1.1: brackets inside a string are text
    string_keeps_brackets: r#"(string-length "([{")"# => "3";
}

prints! {
    /// 1.1: \n is a line break
    string_escape_n_writes_a_line_break: r#"(print "a\nb")"# => "a\nb\n";
    /// 1.1: \t is a tab
    string_escape_t_writes_a_tab: r#"(print "a\tb")"# => "a\tb\n";
    /// 1.1: \r is a carriage return
    string_escape_r_writes_a_carriage_return: r#"(print "a\rb")"# => "a\rb\n";
    /// 1.1: \\ is one backslash
    string_escape_backslash_writes_a_backslash: r#"(print "a\\b")"# => "a\\b\n";
    /// 1.1: \" is a double quote
    string_escape_quote_writes_a_quote: r#"(print "a\"b")"# => "a\"b\n";
    /// 1.1: \0 is the character with code 0
    string_escape_zero_writes_code_zero: r#"(print "a\0b")"# => "a\0b\n";
    /// 1.1: \uXXXX is the character with that code
    string_escape_u_writes_the_character: r#"(print "\u0041\u00e9\u263a")"# => "A\u{e9}\u{263a}\n";
    /// 1.1: \cXX is the character with that two-digit hex code
    string_escape_c_writes_the_character: r#"(print "\c41\c62")"# => "Ab\n";
}

bad! {
    /// 1.1: any other escape is an error
    string_unknown_escape_is_an_error: r#""\q""# => "read";
    /// 1.1: \x is not one of the escapes
    string_escape_x_is_an_error: r#""\x41""# => "read";
    /// 1.1: \u needs four hex digits
    string_escape_u_with_two_digits_is_an_error: r#""\u12""# => "read";
    /// 1.1: \u needs hex digits
    string_escape_u_with_letters_is_an_error: r#""\uZZZZ""# => "read";
    /// 1.1: \c needs two hex digits
    string_escape_c_with_one_digit_is_an_error: r#""\c4""# => "read";
    /// 1.1: \c needs hex digits
    string_escape_c_with_letters_is_an_error: r#""\cZZ""# => "read";
    /// 1.1: a string without its closing quote is an error
    string_unclosed_is_an_error: r#""abc"# => "read";
    /// 1.1: a string that ends in a backslash is an error
    string_ending_in_backslash_is_an_error: r#""abc\"# => "read";
}

// ------------------------------------------------------------------ 1.1 characters, symbols, keywords, constants

val! {
    /// 1.1: a character is just its integer code
    character_letter_is_its_code: r"#\a" => "97";
    /// 1.1: case matters for characters too
    character_upper_case_letter_is_its_code: r"#\A" => "65";
    /// 1.1: a digit character is its code
    character_digit_is_its_code: r"#\0" => "48";
    /// 1.1: the named character for newline
    character_named_newline_is_10: r"#\\n" => "10";
    /// 1.1: the named character for space
    character_named_space_is_32: r"#\\s" => "32";
    /// 1.1: the named character for tab
    character_named_tab_is_9: r"#\\t" => "9";
    /// 1.1: with one backslash, n is the plain letter n
    character_plain_n_is_the_letter: r"#\n" => "110";
    /// 1.1: a character is an integer
    character_is_an_integer: r"(integer? #\a)" => "#t";
    /// 1.1: a character takes part in arithmetic
    character_adds_like_an_integer: r"(+ #\a 1)" => "98";
    /// 1.1: a plain name is a symbol
    symbol_plain_name_reads: "'name" => "name";
    /// 1.1: a symbol may hold a dot
    symbol_with_dot_reads: "'hand.R" => "hand.R";
    /// 1.1: a symbol may end in an exclamation mark
    symbol_with_bang_reads: "'set!" => "set!";
    /// 1.1: a symbol may hold stars
    symbol_with_stars_reads: "'*rig*" => "*rig*";
    /// 1.1: 1+ is a symbol, not a number
    symbol_one_plus_reads: "'1+" => "1+";
    /// 1.1: 1+ is of the symbol kind
    symbol_one_plus_is_a_symbol: "(symbol? '1+)" => "#t";
    /// 1.1: a lone minus is a symbol
    symbol_lone_minus_reads: "'-" => "-";
    /// 1.1: case matters in symbols
    symbol_case_matters: "(= 'abc 'ABC)" => "#f";
    /// 1.1: names that differ only in case are different variables
    symbol_case_gives_different_variables: "(define Foo 1) (define foo 2) (list Foo foo)" => "(1 2)";
    /// 1.1: a symbol may hold a hash sign inside
    symbol_with_hash_inside_reads: "'a#b" => "a#b";
    /// 1.1: a symbol may hold a colon inside
    symbol_with_colon_inside_reads: "'a:b" => "a:b";
    /// 1.1: a symbol may hold a vertical bar
    symbol_with_bar_reads: "'a|b" => "a|b";
    /// 1.1: a symbol may hold an at sign
    symbol_with_at_sign_reads: "'a@b" => "a@b";
    /// 1.1: a symbol may be made of operator characters
    symbol_of_operator_characters_reads: "'<=>" => "<=>";
    /// 1.1: a symbol may hold a slash, a question mark, a percent sign and an ampersand
    symbol_with_slash_question_percent_ampersand_reads: "'a/b?c%d&e" => "a/b?c%d&e";
    /// 1.1: a symbol may hold letters outside ASCII
    symbol_with_non_ascii_letters_reads: "'h\u{e9}llo" => "h\u{e9}llo";
    /// 1.1: a symbol ends at a bracket
    symbol_ends_at_a_bracket: "'(a(b)c)" => "(a (b) c)";
    /// 1.1: a keyword evaluates to itself
    keyword_evaluates_to_itself: ":name" => ":name";
    /// 1.1: a keyword may hold a dot
    keyword_with_dot_reads: ":hand.R" => ":hand.R";
    /// 1.1: a keyword is of the keyword kind
    keyword_is_a_keyword: "(keyword? :name)" => "#t";
    /// 1.1: #t is true
    constant_true_reads: "#t" => "#t";
    /// 1.1: #f is false
    constant_false_reads: "#f" => "#f";
    /// 1.1: nil is nothing
    constant_nil_reads: "nil" => "nil";
    /// 1.1: true is another name for #t
    word_true_is_true: "true" => "#t";
    /// 1.1: false is another name for #f
    word_false_is_false: "false" => "#f";
    /// 1.1: null is another name for nil
    word_null_is_nil: "null" => "nil";
}

// ------------------------------------------------------------------ 1.1 lists, vectors, maps, quotes

val! {
    /// 1.1: a quoted list is the list itself
    list_quoted_reads: "'(a b c)" => "(a b c)";
    /// 1.1: (a . b) is a dotted pair
    list_dotted_pair_reads: "'(a . b)" => "(a . b)";
    /// 1.1: a dot before the last element makes an improper list
    list_with_dotted_tail_reads: "'(1 2 . 3)" => "(1 2 . 3)";
    /// 1.1: a dot followed by a list is an ordinary list
    list_dot_followed_by_list_is_a_plain_list: "'(1 . (2 3))" => "(1 2 3)";
    /// 1.1: the empty list reads
    list_empty_reads: "'()" => "()";
    /// 1.1: nested lists read
    list_nested_reads: "'(1 (2 (3)) ())" => "(1 (2 (3)) ())";
    /// 1.1: a vector literal reads
    vector_literal_reads: "[1 2 3]" => "[1 2 3]";
    /// 1.1: each element of a vector literal is evaluated
    vector_elements_are_evaluated: "[(+ 1 2) (* 2 2)]" => "[3 4]";
    /// 1.1: the empty vector reads
    vector_empty_reads: "[]" => "[]";
    /// 1.1: vectors nest
    vector_nested_reads: "[[1] [2 [3]]]" => "[[1] [2 [3]]]";
    /// 1.1: a quoted vector is the form itself, its elements are not evaluated
    vector_quoted_is_not_evaluated: "'[a (+ 1 2)]" => "[a (+ 1 2)]";
    /// 1.1: a map literal reads; a string key is the same key as the keyword
    map_literal_reads: r#"{:k 1 "k2" 2}"# => "{:k 1 :k2 2}";
    /// 1.1: each value of a map literal is evaluated
    map_values_are_evaluated: "{:a (+ 1 2)}" => "{:a 3}";
    /// 1.1: the empty map reads
    map_empty_reads: "{}" => "{}";
    /// 1.8: entry order is kept as written
    map_keeps_the_written_entry_order: "{:b 1 :a 2}" => "{:b 1 :a 2}";
    /// 1.1: :k and "k" are the same key (keyword written, string asked)
    map_keyword_key_found_by_string: r#"(get {:k 1} "k")"# => "1";
    /// 1.1: :k and "k" are the same key (string written, keyword asked)
    map_string_key_found_by_keyword: r#"(get {"k" 1} :k)"# => "1";
    /// 1.1: 'x is (quote x), the form itself
    quote_gives_the_form: "'x" => "x";
    /// 1.1: (quote x) is the long way to write 'x
    quote_long_form_gives_the_form: "(quote x)" => "x";
    /// 1.1: a quoted list is not evaluated
    quote_keeps_a_call_as_data: "'(+ 1 2)" => "(+ 1 2)";
    /// 1.1: 'x reads as the list (quote x)
    quote_mark_reads_as_quote_form: "(car ''x)" => "quote";
    /// 1.1: the two ways of writing a quote are the same form
    quote_mark_equals_long_form: "(= ''x '(quote x))" => "#t";
    /// 1.1: a quasiquote without unquotes is a quote
    quasiquote_plain_is_a_quote: "`x" => "x";
    /// 1.1: unquote puts a value into a quasiquoted list
    quasiquote_unquote_inserts_a_value: "`(1 ,(+ 1 1) 3)" => "(1 2 3)";
    /// 1.1: unquote-splicing spreads a list into the form
    quasiquote_splice_spreads_a_list: "`(1 ,@(list 2 3) 4)" => "(1 2 3 4)";
    /// 1.1: splicing an empty list adds nothing
    quasiquote_splice_of_empty_list_adds_nothing: "`(1 ,@'() 2)" => "(1 2)";
    /// 1.1: unquote works at depth inside the quasiquoted form
    quasiquote_unquote_inside_nested_list: "`(a (b ,(+ 1 2)))" => "(a (b 3))";
    /// 1.1: quasiquote works in ordinary code with variables
    quasiquote_in_ordinary_code_reads_variables: "(define n 5) `(n is ,n)" => "(n is 5)";
    /// 1.1: quasiquote and unquote work inside [ ]
    quasiquote_unquote_inside_vector: "`[1 ,(+ 1 1)]" => "[1 2]";
    /// 1.1: unquote-splicing works inside [ ]
    quasiquote_splice_inside_vector: "`[1 ,@(list 2 3)]" => "[1 2 3]";
    /// 1.1: quasiquote and unquote work inside { }
    quasiquote_unquote_inside_map: "`{:a ,(+ 1 1)}" => "{:a 2}";
}

bad! {
    /// 1.1: a repeated key in a map literal is an error
    map_repeated_key_is_an_error: "{:a 1 :a 2}" => "read|syntax";
    /// 1.1: :a and "a" are the same key, so writing both is a repeated key
    map_keyword_and_string_of_same_name_is_a_repeated_key: r#"{:a 1 "a" 2}"# => "read|syntax";
    /// 1.1: an odd number of forms in a map literal is an error
    map_odd_number_of_forms_is_an_error: "{:a 1 :b}" => "read|syntax";
    /// 1.1: map keys must be keywords or strings, not symbols
    map_symbol_key_is_an_error: "{a 1}" => "read|syntax|type";
    /// 1.1: map keys must be keywords or strings, not numbers
    map_number_key_is_an_error: "{1 2}" => "read|syntax|type";
    /// 1.1: map keys are written literally, a computed key is an error
    map_computed_key_is_an_error: r#"{(str "a") 1}"# => "read|syntax|type";
    /// 1.1: unquote has no meaning outside a quasiquote
    unquote_outside_quasiquote_is_an_error: "(define x 1) ,x" => "*";
}

// ------------------------------------------------------------------ 1.1 comments

val! {
    /// 1.1: a semicolon starts a comment to the end of the line
    comment_runs_to_the_end_of_the_line: "1 ; comment\n2" => "2";
    /// 1.1: a comment may be the last thing in the text, without a line break
    comment_at_the_very_end_is_ignored: "7 ; trailing" => "7";
    /// 1.1: a comment may sit inside a list
    comment_inside_a_list_is_ignored: "(+ 1 ; one\n   2)" => "3";
    /// 1.1: a comment may hold brackets and quotes
    comment_may_hold_brackets_and_quotes: "1 ; ( [ { \" ' \n2" => "2";
    /// 1.1: #| ... |# is a block comment
    block_comment_is_ignored: "#| hi |# 5" => "5";
    /// 1.1: a block comment may span lines
    block_comment_spans_lines: "#| line1\nline2 |#\n6" => "6";
    /// 1.1: a block comment may sit inside a list
    block_comment_inside_a_list_is_ignored: "(+ 1 #| two |# 2)" => "3";
    /// 1.1: a block comment does not nest: the first |# ends it
    block_comment_does_not_nest: "#| a #| b |# 7" => "7";
    /// 1.1: a block comment may hold semicolons, quotes and brackets
    block_comment_may_hold_anything: "#| ; \" ( ] |# 8" => "8";
}

bad! {
    /// 1.1: an unclosed block comment is an error
    block_comment_unclosed_is_an_error: "1 #| abc" => "read";
}

// ------------------------------------------------------------------ 1.1 bad input and the position of errors

bad! {
    /// 1.1: a list that is never closed is a read error
    unclosed_list_is_a_read_error: "(+ 1 2" => "read";
    /// 1.1: a closing bracket with nothing open is a read error
    stray_closing_paren_is_a_read_error: "(+ 1 2))" => "read";
    /// 1.1: a vector closed with the wrong bracket is a read error
    vector_closed_with_paren_is_a_read_error: "[1 2)" => "read";
    /// 1.1: a list closed with the wrong bracket is a read error
    list_closed_with_square_bracket_is_a_read_error: "(1 2]" => "read";
    /// 1.1: an unclosed vector is a read error
    unclosed_vector_is_a_read_error: "[1 2" => "read";
    /// 1.1: an unclosed map is a read error
    unclosed_map_is_a_read_error: "{:a 1" => "read";
    /// 1.1: a quote mark with nothing after it is a read error
    quote_mark_at_end_of_text_is_a_read_error: "'" => "read";
}

/// 1.1: an error names line 1, column 1 for a form at the very start
#[test]
fn error_position_of_a_form_at_the_start() {
    is_at("(car 5)", 1, 1);
}

/// 1.1: an error names the line and column where the failing form starts
#[test]
fn error_position_of_an_indented_form_on_line_three() {
    is_at("\n\n  (car 5)", 3, 3);
}

/// 1.1: an unknown name is reported where the name is
#[test]
fn error_position_of_an_unknown_name() {
    is_at("\n\n   nosuchname", 3, 4);
}

/// 1.1: the second form on a line is reported at its own column
#[test]
fn error_position_of_the_second_form_on_a_line() {
    is_at("(+ 1 2) (car 5)", 1, 9);
}

/// 1.1: the form that failed is the inner one, on its own line
#[test]
fn error_position_of_an_inner_form() {
    is_at("(begin\n  (car 5))", 2, 3);
}

/// 1.1: an unclosed list is reported where the list starts
#[test]
fn error_position_of_an_unclosed_list() {
    is_at("\n (1 2", 2, 2);
}

/// 1.1: an unclosed string is reported where the string starts
#[test]
fn error_position_of_an_unclosed_string() {
    is_at("\n\n \"abc", 3, 2);
}

/// 1.1: a stray closing bracket is reported where it is
#[test]
fn error_position_of_a_stray_closing_paren() {
    is_at("1\n  )", 2, 3);
}

/// 1.1: a mistake inside a string is reported at the character itself (here the escape), not at the quote
#[test]
fn error_position_of_a_string_with_a_bad_escape() {
    is_at("\n  \"a\\qb\"", 2, 5);
}

/// 1.1: an unclosed block comment is reported where it starts
#[test]
fn error_position_of_an_unclosed_block_comment() {
    is_at("1\n  #| abc", 2, 3);
}

/// 1.1: a block comment that spans lines does not upset the line count
#[test]
fn error_position_after_a_block_comment() {
    is_at("#| a\nb |# (car 5)", 2, 6);
}

/// 1.1: an (error ...) form is reported where it starts
#[test]
fn error_position_of_a_user_error() {
    is_at("1\n2\n   (error \"x\")", 3, 4);
}

/// 1.1: CRLF line endings count as one line break each
#[test]
fn error_position_with_crlf_line_endings() {
    is_at("1\r\n2\r\n(car 5)", 3, 1);
}

/// 1.1: a column after CRLF line endings starts again at 1
#[test]
fn error_column_with_crlf_line_endings() {
    is_at("(define a 1)\r\n   (car 5)\r\n", 2, 4);
}

val! {
    /// 1.1: forms separated by CRLF read like forms separated by LF
    crlf_between_forms_reads: "(define a 1)\r\n(define b 2)\r\n(+ a b)\r\n" => "3";
    /// 1.1: a line comment ends at a CRLF line break
    crlf_ends_a_line_comment: "1 ; note\r\n2" => "2";
    /// 1.1: CRLF inside a list is whitespace
    crlf_inside_a_list_is_whitespace: "(+ 1\r\n   2)" => "3";
    /// 1.1: CRLF inside a block comment is skipped
    crlf_inside_a_block_comment_is_skipped: "#| a\r\nb |#\r\n9" => "9";
    /// 1.1: tabs are whitespace
    tab_is_whitespace: "(+\t1\t2)" => "3";
    /// API: eval_str evaluates every form and returns the last value
    text_with_several_forms_gives_the_last_value: "1 2 3" => "3";
}

/// 1.1: a file with two thousand forms is read and evaluated to the end
#[test]
fn file_with_two_thousand_forms_evaluates_them_all() {
    let mut src = String::new();
    for i in 0..2000 {
        src.push_str(&format!("(define v{} {}) ; number {}\n", i, i, i));
    }
    src.push_str("(+ v0 v1 v1999)");
    is(&src, "2000");
}

/// 1.1: an error far down a long file names its own line
#[test]
fn file_with_many_forms_reports_the_line_of_the_failing_one() {
    let mut src = String::new();
    for i in 0..500 {
        src.push_str(&format!("(define v{} {})\r\n", i, i));
    }
    src.push_str("(car 5)\r\n(define after 1)\r\n");
    is_at(&src, 501, 1);
}

/// Intro + API: definitions persist between runs of one interpreter
#[test]
fn definitions_persist_between_eval_str_calls() {
    let mut it = Interp::bare();
    assert!(it.eval_str("(define kept 41)").is_ok(), "FAIL[{}] define failed", me());
    let v = it.eval_str("(+ kept 1)").map(|v| format!("{}", v)).unwrap_or_else(|e| show(&e));
    assert_eq!(v, "42", "FAIL[{}] value | (+ kept 1) in a second eval_str", me());
}

// ------------------------------------------------------------------ 1.2 evaluation

val! {
    /// 1.2: a number evaluates to itself
    number_evaluates_to_itself: "17" => "17";
    /// 1.2: a string evaluates to itself
    string_evaluates_to_itself: r#""s""# => r#""s""#;
    /// 1.2: the empty list evaluates to itself, without a quote
    empty_list_evaluates_to_itself: "()" => "()";
    /// 1.2: nil evaluates to itself
    nil_evaluates_to_itself: "(list nil #t #f)" => "(nil #t #f)";
    /// 1.2: a symbol is looked up locally first
    symbol_finds_the_local_before_the_global: "(define x 1) (let ((x 2)) x)" => "2";
    /// 1.2: a symbol falls back to the global when there is no local
    symbol_finds_the_global_when_no_local: "(define x 1) (let ((y 2)) x)" => "1";
    /// 1.2: [ ] builds a new vector from its evaluated parts
    vector_is_built_from_evaluated_parts: "(define a 1) [a (+ a 1)]" => "[1 2]";
    /// 1.2: { } builds a new map from its evaluated parts
    map_is_built_from_evaluated_parts: "(define a 1) {:x a :y (+ a 1)}" => "{:x 1 :y 2}";
    /// 1.2: a special form comes first: `if` does not evaluate the branch it skips
    special_form_is_not_an_ordinary_call: "(if #t 1 (car 5))" => "1";
    /// 1.2: a macro call is expanded, then evaluated
    macro_call_is_expanded_and_evaluated: "(defmacro twice (x) `(* 2 ,x)) (twice 4)" => "8";
    /// 1.2: a list whose head is a function value is a function call
    function_call_with_lambda_head: "((lambda (x) (* x 2)) 4)" => "8";
    /// 1.2: the head of a call may be any form that gives a function
    function_call_with_computed_head: "((if #t + -) 5 3)" => "8";
    /// 1.2: arguments are evaluated left to right
    arguments_are_evaluated_left_to_right: "(define seen '()) (defun note (x) (set! seen (cons x seen)) x) (list (note 1) (note 2) (note 3)) seen" => "(3 2 1)";
    /// 1.2: the parts of a vector literal are evaluated left to right
    vector_parts_are_evaluated_left_to_right: "(define seen '()) (defun note (x) (set! seen (cons x seen)) x) [(note 1) (note 2) (note 3)] seen" => "(3 2 1)";
    /// 1.2: a dotted symbol that has a value is an ordinary call, not an engine call
    dotted_name_with_a_value_is_an_ordinary_call: "(define my.double (lambda (x) (* x 2))) (my.double 4)" => "8";
    /// 1.2: a function defined under a dotted name is called like any other
    defun_under_a_dotted_name_is_callable: "(defun hand.grip (x) (+ x 1)) (hand.grip 1)" => "2";
}

bad! {
    /// 1.2: an unknown name is an error
    unknown_name_is_an_unbound_error: "nosuchname" => "unbound";
    /// 1.2: the error for an unknown name suggests the closest known name (a user variable)
    unknown_name_suggests_the_closest_user_name: "(define rotation-speed 5) (+ rotation-sped 1)" => "unbound" ["rotation-speed"];
    /// 1.2: the error for an unknown name suggests the closest known name (a built-in)
    unknown_name_suggests_the_closest_builtin: r#"(string-lenth "abc")"# => "unbound" ["string-length"];
    /// 1.2: an unknown name in head position is also an unbound error
    unknown_function_name_is_an_unbound_error: "(nosuchfunction 1 2)" => "unbound";
    /// 1.2: a list whose head is a number is not a call
    calling_a_number_is_a_type_error: "(5 1)" => "type";
    /// 1.2: a list whose head is a string is not a call
    calling_a_string_is_a_type_error: r#"("f" 1)"# => "type";
    /// 1.2: a dotted head without a value is an engine call, which a bare interpreter cannot make
    engine_call_in_a_bare_interpreter_is_an_error: r#"(rig.describe :rig "mannequin")"# => "no-server|unbound|unsupported|engine";
}

// ------------------------------------------------------------------ hostile reader inputs

/// 1.1 hostile: every way of leaving a bracket open or closing the wrong one is a clean read error
#[test]
fn hostile_unbalanced_brackets_are_clean_read_errors() {
    all_clean(
        &strs(&[
            "(", ")", "[", "]", "{", "}", "(]", "[)", "{)", "(}", "[}", "{]", "(1 2", "(1 (2 (3", "1 2)", "(1 2))",
            "[1 2", "{:a 1", "'(", "`(", "(()", "())", "([)]", "{:a [1 2}", "(define x", "(let ((a 1)) a", "\"", "#|",
        ]),
        "read",
    );
}

/// 1.1 hostile: a bracket or quote added or removed at every position of a form gives a value or a clean error
#[test]
fn hostile_bracket_added_or_removed_at_every_position_is_clean() {
    let base: Vec<char> = r#"(let ((a [1 2 {:k (list 3 "s")}])) (-> a 2 k))"#.chars().collect();
    let mut srcs = Vec::new();
    for i in 0..=base.len() {
        for extra in ["(", ")", "[", "]", "{", "}", "\"", "'", "`", ",", ",@", "#", ".", ";", "#|", "\\"] {
            let mut s: String = base[..i].iter().collect();
            s.push_str(extra);
            s.extend(base[i..].iter());
            srcs.push(s);
        }
        if i < base.len() {
            let mut s: String = base[..i].iter().collect();
            s.extend(base[i + 1..].iter());
            srcs.push(s);
        }
    }
    all_clean(&srcs, "");
}

/// 1.1 hostile: odd tokens give a value or a clean error with line and column
#[test]
fn hostile_odd_tokens_are_clean() {
    all_clean(
        &strs(&[
            "#", "#\\", "#x", "#b", "#xzz", "#b102", "#q", ":", ".", "(. 1)", "'(a . )", "'( . a)", "'(a . b c)",
            "'(a . b . c)", "|#", "1e", "1e+", "--1", "+-1", "1.2.3", "0x10", "1/2", "#t5", "#\\space", "'#(1 2)",
            "#;", "\\", "@", "~", "^", "'|a b|", "\u{feff}(+ 1 2)", "", "   \n\t ", "; only a comment",
            "#| only |#", "\0", "(+ 1 2)\0", "'a'b", "'()()", "#\\\\", "#\\\\q", ",@", "`,", "'", "`", ",",
            "(quote)", "(quote 1 2)", "'(1 . 2 . 3)", "#x-1f", "-#x1f", "#xFF", "#B101", "1E3", "+.5", "-.5", "1.e3",
            "{:a}", "{:a 1 :a}", "[1 . 2]", "{:a . 1}", ":a:b", "::a", "#t#f", "nil.", "'nil", "'#t", "(#t)",
        ]),
        "",
    );
}

/// 1.1 hostile: integers far past 64 bits are errors in every base, with either sign
#[test]
fn hostile_huge_integers_in_every_base_are_errors() {
    let d = "9".repeat(100);
    let h = "f".repeat(100);
    let b = "1".repeat(300);
    all_clean(
        &[
            d.clone(),
            format!("-{}", d),
            format!("+{}", d),
            format!("#x{}", h),
            format!("#b{}", b),
            format!("(+ 1 {})", d),
            format!("'({} 2)", d),
            format!("[{}]", d),
        ],
        "read|value",
    );
}

/// 1.1 + 1.11: a float literal past the 64-bit range must not become an infinity that prints without a dot
#[test]
fn hostile_float_literal_past_the_range_is_not_infinity() {
    for src in ["1e999", "-1e999", &format!("1{}.0", "0".repeat(400))] {
        if let Ok(v) = eval_once(src) {
            let low = v.to_lowercase();
            if low.contains("inf") || low.contains("nan") {
                panic!("FAIL[{}] value | {} | got {} | want an error or a finite float", me(), one(src), v);
            }
        }
    }
}

/// 1.14: text may nest 200 deep; 5000 nested parentheses are a read error that says so, 200 are read back
#[test]
fn hostile_5000_nested_parens_are_refused_and_200_are_read() {
    let text = format!("{}{}", "(".repeat(5000), ")".repeat(5000));
    let e = err(&format!("'{}", text));
    assert_eq!(e.kind_word(), "read");
    assert!(e.message.contains("nested deeper than 200"), "{}", e.message);
    let text = format!("{}{}", "(".repeat(200), ")".repeat(200));
    assert_eq!(ok(&format!("'{}", text)), text);
}

/// 1.1 hostile: 5000 nested parentheses evaluated as code give a value or a clean error
#[test]
fn hostile_5000_nested_parens_evaluated_is_clean() {
    all_clean(&[format!("{}{}", "(".repeat(5000), ")".repeat(5000))], "");
}

/// 1.1 hostile: 100000 opening parentheses that are never closed are a clean read error
#[test]
fn hostile_100000_unclosed_parens_is_a_read_error() {
    all_clean(&["(".repeat(100_000)], "read");
}

/// 1.1 hostile: a quoted list nested 100000 deep is read (and dropped) without a crash
#[test]
fn hostile_100000_nested_quoted_list_is_clean() {
    all_clean(&[format!("(length '{}{})", "(".repeat(100_000), ")".repeat(100_000))], "");
}

/// 1.1 hostile: a vector literal nested 100000 deep gives a value or a clean error
#[test]
fn hostile_100000_nested_vectors_is_clean() {
    all_clean(&[format!("(length {}{})", "[".repeat(100_000), "]".repeat(100_000))], "");
}

/// 1.1 hostile: 100000 quote marks in a row give a value or a clean error
#[test]
fn hostile_100000_quote_marks_is_clean() {
    all_clean(&[format!("(length '{}x)", "'".repeat(100_000))], "");
}

/// 1.1 hostile: an arithmetic form nested 100000 deep gives a value or a clean error
#[test]
fn hostile_100000_nested_additions_is_clean() {
    all_clean(&[format!("{}0{}", "(+ 1 ".repeat(100_000), ")".repeat(100_000))], "");
}

/// 1.1 hostile: a symbol of one megabyte reads
#[test]
fn hostile_one_megabyte_symbol_reads() {
    let src = format!("(string-length (symbol->string '{}))", "a".repeat(1_000_000));
    is(&src, "1000000");
}

/// 1.1 hostile: a string literal of one megabyte reads
#[test]
fn hostile_one_megabyte_string_literal_reads() {
    let src = format!("(string-length \"{}\")", "b".repeat(1_000_000));
    is(&src, "1000000");
}

/// 1.1 hostile: a comment of one megabyte is skipped
#[test]
fn hostile_one_megabyte_comment_is_skipped() {
    let src = format!("; {}\n#| {} |#\n5", "c".repeat(1_000_000), "d".repeat(1_000_000));
    is(&src, "5");
}
