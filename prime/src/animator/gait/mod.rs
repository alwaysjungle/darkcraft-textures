//! gait/: the Gait Decompiler. Any input (video, frames, GIF, sheet, or a program written from text) becomes a gait
//! PROGRAM: period, per-limb phase and duty, stride, COM, trunk, arms, head and a style residual, each labelled
//! observed or not. The compiler makes every frame from the program (nothing is tracked onto the rig): looping cycles
//! with exact plants and a zero seam, plus a field (speeds by Froude, start and stop on the capture point).
//! Methods: gait.decompile, gait.fit (= gait.feed: decompile + fit + compile + field + round trip + pack),
//! gait.compile, gait.field.
pub mod compile;
pub mod fit;
pub mod graph;
pub mod lipm;
pub mod program;
pub mod track;

use crate::animator::math::v3;
use crate::animator::see::{frames::{self, Frames}, mask::{self, Masks}, observe, pack::{self, Img}, signal};
use crate::animator::synth::raster::{Raster, View};
use program::{limb, Program};
use serde_json::{json, Value};

pub fn call(method: &str, p: &Value) -> Option<Result<Value, String>> {
    match method {
        "gait.decompile" => Some(decompile_cmd(p)),
        "gait.fit" | "gait.feed" => Some(feed(p)),
        "gait.compile" => Some(compile_cmd(p)),
        "gait.field" => Some(field(&Program::from_json(&p["program"]), p["out"].as_str()).map(|(v, _)| v)),
        _ => None,
    }
}

pub struct Dec { pub prog: Program, pub nm: signal::Norm, pub span: (usize, usize), pub flags: Vec<String>, pub t0: f64, pub cycle: f64,
    pub theta: f64, pub dir: f64, pub vg: f64, pub input_stance: Vec<Vec<(f64, f64)>>, pub events: Vec<(usize, usize, usize)>,
    pub shape: graph::Shape, pub period_source: String }

fn shape_w(ms: &Masks, nm: &signal::Norm, span: (usize, usize)) -> f64 {
    track::med((span.0..span.1).map(|f| (ms.bbox[f][2] - ms.bbox[f][0]) as f64 / nm.height).collect())
}

fn d2(a: &[f32], b: &[f32]) -> f64 { a.iter().zip(b).map(|(x, y)| ((x - y) * (x - y)) as f64).sum() }

