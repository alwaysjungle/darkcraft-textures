//! Values of the Lisp: what a form evaluates to, how values print, compare and are stored.
//!
//! Lists are real pairs, vectors and maps are immutable and shared, symbols are interned per thread.
//! Dropping never recurses deeply: children of a dying container go through a queue, so a list of a
//! million pairs or a value nested a million deep cannot overflow the stack.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use crate::host::HostErrorKind;
use crate::node::LambdaDef;

// ---------------------------------------------------------------------------------------------
// Symbols
// ---------------------------------------------------------------------------------------------

/// An interned name. Two symbols are the same name exactly when their numbers are equal.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Symbol(pub u32);

struct Interner {
    names: Vec<Rc<str>>,
    ids: HashMap<Rc<str>, u32>,
    fresh: u64,
}

thread_local! {
    static INTERNER: RefCell<Interner> = RefCell::new(Interner { names: Vec::new(), ids: HashMap::new(), fresh: 0 });
}

impl Symbol {
    /// The symbol with this name (made on first use).
    pub fn new(name: &str) -> Symbol {
        INTERNER.with(|i| {
            let mut i = i.borrow_mut();
            if let Some(&id) = i.ids.get(name) {
                return Symbol(id);
            }
            let id = i.names.len() as u32;
            let rc: Rc<str> = Rc::from(name);
            i.names.push(rc.clone());
            i.ids.insert(rc, id);
            Symbol(id)
        })
    }

    /// The symbol's name.
    pub fn name(self) -> Rc<str> {
        INTERNER.with(|i| i.borrow().names[self.0 as usize].clone())
    }

    /// A symbol that no source text has produced so far: `<prefix>__<n>`.
    pub fn fresh(prefix: &str) -> Symbol {
        loop {
            let name = INTERNER.with(|i| {
                let mut i = i.borrow_mut();
                i.fresh += 1;
                format!("{}__{}", prefix, i.fresh)
            });
            let known = INTERNER.with(|i| i.borrow().ids.contains_key(name.as_str()));
            if !known {
                return Symbol::new(&name);
            }
        }
    }

    /// How many symbols exist (global tables are indexed by symbol number).
    pub fn count() -> usize {
        INTERNER.with(|i| i.borrow().names.len())
    }
}

impl fmt::Debug for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name())
    }
}

// ---------------------------------------------------------------------------------------------
// Positions and errors
// ---------------------------------------------------------------------------------------------

/// Where a form starts in its source text. `line` 0 means unknown. `file` indexes the interpreter's file table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
    pub file: u16,
}

impl Pos {
    pub const NONE: Pos = Pos { line: 0, col: 0, file: 0 };

    pub fn known(self) -> bool {
        self.line != 0
    }
}

/// What kind of failure an `Error` is. `word()` is the text used in error maps and in JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The text could not be read (unbalanced brackets, bad number, bad escape).
    Read,
    /// A special form is malformed.
    Syntax,
    /// A name has no value.
    Unbound,
    /// A value of the wrong kind was given.
    Type,
    /// Wrong number of arguments, or an unknown named argument.
    Arity,
    /// A value is out of range: bad index, missing key, division by zero, overflow, too large.
    Value,
    /// Raised by the program itself: `error`, `raise`, `assert`.
    User,
    /// The step budget, the depth limit or a size limit was passed. Cannot be caught.
    Limit,
    /// Not a failure: a process changed state or ended, so the handler that was running is abandoned.
    /// Cannot be caught, and is never shown to the user.
    Control,
    /// A fault inside the interpreter.
    Internal,
    /// An engine call failed.
    Host(HostErrorKind),
}

impl ErrorKind {
    pub fn word(self) -> &'static str {
        match self {
            ErrorKind::Read => "read",
            ErrorKind::Syntax => "syntax",
            ErrorKind::Unbound => "unbound",
            ErrorKind::Type => "type",
            ErrorKind::Arity => "arity",
            ErrorKind::Value => "value",
            ErrorKind::User => "user",
            ErrorKind::Limit => "limit",
            ErrorKind::Control => "control",
            ErrorKind::Internal => "internal",
            ErrorKind::Host(k) => k.word(),
        }
    }
}

