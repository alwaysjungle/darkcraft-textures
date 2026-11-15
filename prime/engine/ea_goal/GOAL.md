# GOAL for World Planner: the reference

Written for an AI (or a person) sitting at the `goal` prompt. Part 1 is the language, exactly. Part 2 is the
bridge to the engine. Part 3 is the animation vocabulary. Part 4 is the listener program. Part 5 is the Lisp
inside the engine, and processes and states. Part 6 lists every place this GOAL differs from Naughty Dog's, and why.

The one-paragraph version: GOAL is a Lisp. You type a form, it runs, the running engine changes, and the value
comes back as data. Every engine method is already a function: `(rig.describe :rig "mannequin")`. Definitions
persist between runs. Loops and recursion cannot hang: they stop with a clear error.

---

## Part 1. The language

### 1.1 What you can write (the reader)

| Text | Value |
|---|---|
| `42` `-7` `+5` `#x1f` `#b1010` | integer (64-bit signed). Overflow is an error. |
| `1.0` `1.` `.5` `-0.25` `1e3` `2.5e-3` | float (64-bit). A number is a float when it has a `.` or an exponent. |
| `"text"` | string. Escapes: `\n` `\t` `\r` `\\` `\"` `\0` `\uXXXX` and GOAL's `\cXX` (two hex digits). Any other escape is an error. A raw line break inside a string is kept. |
| `#\a` | a character, which is just its integer code (97). Named: `#\\n` newline, `#\\s` space, `#\\t` tab. |
| `name` `hand.R` `set!` `*rig*` `1+` | symbol. Case matters. A symbol may hold any characters except whitespace and `( ) [ ] { } " ; ' `` ` `` `,`. |
| `:name` `:hand.R` | keyword. Evaluates to itself. Used for named arguments and for map keys. |
| `#t` `#f` | true and false. |
| `nil` | "nothing"; becomes JSON `null`. |
| `(a b c)` | list. `(a . b)` is a dotted pair. |
| `[a b c]` | vector. Each element is evaluated. Becomes a JSON array. |
| `{:k v "k2" v2}` | map. Keys must be keywords or strings, written literally; each value is evaluated. Becomes a JSON object. `:k` and `"k"` are the same key. A repeated key or an odd number of forms is an error. |
| `'x` | `(quote x)`: the form itself, not its value. |
| `` `x `` `,x` `,@x` | quasiquote, unquote, unquote-splicing (for building forms in macros; they also work in ordinary code and inside `[ ]` and `{ }`). |
| `; text` | comment to the end of the line. |
| `#\| text \|#` | block comment. It does not nest. An unclosed one is an error. |

`true`, `false` and `null` are also defined, as other names for `#t`, `#f` and `nil`.

Every error names the line and column where the form starts. A mistake inside a string (a bad escape) is
reported at the character itself.

### 1.2 How a form is evaluated

- Numbers, strings, keywords, `#t`, `#f`, `nil` and `()` evaluate to themselves.
- A symbol evaluates to the value of the variable with that name (local first, then global). An unknown name is
  an error that suggests the closest known names.
- `[ ]` and `{ }` build a new vector or map from their evaluated parts.
- A list `(head arg...)` is, in this order: a special form (1.4 to 1.9), a macro call, or a function call. A call
  whose head is a symbol with a dot in it that has no value, such as `(anim.pose ...)`, is an engine call (Part 2).
- Arguments are evaluated left to right.

### 1.3 True and false

Only `#f` and `nil` are false. **Everything else is true: `0`, `0.0`, `""`, the empty list `()` and the empty
vector `[]` are all true.** To test for an empty list use `(null? x)` or `(empty? x)`; to test a number use
`(zero? x)`.

### 1.4 Definitions

| Form | Meaning |
|---|---|
| `(define name value)` `(define name "doc" value)` | Makes or replaces a GLOBAL variable, wherever it is written. Returns the value. |
| `(defconstant NAME value)` | A global that cannot be changed with `set!` or `define` afterwards. |
| `(defun name (params...) "doc" body...)` | Defines a global function. The doc string is optional. Returns the function. The value of the last body form is the result. |
| `(lambda (params...) body...)` | A function value. It is a closure: it can read and `set!` the local variables around it. |
| `(defmacro name (params...) "doc" body...)` | Defines a macro: a function that receives its argument FORMS unevaluated and returns a new form, which is then evaluated in its place. |

Parameter lists, for `defun`, `lambda` and `defmacro` alike:

| Written | Meaning |
|---|---|
| `x` | required argument |
| `(x type)` | required and checked. Types: `int float number string symbol keyword boolean list vector seq map function object`. `float` accepts an integer and turns it into a float; `int` accepts a whole float such as `22.0` and turns it into `22`; `number` and `object` change nothing; `seq` is a list or a vector. A wrong type is an error that names the function and the argument. |
| `&optional y` `&optional (y default)` | optional positional arguments. Without a default the value is `nil`. |
| `&key k` `&key (k default)` | named arguments, passed as `:k value` after the positional ones, in any order. Every name after `&key` is a key until the next `&` marker (writing `&key` again before each one, as in GOAL, also works). |
| `&rest r` | all remaining positional arguments as a list |
| `&keys m` | all named arguments that are not listed after `&key`, as a map |

Rules: too few or too many arguments is an error that shows the function's parameter list. A named argument the
function does not list is an error that shows the names it accepts and the closest one (unless the function has
`&keys`). Default forms are evaluated at call time, left to right, and may use earlier parameters. A function
without `&key` and `&keys` treats keywords as ordinary positional values.

Protected names: the special forms, the built-in functions and the words defined by the system (everything
listed in this file) cannot be redefined or `set!` by accident. Trying gives an error. `(unprotect! 'name)` lifts
the protection for one name if you truly mean to replace it.

A variable cannot be given the name of a special form. A local variable (a `let` name, a parameter, a loop
variable) cannot be given the name of one of the system's macros either (`case`, `push!`, `target`, ...): it
would hide the macro for the rest of its scope. A local with the name of one of YOUR macros does hide that
macro inside its scope, and `define` may replace a macro of your own with a variable.

### 1.5 Variables

| Form | Meaning |
|---|---|
| `(let ((a 1) (b 2)) body...)` | Local variables. All the value forms are evaluated first, then all names are bound: `b`'s form cannot see `a`. A name alone, `(let (a) ...)`, starts as `nil`. |
| `(let* ((a 1) (b (+ a 1))) body...)` | The same, one after another: each form sees the names before it. |
| `(set! name value)` | Changes an existing variable (local or global). Setting a name that does not exist is an error. Returns the value. |
| `(set! (-> name key...) value)` | Changes one place inside the map or vector held by a variable (1.8). |
| `(+! place n...)` `(-! place n)` `(*! place n)` `(/! place n)` | `(set! place (+ place n...))` and so on. |
| `(1+! place)` `(1-! place)` | add or subtract one in place. |
| `(seek! place target step)` | `(set! place (seek place target step))`. |
| `(push! place x)` | append `x` to the end of the vector or list held by the place. One step on a vector. A list is copied each time, so collect into a vector, or use `cons!` and `reverse` at the end. |
| `(cons! place x)` | put `x` on the front of the list held by the place. |

A place is a variable name or a `(-> name key...)` form.

Maps, vectors, lists and strings are VALUES: nothing you do to one variable's map changes another variable that
was given the same map. `set!` on a `->` place gives the variable an updated copy.

### 1.6 Control

| Form | Meaning |
|---|---|
| `(if test then)` `(if test then else)` | One form each. More than three parts is an error. Without an else, a false test gives `#f`. |
| `(cond (test body...)... (else body...))` | First true test wins; value of its last body form (a clause with no body gives the test's value). `else` must be last. No match gives `#f`. |
| `(case x ((k1 k2) body...) ((k3) body...) (else body...))` | `x` is evaluated once and compared with `=` to each key. KEYS ARE EVALUATED, so write symbols quoted: `(('idle 'walk) ...)`. A single key may be written without its list: `("idle" ...)`, `('idle ...)`. No match gives `#f`. |
| `(when test body...)` `(unless test body...)` | Body runs when the test is true (false). Value of the last form, else `#f`. |
| `(and a b...)` `(or a b...)` | Left to right, stop early. `and` gives the first false value or the last value; `or` gives the first true value or the last value. `(and)` is `#t`, `(or)` is `#f`. |
| `(not x)` | `#t` when x is false, else `#f`. A function. |
| `(begin form...)` | In order; value of the last form. `(begin)` is `nil`. |
| `(while test body...)` | Test first. Value `#f`. |
| `(until test body...)` | BODY FIRST, then the test: the body always runs at least once, and repeats while the test is false. Value `#f`. |
| `(loop body...)` | Forever. Leave it with `break`, `return` or, in a process, `go` (5.2). |
| `(dotimes (i n) body...)` `(dotimes (i n result) body...)` | `i` from 0 to n-1. `n` is evaluated once. Value: the result form, else `#f`. |
| `(countdown (i n) body...)` | `i` from n-1 down to 0. |
| `(dolist (x seq) body...)` `(dolist (x seq result) body...)` | Each element of a list or vector. |
| `(break)` `(break value)` `(continue)` | Leave the nearest loop (it then has that value, else `#f`); skip to the next pass. |
| `(block name body...)` `(return-from name value)` | A named exit. `(return-from name)` returns `nil`. |
| `(return value)` `(return)` | Leave the current function with that value. |

Every loop is covered by the step budget (1.14): an endless loop ends with an error, it never hangs.

The parts of a `begin` written at the top level are top-level forms themselves: each is checked and run in
turn, with its own step budget (so a macro defined by one part is known to the next).

### 1.7 Numbers

- Integers and floats are different kinds and stay what you wrote: `(+ 1 2)` is `3`, `(+ 1 2.0)` is `3.0`,
  `(* 2 0.5)` is `1.0`. Integer overflow is an error.
- `(/ a b)`: exact when it can be, `(/ 6 3)` is `2`; otherwise a float, `(/ 7 2)` is `3.5`. Dividing by zero is
  an error. `(quotient 7 2)` is `3` (whole part), `(mod -7 3)` is `2` (sign of the divisor), `(rem -7 3)` is `-1`.
- `(+)` is `0`, `(*)` is `1`, `(- x)` negates, `(/ x)` is the reciprocal.
- `(= a b...)` is true when the values are the same: numbers by value (`(= 1 1.0)` is `#t`), strings by text,
  lists, vectors and maps by content (a list and a vector with the same elements are equal; map key order does
  not matter). `eq?` and `equal?` are the same function. `(!= a b)` is its opposite.
- `(< a b...)` `(> ...)` `(<= ...)` `(>= ...)`: numbers only, any count, read as a chain.
- `(min a...)` `(max a...)` `(abs x)` keep the kind of their arguments. `(clamp x lo hi)`; `minmax` is the same.
- `(floor x)` `(ceil x)` `(round x)` `(trunc x)` give an INTEGER. `round` rounds halves away from zero.
- `(the int x)` cuts a float to an integer (toward zero). `(the float x)` turns an integer into a float.
- `(1+ x)` `(1- x)` are plain functions: they return a value and change nothing.
- `(sqrt x)` `(pow x y)` `(exp x)` `(log x)` `(sin x)` `(cos x)` `(tan x)` `(asin x)` `(acos x)` `(atan y)`
  `(atan y x)` work in radians and give floats. `(deg->rad d)` `(rad->deg r)`. `PI` is defined.
  A result that is not a finite number (square root of a negative, overflow) is an error.
- `(seek x target step)`: move `x` toward `target` by at most `step`; never overshoots. Order: CURRENT, TARGET,
  STEP.
- `(lerp a b t)` is `a + t*(b-a)`, not clamped. `(lerp-clamp a b t)` holds `t` in 0..1.
  `(lerp-scale out-lo out-hi x in-lo in-hi)` maps `x` from the IN range to the OUT range, clamped.
- Tests: `zero? nonzero? positive? negative? even? odd? number? integer? float?` (`int?` is `integer?`).
- `fmin fmax fabs` are accepted as other names for `min max abs`.

### 1.8 Lists, vectors, maps, strings

A SEQUENCE is a list or a vector. Every sequence function takes either; where it returns a sequence it returns
the kind it was given (for several inputs, the kind of the first).

| Function | Result |
|---|---|
| `(list a b...)` `(vector a b...)` `(vec seq)` `(list->vector l)` `(vector->list v)` | build or convert |
| `(cons a seq)` | a LIST with `a` in front. `(cons a b)` with `b` not a sequence is a dotted pair. |
| `(car s)` `(first s)` `(cdr s)` `(rest s)` `(cadr s)` `(second s)` `(caddr s)` `(third s)` `(cddr s)` | `car` of an empty sequence is an error; `cdr` of an empty sequence is empty. `car` and `cdr` also take a dotted pair apart: `(car '(a . 1))` is `a`. |
| `(last s)` | the last ELEMENT (an error when empty) |
| `(nth s i)` `(nth i s)` `(ref s i)` | element `i`, counting from 0. Either argument order works. Out of range is an error that says the length. |
| `(length x)` | elements of a sequence, entries of a map, characters of a string |
| `(empty? x)` `(null? x)` | `empty?` is `#t` for `()`, `[]`, `{}`, `""` and `nil`. `null?` is `#t` for `()`, `[]` and `nil` only. `nil` and `()` are different values: `(= nil '())` is `#f`. |
| `(append s1 s2...)` `(reverse s)` `(take s n)` `(drop s n)` `(slice s start)` `(slice s start end)` | new sequences |
| `(range n)` `(range a b)` `(range a b step)` | a list of numbers from `a` (default 0) up to but not including `b` |
| `(member x s)` | the rest of `s` starting at the first `x`, or `#f` |
| `(member? x s)` `(index-of s x)` | `#t`/`#f`; the position or `#f` |
| `(delete x s)` | `s` without the first `x` |
| `(map f s...)` `(filter f s)` `(remove f s)` `(for-each f s...)` | `map` over several sequences stops at the shortest |
| `(reduce f init s)` `(reduce f s)` | fold from the left |
| `(find f s)` `(any? f s)` `(every? f s)` `(count f s)` | first element that satisfies `f` (or `#f`); tests; how many satisfy |
| `(sort s)` `(sort s less?)` `(sort-by f s)` | stable; numbers or strings by default |
| `(apply f a b... seq)` | call `f` with the last argument spread out |
| `(flatten s)` `(distinct s)` `(zip s1 s2)` `(repeat n x)` `(sum s)` | helpers |
| `(assoc key alist)` | GOAL's: the entry `(key . value)` of a list of pairs, or `#f` |

Maps:

| Function | Result |
|---|---|
| `{:a 1}` `(hash-map :a 1 ...)` | build. `hash-map` evaluates its keys. |
| `(get m k)` `(get m k default)` | the value, or the default (else `nil`) when the key is absent. Also indexes a sequence. |
| `(-> m a b 0 c)` | walk inward, one step per word (below). A missing key is an ERROR that lists the keys there. |
| `(assoc m k v...)` `(dissoc m k...)` `(merge m1 m2...)` | new maps; later values win. Entry order is kept. |
| `(get-in m [k1 k2])` `(get-in m [k1 k2] default)` `(assoc-in m [k1 k2] v)` | by path |
| `(update m k f arg...)` `(update-in m [k1 k2] f arg...)` | replace the value by `(f old arg...)` |
| `(keys m)` `(vals m)` `(entries m)` | lists; keys as keywords; entries as `[key value]` vectors |
| `(has-key? m k)` `(select-keys m [k...])` `(map? x)` | |

`->` in detail: `(-> base step...)`. For each step, when the value so far is a MAP the step is a key: a bare
symbol, a keyword or a string names the key directly (the symbol is not evaluated), and any other form is
evaluated to get the key. When the value so far is a list or vector the step is evaluated and must be an
integer index (so a variable works: `(-> joints i pos)`). A step on anything else is an error. `(-> x)` is `x`.
It is not Clojure's threading arrow.

Strings (immutable; positions count characters from 0):

| Function | Result |
|---|---|
| `(str a b...)` | everything joined as text: strings without quotes, other values as printed |
| `(string-append s...)` | strings only |
| `(string-length s)` `(substring s start)` `(substring s start end)` `(string-ref s i)` | |
| `(string-upcase s)` `(string-downcase s)` `(string-trim s)` `(string-replace s from to)` | |
| `(string-split s sep)` `(string-join seq sep)` | |
| `(string-contains? s sub)` `(string-starts-with? s p)` `(string-ends-with? s p)` `(string-index s sub)` | the index is `#f` when absent |
| `(string=? a b)` `(string<? a b)` | |
| `(string->number s)` | the number, or `#f` when the text is not one |
| `(number->string n)` `(string->symbol s)` `(symbol->string s)` `(string->keyword s)` `(keyword->string k)` | |
| `(format #f "..." arg...)` | builds a string (1.11) |

Type tests: `number? integer? float? string? symbol? keyword? boolean? nil? list? pair? vector? seq? map?
function? macro?`. `(type-of x)` gives one of the symbols `int float string symbol keyword boolean nil list
vector map function macro`. (A process and a state are maps.)

### 1.9 Macros

```lisp
(defmacro swap! (a b)
  (with-gensyms (tmp)
    `(let ((,tmp ,a)) (set! ,a ,b) (set! ,b ,tmp))))
