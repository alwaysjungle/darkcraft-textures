//! Strict JSON (RFC 8259), std only.
//!
//! `Json` is the value type the whole crate shares. `Json::parse` reads text that came from
//! another program or from an asset file and never panics: every fault comes back as a
//! `JsonError` carrying the byte offset, the 1-based line and column, and a message that says
//! what to change. `write` is compact (it is what goes on the engine wire); `write_pretty` is for
//! files and people. `same`, `same_loose` and `first_difference` compare two documents the way an
//! oracle test wants to.
//!
//! Depth: parsed text may nest `MAX_DEPTH` levels. Values built in code may nest as deep as
//! memory allows: the parser, the writers, the comparisons and `Drop` all keep their own work
//! list instead of using the call stack, so a 100 000-level value cannot overflow it. The derived
//! `Clone`, `Debug` and `==` are the exception: they recurse once per level.
//!
//! Because `Json` has a `Drop` (that is what makes dropping a deep value safe), a `String` or
//! `Vec` cannot be moved out of an owned `Json` by pattern. Match on `&json`, use the `as_*`
//! readers, or take the inside with `std::mem::take` through `&mut json`.

#![forbid(unsafe_code)]

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt::{self, Write as _};

/// How many arrays and objects may be open inside one another in parsed text. One more is an error.
pub const MAX_DEPTH: usize = 512;

/// The UTF-8 byte order mark some Windows tools put at the start of a file.
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// 2^63 as a float: the first value above every `i64`.
const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;

/// From this many keys on, the parser looks duplicate keys up in a hash index instead of scanning.
const INDEX_FROM: usize = 32;

/// Strings longer than this many characters are shortened in `first_difference` messages.
const LONG_TEXT: usize = 60;

/// A JSON value. Objects keep their keys in the order they were written.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    /// `null`
    Null,
    /// `true` or `false`
    Bool(bool),
    /// A number written without `.` or an exponent that fits an `i64`.
    Int(i64),
    /// Every other number.
    Float(f64),
    /// A string.
    Str(String),
    /// An array.
    Arr(Vec<Json>),
    /// An object: `(key, value)` pairs in written order.
    Obj(Vec<(String, Json)>),
}

impl Default for Json {
    /// `Json::Null`, so `std::mem::take` works on a `Json`.
    fn default() -> Json {
        Json::Null
    }
}

