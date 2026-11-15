//! Media (round B2): a medium is a whole look as data (`assets/media/<name>.json`): texture
//! layer overrides with a tile size and a shading class each, a light rig, a grade, depth of
//! field, a sky backdrop with its haze and a water look. The default medium ("semi-real") is the
//! engine's own look and has no file: `active()` is None and nothing here registers or spawns
//! anything (K1: engine boots keep their early entity ids). Selected by `--medium <name>`, then
//! env `WP_MEDIUM`, then the game manifest's `"medium"`.
//! Craft (assets/media/craft.json): a handcrafted tabletop diorama at full scale.
use bevy::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once, RwLock};

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Layer {
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub tile: f32,
    pub class: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Light {
    pub sun_az_deg: f32,
    pub sun_el_deg: f32,
    pub sun_color: [f32; 3],
    pub sun_lux: f32,
    pub ambient: f32,
    pub ambient_color: [f32; 3],
    pub bounce_lux: f32,
    pub bounce_color: [f32; 3],
    pub shadow_filter: String,
    pub wrap: f32,
    pub sheen: f32,
    pub sheen_color: [f32; 3],
}

#[derive(Deserialize, Clone, Debug)]
pub struct Grade {
    pub tonemap: String,
    pub ev100: f32,
    pub exposure: f32,
    pub post_saturation: f32,
    pub contrast: f32,
    pub lift: f32,
    pub gamma: f32,
    pub temperature: f32,
    pub vignette: f32,
    pub bloom: f32,
    /// vertical field of view (deg) of the craft camera (the target frames at about 60)
    #[serde(default = "fov_default")]
    pub fov_deg: f32,
}

fn fov_default() -> f32 {
    60.0
}

#[derive(Deserialize, Clone, Debug)]
pub struct Dof {
    pub enabled: bool,
    pub mode: String,
    pub aperture_f_stops: f32,
    pub sensor_height: f32,
    pub max_coc: f32,
    pub focus_fallback: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Sky {
    pub backdrop: String,
    pub repeat: f32,
    pub radius: f32,
    pub below: f32,
    pub tint: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_density: f32,
    pub fog_sun_color: [f32; 4],
    /// linear gain on fog_color: the haze has to sit near the pre-exposed scene's brightness to read pale
    #[serde(default = "one")]
    pub fog_gain: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Water {
    pub shallow: [f32; 3],
    pub deep: [f32; 3],
    pub rim: [f32; 3],
    pub bubbles: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Medium {
    pub name: String,
    pub layers: HashMap<String, Layer>,
    pub albedo_gain: f32,
    pub light: Light,
    pub grade: Grade,
    pub dof: Dof,
    pub sky: Sky,
    pub water: Water,
}

/// The medium asked for at boot (--medium, WP_MEDIUM, game.json "medium"); `semi-real` when none.
fn requested() -> String {
    let a: Vec<String> = std::env::args().collect();
    a.iter()
        .position(|s| s == "--medium")
        .and_then(|i| a.get(i + 1).cloned())
        .or_else(|| std::env::var("WP_MEDIUM").ok().filter(|s| !s.is_empty()))
        .or_else(|| crate::game::manifest().and_then(|g| g.medium.clone()))
        .unwrap_or_else(|| "semi-real".into())
}

type Cur = Option<(&'static str, &'static Medium)>;
/// The live medium (switchable by `look.medium {medium}`, E2); statics, not a resource: in
/// semi-real the medium adds no resource, entity or system (K1: early ids shift the near shading).
static CUR: RwLock<Cur> = RwLock::new(None);
static BOOT: Once = Once::new();
/// Each medium file is parsed once and kept (a few KB each), so switching allocates nothing new.
static LOADED: Mutex<Vec<(&'static str, &'static Medium)>> = Mutex::new(Vec::new());

fn load(n: &str) -> Result<Cur, String> {
    if n == "semi-real" || n == "semireal" {
        return Ok(None);
    }
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!("bad medium name {n:?}"));
    }
    let mut l = LOADED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = l.iter().find(|(k, _)| *k == n) {
        return Ok(Some(*e));
    }
    let rel = format!("assets/media/{n}.json");
    let m = crate::textures::asset_path(&rel)
        .ok_or_else(|| format!("{rel}: missing"))
        .and_then(|p| std::fs::read_to_string(p).map_err(|e| format!("{rel}: {e}")))
        .and_then(|s| serde_json::from_str::<Medium>(&s).map_err(|e| format!("{rel}: {e}")))?;
    let e: (&'static str, &'static Medium) = (Box::leak(n.to_string().into_boxed_str()), Box::leak(Box::new(m)));
    l.push(e);
    Ok(Some(e))
}

fn current() -> Cur {
    BOOT.call_once(|| {
        let r = load(&requested()).unwrap_or_else(|e| {
            eprintln!("MEDIUM {e}; using semi-real");
            None
        });
        *CUR.write().unwrap_or_else(|e| e.into_inner()) = r;
    });
    *CUR.read().unwrap_or_else(|e| e.into_inner())
}

/// The medium's name (`semi-real` when none is on).
pub fn name() -> String {
    current().map_or_else(|| "semi-real".into(), |c| c.0.to_string())
}

/// The active medium, or None for the default (semi-real) look.
pub fn active() -> Option<&'static Medium> {
    current().map(|c| c.1)
}

fn is_on() -> bool {
    active().is_some()
}

/// A shading class id (the voxel shader's craft branch): felt 1, cardboard 2, paper 3, wood 4,
/// cotton 5, pompom 6, yarn 7; 0 keeps the semi-real shading.
pub fn class_id(c: &str) -> f32 {
    match c {
        "felt" => 1.0,
        "cardboard" => 2.0,
        "paper" => 3.0,
        "wood" => 4.0,
        "cotton" => 5.0,
        "pompom" => 6.0,
        "yarn" => 7.0,
        _ => 0.0,
    }
}

fn layer(l: usize) -> Option<&'static Layer> {
    active()?.layers.get(&l.to_string())
}

