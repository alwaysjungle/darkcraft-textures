//! `--craft-rigid-proof <dir>` (C2): builds every rigid kind at decay 0 and 1, prints the tris per LOD (detail 1,
//! 0.5, 0.25, 0.125) and a determinism check, writes the hero LOD0 meshes as glb (POSITION, NORMAL, COLOR_0,
//! TEXCOORD_0 = sheet metres, TEXCOORD_1 = material id + decay) and renders material-studio shots on the CPU: a
//! BVH ray tracer with a key light and shadows, sky fill with ambient occlusion, and the craft2 sets as albedo and
//! normal detail (kraft liner on the liners and flutes, grey chipboard on the inner liner, read through
//! `textures::craft_image`), at 5 m, 1 m and 0.3 m. Inert unless the flag is given.
use super::cardboard::{landmarks_of, M_FIBRE, M_INNER, M_MEDIUM, M_OUTER, M_TAPE};
use crate::mesher::MeshData;
use crate::textures::{asset_path, craft_image, CraftMap};
use bevy::math::{Vec2, Vec3};
use std::path::Path;

pub fn args_dir() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--craft-rigid-proof").map(|i| a.get(i + 1).cloned().unwrap_or_else(|| "craft_rigid_proof".into()))
}

pub fn run_cli(dir: &str) {
    match run(Path::new(dir)) {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("craft-rigid-proof: {e}");
            std::process::exit(1);
        }
    }
}

fn hash(md: &MeshData) -> u64 {
    let mut x = 1_469_598_103_934_665_603u64;
    for p in &md.pos {
        for c in p {
            x = (x ^ c.to_bits() as u64).wrapping_mul(1_099_511_628_211);
        }
    }
    for &i in &md.idx {
        x = (x ^ i as u64).wrapping_mul(1_099_511_628_211);
    }
    x
}

pub fn run(dir: &Path) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tex = Texs::load();
    let mut out = format!("craft rigid proof: textures {}\n", tex.src);
    for kind in super::KINDS.iter().map(|k| k.name) {
        for decay in [0.0f32, 1.0] {
            let spec = crate::arch::craft::Spec { kind: kind.to_string(), params: serde_json::json!({}), seed: 7, decay };
            let t0 = std::time::Instant::now();
            let lods: Vec<MeshData> = [1.0f32, 0.5, 0.25, 0.125].iter().filter_map(|&d| super::mesh(&spec, d)).collect();
            let secs = t0.elapsed().as_secs_f32();
            let same = super::mesh(&spec, 1.0).map(|m| hash(&m)) == lods.first().map(hash);
            let via = super::super::build(&spec, 1.0).map(|b| (b.mesh.tris(), b.focus.len()));
            let tris: Vec<usize> = lods.iter().map(|m| m.idx.len() / 3).collect();
            out += &format!("RIGID {kind} decay {decay}: tris per LOD {tris:?} (detail 1/0.5/0.25/0.125), deterministic {same}, dispatcher (tris, focus) {via:?}, 4 LODs built in {secs:.2}s\n");
            if kind == "cardboard_slab" || kind == "cardboard_shard" {
                continue;
            }
            let tag = format!("{kind}_d{}", decay as u32);
            write_glb(&dir.join(format!("{tag}.glb")), &lods[0], &tag).map_err(|e| e.to_string())?;
            let t1 = std::time::Instant::now();
            let sc = Scene::new(&lods[0]);
            let lm = landmarks_of(kind, 7, decay);
            let (ctr, _) = bounds(&lods[0]);
            let edge = top_edge(&lods[0]);
            let mid = lm.iter().find(|l| l.0 == if decay > 0.5 { "breach" } else { "tape" }).map(|l| l.1).unwrap_or(edge);
            let cams = [("5m", ctr, Vec3::new(0.35, 0.3, 1.0), 5.0f32), ("1m", mid, Vec3::new(0.35, 0.22, 1.0), 1.0), ("0.3m", edge, Vec3::new(0.3, 0.55, 0.85), 0.3)];
            let mut shots = Vec::new();
            for (name, at, dirv, dist) in cams {
                let img = sc.render(&tex, at + dirv.normalize() * dist, at, 1280, 800);
                img.save(dir.join(format!("{tag}_{name}.png"))).map_err(|e| e.to_string())?;
                shots.push(img);
            }
            let mut sheet = image::RgbImage::new(1920, 400);
            for (i, s) in shots.iter().enumerate() {
                let half = image::imageops::resize(s, 640, 400, image::imageops::FilterType::Triangle);
                image::imageops::replace(&mut sheet, &half, i as i64 * 640, 0);
            }
            sheet.save(dir.join(format!("{tag}_sheet.png"))).map_err(|e| e.to_string())?;
            out += &format!("  {tag}: glb + shots 5m / 1m / 0.3m (aimed at the torn top {edge:.2?} and the {}) rendered in {:.1}s\n", if decay > 0.5 { "breach" } else { "tape" }, t1.elapsed().as_secs_f32());
        }
    }
    Ok(out)
}

