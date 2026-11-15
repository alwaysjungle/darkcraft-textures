//! goal: the listener. A prompt (or one line, or a file) of Lisp that drives the running engine through
//! the agent port it already has, and keeps your definitions between runs. GOAL.md Part 4 is the contract.
//!
//!   goal                       an interactive prompt
//!   goal -e "(form) ..."       evaluate; the last value as ONE line of JSON on stdout; exit 0, 1 or 2
//!   goal file.lisp ...         run files
//!   some-program | goal        evaluate what arrives on standard input, form by form

use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{self, BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ea_goal::rpc::{DEFAULT_PORT, ProcHost, TcpHost};
use ea_goal::{Error, ErrorKind, HostErrorKind, Interp, Json, Native, Value, convert, error_json};

const USAGE: &str = "usage: goal [options]                  an interactive prompt
       goal [options] -e \"(form) ...\"  evaluate; print the last value as one line of JSON
       goal [options] file.lisp ...    run files
       some-program | goal [options]   evaluate standard input, form by form

options:
  --port N        the engine's agent port (default 47800, or the GOAL_PORT variable); start the engine with --serve
  --wait S        keep trying to reach the engine for S seconds (default 0: one attempt)
  --timeout S     how long one engine call may take
  --headless EXE  no running engine: use worldplanner.exe's one-shot forms for rig.*, anim.* and animator.* calls
  --assets DIR    the folder that holds the engine's assets folder (for --headless and for the rig-editing
                  words; without it, the nearest folder at or above the current one that has assets/rigs)
  --steps N       how many steps one form may take before it is stopped (default 20000000)
  --session FILE  where your definitions are kept between runs (default .goal/session.lisp)
  --no-session    neither load nor save a session
  --reset         forget the session and exit
  --full          with -e: print the whole value however large it is
  --lisp          with -e: print the value as Lisp instead of JSON
  -h, --help      this text

exit code: 0 the value was printed; 1 the form failed (the error is the JSON on stdout);
           2 the engine could not be reached, or the command line is wrong";

/// The largest value `-e` prints in full (the engine's own largest reply). A larger one goes to a file.
const MAX_LINE: usize = 65536;

const SESSION_HEADER: &str = ";; GOAL session: your definitions, saved by `goal` after every form that worked.
;; Loaded at the start of every run. Data is kept as data, so loading this file calls nothing in the engine.
;; You may edit it; `goal --reset` clears it; (forget 'name) removes one definition.
";

thread_local! {
    /// Set by (e), (exit), (quit).
    static QUIT: Cell<bool> = const { Cell::new(false) };
    /// Names removed with (forget 'name) since the last form.
    static FORGOTTEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Where the session lives, for (status).
    static SESSION_PATH: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    /// The folder that holds the engine's `assets` folder, when --assets named it.
    static ASSETS: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

struct Options {
    eval: Option<String>,
    files: Vec<PathBuf>,
    port: u16,
    wait: f64,
    timeout: Option<f64>,
    headless: Option<PathBuf>,
    assets: Option<PathBuf>,
    steps: Option<u64>,
    session: Option<PathBuf>,
    reset: bool,
    full: bool,
    lisp: bool,
}

fn parse_options(args: &[String]) -> Result<Option<Options>, String> {
    let env_port = std::env::var("GOAL_PORT").ok().and_then(|p| p.parse::<u16>().ok());
    let mut o = Options {
        eval: None,
        files: Vec::new(),
        port: env_port.unwrap_or(DEFAULT_PORT),
        wait: 0.0,
        timeout: None,
        headless: None,
        assets: None,
        steps: None,
        session: Some(PathBuf::from(".goal/session.lisp")),
        reset: false,
        full: false,
        lisp: false,
    };
    let mut i = 0;
    let value = |i: &mut usize, flag: &str| -> Result<String, String> {
        *i += 1;
        args.get(*i).cloned().ok_or_else(|| format!("{flag} needs a value"))
    };
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-h" | "--help" => return Ok(None),
            "-e" | "--eval" => {
                let code = value(&mut i, a)?;
                o.eval = Some(match o.eval.take() {
                    Some(prev) => format!("{prev}\n{code}"),
                    None => code,
                });
            }
            "--port" => {
                let v = value(&mut i, a)?;
                o.port = v.parse::<u16>().map_err(|_| format!("--port needs a number from 1 to 65535, got {v}"))?;
            }
            "--wait" => {
                let v = value(&mut i, a)?;
                o.wait = v.parse::<f64>().ok().filter(|s| *s >= 0.0).ok_or_else(|| format!("--wait needs a number of seconds, got {v}"))?;
            }
            "--timeout" => {
                let v = value(&mut i, a)?;
                o.timeout = Some(v.parse::<f64>().ok().filter(|s| *s > 0.0).ok_or_else(|| format!("--timeout needs a number of seconds above 0, got {v}"))?);
            }
            "--headless" => o.headless = Some(PathBuf::from(value(&mut i, a)?)),
            "--assets" => o.assets = Some(PathBuf::from(value(&mut i, a)?)),
            "--steps" => {
                let v = value(&mut i, a)?;
                o.steps = Some(v.parse::<u64>().ok().filter(|n| *n > 0).ok_or_else(|| format!("--steps needs a whole number above 0, got {v}"))?);
            }
            "--session" => o.session = Some(PathBuf::from(value(&mut i, a)?)),
            "--no-session" => o.session = None,
            "--reset" => o.reset = true,
            "--full" => o.full = true,
            "--lisp" => o.lisp = true,
            _ if a.starts_with("--") || (a.starts_with('-') && a.len() > 1) => return Err(format!("unknown option {a}")),
            _ => o.files.push(PathBuf::from(a)),
        }
        i += 1;
    }
    if o.eval.is_some() && !o.files.is_empty() {
        return Err(String::from("give either -e or files, not both"));
    }
    Ok(Some(o))
}

