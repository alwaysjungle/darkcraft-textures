//! Live fire and smoke (round 10), on Bevy alone with our own shader (shaders/fire.wesl).
//! - Fires are entities (`Fire`: kind, size, its own phase); the FIRE row places them, level
//!   saves keep them (fires.txt, with the wind), torches and braziers carry one (`attached`).
//! - Flames: camera-facing billboards (cylindrical, so they stay upright), several tongues for
//!   the big kinds, animated in the shader (noise scrolling up a vertical gradient, licking
//!   tongues, emissive so they bloom, additive), all near fires batched into one mesh a frame.
//! - Smoke and embers: a CPU pool with a fixed budget (`SMOKE_MAX`, `EMBER_MAX`). Puffs grow and
//!   fade, rise with buoyancy, bend with the wind (`Wind`, set with the FIRE tool) and stop at a
//!   ceiling (a voxel or piece above the fire); they take the daylight and the fire's glow, dark
//!   for a burning ruin, pale for a campfire. Embers fly up and cool from yellow to dark red.
//!   One sorted, camera-facing batch for smoke and one for embers.
//! - Light: a pool of `LIGHTS` point lights goes to the nearest lit fires each frame, flickering.
//! - Cost: fires past `SIM_R` emit nothing (the rate falls off from `FULL_R`), flames past
//!   `FLAME_R` aren't drawn; particles die past the simulation range.

use crate::arch::PieceBounds;
use crate::state::{CamRig, Vw};
use crate::voxel::{World, VOXEL};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FireKind {
    Candle,
    Torch,
    Campfire,
    Bonfire,
    Ruin,
    Plume,
    Smoulder,
    Wisp,
    Chimney,
    Low,
}

/// Fire and smoke are separate effects: the flames (FIRE row) make no smoke, the smoke (SMOKE
/// row) has no flame; put a smoke on a fire to have both. Order = saved ids.
pub const FIRE_KINDS: [(&str, FireKind); 10] = [
    ("Candle Flame", FireKind::Candle),
    ("Torch Fire", FireKind::Torch),
    ("Campfire", FireKind::Campfire),
    ("Bonfire", FireKind::Bonfire),
    ("Blaze", FireKind::Ruin),
    ("Smoke Column", FireKind::Plume),
    ("Ember Bed", FireKind::Smoulder),
    ("Thin Smoke", FireKind::Wisp),
    ("Chimney Smoke", FireKind::Chimney),
    ("Low Smoke", FireKind::Low),
];

impl FireKind {
    pub fn id(self) -> u8 {
        self as u8
    }
    pub fn from_id(i: u8) -> Option<Self> {
        FIRE_KINDS.get(i as usize).map(|k| k.1)
    }
    pub fn from_name(n: &str) -> Option<Self> {
        FIRE_KINDS.iter().find(|k| k.0 == n).map(|k| k.1)
    }
    pub fn name(self) -> &'static str {
        FIRE_KINDS[self as usize].0
    }
    /// a smoke (SMOKE row), not a flame
    pub fn is_smoke(self) -> bool {
        matches!(self, FireKind::Plume | FireKind::Wisp | FireKind::Chimney | FireKind::Low)
    }
}

/// What a kind makes at size 1: flame height (m) and how far its tongues spread, smoke per
/// second (its darkness, puff size, life), embers per second, light.
struct Spec {
    flame: f32,
    spread: f32,
    tongues: u32,
    smoke: f32,
    dark: f32,
    puff: f32,
    life: f32,
    embers: f32,
    light: f32,
    range: f32,
    /// buoyancy (1 = rises like hot smoke; low = hangs and creeps along the ground)
    rise: f32,
}

