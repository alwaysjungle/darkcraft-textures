//! World Planner: voxel world-building engine for a dark-fantasy game.

mod anim;
mod animator;
mod character;
mod game;
mod audio;
mod medium;
mod audio_loop;
mod runtime;
mod serve;
mod keeper;
mod persistence;
mod platform;
mod platformer;
mod platformer_cam;
mod craft_hero;
mod backdrop;
mod bench;
mod landforms;
mod rockkit;
mod side;
mod sprites;
mod blueprint;
mod brushes;
mod panel;
mod biomes;
mod maps;
mod site;
mod modebar;
mod prefabs;
mod kits;
mod lights;
mod markers;
mod props;
mod arch;
mod ruin_bridge;
mod levelimport;
mod ruin_area;
mod caves;
mod export;
mod fog;
mod grass;
mod mesher;
mod target_match;
mod noise;
mod overlay;
mod mason;
mod player;
mod script;
mod shots;
mod sky;
mod quality;
mod splash;
mod stamp;
mod streaming;
mod structures;
mod state;
mod textures;
mod thumbs;
mod ui;
mod vmat;
mod voxel;
mod texpaint;
mod curtain;
mod far;
mod fire;
mod snap;
mod vcb;
mod water;
mod worldgen;

use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{light_consts::lux, Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{AtmosphereSettings, DistanceFog, FogFalloff, ScreenSpaceAmbientOcclusion};
use bevy::post_process::bloom::Bloom;
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowLevel};
use player::Move;
use shots::{ShotPlan, ShotView};
use stamp::{Op, Shape};
use state::*;
use std::collections::HashSet;
use splash::Splashes;
use vmat::{VoxelExt, VoxelMaterial, WaterExt, WaterMaterial};
use bevy::camera::visibility::NoFrustumCulling;
use stamp::Kind;
use voxel::{CS, VOXEL};

const WORLD_SIZE: f32 = 1024.0; // metres, square
const WORLD_HEIGHT: f32 = 128.0;

/// This run's world size and height: the defaults above, or an imported level's (`level_base`).
static WORLD_DIMS: std::sync::OnceLock<(f32, f32)> = std::sync::OnceLock::new();
fn world_size() -> f32 {
    WORLD_DIMS.get().map_or(WORLD_SIZE, |d| d.0)
}
fn world_height() -> f32 {
    WORLD_DIMS.get().map_or(WORLD_HEIGHT, |d| d.1)
}

/// The folder levels save to and load from: `worlds`, or `--world <folder>` (an imported level).
fn level_dir() -> &'static str {
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        // a game boot opens its title map (or, relaunched with --game-start, its start map)
        if let Some(m) = game::boot_map() {
            return m;
        }
        let a: Vec<String> = std::env::args().collect();
        // a plain start (no arguments, or only --play) opens the platform (platform.rs); with
        // `--last` it comes back to the map opened last (maps.rs)
        let plain = a.iter().skip(1).all(|v| v == "--play" || v == "--last");
        a.iter()
            .position(|s| s == "--world")
            .and_then(|i| a.get(i + 1).cloned())
            .or_else(|| if plain && a.iter().any(|v| v == "--last") { maps::last_dir() } else { None })
            .or_else(|| plain.then(|| maps::PLATFORM.to_string()))
            .unwrap_or_else(|| "worlds".into())
    })
}

/// An imported level's terrain (`levelimport`): base.txt (size, height, spawn) and base.bin
/// (the surface heights) in the level folder replace the generated landscape.
struct LevelBase {
    size: f32,
    height: f32,
    h: Vec<f32>,
    spawn: Option<(Vec3, f32)>,
}

fn level_base() -> Option<LevelBase> {
    let dir = level_dir();
    let txt = std::fs::read_to_string(format!("{dir}/base.txt")).ok()?;
    let (mut size, mut height, mut spawn) = (0.0f32, 0.0f32, None);
    for line in txt.lines() {
        let v: Vec<&str> = line.split_whitespace().collect();
        match v.as_slice() {
            ["size", s] => size = s.parse().ok()?,
            ["height", s] => height = s.parse().ok()?,
            ["spawn", x, y, z, yaw] => spawn = Some((Vec3::new(x.parse().ok()?, y.parse().ok()?, z.parse().ok()?), yaw.parse().ok()?)),
            _ => {}
        }
    }
    let b = std::fs::read(format!("{dir}/base.bin")).ok()?;
    let h: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    (size > 0.0 && height > 0.0 && h.len() == worldgen::Gen::grid_n(size).pow(2)).then_some(LevelBase { size, height, h, spawn })
}

/// Set when an imported level should load its saved buildings on the first frame.
static AUTOLOAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const STREAM_RADIUS: i32 = 10; // chunks (16 m each)
const SEED: u32 = 1337;
const BUILD_REACH_M: f32 = 30.0;
const MESHES_PER_FRAME: usize = 16;
const REPEAT_DELAY: f32 = 0.35;
const REPEAT_RATE: f32 = 0.15;

#[derive(Resource)]
struct Mats {
    terrain: Handle<VoxelMaterial>,
    building: Handle<VoxelMaterial>,
    ghost: Handle<StandardMaterial>,
    grass: Handle<StandardMaterial>,
    water: Handle<WaterMaterial>,
    pawn_mesh: [Handle<Mesh>; 3],
    pawn_mat: Handle<StandardMaterial>,
}

fn main() {
    // `--anim <method> {json}`: the Animation Kit headless (no window, no engine)
    // `--animator <method> {json}`: the physics character animator headless (src/animator)
    if let Some(code) = animator::cli() {
        std::process::exit(code);
    }
    if let Some(code) = anim::cli() {
        std::process::exit(code);
    }
    let _ = bench::START.set(std::time::Instant::now());
    keeper::install_panic_hook();
    if let Some(dir) = arch::craft::rigid::proof::args_dir() {
        return arch::craft::rigid::proof::run_cli(&dir);
    }
    if level_dir() == maps::PLATFORM {
        maps::ensure_platform();
    }
    side::init(level_dir(), world_size() * 0.5);
    if let Some(dir) = thumbs::args_thumbs_dir() {
        return thumbs::run(dir);
    }
    let shot_dir = shots::args_shot_dir();
    // capture, export, script and `--serve` runs: a window that never takes focus
    let window = if shot_dir.is_some() || export::args_export_dir().is_some() || script::args_script().is_some() || serve::port().is_some() {
        // WP_WIN=1920x1080 sizes the capture window (panel layout proofs at other resolutions)
        let size = std::env::var("WP_WIN")
            .ok()
            .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))))
            .unwrap_or((1600, 900));
        Window {
            title: "World Planner (capturing)".into(),
            resolution: size.into(),
            focused: false,
            window_level: WindowLevel::AlwaysOnBottom,
            // WP_HIDDEN=1: open far off-screen and off the taskbar (background test runs still
            // render and capture, out of the user's way)
            position: if std::env::var("WP_HIDDEN").is_ok() { bevy::window::WindowPosition::At(IVec2::new(-16000, -16000)) } else { bevy::window::WindowPosition::Automatic },
            skip_taskbar: std::env::var("WP_HIDDEN").is_ok(),
            // WP_NOVSYNC=1: uncapped frame rate for perf A/B captures (arch/batch.rs viewperf)
            present_mode: if std::env::var("WP_NOVSYNC").is_ok() { bevy::window::PresentMode::AutoNoVsync } else { Window::default().present_mode },
            ..default()
        }
    } else {
        Window { title: game::manifest().map(|g| format!("{} {}", g.title, g.version).trim().to_string()).unwrap_or_else(|| "World Planner".into()), resolution: (1600u32, 900u32).into(), ..default() }
    };
    keeper::window_watch(App::new())
        .add_plugins(DefaultPlugins.set(AssetPlugin { file_path: textures::asset_root().join("assets").to_string_lossy().into_owned(), ..default() }).set(WindowPlugin { primary_window: Some(window), ..default() }).set(TaskPoolPlugin { task_pool_options: task_pools() }))
        .add_plugins((vmat::VoxelMatPlugin, sky::SkyPlugin, bevy::post_process::auto_exposure::AutoExposurePlugin, fog::FogPlugin))
        .add_plugins(bevy_egui::EguiPlugin::default())
        .add_plugins(overlay::OverlayPlugin)
        .add_plugins(export::ExportPlugin)
        .add_plugins(arch::batch::BatchPlugin)
        .add_plugins(script::ScriptPlugin)
        .add_plugins(serve::ServePlugin)
        .add_plugins(keeper::KeeperPlugin)
        .add_plugins(fire::FirePlugin)
        .add_plugins(K1Pad)
        .add_plugins(shots::CapturePlugin)
        .add_plugins((runtime::RuntimePlugin, character::CharacterPlugin, game::GamePlugin, platformer::PlatformerPlugin))
        .add_plugins(anim::AnimPlugin)
        .add_plugins(audio::AudioPlugin)
        .add_plugins(medium::MediumPlugin)
        .add_plugins(arch::craft::CraftPlugin)
        .init_resource::<persistence::WorldEpoch>()
        .init_resource::<panel::PanelState>()
        .init_resource::<arch::ArchTool>()
        .init_resource::<far::Far>()
        .init_resource::<curtain::CurtainTool>()
        .init_resource::<structures::GenTool>()
        .init_resource::<prefabs::Prefabs>()
        .init_resource::<site::SiteTool>()
        .init_resource::<maps::Maps>()
        .init_resource::<ui::Ux>()
        .init_resource::<MapView>()
        .init_resource::<Nav>()
        .add_systems(PreUpdate, nav_input.after(bevy::input::InputSystems).run_if(game::live_input))
        .add_systems(Update, levelimport::live_build.run_if(resource_exists::<levelimport::LiveBuild>))
        .add_systems(Update, arch::ghost_vis.run_if(runtime::editing))
        .add_systems(Update, debug_hide_objects)
        .add_systems(Update, (mesher::craft::track_cam, mesher::craft::refresh, mesher::craft::tex::bind))
        .add_systems(Update, mesher::craft::pieces_sync.run_if(mesher::craft::pieces_pending))
        .add_systems(bevy_egui::EguiPrimaryContextPass, panel::panel.run_if(game::engine))
        .add_systems(bevy_egui::EguiPrimaryContextPass, prefabs::naming_ui.after(panel::panel).run_if(game::engine))
        .add_systems(bevy_egui::EguiPrimaryContextPass, modebar::mode_bar.after(panel::panel).run_if(game::engine))
        .add_systems(bevy_egui::EguiPrimaryContextPass, maps::maps_ui.after(modebar::mode_bar).run_if(game::engine))
        .add_systems(bevy_egui::EguiPrimaryContextPass, side::layers_ui.after(maps::maps_ui).run_if(game::engine))
        .add_systems(bevy_egui::EguiPrimaryContextPass, sprites::sprite_ui.after(side::layers_ui).run_if(game::engine))
        .init_resource::<sprites::Sprites>()
        .add_systems(Update, sprites::sprite_place)
        .add_systems(Update, side::side_keys.run_if(runtime::editing))
        .add_systems(Last, bench::log)
        // WP_GPU_DIAG=1: GPU and CPU time per render pass in the log every 5 s (perf diagnosis)
        .add_plugins(bench::GpuDiag)
        .add_plugins(quality::QualityPlugin)
        // WP_HITCH: main-schedule marks, extract and render-set times in the HITCH lines (keeper K3)
        .add_plugins(bench::HitchProbe)
        .add_systems(Update, reface_after_edits.after(panel::number_steps))
        .add_systems(Update, (panel::number_steps, panel_requests))
        .insert_resource(Catalogue(stamp::catalogue()))
        .insert_resource(ChunkEnts::default())
        .insert_resource(History::default())
        .insert_resource(Wheel::default())
        .insert_resource(Clip::default())
        .init_resource::<ruin_bridge::RuinTool>()
        .add_systems(Update, ruin_area::poll)
        .add_systems(Update, bench::first_frame)
        .add_systems(Startup, (setup, sky::setup_sky, lights::setup_lights, markers::setup_markers, props::setup_props, place_demo_lights, place_demo_markers, place_demo_props, arch::place_demo, ui::setup_ui).chain())
        .add_systems(Update, arch::sky_refresh::refresh)
        // Mason (the level-building system): re-skins the fused solid around the viewer
        .add_systems(Update, mason::follow)
        // the Mason brush: hold L and draw on the ground, the picked piece is laid along the stroke
        .init_resource::<mason::Brush>()
        .add_systems(Update, mason::paint.run_if(runtime::editing))
        .init_resource::<mason::Pad>()
        .add_systems(Update, mason::pad_apply.run_if(runtime::editing))
        .add_systems(bevy_egui::EguiPrimaryContextPass, mason::pad_ui.after(panel::panel).run_if(game::engine))
        .add_systems(
            Update,
            (
                (
                    read_wheel.run_if(game::live_input),
                    ui::tex_palette_click.run_if(runtime::editing),
                    pointer_nav.run_if(runtime::editing),
                    grab_cursor.run_if(game::live_input),
                    sky::sky_studio.run_if(runtime::editing),
                    vcb::capture.run_if(runtime::editing),
                    tool_keys.run_if(runtime::editing),
                    move_player.run_if(game::live_input),
                    camera_follow.run_if(game::cam_follows),
                    // a game's title screen poses the camera (before shots and scripts, which win)
                    game::title_cam.run_if(game::game_boot),
                    // shots pose the camera rig here, before streaming and LOD visibility read
                    // it, so each view streams its own surroundings (not the player's)
                    shots::run_shots,
                    script::script_cam,
                    underwater,
                    markers::place_labels,
                    interact.run_if(runtime::editing),
                    level_io,
                )
                    .chain(),
                (
                    water_tick,
                    streaming::stream_chunks,
                    streaming::mesh_chunks,
                    streaming::lod_blocks,
                    streaming::lod_visibility,
                    far::update,
                    streaming::grass_visibility,
                    remesh_water,
                    splash::update,
                    lights::flicker,
                sky::night_ambient,
                    ui::update_ui,
                    ui::update_tex_palette,
                    ui::update_ux,
                    perf_log,
                    // the capture clock and readiness barrier (shots.rs), after everything it waits on
                    shots::drive,
                )
                    .chain(),
            )
                .chain(),
        )
        .run();
}

fn human_parts(meshes: &mut Assets<Mesh>) -> [Handle<Mesh>; 3] {
    [meshes.add(Capsule3d::new(0.2, 1.05)), meshes.add(Sphere::new(0.12)), meshes.add(Cuboid::new(0.46, 0.14, 0.22))]
}

fn spawn_human(commands: &mut Commands, parts: &[Handle<Mesh>; 3], mat: Handle<StandardMaterial>, root: impl Bundle) -> Entity {
    commands
        .spawn((root, Visibility::default()))
        .with_children(|c| {
            c.spawn((Mesh3d(parts[0].clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, 0.725, 0.0)));
            c.spawn((Mesh3d(parts[1].clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, 1.68, 0.0)));
            c.spawn((Mesh3d(parts[2].clone()), MeshMaterial3d(mat.clone()), Transform::from_xyz(0.0, 1.42, 0.0)));
            c.spawn((Mesh3d(parts[1].clone()), MeshMaterial3d(mat), Transform::from_xyz(0.0, 1.68, -0.11).with_scale(Vec3::splat(0.3))));
        })
        .id()
}

/// Steepest big relief near the map centre whose foot is above `min_foot`:
/// (cliff point, downhill direction).
fn find_cliff(g: &worldgen::Gen, min_foot: f32) -> (Vec3, Vec3) {
    let c = g.size * 0.5;
    let mut best = (0.0f32, Vec3::new(c, g.height(c, c), c), Vec3::Z);
    for gz in (-120..=120).step_by(3) {
        for gx in (-120..=120).step_by(3) {
            let (x, z) = (c + gx as f32, c + gz as f32);
            let gxh = (g.height(x + 1.0, z) - g.height(x - 1.0, z)) * 0.5;
            let gzh = (g.height(x, z + 1.0) - g.height(x, z - 1.0)) * 0.5;
            let s = (gxh * gxh + gzh * gzh).sqrt().min(2.5);
            let dn = -Vec3::new(gxh, 0.0, gzh).normalize_or(Vec3::Z);
            if g.height(x + dn.x * 5.0, z + dn.z * 5.0) < min_foot {
                continue;
            }
            let score = s * (1.0 - ((gx * gx + gz * gz) as f32).sqrt() / 180.0);
            if score > best.0 {
                best = (score, Vec3::new(x, g.height(x, z), z), dn);
            }
        }
    }
    (best.1, best.2)
}

fn ground_eye(g: &worldgen::Gen, p: Vec3, up: f32) -> Vec3 {
    Vec3::new(p.x, g.height(p.x, p.z) + up, p.z)
}

#[allow(clippy::too_many_arguments)]
fn k1_off(pass: &str) -> bool {
    std::env::var("WP_K1_OFF").is_ok_and(|v| v.split(',').any(|p| p == pass))
}

/// K1 probe: WP_K1_PAD=n spawns n empty entities before anything else (shifts every later id).
struct K1Pad;
impl Plugin for K1Pad {
    fn build(&self, app: &mut App) {
        let n = std::env::var("WP_K1_PAD").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        for _ in 0..n {
            app.world_mut().spawn_empty();
        }
    }
}

