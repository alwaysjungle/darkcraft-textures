//! Drafts (docs/DRAFT.md): the doorway to motion models. A model only DRAFTS a motion. GOAL keeps the rig, the
//! solve, the laws and the report; the model never gets the final say.
//!
//! `anim.draft` asks a provider named in assets/draft/providers.json for a motion and reads it back. Today the
//! provider is kimodo.cpp: NVIDIA's Kimodo text-to-motion, run on the CPU as an outside program. Then:
//!   1. the draft is measured on the PROVIDER'S OWN BODY, before anything of ours touches it: foot slide inside
//!      its plants, flights that do not fall at gravity, the centre of mass changing speed with no foot down,
//!      and feet that would need more grip than a shoe has. This is column (a) of the report: where the draft lied;
//!   2. it is written as a Crucible track (wp-track-1, `source.kind` "draft", assets/draft/tracks/<name>.track.json),
//!      with those lies as notes on their frames;
//!   3. the track goes straight to anim.crucible.run on `rig` (default kata3_m, from providers.json
//!      `default_rig`; `rig: false` skips this step). That fits it to our rig and bakes it twice,
//!      once with no lesson and once with every lesson in force, then harvests what our laws caught and what
//!      they could not.
//!
//! The provider never runs at bake or play time, and it writes only inside its job folder. A draft is a file,
//! cached by its request (provider, model, prompt, frames, steps, seed): asking again returns the same draft, so
//! the kit stays deterministic. A new model is a new providers.json entry: one that leaves the same three files
//! (skeleton.json, root_positions.f32, local_rotations_xyzw.f32) plus a joint map. MotionBricks (in-betweening)
//! comes in through the same door.
//!
//! `anim.draft {prompt, name?, seconds|frames, seed?, takes?, steps?, provider?, rig? (default kata3_m), redo?, sheet?,
//! save?, gif?, wait?}`, `anim.draft.status {name?}`, `anim.draft.server {stop?}`, `anim.draft.providers`,
//! `anim.draft.list`. Without a name, one is made from the prompt's first words and the seed.
//!
//! In the running engine (the Motion Draft panel, F11, draft_ui.rs) a draft is a background job: anim.draft queues
//! it and returns at once (`wait: true` holds the call instead), one worker runs the jobs in order, and Kimodo runs
//! as a server that keeps its models loaded between drafts; it stops after `server_idle_s` with nothing to do, which
//! frees its memory. Headless (`worldplanner --anim`) a draft runs at once, as a one-off program. Each finished job
//! is copied to providers.json `archive` (E:/Animation Tests).

use bevy::math::{Quat, Vec3};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const G: f32 = 9.81;

/// Body segments for the centre of mass: (from, to, mass fraction), each centred at its midpoint.
/// The fractions are de Leva (1996), rounded, and sum to 1.
const SEGMENTS: [(&str, &str, f32); 14] = [
    ("neck", "head", 0.081),
    ("pelvis", "neck", 0.497),
    ("shoulder.L", "elbow.L", 0.028),
    ("shoulder.R", "elbow.R", 0.028),
    ("elbow.L", "wrist.L", 0.016),
    ("elbow.R", "wrist.R", 0.016),
    ("wrist.L", "tip.L", 0.006),
    ("wrist.R", "tip.R", 0.006),
    ("hip.L", "knee.L", 0.100),
    ("hip.R", "knee.R", 0.100),
    ("knee.L", "ankle.L", 0.0465),
    ("knee.R", "ankle.R", 0.0465),
    ("ankle.L", "ball.L", 0.0145),
    ("ankle.R", "ball.R", 0.0145),
];

/// The joints a Crucible track must have; the pelvis is made from the hips.
const NEED: [&str; 16] = [
    "hip.L", "hip.R", "knee.L", "knee.R", "ankle.L", "ankle.R", "ball.L", "ball.R", "neck", "head", "shoulder.L",
    "shoulder.R", "elbow.L", "elbow.R", "wrist.L", "wrist.R",
];

fn root() -> PathBuf {
    super::repo("assets/draft")
}

