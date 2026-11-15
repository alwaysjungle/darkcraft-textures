//! Built-in functions on lists, vectors, maps and strings. GOAL.md section 1.8.
//!
//! The functions that take a function argument (map, filter, reduce, sort with a test, ...) are
//! written in the Lisp itself, in core.lisp, so that they are budgeted and can pause like any code.

use std::rc::Rc;

use crate::Interp;
use crate::builtins::{MAX_SEQ, MAX_STRING, int_arg, num};
use crate::value::{Error, MANY, Native, NativeKind, Symbol, Value, display_text, equal, err_limit, err_type, err_value};

const fn plain(name: &'static str, sig: &'static str, doc: &'static str, min: u16, max: u16, f: crate::value::NativeFn) -> Native {
    Native { name, sig, doc, min, max, kind: NativeKind::Plain(f) }
}

pub static NATIVES: &[Native] = &[
    // sequences
    plain("list", "(list a b...)", "A list of the values.", 0, MANY, |_, a| Ok(Value::list(a.to_vec()))),
    plain("vector", "(vector a b...)", "A vector of the values; the same as [a b ...].", 0, MANY, |_, a| Ok(Value::vec(a.to_vec()))),
    plain("vec", "(vec seq)", "The elements as a vector.", 1, 1, |it, a| Ok(Value::vec(seq(it, "vec", &a[0])?))),
    plain("list->vector", "(list->vector l)", "The elements as a vector.", 1, 1, |it, a| Ok(Value::vec(seq(it, "list->vector", &a[0])?))),
    plain("vector->list", "(vector->list v)", "The elements as a list.", 1, 1, |it, a| Ok(Value::list(seq(it, "vector->list", &a[0])?))),
    plain("cons", "(cons a seq)", "A list with a in front. With a second argument that is not a sequence: a dotted pair.", 2, 2, cons),
    plain("car", "(car s)", "The first element. An error on an empty sequence.", 1, 1, |it, a| nth_of(it, "car", &a[0], 0)),
    plain("first", "(first s)", "The first element. An error on an empty sequence.", 1, 1, |it, a| nth_of(it, "first", &a[0], 0)),
    plain("cdr", "(cdr s)", "Everything after the first element.", 1, 1, |it, a| rest_of(it, "cdr", &a[0], 1)),
    plain("rest", "(rest s)", "Everything after the first element.", 1, 1, |it, a| rest_of(it, "rest", &a[0], 1)),
    plain("cadr", "(cadr s)", "The second element.", 1, 1, |it, a| nth_of(it, "cadr", &a[0], 1)),
    plain("second", "(second s)", "The second element.", 1, 1, |it, a| nth_of(it, "second", &a[0], 1)),
    plain("caddr", "(caddr s)", "The third element.", 1, 1, |it, a| nth_of(it, "caddr", &a[0], 2)),
    plain("third", "(third s)", "The third element.", 1, 1, |it, a| nth_of(it, "third", &a[0], 2)),
    plain("cddr", "(cddr s)", "Everything after the second element.", 1, 1, |it, a| rest_of(it, "cddr", &a[0], 2)),
    plain("caar", "(caar s)", "The first element of the first element.", 1, 1, |it, a| {
        let inner = nth_of(it, "caar", &a[0], 0)?;
        nth_of(it, "caar", &inner, 0)
    }),
    plain("last", "(last s)", "The last element. An error on an empty sequence.", 1, 1, last),
    plain("nth", "(nth s i) (nth i s)", "Element i, counting from 0. Either argument order.", 2, 2, nth),
    plain("ref", "(ref s i)", "Element i, counting from 0 (GOAL's name for nth).", 2, 2, nth),
    plain("length", "(length x)", "Elements of a sequence, entries of a map, characters of a string.", 1, 1, length),
    plain("empty?", "(empty? x)", "True for (), [], {}, \"\" and nil.", 1, 1, is_empty),
    plain("null?", "(null? x)", "True for (), [] and nil; false for everything else.", 1, 1, |_, a| Ok(Value::Bool(match &a[0] {
        Value::Empty | Value::Nil => true,
        Value::Vec(v) => v.0.is_empty(),
        _ => false,
    }))),
    plain("append", "(append s1 s2...)", "The sequences joined; the result has the kind of the first.", 0, MANY, append),
    plain("append!", "(append! s1 s2...)", "The same as append: keep the result.", 0, MANY, append),
    plain("reverse", "(reverse s)", "The elements in the opposite order.", 1, 1, reverse),
    plain("take", "(take s n)", "The first n elements.", 2, 2, take),
    plain("drop", "(drop s n)", "Everything after the first n elements.", 2, 2, drop_n),
    plain("slice", "(slice s start) (slice s start end)", "The elements from start up to but not including end.", 2, 3, slice),
    plain("range", "(range n) (range a b) (range a b step)", "A list of numbers from a (default 0) up to but not including b.", 1, 3, range),
    plain("member", "(member x s)", "The rest of s starting at the first x, or #f.", 2, 2, member),
    plain("member?", "(member? x s)", "True when x is an element of s.", 2, 2, |it, a| Ok(Value::Bool(seq(it, "member?", &a[1])?.iter().any(|v| equal(v, &a[0]))))),
    plain("index-of", "(index-of s x)", "The position of the first x in s, or #f.", 2, 2, index_of),
    plain("delete", "(delete x s)", "s without the first x.", 2, 2, delete),
    plain("delete!", "(delete! x s)", "The same as delete: keep the result.", 2, 2, delete),
    plain("flatten", "(flatten s)", "All elements of nested sequences in one flat sequence.", 1, 1, flatten),
    plain("distinct", "(distinct s)", "s without repeated elements (first occurrences kept).", 1, 1, distinct),
    plain("zip", "(zip s1 s2...)", "A list of [a b ...] vectors, one per position, as long as the shortest.", 1, MANY, zip),
    plain("repeat", "(repeat n x)", "A list holding x n times.", 2, 2, repeat),
    plain("sum", "(sum s)", "The numbers of s added up.", 1, 1, sum),
    plain("%end", "(%end)", "Internal: as the last step of a set! place, the position just past the last element (push! uses it).", 0, 0, |it, _| Ok(it.native_value("%end"))),
    plain("%system-word?", "(%system-word? 'name)", "Internal: #t when the name is one of the system's own words (a special form or a protected name), which define refuses to replace.", 1, 1, |it, a| Ok(Value::Bool(a[0].key_name().is_some_and(|n| it.is_system_word(&n))))),
    plain("%like", "(%like model seq)", "Internal: seq as a sequence of the kind of model.", 2, 2, |it, a| Ok(Value::seq_like(&a[0], seq(it, "map", &a[1])?))),
    plain("%sort", "(%sort s)", "Internal: s in natural order (numbers, or strings).", 1, 1, sort_natural),
    plain("%sort-keys", "(%sort-keys keys s)", "Internal: s ordered by the matching keys.", 2, 2, sort_keys),
    plain("%qq-list", "(%qq-list seq...)", "Internal: joins the pieces of a quasiquoted list.", 0, MANY, qq_list),
    plain("%qq-list*", "(%qq-list* seq... tail)", "Internal: joins the pieces of a quasiquoted list that ends in a tail.", 1, MANY, qq_list_star),
    // maps
    plain("hash-map", "(hash-map k v...)", "A map from keys and values; the keys are evaluated (keyword, string or symbol).", 0, MANY, hash_map),
    plain("get", "(get m k) (get m k default)", "The value at a key (or index), or the default (else nil) when it is absent.", 2, 3, get),
    plain("assoc", "(assoc m k v...) (assoc key alist)", "With a map first: a new map with the keys set. With two arguments: GOAL's alist lookup, the entry whose first element is the key, or #f.", 2, MANY, assoc),
    plain("dissoc", "(dissoc m k...)", "A new map without the keys.", 1, MANY, dissoc),
    plain("merge", "(merge m1 m2...)", "The maps joined; later values win.", 0, MANY, merge),
    plain("get-in", "(get-in m [k1 k2]) (get-in m [k1 k2] default)", "The value at a path of keys and indices, or the default (else nil).", 2, 3, get_in),
    plain("assoc-in", "(assoc-in m [k1 k2] v)", "A copy with the value at the path set; missing maps on the way are made.", 3, 3, assoc_in),
    plain("keys", "(keys m)", "The keys of a map, as a list of keywords.", 1, 1, keys),
    plain("vals", "(vals m)", "The values of a map, as a list.", 1, 1, vals),
    plain("entries", "(entries m)", "The entries of a map as a list of [key value] vectors.", 1, 1, entries),
    plain("has-key?", "(has-key? m k)", "True when the map has the key.", 2, 2, has_key),
    plain("select-keys", "(select-keys m [k...])", "A map with only the listed keys (those that exist).", 2, 2, select_keys),
    // strings
    plain("string-append", "(string-append s...)", "The strings joined.", 0, MANY, string_append),
    plain("string-length", "(string-length s)", "The number of characters.", 1, 1, |_, a| Ok(Value::Int(text("string-length", &a[0])?.chars().count() as i64))),
    plain("substring", "(substring s start) (substring s start end)", "The characters from start up to but not including end.", 2, 3, substring),
    plain("string-ref", "(string-ref s i)", "The code of character i.", 2, 2, string_ref),
    plain("string-upcase", "(string-upcase s)", "In upper case.", 1, 1, |_, a| Ok(Value::string(text("string-upcase", &a[0])?.to_uppercase()))),
    plain("string-downcase", "(string-downcase s)", "In lower case.", 1, 1, |_, a| Ok(Value::string(text("string-downcase", &a[0])?.to_lowercase()))),
    plain("string-trim", "(string-trim s)", "Without blanks at both ends.", 1, 1, |_, a| Ok(Value::str(text("string-trim", &a[0])?.trim()))),
    plain("string-replace", "(string-replace s from to)", "Every from replaced by to.", 3, 3, string_replace),
    plain("string-split", "(string-split s sep)", "The pieces of s between separators, as a list.", 2, 2, string_split),
    plain("string-join", "(string-join seq sep)", "The elements joined with sep between them.", 1, 2, string_join),
    plain("string-contains?", "(string-contains? s sub)", "True when sub occurs in s.", 2, 2, |_, a| Ok(Value::Bool(text("string-contains?", &a[0])?.contains(&**text("string-contains?", &a[1])?)))),
    plain("string-starts-with?", "(string-starts-with? s p)", "True when s begins with p.", 2, 2, |_, a| Ok(Value::Bool(text("string-starts-with?", &a[0])?.starts_with(&**text("string-starts-with?", &a[1])?)))),
    plain("string-ends-with?", "(string-ends-with? s p)", "True when s ends with p.", 2, 2, |_, a| Ok(Value::Bool(text("string-ends-with?", &a[0])?.ends_with(&**text("string-ends-with?", &a[1])?)))),
    plain("string-index", "(string-index s sub)", "The position of the first sub in s, or #f.", 2, 2, string_index),
    plain("string=?", "(string=? a b)", "True when the two strings are the same text.", 2, 2, |_, a| Ok(Value::Bool(text("string=?", &a[0])? == text("string=?", &a[1])?))),
    plain("string<?", "(string<? a b)", "True when a sorts before b.", 2, 2, |_, a| Ok(Value::Bool(text("string<?", &a[0])? < text("string<?", &a[1])?))),
    plain("string->number", "(string->number s)", "The number written in s, or #f when the text is not a number.", 1, 1, string_to_number),
    plain("number->string", "(number->string n)", "The number as text.", 1, 1, |_, a| {
        num("number->string", &a[0])?;
        Ok(Value::string(a[0].to_string()))
    }),
    plain("string->symbol", "(string->symbol s)", "The symbol with that name.", 1, 1, |_, a| Ok(Value::Sym(Symbol::new(&name_of("string->symbol", &a[0])?)))),
    plain("symbol->string", "(symbol->string s)", "The name of a symbol.", 1, 1, |_, a| Ok(Value::Str(name_of("symbol->string", &a[0])?))),
    plain("string->keyword", "(string->keyword s)", "The keyword with that name.", 1, 1, |_, a| Ok(Value::Key(Symbol::new(&name_of("string->keyword", &a[0])?)))),
    plain("keyword->string", "(keyword->string k)", "The name of a keyword, without the colon.", 1, 1, |_, a| Ok(Value::Str(name_of("keyword->string", &a[0])?))),
    plain("name", "(name x)", "The name of a symbol or keyword (or the string itself), as a string.", 1, 1, |_, a| Ok(Value::Str(name_of("name", &a[0])?))),
    plain("did-you-mean", "(did-you-mean name candidates)", "A hint such as \"did you mean a or b?\" naming the candidates closest to name, or an empty string when none is close.", 2, 2, did_you_mean),
];