fn setup(
    mut commands: Commands,
    mut smats: ResMut<Assets<StandardMaterial>>,
    mut vmats: ResMut<Assets<VoxelMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut media: ResMut<Assets<ScatteringMedium>>,
    mut wmats: ResMut<Assets<WaterMaterial>>,
    cat: Res<Catalogue>,
) {
    // an imported level (a `--world` folder with base.txt / base.bin) brings its own terrain,
    // size and spawn, and loads its buildings on the first frame
    let lb = level_base();
    // a map made from a biome (maps/<name>/map.txt): its land, size and seed; its saved level
    // loads on the first frame
    let map = if lb.is_none() { maps::read(level_dir()) } else { None };
    let _ = WORLD_DIMS.set(lb.as_ref().map(|b| (b.size, b.height)).or(map.as_ref().map(|m| (m.size, m.height))).unwrap_or((WORLD_SIZE, WORLD_HEIGHT)));
    // the default start level (platform.rs): a slab and a cube, no terrain to generate
    let platform = lb.is_none() && map.as_ref().is_some_and(|m| m.biome == "platform");
    let wgen = std::sync::Arc::new(match (lb.as_ref(), map.as_ref()) {
        (Some(b), _) => worldgen::Gen::from_heights(b.size, b.height, SEED, b.h.clone()),
        // a 2D side-scroller map starts empty: only a floor at the bottom of the world
        (None, Some(m)) if side::locked() => worldgen::Gen::from_heights(m.size, m.height, m.seed, vec![1.0; worldgen::Gen::grid_n(m.size).pow(2)]),
        // the platform: a flat floor its slab covers (platform::build); no erosion, no cache
        (None, Some(m)) if platform => worldgen::Gen::from_heights(m.size, m.height, m.seed, vec![1.0; worldgen::Gen::grid_n(m.size).pow(2)]),
        (None, Some(m)) if m.biome == "kit" => landforms::new_kit(m.size, m.height, m.seed, &landforms::read(&format!("{}/landforms.txt", level_dir())), Some(&format!("{}/terrain.cache", level_dir()))),
        (None, Some(m)) => worldgen::Gen::new_land_cached(m.size, m.height, m.seed, &biomes::land_of(&m.biome), Some(&format!("{}/terrain.cache", level_dir()))),
        _ => worldgen::Gen::new(WORLD_SIZE, WORLD_HEIGHT, SEED),
    });
    if lb.is_some() || persistence::has_save(std::path::Path::new(level_dir())) {
        AUTOLOAD.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let mut mp = maps::Maps::new(map.clone().unwrap_or_else(|| maps::MapInfo { dir: level_dir().to_string(), ..maps::MapInfo::starting() }));
    // `--maps`: start with the Maps window open (shots of the biome picker)
    if std::env::args().any(|a| a == "--maps") {
        mp.toggle();
    }
    commands.insert_resource(mp);
    // `--build-level <level.json>`: watch the level go up in this world (levelimport::live_build)
    if let Some(json) = levelimport::args_build_level() {
        match levelimport::LiveBuild::load(&json) {
            Ok(b) => commands.insert_resource(b),
            Err(e) => warn!("build-level: {e}"),
        }
    }
    let mut world = voxel::World { base: Some(wgen.clone()), ..default() };
    if platform {
        platform::build(&mut world, world_size());
        platform::apply_blocks(&mut world, &level_dir());
    }
    let (albedo, normal) = textures::build();
    let (albedo, normal) = (images.add(albedo), images.add(normal));
    let base = StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, reflectance: 0.35, ..default() };
    // parallax occlusion in the voxel shader (WP_NO_POM=1 turns it off for A/B shots)
    let pom = if std::env::var("WP_NO_POM").is_ok() { 0.0 } else { 1.0 };
    let terrain = vmats.add(VoxelMaterial {
        base: base.clone(),
        extension: VoxelExt { albedo: albedo.clone(), normal: normal.clone(), params: Vec4::new(0.0, pom, medium::shader_medium(), 0.0), craft: medium::craft_uniform(), ..Default::default() },
    });
    let building = vmats.add(VoxelMaterial { base, extension: VoxelExt { albedo, normal, params: Vec4::new(1.0, pom, medium::shader_medium(), 0.0), craft: medium::craft_uniform(), ..Default::default() } });
    // architecture details render with the building material; one preview entity
    let arch_ghost = meshes.add(arch::ghost_mesh());
    commands.insert_resource(arch::ArchAssets { mat: building.clone(), ghost: arch_ghost.clone() });
    commands.spawn((Mesh3d(arch_ghost), MeshMaterial3d(building.clone()), Transform::default(), Visibility::Hidden, arch::ArchGhost, NotShadowCaster));
    // a placement that fails previews where it would go, see-through red (arch::BadGhost)
    let bad_ghost = meshes.add(arch::ghost_mesh());
    commands.insert_resource(arch::BadGhost(bad_ghost.clone()));
    commands.spawn((Mesh3d(bad_ghost), MeshMaterial3d(smats.add(StandardMaterial { base_color: Color::srgba(1.0, 0.16, 0.1, 0.45), alpha_mode: AlphaMode::Blend, unlit: true, cull_mode: None, ..default() })), Transform::default(), Visibility::Hidden, arch::BadGhostTag, NotShadowCaster));

    // spawn facing the most dramatic cliff near the map centre (foot above the lakes)
    let lake_level = wgen.lake_level;
    let (cliff, mut down) = find_cliff(&wgen, lake_level + 1.5);
    let mut stand = cliff + down * 16.0;
    // a landform with a set start (the great mountain's base area), facing the mountain
    if let Some((sx, sz)) = wgen.start {
        stand = Vec3::new(sx, 0.0, sz);
        down = Vec3::Z;
    }
    let mut spawn = ground_eye(&wgen, stand, player::HALF.y + 0.1);
    player::unstick(&world, &mut spawn);
    let look = -down;
    let mut yaw = (-look.x).atan2(-look.z);
    if let Some((p, y)) = lb.as_ref().and_then(|b| b.spawn) {
        spawn = p;
        yaw = y;
    }
    if side::locked() {
        // a 2D map: in front of the play plane, high above the floor
        spawn = Vec3::new(world_size() * 0.5, 40.0, side::play_z() + side::dist());
        yaw = 0.0;
    }
    if platform {
        (spawn, yaw) = platform::spawn(world_size(), player::HALF.y);
        if let Some(s) = platform::blocks_spawn(&level_dir()) {
            (spawn, yaw) = s;
        }
    }

    let mut shot_plan: Option<(String, Vec<ShotView>)> = None;
    let mut demo_pawn: Option<Vec3> = None;
    let mut demo_fogs = fog::DemoFogs::default();
    // the demo scene is built for the progress shots, and for `--demo` (same scene, played
    // interactively: no shot plan)
    // (WP_NO_DEMO=1 leaves it out of a script run: the perf benchmarks play a map as it is)
    let demo_dir = shots::args_shot_dir().or_else(|| std::env::args().any(|a| a == "--demo" || a == "--export" || a == "--script").then(String::new)).filter(|_| std::env::var("WP_NO_DEMO").is_err() && !platform);
    if let Some(dir) = demo_dir {
        // demo: a lined crypt corridor driven into the cliff
        let fwd_in = -Vec3::new(down.x, 0.0, down.z).normalize_or(Vec3::Z);
        let foot_xz = cliff + down * 4.0;
        let foot = Vec3::new(foot_xz.x, wgen.height(foot_xz.x, foot_xz.z), foot_xz.z);
        let r = 2.0;
        let a = foot + Vec3::Y * (r * 0.75 + 0.1);
        let b = a + fwd_in * 18.0 - Vec3::Y * 1.5;
        caves::carve(&mut world, a, b, r, caves::PathStyle::Crypt, 11, SEED);
        let c = b + fwd_in * 8.0 + Vec3::Y * 0.5;
        caves::carve(&mut world, b, c, 3.2, caves::PathStyle::Natural, 11, SEED);
        demo_pawn = Some(foot - fwd_in * 1.0);
        // demo hamlet of kits out on the open ground, each on a rubble foundation
        let side = Vec3::new(-down.z, 0.0, down.x);
        let hamlet = cliff + down * 46.0;
        let layout: [(&str, f32, f32, u8); 13] = [
            ("Castle Keep", -58.0, 4.0, 0),
            ("Round Tower", 25.0, -14.0, 0),
            ("Ruined Cathedral", -86.0, 14.0, 1),
            ("Palisade", -40.0, -14.0, 0),
            ("Palisade", -48.0, -14.0, 0),
            ("Ruined Watchtower", -14.0, 0.0, 0),
            ("Gatehouse", 2.0, -10.0, 1),
            ("Curtain Wall", 10.0, -10.0, 1),
            ("Curtain Wall", -6.0, -10.0, 1),
            ("Ruined Chapel", 16.0, 10.0, 0),
            ("Village Hut", -2.0, 15.0, 2),
            ("Village Hut", -17.0, 22.0, 3),
            ("Graveyard", 30.0, 2.0, 0),
        ];
        let mut ruin_kits: Vec<(&str, IVec3, IVec3)> = vec![];
        for (name, ax, az, krot) in layout {
            let Some(bp) = kits::kit(name) else { continue };
            let c = hamlet + side * ax + down * az;
            let cv = IVec3::new((c.x / VOXEL) as i32, (wgen.height(c.x, c.z) / VOXEL) as i32 + 1, (c.z / VOXEL) as i32);
            let ked = bp.paste_grounded(&mut world, cv, krot, false);
            if let Some((lo, hi)) = ruin_bridge::kit_bounds(&world, &ked) {
                ruin_kits.push((name, lo, hi));
            }
        }
        // ruin lane: scripted EverAfter ruin ops on the hamlet kits (breach, crumble, rubble, collapse)
        for line in ruin_bridge::demo(&mut world, &ruin_kits) {
            info!("{line}");
        }
        // demo scatter village: the flattest dry site 90-260 m from the hamlet
        let site_relief = |p: Vec3| -> Option<f32> {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for k in 0..16 {
                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                for rr in [0.0f32, 12.0, 24.0, 34.0] {
                    let q = p + Vec3::new(a.cos(), 0.0, a.sin()) * rr;
                    if q.x < 40.0 || q.z < 40.0 || q.x > world_size() - 40.0 || q.z > world_size() - 40.0 {
                        return None;
                    }
                    let h = wgen.height(q.x, q.z);
                    lo = lo.min(h);
                    hi = hi.max(h);
                }
            }
            (lo > lake_level + 2.0).then_some(hi - lo)
        };
        let mut village = hamlet + side * 60.0 + down * 90.0;
        let mut relief = f32::MAX;
        for gz in -22..=22 {
            for gx in -22..=22 {
                let p = hamlet + Vec3::new(gx as f32 * 12.0, 0.0, gz as f32 * 12.0);
                let d = Vec2::new(p.x - hamlet.x, p.z - hamlet.z).length();
                if !(90.0..=260.0).contains(&d) {
                    continue;
                }
                if let Some(r) = site_relief(p) {
                    if r < relief {
                        relief = r;
                        village = p;
                    }
                }
            }
        }
        info!("demo village at {village:?} (relief {relief:.1} m), hamlet at {hamlet:?}");
        let vc = IVec3::new((village.x / VOXEL) as i32, (wgen.height(village.x, village.z) / VOXEL) as i32 + 1, (village.z / VOXEL) as i32);
        let (village_ed, vprops) = kits::village_scatter(&mut world, vc);
        // overlay lane: moss / frost / rot / scorch / crack / flood / blood demo ops through the overlay store
        let mut ovs = overlay::Overlays::default();
        for line in ruin_bridge::demo_overlays(&mut world, &mut ovs, &ruin_kits, &village_ed, (village - side * 4.0, village + side * 22.0), (a, b)) {
            info!("{line}");
        }
        // Ruin Area demo (only with WP_AREA_DEMO set): dragged box over the hamlet + one clicked structure
        for line in ruin_area::demo(&mut world, &mut ovs, &ruin_kits, hamlet) {
            info!("{line}");
        }
        commands.insert_resource(ovs);
        let hamlet_eye = hamlet + down * 34.0 - side * 22.0;
        // demo graded road from the spawn area through the hamlet gate
        let r0 = cliff + down * 20.0 - side * 4.0;
        let r1 = hamlet + side * 2.0 - down * 16.0;
        let r2 = hamlet + side * 2.0 + down * 6.0;
        let gy = |p: Vec3| Vec3::new(p.x, wgen.height(p.x, p.z), p.z);
        caves::road(&mut world, gy(r0), gy(r1), 1.6);
        caves::road(&mut world, gy(r1), gy(r2), 1.6);
        let mut dl = DemoLights::default();
        let floor_off = Vec3::Y * (r * 0.75);
        for d in [4.0f32, 10.0, 16.0] {
            let cen = a + (b - a) * (d / 18.0);
            for s in [1.0f32, -1.0] {
                let wallp = cen + side * s * (r - 0.15) - floor_off;
                dl.0.push((lights::LightKind::Torch, wallp, -side * s));
            }
        }
        for (bx, bz) in [(2.0f32, -4.0f32), (16.0, 2.0), (-14.0, 6.0), (24.0, 4.0)] {
            let p = hamlet + side * bx + down * bz;
            dl.0.push((lights::LightKind::Brazier, Vec3::new(p.x, wgen.height(p.x, p.z), p.z), Vec3::Y));
        }
        commands.insert_resource(dl);
        let at = |p: Vec3| Vec3::new(p.x, wgen.height(p.x, p.z), p.z);
        let dm = DemoMarkers(vec![
            (0, at(hamlet + side * 2.0 - down * 13.0)),
            (1, at(hamlet + side * 8.0 + down * 2.0)),
            (1, at(hamlet - side * 10.0 + down * 8.0)),
            (1, at(hamlet + side * 22.0 - down * 2.0)),
            (2, at(hamlet - side * 14.0 - down * 2.0)),
            (4, at(hamlet + side * 16.0 + down * 10.0)),
            (5, at(r0)),
            (6, a - Vec3::Y * (r * 0.75)),
            (3, c - Vec3::Y * 2.0),
            (7, at(hamlet - side * 4.0 + down * 18.0)),
        ]);
        commands.insert_resource(dm);
        let mut dp = DemoProps::default();
        let spots: [(u8, f32, f32, f32); 14] = [
            (7, -2.0, 4.0, 0.0),
            (2, 6.0, -6.0, 0.6),
            (0, 4.0, -3.0, 0.0),
            (0, 4.8, -2.4, 1.0),
            (0, 5.5, -3.3, 2.0),
            (1, 3.0, -5.0, 0.3),
            (1, 3.2, -5.9, 1.1),
            (4, 7.5, -4.2, 0.0),
            (3, -1.0, -10.5, 0.0),
            (3, 5.0, -10.5, 0.0),
            (8, -8.0, 2.0, 1.57),
            (9, -2.0, -18.0, 0.8),
            (5, -16.0, 18.0, 0.2),
            (6, -14.0, 15.5, 0.2),
        ];
        for (k, x, z, y) in spots {
            dp.0.push((k, at(hamlet + side * x + down * z), y));
        }
        dp.0.extend(vprops);
        // the demo's dressing props are the textured architecture versions
        let mut prop_pieces: Vec<arch::Piece> = Vec::new();
        dp.0.retain(|(k, p, y)| match arch::prop_piece(*k, *p, *y) {
            Some(pc) => {
                prop_pieces.push(pc);
                false
            }
            None => true,
        });
        commands.insert_resource(dp);
        // architecture kit showcase: a chapter house and forecourt on the next flattest site
        let mut asite = village + side * 80.0;
        let mut arel = f32::MAX;
        for gz in -22..=22 {
            for gx in -22..=22 {
                let p = hamlet + Vec3::new(gx as f32 * 12.0, 0.0, gz as f32 * 12.0);
                let d = Vec2::new(p.x - hamlet.x, p.z - hamlet.z).length();
                let dv = Vec2::new(p.x - village.x, p.z - village.z).length();
                if !(90.0..=300.0).contains(&d) || dv < 80.0 {
                    continue;
                }
                if let Some(r) = site_relief(p) {
                    if r < arel {
                        arel = r;
                        asite = p;
                    }
                }
            }
        }
        let asite = Vec3::new(asite.x, wgen.height(asite.x, asite.z), asite.z);
        info!("demo chapter house at {asite:?} (relief {arel:.1} m)");
        commands.insert_resource(export::DemoSite(asite));
        let (mut apieces, aview, afront) = arch::demo::build(&mut world, asite);
        let vdress = arch::dress::dress_area(&world, Vec3::new(village.x, wgen.height(village.x, village.z), village.z), 30.0, arch::dress::Style::Village, 11);
        let hdress = arch::dress::dress_area(&world, Vec3::new(hamlet.x, wgen.height(hamlet.x, hamlet.z), hamlet.z), 100.0, arch::dress::Style::Castle, 23);
        info!("demo dressing: village {} details, hamlet {} details", vdress.len(), hdress.len());
        // a camera at the back of the dressed cathedral nave, looking up the aisle to the altar
        let nave_view = hdress.iter().find(|p| p.def == "Altar").and_then(|alt| {
            let pews: Vec<Vec3> = hdress.iter().filter(|p| p.def == "Pew" && p.pts[0].distance(alt.pts[0]) < 25.0).map(|p| p.pts[0]).collect();
            if pews.is_empty() {
                return None;
            }
            let mid = pews.iter().copied().sum::<Vec3>() / pews.len() as f32;
            let back = (mid - alt.pts[0]).normalize_or(Vec3::X);
            Some((mid + back * 3.0 + Vec3::Y * 1.9, alt.pts[0] + Vec3::Y * 1.3))
        });
        // how far a camera can back away from `from` along `d` before meeting a wall
        let free_dist = |from: Vec3, d: Vec3, max: f32| -> f32 {
            let mut t = 0.5;
            while t < max {
                let q = from + d * t;
                if world.solid(IVec3::new((q.x / VOXEL).floor() as i32, (q.y / VOXEL).floor() as i32, (q.z / VOXEL).floor() as i32)) {
                    return (t - 0.7).max(0.6);
                }
                t += 0.25;
            }
            max
        };
        // a camera inside a dressed village room, facing its fireplace
        let room_view = vdress.iter().find(|p| p.def == "Fireplace").map(|p| {
            let f = p.pts[0];
            let back = free_dist(f + Vec3::Y * 1.55, p.nrm, 4.0);
            (f + p.nrm * back + Vec3::Y * 1.55, f + Vec3::Y * 0.9)
        });
        // the keep's great hall down its banquet table, and the throne room facing its dais
        let hall_view = hdress.iter().find(|p| p.def == "Banquet Table").map(|t| {
            let along = Quat::from_rotation_y(t.yaw) * Vec3::X;
            // eye below the tops of low ruined walls so the room bounds it
            let c = t.pts[0] + Vec3::Y * 1.6;
            let back = free_dist(c, -along, 6.0);
            (c - along * back + Vec3::Y * 0.3, t.pts[0] + along * 2.5 + Vec3::Y * 0.9)
        });
        // the throne room: a dais if there is one, else the throne with the most open floor in
        // front of it (a throne by a door would put the camera behind the door)
        let throne_view = hdress
            .iter()
            .filter(|p| p.def == "Throne Dais" || p.def == "Throne")
            .map(|t| {
                let front = Quat::from_rotation_y(t.yaw) * Vec3::Z;
                let c = t.pts[0] + Vec3::Y * 1.8;
                let start = if t.def == "Throne Dais" { 2.0 } else { 0.9 };
                let free = free_dist(c + front * start, front, 9.0);
                (t.def == "Throne Dais", free, c + front * (start + free.min(7.0)), t.pts[0] + Vec3::Y * 1.4)
            })
            .filter(|v| v.1 > 2.0)
            .max_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap_or(std::cmp::Ordering::Equal))
            .map(|v| (v.2, v.3));
        {
            let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
            for p in &hdress {
                *counts.entry(p.def).or_default() += 1;
            }
            info!("hamlet dressing by kind: {counts:?}");
        }
        apieces.extend(vdress);
        apieces.extend(hdress);
        // the new scatter sets in place: a working yard round the village square, a siege line
        // before the hamlet's gatehouse
        let vg = Vec3::new(village.x, wgen.height(village.x, village.z), village.z);
        let yard = arch::scatter::scatter(&world, vg, "Scatter: Village Yard", 9.0, 41);
        let sg = hamlet + side * 2.0 - down * 19.0;
        let siege = arch::scatter::scatter(&world, Vec3::new(sg.x, wgen.height(sg.x, sg.z), sg.z), "Scatter: Siege Line", 7.0, 43);
        info!("demo scatter: village yard {}, siege line {}", yard.len(), siege.len());
        apieces.extend(yard);
        apieces.extend(siege);
        // props sit on the real voxel ground; ones that would hang off a cliff face are dropped
        prop_pieces.retain_mut(|pc| {
            let q = pc.pts[0];
            let hs: Vec<f32> = [(0.45f32, 0.0f32), (-0.45, 0.0), (0.0, 0.45), (0.0, -0.45), (0.0, 0.0)]
                .iter()
                .map(|(dx, dz)| arch::trace::ground_at(&world, q.x + dx, q.z + dz, q.y + 3.0))
                .collect();
            let (lo, hi) = hs.iter().fold((f32::MAX, f32::MIN), |(a, b), &h| (a.min(h), b.max(h)));
            if hi - lo > 0.7 {
                return false;
            }
            pc.pts[0].y = hs[4];
            true
        });
        apieces.extend(prop_pieces);
        apieces.extend(arch::demo::crypt_dressing(&world, a, b));
        // kit gallery (QA + showroom): every piece by mode, on the next flat site
        let mut gsite = asite + side * 90.0;
        let mut grel = f32::MAX;
        for gz in -24..=24 {
            for gx in -24..=24 {
                let p = hamlet + Vec3::new(gx as f32 * 12.0, 0.0, gz as f32 * 12.0);
                let d = Vec2::new(p.x - hamlet.x, p.z - hamlet.z).length();
                let dv = Vec2::new(p.x - village.x, p.z - village.z).length();
                let da = Vec2::new(p.x - asite.x, p.z - asite.z).length();
                if !(90.0..=320.0).contains(&d) || dv < 85.0 || da < 85.0 {
                    continue;
                }
                if let Some(r) = site_relief(p) {
                    if r < grel {
                        grel = r;
                        gsite = p;
                    }
                }
            }
        }
        let gsite = Vec3::new(gsite.x, wgen.height(gsite.x, gsite.z), gsite.z);
        let (gpieces, g0) = arch::demo::gallery(&mut world, gsite);
        info!("kit gallery at {gsite:?} (relief {grel:.1} m): {} pieces", gpieces.len());
        apieces.extend(gpieces);
        info!("demo architecture: {} pieces", apieces.len());
        commands.insert_resource(arch::DemoArch(apieces));
        let [adoor, ahall, atower, atop] = aview;
        if script::active() {
            // named demo positions for `--script` points (ach = the chapter house blueprint origin)
            commands.insert_resource(script::Anchors(vec![
                ("ach", adoor - Vec3::new(7.5, 0.5, 1.7)),
                ("adoor", adoor),
                ("ahall", ahall),
                ("atower", atower),
                ("atop", atop),
                ("afront", afront),
                ("asite", asite),
                ("hamlet", hamlet),
                ("village", village),
                ("side", side),
                ("down", down),
                ("g0", g0),
            ]));
        }
        let crypt_eye = foot - fwd_in * 9.0;
        let g = &wgen;
        let views = vec![
            ShotView { name: "vista".into(), eye: ground_eye(g, cliff + down * 90.0, 34.0), target: cliff + Vec3::Y * 4.0, ui: false },
            // sky (r2b BADCAM fix): from the vista's open-air eye 34 m up, looking away from the cliff
            // over the valley and 12 degrees up, so the horizon sits in the lower third
            ShotView { name: "sky".into(), eye: ground_eye(g, cliff + down * 90.0, 34.0), target: ground_eye(g, cliff + down * 90.0, 34.0) + (Vec3::new(down.x, 0.0, down.z).normalize_or(Vec3::X) * 0.978 + Vec3::Y * 0.208) * 50.0, ui: false },
            ShotView { name: "cliff".into(), eye: ground_eye(g, cliff + down * 26.0, 2.2), target: cliff + Vec3::Y * 3.0, ui: false },
            ShotView { name: "crypt".into(), eye: Vec3::new(crypt_eye.x, g.height(crypt_eye.x, crypt_eye.z).max(foot.y) + 1.7, crypt_eye.z), target: a + fwd_in * 6.0, ui: false },
            ShotView { name: "crypt_inside".into(), eye: a + fwd_in * 2.5 + Vec3::Y * 0.1, target: a + fwd_in * 12.0 - Vec3::Y * 0.9, ui: false },
            ShotView { name: "ground".into(), eye: ground_eye(g, cliff + down * 7.0, 1.6), target: ground_eye(g, cliff + down * 2.0, 0.8), ui: false },
            ShotView { name: "hamlet".into(), eye: ground_eye(g, hamlet_eye, 14.0), target: ground_eye(g, hamlet, 4.0), ui: false },
            ShotView { name: "wall_close".into(), eye: ground_eye(g, hamlet - side * 14.0 + Vec3::new(6.5, 0.0, -7.5), 1.7), target: ground_eye(g, hamlet - side * 14.0 + Vec3::new(2.0, 0.0, -3.6), 1.3), ui: false },
            ShotView { name: "castle".into(), eye: ground_eye(g, hamlet - side * 62.0 + down * 44.0, 16.0), target: ground_eye(g, hamlet - side * 70.0 + down * 6.0, 8.0), ui: false },
            ShotView { name: "village".into(), eye: ground_eye(g, village + (side * 0.5 + down * 0.85).normalize() * 52.0, 20.0), target: ground_eye(g, village, 2.0), ui: false },
            ShotView { name: "village_walk".into(), eye: ground_eye(g, village - side * 4.0, 1.7), target: ground_eye(g, village + side * 22.0, 3.0), ui: false },
            ShotView { name: "hamlet_nave".into(), eye: nave_view.map(|r| r.0).unwrap_or(ground_eye(g, hamlet, 1.7)), target: nave_view.map(|r| r.1).unwrap_or(ground_eye(g, hamlet + side * 5.0, 1.7)), ui: false },
            ShotView { name: "village_room".into(), eye: room_view.map(|r| r.0).unwrap_or(ground_eye(g, village, 1.6)), target: room_view.map(|r| r.1).unwrap_or(ground_eye(g, village + side * 5.0, 1.6)), ui: false },
            ShotView { name: "hamlet_hall".into(), eye: hall_view.map(|r| r.0).unwrap_or(ground_eye(g, hamlet, 1.7)), target: hall_view.map(|r| r.1).unwrap_or(ground_eye(g, hamlet + side * 5.0, 1.7)), ui: false },
            ShotView { name: "hamlet_throne".into(), eye: throne_view.map(|r| r.0).unwrap_or(ground_eye(g, hamlet, 1.7)), target: throne_view.map(|r| r.1).unwrap_or(ground_eye(g, hamlet + side * 5.0, 1.7)), ui: false },
            ShotView { name: "village_close".into(), eye: ground_eye(g, village + down * 13.0 + side * 5.0, 2.4), target: ground_eye(g, village, 2.2), ui: false },
            ShotView { name: "arch_court".into(), eye: ground_eye(g, adoor + afront * 21.0 + Vec3::X * 4.0, 1.8), target: adoor + Vec3::new(1.5, 4.0, 0.0), ui: false },
            ShotView { name: "arch_gate".into(), eye: ground_eye(g, adoor + afront * 19.0 - Vec3::X * 0.5, 1.7), target: adoor + Vec3::Y * 2.0, ui: false },
            ShotView { name: "arch_graves".into(), eye: ground_eye(g, adoor + afront * 3.5 - Vec3::X * 4.5, 1.7), target: adoor + afront * 9.0 + Vec3::new(-9.0, 0.6, 0.0), ui: false },
            ShotView { name: "arch_balus".into(), eye: adoor + Vec3::new(2.6, 1.5, 0.0) + afront * 4.6, target: adoor + Vec3::new(4.5, 0.6, 0.0) + afront * 9.5, ui: false },
            ShotView { name: "arch_statue".into(), eye: adoor + Vec3::new(4.6, 1.8, 0.0) + afront * 3.2, target: adoor + Vec3::new(7.8, 1.4, 0.0) + afront * 7.5, ui: false },
            ShotView { name: "gallery_1".into(), eye: g0 + Vec3::new(8.0, 3.2, -3.5), target: g0 + Vec3::new(8.0, 1.5, 9.0), ui: false },
            ShotView { name: "gallery_2".into(), eye: g0 + Vec3::new(22.0, 3.2, -3.5), target: g0 + Vec3::new(22.0, 1.5, 9.0), ui: false },
            ShotView { name: "gallery_3".into(), eye: g0 + Vec3::new(36.0, 3.2, -3.5), target: g0 + Vec3::new(36.0, 1.5, 9.0), ui: false },
            ShotView { name: "gallery_4".into(), eye: g0 + Vec3::new(50.0, 3.4, -3.5), target: g0 + Vec3::new(50.0, 1.5, 9.0), ui: false },
            // r2b BADCAM fixes (gallery metres: towers x 3+6k..6+6k, z 15.5..18.5, 5 m tall; back wall
            // face z 21, wall pieces 4.25 m up; loggia x 54.5..60, z 14.5..20.5, roof 4.5 m):
            // the loggia from inside its open north-west corner (tower 8 blocks the west side),
            // the wall views from the middle of the gaps between towers 1|2 and 6|7, 5 m off the wall
            ShotView { name: "gallery_loggia".into(), eye: g0 + Vec3::new(55.2, 1.9, 20.0), target: g0 + Vec3::new(59.0, 3.6, 15.8), ui: false },
            ShotView { name: "gallery_wall_a".into(), eye: g0 + Vec3::new(13.5, 3.2, 16.0), target: g0 + Vec3::new(13.5, 4.2, 21.0), ui: false },
            ShotView { name: "gallery_wall_b".into(), eye: g0 + Vec3::new(43.5, 3.2, 16.0), target: g0 + Vec3::new(43.5, 4.2, 21.0), ui: false },
            ShotView { name: "gallery_end".into(), eye: g0 + Vec3::new(9.0, 2.6, 9.0), target: g0 + Vec3::new(1.0, 2.6, 9.0), ui: false },
            ShotView { name: "gallery_top".into(), eye: g0 + Vec3::new(30.0, 16.0, -8.0), target: g0 + Vec3::new(30.0, 3.0, 15.0), ui: false },
            // arch_ladder (r2b BADCAM fix): the old eye was inside the building east of the tower
            // (its voxels from x+8); now 5.5 m off the ladder face from the open south-east, 3.9 m
            // up (picked from a capture.sheet of six candidates through the agent API)
            ShotView { name: "arch_ladder".into(), eye: ground_eye(g, atower + Vec3::new(7.0, 0.0, -2.0), 3.9), target: atower + Vec3::new(3.6, 4.0, 1.6), ui: false },
            ShotView { name: "arch_lane".into(), eye: ground_eye(g, adoor + afront * 40.0 + Vec3::X * 5.0, 2.0), target: adoor + afront * 18.0 + Vec3::Y * 1.0, ui: false },
            ShotView { name: "arch_colossus".into(), eye: ground_eye(g, adoor + afront * 34.0 + Vec3::X * 8.5, 1.8), target: ground_eye(g, adoor + afront * 29.0 - Vec3::X * 7.5, 5.0), ui: false },
            ShotView { name: "arch_hall".into(), eye: ahall - Vec3::X * 5.5, target: ahall + Vec3::new(5.0, 2.2, 0.0), ui: false },
            ShotView { name: "arch_vault".into(), eye: ahall + Vec3::new(-2.0, -0.3, -1.0), target: ahall + Vec3::new(2.0, 4.0, 1.0), ui: false },
            ShotView { name: "arch_tower".into(), eye: atower + Vec3::new(-1.5, -0.5, -1.5), target: atower + Vec3::new(1.75, 2.6, 2.0), ui: false },
            ShotView { name: "arch_nave".into(), eye: ahall + Vec3::new(0.3, -0.1, -2.6), target: ahall + Vec3::new(0.3, 0.6, 4.0), ui: false },
            ShotView { name: "arch_top".into(), eye: atop + Vec3::new(-7.0, 5.0, -8.0), target: atop - Vec3::Y, ui: false },
            // the royal-capital round tower east of the chapter house (demo at(57, 0, 8): 11 m east
            // and 1.5 m back of the chapter-house tower)
            ShotView { name: "arch_royal".into(), eye: ground_eye(g, atop + Vec3::new(11.0, 0.0, 1.5) + afront * 30.0 + Vec3::X * 12.0, 2.5), target: ground_eye(g, atop + Vec3::new(11.0, 0.0, 1.5), 13.0), ui: false },
            ShotView { name: "map".into(), eye: hamlet + Vec3::new(0.0, 170.0, 50.0), target: hamlet, ui: true },
            ShotView { name: "overview".into(), eye: Vec3::new(world_size() * 0.5 - 380.0, 230.0, world_size() * 0.5 + 380.0), target: Vec3::new(WORLD_SIZE * 0.5, 20.0, WORLD_SIZE * 0.5), ui: false },
            ShotView { name: "builder".into(), eye: Vec3::ZERO, target: Vec3::ZERO, ui: true },
            ShotView { name: "builder_ornament".into(), eye: Vec3::ZERO, target: Vec3::ZERO, ui: true },
        ];
        // demo atmosphere: torch-lit haze down the crypt, swamp fog on the village's graveyard side,
        // valley mist in the low ground the vista looks out over (and over the lake, added below)
        let floor_at = |p: Vec3| Vec3::new(p.x, g.height(p.x, p.z), p.z);
        // the dense core starts at the crypt mouth (the shots camera only sees the first metres
        // of the corridor), and a little haze spills out of the entrance
        let crypt_floor = a + fwd_in * 7.0 - Vec3::Y * (r * 0.75 + 0.9);
        demo_fogs.0.push((1, crypt_floor, Vec3::new(8.0, 6.0, 24.0), fwd_in.x.atan2(fwd_in.z)));
        demo_fogs.0.push((2, floor_at(village + side * 20.0 - down * 10.0), Vec3::new(46.0, 5.0, 46.0), 0.0));
        if let Some(v) = views.iter().find(|v| v.name == "vista") {
            if let Some(p) = fog::ground_under(|x, z| g.height(x, z).max(lake_level), v.eye, v.target, Vec2::new(0.55, 0.0), 600.0) {
                info!("demo vista valley mist at {p:?}");
                demo_fogs.0.push((0, p, Vec3::new(120.0, 12.0, 120.0), 0.4));
            }
        }
        let _ = std::fs::create_dir_all(&dir);
        shot_plan = Some((dir, views));
    }

    let parts = human_parts(&mut meshes);

    let pawn_mat = smats.add(StandardMaterial { base_color: Color::srgb(0.72, 0.70, 0.64), perceptual_roughness: 0.7, ..default() });
    let vox_max = IVec3::new((world_size() / VOXEL) as i32, (world_height() / VOXEL) as i32, (world_size() / VOXEL) as i32);
    let mut water = water::Water::new(vox_max);
    // nearest lake to the spawn cliff, and a spring on high ground above it (natural waterfall)
    let n = wgen.n;
    let mut lake = None;
    let mut best = f32::MAX;
    for gz in (0..n).step_by(4) {
        for gx in (0..n).step_by(4) {
            if wgen.h[gz * n + gx] < lake_level - 0.4 {
                let pnt = Vec3::new(gx as f32, lake_level, gz as f32);
                let d = pnt.xz().distance(cliff.xz());
                if d < best {
                    best = d;
                    lake = Some(pnt);
                }
            }
        }
    }
    if let Some(lp) = lake {
        let mut spring = None;
        let mut score = 0.0;
        let (lx, lz) = (lp.x as i32, lp.z as i32);
        for gz in (lz - 34).max(0)..(lz + 34).min(n as i32) {
            for gx in (lx - 34).max(0)..(lx + 34).min(n as i32) {
                let d = Vec2::new(gx as f32, gz as f32).distance(lp.xz());
                let h = wgen.h[gz as usize * n + gx as usize];
                let rise = h - lake_level;
                if d > 8.0 && d < 32.0 && rise > 6.0 && rise < 22.0 {
                    let sc = rise / d;
                    if sc > score {
                        score = sc;
                        spring = Some(IVec3::new((gx as f32 / VOXEL) as i32, (h / VOXEL) as i32 + 2, (gz as f32 / VOXEL) as i32));
                    }
                }
            }
        }
        if let Some(sp) = spring {
            for d in [IVec3::ZERO, IVec3::X, IVec3::Z, IVec3::new(1, 0, 1)] {
                water.sources.insert(sp + d);
                water.activate_around(sp + d);
            }
            info!("spring at {:?} feeding the lake at {:?}", sp, lp);
        }
        if let Some((dir, mut views)) = shot_plan.take() {
            let to = (cliff.xz() - lp.xz()).normalize_or(Vec2::X);
            let eye_xz = lp.xz() + to * 18.0;
            let eye = Vec3::new(eye_xz.x, wgen.height(eye_xz.x, eye_xz.y).max(lake_level) + 2.5, eye_xz.y);
            views.insert(3, ShotView { name: "lake".into(), eye, target: lp + Vec3::Y * 1.0, ui: false });
            shot_plan = Some((dir, views));
            // demo valley mist lying on the lake, fading out before the lake camera
            let c = lp.xz() - to * 18.0;
            demo_fogs.0.push((0, Vec3::new(c.x, lake_level, c.y), Vec3::new(60.0, 9.0, 60.0), 0.0));
        }
    }
    if let Some((_, views)) = shot_plan.as_ref().filter(|_| script::active()) {
        commands.insert_resource(script::Views(views.clone()));
    }
    // shot runs aim with the view, never the pointer
    let shooting = shot_plan.is_some();
    if let Some((dir, views)) = shot_plan.filter(|(d, _)| !d.is_empty()) {
        commands.insert_resource(ShotPlan { dir, views, idx: 0, frame: 0, tries: 0 });
        // the deterministic shot clock (shots::run_shots) starts still: startup takes no game time
        commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::ZERO));
    }
    if !demo_fogs.0.is_empty() {
        commands.insert_resource(demo_fogs);
    }
    commands.insert_resource(Wtr(water));
    commands.insert_resource(WaterEnts::default());
    let splash_mesh = meshes.add(splash::empty_mesh());
    commands.spawn((
        Mesh3d(splash_mesh.clone()),
        MeshMaterial3d(smats.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(images.add(splash::droplet_image())),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::IDENTITY,
        NotShadowCaster,
        NoFrustumCulling,
    ));
    commands.insert_resource(Splashes { drops: Vec::new(), counter: 0, mesh: splash_mesh, shown: 0 });
    let grass_mat = smats.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.82,
        reflectance: 0.25,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let water_mat = wmats.add(WaterMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.05,
            reflectance: 0.5,
            double_sided: true,
            cull_mode: None,
            ..default()
        },
        extension: {
            let (sh, dp) = biomes::water_of(map.as_ref().map_or("temperate", |m| m.biome.as_str()));
            // kept for a live switch back from a medium (medium.rs `switch`)
            medium::remember_water(Vec4::ZERO, Vec3::from(sh).extend(1.0), Vec3::from(dp).extend(1.0));
            match medium::water() {
                Some((params, shallow, deep)) => WaterExt { params, shallow, deep },
                None => WaterExt { params: Vec4::ZERO, shallow: Vec3::from(sh).extend(1.0), deep: Vec3::from(dp).extend(1.0) },
            }
        },
    });
    // low-detail terrain tiles over the whole map (hidden where full chunks are ready)
    let tiles = if std::env::var("WP_NO_LOD").is_ok() || platform { 0 } else { (world_size() / streaming::TILE) as i32 };
    // built on every core (the same meshes as one at a time), spawned in order
    let t_tiles = std::time::Instant::now();
    let built = streaming::build_tiles(&wgen, tiles);
    info!("far tiles: {} in {:.2}s", built.len(), t_tiles.elapsed().as_secs_f32());
    if tiles > 0 {
        let t_blocks = std::time::Instant::now();
        streaming::spawn_tile_blocks(&mut commands, &mut meshes, built, tiles, terrain.clone(), water_mat.clone());
        info!("far tile blocks in {:.2}s", t_blocks.elapsed().as_secs_f32());
    }
    if platform {
        // the platform's grid marks instead of the distant backdrop (the sky meets the void)
        let grid = smats.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.2, ..default() });
        commands.spawn((Mesh3d(meshes.add(platform::grid_mesh(world_size()))), MeshMaterial3d(grid), Transform::IDENTITY, NotShadowCaster));
    } else {
        commands.spawn((Mesh3d(meshes.add(backdrop::mesh(&wgen, world_size(), SEED))), MeshMaterial3d(terrain.clone()), Transform::IDENTITY, NotShadowCaster));
    }
    commands.insert_resource(streaming::StreamMats(streaming::MatsRef { terrain: terrain.clone(), building: building.clone(), grass: grass_mat.clone() }));
    commands.insert_resource(Mats {
        terrain,
        building,
        ghost: smats.add(StandardMaterial { base_color: Color::srgba(0.4, 0.9, 1.0, 0.4), alpha_mode: AlphaMode::Blend, unlit: true, ..default() }),
        grass: grass_mat,
        water: water_mat,
        pawn_mesh: parts.clone(),
        pawn_mat,
    });
    commands.insert_resource(Tool {
        row: 1,
        col: vec![0; cat.0.len()],
        rot: 0,
        mat_i: [0; 5],
        path_start: None,
        snap: true,
        paint: false,
        tex: 9,
        tex_seeded: false,
        last_drag: None,
        shift: 0,
        first_person: false,
        picker: false,
        hand: false,
        area_move: false,
        scaling: None,
        push: false,
        pushing: None,
        area_copy: false,
        arr: None,
        // WP_NOUI starts with the UI hidden (F1), for perf experiments
        show_ui: std::env::var("WP_NOUI").is_err(),
        pointer: !shooting,
        aim: None,
        sky_mode: false,
        map_mode: false,
        map_center: Vec2::ZERO,
        // the bird's-eye map opens at a village-sized view (the wheel goes out to the whole map)
        map_height: 220.0,
        next_repeat: 0.0,
        drag: None,
        brush_r: 2.0,
        brush_s: 0.6,
        stroke: None,
        msg: String::new(),
    });
    commands.insert_resource(Vw(world));
    commands.insert_resource(streaming::GenRes(wgen));
    commands.insert_resource(streaming::Streamer::new(STREAM_RADIUS));

    if let Some(pp) = demo_pawn {
        let m = smats.add(StandardMaterial { base_color: Color::srgb(0.72, 0.70, 0.64), perceptual_roughness: 0.7, ..default() });
        spawn_human(&mut commands, &parts, m, (Transform::from_translation(pp), Pawn));
    }
    commands.spawn((Name::new("Player"),
        Transform::from_translation(spawn - Vec3::Y * player::HALF.y).with_rotation(Quat::from_rotation_y(yaw)),
        Visibility::default(), Player { vel: Vec3::ZERO, mode: Move::Fly, body_yaw: yaw }));

    // ---- look: physical sky, low warm sun, mist, AO, TAA, bloom, filmic grade ----
    commands.spawn(Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256))));
    let cam_e = commands.spawn((
        (Camera3d::default(), Projection::Perspective(PerspectiveProjection { far: 20000.0, ..default() }), Hdr),
        (Tonemapping::AcesFitted, Exposure { ev100: 13.0 }, Bloom { intensity: 0.12, ..Bloom::NATURAL }),
        AtmosphereSettings::default(),
        AtmosphereEnvironmentMapLight::default(),
        DistanceFog {
            color: Color::srgba(0.45, 0.48, 0.53, 1.0),
            directional_light_color: Color::srgba(1.0, 0.80, 0.58, 0.3),
            directional_light_exponent: 24.0,
            falloff: FogFalloff::Exponential { density: 0.0032 },
        },
        ScreenSpaceAmbientOcclusion::default(),
        Msaa::Off,
        TemporalAntiAliasing::default(),
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 0.88, exposure: -0.6, ..default() },
            shadows: ColorGradingSection { saturation: 0.9, contrast: 1.04, ..default() },
            midtones: ColorGradingSection { saturation: 0.86, contrast: 1.05, ..default() },
            highlights: ColorGradingSection { saturation: 0.92, ..default() },
        },
        Vignette { intensity: 0.22, ..default() },
        bevy::post_process::auto_exposure::AutoExposure { range: -3.0..=8.0, speed_brighten: 4.0, speed_darken: 4.0, ..default() },
        Transform::from_translation(spawn),
        CamRig { yaw, pitch: 0.02, dist: 6.0 },
    )).id();
    // K1 probe (E2): WP_K1_OFF=ssao,taa,autoexp,contact,shadow drops passes to find the one whose
    // output depends on entity ids (with WP_K1_PAD=n shifting them); off by default
    if k1_off("ssao") {
        commands.entity(cam_e).remove::<ScreenSpaceAmbientOcclusion>();
    }
    if k1_off("taa") {
        commands.entity(cam_e).remove::<TemporalAntiAliasing>();
    }
    if k1_off("autoexp") {
        commands.entity(cam_e).remove::<bevy::post_process::auto_exposure::AutoExposure>();
    }
    commands.spawn((
        DirectionalLight { illuminance: lux::RAW_SUNLIGHT, shadow_maps_enabled: !k1_off("shadow"), contact_shadows_enabled: !k1_off("contact"), ..default() },
        Transform::default().looking_to(Vec3::new(-0.55, -0.48, -0.62), Vec3::Y),
        // WP_CASCADES / WP_SHADOW_DIST override the sun's shadow cascades (perf experiments)
        CascadeShadowConfigBuilder {
            num_cascades: std::env::var("WP_CASCADES").ok().and_then(|v| v.parse().ok()).unwrap_or(4),
            maximum_distance: std::env::var("WP_SHADOW_DIST").ok().and_then(|v| v.parse().ok()).unwrap_or(220.0),
            ..default()
        }
        .build(),
    ));
    commands.spawn((
        Mesh3d::default(),
        MeshMaterial3d::<StandardMaterial>::default(),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        Ghost { key: (Shape::Cube, 0, 9) },
    ));
}

fn read_wheel(
    scroll: Res<AccumulatedMouseScroll>,
    win: Single<&Window, With<PrimaryWindow>>,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
    mut w: ResMut<Wheel>,
) {
    w.steps = 0;
    snap::set_screen(win.height());
    // `wheel n` in a script turns it n notches this frame
    let sw = script::take_wheel();
    if sw != 0 {
        w.steps = sw;
        w.acc = 0.0;
        return;
    }
    if !win.focused || !grabbed(&cur) {
        w.acc = 0.0;
        return;
    }
    let d = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 60.0,
    };
    w.acc += d;
    let s = w.acc.trunc();
    w.steps = s as i32;
    w.acc -= s;
}

fn grab_cursor(
    mut cur: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut win: Single<&mut Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    ps: Res<panel::PanelState>,
    tool: Res<Tool>,
    mut nav: ResMut<Nav>,
) {
    if pointer_on(&tool) {
        // pointer mode: the mouse stays free and visible, but hides and holds still while it
        // steers the camera (`Nav`), then comes back where it was
        if nav.dragging(&mouse) && !tool.map_mode {
            if cur.grab_mode == CursorGrabMode::None {
                nav.home = win.cursor_position();
                cur.grab_mode = CursorGrabMode::Locked;
                cur.visible = false;
            }
        } else if cur.grab_mode != CursorGrabMode::None || !cur.visible {
            cur.grab_mode = CursorGrabMode::None;
            cur.visible = true;
            if let Some(h) = nav.home.take() {
                win.set_cursor_position(Some(h));
            }
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) || !win.focused {
        cur.grab_mode = CursorGrabMode::None;
        cur.visible = true;
    } else if mouse.just_pressed(MouseButton::Left) && cur.grab_mode == CursorGrabMode::None && !ps.over(win.cursor_position()) {
        cur.grab_mode = CursorGrabMode::Locked;
        cur.visible = false;
    }
}

fn grabbed(cur: &CursorOptions) -> bool {
    // `--script` stands in for the grab (script.rs); in pointer mode the free pointer over the
    // 3D view counts as captured
    cur.grab_mode != CursorGrabMode::None || script::grabbed() || POINTER_OVER.load(std::sync::atomic::Ordering::Relaxed)
}

/// The pointer is over the 3D view in pointer mode (set each frame by `pointer_nav`).
static POINTER_OVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The bird's-eye map (O): its turn, its tilt from straight down (`pointer_nav` steers them,
/// `camera_follow` places the camera) and the eased ground height under its centre.
#[derive(Resource)]
struct MapView {
    yaw: f32,
    tilt: f32,
    /// eased ground height (NaN: snap to `goal`)
    gy: f32,
    goal: f32,
    /// where `goal` was read
    gc: Vec2,
}

impl Default for MapView {
    fn default() -> Self {
        MapView { yaw: 0.0, tilt: 0.29, gy: f32::NAN, goal: 20.0, gc: Vec2::splat(f32::MAX) }
    }
}

/// Unreal-style navigation in pointer mode. Hold the right button to fly: the mouse looks,
/// WASD moves along the view, Q / E go down and up, the wheel sets the fly speed (Shift for
/// three times it). Right and left buttons together, or the middle button, pan; Alt + left
/// drag orbits round the point under the pointer; Alt + right drag dollies. A short, still
/// right-click still reaches the tools (`nav_input` replays it), so cancelling and removing
/// work as before.
#[derive(Resource)]
struct Nav {
    /// the right button is held as a navigation gesture (the tools never saw its press)
    rmb: bool,
    /// the left button is held for navigation: with the right one (pan), or with Alt (orbit)
    lmb: bool,
    /// Alt was held when the gesture began (orbit / dolly)
    alt: bool,
    /// an Alt + left orbit began this frame: `pointer_nav` takes the point under the pointer
    orbit_start: bool,
    /// it moved, flew or panned: no click for the tools on release
    dragged: bool,
    held_t: f32,
    /// a short, still right-click replayed to the tools: 2 = press this frame, 1 = release
    replay: u8,
    /// fly speed (m/s)
    speed: f32,
    /// Q / E: -1 down, 1 up (read before the tools' Q / E shortcuts are cleared)
    up: f32,
    /// where the pointer was when a drag hid it (put back on release)
    home: Option<Vec2>,
}

impl Default for Nav {
    fn default() -> Self {
        Nav { rmb: false, lmb: false, alt: false, orbit_start: false, dragged: false, held_t: 0.0, replay: 0, speed: 9.0, up: 0.0, home: None }
    }
}

impl Nav {
    /// A drag that hides the pointer and steers the camera with the mouse.
    fn dragging(&self, mouse: &ButtonInput<MouseButton>) -> bool {
        self.rmb || self.lmb || mouse.pressed(MouseButton::Middle)
    }
    /// The right button alone (or with WASD): mouse look.
    fn looking(&self) -> bool {
        self.rmb && !self.lmb && !self.alt
    }
}

/// Takes the right button (and the left one while navigating) away from the tools in pointer
/// mode, right after Bevy reads the mouse; replays a short, still right-click as a click.
#[allow(clippy::too_many_arguments)]
fn nav_input(
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut raw: MessageReader<bevy::input::mouse::MouseButtonInput>,
    mut nav: ResMut<Nav>,
    tool: Res<Tool>,
    ps: Res<panel::PanelState>,
    win: Single<&Window, With<PrimaryWindow>>,
    motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    rig: Query<&CamRig>,
) {
    if let Ok(r) = rig.single() {
        use std::sync::atomic::Ordering::Relaxed;
        NAV_YAW.store(r.yaw.to_degrees().to_bits(), Relaxed);
        NAV_PITCH.store(r.pitch.to_degrees().to_bits(), Relaxed);
    }
    let (mut r_up, mut l_up) = (false, false);
    for ev in raw.read() {
        if ev.state == bevy::input::ButtonState::Released {
            r_up |= ev.button == MouseButton::Right;
            l_up |= ev.button == MouseButton::Left;
        }
    }
    match nav.replay {
        2 => {
            mouse.press(MouseButton::Right);
            nav.replay = 1;
            return;
        }
        1 => {
            mouse.release(MouseButton::Right);
            nav.replay = 0;
        }
        _ => {}
    }
    if !pointer_on(&tool) || tool.map_mode || ps.kb {
        let speed = nav.speed;
        *nav = Nav { speed, ..default() };
        return;
    }
    let over = (win.focused || script::active()) && script::cursor().or(win.cursor_position()).is_some_and(|c| !ps.over(Some(c)));
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if mouse.just_pressed(MouseButton::Right) && (over || nav.lmb) {
        mouse.reset(MouseButton::Right);
        nav.rmb = true;
        nav.dragged = nav.lmb;
        nav.held_t = 0.0;
        nav.alt = alt || (nav.lmb && nav.alt);
    }
    if mouse.just_pressed(MouseButton::Left) && (nav.rmb || (alt && over)) {
        mouse.reset(MouseButton::Left);
        nav.lmb = true;
        nav.dragged = true;
        nav.orbit_start = !nav.rmb;
        nav.alt = alt && !nav.rmb;
    }
    if nav.rmb {
        nav.held_t += time.delta_secs();
        let flying = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD, KeyCode::KeyQ, KeyCode::KeyE].iter().any(|k| keys.pressed(*k));
        if motion.delta.length() > 2.0 || flying {
            nav.dragged = true;
        }
        nav.up = keys.pressed(KeyCode::KeyE) as i32 as f32 - keys.pressed(KeyCode::KeyQ) as i32 as f32;
        // while flying, Q / E are down and up, not the tools' shortcuts
        keys.clear_just_pressed(KeyCode::KeyQ);
        keys.clear_just_pressed(KeyCode::KeyE);
        if r_up {
            nav.rmb = false;
            if !nav.dragged && nav.held_t < 0.4 {
                nav.replay = 2;
            }
        }
    } else {
        nav.up = 0.0;
    }
    if nav.lmb && l_up {
        nav.lmb = false;
    }
    if !nav.rmb && !nav.lmb {
        nav.alt = false;
    }
    NAV_SPEED.store(nav.speed.to_bits(), std::sync::atomic::Ordering::Relaxed);
    NAV_RMB.store(nav.rmb, std::sync::atomic::Ordering::Relaxed);
}