/// The highest point of the medium on the main board's left half: where the torn top shows its plies.
fn top_edge(md: &MeshData) -> Vec3 {
    let (c, _) = bounds(md);
    let (x0, x1) = md.pos.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    let (lo, hi) = (x0 + 0.2 * (x1 - x0), x0 + 0.33 * (x1 - x0));
    let (mut best, mut by) = (c, f32::MIN);
    for (p, u) in md.pos.iter().zip(&md.uv1) {
        if u[0] == M_MEDIUM && p[0] > lo && p[0] < hi && p[2] > c.z - 0.6 && p[1] > by {
            by = p[1];
            best = Vec3::from(*p);
        }
    }
    best
}

/// bounding-box centre and largest extent
fn bounds(md: &MeshData) -> (Vec3, f32) {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for p in &md.pos {
        lo = lo.min(Vec3::from(*p));
        hi = hi.max(Vec3::from(*p));
    }
    ((lo + hi) * 0.5, (hi - lo).max_element())
}

fn write_glb(path: &Path, md: &MeshData, name: &str) -> std::io::Result<()> {
    let n = md.pos.len();
    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<(usize, usize, u32)> = Vec::new();
    let mut put = |bin: &mut Vec<u8>, data: Vec<u8>, target: u32| {
        let o = bin.len();
        bin.extend_from_slice(&data);
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        views.push((o, data.len(), target));
    };
    let f32s = |it: &mut dyn Iterator<Item = f32>| it.flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    put(&mut bin, f32s(&mut md.pos.iter().flatten().copied()), 34962);
    put(&mut bin, f32s(&mut md.nrm.iter().flatten().copied()), 34962);
    put(&mut bin, f32s(&mut md.col.iter().flatten().copied()), 34962);
    put(&mut bin, f32s(&mut md.uv0.iter().flatten().copied()), 34962);
    put(&mut bin, f32s(&mut md.uv1.iter().flatten().copied()), 34962);
    put(&mut bin, md.idx.iter().flat_map(|i| i.to_le_bytes()).collect(), 34963);
    let (mut mn, mut mx) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for p in &md.pos {
        mn = mn.min(Vec3::from(*p));
        mx = mx.max(Vec3::from(*p));
    }
    let bv: Vec<String> = views.iter().map(|(o, l, t)| format!("{{\"buffer\":0,\"byteOffset\":{o},\"byteLength\":{l},\"target\":{t}}}")).collect();
    let acc = [
        format!("{{\"bufferView\":0,\"componentType\":5126,\"count\":{n},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}", mn.x, mn.y, mn.z, mx.x, mx.y, mx.z),
        format!("{{\"bufferView\":1,\"componentType\":5126,\"count\":{n},\"type\":\"VEC3\"}}"),
        format!("{{\"bufferView\":2,\"componentType\":5126,\"count\":{n},\"type\":\"VEC4\"}}"),
        format!("{{\"bufferView\":3,\"componentType\":5126,\"count\":{n},\"type\":\"VEC2\"}}"),
        format!("{{\"bufferView\":4,\"componentType\":5126,\"count\":{n},\"type\":\"VEC2\"}}"),
        format!("{{\"bufferView\":5,\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}", md.idx.len()),
    ];
    let mut json = format!(
        "{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"WorldPlanner craft rigid (C2)\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{{\"mesh\":0,\"name\":\"{name}\"}}],\
         \"meshes\":[{{\"name\":\"{name}\",\"primitives\":[{{\"attributes\":{{\"POSITION\":0,\"NORMAL\":1,\"COLOR_0\":2,\"TEXCOORD_0\":3,\"TEXCOORD_1\":4}},\"indices\":5,\"mode\":4}}]}}],\
         \"buffers\":[{{\"byteLength\":{}}}],\"bufferViews\":[{}],\"accessors\":[{}]}}",
        bin.len(),
        bv.join(","),
        acc.join(",")
    )
    .into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut f = Vec::with_capacity(total);
    f.extend_from_slice(b"glTF");
    f.extend_from_slice(&2u32.to_le_bytes());
    f.extend_from_slice(&(total as u32).to_le_bytes());
    f.extend_from_slice(&(json.len() as u32).to_le_bytes());
    f.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    f.extend_from_slice(&json);
    f.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    f.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    f.extend_from_slice(&bin);
    std::fs::write(path, f)
}

// ---- textures (CPU copies of the craft2 sets) ----

struct CpuTex {
    w: usize,
    h: usize,
    levels: Vec<(usize, usize, usize)>,
    data: Vec<u8>,
}

impl CpuTex {
    fn from(img: &bevy::image::Image) -> Option<Self> {
        let (w, h) = (img.texture_descriptor.size.width as usize, img.texture_descriptor.size.height as usize);
        let data = img.data.clone()?;
        let mut levels = Vec::new();
        let (mut o, mut lw, mut lh) = (0usize, w, h);
        for _ in 0..img.texture_descriptor.mip_level_count {
            levels.push((o, lw, lh));
            o += lw * lh * 4;
            lw = (lw / 2).max(1);
            lh = (lh / 2).max(1);
        }
        (o <= data.len()).then_some(CpuTex { w, h, levels, data })
    }

    /// bilinear sample (repeat) at uv in tiles, mip chosen from `fp` texels per pixel; rgba 0..1
    fn sample(&self, uv: Vec2, fp: f32) -> [f32; 4] {
        let l = (fp.max(1.0).log2().floor() as usize).min(self.levels.len() - 1);
        let (o, w, h) = self.levels[l];
        let x = (uv.x - uv.x.floor()) * w as f32 - 0.5;
        let y = (uv.y - uv.y.floor()) * h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let px = |xi: i64, yi: i64| {
            let (xi, yi) = (xi.rem_euclid(w as i64) as usize, yi.rem_euclid(h as i64) as usize);
            let k = o + (yi * w + xi) * 4;
            [self.data[k] as f32, self.data[k + 1] as f32, self.data[k + 2] as f32, self.data[k + 3] as f32]
        };
        let (a, b, c, d) = (px(x0 as i64, y0 as i64), px(x0 as i64 + 1, y0 as i64), px(x0 as i64, y0 as i64 + 1), px(x0 as i64 + 1, y0 as i64 + 1));
        let mut r = [0.0; 4];
        for i in 0..4 {
            r[i] = ((a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy) / 255.0;
        }
        r
    }
}

struct Set {
    alb: CpuTex,
    nrm: CpuTex,
    tile: f32,
}

struct Texs {
    kraft: Option<Set>,
    chip: Option<Set>,
    src: String,
}

impl Texs {
    fn load() -> Self {
        let reg = asset_path("assets/media/craft_textures.json").and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
        let set = |id: &str| -> Option<Set> {
            let s = reg.as_ref()?.get("sets")?.get(id)?;
            let (a, _) = craft_image(s, CraftMap::Albedo, false)?;
            let (n, _) = craft_image(s, CraftMap::Normal, false)?;
            Some(Set { alb: CpuTex::from(&a)?, nrm: CpuTex::from(&n)?, tile: s.get("tile_m").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32 })
        };
        let (kraft, chip) = (set("kraft_liner"), set("chipboard"));
        let src = format!("kraft_liner {}, chipboard {}", if kraft.is_some() { "loaded" } else { "MISSING" }, if chip.is_some() { "loaded" } else { "MISSING" });
        Texs { kraft, chip, src }
    }
}

// ---- the CPU studio: BVH ray tracer ----

struct Node {
    mn: Vec3,
    mx: Vec3,
    /// leaf: first triangle (in `order`); inner: right child (left = this + 1)
    a: u32,
    /// leaf triangle count (0 = inner)
    n: u32,
}

struct Scene<'a> {
    md: &'a MeshData,
    tri: Vec<[Vec3; 3]>,
    order: Vec<u32>,
    nodes: Vec<Node>,
}

fn build(nodes: &mut Vec<Node>, order: &mut [u32], first: usize, tri: &[[Vec3; 3]], cen: &[Vec3]) {
    let (mut mn, mut mx) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let (mut cmn, mut cmx) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for &t in order.iter() {
        for p in tri[t as usize] {
            mn = mn.min(p);
            mx = mx.max(p);
        }
        cmn = cmn.min(cen[t as usize]);
        cmx = cmx.max(cen[t as usize]);
    }
    let me = nodes.len();
    nodes.push(Node { mn, mx, a: first as u32, n: order.len() as u32 });
    if order.len() <= 4 {
        return;
    }
    let ext = cmx - cmn;
    let ax = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
    let mid = order.len() / 2;
    order.select_nth_unstable_by(mid, |a, b| cen[*a as usize][ax].total_cmp(&cen[*b as usize][ax]));
    let (l, r) = order.split_at_mut(mid);
    nodes[me].n = 0;
    build(nodes, l, first, tri, cen);
    nodes[me].a = nodes.len() as u32;
    build(nodes, r, first + mid, tri, cen);
}

impl<'a> Scene<'a> {
    fn new(md: &'a MeshData) -> Self {
        let mut tri: Vec<[Vec3; 3]> = md.idx.chunks(3).map(|c| [Vec3::from(md.pos[c[0] as usize]), Vec3::from(md.pos[c[1] as usize]), Vec3::from(md.pos[c[2] as usize])]).collect();
        // the studio floor
        let (g, y) = (12.0, -0.002);
        tri.push([Vec3::new(-g, y, -g), Vec3::new(-g, y, g), Vec3::new(g, y, g)]);
        tri.push([Vec3::new(-g, y, -g), Vec3::new(g, y, g), Vec3::new(g, y, -g)]);
        let cen: Vec<Vec3> = tri.iter().map(|t| (t[0] + t[1] + t[2]) / 3.0).collect();
        let mut order: Vec<u32> = (0..tri.len() as u32).collect();
        let mut nodes = Vec::with_capacity(tri.len() / 2);
        build(&mut nodes, &mut order, 0, &tri, &cen);
        Scene { md, tri, order, nodes }
    }

    /// nearest hit: (t, triangle, b1, b2)
    fn hit(&self, o: Vec3, d: Vec3, tmax: f32, any: bool) -> Option<(f32, usize, f32, f32)> {
        let inv = Vec3::new(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        let mut stack = [0u32; 96];
        let mut sp = 1usize;
        let mut best: Option<(f32, usize, f32, f32)> = None;
        let mut tbest = tmax;
        while sp > 0 {
            sp -= 1;
            let ni = stack[sp] as usize;
            let nd = &self.nodes[ni];
            let t0 = (nd.mn - o) * inv;
            let t1 = (nd.mx - o) * inv;
            let (tn, tf) = (t0.min(t1).max_element(), t0.max(t1).min_element());
            if tf < tn.max(0.0) || tn > tbest {
                continue;
            }
            if nd.n > 0 {
                for k in nd.a..nd.a + nd.n {
                    let ti = self.order[k as usize] as usize;
                    let [p0, p1, p2] = self.tri[ti];
                    let (e1, e2) = (p1 - p0, p2 - p0);
                    let pv = d.cross(e2);
                    let det = e1.dot(pv);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let id = 1.0 / det;
                    let tv = o - p0;
                    let u = tv.dot(pv) * id;
                    if !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    let qv = tv.cross(e1);
                    let v = d.dot(qv) * id;
                    if v < 0.0 || u + v > 1.0 {
                        continue;
                    }
                    let t = e2.dot(qv) * id;
                    if t > 1e-5 && t < tbest {
                        tbest = t;
                        best = Some((t, ti, u, v));
                        if any {
                            return best;
                        }
                    }
                }
            } else if sp + 2 <= stack.len() {
                // right child at `a`, left child stored right after its parent
                stack[sp] = nd.a;
                stack[sp + 1] = (ni + 1) as u32;
                sp += 2;
            }
        }
        best
    }

    fn render(&self, tex: &Texs, eye: Vec3, at: Vec3, w: usize, h: usize) -> image::RgbImage {
        let fwd = (at - eye).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let tanf = (45.0f32.to_radians() * 0.5).tan();
        let dist = (at - eye).length();
        let px_m = 2.0 * tanf * dist / h as f32;
        let mut buf = vec![0u8; w * h * 3];
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
        let rows = h.div_ceil(threads);
        std::thread::scope(|s| {
            for (ti, chunk) in buf.chunks_mut(rows * w * 3).enumerate() {
                s.spawn(move || {
                    for (ry, row) in chunk.chunks_mut(w * 3).enumerate() {
                        let y = ti * rows + ry;
                        for x in 0..w {
                            let mut c = Vec3::ZERO;
                            for sub in 0..2 {
                                let (jx, jy) = (0.25 + 0.5 * sub as f32, 0.75 - 0.5 * sub as f32);
                                let sx = (2.0 * (x as f32 + jx) / w as f32 - 1.0) * tanf * w as f32 / h as f32;
                                let sy = (1.0 - 2.0 * (y as f32 + jy) / h as f32) * tanf;
                                let d = (fwd + right * sx + up * sy).normalize();
                                c += self.shade(tex, eye, d, px_m, (y * w + x) as u32 * 2 + sub);
                            }
                            let c = c * 0.5;
                            for k in 0..3 {
                                let v = 1.0 - (-c[k] * 1.25).exp();
                                let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                                row[x * 3 + k] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                            }
                        }
                    }
                });
            }
        });
        image::RgbImage::from_raw(w as u32, h as u32, buf).unwrap()
    }

    fn shade(&self, tex: &Texs, o: Vec3, d: Vec3, px_m: f32, pix: u32) -> Vec3 {
        let sky = |d: Vec3| Vec3::new(0.50, 0.53, 0.58) * (0.75 + 0.35 * d.y.max(0.0));
        let Some((t, ti, b1, b2)) = self.hit(o, d, 1e4, false) else { return sky(d) };
        let p = o + d * t;
        let [p0, p1, p2] = self.tri[ti];
        let mut ng = (p1 - p0).cross(p2 - p0).normalize_or_zero();
        if ng.dot(d) > 0.0 {
            ng = -ng;
        }
        let floor = ti * 3 >= self.md.idx.len();
        let (mut n, mut alb) = (ng, Vec3::new(0.16, 0.15, 0.14));
        if !floor {
            let ix = [self.md.idx[ti * 3] as usize, self.md.idx[ti * 3 + 1] as usize, self.md.idx[ti * 3 + 2] as usize];
            let w0 = 1.0 - b1 - b2;
            let lerp3 = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| Vec3::from(a) * w0 + Vec3::from(b) * b1 + Vec3::from(c) * b2;
            let mut ns = lerp3(self.md.nrm[ix[0]], self.md.nrm[ix[1]], self.md.nrm[ix[2]]).normalize_or_zero();
            if ns.dot(ng) < 0.0 {
                ns = -ns;
            }
            let uvs = [Vec2::from(self.md.uv0[ix[0]]), Vec2::from(self.md.uv0[ix[1]]), Vec2::from(self.md.uv0[ix[2]])];
            let uv = uvs[0] * w0 + uvs[1] * b1 + uvs[2] * b2;
            let mat = self.md.uv1[ix[0]][0];
            let set = if mat == M_INNER { tex.chip.as_ref() } else { tex.kraft.as_ref() };
            let tint = match mat {
                m if m == M_MEDIUM => Vec3::new(1.08, 1.06, 1.0),
                m if m == M_FIBRE => Vec3::new(1.18, 1.14, 1.08),
                m if m == M_TAPE => Vec3::new(0.78, 0.66, 0.50),
                m if m == M_OUTER => Vec3::ONE,
                _ => Vec3::ONE,
            };
            n = ns;
            alb = Vec3::new(0.42, 0.30, 0.18) * tint;
            if let Some(s) = set {
                let fp = px_m * t / (o - p).length().max(1e-3) * (s.alb.w as f32 / s.tile) / ns.dot(-d).abs().max(0.25);
                let tuv = uv / s.tile;
                let a = s.alb.sample(tuv, fp);
                let lin = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
                alb = Vec3::new(lin(a[0]), lin(a[1]), lin(a[2])) * tint;
                // tangent frame from the triangle's uv
                let (e1, e2) = (p1 - p0, p2 - p0);
                let (d1, d2) = (uvs[1] - uvs[0], uvs[2] - uvs[0]);
                let r = d1.x * d2.y - d2.x * d1.y;
                if r.abs() > 1e-12 && mat != M_FIBRE {
                    let tg = ((e1 * d2.y - e2 * d1.y) / r).normalize_or_zero();
                    let bt = ((e2 * d1.x - e1 * d2.x) / r).normalize_or_zero();
                    let nm = s.nrm.sample(tuv, fp * s.nrm.w as f32 / s.alb.w as f32);
                    let (nx, ny) = (nm[0] * 2.0 - 1.0, nm[1] * 2.0 - 1.0);
                    let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
                    let tg = (tg - ns * ns.dot(tg)).normalize_or_zero();
                    let bt = (bt - ns * ns.dot(bt)).normalize_or_zero();
                    let pn = (tg * nx + bt * ny + ns * nz).normalize_or_zero();
                    if pn != Vec3::ZERO {
                        n = pn;
                    }
                }
            }
        }
        let l = Vec3::new(-0.45, 0.78, 0.55).normalize();
        let po = p + ng * 1e-4;
        let lit = if n.dot(l) > 0.0 && self.hit(po, l, 1e4, true).is_none() { n.dot(l) } else { 0.0 };
        // sky fill with ambient occlusion: 8 cosine rays within a radius scaled to the view
        let rad = (px_m * 60.0).clamp(0.02, 0.6);
        let (ta, tb) = {
            let a = if n.x.abs() > 0.9 { Vec3::Y } else { Vec3::X };
            let ta = n.cross(a).normalize();
            (ta, n.cross(ta))
        };
        let mut occ = 0.0;
        for k in 0..8u32 {
            let r1 = crate::arch::mesh::rnd(pix, k * 2);
            let r2 = crate::arch::mesh::rnd(pix ^ 0x5bd1_e995, k * 2 + 1);
            let ph = std::f32::consts::TAU * (r1 + k as f32 / 8.0);
            let rr = r2.sqrt();
            let dir = (ta * (ph.cos() * rr) + tb * (ph.sin() * rr) + n * (1.0 - r2).sqrt()).normalize();
            if self.hit(po, dir, rad, true).is_some() {
                occ += 1.0;
            }
        }
        let ao = 1.0 - occ / 8.0;
        let h = (l - d).normalize();
        let spec = if floor { 0.0 } else { 0.06 * n.dot(h).max(0.0).powf(24.0) * (lit > 0.0) as u32 as f32 };
        alb * (Vec3::new(1.0, 0.95, 0.86) * (2.6 * lit) + sky(n) * (0.95 * ao)) + Vec3::splat(spec * 2.6)
    }
}
