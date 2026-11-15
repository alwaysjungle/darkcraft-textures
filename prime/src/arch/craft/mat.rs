//! The craft material (craft C1): StandardMaterial lighting (shadows, fog, the dither crossfade)
//! plus craft.wesl. A baked level's normal and AO maps ride on the base material on uv 1 (Bevy's
//! own normal mapping, so the bake's tangent frame is the one the shader rebuilds); the extension
//! adds per-class tiling detail (albedo modulation + normal, uv 0 in metres), fibre sheen and the
//! decay layer. Detail sets come from C2's registry (assets/media/craft_textures.json: per set a
//! class, tile_m, albedo and normal) and fall back to assets/textures/craft/C00-C09.
use super::class;
use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::UvChannel;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use bevy::shader::ShaderRef;

pub type CraftMaterial = ExtendedMaterial<StandardMaterial, CraftExt>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct CraftExt {
    /// detail albedo per layer (rgb normalised to a 0.5 mean), a = height
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub detail: Handle<Image>,
    /// detail normal per layer (rg)
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub detail_n: Handle<Image>,
    /// the level's aux bake on uv 1 (r ao, g height); 1 x 1 white when unbaked
    #[texture(104)]
    #[sampler(105)]
    pub aux: Handle<Image>,
    #[uniform(106)]
    pub u: CraftUni,
    /// material ORM per layer (r ao and cavity, g roughness, b sqrt(2 x normal variance) on non-metal
    /// sets, a height), uploaded from mip 1; one neutral layer on the PNG path
    #[texture(109, dimension = "2d_array")]
    #[sampler(110)]
    pub orm: Handle<Image>,
    /// the micro tiles (`<set>_detail`: fibre and grain level, read under 1 m), albedo and normal per
    /// layer, sampled with the detail samplers; one neutral layer when no picked set has one
    #[texture(111, dimension = "2d_array")]
    pub micro: Handle<Image>,
    #[texture(112, dimension = "2d_array")]
    pub micro_n: Handle<Image>,
    /// decay masks (C2's registry `masks`; one white layer until they land)
    #[texture(107, dimension = "2d_array")]
    #[sampler(108)]
    pub masks: Handle<Image>,
}

/// The most craft2 sets the registry index can address (vertex code = class + 16 x (set + 1)).
pub const MAX_SETS: usize = 64;

/// Per class (index c: [c / 4][c % 4]) the detail layer, tile (m), roughness and sheen (the PNG
/// fallback's class layers; the KTX2 path shades per set); flags x baked, y decay, z impostor, w
/// detail-normal strength; mask x = mask layers (0 none), y = raw albedo (KTX2), z = detail texels
/// across; a layer of -1 has no detail. micro: the micro layer (-1 none) and mtile its tile (m); dbg
/// x the debug view (WP_CRAFT_DEBUG: 1 albedo, 2 detail normal, 3 detail strength k, 4 mip, 5 layer),
/// y the micro texels across. Per registry set g (`reg().ids[g]`): set = (array layer or -1, tile
/// m, micro layer or -1, micro tile m), smean = (mean linear albedo, metal: ORM.B is the metal map),
/// sprop = (alpha cutout, ORM.B is the normal variance sqrt(s2) / 0.5, sheen, transmission).
#[derive(ShaderType, Reflect, Debug, Clone, Copy)]
pub struct CraftUni {
    pub layer: [Vec4; 4],
    pub tile: [Vec4; 4],
    pub rough: [Vec4; 4],
    pub sheen: [Vec4; 4],
    pub flags: Vec4,
    pub mask: Vec4,
    pub micro: [Vec4; 4],
    pub mtile: [Vec4; 4],
    pub dbg: Vec4,
    pub sets: [Vec4; MAX_SETS],
    pub smean: [Vec4; MAX_SETS],
    pub sprop: [Vec4; MAX_SETS],
}

impl Default for CraftUni {
    fn default() -> Self {
        let z = [Vec4::ZERO; 4];
        CraftUni { layer: z, tile: z, rough: z, sheen: z, flags: Vec4::ZERO, mask: Vec4::ZERO, micro: z, mtile: z, dbg: Vec4::ZERO, sets: [Vec4::new(-1.0, 0.5, -1.0, 0.1); MAX_SETS], smean: [Vec4::new(1.0, 1.0, 1.0, 0.0); MAX_SETS], sprop: [Vec4::ZERO; MAX_SETS] }
    }
}

impl MaterialExtension for CraftExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://worldplanner/arch/craft/craft.wesl".into()
    }
}

pub fn register(app: &mut App) {
    bevy::asset::embedded_asset!(app, "craft.wesl");
    app.add_plugins(MaterialPlugin::<CraftMaterial>::default());
}

