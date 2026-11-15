//! G1 app states and G2 launch experience (docs/GAME_ENGINE_PLAN.md G1, G2; exam checks 1, 2, 8).
//!
//! - A GAME boot (`--game <game.json>`, or a `game.json` next to the exe) runs Boot > Title >
//!   Loading > InGame{Playing, Paused}. No editor UI, tools or hotkeys run there: the egui panels
//!   are gated with [`engine`], `runtime::editing` is false, editor input waits for play
//!   ([`live_input`]) and F4 is off.
//! - An ENGINE boot (everything else) runs Boot > Editor exactly as before; F4 play shows as
//!   InGame{Playing, Paused} too. The state mirrors `runtime::Session`, which stays the one owner
//!   of play and pause ([`sync_state`]).
//! - Games are data: the manifest names its maps, title camera and version. No game-specific code
//!   lives in src/.
//! - Menus are bevy_ui (gamepad navigation can follow in G6). Keyboard: Up/Down or W/S, Enter or
//!   Space, Escape = back/resume. Mouse: hover and click. `game.menu` (serve.rs) presses an item
//!   by id through the same queue.
//! - Fades and the loading hold step by real time, or 1/60 s a frame on the capture clock
//!   (`--serve`, shots.rs), so API runs see the same frames every time.
use crate::runtime::Session;
use crate::state::{CamRig, Player, Tool};
use bevy::picking::events::{PointerClick, PointerOver};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::{BackgroundGradient, ColorStop, Gradient, LinearGradient, RadialGradient, RadialGradientShape, UiPosition};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::OnceLock;
use std::time::Instant;

/// `title_cam`: the live title view. With `target` the eye circles it (looking at it); without,
/// the eye stays at `pos` and the view turns (`yaw` degrees about +Y, 0 looks along -Z; `pitch`
/// degrees, negative looks down).
#[derive(Deserialize, Clone, Debug)]
pub struct TitleCam {
    pub pos: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub pitch: f32,
    #[serde(default)]
    pub orbit_deg_per_s: f32,
    #[serde(default)]
    pub target: Option<[f32; 3]>,
}

/// A game manifest (`game.json`).
#[derive(Deserialize, Clone, Debug)]
pub struct Game {
    pub title: String,
    pub start_map: String,
    pub title_map: String,
    pub title_cam: TitleCam,
    #[serde(default)]
    pub version: String,
    /// "platformer" gives the player the Platformer Controller (platformer.rs)
    #[serde(default)]
    pub controller: String,
    /// the character data id: assets/characters/<id>.controller.json and <id>.hero.json
    #[serde(default)]
    pub character: String,
    /// Music id (assets/audio/music.json) played in game; the title screen plays `title` if it exists.
    #[serde(default)]
    pub music: Option<String>,
    /// The look (assets/media/<name>.json, medium.rs); none = semi-real.
    #[serde(default)]
    pub medium: Option<String>,
    #[serde(skip)]
    pub path: String,
}

/// The game this exe boots, or None for the engine (the editor).
pub fn manifest() -> Option<&'static Game> {
    static GAME: OnceLock<Option<Game>> = OnceLock::new();
    GAME.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        let path = a.iter().position(|s| s == "--game").and_then(|i| a.get(i + 1).cloned()).or_else(|| {
            let p = std::env::current_exe().ok()?.parent()?.join("game.json");
            p.is_file().then(|| p.to_string_lossy().into_owned())
        })?;
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<Game>(&s).map_err(|e| e.to_string())) {
            Ok(mut g) => {
                // keeper K2: a missing map folder opened an empty world; a bad title camera put
                // NaN into the camera math. Refuse both at boot, like an unreadable manifest.
                for (k, m) in [("start_map", &g.start_map), ("title_map", &g.title_map)] {
                    if m.trim().is_empty() || !std::path::Path::new(m).is_dir() {
                        let cwd = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
                        eprintln!("GAME {path}: {k} \"{m}\" is not a map folder (maps are relative to {cwd})");
                        std::process::exit(4);
                    }
                }
                let c = &g.title_cam;
                let mut nums = vec![c.yaw, c.pitch, c.orbit_deg_per_s];
                nums.extend(c.pos.iter().chain(c.target.iter().flatten()).copied());
                if nums.iter().any(|v| !v.is_finite() || v.abs() > 1.0e7) {
                    eprintln!("GAME {path}: title_cam holds a non-finite or huge number");
                    std::process::exit(4);
                }
                g.path = path;
                Some(g)
            }
            Err(e) => {
                eprintln!("GAME cannot read {path}: {e}");
                std::process::exit(4);
            }
        }
    })
    .as_ref()
}

