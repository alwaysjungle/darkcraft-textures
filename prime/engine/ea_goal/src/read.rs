//! The reader: source text to forms (data). GOAL.md section 1.1 is the contract.

use std::rc::Rc;

use crate::value::{Error, ErrorKind, Pos, Symbol, Value};

/// One top-level form with where it sits in the source text.
pub struct Form {
    pub value: Value,
    pub pos: Pos,
    /// Byte range of the form's text, for keeping definitions as they were written.
    pub start: usize,
    pub end: usize,
}

/// Forms may nest this deep. Deeper text is refused instead of risking the native stack.
const MAX_DEPTH: usize = 200;

struct Reader<'a> {
    src: &'a str,
    i: usize,
    line: u32,
    col: u32,
    file: u16,
}

/// Reads every form in the text.
pub fn read_all(src: &str, file: u16) -> Result<Vec<Form>, Error> {
    let mut r = Reader { src, i: 0, line: 1, col: 1, file };
    if r.src.starts_with('\u{feff}') {
        r.i = '\u{feff}'.len_utf8();
    }
    let mut out = Vec::new();
    loop {
        r.skip_blank()?;
        if r.peek().is_none() {
            return Ok(out);
        }
        let (start, pos) = (r.i, r.pos());
        let value = r.form(0)?;
        out.push(Form { value, pos, start, end: r.i });
    }
}

fn is_delimiter(c: char) -> bool {
    c.is_whitespace() || matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '"' | ';' | '\'' | '`' | ',')
}

impl<'a> Reader<'a> {
    fn pos(&self) -> Pos {
        Pos { line: self.line, col: self.col, file: self.file }
    }

    fn peek(&self) -> Option<char> {
        self.src[self.i..].chars().next()
    }

    fn peek2(&self) -> Option<char> {
        let mut it = self.src[self.i..].chars();
        it.next();
        it.next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.i += c.len_utf8();
        if c == '\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        Some(c)
    }

    fn fail(&self, pos: Pos, message: impl Into<String>) -> Error {
        Error::new(ErrorKind::Read, message).at(pos)
    }

