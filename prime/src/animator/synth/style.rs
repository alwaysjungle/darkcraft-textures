//! Style cards: measure an input's look (backdrop, noise, Lab k-means palette, figure px, outline, blur) and apply
//! it to our renders (palette by shade rank, backdrop noise, outline, pixelate, 4-8 sub-frame blur, weapon morph
//! +-20 %, flare blobs), so an exam shows our poses the way the input shows its figure. Deterministic (seeded hash).
use super::cost::{bbox, edges};
use super::dt::edt;
use super::raster::Raster;

#[derive(Clone, Debug)]
pub struct Card {
    pub bg: [f64; 3],
    pub noise: f64,
    /// figure colours sorted dark to light
    pub palette: Vec<[f64; 3]>,
    pub fig_px: f64,
    /// edge lightness / interior lightness (< 0.85 reads as a dark outline)
    pub outline: f64,
    pub blur_px: f64,
}

pub fn hash(seed: u64, i: u64) -> u64 {
    let mut z = seed ^ i.wrapping_mul(0x9e3779b97f4a7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

pub fn rnd(seed: u64, i: u64) -> f64 {
    (hash(seed, i) >> 11) as f64 / (1u64 << 53) as f64
}

fn lin(c: f64) -> f64 {
    let c = c / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn lab(c: [f64; 3]) -> [f64; 3] {
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

pub fn default_card() -> Card {
    Card { bg: [255.0; 3], noise: 2.0, palette: vec![[40.0, 38.0, 36.0], [92.0, 86.0, 80.0], [150.0, 140.0, 128.0], [205.0, 196.0, 184.0]], fig_px: 300.0, outline: 1.0, blur_px: 0.5 }
}

/// Build a card from (pixels, mask) frames of w x h, `bpp` bytes per pixel (3 rgb or 4 rgba), `k` palette colours.
pub fn card_from(frames: &[(&[u8], &[u8])], w: usize, h: usize, bpp: usize, k: usize) -> Card {
    let mut ch: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut fig: Vec<([f64; 3], [f64; 3])> = Vec::new();
    let mut heights = Vec::new();
    let (mut le, mut ne, mut li, mut ni) = (0.0, 0usize, 0.0, 0usize);
    let px = |p: &[u8], i: usize| [p[i * bpp] as f64, p[i * bpp + 1] as f64, p[i * bpp + 2] as f64];
    for (pix, mask) in frames {
        let bb = bbox(mask, w, h);
        if bb[3] > bb[1] {
            heights.push((bb[3] - bb[1]) as f64);
        }
        let e = edges(mask, w, h);
        for i in (0..w * h).step_by(5) {
            let c = px(pix, i);
            if mask[i] == 0 {
                for q in 0..3 {
                    ch[q].push(pix[i * bpp + q]);
                }
            } else {
                let l = lab(c);
                fig.push((c, l));
                if e[i] != 0 {
                    le += l[0];
                    ne += 1;
                } else {
                    li += l[0];
                    ni += 1;
                }
            }
        }
    }
    let med = |v: &mut Vec<u8>| {
        if v.is_empty() {
            return 255.0;
        }
        v.sort_unstable();
        v[v.len() / 2] as f64
    };
    let bg = [med(&mut ch[0]), med(&mut ch[1]), med(&mut ch[2])];
    let mut noise = 0.0;
    let nb = ch[0].len().max(1);
    for i in 0..ch[0].len() {
        noise += (0..3).map(|q| (ch[q][i] as f64 - bg[q]).abs()).sum::<f64>() / 3.0;
    }
    noise = noise / nb as f64 * 1.25;
    heights.sort_by(|a, b| a.total_cmp(b));
    let fig_px = heights.get(heights.len() / 2).copied().unwrap_or(h as f64 * 0.6);
    // k-means in Lab, centres seeded at lightness quantiles, 10 rounds; palette = mean rgb per cluster
    let mut palette = default_card().palette;
    if fig.len() >= k * 4 {
        let mut ls: Vec<f64> = fig.iter().map(|f| f.1[0]).collect();
        ls.sort_by(|a, b| a.total_cmp(b));
        let mut cen: Vec<[f64; 3]> = (0..k).map(|j| [ls[(j * 2 + 1) * ls.len() / (2 * k)], 0.0, 0.0]).collect();
        let mut asg = vec![0usize; fig.len()];
        for _ in 0..10 {
            for (n, f) in fig.iter().enumerate() {
                let mut best = (f64::MAX, 0);
                for (j, c) in cen.iter().enumerate() {
                    let d = (f.1[0] - c[0]).powi(2) + (f.1[1] - c[1]).powi(2) + (f.1[2] - c[2]).powi(2);
                    if d < best.0 {
                        best = (d, j);
                    }
                }
                asg[n] = best.1;
            }
            let mut s = vec![[0.0f64; 4]; k];
            for (n, f) in fig.iter().enumerate() {
                let a = &mut s[asg[n]];
                a[0] += f.1[0];
                a[1] += f.1[1];
                a[2] += f.1[2];
                a[3] += 1.0;
            }
            for j in 0..k {
                if s[j][3] > 0.0 {
                    cen[j] = [s[j][0] / s[j][3], s[j][1] / s[j][3], s[j][2] / s[j][3]];
                }
            }
        }
        let mut cols: Vec<(f64, [f64; 3])> = (0..k)
            .map(|j| {
                let (mut c, mut n) = ([0.0f64; 3], 0.0);
                for (i, f) in fig.iter().enumerate() {
                    if asg[i] == j {
                        c[0] += f.0[0];
                        c[1] += f.0[1];
                        c[2] += f.0[2];
                        n += 1.0;
                    }
                }
                (cen[j][0], if n > 0.0 { [c[0] / n, c[1] / n, c[2] / n] } else { [128.0; 3] })
            })
            .collect();
        cols.sort_by(|a, b| a.0.total_cmp(&b.0));
        palette = cols.into_iter().map(|c| c.1).collect();
    }
    let outline = if ne > 0 && ni > 0 && li > 0.0 { (le / ne as f64) / (li / ni as f64) } else { 1.0 };
    Card { bg, noise, palette, fig_px, outline, blur_px: 0.0 }
}

/// Paint a styled frame from 1..8 sub-frame renders (more than one = motion blur). Renders must be drawn with white
/// shaded segments (Look { seg_cols: false, shade: true }). The weapon segment `weapon_id` grows or shrinks by
/// `morph` (-0.2..0.2 of its head size) and gets `flare` blobs.
pub fn apply(card: &Card, subs: &[&Raster], weapon_id: u8, morph: f64, flare: usize, seed: u64) -> Vec<u8> {
    let (w, h) = (subs[0].w, subs[0].h);
    let n = subs.len() as f64;
    let k = card.palette.len().max(1);
    let mut acc = vec![0.0f64; w * h * 3];
    let mut cov = vec![0u8; w * h];
    let bb0 = bbox(&subs[0].seg, w, h);
    let fig_h = ((bb0[3] as f64 - bb0[1] as f64) + 1.0).max(8.0);
    let mut weapon_px: Vec<usize> = Vec::new();
    for r in subs {
        let mut seg = r.seg.clone();
        let mut lum: Vec<f64> = (0..w * h).map(|i| r.rgb[i * 3 + 1] as f64 / 255.0).collect();
        if morph.abs() > 1e-6 {
            let rad = morph.abs() * 0.1 * fig_h;
            if morph > 0.0 {
                let wm: Vec<u8> = seg.iter().map(|&s| (s == weapon_id) as u8).collect();
                let d = edt(&wm, w, h, 1e9);
                for i in 0..w * h {
                    if seg[i] == 0 && d[i] <= rad {
                        seg[i] = weapon_id;
                        lum[i] = 0.7;
                    }
                }
            } else {
                let nm: Vec<u8> = seg.iter().map(|&s| (s != weapon_id) as u8).collect();
                let d = edt(&nm, w, h, 1e9);
                for i in 0..w * h {
                    if seg[i] == weapon_id && d[i] <= rad {
                        seg[i] = 0;
                    }
                }
            }
        }
        for i in 0..w * h {
            let c = if seg[i] != 0 {
                cov[i] = 1;
                if seg[i] == weapon_id {
                    weapon_px.push(i);
                }
                let t = ((lum[i] - 0.5) * 2.0).clamp(0.0, 0.999);
                card.palette[((t * k as f64) as usize).min(k - 1)]
            } else {
                card.bg
            };
            for q in 0..3 {
                acc[i * 3 + q] += c[q] / n;
            }
        }
    }
    if card.outline < 0.85 {
        let e = edges(&cov, w, h);
        for i in 0..w * h {
            if e[i] != 0 {
                for q in 0..3 {
                    acc[i * 3 + q] *= card.outline;
                }
            }
        }
    }
    let mid = card.palette[k / 2];
    for f in 0..flare {
        if weapon_px.is_empty() {
            break;
        }
        let p = weapon_px[(hash(seed, 1000 + f as u64) % weapon_px.len() as u64) as usize];
        let (cx, cy) = ((p % w) as f64 + (rnd(seed, 2000 + f as u64) - 0.5) * 0.16 * fig_h, (p / w) as f64 + (rnd(seed, 3000 + f as u64) - 0.5) * 0.16 * fig_h);
        let r = (0.02 + 0.04 * rnd(seed, 4000 + f as u64)) * fig_h;
        for y in ((cy - r).max(0.0) as usize)..((cy + r).min(h as f64 - 1.0).max(0.0) as usize) {
            for x in ((cx - r).max(0.0) as usize)..((cx + r).min(w as f64 - 1.0).max(0.0) as usize) {
                if (x as f64 - cx).powi(2) + (y as f64 - cy).powi(2) <= r * r {
                    let i = y * w + x;
                    for q in 0..3 {
                        acc[i * 3 + q] = acc[i * 3 + q] * 0.5 + mid[q] * 0.5;
                    }
                }
            }
        }
    }
    let mut out: Vec<u8> = (0..w * h * 3)
        .map(|j| {
            let u = rnd(seed, j as u64) + rnd(seed ^ 0x55, j as u64) - 1.0;
            (acc[j] + u * card.noise * 1.2).round().clamp(0.0, 255.0) as u8
        })
        .collect();
    if card.fig_px < 0.6 * fig_h {
        let f = (card.fig_px / fig_h).max(0.05);
        let (dw, dh) = (((w as f64) * f).round().max(1.0) as usize, ((h as f64) * f).round().max(1.0) as usize);
        let small = super::raster::resample(&out, w, h, dw, dh);
        out = super::raster::resample(&small, dw, dh, w, h);
    }
    out
}