/// Masks (+ frames for colour feet) to a program. q: legs, feet:[{name, rgb:[r,g,b], tol}], body:"biped"|"box",
/// arms, pole_h, height_m, min_frames, hip_h, thick_h.
pub fn decompile(fr: Option<&Frames>, ms: &Masks, t: &[f64], q: &Value) -> Result<Dec, String> {
    let n = t.len();
    if n < 6 { return Err("decompile: too few frames".into()); }
    let nm = signal::norm(ms, t);
    let h = nm.height;
    let dt = track::med(t.windows(2).map(|w| w[1] - w[0]).collect());
    let mut flags = vec![];
    let feats: Vec<Vec<f32>> = (0..n).map(|f| {
        let mut g = signal::grid(ms, &nm, f, 16, 16);
        if let Some(fr) = fr { g.extend(signal::colour_grid(fr, ms, &nm, f, 8, 8).iter().map(|v| v * 0.5)); }
        g
    }).collect();
    let (lag, _) = signal::ss_period(&feats, (0.25 / dt).ceil() as usize, ((2.5 / dt) as usize).min(n * 9 / 10));
    let adj = track::med((1..n).map(|f| d2(&feats[f], &feats[f - 1])).collect());
    let dl = d2(&feats[0], &feats[n - 1]);
    let (mut period, mut theta, mut source) = (lag * dt, f64::NAN, "self-similarity+pdm".to_string());
    if dl < 1.5 * adj && lag > 0.6 * n as f64 {
        period = if dl < 0.5 * adj { t[n - 1] } else { t[n - 1] + dt };
        source = "loop (one cycle; last frame matches the first)".into();
        flags.push("single-cycle loop: period from the loop seam, PDM needs >= 1.5 cycles".into());
    } else {
        let (pp, th) = signal::pdm(&feats, t, 0.9 * period, 1.1 * period, 8);
        period = pp;
        theta = th;
    }
    // non-periodic tail: frames that stop matching the frame one period earlier
    let lf = (period / dt).round() as usize;
    let mut span = (0, n);
    if lf >= 2 && lf + 3 < n {
        let r: Vec<f64> = (lf..n).map(|f| d2(&feats[f], &feats[f - lf])).collect();
        let mr = track::med(r[..r.len().min(lf.max(4))].to_vec()).max(1e-9);
        if let Some(k) = (0..r.len()).find(|&k| r[k..].iter().all(|&x| x > 2.5 * mr)) {
            let f0 = (k + lf).saturating_sub(1);
            if n - f0 >= 3 && f0 > n / 2 { span = (0, f0); flags.push(format!("non-periodic tail from frame {f0} (t {:.2}s): compiled as a stop", t[f0])); }
        }
    }
    let ts: Vec<f64> = t[span.0..span.1].to_vec();
    let mut min_frames = q["min_frames"].as_u64().unwrap_or(2) as usize;
    if dt < 0.025 { min_frames = min_frames.max(3); }
    let feet = q["feet"].as_array().cloned().unwrap_or_default();
    let (mut stances, vg, names, colour) = if !feet.is_empty() && fr.is_some() {
        let frr = fr.unwrap();
        let tracks: Vec<Vec<Option<(f64, f64)>>> = feet.iter().map(|ft| {
            let c = ft["rgb"].as_array().map(|a| [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.0))).unwrap_or([0.0; 3]);
            (span.0..span.1).map(|f| track::colour_foot(frr, ms, f, c, ft["tol"].as_f64().unwrap_or(60.0))).collect()
        }).collect();
        let (st, vg) = track::from_tracks(&tracks, &ts, h, min_frames);
        (st, vg, feet.iter().map(|f| f["name"].as_str().unwrap_or("foot").to_string()).collect::<Vec<_>>(), true)
    } else {
        let sub = Masks { w: ms.w, h: ms.h, m: ms.m[span.0..span.1].to_vec(), bbox: ms.bbox[span.0..span.1].to_vec(), area: ms.area[span.0..span.1].to_vec(), mode: ms.mode.clone(), boxes: vec![] };
        let (st, vg) = track::from_blobs(&sub, &ts, h, min_frames);
        let k = q["legs"].as_u64().unwrap_or(2) as usize;
        (st, vg, (0..k).map(|i| format!("L{}", i + 1)).collect::<Vec<_>>(), false)
    };
    let k = names.len().max(1);
    let last = ts.len() - 1;
    let complete: Vec<usize> = (0..stances.len()).filter(|&i| stances[i].f_on > 0 && stances[i].f_off < last).collect();
    let span_t = ts[last] - ts[0] + dt;
    let n_td = stances.iter().filter(|s| s.f_on > 0).count() as f64;
    let per_p = n_td * period / span_t;
    let mult = if per_p > 0.0 && per_p < 0.75 * k as f64 && !source.starts_with("loop") { (k as f64 / per_p).round().clamp(1.0, k as f64) } else { 1.0 };
    if mult > 1.0 { flags.push(format!("silhouette period x{mult}: {n_td} touchdowns in {span_t:.2}s for {k} limbs (left/right look alike)")); }
    let cycle = period * mult;
    // limbs: named feet keep their index; blobs cluster by touchdown phase
    let ph: Vec<f64> = stances.iter().map(|s| signal::phase(s.t_on, cycle, ts[0])).collect();
    if !colour && !stances.is_empty() {
        let (lab, c) = track::cluster(&ph, k);
        let mut order: Vec<usize> = (0..k).collect();
        order.sort_by(|&a, &b| c[a].partial_cmp(&c[b]).unwrap());
        for (i, s) in stances.iter_mut().enumerate() { s.limb = order.iter().position(|&o| o == lab[i]).unwrap_or(0); }
    }
    for s in stances.iter_mut() { s.dur = ts[s.f_off] - ts[s.f_on] + dt; }
    let circ = |v: &[f64]| -> Option<f64> {
        if v.is_empty() { return None; }
        let (s, c) = v.iter().fold((0.0, 0.0), |a, p| (a.0 + (std::f64::consts::TAU * p).sin(), a.1 + (std::f64::consts::TAU * p).cos()));
        Some((s.atan2(c) / std::f64::consts::TAU).rem_euclid(1.0))
    };
    let lph: Vec<Option<f64>> = (0..k).map(|l| circ(&stances.iter().zip(&ph).filter(|(s, _)| s.limb == l && s.f_on > 0).map(|(_, p)| *p).collect::<Vec<_>>())).collect();
    let p0 = lph.iter().flatten().next().copied().unwrap_or(0.0);
    let t0 = ts[0] + p0 * cycle;
    let biped = q["body"].as_str().unwrap_or("biped") != "box";
    let mut prog = Program::biped(q["name"].as_str().unwrap_or("input"));
    prog.height_m = q["height_m"].as_f64().unwrap_or(1.8);
    prog.period_s = cycle;
    let mut obs = serde_json::Map::new();
    obs.insert("period".into(), json!(true));
    let mut legs = vec![];
    let mut input_stance = vec![];
    let mut events = vec![];
    for l in 0..k {
        let mine: Vec<&track::Stance> = complete.iter().map(|&i| &stances[i]).filter(|s| s.limb == l).collect();
        let any: Vec<&track::Stance> = stances.iter().filter(|s| s.limb == l).collect();
        let duty = if !mine.is_empty() { (mine.iter().map(|s| s.dur).sum::<f64>() / mine.len() as f64 / cycle).min(0.95) }
                   else if !any.is_empty() { (any.iter().map(|s| s.dur).fold(0.0, f64::max) / cycle).min(0.95) } else { 0.6 };
        let phase = lph[l].map(|x| (x - p0).rem_euclid(1.0)).unwrap_or(l as f64 / k as f64);
        obs.insert(format!("duty_{}", names[l]), json!(!mine.is_empty()));
        obs.insert(format!("phase_{}", names[l]), json!(lph[l].is_some()));
        let side = if biped { if l % 2 == 0 { 0.09 } else { -0.09 } } else if l % 2 == 0 { 0.2 } else { -0.2 };
        let mut lb = limb(&names[l], "leg", phase, duty, 0.0, side);
        if !biped {
            let rel: Vec<f64> = any.iter().map(|s| { let fm = (s.f_on + s.f_off) / 2; s.x - (nm.cx[span.0 + fm] - vg * ts[fm]) }).collect();
            lb.fore_h = if rel.is_empty() { 0.0 } else { rel.iter().sum::<f64>() / rel.len() as f64 / h };
            lb.clearance_h = 0.05;
            lb.plant = "flat".into();
        }
        input_stance.push(any.iter().map(|s| (signal::phase(s.t_on, cycle, t0), s.dur / cycle)).collect());
        for s in &any { events.push((l, span.0 + s.f_on, span.0 + s.f_off)); }
        legs.push(lb);
    }
    if !biped {
        let len = (shape_w(ms, &nm, span) - 0.1).max(0.3);
        let fs: Vec<f64> = legs.iter().map(|l| l.fore_h).collect();
        let spread = fs.iter().cloned().fold(f64::MIN, f64::max) - fs.iter().cloned().fold(f64::MAX, f64::min);
        if spread < 0.25 * len {
            flags.push(format!("leg positions along the body not separable (spread {spread:.2} h): legs spaced evenly, phase order back to front"));
            let mut ord: Vec<usize> = (0..legs.len()).collect();
            ord.sort_by(|&a, &b| legs[a].phase.partial_cmp(&legs[b].phase).unwrap());
            let nl = legs.len().max(2) as f64;
            for (r, &i) in ord.iter().enumerate() { legs[i].fore_h = 0.45 * len * (-1.0 + 2.0 * r as f64 / (nl - 1.0)); }
        }
    }
    let edge = (span.0..span.1).filter(|&f| ms.bbox[f][3] >= ms.h).count();
    if edge * 2 > span.1 - span.0 { flags.push("figure touches the frame bottom in most frames: feet may be cut, contacts unreliable".into()); }
    let vrel = nm.vx_px_s - vg;
    let dir = if vrel.abs() > 0.02 * h { vrel.signum() } else { 1.0 };
    let speed_obs = vrel.abs() / h > 0.08;
    obs.insert("speed_stride".into(), json!(speed_obs));
    let shape = graph::measure(ms, &nm, t, cycle, t0, 16, dir, &(span.0..span.1).collect::<Vec<_>>());
    if biped {
        prog.hip_h = q["hip_h"].as_f64().unwrap_or(0.5);
        prog.head_r_h = (0.5 * shape.head_w_h).clamp(0.04, 0.2);
        let na = q["arms"].as_u64().unwrap_or(2) as usize;
        prog.arms = (0..na).map(|j| {
            let leg_ph = legs.get(j % 2).map(|l| l.phase).unwrap_or(0.0);
            let mut a = limb(&format!("A{}", j + 1), "arm", (leg_ph + 0.5).rem_euclid(1.0), 0.0, 0.0, if j % 2 == 0 { 0.17 } else { -0.17 });
            a.pole_h = q["pole_h"].as_f64().unwrap_or(0.0);
            a
        }).collect();
    } else {
        prog.body_kind = "box".into();
        prog.hip_h = q["hip_h"].as_f64().unwrap_or(0.62);
        prog.body_thick_h = q["thick_h"].as_f64().unwrap_or(0.3);
        prog.body_len_h = (shape.width_h - 0.1).max(0.3);
        prog.head_r_h = q["head_r_h"].as_f64().unwrap_or(0.0);
        prog.arms = vec![];
        prog.sway_h = 0.0; prog.twist_deg = 0.0; prog.roll_deg = 0.0;
    }
    prog.speed_h_per_s = if speed_obs { vrel.abs() / h } else { 1.5 * prog.hip_h / cycle };
    let stride = prog.speed_h_per_s * cycle;
    for l in legs.iter_mut() { l.step_len_h = stride; }
    prog.legs = legs;
    if prog.gait() == "run" { prog.com_model = "slip".into(); }
    prog.bob_h = shape.bob_h;
    prog.bob_phase = shape.bob_phase;
    prog.bob_freq = shape.bob_freq;
    obs.insert("bob".into(), json!(shape.bob_h * h > 1.0));
    prog.lean_deg = shape.lean_deg.clamp(-30.0, 40.0);
    prog.arm_swing_deg = if biped { (shape.arm_amp_h / 0.66).clamp(0.0, 1.0).asin().to_degrees().max(8.0) } else { 0.0 };
    prog.head_stab = shape.head_stab.clamp(0.0, 1.0);
    if !speed_obs { flags.push("travel not visible in the image plane (front/back view or locked root): stride and speed are priors".into()); }
    if (complete.len() as f64) < k as f64 { flags.push(format!("only {} complete stances for {k} limbs: some duties from truncated stances", complete.len())); }
    prog.observed = obs;
    let fold = json!({"period_s": period, "cycle_s": cycle, "multiplier": mult, "theta": theta, "bins": 16, "t0": t0,
        "cycles_seen": span_t / cycle, "source": source, "vg_px_s": vg, "dir": dir});
    prog.fold = fold;
    Ok(Dec { prog, nm, span, flags, t0, cycle, theta, dir, vg, input_stance, events, shape, period_source: source })
}