/// The shared craft textures (made on the first craft call) and the class tables.
#[derive(Resource, Clone)]
pub struct CraftTex {
    pub detail: Handle<Image>,
    pub detail_n: Handle<Image>,
    pub masks: Handle<Image>,
    pub orm: Handle<Image>,
    pub micro: Handle<Image>,
    pub micro_n: Handle<Image>,
    pub white: Handle<Image>,
    pub uni: CraftUni,
    pub source: String,
    /// KTX2 path: the registry sets in the arrays (layer order) and the ones skipped (their shape
    /// differs); the arrays grow by census (`need`)
    pub loaded: Vec<usize>,
    pub skipped: Vec<usize>,
    pub ktx: bool,
}

/// Fallback detail per class: file (repo-relative; "" = flat) and tile (m).
const FALLBACK: [(&str, f32); 16] = [
    ("", 1.0),
    ("assets/textures/craft/C00.png", 0.55),
    ("assets/textures/craft/C02.png", 0.9),
    ("assets/textures/craft/C03.png", 0.8),
    ("assets/textures/craft/C07.png", 0.9),
    ("assets/textures/craft/C06.png", 0.7),
    ("assets/textures/craft/C06.png", 0.3),
    ("assets/textures/craft/C01.png", 0.22),
    ("assets/textures/craft/C01.png", 0.1),
    ("assets/textures/craft/C06.png", 0.5),
    ("assets/textures/craft/C03.png", 0.8),
    ("", 1.0),
    ("", 1.0),
    ("assets/textures/craft/C02.png", 0.6),
    ("assets/textures/craft/C01.png", 0.45),
    ("", 1.0),
];
const ROUGH: [f32; 16] = [0.8, 0.97, 0.9, 0.85, 0.7, 1.0, 0.95, 0.92, 0.85, 1.0, 0.8, 0.35, 0.45, 0.9, 0.9, 0.9];
const SHEEN: [f32; 16] = [0.0, 0.5, 0.0, 0.05, 0.0, 0.6, 0.6, 0.45, 0.35, 0.6, 0.0, 0.0, 0.1, 0.0, 0.3, 0.0];
const N: u32 = 512;
/// The debug view from WP_CRAFT_DEBUG (albedo | normal | k | mip | layer), 0 = shaded.
fn debug_view() -> f32 {
    match std::env::var("WP_CRAFT_DEBUG").unwrap_or_default().as_str() {
        "albedo" => 1.0,
        "normal" => 2.0,
        "k" => 3.0,
        "mip" => 4.0,
        "layer" => 5.0,
        _ => 0.0,
    }
}

/// A KTX2 file's (width, height, vkFormat, levels) from its header.
fn ktx_head(p: &std::path::Path) -> Option<(u32, u32, u32, u32)> {
    use std::io::Read;
    let mut b = [0u8; 48];
    std::fs::File::open(p).ok()?.read_exact(&mut b).ok()?;
    if b[..12] != [0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A] {
        return None;
    }
    let u = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    Some((u(20), u(24), u(12), u(40)))
}

fn set_head(set: &serde_json::Value, map: &str) -> Option<(u32, u32, u32, u32)> {
    set.get("ktx2")?.get(map)?.as_str().and_then(crate::textures::asset_path).and_then(|p| ktx_head(&p))
}

type Shape = [(u32, u32, u32, u32); 2];

fn head(set: &serde_json::Value) -> Option<Shape> {
    Some([set_head(set, "albedo")?, set_head(set, "normal")?])
}

/// Whether a set's header fits the arrays' shape: the same formats and, for a power-of-two larger hero set
/// (I3's --hero 4096), the same mips below its top (`craft_array` joins it from that mip).
fn fits(h: Shape, shape: Shape) -> bool {
    (0..2).all(|i| {
        let (a, b) = (h[i], shape[i]);
        let k = if a.0 >= b.0 && b.0 > 0 && a.0 % b.0 == 0 && (a.0 / b.0).is_power_of_two() { (a.0 / b.0).trailing_zeros() } else { return false };
        a.2 == b.2 && a.1 == b.1 << k && a.3 == b.3 + k
    })
}

/// A strip row (non-square, e.g. round 2's 4096 x 512 corrugated_edge): it needs its own binding, not a layer.
fn strip(set: &serde_json::Value) -> bool {
    set.get("shape").and_then(|v| v.as_str()) == Some("strip") || set.get("res").and_then(|r| r.as_array()).is_some_and(|r| r.len() == 2 && r[0] != r[1])
}

/// The arrays' common KTX2 shape (albedo and normal size, format, mips): the most common among the
/// registry's sets; an odd set is skipped with a note, so it never drops the KTX path.
fn shape_of(r: &Reg) -> Option<Shape> {
    let mut votes: Vec<(Shape, usize)> = Vec::new();
    for id in &r.ids {
        if let Some(h) = head(&r.sets[id.as_str()]).filter(|_| !strip(&r.sets[id.as_str()])) {
            match votes.iter_mut().find(|(x, _)| *x == h) {
                Some(v) => v.1 += 1,
                None => votes.push((h, 1)),
            }
        }
    }
    votes.into_iter().max_by_key(|(h, n)| (*n, h[0].0)).map(|(h, _)| h)
}