pub fn is_game() -> bool {
    manifest().is_some()
}
/// Run condition: an engine (editor) boot.
pub fn engine() -> bool {
    !is_game()
}
/// Run condition: a game boot.
pub fn game_boot() -> bool {
    is_game()
}
/// `--game-start`: a game relaunched to load a start map other than its title map.
fn start_flag() -> bool {
    std::env::args().any(|a| a == "--game-start")
}
/// The map a game boot opens (main.rs level_dir).
pub fn boot_map() -> Option<String> {
    manifest().map(|g| if start_flag() { g.start_map.clone() } else { g.title_map.clone() })
}
fn norm(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_string()
}

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    Boot,
    Title,
    Loading,
    InGame,
    Editor,
}

#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(AppState = AppState::InGame)]
pub enum Play {
    #[default]
    Playing,
    Paused,
}

type Item = (&'static str, &'static str);
const TITLE_MAIN: [Item; 5] = [("continue", "Continue"), ("new_game", "New Game"), ("settings", "Settings"), ("credits", "Credits"), ("quit_desktop", "Quit")];
const PAUSE_MAIN: [Item; 4] = [("resume", "Resume"), ("settings", "Settings"), ("quit_title", "Quit to Title"), ("quit_desktop", "Quit to Desktop")];
const BACK: [Item; 1] = [("back", "Back")];
/// Every id `game.menu` takes (`pause` is the Escape key's job, offered to the API too).
pub const ITEMS: [&str; 9] = ["new_game", "continue", "settings", "credits", "back", "resume", "quit_title", "quit_desktop", "pause"];
/// State names of `game.state` / `game.wait_state` (`ingame` = playing or paused).
pub const STATES: [&str; 7] = ["boot", "title", "loading", "ingame", "playing", "paused", "editor"];

/// Saves arrive in round 5 (G7); Continue stays disabled until one exists.
fn saves_exist() -> bool {
    false
}
fn enabled(id: &str) -> bool {
    id != "continue" || saves_exist()
}

/// Seconds the loading screen shows at least, then the fade into play (no pop on a warm load).
const HOLD_S: f32 = 0.75;
const FADE_S: f32 = 0.6;
const INK: Color = Color::srgb(0.035, 0.035, 0.04);
const TEXT: Color = Color::srgb(0.94, 0.92, 0.88);
const DIM: Color = Color::srgba(0.9, 0.88, 0.84, 0.7);
const OFF: Color = Color::srgba(0.88, 0.86, 0.82, 0.3);
const ACCENT: Color = Color::srgb(0.86, 0.64, 0.38);

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Panel {
    #[default]
    Main,
    Settings,
    Credits,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Blank,
    Title(Panel),
    Loading,
    Pause(Panel),
    Hud,
}

impl Screen {
    fn items(self) -> &'static [Item] {
        match self {
            Screen::Title(Panel::Main) => &TITLE_MAIN,
            Screen::Pause(Panel::Main) => &PAUSE_MAIN,
            Screen::Title(_) | Screen::Pause(_) => &BACK,
            _ => &[],
        }
    }
}

#[derive(Resource, Default)]
pub struct GameRt {
    panel: Panel,
    focus: usize,
    pending: Option<&'static str>,
    shown: Option<Screen>,
    /// the black overlay between the world and the menus (1 = opaque)
    fade: f32,
    hold: f32,
    ready_run: u32,
    progress: f32,
    step: &'static str,
    load_t0: Option<Instant>,
    /// the player and camera rig at boot: New Game starts here
    spawn: Option<(Transform, f32, (f32, f32, f32))>,
    quit_in: Option<u32>,
    title_logged: (bool, bool),
}

/// Every node of a game screen (counted by `game.state` ui_entities); roots also carry [`GameUi`].
#[derive(Component)]
struct GameNode;
#[derive(Component)]
struct GameUi;
#[derive(Component)]
struct FadeUi;
#[derive(Component)]
#[allow(dead_code)]
struct ItemRow(usize);
#[derive(Component)]
struct ItemText(usize);
#[derive(Component)]
struct ItemBar(usize);
#[derive(Component)]
struct LoadFill;
#[derive(Component)]
struct LoadStep;
#[derive(Component)]
struct LoadPct;

