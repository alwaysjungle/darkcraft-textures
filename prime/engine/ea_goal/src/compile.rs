//! The compiler: a form (data) becomes a `Node` tree. Macros are expanded here and every special
//! form is checked here, so a malformed form is reported when it is defined, with its position.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::Interp;
use crate::node::{ForKind, LambdaDef, N, Node, Param, Params, Step, Ty};
use crate::value::{Error, Pos, Symbol, Value, err_syntax};

/// The special forms. Everything else in head position is a macro or a call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Special {
    Quote,
    Quasiquote,
    Unquote,
    UnquoteSplicing,
    If,
    Cond,
    When,
    Unless,
    And,
    Or,
    Begin,
    Define,
    Defconstant,
    Defun,
    Defmacro,
    Lambda,
    Let,
    LetStar,
    Set,
    While,
    Until,
    Loop,
    Dotimes,
    Countdown,
    Dolist,
    Break,
    Continue,
    Block,
    ReturnFrom,
    Return,
    Arrow,
    The,
    Try,
}

/// Name and meaning of every special form.
pub const SPECIALS: &[(&str, Special)] = &[
    ("quote", Special::Quote),
    ("quasiquote", Special::Quasiquote),
    ("unquote", Special::Unquote),
    ("unquote-splicing", Special::UnquoteSplicing),
    ("if", Special::If),
    ("cond", Special::Cond),
    ("when", Special::When),
    ("unless", Special::Unless),
    ("and", Special::And),
    ("or", Special::Or),
    ("begin", Special::Begin),
    ("define", Special::Define),
    ("defconstant", Special::Defconstant),
    ("defglobalconstant", Special::Defconstant),
    ("defun", Special::Defun),
    ("defmacro", Special::Defmacro),
    ("lambda", Special::Lambda),
    ("let", Special::Let),
    ("let*", Special::LetStar),
    ("set!", Special::Set),
    ("while", Special::While),
    ("until", Special::Until),
    ("loop", Special::Loop),
    ("dotimes", Special::Dotimes),
    ("countdown", Special::Countdown),
    ("dolist", Special::Dolist),
    ("break", Special::Break),
    ("continue", Special::Continue),
    ("block", Special::Block),
    ("return-from", Special::ReturnFrom),
    ("return", Special::Return),
    ("->", Special::Arrow),
    ("the", Special::The),
    ("try", Special::Try),
];

/// How deep forms and macro expansions may nest before the compiler refuses.
const MAX_DEPTH: usize = 200;

/// What the compiler knows about the place a form sits in.
pub struct Ctx {
    /// Local variable names in scope, innermost last.
    pub locals: Vec<Symbol>,
    /// Loops around this form inside the current function.
    pub loops: u32,
    pub in_fn: bool,
    /// Named blocks around this form inside the current function.
    pub blocks: Vec<Symbol>,
    pub depth: usize,
}

impl Ctx {
    pub fn top() -> Ctx {
        Ctx { locals: Vec::new(), loops: 0, in_fn: false, blocks: Vec::new(), depth: 0 }
    }

    fn is_local(&self, s: Symbol) -> bool {
        self.locals.contains(&s)
    }
}

fn node(n: Node) -> N {
    Rc::new(n)
}

fn constant(v: Value) -> N {
    Rc::new(Node::Const(v))
}

fn const_of(n: &N) -> Option<&Value> {
    match &**n {
        Node::Const(v) => Some(v),
        _ => None,
    }
}

/// `begin` over the nodes: nothing is `nil`, one form is itself.
fn seq(mut nodes: Vec<N>) -> N {
    match nodes.len() {
        0 => constant(Value::Nil),
        1 => nodes.pop().expect("one node"),
        _ => node(Node::Seq(Rc::from(nodes))),
    }
}

/// The elements of a proper list. `None` for a dotted list or anything that is not a list.
fn list_items(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Empty | Value::Pair(_) => v.seq_items(),
        _ => None,
    }
}

fn is_sym(v: &Value, name: &str) -> bool {
    matches!(v, Value::Sym(s) if &*s.name() == name)
}

impl Interp {
    /// Compiles a top-level form.
    pub(crate) fn compile_top(&mut self, form: &Value) -> Result<N, Error> {
        let mut ctx = Ctx::top();
        self.compile(form, &mut ctx)
    }

    pub(crate) fn compile(&mut self, form: &Value, ctx: &mut Ctx) -> Result<N, Error> {
        ctx.depth += 1;
        let out = if ctx.depth > MAX_DEPTH {
            Err(crate::value::err_limit(format!("forms are nested deeper than {MAX_DEPTH} (after macro expansion)")).with_hint("does a macro expand into itself without end?"))
        } else {
            self.compile_inner(form, ctx)
        };
        ctx.depth -= 1;
        out.map_err(|e| e.at(form.pos()))
    }

    fn compile_each(&mut self, forms: &[Value], ctx: &mut Ctx) -> Result<Vec<N>, Error> {
        forms.iter().map(|f| self.compile(f, ctx)).collect()
    }

    fn compile_body_forms(&mut self, forms: &[Value], ctx: &mut Ctx) -> Result<N, Error> {
        Ok(seq(self.compile_each(forms, ctx)?))
    }