/// The craft2 registry (assets/media/craft_textures.json), read once: the set ids sorted (a set's
/// index is its vertex code), each set's row, a key of the id list (the bake cache key) and each
/// set's mean linear albedo (from its albedo master, on first use).
pub struct Reg {
    pub ids: Vec<String>,
    pub sets: serde_json::Map<String, serde_json::Value>,
    pub key: u64,
    means: std::sync::Mutex<Vec<Option<Vec3>>>,
}

static REG: std::sync::OnceLock<Reg> = std::sync::OnceLock::new();

pub fn reg() -> &'static Reg {
    REG.get_or_init(|| {
        let sets = crate::textures::asset_path("assets/media/craft_textures.json")
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|r| r.get("sets").and_then(|s| s.as_object()).cloned())
            .unwrap_or_default();
        let mut ids: Vec<String> = sets.iter().filter(|(k, v)| !k.ends_with("_detail") && v.get("detail_of").is_none()).map(|(k, _)| k.clone()).collect();
        ids.sort();
        if ids.len() > MAX_SETS {
            println!("craft textures: {} sets, only the first {MAX_SETS} are addressable", ids.len());
            ids.truncate(MAX_SETS);
        }
        let key = ids.join(",").bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
        let n = ids.len();
        Reg { ids, sets, key, means: std::sync::Mutex::new(vec![None; n]) }
    })
}

impl Reg {
    pub fn gid(&self, id: &str) -> Option<usize> {
        self.ids.binary_search_by(|k| k.as_str().cmp(id)).ok()
    }
    fn class_of(&self, g: usize) -> &str {
        self.sets.get(&self.ids[g]).and_then(|s| s.get("class")).and_then(|c| c.as_str()).unwrap_or("")
    }
    fn row(&self, g: usize) -> &serde_json::Value {
        &self.sets[self.ids[g].as_str()]
    }
    /// The set's mean linear albedo (its albedo master thumbnailed to 64 px), 0.5 grey without one.
    pub fn mean(&self, g: usize) -> Vec3 {
        let Ok(mut v) = self.means.lock() else { return Vec3::splat(0.5) };
        if let Some(Some(m)) = v.get(g) {
            return *m;
        }
        let m = self
            .ids
            .get(g)
            .and_then(|id| self.sets.get(id))
            .and_then(|s| s.get("albedo"))
            .and_then(|a| a.as_str())
            .and_then(crate::textures::asset_path)
            .and_then(|p| image::open(p).ok())
            .map(|im| {
                let t = image::imageops::thumbnail(&im.to_rgb8(), 64, 64);
                let n = (t.width() * t.height()).max(1) as f32;
                t.pixels().fold(Vec3::ZERO, |a, p| a + super::lin([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]) / n)
            })
            .unwrap_or(Vec3::splat(0.5));
        if let Some(x) = v.get_mut(g) {
            *x = Some(m);
        }
        m
    }
}

fn luma(c: Vec3) -> f32 {
    (0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z).max(1e-4)
}

