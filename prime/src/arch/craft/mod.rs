//! Craft mesh kit (E7a, craft round C1): deterministic hero builders for the craft medium. A
//! `kind` + `params` + `seed` + `decay` (0..1) give a bit-exact high mesh (LOD0, up to ~250k
//! triangles) of real geometry: felt with thickness and rolled edges, thread as twisted plies,
//! holes cut through onto a modelled backing, fibres as tubes. Lower levels rebuild at less detail
//! (`DETAILS`) and get normal, AO and height maps ray-baked from LOD0 (bake.rs), then an impostor;
//! the switches keep the on-screen facet error under half a pixel (lod.rs `switch_px`). Moving
//! parts (hanging threads, banners, fibres, stuffing) are chains of rigid segments on AN1's damped
//! spring (src/anim/spring.rs `damped`). Inert unless called: nothing spawns, registers entities or loads textures until
//! `craft.piece` or `craft.sheet` (serve.rs -> api.rs). Families: fabric/ (C1), rigid/ (C2).
pub mod api;
pub mod bake;
pub mod fabric;
pub mod geo;
pub mod mat;
pub mod rigid;

use bevy::prelude::*;
use serde_json::Value;

/// Bumped whenever a builder's output changes (part of the bake cache key).
pub const BUILD_VERSION: u32 = 6;
/// Segment detail of LOD0..3 (`build(spec, detail)`); an impostor follows the last one.
pub const DETAILS: [f32; 4] = [1.0, 0.5, 0.25, 0.125];

/// Brush `ao` marking micro geometry (fibres, fuzz, pills): the vertex-AO bake does not count it
/// as an occluder (its occlusion is pixel scale and lives in the texture bakes), so a fuzzy sheet's
/// vertices do not go blotchy.
pub const MICRO_AO: f32 = 0.5;

/// Shading classes. Vertex colour alpha = class + 16 x set + ao * 0.999 (`Brush`); the craft shader's
/// tables (mat.rs) give each class its roughness and sheen, each set its layer, tile and mean.
#[allow(dead_code)]
pub mod class {
    pub const NEUTRAL: u32 = 0;
    pub const FELT: u32 = 1;
    pub const CARDBOARD: u32 = 2;
    pub const PAPER: u32 = 3;
    pub const WOOD: u32 = 4;
    pub const COTTON: u32 = 5;
    pub const POMPOM: u32 = 6;
    pub const YARN: u32 = 7;
    pub const THREAD: u32 = 8;
    pub const STUFFING: u32 = 9;
    pub const CLAY: u32 = 10;
    pub const TIN: u32 = 11;
    pub const WAX: u32 = 12;
    pub const FLUTE: u32 = 13;
    pub const FABRIC: u32 = 14;
    pub const IMPOSTOR: u32 = 15;
    pub const NAMES: [&str; 16] =
        ["neutral", "felt", "cardboard", "paper", "wood", "cotton", "pompom", "yarn", "thread", "stuffing", "clay", "tin", "wax", "flute", "fabric", "impostor"];
}

/// sRGB to linear.
pub fn lin(c: [f32; 3]) -> Vec3 {
    let f = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    Vec3::new(f(c[0]), f(c[1]), f(c[2]))
}

/// What new vertices get: shading class, craft2 set (`mat::reg` index + 1; 0 = none: a flat tint),
/// linear tint (near 1 on a set: the set's own albedo drives the colour) and ambient occlusion.
/// Vertex colour alpha = class + 16 x set + ao * 0.999.
#[derive(Clone, Copy, Debug)]
pub struct Brush {
    pub class: u32,
    pub tint: Vec3,
    pub ao: f32,
    pub set: u32,
}

impl Brush {
    /// A flat colour with no texture set (the studio floor).
    pub fn new(class: u32, srgb: [f32; 3]) -> Self {
        Brush { class, tint: lin(srgb), ao: 1.0, set: 0 }
    }
    /// A part shaded by the craft2 set `id` ("" = picked from the class's family: its default set, or
    /// with a dye the set nearest it): no dye = tint 1, the set's own colour; a dye (sRGB) is a free
    /// value shift and a hue shift held within x3 per channel (`mat::dye`); `fade` greys it (decay).
    pub fn set(class: u32, id: &str, dye: Option<[f32; 3]>, fade: f32) -> Self {
        let (set, tint) = mat::dye(class, id, dye, fade);
        Brush { class, tint, ao: 1.0, set }
    }
    pub fn col(&self) -> [f32; 4] {
        [self.tint.x, self.tint.y, self.tint.z, (self.class + 16 * self.set) as f32 + self.ao.clamp(0.0, 1.0) * 0.999]
    }
    /// The same brush with its tint scaled.
    pub fn shade(&self, k: f32) -> Self {
        Brush { tint: self.tint * k, ..*self }
    }
}