    fn compile_inner(&mut self, form: &Value, ctx: &mut Ctx) -> Result<N, Error> {
        match form {
            Value::Sym(s) => {
                if !ctx.is_local(*s) && self.specials.contains_key(s) {
                    return Err(err_syntax(format!("{} is a special form; it has no value of its own", s.name())).with_hint(format!("write a whole form: ({} ...)", s.name())));
                }
                Ok(node(Node::Var(*s, Pos::NONE)))
            }
            Value::Pair(_) => self.compile_list(form, ctx),
            Value::Vec(items) => {
                let nodes = self.compile_each(&items.0, ctx)?;
                if nodes.iter().all(|n| const_of(n).is_some()) {
                    return Ok(constant(Value::vec(nodes.iter().map(|n| const_of(n).expect("const").clone()).collect())));
                }
                Ok(node(Node::VecLit(Rc::from(nodes))))
            }
            Value::Map(m) => {
                let keys: Vec<Rc<str>> = m.0.iter().map(|(k, _)| k.clone()).collect();
                let forms: Vec<Value> = m.0.iter().map(|(_, v)| v.clone()).collect();
                let vals = self.compile_each(&forms, ctx)?;
                if vals.iter().all(|n| const_of(n).is_some()) {
                    let entries = keys.into_iter().zip(vals.iter().map(|n| const_of(n).expect("const").clone())).collect();
                    return Ok(constant(Value::map(entries)));
                }
                Ok(node(Node::MapLit { keys: Rc::from(keys), vals: Rc::from(vals) }))
            }
            other => Ok(constant(other.clone())),
        }
    }

    fn compile_list(&mut self, form: &Value, ctx: &mut Ctx) -> Result<N, Error> {
        let pos = form.pos();
        let Some(items) = list_items(form) else {
            return Err(err_syntax("a form to evaluate cannot be a dotted list").at(pos));
        };
        let (head, args) = (&items[0], &items[1..]);
        match head {
            Value::Sym(s) => {
                if !ctx.is_local(*s) {
                    if let Some(sp) = self.specials.get(s).copied() {
                        return self.compile_special(sp, args, pos, ctx);
                    }
                    if let Some(mac) = self.global_macro(*s) {
                        let expanded = self.expand_macro(&mac, args.to_vec(), pos)?;
                        return self.compile(&expanded, ctx).map_err(|e| e.at(pos));
                    }
                    self.called_heads.insert(*s);
                }
                let mut parts = vec![node(Node::Var(*s, pos))];
                parts.extend(self.compile_each(args, ctx)?);
                Ok(node(Node::Call { parts: Rc::from(parts), head: Some(*s), pos }))
            }
            Value::Key(_) => {
                // (:key map) and (:key map default) read a map, as (get map :key default)
                if args.is_empty() || args.len() > 2 {
                    return Err(err_syntax(format!("{head} in head position reads a map: ({head} map) or ({head} map default)")).at(pos));
                }
                let mut parts = vec![constant(self.native_value("get")), self.compile(&args[0], ctx)?, constant(head.clone())];
                if let Some(d) = args.get(1) {
                    parts.push(self.compile(d, ctx)?);
                }
                Ok(node(Node::Call { parts: Rc::from(parts), head: None, pos }))
            }
            _ => {
                let mut parts = vec![self.compile(head, ctx)?];
                parts.extend(self.compile_each(args, ctx)?);
                Ok(node(Node::Call { parts: Rc::from(parts), head: None, pos }))
            }
        }
    }

    /// A name for a LOCAL variable (let, a parameter, a loop variable). It cannot be the name of one of the
    /// system's macros (case, target, beat, ...): the variable would hide the macro for the rest of its
    /// scope, and the next (target ...) there would fail in a puzzling way. A macro of the user's own is
    /// simply hidden by the local, as any global is.
    fn check_local(&self, v: &Value, what: &str, pos: Pos) -> Result<Symbol, Error> {
        let s = self.check_name(v, what, pos)?;
        if self.globals.get(s.0 as usize).is_some_and(|g| g.system && matches!(g.value, Some(Value::Macro(_)))) {
            return Err(err_syntax(format!("{} is one of the system's macros and cannot be used as {what}", s.name())).with_hint("a variable of that name would hide the macro; pick another name").at(pos));
        }
        Ok(s)
    }

    fn check_name(&self, v: &Value, what: &str, pos: Pos) -> Result<Symbol, Error> {
        match v {
            Value::Sym(s) => {
                // block is the one special form that may also name a variable: GOAL's event handlers call
                // their fourth parameter block, (behavior (proc argc message block) ...)
                if self.specials.contains_key(s) && &*s.name() != "block" {
                    return Err(err_syntax(format!("{} is a special form and cannot be used as {what}", s.name())).at(pos));
                }
                if s.name().starts_with('&') {
                    return Err(err_syntax(format!("{} cannot be used as {what}: names starting with & are parameter-list markers", s.name())).at(pos));
                }
                Ok(*s)
            }
            other => Err(err_syntax(format!("{what} must be a symbol, not {}", other.describe())).at(pos)),
        }
    }