/// The medium's image for texture layer `l` (relative to the repo), if it overrides one.
pub fn layer_file(l: usize) -> Option<String> {
    layer(l)?.file.clone()
}

/// The albedo gain the medium's images load with (None: semi-real, per-layer normalisation).
pub fn albedo_gain() -> Option<f32> {
    Some(active()?.albedo_gain)
}

/// The voxel shader's medium uniform: 1 (craft) or 0.
pub fn shader_medium() -> f32 {
    active().is_some() as u8 as f32
}

fn dir_to_sun(l: &Light) -> Vec3 {
    let (az, el) = (l.sun_az_deg.to_radians(), l.sun_el_deg.to_radians());
    Vec3::new(el.cos() * az.cos(), el.sin(), el.cos() * az.sin()).normalize()
}

fn lin(c: [f32; 3]) -> Vec3 {
    let l = LinearRgba::from(Color::srgb(c[0], c[1], c[2]));
    Vec3::new(l.red, l.green, l.blue)
}

/// The per-layer class and tile size plus the sun, wrap and sheen for the voxel shader.
pub fn craft_uniform() -> crate::vmat::CraftU {
    let mut u = crate::vmat::CraftU::default();
    let Some(m) = active() else { return u };
    for l in 0..28 {
        if let Some(d) = layer(l) {
            u.class[l / 4][l % 4] = class_id(&d.class);
            u.tile[l / 4][l % 4] = d.tile;
        }
    }
    u.sun = dir_to_sun(&m.light).extend(m.light.wrap);
    u.sun_col = lin(m.light.sun_color).extend(m.light.sun_lux / std::f32::consts::PI);
    u.sheen = lin(m.light.sheen_color).extend(m.light.sheen);
    u
}

/// The water material's (params, shallow, deep) for the medium: params = (resin on, rim rgb in
/// yzw is not room enough, so rim goes in shallow.w's place) -- see water.wesl's resin branch.
pub fn water() -> Option<(Vec4, Vec4, Vec4)> {
    let w = &active()?.water;
    let r = lin(w.rim);
    Some((Vec4::new(1.0, r.x, r.y, r.z), lin(w.shallow).extend(w.bubbles), lin(w.deep).extend(1.0)))
}

/// Depth of field on/off (settings toggle: `look.medium {dof}` in the API, `WP_DOF=0`).
pub static DOF_ON: AtomicBool = AtomicBool::new(true);