/// A part's (vertex set code, linear tint) for `Brush::set`: set `id`, else (id "") its class's
/// family (alias class in the registry): no dye takes the class's preferred set, a dye the family set
/// whose chromaticity is nearest it. No dye = tint 1: the set's own albedo. A dye shifts the value
/// freely and the hue within x3 per channel of the set's own, so the texture keeps its colour
/// variation (item 1); `fade` (0..1) greys the result toward the decayed look. Code 0 = no set.
pub fn dye(class: u32, id: &str, dye: Option<[f32; 3]>, fade: f32) -> (u32, Vec3) {
    let r = reg();
    let name = class::NAMES[(class as usize).min(15)];
    let fam = alias(name);
    let dl = dye.map(super::lin);
    let chroma = |c: Vec3| c / luma(c);
    let g = if !id.is_empty() {
        r.gid(id)
    } else {
        match dl {
            None => r.gid(prefer(name)).or_else(|| (0..r.ids.len()).find(|&g| r.class_of(g) == fam)),
            Some(d) => (0..r.ids.len())
                .filter(|&g| r.class_of(g) == fam)
                .map(|g| {
                    let q = chroma(d + Vec3::splat(1e-3)) / chroma(r.mean(g) + Vec3::splat(1e-3));
                    (g, q.x.ln().powi(2) + q.y.ln().powi(2) + q.z.ln().powi(2))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|x| x.0)
                .or_else(|| r.gid(prefer(name))),
        }
    };
    let Some(g) = g else {
        if !id.is_empty() {
            println!("craft textures: no set {id} in the registry (flat tint)");
        }
        return (0, dl.unwrap_or(Vec3::splat(0.5)));
    };
    let m = r.mean(g).max(Vec3::splat(1e-4));
    let mut c = match dl {
        None => m,
        Some(d) => {
            let q = (chroma(d) / chroma(m)).clamp(Vec3::splat(1.0 / 3.0), Vec3::splat(3.0));
            m * q * (luma(d) / luma(m))
        }
    };
    c = c.lerp(Vec3::splat(luma(c)) * Vec3::new(1.0, 0.98, 0.95), fade.clamp(0.0, 1.0));
    ((g + 1) as u32, c / m)
}

/// The mean linear albedo of a vertex code's set (alpha = class + 16 x set + ao), 1 without a set.
pub fn code_mean(a: f32) -> Vec3 {
    match (a.max(0.0).floor() as usize) / 16 {
        0 => Vec3::ONE,
        s => reg().mean(s - 1),
    }
}

/// Adds the registry sets a mesh's parts use (from its vertex codes) to `out`.
pub fn census(col: &[[f32; 4]], out: &mut Vec<usize>) {
    for c in col {
        let s = (c[3].max(0.0).floor() as usize) / 16;
        if s > 0 && !out.contains(&(s - 1)) {
            out.push(s - 1);
        }
    }
}

/// The ids of registry sets (for info lines).
pub fn names(gids: &[usize]) -> String {
    let r = reg();
    let mut v: Vec<&str> = gids.iter().filter_map(|&g| r.ids.get(g)).map(|s| s.as_str()).collect();
    v.sort();
    v.join(" ")
}

/// The craft boot's texture line (header reads only): the KTX2 sets the parts can shade with, or
/// `CRAFT PNG FALLBACK` with the reason (the gate fails on it).
pub fn probe() -> String {
    let r = reg();
    if r.ids.is_empty() {
        return "CRAFT PNG FALLBACK: no assets/media/craft_textures.json sets".into();
    }
    let Some(shape) = shape_of(r) else {
        return "CRAFT PNG FALLBACK: no KTX2 set has an albedo and a normal".into();
    };
    let odd: Vec<&str> = r.ids.iter().filter(|k| strip(&r.sets[k.as_str()]) || !head(&r.sets[k.as_str()]).is_some_and(|h| fits(h, shape))).map(|k| k.as_str()).collect();
    format!(
        "craft textures: KTX2 BC7/BC5 probe {} of {} sets reachable at {} px (per part by id, loaded by census){}",
        r.ids.len() - odd.len(),
        r.ids.len(),
        shape[0].0,
        if odd.is_empty() { String::new() } else { format!(" (other shape: {})", odd.join(" ")) }
    )
}

/// An array image without its top mip (half the size, a quarter of the memory); layer-major data.
fn drop_mip0(mut img: Image) -> Image {
    let d = img.texture_descriptor.clone();
    let lv = d.mip_level_count as usize;
    let (bw, bh) = d.format.block_dimensions();
    let bs = d.format.block_copy_size(None).unwrap_or(16) as usize;
    let size = |m: usize| ((d.size.width >> m).max(1).div_ceil(bw) * (d.size.height >> m).max(1).div_ceil(bh)) as usize * bs;
    let per: usize = (0..lv).map(size).sum();
    let layers = d.size.depth_or_array_layers as usize;
    let Some(data) = img.data.take() else { return img };
    if lv < 2 || data.len() != per * layers {
        img.data = Some(data);
        return img;
    }
    let mut out = Vec::with_capacity(data.len());
    for l in 0..layers {
        out.extend_from_slice(&data[l * per + size(0)..(l + 1) * per]);
    }
    img.data = Some(out);
    img.texture_descriptor.size.width = (d.size.width / 2).max(1);
    img.texture_descriptor.size.height = (d.size.height / 2).max(1);
    img.texture_descriptor.mip_level_count = d.mip_level_count - 1;
    img
}

fn neutral_orm() -> Image {
    array(vec![mips_of(vec![[1.0, 0.5, 0.0, 0.5]; 16], 4)], 4)
}

/// One flat micro layer (albedo at its own mean, a flat normal): no micro detail.
fn neutral_micro() -> (Image, Image) {
    (array(vec![mips_of(vec![[0.5, 0.5, 0.5, 1.0]; 16], 4)], 4), array(vec![mips_of(vec![[0.5, 0.5, 1.0, 1.0]; 16], 4)], 4))
}

fn mips_of(base: Vec<[f32; 4]>, n: u32) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let (mut cur, mut s) = (base, n as usize);
    loop {
        out.push(cur.iter().flat_map(|p| p.map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)).collect());
        if s == 1 {
            break;
        }
        let ns = s / 2;
        let mut nx = vec![[0f32; 4]; ns * ns];
        for y in 0..ns {
            for x in 0..ns {
                for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = cur[(y * 2 + oy) * s + x * 2 + ox];
                    for c in 0..4 {
                        nx[y * ns + x][c] += p[c] * 0.25;
                    }
                }
            }
        }
        cur = nx;
        s = ns;
    }
    out
}

