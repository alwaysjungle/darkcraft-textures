//! Atmosphere zones: placeable local fog (valley mist, crypt haze, swamp fog, ash cloud).
//!
//! A zone is a Bevy `FogVolume` (a unit cube scaled by its Transform) raymarched by the
//! volumetric fog pass. The look lives in one procedural 3D density texture per preset: tiling
//! fbm noise with a little domain warp, dense at the floor of the box, thinning to nothing at the
//! top with a rolling surface, and fading out toward the sides, so a zone never reads as a box.
//! Wind: the noise scrolls through that fixed falloff window. The sub-texel part of the scroll
//! rides on `density_texture_offset`; at each whole texel the texture is re-baked shifted.
//!
//! The camera carries `VolumetricFog` and the sun a `VolumetricLight` whenever any fog volume
//! exists (zones or the Sky Studio light-shaft volume); point lights inside a zone get
//! `VolumetricLight` so torches and braziers glow in the haze.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{FogVolume, VolumetricFog, VolumetricLight};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::noise::{hash, smoothstep};
use crate::state::{CamRig, Wheel};

/// Density texture size: x and z tile (wind scroll), y runs from the floor to the top of the box.
const TW: usize = 64;
const TH: usize = 32;
const TD: usize = 64;
/// How far a placed zone's floor sinks below the aimed surface (m), so its densest layer sits on the ground.
pub const SINK: f32 = 1.0;
/// Raymarch steps per fog volume (Bevy default 64).
const STEPS: u32 = 40;
/// Daytime sky-ambient strength on fog (post-exposure units, like Bevy's VolumetricFog ambient).
const AMB_DAY: f32 = 0.9;

pub struct Preset {
    pub name: &'static str,
    pub short: &'static str,
    /// default size (m): footprint x, height y, footprint z
    pub size: Vec3,
    /// sRGB tint of the scattered light
    pub color: [f32; 3],
    pub density: f32,
    pub absorption: f32,
    pub scattering: f32,
    /// Henyey-Greenstein g: above 0 the fog glows toward the sun / torches
    pub asym: f32,
    pub light: f32,
    /// share of the sky ambient this fog receives (1 = open sky, low = underground)
    pub ambient: f32,
    /// evenly filled share of the fog (the rest is wisps)
    pub fill: f32,
    /// noise level where wisps start (higher = patchier)
    pub cover: f32,
    /// vertical falloff (higher = hugs the ground)
    pub hug: f32,
    /// how far the fog top rolls with the noise (share of the box height)
    pub roll: f32,
    /// wind in texels per second (x, z)
    pub wind: Vec2,
}

pub const PRESETS: [Preset; 5] = [
    Preset {
        name: "Valley Mist",
        short: "Mist",
        size: Vec3::new(64.0, 9.0, 64.0),
        color: [0.80, 0.85, 0.92],
        density: 0.60,
        absorption: 0.02,
        scattering: 0.55,
        asym: 0.30,
        light: 6.0,
        ambient: 1.0,
        fill: 0.10,
        cover: 0.36,
        hug: 2.6,
        roll: 0.45,
        wind: Vec2::new(0.30, 0.12),
    },
    Preset {
        name: "Crypt Haze",
        short: "Haze",
        size: Vec3::new(10.0, 6.0, 24.0),
        color: [0.86, 0.78, 0.68],
        density: 0.50,
        absorption: 0.05,
        scattering: 0.60,
        asym: 0.20,
        light: 4.0,
        ambient: 0.25,
        fill: 0.40,
        cover: 0.30,
        hug: 1.2,
        roll: 0.30,
        wind: Vec2::new(0.06, 0.10),
    },
    Preset {
        name: "Swamp Fog",
        short: "Swamp",
        size: Vec3::new(44.0, 5.0, 44.0),
        color: [0.66, 0.70, 0.62],
        density: 0.38,
        absorption: 0.08,
        scattering: 0.50,
        asym: 0.30,
        light: 5.0,
        ambient: 0.8,
        fill: 0.20,
        cover: 0.34,
        hug: 3.4,
        roll: 0.50,
        wind: Vec2::new(0.12, 0.20),
    },
    Preset {
        name: "Ash Cloud",
        short: "Ash",
        size: Vec3::new(32.0, 18.0, 32.0),
        color: [0.36, 0.31, 0.27],
        density: 0.50,
        absorption: 0.50,
        scattering: 0.30,
        asym: 0.15,
        light: 2.0,
        ambient: 0.6,
        fill: 0.15,
        cover: 0.40,
        hug: 0.9,
        roll: 0.35,
        wind: Vec2::new(0.80, 0.35),
    },
    Preset {
        name: "Fog Gate",
        short: "FogGate",
        size: Vec3::new(2.4, 5.4, 0.6),
        color: [0.93, 0.95, 0.99],
        density: 2.0,
        absorption: 0.01,
        scattering: 1.0,
        asym: 0.15,
        light: 3.0,
        ambient: 1.7,
        fill: 0.55,
        cover: 0.42,
        hug: 0.0,
        roll: 0.22,
        wind: Vec2::new(0.0, 0.3),
    },
];

