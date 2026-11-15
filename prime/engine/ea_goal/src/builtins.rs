//! Built-in functions: numbers, tests, printing, errors, help, JSON. GOAL.md sections 1.7 and 1.9 to 1.13.

use std::rc::Rc;

use crate::Interp;
use crate::compile::SPECIALS;
use crate::convert;
use crate::json::Json;
use crate::value::{Error, ErrorKind, MANY, Native, NativeKind, Op, Symbol, Value, display_text, equal, err_arity, err_limit, err_type, err_value, float_text};

/// The largest string the Lisp may build, in bytes.
pub const MAX_STRING: usize = 16 * 1024 * 1024;
/// The largest list or vector the Lisp may build, in elements.
pub const MAX_SEQ: usize = 1_000_000;
/// The most text one evaluation may print, in bytes.
pub const MAX_OUTPUT: usize = 1024 * 1024;

const fn plain(name: &'static str, sig: &'static str, doc: &'static str, min: u16, max: u16, f: crate::value::NativeFn) -> Native {
    Native { name, sig, doc, min, max, kind: NativeKind::Plain(f) }
}

const fn op(name: &'static str, sig: &'static str, doc: &'static str, min: u16, max: u16, o: Op) -> Native {
    Native { name, sig, doc, min, max, kind: NativeKind::Op(o) }
}

