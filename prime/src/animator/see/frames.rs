//! see/frames.rs: every input medium becomes one `Frames` (RGBA8 frames plus their TRUE times in seconds).
//! PNG folders (fps or frame_times), sprite sheets (a given grid, or cells split by gutters), GIF89a (our own LZW,
//! delays, disposal, transparency) and video (Windows Media Foundation through the OS: lead decision D1).
//! No outside data, no network: the decoders here are ours or the OS's.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Frames {
    pub w: usize,
    pub h: usize,
    /// one RGBA8 buffer per frame, row-major, w*h*4
    pub rgba: Vec<Vec<u8>>,
    /// true presentation time of each frame, seconds from the first
    pub t_s: Vec<f64>,
    pub has_alpha: bool,
    pub decoder: String,
    pub source: String,
}

impl Frames {
    pub fn n(&self) -> usize { self.rgba.len() }
    pub fn px(&self, f: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.w + x) * 4;
        let r = &self.rgba[f];
        [r[i], r[i + 1], r[i + 2], r[i + 3]]
    }
    pub fn luma(&self, f: usize, x: usize, y: usize) -> f64 {
        let p = self.px(f, x, y);
        0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64
    }
    /// FNV-1a over size, times and every pixel byte: the input part of every result digest.
    pub fn digest(&self) -> u64 {
        let mut h = Fnv::new();
        h.u64(self.w as u64);
        h.u64(self.h as u64);
        for t in &self.t_s { h.u64(t.to_bits()); }
        for f in &self.rgba { h.bytes(f); }
        h.0
    }
    pub fn dt_median(&self) -> f64 {
        let mut d: Vec<f64> = self.t_s.windows(2).map(|w| w[1] - w[0]).collect();
        if d.is_empty() { return 0.0; }
        d.sort_by(|a, b| a.partial_cmp(b).unwrap());
        d[d.len() / 2]
    }
    pub fn summary(&self) -> Value {
        json!({"n": self.n(), "w": self.w, "h": self.h, "has_alpha": self.has_alpha, "decoder": self.decoder,
               "source": self.source, "t0": self.t_s.first(), "t_end": self.t_s.last(), "dt_median": self.dt_median(),
               "digest": format!("{:016x}", self.digest())})
    }
    /// Integer box downscale (k >= 2), alpha averaged, for big inputs (a 960 px playblast at k=2).
    pub fn downscale(&self, k: usize) -> Frames {
        if k < 2 { return self.clone(); }
        let (w, h) = (self.w / k, self.h / k);
        let rgba = self.rgba.iter().map(|f| {
            let mut o = vec![0u8; w * h * 4];
            for y in 0..h { for x in 0..w { for c in 0..4 {
                let mut s = 0u32;
                for dy in 0..k { for dx in 0..k { s += f[((y * k + dy) * self.w + x * k + dx) * 4 + c] as u32; } }
                o[(y * w + x) * 4 + c] = (s / (k * k) as u32) as u8;
            } } }
            o
        }).collect();
        Frames { w, h, rgba, t_s: self.t_s.clone(), has_alpha: self.has_alpha, decoder: self.decoder.clone(), source: self.source.clone() }
    }
    /// Keep frames [a, b).
    pub fn range(&self, a: usize, b: usize) -> Frames {
        let b = b.min(self.n());
        let t0 = self.t_s[a];
        Frames { w: self.w, h: self.h, rgba: self.rgba[a..b].to_vec(), t_s: self.t_s[a..b].iter().map(|t| t - t0).collect(),
                 has_alpha: self.has_alpha, decoder: self.decoder.clone(), source: self.source.clone() }
    }
}

pub struct Fnv(pub u64);
impl Fnv {
    pub fn new() -> Self { Fnv(0xcbf29ce484222325) }
    pub fn bytes(&mut self, b: &[u8]) { for &x in b { self.0 ^= x as u64; self.0 = self.0.wrapping_mul(0x100000001b3); } }
    pub fn u64(&mut self, v: u64) { self.bytes(&v.to_le_bytes()) }
    pub fn f64(&mut self, v: f64) { self.u64(v.to_bits()) }
}

