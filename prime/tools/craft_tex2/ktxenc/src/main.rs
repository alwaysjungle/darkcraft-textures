//! ktxenc (C2 craft texture library): the PNG masters (assets_src/textures/craft2, listed in
//! assets/media/craft_textures.json) -> GPU-ready KTX2 files with full mip chains down to 1 x 1, no
//! supercompression (the file is the GPU upload):
//! - sets: `albedo.ktx2` BC7 sRGB (alpha kept for cutout/blend sets, coverage-preserving mips for cutout),
//!   `normal.ktx2` BC5 (R, G = x, y of the OpenGL +Y tangent normal; the shader rebuilds z; Bevy's
//!   StandardMaterial does it by itself for Bc5RgUnorm), `orm.ktx2` BC7 linear: R = AO, G = roughness,
//!   B = metal (metal sets) or the Toksvig normal variance sqrt(s2)/0.5 (all others), A = height;
//! - masks: `albedo.ktx2` BC7 sRGB and `mh.ktx2` BC5 (R = mask coverage, G = height or 0); a direction
//!   field (kind direction, ATL2: felt nap) ships `dir.ktx2` BC5 only (RG = the field, linear).
//! Mips: albedo in linear light (alpha-weighted), normals averaged then renormalised, roughness widened by
//! the spread of the averaged normals (vMF: alpha'^2 = alpha^2 + 2 / kappa) so far mips do not sparkle.
//! Every level is decoded back (bcdec) for the PSNR report. Encoder: intel_tex_2 (Intel ISPC texture
//! compressor, MIT/Apache-2.0), decoder: bcdec_rs (MIT).
//! Usage: ktxenc <repo_root> <bench_dir> [--only a,b] [--decode a,b] [--fast]   |   ktxenc --cmp a.ktx2 b.ktx2
//! BC7 uses ISPC's slow (quality) profile; --fast (basic) is for drafts only and ktx_reg.py refuses its rows.
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::time::Instant;

const RGB: &[usize] = &[0, 1, 2];
const RG: &[usize] = &[0, 1];
const R: &[usize] = &[0];
const G: &[usize] = &[1];
const B: &[usize] = &[2];
const A: &[usize] = &[3];

#[derive(Clone, Copy, PartialEq)]
enum Codec {
    Bc7Srgb,
    Bc7,
    Bc5,
}

impl Codec {
    fn vk(self) -> u32 {
        match self {
            Codec::Bc7Srgb => 146, // VK_FORMAT_BC7_SRGB_BLOCK
            Codec::Bc7 => 145,     // VK_FORMAT_BC7_UNORM_BLOCK
            Codec::Bc5 => 141,     // VK_FORMAT_BC5_UNORM_BLOCK
        }
    }
}

