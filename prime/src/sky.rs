//! Sky Studio: hand-paint clouds and sky tint onto a dome around the camera.
//! Two equirectangular RGBA layers (1024x512): clouds (rgb colour, a coverage) and tint
//! (rgb colour, a strength). Saved as PNGs (worlds/sky_clouds.png, worlds/sky_tint.png) so
//! they can also be painted in any image editor. Arrow keys move the sun (time of day).

use crate::noise::fbm_p;
use crate::state::*;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

pub const SW: usize = 1024;
pub const SH: usize = 512;
const DOME_R: f32 = 9000.0;

pub const PALETTE: [(&str, [u8; 3]); 8] = [
    ("Bone White", [232, 230, 224]),
    ("Ash Grey", [150, 150, 154]),
    ("Storm", [66, 68, 76]),
    ("Dusk Gold", [236, 168, 92]),
    ("Ember", [196, 88, 52]),
    ("Faded Rose", [196, 128, 136]),
    ("Abyss Violet", [112, 86, 146]),
    ("Pale Teal", [138, 178, 172]),
];

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct SkyMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub clouds: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    pub tint: Handle<Image>,
    /// xyz: direction toward the sun, w: drift speed (turns per second)
    #[uniform(4)]
    pub sun: Vec4,
    /// x: brightness, y: cloud detail amount
    #[uniform(5)]
    pub params: Vec4,
}

impl Material for SkyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://worldplanner/shaders/sky.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(
        _pipeline: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        // seen from inside: draw both faces
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shaders/sky.wesl");
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default());
        // R3: the atmosphere's env map is re-filtered only when the sky changes (EnvCache). Opt-in (WP_ENV_CACHE=1):
        // on by default it changed the ambient light of every gated shot (PERF-1: G4 arch_court 14 dB, darker
        // shadows and banners), so the default stays Bevy's per-frame filter, bit-exact with the baseline
        if std::env::var("WP_ENV_CACHE").is_ok_and(|v| v == "1") {
            app.add_plugins(EnvCache);
        }
    }
}

/// R3 render lane: cache the atmosphere's environment map. `AtmosphereEnvironmentMapLight` bakes the sky
/// into a cube every frame and Bevy's `GeneratedEnvironmentMapLight` filters it (downsample, copy, radiance
/// and irradiance passes: 0.6 ms GPU a frame at 1080p in RX0, more at 4K) although it only changes with
/// the sky. The filters now run for ENV_FRAMES frames after an input changes; between, the last filtered
/// maps (persistent images) stay bound. Inputs: every directional light (direction, colour, illuminance,
/// visibility: sun, moon, time of day), the Atmosphere / AtmosphereSettings / env-light components and the
/// ScatteringMedium assets (weather, medium), the camera height (the sky-view LUT is sampled there: ENV_DY)
/// and ground position (ENV_DXZ); a refresh every ENV_REFRESH frames, and every frame while any render
/// pipeline is still compiling (the first good bake can't be missed). The filters read the cube the frame
/// before baked, hence 3 frames. The cube bake (0.01 ms) and the per-view LUTs (render_sky and the aerial
/// view need them) still run every frame. Opt-in with `WP_ENV_CACHE=1`; default = the per-frame path.
pub struct EnvCache;
const ENV_FRAMES: u8 = 3;
const ENV_DY: f32 = 0.5;
const ENV_DXZ: f32 = 1000.0;
const ENV_REFRESH: u32 = 1200;
/// Bumped by the main world on any input change; the render world restarts its bake count.
static ENV_REQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

impl Plugin for EnvCache {
    fn build(&self, app: &mut App) {
        use bevy::render::{Render, RenderApp, RenderSystems};
        app.add_systems(Last, env_watch);
        if let Some(ra) = app.get_sub_app_mut(RenderApp) {
            ra.init_resource::<EnvGate>()
                .add_systems(Render, env_gate.after(RenderSystems::PrepareBindGroups).before(bevy::pbr::generate::downsampling_system).before(RenderSystems::Render));
        }
    }
}

/// `env_watch` state: the inputs at the last bake request.
#[derive(Default)]
struct EnvWatch {
    key: u64,
    pos: Option<Vec3>,
    at: u32,
    init: bool,
}