/// `{path, fps?, frame_times?, grid?:[cols,rows], cells?, sheet?, downscale?, range?:[a,b]}`.
/// path: a .gif, a video (.mp4/.mov/.wmv/.avi), one .png (a sheet when grid/sheet is given), a folder of PNGs, or a
/// pattern with one `*` (run_skid_*.png). PNG folders and sheets carry no timing: fps (default 12) or frame_times.
pub fn load(p: &Value) -> Result<Frames, String> {
    let path = p["path"].as_str().ok_or("frames: path missing")?.replace('\\', "/");
    let lower = path.to_lowercase();
    let mut fr = if lower.ends_with(".gif") {
        let b = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
        gif_decode(&b).map_err(|e| format!("{path}: {e}"))?
    } else if [".mp4", ".mov", ".wmv", ".avi", ".m4v"].iter().any(|e| lower.ends_with(e)) {
        video_decode(&path)?
    } else if lower.ends_with(".png") && !path.contains('*') {
        let img = png_read(Path::new(&path))?;
        sheet_split(img, p)?
    } else {
        let files = list_pngs(&path)?;
        let mut rgba = Vec::new();
        let (mut w, mut h) = (0, 0);
        for f in &files {
            let (fw, fh, b) = png_read(f)?;
            if rgba.is_empty() { w = fw; h = fh; } else if (fw, fh) != (w, h) { return Err(format!("{}: size differs", f.display())); }
            rgba.push(b);
        }
        Frames { w, h, rgba, t_s: vec![], has_alpha: false, decoder: "png-folder".into(), source: path.clone() }
    };
    fr.source = path.clone();
    let n = fr.n();
    if n == 0 { return Err(format!("{path}: no frames")); }
    if let Some(ft) = p["frame_times"].as_array() {
        if ft.len() != n { return Err(format!("frame_times has {} entries for {n} frames", ft.len())); }
        fr.t_s = ft.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect();
    } else if fr.t_s.len() != n || p["fps"].is_number() {
        let fps = p["fps"].as_f64().unwrap_or(12.0);
        fr.t_s = (0..n).map(|i| i as f64 / fps).collect();
    }
    if let Some(r) = p["range"].as_array() {
        let a = r[0].as_u64().unwrap_or(0) as usize;
        let b = r.get(1).and_then(|v| v.as_u64()).map(|v| v as usize).unwrap_or(n);
        fr = fr.range(a, b);
    }
    fr.has_alpha = fr.rgba.iter().any(|f| f.chunks(4).any(|c| c[3] < 250));
    let k = p["downscale"].as_u64().unwrap_or(1) as usize;
    let mut fr = fr.downscale(k);
    if let Some(c) = p["crop"].as_array() {
        let [x0, y0, x1, y1] = [0, 1, 2, 3].map(|i| c.get(i).and_then(|v| v.as_u64()).unwrap_or(0) as usize);
        let (x1, y1) = (x1.min(fr.w), y1.min(fr.h));
        if x1 > x0 && y1 > y0 {
            fr.rgba = fr.rgba.iter().map(|f| (y0..y1).flat_map(|y| f[(y * fr.w + x0) * 4..(y * fr.w + x1) * 4].to_vec()).collect()).collect();
            fr.w = x1 - x0;
            fr.h = y1 - y0;
        }
    }
    Ok(fr)
}

fn png_read(f: &Path) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::open(f).map_err(|e| format!("{}: {e}", f.display()))?.to_rgba8();
    Ok((img.width() as usize, img.height() as usize, img.into_raw()))
}

fn list_pngs(path: &str) -> Result<Vec<PathBuf>, String> {
    let (dir, pre, suf) = match path.rfind('*') {
        Some(i) => {
            let slash = path[..i].rfind('/').map(|s| s + 1).unwrap_or(0);
            (path[..slash].to_string(), path[slash..i].to_string(), path[i + 1..].to_string())
        }
        None => (format!("{}/", path.trim_end_matches('/')), String::new(), ".png".to_string()),
    };
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir).map_err(|e| format!("{dir}: {e}"))?
        .filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with(&pre) && n.ends_with(&suf) && n.to_lowercase().ends_with(".png")).unwrap_or(false))
        .collect();
    v.sort();
    Ok(v)
}