/// A craft mesh: positions and normals in piece space, colour (linear tint, class + ao) and a
/// detail uv in metres along the material.
#[derive(Default, Clone)]
pub struct CMesh {
    pub pos: Vec<Vec3>,
    pub nrm: Vec<Vec3>,
    pub col: Vec<[f32; 4]>,
    pub uv: Vec<Vec2>,
    pub idx: Vec<u32>,
}

impl CMesh {
    pub fn tris(&self) -> usize {
        self.idx.len() / 3
    }
    pub fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, b: &Brush) -> u32 {
        let i = self.pos.len() as u32;
        self.pos.push(p);
        self.nrm.push(n.normalize_or(Vec3::Y));
        self.col.push(b.col());
        self.uv.push(uv);
        i
    }
    /// Triangle; front = the side its vertex normals face (as `Mb::tri`).
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        let (pa, pb, pc) = (self.pos[a as usize], self.pos[b as usize], self.pos[c as usize]);
        let f = (pb - pa).cross(pc - pa);
        if f.length_squared() < 1e-20 {
            return;
        }
        let n = self.nrm[a as usize] + self.nrm[b as usize] + self.nrm[c as usize];
        if f.dot(n) < 0.0 {
            self.idx.extend([a, c, b]);
        } else {
            self.idx.extend([a, b, c]);
        }
    }
    /// Triangle as given (counter-clockwise = front); normals from `smooth` later.
    pub fn tri_raw(&mut self, a: u32, b: u32, c: u32) {
        let (pa, pb, pc) = (self.pos[a as usize], self.pos[b as usize], self.pos[c as usize]);
        if (pb - pa).cross(pc - pa).length_squared() < 1e-20 {
            return;
        }
        self.idx.extend([a, b, c]);
    }
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }
    /// Area-weighted face normals for the vertices from `v0` (faces from index `i0`).
    pub fn smooth(&mut self, v0: usize, i0: usize) {
        for n in &mut self.nrm[v0..] {
            *n = Vec3::ZERO;
        }
        for t in self.idx[i0..].chunks_exact(3) {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let f = (self.pos[b] - self.pos[a]).cross(self.pos[c] - self.pos[a]);
            for k in [a, b, c] {
                if k >= v0 {
                    self.nrm[k] += f;
                }
            }
        }
        for n in &mut self.nrm[v0..] {
            *n = n.normalize_or(Vec3::Y);
        }
    }
    pub fn append(&mut self, o: &CMesh) {
        let b = self.pos.len() as u32;
        self.pos.extend_from_slice(&o.pos);
        self.nrm.extend_from_slice(&o.nrm);
        self.col.extend_from_slice(&o.col);
        self.uv.extend_from_slice(&o.uv);
        self.idx.extend(o.idx.iter().map(|i| i + b));
    }
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)))
    }
}

/// A moving part: a chain of rigid segments (node i to i + 1) on a spring, root fixed. Each
/// segment's mesh is in piece space at rest; the spawn moves it with its node.
pub struct Chain {
    pub nodes: Vec<Vec3>,
    pub segs: Vec<CMesh>,
    /// pull back to the rest shape (omega^2, 1/s^2), damping ratio, wind push (m/s^2)
    pub stiff: f32,
    pub damp: f32,
    pub wind: f32,
}

/// A builder's output: the static mesh, the moving chains, close-up focus points (position,
/// outward normal; the sheet's first is its 0.3 m target) and a note (TEMP parts, say). `err_m`
/// is the per-LOD error contract: a builder may state this level's facet error (m) against its
/// LOD0 (the largest gap between this detail's surface and the hero one); the dispatcher switches
/// on the larger of it and the error the baker measures. Build with `..Default::default()`.
#[derive(Default)]
pub struct Built {
    pub mesh: CMesh,
    pub chains: Vec<Chain>,
    pub focus: Vec<(Vec3, Vec3)>,
    pub note: String,
    pub err_m: Option<f32>,
    /// instanced fibre tufts, drawn near the camera only (micro detail)
    pub fuzz: Option<Fuzz>,
}

