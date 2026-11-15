//! see/pack.rs: review packs without ffmpeg: an RGB canvas with blits, rects, lines and a 3x5 pixel font; gridded
//! contact sheets (source-pixel rulers for the agent's clicks); line plots; occupancy grids and overlays; JSON.
use super::frames::Frames;
use super::mask::Masks;
use serde_json::Value;

pub struct Img { pub w: usize, pub h: usize, pub rgb: Vec<u8> }

impl Img {
    pub fn new(w: usize, h: usize, bg: [u8; 3]) -> Img { Img { w, h, rgb: bg.iter().copied().cycle().take(w * h * 3).collect() } }
    pub fn set(&mut self, x: i64, y: i64, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = (y as usize * self.w + x as usize) * 3;
            self.rgb[i..i + 3].copy_from_slice(&c);
        }
    }
    pub fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, c: [u8; 3]) { for yy in y..y + h { for xx in x..x + w { self.set(xx, yy, c); } } }
    pub fn frame(&mut self, x: i64, y: i64, w: i64, h: i64, c: [u8; 3]) {
        for xx in x..x + w { self.set(xx, y, c); self.set(xx, y + h - 1, c); }
        for yy in y..y + h { self.set(x, yy, c); self.set(x + w - 1, yy, c); }
    }
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: [u8; 3]) {
        let n = ((x1 - x0).abs().max((y1 - y0).abs()).ceil() as usize).max(1);
        for k in 0..=n { let t = k as f64 / n as f64; self.set((x0 + t * (x1 - x0)).round() as i64, (y0 + t * (y1 - y0)).round() as i64, c); }
    }
    pub fn blit(&mut self, s: &Img, x: i64, y: i64) {
        for yy in 0..s.h { for xx in 0..s.w { let i = (yy * s.w + xx) * 3; self.set(x + xx as i64, y + yy as i64, [s.rgb[i], s.rgb[i + 1], s.rgb[i + 2]]); } }
    }
    /// Nearest-neighbour resize.
    pub fn resized(&self, w: usize, h: usize) -> Img {
        let mut o = Img::new(w.max(1), h.max(1), [0; 3]);
        for y in 0..o.h { for x in 0..o.w {
            let (sx, sy) = (x * self.w / o.w, y * self.h / o.h);
            let i = (sy * self.w + sx) * 3;
            o.set(x as i64, y as i64, [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]);
        } }
        o
    }
    /// 3x5 font at scale s; lowercase prints as uppercase.
    pub fn text(&mut self, x: i64, y: i64, s: i64, t: &str, c: [u8; 3]) {
        let mut cx = x;
        for ch in t.chars() {
            let g = glyph(ch.to_ascii_uppercase());
            for (k, b) in g.bytes().enumerate() {
                if b == b'1' { self.rect(cx + (k % 3) as i64 * s, y + (k / 3) as i64 * s, s, s, c); }
            }
            cx += 4 * s;
        }
    }
    pub fn save(&self, path: &str) -> Result<(), String> {
        if let Some(d) = std::path::Path::new(path).parent() { let _ = std::fs::create_dir_all(d); }
        image::save_buffer(path, &self.rgb, self.w as u32, self.h as u32, image::ExtendedColorType::Rgb8).map_err(|e| format!("{path}: {e}"))
    }
}

fn glyph(c: char) -> &'static str {
    match c {
        '0' => "111101101101111", '1' => "010110010010111", '2' => "111001111100111", '3' => "111001111001111",
        '4' => "101101111001001", '5' => "111100111001111", '6' => "111100111101111", '7' => "111001001010010",
        '8' => "111101111101111", '9' => "111101111001111", 'A' => "010101111101101", 'B' => "110101110101110",
        'C' => "011100100100011", 'D' => "110101101101110", 'E' => "111100110100111", 'F' => "111100110100100",
        'G' => "011100101101011", 'H' => "101101111101101", 'I' => "111010010010111", 'J' => "001001001101010",
        'K' => "101101110101101", 'L' => "100100100100111", 'M' => "101111111101101", 'N' => "110101101101101",
        'O' => "010101101101010", 'P' => "110101110100100", 'Q' => "010101101110011", 'R' => "110101110101101",
        'S' => "011100010001110", 'T' => "111010010010010", 'U' => "101101101101111", 'V' => "101101101101010",
        'W' => "101101111111101", 'X' => "101101010101101", 'Y' => "101101010010010", 'Z' => "111001010100111",
        '.' => "000000000000010", ':' => "000010000010000", '-' => "000000111000000", '%' => "101001010100101",
        '/' => "001001010100100", '=' => "000111000111000", '+' => "000010111010000", '(' => "010100100100010",
        ')' => "010001001001010", '_' => "000000000000111", '>' => "100010001010100", '<' => "001010100010001",
        '|' => "010010010010010", ',' => "000000000010100", '#' => "101111101111101", _ => "000000000000000",
    }
}

