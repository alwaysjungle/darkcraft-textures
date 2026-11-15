//! Compiled code. The compiler turns a form (data) into a tree of `Node`s once; the machine in
//! `eval.rs` then runs the tree. Syntax mistakes are therefore reported when a function is defined,
//! not when the broken branch finally runs.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::value::{Pos, Symbol, Value};

/// A shared piece of compiled code.
pub type N = Rc<Node>;

/// One step of a `(-> base step...)` walk.
pub enum Step {
    /// A bare symbol, keyword or string: a map key by name. On a sequence the symbol is read as a variable holding the index.
    Name(Rc<str>, Option<Symbol>),
    /// Any other form: evaluated, then used as key or index. The number is its place among the evaluated steps.
    Expr(usize),
}

/// The three counted loops.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ForKind {
    /// `dotimes`: 0 to n-1.
    Up,
    /// `countdown`: n-1 down to 0.
    Down,
    /// `dolist`: each element.
    Each,
}

pub enum Node {
    Const(Value),
    Var(Symbol, Pos),
    If(N, N, Option<N>),
    /// `begin` with at least one form.
    Seq(Rc<[N]>),
    Define { name: Symbol, value: N, doc: Option<Rc<str>>, constant: bool, pos: Pos },
    SetVar { name: Symbol, value: N, pos: Pos },
    /// `(set! (-> name step...) value)`. `exprs` holds the value first, then the evaluated steps.
    SetPath { name: Symbol, steps: Rc<[Step]>, exprs: Rc<[N]>, pos: Pos },
    Lambda { def: Rc<LambdaDef>, is_macro: bool },
    /// Parallel `let`.
    Let { names: Rc<[Symbol]>, inits: Rc<[N]>, body: N },
    /// `while`, `until` and `loop`. `until` runs the body first and repeats while the test is false.
    While { test: N, body: N, until: bool },
    For { kind: ForKind, var: Symbol, source: N, body: N, result: Option<N>, pos: Pos },
    Break(Option<N>, Pos),
    Continue(Pos),
    Block { name: Symbol, body: N },
    ReturnFrom { name: Symbol, value: Option<N>, pos: Pos },
    Return(Option<N>, Pos),
    And(Rc<[N]>),
    Or(Rc<[N]>),
    /// A call. `parts` holds the function expression first, then the arguments. `head` is the head
    /// symbol when the head is a plain name (for engine calls and messages).
    Call { parts: Rc<[N]>, head: Option<Symbol>, pos: Pos },
    /// `(-> base step...)`. `exprs` holds the base first, then the evaluated steps.
    Arrow { steps: Rc<[Step]>, exprs: Rc<[N]>, pos: Pos },
    VecLit(Rc<[N]>),
    MapLit { keys: Rc<[Rc<str>]>, vals: Rc<[N]> },
    /// `(the int x)` / `(the float x)`.
    The { to_int: bool, value: N, pos: Pos },
    Try { body: N, catch: Option<(Symbol, N)>, finally: Option<N> },
    /// Fills an optional parameter that was not supplied.
    Default { name: Symbol, value: N },
}

/// The checked types a parameter may carry: `(x int)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty {
    Any,
    Int,
    Float,
    Number,
    Str,
    Sym,
    Key,
    Bool,
    List,
    Vector,
    Seq,
    Map,
    Func,
}

impl Ty {
    pub fn parse(name: &str) -> Option<Ty> {
        Some(match name {
            "object" => Ty::Any,
            "int" | "integer" => Ty::Int,
            "float" => Ty::Float,
            "number" => Ty::Number,
            "string" => Ty::Str,
            "symbol" => Ty::Sym,
            "keyword" => Ty::Key,
            "boolean" => Ty::Bool,
            "list" => Ty::List,
            "vector" => Ty::Vector,
            "seq" => Ty::Seq,
            "map" => Ty::Map,
            "function" => Ty::Func,
            _ => return None,
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            Ty::Any => "object",
            Ty::Int => "int",
            Ty::Float => "float",
            Ty::Number => "number",
            Ty::Str => "string",
            Ty::Sym => "symbol",
            Ty::Key => "keyword",
            Ty::Bool => "boolean",
            Ty::List => "list",
            Ty::Vector => "vector",
            Ty::Seq => "seq",
            Ty::Map => "map",
            Ty::Func => "function",
        }
    }
}

pub struct Param {
    pub name: Symbol,
    pub ty: Ty,
    /// The default form of an optional or named parameter, as written.
    pub default: Option<Value>,
}

/// A parsed parameter list.
#[derive(Default)]
pub struct Params {
    pub req: Vec<Param>,
    pub opt: Vec<Param>,
    pub keys: Vec<Param>,
    pub rest: Option<Symbol>,
    /// `&keys m`: the map that takes every named argument not listed after `&key`.
    pub keymap: Option<Symbol>,
}

impl Params {
    pub fn takes_keys(&self) -> bool {
        !self.keys.is_empty() || self.keymap.is_some()
    }

    pub fn all_names(&self) -> Vec<Symbol> {
        let mut out: Vec<Symbol> = self.req.iter().chain(self.opt.iter()).chain(self.keys.iter()).map(|p| p.name).collect();
        out.extend(self.rest);
        out.extend(self.keymap);
        out
    }
}

/// The code of one `lambda`, shared by every closure made from it.
pub struct LambdaDef {
    pub name: Cell<Option<Symbol>>,
    pub params: Params,
    /// The parameter list as written, for messages and `(help 'name)`.
    pub params_text: Rc<str>,
    /// The body forms as written (a list), kept so the body can be compiled again when a macro changes.
    pub body_src: Value,
    pub doc: Option<Rc<str>>,
    pub pos: Pos,
    /// The local names visible where the lambda was written (a local hides a macro of the same name).
    pub outer: Rc<[Symbol]>,
    /// The compiled body and the macro epoch it was compiled under.
    pub compiled: RefCell<Option<(u64, N)>>,
}

impl LambdaDef {
    pub fn display_name(&self) -> String {
        match self.name.get() {
            Some(s) => s.name().to_string(),
            None => String::from("lambda"),
        }
    }

    /// The call shape: `(name params...)`.
    pub fn signature(&self) -> String {
        let inner = self.params_text.trim_start_matches('(').trim_end_matches(')');
        if inner.is_empty() { format!("({})", self.display_name()) } else { format!("({} {})", self.display_name(), inner) }
    }
}