/// Main world, Last (transforms final): request a bake when an input of the env map changed.
#[allow(clippy::too_many_arguments)]
fn env_watch(
    frames: Res<bevy::diagnostic::FrameCount>,
    lights: Query<(&GlobalTransform, &DirectionalLight, Option<&InheritedVisibility>)>,
    cams: Query<&GlobalTransform, With<bevy::light::AtmosphereEnvironmentMapLight>>,
    atmo: Query<(), Changed<bevy::light::Atmosphere>>,
    sets: Query<(), Changed<bevy::pbr::AtmosphereSettings>>,
    envl: Query<(), Changed<bevy::light::AtmosphereEnvironmentMapLight>>,
    mut media: MessageReader<AssetEvent<bevy::light::atmosphere::ScatteringMedium>>,
    mut w: Local<EnvWatch>,
) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (t, l, v) in &lights {
        let c = l.color.to_linear();
        for x in t.forward().to_array().into_iter().chain([c.red, c.green, c.blue, l.illuminance]) {
            x.to_bits().hash(&mut h);
        }
        v.is_none_or(|v| v.get()).hash(&mut h);
    }
    let key = h.finish();
    let cam = cams.iter().next().map(|t| t.translation());
    let moved = match (cam, w.pos) {
        (Some(c), Some(p)) => (c.y - p.y).abs() >= ENV_DY || Vec2::new(c.x - p.x, c.z - p.z).length() >= ENV_DXZ,
        (None, None) => false,
        _ => true,
    };
    let medium = media.read().count() > 0;
    if !w.init || key != w.key || moved || medium || !atmo.is_empty() || !sets.is_empty() || !envl.is_empty() || frames.0.wrapping_sub(w.at) >= ENV_REFRESH {
        *w = EnvWatch { key, pos: cam, at: frames.0, init: true };
        ENV_REQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Render world: frames each probe was filtered with every pipeline ready since the last request.
#[derive(Resource, Default)]
struct EnvGate {
    req: u32,
    frames: std::collections::HashMap<Entity, u8>,
}

/// Render world, after the bind groups are made and before the env-map filters: a probe already filtered
/// ENV_FRAMES times for the current inputs loses its filter bind groups for this frame, so Bevy's
/// downsampling and filtering systems skip it (they are made again next frame).
fn env_gate(world: &mut World) {
    use bevy::pbr::generate::GeneratorBindGroups;
    use std::sync::atomic::Ordering::Relaxed;
    let req = ENV_REQ.load(Relaxed);
    let ready = world.resource::<bevy::render::render_resource::PipelineCache>().waiting_pipelines().next().is_none();
    let mut q = world.query_filtered::<Entity, With<GeneratorBindGroups>>();
    let ents: Vec<Entity> = q.iter(world).collect();
    let mut skip = Vec::new();
    {
        let mut g = world.resource_mut::<EnvGate>();
        if g.req != req {
            g.req = req;
            g.frames.clear();
        }
        for &e in &ents {
            let n = g.frames.entry(e).or_insert(0);
            if ready && *n >= ENV_FRAMES {
                skip.push(e);
            } else if ready {
                *n += 1;
            }
        }
    }
    crate::bench::ENV_RUN.fetch_add((ents.len() - skip.len()) as u64, Relaxed);
    crate::bench::ENV_SKIP.fetch_add(skip.len() as u64, Relaxed);
    for e in skip {
        world.entity_mut(e).remove::<GeneratorBindGroups>();
    }
}

#[derive(Component)]
pub struct SkyDome;

/// Cool fill light that takes over when the sun is below the horizon (stylised night).
#[derive(Component)]
pub struct Moon;

/// Volumetric fog volume that follows the camera (light shafts).
#[derive(Component)]
pub struct VolumeFollow;

pub const PRESETS: [(&str, f32, f32); 4] = [("Dawn", -2.0, 0.07), ("Noon", -2.3, 1.15), ("Dusk", 0.9, 0.05), ("Night", 0.9, -0.12)];

/// The distance haze (round 9), per scene: saved with the level (haze.txt) and set in the sky
/// studio (K): H / Shift+H thinner / thicker, G / Shift+G starts nearer / farther, C its colour.
/// Clear up to `start` (m), then linear to full at `start + 2.3 / density`; main.rs `underwater`
/// dims its colour with the daylight. The default keeps a 400 m silhouette legible: 13 % haze
/// there, 42 % at 1 km, slightly blue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haze {
    pub density: f32,
    pub start: f32,
    pub color: [f32; 3],
    pub preset: usize,
}

