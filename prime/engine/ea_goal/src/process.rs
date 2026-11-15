//! Processes and states: GOAL's `defstate`, `go`, `suspend`, `process-spawn`, `send-event`.
//! GOAL.md Part 5 is the contract.
//!
//! A process is a small program that lives over many frames. It is always in one STATE. A state has up
//! to six handlers: `:enter` and `:exit` run when the process comes into and leaves the state, `:trans`
//! runs at the start of every frame, `:code` is the body (a coroutine: `(suspend)` stops it until the
//! next frame, with every local variable kept), `:post` runs at the end of every frame, and `:event`
//! answers `send-event`. `(go other-state arg...)` changes state.
//!
//! One frame, per process, in the order the processes were spawned: TRANS, then a slice of CODE (up to
//! its next `suspend`), then POST. That order, and the rules for `go` below, are the ones of the
//! original kernel:
//!
//! - `go` from `:code` (or `:enter`) never returns: the old code is dropped, the old state's `:exit`
//!   runs, then the new state's `:enter`, its `:trans` once, and its `:code` up to the first `suspend`,
//!   all in the same frame.
//! - `go` from `:trans` abandons the rest of that handler; the change is made by this frame's code slice.
//! - `go` from `:post`, from `:event`, or `go-process` from outside is noted and returns; the change is
//!   made by the process's next code slice.
//! - A `:code` that returns ends the process (its state's `:exit` runs). A state that should live loops.
//! - Whatever leaves a `:code` (a `go`, a `deactivate`, the end of the process) first runs the `finally`
//!   parts that code is inside, innermost first, and then the state's `:exit`. That holds for code that
//!   is running and for code that waits at a `(suspend)`.
//! - A process told to end while one of its handlers is still running (it ended itself from an `:event`
//!   handler its own code called, or another process ended it) is left at once by every handler it has
//!   running; `:exit` runs when the last of them has been left.
//! - Steps: all the handlers of one process in one frame share one allowance (`DEFAULT_PROCESS_STEPS`);
//!   its `:exit` and cleanups have a second one of the same size. A handler called through `send-event`
//!   has an allowance of its own, and what it uses is also counted against whoever sent the event.
//!
//! Frames are counted by whoever hosts the Lisp: the engine calls `Interp::tick` once per frame; the
//! `goal` prompt has `(tick n)`.

use std::rc::Rc;

use crate::eval::{Machine, Outcome};
use crate::value::{Error, ErrorKind, MANY, Native, Pos, Symbol, Value, err_limit, err_type, err_value};
use crate::Interp;

/// Steps one handler of one process may take in one frame. Small on purpose: every process runs every
/// frame, and a frame is 16 ms.
pub const DEFAULT_PROCESS_STEPS: u64 = 200_000;
/// The most processes that may be alive at once.
pub const MAX_PROCESSES: usize = 1024;
/// The most state changes one process may make inside one frame (two states that `go` to each other).
const MAX_GOES_PER_FRAME: usize = 64;
/// How many process failures are remembered for `(process-errors)`.
const MAX_ERRORS: usize = 50;
/// How many failures one tick report can carry.
const MAX_FRAME_ERRORS: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    /// Spawned or told to `go`; the state is entered by the next code slice.
    Waiting,
    Suspended,
    Dead,
}

/// Which handler is running, for the rules of `go` and `suspend`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Where {
    Code,
    Enter,
    Exit,
    Trans,
    Post,
    Event,
    /// The `finally` parts of a `:code` that is being left.
    Cleanup,
}

impl Where {
    fn word(self) -> &'static str {
        match self {
            Where::Code => ":code",
            Where::Enter => ":enter",
            Where::Exit => ":exit",
            Where::Trans => ":trans",
            Where::Post => ":post",
            Where::Event => ":event",
            Where::Cleanup => "a finally part of :code",
        }
    }
}

struct Proc {
    pid: i64,
    /// The name it was spawned with (or the `:name` its `self` had when a handler last ended).
    name: Value,
    /// What `self` shows while a handler of this process runs: `{:pid :name :state :frames ...your fields}`.
    fields: Value,
    /// The state now in force (the map `defstate` made).
    state: Option<Value>,
    /// The `:code` coroutine.
    code: Option<Machine>,
    /// True when the coroutine stopped at a `(suspend)` (false when it has not run yet).
    parked: bool,
    status: Status,
    /// A `go` that has not been carried out yet: the state and its arguments.
    next: Option<(Value, Vec<Value>)>,
    frames: i64,
    /// Told to end while a handler of its own was still running: it ends once that handler is left.
    ending: bool,
    /// The `:exit` of the state now in force has run (or is running): it never runs a second time.
    exited: bool,
    /// A `go` that left its handler at once has been made and is not carried out yet: what still runs
    /// of that handler is cleanup, which may not choose another state.
    departing: bool,
}

/// The steps one process has used in the frame being run.
struct Turn {
    pid: i64,
    used: u64,
    /// Used by its `:exit` and its cleanups, which have an allowance of their own.
    leaving: u64,
}

