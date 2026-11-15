//! Review renders: a software capsule rasteriser (no GPU, no window) draws the baked clip from the side and the
//! front with the weapon-tip trail and a beat bar, and pipes raw frames into ffmpeg for an MP4 (real time, then
//! half speed) and a PNG contact sheet of the key frames. Without ffmpeg it writes a PPM sheet.
use super::body::*;
use super::math::*;
use super::solve::*;
use std::io::Write;
use std::process::{Command, Stdio};

const PW: usize = 540;
const PH: usize = 540;
const BAR: usize = 24;
pub const W: usize = PW * 2;
pub const H: usize = PH + BAR;

struct View {
    x0: f64,
    cx: f64,
    gy: f64,
    s: f64,
    right: V3,
    toward: V3,
}

impl View {
    fn p(&self, p: V3) -> (f64, f64, f64) {
        (self.x0 + PW as f64 * 0.5 + (p.dot(self.right) - self.cx) * self.s, self.gy - p.y * self.s, -p.dot(self.toward))
    }
}

struct Img {
    px: Vec<u8>,
    z: Vec<f64>,
}

impl Img {
    fn put(&mut self, x: usize, y: usize, c: [u8; 3]) {
        let i = (y * W + x) * 3;
        self.px[i..i + 3].copy_from_slice(&c);
    }
}

fn capsule(img: &mut Img, v: &View, a: V3, b: V3, r: f64, col: [u8; 3]) {
    let (ax, ay, ad) = v.p(a);
    let (bx, by, bd) = v.p(b);
    let rp = (r * v.s).max(1.0);
    let (lo, hi) = (v.x0, v.x0 + PW as f64 - 1.0);
    let x0 = (ax.min(bx) - rp).floor().max(lo) as i64;
    let x1 = (ax.max(bx) + rp).ceil().min(hi) as i64;
    let y0 = (ay.min(by) - rp).floor().max(0.0) as i64;
    let y1 = (ay.max(by) + rp).ceil().min(PH as f64 - 1.0) as i64;
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = dx * dx + dy * dy;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let t = if l2 > 1e-9 { (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (cx, cy) = (ax + dx * t, ay + dy * t);
            let d2 = (px - cx).powi(2) + (py - cy).powi(2);
            if d2 > rp * rp {
                continue;
            }
            let k = (1.0 - d2 / (rp * rp)).sqrt();
            let depth = ad + (bd - ad) * t - k * r;
            let i = y as usize * W + x as usize;
            if depth >= img.z[i] {
                continue;
            }
            img.z[i] = depth;
            let ny = (py - cy) / rp;
            let nx = (px - cx) / rp;
            let lit = (0.28 + 0.55 * k + 0.25 * (-ny * 0.7 - nx * 0.3)).clamp(0.12, 1.1);
            img.put(x as usize, y as usize, col.map(|c| (c as f64 * lit).min(255.0) as u8));
        }
    }
}

fn line(img: &mut Img, (lo, hi): (f64, f64), a: (f64, f64), b: (f64, f64), col: [u8; 3], th: f64) {
    let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as usize).max(1);
    for s in 0..=n {
        let t = s as f64 / n as f64;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let r = (th * 0.5).ceil() as i64;
        for oy in -r..=r {
            for ox in -r..=r {
                let (xx, yy) = (x + ox as f64, y + oy as f64);
                if ((ox * ox + oy * oy) as f64) <= th * th * 0.25 + 0.3 && xx >= lo && xx <= hi && yy >= 0.0 && yy < PH as f64 {
                    img.put(xx as usize, yy as usize, col);
                }
            }
        }
    }
}

pub struct Shot<'a> {
    pub m: &'a Model,
    pub c: &'a Clip,
    pub poses: Vec<Vec<(V3, Q)>>,
    pub tips: Vec<V3>,
    views: [View; 2],
}