pub const HAZE_COLOURS: &[(&str, [f32; 3])] = &[
    ("clear blue", [0.47, 0.54, 0.64]),
    ("cool grey", [0.45, 0.48, 0.53]),
    ("dusk amber", [0.62, 0.52, 0.42]),
    ("storm green", [0.38, 0.44, 0.40]),
    ("pale mist", [0.66, 0.68, 0.70]),
];

impl Default for Haze {
    fn default() -> Self {
        Haze { density: 0.0011, start: 120.0, color: HAZE_COLOURS[0].1, preset: 0 }
    }
}

impl Haze {
    pub fn falloff(&self) -> bevy::pbr::FogFalloff {
        bevy::pbr::FogFalloff::Linear { start: self.start, end: self.start + 2.3 / self.density.max(1e-5) }
    }
    pub fn to_txt(&self) -> String {
        format!("{} {} {} {} {} {}\n", self.density, self.start, self.color[0], self.color[1], self.color[2], self.preset)
    }
    pub fn from_txt(s: &str) -> Option<Haze> {
        let v: Vec<f32> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        (v.len() >= 5).then(|| Haze { density: v[0].clamp(1e-5, 0.05), start: v[1].clamp(0.0, 5000.0), color: [v[2], v[3], v[4]], preset: v.get(5).map_or(0, |p| *p as usize % HAZE_COLOURS.len()) })
    }
    pub fn describe(&self) -> String {
        format!("{:.2} per km from {:.0} m, {}", self.density * 1000.0, self.start, HAZE_COLOURS[self.preset % HAZE_COLOURS.len()].0)
    }
}

#[derive(Resource)]
pub struct SkyPaint {
    pub clouds: Vec<u8>,
    pub tint: Vec<u8>,
    pub clouds_img: Handle<Image>,
    pub tint_img: Handle<Image>,
    pub mat: Handle<SkyMaterial>,
    pub layer: u8,
    pub size_deg: f32,
    pub strength: f32,
    pub color_i: usize,
    pub drift: f32,
    pub sun_az: f32,
    pub sun_el: f32,
    pub dirty: bool,
    pub preset: usize,
    pub volumetric: bool,
    /// the distance haze (saved with the level)
    pub haze: Haze,
}

impl SkyPaint {
    pub fn sun_dir(&self) -> Vec3 {
        let (sa, ca) = self.sun_az.sin_cos();
        let (se, ce) = self.sun_el.sin_cos();
        Vec3::new(ca * ce, se, sa * ce)
    }

    fn uv(&self, dir: Vec3, time: f32) -> (f32, f32) {
        let u = (dir.z.atan2(dir.x) / std::f32::consts::TAU + 0.5 - time * self.drift).rem_euclid(1.0);
        let v = dir.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI;
        (u, v)
    }

    /// Paints (or erases) the active layer with a soft round brush aimed along `dir`.
    pub fn paint(&mut self, dir: Vec3, erase: bool, dt: f32, time: f32) {
        let (u, v) = self.uv(dir, time);
        let (cx, cy) = (u * SW as f32, v * SH as f32);
        let rv = (self.size_deg / 180.0 * SH as f32).max(1.0);
        let ru = rv / (v * std::f32::consts::PI).sin().max(0.08);
        let col = PALETTE[self.color_i].1;
        let buf = if self.layer == 0 { &mut self.clouds } else { &mut self.tint };
        for py in (cy - rv).floor() as i32..=(cy + rv).ceil() as i32 {
            if py < 0 || py >= SH as i32 {
                continue;
            }
            for px in (cx - ru).floor() as i32..=(cx + ru).ceil() as i32 {
                let dx = (px as f32 + 0.5 - cx) / ru;
                let dy = (py as f32 + 0.5 - cy) / rv;
                let d2 = dx * dx + dy * dy;
                if d2 > 1.0 {
                    continue;
                }
                let fall = (1.0 - d2).powi(2) * self.strength * dt * 3.0;
                let i = (py as usize * SW + px.rem_euclid(SW as i32) as usize) * 4;
                let a = buf[i + 3] as f32 / 255.0;
                if erase {
                    buf[i + 3] = ((a - fall).max(0.0) * 255.0) as u8;
                } else {
                    let na = (a + fall).min(1.0);
                    // colour blends toward the brush, weighted by how much is being added
                    let k = (fall / na.max(0.01)).min(1.0);
                    for c in 0..3 {
                        let cur = buf[i + c] as f32;
                        buf[i + c] = (cur + (col[c] as f32 - cur) * k) as u8;
                    }
                    buf[i + 3] = (na * 255.0) as u8;
                }
            }
        }
        self.dirty = true;
    }