fn decompile_cmd(q: &Value) -> Result<Value, String> {
    let fr = frames::load(q)?;
    let ms = mask::build(&fr, q)?;
    let d = decompile(Some(&fr), &ms, &fr.t_s, q)?;
    Ok(json!({"program": d.prog.to_json(), "flags": d.flags, "span": [d.span.0, d.span.1], "events": d.events}))
}

fn compile_cmd(q: &Value) -> Result<Value, String> {
    let p = Program::from_json(&q["program"]);
    let mode = q["mode"].as_str().unwrap_or("cycle");
    let (pc, c) = compile::compile(&p, mode);
    let rg = compile::rig(&pc);
    let ck = compile::checks(&pc, &rg, &c, mode == "cycle");
    if let Some(o) = q["out"].as_str() { pack::write_json(o, &compile::clip_json(&pc, &rg, &c, mode, &ck))?; }
    Ok(json!({"checks": ck, "period_s": pc.period_s}))
}

/// Side-view stick strip of a clip (n poses), for field thumbnails.
fn strip(p: &Program, c: &compile::Clip, n: usize, w: usize, h: usize, label: &str) -> Img {
    let rg = compile::rig(p);
    let mut o = Img::new(w * n, h + 12, [26, 26, 30]);
    for k in 0..n {
        let f = k * (c.frames.len() - 1) / (n - 1).max(1);
        let v = View { w, h, yaw: 0.0, pitch: 0.1, scale: h as f64 * 0.8, cx: w as f64 / 2.0, cy: h as f64 * 0.92 };
        let mut r = Raster::new(w, h, [26, 26, 30]);
        compile::draw(&mut r, &v, &rg, &c.frames[f], c.frames[f][0].x, None);
        let mut im = Img::new(w, h, [0; 3]);
        im.rgb.copy_from_slice(&r.rgb);
        o.blit(&im, (k * w) as i64, 12);
    }
    o.text(2, 2, 2, label, [220, 220, 220]);
    o
}