/// A sheet becomes frames: a given grid [cols, rows] (+ cells to drop trailing blanks), or gutters found as
/// rows/columns of pure background (alpha 0, or the corner colour).
fn sheet_split(img: (usize, usize, Vec<u8>), p: &Value) -> Result<Frames, String> {
    let (w, h, b) = img;
    let bg = [b[0], b[1], b[2], b[3]];
    let is_bg = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        if bg[3] < 16 { b[i + 3] < 16 } else { (0..3).all(|c| (b[i + c] as i32 - bg[c] as i32).abs() < 10) }
    };
    let spans = |n: usize, empty: &dyn Fn(usize) -> bool| -> Vec<(usize, usize)> {
        let mut out = vec![];
        let mut s: Option<usize> = None;
        for i in 0..=n {
            let e = i == n || empty(i);
            match (s, e) { (None, false) => s = Some(i), (Some(a), true) => { if i - a > 2 { out.push((a, i)); } s = None; } _ => {} }
        }
        out
    };
    let (cols, rows): (Vec<(usize, usize)>, Vec<(usize, usize)>) = if let Some(g) = p["grid"].as_array() {
        let (c, r) = (g[0].as_u64().unwrap_or(1) as usize, g.get(1).and_then(|v| v.as_u64()).unwrap_or(1) as usize);
        ((0..c).map(|i| (i * w / c, (i + 1) * w / c)).collect(), (0..r).map(|j| (j * h / r, (j + 1) * h / r)).collect())
    } else if p["sheet"].as_bool().unwrap_or(false) {
        (spans(w, &|x| (0..h).all(|y| is_bg(x, y))), spans(h, &|y| (0..w).all(|x| is_bg(x, y))))
    } else {
        return Ok(Frames { w, h, rgba: vec![b], t_s: vec![], has_alpha: false, decoder: "png".into(), source: String::new() });
    };
    let cw = cols.iter().map(|c| c.1 - c.0).max().unwrap_or(1);
    let ch = rows.iter().map(|r| r.1 - r.0).max().unwrap_or(1);
    let mut rgba = vec![];
    for r in &rows { for c in &cols {
        let mut o = vec![0u8; cw * ch * 4];
        for y in 0..(r.1 - r.0) { for x in 0..(c.1 - c.0) {
            let si = ((r.0 + y) * w + c.0 + x) * 4;
            o[(y * cw + x) * 4..(y * cw + x) * 4 + 4].copy_from_slice(&b[si..si + 4]);
        } }
        rgba.push(o);
    } }
    if let Some(n) = p["cells"].as_u64() { rgba.truncate(n as usize); }
    Ok(Frames { w: cw, h: ch, rgba, t_s: vec![], has_alpha: false, decoder: format!("sheet {}x{}", cols.len(), rows.len()), source: String::new() })
}