pub fn dof_on() -> bool {
    DOF_ON.load(Ordering::Relaxed)
}

#[derive(Component)]
pub struct Backdrop;

fn dof_default(m: &Medium) {
    DOF_ON.store(!std::env::var("WP_DOF").is_ok_and(|v| v == "0") && m.dof.enabled, Ordering::Relaxed);
}

/// `drive` is in PostUpdate (boot with a medium, or the first live switch on).
static DRIVE: AtomicBool = AtomicBool::new(false);
/// The semi-real water (main.rs, from the map's biome), restored when a medium switches off.
static SR_WATER: Mutex<Option<(Vec4, Vec4, Vec4)>> = Mutex::new(None);

pub fn remember_water(params: Vec4, shallow: Vec4, deep: Vec4) {
    *SR_WATER.lock().unwrap_or_else(|e| e.into_inner()) = Some((params, shallow, deep));
}

/// The camera (and sky dome) settings a medium replaces, kept on the camera while it is on.
#[derive(Component)]
struct Stash {
    tonemap: Option<bevy::core_pipeline::tonemapping::Tonemapping>,
    exposure: Option<bevy::camera::Exposure>,
    proj: Option<Projection>,
    grading: Option<bevy::render::view::ColorGrading>,
    vignette: Option<bevy::post_process::effect_stack::Vignette>,
    bloom: Option<bevy::post_process::bloom::Bloom>,
    shadow: Option<bevy::light::ShadowFilteringMethod>,
    auto: Option<bevy::post_process::auto_exposure::AutoExposure>,
    fog: Option<DistanceFog>,
    domes: Vec<(Entity, Visibility)>,
    /// sun and moon (`drive` sets their colour, which the sky does not reset) and the ambient
    lights: Vec<(Entity, DirectionalLight, Transform)>,
    ambient: Option<GlobalAmbientLight>,
}

fn put<T: Component>(ec: &mut EntityWorldMut, v: Option<T>) {
    match v {
        Some(v) => {
            ec.insert(v);
        }
        None => {
            ec.remove::<T>();
        }
    }
}

/// Live switch (`look.medium {medium}`): the old medium's backdrop and kit despawn (their meshes,
/// materials and images drop with them) and the camera gets its stash back; the texture arrays
/// rebuild for the new look (replacing the old images in place), the voxel and water materials
/// take its uniforms (their pipeline key adds or drops the medium's shader defs); a medium that
/// comes on then runs its boot setup and kit. Returns the seconds it took.
pub fn switch(world: &mut World, want: &str) -> Result<f32, String> {
    let next = load(want)?;
    let cur = current();
    if cur.map(|c| c.0) == next.map(|c| c.0) {
        return Ok(0.0);
    }
    let t0 = std::time::Instant::now();
    if cur.is_some() {
        teardown(world);
    }
    *CUR.write().unwrap_or_else(|e| e.into_inner()) = next;
    rebuild_surfaces(world);
    if let Some((_, m)) = next {
        dof_default(m);
        if !DRIVE.swap(true, Ordering::Relaxed) {
            world.resource_mut::<Schedules>().add_systems(PostUpdate, drive.run_if(is_on).before(bevy::transform::TransformSystems::Propagate));
        }
        use bevy::ecs::system::RunSystemOnce;
        world.run_system_once(setup).map_err(|e| e.to_string())?;
        world.run_system_once(kit_spawn).map_err(|e| e.to_string())?;
    }
    info!("MEDIUM switch {} -> {} in {:.2}s", cur.map_or("semi-real", |c| c.0), next.map_or("semi-real", |c| c.0), t0.elapsed().as_secs_f32());
    Ok(t0.elapsed().as_secs_f32())
}