fn array(layers: Vec<Vec<Vec<u8>>>, n: u32) -> Image {
    let mips = layers[0].len() as u32;
    let count = layers.len() as u32;
    let mut img = Image::default();
    img.data = Some(layers.into_iter().flat_map(|l| l.into_iter().flatten()).collect());
    img.texture_descriptor.size = Extent3d { width: n, height: n, depth_or_array_layers: count };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = TextureFormat::Rgba8Unorm;
    img.texture_descriptor.mip_level_count = mips;
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    img
}

/// A 2D rgba8 image with `mips` box-filtered levels (the bakes).
pub fn image2d(w: u32, h: u32, base: &[u8], srgb: bool, mips: u32) -> Image {
    let mut data = base.to_vec();
    let (mut cw, mut ch, mut cur) = (w as usize, h as usize, base.to_vec());
    let mut levels = 1;
    while levels < mips && cw > 1 && ch > 1 && cw % 2 == 0 && ch % 2 == 0 {
        let (nw, nh) = (cw / 2, ch / 2);
        let mut nx = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(ox, oy)| cur[((y * 2 + oy) * cw + x * 2 + ox) * 4 + c] as u32).sum();
                    nx[(y * nw + x) * 4 + c] = ((s + 2) / 4) as u8;
                }
            }
        }
        data.extend_from_slice(&nx);
        cur = nx;
        cw = nw;
        ch = nh;
        levels += 1;
    }
    let mut img = Image::default();
    img.data = Some(data);
    img.texture_descriptor.size = Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    img.texture_descriptor.mip_level_count = levels;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..Default::default()
    });
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    img
}

/// A detail layer from an albedo file: rgb over its mean (0.5 = as tinted), a = luminance height;
/// the normal from the registry's normal file, else from that height (Sobel, wrapping).
fn layer_of(albedo: &str, normal: Option<&str>) -> Option<(Vec<Vec<u8>>, Vec<Vec<u8>>)> {
    let path = crate::textures::asset_path(albedo)?;
    let im = image::open(&path).ok()?.to_rgba8();
    let im = image::imageops::resize(&im, N, N, image::imageops::FilterType::Triangle);
    let px: Vec<[f32; 4]> = im.pixels().map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0]).collect();
    let n = px.len() as f32;
    let mean = px.iter().fold([0f32; 3], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]);
    let lum = |p: &[f32; 4]| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2];
    let ml = (0.2126 * mean[0] + 0.7152 * mean[1] + 0.0722 * mean[2]).max(1e-3);
    let alb: Vec<[f32; 4]> = px.iter().map(|p| [0.5 * p[0] / mean[0].max(1e-3), 0.5 * p[1] / mean[1].max(1e-3), 0.5 * p[2] / mean[2].max(1e-3), 0.5 * lum(p) / ml]).collect();
    let s = N as usize;
    let nrm: Vec<[f32; 4]> = match normal.and_then(crate::textures::asset_path).and_then(|p| image::open(p).ok()) {
        Some(nm) => image::imageops::resize(&nm.to_rgba8(), N, N, image::imageops::FilterType::Triangle).pixels().map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, 1.0, 1.0]).collect(),
        None => {
            let h = |x: usize, y: usize| alb[(y % s) * s + (x % s)][3];
            (0..s * s)
                .map(|i| {
                    let (x, y) = (i % s + s, i / s + s);
                    let dx = (h(x + 1, y) - h(x - 1, y)) * 2.0 + (h(x + 1, y + 1) - h(x - 1, y + 1)) + (h(x + 1, y - 1) - h(x - 1, y - 1));
                    let dy = (h(x, y + 1) - h(x, y - 1)) * 2.0 + (h(x + 1, y + 1) - h(x + 1, y - 1)) + (h(x - 1, y + 1) - h(x - 1, y - 1));
                    let v = Vec3::new(-dx * 1.6, -dy * 1.6, 1.0).normalize();
                    [v.x * 0.5 + 0.5, v.y * 0.5 + 0.5, v.z * 0.5 + 0.5, 1.0]
                })
                .collect()
        }
    };
    Some((mips_of(alb, N), mips_of(nrm, N)))
}

/// Per class: (albedo file, normal file, tile) from the registry, else the fallback.
fn sources() -> (Vec<(String, Option<String>, f32)>, String) {
    let reg = crate::textures::asset_path("assets/media/craft_textures.json").and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
    let mut out: Vec<(String, Option<String>, f32)> = FALLBACK.iter().map(|(f, t)| (f.to_string(), None, *t)).collect();
    let mut src = "fallback C00-C09".to_string();
    if let Some(sets) = reg.as_ref().and_then(|r| r.get("sets")).and_then(|s| s.as_object()) {
        let mut n = 0;
        for (ci, name) in class::NAMES.iter().enumerate() {
            let has_alb = |s: &serde_json::Value| s.get("albedo").is_some();
            let pick = sets
                .iter()
                .find(|(k, s)| k.as_str() == prefer(name) && has_alb(s))
                .or_else(|| sets.iter().find(|(_, s)| s.get("class").and_then(|c| c.as_str()) == Some(alias(name)) && has_alb(s)))
                .or_else(|| sets.iter().find(|(_, s)| s.get("class").and_then(|c| c.as_str()) == Some(*name) && has_alb(s)));
            if let Some((_, s)) = pick {
                if let Some(a) = s.get("albedo").and_then(|v| v.as_str()) {
                    let tile = s.get("tile_m").and_then(|v| v.as_f64()).unwrap_or(out[ci].2 as f64) as f32;
                    out[ci] = (a.to_string(), s.get("normal").and_then(|v| v.as_str()).map(String::from), tile.max(0.01));
                    n += 1;
                }
            }
        }
        if n > 0 {
            src = format!("craft_textures.json ({n} classes)");
        }
    }
    (out, src)
}