/// The free mouse pointer is in charge: pointer mode or the bird's-eye map (never in scripts
/// or the sky studio).
fn pointer_on(tool: &Tool) -> bool {
    (tool.pointer || tool.map_mode) && (!script::active() || script::pointer()) && !tool.sky_mode
}

/// The navigation's fly speed and right-button state, for scripts (`flyspeed`, `navrmb`).
static NAV_SPEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static NAV_RMB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// the camera's turn and tilt (degrees, bits), for scripts (`camyaw`, `campitch`)
static NAV_YAW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static NAV_PITCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn nav_turn() -> (f32, f32) {
    use std::sync::atomic::Ordering::Relaxed;
    (f32::from_bits(NAV_YAW.load(Relaxed)), f32::from_bits(NAV_PITCH.load(Relaxed)))
}

fn nav_speed() -> f32 {
    f32::from_bits(NAV_SPEED.load(std::sync::atomic::Ordering::Relaxed))
}

fn nav_rmb() -> bool {
    NAV_RMB.load(std::sync::atomic::Ordering::Relaxed)
}

/// Pointer mode (F3 toggles it; on by default): no avatar, a free mouse pointer that every
/// tool aims with, and SketchUp navigation - middle-drag orbits round the point under the
/// pointer, Shift + middle-drag pans, the wheel zooms toward the pointer (Ctrl, Alt or Shift +
/// wheel and a drag in progress keep the wheel for the tools), WASD / Space / C fly.
#[allow(clippy::too_many_arguments)]
fn pointer_nav(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: ResMut<Wheel>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut cams: Query<(&Camera, &GlobalTransform, &mut CamRig)>,
    mut players: Query<(&mut Transform, &mut Player), Without<CamRig>>,
    vw: Res<Vw>,
    mut tool: ResMut<Tool>,
    ps: Res<panel::PanelState>,
    mut pivot: Local<Option<Vec3>>,
    mut mapv: ResMut<MapView>,
    mut nav: ResMut<Nav>,
) {
    use std::sync::atomic::Ordering::Relaxed;
    POINTER_OVER.store(false, Relaxed);
    tool.aim = None;
    let Ok((mut ptf, mut pl)) = players.single_mut() else { return };
    let Ok((camera, gt, mut rig)) = cams.single_mut() else { return };
    // side view keeps the camera square to the depth layers
    if side::on() {
        rig.yaw = 0.0;
        rig.pitch = 0.0;
    }
    let map = tool.map_mode;
    let under = |o: Vec3, d: Vec3| vw.0.raycast(o, d, if map { 6000.0 } else { 800.0 }).map(|(h, n)| (h.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL);
    // the mouse pointer's ray this frame
    // (a script's `cursor` stands in for the mouse)
    let ray = script::cursor().or(win.cursor_position()).and_then(|c| camera.viewport_to_world(gt, c).ok().map(|r| (c, r.origin, r.direction.as_vec3())));
    if keys.just_pressed(KeyCode::KeyO) && !ps.kb && !tool.sky_mode {
        if !map {
            // the bird's-eye map opens over what you were looking at, turned the way you faced
            let eye = ptf.translation + Vec3::Y * 1.62;
            let fwd = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0) * Vec3::NEG_Z;
            let flat = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::NEG_Z);
            let at = under(eye, fwd).filter(|p| p.distance(eye) < 300.0).unwrap_or(eye + flat * 30.0);
            tool.map_mode = true;
            tool.map_center = Vec2::new(at.x, at.z);
            mapv.yaw = rig.yaw;
            mapv.gy = f32::NAN;
            mapv.gc = Vec2::splat(f32::MAX);
            tool.msg = "Bird's-eye: build from above. Wheel zooms, middle-drag orbits, Shift+middle-drag pans, WASD pans - O drops you to the spot under the pointer".into();
        } else {
            // drop down to the spot under the pointer (else the map's centre), facing the map's way
            let c = tool.map_center;
            let spot = ray
                .filter(|_| pointer_on(&tool))
                .and_then(|(_, o, d)| under(o, d))
                .or_else(|| under(Vec3::new(c.x, 1500.0, c.y), Vec3::NEG_Y))
                .unwrap_or(Vec3::new(c.x, mapv.goal, c.y));
            tool.map_mode = false;
            rig.yaw = mapv.yaw;
            if tool.pointer {
                // a little way back and up, looking down at it
                ptf.translation = spot + Quat::from_rotation_y(mapv.yaw) * Vec3::new(0.0, 0.0, 14.0) + Vec3::Y * (9.0 - 1.62);
                rig.pitch = -0.55;
            } else {
                ptf.translation = spot + Vec3::Y * 0.6;
                rig.pitch = -0.15;
            }
            pl.vel = Vec3::ZERO;
            tool.msg = "Back on the ground - O for the bird's-eye map".into();
        }
    }
    if keys.just_pressed(KeyCode::F3) && !script::active() && !ps.kb {
        tool.pointer = !tool.pointer;
        pl.mode = if tool.pointer { player::Move::Noclip } else { player::Move::Walk };
        tool.msg = if tool.pointer {
            "Pointer mode: hold right-click to fly (WASD, Q/E, wheel = speed), middle-drag pans, Alt+left-drag orbits, wheel zooms - F3 walks".into()
        } else {
            "Walking: click to capture the mouse and look around - F3 back to the pointer".into()
        };
    }
    if !pointer_on(&tool) {
        *pivot = None;
        arch::set_drag_cos(0.0);
        return;
    }
    if !tool.map_mode && !matches!(pl.mode, player::Move::Noclip) {
        pl.mode = player::Move::Noclip;
    }
    let eye = ptf.translation + Vec3::Y * 1.62;
    let rot = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0);
    if !tool.map_mode {
        // the point an orbit turns round: under the pointer when the drag began
        if let Some((c, o, d)) = ray {
            let over = (win.focused || script::active()) && !ps.over(Some(c)) && !ps.kb;
            if (over && mouse.just_pressed(MouseButton::Middle)) || nav.orbit_start {
                *pivot = Some(under(o, d).unwrap_or(o + d * 15.0));
            }
        }
        nav.orbit_start = false;
        if !mouse.pressed(MouseButton::Middle) && !(nav.lmb && nav.alt) {
            *pivot = None;
        }
        let dm = motion.delta;
        // fly speed: the wheel while the right button is held
        if nav.rmb && wheel.steps != 0 {
            nav.speed = (nav.speed * 1.25f32.powi(wheel.steps)).clamp(1.0, 600.0);
            tool.msg = format!("Fly speed {:.0} m/s (Shift: {:.0})", nav.speed, nav.speed * 3.0);
            wheel.steps = 0;
        }
        if dm != Vec2::ZERO {
            // pan speed follows the fly speed (9 m/s: 2 cm a pixel)
            let k = 0.02 * nav.speed / 9.0;
            if nav.rmb && nav.lmb {
                // both buttons: up / down and sideways
                ptf.translation += rot * Vec3::X * (dm.x * k) + Vec3::Y * (-dm.y * k);
            } else if nav.rmb && nav.alt {
                // Alt + right: dolly along the view
                ptf.translation += rot * Vec3::NEG_Z * ((dm.x - dm.y) * k);
            } else if let Some(pv) = *pivot {
                let orbit = !side::on() && ((nav.lmb && nav.alt) || keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight));
                if orbit {
                    // Alt + left (or Shift + middle): orbit round the point under the pointer
                    let dyaw = -dm.x * 0.005;
                    let pitch = (rig.pitch - dm.y * 0.005).clamp(-1.5, 1.5);
                    let r = Quat::from_rotation_y(dyaw) * Quat::from_axis_angle(Quat::from_rotation_y(rig.yaw) * Vec3::X, pitch - rig.pitch);
                    ptf.translation = pv + r * (eye - pv) - Vec3::Y * 1.62;
                    rig.yaw += dyaw;
                    rig.pitch = pitch;
                } else {
                    // middle: pan, the scene sliding with the pointer
                    let k = eye.distance(pv).max(1.0) * 0.0018;
                    let mv = rot * Vec3::X * (-dm.x * k) + rot * Vec3::Y * (dm.y * k);
                    ptf.translation += mv;
                    *pivot = Some(pv + mv);
                }
            }
        }
    }
    let Some((cursor, o, dir)) = ray else { return };
    let over = (win.focused || script::active()) && !ps.over(Some(cursor)) && !ps.kb && !nav.dragging(&mouse);
    POINTER_OVER.store(over, Relaxed);
    tool.aim = Some(dir);
    // a few pixels of pointer travel make a press a drag (arch::aim compares aim directions)
    if let Ok(r4) = camera.viewport_to_world(gt, cursor + Vec2::new(4.0, 0.0)) {
        arch::set_drag_cos(dir.dot(r4.direction.as_vec3()));
    }
    let held = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight) || keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::ShiftLeft);
    if tool.map_mode {
        // bird's-eye: middle-drag orbits round the map's centre, Shift+middle-drag pans, the
        // wheel zooms toward the point under the pointer
        if over && mouse.just_pressed(MouseButton::Middle) {
            *pivot = Some(Vec3::ZERO);
        }
        if !mouse.pressed(MouseButton::Middle) {
            *pivot = None;
        }
        let dm = motion.delta;
        if pivot.is_some() && dm != Vec2::ZERO {
            if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
                // the ground slides with the pointer
                let (rot, k) = (Quat::from_rotation_y(mapv.yaw), tool.map_height * 0.0011);
                let d = rot * Vec3::X * (-dm.x * k) + rot * Vec3::NEG_Z * (dm.y * k);
                tool.map_center += Vec2::new(d.x, d.z);
            } else {
                mapv.yaw -= dm.x * 0.005;
                mapv.tilt = (mapv.tilt - dm.y * 0.004).clamp(0.02, 1.3);
            }
        }
        if over && wheel.steps != 0 && !held && tool.drag.is_none() {
            let h = (tool.map_height * (1.0 - wheel.steps as f32 * 0.15).clamp(0.5, 1.6)).clamp(25.0, 2600.0);
            // keep the point under the pointer where it is on screen
            if let Some(t) = under(o, dir) {
                let (c, t) = (tool.map_center, Vec2::new(t.x, t.z));
                tool.map_center = t + (c - t) * (h / tool.map_height);
            }
            tool.map_height = h;
            wheel.steps = 0;
        }
        return;
    }
    // the wheel zooms toward the point under the pointer
    if over && wheel.steps != 0 && !held && tool.drag.is_none() {
        let target = under(o, dir).unwrap_or(o + dir * 40.0);
        let d = eye.distance(target);
        let step = (d * 0.18).max(0.4) * wheel.steps as f32;
        let step = if step > 0.0 { step.min((d - 0.8).max(0.0)) } else { step.max(-300.0) };
        ptf.translation += dir * step;
        wheel.steps = 0;
    }
}

#[allow(clippy::too_many_arguments)]
/// The Measurements box's keys for a typed distance (Push/Pull): the digits and the point.
const VCB_KEYS: [(KeyCode, char); 22] = [
    (KeyCode::Digit0, '0'), (KeyCode::Digit1, '1'), (KeyCode::Digit2, '2'), (KeyCode::Digit3, '3'), (KeyCode::Digit4, '4'),
    (KeyCode::Digit5, '5'), (KeyCode::Digit6, '6'), (KeyCode::Digit7, '7'), (KeyCode::Digit8, '8'), (KeyCode::Digit9, '9'),
    (KeyCode::Numpad0, '0'), (KeyCode::Numpad1, '1'), (KeyCode::Numpad2, '2'), (KeyCode::Numpad3, '3'), (KeyCode::Numpad4, '4'),
    (KeyCode::Numpad5, '5'), (KeyCode::Numpad6, '6'), (KeyCode::Numpad7, '7'), (KeyCode::Numpad8, '8'), (KeyCode::Numpad9, '9'),
    (KeyCode::Period, '.'), (KeyCode::NumpadDecimal, '.'),
];

fn tool_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<Wheel>,
    win: Single<&Window, With<PrimaryWindow>>,
    cat: Res<Catalogue>,
    mut tool: ResMut<Tool>,
    mut vw: ResMut<Vw>,
    mut hist: ResMut<History>,
    prop_q: Query<(Entity, &Transform, &props::Prop)>,
    prop_assets: Res<props::PropAssets>,
    mut ruin: ResMut<ruin_bridge::RuinTool>,
    mut commands: Commands,
    ps: Res<panel::PanelState>,
    mut arch_t: ResMut<arch::ArchTool>,
    curtain: Res<curtain::CurtainTool>,
) {
    if !(win.focused || script::active()) || tool.sky_mode || ps.kb {
        return;
    }
    // an ARCH rotate in progress owns the keys (typed angles, x4 arrays); Y puts it back
    if arch_t.rotating.is_some() {
        if keys.just_pressed(KeyCode::KeyY) {
            if let Some(m) = arch::cancel_rotate(&mut arch_t, &mut commands) {
                ui::toast(m.clone());
                tool.msg = m;
            }
        }
        return;
    }
    // a scale of the hand's box in progress owns the keys (a typed factor, Enter, Esc)
    if tool.scaling.is_some() {
        return;
    }
    // so does a push / pull in progress (a typed distance, Enter, Esc) while the hand is out
    if tool.pushing.is_some() {
        if tool.hand && tool.push {
            return;
        }
        tool.pushing = None;
    }
    // Esc / RMB while a hand-moved area waits to be pasted: the cut is undone (the area goes
    // back, no redo left) and the hand comes back; picking another tool keeps the cut (Y undoes)
    if tool.area_move {
        if tool.entry(&cat).kind != Kind::Paste || tool.hand {
            tool.area_move = false;
            tool.area_copy = false;
        } else if keys.just_pressed(KeyCode::Escape) || (mouse.just_pressed(MouseButton::Right) && (!tool.pointer || POINTER_OVER.load(std::sync::atomic::Ordering::Relaxed))) {
            tool.area_move = false;
            tool.hand = true;
            // a Ctrl+D copy cut nothing: it is just dropped
            if !std::mem::take(&mut tool.area_copy) && hist.undo.last().is_some_and(|s| s.label == "Move area (cut)") {
                let live: Vec<(Entity, Vec3, u8)> = prop_q.iter().map(|(e, t, p)| (e, t.translation, p.kind)).collect();
                if step_history(&mut hist, &mut vw.0, false, &live, &prop_assets, &mut commands).is_some() {
                    hist.redo.pop();
                }
            }
            tool.msg = "area move cancelled: the area is back where it was".into();
            ui::toast("Move cancelled - the area is back");
            return;
        }
    }
    let digits = [
        KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5,
        KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9, KeyCode::Digit0,
    ];
    let ctrl = keys.pressed(KeyCode::ControlLeft);
    let shift = keys.pressed(KeyCode::ShiftLeft);
    let q = keys.pressed(KeyCode::KeyQ);
    // a drag in progress owns the wheel (it adds layers)
    let steps = if tool.drag.is_some() { 0 } else { wheel.steps };
    let rows = cat.0.len();
    let row_len = cat.0[tool.row].entries.len();
    // an array being typed after a copy (x5 / /5) keeps the digits
    let typing = tool.arr.as_ref().is_some_and(|a| !a.typed.is_empty()) || arch_t.arr.as_ref().is_some_and(|a| !a.typed.is_empty());
    for (i, k) in digits.iter().enumerate() {
        // digits pick a slot on the hotbar page that is showing (rows > 10 have pages)
        let r = tool.row;
        let page = tool.col[r] / 10 * 10;
        // (Alt+digit picks a mode on the mode bar instead)
        let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
        if keys.just_pressed(*k) && page + i < row_len && !typing && !alt {
            tool.col[r] = page + i;
            tool.hand = false;
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        tool.picker = !tool.picker;
    }
    if keys.just_pressed(KeyCode::F1) {
        tool.show_ui = !tool.show_ui;
    }
    if tool.picker {
        if keys.just_pressed(KeyCode::Enter) || mouse.just_pressed(MouseButton::Left) {
            tool.picker = false;
            tool.hand = false;
        }
        let dr = keys.just_pressed(KeyCode::KeyS) as i32 - keys.just_pressed(KeyCode::KeyW) as i32 - steps;
        if dr != 0 {
            tool.row = (tool.row as i32 + dr).rem_euclid(rows as i32) as usize;
            tool.hand = false;
        }
        let dc = keys.just_pressed(KeyCode::KeyD) as i32 - keys.just_pressed(KeyCode::KeyA) as i32;
        if dc != 0 {
            let r = tool.row;
            let n = cat.0[r].entries.len() as i32;
            tool.col[r] = (tool.col[r] as i32 + dc).rem_euclid(n) as usize;
            tool.hand = false;
        }
    } else if tool.paint && !tool.hand && !ctrl && !shift && !q && (steps != 0 || keys.just_pressed(KeyCode::BracketLeft) || keys.just_pressed(KeyCode::BracketRight)) {
        // paint mode: the wheel or [ ] walks the texture palette
        let br = keys.just_pressed(KeyCode::BracketRight) as i32 - keys.just_pressed(KeyCode::BracketLeft) as i32;
        tool.tex = (tool.tex as i32 - steps + br).rem_euclid(textures::LAYERS as i32) as u8;
        tool.msg = ui::toasted(texpaint::pick_msg(tool.tex));
    } else if steps != 0 && !tool.hand && !matches!(tool.entry(&cat).kind, Kind::Fog | Kind::Arch) {
        let brush = tool.entry(&cat).kind == Kind::Brush;
        if brush && !q && !ctrl && !shift {
            // brushes: wheel = radius, Alt+wheel = strength (1-0 / Tab still switch tools)
            if keys.pressed(KeyCode::AltLeft) {
                tool.brush_s = (tool.brush_s + steps as f32 * 0.05).clamp(0.05, 1.0);
            } else {
                tool.brush_r = (tool.brush_r * 1.15f32.powi(steps)).clamp(0.5, 8.0);
            }
        } else if q {
            tool.shift = (tool.shift + steps).clamp(-8, 16);
        } else if tool.entry(&cat).kind == Kind::Ruin && !shift {
            // ruin lane: wheel = brush radius, Ctrl+wheel = strength (the hotbar stays put)
            ruin.wheel(steps, ctrl);
        } else if ctrl {
            let k = tool.entry(&cat).kind;
            let n = kind_mats(k).len() as i32;
            let i = &mut tool.mat_i[kind_i(k)];
            *i = (*i as i32 + steps).rem_euclid(n) as usize;
        } else if !shift {
            let r = tool.row;
            tool.col[r] = (tool.col[r] as i32 - steps).rem_euclid(row_len as i32) as usize;
        }
    }
    // O (the bird's-eye map) is pointer_nav's: leaving it drops you at the spot under the pointer
    // R under the ARCH tool turns pieces 15 deg, Shift+R 90 (arch::aim), the next piece as
    // well as a selected or held one; voxel stamps, kits, props and pastes keep R = rotate 90
    let arch_on = tool.entry(&cat).kind == Kind::Arch;
    if keys.just_pressed(KeyCode::KeyR) && !arch_on && !tool.hand { tool.rot = (tool.rot + 1) % 4; }
    // Ctrl+X cuts a Select box and Ctrl+Z undoes: only the bare keys toggle snap / first person
    if keys.just_pressed(KeyCode::KeyX) && !ctrl && tool.arr.is_none() && arch_t.arr.is_none() { tool.snap = !tool.snap; }
    // P: Push/Pull with the hand out (SketchUp's P); paint mode for the voxel stamps otherwise
    if keys.just_pressed(KeyCode::KeyP) {
        if tool.hand {
            tool.push = !tool.push;
            ui::toast(if tool.push { "Push/Pull: press on a block face, drag it out or in - P again for the hand" } else { "The hand again - P for Push/Pull" });
        } else {
            tool.paint = !tool.paint;
            // paint mode: the palette's texture (the first time, the voxel stamp's material)
            if tool.paint && !tool.tex_seeded {
                tool.tex_seeded = true;
                let e = tool.entry(&cat);
                let seed = matches!(e.kind, Kind::Build | Kind::Roof | Kind::Terrain).then(|| textures::layer_of(tool.material(e)) as u8);
                if let Some(l) = seed {
                    tool.tex = l;
                }
            }
            tool.msg = ui::toasted(if tool.paint {
                format!("PAINT MODE - {}: LMB / drag paints blocks, Shift+LMB fills a region, LMB on a piece paints it, Alt+LMB picks a texture, wheel or [ ] (or the palette) changes it - P again leaves", textures::name(tool.tex))
            } else {
                "paint mode off".into()
            });
        }
    }
    if keys.just_pressed(KeyCode::KeyZ) && !ctrl { tool.first_person = !tool.first_person; }
    // V toggles the HAND (select and move, never builds); Esc takes it when nothing is going on
    // (a held, turning or dragged piece or a voxel drag cancels first, as before)
    if keys.just_pressed(KeyCode::KeyV) && !ctrl {
        tool.hand = !tool.hand;
        ui::toast(if tool.hand { "Hand: click selects, drag moves, drag on blocks box-selects - V builds" } else { "Building again - V for the hand" });
    }
    // (in paint mode Esc only frees the mouse, for the palette)
    if keys.just_pressed(KeyCode::Escape) && !tool.hand && !tool.paint && curtain.pts.is_empty() && !tool.picker && arch_t.moving.is_none() && arch_t.drag.is_none() && tool.drag.is_none() {
        tool.hand = true;
        ui::toast("Hand: click selects, drag moves - V builds");
    }
    if keys.just_pressed(KeyCode::Backspace) { tool.shift = 0; }

    if !tool.hand {
        tool.push = false;
    }
    // Y undoes, Shift+Y redoes (Ctrl+Z / Ctrl+Shift+Z too, from habit)
    if keys.just_pressed(KeyCode::KeyY) || (ctrl && keys.just_pressed(KeyCode::KeyZ)) {
        // Y while an ARCH piece is held puts it back first (the history is untouched)
        if let Some(m) = arch::cancel_move(&mut arch_t, &mut commands) {
            ui::toast(m.clone());
            tool.msg = m;
            return;
        }
        let live: Vec<(Entity, Vec3, u8)> = prop_q.iter().map(|(e, t, p)| (e, t.translation, p.kind)).collect();
        if let Some(m) = step_history(&mut hist, &mut vw.0, shift, &live, &prop_assets, &mut commands) {
            // the toast names the step (the arch tool's aim line takes tool.msg this frame)
            let st = if shift { hist.undo.last() } else { hist.redo.last() };
            ui::toast(format!("{}: {}", if shift { "Redid" } else { "Undid" }, st.map(|s| s.label.as_str()).unwrap_or("a change")));
            tool.msg = m;
        } else {
            ui::toast(if shift { "Nothing to redo" } else { "Nothing to undo" });
        }
    }
}

/// Undoes (or with `redo`, redoes) one step: its voxels swap back and the props it spawned
/// go away (or come back). `live` = placed props now (entity, position, kind).
fn step_history(hist: &mut History, w: &mut voxel::World, redo: bool, live: &[(Entity, Vec3, u8)], pa: &props::PropAssets, commands: &mut Commands) -> Option<String> {
    let (from, to) = if redo { (&mut hist.redo, &mut hist.undo) } else { (&mut hist.undo, &mut hist.redo) };
    let mut step = from.pop()?;
    let mut back = stamp::Edit::new();
    for (p, v) in std::mem::take(&mut step.edit).into_iter().rev() {
        back.push((p, w.set(p, v)));
    }
    let mut gone: Vec<Entity> = Vec::new();
    for &(k, p, y) in &step.props {
        if redo {
            props::spawn(commands, pa, k, p, y);
        } else if let Some(&(e, _, _)) = live.iter().find(|(e, t, kind)| *kind == k && t.distance(p) < 0.05 && !gone.contains(e)) {
            gone.push(e);
            commands.entity(e).despawn();
        }
    }
    let msg = format!("{} #{} {} ({} voxels, {} props)", if redo { "redo" } else { "undo" }, step.id, step.label, back.len(), step.props.len());
    overlay::swap(commands, &step.overlay, redo);
    arch::swap(commands, &step.arch, &step.arch_del, redo);
    if let Some(d) = &step.craft {
        mesher::craft::swap(d, redo, w);
    }
    step.edit = back;
    to.push(step);
    Some(msg)
}

/// What the hand's box keys do to the boxed area (see `area_step`).
#[derive(Clone, Copy)]
enum AreaOp {
    /// 90 degree turns about the box's base centre: 1 = R, 3 = Shift+R
    Turn(u8),
    /// M: mirrored across the box's x middle
    Mirror,
    /// T: resized by a factor about the base centre (nearest-neighbour)
    Scale(f32),
}

/// The low corner of a box of `nd` voxels on the base of [lo, hi], round the same centre (a
/// half voxel rounds down).
fn area_lo(lo: IVec3, hi: IVec3, nd: IVec3) -> IVec3 {
    let d = hi - lo + IVec3::ONE;
    IVec3::new((lo.x * 2 + d.x - nd.x).div_euclid(2), lo.y, (lo.z * 2 + d.z - nd.z).div_euclid(2))
}

/// Turns, mirrors or scales the boxed area [lo, hi] about its base centre: the blocks are cut
/// and pasted transformed (the Paste tool's blueprint code: `scaled` for a scale) and the
/// details whose middle is in the box go with them (`arch::placed` / `arch::scaled_pieces`).
/// Returns the undo step (voxels already written; the caller despawns `arch_del` and spawns
/// `arch`), the new box and a message.
fn area_step<'a>(w: &mut voxel::World, pieces: impl Iterator<Item = (&'a arch::Piece, &'a arch::PieceBounds)>, lo: IVec3, hi: IVec3, op: AreaOp) -> Result<(Step, (IVec3, IVec3), String), String> {
    let bp = blueprint::Blueprint::copy(w, lo, hi);
    let (src, rot, mirror) = match op {
        AreaOp::Scale(f) => (bp.scaled(f), 0, false),
        AreaOp::Turn(r) => (bp.clone(), r, false),
        AreaOp::Mirror => (bp.clone(), 0, true),
    };
    let nd = src.rotated_dims(rot);
    if nd.x as i64 * nd.y as i64 * nd.z as i64 > 8_000_000 {
        return Err(format!("too big: {} x {} x {} voxels (8 million at most)", nd.x, nd.y, nd.z));
    }
    let nlo = area_lo(lo, hi, nd);
    let (lo_m, hi_m) = (lo.as_vec3() * VOXEL, (hi + IVec3::ONE).as_vec3() * VOXEL);
    let rel = arch::grab(pieces, lo_m, hi_m);
    let old: Vec<arch::Piece> = rel
        .iter()
        .cloned()
        .map(|mut p| {
            for v in &mut p.pts {
                *v += lo_m;
            }
            p
        })
        .collect();
    let mut ed = stamp::Edit::new();
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let p = IVec3::new(x, y, z);
                if w.get(p).den > 0 {
                    ed.push((p, w.set(p, voxel::AIR)));
                }
            }
        }
    }
    let cut = ed.len();
    ed.extend(src.paste(w, nlo, rot, mirror));
    let (new, clamped) = match op {
        AreaOp::Scale(f) => arch::scaled_pieces(&old, lo_m, nlo.as_vec3() * VOXEL, nd.as_vec3() / bp.dims.as_vec3(), f),
        _ => (arch::placed(&rel, bp.dims, nlo, rot, mirror), 0),
    };
    let label = match op {
        AreaOp::Scale(f) => format!("Scale area x{f:.2}"),
        AreaOp::Turn(1) => "Turn area 90 deg".to_string(),
        AreaOp::Turn(_) => "Turn area -90 deg".to_string(),
        AreaOp::Mirror => "Mirror area".to_string(),
    };
    let s = nd.as_vec3() * VOXEL;
    let note = if clamped > 0 { format!(", {clamped} detail size(s) clamped to {:.0}-{:.0}%", arch::SCALE_MIN * 100.0, arch::SCALE_MAX * 100.0) } else { String::new() };
    let msg = format!("{label}: {cut} blocks, {} details, now {:.1} x {:.1} x {:.1} m{note} - Y undoes", new.len(), s.x, s.y, s.z);
    let step = Step { arch: new, arch_del: old, ..Step::labeled(ed, label) };
    Ok((step, (nlo, nlo + nd - IVec3::ONE), msg))
}

/// Carries out what the Changes panel asked for: fly to a change (keeping the view
/// direction, 10 m back and 5 m up), or undo back past one.
#[allow(clippy::too_many_arguments)]
fn panel_requests(
    mut ps: ResMut<panel::PanelState>,
    mut hist: ResMut<History>,
    mut vw: ResMut<Vw>,
    mut pq: Query<(&mut Transform, &mut Player), Without<CamRig>>,
    cam: Query<&Transform, (With<CamRig>, Without<Player>)>,
    prop_q: Query<(Entity, &Transform, &props::Prop), (Without<Player>, Without<CamRig>)>,
    prop_assets: Res<props::PropAssets>,
    mut tool: ResMut<Tool>,
    mut commands: Commands,
) {
    if let Some(c) = ps.go.take() {
        if let (Ok((mut t, mut p)), Ok(ct)) = (pq.single_mut(), cam.single()) {
            let f = ct.forward().as_vec3();
            let flat = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
            p.mode = Move::Fly;
            p.vel = Vec3::ZERO;
            t.translation = c - flat * 10.0 + Vec3::Y * 5.0;
            tool.msg = format!("flew to {:.0}, {:.0}, {:.0}", c.x, c.y, c.z);
            ui::toast(tool.msg.clone());
        }
    }
    if let Some(id) = ps.undo_to.take() {
        let live: Vec<(Entity, Vec3, u8)> = prop_q.iter().map(|(e, t, p)| (e, t.translation, p.kind)).collect();
        let mut n = 0;
        while hist.undo.iter().any(|s| s.id == id) && n < 1000 {
            if step_history(&mut hist, &mut vw.0, false, &live, &prop_assets, &mut commands).is_none() {
                break;
            }
            n += 1;
        }
        tool.msg = format!("undid {n} change(s) back to before #{id} (Shift+Y redoes)");
        ui::toast(tool.msg.clone());
    }
}