/// Why a text is not JSON, and where.
#[derive(Clone, Debug)]
pub struct JsonError {
    /// What is wrong and what to write instead.
    pub message: String,
    /// Byte offset into the text given to `Json::parse` (a leading byte order mark counts as 3 bytes).
    pub offset: usize,
    /// 1-based line; lines end at `\n`, so CRLF files count correctly.
    pub line: usize,
    /// 1-based column in characters, not bytes. A leading byte order mark is not a column.
    pub col: usize,
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} col {}: {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for JsonError {}

// ---------------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------------

/// An object being read: its entries so far and, once it is large, an index from key to position.
struct ObjectBuilder {
    entries: Vec<(String, Json)>,
    index: Option<HashMap<String, usize>>,
}

impl ObjectBuilder {
    fn new() -> ObjectBuilder {
        ObjectBuilder { entries: Vec::new(), index: None }
    }

    /// Adds a pair. A key seen before keeps its first position and takes the new value.
    fn insert(&mut self, key: String, value: Json) {
        if let Some(index) = &mut self.index {
            if let Some(&at) = index.get(&key) {
                if let Some(slot) = self.entries.get_mut(at) {
                    slot.1 = value;
                }
                return;
            }
            index.insert(key.clone(), self.entries.len());
            self.entries.push((key, value));
            return;
        }
        if let Some(slot) = self.entries.iter_mut().find(|(name, _)| *name == key) {
            slot.1 = value;
            return;
        }
        self.entries.push((key, value));
        if self.entries.len() >= INDEX_FROM {
            self.index = Some(self.entries.iter().enumerate().map(|(at, (name, _))| (name.clone(), at)).collect());
        }
    }
}

/// A container the parser is inside of.
enum Frame {
    /// An array and the items read so far.
    Arr(Vec<Json>),
    /// An object, and the key whose value is being read.
    Obj(ObjectBuilder, String),
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Parser<'a> {
        Parser { text, bytes: text.as_bytes(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    fn skip_digits(&mut self) {
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
    }

    /// Builds an error for the byte at `offset`, working out its line and column.
    fn error_at(&self, offset: usize, message: impl Into<String>) -> JsonError {
        let offset = offset.min(self.bytes.len());
        let before = self.bytes.get(..offset).unwrap_or(&[]);
        let mut line = 1;
        let mut line_start = 0;
        for (at, &byte) in before.iter().enumerate() {
            if byte == b'\n' {
                line += 1;
                line_start = at + 1;
            }
        }
        if line == 1 && before.starts_with(BOM) {
            line_start = BOM.len();
        }
        // Every byte that is not a UTF-8 continuation byte starts one character.
        let col = 1 + before.get(line_start..).unwrap_or(&[]).iter().filter(|&&byte| (byte & 0xC0) != 0x80).count();
        JsonError { message: message.into(), offset, line, col }
    }

    /// Names what sits at the current position, for "found ..." messages.
    fn found(&self) -> String {
        match self.text.get(self.pos..).and_then(|rest| rest.chars().next()) {
            None => String::from("the end of the input"),
            Some(c) if c.is_control() || c == '\u{feff}' => format!("the character U+{:04X}", c as u32),
            Some(c) => format!("'{c}'"),
        }
    }

    /// Reads the whole text: one value with only whitespace around it.
    fn document(&mut self) -> Result<Json, JsonError> {
        if self.bytes.starts_with(BOM) {
            self.pos = BOM.len();
        }
        self.skip_ws();
        if self.peek().is_none() {
            return Err(self.error_at(self.pos, "the input is empty: expected a JSON value"));
        }
        let mut stack: Vec<Frame> = Vec::new();
        let mut after_array_comma = false;
        loop {
            // A value starts here (whitespace is already skipped).
            let mut value = match self.peek() {
                Some(b'[') => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(self.too_deep());
                    }
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        Json::Arr(Vec::new())
                    } else {
                        stack.push(Frame::Arr(Vec::new()));
                        after_array_comma = false;
                        continue;
                    }
                }
                Some(b'{') => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(self.too_deep());
                    }
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        Json::Obj(Vec::new())
                    } else {
                        let key = self.key(false)?;
                        stack.push(Frame::Obj(ObjectBuilder::new(), key));
                        after_array_comma = false;
                        continue;
                    }
                }
                Some(b'"') => Json::Str(self.string()?),
                Some(b'-' | b'0'..=b'9') => self.number()?,
                Some(b'a'..=b'z' | b'A'..=b'Z' | b'_') => self.word()?,
                _ => return Err(self.no_value(after_array_comma)),
            };
            // The value is complete: give it to the container it sits in, closing every container that ends here.
            loop {
                let closed = match stack.last_mut() {
                    None => {
                        self.skip_ws();
                        if self.peek().is_some() {
                            let message = format!("unexpected {} after the end of the JSON value (a text holds one value)", self.found());
                            return Err(self.error_at(self.pos, message));
                        }
                        return Ok(value);
                    }
                    Some(Frame::Arr(items)) => {
                        items.push(value);
                        self.skip_ws();
                        match self.peek() {
                            Some(b',') => {
                                self.pos += 1;
                                self.skip_ws();
                                after_array_comma = true;
                                break;
                            }
                            Some(b']') => {
                                self.pos += 1;
                                Json::Arr(std::mem::take(items))
                            }
                            None => return Err(self.error_at(self.pos, "the input ends inside an array: expected , or ]")),
                            Some(_) => {
                                let message = format!("expected , or ] after an array element, found {}", self.found());
                                return Err(self.error_at(self.pos, message));
                            }
                        }
                    }
                    Some(Frame::Obj(object, key)) => {
                        object.insert(std::mem::take(key), value);
                        self.skip_ws();
                        match self.peek() {
                            Some(b',') => {
                                self.pos += 1;
                                self.skip_ws();
                                *key = self.key(true)?;
                                after_array_comma = false;
                                break;
                            }
                            Some(b'}') => {
                                self.pos += 1;
                                Json::Obj(std::mem::take(&mut object.entries))
                            }
                            None => return Err(self.error_at(self.pos, "the input ends inside an object: expected , or }")),
                            Some(_) => {
                                let message = format!("expected , or }} after an object value, found {}", self.found());
                                return Err(self.error_at(self.pos, message));
                            }
                        }
                    }
                };
                stack.pop();
                value = closed;
            }
        }
    }

    fn too_deep(&self) -> JsonError {
        self.error_at(self.pos, format!("nesting is deeper than {MAX_DEPTH} levels"))
    }

    /// The error for a place where a value must start and does not.
    fn no_value(&self, after_array_comma: bool) -> JsonError {
        let message = match self.peek() {
            None => String::from("the input ends where a value is expected"),
            Some(b']') if after_array_comma => String::from("trailing comma before ]: remove the comma"),
            Some(b',') => String::from("unexpected , where a value is expected (a comma needs a value on both sides)"),
            Some(b'\'') => String::from("strings need double quotes (\"), not single quotes"),
            Some(b'/') => String::from("comments are not allowed in JSON"),
            Some(b'+') => String::from("a number cannot start with +"),
            Some(b'.') => String::from("a number cannot start with a decimal point: write 0.5, not .5"),
            Some(_) => format!("expected a value, found {}", self.found()),
        };
        self.error_at(self.pos, message)
    }

    /// Reads `"key" :` and stops at the start of the value.
    fn key(&mut self, after_comma: bool) -> Result<String, JsonError> {
        match self.peek() {
            Some(b'"') => {}
            Some(b'}') if after_comma => return Err(self.error_at(self.pos, "trailing comma before }: remove the comma")),
            Some(b'\'') => return Err(self.error_at(self.pos, "object keys need double quotes (\"), not single quotes")),
            None => return Err(self.error_at(self.pos, "the input ends inside an object: expected a string key")),
            Some(_) => {
                let message = format!("expected a string key in double quotes, found {}", self.found());
                return Err(self.error_at(self.pos, message));
            }
        }
        let key = self.string()?;
        self.skip_ws();
        if self.peek() != Some(b':') {
            let message = format!("expected : after an object key, found {}", self.found());
            return Err(self.error_at(self.pos, message));
        }
        self.pos += 1;
        self.skip_ws();
        Ok(key)
    }

    /// Reads a string; the position is on its opening quote.
    fn string(&mut self) -> Result<String, JsonError> {
        let open = self.pos;
        self.pos += 1;
        let mut out = String::new();
        let mut run = self.pos;
        loop {
            match self.peek() {
                None => return Err(self.unclosed(open)),
                Some(b'"') => {
                    self.push_run(&mut out, run)?;
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.push_run(&mut out, run)?;
                    self.escape(&mut out, open)?;
                    run = self.pos;
                }
                Some(byte) if byte < 0x20 => {
                    let message = match byte {
                        b'\n' => String::from("a line break inside a string must be written as \\n (a string cannot span lines)"),
                        b'\r' => String::from("a carriage return inside a string must be written as \\r"),
                        b'\t' => String::from("a tab inside a string must be written as \\t"),
                        _ => format!("the control character 0x{byte:02x} inside a string must be written as \\u00{byte:02x}"),
                    };
                    return Err(self.error_at(self.pos, message));
                }
                Some(_) => self.pos += 1,
            }
        }
    }

    fn unclosed(&self, open: usize) -> JsonError {
        self.error_at(open, "this string is never closed: add the closing \"")
    }

    /// Copies the plain text between `from` and the current position into `out`.
    fn push_run(&self, out: &mut String, from: usize) -> Result<(), JsonError> {
        match self.text.get(from..self.pos) {
            Some(run) => {
                out.push_str(run);
                Ok(())
            }
            None => Err(self.error_at(from, "internal error: a piece of a string does not end on a character boundary")),
        }
    }

    /// Reads one escape; the position is on its backslash.
    fn escape(&mut self, out: &mut String, open: usize) -> Result<(), JsonError> {
        let at = self.pos;
        self.pos += 1;
        let Some(byte) = self.peek() else {
            return Err(self.unclosed(open));
        };
        self.pos += 1;
        match byte {
            b'"' => out.push('"'),
            b'\\' => out.push('\\'),
            b'/' => out.push('/'),
            b'b' => out.push('\u{8}'),
            b'f' => out.push('\u{c}'),
            b'n' => out.push('\n'),
            b'r' => out.push('\r'),
            b't' => out.push('\t'),
            b'u' => {
                let first = self.hex4(at)?;
                let code = if (0xD800..=0xDBFF).contains(&first) {
                    let lone = format!("lone high surrogate \\u{first:04x}: a low surrogate (\\udc00 to \\udfff) must follow it");
                    if self.peek() != Some(b'\\') || self.bytes.get(self.pos + 1) != Some(&b'u') {
                        return Err(self.error_at(at, lone));
                    }
                    self.pos += 2;
                    let second = self.hex4(at)?;
                    if !(0xDC00..=0xDFFF).contains(&second) {
                        return Err(self.error_at(at, lone));
                    }
                    0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                } else if (0xDC00..=0xDFFF).contains(&first) {
                    let message = format!("lone low surrogate \\u{first:04x}: it must follow a high surrogate (\\ud800 to \\udbff)");
                    return Err(self.error_at(at, message));
                } else {
                    first
                };
                match char::from_u32(code) {
                    Some(c) => out.push(c),
                    None => return Err(self.error_at(at, "this \\u escape is not a character")),
                }
            }
            _ => {
                let shown = self.text.get(at + 1..).and_then(|rest| rest.chars().next()).unwrap_or('?');
                let message = format!("unknown escape \\{shown}: JSON has \\\" \\\\ \\/ \\b \\f \\n \\r \\t and \\uXXXX");
                return Err(self.error_at(at, message));
            }
        }
        Ok(())
    }

    /// Reads the four hex digits of a `\u` escape that started at `escape_at`.
    fn hex4(&mut self, escape_at: usize) -> Result<u32, JsonError> {
        let mut code = 0u32;
        for _ in 0..4 {
            let digit = match self.peek() {
                Some(byte @ b'0'..=b'9') => u32::from(byte - b'0'),
                Some(byte @ b'a'..=b'f') => u32::from(byte - b'a') + 10,
                Some(byte @ b'A'..=b'F') => u32::from(byte - b'A') + 10,
                _ => return Err(self.error_at(escape_at, "\\u needs four hex digits (as in \\u00e9)")),
            };
            code = code * 16 + digit;
            self.pos += 1;
        }
        Ok(code)
    }

    /// Reads a number; the position is on `-` or a digit.
    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                let zero_at = self.pos;
                self.pos += 1;
                if let Some(b'0'..=b'9') = self.peek() {
                    return Err(self.error_at(zero_at, "a number cannot have leading zeros: write 1, not 01"));
                }
            }
            Some(b'1'..=b'9') => self.skip_digits(),
            _ => return Err(self.no_digit_after_minus(start)),
        }
        let mut float = false;
        if self.peek() == Some(b'.') {
            float = true;
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                let message = format!("expected a digit after the decimal point, found {} (write 1.0, not 1.)", self.found());
                return Err(self.error_at(self.pos, message));
            }
            self.skip_digits();
        }
        if let Some(b'e' | b'E') = self.peek() {
            float = true;
            self.pos += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                let message = format!("expected a digit in the exponent, found {} (write 1e5)", self.found());
                return Err(self.error_at(self.pos, message));
            }
            self.skip_digits();
        }
        let Some(text) = self.text.get(start..self.pos) else {
            return Err(self.error_at(start, "internal error: a number does not end on a character boundary"));
        };
        if let Some(byte) = self.peek() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'-') {
                let message = format!("unexpected {} right after the number {}", self.found(), clip(text, 40));
                return Err(self.error_at(self.pos, message));
            }
        }
        if !float {
            if let Ok(whole) = text.parse::<i64>() {
                return Ok(Json::Int(whole));
            }
        }
        match text.parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(Json::Float(value)),
            Ok(_) => Err(self.error_at(start, format!("the number {} is too large for a 64-bit float", clip(text, 40)))),
            Err(_) => Err(self.error_at(start, format!("cannot read the number {}", clip(text, 40)))),
        }
    }

    /// The error for a `-` that no digit follows. `minus_at` is where the `-` is.
    fn no_digit_after_minus(&self, minus_at: usize) -> JsonError {
        let word: String = self.text.get(self.pos..).unwrap_or("").chars().take_while(char::is_ascii_alphabetic).take(12).collect();
        if matches!(word.to_ascii_lowercase().as_str(), "infinity" | "inf" | "nan") {
            return self.error_at(minus_at, format!("-{word} is not allowed in JSON: numbers must be finite"));
        }
        self.error_at(self.pos, format!("expected a digit after -, found {}", self.found()))
    }

    /// Reads a bare word: `true`, `false` or `null`. Anything else is an error that says so.
    fn word(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if byte.is_ascii_alphanumeric() || byte == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let word = self.text.get(start..self.pos).unwrap_or("");
        match word {
            "true" => return Ok(Json::Bool(true)),
            "false" => return Ok(Json::Bool(false)),
            "null" => return Ok(Json::Null),
            _ => {}
        }
        let shown = clip(word, 24);
        let lower = word.to_ascii_lowercase();
        let message = match lower.as_str() {
            "nan" | "infinity" | "inf" => format!("{shown} is not allowed in JSON: numbers must be finite"),
            "true" | "false" | "null" => format!("{shown} must be written in lower case: {lower}"),
            _ => format!("unknown word {shown}: the bare words of JSON are true, false and null, and text needs double quotes"),
        };
        Err(self.error_at(start, message))
    }
}