pub static NATIVES: &[Native] = &[
    // numbers
    plain("+", "(+ n...)", "Adds. Integers stay integers; any float makes the result a float.", 0, MANY, add),
    plain("-", "(- a b...)", "Subtracts; (- x) negates.", 1, MANY, sub),
    plain("*", "(* n...)", "Multiplies.", 0, MANY, mul),
    plain("/", "(/ a b...)", "Divides. Exact when it can be ((/ 6 3) is 2), otherwise a float ((/ 7 2) is 3.5). (/ x) is the reciprocal.", 1, MANY, div),
    plain("quotient", "(quotient a b)", "The whole part of a / b, cut toward zero.", 2, 2, quotient),
    plain("mod", "(mod a b)", "The remainder with the sign of b: (mod -7 3) is 2.", 2, 2, modulo),
    plain("rem", "(rem a b)", "The remainder with the sign of a: (rem -7 3) is -1.", 2, 2, remainder),
    plain("=", "(= a b...)", "True when all the values are the same: numbers by value, text, lists, vectors and maps by content.", 1, MANY, eq),
    plain("eq?", "(eq? a b...)", "The same as =.", 1, MANY, eq),
    plain("equal?", "(equal? a b...)", "The same as =.", 1, MANY, eq),
    plain("!=", "(!= a b)", "True when the two values differ.", 2, 2, neq),
    plain("neq?", "(neq? a b)", "The same as !=.", 2, 2, neq),
    plain("<", "(< a b...)", "True when the numbers rise strictly.", 1, MANY, lt),
    plain(">", "(> a b...)", "True when the numbers fall strictly.", 1, MANY, gt),
    plain("<=", "(<= a b...)", "True when the numbers never fall.", 1, MANY, le),
    plain(">=", "(>= a b...)", "True when the numbers never rise.", 1, MANY, ge),
    plain("min", "(min n...)", "The smallest number.", 1, MANY, min),
    plain("max", "(max n...)", "The largest number.", 1, MANY, max),
    plain("fmin", "(fmin n...)", "The same as min.", 1, MANY, min),
    plain("fmax", "(fmax n...)", "The same as max.", 1, MANY, max),
    plain("abs", "(abs x)", "The size of a number without its sign.", 1, 1, abs),
    plain("fabs", "(fabs x)", "The same as abs.", 1, 1, abs),
    plain("clamp", "(clamp x lo hi)", "x held inside lo..hi.", 3, 3, clamp),
    plain("minmax", "(minmax x lo hi)", "The same as clamp.", 3, 3, clamp),
    plain("floor", "(floor x)", "The nearest integer below, as an integer.", 1, 1, floor),
    plain("ceil", "(ceil x)", "The nearest integer above, as an integer.", 1, 1, ceil),
    plain("round", "(round x)", "The nearest integer (halves away from zero), as an integer.", 1, 1, round),
    plain("trunc", "(trunc x)", "The whole part, as an integer.", 1, 1, trunc),
    plain("1+", "(1+ x)", "x plus one. Changes nothing; see 1+! for the in-place form.", 1, 1, inc),
    plain("1-", "(1- x)", "x minus one. Changes nothing.", 1, 1, dec),
    plain("sqrt", "(sqrt x)", "Square root.", 1, 1, sqrt),
    plain("pow", "(pow x y)", "x to the power y.", 2, 2, pow),
    plain("exp", "(exp x)", "e to the power x.", 1, 1, exp),
    plain("log", "(log x)", "Natural logarithm.", 1, 1, log),
    plain("sin", "(sin x)", "Sine of x radians.", 1, 1, sin),
    plain("cos", "(cos x)", "Cosine of x radians.", 1, 1, cos),
    plain("tan", "(tan x)", "Tangent of x radians.", 1, 1, tan),
    plain("asin", "(asin x)", "Arc sine, in radians.", 1, 1, asin),
    plain("acos", "(acos x)", "Arc cosine, in radians.", 1, 1, acos),
    plain("atan", "(atan y) (atan y x)", "Arc tangent, in radians; with two arguments the angle of the point (x, y).", 1, 2, atan),
    plain("deg->rad", "(deg->rad d)", "Degrees to radians.", 1, 1, deg_to_rad),
    plain("rad->deg", "(rad->deg r)", "Radians to degrees.", 1, 1, rad_to_deg),
    plain("seek", "(seek x target step)", "Moves x toward target by at most step; never overshoots. Order: current, target, step.", 3, 3, seek),
    plain("lerp", "(lerp a b t)", "a + t*(b-a). Not clamped.", 3, 3, lerp),
    plain("lerp-clamp", "(lerp-clamp a b t)", "lerp with t held in 0..1.", 3, 3, lerp_clamp),
    plain("lerp-scale", "(lerp-scale out-lo out-hi x in-lo in-hi)", "Maps x from the in range to the out range, clamped. Output range first.", 5, 5, lerp_scale),
    plain("zero?", "(zero? x)", "True for 0 and 0.0.", 1, 1, is_zero),
    plain("nonzero?", "(nonzero? x)", "True for a number other than zero.", 1, 1, is_nonzero),
    plain("positive?", "(positive? x)", "True for a number above zero.", 1, 1, is_positive),
    plain("negative?", "(negative? x)", "True for a number below zero.", 1, 1, is_negative),
    plain("even?", "(even? n)", "True for an even integer.", 1, 1, is_even),
    plain("odd?", "(odd? n)", "True for an odd integer.", 1, 1, is_odd),
    // kinds
    plain("number?", "(number? x)", "True for an integer or a float.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Int(_) | Value::Float(_))))),
    plain("integer?", "(integer? x)", "True for an integer.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Int(_))))),
    plain("int?", "(int? x)", "The same as integer?.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Int(_))))),
    plain("float?", "(float? x)", "True for a float.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Float(_))))),
    plain("string?", "(string? x)", "True for a string.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Str(_))))),
    plain("symbol?", "(symbol? x)", "True for a symbol.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Sym(_))))),
    plain("keyword?", "(keyword? x)", "True for a keyword.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Key(_))))),
    plain("boolean?", "(boolean? x)", "True for #t and #f.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Bool(_))))),
    plain("nil?", "(nil? x)", "True for nil only.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Nil)))),
    plain("list?", "(list? x)", "True for a proper list, the empty list included.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Empty | Value::Pair(_)) && a[0].seq_len().is_some()))),
    plain("pair?", "(pair? x)", "True for a non-empty list or a dotted pair.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Pair(_))))),
    plain("vector?", "(vector? x)", "True for a vector.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Vec(_))))),
    plain("seq?", "(seq? x)", "True for a list or a vector.", 1, 1, |_, a| Ok(Value::Bool(a[0].seq_len().is_some()))),
    plain("map?", "(map? x)", "True for a map.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Map(_))))),
    plain("function?", "(function? x)", "True for a function.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Func(_) | Value::Native(_))))),
    plain("macro?", "(macro? x)", "True for a macro value.", 1, 1, |_, a| Ok(Value::Bool(matches!(a[0], Value::Macro(_))))),
    plain("not", "(not x)", "#t when x is false (#f or nil), else #f.", 1, 1, |_, a| Ok(Value::Bool(!a[0].truthy()))),
    plain("type-of", "(type-of x)", "The kind of a value as a symbol: int float string symbol keyword boolean nil list vector map function macro.", 1, 1, |_, a| Ok(Value::sym(a[0].type_name()))),
    // evaluator-level
    op("apply", "(apply f a b... seq)", "Calls f with the last argument spread out.", 1, MANY, Op::Apply),
    op("eval", "(eval form)", "Evaluates a form (data) in the global scope.", 1, 1, Op::Eval),
    op("engine", "(engine \"method.name\" {:key value} :key value...)", "Calls an engine method by name. The same as writing (method.name ...).", 1, MANY, Op::Engine),
    op("suspend", "(suspend)", "Inside the :code of a process: stop here and carry on next frame.", 0, 0, Op::Suspend),
    // macros
    plain("gensym", "(gensym) (gensym \"prefix\")", "A fresh symbol that no source text contains.", 0, 1, gensym),
    plain("macroexpand-1", "(macroexpand-1 'form)", "Expands a macro call once.", 1, 1, macroexpand_1),
    plain("macroexpand", "(macroexpand 'form)", "Expands until the head is not a macro.", 1, 1, macroexpand),
    plain("macroexpand-all", "(macroexpand-all 'form)", "Expands macro calls everywhere inside a form (a reading aid; quoted data is left alone).", 1, 1, macroexpand_all),
    // errors and protection
    plain("error", "(error \"text ~A\" arg...)", "Stops with an error; the text is built as by format.", 1, MANY, error),
    plain("raise", "(raise {:message \"...\" :hint \"...\"})", "Stops with an error made from a map (or raises a caught error again).", 1, 1, raise),
    plain("assert", "(assert test) (assert test \"text ~A\" arg...)", "Error when the test is false.", 1, MANY, assert),
    plain("unprotect!", "(unprotect! 'name)", "Lets a built-in word be redefined.", 1, 1, unprotect),
    // text out
    plain("print", "(print x...)", "Writes the values separated by spaces, then a line break. Strings without quotes.", 0, MANY, print),
    plain("format", "(format #t \"text\" arg...) (format #f \"text\" arg...)", "GOAL's printf. #t writes, #f returns the string. ~A value (strings quoted), ~S value (strings bare), ~D integer, ~F float 12.4, ~f float (~,,2f = two decimals), ~X hex, ~B binary, ~C character, ~T tab, ~% line break, ~~ tilde.", 2, MANY, format),
    plain("str", "(str x...)", "Joins everything as text: strings without quotes, other values as printed.", 0, MANY, str_join),
    // help
    plain("help", "(help) (help 'name)", "Shows the topics, or one word's call shape and what it does.", 0, 1, help),
    plain("doc", "(doc 'name)", "Shows one word's call shape and what it does.", 1, 1, help),
    plain("apropos", "(apropos \"text\")", "The words whose name contains the text.", 1, 1, apropos),
    plain("signature", "(signature f)", "The call shape of a function, as text.", 1, 1, signature),
    // json
    plain("json", "(json x)", "The JSON text of a value, on one line.", 1, 1, json),
    plain("json-pretty", "(json-pretty x)", "The JSON text of a value, indented.", 1, 1, json_pretty),
    plain("parse-json", "(parse-json \"text\")", "Reads JSON text into a value.", 1, 1, parse_json),
];

// ---------------------------------------------------------------------------------------------
// numbers
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) enum Num {
    I(i64),
    F(f64),
}

impl Num {
    fn f(self) -> f64 {
        match self {
            Num::I(i) => i as f64,
            Num::F(f) => f,
        }
    }

    fn value(self) -> Value {
        match self {
            Num::I(i) => Value::Int(i),
            Num::F(f) => Value::Float(f),
        }
    }
}

pub(crate) fn num(who: &str, v: &Value) -> Result<Num, Error> {
    match v {
        Value::Int(i) => Ok(Num::I(*i)),
        Value::Float(f) => Ok(Num::F(*f)),
        other => Err(err_type(format!("{who} works on numbers, got {}", other.describe()))),
    }
}

pub(crate) fn float_arg(who: &str, v: &Value) -> Result<f64, Error> {
    num(who, v).map(Num::f)
}

/// An integer argument: an integer, or a float that is whole.
pub(crate) fn int_arg(who: &str, v: &Value) -> Result<i64, Error> {
    match v {
        Value::Int(i) => Ok(*i),
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => Ok(*f as i64),
        other => Err(err_type(format!("{who} needs a whole number, got {}", other.describe()))),
    }
}

fn finite(who: &str, f: f64) -> Result<Value, Error> {
    if f.is_finite() { Ok(Value::Float(f)) } else { Err(err_value(format!("{who}: the result is not a finite number"))) }
}

fn overflow(who: &str) -> Error {
    err_value(format!("{who}: integer overflow (the result does not fit in 64 bits)")).with_hint("use floats for very large numbers: write 1.0 instead of 1")
}

fn add2(who: &str, a: Num, b: Num) -> Result<Num, Error> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => x.checked_add(y).map(Num::I).ok_or_else(|| overflow(who)),
        _ => Ok(Num::F(a.f() + b.f())),
    }
}

fn sub2(who: &str, a: Num, b: Num) -> Result<Num, Error> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => x.checked_sub(y).map(Num::I).ok_or_else(|| overflow(who)),
        _ => Ok(Num::F(a.f() - b.f())),
    }
}

fn mul2(who: &str, a: Num, b: Num) -> Result<Num, Error> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => x.checked_mul(y).map(Num::I).ok_or_else(|| overflow(who)),
        _ => Ok(Num::F(a.f() * b.f())),
    }
}

fn div2(who: &str, a: Num, b: Num) -> Result<Num, Error> {
    if b.f() == 0.0 {
        return Err(err_value(format!("{who}: division by zero")));
    }
    match (a, b) {
        (Num::I(x), Num::I(y)) => match x.checked_rem(y) {
            Some(0) => x.checked_div(y).map(Num::I).ok_or_else(|| overflow(who)),
            _ => Ok(Num::F(x as f64 / y as f64)),
        },
        _ => Ok(Num::F(a.f() / b.f())),
    }
}

fn done(who: &str, n: Num) -> Result<Value, Error> {
    match n {
        Num::I(i) => Ok(Value::Int(i)),
        Num::F(f) => finite(who, f),
    }
}

fn add(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut acc = Num::I(0);
    for v in a {
        acc = add2("+", acc, num("+", v)?)?;
    }
    done("+", acc)
}

fn sub(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let first = num("-", &a[0])?;
    if a.len() == 1 {
        return done("-", sub2("-", Num::I(0), first)?);
    }
    let mut acc = first;
    for v in &a[1..] {
        acc = sub2("-", acc, num("-", v)?)?;
    }
    done("-", acc)
}

fn mul(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut acc = Num::I(1);
    for v in a {
        acc = mul2("*", acc, num("*", v)?)?;
    }
    done("*", acc)
}

fn div(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let first = num("/", &a[0])?;
    if a.len() == 1 {
        return done("/", div2("/", Num::I(1), first)?);
    }
    let mut acc = first;
    for v in &a[1..] {
        acc = div2("/", acc, num("/", v)?)?;
    }
    done("/", acc)
}

fn quotient(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (x, y) = (num("quotient", &a[0])?, num("quotient", &a[1])?);
    if y.f() == 0.0 {
        return Err(err_value("quotient: division by zero"));
    }
    match (x, y) {
        (Num::I(x), Num::I(y)) => x.checked_div(y).map(Value::Int).ok_or_else(|| overflow("quotient")),
        _ => finite("quotient", (x.f() / y.f()).trunc()),
    }
}

fn modulo(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (x, y) = (num("mod", &a[0])?, num("mod", &a[1])?);
    if y.f() == 0.0 {
        return Err(err_value("mod: division by zero"));
    }
    match (x, y) {
        (Num::I(x), Num::I(y)) => {
            let r = x.checked_rem(y).unwrap_or(0);
            Ok(Value::Int(if r != 0 && ((r < 0) != (y < 0)) { r + y } else { r }))
        }
        _ => {
            let (x, y) = (x.f(), y.f());
            finite("mod", x - y * (x / y).floor())
        }
    }
}

fn remainder(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (x, y) = (num("rem", &a[0])?, num("rem", &a[1])?);
    if y.f() == 0.0 {
        return Err(err_value("rem: division by zero"));
    }
    match (x, y) {
        (Num::I(x), Num::I(y)) => Ok(Value::Int(x.checked_rem(y).unwrap_or(0))),
        _ => finite("rem", x.f() % y.f()),
    }
}

fn eq(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(a.windows(2).all(|w| equal(&w[0], &w[1]))))
}

fn neq(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(!equal(&a[0], &a[1])))
}

fn chain(who: &str, a: &[Value], ok: fn(std::cmp::Ordering) -> bool) -> Result<Value, Error> {
    let mut prev = num(who, &a[0])?;
    let mut all = true;
    for v in &a[1..] {
        let cur = num(who, v)?;
        let ord = match (prev, cur) {
            (Num::I(x), Num::I(y)) => x.cmp(&y),
            _ => prev.f().partial_cmp(&cur.f()).unwrap_or(std::cmp::Ordering::Equal),
        };
        if !ok(ord) {
            all = false;
        }
        prev = cur;
    }
    Ok(Value::Bool(all))
}

fn lt(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    chain("<", a, |o| o.is_lt())
}

fn gt(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    chain(">", a, |o| o.is_gt())
}

fn le(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    chain("<=", a, |o| o.is_le())
}

fn ge(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    chain(">=", a, |o| o.is_ge())
}

fn pick(who: &str, a: &[Value], take_new: fn(f64, f64) -> bool) -> Result<Value, Error> {
    let mut best = num(who, &a[0])?;
    for v in &a[1..] {
        let cur = num(who, v)?;
        if take_new(cur.f(), best.f()) {
            best = cur;
        }
    }
    Ok(best.value())
}

fn min(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    pick("min", a, |new, best| new < best)
}

fn max(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    pick("max", a, |new, best| new > best)
}

fn abs(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    match num("abs", &a[0])? {
        Num::I(i) => i.checked_abs().map(Value::Int).ok_or_else(|| overflow("abs")),
        Num::F(f) => Ok(Value::Float(f.abs())),
    }
}

fn clamp(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (x, lo, hi) = (num("clamp", &a[0])?, num("clamp", &a[1])?, num("clamp", &a[2])?);
    if lo.f() > hi.f() {
        return Err(err_value(format!("clamp: the low bound {} is above the high bound {}", a[1], a[2])).with_hint("the order is (clamp x lo hi)"));
    }
    Ok(if x.f() < lo.f() { lo.value() } else if x.f() > hi.f() { hi.value() } else { x.value() })
}

fn to_int(who: &str, v: &Value, f: fn(f64) -> f64) -> Result<Value, Error> {
    match num(who, v)? {
        Num::I(i) => Ok(Value::Int(i)),
        Num::F(x) => {
            let r = f(x);
            if !r.is_finite() || r.abs() >= 9.2e18 {
                return Err(err_value(format!("{who}: {} does not fit in an integer", float_text(x))));
            }
            Ok(Value::Int(r as i64))
        }
    }
}

fn floor(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    to_int("floor", &a[0], f64::floor)
}

fn ceil(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    to_int("ceil", &a[0], f64::ceil)
}

fn round(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    to_int("round", &a[0], f64::round)
}

fn trunc(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    to_int("trunc", &a[0], f64::trunc)
}

fn inc(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    done("1+", add2("1+", num("1+", &a[0])?, Num::I(1))?)
}

fn dec(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    done("1-", sub2("1-", num("1-", &a[0])?, Num::I(1))?)
}

fn math1(who: &'static str, a: &[Value], f: fn(f64) -> f64) -> Result<Value, Error> {
    finite(who, f(float_arg(who, &a[0])?))
}

fn sqrt(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("sqrt", a, f64::sqrt)
}

fn pow(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    // a float always, like the other math functions (GOAL.md 1.7); whole powers of integers are (* x x)
    finite("pow", num("pow", &a[0])?.f().powf(num("pow", &a[1])?.f()))
}

fn exp(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("exp", a, f64::exp)
}

fn log(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("log", a, f64::ln)
}

fn sin(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("sin", a, f64::sin)
}

fn cos(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("cos", a, f64::cos)
}

fn tan(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("tan", a, f64::tan)
}

fn asin(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("asin", a, f64::asin)
}

fn acos(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("acos", a, f64::acos)
}

fn atan(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let y = float_arg("atan", &a[0])?;
    match a.get(1) {
        Some(x) => finite("atan", y.atan2(float_arg("atan", x)?)),
        None => finite("atan", y.atan()),
    }
}

fn deg_to_rad(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("deg->rad", a, f64::to_radians)
}

fn rad_to_deg(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    math1("rad->deg", a, f64::to_degrees)
}

fn seek(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (x, target, step) = (num("seek", &a[0])?, num("seek", &a[1])?, num("seek", &a[2])?);
    if step.f() < 0.0 {
        return Err(err_value(format!("seek: the step must not be negative, got {}", a[2])).with_hint("the order is (seek current target step)"));
    }
    if let (Num::I(x), Num::I(t), Num::I(s)) = (x, target, step) {
        let err = t as i128 - x as i128;
        return Ok(Value::Int(if (s as i128) >= err.abs() { t } else if err >= 0 { x + s } else { x - s }));
    }
    let (x, t, s) = (x.f(), target.f(), step.f());
    let err = t - x;
    finite("seek", if s >= err.abs() { t } else if err >= 0.0 { x + s } else { x - s })
}

fn lerp(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (x, y, t) = (float_arg("lerp", &a[0])?, float_arg("lerp", &a[1])?, float_arg("lerp", &a[2])?);
    finite("lerp", x + t * (y - x))
}

fn lerp_clamp(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (x, y, t) = (float_arg("lerp-clamp", &a[0])?, float_arg("lerp-clamp", &a[1])?, float_arg("lerp-clamp", &a[2])?);
    finite("lerp-clamp", x + t.clamp(0.0, 1.0) * (y - x))
}

fn lerp_scale(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let w = "lerp-scale";
    let (out_lo, out_hi, x, in_lo, in_hi) = (float_arg(w, &a[0])?, float_arg(w, &a[1])?, float_arg(w, &a[2])?, float_arg(w, &a[3])?, float_arg(w, &a[4])?);
    if in_lo == in_hi {
        return Err(err_value("lerp-scale: the input range is empty (in-lo equals in-hi)").with_hint("the order is (lerp-scale out-lo out-hi x in-lo in-hi)"));
    }
    let scale = ((x - in_lo) / (in_hi - in_lo)).clamp(0.0, 1.0);
    finite(w, (1.0 - scale) * out_lo + scale * out_hi)
}

fn is_zero(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(num("zero?", &a[0])?.f() == 0.0))
}

fn is_nonzero(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(num("nonzero?", &a[0])?.f() != 0.0))
}

fn is_positive(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(num("positive?", &a[0])?.f() > 0.0))
}

fn is_negative(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(num("negative?", &a[0])?.f() < 0.0))
}

fn is_even(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(int_arg("even?", &a[0])? % 2 == 0))
}