/// Field: cycles at 0.6x, 1.0x, 1.5x Froude and, for bipeds, start and stop. Turn-90 is cut this cycle (labelled).
pub fn field(p: &Program, out: Option<&str>) -> Result<(Value, Vec<Img>), String> {
    let mut rows = vec![];
    let mut imgs = vec![];
    let biped = p.body_kind != "box";
    let mut jobs: Vec<(String, Program, &str)> = [0.6, 1.0, 1.5].iter().map(|&k| (format!("fr{k}"), compile::field_program(p, k), "cycle")).collect();
    if biped { jobs.push(("stop".into(), p.clone(), "stop")); jobs.push(("start".into(), p.clone(), "start")); }
    for (name, q, mode) in jobs {
        let (pc, c) = compile::compile(&q, mode);
        let rg = compile::rig(&pc);
        let ck = compile::checks(&pc, &rg, &c, mode == "cycle");
        if let Some(o) = out { pack::write_json(&format!("{o}/field/{name}.json"), &compile::clip_json(&pc, &rg, &c, mode, &ck))?; }
        imgs.push(strip(&pc, &c, 6, 70, 90, &format!("{name} {} {:.2}MS", pc.gait(), pc.speed_h_per_s * pc.height_m)));
        rows.push(json!({"name": name, "mode": mode, "gait": pc.gait(), "speed_m_s": pc.speed_h_per_s * pc.height_m, "period_s": pc.period_s,
            "duty": pc.legs.iter().map(|l| l.duty).collect::<Vec<_>>(), "checks": ck}));
    }
    Ok((json!({"clips": rows, "turn90": "cut this cycle (scope cut 1), not compiled", "start": "the stop reversed in time and mirrored (LIPM is time-reversible)"}), imgs))
}