fn r1(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

fn r4(v: f32) -> f64 {
    (v as f64 * 10000.0).round() / 10000.0
}

fn providers() -> Result<Value, String> {
    let path = root().join("providers.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn clean(s: &str) -> Result<String, String> {
    let n: String = s
        .chars()
        .map(|c| {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if n.is_empty() || n.len() > 64 {
        Err("name: 1 to 64 letters, digits, _ or -".into())
    } else {
        Ok(n)
    }
}

/// FNV-1a: the request key, so the same request finds the same draft
fn fnv(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn read_f32(path: &Path) -> Result<Vec<f32>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if b.len() % 4 != 0 {
        return Err(format!("{}: not little-endian f32 data", path.display()));
    }
    Ok(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

struct Skel {
    names: Vec<String>,
    parents: Vec<i64>,
    offsets: Vec<Vec3>,
}

fn load_skel(path: &Path) -> Result<Skel, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let names: Vec<String> =
        v["names"].as_array().ok_or("skeleton: names")?.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    let parents: Vec<i64> = v["parents"].as_array().ok_or("skeleton: parents")?.iter().filter_map(|x| x.as_i64()).collect();
    let offsets: Vec<Vec3> = v["offsets"]
        .as_array()
        .ok_or("skeleton: offsets")?
        .iter()
        .filter_map(|o| Some(Vec3::new(o.get(0)?.as_f64()? as f32, o.get(1)?.as_f64()? as f32, o.get(2)?.as_f64()? as f32)))
        .collect();
    if names.is_empty() || parents.len() != names.len() || offsets.len() != names.len() {
        return Err(format!("{}: names, parents and offsets differ in length", path.display()));
    }
    for (i, &p) in parents.iter().enumerate() {
        if p >= i as i64 {
            return Err(format!("{}: joint {i} comes before its parent", path.display()));
        }
    }
    Ok(Skel { names, parents, offsets })
}

/// World places of every joint on every frame, [frame][joint], from the root path and the local rotations (xyzw)
fn fk(sk: &Skel, root_p: &[f32], rot: &[f32], n: usize) -> Vec<Vec<Vec3>> {
    let j = sk.names.len();
    let mut out = vec![vec![Vec3::ZERO; j]; n];
    let mut wq = vec![Quat::IDENTITY; j];
    for f in 0..n {
        for k in 0..j {
            let b = (f * j + k) * 4;
            let q = Quat::from_xyzw(rot[b], rot[b + 1], rot[b + 2], rot[b + 3]).normalize();
            let p = sk.parents[k];
            if p < 0 {
                wq[k] = q;
                out[f][k] = Vec3::new(root_p[f * 3], root_p[f * 3 + 1], root_p[f * 3 + 2]);
            } else {
                let p = p as usize;
                wq[k] = wq[p] * q;
                out[f][k] = out[f][p] + wq[p] * sk.offsets[k];
            }
        }
    }
    out
}

/// The provider's program and model files, checked to exist (today only kind kimodo-cli)
fn provider_files(pv: &Value) -> Result<(String, String, String), String> {
    let s = |k: &str| {
        pv.get(k).and_then(|x| x.as_str()).map(str::to_string).ok_or_else(|| format!("providers.json: this provider needs \"{k}\""))
    };
    let kind = s("kind")?;
    if kind != "kimodo-cli" {
        return Err(format!("providers.json: kind \"{kind}\" is not one this engine can run (kimodo-cli)"));
    }
    let (exe, motion, text) = (s("exe")?, s("motion")?, s("text")?);
    for f in [&exe, &motion, &text] {
        if !Path::new(f).exists() {
            return Err(format!("{f}: not found (assets/draft/providers.json)"));
        }
    }
    Ok((exe, motion, text))
}

/// The provider's program with its DLL folder on PATH, its providers.json `env` (strings, e.g.
/// KIMODO_TEXT_LAYER_CHUNK for long prompts), and no console window popping up over the editor.
fn provider_cmd(pv: &Value, exe: &str) -> std::process::Command {
    let mut cmd = std::process::Command::new(exe);
    let dll = pv.get("dll_dir").and_then(|x| x.as_str()).map(|d| d.replace('/', "\\"));
    let path_env = match (dll, std::env::var("PATH")) {
        (Some(d), Ok(p)) => format!("{d};{p}"),
        (Some(d), Err(_)) => d,
        (None, Ok(p)) => p,
        (None, Err(_)) => String::new(),
    };
    cmd.env("PATH", path_env);
    if let Some(env) = pv.get("env").and_then(|x| x.as_object()) {
        for (k, v) in env {
            if let Some(s) = v.as_str() {
                cmd.env(k, s);
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd
}

/// Runs the provider program once in its job folder; returns the seconds it took
fn run_provider(pv: &Value, job: &Path, prompt: &str, frames: usize, steps: u64, seed: u64) -> Result<f32, String> {
    let (exe, motion, text) = provider_files(pv)?;
    std::fs::write(job.join("prompt.txt"), prompt).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(job.join("out"));
    let log = std::fs::File::create(job.join("provider.log")).map_err(|e| e.to_string())?;
    let timeout = pv.get("timeout_s").and_then(|x| x.as_u64()).unwrap_or(900);
    let args: Vec<String> = vec![
        motion,
        text,
        "prompt.txt".into(),
        frames.to_string(),
        steps.to_string(),
        seed.to_string(),
        "out".into(),
    ];
    let t0 = Instant::now();
    let mut cmd = provider_cmd(pv, &exe);
    cmd.args(&args).current_dir(job);
    let mut child = cmd
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .spawn()
        .map_err(|e| format!("{exe}: {e}"))?;
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(st) if st.success() => return Ok(t0.elapsed().as_secs_f32()),
            Some(st) => {
                // say why in the reply itself: the provider's last log line
                let last = std::fs::read_to_string(job.join("provider.log"))
                    .ok()
                    .and_then(|s| s.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_string))
                    .unwrap_or_default();
                return Err(format!("the provider failed ({st}): \"{last}\"; see {}", job.join("provider.log").display()));
            }
            None if t0.elapsed() > Duration::from_secs(timeout) => {
                let _ = child.kill();
                return Err(format!("the provider ran past {timeout} s and was stopped"));
            }
            None => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// What one request asks of which provider, with its cache key
struct Plan {
    prompt: String,
    all: Value,
    pname: String,
    pv: Value,
    fps: f32,
    frames: usize,
    steps: u64,
    seed: u64,
    model: String,
    key: String,
}

fn plan(p: &Value) -> Result<Plan, String> {
    let prompt = p
        .get("prompt")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or("prompt: the motion in plain words, one or two sentences")?
        .to_string();
    let all = providers()?;
    let pname = p
        .get("provider")
        .and_then(|x| x.as_str())
        .or_else(|| all.get("default").and_then(|x| x.as_str()))
        .ok_or("providers.json has no default provider")?
        .to_string();
    let pv = all
        .get("providers")
        .and_then(|x| x.get(&pname))
        .ok_or_else(|| format!("no provider {pname} in assets/draft/providers.json (anim.draft.providers)"))?
        .clone();
    let fps = pv.get("fps").and_then(|x| x.as_f64()).unwrap_or(30.0) as f32;
    let frames = match (p.get("frames").and_then(|x| x.as_u64()), p.get("seconds").and_then(|x| x.as_f64())) {
        (Some(f), _) => f as usize,
        (None, Some(s)) => (s * fps as f64).round() as usize,
        _ => (4.0 * fps).round() as usize,
    };
    let max = pv.get("max_frames").and_then(|x| x.as_u64()).unwrap_or(300) as usize;
    if !(8..=max).contains(&frames) {
        return Err(format!("frames: 8 to {max} ({:.1} s at {fps} fps)", max as f32 / fps));
    }
    let steps = p.get("steps").and_then(|x| x.as_u64()).unwrap_or(pv.get("steps").and_then(|x| x.as_u64()).unwrap_or(50));
    let seed = p.get("seed").and_then(|x| x.as_u64()).unwrap_or(42);
    let model = pv.get("model").and_then(|x| x.as_str()).unwrap_or("?").to_string();
    let key = fnv(&format!("{pname}|{model}|{prompt}|{frames}|{steps}|{seed}"));
    Ok(Plan { prompt, all, pname, pv, fps, frames, steps, seed, model, key })
}

/// The job's name: `name` if given, else made from the prompt's first words and the seed. A made name never takes
/// over a job that holds a different request (on disk or in the queue); it gets _2, _3 instead.
fn job_name(p: &Value, pl: &Plan) -> Result<String, String> {
    if let Some(n) = p.get("name").and_then(|x| x.as_str()) {
        return clean(n);
    }
    const SKIP: [&str; 12] = ["a", "an", "the", "person", "man", "woman", "with", "and", "of", "to", "his", "her"];
    let words: Vec<String> = pl
        .prompt
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.to_ascii_lowercase())
        .filter(|w| !w.is_empty() && !SKIP.contains(&w.as_str()))
        .take(4)
        .collect();
    let mut base = if words.is_empty() { "draft".to_string() } else { words.join("_") };
    base.truncate(48);
    let base = clean(&format!("{base}_s{}", pl.seed))?;
    for i in 1..1000 {
        let n = if i == 1 { base.clone() } else { format!("{base}_{i}") };
        let disk = std::fs::read_to_string(root().join("jobs").join(&n).join("request.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.get("key").and_then(|k| k.as_str()).map(str::to_string));
        let queued = JOBS
            .lock()
            .ok()
            .and_then(|j| j.iter().rev().find(|v| v["name"] == n.as_str()).map(|v| v["key"].as_str().unwrap_or("").to_string()));
        if disk.is_none_or(|k| k == pl.key) && queued.is_none_or(|k| k == pl.key) {
            return Ok(n);
        }
    }
    Err("name: no free name for this prompt; give one".into())
}

fn draft(p: &Value) -> Result<Value, String> {
    draft_with(p, None)
}

/// One draft, start to finish. `server` (the worker's) runs the provider as a server that stays loaded; without
/// it the provider runs once as a program.
fn draft_with(p: &Value, server: Option<&mut Option<Server>>) -> Result<Value, String> {
    let pl = plan(p)?;
    let name = job_name(p, &pl)?;
    let Plan { prompt, all, pname, pv, fps, frames, steps, seed, model, key } = pl;
    let job = root().join("jobs").join(&name);
    std::fs::create_dir_all(&job).map_err(|e| format!("{}: {e}", job.display()))?;
    let out = job.join("out");
    let redo = p.get("redo").and_then(|x| x.as_bool()).unwrap_or(false);
    let same = std::fs::read_to_string(job.join("request.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("key").and_then(|k| k.as_str()).map(|k| k == key))
        .unwrap_or(false);
    let cached = !redo && same && out.join("local_rotations_xyzw.f32").exists();
    let took = if cached {
        0.0
    } else {
        let t = match server {
            Some(slot) => run_server(&pv, slot, &job, &prompt, frames, steps, seed)?,
            None => run_provider(&pv, &job, &prompt, frames, steps, seed)?,
        };
        let req = json!({"key": key, "provider": pname, "model": model, "prompt": prompt, "frames": frames, "steps": steps,
            "seed": seed, "seconds_taken": r1(t)});
        std::fs::write(job.join("request.json"), serde_json::to_string_pretty(&req).unwrap_or_default() + "\n")
            .map_err(|e| e.to_string())?;
        t
    };

    set_job(&name, |v| {
        v["state"] = json!("judging");
        v["judging_ms"] = json!(now_ms());
    });

    // read the draft back on the provider's own skeleton
    let sk_path = if out.join("skeleton.json").exists() {
        out.join("skeleton.json")
    } else {
        super::repo(pv.get("skeleton").and_then(|x| x.as_str()).ok_or("the provider left no skeleton.json and providers.json names none")?)
    };
    let sk = load_skel(&sk_path)?;
    let root_p = read_f32(&out.join("root_positions.f32"))?;
    let rot = read_f32(&out.join("local_rotations_xyzw.f32"))?;
    let n = root_p.len() / 3;
    if n < 2 || root_p.len() != n * 3 || rot.len() != n * sk.names.len() * 4 {
        return Err(format!("{}: the motion files do not match {} joints", out.display(), sk.names.len()));
    }
    let world = fk(&sk, &root_p, &rot, n);
    let map = pv.get("joint_map").and_then(|x| x.as_object()).ok_or("providers.json: joint_map {track joint: provider joint}")?;
    let mut tj: BTreeMap<String, Vec<Vec3>> = BTreeMap::new();
    for (tname, src) in map {
        let src = src.as_str().ok_or("joint_map: the values are the provider's joint names")?;
        let i = sk.names.iter().position(|x| x == src).ok_or_else(|| format!("joint_map: {src} is not in the provider's skeleton"))?;
        tj.insert(tname.clone(), world.iter().map(|f| f[i]).collect());
    }
    for k in NEED {
        if !tj.contains_key(k) {
            return Err(format!("joint_map: a track needs {k}"));
        }
    }
    let pelvis: Vec<Vec3> = (0..n).map(|f| (tj["hip.L"][f] + tj["hip.R"][f]) * 0.5).collect();
    tj.insert("pelvis".into(), pelvis);

    // the track's space: facing +Z at frame 0, pelvis over the origin, soles on the floor (the ball joint sits a
    // little above its sole; the lowest it reaches, at most 3 cm, is taken as that height, so a draft that never
    // comes down stays up)
    let d = tj["hip.L"][0] - tj["hip.R"][0];
    let yaw = (-d.z).atan2(d.x);
    let turn = Quat::from_rotation_y(-yaw);
    let p0 = turn * tj["pelvis"][0];
    let lowest_ball = (0..n).map(|f| tj["ball.L"][f].y.min(tj["ball.R"][f].y)).fold(f32::INFINITY, f32::min);
    let sole = lowest_ball.clamp(0.0, 0.03);
    for v in tj.values_mut() {
        for x in v.iter_mut() {
            let r = turn * *x;
            *x = Vec3::new(r.x - p0.x, r.y - sole, r.z - p0.z);
        }
    }

    // column (a): what the draft does on its own body
    let speed = |v: &[Vec3], f: usize| -> f32 {
        let (a, b) = (f.saturating_sub(1), (f + 1).min(n - 1));
        (v[b] - v[a]).length() * fps / (b - a).max(1) as f32
    };
    let mut plants = Map::new();
    let mut slides: Vec<Value> = vec![];
    let mut notes: Vec<Value> = vec![];
    let mut lies: Vec<String> = vec![];
    let mut worst_slide = (0.0f32, String::new(), 0usize);
    let mut grounded = vec![false; n];
    for side in ["L", "R"] {
        let ball = &tj[&format!("ball.{side}")];
        let ankle = &tj[&format!("ankle.{side}")];
        let ankle_floor = ankle.iter().map(|x| x.y).fold(f32::INFINITY, f32::min).min(0.15);
        for f in 0..n {
            if ball[f].y < 0.05 || ankle[f].y < ankle_floor + 0.05 {
                grounded[f] = true;
            }
        }
        // 1 flat, 2 on the ball (heel up), 3 on the heel (ball up); the thresholds are bvh_to_track's
        let label: Vec<usize> = (0..n)
            .map(|f| {
                let b = ball[f].y < 0.035 && speed(ball.as_slice(), f) < 0.20;
                let h = ankle[f].y < ankle_floor + 0.035 && speed(ankle.as_slice(), f) < 0.20;
                if b && h {
                    1
                } else if b {
                    2
                } else if h && ball[f].y > 0.05 {
                    3
                } else {
                    0
                }
            })
            .collect();
        let mut spans = vec![];
        let mut f = 0;
        while f < n {
            if label[f] == 0 {
                f += 1;
                continue;
            }
            let (l, from) = (label[f], f);
            while f < n && label[f] == l {
                f += 1;
            }
            let to = f - 1;
            if to + 1 - from < 4 {
                continue;
            }
            let part = ["", "flat", "ball", "heel"][l];
            let pt = if l == 3 { ankle } else { ball };
            let flat = |k: usize| Vec3::new(pt[k + 1].x - pt[k].x, 0.0, pt[k + 1].z - pt[k].z).length();
            let path: f32 = (from..to).map(flat).sum();
            let fast = (from..to).map(|k| flat(k) * fps).fold(0.0f32, f32::max);
            spans.push(json!({"from": from, "to": to, "part": part}));
            slides.push(json!({"foot": format!("foot.{side}"), "from": from, "to": to, "part": part,
                "slide_mm": r1(path * 1000.0), "max_cm_s": r1(fast * 100.0)}));
            if path * 1000.0 > worst_slide.0 {
                worst_slide = (path * 1000.0, format!("foot.{side}, frames {from}-{to}"), from);
            }
        }
        plants.insert(format!("foot.{side}"), Value::Array(spans));
    }
    if worst_slide.0 > 5.0 {
        lies.push(format!("foot slide: a planted foot slides {:.0} mm ({})", worst_slide.0, worst_slide.1));
        notes.push(json!({"frame": worst_slide.2, "text": format!("draft: planted foot slides {:.0} mm", worst_slide.0)}));
    }

    // the centre of mass from the segments, smoothed over 5 frames, and its acceleration
    let com: Vec<Vec3> = (0..n)
        .map(|f| {
            let (mut c, mut w) = (Vec3::ZERO, 0.0f32);
            for (a, b, m) in SEGMENTS {
                if let (Some(pa), Some(pb)) = (tj.get(a), tj.get(b)) {
                    c += (pa[f] + pb[f]) * 0.5 * m;
                    w += m;
                }
            }
            c / w.max(1e-6)
        })
        .collect();
    let sm: Vec<Vec3> = (0..n)
        .map(|f| {
            let (lo, hi) = (f.saturating_sub(2), (f + 2).min(n - 1));
            (lo..=hi).map(|k| com[k]).sum::<Vec3>() / (hi - lo + 1) as f32
        })
        .collect();
    let acc: Vec<Vec3> = (0..n)
        .map(|f| if f == 0 || f + 1 >= n { Vec3::ZERO } else { (sm[f + 1] - sm[f] * 2.0 + sm[f - 1]) * fps * fps })
        .collect();

    // flights: no foot near the floor. A body in the air falls at g and cannot change its horizontal speed.
    let mut flights: Vec<Value> = vec![];
    let mut air_frames = 0usize;
    let mut f = 0;
    while f < n {
        if grounded[f] {
            f += 1;
            continue;
        }
        let from = f;
        while f < n && !grounded[f] {
            f += 1;
        }
        let to = f - 1;
        air_frames += to + 1 - from;
        let secs = (to + 1 - from) as f32 / fps;
        let inner: Vec<usize> = (from + 1..to).filter(|&k| k >= 2 && k + 2 < n).collect();
        let (ay, ah) = if inner.len() >= 3 {
            let m = inner.len() as f32;
            (
                inner.iter().map(|&k| acc[k].y).sum::<f32>() / m,
                inner.iter().map(|&k| Vec3::new(acc[k].x, 0.0, acc[k].z).length()).sum::<f32>() / m,
            )
        } else {
            (f32::NAN, f32::NAN)
        };
        let fall = if ay.is_finite() { json!(r1(-ay)) } else { Value::Null };
        let side = if ah.is_finite() { json!(r1(ah)) } else { Value::Null };
        flights.push(json!({"from": from, "to": to, "seconds": r1(secs), "fall_m_s2": fall, "sideways_m_s2": side}));
        if secs > 0.8 {
            lies.push(format!("hangs in the air: no foot down for {secs:.1} s (frames {from}-{to}); even a 1 m jump is down in 0.9 s"));
            notes.push(json!({"frame": from, "text": format!("draft: no foot down for {secs:.1} s")}));
        }
        if ay.is_finite() && ay > -0.6 * G {
            lies.push(format!("floaty: in the air (frames {from}-{to}) the body falls at {:.1} m/s2; gravity is 9.8", -ay));
        }
        if ah.is_finite() && ah > 1.0 {
            lies.push(format!(
                "unpaid momentum: with no foot down (frames {from}-{to}) the centre of mass changes its horizontal speed at {ah:.1} m/s2; nothing is there to push it"
            ));
        }
    }

    // on the ground: the grip the feet would need for the centre of mass to speed up or turn as drawn
    let (mut grip_bad, mut grip_worst, mut grip_at) = (0usize, 0.0f32, 0usize);
    for f in 2..n.saturating_sub(2) {
        if !grounded[f] {
            continue;
        }
        let mu = Vec3::new(acc[f].x, 0.0, acc[f].z).length() / (G + acc[f].y).max(0.5);
        if mu > 0.8 {
            grip_bad += 1;
        }
        if mu > grip_worst {
            grip_worst = mu;
            grip_at = f;
        }
    }
    if grip_bad > 0 {
        lies.push(format!(
            "unpaid momentum: on {grip_bad} frames the feet would need more grip than a shoe on stone has (worst {grip_worst:.2} at frame {grip_at}; a shoe gives about 0.8)"
        ));
        notes.push(json!({"frame": grip_at, "text": format!("draft: the feet would need grip {grip_worst:.2}")}));
    }
    let mut fastest = (0.0f32, String::new(), 0usize);
    for (k, v) in &tj {
        for f in 1..n {
            let s = (v[f] - v[f - 1]).length() * fps;
            if s > fastest.0 {
                fastest = (s, k.clone(), f);
            }
        }
    }
    if fastest.0 > 12.0 {
        lies.push(format!("teleport: {} moves at {:.1} m/s on frame {}", fastest.1, fastest.0, fastest.2));
    }

    // the track
    let mut joints = Map::new();
    for (k, v) in &tj {
        joints.insert(k.clone(), Value::Array(v.iter().map(|q| json!([r4(q.x), r4(q.y), r4(q.z)])).collect()));
    }
    let leg = tj["pelvis"][0].y;
    let height = tj["head"][0].y + 0.11;
    let rel = format!("assets/draft/tracks/{name}.track.json");
    let track = json!({
        "format": "wp-track-1", "name": format!("draft_{name}"), "discipline": "draft", "about": prompt,
        "fps": fps, "frames": n, "performer": {"height": r4(height), "leg": r4(leg)},
        "source": {"kind": "draft", "provider": pname, "model": model, "prompt": prompt, "seed": seed, "steps": steps,
            "request": key, "file": format!("assets/draft/jobs/{name}"),
            "note": format!("drafted by {pname}; ball joints lifted {:.0} mm to the sole; plants estimated from foot height and speed", sole * 1000.0),
            "licence": pv.get("licence").cloned().unwrap_or(Value::Null)},
        "joints": joints, "plants": plants, "notes": notes,
    });
    let tdir = root().join("tracks");
    std::fs::create_dir_all(&tdir).map_err(|e| format!("{}: {e}", tdir.display()))?;
    std::fs::write(super::repo(&rel), serde_json::to_string(&track).unwrap_or_default() + "\n").map_err(|e| format!("{rel}: {e}"))?;

    let honours: Vec<String> =
        pv.get("honours").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let known = [
        "name", "prompt", "seconds", "frames", "seed", "steps", "provider", "rig", "redo", "sheet", "save", "gif", "takes", "wait", "film_later",
    ];
    let ignored: Vec<String> = p
        .as_object()
        .map(|o| o.keys().filter(|k| !known.contains(&k.as_str()) && !honours.contains(k)).cloned().collect())
        .unwrap_or_default();
    let mut res = json!({
        "draft": name, "track": rel, "provider": pname, "model": model, "cached": cached, "seconds_taken": r1(took),
        "frames": n, "fps": fps, "seed": seed, "steps": steps,
        "ignored": ignored,
        "raw_draft": {"plants": slides, "airborne_frames": air_frames, "flights": flights,
            "grip": {"frames_over_0_8": grip_bad, "worst": r1(grip_worst * 10.0) / 10.0, "frame": grip_at},
            "fastest": {"joint": fastest.1, "m_s": r1(fastest.0), "frame": fastest.2}, "sole_lift_mm": r1(sole * 1000.0)},
        "lies": lies,
    });
    if !res["ignored"].as_array().map(|a| a.is_empty()).unwrap_or(true) {
        res["note"] = json!("the provider cannot take the ignored fields: GOAL must hold them after the draft (key poses, a path)");
    }
    // the rig our laws judge it on: `rig`, else providers.json `default_rig` (kata3_m); `rig: false` skips it
    let rig: Option<String> = match p.get("rig") {
        Some(Value::Bool(false)) => None,
        Some(Value::String(s)) => Some(s.clone()),
        _ => all.get("default_rig").and_then(|x| x.as_str()).map(str::to_string),
    };
    if let Some(rig) = rig {
        let mut q = json!({"track": rel, "rig": rig});
        for k in ["sheet", "save", "gif"] {
            if let Some(v) = p.get(k) {
                q[k] = v.clone();
            }
        }
        let c = super::crucible::call("crucible.run", &q)?;
        let mut keep = Map::new();
        for k in ["rig", "raw", "locked", "caught", "uncovered", "gaps", "likeness", "harvest", "sheet"] {
            if let Some(v) = c.get(k) {
                keep.insert(k.to_string(), v.clone());
            }
        }
        res["crucible"] = Value::Object(keep);
    } else {
        res["next"] = json!(format!("anim.crucible.run {{\"track\": \"{rel}\", \"rig\": \"kata3_m\"}}"));
    }
    Ok(res)
}

// ---------------------------------------------------------------------------------------------------------------
// The desk: drafts as background jobs in the running engine, and the Kimodo server that keeps its models loaded.

static WINDOWED: AtomicBool = AtomicBool::new(false);
static SERVER_ON: AtomicBool = AtomicBool::new(false);
/// This session's jobs, oldest first (the last 40)
static JOBS: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static SERVER_SAYS: Mutex<String> = Mutex::new(String::new());
static QUEUE: OnceLock<Mutex<mpsc::Sender<Value>>> = OnceLock::new();

/// Called once by the running engine (draft_ui.rs): from then on anim.draft queues a job and returns at once
/// (unless `wait: true`), and Kimodo runs as a server that keeps its models loaded between drafts.
pub fn windowed() {
    WINDOWED.store(true, Ordering::Relaxed);
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// providers.json `default_rig` (kata3_m)
pub fn default_rig() -> Option<String> {
    providers().ok()?.get("default_rig")?.as_str().map(str::to_string)
}

fn server_says(s: &str) {
    if let Ok(mut g) = SERVER_SAYS.lock() {
        *g = s.to_string();
    }
}

fn set_job(name: &str, f: impl FnOnce(&mut Value)) {
    if let Ok(mut j) = JOBS.lock() {
        if let Some(v) = j.iter_mut().rev().find(|v| v["name"] == name) {
            f(v);
        }
    }
}

/// What the panel shows every frame: the jobs without their full replies, and what the server is doing
pub fn desk() -> Value {
    let jobs: Vec<Value> = JOBS
        .lock()
        .map(|j| {
            j.iter()
                .map(|v| match v.as_object() {
                    Some(o) => Value::Object(o.iter().filter(|(k, _)| k.as_str() != "result").map(|(k, x)| (k.clone(), x.clone())).collect()),
                    None => v.clone(),
                })
                .collect()
        })
        .unwrap_or_default();
    let says = SERVER_SAYS.lock().map(|s| s.clone()).unwrap_or_default();
    let on = SERVER_ON.load(Ordering::Relaxed);
    json!({"jobs": jobs, "server_on": on,
        "server": if says.is_empty() { "Kimodo: off (the first draft starts it)".to_string() } else { says }})
}

fn queue() -> Result<mpsc::Sender<Value>, String> {
    let q = QUEUE.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Value>();
        let _ = std::thread::Builder::new().name("anim-draft".into()).spawn(move || worker(rx));
        Mutex::new(tx)
    });
    q.lock().map(|t| t.clone()).map_err(|_| "the draft queue is broken".to_string())
}

/// One worker runs the jobs in order (one model run at a time is all this PC should do). It owns the Kimodo server
/// and stops it after `server_idle_s` (default 600) with nothing to do, which frees its memory (about 9 GB).
fn worker(rx: mpsc::Receiver<Value>) {
    let mut server: Option<Server> = None;
    loop {
        let idle = providers().ok().and_then(|a| a.get("server_idle_s").and_then(|x| x.as_u64())).unwrap_or(600).max(30);
        match rx.recv_timeout(Duration::from_secs(idle)) {
            Ok(p) if p.get("stop_server").is_some() => {
                if let Some(s) = server.take() {
                    s.stop();
                }
                server_says("Kimodo: off (stopped; the next draft starts it again)");
            }
            Ok(p) if p.get("film").is_some() => film(&p),
            Ok(p) => {
                let name = p["name"].as_str().unwrap_or_default().to_string();
                set_job(&name, |v| {
                    v["state"] = json!("drafting");
                    v["started_ms"] = json!(now_ms());
                });
                let use_server = plan(&p).map(|pl| pl.pv.get("server").and_then(|x| x.as_bool()).unwrap_or(false)).unwrap_or(false);
                let r = if use_server { draft_with(&p, Some(&mut server)) } else { draft_with(&p, None) };
                match r {
                    Ok(res) => {
                        let archived = archive(&name, &res);
                        let sum = summary(&res);
                        let later = p.get("film_later").and_then(|x| x.as_bool()) == Some(true);
                        let film_job = match (res["crucible"]["rig"].as_str(), res["track"].as_str()) {
                            (Some(rig), Some(track)) if later => Some(json!({"film": name, "rig": rig, "track": track})),
                            _ => None,
                        };
                        set_job(&name, |v| {
                            v["state"] = json!("done");
                            v["done_ms"] = json!(now_ms());
                            v["summary"] = sum;
                            v["result"] = res;
                            if let Some(a) = archived {
                                v["archived"] = json!(a);
                            }
                            if film_job.is_some() {
                                v["film"] = json!("waiting");
                            }
                        });
                        // the film goes to the back of the queue: drafts already waiting come first
                        if let (Some(f), Ok(tx)) = (film_job, queue()) {
                            let _ = tx.send(f);
                        }
                    }
                    Err(e) => set_job(&name, |v| {
                        v["state"] = json!("failed");
                        v["done_ms"] = json!(now_ms());
                        v["error"] = json!(e);
                    }),
                }
                if server.is_some() {
                    server_says("Kimodo: ready (models in memory)");
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Some(s) = server.take() {
                    s.stop();
                    server_says(&format!("Kimodo: off (stopped after {idle} s idle, memory freed)"));
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
}

/// Films a finished job after the fact: the Crucible again with `gif` (the bakes take under a second, the film about
/// 9 s), then the GIF joins the job's archive copy
fn film(p: &Value) {
    let name = p["film"].as_str().unwrap_or_default().to_string();
    let rig = p["rig"].as_str().unwrap_or_default().to_string();
    set_job(&name, |v| v["film"] = json!("rendering"));
    // the Crucible makes its GIF together with its sheet
    let r = super::crucible::call("crucible.run", &json!({"track": p["track"], "rig": rig, "sheet": true, "gif": true}));
    let gif = super::repo(&format!("scripts/out/anim/crucible_draft_{name}.{rig}/crucible_draft_{name}.gif"));
    let state = match r {
        Ok(_) if gif.exists() => {
            let arch = JOBS.lock().ok().and_then(|j| j.iter().rev().find(|v| v["name"] == name.as_str()).and_then(|v| v["archived"].as_str().map(str::to_string)));
            if let Some(a) = arch {
                let _ = std::fs::copy(&gif, Path::new(&a).join(format!("{name}_{rig}.gif")));
            }
            "done".to_string()
        }
        Ok(_) => "failed: no GIF was written".to_string(),
        Err(e) => format!("failed: {e}"),
    };
    let path = absolute(&gif).to_string_lossy().replace('\\', "/");
    set_job(&name, |v| {
        v["film"] = json!(state);
        if state == "done" {
            v["film_path"] = json!(path);
        }
    });
}

/// Kimodo's `--server` mode: the models load once; each request is one tab-separated line on its stdin
/// (TRANSITION STEPS SEED OUT_DIR FRAMES PROMPT.txt) and one line comes back ("OK frames joints" or "ERR why").
/// Closing its stdin ends it, so it also ends when the engine does.
struct Server {
    key: String,
    child: std::process::Child,
    stdin: std::process::ChildStdin,
    lines: mpsc::Receiver<String>,
}

impl Server {
    fn start(pv: &Value, exe: &str, motion: &str, text: &str, key: String) -> Result<Server, String> {
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(root().join("server.log"))
            .map_err(|e| format!("assets/draft/server.log: {e}"))?;
        let mut cmd = provider_cmd(pv, exe);
        cmd.args(["--server", motion, text])
            .current_dir(root())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(log);
        let mut child = cmd.spawn().map_err(|e| format!("{exe}: {e}"))?;
        let stdin = child.stdin.take().ok_or("the Kimodo server has no stdin")?;
        let stdout = child.stdout.take().ok_or("the Kimodo server has no stdout")?;
        let (tx, lines) = mpsc::channel();
        let _ = std::thread::Builder::new().name("kimodo-server".into()).spawn(move || {
            for l in BufReader::new(stdout).lines() {
                let Ok(l) = l else { break };
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        SERVER_ON.store(true, Ordering::Relaxed);
        Ok(Server { key, child, stdin, lines })
    }

    /// Closing stdin ends its loop; if it has not left within 5 s it is killed
    fn stop(self) {
        let Server { mut child, stdin, .. } = self;
        drop(stdin);
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(5) {
            if let Ok(Some(_)) = child.try_wait() {
                SERVER_ON.store(false, Ordering::Relaxed);
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = child.kill();
        let _ = child.wait();
        SERVER_ON.store(false, Ordering::Relaxed);
    }
}

fn absolute(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf())
    }
}

/// Runs one draft on the worker's Kimodo server, starting it if needed (and once more if it has died); returns
/// the seconds it took. The first draft after a start also waits for the models to load.
fn run_server(pv: &Value, slot: &mut Option<Server>, job: &Path, prompt: &str, frames: usize, steps: u64, seed: u64) -> Result<f32, String> {
    let (exe, motion, text) = provider_files(pv)?;
    let key = format!("{exe}|{motion}|{text}|{}", pv.get("env").map(|e| e.to_string()).unwrap_or_default());
    if slot.as_ref().is_some_and(|s| s.key != key) {
        if let Some(s) = slot.take() {
            s.stop();
        }
    }
    std::fs::write(job.join("prompt.txt"), prompt).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(job.join("out"));
    // the first field is the transition between prompt segments; one segment never uses it, but the server wants 1..60
    let line = format!(
        "1\t{steps}\t{seed}\t{}\t{frames}\t{}\n",
        absolute(&job.join("out")).display(),
        absolute(&job.join("prompt.txt")).display()
    );
    let mut log = std::fs::File::create(job.join("provider.log")).map_err(|e| e.to_string())?;
    let _ = writeln!(log, "served by the Kimodo server (models loaded once; its own log is assets/draft/server.log)");
    let _ = writeln!(log, "request: {}", line.trim_end());
    let timeout = Duration::from_secs(pv.get("timeout_s").and_then(|x| x.as_u64()).unwrap_or(900));
    let t0 = Instant::now();
    for attempt in 0..2 {
        let fresh = slot.is_none();
        if fresh {
            *slot = Some(Server::start(pv, &exe, &motion, &text, key.clone())?);
        }
        let got: Option<Result<String, String>> = {
            let sv = slot.as_mut().ok_or("no Kimodo server")?;
            if sv.stdin.write_all(line.as_bytes()).and_then(|_| sv.stdin.flush()).is_err() {
                None
            } else {
                server_says(if fresh { "Kimodo: loading its models, then drafting (only the first draft waits for this)" } else { "Kimodo: drafting" });
                let mut got = Err("GONE".to_string());
                loop {
                    match sv.lines.recv_timeout(timeout.saturating_sub(t0.elapsed())) {
                        Ok(l) if l.starts_with("OK") => {
                            got = Ok(l);
                            break;
                        }
                        Ok(l) if l.starts_with("ERR") => {
                            got = Err(l);
                            break;
                        }
                        Ok(l) => {
                            let _ = writeln!(log, "{l}");
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            got = Err("TIMEOUT".into());
                            break;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                Some(got)
            }
        };
        match got {
            Some(Ok(l)) => {
                let _ = writeln!(log, "{l}");
                return Ok(t0.elapsed().as_secs_f32());
            }
            Some(Err(l)) if l.starts_with("ERR") => {
                let _ = writeln!(log, "{l}");
                return Err(format!("the provider failed: \"{}\"; see {}", l.trim_start_matches("ERR").trim(), job.join("provider.log").display()));
            }
            Some(Err(l)) => {
                if let Some(s) = slot.take() {
                    s.stop();
                }
                server_says("Kimodo: off");
                return Err(if l == "TIMEOUT" {
                    format!("the provider ran past {} s and was stopped", timeout.as_secs())
                } else {
                    "the Kimodo server stopped mid-draft; see assets/draft/server.log".to_string()
                });
            }
            None => {
                // it died since the last draft: start it again, once
                if let Some(s) = slot.take() {
                    s.stop();
                }
                if attempt == 1 {
                    return Err("the Kimodo server will not take requests; see assets/draft/server.log".into());
                }
            }
        }
    }
    Err("the Kimodo server will not take requests; see assets/draft/server.log".into())
}

/// Queues one job per take (seeds seed, seed+1, ...) and returns their names at once
fn enqueue(p: &Value) -> Result<Value, String> {
    let takes = p.get("takes").and_then(|x| x.as_u64()).unwrap_or(1).clamp(1, 8);
    let seed0 = p.get("seed").and_then(|x| x.as_u64()).unwrap_or(42);
    let tx = queue()?;
    let mut names = vec![];
    for t in 0..takes {
        let mut q = p.clone();
        q["seed"] = json!(seed0 + t);
        if takes > 1 {
            if let Some(n) = p.get("name").and_then(|x| x.as_str()) {
                q["name"] = json!(format!("{n}_s{}", seed0 + t));
            }
        }
        let pl = plan(&q)?;
        let name = job_name(&q, &pl)?;
        q["name"] = json!(name);
        // the desk keeps what the panel shows and plays at once: the sheet and the clip. The film (the GIF, about 9 s
        // on its own) is made after the drafts waiting behind this one, unless `gif` says otherwise
        for k in ["save", "sheet"] {
            if q.get(k).is_none() {
                q[k] = json!(true);
            }
        }
        if q.get("gif").is_none() {
            q["gif"] = json!(false);
            q["film_later"] = json!(true);
        }
        if let Ok(mut j) = JOBS.lock() {
            j.retain(|v| v["name"] != name.as_str());
            j.push(json!({"name": name, "key": pl.key, "prompt": pl.prompt, "seed": pl.seed,
                "seconds": r1(pl.frames as f32 / pl.fps), "state": "queued", "queued_ms": now_ms()}));
            let extra = j.len().saturating_sub(40);
            j.drain(..extra);
        }
        tx.send(q).map_err(|_| "the draft worker has stopped".to_string())?;
        names.push(name);
    }
    Ok(json!({"queued": names, "status": "anim.draft.status {\"name\": \"<one of queued>\"}"}))
}

/// The panel's line for a finished job
fn summary(res: &Value) -> Value {
    let c = &res["crucible"];
    let lk = &c["locked"];
    let caught: Vec<Value> = c["caught"].as_array().map(|a| a.iter().map(|x| x["name"].clone()).collect()).unwrap_or_default();
    json!({"rig": c["rig"], "score": lk["score"], "raw_score": c["raw"]["score"], "pass": lk["pass"], "fails": lk["fails"],
        "lies": res["lies"], "caught": caught, "frames": res["frames"], "seconds_taken": res["seconds_taken"], "cached": res["cached"]})
}

/// Today's date (UTC), for archive folders
fn utc_day() -> String {
    let days = (SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) / 86_400) as i64;
    // civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

fn report(name: &str, res: &Value) -> String {
    let c = &res["crucible"];
    let lk = &c["locked"];
    let prompt = std::fs::read_to_string(root().join("jobs").join(name).join("prompt.txt")).unwrap_or_default();
    let mut s = format!(
        "{name}  (engine draft, {})\n\nprovider {}  model {}\nframes {}  steps {}  seed {}  took {} s{}\n\n\
         PROMPT (exactly as sent; also in the _prompt.txt file):\n{prompt}\n\n",
        utc_day(),
        res["provider"].as_str().unwrap_or("?"),
        res["model"].as_str().unwrap_or("?"),
        res["frames"],
        res["steps"],
        res["seed"],
        res["seconds_taken"],
        if res["cached"].as_bool() == Some(true) { " (cached)" } else { "" }
    );
    s += &format!(
        "rig {}: raw pass {}, locked pass {} ({})\n",
        c["rig"].as_str().unwrap_or("-"),
        c["raw"]["score"],
        lk["score"],
        if lk["pass"].as_bool() == Some(true) { "PASS" } else { "FAIL" }
    );
    for f in lk["fails"].as_array().into_iter().flatten() {
        s += &format!("  fails: {}\n", f.as_str().unwrap_or(""));
    }
    s += "\nWHERE THE DRAFT LIED (measured on the provider's own skeleton):\n";
    let lies = res["lies"].as_array().cloned().unwrap_or_default();
    if lies.is_empty() {
        s += "  (none found)\n";
    }
    for l in lies {
        s += &format!("  {}\n", l.as_str().unwrap_or(""));
    }
    s += "\nWHAT OUR LAWS CAUGHT:\n";
    for x in c["caught"].as_array().into_iter().flatten() {
        s += &format!("  lesson {} {}\n", x["lesson"], x["name"].as_str().unwrap_or(""));
    }
    for g in c["gaps"].as_array().into_iter().flatten() {
        s += &format!("  gap: {} frames {}: {}\n", g["segment"].as_str().unwrap_or(""), g["frames"], g["why"].as_str().unwrap_or(""));
    }
    s
}

/// Copies a finished job to providers.json `archive` (E:/Animation Tests), in "<day> engine drafts/<name>/": the
/// prompt, the request, the provider's log, the raw motion, the track, the Crucible sheet and film, the reply and a
/// REPORT.txt. Returns the folder.
fn archive(name: &str, res: &Value) -> Option<String> {
    let dest = providers().ok()?.get("archive")?.as_str()?.to_string();
    let d = PathBuf::from(dest).join(format!("{} engine drafts", utc_day())).join(name);
    std::fs::create_dir_all(&d).ok()?;
    let job = root().join("jobs").join(name);
    let cp = |src: PathBuf, to: String| {
        let _ = std::fs::copy(&src, d.join(to));
    };
    for f in ["prompt.txt", "request.json", "provider.log"] {
        cp(job.join(f), format!("{name}_{f}"));
    }
    let raw = d.join(format!("{name}_kimodo_out"));
    if std::fs::create_dir_all(&raw).is_ok() {
        for e in std::fs::read_dir(job.join("out")).into_iter().flatten().flatten() {
            let _ = std::fs::copy(e.path(), raw.join(e.file_name()));
        }
    }
    cp(root().join("tracks").join(format!("{name}.track.json")), format!("{name}_track.json"));
    if let Some(rig) = res["crucible"]["rig"].as_str() {
        let c = super::repo(&format!("scripts/out/anim/crucible_draft_{name}.{rig}"));
        cp(c.join("sheet.png"), format!("{name}_sheet_{rig}.png"));
        cp(c.join(format!("crucible_draft_{name}.gif")), format!("{name}_{rig}.gif"));
    }
    let _ = std::fs::write(d.join(format!("{name}_reply.json")), serde_json::to_string_pretty(res).unwrap_or_default());
    let _ = std::fs::write(d.join(format!("{name}_REPORT.txt")), report(name, res));
    Some(d.to_string_lossy().replace('\\', "/"))
}

/// Headless: the takes run here, now, one after another
fn draft_now(p: &Value) -> Result<Value, String> {
    let takes = p.get("takes").and_then(|x| x.as_u64()).unwrap_or(1).clamp(1, 8);
    if takes == 1 {
        return draft(p);
    }
    let seed0 = p.get("seed").and_then(|x| x.as_u64()).unwrap_or(42);
    let mut out = vec![];
    for t in 0..takes {
        let mut q = p.clone();
        q["seed"] = json!(seed0 + t);
        if let Some(n) = p.get("name").and_then(|x| x.as_str()) {
            q["name"] = json!(format!("{n}_s{}", seed0 + t));
        }
        out.push(draft(&q).unwrap_or_else(|e| json!({"seed": seed0 + t, "error": e})));
    }
    Ok(json!({"takes": out}))
}

/// The running engine was asked to wait: the jobs still run on the worker and its server; this call holds until
/// they are done (the window stops drawing meanwhile, so the panel never waits)
fn wait_for(q: Value) -> Result<Value, String> {
    let names: Vec<String> = q["queued"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let t0 = Instant::now();
    loop {
        let jobs = JOBS.lock().map(|j| j.clone()).unwrap_or_default();
        let mine: Vec<Value> = names.iter().filter_map(|n| jobs.iter().rev().find(|v| v["name"] == n.as_str()).cloned()).collect();
        if mine.len() == names.len() && mine.iter().all(|v| matches!(v["state"].as_str(), Some("done") | Some("failed"))) {
            let mut out: Vec<Value> = mine
                .into_iter()
                .map(|v| if v["state"] == "done" { v["result"].clone() } else { json!({"draft": v["name"], "error": v["error"]}) })
                .collect();
            if out.len() == 1 {
                let one = out.remove(0);
                return match one.get("error").and_then(|e| e.as_str()) {
                    Some(e) => Err(e.to_string()),
                    None => Ok(one),
                };
            }
            return Ok(json!({"takes": out}));
        }
        if t0.elapsed() > Duration::from_secs(3600) {
            return Err(format!("still drafting after an hour: anim.draft.status {{\"name\": \"{}\"}}", names.first().cloned().unwrap_or_default()));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

pub fn call(m: &str, p: &Value) -> Result<Value, String> {
    match m {
        "draft" => {
            if !WINDOWED.load(Ordering::Relaxed) {
                return draft_now(p);
            }
            let q = enqueue(p)?;
            if p.get("wait").and_then(|x| x.as_bool()).unwrap_or(false) {
                wait_for(q)
            } else {
                Ok(q)
            }
        }
        "draft.status" => match p.get("name").and_then(|x| x.as_str()) {
            Some(n) => JOBS
                .lock()
                .map_err(|_| "the job list is broken".to_string())?
                .iter()
                .rev()
                .find(|v| v["name"] == n)
                .cloned()
                .ok_or_else(|| format!("no draft job {n} this session (anim.draft.status lists them)")),
            None => Ok(desk()),
        },
        "draft.server" => {
            if p.get("stop").and_then(|x| x.as_bool()) == Some(true) {
                queue()?.send(json!({"stop_server": true})).map_err(|_| "the draft worker has stopped".to_string())?;
            }
            let d = desk();
            Ok(json!({"server": d["server"], "on": d["server_on"]}))
        }
        "draft.providers" => providers(),
        "draft.list" => {
            let mut out = vec![];
            if let Ok(rd) = std::fs::read_dir(root().join("jobs")) {
                for e in rd.flatten() {
                    let req = std::fs::read_to_string(e.path().join("request.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
                    if let Some(r) = req {
                        out.push(json!({"draft": e.file_name().to_string_lossy(), "prompt": r["prompt"], "frames": r["frames"],
                            "seed": r["seed"], "provider": r["provider"], "seconds_taken": r["seconds_taken"]}));
                    }
                }
            }
            Ok(json!({"drafts": out}))
        }
        _ => Err(format!(
            "no method anim.{m}: anim.draft, anim.draft.status, anim.draft.server, anim.draft.providers, anim.draft.list"
        )),
    }
}