/// One mip level, un-padded RGBA8.
struct Lvl {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

fn lut_s2l() -> [f32; 256] {
    let mut t = [0.0; 256];
    for (i, v) in t.iter_mut().enumerate() {
        let c = i as f32 / 255.0;
        *v = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    }
    t
}

fn l2s8(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

fn u8f(c: f32) -> u8 {
    (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn down4(src: &[[f32; 4]], w: usize, h: usize, f: &dyn Fn([[f32; 4]; 4]) -> [f32; 4]) -> Vec<[f32; 4]> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut o = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        for x in 0..nw {
            let (x0, y0) = ((2 * x).min(w - 1), (2 * y).min(h - 1));
            let (x1, y1) = ((2 * x + 1).min(w - 1), (2 * y + 1).min(h - 1));
            o.push(f([src[y0 * w + x0], src[y0 * w + x1], src[y1 * w + x0], src[y1 * w + x1]]));
        }
    }
    o
}

fn avg4(q: [[f32; 4]; 4]) -> [f32; 4] {
    let mut c = [0.0; 4];
    for p in q {
        for k in 0..4 {
            c[k] += p[k] * 0.25;
        }
    }
    c
}

/// Walks a chain from mip 0 down to 1 x 1, calling `emit(level, w, h, data)` per level.
fn chain(mut cur: Vec<[f32; 4]>, w: usize, h: usize, f: &dyn Fn([[f32; 4]; 4]) -> [f32; 4], emit: &mut dyn FnMut(usize, usize, usize, &[[f32; 4]])) {
    let (mut cw, mut ch, mut k) = (w, h, 0);
    loop {
        emit(k, cw, ch, &cur);
        if cw == 1 && ch == 1 {
            break;
        }
        cur = down4(&cur, cw, ch, f);
        cw = (cw / 2).max(1);
        ch = (ch / 2).max(1);
        k += 1;
    }
}

fn coverage(c: &[[f32; 4]], s: f32) -> f32 {
    c.iter().filter(|p| (p[3] * s).min(1.0) > 0.5).count() as f32 / c.len().max(1) as f32
}

/// The alpha scale that keeps a cutout level's coverage at `target` (Castano 2010).
fn fit_cov(c: &[[f32; 4]], target: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, 8.0f32);
    for _ in 0..24 {
        let m = 0.5 * (lo + hi);
        if coverage(c, m) < target {
            lo = m;
        } else {
            hi = m;
        }
    }
    0.5 * (lo + hi)
}

/// BC7 (sRGB or linear): mip 0 is the source bytes, smaller mips filter in linear light.
fn albedo_levels(img: &image::RgbaImage, alpha: bool, cutout: bool, srgb: bool) -> Vec<Lvl> {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let lut = lut_s2l();
    let lin = |v: u8| if srgb { lut[v as usize] } else { v as f32 / 255.0 };
    let cur: Vec<[f32; 4]> = img.pixels().map(|p| [lin(p[0]), lin(p[1]), lin(p[2]), p[3] as f32 / 255.0]).collect();
    let cov0 = coverage(&cur, 1.0);
    let f = move |q: [[f32; 4]; 4]| {
        let ws: f32 = q.iter().map(|c| c[3]).sum();
        if alpha && ws > 1e-4 {
            let mut c = [0.0, 0.0, 0.0, ws * 0.25];
            for p in q {
                for k in 0..3 {
                    c[k] += p[k] * p[3] / ws;
                }
            }
            c
        } else {
            avg4(q)
        }
    };
    let mut out = Vec::new();
    let src: Vec<[u8; 4]> = img.pixels().map(|p| p.0).collect();
    chain(cur, w, h, &f, &mut |k, cw, ch, c| {
        if k == 0 {
            out.push(Lvl { w: cw, h: ch, px: src.clone() });
            return;
        }
        let s = if cutout { fit_cov(c, cov0) } else { 1.0 };
        let enc = |v: f32| if srgb { l2s8(v) } else { u8f(v) };
        out.push(Lvl { w: cw, h: ch, px: c.iter().map(|p| [enc(p[0]), enc(p[1]), enc(p[2]), u8f(p[3] * s)]).collect() });
    });
    out
}

/// BC5 normal levels plus, per level, the length of the averaged unit normals (1 = no spread).
fn normal_levels(img: &image::RgbImage) -> (Vec<Lvl>, Vec<Vec<f32>>) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let cur: Vec<[f32; 4]> = img
        .pixels()
        .map(|p| {
            let v = [p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0, p[2] as f32 / 127.5 - 1.0];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
            [v[0] / l, v[1] / l, v[2] / l, 0.0]
        })
        .collect();
    let (mut out, mut lens) = (Vec::new(), Vec::new());
    chain(cur, w, h, &avg4, &mut |k, cw, ch, c| {
        let mut px = Vec::with_capacity(c.len());
        let mut ln = Vec::with_capacity(c.len());
        for (i, v) in c.iter().enumerate() {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            ln.push(l.min(1.0));
            if k == 0 {
                let s = img.as_raw();
                px.push([s[i * 3], s[i * 3 + 1], 0, 255]);
            } else {
                let l = l.max(1e-6);
                px.push([u8f(v[0] / l * 0.5 + 0.5), u8f(v[1] / l * 0.5 + 0.5), 0, 255]);
            }
        }
        out.push(Lvl { w: cw, h: ch, px });
        lens.push(ln);
    });
    (out, lens)
}