/// A failed read, compile or evaluation.
#[derive(Clone, Debug)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
    /// What to do about it, when the interpreter (or the engine) knows.
    pub hint: Option<String>,
    /// 1-based position of the form that failed; 0 when unknown.
    pub line: u32,
    pub col: u32,
    pub file: Option<Rc<str>>,
    /// Index of the source file in the interpreter's file table (0 = unknown); resolved into `file`.
    pub file_id: u16,
    /// The engine's JSON-RPC error code, for a failed engine call.
    pub code: Option<i64>,
    /// The engine method that failed.
    pub method: Option<Rc<str>>,
    /// The functions that were running, innermost first.
    pub trace: Vec<Rc<str>>,
    /// Extra keys given to `raise`.
    pub data: Option<Value>,
}

impl Error {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Error {
        Error { kind, message: message.into(), hint: None, line: 0, col: 0, file: None, file_id: 0, code: None, method: None, trace: Vec::new(), data: None }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Error {
        let hint = hint.into();
        if !hint.is_empty() {
            self.hint = Some(hint);
        }
        self
    }

    /// Sets the position unless one is already known (the innermost form wins).
    pub fn at(mut self, pos: Pos) -> Error {
        if self.line == 0 && pos.known() {
            self.line = pos.line;
            self.col = pos.col;
            self.file_id = pos.file;
        }
        self
    }

    /// Sets the position, replacing one that is already there.
    pub fn set_pos(&mut self, pos: Pos) {
        if pos.known() {
            self.line = pos.line;
            self.col = pos.col;
            self.file_id = pos.file;
            self.file = None;
        }
    }

    /// The kind as the word used in error maps: `read`, `syntax`, `unbound`, ...
    pub fn kind_word(&self) -> &'static str {
        self.kind.word()
    }

    /// True for errors that `try` may catch.
    pub fn catchable(&self) -> bool {
        !matches!(self.kind, ErrorKind::Limit | ErrorKind::Control)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line != 0 {
            if let Some(file) = &self.file {
                write!(f, "{}: ", file)?;
            }
            write!(f, "line {}, col {}: ", self.line, self.col)?;
        }
        write!(f, "{}", self.message)?;
        if let Some(code) = self.code {
            write!(f, " (code {code})")?;
        }
        if let Some(hint) = &self.hint {
            write!(f, " [hint: {hint}]")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

pub fn err_type(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Type, message)
}

pub fn err_value(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Value, message)
}

pub fn err_arity(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Arity, message)
}

pub fn err_syntax(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Syntax, message)
}

pub fn err_limit(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Limit, message)
}

// ---------------------------------------------------------------------------------------------
// Values
// ---------------------------------------------------------------------------------------------

/// One cell of a list.
pub struct Pair {
    pub car: Value,
    pub cdr: Value,
    pub pos: Pos,
    /// How many cells the chain has from this one to its end, and (top bit) whether it ends in `()`.
    /// Kept in every cell so that the length of a list is known at once.
    meta: u32,
}

const PROPER: u32 = 1 << 31;

impl Pair {
    fn new(car: Value, cdr: Value, pos: Pos) -> Pair {
        let meta = match &cdr {
            Value::Empty => PROPER | 1,
            Value::Pair(next) => (next.meta & PROPER) | ((next.meta & !PROPER).saturating_add(1)).min(PROPER - 1),
            _ => 1,
        };
        Pair { car, cdr, pos, meta }
    }

    /// The number of cells from this one to the end of the chain.
    pub fn len(&self) -> usize {
        (self.meta & !PROPER) as usize
    }

    /// True when the chain ends in `()`: a proper list.
    pub fn proper(&self) -> bool {
        self.meta & PROPER != 0
    }
}