// ---------------------------------------------------------------------------------------------
// the session: your definitions, kept as readable Lisp
// ---------------------------------------------------------------------------------------------

#[derive(Clone)]
struct Entry {
    /// The global this entry defines; `None` for a form that is not a definition.
    name: Option<String>,
    /// The form as written, with the comment lines that stood right above it.
    text: String,
}

struct Session {
    /// `None` when sessions are off, or when the file could not be read (it is then left alone).
    path: Option<PathBuf>,
    entries: Vec<Entry>,
    dirty: bool,
    /// The names this run defined or forgot since the file was last read or written. On a save these
    /// win; everything else in the file may be the work of another `goal` and is kept as the file has it.
    touched: Vec<String>,
    removed: Vec<String>,
    /// Names the user has been told cannot be saved.
    warned: Vec<String>,
    /// True when the last save did not reach the file.
    failed: bool,
}

/// The name a top-level form defines: (define NAME ...), (define (NAME ...) ...), (defun NAME ...),
/// (defmacro NAME ...), (defconstant NAME ...).
fn defined_name(form: &Value) -> Option<(String, String)> {
    let items = form.seq_items()?;
    let Value::Sym(head) = items.first()? else { return None };
    let head = head.name().to_string();
    if !matches!(head.as_str(), "define" | "defun" | "defmacro" | "defstate" | "defconstant" | "defglobalconstant") {
        return None;
    }
    match items.get(1)? {
        Value::Sym(s) => Some((head, s.name().to_string())),
        other => match other.seq_items()?.first()? {
            Value::Sym(s) => Some((head, s.name().to_string())),
            _ => None,
        },
    }
}

/// True for a `(defstate name (type) :key (behavior ...) ...)` whose handlers are all written out in
/// place: evaluating such a form again builds the state and calls nothing.
fn plain_state_form(form: &Value) -> bool {
    let Some(items) = form.seq_items() else { return false };
    items.len() >= 3
        && items[3..].chunks(2).all(|pair| match pair.get(1) {
            Some(Value::Bool(false) | Value::Nil) => true,
            Some(handler) => handler.seq_items().and_then(|h| h.first().cloned()).is_some_and(|head| matches!(&head, Value::Sym(s) if matches!(&*s.name(), "behavior" | "lambda"))),
            None => false,
        })
}

/// The comment lines of the text between two forms. The file's own header and the notes about names
/// that could not be saved are left out: both are written afresh.
fn kept_comments(gap: &str) -> String {
    let mut out = String::new();
    for line in gap.lines() {
        let t = line.trim();
        if !t.starts_with(';') || SESSION_HEADER.lines().any(|h| h.trim() == t) || (t.starts_with(";; ") && t.contains(" is not saved: ")) {
            continue;
        }
        out.push_str(t);
        out.push('\n');
    }
    out
}

