//! A Lisp world on its own thread, for a host program that runs the Lisp inside itself (stage B: the
//! engine's `goal.eval`).
//!
//! The interpreter is single-threaded by design, so it cannot live in a place that must be shared between
//! threads (a Bevy resource, a static). A `Service` solves that: the interpreter stays on one private
//! thread for its whole life, and the host talks to it over two channels. The handle is `Send`, so it can
//! sit behind a `Mutex` anywhere.
//!
//! The host drives one evaluation like this:
//!
//! ```text
//! let mut reply = service.eval(code, None);
//! loop {
//!     match reply {
//!         Reply::Call { method, params } => reply = service.resume(run_engine_method(&method, params)),
//!         Reply::Done(result) => break result,     // {"value": ...} or {"error": {...}}
//!     }
//! }
//! ```
//!
//! While the Lisp waits for an engine method the host is free to take as long as it needs (many frames
//! for a method that spans frames): the Lisp thread simply stays parked on its channel.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use crate::host::{Host, HostError, HostErrorKind};
use crate::json::Json;
use crate::{Error, Interp, convert};

/// Steps one form may take when the Lisp runs inside the host's own frame. Lower than the listener's
/// default because the host waits for the answer: about a tenth of a second of work at most.
pub const EMBEDDED_STEP_BUDGET: u64 = 2_000_000;

enum ToWorker {
    Eval { code: String, steps: Option<u64> },
    Answer(Result<Json, HostError>),
    Tick,
    Reset,
    /// The host gives up on the evaluation that is waiting for an engine method.
    Abandon,
    Quit,
}

enum FromWorker {
    Call { method: String, params: Json },
    Done(Json),
}

/// What the Lisp thread says after `eval` or `resume`.
#[derive(Debug, PartialEq)]
pub enum Reply {
    /// The Lisp called an engine method. Run it and hand the outcome to `resume`.
    Call { method: String, params: Json },
    /// The evaluation is over. `{"value": ...}` on success, `{"error": {...}}` on failure; `"printed"`
    /// is added when the code printed something.
    Done(Json),
}

/// The host's handle on a Lisp world that lives on its own thread.
pub struct Service {
    to: Sender<ToWorker>,
    from: Receiver<FromWorker>,
    /// True between a `Reply::Call` and the `resume` that answers it.
    waiting: bool,
    /// How many processes the Lisp world has, kept up to date by the Lisp thread.
    live: Arc<AtomicUsize>,
    /// True once the Lisp thread is known to be gone.
    stopped: bool,
}

/// The engine as the Lisp thread sees it: every call is sent to the host thread and waited for.
struct ChannelHost {
    to_host: Sender<FromWorker>,
    answers: Rc<Receiver<ToWorker>>,
    /// Set when the host abandons the evaluation: from then on every call fails here, without a word
    /// to the host, until the evaluation is over. However the code catches and tries again, it ends.
    abandoned: Rc<Cell<bool>>,
}

impl Host for ChannelHost {
    fn call(&mut self, method: &str, params: Json) -> Result<Json, HostError> {
        if self.abandoned.get() {
            return Err(HostError::new(HostErrorKind::Gone, format!("{method}: the evaluation was abandoned by the host")));
        }
        if self.to_host.send(FromWorker::Call { method: method.to_string(), params }).is_err() {
            return Err(HostError::new(HostErrorKind::Gone, format!("{method}: the host is no longer listening")));
        }
        match self.answers.recv() {
            Ok(ToWorker::Answer(result)) => result,
            Ok(ToWorker::Abandon) => {
                self.abandoned.set(true);
                Err(HostError::new(HostErrorKind::Gone, format!("{method}: the evaluation was abandoned by the host")))
            }
            Ok(_) => Err(HostError::new(HostErrorKind::BadReply, format!("{method}: the host sent something other than the method's answer"))),
            Err(_) => Err(HostError::new(HostErrorKind::Gone, format!("{method}: the host went away before answering"))),
        }
    }

    fn describe(&self) -> String {
        String::from("the engine this Lisp runs inside")
    }
}

/// An error as the JSON every host of this crate reports:
/// `{"error": {"kind", "message", "hint", "line", "col", "file", "code", "method", "inside"}}` (absent parts left out).
pub fn error_json(e: &Error) -> Json {
    Json::Obj(vec![(String::from("error"), error_object(e))])
}