/// Every process of one Lisp world.
#[derive(Default)]
pub(crate) struct Procs {
    list: Vec<Proc>,
    next_pid: i64,
    /// The processes whose handlers are running right now, innermost last (an `:event` handler runs
    /// inside the sender's handler).
    running: Vec<(i64, Where)>,
    errors: Vec<String>,
    /// Failures since the last tick report was made.
    frame_errors: Vec<String>,
    /// A handler was stopped by its step allowance, and the image has not tidied up after it yet.
    untidy: bool,
    /// The process whose turn it is in the frame being run.
    turn: Option<Turn>,
    /// Frames ticked so far.
    pub(crate) frame: i64,
    /// Steps one handler may take in a frame.
    pub(crate) steps: u64,
    /// True when the host program ticks (the engine): `(tick)` from Lisp is then refused.
    pub(crate) host_ticks: bool,
}

impl Procs {
    pub(crate) fn new() -> Procs {
        Procs { steps: DEFAULT_PROCESS_STEPS, ..Procs::default() }
    }
}

/// What one `tick` did.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TickReport {
    /// Processes that ran this frame.
    pub ran: usize,
    /// Processes alive after it.
    pub alive: usize,
    /// One line for each failure since the report before: a process that failed (it is stopped), or a
    /// cleanup that failed. That includes what failed between two frames (an `:event` handler run by a
    /// form, say), so a host that logs these lines misses nothing.
    pub errors: Vec<String>,
}

pub static NATIVES: &[Native] = &[
    Native::new("%make-state", "(%make-state 'name '(type) :code f ...)", "Internal: the state value defstate defines.", 2, MANY, make_state),
    Native::new("process-spawn", "(process-spawn state arg...)", "Starts a new process in a state. The state is entered (its :enter, then :code with the arguments) when the process first runs, on the next frame. Gives the process: {:process pid :name \"...\"}.", 1, MANY, process_spawn),
    Native::new("go", "(go state arg...)", "Inside a process: change to another state. From :code it never returns: the old code is dropped, :exit of the old state runs, then :enter, :trans and :code of the new one, in the same frame.", 1, MANY, go),
    Native::new("go-process", "(go-process proc state arg...)", "Makes another process change state. The change happens when that process next runs.", 2, MANY, go_process),
    Native::new("send-event", "(send-event proc 'message arg...)", "Calls the :event handler of the process's state right now and gives its result; #f when the process is gone or its state has no :event. The handler receives (sender argc message block); the arguments are (-> block param 0), (-> block param 1), ...", 2, MANY, send_event),
    Native::new("deactivate", "(deactivate proc) (deactivate)", "Ends a process (without an argument: the one that is running). Its state's :exit runs.", 0, 1, deactivate),
    Native::new("processes", "(processes)", "The processes that are alive: [{:process pid :name :state :status :frames} ...].", 0, 0, processes),
    Native::new("process-alive?", "(process-alive? proc)", "True while the process exists.", 1, 1, process_alive),
    Native::new("process-errors", "(process-errors)", "The failures of processes since the last call, oldest first. A process that fails is stopped.", 0, 0, process_errors),
    Native::new("%host-ticks?", "(%host-ticks?)", "Internal: #t when the host program runs the processes itself, once per frame of its own (inside the engine).", 0, 0, |it, _| Ok(Value::Bool(it.procs.host_ticks))),
    Native::new("tick", "(tick) (tick n)", "Runs every process for one frame (or n frames): for each, :trans, then :code up to its next (suspend), then :post. Gives {:frames n :alive k :errors [...]}. Inside the engine the engine does this once a frame by itself.", 0, 1, tick_word),
];

fn control() -> Error {
    Error::new(ErrorKind::Control, "a process changed state")
}

fn state_name(state: &Value) -> Rc<str> {
    match state {
        Value::Map(m) => match m.get("state") {
            Some(Value::Str(s)) => s.clone(),
            _ => Rc::from("?"),
        },
        _ => Rc::from("?"),
    }
}

fn handler(state: &Value, key: &str) -> Option<Value> {
    match state {
        Value::Map(m) => m.get(key).filter(|v| matches!(v, Value::Func(_) | Value::Native(_))).cloned(),
        _ => None,
    }
}

fn check_state(who: &str, v: &Value) -> Result<(), Error> {
    match v {
        Value::Map(m) if matches!(m.get("state"), Some(Value::Str(_))) => Ok(()),
        other => Err(err_type(format!("{who} needs a state (a name defined with defstate), got {}", other.describe())).with_hint("(defstate idle (thing) :code (behavior () (loop (suspend))))")),
    }
}

fn handle(pid: i64, name: &Value) -> Value {
    Value::map(vec![(Rc::from("process"), Value::Int(pid)), (Rc::from("name"), name.clone())])
}

fn pid_of(who: &str, v: &Value) -> Result<i64, Error> {
    match v {
        Value::Map(m) => match m.get("process").or_else(|| m.get("pid")) {
            Some(Value::Int(pid)) => Ok(*pid),
            _ => Err(err_type(format!("{who} needs a process (what process-spawn gave), got {}", v.describe()))),
        },
        Value::Int(pid) => Ok(*pid),
        other => Err(err_type(format!("{who} needs a process (what process-spawn gave), got {}", other.describe()))),
    }
}