/// GGX alpha^2 added by a footprint whose unit normals average to length r (von Mises-Fisher fit).
fn widen(r: f32) -> f32 {
    if r >= 0.9999 {
        return 0.0;
    }
    let r = r.max(1e-3);
    let kappa = (3.0 * r - r * r * r) / (1.0 - r * r);
    2.0 / kappa.max(1e-3)
}

/// BC7 linear ORM + height levels, R ao (+ cavity), A height.
/// Metal sets (metal != 0): G rough (alpha^2 averaged, widened by the normal spread), B metal, as before.
/// Other sets: G rough (alpha^2 averaged, NOT widened) and B = the normal variance for Toksvig, sqrt(s2) / 0.5, where
/// s2 = the set's sub-texel slope variance (its `nvar` master, same encoding; 0 when absent) averaged over the mip
/// footprint + the spread of the footprint's averaged unit normals (vMF: s2 = 1 / kappa). Shader: a^2 += 2 s2.
fn orm_levels(ao: &image::GrayImage, rough: &image::GrayImage, height: &image::GrayImage, metal: f32, nvar: Option<&image::GrayImage>, lens: &[Vec<f32>]) -> Vec<Lvl> {
    let (w, h) = (ao.width() as usize, ao.height() as usize);
    let var = metal == 0.0;
    let nv = |i: usize| nvar.map(|v| v.as_raw()[i]).unwrap_or(0);
    let cur: Vec<[f32; 4]> = (0..w * h)
        .map(|i| {
            let r = rough.as_raw()[i] as f32 / 255.0;
            let b = nv(i) as f32 / 255.0 * 0.5;
            [ao.as_raw()[i] as f32 / 255.0, r * r * r * r, if var { b * b } else { metal }, height.as_raw()[i] as f32 / 255.0]
        })
        .collect();
    let mb = u8f(metal);
    let mut out = Vec::new();
    chain(cur, w, h, &avg4, &mut |k, cw, ch, c| {
        let px = if k == 0 {
            (0..cw * ch).map(|i| [ao.as_raw()[i], rough.as_raw()[i], if var { nv(i) } else { mb }, height.as_raw()[i]]).collect()
        } else {
            let ln = lens.get(k);
            c.iter()
                .enumerate()
                .map(|(i, p)| {
                    let wd = ln.and_then(|l| l.get(i)).map(|&r| widen(r)).unwrap_or(0.0);
                    if var {
                        [u8f(p[0]), u8f(p[1].min(1.0).powf(0.25)), u8f((p[2] + 0.5 * wd).sqrt() / 0.5), u8f(p[3])]
                    } else {
                        [u8f(p[0]), u8f((p[1] + wd).min(1.0).powf(0.25)), mb, u8f(p[3])]
                    }
                })
                .collect()
        };
        out.push(Lvl { w: cw, h: ch, px });
    });
    out
}

/// Two scalar maps -> BC5 levels (R, G), box filtered.
fn rg_levels(r: &image::GrayImage, g: Option<&image::GrayImage>) -> Vec<Lvl> {
    let (w, h) = (r.width() as usize, r.height() as usize);
    let gv = |i: usize| g.map(|g| g.as_raw()[i]).unwrap_or(0);
    let cur: Vec<[f32; 4]> = (0..w * h).map(|i| [r.as_raw()[i] as f32 / 255.0, gv(i) as f32 / 255.0, 0.0, 1.0]).collect();
    let mut out = Vec::new();
    chain(cur, w, h, &avg4, &mut |k, cw, ch, c| {
        let px = if k == 0 { (0..cw * ch).map(|i| [r.as_raw()[i], gv(i), 0, 255]).collect() } else { c.iter().map(|p| [u8f(p[0]), u8f(p[1]), 0, 255]).collect() };
        out.push(Lvl { w: cw, h: ch, px });
    });
    out
}

fn padded(l: &Lvl) -> (usize, usize, Vec<u8>) {
    let (pw, ph) = (((l.w + 3) / 4 * 4).max(4), ((l.h + 3) / 4 * 4).max(4));
    let mut d = vec![0u8; pw * ph * 4];
    for y in 0..ph {
        for x in 0..pw {
            let s = l.px[y.min(l.h - 1) * l.w + x.min(l.w - 1)];
            d[(y * pw + x) * 4..(y * pw + x) * 4 + 4].copy_from_slice(&s);
        }
    }
    (pw, ph, d)
}