/// Classes without a set of their own borrow a near one (pompoms and thread are yarn, stuffing and
/// fabric cotton, tin metal, flute cardboard).
fn alias(c: &str) -> &str {
    match c {
        "pompom" | "thread" => "yarn",
        "stuffing" | "fabric" => "cotton",
        "tin" => "metal",
        "flute" => "cardboard",
        x => x,
    }
}

/// The set each class prefers (neutral, the targets' look): grey wool felt, kraft liner, wound
/// wool yarn, cotton thread, needle felt for stuffing, linen, tinplate.
fn prefer(c: &str) -> &str {
    match c {
        "felt" => "felt_wool",
        "cardboard" => "kraft_liner",
        "flute" => "corrugated_edge",
        "paper" => "paper_cartridge",
        "wood" => "wood_craftstick",
        "clay" => "clay_plasticine",
        "wax" => "wax_candle",
        "yarn" | "pompom" => "yarn_wrap",
        "thread" => "thread_wound",
        "stuffing" => "felt_needle",
        "cotton" => "felt_needle",
        "fabric" => "linen",
        "tin" => "tin_sheet",
        _ => "",
    }
}

/// C2's KTX2 sets (BC7 sRGB albedo, BC5 normal, BC7 ORM from mip 1) as the detail arrays, when the
/// registry has them and the GPU takes BC: one layer per set in `want` (the census of the placed
/// parts; none = one neutral layer), so VRAM tracks the scene. The albedo is raw (`mask.y` = 1): the
/// set's own colour times the part's tint.
fn ktx_tex(world: &mut World, want: &[usize]) -> Option<CraftTex> {
    use crate::textures::CraftMap;
    let bc_ok = world.get_resource::<bevy::render::renderer::RenderDevice>().is_some_and(|d| bevy::image::CompressedImageFormats::from_features(d.features()).contains(bevy::image::CompressedImageFormats::BC));
    if !bc_ok {
        return None;
    }
    let r = reg();
    let shape = shape_of(r)?;
    let (mut picked, mut skipped): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    for &g in want {
        if g >= r.ids.len() || picked.contains(&g) || skipped.contains(&g) {
            continue;
        }
        match head(r.row(g)) {
            Some(h) if fits(h, shape) && !strip(r.row(g)) => picked.push(g),
            h => {
                println!("craft textures: set {} is {:?}{}, not {}x{} ({} mips): flat", r.ids[g], h.map(|x| (x[0].0, x[0].1, x[0].3)), if strip(r.row(g)) { " (a strip: its own binding is pending)" } else { "" }, shape[0].0, shape[0].1, shape[0].3);
                skipped.push(g);
            }
        }
    }
    let mut uni = CraftUni::default();
    for ci in 0..16 {
        uni.layer[ci / 4][ci % 4] = -1.0;
        uni.tile[ci / 4][ci % 4] = 1.0;
        uni.rough[ci / 4][ci % 4] = ROUGH[ci];
        uni.sheen[ci / 4][ci % 4] = SHEEN[ci];
        uni.micro[ci / 4][ci % 4] = -1.0;
        uni.mtile[ci / 4][ci % 4] = 0.1;
    }
    for g in 0..r.ids.len() {
        let s = r.row(g);
        uni.sets[g] = Vec4::new(-1.0, (s.get("tile_m").and_then(|v| v.as_f64()).unwrap_or(0.5) as f32).max(0.01), -1.0, 0.1);
        uni.smean[g].w = s.get("metal").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        let nvar = s.get("orm_layout").and_then(|v| v.as_str()).is_some_and(|l| l.contains("B normal variance"));
        uni.sprop[g] = Vec4::new((s.get("alpha").and_then(|v| v.as_str()) == Some("cutout")) as u8 as f32, nvar as u8 as f32, 0.0, 0.0);
    }
    // the census sets' means (the flat fallback of a skipped set)
    for &g in want.iter().filter(|g| **g < r.ids.len()) {
        uni.smean[g] = r.mean(g).extend(uni.smean[g].w);
    }
    // craft_array concatenates whole single-layer KTX2 images: the data is layer-major (the KTX2
    // loader marks it mip-major, which only equals layer-major for one layer)
    let arr = |r: &[&serde_json::Value], m: CraftMap| {
        crate::textures::craft_array(r, m, bc_ok).map(|mut i| {
            i.data_order = Default::default();
            i
        })
    };
    let refs: Vec<&serde_json::Value> = picked.iter().map(|&g| r.row(g)).collect();
    let (alb, nrm, orm) = if refs.is_empty() { (None, None, None) } else { (Some(arr(&refs, CraftMap::Albedo)?), Some(arr(&refs, CraftMap::Normal)?), arr(&refs, CraftMap::Orm).map(drop_mip0)) };
    let orm_note = if refs.is_empty() {
        ""
    } else if orm.is_some() {
        ", ORM from mip 1"
    } else {
        ", no ORM (neutral)"
    };
    for (li, &g) in picked.iter().enumerate() {
        uni.sets[g].x = li as f32;
    }
    // the micro tiles: each loaded set's `<id>_detail` entry, at the first one's shape
    let mut mids: Vec<(usize, String)> = Vec::new();
    let mut mshape = None;
    for &g in &picked {
        let d = r.row(g).get("detail").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("{}_detail", r.ids[g]));
        let Some(h) = r.sets.get(&d).and_then(head) else { continue };
        if mshape.is_none() {
            mshape = Some(h);
        }
        if mshape == Some(h) {
            mids.push((g, d));
        } else {
            println!("craft textures: {d} skipped (its size differs from the other micro tiles)");
        }
    }
    let mrefs: Vec<&serde_json::Value> = mids.iter().map(|(_, k)| &r.sets[k.as_str()]).collect();
    let micro = if mrefs.is_empty() { None } else { arr(&mrefs, CraftMap::Albedo).zip(arr(&mrefs, CraftMap::Normal)) };
    if micro.is_none() {
        mids.clear();
    }
    let mtexels = micro.as_ref().map_or(0.0, |(a, _)| a.texture_descriptor.size.width as f32);
    for (mi, (g, d)) in mids.iter().enumerate() {
        uni.sets[*g].z = mi as f32;
        uni.sets[*g].w = (r.sets[d.as_str()].get("tile_m").and_then(|v| v.as_f64()).unwrap_or(0.1) as f32).max(0.005);
    }
    let texels = shape[0].0 as f32;
    uni.flags = Vec4::new(0.0, 0.0, 0.0, 1.0);
    uni.mask = Vec4::new(0.0, 1.0, texels, 0.0);
    uni.dbg = Vec4::new(debug_view(), mtexels, 0.0, 0.0);
    let mask = array(vec![mips_of(vec![[1.0; 4]; 16], 4)], 4);
    let bytes: usize = [alb.as_ref(), nrm.as_ref(), orm.as_ref(), micro.as_ref().map(|m| &m.0), micro.as_ref().map(|m| &m.1)].into_iter().flatten().map(|i| i.data.as_ref().map_or(0, |d| d.len())).sum();
    let micro_note = if mids.is_empty() { "no micro tiles".to_string() } else { format!("micro {} at {mtexels} px", mids.len()) };
    let source = format!("craft_textures.json KTX2 BC7/BC5 {} of {} sets loaded by census ({}) at {texels} px{orm_note}, {micro_note}, {:.0} MB", picked.len(), r.ids.len(), names(&picked), bytes as f64 / 1048576.0);
    println!("craft textures: {source}");
    let (ma, mn) = micro.unwrap_or_else(neutral_micro);
    let (fa, fnm) = neutral_micro();
    let mut images = world.resource_mut::<Assets<Image>>();
    Some(CraftTex {
        detail: images.add(alb.unwrap_or(fa)),
        detail_n: images.add(nrm.unwrap_or(fnm)),
        masks: images.add(mask),
        orm: images.add(orm.unwrap_or_else(neutral_orm)),
        micro: images.add(ma),
        micro_n: images.add(mn),
        white: images.add(image2d(1, 1, &[255, 255, 255, 255], false, 1)),
        uni,
        source,
        loaded: picked,
        skipped,
        ktx: true,
    })
}