fn make_state(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let name = a[0].key_name().ok_or_else(|| err_type("defstate: the state's name must be a symbol"))?;
    let mut entries: Vec<(Rc<str>, Value)> = vec![(Rc::from("state"), Value::Str(name.clone()))];
    if let Some(first) = a[1].seq_items().and_then(|items| items.first().cloned()) {
        if let Some(kind) = first.key_name() {
            entries.push((Rc::from("type"), Value::Str(kind)));
        }
    }
    let rest = &a[2..];
    if rest.len() % 2 != 0 {
        return Err(Error::new(ErrorKind::Syntax, format!("defstate {name}: handlers are written :code f :post g ...; one of them has no function")));
    }
    for pair in rest.chunks(2) {
        let Value::Key(k) = &pair[0] else {
            return Err(Error::new(ErrorKind::Syntax, format!("defstate {name}: expected :event :enter :exit :trans :code or :post, got {}", pair[0].describe())));
        };
        let key = k.name();
        match &*key {
            "event" | "enter" | "exit" | "trans" | "code" | "post" => {}
            "virtual" => continue,
            other => {
                let close = crate::value::closest(other, ["event", "enter", "exit", "trans", "code", "post"].into_iter());
                return Err(Error::new(ErrorKind::Syntax, format!("defstate {name}: there is no handler :{other}")).with_hint(format!("{} The handlers are :event :enter :exit :trans :code :post", crate::value::suggestion(&close)).trim().to_string()));
            }
        }
        if entries.iter().any(|(n, _)| *n == key) {
            return Err(Error::new(ErrorKind::Syntax, format!("defstate {name}: :{key} is given twice")));
        }
        match &pair[1] {
            Value::Func(_) | Value::Native(_) => entries.push((key, pair[1].clone())),
            // GOAL writes #f for "no handler"
            Value::Bool(false) | Value::Nil => {}
            other => return Err(err_type(format!("defstate {name}: :{key} must be a function, (behavior (args...) body...), got {}", other.describe()))),
        }
    }
    Ok(Value::map(entries))
}

impl Interp {
    /// Where a live process sits in the list. A process that has been told to end counts as gone.
    fn proc_index(&self, pid: i64) -> Option<usize> {
        self.procs.list.iter().position(|p| p.pid == pid && p.status != Status::Dead && !p.ending)
    }

    /// As `proc_index`, but a process that is on its way out is still found.
    fn present(&self, pid: i64) -> Option<usize> {
        self.procs.list.iter().position(|p| p.pid == pid && p.status != Status::Dead)
    }

    fn proc_name(&self, pid: i64) -> Value {
        self.procs.list.iter().find(|p| p.pid == pid).map(|p| p.name.clone()).unwrap_or(Value::Nil)
    }

    /// How many processes are alive.
    pub fn process_count(&self) -> usize {
        self.procs.list.iter().filter(|p| p.status != Status::Dead && !p.ending).count()
    }

    /// True while a handler of some process is running.
    pub(crate) fn inside_process(&self) -> bool {
        !self.procs.running.is_empty()
    }

    /// The steps one process may take in one frame.
    pub(crate) fn process_steps(&self) -> u64 {
        self.procs.steps
    }

    /// Changes how many steps one process may take in one frame (`DEFAULT_PROCESS_STEPS` to begin with).
    pub fn set_process_steps(&mut self, steps: u64) {
        self.procs.steps = steps.max(1);
    }

    /// Tells the Lisp that the host program calls `tick` itself (once per engine frame), so `(tick)` from
    /// Lisp is refused instead of running frames the engine did not have.
    pub fn set_host_ticks(&mut self, on: bool) {
        self.procs.host_ticks = on;
    }

    fn note_failure(&mut self, pid: i64, place: Where, e: &Error) {
        // a cleanup that fails does not undo the change that was under way (the go, or the end of the
        // process), so it is not said to have stopped the process
        let verb = if place == Where::Cleanup { "failed" } else { "stopped" };
        self.note(pid, verb, place.word(), e);
    }

    /// A `finally` part failed while its handler was being left for good by a `go` or a `deactivate`.
    /// The failure is reported and the change carries on: the interpreter calls this while it unwinds.
    /// False when no handler is running (nobody to report it for), so that the error is not lost.
    pub(crate) fn cleanup_failed(&mut self, e: &Error) -> bool {
        let Some(&(pid, place)) = self.procs.running.last() else { return false };
        match place {
            Where::Cleanup => self.note(pid, "failed", place.word(), e),
            _ => self.note(pid, "failed", &format!("a finally part of {}", place.word()), e),
        }
        true
    }