fn is_odd(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(int_arg("odd?", &a[0])? % 2 != 0))
}

// ---------------------------------------------------------------------------------------------
// macros
// ---------------------------------------------------------------------------------------------

fn gensym(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let prefix = match a.first() {
        Some(Value::Str(s)) => s.to_string(),
        Some(Value::Sym(s)) => s.name().to_string(),
        Some(other) => return Err(err_type(format!("gensym: the prefix must be a string, got {}", other.describe()))),
        None => String::from("g"),
    };
    Ok(Value::Sym(Symbol::fresh(&prefix)))
}

/// Expands the form once if its head is a macro. The bool says whether anything happened.
fn expand_once(it: &mut Interp, form: &Value) -> Result<(Value, bool), Error> {
    if let Value::Pair(p) = form {
        if let Value::Sym(s) = &p.car {
            if let (Some(mac), Some(args)) = (it.global_macro(*s), p.cdr.seq_items()) {
                return Ok((it.expand_macro(&mac, args, p.pos)?, true));
            }
        }
    }
    Ok((form.clone(), false))
}

fn macroexpand_1(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(expand_once(it, &a[0])?.0)
}

fn expand_head(it: &mut Interp, form: &Value) -> Result<Value, Error> {
    let mut cur = form.clone();
    for _ in 0..1000 {
        let (next, changed) = expand_once(it, &cur)?;
        if !changed {
            return Ok(next);
        }
        cur = next;
    }
    Err(err_limit("macroexpand: the form is still a macro call after 1000 expansions"))
}