pub struct GamePlugin;
impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        // An engine (editor or --shots) boot registers nothing: no states, resources or systems, so its world
        // (resource and entity ids) stays identical to an engine without games. The round 3-fix-3 bisect
        // showed any extra early entity (even 6 empty ones, or GameRt alone) darkens near objects in the
        // arch_court shot; the game state machine is only for game boots.
        if !is_game() {
            return;
        }
        app.init_state::<AppState>()
            .add_sub_state::<Play>()
            .insert_resource(GameRt { fade: 1.0, step: "", ..default() })
            .add_systems(Update, sync_state.after(crate::runtime::controls))
            .add_systems(Startup, setup.run_if(game_boot))
            .add_systems(Update, (menu_input, apply, build_ui, style_ui).chain().after(sync_state).run_if(game_boot));
    }
}

/// The app state mirrors the Session (play/pause have one owner); Title and Loading are set by
/// [`apply`].
fn sync_state(
    session: Res<Session>,
    state: Res<State<AppState>>,
    play: Option<Res<State<Play>>>,
    mut next: ResMut<NextState<AppState>>,
    next_play: Option<ResMut<NextState<Play>>>,
) {
    let game = is_game();
    let now = *state.get();
    let want = match (now, session.playing()) {
        (_, true) => AppState::InGame,
        (AppState::Boot, false) if !game => AppState::Editor,
        (AppState::Boot, false) => if start_flag() { AppState::Loading } else { AppState::Title },
        (AppState::InGame, false) => if game { AppState::Title } else { AppState::Editor },
        (s, false) => s,
    };
    if want != now {
        next.set(want);
    }
    if let (Some(p), Some(mut np)) = (play, next_play) {
        let w = if session.paused() { Play::Paused } else { Play::Playing };
        if *p.get() != w {
            np.set(w);
        }
    }
}

/// Player and editor input: always in the engine; in a game only while playing.
pub fn live_input(session: Res<Session>) -> bool {
    !is_game() || session.playing()
}
/// The follow camera: off on the title screen, where [`title_cam`] poses it.
pub fn cam_follows(state: Option<Res<State<AppState>>>) -> bool {
    !is_game() || state.is_some_and(|s| !matches!(s.get(), AppState::Boot | AppState::Title))
}

/// The title view: a slow orbit from the manifest's title_cam, on game time (captures fix it).
pub fn title_cam(state: Option<Res<State<AppState>>>, time: Res<Time<Virtual>>, mut cam: Query<&mut Transform, With<CamRig>>) {
    let Some(state) = state else { return };
    let (Some(g), AppState::Boot | AppState::Title) = (manifest(), state.get()) else { return };
    if start_flag() && *state.get() == AppState::Boot {
        return;
    }
    let c = &g.title_cam;
    let a = ((time.elapsed_secs_f64() * c.orbit_deg_per_s as f64) % 360.0).to_radians() as f32;
    let pos = Vec3::from(c.pos);
    let tf = match c.target.map(Vec3::from) {
        Some(pivot) => Transform::from_translation(pivot + Quat::from_rotation_y(a) * (pos - pivot)).looking_at(pivot, Vec3::Y),
        None => Transform::from_translation(pos).with_rotation(Quat::from_euler(EulerRot::YXZ, c.yaw.to_radians() + a, c.pitch.to_radians(), 0.0)),
    };
    for mut t in &mut cam {
        *t = tf;
    }
}

fn setup(mut commands: Commands, mut rt: ResMut<GameRt>) {
    // a relaunch straight into loading times its load from process start
    if start_flag() {
        rt.load_t0 = crate::bench::START.get().copied();
    }
    commands.spawn((
        FadeUi,
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundColor(INK),
        GlobalZIndex(40),
        Pickable::IGNORE,
    ));
    if let Some(g) = manifest() {
        info!("GAME {} {} ({})", g.title, g.version, g.path);
    }
}

fn next_enabled(list: &[Item], from: usize, d: i32) -> usize {
    let n = list.len() as i32;
    let mut i = from as i32;
    for _ in 0..n {
        i = (i + d).rem_euclid(n);
        if enabled(list[i as usize].0) {
            return i as usize;
        }
    }
    from
}
fn first_enabled(list: &[Item]) -> usize {
    list.iter().position(|i| enabled(i.0)).unwrap_or(0)
}

