//! The machine that runs compiled code.
//!
//! It keeps its own stack of frames on the heap and never recurses in Rust, so deep Lisp recursion
//! cannot overflow the native stack, every step can be counted against the budget, and a run can stop
//! in the middle (to wait for the engine, or for the next frame) and carry on later.

use std::rc::Rc;

use crate::Interp;
use crate::json::Json;
use crate::node::{ForKind, LambdaDef, N, Node, Step, Ty};
use crate::value::{Closure, Env, Error, ErrorKind, MANY, Native, NativeKind, Op, Pos, Symbol, Value, closest, err_arity, err_limit, err_type, err_value, suggestion};

/// The index `resolve_step` gives for the step `(%end)`: the place just past the last element.
const APPEND: i64 = i64::MIN;

/// One global variable.
#[derive(Default)]
pub struct Global {
    pub value: Option<Value>,
    pub constant: bool,
    /// System words cannot be redefined or set by accident.
    pub protected: bool,
    /// Defined by the built-in image (core.lisp, prelude.lisp) rather than by the user.
    pub system: bool,
}

/// Names the system defines but leaves open: `%name` is internal working state, `*name*` is a setting
/// the user may change. Neither is protected.
pub(crate) fn open_name(name: &str) -> bool {
    name.starts_with('%') || name == "self" || (name.len() > 2 && name.starts_with('*') && name.ends_with('*'))
}

/// True for a global whose changes a host records for its session: not the system's working state.
fn tracked(name: &str) -> bool {
    !name.starts_with('%') && name != "self"
}

/// What to do with the values once a group of sub-forms has been evaluated.
pub(crate) enum Then {
    /// Values are the function and its arguments. `engine` marks a dotted head with no value: an engine call.
    Call { engine: bool, pos: Pos },
    Vector,
    Map(Rc<[Rc<str>]>),
    Arrow { steps: Rc<[Step]>, pos: Pos },
    SetPath { name: Symbol, steps: Rc<[Step]>, pos: Pos },
    Let { names: Rc<[Symbol]>, body: N },
}

impl Then {
    fn pos(&self) -> Pos {
        match self {
            Then::Call { pos, .. } | Then::Arrow { pos, .. } | Then::SetPath { pos, .. } => *pos,
            _ => Pos::NONE,
        }
    }
}

/// Where a counted loop stands.
pub(crate) enum ForState {
    Up { next: i64, end: i64 },
    Down { next: i64 },
    Each { items: Vec<Value>, next: usize },
}

/// A non-local move through the frames.
pub(crate) enum Unwind {
    /// Ordinary completion that had to wait for a `finally`.
    Value(Value),
    Error(Error),
    Break(Value),
    Continue,
    Return(Value),
    ReturnFrom(Symbol, Value),
}

pub(crate) enum Frame {
    If { then: N, els: Option<N>, env: Env },
    Seq { body: Rc<[N]>, next: usize, env: Env },
    Define { name: Symbol, doc: Option<Rc<str>>, constant: bool, pos: Pos },
    SetVar { name: Symbol, env: Env, pos: Pos },
    Collect { nodes: Rc<[N]>, vals: Vec<Value>, env: Env, then: Then },
    While { test: N, body: N, until: bool, env: Env, in_body: bool },
    ForStart { kind: ForKind, var: Symbol, body: N, result: Option<N>, env: Env, pos: Pos },
    For { var: Symbol, state: ForState, body: N, result: Option<N>, env: Env },
    Block { name: Symbol },
    /// A function call in progress: where `return` lands, and one line of the trace.
    Fn { def: Rc<LambdaDef>, pos: Pos },
    And { rest: Rc<[N]>, next: usize, env: Env },
    Or { rest: Rc<[N]>, next: usize, env: Env },
    Try { catch: Option<(Symbol, N)>, finally: Option<N>, env: Env },
    /// A `finally` body is running; afterwards carry on with this.
    Resume(Unwind),
    Default { name: Symbol, env: Env },
    The { to_int: bool, pos: Pos },
    BreakWith,
    ReturnWith,
    ReturnFromWith(Symbol),
}

pub(crate) enum Ctl {
    Eval(N, Env),
    Ret(Value),
    Idle,
}

/// One thread of execution: a top-level form, or the code of one process.
pub struct Machine {
    pub(crate) frames: Vec<Frame>,
    pub(crate) ctl: Ctl,
    /// Nested function calls right now.
    pub(crate) depth: usize,
}

/// A request to the engine made by the running code.
pub struct HostRequest {
    pub method: Rc<str>,
    pub params: Json,
    pub pos: Pos,
}

/// Why `run` came back.
pub enum Outcome {
    Done(Value),
    /// The code called the engine. Answer with `Interp::answer` (or `Interp::fail`), then run again.
    Host(HostRequest),
    /// The code called `(suspend)`.
    Suspend,
}

impl Machine {
    /// True when the code is inside a `(try ... (finally ...))` whose cleanup has not run yet.
    pub(crate) fn has_cleanup(&self) -> bool {
        self.frames.iter().any(|f| matches!(f, Frame::Try { finally: Some(_), .. }))
    }

    pub fn new() -> Machine {
        Machine { frames: Vec::new(), ctl: Ctl::Idle, depth: 0 }
    }

    pub(crate) fn start(node: N, env: Env) -> Machine {
        Machine { frames: Vec::new(), ctl: Ctl::Eval(node, env), depth: 0 }
    }
}

impl Default for Machine {
    fn default() -> Self {
        Machine::new()
    }
}

/// Checks a value against a parameter type, converting int <-> float where the type allows it.
pub(crate) fn coerce(ty: Ty, v: Value) -> Result<Value, Value> {
    let ok = match (ty, &v) {
        (Ty::Any, _) => true,
        (Ty::Int, Value::Int(_)) => true,
        (Ty::Int, Value::Float(f)) if f.fract() == 0.0 && f.abs() < 9.0e15 => return Ok(Value::Int(*f as i64)),
        (Ty::Float, Value::Float(_)) => true,
        (Ty::Float, Value::Int(i)) => return Ok(Value::Float(*i as f64)),
        (Ty::Number, Value::Int(_) | Value::Float(_)) => true,
        (Ty::Str, Value::Str(_)) => true,
        (Ty::Sym, Value::Sym(_)) => true,
        (Ty::Key, Value::Key(_)) => true,
        (Ty::Bool, Value::Bool(_)) => true,
        (Ty::List, Value::Empty | Value::Pair(_)) => true,
        (Ty::Vector, Value::Vec(_)) => true,
        (Ty::Seq, Value::Empty | Value::Pair(_) | Value::Vec(_)) => true,
        (Ty::Map, Value::Map(_)) => true,
        (Ty::Func, Value::Func(_) | Value::Native(_)) => true,
        _ => false,
    };
    if ok { Ok(v) } else { Err(v) }
}

fn type_phrase(ty: Ty) -> &'static str {
    match ty {
        Ty::Any => "any value",
        Ty::Int => "a whole number (int)",
        Ty::Float => "a number (float)",
        Ty::Number => "a number",
        Ty::Str => "a string",
        Ty::Sym => "a symbol",
        Ty::Key => "a keyword",
        Ty::Bool => "#t or #f (boolean)",
        Ty::List => "a list",
        Ty::Vector => "a vector",
        Ty::Seq => "a list or vector (seq)",
        Ty::Map => "a map",
        Ty::Func => "a function",
    }
}

/// A sequence index from a value: an integer, or a float that is whole.
fn index_of_value(v: &Value) -> Option<i64> {
    match v {
        Value::Int(i) => Some(*i),
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => Some(*f as i64),
        _ => None,
    }
}

impl Interp {
    // -----------------------------------------------------------------------------------------
    // variables
    // -----------------------------------------------------------------------------------------

    pub(crate) fn global(&self, s: Symbol) -> Option<&Value> {
        self.globals.get(s.0 as usize).and_then(|g| g.value.as_ref())
    }