fn spec(k: FireKind) -> Spec {
    use FireKind::*;
    match k {
        Candle => Spec { flame: 0.12, spread: 0.0, tongues: 1, smoke: 0.0, dark: 0.15, puff: 0.08, life: 3.0, embers: 0.0, light: 20_000.0, range: 3.0, rise: 1.0 },
        Torch => Spec { flame: 0.55, spread: 0.0, tongues: 2, smoke: 0.0, dark: 0.45, puff: 0.3, life: 4.0, embers: 2.0, light: 300_000.0, range: 9.0, rise: 1.0 },
        Campfire => Spec { flame: 1.0, spread: 0.25, tongues: 3, smoke: 0.0, dark: 0.25, puff: 0.6, life: 6.0, embers: 6.0, light: 900_000.0, range: 14.0, rise: 1.0 },
        Bonfire => Spec { flame: 2.6, spread: 0.7, tongues: 4, smoke: 0.0, dark: 0.5, puff: 1.4, life: 8.0, embers: 16.0, light: 3_000_000.0, range: 24.0, rise: 1.0 },
        Ruin => Spec { flame: 3.2, spread: 2.2, tongues: 7, smoke: 0.0, dark: 0.92, puff: 2.6, life: 11.0, embers: 22.0, light: 4_000_000.0, range: 30.0, rise: 1.0 },
        Plume => Spec { flame: 0.0, spread: 0.9, tongues: 0, smoke: 18.0, dark: 0.88, puff: 2.2, life: 14.0, embers: 0.0, light: 0.0, range: 0.0, rise: 1.2 },
        Smoulder => Spec { flame: 0.0, spread: 0.6, tongues: 0, smoke: 0.0, dark: 0.35, puff: 0.5, life: 6.0, embers: 5.0, light: 60_000.0, range: 5.0, rise: 1.0 },
        Wisp => Spec { flame: 0.0, spread: 0.08, tongues: 0, smoke: 1.6, dark: 0.22, puff: 0.22, life: 6.0, embers: 0.0, light: 0.0, range: 0.0, rise: 0.8 },
        Chimney => Spec { flame: 0.0, spread: 0.15, tongues: 0, smoke: 4.0, dark: 0.45, puff: 0.6, life: 10.0, embers: 0.0, light: 0.0, range: 0.0, rise: 1.0 },
        Low => Spec { flame: 0.0, spread: 2.5, tongues: 0, smoke: 6.0, dark: 0.4, puff: 2.4, life: 16.0, embers: 0.0, light: 0.0, range: 0.0, rise: 0.12 },
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Fire {
    pub kind: FireKind,
    pub size: f32,
    pub seed: f32,
    /// part of a light prop (lights.rs): not saved, lit by the prop's own light
    pub attached: bool,
}

#[derive(Component, Default)]
pub struct FireState {
    smoke: f32,
    embers: f32,
    ceil: f32,
    ceil_at: f32,
}

fn seed_of(p: Vec3) -> f32 {
    ((p.x * 12.9898 + p.y * 4.1414 + p.z * 78.233).sin() * 43758.547).fract().abs()
}

/// A placed fire (saved with the level).
pub fn spawn(commands: &mut Commands, kind: FireKind, pos: Vec3, size: f32) -> Entity {
    commands.spawn((Transform::from_translation(pos), Visibility::default(), Fire { kind, size, seed: seed_of(pos), attached: false }, FireState::default())).id()
}

/// A live flame for a light prop (lights.rs), at `at` in the prop's frame.
pub fn attached(kind: FireKind, at: Vec3, size: f32, seed: f32) -> impl Bundle {
    (Transform::from_translation(at), Visibility::default(), Fire { kind, size, seed: seed.fract(), attached: true }, FireState::default())
}

/// The wind the smoke and embers bend with: toward `dir` (radians from +z, turning toward +x),
/// `strength` m/s. Set with the FIRE tool (N / Shift+N turn it, B / Shift+B weaker / stronger).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    pub dir: f32,
    pub strength: f32,
}

impl Default for Wind {
    fn default() -> Self {
        Wind { dir: 0.7, strength: 1.5 }
    }
}

impl Wind {
    pub fn vec(&self) -> Vec2 {
        Vec2::new(self.dir.sin(), self.dir.cos()) * self.strength
    }
    pub fn describe(&self) -> String {
        const C: [&str; 8] = ["+z", "+x+z", "+x", "+x-z", "-z", "-x-z", "-x", "-x+z"];
        let i = ((self.dir.rem_euclid(std::f32::consts::TAU) / std::f32::consts::FRAC_PI_4).round() as usize) % 8;
        format!("wind {:.1} m/s toward {}", self.strength, C[i])
    }
}

/// The FIRE tool's size ([ ]).
#[derive(Resource)]
pub struct FireTool {
    pub size: f32,
}

impl Default for FireTool {
    fn default() -> Self {
        FireTool { size: 1.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub p: Vec3,
    pub v: Vec3,
    pub age: f32,
    pub life: f32,
    s0: f32,
    s1: f32,
    dark: f32,
    pub ceil: f32,
    src: f32,
    seed: f32,
    glow: f32,
    rise: f32,
}

pub const SMOKE_MAX: usize = 5000;
pub const EMBER_MAX: usize = 1500;
pub const LIGHTS: usize = 6;
const FLAME_R: f32 = 260.0;
const SIM_R: f32 = 180.0;
const FULL_R: f32 = 60.0;
const LIGHT_R: f32 = 90.0;

#[derive(Resource, Default)]
pub struct FireFx {
    smoke: Vec<Part>,
    embers: Vec<Part>,
    rng: u32,
    meshes: Vec<Handle<Mesh>>,
    ents: Vec<Entity>,
    lights: Vec<Entity>,
    /// fires in the world, flames drawn, lights given out (this frame)
    pub fires: usize,
    pub drawn: usize,
    pub lit: usize,
}

impl FireFx {
    pub fn particles(&self) -> usize {
        self.smoke.len() + self.embers.len()
    }
    pub fn embers(&self) -> usize {
        self.embers.len()
    }
    fn rnd(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / 16_777_216.0
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FireMaterial {
    /// x: 0 flame, 1 smoke, 2 ember
    #[uniform(0)]
    pub params: Vec4,
    pub alpha: AlphaMode,
}

impl Material for FireMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://worldplanner/shaders/fire.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        self.alpha
    }
}

pub struct FirePlugin;

impl Plugin for FirePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shaders/fire.wesl");
        app.add_plugins(MaterialPlugin::<FireMaterial>::default())
            .init_resource::<Wind>()
            .init_resource::<FireTool>()
            .init_resource::<FireFx>()
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, update);
    }
}

