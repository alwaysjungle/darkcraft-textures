//! The reading exam (RADICAL_C2 3A step 6): 40 poses (the verbs' keys from plan() plus random in-limit poses)
//! rendered in the INPUT's style card (robe cone, palette, backdrop noise, blur on fast frames, weapon morph +-20 %,
//! flare), masked the way an input is masked, and read by the line-up. 20 line-ups go to the agent in 5 sheets of 4;
//! the answer key is sealed (only its sha256 is printed) until exam.answer has recorded the answers. exam.report
//! gives the agent's accuracy, the engine's own top-1 accuracy against the margin, error types (depth flip, L/R
//! swap, facing), the auto-accept margin, the bones that need side tiles, and refuses auto reading below 85 %.
use super::super::body::*;
use super::super::math::*;
use super::super::solve::{fk, plan};
use super::super::synth::raster::{self, Look, Raster, View};
use super::super::synth::style::{self, Card};
use super::lineup::{self, Opts};
use super::sha256;
use serde_json::{json, Value};
use std::path::Path;

const DIR: &str = "D:/WorldPlanner_bench/animator/c2_fighting/exam";
const SRC: usize = 320;
const WORK: usize = 160;

fn dir(p: &Value) -> String {
    p.get("dir").and_then(|v| v.as_str()).unwrap_or(DIR).to_string()
}

/// The feed rig: the hollow enemy's body and weapon (the same mannequin the verbs compile to).
pub fn feed_rig() -> Result<(Model, Value), String> {
    let en = super::super::intent::selftest_enemy();
    let nm = super::super::intent::load_norms(&json!({}));
    let spec = super::super::intent::compile(&en, &json!({"verb": "overhead_smash"}), &nm)?;
    let s = super::super::parse_spec(&spec, "probe")?;
    Ok((mannequin(&s.body, &s.weapon), en))
}

pub fn card_json(c: &Card) -> Value {
    json!({"bg": c.bg, "noise": c.noise, "palette": c.palette, "fig_px": c.fig_px, "outline": c.outline})
}

pub fn card_of(v: &Value) -> Card {
    let mut c = style::default_card();
    let a3 = |x: &Value| -> Option<[f64; 3]> { let a = x.as_array()?; Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?]) };
    if let Some(b) = v.get("bg").and_then(a3) {
        c.bg = b;
    }
    if let Some(n) = v.get("noise").and_then(|x| x.as_f64()) {
        c.noise = n;
    }
    if let Some(p) = v.get("palette").and_then(|x| x.as_array()) {
        let pal: Vec<[f64; 3]> = p.iter().filter_map(a3).collect();
        if !pal.is_empty() {
            c.palette = pal;
        }
    }
    if let Some(f) = v.get("fig_px").and_then(|x| x.as_f64()) {
        c.fig_px = f;
    }
    if let Some(o) = v.get("outline").and_then(|x| x.as_f64()) {
        c.outline = o;
    }
    c
}

/// The input-side mask of a styled image: pixels away from the backdrop colour by more than the noise allows.
pub fn style_mask(rgb: &[u8], w: usize, h: usize, c: &Card) -> Vec<u8> {
    let thr = 3.0 * c.noise + 14.0;
    (0..w * h).map(|i| ((0..3).map(|q| (rgb[i * 3 + q] as f64 - c.bg[q]).abs()).fold(0.0, f64::max) > thr) as u8).collect()
}

/// 2x2 pooling of a mask (a work pixel is set when 2 of its 4 are).
pub fn pool2(m: &[u8], w: usize, h: usize) -> Vec<u8> {
    let (w2, h2) = (w / 2, h / 2);
    (0..w2 * h2).map(|i| {
        let (x, y) = (i % w2 * 2, i / w2 * 2);
        ((m[y * w + x] + m[y * w + x + 1] + m[(y + 1) * w + x] + m[(y + 1) * w + x + 1]) >= 2) as u8
    }).collect()
}

struct Item {
    tag: String,
    px: V3,
    pq: Q,
    rel: Vec<Q>,
    pitch: f64,
    robe: bool,
    blur: bool,
    morph: f64,
    flare: usize,
}