    fn compile_special(&mut self, sp: Special, args: &[Value], pos: Pos, ctx: &mut Ctx) -> Result<N, Error> {
        match sp {
            Special::Quote => match args {
                [x] => Ok(constant(x.clone())),
                _ => Err(err_syntax("quote takes exactly one form: (quote x) or 'x").at(pos)),
            },
            Special::Quasiquote => match args {
                [x] => self.quasi(x, 1, ctx),
                _ => Err(err_syntax("quasiquote takes exactly one form").at(pos)),
            },
            Special::Unquote | Special::UnquoteSplicing => Err(err_syntax("an unquote (, or ,@) is only meaningful inside a quasiquote (`)").at(pos)),
            Special::If => match args {
                [test, then] => Ok(node(Node::If(self.compile(test, ctx)?, self.compile(then, ctx)?, None))),
                [test, then, els] => Ok(node(Node::If(self.compile(test, ctx)?, self.compile(then, ctx)?, Some(self.compile(els, ctx)?)))),
                _ => Err(err_syntax(format!("if takes a test, one then-form and at most one else-form; this one has {} parts", args.len()))
                    .with_hint("wrap several forms in (begin ...), or use when / unless / cond")
                    .at(pos)),
            },
            Special::Cond => self.compile_cond(args, pos, ctx),
            Special::When | Special::Unless => {
                let Some((test, body)) = args.split_first() else {
                    return Err(err_syntax("when and unless need a test: (when test body...)").at(pos));
                };
                let test = self.compile(test, ctx)?;
                let body = self.compile_body_forms(body, ctx)?;
                Ok(if sp == Special::When { node(Node::If(test, body, None)) } else { node(Node::If(test, constant(Value::Bool(false)), Some(body))) })
            }
            Special::And | Special::Or => {
                let mut nodes = self.compile_each(args, ctx)?;
                Ok(match nodes.len() {
                    0 => constant(Value::Bool(sp == Special::And)),
                    1 => nodes.pop().expect("one node"),
                    _ if sp == Special::And => node(Node::And(Rc::from(nodes))),
                    _ => node(Node::Or(Rc::from(nodes))),
                })
            }
            Special::Begin => self.compile_body_forms(args, ctx),
            Special::Define | Special::Defconstant => self.compile_define(sp == Special::Defconstant, args, pos, ctx),
            Special::Defun | Special::Defmacro => {
                let word = if sp == Special::Defun { "defun" } else { "defmacro" };
                let [name, params, body @ ..] = args else {
                    return Err(err_syntax(format!("{word} needs a name and a parameter list: ({word} name (params...) body...)")).at(pos));
                };
                let name = self.check_name(name, "a function name", pos)?;
                let def = self.compile_lambda(Some(name), params, body, pos, ctx)?;
                let doc = def.doc.clone();
                let value = node(Node::Lambda { def, is_macro: sp == Special::Defmacro });
                Ok(node(Node::Define { name, value, doc, constant: false, pos }))
            }
            Special::Lambda => {
                let Some((params, body)) = args.split_first() else {
                    return Err(err_syntax("lambda needs a parameter list: (lambda (params...) body...)").at(pos));
                };
                let def = self.compile_lambda(None, params, body, pos, ctx)?;
                Ok(node(Node::Lambda { def, is_macro: false }))
            }
            Special::Let | Special::LetStar => self.compile_let(sp == Special::LetStar, args, pos, ctx),
            Special::Set => self.compile_set(args, pos, ctx),
            Special::While | Special::Until => {
                let Some((test, body)) = args.split_first() else {
                    return Err(err_syntax("while and until need a test: (while test body...)").at(pos));
                };
                let test = self.compile(test, ctx)?;
                ctx.loops += 1;
                let body = self.compile_body_forms(body, ctx);
                ctx.loops -= 1;
                Ok(node(Node::While { test, body: body?, until: sp == Special::Until }))
            }
            Special::Loop => {
                ctx.loops += 1;
                let body = self.compile_body_forms(args, ctx);
                ctx.loops -= 1;
                Ok(node(Node::While { test: constant(Value::Bool(true)), body: body?, until: false }))
            }
            Special::Dotimes | Special::Countdown | Special::Dolist => {
                let (word, kind) = match sp {
                    Special::Dotimes => ("dotimes", ForKind::Up),
                    Special::Countdown => ("countdown", ForKind::Down),
                    _ => ("dolist", ForKind::Each),
                };
                let shape = if kind == ForKind::Each { "(dolist (x seq) body...)" } else if kind == ForKind::Up { "(dotimes (i n) body...)" } else { "(countdown (i n) body...)" };
                let Some((header, body)) = args.split_first() else {
                    return Err(err_syntax(format!("{word} needs a header: {shape}")).at(pos));
                };
                let parts = list_items(header).unwrap_or_default();
                if parts.len() < 2 || parts.len() > 3 {
                    return Err(err_syntax(format!("the {word} header must hold a variable, a source and at most a result form: {shape}")).at(pos));
                }
                let var = self.check_local(&parts[0], "a loop variable", pos)?;
                let source = self.compile(&parts[1], ctx)?;
                let mark = ctx.locals.len();
                ctx.locals.push(var);
                ctx.loops += 1;
                let body = self.compile_body_forms(body, ctx);
                ctx.loops -= 1;
                let result = match parts.get(2) {
                    Some(r) => self.compile(r, ctx).map(Some),
                    None => Ok(None),
                };
                ctx.locals.truncate(mark);
                Ok(node(Node::For { kind, var, source, body: body?, result: result?, pos }))
            }
            Special::Break => {
                if ctx.loops == 0 {
                    return Err(err_syntax("break is not inside a loop").at(pos));
                }
                match args {
                    [] => Ok(node(Node::Break(None, pos))),
                    [v] => Ok(node(Node::Break(Some(self.compile(v, ctx)?), pos))),
                    _ => Err(err_syntax("break takes at most one value: (break) or (break value)").at(pos)),
                }
            }
            Special::Continue => {
                if ctx.loops == 0 {
                    return Err(err_syntax("continue is not inside a loop").at(pos));
                }
                if !args.is_empty() {
                    return Err(err_syntax("continue takes no arguments").at(pos));
                }
                Ok(node(Node::Continue(pos)))
            }
            Special::Block => {
                let Some((name, body)) = args.split_first() else {
                    return Err(err_syntax("block needs a name: (block name body...)").at(pos));
                };
                let name = self.check_name(name, "a block name", pos)?;
                ctx.blocks.push(name);
                let body = self.compile_body_forms(body, ctx);
                ctx.blocks.pop();
                Ok(node(Node::Block { name, body: body? }))
            }
            Special::ReturnFrom => {
                let (name, value) = match args {
                    [name] => (name, None),
                    [name, v] => (name, Some(v)),
                    _ => return Err(err_syntax("return-from takes a block name and at most one value: (return-from name value)").at(pos)),
                };
                if matches!(name, Value::Bool(false)) {
                    // GOAL: every function body is a block named #f
                    return self.compile_return(value, pos, ctx);
                }
                let name = self.check_name(name, "a block name", pos)?;
                if !ctx.blocks.contains(&name) {
                    return Err(err_syntax(format!("return-from {}: no block with that name surrounds this form in the same function", name.name())).at(pos));
                }
                let value = match value {
                    Some(v) => Some(self.compile(v, ctx)?),
                    None => None,
                };
                Ok(node(Node::ReturnFrom { name, value, pos }))
            }
            Special::Return => match args {
                [] => self.compile_return(None, pos, ctx),
                [v] => self.compile_return(Some(v), pos, ctx),
                _ => Err(err_syntax("return takes at most one value: (return) or (return value)").at(pos)),
            },
            Special::Arrow => {
                let Some((base, steps)) = args.split_first() else {
                    return Err(err_syntax("-> needs something to look into: (-> value key...)").at(pos));
                };
                let mut exprs = vec![self.compile(base, ctx)?];
                let steps = self.compile_steps(steps, &mut exprs, ctx)?;
                Ok(node(Node::Arrow { steps: Rc::from(steps), exprs: Rc::from(exprs), pos }))
            }
            Special::The => match args {
                [ty, v] if is_sym(ty, "int") || is_sym(ty, "integer") => Ok(node(Node::The { to_int: true, value: self.compile(v, ctx)?, pos })),
                [ty, v] if is_sym(ty, "float") => Ok(node(Node::The { to_int: false, value: self.compile(v, ctx)?, pos })),
                _ => Err(err_syntax("the converts a number: (the int x) or (the float x)").at(pos)),
            },
            Special::Try => self.compile_try(args, pos, ctx),
        }
    }

