//! Processes and states (GOAL.md Part 5): defstate, go, suspend, process-spawn, send-event, with the frame
//! order and the `go` rules of the original GOAL kernel.

mod common;

use common::{engine_with, run};
use ea_goal::{Interp, Json};

fn show(it: &mut Interp, src: &str) -> String {
    match it.eval_str(src) {
        Ok(v) => format!("{v}"),
        Err(e) => panic!("evaluation failed: [{}] {e}\n--- source ---\n{src}", e.kind_word()),
    }
}

fn kind_of(it: &mut Interp, src: &str) -> String {
    match it.eval_str(src) {
        Ok(v) => panic!("expected an error, got {v}\n--- source ---\n{src}"),
        Err(e) => e.kind_word().to_string(),
    }
}

/// :code is a coroutine: (suspend) stops it until the next frame and every local variable is kept.
#[test]
fn code_runs_one_slice_a_frame_and_keeps_its_locals() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate counting (thing)
        :code (behavior (start)
                (let ((n start))
                  (loop
                    (push! trail n)
                    (set! n (+ n 1))
                    (suspend)))))
      (define p (process-spawn counting 10))"#);
    assert_eq!(show(&mut it, "trail"), "[]", "nothing runs at spawn time");
    it.tick();
    assert_eq!(show(&mut it, "trail"), "[10]");
    it.tick();
    it.tick();
    assert_eq!(show(&mut it, "trail"), "[10 11 12]");
    assert_eq!(show(&mut it, "(-> p name)"), "\"counting-1\"");
}

/// One frame is TRANS, then a slice of CODE, then POST; a state is entered with :enter and then :trans once.
#[test]
fn a_frame_is_trans_then_code_then_post() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate s (thing)
        :enter (behavior () (push! trail "enter"))
        :trans (behavior () (push! trail "trans"))
        :code  (behavior () (loop (push! trail "code") (suspend)))
        :post  (behavior () (push! trail "post"))
        :exit  (behavior () (push! trail "exit")))
      (process-spawn s)
      (tick 2)"#);
    assert_eq!(show(&mut it, "trail"), r#"["enter" "trans" "code" "post" "trans" "code" "post"]"#);
}

/// (go state arg...) from :code never returns: the old state's :exit runs, then the new :enter with the
/// arguments, and the new :code starts in the same frame.
#[test]
fn go_from_code_changes_state_within_the_frame() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate b (thing)
        :enter (behavior (x) (push! trail (str "enter-b " x)))
        :code  (behavior (x) (loop (push! trail (str "b " x)) (suspend))))
      (defstate a (thing)
        :exit (behavior () (push! trail "exit-a"))
        :code (behavior ()
                (push! trail "a")
                (suspend)
                (go b 7)
                (push! trail "never")))
      (process-spawn a)
      (tick 3)"#);
    assert_eq!(show(&mut it, "trail"), r#"["a" "exit-a" "enter-b 7" "b 7" "b 7"]"#);
    assert_eq!(show(&mut it, "(-> (processes) 0 state)"), "\"b\"");
}