/// Instanced micro detail (fibre tufts): one small mesh drawn at many places (position, rotation,
/// uniform scale; piece space), only within `range` m of the camera. Instancing is for micro
/// detail only (the E7a bar); the baker and the LOD error never see it.
#[derive(Clone, Default)]
pub struct Fuzz {
    pub mesh: CMesh,
    pub at: Vec<(Vec3, Quat, f32)>,
    pub range: f32,
}

/// What a builder makes: its kind, family, one line and its params with defaults.
#[derive(Clone, Copy)]
pub struct KindInfo {
    pub name: &'static str,
    pub family: &'static str,
    pub about: &'static str,
    pub params: &'static str,
}

/// A piece to build: kind, params (json object), seed, decay 0..1.
#[derive(Clone, Debug)]
pub struct Spec {
    pub kind: String,
    pub params: Value,
    pub seed: u32,
    pub decay: f32,
}

impl Spec {
    pub fn from_json(p: &Value) -> Result<Spec, String> {
        let kind = p.get("kind").and_then(|v| v.as_str()).ok_or("kind must be a craft kind (craft.kinds lists them)")?;
        let params = p.get("params").cloned().unwrap_or(Value::Object(Default::default()));
        if !params.is_object() {
            return Err("params must be an object".into());
        }
        let seed = p.get("seed").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
        let decay = p.get("decay").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        if !decay.is_finite() {
            return Err("decay must be 0..1".into());
        }
        Ok(Spec { kind: kind.to_string(), params, seed, decay: decay.clamp(0.0, 1.0) })
    }
    pub fn f(&self, k: &str, d: f32) -> f32 {
        self.params.get(k).and_then(|v| v.as_f64()).map(|v| v as f32).filter(|v| v.is_finite()).unwrap_or(d)
    }
    pub fn u(&self, k: &str, d: u32) -> u32 {
        self.params.get(k).and_then(|v| v.as_u64()).map(|v| v.min(100_000) as u32).unwrap_or(d)
    }
    pub fn b(&self, k: &str, d: bool) -> bool {
        self.params.get(k).and_then(|v| v.as_bool()).unwrap_or(d)
    }
    pub fn s<'a>(&'a self, k: &str, d: &'a str) -> &'a str {
        self.params.get(k).and_then(|v| v.as_str()).unwrap_or(d)
    }
    /// A dye param: the sRGB colour [r, g, b] the caller set, else None (the set's own colour).
    pub fn dye(&self, k: &str) -> Option<[f32; 3]> {
        self.params.get(k).and_then(|v| v.as_array()).filter(|a| a.len() >= 3).map(|a| [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.5).clamp(0.0, 1.0) as f32))
    }
    /// An sRGB colour param [r, g, b] 0..1.
    pub fn col(&self, k: &str, d: [f32; 3]) -> [f32; 3] {
        match self.params.get(k).and_then(|v| v.as_array()) {
            Some(a) if a.len() >= 3 => [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.5).clamp(0.0, 1.0) as f32),
            _ => d,
        }
    }
    /// The inputs instances share one bake and one set of GPU handles by: decay quantised to 1/8
    /// and, with a `variants` param (scatter), the seed folded to that many variants
    /// (`WP_CRAFT_SHARE=0`: exact inputs, every instance its own upload, the C1c behaviour).
    pub fn shared(&self) -> Spec {
        let mut s = self.clone();
        if !share_on() {
            return s;
        }
        s.decay = (s.decay * 8.0).round() / 8.0;
        if let Some(v) = s.params.get("variants").and_then(|v| v.as_u64()).filter(|v| *v >= 1) {
            s.seed = 1 + s.seed % v as u32;
        }
        s
    }
    /// The bake cache key: kind, params, seed, decay, `BUILD_VERSION` and the registry's set list
    /// (vertices carry set indices) (FNV-1a).
    pub fn hash(&self) -> u64 {
        let s = format!("{}|{}|{}|{}|{}|{}", self.kind, self.params, self.seed, self.decay.to_bits(), BUILD_VERSION, mat::reg().key);
        s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
    }
}

/// Every kind, fabric first.
pub fn kinds() -> Vec<KindInfo> {
    fabric::KINDS.iter().chain(rigid::KINDS.iter()).copied().collect()
}

