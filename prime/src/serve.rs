//! `--serve [port]`: the A1 Agent API (docs/AGENT_API.md), how an agent drives the engine
//! without simulated mouse input. Line-delimited JSON-RPC 2.0 bound to 127.0.0.1 only, off
//! unless the flag is given (default port [`PORT`]).
//!
//! - A listener thread hands each connection to a reader thread; every request goes through one
//!   channel to [`pump`], an exclusive system at a fixed point (PreUpdate, after input, before the
//!   script tick) that drains it once a frame.
//! - One request runs at a time, in arrival order (`engine.ping` and `engine.status` answer at
//!   once). Long ones (wait_ready, script.run, captures) hold the queue until they finish.
//! - Replies are capped at [`CAP`] bytes; a `limit` param raises the cap (to [`CAP_MAX`]). A
//!   bigger reply is an error with a hint, never a dump.
//! - Serve mode runs the empty script of script.rs on the capture clock (shots.rs): game time
//!   steps 1/60 s per world-ready frame, captures go through the readiness barrier and the
//!   shot's fixed game time. Replies hold no wall-clock values (except engine.status fps).

use crate::state::{CamRig, History, Player, Vw};
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const PORT: u16 = 47800;
/// Default reply cap (bytes).
pub const CAP: usize = 4096;
/// Largest cap a `limit` param can ask for.
pub const CAP_MAX: usize = 65536;
/// Most shots one capture.sheet / capture.frames call takes.
const SHOTS_MAX: usize = 240;

/// `--serve [port]`: the port, or None when serving is off.
pub fn port() -> Option<u16> {
    static P: OnceLock<Option<u16>> = OnceLock::new();
    *P.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        let i = a.iter().position(|s| s == "--serve")?;
        Some(a.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(PORT))
    })
}

struct Req {
    id: Value,
    method: String,
    params: Value,
    tx: mpsc::Sender<String>,
}

#[derive(Resource)]
struct Inbox(Mutex<mpsc::Receiver<Req>>);

/// A JSON-RPC error: code, message, fix hint.
type Fail = (i64, String, String);

fn fail(code: i64, msg: impl Into<String>, hint: impl Into<String>) -> Fail {
    (code, msg.into(), hint.into())
}

struct Shot {
    name: String,
    path: String,
    cam: Option<Cam>,
    time: Option<Duration>,
    subject: String,
    /// skip the readiness barrier (`capture` `now`: a loading-screen frame)
    now: bool,
}

#[derive(Clone, Copy)]
struct Cam {
    eye: Vec3,
    target: Vec3,
    fov: Option<f32>,
}

enum Kind {
    One,
    Sheet { path: String, cols: u32, cell_w: u32 },
    Frames { prefix: String, step_s: f32 },
    /// look.compare: the shot beside its target, with metrics (target_match.rs)
    Compare { target: String, dir: String, name: String },
    /// craft.sheet (arch/craft/api.rs): the cells composed with a target crop and an info cell
    Craft { path: String, lines: Vec<String>, target: Option<(String, [u32; 4])> },
}

enum Job {
    Ready { until: Instant, timeout: f32 },
    /// player.input: until the queued frames are used
    Input { until: Instant },
    /// game.wait_state: until the state is reached and settled (game.rs reached)
    State { want: String, until: Instant, timeout: f32 },
    /// script.run and the methods built on it (tag: "run", "undo", "save")
    Script { until: Instant, tag: &'static str },
    Shots { kind: Kind, list: Vec<Shot>, i: usize, stage: u8, waited: u32, size: Option<UVec2>, ui: bool, out: Vec<Value> },
}

struct Active {
    req: Req,
    job: Job,
    cap: usize,
}

#[derive(Resource, Default)]
struct Serve {
    queue: VecDeque<Req>,
    active: Option<Active>,
    frame: u64,
    fps: f32,
    quit_at: Option<u64>,
    /// the last frame's wall-clock instant: the capture clock steps Time<Real> by a fixed manual
    /// duration (shots.rs), so its delta always reads 1/60 s
    last: Option<Instant>,
}

pub struct ServePlugin;

impl Plugin for ServePlugin {
    fn build(&self, app: &mut App) {
        let Some(p) = port() else { return };
        // map.load relaunches the exe on the same port: wait for the old process to let go of it
        let mut bound = None;
        for _ in 0..60 {
            match std::net::TcpListener::bind(("127.0.0.1", p)) {
                Ok(l) => {
                    bound = Some(l);
                    break;
                }
                Err(_) => std::thread::sleep(Duration::from_millis(250)),
            }
        }
        let Some(listener) = bound else {
            eprintln!("SERVE cannot bind 127.0.0.1:{p}");
            std::process::exit(3);
        };
        println!("SERVE listening 127.0.0.1:{p}");
        let (tx, rx) = mpsc::channel::<Req>();
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                let tx = tx.clone();
                std::thread::spawn(move || conn(s, tx));
            }
        });
        app.insert_resource(Inbox(Mutex::new(rx)))
            .init_resource::<Serve>()
            .add_systems(PreUpdate, pump.after(bevy::input::InputSystems).before(crate::script::tick));
    }
}

/// One connection: a request per line, its reply per line, in order.
fn conn(s: std::net::TcpStream, tx: mpsc::Sender<Req>) {
    let Ok(mut w) = s.try_clone() else { return };
    for line in BufReader::new(s).lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Err(e) => err(&Value::Null, &fail(-32700, format!("parse error: {e}"), "send one JSON-RPC 2.0 object per line")),
            Ok(v) => {
                let id = v.get("id").cloned().unwrap_or(Value::Null);
                match v.get("method").and_then(|m| m.as_str()) {
                    None => err(&id, &fail(-32600, "no method", "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"engine.ping\"}")),
                    Some(m) => {
                        let (rtx, rrx) = mpsc::channel();
                        let params = v.get("params").cloned().unwrap_or(json!({}));
                        if tx.send(Req { id, method: m.to_string(), params, tx: rtx }).is_err() {
                            break;
                        }
                        match rrx.recv() {
                            Ok(r) => r,
                            Err(_) => break,
                        }
                    }
                }
            }
        };
        if writeln!(w, "{reply}").and_then(|_| w.flush()).is_err() {
            break;
        }
    }
}

fn err(id: &Value, f: &Fail) -> String {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": f.0, "message": f.1, "data": {"hint": f.2}}}).to_string()
}

fn reply(id: &Value, r: Result<Value, Fail>, cap: usize) -> String {
    match r {
        Err(f) => err(id, &f),
        Ok(v) => {
            let s = json!({"jsonrpc": "2.0", "id": id, "result": v}).to_string();
            if s.len() <= cap {
                s
            } else {
                err(id, &fail(-32001, format!("reply is {} bytes, over the {cap} byte cap", s.len()), format!("pass \"limit\": <bytes> (up to {CAP_MAX}) or ask for less")))
            }
        }
    }
}

/// The reply cap of a request: `limit` bytes, [`CAP`]..[`CAP_MAX`].
fn cap_of(p: &Value) -> usize {
    p.get("limit").and_then(|v| v.as_u64()).map(|l| (l as usize).clamp(CAP, CAP_MAX)).unwrap_or(CAP)
}

/// Coordinates past this are refused (keeper K1-B1: 1e39 became inf as f32, 1e12 overflowed chunk math)
const MAX_COORD: f64 = 1.0e7;

fn f32_of(p: &Value, k: &str) -> Option<f32> {
    p.get(k).and_then(|v| v.as_f64()).filter(|v| v.is_finite() && v.abs() <= MAX_COORD).map(|v| v as f32)
}