    fn skip_blank(&mut self) -> Result<(), Error> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some(';') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                Some('#') if self.peek2() == Some('|') => {
                    let open = self.pos();
                    self.bump();
                    self.bump();
                    loop {
                        match self.bump() {
                            Some('|') if self.peek() == Some('#') => {
                                self.bump();
                                break;
                            }
                            Some(_) => {}
                            None => return Err(self.fail(open, "this block comment #| is never closed with |#")),
                        }
                    }
                }
                _ => return Ok(()),
            }
        }
    }

    fn form(&mut self, depth: usize) -> Result<Value, Error> {
        self.skip_blank()?;
        let pos = self.pos();
        if depth > MAX_DEPTH {
            return Err(self.fail(pos, format!("forms are nested deeper than {MAX_DEPTH}")));
        }
        let c = match self.peek() {
            Some(c) => c,
            None => return Err(self.fail(pos, "the text ends where a form was expected")),
        };
        match c {
            '(' => {
                self.bump();
                self.list(pos, depth)
            }
            '[' => {
                self.bump();
                let items = self.until(']', '[', pos, depth)?;
                Ok(Value::vec(items))
            }
            '{' => {
                self.bump();
                self.map(pos, depth)
            }
            ')' | ']' | '}' => Err(self.fail(pos, format!("unexpected {c}: nothing is open here"))),
            '\'' => {
                self.bump();
                self.wrap("quote", pos, depth)
            }
            '`' => {
                self.bump();
                self.wrap("quasiquote", pos, depth)
            }
            ',' => {
                self.bump();
                if self.peek() == Some('@') {
                    self.bump();
                    self.wrap("unquote-splicing", pos, depth)
                } else {
                    self.wrap("unquote", pos, depth)
                }
            }
            '"' => {
                self.bump();
                self.string(pos)
            }
            '#' if self.peek2() == Some('\\') => {
                self.bump();
                self.bump();
                self.character(pos)
            }
            _ => self.atom(pos),
        }
    }

    fn wrap(&mut self, head: &str, pos: Pos, depth: usize) -> Result<Value, Error> {
        self.skip_blank()?;
        if self.peek().is_none() {
            return Err(self.fail(pos, format!("nothing follows this {head} mark")));
        }
        let inner = self.form(depth + 1)?;
        Ok(Value::cons_at(Value::sym(head), Value::cons_at(inner, Value::Empty, pos), pos))
    }

    /// Reads forms up to the closing bracket `close`.
    fn until(&mut self, close: char, open: char, open_pos: Pos, depth: usize) -> Result<Vec<Value>, Error> {
        let mut items = Vec::new();
        loop {
            self.skip_blank()?;
            match self.peek() {
                None => return Err(self.fail(open_pos, format!("this {open} is never closed"))),
                Some(c) if c == close => {
                    self.bump();
                    return Ok(items);
                }
                Some(c @ (')' | ']' | '}')) => {
                    let here = self.pos();
                    return Err(self.fail(here, format!("found {c} where {close} was expected to close the {open} at line {}, col {}", open_pos.line, open_pos.col)));
                }
                Some(_) => items.push(self.form(depth + 1)?),
            }
        }
    }

    fn list(&mut self, open_pos: Pos, depth: usize) -> Result<Value, Error> {
        let mut items: Vec<Value> = Vec::new();
        let mut tail = Value::Empty;
        loop {
            self.skip_blank()?;
            match self.peek() {
                None => return Err(self.fail(open_pos, "this ( is never closed")),
                Some(')') => {
                    self.bump();
                    break;
                }
                Some(c @ (']' | '}')) => {
                    let here = self.pos();
                    return Err(self.fail(here, format!("found {c} where ) was expected to close the ( at line {}, col {}", open_pos.line, open_pos.col)));
                }
                Some('.') if self.peek2().is_none_or(is_delimiter) => {
                    let dot = self.pos();
                    self.bump();
                    if items.is_empty() {
                        return Err(self.fail(dot, "a dot needs a form before it: (a . b)"));
                    }
                    tail = self.form(depth + 1)?;
                    self.skip_blank()?;
                    if self.peek() != Some(')') {
                        let here = self.pos();
                        return Err(self.fail(here, "exactly one form may follow the dot: (a . b)"));
                    }
                    self.bump();
                    break;
                }
                Some(_) => items.push(self.form(depth + 1)?),
            }
        }
        let mut out = tail;
        for item in items.into_iter().rev() {
            out = Value::cons_at(item, out, open_pos);
        }
        Ok(out)
    }

    fn map(&mut self, open_pos: Pos, depth: usize) -> Result<Value, Error> {
        let mut entries: Vec<(Rc<str>, Value)> = Vec::new();
        loop {
            self.skip_blank()?;
            let key_pos = self.pos();
            match self.peek() {
                None => return Err(self.fail(open_pos, "this { is never closed")),
                Some('}') => {
                    self.bump();
                    return Ok(Value::map(entries));
                }
                Some(c @ (')' | ']')) => {
                    return Err(self.fail(key_pos, format!("found {c} where }} was expected to close the {{ at line {}, col {}", open_pos.line, open_pos.col)));
                }
                Some(_) => {}
            }
            let key = self.form(depth + 1)?;
            let name: Rc<str> = match &key {
                Value::Key(s) => s.name(),
                Value::Str(s) => s.clone(),
                other => {
                    return Err(self
                        .fail(key_pos, format!("a map key must be a keyword or a string written out, not {}", other.describe()))
                        .with_hint("for a computed key use (hash-map key value ...) or (assoc m key value)"));
                }
            };
            self.skip_blank()?;
            if matches!(self.peek(), None | Some('}')) {
                return Err(self.fail(key_pos, format!("the map key {key} has no value")));
            }
            let value = self.form(depth + 1)?;
            if entries.iter().any(|(k, _)| *k == name) {
                return Err(self.fail(key_pos, format!("the map key {key} appears twice")));
            }
            entries.push((name, value));
        }
    }

    fn string(&mut self, open_pos: Pos) -> Result<Value, Error> {
        let mut out = String::new();
        loop {
            let here = self.pos();
            match self.bump() {
                None => return Err(self.fail(open_pos, "this string is never closed")),
                Some('"') => return Ok(Value::string(out)),
                Some('\\') => match self.bump() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('0') => out.push('\0'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some('c') => {
                        let code = self.hex(2, here)?;
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    }
                    Some('u') => {
                        let mut code = self.hex(4, here)?;
                        if (0xD800..0xDC00).contains(&code) {
                            if self.peek() == Some('\\') && self.peek2() == Some('u') {
                                self.bump();
                                self.bump();
                                let low = self.hex(4, here)?;
                                if (0xDC00..0xE000).contains(&low) {
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                } else {
                                    return Err(self.fail(here, "a \\u high surrogate must be followed by a low surrogate"));
                                }
                            } else {
                                return Err(self.fail(here, "a \\u high surrogate must be followed by a low surrogate"));
                            }
                        }
                        match char::from_u32(code) {
                            Some(c) => out.push(c),
                            None => return Err(self.fail(here, "this \\u escape is not a character")),
                        }
                    }
                    Some(c) => {
                        return Err(self
                            .fail(here, format!("unknown string escape \\{c}"))
                            .with_hint("the escapes are \\n \\t \\r \\0 \\\\ \\\" \\uXXXX \\cXX; write \\\\ for a backslash"));
                    }
                    None => return Err(self.fail(open_pos, "this string is never closed")),
                },
                Some(c) => out.push(c),
            }
        }
    }

    fn hex(&mut self, digits: usize, pos: Pos) -> Result<u32, Error> {
        let mut code = 0u32;
        for _ in 0..digits {
            match self.peek().and_then(|c| c.to_digit(16)) {
                Some(d) => {
                    self.bump();
                    code = code * 16 + d;
                }
                None => return Err(self.fail(pos, format!("this escape needs {digits} hex digits"))),
            }
        }
        Ok(code)
    }

    fn character(&mut self, pos: Pos) -> Result<Value, Error> {
        match self.bump() {
            None => Err(self.fail(pos, "#\\ needs a character after it")),
            Some('\\') => match self.peek() {
                Some('n') => {
                    self.bump();
                    Ok(Value::Int(10))
                }
                Some('s') => {
                    self.bump();
                    Ok(Value::Int(32))
                }
                Some('t') => {
                    self.bump();
                    Ok(Value::Int(9))
                }
                _ => Ok(Value::Int('\\' as i64)),
            },
            Some(c) => Ok(Value::Int(c as i64)),
        }
    }

    fn atom(&mut self, pos: Pos) -> Result<Value, Error> {
        let start = self.i;
        while let Some(c) = self.peek() {
            if is_delimiter(c) {
                break;
            }
            self.bump();
        }
        let tok = &self.src[start..self.i];
        match tok {
            "#t" => return Ok(Value::Bool(true)),
            "#f" => return Ok(Value::Bool(false)),
            "nil" => return Ok(Value::Nil),
            _ => {}
        }
        if let Some(digits) = tok.strip_prefix("#x").or_else(|| tok.strip_prefix("#X")) {
            return match i64::from_str_radix(digits, 16) {
                Ok(n) if !digits.starts_with(['+', '-']) => Ok(Value::Int(n)),
                _ => Err(self.fail(pos, format!("{tok} is not a hex integer that fits in 64 bits (the largest is #x7fffffffffffffff)"))),
            };
        }
        if let Some(digits) = tok.strip_prefix("#b").or_else(|| tok.strip_prefix("#B")) {
            return match i64::from_str_radix(digits, 2) {
                Ok(n) if !digits.starts_with(['+', '-']) => Ok(Value::Int(n)),
                _ => Err(self.fail(pos, format!("{tok} is not a binary integer that fits in 64 bits (63 digits at most)"))),
            };
        }
        if let Some(number) = parse_number(tok) {
            return number.map_err(|m| self.fail(pos, m));
        }
        if let Some(name) = tok.strip_prefix(':') {
            if name.is_empty() {
                return Err(self.fail(pos, "a keyword needs a name after the colon"));
            }
            return Ok(Value::Key(Symbol::new(name)));
        }
        Ok(Value::Sym(Symbol::new(tok)))
    }
}