fn encode(codec: Codec, l: &Lvl, alpha: bool, fast: bool, threads: usize) -> Vec<u8> {
    let (pw, ph, d) = padded(l);
    let row_bytes = pw / 4 * 16;
    let brows = ph / 4;
    let per = (brows + threads - 1) / threads.max(1);
    let mut out = vec![0u8; brows * row_bytes];
    let d = &d;
    std::thread::scope(|s| {
        for (ti, chunk) in out.chunks_mut(per * row_bytes).enumerate() {
            s.spawn(move || {
                let y0 = ti * per * 4;
                let sh = chunk.len() / row_bytes * 4;
                let rows = &d[y0 * pw * 4..(y0 + sh) * pw * 4];
                if codec == Codec::Bc5 {
                    let rg: Vec<u8> = rows.chunks(4).flat_map(|p| [p[0], p[1]]).collect();
                    let surf = intel_tex_2::RgSurface { data: &rg, width: pw as u32, height: sh as u32, stride: (pw * 2) as u32 };
                    intel_tex_2::bc5::compress_blocks_into(&surf, chunk);
                } else {
                    use intel_tex_2::bc7;
                    let set = match (alpha, fast) {
                        (true, false) => bc7::alpha_slow_settings(),
                        (true, true) => bc7::alpha_basic_settings(),
                        (false, false) => bc7::opaque_slow_settings(),
                        (false, true) => bc7::opaque_basic_settings(),
                    };
                    let surf = intel_tex_2::RgbaSurface { data: rows, width: pw as u32, height: sh as u32, stride: (pw * 4) as u32 };
                    bc7::compress_blocks_into(&set, &surf, chunk);
                }
            });
        }
    });
    out
}

fn decode(codec: Codec, w: usize, h: usize, blocks: &[u8]) -> Vec<[u8; 4]> {
    let (pw, ph) = (((w + 3) / 4 * 4).max(4), ((h + 3) / 4 * 4).max(4));
    let bw = pw / 4;
    let mut px = vec![0u8; pw * ph * 4];
    let mut rg = vec![0u8; pw * ph * 2];
    for by in 0..ph / 4 {
        for bx in 0..bw {
            let b = &blocks[(by * bw + bx) * 16..(by * bw + bx) * 16 + 16];
            if codec == Codec::Bc5 {
                bcdec_rs::bc5(b, &mut rg[(by * 4 * pw + bx * 4) * 2..], pw * 2, false);
            } else {
                bcdec_rs::bc7(b, &mut px[(by * 4 * pw + bx * 4) * 4..], pw * 4);
            }
        }
    }
    let mut o = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let i = y * pw + x;
            o.push(if codec == Codec::Bc5 { [rg[i * 2], rg[i * 2 + 1], 0, 255] } else { [px[i * 4], px[i * 4 + 1], px[i * 4 + 2], px[i * 4 + 3]] });
        }
    }
    o
}

fn psnr_se(a: &[[u8; 4]], b: &[[u8; 4]], ch: &[usize]) -> (f64, f64) {
    let mut se = 0f64;
    for (p, q) in a.iter().zip(b) {
        for &c in ch {
            let d = p[c] as f64 - q[c] as f64;
            se += d * d;
        }
    }
    (se, (a.len() * ch.len()) as f64)
}

fn psnr(se: f64, n: f64) -> f64 {
    let mse = se / n.max(1.0);
    if mse <= 1e-12 {
        99.0
    } else {
        (10.0 * (255.0f64 * 255.0 / mse).log10() * 100.0).round() / 100.0
    }
}

fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn u64le(v: &mut Vec<u8>, x: u64) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn align(n: usize, a: usize) -> usize {
    (n + a - 1) / a * a
}