fn menu_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut rt: ResMut<GameRt>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut aq: ResMut<crate::audio::AudioQueue>,
) {
    let Some(screen) = rt.shown else { return };
    let list = screen.items();
    if list.is_empty() {
        return;
    }
    if !(win.focused || crate::script::active()) {
        return;
    }
    if keys.any_just_pressed([KeyCode::ArrowDown, KeyCode::KeyS]) {
        rt.focus = next_enabled(list, rt.focus, 1);
        aq.ui("move");
    }
    if keys.any_just_pressed([KeyCode::ArrowUp, KeyCode::KeyW]) {
        rt.focus = next_enabled(list, rt.focus, -1);
        aq.ui("move");
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) && enabled(list[rt.focus.min(list.len() - 1)].0) {
        rt.pending = Some(list[rt.focus.min(list.len() - 1)].0);
    }
    if keys.just_pressed(KeyCode::Escape) {
        match screen {
            Screen::Title(Panel::Settings | Panel::Credits) | Screen::Pause(Panel::Settings | Panel::Credits) => rt.pending = Some("back"),
            Screen::Pause(Panel::Main) => rt.pending = Some("resume"),
            _ => {}
        }
    }
}

/// Runs a pressed item, the loading screen's progress and the fades.
#[allow(clippy::too_many_arguments)]
fn apply(
    mut rt: ResMut<GameRt>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    mut session: ResMut<Session>,
    mut clock: ResMut<Time<Virtual>>,
    real: Res<Time<Real>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut players: Query<(&mut Transform, &mut Player)>,
    mut rigs: Query<&mut CamRig>,
    cams: Query<&Transform, (With<CamRig>, Without<Player>)>,
    (st, vw, wg): (Res<crate::streaming::Streamer>, Res<crate::state::Vw>, Option<Res<crate::streaming::GenRes>>),
    tool: Option<ResMut<Tool>>,
    mut exit: MessageWriter<AppExit>,
    mut aq: ResMut<crate::audio::AudioQueue>,
) {
    let dt = if crate::shots::clock_on() { 1.0 / 60.0 } else { real.delta_secs().min(0.1) };
    if let Some(n) = rt.quit_in.as_mut() {
        if *n == 0 {
            exit.write(AppExit::Success);
        } else {
            *n -= 1;
        }
        return;
    }
    // a game never shows the builder UI
    if let Some(mut t) = tool {
        if t.show_ui {
            t.show_ui = false;
        }
    }
    if rt.spawn.is_none() {
        if let (Ok((t, p)), Ok(r)) = (players.single(), rigs.single()) {
            rt.spawn = Some((*t, p.body_yaw, (r.yaw, r.pitch, r.dist)));
        }
    }
    let s = *state.get();
    if let Some(id) = rt.pending.take() {
        aq.ui(id);
        match id {
            "new_game" if s == AppState::Title => {
                let Some(g) = manifest() else { return };
                if norm(&g.start_map) != norm(crate::level_dir()) {
                    relaunch();
                    rt.quit_in = Some(5);
                    return;
                }
                rt.load_t0 = Some(Instant::now());
                (rt.hold, rt.ready_run, rt.progress, rt.panel) = (0.0, 0, 0.0, Panel::Main);
                if let Some((t, yaw, (ry, rp, rd))) = rt.spawn {
                    if let Ok((mut pt, mut p)) = players.single_mut() {
                        *pt = t;
                        p.body_yaw = yaw;
                        p.vel = Vec3::ZERO;
                    }
                    if let Ok(mut r) = rigs.single_mut() {
                        (r.yaw, r.pitch, r.dist) = (ry, rp, rd);
                    }
                }
                next.set(AppState::Loading);
                info!("GAME new game: loading {}", g.start_map);
            }
            "settings" => (rt.panel, rt.focus) = (Panel::Settings, 0),
            "credits" => (rt.panel, rt.focus) = (Panel::Credits, 0),
            "back" => {
                let from = if rt.panel == Panel::Credits { "credits" } else { "settings" };
                let main = if s == AppState::Title { &TITLE_MAIN[..] } else { &PAUSE_MAIN[..] };
                rt.panel = Panel::Main;
                rt.focus = main.iter().position(|i| i.0 == from).unwrap_or(0);
            }
            "resume" if session.paused() => crate::runtime::resume(&mut session, &mut clock, &mut cursor),
            "pause" if session.playing() && !session.paused() => crate::runtime::pause(&mut session, &mut clock, &mut cursor),
            "quit_title" if session.playing() => {
                session.request(false);
                rt.panel = Panel::Main;
                rt.fade = 1.0;
            }
            "quit_desktop" => rt.quit_in = Some(5),
            _ => {}
        }
    }
    if s == AppState::Loading {
        rt.hold += dt;
        let cam = cams.single().map(|t| t.translation).unwrap_or_default();
        let (done, total) = wg.as_deref().map(|g| ring(cam, &st, &vw, g)).unwrap_or((0, 0));
        let ring_f = if total == 0 { 1.0 } else { done as f32 / total as f32 };
        let bits = crate::shots::readiness();
        let ok = |n: &str| bits.iter().any(|b| b.0 == n && b.1);
        let stream = if ok("streaming") { ring_f } else { ring_f.min(0.98) };
        let p = 0.55 * stream + 0.15 * (ok("far") as u8 as f32) + 0.15 * (ok("pipelines") as u8 as f32) + 0.15 * (ok("assets") as u8 as f32);
        rt.progress = rt.progress.max(p);
        rt.step = if stream < 1.0 {
            "Streaming terrain"
        } else if !ok("far") {
            "Building far terrain"
        } else if !ok("pipelines") {
            "Compiling shaders"
        } else if !ok("assets") {
            "Loading character"
        } else {
            "Ready"
        };
        let ready = stream >= 1.0 && crate::shots::world_ready();
        rt.ready_run = if ready { rt.ready_run + 1 } else { 0 };
        if rt.ready_run >= 3 && rt.hold >= HOLD_S && !session.playing() {
            session.request(true);
            rt.fade = 1.0;
            if let Some(t0) = rt.load_t0.take() {
                println!("GAME load_s {:.3} (ring {done}/{total} chunks)", t0.elapsed().as_secs_f32());
            }
        }
        return;
    }
    // fades: into play at once; into the title once its view has streamed in
    let reveal = match s {
        AppState::Title => crate::shots::world_ready(),
        AppState::InGame | AppState::Editor => true,
        _ => false,
    };
    if reveal && rt.fade > 0.0 {
        rt.fade = (rt.fade - dt / FADE_S).max(0.0);
    }
    if s == AppState::Title {
        let since = || crate::bench::START.get().map(|t| t.elapsed().as_secs_f32()).unwrap_or(0.0);
        if !rt.title_logged.0 && rt.shown.is_some_and(|x| matches!(x, Screen::Title(_))) {
            rt.title_logged.0 = true;
            println!("GAME title_menu_s {:.3}", since());
        }
        if !rt.title_logged.1 && rt.fade <= 0.0 {
            rt.title_logged.1 = true;
            println!("GAME title_ready_s {:.3}", since());
        }
    }
}

