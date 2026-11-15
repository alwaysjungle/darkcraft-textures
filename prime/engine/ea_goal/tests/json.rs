//! The strict JSON module: what it reads, what it refuses and where, what it writes, and how it compares.

use ea_goal::json::{Json, JsonError, MAX_DEPTH};

/// Parses text that must be valid.
fn parse(text: &str) -> Json {
    match Json::parse(text) {
        Ok(value) => value,
        Err(error) => panic!("{text:?} should parse, got: {error}"),
    }
}

/// Parses text that must be refused and returns the error.
fn refuse(text: &str) -> JsonError {
    match Json::parse(text) {
        Ok(value) => panic!("{text:?} should be refused, but it parsed to {value}"),
        Err(error) => error,
    }
}

/// Checks that `text` is refused at this line, column and byte offset, with a message that holds `needle`.
fn refused_at(text: &str, line: usize, col: usize, offset: usize, needle: &str) {
    let error = refuse(text);
    assert_eq!((error.line, error.col, error.offset), (line, col, offset), "{text:?}: {error}");
    assert!(error.message.contains(needle), "{text:?}: the message {:?} should mention {needle:?}", error.message);
}

/// A string value.
fn s(text: &str) -> Json {
    Json::Str(text.to_string())
}

/// `levels` arrays inside one another around `core`, built in a loop.
fn nest(levels: usize, core: Json) -> Json {
    let mut value = core;
    for _ in 0..levels {
        value = Json::Arr(vec![value]);
    }
    value
}

// ---- reading: values -------------------------------------------------------------------------

/// Each scalar spelling becomes its own variant.
#[test]
fn scalars_parse_to_their_variants() {
    assert_eq!(parse("null"), Json::Null);
    assert_eq!(parse("true"), Json::Bool(true));
    assert_eq!(parse("false"), Json::Bool(false));
    assert_eq!(parse("0"), Json::Int(0));
    assert_eq!(parse("-0"), Json::Int(0));
    assert_eq!(parse("42"), Json::Int(42));
    assert_eq!(parse("-7"), Json::Int(-7));
    assert_eq!(parse("1.5"), Json::Float(1.5));
    assert_eq!(parse("\"x\""), s("x"));
    assert_eq!(parse("\"\""), s(""));
    assert_eq!(parse("[]"), Json::Arr(vec![]));
    assert_eq!(parse("{}"), Json::Obj(vec![]));
}

/// A number without a point or exponent that fits i64 is an Int; anything else is a Float.
#[test]
fn whole_numbers_that_fit_i64_are_ints_and_every_other_number_is_a_float() {
    assert_eq!(parse("9223372036854775807"), Json::Int(i64::MAX));
    assert_eq!(parse("-9223372036854775808"), Json::Int(i64::MIN));
    assert_eq!(parse("9223372036854775808"), Json::Float(9223372036854775808.0));
    assert_eq!(parse("-9223372036854775809"), Json::Float(-9223372036854775809.0));
    assert_eq!(parse("123456789012345678901234567890"), Json::Float(1.2345678901234568e29));
    assert_eq!(parse("1.0"), Json::Float(1.0));
    assert_eq!(parse("1e2"), Json::Float(100.0));
    assert_eq!(parse("1E2"), Json::Float(100.0));
    assert_eq!(parse("1e+2"), Json::Float(100.0));
    assert_eq!(parse("25e-1"), Json::Float(2.5));
    assert_eq!(parse("-1.25E-2"), Json::Float(-0.0125));
    assert_eq!(parse("0.0"), Json::Float(0.0));
    assert_eq!(parse("0e0"), Json::Float(0.0));
    assert!(matches!(parse("10"), Json::Int(10)));
    assert!(matches!(parse("10.0"), Json::Float(_)));
}

/// The ends of the f64 range read back exactly; a number below the smallest float becomes zero.
#[test]
fn the_largest_and_smallest_floats_survive() {
    assert_eq!(parse("1e308"), Json::Float(1e308));
    assert_eq!(parse("1.7976931348623157e308"), Json::Float(f64::MAX));
    assert_eq!(parse("-1.7976931348623157e308"), Json::Float(f64::MIN));
    assert_eq!(parse("5e-324").as_f64().map(f64::to_bits), Some(1));
    assert_eq!(parse("2.2250738585072014e-308"), Json::Float(f64::MIN_POSITIVE));
    assert_eq!(parse("1e-400"), Json::Float(0.0));
    assert_eq!(parse("-0.0").as_f64().map(f64::to_bits), Some((-0.0f64).to_bits()));
}

/// A number no f64 can hold is an error, not an infinity.
#[test]
fn a_number_too_large_for_a_float_is_refused() {
    refused_at("1e999", 1, 1, 0, "too large");
    refused_at("[-1e400]", 1, 2, 1, "too large");
    assert!(refuse(&"9".repeat(400)).message.contains("too large"));
}

/// Object keys stay in the order they were written.
#[test]
fn objects_keep_the_written_key_order() {
    let text = r#"{"zebra":1,"apple":2,"mango":{"b":1,"a":2}}"#;
    let value = parse(text);
    let keys: Vec<&str> = value.as_obj().expect("an object").iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, ["zebra", "apple", "mango"]);
    assert_eq!(value.write(), text);
}