// ---------------------------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------------------------

/// The elements of a list or vector argument.
/// The elements of a list or vector as a Rust vector. Copying them out is work in proportion to their
/// number, so it is charged to the step budget: a loop of calls on a long sequence cannot stall.
pub(crate) fn seq(it: &mut Interp, who: &str, v: &Value) -> Result<Vec<Value>, Error> {
    // A step of the budget is worth about 30 ns. Copying out of a vector costs a few ns an element; a list
    // is walked cell by cell and is usually built again cell by cell afterwards (each cell an allocation).
    if let Some(n) = v.seq_len() {
        it.charge(if matches!(v, Value::Vec(_)) { n / 4 } else { n * 2 })?;
    }
    match v.seq_items() {
        Some(items) => Ok(items),
        None => {
            let hint = match v {
                Value::Map(_) => "for a map use (keys m), (vals m) or (entries m)",
                Value::Nil => "nil is not an empty list; an empty list is () or []",
                Value::Pair(_) => "this is a dotted list, not a proper list",
                _ => "",
            };
            Err(err_type(format!("{who} needs a list or a vector, got {}", v.describe())).with_hint(hint))
        }
    }
}

pub(crate) fn text<'a>(who: &str, v: &'a Value) -> Result<&'a Rc<str>, Error> {
    match v {
        Value::Str(s) => Ok(s),
        other => Err(err_type(format!("{who} needs a string, got {}", other.describe())).with_hint("(str x) turns any value into text")),
    }
}