/// The comment lines an entry starts with.
fn leading_comments(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if !line.trim_start().starts_with(';') {
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Splits session text into its entries, each with its form (for evaluating) when it has one.
fn split_session(it: &mut Interp, text: &str, label: &str) -> Result<Vec<(Entry, Option<(Value, ea_goal::Pos)>)>, Error> {
    let forms = it.read_forms(text, label)?;
    let mut out = Vec::new();
    let mut prev = 0;
    for form in forms {
        let mut body = kept_comments(text.get(prev..form.start).unwrap_or(""));
        body.push_str(&text[form.start..form.end]);
        out.push((Entry { name: defined_name(&form.value).map(|(_, n)| n), text: body }, Some((form.value.clone(), form.pos))));
        prev = form.end;
    }
    let tail = kept_comments(text.get(prev..).unwrap_or(""));
    if !tail.is_empty() {
        out.push((Entry { name: None, text: tail }, None));
    }
    Ok(out)
}

/// Held while the session file is read, merged and written, so two `goal` runs never save at once.
struct SessionLock(PathBuf);

impl SessionLock {
    fn take(session: &Path) -> io::Result<SessionLock> {
        let lock = session.with_extension("lock");
        let started = Instant::now();
        loop {
            match fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
                Ok(mut f) => {
                    let _ = writeln!(f, "{}", std::process::id());
                    return Ok(SessionLock(lock));
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists || e.kind() == io::ErrorKind::PermissionDenied => {
                    // a run that died while saving leaves its lock behind: one this old is nobody's
                    let age = fs::metadata(&lock).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
                    if age.is_some_and(|a| a > Duration::from_secs(10)) {
                        let _ = fs::remove_file(&lock);
                        continue;
                    }
                    if started.elapsed() > Duration::from_secs(5) {
                        return Err(io::Error::other(format!("another goal holds {} (if none is running, delete that file)", lock.display())));
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
                Err(e) => return Err(e),
            }
        }
    }
}

impl Drop for SessionLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl Session {
    fn new(path: Option<PathBuf>) -> Session {
        Session { path, entries: Vec::new(), dirty: false, touched: Vec::new(), removed: Vec::new(), warned: Vec::new(), failed: false }
    }

    fn off() -> Session {
        Session::new(None)
    }

    /// Reads the session file and evaluates it. A definition that fails is reported and skipped.
    fn load(path: &Path, it: &mut Interp) -> Session {
        let mut s = Session::new(Some(path.to_path_buf()));
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return s,
            Err(e) => {
                eprintln!("goal: cannot read the session {}: {e}. This run keeps no session.", path.display());
                s.path = None;
                return s;
            }
        };
        let label = path.display().to_string();
        let parts = match split_session(it, &text, &label) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("goal: the session {label} does not read: {}", describe(&e));
                eprintln!("goal: it is left as it is and this run saves nothing. Fix the file, or clear it with goal --reset.");
                s.path = None;
                return s;
            }
        };
        for (entry, form) in parts {
            if let Some((value, pos)) = form {
                if let Err(e) = it.eval_form(&value, pos) {
                    eprintln!("goal: session: {} (this definition is skipped; fix it in {label} or remove it with (forget 'name))", describe(&e));
                }
            }
            s.entries.push(entry);
        }
        it.take_output();
        it.take_changed();
        s
    }

    fn put(&mut self, name: &str, text: String) {
        match self.entries.iter_mut().find(|e| e.name.as_deref() == Some(name)) {
            Some(e) => {
                // the comment lines that stood above the old definition stay above the new one
                let text = if text.trim_start().starts_with(';') { text } else { format!("{}{text}", leading_comments(&e.text)) };
                if e.text != text {
                    e.text = text;
                    self.dirty = true;
                }
            }
            None => {
                self.entries.push(Entry { name: Some(name.to_string()), text });
                self.dirty = true;
            }
        }
        if self.dirty && !self.touched.iter().any(|t| t == name) {
            self.touched.push(name.to_string());
        }
        self.removed.retain(|r| r != name);
    }

    /// Notes what the form just evaluated changed. `form` is the form and its text as written.
    fn record(&mut self, it: &mut Interp, form: Option<(&Value, &str)>) {
        let changed = it.take_changed();
        let forgotten: Vec<String> = FORGOTTEN.with(|f| std::mem::take(&mut *f.borrow_mut()));
        for name in &forgotten {
            let before = self.entries.len();
            self.entries.retain(|e| e.name.as_deref() != Some(name.as_str()));
            if self.entries.len() != before {
                self.dirty = true;
                self.touched.retain(|t| t != name);
                if !self.removed.contains(name) {
                    self.removed.push(name.clone());
                }
            }
        }
        if self.path.is_none() {
            return;
        }
        for sym in changed {
            let name = sym.name().to_string();
            if forgotten.contains(&name) && it.global_value(&name).is_none() {
                continue;
            }
            let is_code = matches!(it.global_value(&name), Some(Value::Func(_) | Value::Macro(_)));
            // a function or macro defined by this very form is kept exactly as it was written
            let as_written = form.and_then(|(value, text)| match defined_name(value) {
                Some((head, n)) if n == name && is_code && matches!(head.as_str(), "defun" | "defmacro") => Some(text.to_string()),
                // so is a state whose handlers are all written out in place: such a form builds the
                // state again and calls nothing. Any other state is written from its value.
                Some((head, n)) if n == name && head == "defstate" && plain_state_form(value) => Some(text.to_string()),
                _ => None,
            });
            let text = match as_written.or_else(|| it.definition_text(&name)) {
                Some(text) => text,
                None => {
                    // never silently: the next run will not have this name
                    if !self.warned.contains(&name) {
                        eprintln!("goal: note: {name} is not kept in the session: its value has no written form (a function made inside another function, or data that holds one). Define it again in the next run.");
                        self.warned.push(name.clone());
                    }
                    format!(";; {name} is not saved: its value has no written form (a function made inside another function, or data that holds a function)")
                }
            };
            self.put(&name, text);
        }
    }

    /// What the file should hold now: the file as it is on disk (another `goal` may have saved since
    /// this run read it), with this run's own changes laid over it.
    fn merged(&self, disk: Vec<Entry>) -> Vec<Entry> {
        let mine = |name: &str| self.entries.iter().find(|e| e.name.as_deref() == Some(name));
        let mut out: Vec<Entry> = Vec::new();
        for e in disk {
            match e.name.as_deref() {
                Some(n) if self.removed.iter().any(|r| r == n) => {}
                Some(n) if self.touched.iter().any(|t| t == n) => {
                    // defined again here: this run's text, in the place the file has it
                    if let (Some(m), false) = (mine(n), out.iter().any(|o| o.name.as_deref() == Some(n))) {
                        out.push(m.clone());
                    }
                }
                _ => out.push(e),
            }
        }
        for name in &self.touched {
            if let (Some(m), false) = (mine(name), out.iter().any(|o| o.name.as_deref() == Some(name.as_str()))) {
                out.push(m.clone());
            }
        }
        out
    }

    /// Writes the file. It is read again first, under a lock, and this run's changes are merged into
    /// what it holds, so two `goal` runs that overlap both keep their definitions; then it is replaced
    /// in one step, so a crash never leaves half a session. True when the file is up to date.
    fn save(&mut self, it: &mut Interp) -> bool {
        let Some(path) = self.path.clone() else { return true };
        if !self.dirty {
            return !self.failed;
        }
        let label = path.display().to_string();
        let result = (|| -> io::Result<Vec<Entry>> {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                fs::create_dir_all(dir)?;
                if dir.file_name().is_some_and(|n| n == ".goal") {
                    let ignore = dir.join(".gitignore");
                    if !ignore.exists() {
                        fs::write(ignore, "*\n")?;
                    }
                }
            }
            let _lock = SessionLock::take(&path)?;
            let disk = match fs::read_to_string(&path) {
                Ok(text) => match split_session(it, &text, &label) {
                    Ok(parts) => parts.into_iter().map(|(entry, _)| entry).collect(),
                    Err(e) => return Err(io::Error::other(format!("the file no longer reads as Lisp ({}); it is left as it is", e.message))),
                },
                Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
                Err(e) => return Err(e),
            };
            let merged = self.merged(disk);
            let mut text = String::from(SESSION_HEADER);
            for e in &merged {
                text.push('\n');
                text.push_str(e.text.trim_end());
                text.push('\n');
            }
            let tmp = path.with_extension(format!("tmp{}", std::process::id()));
            fs::write(&tmp, text.as_bytes())?;
            if let Err(e) = fs::rename(&tmp, &path) {
                let _ = fs::remove_file(&tmp);
                return Err(e);
            }
            Ok(merged)
        })();
        match result {
            Ok(merged) => {
                self.entries = merged;
                self.touched.clear();
                self.removed.clear();
                self.dirty = false;
                self.failed = false;
            }
            Err(e) => {
                eprintln!("goal: cannot save the session {label}: {e}");
                self.failed = true;
            }
        }
        !self.failed
    }
}