fn teardown(world: &mut World) {
    let mut q = world.query_filtered::<Entity, Or<(With<Backdrop>, With<KitPiece>)>>();
    let mine: Vec<Entity> = q.iter(world).collect();
    for e in mine {
        world.despawn(e);
    }
    let mut q = world.query_filtered::<Entity, With<crate::state::CamRig>>();
    let cams: Vec<Entity> = q.iter(world).collect();
    for c in cams {
        let mut ec = world.entity_mut(c);
        ec.remove::<bevy::post_process::dof::DepthOfField>();
        let Some(s) = ec.take::<Stash>() else { continue };
        put(&mut ec, s.tonemap);
        put(&mut ec, s.exposure);
        put(&mut ec, s.proj);
        put(&mut ec, s.grading);
        put(&mut ec, s.vignette);
        put(&mut ec, s.bloom);
        put(&mut ec, s.shadow);
        put(&mut ec, s.auto);
        put(&mut ec, s.fog);
        for (d, v) in s.domes {
            if let Ok(mut de) = world.get_entity_mut(d) {
                de.insert(v);
            }
        }
        for (l, dl, t) in s.lights {
            if let Ok(mut le) = world.get_entity_mut(l) {
                le.insert((dl, t));
            }
        }
        if let Some(a) = s.ambient {
            world.insert_resource(a);
        }
    }
}

/// The texture arrays and the voxel/water material uniforms for the current medium.
fn rebuild_surfaces(world: &mut World) {
    let (albedo, normal) = crate::textures::build();
    let (k, cu) = (shader_medium(), craft_uniform());
    let mut ids: Vec<(AssetId<Image>, AssetId<Image>)> = Vec::new();
    let mut vm = world.resource_mut::<Assets<crate::vmat::VoxelMaterial>>();
    let mids: Vec<_> = vm.ids().collect();
    for id in mids {
        if let Some(mut m) = vm.get_mut(id) {
            m.extension.params.z = k;
            m.extension.craft = cu;
            let p = (m.extension.albedo.id(), m.extension.normal.id());
            if !ids.contains(&p) {
                ids.push(p);
            }
        }
    }
    let mut images = world.resource_mut::<Assets<Image>>();
    let last = ids.len().saturating_sub(1);
    let (mut albedo, mut normal) = (Some(albedo), Some(normal));
    for (i, (a, n)) in ids.into_iter().enumerate() {
        // the arrays are big: moved into the last slot, copied only for extra ones (none in a normal boot)
        let (ai, ni) = if i == last { (albedo.take(), normal.take()) } else { (albedo.clone(), normal.clone()) };
        if let (Some(ai), Some(ni)) = (ai, ni) {
            let _ = images.insert(a, ai);
            let _ = images.insert(n, ni);
        }
    }
    let w = water().or_else(|| *SR_WATER.lock().unwrap_or_else(|e| e.into_inner()));
    if let Some((params, shallow, deep)) = w {
        let mut wm = world.resource_mut::<Assets<crate::vmat::WaterMaterial>>();
        let wids: Vec<_> = wm.ids().collect();
        for id in wids {
            if let Some(mut m) = wm.get_mut(id) {
                m.extension.params = params;
                m.extension.shallow = shallow;
                m.extension.deep = deep;
            }
        }
    }
}

pub struct MediumPlugin;

impl Plugin for MediumPlugin {
    fn build(&self, app: &mut App) {
        // semi-real: nothing registered (K1); a live switch adds `drive` then (`switch`)
        let Some(m) = active() else { return };
        dof_default(m);
        info!("MEDIUM {} (dof {})", m.name, dof_on());
        DRIVE.store(true, Ordering::Relaxed);
        app.add_systems(PostStartup, (setup, kit_spawn)).add_systems(PostUpdate, drive.run_if(is_on).before(bevy::transform::TransformSystems::Propagate));
    }
}

fn dof_of(d: &Dof, focus: f32) -> bevy::post_process::dof::DepthOfField {
    use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
    DepthOfField {
        mode: if d.mode == "bokeh" { DepthOfFieldMode::Bokeh } else { DepthOfFieldMode::Gaussian },
        focal_distance: focus,
        sensor_height: d.sensor_height,
        aperture_f_stops: d.aperture_f_stops,
        max_circle_of_confusion_diameter: d.max_coc,
        ..default()
    }
}