fn items(m: &Model, en: &Value) -> Vec<Item> {
    let nm = super::super::intent::load_norms(&json!({}));
    let mut v: Vec<(String, V3, Q, Vec<Q>)> = Vec::new();
    for verb in super::super::intent::VERBS {
        let Ok(js) = super::super::intent::compile(en, &json!({"verb": verb}), &nm) else { continue };
        let Ok(s) = super::super::parse_spec(&js, verb) else { continue };
        let pl = plan(m, &s);
        for (bi, b) in s.beats.iter().enumerate() {
            if matches!(b.name.as_str(), "hold" | "strike" | "follow") || (b.name == "windup" && !s.beats.iter().any(|x| x.name == "hold")) {
                if let Some(k) = pl.keys.get(bi + 1) {
                    v.push((format!("{verb}:{}", b.name), k.px, k.pq, k.rel.clone()));
                }
            }
        }
    }
    v.truncate(26);
    let pr = super::super::solve::prior(m);
    let mut i = 0u64;
    while v.len() < 40 {
        let rel: Vec<Q> = m.joints.iter().enumerate().map(|(j, jt)| {
            if matches!(jt.group, Group::Grip) {
                return pr[j];
            }
            let ax = v3(style::rnd(77, i * 64 + j as u64 * 3) - 0.5, style::rnd(77, i * 64 + j as u64 * 3 + 1) - 0.5, style::rnd(77, i * 64 + j as u64 * 3 + 2) - 0.5).norm();
            let a = style::rnd(78, i * 64 + j as u64) * 1.6;
            jt.limit.project((pr[j] * Q::axis_angle(ax, a)).norm())
        }).collect();
        v.push((format!("random:{i}"), m.segs[0].rest, Q::ID, rel));
        i += 1;
    }
    v.into_iter().enumerate().map(|(n, (tag, px, pq, rel))| {
        let n64 = n as u64;
        let yaw = Q::yaw(style::rnd(91, n64) * std::f64::consts::TAU);
        Item {
            tag,
            px: yaw.rot(px),
            pq: (yaw * pq).norm(),
            rel,
            pitch: [0.0f64, 5.0, 10.0, 15.0, 20.0][n % 5].to_radians(),
            robe: n % 3 == 0,
            blur: n % 4 == 1,
            morph: (style::rnd(92, n64) - 0.5) * 0.4,
            flare: if n % 5 == 2 { 3 } else { 0 },
        }
    }).collect()
}

/// Render an item in the card's style: (rgb SRC x SRC, truth view).
fn styled(m: &Model, it: &Item, card: &Card, seed: u64) -> (Vec<u8>, View) {
    let pose = fk(m, it.px, it.pq, &it.rel);
    let pts: Vec<V3> = pose.iter().map(|p| p.0).chain(std::iter::once(v3(it.px.x, 0.0, it.px.z))).collect();
    let v = View::frame(SRC, SRC, 0.0, it.pitch, &pts, 0.1);
    let look = Look { seg_cols: false, robe: if it.robe { Some([0.09, 0.2, 0.06]) } else { None }, shade: true };
    let ws = (m.segs.len()) as u8; // the weapon is the last segment: id = index + 1
    let mut subs: Vec<Raster> = Vec::new();
    let nsub = if it.blur { 6 } else { 1 };
    for k in 0..nsub {
        let t = k as f64 / 5.0;
        let rel: Vec<Q> = it.rel.iter().enumerate().map(|(j, q)| {
            if it.blur && matches!(m.joints[j].group, Group::Shoulder | Group::Elbow | Group::Wrist) && m.joints[j].name.ends_with(".R") {
                (*q * Q::axis_angle(V3::X, -0.35 * t)).norm()
            } else {
                *q
            }
        }).collect();
        let ps = fk(m, it.px, it.pq, &rel);
        subs.push(raster::render(m, &ps, &v, &look, [0, 0, 0]));
    }
    let refs: Vec<&Raster> = subs.iter().collect();
    (style::apply(card, &refs, ws, it.morph, it.flare, seed), v)
}