    pub(crate) fn global_slot(&mut self, s: Symbol) -> &mut Global {
        let i = s.0 as usize;
        if i >= self.globals.len() {
            self.globals.resize_with(i + 1, Global::default);
        }
        &mut self.globals[i]
    }

    pub(crate) fn global_macro(&self, s: Symbol) -> Option<Rc<Closure>> {
        match self.global(s) {
            Some(Value::Macro(c)) => Some(c.clone()),
            _ => None,
        }
    }

    pub(crate) fn lookup_opt(&self, env: &Env, s: Symbol) -> Option<Value> {
        if let Some(v) = env.lookup(s) {
            return Some(v);
        }
        self.global(s).cloned()
    }

    fn lookup(&self, env: &Env, s: Symbol, in_head: bool) -> Result<Value, Error> {
        match self.lookup_opt(env, s) {
            Some(Value::Unset) => Err(Error::new(ErrorKind::Unbound, format!("the parameter {} has no value yet", s.name())).with_hint("a default form may only use the parameters written before it")),
            Some(v) => Ok(v),
            None => Err(self.unbound(env, s, in_head)),
        }
    }

    /// Every name that currently means something, for "did you mean" hints.
    pub(crate) fn known_names(&self, env: Option<&Env>) -> Vec<Rc<str>> {
        let mut out: Vec<Rc<str>> = Vec::new();
        if let Some(env) = env {
            out.extend(env.names().iter().map(|n| n.name()));
        }
        for (i, g) in self.globals.iter().enumerate() {
            if g.value.is_some() {
                let name = Symbol(i as u32).name();
                if !name.starts_with('%') {
                    out.push(name);
                }
            }
        }
        out.extend(self.specials.keys().map(|s| s.name()));
        out
    }

    fn unbound(&self, env: &Env, s: Symbol, in_head: bool) -> Error {
        let name = s.name();
        let known = self.known_names(Some(env));
        let close = closest(&name, known.iter().map(|k| &**k));
        let what = if in_head { "unknown function" } else { "unknown name" };
        let mut hint = suggestion(&close);
        if name.contains('.') && !in_head {
            // A dotted name is an engine method. Say so first: a near name (anat-check for anim.check)
            // is only a second guess.
            let called = format!("an engine method is called, not read: ({name} ...)");
            hint = if hint.is_empty() { called } else { format!("{called}; {hint}") };
        }
        if hint.is_empty() && in_head {
            hint = String::from("(apropos \"part-of-a-name\") lists the words that exist");
        }
        Error::new(ErrorKind::Unbound, format!("{what} {name}")).with_hint(hint)
    }

    /// The checks of `set_variable` without the change: the variable exists, has a value, and may be set.
    fn check_settable(&self, env: &Env, name: Symbol) -> Result<(), Error> {
        match env.lookup(name) {
            Some(Value::Unset) => return Err(Error::new(ErrorKind::Unbound, format!("the parameter {} has no value yet", name.name()))),
            Some(_) => return Ok(()),
            None => {}
        }
        match self.globals.get(name.0 as usize) {
            Some(slot) if slot.value.is_some() => {
                if slot.protected && self.sealed {
                    return Err(err_value(format!("{} is a built-in word and cannot be changed", name.name())).with_hint(format!("(unprotect! '{}) lifts the protection", name.name())));
                }
                if slot.constant {
                    return Err(err_value(format!("{} is a constant and cannot be changed", name.name())));
                }
                Ok(())
            }
            _ => {
                let known = self.known_names(Some(env));
                let close = closest(&name.name(), known.iter().map(|k| &**k));
                let mut hint = suggestion(&close);
                if hint.is_empty() {
                    hint = format!("set! changes a variable that exists; make a new one with (define {} ...) or let", name.name());
                }
                Err(Error::new(ErrorKind::Unbound, format!("set!: there is no variable {}", name.name())).with_hint(hint))
            }
        }
    }

    /// Puts `value` into an existing variable (local first, then global) and gives back what was there.
    /// No checks: `check_settable` comes first.
    fn swap_variable(&mut self, env: &Env, name: Symbol, value: Value) -> Value {
        if let Some(old) = env.swap(name, value.clone()) {
            return old;
        }
        match self.globals.get_mut(name.0 as usize).and_then(|slot| slot.value.as_mut()) {
            Some(slot) => std::mem::replace(slot, value),
            None => Value::Nil,
        }
    }

    /// Records that a user's global was given a new value (for the session a host keeps).
    fn note_changed(&mut self, env: &Env, name: Symbol) {
        if env.lookup(name).is_none() && self.sealed && !self.changed.contains(&name) && tracked(&name.name()) {
            self.changed.push(name);
        }
    }

    /// Gives a global its value, with the protections of GOAL.md 1.4.
    pub(crate) fn define_global(&mut self, name: Symbol, value: Value, constant: bool, doc: Option<Rc<str>>) -> Result<(), Error> {
        let sealed = self.sealed;
        let slot = self.global_slot(name);
        if slot.protected && sealed {
            return Err(err_value(format!("{} is a built-in word and cannot be redefined", name.name())).with_hint(format!("pick another name, or run (unprotect! '{}) first if you really mean to replace it", name.name())));
        }
        if slot.constant && slot.value.is_some() && sealed {
            return Err(err_value(format!("{} is a constant and cannot be redefined", name.name())));
        }
        let was_macro = matches!(slot.value, Some(Value::Macro(_)));
        let is_macro = matches!(value, Value::Macro(_));
        match &value {
            Value::Func(c) | Value::Macro(c) if c.def.name.get().is_none() => c.def.name.set(Some(name)),
            _ => {}
        }
        slot.value = Some(value);
        slot.constant = constant;
        if !sealed {
            slot.system = true;
            slot.protected = !open_name(&name.name());
        }
        if was_macro || (is_macro && self.called_heads.contains(&name)) {
            // code compiled before this point may hold the old meaning of the name
            self.macro_epoch += 1;
        }
        match doc {
            Some(d) => {
                self.docs.insert(name, d);
            }
            None => {
                self.docs.remove(&name);
            }
        }
        if sealed && !self.changed.contains(&name) && tracked(&name.name()) {
            self.changed.push(name);
        }
        Ok(())
    }