impl<'a> Shot<'a> {
    pub fn new(m: &'a Model, c: &'a Clip) -> Shot<'a> {
        let poses: Vec<Vec<(V3, Q)>> = c.frames.iter().map(|f| fk(m, f.px, f.pq, &f.rel)).collect();
        let tips: Vec<V3> = poses.iter().map(|p| p[WEAPON].0 + p[WEAPON].1.rot(m.tip)).collect();
        // frame the whole move: side view spans z, front view spans x
        let (mut z0, mut z1, mut x0, mut x1, mut top) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN, 0.0f64);
        for p in &poses {
            for &(x, q) in p.iter() {
                let _ = q;
                z0 = z0.min(x.z);
                z1 = z1.max(x.z);
                x0 = x0.min(x.x);
                x1 = x1.max(x.x);
                top = top.max(x.y);
            }
        }
        for t in &tips {
            z0 = z0.min(t.z);
            z1 = z1.max(t.z);
            x0 = x0.min(t.x);
            x1 = x1.max(t.x);
            top = top.max(t.y);
        }
        if let Some(v) = c.victim {
            z0 = z0.min(v.z - 0.3);
            z1 = z1.max(v.z + 0.3);
            x0 = x0.min(v.x - 0.3);
            x1 = x1.max(v.x + 0.3);
            top = top.max(1.85);
        }
        let span = ((z1 - z0).max(x1 - x0) + 0.8).max((top + 0.4) * 1.0).max(2.6);
        let s = (PW as f64 - 20.0) / span;
        let gy = PH as f64 - 30.0;
        let side = View { x0: 0.0, cx: (z0 + z1) * 0.5, gy, s, right: V3::Z, toward: -V3::X };
        let front = View { x0: PW as f64, cx: (x0 + x1) * 0.5, gy, s, right: V3::X, toward: V3::Z };
        Shot { m, c, poses, tips, views: [side, front] }
    }

    pub fn frame(&self, i: usize) -> Vec<u8> {
        let mut img = Img { px: vec![0; W * H * 3], z: vec![f64::MAX; W * H] };
        // backdrop, ground, half-metre grid
        for y in 0..PH {
            for x in 0..W {
                let g = if (y as f64) > self.views[0].gy { [34, 32, 30] } else { [(46 + y * 18 / PH) as u8, (50 + y * 18 / PH) as u8, (58 + y * 14 / PH) as u8] };
                img.put(x, y, g);
            }
        }
        for v in &self.views {
            let span = (v.x0, v.x0 + PW as f64 - 1.0);
            for k in -12..=12 {
                let w = k as f64 * 0.5;
                let p = if v.right.z > 0.5 { v3(0.0, 0.0, w) } else { v3(w, 0.0, 0.0) };
                let (sx, sy, _) = v.p(p);
                line(&mut img, span, (sx, sy), (sx, sy + 8.0), [70, 70, 66], 1.0);
            }
            for k in 1..=5 {
                let (_, sy, _) = v.p(v3(0.0, k as f64 * 0.5, 0.0));
                line(&mut img, span, (v.x0 + 2.0, sy), (v.x0 + 8.0, sy), [80, 84, 92], 1.0);
            }
            line(&mut img, span, (v.x0, v.gy), (v.x0 + PW as f64 - 1.0, v.gy), [96, 92, 80], 2.0);
            // the victim stand-in (a 1.8 m player): legs, torso, head
            if let Some(vc) = self.c.victim {
                for (a, b, r) in [(v3(-0.1, 0.1, 0.0), v3(-0.1, 0.85, 0.0), 0.07), (v3(0.1, 0.1, 0.0), v3(0.1, 0.85, 0.0), 0.07), (v3(0.0, 0.95, 0.0), v3(0.0, 1.42, 0.0), 0.17), (v3(0.0, VICTIM_HEAD, 0.0), v3(0.0, VICTIM_HEAD + 0.02, 0.0), 0.11)] {
                    capsule(&mut img, v, vc + a, vc + b, r, [150, 64, 64]);
                }
            }
            // the body
            let pose = &self.poses[i];
            for (b, seg) in self.m.segs.iter().enumerate() {
                let (x, q) = pose[b];
                for c in &seg.caps {
                    capsule(&mut img, v, x + q.rot(c.a), x + q.rot(c.b), c.r, c.col);
                }
            }
            // the weapon-tip trail: the whole path faint, the last 10 frames bright
            for k in 1..self.tips.len() {
                let (a, b) = (v.p(self.tips[k - 1]), v.p(self.tips[k]));
                let recent = k <= i && k + 10 > i;
                if recent {
                    let f = 1.0 - (i - k) as f64 / 10.0;
                    line(&mut img, span, (a.0, a.1), (b.0, b.1), [255, (110.0 + 90.0 * f) as u8, 40], 1.0 + 2.0 * f);
                } else {
                    line(&mut img, span, (a.0, a.1), (b.0, b.1), if k <= i { [120, 104, 80] } else { [76, 80, 90] }, 1.0);
                }
            }
            let t = v.p(self.tips[i]);
            line(&mut img, span, (t.0 - 3.0, t.1), (t.0 + 3.0, t.1), [255, 236, 120], 3.0);
        }
        for y in 0..PH {
            img.put(PW, y, [20, 20, 22]);
        }
        // beat bar
        let n = self.c.frames.len().max(1);
        for x in 0..W {
            let f = x * n / W;
            let col = if f == self.c.hitstop.0 && self.c.hitstop.1 > 0 {
                [235, 40, 40]
            } else {
                match self.c.beats.iter().find(|b| f >= b.1 && f < b.2).map(|b| role(&b.0)) {
                    Some(Role::Coil) => [70, 110, 172],
                    Some(Role::Commit) => [196, 84, 60],
                    _ => [80, 140, 90],
                }
            };
            let cur = x * n / W == i;
            for y in PH..H {
                img.put(x, y, if cur { [250, 250, 250] } else { col });
            }
        }
        img.px
    }
}