/// Per mode against the truth: (median deg, max deg, depth flips on bones foreshortened > 30 %, facing deg, L/R swap).
fn errors(rg: &lineup::Rig, md: &lineup::Mode, tpose: &[(V3, Q)], tv: &View) -> (f64, f64, usize, f64, bool, Vec<String>) {
    let a = lineup::bone_dirs(rg, &md.pose, &md.root.view);
    let b = lineup::bone_dirs(rg, tpose, tv);
    let mut e: Vec<f64> = a.iter().zip(&b).map(|(x, y)| lineup::ang(*x, *y)).collect();
    let major = lineup::major(rg);
    let mut flips = 0;
    let mut flip_bones = Vec::new();
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        if y.z.abs() > 0.3 && x.z * y.z < 0.0 {
            flips += 1;
            flip_bones.push(lineup::seg_name(rg, major[i]));
        }
    }
    let (fr, fu, ft) = md.root.view.axes();
    let (tr, tu, tt) = tv.axes();
    let fa = md.pose[0].1.rot(V3::Z);
    let fb = tpose[0].1.rot(V3::Z);
    let fdeg = lineup::ang(v3(fa.dot(fr), fa.dot(fu) * 0.0, fa.dot(ft)), v3(fb.dot(tr), fb.dot(tu) * 0.0, fb.dot(tt)));
    // L/R swap: the right arm's bones read closer to the truth's left arm than to its right
    let side = |s: usize| raster::side_of(rg.m, s);
    let (mut same, mut cross) = (0.0, 0.0);
    for (i, &s) in major.iter().enumerate() {
        if side(s) == 0 {
            continue;
        }
        if let Some(k) = major.iter().position(|&o| side(o) == -side(s) && raster::region_of(rg.m, o) == raster::region_of(rg.m, s)) {
            same += lineup::ang(a[i], b[i]);
            cross += lineup::ang(a[i], b[k]);
        }
    }
    e.sort_by(|x, y| x.total_cmp(y));
    (e[e.len() / 2], *e.last().unwrap_or(&0.0), flips, fdeg, cross + 20.0 < same, flip_bones)
}

