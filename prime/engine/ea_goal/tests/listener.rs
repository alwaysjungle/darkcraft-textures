//! The `goal` program end to end (GOAL.md Part 4): one-shot `-e`, files, piped input, the saved session.
//! Every test runs the real binary in its own empty folder.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A fresh empty folder for one test.
fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ea_goal_listener_{}_{}_{}", std::process::id(), tag, NEXT.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temp folder");
    dir
}

struct Ran {
    code: i32,
    out: String,
    err: String,
}

/// Runs `goal` in `dir` with these arguments and this standard input.
fn goal_in(dir: &Path, args: &[&str], input: &str) -> Ran {
    let mut child = Command::new(env!("CARGO_BIN_EXE_goal"))
        .current_dir(dir)
        .args(args)
        .env_remove("GOAL_PORT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("goal starts");
    child.stdin.take().expect("stdin").write_all(input.as_bytes()).expect("write stdin");
    let output = child.wait_with_output().expect("goal ends");
    Ran {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        err: String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n"),
    }
}

/// `goal -e CODE` in `dir`.
fn e(dir: &Path, code: &str) -> Ran {
    goal_in(dir, &["-e", code], "")
}

/// A port on which nothing listens.
fn dead_port() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    port.to_string()
}

/// -e prints the value as exactly one line of JSON and exits 0.
#[test]
fn eval_prints_one_line_of_json_and_exits_zero() {
    let dir = folder("json");
    let r = e(&dir, r#"{:sum (+ 1 2) :list [1 2.5 "x"] :flag #t :none nil :name 'idle}"#);
    assert_eq!((r.code, r.out.as_str(), r.err.as_str()), (0, "{\"sum\":3,\"list\":[1,2.5,\"x\"],\"flag\":true,\"none\":null,\"name\":\"idle\"}\n", ""));
}

/// Several forms may be given; the last value is the answer. -e may be repeated.
#[test]
fn eval_takes_several_forms_and_prints_the_last_value() {
    let dir = folder("several");
    assert_eq!(e(&dir, "(define a 2) (define b 3) (* a b)").out, "6\n");
    assert_eq!(goal_in(&dir, &["-e", "(define c 10)", "-e", "(+ a b c)"], "").out, "15\n");
}

/// What a form prints goes to stderr, so stdout stays one line of JSON.
#[test]
fn printed_text_goes_to_stderr_under_eval() {
    let dir = folder("print");
    let r = e(&dir, r#"(print "working") (format #t "~D frames~%" 12) 7"#);
    assert_eq!((r.out.as_str(), r.err.as_str()), ("7\n", "working\n12 frames\n"));
}

/// A failing form prints the error as JSON on stdout and exits 1; the JSON has the kind, message, hint and place.
#[test]
fn a_failing_form_prints_the_error_as_json_and_exits_one() {
    let dir = folder("error");
    let r = e(&dir, "(define x 1)\n  (car x)");
    assert_eq!(r.code, 1);
    assert!(r.out.starts_with("{\"error\":{\"kind\":\"type\","), "{}", r.out);
    assert!(r.out.contains("\"line\":2,\"col\":3"), "{}", r.out);
    assert_eq!(r.out.lines().count(), 1);
    let r = e(&dir, "(prnt 1)");
    assert!(r.out.contains("\"kind\":\"unbound\"") && r.out.contains("did you mean print"), "{}", r.out);
}

/// When nothing listens on the port, an engine call fails with kind no-server and the exit code is 2, as with wpctl.
#[test]
fn an_unreachable_engine_exits_two() {
    let dir = folder("noserver");
    let port = dead_port();
    let r = goal_in(&dir, &["--port", &port, "-e", "(engine.ping)"], "");
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.out.contains("\"kind\":\"no-server\"") && r.out.contains("\"method\":\"engine.ping\""), "{}", r.out);
    let r = goal_in(&dir, &["--port", &port, "-e", "(try (engine.ping) (catch err (-> err kind)))"], "");
    assert_eq!((r.code, r.out.as_str()), (0, "\"no-server\"\n"));
}

/// A wrong command line prints the usage on stderr and exits 2.
#[test]
fn a_wrong_command_line_exits_two_with_the_usage() {
    let dir = folder("usage");
    for args in [&["--bogus"][..], &["--port"][..], &["--port", "x", "-e", "1"][..], &["-e", "1", "file.lisp"][..]] {
        let r = goal_in(&dir, args, "");
        assert_eq!(r.code, 2, "{args:?}");
        assert!(r.err.contains("usage: goal") && r.out.is_empty(), "{args:?}: {}", r.err);
    }
    let r = goal_in(&dir, &["--help"], "");
    assert!(r.code == 0 && r.out.contains("usage: goal"));
}

/// Definitions live on between runs: a function exactly as it was written, data as data.
#[test]
fn definitions_persist_between_runs() {
    let dir = folder("session");
    assert_eq!(e(&dir, "(defun twice (x) ; doubles its argument\n  (* 2 x))").code, 0);
    assert_eq!(e(&dir, r#"(define cfg {:fps 30 :roles ["hand.L" "hand.R"]}) (defmacro unless-zero (x body) `(if (zero? ,x) #f ,body)) (define n 5)"#).code, 0);
    assert_eq!(e(&dir, "(set! n (+ n 1)) (list (twice n) (-> cfg roles 1) (unless-zero n 'ok))").out, "[12,\"hand.R\",\"ok\"]\n");
    assert_eq!(e(&dir, "n").out, "6\n");
    let session = std::fs::read_to_string(dir.join(".goal/session.lisp")).expect("the session file exists").replace("\r\n", "\n");
    assert!(session.contains("(defun twice (x) ; doubles its argument\n  (* 2 x))"), "{session}");
    assert!(session.contains(r#"(define cfg '{:fps 30 :roles ["hand.L" "hand.R"]})"#), "{session}");
    assert!(session.contains("(define n 6)") && !session.contains("(define n 5)"), "{session}");
    assert!(session.find("twice").unwrap() < session.find("cfg").unwrap(), "first-definition order is kept");
    assert_eq!(std::fs::read_to_string(dir.join(".goal/.gitignore")).expect("a .gitignore keeps the session out of git"), "*\n");
}

/// A clip made by defclip is saved as its data, so the next run has it without asking the engine anything.
#[test]
fn a_clip_is_saved_as_data() {
    let dir = folder("clip");
    let port = dead_port();
    let r = goal_in(&dir, &["--port", &port, "-e", r#"(defclip hi (:units "leg") (beat 0 :pose "idle") (after 20 (target hand.R :dir [0 1 0] :reach 0.7 :space "rig:upperarm.R")))"#], "");
    assert_eq!(r.code, 0, "{}", r.out);
    let r = goal_in(&dir, &["--port", &port, "-e", "(-> hi beats beats 1 targets hand.R reach)"], "");
    assert_eq!((r.code, r.out.as_str()), (0, "0.7\n"));
}

/// A stand-in engine for one call: it takes one connection, answers the first request with `result` and
/// gives back the request line it got. It waits at most 20 s for `goal` to connect, so a client that never
/// connects fails the test instead of hanging it.
fn answer_once(result: &'static str) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port().to_string();
    let server = std::thread::spawn(move || {
        listener.set_nonblocking(true).expect("nonblocking");
        let started = std::time::Instant::now();
        let stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(_) if started.elapsed().as_secs() < 20 => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(_) => return String::from("(goal never connected)"),
            }
        };
        stream.set_nonblocking(false).expect("blocking");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("a request line");
        let mut stream = stream;
        stream.write_all(format!("{{\"id\":1,\"jsonrpc\":\"2.0\",\"result\":{result}}}\n").as_bytes()).expect("reply");
        line
    });
    (port, server)
}

/// What the definition of a clip warned about is kept with the session, so a check in a LATER run of `goal`
/// still carries it. One `goal -e` per step is how an agent works, and a warning that lived for one run only
/// would be lost exactly there.
#[test]
fn the_notes_of_a_clip_live_on_between_runs() {
    let dir = folder("notes");
    let port = dead_port();
    let head = r#"(defclip nv (:units "leg") (beat 0 "rest" :pose "idle") (after 14 "up" (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R"))"#;
    let r = goal_in(&dir, &["--port", &port, "-e", &format!(r#"{head} (after 16 "down" (free hand.R)))"#)], "");
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(r.out.contains("freed here and not placed again"), "the definition warns: {}", r.out);
    let session = std::fs::read_to_string(dir.join(".goal/session.lisp")).expect("the session file exists");
    assert!(session.contains("(define *clip-notes* ") && session.contains("freed here and not placed again"), "{session}");

    // the next run has the notes, with no engine to ask
    let r = goal_in(&dir, &["--port", &port, "-e", r#"(get *clip-notes* "nv")"#], "");
    assert!(r.code == 0 && r.out.contains("freed here and not placed again"), "{} {}", r.out, r.err);

    // and a check in a run of its own carries them, next to what the engine says
    let (live, server) = answer_once(r#"{"pass":false,"score":72.0,"fails":["pop upperarm.R 41 deg at frame 30"],"hints":[],"frames":31,"numbers":{}}"#);
    let r = goal_in(&dir, &["--port", &live, "--wait", "5", "-e", "(check nv)"], "");
    let request = server.join().expect("the server thread ends");
    assert!(request.contains("\"method\":\"anim.check\""), "{request}");
    assert!(!request.contains("freed here"), "the engine is not sent the notes: {request}");
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    assert!(r.out.contains("\"notes\":[") && r.out.contains("freed here and not placed again") && r.out.contains("pop upperarm.R 41 deg"), "{}", r.out);

    // a new definition of the clip replaces them, in the session as well
    let r = goal_in(&dir, &["--port", &port, "-e", &format!(r#"{head} (after 16 "down" :pose "idle"))"#)], "");
    assert_eq!(r.code, 0, "{} {}", r.out, r.err);
    let r = goal_in(&dir, &["--port", &port, "-e", r#"(get *clip-notes* "nv" [])"#], "");
    assert!(r.code == 0 && !r.out.contains("freed here"), "{} {}", r.out, r.err);
    let session = std::fs::read_to_string(dir.join(".goal/session.lisp")).expect("the session file exists");
    assert!(!session.contains("freed here"), "{session}");
}

/// (engine-load "file") has the engine evaluate a file: its text goes to goal.eval as it is.
#[test]
fn engine_load_sends_a_file_into_the_engine() {
    let dir = folder("engine_load");
    std::fs::write(dir.join("demo.lisp"), "; a comment with \"quotes\" and a \\ backslash\n(define n 5)\n(+ n 1)\n").unwrap();
    let (port, server) = answer_once(r#"{"value": 6}"#);
    let r = goal_in(&dir, &["--port", &port, "--wait", "5", "-e", r#"(engine-load "demo.lisp")"#], "");
    let request = server.join().expect("the server thread ends");
    assert_eq!((r.code, r.out.as_str()), (0, "{\"value\":6}\n"), "{}", r.err);
    assert!(request.contains("\"method\":\"goal.eval\""), "{request}");
    assert!(request.contains(r#"; a comment with \"quotes\" and a \\ backslash\n(define n 5)\n(+ n 1)\n"#), "the file's text arrives unchanged: {request}");
    // a file that is not there is an error here, before anything is sent
    let r = goal_in(&dir, &["--port", &dead_port(), "-e", r#"(engine-load "nothing.lisp")"#], "");
    assert_eq!(r.code, 1, "{}", r.out);
    assert!(r.out.contains("engine-load: cannot read nothing.lisp"), "{}", r.out);
}

/// --no-session neither loads nor saves; --session names another file; --reset forgets.
#[test]
fn the_session_can_be_switched_off_moved_and_reset() {
    let dir = folder("flags");
    assert_eq!(goal_in(&dir, &["--no-session", "-e", "(define a 1)"], "").code, 0);
    assert!(!dir.join(".goal").exists());
    assert_eq!(goal_in(&dir, &["--session", "mine.lisp", "-e", "(define a 41)"], "").code, 0);
    assert!(dir.join("mine.lisp").exists() && !dir.join(".goal").exists());
    assert_eq!(goal_in(&dir, &["--session", "mine.lisp", "-e", "(+ a 1)"], "").out, "42\n");
    assert_eq!(e(&dir, "a").code, 1, "the default session does not know a");
    assert_eq!(goal_in(&dir, &["--session", "mine.lisp", "--reset"], "").code, 0);
    assert!(!dir.join("mine.lisp").exists());
    assert_eq!(goal_in(&dir, &["--session", "mine.lisp", "-e", "a"], "").code, 1);
}

/// (forget 'name) removes a definition from the run and from the saved session.
#[test]
fn forget_removes_a_definition_for_good() {
    let dir = folder("forget");
    e(&dir, "(define a 1) (define b 2)");
    assert_eq!(e(&dir, "(forget 'a)").out, "true\n");
    assert_eq!(e(&dir, "a").code, 1);
    assert_eq!(e(&dir, "b").out, "2\n");
    assert!(e(&dir, "(forget 'car)").out.contains("one of the system's words"));
}

/// A function made inside another function cannot be written down; the session says so instead of saving something wrong.
#[test]
fn a_closure_over_local_variables_is_reported_not_saved() {
    let dir = folder("closure");
    assert_eq!(e(&dir, "(define counter (let ((n 0)) (lambda () (set! n (+ n 1)) n))) (counter) (counter)").out, "2\n");
    let session = std::fs::read_to_string(dir.join(".goal/session.lisp")).expect("session");
    assert!(session.contains(";; counter is not saved"), "{session}");
    assert_eq!(e(&dir, "(counter)").code, 1);
}

/// A session file that does not read is left exactly as it is, and the run goes on without one.
#[test]
fn a_broken_session_file_is_left_alone() {
    let dir = folder("broken");
    std::fs::create_dir_all(dir.join(".goal")).unwrap();
    let broken = "(define a 1)\n(define b (list 1 2\n";
    std::fs::write(dir.join(".goal/session.lisp"), broken).unwrap();
    let r = e(&dir, "(define c 3) c");
    assert_eq!((r.code, r.out.as_str()), (0, "3\n"));
    assert!(r.err.contains("does not read") && r.err.contains("--reset"), "{}", r.err);
    assert_eq!(std::fs::read_to_string(dir.join(".goal/session.lisp")).unwrap(), broken);
}

/// One definition in the session that fails is skipped with a message; the others load.
#[test]
fn a_failing_session_entry_is_skipped() {
    let dir = folder("skip");
    std::fs::create_dir_all(dir.join(".goal")).unwrap();
    std::fs::write(dir.join(".goal/session.lisp"), "(define a 1)\n(define b (car 5))\n(define c 3)\n").unwrap();
    let r = e(&dir, "(+ a c)");
    assert_eq!((r.code, r.out.as_str()), (0, "4\n"));
    assert!(r.err.contains("session") && r.err.contains("skipped"), "{}", r.err);
}

/// A file is run form by form; what it prints goes to stdout; an error names the file and the line and exits 1.
#[test]
fn files_are_run_and_errors_name_the_file_and_line() {
    let dir = folder("file");
    std::fs::write(dir.join("ok.lisp"), "(defun area (w h) (* w h))\r\n(print (area 3 4))\r\n").unwrap();
    std::fs::write(dir.join("bad.lisp"), "(print \"start\")\n\n(print (area 1))\n(print \"never\")\n").unwrap();
    let r = goal_in(&dir, &["ok.lisp"], "");
    assert_eq!((r.code, r.out.as_str()), (0, "12\n"));
    let r = goal_in(&dir, &["ok.lisp", "bad.lisp"], "");
    assert_eq!(r.code, 1);
    assert_eq!(r.out, "12\nstart\n");
    assert!(r.err.contains("[arity]") && r.err.contains("bad.lisp") && r.err.contains("line 3"), "{}", r.err);
    assert_eq!(goal_in(&dir, &["missing.lisp"], "").code, 2);
    assert_eq!(e(&dir, "(area 5 6)").out, "30\n", "what a file defines is kept in the session");
}

/// (load "file") and GOAL's (ml "file") evaluate a file from inside the listener.
#[test]
fn load_and_ml_evaluate_a_file() {
    let dir = folder("load");
    std::fs::write(dir.join("defs.lisp"), "(define loaded 7)\n(defun inc (x) (+ x 1))\n(inc loaded)\n").unwrap();
    assert_eq!(e(&dir, r#"(load "defs.lisp")"#).out, "8\n");
    assert_eq!(e(&dir, "(inc loaded)").out, "8\n");
    assert_eq!(e(&dir, r#"(ml "defs.lisp")"#).out, "8\n");
    let r = e(&dir, r#"(load "nope.lisp")"#);
    assert!(r.code == 1 && r.out.contains("cannot read nope.lisp"), "{}", r.out);
}

/// Piped input is evaluated form by form: each value is printed, a form may span lines, an error does not stop the rest.
#[test]
fn piped_input_is_evaluated_form_by_form() {
    let dir = folder("pipe");
    let r = goal_in(&dir, &[], "(define z 9)\n(* z\n   2)\n(oops)\n(list z \"s\")\n(:status)\n");
    assert_eq!(r.code, 1, "one form failed");
    let lines: Vec<&str> = r.out.lines().collect();
    assert_eq!(&lines[..3], &["9", "18", "(9 \"s\")"]);
    assert!(lines[3].starts_with("{:engine "), "{}", lines[3]);
    assert!(r.err.contains("[unbound]") && r.err.contains("oops"), "{}", r.err);
    let r = goal_in(&dir, &[], "(+ 1\n");
    assert!(r.code == 1 && r.err.contains("never closed"), "{}", r.err);
    let r = goal_in(&dir, &[], "(print \"a\")\n(e)\n(print \"b\")\n");
    assert_eq!((r.code, r.out.as_str()), (0, "a\nnil\nnil\n"));
}

/// A value too large for one sensible line is written to a file and described; --full prints it all.
#[test]
fn a_huge_value_goes_to_a_file_unless_full_is_given() {
    let dir = folder("big");
    let r = e(&dir, "(range 30000)");
    assert_eq!(r.code, 0);
    assert!(r.out.starts_with("{\"too_big\":true,\"bytes\":") && r.out.contains("\"length\":30000"), "{}", &r.out[..200.min(r.out.len())]);
    assert!(r.out.len() < 1000);
    let saved = std::fs::read_to_string(dir.join(".goal/last-value.json")).expect("the value was written to a file");
    assert!(saved.starts_with("[0,1,2,3,") && saved.ends_with(",29999]"));
    let r = goal_in(&dir, &["--full", "-e", "(range 30000)"], "");
    assert!(r.out.len() > 100000 && r.out.starts_with("[0,1,2,"));
}

/// --lisp prints the value as Lisp text; --steps lowers the budget so a runaway form stops sooner.
#[test]
fn lisp_output_and_the_step_budget_can_be_chosen() {
    let dir = folder("opts");
    assert_eq!(goal_in(&dir, &["--lisp", "-e", "(list 1 'a \"s\" :k 2.0)"], "").out, "(1 a \"s\" :k 2.0)\n");
    let r = goal_in(&dir, &["--steps", "5000", "-e", "(while #t 1)"], "");
    assert_eq!(r.code, 1);
    assert!(r.out.contains("\"kind\":\"limit\"") && r.out.contains("5000 steps"), "{}", r.out);
}

/// End to end over a real socket: a reply is kept in the session as data, so a later run needs no engine for it.
#[test]
fn an_engine_reply_is_kept_as_data() {
    let dir = folder("wire");
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().expect("addr").port().to_string();
    let server = std::thread::spawn(move || {
        // wait at most 20 s for goal to connect, so a client that never connects fails the test instead of hanging it
        listener.set_nonblocking(true).expect("nonblocking");
        let started = std::time::Instant::now();
        let stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(_) if started.elapsed().as_secs() < 20 => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(_) => return String::from("(goal never connected)"),
            }
        };
        stream.set_nonblocking(false).expect("blocking");
        let mut reader = BufReader::new(stream.try_clone().expect("clone"));
        let mut line = String::new();
        reader.read_line(&mut line).expect("a request line");
        let mut stream = stream;
        stream.write_all(b"{\"id\":1,\"jsonrpc\":\"2.0\",\"result\":{\"pong\":true,\"api\":1,\"version\":\"0.1.0\"}}\n").expect("reply");
        line
    });
    let r = goal_in(&dir, &["--port", &port, "--wait", "5", "-e", "(define who (engine.ping)) (-> who version)"], "");
    let request = server.join().expect("the server thread ends");
    assert_eq!((r.code, r.out.as_str()), (0, "\"0.1.0\"\n"), "{}", r.err);
    assert!(request.contains("\"method\":\"engine.ping\"") && request.ends_with('\n'), "{request}");
    let r = goal_in(&dir, &["--port", &port, "-e", "(-> who pong)"], "");
    assert_eq!((r.code, r.out.as_str()), (0, "true\n"), "no engine is running now; the value comes from the session");
}

const TEST_RIG: &str = "{\n  \"name\": \"test\",\n  \"source\": \"assets/characters/test.glb\",\n  \"bones\": [\n    {\n      \"name\": \"Hips\",\n      \"parent\": null,\n      \"role\": \"pelvis\",\n      \"mass\": 0.6,\n      \"limits\": {\n        \"x\": [\n          -35.0,\n          35.0\n        ],\n        \"y\": [\n          -50.0,\n          50.0\n        ]\n      }\n    },\n    {\n      \"name\": \"Head\",\n      \"parent\": \"Hips\",\n      \"role\": \"head\",\n      \"mass\": 0.4\n    }\n  ],\n  \"chains\": {},\n  \"contacts\": {},\n  \"sockets\": {},\n  \"springs\": {}\n}\n";

/// An engine folder with one rig file in it, and no engine running.
fn rig_folder(tag: &str) -> (PathBuf, String) {
    let dir = folder(tag);
    std::fs::create_dir_all(dir.join("assets/rigs")).unwrap();
    std::fs::write(dir.join("assets/rigs/test.rig.json"), TEST_RIG).unwrap();
    (dir, dead_port())
}

/// (set-limit! ...) edits the rig file: only the two numbers change, the layout stays, a copy of the original
/// is kept, and (rig-restore!) puts the original back.
#[test]
fn a_rig_limit_is_edited_in_place_and_can_be_restored() {
    let (dir, port) = rig_folder("rig");
    let r = goal_in(&dir, &["--port", &port, "-e", r#"(set-limit! 'pelvis 'x -20 25 "test")"#], "");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"edited\":") && r.out.contains("\"checked\":false") && r.out.contains("\"limits\":[-20,25]"), "{}", r.out);
    let edited = std::fs::read_to_string(dir.join("assets/rigs/test.rig.json")).unwrap();
    assert_eq!(edited, TEST_RIG.replace("-35.0,\n          35.0", "-20.0,\n          25.0"), "only the two numbers change");
    assert_eq!(std::fs::read_to_string(dir.join(".goal/backup/test.rig.json")).unwrap(), TEST_RIG);
    let r = goal_in(&dir, &["--port", &port, "-e", r#"(-> (rig-bone "pelvis" "test") limits x)"#], "");
    assert_eq!(r.out, "[-20.0,25.0]\n");
    let r = goal_in(&dir, &["--port", &port, "-e", r#"(set-limit! "head" "z" -10 10 "test") (-> (rig-bone 'head "test") limits)"#], "");
    assert_eq!(r.out, "{\"z\":[-10.0,10.0]}\n", "a bone without limits gets them");
    let r = goal_in(&dir, &["--port", &port, "-e", r#"(rig-restore! "test")"#], "");
    assert!(r.code == 0 && r.out.contains("\"restored\":"), "{}", r.out);
    assert_eq!(std::fs::read_to_string(dir.join("assets/rigs/test.rig.json")).unwrap(), TEST_RIG);
    assert!(!dir.join(".goal/backup/test.rig.json").exists());
    assert_eq!(goal_in(&dir, &["--port", &port, "-e", r#"(rig-restore! "test")"#], "").code, 1, "nothing left to restore");
}

/// The rig words check what they are given, and the file is untouched when they refuse.
#[test]
fn rig_edits_are_checked_before_the_file_is_touched() {
    let (dir, port) = rig_folder("rigcheck");
    let run = |code: &str| goal_in(&dir, &["--port", &port, "-e", code], "");
    assert!(run(r#"(set-limit! 'plevis 'x -20 20 "test")"#).out.contains("did you mean pelvis"));
    assert!(run(r#"(set-limit! 'pelvis 'w -20 20 "test")"#).out.contains("axis"));
    assert!(run(r#"(set-limit! 'pelvis 'x 30 20 "test")"#).out.contains("above the upper limit"));
    assert!(run(r#"(set-limit! 'pelvis 'x -20 20 "nope")"#).out.contains("cannot read the rig file"));
    assert!(run(r#"(set-limit! 'pelvis 'x -20 20 "../../secret")"#).out.contains("is not a rig name"));
    assert!(run(r#"(set-socket! "grip" :bone 'head "test")"#).out.contains("\"kind\""));
    assert_eq!(std::fs::read_to_string(dir.join("assets/rigs/test.rig.json")).unwrap(), TEST_RIG);
    assert!(!dir.join(".goal/backup").exists(), "a refused edit keeps no copy either");
}

/// Mass, proportions, sockets and springs are edited the same way; the file stays valid JSON the engine's way.
#[test]
fn the_other_rig_words_edit_the_file() {
    let (dir, port) = rig_folder("rigmore");
    let run = |code: &str| goal_in(&dir, &["--port", &port, "-e", code], "");
    assert_eq!(run(r#"(set-mass! 'head 0.5 "test") (-> (rig-bone 'head "test") mass)"#).out, "0.5\n");
    assert_eq!(run(r#"(set-proportion! 'head :size 1.4 :rig "test") (-> (rig-bone 'head "test") size)"#).out, "1.4\n");
    assert_eq!(run(r#"(set-socket! "grip" :bone 'head :offset [0 0.1 0] :rig "test") 1"#).out, "1\n");
    assert_eq!(run(r#"(set-spring! "plume" :chain ['head] :stiffness 0.3 :damping 0.4 :rig "test") 1"#).out, "1\n");
    let text = std::fs::read_to_string(dir.join("assets/rigs/test.rig.json")).unwrap();
    assert!(text.contains("\"grip\": {\n      \"bone\": \"Head\",\n      \"offset\": [\n        0.0,\n        0.1,\n        0.0\n      ]\n    }"), "{text}");
    assert!(text.contains("\"plume\": {\n      \"chain\": [\n        \"Head\"\n      ],\n      \"stiffness\": 0.3,\n      \"damping\": 0.4\n    }"), "{text}");
    assert!(text.ends_with("}\n") && !text.contains('\r'));
}

/// The asset folder is found from inside the engine's folder, named with --assets, or reported as missing.
#[test]
fn the_asset_folder_is_found_or_named() {
    let (dir, port) = rig_folder("rigroot");
    std::fs::create_dir_all(dir.join("scripts/deep")).unwrap();
    let r = goal_in(&dir.join("scripts/deep"), &["--port", &port, "--no-session", "-e", r#"(-> (rig-bone 'pelvis "test") name)"#], "");
    assert_eq!(r.out, "\"Hips\"\n", "found from a folder below the engine's");
    let elsewhere = folder("rigelsewhere");
    let r = goal_in(&elsewhere, &["--port", &port, "--no-session", "-e", r#"(rig-bone 'pelvis "test")"#], "");
    assert!(r.code == 1 && r.out.contains("cannot find the engine's assets folder"), "{}", r.out);
    let r = goal_in(&elsewhere, &["--port", &port, "--no-session", "--assets", dir.to_str().unwrap(), "-e", r#"(-> (rig-bone 'pelvis "test") role)"#], "");
    assert_eq!(r.out, "\"pelvis\"\n");
}

// ---- added after the independent review -------------------------------------------------------------------

/// Two `goal` runs at once: each save reads the file again and lays its own changes over it.
#[test]
fn runs_that_overlap_both_keep_their_definitions() {
    let dir = folder("overlap");
    let session = dir.join(".goal/session.lisp");
    let mut first = Command::new(env!("CARGO_BIN_EXE_goal"))
        .current_dir(&dir)
        .env_remove("GOAL_PORT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("goal starts");
    let mut stdin = first.stdin.take().expect("stdin");
    stdin.write_all(b"(define a 1)\n(define gone 7)\n").expect("write");
    stdin.flush().expect("flush");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !std::fs::read_to_string(&session).is_ok_and(|t| t.contains("(define gone 7)")) {
        assert!(std::time::Instant::now() < deadline, "the first run never saved its definitions");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // a second run, start to finish, while the first is still open
    assert_eq!(e(&dir, "(defun f () 1) (define a 100)").code, 0);
    stdin.write_all(b"(define x 2)\n(forget 'gone)\n").expect("write");
    drop(stdin);
    assert_eq!(first.wait_with_output().expect("goal ends").status.code(), Some(0));
    let text = std::fs::read_to_string(&session).expect("session").replace("\r\n", "\n");
    assert!(text.contains("(defun f () 1)"), "the second run's function is still there:\n{text}");
    assert!(text.contains("(define x 2)"), "{text}");
    assert!(text.contains("(define a 100)") && !text.contains("(define a 1)\n"), "a was last defined by the second run, and the first did not touch it again:\n{text}");
    assert!(!text.contains("gone"), "{text}");
    assert!(!dir.join(".goal/session.lock").exists(), "the lock is given back");
    assert_eq!(e(&dir, "(list (f) a x)").out, "[1,100,2]\n");
}

/// A file loaded inside a loop is part of the form that loads it: the step budget still ends the loop.
#[test]
fn loading_inside_a_loop_meets_the_step_budget() {
    let dir = folder("loadloop");
    std::fs::write(dir.join("one.lisp"), "(define q 1)\n").expect("write");
    let started = std::time::Instant::now();
    let ran = goal_in(&dir, &["--no-session", "--steps", "300000", "-e", r#"(while #t (load "one.lisp"))"#], "");
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    assert!(ran.out.contains("\"kind\":\"limit\"") && ran.out.contains("step budget exceeded"), "{}", ran.out);
    assert!(started.elapsed().as_secs_f64() < 20.0);
}

#[test]
fn a_file_that_loads_itself_is_stopped() {
    let dir = folder("selfload");
    std::fs::write(dir.join("a.lisp"), "(define depth (+ depth 1))\n(load \"a.lisp\")\n").expect("write");
    let ran = goal_in(&dir, &["--no-session", "-e", r#"(define depth 0) (load "a.lisp")"#], "");
    assert_eq!(ran.code, 1, "{}{}", ran.out, ran.err);
    assert!(ran.out.contains("\"kind\":\"limit\"") && ran.out.contains("nested more than 16 deep"), "{}", ran.out);
    std::fs::write(dir.join("b.lisp"), "(load \"c.lisp\")\n").expect("write");
    std::fs::write(dir.join("c.lisp"), "(load \"b.lisp\")\n").expect("write");
    assert_eq!(goal_in(&dir, &["--no-session", "b.lisp"], "").code, 1);
}

/// A state defined by a loaded file (or changed afterwards) is written from its value, so the next run
/// has it; one whose handlers cannot be written is announced, never dropped in silence.
#[test]
fn a_state_from_a_file_is_kept_and_an_unsaveable_one_is_announced() {
    let dir = folder("states");
    std::fs::write(
        dir.join("states.lisp"),
        "(defstate idle (thing)\n  :enter (behavior (n) (set! (-> self count) n))\n  :code (behavior (n) (loop (suspend)))\n  :exit #f)\n",
    )
    .expect("write");
    let ran = e(&dir, r#"(load "states.lisp") (set! (-> idle post) (lambda () (set! (-> self count) (+ (-> self count) 1))))"#);
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
    assert!(!ran.err.contains("not kept"), "{}", ran.err);
    let text = std::fs::read_to_string(dir.join(".goal/session.lisp")).expect("session").replace("\r\n", "\n");
    assert!(text.contains("(defstate idle (thing)") && text.contains(":post (behavior ()"), "{text}");
    assert!(!text.contains("is not saved"), "{text}");
    assert_eq!(e(&dir, "(define p (process-spawn idle 5)) (get (tick 3) :alive)").out, "1\n");

    // a handler made inside another function has no written form
    let ran = e(&dir, "(defun make-code () (let ((n 0)) (lambda () (loop (set! n (+ n 1)) (suspend))))) (defstate odd (thing) :code (make-code))");
    assert_eq!(ran.code, 0, "{}{}", ran.out, ran.err);
    assert!(ran.err.contains("odd is not kept in the session"), "{}", ran.err);
    let text = std::fs::read_to_string(dir.join(".goal/session.lisp")).expect("session");
    assert!(text.contains(";; odd is not saved") && text.contains("(defstate idle (thing)"), "{text}");
    let next = e(&dir, "odd");
    assert_eq!(next.code, 1, "the next run does not have it: {}", next.out);
}

/// Comment lines written into the session file by hand stay with the definition under them.
#[test]
fn comments_in_the_session_file_survive() {
    let dir = folder("comments");
    assert_eq!(e(&dir, "(define a 1) (define b 2)").code, 0);
    let path = dir.join(".goal/session.lisp");
    let text = std::fs::read_to_string(&path).expect("session").replace("\r\n", "\n");
    std::fs::write(&path, text.replace("(define b 2)", ";; b counts the tries\n(define b 2)\n\n;; a closing remark")).expect("write");
    assert_eq!(e(&dir, "(define c 3) (set! b 5)").code, 0);
    let text = std::fs::read_to_string(&path).expect("session").replace("\r\n", "\n");
    assert!(text.contains(";; b counts the tries\n(define b 5)"), "{text}");
    assert!(text.contains(";; a closing remark"), "{text}");
    assert!(text.contains("(define c 3)"), "{text}");
    assert_eq!(text.matches(";; b counts the tries").count(), 1, "{text}");
    assert_eq!(e(&dir, "(list a b c)").out, "[1,5,3]\n");
}

/// A definition that could not be written to the session is not a clean run.
#[cfg(windows)]
#[test]
fn a_session_that_cannot_be_written_exits_two() {
    let dir = folder("readonly");
    assert_eq!(e(&dir, "(define a 1)").code, 0);
    let path = dir.join(".goal/session.lisp");
    let mut perms = std::fs::metadata(&path).expect("meta").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&path, perms.clone()).expect("read-only");
    let ran = e(&dir, "(define b 2)");
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&path, perms).expect("writable again");
    assert_eq!(ran.out, "2\n", "the value is still printed");
    assert_eq!(ran.code, 2, "{}", ran.err);
    assert!(ran.err.contains("cannot save the session"), "{}", ran.err);
    let left: Vec<_> = std::fs::read_dir(dir.join(".goal")).expect("dir").filter_map(|f| f.ok()).map(|f| f.file_name().to_string_lossy().to_string()).collect();
    assert!(!left.iter().any(|n| n.contains("tmp") || n.ends_with(".lock")), "nothing is left behind: {left:?}");
}