fn name_of(who: &str, v: &Value) -> Result<Rc<str>, Error> {
    v.key_name().ok_or_else(|| err_type(format!("{who} needs a string, symbol or keyword, got {}", v.describe())))
}

fn check_len(who: &str, n: usize) -> Result<(), Error> {
    if n > MAX_SEQ { Err(err_limit(format!("{who}: the sequence would have {n} elements; the limit is {MAX_SEQ}"))) } else { Ok(()) }
}

fn check_text(who: &str, n: usize) -> Result<(), Error> {
    if n > MAX_STRING { Err(err_limit(format!("{who}: the string would be {n} bytes long; the limit is {MAX_STRING}"))) } else { Ok(()) }
}

fn count_arg(who: &str, v: &Value) -> Result<usize, Error> {
    let n = int_arg(who, v)?;
    if n < 0 { Err(err_value(format!("{who}: the count must not be negative, got {n}"))) } else { Ok(n as usize) }
}

fn too_short(who: &str, n: usize) -> Error {
    if n == 0 {
        err_value(format!("{who}: the sequence is empty")).with_hint("test with (empty? s) or (null? s) first")
    } else {
        err_value(format!("{who}: the sequence has only {n} element{}", if n == 1 { "" } else { "s" }))
    }
}

/// Element `i` of a list, a vector or a dotted pair, without copying the sequence. Reaching element `i`
/// of a list means walking `i` cells, which is charged.
fn nth_of(it: &mut Interp, who: &str, s: &Value, i: usize) -> Result<Value, Error> {
    match s {
        Value::Vec(v) => v.0.get(i).cloned().ok_or_else(|| too_short(who, v.0.len())),
        Value::Pair(_) => {
            it.charge(i / 8)?;
            let mut cur = s;
            let mut left = i;
            loop {
                match cur {
                    Value::Pair(p) if left == 0 => return Ok(p.car.clone()),
                    Value::Pair(p) => {
                        left -= 1;
                        cur = &p.cdr;
                    }
                    _ => return Err(too_short(who, i - left)),
                }
            }
        }
        Value::Empty => Err(too_short(who, 0)),
        other => Err(err_type(format!("{who} needs a list or a vector, got {}", other.describe())).with_hint(match other {
            Value::Map(_) => "for a map use (keys m), (vals m) or (entries m)",
            Value::Nil => "nil is not an empty list; an empty list is () or []",
            _ => "",
        })),
    }
}