fn macroexpand(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    expand_head(it, &a[0])
}

fn expand_all(it: &mut Interp, form: &Value, depth: usize) -> Result<Value, Error> {
    if depth > 200 {
        return Err(err_limit("macroexpand-all: the form nests deeper than 200"));
    }
    match form {
        Value::Pair(_) => {
            let head = expand_head(it, form)?;
            let Value::Pair(p) = &head else {
                return Ok(head);
            };
            if matches!(&p.car, Value::Sym(s) if &*s.name() == "quote") {
                return Ok(head);
            }
            match head.seq_items() {
                Some(items) => {
                    let mut out = Vec::with_capacity(items.len());
                    for item in &items {
                        out.push(expand_all(it, item, depth + 1)?);
                    }
                    Ok(Value::list(out))
                }
                None => Ok(head.clone()),
            }
        }
        Value::Vec(items) => {
            let mut out = Vec::with_capacity(items.0.len());
            for item in &items.0 {
                out.push(expand_all(it, item, depth + 1)?);
            }
            Ok(Value::vec(out))
        }
        Value::Map(m) => {
            let mut out = Vec::with_capacity(m.0.len());
            for (k, v) in &m.0 {
                out.push((k.clone(), expand_all(it, v, depth + 1)?));
            }
            Ok(Value::map(out))
        }
        other => Ok(other.clone()),
    }
}