/// The first `max` characters of `text`, with `...` when something was cut.
fn clip(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push_str("...");
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Writing
// ---------------------------------------------------------------------------------------------

/// A container the writer is inside of: what is left of it, and whether an item was written yet.
enum Open<'a> {
    Arr(std::slice::Iter<'a, Json>, bool),
    Obj(std::slice::Iter<'a, (String, Json)>, bool),
}

/// Writes `root` into `out`, compact or pretty, without recursion.
fn write_value(root: &Json, out: &mut String, pretty: bool) {
    let mut stack: Vec<Open<'_>> = Vec::new();
    let mut next: Option<&Json> = Some(root);
    loop {
        if let Some(value) = next.take() {
            match value {
                Json::Null => out.push_str("null"),
                Json::Bool(true) => out.push_str("true"),
                Json::Bool(false) => out.push_str("false"),
                Json::Int(whole) => {
                    let _ = write!(out, "{whole}");
                }
                Json::Float(number) => write_float(out, *number),
                Json::Str(text) => write_string(out, text),
                Json::Arr(items) if items.is_empty() => out.push_str("[]"),
                Json::Obj(entries) if entries.is_empty() => out.push_str("{}"),
                Json::Arr(items) => {
                    out.push('[');
                    stack.push(Open::Arr(items.iter(), false));
                }
                Json::Obj(entries) => {
                    out.push('{');
                    stack.push(Open::Obj(entries.iter(), false));
                }
            }
        }
        let depth = stack.len();
        let Some(open) = stack.last_mut() else {
            return;
        };
        let closer = match open {
            Open::Arr(items, started) => match items.next() {
                Some(item) => {
                    if *started {
                        out.push(',');
                    }
                    *started = true;
                    if pretty {
                        line_break(out, depth);
                    }
                    next = Some(item);
                    None
                }
                None => Some(']'),
            },
            Open::Obj(entries, started) => match entries.next() {
                Some((key, item)) => {
                    if *started {
                        out.push(',');
                    }
                    *started = true;
                    if pretty {
                        line_break(out, depth);
                    }
                    write_string(out, key);
                    out.push(':');
                    if pretty {
                        out.push(' ');
                    }
                    next = Some(item);
                    None
                }
                None => Some('}'),
            },
        };
        if let Some(closer) = closer {
            stack.pop();
            if pretty {
                line_break(out, depth.saturating_sub(1));
            }
            out.push(closer);
        }
    }
}

/// A new line indented two spaces per level.
fn line_break(out: &mut String, depth: usize) {
    out.push('\n');
    for _ in 0..depth {
        out.push_str("  ");
    }
}

/// The shortest text that reads back to the same float and still reads back as a float
/// (`1.0`, `0.1`, `1e21`, `1.5e-7`). JSON has no NaN or Infinity: those are written as `null`.
fn write_float(out: &mut String, number: f64) {
    if number.is_finite() {
        let _ = write!(out, "{number:?}");
    } else {
        out.push_str("null");
    }
}

/// Writes `text` as a JSON string. Only `"`, `\` and the control characters are escaped.
fn write_string(out: &mut String, text: &str) {
    out.push('"');
    let mut plain_from = 0;
    for (at, byte) in text.bytes().enumerate() {
        let escape = match byte {
            b'"' => "\\\"",
            b'\\' => "\\\\",
            b'\n' => "\\n",
            b'\r' => "\\r",
            b'\t' => "\\t",
            0x08 => "\\b",
            0x0c => "\\f",
            0x00..=0x1f => "",
            _ => continue,
        };
        // Every byte matched above is ASCII, so both ends of this piece are character boundaries.
        out.push_str(text.get(plain_from..at).unwrap_or(""));
        if escape.is_empty() {
            let _ = write!(out, "\\u{byte:04x}");
        } else {
            out.push_str(escape);
        }
        plain_from = at + 1;
    }
    out.push_str(text.get(plain_from..).unwrap_or(""));
    out.push('"');
}

// ---------------------------------------------------------------------------------------------
// Comparing
// ---------------------------------------------------------------------------------------------

/// One step of a path into a document.
#[derive(Clone, Copy)]
enum Step<'a> {
    Key(&'a str),
    Index(usize),
}

/// What differs at a path.
enum Finding<'a> {
    /// Both sides have a value here and the two are not equal.
    Values(&'a Json, &'a Json),
    /// The left object has this key and the right one does not.
    MissingRight,
    /// The right object has this key and the left one does not.
    MissingLeft,
    /// The left array has an item here and the right one has ended (lengths left, right).
    ShortRight(usize, usize),
    /// The right array has an item here and the left one has ended (lengths left, right).
    ShortLeft(usize, usize),
}

/// Work still to do while comparing, kept on a list so that depth costs no call stack.
enum Task<'a> {
    /// Compare two values found one step further along the path (no step for the two roots).
    Compare(Option<Step<'a>>, &'a Json, &'a Json),
    /// Every child of a container was equal: drop the container's step from the path.
    Leave,
    /// Everything before this place was equal, and here the two sides differ.
    Report(Step<'a>, Finding<'a>),
}

/// True when both floats are the same number for `same_loose`: within 1e-9 relative, or 1e-12 absolute near zero.
fn close(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    if a.is_nan() || b.is_nan() {
        return a.is_nan() && b.is_nan();
    }
    if a.is_infinite() || b.is_infinite() {
        return false;
    }
    let gap = (a - b).abs();
    gap <= 1e-12 || gap <= 1e-9 * a.abs().max(b.abs())
}

/// True when the pair has to be walked into: two arrays or two objects.
fn needs_descent(a: &Json, b: &Json) -> bool {
    matches!((a, b), (Json::Arr(_), Json::Arr(_)) | (Json::Obj(_), Json::Obj(_)))
}

/// Compares a pair that is not two arrays or two objects.
fn leaf_equal(a: &Json, b: &Json, loose: bool) -> bool {
    match (a, b) {
        (Json::Null, Json::Null) => true,
        (Json::Bool(x), Json::Bool(y)) => x == y,
        (Json::Str(x), Json::Str(y)) => x == y,
        (Json::Int(x), Json::Int(y)) => x == y,
        (Json::Float(x), Json::Float(y)) => {
            if loose {
                close(*x, *y)
            } else {
                x == y || (x.is_nan() && y.is_nan())
            }
        }
        (Json::Int(x), Json::Float(y)) | (Json::Float(y), Json::Int(x)) => loose && close(*x as f64, *y),
        _ => false,
    }
}

/// The work for two objects, in the left object's key order, ending at the first key one side lacks.
/// Keys pair up whatever their order; of a key written twice, the n-th on the left pairs with the n-th on the right.
fn object_tasks<'a>(x: &'a [(String, Json)], y: &'a [(String, Json)]) -> Vec<Task<'a>> {
    let mut tasks: Vec<Task<'a>> = Vec::with_capacity(x.len());
    if x.len() == y.len() && x.iter().zip(y.iter()).all(|(l, r)| l.0 == r.0) {
        for (l, r) in x.iter().zip(y.iter()) {
            tasks.push(Task::Compare(Some(Step::Key(&l.0)), &l.1, &r.1));
        }
        return tasks;
    }
    let mut xs: Vec<(usize, &'a (String, Json))> = x.iter().enumerate().collect();
    let mut ys: Vec<(usize, &'a (String, Json))> = y.iter().enumerate().collect();
    xs.sort_by(|p, q| (p.1).0.cmp(&(q.1).0));
    ys.sort_by(|p, q| (p.1).0.cmp(&(q.1).0));
    let mut partner: Vec<Option<&'a Json>> = vec![None; x.len()];
    let mut right_only: Option<usize> = None;
    let (mut i, mut j) = (0, 0);
    loop {
        match (xs.get(i), ys.get(j)) {
            (Some(l), Some(r)) => match (l.1).0.cmp(&(r.1).0) {
                Ordering::Equal => {
                    if let Some(slot) = partner.get_mut(l.0) {
                        *slot = Some(&(r.1).1);
                    }
                    i += 1;
                    j += 1;
                }
                Ordering::Less => i += 1,
                Ordering::Greater => {
                    right_only = Some(right_only.map_or(r.0, |seen| seen.min(r.0)));
                    j += 1;
                }
            },
            (None, Some(r)) => {
                right_only = Some(right_only.map_or(r.0, |seen| seen.min(r.0)));
                j += 1;
            }
            (_, None) => break,
        }
    }
    for (entry, other) in x.iter().zip(partner) {
        match other {
            Some(other) => tasks.push(Task::Compare(Some(Step::Key(&entry.0)), &entry.1, other)),
            None => {
                tasks.push(Task::Report(Step::Key(&entry.0), Finding::MissingRight));
                return tasks;
            }
        }
    }
    if let Some(entry) = right_only.and_then(|at| y.get(at)) {
        tasks.push(Task::Report(Step::Key(&entry.0), Finding::MissingLeft));
    }
    tasks
}

/// Walks both documents together and returns the first place they differ, or `None`.
/// "First" follows the left document: array items by index, object keys in the left object's order,
/// then keys only the right object has.
fn find_difference<'a>(left: &'a Json, right: &'a Json, loose: bool) -> Option<(Vec<Step<'a>>, Finding<'a>)> {
    let mut path: Vec<Step<'a>> = Vec::new();
    let mut tasks: Vec<Task<'a>> = vec![Task::Compare(None, left, right)];
    while let Some(task) = tasks.pop() {
        let (step, a, b) = match task {
            Task::Leave => {
                path.pop();
                continue;
            }
            Task::Report(step, finding) => {
                path.push(step);
                return Some((path, finding));
            }
            Task::Compare(step, a, b) => (step, a, b),
        };
        let stepped = step.is_some();
        if let Some(step) = step {
            path.push(step);
        }
        match (a, b) {
            (Json::Arr(x), Json::Arr(y)) => {
                let common = x.len().min(y.len());
                let uneven = match x.len().cmp(&y.len()) {
                    Ordering::Greater => Some(Finding::ShortRight(x.len(), y.len())),
                    Ordering::Less => Some(Finding::ShortLeft(x.len(), y.len())),
                    Ordering::Equal => None,
                };
                // Leading pairs that need no descent are settled here, so a long array of numbers costs no work list.
                let mut descend_from = common;
                for (at, (l, r)) in x.iter().zip(y.iter()).enumerate() {
                    if needs_descent(l, r) {
                        descend_from = at;
                        break;
                    }
                    if !leaf_equal(l, r, loose) {
                        path.push(Step::Index(at));
                        return Some((path, Finding::Values(l, r)));
                    }
                }
                if descend_from == common {
                    if let Some(finding) = uneven {
                        path.push(Step::Index(common));
                        return Some((path, finding));
                    }
                    if stepped {
                        path.pop();
                    }
                    continue;
                }
                if stepped {
                    tasks.push(Task::Leave);
                }
                if let Some(finding) = uneven {
                    tasks.push(Task::Report(Step::Index(common), finding));
                }
                for (at, (l, r)) in x.iter().zip(y.iter()).enumerate().skip(descend_from).rev() {
                    tasks.push(Task::Compare(Some(Step::Index(at)), l, r));
                }
            }
            (Json::Obj(x), Json::Obj(y)) => {
                if stepped {
                    tasks.push(Task::Leave);
                }
                let mut entries = object_tasks(x, y);
                while let Some(task) = entries.pop() {
                    tasks.push(task);
                }
            }
            _ => {
                if !leaf_equal(a, b, loose) {
                    return Some((path, Finding::Values(a, b)));
                }
                if stepped {
                    path.pop();
                }
            }
        }
    }
    None
}

/// True for a key that can be written as `.key` in a path.
fn is_plain_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

fn render_step(out: &mut String, step: &Step<'_>) {
    match step {
        Step::Index(at) => {
            let _ = write!(out, "[{at}]");
        }
        Step::Key(key) if is_plain_key(key) => {
            out.push('.');
            out.push_str(key);
        }
        Step::Key(key) => {
            out.push('[');
            write_string(out, key);
            out.push(']');
        }
    }
}

/// `$.beats[2].pose.hand.R[1]`. A very long path keeps its two ends.
fn render_path(path: &[Step<'_>]) -> String {
    const HEAD: usize = 8;
    const TAIL: usize = 24;
    let mut out = String::from("$");
    if path.len() <= HEAD + TAIL {
        for step in path {
            render_step(&mut out, step);
        }
        return out;
    }
    for step in path.iter().take(HEAD) {
        render_step(&mut out, step);
    }
    let _ = write!(out, " ...({} more steps)... ", path.len() - HEAD - TAIL);
    for step in path.iter().skip(path.len() - TAIL) {
        render_step(&mut out, step);
    }
    out
}

/// A short text for one side of a difference: the JSON itself when it is small.
fn brief(value: &Json) -> String {
    match value {
        Json::Float(number) if number.is_nan() => String::from("NaN"),
        Json::Float(number) if number.is_infinite() => String::from(if *number > 0.0 { "Infinity" } else { "-Infinity" }),
        Json::Str(text) if text.chars().count() > LONG_TEXT => {
            let head: String = text.chars().take(40).collect();
            let mut out = String::new();
            write_string(&mut out, &head);
            out.pop();
            let _ = write!(out, "...\" ({} characters)", text.chars().count());
            out
        }
        Json::Arr(items) => {
            let small = if items.len() <= 8 { Some(value.write()) } else { None };
            match small {
                Some(text) if text.len() <= 80 => text,
                _ => format!("[array of {}]", items.len()),
            }
        }
        Json::Obj(entries) => {
            let small = if entries.len() <= 8 { Some(value.write()) } else { None };
            match small {
                Some(text) if text.len() <= 80 => text,
                _ => format!("{{object of {} keys}}", entries.len()),
            }
        }
        _ => value.write(),
    }
}

/// The message for two long strings: where they part, and the text around that place on each side.
fn long_strings(place: &str, x: &str, y: &str) -> String {
    let at = x.chars().zip(y.chars()).take_while(|(p, q)| p == q).count();
    let from = at.saturating_sub(12);
    let window = |text: &str| {
        let piece: String = text.chars().skip(from).take(36).collect();
        let mut out = String::from(if from > 0 { "..." } else { "" });
        write_string(&mut out, &piece);
        if text.chars().count() > from + 36 {
            out.push_str("...");
        }
        out
    };
    let (len_x, len_y) = (x.chars().count(), y.chars().count());
    let lengths = if len_x == len_y { String::new() } else { format!(" (lengths {len_x} and {len_y})") };
    format!("{place}: strings differ at index {at}{lengths}: {} vs {}", window(x), window(y))
}

/// One line for a difference found by `find_difference`.
fn describe_difference(path: &[Step<'_>], finding: &Finding<'_>) -> String {
    let place = render_path(path);
    match finding {
        Finding::MissingRight => format!("{place}: missing on the right"),
        Finding::MissingLeft => format!("{place}: missing on the left"),
        Finding::ShortRight(l, r) => format!("{place}: missing on the right (array length {l} vs {r})"),
        Finding::ShortLeft(l, r) => format!("{place}: missing on the left (array length {l} vs {r})"),
        Finding::Values(a, b) => {
            if let (Json::Str(x), Json::Str(y)) = (a, b) {
                if x.chars().count() > LONG_TEXT || y.chars().count() > LONG_TEXT {
                    return long_strings(&place, x, y);
                }
            }
            let mut line = format!("{place}: {} vs {}", brief(a), brief(b));
            if let (Json::Int(whole), Json::Float(number)) | (Json::Float(number), Json::Int(whole)) = (a, b) {
                if *whole as f64 == *number {
                    line.push_str(" (an integer vs a float: same_loose calls these equal)");
                }
            }
            line
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The value
// ---------------------------------------------------------------------------------------------

impl Json {
    /// Reads one JSON value from `text`. Strict RFC 8259: no comments, no trailing commas, no
    /// single quotes, no leading zeros, no `NaN`/`Infinity`, nothing after the value. Accepted
    /// besides the grammar: a UTF-8 byte order mark at the very start. A whole number without `.`
    /// or an exponent that fits `i64` becomes `Int`; every other number becomes `Float`. An object
    /// key written twice keeps its first position and takes the last value. Nesting deeper than
    /// `MAX_DEPTH` is an error. Never panics.
    pub fn parse(text: &str) -> Result<Json, JsonError> {
        Parser::new(text).document()
    }

    /// Compact JSON with no spaces at all: `{"a":1,"b":[1,2.5,"x"],"c":null}`. A float always
    /// shows a `.` or an exponent, so it reads back as a float; NaN and the infinities become `null`.
    pub fn write(&self) -> String {
        let mut out = String::new();
        write_value(self, &mut out, false);
        out
    }

    /// The same value over several lines: two-space indent, `"key": value`, one element per line,
    /// `[]` and `{}` for the empty ones, no newline at the end.
    pub fn write_pretty(&self) -> String {
        let mut out = String::new();
        write_value(self, &mut out, true);
        out
    }

    /// Builds an object from `(key, value)` pairs, in the order given. As in parsed text, a key
    /// given twice keeps its first position and takes the last value.
    pub fn obj<'a>(pairs: impl IntoIterator<Item = (&'a str, Json)>) -> Json {
        let mut object = ObjectBuilder::new();
        for (key, value) in pairs {
            object.insert(key.to_string(), value);
        }
        Json::Obj(object.entries)
    }

    /// The value under `key` when this is an object that has it (the first one, should a
    /// hand-built object hold the key twice).
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(entries) => entries.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    /// The item at `index` when this is an array that long.
    pub fn at(&self, index: usize) -> Option<&Json> {
        match self {
            Json::Arr(items) => items.get(index),
            _ => None,
        }
    }

    /// The text of a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    /// An `Int`, or a `Float` that is a whole number inside the `i64` range.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Json::Int(whole) => Some(*whole),
            Json::Float(number) if number.fract() == 0.0 && *number >= -TWO_POW_63 && *number < TWO_POW_63 => Some(*number as i64),
            _ => None,
        }
    }

    /// A number as a float: an `Int` (rounded to the nearest float when it is huge) or a `Float`.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Int(whole) => Some(*whole as f64),
            Json::Float(number) => Some(*number),
            _ => None,
        }
    }

    /// The value of a `Bool`.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The items of an array.
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    /// The `(key, value)` pairs of an object, in written order.
    pub fn as_obj(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Obj(entries) => Some(entries),
            _ => None,
        }
    }

    /// True for `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }

    /// Structural equality in which the order of object keys does not matter. Array order does.
    /// `Int(1)` and `Float(1.0)` are different. Floats compare exactly, except that NaN equals NaN.
    pub fn same(&self, other: &Json) -> bool {
        find_difference(self, other, false).is_none()
    }

    /// Like `same`, but numbers compare by value: `Int(1)` equals `Float(1.0)`, and as soon as one
    /// side is a float the two are equal within 1e-9 relative, or 1e-12 absolute near zero. Two
    /// `Int`s still compare exactly.
    pub fn same_loose(&self, other: &Json) -> bool {
        find_difference(self, other, true).is_none()
    }

    /// `None` when the two are equal under `same` (`loose` false) or `same_loose` (`loose` true).
    /// Otherwise one line that names the first place they differ as a path from `$`, and how:
    ///
    /// ```text
    /// $.beats[2].pose.hand.R[1]: 0.5 vs 0.25
    /// $.layers: missing on the right
    /// $.extra: missing on the left
    /// $.xs[2]: missing on the right (array length 3 vs 2)
    /// $.name: "a" vs 3
    /// $.n: 1 vs 1.0 (an integer vs a float: same_loose calls these equal)
    /// $.text: strings differ at index 57: ..."the text around it" vs ..."on the other side"
    /// ```
    ///
    /// `self` is the left side. "First" follows the left document: array items by index, object
    /// keys in the left object's order, then keys only the right object has. A key that is not
    /// plain letters, digits, `_` or `-` is shown as `$["odd key"]`.
    pub fn first_difference(&self, other: &Json, loose: bool) -> Option<String> {
        find_difference(self, other, loose).map(|(path, finding)| describe_difference(&path, &finding))
    }
}