```

- A macro's body runs when the call is expanded, with the argument forms as data. It returns the form to run.
- Macros are not hygienic: a name the macro introduces can clash with the caller's. `(gensym)` makes a fresh
  symbol; `(with-gensyms (a b) body...)` binds `a` and `b` to fresh symbols.
- `(macroexpand-1 'form)` expands once; `(macroexpand 'form)` repeats until the head is not a macro;
  `(macroexpand-all 'form)` expands everywhere inside.
- Redefining a macro takes effect everywhere at once, also inside functions that were defined earlier.
- `(eval form)` evaluates a form (data) in the global scope.

### 1.10 Errors

| Form | Meaning |
|---|---|
| `(error "text ~A" arg...)` | stop with an error; the text is built as by `format` |
| `(raise {:message "..." :hint "..." ...})` | stop with an error made from a map; other keys travel along |
| `(assert test)` `(assert test "text ~A" arg...)` | error when the test is false |
| `(try body... (catch e handler...))` | run the body; if it fails, run the handler with `e` bound to the error as a map |
| `(try body... (finally cleanup...))` | the cleanup always runs; `catch` and `finally` may both appear, `finally` last |

An error map holds `:kind`, `:message`, and when known `:hint`, `:line`, `:col`, `:file`. Kinds: `read` `syntax`
`unbound` `type` `arity` `value` `user` `limit` `internal`, and for failed engine calls `engine` (plus `:code`
and `:method`), `no-server` `gone` `timeout` `bad-reply` `io` `unsupported`. `limit` errors (1.14) cannot be
caught.

- A malformed form (an `if` with four parts, a `break` outside a loop, a name that is a special form) is
  found when the top-level form it sits in is checked, before any of that form runs. A `try` in the same
  form therefore cannot catch it. `(eval form)` checks its form when it runs, so that error can be caught.
- A `limit` error ends the form at once: no `catch` and no `finally` runs after it.
- Inside a process (5.2), `(go ...)` and `(deactivate)` leave the handler they are called in for good: no
  `catch` sees them, but every `finally` on the way out runs.
- A `return`, a `break` or an error inside a `finally` replaces whatever was under way, an error included.
  The one exception: a `go` or a `deactivate` that was under way carries on whatever its `finally` parts do
  (5.2).

### 1.11 Printing and `format`

- `(print x...)` writes the values separated by spaces, then a line break. Strings are written without quotes.
- `(format #t "text" arg...)` writes; `(format #f "text" arg...)` returns the string instead. Both return `nil`
  or the string.
- Directives, as in GOAL: `~A` any value as the printer shows it, **strings WITH their quotes**; `~S` the same
  but **strings without quotes** (this is the opposite of Common Lisp); `~D` integer; `~F` float, 12 wide with 4
  decimals; `~f` float with options `~width,'pad,precisionf`, so two decimals is `~,,2f`; `~X` hex; `~B` binary;
  `~C` a character from its code; `~T` tab; `~%` line break; `~~` a tilde. `~8D` and `~8,'0D` pad to a width (4096 at most). `~F` and `~f` round halves away from zero, as `round`
  does.
  Too few or too many arguments is an error.
- How values print: `42` `1.5` `"text"` `sym` `:key` `#t` `#f` `nil` `(1 2 3)` `(a . b)` `()` `[1 2 3]`
  `{:a 1 :b "x"}` `#<function name>` `#<macro name>`. A float always shows a `.` or an exponent. A symbol or
  keyword whose name holds a space or a bracket (one made from a string) prints as its bare name and cannot
  be read back.

### 1.12 Help from inside

`(help)` lists the topics; `(help 'name)` or `(doc 'name)` shows a word's parameters and doc string;
`(apropos "text")` lists the words whose name contains the text; `(signature f)` gives the parameter list.

### 1.13 JSON

`(json x)` gives the JSON text of a value; `(json-pretty x)` the indented form; `(parse-json "text")` reads it
back. `nil` is `null`; lists and vectors are arrays; maps are objects; symbols and keywords become strings (a
keyword without its colon). A function, a dotted pair or a non-finite number cannot be turned into JSON.

### 1.14 Limits (part of the design)

- Step budget: every evaluation step is counted. Past the budget the form stops with
  `step budget exceeded after N steps` and the line it was on. Default 20 million steps.
- Depth: nested calls are counted. Past the limit: `recursion deeper than N calls`. Default 4000.
- One string may hold 16 MB, one list or vector 1 million elements, printed output 1 MB.
- Text may nest 200 brackets deep, and so may the forms a macro expands into: a macro that expands into
  itself ends with a `limit` error.
- A built-in function counts steps in proportion to the work it does, so a single call on a very long list
  cannot stall either. What is cheap stays cheap: `car`, `cdr`, `cons`, `length`, reading or setting one
  place of a vector, and `push!` on a vector each take one step whatever the size.
- A `limit` error cannot be caught and runs no `finally` (1.10). The world is intact afterwards: the next
  form runs normally, and a `defclip` or `defmove` that was being built when the error came is closed, so
  nothing typed next is written into it.
- A form that evaluates a file (`load`, Part 4) passes its budget on: the file's forms are counted against
  it, so loading inside a loop still ends. Files may load files 16 deep.
- The Lisp cannot open files, start programs or use the network. The engine bridge is the only way out.
  (The `goal` program adds the few words that touch files: `load`, the session file, and the rig-file words
  of 3.6.)

---

## Part 2. The bridge to the engine

The engine has a JSON-RPC port (`worldplanner --serve`, 127.0.0.1, port 47800 unless told otherwise). Every
method on that port is already a Lisp function. Nothing is wrapped by hand, so a method the engine gains
tomorrow can be called today.

### 2.1 Calling a method

```lisp
(engine.ping)
(rig.describe :rig "mannequin")
(anim.pose :rig "mannequin" :targets {:hand.R {:pos [0.35 1.7 -0.2] :space "body"}} :png "scripts/out/pose.png")
(animator.solve :move "gs_overhead_smash")
```

**Rule: a call whose head is a symbol with a dot in it, and no value of its own, is an engine call.** The
method name is the symbol, exactly as written.

| You write | The engine receives |
|---|---|
| `:key value` pairs | the params object `{"key": value, ...}`, in the order written |
| a map as the first argument, `(anim.check clip :rig "x")` | that map is the params object; the named arguments after it are added and win |
| `nil` as a named argument's value | nothing: the parameter is left out, so the engine uses its default |
| a map `{:a 1}`, a vector or list `[1 2]` | an object, an array |
| a keyword or a symbol as a value | a string: `:walk` and `'walk` both arrive as `"walk"` |
| `#t` `#f` | `true` `false` |
| a float with no fraction, `22.0`, anywhere inside | the integer `22`. The engine reads counts as integers and silently ignores `22.0`, so the bridge never sends one. `0.5` stays `0.5` |
| a `nil` inside a vector or map | `null` |

- Engine calls take named arguments only. `(rig.describe "mannequin")` is an error that shows the right shape.
- A name without a value, a name given twice, or a value with no JSON form (a function) is an error; nothing
  is sent.
- `(engine "method.name" {...} :key value ...)` is the same call with the method name as data, for when the
  name is computed: `(engine (str "anim." what) :clip "walk")`.
- A dotted name that HAS a value is an ordinary function: `(defun my.helper (x) ...)` is yours.
- A few engine methods have no dot in their name (`capture`). Call those through `engine`:
  `(engine "capture" :path "scripts/out/shot.png" :w 960 :h 540)`.
- The reply cap: the engine refuses to send a reply longer than 4096 bytes unless the request carries
  `"limit": N` (up to 65536). The bridge adds `:limit 65536` to every call for you. Give your own `:limit` to
  change it. The one exception is `scene.digest`, where `limit` means something else and nothing is added.

### 2.2 What comes back

The engine's `result`, as Lisp data: an object is a map, an array is a vector, `null` is `nil`, an integer
stays an exact integer, a number with a fraction is a float.

```lisp
(define r (rig.describe :rig "mannequin"))
(-> r leg_m)                 ; 0.93
(-> r roles hand.R rest)     ; [-0.7 1.42 0.0]
(keys (-> r roles))          ; (:pelvis :spine :chest ...)
(-> r contacts 0)            ; "foot.L"
```

### 2.3 When a call fails

An engine error is a Lisp error of kind `engine`. Its message, its code and its hint are the engine's own,
unchanged. The error map (1.10) also has `:method`.

```lisp
(try (anim.check :clip "nope")
  (catch e (list (-> e kind) (-> e code) (-> e message))))
; ("engine" -32602 "...nope.beats.json: The system cannot find the file specified. (os error 2)")
```

| Kind | Meaning | What to do |
|---|---|---|
| `engine` | the engine answered with an error. `:code` is its JSON-RPC code | read the message and the hint; they say what to change |
| `engine`, code `-32001` | the reply was larger than the cap. **The method DID run** (a file it writes has been written); only the reply was withheld | ask for less, do not simply run it again |
| `no-server` | nothing is listening on the port | start the engine with `--serve`, or check `--port` |
| `gone` | the connection ended before the reply (the engine quit or crashed) | look at the engine |
| `timeout` | no reply in time; the call may still be running | wait, then ask `(engine.status)` |
| `bad-reply`, `io` | the reply was not JSON-RPC, or a socket error | |
| `unsupported` | this host cannot run that method (no engine connected, or a live-only method on the headless host) | |

Fix hints for animation QUALITY are not errors. They arrive inside a successful reply (`:hints`, `:fails`).

### 2.4 What the engine offers

The engine's own manual is `docs/AGENT_API.md`; `(engine.ping)` and `(engine.status)` always answer. The two
animation families, which Part 3 wraps in friendlier words:

- Animation Kit: `rig.map` `rig.load` `rig.describe` `anim.pose` `anim.clip.save` `anim.check` `anim.sheet`
  `anim.play`. `rig.map` REWRITES a rig file; do not call it in passing.
- Physics animator: `animator.solve` `animator.check` `animator.preview` `animator.describe` `animator.norms`
  `animator.verb` `animator.moveset` `animator.tune` `animator.review`.

---

## Part 3. The animation vocabulary

**Animations are made as clips.** The engine has two animation systems, and this project leads with the
Animation Kit: `defclip` is the word to reach for, for every kind of animation, attacks included (3.5 has
one). For a new action in a style (an attack, a dodge, a hit reaction, a gesture), start with
`defaction` (3.7): it builds the clip out of phases, and one line makes a whole one. A clip plays in the engine window, is live while it plays, and its check comes back with fix hints.
The physics animator, `defmove`, is the second tool: use it when you want the solver to find the body motion
of a weapon strike from where the weapon tip must be. Its result is a picture sheet and an mp4, not a
character in the engine window.

| | `defclip` (the lead) | `defmove` (the second tool) |
|---|---|---|
| Engine side | the Animation Kit (`anim.*`) | the physics animator (`animator.*`) |
| You describe | key poses ("beats") at frame numbers; targets for body parts | a weapon move: beats with a LENGTH in frames, and where the weapon tip must be at the end of each |
| Use it for | everything, by default: idles, walks, gestures, sits, jumps, hits and combos | a weapon strike whose body motion the solver should build |
| Result plays in the engine | yes, `(play clip)` | as an mp4 and a picture sheet, `(sheet move)` |

Every word here CHECKS what you give it (names, kinds of value, ranges) when the form is evaluated, and
fails with the fix in the hint. That matters because the engine itself accepts most mistakes in silence: a
misspelt key is ignored, a role the rig lacks is skipped, `22.0` where it wants `22` becomes its default. The
vocabulary also emits exactly the keys you wrote: no defaults are filled in, nothing is ever `null`.

Three rules hold for every word:

1. An option name may be written with `-` or `_`: `:root-motion` is `:root_motion`.
2. `nil` as an option's value means "leave it out".
3. A name (a role, an ease, a feel, a pose, a kind) may be written as a string, a keyword or a quoted symbol:
   `"overshoot"`, `:overshoot`, `'overshoot`.

### 3.1 The engine's ground rules (know these before animating)

- Axes: **+X is the character's LEFT, +Y is up, +Z is forward.** The floor is y = 0.
- Lengths are in the clip's `:units`: `"m"` (metres, the default) or `"leg"` (the rig's hip height, so one clip
  fits short and tall characters). Angles are degrees.
- A beat's `t` is a FRAME NUMBER counted from the start of the clip, at the clip's fps (30 unless told). The
  first beat is at 0; later beats come in rising order.
- Values CARRY: what a role was told at one beat stays until it is told otherwise. To bring a value back to
  zero, say zero. Two things do NOT carry: `:space` and `:reach` belong to the `:pos` or `:dir` written next to
  them, so restate them with every `:dir`.
