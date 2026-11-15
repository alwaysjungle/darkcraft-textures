//! Weak-perspective software rasteriser for render-and-compare: capsules, cones (a robe) and sphere shells into
//! rgb, z (toward the camera, larger = nearer), seg (0 empty, 1 + segment index, ROBE) and a mask. Any rig, any
//! size; a side-view helper; a 3x5 label font and a small in-house PNG writer (fixed-Huffman deflate, run matches).
//! render.rs (the review renderer) stays untouched.
use super::super::body::*;
use super::super::math::*;
use std::path::Path;

pub const ROBE: u8 = 250;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub w: usize,
    pub h: usize,
    pub yaw: f64,
    pub pitch: f64,
    pub scale: f64,
    pub cx: f64,
    pub cy: f64,
}

impl View {
    /// (right, up, toward the camera)
    pub fn axes(&self) -> (V3, V3, V3) {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let v = v3(sy * cp, sp, cy * cp);
        let r = v3(cy, 0.0, -sy);
        (r, v.cross(r), v)
    }
    pub fn project(&self, p: V3) -> (f64, f64, f64) {
        let (r, u, v) = self.axes();
        (self.cx + self.scale * p.dot(r), self.cy - self.scale * p.dot(u), p.dot(v))
    }
    /// the same camera turned 90 degrees about the vertical, re-framed on `pts`
    pub fn side(&self) -> View {
        View { yaw: self.yaw + std::f64::consts::FRAC_PI_2, ..*self }
    }
    /// fit world points into w x h with a margin fraction
    pub fn frame(w: usize, h: usize, yaw: f64, pitch: f64, pts: &[V3], margin: f64) -> View {
        let v0 = View { w, h, yaw, pitch, scale: 1.0, cx: 0.0, cy: 0.0 };
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &p in pts {
            let (x, y, _) = v0.project(p);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        let s = (w as f64 * (1.0 - 2.0 * margin) / (x1 - x0).max(1e-6)).min(h as f64 * (1.0 - 2.0 * margin) / (y1 - y0).max(1e-6));
        View { w, h, yaw, pitch, scale: s, cx: w as f64 * 0.5 - s * (x0 + x1) * 0.5, cy: h as f64 * 0.5 - s * (y0 + y1) * 0.5 }
    }
}

/// How to draw: segment colours (else white, for style cards), an optional robe [waist r, hem r, hem height] in body
/// heights, and shading.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub seg_cols: bool,
    pub robe: Option<[f64; 3]>,
    pub shade: bool,
}

#[derive(Clone)]
pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<u8>,
    pub z: Vec<f32>,
    pub seg: Vec<u8>,
}

const FONT: &[(char, &str)] = &[
    ('A', "010101111101101"), ('B', "110101110101110"), ('C', "011100100100011"), ('D', "110101101101110"),
    ('E', "111100110100111"), ('F', "111100110100100"), ('G', "011100101101011"), ('H', "101101111101101"),
    ('I', "111010010010111"), ('J', "001001001101010"), ('K', "101101110101101"), ('L', "100100100100111"),
    ('M', "101111111101101"), ('N', "110101101101101"), ('O', "010101101101010"), ('P', "110101110100100"),
    ('Q', "010101101110011"), ('R', "110101110101101"), ('S', "011100010001110"), ('T', "111010010010010"),
    ('U', "101101101101111"), ('V', "101101101101010"), ('W', "101101111111101"), ('X', "101101010101101"),
    ('Y', "101101010010010"), ('Z', "111001010100111"), ('0', "111101101101111"), ('1', "010110010010111"),
    ('2', "110001010100111"), ('3', "110001010001110"), ('4', "101101111001001"), ('5', "111100110001110"),
    ('6', "011100111101111"), ('7', "111001010010010"), ('8', "111101111101111"), ('9', "111101111001110"),
    ('.', "000000000000010"), ('-', "000000111000000"), (':', "000010000010000"), ('%', "101001010100101"),
    ('/', "001001010100100"), ('_', "000000000000111"), ('=', "000111000111000"), ('+', "000010111010000"),
    ('(', "010100100100010"), (')', "010001001001010"), ('>', "100010001010100"), ('<', "001010100010001"),
];