/// Frame f as an Img (mask pixels tinted when given).
pub fn frame_img(fr: &Frames, ms: Option<&Masks>, f: usize) -> Img {
    let mut o = Img::new(fr.w, fr.h, [0; 3]);
    for y in 0..fr.h { for x in 0..fr.w {
        let p = fr.px(f, x, y);
        let a = p[3] as u32;
        let mut c = [0, 1, 2].map(|k| ((p[k] as u32 * a + 128 * (255 - a)) / 255) as u8);
        if let Some(m) = ms { if m.at(f, x, y) { c = [c[0] / 2 + 120, c[1] / 2, c[2] / 2 + 60]; } }
        o.rgb[(y * fr.w + x) * 3..(y * fr.w + x) * 3 + 3].copy_from_slice(&c);
    } }
    o
}

/// Gridded contact sheet: each cell is a frame scaled to `cell` px wide, labelled with its index and time, with
/// source-pixel rulers every 50 px (every 10 px for frames under 200 px) so a click reads as source coordinates.
pub fn contact_sheet(fr: &Frames, ms: Option<&Masks>, idx: &[usize], cell: usize, cols: usize) -> Img {
    let ch = (cell * fr.h / fr.w.max(1)).max(1);
    let rows = idx.len().div_ceil(cols.max(1));
    let (pw, ph) = (cell + 4, ch + 16);
    let mut o = Img::new(cols * pw, rows * ph, [24, 24, 28]);
    let step = if fr.w < 200 { 10 } else { 50 };
    for (k, &f) in idx.iter().enumerate() {
        let (cx, cy) = ((k % cols * pw) as i64 + 2, (k / cols * ph) as i64 + 14);
        let im = frame_img(fr, ms, f).resized(cell, ch);
        o.blit(&im, cx, cy);
        let s = cell as f64 / fr.w as f64;
        let mut v = 0;
        while v < fr.w.max(fr.h) {
            let maj = v % (step * 2) == 0;
            let col = if maj { [255, 230, 0] } else { [120, 110, 40] };
            if v < fr.w { let x = cx + (v as f64 * s) as i64; for yy in 0..ch as i64 { if yy % 3 == 0 { o.set(x, cy + yy, col); } } }
            if v < fr.h { let y = cy + (v as f64 * s) as i64; for xx in 0..cell as i64 { if xx % 3 == 0 { o.set(cx + xx, y, col); } } }
            v += step;
        }
        o.text(cx, cy - 12, 2, &format!("F{} T{:.3}", f, fr.t_s[f]), [230, 230, 230]);
    }
    o
}

/// Occupancy grid (0..1) as an image with a colour (cell px each).
pub fn grid_img(g: &[f32], gw: usize, gh: usize, cell: usize, col: [u8; 3]) -> Img {
    let mut o = Img::new(gw * cell, gh * cell, [16, 16, 20]);
    for y in 0..gh { for x in 0..gw {
        let v = g[y * gw + x].clamp(0.0, 1.0);
        o.rect((x * cell) as i64, (y * cell) as i64, cell as i64, cell as i64, col.map(|c| (16.0 + v * (c as f32 - 16.0)) as u8));
    } }
    o
}

/// Overlay of input (a) and model (b) grids: both = white, input only = red, model only = cyan.
pub fn overlay_img(a: &[f32], b: &[f32], gw: usize, gh: usize, cell: usize) -> Img {
    let mut o = Img::new(gw * cell, gh * cell, [16, 16, 20]);
    for y in 0..gh { for x in 0..gw {
        let (p, q) = (a[y * gw + x] >= 0.5, b[y * gw + x] >= 0.5);
        let c = match (p, q) { (true, true) => [235, 235, 235], (true, false) => [230, 60, 50], (false, true) => [40, 200, 220], _ => [16, 16, 20] };
        o.rect((x * cell) as i64, (y * cell) as i64, cell as i64, cell as i64, c);
    } }
    o
}

/// Line plot of several series (each min-max over all series), with a title.
pub fn plot(series: &[(&[f64], [u8; 3])], w: usize, h: usize, title: &str) -> Img {
    let mut o = Img::new(w, h, [20, 20, 24]);
    let all: Vec<f64> = series.iter().flat_map(|s| s.0.iter().copied()).filter(|v| v.is_finite()).collect();
    let (lo, hi) = (all.iter().cloned().fold(f64::MAX, f64::min), all.iter().cloned().fold(f64::MIN, f64::max));
    let span = (hi - lo).max(1e-9);
    for (s, c) in series {
        let n = s.len().max(2);
        for i in 1..s.len() {
            if !s[i].is_finite() || !s[i - 1].is_finite() { continue; }
            let x = |k: usize| 4.0 + k as f64 * (w as f64 - 8.0) / (n - 1) as f64;
            let y = |v: f64| h as f64 - 4.0 - (v - lo) / span * (h as f64 - 20.0);
            o.line(x(i - 1), y(s[i - 1]), x(i), y(s[i]), *c);
        }
    }
    o.text(4, 3, 2, title, [220, 220, 220]);
    o
}

pub fn write_json(path: &str, v: &Value) -> Result<(), String> {
    if let Some(d) = std::path::Path::new(path).parent() { let _ = std::fs::create_dir_all(d); }
    std::fs::write(path, serde_json::to_string_pretty(v).unwrap_or_default()).map_err(|e| format!("{path}: {e}"))
}