#[allow(clippy::too_many_arguments)]
fn move_player(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    motion: Res<AccumulatedMouseMotion>,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
    win: Single<&Window, With<PrimaryWindow>>,
    vw: Res<Vw>,
    mut tool: ResMut<Tool>,
    mut rig: Query<&mut CamRig>,
    mut pq: Query<(&mut Transform, &mut Player, &mut Visibility)>,
    wtr: Res<Wtr>,
    mut sp: ResMut<Splashes>,
    mut was_wet: Local<bool>,
    arch_cols: Query<&arch::PieceCollider>,
    arch_floors: Query<&arch::PieceFloor>,
    mut wade_t: Local<f32>,
    (ps, nav, mouse, session, mason_res): (Res<panel::PanelState>, Res<Nav>, Res<ButtonInput<MouseButton>>, Res<runtime::Session>, Option<Res<mason::Mason>>),
) {
    let (Ok(mut rig), Ok((mut tf, mut pl, mut vis))) = (rig.single_mut(), pq.single_mut()) else { return };
    // a game with the Platformer Controller moves the player itself (platformer.rs)
    if platformer::driving() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    // a scripted walk (RPC player.walk) moves the hero with no window focus
    let drive = player::driven(dt);
    if ps.kb || session.paused() || (session.playing() && !grabbed(&cur) && !script::active() && drive.is_none()) {
        return;
    }
    // pointer mode hides the avatar as first person does
    *vis = if tool.first_person || pointer_on(&tool) { Visibility::Hidden } else { Visibility::Visible };
    // mouse look only with the mouse captured (pointer mode orbits with the middle button)
    // (in pointer mode only the right-button fly looks: the other drags pan, orbit or dolly)
    let nav_look = !pointer_on(&tool) || (nav.looking() && !mouse.pressed(MouseButton::Middle));
    if (cur.grab_mode != CursorGrabMode::None || script::grabbed()) && !tool.picker && nav_look && !side::on() {
        rig.yaw -= motion.delta.x * 0.0025;
        rig.pitch = (rig.pitch - motion.delta.y * 0.0025).clamp(-1.45, 1.45);
    }
    if tool.picker || !(win.focused || script::active()) || tool.map_mode {
        if tool.map_mode && tool.map_center == Vec2::ZERO {
            tool.map_center = tf.translation.xz();
        }
        return;
    }
    tool.map_center = Vec2::ZERO;
    if !session.playing() && keys.just_pressed(KeyCode::KeyF) {
        pl.mode = if pl.mode == Move::Walk { Move::Fly } else { Move::Walk };
        pl.vel = Vec3::ZERO;
        tool.msg = format!("{:?} mode", pl.mode);
    }
    if !session.playing() && keys.just_pressed(KeyCode::KeyN) {
        pl.mode = if pl.mode == Move::Noclip { Move::Fly } else { Move::Noclip };
        tool.msg = format!("{:?} mode", pl.mode);
    }
    let fwd = Vec3::new(-rig.yaw.sin(), 0.0, -rig.yaw.cos());
    let right = Vec3::new(rig.yaw.cos(), 0.0, -rig.yaw.sin());
    // Ctrl is the command modifier (Ctrl+D duplicate, Ctrl+C / X / S in the select tool,
    // Ctrl+wheel): nothing moves with it, so the movement keys stand down while it is held
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    let axis = |a: KeyCode, b: KeyCode| if ctrl { 0.0 } else { keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32 };
    let wish = (fwd * axis(KeyCode::KeyW, KeyCode::KeyS) + right * axis(KeyCode::KeyD, KeyCode::KeyA)).normalize_or_zero();
    let wish = drive.unwrap_or(wish);
    let fast = keys.pressed(KeyCode::ShiftLeft);
    let mut center = tf.translation + Vec3::Y * player::HALF.y;
    // Mason: the hero collides with the fused solid near him (player.rs)
    player::set_mason(mason_res.as_ref().map(|m| m.near(center, 4.0)).unwrap_or_default());
    let cell = (center / VOXEL).floor().as_ivec3();
    let feet_cell = ((center - Vec3::Y * 0.8) / VOXEL).floor().as_ivec3();
    let wet = wtr.0.get(cell) > 60 || wtr.0.get(feet_cell) > 120;
    // water surface above the feet, for splash placement
    let mut surf = feet_cell;
    while wtr.0.get(surf + IVec3::Y) > 0 && surf.y < feet_cell.y + 8 {
        surf += IVec3::Y;
    }
    let surf_y = (surf.y as f32 + wtr.0.get(surf) as f32 / 255.0) * VOXEL;
    if wet != *was_wet {
        let hard = (pl.vel.y.abs() / 8.0).clamp(0.3, 1.0);
        sp.burst(Vec3::new(center.x, surf_y, center.z), hard, (18.0 + 40.0 * hard) as usize);
    }
    *was_wet = wet;
    *wade_t -= dt;
    if wet && wish != Vec3::ZERO && *wade_t <= 0.0 {
        sp.burst(Vec3::new(center.x, surf_y, center.z) + wish * 0.3, 0.22, 4);
        *wade_t = 0.12;
    }
    // side view: A / D along the layers, W / S up and down (walking: A / D only)
    let wish = if !side::on() {
        wish
    } else if pl.mode == Move::Walk {
        Vec3::X * axis(KeyCode::KeyD, KeyCode::KeyA)
    } else {
        Vec3::new(axis(KeyCode::KeyD, KeyCode::KeyA), axis(KeyCode::KeyW, KeyCode::KeyS), 0.0)
    };
    match pl.mode {
        Move::Fly | Move::Noclip => {
            let pointer = pointer_on(&tool);
            let speed = if pointer { nav.speed * if fast { 3.0 } else { 1.0 } } else if fast { 28.0 } else { 9.0 };
            let vert = axis(KeyCode::Space, KeyCode::KeyC) + if pointer && nav.rmb && !ctrl { nav.up } else { 0.0 };
            // the right-button fly goes where you look (Unreal); otherwise level
            let wish = if pointer && nav.rmb {
                let rot = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0);
                (rot * Vec3::NEG_Z * axis(KeyCode::KeyW, KeyCode::KeyS) + rot * Vec3::X * axis(KeyCode::KeyD, KeyCode::KeyA)).normalize_or_zero()
            } else {
                wish
            };
            let delta = (wish + Vec3::Y * vert).normalize_or_zero() * speed * dt;
            if pl.mode == Move::Noclip {
                center += delta;
            } else {
                player::move_and_collide(&vw.0, &mut center, delta, false);
            }
        }
        Move::Walk => {
            let before = center;
            let speed = if fast { 9.0 } else { 5.0 } * if wet { 0.55 } else { 1.0 };
            pl.vel.x = wish.x * speed;
            pl.vel.z = wish.z * speed;
            if wet {
                // swimming: light gravity, Space strokes upward
                pl.vel.y += player::GRAVITY * 0.2 * dt;
                if keys.pressed(KeyCode::Space) {
                    pl.vel.y = pl.vel.y.max(2.6);
                }
                pl.vel.y = pl.vel.y.max(-2.2);
            } else {
                pl.vel.y += player::GRAVITY * dt;
            }
            // architecture decks, bridges, balconies and steps carry the player too
            let on_deck = arch::floor_under(arch_floors.iter().flat_map(|f| f.0.iter()), center - Vec3::Y * 0.06, player::HALF).is_some();
            let grounded_before = player::collides(&vw.0, center - Vec3::Y * 0.05) || on_deck || (side::on() && sprites::standing(center, player::HALF));
            if grounded_before && keys.just_pressed(KeyCode::Space) {
                pl.vel.y = player::JUMP_V;
            }
            let (grounded, ceiling) = player::move_and_collide(&vw.0, &mut center, pl.vel * dt, true);
            if (grounded && pl.vel.y < 0.0) || (ceiling && pl.vel.y > 0.0) {
                pl.vel.y = 0.0;
            }
            if pl.vel.y <= 0.0 {
                if let Some(top) = arch::floor_under(arch_floors.iter().flat_map(|f| f.0.iter()), center, player::HALF) {
                    center.y = center.y.max(top + player::HALF.y);
                    pl.vel.y = 0.0;
                }
            }
            // side view: solid sprite cards on the play plane carry and stop the player too
            if side::on() {
                center.z = side::play_z();
                let stood = sprites::collide(&mut center, &mut pl.vel, before, player::HALF) || grounded;
                if let Some(back) = sprites::safe_spot(center, stood) {
                    center = back;
                    pl.vel = Vec3::ZERO;
                }
            }
        }
    }
    if side::on() && pl.mode == Move::Walk {
        center.z = side::play_z();
    }
    if pl.mode != Move::Noclip {
        // architecture pieces (columns, fences, parapets, furniture) stop the player too
        arch::push_out(arch_cols.iter().flat_map(|c| c.0.iter()), &mut center, player::HALF);
    }
    tf.translation = center - Vec3::Y * player::HALF.y;
    if tool.first_person {
        pl.body_yaw = rig.yaw;
    } else if wish != Vec3::ZERO {
        let target = (-wish.x).atan2(-wish.z);
        let mut d = target - pl.body_yaw;
        d = (d + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        pl.body_yaw += d * (12.0 * dt).min(1.0);
    }
    tf.rotation = Quat::from_rotation_y(pl.body_yaw);
}

fn camera_follow(
    keys: Res<ButtonInput<KeyCode>>,
    wheel: Res<Wheel>,
    vw: Res<Vw>,
    mut tool: ResMut<Tool>,
    time: Res<Time>,
    pq: Query<&Transform, (With<Player>, Without<CamRig>)>,
    mut cq: Query<(&mut Transform, &mut CamRig)>,
    mut mapv: ResMut<MapView>,
) {
    let (Ok(ptf), Ok((mut tf, mut rig))) = (pq.single(), cq.single_mut()) else { return };
    if platformer::driving() && !tool.map_mode {
        return;
    }
    if tool.map_mode {
        // bird's-eye: the camera looks down at the map's centre from `map_height` above the
        // ground, turned and tilted by `MapView` (pointer_nav orbits, pans and zooms it)
        if wheel.steps != 0 {
            tool.map_height = (tool.map_height * (1.0 - wheel.steps as f32 * 0.12)).clamp(25.0, 2600.0);
        }
        let axis = |a: KeyCode, b: KeyCode| keys.pressed(a) as i32 as f32 - keys.pressed(b) as i32 as f32;
        let turn = Quat::from_rotation_y(mapv.yaw);
        let pan = turn * Vec3::new(axis(KeyCode::KeyD, KeyCode::KeyA), 0.0, axis(KeyCode::KeyS, KeyCode::KeyW)) * tool.map_height * 0.8 * time.delta_secs();
        let c = if tool.map_center == Vec2::ZERO { ptf.translation.xz() } else { tool.map_center } + Vec2::new(pan.x, pan.z);
        tool.map_center = c;
        // the ground under the centre, read again once it moves 2 m and eased so the view
        // glides over roofs instead of jumping
        if mapv.gc.distance(c) > 2.0 {
            mapv.gc = c;
            mapv.goal = vw.0.raycast(Vec3::new(c.x, 1500.0, c.y), Vec3::NEG_Y, 3000.0).map_or(20.0, |(h, _)| (h.y as f32 + 1.0) * VOXEL);
        }
        let k = 1.0 - (-5.0 * time.delta_secs()).exp();
        mapv.gy = if mapv.gy.is_nan() { mapv.goal } else { mapv.gy + (mapv.goal - mapv.gy) * k };
        let target = Vec3::new(c.x, mapv.gy, c.y);
        let tilt = mapv.tilt.clamp(0.02, 1.3);
        *tf = Transform::from_translation(target + turn * Vec3::new(0.0, tilt.cos(), tilt.sin()) * tool.map_height).looking_at(target, Vec3::Y);
        return;
    }
    if keys.pressed(KeyCode::ShiftLeft) && wheel.steps != 0 && !tool.picker {
        rig.dist = (rig.dist - wheel.steps as f32 * 0.8).clamp(1.5, 20.0);
    }
    let rot = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0);
    tf.rotation = rot;
    let head = ptf.translation + Vec3::Y * 1.62;
    if side::on() && !pointer_on(&tool) {
        // side-scroller: the camera keeps square to the play plane, easing after the player
        if wheel.steps != 0 && !tool.picker {
            side::zoom(wheel.steps);
        }
        let goal = Vec3::new(head.x, head.y + 0.8, side::play_z() + side::dist());
        let k = 1.0 - (-8.0 * time.delta_secs()).exp();
        tf.translation = if tf.translation.distance(goal) > 40.0 { goal } else { tf.translation.lerp(goal, k) };
        tf.rotation = Quat::IDENTITY;
        return;
    }
    if tool.first_person || pointer_on(&tool) {
        tf.translation = head;
        return;
    }
    let pivot = head + rot * Vec3::X * 0.55;
    let back = rot * Vec3::Z;
    let mut dist = rig.dist;
    if let Some((hit, _)) = vw.0.raycast(pivot, back, rig.dist) {
        let hp = (hit.as_vec3() + 0.5) * VOXEL;
        dist = ((hp - pivot).dot(back) - 0.6).clamp(0.3, rig.dist);
    }
    tf.translation = pivot + back * dist;
}

