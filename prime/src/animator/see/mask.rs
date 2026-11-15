//! see/mask.rs: the figure's silhouette per frame. A difference map from one of four models (alpha | temporal
//! median with per-frame gain | border-mode colour | agent box with an in-box colour model and NCC box tracking for
//! chase cameras), then hysteresis, morphology (close, open) and the largest component (plus big near parts).
use super::frames::Frames;
use serde_json::{json, Value};

pub struct Masks {
    pub w: usize,
    pub h: usize,
    /// 0/1 per pixel, one per frame
    pub m: Vec<Vec<u8>>,
    /// [x0, y0, x1, y1) of the kept mask, per frame ([0;4] when empty)
    pub bbox: Vec<[usize; 4]>,
    pub area: Vec<usize>,
    pub mode: String,
    /// the tracked agent box per frame (box mode), else the frame
    pub boxes: Vec<[f64; 4]>,
}

impl Masks {
    pub fn at(&self, f: usize, x: usize, y: usize) -> bool { self.m[f][y * self.w + x] != 0 }
    pub fn centroid(&self, f: usize) -> (f64, f64) {
        let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
        let [x0, y0, x1, y1] = self.bbox[f];
        for y in y0..y1 { for x in x0..x1 { if self.at(f, x, y) { sx += x as f64; sy += y as f64; n += 1.0; } } }
        if n > 0.0 { (sx / n, sy / n) } else { (self.w as f64 / 2.0, self.h as f64 / 2.0) }
    }
    pub fn summary(&self) -> Value {
        let mut hts: Vec<usize> = self.bbox.iter().map(|b| b[3] - b[1]).collect();
        hts.sort();
        json!({"mode": self.mode, "n": self.m.len(), "area_min": self.area.iter().min(), "area_max": self.area.iter().max(),
               "height_px_median": hts.get(hts.len() / 2), "empty_frames": self.area.iter().filter(|&&a| a == 0).count()})
    }
}

/// `p.mask = {mode, hi, lo, close, open, box:[x0,y0,x1,y1], search, keep_frac, roi:[x0,y0,x1,y1]}`.
pub fn build(fr: &Frames, p: &Value) -> Result<Masks, String> {
    let q = &p["mask"];
    let mode = q["mode"].as_str().map(|s| s.to_string()).unwrap_or_else(|| if fr.has_alpha { "alpha".into() } else { "median".into() });
    let (w, h, n) = (fr.w, fr.h, fr.n());
    let mut boxes = vec![[0.0, 0.0, w as f64, h as f64]; n];
    let d: Vec<Vec<f32>> = match mode.as_str() {
        "alpha" => fr.rgba.iter().map(|f| f.chunks(4).map(|c| c[3] as f32).collect()).collect(),
        "median" => median_diff(fr),
        "border" => border_diff(fr),
        "box" => {
            let b = q["box"].as_array().ok_or("mask box mode needs box:[x0,y0,x1,y1]")?;
            let b0 = [0, 1, 2, 3].map(|i| b[i].as_f64().unwrap_or(0.0));
            boxes = track_box(fr, b0, q["search"].as_u64().unwrap_or(10) as i64);
            box_diff(fr, &boxes)
        }
        m => return Err(format!("mask mode {m}: alpha | median | border | box")),
    };
    let (dhi, dlo) = match mode.as_str() { "alpha" => (128.0, 64.0), "box" => (170.0, 120.0), _ => (40.0, 20.0) };
    let hi = q["hi"].as_f64().unwrap_or(dhi) as f32;
    let lo = q["lo"].as_f64().unwrap_or(dlo) as f32;
    let rc = q["close"].as_u64().unwrap_or(2) as usize;
    let ro = q["open"].as_u64().unwrap_or(1) as usize;
    let keep_frac = q["keep_frac"].as_f64().unwrap_or(0.25);
    let roi = q["roi"].as_array().map(|r| [0, 1, 2, 3].map(|i| r[i].as_u64().unwrap_or(0) as usize));
    let mut out = Masks { w, h, m: vec![], bbox: vec![], area: vec![], mode: mode.clone(), boxes };
    for f in 0..n {
        let mut df = d[f].clone();
        if let Some([x0, y0, x1, y1]) = roi {
            for y in 0..h { for x in 0..w { if x < x0 || x >= x1 || y < y0 || y >= y1 { df[y * w + x] = 0.0; } } }
        }
        let mut m = hysteresis(&df, w, h, hi, lo);
        if rc > 0 { m = morph(&morph(&m, w, h, rc, true), w, h, rc, false); }
        if ro > 0 { m = morph(&morph(&m, w, h, ro, false), w, h, ro, true); }
        let m = largest(&m, w, h, keep_frac);
        let (mut bb, mut a) = ([w, h, 0, 0], 0);
        for y in 0..h { for x in 0..w { if m[y * w + x] != 0 {
            a += 1; bb[0] = bb[0].min(x); bb[1] = bb[1].min(y); bb[2] = bb[2].max(x + 1); bb[3] = bb[3].max(y + 1);
        } } }
        if a == 0 { bb = [0; 4]; }
        out.m.push(m);
        out.bbox.push(bb);
        out.area.push(a);
    }
    Ok(out)
}