fn macroexpand_all(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    expand_all(it, &a[0], 0)
}

// ---------------------------------------------------------------------------------------------
// errors
// ---------------------------------------------------------------------------------------------

fn error(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let message = match &a[0] {
        Value::Str(ctl) => format_text(it, "error", ctl, &a[1..])?,
        other => {
            let mut text = display_text(other);
            for extra in &a[1..] {
                text.push(' ');
                text.push_str(&display_text(extra));
            }
            text
        }
    };
    Err(Error::new(ErrorKind::User, message))
}

fn raise(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Err(Interp::error_from_value(&a[0]))
}

fn assert(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    if a[0].truthy() {
        return Ok(Value::Bool(true));
    }
    let message = match a.get(1) {
        Some(Value::Str(ctl)) => format_text(it, "assert", ctl, &a[2..])?,
        Some(other) => display_text(other),
        None => String::from("assertion failed"),
    };
    Err(Error::new(ErrorKind::User, message))
}

fn unprotect(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Value::Sym(s) = &a[0] else {
        return Err(err_type(format!("unprotect!: give the name quoted, (unprotect! 'name); got {}", a[0].describe())));
    };
    if it.specials.contains_key(s) {
        return Err(err_value(format!("{} is a special form; special forms cannot be replaced", s.name())));
    }
    let slot = it.global_slot(*s);
    slot.protected = false;
    slot.constant = false;
    Ok(a[0].clone())
}