/// The elements of a vector.
#[derive(Clone)]
pub struct VecObj(pub Vec<Value>);

/// The entries of a map, in the order they were added. Keys are plain strings (a keyword without its colon).
#[derive(Clone)]
pub struct MapObj(pub Vec<(Rc<str>, Value)>);

/// A function made by `lambda` or `defun`: its code plus the variables around it.
pub struct Closure {
    pub def: Rc<LambdaDef>,
    pub env: Env,
}

/// The signature of a built-in function written in Rust.
pub type NativeFn = fn(&mut crate::Interp, &[Value]) -> Result<Value, Error>;

/// What a built-in does when called.
#[derive(Clone, Copy)]
pub enum NativeKind {
    /// An ordinary function of its arguments.
    Plain(NativeFn),
    /// An operation only the evaluator itself can carry out (calling back into Lisp, engine calls, ...).
    Op(Op),
}

/// The evaluator-level operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Apply,
    Eval,
    Engine,
    Suspend,
}

/// A built-in function.
pub struct Native {
    pub name: &'static str,
    /// The call shape shown by `(help 'name)`, for example `(seek x target step)`.
    pub sig: &'static str,
    pub doc: &'static str,
    pub min: u16,
    /// `u16::MAX` means any number of arguments.
    pub max: u16,
    pub kind: NativeKind,
}

impl Native {
    /// A built-in made by a host program (see `Interp::add_native`). `max` may be `MANY`.
    pub const fn new(name: &'static str, sig: &'static str, doc: &'static str, min: u16, max: u16, f: NativeFn) -> Native {
        Native { name, sig, doc, min, max, kind: NativeKind::Plain(f) }
    }
}

/// "Any number of arguments" for `Native::max`.
pub const MANY: u16 = u16::MAX;