    fn compile_return(&mut self, value: Option<&Value>, pos: Pos, ctx: &mut Ctx) -> Result<N, Error> {
        if !ctx.in_fn {
            return Err(err_syntax("return is not inside a function").at(pos));
        }
        let value = match value {
            Some(v) => Some(self.compile(v, ctx)?),
            None => None,
        };
        Ok(node(Node::Return(value, pos)))
    }

    fn compile_cond(&mut self, clauses: &[Value], pos: Pos, ctx: &mut Ctx) -> Result<N, Error> {
        let mut acc: Option<N> = None;
        for (i, clause) in clauses.iter().enumerate().rev() {
            let parts = match list_items(clause) {
                Some(p) if !p.is_empty() => p,
                _ => return Err(err_syntax(format!("a cond clause must be a list (test body...), not {}", clause.describe())).at(pos)),
            };
            if is_sym(&parts[0], "else") && !ctx.is_local(Symbol::new("else")) {
                if i != clauses.len() - 1 {
                    return Err(err_syntax("the else clause must be the last clause of a cond").at(clause.pos()).at(pos));
                }
                acc = Some(self.compile_body_forms(&parts[1..], ctx)?);
                continue;
            }
            let test = self.compile(&parts[0], ctx)?;
            let rest = acc.take();
            acc = Some(if parts.len() == 1 {
                match rest {
                    Some(r) => node(Node::Or(Rc::from(vec![test, r]))),
                    None => test,
                }
            } else {
                let body = self.compile_body_forms(&parts[1..], ctx)?;
                node(Node::If(test, body, rest))
            });
        }
        Ok(acc.unwrap_or_else(|| constant(Value::Bool(false))))
    }