fn blank() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0f32; 2]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<FireMaterial>>, mut fx: ResMut<FireFx>) {
    for (m, a) in [(0.0, AlphaMode::Add), (1.0, AlphaMode::Blend), (2.0, AlphaMode::Add)] {
        let h = meshes.add(blank());
        let mat = mats.add(FireMaterial { params: Vec4::new(m, 0.0, 0.0, 0.0), alpha: a });
        let e = commands.spawn((Mesh3d(h.clone()), MeshMaterial3d(mat), Transform::default(), Visibility::Hidden, NoFrustumCulling, NotShadowCaster)).id();
        fx.meshes.push(h);
        fx.ents.push(e);
    }
    for _ in 0..LIGHTS {
        let l = commands.spawn((PointLight { intensity: 0.0, range: 1.0, color: Color::srgb(1.0, 0.6, 0.3), shadow_maps_enabled: false, ..default() }, Transform::default(), Visibility::Hidden)).id();
        fx.lights.push(l);
    }
    fx.rng = 0x9e37_79b9;
}

#[derive(Default)]
struct Quads {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    uvb: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Quads {
    /// A quad round `c` spanning `r` (half width) and `u` (half height), facing `n`.
    fn quad(&mut self, c: Vec3, r: Vec3, u: Vec3, n: Vec3, uvb: [f32; 2], col: [f32; 4]) {
        let b = self.pos.len() as u32;
        for (p, uv) in [(c - r - u, [0.0, 1.0]), (c + r - u, [1.0, 1.0]), (c + r + u, [1.0, 0.0]), (c - r + u, [0.0, 0.0])] {
            self.pos.push(p.into());
            self.nrm.push(n.into());
            self.uv.push(uv);
            self.uvb.push(uvb);
            self.col.push(col);
        }
        self.idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    fn write(self, m: &mut Mesh) -> bool {
        if self.idx.is_empty() {
            return false;
        }
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_1, self.uvb);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        m.insert_indices(Indices::U32(self.idx));
        true
    }
}

/// Where smoke over `p` stops: the first solid voxel 1.5 m+ above it, or the underside of a
/// piece over it, within `reach` m.
fn ceiling<'a>(w: &World, pieces: impl Iterator<Item = &'a PieceBounds>, p: Vec3, reach: f32) -> f32 {
    let base = (p / VOXEL).floor().as_ivec3();
    let mut top = p.y + reach;
    for k in 3..(reach / VOXEL) as i32 {
        let c = base + IVec3::Y * k;
        if w.get(c).solid() {
            top = c.y as f32 * VOXEL;
            break;
        }
    }
    for b in pieces {
        if p.x >= b.0.x && p.x <= b.1.x && p.z >= b.0.z && p.z <= b.1.z && b.0.y > p.y + 1.0 && b.0.y < top {
            top = b.0.y;
        }
    }
    top
}