impl fmt::Display for Json {
    /// The same text as `write()`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.write())
    }
}

// ---------------------------------------------------------------------------------------------
// Dropping
// ---------------------------------------------------------------------------------------------

/// True for an array or object that holds at least one item.
fn has_items(value: &Json) -> bool {
    match value {
        Json::Arr(items) => !items.is_empty(),
        Json::Obj(entries) => !entries.is_empty(),
        _ => false,
    }
}

/// True when `value` holds an array or object that itself holds something.
fn holds_containers(value: &Json) -> bool {
    match value {
        Json::Arr(items) => items.iter().any(has_items),
        Json::Obj(entries) => entries.iter().any(|(_, item)| has_items(item)),
        _ => false,
    }
}

/// Moves every non-empty container inside `value` onto `pending`, leaving `null` in its place.
fn detach_containers(value: &mut Json, pending: &mut Vec<Json>) {
    match value {
        Json::Arr(items) => {
            for item in items.iter_mut() {
                if has_items(item) {
                    pending.push(std::mem::take(item));
                }
            }
        }
        Json::Obj(entries) => {
            for (_, item) in entries.iter_mut() {
                if has_items(item) {
                    pending.push(std::mem::take(item));
                }
            }
        }
        _ => {}
    }
}

impl Drop for Json {
    /// Takes a nested value apart with a work list, so that dropping a value 100 000 levels deep
    /// does not overflow the stack the way the compiler's own recursive drop would.
    fn drop(&mut self) {
        if !holds_containers(self) {
            return;
        }
        let mut pending: Vec<Json> = Vec::new();
        detach_containers(self, &mut pending);
        while let Some(mut value) = pending.pop() {
            detach_containers(&mut value, &mut pending);
            // `value` is dropped here holding no container with anything in it, so its own drop stops at once.
        }
    }
}