- A new `:pos` or `:dir` lets go of a plant unless the same target says `:plant #t`.
- A beat with a `:pose` first clears every role except `root` (the body's travel stays), loads the pose,
  then applies its own targets. What a role carries after that is whatever the pose FILE gave it.
- A pose is itself a set of targets: the hanging arms of `idle` are two `hand` targets, its feet two planted
  `foot` targets. So `(free hand.R)` does NOT put the arm back into the pose. It takes the target away: the
  hand drops out of the pose to the rig's rest position, and the arm cuts on that beat. To bring a limb back
  to a pose, use a pose beat: `(after 16 "down" :pose "idle")`. `free` is for a limb that a later beat places
  again, and for `pelvis`, `chest` and `head`, which ease back to zero.
- The check wants every bone to move, half a degree at least. A standing gesture that moves one arm fails it
  on the hips and legs (`still pelvis thigh.L ...`), and a breathe layer does not reach them. Shift the
  weight on the main beat, `(target pelvis :offset [0.035 0 0] :drop 0.03 :lean -2)`; a pose beat later takes
  it back. 3.5 shows both rules at work in its first example.
- A role is keyed only at the beats that name it (plus beat 0 and pose beats). Between its keys it moves on
  its own clock; a beat that does not mention a role does not stop it. `(pin role)` keys it where it is.
- In a loop, the clip repeats after `:length` frames. A beat at exactly `t = length` only closes the cycle;
  the engine throws away what it holds.

### 3.2 `defclip`

```text
(defclip name "about"                       ; the about text is optional
  (:option value ...)                       ; the option list is optional
  (beat 0 ...)
  (after 20 ...)
  (layer breathe :amount 0.5))
```

It defines the global `name` as a CLIP VALUE, the map `{:name "name" :beats {...the engine's clip object...}}`,
and returns a small summary: `{:defined "name" :kind "clip" :rig "mannequin" :beats 3 :notes [...]}`.
`(-> name beats)` is the object the engine receives; `(json-pretty (-> name beats))` shows it.

The name becomes a file name when the clip is saved, so it may hold only letters, digits, `_` and `-`. It is
also a Lisp variable, so it cannot be a word of GOAL itself: `(defclip stop ...)`, `(defclip hold ...)` or
`(defmove lunge ...)` is refused at once, with the fix (another name, such as `my_lunge`). And the engine has
six clips of its own in `assets/anims` (`idle jump punch_combo sit_stand walk wave`): `save` and `play` will not
replace a file this session did not write, so give your own clips their own names (`my_wave`).

Clip options:

| Option | Value | Meaning |
|---|---|---|
| `:rig` | a rig name | which character. Default: the setting `*rig*` ("mannequin") |
| `:fps` | 1 to 240 | frames a second. Default 30 |
| `:loop` | `#t` `#f` | a cycle. Give `:length` too |
| `:length` | frames | where a loop closes, or how long a non-loop clip is |
| `:units` | `"m"` or `"leg"` | what lengths mean |
| `:feel` | a feel name, or `{:preset "natural" :lift 0.09 ...}` | the style of motion: `natural heavy snap floaty bouncy stiff drunk`. Keys of the map form: `preset ease lead lag overshoot anticipation arc lift roll spring stiffness damping drift` |
| `:balance` | `"static"` `"dynamic"` `"off"` | static: the solver keeps the centre of mass over the planted feet. dynamic: only checked (walks). |
| `:secondary` | `"auto"` `"on"` `"off"` `#t` `#f` | automatic follow-through on the head and hands. `#f` and `"off"` turn it off |
| `:root-motion` | `[x y z]` | travel per loop cycle. Only with `:loop #t`: the engine ignores it in any other clip, so there it is an error |
| `:marks` | `{:door [x y z] ...}` | named world points, used as the space `"target:door"`. Also `(mark door [x y z])` in the body |
| `:set` | `[{:box [x y z] :size [x y z]} ...]` | boxes drawn on the pictures (a chair, a step) |
| `:layers` | `[{:kind "breathe" :amount 0.5} ...]` | the data form of `layer` |

The words inside a clip:

| Word | Meaning |
|---|---|
| `(beat t "name" :option value ... target-forms...)` | a key pose landing on frame `t`. The name is optional (a string, or a form that gives one). |
| `(after n "name" :option value ... target-forms...)` | the same, `n` frames after the beat before it |
| `(target role :option value ...)` | what one body part does at this beat (table below) |
| `(planted role...)` | these stay locked where they are until this beat |
| `(free role...)` | take these roles' targets away. A limb then leaves the pose too, because a pose is itself a set of targets: it goes to the rig's rest position. To bring a limb BACK to a pose, use a pose beat |
| `(pin role...)` | key these here with the values they carry, changing nothing |
| `(layer breathe :amount 0.5 :rate 16)` | breathing over the whole clip |
| `(layer look_at :target "camera" :weight 0.35)` | the head follows a point when no beat tells it where to look. The target is a space name, or a point `[x y z]` with `:space` saying what the point is measured from (`:space` with any other target is an error: it would do nothing) |
| `(mark name [x y z])` | a named world point for `"target:name"` |

Beat options: `:pose "idle"` (a pose file in assets/anims/poses), `:ease` (how the motion ARRIVES at this
beat: `linear in out inout sine snap anticipate overshoot settle step`), `:hold frames` (stay on this beat's
pose that long before leaving; it does not move later beats), `:events ["step"]`, `:off-balance #t` (no balance
solve around this beat), `:balance`, `:feel`, and `:targets {...}` (the data form of the target words). In a
beat's `:feel` the keys `spring`, `stiffness` and `damping` are an error: the springs are set up once, from
the clip's own `:feel`.

Target options. A role is written as a bare word, `hand.R`, and is taken as written (it is not a variable):

| Option | Value | Acts on | Meaning |
|---|---|---|---|
| `:pos` | `[x y z]` in units | limbs (`hand.*`, `foot.*`); `root`; other bones | where it goes. For a foot it is the sole: y = 0 is the floor |
| `:dir` with `:reach` | direction, and a fraction of the limb's length | the same | aim a limb: `:dir [0 -1 0.3] :reach 0.9 :space "rig:upperarm.R"` swings the arm from the shoulder. Reach 1 is a straight limb. `:reach` is the length of a `:dir`: without one in the same target it is an error |
| `:space` | `"body"` (default) `"world"` `"camera"` `"ahead"` `"rig:<role>"` `"bone:<role>"` `"socket:<name>"` `"target:<mark>"` | with `:pos`, `:dir`, a `[x y z]` `:look`, written in the SAME target | what the vector is measured from. Alone it is an error; so is `:space` on `root`, whose `:pos` is always in the world |
| `:plant` | `#t` `#f` | limbs, `pelvis` | lock it to its world spot (a foot on the floor, a hand on a table) |
| `:rot` | `[bend twist lean]` degrees | hands (not a contact of the rig, such as a foot) | how the hand is turned |
| `:pole` | a direction | limbs | where the elbow or knee points |
| `:bend` `:twist` `:lean` | degrees | `pelvis`, `chest`, `head` (`:twist` also on `root`: the facing) | forward bend, turn to the left, lean to the left |
| `:drop` | units | `pelvis` | lower the hips |
| `:offset` | `[x y z]` in units | `pelvis` | move the hips from rest |
| `:offset-deg` | `[x y z]` degrees | any bone | extra turn on that bone itself |
| `:look` with `:weight` | a space name, `[x y z]`, or `"off"` | `head` | look at a point |
| `:ease` | an ease name | any | ease for this role alone; it stays on the role afterwards |
| `:curl` `:spread` | numbers | `hand.L`, `hand.R` | fingers (only on a rig with finger bones) |

The roles are the connected rig's own: `(roles)` lists them, `(rig)` tells everything about them. On the
mannequin: `pelvis spine chest head upperarm.L/R forearm.L/R hand.L/R thigh.L/R shin.L/R foot.L/R`, plus
`root`. With an engine connected a misspelt role is an error that names the closest ones; with no engine
connected roles are not checked and the summary says so.

An option that the engine would accept and then ignore is an error, with the fix in its hint: `:bend` on a
hand, `:pos` or `:dir` on the pelvis or chest, `:look` on a foot, `:rot` on a foot, `:pole` or `:plant` on
anything but a limb (`:plant` also on the pelvis), `:curl` on a rig that has no finger bones, a `:reach` with
no `:dir`, a `:space` with nothing beside it to measure. `(set! *strict* #f)` turns these checks off.

The body of a clip is ordinary Lisp. Loops, variables and your own functions work, because every word acts on
"the clip being defined" at the moment it runs. When the role is in a variable use `target*`, which evaluates
all its arguments:

```lisp
(defun swing (side z)
  (target* (str "hand." side) :dir [0 -1 z] :reach 0.9 :space (str "rig:upperarm." side)))

(defclip arms (:units "leg")
  (beat 0 :pose "idle")
  (dotimes (i 4)
    (after 8 (str "swing" i)
      (swing "L" (if (even? i) 0.3 -0.3))
      (swing "R" (if (even? i) -0.3 0.3)))))
```

Notes. A definition can succeed and still warn. `:notes` in the summary lists the places where carrying
surprises people:

- a new position that lets go of a plant;
- a `:dir` that silently lost the `:space` or the `:reach` of the beat before, and a `:look` point that lost
  its `:space`;
- an `:ease` written on a role, which stays on it and overrides the `:ease` of later beats;
- a hand or a foot that is freed and never placed again (not in a loop, which leads it back to beat 0). A
  pose is itself a set of targets, so `(free hand.R)` does not put the arm back into the pose: the hand
  drops out of it to the rig's rest position and the arm cuts on that beat, which the check reports as a
  pop (42 degrees in one frame on the mannequin). A pose beat after it, or a later target on that limb,
  prevents the cut;
- after a `:pose` beat, what cannot be known here. The pose file decides what a role carries, so a new
  position on a foot without `:plant`, or a `:dir` without `:reach` and `:space`, gets a note that says "if".

The closing beat of a loop gets no notes: the engine throws it away.

The notes stay with the clip. Every report of it (`check`, `sheet`, `watch`, `save`, `play`) carries them
again under `:notes`, so `(watch (defclip ...))` does not lose them. They are kept in the setting
`*clip-notes*` (clip name to notes), which the session saves (4.2): a `(check my_wave)` in a later run of
`goal` carries them as well. A new definition of the clip replaces them, and one without notes clears them.

### 3.3 `defmove`

```lisp
(defmove gs_overhead_smash (:body "mannequin_h180")
  (weapon :kind "greatsword" :mass_kg 30 :len_m 1.6)
  (windup 22)
  (hold 6    :weapon_tip [0.2 2.4 -0.3])
  (strike 5  :weapon_tip [0.0 0.1 1.5])
  (follow 10)
  (recover 32)
  (stance :feet "wide" :plant all)
  (style :exaggeration 1.2 :commitment 0.9))
```

It defines the global as a MOVE VALUE, `{:spec {...the engine's move spec...}}`, and returns
`{:defined "gs_overhead_smash" :kind "move" :beats 5 :frames 76}`. The clip the solver makes has one frame more
than the beats add up to.

Move options (the list after the name): `:body "mannequin_h180"` (the height in cm is read from the text
after `_h`), `:body_params {:height_m :mass_kg :strength :shoulders}`, `:class` (`quick heavy delayed combo`;
it picks the timing norms the move is judged by), `:hitstop` (0 to 8 frames), `:victim [x y z]` (where a
1.8 m target stands), `:chain` (0 to 4, frames between the links of the kinetic chain), `:core` (`kinematic`
or `physics`), `:onsets`, `:persona {...}`.

The words inside a move:

| Word | Meaning |
|---|---|
| `(weapon :kind "sword" :mass_kg 4 :len_m 1.0 :hands 1)` | required. Mass 0.2 to 200 kg, length 0.3 to 4 m, hands 1 or 2 |
| `(windup n goals...)` `(hold n ...)` `(delay n ...)` `(cock n ...)` `(anticipation n ...)` `(coil n ...)` | wind-up beats lasting `n` frames (30 a second). `delay` makes the class delayed |
| `(strike n goals...)` `(flail n ...)` `(lunge n ...)` `(active n ...)` | the hit. `flail` makes the class combo |
| `(follow n goals...)` | the carry-through |
| `(recover n goals...)` `(stumble n ...)` | back to guard |
| `(move-beat "name" n goals...)` or `(beat "name" n goals...)` | a beat with any name. The engine reads meaning from the name: one starting `strike` or `flail` is a hit; an unknown name returns to guard |
| goals, on any beat | `:weapon_tip [x y z]` (where the tip is at the END of the beat), `:weapon_dir`, `:weapon_via` (a point the tip's path bends toward), `:pelvis`, `:foot_l`, `:foot_r`, `:hand_l` (the free hand, one-handed weapons only) |
| `(stance :feet "wide" :plant all)` | feet `normal`, `wide` or `narrow`; planted in `all` beats, `(all-but "strike")`, or `["windup" "hold"]` |
| `(style :exaggeration 1.2 :commitment 0.9)` | 0 to 3, and 0 to 1.5 |
| `(persona :aggression 0.8 :recklessness 0.2 :rot 0 :dead_arm #f :limp 0 :tempo 1.0)` | who is fighting. Tempo above 1 is slower |
| `(body-params :height_m 2.4 :mass_kg 140 :strength 1.5 :shoulders 1.2)` | the fighter's build |

Checked for you: a frame count must be a whole number from 1 to 600 (`22.5` is an error; `22.0` becomes `22`);
every number must lie inside the range the engine would otherwise clamp it to (the body's `:mass_kg` has no
clamp in the engine; 1 to 100000 is GOAL's own guard against a slip of the hand); a misspelt goal, class or
stance name is an error; a `:plant` name must be a beat of this move; `:hand_l` needs a one-handed weapon; a
move needs a weapon and a beat.

Two beats of one name share one set of goals, because the engine matches goals to beats by NAME: write the
goals on one of them and every beat of that name gets them (the summary's `:notes` says so). Goals on both
is an error, since the engine would use the first set for both. For goals of its own, give a beat a name of
its own: `(move-beat "strike2" 4 :weapon_tip [...])`.

### 3.4 The live words

Each sends your clip or move to the engine and brings back numbers first, a picture path second. "x" below is
a clip or move value (write its name, no quotes), the summary a definition returned, a clip file's name as a
string, `(clip-file "walk")` or `(move-file "gs_overhead_smash")`.

| Word | Does | Writes | Returns |
|---|---|---|---|
| `(check x)` | asks the engine to check it | nothing | clip: `{:pass :score (0 to 100) :fails :hints :frames :numbers}`, plus `:events [[frame "name"] ...]` when the clip has events, and `:notes` when GOAL has something to add: the notes of the clip's definition (3.2), and ONE note with the cure for each kind of fail the real engine was seen to give (a foot or a leg that snaps, a bone that turns too far in a frame, a hand that cannot hold its grip, an upper arm past its limit, a foot through the floor, a body off its balance, hips and legs that never move). Read `:notes` before changing anything: the cure is written as the form to type; option `:rig` (check it on another rig). move: `{:pass :score (0 to 1) :fails :numbers}`; option `:norms` |
| `(check-all [x y z])` | checks many at once | nothing | `{:checked 3 :passed 2 :failed ["y"] :rows [{:name :pass :score :fails} ...]}`, the failing ones first, then the lowest scores |
| `(sheet x)` | renders the picture sheet | clip: `scripts/out/anim/<clip>.<rig>/sheet.png`. move: the solved clip file, an mp4 and a sheet | clip: `{:sheet "path" :pass :score :fails :hints :frames :numbers :key_frame}`; add `:gif #t` for a GIF (the reply's `:gif` is its path, or the text `ffmpeg failed or missing; ...` when the engine could not make one), `:out "folder"`, `:rig`. move: `{:sheet :mp4 :clip :frames :pass :score :fails :numbers}`; options `:out` `:clip_out` `:norms` |
| `(watch form)` | evaluates the form, then `sheet`: numbers and a picture in ONE reply | as `sheet` | as `sheet`. `(watch (defclip ...))`, `(watch name)`, `(watch (pose ...))` |
| `(timeline clip)` | shows when things happen in a clip or an action made here | nothing; it asks the engine nothing | one row for each beat, in order: `{:frame 14 :s 0.467 :beat "hit_on" :events ["hit_on"]}`, the frame it lands on, that time in seconds, its name, `:hold` when the pose is held there, and the events it fires |
| `(save clip)` | writes the clip file and checks it | `assets/anims/<name>.beats.json` | `{:path :pass :score :fails :hints ...}`. It refuses to replace a clip file this session did not write, unless `:overwrite #t`. Options `:sheet #t` (also render the picture; add `:gif #t` for a GIF, which is not made unless asked), `:out`, `:rig`, `:check #f` |
| `(play clip)` | shows the clip on a character in the running engine. A defclip clip is saved first and is then LIVE | as `save` | `{:playing :player :frames :pass :score :fails :hints}`, with a `:note` when an option could not take effect. Options `:pos [x y z]` and `:rig` (for a NEW character only; the engine ignores them for a player that is already there), `:blend frames`, `:name "anim"` (the player: one character per name, one clip at a time), `:overwrite #t`, and `:sheet #t` (render the picture sheet as well: `:sheet` in the reply; `:gif #t` with it for a GIF) |
| `(stop)` `(stop "player")` | removes the playing character and ends the live link to its clips (also when the engine has gone) | nothing | `{:stopped #t}` |
| `(events)` | the clip events fired since the last call | nothing | `[{:clip :frame :event} ...]` |
| `(pose (:pose "idle" :units "leg" :name "try1") (target ...) ...)` | solves ONE frame | one picture, `scripts/out/goal/<name>.png` (`:png "path"` to choose, `:png #f` for none) | `{:png :com :balance_out_cm :joints :pass :score :fails :hints ...}` |
| `(solve move)` `(solve "name")` | runs the physics animator | `assets/animator/clips/<name>.clip.json` | `{:clip :frames :hit :hitstop :ground_hit :beats :digest :pass :score :fails :numbers}`. Options `:clip_out` `:norms` |
| `(describe move)` `(describe "name")` | the body the solver would build | nothing | `{:height_m :mass_kg :weapon :two_hand :segments :joints :grammar}`. With a NAME the engine is first asked to check that move file (one solve), because `animator.describe` answers a misspelt name with a default sword move and no error |
| `(rig)` `(rig "name")` | asks about a rig; re-reads the rig file every time | nothing | roles with rest positions, `:leg_m`, `:limb_len_m`, chains, contacts, sockets |
| `(roles)` | the role names a target may use | nothing | a list of strings |
| `(lt)` | "listen to target": is the engine there, and what is it doing | nothing | `{:engine :api :map :state :frame :ready :busy}` |

The live words take only the options listed here. The engine ignores a param it does not know, and reads one
of the wrong kind as absent, both in silence; so `(sheet x :giff #t)` or `(play x :pos [1 2])` is an error
that names the options the word takes.

**Show a result both ways.** A result is looked at in the engine window AND as a picture: the window shows
the motion, the sheet is what gets judged and kept. `(play clip :sheet #t)` does both in one form: the clip
plays on the character, and the reply carries the path of the picture sheet (3.5 has it in its first
example). Add `:gif #t` for a GIF to send. While the clip is live (next paragraph),
`(watch (defclip name ...))` does both for every change: the new definition appears on the character in the
window, and `watch` brings back the new sheet.

**Live.** After `(play my_wave)`, the clip `my_wave` is live: evaluate `(defclip my_wave ...)` again with a change and
the definition saves it at once; the engine's hot reload blends the playing character into the new version
within half a second, and the definition's summary carries the new check under `:live`. That is the loop:
change a number, look, change it again. `(stop)` ends it. The setting `*live*` shows what is live.

A fix hint from the Animation Kit reads like this, and tells you which knob to turn:

```text
hand.R falls 6 cm short of its target at frame 20 (beat 'reach'): out of reach; bring it closer, use reach
under 1, or bend the chest toward it
```

Settings (ordinary variables; change them with `set!`):

| Name | Default | Meaning |
|---|---|---|
| `*rig*` | `"mannequin"` | the rig used when a word is not told one |
| `*strict*` | `#t` | an option the engine would silently ignore is an error |
| `*live*` | `{}` | clip name to player name, for the clips being played |
| `*saved*` | `[]` | the clip files this session wrote (`save` replaces these without asking) |
| `*clip-notes*` | `{}` | clip name to what its definition warned about (3.2, Notes); every report of the clip repeats these |
| `*swap-first*` | `#t` | Works round a fault of older engine builds (a character `anim.play` spawns while no other holds the model never moves its limbs): `play` swaps a character such an engine has just spawned for a fresh one. That costs about a second each time a NEW character is spawned (a new `:name`, or a `play` after a `stop`); a `play` on a player that is already there switches at once. An engine that has the fix says so in its reply (`:rebind #t`) and is never swapped, so against it this setting does nothing. Set it to `#f` to never swap |

### 3.5 Four worked examples

The results printed in these examples (`:pass`, `:score`, `:frames`, the fails) are the real engine's own,
taken on 2026-11-11. An engine that has changed since may judge differently. To check them against the engine
you have, start it with `--serve` and run this in `engine/ea_goal`:

```text
cargo test --test docs zz_live_manual_tool -- --ignored --exact --nocapture
```

It evaluates every example that prints such a result against that engine and prints one line for each: OK,
DIFF with both values, or ERROR. Correct the manual from the DIFF lines. (The variable `GOAL_LIVE_PORT` names
a port other than 47800. The clip files the examples make the engine write are removed again.)

**One: a wave, found by looking.** Try a single pose first; it is the cheapest picture.

```lisp
(pose (:pose "idle" :units "leg" :name "wave_top")
  (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R")
  (target head :look "camera"))
; {:png ".../scripts/out/goal/wave_top.png" :pass #t :score 100.0 :balance_out_cm 0.0 :hints [] ...}
```

The numbers are fine, so build the clip around that pose and watch it:

```lisp
(watch
  (defclip my_wave (:rig "mannequin" :units "leg")
    (beat 0 "rest" :pose "idle")
    (after 14 "up" :ease "out"
      (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R")
      (target head :look "camera")
      (target pelvis :offset [0.035 0 0] :drop 0.03 :lean -2))   ; the weight goes over one foot
    (after 8 "out" :ease "sine"
      (target hand.R :dir [-0.85 0.75 0.2] :reach 0.72 :space "rig:upperarm.R"))
    (after 8 "in" :ease "sine"
      (target hand.R :dir [-0.45 0.9 0.2] :reach 0.72 :space "rig:upperarm.R"))
    (after 8 "out2" :ease "sine"
      (target hand.R :dir [-0.85 0.75 0.2] :reach 0.72 :space "rig:upperarm.R"))
    (after 16 "down" :ease "inout" :pose "idle"                  ; back to the pose: the arm, the hips, all of it
      (target head :look "off"))
    (layer breathe :amount 0.5)))
; {:sheet ".../scripts/out/anim/my_wave.mannequin/sheet.png" :pass #t :score 100.0 :fails [] :hints [] :frames 55 ...}
```

Two lines of it are there because the check asked for them. They answer the two mistakes a first clip
makes, and the engine accepts both without a word:

- **Nothing below the chest moves.** Without the `pelvis` line the check fails: `still pelvis thigh.L thigh.R
  shin.L shin.R foot.L foot.R`, score 80. The engine's hint for it names a breathe layer, a `look_at` and
  `:secondary`, and none of those moves the hips or the legs. A standing body shifts its weight when an arm
  goes up; that line does it, and the report's `:notes` says so when the fail comes up.
- **The arm is freed instead of posed.** With `(free hand.R)` in the last beat, in place of `:pose "idle"`,
  the check fails: `pop upperarm.R 43 deg at frame 54`. A pose is itself a set of targets, so freeing the
  hand does not put the arm back into the pose. The hand drops out of the pose and the arm cuts on that
  beat. A pose beat leads everything back. The definition says so at once, in its `:notes`.

Read `:fails`, `:hints` and `:notes`, change what they name, evaluate the form again. When it is right, show
it both ways, on the character in the engine window and as the picture:

```lisp
(play my_wave :sheet #t)
; {:playing "my_wave" :player "anim" :frames 55 :pass #t :score 100.0 :fails [] :hints []
;  :sheet ".../scripts/out/anim/my_wave.mannequin/sheet.png"}
```

From then on each new `(defclip my_wave ...)` appears on the character by itself. (The name is `my_wave`
because `wave` is one of the engine's own clips, which `play` will not replace.)

**Two: a walk cycle written once and mirrored by code.** The left and right halves of a walk are the same
with x flipped, so write one half as a function of the side.

```lisp
(defun step-half (start side)      ; side is 1 for the left foot leading, -1 for the right
  (let ((lead (if (> side 0) "L" "R"))
        (rear (if (> side 0) "R" "L")))
    (beat start (str "contact" lead)
      (target* (str "foot." lead) :pos [(* side 0.12) 0 0.36] :plant #t)
      (target pelvis :drop 0.045 :twist (* side -6) :lean 0 :offset [0 0 0])
      (target chest :twist (* side 5))
      (target* (str "hand." lead) :dir [(* side 0.12) -1 -0.32] :reach 0.97 :space (str "rig:upperarm." lead))
      (target* (str "hand." rear) :dir [(* side -0.1) -1 0.42] :reach 0.9 :space (str "rig:upperarm." rear)))
    (beat (+ start 3) (str "toeoff" rear)
      (target* (str "foot." rear) "planted"))
    (beat (+ start 5) (str "down" lead)
      (target pelvis :drop 0.075 :twist (* side -4) :lean (* side -2) :offset [(* side 0.02) 0 0]))
    (beat (+ start 10) (str "pass" lead)
      (target pelvis :drop 0.0 :twist 0 :lean (* side -1) :offset [(* side 0.035) 0 0])
      (target chest :twist 0)
      (target hand.L :dir [0.1 -1 0.04] :reach 0.96 :space "rig:upperarm.L")
      (target hand.R :dir [-0.1 -1 0.04] :reach 0.96 :space "rig:upperarm.R"))))

(defclip my_walk "a walk cycle, one half written, the other mirrored"
  (:loop #t :length 32 :units "leg" :balance "dynamic" :feel {:preset "natural" :lift 0.09}
   :root-motion [0 0 1.22])
  (step-half 0 1)
  (step-half 16 -1)
  (layer breathe :amount 0.3))

(check my_walk)       ; numbers and hints, nothing written
(play my_walk)        ; saved as assets/anims/my_walk.beats.json and shown; now live
```

To make it a tired walk, change `:feel` to `"heavy"`, raise `:drop`, and evaluate the `defclip` again while it
plays.

**Three: an attack, as a clip.** A hit is beats like anything else: load, land, come back, recover. The
events name the frames the game needs: when the hit can connect, when it no longer can, and when the next
move may start.

```lisp
(defclip my_cross "a cross from guard: the hips load, the right hand lands, the guard comes back"
  (:rig "mannequin" :units "leg" :feel "snap" :secondary "auto")
  (beat 0 "guard" :pose "guard")
  (after 6 "load" :ease "anticipate"
    (pin hand.R)                                  ; the hand waits while the hips turn away
    (target pelvis :twist -16 :drop 0.09)
    (target chest :twist -18))
  (after 6 "cross" :ease "snap" :events ["hit_on"]
    (target hand.R :dir [0.14 0.1 1] :reach 0.97 :space "rig:upperarm.R")
    (target hand.L :pole [0.4 -1 -0.4])           ; the guard elbow stays down by the ribs (see below)
    (target pelvis :twist 16 :drop 0.07)
    (target chest :twist 26 :bend 12))
  (after 6 "back" :ease "out" :events ["hit_off"]
    (target hand.R :dir [0.5 0.35 0.78] :reach 0.5 :space "rig:upperarm.R")
    (target pelvis :twist 6)
    (target chest :twist 10))
  (after 14 "recover" :pose "guard" :ease "settle" :events ["cancel_ok"])
  (after 8 "end" :pose "guard")
  (layer breathe :amount 0.4)
  (layer look_at :target [0 1.65 3.5] :space "body" :weight 0.85))

(check my_cross)
; {:pass #t :score 100.0 :fails [] :hints [] :frames 41 :numbers {...}
;  :events [[12 "hit_on"] [18 "hit_off"] [32 "cancel_ok"]]}
```

The hips and chest turn away first (`load`) and the hand arrives with `snap`: that order is what makes a hit
read as heavy. Without the `:pole` line the clip still passes, at 96, and the check says what holds it back:

```text
hand.L pops 13 deg at frame 9 (beat 'load'), far more than the frames around it: a flip or a cut; ease into
it (inout) or check its pole
```

Nothing told the guard elbow where to point while the body turned into the hit; a pole does. That is the
loop for every clip: read the hint, change what it names, check again.

Then look, with `(sheet my_cross)`. A pole that points sideways, `[1 0.2 -0.3]`, also scores 100, and the
picture shows the guard elbow flaring out at shoulder height, which is no guard at all. The numbers say that
a clip is clean; only the picture says that it is right.

`(play my_cross)` shows it in the engine. `(events)` then gives the events that fired, with their frames,
which is what the game's hit logic reads:

```text
g> (events)
[{:clip "my_cross" :event "hit_on" :frame 12} {:clip "my_cross" :event "hit_off" :frame 18}
 {:clip "my_cross" :event "cancel_ok" :frame 32}]
```

**Four: the second tool. A heavy overhead smash for the physics animator.**

```lisp
(defmove smash (:body "mannequin_h180" :class "heavy")
  (weapon :kind "greatsword" :mass_kg 30 :len_m 1.6)
  (windup 22)
  (hold 6   :weapon_tip [0.2 2.4 -0.3])
  (strike 5 :weapon_tip [0.0 0.1 1.5])
  (follow 10)
  (recover 32)
  (stance :feet "wide" :plant all)
  (style :exaggeration 1.2 :commitment 0.9))
; {:defined "smash" :kind "move" :beats 5 :frames 76}

(check smash)
; {:pass #f :score 0.639 :numbers {...}
;  :fails ["weapon_pop_deg: elbow.R turns 100.4 deg in frame 29 (band 0..45)"
;          "free_limb_pop_deg: knee.L turns 21.2 deg in frame 29 (band 0..20)"
;          "grip_gap_cm_L: hand.L is 22.7 cm off the hilt (band 0..3)"
;          "frames_windup: the heavy wind-up is 28 frames (band 12..20)"
;          "frames_active: the weapon's window after the 0-frame chain lead is 5 frames (band 1..2)"
;          "frames_recovery: the recovery is 42 frames (band 14..24)"
;          "torque_ratio: wrist.R needs 205.7x its strength allowance in frame 28 (band 0..1)"]}
```

Each fail names the measure, what was measured, and the band it has to land in. Three of the seven are
timing, and timing is what the author of a move sets: the wind-up counts `windup` and `hold` together, the
recovery counts `follow` and `recover` together, and the active window is the `strike`. Bring all three
inside their bands, and look:

```lisp
(defmove smash (:body "mannequin_h180" :class "heavy")
  (weapon :kind "greatsword" :mass_kg 30 :len_m 1.6)
  (windup 12)
  (hold 4   :weapon_tip [0.2 2.4 -0.3])
  (strike 2 :weapon_tip [0.0 0.1 1.5])
  (follow 6)
  (recover 13)
  (stance :feet "wide" :plant all)
  (style :exaggeration 1.2 :commitment 0.9))
(sheet smash)
; {:sheet ".../scripts/out/animator/smash/smash_sheet.png" :mp4 "...smash.mp4" :clip "...smash.clip.json"
;  :frames 38 :pass #f :score 0.772 :numbers {...}
;  :fails ["weapon_pop_deg: elbow.R turns 100.4 deg in frame 17 (band 0..45)"
;          "free_limb_pop_deg: knee.L turns 39.8 deg in frame 17 (band 0..20)"
;          "grip_gap_cm_L: hand.L is 19.3 cm off the hilt (band 0..3)"
;          "torque_ratio: wrist.R needs 45.8x its strength allowance in frame 24 (band 0..1)"]}
```

The timing fails are gone and the score rose from 0.639 to 0.772. The four that are left are not about
timing. They say how the solver moved the body: an elbow that turns 100 degrees in one frame at the hit, the
left hand off the hilt, a wrist asked for more than its strength.

**No move reaches `:pass #t` on the engine build this manual was checked against** (2026-11-11). The engine's
own two move files, `gs_overhead_smash` and `enemy_lunge`, fail on these same measures (scores 0.639 and
0.624). So read a move's report as a list of measures, compare the scores of two versions, and judge the
motion on the sheet and the mp4. For an attack that passes its check today, write it as a clip (example
Three).

A family of moves is a function away:

```lisp
(defun make-smash (kg)
  (eval `(defmove ,(string->symbol (str "smash_" kg)) (:body "mannequin_h180")
           (weapon :kind "greatsword" :mass_kg ,kg :len_m 1.6)
           (windup 12) (hold 4 :weapon_tip [0.2 2.4 -0.3]) (strike 2 :weapon_tip [0.0 0.1 1.5])
           (follow 6) (recover 13) (stance :feet "wide" :plant all))))
(map (lambda (kg) (-> (check (make-smash kg)) score)) [10 20 30 40])
```

### 3.6 Changing the rig while you watch

The engine reads a rig file again on every `check`, `sheet` and `pose`, but it has no method to change one.
The `goal` program therefore edits `assets/rigs/<rig>.rig.json` itself, one value at a time. These words work
at the `goal` prompt only (not inside `goal.eval`), and each one says in its answer that it edited a file.

| Word | Changes |
|---|---|
| `(rig-bone role)` | nothing: reads one bone from the rig file, with its limits and mass (which `rig.describe` does not give) |
| `(set-limit! role axis lo hi)` | how far a bone may turn on one axis, in degrees. Axis `x` bends forward and back, `y` twists, `z` leans sideways |
| `(set-mass! role mass)` | a bone's share of the body's mass; it moves the centre of mass, so it changes what balances |
| `(set-proportion! role :length 1.2 :size 1.4)` | `:length` stretches the bone's offset from its parent, `:size` scales its skin |
| `(set-socket! "grip.R" :bone 'hand.R :offset [x y z])` | a named grip point, usable as the space `"socket:grip.R"` |
| `(set-spring! "tail" :chain ['tail.1 'tail.2] :stiffness 0.3 :damping 0.4)` | secondary motion on a chain of bones |
| `(rig-restore!)` | puts the rig file back as it was before the first edit |

Each takes the rig's name as a last argument (or `:rig`); without it the setting `*rig*` is used. A role may
also be given as the bone's own name.

What makes an edit safe: the role, the axis and the numbers are checked before anything is written; the file
is written back in the engine's own layout, so in git the edit shows as the changed numbers and nothing else;
the engine is then asked to load the rig, and if it refuses, the old file is put back and you get the
engine's message; the first edit of a rig keeps a copy of the original in `.goal/backup`, which
`(rig-restore!)` brings back.

The loop, with a clip that asks too much of an elbow:

```text
g> (-> (check reach_up) fails)
["limit forearm.L 24 deg"]
g> (-> (rig-bone 'forearm.L) limits x)
[-155.0 8.0]
g> (set-limit! 'forearm.L 'x -155 35)
{:edited "D:\\Engine\\...\\assets\\rigs\\mannequin.rig.json" :rig "mannequin" :checked #t :role "forearm.L" :axis "x" :limits [-155 35]}
g> (-> (check reach_up) fails)
[]
g> (rig-restore!)
```

A character that is already playing keeps the rig it was spawned with: `(stop)` and `(play clip)` again to see
a changed rig in the engine window.

---

### 3.7 Actions in a style: `defaction`

`defclip` places every key pose by hand. `defaction` is the faster way to a NEW animation: you say what kind of
action it is, how heavy, and what the body does in each PHASE, and the style in force supplies the rest: how
long each phase lasts, how it eases, the stance it starts from and returns to, and the events the game needs.
What it makes is an ordinary clip, so `check`, `sheet`, `watch`, `play` and `save` work on it unchanged.

The style that ships is `"souls"`: weighty and committed. A windup long enough to read, an optional pause at
its top, a hit that lands in a few frames, a carry-through, and a recovery that costs: the fighter is open
until it ends. A style is data (`(style-data)` shows it), so its numbers can be changed without touching the
tool (`defstyle`, at the end of this section).

```lisp
(defaction my_cut (:class "medium") (archetype "slash"))     ; one line: a whole attack
(check my_cut)
; {:pass #t :score 96.0 :fails [] :hints [...] :frames 54 :numbers {...}
;  :events [[14 "hit_on"] [19 "hit_off"] [43 "cancel_ok"]]}
```

Every result printed in this section is the real engine's, on the mannequin; each example that passes here
also passes on the stocky mannequin (3.5 tells how the printed results are kept true).

**The options of `defaction`** (all optional; any clip option but `:units` and `:loop` may be added):

| Option | Value | Meaning |
|---|---|---|
| `:class` | `"light"` `"medium"` `"heavy"` `"colossal"` | how heavy the weapon and the fighter are. It sets the frame band of every phase and the size of the turn, the sink and the stride. Default `"medium"` |
| `:grip` | `1` or `2` | hands on the weapon. With 2 the other hand holds the weapon hand's grip. Default 1 |
| `:hand` | `"R"` or `"L"` | the weapon hand. Write everything for a right-handed fighter; `"L"` mirrors the finished action. Default `"R"` |
| `:kind` | `"attack"` `"dodge"` `"hit"` `"free"` | which phases the action is made of (next table). Default `"attack"` |
| `:style` | a style name | default: the setting `*style*`, `"souls"` |

An action is written in leg lengths (`:units "leg"` is fixed), so it fits a short and a tall rig alike. It gets
`:balance "dynamic"` (a lunge is judged like a walk, against the feet that are down around each frame),
`:secondary "auto"`, the feel of its class with more foot lift, a breathe layer and a look ahead, unless you
give your own.

**Phases.** `(phase name frames option... body...)`. The frames are a number, a variable, or the word `auto`
for the middle of the style's band. A count outside the band is an error that names the band and why it is
there; that is what keeps every action in the style. (A bracketed form in the place of the frames is the
first thing the body does, and the count is then `auto`.)

| Kind | Phases, in order | Events the style adds |
|---|---|---|
| attack | `ready` `windup` `hold` `strike` `follow` `recover` | `hit_on` one frame into the strike, `hit_off` two frames after it lands, `cancel_ok` when the stance is reached |
| dodge | `ready` `dip` `burst` `land` `recover` | `iframes_on` one frame into the burst, `iframes_off` at the landing, `cancel_ok` |
| hit | `ready` `impact` `reel` `recover` | `cancel_ok`. `impact` and `reel` are marked off balance, which a body that was just hit is |
| free | `ready`, then phases of your own names with their frames written, `recover` | `cancel_ok` |

- `ready` is frame 0, the stance. It takes no frame count.
- `hold` keeps the pose before it for that many frames (the pause that makes a hit hard to time). It has no
  body.
- `recover` returns to the stance. A quiet `end` beat is added after it, to blend out of.
- An attack must have `windup`, `strike` and `recover`; a dodge `burst` and `recover`; a hit `impact` and
  `recover`. Leaving one out is an error that says why the style wants it.
- A phase of your own name (`(phase gasp 9 ...)`) is allowed in any kind. It has no band, so its frames must
  be written.
- After the frames come beat options (`:ease`, `:events`, ...) and then the body.

The `"souls"` style, in frames at 30 a second (`auto` takes the middle, rounded down):

| Phase | `light` | `medium` | `heavy` | `colossal` |
|---|---|---|---|---|
| `windup` | 6 to 10 | 10 to 16 | 16 to 26 | 24 to 40 |
| `hold` | 0 to 4 | 0 to 6 | 2 to 10 | 4 to 14 |
| `strike` | 3 to 4 | 4 to 5 | 5 to 7 | 6 to 9 |
| `follow` | 4 to 7 | 6 to 10 | 8 to 12 | 10 to 16 |
| `recover` | 10 to 16 | 14 to 22 | 20 to 32 | 28 to 44 |
| `end` | 6 to 10 | 8 to 12 | 10 to 14 | 12 to 16 |
| `dip` | 2 to 4 | 3 to 5 | 4 to 6 | 5 to 8 |
| `burst` | 11 to 13 | 11 to 14 | 12 to 15 | 13 to 17 |
| `land` | 3 to 5 | 4 to 6 | 5 to 8 | 6 to 9 |
| `impact` | 2 to 3 | 2 to 3 | 2 to 4 | 3 to 4 |
| `reel` | 10 to 14 | 12 to 18 | 16 to 24 | 20 to 30 |
| turn of the body, degrees | 26 | 34 | 42 | 48 |
| sink of the hips, leg lengths | 0.05 | 0.08 | 0.11 | 0.13 |
| stride, leg lengths | 0 | 0.2 | 0.24 | 0.26 |
| weight shift, leg lengths | 0.05 | 0.06 | 0.07 | 0.08 |
| backstep, leg lengths | 0.9 | 0.8 | 0.7 | 0.5 |
| feel | snap | natural | heavy | heavy |

**Body words** say what the body does in a phase, in an animator's terms. They also work inside any `beat` or
`after` of a plain `defclip`. Several of them may touch one body part in one beat; they are written out as one
target per role. Any `(target ...)` may stand beside them, for a role they have not touched.

| Word | Meaning |
|---|---|
| `(hands [x y z] reach)` | where the weapon hand goes: a direction from its shoulder and a reach (1 is a straight arm). +x is the fighter's left, +y up, +z forward. With `:grip 2` the other hand holds the grip, a hand's width to the left of the weapon hand; `:grip [x y z]` says where it holds instead, measured from the weapon hand. Option `:pole [x y z]`, where the elbow points |
| `(offhand [x y z] reach)` | the other hand, the same way. In a two-handed action this takes it off the grip |
| `(torso turn)` | turn the body, hips first and chest further. Positive turns to the fighter's left: for a right-handed fighter INTO a swing; negative coils away. Options `:bend` (the chest folds forward; negative arches back), `:lean` |
| `(sink d)` | lower the hips by `d` leg lengths |
| `(weight where)` | shift the hips: `"front"` `"back"` `"main"` (the weapon side) `"off"` `"center"`, by the class's amount or `(weight "front" 0.07)`; or `(weight [x 0 z])` |
| `(stride d)` | the body travels forward by `d` leg lengths in this phase and the leading foot steps with it. The foot left behind comes up when the action recovers. Negative goes back. `(stride [x z])` goes sideways as well, x to the fighter's left, and the foot on that side leads. `:feet "both"` moves both feet at once (a hop). Only inside `defaction` |
| `(gather)` | the foot a stride left behind comes up in THIS phase instead |
| `(ready-pose)` | the style's stance, for a beat of a plain clip: an idle or a walk that the actions must blend with. Option `:grip 2` |

What the real engine taught, and the words now do or refuse for you:

- **A foot needs ten frames to move.** Moved faster, it snaps as it lands and the check reports a pop. So a
  `stride` or a `gather` in a shorter phase is an error that says where to put it: the fighter steps in during
  the windup and hits from planted feet.
- **A foot does not stay in the air for a whole long phase.** A body on one foot for more than about half a
  second is off its balance for the check, so in a phase longer than 16 frames the step takes the last 14 (a
  beat named `step` holds the foot and the body until then).
- A foot that moves is keyed on the beat before it moves (or it would slide there from its last key), eases
  with `inout`, is placed in the clip's world (measured from a body that is still moving it would wait and
  then jump), and gets air under it (the style's `:lift`), because a foot relaxes in mid-step and its toes
  would dip through the floor.
- **A strike eases `linear`.** `snap` spends most of its arc in the first frame, and the engine fails a bone
  that turns more than 60 degrees in one frame. For the same reason keep the weapon arm's sweep in a strike
  near 30 degrees a frame, and let the body (`torso`) carry the rest.
- **The shoulder does not reach behind the body.** Write a windup in front of the shoulder line (z at or
  above 0) and let `(torso -40)` carry the arm back.
- **Two hands on one grip:** the weapon hand stays near the middle of the body (x from 0.15 to 0.45 from the
  right shoulder) and the other hand holds toward its own shoulder (`:grip [0.16 -0.12 -0.16]` suits most
  poses). Out of reach, the check reports `socket hand.L ... cm` or `limit upperarm.L ... deg`. `sweep`
  finds a place that works.
- **Feet stay on the floor by themselves.** A foot in the air hangs loose, but only as far as its height
  over the floor allows, so its toes never dip through the floor, however low the hips are. A phase that
  strides forward and says no `sink` stands a little taller than the stance (a drop of 0.05); a sink you
  write is kept. A `floor` fail now means a place was written under the floor.
- **A quick weapon in two hands swings a shorter arc.** A light or medium strike lasts three or four frames.
  From a windup above the head the arms would turn more than 60 degrees in a frame, so the two-handed
  `overhead` and `rising` of these classes start lower. `sweep` found those poses on both rigs.

**Archetypes: a whole action from one word.** `(archetype name)` writes every phase of a known shape, sized
to the class and the grip, and `(archetypes)` lists them. Use one to start, look at it, then write phases of
your own from what it wrote.

| Archetype | Kind | What it is |
|---|---|---|
| `"slash"` | attack | a level cut across the body |
| `"overhead"` | attack | a cut from above |
| `"thrust"` | attack | a stab |
| `"rising"` | attack | a cut from below, ending high |
| `"low"` | attack | a level cut at the knees, the body sunk low |
| `"backstep"` | dodge | a hop backwards, by the class's `:hop` |
| `"stagger"` | hit | the body taking a hit from the front and stepping back |

This is what `(archetype "slash")` writes for one hand; `tw sk st sh` are the class's `:turn :sink :stride
:shift`:

```text
(phase ready)
(phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso (- tw)) (weight "back" sh) (sink (min 0.06 (* 0.7 sk))) (stride st))
(phase hold auto)          ; only where the class's hold band starts above 0 (heavy, colossal)
(phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso (* 0.8 tw) :bend 10) (weight "front" (* 1.6 sh)) (sink (* 1.2 sk)))
(phase follow auto (hands [0.7 -0.3 0.6] 0.85) (torso tw :bend 14) (weight "center"))
(phase recover auto)
```

A dodge and a hit reaction are one line each as well. The events carry the frames the game needs:

```lisp
(defaction my_backstep (:class "light") (archetype "backstep"))
(check my_backstep)
; {:pass #t :score 100.0 :fails [] :hints [] :frames 41 :numbers {...}
;  :events [[4 "iframes_on"] [19 "iframes_off"] [32 "cancel_ok"]]}

(defaction my_stagger (:class "heavy") (archetype "stagger"))
(check my_stagger)
; {:pass #t :score 93.6 :fails [] :hints [...] :frames 62 :numbers {...} :events [[49 "cancel_ok"]]}
```

**A chain of hits: `combo`.** `(combo "slash" "thrust" "overhead")` writes two to four attack shapes as ONE
action. Every hit has its windup, its strike with `hit_on` and `hit_off`, and its carry-through. Only the
first hit holds, and a later hit winds up for ten frames or more, because the arm comes all the way back.
The feet take turns: the first hit steps in, the next brings the rear foot up, the one after steps again.
The carry-through of every hit but the last fires `chain_ok` (the game may ask for the next hit there), and
the one recovery at the end fires `cancel_ok`.

```lisp
(defaction my_chain (:class "medium") (combo "slash" "thrust" "overhead"))   ; three hits, one line
(check my_chain)
; {:pass #t :score 96.0 :fails [] :hints [...] :frames 104 :numbers {...}
;  :events [[14 "hit_on"] [19 "hit_off"] [25 "chain_ok"] [39 "hit_on"] [44 "hit_off"] [50 "chain_ok"]
;           [64 "hit_on"] [69 "hit_off"] [93 "cancel_ok"]]}

(timeline my_chain)                                    ; when things happen, without asking the engine
; [{:frame 0 :s 0.0 :beat "ready"} {:frame 13 :s 0.433 :beat "windup"}
;  {:frame 14 :s 0.467 :beat "hit_on" :events ["hit_on"]} {:frame 17 :s 0.567 :beat "strike"}
;  {:frame 19 :s 0.633 :beat "hit_off" :events ["hit_off"]} {:frame 25 :s 0.833 :beat "follow" :events ["chain_ok"]}
;  {:frame 38 :s 1.267 :beat "windup2"} ...]

(defaction my_heavy_chain (:class "heavy" :grip 2) (combo "rising" "overhead"))   ; the rising cut ends where
(check my_heavy_chain)                                                            ; the cut from above begins
; {:pass #t :score 98.0 :fails [] :hints [...] :frames 119 :numbers {...}
;  :events [[28 "hit_on"] [35 "hit_off"] [43 "chain_ok"] [65 "hit_on"] [72 "hit_off"] [106 "cancel_ok"]]}
```

A chain of your own is written the same way: after `(phase follow ...)` a new `(phase windup ...)` starts the
next hit, and the beats of a phase that comes again are numbered (`windup2`, `strike2`). A chain has at most
four hits, because every hit's snap costs points in the engine's check; a longer one is two actions, the
second played by the game when the first fires `chain_ok` or `cancel_ok`. Check a chain on every rig it is
for: when two shapes do not flow into each other on a rig, the hints name the frames, and another order or
phases of your own cure it.

**Your own action, phase by phase.** A heavy cut from above with two hands: a step in, a pause at the top,
the hit, the weapon carried down, a long recovery.

```lisp
(defaction my_slam "a heavy cut from above, two hands" (:class "heavy" :grip 2)
  (phase ready)
  (phase windup 22 (hands [0.35 0.7 0.6] 0.5 :grip [0.08 -0.2 -0.16])   ; the hands rise in front of the head
    (torso -15 :bend -10) (weight "back") (sink 0.05) (stride 0.24))    ; and the fighter steps in under them
  (phase hold 8)                                                        ; the pause that makes it hard to time
  (phase strike 5 (hands [0.35 -0.15 0.9] 0.85 :grip [0.16 -0.12 -0.16])
    (torso 13 :bend 24) (weight "front" 0.11) (sink 0.16))
  (phase follow 10 (hands [0.35 -0.6 0.7] 0.8 :grip [0.16 0 -0.16])
    (torso 15 :bend 32) (sink 0.2) (weight "center"))
  (phase recover 28))

(watch my_slam)
; {:sheet ".../scripts/out/anim/my_slam.mannequin/sheet.png" :pass #t :score 96.6 :fails [] :hints [...] :frames 86 ...}
```

**A step to the side.** `(stride [x z])` travels sideways as well, x to the fighter's left. A dodge to the
left, both feet at once:

```lisp
(defaction my_sidestep "a hop to the left" (:class "light" :kind "dodge")
  (phase ready)
  (phase dip auto (sink 0.1) (weight "main" 0.04) (torso -8 :lean 6))               ; the body gathers
  (phase burst auto (stride [0.7 0] :feet "both") (sink 0.06) (torso 8 :lean -8))   ; and hops 0.7 leg lengths
  (phase land auto (sink 0.11) (torso 4 :lean 4))
  (phase recover auto))

(check my_sidestep)
; {:pass #t :score 100.0 :fails [] :hints [] :frames 41 :numbers {...}
;  :events [[4 "iframes_on"] [19 "iframes_off"] [32 "cancel_ok"]]}
```

**An action of a kind of its own.** `:kind "free"` takes phases with your own names. A standing action still
has to shift its weight (3.1), which `weight` and `sink` do:

```lisp
(defaction my_drink "takes a flask from the belt and drinks" (:kind "free" :class "medium")
  (phase ready)
  (phase reach 10 (offhand [0.25 -0.75 0.3] 0.7) (weight "main" 0.03) (sink 0.09))   ; the free hand goes to the belt
  (phase lift 12 (offhand [0.05 0.4 0.8] 0.5) (torso -14 :bend 2))                   ; up to the mouth
  (phase drink 26 :ease "sine" (offhand [0.05 0.5 0.75] 0.48) (torso -10 :bend -8)
    (weight "off" 0.02) (sink 0.06) (target head :bend -14))
  (phase recover auto))

(check my_drink)
; {:pass #t :score 100.0 :fails [] :hints [] :frames 77 :numbers {...} :events [[66 "cancel_ok"]]}
```

**An idle the actions blend with.** `(ready-pose)` puts the style's stance into a beat of a plain clip, so a
loop can stand exactly where every action starts and ends:

```lisp
(defclip my_guard_idle "the stance, breathing, the weight drifting from foot to foot"
  (:loop #t :length 64 :units "leg" :balance "dynamic")
  (beat 0 :pose "idle" (ready-pose))
  (after 32 "drift" :ease "sine" (weight "main" 0.03) (sink 0.09) (torso -24))
  (layer breathe :amount 0.6))

(check my_guard_idle)
; {:pass #t :score 100.0 :fails [] :hints [] :frames 64 :numbers {...}}
```

**The other hand, and any clip mirrored.** `(defmirror new old)` defines a clip that is another clip left for
right: roles change sides, every x changes sign, turns and leans change sign. `:hand "L"` on a `defaction`
does the same to the action it builds.

```lisp
(defmirror my_cut_left my_cut)
(check my_cut_left)
; {:pass #t :score 96.0 :fails [] :hints [...] :frames 54 :numbers {...}
;  :events [[14 "hit_on"] [19 "hit_off"] [43 "cancel_ok"]]}
```

A pose file that a beat loads is not mirrored (the definition's notes say so), which is right for a pose that
is the same left and right, such as `idle`.

**When the check fails, read `:notes`.** The definition warns where it can, and the check adds one note
with the cure for each kind of fail. Here the fighter sinks deep while it steps in:

```lisp
(defaction my_dive (:class "medium")
  (phase ready)
  (phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso -34) (weight "back") (sink 0.14) (stride 0.2))
  (phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso 27 :bend 10) (weight "front"))
  (phase recover auto))
; {:defined "my_dive" :kind "clip" :rig "mannequin" :beats 7 :notes [...]}

(check my_dive)
; {:pass #f :score 87.0 :fails ["floor foot.L 2.2 cm"] :hints [...] :frames 46 :numbers {...}
;  :events [[14 "hit_on"] [19 "hit_off"] [35 "cancel_ok"]] :notes [...]}
```

The definition's note names the phase and the cure: "(sink 0.14) in a phase that also steps forward. With the
hips that low the stepping foot's toes dip through the floor ... Keep the sink at 0.06 or less while the foot
steps, and sink in the next phase". The check's own note says the same for the fail it found. Doing what the
note says, the step comes first and the sink goes into the hit:

```lisp
(defaction my_dive (:class "medium")
  (phase ready)
  (phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso -34) (weight "back") (stride 0.2))
  (phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso 27 :bend 10) (weight "front") (sink 0.14))
  (phase recover auto))

(check my_dive)
; {:pass #t :score 96.0 :fails [] :hints [...] :frames 46 :numbers {...}
;  :events [[14 "hit_on"] [19 "hit_off"] [35 "cancel_ok"]]}
```

**Finding the numbers: `sweep`.** Do not guess a stride or a sink. Say the values to try, and the engine
judges every combination, on every rig you name; the action is defined with the best one. Here six
combinations are tried on two rigs, two pass on both, and the better one is kept:

```lisp
(sweep "my_lunge" {:class "medium"} {:stride [0.1 0.2 0.3] :front [0.05 0.1]}
  (lambda (p)
    (phase ready)
    (phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso -34) (weight "back") (sink 0.06) (stride (get p :stride)))
    (phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso 27 :bend 10) (weight "front" (get p :front)) (sink 0.1))
    (phase follow auto (hands [0.7 -0.3 0.6] 0.85) (torso 34 :bend 14) (weight "center"))
    (phase recover auto))
  :rigs ["mannequin" "mannequin_stocky"])
; {:defined "my_lunge" :kind "clip" :rig "mannequin" :beats 9 :tried 6 :passed 2 :kept {:stride 0.2 :front 0.05}
;  :pass #t :score 92.9 :fails []
;  :rows [{:pass #t :score 92.9 :fails [] :params {:stride 0.2 :front 0.05}} ...]}
```

`sweep` takes the name, the options of the action, a grid (a name to the values to try, at most 48
combinations) and a function that writes the phases from one combination. With `:rigs` a combination passes
when it passes on every rig, and its score is the lowest of them; a fail is prefixed with its rig. The rows
come best first, so a failing sweep still shows what came closest and why.

`(action* "name" {options} (lambda () phases...))` is `defaction` with the name and the options evaluated, for
actions made in a loop or by a function of your own.

**A style of your own.** `(defstyle "name" {...})` lays your data over an existing style, so you write only
what differs. `(set! *style* "name")` puts it in force; the session keeps it.

```lisp
(defstyle "brisk" {:from "souls" :classes {:light {:frames {:windup [4 8] :recover [8 12]}}}})
(defaction my_jab (:style "brisk" :class "light") (archetype "thrust"))
(check my_jab)
; {:pass #t :score 88.0 :fails [] :hints [...] :frames 33 :numbers {...}
;  :events [[7 "hit_on"] [11 "hit_off"] [24 "cancel_ok"]]}
```

`(style-data "souls")` shows everything a style holds: `:classes` (for each class `:frames`, phase to `[low
high]`, and `:turn :sink :stride :shift :hop :feel`), `:ease` (phase to ease), `:events` (for a phase: `:start`, `:at` its arrival, `:after` it, and `:chain`,
fired at its arrival when another hit follows), `:kinds`, `:needs`,
`:off-balance`, `:stance` (`:one` and `:two`: role to target), `:lift`, `:base` (the pose file the stance is
laid over; it must be the same left and right), `:enforce` (`#f` turns the bands into notes) and `:why` (the
sentence each band's error gives). `(styles)` lists the styles.

### 3.8 Rigs for acting: `kata_m` and `kata_f`

Two rigs are made for acting practice: `kata_m` (a man, 1.80 m) and `kata_f` (a woman, 1.68 m). Each has 143
bones, about what a character in a large game carries: a spine of six joints, a neck of two, collar bones and
shoulder blades, twist rings round the arms and legs, hands with a bone in the palm and three in every finger,
feet with toes, and a screen where a face would be, with eyes, lids, brows and a mouth that move. Everything
in Part 3 works on them. Name the rig in the clip or the action:

```lisp
(defclip my_look "a look to the left and back" (:rig "kata_f" :length 40)
  (beat 0 (gaze 0 0))
  (after 12 "aside" (gaze 0.6 0))
  (after 20 "back" (gaze 0 0)))
(defaction my_kata_cut (:class "medium" :rig "kata_m") (archetype "slash"))
```

`(set! *rig* "kata_m")` makes it the rig of everything that follows and names none.

**What moves by itself.** You write the same few targets as on the mannequin (hips, chest, head, hands, feet).
The engine spreads them over the extra joints, so the body is not stiff where you wrote nothing:

| Roles | What they are | What moves them |
|---|---|---|
| `spine`, `spine.2` to `spine.5`, `chest` | six joints up the spine | a chest target: the waist takes most of a bend, the ribs most of a twist, and the turn reaches each joint a little later than the one below (the feel key `flow`, in frames a joint) |
| `neck`, `neck.2`, `head` | the neck's two joints and the head | a head target or a look: the neck takes a little under half, the head arrives last |
| `clavicle.L` `clavicle.R` | collar bones | a shoulder rises as its hand's goal rises and comes forward as it reaches |
| `toe.L` `toe.R` | the ball of each foot, where the toes hang | the toes lie flat on the floor when the heel lifts |
| `twist.upperarm.1-2`, `twist.forearm.1-3`, `twist.thigh.1-2`, `twist.shin.1-2`, `scapula`, `deltoid`, `pec`, `glute`, `patella`, each `.L` and `.R` | helper bones: rings round a limb, the shoulder blade and the cap over the shoulder, the chest and the seat, the kneecap | the rig file's `drivers`: a forearm ring turns with the hand part of the way, the cap over a shoulder goes half way with the arm, a kneecap stays over the bend |

**What only you move.** Every bone has a role, and any role takes a turn of your own, in degrees about the
figure's left (x), up (y) and forward (z) axes: `(target "spine.3" :offset_deg [0 0 6])`. On a bone that moves by
itself your turn is added on top; a collar bone you turn yourself is left to you for the whole clip.

| Roles | What they are | The word for them |
|---|---|---|
| `digit.<finger>.<joint>.<side>` | fingers: `thumb index middle ring pinky`; joint `0` is the bone in the palm, `1` to `3` the finger (the thumb has `1` to `3`) | `(fingers ...)` turns 1 to 3 |
| `toes.<big index middle ring pinky>.<1 2>.<side>` | the single toes | a target of your own |
| `ear.L` `ear.R` | the pods on the head | a target of your own |
| `eye`; `lid.in` `lid.mid` `lid.out`; `lid.low.in` `lid.low.mid` `lid.low.out`; `brow.in` `brow.mid` `brow.out`; `mouth`; `lip.up` `lip.low` (each with `.L` and `.R`; the lips also without a side, for their middle); `jaw` | the screen face: 29 bones | `(face ...)`, `(gaze ...)`, `(lids ...)` |

That is the range of the tool: one line makes a whole action that moves 143 bones sensibly, and the same clip
can be finished by hand down to a single toe or the inner end of one brow, beat by beat.

**The words.** All go inside a beat or a phase, like `hands` and `torso`.

| Word | Does | Notes |
|---|---|---|
| `(face "smile")` `(face "smile" 0.5)` `(face "angry" 0.4 "smirk" 0.6)` | sets the WHOLE face at this beat: a named face at full strength or at the strength after it; several names add up | what you leave out is neutral: `(face)` alone clears the face |
| `(face :smile 0.5 :brows 0.3 :gaze [0.4 0])` | the same, part by part | a part by name replaces what the named faces said for it |
| `(gaze x y)` | moves the eyes only, each number from -1 to 1 | +x toward the figure's left, +y up; `(gaze 0)` looks ahead |
| `(lids v)` | moves the upper lids only: -1 closed, 0 as they rest, 1 wide open | a blink in the middle of any face |
| `(fingers "R" "fist")` `(fingers "both" "open")` | the shape of a hand: `relax open flat fist grip point pinch claw` | the side is `"L"`, `"R"` or `"both"` |
| `(fingers "L" :curl [0.5 1 1 1 1] :spread 0.2)` | the same by numbers: a curl for thumb, index, middle, ring and little finger, or one number for all | 0 is the resting finger, 1 fully closed, down to -0.2 straightens it; the spread goes from -1 to 1 |
| `(faces)` | lists the named faces with their parts | `neutral smile grin sad angry surprised afraid disgust smirk skeptical sleepy focus pain blink wink say-a say-o say-e` |

**The parts of a face**, each from -1 to 1:

| Part | At 1 | At -1 |
|---|---|---|
| `brows` | both brows up | both down |
| `brow-in`, `brow-out` | that end of each brow up | that end down (`brow-in` -1 is a frown of anger, +1 of sorrow) |
| `arch` | the middle of each brow up | the middle down |
| `lids` | eyes wide open | eyes closed |
| `slant` | the lids' inner ends come down: a hard eye | the outer ends come down: a sad eye |
| `squint` | the lower lids rise, most in the middle (a smile reaches the eyes; pain; a hard look) | nothing (0 is the least) |
| `smile` | the mouth's corners up and a little out | the corners down |
| `wide` | the corners apart | the corners together: a pucker |
| `lip` | the upper lip rises: a sneer, disgust | it lowers |
| `open` | the jaw drops (0 to 1); the lower lip and, part of the way, the corners go with it | nothing |
| `pout` | the lower lip rises | it lowers |

Every part but `open` and `pout` can be said for one side: add `-l` or `-r`, for the figure's own left or
right. `(face :smile-l 0.8)` is a smirk; `(face "smile" :lids-r -1)` a wink; `(face :lip-l 1)` a one-sided sneer.

**How the screen works**, so you can go under the words. Each piece of the face is a small flat shape on the
screen, moved by bones that sit 9 cm behind it. One degree therefore slides a point 1.6 mm along the screen:
`+x` down, `+y` toward the figure's left. A brow and each lid have three bones (inner end, middle, outer end),
so an edge can slant and arch; the mouth has a bone at each corner and three along each lip, and the lower lip
hangs on the jaw. `face` writes these turns as `offset_deg` targets, and you can write them yourself:
`(target "brow.in.L" :offset_deg [-3 0 0])` raises the inner end of the left brow by 5 mm. A whole blink is a
turn of 12 degrees; nothing on the face needs more.

**Seeing it.** On these rigs every sheet has a row of FACE cells, one for each frame of the strip, taken by a
camera that stays in front of the head. `(pose ...)` gets a FACE picture beside its three views, and the GIF a
fourth panel. In the engine window, `(engine "anim.play" {:name "partner" :follow {:dist 0.5 :height 1.56 :look 1.55}})`
holds the camera in front of a playing figure's face; `{:name "partner" :follow #f}` lets it go.

**Timing a face** (frames at 30 a second). These are the lengths that read as alive:

| What | Frames |
|---|---|
| a blink | 2 to close, 3 to open |
| the eyes darting to a new place | 2 |
| a flash of feeling that is then hidden | 3 in, 3 to 6 held, 4 to 8 out |
| a feeling that is shown | 6 to 10 in, held as long as the scene wants |
| eyes first, then the head, then the body | the eyes lead the head by 2 to 4 frames |

**A worked example.** A doubt crosses a face: a look aside, one brow, a blink, half a smile and a pointing
finger. The body keeps a little life (a weight shift, breathing), because the check wants the body to move;
the face, the fingers and the helper bones may rest or move as the scene wants.

```lisp
(defclip my_doubt "a doubt crosses the face: a look aside, one brow, a blink, half a smile and a pointing finger"
  (:rig "kata_f" :length 84 :units "leg" :balance "dynamic")
  (beat 0 "calm" :pose "idle" (ready-pose) (face) (gaze 0 0) (fingers "both" "relax"))
  (after 10 "notice" :ease "out" (gaze 0.7 0.1) (face :brows-l 0.5))
  (after 6 "doubt" (face "skeptical" 0.9 :gaze [0.7 0.1]) (weight "main" 0.03) (sink 0.03) (torso -8))
  (after 16 "hold" (face "skeptical" 0.9))
  (after 3 "shut" (lids -1))
  (after 3 "open" (lids 0) (gaze 0 0))
  (after 12 "smirk" (face "smirk" 0.9) (fingers "R" "point") (weight "off" 0.02) (torso 6))
  (after 22 "calm2" (face) (fingers "both" "relax") (weight "center") (sink 0) (torso 0))
  (layer breathe :amount 0.6))
(check my_doubt)
; {:pass #t :score 100.0 :fails [] :hints [] ...}
(sheet my_doubt)                                      ; the face row shows the twelve frames of the strip
```

`examples/kata_show.lisp` is a whole scene made of these words: the man attacks with the effort on his face,
the woman answers each blow with her face, her hands and her weight.

**A foot that is only "planted" stands on the floor.** A figure that stands and acts, without steps, needs
only `(planted foot.L foot.R)` in its beats: each foot is held on the floor under it, and the knees bend as
the hips sink.

**What is not tuned yet on these rigs.** One-handed actions of every shape pass the check on both, and so do
most two-handed ones. The heavy and colossal two-handed cuts and overheads can still fail on a joint limit of
the other arm: their grips were found on the mannequin, whose shoulders are half a metre apart, and on narrower
shoulders that arm is cramped in the wind-up. `defaction` already brings the hands closer on a narrower rig;
the rest is a `sweep` over the grip (`(hands dir reach :grip [x y z])`) with `:rigs ["kata_m" "kata_f"]`.

**The rigs are made from numbers.** `py -3 tools/kata/make_kata.py` writes both model files
(`assets/characters/kata_m.glb`, `kata_f.glb`) and both rig files. To change a figure (a longer forearm, a
wider jaw, another colour, one more ring on a limb), change its table in that file and run it again; the
engine reads the new files at the next check.

### 3.9 KATA: weight, targets, hands, gait, anatomy

KATA is the part of the Animation Kit that gives a figure weight, lets a few targets fill in the whole body,
closes its hands on things, walks it with a steered gait, and holds all of it to a human anatomy. These words
steer the five while the figure moves. Each one is a small message: it sets a target, a number or an intent
and comes back at once with what the engine understood. `engine/ea_kata/KATA.md` is the contract, with every
engine method behind the words.

Three things are shared by all of them.

- **The figure.** `(figure "hero" :rig "kata_m" :at [21.5 2.0 32.5])` puts a standing figure in the world and
  makes it the current figure, `*figure*`; `(figure "hero")` only chooses one that is already there. Every
  word acts on the current figure, or on the one named by a string in the first place:
  `(physics "fighter" :on)`. With no figure chosen a word fails and says to choose one. `*figure*` is a
  setting, so the session keeps it from one run of `goal` to the next.
- **A bone** is a keyword, `:r-hand :l-hand :r-foot :l-foot :pelvis :chest :head :spine :neck`, or a joint,
  `:r-shoulder :r-elbow :r-wrist :r-hip :r-knee :r-ankle` (and the same with `l-`). `:hand-r` and
  `:right-hand` mean `:r-hand`. A kit role as a string, `"hand.R"`, works too.
- **A place** says its unit. `(pos x y z)` is CENTIMETRES in the figure's own space (the origin on the floor
  under its pelvis, x to its left, y up, z the way it faces). `(world x y z)` is metres in the world.
  `(bone-of "partner" :head)` is another figure's bone, followed as it moves. A prop is the place of its grip.
  Bare numbers are refused where a place is wanted. Every reply repeats the place in world metres, so a wrong
  unit or axis shows at once.

```lisp
(figure "hero" :rig "kata_m" :at [21.5 2.0 32.5])   ; a standing figure, and the current one from here on
(figure "hero")                                      ; only chooses a figure that is already there
(figure)                                             ; -> {:figure "hero" :rig "kata_m"}
```

**Weight.** `(physics :on)` gives the figure a body with mass: muscles carry it, the floor pushes back, a
shove has to be caught. `:assist` is a helper spring on the pelvis, capped at that share of the body's weight;
`physics-state` always says how much of it was used, and whether the figure has fallen.

```lisp
(physics :on :assist 0.15 :show #t)     ; :show draws the centre of mass, the support and the floor forces
(push :chest [0 0 -40])                 ; a shove: 40 newton-seconds backward on the chest
(physics-state)                         ; -> {:on #t :mass_kg 78.0 :com [...] :support {...} :assist_pct 1.6 :fallen #f ...}
(physics-reset)                         ; stands a fallen figure up again
```

The physics can be run backward. `physics-grad` replays the last frames and gives the exact slope of the
error for every muscle setting asked for: how the loss changes when the setting is doubled (negative: raise
it). `auto-tune` asks for the slopes, runs a gradient rule on every setting, writes each change as a
`joint-mod` form (code that is also data), evaluates it, and goes round again. It ends on the best state it
saw, so it never leaves the muscles worse than it found them. A rule is a Lisp function; `descend` is the
built-in one: new = value * exp(-rate * clamp(slope / scale, -1, 1)), where the rate is the setting
`*grad-rate*` (0.35) and the scale is `*grad-scale*`, which `auto-tune` sets to the loss of each round.

```lisp
(physics-grad :joints [:r-knee :l-knee] :wrt [:kp :kd] :frames 60)
;; -> {:loss 0.041 :parts {:track .. :effort .. :smooth ..} :grad {"shin.R" {:kp -0.02 :kd 0.006} ..} :values {..}}
(joint-mod "hero" "muscle.shin.R" :role "shin.R" :mode "muscle" :kp 420 :kd 38)    ; one muscle, by hand
(joint-mod "hero" "limit.shin.R" :role :r-knee :mode "limit" :range [0 140])       ; one joint's range
(defgrad-rule careful (role param value slope)
  (* value (exp (* -0.3 (max -1 (min 1 slope))))))
(auto-tune :joints :all :wrt [:kp :kd] :rounds 4 :rule 'careful)
(auto-tune :rounds 8 :save #t)          ; with 'descend; :save gives the forms to the RIG and writes its file
;; -> {:before 0.041 :after 0.007 :rounds 8 :file "assets/muscles/kata_m.lisp"
;;     :forms ((joint-mod "kata_m" "muscle.shin.R" :role "shin.R" :mode "muscle" :kp 591.0 :kd 31.4) ..)}
(muscles)                               ; the whole table; (muscles-save) writes it, (muscles-load) reads it back
```

**Targets.** `inpaint-target` says where one bone must be and when, and the engine fills in the rest of the
body: it reaches, leans or steps. With physics off the figure is moved there directly; with physics on its
muscles carry it there. A target stays until it is released, unless `:hold` says otherwise.

```lisp
(inpaint-target :r-hand (pos 120 80 40) :frame-window 15 :lead-bone :pelvis)   ; there in 15 frames, the pelvis leads
(inpaint-target :l-foot (pos 30 0 60) :frame-window 40 :hold 0)                ; touch the place and let go
(inpaint-lock :l-hand)                  ; hold it where it is now
(inpaint-targets)                       ; what is held or reached for, each with its live error
(inpaint-release :r-hand)               ; lets one go
(inpaint-release)                       ; lets all go
```

**Hands.** A prop is a simple surface (`cylinder`, `capsule`, `box`, `ball`, in metres), in a hand or
standing in the world, and `defprop` defines its name as its place. `hand-intent` tells a hand what to do:
close on a prop (the fingers stop where they meet it, the palm cups to it), take a form, or let go.
`hand-state` says how many pads touch, how hard the grip is and whether it holds.

```lisp
(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand :mass 1.2)       ; a handle that rides in the right hand
(defprop rail (cylinder :r 0.02 :len 1.2) :at (world 22.0 3.0 33.0) :along [1 0 0])
(hand-intent :right :grip-surface prop-sword :tension 0.85 :cascade-lag 3)
(hand-intent :left :grip-surface rail)  ; a prop in the world: the fingers close on its shape where the hand is (see below)
(hand-state :right)                     ; -> {:side "right" :intent "grip" :state "holding" :contacts 15 :grip_n 375.0 :holds #t ...}
(hand-intent :left :release #t)
(hand-intent :left :form 'fist :tension 0.6)
(props)                                 ; the props there are; (props :off rail) takes one away
```

The hand solver works on the rig's own finger bones, so the rig needs them (kata_m and kata_f have them; the
mannequin says it has none). Not wired into the engine yet: a grip on a prop that stands in the world, or
that rides in the other hand, does not send the arm to the prop. The fingers close on its shape where the
hand is and the reply's `:note` says so; bring the hand there with `inpaint-target` first.

**Gait.** `steer-phase` steers a walking figure by pace, path and style, and the stride morphs into the new
gait without a restart. A style is a point in a space of eight numbers, so a mix of styles is a style too,
and `defstyle` with a bare name and numbers makes a new one. (`defstyle` with a string and a map still makes
an ACTION style for `defaction`, and `(styles)` still lists those; the gait styles are `(styles :gait)`.)

```lisp
(steer-phase :pace 0.7 :style-vector 'exhausted :turn-arc 45.0)     ; a brisk, tired walk that bends left
(steer-phase :pace 0.35 :style-vector {"exhausted" 0.6 "proud" 0.4} :toward (world 30 2 40) :blend 30)
(defstyle weary :slump 0.7 :cadence -0.25 :lift -0.5 :sway 0.4 :arms -0.6 :droop 0.6)
(steer-phase :style-vector 'weary)
(phase-state)                           ; -> {:on #t :phase 0.37 :pace 0.35 :speed_mps .. :style {"weary" 1.0} :brain "net" ...}
(styles :gait)                          ; the named gait styles and their eight numbers
(steer-phase :pace 0)                   ; come to a stand
(steer-phase :off #t)                   ; back to its clip
```

The gait model walks the figure unless the phase network is asked for: `(steer-phase :brain 'net)` lets the
network give the pose (it has learned the gait model's walk and run; the gait model keeps the path and the
planted feet), `(steer-phase :brain 'model)` goes back, and `phase-state` says which one is walking. A change
of speed is never faster than a body can make it, whatever `:blend` says. Told to stand with nothing said
about turning, the figure stops turning too; `(steer-phase :pace 0 :turn-arc 40)` turns it on the spot. With
`(physics :on)` the physics body walks the gait on its own muscles: it has been shown to do that up to an
everyday walk (pace 0.5), and the reply's `:note` warns above that. Not wired into the engine yet: `:toward`
(the engine says so).

**Anatomy.** `skel` is the figure's body as the anatomy sees it: its stature and mass, its segments, and
each joint's kind, axis, range and strength. An elbow or a knee is a hinge, and no joint leaves its range.
What a `joint-mod` ADDS to a clip is held to that every frame; the clip itself is the animator's and is never
changed. `anat-check` asks what the anatomy would make of a `joint-mod` without giving it, and every
`joint-mod` carries the same answer in its reply, under `:anat`.

```lisp
(skel :stature)                         ; read one number (1.81168 for kata_m); (skel) gives the whole body
(skel :joint :r-elbow)                  ; -> {:role "forearm.R" :kind "hinge" :axis [-1.0 0.0 0.0] :range [0.0 150.0] :strength_nm 71.0}
(skel-fit)                              ; how the rig's proportions sit against a person of that stature: {:score 1.0 :notes []}
(anat-check '(joint-mod "hero" "bad" :role "forearm.R" :mode "rotate" :deg [0 0 25]))
;; -> {:ok #f :why "forearm.R is a hinge: it bends about one axis only; this asks 6 degrees of side bend or twist"
;;     :hint "bend it about its own axis only (0 to 150 degrees), or turn the hand instead"
;;     :clamped [{:role "forearm.R" :over_deg 5.8}]}
(joint-mod "hero" "limit.shin.R" :role "shin.R" :mode "limit" :range [0 120])   ; narrow one joint of the physics body
```

Not wired into the engine yet (each says so when it is tried): writing a body number (`(skel :stature 1.75)`),
narrowing a joint through `skel :joint` (the `joint-mod` above does it), `mano` and `export-clip`.

**The clock, for a recording.** With the clock on manual the figures move only when they are told to, so
every recorded frame is exactly as long as the one before.

```lisp
(anim-clock :manual #t)                 ; figures stop following real time
(anim-step 1/30)                        ; every figure moves on by exactly that much, in seconds
(anim-clock :manual #f)
```

## Part 4. The listener program `goal`

`goal` runs beside the engine and talks to the port the engine already has. It changes nothing in the engine.

```text
goal                          an interactive prompt
goal -e "(form) ..."          evaluate; print the last value as ONE line of JSON; exit
goal file.lisp ...            run files
some-program | goal           evaluate standard input, form by form
```

| Option | Meaning |
|---|---|
| `--port N` | the engine's port. Default 47800, or the variable `GOAL_PORT` |
| `--wait S` | keep trying to reach the engine for S seconds (default 0: one try) |
| `--timeout S` | how long one engine call may take |
| `--headless EXE` | no running engine: run `worldplanner.exe`'s one-shot forms for `rig.*`, `anim.*` and `animator.*` calls (everything except `anim.play`) |
| `--assets DIR` | the asset root for `--headless` |
| `--steps N` | the step budget of one form (default 20000000) |
| `--session FILE` | where definitions are kept (default `.goal/session.lisp`) |
| `--no-session` | neither load nor save a session |
| `--reset` | forget the session and exit |
| `--full` | with `-e`: print the whole value however large |
| `--lisp` | with `-e`: print the value as Lisp text, not JSON |

### 4.1 `-e`: the form an agent uses

- stdout is exactly ONE line of JSON. On success, the last value. On failure,
  `{"error": {"kind": ..., "message": ..., "hint": ..., "line": ..., "col": ..., "code": ..., "method": ...}}`.
- Text printed by the form (`print`, `format #t`) goes to stderr.
- Exit code 0: a value was printed. 1: the form failed. 2: the engine could not be reached (kinds `no-server`
  `gone` `timeout` `bad-reply` `io`), or the command line is wrong. This is `wpctl`'s contract. 2 is also
  the code when the form worked but the session file could not be written: the value is printed all the
  same, and stderr says why, so a definition that will not be there next time never looks like a clean run.
- A value whose JSON is longer than 65536 bytes is written to `last-value.json` in the session file's folder
  (`.goal/` unless `--session` moved it; the system's temp folder with `--no-session`) and described instead:
  `{"too_big": true, "bytes": N, "file": "...", "value": {"kind": "list", "length": 30000}}`. Ask for the part
  you need, `(-> value key)`, or pass `--full`.
- A value with no JSON form is printed as a string: a function is `"#<function name>"`.

### 4.2 The session: definitions that stay

Every form that works may define things. After each one, `goal` writes your global variables to the session
file as readable Lisp, and every start loads that file. So `goal -e "(defun f ...)"` now and `goal -e "(f 3)"`
an hour later is one conversation, with no server in between.

- A function or macro is kept exactly as you wrote it, comments included.
- Data is kept as data: `(define who '{:pong #t ...})`. Loading the session calls nothing in the engine, so a
  value that came from the engine is not fetched again. A clip or a move is data too.
- A setting you or a word changed is kept the same way (`*rig*`, `*saved*`, `*live*`, `*clip-notes*`). That is
  why a clip's notes (3.2) come back in the report of a later run, and why `save` still knows which clip
  files are yours.
- A state (`defstate`) is kept as you wrote it when each handler is written in place as a `(behavior ...)`;
  any other state (one loaded from a file, or changed with `set!`) is written out from its value.
- A value that cannot be written down is not saved: a function made inside another function (it holds
  private variables), or data that contains one. `goal` says so on stderr when it happens, and the file says
  so in a comment, so the next run misses the name loudly instead of having an old version of it.
- Several `goal` runs may share one session, for example a prompt left open while an agent runs `goal -e`.
  Every save reads the file again, under a lock (`.goal/session.lock`), and lays only this run's own changes
  over it, so no run loses another's definitions. What another run defined is in the FILE at once; a prompt
  that is already open has it from its next start. One name that two overlapping runs BOTH changed keeps
  the value of the run that saved last; that holds for a setting such as `*clip-notes*` too.
- Comment lines you write into the file stay with the definition under them.
- `(forget 'name)` removes one definition. `goal --reset` clears everything. The file is yours to edit; a file
  that no longer reads is left untouched and that run keeps no session.
- `.goal/` gets a `.gitignore` of `*`, so a session is never committed by accident.

### 4.3 The prompt

```text
g> (lt)
{:engine "0.1.0" :api 1 :map "maps/platform" :state "editor" :frame 5120 :ready #t :busy nil}
g> (defclip hi (:units "leg")
..   (beat 0 :pose "idle"))
{:defined "hi" :kind "clip" :rig "mannequin" :beats 1}
```

A form may run over several lines; the prompt changes to `..` until the brackets close. Values are shown as
Lisp. An error shows its kind, place, message and hint, and the prompt carries on.

| Word | Meaning |
|---|---|
| `(lt)` | listen to target: who the engine is and what it is doing |
| `(tick)` `(tick n)` | run the processes (5.2) for one frame, or n |
| `(load "file.lisp")` `(ml "file.lisp")` | evaluate a file (`ml` is GOAL's name for it). The file's forms count against the step budget of the form that loads it, and files may load files 16 deep |
| `(status)` or `(:status)` | what this listener talks to, where the session is, which names are yours |
| `(forget 'name)` | remove one of your definitions |
| `(engine-load "file.lisp")` | has the ENGINE evaluate a file (5.1): what it defines and the processes it spawns live there until the engine quits. Returns the engine's reply, `{:value ...}` |
| `(help)` `(help 'word)` `(apropos "text")` | the words that exist |
| `(e)` `(exit)` `(quit)` | leave |

---

## Part 5. Inside the engine: `goal.eval`, processes and states

### 5.1 `goal.eval`

The engine's agent port has one method that runs this same Lisp inside the engine itself:

```text
wpctl goal.eval '{"code": "(+ 1 2)"}'
{"id":1,"jsonrpc":"2.0","result":{"value":3}}
```

| Param | Meaning |
|---|---|
| `code` | the Lisp text. Every form in it is evaluated; the reply holds the value of the last one |
| `steps` | the step budget of each form. Default 2000000: inside the engine a form runs within ONE frame, so the default is a tenth of the listener's |
| `reset` | `true` throws the Lisp world away first. With no `code` it does only that and answers `{"reset": true}` |

The reply is `{"value": ...}`, with `"printed": "text"` added when the code printed something. A value with no
JSON form (a function) is given as text.

An error is an ordinary JSON-RPC error. Its message is `[kind] line L, col C: text` and its hint is the Lisp
error's hint. The code is -32602, or the engine's own code when an engine method called from the Lisp failed.
A value nested deeper than 127 levels cannot be sent as JSON: the call then fails with `[limit] the value is
nested too deep` (it never answers `null`), and the same holds for the params of an engine method called from
the Lisp.

```text
wpctl goal.eval '{"code": "(car 5)"}'
{"error":{"code":-32602,"data":{"hint":""},"message":"[type] line 1, col 1: car needs a list or a vector, got an int 5"},"id":1,"jsonrpc":"2.0"}
```

What is the same as at the `goal` prompt: the whole language (Part 1), the bridge (every engine method is a
function, Part 2) and the vocabulary (Part 3).

What is different:

- **The world lives in the engine.** What one call defines, the next call can use, from any client, until
  the engine quits or a call says `reset`. Nothing is written to a session file.
- **A form runs inside one frame.** Engine methods called from it run in that same frame, one after another,
  with nothing else in between. Methods that need several frames are refused with kind `unsupported` and a
  message that says so: `engine.wait_ready`, `script.run`, `edit.undo`, `edit.redo`, `map.save`,
  `player.input`, `look.compare`, `game.wait_state`, `craft.sheet`, and the captures. Call those from outside.
- **No reply cap inside.** A reply an engine method gives to the Lisp is not limited. The reply of
  `goal.eval` itself is: pass `"limit"` with it, as with any method.
- **`play` waits by a process there, on an engine without the fix.** The swap that works round the
  first-character fault of older engine builds (3.4) needs frames to pass, and inside one form none do. So
  inside such an engine `play` answers at once and a small process of its own does the swap 60 frames later,
  with whatever that player is to show by then, at the place and on the rig the character was spawned with;
  `(stop)` calls it off. For that second `(processes)` shows it as `%swap-later-N`. An engine that has the
  fix is not swapped, and no such process appears.
- **If the Lisp itself faults** (a fault in this crate, not in your code), the call answers an `internal`
  error, a fresh Lisp world is started and what was defined before is gone. The engine carries on.
- It costs the engine nothing until the first `goal.eval`: the Lisp is started by that call.

From the `goal` prompt, code is sent into the engine like any other call, and `(engine-load "file.lisp")`
sends a whole file: its forms are evaluated inside the engine, and the reply is that of `goal.eval`.
`examples/duel.lisp` in this crate is such a file: a fighter that lives in the engine window, stands in its
stance, and goes through four actions made with `defaction` (3.7), driven by a process with two states (5.2)
that listens for the clips' own events. `str` turns a quoted form into its text, which saves escaping the
quotes:

```text
g> (goal.eval :code "(define hits 0)")
{:value 0}
g> (goal.eval :code (str '(begin (set! hits (+ hits 1)) hits)))
{:value 1}
```

When to use which: `goal` outside for everyday work (the session file, `load`, captures, methods that span
frames); `goal.eval` when many engine calls must happen within one frame, or when another program already
talks to the port with `wpctl` and wants a Lisp there; and for processes (5.2), which run frame by frame.

### 5.2 Processes and states

GOAL's way to write behaviour that lasts many frames so that it reads from top to bottom. A PROCESS is a small
program that lives over many frames. It is always in one STATE, and `(go other-state)` moves it to another.

```lisp
(defstate door-closed (door)
  :event (behavior (proc argc message block)
           (case message
             (('open) (go door-open (-> block param 0)))
             (else #f)))
  :code (behavior ()
          (loop (suspend))))

(defstate door-open (door)
  :enter (behavior (seconds) (set! (-> self timer) (* seconds 60)))
  :code (behavior (seconds)
          (while (> (-> self timer) 0)
            (-! (-> self timer) 1)
            (suspend))
          (go door-closed)))

(define door (process-spawn door-closed))
```

`(send-event door 'open 2)` then opens the door for two seconds of frames, after which it closes by itself.

| Word | Meaning |
|---|---|
| `(defstate name (type) :event f :enter f :exit f :trans f :code f :post f)` | defines the global `name` as a state. Any subset of the six handlers, in any order. The `(type)` list is a label, as in GOAL |
| `(behavior (arg...) body...)` | a handler: a function in which `self` is the process |
| `(process-spawn state arg...)` | a new process. Nothing of the state runs yet: it is entered on the next frame. Gives the process, `{:process pid :name "state-pid"}` |
| `(go state arg...)` | inside a process: change state (rules below) |
| `(suspend)` | inside `:code`: stop here until the next frame. Every local variable is kept |
| `(send-event proc 'message arg...)` | calls the `:event` handler of the process's state NOW and gives its result; `#f` when the process is gone, when its state has no `:event`, or when the handler failed (that process is then stopped) |
| `(go-process proc state arg...)` | makes another process change state, when it next runs |
| `(deactivate proc)` `(deactivate)` | ends a process (with no argument: the one that is running): the `finally` parts its code is inside run, then its state's `:exit`. A process that ends itself does not carry on with the handler it was in |
| `(processes)` | the live ones: `[{:process :name :state :status :frames} ...]` |
| `(process-alive? proc)` | `#t` while it exists |
| `(process-errors)` | why processes were stopped since the last call |
| `self` | inside a handler: the process, a map. `(set! (-> self timer) 0)` keeps a value in it for later frames and other handlers. It starts with `:pid`, `:name`, `:state`, `:frames`; outside a process `self` is `nil` |

The six handlers of a state:

| Handler | Receives | Runs |
|---|---|---|
| `:enter` | the arguments of the `go` or `process-spawn` | once, when the process comes into the state |
| `:code` | the same arguments | the body. A coroutine: it runs until its next `(suspend)`, and carries on from there next frame. When it RETURNS the process ends, so a state that should live loops, or ends with a `go` |
| `:trans` | nothing | at the start of every frame (and once right after `:enter`). The place for "should I leave this state?" |
| `:post` | nothing | at the end of every frame |
| `:exit` | nothing | when the state is left, also when the process ends |
| `:event` | `(proc argc message block)`: the sender (or `#f`), the number of arguments, the message, and a map whose `param` is the vector of arguments: `(-> block param 0)` | whenever `send-event` is called |

**One frame.** For each process, in the order they were spawned: `:trans`, then a slice of `:code` up to its
next `(suspend)`, then `:post`. This is the order of the original kernel.

**`go`**, as in the original kernel:

- From `:code` or `:enter` it never returns. The old code is dropped (the forms after the `go` do not run),
  the old state's `:exit` runs, then the new state's `:enter` with the arguments, its `:trans` once, and its
  `:code` up to the first `(suspend)`, all in the same frame.
- From `:trans` the rest of that handler is abandoned and the change is made by the same frame's code slice.
- From `:post` and from `:event` the handler finishes normally and the change is made when the process next
  runs its code. `go-process` works the same way from outside.
- From `:exit`, and from a `finally` part that runs because the code is being left, `go` is an error: the
  process is already on its way. That includes the `finally` part around the `go` itself: in
  `(try (go b) (finally (go c)))` the second `go` is reported as "this process is already leaving its
  state", and the process goes to `b`. A `go-process` that arrives while the old state is being left
  replaces the destination: the latest one wins, and the state it replaced is never entered.

**Leaving a `:code`.** Whatever leaves it (a `go`, a `deactivate`, another process ending this one, an error)
first runs the `finally` parts the code is inside, innermost first, and then the state's `:exit`. That holds
for code that is running and for code that waits at a `(suspend)`. No `catch` sees a `go` or a `deactivate`.
So a process can hold something safely:

```lisp
(defstate holding (thing)
  :code (behavior (what)
          (try
            (loop (suspend))
            (finally (print "let go of" what))))
  :exit (behavior () (print "left the state")))

(define holder (process-spawn holding "the door"))
(tick)
(deactivate holder)    ; prints: let go of the door, then: left the state
```

Two limits: a cleanup that itself calls `(suspend)` is left where it stands, and after a step-budget error
no `finally` runs (1.10); the state's `:exit` still does. A `defclip`, `defmove` or `pose` that a process
was in the middle of when its step allowance ran out is closed for it, as it is for a form at the prompt, so
nothing that runs next is written into it.

**A change that is under way always happens.** Once a `go` or a `deactivate` has been made, nothing in the
code that is being left can hold it back. No `catch` sees it. A `break` or a `return` in a `finally` part
does not call it off. A `finally` part that fails is reported in `(process-errors)`, as "failed in a finally
part of :code", and the change carries on: the `finally` parts further out run, then the `:exit`. No `catch`
further out gets that failure. All of this holds for code that is running and for code that waits at a
`(suspend)`.

**A definition is built in one go.** `(suspend)` inside a `defclip`, a `defmove` or a `pose` is an error at
that place, and the definition is closed: a definition that waited for a frame would stay open for whatever
runs in between. `(tick)` inside one is an error for the same reason. To change a clip over several frames,
define it again each time with new numbers; that is what the live link of `play` is for (3.4).

**Frames come from the host.** Inside the engine (`goal.eval`), the engine runs every process once per engine
frame by itself: a process spawned by one `goal.eval` call goes on running after the call has answered, and
each `(suspend)` is exactly one frame (on the engine's capture clock: one sixtieth of a second of game time,
on the frames where the world is ready). At the `goal` prompt nothing moves until you say so:

```text
g> (tick 60)
{:frames 60 :alive 1 :errors []}
```

`:errors` holds one line for everything that failed in those frames, and for what failed between frames since
the tick before (an `:event` handler run by a form, say).

A tick at the prompt is not an engine frame: the sixty frames above run one straight after the other, so the
engine calls of a process arrive back to back. To have a process run in the engine's own time, send it into
the engine with `goal.eval` (5.1).

**What cannot go wrong.** A handler that fails stops its process; the others carry on, and
`(process-errors)` (and, in the engine, the engine's log) says which process, which state, which handler and
why. That holds for an `:event` handler too: the process whose handler failed is stopped, and the process
that sent the event gets `#f` and carries on. (A form at the prompt that sent it gets the error itself.)

A process that is ended while one of its own handlers is still running (it ended itself from an `:event`
handler its code called, or another process ended it) is left at once by every handler it has running: no
more of its code runs, except its cleanups and its `:exit`.

**Steps.** All the handlers the frame runs for one process (`:enter`, `:trans`, `:code`, `:post`) share one
allowance of 200000 steps a frame, so a `:code` that forgets to `(suspend)` is stopped instead of freezing
the engine. Its `:exit` and its `finally` parts have a second allowance of the same size, so a process that
ran away can still tidy up. An `:event` handler has an allowance of its own, and what it uses is ALSO counted
against the process (or the form) that sent the event, so a loop of `send-event` cannot run for ever. At the
prompt, the frames that `(tick n)` runs are counted against the step budget of the form that asked for them.

Two states that `go` to each other without a `(suspend)` are stopped after 64 changes in one frame. At most
1024 processes may be alive.

**What is kept.** At the `goal` prompt a state is kept in the session: exactly as you wrote it when each
handler is written in place as a `(behavior ...)`, and written out from its value otherwise (a state loaded
from a file, or changed with `set!`). A state with a handler made inside another function has no written
form; `goal` says so when it is defined. Processes are not kept (they live inside one run of `goal`). Inside
the engine both live until the engine quits or `goal.eval` is given `reset`.

A process is the natural place for anything that must happen over time. This one plays three clips in a
row on one character, each for a second and a half, and then removes it. It uses `play` and `stop` rather
than `anim.play`, so it also works on an older engine build that has the first-character fault (3.4):

```lisp
(defstate greeting (npc)
  :code (behavior (clips)
          (dolist (c clips)
            (play c :name "npc" :blend 8)
            (dotimes (i 90) (suspend)))
          (stop "npc")))

(process-spawn greeting ["idle" "wave" "idle"])
```

Sent into the engine, it runs there in the engine's own time:

```text
g> (goal.eval :code (str '(defstate greeting (npc) :code (behavior (clips) ...))))
g> (goal.eval :code (str '(process-spawn greeting ["idle" "wave" "idle"])))
```

---

## Part 6. Where this differs from Naughty Dog's GOAL

GOAL was a compiler; this is an interpreter that drives an engine through its agent port. The forms keep
GOAL's names and meanings wherever GOAL had one. The differences, and the reason for each:

| Subject | Naughty Dog's GOAL | Here | Why |
|---|---|---|---|
| What runs the code | compiled to machine code, sent into the running game | interpreted, by `goal` beside the engine or by `goal.eval` inside it | no compiler to maintain; a mistake is an error message, never a crash of the engine |
| Types | static, with `(the type x)` casts and inline assembly | values carry their kind; a parameter may name one (`(x int)`), and it is checked at each call | checks without a type system to learn |
| False | only `#f`. `'()` is true and there is no nil | `#f` and `nil` are false; `'()`, `0`, `""` are true | `nil` is needed for JSON `null`, and "nothing" should not count as true |
| Integers | 64-bit, wrap round silently | 64-bit, overflow is an error | a wrapped frame count is a silent wrong answer |
| Floats | 32-bit, no exponent in the text | 64-bit, `1e-3` may be written | the engine's JSON numbers are 64-bit |
| `/` | two integers divide to an integer | exact when it can be, otherwise a float: `(/ 7 2)` is `3.5` | `(/ frames 2)` should not lose half a frame without saying so; `quotient` is the whole part |
| `lambda` | not a closure (it cannot keep the variables around it) | a real closure | callbacks and generators need it |
| Data | structures, arrays and pairs, shared by reference | lists, plus vectors `[ ]` and maps `{ }`, all VALUES: changing one variable's map never changes another's | no aliasing surprises; maps and vectors are JSON's objects and arrays |
| `->` | reads a field of a structure or an array element | the same reading on maps and sequences; a missing key is an error that lists the keys | a typo in a key is caught at once |
| `=` `eq?` | one operation: numbers in the kind of the first argument (so `(= 1 1.5)` is true), everything else by identity; strings and lists never compare equal by content | `=`, `eq?` and `equal?` all compare by content, numbers by value | with values there is no identity to compare, and `(= name "idle")` must work |
| `format` | `~A` prints a string WITH quotes, `~S` without | the same (the opposite of Common Lisp) | kept as GOAL has it |
| `let`, `until`, `case` | `let` binds in parallel; `until` runs its body first; `case` evaluates its keys | the same | kept as GOAL has it |
| Macros | written in GOOS, a separate small Scheme, not hygienic | written in the language itself, not hygienic, with `gensym` and `with-gensyms` | one language to learn |
| Named arguments | `&key`, written before each one | `&key` (once or before each), plus `&optional`, `&rest`, `&keys` | the engine's methods all take named params |
| Redefining a system word | allowed | refused, until `(unprotect! 'name)` | redefining `car` by accident breaks everything after it |
| Errors | the game stops in the debugger | `try` / `catch` / `finally`, `error`, `assert`; every error has a kind, a place and a hint | an agent must be able to recover and to read what went wrong |
| Endless loops | hang the game | every form has a step budget and a depth limit | an AI will write an endless loop sooner or later |
| Files, network, programs | reachable | not reachable from Lisp at all; the engine bridge is the only way out | a prompt that can do no harm outside the engine |
| The listener | `(lt)` connects to the game, `(ml "file")` builds and loads a file, `(mi)` rebuilds everything, `(r)` resets the game, `(e)` leaves | `(lt)` asks the engine who it is, `(ml "file")` loads a file, `(e)` leaves, `(:status)` reports; there is nothing to rebuild or reset | the same habits, without a build step |
| Definitions | live in the game until it restarts | kept in a session file between runs of `goal`; inside the engine they live until the engine quits | an agent works in many short calls |
| Processes and states | `defstate`, `go`, `suspend`, `send-event`, `process-spawn`, `deactivate`, `self`; every frame runs TRANS, CODE, POST for each process | the same words, the same frame order and the same rules for `go` (5.2). A state is a value (a map of handlers) and `self` is a map, not a typed structure; the processes are a flat list, not a tree; `:virtual` is accepted and ignored | the behaviour reads as it does in GOAL; types and a process tree are not needed to drive an engine |
| A handler that goes wrong | the game stops in the debugger; a loop without `suspend` hangs the frame | that process is stopped and reported and the others carry on; each process has a step allowance per frame | one bad behaviour must not freeze the engine |
| Leaving a state | `:exit` runs | the `finally` parts the code is inside run first, then `:exit`; `go` inside `:exit` is an error | cleanup that no `go` and no ending of the process can skip |
| Events | `send-event` runs the handler on the sender's stack; a fault there is the sender's | the handler runs as the receiving process; if it fails that process is stopped, and the sender gets `#f` | the blame stays with the process whose handler failed |
| `seek`, `seek!`, `lerp`, `lerp-scale`, `+!`, `1+`, `dotimes`, `countdown`, `block`, `return-from` | as named | the same names, the same argument order | kept as GOAL has it |
