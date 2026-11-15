//! Lisp values to JSON and back. GOAL.md section 1.13 and the number rule of Part 2.

use std::rc::Rc;

use crate::json::Json;
use crate::value::{Error, Symbol, Value, err_limit, err_type, err_value};

const MAX_DEPTH: usize = 512;

/// The JSON form of a value. Integers stay integers and floats stay floats.
pub fn to_json(v: &Value) -> Result<Json, Error> {
    conv(v, false, 0)
}

/// The JSON form sent to the engine: as `to_json`, but a float that is a whole number is written
/// as an integer. The engine reads integer parameters strictly and would silently ignore `24.0`,
/// while every float parameter accepts `24`.
pub fn to_wire(v: &Value) -> Result<Json, Error> {
    conv(v, true, 0)
}

fn conv(v: &Value, wire: bool, depth: usize) -> Result<Json, Error> {
    if depth > MAX_DEPTH {
        return Err(err_limit(format!("the value nests deeper than {MAX_DEPTH}; it cannot be written as JSON")));
    }
    Ok(match v {
        Value::Nil | Value::Unset => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Int(*i),
        Value::Float(f) => {
            if !f.is_finite() {
                return Err(err_value("a number that is not finite cannot be written as JSON"));
            }
            if wire && f.fract() == 0.0 && f.abs() < 9.0e15 { Json::Int(*f as i64) } else { Json::Float(*f) }
        }
        Value::Str(s) => Json::Str(s.to_string()),
        Value::Sym(s) | Value::Key(s) => Json::Str(s.name().to_string()),
        Value::Empty => Json::Arr(Vec::new()),
        Value::Pair(_) | Value::Vec(_) => {
            let Some(items) = v.seq_items() else {
                return Err(err_type(format!("a dotted pair cannot be written as JSON: {}", v.describe())));
            };
            let mut out = Vec::with_capacity(items.len());
            for item in &items {
                out.push(conv(item, wire, depth + 1)?);
            }
            Json::Arr(out)
        }
        Value::Map(m) => {
            let mut out = Vec::with_capacity(m.0.len());
            for (k, val) in m.0.iter() {
                out.push((k.to_string(), conv(val, wire, depth + 1)?));
            }
            Json::Obj(out)
        }
        Value::Func(_) | Value::Macro(_) | Value::Native(_) => {
            return Err(err_type(format!("{} cannot be written as JSON", v.describe())).with_hint("JSON holds numbers, strings, #t/#f, nil, lists, vectors and maps"));
        }
    })
}

/// The JSON form of any value, never failing: what JSON cannot hold becomes its printed text.
pub fn to_json_lossy(v: &Value) -> Json {
    fn go(v: &Value, depth: usize) -> Json {
        if depth > MAX_DEPTH {
            return Json::Str(String::from("..."));
        }
        match v {
            Value::Float(f) if !f.is_finite() => Json::Str(v.to_string()),
            Value::Pair(_) | Value::Vec(_) => match v.seq_items() {
                Some(items) => Json::Arr(items.iter().map(|x| go(x, depth + 1)).collect()),
                None => Json::Str(v.to_string()),
            },
            Value::Map(m) => Json::Obj(m.0.iter().map(|(k, x)| (k.to_string(), go(x, depth + 1))).collect()),
            Value::Func(_) | Value::Macro(_) | Value::Native(_) => Json::Str(v.to_string()),
            other => conv(other, false, depth).unwrap_or_else(|_| Json::Str(other.to_string())),
        }
    }
    go(v, 0)
}

/// The Lisp value of a JSON value: objects become maps, arrays become vectors, null becomes nil.
pub fn from_json(j: &Json) -> Value {
    match j {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Bool(*b),
        Json::Int(i) => Value::Int(*i),
        Json::Float(f) => Value::Float(*f),
        Json::Str(s) => Value::str(s),
        Json::Arr(items) => Value::vec(items.iter().map(from_json).collect()),
        Json::Obj(entries) => {
            let mut out: Vec<(Rc<str>, Value)> = Vec::with_capacity(entries.len());
            for (k, v) in entries {
                let value = from_json(v);
                match out.iter_mut().find(|(name, _)| **name == **k) {
                    Some(slot) => slot.1 = value,
                    None => out.push((Rc::from(k.as_str()), value)),
                }
            }
            Value::map(out)
        }
    }
}

/// A keyword value for a map key name.
pub fn key_value(name: &str) -> Value {
    Value::Key(Symbol::new(name))
}
