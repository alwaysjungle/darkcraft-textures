//! The feed test (RADICAL_C2 3A steps 4, 7, 8, 10): F1-F3 videos, F4 strip, F5 text. Per input: beats from the
//! mask motion energy E(t) (anticipation, wind-up apex, go, contact = the sharpest fall after the E peak, follow,
//! recover end), one engine line-up per key (one fixed camera per input), the agent's picks, a ledger (picks ->
//! victim-relative tip targets, beat frames, measured per-region onsets), two solved clips through the kinematic
//! core (timing "source" and "standard"), the D(t) judge in the input camera, a pack, match.json and an overview.
//! Inputs give keys, beats and firing order only: the core makes every frame.
use super::super::body::*;
use super::super::math::*;
use super::super::solve::{fk, run_with, Solved, FPS};
use super::super::synth::cost::{self, Fit};
use super::super::synth::dt::edt;
use super::super::synth::raster::{self, Look, Raster, View};
use super::exam::feed_rig;
use super::lineup::{self, Mode, Opts};
use serde_json::{json, Value};
use std::path::Path;

const OUT: &str = "D:/WorldPlanner_bench/animator/c2_fighting";
const WORK: usize = 160;
const RV: &str = "D:/Unreal Projects/MyProject 5.8/MountTithe_build/CHARMING_DEMO_ALL/06_Animations/Maya_Creatures_NEW/f01/houdini/ref_video";
const NAMES: [&str; 5] = ["windup", "hold", "strike", "follow", "recover"];

pub struct Input {
    pub rgb: Vec<Vec<u8>>,
    pub mask: Vec<Vec<u8>>,
    pub t: Vec<f64>,
    pub decoder: String,
}

pub fn pool(m: &[u8], s: usize, n: usize) -> Vec<u8> {
    let mut o = vec![0u8; n * n];
    for y in 0..n {
        let (y0, y1) = (y * s / n, ((y + 1) * s / n).max(y * s / n + 1).min(s));
        for x in 0..n {
            let (x0, x1) = (x * s / n, ((x + 1) * s / n).max(x * s / n + 1).min(s));
            let (mut c, mut t) = (0usize, 0usize);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    c += m[yy * s + xx] as usize;
                    t += 1;
                }
            }
            o[y * n + x] = (2 * c >= t.max(1)) as u8;
        }
    }
    o
}

pub fn load(p: &Value) -> Result<Input, String> {
    let fr = super::super::see::frames::load(p)?;
    let mk = super::super::see::mask::build(&fr, p)?;
    let s = fr.w.max(fr.h);
    let (ox, oy) = ((s - fr.w) / 2, (s - fr.h) / 2);
    let (mut rgb, mut mask) = (Vec::new(), Vec::new());
    for i in 0..fr.rgba.len() {
        let mut c = vec![236u8; s * s * 3];
        let mut m = vec![0u8; s * s];
        for y in 0..fr.h {
            for x in 0..fr.w {
                let (si, di) = (y * fr.w + x, (y + oy) * s + x + ox);
                c[di * 3..di * 3 + 3].copy_from_slice(&fr.rgba[i][si * 4..si * 4 + 3]);
                m[di] = mk.m[i][si];
            }
        }
        rgb.push(raster::resample(&c, s, s, WORK * 2, WORK * 2));
        mask.push(pool(&m, s, WORK));
    }
    Ok(Input { rgb, mask, t: fr.t_s.clone(), decoder: fr.decoder.clone() })
}

pub fn energy(mask: &[Vec<u8>]) -> Vec<f64> {
    let n = mask.len();
    let mut e = vec![0.0; n];
    for i in 1..n {
        e[i] = mask[i].iter().zip(&mask[i - 1]).filter(|(a, b)| a != b).count() as f64;
    }
    if n > 1 {
        e[0] = e[1];
    }
    (0..n).map(|i| (e[i.saturating_sub(1)] + 2.0 * e[i] + e[(i + 1).min(n - 1)]) / 4.0).collect()
}

/// Source key frames: apex (wind-up apex / hold), go (strike start), contact, follow end, recover end.
pub fn keys(e: &[f64]) -> [usize; 5] {
    let n = e.len().max(2);
    let first_max = |r: std::ops::Range<usize>| r.max_by(|&a, &b| e[a].total_cmp(&e[b]).then(b.cmp(&a)));
    let pk = first_max(0..e.len()).unwrap_or(0);
    let mx = e[pk].max(1e-9);
    let w1 = if pk > 3 { first_max(0..pk - 2).unwrap_or(0) } else { 0 };
    let apex = if pk > w1 + 1 { (w1..pk).min_by(|&a, &b| e[a].total_cmp(&e[b]).then(a.cmp(&b))).unwrap_or(w1) } else { pk.saturating_sub(1) };
    let go = (apex..=pk).find(|&i| e[i] >= 0.25 * mx).unwrap_or(pk).max(apex + 1).min(n - 1);
    let contact = (pk..(pk + 8).min(n - 1)).min_by(|&a, &b| (e[a + 1] - e[a]).total_cmp(&(e[b + 1] - e[b])).then(a.cmp(&b))).unwrap_or(pk).max(go + 1).min(n - 1);
    let follow = ((contact + 1)..n).find(|&i| e[i] < 0.3 * mx).unwrap_or(n - 1).max(contact + 1).min(n - 1);
    let end = (0..n).rev().find(|&i| e[i] > 0.08 * mx).unwrap_or(n - 1).max(follow).min(n - 1);
    [apex, go, contact, follow, end]
}