fn ffmpeg(args: &[String], frames: &mut dyn FnMut(&mut dyn Write) -> std::io::Result<()>) -> Result<(), String> {
    let mut ch = Command::new("ffmpeg").args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg: {e}"))?;
    {
        let mut si = ch.stdin.take().ok_or("ffmpeg: no stdin")?;
        frames(&mut si).map_err(|e| format!("ffmpeg pipe: {e}"))?;
    }
    let out = ch.wait_with_output().map_err(|e| format!("ffmpeg: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("ffmpeg rc {:?}: {}", out.status.code(), String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")))
    }
}

fn raw_in(w: usize, h: usize) -> Vec<String> {
    ["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{w}x{h}"), "-r", "30", "-i", "-"].iter().map(|s| s.to_string()).collect()
}

/// Write `<out>/<name>.mp4` (1x then 0.5x) and `<out>/<name>_sheet.png` (8 key frames). Returns (mp4, sheet).
pub fn preview(m: &Model, c: &Clip, out: &std::path::Path, name: &str) -> Result<(String, String), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let shot = Shot::new(m, c);
    let n0 = c.frames.len();
    // the hit-stop is a playback freeze (clip metadata): hold the contact frame, the motion itself is untouched
    let (hf, hs) = c.hitstop;
    let play: Vec<usize> = (0..n0).flat_map(|i| std::iter::repeat_n(i, if i == hf { 1 + hs } else { 1 })).collect();
    let n = play.len();
    let pi = |f: usize| if f > hf { f + hs } else { f };
    let mp4 = out.join(format!("{name}.mp4"));
    let span = |nm: &str| c.beats.iter().find(|b| b.0 == nm).map(|b| (b.1, b.2));
    // labels: view names, the beat name per frame, the speed of each pass
    let font = "fontfile='C\\:/Windows/Fonts/consola.ttf'";
    let mut dt = vec![
        format!("drawtext={font}:fontsize=18:fontcolor=white:x=10:y=8:text='SIDE (from its right)'"),
        format!("drawtext={font}:fontsize=18:fontcolor=white:x={}:y=8:text='FRONT'", PW + 10),
        format!("drawtext={font}:fontsize=16:fontcolor=0xbbbbbb:x=10:y={}:text='{name}'", PH - 22),
        format!("drawtext={font}:fontsize=18:fontcolor=0xffdd66:x={}:y=8:text='1x':enable='lt(n,{n})'", W - 60),
        format!("drawtext={font}:fontsize=18:fontcolor=0xffdd66:x={}:y=8:text='0.5x':enable='gte(n,{n})'", W - 60),
    ];
    for (bn, a, b) in &c.beats {
        for (off, sp) in [(0usize, 1usize), (n, 2)] {
            dt.push(format!("drawtext={font}:fontsize=22:fontcolor=white:x=(w-tw)/2:y=8:text='{}':enable='between(n,{},{})'", bn.to_uppercase(), off + pi(*a) * sp, off + pi(*b) * sp - 1));
        }
    }
    for (off, sp) in [(0usize, 1usize), (n, 2)] {
        dt.push(format!("drawtext={font}:fontsize=22:fontcolor=0xff5050:x=(w-tw)/2:y=36:text='HIT-STOP':enable='between(n,{},{})'", off + (hf + 1) * sp, off + (hf + 1 + hs) * sp - 1));
    }
    let mut feed = |w: &mut dyn Write| -> std::io::Result<()> {
        for &i in &play {
            w.write_all(&shot.frame(i))?;
        }
        for &i in &play {
            let f = shot.frame(i);
            w.write_all(&f)?;
            w.write_all(&f)?;
        }
        Ok(())
    };
    let tail = |vf: Option<String>| {
        let mut a = raw_in(W, H);
        if let Some(v) = vf {
            a.extend(["-vf".to_string(), v]);
        }
        a.extend(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "20", "-movflags", "+faststart"].iter().map(|s| s.to_string()));
        a.push(mp4.display().to_string());
        a
    };
    let have_ffmpeg = match ffmpeg(&tail(Some(dt.join(","))), &mut feed) {
        Ok(()) => true,
        Err(e) if e.starts_with("ffmpeg rc") => {
            eprintln!("animator: labels failed ({e}); retrying without text");
            ffmpeg(&tail(None), &mut feed).is_ok()
        }
        Err(_) => false,
    };
    // contact sheet: start, mid wind-up, wind-up end, hold end, mid strike, contact, follow end, last
    let mid = |r: Option<(usize, usize)>, at: f64| r.map(|(a, b)| a + ((b - a) as f64 * at) as usize).unwrap_or(0);
    let picks = [0, mid(span("windup"), 0.5), mid(span("windup"), 1.0), mid(span("hold"), 1.0).min(n0 - 1), mid(span("strike"), 0.5), c.hit, mid(span("follow"), 1.0).min(n0 - 1), n0 - 1];
    let (sw, sh) = (W / 2, H / 2);
    let mut sheet = vec![0u8; sw * 4 * sh * 2 * 3];
    for (k, &f) in picks.iter().enumerate() {
        let img = shot.frame(f.min(n0 - 1));
        let (cx, cy) = (k % 4, k / 4);
        for y in 0..sh {
            for x in 0..sw {
                let s = ((y * 2) * W + x * 2) * 3;
                let d = ((cy * sh + y) * sw * 4 + cx * sw + x) * 3;
                sheet[d..d + 3].copy_from_slice(&img[s..s + 3]);
            }
        }
    }
    let (sw4, sh2) = (sw * 4, sh * 2);
    let mut sheet_path = out.join(format!("{name}_sheet.png"));
    let mut one = |w: &mut dyn Write| w.write_all(&sheet);
    let mut a = raw_in(sw4, sh2);
    a.extend(["-frames:v".to_string(), "1".to_string(), sheet_path.display().to_string()]);
    if !have_ffmpeg || ffmpeg(&a, &mut one).is_err() {
        sheet_path = out.join(format!("{name}_sheet.ppm"));
        let mut f = std::fs::File::create(&sheet_path).map_err(|e| e.to_string())?;
        f.write_all(format!("P6\n{sw4} {sh2}\n255\n").as_bytes()).and_then(|_| f.write_all(&sheet)).map_err(|e| e.to_string())?;
    }
    Ok((if have_ffmpeg { mp4.display().to_string() } else { String::new() }, sheet_path.display().to_string()))
}