/// animator.exam.build {dir?, card?, style_from?: {path, mask, ...}, seed?}
pub fn build(p: &Value) -> Result<Value, String> {
    let d = dir(p);
    let (m, en) = feed_rig()?;
    let rg = lineup::rig(&m);
    let card = match p.get("style_from") {
        Some(sf) => {
            let fr = super::super::see::frames::load(sf)?;
            let mk = super::super::see::mask::build(&fr, sf)?;
            let step = (fr.n() / 12).max(1);
            let pairs: Vec<(&[u8], &[u8])> = (0..fr.n()).step_by(step).map(|i| (fr.rgba[i].as_slice(), mk.m[i].as_slice())).collect();
            style::card_from(&pairs, fr.w, fr.h, 4, 4)
        }
        None => card_of(p.get("card").unwrap_or(&Value::Null)),
    };
    // the card's figure size is measured on the input frame; the exam's figure is ~0.75 x SRC tall
    let its = items(&m, &en);
    let seed = p.get("seed").and_then(|v| v.as_u64()).unwrap_or(2026);
    let results: Vec<(Vec<u8>, View, lineup::Lineup)> = its
        .iter()
        .enumerate()
        .map(|(n, it)| {
            let (rgb, tv) = styled(&m, it, &card, seed + n as u64);
            let mk = pool2(&style_mask(&rgb, SRC, SRC, &card), SRC, SRC);
            let lu = lineup::search(&rg, &mk, WORK, WORK, &Opts::default());
            (rgb, tv, lu)
        })
        .collect();
    let mut key = Vec::new();
    let mut public = Vec::new();
    for (n, (it, (_, tv, lu))) in its.iter().zip(&results).enumerate() {
        let tv_work = lineup::scaled(tv, WORK as f64 / SRC as f64, WORK);
        let tpose = fk(&m, it.px, it.pq, &it.rel);
        let errs: Vec<_> = lu.modes.iter().map(|md| errors(&rg, md, &tpose, &tv_work)).collect();
        let means: Vec<f64> = errs.iter().map(|e| e.0).collect();
        let best = means.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map(|x| x.0);
        let ans = match best {
            Some(b) if errs[b].0 <= 25.0 => lineup::LETTERS[b].to_string(),
            _ => "none".to_string(),
        };
        key.push(json!({"n": n, "tag": it.tag, "answer": ans, "robe": it.robe, "blur": it.blur, "morph": it.morph, "flare": it.flare,
            "modes": errs.iter().map(|e| json!({"median": e.0, "max": e.1, "flips": e.2, "facing": e.3, "lr_swap": e.4, "flip_bones": e.5})).collect::<Vec<_>>()}));
        public.push(json!({"n": n, "lineup": n % 2 == 0, "margin": lu.margin, "modes": lu.modes.len(), "ms": lu.ms, "costs": lu.modes.iter().map(|x| x.cost).collect::<Vec<_>>()}));
    }
    // 20 line-ups (even items) in 5 sheets of 4 rows
    let t = 176usize;
    let mut sheets = Vec::new();
    let shown: Vec<usize> = (0..its.len()).filter(|n| n % 2 == 0).collect();
    for (si, chunk) in shown.chunks(4).enumerate() {
        let rowh = 14 + t + t / 2;
        let mut sheet = Raster::new(8 * t + 60, 22 + chunk.len() * (rowh + 6), [255, 255, 255]);
        sheet.text(4, 4, &format!("EXAM SHEET {} - PICK A-F OR NONE PER ROW", si + 1), 2, [0, 0, 0]);
        for (ri, &n) in chunk.iter().enumerate() {
            let (rgb, _, lu) = &results[n];
            lineup::sheet_row(&mut sheet, 22 + ri * (rowh + 6), &format!("Q{:02}", n), rgb, SRC, WORK, &rg, lu, t);
        }
        let path = format!("{d}/exam_sheet_{}.png", si + 1);
        raster::write_png(Path::new(&path), sheet.w, sheet.h, &sheet.rgb)?;
        sheets.push(path);
    }
    let key_s = serde_json::to_string(&json!({"key": key})).map_err(|e| e.to_string())?;
    let sealed = format!("{d}/sealed/exam_key.json");
    std::fs::create_dir_all(format!("{d}/sealed")).map_err(|e| e.to_string())?;
    std::fs::write(&sealed, &key_s).map_err(|e| e.to_string())?;
    let sha = sha256(key_s.as_bytes());
    let out = json!({"style": card_json(&card), "items": public, "sheets": sheets, "key_sha256": sha, "shown": shown,
        "ms_per_lineup": results.iter().map(|r| r.2.ms).sum::<f64>() / results.len().max(1) as f64});
    std::fs::write(format!("{d}/exam_public.json"), serde_json::to_string_pretty(&out).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(json!({"sheets": out["sheets"], "key_sha256": sha, "ms_per_lineup": out["ms_per_lineup"], "style": out["style"]}))
}

/// animator.exam.answer {answers: "A,C,none,..." (one per shown line-up, in order)}
pub fn answer(p: &Value) -> Result<Value, String> {
    let d = dir(p);
    let a = p.get("answers").and_then(|v| v.as_str()).ok_or("answers: a comma list")?;
    let v: Vec<String> = a.split(',').map(|s| s.trim().to_string()).collect();
    let path = format!("{d}/exam_answers.json");
    if Path::new(&path).exists() {
        return Err("answers already recorded".into());
    }
    std::fs::write(&path, serde_json::to_string(&json!({"answers": v})).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(json!({"recorded": v.len(), "path": path}))
}

/// animator.exam.report: reads the sealed key only once answers exist.
pub fn report(p: &Value) -> Result<Value, String> {
    let d = dir(p);
    let ans: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d}/exam_answers.json")).map_err(|_| "no answers recorded: the key stays sealed")?).map_err(|e| e.to_string())?;
    let key_s = std::fs::read_to_string(format!("{d}/sealed/exam_key.json")).map_err(|e| e.to_string())?;
    let key: Value = serde_json::from_str(&key_s).map_err(|e| e.to_string())?;
    let pubj: Value = serde_json::from_str(&std::fs::read_to_string(format!("{d}/exam_public.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let keys = key["key"].as_array().cloned().unwrap_or_default();
    let shown: Vec<usize> = pubj["shown"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|v| v as usize)).collect()).unwrap_or_default();
    let answers: Vec<String> = ans["answers"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
    let mut rows = Vec::new();
    let (mut ok, mut flips, mut lr, mut facing) = (0usize, 0usize, 0usize, 0usize);
    let mut bar_med = Vec::new();
    let mut bar_max = Vec::new();
    let mut side_bones: Vec<String> = Vec::new();
    for (i, &n) in shown.iter().enumerate() {
        let k = &keys[n];
        let truth = k["answer"].as_str().unwrap_or("none");
        let a = answers.get(i).map(|s| s.as_str()).unwrap_or("?");
        let good = a.eq_ignore_ascii_case(truth);
        ok += good as usize;
        let mi = lineup::LETTERS.iter().position(|l| l.eq_ignore_ascii_case(a));
        let mut note = String::new();
        if let Some(mi) = mi {
            if let Some(md) = k["modes"].get(mi) {
                bar_med.push(md["median"].as_f64().unwrap_or(180.0));
                bar_max.push(md["max"].as_f64().unwrap_or(180.0));
                let f = md["flips"].as_u64().unwrap_or(0) as usize;
                flips += (f > 0) as usize;
                if md["lr_swap"].as_bool().unwrap_or(false) {
                    lr += 1;
                    note.push_str("lr_swap ");
                }
                if md["facing"].as_f64().unwrap_or(0.0) > 45.0 {
                    facing += 1;
                    note.push_str("facing ");
                }
                for b in md["flip_bones"].as_array().cloned().unwrap_or_default() {
                    let b = b.as_str().unwrap_or("").to_string();
                    note.push_str(&format!("flip:{b} "));
                    if !side_bones.contains(&b) {
                        side_bones.push(b);
                    }
                }
            }
        }
        rows.push(json!({"q": n, "tag": k["tag"], "answer": a, "key": truth, "correct": good, "robe": k["robe"], "blur": k["blur"], "note": note.trim()}));
    }
    // the engine's own top-1 over all 40, against its margin
    let items = pubj["items"].as_array().cloned().unwrap_or_default();
    let mut auto: Vec<(f64, bool)> = keys.iter().zip(&items).map(|(k, it)| (it["margin"].as_f64().unwrap_or(0.0), k["answer"].as_str() == Some("A"))).collect();
    let auto_acc = auto.iter().filter(|x| x.1).count() as f64 / auto.len().max(1) as f64;
    auto.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut accept = f64::INFINITY;
    let (mut c, mut n) = (0usize, 0usize);
    for (mg, g) in &auto {
        n += 1;
        c += *g as usize;
        if c as f64 / n as f64 >= 0.98 {
            accept = *mg;
        }
    }
    let acc = ok as f64 / shown.len().max(1) as f64;
    let med = |v: &mut Vec<f64>| { v.sort_by(|a, b| a.total_cmp(b)); v.get(v.len() / 2).copied().unwrap_or(f64::NAN) };
    let none_keys = shown.iter().filter(|&&n| keys[n]["answer"].as_str() == Some("none")).count();
    let out = json!({"style": "seedance (card from F1)", "lineups": shown.len(), "agent_accuracy": acc, "agent_correct": ok,
        "none_in_key": none_keys, "engine_top1_accuracy_40": auto_acc,
        "auto_accept_margin": if accept.is_finite() { json!(accept) } else { json!(null) },
        "errors_in_agent_picks": {"depth_flip_rows": flips, "lr_swap_rows": lr, "facing_rows": facing},
        "picked_median_bone_deg": med(&mut bar_med.clone()), "picked_max_bone_deg_median": med(&mut bar_max.clone()),
        "bones_needing_side_tiles": side_bones, "bar_90": acc >= 0.9, "auto_read_allowed": acc >= 0.85, "rows": rows,
        "key_sha256_check": sha256(key_s.as_bytes())});
    std::fs::write(format!("{d}/exam.json"), serde_json::to_string_pretty(&out).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(json!({"agent_accuracy": acc, "engine_top1_accuracy_40": auto_acc, "auto_accept_margin": out["auto_accept_margin"], "errors": out["errors_in_agent_picks"], "picked_median_bone_deg": out["picked_median_bone_deg"], "bones_needing_side_tiles": out["bones_needing_side_tiles"], "auto_read_allowed": out["auto_read_allowed"]}))
}
