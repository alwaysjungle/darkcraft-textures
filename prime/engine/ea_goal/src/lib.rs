//! GOAL for World Planner: a Lisp with a live listener, in the spirit of Naughty Dog's Game Oriented
//! Assembly Lisp. Type a form, the running engine changes, the value comes back as data.
//!
//! - `Interp` holds one Lisp world: its global definitions, its limits and its `Host` (the engine).
//! - Every engine method is already a function: a call whose head is a dotted name with no value,
//!   such as `(rig.describe :rig "mannequin")`, goes to the host.
//! - Loops and recursion are budgeted: runaway code ends with a clear error, it never hangs.
//!
//! GOAL.md beside this crate is the language reference; README.md is the plain introduction.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub mod builtins;
pub mod builtins_data;
pub mod compile;
pub mod convert;
pub mod eval;
pub mod host;
pub mod json;
pub mod node;
pub mod process;
pub mod read;
pub mod rpc;
pub mod service;
pub mod value;

pub use eval::{HostRequest, Machine, Outcome};
pub use host::{Host, HostError, HostErrorKind, NoHost};
pub use json::Json;
pub use process::TickReport;
pub use service::{Reply, Service, error_json};
pub use value::{Error, ErrorKind, MANY, Native, NativeFn, Pos, Symbol, Value};

use compile::{SPECIALS, Special};
use eval::Global;
use value::{Env, err_arity, err_limit};

const CORE_LISP: &str = include_str!("core.lisp");
const PRELUDE_LISP: &str = include_str!("prelude.lisp");

/// Steps one top-level form may take before it is stopped.
pub const DEFAULT_STEP_BUDGET: u64 = 20_000_000;
/// Nested function calls allowed.
pub const DEFAULT_DEPTH_LIMIT: usize = 4000;
/// How deep forms may evaluate forms (a file that loads a file that loads a file ...).
pub const MAX_EVAL_DEPTH: usize = 16;
/// The reply size the bridge asks the engine for (the engine's own maximum).
pub const ENGINE_REPLY_LIMIT: i64 = 65536;

/// One Lisp world.
pub struct Interp {
    pub(crate) globals: Vec<Global>,
    pub(crate) docs: HashMap<Symbol, Rc<str>>,
    pub(crate) specials: HashMap<Symbol, Special>,
    pub(crate) natives: HashMap<&'static str, &'static Native>,
    /// Names that compiled code calls: if one becomes a macro later, that code is compiled again.
    pub(crate) called_heads: HashSet<Symbol>,
    pub(crate) macro_epoch: u64,
    pub(crate) steps: u64,
    pub(crate) step_budget: u64,
    pub(crate) depth_limit: usize,
    pub(crate) sync_depth: usize,
    /// How many `eval_form` calls are running inside each other (a file that loads a file).
    pub(crate) eval_depth: usize,
    /// The variable whose value is out of its slot while a `set!` changes it in place.
    pub(crate) swapped: Option<Symbol>,
    pub(crate) out: String,
    pub(crate) host: Box<dyn Host>,
    pub(crate) files: Vec<Rc<str>>,
    /// Where the top-level form being run starts, and the last call that started.
    pub(crate) top_pos: Pos,
    pub(crate) last_pos: Pos,
    /// User globals given a value since the last `take_changed`.
    pub(crate) changed: Vec<Symbol>,
    /// False while the built-in image loads; afterwards its names are protected.
    pub(crate) sealed: bool,
    /// How many of `files` are the system's own (core.lisp, prelude.lisp): ids 1..=system_files.
    pub(crate) system_files: u16,
    pub(crate) auto_limit: bool,
    /// The processes of this world (GOAL.md Part 5).
    pub(crate) procs: process::Procs,
}

impl Default for Interp {
    fn default() -> Self {
        Interp::new()
    }
}