    pub fn save(&self, dir: &str) -> Result<(), String> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        for (name, buf) in [("sky_clouds.png", &self.clouds), ("sky_tint.png", &self.tint)] {
            image::RgbaImage::from_raw(SW as u32, SH as u32, buf.clone())
                .ok_or("bad buffer")?
                .save(format!("{dir}/{name}"))
                .map_err(|e| e.to_string())?;
        }
        std::fs::write(format!("{dir}/haze.txt"), self.haze.to_txt()).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load(&mut self, dir: &str) -> Result<(), String> {
        for (name, layer) in [("sky_clouds.png", 0), ("sky_tint.png", 1)] {
            let img = image::open(format!("{dir}/{name}")).map_err(|e| e.to_string())?;
            let img = image::imageops::resize(&img.to_rgba8(), SW as u32, SH as u32, image::imageops::FilterType::Triangle);
            let data = img.into_raw();
            if layer == 0 { self.clouds = data } else { self.tint = data }
        }
        // the haze (levels saved before round 9 keep the default)
        if let Some(h) = std::fs::read_to_string(format!("{dir}/haze.txt")).ok().and_then(|t| Haze::from_txt(&t)) {
            self.haze = h;
        }
        self.dirty = true;
        Ok(())
    }
}

fn layer_image(data: &[u8]) -> Image {
    let mut img = Image::new(
        Extent3d { width: SW as u32, height: SH as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data.to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    );
    img.sampler = bevy::image::ImageSampler::linear();
    img
}

/// Inward-facing UV sphere (seen from inside).
fn dome_mesh() -> Mesh {
    let (rings, segs) = (48u32, 96u32);
    let (mut pos, mut nrm, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for r in 0..=rings {
        let th = r as f32 / rings as f32 * std::f32::consts::PI;
        for s in 0..=segs {
            let ph = s as f32 / segs as f32 * std::f32::consts::TAU;
            let p = Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin());
            pos.push(p.to_array());
            nrm.push((-p).to_array());
        }
    }
    for r in 0..rings {
        for s in 0..segs {
            let a = r * (segs + 1) + s;
            let b = a + segs + 1;
            idx.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_indices(Indices::U32(idx))
}

pub fn setup_sky(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut mats: ResMut<Assets<SkyMaterial>>, mut meshes: ResMut<Assets<Mesh>>) {
    // starting sky: drifting bands of broken cloud, so the dome isn't empty; paint over it
    let mut clouds = vec![0u8; SW * SH * 4];
    for y in 0..SH {
        for x in 0..SW {
            let (u, v) = ((x as f32 + 0.5) / SW as f32, (y as f32 + 0.5) / SH as f32);
            let n = fbm_p(u, v * 0.5, 6, 5, 901) * 0.5 + 0.5;
            let band = (1.0 - ((v - 0.34) / 0.2).powi(2)).max(0.0);
            let a = crate::noise::smoothstep(0.44, 0.6, n) * band.sqrt();
            let i = (y * SW + x) * 4;
            clouds[i..i + 4].copy_from_slice(&[214, 212, 208, (a * 255.0) as u8]);
        }
    }
    let tint = vec![0u8; SW * SH * 4];
    let clouds_img = images.add(layer_image(&clouds));
    let tint_img = images.add(layer_image(&tint));
    let sky = SkyPaint {
        clouds,
        tint,
        clouds_img: clouds_img.clone(),
        tint_img: tint_img.clone(),
        mat: Handle::default(),
        // a kit mountain is seen from kilometres off: thinner haze, starting further out
        haze: if crate::maps::read(crate::level_dir()).is_some_and(|m| m.biome == "kit") { Haze { density: 0.00035, start: 400.0, ..Haze::default() } } else { Haze::default() },
        layer: 0,
        size_deg: 9.0,
        strength: 0.8,
        color_i: 0,
        drift: 0.0004,
        sun_az: -2.3,
        sun_el: 0.5,
        dirty: false,
        preset: 1,
        volumetric: false,
    };
    // WP_TIME=dawn|noon|dusk|night picks the starting time of day
    let mut sky = sky;
    if let Ok(t) = std::env::var("WP_TIME") {
        if let Some(i) = PRESETS.iter().position(|p| p.0.eq_ignore_ascii_case(&t)) {
            sky.preset = i;
            sky.sun_az = PRESETS[i].1;
            sky.sun_el = PRESETS[i].2;
        }
    }
    commands.spawn((
        DirectionalLight { color: Color::srgb(0.55, 0.65, 1.0), illuminance: 0.0, shadow_maps_enabled: false, ..default() },
        Transform::default().looking_to(Vec3::new(0.4, -0.6, 0.3), Vec3::Y),
        Moon,
    ));
    let mat = mats.add(SkyMaterial { clouds: clouds_img, tint: tint_img, sun: sky.sun_dir().extend(sky.drift), params: Vec4::new(1.0, 0.7, 0.0, 0.0) });
    commands.spawn((Mesh3d(meshes.add(dome_mesh())), MeshMaterial3d(mat.clone()), Transform::from_scale(Vec3::splat(DOME_R)), NotShadowCaster, NoFrustumCulling, SkyDome));
    commands.insert_resource(SkyPaint { mat, ..sky });
}

#[allow(clippy::too_many_arguments)]
pub fn sky_studio(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<Wheel>,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut tool: ResMut<Tool>,
    mut sky: ResMut<SkyPaint>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<SkyMaterial>>,
    cam: Query<(Entity, &Transform), (With<CamRig>, Without<SkyDome>, Without<DirectionalLight>, Without<VolumeFollow>)>,
    mut dome: Query<&mut Transform, (With<SkyDome>, Without<CamRig>, Without<DirectionalLight>, Without<VolumeFollow>)>,
    mut sun: Query<(Entity, &mut Transform, &mut DirectionalLight), (Without<Moon>, Without<CamRig>, Without<SkyDome>, Without<VolumeFollow>)>,
    mut moon: Query<(&mut Transform, &mut DirectionalLight), (With<Moon>, Without<CamRig>, Without<SkyDome>, Without<VolumeFollow>)>,
    mut vol: Query<(Entity, &mut Transform), (With<VolumeFollow>, Without<CamRig>, Without<SkyDome>, Without<DirectionalLight>)>,
    mut commands: Commands,
) {
    let Ok((_cam_e, ct)) = cam.single() else { return };
    let ct = *ct;
    if let Ok(mut d) = dome.single_mut() {
        d.translation = ct.translation;
    }
    for (_, mut vt) in &mut vol {
        vt.translation = ct.translation;
    }
    // V: volumetric light shafts on/off
    if win.focused && keys.just_pressed(KeyCode::KeyV) {
        sky.volumetric = !sky.volumetric;
        // the camera VolumetricFog and the sun's VolumetricLight belong to fog::sync, which keeps
        // them while any fog volume exists (atmosphere zones survive V-off); V only adds or
        // removes the camera-following light-shaft volume.
        if sky.volumetric {
            commands.spawn((
                bevy::light::FogVolume { density_factor: 0.015, scattering: 0.35, absorption: 0.25, ..default() },
                Transform::from_translation(ct.translation).with_scale(Vec3::new(260.0, 90.0, 260.0)),
                VolumeFollow,
            ));
        } else {
            for (e, _) in &vol {
                commands.entity(e).despawn();
            }
        }
        tool.msg = format!("light shafts {}", if sky.volumetric { "on" } else { "off" });
    }
    let dt = time.delta_secs().min(0.05);
    if (win.focused || crate::script::active()) && keys.just_pressed(KeyCode::KeyK) {
        tool.sky_mode = !tool.sky_mode;
        tool.msg = if tool.sky_mode { "SKY STUDIO".into() } else { String::new() };
    }
    let mut sun_changed = false;
    if tool.sky_mode && (win.focused || crate::script::active()) {
        // the haze: H / Shift+H thinner / thicker, G / Shift+G starts nearer / farther, C colour
        let hshift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let (kh, kg, kc) = (keys.just_pressed(KeyCode::KeyH), keys.just_pressed(KeyCode::KeyG), keys.just_pressed(KeyCode::KeyC));
        if kh {
            sky.haze.density = (sky.haze.density * if hshift { 1.25 } else { 0.8 }).clamp(0.00005, 0.05);
        }
        if kg {
            sky.haze.start = (sky.haze.start + if hshift { 25.0 } else { -25.0 }).clamp(0.0, 2000.0);
        }
        if kc {
            sky.haze.preset = (sky.haze.preset + 1) % HAZE_COLOURS.len();
            sky.haze.color = HAZE_COLOURS[sky.haze.preset].1;
        }
        if kh || kg || kc {
            tool.msg = format!("haze: {} (H / Shift+H density, G / Shift+G start, C colour; saved with the level)", sky.haze.describe());
        }
        if keys.just_pressed(KeyCode::F5) {
            tool.msg = match crate::persistence::update_sky(std::path::Path::new(crate::level_dir()), |folder| {
                sky.save(&folder.to_string_lossy()).map_err(std::io::Error::other)
            }) {
                Ok(()) => format!("sky saved to {}", crate::level_dir()),
                Err(e) => format!("sky save failed: {e}"),
            };
        }
        if keys.just_pressed(KeyCode::F9) {
            tool.msg = match crate::persistence::resolve(std::path::Path::new(crate::level_dir()))
                .map_err(|e| e.to_string()).and_then(|folder| sky.load(&folder.to_string_lossy())) {
                Ok(()) => "sky loaded".into(),
                Err(e) => format!("sky load failed: {e}"),
            };
        }
        let ctrl = keys.pressed(KeyCode::ControlLeft);
        if wheel.steps != 0 {
            if ctrl {
                sky.strength = (sky.strength + wheel.steps as f32 * 0.1).clamp(0.1, 3.0);
            } else {
                sky.size_deg = (sky.size_deg * (1.0 + wheel.steps as f32 * 0.15)).clamp(1.0, 60.0);
            }
        }
        if keys.just_pressed(KeyCode::Digit1) {
            sky.layer = 0;
        }
        if keys.just_pressed(KeyCode::Digit2) {
            sky.layer = 1;
        }
        if keys.just_pressed(KeyCode::BracketRight) {
            sky.color_i = (sky.color_i + 1) % PALETTE.len();
        }
        if keys.just_pressed(KeyCode::BracketLeft) {
            sky.color_i = (sky.color_i + PALETTE.len() - 1) % PALETTE.len();
        }
        if keys.just_pressed(KeyCode::KeyT) {
            sky.preset = (sky.preset + 1) % PRESETS.len();
            let (name, az, el) = PRESETS[sky.preset];
            sky.sun_az = az;
            sky.sun_el = el;
            sun_changed = true;
            tool.msg = format!("time of day: {name}");
        }
        if keys.just_pressed(KeyCode::KeyD) && keys.pressed(KeyCode::ShiftLeft) {
            sky.drift = if sky.drift > 0.0 { 0.0 } else { 0.0004 };
            sun_changed = true;
        }
        let ax = keys.pressed(KeyCode::ArrowRight) as i32 as f32 - keys.pressed(KeyCode::ArrowLeft) as i32 as f32;
        let ay = keys.pressed(KeyCode::ArrowUp) as i32 as f32 - keys.pressed(KeyCode::ArrowDown) as i32 as f32;
        if ax != 0.0 || ay != 0.0 {
            sky.sun_az += ax * dt * 0.6;
            sky.sun_el = (sky.sun_el + ay * dt * 0.35).clamp(-0.15, 1.5);
            sun_changed = true;
        }
        if cur.grab_mode != CursorGrabMode::None {
            let dir = ct.forward().as_vec3();
            let t = time.elapsed_secs();
            if mouse.pressed(MouseButton::Left) {
                sky.paint(dir, false, dt, t);
            } else if mouse.pressed(MouseButton::Right) {
                sky.paint(dir, true, dt, t);
            }
        }
    }
    if sun_changed || sky.is_added() {
        let sd = sky.sun_dir();
        let el = sky.sun_el;
        let day = crate::noise::smoothstep(-0.04, 0.12, el);
        if let Ok((_, mut s, mut l)) = sun.single_mut() {
            *s = Transform::default().looking_to(-sd, Vec3::Y);
            l.illuminance = bevy::light::light_consts::lux::RAW_SUNLIGHT * day;
        }
        if let Ok((mut mt, mut ml)) = moon.single_mut() {
            let (sa, ca) = (sky.sun_az + std::f32::consts::PI).sin_cos();
            let md = Vec3::new(ca * 0.8, 0.6, sa * 0.8).normalize();
            *mt = Transform::default().looking_to(-md, Vec3::Y);
            ml.illuminance = 9000.0 * crate::noise::smoothstep(0.08, -0.12, el);
        }
        if let Some(mut m) = mats.get_mut(&sky.mat) {
            m.sun = sd.extend(sky.drift);
            m.params.x = 0.12 + 0.88 * crate::noise::smoothstep(-0.12, 0.2, el);
        }
    }
    if sky.dirty {
        sky.dirty = false;
        let (ch, th) = (sky.clouds_img.clone(), sky.tint_img.clone());
        if let Some(mut img) = images.get_mut(&ch) {
            img.data = Some(sky.clouds.clone());
        }
        if let Some(mut img) = images.get_mut(&th) {
            img.data = Some(sky.tint.clone());
        }
        // touch the material so it rebinds the updated textures
        let _ = mats.get_mut(&sky.mat);
    }
}

/// Cool ambient fill that rises as the sun sets (the sky gives almost none at night).
/// Daytime fill brightness (see `Fill`). Measured on the E_2 level at 13:00 light: 2 000 left shadows at rgb 0 0 2,
/// 10 400 gave 10 % of the lit side's value, 20 800 gave 20 %; this gives about 27 %. `WP_DAY_AMBIENT=<n>`
/// overrides it for A/B shots.
const DAY_AMBIENT: f32 = 24000.0;

/// The daytime fill: the light that reaches what the sun does not. STYLE.md asks for a generous ambient fill
/// and coloured soft shadows: a shadowed surface keeps about a third of the lit side's value, cooler in hue (it
/// was rgb 0 0 0). A world overrides it by inserting this resource (RPC sky.fill {brightness, color}); with
/// none, `WP_DAY_AMBIENT=<n>` or DAY_AMBIENT is the brightness.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub brightness: f32,
    /// sRGB
    pub color: [f32; 3],
}

impl Default for Fill {
    fn default() -> Self {
        Fill { brightness: std::env::var("WP_DAY_AMBIENT").ok().and_then(|s| s.parse().ok()).unwrap_or(DAY_AMBIENT), color: [0.82, 0.88, 1.0] }
    }
}

pub fn night_ambient(sky: Option<Res<SkyPaint>>, fill: Option<Res<Fill>>, mut amb: ResMut<GlobalAmbientLight>, mut own: Local<Option<Fill>>, mut last: Local<Option<Fill>>) {
    let Some(sky) = sky else { return };
    let f = fill.map(|f| *f).unwrap_or_else(|| *own.get_or_insert_with(Fill::default));
    let night = crate::noise::smoothstep(0.15, -0.1, sky.sun_el);
    // the sky's own colour by day, cool moonlight by night
    let moon = [0.55f32, 0.62, 0.85];
    let want = Fill { brightness: f.brightness * (1.0 - night) + 7000.0 * night, color: [0, 1, 2].map(|i| f.color[i] + (moon[i] - f.color[i]) * night) };
    // (set again when the fill or the hour changed, or when something else moved the light)
    if *last != Some(want) || (amb.brightness - want.brightness).abs() > 1.0 {
        amb.brightness = want.brightness;
        amb.color = Color::srgb(want.color[0], want.color[1], want.color[2]);
        *last = Some(want);
    }
}

/// RPC sky.fill {brightness?, color?}: sets a world's own daytime fill; answers with the fill and with the
/// ambient light as it stands now.
pub fn call(world: &mut bevy::ecs::world::World, method: &str, p: &serde_json::Value) -> Result<serde_json::Value, String> {
    if method != "sky.fill" {
        return Err(format!("unknown method {method}"));
    }
    let mut f = world.get_resource::<Fill>().copied().unwrap_or_default();
    if let Some(b) = p.get("brightness").and_then(|v| v.as_f64()) {
        f.brightness = (b as f32).clamp(0.0, 200_000.0);
    }
    if let Some(c) = p.get("color").and_then(|v| v.as_array()).filter(|a| a.len() == 3) {
        for i in 0..3 {
            f.color[i] = c[i].as_f64().unwrap_or(1.0) as f32;
        }
    }
    if p.get("brightness").is_some() || p.get("color").is_some() {
        world.insert_resource(f);
    }
    let amb = world.resource::<GlobalAmbientLight>();
    let c = amb.color.to_srgba();
    Ok(serde_json::json!({"fill": {"brightness": f.brightness, "color": f.color}, "ambient": {"brightness": amb.brightness, "color": [c.red, c.green, c.blue]}}))
}