fn tip_of(m: &Model, pose: &[(V3, Q)]) -> (V3, V3) {
    let ws = m.segs.len() - 1;
    let (x, q) = pose[ws];
    (x + q.rot(m.tip), x + q.rot(m.grip_r))
}

/// Undirected screen angle (deg) of the weapon read from the mask: PCA of thin pixels far from the thick core.
fn weapon_angle_mask(mask: &[u8], hpx: f64) -> Option<f64> {
    let (w, h) = (WORK, WORK);
    let inv: Vec<u8> = mask.iter().map(|&x| (x == 0) as u8).collect();
    let d = edt(&inv, w, h, 1e9);
    let core = d.iter().cloned().fold(0.0, f64::max);
    let (mut cx, mut cy, mut n) = (0.0, 0.0, 0.0);
    for i in 0..w * h {
        if d[i] >= 0.5 * core {
            cx += (i % w) as f64;
            cy += (i / w) as f64;
            n += 1.0;
        }
    }
    if n == 0.0 {
        return None;
    }
    let (cx, cy) = (cx / n, cy / n);
    let thin = (0.02 * hpx).max(1.5);
    let pts: Vec<(f64, f64)> = (0..w * h)
        .filter(|&i| mask[i] != 0 && d[i] <= thin && ((i % w) as f64 - cx).hypot((i / w) as f64 - cy) > 0.3 * hpx)
        .map(|i| ((i % w) as f64, (i / w) as f64))
        .collect();
    if pts.len() < 6 {
        return None;
    }
    let k = pts.len() as f64;
    let (mx, my) = (pts.iter().map(|p| p.0).sum::<f64>() / k, pts.iter().map(|p| p.1).sum::<f64>() / k);
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for p in &pts {
        sxx += (p.0 - mx).powi(2);
        syy += (p.1 - my).powi(2);
        sxy += (p.0 - mx) * (p.1 - my);
    }
    Some((0.5 * (2.0 * sxy).atan2(sxx - syy)).to_degrees().rem_euclid(180.0))
}

fn adiff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(180.0);
    d.min(180.0 - d)
}

/// The world pose of a clip frame in the input camera (the apex pick's frame).
fn frame_pose(m: &Model, sol: &Solved, i: usize, q0: Q) -> Vec<(V3, Q)> {
    let f = &sol.clip.frames[i.min(sol.clip.frames.len() - 1)];
    fk(m, f.px, f.pq, &f.rel).into_iter().map(|(x, q)| (q0.rot(x), (q0 * q).norm())).collect()
}

/// Clip frame -> source time, beat by beat (the five named beats; anything else maps proportionally).
fn src_time(sol: &Solved, i: usize, bt: &[f64; 6]) -> f64 {
    let nf = sol.clip.frames.len().max(1);
    for (name, a, b) in &sol.clip.beats {
        if i >= *a && i < *b {
            if let Some(k) = NAMES.iter().position(|n| n == name) {
                let u = (i - a) as f64 / (b - a).max(1) as f64;
                return bt[k] + u * (bt[k + 1] - bt[k]);
            }
        }
    }
    bt[0] + (i as f64 / nf as f64) * (bt[5] - bt[0])
}

fn nearest(t: &[f64], x: f64) -> usize {
    (0..t.len()).min_by(|&a, &b| (t[a] - x).abs().total_cmp(&(t[b] - x).abs())).unwrap_or(0)
}

struct Judged {
    d: Vec<f64>,
    pass: f64,
    worst_frames: Vec<usize>,
}

fn judge(m: &Model, inp: &Input, sol: &Solved, q0: Q, v: &View, bt: &[f64; 6], garment: f64) -> Judged {
    let n = sol.clip.frames.len();
    let d: Vec<f64> = super::par_map(n, |i| {
        let si = nearest(&inp.t, src_time(sol, i, bt));
        let fit = Fit::new(&inp.mask[si], WORK, WORK);
        let r = raster::render(m, &frame_pose(m, sol, i, q0), v, &Look { seg_cols: false, robe: None, shade: false }, [0, 0, 0]);
        cost::two_way(&fit, &r.seg, garment)
    });
    let pass = d.iter().filter(|&&x| x <= 0.05).count() as f64 / n.max(1) as f64;
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| d[b].total_cmp(&d[a]).then(a.cmp(&b)));
    // insertion candidates: D over threshold for >= 3 frames in a row, at the argmax (resolution is cycle 3)
    let mut worst = Vec::new();
    for &i in &idx {
        if d[i] <= 0.05 || worst.len() >= 2 {
            break;
        }
        let run = (i.saturating_sub(2)..=(i + 2).min(n - 1)).filter(|&k| d[k] > 0.05).count();
        if run >= 3 && worst.iter().all(|&w: &usize| w.abs_diff(i) > 4) {
            worst.push(i);
        }
    }
    Judged { d, pass, worst_frames: worst }
}