/// The streaming ring around `cam` (streaming.rs stream_chunks): chunks generated and meshed (or
/// known empty) of all the ring's chunks.
fn ring(cam: Vec3, st: &crate::streaming::Streamer, vw: &crate::state::Vw, g: &crate::streaming::GenRes) -> (u32, u32) {
    let cm = crate::voxel::CS as f32 * crate::voxel::VOXEL;
    let (cx, cz) = ((cam.x / cm).floor() as i32, (cam.z / cm).floor() as i32);
    let r = st.radius;
    let (mut done, mut total) = (0u32, 0u32);
    for dz in -r..=r {
        for dx in -r..=r {
            if dx * dx + dz * dz > r * r {
                continue;
            }
            let Some((y0, y1)) = g.0.chunk_y_range(cx + dx, cz + dz) else { continue };
            for cy in y0..=y1 {
                let k = IVec3::new(cx + dx, cy, cz + dz);
                total += 1;
                if st.empty.contains(&k) || (vw.0.chunks.contains_key(&k) && st.meshed.contains(&k)) {
                    done += 1;
                }
            }
        }
    }
    (done, total)
}

/// A start map other than the title map: the exe boots again straight into its loading screen.
fn relaunch() {
    let mut args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--game-start").collect();
    if let (false, Some(g)) = (args.iter().any(|a| a == "--game"), manifest()) {
        args.extend(["--game".to_string(), g.path.clone()]);
    }
    args.push("--game-start".into());
    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&args).spawn()) {
        Ok(_) => info!("GAME relaunched for the start map"),
        Err(e) => error!("GAME relaunch failed: {e}"),
    }
}

fn font(px: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(px), ..default() }
}
fn shadow() -> TextShadow {
    TextShadow { offset: Vec2::new(0.0, 2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.7) }
}
fn full() -> Node {
    Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }
}
fn vignette(strength: f32) -> BackgroundGradient {
    BackgroundGradient(vec![Gradient::Radial(RadialGradient::new(
        UiPosition::CENTER,
        RadialGradientShape::FarthestCorner,
        vec![ColorStop::new(Color::NONE, Val::Percent(40.0)), ColorStop::new(Color::srgba(0.0, 0.0, 0.0, strength), Val::Percent(100.0))],
    ))])
}