/// self is the process: what a handler stores in it is there for every later handler of that process.
#[test]
fn self_keeps_the_fields_of_the_process() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate timing (thing)
        :event (behavior (proc argc message block) (case message (('timer) (-> self timer)) (('name) (-> self name)) (else #f)))
        :enter (behavior () (set! (-> self timer) 0))
        :trans (behavior () (+! (-> self timer) 1))
        :code  (behavior () (set! (-> self name) "clock") (loop (suspend))))
      (define a (process-spawn timing))
      (define b (process-spawn timing))
      (tick 5)"#);
    assert_eq!(show(&mut it, "(list (send-event a 'timer) (send-event b 'timer) (send-event a 'name))"), "(5 5 \"clock\")");
    it.tick();
    assert_eq!(show(&mut it, "(send-event a 'timer)"), "6");
    assert_eq!(show(&mut it, "(-> (processes) 0 name)"), "\"clock\"");
    assert_eq!(show(&mut it, "self"), "nil", "outside a process self is nil");
}

/// send-event calls the :event handler at once and gives its result; the arguments are in the block; a go
/// inside the handler is carried out when the process next runs.
#[test]
fn send_event_calls_the_handler_and_a_go_inside_it_waits() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate open (door) :code (behavior () (loop (suspend))))
      (defstate closed (door)
        :event (behavior (proc argc message block)
                 (case message
                   (('trigger) (go open) 'opening)
                   (('add) (+ (-> block param 0) (-> block param 1)))
                   (('count) argc)
                   (else 'unknown)))
        :code (behavior () (loop (suspend))))
      (define d (process-spawn closed))
      (tick)"#);
    assert_eq!(show(&mut it, "(list (send-event d 'add 2 3) (send-event d 'count 1 2 3 4) (send-event d 'what))"), "(5 4 unknown)");
    assert_eq!(show(&mut it, "(send-event d 'trigger)"), "opening");
    assert_eq!(show(&mut it, "(select-keys (-> (processes) 0) [:state :status])"), r#"{:state "open" :status "going"}"#);
    it.tick();
    assert_eq!(show(&mut it, "(select-keys (-> (processes) 0) [:state :status])"), r#"{:state "open" :status "suspended"}"#);
    assert_eq!(show(&mut it, "(send-event d 'trigger)"), "#f", "the new state has no :event");
}

/// A :code that returns ends the process; its :exit runs; the process is gone.
#[test]
fn code_that_returns_ends_the_process() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate once (thing)
        :exit (behavior () (push! trail "exit"))
        :code (behavior () (push! trail "one") (suspend) (push! trail "two")))
      (define p (process-spawn once))
      (tick 5)"#);
    assert_eq!(show(&mut it, "trail"), r#"["one" "two" "exit"]"#);
    assert_eq!(show(&mut it, "(list (process-alive? p) (length (processes)) (send-event p 'x))"), "(#f 0 #f)");
}

/// A process that fails is stopped and reported; the others carry on.
#[test]
fn a_failing_process_is_stopped_and_reported() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate good (thing) :code (behavior () (loop (push! trail "good") (suspend))))
      (defstate bad (thing) :code (behavior () (suspend) (car 5)))
      (process-spawn bad)
      (process-spawn good)"#);
    assert_eq!(it.tick().errors.len(), 0);
    let report = it.tick();
    assert_eq!(report.alive, 1);
    assert_eq!(report.errors.len(), 1);
    assert!(report.errors[0].contains("bad-1") && report.errors[0].contains(":code") && report.errors[0].contains("[type]"), "{}", report.errors[0]);
    it.tick();
    assert_eq!(show(&mut it, "trail"), r#"["good" "good" "good"]"#);
    assert_eq!(show(&mut it, "(length (process-errors))"), "1");
    assert_eq!(show(&mut it, "(length (process-errors))"), "0", "process-errors empties the list");
}

/// A process that never suspends is stopped by its own step budget; the frame still ends quickly.
#[test]
fn a_process_that_never_suspends_is_stopped_by_its_budget() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate hog (thing) :code (behavior () (while #t 1)))
      (defstate fine (thing) :code (behavior () (loop (push! trail 1) (suspend))))
      (process-spawn hog)
      (process-spawn fine)"#);
    let started = std::time::Instant::now();
    let report = it.tick();
    assert!(started.elapsed().as_secs_f64() < 1.0, "a runaway process must not stall the frame");
    assert_eq!(report.alive, 1);
    assert!(report.errors[0].contains("[limit]"), "{}", report.errors[0]);
    assert_eq!(show(&mut it, "trail"), "[1]");
    assert_eq!(show(&mut it, "(+ 1 2)"), "3", "the budget of ordinary forms is untouched");
}

/// Two states that go to each other without a suspend are stopped instead of spinning inside one frame.
#[test]
fn states_that_go_to_each_other_at_once_are_stopped() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define ping nil)
      (defstate pong (thing) :code (behavior () (go ping)))
      (defstate ping (thing) :code (behavior () (go pong)))
      (process-spawn ping)"#);
    let report = it.tick();
    assert_eq!(report.alive, 0);
    assert!(report.errors[0].contains("state changes in one frame"), "{}", report.errors[0]);
}

/// go from :trans abandons the handler and the change is made by the same frame's code slice; go from :post
/// finishes the handler and the change is made in the next frame.
#[test]
fn go_from_trans_and_from_post_follow_the_kernel_rules() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate done (thing) :code (behavior (how) (loop (push! trail (str "done " how)) (suspend))))
      (defstate by-trans (thing)
        :trans (behavior () (when (>= (-> self frames) 1) (go done "trans") (push! trail "never")))
        :code (behavior () (loop (push! trail "t") (suspend))))
      (defstate by-post (thing)
        :post (behavior () (when (>= (-> self frames) 1) (go done "post") (push! trail "post goes on")))
        :code (behavior () (loop (push! trail "p") (suspend))))
      (process-spawn by-trans)
      (tick 2)"#);
    assert_eq!(show(&mut it, "trail"), r#"["t" "done trans"]"#);
    show(&mut it, "(deactivate (-> (processes) 0)) (set! trail []) (process-spawn by-post) (tick 3)");
    assert_eq!(show(&mut it, "trail"), r#"["p" "p" "post goes on" "done post"]"#);
}

/// go-process and deactivate work on another process from outside; (deactivate) inside ends the process at once.
#[test]
fn processes_can_be_steered_and_ended_from_outside() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate walking (npc) :exit (behavior () (push! trail "stop walking")) :code (behavior () (loop (push! trail "walk") (suspend))))
      (defstate waving (npc) :code (behavior (n) (dotimes (i n) (push! trail "wave") (suspend)) (push! trail "bye") (deactivate) (push! trail "never")))
      (define npc (process-spawn walking))
      (tick)
      (go-process npc waving 2)
      (tick 5)"#);
    assert_eq!(show(&mut it, "trail"), r#"["walk" "stop walking" "wave" "wave" "bye"]"#);
    assert_eq!(show(&mut it, "(process-alive? npc)"), "#f");
    assert_eq!(show(&mut it, "(define q (process-spawn walking)) (tick) (deactivate q)"), "#t");
    assert_eq!(show(&mut it, "(list (deactivate q) (go-process q walking) (length (processes)))"), "(#f #f 0)");
}

/// A process may spawn another; the child first runs on the next frame.
#[test]
fn a_process_can_spawn_processes() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate child (thing) :code (behavior (i) (push! trail (str "child " i)) (suspend)))
      (defstate parent (thing) :code (behavior () (dotimes (i 2) (process-spawn child i) (suspend)) (loop (suspend))))
      (process-spawn parent)"#);
    it.tick();
    assert_eq!(show(&mut it, "trail"), "[]");
    it.tick();
    assert_eq!(show(&mut it, "trail"), r#"["child 0"]"#);
    it.tick();
    assert_eq!(show(&mut it, "(list trail (length (processes)))"), r#"(["child 0" "child 1"] 2)"#);
}

/// A state without :code stays alive: its :trans, :post and :event still run every frame.
#[test]
fn a_state_without_code_stays() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define n 0)
      (defstate watcher (thing) :trans (behavior () (set! n (+ n 1))))
      (process-spawn watcher)
      (tick 4)"#);
    assert_eq!(show(&mut it, "(list n (length (processes)))"), "(4 1)");
}

/// The process words used in the wrong place say so.
#[test]
fn process_words_in_the_wrong_place_are_errors() {
    let mut it = Interp::bare();
    show(&mut it, "(defstate s (thing) :code (behavior () (loop (suspend))))");
    assert_eq!(kind_of(&mut it, "(suspend)"), "value");
    assert_eq!(kind_of(&mut it, "(go s)"), "value");
    assert_eq!(kind_of(&mut it, "(process-spawn 5)"), "type");
    assert_eq!(kind_of(&mut it, "(deactivate)"), "value");
    assert_eq!(kind_of(&mut it, "(defstate t2 (thing) :cod (behavior () 1))"), "syntax");
    assert_eq!(kind_of(&mut it, "(defstate t3 (thing) :code 5)"), "type");
    assert_eq!(kind_of(&mut it, "(tick 0)"), "value");
    // (suspend) is for :code only: in :trans it stops the process with an error
    show(&mut it, "(defstate bad (thing) :trans (behavior () (suspend)) :code (behavior () (loop (suspend)))) (process-spawn bad)");
    let report = it.tick();
    assert!(report.errors[0].contains(":trans") && report.errors[0].contains("suspend"), "{}", report.errors[0]);
    // a process cannot run frames itself
    show(&mut it, "(defstate ticker (thing) :code (behavior () (tick))) (process-spawn ticker)");
    assert!(it.tick().errors[0].contains("cannot run frames"));
}

/// (tick n) from Lisp gives a small report and stops early when no process is left.
#[test]
fn the_tick_word_reports_and_stops_when_nothing_is_left() {
    let mut it = Interp::bare();
    show(&mut it, "(defstate brief (thing) :code (behavior () (suspend) (suspend)))");
    assert_eq!(show(&mut it, "(tick 10)"), "{:frames 0 :alive 0 :errors []}");
    assert_eq!(show(&mut it, "(process-spawn brief) (tick 10)"), "{:frames 3 :alive 0 :errors []}");
    it.set_host_ticks(true);
    assert_eq!(kind_of(&mut it, "(tick)"), "value");
}

/// A process calls the engine like any other code, every frame.
#[test]
fn a_process_can_call_the_engine_every_frame() {
    let (mut it, calls) = engine_with(|_, params| Ok(params.clone()));
    run(&mut it, r#"
      (defstate poller (thing)
        :code (behavior (clip)
                (dotimes (i 3)
                  (anim.play :clip clip :name (str "p" i))
                  (suspend))))
      (process-spawn poller "walk")"#);
    for _ in 0..5 {
        it.tick();
    }
    let names: Vec<String> = calls.borrow().iter().map(|(_, p)| p.get("name").map(Json::write).unwrap_or_default()).collect();
    assert_eq!(names, ["\"p0\"", "\"p1\"", "\"p2\""]);
    assert_eq!(it.process_count(), 0);
}

/// The number of live processes is limited.
#[test]
fn the_number_of_processes_is_limited() {
    let mut it = Interp::bare();
    show(&mut it, "(defstate idle (thing) :code (behavior () (loop (suspend))))");
    assert_eq!(show(&mut it, "(dotimes (i 1024) (process-spawn idle)) (length (processes))"), "1024");
    assert_eq!(kind_of(&mut it, "(process-spawn idle)"), "limit");
}

/// Processes run in the order they were spawned, and a typed behavior parameter is checked.
#[test]
fn processes_run_in_spawn_order_and_parameters_are_checked() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate named (thing) :code (behavior ((who string)) (loop (push! trail who) (suspend))))
      (process-spawn named "a") (process-spawn named "b") (process-spawn named "c")
      (tick 2)"#);
    assert_eq!(show(&mut it, "trail"), r#"["a" "b" "c" "a" "b" "c"]"#);
    show(&mut it, "(process-spawn named 5)");
    let report = it.tick();
    assert!(report.errors[0].contains("[type]"), "{}", report.errors[0]);
}

// ---- rules added after the independent review ------------------------------------------------------------

/// Whatever leaves a :code runs the finally parts it is inside first, then the state's :exit.
#[test]
fn finally_runs_when_go_leaves_the_code() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (define done #f)
      (defstate after (thing) :code (behavior () (push! trail "after") (loop (suspend))))
      (defstate work (thing)
        :code (behavior ()
                (try
                  (loop (when done (go after)) (push! trail "work") (suspend))
                  (catch e (push! trail "caught"))
                  (finally (push! trail "release"))))
        :exit (behavior () (push! trail "exit")))
      (process-spawn work)
      (tick)
      (set! done #t)
      (tick)"#);
    assert_eq!(show(&mut it, "trail"), r#"["work" "release" "exit" "after"]"#, "no catch sees a go, the cleanup runs, then :exit");
}

#[test]
fn finally_runs_when_a_waiting_code_is_ended_or_sent_elsewhere() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate after (thing) :code (behavior () (push! trail "after") (loop (suspend))))
      (defstate work (thing)
        :code (behavior (tag)
                (try
                  (try (loop (suspend)) (finally (push! trail (str tag "-inner"))))
                  (finally (push! trail (str tag "-outer")))))
        :exit (behavior () (push! trail "exit")))
      (define a (process-spawn work "a"))
      (define b (process-spawn work "b"))
      (tick)
      (deactivate a)"#);
    assert_eq!(show(&mut it, "trail"), r#"["a-inner" "a-outer" "exit"]"#, "ended from outside while it waits at a suspend");
    show(&mut it, "(set! trail []) (go-process b after) (tick)");
    assert_eq!(show(&mut it, "trail"), r#"["b-inner" "b-outer" "exit" "after"]"#, "sent to another state while it waits");
}

#[test]
fn finally_runs_before_exit_when_a_process_ends_itself() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate once (thing)
        :code (behavior ()
                (try (begin (push! trail "work") (deactivate) (push! trail "never"))
                     (finally (push! trail "release"))))
        :exit (behavior () (push! trail "exit")))
      (process-spawn once)
      (tick)"#);
    assert_eq!(show(&mut it, "trail"), r#"["work" "release" "exit"]"#);
    assert_eq!(show(&mut it, "(length (processes))"), "0");
}

/// A handler that fails stops ITS process; the process that sent the event gets #f and carries on.
#[test]
fn a_failing_event_handler_stops_its_own_process_not_the_sender() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate broken (thing)
        :event (behavior (from argc message block) (car 5))
        :code (behavior () (loop (suspend))))
      (defstate asker (thing)
        :code (behavior (other) (loop (push! trail (send-event other 'hello)) (suspend))))
      (define b (process-spawn broken))
      (process-spawn asker b)"#);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("broken-1") && report.errors[0].contains(":event") && report.errors[0].contains("[type]"), "{}", report.errors[0]);
    assert_eq!(report.alive, 1);
    it.tick();
    assert_eq!(show(&mut it, "trail"), "[#f #f]", "the sender got #f both times and is still running");
    assert_eq!(show(&mut it, "(map (lambda (p) (-> p name)) (processes))"), r#"["asker-2"]"#);
}

#[test]
fn a_failing_event_handler_is_shown_to_a_form_at_the_prompt() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate broken (thing)
        :event (behavior (from argc message block) (car 5))
        :code (behavior () (loop (suspend))))
      (defstate hog (thing)
        :event (behavior (from argc message block) (while #t 1))
        :code (behavior () (loop (suspend))))
      (define b (process-spawn broken))
      (define h (process-spawn hog))
      (tick)"#);
    let e = it.eval_str("(send-event b 'hello)").expect_err("the failure is shown");
    assert_eq!(e.kind_word(), "type");
    assert!(e.message.contains("in the :event handler of process 1"), "{}", e.message);
    assert_eq!(show(&mut it, "(process-alive? b)"), "#f");
    // a handler that runs away passed ITS allowance: the form that sent the event can catch that
    assert_eq!(show(&mut it, "(try (send-event h 'hello) (catch e (get e :kind)))"), "\"value\"");
    assert_eq!(show(&mut it, "(length (processes))"), "0");
}

/// What an :event handler uses is counted against the sender, so a loop of events cannot run for ever.
#[test]
fn events_are_counted_against_the_process_that_sends_them() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define calls 0)
      (defstate target (thing)
        :event (behavior (from argc message block) (dotimes (i 500) i) (set! calls (+ calls 1)))
        :code (behavior () (loop (suspend))))
      (defstate spammer (thing) :code (behavior (other) (loop (send-event other 'ping))))
      (define t (process-spawn target))
      (process-spawn spammer t)"#);
    let started = std::time::Instant::now();
    let report = it.tick();
    assert!(started.elapsed().as_secs_f64() < 1.0, "the frame must end in good time");
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("spammer-2") && report.errors[0].contains("[limit]"), "{}", report.errors[0]);
    assert_eq!(show(&mut it, "(map (lambda (p) (-> p name)) (processes))"), r#"["target-1"]"#, "the target did nothing wrong");
    let calls: i64 = show(&mut it, "calls").parse().unwrap();
    assert!(calls > 10 && calls < 2000, "about 200000 steps of handlers, not 200000 handlers: {calls}");
}

/// The frames (tick n) runs are part of the form that asked for them.
#[test]
fn tick_from_lisp_is_counted_against_the_form_that_calls_it() {
    let mut it = Interp::bare();
    it.set_step_budget(100_000);
    show(&mut it, r#"
      (defstate busy (thing) :code (behavior () (loop (dotimes (i 1000) i) (suspend))))
      (process-spawn busy)"#);
    assert_eq!(kind_of(&mut it, "(tick 100000)"), "limit");
    assert_eq!(show(&mut it, "(length (processes))"), "1", "the process is not to blame and is still there");
    assert_eq!(show(&mut it, "(get (tick 3) :frames)"), "3");
}

/// All the handlers the frame runs for one process share one allowance.
#[test]
fn the_handlers_of_one_frame_share_the_allowance() {
    fn survives(trans: i64, code: i64) -> bool {
        let mut it = Interp::bare();
        it.set_process_steps(20_000);
        show(&mut it, &format!(
            r#"(defstate s (thing)
                 :trans (behavior () (dotimes (i {trans}) i))
                 :code (behavior () (loop (dotimes (i {code}) i) (suspend))))
               (process-spawn s)"#
        ));
        it.tick();
        it.tick().alive == 1
    }
    // the largest loop one handler can run alone
    let mut most = 1;
    while survives(0, most * 2) {
        most *= 2;
    }
    assert!(most >= 512, "calibration: {most}");
    assert!(survives(most * 4 / 10, most * 4 / 10), "together well under the allowance");
    assert!(!survives(most * 15 / 10, most * 15 / 10), "each alone would pass, together they do not");
}

/// A process that is ended while its own code is still running is left at once.
#[test]
fn a_process_ended_from_a_handler_its_code_called_stops_at_once() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate own (thing)
        :event (behavior (from argc message block) (deactivate))
        :code (behavior () (loop (send-event self 'die) (push! trail "own-after") (suspend)))
        :exit (behavior () (push! trail "own-exit")))
      (defstate killer (thing)
        :event (behavior (from argc message block) (push! trail (-> from name)) (deactivate from))
        :code (behavior () (loop (suspend))))
      (defstate victim (thing)
        :code (behavior (k) (loop (send-event k 'x) (push! trail "victim-after") (suspend)))
        :exit (behavior () (push! trail "victim-exit")))
      (process-spawn own)
      (define k (process-spawn killer))
      (process-spawn victim k)"#);
    let report = it.tick();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(show(&mut it, "trail"), r#"["own-exit" "victim-3" "victim-exit"]"#, "nothing of the code runs after the end; the sender has its name");
    assert_eq!(show(&mut it, "(map (lambda (p) (-> p name)) (processes))"), r#"["killer-2"]"#);
}

#[test]
fn the_tick_report_keeps_failures_when_old_ones_were_never_read() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate bad (thing) :code (behavior () (car 5)))
      (dotimes (i 60) (process-spawn bad))"#);
    assert_eq!(it.tick().errors.len(), 60);
    show(&mut it, "(process-spawn bad)");
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "the newest failure is in the report although 50 old ones are remembered");
    assert!(report.errors[0].contains("bad-61"), "{}", report.errors[0]);
    assert_eq!(show(&mut it, "(length (process-errors))"), "50");
}

#[test]
fn ended_processes_do_not_pile_up() {
    let mut it = Interp::bare();
    show(&mut it, "(defstate idle (thing) :code (behavior () (loop (suspend))))");
    let started = std::time::Instant::now();
    show(&mut it, "(dotimes (i 30000) (deactivate (process-spawn idle)))");
    assert!(started.elapsed().as_secs_f64() < 2.0, "took {:?}", started.elapsed());
    assert_eq!(it.process_count(), 0);
    assert_eq!(show(&mut it, "(length (processes))"), "0");
}

#[test]
fn a_failing_exit_runs_once_and_go_inside_exit_is_refused() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate other (thing) :code (behavior () (loop (suspend))))
      (defstate fragile (thing)
        :code (behavior () (suspend) (go other))
        :exit (behavior () (push! trail "exit") (car 5)))
      (process-spawn fragile)
      (tick)"#);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains(":exit"), "{}", report.errors[0]);
    assert_eq!(show(&mut it, "trail"), r#"["exit"]"#, "the :exit that failed is not run a second time");

    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate other (thing) :code (behavior () (loop (suspend))))
      (defstate confused (thing)
        :code (behavior () (suspend) (go other))
        :exit (behavior () (go confused)))
      (process-spawn confused)
      (tick)"#);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("cannot change state from :exit"), "{}", report.errors[0]);
    assert_eq!(report.alive, 0);
}

/// A go-process that arrives while the old state is being left replaces the destination.
#[test]
fn the_latest_go_wins_while_a_state_is_being_left() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate b (thing) :enter (behavior () (push! trail "b-enter")) :code (behavior () (loop (suspend))))
      (defstate c (thing) :enter (behavior () (push! trail "c-enter")) :code (behavior () (loop (suspend))))
      (defstate a (thing)
        :code (behavior () (suspend) (go b))
        :exit (behavior () (push! trail "a-exit") (go-process self c)))
      (process-spawn a)
      (tick 2)"#);
    assert_eq!(show(&mut it, "trail"), r#"["a-exit" "c-enter"]"#);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"c\"");
}

/// A `go` made while an earlier `go` is being carried out (from a finally part of the code that is being
/// left) is an error, as it is in :exit: cleanup cannot choose another state. The error is reported, and
/// the go that was under way is carried out.
#[test]
fn a_second_go_from_a_finally_part_is_refused() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate b (thing) :code (behavior () (loop (suspend))))
      (defstate c (thing) :code (behavior () (loop (suspend))))
      (defstate a (thing)
        :code (behavior () (try (begin (suspend) (go b)) (finally (go c)))))
      (process-spawn a)
      (tick)"#);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("failed in a finally part of :code of state a"), "{}", report.errors[0]);
    assert!(report.errors[0].contains("already leaving its state"), "{}", report.errors[0]);
    assert_eq!(report.alive, 1);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"b\"");

    // one go after another in :post is not that: neither has left its handler, and the later one counts
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate b (thing) :code (behavior () (loop (suspend))))
      (defstate c (thing) :code (behavior () (loop (suspend))))
      (defstate a (thing)
        :code (behavior () (loop (suspend)))
        :post (behavior () (go b) (go c)))
      (process-spawn a)
      (tick 2)"#);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"c\"");

    // and a go that was carried out leaves nothing behind: the process can go again from its new state
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate c (thing) :code (behavior () (loop (suspend))))
      (defstate b (thing) :code (behavior () (suspend) (go c)))
      (defstate a (thing) :code (behavior () (suspend) (go b)))
      (process-spawn a)
      (tick 4)"#);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"c\"");
    assert_eq!(show(&mut it, "(process-errors)"), "[]");
}

/// A cleanup that fails is reported, and the change that was under way still happens: for code that was
/// running, and for code that was waiting at a (suspend).
#[test]
fn a_failing_cleanup_is_reported_and_the_change_still_happens() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate b (thing) :code (behavior () (loop (suspend))))
      (defstate a (thing)
        :code (behavior () (try (begin (suspend) (go b)) (finally (car 5)))))
      (process-spawn a)
      (tick)"#);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("failed in a finally part of :code of state a"), "{}", report.errors[0]);
    assert!(report.errors[0].contains("[type]"), "{}", report.errors[0]);
    assert_eq!(report.alive, 1);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"b\"");

    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate b (thing) :code (behavior () (loop (suspend))))
      (defstate a (thing)
        :code (behavior () (try (loop (suspend)) (finally (car 5)))))
      (define p (process-spawn a))
      (tick)
      (go-process p b)"#);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("failed in a finally part of :code of state a"), "{}", report.errors[0]);
    assert_eq!(report.alive, 1);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"b\"");
}

