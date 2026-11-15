//! Character animator (round AN-A): intent in, physics out. A move spec (assets/animator/moves/<name>.move.json) says
//! WHAT the move is; physics IK makes coarse key poses, an XPBD articulated body chases them with strength-limited
//! motors and a weak root assist, and the result is baked to a 30 fps clip (assets/animator/clips) and checked.
//! Pure (files in, files out) and Bevy-free: `worldplanner --animator <method> ['{json}' | @params.json]` and the
//! --serve methods animator.solve / animator.check / animator.preview / animator.describe. Inert unless called.
pub mod body;
pub mod gait;
pub mod intent;
pub mod kine;
pub mod math;
pub mod render;
pub mod see;
pub mod solve;
pub mod synth;
pub mod read;
pub mod tune;
pub mod xpbd;

use body::*;
use math::*;
use serde_json::{Value, json};
use solve::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static LAST_MS: AtomicU64 = AtomicU64::new(0);

fn repo(p: &str) -> PathBuf {
    let q = Path::new(p);
    if q.is_absolute() { q.to_path_buf() } else { crate::textures::asset_root().join(q) }
}

/// `worldplanner --animator <method> [json | @params.json]`: one animator method headless (no window), the reply
/// printed as one JSON line, the solve time on stderr. Exit 0 ok, 1 the reply is an error, 2 bad params.
pub fn cli() -> Option<i32> {
    let a: Vec<String> = std::env::args().collect();
    let i = a.iter().position(|s| s == "--animator")?;
    let Some(method) = a.get(i + 1) else {
        eprintln!("usage: worldplanner --animator <method> [json | @params.json]");
        return Some(2);
    };
    let raw = a.get(i + 2).cloned().unwrap_or_else(|| "{}".into());
    let raw = match raw.strip_prefix('@') {
        Some(f) => std::fs::read_to_string(f).unwrap_or_default(),
        None => raw,
    };
    let p: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            println!("{}", json!({"error": format!("params: {e}")}));
            return Some(2);
        }
    };
    let r = call(method, &p);
    eprintln!("animator: {method} solve {} ms", LAST_MS.load(Ordering::Relaxed));
    match r {
        Ok(v) => {
            println!("{v}");
            Some(0)
        }
        Err(e) => {
            println!("{}", json!({"error": e}));
            Some(1)
        }
    }
}

fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(|x| x.as_f64())
}

fn vec3(v: &Value, k: &str) -> Option<V3> {
    let a = v.get(k)?.as_array()?;
    (a.len() == 3).then(|| v3(a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0)))
}