/// The shared textures with every set in `gids` loaded (a census of a piece's parts, taken before
/// its materials are made): a piece bringing a set the arrays lack rebuilds them with the union and
/// re-points every craft material (its own flags kept), so VRAM tracks the placed scene, not the
/// registry. On the PNG fallback it only records the sets' means.
pub fn need(world: &mut World, gids: &[usize]) -> CraftTex {
    let t = ensure(world);
    let n = reg().ids.len();
    let new: Vec<usize> = gids.iter().copied().filter(|g| *g < n && !t.loaded.contains(g) && !t.skipped.contains(g)).collect();
    if new.is_empty() {
        return t;
    }
    let nt = if t.ktx {
        let want: Vec<usize> = t.loaded.iter().chain(t.skipped.iter()).chain(new.iter()).copied().collect();
        match ktx_tex(world, &want) {
            Some(x) => x,
            None => return t,
        }
    } else {
        let mut x = t.clone();
        for g in new {
            x.uni.smean[g] = reg().mean(g).extend(x.uni.smean[g].w);
            x.loaded.push(g);
        }
        x
    };
    world.insert_resource(nt.clone());
    let mut mats = world.resource_mut::<Assets<CraftMaterial>>();
    let ids: Vec<AssetId<CraftMaterial>> = mats.ids().collect();
    for id in ids {
        if let Some(mut m) = mats.get_mut(id) {
            let e = &mut m.extension;
            let flags = e.u.flags;
            e.u = nt.uni;
            e.u.flags = flags;
            e.detail = nt.detail.clone();
            e.detail_n = nt.detail_n.clone();
            e.orm = nt.orm.clone();
            e.micro = nt.micro.clone();
            e.micro_n = nt.micro_n.clone();
            e.masks = nt.masks.clone();
        }
    }
    nt
}