/// A key written twice stays where it first stood and holds the value written last.
#[test]
fn a_duplicate_key_keeps_its_first_position_and_takes_the_last_value() {
    let expected = Json::Obj(vec![("a".to_string(), Json::Int(3)), ("b".to_string(), Json::Int(2))]);
    assert_eq!(parse(r#"{"a":1,"b":2,"a":3}"#), expected);
    assert_eq!(parse(r#"{"a":1,"a":2,"a":[3]}"#).write(), r#"{"a":[3]}"#);
    // A large object is read through the key index; the rule is the same.
    let mut text = String::from("{");
    for n in 0..100 {
        text.push_str(&format!("\"k{n}\":{n},"));
    }
    text.push_str("\"k5\":\"five\",\"k99\":\"last\",\"k100\":100}");
    let value = parse(&text);
    let entries = value.as_obj().expect("an object");
    assert_eq!(entries.len(), 101);
    assert_eq!(entries[4], ("k4".to_string(), Json::Int(4)));
    assert_eq!(entries[5], ("k5".to_string(), s("five")));
    assert_eq!(entries[99], ("k99".to_string(), s("last")));
    assert_eq!(entries[100], ("k100".to_string(), Json::Int(100)));
}

/// Space, tab, LF and CR are skipped between all tokens.
#[test]
fn whitespace_is_accepted_wherever_json_allows_it() {
    let value = parse(" \t\r\n{ \"a\" \t:\r\n[ 1 ,\n 2 ] ,\r\n \"b\" : { } , \"c\":[ ]\r\n}\r\n ");
    assert_eq!(value.write(), r#"{"a":[1,2],"b":{},"c":[]}"#);
}

/// The engine's asset files use CRLF: they parse, and an error in one names the right line and column.
#[test]
fn a_crlf_file_parses_and_its_errors_carry_the_right_line_and_column() {
    let good = "{\r\n  \"name\": \"clip\",\r\n  \"frames\": [\r\n    1,\r\n    2\r\n  ]\r\n}\r\n";
    assert_eq!(parse(good).write(), r#"{"name":"clip","frames":[1,2]}"#);
    refused_at("{\r\n  \"a\": 1,\r\n  \"b\": ?\r\n}", 3, 8, 21, "expected a value");
}

/// A UTF-8 byte order mark before the value is skipped.
#[test]
fn a_utf8_byte_order_mark_at_the_start_is_accepted() {
    assert_eq!(parse("\u{feff}{\"a\":1}").write(), r#"{"a":1}"#);
    assert_eq!(parse("\u{feff} \r\n 7"), Json::Int(7));
}

/// The mark is three bytes of offset and no column.
#[test]
fn a_byte_order_mark_counts_as_bytes_but_not_as_a_column() {
    refused_at("\u{feff}[1,]", 1, 4, 6, "trailing comma");
    refused_at("\u{feff}\n[1,]", 2, 4, 7, "trailing comma");
}

/// The mark is only accepted once, at the very start.
#[test]
fn a_byte_order_mark_anywhere_else_is_refused() {
    refused_at("[\u{feff}1]", 1, 2, 1, "U+FEFF");
    assert!(Json::parse("\u{feff}\u{feff}1").is_err());
    assert!(Json::parse("\u{feff}").is_err());
}

// ---- reading: strings ------------------------------------------------------------------------

/// All eight short escapes and \u decode to their characters.
#[test]
fn every_escape_decodes() {
    assert_eq!(parse(r#""\" \\ \/ \b \f \n \r \t""#), s("\" \\ / \u{8} \u{c} \n \r \t"));
    assert_eq!(parse(r#""\u0041\u00e9\u20AC\u0000""#), s("A\u{e9}\u{20ac}\u{0}"));
}

/// A high and a low surrogate escape together are one character beyond U+FFFF.
#[test]
fn a_surrogate_pair_decodes_to_one_character() {
    assert_eq!(parse(r#""\ud83d\ude00""#), s("\u{1F600}"));
    assert_eq!(parse(r#""\uD83D\uDE00 ok \uD834\uDD1E""#), s("\u{1F600} ok \u{1D11E}"));
}

/// Text outside ASCII needs no escapes.
#[test]
fn raw_non_ascii_text_is_kept_as_it_is() {
    let text = "h\u{e9}llo \u{4e16}\u{754c} \u{1F600} \u{7f}";
    assert_eq!(parse(&format!("\"{text}\"")), s(text));
}

/// Half a surrogate pair is not a character.
#[test]
fn a_lone_surrogate_is_refused() {
    refused_at(r#""\ud800""#, 1, 2, 1, "lone high surrogate");
    refused_at(r#""\ud800x""#, 1, 2, 1, "lone high surrogate");
    refused_at(r#""\ud800\u0041""#, 1, 2, 1, "lone high surrogate");
    refused_at(r#""\ud800\ud800""#, 1, 2, 1, "lone high surrogate");
    refused_at(r#""\udc00""#, 1, 2, 1, "lone low surrogate");
    refused_at(r#""ab\ude00\ud83d""#, 1, 4, 3, "lone low surrogate");
}

/// Only the escapes of the RFC exist, and \u takes exactly four hex digits.
#[test]
fn bad_escapes_are_refused() {
    refused_at(r#""\x41""#, 1, 2, 1, "unknown escape \\x");
    refused_at(r#""\a""#, 1, 2, 1, "unknown escape");
    refused_at(r#""\'""#, 1, 2, 1, "unknown escape");
    refused_at(r#""\U0041""#, 1, 2, 1, "unknown escape");
    refused_at(r#""\u12""#, 1, 2, 1, "four hex digits");
    refused_at(r#""\u12G4""#, 1, 2, 1, "four hex digits");
    refused_at(r#""\u+123""#, 1, 2, 1, "four hex digits");
}

/// A missing closing quote is reported where the string began.
#[test]
fn a_string_that_is_never_closed_is_refused_at_its_opening_quote() {
    refused_at("\"abc", 1, 1, 0, "never closed");
    refused_at("[1, \"abc\\\"", 1, 5, 4, "never closed");
    refused_at("\"abc\\", 1, 1, 0, "never closed");
}

/// Characters below 0x20 must be escaped, and the message says how.
#[test]
fn raw_control_characters_inside_a_string_are_refused() {
    refused_at("\"a\nb\"", 1, 3, 2, "\\n");
    refused_at("\"a\tb\"", 1, 3, 2, "\\t");
    refused_at("\"a\rb\"", 1, 3, 2, "\\r");
    refused_at("\"\u{1}\"", 1, 2, 1, "\\u0001");
    refused_at("\"\u{1f}\"", 1, 2, 1, "\\u001f");
    refused_at("\"\u{0}\"", 1, 2, 1, "\\u0000");
}

// ---- reading: what is refused ----------------------------------------------------------------

/// Leading zeros, a leading plus or point, a bare point or exponent, and anything glued to a number.
#[test]
fn numbers_outside_the_json_grammar_are_refused() {
    refused_at("01", 1, 1, 0, "leading zeros");
    refused_at("-01", 1, 2, 1, "leading zeros");
    refused_at("00", 1, 1, 0, "leading zeros");
    refused_at("[1, 007]", 1, 5, 4, "leading zeros");
    refused_at("+1", 1, 1, 0, "cannot start with +");
    refused_at(".5", 1, 1, 0, "decimal point");
    refused_at("-.5", 1, 2, 1, "digit after -");
    refused_at("1.", 1, 3, 2, "after the decimal point");
    refused_at("1.e3", 1, 3, 2, "after the decimal point");
    refused_at("1e", 1, 3, 2, "exponent");
    refused_at("1e+", 1, 4, 3, "exponent");
    refused_at("1E-", 1, 4, 3, "exponent");
    refused_at("--1", 1, 2, 1, "digit after -");
    refused_at("-", 1, 2, 1, "digit after -");
    refused_at("0x10", 1, 2, 1, "right after the number");
    refused_at("1_000", 1, 2, 1, "right after the number");
    refused_at("1.5.2", 1, 4, 3, "right after the number");
    refused_at("12abc", 1, 3, 2, "right after the number");
    refused_at("1e5e5", 1, 4, 3, "right after the number");
}

/// JSON has no spelling for a number that is not finite.
#[test]
fn nan_and_infinity_are_refused() {
    for text in ["NaN", "nan", "Infinity", "infinity", "inf", "-Infinity", "-inf", "-NaN"] {
        let error = refuse(text);
        assert!(error.message.contains("numbers must be finite"), "{text}: {error}");
        assert_eq!((error.line, error.col, error.offset), (1, 1, 0), "{text}: {error}");
    }
    refused_at("[1, NaN]", 1, 5, 4, "numbers must be finite");
}

/// A comma needs a value on both sides.
#[test]
fn trailing_and_stray_commas_are_refused() {
    refused_at("[1,]", 1, 4, 3, "trailing comma");
    refused_at("[1, 2 , ]", 1, 9, 8, "trailing comma");
    refused_at("{\"a\":1,}", 1, 8, 7, "trailing comma");
    refused_at("[,]", 1, 2, 1, "unexpected ,");
    refused_at("[1,,2]", 1, 4, 3, "unexpected ,");
    refused_at("{,}", 1, 2, 1, "string key");
    refused_at(",", 1, 1, 0, "unexpected ,");
}

/// Strings and keys take double quotes only, and there are no comments.
#[test]
fn single_quotes_and_comments_are_refused() {
    refused_at("'a'", 1, 1, 0, "double quotes");
    refused_at("{'a':1}", 1, 2, 1, "double quotes");
    refused_at("[\"a\", 'b']", 1, 7, 6, "double quotes");
    refused_at("// note\n1", 1, 1, 0, "comments");
    refused_at("[1, /* two */ 2]", 1, 5, 4, "comments");
    refused_at("1 // note", 1, 3, 2, "after the end of the JSON value");
    refused_at("{\"a\":1} /* x */", 1, 9, 8, "after the end of the JSON value");
    refused_at("# note\n1", 1, 1, 0, "expected a value");
}

/// One text holds one value.
#[test]
fn text_after_the_value_is_refused() {
    refused_at("1 2", 1, 3, 2, "after the end of the JSON value");
    refused_at("{} {}", 1, 4, 3, "after the end of the JSON value");
    refused_at("[]\n]", 2, 1, 3, "after the end of the JSON value");
    refused_at("null,", 1, 5, 4, "after the end of the JSON value");
    refused_at("\"a\" \"b\"", 1, 5, 4, "after the end of the JSON value");
}

/// Nothing, or only whitespace, is not a value.
#[test]
fn empty_input_is_refused() {
    refused_at("", 1, 1, 0, "empty");
    refused_at("   ", 1, 4, 3, "empty");
    refused_at(" \r\n\t", 2, 2, 4, "empty");
}

/// The only bare words are true, false and null, in lower case.
#[test]
fn bare_words_other_than_true_false_and_null_are_refused() {
    refused_at("True", 1, 1, 0, "lower case: true");
    refused_at("FALSE", 1, 1, 0, "lower case: false");
    refused_at("Null", 1, 1, 0, "lower case: null");
    refused_at("nil", 1, 1, 0, "unknown word nil");
    refused_at("undefined", 1, 1, 0, "unknown word undefined");
    refused_at("nullx", 1, 1, 0, "unknown word nullx");
    refused_at("truefalse", 1, 1, 0, "unknown word");
    refused_at("{\"a\": yes}", 1, 7, 6, "unknown word yes");
    refused_at("{a: 1}", 1, 2, 1, "string key");
}

/// A missing colon, comma, bracket or value is named in the message.
#[test]
fn broken_structure_is_refused_with_a_message_that_says_what_was_expected() {
    refused_at("{\"a\" 1}", 1, 6, 5, "expected : after an object key");
    refused_at("{\"a\":}", 1, 6, 5, "expected a value");
    refused_at("{\"a\":1 \"b\":2}", 1, 8, 7, "expected , or } after an object value");
    refused_at("[1 2]", 1, 4, 3, "expected , or ] after an array element");
    refused_at("[1}", 1, 3, 2, "expected , or ] after an array element");
    refused_at("{\"a\":1]", 1, 7, 6, "expected , or } after an object value");
    refused_at("{", 1, 2, 1, "expected a string key");
    refused_at("[", 1, 2, 1, "input ends");
    refused_at("[1", 1, 3, 2, "input ends inside an array");
    refused_at("[1,", 1, 4, 3, "input ends");
    refused_at("{\"a\"", 1, 5, 4, "expected : after an object key");
    refused_at("{\"a\":", 1, 6, 5, "input ends");
    refused_at("{\"a\":1", 1, 7, 6, "input ends inside an object");
    refused_at("{\"a\":1,", 1, 8, 7, "expected a string key");
    refused_at("{1:2}", 1, 2, 1, "string key");
    refused_at("]", 1, 1, 0, "expected a value");
    refused_at("}", 1, 1, 0, "expected a value");
    refused_at(":", 1, 1, 0, "expected a value");
}

/// Lines are counted at LF, columns in characters rather than bytes, offsets in bytes.
#[test]
fn an_error_reports_the_line_and_counts_columns_in_characters() {
    refused_at("{\n  \"a\": 1,\n  \"b\": tru\n}", 3, 8, 19, "unknown word tru");
    refused_at("[\"h\u{e9}\u{e9}\", x]", 1, 9, 10, "unknown word x");
    refused_at("[\"\u{1F600}\",\n \"\u{4e16}\u{754c}\" oops]", 2, 7, 19, "expected , or ]");
}

/// The error prints as its position followed by its message, and is a std error.
#[test]
fn an_error_displays_its_line_column_and_message() {
    let error = refuse("[1,]");
    assert_eq!(error.to_string(), format!("line 1 col 4: {}", error.message));
    let boxed: Box<dyn std::error::Error> = Box::new(error);
    assert!(boxed.to_string().starts_with("line 1 col 4: "));
}

// ---- reading: depth and size -----------------------------------------------------------------

/// The depth limit is exact, for arrays and for objects.
#[test]
fn nesting_512_deep_parses_and_one_level_more_is_an_error() {
    assert_eq!(MAX_DEPTH, 512);
    let arrays = format!("{}{}", "[".repeat(512), "]".repeat(512));
    assert_eq!(parse(&arrays).write(), arrays);
    let too_deep = format!("{}{}", "[".repeat(513), "]".repeat(513));
    let error = Json::parse(&too_deep).expect_err("513 arrays");
    assert_eq!((error.line, error.col, error.offset), (1, 513, 512));
    assert!(error.message.contains("512"), "{error}");
    let objects = format!("{}1{}", "{\"k\":".repeat(512), "}".repeat(512));
    assert_eq!(parse(&objects).write(), objects);
    let too_deep = format!("{}1{}", "{\"k\":".repeat(513), "}".repeat(513));
    assert!(Json::parse(&too_deep).expect_err("513 objects").message.contains("512"));
}

/// Hostile nesting ends in an ordinary error at the first bracket past the limit.
#[test]
fn a_hundred_thousand_open_brackets_are_an_error_and_not_a_stack_overflow() {
    let error = Json::parse(&"[".repeat(100_000)).expect_err("too deep");
    assert_eq!(error.offset, 512);
    assert!(error.message.contains("512"), "{error}");
    let error = Json::parse(&"{\"a\":".repeat(100_000)).expect_err("too deep");
    assert_eq!(error.offset, 512 * 5);
    assert!(Json::parse(&"[{\"a\":".repeat(50_000)).is_err());
}

/// A megabyte of text with escapes in it comes back unchanged.
#[test]
fn a_one_megabyte_string_round_trips() {
    let piece = "plain text, \"quoted\", back\\slash, tab\t, line\n, \u{e9}\u{4e16}\u{1F600}; ";
    let mut text = String::new();
    while text.len() < 1024 * 1024 {
        text.push_str(piece);
    }
    let written = Json::Str(text.clone()).write();
    assert!(written.len() > text.len());
    assert!(!written.contains('\n'));
    assert!(Json::parse(&written).is_ok_and(|back| back.as_str() == Some(text.as_str())));
    let plain = "x".repeat(1024 * 1024);
    assert!(Json::parse(&format!("\"{plain}\"")).is_ok_and(|back| back.as_str() == Some(plain.as_str())));
}

/// A long flat array of ints and floats comes back unchanged.
#[test]
fn an_array_of_200000_numbers_round_trips() {
    let items: Vec<Json> = (0..200_000i64)
        .map(|n| if n % 2 == 0 { Json::Int(n * 7 - 100_000) } else { Json::Float(n as f64 * 0.37 - 1234.5) })
        .collect();
    let value = Json::Arr(items);
    let written = value.write();
    let back = Json::parse(&written).expect("the array parses");
    assert_eq!(back.as_arr().map(<[Json]>::len), Some(200_000));
    assert!(back == value);
    assert!(back.same(&value));
    assert_eq!(back.first_difference(&value, false), None);
    assert!(back.write() == written);
}

// ---- writing ---------------------------------------------------------------------------------

/// The compact form is the wire form: no space anywhere.
#[test]
fn compact_output_has_no_spaces_at_all() {
    let value = Json::obj([("a", Json::Int(1)), ("b", Json::Arr(vec![Json::Int(1), Json::Float(2.5), s("x")])), ("c", Json::Null)]);
    assert_eq!(value.write(), r#"{"a":1,"b":[1,2.5,"x"],"c":null}"#);
    assert_eq!(value.to_string(), value.write());
    assert_eq!(format!("{value}"), r#"{"a":1,"b":[1,2.5,"x"],"c":null}"#);
}

/// Two-space indent, `"key": value`, one element per line, `[]` and `{}` for the empty ones.
#[test]
fn pretty_output_is_exact() {
    let value = parse(r#"{"name":"clip","frames":[1,2.5,{"t":0,"tags":[]}],"empty":{},"none":[],"ok":true,"nested":[[1,2],[]]}"#);
    let expected = concat!(
        "{\n",
        "  \"name\": \"clip\",\n",
        "  \"frames\": [\n",
        "    1,\n",
        "    2.5,\n",
        "    {\n",
        "      \"t\": 0,\n",
        "      \"tags\": []\n",
        "    }\n",
        "  ],\n",
        "  \"empty\": {},\n",
        "  \"none\": [],\n",
        "  \"ok\": true,\n",
        "  \"nested\": [\n",
        "    [\n",
        "      1,\n",
        "      2\n",
        "    ],\n",
        "    []\n",
        "  ]\n",
        "}"
    );
    assert_eq!(value.write_pretty(), expected);
    assert_eq!(Json::Arr(vec![]).write_pretty(), "[]");
    assert_eq!(Json::Obj(vec![]).write_pretty(), "{}");
    assert_eq!(Json::Int(7).write_pretty(), "7");
    assert_eq!(parse(&value.write_pretty()), value);
}

/// Quote, backslash and control characters are escaped; everything else is written raw.
#[test]
fn strings_are_escaped_on_the_way_out() {
    let value = s("q\" b\\ n\n r\r t\t b\u{8} f\u{c} nul\u{0} us\u{1f} del\u{7f} /slash \u{e9}\u{4e16}\u{1F600}\u{2028}");
    let expected = "\"q\\\" b\\\\ n\\n r\\r t\\t b\\b f\\f nul\\u0000 us\\u001f del\u{7f} /slash \u{e9}\u{4e16}\u{1F600}\u{2028}\"";
    assert_eq!(value.write(), expected);
    assert_eq!(parse(&value.write()), value);
    let object = Json::Obj(vec![("a\"b\n".to_string(), Json::Int(1))]);
    assert_eq!(object.write(), "{\"a\\\"b\\n\":1}");
    assert_eq!(parse(&object.write()), object);
}

/// Ints print as plain decimal, to both ends of the range.
#[test]
fn ints_are_written_in_decimal() {
    assert_eq!(Json::Int(0).write(), "0");
    assert_eq!(Json::Int(-12).write(), "-12");
    assert_eq!(Json::Int(i64::MAX).write(), "9223372036854775807");
    assert_eq!(Json::Int(i64::MIN).write(), "-9223372036854775808");
}

/// A float is written as the shortest text that reads back to the same bits, and still as a float.
#[test]
fn floats_are_written_shortest_and_read_back_as_the_same_float() {
    let cases: &[(f64, &str)] = &[
        (1.0, "1.0"),
        (0.1, "0.1"),
        (-2.5, "-2.5"),
        (100.0, "100.0"),
        (1e21, "1e21"),
        (1.5e-7, "1.5e-7"),
        (-0.0, "-0.0"),
        (0.0, "0.0"),
        (1e16, "1e16"),
        (1e15, "1000000000000000.0"),
        (0.0001, "0.0001"),
        (0.00001, "1e-5"),
        (0.30000000000000004, "0.30000000000000004"),
        (123456.789, "123456.789"),
        (f64::MAX, "1.7976931348623157e308"),
        (f64::MIN_POSITIVE, "2.2250738585072014e-308"),
        (5e-324, "5e-324"),
    ];
    for &(number, text) in cases {
        let written = Json::Float(number).write();
        assert_eq!(written, text);
        assert!(written.contains('.') || written.contains('e'), "{written} would read back as an integer");
        let back = parse(&written);
        assert!(matches!(back, Json::Float(_)), "{written} read back as {back:?}");
        assert_eq!(back.as_f64().map(f64::to_bits), Some(number.to_bits()), "{written}");
    }
}

/// JSON cannot say NaN or Infinity: they are written as null.
#[test]
fn floats_that_are_not_finite_are_written_as_null() {
    assert_eq!(Json::Float(f64::NAN).write(), "null");
    assert_eq!(Json::Arr(vec![Json::Float(f64::INFINITY), Json::Float(f64::NEG_INFINITY)]).write(), "[null,null]");
    assert_eq!(Json::obj([("x", Json::Float(f64::NAN))]).write_pretty(), "{\n  \"x\": null\n}");
}

/// Compact and pretty text both read back to the value they came from.
#[test]
fn writing_then_parsing_gives_the_same_value_back() {
    let text = r#"{"id":7,"ok":true,"none":null,"ratio":0.25,"big":1e300,"name":"h\u00e9llo \ud83d\ude00","list":[1,[2,[3,{"deep":[]}]],{}],"neg":-9223372036854775808}"#;
    let value = parse(text);
    assert_eq!(parse(&value.write()), value);
    assert_eq!(parse(&value.write_pretty()), value);
    assert_eq!(parse(&value.write()).write(), value.write());
    assert_eq!(value.clone(), value);
}

// ---- readers and builders --------------------------------------------------------------------

/// Each reader gives the inside of its own kind and None for every other kind.
#[test]
fn the_readers_return_what_is_there_and_none_otherwise() {
    let value = parse(r#"{"s":"text","i":3,"f":2.5,"whole":4.0,"b":true,"n":null,"a":[10,20],"o":{"k":1}}"#);
    assert_eq!(value.get("s").and_then(Json::as_str), Some("text"));
    assert_eq!(value.get("i").and_then(Json::as_i64), Some(3));
    assert_eq!(value.get("i").and_then(Json::as_f64), Some(3.0));
    assert_eq!(value.get("f").and_then(Json::as_f64), Some(2.5));
    assert_eq!(value.get("f").and_then(Json::as_i64), None);
    assert_eq!(value.get("whole").and_then(Json::as_i64), Some(4));
    assert_eq!(value.get("b").and_then(Json::as_bool), Some(true));
    assert!(value.get("n").is_some_and(Json::is_null));
    assert!(!value.is_null());
    assert_eq!(value.get("a").and_then(|a| a.at(1)), Some(&Json::Int(20)));
    assert_eq!(value.get("a").and_then(|a| a.at(2)), None);
    assert_eq!(value.get("a").and_then(Json::as_arr).map(<[Json]>::len), Some(2));
    assert_eq!(value.get("o").and_then(Json::as_obj).map(<[(String, Json)]>::len), Some(1));
    assert_eq!(value.get("missing"), None);
    assert_eq!(value.get("s").and_then(Json::as_i64), None);
    assert_eq!(value.get("s").and_then(Json::as_bool), None);
    assert_eq!(value.get("i").and_then(Json::as_str), None);
    assert!(value.get("a").and_then(Json::as_obj).is_none());
    assert!(value.get("o").and_then(Json::as_arr).is_none());
    assert_eq!(value.get("s").and_then(|s| s.get("x")), None);
    assert_eq!(value.at(0), None);
    assert_eq!(Json::Int(1).as_bool(), None);
    assert_eq!(Json::default(), Json::Null);
}

/// A float counts as an integer only when it is whole and inside the i64 range.
#[test]
fn as_i64_takes_whole_floats_inside_the_i64_range_only() {
    assert_eq!(Json::Float(-3.0).as_i64(), Some(-3));
    assert_eq!(Json::Float(3.5).as_i64(), None);
    assert_eq!(Json::Float(-9223372036854775808.0).as_i64(), Some(i64::MIN));
    assert_eq!(Json::Float(9223372036854775808.0).as_i64(), None);
    assert_eq!(Json::Float(9007199254740992.0).as_i64(), Some(9007199254740992));
    assert_eq!(Json::Float(1e19).as_i64(), None);
    assert_eq!(Json::Float(f64::NAN).as_i64(), None);
    assert_eq!(Json::Float(f64::INFINITY).as_i64(), None);
    assert_eq!(Json::Int(i64::MAX).as_i64(), Some(i64::MAX));
    assert_eq!(Json::Int(i64::MAX).as_f64(), Some(9223372036854775807.0));
}

/// `Json::obj` keeps the given order and treats a repeated key as parsed text does.
#[test]
fn obj_builds_an_object_in_the_given_order() {
    let value = Json::obj([("b", Json::Int(1)), ("a", Json::Bool(false)), ("b", s("again"))]);
    assert_eq!(value, Json::Obj(vec![("b".to_string(), s("again")), ("a".to_string(), Json::Bool(false))]));
    assert_eq!(Json::obj([]), Json::Obj(vec![]));
    assert_eq!(Json::obj(vec![("k", Json::Null)]).write(), r#"{"k":null}"#);
}

// ---- comparing -------------------------------------------------------------------------------

/// Objects are equal whatever their key order; arrays are not.
#[test]
fn same_ignores_key_order_but_not_array_order() {
    let a = parse(r#"{"a":1,"b":{"x":[1,2],"y":null},"c":"t"}"#);
    let b = parse(r#"{"c":"t","b":{"y":null,"x":[1,2]},"a":1}"#);
    assert!(a.same(&b) && b.same(&a));
    assert!(a != b, "the derived equality does look at key order");
    assert!(!parse("[1,2]").same(&parse("[2,1]")));
    assert!(parse("[]").same(&parse("[]")));
    assert!(!parse("[]").same(&parse("{}")));
    assert!(!parse(r#"{"a":1}"#).same(&parse(r#"{"a":1,"b":2}"#)));
    assert!(!parse(r#"{"a":1,"b":2}"#).same(&parse(r#"{"a":1}"#)));
    assert!(!parse(r#"{"a":1}"#).same(&parse(r#"{"b":1}"#)));
}

/// 1 and 1.0 differ under `same` and are equal under `same_loose`; other kinds never mix.
#[test]
fn same_tells_an_int_from_a_float_and_same_loose_does_not() {
    assert!(!Json::Int(1).same(&Json::Float(1.0)));
    assert!(Json::Int(1).same_loose(&Json::Float(1.0)));
    assert!(Json::Float(1.0).same_loose(&Json::Int(1)));
    let a = parse(r#"{"n":[1,2.0,3]}"#);
    let b = parse(r#"{"n":[1.0,2,3.0]}"#);
    assert!(!a.same(&b));
    assert!(a.same_loose(&b));
    assert!(!Json::Int(1).same_loose(&Json::Float(1.5)));
    assert!(!Json::Int(1).same_loose(&s("1")));
    assert!(!Json::Int(1).same_loose(&Json::Bool(true)));
    assert!(!Json::Int(0).same_loose(&Json::Null));
}

/// Floats are equal within 1e-9 relative or 1e-12 absolute; two ints must match exactly.
#[test]
fn same_loose_compares_floats_within_a_tolerance_and_ints_exactly() {
    assert!(Json::Float(0.1 + 0.2).same_loose(&Json::Float(0.3)));
    assert!(!Json::Float(0.1 + 0.2).same(&Json::Float(0.3)));
    assert!(Json::Float(1e9).same_loose(&Json::Float(1e9 + 0.5)));
    assert!(!Json::Float(1e9).same_loose(&Json::Float(1e9 + 2.0)));
    assert!(Json::Float(0.0).same_loose(&Json::Float(1e-13)));
    assert!(!Json::Float(0.0).same_loose(&Json::Float(1e-11)));
    assert!(!Json::Float(1.0).same_loose(&Json::Float(1.001)));
    assert!(Json::Float(-0.0).same_loose(&Json::Float(0.0)));
    assert!(!Json::Int(i64::MAX).same_loose(&Json::Int(i64::MAX - 1)), "equal as floats, different as ints");
    assert!(!Json::Int(1_000_000_000).same_loose(&Json::Int(1_000_000_001)));
    assert!(Json::Float(f64::NAN).same(&Json::Float(f64::NAN)));
    assert!(Json::Float(f64::NAN).same_loose(&Json::Float(f64::NAN)));
    assert!(Json::Float(f64::INFINITY).same_loose(&Json::Float(f64::INFINITY)));
    assert!(!Json::Float(f64::INFINITY).same_loose(&Json::Float(f64::MAX)));
}

/// Equal documents have no difference, in either mode.
#[test]
fn first_difference_is_none_for_equal_documents() {
    let a = parse(r#"{"a":[1,{"b":2.0}],"c":null}"#);
    let b = parse(r#"{"c":null,"a":[1,{"b":2.0}]}"#);
    assert_eq!(a.first_difference(&b, false), None);
    assert_eq!(a.first_difference(&b, true), None);
    assert_eq!(a.first_difference(&a, false), None);
}

/// A differing value is named by its path and shown from both sides.
#[test]
fn first_difference_names_the_path_and_both_values() {
    let a = parse(r#"{"beats":[{},{},{"pose":{"hand":{"L":[0,0],"R":[1.0,0.5]}}}]}"#);
    let b = parse(r#"{"beats":[{},{},{"pose":{"hand":{"L":[0,0],"R":[1.0,0.25]}}}]}"#);
    assert_eq!(a.first_difference(&b, false).as_deref(), Some("$.beats[2].pose.hand.R[1]: 0.5 vs 0.25"));
    assert_eq!(a.first_difference(&b, true).as_deref(), Some("$.beats[2].pose.hand.R[1]: 0.5 vs 0.25"));
    assert_eq!(parse(r#"{"name":"a"}"#).first_difference(&parse(r#"{"name":3}"#), false).as_deref(), Some("$.name: \"a\" vs 3"));
    assert_eq!(Json::Int(1).first_difference(&Json::Int(2), false).as_deref(), Some("$: 1 vs 2"));
    assert_eq!(parse("[true]").first_difference(&parse("[null]"), true).as_deref(), Some("$[0]: true vs null"));
    assert_eq!(parse(r#"{"a":[1,2]}"#).first_difference(&parse(r#"{"a":{"k":1}}"#), false).as_deref(), Some("$.a: [1,2] vs {\"k\":1}"));
    assert_eq!(Json::Float(f64::NAN).first_difference(&Json::Float(1.0), false).as_deref(), Some("$: NaN vs 1.0"));
    assert_eq!(Json::Float(f64::NEG_INFINITY).first_difference(&Json::Null, true).as_deref(), Some("$: -Infinity vs null"));
}

/// A key only one side has is reported with the side that lacks it.
#[test]
fn first_difference_reports_a_key_missing_on_either_side() {
    let full = parse(r#"{"name":"x","layers":[1,2]}"#);
    let less = parse(r#"{"name":"x"}"#);
    assert_eq!(full.first_difference(&less, false).as_deref(), Some("$.layers: missing on the right"));
    assert_eq!(less.first_difference(&full, false).as_deref(), Some("$.layers: missing on the left"));
    let a = parse(r#"{"clip":{"a":1,"b":2}}"#);
    let b = parse(r#"{"clip":{"b":2,"c":3,"a":1}}"#);
    assert_eq!(a.first_difference(&b, true).as_deref(), Some("$.clip.c: missing on the left"));
    assert_eq!(b.first_difference(&a, true).as_deref(), Some("$.clip.c: missing on the right"));
}

/// Arrays of different length differ at the first index one side lacks, unless a shared item differs first.
#[test]
fn first_difference_reports_an_array_length_mismatch_after_the_shared_items() {
    let a = parse(r#"{"xs":[1,2,3]}"#);
    let b = parse(r#"{"xs":[1,2]}"#);
    assert_eq!(a.first_difference(&b, false).as_deref(), Some("$.xs[2]: missing on the right (array length 3 vs 2)"));
    assert_eq!(b.first_difference(&a, false).as_deref(), Some("$.xs[2]: missing on the left (array length 2 vs 3)"));
    let c = parse(r#"{"xs":[1,9]}"#);
    assert_eq!(a.first_difference(&c, false).as_deref(), Some("$.xs[1]: 2 vs 9"));
    let d = parse("[[1],[2],[3]]");
    assert_eq!(d.first_difference(&parse("[[1],[2]]"), false).as_deref(), Some("$[2]: missing on the right (array length 3 vs 2)"));
    assert_eq!(d.first_difference(&parse("[[1],[7]]"), false).as_deref(), Some("$[1][0]: 2 vs 7"));
    assert_eq!(parse("[0,[1],5]").first_difference(&parse("[0,[1],6,7]"), false).as_deref(), Some("$[2]: 5 vs 6"));
}

/// 1 against 1.0 is a difference only in the strict mode, and the message says why.
#[test]
fn first_difference_explains_an_int_against_an_equal_float() {
    let a = parse(r#"{"n":1}"#);
    let b = parse(r#"{"n":1.0}"#);
    assert_eq!(a.first_difference(&b, false).as_deref(), Some("$.n: 1 vs 1.0 (an integer vs a float: same_loose calls these equal)"));
    assert_eq!(a.first_difference(&b, true), None);
    assert_eq!(a.first_difference(&parse(r#"{"n":2.0}"#), true).as_deref(), Some("$.n: 1 vs 2.0"));
}

/// Of several differences, the one that comes first in the left document is reported.
#[test]
fn first_difference_reports_the_first_place_in_the_left_documents_order() {
    let a = parse(r#"{"a":[1,2,{"b":1}],"m":5,"z":0}"#);
    let b = parse(r#"{"z":9,"m":6,"a":[1,2,{"b":2}]}"#);
    assert_eq!(a.first_difference(&b, false).as_deref(), Some("$.a[2].b: 1 vs 2"));
    assert_eq!(b.first_difference(&a, false).as_deref(), Some("$.z: 9 vs 0"));
    let c = parse(r#"{"extra":1,"a":[1,2,{"b":1}],"m":5,"z":1}"#);
    assert_eq!(a.first_difference(&c, false).as_deref(), Some("$.z: 0 vs 1"), "a key the left lacks comes after the shared keys");
}

/// A key that is not a plain name is quoted in the path.
#[test]
fn first_difference_quotes_keys_that_are_not_plain_names() {
    let a = parse(r#"{"a b":{"":1,"x.y":[0],"ok-1_é":2}}"#);
    let empty_key = parse(r#"{"a b":{"":2,"x.y":[0],"ok-1_é":2}}"#);
    let dotted_key = parse(r#"{"a b":{"":1,"x.y":[5],"ok-1_é":2}}"#);
    let plain_key = parse(r#"{"a b":{"":1,"x.y":[0],"ok-1_é":3}}"#);
    assert_eq!(a.first_difference(&empty_key, false).as_deref(), Some("$[\"a b\"][\"\"]: 1 vs 2"));
    assert_eq!(a.first_difference(&dotted_key, false).as_deref(), Some("$[\"a b\"][\"x.y\"][0]: 0 vs 5"));
    assert_eq!(a.first_difference(&plain_key, false).as_deref(), Some("$[\"a b\"].ok-1_é: 2 vs 3"));
}

/// Two long strings are shown around the place where they part, not from their equal starts.
#[test]
fn first_difference_shows_where_two_long_strings_part() {
    let left = format!("{}left tail", "abcdefghij".repeat(10));
    let right = format!("{}right tail!", "abcdefghij".repeat(10));
    let line = Json::obj([("text", s(&left))]).first_difference(&Json::obj([("text", s(&right))]), false);
    let expected = "$.text: strings differ at index 100 (lengths 109 and 111): ...\"ijabcdefghijleft tail\" vs ...\"ijabcdefghijright tail!\"";
    assert_eq!(line.as_deref(), Some(expected));
}

/// A big value on one side is summed up, so the message stays one readable line.
#[test]
fn first_difference_keeps_big_values_short() {
    let long = Json::obj([("text", s(&"a".repeat(100)))]);
    let expected = format!("$.text: \"{}...\" (100 characters) vs 3", "a".repeat(40));
    assert_eq!(long.first_difference(&parse(r#"{"text":3}"#), false), Some(expected));
    let many = Json::obj([("xs", Json::Arr((0..50).map(Json::Int).collect()))]);
    assert_eq!(many.first_difference(&parse(r#"{"xs":null}"#), false).as_deref(), Some("$.xs: [array of 50] vs null"));
    let wide = Json::obj([("o", Json::Obj((0..20).map(|n| (format!("k{n}"), Json::Int(n))).collect()))]);
    assert_eq!(wide.first_difference(&parse(r#"{"o":[]}"#), false).as_deref(), Some("$.o: {object of 20 keys} vs []"));
}

/// A hand-built object may hold a key twice: the n-th one pairs with the n-th one on the other side.
#[test]
fn hand_built_duplicate_keys_pair_up_in_order() {
    let twice = Json::Obj(vec![("a".to_string(), Json::Int(1)), ("a".to_string(), Json::Int(2))]);
    let swapped = Json::Obj(vec![("a".to_string(), Json::Int(2)), ("a".to_string(), Json::Int(1))]);
    let once = Json::Obj(vec![("a".to_string(), Json::Int(1))]);
    assert!(twice.same(&twice));
    assert!(!twice.same(&swapped));
    assert_eq!(twice.first_difference(&once, false).as_deref(), Some("$.a: missing on the right"));
    assert_eq!(once.first_difference(&twice, false).as_deref(), Some("$.a: missing on the left"));
    assert_eq!(twice.get("a"), Some(&Json::Int(1)));
}

// ---- depth beyond the call stack --------------------------------------------------------------

/// Writing, comparing and dropping keep their own work list, so depth cannot overflow the stack.
#[test]
fn a_value_100000_levels_deep_is_written_compared_and_dropped_without_overflowing_the_stack() {
    let deep = nest(100_000, Json::Int(1));
    let written = deep.write();
    assert_eq!(written.len(), 200_001);
    assert!(written.starts_with("[[[[") && written.ends_with("]]]]") && written.contains("[1]"));
    assert_eq!(deep.to_string().len(), 200_001);
    let twin = nest(100_000, Json::Int(1));
    assert!(deep.same(&twin));
    assert!(deep.same_loose(&twin));
    let other = nest(100_000, Json::Int(2));
    let line = deep.first_difference(&other, false).expect("the innermost values differ");
    assert!(line.starts_with("$[0][0]") && line.ends_with("[0]: 1 vs 2") && line.len() < 400, "{line}");
    assert!(line.contains("more steps"), "{line}");
    assert!(Json::parse(&written).is_err(), "text may nest only {MAX_DEPTH} levels");
    drop(deep);
    drop(twin);
    drop(other);
}

/// The same for a chain of objects, and for a deep value that is replaced rather than dropped.
#[test]
fn a_deep_chain_of_objects_is_written_and_dropped_without_overflowing_the_stack() {
    let mut value = Json::Null;
    for _ in 0..100_000 {
        value = Json::Obj(vec![("k".to_string(), value)]);
    }
    assert_eq!(value.write().len(), 100_000 * 6 + 4);
    value = Json::Null;
    assert!(value.is_null());
    let mut holder = Json::Arr(vec![nest(100_000, Json::Null), Json::Int(1), nest(50_000, s("x"))]);
    assert_eq!(holder.at(1), Some(&Json::Int(1)));
    holder = Json::Bool(true);
    assert_eq!(holder, Json::Bool(true));
}

/// Pretty output of a fairly deep value is produced by the same loop.
#[test]
fn pretty_output_of_a_thousand_levels_does_not_recurse() {
    let pretty = nest(1000, Json::Arr(vec![])).write_pretty();
    assert!(pretty.starts_with("[\n  [\n    ["));
    assert!(pretty.ends_with("]\n  ]\n]"));
    assert_eq!(pretty.lines().count(), 2001);
}

// ---- no input may panic -----------------------------------------------------------------------

/// A small fixed generator (xorshift64*), so the random tests need no dependency and never change.
struct Rng(u64);

impl Rng {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) % limit as u64) as usize
    }
}

/// A document cut off anywhere is refused with a position inside the text, never with a panic.
#[test]
fn every_proper_prefix_of_a_document_is_refused_without_a_panic() {
    let text = "\u{feff}{\r\n  \"name\": \"h\u{e9}llo \\ud83d\\ude00 \\\" \\\\ \\n\",\r\n  \"n\": [-1.5e-3, 0, 12, true, false, null, {\"k\": []}],\r\n  \"\u{4e16}\": {}\r\n}";
    assert!(Json::parse(text).is_ok());
    for (end, _) in text.char_indices() {
        let prefix = &text[..end];
        let error = match Json::parse(prefix) {
            Ok(value) => panic!("the prefix {prefix:?} parsed to {value}"),
            Err(error) => error,
        };
        assert!(error.offset <= prefix.len() && error.line >= 1 && error.col >= 1, "{prefix:?}: {error}");
        assert!(!error.message.is_empty());
    }
}

/// Random token soup never panics, every error has a sane position, and whatever parses writes back to itself.
#[test]
fn random_text_never_panics_and_whatever_parses_round_trips() {
    const TOKENS: &[&str] = &[
        "{", "}", "[", "]", ",", ":", "\"", "\\", "\\u", "d83d", "\\ude00", "0", "1", "9", "-", "+", ".", "e", "E", "true", "false", "null",
        "nul", " ", "\n", "\r\n", "\t", "a", "\u{e9}", "\u{1F600}", "\u{feff}", "\u{1}", "/", "'", "00", "1e5", "2.5", "\"k\":", "[]", "{}",
        "\"s\"", "\"k\":1", "[1,", "9223372036854775808", "1e999",
    ];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut parsed = 0;
    for _ in 0..30_000 {
        let mut text = String::new();
        for _ in 0..rng.below(20) {
            text.push_str(TOKENS[rng.below(TOKENS.len())]);
        }
        match Json::parse(&text) {
            Ok(value) => {
                parsed += 1;
                assert!(Json::parse(&value.write()).is_ok_and(|again| again == value), "{text:?} wrote {}", value.write());
                assert!(Json::parse(&value.write_pretty()).is_ok_and(|again| again == value), "{text:?} wrote {}", value.write_pretty());
                assert_eq!(value.first_difference(&value, false), None);
            }
            Err(error) => {
                assert!(error.offset <= text.len() && error.line >= 1 && error.col >= 1, "{text:?}: {error}");
                assert!(text.is_char_boundary(error.offset), "{text:?}: the offset {} is inside a character", error.offset);
            }
        }
    }
    assert!(parsed > 500, "only {parsed} random texts parsed: the test is not exercising the writer");
}