fn vec3_of(v: Option<&Value>) -> Option<Vec3> {
    let a = v?.as_array()?;
    let c = |v: &Value| v.as_f64().filter(|v| v.is_finite() && v.abs() <= MAX_COORD).map(|v| v as f32);
    (a.len() == 3).then(|| Some(Vec3::new(c(&a[0])?, c(&a[1])?, c(&a[2])?)))?
}

fn need_vec3(p: &Value, k: &str) -> Result<Vec3, Fail> {
    vec3_of(p.get(k)).ok_or_else(|| fail(-32602, format!("{k} must be [x, y, z], finite, |v| <= 1e7"), format!("\"{k}\": [10.0, 4.0, -3.5]")))
}

fn v3(v: Vec3) -> Value {
    json!([r2(v.x), r2(v.y), r2(v.z)])
}

/// Rounded to centimetres (in f64, so the JSON has no f32 noise).
fn r2(x: f32) -> f64 {
    (x as f64 * 100.0).round() / 100.0
}

/// A camera from `{pos, target}` or `{pos, yaw, pitch}` (degrees; yaw 0 looks along -Z,
/// 90 along +X; pitch up is positive), `fov` vertical degrees.
fn cam_of(c: &Value) -> Result<Cam, Fail> {
    let eye = need_vec3(c, "pos")?;
    let target = match vec3_of(c.get("target")) {
        Some(t) => t,
        None => {
            let (y, p) = (f32_of(c, "yaw").unwrap_or(0.0).to_radians(), f32_of(c, "pitch").unwrap_or(0.0).to_radians());
            eye + Vec3::new(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos()) * 5.0
        }
    };
    if (target - eye).length() < 1e-3 {
        return Err(fail(-32602, "cam target is the eye", "give a target away from pos, or yaw/pitch"));
    }
    Ok(Cam { eye, target, fov: f32_of(c, "fov").map(|f| f.clamp(10.0, 120.0).to_radians()) })
}

fn size_of(p: &Value) -> Option<UVec2> {
    let (w, h) = (p.get("w").and_then(|v| v.as_u64()), p.get("h").and_then(|v| v.as_u64()));
    (w.is_some() || h.is_some()).then(|| UVec2::new(w.unwrap_or(1600).clamp(64, 4096) as u32, h.unwrap_or(900).clamp(64, 4096) as u32))
}

fn stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("shot".into())
}

/// The script's start barrier passed and streaming, far tiles, pipelines and assets are idle.
/// Water is reported, not waited on: its sim runs while game time runs (a flood never settles);
/// captures freeze time and wait for it themselves.
fn ready_all() -> bool {
    crate::script::started() && crate::shots::world_ready()
}

fn readiness() -> Value {
    let mut m = serde_json::Map::new();
    for (n, r) in crate::shots::readiness() {
        m.insert(n.into(), json!(r));
    }
    m.insert("started".into(), json!(crate::script::started()));
    m.insert("all".into(), json!(ready_all()));
    Value::Object(m)
}

/// SHOTCAM json (shots.rs) as the API's shotcam object.
fn shotcam(s: Option<&str>) -> Value {
    let v: Value = s.and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null);
    json!({"sky_pct": v["sky"], "nearclip_pct": v["near"], "in_solid": v["solid"], "in_water": v["water"], "eye": v["eye"], "fwd": v["fwd"],
        "subject": v["subject"], "subject_m": v["subject_m"], "subject_hit_m": v["subject_hit_m"], "bad": v["bad"]})
}

fn pump(world: &mut World) {
    let new: Vec<Req> = world.resource::<Inbox>().0.lock().map(|r| r.try_iter().collect()).unwrap_or_default();
    world.resource_scope(|world, mut sv: Mut<Serve>| {
        sv.frame += 1;
        let now = Instant::now();
        let dt = sv.last.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
        if dt > 0.0 {
            sv.fps = if sv.fps == 0.0 { 1.0 / dt } else { sv.fps * 0.9 + 0.1 / dt };
        }
        if sv.quit_at.is_some_and(|f| sv.frame >= f) {
            world.write_message(AppExit::Success);
            return;
        }
        // round goal: the Lisp's processes (defstate) advance one frame; nothing runs until one is spawned
        goal_tick(world, &mut sv);
        for r in new {
            // ping and status answer at once, even while a long request runs
            if r.method == "engine.ping" || r.method == "engine.status" || r.method == "engine.census" {
                let out = match r.method.as_str() {
                    "engine.ping" => Ok(json!({"pong": true, "api": 1, "version": env!("CARGO_PKG_VERSION"), "git": crate::keeper::GIT_SHA})),
                    // keeper K2: entities by archetype and the streaming tables (leak hunts)
                    "engine.census" => Ok(crate::keeper::census_json(world, r.params.get("top").and_then(|v| v.as_u64()).unwrap_or(60).clamp(1, 400) as usize)),
                    _ => Ok(status(world, &sv)),
                };
                let _ = r.tx.send(reply(&r.id, out, cap_of(&r.params)));
            } else {
                sv.queue.push_back(r);
            }
        }
        loop {
            if let Some(mut a) = sv.active.take() {
                match poll(world, &mut a.job) {
                    Some(out) => {
                        let _ = a.req.tx.send(reply(&a.req.id, out, a.cap));
                    }
                    None => {
                        sv.active = Some(a);
                        return;
                    }
                }
            }
            let Some(req) = sv.queue.pop_front() else { return };
            let cap = if req.method == "scene.digest" {
                (req.params.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize * 160).clamp(CAP, CAP_MAX)
            } else {
                cap_of(&req.params)
            };
            match start(world, &mut sv, &req) {
                Ok(Start::Done(v)) => {
                    let _ = req.tx.send(reply(&req.id, Ok(v), cap));
                }
                Ok(Start::Job(job)) => sv.active = Some(Active { req, job, cap }),
                Err(f) => {
                    let _ = req.tx.send(reply(&req.id, Err(f), cap));
                }
            }
        }
    });
}

enum Start {
    Done(Value),
    Job(Job),
}

fn status(world: &mut World, sv: &Serve) -> Value {
    let mem = crate::keeper::status_json(world);
    let s = world.resource::<crate::runtime::Session>();
    let state = if crate::game::is_game() { crate::game::state_name(world) } else if !s.playing() { "editor" } else if s.paused() { "paused" } else { "playing" };
    json!({"map": crate::level_dir(), "state": state, "frame": sv.frame, "fps": (sv.fps * 10.0).round() / 10.0, "ready": readiness(),
        "busy": sv.active.as_ref().map(|a| a.req.method.clone()), "queued": sv.queue.len(), "mem": mem})
}

fn script_job(world: &mut World, ops: &str, timeout: f32, tag: &'static str) -> Result<Start, Fail> {
    let Some(mut sc) = world.get_resource_mut::<crate::script::Script>() else {
        return Err(fail(-32603, "no script interpreter", "start the exe with --serve"));
    };
    sc.load(ops).map_err(|e| fail(-32602, format!("script: {e}"), "ops are .wps lines (src/script.rs parse): view, cam, press, pick, apply, undo, shot, probe, expect..."))?;
    Ok(Start::Job(Job::Script { until: Instant::now() + Duration::from_secs_f32(timeout), tag }))
}