/// The inner object of `error_json`: `{"kind", "message", ...}`.
pub fn error_object(e: &Error) -> Json {
    let mut o: Vec<(String, Json)> = vec![(String::from("kind"), Json::Str(e.kind_word().to_string())), (String::from("message"), Json::Str(e.message.clone()))];
    if let Some(hint) = e.hint.as_deref().filter(|h| !h.is_empty()) {
        o.push((String::from("hint"), Json::Str(hint.to_string())));
    }
    if e.line > 0 {
        o.push((String::from("line"), Json::Int(e.line as i64)));
        o.push((String::from("col"), Json::Int(e.col as i64)));
    }
    if let Some(file) = e.file.as_deref().filter(|f| !f.is_empty()) {
        o.push((String::from("file"), Json::Str(file.to_string())));
    }
    if let Some(code) = e.code {
        o.push((String::from("code"), Json::Int(code)));
    }
    if let Some(method) = &e.method {
        o.push((String::from("method"), Json::Str(method.to_string())));
    }
    if !e.trace.is_empty() {
        o.push((String::from("inside"), Json::Arr(e.trace.iter().map(|t| Json::Str(t.to_string())).collect())));
    }
    Json::Obj(o)
}

fn fresh_interp(to_host: &Sender<FromWorker>, answers: &Rc<Receiver<ToWorker>>, abandoned: &Rc<Cell<bool>>, setup: fn(&mut Interp)) -> Interp {
    let mut it = Interp::new();
    it.set_host(Box::new(ChannelHost { to_host: to_host.clone(), answers: answers.clone(), abandoned: abandoned.clone() }));
    // a nested call's reply never crosses the wire, so the wire's reply cap does not apply to it
    it.set_auto_limit(false);
    // the host calls tick once per frame of its own
    it.set_host_ticks(true);
    setup(&mut it);
    it
}

fn internal_fault() -> Json {
    Json::Obj(vec![(
        String::from("error"),
        Json::Obj(vec![
            (String::from("kind"), Json::Str(String::from("internal"))),
            (String::from("message"), Json::Str(String::from("the Lisp hit an internal fault and was started afresh: what it had defined is gone"))),
            (String::from("hint"), Json::Str(String::from("this is a fault in ea_goal itself; the code that was running is worth reporting"))),
        ]),
    )])
}

/// Carries out one request of the host.
fn serve_one(it: &mut Interp, request: ToWorker) -> Json {
    match request {
        ToWorker::Tick => {
            let report = it.tick();
            it.take_output();
            Json::Obj(vec![
                (String::from("ran"), Json::Int(report.ran as i64)),
                (String::from("alive"), Json::Int(report.alive as i64)),
                (String::from("errors"), Json::Arr(report.errors.into_iter().map(Json::Str).collect())),
            ])
        }
        ToWorker::Eval { code, steps } => {
            it.set_step_budget(steps.unwrap_or(EMBEDDED_STEP_BUDGET));
            let result = it.eval_str(&code);
            let printed = it.take_output();
            it.take_changed();
            let mut reply = match result {
                Ok(v) => vec![(String::from("value"), convert::to_json_lossy(&v))],
                Err(e) => vec![(String::from("error"), error_object(&e))],
            };
            if !printed.is_empty() {
                reply.push((String::from("printed"), Json::Str(printed)));
            }
            Json::Obj(reply)
        }
        _ => Json::Null,
    }
}

fn worker(rx: Receiver<ToWorker>, tx: Sender<FromWorker>, live: Arc<AtomicUsize>, setup: fn(&mut Interp)) {
    let rx = Rc::new(rx);
    let abandoned = Rc::new(Cell::new(false));
    let mut it = fresh_interp(&tx, &rx, &abandoned, setup);
    loop {
        live.store(it.process_count(), Ordering::Relaxed);
        let request = match rx.recv() {
            // an answer or an abandon nobody is waiting for: the evaluation that asked has already ended
            Ok(ToWorker::Answer(_)) | Ok(ToWorker::Abandon) => continue,
            Ok(ToWorker::Quit) | Err(_) => break,
            Ok(request) => request,
        };
        abandoned.set(false);
        let done = if matches!(request, ToWorker::Reset) {
            it = fresh_interp(&tx, &rx, &abandoned, setup);
            Json::Obj(vec![(String::from("reset"), Json::Bool(true))])
        } else {
            // A fault inside the interpreter must not take this thread down: every later goal.eval
            // would find nobody home. The world that faulted may be damaged, so it is replaced.
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serve_one(&mut it, request))) {
                Ok(done) => done,
                Err(_) => {
                    it = fresh_interp(&tx, &rx, &abandoned, setup);
                    internal_fault()
                }
            }
        };
        abandoned.set(false);
        live.store(it.process_count(), Ordering::Relaxed);
        if tx.send(FromWorker::Done(done)).is_err() {
            break;
        }
    }
}

impl Service {
    /// Starts the Lisp thread (the language plus the animation vocabulary). `Err` when the thread cannot start.
    pub fn start() -> Result<Service, String> {
        Service::start_with(|_| {})
    }