fn median_of(v: &mut [f32]) -> f32 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[v.len() / 2] }

fn median_diff(fr: &Frames) -> Vec<Vec<f32>> {
    let (w, h, n) = (fr.w, fr.h, fr.n());
    let pick: Vec<usize> = if n <= 41 { (0..n).collect() } else { (0..41).map(|k| k * (n - 1) / 40).collect() };
    let mut bg = vec![0f32; w * h * 3];
    let mut col = vec![0f32; pick.len()];
    for i in 0..w * h { for c in 0..3 {
        for (k, &f) in pick.iter().enumerate() { col[k] = fr.rgba[f][i * 4 + c] as f32; }
        bg[i * 3 + c] = median_of(&mut col);
    } }
    (0..n).map(|f| {
        let mut ratios: Vec<f32> = (0..w * h).step_by(7).filter_map(|i| {
            let lb = bg[i * 3] + bg[i * 3 + 1] + bg[i * 3 + 2];
            let li = (0..3).map(|c| fr.rgba[f][i * 4 + c] as f32).sum::<f32>();
            if lb > 60.0 { Some(li / lb) } else { None }
        }).collect();
        let g = if ratios.is_empty() { 1.0 } else { median_of(&mut ratios) };
        (0..w * h).map(|i| (0..3).map(|c| (fr.rgba[f][i * 4 + c] as f32 - g * bg[i * 3 + c]).abs()).fold(0.0, f32::max)).collect()
    }).collect()
}

fn border_diff(fr: &Frames) -> Vec<Vec<f32>> {
    let (w, h) = (fr.w, fr.h);
    let mut hist = std::collections::BTreeMap::<u32, (u32, [f64; 3])>::new();
    let mut add = |p: [u8; 4]| {
        let k = ((p[0] as u32 >> 3) << 10) | ((p[1] as u32 >> 3) << 5) | (p[2] as u32 >> 3);
        let e = hist.entry(k).or_insert((0, [0.0; 3]));
        e.0 += 1;
        for c in 0..3 { e.1[c] += p[c] as f64; }
    };
    for f in (0..fr.n()).step_by(((fr.n() + 15) / 16).max(1)) {
        for x in 0..w { add(fr.px(f, x, 0)); add(fr.px(f, x, h - 1)); }
        for y in 0..h { add(fr.px(f, 0, y)); add(fr.px(f, w - 1, y)); }
    }
    let mut v: Vec<(u32, [f64; 3])> = hist.into_values().collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let total: u32 = v.iter().map(|e| e.0).sum();
    let (mut pal, mut acc) = (vec![], 0);
    for (c, s) in v.iter().take(6) {
        pal.push([s[0] / *c as f64, s[1] / *c as f64, s[2] / *c as f64]);
        acc += c;
        if acc as f64 > 0.9 * total as f64 { break; }
    }
    fr.rgba.iter().map(|f| f.chunks(4).map(|p| {
        pal.iter().map(|q| (0..3).map(|c| (p[c] as f64 - q[c]).abs()).fold(0.0, f64::max)).fold(f64::MAX, f64::min) as f32
    }).collect()).collect()
}