fn plot(r: &mut Raster, y0: usize, hgt: usize, series: &[(&[f64], [u8; 3])], marks: &[usize], n: usize, label: &str) {
    let w = r.w;
    r.rect(0, y0, w, hgt, [248, 248, 248]);
    let mx = series.iter().flat_map(|s| s.0.iter()).cloned().fold(1e-9, f64::max);
    for (s, col) in series {
        for i in 1..s.len() {
            let x = |k: usize| k as f64 * (w as f64 - 1.0) / (s.len().max(2) - 1) as f64;
            let y = |v: f64| y0 as f64 + hgt as f64 - 2.0 - v / mx * (hgt as f64 - 14.0);
            r.line(x(i - 1), y(s[i - 1]), x(i), y(s[i]), 0.8, *col);
        }
    }
    for &k in marks {
        let x = k as f64 * (w as f64 - 1.0) / (n.max(2) - 1) as f64;
        r.rect(x as usize, y0, 1, hgt, [200, 0, 0]);
    }
    r.text(4, y0 + 2, label, 2, [0, 0, 0]);
}

/// One input end to end. `picks`: letters per key (apex, contact, follow, end), default A.
fn run_input(id: &str, src: &Value, verb: &str, picks: &str, robe: bool, m: &Model, en: &Value) -> Result<(Value, Raster), String> {
    let dir = format!("{OUT}/{id}");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let inp = load(src)?;
    let nm = super::super::intent::load_norms(&json!({}));
    let rg = lineup::rig(m);
    let e = energy(&inp.mask);
    let kf = keys(&e);
    let (k_apex, k_go, k_con, k_fol, k_end) = (kf[0], kf[1], kf[2], kf[3], kf[4]);
    let line_keys = [k_apex, k_con, k_fol, k_end];
    // line-ups: the first key fixes the camera for the rest
    let first = lineup::search(&rg, &inp.mask[k_apex], WORK, WORK, &Opts::default());
    let fv = first.modes.first().map(|md| (md.root.view.pitch, md.root.view.scale));
    let mut lus = vec![first];
    for &k in &line_keys[1..] {
        lus.push(lineup::search(&rg, &inp.mask[k], WORK, WORK, &Opts { fix_view: fv, ..Opts::default() }));
    }
    let t = 176;
    let rowh = 14 + t + t / 2;
    let mut sheet = Raster::new(8 * t + 60, 22 + 4 * (rowh + 6), [255, 255, 255]);
    sheet.text(4, 4, &format!("{id} LINE-UP: APEX CONTACT FOLLOW END - PICK A-F OR NONE"), 2, [0, 0, 0]);
    for (r, (lu, &k)) in lus.iter().zip(&line_keys).enumerate() {
        lineup::sheet_row(&mut sheet, 22 + r * (rowh + 6), &format!("K{r} F{k}"), &inp.rgb[k], WORK * 2, WORK, &rg, lu, t);
    }
    raster::write_png(Path::new(&format!("{dir}/lineup.png")), sheet.w, sheet.h, &sheet.rgb)?;
    let letters: Vec<String> = picks.split(',').map(|s| s.trim().to_string()).collect();
    let mut chosen: Vec<Mode> = Vec::new();
    let mut none_keys = Vec::new();
    for (i, lu) in lus.iter().enumerate() {
        let l = letters.get(i).cloned().unwrap_or_else(|| "A".into());
        let mi = lineup::LETTERS.iter().position(|x| x.eq_ignore_ascii_case(&l));
        if mi.is_none() {
            none_keys.push(i);
        }
        let md = lu.modes.get(mi.unwrap_or(0)).or(lu.modes.first()).ok_or("empty line-up")?;
        chosen.push(md.clone());
    }
    // ledger: picks -> targets in the attacker frame (the apex pick faces +Z)
    let q0 = chosen[0].root.pq;
    let v0 = chosen[0].root.view;
    let (r_ax, _, _) = v0.axes();
    let to_att = |md: &Mode| -> (V3, V3) {
        let off = r_ax * ((md.root.view.cx - v0.cx) / v0.scale);
        let (tip, grip) = tip_of(m, &md.pose);
        (q0.conj().rot(tip + off), q0.conj().rot(tip - grip).norm())
    };
    let base = super::super::intent::compile(en, &json!({"verb": verb}), &nm)?;
    let t0 = inp.t[0];
    let bt: [f64; 6] = [0.0, inp.t[k_apex] - t0, inp.t[k_go] - t0, inp.t[k_con] - t0, inp.t[k_fol] - t0, inp.t[k_end] - t0];
    // onsets from region energy inside the strike (go..contact), regions from the contact pick's seg map
    let rr = raster::render(m, &chosen[1].pose, &chosen[1].root.view, &Look { seg_cols: false, robe: None, shade: false }, [0, 0, 0]);
    let groups: [&[u8]; 6] = [&[1], &[0], &[2], &[4], &[5], &[6, 7]];
    let mut onset_t = [f64::NAN; 6];
    for (k, g) in groups.iter().enumerate() {
        let reg: Vec<u8> = rr.seg.iter().map(|&s| (s != 0 && s < 250 && g.contains(&raster::region_of(m, s as usize - 1))) as u8).collect();
        let dd = edt(&reg, WORK, WORK, 1e9);
        let er: Vec<f64> = (k_go.saturating_sub(1)..=k_con)
            .map(|f| if f == 0 { 0.0 } else { (0..WORK * WORK).filter(|&i| dd[i] <= 3.0 && inp.mask[f][i] != inp.mask[f - 1][i]).count() as f64 })
            .collect();
        let pk = er.iter().cloned().fold(0.0, f64::max);
        if pk > 0.0 {
            let j = er.iter().position(|&x| x >= 0.25 * pk).unwrap_or(0);
            onset_t[k] = inp.t[k_go.saturating_sub(1) + j] - t0;
        }
    }
    let onsets: Vec<f64> = (0..6).map(|k| if onset_t[k].is_finite() && onset_t[5].is_finite() { ((onset_t[5] - onset_t[k]) * FPS).max(0.0) } else { (5 - k) as f64 * 1.5 }).collect();
    let hip_before_shoulder = onset_t[1].is_finite() && onset_t[3].is_finite() && onset_t[1] < onset_t[3];
    let make = |timing: &str| -> Result<(Value, Solved, Solved), String> {
        let mut js = base.clone();
        if timing == "source" {
            let secs = [bt[1] - bt[0], bt[2] - bt[1], bt[3] - bt[2], bt[4] - bt[3], bt[5] - bt[4]];
            let have: Vec<String> = js["beats"].as_array().map(|a| a.iter().filter_map(|b| b["name"].as_str().map(String::from)).collect()).unwrap_or_default();
            let direct = NAMES.iter().all(|n| have.iter().filter(|h| h == n).count() == 1) && have.len() == 5;
            let tot_src = bt[5] - bt[0];
            let tot_std: f64 = js["beats"].as_array().map(|a| a.iter().map(|b| b["frames"].as_f64().unwrap_or(1.0)).sum()).unwrap_or(1.0);
            if let Some(a) = js["beats"].as_array_mut() {
                for b in a.iter_mut() {
                    let name = b["name"].as_str().unwrap_or("").to_string();
                    let f = if direct { secs[NAMES.iter().position(|n| *n == name).unwrap_or(0)] * FPS } else { b["frames"].as_f64().unwrap_or(1.0) * tot_src * FPS / tot_std.max(1.0) };
                    b["frames"] = json!((f.round() as i64).max(1));
                }
            }
        }
        if let Some(a) = js["targets"].as_array_mut() {
            for (beat, md) in [("hold", &chosen[0]), ("strike", &chosen[1])] {
                let (tip, dir) = to_att(md);
                match a.iter_mut().find(|x| x["beat"].as_str() == Some(beat)) {
                    Some(x) => {
                        x["weapon_tip"] = json!(tip.arr());
                        x["weapon_dir"] = json!(dir.arr());
                    }
                    None => a.push(json!({"beat": beat, "weapon_tip": tip.arr(), "weapon_dir": dir.arr()})),
                }
            }
        }
        js["onsets"] = json!(onsets);
        js["name"] = json!(format!("{id}_{timing}"));
        let s = super::super::parse_spec(&js, id)?;
        let a = run_with(&s, &nm);
        let b = run_with(&s, &nm);
        Ok((js, a, b))
    };
    let mut timings = serde_json::Map::new();
    let mut pack_rows: Vec<(usize, usize)> = Vec::new();
    let mut d_series: Vec<Vec<f64>> = Vec::new();
    let mut src_sol: Option<Solved> = None;
    let garment = if robe { 6.0 } else { 2.0 };
    for timing in ["source", "standard"] {
        let (js, sol, sol2) = make(timing)?;
        let jd = judge(m, &inp, &sol, q0, &v0, &bt, garment);
        // per key metrics at the clip's beat ends
        let end_of = |name: &str| sol.clip.beats.iter().find(|b| b.0 == name).map(|b| b.2.saturating_sub(1));
        let clip_keys = [end_of("windup").or(end_of("hold")).unwrap_or(0), sol.clip.hit, end_of("follow").unwrap_or(sol.clip.hit), sol.clip.frames.len() - 1];
        let mut rows = Vec::new();
        let mut worst: f64 = 0.0;
        for (ki, (&ck, &sk)) in clip_keys.iter().zip(&line_keys).enumerate() {
            let pose = frame_pose(m, &sol, ck, q0);
            let r = raster::render(m, &pose, &v0, &Look { seg_cols: false, robe: if robe { Some([0.09, 0.2, 0.06]) } else { None }, shade: false }, [0, 0, 0]);
            let fit = Fit::new(&inp.mask[sk], WORK, WORK);
            let iou = cost::iou(&inp.mask[sk], &r.seg);
            let our = r.mask();
            let dour = edt(&our, WORK, WORK, 1e9);
            let mut ext: f64 = 0.0;
            let (tip, grip) = tip_of(m, &pose);
            let mut pts = vec![tip, pose[m.foot[0]].0, pose[m.foot[1]].0];
            for (s, _) in m.segs.iter().enumerate() {
                if m.joints.iter().any(|j| j.child == s && matches!(j.group, Group::Wrist | Group::Neck)) {
                    pts.push(pose[s].0);
                }
            }
            for p in pts {
                let (x, y, _) = v0.project(p);
                let i = (y.clamp(0.0, WORK as f64 - 1.0) as usize) * WORK + x.clamp(0.0, WORK as f64 - 1.0) as usize;
                ext = ext.max(fit.dmask[i] / fit.hpx);
            }
            let bb = fit.bbox;
            for (x, y) in [((bb[0] + bb[2]) / 2, bb[1]), (bb[0], (bb[1] + bb[3]) / 2), (bb[2], (bb[1] + bb[3]) / 2)] {
                let ex = (0..WORK).filter(|&xx| inp.mask[sk][y * WORK + xx] != 0).min_by_key(|&xx| xx.abs_diff(x)).unwrap_or(x);
                let ey = (0..WORK).filter(|&yy| inp.mask[sk][yy * WORK + ex] != 0).min_by_key(|&yy| yy.abs_diff(y)).unwrap_or(y);
                ext = ext.max(dour[ey * WORK + ex] / fit.hpx);
            }
            let (tx, ty, _) = v0.project(tip);
            let (gx, gy, _) = v0.project(grip);
            let ours = (ty - gy).atan2(tx - gx).to_degrees().rem_euclid(180.0);
            let wang = weapon_angle_mask(&inp.mask[sk], fit.hpx).map(|a| adiff(a, ours));
            let st = src_time(&sol, ck, &bt);
            let src_fps = (inp.t.len() as f64 - 1.0) / (inp.t[inp.t.len() - 1] - t0).max(1e-6);
            let terr_frames = (st - (inp.t[sk] - t0)).abs() * src_fps;
            worst = worst.max((1.0 - iou) / 0.15).max(ext / 0.10).max(wang.unwrap_or(0.0) / 12.0);
            let kname = ["apex", "contact", "follow", "end"][ki];
            rows.push(json!({"key": kname, "src_frame": sk, "clip_frame": ck, "iou": iou, "extremity_err_h": ext,
                "weapon_angle_err_deg": wang, "time_err_src_frames": terr_frames, "pick": letters.get(ki), "pick_none": none_keys.contains(&ki)}));
        }
        // timing: each beat boundary vs the input (+-10 % of the beat or +-1 source frame), contact +-1 source frame
        let src_fps = (inp.t.len() as f64 - 1.0) / (inp.t[inp.t.len() - 1] - t0).max(1e-6);
        let mut beat_err = Vec::new();
        let mut bworst: f64 = 0.0;
        for (k, name) in NAMES.iter().enumerate() {
            if let Some(b) = sol.clip.beats.iter().find(|b| b.0 == *name) {
                let ours = b.2 as f64 / FPS;
                let theirs = bt[k + 1];
                let tol = (0.10 * (bt[k + 1] - bt[k])).max(1.0 / src_fps);
                let err = (ours - theirs).abs();
                bworst = bworst.max(err / tol);
                beat_err.push(json!({"beat": name, "clip_end_s": ours, "input_end_s": theirs, "err_s": err, "tol_s": tol}));
            }
        }
        let contact_err = ((sol.clip.hit as f64 / FPS) - bt[3]).abs() * src_fps;
        worst = worst.max(bworst).max(contact_err / 1.0);
        let sc = &sol.checks.score;
        let digest_equal = sol.digest == sol2.digest;
        let fails = sol.checks.fails.clone();
        timings.insert(timing.into(), json!({"keys": rows, "beats": beat_err, "contact_err_src_frames": contact_err, "d_pass": jd.pass,
            "d_insert_candidates": jd.worst_frames, "fromsoft": {"score": sc.score, "bar": sc.bar, "intent": sc.intent, "intent_bar": sc.intent_bar, "fails": fails},
            "digest": sol.digest, "digest_equal_rerun": digest_equal, "worst": worst, "within15": worst <= 1.0 && digest_equal,
            "frames": sol.clip.frames.len(), "fps": FPS}));
        let clip = json!({"name": js["name"], "fps": FPS, "digest": sol.digest, "beats": sol.clip.beats.iter().map(|b| json!([b.0, b.1, b.2])).collect::<Vec<_>>(), "hit": sol.clip.hit,
            "frames": sol.clip.frames.iter().map(|f| json!({"px": f.px.arr(), "pq": f.pq.arr(), "rel": f.rel.iter().map(|q| q.arr()).collect::<Vec<_>>()})).collect::<Vec<_>>(), "spec": js});
        std::fs::write(format!("{dir}/clip_{timing}.json"), serde_json::to_string(&clip).unwrap_or_default()).map_err(|e| e.to_string())?;
        d_series.push(jd.d.clone());
        if timing == "source" {
            pack_rows = clip_keys.iter().cloned().zip(line_keys.iter().cloned()).collect();
            src_sol = Some(sol);
        }
    }
    // BEFORE: the verb compiled from text alone, in the same camera, same judge
    let sb = super::super::parse_spec(&base, verb)?;
    let before = run_with(&sb, &nm);
    let jb = judge(m, &inp, &before, q0, &v0, &bt, garment);
    let sol = src_sol.ok_or("no source clip")?;
    // pack: per key input | overlay | rig in the input camera | side; then E(t) and D(t)
    let tt = 160;
    let mut pack = Raster::new(4 * tt, 16 + 4 * (tt + 14) + 2 * 70, [255, 255, 255]);
    pack.text(4, 3, &format!("{id} INPUT OVERLAY RIG SIDE (TIMING SOURCE)"), 2, [0, 0, 0]);
    for (ri, &(ck, sk)) in pack_rows.iter().enumerate() {
        let y = 16 + ri * (tt + 14);
        let src = raster::resample(&inp.rgb[sk], WORK * 2, WORK * 2, tt, tt);
        pack.blit_rgb(&src, tt, tt, 0, y + 14);
        let pose = frame_pose(m, &sol, ck, q0);
        let vv = lineup::scaled(&v0, tt as f64 / WORK as f64, tt);
        let rig = raster::render(m, &pose, &vv, &Look { seg_cols: true, robe: None, shade: true }, [255, 255, 255]);
        let mut ov = Raster::new(tt, tt, [255, 255, 255]);
        ov.blit_rgb(&src, tt, tt, 0, 0);
        ov.over(&rig, 0, 0, 0.6);
        pack.blit(&ov, tt, y + 14);
        pack.blit(&rig, 2 * tt, y + 14);
        let pts: Vec<V3> = pose.iter().map(|p| p.0).collect();
        let sv = View::frame(tt, tt, v0.yaw + std::f64::consts::FRAC_PI_2, 0.0, &pts, 0.08);
        pack.blit(&raster::render(m, &pose, &sv, &Look { seg_cols: true, robe: None, shade: true }, [236, 236, 236]), 3 * tt, y + 14);
        pack.text(4, y + 2, &format!("{} SRC F{} CLIP F{}", ["APEX", "CONTACT", "FOLLOW", "END"][ri], sk, ck), 2, [0, 0, 120]);
    }
    let yp = 16 + 4 * (tt + 14);
    plot(&mut pack, yp, 66, &[(&e, [40, 40, 40])], &kf, e.len(), "E(T) INPUT, KEYS RED");
    plot(&mut pack, yp + 70, 66, &[(&d_series[0], [200, 60, 30]), (&d_series[1], [40, 90, 200]), (&jb.d, [150, 150, 150])], &[], d_series[0].len(), "D(T) SOURCE STD BEFORE");
    raster::write_png(Path::new(&format!("{dir}/pack.png")), pack.w, pack.h, &pack.rgb)?;
    let ledger = json!({"input": src, "decoder": inp.decoder, "verb": verb, "source_keys": {"apex": k_apex, "go": k_go, "contact": k_con, "follow": k_fol, "end": k_end},
        "beat_bounds_s": bt, "picks": letters, "none_keys": none_keys, "lineup_margins": lus.iter().map(|l| l.margin).collect::<Vec<_>>(),
        "lineup_ms": lus.iter().map(|l| l.ms).collect::<Vec<_>>(), "onset_s": onset_t.iter().map(|x| if x.is_finite() { json!(x) } else { json!(null) }).collect::<Vec<_>>(),
        "onsets_frames_before_wrist": onsets, "hip_onset_before_shoulder": hip_before_shoulder, "robe": robe});
    std::fs::write(format!("{dir}/ledger.json"), serde_json::to_string_pretty(&ledger).unwrap_or_default()).map_err(|e| e.to_string())?;
    let mt = json!({"input": id, "timing": timings, "before_d_pass": jb.pass, "before_fromsoft": before.checks.score.score,
        "flags": {"reading_untrusted_exam_below_85": true, "none_answers": none_keys.len(), "low_margin_keys": lus.iter().filter(|l| l.margin < 0.05).count()},
        "hip_onset_before_shoulder": hip_before_shoulder});
    std::fs::write(format!("{dir}/match.json"), serde_json::to_string_pretty(&mt).unwrap_or_default()).map_err(|e| e.to_string())?;
    // overview row: contact input | overlay | side, plus numbers
    let mut row = Raster::new(4 * tt + 300, tt + 4, [255, 255, 255]);
    row.blit(&pack_crop(&pack, 16 + (tt + 14) + 14, tt), 0, 2);
    let s = &mt["timing"]["source"];
    let sd = &mt["timing"]["standard"];
    let lines = [
        id.to_string(),
        format!("SRC W {:.2} {}", s["worst"].as_f64().unwrap_or(9.9), if s["within15"].as_bool() == Some(true) { "PASS" } else { "FAIL" }),
        format!("STD W {:.2} {}", sd["worst"].as_f64().unwrap_or(9.9), if sd["within15"].as_bool() == Some(true) { "PASS" } else { "FAIL" }),
        format!("IOU C {:.2}", s["keys"][1]["iou"].as_f64().unwrap_or(0.0)),
        format!("DPASS {:.2} BEFORE {:.2}", s["d_pass"].as_f64().unwrap_or(0.0), jb.pass),
        format!("FS {:.2} {:.2}", s["fromsoft"]["score"].as_f64().unwrap_or(0.0), sd["fromsoft"]["score"].as_f64().unwrap_or(0.0)),
    ];
    for (i, l) in lines.iter().enumerate() {
        row.text(4 * tt + 8, 6 + i * 22, l, 2, [0, 0, 0]);
    }
    Ok((mt, row))
}