/// `None` when the token is not a number at all (it is then a symbol such as `1+` or `-`).
pub fn parse_number(tok: &str) -> Option<Result<Value, String>> {
    let body = tok.strip_prefix('-').or_else(|| tok.strip_prefix('+')).unwrap_or(tok);
    if body.is_empty() {
        return None;
    }
    if body.bytes().all(|b| b.is_ascii_digit()) {
        let text = tok.strip_prefix('+').unwrap_or(tok);
        return Some(text.parse::<i64>().map(Value::Int).map_err(|_| format!("the integer {tok} does not fit in 64 bits")));
    }
    // float: digits [. digits] [e [sign] digits], with at least one digit before the exponent
    let bytes = body.as_bytes();
    let mut i = 0;
    let mut mantissa_digits = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        mantissa_digits += 1;
    }
    let mut is_float = false;
    if i < bytes.len() && bytes[i] == b'.' {
        is_float = true;
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            mantissa_digits += 1;
        }
    }
    if mantissa_digits == 0 {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j == exp_start {
            return None;
        }
        is_float = true;
        i = j;
    }
    if i != bytes.len() || !is_float {
        return None;
    }
    let text = tok.strip_prefix('+').unwrap_or(tok);
    Some(match text.parse::<f64>() {
        Ok(f) if f.is_finite() => Ok(Value::Float(f)),
        _ => Err(format!("the number {tok} is too large for a float")),
    })
}