    fn note(&mut self, pid: i64, verb: &str, place: &str, e: &Error) {
        let (name, state) = match self.procs.list.iter().find(|p| p.pid == pid) {
            Some(p) => (crate::value::display_text(&p.name), p.state.as_ref().map(state_name).unwrap_or_else(|| Rc::from("?"))),
            None => (String::new(), Rc::from("?")),
        };
        let mut line = format!("process {name} (pid {pid}) {verb} in {place} of state {state}: [{}] ", e.kind_word());
        if e.line > 0 {
            line.push_str(&format!("line {}, col {}: ", e.line, e.col));
        }
        line.push_str(&e.message);
        if let Some(h) = e.hint.as_deref().filter(|h| !h.is_empty()) {
            line.push_str(&format!(" [hint: {h}]"));
        }
        // the tick report gets its own copy: the remembered list is cut to its newest lines, and a
        // failure must not vanish from the report because old ones were never read
        if self.procs.frame_errors.len() < MAX_FRAME_ERRORS {
            self.procs.frame_errors.push(line.clone());
        }
        self.procs.errors.push(line);
        let extra = self.procs.errors.len().saturating_sub(MAX_ERRORS);
        self.procs.errors.drain(0..extra);
        if e.kind == ErrorKind::Limit {
            self.procs.untidy = true;
        }
        self.tidy();
    }

    /// A handler that was stopped by its step allowance ran no `finally`. As soon as no handler is
    /// running, the image gets its chance to put its own working state back (`Interp::after_limit`):
    /// a definition that handler left open is closed, for the next form and the next process alike.
    fn tidy(&mut self) {
        if self.procs.untidy && self.procs.running.is_empty() {
            self.procs.untidy = false;
            self.after_limit();
        }
    }

    /// Moves what `self` shows now back into the process it belongs to.
    fn park_self(&mut self, pid: i64) {
        let live = self.global_slot(Symbol::new("self")).value.take().unwrap_or(Value::Nil);
        if let Some(p) = self.procs.list.iter_mut().find(|p| p.pid == pid) {
            if let Value::Map(m) = &live {
                if let Some(name @ Value::Str(_)) = m.get("name") {
                    p.name = name.clone();
                }
            }
            p.fields = if matches!(live, Value::Map(_)) { live } else { handle(pid, &p.name) };
        }
    }

    /// Makes `self` show the process `pid`, with its `:state` and `:frames` brought up to date.
    fn show_self(&mut self, pid: i64) {
        let fields = match self.procs.list.iter_mut().find(|p| p.pid == pid) {
            Some(p) => {
                let mut fields = std::mem::replace(&mut p.fields, Value::Nil);
                let state = p.state.as_ref().map(state_name).map(Value::Str).unwrap_or(Value::Nil);
                let frames = p.frames;
                if let Value::Map(m) = &mut fields {
                    let m = Rc::make_mut(m);
                    for (key, value) in [("state", state), ("frames", Value::Int(frames))] {
                        match m.0.iter_mut().find(|(k, _)| &**k == key) {
                            Some(slot) => slot.1 = value,
                            None => m.0.push((Rc::from(key), value)),
                        }
                    }
                }
                fields
            }
            None => Value::Nil,
        };
        self.global_slot(Symbol::new("self")).value = Some(fields);
    }

    /// Runs `work` as the process `pid`: `self` shows the process and whatever the handler did to `self`
    /// is kept. Handlers nest (an `:event` handler runs inside the sender's handler, which may be the
    /// same process): at every switch the fields go back to their process first, so each process always
    /// finds its own.
    ///
    /// Steps. The handler counts from zero against an allowance, and what it used is then added to the
    /// count of whoever called it, so nothing a form or a process starts is free:
    /// - the handlers the frame itself runs for a process (`:enter`, `:trans`, `:code`, `:post`) share
    ///   one allowance per frame; its `:exit` and its cleanups share a second one, so a process that
    ///   ran away can still tidy up;
    /// - a handler run from inside another handler, or from a form at the prompt, has a full allowance
    ///   of its own. It is never cut short by the caller's budget: the caller finds out at its own next
    ///   step. That keeps the blame where it belongs: a limit error in a handler is that handler's.
    fn as_process<T>(&mut self, pid: i64, place: Where, work: impl FnOnce(&mut Interp) -> T) -> T {
        let before = self.procs.running.last().map(|(p, _)| *p);
        let outside = match before {
            Some(cur) => {
                self.park_self(cur);
                None
            }
            None => Some(self.global_slot(Symbol::new("self")).value.take().unwrap_or(Value::Nil)),
        };
        self.show_self(pid);
        let saved = (self.steps, self.step_budget);
        let leaving = matches!(place, Where::Exit | Where::Cleanup);
        let allowance = self.procs.steps.max(1);
        let in_turn = before.is_none() && self.procs.turn.as_ref().is_some_and(|t| t.pid == pid);
        let left = match &self.procs.turn {
            Some(t) if in_turn => allowance.saturating_sub(if leaving { t.leaving } else { t.used }),
            _ => allowance,
        };
        self.steps = 0;
        self.step_budget = left.max(1);
        self.procs.running.push((pid, place));
        let out = work(self);
        self.procs.running.pop();
        let used = self.steps;
        if let (true, Some(t)) = (in_turn, self.procs.turn.as_mut()) {
            if leaving {
                t.leaving = t.leaving.saturating_add(used);
            } else {
                t.used = t.used.saturating_add(used);
            }
        }
        self.steps = saved.0.saturating_add(used);
        self.step_budget = saved.1;
        self.park_self(pid);
        match before {
            Some(cur) => self.show_self(cur),
            None => self.global_slot(Symbol::new("self")).value = Some(outside.unwrap_or(Value::Nil)),
        }
        self.tidy();
        out
    }