fn pack_crop(p: &Raster, y: usize, tt: usize) -> Raster {
    let mut r = Raster::new(4 * tt, tt, [255, 255, 255]);
    for yy in 0..tt {
        let s = ((y + yy) * p.w) * 3;
        r.rgb[yy * 4 * tt * 3..(yy + 1) * 4 * tt * 3].copy_from_slice(&p.rgb[s..s + 4 * tt * 3]);
    }
    r
}

/// F5 (text): "delayed overhead slam, half-second held telegraph, drags the mace on recovery".
fn run_text(m: &Model, en: &Value) -> Result<(Value, Raster), String> {
    let dir = format!("{OUT}/F5");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let nm = super::super::intent::load_norms(&json!({}));
    let base = super::super::intent::compile(en, &json!({"verb": "delayed_swing"}), &nm)?;
    let mut timings = serde_json::Map::new();
    let mut rowsrc = None;
    for timing in ["source", "standard"] {
        let mut js = base.clone();
        if timing == "source" {
            if let Some(a) = js["beats"].as_array_mut() {
                for b in a.iter_mut() {
                    if matches!(b["name"].as_str(), Some("hold") | Some("delay")) {
                        b["frames"] = json!((0.5 * FPS).round() as i64);
                    }
                }
            }
        }
        if let Some(a) = js["targets"].as_array_mut() {
            let reach = a.iter().find(|x| x["beat"].as_str() == Some("strike")).and_then(|x| x["weapon_tip"].as_array().cloned()).map(|v| v.iter().filter_map(|x| x.as_f64()).collect::<Vec<_>>()).unwrap_or(vec![0.0, 0.0, 1.2]);
            let drag = json!([reach[0] * 0.7, 0.04 * m.h, reach[2].max(0.6) * 0.8]);
            match a.iter_mut().find(|x| x["beat"].as_str() == Some("recover")) {
                Some(x) => x["weapon_tip"] = drag,
                None => a.push(json!({"beat": "recover", "weapon_tip": drag})),
            }
        }
        js["name"] = json!(format!("F5_{timing}"));
        let s = super::super::parse_spec(&js, "F5")?;
        let sol = run_with(&s, &nm);
        let sol2 = run_with(&s, &nm);
        let hold = sol.clip.beats.iter().filter(|b| b.0 == "hold" || b.0 == "delay").map(|b| (b.2 - b.1) as f64 / FPS).sum::<f64>();
        let poses: Vec<Vec<(V3, Q)>> = sol.clip.frames.iter().map(|f| fk(m, f.px, f.pq, &f.rel)).collect();
        let rec = sol.clip.beats.iter().find(|b| b.0 == "recover").map(|b| (b.1, b.2)).unwrap_or((0, 0));
        let tips: Vec<f64> = (rec.0..rec.1).map(|i| tip_of(m, &poses[i]).0.y).collect();
        let mean_tip = tips.iter().sum::<f64>() / tips.len().max(1) as f64;
        let sc = &sol.checks.score;
        let checks = json!({"hold_s": hold, "hold_ok": hold >= 0.45, "recover_tip_mean_h": mean_tip / m.h, "drag_ok": mean_tip <= 0.1 * m.h, "not_fishing": sc.intent_bar});
        let ok = hold >= 0.45 && mean_tip <= 0.1 * m.h && sc.intent_bar && sol.digest == sol2.digest;
        timings.insert(timing.into(), json!({"intent_checks": checks, "fromsoft": {"score": sc.score, "bar": sc.bar, "intent_bar": sc.intent_bar, "fails": sol.checks.fails.clone()},
            "digest": sol.digest, "digest_equal_rerun": sol.digest == sol2.digest, "within15": ok, "frames": sol.clip.frames.len()}));
        std::fs::write(format!("{dir}/clip_{timing}.json"), serde_json::to_string(&json!({"spec": js, "digest": sol.digest, "beats": sol.clip.beats.iter().map(|b| json!([b.0, b.1, b.2])).collect::<Vec<_>>()})).unwrap_or_default()).map_err(|e| e.to_string())?;
        if timing == "source" {
            let tt = 160;
            let mut row = Raster::new(4 * tt + 300, tt + 4, [255, 255, 255]);
            let picks = [sol.clip.beats.iter().find(|b| b.0 == "hold" || b.0 == "delay").map(|b| b.2 - 1).unwrap_or(0), sol.clip.hit, (rec.0 + rec.1) / 2, sol.clip.frames.len() - 1];
            for (k, &f) in picks.iter().enumerate() {
                let pts: Vec<V3> = poses[f].iter().map(|p| p.0).collect();
                let v = View::frame(tt, tt, if k % 2 == 0 { 0.6 } else { std::f64::consts::FRAC_PI_2 }, 0.1, &pts, 0.08);
                row.blit(&raster::render(m, &poses[f], &v, &Look { seg_cols: true, robe: None, shade: true }, [244, 244, 244]), k * tt, 2);
            }
            let lines = ["F5 TEXT".to_string(), format!("HOLD {:.2}S", hold), format!("REC TIP {:.2}H", mean_tip / m.h), format!("INTENT {}", if sc.intent_bar { "OK" } else { "FISHING" }), format!("FS {:.2}", sc.score)];
            for (i, l) in lines.iter().enumerate() {
                row.text(4 * tt + 8, 6 + i * 22, l, 2, [0, 0, 0]);
            }
            raster::write_png(Path::new(&format!("{dir}/pack.png")), row.w, row.h, &row.rgb)?;
            rowsrc = Some(row);
        }
    }
    let mt = json!({"input": "F5", "text": "delayed overhead slam, half-second held telegraph, drags the mace on recovery", "verb": "delayed_swing", "timing": timings,
        "note": "text has no frames: no IoU/extremity/D(t); the 6-candidate verb x persona line-up per key is not built this cycle"});
    std::fs::write(format!("{dir}/match.json"), serde_json::to_string_pretty(&mt).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok((mt, rowsrc.ok_or("no row")?))
}

/// animator.read.all {picks?: {F1: "A,B,A,A", ...}, only?: ["F1", ...]}: the five feed inputs, then overview.png.
pub fn read_all(p: &Value) -> Result<Value, String> {
    let (m, en) = feed_rig()?;
    let sd = format!("{RV}/seedance_2026-10-25");
    let inputs: Vec<(&str, Value, &str, bool)> = vec![
        ("F1", json!({"path": format!("{sd}/co_f01_atk_overhead_slam.mp4"), "mask": {"mode": "border"}}), "overhead_smash", true),
        ("F2", json!({"path": format!("{sd}/co_f01_atk_low_sweep.mp4"), "mask": {"mode": "border"}}), "horizontal_sweep", true),
        ("F3", json!({"path": format!("{sd}/co_f01_atk_turn_backhand_180.mp4"), "mask": {"mode": "border"}}), "horizontal_sweep", true),
        ("F4", json!({"path": format!("{RV}/sheets/co_f01_atk_flail_combo_2_12.png"), "grid": [6, 2], "fps": 12, "mask": {"mode": "border"}}), "flail_combo", true),
    ];
    let only: Vec<String> = p.get("only").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let mut rows = Vec::new();
    let mut summary = serde_json::Map::new();
    for (id, src, verb, robe) in &inputs {
        if !only.is_empty() && !only.iter().any(|o| o == id) {
            continue;
        }
        let picks = p.get("picks").and_then(|x| x.get(*id)).and_then(|x| x.as_str()).unwrap_or("A,A,A,A");
        match run_input(id, src, verb, picks, *robe, &m, &en) {
            Ok((mt, row)) => {
                summary.insert(id.to_string(), mt);
                rows.push(row);
            }
            Err(e) => {
                summary.insert(id.to_string(), json!({"error": e}));
            }
        }
    }
    if only.is_empty() || only.iter().any(|o| o == "F5") {
        let (mt, row) = run_text(&m, &en)?;
        summary.insert("F5".into(), mt);
        rows.push(row);
    }
    // F4 timing truth (scoring only): the zip clip's E(t) keys
    if let Ok(tr) = load(&json!({"path": format!("{RV}/zip_attack_clips/co_f01_atk_flail_combo_2.mp4"), "mask": {"mode": "border"}})) {
        let k = keys(&energy(&tr.mask));
        let t0 = tr.t[0];
        summary.insert("F4_timing_truth".into(), json!({"keys_s": k.iter().map(|&i| tr.t[i] - t0).collect::<Vec<_>>(), "frames": tr.t.len()}));
    }
    if !rows.is_empty() {
        let w = rows.iter().map(|r| r.w).max().unwrap_or(1);
        let mut ov = Raster::new(w, 20 + rows.iter().map(|r| r.h + 4).sum::<usize>(), [255, 255, 255]);
        ov.text(4, 4, "C2 FIGHTING OVERVIEW: CONTACT KEY INPUT OVERLAY RIG SIDE", 2, [0, 0, 0]);
        let mut y = 20;
        for r in &rows {
            ov.blit(r, 0, y);
            y += r.h + 4;
        }
        raster::write_png(Path::new(&format!("{OUT}/overview.png")), ov.w, ov.h, &ov.rgb)?;
    }
    let out = Value::Object(summary);
    std::fs::write(format!("{OUT}/feed.json"), serde_json::to_string_pretty(&out).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(json!({"ok": true, "overview": format!("{OUT}/overview.png")}))
}