fn ghost_mesh(vox: &[IVec3]) -> Mesh {
    let set: HashSet<IVec3> = vox.iter().copied().collect();
    let (mut pos, mut nrm, mut idx) = (Vec::new(), Vec::new(), Vec::new());
    for &v in vox {
        for (d, (u, w)) in [
            (IVec3::X, (1, 2)), (IVec3::NEG_X, (1, 2)), (IVec3::Y, (2, 0)),
            (IVec3::NEG_Y, (2, 0)), (IVec3::Z, (0, 1)), (IVec3::NEG_Z, (0, 1)),
        ] {
            if set.contains(&(v + d)) {
                continue;
            }
            let ax = if d.x != 0 { 0 } else if d.y != 0 { 1 } else { 2 };
            let pos_side = d[ax] > 0;
            let start = pos.len() as u32;
            for (cu, cw) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let mut c = v.as_vec3();
                c[ax] += if pos_side { 1.0 } else { 0.0 };
                c[u] += cu as f32;
                c[w] += cw as f32;
                pos.push((c * VOXEL).to_array());
                nrm.push(d.as_vec3().to_array());
            }
            let t: [u32; 6] = if pos_side { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
            idx.extend(t.iter().map(|i| start + i));
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_indices(Indices::U32(idx))
}

fn shift_offset(fwd: Vec3, steps: i32, unit: i32) -> IVec3 {
    if steps == 0 {
        return IVec3::ZERO;
    }
    let d = if fwd.x.abs() > fwd.z.abs() { IVec3::new(fwd.x.signum() as i32, 0, 0) } else { IVec3::new(0, 0, fwd.z.signum() as i32) };
    d * steps * unit
}

#[derive(bevy::ecs::system::SystemParam)]
struct Fluids<'w> {
    wtr: ResMut<'w, Wtr>,
    sp: ResMut<'w, Splashes>,
    clip: ResMut<'w, Clip>,
    ruin: ResMut<'w, ruin_bridge::RuinTool>,
    ov: ResMut<'w, overlay::Overlays>,
}

#[derive(bevy::ecs::system::SystemParam)]
struct Props<'w, 's> {
    pawns: Query<'w, 's, (Entity, &'static Transform), (With<Pawn>, Without<Player>, Without<CamRig>, Without<Ghost>)>,
    lights: Query<'w, 's, (Entity, &'static Transform), (With<lights::LightProp>, Without<Player>, Without<CamRig>, Without<Ghost>)>,
    la: Res<'w, lights::LightAssets>,
    marks: Query<'w, 's, (Entity, &'static Transform, &'static markers::Marker), (Without<Player>, Without<CamRig>, Without<Ghost>)>,
    ma: Res<'w, markers::MarkerAssets>,
    items: Query<'w, 's, (Entity, &'static Transform), (With<props::Prop>, Without<Player>, Without<CamRig>, Without<Ghost>)>,
    pa: Res<'w, props::PropAssets>,
    fog: fog::FogCtx<'w, 's>,
    arch: arch::ArchCtx<'w, 's>,
    gtool: ResMut<'w, structures::GenTool>,
    prefabs: ResMut<'w, prefabs::Prefabs>,
    site: ResMut<'w, site::SiteTool>,
    /// live fires (fire.rs): the FIRE row's size, the wind, the placed fires
    ft: ResMut<'w, fire::FireTool>,
    /// a curtain wall's clicked points (curtain.rs)
    curtain: ResMut<'w, curtain::CurtainTool>,
    wind: ResMut<'w, fire::Wind>,
    fires: Query<'w, 's, (Entity, &'static Transform, &'static fire::Fire), (Without<Player>, Without<CamRig>, Without<Ghost>)>,
}

/// Placed objects for level save / load.
#[derive(bevy::ecs::system::SystemParam)]
struct Placed<'w, 's> {
    pawns: Query<'w, 's, (Entity, &'static Transform), With<Pawn>>,
    lq: Query<'w, 's, (Entity, &'static Transform, &'static lights::LightProp)>,
    la: Res<'w, lights::LightAssets>,
    mq: Query<'w, 's, (Entity, &'static Transform, &'static markers::Marker)>,
    ma: Res<'w, markers::MarkerAssets>,
    pq: Query<'w, 's, (Entity, &'static Transform, &'static props::Prop)>,
    pa: Res<'w, props::PropAssets>,
    fog: fog::FogCtx<'w, 's>,
    arch: Query<'w, 's, (Entity, &'static arch::Piece)>,
    /// a piece held by the ARCH move tool is saved where it was (F9 drops the grab)
    at: ResMut<'w, arch::ArchTool>,
    fires: Query<'w, 's, (Entity, &'static Transform, &'static fire::Fire)>,
    wind: ResMut<'w, fire::Wind>,
}

/// Props placed by the shots demo.
#[derive(Resource, Default)]
struct DemoProps(Vec<(u8, Vec3, f32)>);

/// Debug A/B for shots: `WP_HIDE=props,markers,arch,overlay` hides those objects (chunk
/// meshes and LOD tiles are handled in streaming.rs).
#[allow(clippy::type_complexity)]
fn debug_hide_objects(
    mut names: Local<Option<String>>,
    mut q: Query<(&mut Visibility, Has<props::Prop>, Has<markers::Marker>, Has<arch::Piece>, Has<overlay::ShellOf>), Or<(With<props::Prop>, With<markers::Marker>, With<arch::Piece>, With<overlay::ShellOf>)>>,
) {
    let h = names.get_or_insert_with(|| std::env::var("WP_HIDE").unwrap_or_default());
    if h.is_empty() {
        return;
    }
    let on = |n: &str| h.split(',').any(|t| t.trim() == n);
    for (mut v, pr, mk, ap, sh) in &mut q {
        if (pr && on("props")) || (mk && on("markers")) || (ap && on("arch")) || (sh && on("overlay")) {
            *v = Visibility::Hidden;
        }
    }
}

fn place_demo_props(demo: Option<Res<DemoProps>>, pa: Res<props::PropAssets>, mut commands: Commands) {
    let Some(demo) = demo else { return };
    for &(k, p, y) in &demo.0 {
        props::spawn(&mut commands, &pa, k, p, y);
    }
}

/// Markers placed by the shots demo.
#[derive(Resource, Default)]
struct DemoMarkers(Vec<(u8, Vec3)>);

fn place_demo_markers(demo: Option<Res<DemoMarkers>>, ma: Res<markers::MarkerAssets>, mut commands: Commands) {
    let Some(demo) = demo else { return };
    for &(k, p) in &demo.0 {
        markers::spawn(&mut commands, &ma, k, p);
    }
}

/// Lights placed by the shots demo (inserted by setup, spawned once light assets exist).
#[derive(Resource, Default)]
struct DemoLights(Vec<(lights::LightKind, Vec3, Vec3)>);

fn place_demo_lights(demo: Option<Res<DemoLights>>, la: Res<lights::LightAssets>, mut commands: Commands) {
    let Some(demo) = demo else { return };
    for &(k, p, n) in &demo.0 {
        lights::spawn(&mut commands, &la, k, p, n);
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Inp<'w> {
    time: Res<'w, Time>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    wheel: Res<'w, Wheel>,
    ps: Res<'w, panel::PanelState>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn interact(
    inp: Inp,
    mut fl: Fluids,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
    cat: Res<Catalogue>,
    cam: Query<&Transform, (With<CamRig>, Without<Ghost>)>,
    mut pq: Query<&mut Transform, (With<Player>, Without<CamRig>, Without<Ghost>)>,
    mut ghost: Query<(&mut Transform, &mut Visibility, &mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &mut Ghost), Without<Player>>,
    mut props: Props,
    mut tool: ResMut<Tool>,
    mut vw: ResMut<Vw>,
    mut hist: ResMut<History>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut smats: ResMut<Assets<StandardMaterial>>,
    mats: Res<Mats>,
    mut commands: Commands,
    mut gizmos: Gizmos,
) {
    let (Ok(ctf), Ok(mut ptf), Ok((mut gtf, mut gvis, mut gmesh, mut gmat, mut g))) = (cam.single(), pq.single_mut(), ghost.single_mut()) else {
        return;
    };
    let (time, mouse, keys) = (&inp.time, &inp.mouse, &inp.keys);
    *gvis = Visibility::Hidden;
    if tool.picker || !tool.show_ui || tool.sky_mode {
        tool.drag = None;
        return;
    }
    // a sprite stamp in hand (side view) takes the clicks
    if sprites::armed() {
        tool.drag = None;
        return;
    }
    let player_center = ptf.translation + Vec3::Y * player::HALF.y;
    // pointer mode aims along the pointer's ray, as far as the eye can see
    let fwd = tool.aim.unwrap_or(ctf.forward().as_vec3());
    // the bird's-eye map reaches anything in view
    // structures are big (a 90 m crag, a keep): they place as far as pointer mode reaches
    let far = tool.aim.is_some() || (!tool.hand && tool.entry(&cat).kind == Kind::Gen);
    let reach = if tool.map_mode { 8000.0 } else { (ctf.translation - player_center).length() + if far { 400.0 } else { BUILD_REACH_M } };
    // ---- P with the hand out: Push/Pull a flat block face (SketchUp's P). A press on a face
    // takes its flat region (`stamp::face_region`); dragging along the face's normal sets the
    // distance, shown as a ghost (green out, red in) and in metres; letting go, a second click
    // or a typed distance + Enter applies it as one undo step; RMB / Esc cancel. It runs before
    // the hit test: a pull may aim past the blocks into the sky.
    if tool.hand && tool.push && !inp.ps.kb {
        let m_ok = grabbed(&cur);
        let press = m_ok && mouse.just_pressed(MouseButton::Left);
        let cancel = keys.just_pressed(KeyCode::Escape) || (m_ok && mouse.just_pressed(MouseButton::Right));
        let Some(mut pp) = tool.pushing.take() else {
            if cancel {
                tool.push = false;
                tool.msg = "Push/Pull off - the hand again (P: Push/Pull)".into();
                return;
            }
            let face = vw.0.raycast(ctf.translation, fwd, reach).filter(|(h, nn)| vw.0.get(*h).solid() && !vw.0.get(*h + *nn).solid());
            let Some((h, nn)) = face else {
                tool.msg = ui::live("PUSH/PULL: aim at a block face (P / Esc: the hand)".into());
                return;
            };
            let nf = nn.as_vec3();
            let c = (h.as_vec3() + Vec3::splat(0.5) + nf * 0.5) * VOXEL;
            gizmos.cube(Transform::from_translation(c).with_scale((Vec3::ONE - nf.abs()) * VOXEL + nf.abs() * 0.02), Color::srgb(1.0, 0.85, 0.25));
            if press {
                let faces = stamp::face_region(&vw.0, h, nn, stamp::FACE_CAP);
                let (lo, hi) = faces.iter().fold((h, h), |(a, b), f| (a.min(*f), b.max(*f)));
                // the drag is measured from where the ray met the face (no jump on the press)
                let dn = nf.dot(fwd);
                let p0 = if dn.abs() > 1e-4 { ctf.translation + fwd * (nf.dot(c - ctf.translation) / dn) } else { c };
                tool.msg = format!("push / pull {} faces: drag along the face, or let go and type a distance + Enter", faces.len());
                tool.pushing = Some(PushPull { faces, n: nn, p0, lo, hi, k: 0, typed: String::new(), tdir: 1, held: true, shown: 0, o: IVec3::ZERO });
                g.key = (Shape::Cube, i32::MIN, 0);
            } else {
                tool.msg = ui::live("PUSH/PULL: press on a block face and drag it out or in (P / Esc: the hand)".into());
            }
            return;
        };
        let nf = pp.n.as_vec3();
        // the distance: the point of the face's normal line nearest the aim ray (not while the
        // ray runs within ~10 deg of the normal, where it says nothing)
        let w0 = pp.p0 - ctf.translation;
        let b = nf.dot(fwd);
        if 1.0 - b * b > 0.03 {
            let s = (b * fwd.dot(w0) - nf.dot(w0)) / (1.0 - b * b);
            pp.k = ((s / VOXEL).round() as i32).clamp(-PUSH_MAX, PUSH_MAX);
        }
        let fresh = pp.typed.is_empty();
        for (key, ch) in VCB_KEYS {
            if keys.just_pressed(key) && pp.typed.len() < 8 {
                pp.typed.push(ch);
            }
        }
        if (keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract)) && pp.typed.is_empty() {
            pp.typed.push('-');
        }
        if fresh && !pp.typed.is_empty() {
            pp.tdir = if pp.k < 0 { -1 } else { 1 };
        }
        if keys.just_pressed(KeyCode::Backspace) {
            pp.typed.pop();
        }
        let k = pp.dist();
        let typed = pp.typed.parse::<f32>().is_ok();
        let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
        let release = pp.held && mouse.just_released(MouseButton::Left);
        // what ends it: the distance to apply (0: nothing changes)
        let end = if cancel {
            Some(0)
        } else if enter {
            Some(k)
        } else if release && !typed && pp.k != 0 {
            Some(pp.k)
        } else if press && !pp.held {
            Some(k)
        } else {
            None
        };
        if release {
            pp.held = false;
        }
        if let Some(k) = end {
            *gvis = Visibility::Hidden;
            g.key = (Shape::Cube, i32::MIN, 0);
            if let Some(mut gm) = smats.get_mut(&mats.ghost) {
                gm.base_color = Color::srgba(0.4, 0.9, 1.0, 0.4);
            }
            if k == 0 {
                tool.msg = "push / pull cancelled - nothing changed".into();
                return;
            }
            let ed = stamp::push_pull(&mut vw.0, &pp.faces, pp.n, k);
            for (p, _) in &ed {
                fl.wtr.0.activate_around(*p);
            }
            let m = k as f32 * VOXEL;
            tool.msg = format!("{} faces {} {:.1} m ({} blocks) - Y undoes", pp.faces.len(), if k > 0 { "pulled out" } else { "pushed in" }, m.abs(), ed.len());
            if !ed.is_empty() {
                hist.undo.push(Step::labeled(ed, format!("Push/Pull {m:+.1} m")));
                hist.redo.clear();
            }
            return;
        }
        // the live ghost (rebuilt when the distance changes)
        let gkey = (Shape::Cube, -2_000_000 - k, (pp.lo.x ^ pp.lo.y.wrapping_mul(7) ^ pp.lo.z.wrapping_mul(13)) as u8 ^ (pp.n.x + 2 * pp.n.y + 4 * pp.n.z + 8) as u8);
        if k != 0 && g.key != gkey {
            g.key = gkey;
            let cells: Vec<IVec3> = stamp::push_cells(&vw.0, &pp.faces, pp.n, k).into_iter().map(|c| c.0).collect();
            pp.shown = 0;
            if !cells.is_empty() && cells.len() <= 150_000 {
                pp.shown = cells.len();
                pp.o = cells.iter().fold(IVec3::MAX, |a, c| a.min(*c));
                let rel: Vec<IVec3> = cells.iter().map(|c| *c - pp.o).collect();
                gmesh.0 = meshes.add(ghost_mesh(&rel));
                gmat.0 = mats.ghost.clone();
                if let Some(mut gm) = smats.get_mut(&mats.ghost) {
                    gm.base_color = if k > 0 { Color::srgba(0.45, 1.0, 0.55, 0.45) } else { Color::srgba(1.0, 0.25, 0.2, 0.5) };
                }
            }
        }
        if k != 0 && pp.shown > 0 {
            // pushed in, the ghost sits a hair out of the face so it shows on it
            gtf.translation = pp.o.as_vec3() * VOXEL + if k < 0 { nf * 0.03 } else { Vec3::ZERO };
            *gvis = Visibility::Visible;
        }
        // the box it fills or carves, and the distance along the normal
        let (a0, b0) = if k > 0 { (pp.lo + pp.n, pp.hi + pp.n * k) } else if k < 0 { (pp.lo, pp.hi + pp.n * (k + 1)) } else { (pp.lo, pp.hi) };
        let (blo, bhi) = (a0.min(b0), a0.max(b0));
        let (mn, sz) = (blo.as_vec3() * VOXEL, (bhi - blo + IVec3::ONE).as_vec3() * VOXEL);
        let col = if k > 0 { Color::srgb(0.35, 1.0, 0.45) } else if k < 0 { Color::srgb(1.0, 0.3, 0.25) } else { Color::srgb(1.0, 0.85, 0.25) };
        gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), col);
        gizmos.line(pp.p0, pp.p0 + nf * k as f32 * VOXEL, Color::srgb(1.0, 0.85, 0.25));
        let t = if pp.typed.is_empty() { String::new() } else { format!(" [{}]", pp.typed) };
        tool.msg = ui::live(format!("PUSH/PULL {:+.1} m{t} ({} faces): drag along the face or type a distance + Enter; {} applies, RMB / Esc cancel", k as f32 * VOXEL, pp.faces.len(), if pp.held { "letting go" } else { "a click" }));
        tool.pushing = Some(pp);
        return;
    }
    // growing a piece upward aims into the sky: the drag keeps following its upright plane
    // (walls, doors, windows, columns, or Shift on blocks) from its last far corner
    let lifting = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let sky_grow = tool.drag.filter(|d| !d.remove && stretches(d.shape) && (upright(d.shape) || lifting)).map(|d| (d.a1, IVec3::Y));
    // side view: blocks near the active depth layer, else the layer's plane itself
    let vhit = match side::ray_start(ctf.translation, fwd) {
        Some((o, r)) => vw.0.raycast(o, fwd, r).or(sky_grow).or_else(|| side::plane_hit(ctf.translation, fwd)),
        None => vw.0.raycast(ctf.translation, fwd, reach).or(sky_grow),
    };
    // ---- paint mode (P without the hand): a piece under the cursor, Alt+LMB (the eyedropper)
    // and Shift+LMB (the fill) are texpaint's; plain clicks and drags on blocks paint through
    // the stamp code below (`Op::Tex`)
    if tool.paint && !tool.hand && tool.drag.is_none() && grabbed(&cur) && !inp.ps.kb {
        if let Some(m) = texpaint::clicks(&mut tool, &mut props.arch, &mut vw.0, &mut hist, &mut commands, &mut gizmos, keys, mouse, ctf.translation, fwd, reach, vhit) {
            tool.msg = m;
            return;
        }
    }
    let Some((hit, n)) = vhit else {
        // released while aiming at the sky: drop the drag rather than build somewhere odd
        if !(mouse.pressed(MouseButton::Left) || mouse.pressed(MouseButton::Right)) {
            tool.drag = None;
        }
        return;
    };

    let surface = (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
    if keys.just_pressed(KeyCode::KeyH) && grabbed(&cur) {
        if keys.pressed(KeyCode::ShiftLeft) {
            if let Some((e, _)) = props.pawns.iter().min_by(|a, b| a.1.translation.distance(surface).total_cmp(&b.1.translation.distance(surface))) {
                commands.entity(e).despawn();
            }
        } else {
            let feet = Vec3::new(surface.x, (hit.y + 1) as f32 * VOXEL, surface.z);
            let yaw = (ctf.translation.x - feet.x).atan2(ctf.translation.z - feet.z) + std::f32::consts::PI;
            spawn_human(&mut commands, &mats.pawn_mesh, mats.pawn_mat.clone(), (Transform::from_translation(feet).with_rotation(Quat::from_rotation_y(yaw)), Pawn));
        }
    }

    // the HAND works through the Select tool's box code (and arch::aim for the pieces)
    let sel_entry = cat.0.iter().flat_map(|r| r.entries.iter()).find(|x| x.kind == Kind::Select);
    let e = match sel_entry {
        Some(s) if tool.hand => s,
        _ => tool.entry(&cat),
    };
    // paint mode: a tool that paints nothing itself (pieces, props, brushes...) paints like the
    // one-voxel block (its click, box drag and RMB remove)
    let e = if tool.paint && !tool.hand && !matches!(e.kind, Kind::Build | Kind::Roof | Kind::Terrain) {
        cat.0.iter().flat_map(|r| r.entries.iter()).find(|x| x.kind == Kind::Build && x.shape == Shape::Cube && x.size == 1).unwrap_or(e)
    } else {
        e
    };
    // ---- inference (snap.rs): SketchUp's point under the cursor (endpoints, midpoints, edges,
    // centres, faces, axes from a drag's start) for the voxel drags, structures, piece runs and
    // floor pieces; X (snap off) turns it off
    let infer = tool.snap
        && !tool.hand
        && !tool.paint
        && !inp.ps.kb
        && props.arch.tool.moving.is_none()
        && match e.kind {
            Kind::Build | Kind::Roof | Kind::Terrain | Kind::Gen => true,
            Kind::Arch => arch::def(e.name).is_some_and(|d| matches!(d.mode, arch::Mode::Floor | arch::Mode::Line | arch::Mode::Level | arch::Mode::Ground | arch::Mode::Deck)),
            _ => false,
        };
    let raw_aim = snap::face_hit(ctf.translation, fwd, hit, n);
    let sp = if infer {
        let dragging = tool.drag.is_some() || props.gtool.start.is_some() || props.arch.tool.drag.is_some() || !props.curtain.pts.is_empty();
        let s = snap::frame(&vw.0, props.arch.pieces.iter(), ctf.translation, fwd, hit, n, keys, time.elapsed_secs_f64(), dragging);
        snap::draw(&mut gizmos, &s, ctf.translation, fwd);
        Some(s)
    } else {
        snap::off();
        None
    };
    if e.kind != Kind::Arch && !tool.hand && props.arch.tool.moving.is_some() {
        // another tool picked while an ARCH piece is held: it goes back where it was
        let _ = arch::cancel_move(&mut props.arch.tool, &mut commands);
    }
    if e.kind != Kind::Arch && !tool.hand && props.arch.tool.rotating.is_some() {
        let _ = arch::cancel_rotate(&mut props.arch.tool, &mut commands);
    }
    if e.kind == Kind::Arch {
        *gvis = Visibility::Hidden;
        tool.drag = None;
        // a free cursor (clicking the panel) never places or removes a piece, and a text box
        // that has the keyboard keeps E, comma, period and T for itself
        let (no_mouse, no_keys) = (ButtonInput::<MouseButton>::default(), ButtonInput::<KeyCode>::default());
        let mouse: &ButtonInput<MouseButton> = if grabbed(&cur) {
            mouse
        } else {
            props.arch.tool.drag = None;
            &no_mouse
        };
        let keys: &ButtonInput<KeyCode> = if inp.ps.kb { &no_keys } else { keys };
        // news (the history, the selection or the edit mode changed: placed, removed, selected,
        // held, turned) becomes a toast; the per-frame aim line is a live readout
        let state = |a: &arch::ArchTool, h: &History| (h.undo.len(), h.redo.len(), a.selected.as_ref().map(|s| s.0.id), a.moving.is_some(), a.rotating.as_ref().map(|r| (r.pivot.is_some(), r.arm.is_some(), r.after.is_some())));
        let before = state(&props.arch.tool, &hist);
        if let Some(m) = arch::aim(&mut props.arch, &mut vw.0, &mut commands, &mut gizmos, &mut meshes, &mut hist, e.name, ctf.translation, fwd, hit, n, tool.rot, keys, mouse, time.elapsed_secs_f64(), false) {
            let m = format!("{m}{}{}", snap::note(), if vcb::owner() == vcb::Owner::Arch { vcb::note(vcb::Owner::Arch) } else { String::new() });
            tool.msg = if state(&props.arch.tool, &hist) == before { ui::live(m) } else { m };
        }
        return;
    }
    if tool.drag.is_some() && !matches!(e.kind, Kind::Build | Kind::Roof | Kind::Terrain) {
        tool.drag = None;
    }
    let (shape, size) = (e.shape, e.size);
    let material = tool.material(e);
    let rd = stamp::rotated_dims(shape.dims(size), tool.rot);
    let snap = if tool.snap { size } else { 1 };
    let off = shift_offset(fwd, tool.shift, snap.max(1));
    let build_a = stamp::anchor_for(hit, n, rd, true, snap) + off;
    let rem_a = stamp::anchor_for(hit, n, rd, false, snap) + off;

    let key = (shape, size, tool.rot);
    if g.key != key && tool.drag.is_none() {
        g.key = key;
        gmesh.0 = meshes.add(ghost_mesh(&stamp::footprint(shape, size, tool.rot)));
        gmat.0 = mats.ghost.clone();
    }
    if let Some(mut m) = smats.get_mut(&mats.ghost) {
        let c = voxel::mat(material).map(|d| d.color).unwrap_or([1.0; 3]);
        m.base_color = if tool.paint { Color::srgba(1.0, 0.85, 0.2, 0.45) } else { Color::srgba(c[0] * 1.5, c[1] * 1.5, c[2] * 1.5, 0.55) };
    }
    gtf.translation = (if tool.paint { rem_a } else { build_a }).as_vec3() * VOXEL;
    *gvis = Visibility::Visible;
    let mn = rem_a.as_vec3() * VOXEL;
    let sz = rd.as_vec3() * VOXEL;
    gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), Color::srgba(0.95, 0.3, 0.25, 0.5));

    if !grabbed(&cur) {
        tool.drag = None;
        return;
    }
    let now = time.elapsed_secs();
    let fire = |b: MouseButton, tool: &mut Tool| {
        if mouse.just_pressed(b) {
            tool.next_repeat = now + REPEAT_DELAY;
            true
        } else if mouse.pressed(b) && now >= tool.next_repeat {
            tool.next_repeat = now + REPEAT_RATE;
            true
        } else {
            false
        }
    };
    let (paint, rot) = (tool.paint, tool.rot);
    if e.kind == Kind::Brush {
        // sculpt brushes: hold to apply, one undo step per stroke, RMB = the opposite op
        *gvis = Visibility::Hidden;
        let op = brushes::BrushOp::from_name(e.name).unwrap_or(brushes::BrushOp::Smooth);
        let (r, s) = (tool.brush_r, tool.brush_s);
        let at = surface - n.as_vec3() * (VOXEL * 0.5);
        gizmos.sphere(bevy::math::Isometry3d::from_translation(at), r, Color::srgba(0.45, 0.8, 1.0, 0.9));
        tool.msg = ui::live(format!("{}  r {:.1} m  strength {:.2}  - wheel radius, Alt+wheel strength, Ctrl+wheel material, Shift+LMB (or RMB) opposite", e.name, r, s));
        // Shift + left: the opposite op, as in Unreal's landscape tools (in pointer mode the
        // right button flies)
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let (lmb, rmb) = (mouse.pressed(MouseButton::Left) && !shift, mouse.pressed(MouseButton::Right) || (mouse.pressed(MouseButton::Left) && shift));
        if mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right) {
            hist.undo.push(Step::labeled(Vec::new(), e.name));
            hist.redo.clear();
            tool.stroke = Some((at.y, vw.0.get(hit).mat));
            tool.next_repeat = 0.0;
        }
        if !(lmb || rmb) {
            if tool.stroke.take().is_some() && hist.undo.last().is_some_and(|st| st.edit.is_empty()) {
                hist.undo.pop();
            }
            return;
        }
        let op = if rmb && !lmb { op.opposite() } else { op };
        if now < tool.next_repeat {
            return;
        }
        tool.next_repeat = now + op.interval();
        let (plane_y, from) = tool.stroke.unwrap_or((at.y, 0));
        let ed = brushes::apply(&mut vw.0, op, at, r, s, material, plane_y, from);
        for (p, _) in &ed {
            fl.wtr.0.activate_around(*p);
        }
        if let Some(st) = hist.undo.last_mut() {
            st.edit.extend(ed);
        }
        let mut c = player_center;
        player::unstick(&vw.0, &mut c);
        ptf.translation = c - Vec3::Y * player::HALF.y;
        return;
    }
    if e.kind == Kind::Fog {
        *gvis = Visibility::Hidden;
        let face = (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
        let floor = Vec3::new(face.x, blueprint::surface_m(&vw.0, (face.x / VOXEL).floor() as i32, (face.z / VOXEL).floor() as i32, hit.y + 1), face.z);
        if let Some(m) = fog::aim(&mut props.fog, &mut commands, &mut gizmos, e.name, floor, rot, keys, mouse) {
            tool.msg = ui::live(m);
        }
        return;
    }
    if e.kind == Kind::Prop {
        *gvis = Visibility::Hidden;
        let face = (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
        let pos = Vec3::new(face.x, blueprint::surface_m(&vw.0, (face.x / VOXEL).floor() as i32, (face.z / VOXEL).floor() as i32, hit.y + 1), face.z);
        gizmos.cube(Transform::from_translation(pos + Vec3::Y * 0.5).with_scale(Vec3::splat(1.0)), Color::srgb(0.8, 0.7, 0.5));
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
            let k = props::PROP_KINDS.iter().position(|p| *p == e.name).unwrap_or(0) as u8;
            let jitter = (noise::rnd(hit.x, hit.y, hit.z, 7) - 0.5) * 0.5;
            props::spawn(&mut commands, &props.pa, k, pos, rot as f32 * std::f32::consts::FRAC_PI_2 + jitter);
            tool.msg = format!("{} placed (R turns the next one)", e.name);
        }
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Right) {
            if let Some((ent, t)) = props.items.iter().min_by(|a, b| a.1.translation.distance(pos).total_cmp(&b.1.translation.distance(pos))) {
                if t.translation.distance(pos) < 2.5 {
                    commands.entity(ent).despawn();
                    tool.msg = "prop removed".into();
                }
            }
        }
        return;
    }
    if e.kind == Kind::Ruin {
        // ruin lane: EverAfter ruin toolkit via ruin_bridge. Sphere = brush at the aim; one op per click.
        *gvis = Visibility::Hidden;
        // Ruin Area tools: drag a box / click a structure, one batched run = one undo step (ruin_area)
        fl.ruin.area.on = ruin_area::index(e.name).is_some();
        if fl.ruin.area.on {
            tool.msg = ui::live(ruin_area::aim(&mut fl.ruin, &mut vw.0, &fl.ov, &mut gizmos, e.name, hit, mouse, grabbed(&cur)));
            return;
        }
        let at = (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.45) * VOXEL;
        let (r, s) = (fl.ruin.radius, fl.ruin.strength);
        gizmos.sphere(Isometry3d::from_translation(at), r, Color::srgba(0.95, 0.55, 0.25, 0.8));
        gizmos.sphere(Isometry3d::from_translation(at), 0.12, Color::srgb(1.0, 0.9, 0.6));
        let short = ruin_bridge::RUIN_TOOLS.iter().find(|t| t.0 == e.name).map(|t| t.1).unwrap_or("Ruin");
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
            fl.ruin.clicks += 1;
            let h = (hit.x.wrapping_mul(73856093) ^ hit.y.wrapping_mul(19349663) ^ hit.z.wrapping_mul(83492791)) as u32;
            let seed = h ^ fl.ruin.clicks.wrapping_mul(2654435761);
            if let Some(op) = ruin_bridge::op_for(e.name, at, n.as_vec3(), fwd, ctf.right().as_vec3(), r, s, seed) {
                let a = ruin_bridge::apply_op_ov(&mut vw.0, &mut fl.ov, &op, false);
                fl.ruin.last = ruin_bridge::summary(short, &a);
                let step = ruin_bridge::step_of(a, short);
                if !(step.edit.is_empty() && step.overlay.is_empty() && step.props.is_empty()) {
                    for &(k, p, y) in &step.props {
                        props::spawn(&mut commands, &props.pa, k, p, y);
                    }
                    hist.undo.push(step);
                    hist.redo.clear();
                }
            }
        }
        // overlay lane: RMB with an overlay tool = clean that channel under the brush (own undo step)
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Right) {
            if let Some(d) = ruin_bridge::clean(&mut fl.ov, short, at, r) {
                fl.ruin.last = format!("cleaned {} overlay cells, {} decals", d.cells.len(), d.removed.len());
                hist.undo.push(Step { overlay: d, label: format!("Clean {short}"), ..Default::default() });
                hist.redo.clear();
            }
        }
        tool.msg = ui::live(format!("RUIN {short}: radius {r:.1} m (wheel)  strength {s:.2} (Ctrl+wheel)  LMB apply, RMB clean (overlay tools)   {}", fl.ruin.last));
        return;
    }
    if e.kind == Kind::Marker {
        *gvis = Visibility::Hidden;
        let face = (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
        gizmos.cube(Transform::from_translation(face + Vec3::Y * 1.0).with_scale(Vec3::new(0.3, 2.0, 0.3)), Color::srgb(0.95, 0.8, 0.3));
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
            if let Some(k) = markers::kind_from_name(e.name) {
                markers::spawn(&mut commands, &props.ma, k, Vec3::new(face.x, (hit.y + 1) as f32 * VOXEL, face.z));
                tool.msg = format!("{} marker placed", e.name);
            }
        }
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Right) {
            if let Some((ent, t, m)) = props.marks.iter().min_by(|a, b| a.1.translation.distance(face).total_cmp(&b.1.translation.distance(face))) {
                if t.translation.distance(face) < 4.0 {
                    commands.entity(m.label).despawn();
                    commands.entity(ent).despawn();
                    tool.msg = "marker removed".into();
                }
            }
        }
        return;
    }
    // ---- the FIRE row (fire.rs): click to place a live fire on the face aimed at; [ ] size,
    // N / Shift+N turn the wind, B / Shift+B weaker / stronger; RMB removes the nearest fire
    if let Some(fk) = fire::FireKind::from_name(e.name).filter(|_| e.kind == Kind::Light) {
        *gvis = Visibility::Hidden;
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let face = (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
        let pos = if n.y > 0 { Vec3::new(face.x, (hit.y + 1) as f32 * VOXEL, face.z) } else { face };
        if keys.just_pressed(KeyCode::BracketRight) {
            props.ft.size = (props.ft.size * 1.25).min(8.0);
        }
        if keys.just_pressed(KeyCode::BracketLeft) {
            props.ft.size = (props.ft.size / 1.25).max(0.2);
        }
        if keys.just_pressed(KeyCode::KeyN) {
            props.wind.dir = (props.wind.dir + if shift { -1.0 } else { 1.0 } * std::f32::consts::FRAC_PI_4).rem_euclid(std::f32::consts::TAU);
        }
        if keys.just_pressed(KeyCode::KeyB) {
            props.wind.strength = (props.wind.strength + if shift { 1.0 } else { -1.0 }).clamp(0.0, 12.0);
        }
        let size = props.ft.size;
        gizmos.circle(bevy::math::Isometry3d::new(pos + Vec3::Y * 0.05, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)), (0.35 * size).max(0.15), Color::srgb(1.0, 0.55, 0.2));
        tool.msg = ui::live(format!("{} size {size:.2} - LMB places it, RMB removes the nearest fire | [ ] size | {} (N / B)", e.name, props.wind.describe()));
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
            fire::spawn(&mut commands, fk, pos, size);
            tool.msg = format!("{} placed (size {size:.2})", e.name);
        }
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Right) {
            let near = props.fires.iter().filter(|f| !f.2.attached).min_by(|a, b| a.1.translation.distance(pos).total_cmp(&b.1.translation.distance(pos)));
            if let Some((ent, t, f)) = near.filter(|n| n.1.translation.distance(pos) < 3.5) {
                let _ = t;
                commands.entity(ent).despawn();
                tool.msg = format!("{} removed", f.kind.name());
            }
        }
        return;
    }
    if e.kind == Kind::Light {
        *gvis = Visibility::Hidden;
        let kind = lights::LightKind::from_name(e.name).unwrap_or(lights::LightKind::Torch);
        let wall = n.y == 0 && n != IVec3::ZERO;
        let face = (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
        // wall props mount ~1.7 m above their root, so drop the root below the aim point
        let pos = if wall { face - Vec3::Y * 1.7 } else { Vec3::new(face.x, (hit.y + 1) as f32 * VOXEL, face.z) };
        gizmos.cube(Transform::from_translation(face).with_scale(Vec3::splat(0.3)), Color::srgb(1.0, 0.6, 0.25));
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
            lights::spawn(&mut commands, &props.la, kind, pos, n.as_vec3());
            tool.msg = format!("{} placed", e.name);
        }
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Right) {
            if let Some((ent, t)) = props.lights.iter().min_by(|a, b| a.1.translation.distance(face).total_cmp(&b.1.translation.distance(face))) {
                if t.translation.distance(face) < 3.5 {
                    commands.entity(ent).despawn();
                    tool.msg = "light removed".into();
                }
            }
        }
        return;
    }
    // ---- parametric structures (the STRUCTURES row): drag a footprint on the ground (or
    // click) and the building is generated to that size, its front turned to face you; [ ]
    // height (Shift: 2 m steps), B style, T new details, R turn, M mirror, RMB cancels a drag.
    // One undo step with its ladders, crowns and (auto-dress on) its dressing.
    // ---- curtain walls along a path (curtain.rs): click points (inference, axis locks and a
    // typed length apply), Shift+click a gate, Enter / double-click / RMB finishes, the first
    // point again closes a ring, Esc cancels; B style, [ ] height, typed L,W,H (segment length,
    // thickness, height). One undo step with its corner towers.
    if e.kind == Kind::Gen && e.name == "Curtain Wall" {
        *gvis = Visibility::Hidden;
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let aim = sp.filter(|s| s.exact).map_or(raw_aim, |s| s.p);
        let now = time.elapsed_secs_f64();
        let ct = &mut props.curtain;
        if keys.just_pressed(KeyCode::KeyB) {
            ct.opts.style = (ct.opts.style + 1) % curtain::STYLES.len() as u8;
        }
        if keys.just_pressed(KeyCode::BracketRight) {
            ct.opts.height = (ct.opts.height + if shift { 2.0 } else { 1.0 }).min(40.0);
        }
        if keys.just_pressed(KeyCode::BracketLeft) {
            ct.opts.height = (ct.opts.height - if shift { 2.0 } else { 1.0 }).max(3.0);
        }
        if let Some([l, w, h]) = vcb::take_enter(vcb::Owner::Gen) {
            if let Some(w) = w {
                ct.opts.thick = w.clamp(1.0, 8.0);
            }
            if let Some(h) = h {
                ct.opts.height = h.clamp(3.0, 40.0);
            }
            if let (Some(l), Some(&last)) = (l, ct.pts.last()) {
                let dir = Vec3::new(aim.x - last.x, 0.0, aim.z - last.z).normalize_or(Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::X));
                let q = last + dir * l;
                ct.pts.push(q);
                snap::begin(q, None, IVec3::Y);
            }
        }
        let (mut finish, mut closed) = (false, false);
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
            let double = now - ct.last_click.0 < 0.35 && ct.last_click.1.distance(aim) < 0.6;
            ct.last_click = (now, aim);
            if double && ct.pts.len() >= 2 {
                finish = true;
            } else if ct.pts.len() >= 3 && aim.distance(ct.pts[0]) < 1.2 {
                (finish, closed) = (true, true);
            } else {
                if shift {
                    let i = ct.pts.len();
                    ct.gates.push(i);
                }
                ct.pts.push(aim);
                snap::begin(aim, None, n);
            }
        }
        let rmb = grabbed(&cur) && mouse.just_pressed(MouseButton::Right);
        if ct.pts.len() >= 2 && (rmb || keys.just_pressed(KeyCode::Enter)) {
            finish = true;
        }
        if !finish && (keys.just_pressed(KeyCode::Escape) || rmb) {
            if !ct.pts.is_empty() {
                tool.msg = "curtain wall cancelled".into();
            }
            ct.pts.clear();
            ct.gates.clear();
            return;
        }
        let closing = ct.pts.len() >= 3 && aim.distance(ct.pts[0]) < 1.2;
        if !finish {
            curtain::preview(&mut gizmos, &ct.pts, Some(aim), closing, &ct.opts);
            let typed = vcb::text();
            tool.msg = ui::live(format!(
                "{} - {} points{}{} | click points, Shift+click a gate, Enter / double-click / RMB finish, Esc cancel | B style, [ ] height, type L,W,H m{}{}",
                ct.opts.describe(),
                ct.pts.len(),
                if ct.gates.is_empty() { String::new() } else { format!(", {} gates", ct.gates.len()) },
                if closing { " | click: close the ring" } else { "" },
                if typed.is_empty() { String::new() } else { format!(" | typed {typed} - Enter") },
                snap::note()
            ));
            return;
        }
        // the wall's voxels, then its corner towers, as one undo step
        let pts = std::mem::take(&mut ct.pts);
        let gate_i = std::mem::take(&mut ct.gates);
        let gates: Vec<Vec3> = gate_i.iter().filter_map(|i| pts.get(*i)).copied().collect();
        // towers stand at the corners, not in a gate
        let corners: Vec<Vec3> = pts.iter().enumerate().filter(|(i, _)| !gate_i.contains(i)).map(|(_, p)| *p).collect();
        let opts = ct.opts;
        let cells = {
            let w = &vw.0;
            curtain::plan(&pts, closed, &gates, &opts, ctf.translation, &|x, z, near| blueprint::ground_y(w, x, z, near))
        };
        let mut ed = stamp::Edit::new();
        for (c, m) in cells {
            let v = voxel::Vox { mat: m, den: 255 };
            if vw.0.get(c) != v {
                ed.push((c, vw.0.set(c, v)));
            }
        }
        let mut details = Vec::new();
        let mut nt = 0;
        for (i, (p, name, size)) in curtain::towers(&corners, &opts).into_iter().enumerate() {
            let size = structures::clamp(name, size);
            if let Some(g) = structures::generate(name, size, 0, props.gtool.seed ^ (i as u32).wrapping_mul(7919)) {
                let c = (p / VOXEL).floor().as_ivec3();
                let anchor = g.bp.grounded_anchor(&vw.0, c, 0);
                ed.extend(g.bp.paste_grounded(&mut vw.0, c, 0, false));
                details.extend(arch::placed(&g.arch, g.bp.dims, anchor, 0, false));
                nt += 1;
            }
        }
        for p in &details {
            arch::spawn_cmd(&mut commands, p.clone());
        }
        for (p, _) in &ed {
            fl.wtr.0.activate_around(*p);
        }
        let len: f32 = curtain::path(&pts, closed, opts.curved()).windows(2).map(|w| Vec2::new(w[1].x - w[0].x, w[1].z - w[0].z).length()).sum();
        let what = format!("{} {len:.0} m long{}", opts.describe(), if closed { ", a ring" } else { "" });
        tool.msg = format!("built {what}: {nt} towers, {} gates ({} voxels, {} details) - Y undoes it", gates.len(), ed.len(), details.len());
        ui::toast(format!("Built {what}"));
        if !ed.is_empty() || !details.is_empty() {
            hist.undo.push(Step { arch: details, ..Step::labeled(ed, what) });
            hist.redo.clear();
        }
        let mut pc = player_center;
        player::unstick(&vw.0, &mut pc);
        ptf.translation = pc - Vec3::Y * player::HALF.y;
        return;
    }
    if e.kind == Kind::Gen {
        let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let gt = &mut props.gtool;
        if gt.name != e.name {
            gt.select(e.name);
        }
        let up = keys.just_pressed(KeyCode::BracketRight);
        if up || keys.just_pressed(KeyCode::BracketLeft) {
            let step = if shift { 4 } else { 2 };
            gt.size.h += if up { step } else { -step };
            gt.h_set = true;
            gt.dirty = true;
        }
        if keys.just_pressed(KeyCode::KeyB) {
            gt.var = (gt.var + 1) % structures::variants(e.name).len() as u8;
            gt.dirty = true;
        }
        if keys.just_pressed(KeyCode::KeyT) && !ctrl {
            gt.seed = gt.seed.wrapping_mul(747796405).wrapping_add(2891336453) | 1;
            gt.dirty = true;
        }
        if keys.just_pressed(KeyCode::KeyM) {
            fl.clip.mirror = !fl.clip.mirror;
        }
        let mirror = fl.clip.mirror;
        // the front (+z in the generator) turns toward the camera; R turns it on from there
        let face = {
            let b = Vec2::new(-fwd.x, -fwd.z);
            if b.y.abs() >= b.x.abs() {
                if b.y > 0.0 { 0 } else { 2 }
            } else if b.x < 0.0 {
                1
            } else {
                3
            }
        };
        let mut r = (face + rot) % 4;
        // the footprint's corners on inference points (a wall end, a corner...): the first in
        // front of the face at its point, the far one flush at its point
        let cell = match (sp.filter(|s| s.exact), gt.start, snap::start()) {
            (Some(s), Some(a), Some(s0)) => snap::cell_toward(s.p, s0, a),
            (Some(s), None, _) => snap::cell_at(s.p, n, true, raw_aim),
            _ => hit + IVec3::Y,
        };
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
            gt.start = Some(cell);
            snap::begin(sp.filter(|s| s.exact).map_or(raw_aim, |s| s.p), Some(cell), n);
        }
        if grabbed(&cur) && mouse.just_pressed(MouseButton::Right) && gt.start.is_some() {
            gt.start = None;
            tool.msg = "footprint cancelled".into();
            return;
        }
        // the footprint drag: its box is the building's envelope (the long side across the
        // front unless R turned it); letting go builds it there
        // the VCB: W,D,H in metres + Enter builds it at the cursor at that size (as a footprint
        // drag that size would); ,,30 only sets the height for the next one
        let mut typed_build = false;
        if let Some([tw, td, th]) = vcb::take_enter(vcb::Owner::Gen) {
            let v = |m: f32| ((m / VOXEL).round() as i32).max(1);
            if let Some(m) = th {
                gt.size.h = v(m);
                gt.h_set = true;
            }
            if tw.is_none() && td.is_none() {
                gt.size = structures::clamp(e.name, gt.size);
                gt.dirty = true;
                tool.msg = format!("{} height set to {:.1} m - drag a footprint, click, or type W,D + Enter to build", e.name, gt.size.h as f32 * VOXEL);
                return;
            }
            if let Some(m) = tw {
                gt.size.w = v(m);
            }
            if let Some(m) = td {
                gt.size.d = v(m);
            }
            if !gt.h_set {
                gt.size.h = structures::auto_h(e.name, gt.size.w, gt.size.d);
            }
            gt.size = structures::clamp(e.name, gt.size);
            gt.dirty = true;
            gt.start = None;
            typed_build = true;
        }
        let mut footprint = false;
        let mut place: Option<IVec3> = None;
        if let Some(a) = gt.start {
            let (lo, hi) = (a.min(cell), a.max(cell));
            let (ex, ez) = (hi.x - lo.x + 1, hi.z - lo.z + 1);
            if e.name == "House Row" && (ex >= ez) != (r % 2 == 0) {
                // a street runs along the footprint's long side: its fronts turn to the side
                // of it the camera is on
                r = if ex >= ez {
                    if fwd.z < 0.0 { 0 } else { 2 }
                } else if fwd.x > 0.0 {
                    1
                } else {
                    3
                };
            }
            if ex >= 4 || ez >= 4 {
                let (sw, sd) = if r % 2 == 1 { (ez, ex) } else { (ex, ez) };
                let h = if gt.h_set { gt.size.h } else { structures::auto_h(e.name, sw, sd) };
                let s = structures::clamp(e.name, structures::Size { w: sw, d: sd, h });
                let (pw, pd) = if r % 2 == 1 { (s.d, s.w) } else { (s.w, s.d) };
                let c = IVec3::new((lo.x + hi.x + 1) / 2, a.y.min(cell.y), (lo.z + hi.z + 1) / 2);
                let mn = Vec3::new((c.x - pw / 2) as f32, c.y as f32, (c.z - pd / 2) as f32) * VOXEL;
                let sz = Vec3::new(pw as f32, s.h as f32, pd as f32) * VOXEL;
                gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), Color::srgb(0.95, 0.8, 0.3));
                if mouse.pressed(MouseButton::Left) {
                    tool.msg = ui::live(format!("{} - let go to build it, RMB cancels{}", structures::describe(e.name, s, gt.var), snap::note()));
                    return;
                }
                gt.start = None;
                gt.size = s;
                gt.dirty = true;
                place = Some(c);
                footprint = true;
            } else if !mouse.pressed(MouseButton::Left) {
                gt.start = None;
                place = Some(cell);
            }
        }
        if typed_build {
            place = Some(cell);
        }
        let (name, var, seed) = (e.name, gt.var, gt.seed);
        if name == "Crag" {
            // terrain, unioned into the ground: its envelope shows as a box
            let s = structures::clamp(name, gt.size);
            let (pw, pd) = if r % 2 == 1 { (s.d, s.w) } else { (s.w, s.d) };
            let c = place.unwrap_or(cell);
            let mn = Vec3::new((c.x - pw / 2) as f32, c.y as f32, (c.z - pd / 2) as f32) * VOXEL;
            let sz = Vec3::new(pw as f32, s.h as f32, pd as f32) * VOXEL;
            gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), Color::srgb(0.75, 0.7, 0.6));
            let what = structures::describe(name, s, var);
            let Some(c) = place else {
                if gt.start.is_none() {
                    tool.msg = ui::live(format!("{what} - drag a footprint or click to raise it; [ ] height, B style, T new shape{}", vcb::note(vcb::Owner::Gen)));
                }
                return;
            };
            let ed = structures::crag_into(&mut vw.0, c, structures::Size { w: pw, d: pd, h: s.h }, var, seed);
            for (p, _) in &ed {
                fl.wtr.0.activate_around(*p);
            }
            tool.msg = format!("raised {what} ({} voxels) - Y undoes it", ed.len());
            ui::toast(format!("Raised {what}"));
            if !ed.is_empty() {
                hist.undo.push(Step::labeled(ed, what));
                hist.redo.clear();
            }
            let mut pc = player_center;
            player::unstick(&vw.0, &mut pc);
            ptf.translation = pc - Vec3::Y * player::HALF.y;
            return;
        }
        gt.current();
        let (ver, size) = (gt.ver, gt.size);
        let Some(sg) = gt.built.as_ref() else { return };
        let bp = &sg.bp;
        let c = place.unwrap_or(cell);
        // snapping together: a structure clicked down (not footprint-dragged or typed) moves so
        // its corners meet the building corners nearby
        let (c, pair) = if tool.snap && !footprint && !typed_build && gt.start.is_none() { gen_snap(&vw.0, bp, c, r) } else { (c, None) };
        let anchor = bp.grounded_anchor(&vw.0, c, r);
        if let Some((own, to, _)) = pair {
            snap::draw_pair(&mut gizmos, own, to);
        }
        let big = sg.solids > 90_000;
        let gkey = (Shape::Cube, -40_000 - (ver & 0xfffff) as i32, r | ((mirror as u8) << 2));
        if g.key != gkey {
            g.key = gkey;
            if !big {
                gmesh.0 = meshes.add(ghost_mesh(&bp.placed_solids(r, mirror)));
                gmat.0 = mats.ghost.clone();
            }
        }
        if let Some(mut m) = smats.get_mut(&mats.ghost) {
            m.base_color = Color::srgba(0.85, 0.75, 0.45, 0.45);
        }
        if big {
            let (mn, sz) = (anchor.as_vec3() * VOXEL, bp.rotated_dims(r).as_vec3() * VOXEL);
            gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), Color::srgb(0.95, 0.8, 0.3));
        } else {
            gtf.translation = anchor.as_vec3() * VOXEL;
            *gvis = Visibility::Visible;
        }
        let what = structures::describe(name, size, var);
        let Some(c) = place else {
            if gt.start.is_none() {
                tool.msg = ui::live(format!("{what} - drag a footprint or click to build; [ ] height, B style, T new details, R turn{}{}{}", pair.map(|p| format!(" | snaps to a building {}", p.2)).unwrap_or_default(), snap::note(), vcb::note(vcb::Owner::Gen)));
            }
            return;
        };
        let ed = bp.paste_grounded(&mut vw.0, c, r, mirror);
        let mut details = arch::placed(&sg.arch, bp.dims, anchor, r, mirror);
        // true round facings standing on the structure's base reach down to the ground round
        // them, so a slope's low side shows no stepped footing
        let base_m = anchor.y as f32 * VOXEL;
        for p in details.iter_mut().filter(|p| p.def == "Round Facing" && !p.closed && p.pts.len() >= 3) {
            if (p.pts[0].y - base_m).abs() > 0.05 {
                continue;
            }
            let c = p.pts[0];
            let rad = Vec2::new(p.pts[1].x - c.x, p.pts[1].z - c.z).length() + 0.5;
            let low = (0..16)
                .map(|k| {
                    let a = k as f32 * std::f32::consts::TAU / 16.0;
                    let (x, z) = (c.x + a.cos() * rad, c.z + a.sin() * rad);
                    blueprint::surface_m(&vw.0, (x / VOXEL).floor() as i32, (z / VOXEL).floor() as i32, anchor.y)
                })
                .fold(c.y, f32::min);
            if low < c.y - 0.1 {
                p.pts[0].y = low - 0.2;
                p.pts[1].y = low - 0.2;
            }
        }
        if props.arch.tool.auto_dress {
            if let Some(style) = structures::style(name) {
                let on = ed.iter().map(|(p, _)| *p).find(|p| {
                    let v = vw.0.get(*p);
                    v.solid() && voxel::family(v.mat) == voxel::Family::Building
                });
                if let Some(hv) = on {
                    let dseed = props.arch.tool.seed ^ (anchor.x as u32).wrapping_mul(7919) ^ (anchor.z as u32).wrapping_mul(104_729);
                    let mut dressed = arch::dress::dress(&vw.0, hv, style, dseed, if structures::is_ruin(name, var) { 0.45 } else { 0.1 });
                    if sg.tops {
                        // the structure brings its own crown
                        dressed.retain(|p| !matches!(p.def().row, "WALL TOPS" | "TOWER ROOFS"));
                    }
                    details.extend(dressed);
                }
            }
        }
        for p in &details {
            arch::spawn_cmd(&mut commands, p.clone());
        }
        for (p, _) in &ed {
            fl.wtr.0.activate_around(*p);
        }
        tool.msg = format!("built {what} ({} voxels, {} details) - Y undoes it", ed.len(), details.len());
        ui::toast(format!("Built {what}"));
        if !ed.is_empty() || !details.is_empty() {
            hist.undo.push(Step { arch: details, ..Step::labeled(ed, what) });
            hist.redo.clear();
        }
        let mut pc = player_center;
        player::unstick(&vw.0, &mut pc);
        ptf.translation = pc - Vec3::Y * player::HALF.y;
        return;
    }
    if matches!(e.kind, Kind::Select | Kind::Paste | Kind::Kit | Kind::Prefab) {
        let ctrl = keys.pressed(KeyCode::ControlLeft);
        let clip = &mut fl.clip;
        if e.kind == Kind::Select {
            *gvis = Visibility::Hidden;
            // ---- site clearing (a box of bare ground + Del): the pad's preview until it is
            // levelled or cancelled
            if let Some(mut st) = props.site.site.take() {
                let top = (world_height() / VOXEL) as i32;
                let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                let mut dirty = false;
                if keys.just_pressed(KeyCode::BracketRight) {
                    st.level += if shift { 4 } else { 1 };
                    dirty = true;
                }
                if keys.just_pressed(KeyCode::BracketLeft) {
                    st.level -= if shift { 4 } else { 1 };
                    dirty = true;
                }
                if keys.just_pressed(KeyCode::KeyB) {
                    st.graded = !st.graded;
                    dirty = true;
                }
                if dirty {
                    st.stats = Some(site::estimate(&vw.0, &st, top));
                }
                let (a, b) = (st.lo.as_vec3() * VOXEL, (st.hi + IVec3::ONE).as_vec3() * VOXEL);
                let y = st.level as f32 * VOXEL;
                let size = Vec3::new(b.x - a.x, 0.04, b.z - a.z);
                let c = Vec3::new((a.x + b.x) * 0.5, y, (a.z + b.z) * 0.5);
                let pad = Color::srgb(0.95, 0.8, 0.3);
                gizmos.cube(Transform::from_translation(c).with_scale(size), pad);
                let mut gx = a.x + 4.0;
                while gx < b.x {
                    gizmos.line(Vec3::new(gx, y, a.z), Vec3::new(gx, y, b.z), pad.with_alpha(0.45));
                    gx += 4.0;
                }
                let mut gz = a.z + 4.0;
                while gz < b.z {
                    gizmos.line(Vec3::new(a.x, y, gz), Vec3::new(b.x, y, gz), pad.with_alpha(0.45));
                    gz += 4.0;
                }
                if st.graded {
                    let m = 28.0 * VOXEL;
                    gizmos.cube(Transform::from_translation(c).with_scale(size + Vec3::new(2.0 * m, 0.0, 2.0 * m)), Color::srgba(0.7, 0.55, 0.35, 0.55));
                }
                if keys.just_pressed(KeyCode::Escape) || (grabbed(&cur) && mouse.just_pressed(MouseButton::Right)) {
                    tool.msg = "site clearing cancelled - nothing dug".into();
                    return;
                }
                if keys.just_pressed(KeyCode::Delete) || keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
                    let (ed, wake) = site::apply(&mut vw.0, &st, top);
                    for p in &wake {
                        fl.wtr.0.activate_around(*p);
                    }
                    // loose pieces standing in the footprint go with their ground
                    let (fa, fb) = (st.lo.as_vec3() * VOXEL, (st.hi + IVec3::ONE).as_vec3() * VOXEL);
                    let gone: Vec<arch::Piece> = props
                        .arch
                        .pieces
                        .iter()
                        .filter(|(_, b)| {
                            let c = (b.0 + b.1) * 0.5;
                            c.x >= fa.x && c.x <= fb.x && c.z >= fa.z && c.z <= fb.z && c.y <= fb.y + 4.0
                        })
                        .map(|(p, _)| p.clone())
                        .collect();
                    for p in &gone {
                        arch::despawn_cmd(&mut commands, p.id);
                    }
                    tool.msg = format!(
                        "site levelled: a {:.0} x {:.0} m pad at {:.1} m ({} blocks dug or filled{}) - Y undoes it",
                        size.x,
                        size.z,
                        y,
                        ed.len(),
                        if gone.is_empty() { String::new() } else { format!(", {} loose pieces cleared", gone.len()) }
                    );
                    ui::toast(format!("Site cleared: a {:.0} x {:.0} m pad at {:.1} m", size.x, size.z, y));
                    if !ed.is_empty() || !gone.is_empty() {
                        hist.undo.push(Step { arch_del: gone, ..Step::labeled(ed, "Clear site") });
                        hist.redo.clear();
                    }
                    clip.sel = None;
                    let mut pc = player_center;
                    player::unstick(&vw.0, &mut pc);
                    ptf.translation = pc - Vec3::Y * player::HALF.y;
                    return;
                }
                let (cut, fill) = st.stats.unwrap_or((0, 0));
                let m3 = VOXEL * VOXEL * VOXEL;
                tool.msg = ui::live(format!(
                    "SITE {:.0} x {:.0} m, pad at {:.1} m: dig ~{:.0} m3, fill ~{:.0} m3 | [ ] raise / lower (Shift: 2 m) | B edges: {} | Del / Enter level it | Esc cancel",
                    size.x,
                    size.z,
                    y,
                    cut as f32 * m3,
                    fill as f32 * m3,
                    if st.graded { "graded slopes" } else { "sheer cuts" }
                ));
                props.site.site = Some(st);
                return;
            }
            if tool.hand && tool.scaling.is_none() {
                // the HAND: pieces first (a press on the outlined piece is theirs: a click selects
                // it, a drag moves it); a drag that starts on blocks draws the box below
                tool.drag = None;
                let (no_mouse, no_keys) = (ButtonInput::<MouseButton>::default(), ButtonInput::<KeyCode>::default());
                let hm: &ButtonInput<MouseButton> = if grabbed(&cur) { mouse } else { &no_mouse };
                let hk: &ButtonInput<KeyCode> = if inp.ps.kb { &no_keys } else { keys };
                let state = |a: &arch::ArchTool, h: &History| (h.undo.len(), h.redo.len(), a.selected.as_ref().map(|s| s.0.id), a.moving.is_some(), a.rotating.is_some(), a.multi.len());
                let before = state(&props.arch.tool, &hist);
                // a box drawn: its keys (G, Del, Ctrl+D) are the box's, not "nothing selected"
                props.arch.tool.boxing = clip.sel.is_some() || clip.sel_a.is_some();
                if let Some(m) = arch::aim(&mut props.arch, &mut vw.0, &mut commands, &mut gizmos, &mut meshes, &mut hist, e.name, ctf.translation, fwd, hit, n, tool.rot, hk, hm, time.elapsed_secs_f64(), true) {
                    tool.msg = if state(&props.arch.tool, &hist) == before { ui::live(m) } else { m };
                }
                let at = &props.arch.tool;
                if at.selected.is_some() || at.moving.is_some() || at.rotating.is_some() {
                    clip.sel = None;
                }
                if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) && at.press.is_none() && at.moving.is_none() && at.rotating.is_none() && at.hint.hover.is_none() {
                    clip.sel_a = Some(hit);
                    clip.sel = None;
                }
            }
            // ---- the hand's box: R / Shift+R turn it 90 deg, M mirrors it, T scales it (a typed
            // factor or + / -, previewed as a ghost and the new box; Enter or LMB applies, RMB /
            // Esc cancel): each one undo step, the details inside going with the blocks
            if tool.hand && !inp.ps.kb {
                // ---- a box copy just put down: x5 + Enter makes 5 copies in all at its offset,
                // /5 five evenly up to it (SketchUp's Move + Ctrl, then the Measurements box)
                if let Some(mut ar) = tool.arr.take() {
                    for (k, ch) in arch::ARR_KEYS {
                        if keys.just_pressed(k) {
                            if ch == 'x' || ch == '/' {
                                ar.typed = ch.to_string();
                            } else if !ar.typed.is_empty() && ar.typed.len() < 4 {
                                ar.typed.push(ch);
                            }
                        }
                    }
                    if keys.just_pressed(KeyCode::Backspace) {
                        ar.typed.pop();
                    }
                    let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
                    let other = (grabbed(&cur) && (mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right)))
                        || [KeyCode::Escape, KeyCode::KeyG, KeyCode::Delete, KeyCode::KeyR, KeyCode::KeyM, KeyCode::KeyT].iter().any(|k| keys.just_pressed(*k));
                    if enter && !ar.typed.is_empty() {
                        match (clip.bp.as_ref(), arch::array_typed(&ar.typed)) {
                            (Some(bp), Some((nn, div))) if ar.to != ar.from => {
                                let d = (ar.to - ar.from).as_vec3();
                                let mut ed = stamp::Edit::new();
                                let mut details = Vec::new();
                                for s in arch::array_steps(nn, div) {
                                    let a = ar.to + (d * s).round().as_ivec3();
                                    ed.extend(bp.paste(&mut vw.0, a, ar.rot, ar.mirror));
                                    details.extend(arch::placed(&clip.arch, bp.dims, a, ar.rot, ar.mirror));
                                }
                                for (p, _) in &ed {
                                    fl.wtr.0.activate_around(*p);
                                }
                                for p in &details {
                                    arch::spawn_cmd(&mut commands, p.clone());
                                }
                                let made = arch::array_steps(nn, div).len();
                                tool.msg = format!("{made} more copies of the area {} - Y undoes", if div { "evenly up to the copy" } else { "at the same offset" });
                                if !ed.is_empty() || !details.is_empty() {
                                    hist.undo.push(Step { arch: details, ..Step::labeled(ed, format!("Array {} of the area", ar.typed)) });
                                    hist.redo.clear();
                                }
                            }
                            (Some(_), Some(_)) => tool.msg = "the copy sits on the original: no offset to repeat".into(),
                            (None, _) => tool.msg = "nothing to copy: the clipboard is empty".into(),
                            (_, None) => {
                                tool.msg = format!("type x5 or /5, then Enter (not \"{}\")", ar.typed);
                                ar.typed.clear();
                                tool.arr = Some(ar);
                            }
                        }
                        return;
                    } else if !other {
                        if !ar.typed.is_empty() {
                            tool.msg = ui::live(format!("copy array [{}]: Enter makes it (x5: 5 copies in all at the offset, /5: 5 evenly up to the copy)", ar.typed));
                        }
                        tool.arr = Some(ar);
                    }
                }
                let free = {
                    let at = &props.arch.tool;
                    at.selected.is_none() && at.moving.is_none() && at.rotating.is_none() && clip.sel_a.is_none()
                };
                if let (Some((lo, hi)), true) = (clip.sel, free) {
                    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                    let mut op: Option<AreaOp> = None;
                    if let Some((f0, typed0)) = tool.scaling.clone() {
                        let (mut f, mut typed) = (f0, typed0);
                        const TYPED: [(KeyCode, char); 22] = [
                            (KeyCode::Digit0, '0'), (KeyCode::Digit1, '1'), (KeyCode::Digit2, '2'), (KeyCode::Digit3, '3'), (KeyCode::Digit4, '4'),
                            (KeyCode::Digit5, '5'), (KeyCode::Digit6, '6'), (KeyCode::Digit7, '7'), (KeyCode::Digit8, '8'), (KeyCode::Digit9, '9'),
                            (KeyCode::Numpad0, '0'), (KeyCode::Numpad1, '1'), (KeyCode::Numpad2, '2'), (KeyCode::Numpad3, '3'), (KeyCode::Numpad4, '4'),
                            (KeyCode::Numpad5, '5'), (KeyCode::Numpad6, '6'), (KeyCode::Numpad7, '7'), (KeyCode::Numpad8, '8'), (KeyCode::Numpad9, '9'),
                            (KeyCode::Period, '.'), (KeyCode::NumpadDecimal, '.'),
                        ];
                        for (k, ch) in TYPED {
                            if keys.just_pressed(k) {
                                typed.push(ch);
                            }
                        }
                        if keys.just_pressed(KeyCode::Backspace) {
                            typed.pop();
                        }
                        if let Some(v) = typed.parse::<f32>().ok().filter(|v| *v > 0.0) {
                            f = v;
                        }
                        if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
                            f *= 2.0;
                            typed.clear();
                        }
                        if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
                            f *= 0.5;
                            typed.clear();
                        }
                        if keys.just_pressed(KeyCode::KeyT) {
                            f = if (f - 2.0).abs() < 1e-3 { 0.5 } else { 2.0 };
                            typed.clear();
                        }
                        f = f.clamp(0.125, 8.0);
                        let nd = blueprint::scaled_dims(hi - lo + IVec3::ONE, f);
                        let nlo = area_lo(lo, hi, nd);
                        // the live preview: the new box, and a ghost of the resampled blocks
                        let (mn, sz) = (nlo.as_vec3() * VOXEL, nd.as_vec3() * VOXEL);
                        gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), Color::srgb(0.4, 1.0, 0.5));
                        let big = nd.x as i64 * nd.y as i64 * nd.z as i64 > 400_000;
                        let gkey = (Shape::Cube, -1_000_000 - (f * 1000.0) as i32, (lo.x ^ lo.y.wrapping_mul(7) ^ lo.z.wrapping_mul(13) ^ hi.x ^ hi.z) as u8);
                        if g.key != gkey && !big {
                            g.key = gkey;
                            let solids = blueprint::Blueprint::copy(&vw.0, lo, hi).scaled(f).placed_solids(0, false);
                            gmesh.0 = meshes.add(ghost_mesh(&solids));
                            gmat.0 = mats.ghost.clone();
                        }
                        if let Some(mut m) = smats.get_mut(&mats.ghost) {
                            m.base_color = Color::srgba(0.45, 1.0, 0.55, 0.4);
                        }
                        gtf.translation = mn;
                        *gvis = if big { Visibility::Hidden } else { Visibility::Visible };
                        let cancel = keys.just_pressed(KeyCode::Escape) || (grabbed(&cur) && mouse.just_pressed(MouseButton::Right));
                        let apply = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) || (grabbed(&cur) && mouse.just_pressed(MouseButton::Left));
                        if cancel || apply {
                            tool.scaling = None;
                            if let Some(mut m) = smats.get_mut(&mats.ghost) {
                                m.base_color = Color::srgba(0.4, 0.9, 1.0, 0.4);
                            }
                            g.key = (Shape::Cube, i32::MIN, 0);
                            *gvis = Visibility::Hidden;
                            if cancel {
                                tool.msg = "scale cancelled".into();
                                ui::toast("Scale cancelled");
                                return;
                            }
                            op = Some(AreaOp::Scale(f));
                        } else {
                            tool.scaling = Some((f, typed.clone()));
                            tool.msg = ui::live(format!("scale the box x{f:.2} to {:.1} x {:.1} x {:.1} m [{typed}] - type a factor, + / - double / halve, Enter or LMB applies, RMB / Esc cancels", sz.x, sz.y, sz.z));
                            return;
                        }
                    } else if !ctrl && keys.just_pressed(KeyCode::KeyT) {
                        tool.scaling = Some((2.0, String::new()));
                        tool.msg = "scale the box: x2 shown - type a factor (0.5, 1.5, 3), Enter applies, Esc cancels".into();
                        return;
                    } else if !ctrl && keys.just_pressed(KeyCode::KeyR) {
                        op = Some(AreaOp::Turn(if shift { 3 } else { 1 }));
                    } else if !ctrl && keys.just_pressed(KeyCode::KeyM) {
                        op = Some(AreaOp::Mirror);
                    }
                    if let Some(op) = op {
                        match area_step(&mut vw.0, props.arch.pieces.iter(), lo, hi, op) {
                            Ok((step, nb, msg)) => {
                                for (p, _) in &step.edit {
                                    fl.wtr.0.activate_around(*p);
                                }
                                for p in &step.arch_del {
                                    arch::despawn_cmd(&mut commands, p.id);
                                }
                                for p in &step.arch {
                                    arch::spawn_cmd(&mut commands, p.clone());
                                }
                                hist.undo.push(step);
                                hist.redo.clear();
                                clip.sel = Some(nb);
                                ui::toast(msg.clone());
                                tool.msg = msg;
                            }
                            Err(m) => tool.msg = m,
                        }
                        return;
                    }
                } else if tool.scaling.is_some() {
                    tool.scaling = None;
                }
            }
            let box_gizmo = |g: &mut Gizmos, lo: IVec3, hi: IVec3, c: Color| {
                let mn = lo.as_vec3() * VOXEL;
                let sz = (hi - lo + IVec3::ONE).as_vec3() * VOXEL;
                g.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), c);
            };
            if let Some(a) = clip.sel_a {
                box_gizmo(&mut gizmos, a.min(hit), a.max(hit), Color::srgb(0.95, 0.85, 0.3));
                // the box so far, live in the prompt (a click's own message still toasts)
                let d = (a.max(hit) - a.min(hit) + IVec3::ONE).as_vec3() * VOXEL;
                tool.msg = ui::live(format!("box so far {:.1} x {:.1} x {:.1} m", d.x, d.y, d.z));
            }
            props.arch.tool.boxed = 0;
            if let Some((lo, hi)) = clip.sel {
                box_gizmo(&mut gizmos, lo, hi, Color::srgb(0.3, 0.85, 0.95));
                if tool.hand {
                    // the details G takes along (`arch::grab`'s test) show as selected
                    let (lo_m, hi_m) = (lo.as_vec3() * VOXEL, (hi + IVec3::ONE).as_vec3() * VOXEL);
                    for (_, b) in props.arch.pieces.iter() {
                        let c = (b.0 + b.1) * 0.5;
                        if c.cmpge(lo_m).all() && c.cmple(hi_m).all() {
                            props.arch.tool.boxed += 1;
                            gizmos.cube(Transform::from_translation(c).with_scale(b.1 - b.0 + Vec3::splat(0.1)), Color::srgb(1.0, 0.9, 0.2));
                        }
                    }
                }
            }
            // a double-click with the hand on a building picks all of it: every connected building
            // block and the pieces on it (roofs, crowns, dressing), ready to move, copy or save
            // (only on bare blocks: a click on a piece, or with Shift, is the piece selection's)
            let on_piece = props.arch.tool.hint.hover.is_some() || props.arch.tool.selected.is_some() || !props.arch.tool.multi.is_empty();
            let shift_held = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
            if tool.hand && grabbed(&cur) && mouse.just_released(MouseButton::Left) && props.arch.tool.moving.is_none() && (on_piece || shift_held) {
                props.prefabs.last_click = None;
            } else if tool.hand && grabbed(&cur) && mouse.just_released(MouseButton::Left) && props.arch.tool.moving.is_none() {
                let now = time.elapsed_secs_f64();
                let dbl = props.prefabs.last_click.is_some_and(|(t, p)| now - t < 0.45 && (p - hit).abs().max_element() <= 2);
                props.prefabs.last_click = Some((now, hit));
                if dbl {
                    props.prefabs.last_click = None;
                    match prefabs::pick(&vw.0, hit, 1_500_000) {
                        Some(((lo, hi), bp)) => {
                            // grow the box to take in the pieces that stand on it
                            let (lo_m, hi_m) = (lo.as_vec3() * VOXEL, (hi + IVec3::ONE).as_vec3() * VOXEL);
                            let (mut lo2, mut hi2) = (lo, hi);
                            for (_, b) in props.arch.pieces.iter() {
                                let c = (b.0 + b.1) * 0.5;
                                let near = c.x >= lo_m.x - 1.0 && c.x <= hi_m.x + 1.0 && c.z >= lo_m.z - 1.0 && c.z <= hi_m.z + 1.0 && b.0.y >= lo_m.y - 0.6 && b.0.y <= hi_m.y + 1.0;
                                if near {
                                    lo2 = lo2.min((b.0 / VOXEL).floor().as_ivec3().max(IVec3::new(i32::MIN, lo.y, i32::MIN)));
                                    hi2 = hi2.max((b.1 / VOXEL).ceil().as_ivec3() - IVec3::ONE);
                                }
                            }
                            let bp = if (lo2, hi2) != (lo, hi) { prefabs::grow(&bp, lo, lo2, hi2) } else { bp };
                            let blocks = bp.v.iter().filter(|v| v.solid()).count();
                            let np = arch::grab(props.arch.pieces.iter(), lo2.as_vec3() * VOXEL, (hi2 + IVec3::ONE).as_vec3() * VOXEL).len();
                            clip.sel = Some((lo2, hi2));
                            clip.sel_a = None;
                            props.arch.tool.selected = None;
                            props.arch.tool.multi.clear();
                            props.prefabs.picked = Some(((lo2, hi2), bp));
                            let d = (hi2 - lo2 + IVec3::ONE).as_vec3() * VOXEL;
                            tool.msg = format!("picked the whole structure: {blocks} blocks, {np} pieces, {:.1} x {:.1} x {:.1} m - Ctrl+S save it as your own | G move | Ctrl+D copy | Del delete", d.x, d.z, d.y);
                        }
                        None => tool.msg = "double-click a building's blocks to pick all of it (ground isn't a building)".into(),
                    }
                }
            }
            // the hand's box: drawn while LMB is held, kept on release (a click without a drag
            // boxes nothing)
            if tool.hand && clip.sel_a.is_some() && !mouse.pressed(MouseButton::Left) {
                if let Some(a) = clip.sel_a.take().filter(|a| *a != hit) {
                    let (lo, hi) = (a.min(hit), a.max(hit));
                    clip.sel = Some((lo, hi));
                    props.arch.tool.selected = None;
                    props.arch.tool.multi.clear();
                    let d = (hi - lo + IVec3::ONE).as_vec3() * VOXEL;
                    let np = arch::grab(props.arch.pieces.iter(), lo.as_vec3() * VOXEL, (hi + IVec3::ONE).as_vec3() * VOXEL).len();
                    let sel = if np > 0 { format!(", {np} piece{} selected", if np == 1 { "" } else { "s" }) } else { String::new() };
                    tool.msg = format!("boxed {:.1} x {:.1} x {:.1} m{sel} - G move, Ctrl+D copy, Del delete, Ctrl+C copy", d.x, d.y, d.z);
                }
            }
            if !tool.hand && grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
                match clip.sel_a.take() {
                    None => {
                        clip.sel_a = Some(hit);
                        tool.msg = "selection: click the opposite corner".into();
                    }
                    Some(a) => {
                        let (lo, hi) = (a.min(hit), a.max(hit));
                        clip.sel = Some((lo, hi));
                        let d = hi - lo + IVec3::ONE;
                        tool.msg = format!("selected {}x{}x{} m - Ctrl+C copy, Ctrl+X cut, Del clear", d.x as f32 * VOXEL, d.y as f32 * VOXEL, d.z as f32 * VOXEL);
                    }
                }
            }
            if grabbed(&cur) && mouse.just_pressed(MouseButton::Right) {
                clip.sel = None;
                clip.sel_a = None;
            }
            if let Some((lo, hi)) = clip.sel {
                // the hand's G moves the box: cut into the clipboard, then Paste puts it down
                let mv = tool.hand && !ctrl && keys.just_pressed(KeyCode::KeyG);
                // Ctrl+D (the hand): a copy of the box to put down (nothing is cut)
                let dup = tool.hand && ctrl && keys.just_pressed(KeyCode::KeyD);
                let copy = mv || dup || (ctrl && (keys.just_pressed(KeyCode::KeyC) || keys.just_pressed(KeyCode::KeyX)));
                if copy {
                    clip.src = Some(lo);
                    clip.bp = Some(blueprint::Blueprint::copy(&vw.0, lo, hi));
                    clip.arch = arch::grab(props.arch.pieces.iter(), lo.as_vec3() * VOXEL, (hi + IVec3::ONE).as_vec3() * VOXEL);
                    clip.ver += 1;
                    tool.msg = format!("copied to clipboard ({} details) - use Paste to place it", clip.arch.len());
                }
                if dup {
                    if let Some(bp) = clip.bp.as_mut() {
                        bp.name = "moved area".into();
                    }
                    clip.ver += 1;
                    clip.sel = None;
                    if let Some((r, c)) = cat.0.iter().enumerate().find_map(|(r, rw)| rw.entries.iter().position(|x| x.kind == Kind::Paste).map(|c| (r, c))) {
                        tool.row = r;
                        tool.col[r] = c;
                    }
                    tool.hand = false;
                    tool.area_move = true;
                    tool.area_copy = true;
                    tool.msg = "copy of the area: click where it goes (R turns, M mirrors) - Esc / RMB drop it".into();
                }
                // a box of bare ground: Del clears the site (a levelled pad) instead of cutting the
                // exact box out
                if keys.just_pressed(KeyCode::Delete) && !ctrl && !mv {
                    let top = (world_height() / VOXEL) as i32;
                    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                    if let Some(st) = site::start(&vw.0, lo, hi, top, shift) {
                        props.site.site = Some(st);
                        tool.msg = "site: a pad at the ground's middle height - [ ] raise / lower, B edges, Del / Enter level it, Esc cancel".into();
                        return;
                    }
                }
                if mv || (ctrl && keys.just_pressed(KeyCode::KeyX)) || keys.just_pressed(KeyCode::Delete) {
                    let mut ed = stamp::Edit::new();
                    for z in lo.z..=hi.z {
                        for y in lo.y..=hi.y {
                            for x in lo.x..=hi.x {
                                let p = IVec3::new(x, y, z);
                                if vw.0.get(p).den > 0 {
                                    ed.push((p, vw.0.set(p, voxel::AIR)));
                                }
                            }
                        }
                    }
                    let (bld, nd) = (ed.iter().filter(|(_, v)| voxel::family(v.mat) == voxel::Family::Building).count(), ed.len());
                    for (p, _) in &ed {
                        fl.wtr.0.activate_around(*p);
                    }
                    // details in the box go too
                    let lo_m = lo.as_vec3() * VOXEL;
                    let gone: Vec<arch::Piece> = arch::grab(props.arch.pieces.iter(), lo_m, (hi + IVec3::ONE).as_vec3() * VOXEL)
                        .into_iter()
                        .map(|mut p| {
                            for v in &mut p.pts {
                                *v += lo_m;
                            }
                            p
                        })
                        .collect();
                    for p in &gone {
                        arch::despawn_cmd(&mut commands, p.id);
                    }
                    if !ed.is_empty() || !gone.is_empty() {
                        hist.undo.push(Step { arch_del: gone, ..Step::labeled(ed, if mv { "Move area (cut)" } else { "Cut / delete selection" }) });
                        hist.redo.clear();
                    }
                    // a box of ground with a few building blocks in it was cut exactly: say so
                    tool.msg = if !mv && bld > 0 && bld * 10 < nd {
                        format!("cut the box out exactly: it held {bld} building blocks - Y undoes it; Shift+Del levels it as a site instead, leaving them standing")
                    } else {
                        "selection cleared".into()
                    };
                    if mv {
                        if let Some(bp) = clip.bp.as_mut() {
                            bp.name = "moved area".into();
                        }
                        clip.ver += 1;
                        clip.sel = None;
                        if let Some((r, c)) = cat.0.iter().enumerate().find_map(|(r, rw)| rw.entries.iter().position(|x| x.kind == Kind::Paste).map(|c| (r, c))) {
                            tool.row = r;
                            tool.col[r] = c;
                        }
                        tool.hand = false;
                        tool.area_move = true;
                        tool.msg = "moving the area: click where it goes (R turns, M mirrors) - Esc / RMB put it back".into();
                    }
                }
            }
            // the box keys with no box say what's missing
            let wants = (ctrl && (keys.just_pressed(KeyCode::KeyC) || keys.just_pressed(KeyCode::KeyX))) || keys.just_pressed(KeyCode::Delete);
            if wants && clip.sel.is_none() && !tool.hand {
                tool.msg = if clip.sel_a.is_some() { "finish the box first: click its opposite corner".into() } else { "no box yet: click two opposite corners, then Ctrl+C / Ctrl+X / Del".into() };
            }
            if ctrl && keys.just_pressed(KeyCode::KeyS) && props.prefabs.naming.is_none() {
                // save your own structure: the double-clicked building (just its blocks and
                // pieces) or the box on screen; nothing is saved until it is named
                match clip.sel {
                    Some((lo, hi)) => {
                        let bp = match props.prefabs.picked.as_ref().filter(|(b, _)| *b == (lo, hi)) {
                            Some((_, bp)) => bp.clone(),
                            None => blueprint::Blueprint::copy(&vw.0, lo, hi),
                        };
                        let arch = arch::grab(props.arch.pieces.iter(), lo.as_vec3() * VOXEL, (hi + IVec3::ONE).as_vec3() * VOXEL);
                        props.prefabs.naming = Some((bp, arch, prefabs::next_name()));
                        tool.msg = "name your structure, then Enter (Esc: don't save)".into();
                    }
                    None => tool.msg = "nothing to save yet: with the hand (V) double-click a building, or drag a box, then Ctrl+S".into(),
                }
            }
            return;
        }
        // village scatter: a whole hamlet in one click
        if e.kind == Kind::Kit && e.name == "Village (scatter)" {
            *gvis = Visibility::Hidden;
            let c = (hit.as_vec3() + 0.5) * VOXEL;
            gizmos.cube(Transform::from_translation(c + Vec3::Y * 2.0).with_scale(Vec3::new(58.0, 4.0, 58.0)), Color::srgb(0.9, 0.75, 0.4));
            if grabbed(&cur) && mouse.just_pressed(MouseButton::Left) {
                let (ed, plist) = kits::village_scatter(&mut vw.0, hit + IVec3::Y);
                for &(k, p, y) in &plist {
                    props::spawn(&mut commands, &props.pa, k, p, y);
                }
                for (p, _) in &ed {
                    fl.wtr.0.activate_around(*p);
                }
                tool.msg = format!("village scattered ({} voxels, {} props) - Y undoes it all", ed.len(), plist.len());
                if !ed.is_empty() {
                    hist.undo.push(Step { edit: ed, props: plist, label: "Village (scatter)".into(), ..Default::default() });
                    hist.redo.clear();
                }
            }
            return;
        }
        // your own structures: the how-to entry says how; Ctrl+Del twice takes one off the row
        if e.kind == Kind::Prefab {
            if e.name == prefabs::HOWTO {
                *gvis = Visibility::Hidden;
                tool.msg = ui::live(prefabs::HOWTO_MSG.into());
                return;
            }
            if ctrl && keys.just_pressed(KeyCode::Delete) {
                let now = time.elapsed_secs_f64();
                let again = props.prefabs.confirm.as_ref().is_some_and(|(n, t)| n == e.name && now - t < 3.0);
                if again {
                    props.prefabs.confirm = None;
                    tool.msg = match prefabs::trash(e.name) {
                        Ok(()) => {
                            props.prefabs.remove.push(e.name.to_string());
                            clip.kit.clear();
                            format!("\"{}\" taken off the row (its files are in prefabs/.trash)", e.name)
                        }
                        Err(err) => format!("couldn't take it off: {err}"),
                    };
                } else {
                    props.prefabs.confirm = Some((e.name.to_string(), now));
                    tool.msg = format!("press Ctrl+Del again to take \"{}\" off MY STRUCTURES", e.name);
                }
                return;
            }
            let key = format!("prefab:{}", e.name);
            if clip.kit != key {
                clip.kit = key;
                match prefabs::load(e.name) {
                    Some((bp, a)) => {
                        clip.bp = Some(bp);
                        clip.arch = a;
                    }
                    None => {
                        clip.bp = None;
                        clip.arch.clear();
                        tool.msg = format!("couldn't load \"{}\" from prefabs/", e.name);
                    }
                }
                clip.ver += 1;
            }
        }
        // paste / kit placement
        // mountain kit rock: B the environment it weathers in, T another variation
        if e.kind == Kind::Kit && rockkit::is_module(e.name) {
            use std::sync::atomic::Ordering;
            if keys.just_pressed(KeyCode::KeyB) {
                let n = rockkit::ENVS.len() as u8;
                rockkit::ENV.store((rockkit::ENV.load(Ordering::Relaxed) + if keys.pressed(KeyCode::ShiftLeft) { n - 1 } else { 1 }) % n, Ordering::Relaxed);
                rockkit::REV.fetch_add(1, Ordering::Relaxed);
            }
            if keys.just_pressed(KeyCode::KeyT) && !ctrl {
                rockkit::VAR.fetch_add(1, Ordering::Relaxed);
                rockkit::REV.fetch_add(1, Ordering::Relaxed);
            }
            let rev = rockkit::REV.load(Ordering::Relaxed);
            if clip.rock_rev != rev {
                clip.rock_rev = rev;
                clip.kit.clear();
            }
            tool.msg = ui::live(format!("{} - {}: click to put it down, drag for one big piece; B environment, T variation, R turn, M mirror", e.name, rockkit::env_name()));
        }
        if e.kind == Kind::Kit && clip.kit != e.name {
            clip.kit = e.name.to_string();
            clip.bp = kits::kit(e.name);
            clip.arch.clear();
            clip.ver += 1;
        }
        if e.kind == Kind::Paste && (keys.just_pressed(KeyCode::BracketRight) || keys.just_pressed(KeyCode::BracketLeft)) {
            let lib = blueprint::library("blueprints");
            if !lib.is_empty() {
                let n = lib.len();
                clip.lib_i = if keys.just_pressed(KeyCode::BracketRight) { (clip.lib_i + 1) % n } else { (clip.lib_i + n - 1) % n };
                match blueprint::Blueprint::load(&lib[clip.lib_i]) {
                    Ok(bp) => {
                        clip.arch = std::fs::read_to_string(format!("{}.arch.txt", lib[clip.lib_i])).map(|t| t.lines().filter_map(arch::parse_line).collect()).unwrap_or_default();
                        tool.msg = format!("clipboard: {} ({} details)", lib[clip.lib_i], clip.arch.len());
                        clip.bp = Some(bp);
                        clip.ver += 1;
                        clip.kit.clear();
                    }
                    Err(err) => tool.msg = format!("load failed: {err}"),
                }
            }
        }
        if keys.just_pressed(KeyCode::KeyM) {
            clip.mirror = !clip.mirror;
        }
        let Some(bp) = clip.bp.as_ref() else {
            *gvis = Visibility::Hidden;
            tool.msg = "clipboard empty - select a box and Ctrl+C, or [ ] to load a saved blueprint".into();
            return;
        };
        let brd = bp.rotated_dims(rot);
        // kits and your own structures sit on the ground (with a foundation); clipboard pastes
        // stay exact
        let grounded = matches!(e.kind, Kind::Kit | Kind::Prefab) && !bp.carve;
        // mountain kit rock sinks its root into the ground and merges with the rock there
        let rock = e.kind == Kind::Kit && rockkit::is_module(e.name);
        let anchor = if grounded { bp.grounded_anchor(&vw.0, hit + IVec3::Y, rot) - IVec3::Y * if rock { rockkit::root(e.name) } else { 0 } } else { stamp::anchor_for(hit, n, brd, true, 1) + off };
        let exact = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let (anchor, gcell, pair) = paste_snap(&vw.0, anchor, hit + IVec3::Y, brd, tool.snap && !exact && !rock);
        if let Some((own, to, what)) = pair {
            snap::draw_pair(&mut gizmos, own, to);
            tool.msg = ui::live(format!("{} snaps to a building {what} (Shift: exact) - click to put it down", if grounded { e.name } else { "the paste" }));
        }
        let gkey = (Shape::Cube, -10 - clip.ver as i32, rot | ((clip.mirror as u8) << 2));
        if g.key != gkey {
            g.key = gkey;
            gmesh.0 = meshes.add(ghost_mesh(&bp.placed_solids(rot, clip.mirror)));
            gmat.0 = mats.ghost.clone();
        }
        if let Some(mut m) = smats.get_mut(&mats.ghost) {
            m.base_color = Color::srgba(0.85, 0.75, 0.45, 0.45);
        }
        gtf.translation = anchor.as_vec3() * VOXEL;
        *gvis = Visibility::Visible;
        // mountain parts: a press starts a drag; let go after a short drag (or none) and the
        // part goes down at its own size, after a long one ONE piece is built to fill the
        // rectangle (scaled, not copied)
        let mut click = grabbed(&cur) && mouse.just_pressed(MouseButton::Left);
        if rock {
            let here = (hit.as_vec3() + 0.5) * VOXEL;
            if click {
                *rockkit::DRAG.lock().unwrap() = Some(here);
            }
            click = false;
            let start = *rockkit::DRAG.lock().unwrap();
            if let Some(a) = start {
                let d = here - a;
                let long = d.x.abs().max(d.z.abs()) > 3.0;
                if mouse.pressed(MouseButton::Left) {
                    if long {
                        let y = a.y.max(here.y) + 0.4;
                        let c = [Vec3::new(a.x, y, a.z), Vec3::new(here.x, y, a.z), Vec3::new(here.x, y, here.z), Vec3::new(a.x, y, here.z)];
                        for k in 0..4 {
                            gizmos.line(c[k], c[(k + 1) % 4], Color::srgb(1.0, 0.8, 0.3));
                        }
                        *gvis = Visibility::Hidden;
                        tool.msg = ui::live(format!("{:.0} x {:.0} m - let go to build one {} this size", d.x.abs(), d.z.abs(), e.name));
                    }
                    return;
                }
                *rockkit::DRAG.lock().unwrap() = None;
                if !long {
                    click = grabbed(&cur);
                } else if let Some((w, _, dd)) = rockkit::size_of(e.name) {
                    // the part's own width and depth run along the drag as R has turned it
                    let (ax, az) = if rot & 1 == 0 { (d.x.abs(), d.z.abs()) } else { (d.z.abs(), d.x.abs()) };
                    let (mut sx, mut sz) = (ax / w, az / dd);
                    if ax < 3.0 {
                        sx = sz;
                    }
                    if az < 3.0 {
                        sz = sx;
                    }
                    let s = Vec3::new(sx.clamp(0.4, 6.0), (sx * sz).sqrt().clamp(0.4, 6.0), sz.clamp(0.4, 6.0));
                    if let Some(big) = rockkit::module_scaled(e.name, s) {
                        let mid = ((a + here) * 0.5 / VOXEL).floor().as_ivec3();
                        let at = big.grounded_anchor(&vw.0, mid + IVec3::Y, rot) - IVec3::Y * rockkit::root_scaled(e.name, s.y);
                        let ed = big.paste_union(&mut vw.0, at, rot, clip.mirror);
                        for (p, _) in &ed {
                            fl.wtr.0.activate_around(*p);
                        }
                        tool.msg = format!("built one {} at {:.0} x {:.0} x {:.0} m ({} voxels)", e.name, w * s.x, rockkit::size_of(e.name).map_or(0.0, |z| z.1) * s.y, dd * s.z, ed.len());
                        if !ed.is_empty() {
                            hist.undo.push(Step::labeled(ed, format!("{} (large)", e.name)));
                            hist.redo.clear();
                        }
                    }
                }
            }
        }
        if click {
            // the hand's moved area put down with Ctrl held, or its Ctrl+D copy: a copy
            // (SketchUp's Move + Ctrl) - a move's cut is undone first, so the original stays
            let area = bp.name == "moved area";
            let copy = area && (tool.area_copy || ctrl);
            if copy && !tool.area_copy && hist.undo.last().is_some_and(|s| s.label == "Move area (cut)") && step_history(&mut hist, &mut vw.0, false, &[], &props.pa, &mut commands).is_some() {
                hist.redo.pop();
            }
            let ed = if rock {
                bp.paste_union(&mut vw.0, anchor, rot, clip.mirror)
            } else if grounded {
                bp.paste_grounded(&mut vw.0, gcell, rot, clip.mirror)
            } else { bp.paste(&mut vw.0, anchor, rot, clip.mirror) };
            for (p, _) in &ed {
                fl.wtr.0.activate_around(*p);
            }
            let mut details = arch::placed(&clip.arch, bp.dims, anchor, rot, clip.mirror);
            // kits arrive dressed: details, room furniture and overgrowth, in the same undo step
            if e.kind == Kind::Kit && props.arch.tool.auto_dress {
                if let Some(style) = arch::dress::style_for_kit(e.name) {
                    let on = ed.iter().map(|(p, _)| *p).find(|p| {
                        let v = vw.0.get(*p);
                        v.solid() && voxel::family(v.mat) == voxel::Family::Building
                    });
                    if let Some(hitv) = on {
                        let ruin = if e.name.starts_with("Ruined") { 0.45 } else { 0.1 };
                        let seed = props.arch.tool.seed ^ (anchor.x as u32).wrapping_mul(7919) ^ (anchor.z as u32).wrapping_mul(104_729);
                        details.extend(arch::dress::dress(&vw.0, hitv, style, seed, ruin));
                    }
                }
            }
            for p in &details {
                arch::spawn_cmd(&mut commands, p.clone());
            }
            tool.msg = format!("placed {} ({} voxels, {} details)", bp.name, ed.len(), details.len());
            // a hand move ends back in the hand; a copy waits for x5 / /5 + Enter
            if area {
                tool.hand = true;
                tool.area_move = false;
                tool.area_copy = false;
                if copy {
                    tool.arr = Some(AreaArr { from: clip.src.unwrap_or(anchor), to: anchor, rot, mirror: clip.mirror, typed: String::new() });
                    props.arch.tool.arr = None;
                    tool.msg = format!("area copied ({} voxels, {} details) - type x5 + Enter for 5 copies in all, /5 for 5 evenly between", ed.len(), details.len());
                }
            }
            if !ed.is_empty() || !details.is_empty() {
                let label = if copy { "Copy area".to_string() } else { bp.name.clone() };
                hist.undo.push(Step { arch: details, ..Step::labeled(ed, label) });
                hist.redo.clear();
            }
            if e.name == "Village Hut" {
                // every house is its own: roll the next one
                clip.bp = Some(kits::village_house(noise::hash(anchor.x, anchor.y, anchor.z, 101)));
                clip.ver += 1;
            }
        }
        return;
    }
    if e.kind == Kind::Path {
        // two-click path tools: preview, then carve start -> end, chaining segments
        let r = size as f32 * VOXEL * 0.5;
        let target = surface + fwd * (tool.shift as f32).max(0.0);
        *gvis = Visibility::Hidden;
        let col = Color::srgb(0.95, 0.75, 0.3);
        gizmos.cube(Transform::from_translation(target).with_scale(Vec3::splat(r * 2.0)), col);
        if let Some(st) = tool.path_start {
            gizmos.line(st, target, col);
            gizmos.cube(Transform::from_translation(st).with_scale(Vec3::splat(r * 2.0)), Color::srgb(0.3, 0.9, 0.5));
        }
        if !grabbed(&cur) {
            return;
        }
        if mouse.just_pressed(MouseButton::Right) {
            tool.path_start = None;
            tool.msg = "path cancelled".into();
            return;
        }
        if mouse.just_pressed(MouseButton::Left) {
            match tool.path_start {
                None => {
                    tool.path_start = Some(target);
                    tool.msg = "path start set - click the end (RMB cancels, Q+wheel pushes deeper)".into();
                }
                Some(st) if shape == Shape::PathRoad => {
                    let ed = caves::road(&mut vw.0, st, surface, r);
                    if !ed.is_empty() {
                        for (p, _) in &ed {
                            fl.wtr.0.activate_around(*p);
                        }
                        hist.undo.push(Step::labeled(ed, "Road"));
                        hist.redo.clear();
                    }
                    tool.path_start = Some(surface);
                    tool.msg = format!("road graded ({:.1} m) - click to continue, RMB to stop", st.distance(surface));
                }
                Some(st) => {
                    let style = match shape {
                        Shape::PathNatural => caves::PathStyle::Natural,
                        Shape::PathMine => caves::PathStyle::Mine,
                        _ => caves::PathStyle::Crypt,
                    };
                    let ed = caves::carve(&mut vw.0, st, target, r, style, material, SEED);
                    if !ed.is_empty() {
                        for (p, _) in &ed {
                            fl.wtr.0.activate_around(*p);
                        }
                        hist.undo.push(Step::labeled(ed, e.name));
                        hist.redo.clear();
                    }
                    tool.path_start = Some(target);
                    tool.msg = format!("{} carved ({:.1} m) - click to continue, RMB to stop", e.name, st.distance(target));
                }
            }
        }
        return;
    }
    if e.kind == Kind::Water {
        let lmb = fire(MouseButton::Left, &mut tool);
        let rmb = !lmb && fire(MouseButton::Right, &mut tool);
        if !(lmb || rmb) {
            return;
        }
        let fp = stamp::footprint(shape, size, rot);
        let centre = (build_a.as_vec3() + rd.as_vec3() * 0.5) * VOXEL;
        let drain = rmb || e.name == "Drain";
        for l in &fp {
            let p = build_a + *l;
            if drain {
                fl.wtr.0.sources.remove(&p);
                fl.wtr.0.set(p, 0);
                fl.wtr.0.activate_around(p);
            } else if !fl.wtr.0.blocked(&vw.0, p) {
                if e.name.starts_with("Spring") {
                    fl.wtr.0.sources.insert(p);
                }
                fl.wtr.0.set(p, water::FULL);
                fl.wtr.0.activate_around(p);
            }
        }
        if !drain {
            fl.sp.burst(centre, 0.8, 30);
        }
        tool.msg = if drain { "drained".into() } else { format!("{} placed", e.name) };
        return;
    }
    // click and drag: press, drag across the grid, release - one undo step (a plain click is
    // a 1x1 drag). Windows, doors, walls, columns, blocks, rocks and stairs grow into ONE piece
    // spanning the drag (see `stretched`); roof slopes, stepped walls and ramps lay a straight
    // flight; the rest tile the region. Wheel while dragging adds height; the other button
    // cancels.
    // ---- the VCB after a drag is let go: typed sizes show as an outline, Enter redoes the drag
    // at that size (its step replaced: still one undo step)
    if tool.drag.is_none() {
        let last = tool.last_drag.filter(|l| l.n == hist.undo.len() && l.name == e.name);
        let merge = |l: &vcb::LastDrag, t: [Option<f32>; 3]| [t[0].or(l.dims[0]), t[1].or(l.dims[1]), t[2].or(l.dims[2])];
        if let (Some(ld), Some(t)) = (last, vcb::typed(vcb::Owner::Last)) {
            let cells = typed_cells(ld.shape, ld.size, ld.rot, ld.a0, ld.a1, ld.layers, ld.lift, merge(&ld, t), ld.fwd);
            let (lo, hi) = cells.iter().fold((IVec3::MAX, IVec3::MIN), |(lo, hi), c| (lo.min(c.2), hi.max(c.2 + stamp::rotated_dims(c.3, c.1))));
            let (mn, sz) = (lo.as_vec3() * VOXEL, (hi - lo).as_vec3() * VOXEL);
            gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), Color::srgb(0.4, 0.8, 1.0));
            tool.msg = ui::live(format!("resize the last {} to {}: typed {} m - Enter (6 / 6,3 / 6,3,4: length, width, height), Esc keeps it", ld.name, cells_text(&cells), vcb::text()));
        }
        if let (Some(ld), Some(t)) = (last, vcb::take_enter(vcb::Owner::Last)) {
            if let Some(step) = hist.undo.pop() {
                for (p, v) in step.edit.into_iter().rev() {
                    vw.0.set(p, v);
                }
            }
            let dims = merge(&ld, t);
            let cells = typed_cells(ld.shape, ld.size, ld.rot, ld.a0, ld.a1, ld.layers, ld.lift, dims, ld.fwd);
            let mut ed = stamp::Edit::new();
            for &(s, r, a, dm) in &cells {
                ed.extend(stamp::apply_box(&mut vw.0, s, dm, stamp::frame(ld.size), r, a, ld.op));
            }
            for (p, _) in &ed {
                fl.wtr.0.activate_around(*p);
            }
            let what = cells_text(&cells);
            tool.msg = format!("{} resized to {what} ({} voxels) - Y undoes it", ld.name, ed.len());
            hist.undo.push(Step::labeled(ed, format!("{} {what}", ld.name)));
            hist.redo.clear();
            tool.last_drag = Some(vcb::LastDrag { n: hist.undo.len(), dims, ..ld });
            vcb::open_window(time.elapsed_secs_f64());
            let mut c = player_center;
            player::unstick(&vw.0, &mut c);
            ptf.translation = c - Vec3::Y * player::HALF.y;
            return;
        }
    }
    if tool.drag.is_none() && (mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right)) {
        let remove = mouse.just_pressed(MouseButton::Right);
        let mut a0 = if remove || paint { rem_a } else { build_a };
        // a drag that starts on an inference point starts exactly there (no stamp grid)
        let (mut s0, mut c0) = (raw_aim, None);
        if let Some(s) = sp.filter(|s| s.exact) {
            let hs = snap::cell_at(s.p, n, false, raw_aim);
            a0 = stamp::anchor_for(hs, n, rd, !(remove || paint), 1) + off;
            s0 = s.p;
            c0 = Some(if remove || paint { hs } else { hs + n });
        }
        snap::begin(s0, c0, n);
        tool.drag = Some(Drag { a0, a1: a0, remove, layers: 0, lift: 0, shape, size, shown: None, big: false });
    }
    let Some(mut d) = tool.drag else { return };
    if d.shape != shape || d.size != size {
        tool.drag = None;
        return;
    }
    let (held, other) = if d.remove { (MouseButton::Right, MouseButton::Left) } else { (MouseButton::Left, MouseButton::Right) };
    if mouse.just_pressed(other) {
        tool.drag = None;
        tool.msg = "drag cancelled".into();
        return;
    }
    d.layers = (d.layers + inp.wheel.steps).clamp(0, 48);
    let flat_a1 = if d.remove || paint { rem_a } else { build_a };
    // growing upward as well as across: walls, doors, windows and columns follow the aim on an
    // upright plane through the click (width and height in one drag); blocks, floors and
    // rocks keep their footprint while Shift is held and the top follows the aim
    let st = stamp::rotated_dims(shape.dims(size), rot).max(IVec3::ONE);
    let cam = ctf.translation;
    let on_plane = |n: Vec3, through: Vec3| -> Option<Vec3> {
        let dn = fwd.dot(n);
        let t = if dn.abs() < 0.15 { -1.0 } else { (through - cam).dot(n) / dn };
        (t > 0.0 && t < 400.0).then(|| cam + fwd * t)
    };
    let cell = |p: Vec3| (p / VOXEL).floor().as_ivec3();
    let mid = |a: IVec3| (a.as_vec3() + Vec3::splat(0.5)) * VOXEL;
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if d.remove || paint || !stretches(shape) {
        d.a1 = flat_a1;
    } else if upright(shape) {
        let n = if shape == Shape::Column { axis_of(fwd) } else if st.x < st.z { Vec3::X } else { Vec3::Z };
        d.a1 = match on_plane(n, mid(d.a0)) {
            Some(p) => reach_to(d.a0, cell(p).max(IVec3::new(i32::MIN, d.a0.y, i32::MIN)), st),
            None => flat_a1,
        };
    } else if shift {
        if let Some(p) = on_plane(axis_of(fwd), mid(d.a1)) {
            d.lift = (cell(p).y - (d.a0.y.max(d.a1.y) + st.y - 1)).clamp(0, 96);
        }
    } else {
        d.a1 = flat_a1;
    }
    // the far end on an inference point: the box ends flush at it (an axis from the start keeps
    // the start's other coordinates); a snapped start keeps the click's stamp on the start's
    // side of its point
    if let (Some(s), Some(s0)) = (sp.filter(|s| s.exact), snap::start()) {
        let c0 = snap::start_cell().map_or(d.a0, |c| c.0);
        let c = snap::cell_toward(s.p, s0, c0);
        d.a1 = if stretches(shape) { reach_to(d.a0, c, st) } else { c };
    }
    if let Some((c0, n0)) = snap::start_cell() {
        for k in [0usize, 2] {
            if n0[k] == 0 {
                d.a0[k] = if d.a1[k] >= c0[k] { c0[k] } else { c0[k] - st[k] + 1 };
            }
        }
    }
    let mut cells = drag_cells(shape, size, rot, d.a0, d.a1, d.layers, d.lift);
    // the VCB: typed metres (6 / 6,3 / 6,3,4: length, width, height) take over the aimed box,
    // live; Enter applies it as letting go would
    let typed = vcb::typed(vcb::Owner::Drag);
    if let Some(dims) = typed {
        cells = typed_cells(shape, size, rot, d.a0, d.a1, d.layers, d.lift, dims, fwd);
    }
    let enter = vcb::take_enter(vcb::Owner::Drag).is_some();
    let lo = cells.iter().map(|c| c.2).fold(d.a0, IVec3::min);
    let view = (d.a1, d.layers, rot, paint, d.lift, vcb::key());
    if d.shown != Some(view) {
        d.shown = Some(view);
        // a huge drag previews as a box outline (re-meshing 100k ghost voxels per step hitches)
        let vol: i64 = cells.iter().map(|c| c.3.x as i64 * c.3.y as i64 * c.3.z as i64).sum();
        let mut fps: Vec<((Shape, u8, IVec3), Vec<IVec3>)> = Vec::new();
        let mut vox: Vec<IVec3> = Vec::new();
        if vol <= 400_000 {
            for &(s, r, a, dm) in &cells {
                let i = match fps.iter().position(|f| f.0 == (s, r, dm)) {
                    Some(i) => i,
                    None => {
                        fps.push(((s, r, dm), stamp::footprint_box(s, dm, stamp::frame(size), r)));
                        fps.len() - 1
                    }
                };
                vox.extend(fps[i].1.iter().map(|l| a - lo + *l));
            }
            vox.sort_unstable_by_key(|v| (v.x, v.y, v.z));
            vox.dedup();
        }
        d.big = vol > 400_000 || vox.len() > 60_000;
        if !d.big {
            gmesh.0 = meshes.add(ghost_mesh(&vox));
        }
        g.key = (shape, -2, 254);
    }
    if d.big {
        *gvis = Visibility::Hidden;
        let hi = cells.iter().map(|c| c.2 + stamp::rotated_dims(c.3, c.1)).fold(lo, IVec3::max);
        let (mn, sz) = (lo.as_vec3() * VOXEL, (hi - lo).as_vec3() * VOXEL);
        gizmos.cube(Transform::from_translation(mn + sz * 0.5).with_scale(sz), Color::srgb(0.4, 0.8, 1.0));
    } else {
        gtf.translation = lo.as_vec3() * VOXEL;
        *gvis = Visibility::Visible;
    }
    if d.remove {
        if let Some(mut m) = smats.get_mut(&mats.ghost) {
            m.base_color = Color::srgba(1.0, 0.25, 0.2, 0.45);
        }
    }
    let verb = if d.remove { "remove" } else if paint { "paint" } else { "build" };
    // one stretched piece reads as its size, a tiled region as its count
    let what = if let [(_, r, _, dm)] = cells[..] {
        let v = stamp::rotated_dims(dm, r).as_vec3() * VOXEL;
        format!("{:.1} x {:.1} x {:.1} m", v.x, v.y, v.z)
    } else {
        format!("x{}", cells.len())
    };
    let how = if d.remove || paint || !stretches(shape) {
        ""
    } else if upright(shape) {
        ", aim up to raise it"
    } else {
        ", hold Shift and aim up to raise it"
    };
    tool.msg = ui::live(format!("{} {what} - release to {verb}{how}, wheel adds height ({}), {} cancels{}", e.name, d.layers + 1, if d.remove { "LMB" } else { "RMB" }, format!("{}{}", snap::note(), vcb::note(vcb::Owner::Drag))));
    if mouse.pressed(held) && !enter {
        tool.drag = Some(d);
        return;
    }
    // released: the whole region as one undo step
    tool.drag = None;
    let op = if d.remove { Op::Remove } else if paint { Op::Tex(tool.tex) } else { Op::Add(material) };
    let mut ed = stamp::Edit::new();
    for &(s, r, a, dm) in &cells {
        ed.extend(stamp::apply_box(&mut vw.0, s, dm, stamp::frame(size), r, a, op));
    }
    let grown = cells.len() > 1 || cells[0].3 != cells[0].0.dims(size);
    if grown && !ed.is_empty() {
        let done = if d.remove { "Removed" } else if paint { "Painted" } else { "Built" };
        ui::toast(format!("{done} {} {what} - Y undoes it", e.name));
    }
    tool.msg = if grown { format!("{} {what}: {verb} ({} voxels) - Y undoes it{}", e.name, ed.len(), snap::note()) } else { String::new() };
    let tn = textures::name(tool.tex);
    if paint && !d.remove {
        let at = Some(vw.0.get(hit).mat).filter(|m| *m != 0);
        tool.msg = if ed.is_empty() { texpaint::nothing_msg(tool.tex, at) } else { format!("painted {} voxel{} {tn} - Y undoes it", ed.len(), if ed.len() == 1 { "" } else { "s" }) };
    }
    if !ed.is_empty() {
        for (p, _) in &ed {
            fl.wtr.0.activate_around(*p);
        }
        let label = if paint && !d.remove { format!("Paint {tn}") } else if grown { format!("{} {what}", e.name) } else { e.name.to_string() };
        hist.undo.push(Step::labeled(ed, label));
        hist.redo.clear();
        // typed sizes resize it for a few seconds (vcb.rs)
        tool.last_drag = Some(vcb::LastDrag { shape, size, rot, a0: d.a0, a1: d.a1, layers: d.layers, lift: d.lift, op, fwd, name: e.name, n: hist.undo.len(), dims: typed.unwrap_or([None; 3]) });
        vcb::open_window(time.elapsed_secs_f64());
        let mut c = player_center;
        player::unstick(&vw.0, &mut c);
        ptf.translation = c - Vec3::Y * player::HALF.y;
    }
}