/// A KTX2 file: header, level index, basic DFD, KTXwriter, levels smallest first (16-byte aligned).
fn write_ktx2(path: &Path, codec: Codec, levels: &[(usize, usize, Vec<u8>)]) -> std::io::Result<()> {
    let n = levels.len();
    let samples: &[(u32, u32, u32)] = if codec == Codec::Bc5 { &[(0, 63, 0), (64, 63, 1)] } else { &[(0, 127, 0)] };
    let model: u32 = if codec == Codec::Bc5 { 131 } else { 134 }; // KHR_DF_MODEL_BC5 / BC7
    let transfer: u32 = if codec == Codec::Bc7Srgb { 2 } else { 1 }; // SRGB / LINEAR
    let bsize = 24 + 16 * samples.len() as u32;
    let mut dfd = Vec::new();
    u32le(&mut dfd, 4 + bsize);
    u32le(&mut dfd, 0); // vendor 0 (Khronos), descriptor type 0 (basic)
    u32le(&mut dfd, 2 | (bsize << 16)); // version 2 (KDF 1.3), block size
    u32le(&mut dfd, model | (1 << 8) | (transfer << 16)); // BT.709 primaries, straight alpha
    u32le(&mut dfd, 3 | (3 << 8)); // 4 x 4 x 1 x 1 texel blocks
    u32le(&mut dfd, 16); // bytes per block (plane 0)
    u32le(&mut dfd, 0);
    for &(off, len, chan) in samples {
        u32le(&mut dfd, off | (len << 16) | (chan << 24));
        u32le(&mut dfd, 0);
        u32le(&mut dfd, 0);
        u32le(&mut dfd, u32::MAX);
    }
    let mut kvd = Vec::new();
    let kv = b"KTXwriter\0WorldPlanner craft_tex2 ktxenc (intel_tex_2)\0";
    u32le(&mut kvd, kv.len() as u32);
    kvd.extend_from_slice(kv);
    while kvd.len() % 4 != 0 {
        kvd.push(0);
    }
    let dfd_off = 80 + 24 * n;
    let kvd_off = dfd_off + dfd.len();
    let mut off = align(kvd_off + kvd.len(), 16);
    let mut offs = vec![0usize; n];
    for i in (0..n).rev() {
        offs[i] = off;
        off = align(off + levels[i].2.len(), 16);
    }
    let mut f = Vec::with_capacity(off);
    f.extend_from_slice(&[0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A]);
    for v in [codec.vk(), 1, levels[0].0 as u32, levels[0].1 as u32, 0, 0, 1, n as u32, 0] {
        u32le(&mut f, v);
    }
    for v in [dfd_off as u32, dfd.len() as u32, kvd_off as u32, kvd.len() as u32] {
        u32le(&mut f, v);
    }
    u64le(&mut f, 0);
    u64le(&mut f, 0);
    for i in 0..n {
        let len = levels[i].2.len() as u64;
        u64le(&mut f, offs[i] as u64);
        u64le(&mut f, len);
        u64le(&mut f, len);
    }
    f.extend_from_slice(&dfd);
    f.extend_from_slice(&kvd);
    for i in (0..n).rev() {
        f.resize(offs[i], 0);
        f.extend_from_slice(&levels[i].2);
    }
    f.resize(off, 0);
    std::fs::write(path, f)
}

struct Out {
    bytes: usize,
    psnr0: Vec<(String, f64)>,
    psnr_all: Vec<(String, f64)>,
}