/// The piece at `detail` (1 = the hero LOD0; `DETAILS` lists the lower ones). Deterministic.
pub fn build(s: &Spec, detail: f32) -> Option<Built> {
    fabric::build(s, detail).or_else(|| rigid::build(s, detail))
}

/// A running chain: rest and current node positions (piece space) and its segment entities.
pub struct ChainState {
    pub rest: Vec<Vec3>,
    pub cur: Vec<Vec3>,
    pub vel: Vec<Vec3>,
    pub segs: Vec<Entity>,
    pub stiff: f32,
    pub damp: f32,
    pub wind: f32,
    pub phase: f32,
}

/// A craft piece's moving chains (springs).
#[derive(Component)]
pub struct Springs(pub Vec<ChainState>);

/// One step on AN1's damped spring (shared with the rig's jigs): wind pushes each node, the
/// spring pulls it back to its rest place, the segment lengths hold, the root stays.
pub fn step(c: &mut ChainState, dt: f32, t: f32) {
    use crate::anim::spring::{damped, SUBSTEPS};
    let n = c.rest.len();
    let h = dt / SUBSTEPS as f32;
    let omega = c.stiff.max(0.0).sqrt();
    for i in 1..n {
        let s = i as f32 / (n - 1).max(1) as f32;
        let fi = i as f32;
        let w = c.wind * s * ((0.9 * t + c.phase + 0.7 * fi).sin() + 0.55 * (2.3 * t + 1.7 * c.phase + 0.3 * fi).sin() + 0.3 * (5.1 * t + 0.4 * fi).sin());
        for _ in 0..SUBSTEPS {
            damped(&mut c.cur[i], &mut c.vel[i], c.rest[i], Vec3::ZERO, omega, c.damp, Vec3::new(w, 0.0, 0.6 * w), h);
        }
    }
    for _ in 0..4 {
        for i in 1..n {
            let l = (c.rest[i] - c.rest[i - 1]).length();
            let d = c.cur[i] - c.cur[i - 1];
            c.cur[i] = c.cur[i - 1] + d * (l / d.length().max(1e-6));
        }
    }
}

fn springs(time: Res<Time>, mut q: Query<&mut Springs>, mut tf: Query<&mut Transform, Without<Springs>>) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let t = time.elapsed_secs();
    for mut s in &mut q {
        for c in &mut s.0 {
            step(c, dt, t);
            for (i, e) in c.segs.iter().enumerate() {
                if let Ok(mut x) = tf.get_mut(*e) {
                    let r0 = (c.rest[i + 1] - c.rest[i]).normalize_or(Vec3::NEG_Y);
                    let r1 = (c.cur[i + 1] - c.cur[i]).normalize_or(r0);
                    x.translation = c.cur[i];
                    x.rotation = Quat::from_rotation_arc(r0, r1);
                }
            }
        }
    }
}

/// The craft material and the spring and perf systems (they run only while craft pieces with
/// chains, or a `craft.perf` recording, exist).
pub struct CraftPlugin;

/// Bake and GPU sharing across instances (default on; `WP_CRAFT_SHARE=0` turns it off).
pub fn share_on() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("WP_CRAFT_SHARE").map_or(true, |v| v != "0"))
}

/// A craft boot: `--craft`, WP_CRAFT=1, WP_MEDIUM=craft, the craft studio or a maps/craft_* world. Only then does the plugin
/// register: a material plugin adds entities at build time, which would shift every later entity
/// id (K1) and so the look of a plain boot.
pub fn enabled() -> bool {
    static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *E.get_or_init(|| {
        std::env::args().any(|a| a == "--craft" || a.contains("craft_studio") || a.replace('\\', "/").contains("maps/craft_"))
            || std::env::var("WP_CRAFT").is_ok_and(|v| v == "1")
            || std::env::var("WP_MEDIUM").is_ok_and(|v| v == "craft")
            // a map with a craft medium (C3 writes <map>/craft.json): the boot's only file check
            || std::env::args().skip_while(|a| a != "--world").nth(1).is_some_and(|w| std::path::Path::new(&w).join("craft.json").is_file())
    })
}

impl Plugin for CraftPlugin {
    fn build(&self, app: &mut App) {
        if !enabled() {
            return;
        }
        mat::register(app);
        // the craft boot's texture line (KTX2 headers only; the gate fails on a PNG fallback)
        println!("{}", mat::probe());
        app.add_systems(Update, (springs.run_if(any_with_component::<Springs>), api::perf_tick.run_if(resource_exists::<api::Perf>)));
    }
}