    fn set_variable(&mut self, env: &Env, name: Symbol, value: Value) -> Result<(), Error> {
        if env.set(name, value.clone()) {
            return Ok(());
        }
        let sealed = self.sealed;
        match self.globals.get_mut(name.0 as usize) {
            Some(slot) if slot.value.is_some() => {
                if slot.protected && sealed {
                    return Err(err_value(format!("{} is a built-in word and cannot be changed", name.name())).with_hint(format!("(unprotect! '{}) lifts the protection", name.name())));
                }
                if slot.constant {
                    return Err(err_value(format!("{} is a constant and cannot be changed", name.name())));
                }
                slot.value = Some(value);
                if sealed && !self.changed.contains(&name) && tracked(&name.name()) {
                    self.changed.push(name);
                }
                Ok(())
            }
            _ => {
                let known = self.known_names(Some(env));
                let close = closest(&name.name(), known.iter().map(|k| &**k));
                let mut hint = suggestion(&close);
                if hint.is_empty() {
                    hint = format!("set! changes a variable that exists; make a new one with (define {} ...) or let", name.name());
                }
                Err(Error::new(ErrorKind::Unbound, format!("set!: there is no variable {}", name.name())).with_hint(hint))
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // running
    // -----------------------------------------------------------------------------------------

    /// Runs the machine until it finishes, calls the engine or suspends.
    pub fn run(&mut self, m: &mut Machine) -> Result<Outcome, Error> {
        loop {
            match self.step(m) {
                Ok(None) => {}
                Ok(Some(outcome)) => return Ok(outcome),
                Err(e) => self.raise(m, e)?,
            }
        }
    }

    /// Hands the engine's answer to a machine that stopped with `Outcome::Host`.
    pub fn answer(&mut self, m: &mut Machine, value: Value) {
        m.ctl = Ctl::Ret(value);
    }

    /// Raises an error inside the machine (for example a failed engine call). `Err` when nothing catches it.
    pub fn raise(&mut self, m: &mut Machine, mut e: Error) -> Result<(), Error> {
        // raising and catching costs far more than one step (the trace, the error map): count it, so a
        // loop that fails and recovers over and over still reaches the budget in good time
        self.steps = self.steps.saturating_add(40);
        let frame_pos = |f: &Frame| match f {
            Frame::Collect { then, .. } => then.pos(),
            Frame::Fn { pos, .. } | Frame::Define { pos, .. } | Frame::SetVar { pos, .. } | Frame::The { pos, .. } | Frame::ForStart { pos, .. } => *pos,
            _ => Pos::NONE,
        };
        if e.line == 0 {
            // the innermost form with a known position
            if let Some(pos) = m.frames.iter().rev().map(frame_pos).find(|p| p.known()) {
                e = e.at(pos);
            }
        }
        if e.line == 0 || self.is_system_file(e.file_id) {
            // an error inside one of the system's own Lisp files (core.lisp, prelude.lisp) is reported at
            // the user's form that led there: that is the line the user can change
            if let Some(pos) = m.frames.iter().rev().map(frame_pos).find(|p| p.known() && !self.is_system_file(p.file)) {
                e.set_pos(pos);
            }
            e = e.at(self.top_pos);
        }
        if e.trace.is_empty() {
            for f in m.frames.iter().rev() {
                if let Frame::Fn { def, .. } = f {
                    if e.trace.len() == 12 {
                        break;
                    }
                    let name = def.display_name();
                    if !name.starts_with('%') {
                        e.trace.push(Rc::from(name));
                    }
                }
            }
        }
        self.unwind(m, Unwind::Error(e))
    }

    pub(crate) fn budget_error(&self) -> Error {
        if self.inside_process() {
            return err_limit(format!("step budget exceeded: a process may take {} steps in one frame", self.process_steps()))
                .with_hint("a loop without a (suspend) in it? (suspend) lets the frame end. All the handlers of a process share the steps of one frame")
                .at(self.last_pos);
        }
        err_limit(format!("step budget exceeded after {} steps", self.step_budget))
            .with_hint("an endless loop or runaway recursion? If the work really is this long, raise the budget (goal --steps N, or \"steps\": N with goal.eval)")
            .at(self.last_pos)
    }

    fn step(&mut self, m: &mut Machine) -> Result<Option<Outcome>, Error> {
        match std::mem::replace(&mut m.ctl, Ctl::Idle) {
            Ctl::Idle => Err(Error::new(ErrorKind::Internal, "the machine has nothing to run")),
            Ctl::Eval(node, env) => {
                self.steps += 1;
                if self.steps > self.step_budget {
                    return Err(self.budget_error());
                }
                self.eval_node(m, node, env)
            }
            Ctl::Ret(v) => match m.frames.pop() {
                None => Ok(Some(Outcome::Done(v))),
                Some(frame) => self.resume(m, frame, v),
            },
        }
    }

    fn eval_node(&mut self, m: &mut Machine, node: N, env: Env) -> Result<Option<Outcome>, Error> {
        match &*node {
            Node::Const(v) => m.ctl = Ctl::Ret(v.clone()),
            Node::Var(s, pos) => {
                let v = self.lookup(&env, *s, false).map_err(|e| e.at(*pos))?;
                m.ctl = Ctl::Ret(v);
            }
            Node::If(test, then, els) => {
                m.frames.push(Frame::If { then: then.clone(), els: els.clone(), env: env.clone() });
                m.ctl = Ctl::Eval(test.clone(), env);
            }
            Node::Seq(body) => {
                m.frames.push(Frame::Seq { body: body.clone(), next: 1, env: env.clone() });
                m.ctl = Ctl::Eval(body[0].clone(), env);
            }
            Node::Define { name, value, doc, constant, pos } => {
                m.frames.push(Frame::Define { name: *name, doc: doc.clone(), constant: *constant, pos: *pos });
                m.ctl = Ctl::Eval(value.clone(), env);
            }
            Node::SetVar { name, value, pos } => {
                m.frames.push(Frame::SetVar { name: *name, env: env.clone(), pos: *pos });
                m.ctl = Ctl::Eval(value.clone(), env);
            }
            Node::SetPath { name, steps, exprs, pos } => {
                return self.collect(m, exprs.clone(), Vec::with_capacity(exprs.len()), env, Then::SetPath { name: *name, steps: steps.clone(), pos: *pos });
            }
            Node::Lambda { def, is_macro } => {
                let c = Rc::new(Closure { def: def.clone(), env });
                m.ctl = Ctl::Ret(if *is_macro { Value::Macro(c) } else { Value::Func(c) });
            }
            Node::Let { names, inits, body } => {
                return self.collect(m, inits.clone(), Vec::with_capacity(inits.len()), env, Then::Let { names: names.clone(), body: body.clone() });
            }
            Node::While { test, body, until } => {
                if *until {
                    m.frames.push(Frame::While { test: test.clone(), body: body.clone(), until: true, env: env.clone(), in_body: true });
                    m.ctl = Ctl::Eval(body.clone(), env);
                } else {
                    m.frames.push(Frame::While { test: test.clone(), body: body.clone(), until: false, env: env.clone(), in_body: false });
                    m.ctl = Ctl::Eval(test.clone(), env);
                }
            }
            Node::For { kind, var, source, body, result, pos } => {
                m.frames.push(Frame::ForStart { kind: *kind, var: *var, body: body.clone(), result: result.clone(), env: env.clone(), pos: *pos });
                m.ctl = Ctl::Eval(source.clone(), env);
            }
            Node::Break(value, _) => match value {
                Some(v) => {
                    m.frames.push(Frame::BreakWith);
                    m.ctl = Ctl::Eval(v.clone(), env);
                }
                None => self.unwind(m, Unwind::Break(Value::Bool(false)))?,
            },
            Node::Continue(_) => self.unwind(m, Unwind::Continue)?,
            Node::Block { name, body } => {
                m.frames.push(Frame::Block { name: *name });
                m.ctl = Ctl::Eval(body.clone(), env);
            }
            Node::ReturnFrom { name, value, .. } => match value {
                Some(v) => {
                    m.frames.push(Frame::ReturnFromWith(*name));
                    m.ctl = Ctl::Eval(v.clone(), env);
                }
                None => self.unwind(m, Unwind::ReturnFrom(*name, Value::Nil))?,
            },
            Node::Return(value, _) => match value {
                Some(v) => {
                    m.frames.push(Frame::ReturnWith);
                    m.ctl = Ctl::Eval(v.clone(), env);
                }
                None => self.unwind(m, Unwind::Return(Value::Nil))?,
            },
            Node::And(nodes) => {
                m.frames.push(Frame::And { rest: nodes.clone(), next: 1, env: env.clone() });
                m.ctl = Ctl::Eval(nodes[0].clone(), env);
            }
            Node::Or(nodes) => {
                m.frames.push(Frame::Or { rest: nodes.clone(), next: 1, env: env.clone() });
                m.ctl = Ctl::Eval(nodes[0].clone(), env);
            }
            Node::Call { parts, head, pos } => {
                self.last_pos = *pos;
                let mut vals: Vec<Value> = Vec::with_capacity(parts.len());
                let mut engine = false;
                if let (Some(h), Node::Var(s, _)) = (head, &*parts[0]) {
                    match self.lookup_opt(&env, *s) {
                        Some(v) => vals.push(v),
                        None if h.name().contains('.') => {
                            engine = true;
                            vals.push(Value::Sym(*h));
                        }
                        None => return Err(self.unbound(&env, *s, true).at(*pos)),
                    }
                }
                return self.collect(m, parts.clone(), vals, env, Then::Call { engine, pos: *pos });
            }
            Node::Arrow { steps, exprs, pos } => {
                return self.collect(m, exprs.clone(), Vec::with_capacity(exprs.len()), env, Then::Arrow { steps: steps.clone(), pos: *pos });
            }
            Node::VecLit(items) => {
                return self.collect(m, items.clone(), Vec::with_capacity(items.len()), env, Then::Vector);
            }
            Node::MapLit { keys, vals } => {
                return self.collect(m, vals.clone(), Vec::with_capacity(vals.len()), env, Then::Map(keys.clone()));
            }
            Node::The { to_int, value, pos } => {
                m.frames.push(Frame::The { to_int: *to_int, pos: *pos });
                m.ctl = Ctl::Eval(value.clone(), env);
            }
            Node::Try { body, catch, finally } => {
                m.frames.push(Frame::Try { catch: catch.clone(), finally: finally.clone(), env: env.clone() });
                m.ctl = Ctl::Eval(body.clone(), env);
            }
            Node::Default { name, value } => {
                if matches!(env.lookup(*name), Some(Value::Unset)) {
                    m.frames.push(Frame::Default { name: *name, env: env.clone() });
                    m.ctl = Ctl::Eval(value.clone(), env);
                } else {
                    m.ctl = Ctl::Ret(Value::Nil);
                }
            }
        }
        Ok(None)
    }

    /// Evaluates `nodes[vals.len()..]` in order (constants and variables on the spot), then acts on the values.
    fn collect(&mut self, m: &mut Machine, nodes: Rc<[N]>, mut vals: Vec<Value>, env: Env, then: Then) -> Result<Option<Outcome>, Error> {
        loop {
            let i = vals.len();
            if i == nodes.len() {
                return self.finish(m, vals, env, then);
            }
            match &*nodes[i] {
                Node::Const(v) => vals.push(v.clone()),
                Node::Var(s, _) => {
                    let v = self.lookup(&env, *s, false).map_err(|e| e.at(then.pos()))?;
                    vals.push(v);
                }
                _ => {
                    let n = nodes[i].clone();
                    m.frames.push(Frame::Collect { nodes, vals, env: env.clone(), then });
                    m.ctl = Ctl::Eval(n, env);
                    return Ok(None);
                }
            }
        }
    }

    fn finish(&mut self, m: &mut Machine, vals: Vec<Value>, env: Env, then: Then) -> Result<Option<Outcome>, Error> {
        match then {
            Then::Call { engine, pos } => {
                if engine {
                    let method = match &vals[0] {
                        Value::Sym(s) => s.name(),
                        _ => Rc::from(""),
                    };
                    let params = self.engine_params(&method, &vals[1..]).map_err(|e| e.at(pos))?;
                    return Ok(Some(Outcome::Host(HostRequest { method, params, pos })));
                }
                return self.apply(m, &vals[0], &vals[1..], pos).map_err(|e| e.at(pos));
            }
            Then::Vector => m.ctl = Ctl::Ret(Value::vec(vals)),
            Then::Map(keys) => {
                let entries = keys.iter().cloned().zip(vals).collect();
                m.ctl = Ctl::Ret(Value::map(entries));
            }
            Then::Arrow { steps, pos } => {
                let mut cur = vals[0].clone();
                for step in steps.iter() {
                    cur = self.arrow_step(&cur, step, &vals, &env).map_err(|e| e.at(pos))?;
                }
                m.ctl = Ctl::Ret(cur);
            }
            Then::SetPath { name, steps, pos } => {
                self.check_settable(&env, name).map_err(|e| e.at(pos))?;
                // The value is taken out of its variable while it is changed. Then nothing else holds it,
                // so the change is made in place instead of on a copy of the whole vector or map; a part
                // that IS shared with another variable is copied first, so values still behave as values.
                let mut root = self.swap_variable(&env, name, Value::Unset);
                self.swapped = Some(name);
                let outcome = self.set_in(&mut root, &steps, &vals, &env, vals[0].clone());
                self.swapped = None;
                self.swap_variable(&env, name, root);
                outcome.map_err(|e| e.at(pos))?;
                self.note_changed(&env, name);
                m.ctl = Ctl::Ret(vals[0].clone());
            }
            Then::Let { names, body } => {
                let scope = env.child_with(names.iter().copied().zip(vals).collect());
                m.ctl = Ctl::Eval(body, scope);
            }
        }
        Ok(None)
    }

    fn resume(&mut self, m: &mut Machine, frame: Frame, v: Value) -> Result<Option<Outcome>, Error> {
        match frame {
            Frame::If { then, els, env } => {
                m.ctl = if v.truthy() {
                    Ctl::Eval(then, env)
                } else {
                    match els {
                        Some(e) => Ctl::Eval(e, env),
                        None => Ctl::Ret(Value::Bool(false)),
                    }
                };
            }
            Frame::Seq { body, next, env } => {
                let n = body[next].clone();
                if next + 1 < body.len() {
                    m.frames.push(Frame::Seq { body, next: next + 1, env: env.clone() });
                }
                m.ctl = Ctl::Eval(n, env);
            }
            Frame::Define { name, doc, constant, pos } => {
                self.define_global(name, v.clone(), constant, doc).map_err(|e| e.at(pos))?;
                m.ctl = Ctl::Ret(v);
            }
            Frame::SetVar { name, env, pos } => {
                self.set_variable(&env, name, v.clone()).map_err(|e| e.at(pos))?;
                m.ctl = Ctl::Ret(v);
            }
            Frame::Collect { nodes, mut vals, env, then } => {
                vals.push(v);
                return self.collect(m, nodes, vals, env, then);
            }
            Frame::While { test, body, until, env, in_body } => {
                if in_body {
                    m.frames.push(Frame::While { test: test.clone(), body, until, env: env.clone(), in_body: false });
                    m.ctl = Ctl::Eval(test, env);
                } else if v.truthy() != until {
                    m.frames.push(Frame::While { test, body: body.clone(), until, env: env.clone(), in_body: true });
                    m.ctl = Ctl::Eval(body, env);
                } else {
                    m.ctl = Ctl::Ret(Value::Bool(false));
                }
            }
            Frame::ForStart { kind, var, body, result, env, pos } => {
                let state = match kind {
                    ForKind::Up | ForKind::Down => {
                        let Some(n) = index_of_value(&v) else {
                            let word = if kind == ForKind::Up { "dotimes" } else { "countdown" };
                            return Err(err_type(format!("{word} needs a whole number to count to, got {}", v.describe())).at(pos));
                        };
                        if kind == ForKind::Up { ForState::Up { next: 0, end: n } } else { ForState::Down { next: n - 1 } }
                    }
                    ForKind::Each => match v.seq_items() {
                        Some(items) => ForState::Each { items, next: 0 },
                        None => {
                            let hint = if matches!(v, Value::Map(_)) { "to walk a map use (dolist (kv (entries m)) ...): each kv is [key value]" } else { "" };
                            return Err(err_type(format!("this loop walks a list or a vector, not {}", v.describe())).with_hint(hint).at(pos));
                        }
                    },
                };
                self.for_next(m, var, state, body, result, env);
            }
            Frame::For { var, state, body, result, env } => self.for_next(m, var, state, body, result, env),
            Frame::Block { .. } => m.ctl = Ctl::Ret(v),
            Frame::Fn { .. } => {
                m.depth -= 1;
                m.ctl = Ctl::Ret(v);
            }
            Frame::And { rest, next, env } => {
                if !v.truthy() || next == rest.len() {
                    m.ctl = Ctl::Ret(v);
                } else {
                    let n = rest[next].clone();
                    m.frames.push(Frame::And { rest, next: next + 1, env: env.clone() });
                    m.ctl = Ctl::Eval(n, env);
                }
            }
            Frame::Or { rest, next, env } => {
                if v.truthy() || next == rest.len() {
                    m.ctl = Ctl::Ret(v);
                } else {
                    let n = rest[next].clone();
                    m.frames.push(Frame::Or { rest, next: next + 1, env: env.clone() });
                    m.ctl = Ctl::Eval(n, env);
                }
            }
            Frame::Try { finally, env, .. } => match finally {
                Some(fin) => {
                    m.frames.push(Frame::Resume(Unwind::Value(v)));
                    m.ctl = Ctl::Eval(fin, env);
                }
                None => m.ctl = Ctl::Ret(v),
            },
            Frame::Resume(u) => match u {
                Unwind::Value(original) => m.ctl = Ctl::Ret(original),
                other => self.unwind(m, other)?,
            },
            Frame::Default { name, env } => {
                env.set(name, v);
                m.ctl = Ctl::Ret(Value::Nil);
            }
            Frame::The { to_int, pos } => {
                let out = match (&v, to_int) {
                    (Value::Int(_), true) | (Value::Float(_), false) => v.clone(),
                    (Value::Float(f), true) => {
                        if !f.is_finite() || f.abs() >= 9.2e18 {
                            return Err(err_value(format!("(the int {v}) does not fit in an integer")).at(pos));
                        }
                        Value::Int(f.trunc() as i64)
                    }
                    (Value::Int(i), false) => Value::Float(*i as f64),
                    _ => return Err(err_type(format!("the converts numbers; got {}", v.describe())).at(pos)),
                };
                m.ctl = Ctl::Ret(out);
            }
            Frame::BreakWith => self.unwind(m, Unwind::Break(v))?,
            Frame::ReturnWith => self.unwind(m, Unwind::Return(v))?,
            Frame::ReturnFromWith(name) => self.unwind(m, Unwind::ReturnFrom(name, v))?,
        }
        Ok(None)
    }

    fn for_next(&mut self, m: &mut Machine, var: Symbol, state: ForState, body: N, result: Option<N>, env: Env) {
        let (item, state) = match state {
            ForState::Up { next, end } => {
                if next < end {
                    (Some(Value::Int(next)), ForState::Up { next: next + 1, end })
                } else {
                    (None, ForState::Up { next, end })
                }
            }
            ForState::Down { next } => {
                if next >= 0 {
                    (Some(Value::Int(next)), ForState::Down { next: next - 1 })
                } else {
                    (None, ForState::Down { next })
                }
            }
            ForState::Each { mut items, next } => {
                if next < items.len() {
                    let item = std::mem::replace(&mut items[next], Value::Nil);
                    (Some(item), ForState::Each { items, next: next + 1 })
                } else {
                    (None, ForState::Each { items, next })
                }
            }
        };
        match item {
            Some(x) => {
                // a fresh variable every pass, so a closure made in the body keeps its own value. The new
                // scope is an allocation, which costs more than a step: count it, so that a loop of
                // millions of empty passes still reaches the budget in about a second
                self.steps = self.steps.saturating_add(2);
                let scope = env.child_with(vec![(var, x)]);
                m.frames.push(Frame::For { var, state, body: body.clone(), result, env });
                m.ctl = Ctl::Eval(body, scope);
            }
            None => match result {
                Some(r) => {
                    let last = match state {
                        ForState::Up { end, .. } => Value::Int(end.max(0)),
                        _ => Value::Nil,
                    };
                    m.ctl = Ctl::Eval(r, env.child_with(vec![(var, last)]));
                }
                None => m.ctl = Ctl::Ret(Value::Bool(false)),
            },
        }
    }

    /// Moves through the frames for an error, `break`, `continue`, `return` or `return-from`.
    pub(crate) fn unwind(&mut self, m: &mut Machine, mut u: Unwind) -> Result<(), Error> {
        loop {
            let Some(frame) = m.frames.pop() else {
                return match u {
                    Unwind::Error(e) => Err(e),
                    Unwind::Value(v) => {
                        m.ctl = Ctl::Ret(v);
                        Ok(())
                    }
                    Unwind::Break(_) | Unwind::Continue => Err(Error::new(ErrorKind::Internal, "break or continue with no loop to leave")),
                    Unwind::Return(_) => Err(Error::new(ErrorKind::Internal, "return with no function to leave")),
                    Unwind::ReturnFrom(name, _) => Err(Error::new(ErrorKind::Internal, format!("return-from {} with no such block", name.name()))),
                };
            };
            match frame {
                Frame::Try { catch, finally, env } => {
                    // a limit error ends the form at once: with the budget gone not even a cleanup can run
                    if matches!(&u, Unwind::Error(e) if e.kind == ErrorKind::Limit) {
                        continue;
                    }
                    // `go` and `deactivate` leave a handler for good: no catch may hold them back, but
                    // the cleanup of everything they leave still runs
                    let leaving = matches!(&u, Unwind::Error(e) if !e.catchable());
                    if let (false, Unwind::Error(e), Some((var, handler))) = (leaving, &u, &catch) {
                        let caught = self.error_value(e);
                        if finally.is_some() {
                            // the cleanup still has to run after the handler
                            m.frames.push(Frame::Try { catch: None, finally, env: env.clone() });
                        }
                        m.ctl = Ctl::Eval(handler.clone(), env.child_with(vec![(*var, caught)]));
                        return Ok(());
                    }
                    if let Some(fin) = finally {
                        m.frames.push(Frame::Resume(u));
                        m.ctl = Ctl::Eval(fin, env);
                        return Ok(());
                    }
                }
                Frame::While { test, body, until, env, .. } => match u {
                    Unwind::Break(v) => {
                        m.ctl = Ctl::Ret(v);
                        return Ok(());
                    }
                    Unwind::Continue => {
                        m.frames.push(Frame::While { test: test.clone(), body, until, env: env.clone(), in_body: false });
                        m.ctl = Ctl::Eval(test, env);
                        return Ok(());
                    }
                    _ => {}
                },
                Frame::For { var, state, body, result, env } => match u {
                    Unwind::Break(v) => {
                        m.ctl = Ctl::Ret(v);
                        return Ok(());
                    }
                    Unwind::Continue => {
                        self.for_next(m, var, state, body, result, env);
                        return Ok(());
                    }
                    _ => {}
                },
                Frame::Fn { .. } => {
                    m.depth -= 1;
                    if let Unwind::Return(v) = u {
                        m.ctl = Ctl::Ret(v);
                        return Ok(());
                    }
                }
                Frame::Block { name } => {
                    if matches!(&u, Unwind::ReturnFrom(n, _) if *n == name) {
                        if let Unwind::ReturnFrom(_, v) = u {
                            m.ctl = Ctl::Ret(v);
                        }
                        return Ok(());
                    }
                }
                // A finally part was running, and this is what it interrupted. A `go` or a `deactivate`
                // that was under way cannot be held back from in there: a break, a continue or a return
                // made in that part does not call it off, and an error raised in it is reported as a
                // cleanup that failed while the change carries on (so no catch further out gets it).
                Frame::Resume(held) => {
                    if matches!(&held, Unwind::Error(e) if e.kind == ErrorKind::Control) {
                        match &u {
                            // out of steps, which ends the handler; or a `deactivate` made in the part,
                            // which is a change of its own and goes ahead
                            Unwind::Error(e) if !e.catchable() => {}
                            Unwind::Error(e) => {
                                if self.cleanup_failed(e) {
                                    u = held;
                                }
                            }
                            _ => u = held,
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // calls
    // -----------------------------------------------------------------------------------------

    pub(crate) fn apply(&mut self, m: &mut Machine, f: &Value, args: &[Value], pos: Pos) -> Result<Option<Outcome>, Error> {
        match f {
            Value::Native(n) => {
                check_native_arity(n, args.len())?;
                self.steps += 1;
                match n.kind {
                    NativeKind::Plain(func) => {
                        // nearly every built-in that takes a string reads all of it
                        let bytes: usize = args.iter().map(|a| if let Value::Str(s) = a { s.len() } else { 0 }).sum();
                        if bytes >= 64 {
                            self.charge(bytes / 64)?;
                        }
                        let v = func(self, args)?;
                        m.ctl = Ctl::Ret(v);
                        Ok(None)
                    }
                    NativeKind::Op(op) => self.do_op(m, op, args, pos),
                }
            }
            Value::Func(c) => {
                self.enter(m, c, args, pos)?;
                Ok(None)
            }
            Value::Key(k) => {
                // a keyword called as a function reads a map: (:pos m)
                let name = k.name();
                let found = match args.first() {
                    Some(Value::Map(map)) => map.get(&name).cloned(),
                    Some(Value::Nil) => None,
                    Some(other) => return Err(err_type(format!("(:{name} x) reads a map, but x is {}", other.describe()))),
                    None => return Err(err_arity(format!("(:{name} map) needs the map to read"))),
                };
                m.ctl = Ctl::Ret(found.unwrap_or_else(|| args.get(1).cloned().unwrap_or(Value::Nil)));
                Ok(None)
            }
            Value::Macro(c) => Err(err_type(format!("{} is a macro: it can only be used at the head of a form, not passed or called as a value", c.def.display_name()))),
            other => Err(err_type(format!("cannot call {}: it is not a function", other.describe())).with_hint("the first word after ( must be a function, a macro or a special form; use '(...) or [...] for plain data")),
        }
    }

    /// The compiled body of a lambda, compiled again first if a macro changed since.
    fn body_of(&mut self, def: &Rc<LambdaDef>) -> Result<N, Error> {
        if let Some((epoch, node)) = &*def.compiled.borrow() {
            if *epoch == self.macro_epoch {
                return Ok(node.clone());
            }
        }
        self.compile_def_body(def, 0)
    }

    fn enter(&mut self, m: &mut Machine, c: &Rc<Closure>, args: &[Value], pos: Pos) -> Result<(), Error> {
        if m.depth >= self.depth_limit {
            return Err(err_limit(format!("recursion deeper than {} calls", self.depth_limit))
                .with_hint(format!("{} keeps calling itself; walk long lists with dolist, while or map instead of recursion", c.def.display_name())));
        }
        let body = self.body_of(&c.def)?;
        let vars = self.bind_params(&c.def, args)?;
        m.depth += 1;
        m.frames.push(Frame::Fn { def: c.def.clone(), pos });
        m.ctl = Ctl::Eval(body, c.env.child_with(vars));
        Ok(())
    }

    fn bind_params(&mut self, def: &LambdaDef, args: &[Value]) -> Result<Vec<(Symbol, Value)>, Error> {
        let p = &def.params;
        let fname = def.display_name();
        let shape = || format!("the call shape is {}", def.signature());
        let typed = |param: &crate::node::Param, v: Value| -> Result<Value, Error> {
            coerce(param.ty, v).map_err(|bad| err_type(format!("{fname}: the argument {} must be {}, got {}", param.name.name(), type_phrase(param.ty), bad.describe())).with_hint(shape()))
        };
        let mut vars: Vec<(Symbol, Value)> = Vec::with_capacity(p.req.len() + p.opt.len() + p.keys.len() + 2);
        if args.len() < p.req.len() {
            return Err(err_arity(format!("{fname} needs {} argument{}, got {}", p.req.len(), if p.req.len() == 1 { "" } else { "s" }, args.len())).with_hint(shape()));
        }
        let mut i = 0;
        for param in &p.req {
            vars.push((param.name, typed(param, args[i].clone())?));
            i += 1;
        }
        let takes_keys = p.takes_keys();
        for param in &p.opt {
            let supplied = i < args.len() && !(takes_keys && matches!(args[i], Value::Key(_)));
            if supplied {
                vars.push((param.name, typed(param, args[i].clone())?));
                i += 1;
            } else {
                vars.push((param.name, Value::Unset));
            }
        }
        if !takes_keys {
            match p.rest {
                Some(rest) => vars.push((rest, Value::list(args[i..].to_vec()))),
                None if i < args.len() => {
                    let most = p.req.len() + p.opt.len();
                    return Err(err_arity(format!("{fname} takes {}{} argument{}, got {}", if p.opt.is_empty() { "" } else { "at most " }, most, if most == 1 { "" } else { "s" }, args.len())).with_hint(shape()));
                }
                None => {}
            }
            return Ok(vars);
        }
        // named arguments: :key value pairs
        let mut key_vals: Vec<Option<Value>> = vec![None; p.keys.len()];
        let mut extra: Vec<(Rc<str>, Value)> = Vec::new();
        while i < args.len() {
            let Value::Key(k) = &args[i] else {
                if p.rest.is_some() {
                    break; // the remaining arguments are the &rest part
                }
                return Err(err_arity(format!("{fname}: expected a named argument (:name value) here, got {}", args[i].describe())).with_hint(shape()));
            };
            let slot = p.keys.iter().position(|param| param.name == *k);
            if slot.is_none() && p.keymap.is_none() {
                if p.rest.is_some() {
                    break; // an unknown keyword starts the &rest part
                }
                let accepted: Vec<String> = p.keys.iter().map(|param| format!(":{}", param.name.name())).collect();
                let names: Vec<Rc<str>> = p.keys.iter().map(|param| param.name.name()).collect();
                let close = closest(&k.name(), names.iter().map(|n| &**n));
                let mut hint = format!("{fname} accepts {}", accepted.join(" "));
                if let Some(c) = close.first() {
                    hint = format!("did you mean :{c}? {hint}");
                }
                return Err(err_arity(format!("{fname}: unknown named argument :{}", k.name())).with_hint(hint));
            }
            if i + 1 >= args.len() {
                return Err(err_arity(format!("{fname}: the named argument :{} has no value", k.name())).with_hint(shape()));
            }
            let value = args[i + 1].clone();
            match slot {
                Some(s) => {
                    if key_vals[s].is_some() {
                        return Err(err_arity(format!("{fname}: the named argument :{} is given twice", k.name())));
                    }
                    key_vals[s] = Some(typed(&p.keys[s], value)?);
                }
                None => {
                    let name = k.name();
                    if extra.iter().any(|(n, _)| *n == name) {
                        return Err(err_arity(format!("{fname}: the named argument :{} is given twice", name)));
                    }
                    extra.push((name, value));
                }
            }
            i += 2;
        }
        for (param, v) in p.keys.iter().zip(key_vals) {
            vars.push((param.name, v.unwrap_or(Value::Unset)));
        }
        if let Some(km) = p.keymap {
            vars.push((km, Value::map(extra)));
        }
        match p.rest {
            Some(rest) => vars.push((rest, Value::list(args[i..].to_vec()))),
            None if i < args.len() => return Err(err_arity(format!("{fname}: unexpected extra argument {}", args[i].describe())).with_hint(shape())),
            None => {}
        }
        Ok(vars)
    }

    fn do_op(&mut self, m: &mut Machine, op: Op, args: &[Value], pos: Pos) -> Result<Option<Outcome>, Error> {
        match op {
            Op::Apply => {
                let (f, rest) = args.split_first().expect("arity checked");
                let mut all: Vec<Value> = Vec::new();
                if let Some((last, firsts)) = rest.split_last() {
                    all.extend(firsts.iter().cloned());
                    match last.seq_items() {
                        Some(items) => all.extend(items),
                        None => return Err(err_type(format!("apply: the last argument must be a list or vector of arguments, got {}", last.describe()))),
                    }
                }
                self.apply(m, f, &all, pos)
            }
            Op::Eval => {
                let node = self.compile_top(&args[0])?;
                m.ctl = Ctl::Eval(node, Env::top());
                Ok(None)
            }
            Op::Engine => {
                let method: Rc<str> = match &args[0] {
                    Value::Str(s) => s.clone(),
                    Value::Sym(s) | Value::Key(s) => s.name(),
                    other => return Err(err_type(format!("engine: the method name must be a string, got {}", other.describe()))),
                };
                let params = self.engine_params(&method, &args[1..])?;
                Ok(Some(Outcome::Host(HostRequest { method, params, pos })))
            }
            Op::Suspend => {
                // The image may say that something is in the middle of being built (the vocabulary keeps
                // the working state of a definition in the image). Waiting for a frame there would leave
                // it open for whatever runs next, so it is refused where it stands.
                if let Some(Value::Str(what)) = self.global_value("%building") {
                    return Err(err_value(format!("(suspend) inside {what}: a definition is built in one go and cannot wait for a frame"))
                        .with_hint("finish the definition, then (suspend). To change a clip over several frames, define it again each time with new numbers")
                        .at(pos));
                }
                Ok(Some(Outcome::Suspend))
            }
        }
    }

    /// Calls a function to completion right now (for macro expansion and other internal needs).
    pub(crate) fn call_sync(&mut self, f: &Value, args: &[Value]) -> Result<Value, Error> {
        if self.sync_depth >= 24 {
            return Err(err_limit("macro expansion and eval are nested too deeply"));
        }
        let callee = match f {
            Value::Macro(c) => Value::Func(c.clone()),
            other => other.clone(),
        };
        self.sync_depth += 1;
        let mut m = Machine::new();
        let out = match self.apply(&mut m, &callee, args, Pos::NONE) {
            Ok(Some(outcome)) => self.finish_sync(&mut m, outcome),
            Ok(None) => self.run_sync(&mut m),
            Err(e) => Err(e),
        };
        self.sync_depth -= 1;
        out
    }

    /// Runs a machine to its end, answering engine calls through the host as they come.
    pub(crate) fn run_sync(&mut self, m: &mut Machine) -> Result<Value, Error> {
        let outcome = self.run(m)?;
        self.finish_sync(m, outcome)
    }

    fn finish_sync(&mut self, m: &mut Machine, mut outcome: Outcome) -> Result<Value, Error> {
        loop {
            match outcome {
                Outcome::Done(v) => return Ok(v),
                Outcome::Host(req) => match self.host_call(&req) {
                    Ok(v) => self.answer(m, v),
                    Err(e) => self.raise(m, e)?,
                },
                Outcome::Suspend => {
                    let e = Error::new(ErrorKind::Value, "(suspend) is only possible inside the :code of a running process").at(self.last_pos);
                    self.raise(m, e)?;
                }
            }
            outcome = self.run(m)?;
        }
    }

    pub(crate) fn expand_macro(&mut self, mac: &Rc<Closure>, args: Vec<Value>, pos: Pos) -> Result<Value, Error> {
        let expanded = self.call_sync(&Value::Macro(mac.clone()), &args).map_err(|mut e| {
            if e.kind != ErrorKind::Limit && !e.message.starts_with("while expanding") {
                e.message = format!("while expanding the macro {}: {}", mac.def.display_name(), e.message);
            }
            e.line = 0; // the position inside the macro's own text is not where the caller went wrong
            e.at(pos)
        })?;
        Ok(if pos.known() { stamp(&expanded, pos, 0) } else { expanded })
    }

    // -----------------------------------------------------------------------------------------
    // -> walks
    // -----------------------------------------------------------------------------------------

    fn missing_key(map: &crate::value::MapObj, name: &str) -> Error {
        let keys: Vec<&str> = map.0.iter().map(|(k, _)| &**k).collect();
        let close = closest(name, keys.iter().copied());
        let mut listed: Vec<String> = keys.iter().take(24).map(|k| k.to_string()).collect();
        if keys.len() > 24 {
            listed.push(format!("... ({} keys in all)", keys.len()));
        }
        let mut hint = if keys.is_empty() { String::from("the map is empty") } else { format!("the keys here are: {}", listed.join(", ")) };
        if let Some(c) = close.first() {
            hint = format!("did you mean {c}? {hint}");
        }
        err_value(format!("there is no key {name} here")).with_hint(hint)
    }

    fn index_into(&mut self, cur: &Value, idx: i64) -> Result<Value, Error> {
        let len = cur.seq_len().ok_or_else(|| err_type(format!("cannot index {}", cur.describe())))?;
        if idx == APPEND {
            return Err(err_value("(%end) names the place after the last element; it can only end the place of a set!"));
        }
        if idx < 0 || idx as usize >= len {
            return Err(err_value(format!("index {idx} is out of range: the sequence has {len} element{}", if len == 1 { "" } else { "s" })).with_hint("the first element is index 0"));
        }
        match cur {
            Value::Vec(v) => Ok(v.0[idx as usize].clone()),
            _ => {
                // reaching element idx of a list means walking idx cells
                self.charge(idx as usize / 8)?;
                let mut c = cur;
                let mut left = idx;
                loop {
                    match c {
                        Value::Pair(p) if left == 0 => return Ok(p.car.clone()),
                        Value::Pair(p) => {
                            left -= 1;
                            c = &p.cdr;
                        }
                        _ => return Err(Error::new(ErrorKind::Internal, "list shorter than its length")),
                    }
                }
            }
        }
    }

    /// Turns one step of a `->` walk into a concrete key or index for the value it is applied to.
    fn resolve_step(&self, cur: &Value, step: &Step, vals: &[Value], env: &Env) -> Result<Result<Rc<str>, i64>, Error> {
        match cur {
            Value::Map(_) => match step {
                Step::Name(name, _) => Ok(Ok(name.clone())),
                Step::Expr(i) => match vals[*i].key_name() {
                    Some(name) => Ok(Ok(name)),
                    None => Err(err_type(format!("a map is read by key (a keyword, string or symbol), not by {}", vals[*i].describe()))),
                },
            },
            Value::Pair(_) | Value::Empty | Value::Vec(_) => {
                let key = match step {
                    // the variable being changed is out of its slot right now: as an index it could
                    // only be the sequence itself
                    Step::Name(name, Some(sym)) if self.swapped == Some(*sym) => {
                        return Err(err_type(format!("a sequence is read by index (a whole number), not by {name}, which is the sequence that is being changed")));
                    }
                    Step::Name(_, Some(sym)) => self.lookup(env, *sym, false).map_err(|mut e| {
                        e.hint = Some(format!("this step is applied to a sequence, so {} is read as a variable holding an index", sym.name()));
                        e
                    })?,
                    Step::Name(name, None) => return Err(err_type(format!("a sequence is read by index (a number), not by the key {name}"))),
                    Step::Expr(i) => vals[*i].clone(),
                };
                // (%end) gives the built-in itself as its mark: no other value can be mistaken for it
                if matches!(&key, Value::Native(n) if n.name == "%end") {
                    return Ok(Err(APPEND));
                }
                match index_of_value(&key) {
                    // the one whole number that is used inside as the mark for "past the end"
                    Some(APPEND) => Err(err_value(format!("index {APPEND} is out of range")).with_hint("the first element is 0; negative indexes are not used")),
                    Some(i) => Ok(Err(i)),
                    None => Err(err_type(format!("a sequence is read by index (a whole number), not by {}", key.describe()))),
                }
            }
            Value::Nil => {
                let what = match step {
                    Step::Name(name, _) => name.to_string(),
                    Step::Expr(i) => vals[*i].to_string(),
                };
                Err(err_type(format!("-> reached nil before the step {what}: there is nothing to look into")).with_hint("an earlier step gave nil; (get m key default) reads a key that may be absent"))
            }
            other => Err(err_type(format!("-> can look into a map, a list or a vector, not {}", other.describe()))),
        }
    }

    fn arrow_step(&mut self, cur: &Value, step: &Step, vals: &[Value], env: &Env) -> Result<Value, Error> {
        match self.resolve_step(cur, step, vals, env)? {
            Ok(name) => match cur {
                Value::Map(m) => {
                    self.charge(m.0.len() / 16)?;
                    m.get(&name).cloned().ok_or_else(|| Interp::missing_key(m, &name))
                }
                _ => Err(Error::new(ErrorKind::Internal, "key on a non-map")),
            },
            Err(idx) => self.index_into(cur, idx),
        }
    }

    /// Replaces the place named by `steps` inside `cur` with `new`. A vector or map that nothing else
    /// holds is changed where it is; one that is shared is copied first (and the copy is charged), so
    /// no other variable ever sees the change. When this fails, `cur` still holds an equal value.
    fn set_in(&mut self, cur: &mut Value, steps: &[Step], vals: &[Value], env: &Env, new: Value) -> Result<(), Error> {
        let Some((step, rest)) = steps.split_first() else {
            *cur = new;
            return Ok(());
        };
        let too_long = || err_limit(format!("the sequence would have more than {} elements", crate::builtins::MAX_SEQ));
        match self.resolve_step(cur, step, vals, env)? {
            Ok(name) => {
                let Value::Map(m) = cur else {
                    return Err(Error::new(ErrorKind::Internal, "key on a non-map"));
                };
                // a map is searched entry by entry
                self.charge(m.0.len() / 16)?;
                match m.position(&name) {
                    Some(i) => {
                        if Rc::strong_count(m) > 1 {
                            self.charge(m.0.len() / 8)?;
                        }
                        self.set_in(&mut Rc::make_mut(m).0[i].1, rest, vals, env, new)
                    }
                    None if rest.is_empty() => {
                        if m.0.len() >= crate::builtins::MAX_SEQ {
                            return Err(too_long());
                        }
                        if Rc::strong_count(m) > 1 {
                            self.charge(m.0.len() / 8)?;
                        }
                        Rc::make_mut(m).0.push((name, new));
                        Ok(())
                    }
                    None => Err(Interp::missing_key(m, &name)),
                }
            }
            Err(idx) => match cur {
                Value::Vec(v) => {
                    let len = v.0.len();
                    if idx == APPEND {
                        if len >= crate::builtins::MAX_SEQ {
                            return Err(too_long());
                        }
                        if Rc::strong_count(v) > 1 {
                            self.charge(len / 8)?;
                        }
                        Rc::make_mut(v).0.push(Value::Nil);
                        let done = self.set_in(&mut Rc::make_mut(v).0[len], rest, vals, env, new);
                        if done.is_err() {
                            // nothing was stored: the vector is left as it was
                            Rc::make_mut(v).0.pop();
                        }
                        return done;
                    }
                    if idx < 0 || idx as usize >= len {
                        return Err(err_value(format!("index {idx} is out of range: the sequence has {len} element{}", if len == 1 { "" } else { "s" })).with_hint("the first element is index 0"));
                    }
                    if Rc::strong_count(v) > 1 {
                        self.charge(len / 8)?;
                    }
                    self.set_in(&mut Rc::make_mut(v).0[idx as usize], rest, vals, env, new)
                }
                _ => {
                    // a list shares its cells with every other list that has the same tail, so it is rebuilt
                    let Some(mut items) = cur.seq_items() else {
                        return Err(err_type(format!("cannot index {}", cur.describe())));
                    };
                    self.charge(items.len() * 2)?;
                    if idx == APPEND {
                        if items.len() >= crate::builtins::MAX_SEQ {
                            return Err(too_long());
                        }
                        items.push(Value::Nil);
                        let at = items.len() - 1;
                        self.set_in(&mut items[at], rest, vals, env, new)?;
                    } else {
                        if idx < 0 || idx as usize >= items.len() {
                            return Err(err_value(format!("index {idx} is out of range: the sequence has {} element{}", items.len(), if items.len() == 1 { "" } else { "s" })).with_hint("the first element is index 0"));
                        }
                        self.set_in(&mut items[idx as usize], rest, vals, env, new)?;
                    }
                    *cur = Value::list(items);
                    Ok(())
                }
            },
        }
    }

    // -----------------------------------------------------------------------------------------
    // errors as values
    // -----------------------------------------------------------------------------------------

    /// The map a `catch` clause receives.
    pub fn error_value(&self, e: &Error) -> Value {
        let mut entries: Vec<(Rc<str>, Value)> = vec![(Rc::from("kind"), Value::str(e.kind.word())), (Rc::from("message"), Value::str(&e.message))];
        if let Some(h) = &e.hint {
            entries.push((Rc::from("hint"), Value::str(h)));
        }
        if let Some(c) = e.code {
            entries.push((Rc::from("code"), Value::Int(c)));
        }
        if let Some(mth) = &e.method {
            entries.push((Rc::from("method"), Value::Str(mth.clone())));
        }
        if e.line != 0 {
            entries.push((Rc::from("line"), Value::Int(e.line as i64)));
            entries.push((Rc::from("col"), Value::Int(e.col as i64)));
        }
        if let Some(f) = &e.file {
            entries.push((Rc::from("file"), Value::Str(f.clone())));
        }
        if let Some(Value::Map(extra)) = &e.data {
            for (k, v) in extra.0.iter() {
                if !entries.iter().any(|(n, _)| n == k) {
                    entries.push((k.clone(), v.clone()));
                }
            }
        }
        Value::map(entries)
    }

    /// The error `raise` makes from a map (a caught error raised again keeps its kind and code).
    pub(crate) fn error_from_value(v: &Value) -> Error {
        let Value::Map(m) = v else {
            return Error::new(ErrorKind::User, crate::value::display_text(v));
        };
        let text = |key: &str| m.get(key).map(crate::value::display_text);
        let kind = match text("kind").as_deref() {
            Some("read") => ErrorKind::Read,
            Some("syntax") => ErrorKind::Syntax,
            Some("unbound") => ErrorKind::Unbound,
            Some("type") => ErrorKind::Type,
            Some("arity") => ErrorKind::Arity,
            Some("value") => ErrorKind::Value,
            Some("internal") => ErrorKind::Internal,
            Some("engine") => ErrorKind::Host(crate::host::HostErrorKind::Engine),
            Some("no-server") => ErrorKind::Host(crate::host::HostErrorKind::NoServer),
            Some("gone") => ErrorKind::Host(crate::host::HostErrorKind::Gone),
            Some("timeout") => ErrorKind::Host(crate::host::HostErrorKind::Timeout),
            Some("bad-reply") => ErrorKind::Host(crate::host::HostErrorKind::BadReply),
            Some("io") => ErrorKind::Host(crate::host::HostErrorKind::Io),
            Some("unsupported") => ErrorKind::Host(crate::host::HostErrorKind::Unsupported),
            _ => ErrorKind::User,
        };
        let mut e = Error::new(kind, text("message").unwrap_or_else(|| String::from("error")));
        e.hint = text("hint").filter(|h| !h.is_empty());
        e.code = match m.get("code") {
            Some(Value::Int(c)) => Some(*c),
            _ => None,
        };
        e.method = text("method").map(Rc::from);
        let extra: Vec<(Rc<str>, Value)> = m.0.iter().filter(|(k, _)| !matches!(&**k, "kind" | "message" | "hint" | "code" | "method" | "line" | "col" | "file")).cloned().collect();
        if !extra.is_empty() {
            e.data = Some(Value::map(extra));
        }
        e
    }
}

fn check_native_arity(n: &Native, got: usize) -> Result<(), Error> {
    let (min, max) = (n.min as usize, n.max as usize);
    if got >= min && (n.max == MANY || got <= max) {
        return Ok(());
    }
    let want = if n.max == MANY {
        format!("at least {min}")
    } else if min == max {
        format!("{min}")
    } else {
        format!("{min} to {max}")
    };
    Err(err_arity(format!("{} takes {want} argument{}, got {got}", n.name, if want == "1" { "" } else { "s" })).with_hint(format!("the call shape is {}", n.sig)))
}

/// Gives every pair of a macro expansion that has no position of its own the position of the macro
/// call, so an error in generated code points at the form the user wrote. Pairs that came from the
/// user's text (the macro's arguments) keep their own positions.
fn stamp(form: &Value, pos: Pos, depth: usize) -> Value {
    match form {
        Value::Pair(first) if !first.pos.known() && depth < 64 => {
            let mut items: Vec<Value> = Vec::new();
            let mut cur = form.clone();
            let tail = loop {
                let next = match &cur {
                    Value::Pair(p) if !p.pos.known() => {
                        items.push(stamp(&p.car, pos, depth + 1));
                        p.cdr.clone()
                    }
                    other => break other.clone(),
                };
                cur = next;
            };
            let mut out = tail;
            for item in items.into_iter().rev() {
                out = Value::cons_at(item, out, pos);
            }
            out
        }
        _ => form.clone(),
    }
}