/// A go or a deactivate that is under way cannot be called off by a break or a return made in a finally
/// part on its way out.
#[test]
fn a_break_or_return_in_a_finally_part_does_not_call_off_a_go() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate b (thing) :code (behavior () (push! trail "in b") (loop (suspend))))
      (defstate a (thing)
        :code (behavior ()
                (loop (try (begin (suspend) (go b)) (finally (break))))
                (push! trail "after the loop")
                (loop (suspend))))
      (process-spawn a)
      (tick 3)"#);
    assert_eq!(show(&mut it, "trail"), r#"["in b"]"#);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"b\"");
    assert_eq!(show(&mut it, "(process-errors)"), "[]");

    // a return from the behavior itself: the process goes to b, it does not end
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate b (thing) :code (behavior () (loop (suspend))))
      (defstate a (thing) :code (behavior () (suspend) (try (go b) (finally (return 5)))))
      (process-spawn a)
      (tick 3)"#);
    assert_eq!(show(&mut it, "(-> (first (processes)) state)"), "\"b\"");

    // a process that ends itself: nothing after the try runs, whatever the finally part does
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defun leave () (try (deactivate) (finally (return 1))))
      (defstate c (thing)
        :code (behavior () (suspend) (leave) (push! trail "still here") (loop (suspend)))
        :exit (behavior () (push! trail "exit")))
      (define pc (process-spawn c))
      (tick 3)"#);
    assert_eq!(show(&mut it, "trail"), r#"["exit"]"#);
    assert_eq!(show(&mut it, "(process-alive? pc)"), "#f");
    assert_eq!(show(&mut it, "(process-errors)"), "[]");

    // an error that was under way is still replaced, as 1.10 says
    assert_eq!(show(&mut it, "(begin (defun f () (try (car 5) (finally (return 7)))) (f))"), "7");
    assert_eq!(show(&mut it, "(begin (define n 0) (dotimes (i 3) (try (car 5) (finally (set! n (+ n 1)) (continue)))) n)"), "3");
}