/// Everything after the first `n` elements. For a list this is the list's own tail (nothing is copied).
fn rest_of(it: &mut Interp, who: &str, s: &Value, n: usize) -> Result<Value, Error> {
    match s {
        Value::Pair(_) | Value::Empty => {
            let mut cur = s.clone();
            for _ in 0..n {
                cur = match &cur {
                    Value::Pair(p) => p.cdr.clone(),
                    _ => break,
                };
            }
            Ok(cur)
        }
        Value::Vec(v) => {
            it.charge(v.0.len() / 8)?;
            Ok(Value::vec(v.0.iter().skip(n).cloned().collect()))
        }
        other => Err(err_type(format!("{who} needs a list or a vector, got {}", other.describe()))),
    }
}

/// Element `i` of a sequence when there is one, without copying the sequence.
fn elem_at(it: &mut Interp, s: &Value, i: i64) -> Result<Option<Value>, Error> {
    if i < 0 {
        return Ok(None);
    }
    match s {
        Value::Vec(v) => Ok(v.0.get(i as usize).cloned()),
        Value::Pair(p) if (i as usize) < p.len() => nth_of(it, "nth", s, i as usize).map(Some),
        _ => Ok(None),
    }
}

/// Charges work in proportion to the size of the maps among the arguments (a map is searched entry by entry).
fn charge_maps(it: &mut Interp, a: &[Value]) -> Result<(), Error> {
    let entries: usize = a.iter().map(|v| if let Value::Map(m) = v { m.0.len() } else { 0 }).sum();
    it.charge(entries / 8)
}

// ---------------------------------------------------------------------------------------------
// sequences
// ---------------------------------------------------------------------------------------------

fn cons(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    match &a[1] {
        Value::Vec(v) => {
            check_len("cons", v.0.len() + 1)?;
            it.charge(v.0.len() / 8)?;
            let mut items = Vec::with_capacity(v.0.len() + 1);
            items.push(a[0].clone());
            items.extend(v.0.iter().cloned());
            Ok(Value::list(items))
        }
        tail => {
            if let Value::Pair(p) = tail {
                check_len("cons", p.len() + 1)?;
            }
            Ok(Value::cons(a[0].clone(), tail.clone()))
        }
    }
}

fn last(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    match &a[0] {
        Value::Vec(v) => v.0.last().cloned().ok_or_else(|| err_value("last: the sequence is empty")),
        Value::Pair(first) => {
            it.charge(first.len() / 8)?;
            let mut cur = first;
            while let Value::Pair(next) = &cur.cdr {
                cur = next;
            }
            Ok(cur.car.clone())
        }
        Value::Empty => Err(err_value("last: the sequence is empty")),
        other => Err(err_type(format!("last needs a list or a vector, got {}", other.describe()))),
    }
}

fn nth(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (s, i) = if a[0].is_seq() { (&a[0], &a[1]) } else { (&a[1], &a[0]) };
    let Some(len) = s.seq_len() else {
        return Err(err_type(format!("nth needs a list or a vector and an index, got {} and {}", a[0].describe(), a[1].describe())));
    };
    let i = int_arg("nth", i)?;
    if i < 0 || i as usize >= len {
        return Err(err_value(format!("nth: index {i} is out of range: the sequence has {len} element{}", if len == 1 { "" } else { "s" })).with_hint("the first element is index 0"));
    }
    nth_of(it, "nth", s, i as usize)
}

fn length(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let n = match &a[0] {
        Value::Map(m) => m.0.len(),
        Value::Str(s) => {
            it.charge(s.len() / 64)?;
            s.chars().count()
        }
        Value::Nil => 0,
        other => other.seq_len().ok_or_else(|| err_type(format!("length needs a sequence, a map or a string, got {}", other.describe())))?,
    };
    Ok(Value::Int(n as i64))
}