/// One step of the smoke: buoyancy that fades with age, drag, the wind (stronger with height
/// above the fire), and the ceiling (it stops and spreads out under it). Embers: gravity
/// against a fading updraft, a little wind, bouncing off the ceiling.
pub fn step(parts: &mut [Part], dt: f32, wind: Vec2, ember: bool) {
    for q in parts.iter_mut() {
        q.age += dt;
        let k = (q.age / q.life).min(1.0);
        if ember {
            q.v.y += (-3.0 + 2.4 * (1.0 - k)) * dt;
            q.v *= (-0.5 * dt).exp();
            let a = 1.0 - (-0.4 * dt).exp();
            q.v.x += (wind.x - q.v.x) * a;
            q.v.z += (wind.y - q.v.z) * a;
            q.p += q.v * dt;
            if q.p.y > q.ceil {
                q.p.y = q.ceil;
                q.v.y = -q.v.y.abs() * 0.3;
            }
            continue;
        }
        q.v.y += 1.4 * q.rise * (1.0 - k) * dt;
        q.v *= (-0.7 * dt).exp();
        let hf = ((q.p.y - q.src) / 4.0).clamp(0.2, 1.0);
        let a = 1.0 - (-0.9 * dt).exp();
        q.v.x += (wind.x * hf - q.v.x) * a;
        q.v.z += (wind.y * hf - q.v.z) * a;
        q.p += q.v * dt;
        let s = q.s0 + (q.s1 - q.s0) * k.sqrt();
        let top = q.ceil - s * 0.4;
        if q.p.y > top {
            q.p.y = top;
            q.v.y = q.v.y.min(0.0);
            q.v.x += (q.seed - 0.5) * 2.0 * dt;
            q.v.z += (q.seed * 7.3 % 1.0 - 0.5) * 2.0 * dt;
        }
    }
}

/// The level's fires.txt: a wind line, then `kind x y z size` per placed fire.
pub fn save_txt(fires: impl Iterator<Item = (Vec3, Fire)>, wind: &Wind) -> String {
    let mut s = format!("wind {} {}\n", wind.dir, wind.strength);
    for (p, f) in fires.filter(|(_, f)| !f.attached) {
        s.push_str(&format!("{} {:.3} {:.3} {:.3} {:.3}\n", f.kind.id(), p.x, p.y, p.z, f.size));
    }
    s
}