/// Encodes, writes and verifies one map; `checks` = (name, channels) for the PSNR report.
fn ship(path: &Path, codec: Codec, lv: &[Lvl], alpha: bool, fast: bool, threads: usize, checks: &[(&str, &[usize])], dec: Option<&Path>) -> Out {
    let mut enc = Vec::new();
    let mut acc = vec![(0f64, 0f64); checks.len()];
    let mut p0 = Vec::new();
    for (k, l) in lv.iter().enumerate() {
        let b = encode(codec, l, alpha, fast, threads);
        let d = decode(codec, l.w, l.h, &b);
        for (ci, (name, ch)) in checks.iter().enumerate() {
            let (se, n) = psnr_se(&l.px, &d, ch);
            acc[ci].0 += se;
            acc[ci].1 += n;
            if k == 0 {
                p0.push((name.to_string(), psnr(se, n)));
            }
        }
        if k == 0 {
            if let Some(dp) = dec {
                let flat: Vec<u8> = if codec == Codec::Bc5 {
                    d.iter()
                        .flat_map(|p| {
                            let (x, y) = (p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0);
                            [p[0], p[1], u8f(((1.0 - x * x - y * y).max(0.0).sqrt()) * 0.5 + 0.5), 255]
                        })
                        .collect()
                } else {
                    d.iter().flatten().copied().collect()
                };
                image::RgbaImage::from_raw(l.w as u32, l.h as u32, flat).unwrap().save(dp).unwrap();
            }
        }
        enc.push((l.w, l.h, b));
    }
    write_ktx2(path, codec, &enc).unwrap();
    let bytes = enc.iter().map(|e| e.2.len()).sum();
    Out { bytes, psnr0: p0, psnr_all: checks.iter().zip(&acc).map(|((n, _), a)| (n.to_string(), psnr(a.0, a.1))).collect() }
}