// ---------------------------------------------------------------------------------------------
// the listener's own words
// ---------------------------------------------------------------------------------------------

static LISTENER_WORDS: [Native; 11] = [
    Native::new("%rig-read", "(%rig-read \"rig\")", "Internal: reads assets/rigs/<rig>.rig.json: {:path :data}.", 1, 1, word_rig_read),
    Native::new("%rig-write", "(%rig-write \"rig\" data)", "Internal: writes assets/rigs/<rig>.rig.json in its own layout, keeping a copy of the original the first time.", 2, 2, word_rig_write),
    Native::new("%rig-restore", "(%rig-restore \"rig\")", "Internal: puts the kept copy of a rig file back.", 1, 1, word_rig_restore),
    Native::new("load", "(load \"file.lisp\")", "Reads a file of Lisp and evaluates it form by form. Gives the last value.", 1, 1, word_load),
    Native::new("ml", "(ml \"file.lisp\")", "GOAL's make-and-load. Here it is the same as load.", 1, 1, word_load),
    Native::new("exit", "(exit)", "Leaves the listener.", 0, 0, word_exit),
    Native::new("quit", "(quit)", "Leaves the listener.", 0, 0, word_exit),
    Native::new("e", "(e)", "Leaves the listener, as in GOAL.", 0, 0, word_exit),
    Native::new("status", "(status)", "What this listener talks to, where its session is kept and which names are yours. (:status) at the prompt is the same.", 0, 0, word_status),
    Native::new("forget", "(forget 'name)", "Removes one of your definitions, from this run and from the saved session.", 1, 1, word_forget),
    Native::new("engine-load", "(engine-load \"file.lisp\")", "Has the ENGINE evaluate a Lisp file (goal.eval): there processes run every frame, and what the file defines lives until the engine quits. Gives the engine's reply, {:value ...}. (load \"file.lisp\") evaluates a file here, in the listener.", 1, 1, word_engine_load),
];