/// Camera grade, tonemapper, exposure, shadow filter and DOF; the painted backdrop replaces the
/// sky dome (the atmosphere stays for the environment light the water reflects).
fn setup(
    mut commands: Commands,
    cams: Query<
        (
            Entity,
            (Option<&bevy::core_pipeline::tonemapping::Tonemapping>, Option<&bevy::camera::Exposure>, Option<&Projection>, Option<&bevy::render::view::ColorGrading>),
            (Option<&bevy::post_process::effect_stack::Vignette>, Option<&bevy::post_process::bloom::Bloom>, Option<&bevy::light::ShadowFilteringMethod>),
            (Option<&bevy::post_process::auto_exposure::AutoExposure>, Option<&DistanceFog>, Has<Stash>),
        ),
        With<crate::state::CamRig>,
    >,
    domes: Query<(Entity, &Visibility), With<crate::sky::SkyDome>>,
    lights: Query<(Entity, &DirectionalLight, &Transform)>,
    amb: Option<Res<GlobalAmbientLight>>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    use bevy::core_pipeline::tonemapping::Tonemapping;
    use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
    let Some(m) = active() else { return };
    let g = &m.grade;
    for (e, (tm, ex, pr, gr), (vi, bl, sh), (au, fo, stashed)) in &cams {
        if !stashed {
            let st = Stash {
                tonemap: tm.cloned(),
                exposure: ex.cloned(),
                proj: pr.cloned(),
                grading: gr.cloned(),
                vignette: vi.cloned(),
                bloom: bl.cloned(),
                shadow: sh.cloned(),
                auto: au.cloned(),
                fog: fo.cloned(),
                domes: domes.iter().map(|(d, v)| (d, *v)).collect(),
                lights: lights.iter().map(|(l, dl, t)| (l, dl.clone(), *t)).collect(),
                ambient: amb.as_deref().cloned(),
            };
            commands.entity(e).insert(st);
        }
        let sec = ColorGradingSection { saturation: 1.0, contrast: g.contrast, gamma: g.gamma, lift: g.lift, ..default() };
        let mut ec = commands.entity(e);
        ec.insert((
            match g.tonemap.as_str() {
                "aces" => Tonemapping::AcesFitted,
                "agx" => Tonemapping::AgX,
                "blender" => Tonemapping::BlenderFilmic,
                _ => Tonemapping::TonyMcMapface,
            },
            bevy::camera::Exposure { ev100: g.ev100 },
            Projection::Perspective(PerspectiveProjection { fov: g.fov_deg.to_radians(), far: 20000.0, ..default() }),
            ColorGrading {
                global: ColorGradingGlobal { post_saturation: g.post_saturation, exposure: g.exposure, temperature: g.temperature, ..default() },
                shadows: ColorGradingSection { lift: g.lift * 1.5, ..sec },
                midtones: sec,
                highlights: ColorGradingSection { lift: 0.0, ..sec },
            },
            bevy::post_process::effect_stack::Vignette { intensity: g.vignette, ..default() },
            bevy::post_process::bloom::Bloom { intensity: g.bloom, ..bevy::post_process::bloom::Bloom::NATURAL },
            match m.light.shadow_filter.as_str() {
                "gaussian" => bevy::light::ShadowFilteringMethod::Gaussian,
                "hardware" => bevy::light::ShadowFilteringMethod::Hardware2x2,
                _ => bevy::light::ShadowFilteringMethod::Temporal,
            },
        ));
        ec.remove::<bevy::post_process::auto_exposure::AutoExposure>();
        if dof_on() {
            ec.insert(dof_of(&m.dof, m.dof.focus_fallback));
        }
    }
    for (d, _) in &domes {
        commands.entity(d).insert(Visibility::Hidden);
    }
    // the painted-paper sky: an open cylinder around the camera, `repeat` times around, at the
    // image's own aspect (2:1), unlit and unfogged
    use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
    let s = &m.sky;
    let img: Handle<Image> = assets
        .load_builder()
        .with_settings(|st: &mut ImageLoaderSettings| {
            st.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
        })
        .load(s.backdrop.clone());
    let h = backdrop_h(s);
    // open tube: a bottom cap would hide the ground from high views
    let mut tube = Cylinder::new(s.radius, h).mesh().resolution(96).segments(1);
    tube.caps = false;
    let mesh = meshes.add(tube);
    let mat = mats.add(StandardMaterial {
        base_color: Color::srgb(s.tint[0], s.tint[1], s.tint[2]),
        base_color_texture: Some(img),
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        double_sided: true,
        uv_transform: bevy::math::Affine2::from_scale(Vec2::new(s.repeat, 1.0)),
        ..default()
    });
    commands.spawn((
        Name::new("CraftBackdrop"),
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        Transform::from_xyz(0.0, h * 0.5 - s.below, 0.0),
        bevy::light::NotShadowCaster,
        bevy::light::NotShadowReceiver,
        Backdrop,
    ));
}