    fn compile_define(&mut self, is_const: bool, args: &[Value], pos: Pos, ctx: &mut Ctx) -> Result<N, Error> {
        let word = if is_const { "defconstant" } else { "define" };
        // Scheme's (define (name params...) body...) is accepted as a defun
        if let (false, Some(Value::Pair(sig))) = (is_const, args.first()) {
            let name = self.check_name(&sig.car, "a function name", pos)?;
            let def = self.compile_lambda(Some(name), &sig.cdr, &args[1..], pos, ctx)?;
            let doc = def.doc.clone();
            return Ok(node(Node::Define { name, value: node(Node::Lambda { def, is_macro: false }), doc, constant: false, pos }));
        }
        let (name, doc, value) = match args {
            [name, value] => (name, None, value),
            [name, Value::Str(doc), value] => (name, Some(doc.clone()), value),
            _ => return Err(err_syntax(format!("{word} takes a name and one value: ({word} name value) or ({word} name \"doc\" value)")).at(pos)),
        };
        let name = self.check_name(name, "a variable name", pos)?;
        let value = self.compile(value, ctx)?;
        if let Node::Lambda { def, .. } = &*value {
            if def.name.get().is_none() {
                def.name.set(Some(name));
            }
        }
        Ok(node(Node::Define { name, value, doc, constant: is_const, pos }))
    }

    fn compile_let(&mut self, sequential: bool, args: &[Value], pos: Pos, ctx: &mut Ctx) -> Result<N, Error> {
        let word = if sequential { "let*" } else { "let" };
        let Some((bindings, body)) = args.split_first() else {
            return Err(err_syntax(format!("{word} needs a binding list: ({word} ((name value)...) body...)")).at(pos));
        };
        if matches!(bindings, Value::Sym(_)) {
            return Err(err_syntax(format!("{word} needs a binding list first; a named let is not part of this language")).with_hint("use while, dotimes or a helper function for a loop").at(pos));
        }
        let Some(bindings) = list_items(bindings) else {
            return Err(err_syntax(format!("the bindings of {word} must be a list: ({word} ((name value)...) body...)")).at(pos));
        };
        let mut names: Vec<Symbol> = Vec::new();
        let mut inits: Vec<Value> = Vec::new();
        for b in &bindings {
            match b {
                Value::Sym(_) => {
                    names.push(self.check_local(b, "a variable name", pos)?);
                    inits.push(Value::Nil);
                }
                _ => match list_items(b).as_deref() {
                    Some([name, init]) => {
                        names.push(self.check_local(name, "a variable name", pos)?);
                        inits.push(init.clone());
                    }
                    Some([name]) => {
                        names.push(self.check_local(name, "a variable name", pos)?);
                        inits.push(Value::Nil);
                    }
                    _ => {
                        return Err(err_syntax(format!("a {word} binding must be (name value), not {}", b.describe()))
                            .with_hint(format!("write ({word} ((a 1) (b 2)) body...): each binding in its own parentheses"))
                            .at(pos));
                    }
                },
            }
        }
        if sequential {
            // nest one let per binding so each value form sees the names before it
            let mark = ctx.locals.len();
            let mut compiled: Vec<(Symbol, N)> = Vec::new();
            for (name, init) in names.iter().zip(inits.iter()) {
                let n = self.compile(init, ctx);
                match n {
                    Ok(n) => compiled.push((*name, n)),
                    Err(e) => {
                        ctx.locals.truncate(mark);
                        return Err(e);
                    }
                }
                ctx.locals.push(*name);
            }
            let body = self.compile_body_forms(body, ctx);
            ctx.locals.truncate(mark);
            let mut out = body?;
            for (name, init) in compiled.into_iter().rev() {
                out = node(Node::Let { names: Rc::from(vec![name]), inits: Rc::from(vec![init]), body: out });
            }
            return Ok(out);
        }
        for (i, n) in names.iter().enumerate() {
            if names[..i].contains(n) {
                return Err(err_syntax(format!("let binds {} twice", n.name())).with_hint("use let* when a later binding should replace an earlier one").at(pos));
            }
        }
        let inits = self.compile_each(&inits, ctx)?;
        let mark = ctx.locals.len();
        ctx.locals.extend(names.iter().copied());
        let body = self.compile_body_forms(body, ctx);
        ctx.locals.truncate(mark);
        Ok(node(Node::Let { names: Rc::from(names), inits: Rc::from(inits), body: body? }))
    }

    fn compile_steps(&mut self, forms: &[Value], exprs: &mut Vec<N>, ctx: &mut Ctx) -> Result<Vec<Step>, Error> {
        let mut steps = Vec::new();
        for f in forms {
            match f {
                Value::Sym(s) => steps.push(Step::Name(s.name(), Some(*s))),
                Value::Key(s) => steps.push(Step::Name(s.name(), None)),
                Value::Str(s) => steps.push(Step::Name(s.clone(), None)),
                other => {
                    let n = self.compile(other, ctx)?;
                    steps.push(Step::Expr(exprs.len()));
                    exprs.push(n);
                }
            }
        }
        Ok(steps)
    }