/// A move spec from JSON (see assets/animator/moves/*.move.json).
pub fn parse_spec(v: &Value, name: &str) -> Result<Spec, String> {
    let body = v.get("body").and_then(|x| x.as_str()).unwrap_or("mannequin_h180");
    let mut height = body.rsplit("_h").next().and_then(|d| d.parse::<f64>().ok()).map(|cm| cm / 100.0).unwrap_or(1.8);
    let bp = v.get("body_params").cloned().unwrap_or(json!({}));
    height = f(&bp, "height_m").unwrap_or(height).clamp(0.5, 8.0);
    let mass = f(&bp, "mass_kg").unwrap_or(80.0 * (height / 1.8).powi(3));
    let w = v.get("weapon").ok_or("spec: no weapon {kind, mass_kg, len_m}")?;
    let kind = w.get("kind").and_then(|x| x.as_str()).unwrap_or("sword").to_string();
    let len = f(w, "len_m").unwrap_or(1.0).clamp(0.3, 4.0);
    let hands = w.get("hands").and_then(|x| x.as_u64()).map(|h| h as u32).unwrap_or(if kind.contains("great") || len >= 1.3 { 2 } else { 1 });
    let beats: Vec<Beat> = v
        .get("beats")
        .and_then(|b| b.as_array())
        .ok_or("spec: no beats [{name, frames}]")?
        .iter()
        .map(|b| Beat { name: b.get("name").and_then(|x| x.as_str()).unwrap_or("beat").to_string(), frames: b.get("frames").and_then(|x| x.as_u64()).unwrap_or(10).clamp(1, 600) as u32 })
        .collect();
    if beats.is_empty() {
        return Err("spec: beats is empty".into());
    }
    let targets = v
        .get("targets")
        .and_then(|t| t.as_array())
        .map(|a| {
            a.iter()
                .map(|t| Target {
                    beat: t.get("beat").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    tip: vec3(t, "weapon_tip"),
                    dir: vec3(t, "weapon_dir"),
                    pelvis: vec3(t, "pelvis"),
                    foot_l: vec3(t, "foot_l"),
                    foot_r: vec3(t, "foot_r"),
                    hand_l: vec3(t, "hand_l"),
                    via: vec3(t, "weapon_via"),
                })
                .collect()
        })
        .unwrap_or_default();
    let st = v.get("stance").cloned().unwrap_or(json!({}));
    let sy = v.get("style").cloned().unwrap_or(json!({}));
    let weapon = WeaponParams { kind, mass: f(w, "mass_kg").unwrap_or(3.0).clamp(0.2, 200.0), len, hands };
    Ok(Spec {
        name: v.get("name").and_then(|x| x.as_str()).unwrap_or(name).to_string(),
        body: BodyParams { height, mass, strength: f(&bp, "strength").unwrap_or(1.0).clamp(0.2, 5.0), shoulders: f(&bp, "shoulders").unwrap_or(1.0).clamp(0.6, 1.6) },
        weapon: weapon.clone(),
        beats: beats.clone(),
        targets,
        feet: st.get("feet").and_then(|x| x.as_str()).unwrap_or("normal").to_string(),
        plant: st.get("plant").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default(),
        exaggeration: f(&sy, "exaggeration").unwrap_or(1.0).clamp(0.0, 3.0),
        commitment: f(&sy, "commitment").unwrap_or(0.7).clamp(0.0, 1.5),
        hitstop: v.get("hitstop").and_then(|x| x.as_u64()).map(|x| x.min(8) as u32),
        victim: vec3(v, "victim"),
        chain: f(v, "chain").unwrap_or(0.0).clamp(0.0, 4.0),
        persona: intent::persona(v.get("persona")),
        class: v.get("class").and_then(|x| x.as_str()).map(String::from).unwrap_or_else(|| solve::attack_class(&beats, &weapon).to_string()),
        core: v.get("core").and_then(|x| x.as_str()).map(String::from).unwrap_or_else(|| if beats.iter().any(|b| solve::is_strike(&b.name)) { "kinematic" } else { "physics" }.to_string()),
        onsets: v.get("onsets").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|y| y.as_f64()).collect()),
    })
}

/// The spec from `spec` (inline) or `move` (a name in assets/animator/moves, or a path). Returns it and its JSON.
fn load_spec(p: &Value) -> Result<(Spec, Value), String> {
    if let Some(s) = p.get("spec") {
        return Ok((parse_spec(s, "move")?, s.clone()));
    }
    let mv = p.get("move").and_then(|x| x.as_str()).ok_or("give `move` (a name in assets/animator/moves or a path) or an inline `spec`")?;
    let path = if mv.ends_with(".json") { repo(mv) } else { repo(&format!("assets/animator/moves/{mv}.move.json")) };
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
    let stem = path.file_name().and_then(|s| s.to_str()).unwrap_or("move").trim_end_matches(".json").trim_end_matches(".move").to_string();
    Ok((parse_spec(&v, &stem)?, v))
}

fn r5(x: f64) -> f64 {
    (x * 1e5).round() / 1e5
}

fn checks_json(c: &Checks) -> Value {
    let nums: serde_json::Map<String, Value> = c.numbers.iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    json!({"pass": c.pass, "fails": c.fails.iter().take(12).collect::<Vec<_>>(), "numbers": nums})
}