impl Interp {
    fn empty() -> Interp {
        let mut it = Interp {
            globals: Vec::new(),
            docs: HashMap::new(),
            specials: SPECIALS.iter().map(|(name, sp)| (Symbol::new(name), *sp)).collect(),
            natives: HashMap::new(),
            called_heads: HashSet::new(),
            macro_epoch: 0,
            steps: 0,
            step_budget: DEFAULT_STEP_BUDGET,
            depth_limit: DEFAULT_DEPTH_LIMIT,
            sync_depth: 0,
            eval_depth: 0,
            swapped: None,
            out: String::new(),
            host: Box::new(NoHost),
            files: vec![Rc::from("")],
            top_pos: Pos::NONE,
            last_pos: Pos::NONE,
            changed: Vec::new(),
            sealed: false,
            system_files: 0,
            auto_limit: true,
            procs: process::Procs::new(),
        };
        for n in builtins::NATIVES.iter().chain(builtins_data::NATIVES.iter()).chain(process::NATIVES.iter()) {
            it.natives.insert(n.name, n);
            it.define_global(Symbol::new(n.name), Value::Native(n), false, None).expect("built-in defines");
        }
        for (name, value) in [("true", Value::Bool(true)), ("false", Value::Bool(false)), ("null", Value::Nil), ("PI", Value::Float(std::f64::consts::PI))] {
            it.define_global(Symbol::new(name), value, true, None).expect("constant defines");
        }
        it
    }

    fn load_image(&mut self, name: &str, src: &str) {
        if let Err(e) = self.eval_source(src, name) {
            panic!("the built-in file {name} does not load: {e}");
        }
    }

    fn seal(&mut self) {
        self.sealed = true;
        self.system_files = (self.files.len() - 1) as u16;
        self.changed.clear();
        self.out.clear();
    }

    /// The language only (GOAL.md Part 1): no animation vocabulary, no engine connected.
    pub fn bare() -> Interp {
        let mut it = Interp::empty();
        it.load_image("core.lisp", CORE_LISP);
        it.seal();
        it
    }

    /// The language plus the animation vocabulary (GOAL.md Part 3). No engine is connected until `set_host`.
    pub fn new() -> Interp {
        let mut it = Interp::empty();
        it.load_image("core.lisp", CORE_LISP);
        it.load_image("prelude.lisp", PRELUDE_LISP);
        it.seal();
        it
    }

    /// Connects the engine (or a stand-in for it).
    pub fn set_host(&mut self, host: Box<dyn Host>) {
        self.host = host;
    }

    /// One line saying what the interpreter is connected to.
    pub fn host_description(&self) -> String {
        self.host.describe()
    }

    /// Changes the step budget (GOAL.md 1.14).
    pub fn set_step_budget(&mut self, steps: u64) {
        self.step_budget = steps.max(1);
    }

    /// Changes the depth limit (GOAL.md 1.14).
    pub fn set_depth_limit(&mut self, calls: usize) {
        self.depth_limit = calls.max(1);
    }

    /// Whether engine calls ask for the largest reply the engine allows (on by default).
    pub fn set_auto_limit(&mut self, on: bool) {
        self.auto_limit = on;
    }