fn start(world: &mut World, sv: &mut Serve, req: &Req) -> Result<Start, Fail> {
    let p = &req.params;
    let timeout = f32_of(p, "timeout_s").unwrap_or(600.0).clamp(0.0, 3600.0);
    match req.method.as_str() {
        "engine.wait_ready" => Ok(Start::Job(Job::Ready { until: Instant::now() + Duration::from_secs_f32(timeout), timeout })),
        "engine.quit" => {
            sv.quit_at = Some(sv.frame + 5);
            Ok(Start::Done(json!({"quitting": true})))
        }
        "script.run" => {
            let ops = p.get("ops").and_then(|v| v.as_str()).ok_or_else(|| fail(-32602, "ops must be a string of .wps lines", "{\"ops\": \"cam 0 40 0 10 0 10\\nwait 5\"}"))?;
            script_job(world, ops, timeout, "run")
        }
        "edit.undo" | "edit.redo" => {
            let n = p.get("n").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 1000);
            let op = if req.method == "edit.undo" { "undo" } else { "redo" };
            script_job(world, &format!("{op} {n}\nwait 2"), timeout, "undo")
        }
        "map.save" => {
            if world.resource::<crate::runtime::Session>().playing() {
                return Err(fail(-32004, "the map saves in the editor only", "call play.stop first"));
            }
            script_job(world, "press F5\nwait 1\nrelease F5\nwait 3", timeout, "save")
        }
        "capture" => {
            let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("scripts/out/capture.png").to_string();
            let cam = p.get("cam").map(cam_of).transpose()?;
            let subject = p.get("subject").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let shot = Shot { name: stem(&path), path, cam, time: None, subject, now: p.get("now").and_then(|v| v.as_bool()).unwrap_or(false) };
            Ok(Start::Job(Job::Shots { kind: Kind::One, list: vec![shot], i: 0, stage: 0, waited: 0, size: size_of(p), ui: p.get("ui").and_then(|v| v.as_bool()).unwrap_or(false), out: Vec::new() }))
        }
        "capture.sheet" => {
            if let Some(files) = p.get("files").and_then(|v| v.as_array()) {
                // shots already on disk (one per game state, say) composed into one sheet
                let files: Vec<String> = files.iter().filter_map(|v| v.as_str().map(String::from)).collect();
                if files.is_empty() || files.len() > 64 {
                    return Err(fail(-32602, format!("{} files", files.len()), "1..64 png paths"));
                }
                let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("scripts/out/sheet.png").to_string();
                let cols = p.get("cols").and_then(|v| v.as_u64()).map(|c| c as u32).unwrap_or_else(|| (files.len() as f32).sqrt().ceil() as u32).clamp(1, 16);
                let cell_w = p.get("cell_w").and_then(|v| v.as_u64()).unwrap_or(400).clamp(64, 1600) as u32;
                let (w, h) = sheet(&files, &path, cols, cell_w).map_err(|e| fail(-32603, e, "every file must be a readable png"))?;
                return Ok(Start::Done(json!({"path": path, "cols": cols, "size": [w, h], "cells": files.len()})));
            }
            let shots = p.get("shots").and_then(|v| v.as_array()).ok_or_else(|| fail(-32602, "shots must be [{name, cam}]", "{\"shots\": [{\"name\": \"a\", \"cam\": {\"pos\": [0,30,0], \"yaw\": 45, \"pitch\": -20}}]}"))?;
            if shots.is_empty() || shots.len() > 64 {
                return Err(fail(-32602, format!("{} shots", shots.len()), "1..64 shots a sheet"));
            }
            let path = p.get("path").and_then(|v| v.as_str()).unwrap_or("scripts/out/sheet.png").to_string();
            let dir = format!("{}/{}_cells", std::path::Path::new(&path).parent().map(|d| d.to_string_lossy().to_string()).filter(|d| !d.is_empty()).unwrap_or(".".into()), stem(&path));
            let mut list = Vec::new();
            for (i, s) in shots.iter().enumerate() {
                let name = s.get("name").and_then(|v| v.as_str()).map(String::from).unwrap_or(format!("cell{i}"));
                let cam = s.get("cam").map(cam_of).transpose()?;
                list.push(Shot { path: format!("{dir}/{i:02}_{}.png", name.replace(['/', '\\', ' '], "_")), name, cam, time: None, subject: String::new(), now: false });
            }
            let cols = p.get("cols").and_then(|v| v.as_u64()).map(|c| c as u32).unwrap_or_else(|| (list.len() as f32).sqrt().ceil() as u32).clamp(1, 16);
            let cell_w = p.get("cell_w").and_then(|v| v.as_u64()).unwrap_or(400).clamp(64, 1600) as u32;
            Ok(Start::Job(Job::Shots { kind: Kind::Sheet { path, cols, cell_w }, list, i: 0, stage: 0, waited: 0, size: size_of(p), ui: p.get("ui").and_then(|v| v.as_bool()).unwrap_or(false), out: Vec::new() }))
        }
        "capture.frames" => {
            let prefix = p.get("prefix").and_then(|v| v.as_str()).ok_or_else(|| fail(-32602, "prefix must be a path prefix", "{\"prefix\": \"scripts/out/orbit\", \"n\": 24, \"step_s\": 0.1}"))?.to_string();
            let n = p.get("n").and_then(|v| v.as_u64()).unwrap_or(10) as usize;
            if n == 0 || n > SHOTS_MAX {
                return Err(fail(-32602, format!("n = {n}"), format!("1..{SHOTS_MAX} frames a call")));
            }
            let step_s = f32_of(p, "step_s").unwrap_or(1.0 / 30.0).clamp(0.0, 60.0);
            let from = p.get("cam_from").map(cam_of).transpose()?;
            let to = p.get("cam_to").map(cam_of).transpose()?.or(from);
            let base = crate::shots::shot_time(&stem(&prefix));
            let list = (0..n)
                .map(|i| {
                    let t = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.0 };
                    let cam = from.zip(to).map(|(a, b)| Cam { eye: a.eye.lerp(b.eye, t), target: a.target.lerp(b.target, t), fov: a.fov.zip(b.fov).map(|(x, y)| x + (y - x) * t).or(a.fov) });
                    let name = format!("{}_{i:03}", stem(&prefix));
                    Shot { name, path: format!("{prefix}_{i:03}.png"), cam, time: Some(base + Duration::from_secs_f32(step_s * i as f32)), subject: String::new(), now: false }
                })
                .collect();
            Ok(Start::Job(Job::Shots { kind: Kind::Frames { prefix, step_s }, list, i: 0, stage: 0, waited: 0, size: size_of(p), ui: p.get("ui").and_then(|v| v.as_bool()).unwrap_or(false), out: Vec::new() }))
        }
        // round C3: a render from a camera matched to a target frame, beside the target, with metrics
        "look.compare" => {
            let target = p.get("target").and_then(|v| v.as_str()).ok_or_else(|| fail(-32602, "target must be the target image path", "{\"target\": \"D:/WorldPlanner_bench/style/craft/A01_felt_cardboard.png\", \"cam\": {\"pos\": [0, 2, 0], \"target\": [0, 1, -5], \"fov\": 55}, \"name\": \"A01\", \"out\": \"scripts/out/compare\"}"))?.to_string();
            let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("compare").to_string();
            let dir = p.get("out").and_then(|v| v.as_str()).unwrap_or("scripts/out/compare").to_string();
            let path = p.get("shot").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("{dir}/{name}_render.png"));
            let cam = p.get("cam").or_else(|| p.get("camera")).map(cam_of).transpose()?;
            let _ = std::fs::create_dir_all(&dir);
            let shot = Shot { name: stem(&path), path, cam, time: None, subject: String::new(), now: false };
            Ok(Start::Job(Job::Shots { kind: Kind::Compare { target, dir, name }, list: vec![shot], i: 0, stage: 0, waited: 0, size: size_of(p), ui: false, out: Vec::new() }))
        }
        // round C3: the craft terrain's editor tools (mesher/craft/api.rs)
        m if crate::mesher::craft::api::owns(m) => crate::mesher::craft::api::call(world, m, p).map(Start::Done).map_err(|e| fail(-32602, e, crate::mesher::craft::api::HINT)),
        "map.list" => {
            let cur = crate::level_dir();
            let maps: Vec<Value> = crate::maps::list().iter().map(|m| json!({"name": m.name, "dir": m.dir, "biome": m.biome, "size": m.size, "current": m.dir == cur})).collect();
            Ok(Start::Done(json!({"count": maps.len(), "maps": maps})))
        }
        "map.load" => {
            let name = p.get("name").and_then(|v| v.as_str()).ok_or_else(|| fail(-32602, "name must be a map name or dir", "map.list shows them"))?;
            let m = crate::maps::list().into_iter().find(|m| m.name == name || m.dir == name || crate::maps::stem(&m.name) == name);
            let Some(m) = m else { return Err(fail(-32004, format!("no map {name}"), "map.list shows the maps")) };
            // keeper K4-B1: the relaunch below is an editor boot (`--world`), so in a game boot it left the game
            if crate::game::is_game() {
                return Err(fail(-32602, "map.load needs an editor boot; a game boot loads the maps of its game.json", "game.menu quit_title, then new_game reloads the start map"));
            }
            // a map is chosen at launch: start the exe again on it and this port, then quit
            let exe = std::env::current_exe().map_err(|e| fail(-32603, e.to_string(), ""))?;
            let mut c = std::process::Command::new(exe);
            if m.dir != "worlds" {
                c.args(["--world", &m.dir]);
            }
            c.args(["--serve", &port().unwrap_or(PORT).to_string()]);
            c.spawn().map_err(|e| fail(-32603, format!("relaunch: {e}"), ""))?;
            sv.quit_at = Some(sv.frame + 5);
            Ok(Start::Done(json!({"relaunch": true, "map": m.dir, "port": port()})))
        }
        "scene.ground" => {
            let (x, z) = (f32_of(p, "x").unwrap_or(0.0), f32_of(p, "z").unwrap_or(0.0));
            let height = world.get_resource::<crate::streaming::GenRes>().map(|g| r2(g.0.height(x, z)));
            let vw = &world.resource::<Vw>().0;
            let top = vw.raycast(Vec3::new(x, height.unwrap_or(0.0) as f32 + 300.0, z), Vec3::NEG_Y, 900.0).map(|(c, _)| {
                let mat = vw.get(c).mat;
                json!({"y": r2((c.y + 1) as f32 * crate::voxel::VOXEL), "mat": mat, "family": format!("{:?}", crate::voxel::family(mat))})
            });
            Ok(Start::Done(json!({"x": r2(x), "z": r2(z), "height": height, "top": top})))
        }
        "scene.ray" => scene_ray(world, p).map(Start::Done),
        // the medium is chosen at boot (--medium / WP_MEDIUM / game.json); `dof` toggles its depth of field
        "look.medium" => {
            // `medium` switches live (load on, release off; E2), `dof` toggles its depth of field
            let mut secs = None;
            if let Some(n) = p.get("medium").and_then(|v| v.as_str()) {
                secs = Some(crate::medium::switch(world, n).map_err(|e| fail(-32602, e, "\"medium\": \"craft\" or \"semi-real\" (assets/media/<name>.json)"))?);
            }
            if let Some(on) = p.get("dof").and_then(|v| v.as_bool()) {
                crate::medium::DOF_ON.store(on, std::sync::atomic::Ordering::Relaxed);
            }
            let m = crate::medium::active();
            Ok(Start::Done(json!({"medium": crate::medium::name(), "active": m.is_some(), "dof": m.is_some() && crate::medium::dof_on(), "switch_s": secs})))
        }
        "scene.digest" => Ok(Start::Done(digest(world, p.get("limit").and_then(|v| v.as_u64()).unwrap_or(20).min(400) as usize))),
        "player.state" => {
            let pf = crate::platformer::state_json(world);
            let st = world.resource::<crate::runtime::Session>();
            let state = if !st.playing() { "editor" } else if st.paused() { "paused" } else { "playing" };
            let mut q = world.query::<(&Transform, &Player)>();
            let (t, pl) = q.single(world).map_err(|_| fail(-32004, "no player", ""))?;
            Ok(Start::Done(json!({"pos": v3(t.translation), "vel": v3(pl.vel), "mode": format!("{:?}", pl.mode), "body_yaw": (pl.body_yaw.to_degrees() * 10.0).round() / 10.0, "state": state, "walk_left_s": crate::player::drive_left(), "platformer": pf})))
        }
        "player.input" => {
            let n = crate::platformer::queue_input(world, p).map_err(|e| fail(-32004, e, "docs/AGENT_API.md player.input"))?;
            let timeout = f32_of(p, "timeout_s").unwrap_or(60.0).clamp(1.0, 600.0);
            if n == 0 {
                Ok(Start::Done(crate::platformer::state_json(world).unwrap_or(Value::Null)))
            } else {
                Ok(Start::Job(Job::Input { until: Instant::now() + Duration::from_secs_f32(timeout) }))
            }
        }
        "player.teleport" => {
            let pos = need_vec3(p, "pos")?;
            let walk = p.get("walk").and_then(|v| v.as_bool()).unwrap_or(true);
            let mut q = world.query::<(&mut Transform, &mut Player)>();
            let (mut t, mut pl) = q.single_mut(world).map_err(|_| fail(-32004, "no player", ""))?;
            t.translation = pos;
            pl.vel = Vec3::ZERO;
            pl.mode = if walk { crate::player::Move::Walk } else { crate::player::Move::Fly };
            Ok(Start::Done(json!({"pos": v3(pos), "mode": if walk { "Walk" } else { "Fly" }})))
        }
        "game.state" => Ok(Start::Done(crate::game::state_json(world))),
        "game.menu" => {
            let item = p.get("item").and_then(|v| v.as_str()).ok_or_else(|| fail(-32602, "item must be a string", "{\"item\": \"new_game\"}"))?;
            crate::game::press(world, item).map(Start::Done).map_err(|(m, h)| fail(-32602, m, h))
        }
        "game.wait_state" => {
            let want = p.get("state").and_then(|v| v.as_str()).map(|s| s.to_ascii_lowercase()).ok_or_else(|| fail(-32602, "state must be a string", "{\"state\": \"title\", \"timeout_s\": 60}"))?;
            if !crate::game::STATES.contains(&want.as_str()) {
                return Err(fail(-32602, format!("no state {want}"), format!("states: {}", crate::game::STATES.join(", "))));
            }
            Ok(Start::Job(Job::State { want, until: Instant::now() + Duration::from_secs_f32(timeout), timeout }))
        }
        "play.start" | "play.stop" => {
            let play = req.method == "play.start";
            world.resource_mut::<crate::runtime::Session>().request(play);
            Ok(Start::Done(json!({"requested": if play { "playing" } else { "editor" }})))
        }
        "player.walk" => {
            // the hero of a game with no platformer controller (move_player): walk or fly along a world direction
            let d = need_vec3(p, "dir")?;
            let secs = f32_of(p, "seconds").unwrap_or(1.0).clamp(0.0, 60.0);
            crate::player::drive(Vec3::new(d.x, 0.0, d.z).clamp_length_max(1.0), secs);
            Ok(Start::Done(json!({"dir": v3(d), "seconds": secs})))
        }
        m if m.starts_with("sky.") => crate::sky::call(world, m, p).map(Start::Done).map_err(|e| fail(-32602, e, "sky.fill {brightness, color}: the daytime fill light")),
        m if m.starts_with("mason.") => crate::mason::call(world, m, p).map(Start::Done).map_err(|e| fail(-32602, e, "docs/AGENT_API.md mason; start with mason.state {}")),
        m if m.starts_with("animator.") => crate::animator::call(m, p).map(Start::Done).map_err(|e| fail(-32602, e, "docs/AGENT_API.md animator; start with animator.solve {\"move\": \"gs_overhead_smash\"}")),
        m if m.starts_with("rig.") || m.starts_with("anim.") => crate::anim::api::serve(world, m, p).map(Start::Done).map_err(|e| fail(-32602, e, "docs/ANIMATION_KIT.md; start with rig.describe {\"rig\": \"mannequin\"}")),
        // round goal: GOAL, the Lisp of engine/ea_goal, running inside the engine (engine/ea_goal/GOAL.md Part 5)
        m if m.starts_with("goal.") => goal(world, sv, m, p),
        m if m.starts_with("craft.") => match crate::arch::craft::api::start(world, m, p) {
            Ok(crate::arch::craft::api::Reply::Done(v)) => Ok(Start::Done(v)),
            Ok(crate::arch::craft::api::Reply::Sheet(j)) => {
                let list = j.cells.into_iter().map(|c| Shot { name: c.name, path: c.path, cam: Some(Cam { eye: c.eye, target: c.target, fov: None }), time: None, subject: String::new(), now: false }).collect();
                Ok(Start::Job(Job::Shots { kind: Kind::Craft { path: j.path, lines: j.lines, target: j.target }, list, i: 0, stage: 0, waited: 0, size: size_of(p).or(Some(UVec2::new(j.size.0, j.size.1))), ui: false, out: Vec::new() }))
            }
            Err((c, msg, hint)) => Err(fail(c, msg, hint)),
        },
        m if m.starts_with("audio.") => crate::audio::api(world, m, p).map(Start::Done),
        m if m.starts_with("render.") => crate::quality::api(world, m, p).map(Start::Done),
        m => Err(fail(-32601, format!("no method {m}"), "docs/AGENT_API.md lists the methods")),
    }
}