fn word_load(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Value::Str(path) = &a[0] else {
        return Err(Error::new(ErrorKind::Type, format!("load needs the file's name as a string, got {}", a[0].describe())));
    };
    // reading a file is real work: count it, so a loop of loads still meets the step budget
    it.charge(2000)?;
    let text = fs::read_to_string(&**path).map_err(|e| Error::new(ErrorKind::Value, format!("load: cannot read {path}: {e}")).with_hint("a relative name is looked up from the folder goal was started in"))?;
    it.charge(text.len() / 8)?;
    it.eval_source(&text, path)
}

/// `(engine-load "file.lisp")`: the file's text goes to the engine's `goal.eval` as it is, so an error the
/// engine reports carries the file's own line and column.
fn word_engine_load(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Value::Str(path) = &a[0] else {
        return Err(Error::new(ErrorKind::Type, format!("engine-load needs the file's name as a string, got {}", a[0].describe())));
    };
    it.charge(2000)?;
    let text = fs::read_to_string(&**path).map_err(|e| Error::new(ErrorKind::Value, format!("engine-load: cannot read {path}: {e}")).with_hint("a relative name is looked up from the folder goal was started in"))?;
    it.charge(text.len() / 8)?;
    // the call is written as Lisp, with the file's text as a string
    let mut code = String::from("(goal.eval :code \"");
    for c in text.chars() {
        match c {
            '\\' => code.push_str("\\\\"),
            '"' => code.push_str("\\\""),
            '\n' => code.push_str("\\n"),
            '\t' => code.push_str("\\t"),
            '\r' => {}
            c => code.push(c),
        }
    }
    code.push_str("\")");
    it.eval_source(&code, path)
}

/// The folder that holds the engine's `assets` folder: the one --assets named, else the nearest folder at
/// or above the current one that has `assets/rigs`.
fn asset_root() -> Result<PathBuf, Error> {
    if let Some(dir) = ASSETS.with(|a| a.borrow().clone()) {
        return Ok(dir);
    }
    let mut dir = std::env::current_dir().map_err(|e| Error::new(ErrorKind::Value, format!("cannot tell the current folder: {e}")))?;
    loop {
        if dir.join("assets").join("rigs").is_dir() {
            return Ok(dir);
        }
        if !dir.pop() {
            return Err(Error::new(ErrorKind::Value, "cannot find the engine's assets folder from here").with_hint("run goal inside the engine's folder, or pass --assets <the folder that holds assets>"));
        }
    }
}

/// The path of a rig file. Only a plain name is taken, so these words can reach nothing but rig files.
fn rig_file(name: &Value) -> Result<(String, PathBuf), Error> {
    let Value::Str(name) = name else {
        return Err(Error::new(ErrorKind::Type, format!("a rig is named by a string, got {}", name.describe())));
    };
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(Error::new(ErrorKind::Value, format!("{name} is not a rig name: letters, digits, _ and - only")));
    }
    Ok((name.to_string(), asset_root()?.join("assets").join("rigs").join(format!("{name}.rig.json"))))
}