fn is_empty(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    Ok(Value::Bool(match &a[0] {
        Value::Empty | Value::Nil => true,
        Value::Pair(_) => false,
        Value::Vec(v) => v.0.is_empty(),
        Value::Map(m) => m.0.is_empty(),
        Value::Str(s) => s.is_empty(),
        other => return Err(err_type(format!("empty? needs a sequence, a map or a string, got {}", other.describe()))),
    }))
}

fn append(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut out: Vec<Value> = Vec::new();
    for s in a {
        if !matches!(s, Value::Nil) {
            out.extend(seq(it, "append", s)?);
        }
        check_len("append", out.len())?;
    }
    it.charge(out.len() / 8)?;
    Ok(match a.first() {
        Some(first) => Value::seq_like(first, out),
        None => Value::Empty,
    })
}

fn reverse(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut items = seq(it, "reverse", &a[0])?;
    it.charge(items.len() / 8)?;
    items.reverse();
    Ok(Value::seq_like(&a[0], items))
}

fn take(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "take", &a[0])?;
    let n = count_arg("take", &a[1])?.min(items.len());
    Ok(Value::seq_like(&a[0], items[..n].to_vec()))
}

fn drop_n(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "drop", &a[0])?;
    let n = count_arg("drop", &a[1])?.min(items.len());
    Ok(Value::seq_like(&a[0], items[n..].to_vec()))
}

fn slice(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "slice", &a[0])?;
    let start = count_arg("slice", &a[1])?.min(items.len());
    let end = match a.get(2) {
        Some(e) => count_arg("slice", e)?.min(items.len()),
        None => items.len(),
    };
    if start > end {
        return Err(err_value(format!("slice: the start {start} is after the end {end}")));
    }
    Ok(Value::seq_like(&a[0], items[start..end].to_vec()))
}

fn range(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let nums: Vec<crate::builtins::Num> = a.iter().map(|v| num("range", v)).collect::<Result<_, _>>()?;
    let all_int = a.iter().all(|v| matches!(v, Value::Int(_)));
    let f = |i: usize| -> f64 {
        match nums[i] {
            crate::builtins::Num::I(x) => x as f64,
            crate::builtins::Num::F(x) => x,
        }
    };
    let (start, end, step) = match nums.len() {
        1 => (0.0, f(0), 1.0),
        2 => (f(0), f(1), 1.0),
        _ => (f(0), f(1), f(2)),
    };
    if step == 0.0 {
        return Err(err_value("range: the step must not be zero"));
    }
    if all_int {
        // whole numbers are counted exactly: the float path below loses the last digits of very large ones
        let int = |i: usize| -> i128 {
            match nums[i] {
                crate::builtins::Num::I(x) => x as i128,
                crate::builtins::Num::F(x) => x as i128,
            }
        };
        let (start, end, step) = match nums.len() {
            1 => (0, int(0), 1),
            2 => (int(0), int(1), 1),
            _ => (int(0), int(1), int(2)),
        };
        let span = end - start;
        let count = if (span > 0) != (step > 0) || span == 0 { 0 } else { ((span.abs() + step.abs() - 1) / step.abs()) as u128 };
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        check_len("range", count)?;
        it.charge(count * 2)?;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            out.push(Value::Int((start + step * i as i128) as i64));
        }
        return Ok(Value::list(out));
    }
    let count = ((end - start) / step).ceil();
    let count = if count.is_finite() && count > 0.0 { count as usize } else { 0 };
    check_len("range", count)?;
    it.charge(count * 2)?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let x = start + step * i as f64;
        out.push(if all_int { Value::Int(x as i64) } else { Value::Float(x) });
    }
    Ok(Value::list(out))
}

fn member(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "member", &a[1])?;
    match items.iter().position(|v| equal(v, &a[0])) {
        Some(i) => Ok(Value::seq_like(&a[1], items[i..].to_vec())),
        None => Ok(Value::Bool(false)),
    }
}

fn index_of(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "index-of", &a[0])?;
    Ok(match items.iter().position(|v| equal(v, &a[1])) {
        Some(i) => Value::Int(i as i64),
        None => Value::Bool(false),
    })
}

fn delete(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut items = seq(it, "delete", &a[1])?;
    if let Some(i) = items.iter().position(|v| equal(v, &a[0])) {
        items.remove(i);
    }
    Ok(Value::seq_like(&a[1], items))
}

fn flatten(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    fn walk(v: &Value, out: &mut Vec<Value>, depth: usize) -> Result<(), Error> {
        if depth > 200 {
            return Err(err_limit("flatten: the sequences nest deeper than 200"));
        }
        match v.seq_items() {
            Some(items) if v.is_seq() => {
                for item in &items {
                    walk(item, out, depth + 1)?;
                    check_len("flatten", out.len())?;
                }
            }
            _ => out.push(v.clone()),
        }
        Ok(())
    }
    seq(it, "flatten", &a[0])?;
    let mut out = Vec::new();
    walk(&a[0], &mut out, 0)?;
    it.charge(out.len() / 4)?;
    Ok(Value::seq_like(&a[0], out))
}

fn distinct(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "distinct", &a[0])?;
    it.charge(items.len() * items.len() / 64)?;
    let mut out: Vec<Value> = Vec::new();
    for v in items {
        if !out.iter().any(|w| equal(w, &v)) {
            out.push(v);
        }
    }
    Ok(Value::seq_like(&a[0], out))
}