    fn compile_set(&mut self, args: &[Value], pos: Pos, ctx: &mut Ctx) -> Result<N, Error> {
        let [place, value] = args else {
            return Err(err_syntax(format!("set! takes a place and one value: (set! name value); this one has {} parts", args.len())).at(pos));
        };
        match place {
            Value::Sym(_) => {
                let name = self.check_name(place, "a variable name", pos)?;
                Ok(node(Node::SetVar { name, value: self.compile(value, ctx)?, pos }))
            }
            Value::Pair(p) if is_sym(&p.car, "->") => {
                let parts = list_items(place).unwrap_or_default();
                if parts.len() < 3 {
                    return Err(err_syntax("a -> place needs a variable and at least one key: (set! (-> name key) value)").at(pos));
                }
                let name = match &parts[1] {
                    Value::Sym(_) => self.check_name(&parts[1], "a variable name", pos)?,
                    other => {
                        return Err(err_syntax(format!("the first word of a -> place must be a variable name, not {}", other.describe()))
                            .with_hint("values are not changed in place: set! gives the variable an updated copy, so it needs the variable's name")
                            .at(pos));
                    }
                };
                let mut exprs = vec![self.compile(value, ctx)?];
                let steps = self.compile_steps(&parts[2..], &mut exprs, ctx)?;
                Ok(node(Node::SetPath { name, steps: Rc::from(steps), exprs: Rc::from(exprs), pos }))
            }
            other => Err(err_syntax(format!("set! cannot change {}", other.describe()))
                .with_hint("a place is a variable name or (-> name key...); lists and maps are values, so build a new one and set! the variable")
                .at(pos)),
        }
    }