    /// The text written by `print` and `(format #t ...)` since the last call to this.
    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.out)
    }

    /// The user globals that were defined or set since the last call to this, oldest first.
    pub fn take_changed(&mut self) -> Vec<Symbol> {
        std::mem::take(&mut self.changed)
    }

    /// The value of a global variable.
    pub fn global_value(&self, name: &str) -> Option<Value> {
        self.global(Symbol::new(name)).cloned()
    }

    /// True when the name is one of the system's own words (GOAL.md 1.4, protected names).
    pub fn is_system_word(&self, name: &str) -> bool {
        let s = Symbol::new(name);
        self.specials.contains_key(&s) || self.globals.get(s.0 as usize).is_some_and(|g| g.protected)
    }

    /// The doc string given to a global, if any.
    pub fn doc_of(&self, name: &str) -> Option<Rc<str>> {
        self.docs.get(&Symbol::new(name)).cloned()
    }

    /// Reads text into its top-level forms without evaluating anything. Each form knows the byte range of
    /// its own text, so a host can evaluate them one by one with `eval_form` and keep what was written.
    pub fn read_forms(&mut self, src: &str, file: &str) -> Result<Vec<read::Form>, Error> {
        let id = self.file_id(file);
        read::read_all(src, id).map_err(|mut e| {
            if e.file.is_none() && e.file_id != 0 {
                e.file = self.files.get(e.file_id as usize).cloned();
            }
            e
        })
    }

    /// True for the read error of text that simply stops too early (an open bracket or string), which a
    /// prompt answers by asking for another line.
    pub fn is_incomplete(e: &Error) -> bool {
        e.kind == ErrorKind::Read && e.message.contains("is never closed")
    }

    /// Adds a built-in function supplied by the host program (the listener's `load`, `exit`, ...). It is a
    /// system word like any other: documented by `help`, protected from redefinition.
    pub fn add_native(&mut self, native: &'static Native) {
        self.natives.insert(native.name, native);
        let slot = self.global_slot(Symbol::new(native.name));
        slot.value = Some(Value::Native(native));
        slot.constant = false;
        slot.system = true;
        slot.protected = true;
    }

    /// Removes a user's global variable. False when there is no such variable or it is a system word.
    pub fn undefine(&mut self, name: &str) -> bool {
        let s = Symbol::new(name);
        match self.globals.get_mut(s.0 as usize) {
            Some(slot) if slot.value.is_some() && !slot.system => {
                slot.value = None;
                slot.constant = false;
                self.docs.remove(&s);
                self.changed.retain(|c| *c != s);
                self.macro_epoch += 1;
                true
            }
            _ => false,
        }
    }

    /// The names of the user's own global variables, in no particular order.
    pub fn user_names(&self) -> Vec<Rc<str>> {
        let mut out = Vec::new();
        for (i, g) in self.globals.iter().enumerate() {
            if g.value.is_some() && !g.system {
                let name = Symbol(i as u32).name();
                if !name.starts_with('%') {
                    out.push(name);
                }
            }
        }
        out
    }

    /// Lisp text that defines the global `name` again with the value it has now, for saving a session:
    /// `(defun ...)` or `(defmacro ...)` for code, `(define name 'data)` for data. Data is written as
    /// data, so reading it back runs nothing (an engine reply is not asked for again). `None` when the
    /// value has no faithful written form: a closure over local variables, or data that holds a function.
    pub fn definition_text(&self, name: &str) -> Option<String> {
        let sym = Symbol::new(name);
        let slot = self.globals.get(sym.0 as usize)?;
        let value = slot.value.as_ref()?;
        let text = match value {
            Value::Func(c) | Value::Macro(c) => {
                if !c.def.outer.is_empty() {
                    return None;
                }
                let word = if matches!(value, Value::Macro(_)) { "defmacro" } else { "defun" };
                let mut text = format!("({word} {name} {}", c.def.params_text);
                if let Some(doc) = &c.def.doc {
                    text.push_str("\n  ");
                    value::write_string_literal(&mut text, doc);
                }
                for form in c.def.body_src.seq_items()? {
                    text.push_str("\n  ");
                    text.push_str(&form.to_string());
                }
                text.push(')');
                text
            }
            Value::Native(_) | Value::Unset => return None,
            // a state holds its handlers, so it is no data; its defstate form builds it again
            Value::Map(m) if matches!(m.get("state"), Some(Value::Str(_))) && m.0.iter().any(|(_, v)| matches!(v, Value::Func(_))) => {
                let text = Self::state_text(name, m)?;
                return match read::read_all(&text, 0) {
                    Ok(forms) if forms.len() == 1 => Some(text),
                    _ => None,
                };
            }
            data => {
                let word = if slot.constant { "defconstant" } else { "define" };
                let mut text = format!("({word} {name} ");
                if let (Some(doc), false) = (self.docs.get(&sym), slot.constant) {
                    value::write_string_literal(&mut text, doc);
                    text.push(' ');
                }
                if !matches!(data, Value::Nil | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Str(_) | Value::Key(_)) {
                    text.push('\'');
                }
                text.push_str(&data.to_string());
                text.push(')');
                text
            }
        };
        // the text must read back as one form, and data must read back as the same data
        let forms = read::read_all(&text, 0).ok()?;
        if forms.len() != 1 {
            return None;
        }
        if !matches!(value, Value::Func(_) | Value::Macro(_)) {
            let items = forms[0].value.seq_items()?;
            let written = items.last()?;
            let datum = match written {
                Value::Pair(p) if matches!(&p.car, Value::Sym(s) if &*s.name() == "quote") => p.cdr.seq_items()?.first()?.clone(),
                other => other.clone(),
            };
            if !value::equal(&datum, value) {
                return None;
            }
        }
        Some(text)
    }

    /// The written form of a state: `(defstate name (type) :code (behavior (args) ...) ...)`. `None`
    /// when a handler is not a plain function (it closes over local variables, or is a built-in).
    fn state_text(name: &str, m: &value::MapObj) -> Option<String> {
        let Some(Value::Str(state)) = m.get("state") else { return None };
        let kind = match m.get("type") {
            Some(Value::Str(t)) => format!("({t})"),
            None => String::from("()"),
            _ => return None,
        };
        let own_name = &**state == name;
        let mut text = if own_name { format!("(defstate {name} {kind}") } else { format!("(define {name} (%make-state '{state} '{kind}") };
        for (key, value) in m.0.iter() {
            match (&**key, value) {
                ("state" | "type", _) => {}
                ("event" | "enter" | "exit" | "trans" | "code" | "post", Value::Func(c)) if c.def.outer.is_empty() => {
                    text.push_str(&format!("
  :{key} (behavior {}", c.def.params_text));
                    if let Some(doc) = &c.def.doc {
                        text.push_str("
    ");
                        value::write_string_literal(&mut text, doc);
                    }
                    for form in c.def.body_src.seq_items()? {
                        text.push_str("
    ");
                        text.push_str(&form.to_string());
                    }
                    text.push(')');
                }
                _ => return None,
            }
        }
        text.push_str(if own_name { ")" } else { "))" });
        Some(text)
    }

    pub(crate) fn native_value(&self, name: &str) -> Value {
        match self.natives.get(name) {
            Some(n) => Value::Native(n),
            None => panic!("missing built-in {name}"),
        }
    }

    pub(crate) fn file_id(&mut self, name: &str) -> u16 {
        if name.is_empty() {
            return 0;
        }
        if let Some(i) = self.files.iter().position(|f| &**f == name) {
            return i as u16;
        }
        if self.files.len() >= u16::MAX as usize {
            return 0;
        }
        self.files.push(Rc::from(name));
        (self.files.len() - 1) as u16
    }

    /// True for a file id that belongs to the built-in image.
    pub(crate) fn is_system_file(&self, id: u16) -> bool {
        id != 0 && id <= self.system_files
    }

    fn finish_error(&self, mut e: Error) -> Error {
        if self.is_system_file(e.file_id) && self.top_pos.known() && !self.is_system_file(self.top_pos.file) {
            e.set_pos(self.top_pos);
        }
        e = e.at(self.top_pos);
        if e.file.is_none() && e.file_id != 0 {
            e.file = self.files.get(e.file_id as usize).cloned();
        }
        e
    }

    /// Evaluates every form in the text, in order; returns the value of the last one. Stops at the first error.
    pub fn eval_str(&mut self, src: &str) -> Result<Value, Error> {
        self.eval_source(src, "")
    }

    /// As `eval_str`, with a file name for error messages.
    pub fn eval_source(&mut self, src: &str, file: &str) -> Result<Value, Error> {
        let id = self.file_id(file);
        let forms = read::read_all(src, id).map_err(|e| self.finish_error(e))?;
        let mut last = Value::Nil;
        for form in forms {
            last = self.eval_form(&form.value, form.pos)?;
        }
        Ok(last)
    }

    /// Evaluates one top-level form (data). Each top-level form gets a fresh step budget.
    pub fn eval_form(&mut self, form: &Value, pos: Pos) -> Result<Value, Error> {
        // the parts of a top-level begin are top-level forms themselves, so a macro defined by one
        // part is known when the next part is compiled
        if let Value::Pair(p) = form {
            if matches!(&p.car, Value::Sym(s) if &*s.name() == "begin") {
                if let Some(parts) = p.cdr.seq_items() {
                    let mut last = Value::Nil;
                    for part in &parts {
                        let part_pos = if part.pos().known() { part.pos() } else { pos };
                        last = self.eval_form(part, part_pos)?;
                    }
                    return Ok(last);
                }
            }
        }
        // A form evaluated from inside a running form (a file being loaded) is part of that form: it
        // draws on the same step budget, and the positions of the outer form come back afterwards.
        let nested = self.eval_depth > 0 || self.inside_process();
        if self.eval_depth >= MAX_EVAL_DEPTH {
            return Err(err_limit(format!("forms that evaluate forms are nested more than {MAX_EVAL_DEPTH} deep")).with_hint("a file that loads itself, or two files that load each other?").at(pos));
        }
        let saved = (self.top_pos, self.last_pos);
        if !nested {
            self.steps = 0;
        }
        self.top_pos = pos;
        self.last_pos = pos;
        self.eval_depth += 1;
        let out = match self.compile_top(form) {
            Ok(node) => {
                let mut m = Machine::start(node, Env::top());
                self.run_sync(&mut m)
            }
            Err(e) => Err(e),
        }
        .map_err(|e| self.finish_error(e));
        self.eval_depth -= 1;
        if nested {
            self.top_pos = saved.0;
            self.last_pos = saved.1;
        } else if matches!(&out, Err(e) if e.kind == ErrorKind::Limit) {
            self.after_limit();
        }
        out
    }

    /// A limit error ends a form at once, without running any `finally`. The vocabulary keeps a little
    /// state while a definition is being built, so it gets one small chance to put that state back: the
    /// function `%on-limit`, when the image defines it.
    ///
    /// It also runs after a process handler was stopped by its step allowance, which can be in the middle
    /// of a form: so everything it touches here is put back exactly as it was.
    pub(crate) fn after_limit(&mut self) {
        let hook = match self.global_value("%on-limit") {
            Some(f @ Value::Func(_)) => f,
            _ => return,
        };
        let saved = (self.steps, self.step_budget, self.sync_depth, self.top_pos, self.last_pos);
        self.steps = 0;
        self.step_budget = 20_000;
        self.sync_depth = 0;
        let _ = self.call_sync(&hook, &[]);
        self.steps = saved.0;
        self.step_budget = saved.1;
        self.sync_depth = saved.2;
        self.top_pos = saved.3;
        self.last_pos = saved.4;
    }

    /// Calls a Lisp function from Rust.
    pub fn call(&mut self, f: &Value, args: &[Value]) -> Result<Value, Error> {
        if self.eval_depth == 0 && !self.inside_process() {
            self.steps = 0;
        }
        self.call_sync(f, args).map_err(|e| self.finish_error(e))
    }

    /// Counts work done inside a built-in against the step budget. A built-in whose work grows with its
    /// input (a file read, a long scan) calls this so that a loop of calls cannot stall the program.
    pub fn charge(&mut self, units: usize) -> Result<(), Error> {
        self.steps = self.steps.saturating_add(units as u64);
        if self.steps > self.step_budget { Err(self.budget_error()) } else { Ok(()) }
    }

    pub(crate) fn write_out(&mut self, text: &str) -> Result<(), Error> {
        if self.out.len() + text.len() > builtins::MAX_OUTPUT {
            return Err(err_limit(format!("more than {} bytes of printed output", builtins::MAX_OUTPUT)).with_hint("print less, or return the data as a value instead of printing it"));
        }
        self.out.push_str(text);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // the bridge (GOAL.md Part 2)
    // -----------------------------------------------------------------------------------------

    /// Builds the params object of an engine call from `[map] :key value ...`.
    pub(crate) fn engine_params(&self, method: &str, args: &[Value]) -> Result<Json, Error> {
        let mut entries: Vec<(String, Json)> = Vec::new();
        let mut rest = args;
        if let Some(Value::Map(m)) = args.first() {
            for (k, v) in m.0.iter() {
                entries.push((k.to_string(), convert::to_wire(v)?));
            }
            rest = &args[1..];
        }
        let mut named: Vec<Rc<str>> = Vec::new();
        let mut i = 0;
        while i < rest.len() {
            let Value::Key(k) = &rest[i] else {
                return Err(err_arity(format!("{method}: engine calls take named arguments, ({method} :name value ...); got {}", rest[i].describe()))
                    .with_hint("a map of parameters may come first: (method {:name value} :other value)"));
            };
            let name = k.name();
            if i + 1 >= rest.len() {
                return Err(err_arity(format!("{method}: the named argument :{name} has no value")));
            }
            if named.contains(&name) {
                return Err(err_arity(format!("{method}: the named argument :{name} is given twice")));
            }
            named.push(name.clone());
            entries.retain(|(key, _)| key.as_str() != &*name);
            // nil means "leave this parameter out": the engine reads an absent key as its default
            if !matches!(rest[i + 1], Value::Nil) {
                entries.push((name.to_string(), convert::to_wire(&rest[i + 1]).map_err(|mut e| {
                    e.message = format!("{method} :{name}: {}", e.message);
                    e
                })?));
            }
            i += 2;
        }
        if self.auto_limit && method != "scene.digest" && !entries.iter().any(|(k, _)| k == "limit") {
            entries.push((String::from("limit"), Json::Int(ENGINE_REPLY_LIMIT)));
        }
        Ok(Json::Obj(entries))
    }

    /// Sends one request to the host and turns the answer (or the failure) into Lisp terms.
    pub fn host_call(&mut self, req: &HostRequest) -> Result<Value, Error> {
        match self.host.call(&req.method, req.params.clone()) {
            Ok(j) => Ok(convert::from_json(&j)),
            Err(he) => Err(Interp::host_error(&req.method, he).at(req.pos)),
        }
    }

    /// The Lisp error for a failed engine call. The engine's code, message and hint are kept unchanged.
    pub fn host_error(method: &str, he: HostError) -> Error {
        let mut e = Error::new(ErrorKind::Host(he.kind), he.message);
        e.code = he.code;
        e.method = Some(Rc::from(method));
        e.hint = he.hint;
        if he.code == Some(-32001) {
            let note = "note: the method DID run; only its reply was too large to send";
            e.hint = Some(match e.hint.take() {
                Some(h) => format!("{h}. {note}"),
                None => note.to_string(),
            });
        }
        e
    }

    pub(crate) fn help_overview(&self) -> String {
        let mut user: Vec<Rc<str>> = Vec::new();
        for (i, g) in self.globals.iter().enumerate() {
            if g.value.is_some() && !g.system {
                let name = Symbol(i as u32).name();
                if !name.starts_with('%') {
                    user.push(name);
                }
            }
        }
        user.sort();
        let mut text = String::from(HELP_OVERVIEW);
        if self.global(Symbol::new("defclip")).is_some() {
            text.push_str(HELP_ANIMATION);
        }
        if !user.is_empty() {
            text.push_str("\nYour own definitions in this session:\n  ");
            text.push_str(&user.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" "));
            text.push('\n');
        }
        text
    }
}

const HELP_OVERVIEW: &str = "GOAL for World Planner. (help 'word) explains one word; (apropos \"text\") finds words.
Only #f and nil are false. Engine methods are functions: (engine.ping), (rig.describe :rig \"mannequin\").

Define      define defconstant defun lambda defmacro let let* set!
Control     if cond case when unless and or not begin while until loop dotimes countdown dolist
            break continue block return-from return try error raise assert
Numbers     + - * / quotient mod rem = != < > <= >= min max abs clamp floor ceil round trunc the
            1+ 1- sqrt pow exp log sin cos tan asin acos atan deg->rad rad->deg PI
            seek lerp lerp-clamp lerp-scale  in place: +! -! *! /! 1+! 1-! seek! push! cons!
Sequences   list vector vec cons car cdr first second third rest last nth length empty? null?
            append reverse take drop slice range member member? index-of delete map filter remove
            reduce for-each find any? every? count sort sort-by apply flatten distinct zip repeat sum
Maps        {:k v} hash-map get -> assoc dissoc merge get-in assoc-in update update-in keys vals entries
            has-key? select-keys
Strings     str string-append string-length substring string-upcase string-downcase string-trim
            string-replace string-split string-join string-contains? string-starts-with?
            string-ends-with? string-index string->number number->string name format print
Macros      defmacro quasiquote gensym with-gensyms macroexpand-1 macroexpand macroexpand-all eval
Data        json json-pretty parse-json type-of
Processes   defstate behavior process-spawn go go-process suspend send-event deactivate processes
            process-alive? process-errors tick self
Engine      (method.name :key value ...) or (engine \"method.name\" {...})
";

const HELP_ANIMATION: &str = "
Clips       defclip beat after target target* planted free pin layer mark
Actions     defaction phase archetype archetypes combo action* sweep defmirror defstyle styles style-data
            in a beat or a phase: hands offhand torso sink weight stride gather ready-pose
            on a rig with a face and fingers (kata_m, kata_f): face faces gaze lids fingers
Moves       defmove weapon windup hold delay strike flail lunge follow recover move-beat stance all-but
            style persona body-params
Live        check check-all sheet watch save play stop events pose solve describe rig roles lt
Rig files   rig-bone set-limit! set-mass! set-proportion! set-socket! set-spring! rig-restore!
Lessons     lessons lesson lesson-rules deflesson (the engine's never-do rules, assets/lessons/)
            crucible harvest (a rig follows a reference motion; what breaks becomes a lesson)
Joint-mods  joint-mod joint-mod-off joint-mods (turn a joint of a figure while it plays)
KATA        figure pos world bone-of (who the words below act on, and how a place is written)
            physics physics-state push physics-reset (a body with weight: muscles, floor, gravity)
            inpaint-target inpaint-lock inpaint-release inpaint-targets (say where a bone must be;
            the body fills in the rest)
            physics-grad defgrad-rule descend auto-tune muscles muscles-save muscles-load (tune the
            muscles from exact slopes; joint-mod :mode \"muscle\" or \"limit\" sets one by hand)
            defprop cylinder capsule box ball props hand-intent hand-state (hands that close on things)
            steer-phase phase-state (styles :gait) defstyle (a gait steered by pace, path and style)
            skel skel-fit mano anat-check export-clip (the human body every pose is held to)
            anim-clock anim-step (the clock by hand, for a recording)
            take takes take-state save-take drop-take film (record what a figure really does as a
            clip; see motion over time as a film strip with its curves)
Settings    *rig* *strict* *style* *styles* *live* *saved* *clip-notes* *swap-first*
            *figure* *grad-rate* *grad-scale*
The manual is GOAL.md, next to the program's source (engine/ea_goal/GOAL.md).
";