fn clip_json(spec: &Value, s: &Solved) -> Value {
    let c = &s.clip;
    let q4 = |q: Q| q.arr().map(r5).to_vec();
    json!({
        "format": "wp.animator.clip/2", "name": spec.get("name").cloned().unwrap_or(json!(null)), "fps": FPS, "frames": c.frames.len(),
        "joints": s.model.joints.iter().map(|j| json!({"name": j.name, "parent": s.model.segs[j.parent].name, "child": s.model.segs[j.child].name})).collect::<Vec<_>>(),
        "beats": c.beats.iter().map(|b| json!({"name": b.0, "start": b.1, "end": b.2})).collect::<Vec<_>>(),
        "events": {"hit": c.hit, "hitstop": [c.hitstop.0, c.hitstop.1], "ground_hit": c.ground_hit},
        "root": c.frames.iter().map(|f| { let mut v = f.px.arr().map(r5).to_vec(); v.extend(q4(f.pq)); v }).collect::<Vec<_>>(),
        "root_motion": c.frames.iter().map(|f| { let d = (f.px - c.frames[0].px).flat(); [r5(d.x), r5(d.z)] }).collect::<Vec<_>>(),
        "local": c.frames.iter().map(|f| f.rel.iter().map(|q| q4(*q)).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "grip_gap": c.frames.iter().map(|f| [r5(f.grip[0]), r5(f.grip[1])]).collect::<Vec<_>>(),
        "planted": c.planted.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>(),
        "victim": c.victim.map(|v| v.arr().map(r5)), "windup_goal": c.windup_goal.arr().map(r5),
        "keys": s.plan.keys.iter().zip(&s.plan.ends).map(|(k, e)| json!({"frame": e, "goal_tip": k.goal_tip.arr().map(r5), "tip": k.tip.arr().map(r5)})).collect::<Vec<_>>(),
        "spec": spec,
        "digest": s.digest,
    })
}

/// A clip file back into a model, a spec and the clip (for animator.check / animator.preview on a clip).
fn load_clip(path: &Path) -> Result<(Spec, Model, Clip), String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
    let spec = parse_spec(v.get("spec").ok_or("clip: no spec")?, "clip")?;
    let mut model = mannequin(&spec.body, &spec.weapon);
    apply_persona(&mut model, &spec.persona);
    let arr = |k: &str| v.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let nums = |x: &Value| x.as_array().map(|a| a.iter().map(|n| n.as_f64().unwrap_or(0.0)).collect::<Vec<_>>()).unwrap_or_default();
    let qn = |a: &[f64]| canon(Q { x: a[0], y: a[1], z: a[2], w: a[3] });
    let (root, local, grip) = (arr("root"), arr("local"), arr("grip_gap"));
    let mut frames = Vec::new();
    for (i, r) in root.iter().enumerate() {
        let r = nums(r);
        let rel: Vec<Q> = local.get(i).and_then(|l| l.as_array()).map(|l| l.iter().map(|q| qn(&nums(q))).collect()).unwrap_or_default();
        let g = grip.get(i).map(nums).unwrap_or_default();
        if r.len() < 7 || rel.len() != model.joints.len() {
            return Err(format!("clip: frame {i} is malformed"));
        }
        frames.push(Frame { px: v3(r[0], r[1], r[2]), pq: qn(&r[3..7]), rel, grip: [g.first().copied().unwrap_or(0.0), g.get(1).copied().unwrap_or(0.0)] });
    }
    if frames.is_empty() {
        return Err("clip: no frames".into());
    }
    let beats = arr("beats").iter().map(|b| (b["name"].as_str().unwrap_or("").to_string(), b["start"].as_u64().unwrap_or(0) as usize, b["end"].as_u64().unwrap_or(0) as usize)).collect();
    let ev = v.get("events").cloned().unwrap_or(json!({}));
    let hs = nums(&ev["hitstop"]);
    let wg = nums(&v["windup_goal"]);
    let clip = Clip {
        planted: arr("planted").iter().map(|p| [p[0].as_bool().unwrap_or(false), p[1].as_bool().unwrap_or(false)]).collect(),
        victim: {
            let vv = nums(&v["victim"]);
            (vv.len() == 3).then(|| v3(vv[0], vv[1], vv[2]))
        },
        hit: ev["hit"].as_u64().unwrap_or(0) as usize,
        hitstop: (hs.first().copied().unwrap_or(0.0) as usize, hs.get(1).copied().unwrap_or(0.0) as usize),
        windup_goal: if wg.len() == 3 { v3(wg[0], wg[1], wg[2]) } else { V3::ZERO },
        ground_hit: ev["ground_hit"].as_bool().unwrap_or(false),
        beats,
        frames,
    };
    if clip.planted.len() != clip.frames.len() {
        return Err("clip: planted does not match the frames".into());
    }
    Ok((spec, model, clip))
}