/// NCC box tracking on luma: each frame's box is the previous one shifted by the best NCC offset within +-search.
fn track_box(fr: &Frames, b0: [f64; 4], search: i64) -> Vec<[f64; 4]> {
    let (w, h) = (fr.w as i64, fr.h as i64);
    let mut out = vec![b0];
    let (bw, bh) = ((b0[2] - b0[0]) as i64, (b0[3] - b0[1]) as i64);
    for f in 1..fr.n() {
        let pb = out[f - 1];
        let (px, py) = (pb[0] as i64, pb[1] as i64);
        let tpl: Vec<f64> = (0..bh).flat_map(|y| (0..bw).map(move |x| (x, y)))
            .map(|(x, y)| fr.luma(f - 1, (px + x).clamp(0, w - 1) as usize, (py + y).clamp(0, h - 1) as usize)).collect();
        let tm = tpl.iter().sum::<f64>() / tpl.len() as f64;
        let tv = tpl.iter().map(|v| (v - tm) * (v - tm)).sum::<f64>().sqrt().max(1e-9);
        let (mut best, mut bo) = (f64::MIN, (0, 0));
        for dy in -search..=search { for dx in -search..=search {
            let mut s = vec![0.0; tpl.len()];
            for y in 0..bh { for x in 0..bw {
                s[(y * bw + x) as usize] = fr.luma(f, (px + dx + x).clamp(0, w - 1) as usize, (py + dy + y).clamp(0, h - 1) as usize);
            } }
            let sm = s.iter().sum::<f64>() / s.len() as f64;
            let (mut num, mut sv) = (0.0, 0.0);
            for i in 0..s.len() { num += (s[i] - sm) * (tpl[i] - tm); sv += (s[i] - sm) * (s[i] - sm); }
            let ncc = num / (tv * sv.sqrt().max(1e-9)) - 1e-4 * ((dx * dx + dy * dy) as f64).sqrt();
            if ncc > best { best = ncc; bo = (dx, dy); }
        } }
        out.push([pb[0] + bo.0 as f64, pb[1] + bo.1 as f64, pb[2] + bo.0 as f64, pb[3] + bo.1 as f64]);
    }
    out
}

/// In-box colour model: 4-bit RGB histograms of the box (figure + some ground) against a ring around it (ground
/// only); a pixel scores 255 * P(box colour) / (P(box) + P(ring)).
fn box_diff(fr: &Frames, boxes: &[[f64; 4]]) -> Vec<Vec<f32>> {
    let (w, h) = (fr.w, fr.h);
    let key = |p: [u8; 4]| ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
    (0..fr.n()).map(|f| {
        let b = boxes[f];
        let (bx0, by0, bx1, by1) = (b[0].max(0.0) as usize, b[1].max(0.0) as usize, (b[2] as usize).min(w), (b[3] as usize).min(h));
        let (mx, my) = (((bx1 - bx0) / 2).max(4), ((by1 - by0) / 3).max(4));
        let (rx0, ry0, rx1, ry1) = (bx0.saturating_sub(mx), by0.saturating_sub(my), (bx1 + mx).min(w), (by1 + my).min(h));
        let (mut hb, mut hr) = (vec![1e-3f64; 4096], vec![1e-3f64; 4096]);
        let (mut nb, mut nr) = (0.0f64, 0.0f64);
        for y in ry0..ry1 { for x in rx0..rx1 {
            let k = key(fr.px(f, x, y));
            if x >= bx0 && x < bx1 && y >= by0 && y < by1 { hb[k] += 1.0; nb += 1.0; } else { hr[k] += 1.0; nr += 1.0; }
        } }
        let mut d = vec![0f32; w * h];
        for y in by0..by1 { for x in bx0..bx1 {
            let k = key(fr.px(f, x, y));
            let (pb, pr) = (hb[k] / nb.max(1.0), hr[k] / nr.max(1.0));
            d[y * w + x] = (255.0 * pb / (pb + 2.0 * pr)) as f32;
        } }
        d
    }).collect()
}