/// The backdrop's height: the image's 2:1 aspect over one repeat of the circumference.
fn backdrop_h(s: &Sky) -> f32 {
    std::f32::consts::TAU * s.radius / s.repeat * 0.5
}

type SunQ<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut DirectionalLight), (Without<crate::sky::Moon>, Without<crate::state::CamRig>, Without<crate::state::Player>, Without<Backdrop>)>;
type MoonQ<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut DirectionalLight), (With<crate::sky::Moon>, Without<crate::state::CamRig>, Without<crate::state::Player>, Without<Backdrop>)>;
type CamQ<'w, 's> = Query<'w, 's, (Entity, &'static Transform, &'static mut DistanceFog, Option<&'static mut bevy::post_process::dof::DepthOfField>), With<crate::state::CamRig>>;
type BackQ<'w, 's> = Query<'w, 's, &'static mut Transform, (With<Backdrop>, Without<crate::state::CamRig>, Without<crate::state::Player>, Without<DirectionalLight>)>;

/// Every frame: the studio rig (warm key, warm bounce from below through the moon light, cool
/// sky ambient), the haze, the backdrop following the camera, and the DOF focus on the player
/// (or `focus_fallback` m when the player is not in front of the camera).
fn drive(
    mut commands: Commands,
    mut cams: CamQ,
    players: Query<&Transform, (With<crate::state::Player>, Without<crate::state::CamRig>)>,
    mut sun: SunQ,
    mut moon: MoonQ,
    mut back: BackQ,
    mut amb: ResMut<GlobalAmbientLight>,
) {
    let Some(m) = active() else { return };
    let l = &m.light;
    let ds = dir_to_sun(l);
    if let Ok((mut t, mut dl)) = sun.single_mut() {
        *t = Transform::default().looking_to(-ds, Vec3::Y);
        dl.illuminance = l.sun_lux;
        dl.color = Color::srgb(l.sun_color[0], l.sun_color[1], l.sun_color[2]);
    }
    if let Ok((mut t, mut dl)) = moon.single_mut() {
        // bounce: up from the sunlit ground, opposite the sun's azimuth
        let b = Vec3::new(-ds.x, 0.55, -ds.z).normalize();
        *t = Transform::default().looking_to(b, Vec3::Y);
        dl.illuminance = l.bounce_lux;
        dl.color = Color::srgb(l.bounce_color[0], l.bounce_color[1], l.bounce_color[2]);
        dl.shadow_maps_enabled = false;
    }
    if (amb.brightness - l.ambient).abs() > 0.5 {
        amb.brightness = l.ambient;
        amb.color = Color::srgb(l.ambient_color[0], l.ambient_color[1], l.ambient_color[2]);
    }
    let Ok((ce, ct, mut fog, dof)) = cams.single_mut() else { return };
    // under water keeps main.rs's murky fog (density 0.25)
    if !matches!(fog.falloff, FogFalloff::Exponential { density } if density >= 0.2) {
        let s = &m.sky;
        let l = Color::srgb(s.fog_color[0], s.fog_color[1], s.fog_color[2]).to_linear();
        fog.color = Color::linear_rgb(l.red * s.fog_gain, l.green * s.fog_gain, l.blue * s.fog_gain);
        fog.directional_light_color = Color::srgba(s.fog_sun_color[0], s.fog_sun_color[1], s.fog_sun_color[2], s.fog_sun_color[3]);
        fog.falloff = FogFalloff::Exponential { density: s.fog_density };
    }
    let h = backdrop_h(&m.sky);
    for mut bt in &mut back {
        bt.translation = ct.translation + Vec3::Y * (h * 0.5 - m.sky.below);
    }
    let fwd = ct.forward().as_vec3();
    let focus = std::env::var("WP_DOF_FOCUS").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or_else(|| {
        players
            .iter()
            .map(|p| p.translation + Vec3::Y * 0.9 - ct.translation)
            .filter(|d| d.length() < 40.0 && d.normalize_or_zero().dot(fwd) > 0.5)
            .map(|d| d.dot(fwd).max(1.0))
            .next()
            .unwrap_or(m.dof.focus_fallback)
    });
    match (dof, dof_on()) {
        (Some(mut d), true) => d.focal_distance = focus,
        (Some(_), false) => {
            commands.entity(ce).remove::<bevy::post_process::dof::DepthOfField>();
        }
        (None, true) => {
            commands.entity(ce).insert(dof_of(&m.dof, focus));
        }
        (None, false) => {}
    }
}

// ---- craft kit v0: pom-pom trees (yarn trunk, 3-6 pom-pom balls) and cotton clouds hung on
// strings, placed from `<world>/craft_kit.json` (`items` at x, z; `scatter` n over an area within
// a height band and under a slope) on the terrain field ----

#[derive(Deserialize, Default)]
struct Kit {
    #[serde(default)]
    items: Vec<KitItem>,
    #[serde(default)]
    scatter: Vec<Scatter>,
}

fn one() -> f32 {
    1.0
}

fn big() -> f32 {
    1e9
}

#[derive(Deserialize, Clone)]
struct KitItem {
    kind: String,
    x: f32,
    z: f32,
    #[serde(default)]
    y: Option<f32>,
    #[serde(default = "one")]
    s: f32,
    #[serde(default)]
    seed: u32,
}

#[derive(Deserialize)]
struct Scatter {
    kind: String,
    count: u32,
    area: [f32; 4],
    #[serde(default)]
    min_h: f32,
    #[serde(default = "big")]
    max_h: f32,
    #[serde(default = "one")]
    s: f32,
    #[serde(default)]
    seed: u32,
    #[serde(default = "one")]
    max_slope: f32,
}

fn hash(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

fn unit(a: u32, b: u32) -> f32 {
    (hash(a, b) & 0xFFFF) as f32 / 65535.0
}

/// The pom-pom palette (sRGB): leaf green, olive, mustard, orange, tomato, teal green.
const POM: [[f32; 3]; 6] = [[0.30, 0.56, 0.20], [0.52, 0.58, 0.16], [0.86, 0.64, 0.14], [0.86, 0.42, 0.12], [0.78, 0.24, 0.14], [0.14, 0.44, 0.33]];

#[derive(Component)]
pub struct KitPiece;

fn kit_spawn(mut commands: Commands, wgen: Option<Res<crate::streaming::GenRes>>, assets: Res<AssetServer>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
    let a: Vec<String> = std::env::args().collect();
    let Some(world) = a.iter().position(|s| s == "--world").and_then(|i| a.get(i + 1)) else { return };
    let Some(kit) = crate::textures::asset_path(&format!("{world}/craft_kit.json"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Kit>(&s).map_err(|e| eprintln!("MEDIUM craft_kit.json: {e}")).ok())
    else {
        return;
    };
    let Some(wgen) = wgen else { return };
    let h = |x: f32, z: f32| wgen.0.height(x, z);
    let mut items = kit.items.clone();
    for (k, sc) in kit.scatter.iter().enumerate() {
        let mut n = 0;
        let seed = sc.seed.wrapping_add(k as u32 * 7919);
        for i in 0..sc.count * 12 {
            if n >= sc.count {
                break;
            }
            let x = sc.area[0] + (sc.area[2] - sc.area[0]) * unit(seed, i * 2);
            let z = sc.area[1] + (sc.area[3] - sc.area[1]) * unit(seed, i * 2 + 1);
            let y = h(x, z);
            let slope = (h(x + 1.5, z) - h(x - 1.5, z)).abs().max((h(x, z + 1.5) - h(x, z - 1.5)).abs()) / 3.0;
            // heights are over the map's water line (dry ground only)
            let wl = wgen.0.lake_level;
            if y < wl + 0.8 || y - wl < sc.min_h || y - wl > sc.max_h || slope > sc.max_slope {
                continue;
            }
            items.push(KitItem { kind: sc.kind.clone(), x, z, y: None, s: sc.s * (0.75 + 0.5 * unit(seed, i + 999)), seed: hash(seed, i) });
            n += 1;
        }
    }
    let repeat = |st: &mut ImageLoaderSettings| {
        st.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() });
    };
    let fluff: Handle<Image> = assets.load_builder().with_settings(repeat).load("textures/craft/C06.png");
    let ball = meshes.add(Sphere::new(1.0).mesh().uv(32, 18));
    let rod = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(12));
    let fuzzy = |c: [f32; 3], k: f32| StandardMaterial {
        base_color: Color::srgb(c[0], c[1], c[2]),
        base_color_texture: Some(fluff.clone()),
        uv_transform: bevy::math::Affine2::from_scale(Vec2::splat(k)),
        perceptual_roughness: 1.0,
        reflectance: 0.12,
        ..default()
    };
    let pom: Vec<Handle<StandardMaterial>> = POM.iter().map(|c| mats.add(fuzzy(*c, 3.0))).collect();
    let cotton = mats.add(fuzzy([0.98, 0.97, 0.94], 2.0));
    let trunk = mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.26, 0.14), perceptual_roughness: 1.0, reflectance: 0.1, ..default() });
    let string = mats.add(StandardMaterial { base_color: Color::srgb(0.85, 0.80, 0.70), perceptual_roughness: 1.0, ..default() });
    let mut pieces = 0;
    let mut put = |c: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
        c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t, KitPiece));
        pieces += 1;
    };
    for it in &items {
        let (s, sd) = (it.s, it.seed);
        match it.kind.as_str() {
            "pompom_tree" => {
                let base = Vec3::new(it.x, it.y.unwrap_or_else(|| h(it.x, it.z)) - 0.2, it.z);
                let th = 2.4 * s * (0.8 + 0.4 * unit(sd, 1));
                let lean = Quat::from_rotation_z((unit(sd, 2) - 0.5) * 0.18) * Quat::from_rotation_x((unit(sd, 3) - 0.5) * 0.18);
                put(&mut commands, &rod, &trunk, Transform::from_translation(base + lean * (Vec3::Y * th * 0.5)).with_rotation(lean).with_scale(Vec3::new(0.15 * s, th, 0.15 * s)));
                let top = base + lean * (Vec3::Y * th);
                let nb = 3 + hash(sd, 4) % 4;
                let hue = hash(sd, 5) as usize % POM.len();
                for b in 0..nb {
                    let r = s * (0.75 + 0.45 * unit(sd, 10 + b));
                    let ang = b as f32 / nb as f32 * std::f32::consts::TAU + unit(sd, 6) * 3.0;
                    let rr = if b == 0 { 0.0 } else { 0.85 * s };
                    let up = (unit(sd, 20 + b) - 0.3) * s + if b == 0 { 0.7 * s } else { 0.0 };
                    // mostly the tree's own colour, now and then a neighbour (mixed pom-poms)
                    let c = if unit(sd, 30 + b) < 0.7 { hue } else { (hue + 1 + hash(sd, 40 + b) as usize % 2) % POM.len() };
                    put(&mut commands, &ball, &pom[c], Transform::from_translation(top + Vec3::new(ang.cos() * rr, up, ang.sin() * rr)).with_scale(Vec3::splat(r)));
                }
            }
            "cloud" => {
                let c = Vec3::new(it.x, it.y.unwrap_or_else(|| h(it.x, it.z) + 40.0), it.z);
                for b in 0..5u32 {
                    let r = s * (2.2 + 1.6 * unit(sd, b));
                    let dy = (unit(sd, 10 + b) - 0.2) * 1.6 * s - if b == 0 || b == 4 { 0.8 * s } else { 0.0 };
                    let off = Vec3::new((b as f32 - 2.0) * 2.4 * s, dy, (unit(sd, 20 + b) - 0.5) * 2.0 * s);
                    put(&mut commands, &ball, &cotton, Transform::from_translation(c + off).with_scale(Vec3::new(r, r * 0.8, r)));
                }
                put(&mut commands, &rod, &string, Transform::from_translation(c + Vec3::Y * 52.0).with_scale(Vec3::new(0.035, 100.0, 0.035)));
            }
            _ => {}
        }
    }
    info!("MEDIUM kit: {} items, {pieces} pieces", items.len());
}
