//! Target matching (round C3, `look.compare`): an in-engine shot from a camera matched to a target
//! frame, set beside the target, with numbers that say where they differ: SSIM of the luminance,
//! edge density (Sobel), value and saturation histograms and their overlap, and a structure map
//! (edge images side by side). Writes `<out>/<name>_side.png` (target | render over their edge
//! maps) and `<out>/<name>_metrics.json`. The numbers guide a pass; they never pass a scene alone:
//! the rubric (tools/target_match/rubric.json) is scored by eye, light last.
use image::{imageops, GrayImage, Luma, Rgb, RgbImage};
use serde_json::{json, Value};

const W: u32 = 768;

fn lum(p: &Rgb<u8>) -> f32 {
    (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0
}

fn hsv_sv(p: &Rgb<u8>) -> (f32, f32) {
    let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    (if mx > 1e-4 { (mx - mn) / mx } else { 0.0 }, mx)
}

/// Mean SSIM over 8x8 windows (stride 4) of two luminance images of the same size.
fn ssim(a: &[f32], b: &[f32], w: usize, h: usize) -> f32 {
    let (c1, c2) = (0.01f32 * 0.01, 0.03f32 * 0.03);
    let (mut acc, mut n) = (0.0f64, 0u32);
    let mut y = 0;
    while y + 8 <= h {
        let mut x = 0;
        while x + 8 <= w {
            let (mut ma, mut mb) = (0.0, 0.0);
            for j in 0..8 {
                for i in 0..8 {
                    ma += a[(y + j) * w + x + i];
                    mb += b[(y + j) * w + x + i];
                }
            }
            ma /= 64.0;
            mb /= 64.0;
            let (mut va, mut vb, mut cv) = (0.0, 0.0, 0.0);
            for j in 0..8 {
                for i in 0..8 {
                    let (da, db) = (a[(y + j) * w + x + i] - ma, b[(y + j) * w + x + i] - mb);
                    va += da * da;
                    vb += db * db;
                    cv += da * db;
                }
            }
            va /= 63.0;
            vb /= 63.0;
            cv /= 63.0;
            acc += (((2.0 * ma * mb + c1) * (2.0 * cv + c2)) / ((ma * ma + mb * mb + c1) * (va + vb + c2))) as f64;
            n += 1;
            x += 4;
        }
        y += 4;
    }
    (acc / n.max(1) as f64) as f32
}

/// Sobel magnitude (0..~1) per pixel.
fn edges(l: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut e = vec![0.0; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let p = |dx: i32, dy: i32| l[(y as i32 + dy) as usize * w + (x as i32 + dx) as usize];
            let gx = p(1, -1) + 2.0 * p(1, 0) + p(1, 1) - p(-1, -1) - 2.0 * p(-1, 0) - p(-1, 1);
            let gy = p(-1, 1) + 2.0 * p(0, 1) + p(1, 1) - p(-1, -1) - 2.0 * p(0, -1) - p(1, -1);
            e[y * w + x] = (gx * gx + gy * gy).sqrt() * 0.25;
        }
    }
    e
}

fn hist(v: &[f32], bins: usize) -> Vec<f32> {
    let mut h = vec![0.0; bins];
    for &x in v {
        h[((x * bins as f32) as usize).min(bins - 1)] += 1.0;
    }
    let n = v.len().max(1) as f32;
    h.iter().map(|c| c / n).collect()
}

fn overlap(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x.min(*y)).sum()
}

fn r3(x: f32) -> f32 {
    (x * 1000.0).round() / 1000.0
}

/// Compares a render with its target; writes the side-by-side and the metrics (see module doc).
pub fn compare(target: &str, shot: &str, out: &str, name: &str) -> Result<Value, String> {
    let t = image::open(target).map_err(|e| format!("{target}: {e}"))?.to_rgb8();
    let s = image::open(shot).map_err(|e| format!("{shot}: {e}"))?.to_rgb8();
    let h = ((W as f32) * t.height() as f32 / t.width() as f32).round() as u32;
    let t = imageops::resize(&t, W, h, imageops::FilterType::Triangle);
    let s = imageops::resize(&s, W, h, imageops::FilterType::Triangle);
    let (w, hh) = (W as usize, h as usize);
    let lt: Vec<f32> = t.pixels().map(lum).collect();
    let ls: Vec<f32> = s.pixels().map(lum).collect();
    let (et, es) = (edges(&lt, w, hh), edges(&ls, w, hh));
    let dens = |e: &[f32]| e.iter().filter(|&&x| x > 0.12).count() as f32 / e.len() as f32;
    let svt: Vec<(f32, f32)> = t.pixels().map(hsv_sv).collect();
    let svs: Vec<(f32, f32)> = s.pixels().map(hsv_sv).collect();
    let (st, vt): (Vec<f32>, Vec<f32>) = svt.iter().copied().unzip();
    let (ss, vs): (Vec<f32>, Vec<f32>) = svs.iter().copied().unzip();
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    let (hvt, hvs, hst, hss) = (hist(&vt, 16), hist(&vs, 16), hist(&st, 16), hist(&ss, 16));
    // structure: SSIM of the edge maps (where the forms and their silhouettes sit)
    let structure = ssim(&et, &es, w, hh);
    let m = json!({
        "target": target, "render": shot,
        "ssim": r3(ssim(&lt, &ls, w, hh)),
        "structure_ssim": r3(structure),
        "edge_density": {"target": r3(dens(&et)), "render": r3(dens(&es))},
        "value_mean": {"target": r3(mean(&vt)), "render": r3(mean(&vs))},
        "saturation_mean": {"target": r3(mean(&st)), "render": r3(mean(&ss))},
        "value_hist_overlap": r3(overlap(&hvt, &hvs)),
        "saturation_hist_overlap": r3(overlap(&hst, &hss)),
        "value_hist": {"target": hvt.iter().map(|x| r3(*x)).collect::<Vec<_>>(), "render": hvs.iter().map(|x| r3(*x)).collect::<Vec<_>>()},
        "note": "numbers guide the pass; the rubric decides (tools/target_match/rubric.json), light graded last"
    });
    // side by side: target | render, their edge maps below
    let gap = 6;
    let mut img = RgbImage::from_pixel(2 * W + gap, 2 * h + gap, Rgb([24, 24, 24]));
    imageops::replace(&mut img, &t, 0, 0);
    imageops::replace(&mut img, &s, (W + gap) as i64, 0);
    let to_img = |e: &[f32]| -> RgbImage {
        let g = GrayImage::from_fn(W, h, |x, y| Luma([((e[y as usize * w + x as usize] * 2.0).min(1.0) * 255.0) as u8]));
        image::DynamicImage::ImageLuma8(g).to_rgb8()
    };
    imageops::replace(&mut img, &to_img(&et), 0, (h + gap) as i64);
    imageops::replace(&mut img, &to_img(&es), (W + gap) as i64, (h + gap) as i64);
    std::fs::create_dir_all(out).map_err(|e| format!("{out}: {e}"))?;
    let side = format!("{out}/{name}_side.png");
    img.save(&side).map_err(|e| format!("{side}: {e}"))?;
    let mut m = m;
    m["side"] = json!(side);
    let mp = format!("{out}/{name}_metrics.json");
    std::fs::write(&mp, serde_json::to_string_pretty(&m).unwrap_or_default()).map_err(|e| format!("{mp}: {e}"))?;
    m["metrics"] = json!(mp);
    Ok(m)
}