/// A Lisp value. Cloning is cheap: containers are shared, never copied.
#[derive(Clone)]
pub enum Value {
    /// `nil`: nothing. JSON `null`. False in a test.
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<str>),
    Sym(Symbol),
    /// `:name`. The symbol holds the name without the colon.
    Key(Symbol),
    /// `()`, the empty list.
    Empty,
    Pair(Rc<Pair>),
    Vec(Rc<VecObj>),
    Map(Rc<MapObj>),
    Func(Rc<Closure>),
    Macro(Rc<Closure>),
    Native(&'static Native),
    /// Internal: an optional parameter that was not supplied. Never seen by programs.
    Unset,
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(Rc::from(s))
    }

    pub fn string(s: String) -> Value {
        Value::Str(Rc::from(s))
    }

    pub fn sym(name: &str) -> Value {
        Value::Sym(Symbol::new(name))
    }

    pub fn key(name: &str) -> Value {
        Value::Key(Symbol::new(name))
    }

    pub fn vec(items: Vec<Value>) -> Value {
        Value::Vec(Rc::new(VecObj(items)))
    }

    pub fn map(entries: Vec<(Rc<str>, Value)>) -> Value {
        Value::Map(Rc::new(MapObj(entries)))
    }

    pub fn cons(car: Value, cdr: Value) -> Value {
        Value::Pair(Rc::new(Pair::new(car, cdr, Pos::NONE)))
    }

    pub fn cons_at(car: Value, cdr: Value, pos: Pos) -> Value {
        Value::Pair(Rc::new(Pair::new(car, cdr, pos)))
    }

    /// A proper list of these items.
    pub fn list(items: Vec<Value>) -> Value {
        Value::list_with_tail(items, Value::Empty)
    }

    pub fn list_with_tail(items: Vec<Value>, tail: Value) -> Value {
        let mut out = tail;
        for item in items.into_iter().rev() {
            out = Value::cons(item, out);
        }
        out
    }

    /// Only `#f` and `nil` are false.
    pub fn truthy(&self) -> bool {
        !matches!(self, Value::Bool(false) | Value::Nil)
    }

    pub fn is_seq(&self) -> bool {
        matches!(self, Value::Empty | Value::Pair(_) | Value::Vec(_))
    }

    /// The word `type-of` answers with.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Nil => "nil",
            Value::Bool(_) => "boolean",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::Str(_) => "string",
            Value::Sym(_) => "symbol",
            Value::Key(_) => "keyword",
            Value::Empty | Value::Pair(_) => "list",
            Value::Vec(_) => "vector",
            Value::Map(_) => "map",
            Value::Func(_) | Value::Native(_) => "function",
            Value::Macro(_) => "macro",
            Value::Unset => "unset",
        }
    }

    /// A short description of this value for error messages: its kind and a clipped print.
    pub fn describe(&self) -> String {
        let text = self.to_string();
        let shown: String = if text.chars().count() > 60 { text.chars().take(57).collect::<String>() + "..." } else { text };
        match self {
            Value::Nil => String::from("nil"),
            Value::Bool(_) => shown,
            _ => format!("{} {}", article(self.type_name()), shown),
        }
    }

    /// The position of the form, when this value is a list read from source.
    pub fn pos(&self) -> Pos {
        match self {
            Value::Pair(p) => p.pos,
            _ => Pos::NONE,
        }
    }

    /// The elements of a proper list or a vector. `None` for anything else (including a dotted list).
    pub fn seq_items(&self) -> Option<Vec<Value>> {
        match self {
            Value::Empty => Some(Vec::new()),
            Value::Vec(v) => Some(v.0.clone()),
            Value::Pair(_) => {
                let mut out = Vec::new();
                let mut cur = self;
                loop {
                    match cur {
                        Value::Pair(p) => {
                            out.push(p.car.clone());
                            cur = &p.cdr;
                        }
                        Value::Empty => return Some(out),
                        _ => return None,
                    }
                }
            }
            _ => None,
        }
    }

    /// The number of elements of a proper list or vector.
    pub fn seq_len(&self) -> Option<usize> {
        match self {
            Value::Empty => Some(0),
            Value::Vec(v) => Some(v.0.len()),
            Value::Pair(p) => if p.proper() { Some(p.len()) } else { None },
            _ => None,
        }
    }

    /// Builds a sequence of the same kind as `like` (a vector for a vector, otherwise a list).
    pub fn seq_like(like: &Value, items: Vec<Value>) -> Value {
        match like {
            Value::Vec(_) => Value::vec(items),
            _ => Value::list(items),
        }
    }

    /// The name of a symbol, keyword or string, for use as a map key.
    pub fn key_name(&self) -> Option<Rc<str>> {
        match self {
            Value::Key(s) | Value::Sym(s) => Some(s.name()),
            Value::Str(s) => Some(s.clone()),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }
}

fn article(word: &str) -> String {
    let an = matches!(word.as_bytes().first(), Some(b'a' | b'e' | b'i' | b'o' | b'u'));
    format!("{} {}", if an { "an" } else { "a" }, word)
}

impl MapObj {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| &**k == key).map(|(_, v)| v)
    }

    pub fn position(&self, key: &str) -> Option<usize> {
        self.0.iter().position(|(k, _)| &**k == key)
    }
}

// ---------------------------------------------------------------------------------------------
// Dropping without recursion
// ---------------------------------------------------------------------------------------------