/// A placed atmosphere zone (the entity also carries its `FogVolume` and Transform).
#[derive(Component, Clone, Copy)]
pub struct FogZone {
    pub preset: u8,
    pub center: Vec3,
    pub size: Vec3,
    pub yaw: f32,
}

impl FogZone {
    /// Is `p` inside the zone box grown by `margin` metres?
    pub fn contains(&self, p: Vec3, margin: f32) -> bool {
        let l = Quat::from_rotation_y(-self.yaw) * (p - self.center);
        let h = self.size * 0.5 + Vec3::splat(margin);
        l.x.abs() <= h.x && l.y.abs() <= h.y && l.z.abs() <= h.z
    }
}

#[derive(Resource)]
pub struct FogAssets {
    pub tex: Vec<Handle<Image>>,
    /// per preset: shaped noise (TW x TH x TD, tiles in x and z) that the wind scrolls
    shaped: Vec<Vec<u8>>,
    /// horizontal soft-edge window (TW x TD), fixed to the box
    window: Vec<f32>,
    /// whole-texel wind shift each texture is baked at
    shift: Vec<IVec2>,
    /// sub-texel remainder, applied as density_texture_offset
    frac: Vec<Vec2>,
}

/// Current placement size per preset (wheel = footprint, Ctrl+wheel = height).
#[derive(Resource)]
pub struct FogBrush {
    pub size: Vec<Vec3>,
}