fn gray(root: &Path, s: &Value, k: &str) -> Option<image::GrayImage> {
    let rel = s.get(k)?.as_str()?;
    Some(image::open(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}")).to_luma8())
}

fn rel_of(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

fn do_set(root: &Path, bench: &Path, id: &str, s: &Value, fast: bool, threads: usize, dec: bool) -> Value {
    let t0 = Instant::now();
    let dir = root.join("assets/textures/craft2").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    let ddir = bench.join("ktx_dec").join(id);
    if dec {
        std::fs::create_dir_all(&ddir).unwrap();
    }
    let dp = |n: &str| dec.then(|| ddir.join(format!("{n}.png")));
    let alb = image::open(root.join(s["albedo"].as_str().unwrap())).unwrap().to_rgba8();
    let mode = s.get("alpha").and_then(|v| v.as_str()).unwrap_or("opaque").to_string();
    let alpha = mode != "opaque";
    let (al, (nl, lens)) = (albedo_levels(&alb, alpha, mode == "cutout", true), normal_levels(&image::open(root.join(s["normal"].as_str().unwrap())).unwrap().to_rgb8()));
    let metal = if s.get("metal").and_then(|v| v.as_i64()).unwrap_or(0) != 0 { 1.0 } else { 0.0 };
    let nvar = gray(root, s, "nvar");
    let ol = orm_levels(&gray(root, s, "ao").unwrap(), &gray(root, s, "rough").unwrap(), &gray(root, s, "height").unwrap(), metal, nvar.as_ref(), &lens);
    let achk: Vec<(&str, &[usize])> = if alpha { vec![("albedo", RGB), ("alpha", A)] } else { vec![("albedo", RGB)] };
    let (pa, pn, po) = (dir.join("albedo.ktx2"), dir.join("normal.ktx2"), dir.join("orm.ktx2"));
    let a = ship(&pa, Codec::Bc7Srgb, &al, alpha, fast, threads, &achk, dp("albedo").as_deref());
    let n = ship(&pn, Codec::Bc5, &nl, false, fast, threads, &[("normal", RG)], dp("normal").as_deref());
    let o = ship(&po, Codec::Bc7, &ol, true, fast, threads, &[("ao", R), ("rough", G), ("orm_b", B), ("height", A)], dp("orm").as_deref());
    let bytes = a.bytes + n.bytes + o.bytes;
    let mut p0 = Map::new();
    let mut pall = Map::new();
    for x in [&a, &n, &o] {
        for (k, v) in &x.psnr0 {
            p0.insert(k.clone(), json!(v));
        }
        for (k, v) in &x.psnr_all {
            pall.insert(k.clone(), json!(v));
        }
    }
    let mb = (bytes as f64 / 1048576.0 * 10.0).round() / 10.0;
    println!(
        "KTX {id} {}x{} {} mips vram {mb} MB (png {} MB) psnr {} in {:.1}s",
        alb.width(),
        alb.height(),
        al.len(),
        s.get("vram_mb").map(|v| v.to_string()).unwrap_or_default(),
        p0.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(" "),
        t0.elapsed().as_secs_f32()
    );
    json!({"ktx2": {"albedo": rel_of(root, &pa), "normal": rel_of(root, &pn), "orm": rel_of(root, &po)},
           "orm_b": if metal != 0.0 { "metal" } else { "variance" }, "nvar_master": nvar.is_some(), "bc7": if fast { "basic" } else { "slow" },
           "vram_mb": mb, "bytes": bytes, "mips": al.len(), "psnr": p0, "psnr_all_mips": pall,
           "secs": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0})
}

fn do_mask(root: &Path, id: &str, s: &Value, fast: bool, threads: usize) -> Value {
    let t0 = Instant::now();
    let dir = root.join("assets/textures/craft2/_masks").join(id);
    std::fs::create_dir_all(&dir).unwrap();
    if s.get("kind").and_then(|v| v.as_str()) == Some("direction") {
        // a direction field (felt nap, ATL2): RG linear data straight to BC5 (dir.ktx2); no mask, no height
        let f = image::open(root.join(s["field"].as_str().unwrap())).unwrap().to_rgb8();
        let ch = |c: usize| image::GrayImage::from_fn(f.width(), f.height(), |x, y| image::Luma([f.get_pixel(x, y).0[c]]));
        let pd = dir.join("dir.ktx2");
        let k = ship(&pd, Codec::Bc5, &rg_levels(&ch(0), Some(&ch(1))), false, fast, threads, &[("dir_x", R), ("dir_y", G)], None);
        let mb = (k.bytes as f64 / 1048576.0 * 10.0).round() / 10.0;
        println!("KTX dir {id} vram {mb} MB psnr {:?}", k.psnr0);
        let p0: Map<String, Value> = k.psnr0.iter().map(|(kk, v)| (kk.clone(), json!(v))).collect();
        return json!({"ktx2": {"dir": rel_of(root, &pd)}, "vram_mb": mb, "bytes": k.bytes, "psnr": p0, "bc7": if fast { "basic" } else { "slow" },
                      "secs": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0});
    }
    let m = gray(root, s, "mask").unwrap();
    let ml = rg_levels(&m, gray(root, s, "height").as_ref());
    let pm = dir.join("mh.ktx2");
    let k = ship(&pm, Codec::Bc5, &ml, false, fast, threads, &[("mask", R), ("height", G)], None);
    let (mut ktx, mut p0, mut bytes) = (Map::new(), Map::new(), k.bytes);
    // a decay mask brings its own colour (albedo.ktx2); a set's own masks (<set>_<kind>: wetness, exposure, decay) are
    // coverage only: mh.ktx2 with R = mask, G = the set's height
    if let Some(rel) = s.get("albedo").and_then(|v| v.as_str()) {
        let alb = image::open(root.join(rel)).unwrap().to_rgba8();
        let pa = dir.join("albedo.ktx2");
        let a = ship(&pa, Codec::Bc7Srgb, &albedo_levels(&alb, false, false, true), false, fast, threads, &[("albedo", RGB)], None);
        bytes += a.bytes;
        ktx.insert("albedo".into(), json!(rel_of(root, &pa)));
        for (kk, v) in &a.psnr0 {
            p0.insert(kk.clone(), json!(v));
        }
    }
    ktx.insert("mh".into(), json!(rel_of(root, &pm)));
    for (kk, v) in &k.psnr0 {
        p0.insert(kk.clone(), json!(v));
    }
    let mb = (bytes as f64 / 1048576.0 * 10.0).round() / 10.0;
    println!("KTX mask {id} vram {mb} MB (png {} MB) psnr {:?}", s.get("vram_mb").map(|v| v.to_string()).unwrap_or_default(), p0);
    json!({"ktx2": ktx, "vram_mb": mb, "bytes": bytes, "psnr": p0, "bc7": if fast { "basic" } else { "slow" },
           "secs": (t0.elapsed().as_secs_f64() * 10.0).round() / 10.0})
}

fn list(a: &[String], flag: &str) -> Vec<String> {
    a.iter().position(|x| x == flag).and_then(|i| a.get(i + 1)).map(|s| s.split(',').map(String::from).collect()).unwrap_or_default()
}

/// `--cmp a.ktx2 b.ktx2`: per mip level, whether the blocks are byte-identical, the per-channel PSNR of b's decode
/// against a's, and each file's per-channel mean (0..1). Used by the I3 dry run (atelier/dry_check.py).
fn read_ktx2(p: &str) -> (Codec, usize, usize, Vec<Vec<u8>>) {
    let f = std::fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let u32at = |o: usize| u32::from_le_bytes(f[o..o + 4].try_into().unwrap());
    let u64at = |o: usize| u64::from_le_bytes(f[o..o + 8].try_into().unwrap()) as usize;
    let vk = u32at(12);
    let codec = [Codec::Bc7Srgb, Codec::Bc7, Codec::Bc5].into_iter().find(|c| c.vk() == vk).unwrap_or_else(|| panic!("{p}: vkFormat {vk}"));
    let (w, h, n) = (u32at(20) as usize, u32at(24) as usize, u32at(40) as usize);
    let lv = (0..n).map(|k| f[u64at(80 + 24 * k)..u64at(80 + 24 * k) + u64at(88 + 24 * k)].to_vec()).collect();
    (codec, w, h, lv)
}

fn cmp_files(a: &str, b: &str) {
    let ((ca, wa, ha, la), (cb, wb, hb, lb)) = (read_ktx2(a), read_ktx2(b));
    if ca != cb || (wa, ha) != (wb, hb) || la.len() != lb.len() {
        println!("CMP SHAPE differs: {}x{} {} levels vs {}x{} {} levels", wa, ha, la.len(), wb, hb, lb.len());
        std::process::exit(2);
    }
    let mean = |d: &[[u8; 4]]| (0..4).map(|c| format!("{:.4}", d.iter().map(|p| p[c] as f64).sum::<f64>() / d.len().max(1) as f64 / 255.0)).collect::<Vec<_>>().join(" ");
    for k in 0..la.len() {
        let (w, h) = ((wa >> k).max(1), (ha >> k).max(1));
        let (da, db) = (decode(ca, w, h, &la[k]), decode(cb, w, h, &lb[k]));
        let ps: Vec<String> = (0..4).map(|c| { let (se, n) = psnr_se(&da, &db, &[c]); format!("{:.2}", psnr(se, n)) }).collect();
        println!("CMP L{k} {w}x{h} same {} psnr {} meanA {} meanB {}", (la[k] == lb[k]) as u8, ps.join(" "), mean(&da), mean(&db));
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(String::as_str) == Some("--cmp") {
        cmp_files(&a[2], &a[3]);
        return;
    }
    let (root, bench) = (PathBuf::from(&a[1]), PathBuf::from(&a[2]));
    let (only, decode_ids, fast) = (list(&a, "--only"), list(&a, "--decode"), a.iter().any(|x| x == "--fast"));
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
    let reg: Value = serde_json::from_str(&std::fs::read_to_string(root.join("assets/media/craft_textures.json")).unwrap()).unwrap();
    let sp = bench.join("ktx_summary.json");
    let mut sum: Value = std::fs::read_to_string(&sp).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({"sets": {}, "masks": {}}));
    let t0 = Instant::now();
    for (id, s) in reg["sets"].as_object().unwrap() {
        if only.is_empty() || only.contains(id) {
            let v = do_set(&root, &bench, id, s, fast, threads, decode_ids.contains(id));
            sum["sets"][id.as_str()] = v;
        }
    }
    for (id, s) in reg["masks"].as_object().unwrap() {
        if only.is_empty() || only.contains(id) {
            let v = do_mask(&root, id, s, fast, threads);
            sum["masks"][id.as_str()] = v;
        }
    }
    std::fs::write(&sp, serde_json::to_string_pretty(&sum).unwrap()).unwrap();
    let tot: f64 = ["sets", "masks"].iter().flat_map(|k| sum[*k].as_object().unwrap().values().map(|v| v["vram_mb"].as_f64().unwrap_or(0.0)).collect::<Vec<_>>()).sum();
    println!("KTXENC DONE {} s, all-resident VRAM {:.1} MB ({} threads)", t0.elapsed().as_secs(), tot, threads);
}