/// Where the original of a rig file is kept after its first edit.
fn backup_file(name: &str) -> PathBuf {
    let dir = SESSION_PATH
        .with(|p| p.borrow().as_ref().and_then(|p| p.parent().map(Path::to_path_buf)))
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from(".goal"));
    dir.join("backup").join(format!("{name}.rig.json"))
}

fn file_error(what: &str, path: &Path, e: impl std::fmt::Display) -> Error {
    Error::new(ErrorKind::Value, format!("cannot {what} {}: {e}", path.display()))
}

fn word_rig_read(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (name, path) = rig_file(&a[0])?;
    let text = fs::read_to_string(&path).map_err(|e| file_error("read the rig file", &path, e).with_hint(format!("is {name} a rig? The rig files are in assets/rigs")))?;
    let json = Json::parse(&text).map_err(|e| file_error("understand the rig file", &path, e))?;
    Ok(Value::map(vec![("path".into(), Value::str(&path.display().to_string())), ("data".into(), convert::from_json(&json))]))
}

fn word_rig_write(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (name, path) = rig_file(&a[0])?;
    let json = convert::to_json(&a[1])?;
    if !matches!(json, Json::Obj(_)) {
        return Err(Error::new(ErrorKind::Type, format!("a rig file holds one map, got {}", a[1].describe())));
    }
    // these words change a rig that exists; they do not make one
    let old = fs::read_to_string(&path).map_err(|e| file_error("read the rig file", &path, e))?;
    let backup = backup_file(&name);
    if !backup.exists() {
        if let Some(dir) = backup.parent() {
            fs::create_dir_all(dir).map_err(|e| file_error("make the folder", dir, e))?;
        }
        fs::write(&backup, old.as_bytes()).map_err(|e| file_error("keep a copy of the original as", &backup, e))?;
    }
    // the layout the engine itself writes (two spaces, one element a line, a final line break), with the
    // line endings the file already has: an edit then shows in git as the changed numbers and nothing else
    let mut text = json.write_pretty();
    text.push('\n');
    if old.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    fs::write(&tmp, text.as_bytes()).and_then(|_| fs::rename(&tmp, &path)).map_err(|e| file_error("write the rig file", &path, e))?;
    Ok(Value::str(&path.display().to_string()))
}

fn word_rig_restore(_: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let (name, path) = rig_file(&a[0])?;
    let backup = backup_file(&name);
    let original = fs::read(&backup).map_err(|_| Error::new(ErrorKind::Value, format!("there is no kept copy of the rig {name}: it has not been edited from here")))?;
    fs::write(&path, original).map_err(|e| file_error("write the rig file", &path, e))?;
    let _ = fs::remove_file(&backup);
    Ok(Value::str(&path.display().to_string()))
}

fn word_exit(_: &mut Interp, _: &[Value]) -> Result<Value, Error> {
    QUIT.with(|q| q.set(true));
    Ok(Value::Nil)
}

fn word_status(it: &mut Interp, _: &[Value]) -> Result<Value, Error> {
    let session = SESSION_PATH.with(|p| p.borrow().clone());
    let mut names: Vec<String> = it.user_names().iter().map(|n| n.to_string()).collect();
    names.sort();
    Ok(Value::map(vec![
        ("engine".into(), Value::str(&it.host_description())),
        ("session".into(), session.map(|p| Value::str(&p.display().to_string())).unwrap_or(Value::Nil)),
        ("yours".into(), Value::vec(names.iter().map(|n| Value::str(n)).collect())),
    ]))
}

fn word_forget(it: &mut Interp, a: &[Value]) -> Result<Value, Error> {
    let Some(name) = a[0].key_name() else {
        return Err(Error::new(ErrorKind::Type, format!("forget needs a name, (forget 'name); got {}", a[0].describe())));
    };
    if it.is_system_word(&name) {
        return Err(Error::new(ErrorKind::Value, format!("{name} is one of the system's words, not one of yours")));
    }
    let gone = it.undefine(&name);
    FORGOTTEN.with(|f| f.borrow_mut().push(name.to_string()));
    Ok(Value::Bool(gone))
}

// ---------------------------------------------------------------------------------------------
// evaluating and printing
// ---------------------------------------------------------------------------------------------

/// One line for people: `error [kind] file: line L, col C: message` and the hint under it.
fn describe(e: &Error) -> String {
    let mut text = format!("[{}] ", e.kind_word());
    if let Some(file) = e.file.as_deref().filter(|f| !f.is_empty()) {
        text.push_str(&format!("{file}: "));
    }
    if e.line > 0 {
        text.push_str(&format!("line {}, col {}: ", e.line, e.col));
    }
    text.push_str(&e.message);
    if let Some(code) = e.code {
        text.push_str(&format!(" (engine code {code})"));
    }
    if let Some(hint) = e.hint.as_deref().filter(|h| !h.is_empty()) {
        text.push_str(&format!("\n  hint: {hint}"));
    }
    if !e.trace.is_empty() {
        text.push_str(&format!("\n  inside: {}", e.trace.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(" < ")));
    }
    text
}