fn zip(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let lists: Vec<Vec<Value>> = a.iter().map(|s| seq(it, "zip", s)).collect::<Result<_, _>>()?;
    let n = lists.iter().map(|l| l.len()).min().unwrap_or(0);
    it.charge(n * lists.len() / 4)?;
    Ok(Value::list((0..n).map(|i| Value::vec(lists.iter().map(|l| l[i].clone()).collect())).collect()))
}

fn repeat(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let n = count_arg("repeat", &a[0])?;
    check_len("repeat", n)?;
    it.charge(n * 2)?;
    Ok(Value::list(vec![a[1].clone(); n]))
}

fn sum(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "sum", &a[0])?;
    let mut int_total: i64 = 0;
    let mut float_total: f64 = 0.0;
    let mut any_float = false;
    for v in &items {
        match v {
            Value::Int(i) => int_total = int_total.checked_add(*i).ok_or_else(|| err_value("sum: integer overflow"))?,
            Value::Float(f) => {
                any_float = true;
                float_total += f;
            }
            other => return Err(err_type(format!("sum adds numbers, got {}", other.describe()))),
        }
    }
    if !any_float {
        return Ok(Value::Int(int_total));
    }
    let total = float_total + int_total as f64;
    if !total.is_finite() {
        return Err(err_value("sum: the result is not a finite number"));
    }
    Ok(Value::Float(total))
}

/// Natural order: numbers by value, strings by text. Mixed kinds cannot be ordered.
fn natural_cmp(who: &str, x: &Value, y: &Value) -> Result<std::cmp::Ordering, Error> {
    match (x, y) {
        (Value::Int(a), Value::Int(b)) => Ok(a.cmp(b)),
        (Value::Int(_) | Value::Float(_), Value::Int(_) | Value::Float(_)) => Ok(x.as_f64().partial_cmp(&y.as_f64()).unwrap_or(std::cmp::Ordering::Equal)),
        (Value::Str(a), Value::Str(b)) => Ok(a.cmp(b)),
        (Value::Sym(a), Value::Sym(b)) | (Value::Key(a), Value::Key(b)) => Ok(a.name().cmp(&b.name())),
        _ => Err(err_type(format!("{who}: cannot order {} against {}", x.describe(), y.describe())).with_hint("give a test, (sort s less?), or a key function, (sort-by f s)")),
    }
}

fn sorted_by_keys(who: &str, keys: &[Value], items: Vec<Value>) -> Result<Vec<Value>, Error> {
    let mut failure: Option<Error> = None;
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&i, &j| match natural_cmp(who, &keys[i], &keys[j]) {
        Ok(o) => o,
        Err(e) => {
            failure.get_or_insert(e);
            std::cmp::Ordering::Equal
        }
    });
    match failure {
        Some(e) => Err(e),
        None => Ok(order.into_iter().map(|i| items[i].clone()).collect()),
    }
}

fn sort_natural(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "sort", &a[0])?;
    it.charge(items.len() * 2)?;
    let keys = items.clone();
    Ok(Value::seq_like(&a[0], sorted_by_keys("sort", &keys, items)?))
}

fn sort_keys(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let keys = seq(it, "sort-by", &a[0])?;
    let items = seq(it, "sort-by", &a[1])?;
    if keys.len() != items.len() {
        return Err(err_value("sort-by: internal mismatch between keys and elements"));
    }
    it.charge(items.len() * 2)?;
    Ok(Value::seq_like(&a[1], sorted_by_keys("sort-by", &keys, items)?))
}

fn qq_list(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut out: Vec<Value> = Vec::new();
    for piece in a {
        match piece.seq_items() {
            Some(items) => out.extend(items),
            None => return Err(err_type(format!(",@ splices a list or a vector, got {}", piece.describe()))),
        }
        check_len("quasiquote", out.len())?;
    }
    it.charge(out.len() / 8)?;
    Ok(Value::list(out))
}

fn qq_list_star(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (tail, pieces) = a.split_last().expect("arity checked");
    let mut out: Vec<Value> = Vec::new();
    for piece in pieces {
        match piece.seq_items() {
            Some(items) => out.extend(items),
            None => return Err(err_type(format!(",@ splices a list or a vector, got {}", piece.describe()))),
        }
        check_len("quasiquote", out.len())?;
    }
    it.charge(out.len() / 8)?;
    let tail = match tail {
        Value::Vec(v) => Value::list(v.0.clone()),
        other => other.clone(),
    };
    Ok(Value::list_with_tail(out, tail))
}

// ---------------------------------------------------------------------------------------------
// maps
// ---------------------------------------------------------------------------------------------

fn map_arg<'a>(who: &str, v: &'a Value) -> Result<&'a [(Rc<str>, Value)], Error> {
    match v {
        Value::Map(m) => Ok(&m.0),
        Value::Nil => Ok(&[]),
        other => Err(err_type(format!("{who} needs a map, got {}", other.describe()))),
    }
}

fn key_arg(who: &str, v: &Value) -> Result<Rc<str>, Error> {
    v.key_name().ok_or_else(|| err_type(format!("{who}: a map key is a keyword, a string or a symbol, got {}", v.describe())))
}