// ---------------------------------------------------------------------------------------------- GIF89a, ours
/// GIF87a/89a: global/local colour tables, GCE delay + disposal + transparency, interlace, LZW. Frames are the
/// composed canvas after each image; t_s from the delays (a delay of 0 or 1 cs plays as 10 cs, as browsers do).
pub fn gif_decode(b: &[u8]) -> Result<Frames, String> {
    if b.len() < 13 || &b[0..3] != b"GIF" { return Err("not a GIF".into()); }
    let u16le = |i: usize| b[i] as usize | (b[i + 1] as usize) << 8;
    let (w, h) = (u16le(6), u16le(8));
    let pk = b[10];
    let mut i = 13;
    let mut gct: Vec<[u8; 3]> = vec![];
    if pk & 0x80 != 0 {
        let n = 2usize << (pk & 7);
        gct = (0..n).map(|k| [b[i + 3 * k], b[i + 3 * k + 1], b[i + 3 * k + 2]]).collect();
        i += 3 * n;
    }
    let mut canvas = vec![0u8; w * h * 4];
    let (mut rgba, mut t_s) = (vec![], vec![]);
    let (mut t, mut delay, mut disposal, mut transp): (f64, f64, u8, Option<u8>) = (0.0, 0.1, 0, None);
    let sub_blocks = |mut i: usize| -> (Vec<u8>, usize) {
        let mut d = vec![];
        while i < b.len() && b[i] != 0 { let n = b[i] as usize; d.extend_from_slice(&b[i + 1..(i + 1 + n).min(b.len())]); i += 1 + n; }
        (d, i + 1)
    };
    while i < b.len() {
        match b[i] {
            0x3B => break,
            0x21 => {
                if b.get(i + 1) == Some(&0xF9) && i + 7 < b.len() {
                    let p = b[i + 3];
                    disposal = (p >> 2) & 7;
                    let cs = u16le(i + 4);
                    delay = if cs <= 1 { 0.1 } else { cs as f64 / 100.0 };
                    transp = if p & 1 != 0 { Some(b[i + 6]) } else { None };
                }
                let (_, ni) = sub_blocks(i + 2);
                i = ni;
            }
            0x2C => {
                let (fx, fy, fw, fh, p) = (u16le(i + 1), u16le(i + 3), u16le(i + 5), u16le(i + 7), b[i + 9]);
                i += 10;
                let mut lct = gct.clone();
                if p & 0x80 != 0 {
                    let n = 2usize << (p & 7);
                    lct = (0..n).map(|k| [b[i + 3 * k], b[i + 3 * k + 1], b[i + 3 * k + 2]]).collect();
                    i += 3 * n;
                }
                let min = b[i];
                let (data, ni) = sub_blocks(i + 1);
                i = ni;
                let idx = lzw(&data, min, fw * fh);
                let rows: Vec<usize> = if p & 0x40 != 0 {
                    let mut r = vec![];
                    for (s, st) in [(0, 8), (4, 8), (2, 4), (1, 2)] { let mut y = s; while y < fh { r.push(y); y += st; } }
                    r
                } else { (0..fh).collect() };
                let saved = if disposal == 3 { Some(canvas.clone()) } else { None };
                for (k, &y) in rows.iter().enumerate() {
                    for x in 0..fw {
                        let Some(&c) = idx.get(k * fw + x) else { continue };
                        if Some(c) == transp { continue; }
                        let (cx, cy) = (fx + x, fy + y);
                        if cx >= w || cy >= h { continue; }
                        let col = lct.get(c as usize).copied().unwrap_or([0, 0, 0]);
                        let o = (cy * w + cx) * 4;
                        canvas[o..o + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
                    }
                }
                rgba.push(canvas.clone());
                t_s.push(t);
                t += delay;
                match disposal {
                    2 => for y in fy..(fy + fh).min(h) { for x in fx..(fx + fw).min(w) { let o = (y * w + x) * 4; canvas[o..o + 4].fill(0); } },
                    3 => if let Some(s) = saved { canvas = s; },
                    _ => {}
                }
                disposal = 0;
                transp = None;
                delay = 0.1;
            }
            _ => break,
        }
    }
    Ok(Frames { w, h, rgba, t_s, has_alpha: false, decoder: "gif89a (in-house LZW)".into(), source: String::new() })
}

fn lzw(data: &[u8], min: u8, npix: usize) -> Vec<u8> {
    let min = min.clamp(2, 11) as u32;
    let clear = 1usize << min;
    let eoi = clear + 1;
    let (mut size, mut next) = (min + 1, eoi + 1);
    let mut prefix = vec![0u16; 4096];
    let mut suffix = vec![0u8; 4096];
    let mut first = vec![0u8; 4096];
    let mut len = vec![0u16; 4096];
    for c in 0..clear { suffix[c] = c as u8; first[c] = c as u8; len[c] = 1; }
    let mut out = Vec::with_capacity(npix);
    let mut stack = vec![0u8; 4097];
    let (mut buf, mut nb, mut pos): (u32, u32, usize) = (0, 0, 0);
    let mut prev: Option<usize> = None;
    loop {
        while nb < size { if pos >= data.len() { return out; } buf |= (data[pos] as u32) << nb; pos += 1; nb += 8; }
        let code = (buf & ((1u32 << size) - 1)) as usize;
        buf >>= size;
        nb -= size;
        if code == clear { size = min + 1; next = eoi + 1; prev = None; continue; }
        if code == eoi { break; }
        let Some(p) = prev else {
            if code < clear { out.push(code as u8); }
            prev = Some(code);
            continue;
        };
        if code < next {
            if next < 4096 { prefix[next] = p as u16; suffix[next] = first[code]; first[next] = first[p]; len[next] = len[p] + 1; next += 1; }
        } else {
            if next < 4096 { prefix[next] = p as u16; suffix[next] = first[p]; first[next] = first[p]; len[next] = len[p] + 1; next += 1; }
        }
        let c0 = code.min(next - 1);
        let l = len[c0] as usize;
        let mut c = c0;
        for k in (0..l).rev() { stack[k] = suffix[c]; c = prefix[c] as usize; }
        out.extend_from_slice(&stack[..l]);
        if next == (1usize << size) && size < 12 { size += 1; }
        prev = Some(code);
        if out.len() >= npix { break; }
    }
    out
}

// ---------------------------------------------------------------------------------------------- video, the OS
#[cfg(windows)]
fn video_decode(path: &str) -> Result<Frames, String> {
    use windows::core::HSTRING;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
    const VIDEO: u32 = 0xFFFF_FFFC; // MF_SOURCE_READER_FIRST_VIDEO_STREAM
    const ALL: u32 = 0xFFFF_FFFE; // MF_SOURCE_READER_ALL_STREAMS
    const EOS: u32 = 0x2; // MF_SOURCE_READERF_ENDOFSTREAM
    let abs = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
    let url = abs.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| format!("MFStartup: {e}"))?;
        let r = (|| -> windows::core::Result<Frames> {
            let mut attrs: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attrs, 2)?;
            let attrs = attrs.ok_or_else(windows::core::Error::empty)?;
            attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(url.as_str()), &attrs)?;
            reader.SetStreamSelection(ALL, false)?;
            reader.SetStreamSelection(VIDEO, true)?;
            let mt = MFCreateMediaType()?;
            mt.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            mt.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            reader.SetCurrentMediaType(VIDEO, None, &mt)?;
            let cur = reader.GetCurrentMediaType(VIDEO)?;
            let fs = cur.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let (w, h) = ((fs >> 32) as usize, (fs & 0xFFFF_FFFF) as usize);
            let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or((w * 4) as i32);
            let (mut rgba, mut t_s) = (vec![], vec![]);
            loop {
                let (mut flags, mut ts) = (0u32, 0i64);
                let mut sample: Option<IMFSample> = None;
                reader.ReadSample(VIDEO, 0, None, Some(&mut flags), Some(&mut ts), Some(&mut sample))?;
                if let Some(s) = sample {
                    let buf = s.ConvertToContiguousBuffer()?;
                    let (mut p, mut cur_len) = (std::ptr::null_mut::<u8>(), 0u32);
                    buf.Lock(&mut p, None, Some(&mut cur_len))?;
                    let src = std::slice::from_raw_parts(p, cur_len as usize);
                    let st = stride.unsigned_abs() as usize;
                    let mut o = vec![0u8; w * h * 4];
                    for y in 0..h {
                        let sy = if stride < 0 { h - 1 - y } else { y };
                        let row = &src[(sy * st).min(src.len())..((sy * st) + w * 4).min(src.len())];
                        for x in 0..row.len() / 4 {
                            let d = (y * w + x) * 4;
                            o[d] = row[x * 4 + 2];
                            o[d + 1] = row[x * 4 + 1];
                            o[d + 2] = row[x * 4];
                            o[d + 3] = 255;
                        }
                    }
                    let _ = buf.Unlock();
                    rgba.push(o);
                    t_s.push(ts as f64 * 1e-7);
                }
                if flags & EOS != 0 { break; }
            }
            let t0 = t_s.first().copied().unwrap_or(0.0);
            for t in t_s.iter_mut() { *t -= t0; }
            Ok(Frames { w, h, rgba, t_s, has_alpha: false, decoder: "windows-media-foundation".into(), source: String::new() })
        })();
        let _ = MFShutdown();
        r.map_err(|e| format!("Media Foundation {path}: {e}"))
    }
}

#[cfg(not(windows))]
fn video_decode(path: &str) -> Result<Frames, String> {
    Err(format!("{path}: video decode uses the OS decoder (Media Foundation); no decoder on this platform"))
}