/// Render the compiled program at the input camera as masks (travel included), for the round trip.
fn render_masks(p: &Program, n: usize, fps: f64, w: usize, h: usize, hpx: f64, cx0: f64, ground: f64) -> (Masks, Vec<f64>) {
    let rg = compile::rig(p);
    let scale = hpx * p.cam[2];
    let v = View { w, h, yaw: p.cam[0], pitch: p.cam[1], scale, cx: cx0 + p.cam[3] * scale, cy: ground + p.cam[4] * scale };
    let mut ms = Masks { w, h, m: vec![], bbox: vec![], area: vec![], mode: "synth".into(), boxes: vec![] };
    let mut t = vec![];
    for k in 0..n {
        let tt = k as f64 / fps;
        let (j, _, _) = compile::pose(p, &rg, tt, &compile::Mode { stop_at: None });
        let mut r = Raster::new(w, h, [0, 0, 0]);
        compile::draw(&mut r, &v, &rg, &j, p.speed_h_per_s * tt, Some([255, 255, 255]));
        let m = r.mask();
        let (mut bb, mut a) = ([w, h, 0, 0], 0);
        for y in 0..h { for x in 0..w { if m[y * w + x] != 0 { a += 1; bb = [bb[0].min(x), bb[1].min(y), bb[2].max(x + 1), bb[3].max(y + 1)]; } } }
        if a == 0 { bb = [0; 4]; }
        ms.m.push(m); ms.bbox.push(bb); ms.area.push(a); t.push(tt);
    }
    (ms, t)
}

fn cdist(a: f64, b: f64) -> f64 { let d = (a - b).rem_euclid(1.0); d.min(1.0 - d) }