/// round goal: the Lisp of `goal.eval`, on a thread of its own (the interpreter is single-threaded). A static,
/// not a resource: a resource is an entity here (K1), and nothing may exist until the first goal.eval
/// (`None` until then; replaced by a fresh one if its thread ever stops).
static GOAL_LISP: Mutex<Option<ea_goal::Service>> = Mutex::new(None);

/// round goal: one frame for the Lisp's processes (engine/ea_goal, GOAL.md Part 5): each runs its :trans, a
/// slice of its :code up to the next (suspend), then its :post. Until a process exists this costs one atomic
/// read a frame. On the capture clock the processes advance only on world-ready frames, as the clock does,
/// so a capture's frozen frames never move them. A process that fails is stopped; the reason is logged.
fn goal_tick(world: &mut World, sv: &mut Serve) {
    let Ok(mut held) = GOAL_LISP.try_lock() else { return };
    let Some(lisp) = held.as_mut() else { return };
    if !lisp.has_processes() || (crate::script::capture_clock() && !crate::shots::world_ready()) {
        return;
    }
    let mut step = lisp.tick();
    let done = loop {
        match step {
            ea_goal::Reply::Call { method, params } => step = lisp.resume(goal_call(world, sv, &method, &params)),
            ea_goal::Reply::Done(done) => break done,
        }
    };
    for e in done.get("errors").and_then(|e| e.as_arr()).unwrap_or(&[]) {
        warn!("goal: {}", e.as_str().unwrap_or(""));
    }
}