fn build_ui(
    mut commands: Commands,
    mut rt: ResMut<GameRt>,
    state: Res<State<AppState>>,
    play: Option<Res<State<Play>>>,
    roots: Query<Entity, With<GameUi>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let want = match state.get() {
        AppState::Boot | AppState::Editor => Screen::Blank,
        AppState::Title => Screen::Title(rt.panel),
        AppState::Loading => Screen::Loading,
        AppState::InGame if play.is_some_and(|p| *p.get() == Play::Paused) => Screen::Pause(rt.panel),
        AppState::InGame => Screen::Hud,
    };
    if rt.shown == Some(want) {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    let same_family = matches!((rt.shown, want), (Some(Screen::Title(_)), Screen::Title(_)) | (Some(Screen::Pause(_)), Screen::Pause(_)));
    let list = want.items();
    if !same_family || rt.focus >= list.len() {
        rt.focus = first_enabled(list);
    }
    if !same_family && matches!(want, Screen::Pause(_) | Screen::Title(_)) {
        rt.panel = Panel::Main;
    }
    rt.shown = Some(want);
    if matches!(want, Screen::Title(_) | Screen::Pause(_)) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
    let Some(g) = manifest() else { return };
    match want {
        Screen::Title(_) | Screen::Pause(_) => spawn_menu(&mut commands, want, g),
        Screen::Loading => spawn_loading(&mut commands, g),
        Screen::Blank | Screen::Hud => {}
    }
}

const SETTINGS_TEXT: &str = "Display, audio, controls and sensitivity\narrive with the settings update.";

fn spawn_menu(c: &mut Commands, screen: Screen, g: &Game) {
    let pause = matches!(screen, Screen::Pause(_));
    let root = c.spawn((GameUi, GameNode, full(), GlobalZIndex(50), Pickable::IGNORE)).id();
    if pause {
        c.spawn((GameNode, ChildOf(root), full(), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.42)), Pickable::IGNORE));
    }
    c.spawn((GameNode, ChildOf(root), full(), vignette(if pause { 0.6 } else { 0.78 }), Pickable::IGNORE));
    let band = c
        .spawn((
            GameNode,
            ChildOf(root),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(48.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                padding: UiRect { left: Val::Vw(7.5), right: Val::Vw(4.0), top: Val::Vh(8.0), bottom: Val::Vh(12.0) },
                ..default()
            },
            BackgroundGradient(vec![Gradient::Linear(LinearGradient::new(
                LinearGradient::TO_RIGHT,
                vec![
                    ColorStop::new(Color::srgba(0.0, 0.0, 0.0, 0.8), Val::Percent(0.0)),
                    ColorStop::new(Color::srgba(0.0, 0.0, 0.0, 0.6), Val::Percent(55.0)),
                    ColorStop::new(Color::NONE, Val::Percent(100.0)),
                ],
            ))]),
            Pickable::IGNORE,
        ))
        .id();
    let (head, body): (String, Option<String>) = match screen {
        Screen::Title(Panel::Main) => (g.title.clone(), None),
        Screen::Pause(Panel::Main) => ("Paused".into(), None),
        Screen::Title(Panel::Credits) | Screen::Pause(Panel::Credits) => {
            ("Credits".into(), Some(format!("{}\n\nMade with World Planner.\nBuilt on Bevy and Rust.\nThird-party licences ship with the game.", g.title)))
        }
        _ => ("Settings".into(), Some(SETTINGS_TEXT.into())),
    };
    let big = matches!(screen, Screen::Title(Panel::Main));
    c.spawn((GameNode, ChildOf(band), Text::new(head), font(if big { 60.0 } else { 40.0 }), TextColor(TEXT), shadow(), Pickable::IGNORE));
    // a short warm rule under the heading
    c.spawn((
        GameNode,
        ChildOf(band),
        Node { width: Val::Px(56.0), height: Val::Px(2.0), margin: UiRect { top: Val::Px(18.0), bottom: Val::Px(if body.is_some() { 26.0 } else { 44.0 }), ..default() }, ..default() },
        BackgroundColor(ACCENT.with_alpha(0.75)),
        Pickable::IGNORE,
    ));
    if let Some(b) = body {
        c.spawn((GameNode, ChildOf(band), Text::new(b), font(19.0), TextColor(TEXT.with_alpha(0.82)), shadow(), Node { margin: UiRect::bottom(Val::Px(34.0)), ..default() }, Pickable::IGNORE));
    }
    for (i, &(id, label)) in screen.items().iter().enumerate() {
        let row = c
            .spawn((
                GameNode,
                ChildOf(band),
                ItemRow(i),
                Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, padding: UiRect::vertical(Val::Px(9.0)), column_gap: Val::Px(14.0), ..default() },
            ))
            // the mouse: hover focuses, click presses (picking events bubble up from the label)
            .observe(move |_: On<PointerOver>, mut rt: ResMut<GameRt>| {
                if enabled(id) {
                    rt.focus = i;
                }
            })
            .observe(move |_: On<PointerClick>, mut rt: ResMut<GameRt>| {
                if enabled(id) {
                    rt.focus = i;
                    rt.pending = Some(id);
                }
            })
            .id();
        c.spawn((GameNode, ChildOf(row), ItemBar(i), Node { width: Val::Px(16.0), height: Val::Px(2.0), ..default() }, BackgroundColor(Color::NONE), Pickable::IGNORE));
        let col = if enabled(id) { DIM } else { OFF };
        c.spawn((GameNode, ChildOf(row), ItemText(i), Text::new(label), font(25.0), TextColor(col), shadow(), Pickable::IGNORE));
    }
    let foot = |c: &mut Commands, text: String, left: bool| {
        let mut n = Node { position_type: PositionType::Absolute, bottom: Val::Vh(5.0), ..default() };
        if left {
            n.left = Val::Vw(7.5);
        } else {
            n.right = Val::Vw(5.0);
        }
        c.spawn((GameNode, ChildOf(root), n, Text::new(text), font(14.0), TextColor(DIM.with_alpha(0.55)), shadow(), Pickable::IGNORE));
    };
    if !pause && !g.version.is_empty() {
        foot(c, format!("v{}", g.version.trim_start_matches('v')), true);
    }
    foot(c, if screen.items().len() > 1 { "Up/Down  select      Enter  confirm".into() } else { "Enter or Esc  back".into() }, false);
}