fn solve_and_write(p: &Value) -> Result<(Spec, Solved, String), String> {
    let (spec, raw) = load_spec(p)?;
    let t0 = std::time::Instant::now();
    let sol = solve::run_with(&spec, &intent::load_norms(p));
    LAST_MS.store(t0.elapsed().as_millis() as u64, Ordering::Relaxed);
    let path = match p.get("clip_out").and_then(|x| x.as_str()) {
        Some(o) => repo(o),
        None => repo(&format!("assets/animator/clips/{}.clip.json", spec.name)),
    };
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::write(&path, clip_json(&raw, &sol).to_string()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((spec, sol, path.display().to_string()))
}

/// One animator method; pure, also used by --serve (src/serve.rs).
pub fn call(method: &str, p: &Value) -> Result<Value, String> {
    if let Some(r) = read::call(method, p) {
        return r;
    }
    if let Some(r) = see::call(method, p) {
        return r;
    }
    if let Some(r) = gait::call(method, p) {
        return r;
    }
    match method {
        "animator.solve" => {
            let (_, sol, path) = solve_and_write(p)?;
            let c = &sol.clip;
            Ok(json!({"clip": path, "frames": c.frames.len(), "fps": FPS, "hit": c.hit, "hitstop": [c.hitstop.0, c.hitstop.1], "ground_hit": c.ground_hit,
                "beats": c.beats.iter().map(|b| json!([b.0, b.1, b.2])).collect::<Vec<_>>(), "checks": checks_json(&sol.checks), "digest": sol.digest}))
        }
        "animator.check" => {
            if let Some(cp) = p.get("clip").and_then(|x| x.as_str()) {
                let path = if cp.ends_with(".json") { repo(cp) } else { repo(&format!("assets/animator/clips/{cp}.clip.json")) };
                let (spec, model, clip) = load_clip(&path)?;
                return Ok(json!({"clip": path.display().to_string(), "checks": checks_json(&check(&model, &spec, &clip, &intent::load_norms(p)))}));
            }
            let (spec, _) = load_spec(p)?;
            let t0 = std::time::Instant::now();
            let sol = solve::run_with(&spec, &intent::load_norms(p));
            LAST_MS.store(t0.elapsed().as_millis() as u64, Ordering::Relaxed);
            Ok(json!({"checks": checks_json(&sol.checks), "digest": sol.digest}))
        }
        "animator.preview" => {
            let (name, model, clip, checks, path) = if let Some(cp) = p.get("clip").and_then(|x| x.as_str()) {
                let path = if cp.ends_with(".json") { repo(cp) } else { repo(&format!("assets/animator/clips/{cp}.clip.json")) };
                let (spec, model, clip) = load_clip(&path)?;
                let ch = check(&model, &spec, &clip, &intent::load_norms(p));
                (spec.name, model, clip, ch, path.display().to_string())
            } else {
                let (spec, sol, path) = solve_and_write(p)?;
                (spec.name, sol.model, sol.clip, sol.checks, path)
            };
            let out = repo(p.get("out").and_then(|x| x.as_str()).unwrap_or(&format!("scripts/out/animator/{name}")));
            let (mp4, sheet) = render::preview(&model, &clip, &out, &name)?;
            Ok(json!({"mp4": mp4, "sheet": sheet, "clip": path, "frames": clip.frames.len(), "checks": checks_json(&checks)}))
        }
        "animator.moveset" => intent::moveset(p),
        "animator.verb" => intent::verb(p),
        "animator.tune" => tune::tune(p),
        "animator.review" => intent::review(p),
        "animator.selftest" | "selftest" => intent::selftest(),
        "animator.bench" => intent::bench(p),
        "animator.synth_test" => synth::synth_test(p),
        "animator.norms" => Ok(intent::norms_json(&intent::load_norms(p))),
        "animator.describe" => {
            let (spec, _) = load_spec(p).unwrap_or_else(|_| (parse_spec(&json!({"weapon": {"kind": "sword"}, "beats": [{"name": "idle", "frames": 1}]}), "default").unwrap(), json!({})));
            let m = mannequin(&spec.body, &spec.weapon);
            Ok(json!({"height_m": m.h, "mass_kg": r5(m.mass_total), "weapon": m.weapon_kind, "two_hand": m.two_hand,
                "segments": m.segs.iter().map(|s| json!([s.name, r5(s.mass)])).collect::<Vec<_>>(),
                "joints": m.joints.iter().map(|j| json!([j.name, (j.k).round(), (j.tau).round()])).collect::<Vec<_>>(),
                "grammar": grammar(&spec.weapon).class}))
        }
        _ => Err(format!("unknown method {method}: animator.solve | animator.check | animator.preview | animator.describe | animator.moveset | animator.verb | animator.tune | animator.review | animator.selftest | animator.norms")),
    }
}