/// round goal: `goal.eval {code, steps, reset}` evaluates Lisp (engine/ea_goal) in a world that lives as long
/// as the engine, so definitions stay between calls. Every engine method is a Lisp function there, and a
/// call comes back into `start` in the same frame. Inert until the first call (K1): the Lisp thread is
/// made here, never at startup. The reply is `{value, printed}`; a Lisp error is a JSON-RPC error whose
/// message starts with the error's kind and place and whose hint is the Lisp's own.
fn goal(world: &mut World, sv: &mut Serve, m: &str, p: &Value) -> Result<Start, Fail> {
    const DOC: &str = "engine/ea_goal/GOAL.md; start with goal.eval {\"code\": \"(+ 1 2)\"}";
    if m != "goal.eval" {
        return Err(fail(-32601, format!("no method {m}: goal.eval"), DOC));
    }
    // a panic in an engine method called from the Lisp leaves the lock poisoned; the Lisp itself is sound
    // (its next evaluation first ends the one that was cut off), so the lock is taken all the same
    GOAL_LISP.clear_poison();
    let mut held = GOAL_LISP.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let reset = p.get("reset").and_then(|v| v.as_bool()) == Some(true);
    let stopped = held.as_ref().is_some_and(|l| l.is_stopped());
    if held.is_none() || stopped {
        *held = Some(ea_goal::Service::start().map_err(|e| fail(-32603, e, "the Lisp thread could not be started"))?);
        if stopped && !reset {
            return Err(fail(-32603, "the Lisp thread had stopped; a fresh one runs now, and what was defined before is gone", "send the code again"));
        }
    } else if reset {
        if let Some(ea_goal::Reply::Done(done)) = held.as_mut().map(|l| l.reset()) {
            if done.get("error").is_some() {
                return Err(fail(-32603, "the Lisp could not be reset", "send goal.eval again: a fresh Lisp is started"));
            }
        }
    }
    let Some(lisp) = held.as_mut() else {
        return Err(fail(-32603, "the Lisp is not running", "send goal.eval again"));
    };
    let Some(code) = p.get("code").and_then(|v| v.as_str()) else {
        return if reset { Ok(Start::Done(json!({"reset": true}))) } else { Err(fail(-32602, "code: the Lisp text to evaluate", DOC)) };
    };
    let mut step = lisp.eval(code, p.get("steps").and_then(|v| v.as_u64()));
    let done = loop {
        match step {
            ea_goal::Reply::Call { method, params } => step = lisp.resume(goal_call(world, sv, &method, &params)),
            ea_goal::Reply::Done(done) => break done,
        }
    };
    // ea_goal has no dependencies, so it has its own JSON type; text carries a value across
    let Ok(done) = serde_json::from_str::<Value>(&done.write()) else {
        return Err(fail(-32602, "[limit] the value is nested too deep to be sent as JSON (more than 127 levels)", "give back a part of it, or less nesting"));
    };
    let Some(e) = done.get("error") else { return Ok(Start::Done(done)) };
    let text = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let place = match (e.get("line").and_then(|v| v.as_u64()), e.get("col").and_then(|v| v.as_u64())) {
        (Some(line), Some(col)) => format!("line {line}, col {col}: "),
        _ => String::new(),
    };
    // an engine method's own error keeps its code; an error of the Lisp is a wrong `code` param
    Err(fail(e.get("code").and_then(|v| v.as_i64()).unwrap_or(-32602), format!("[{}] {place}{}", text("kind"), text("message")), text("hint")))
}

/// One engine method called from inside the Lisp of `goal.eval`. The methods that have done their work by
/// the time `start` returns a job are refused BY NAME before `start` is called; any other method that
/// turns out to span frames is refused afterwards (its work is all in `poll`, so nothing has happened).
fn goal_call(world: &mut World, sv: &mut Serve, method: &str, params: &ea_goal::Json) -> Result<ea_goal::Json, ea_goal::HostError> {
    use ea_goal::{HostError, HostErrorKind};
    let refuse = |why: &str| HostError::new(HostErrorKind::Unsupported, format!("{method}: {why}")).with_hint("call it directly instead: wpctl, or goal outside the engine");
    const SPAN: &str = "takes more than one frame, so it cannot run inside goal.eval";
    if ["script.run", "edit.undo", "edit.redo", "map.save", "player.input", "look.compare", "craft.sheet"].contains(&method) {
        return Err(refuse(SPAN));
    }
    if method.starts_with("goal.") {
        return Err(refuse("the Lisp cannot call itself through the engine"));
    }
    let Ok(p) = serde_json::from_str::<Value>(&params.write()) else {
        return Err(HostError::engine(-32602, format!("{method}: the params are nested too deep (more than 127 levels)"), "pass less nesting"));
    };
    let out = match method {
        // pump answers these three for a request from the wire; the same answers here
        "engine.ping" => json!({"pong": true, "api": 1, "version": env!("CARGO_PKG_VERSION"), "git": crate::keeper::GIT_SHA}),
        "engine.status" => status(world, sv),
        "engine.census" => crate::keeper::census_json(world, p.get("top").and_then(|v| v.as_u64()).unwrap_or(60).clamp(1, 400) as usize),
        _ => match start(world, sv, &Req { id: Value::Null, method: method.to_string(), params: p, tx: mpsc::channel().0 }) {
            Ok(Start::Done(v)) => v,
            Ok(Start::Job(_)) => return Err(refuse(SPAN)),
            Err((code, msg, hint)) => return Err(HostError::engine(code, msg, hint)),
        },
    };
    ea_goal::Json::parse(&out.to_string()).map_err(|e| HostError::new(HostErrorKind::BadReply, format!("{method}: {e}")))
}