/// Stamp placements (shape, rotation, anchor, shape-space size) for a drag from anchor `a0`
/// to `a1`. Windows, doors, walls, columns, blocks, floors, rocks and stairs grow into one
/// piece spanning the drag (`stretched`, `stretched_stair`). Roof slopes, stepped walls and
/// ramps lay a straight flight: turned to climb the way you drag (or to descend when you
/// drag down onto lower ground), one stamp per step, repeated across the drag for width;
/// ramps are filled underneath. Other shapes tile their box across the region, plus
/// `layers` extra rows upward.
fn drag_cells(shape: Shape, size: i32, rot: u8, a0: IVec3, a1: IVec3, layers: i32, lift: i32) -> Vec<(Shape, u8, IVec3, IVec3)> {
    let base = shape.dims(size);
    let st = stamp::rotated_dims(base, rot).max(IVec3::ONE);
    let max = (250_000 / (st.x * st.y * st.z)).clamp(1, 4096) as usize;
    let d = a1 - a0;
    // a click (or a drag still inside the first stamp) places one stamp; a stretching shape
    // grows from the first voxel the drag moves, since its far end lands on the aimed cell
    let inside = if stretches(shape) { d == IVec3::ZERO } else { d.x.abs() < st.x && d.y.abs() < st.y && d.z.abs() < st.z };
    if inside && layers == 0 && lift == 0 {
        return vec![(shape, rot, a0, base)];
    }
    if shape == Shape::Stair && (d.x.abs() >= st.x || d.z.abs() >= st.z) {
        return vec![stretched_stair(size, rot, a0, a1)];
    }
    if stretches(shape) {
        return vec![stretched(shape, size, rot, a0, a1, layers, lift)];
    }
    let mut out = Vec::new();
    if let Some(fill) = flight_fill(shape) {
        if d.x.abs() >= st.x || d.z.abs() >= st.z {
            let (ax, pa) = if d.x.abs() >= d.z.abs() { (0usize, 2usize) } else { (2, 0) };
            let dir = if d[ax] < 0 { -1 } else { 1 };
            let down = d.y < 0;
            let mut want = IVec3::ZERO;
            want[ax] = if down { -dir } else { dir };
            let (r, climb) = (0..4u8).find_map(|r| rise_axis(shape, size, r).filter(|(v, _)| *v == want).map(|(_, c)| (r, c))).unwrap_or((rot, st.y));
            let st = stamp::rotated_dims(shape.dims(size), r).max(IVec3::ONE);
            let n = (d[ax].abs() / st[ax]).min(128);
            let m = (d[pa].abs() / st[pa]).min(64);
            let wdir = if d[pa] < 0 { -1 } else { 1 };
            let rise = if down { -climb } else { climb };
            let steps: Vec<IVec3> = (0..=n)
                .map(|k| {
                    let mut a = a0;
                    a[ax] += k * dir * st[ax];
                    a.y += k * rise;
                    a
                })
                .collect();
            let floor = steps.iter().map(|a| a.y).min().unwrap_or(a0.y);
            for j in 0..=m {
                let mut w = IVec3::ZERO;
                w[pa] = j * wdir * st[pa];
                for a in &steps {
                    out.push((shape, r, *a + w, base));
                    if let Some(f) = fill {
                        // fill boxes are step-sized; the top one ends exactly under the step
                        let mut y = floor;
                        while y < a.y {
                            out.push((f, r, IVec3::new(a.x, y.min(a.y - st.y), a.z) + w, f.dims(size)));
                            y += st.y;
                        }
                    }
                    if out.len() >= max {
                        return out;
                    }
                }
            }
            return out;
        }
    }
    let n = IVec3::new(d.x / st.x, d.y / st.y, d.z / st.z);
    let lo = n.min(IVec3::ZERO).max(IVec3::splat(-63));
    let hi = (n.max(IVec3::ZERO) + IVec3::new(0, layers, 0)).min(IVec3::splat(63));
    for k in lo.z..=hi.z {
        for j in lo.y..=hi.y {
            for i in lo.x..=hi.x {
                out.push((shape, rot, a0 + IVec3::new(i, j, k) * st, base));
                if out.len() >= max {
                    return out;
                }
            }
        }
    }
    out
}