// ---------------------------------------------------------------------------------------------
// text out
// ---------------------------------------------------------------------------------------------

fn print(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut line = String::new();
    for (i, v) in a.iter().enumerate() {
        if i > 0 {
            line.push(' ');
        }
        line.push_str(&display_text(v));
    }
    line.push('\n');
    it.write_out(&line)?;
    Ok(Value::Nil)
}

fn str_join(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut out = String::new();
    for v in a {
        out.push_str(&display_text(v));
        if out.len() > MAX_STRING {
            return Err(err_limit(format!("str: the string would be longer than {MAX_STRING} bytes")));
        }
    }
    it.charge(out.len() / 16)?;
    Ok(Value::string(out))
}

fn format(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Value::Str(ctl) = &a[1] else {
        return Err(err_type(format!("format: the second argument is the text with ~ directives, got {}", a[1].describe())).with_hint("(format #t \"x = ~A~%\" x) writes; (format #f ...) returns the string"));
    };
    let text = format_text(it, "format", ctl, &a[2..])?;
    match &a[0] {
        Value::Bool(false) | Value::Nil => Ok(Value::string(text)),
        Value::Bool(true) | Value::Int(0) => {
            it.write_out(&text)?;
            Ok(Value::Nil)
        }
        other => Err(err_type(format!("format: the first argument is #t (write) or #f (return the string), got {}", other.describe()))),
    }
}

/// A float with a fixed number of decimals, halves rounded away from zero as `(round x)` does
/// (Rust's own formatting rounds a half to the even digit).
fn fixed(f: f64, precision: usize) -> String {
    let scale = 10f64.powi(precision as i32);
    let scaled = f * scale;
    if scaled.is_finite() && scaled.abs() < 9.0e15 {
        let rounded = scaled.round() / scale;
        format!("{rounded:.precision$}")
    } else {
        format!("{f:.precision$}")
    }
}

fn pad_left(text: String, width: usize, pad: char) -> String {
    let n = text.chars().count();
    if n >= width { text } else { pad.to_string().repeat(width - n) + &text }
}