/// 2 for "the engine could not be reached", 1 for every other failure: the same split as wpctl.
fn exit_code(e: &Error) -> i32 {
    match e.kind {
        ErrorKind::Host(HostErrorKind::NoServer | HostErrorKind::Gone | HostErrorKind::Timeout | HostErrorKind::BadReply | HostErrorKind::Io) => 2,
        _ => 1,
    }
}

/// Evaluates text form by form, recording what each form defined. Stops at the first error.
fn eval_text(it: &mut Interp, session: &mut Session, src: &str, file: &str, on_output: &mut dyn FnMut(&str), on_value: &mut dyn FnMut(&Value)) -> Result<Value, Error> {
    let forms = it.read_forms(src, file)?;
    let mut last = Value::Nil;
    for form in forms {
        let result = it.eval_form(&form.value, form.pos);
        let out = it.take_output();
        if !out.is_empty() {
            on_output(&out);
        }
        match result {
            Ok(v) => {
                session.record(it, Some((&form.value, &src[form.start..form.end])));
                on_value(&v);
                last = v;
            }
            Err(e) => {
                session.record(it, None);
                session.save(it);
                return Err(e);
            }
        }
        if QUIT.with(|q| q.get()) {
            break;
        }
    }
    session.save(it);
    Ok(last)
}

/// A short description of a value too large to print: what it is and how big.
fn summary(json: &Json) -> Json {
    match json {
        Json::Obj(o) => Json::Obj(vec![
            (String::from("kind"), Json::Str(String::from("map"))),
            (String::from("keys"), Json::Arr(o.iter().take(40).map(|(k, _)| Json::Str(k.clone())).collect())),
            (String::from("entries"), Json::Int(o.len() as i64)),
        ]),
        Json::Arr(a) => Json::Obj(vec![(String::from("kind"), Json::Str(String::from("list"))), (String::from("length"), Json::Int(a.len() as i64))]),
        Json::Str(s) => Json::Obj(vec![(String::from("kind"), Json::Str(String::from("string"))), (String::from("characters"), Json::Int(s.chars().count() as i64))]),
        _ => Json::Obj(vec![(String::from("kind"), Json::Str(String::from("value")))]),
    }
}

/// The one line `-e` prints for a value. A value over the limit is written to a file and described instead.
fn value_line(v: &Value, o: &Options) -> String {
    if o.lisp {
        return v.to_string();
    }
    let json = convert::to_json_lossy(v);
    let line = json.write();
    if o.full || line.len() <= MAX_LINE {
        return line;
    }
    let dir = o.session.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(std::env::temp_dir);
    let file = dir.join("last-value.json");
    let written = fs::create_dir_all(&dir).and_then(|_| fs::write(&file, line.as_bytes()));
    let mut o2: Vec<(String, Json)> = vec![(String::from("too_big"), Json::Bool(true)), (String::from("bytes"), Json::Int(line.len() as i64))];
    match written {
        Ok(()) => o2.push((String::from("file"), Json::Str(std::path::absolute(&file).unwrap_or(file).display().to_string()))),
        Err(e) => o2.push((String::from("file_error"), Json::Str(e.to_string()))),
    }
    o2.push((String::from("value"), summary(&json)));
    o2.push((String::from("hint"), Json::Str(String::from("the whole value is in the file; ask for a part of it, such as (-> value key), or pass --full"))));
    Json::Obj(o2).write()
}

fn run_eval(it: &mut Interp, session: &mut Session, code: &str, o: &Options) -> i32 {
    // what the form prints goes to stderr, so stdout is exactly one line of JSON
    let result = eval_text(it, session, code, "", &mut |out| eprint!("{out}"), &mut |_| {});
    match result {
        Ok(v) => {
            println!("{}", value_line(&v, o));
            0
        }
        Err(e) => {
            println!("{}", error_json(&e).write());
            exit_code(&e)
        }
    }
}

fn run_files(it: &mut Interp, session: &mut Session, files: &[PathBuf]) -> i32 {
    for path in files {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("goal: cannot read {}: {e}", path.display());
                return 2;
            }
        };
        let label = path.display().to_string();
        if let Err(e) = eval_text(it, session, &text, &label, &mut |out| print!("{out}"), &mut |_| {}) {
            let _ = io::stdout().flush();
            eprintln!("error {}", describe(&e));
            return exit_code(&e);
        }
        if QUIT.with(|q| q.get()) {
            break;
        }
    }
    0
}