/// Snapping together for the Paste / Kit ghost (a clipboard, a kit, the hand's moved or copied
/// area): the box's corners meet building corners nearby, or its sides sit flush (snap::flush;
/// Shift or X: exact). Returns the anchor and the cell a grounded kit goes down at, both moved,
/// and the pair that joins (for the marker).
fn paste_snap(w: &voxel::World, anchor: IVec3, cell: IVec3, dims: IVec3, on: bool) -> (IVec3, IVec3, Option<(Vec3, Vec3, &'static str)>) {
    if !on {
        return (anchor, cell, None);
    }
    match snap::flush(w, anchor, dims, 4) {
        Some((off, own, to, what)) => {
            let o = IVec3::new(off.x, 0, off.z);
            (anchor + o, cell + o, Some((own, to, what)))
        }
        None => (anchor, cell, None),
    }
}

/// Snapping together for a structure about to go down at `c` (turned `r`): its footprint's
/// corners meet building corners nearby (snap::flush). The moved cell and the pair.
fn gen_snap(w: &voxel::World, bp: &blueprint::Blueprint, c: IVec3, r: u8) -> (IVec3, Option<(Vec3, Vec3, &'static str)>) {
    match snap::flush(w, bp.grounded_anchor(w, c, r), bp.rotated_dims(r), 4) {
        Some((off, own, to, what)) => (c + IVec3::new(off.x, 0, off.z), Some((own, to, what))),
        None => (c, None),
    }
}

/// The VCB on a voxel drag: the box at typed sizes in metres (None keeps the dragged size) -
/// along the drag's main axis (a wall's run; for a plain click, across the view), across it (a
/// wall's thickness) and up, from the click's stamp. Stretching shapes take the sizes exactly
/// (up to 64 x 48 x 64 m); stairs, flights and tiled stamps take as many stamps as fit.
#[allow(clippy::too_many_arguments)]
fn typed_cells(shape: Shape, size: i32, rot: u8, a0: IVec3, a1: IVec3, layers: i32, lift: i32, dims: [Option<f32>; 3], fwd: Vec3) -> Vec<(Shape, u8, IVec3, IVec3)> {
    let st = stamp::rotated_dims(shape.dims(size), rot).max(IVec3::ONE);
    let vox = |m: f32| ((m / VOXEL).round() as i32).max(1);
    let d = a1 - a0;
    let ax = if matches!(shape, Shape::Wall | Shape::NarrowWall | Shape::DoorFrame | Shape::WindowFrame) {
        if st.x < st.z { 2 } else { 0 }
    } else if d.x != 0 || d.z != 0 {
        if d.x.abs() >= d.z.abs() { 0 } else { 2 }
    } else if fwd.x.abs() >= fwd.z.abs() {
        2
    } else {
        0
    };
    let pa = 2 - ax;
    // the way each grows: the drag's, else to the right of the view and into it
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    let way = |dv: i32, f: f32| if dv != 0 { dv.signum() } else if f < 0.0 { -1 } else { 1 };
    let (wa, wp) = (way(d[ax], right[ax]), way(d[pa], fwd[pa]));
    if stretches(shape) {
        let (_, _, mut lo, sd) = stretched(shape, size, rot, a0, a1, layers, lift);
        let mut rd = stamp::rotated_dims(sd, rot);
        let mut span = |k: usize, n: i32, w: i32| {
            lo[k] = if w > 0 { a0[k] } else { a0[k] + st[k] - n };
            rd[k] = n;
        };
        if let Some(m) = dims[0] {
            let n = vox(m).min(128);
            span(ax, n, wa);
            if shape == Shape::Column && dims[1].is_none() {
                span(pa, n, wp);
            }
        }
        if let Some(m) = dims[1] {
            span(pa, vox(m).min(128), wp);
        }
        if let Some(m) = dims[2] {
            rd.y = vox(m).min(96);
        }
        return vec![(shape, rot, lo, stamp::rotated_dims(rd, rot))];
    }
    let fit = |m: f32, k: usize| (vox(m) as f32 / st[k] as f32).round().max(1.0) as i32;
    let (mut b, mut layers) = (a1, layers);
    if let Some(m) = dims[0] {
        b[ax] = a0[ax] + wa * if shape == Shape::Stair { (vox(m) - st[ax]).max(0) } else { (fit(m, ax) - 1) * st[ax] };
    }
    if let Some(m) = dims[1] {
        b[pa] = a0[pa] + wp * if shape == Shape::Stair { (vox(m) - st[pa]).max(0) } else { (fit(m, pa) - 1) * st[pa] };
    }
    if let Some(m) = dims[2] {
        if shape != Shape::Stair && flight_fill(shape).is_none() {
            b.y = a0.y;
            layers = fit(m, 1) - 1;
        }
    }
    drag_cells(shape, size, rot, a0, b, layers, lift)
}

/// A drag's size for messages: one piece's box in metres, or how many stamps it tiles.
fn cells_text(cells: &[(Shape, u8, IVec3, IVec3)]) -> String {
    if let [(_, r, _, dm)] = cells[..] {
        let v = stamp::rotated_dims(dm, r).as_vec3() * VOXEL;
        format!("{:.1} x {:.1} x {:.1} m", v.x, v.y, v.z)
    } else {
        format!("x{}", cells.len())
    }
}

/// Shapes a drag grows into one piece spanning the dragged box (a wide window, a tall door, a
/// long wall, a big column or block, one big rock) instead of a grid of copies.
fn stretches(shape: Shape) -> bool {
    matches!(
        shape,
        Shape::Cube | Shape::Foundation | Shape::Wall | Shape::NarrowWall | Shape::Column | Shape::Ceiling | Shape::DoorFrame | Shape::WindowFrame | Shape::TerrainCube | Shape::TerrainBox | Shape::Rock | Shape::Disc
    )
}

/// One stamp stretched over the dragged box, from the click's stamp to the release's; the
/// wheel adds height a stamp at a time, `lift` a voxel at a time (up to 64 x 48 x 64 m). Walls, doors and windows keep
/// their thickness on the line the drag started from (a window or door keeps its frame's
/// border, see `stamp::frame`), a column grows square, floors and discs keep their depth.
fn stretched(shape: Shape, size: i32, rot: u8, a0: IVec3, a1: IVec3, layers: i32, lift: i32) -> (Shape, u8, IVec3, IVec3) {
    let st = stamp::rotated_dims(shape.dims(size), rot).max(IVec3::ONE);
    let mut lo = a0.min(a1);
    let mut rd = (a0.max(a1) + st - lo).min(IVec3::new(128, 96, 128));
    match shape {
        Shape::Wall | Shape::NarrowWall | Shape::DoorFrame | Shape::WindowFrame => {
            let thin = if st.x < st.z { 0 } else { 2 };
            lo[thin] = a0[thin];
            rd[thin] = st[thin];
        }
        Shape::Column => {
            let side = rd.x.max(rd.z);
            (rd.x, rd.z) = (side, side);
        }
        Shape::Ceiling | Shape::Foundation | Shape::Disc => {
            lo.y = a0.y;
            rd.y = st.y;
        }
        _ => {}
    }
    rd.y = (rd.y + layers * st.y + lift).min(96);
    (shape, rot, lo, stamp::rotated_dims(rd, rot))
}

/// Shapes a drag grows on an upright plane through the click: width and height together.
fn upright(shape: Shape) -> bool {
    matches!(shape, Shape::Wall | Shape::NarrowWall | Shape::WindowFrame | Shape::DoorFrame | Shape::Column)
}

/// The horizontal axis a view looks most along: the normal of an upright plane facing it.
fn axis_of(fwd: Vec3) -> Vec3 {
    if fwd.x.abs() >= fwd.z.abs() { Vec3::X } else { Vec3::Z }
}

/// The far anchor that ends a stretched box exactly on the aimed cell `c`, whichever way it
/// lies from the click's stamp at `a0`.
fn reach_to(a0: IVec3, c: IVec3, st: IVec3) -> IVec3 {
    let mut a = c;
    for k in 0..3 {
        if c[k] > a0[k] {
            a[k] = (c[k] - st[k] + 1).max(a0[k]);
        }
    }
    a
}

/// A stair dragged out: one stair along the drag at the stamp's pitch, climbing the way you
/// drag (or descending, its top at the start, when you drag down onto lower ground) and as
/// wide as the drag is across; solid underneath.
fn stretched_stair(size: i32, rot: u8, a0: IVec3, a1: IVec3) -> (Shape, u8, IVec3, IVec3) {
    let base = Shape::Stair.dims(size);
    let d = a1 - a0;
    let (ax, pa) = if d.x.abs() >= d.z.abs() { (0usize, 2usize) } else { (2, 0) };
    let dir = if d[ax] < 0 { -1 } else { 1 };
    let down = d.y < 0;
    let mut want = IVec3::ZERO;
    want[ax] = if down { -dir } else { dir };
    let st0 = stamp::rotated_dims(base, rot).max(IVec3::ONE);
    let (r, climb) = (0..4u8).find_map(|r| rise_axis(Shape::Stair, size, r).filter(|(v, _)| *v == want).map(|(_, c)| (r, c))).unwrap_or((rot, st0.y));
    let st = stamp::rotated_dims(base, r).max(IVec3::ONE);
    let run = (d[ax].abs() + st[ax]).min(128);
    let h = (run * climb / st[ax]).clamp(st.y, 96);
    let mut lo = a0.min(a1);
    lo.y = if down { a0.y + st.y - h } else { a0.y };
    let mut rd = IVec3::ZERO;
    rd[ax] = run;
    rd[pa] = (d[pa].abs() + st[pa]).min(128);
    rd.y = h;
    (Shape::Stair, r, lo, stamp::rotated_dims(rd, r))
}

/// Horizontal unit direction a shape's top climbs toward in placed space, and how far it
/// climbs over one stamp (voxels), read off its footprint; None for level-topped shapes.
fn rise_axis(shape: Shape, size: i32, rot: u8) -> Option<(IVec3, i32)> {
    let fp = stamp::footprint(shape, size, rot);
    let rd = stamp::rotated_dims(shape.dims(size), rot);
    let top = |ax: usize, i: i32| fp.iter().filter(|p| p[ax] == i).map(|p| p.y).max();
    let mut best: Option<(IVec3, i32)> = None;
    for ax in [0usize, 2] {
        if let (Some(a), Some(b)) = (top(ax, 0), top(ax, rd[ax] - 1)) {
            let c = b - a;
            if c != 0 && best.is_none_or(|(_, bc)| c.abs() + 1 > bc) {
                let mut v = IVec3::ZERO;
                v[ax] = c.signum();
                best = Some((v, c.abs() + 1));
            }
        }
    }
    best
}

/// Shapes that lay as flights when dragged, and what fills under each step (None = open).
fn flight_fill(shape: Shape) -> Option<Option<Shape>> {
    match shape {
        Shape::Stair => Some(Some(Shape::Cube)),
        Shape::FlatRamp | Shape::SteepRamp => Some(Some(Shape::TerrainCube)),
        Shape::RoofSide | Shape::SteppedWall => Some(None),
        _ => None,
    }
}

#[cfg(test)]
mod drag_tests {
    use super::*;

    /// The VCB: "6,3,4" on a one-voxel block click is 6 m across the view, 4 m tall and 3 m
    /// into it (12 x 8 x 6 voxels); a wall dragged along its run takes "6,,3" as 6 m long and
    /// 3 m tall at its own thickness, from the click.
    #[test]
    fn typed_sizes_set_the_dragged_box_in_metres() {
        let c = typed_cells(Shape::Cube, 1, 0, IVec3::ZERO, IVec3::ZERO, 0, 0, [Some(6.0), Some(3.0), Some(4.0)], Vec3::Z);
        assert_eq!(c.len(), 1);
        assert_eq!(stamp::rotated_dims(c[0].3, c[0].1), IVec3::new(12, 8, 6));
        let st = stamp::rotated_dims(Shape::Wall.dims(8), 0).max(IVec3::ONE);
        let thin = if st.x < st.z { 0 } else { 2 };
        let along = 2 - thin;
        let mut a1 = IVec3::ZERO;
        a1[along] = 5;
        let c = typed_cells(Shape::Wall, 8, 0, IVec3::ZERO, a1, 0, 0, [Some(6.0), None, Some(3.0)], Vec3::Z);
        let rd = stamp::rotated_dims(c[0].3, c[0].1);
        assert_eq!((rd[along], rd.y, rd[thin], c[0].2), (12, 6, st[thin], IVec3::ZERO));
        assert_eq!(cells_text(&c), format!("{:.1} x 3.0 x {:.1} m", rd.x as f32 * VOXEL, rd.z as f32 * VOXEL));
    }

    /// A stair dragged 5 stamps along +x is one stair 6 stamps long, rising along +x at the
    /// stamp's pitch, solid underneath.
    #[test]
    fn stair_drag_stretches_one_rising_stair() {
        let s = 4;
        let cells = drag_cells(Shape::Stair, s, 0, IVec3::ZERO, IVec3::new(5 * s, 0, 0), 0, 0);
        assert_eq!(cells.len(), 1);
        let (sh, r, lo, d) = cells[0];
        assert_eq!((sh, lo), (Shape::Stair, IVec3::ZERO));
        assert_eq!(stamp::rotated_dims(d, r), IVec3::new(6 * s, 6 * s, s));
        assert_eq!(rise_axis(Shape::Stair, s, r).map(|r| r.0), Some(IVec3::X));
        let fp = stamp::footprint_box(sh, d, stamp::frame(s), r);
        assert_eq!(fp.iter().filter(|p| p.y == 0 && p.z == 0).count(), (6 * s) as usize);
    }

    /// Dragging down onto lower ground descends: the top stays at the start and the stair
    /// climbs back up toward it.
    #[test]
    fn stair_drag_down_descends() {
        let s = 4;
        let cells = drag_cells(Shape::Stair, s, 0, IVec3::ZERO, IVec3::new(0, -20, 3 * s), 0, 0);
        assert_eq!(cells.len(), 1);
        let (_, r, lo, d) = cells[0];
        assert_eq!(rise_axis(Shape::Stair, s, r).map(|r| r.0), Some(IVec3::NEG_Z));
        assert_eq!(lo, IVec3::new(0, -3 * s, 0));
        assert_eq!(stamp::rotated_dims(d, r), IVec3::new(s, 4 * s, 4 * s));
    }

    /// A window frame dragged along a wall is one wide window: a single opening inside the
    /// frame's own border, the wall's thickness kept when the aim wanders off its line.
    #[test]
    fn window_drag_makes_one_wide_window() {
        let s = 4;
        let cells = drag_cells(Shape::WindowFrame, s, 0, IVec3::ZERO, IVec3::new(3 * s, 0, 2), 0, 0);
        assert_eq!(cells.len(), 1);
        let (sh, r, lo, d) = cells[0];
        assert_eq!(lo, IVec3::ZERO);
        assert_eq!(stamp::rotated_dims(d, r), IVec3::new(4 * s, s, 1));
        let fp = stamp::footprint_box(sh, d, stamp::frame(s), r);
        assert_eq!(fp.iter().filter(|p| p.y == s / 2).count(), 2);
    }

    /// A column dragged across the floor grows into one square column; the wheel adds height.
    #[test]
    fn column_drag_grows_one_square_column() {
        let s = 4;
        let cells = drag_cells(Shape::Column, s, 0, IVec3::ZERO, IVec3::new(3, 0, 1), 1, 0);
        assert_eq!(cells.len(), 1);
        let (_, r, lo, d) = cells[0];
        assert_eq!(lo, IVec3::ZERO);
        assert_eq!(stamp::rotated_dims(d, r), IVec3::new(4, 2 * s, 4));
    }

    /// A block dragged across a floor is one block; the wheel stacks it higher.
    #[test]
    fn block_drag_is_one_block() {
        let s = 2;
        let cells = drag_cells(Shape::Cube, s, 0, IVec3::ZERO, IVec3::new(3 * s, 0, -2 * s), 2, 0);
        assert_eq!(cells.len(), 1);
        let (_, r, lo, d) = cells[0];
        assert_eq!(lo, IVec3::new(0, 0, -2 * s));
        assert_eq!(stamp::rotated_dims(d, r), IVec3::new(4 * s, 3 * s, 3 * s));
    }

    /// Roof slopes still lay a flight of stamps (a roof is built along its ridge).
    #[test]
    fn roof_drag_still_lays_a_flight() {
        let s = 4;
        let cells = drag_cells(Shape::RoofSide, s, 0, IVec3::ZERO, IVec3::new(0, 0, 3 * s), 0, 0);
        assert!(cells.len() > 1);
        assert!(cells.iter().all(|c| c.3 == Shape::RoofSide.dims(s)));
    }

    /// A window dragged up and across its wall's plane grows wide and tall at once: the box
    /// ends exactly on the aimed cell.
    #[test]
    fn upright_drag_grows_width_and_height_together() {
        let s = 4;
        let st = stamp::rotated_dims(Shape::WindowFrame.dims(s), 0);
        let a1 = reach_to(IVec3::ZERO, IVec3::new(10, 6, 0), st);
        let cells = drag_cells(Shape::WindowFrame, s, 0, IVec3::ZERO, a1, 0, 0);
        let (_, r, lo, d) = cells[0];
        assert_eq!(lo, IVec3::ZERO);
        assert_eq!(stamp::rotated_dims(d, r), IVec3::new(11, 7, 1));
    }

    /// Shift's lift raises a dragged block by whole voxels on top of its footprint.
    #[test]
    fn lift_raises_a_dragged_block() {
        let s = 2;
        let cells = drag_cells(Shape::Foundation, s, 0, IVec3::ZERO, IVec3::new(3 * s, 0, 0), 0, 5);
        let (_, r, _, d) = cells[0];
        assert_eq!(stamp::rotated_dims(d, r), IVec3::new(4 * s, 1 + 5, s));
    }
}

fn to_mesh(md: mesher::MeshData) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, md.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, md.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, md.col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, md.uv0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, md.uv1)
        .with_inserted_indices(Indices::U32(md.idx))
}