/// Builds the text of a `format` call. `who` names the caller for error messages.
pub(crate) fn format_text(it: &mut Interp, who: &str, ctl: &str, args: &[Value]) -> Result<String, Error> {
    let mut out = String::new();
    let mut next = 0usize;
    let mut chars = ctl.chars().peekable();
    let take = |next: &mut usize, code: char| -> Result<Value, Error> {
        let v = args.get(*next).cloned().ok_or_else(|| err_arity(format!("{who}: the text asks for more values than were given (~{code} has no argument)")))?;
        *next += 1;
        Ok(v)
    };
    while let Some(c) = chars.next() {
        if c != '~' {
            out.push(c);
            continue;
        }
        // optional parameters: numbers or 'c, separated by commas
        let mut params: Vec<Option<String>> = Vec::new();
        let mut cur = String::new();
        let mut any = false;
        let code = loop {
            match chars.next() {
                None => return Err(err_value(format!("{who}: the text ends in the middle of a ~ directive"))),
                Some('\'') => {
                    match chars.next() {
                        Some(pc) => cur = format!("'{pc}"),
                        None => return Err(err_value(format!("{who}: the text ends in the middle of a ~ directive"))),
                    }
                    any = true;
                }
                Some(d) if d.is_ascii_digit() || d == '-' => {
                    cur.push(d);
                    any = true;
                }
                Some(',') => {
                    params.push(if cur.is_empty() { None } else { Some(std::mem::take(&mut cur)) });
                    any = true;
                }
                Some(code) => {
                    if any {
                        params.push(if cur.is_empty() { None } else { Some(std::mem::take(&mut cur)) });
                    }
                    break code;
                }
            }
        };
        let width = params.first().and_then(|p| p.as_ref()).and_then(|p| p.parse::<usize>().ok()).unwrap_or(0);
        if width > 4096 {
            return Err(err_value(format!("{who}: a width of {width} is more than the 4096 a directive may ask for")));
        }
        let pad = |default: char| params.get(1).and_then(|p| p.as_ref()).and_then(|p| p.strip_prefix('\'')).and_then(|p| p.chars().next()).unwrap_or(default);
        match code {
            '%' => out.push('\n'),
            '~' => out.push('~'),
            'T' | 't' => out.push('\t'),
            'A' | 'a' => {
                let v = take(&mut next, code)?;
                out.push_str(&pad_left(v.to_string(), width, pad(' ')));
            }
            'S' | 's' => {
                let v = take(&mut next, code)?;
                out.push_str(&pad_left(display_text(&v), width, pad(' ')));
            }
            'D' | 'd' => {
                let v = take(&mut next, code)?;
                let i = int_arg(&format!("{who} ~D"), &v)?;
                out.push_str(&pad_left(i.to_string(), width, pad(' ')));
            }
            'X' | 'x' => {
                let v = take(&mut next, code)?;
                let i = int_arg(&format!("{who} ~X"), &v)?;
                out.push_str(&pad_left(format!("{:x}", i as u64), width, pad('0')));
            }
            'B' | 'b' => {
                let v = take(&mut next, code)?;
                let i = int_arg(&format!("{who} ~B"), &v)?;
                out.push_str(&pad_left(format!("{:b}", i as u64), width, pad('0')));
            }
            'C' | 'c' => {
                let v = take(&mut next, code)?;
                let i = int_arg(&format!("{who} ~C"), &v)?;
                match u32::try_from(i).ok().and_then(char::from_u32) {
                    Some(ch) => out.push(ch),
                    None => return Err(err_value(format!("{who}: {i} is not a character code"))),
                }
            }
            'F' => {
                let v = take(&mut next, code)?;
                let f = float_arg(&format!("{who} ~F"), &v)?;
                out.push_str(&pad_left(fixed(f, 4), 12, ' '));
            }
            'f' => {
                let v = take(&mut next, code)?;
                let f = float_arg(&format!("{who} ~f"), &v)?;
                let precision = params.get(2).and_then(|p| p.as_ref()).and_then(|p| p.parse::<usize>().ok()).unwrap_or(4).min(30);
                out.push_str(&pad_left(fixed(f, precision), width, pad(' ')));
            }
            other => {
                return Err(err_value(format!("{who}: unknown directive ~{other}")).with_hint("the directives are ~A ~S ~D ~F ~f ~X ~B ~C ~T ~% ~~ (two decimals: ~,,2f)"));
            }
        }
        if out.len() > MAX_STRING {
            return Err(err_limit(format!("{who}: the string would be longer than {MAX_STRING} bytes")));
        }
    }
    if next < args.len() {
        return Err(err_arity(format!("{who}: {} value{} given but the text uses only {next}", args.len(), if args.len() == 1 { "" } else { "s" })).with_hint("each ~A ~S ~D ~F ~f ~X ~B ~C takes one value"));
    }
    it.charge(out.len() / 16)?;
    Ok(out)
}

// ---------------------------------------------------------------------------------------------
// help
// ---------------------------------------------------------------------------------------------

