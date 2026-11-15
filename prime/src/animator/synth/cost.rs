//! Costs between a model render and an input mask: a two-way silhouette cost (model outside the mask by distance,
//! plus mask unexplained by the model beyond a garment allowance), an edge chamfer, IoU per region and point terms.
//! Every cost is a mean distance in fractions of the input's body height in pixels, so self-cost is exactly 0.
use super::dt::edt;

pub struct Fit {
    pub w: usize,
    pub h: usize,
    pub mask: Vec<u8>,
    /// distance from each pixel to the nearest mask pixel
    pub dmask: Vec<f64>,
    pub edge: Vec<u8>,
    pub dedge: Vec<f64>,
    pub area: usize,
    /// mask bounding-box height in pixels (the body-height unit)
    pub hpx: f64,
    pub bbox: [usize; 4],
}

pub fn edges(mask: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut e = vec![0u8; w * h];
    let out = |xx: i64, yy: i64| xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 || mask[yy as usize * w + xx as usize] == 0;
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] == 0 {
                continue;
            }
            let (xi, yi) = (x as i64, y as i64);
            if out(xi - 1, yi) || out(xi + 1, yi) || out(xi, yi - 1) || out(xi, yi + 1) {
                e[y * w + x] = 1;
            }
        }
    }
    e
}

pub fn bbox(mask: &[u8], w: usize, h: usize) -> [usize; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            if mask[y * w + x] != 0 {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    if x1 < x0 { [0, 0, 0, 0] } else { [x0, y0, x1, y1] }
}

impl Fit {
    pub fn new(mask: &[u8], w: usize, h: usize) -> Fit {
        let mask: Vec<u8> = mask.iter().map(|&x| (x != 0) as u8).collect();
        let cap = (w + h) as f64;
        let dmask = edt(&mask, w, h, cap);
        let edge = edges(&mask, w, h);
        let dedge = edt(&edge, w, h, cap);
        let area = mask.iter().filter(|&&x| x != 0).count();
        let bb = bbox(&mask, w, h);
        let hpx = ((bb[3] as f64 - bb[1] as f64) + 1.0).max(1.0);
        Fit { w, h, mask, dmask, edge, dedge, area, hpx, bbox: bb }
    }
}

/// Mean distance outside the mask over the model's pixels (any nonzero `model` value is a model pixel), / hpx.
pub fn outside(f: &Fit, model: &[u8]) -> f64 {
    let (mut s, mut n) = (0.0, 0usize);
    for (i, &m) in model.iter().enumerate() {
        if m != 0 {
            s += f.dmask[i];
            n += 1;
        }
    }
    if n == 0 { 1.0 } else { s / n as f64 / f.hpx }
}

/// Two-way silhouette cost: (sum of model-outside distances + sum of mask-unexplained distances beyond `garment_px`)
/// over the mean of the two areas, / hpx. Exactly 0 for the mask itself.
pub fn two_way(f: &Fit, model: &[u8], garment_px: f64) -> f64 {
    let mm: Vec<u8> = model.iter().map(|&x| (x != 0) as u8).collect();
    let dm = edt(&mm, f.w, f.h, (f.w + f.h) as f64);
    let (mut a, mut na, mut b) = (0.0, 0usize, 0.0);
    for i in 0..mm.len() {
        if mm[i] != 0 {
            a += f.dmask[i];
            na += 1;
        }
        if f.mask[i] != 0 {
            b += (dm[i] - garment_px).max(0.0);
        }
    }
    let den = 0.5 * (na + f.area) as f64;
    if den <= 0.0 { 1.0 } else { (a + b) / den / f.hpx }
}

/// Edge chamfer: mean distance from the model's edge pixels to the mask's edges, / hpx.
pub fn chamfer(f: &Fit, model: &[u8]) -> f64 {
    let mm: Vec<u8> = model.iter().map(|&x| (x != 0) as u8).collect();
    let e = edges(&mm, f.w, f.h);
    let (mut s, mut n) = (0.0, 0usize);
    for i in 0..e.len() {
        if e[i] != 0 {
            s += f.dedge[i];
            n += 1;
        }
    }
    if n == 0 { 1.0 } else { s / n as f64 / f.hpx }
}

pub fn iou(a: &[u8], b: &[u8]) -> f64 {
    let (mut i, mut u) = (0usize, 0usize);
    for k in 0..a.len().min(b.len()) {
        let (x, y) = (a[k] != 0, b[k] != 0);
        i += (x && y) as usize;
        u += (x || y) as usize;
    }
    if u == 0 { 1.0 } else { i as f64 / u as f64 }
}

/// IoU per region: `ra`/`rb` are region labels per pixel (0 = empty, 1 + region).
pub fn region_iou(ra: &[u8], rb: &[u8], regions: usize) -> Vec<f64> {
    (1..=regions as u8)
        .map(|r| {
            let (mut i, mut u) = (0usize, 0usize);
            for k in 0..ra.len().min(rb.len()) {
                let (x, y) = (ra[k] == r, rb[k] == r);
                i += (x && y) as usize;
                u += (x || y) as usize;
            }
            if u == 0 { f64::NAN } else { i as f64 / u as f64 }
        })
        .collect()
}

/// Mean 2-D point error / hpx (clicked extremities against projected rig points).
pub fn point_term(pts: &[(f64, f64)], proj: &[(f64, f64)], hpx: f64) -> f64 {
    let n = pts.len().min(proj.len());
    if n == 0 {
        return 0.0;
    }
    let s: f64 = (0..n).map(|i| ((pts[i].0 - proj[i].0).powi(2) + (pts[i].1 - proj[i].1).powi(2)).sqrt()).sum();
    s / n as f64 / hpx.max(1.0)
}