    /// As `start`, for a host with built-in words of its own: `setup` runs on every fresh Lisp world
    /// (the first one and each one after a reset), on the Lisp thread, and adds them with `add_native`.
    pub fn start_with(setup: fn(&mut Interp)) -> Result<Service, String> {
        let (to, worker_rx) = mpsc::channel::<ToWorker>();
        let (worker_tx, from) = mpsc::channel::<FromWorker>();
        let live = Arc::new(AtomicUsize::new(0));
        let seen = live.clone();
        std::thread::Builder::new()
            .name(String::from("goal-lisp"))
            .stack_size(256 * 1024 * 1024)
            .spawn(move || worker(worker_rx, worker_tx, seen, setup))
            .map_err(|e| format!("cannot start the Lisp thread: {e}"))?;
        Ok(Service { to, from, waiting: false, live, stopped: false })
    }

    fn stopped() -> Reply {
        Reply::Done(Json::Obj(vec![(
            String::from("error"),
            Json::Obj(vec![
                (String::from("kind"), Json::Str(String::from("internal"))),
                (String::from("message"), Json::Str(String::from("the Lisp thread has stopped"))),
                (String::from("hint"), Json::Str(String::from("start a fresh one: goal.eval with \"reset\": true"))),
            ]),
        )]))
    }

    fn wait(&mut self) -> Reply {
        match self.from.recv() {
            Ok(FromWorker::Call { method, params }) => {
                self.waiting = true;
                Reply::Call { method, params }
            }
            Ok(FromWorker::Done(json)) => {
                self.waiting = false;
                Reply::Done(json)
            }
            Err(_) => {
                self.waiting = false;
                self.stopped = true;
                Service::stopped()
            }
        }
    }

    /// True once the Lisp thread is gone (it can only end through a fault that could not be caught).
    /// Nothing more can be evaluated here: the host starts a new `Service`.
    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    /// True between a `Reply::Call` and the `resume` that answers it.
    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Evaluates Lisp text in the persistent world. `steps` overrides the step budget of each form.
    /// Must not be called while a `Reply::Call` is unanswered: that call is first failed, which ends
    /// the evaluation that made it.
    pub fn eval(&mut self, code: &str, steps: Option<u64>) -> Reply {
        self.abandon();
        if self.to.send(ToWorker::Eval { code: code.to_string(), steps }).is_err() {
            self.stopped = true;
            return Service::stopped();
        }
        self.wait()
    }

    /// Gives the Lisp the outcome of the engine method it asked for.
    pub fn resume(&mut self, answer: Result<Json, HostError>) -> Reply {
        if !self.waiting {
            return Reply::Done(Json::Obj(vec![(
                String::from("error"),
                Json::Obj(vec![(String::from("kind"), Json::Str(String::from("internal"))), (String::from("message"), Json::Str(String::from("resume: the Lisp is not waiting for an answer")))]),
            )]));
        }
        if self.to.send(ToWorker::Answer(answer)).is_err() {
            self.waiting = false;
            self.stopped = true;
            return Service::stopped();
        }
        self.wait()
    }

    /// Ends an evaluation that is waiting for an engine method. The call it waits for fails, and so does
    /// every engine call it makes after that (on the Lisp side, without coming back here), so however
    /// the code catches errors and tries again it runs out: at the latest when its step budget does.
    /// After this the service is idle again.
    pub fn abandon(&mut self) {
        if !self.waiting {
            return;
        }
        self.waiting = false;
        if self.to.send(ToWorker::Abandon).is_err() {
            self.stopped = true;
            return;
        }
        loop {
            match self.from.recv() {
                Ok(FromWorker::Done(_)) => return,
                // cannot come once the Lisp side has seen the abandon; answered all the same
                Ok(FromWorker::Call { .. }) => {
                    let _ = self.to.send(ToWorker::Answer(Err(HostError::new(HostErrorKind::Gone, "the evaluation was abandoned by the host"))));
                }
                Err(_) => {
                    self.stopped = true;
                    return;
                }
            }
        }
    }

    /// True when the Lisp world has processes. Costs nothing: the host asks this every frame and calls
    /// `tick` only when it is true.
    pub fn has_processes(&self) -> bool {
        self.live.load(Ordering::Relaxed) > 0
    }

    /// Runs every process of the Lisp world for one frame (GOAL.md Part 5). Driven like `eval`: answer
    /// each `Reply::Call` with `resume`; the final `Reply::Done` is `{"ran", "alive", "errors"}`.
    pub fn tick(&mut self) -> Reply {
        self.abandon();
        if self.to.send(ToWorker::Tick).is_err() {
            self.stopped = true;
            return Service::stopped();
        }
        self.wait()
    }

    /// Throws the Lisp world away and starts a fresh one (same thread).
    pub fn reset(&mut self) -> Reply {
        self.abandon();
        if self.to.send(ToWorker::Reset).is_err() {
            self.stopped = true;
            return Service::stopped();
        }
        self.wait()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.abandon();
        let _ = self.to.send(ToWorker::Quit);
    }
}