fn put(entries: &mut Vec<(Rc<str>, Value)>, key: Rc<str>, value: Value) {
    match entries.iter_mut().find(|(k, _)| *k == key) {
        Some(slot) => slot.1 = value,
        None => entries.push((key, value)),
    }
}

fn hash_map(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    if a.len() % 2 != 0 {
        return Err(err_value("hash-map: the last key has no value").with_hint("(hash-map key value key value ...)"));
    }
    let mut entries: Vec<(Rc<str>, Value)> = Vec::with_capacity(a.len() / 2);
    for kv in a.chunks(2) {
        put(&mut entries, key_arg("hash-map", &kv[0])?, kv[1].clone());
    }
    Ok(Value::map(entries))
}

fn get(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let default = || a.get(2).cloned().unwrap_or(Value::Nil);
    match &a[0] {
        Value::Map(m) => {
            it.charge(m.0.len() / 16)?;
            Ok(m.get(&key_arg("get", &a[1])?).cloned().unwrap_or_else(default))
        }
        Value::Nil => Ok(default()),
        s if s.is_seq() => {
            let i = int_arg("get", &a[1])?;
            Ok(elem_at(it, s, i)?.unwrap_or_else(default))
        }
        other => Err(err_type(format!("get reads a map (by key) or a sequence (by index), got {}", other.describe()))),
    }
}

fn assoc(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    if a.len() == 2 {
        // GOAL's (assoc key alist)
        if matches!(a[0], Value::Map(_)) {
            return Err(err_value("assoc: a key and a value are needed to change a map").with_hint("(assoc m key value) returns the changed map; (get m key) reads one"));
        }
        let entries = seq(it, "assoc", &a[1])?;
        for entry in entries {
            let key = match &entry {
                Value::Pair(p) => Some(p.car.clone()),
                Value::Vec(v) => v.0.first().cloned(),
                _ => None,
            };
            if key.is_some_and(|k| equal(&k, &a[0])) {
                return Ok(entry);
            }
        }
        return Ok(Value::Bool(false));
    }
    if a.len() % 2 == 0 {
        return Err(err_value("assoc: the last key has no value").with_hint("(assoc m key value key value ...)"));
    }
    match &a[0] {
        Value::Map(_) | Value::Nil => {
            let mut entries = map_arg("assoc", &a[0])?.to_vec();
            for kv in a[1..].chunks(2) {
                put(&mut entries, key_arg("assoc", &kv[0])?, kv[1].clone());
            }
            Ok(Value::map(entries))
        }
        s if s.is_seq() => {
            let mut items = seq(it, "assoc", s)?;
            for kv in a[1..].chunks(2) {
                let i = int_arg("assoc", &kv[0])?;
                if i < 0 || i as usize >= items.len() {
                    return Err(err_value(format!("assoc: index {i} is out of range: the sequence has {} elements", items.len())));
                }
                items[i as usize] = kv[1].clone();
            }
            Ok(Value::seq_like(s, items))
        }
        other => Err(err_type(format!("assoc changes a map (or a sequence by index), got {}", other.describe()))),
    }
}

fn dissoc(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    let mut entries = map_arg("dissoc", &a[0])?.to_vec();
    for k in &a[1..] {
        let key = key_arg("dissoc", k)?;
        entries.retain(|(name, _)| *name != key);
    }
    Ok(Value::map(entries))
}

fn merge(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    let mut entries: Vec<(Rc<str>, Value)> = Vec::new();
    for m in a {
        for (k, v) in map_arg("merge", m)? {
            put(&mut entries, k.clone(), v.clone());
        }
    }
    Ok(Value::map(entries))
}

fn get_in(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    let path = seq(it, "get-in", &a[1])?;
    let default = || a.get(2).cloned().unwrap_or(Value::Nil);
    let mut cur = a[0].clone();
    for step in &path {
        let next = match &cur {
            Value::Map(m) => m.get(&key_arg("get-in", step)?).cloned(),
            s if s.is_seq() => {
                let items = seq(it, "get-in", s)?;
                match step {
                    Value::Int(i) if *i >= 0 && (*i as usize) < items.len() => Some(items[*i as usize].clone()),
                    _ => None,
                }
            }
            _ => None,
        };
        match next {
            Some(v) => cur = v,
            None => return Ok(default()),
        }
    }
    Ok(cur)
}

fn assoc_in(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    fn go(it: &mut Interp, cur: &Value, path: &[Value], new: &Value) -> Result<Value, Error> {
        let Some((step, rest)) = path.split_first() else {
            return Ok(new.clone());
        };
        match cur {
            Value::Map(_) | Value::Nil => {
                let mut entries = map_arg("assoc-in", cur)?.to_vec();
                let key = key_arg("assoc-in", step)?;
                let inner = entries.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).unwrap_or(Value::Nil);
                put(&mut entries, key, go(it, &inner, rest, new)?);
                Ok(Value::map(entries))
            }
            s if s.is_seq() => {
                let mut items = seq(it, "assoc-in", s)?;
                let i = int_arg("assoc-in", step)?;
                if i < 0 || i as usize >= items.len() {
                    return Err(err_value(format!("assoc-in: index {i} is out of range: the sequence has {} elements", items.len())));
                }
                items[i as usize] = go(it, &items[i as usize].clone(), rest, new)?;
                Ok(Value::seq_like(s, items))
            }
            other => Err(err_type(format!("assoc-in: cannot go into {}", other.describe()))),
        }
    }
    let path = seq(it, "assoc-in", &a[1])?;
    go(it, &a[0], &path, &a[2])
}