/// Everything the builder needs to place / remove / save zones.
#[derive(bevy::ecs::system::SystemParam)]
pub struct FogCtx<'w, 's> {
    pub zones: Query<'w, 's, (Entity, &'static FogZone)>,
    pub fa: Res<'w, FogAssets>,
    pub brush: ResMut<'w, FogBrush>,
    pub wheel: Res<'w, Wheel>,
}

/// Zones placed by the shots demo: (preset, floor point, size, yaw).
#[derive(Resource, Default)]
pub struct DemoFogs(pub Vec<(u8, Vec3, Vec3, f32)>);

pub struct FogPlugin;

impl Plugin for FogPlugin {
    fn build(&self, app: &mut App) {
        // Bevy's volumetric fog pass, our shader: same bind groups and uniform, but density-weighted
        // sky ambient (no hard box), self-shadow marched through the density texture, and sun past
        // the shadow cascades. Generated by tools/make_fog_shader.py; overwrites the embedded asset
        // that VolumetricFogPlugin registered (FogPlugin is added after DefaultPlugins).
        app.world_mut().resource_mut::<bevy::asset::io::embedded::EmbeddedAssetRegistry>().insert_asset(
            std::path::PathBuf::new(),
            std::path::Path::new("bevy_pbr/volumetric_fog/volumetric_fog.wesl"),
            include_bytes!("shaders/fog_volumetric.wesl").as_slice(),
        );
        app.add_systems(Startup, setup_fog)
            .add_systems(PostStartup, place_demo_fogs)
            .add_systems(Update, (wind, sync).chain());
    }
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Gradient noise, periodic in x and z with period `per` lattice cells.
fn pnoise(x: f32, y: f32, z: f32, per: i32, seed: u32) -> f32 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (fx, fy, fz) = (x - xi, y - yi, z - zi);
    let (x0, y0, z0) = (xi as i32, yi as i32, zi as i32);
    let g = |dx: i32, dy: i32, dz: i32| -> f32 {
        let h = hash((x0 + dx).rem_euclid(per), y0 + dy, (z0 + dz).rem_euclid(per), seed);
        let (px, py, pz) = (fx - dx as f32, fy - dy as f32, fz - dz as f32);
        match h % 12 {
            0 => px + py,
            1 => -px + py,
            2 => px - py,
            3 => -px - py,
            4 => px + pz,
            5 => -px + pz,
            6 => px - pz,
            7 => -px - pz,
            8 => py + pz,
            9 => -py + pz,
            10 => py - pz,
            _ => -py - pz,
        }
    };
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let (u, v, w) = (fade(fx), fade(fy), fade(fz));
    let x00 = l(g(0, 0, 0), g(1, 0, 0), u);
    let x10 = l(g(0, 1, 0), g(1, 1, 0), u);
    let x01 = l(g(0, 0, 1), g(1, 0, 1), u);
    let x11 = l(g(0, 1, 1), g(1, 1, 1), u);
    l(l(x00, x10, v), l(x01, x11, v), w)
}

fn fbm(x: f32, y: f32, z: f32, per: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0f32, 0.0);
    for o in 0..octaves {
        sum += amp * pnoise(x * freq, y * freq, z * freq, per * freq as i32, seed.wrapping_add(o * 7919));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

#[inline]
fn idx(x: usize, y: usize, z: usize) -> usize {
    (z * TH + y) * TW + x
}

/// Writes the texture: shaped noise shifted by the wind, times the fixed soft-edge window.
fn bake(out: &mut [u8], shaped: &[u8], window: &[f32], s: IVec2) {
    for z in 0..TD {
        let zs = (z + s.y as usize) & (TD - 1);
        for y in 0..TH {
            let (ro, ri) = (idx(0, y, z), idx(0, y, zs));
            let wrow = &window[z * TW..(z + 1) * TW];
            for x in 0..TW {
                let xs = (x + s.x as usize) & (TW - 1);
                out[ro + x] = (shaped[ri + xs] as f32 * wrow[x]) as u8;
            }
        }
    }
}

pub fn setup_fog(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let t0 = std::time::Instant::now();
    // base noise: 4 cells across x / z (period 4 so it tiles), 4 cells floor to top
    let (cell, celly, per) = (16.0f32, 8.0f32, (TW / 16) as i32);
    let mut base = vec![0.0f32; TW * TH * TD];
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for z in 0..TD {
        for y in 0..TH {
            for x in 0..TW {
                let (px, py, pz) = (x as f32 / cell, y as f32 / celly, z as f32 / cell);
                let wx = pnoise(px, py * 0.5, pz, per, 101);
                let wy = pnoise(px + 1.7, py * 0.5, pz + 9.2, per, 202);
                let wz = pnoise(px + 5.2, py * 0.5, pz + 1.3, per, 303);
                let n = fbm(px + 0.8 * wx, py + 0.35 * wy, pz + 0.8 * wz, per, 4, 7);
                lo = lo.min(n);
                hi = hi.max(n);
                base[idx(x, y, z)] = n;
            }
        }
    }
    let span = (hi - lo).max(1e-4);
    // soft-edge window: rounded-square footprint, full in the middle, zero for the outer texels
    let mut window = vec![0.0f32; TW * TD];
    for z in 0..TD {
        for x in 0..TW {
            let u = ((x as f32 + 0.5) / TW as f32 * 2.0 - 1.0).abs();
            let w = ((z as f32 + 0.5) / TD as f32 * 2.0 - 1.0).abs();
            let r = (u.powi(3) + w.powi(3)).powf(1.0 / 3.0);
            window[z * TW + x] = 1.0 - smoothstep(0.40, 0.90, r);
        }
    }
    let mut tex = Vec::new();
    let mut shaped_all = Vec::new();
    for p in &PRESETS {
        let mut shaped = vec![0u8; TW * TH * TD];
        for z in 0..TD {
            for y in 0..TH {
                let yv = (y as f32 + 0.5) / TH as f32;
                for x in 0..TW {
                    let i = idx(x, y, z);
                    let n = (base[i] - lo) / span;
                    // rolling top: the noise lifts / drops the height the fog thins out at
                    let h = (yv + (n - 0.5) * p.roll).max(0.0);
                    let vert = (-p.hug * h).exp() * (1.0 - smoothstep(0.45, 0.95, h)) * smoothstep(0.0, 0.07, yv);
                    let wisp = smoothstep(p.cover, p.cover + 0.32, n);
                    let d = vert * (p.fill + (1.0 - p.fill) * wisp);
                    shaped[i] = (d.clamp(0.0, 1.0) * 255.0) as u8;
                }
            }
        }
        let mut data = vec![0u8; TW * TH * TD];
        bake(&mut data, &shaped, &window, IVec2::ZERO);
        let (sum, max) = data.iter().fold((0u64, 0u8), |(s, m), &v| (s + v as u64, m.max(v)));
        info!("fog: {} texture mean {:.1} max {}", p.name, sum as f32 / data.len() as f32, max);
        let mut img = Image::new(
            Extent3d { width: TW as u32, height: TH as u32, depth_or_array_layers: TD as u32 },
            TextureDimension::D3,
            data,
            TextureFormat::R8Unorm,
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
        );
        img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::ClampToEdge,
            address_mode_w: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        tex.push(images.add(img));
        shaped_all.push(shaped);
    }
    let n = PRESETS.len();
    commands.insert_resource(FogAssets { tex, shaped: shaped_all, window, shift: vec![IVec2::ZERO; n], frac: vec![Vec2::ZERO; n] });
    commands.insert_resource(FogBrush { size: PRESETS.iter().map(|p| p.size).collect() });
    info!("fog: {} density textures {}x{}x{} in {:.0} ms", n, TW, TH, TD, t0.elapsed().as_secs_f32() * 1000.0);
}

/// Spawns an atmosphere zone centred at `center`.
/// A fog volume with a preset's look, without the zone bookkeeping (pieces that own their
/// fog, like the architecture kit's fog gate, spawn it as a child).
pub fn volume(tex: &[Handle<Image>], preset: u8, center: Vec3, size: Vec3, yaw: f32) -> impl Bundle {
    let k = preset as usize % PRESETS.len();
    let p = &PRESETS[k];
    (
        FogVolume {
            fog_color: Color::srgb(p.color[0], p.color[1], p.color[2]),
            density_factor: p.density,
            density_texture: Some(tex[k].clone()),
            density_texture_offset: Vec3::ZERO,
            absorption: p.absorption,
            scattering: p.scattering,
            scattering_asymmetry: p.asym,
            light_tint: Color::linear_rgb(p.ambient, p.ambient, p.ambient),
            light_intensity: p.light,
        },
        Transform::from_translation(center).with_rotation(Quat::from_rotation_y(yaw)).with_scale(size),
    )
}

pub fn gate_preset() -> u8 {
    preset_of("Fog Gate") as u8
}

pub fn spawn(commands: &mut Commands, fa: &FogAssets, preset: u8, center: Vec3, size: Vec3, yaw: f32) -> Entity {
    let k = preset as usize % PRESETS.len();
    let p = &PRESETS[k];
    // BISECT probe: WP_FOG_PROBE=black -> textureless pure absorber (should draw opaque black boxes)
    let probe = std::env::var("WP_FOG_PROBE").unwrap_or_default();
    commands
        .spawn((
            if probe == "black" || probe == "tex" {
                let density_texture = if probe == "tex" { Some(fa.tex[k].clone()) } else { None };
                FogVolume { density_factor: 1.0, density_texture, absorption: 2.0, scattering: 0.0, ..default() }
            } else { FogVolume {
                fog_color: Color::srgb(p.color[0], p.color[1], p.color[2]),
                density_factor: p.density,
                density_texture: Some(fa.tex[k].clone()),
                density_texture_offset: Vec3::ZERO,
                absorption: p.absorption,
                scattering: p.scattering,
                scattering_asymmetry: p.asym,
                // our fog shader (shaders/fog_volumetric.wesl) reads light_tint as the sky-ambient scale
                light_tint: Color::linear_rgb(p.ambient, p.ambient, p.ambient),
                light_intensity: p.light,
            } },
            Transform::from_translation(center).with_rotation(Quat::from_rotation_y(yaw)).with_scale(size),
            FogZone { preset: k as u8, center, size, yaw },
            Name::new(p.name),
        ))
        .id()
}

fn place_demo_fogs(demo: Option<Res<DemoFogs>>, fa: Res<FogAssets>, mut commands: Commands) {
    let Some(demo) = demo else { return };
    for &(k, floor, size, yaw) in &demo.0 {
        spawn(&mut commands, &fa, k, floor + Vec3::Y * (size.y * 0.5 - SINK), size, yaw);
    }
    info!("demo fog zones: {}", demo.0.len());
}

fn preset_of(name: &str) -> usize {
    PRESETS.iter().position(|p| p.name == name).unwrap_or(0)
}

/// Builder tool for an ATMOSPHERE entry aimed at `floor`: gizmo preview, wheel = footprint,
/// Ctrl+wheel = height, R turns 90 deg, LMB places, RMB removes the zone under the aim.
/// Returns a status message when something changed.
#[allow(clippy::too_many_arguments)]
pub fn aim(
    ctx: &mut FogCtx,
    commands: &mut Commands,
    gizmos: &mut Gizmos,
    name: &str,
    floor: Vec3,
    rot: u8,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
) -> Option<String> {
    let k = preset_of(name);
    let pname = PRESETS[k].name;
    let mut msg = None;
    let steps = ctx.wheel.steps;
    if steps != 0 && !keys.pressed(KeyCode::ShiftLeft) && !keys.pressed(KeyCode::KeyQ) {
        let f = 1.12f32.powi(steps);
        let s = &mut ctx.brush.size[k];
        if keys.pressed(KeyCode::ControlLeft) {
            s.y = (s.y * f).clamp(2.0, 80.0);
        } else {
            s.x = (s.x * f).clamp(3.0, 320.0);
            s.z = (s.z * f).clamp(3.0, 320.0);
        }
        msg = Some(format!("{pname}: {:.0} x {:.0} m, {:.0} m high (wheel size, Ctrl+wheel height)", s.x, s.z, s.y));
    }
    let size = ctx.brush.size[k];
    let yaw = rot as f32 * std::f32::consts::FRAC_PI_2;
    let q = Quat::from_rotation_y(yaw);
    let center = floor + Vec3::Y * (size.y * 0.5 - SINK);
    gizmos.cube(Transform::from_translation(center).with_rotation(q).with_scale(size), Color::srgba(0.75, 0.86, 1.0, 0.8));
    // the dense floor layer
    let core = size * Vec3::new(0.5, 0.3, 0.5);
    let core_c = center - Vec3::Y * (size.y - core.y) * 0.5;
    gizmos.cube(Transform::from_translation(core_c).with_rotation(q).with_scale(core), Color::srgba(0.75, 0.86, 1.0, 0.35));
    if mouse.just_pressed(MouseButton::Left) {
        spawn(commands, &ctx.fa, k as u8, center, size, yaw);
        msg = Some(format!("{pname} placed ({:.0} x {:.0} x {:.0} m) - RMB removes a zone", size.x, size.z, size.y));
    }
    if mouse.just_pressed(MouseButton::Right) {
        let hit = ctx
            .zones
            .iter()
            .filter(|(_, z)| z.contains(floor, 3.0))
            .min_by(|a, b| a.1.center.distance(floor).total_cmp(&b.1.center.distance(floor)));
        msg = Some(match hit {
            Some((e, z)) => {
                commands.entity(e).despawn();
                format!("{} removed", PRESETS[z.preset as usize % PRESETS.len()].name)
            }
            None => "no fog zone here".into(),
        });
    }
    msg
}

/// fogs.txt: one zone per line, "preset cx cy cz sx sy sz yaw".
pub fn save_txt(ctx: &FogCtx) -> String {
    let mut s = String::new();
    for (_, z) in &ctx.zones {
        s.push_str(&format!("{} {} {} {} {} {} {} {}\n", z.preset, z.center.x, z.center.y, z.center.z, z.size.x, z.size.y, z.size.z, z.yaw));
    }
    s
}

/// Replaces all zones with the ones in a fogs.txt; returns ", N fog zones" for the status line.
pub fn load_txt(commands: &mut Commands, ctx: &FogCtx, txt: &str) -> String {
    for (e, _) in &ctx.zones {
        commands.entity(e).despawn();
    }
    let mut n = 0;
    for line in txt.lines() {
        let v: Vec<f32> = line.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if v.len() == 8 {
            spawn(commands, &ctx.fa, v[0] as u8, Vec3::new(v[1], v[2], v[3]), Vec3::new(v[4], v[5], v[6]), v[7]);
            n += 1;
        }
    }
    format!(", {n} fog zones")
}

/// Wind: scrolls each used preset's noise through its fixed soft-edge window.
fn wind(time: Res<Time>, mut fa: ResMut<FogAssets>, mut images: ResMut<Assets<Image>>, mut zones: Query<(&FogZone, &mut FogVolume)>) {
    if zones.is_empty() {
        return;
    }
    let t = time.elapsed_secs();
    let mut used = [false; PRESETS.len()];
    for (z, _) in &zones {
        used[z.preset as usize % PRESETS.len()] = true;
    }
    let fa = &mut *fa;
    for (k, p) in PRESETS.iter().enumerate() {
        if !used[k] {
            continue;
        }
        let d = p.wind * t;
        let d = Vec2::new(d.x.rem_euclid(TW as f32), d.y.rem_euclid(TD as f32));
        let s = IVec2::new(d.x as i32 & (TW as i32 - 1), d.y as i32 & (TD as i32 - 1));
        fa.frac[k] = d - d.floor();
        if s != fa.shift[k] {
            if let Some(mut img) = images.get_mut(&fa.tex[k]) {
                if let Some(data) = img.data.as_mut() {
                    bake(data, &fa.shaped[k], &fa.window, s);
                    fa.shift[k] = s;
                }
            }
        }
    }
    for (z, mut v) in &mut zones {
        let f = fa.frac[z.preset as usize % PRESETS.len()];
        v.density_texture_offset = Vec3::new(f.x / TW as f32, 0.0, f.y / TD as f32);
    }
}

/// Keeps the volumetric pass alive while any fog volume exists (camera `VolumetricFog`, sun
/// `VolumetricLight`; Bevy drops the pass when no light is volumetric) and lets point lights
/// inside a zone scatter into it.
#[allow(clippy::type_complexity)]
fn sync(
    mut commands: Commands,
    time: Res<Time>,
    mut next: Local<f32>,
    zones: Query<&FogZone>,
    follow: Query<(), With<crate::sky::VolumeFollow>>,
    mut cams: Query<(Entity, Option<&mut VolumetricFog>), With<CamRig>>,
    sky: Option<Res<crate::sky::SkyPaint>>,
    suns: Query<(Entity, Has<VolumetricLight>), (With<DirectionalLight>, Without<crate::sky::Moon>)>,
    lamps: Query<(Entity, &GlobalTransform, Has<VolumetricLight>), With<PointLight>>,
) {
    let any = !zones.is_empty() || !follow.is_empty();
    // sky ambient for the fog (density weighted in our shader): pale blue-grey by day, dim at night.
    // WP_FOG_DEBUG=1 makes it flat magenta, which shows the fog's shape.
    let dbg = std::env::var("WP_FOG_DEBUG").as_deref() == Ok("1");
    let day = sky.as_ref().map_or(1.0, |s| smoothstep(-0.08, 0.35, s.sun_dir().y));
    let (amb_c, amb_i) = if dbg {
        (Color::srgb(1.0, 0.0, 1.0), 3.0)
    } else {
        (Color::srgb(0.64 + 0.06 * day, 0.70 + 0.05 * day, 0.82), 0.05 + AMB_DAY * day)
    };
    for (e, vf) in &mut cams {
        match vf {
            None if any => {
                commands.entity(e).insert(VolumetricFog { ambient_color: amb_c, ambient_intensity: amb_i, step_count: STEPS, jitter: 0.5 });
                info!("fog: camera VolumetricFog on ({} zones, debug {dbg})", zones.iter().count());
            }
            Some(_) if !any => {
                commands.entity(e).remove::<VolumetricFog>();
            }
            Some(mut v) if (v.ambient_intensity - amb_i).abs() > 1e-3 => {
                v.ambient_intensity = amb_i;
                v.ambient_color = amb_c;
            }
            _ => {}
        }
    }
    // the sun scatters (one raymarch loop); the moon has no shadow cascades, and Bevy's fog
    // shader only lights samples inside a cascade, so it could not light the fog anyway
    for (e, has) in &suns {
        let want = any;
        if want && !has {
            info!("fog: VolumetricLight on directional light {e:?}");
            commands.entity(e).insert(VolumetricLight);
        } else if !want && has {
            commands.entity(e).remove::<VolumetricLight>();
        }
    }
    let now = time.elapsed_secs();
    if now < *next {
        return;
    }
    *next = now + 0.5;
    for (e, gt, has) in &lamps {
        let p = gt.translation();
        let inside = zones.iter().any(|z| z.contains(p, 1.5));
        if inside && !has {
            info!("fog: point light {e:?} at {p:.1} scatters into a zone");
            commands.entity(e).insert(VolumetricLight);
        } else if !inside && has {
            commands.entity(e).remove::<VolumetricLight>();
        }
    }
}

/// Ground point under a screen position of a shot camera (`ndc` x right / y up in -1..1;
/// Bevy's default 45 deg vertical fov at 16:9) - places demo zones where a shot will see them.
pub fn ground_under(height: impl Fn(f32, f32) -> f32, eye: Vec3, target: Vec3, ndc: Vec2, max_d: f32) -> Option<Vec3> {
    let f = (target - eye).normalize();
    let right = f.cross(Vec3::Y).normalize();
    let up = right.cross(f);
    let t = (std::f32::consts::FRAC_PI_4 * 0.5).tan();
    let dir = (f + right * (ndc.x * t * 16.0 / 9.0) + up * (ndc.y * t)).normalize();
    let mut d = 2.0;
    while d < max_d {
        let p = eye + dir * d;
        let h = height(p.x, p.z);
        if p.y <= h {
            return Some(Vec3::new(p.x, h, p.z));
        }
        d += 2.0;
    }
    None
}