impl Raster {
    pub fn new(w: usize, h: usize, bg: [u8; 3]) -> Raster {
        let mut rgb = vec![0u8; w * h * 3];
        for p in rgb.chunks_mut(3) {
            p.copy_from_slice(&bg);
        }
        Raster { w, h, rgb, z: vec![f32::NEG_INFINITY; w * h], seg: vec![0; w * h] }
    }
    pub fn mask(&self) -> Vec<u8> {
        self.seg.iter().map(|&s| (s != 0) as u8).collect()
    }
    /// a swept sphere from a (radius ra) to b (radius rb): a capsule when ra == rb, a cone otherwise
    pub fn cone(&mut self, v: &View, a: V3, b: V3, ra: f64, rb: f64, col: [u8; 3], id: u8, shade: bool) {
        let (xa, ya, za) = v.project(a);
        let (xb, yb, zb) = v.project(b);
        let (sa, sb) = (ra * v.scale, rb * v.scale);
        let rm = sa.max(sb) + 1.0;
        let x0 = (xa.min(xb) - rm).floor().max(0.0) as usize;
        let y0 = (ya.min(yb) - rm).floor().max(0.0) as usize;
        let x1 = (xa.max(xb) + rm).ceil().min(self.w as f64 - 1.0);
        let y1 = (ya.max(yb) + rm).ceil().min(self.h as f64 - 1.0);
        if x1 < 0.0 || y1 < 0.0 {
            return;
        }
        let (x1, y1) = (x1 as usize, y1 as usize);
        let (dx, dy) = (xb - xa, yb - ya);
        let l2 = dx * dx + dy * dy;
        for py in y0..=y1 {
            for px in x0..=x1 {
                let (qx, qy) = (px as f64 + 0.5 - xa, py as f64 + 0.5 - ya);
                let t = if l2 > 1e-12 { ((qx * dx + qy * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                let (ex, ey) = (qx - t * dx, qy - t * dy);
                let d2 = ex * ex + ey * ey;
                let rr = sa + (sb - sa) * t;
                if d2 > rr * rr {
                    continue;
                }
                let nz = (1.0 - d2 / (rr * rr).max(1e-12)).max(0.0).sqrt();
                let depth = (za + (zb - za) * t + nz * rr / v.scale) as f32;
                let i = py * self.w + px;
                if depth <= self.z[i] {
                    continue;
                }
                self.z[i] = depth;
                self.seg[i] = id;
                let k = if shade { 0.5 + 0.5 * nz } else { 1.0 };
                for c in 0..3 {
                    self.rgb[i * 3 + c] = (col[c] as f64 * k).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    pub fn rect(&mut self, x0: usize, y0: usize, w: usize, h: usize, c: [u8; 3]) {
        for y in y0..(y0 + h).min(self.h) {
            for x in x0..(x0 + w).min(self.w) {
                let i = (y * self.w + x) * 3;
                self.rgb[i..i + 3].copy_from_slice(&c);
            }
        }
    }
    pub fn blit(&mut self, s: &Raster, x0: usize, y0: usize) {
        self.blit_rgb(&s.rgb, s.w, s.h, x0, y0);
    }
    pub fn blit_rgb(&mut self, rgb: &[u8], sw: usize, sh: usize, x0: usize, y0: usize) {
        for y in 0..sh {
            let yy = y0 + y;
            if yy >= self.h {
                break;
            }
            for x in 0..sw {
                let xx = x0 + x;
                if xx >= self.w {
                    break;
                }
                let (d, s) = ((yy * self.w + xx) * 3, (y * sw + x) * 3);
                self.rgb[d..d + 3].copy_from_slice(&rgb[s..s + 3]);
            }
        }
    }
    /// blend `s` over this raster where s.seg is set
    pub fn over(&mut self, s: &Raster, x0: usize, y0: usize, alpha: f64) {
        for y in 0..s.h.min(self.h.saturating_sub(y0)) {
            for x in 0..s.w.min(self.w.saturating_sub(x0)) {
                let si = y * s.w + x;
                if s.seg[si] == 0 {
                    continue;
                }
                let d = ((y0 + y) * self.w + x0 + x) * 3;
                for c in 0..3 {
                    self.rgb[d + c] = (self.rgb[d + c] as f64 * (1.0 - alpha) + s.rgb[si * 3 + c] as f64 * alpha).round() as u8;
                }
            }
        }
    }
    pub fn dot(&mut self, x: f64, y: f64, r: f64, col: [u8; 3]) {
        let (x0, x1) = ((x - r).floor().max(0.0) as usize, (x + r).ceil().max(0.0) as usize);
        let (y0, y1) = ((y - r).floor().max(0.0) as usize, (y + r).ceil().max(0.0) as usize);
        for py in y0..=y1.min(self.h.saturating_sub(1)) {
            for px in x0..=x1.min(self.w.saturating_sub(1)) {
                if (px as f64 + 0.5 - x).powi(2) + (py as f64 + 0.5 - y).powi(2) <= r * r {
                    let i = (py * self.w + px) * 3;
                    self.rgb[i..i + 3].copy_from_slice(&col);
                }
            }
        }
    }
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, r: f64, col: [u8; 3]) {
        let n = ((x1 - x0).abs().max((y1 - y0).abs()) as usize).max(1);
        for k in 0..=n {
            let t = k as f64 / n as f64;
            self.dot(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, r, col);
        }
    }
    /// 3x5 block letters, `px` pixels per block
    pub fn text(&mut self, x: usize, y: usize, s: &str, px: usize, col: [u8; 3]) {
        let mut cx = x;
        for ch in s.chars() {
            let ch = ch.to_ascii_uppercase();
            if let Some((_, g)) = FONT.iter().find(|(c, _)| *c == ch) {
                for (k, b) in g.bytes().enumerate() {
                    if b == b'1' {
                        self.rect(cx + (k % 3) * px, y + (k / 3) * px, px, px, col);
                    }
                }
            }
            cx += 4 * px;
        }
    }
}

/// Region of a segment from the joint that drives it: 0 hips, 1 legs, 2 chest, 3 head, 4 upper arm, 5 forearm,
/// 6 hand, 7 weapon.
pub fn region_of(m: &Model, s: usize) -> u8 {
    match m.joints.iter().find(|j| j.child == s) {
        None => 0,
        Some(j) => match j.group {
            Group::Hip | Group::Knee | Group::Ankle => 1,
            Group::Spine => 2,
            Group::Neck => 3,
            Group::Shoulder => 4,
            Group::Elbow => 5,
            Group::Wrist => 6,
            Group::Grip => 7,
        },
    }
}

/// +1 for a right-side segment, -1 left, 0 centre (joint names ending in .R/.L, else the rest x sign)
pub fn side_of(m: &Model, s: usize) -> i32 {
    match m.joints.iter().find(|j| j.child == s) {
        Some(j) if j.name.ends_with(".R") => 1,
        Some(j) if j.name.ends_with(".L") => -1,
        _ => 0,
    }
}

pub fn seg_color(m: &Model, s: usize) -> [u8; 3] {
    let r = side_of(m, s) >= 0;
    match region_of(m, s) {
        0 => [120, 120, 132],
        1 => {
            if side_of(m, s) == 0 { [150, 150, 150] } else if r { [214, 176, 48] } else { [52, 176, 160] }
        }
        2 => [150, 150, 168],
        3 => [214, 196, 172],
        4 => if r { [226, 84, 52] } else { [52, 102, 226] },
        5 => if r { [244, 146, 36] } else { [92, 176, 250] },
        6 => if r { [252, 210, 90] } else { [160, 214, 255] },
        _ => [36, 36, 36],
    }
}

pub fn draw(r: &mut Raster, m: &Model, pose: &[(V3, Q)], v: &View, look: &Look) {
    for (s, sg) in m.segs.iter().enumerate() {
        let (x, q) = pose[s];
        let col = if look.seg_cols { seg_color(m, s) } else { [255, 255, 255] };
        for c in &sg.caps {
            r.cone(v, x + q.rot(c.a), x + q.rot(c.b), c.r, c.r, col, (s + 1).min(249) as u8, look.shade);
        }
    }
    if let Some([waist, hem, hem_h]) = look.robe {
        let top = pose[0].0;
        let f = (pose[m.foot[0]].0 + pose[m.foot[1]].0) * 0.5;
        let bot = v3(f.x, hem_h * m.h, f.z);
        let col = if look.seg_cols { [96, 84, 74] } else { [255, 255, 255] };
        r.cone(v, top, bot, waist * m.h, hem * m.h, col, ROBE, look.shade);
    }
}

pub fn render(m: &Model, pose: &[(V3, Q)], v: &View, look: &Look, bg: [u8; 3]) -> Raster {
    let mut r = Raster::new(v.w, v.h, bg);
    draw(&mut r, m, pose, v, look);
    r
}

/// Area-average downsample / nearest upsample of an rgb image.
pub fn resample(rgb: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut o = vec![0u8; dw * dh * 3];
    for y in 0..dh {
        let (y0, y1) = (y * sh / dh, ((y + 1) * sh / dh).max(y * sh / dh + 1).min(sh));
        for x in 0..dw {
            let (x0, x1) = (x * sw / dw, ((x + 1) * sw / dw).max(x * sw / dw + 1).min(sw));
            let mut s = [0u32; 3];
            for yy in y0..y1 {
                for xx in x0..x1 {
                    for c in 0..3 {
                        s[c] += rgb[(yy * sw + xx) * 3 + c] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)).max(1) as u32;
            for c in 0..3 {
                o[(y * dw + x) * 3 + c] = (s[c] / n) as u8;
            }
        }
    }
    o
}

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= (v as u64) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    fn huff(&mut self, code: u32, len: u32) {
        let mut r = 0;
        for i in 0..len {
            r |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.put(r, len);
    }
    fn lit(&mut self, c: u32) {
        match c {
            0..=143 => self.huff(0x30 + c, 8),
            144..=255 => self.huff(0x190 + c - 144, 9),
            256..=279 => self.huff(c - 256, 7),
            _ => self.huff(0xC0 + c - 280, 8),
        }
    }
}

const LBASE: [u32; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];

/// An RGB PNG: per-row Sub/Up filter (whichever has more zeros), one fixed-Huffman deflate block with distance-1
/// run matches. No ffmpeg, no crates.
pub fn write_png(path: &Path, w: usize, h: usize, rgb: &[u8]) -> Result<(), String> {
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        let row = &rgb[y * w * 3..(y + 1) * w * 3];
        let sub: Vec<u8> = (0..w * 3).map(|i| if i < 3 { row[i] } else { row[i].wrapping_sub(row[i - 3]) }).collect();
        let up: Vec<u8> = if y == 0 { row.to_vec() } else { (0..w * 3).map(|i| row[i].wrapping_sub(rgb[(y - 1) * w * 3 + i])).collect() };
        let zs = sub.iter().filter(|&&b| b == 0).count();
        let zu = up.iter().filter(|&&b| b == 0).count();
        if zu > zs && y > 0 {
            raw.push(2);
            raw.extend_from_slice(&up);
        } else {
            raw.push(1);
            raw.extend_from_slice(&sub);
        }
    }
    let mut bw = Bits { out: vec![0x78, 0x01], acc: 0, n: 0 };
    bw.put(1, 1);
    bw.put(1, 2);
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        bw.lit(b as u32);
        i += 1;
        let mut r = 0usize;
        while i + r < raw.len() && raw[i + r] == b && r < 258 {
            r += 1;
        }
        if r >= 3 {
            let li = LBASE.iter().rposition(|&x| x as usize <= r).unwrap_or(0);
            bw.lit(257 + li as u32);
            if LEXT[li] > 0 {
                bw.put(r as u32 - LBASE[li], LEXT[li]);
            }
            bw.huff(0, 5);
            i += r;
        }
    }
    bw.lit(256);
    if bw.n > 0 {
        bw.out.push(bw.acc as u8);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut z = bw.out;
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut crc_t = [0u32; 256];
    for n in 0..256u32 {
        let mut c = n;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
        }
        crc_t[n as usize] = c;
    }
    let crc = |d: &[u8]| {
        let mut c = 0xffffffffu32;
        for &x in d {
            c = crc_t[((c ^ x as u32) & 0xff) as usize] ^ (c >> 8);
        }
        c ^ 0xffffffff
    };
    let mut out = vec![0x89u8, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let chunk = |out: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut cd = ty.to_vec();
        cd.extend_from_slice(data);
        out.extend_from_slice(&cd);
        out.extend_from_slice(&crc(&cd).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}