fn keys(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    Ok(Value::list(map_arg("keys", &a[0])?.iter().map(|(k, _)| Value::Key(Symbol::new(k))).collect()))
}

fn vals(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    Ok(Value::list(map_arg("vals", &a[0])?.iter().map(|(_, v)| v.clone()).collect()))
}

fn entries(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    Ok(Value::list(map_arg("entries", &a[0])?.iter().map(|(k, v)| Value::vec(vec![Value::Key(Symbol::new(k)), v.clone()])).collect()))
}

fn has_key(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    let key = key_arg("has-key?", &a[1])?;
    Ok(Value::Bool(map_arg("has-key?", &a[0])?.iter().any(|(k, _)| *k == key)))
}

fn select_keys(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    charge_maps(it, a)?;
    let source = map_arg("select-keys", &a[0])?;
    let mut out: Vec<(Rc<str>, Value)> = Vec::new();
    for k in seq(it, "select-keys", &a[1])? {
        let key = key_arg("select-keys", &k)?;
        if let Some((_, v)) = source.iter().find(|(name, _)| *name == key) {
            put(&mut out, key, v.clone());
        }
    }
    Ok(Value::map(out))
}

// ---------------------------------------------------------------------------------------------
// strings
// ---------------------------------------------------------------------------------------------

fn string_append(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let mut out = String::new();
    for v in a {
        out.push_str(text("string-append", v)?);
        check_text("string-append", out.len())?;
    }
    it.charge(out.len() / 16)?;
    Ok(Value::string(out))
}

fn char_range(who: &str, s: &str, start: &Value, end: Option<&Value>) -> Result<(usize, usize), Error> {
    let len = s.chars().count();
    let start = int_arg(who, start)?;
    let end = match end {
        Some(e) => int_arg(who, e)?,
        None => len as i64,
    };
    if start < 0 || end < start || end as usize > len {
        return Err(err_value(format!("{who}: the range {start}..{end} does not fit a string of {len} characters")));
    }
    Ok((start as usize, end as usize))
}

fn substring(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let s = text("substring", &a[0])?;
    let (start, end) = char_range("substring", s, &a[1], a.get(2))?;
    Ok(Value::string(s.chars().skip(start).take(end - start).collect()))
}

fn string_ref(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let s = text("string-ref", &a[0])?;
    let i = int_arg("string-ref", &a[1])?;
    match usize::try_from(i).ok().and_then(|i| s.chars().nth(i)) {
        Some(c) => Ok(Value::Int(c as i64)),
        None => Err(err_value(format!("string-ref: index {i} is out of range: the string has {} characters", s.chars().count()))),
    }
}

fn string_replace(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (s, from, to) = (text("string-replace", &a[0])?, text("string-replace", &a[1])?, text("string-replace", &a[2])?);
    if from.is_empty() {
        return Err(err_value("string-replace: the text to replace must not be empty"));
    }
    let count = s.matches(&**from).count();
    check_text("string-replace", s.len() + count * to.len())?;
    it.charge(s.len() / 16)?;
    Ok(Value::string(s.replace(&**from, to)))
}

fn string_split(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (s, sep) = (text("string-split", &a[0])?, text("string-split", &a[1])?);
    let parts: Vec<Value> = if sep.is_empty() { s.chars().map(|c| Value::string(c.to_string())).collect() } else { s.split(&**sep).map(Value::str).collect() };
    check_len("string-split", parts.len())?;
    it.charge(parts.len())?;
    Ok(Value::list(parts))
}

fn string_join(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let items = seq(it, "string-join", &a[0])?;
    let sep: &str = match a.get(1) {
        Some(v) => text("string-join", v)?,
        None => "",
    };
    let mut out = String::new();
    for (i, v) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(sep);
        }
        out.push_str(&display_text(v));
        check_text("string-join", out.len())?;
    }
    it.charge(out.len() / 16)?;
    Ok(Value::string(out))
}

fn string_index(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (s, sub) = (text("string-index", &a[0])?, text("string-index", &a[1])?);
    Ok(match s.find(&**sub) {
        Some(byte) => Value::Int(s[..byte].chars().count() as i64),
        None => Value::Bool(false),
    })
}

fn string_to_number(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let s = text("string->number", &a[0])?;
    Ok(match crate::read::parse_number(s.trim()) {
        Some(Ok(v)) => v,
        _ => Value::Bool(false),
    })
}

fn did_you_mean(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let name = name_of("did-you-mean", &a[0])?;
    let mut names: Vec<Rc<str>> = Vec::new();
    for c in seq(it, "did-you-mean", &a[1])? {
        names.push(name_of("did-you-mean", &c)?);
    }
    let close = crate::value::closest(&name, names.iter().map(|n| &**n));
    Ok(Value::str(&crate::value::suggestion(&close)))
}