/// Call shape and one line of help for each special form.
pub const SPECIAL_HELP: &[(&str, &str, &str)] = &[
    ("quote", "(quote x) 'x", "The form itself, not its value."),
    ("quasiquote", "`x", "Like quote, but ,x inserts a value and ,@x splices a list in."),
    ("if", "(if test then) (if test then else)", "One form each. Without an else, a false test gives #f."),
    ("cond", "(cond (test body...)... (else body...))", "The first true test wins."),
    ("when", "(when test body...)", "Runs the body when the test is true."),
    ("unless", "(unless test body...)", "Runs the body when the test is false."),
    ("and", "(and a b...)", "The first false value, else the last value."),
    ("or", "(or a b...)", "The first true value, else the last value."),
    ("begin", "(begin form...)", "Runs the forms in order; value of the last."),
    ("define", "(define name value) (define name \"doc\" value)", "Makes or replaces a global variable."),
    ("defconstant", "(defconstant NAME value)", "A global that cannot be changed afterwards."),
    ("defun", "(defun name (params...) \"doc\" body...)", "Defines a global function. Params: x, (x type), &optional (y default), &key (k default), &rest r, &keys m."),
    ("defmacro", "(defmacro name (params...) \"doc\" body...)", "Defines a macro: it receives forms and returns the form to run."),
    ("lambda", "(lambda (params...) body...)", "A function value; it can see the variables around it."),
    ("let", "(let ((a 1) (b 2)) body...)", "Local variables; all values are computed before any name is bound."),
    ("let*", "(let* ((a 1) (b (+ a 1))) body...)", "Local variables, one after another."),
    ("set!", "(set! name value) (set! (-> name key...) value)", "Changes an existing variable, or one place inside the map or vector it holds."),
    ("while", "(while test body...)", "Test first. Value #f."),
    ("until", "(until test body...)", "Body first, then the test; repeats while the test is false."),
    ("loop", "(loop body...)", "Forever; leave with break, return or go."),
    ("dotimes", "(dotimes (i n) body...)", "i from 0 to n-1."),
    ("countdown", "(countdown (i n) body...)", "i from n-1 down to 0."),
    ("dolist", "(dolist (x seq) body...)", "Each element of a list or vector."),
    ("break", "(break) (break value)", "Leaves the nearest loop."),
    ("continue", "(continue)", "Skips to the next pass of the nearest loop."),
    ("block", "(block name body...)", "A named exit point for return-from."),
    ("return-from", "(return-from name value)", "Leaves the named block with a value."),
    ("return", "(return value)", "Leaves the current function with a value."),
    ("->", "(-> value key...)", "Walks inward: a key into a map, an index into a list or vector. A missing key is an error that lists the keys."),
    ("the", "(the int x) (the float x)", "Converts a number."),
    ("try", "(try body... (catch e handler...) (finally cleanup...))", "Runs the body; on an error runs the handler with e bound to the error as a map."),
];

fn describe_word(it: &Interp, name: &str) -> Option<String> {
    if let Some((_, sig, doc)) = SPECIAL_HELP.iter().find(|(n, _, _)| *n == name) {
        return Some(format!("{sig}\n  special form. {doc}"));
    }
    if SPECIALS.iter().any(|(n, _)| *n == name) {
        return Some(format!("{name}\n  special form."));
    }
    let sym = Symbol::new(name);
    let doc = it.docs.get(&sym).cloned();
    match it.global(sym)? {
        Value::Native(n) => Some(format!("{}\n  {}", n.sig, n.doc)),
        Value::Func(c) => Some(format!("{}\n  function. {}", c.def.signature(), doc.as_deref().unwrap_or("(no doc string)"))),
        Value::Macro(c) => Some(format!("{}\n  macro. {}", c.def.signature(), doc.as_deref().unwrap_or("(no doc string)"))),
        other => {
            let shown = other.describe();
            Some(match doc {
                Some(d) => format!("{name}\n  variable holding {shown}. {d}"),
                None => format!("{name}\n  variable holding {shown}."),
            })
        }
    }
}

fn help(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Some(arg) = a.first() else {
        let text = it.help_overview();
        it.write_out(&text)?;
        return Ok(Value::Nil);
    };
    let name: Rc<str> = match arg {
        Value::Sym(s) | Value::Key(s) => s.name(),
        Value::Str(s) => s.clone(),
        Value::Native(n) => Rc::from(n.name),
        Value::Func(c) | Value::Macro(c) => Rc::from(c.def.display_name()),
        other => return Err(err_type(format!("help: give a name, (help 'name); got {}", other.describe()))),
    };
    match describe_word(it, &name) {
        Some(text) => {
            it.write_out(&text)?;
            it.write_out("\n")?;
            Ok(Value::Nil)
        }
        None => {
            let known = it.known_names(None);
            let close = crate::value::closest(&name, known.iter().map(|k| &**k));
            Err(Error::new(ErrorKind::Unbound, format!("help: there is no word {name}")).with_hint(crate::value::suggestion(&close)))
        }
    }
}

fn apropos(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let needle = match &a[0] {
        Value::Str(s) => s.to_lowercase(),
        Value::Sym(s) | Value::Key(s) => s.name().to_lowercase(),
        other => return Err(err_type(format!("apropos: give text to look for, got {}", other.describe()))),
    };
    let mut names: Vec<Rc<str>> = it.known_names(None).into_iter().filter(|n| n.to_lowercase().contains(&needle) && !n.starts_with('%')).collect();
    names.sort();
    names.dedup();
    Ok(Value::list(names.iter().map(|n| Value::sym(n)).collect()))
}

fn signature(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    match &a[0] {
        Value::Native(n) => Ok(Value::str(n.sig)),
        Value::Func(c) | Value::Macro(c) => Ok(Value::string(c.def.signature())),
        other => Err(err_type(format!("signature: needs a function, got {}", other.describe()))),
    }
}

// ---------------------------------------------------------------------------------------------
// json
// ---------------------------------------------------------------------------------------------

fn json(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let text = convert::to_json(&a[0])?.write();
    it.charge(text.len() / 16)?;
    Ok(Value::string(text))
}

fn json_pretty(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let text = convert::to_json(&a[0])?.write_pretty();
    it.charge(text.len() / 16)?;
    Ok(Value::string(text))
}

fn parse_json(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Value::Str(text) = &a[0] else {
        return Err(err_type(format!("parse-json: needs JSON text in a string, got {}", a[0].describe())));
    };
    it.charge(text.len() / 16)?;
    match Json::parse(text) {
        Ok(j) => Ok(convert::from_json(&j)),
        Err(e) => Err(err_value(format!("parse-json: {e}"))),
    }
}