    /// Runs one handler that must finish (everything but `:code`). `Ok(None)` when the handler ended by
    /// changing state or ending the process; `Err` when it failed (the caller then stops the process).
    fn run_handler(&mut self, pid: i64, place: Where, f: &Value, args: &[Value]) -> Result<Option<Value>, Error> {
        match self.as_process(pid, place, |it| it.call_sync(f, args)) {
            Ok(v) => {
                self.settle(pid);
                Ok(Some(v))
            }
            Err(e) if e.kind == ErrorKind::Control => {
                self.settle(pid);
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    /// After a word that may have run other handlers: a handler whose own process was ended meanwhile
    /// is left at once (its cleanups still run on the way out).
    fn still_alive(&self) -> Result<(), Error> {
        match self.procs.running.last() {
            Some(&(pid, place)) if !matches!(place, Where::Exit | Where::Cleanup) && self.proc_index(pid).is_none() => Err(control()),
            _ => Ok(()),
        }
    }

    /// Ends a process that was told to end while its handlers were running, once none of them is.
    fn settle(&mut self, pid: i64) {
        let ending = self.procs.list.iter().any(|p| p.pid == pid && p.ending && p.status != Status::Dead);
        if ending && !self.procs.running.iter().any(|(p, _)| *p == pid) {
            self.end_process(pid);
        }
    }

    /// Ends a process now, or, while a handler of its own is still running, as soon as that handler has
    /// been left.
    fn retire(&mut self, pid: i64) {
        if self.procs.running.iter().any(|(p, _)| *p == pid) {
            if let Some(i) = self.present(pid) {
                self.procs.list[i].ending = true;
                self.procs.list[i].next = None;
            }
        } else {
            self.end_process(pid);
        }
    }

    /// Ends a process none of whose handlers is running: the cleanups of a `:code` that waits at a
    /// `(suspend)` run, then its state's `:exit` (unless that has run already), then it is gone.
    fn end_process(&mut self, pid: i64) {
        let Some(i) = self.present(pid) else { return };
        let p = &mut self.procs.list[i];
        p.status = Status::Dead;
        p.ending = false;
        p.next = None;
        let code = p.code.take();
        let parked = p.parked;
        let exit = if p.exited { None } else { p.state.as_ref().and_then(|s| handler(s, "exit")) };
        p.exited = true;
        if let (Some(m), true) = (code, parked) {
            self.unwind_code(pid, m);
        }
        if let Some(exit) = exit {
            if let Err(e) = self.run_handler(pid, Where::Exit, &exit, &[]) {
                self.note_failure(pid, Where::Exit, &e);
            }
        }
        self.procs.list.retain(|p| p.pid != pid);
    }

    fn fail_process(&mut self, pid: i64, place: Where, e: &Error) {
        self.note_failure(pid, place, e);
        self.retire(pid);
    }

    /// Leaves a `:code` that waits at a `(suspend)`: the `finally` parts it is inside run, innermost
    /// first, and nothing else of it.
    fn unwind_code(&mut self, pid: i64, mut m: Machine) {
        if !m.has_cleanup() {
            return;
        }
        let result = self.as_process(pid, Where::Cleanup, |it| -> Result<(), Error> {
            it.raise(&mut m, control())?;
            loop {
                match it.run(&mut m)? {
                    // a cleanup that asks for another frame is left where it stands: nothing will
                    // ever run this code again
                    Outcome::Done(_) | Outcome::Suspend => return Ok(()),
                    Outcome::Host(req) => match it.host_call(&req) {
                        Ok(v) => it.answer(&mut m, v),
                        Err(e) => it.raise(&mut m, e)?,
                    },
                }
            }
        });
        if let Err(e) = result {
            if e.kind != ErrorKind::Control {
                self.note_failure(pid, Where::Cleanup, &e);
            }
        }
    }

    /// The code slice of one frame: carries out a pending `go`, then runs `:code` up to its next
    /// `(suspend)`.
    fn code_slice(&mut self, pid: i64) {
        self.code_slice_inner(pid);
        self.settle(pid);
    }

    fn code_slice_inner(&mut self, pid: i64) {
        let mut goes = 0;
        loop {
            self.settle(pid);
            let Some(i) = self.proc_index(pid) else { return };
            let mut first: Option<Outcome> = None;
            if let Some((state, args)) = self.procs.list[i].next.take() {
                self.procs.list[i].departing = false;
                goes += 1;
                if goes > MAX_GOES_PER_FRAME {
                    let e = err_limit(format!("more than {MAX_GOES_PER_FRAME} state changes in one frame")).with_hint("two states that go to each other at once never let a frame pass; put a (suspend) before the go");
                    self.fail_process(pid, Where::Code, &e);
                    return;
                }
                // leave the old state: the cleanups of a code that waits at a (suspend), then :exit
                let old_code = self.procs.list[i].code.take();
                if let (Some(m), true) = (old_code, self.procs.list[i].parked) {
                    self.unwind_code(pid, m);
                }
                let Some(i) = self.proc_index(pid) else { return };
                let old_exit = if self.procs.list[i].exited { None } else { self.procs.list[i].state.as_ref().and_then(|s| handler(s, "exit")) };
                self.procs.list[i].exited = true;
                if let Some(exit) = old_exit {
                    if let Err(e) = self.run_handler(pid, Where::Exit, &exit, &[]) {
                        self.fail_process(pid, Where::Exit, &e);
                        return;
                    }
                }
                let Some(i) = self.proc_index(pid) else { return };
                // a go-process that arrived while the old state was being left replaces the
                // destination: the latest one wins, as it does for a change that is still waiting
                let (state, args) = self.procs.list[i].next.take().unwrap_or((state, args));
                self.procs.list[i].state = Some(state.clone());
                self.procs.list[i].exited = false;
                self.procs.list[i].status = Status::Suspended;
                // come into the new one: enter with the go arguments, trans once, then the code
                for (place, key) in [(Where::Enter, "enter"), (Where::Trans, "trans")] {
                    if let Some(f) = handler(&state, key) {
                        let given: &[Value] = if place == Where::Enter { &args } else { &[] };
                        if let Err(e) = self.run_handler(pid, place, &f, given) {
                            self.fail_process(pid, place, &e);
                            return;
                        }
                    }
                    let Some(i) = self.proc_index(pid) else { return };
                    if self.procs.list[i].next.is_some() {
                        break;
                    }
                }
                let Some(i) = self.proc_index(pid) else { return };
                if self.procs.list[i].next.is_some() {
                    continue; // the handler went somewhere else at once
                }
                match handler(&state, "code") {
                    Some(code) => {
                        let mut m = Machine::new();
                        let started = self.as_process(pid, Where::Code, |it| it.apply(&mut m, &code, &args, Pos::NONE));
                        match started {
                            Ok(outcome) => {
                                first = outcome;
                                match self.proc_index(pid) {
                                    Some(i) => {
                                        self.procs.list[i].code = Some(m);
                                        self.procs.list[i].parked = false;
                                    }
                                    None => return,
                                }
                            }
                            Err(e) if e.kind == ErrorKind::Control => continue,
                            Err(e) => {
                                self.fail_process(pid, Where::Code, &e);
                                return;
                            }
                        }
                    }
                    // a state without :code simply stays: only its :trans, :post and :event run
                    None => return,
                }
            }
            let Some(i) = self.proc_index(pid) else { return };
            let Some(mut m) = self.procs.list[i].code.take() else { return };
            let parked = self.procs.list[i].parked;
            let result: Result<Option<Value>, Error> = self.as_process(pid, Where::Code, |it| {
                let mut outcome = match first {
                    Some(outcome) => outcome,
                    None => {
                        if parked {
                            it.answer(&mut m, Value::Nil); // the value of the (suspend) it stopped at
                        }
                        it.run(&mut m)?
                    }
                };
                loop {
                    match outcome {
                        Outcome::Done(v) => return Ok(Some(v)),
                        Outcome::Suspend => return Ok(None),
                        Outcome::Host(req) => match it.host_call(&req) {
                            Ok(v) => it.answer(&mut m, v),
                            Err(e) => it.raise(&mut m, e)?,
                        },
                    }
                    outcome = it.run(&mut m)?;
                }
            });
            match result {
                Ok(None) => {
                    // a process that was ended meanwhile has no use for the code any more
                    if let Some(i) = self.proc_index(pid) {
                        self.procs.list[i].code = Some(m);
                        self.procs.list[i].parked = true;
                        self.procs.list[i].status = Status::Suspended;
                    }
                    return;
                }
                // the code returned: the process is over
                Ok(Some(_)) => {
                    self.end_process(pid);
                    return;
                }
                // (go ...) or the end of the process, from the code: the loop carries it out
                Err(e) if e.kind == ErrorKind::Control => continue,
                Err(e) => {
                    self.fail_process(pid, Where::Code, &e);
                    return;
                }
            }
        }
    }

    /// Runs every process for one frame: for each, in the order they were spawned, `:trans`, then
    /// `:code` up to its next `(suspend)`, then `:post`. A process that fails is stopped and reported.
    /// This is what the host program calls once per frame of its own.
    pub fn tick(&mut self) -> TickReport {
        let saved = (self.steps, self.step_budget);
        self.steps = 0;
        self.step_budget = u64::MAX;
        let report = self.tick_frame(false).unwrap_or_default();
        self.steps = saved.0;
        self.step_budget = saved.1;
        report
    }

    /// One frame. With `paid` (the `(tick)` word), the steps the processes take are counted against the
    /// form that asked for the frame, and the frame stops with a limit error once that form's budget is
    /// spent: the processes that had not had their turn simply miss this frame.
    fn tick_frame(&mut self, paid: bool) -> Result<TickReport, Error> {
        self.procs.frame += 1;
        let pids: Vec<i64> = self.procs.list.iter().filter(|p| p.status != Status::Dead && !p.ending).map(|p| p.pid).collect();
        let mut ran = 0;
        for pid in pids {
            if paid && self.steps > self.step_budget {
                self.procs.turn = None;
                return Err(self.budget_error());
            }
            let Some(i) = self.proc_index(pid) else { continue };
            ran += 1;
            self.procs.turn = Some(Turn { pid, used: 0, leaving: 0 });
            // a process that has not entered its state yet has no :trans to run
            if self.procs.list[i].status == Status::Suspended && self.procs.list[i].next.is_none() {
                if let Some(trans) = self.procs.list[i].state.as_ref().and_then(|s| handler(s, "trans")) {
                    if let Err(e) = self.run_handler(pid, Where::Trans, &trans, &[]) {
                        self.fail_process(pid, Where::Trans, &e);
                        continue;
                    }
                }
            }
            if self.proc_index(pid).is_none() {
                continue;
            }
            self.code_slice(pid);
            let Some(i) = self.proc_index(pid) else { continue };
            if let Some(post) = self.procs.list[i].state.as_ref().and_then(|s| handler(s, "post")) {
                if let Err(e) = self.run_handler(pid, Where::Post, &post, &[]) {
                    self.fail_process(pid, Where::Post, &e);
                    continue;
                }
            }
            if let Some(i) = self.proc_index(pid) {
                self.procs.list[i].frames += 1;
            }
        }
        self.procs.turn = None;
        self.procs.list.retain(|p| p.status != Status::Dead);
        let errors = std::mem::take(&mut self.procs.frame_errors);
        Ok(TickReport { ran, alive: self.process_count(), errors })
    }

    /// The process words look a process up in the list; this keeps a loop of them inside the budget.
    fn charge_lookup(&mut self) -> Result<(), Error> {
        self.charge(self.procs.list.len() / 32)
    }
}

fn process_spawn(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    check_state("process-spawn", &a[0])?;
    it.charge_lookup()?;
    if it.process_count() >= MAX_PROCESSES {
        return Err(err_limit(format!("more than {MAX_PROCESSES} processes")).with_hint("(processes) lists them; (deactivate proc) ends one"));
    }
    it.procs.next_pid += 1;
    let pid = it.procs.next_pid;
    let name = Value::string(format!("{}-{pid}", state_name(&a[0])));
    let fields = Value::map(vec![(Rc::from("pid"), Value::Int(pid)), (Rc::from("name"), name.clone()), (Rc::from("state"), Value::Nil), (Rc::from("frames"), Value::Int(0))]);
    it.procs.list.push(Proc {
        pid,
        name: name.clone(),
        fields,
        state: None,
        code: None,
        parked: false,
        status: Status::Waiting,
        next: Some((a[0].clone(), a[1..].to_vec())),
        frames: 0,
        ending: false,
        exited: false,
        departing: false,
    });
    Ok(handle(pid, &name))
}

fn go(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Some(&(pid, place)) = it.procs.running.last() else {
        return Err(err_value("go: there is no process running here").with_hint("go changes the state of the process whose handler is running; from outside use (go-process proc state arg...)"));
    };
    check_state("go", &a[0])?;
    if matches!(place, Where::Exit | Where::Cleanup) {
        return Err(err_value(format!("go: a process cannot change state from {}", if place == Where::Exit { ":exit" } else { "a finally part" }))
            .with_hint("it is already on its way to another state, or to its end; :exit and finally only tidy up. Put the go in :code, :trans, :post or :event"));
    }
    it.charge_lookup()?;
    match it.proc_index(pid) {
        Some(i) => {
            if it.procs.list[i].departing {
                return Err(err_value("go: this process is already leaving its state, for the go made just before")
                    .with_hint("a finally part runs because the code is being left: it only tidies up and cannot choose another state"));
            }
            it.procs.list[i].next = Some((a[0].clone(), a[1..].to_vec()));
            it.procs.list[i].departing = matches!(place, Where::Code | Where::Enter | Where::Trans);
        }
        // its handler is still running, but the process was told to end
        None => {
            return Err(err_value("go: this process is ending, it cannot change state any more")
                .with_hint("what still runs of it is cleanup (a finally part), which only tidies up"));
        }
    }
    match place {
        // the rest of this handler is abandoned; the code slice carries the change out
        Where::Code | Where::Enter | Where::Trans => Err(control()),
        // these finish normally; the change is made when the process next runs its code
        _ => Ok(Value::Bool(true)),
    }
}

fn go_process(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let pid = pid_of("go-process", &a[0])?;
    check_state("go-process", &a[1])?;
    it.charge_lookup()?;
    match it.proc_index(pid) {
        Some(i) => {
            it.procs.list[i].next = Some((a[1].clone(), a[2..].to_vec()));
            Ok(Value::Bool(true))
        }
        None => Ok(Value::Bool(false)),
    }
}

fn send_event(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let pid = pid_of("send-event", &a[0])?;
    it.charge_lookup()?;
    let Some(i) = it.proc_index(pid) else { return Ok(Value::Bool(false)) };
    let Some(event) = it.procs.list[i].state.as_ref().and_then(|s| handler(s, "event")) else { return Ok(Value::Bool(false)) };
    let from = it.procs.running.last().map(|&(p, _)| p);
    let sender = match from {
        Some(p) => handle(p, &it.proc_name(p)),
        None => Value::Bool(false),
    };
    let params: Vec<Value> = a[2..].to_vec();
    let block = Value::map(vec![(Rc::from("from"), sender.clone()), (Rc::from("message"), a[1].clone()), (Rc::from("param"), Value::vec(params.clone()))]);
    let args = [sender, Value::Int(params.len() as i64), a[1].clone(), block];
    let steps_before = it.steps;
    match it.run_handler(pid, Where::Event, &event, &args) {
        Ok(v) => {
            // the handler may have ended the process that sent the event
            it.still_alive()?;
            Ok(v.unwrap_or(Value::Bool(false)))
        }
        // A handler that fails stops ITS process, not the one that asked. A process that sent the
        // event gets #f, as it does for a process that is gone; a form at the prompt gets the error.
        Err(mut e) => {
            // what a handler that failed used is not put on the sender's bill: the failure has its
            // price already (the process is stopped), and the sender did nothing wrong
            it.steps = steps_before.saturating_add(1);
            it.fail_process(pid, Where::Event, &e);
            it.still_alive()?;
            match from {
                Some(_) => Ok(Value::Bool(false)),
                None => {
                    if e.kind == ErrorKind::Limit {
                        // the handler's own allowance ran out, not the budget of the form that sent it
                        e.kind = ErrorKind::Value;
                    }
                    e.message = format!("in the :event handler of process {pid} (which is stopped now): {}", e.message);
                    Err(e)
                }
            }
        }
    }
}

fn deactivate(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let pid = match a.first() {
        Some(v) => pid_of("deactivate", v)?,
        None => match it.procs.running.last() {
            Some(&(pid, _)) => pid,
            None => return Err(err_value("deactivate: say which process, (deactivate proc)")),
        },
    };
    it.charge_lookup()?;
    let alive = it.proc_index(pid).is_some();
    if alive {
        it.retire(pid);
    }
    // a process that ended itself (or was ended by an :exit that ran just now) does not carry on with
    // the handler it was in
    it.still_alive()?;
    Ok(Value::Bool(alive))
}

fn processes(it: &mut Interp, _: &[Value]) -> Result<Value, Error> {
    it.charge(it.procs.list.len())?;
    let rows = it
        .procs
        .list
        .iter()
        .filter(|p| p.status != Status::Dead && !p.ending)
        .map(|p| {
            Value::map(vec![
                (Rc::from("process"), Value::Int(p.pid)),
                (Rc::from("name"), p.name.clone()),
                (Rc::from("state"), p.next.as_ref().map(|(s, _)| state_name(s)).or_else(|| p.state.as_ref().map(state_name)).map(Value::Str).unwrap_or(Value::Nil)),
                (Rc::from("status"), Value::str(if p.status == Status::Waiting || p.next.is_some() { "going" } else { "suspended" })),
                (Rc::from("frames"), Value::Int(p.frames)),
            ])
        })
        .collect();
    Ok(Value::vec(rows))
}

fn process_alive(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    it.charge_lookup()?;
    Ok(Value::Bool(match pid_of("process-alive?", &a[0]) {
        Ok(pid) => it.proc_index(pid).is_some(),
        Err(_) => false,
    }))
}

fn process_errors(it: &mut Interp, _: &[Value]) -> Result<Value, Error> {
    let errors = std::mem::take(&mut it.procs.errors);
    Ok(Value::vec(errors.iter().map(|e| Value::str(e)).collect()))
}

fn tick_word(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    if it.procs.host_ticks {
        return Err(err_value("tick: inside the engine the processes run once every engine frame by themselves").with_hint("(processes) shows where each one is"));
    }
    if !it.procs.running.is_empty() {
        return Err(err_value("tick: a process cannot run frames from inside a frame").with_hint("(suspend) lets the frame end"));
    }
    // The vocabulary keeps the working state of a definition in the image. Frames run in the middle of
    // one would let every process write into it, and would refuse each of them its (suspend).
    if let Some(Value::Str(what)) = it.global_value("%building") {
        return Err(err_value(format!("tick: inside {what}: a definition is built in one go and cannot run frames")).with_hint("finish the definition, then (tick)"));
    }
    let n = match a.first() {
        None => 1,
        Some(Value::Int(n)) if (1..=1_000_000).contains(n) => *n,
        Some(other) => return Err(err_value(format!("tick: the number of frames must be a whole number from 1 to 1000000, got {other}"))),
    };
    let mut errors: Vec<Value> = Vec::new();
    let mut alive = it.process_count();
    let mut done = 0;
    for _ in 0..n {
        if alive == 0 {
            break;
        }
        // the frames are part of the form that asked for them: what the processes use is counted
        // against its step budget, so (tick 1000000) cannot outrun it
        let report = it.tick_frame(true)?;
        done += 1;
        alive = report.alive;
        errors.extend(report.errors.iter().map(|e| Value::str(e)));
        it.charge(1)?;
    }
    Ok(Value::map(vec![(Rc::from("frames"), Value::Int(done)), (Rc::from("alive"), Value::Int(alive as i64)), (Rc::from("errors"), Value::vec(errors))]))
}
