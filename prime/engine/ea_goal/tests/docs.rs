//! The manual cannot drift from the tool: every ```lisp block in GOAL.md is evaluated, in order, in one
//! interpreter wired to the stand-in engine. A block that is only a sketch is fenced as ```text instead.
//!
//! The results the examples PRINT are another matter: a score or a pass is the real engine's judgement, and
//! the stand-in cannot confirm it. `zz_live_manual_tool`, at the end of this file, checks them against a
//! running engine.

mod common;

use common::engine;

/// The ```lisp blocks of a Markdown text, each with the line it starts on.
fn lisp_blocks(text: &str) -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (i, line) in text.lines().enumerate() {
        match &mut current {
            None => {
                if line.trim_end() == "```lisp" {
                    current = Some((i + 2, String::new()));
                }
            }
            Some((_, body)) => {
                if line.trim_end() == "```" {
                    blocks.push(current.take().expect("a block is open"));
                } else {
                    body.push_str(line);
                    body.push('\n');
                }
            }
        }
    }
    blocks
}

/// Every Lisp example in GOAL.md evaluates without an error.
#[test]
fn every_lisp_example_in_the_manual_runs() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/GOAL.md")).expect("GOAL.md is next to Cargo.toml");
    let blocks = lisp_blocks(&text);
    assert!(blocks.len() >= 12, "expected the manual's examples, found {} blocks", blocks.len());
    let (mut it, _) = engine();
    for (line, body) in blocks {
        if let Err(e) = it.eval_str(&body) {
            panic!("GOAL.md, the example starting at line {line}, fails at its line {} col {}: [{}] {}\n  hint: {:?}\n--- the example ---\n{body}", e.line, e.col, e.kind_word(), e.message, e.hint);
        }
        it.take_output();
    }
}

/// The demo in examples/duel.lisp evaluates: its actions are made, its clips saved, its process spawned.
#[test]
fn the_duel_example_evaluates() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/duel.lisp")).expect("examples/duel.lisp");
    let (mut it, calls) = engine();
    let value = match it.eval_str(&text) {
        Ok(v) => common::json_of(&v),
        Err(e) => panic!("examples/duel.lisp fails at line {} col {}: {}\n  hint: {:?}", e.line, e.col, e.message, e.hint),
    };
    assert_eq!(value.get("fighter").and_then(|f| f.as_str()), Some("duelist"));
    let saved = calls.borrow().iter().filter(|(m, _)| m == "anim.clip.save").count();
    assert_eq!(saved, 5, "the idle and the four moves are saved once");
    // loading it a second time starts afresh instead of failing
    it.eval_str(&text).expect("the file loads again");
    assert_eq!(format!("{}", common::run(&mut it, "(length (filter (lambda (p) (string-starts-with? (get p :name) \"duel-\")) (processes)))")), "1");
}

/// The mirrored walk of the manual's second worked example is a real, complete walk cycle.
#[test]
fn the_manuals_walk_example_builds_eight_beats() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/GOAL.md")).expect("GOAL.md");
    let (mut it, calls) = engine();
    for (_, body) in lisp_blocks(&text) {
        if body.contains("step-half") {
            it.eval_str(&body).expect("the walk example evaluates");
        }
    }
    let walk = common::json_of(&it.global_value("my_walk").expect("my_walk is defined"));
    let beats = walk.get("beats").and_then(|b| b.get("beats")).expect("beats");
    let ea_goal::Json::Arr(list) = beats else { panic!("beats is a list") };
    let names: Vec<String> = list.iter().map(|b| b.get("name").map(|n| n.write()).unwrap_or_default()).collect();
    assert_eq!(names, ["\"contactL\"", "\"toeoffR\"", "\"downL\"", "\"passL\"", "\"contactR\"", "\"toeoffL\"", "\"downR\"", "\"passR\""]);
    let times: Vec<String> = list.iter().map(|b| b.get("t").map(|n| n.write()).unwrap_or_default()).collect();
    assert_eq!(times, ["0", "3", "5", "10", "16", "19", "21", "26"]);
    assert!(calls.borrow().iter().any(|(m, _)| m == "anim.play"), "the example plays the clip");
}