/// go in a finally part that runs because the process is ending is an error too: it is reported, and the
/// process ends as it was told to.
#[test]
fn go_from_a_process_that_is_ending_is_refused() {
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate b (thing) :code (behavior () (push! trail "in b") (loop (suspend))))
      (defstate a (thing)
        :code (behavior () (suspend) (try (deactivate) (finally (go b))))
        :exit (behavior () (push! trail "exit")))
      (process-spawn a)
      (tick)"#);
    let report = it.tick();
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("this process is ending"), "{}", report.errors[0]);
    assert_eq!(report.alive, 0);
    assert_eq!(show(&mut it, "trail"), r#"["exit"]"#);
}

/// Nothing in the code that is being left can hold back a go or a deactivate that is under way: a catch
/// further out does not get the error of a finally part that failed on the way.
#[test]
fn a_catch_cannot_hold_back_a_change_whose_cleanup_fails() {
    // running code, go
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate b (thing) :code (behavior () (push! trail "in b") (loop (suspend))))
      (defstate a (thing)
        :code (behavior ()
                (suspend)
                (try (try (go b) (finally (car 5))) (catch e (push! trail "caught")))
                (push! trail "went on in a")
                (loop (suspend))))
      (process-spawn a)
      (tick)"#);
    let report = it.tick();
    assert_eq!(show(&mut it, "trail"), r#"["in b"]"#);
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("failed in a finally part of :code of state a: [type]"), "{}", report.errors[0]);
    assert_eq!(report.alive, 1);

    // running code, deactivate: the outer finally part still runs, then :exit
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate c (thing)
        :code (behavior ()
                (suspend)
                (try
                  (try (try (deactivate) (finally (car 5))) (catch e (push! trail "caught")))
                  (finally (push! trail "outer")))
                (push! trail "went on")
                (loop (suspend)))
        :exit (behavior () (push! trail "exit")))
      (process-spawn c)
      (tick)"#);
    let report = it.tick();
    assert_eq!(show(&mut it, "trail"), r#"["outer" "exit"]"#);
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("failed in a finally part of :code of state c"), "{}", report.errors[0]);
    assert_eq!(report.alive, 0);

    // code that waits at a (suspend) and is ended from outside does not come back to life
    let mut it = Interp::bare();
    show(&mut it, r#"
      (define trail [])
      (defstate w (thing)
        :code (behavior ()
                (try
                  (try (try (loop (suspend)) (finally (car 5))) (catch e (push! trail "caught")))
                  (finally (push! trail "outer")))
                (push! trail "went on")
                (loop (suspend)))
        :exit (behavior () (push! trail "exit")))
      (define pw (process-spawn w))
      (tick)
      (deactivate pw)"#);
    assert_eq!(show(&mut it, "trail"), r#"["outer" "exit"]"#);
    let errors = show(&mut it, "(process-errors)");
    assert!(errors.contains("failed in a finally part of :code of state w: [type]"), "{errors}");
    assert_eq!(errors.matches("process w").count(), 1, "{errors}");
    assert_eq!(show(&mut it, "(length (processes))"), "0");

    // the place is named: a go made in :enter, and a process that ends itself in :event
    let mut it = Interp::bare();
    show(&mut it, r#"
      (defstate d (thing) :code (behavior () (loop (suspend))))
      (defstate e (thing)
        :enter (behavior () (try (go d) (finally (car 5))))
        :code (behavior () (loop (suspend))))
      (defstate f (thing)
        :event (behavior (from argc message block) (try (deactivate) (finally (car 5))))
        :code (behavior () (loop (suspend))))
      (process-spawn e)
      (define pf (process-spawn f))
      (tick)
      (send-event pf 'stop)"#);
    let errors = show(&mut it, "(process-errors)");
    assert!(errors.contains("failed in a finally part of :enter of state e"), "{errors}");
    assert!(errors.contains("failed in a finally part of :event of state f"), "{errors}");
    assert_eq!(show(&mut it, "(map (lambda (p) (-> p state)) (processes))"), r#"["d"]"#);

    // an ordinary error in running code is still an ordinary error: a finally part that fails replaces it,
    // a catch further out gets it, and nothing is reported
    let mut it = Interp::bare();
    assert_eq!(show(&mut it, r#"(try (try (car 5) (finally (error "from the cleanup"))) (catch e (-> e message)))"#), "\"from the cleanup\"");
    assert_eq!(show(&mut it, "(process-errors)"), "[]");
}