pub fn parse_txt(t: &str) -> (Vec<(FireKind, Vec3, f32)>, Option<Wind>) {
    let (mut out, mut wind) = (Vec::new(), None);
    for l in t.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if w.first() == Some(&"wind") && w.len() >= 3 {
            if let (Ok(d), Ok(s)) = (w[1].parse(), w[2].parse()) {
                wind = Some(Wind { dir: d, strength: s });
            }
            continue;
        }
        let v: Vec<f32> = w.iter().filter_map(|x| x.parse().ok()).collect();
        if v.len() >= 5 {
            if let Some(k) = FireKind::from_id(v[0] as u8) {
                out.push((k, Vec3::new(v[1], v[2], v[3]), v[4].clamp(0.1, 10.0)));
            }
        }
    }
    (out, wind)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    time: Res<Time>,
    cam: Query<&Transform, With<CamRig>>,
    mut fires: Query<(&GlobalTransform, &Fire, &mut FireState)>,
    vw: Res<Vw>,
    pieces: Query<&PieceBounds>,
    wind: Res<Wind>,
    sky: Option<Res<crate::sky::SkyPaint>>,
    mut fx: ResMut<FireFx>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: Query<&mut Visibility, Without<Fire>>,
    mut lights: Query<(&mut PointLight, &mut Transform), (Without<CamRig>, Without<Fire>)>,
) {
    let Ok(ct) = cam.single() else { return };
    let fx = &mut *fx;
    let (dt, t) = (time.delta_secs().min(0.05), time.elapsed_secs());
    let eye = ct.translation;
    let (right, up) = (ct.right().as_vec3(), ct.up().as_vec3());
    let rh = Vec3::new(right.x, 0.0, right.z).normalize_or(Vec3::X);
    let back = right.cross(up);
    let day = sky.as_ref().map_or(1.0, |s| smoothstep(-0.1, 0.2, s.sun_el));
    let wv = wind.vec();
    // ---- emit, draw flames, and pick the nearest lit fires
    let mut flames = Quads::default();
    let mut lit: Vec<(f32, Vec3, f32, f32, f32)> = Vec::new();
    let (mut count, mut drawn) = (0, 0);
    for (gt, f, mut st) in &mut fires {
        count += 1;
        let p = gt.translation();
        let d = p.distance(eye);
        let s = spec(f.kind);
        let size = f.size.max(0.05);
        if s.flame > 0.0 && d < FLAME_R {
            drawn += 1;
            let h = s.flame * size;
            for i in 0..s.tongues {
                let a = f.seed * 37.0 + i as f32 * 2.399;
                let r = if i == 0 { 0.0 } else { s.spread * size * (0.4 + 0.6 * ((f.seed * 13.0 + i as f32 * 0.61) % 1.0)) };
                let hi = h * if i == 0 { 1.0 } else { 0.55 + 0.4 * ((f.seed * 7.0 + i as f32 * 0.37) % 1.0) };
                let c = p + Vec3::new(a.cos() * r, hi * 0.5, a.sin() * r);
                flames.quad(c, rh * hi * 0.3, Vec3::Y * hi * 0.5, back, [f.seed * 10.0 + i as f32 * 0.37, (size * s.flame).min(2.0) * 0.5], [1.0; 4]);
            }
            if s.tongues == 1 {
                // a candle's or torch's inner core
                flames.quad(p + Vec3::Y * h * 0.38 - back * 0.01, rh * h * 0.16, Vec3::Y * h * 0.36, back, [f.seed * 10.0 + 0.5, 1.0], [1.0; 4]);
            }
        }
        if s.light > 0.0 && !f.attached && d < LIGHT_R {
            lit.push((d, p + Vec3::Y * (s.flame * size * 0.6 + 0.3), s.light * size * size, s.range * size.sqrt(), f.seed));
        }
        if d > SIM_R {
            continue;
        }
        let lod = 1.0 - smoothstep(FULL_R, SIM_R, d);
        if t >= st.ceil_at {
            st.ceil = ceiling(&vw.0, pieces.iter(), p, 40.0);
            st.ceil_at = t + 3.0 + f.seed;
        }
        let rate = size.powf(1.2).min(6.0) * lod;
        st.smoke += s.smoke * rate * dt;
        st.embers += s.embers * rate * dt;
        while st.smoke >= 1.0 {
            st.smoke -= 1.0;
            if fx.smoke.len() >= SMOKE_MAX {
                break;
            }
            let (rx, rz, ru, rl) = (fx.rnd() * 2.0 - 1.0, fx.rnd() * 2.0 - 1.0, fx.rnd(), fx.rnd());
            let spread = s.spread * size + 0.05;
            fx.smoke.push(Part {
                p: p + Vec3::new(rx * spread, s.flame * size * 0.8 + 0.05, rz * spread),
                v: Vec3::new(rx * 0.3, (0.8 + 0.6 * ru) * size.sqrt() * (0.6 + s.flame.min(1.5)) * s.rise.max(0.2), rz * 0.3),
                age: 0.0,
                life: s.life * (0.7 + 0.6 * rl) * size.sqrt().clamp(0.6, 2.0),
                s0: s.puff * size * 0.4,
                s1: s.puff * size * 2.0,
                dark: s.dark,
                ceil: st.ceil,
                src: p.y,
                seed: ru,
                glow: if s.flame > 0.0 { 1.0 } else { 0.3 },
                rise: s.rise,
            });
        }
        while st.embers >= 1.0 {
            st.embers -= 1.0;
            if fx.embers.len() >= EMBER_MAX {
                break;
            }
            let (rx, rz, ru, rl) = (fx.rnd() * 2.0 - 1.0, fx.rnd() * 2.0 - 1.0, fx.rnd(), fx.rnd());
            let low = if s.flame > 0.0 { 1.0 } else { 0.25 };
            fx.embers.push(Part {
                p: p + Vec3::new(rx * (s.spread * size + 0.1), s.flame * size * 0.4 + 0.05, rz * (s.spread * size + 0.1)),
                v: Vec3::new(rx * 1.2, (2.0 + 3.0 * ru) * size.sqrt() * low, rz * 1.2) * low.max(0.5),
                age: 0.0,
                life: 0.8 + 1.4 * rl,
                s0: 0.035 * size.sqrt().max(0.6),
                s1: 0.035 * size.sqrt().max(0.6),
                dark: 0.0,
                ceil: st.ceil,
                src: p.y,
                seed: ru,
                glow: 1.0,
                rise: 1.0,
            });
        }
    }
    fx.fires = count;
    fx.drawn = drawn;
    // ---- simulate: step, then drop the old and the far
    step(&mut fx.smoke, dt, wv, false);
    step(&mut fx.embers, dt, wv * 0.5, true);
    let far = (SIM_R + 30.0) * (SIM_R + 30.0);
    fx.smoke.retain(|q| q.age < q.life && q.p.distance_squared(eye) < far);
    fx.embers.retain(|q| q.age < q.life && q.p.distance_squared(eye) < far);
    // ---- smoke: back to front, lit by the day and the fire under it
    let mut order: Vec<(f32, usize)> = fx.smoke.iter().enumerate().map(|(i, q)| (q.p.distance_squared(eye), i)).collect();
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let mut smoke = Quads::default();
    let light = 0.3 + 0.7 * day;
    for (_, i) in order {
        let q = fx.smoke[i];
        let k = (q.age / q.life).min(1.0);
        let s = q.s0 + (q.s1 - q.s0) * k.sqrt();
        let base = Vec3::new(0.66, 0.65, 0.63).lerp(Vec3::new(0.11, 0.10, 0.095), q.dark) * light;
        let glow = Vec3::new(1.0, 0.45, 0.15) * q.glow * (1.25 - 0.75 * day) * (-(q.p.y - q.src).max(0.0) / 2.5).exp();
        let c = base + glow * (0.35 + 0.65 * q.dark);
        let a = smoothstep(0.0, 0.08, k) * (1.0 - k.powf(1.5)) * (0.3 + 0.35 * q.dark);
        smoke.quad(q.p, right * s, up * s, back, [q.seed, 0.0], [c.x, c.y, c.z, a]);
    }
    // ---- embers: cooling from yellow-white to dark red
    let mut embers = Quads::default();
    for q in &fx.embers {
        let heat = 1.0 - (q.age / q.life).min(1.0);
        let c = Vec3::new(0.25, 0.04, 0.02).lerp(Vec3::new(4.0, 1.6, 0.4), heat * heat);
        embers.quad(q.p, right * q.s0, up * q.s0, back, [q.seed, 0.0], [c.x, c.y, c.z, 1.0]);
    }
    for (i, qs) in [flames, smoke, embers].into_iter().enumerate() {
        let shown = match meshes.get_mut(&fx.meshes[i]) {
            Some(mut m) => qs.write(&mut m),
            None => false,
        };
        if let Ok(mut v) = vis.get_mut(fx.ents[i]) {
            let want = if shown { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    }
    // ---- the light pool: the nearest lit fires, flickering
    lit.sort_by(|a, b| a.0.total_cmp(&b.0));
    fx.lit = lit.len().min(LIGHTS);
    for (j, &e) in fx.lights.iter().enumerate() {
        let on = j < lit.len();
        if let Ok((mut pl, mut tf)) = lights.get_mut(e) {
            if on {
                let (_, at, power, range, seed) = lit[j];
                let fl = 0.78 + 0.12 * (t * 9.1 + seed * 40.0).sin() + 0.1 * (t * 23.7 + seed * 11.0).sin();
                pl.intensity = power * fl;
                pl.range = range;
                tf.translation = at;
            } else {
                pl.intensity = 0.0;
            }
        }
        if let Ok(mut v) = vis.get_mut(e) {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn puff(ceil: f32) -> Part {
        Part { p: Vec3::ZERO, v: Vec3::new(0.0, 1.0, 0.0), age: 0.0, life: 10.0, s0: 0.2, s1: 1.0, dark: 0.5, ceil, src: 0.0, seed: 0.5, glow: 1.0, rise: 1.0 }
    }

    #[test]
    fn smoke_rises_bends_with_the_wind_and_stops_under_a_ceiling() {
        let mut free = [puff(100.0)];
        let mut roofed = [puff(3.0)];
        for _ in 0..240 {
            step(&mut free, 1.0 / 60.0, Vec2::new(2.0, 0.0), false);
            step(&mut roofed, 1.0 / 60.0, Vec2::ZERO, false);
        }
        assert!(free[0].p.y > 4.0, "rises: {}", free[0].p.y);
        assert!(free[0].p.x > 1.0 && free[0].p.z.abs() < 0.01, "drifts with the wind: {:?}", free[0].p);
        assert!(roofed[0].p.y < 3.0 && roofed[0].p.y > 2.0, "stops under the ceiling: {}", roofed[0].p.y);
        // an ember thrown up comes back down
        let mut e = [Part { v: Vec3::new(0.0, 4.0, 0.0), life: 2.0, ..puff(100.0) }];
        let mut top: f32 = 0.0;
        for _ in 0..180 {
            step(&mut e, 1.0 / 60.0, Vec2::ZERO, true);
            top = top.max(e[0].p.y);
        }
        assert!(top > 1.0 && e[0].p.y < top, "flies up and falls: top {top}, now {}", e[0].p.y);
    }

    #[test]
    fn fires_and_wind_save_and_load() {
        let fires = [
            (Vec3::new(1.0, 2.0, 3.0), Fire { kind: FireKind::Bonfire, size: 1.5, seed: 0.3, attached: false }),
            (Vec3::new(4.0, 5.0, 6.0), Fire { kind: FireKind::Torch, size: 0.45, seed: 0.1, attached: true }),
            (Vec3::new(-7.5, 0.0, 9.25), Fire { kind: FireKind::Smoulder, size: 0.5, seed: 0.9, attached: false }),
        ];
        let w = Wind { dir: 2.0, strength: 4.5 };
        let (back, wind) = parse_txt(&save_txt(fires.iter().copied(), &w));
        assert_eq!(wind, Some(w));
        assert_eq!(back, vec![(FireKind::Bonfire, Vec3::new(1.0, 2.0, 3.0), 1.5), (FireKind::Smoulder, Vec3::new(-7.5, 0.0, 9.25), 0.5)], "attached flames aren't saved");
        for (n, k) in FIRE_KINDS {
            assert_eq!((FireKind::from_name(n), FireKind::from_id(k.id()), k.name()), (Some(k), Some(k), n));
        }
    }
}