/// The attack of the manual's third worked example is a clip whose events sit on the frames the text names,
/// with the hand that waits and the pole that cures the hint the text quotes.
#[test]
fn the_manuals_attack_example_has_its_events_on_their_frames() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/GOAL.md")).expect("GOAL.md");
    let (mut it, calls) = engine();
    for (_, body) in lisp_blocks(&text) {
        if body.contains("defclip my_cross") {
            it.eval_str(&body).expect("the attack example evaluates");
        }
    }
    let clip = common::json_of(&it.global_value("my_cross").expect("my_cross is defined"));
    let beats = clip.get("beats").and_then(|b| b.get("beats")).expect("beats");
    let ea_goal::Json::Arr(list) = beats else { panic!("beats is a list") };
    let events: Vec<String> = list
        .iter()
        .filter(|b| b.get("events").is_some())
        .map(|b| format!("{} {}", b.get("t").map(|t| t.write()).unwrap_or_default(), b.get("events").map(|e| e.write()).unwrap_or_default()))
        .collect();
    assert_eq!(events, ["12 [\"hit_on\"]", "18 [\"hit_off\"]", "32 [\"cancel_ok\"]"]);
    let target = |beat: usize, role: &str| list[beat].get("targets").and_then(|t| t.get(role)).map(|v| v.write()).unwrap_or_default();
    assert_eq!(target(1, "hand.R"), "\"hold\"", "the hand waits at the load");
    assert!(target(2, "hand.L").contains("pole"), "the guard elbow has its pole at the hit: {}", target(2, "hand.L"));
    assert!(calls.borrow().iter().any(|(m, _)| m == "anim.check"), "the example checks the clip");
}

/// The short tour (README.md) shows the same words; its examples run too, in order, in one world.
#[test]
fn every_lisp_example_in_the_readme_runs() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).expect("README.md is next to Cargo.toml");
    let blocks = lisp_blocks(&text);
    assert!(blocks.len() >= 3, "expected the tour's examples, found {} blocks", blocks.len());
    let (mut it, _) = engine();
    for (line, body) in blocks {
        if let Err(e) = it.eval_str(&body) {
            panic!("README.md, the example starting at line {line}, fails at its line {} col {}: [{}] {}\n  hint: {:?}\n--- the example ---\n{body}", e.line, e.col, e.kind_word(), e.message, e.hint);
        }
        it.take_output();
    }
    // the line the tour gives for checking several at once
    it.eval_str(r#"(check-all [my_wave smash "walk"])"#).expect("check-all takes values and file names");
}

/// A result an example prints: the code that leads to it, and the comment that states it.
struct Printed {
    line: usize,
    code: String,
    text: String,
}

/// Splits one ```lisp block at its printed results. A printed result is a comment line that starts with `; {`
/// and the comment lines that continue it; the code since the result before it is what produced it.
fn printed_results(first_line: usize, body: &str) -> Vec<Printed> {
    let mut out = Vec::new();
    let mut code = String::new();
    let mut lines = body.lines().enumerate().peekable();
    while let Some((i, line)) = lines.next() {
        if line.starts_with("; {") && !code.trim().is_empty() {
            let mut text = line.to_string();
            while let Some((_, more)) = lines.peek() {
                if !more.starts_with(';') {
                    break;
                }
                text.push(' ');
                text.push_str(more.trim_start_matches(';').trim());
                lines.next();
            }
            out.push(Printed { line: first_line + i, code: std::mem::take(&mut code), text });
        } else {
            code.push_str(line);
            code.push('\n');
        }
    }
    out
}

/// What a printed result states for one key, as written: `:pass #t` gives "#t", `:score 93.5` gives "93.5".
fn stated<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let rest = &text[text.find(&format!(":{key} "))? + key.len() + 2..];
    let end = rest.find(|c: char| c.is_whitespace() || c == '}' || c == ']').unwrap_or(rest.len());
    Some(&rest[..end])
}

/// Does the printed result state the engine's own judgement (`:pass` or `:score`)?
fn judged(p: &Printed) -> bool {
    stated(&p.text, "pass").is_some() || stated(&p.text, "score").is_some()
}