pub fn hysteresis(d: &[f32], w: usize, h: usize, hi: f32, lo: f32) -> Vec<u8> {
    let mut m = vec![0u8; w * h];
    let mut st: Vec<usize> = (0..w * h).filter(|&i| d[i] >= hi).collect();
    for &i in &st { m[i] = 1; }
    while let Some(i) = st.pop() {
        let (x, y) = (i % w, i / w);
        for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if nx < w && ny < h { let j = ny * w + nx; if m[j] == 0 && d[j] >= lo { m[j] = 1; st.push(j); } }
        }
    }
    m
}

/// Square dilate (grow=true) or erode of radius r through an integral image.
pub fn morph(m: &[u8], w: usize, h: usize, r: usize, grow: bool) -> Vec<u8> {
    let mut ii = vec![0u32; (w + 1) * (h + 1)];
    for y in 0..h { for x in 0..w {
        ii[(y + 1) * (w + 1) + x + 1] = m[y * w + x] as u32 + ii[y * (w + 1) + x + 1] + ii[(y + 1) * (w + 1) + x] - ii[y * (w + 1) + x];
    } }
    let mut o = vec![0u8; w * h];
    for y in 0..h { for x in 0..w {
        let (x0, y0, x1, y1) = (x.saturating_sub(r), y.saturating_sub(r), (x + r + 1).min(w), (y + r + 1).min(h));
        let s = ii[y1 * (w + 1) + x1] + ii[y0 * (w + 1) + x0] - ii[y0 * (w + 1) + x1] - ii[y1 * (w + 1) + x0];
        let full = ((x1 - x0) * (y1 - y0)) as u32;
        o[y * w + x] = if grow { (s > 0) as u8 } else { (s == full) as u8 };
    } }
    o
}

/// Keep the largest 4-connected component, plus components of >= keep_frac of its area that touch its box.
pub fn largest(m: &[u8], w: usize, h: usize, keep_frac: f64) -> Vec<u8> {
    let mut lab = vec![0u32; w * h];
    let mut comps: Vec<(usize, [usize; 4])> = vec![(0, [0; 4])];
    for s in 0..w * h {
        if m[s] == 0 || lab[s] != 0 { continue; }
        let id = comps.len() as u32;
        let (mut a, mut bb) = (0, [w, h, 0, 0]);
        let mut st = vec![s];
        lab[s] = id;
        while let Some(i) = st.pop() {
            let (x, y) = (i % w, i / w);
            a += 1; bb[0] = bb[0].min(x); bb[1] = bb[1].min(y); bb[2] = bb[2].max(x + 1); bb[3] = bb[3].max(y + 1);
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < w && ny < h { let j = ny * w + nx; if m[j] != 0 && lab[j] == 0 { lab[j] = id; st.push(j); } }
            }
        }
        comps.push((a, bb));
    }
    let Some(big) = (1..comps.len()).max_by_key(|&i| (comps[i].0, usize::MAX - i)) else { return vec![0; w * h] };
    let gb = comps[big].1;
    let (gx, gy) = ((gb[2] - gb[0]) / 5, (gb[3] - gb[1]) / 5);
    let keep: Vec<bool> = comps.iter().enumerate().map(|(i, c)| i == big || (i > 0 && c.0 as f64 >= keep_frac * comps[big].0 as f64
        && c.1[0] + gx >= gb[0] && c.1[2] <= gb[2] + gx && c.1[1] + gy >= gb[1] && c.1[3] <= gb[3] + gy)).collect();
    lab.iter().map(|&l| keep[l as usize] as u8).collect()
}