    fn compile_try(&mut self, args: &[Value], pos: Pos, ctx: &mut Ctx) -> Result<N, Error> {
        let clause_kind = |v: &Value| -> Option<&'static str> {
            match v {
                Value::Pair(p) if is_sym(&p.car, "catch") => Some("catch"),
                Value::Pair(p) if is_sym(&p.car, "finally") => Some("finally"),
                _ => None,
            }
        };
        let mut body_end = args.len();
        while body_end > 0 && clause_kind(&args[body_end - 1]).is_some() {
            body_end -= 1;
        }
        if let Some(stray) = args[..body_end].iter().find(|a| clause_kind(a).is_some()) {
            return Err(err_syntax("catch and finally must be the last forms of a try").at(stray.pos()).at(pos));
        }
        let mut catch: Option<(Symbol, N)> = None;
        let mut finally: Option<N> = None;
        for clause in &args[body_end..] {
            let parts = list_items(clause).unwrap_or_default();
            if clause_kind(clause) == Some("catch") {
                if catch.is_some() || finally.is_some() {
                    return Err(err_syntax("a try takes one catch clause, and it comes before finally").at(pos));
                }
                let var_form = match parts.get(1) {
                    // (catch (e) ...) is accepted like (catch e ...)
                    Some(Value::Pair(p)) if matches!(p.cdr, Value::Empty) => p.car.clone(),
                    Some(v) => v.clone(),
                    None => return Err(err_syntax("catch needs a variable for the error: (catch e handler...)").at(pos)),
                };
                let var = self.check_local(&var_form, "the error variable of catch", pos)?;
                let mark = ctx.locals.len();
                ctx.locals.push(var);
                let handler = self.compile_body_forms(&parts[2..], ctx);
                ctx.locals.truncate(mark);
                catch = Some((var, handler?));
            } else {
                if finally.is_some() {
                    return Err(err_syntax("a try takes one finally clause").at(pos));
                }
                finally = Some(self.compile_body_forms(&parts[1..], ctx)?);
            }
        }
        if catch.is_none() && finally.is_none() {
            return Err(err_syntax("try needs a (catch e handler...) or a (finally cleanup...) clause at its end").at(pos));
        }
        let body = self.compile_body_forms(&args[..body_end], ctx)?;
        Ok(node(Node::Try { body, catch, finally }))
    }

    // -----------------------------------------------------------------------------------------
    // quasiquote
    // -----------------------------------------------------------------------------------------

    fn call_native(&self, name: &'static str, args: Vec<N>) -> N {
        let mut parts = vec![constant(self.native_value(name))];
        parts.extend(args);
        node(Node::Call { parts: Rc::from(parts), head: None, pos: Pos::NONE })
    }

    /// Compiles the body of a quasiquote at nesting `level` into code that builds the data.
    fn quasi(&mut self, x: &Value, level: u32, ctx: &mut Ctx) -> Result<N, Error> {
        ctx.depth += 1;
        let out = if ctx.depth > MAX_DEPTH { Err(err_syntax(format!("forms are nested deeper than {MAX_DEPTH}"))) } else { self.quasi_inner(x, level, ctx) };
        ctx.depth -= 1;
        out
    }

    fn quasi_inner(&mut self, x: &Value, level: u32, ctx: &mut Ctx) -> Result<N, Error> {
        match x {
            Value::Pair(p) => {
                let one_arg = |v: &Value| -> Option<Value> {
                    match v {
                        Value::Pair(q) if matches!(q.cdr, Value::Empty) => Some(q.car.clone()),
                        _ => None,
                    }
                };
                if is_sym(&p.car, "unquote") {
                    if let Some(arg) = one_arg(&p.cdr) {
                        if level == 1 {
                            return self.compile(&arg, ctx);
                        }
                        let inner = self.quasi(&arg, level - 1, ctx)?;
                        return Ok(self.call_native("list", vec![constant(Value::sym("unquote")), inner]));
                    }
                }
                if is_sym(&p.car, "quasiquote") {
                    if let Some(arg) = one_arg(&p.cdr) {
                        let inner = self.quasi(&arg, level + 1, ctx)?;
                        return Ok(self.call_native("list", vec![constant(Value::sym("quasiquote")), inner]));
                    }
                }
                // a list: gather runs of single items and spliced sequences, then an optional tail
                let mut segments: Vec<N> = Vec::new();
                let mut run: Vec<N> = Vec::new();
                let mut tail: Option<N> = None;
                let mut cur: &Value = x;
                loop {
                    match cur {
                        Value::Pair(q) => {
                            // (a . ,b) reads as (a unquote b): an unquote in tail position
                            if is_sym(&q.car, "unquote") {
                                if let (Some(arg), 1) = (one_arg(&q.cdr), level) {
                                    tail = Some(self.compile(&arg, ctx)?);
                                    break;
                                }
                            }
                            let spliced = match &q.car {
                                Value::Pair(e) if is_sym(&e.car, "unquote-splicing") => one_arg(&e.cdr),
                                _ => None,
                            };
                            match spliced {
                                Some(arg) if level == 1 => {
                                    if !run.is_empty() {
                                        segments.push(self.call_native("list", std::mem::take(&mut run)));
                                    }
                                    segments.push(self.compile(&arg, ctx)?);
                                }
                                Some(arg) => {
                                    let inner = self.quasi(&arg, level - 1, ctx)?;
                                    run.push(self.call_native("list", vec![constant(Value::sym("unquote-splicing")), inner]));
                                }
                                None => run.push(self.quasi(&q.car, level, ctx)?),
                            }
                            cur = &q.cdr;
                        }
                        Value::Empty => break,
                        other => {
                            tail = Some(self.quasi(other, level, ctx)?);
                            break;
                        }
                    }
                }
                if segments.is_empty() && tail.is_none() {
                    if run.iter().all(|n| const_of(n).is_some()) {
                        return Ok(constant(x.clone()));
                    }
                    return Ok(self.call_native("list", run));
                }
                if !run.is_empty() {
                    segments.push(self.call_native("list", run));
                }
                match tail {
                    Some(t) => {
                        segments.push(t);
                        Ok(self.call_native("%qq-list*", segments))
                    }
                    None => Ok(self.call_native("%qq-list", segments)),
                }
            }
            Value::Vec(items) => {
                let as_list = Value::list(items.0.clone());
                let built = self.quasi(&as_list, level, ctx)?;
                if let Some(v) = const_of(&built) {
                    return Ok(constant(Value::vec(v.seq_items().unwrap_or_default())));
                }
                Ok(self.call_native("vec", vec![built]))
            }
            Value::Map(m) => {
                let keys: Vec<Rc<str>> = m.0.iter().map(|(k, _)| k.clone()).collect();
                let mut vals = Vec::new();
                for (_, v) in m.0.iter() {
                    vals.push(self.quasi(v, level, ctx)?);
                }
                if vals.iter().all(|n| const_of(n).is_some()) {
                    return Ok(constant(x.clone()));
                }
                Ok(node(Node::MapLit { keys: Rc::from(keys), vals: Rc::from(vals) }))
            }
            other => Ok(constant(other.clone())),
        }
    }

    // -----------------------------------------------------------------------------------------
    // lambda
    // -----------------------------------------------------------------------------------------

    fn compile_lambda(&mut self, name: Option<Symbol>, params_form: &Value, body: &[Value], pos: Pos, ctx: &mut Ctx) -> Result<Rc<LambdaDef>, Error> {
        let params = self.parse_params(params_form, pos)?;
        let (doc, body) = match body {
            [Value::Str(d), rest @ ..] if !rest.is_empty() => (Some(d.clone()), rest),
            _ => (None, body),
        };
        let def = Rc::new(LambdaDef {
            name: Cell::new(name),
            params,
            params_text: Rc::from(params_form.to_string()),
            body_src: Value::list(body.to_vec()),
            doc,
            pos,
            outer: Rc::from(ctx.locals.clone()),
            compiled: RefCell::new(None),
        });
        self.compile_def_body(&def, ctx.depth)?;
        Ok(def)
    }

    /// Compiles (or compiles again) the body of a lambda and stores it with the current macro epoch.
    pub(crate) fn compile_def_body(&mut self, def: &Rc<LambdaDef>, depth: usize) -> Result<N, Error> {
        let mut ctx = Ctx { locals: def.outer.to_vec(), loops: 0, in_fn: true, blocks: Vec::new(), depth };
        ctx.locals.extend(def.params.all_names());
        let mut nodes: Vec<N> = Vec::new();
        for p in def.params.opt.iter().chain(def.params.keys.iter()) {
            let value = match &p.default {
                Some(form) => self.compile(form, &mut ctx).map_err(|e| e.at(def.pos))?,
                None => constant(Value::Nil),
            };
            nodes.push(node(Node::Default { name: p.name, value }));
        }
        for form in def.body_src.seq_items().unwrap_or_default() {
            nodes.push(self.compile(&form, &mut ctx).map_err(|e| e.at(def.pos))?);
        }
        let body = seq(nodes);
        *def.compiled.borrow_mut() = Some((self.macro_epoch, body.clone()));
        Ok(body)
    }

    fn parse_params(&mut self, form: &Value, pos: Pos) -> Result<Params, Error> {
        let Some(items) = list_items(form) else {
            return Err(err_syntax(format!("a parameter list must be a list of names, not {}", form.describe())).at(pos));
        };
        #[derive(PartialEq)]
        enum Mode {
            Req,
            Opt,
            Key,
            Rest,
            Keys,
            Done,
        }
        let mut params = Params::default();
        let mut mode = Mode::Req;
        let mut seen: Vec<Symbol> = Vec::new();
        let add = |seen: &mut Vec<Symbol>, s: Symbol| -> Result<(), Error> {
            if seen.contains(&s) {
                return Err(err_syntax(format!("the parameter {} appears twice", s.name())).at(pos));
            }
            seen.push(s);
            Ok(())
        };
        for item in &items {
            if let Value::Sym(s) = item {
                let name = s.name();
                if name.starts_with('&') {
                    mode = match &*name {
                        "&optional" => Mode::Opt,
                        "&key" => Mode::Key,
                        "&rest" | "&body" => Mode::Rest,
                        "&keys" => Mode::Keys,
                        other => {
                            return Err(err_syntax(format!("unknown parameter-list marker {other}")).with_hint("the markers are &optional, &key, &rest and &keys").at(pos));
                        }
                    };
                    continue;
                }
            }
            match mode {
                Mode::Req => {
                    let (name, ty) = match item {
                        Value::Sym(_) => (self.check_local(item, "a parameter name", pos)?, Ty::Any),
                        _ => match list_items(item).as_deref() {
                            Some([name, Value::Sym(t)]) => {
                                let Some(ty) = Ty::parse(&t.name()) else {
                                    return Err(err_syntax(format!("unknown parameter type {}", t.name()))
                                        .with_hint("the types are int float number string symbol keyword boolean list vector seq map function object")
                                        .at(pos));
                                };
                                (self.check_local(name, "a parameter name", pos)?, ty)
                            }
                            _ => return Err(err_syntax(format!("a parameter must be a name or (name type), not {}", item.describe())).at(pos)),
                        },
                    };
                    add(&mut seen, name)?;
                    params.req.push(Param { name, ty, default: None });
                }
                Mode::Opt | Mode::Key => {
                    let (name, default, ty) = match item {
                        Value::Sym(_) => (self.check_local(item, "a parameter name", pos)?, None, Ty::Any),
                        _ => match list_items(item).as_deref() {
                            Some([name, default]) => (self.check_local(name, "a parameter name", pos)?, Some(default.clone()), Ty::Any),
                            Some([name, default, Value::Sym(t)]) => {
                                let Some(ty) = Ty::parse(&t.name()) else {
                                    return Err(err_syntax(format!("unknown parameter type {}", t.name())).at(pos));
                                };
                                (self.check_local(name, "a parameter name", pos)?, Some(default.clone()), ty)
                            }
                            _ => return Err(err_syntax(format!("an optional or named parameter must be a name, (name default) or (name default type), not {}", item.describe())).at(pos)),
                        },
                    };
                    add(&mut seen, name)?;
                    let p = Param { name, ty, default };
                    if mode == Mode::Opt { params.opt.push(p) } else { params.keys.push(p) }
                }
                Mode::Rest => {
                    let name = self.check_local(item, "the &rest parameter", pos)?;
                    add(&mut seen, name)?;
                    if params.rest.is_some() {
                        return Err(err_syntax("&rest takes exactly one name").at(pos));
                    }
                    params.rest = Some(name);
                    mode = Mode::Done;
                }
                Mode::Keys => {
                    let name = self.check_local(item, "the &keys parameter", pos)?;
                    add(&mut seen, name)?;
                    if params.keymap.is_some() {
                        return Err(err_syntax("&keys takes exactly one name").at(pos));
                    }
                    params.keymap = Some(name);
                    mode = Mode::Done;
                }
                Mode::Done => {
                    return Err(err_syntax(format!("unexpected {} after the &rest or &keys name", item.describe())).with_hint("write another marker (&key, &rest, &keys) before more names").at(pos));
                }
            }
        }
        if mode == Mode::Rest && params.rest.is_none() {
            return Err(err_syntax("&rest needs a name after it").at(pos));
        }
        if mode == Mode::Keys && params.keymap.is_none() {
            return Err(err_syntax("&keys needs a name after it").at(pos));
        }
        Ok(params)
    }
}