/// The shared textures and tables, made once (the first craft call; inert until then).
pub fn ensure(world: &mut World) -> CraftTex {
    if let Some(t) = world.get_resource::<CraftTex>() {
        return t.clone();
    }
    if let Some(t) = ktx_tex(world, &[]) {
        world.insert_resource(t.clone());
        return t;
    }
    println!("CRAFT PNG FALLBACK: the KTX2 sets did not load (probe: {})", probe());
    let (src, source) = sources();
    let flat = || (mips_of(vec![[0.5, 0.5, 0.5, 0.5]; (N * N) as usize], N), mips_of(vec![[0.5, 0.5, 1.0, 1.0]; (N * N) as usize], N));
    let (f0, n0) = flat();
    let (mut alb, mut nrm) = (vec![f0], vec![n0]);
    let mut files: Vec<String> = vec![String::new()];
    let mut uni = CraftUni::default();
    for (ci, (file, normal, tile)) in src.iter().enumerate() {
        let li = match files.iter().position(|f| f == file) {
            Some(i) => i,
            None => match layer_of(file, normal.as_deref()) {
                Some((a, n)) => {
                    alb.push(a);
                    nrm.push(n);
                    files.push(file.clone());
                    files.len() - 1
                }
                None => 0,
            },
        };
        uni.layer[ci / 4][ci % 4] = li as f32;
        uni.tile[ci / 4][ci % 4] = *tile;
        uni.rough[ci / 4][ci % 4] = ROUGH[ci];
        uni.sheen[ci / 4][ci % 4] = SHEEN[ci];
        uni.micro[ci / 4][ci % 4] = -1.0;
    }
    uni.flags = Vec4::new(0.0, 0.0, 0.0, 1.0);
    uni.mask = Vec4::new(0.0, 0.0, N as f32, 0.0);
    uni.dbg = Vec4::new(debug_view(), 0.0, 0.0, 0.0);
    let mask = array(vec![mips_of(vec![[1.0; 4]; 16], 4)], 4);
    let mut images = world.resource_mut::<Assets<Image>>();
    let t = CraftTex {
        detail: images.add(array(alb, N)),
        detail_n: images.add(array(nrm, N)),
        masks: images.add(mask),
        orm: images.add(neutral_orm()),
        micro: images.add(neutral_micro().0),
        micro_n: images.add(neutral_micro().1),
        white: images.add(image2d(1, 1, &[255, 255, 255, 255], false, 1)),
        uni,
        source: format!("PNG FALLBACK {source}, {} layers", files.len()),
        loaded: Vec::new(),
        skipped: Vec::new(),
        ktx: false,
    };
    world.insert_resource(t.clone());
    t
}

/// A level's material: `maps` = its baked (normal, aux) images on uv 1, `albedo` an impostor's
/// colour + coverage (alpha-masked).
pub fn material(t: &CraftTex, decay: f32, maps: Option<(Handle<Image>, Handle<Image>)>, albedo: Option<Handle<Image>>) -> CraftMaterial {
    let mut base = StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.35, ..default() };
    let mut u = t.uni;
    u.flags.y = decay;
    let aux = match maps {
        Some((n, a)) => {
            base.normal_map_texture = Some(n);
            base.normal_map_channel = UvChannel::Uv1;
            base.occlusion_texture = Some(a.clone());
            base.occlusion_channel = UvChannel::Uv1;
            u.flags.x = 1.0;
            a
        }
        None => t.white.clone(),
    };
    if let Some(al) = albedo {
        base.base_color_texture = Some(al);
        base.base_color_channel = UvChannel::Uv1;
        base.alpha_mode = AlphaMode::Mask(0.5);
        u.flags.z = 1.0;
    }
    ExtendedMaterial { base, extension: CraftExt { detail: t.detail.clone(), detail_n: t.detail_n.clone(), aux, u, masks: t.masks.clone(), orm: t.orm.clone(), micro: t.micro.clone(), micro_n: t.micro_n.clone() } }
}