/// The prompt, and the same loop without prompts when the input is a pipe.
fn run_prompt(it: &mut Interp, session: &mut Session, interactive: bool) -> i32 {
    if interactive {
        println!("GOAL for World Planner. Talking to: {}.", it.host_description());
        println!("(help) lists the words, (lt) asks the engine who it is, (e) leaves. Your definitions are kept between runs.");
    }
    let stdin = io::stdin();
    let mut pending = String::new();
    let mut worst = 0;
    loop {
        if interactive {
            print!("{}", if pending.is_empty() { "g> " } else { ".. " });
            let _ = io::stdout().flush();
        }
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                eprintln!("goal: cannot read the input: {e}");
                return 2;
            }
        }
        pending.push_str(&line);
        if pending.trim().is_empty() {
            pending.clear();
            continue;
        }
        if let Err(e) = it.read_forms(&pending, "") {
            if Interp::is_incomplete(&e) {
                continue; // an open bracket or string: the form goes on in the next line
            }
        }
        let mut src = std::mem::take(&mut pending);
        if src.trim() == "(:status)" {
            src = String::from("(status)");
        }
        let result = eval_text(it, session, &src, "", &mut |out| print!("{out}"), &mut |v| println!("{v}"));
        if let Err(e) = result {
            let _ = io::stdout().flush();
            eprintln!("error {}", describe(&e));
            worst = worst.max(exit_code(&e));
        }
        if QUIT.with(|q| q.get()) {
            break;
        }
    }
    if !pending.trim().is_empty() {
        if let Err(e) = it.read_forms(&pending, "") {
            eprintln!("error {}", describe(&e));
            worst = worst.max(1);
        }
    }
    if interactive { 0 } else { worst }
}

fn real_main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let o = match parse_options(&args) {
        Ok(Some(o)) => o,
        Ok(None) => {
            println!("{USAGE}");
            return 0;
        }
        Err(message) => {
            eprintln!("goal: {message}\n{USAGE}");
            return 2;
        }
    };
    if o.reset {
        return match &o.session {
            Some(path) => match fs::remove_file(path) {
                Ok(()) => {
                    eprintln!("goal: the session {} is cleared", path.display());
                    0
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    eprintln!("goal: there was no session at {}", path.display());
                    0
                }
                Err(e) => {
                    eprintln!("goal: cannot remove {}: {e}", path.display());
                    2
                }
            },
            None => 0,
        };
    }

    let mut it = Interp::new();
    if let Some(steps) = o.steps {
        it.set_step_budget(steps);
    }
    match &o.headless {
        Some(exe) => {
            let mut host = ProcHost::new(exe.clone());
            if let Some(dir) = &o.assets {
                host = host.with_asset_root(dir.clone());
            }
            if let Some(t) = o.timeout {
                host = host.with_timeout(t);
            }
            it.set_host(Box::new(host));
        }
        None => {
            let mut host = TcpHost::new(o.port).with_wait(o.wait);
            if let Some(t) = o.timeout {
                host = host.with_read_timeout(t);
            }
            it.set_host(Box::new(host));
        }
    }
    for word in LISTENER_WORDS.iter() {
        it.add_native(word);
    }
    let mut session = match &o.session {
        Some(path) => Session::load(path, &mut it),
        None => Session::off(),
    };
    SESSION_PATH.with(|p| *p.borrow_mut() = session.path.clone());
    ASSETS.with(|a| *a.borrow_mut() = o.assets.clone());

    let code = if let Some(code) = &o.eval {
        run_eval(&mut it, &mut session, code, &o)
    } else if !o.files.is_empty() {
        run_files(&mut it, &mut session, &o.files)
    } else {
        run_prompt(&mut it, &mut session, io::stdin().is_terminal())
    };
    let _ = io::stdout().flush();
    // a definition that did not reach the session file must not look like a clean run
    if code == 0 && session.failed { 2 } else { code }
}

fn main() {
    // The interpreter keeps its own stack on the heap, but the reader, the compiler and the printer
    // recurse (to a fixed depth). A large native stack makes those limits safe on every platform.
    let worker = std::thread::Builder::new().name(String::from("goal")).stack_size(256 * 1024 * 1024).spawn(real_main);
    let code = match worker {
        Ok(handle) => handle.join().unwrap_or(3),
        Err(e) => {
            eprintln!("goal: cannot start: {e}");
            3
        }
    };
    std::process::exit(code);
}