/// One index contact sheet for an enemy: a row per clip (hold end, contact, follow end, last frame), each labelled
/// with the clip name, its intent score and its verdict. PPM when ffmpeg is missing.
pub fn index_sheet(rows: &[(String, &Model, &Clip)], path: &std::path::Path) -> Result<String, String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let (sw, sh) = (W / 2, H / 2);
    let (iw, ih) = (sw * 4, sh * rows.len().max(1));
    let mut img = vec![0u8; iw * ih * 3];
    let font = "fontfile='C\\:/Windows/Fonts/consola.ttf'";
    let mut dt = Vec::new();
    for (r, (label, m, c)) in rows.iter().enumerate() {
        let shot = Shot::new(m, c);
        let n = c.frames.len();
        let end_of = |nm: &str| c.beats.iter().find(|b| b.0 == nm).map(|b| b.2.saturating_sub(1));
        let picks = [end_of("hold").or(end_of("delay")).or(end_of("windup")).unwrap_or(0), c.hit, end_of("follow").unwrap_or(c.hit), n - 1];
        for (k, &f) in picks.iter().enumerate() {
            let fr = shot.frame(f.min(n - 1));
            for y in 0..sh {
                for x in 0..sw {
                    let s = ((y * 2) * W + x * 2) * 3;
                    let d = ((r * sh + y) * iw + k * sw + x) * 3;
                    img[d..d + 3].copy_from_slice(&fr[s..s + 3]);
                }
            }
        }
        let text: String = label.chars().filter(|ch| ch.is_ascii_alphanumeric() || " ._-".contains(*ch)).collect();
        dt.push(format!("drawtext={font}:fontsize=18:fontcolor=0xffdd66:box=1:boxcolor=0x000000@0.6:x=8:y={}:text='{text}'", r * sh + 28));
    }
    let mut one = |w: &mut dyn Write| w.write_all(&img);
    let mut a = raw_in(iw, ih);
    a.extend(["-vf".to_string(), dt.join(","), "-frames:v".to_string(), "1".to_string(), path.display().to_string()]);
    if ffmpeg(&a, &mut one).is_ok() {
        return Ok(path.display().to_string());
    }
    let pp = path.with_extension("ppm");
    let mut f = std::fs::File::create(&pp).map_err(|e| e.to_string())?;
    f.write_all(format!("P6\n{iw} {ih}\n255\n").as_bytes()).and_then(|_| f.write_all(&img)).map_err(|e| e.to_string())?;
    Ok(pp.display().to_string())
}