fn water_tick(time: Res<Time>, mut clock: Local<f32>, mut wtr: ResMut<Wtr>, vw: Res<Vw>, mut sp: ResMut<Splashes>) {
    let _t = bench::Span::on(&bench::WATER_NS);
    // one generation of the water front every 0.05 s, shared out over the frames in between:
    // a big flowing front costs a little every frame instead of a hitch every third one
    *clock += time.delta_secs();
    let share = (*clock / 0.05).min(1.0);
    *clock = 0.0;
    let budget = ((wtr.0.active.len() as f32 * share).ceil() as usize).min(12_000);
    if budget > 0 {
        wtr.0.step(&vw.0, budget.max(64));
    }
    let falls = std::mem::take(&mut wtr.0.falls);
    for (i, (p, s)) in falls.into_iter().enumerate() {
        if i % 3 == 0 && sp.drops.len() < 4500 {
            sp.burst(p, s * 0.6, 2);
        }
    }
}

/// Water meshes in flight: (chunk, version, mesh task).
#[derive(Default)]
struct WaterTasks(Vec<(IVec3, u32, bevy::tasks::Task<water::WaterMesh>)>, bevy::platform::collections::HashMap<IVec3, u32>);

#[allow(clippy::too_many_arguments)]
fn remesh_water(mut commands: Commands, mut wtr: ResMut<Wtr>, vw: Res<Vw>, mut ents: ResMut<WaterEnts>, mut meshes: ResMut<Assets<Mesh>>, mats: Res<Mats>, time: Res<Time>, mut last: Local<bevy::platform::collections::HashMap<IVec3, f64>>, mut tasks: Local<WaterTasks>, (epoch, mut seen): (Res<persistence::WorldEpoch>, Local<u64>)) {
    let _t = bench::Span::on(&bench::WMESH_NS);
    if *seen != epoch.0 {
        *tasks = WaterTasks::default();
        last.clear();
        *seen = epoch.0;
    }
    // each water chunk re-meshes at most every 0.05 s (the water's generation), however often
    // the per-frame water steps mark it; up to 4 chunks a frame. The main thread only reads
    // what a mesh needs (`Water::pad`); workers build it (meshing here cost 14-25 ms a frame
    // once a spring's water had spread), and only a chunk's latest mesh is kept
    let now = time.elapsed_secs_f64();
    let keys: Vec<IVec3> = wtr.0.dirty.iter().copied().filter(|k| time.delta().is_zero() || last.get(k).is_none_or(|t| now - t >= 0.05)).take(4).collect();
    if last.len() > 4096 {
        last.retain(|_, t| now - *t < 1.0);
    }
    let pool = bevy::tasks::AsyncComputeTaskPool::get();
    let mut done: Vec<(IVec3, water::WaterMesh)> = Vec::new();
    for k in keys {
        last.insert(k, now);
        wtr.0.dirty.remove(&k);
        let ver = {
            let v = tasks.1.entry(k).or_insert(0);
            *v += 1;
            *v
        };
        match wtr.0.pad(&vw.0, k) {
            Some(pad) => tasks.0.push((k, ver, pool.spawn(async move { water::mesh_pad(&pad) }))),
            None => done.push((k, Default::default())),
        }
    }
    // keeper K1-L2: the task versions of unloaded chunks were never dropped (one per chunk ever wet)
    if tasks.1.len() > 4096 {
        let WaterTasks(list, vers) = &mut *tasks;
        vers.retain(|k, _| wtr.0.chunks.contains_key(k) || wtr.0.dirty.contains(k) || list.iter().any(|(q, ..)| q == k));
    }
    let WaterTasks(list, vers) = &mut *tasks;
    list.retain_mut(|(k, v, t)| match bevy::tasks::block_on(bevy::tasks::poll_once(t)) {
        Some(m) => {
            if vers.get(k) == Some(v) {
                done.push((*k, m));
            }
            false
        }
        None => true,
    });
    // capture readiness (shots.rs); a frozen capture clock (zero delta) skips the 0.05 s throttle
    shots::WATER_PENDING.store(list.len() + wtr.0.dirty.len(), std::sync::atomic::Ordering::Relaxed);
    for (k, (pos, nrm, col, idx)) in done {
        // keeper K1-L1: a mesh that finishes after streaming unloaded its chunk spawned an entity no
        // unload pass ever saw again (teleport churn leaked entities, meshes, RAM and VRAM)
        if idx.is_empty() || !wtr.0.chunks.contains_key(&k) {
            if let Some(e) = ents.0.remove(&k) {
                commands.entity(e).despawn();
            }
            continue;
        }
        let m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_indices(Indices::U32(idx));
        let h = meshes.add(m);
        match ents.0.get(&k) {
            Some(&e) => {
                commands.entity(e).insert(Mesh3d(h));
            }
            None => {
                let e = commands
                    .spawn((Mesh3d(h), MeshMaterial3d(mats.water.clone()), Transform::from_translation((k * CS).as_vec3() * VOXEL), NotShadowCaster))
                    .id();
                ents.0.insert(k, e);
            }
        }
    }
}

/// Murky teal fog when the camera is below a water surface.
fn underwater(wtr: Res<Wtr>, tool: Res<Tool>, sky: Option<Res<sky::SkyPaint>>, mut cam: Query<(&Transform, &mut DistanceFog), With<CamRig>>) {
    // fog darkens with the daylight so distant mountains don't glow at night
    let haze = sky.as_ref().map(|s| s.haze).unwrap_or_default();
    let day = sky.map(|s| noise::smoothstep(-0.1, 0.2, s.sun_el)).unwrap_or(1.0);
    let k = 0.08 + 0.92 * day;
    let Ok((t, mut fog)) = cam.single_mut() else { return };
    if tool.map_mode {
        fog.falloff = FogFalloff::Exponential { density: 0.0002 };
        return;
    }
    let p = (t.translation / VOXEL).floor().as_ivec3();
    let l = wtr.0.get(p);
    let under = l > 0 && (t.translation.y / VOXEL - p.y as f32) < l as f32 / 255.0;
    if under {
        fog.color = Color::srgba(0.04, 0.10, 0.11, 1.0);
        fog.falloff = FogFalloff::Exponential { density: 0.25 };
    } else {
        // the scene's haze (sky studio: H / G / C, saved with the level), dimmed with the daylight
        fog.color = Color::srgba(haze.color[0] * k, haze.color[1] * k, haze.color[2] * k + 0.02 * (1.0 - day), 1.0);
        fog.falloff = haze.falloff();
    }
}

/// Logs average FPS and streaming stats every 2 seconds.
/// Worker threads: chunk generation and meshing run on the async compute pool, which Bevy caps
/// at 4 threads; streaming the great mountain wants about half the cores (file IO needs few).
fn task_pools() -> TaskPoolOptions {
    use bevy::app::TaskPoolThreadAssignmentPolicy as Policy;
    let mut o = TaskPoolOptions::default();
    o.io = Policy { min_threads: 1, max_threads: 2, percent: 0.125, on_thread_spawn: None, on_thread_destroy: None };
    // (WP_ASYNC_THREADS=n tries another count in perf runs)
    let max = std::env::var("WP_ASYNC_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(8);
    o.async_compute = Policy { min_threads: 2.min(max), max_threads: max, percent: 0.45, on_thread_spawn: None, on_thread_destroy: None };
    o
}

fn perf_log(time: Res<Time>, mut acc: Local<(f32, u32)>, vw: Res<Vw>, wtr: Res<Wtr>, st: Res<streaming::Streamer>) {
    acc.0 += time.delta_secs();
    acc.1 += 1;
    if acc.0 >= 2.0 {
        info!(
            "perf: {:.1} fps | chunks {} dirty {} meshed {} | water chunks {} dirty {} active {} | busy {}",
            acc.1 as f32 / acc.0,
            vw.0.chunks.len(),
            vw.0.dirty.len(),
            st.meshed.len(),
            wtr.0.chunks.len(),
            wtr.0.dirty.len(),
            wtr.0.active.len(),
            st.busy
        );
        *acc = (0.0, 0);
    }
}


fn save_water(w: &water::Water, path: &str) -> std::io::Result<usize> {
    let mut out: Vec<u8> = b"WPW1".to_vec();
    out.extend((w.chunks.len() as u32).to_le_bytes());
    for (k, ch) in &w.chunks {
        for c in [k.x, k.y, k.z] {
            out.extend(c.to_le_bytes());
        }
        let mut runs: Vec<u8> = Vec::new();
        let mut i = 0;
        while i < ch.len() {
            let v = ch[i];
            let mut n = 1;
            while i + n < ch.len() && n < u16::MAX as usize && ch[i + n] == v {
                n += 1;
            }
            runs.extend((n as u16).to_le_bytes());
            runs.push(v);
            i += n;
        }
        out.extend((runs.len() as u32).to_le_bytes());
        out.extend(runs);
    }
    out.extend((w.sources.len() as u32).to_le_bytes());
    for s in &w.sources {
        for c in [s.x, s.y, s.z] {
            out.extend(c.to_le_bytes());
        }
    }
    std::fs::write(path, out)?;
    Ok(w.chunks.len())
}

fn load_water(w: &mut water::Water, path: &str) -> std::io::Result<usize> {
    let b = std::fs::read(path)?;
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "bad water file");
    if b.len() < 8 || &b[0..4] != b"WPW1" {
        return Err(bad());
    }
    let rd = |o: usize| -> Result<u32, std::io::Error> { b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or_else(bad) };
    let n = rd(4)? as usize;
    let mut o = 8;
    let mut loaded = water::Water::new(w.max);
    let vol = (CS * CS * CS) as usize;
    for _ in 0..n {
        let k = IVec3::new(rd(o)? as i32, rd(o + 4)? as i32, rd(o + 8)? as i32);
        let len = rd(o + 12)? as usize;
        o += 16;
        let runs = b.get(o..o + len).ok_or_else(bad)?;
        o += len;
        if len % 3 != 0 || loaded.chunks.contains_key(&k) { return Err(bad()); }
        let mut ch = vec![0u8; vol];
        let mut i = 0;
        for r in runs.chunks_exact(3) {
            let cnt = u16::from_le_bytes([r[0], r[1]]) as usize;
            if cnt == 0 || cnt > vol - i { return Err(bad()); }
            for j in i..i + cnt {
                ch[j] = r[2];
            }
            i += cnt;
        }
        if i != vol { return Err(bad()); }
        loaded.chunks.insert(k, ch);
        loaded.dirty.insert(k);
    }
    let ns = rd(o)? as usize;
    o += 4;
    for _ in 0..ns {
        let p = IVec3::new(rd(o)? as i32, rd(o + 4)? as i32, rd(o + 8)? as i32);
        o += 12;
        loaded.sources.insert(p);
        loaded.activate_around(p);
    }
    if o != b.len() { return Err(bad()); }
    *w = loaded;
    Ok(n)
}

/// Round facings follow the voxel work behind them: after an edit (a new undo step) the
/// generated facings round the edited blocks are re-cut to it (a breach, a collapse, a
/// doorway carved by hand shows through the smooth skin), folded into that same step so one
/// undo puts both back. Only fresh steps (numbered, newer than any seen): a redo brings its
/// re-cut facings back with it. Facings the step itself made or removed are left alone.
fn reface_after_edits(mut hist: ResMut<History>, vw: Res<Vw>, pieces: Query<(&arch::Piece, &arch::PieceBounds)>, mut commands: Commands, mut seen: Local<u32>) {
    if hist.next_id < *seen {
        *seen = 0;
    }
    let Some(step) = hist.undo.last() else { return };
    if step.id == 0 || step.id <= *seen {
        return;
    }
    *seen = step.id;
    if step.edit.is_empty() {
        return;
    }
    let (lo, hi) = step.edit.iter().fold((IVec3::MAX, IVec3::MIN), |(a, b), (p, _)| (a.min(*p), b.max(*p)));
    let (lo_m, hi_m) = ((lo - IVec3::ONE).as_vec3() * VOXEL, (hi + IVec3::splat(2)).as_vec3() * VOXEL);
    let (mut news, mut dels) = (Vec::new(), Vec::new());
    for (p, b) in &pieces {
        if p.def != "Round Facing" || b.1.x < lo_m.x || b.0.x > hi_m.x || b.1.y < lo_m.y || b.0.y > hi_m.y || b.1.z < lo_m.z || b.0.z > hi_m.z {
            continue;
        }
        if step.arch.iter().chain(&step.arch_del).any(|q| q.id == p.id) {
            continue;
        }
        if let Some(mut q) = arch::round::refaced(p, &vw.0) {
            q.id = arch::new_id();
            arch::despawn_cmd(&mut commands, p.id);
            arch::spawn_cmd(&mut commands, q.clone());
            news.push(q);
            dels.push(p.clone());
        }
    }
    if let (false, Some(s)) = (news.is_empty(), hist.undo.last_mut()) {
        s.arch.extend(news);
        s.arch_del.extend(dels);
    }
}

/// F5 saves the whole level (edited terrain, water + springs, pawns, painted sky);
/// F9 loads it back. (Inside Sky Studio, F5/F9 handle only the sky.)
#[allow(clippy::too_many_arguments)]
fn level_io(
    keys: Res<ButtonInput<KeyCode>>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut tool: ResMut<Tool>,
    mut vw: ResMut<Vw>,
    mut wtr: ResMut<Wtr>,
    mut wents: ResMut<WaterEnts>,
    mut ents: ResMut<ChunkEnts>,
    mut st: ResMut<streaming::Streamer>,
    mats: Res<Mats>,
    mut sky: Option<ResMut<sky::SkyPaint>>,
    mut ov: ResMut<overlay::Overlays>,
    mut commands: Commands,
    mut pl: Placed,
    (mut history, mut maps, mut epoch, session): (ResMut<History>, ResMut<maps::Maps>, ResMut<persistence::WorldEpoch>, Res<runtime::Session>),
) {
    let (pawns, lq, la, mq, ma) = (&pl.pawns, &pl.lq, &pl.la, &pl.mq, &pl.ma);
    if !(win.focused || script::active()) || tool.sky_mode {
        return;
    }
    let level = std::path::Path::new(level_dir());
    let autoload = AUTOLOAD.swap(false, std::sync::atomic::Ordering::Relaxed);
    if session.playing() && !autoload { return; }
    if keys.just_pressed(KeyCode::F5) && !session.playing() && !game::is_game() {
        let res = persistence::commit(level, |folder| {
            let result = (|| -> Result<String, String> {
            #[allow(non_snake_case)]
            let LEVEL_DIR = folder.to_str().ok_or("level path is not valid Unicode")?;
            #[allow(non_snake_case)]
            let SAVE_PATH = format!("{LEVEL_DIR}/world.wpv");
            vw.0.save(std::path::Path::new(&SAVE_PATH)).map_err(|e| e.to_string())?;
            let nw = save_water(&wtr.0, &format!("{LEVEL_DIR}/water.wpw")).map_err(|e| e.to_string())?;
            let mut txt = String::new();
            for (_, t) in pawns {
                let (yaw, _, _) = t.rotation.to_euler(EulerRot::YXZ);
                txt.push_str(&format!("{} {} {} {}\n", t.translation.x, t.translation.y, t.translation.z, yaw));
            }
            std::fs::write(format!("{LEVEL_DIR}/pawns.txt"), txt).map_err(|e| e.to_string())?;
            let mut ltxt = String::new();
            for (_, t, lp) in lq {
                ltxt.push_str(&format!("{} {} {} {} {} {} {}\n", lp.kind.id(), t.translation.x, t.translation.y, t.translation.z, lp.normal.x, lp.normal.y, lp.normal.z));
            }
            std::fs::write(format!("{LEVEL_DIR}/lights.txt"), ltxt).map_err(|e| e.to_string())?;
            let mut mtxt = String::new();
            for (_, t, mk) in mq {
                mtxt.push_str(&format!("{} {} {} {}\n", mk.kind, t.translation.x, t.translation.y, t.translation.z));
            }
            std::fs::write(format!("{LEVEL_DIR}/markers.txt"), mtxt).map_err(|e| e.to_string())?;
            let mut ptxt = String::new();
            for (_, t, pr) in &pl.pq {
                ptxt.push_str(&format!("{} {} {} {} {}\n", pr.kind, t.translation.x, t.translation.y, t.translation.z, pr.yaw));
            }
            std::fs::write(format!("{LEVEL_DIR}/props.txt"), ptxt).map_err(|e| e.to_string())?;
            std::fs::write(format!("{LEVEL_DIR}/fogs.txt"), fog::save_txt(&pl.fog)).map_err(|e| e.to_string())?;
            std::fs::write(format!("{LEVEL_DIR}/fires.txt"), fire::save_txt(pl.fires.iter().map(|(_, t, f)| (t.translation, *f)), &pl.wind)).map_err(|e| e.to_string())?;
            std::fs::write(format!("{LEVEL_DIR}/arch.txt"), arch::save_text(pl.arch.iter().map(|(_, p)| p).chain(pl.at.held()))).map_err(|e| e.to_string())?;
            ov.save(&format!("{LEVEL_DIR}/overlays.bin")).map_err(|e| e.to_string())?;
            if let Some(s) = sky.as_ref() {
                s.save(LEVEL_DIR)?;
            }
            Ok(format!("level saved: {} edited chunks, {} water chunks, {} pawns, sky", vw.0.edited.len(), nw, pawns.iter().count()))
            })();
            result.map_err(std::io::Error::other)
        });
        if res.is_ok() { maps.mark_saved(&history); }
        tool.msg = res.unwrap_or_else(|e| format!("save failed: {e}"));
    }
    if (keys.just_pressed(KeyCode::F9) && !session.playing() && !game::is_game()) || autoload {
        let folder = match persistence::resolve(level) {
            Ok(path) => path,
            Err(e) => { tool.msg = format!("load failed: {e}"); return; }
        };
        #[allow(non_snake_case)]
        let LEVEL_DIR = folder.to_string_lossy();
        let saved = match voxel::World::load_edits(&folder.join("world.wpv")) {
            Ok(saved) => saved,
            Err(e) => { tool.msg = format!("load failed: {e}"); return; }
        };
        if vw.0.base.as_ref().is_some_and(|base| saved.0 != base.seed) {
            tool.msg = "load failed: save belongs to a different terrain seed".into();
            return;
        }
        let mut saved_water = water::Water::new(wtr.0.max);
        let water_loaded = match load_water(&mut saved_water, &format!("{LEVEL_DIR}/water.wpw")) {
            Ok(n) => Some(n),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => { tool.msg = format!("load failed: {e}"); return; }
        };
        // a held ARCH piece is dropped, not put back: its original is despawned while held and
        // the load replaces every piece (putting it back would double it); the selection goes too
        if pl.at.moving.take().is_some() {
            tool.msg = "move cancelled for the load".into();
        }
        if pl.at.rotating.take().is_some() {
            tool.msg = "rotate cancelled for the load".into();
        }
        pl.at.selected = None;
        let (_seed, w) = saved;
        *history = History::default();
        maps.mark_saved(&history);
        epoch.0 = epoch.0.wrapping_add(1);
        tool.drag = None;
        tool.stroke = None;
        tool.pushing = None;
        tool.area_move = false;
        tool.last_drag = None;
        pl.at.multi.clear();
        let base = vw.0.base.take();
        vw.0 = w;
        // every loaded chunk gets its far mesh again (far.rs)
        let all: Vec<IVec3> = vw.0.edited.iter().copied().collect();
        vw.0.far_dirty.extend(all);
        vw.0.base = base;
        for (_, es) in ents.0.drain() {
            for e in es.into_iter().flatten() {
                commands.entity(e).despawn();
            }
        }
        st.reset();
        let mut msg = format!("loaded {} edited chunks", vw.0.edited.len());
        for (_, e) in wents.0.drain() {
            commands.entity(e).despawn();
        }
        wtr.0 = saved_water;
        if let Some(n) = water_loaded { msg.push_str(&format!(", {n} water chunks")); }
        else { msg.push_str(", no water file"); }
        if let Ok(txt) = std::fs::read_to_string(format!("{LEVEL_DIR}/pawns.txt")) {
            for (e, _) in pawns {
                commands.entity(e).despawn();
            }
            let mut n = 0;
            for line in txt.lines() {
                let v: Vec<f32> = line.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if v.len() == 4 {
                    spawn_human(&mut commands, &mats.pawn_mesh, mats.pawn_mat.clone(), (Transform::from_xyz(v[0], v[1], v[2]).with_rotation(Quat::from_rotation_y(v[3])), Pawn));
                    n += 1;
                }
            }
            msg.push_str(&format!(", {n} pawns"));
        }
        if let Ok(txt) = std::fs::read_to_string(format!("{LEVEL_DIR}/props.txt")) {
            for (e, _, _) in &pl.pq {
                commands.entity(e).despawn();
            }
            let mut n = 0;
            for line in txt.lines() {
                let v: Vec<f32> = line.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if v.len() == 5 {
                    props::spawn(&mut commands, &pl.pa, v[0] as u8, Vec3::new(v[1], v[2], v[3]), v[4]);
                    n += 1;
                }
            }
            msg.push_str(&format!(", {n} props"));
        }
        if let Ok(txt) = std::fs::read_to_string(format!("{LEVEL_DIR}/fogs.txt")) {
            msg.push_str(&fog::load_txt(&mut commands, &pl.fog, &txt));
        }
        // live fires and the wind (older levels have none)
        if let Ok(txt) = std::fs::read_to_string(format!("{LEVEL_DIR}/fires.txt")) {
            for (e, _, f) in &pl.fires {
                if !f.attached {
                    commands.entity(e).despawn();
                }
            }
            let (fires, wind) = fire::parse_txt(&txt);
            for (k, p, s) in &fires {
                fire::spawn(&mut commands, *k, *p, *s);
            }
            if let Some(w) = wind {
                *pl.wind = w;
            }
            msg.push_str(&format!(", {} fires", fires.len()));
        }
        if let Ok(txt) = std::fs::read_to_string(format!("{LEVEL_DIR}/arch.txt")) {
            for (e, _) in &pl.arch {
                commands.entity(e).despawn();
            }
            msg.push_str(&format!(", {} details", arch::load_text(&mut commands, &txt)));
        }
        msg.push_str(&ov.load_or_clear(&format!("{LEVEL_DIR}/overlays.bin")));
        if let Ok(txt) = std::fs::read_to_string(format!("{LEVEL_DIR}/markers.txt")) {
            for (e, _, mk) in mq {
                commands.entity(mk.label).despawn();
                commands.entity(e).despawn();
            }
            let mut n = 0;
            for line in txt.lines() {
                let v: Vec<f32> = line.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if v.len() == 4 {
                    markers::spawn(&mut commands, ma, v[0] as u8, Vec3::new(v[1], v[2], v[3]));
                    n += 1;
                }
            }
            msg.push_str(&format!(", {n} markers"));
        }
        if let Ok(txt) = std::fs::read_to_string(format!("{LEVEL_DIR}/lights.txt")) {
            for (e, _, _) in lq {
                commands.entity(e).despawn();
            }
            let mut n = 0;
            for line in txt.lines() {
                let v: Vec<f32> = line.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if v.len() == 7 {
                    if let Some(k) = lights::LightKind::from_id(v[0] as u8) {
                        lights::spawn(&mut commands, la, k, Vec3::new(v[1], v[2], v[3]), Vec3::new(v[4], v[5], v[6]));
                        n += 1;
                    }
                }
            }
            msg.push_str(&format!(", {n} lights"));
        }
        if let Some(s) = sky.as_mut() {
            if s.load(&LEVEL_DIR).is_ok() {
                msg.push_str(", sky");
            }
        }
        tool.msg = msg;
    }
}

#[cfg(test)]
mod persistence_tests {
    use super::*;

    #[test]
    fn corrupt_water_does_not_replace_existing_simulation() {
        let path = std::env::temp_dir().join(format!("wp_water_save_{}_{}.wpw", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut water = water::Water::new(IVec3::splat(512));
        water.set(IVec3::ONE, 200);
        save_water(&water, path.to_str().unwrap()).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        bytes.truncate(bytes.len() - 1);
        std::fs::write(&path, bytes).unwrap();
        assert!(load_water(&mut water, path.to_str().unwrap()).is_err());
        assert_eq!(water.get(IVec3::ONE), 200);
        std::fs::remove_file(path).unwrap();
    }
}