/// The feed test of one input: decompile, fit, compile, field, round trip, pack.png, gait.json, clip.json, match.json.
fn feed(q: &Value) -> Result<Value, String> {
    let out = q["out"].as_str().ok_or("feed: out missing")?.to_string();
    let name = q["name"].as_str().unwrap_or("input").to_string();
    let nb = 16;
    let g = 48;
    let mut m = json!({"name": name});
    let mut flags: Vec<String> = vec![];
    let mut rows: Vec<Img> = vec![];
    let (prog, dec, fr_dims) = if q["path"].is_string() {
        let fr = frames::load(q)?;
        let ms = mask::build(&fr, q)?;
        let d = decompile(Some(&fr), &ms, &fr.t_s, q)?;
        flags.extend(d.flags.clone());
        let span: Vec<usize> = (d.span.0..d.span.1).collect();
        let tg = fit::target(&ms, &d.nm, &fr.t_s, &span, d.cycle, d.t0, nb, g);
        let mut p0 = d.prog.clone();
        p0.cam[0] = q["yaw0"].as_f64().unwrap_or(0.0);
        let fo = fit::fit(&p0, &tg, q["seed"].as_u64().unwrap_or(7), q["budget"].as_u64().unwrap_or(1500) as usize, true);
        let mut p = fo.prog.clone();
        for o in &fo.obs { p.observed.insert(format!("fit:{}", o.name), json!(o.observed)); }
        p.source = json!({"path": fr.source, "decoder": fr.decoder, "digest": format!("{:016x}", fr.digest()), "frames": fr.n(), "span": [d.span.0, d.span.1]});
        let mut iou = fo.iou.clone();
        iou.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (bob_in, bob_model) = (d.shape.bob_h, graph::bob_of(&fo.tops).0);
        let cy = p.cam[0].cos().abs() * p.cam[1].cos();
        if p.observed.get("speed_stride").and_then(|v| v.as_bool()).unwrap_or(false) {
            if cy < 0.3 { p.observed.insert("speed_stride".into(), json!(false)); flags.push(format!("fitted view is near end-on (cos yaw {cy:.2}): stride unobserved")); }
            else { p.speed_h_per_s /= cy; for l in p.legs.iter_mut() { l.step_len_h = p.speed_h_per_s * p.period_s; } }
        }
        m["fit"] = json!({"loss0": fo.loss0, "loss": fo.loss, "noise_floor": fo.floor, "evals": fo.evals, "phase_off": fo.phase_off,
            "iou_bins": fo.iou, "iou_median": iou[nb / 2], "iou_min": iou[0], "bob_input_h": bob_in, "bob_model_h": bob_model,
            "bob_err": (bob_model - bob_in).abs() / bob_in.max(1e-6), "observability": observe::table(&fo.obs)});
        // pack rows: input bins | rig bins | overlay (8 of 16)
        let cell = 3;
        let mut r1 = Img::new(8 * (g * cell + 4), 3 * (g * cell + 4) + 14, [10, 10, 12]);
        for k in 0..8 {
            let b = 2 * k;
            r1.blit(&pack::grid_img(&tg.bins[b], g, g, cell, [235, 120, 90]), (k * (g * cell + 4)) as i64, 14);
            r1.blit(&pack::grid_img(&fo.model[b], g, g, cell, [110, 200, 235]), (k * (g * cell + 4)) as i64, (14 + g * cell + 4) as i64);
            r1.blit(&pack::overlay_img(&tg.bins[b], &fo.model[b], g, g, cell), (k * (g * cell + 4)) as i64, (14 + 2 * (g * cell + 4)) as i64);
            r1.text((k * (g * cell + 4)) as i64 + 2, 2, 2, &format!("B{b} IOU {:.2}", fo.iou[b]), [230, 230, 230]);
        }
        rows.push(r1);
        // held-out contacts (marked by the agent before the fit was seen)
        if let Some(ho) = q["held_out"].as_array() {
            let errs: Vec<Value> = ho.iter().map(|e| {
                let f = e["frame"].as_u64().unwrap_or(0) as i64;
                let kind = e["kind"].as_str().unwrap_or("td");
                let best = d.events.iter().map(|ev| if kind == "td" { ev.1 as i64 } else { ev.2 as i64 + 1 }).map(|x| (x - f).abs()).min();
                json!({"limb": e["limb"], "kind": kind, "frame": f, "err_frames": best, "tol_frames": e["tol"].as_i64().unwrap_or(1)})
            }).collect();
            m["held_out"] = json!(errs);
        }
        m["shape"] = json!({"bob_h": d.shape.bob_h, "bob_phase": d.shape.bob_phase, "bob_freq": d.shape.bob_freq, "lean_deg": d.shape.lean_deg,
            "arm_amp_h": d.shape.arm_amp_h, "head_stab": d.shape.head_stab, "width_h": d.shape.width_h});
        let dims = (fr.w, fr.h, d.nm.height, d.nm.cx[0], d.nm.ground, 1.0 / fr.dt_median().max(1e-6));
        (p, Some(d), Some(dims))
    } else {
        let p = Program::from_json(&q["program"]);
        flags.push("text input: the program was written by the agent from the text; nothing to fold or fit".into());
        (p, None, None)
    };
    // compile the cycle
    let (pc, clip) = compile::compile(&prog, "cycle");
    let rg = compile::rig(&pc);
    let ck = compile::checks(&pc, &rg, &clip, true);
    pack::write_json(&format!("{out}/clip.json"), &compile::clip_json(&pc, &rg, &clip, "cycle", &ck))?;
    pack::write_json(&format!("{out}/gait.json"), &prog.to_json())?;
    let (fj, fimgs) = field(&pc, Some(&out))?;
    // round trip: render the compiled cycle at the input camera, decompile it again (blob contacts)
    let (w, h, hpx, cx0, ground, fps) = fr_dims.unwrap_or((240, 240, 160.0, 120.0, 225.0, 30.0));
    let mut rq = q.clone();
    rq["legs"] = json!(pc.legs.len());
    rq["feet"] = Value::Null;
    let rt_n = ((2.2 * pc.period_s * fps).ceil() as usize).max(12);
    let mut rtp = pc.clone();
    if fr_dims.is_none() { rtp.cam = [0.0, 0.1, 1.0, 0.0, 0.0]; }
    let (rms, rt_t) = render_masks(&rtp, rt_n, fps, w, (h as f64).max(ground + 0.12 * hpx) as usize, hpx, cx0, ground);
    let rt = decompile(None, &rms, &rt_t, &rq);
    let input_cycle = dec.as_ref().map(|d| d.cycle).unwrap_or(prog.period_s);
    let mut worst: f64 = 0.0;
    let mut terms = serde_json::Map::new();
    let mut put = |k: &str, err: f64, tol: f64, worst: &mut f64| { let r = err / tol; *worst = worst.max(r); terms.insert(k.into(), json!({"err": err, "tol": tol, "ratio": r})); };
    put("period", (pc.period_s - input_cycle).abs() / input_cycle, 0.05, &mut worst);
    match &rt {
        Ok(r) => {
            put("rt_period", (r.cycle - pc.period_s).abs() / pc.period_s, 0.05, &mut worst);
            let mut dmax: f64 = 0.0;
            let mut pmax: f64 = 0.0;
            for (i, l) in pc.legs.iter().enumerate() {
                if let Some(rl) = r.prog.legs.get(i) {
                    let best = (0..r.prog.legs.len()).min_by(|&a, &b| cdist(r.prog.legs[a].phase, l.phase).partial_cmp(&cdist(r.prog.legs[b].phase, l.phase)).unwrap()).unwrap_or(i);
                    let _ = rl;
                    dmax = dmax.max((r.prog.legs[best].duty - l.duty).abs());
                    pmax = pmax.max(cdist(r.prog.legs[best].phase, l.phase));
                }
            }
            put("rt_duty", dmax, 0.05, &mut worst);
            put("rt_footfall_phase", pmax, 0.05, &mut worst);
            if prog.observed.get("speed_stride").and_then(|v| v.as_bool()).unwrap_or(false) {
                let s_in = prog.speed_h_per_s * prog.period_s;
                put("rt_stride", (r.prog.speed_h_per_s * r.cycle - s_in).abs() / s_in.max(1e-6), 0.10, &mut worst);
            }
            m["round_trip"] = json!({"period_s": r.cycle, "duty": r.prog.legs.iter().map(|l| l.duty).collect::<Vec<_>>(),
                "phase": r.prog.legs.iter().map(|l| l.phase).collect::<Vec<_>>(), "stride_h": r.prog.speed_h_per_s * r.cycle, "flags": r.flags});
        }
        Err(e) => { m["round_trip"] = json!({"error": e}); worst = worst.max(9.0); }
    }
    if let Some(f) = m.get("fit").cloned() {
        put("iou_median", (0.80 - f["iou_median"].as_f64().unwrap_or(0.0)).max(0.0), 0.05, &mut worst);
        put("iou_min", (0.65 - f["iou_min"].as_f64().unwrap_or(0.0)).max(0.0), 0.05, &mut worst);
        if prog.observed.get("bob").and_then(|v| v.as_bool()).unwrap_or(false) { put("bob", f["bob_err"].as_f64().unwrap_or(9.0), 0.15, &mut worst); }
    }
    if let Some(ho) = m.get("held_out").and_then(|v| v.as_array()).cloned() {
        for (i, e) in ho.iter().enumerate() { put(&format!("held_out_{i}"), e["err_frames"].as_f64().unwrap_or(99.0), e["tol_frames"].as_f64().unwrap_or(1.0), &mut worst); }
    }
    let skate = ck["skate_cm"].as_f64().unwrap_or(9.0);
    let seam = ck["seam_cm"].as_f64().unwrap_or(9.0);
    put("skate", skate, 0.3, &mut worst);
    put("seam", seam, 0.01, &mut worst);
    m["terms"] = Value::Object(terms);
    m["worst"] = json!(worst);
    m["within15"] = json!(worst <= 1.0);
    m["checks"] = ck;
    m["field"] = fj;
    m["program_period_s"] = json!(pc.period_s);
    m["input_cycle_s"] = json!(input_cycle);
    m["observed_count"] = json!(prog.observed.values().filter(|v| v.as_bool() == Some(true)).count());
    m["unobserved_count"] = json!(prog.observed.values().filter(|v| v.as_bool() == Some(false)).count());
    if let Some(d) = &dec {
        m["fold"] = d.prog.fold.clone();
        m["events"] = json!(d.events);
        let names: Vec<String> = pc.legs.iter().map(|l| l.name.clone()).collect();
        let progs: Vec<(f64, f64)> = pc.legs.iter().map(|l| (l.phase, l.duty)).collect();
        rows.push(graph::hildebrand(&names, &progs, &d.input_stance, 700, "HILDEBRAND: PROGRAM BLUE, INPUT RED"));
    } else {
        let names: Vec<String> = pc.legs.iter().map(|l| l.name.clone()).collect();
        let progs: Vec<(f64, f64)> = pc.legs.iter().map(|l| (l.phase, l.duty)).collect();
        rows.push(graph::hildebrand(&names, &progs, &[], 700, "HILDEBRAND: PROGRAM"));
        let (gr, _) = fit::model_bins(&{ let mut s = pc.clone(); s.cam = [0.0, 0.1, 1.0, 0.0, 0.0]; s }, nb, g, 0.0);
        let mut r1 = Img::new(8 * (g * 3 + 4), g * 3 + 4, [10, 10, 12]);
        for k in 0..8 { r1.blit(&pack::grid_img(&gr[2 * k], g, g, 3, [110, 200, 235]), (k * (g * 3 + 4)) as i64, 0); }
        rows.insert(0, r1);
    }
    flags.extend(m["round_trip"]["flags"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| format!("round trip: {s}")).collect::<Vec<_>>()).unwrap_or_default());
    if worst > 1.0 { flags.push(format!("ENGINE FLAG: not WITHIN-15 (worst {worst:.2})")); }
    m["flags"] = json!(flags);
    let mut fs = Img::new(fimgs.iter().map(|i| i.w).max().unwrap_or(10), fimgs.iter().map(|i| i.h + 2).sum::<usize>().max(1), [10, 10, 12]);
    let mut y = 0;
    for im in &fimgs { fs.blit(im, 0, y); y += im.h as i64 + 2; }
    rows.push(fs);
    let pw = rows.iter().map(|r| r.w).max().unwrap_or(100);
    let ph: usize = rows.iter().map(|r| r.h + 6).sum::<usize>() + 20;
    let mut pk = Img::new(pw, ph, [10, 10, 12]);
    pk.text(4, 4, 3, &format!("{name} WORST {worst:.2} {}", if worst <= 1.0 { "WITHIN-15" } else { "FLAGGED" }), [240, 220, 120]);
    let mut y = 20i64;
    for r in &rows { pk.blit(r, 0, y); y += r.h as i64 + 6; }
    pk.save(&format!("{out}/pack.png"))?;
    pack::write_json(&format!("{out}/match.json"), &m)?;
    let _ = v3(0.0, 0.0, 0.0);
    Ok(json!({"name": name, "worst": worst, "within15": worst <= 1.0, "terms": m["terms"], "flags": m["flags"], "iou_median": m["fit"]["iou_median"], "iou_min": m["fit"]["iou_min"],
        "period": pc.period_s, "duty": pc.legs.iter().map(|l| l.duty).collect::<Vec<_>>(), "phase": pc.legs.iter().map(|l| l.phase).collect::<Vec<_>>(),
        "observed": m["observed_count"], "unobserved": m["unobserved_count"], "checks": m["checks"]}))
}