/// Where a printed result and the real reply disagree: `:pass`, `:score` and `:frames`, each only when printed.
fn disagreements(p: &Printed, got: &ea_goal::Json) -> Vec<String> {
    use ea_goal::Json;
    let mut out = Vec::new();
    if let Some(want) = stated(&p.text, "pass") {
        let have = match got.get("pass") {
            Some(Json::Bool(true)) => "#t",
            Some(Json::Bool(false)) => "#f",
            _ => "nothing",
        };
        if want != have {
            out.push(format!(":pass is printed as {want}, the engine says {have}"));
        }
    }
    for key in ["score", "frames"] {
        if let Some(want) = stated(&p.text, key) {
            let have = match got.get(key) {
                Some(Json::Int(n)) => Some(*n as f64),
                Some(Json::Float(x)) => Some(*x),
                _ => None,
            };
            match (want.parse::<f64>(), have) {
                (Ok(w), Some(h)) if (w - h).abs() < 0.0005 => {}
                (_, Some(h)) => out.push(format!(":{key} is printed as {want}, the engine says {h}")),
                (_, None) => out.push(format!(":{key} is printed as {want}, the engine's reply has none")),
            }
        }
    }
    out
}

/// The printed results are found and read as written.
#[test]
fn printed_results_are_found_and_read() {
    let block = "(defmove smash ()\n  (windup 22))\n; {:defined \"smash\" :kind \"move\" :beats 5 :frames 76}\n\n(check smash)   ; a remark\n; {:pass #f :score 0.639\n;  :fails [\"a\" \"b\"]}\n(sheet smash)\n";
    let found = printed_results(10, block);
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].line, found[0].code.as_str()), (12, "(defmove smash ()\n  (windup 22))\n"));
    assert!(!judged(&found[0]) && stated(&found[0].text, "frames") == Some("76"));
    assert_eq!((found[1].line, found[1].code.trim()), (15, "(check smash)   ; a remark"));
    assert!(found[1].text.ends_with(":fails [\"a\" \"b\"]}"), "{}", found[1].text);
    assert!(judged(&found[1]));
    assert_eq!((stated(&found[1].text, "pass"), stated(&found[1].text, "score")), (Some("#f"), Some("0.639")));
    // what a reply must hold to agree
    let agree = common::j(r#"{"pass": false, "score": 0.639, "fails": []}"#);
    assert!(disagreements(&found[1], &agree).is_empty());
    let other = common::j(r#"{"pass": true, "score": 0.81}"#);
    let d = disagreements(&found[1], &other);
    assert_eq!(d.len(), 2, "{d:?}");
    assert!(d[0].contains(":pass is printed as #f, the engine says #t") && d[1].contains(":score is printed as 0.639, the engine says 0.81"), "{d:?}");
    assert_eq!(disagreements(&found[0], &common::j(r#"{"defined": "smash", "frames": 75}"#)), [":frames is printed as 76, the engine says 75"]);
    // every result the manual prints with the engine's judgement is found by this reader
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/GOAL.md")).expect("GOAL.md");
    let all: Vec<Printed> = lisp_blocks(&text).iter().flat_map(|(line, body)| printed_results(*line, body)).collect();
    assert!(all.iter().filter(|p| judged(p)).count() >= 6, "the worked examples print their results: {}", all.len());
}

/// The clip files that are under the engine's folder right now, by their real paths.
fn clip_files(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for dir in ["assets/anims", "assets/animator/clips"] {
        if let Ok(entries) = std::fs::read_dir(root.join(dir)) {
            out.extend(entries.flatten().filter_map(|e| std::fs::canonicalize(e.path()).ok()).filter(|p| p.is_file()));
        }
    }
    out
}

/// Tool, not a test: the manual cannot drift from the ENGINE either. The results the worked examples print
/// with `:pass` or `:score` are the engine's own judgement; the stand-in engine of the other tests cannot
/// confirm them, and an engine that has moved on makes them stale. With an engine running
/// (`worldplanner --world maps/platform --serve`), this evaluates every example of GOAL.md and README.md that
/// prints such a result against that engine, and compares what is printed with what the engine answers:
///
/// `cargo test --test docs zz_live_manual_tool -- --ignored --exact --nocapture`
///
/// It prints one line per result (OK, DIFF or ERROR) and fails when any is wrong. The variable GOAL_LIVE_PORT
/// names another port than 47800. The examples play clips and solve moves, so the engine writes clip files;
/// the ones this run made it write are removed again (never one that was there before). They are looked for
/// in the engine folder this crate sits in; GOAL_LIVE_ROOT names another one.
#[test]
#[ignore = "tool: needs a running engine; compares the results the manual prints with the engine's own"]
fn zz_live_manual_tool() {
    use ea_goal::Json;
    let port: u16 = std::env::var("GOAL_LIVE_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(ea_goal::rpc::DEFAULT_PORT);
    let root = std::env::var("GOAL_LIVE_ROOT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let before = clip_files(&root);
    let mut made: Vec<std::path::PathBuf> = Vec::new();
    let (mut checked, mut wrong) = (0, 0);
    for name in ["GOAL.md", "README.md"] {
        let text = std::fs::read_to_string(format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).expect("the file is next to Cargo.toml");
        let mut it = ea_goal::Interp::new();
        it.set_host(Box::new(ea_goal::rpc::TcpHost::new(port).with_read_timeout(300.0)));
        let mut used = false;
        for (line, body) in lisp_blocks(&text) {
            let results = printed_results(line, &body);
            if !results.iter().any(judged) {
                continue;
            }
            used = true;
            for p in results {
                let got = it.eval_str(&p.code);
                it.take_output();
                let reply = match got {
                    Err(e) => {
                        checked += 1;
                        wrong += 1;
                        println!("ERROR {name} line {}: [{}] {}", p.line, e.kind_word(), e.message);
                        continue;
                    }
                    Ok(v) => ea_goal::convert::to_json(&v).unwrap_or(Json::Null),
                };
                // a solved move is written as a clip file, and the reply says where
                if let Some(Json::Str(path)) = reply.get("clip") {
                    if path.ends_with(".clip.json") {
                        made.push(std::path::PathBuf::from(path));
                    }
                }
                if !judged(&p) {
                    continue;
                }
                checked += 1;
                let d = disagreements(&p, &reply);
                if d.is_empty() {
                    let said: Vec<String> = ["pass", "score", "frames"].iter().filter_map(|k| stated(&p.text, k).map(|v| format!(":{k} {v}"))).collect();
                    println!("OK    {name} line {}: {}", p.line, said.join(" "));
                } else {
                    wrong += 1;
                    for one in d {
                        println!("DIFF  {name} line {}: {one}", p.line);
                    }
                }
            }
        }
        if used {
            // the clip files this interpreter had the engine write, and the character it put there
            let saved = it.eval_str("*saved*").map(|v| ea_goal::convert::to_json(&v).unwrap_or(Json::Null)).unwrap_or(Json::Null);
            if let Json::Arr(names) = &saved {
                made.extend(names.iter().filter_map(|n| match n {
                    Json::Str(n) => Some(root.join("assets/anims").join(format!("{n}.beats.json"))),
                    _ => None,
                }));
            }
            let _ = it.eval_str("(stop)");
        }
    }
    made.sort();
    made.dedup();
    for file in made {
        match std::fs::canonicalize(&file) {
            Err(_) => println!("not there: {} (an engine that runs from another folder wrote it there; GOAL_LIVE_ROOT names that folder)", file.display()),
            Ok(real) if before.contains(&real) => println!("kept {}: it was there before this run", file.display()),
            Ok(real) => match std::fs::remove_file(&real) {
                Ok(()) => println!("removed {}", file.display()),
                Err(e) => println!("could not remove {}: {e}", file.display()),
            },
        }
    }
    println!("{checked} printed results checked against the engine at port {port}: {wrong} wrong");
    assert!(checked > 0, "found no printed result to check");
    assert_eq!(wrong, 0, "the manual prints results the engine does not give; correct the manual from the lines above");
}