/// Polls a running job: Some(reply) when it has finished.
fn poll(world: &mut World, job: &mut Job) -> Option<Result<Value, Fail>> {
    match job {
        Job::Input { until } => {
            if crate::platformer::queued(world) == 0 {
                Some(Ok(crate::platformer::state_json(world).unwrap_or(Value::Null)))
            } else if Instant::now() > *until {
                Some(Err(fail(-32002, "input frames not used in time", "the game must be playing (game.wait_state ingame), not paused")))
            } else {
                None
            }
        }
        Job::Ready { until, timeout } => {
            if ready_all() {
                return Some(Ok(json!({"ready": true, "subsystems": readiness()})));
            }
            (Instant::now() > *until).then(|| {
                let waiting: Vec<&str> = crate::shots::readiness().iter().filter(|r| !r.1 && r.0 != "water").map(|r| r.0).collect();
                Err(fail(-32002, format!("not ready after {timeout} s (waiting on {})", if waiting.is_empty() { "the start barrier".into() } else { waiting.join("+") }), "call again with a larger timeout_s; engine.status shows each subsystem"))
            })
        }
        Job::State { want, until, timeout } => {
            if crate::game::reached(world, want) {
                return Some(Ok(json!({"state": crate::game::state_name(world)})));
            }
            (Instant::now() > *until).then(|| Err(fail(-32002, format!("state {want} not reached after {timeout} s (now {})", crate::game::state_name(world)), "game.state shows the state, its menu and whether it settled")))
        }
        Job::Script { until, tag } => {
            let sc = world.resource::<crate::script::Script>();
            if !sc.done() {
                if Instant::now() > *until {
                    let _ = world.resource_mut::<crate::script::Script>().load("");
                    return Some(Err(fail(-32002, "script timed out (its remaining ops were dropped)", "pass a larger timeout_s or split the ops")));
                }
                return None;
            }
            let (pass, failn, out) = sc.report();
            let errors: Vec<&String> = out.iter().filter(|l| l.starts_with("FAIL")).take(20).collect();
            // the log fits the default cap: lines past ~3 KB are counted, not sent
            let (mut log, mut used) = (Vec::new(), 0usize);
            for l in out {
                used += l.len() + 4;
                if used > 3000 {
                    break;
                }
                log.push(l.clone());
            }
            let mut v = json!({"passed": pass, "failed": failn, "errors": errors, "log": log, "truncated": out.len() - log.len()});
            let h = world.resource::<History>();
            if *tag == "undo" {
                v["undo"] = json!(h.undo.len());
                v["redo"] = json!(h.redo.len());
            }
            if *tag == "save" {
                v["map"] = json!(crate::level_dir());
            }
            Some(Ok(v))
        }
        Job::Shots { kind, list, i, stage, waited, size, ui, out } => {
            let shot = &list[*i];
            match *stage {
                0 => {
                    // after any script ops still running; then size, pose and fov
                    // (a `now` shot doesn't wait: the serve script only starts once the world is ready)
                    if !shot.now && !world.get_resource::<crate::script::Script>().is_none_or(|s| s.done()) {
                        return None;
                    }
                    if let Some(sz) = *size {
                        let mut q = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
                        if let Ok(mut w) = q.single_mut(world) {
                            if w.physical_width() != sz.x || w.physical_height() != sz.y {
                                w.resolution.set_physical_resolution(sz.x, sz.y);
                            }
                        }
                    }
                    // the builder UI hidden unless asked for (`ui: true`)
                    world.resource_mut::<crate::state::Tool>().show_ui = *ui && !crate::game::is_game();
                    if let Some(c) = shot.cam {
                        if let Some(mut sc) = world.get_resource_mut::<crate::script::Script>() {
                            sc.set_pose(Some((c.eye, c.target)));
                        }
                        if let Some(f) = c.fov {
                            let mut q = world.query_filtered::<&mut Projection, With<CamRig>>();
                            for mut pr in q.iter_mut(world) {
                                if let Projection::Perspective(pp) = &mut *pr {
                                    pp.fov = f;
                                }
                            }
                            world.resource_mut::<crate::shots::Capture>().fov = f;
                            if matches!(kind, Kind::Compare { .. }) {
                                crate::side::FOV_PIN.store(f.to_bits(), std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                    }
                    *stage = 1;
                    *waited = 0;
                    None
                }
                1 => {
                    *waited += 1;
                    if let Some(sz) = *size {
                        let mut q = world.query_filtered::<&Window, With<PrimaryWindow>>();
                        let ok = q.single(world).is_ok_and(|w| w.physical_width() == sz.x && w.physical_height() == sz.y);
                        if !ok && *waited < 300 {
                            return None;
                        }
                    }
                    if let Some(d) = std::path::Path::new(&shot.path).parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::remove_file(&shot.path);
                    let target = shot.cam.map(|c| c.target);
                    let mut capr = world.resource_mut::<crate::shots::Capture>();
                    capr.now = shot.now;
                    capr.begin_at(&shot.name, shot.path.clone(), shot.subject.clone(), target, shot.time);
                    *stage = 2;
                    None
                }
                _ => {
                    let mut cap = world.resource_mut::<crate::shots::Capture>();
                    if cap.busy() {
                        return None;
                    }
                    let sc = shotcam(cap.last.take().as_deref());
                    let ok = std::fs::metadata(&shot.path).map(|m| m.len() > 0).unwrap_or(false);
                    let ms = shot.time.unwrap_or_else(|| crate::shots::shot_time(&shot.name)).as_millis() as u64;
                    out.push(json!({"name": shot.name, "path": shot.path, "ok": ok, "ms": ms, "shotcam": sc}));
                    *i += 1;
                    *stage = 0;
                    (*i == list.len()).then(|| finish(kind, std::mem::take(out)))
                }
            }
        }
    }
}

fn warn_of(s: &Value) -> Option<String> {
    s["shotcam"]["bad"].as_str().filter(|b| !b.is_empty()).map(|b| format!("bad camera: {b}"))
}

fn finish(kind: &Kind, out: Vec<Value>) -> Result<Value, Fail> {
    if let Some(m) = out.iter().find(|s| s["ok"] != json!(true)) {
        return Err(fail(-32003, format!("capture wrote no file: {}", m["path"]), "check the path's folder is writable; the window must not be minimized"));
    }
    match kind {
        Kind::One => {
            let s = &out[0];
            let mut v = json!({"path": s["path"], "ms": s["ms"], "shotcam": s["shotcam"]});
            if let Some(w) = warn_of(s) {
                v["warn"] = json!(w);
            }
            Ok(v)
        }
        Kind::Compare { target, dir, name } => {
            let s = &out[0];
            let shot = s["path"].as_str().unwrap_or("").to_string();
            let mut v = crate::target_match::compare(target, &shot, dir, name).map_err(|e| fail(-32003, format!("look.compare: {e}"), "target and shot must be readable PNG files"))?;
            v["shotcam"] = s["shotcam"].clone();
            Ok(v)
        }
        Kind::Sheet { path, cols, cell_w } => {
            let files: Vec<String> = out.iter().map(|s| s["path"].as_str().unwrap_or("").to_string()).collect();
            let (cw, ch) = sheet(&files, path, *cols, *cell_w).map_err(|e| fail(-32003, format!("sheet: {e}"), "the cell PNGs are in the _cells folder next to path"))?;
            let cells: Vec<Value> = out
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let mut c = json!({"i": i, "name": s["name"]});
                    if let Some(w) = warn_of(s) {
                        c["warn"] = json!(w);
                    }
                    c
                })
                .collect();
            Ok(json!({"path": path, "cols": cols, "cell": [cw, ch], "cells": cells}))
        }
        Kind::Craft { path, lines, target } => {
            let files: Vec<String> = out.iter().map(|s| s["path"].as_str().unwrap_or("").to_string()).collect();
            let (w, h) = crate::arch::craft::api::compose(&files, path, lines, target.as_ref()).map_err(|e| fail(-32003, format!("craft sheet: {e}"), "the cell PNGs are in the _cells folder next to path"))?;
            Ok(json!({"path": path, "size": [w, h], "cells": files.len(), "info": lines}))
        }
        Kind::Frames { prefix, step_s } => {
            let warns: Vec<Value> = out.iter().enumerate().filter_map(|(i, s)| warn_of(s).map(|w| json!({"i": i, "warn": w}))).take(20).collect();
            Ok(json!({"prefix": prefix, "n": out.len(), "first": out[0]["path"], "last": out[out.len() - 1]["path"], "step_s": step_s, "ms0": out[0]["ms"], "warns": warns}))
        }
    }
}

/// 3x5 digit glyphs, rows top to bottom, 3 bits a row (MSB left).
const DIGITS: [u16; 10] = [0x7B6F, 0x2492, 0x73E7, 0x73CF, 0x5BC9, 0x79CF, 0x79EF, 0x7249, 0x7BEF, 0x7BCF];

/// Draws `n` at (x, y) in white on a black box, 3 px a glyph pixel.
fn label(img: &mut image::RgbaImage, x: u32, y: u32, n: usize) {
    let s = 3u32;
    let digits: Vec<u32> = n.to_string().bytes().map(|b| (b - b'0') as u32).collect();
    let (bw, bh) = (digits.len() as u32 * 4 * s + s, 7 * s);
    for yy in y..(y + bh).min(img.height()) {
        for xx in x..(x + bw).min(img.width()) {
            img.put_pixel(xx, yy, image::Rgba([0, 0, 0, 255]));
        }
    }
    for (k, d) in digits.iter().enumerate() {
        let g = DIGITS[*d as usize];
        for row in 0..5u32 {
            for col in 0..3u32 {
                if g >> (14 - (row * 3 + col)) & 1 == 1 {
                    let (px, py) = (x + s + (k as u32 * 4 + col) * s, y + s + row * s);
                    for dy in 0..s {
                        for dx in 0..s {
                            if px + dx < img.width() && py + dy < img.height() {
                                img.put_pixel(px + dx, py + dy, image::Rgba([255, 255, 255, 255]));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One contact sheet PNG of the cell files, `cols` across, `cell_w` wide, numbered from 0.
fn sheet(files: &[String], path: &str, cols: u32, cell_w: u32) -> Result<(u32, u32), String> {
    let imgs: Vec<image::RgbaImage> = files.iter().map(|p| image::open(p).map(|i| i.to_rgba8()).map_err(|e| format!("{p}: {e}"))).collect::<Result<_, _>>()?;
    let (w0, h0) = imgs[0].dimensions();
    let cell_h = ((cell_w as u64 * h0 as u64) / w0.max(1) as u64).max(1) as u32;
    let rows = (imgs.len() as u32).div_ceil(cols);
    let mut out = image::RgbaImage::from_pixel(cols * cell_w, rows * cell_h, image::Rgba([0, 0, 0, 255]));
    for (k, im) in imgs.iter().enumerate() {
        let small = image::imageops::resize(im, cell_w, cell_h, image::imageops::FilterType::Triangle);
        let (x, y) = ((k as u32 % cols) * cell_w, (k as u32 / cols) * cell_h);
        image::imageops::overlay(&mut out, &small, x as i64, y as i64);
        label(&mut out, x + 4, y + 4, k);
    }
    if let Some(d) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(d);
    }
    out.save(path).map_err(|e| e.to_string())?;
    Ok((cell_w, cell_h))
}

/// scene.ray: the first voxel hit or arch piece box along the ray.
fn scene_ray(world: &mut World, p: &Value) -> Result<Value, Fail> {
    let from = need_vec3(p, "from")?;
    let dir = need_vec3(p, "dir")?.normalize_or_zero();
    if dir == Vec3::ZERO {
        return Err(fail(-32602, "dir is zero", "\"dir\": [0, -1, 0]"));
    }
    let max = f32_of(p, "max").unwrap_or(200.0).clamp(0.1, 2000.0);
    let vw = &world.resource::<Vw>().0;
    let vox = vw.raycast(from, dir, max).map(|(c, n)| {
        let centre = (c.as_vec3() + 0.5) * crate::voxel::VOXEL;
        let nf = n.as_vec3();
        // the hit on the voxel's entry face
        let t = ((centre - from).dot(dir) - 0.5 * crate::voxel::VOXEL * nf.abs().dot(dir.abs())).max(0.0);
        (t, c, nf, vw.get(c).mat)
    });
    // arch pieces: ray against their bounding boxes (slab test), nearest entry
    let mut best: Option<(f32, Vec3, String, u32)> = None;
    let mut q = world.query::<(&crate::arch::Piece, &crate::arch::PieceBounds)>();
    for (pc, b) in q.iter(world) {
        let (mut t0, mut t1, mut nrm) = (0.0f32, max, Vec3::ZERO);
        let mut hit = true;
        for k in 0..3 {
            let (o, d, lo, hi) = (from[k], dir[k], b.0[k], b.1[k]);
            if d.abs() < 1e-8 {
                if o < lo || o > hi {
                    hit = false;
                    break;
                }
                continue;
            }
            let (mut a, mut c) = ((lo - o) / d, (hi - o) / d);
            if a > c {
                std::mem::swap(&mut a, &mut c);
            }
            if a > t0 {
                t0 = a;
                nrm = Vec3::ZERO;
                nrm[k] = -d.signum();
            }
            t1 = t1.min(c);
            if t0 > t1 {
                hit = false;
                break;
            }
        }
        if hit && best.as_ref().is_none_or(|b| t0 < b.0) {
            best = Some((t0, nrm, pc.def.to_string(), pc.id));
        }
    }
    match (vox, best) {
        (None, None) => Ok(json!({"hit": false, "max": max})),
        (Some((t, c, n, mat)), b) if b.as_ref().is_none_or(|b| t <= b.0) => Ok(json!({"hit": true, "kind": "voxel", "dist": r2(t), "pos": v3(from + dir * t),
            "normal": v3(n), "voxel": [c.x, c.y, c.z], "mat": mat, "family": format!("{:?}", crate::voxel::family(mat))})),
        (_, Some((t, n, def, id))) => Ok(json!({"hit": true, "kind": "arch", "name": def, "id": id, "dist": r2(t), "pos": v3(from + dir * t), "normal": v3(n), "note": "piece bounding box"})),
        _ => Ok(json!({"hit": false, "max": max})),
    }
}

/// scene.digest: counts by kind, map bounds, the first `limit` markers.
fn digest(world: &mut World, limit: usize) -> Value {
    let mut arch: std::collections::BTreeMap<String, usize> = Default::default();
    let mut q = world.query::<&crate::arch::Piece>();
    for pc in q.iter(world) {
        *arch.entry(pc.def.to_string()).or_default() += 1;
    }
    let mut top: Vec<(String, usize)> = arch.into_iter().collect();
    let arch_n: usize = top.iter().map(|t| t.1).sum();
    top.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    top.truncate(10);
    let props = world.query::<&crate::props::Prop>().iter(world).count();
    let lights = world.query::<&crate::lights::LightProp>().iter(world).count();
    let mut marks: Vec<(u8, Vec3)> = world.query::<(&crate::markers::Marker, &Transform)>().iter(world).map(|(m, t)| (m.kind, t.translation)).collect();
    marks.sort_by(|a, b| (a.1.x, a.1.z, a.1.y, a.0).partial_cmp(&(b.1.x, b.1.z, b.1.y, b.0)).unwrap_or(std::cmp::Ordering::Equal));
    let kind = |k: u8| crate::markers::MARKER_KINDS.get(k as usize).map(|m| m.0).unwrap_or("?");
    let mut by_kind: std::collections::BTreeMap<&str, usize> = Default::default();
    for m in &marks {
        *by_kind.entry(kind(m.0)).or_default() += 1;
    }
    let first: Vec<Value> = marks.iter().take(limit).map(|m| json!({"kind": kind(m.0), "pos": v3(m.1)})).collect();
    let player = world.query::<(&Transform, &Player)>().single(world).ok().map(|(t, _)| v3(t.translation));
    let size = crate::world_size();
    let demo = world.get_resource::<crate::arch::DemoArch>().map(|d| d.0.len()).unwrap_or(0);
    json!({"map": crate::level_dir(), "bounds": {"min": [0.0, 0.0], "max": [size, size]}, "player": player,
        "counts": {"arch": arch_n, "demo_arch": demo, "props": props, "lights": lights, "markers": marks.len()},
        "arch_top": top.iter().map(|t| json!([t.0, t.1])).collect::<Vec<_>>(), "markers_by_kind": by_kind, "markers": first, "markers_more": marks.len().saturating_sub(limit)})
}

#[cfg(test)]
mod keeper_tests {
    use super::*;

    /// K1-B1 (docs/KEEPER.md): 1e39 became inf as f32 and reached the chunk and camera math
    #[test]
    fn api_coords_must_be_finite_and_bounded() {
        let p = json!({"x": 1e39, "z": 12.5, "big": 3e7, "pos": [1.0, 1e39, 2.0], "ok": [1.0, -2.0, 1e6], "neg": [-1e8, 0.0, 0.0]});
        assert_eq!(f32_of(&p, "x"), None);
        assert_eq!(f32_of(&p, "big"), None);
        assert_eq!(f32_of(&p, "z"), Some(12.5));
        assert!(vec3_of(p.get("pos")).is_none() && vec3_of(p.get("neg")).is_none());
        assert_eq!(vec3_of(p.get("ok")), Some(Vec3::new(1.0, -2.0, 1e6)));
        assert!(need_vec3(&p, "pos").is_err());
    }
}

#[cfg(test)]
mod goal_tests {
    use super::*;

    fn eval(world: &mut World, sv: &mut Serve, code: &str) -> Result<Value, Fail> {
        match goal(world, sv, "goal.eval", &json!({"code": code})) {
            Ok(Start::Done(v)) => Ok(v),
            Ok(Start::Job(_)) => panic!("goal.eval never returns a job"),
            Err(f) => Err(f),
        }
    }

    /// round goal: goal.eval keeps its world between calls, reaches engine methods as Lisp functions through
    /// `start`, refuses a method that spans frames by name, reports a Lisp error as -32602 with its hint, and
    /// the processes it spawns advance one frame per goal_tick
    #[test]
    fn goal_eval_keeps_its_world_calls_the_engine_and_ticks_its_processes() {
        let (world, sv) = (&mut World::new(), &mut Serve::default());
        assert_eq!(eval(world, sv, "(+ 1 2)").unwrap(), json!({"value": 3}));
        assert_eq!(eval(world, sv, "(defun twice (x) (* 2 x)) (define n 21)").unwrap(), json!({"value": 21}));
        assert_eq!(eval(world, sv, "(twice n)").unwrap(), json!({"value": 42}));
        assert_eq!(eval(world, sv, "(-> (rig.describe :rig \"mannequin\") bones)").unwrap(), json!({"value": 16}));
        assert_eq!(eval(world, sv, "(-> (engine.ping) pong)").unwrap(), json!({"value": true}));
        assert_eq!(eval(world, sv, "(print \"hello\") nil").unwrap(), json!({"value": null, "printed": "hello\n"}));
        let (code, msg, hint) = eval(world, sv, "(script.run :ops \"wait 1\")").unwrap_err();
        assert!(code == -32602 && msg.starts_with("[unsupported]") && msg.contains("more than one frame") && hint.contains("directly"), "{code} {msg} {hint}");
        let (code, msg, _) = eval(world, sv, "(anim.check :clip \"no_such_clip\")").unwrap_err();
        assert!(code == -32602 && msg.starts_with("[engine]") && msg.contains("no_such_clip"), "{code} {msg}");
        let (code, msg, _) = eval(world, sv, "(define x 1)\n  (car x)").unwrap_err();
        assert!(code == -32602 && msg.starts_with("[type] line 2, col 3: "), "{code} {msg}");
        let (_, msg, _) = eval(world, sv, "(while #t 1)").unwrap_err();
        assert!(msg.starts_with("[limit]"), "an endless loop stops with the budget error: {msg}");
        assert_eq!(eval(world, sv, "(try (goal.eval :code \"1\") (catch e (-> e kind)))").unwrap(), json!({"value": "unsupported"}));
        // craft.sheet does part of its work before it hands back its job, so it is refused by name
        let (_, msg, _) = eval(world, sv, "(craft.sheet :kind \"crate\")").unwrap_err();
        assert!(msg.starts_with("[unsupported]") && msg.contains("more than one frame"), "{msg}");
        // a value or params nested deeper than the engine's JSON reader takes is an error, never null or {}
        let (code, msg, _) = eval(world, sv, "(define deep 1) (dotimes (i 200) (set! deep [deep])) deep").unwrap_err();
        assert!(code == -32602 && msg.starts_with("[limit]") && msg.contains("nested too deep"), "{code} {msg}");
        let (_, msg, _) = eval(world, sv, "(rig.describe :rig deep)").unwrap_err();
        assert!(msg.starts_with("[engine]") && msg.contains("nested too deep"), "{msg}");
        assert_eq!(eval(world, sv, "(length deep)").unwrap(), json!({"value": 1}), "the Lisp is unharmed");
        // processes: nothing moves at spawn; each goal_tick is one frame; a process reaches the engine too
        let spawn = "(define beats []) (defstate counting (thing) :code (behavior (rig) (loop (push! beats (-> (rig.describe :rig rig) bones)) (suspend)))) (process-spawn counting \"mannequin\") (length beats)";
        assert_eq!(eval(world, sv, spawn).unwrap(), json!({"value": 0}));
        for _ in 0..3 {
            goal_tick(world, sv);
        }
        assert_eq!(eval(world, sv, "beats").unwrap(), json!({"value": [16, 16, 16]}));
        assert!(eval(world, sv, "(tick)").unwrap_err().1.contains("every engine frame"), "the engine ticks, not the Lisp");
        assert_eq!(eval(world, sv, "(deactivate (-> (processes) 0)) (length (processes))").unwrap(), json!({"value": 0}));
        assert!(matches!(goal(world, sv, "goal.eval", &json!({})), Err((-32602, _, _))));
        assert!(matches!(goal(world, sv, "goal.nope", &json!({})), Err((-32601, _, _))));
        assert!(matches!(goal(world, sv, "goal.eval", &json!({"reset": true})), Ok(Start::Done(_))));
        assert!(matches!(goal(world, sv, "goal.eval", &json!({"code": "n"})), Err((-32602, _, _))), "reset forgot n");
    }
}