thread_local! {
    static DROP_QUEUE: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
    static DROP_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

/// Hands a child of a dying container to the drop queue when the child would die too, so that
/// nesting depth never becomes native stack depth.
fn defer_drop(v: Value) {
    let last = match &v {
        Value::Pair(r) => Rc::strong_count(r) == 1,
        Value::Vec(r) => Rc::strong_count(r) == 1,
        Value::Map(r) => Rc::strong_count(r) == 1,
        Value::Func(r) | Value::Macro(r) => Rc::strong_count(r) == 1,
        _ => false,
    };
    if !last {
        return;
    }
    let mut v = Some(v);
    let queued = DROP_QUEUE.try_with(|q| q.borrow_mut().push(v.take().expect("value present"))).is_ok();
    if !queued {
        return; // thread is shutting down: the value in `v` drops the ordinary way
    }
    let start = DROP_ACTIVE.try_with(|a| !a.replace(true)).unwrap_or(false);
    if start {
        loop {
            let next = DROP_QUEUE.try_with(|q| q.borrow_mut().pop()).ok().flatten();
            match next {
                Some(x) => drop(x),
                None => break,
            }
        }
        let _ = DROP_ACTIVE.try_with(|a| a.set(false));
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        defer_drop(std::mem::replace(&mut self.car, Value::Nil));
        defer_drop(std::mem::replace(&mut self.cdr, Value::Nil));
    }
}

impl Drop for VecObj {
    fn drop(&mut self) {
        for v in self.0.drain(..) {
            defer_drop(v);
        }
    }
}

impl Drop for MapObj {
    fn drop(&mut self) {
        for (_, v) in self.0.drain(..) {
            defer_drop(v);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Environments
// ---------------------------------------------------------------------------------------------

/// A set of local variables, with the set around it.
#[derive(Clone)]
pub struct Env(Rc<EnvData>);

pub struct EnvData {
    vars: RefCell<Vec<(Symbol, Value)>>,
    parent: Option<Env>,
}

impl Drop for EnvData {
    fn drop(&mut self) {
        for (_, v) in self.vars.get_mut().drain(..) {
            defer_drop(v);
        }
    }
}

impl Env {
    /// The outermost local scope: it holds nothing and has no parent. Globals live in the interpreter.
    pub fn top() -> Env {
        Env(Rc::new(EnvData { vars: RefCell::new(Vec::new()), parent: None }))
    }

    pub fn child(&self) -> Env {
        Env(Rc::new(EnvData { vars: RefCell::new(Vec::new()), parent: Some(self.clone()) }))
    }

    pub fn child_with(&self, vars: Vec<(Symbol, Value)>) -> Env {
        Env(Rc::new(EnvData { vars: RefCell::new(vars), parent: Some(self.clone()) }))
    }

    /// Adds a variable to this scope (a later one with the same name hides an earlier one).
    pub fn define(&self, name: Symbol, value: Value) {
        self.0.vars.borrow_mut().push((name, value));
    }

    pub fn lookup(&self, name: Symbol) -> Option<Value> {
        let mut cur = self;
        loop {
            {
                let vars = cur.0.vars.borrow();
                if let Some((_, v)) = vars.iter().rev().find(|(n, _)| *n == name) {
                    return Some(v.clone());
                }
            }
            match &cur.0.parent {
                Some(p) => cur = p,
                None => return None,
            }
        }
    }

    /// Changes an existing local variable. False when no scope has it.
    pub fn set(&self, name: Symbol, value: Value) -> bool {
        let mut cur = self;
        loop {
            {
                let mut vars = cur.0.vars.borrow_mut();
                if let Some(slot) = vars.iter_mut().rev().find(|(n, _)| *n == name) {
                    let old = std::mem::replace(&mut slot.1, value);
                    drop(vars);
                    drop(old);
                    return true;
                }
            }
            match &cur.0.parent {
                Some(p) => cur = p,
                None => return false,
            }
        }
    }

    /// Puts `value` in an existing local variable and gives back what was there. `None` when no scope has it.
    pub fn swap(&self, name: Symbol, value: Value) -> Option<Value> {
        let mut cur = self;
        loop {
            {
                let mut vars = cur.0.vars.borrow_mut();
                if let Some(slot) = vars.iter_mut().rev().find(|(n, _)| *n == name) {
                    return Some(std::mem::replace(&mut slot.1, value));
                }
            }
            match &cur.0.parent {
                Some(p) => cur = p,
                None => return None,
            }
        }
    }

    /// The names visible from here, innermost first (for "did you mean" hints).
    pub fn names(&self) -> Vec<Symbol> {
        let mut out = Vec::new();
        let mut cur = self;
        loop {
            out.extend(cur.0.vars.borrow().iter().map(|(n, _)| *n));
            match &cur.0.parent {
                Some(p) => cur = p,
                None => return out,
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Equality
// ---------------------------------------------------------------------------------------------

/// The equality behind `=`: numbers by value, text by content, sequences and maps by content.
pub fn equal(a: &Value, b: &Value) -> bool {
    equal_at(a, b, 0)
}

fn int_float_equal(i: i64, f: f64) -> bool {
    f.fract() == 0.0 && f.abs() < 9.3e18 && (f as i64) == i
}

fn equal_at(a: &Value, b: &Value, depth: usize) -> bool {
    if depth > 512 {
        return false;
    }
    match (a, b) {
        (Value::Nil, Value::Nil) | (Value::Empty, Value::Empty) | (Value::Unset, Value::Unset) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Int(x), Value::Float(y)) | (Value::Float(y), Value::Int(x)) => int_float_equal(*x, *y),
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Sym(x), Value::Sym(y)) | (Value::Key(x), Value::Key(y)) => x == y,
        (Value::Func(x), Value::Func(y)) | (Value::Macro(x), Value::Macro(y)) => Rc::ptr_eq(x, y),
        (Value::Native(x), Value::Native(y)) => std::ptr::eq(*x, *y),
        (Value::Map(x), Value::Map(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            x.0.len() == y.0.len() && x.0.iter().all(|(k, v)| y.get(k).is_some_and(|w| equal_at(v, w, depth + 1)))
        }
        (Value::Vec(x), Value::Vec(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            x.0.len() == y.0.len() && x.0.iter().zip(y.0.iter()).all(|(v, w)| equal_at(v, w, depth + 1))
        }
        (Value::Pair(_) | Value::Empty | Value::Vec(_), Value::Pair(_) | Value::Empty | Value::Vec(_)) => seq_equal(a, b, depth),
        _ => false,
    }
}

/// Walks two sequences (lists, vectors, dotted lists) side by side without recursing on the tail.
fn seq_equal(a: &Value, b: &Value, depth: usize) -> bool {
    enum Cur<'a> {
        List(&'a Value),
        Vec(&'a [Value]),
    }
    fn cursor(v: &Value) -> Cur<'_> {
        match v {
            Value::Vec(x) => Cur::Vec(&x.0),
            other => Cur::List(other),
        }
    }
    // Next element, or Err(tail) when the sequence ends (tail is Empty for a proper end).
    fn next<'a>(c: &mut Cur<'a>) -> Result<&'a Value, Option<&'a Value>> {
        match c {
            Cur::Vec(items) => match items.split_first() {
                Some((first, rest)) => {
                    *items = rest;
                    Ok(first)
                }
                None => Err(None),
            },
            Cur::List(v) => match *v {
                Value::Pair(p) => {
                    *v = &p.cdr;
                    Ok(&p.car)
                }
                Value::Empty => Err(None),
                other => Err(Some(other)),
            },
        }
    }
    let (mut ca, mut cb) = (cursor(a), cursor(b));
    loop {
        match (next(&mut ca), next(&mut cb)) {
            (Ok(x), Ok(y)) => {
                if !equal_at(x, y, depth + 1) {
                    return false;
                }
            }
            (Err(None), Err(None)) => return true,
            (Err(Some(x)), Err(Some(y))) => return equal_at(x, y, depth + 1),
            _ => return false,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Printing
// ---------------------------------------------------------------------------------------------

/// The text of a float: always with a `.` or an exponent, shortest form that reads back the same.
pub fn float_text(f: f64) -> String {
    if f.is_nan() {
        String::from("nan")
    } else if f.is_infinite() {
        String::from(if f > 0.0 { "+inf" } else { "-inf" })
    } else {
        format!("{f:?}")
    }
}

/// True when a map key can be printed as `:key` and read back as the same key.
pub fn plain_key(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(':') && name.chars().all(|c| !c.is_whitespace() && !matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '"' | ';' | '\'' | '`' | ','))
}

/// Writes a string literal with its quotes and escapes.
pub fn write_string_literal(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\c{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Appends the printed form of a value. `quote_top` false prints a top-level string without quotes.
pub fn write_value(out: &mut String, v: &Value, depth: usize) {
    if depth > 200 {
        out.push_str("...");
        return;
    }
    match v {
        Value::Nil => out.push_str("nil"),
        Value::Bool(true) => out.push_str("#t"),
        Value::Bool(false) => out.push_str("#f"),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Float(f) => out.push_str(&float_text(*f)),
        Value::Str(s) => write_string_literal(out, s),
        Value::Sym(s) => out.push_str(&s.name()),
        Value::Key(s) => {
            out.push(':');
            out.push_str(&s.name());
        }
        Value::Empty => out.push_str("()"),
        Value::Pair(_) => {
            out.push('(');
            let mut cur = v;
            let mut first = true;
            loop {
                match cur {
                    Value::Pair(p) => {
                        if !first {
                            out.push(' ');
                        }
                        first = false;
                        write_value(out, &p.car, depth + 1);
                        cur = &p.cdr;
                    }
                    Value::Empty => break,
                    other => {
                        out.push_str(" . ");
                        write_value(out, other, depth + 1);
                        break;
                    }
                }
            }
            out.push(')');
        }
        Value::Vec(items) => {
            out.push('[');
            for (i, item) in items.0.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                write_value(out, item, depth + 1);
            }
            out.push(']');
        }
        Value::Map(m) => {
            out.push('{');
            for (i, (k, val)) in m.0.iter().enumerate() {
                if i > 0 {
                    out.push(' ');
                }
                if plain_key(k) {
                    out.push(':');
                    out.push_str(k);
                } else {
                    write_string_literal(out, k);
                }
                out.push(' ');
                write_value(out, val, depth + 1);
            }
            out.push('}');
        }
        Value::Func(c) => {
            out.push_str("#<function ");
            out.push_str(&c.def.display_name());
            out.push('>');
        }
        Value::Macro(c) => {
            out.push_str("#<macro ");
            out.push_str(&c.def.display_name());
            out.push('>');
        }
        Value::Native(n) => {
            out.push_str("#<function ");
            out.push_str(n.name);
            out.push('>');
        }
        Value::Unset => out.push_str("#<unset>"),
    }
}

/// The text `str` and `print` use: a top-level string without its quotes, everything else as printed.
pub fn display_text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.to_string(),
        other => other.to_string(),
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        write_value(&mut out, self, 0);
        f.write_str(&out)
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

// ---------------------------------------------------------------------------------------------
// Small helpers shared by the built-ins
// ---------------------------------------------------------------------------------------------

/// How different two names are (edit distance), for "did you mean" hints.
pub fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Up to three of `candidates` that are close to `name`, closest first.
pub fn closest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Vec<String> {
    let limit = (name.chars().count() / 3).max(1) + 1;
    let mut scored: Vec<(usize, &str)> = candidates
        .filter(|c| *c != name)
        .map(|c| (edit_distance(name, c), c))
        .filter(|(d, c)| *d <= limit || (name.len() >= 3 && (c.starts_with(name) || name.starts_with(*c) && c.len() >= 3)))
        .collect();
    scored.sort();
    scored.dedup();
    scored.into_iter().take(3).map(|(_, c)| c.to_string()).collect()
}

/// `a, b or c` for a "did you mean" hint. Empty when there is nothing to suggest.
pub fn suggestion(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 => format!("did you mean {}?", names[0]),
        _ => format!("did you mean {} or {}?", names[..names.len() - 1].join(", "), names[names.len() - 1]),
    }
}