/// The review strip: key frames (side + front, the victim in each) at half size, 4 to a row, each labelled; the
/// flagged frames (the worst three) get a red border and their metric. Returns the PNG path (a PPM without ffmpeg).
pub fn review_strip(m: &Model, c: &Clip, picks: &[(usize, String, bool)], path: &std::path::Path) -> Result<String, String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    let (sw, sh, cols) = (W / 2, H / 2, 4usize);
    let rows = picks.len().div_ceil(cols).max(1);
    let (iw, ih) = (sw * cols, sh * rows);
    let mut img = vec![0u8; iw * ih * 3];
    let font = "fontfile='C\\:/Windows/Fonts/consola.ttf'";
    let mut dt = Vec::new();
    let shot = Shot::new(m, c);
    let n = c.frames.len();
    for (k, (f, label, flag)) in picks.iter().enumerate() {
        let (ox, oy) = ((k % cols) * sw, (k / cols) * sh);
        let fr = shot.frame((*f).min(n - 1));
        for y in 0..sh {
            for x in 0..sw {
                let s = ((y * 2) * W + x * 2) * 3;
                let d = ((oy + y) * iw + ox + x) * 3;
                if *flag && (x < 4 || y < 4 || x + 4 >= sw || y + 4 >= sh) {
                    img[d..d + 3].copy_from_slice(&[220, 40, 40]);
                } else {
                    img[d..d + 3].copy_from_slice(&fr[s..s + 3]);
                }
            }
        }
        let text: String = label.chars().filter(|ch| ch.is_ascii_alphanumeric() || " ._-".contains(*ch)).collect();
        dt.push(format!("drawtext={font}:fontsize=16:fontcolor={}:box=1:boxcolor=0x000000@0.6:x={}:y={}:text='{text}'", if *flag { "0xff7070" } else { "0xffdd66" }, ox + 8, oy + 8));
    }
    let mut one = |w: &mut dyn Write| w.write_all(&img);
    let mut a = raw_in(iw, ih);
    a.extend(["-vf".to_string(), dt.join(","), "-frames:v".to_string(), "1".to_string(), path.display().to_string()]);
    if ffmpeg(&a, &mut one).is_ok() {
        return Ok(path.display().to_string());
    }
    let pp = path.with_extension("ppm");
    let mut f = std::fs::File::create(&pp).map_err(|e| e.to_string())?;
    f.write_all(format!("P6\n{iw} {ih}\n255\n").as_bytes()).and_then(|_| f.write_all(&img)).map_err(|e| e.to_string())?;
    Ok(pp.display().to_string())
}