fn spawn_loading(c: &mut Commands, g: &Game) {
    let root = c.spawn((GameUi, GameNode, full(), BackgroundColor(INK), GlobalZIndex(50), Pickable::IGNORE)).id();
    c.spawn((
        GameNode,
        ChildOf(root),
        full(),
        BackgroundGradient(vec![Gradient::Radial(RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::FarthestCorner,
            vec![ColorStop::new(Color::srgb(0.085, 0.078, 0.07), Val::Percent(0.0)), ColorStop::new(INK, Val::Percent(100.0))],
        ))]),
        Pickable::IGNORE,
    ));
    c.spawn((
        GameNode,
        ChildOf(root),
        Node { position_type: PositionType::Absolute, left: Val::Vw(7.5), top: Val::Vh(9.0), ..default() },
        Text::new(g.title.clone()),
        font(26.0),
        TextColor(DIM),
        shadow(),
        Pickable::IGNORE,
    ));
    let block = c
        .spawn((
            GameNode,
            ChildOf(root),
            Node { position_type: PositionType::Absolute, left: Val::Vw(7.5), right: Val::Vw(7.5), bottom: Val::Vh(11.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(12.0), ..default() },
            Pickable::IGNORE,
        ))
        .id();
    let line = c.spawn((GameNode, ChildOf(block), Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, ..default() }, Pickable::IGNORE)).id();
    c.spawn((GameNode, ChildOf(line), LoadStep, Text::new("Loading"), font(18.0), TextColor(DIM), Pickable::IGNORE));
    c.spawn((GameNode, ChildOf(line), LoadPct, Text::new("0 %"), font(18.0), TextColor(DIM), Pickable::IGNORE));
    let track = c
        .spawn((GameNode, ChildOf(block), Node { width: Val::Percent(100.0), height: Val::Px(3.0), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.09)), Pickable::IGNORE))
        .id();
    c.spawn((GameNode, ChildOf(track), LoadFill, Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(ACCENT), Pickable::IGNORE));
}

#[allow(clippy::type_complexity)]
fn style_ui(
    rt: Res<GameRt>,
    mut texts: Query<(&ItemText, &mut TextColor)>,
    mut bars: Query<(&ItemBar, &mut BackgroundColor), Without<FadeUi>>,
    mut fade: Query<&mut BackgroundColor, With<FadeUi>>,
    mut fill: Query<&mut Node, With<LoadFill>>,
    mut step: Query<&mut Text, (With<LoadStep>, Without<LoadPct>)>,
    mut pct: Query<&mut Text, (With<LoadPct>, Without<LoadStep>)>,
) {
    let list = rt.shown.map(|s| s.items()).unwrap_or(&[]);
    for (t, mut c) in &mut texts {
        let want = if !list.get(t.0).is_some_and(|i| enabled(i.0)) { OFF } else if t.0 == rt.focus { TEXT } else { DIM };
        if c.0 != want {
            c.0 = want;
        }
    }
    for (b, mut c) in &mut bars {
        let want = if b.0 == rt.focus { ACCENT } else { Color::NONE };
        if c.0 != want {
            c.0 = want;
        }
    }
    for mut c in &mut fade {
        let want = INK.with_alpha(rt.fade);
        if c.0 != want {
            c.0 = want;
        }
    }
    for mut n in &mut fill {
        n.width = Val::Percent(rt.progress * 100.0);
    }
    for mut t in &mut step {
        if t.0 != rt.step {
            t.0 = rt.step.to_string();
        }
    }
    for mut t in &mut pct {
        let s = format!("{} %", (rt.progress * 100.0).floor() as u32);
        if t.0 != s {
            t.0 = s;
        }
    }
}

/// `game.state`: the state, its menu and the entity counts (deterministic: no wall-clock values).
pub fn state_json(world: &mut World) -> Value {
    let name = state_name(world);
    let entities = world.query::<Entity>().iter(world).count();
    let ui = world.query_filtered::<Entity, With<GameNode>>().iter(world).count();
    let Some(rt) = world.get_resource::<GameRt>() else { return json!({"state": name}) };
    let list = rt.shown.map(|s| s.items()).unwrap_or(&[]);
    let menu: Vec<Value> = list.iter().enumerate().map(|(i, (id, label))| json!({"id": id, "label": label, "enabled": enabled(id), "focus": i == rt.focus})).collect();
    let panel = match rt.panel {
        Panel::Main => "main",
        Panel::Settings => "settings",
        Panel::Credits => "credits",
    };
    json!({"state": name, "game": manifest().map(|g| json!({"title": g.title, "version": g.version, "start_map": g.start_map, "title_map": g.title_map})),
        "panel": panel, "menu": menu, "settled": settled(world), "progress": (rt.progress * 100.0).round() / 100.0, "step": rt.step,
        "entities": entities, "ui_entities": ui})
}

/// boot, title, loading, playing, paused or editor.
pub fn state_name(world: &World) -> &'static str {
    let Some(s) = world.get_resource::<State<AppState>>() else { return "boot" };
    match s.get() {
        AppState::Boot => "boot",
        AppState::Title => "title",
        AppState::Loading => "loading",
        AppState::Editor => "editor",
        AppState::InGame => match world.get_resource::<State<Play>>().map(|p| *p.get()) {
            Some(Play::Paused) => "paused",
            _ => "playing",
        },
    }
}

/// `game.wait_state` matches: the name (`ingame` = playing or paused) and the screen settled
/// (built, its fade finished).
pub fn reached(world: &World, want: &str) -> bool {
    let now = state_name(world);
    (now == want || want == "ingame" && matches!(now, "playing" | "paused")) && settled(world)
}

fn settled(world: &World) -> bool {
    let Some(rt) = world.get_resource::<GameRt>() else { return true };
    let built = match (state_name(world), rt.shown) {
        ("title", Some(Screen::Title(_))) | ("loading", Some(Screen::Loading)) | ("paused", Some(Screen::Pause(_))) | ("playing", Some(Screen::Hud)) => true,
        ("boot" | "editor", _) => true,
        _ => !is_game(),
    };
    built && (rt.fade <= 0.0 || state_name(world) == "loading" || !is_game())
}

/// `game.menu`: presses an item of the current screen (as Enter on it). Err: (message, hint).
pub fn press(world: &mut World, item: &str) -> Result<Value, (String, String)> {
    if !is_game() {
        return Err(("not a game boot".into(), "game.menu needs a game boot (--game <game.json>)".into()));
    }
    let name = state_name(world);
    let Some(id) = ITEMS.iter().find(|i| **i == item).copied() else {
        return Err((format!("no menu item {item}"), format!("items: {}", ITEMS.join(", "))));
    };
    let mut rt = world.resource_mut::<GameRt>();
    let list = rt.shown.map(|s| s.items()).unwrap_or(&[]);
    let here: Vec<&str> = list.iter().map(|i| i.0).collect();
    if id == "pause" {
        if name != "playing" {
            return Err((format!("pause needs the playing state (now {name})"), "game.wait_state {\"state\": \"playing\"} first".into()));
        }
    } else if !here.contains(&id) {
        return Err((format!("{id} is not on the {name} screen"), format!("this screen has: [{}]; game.state lists it", here.join(", "))));
    } else if !enabled(id) {
        return Err((format!("{id} is disabled"), "Continue opens a save; saves arrive in round 5".into()));
    }
    if let Some(i) = list.iter().position(|i| i.0 == id) {
        rt.focus = i;
    }
    rt.pending = Some(id);
    Ok(json!({"pressed": id, "state": name}))
}
