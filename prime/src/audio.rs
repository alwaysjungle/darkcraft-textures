//! Engine audio on bevy_audio (rodio). Generic: no game- or course-specific ids in code.
//! - Buses master/music/sfx/ambient/ui (`AudioBuses`, linear 0..1; settings hook here later).
//! - Registries are data: `assets/audio/sfx.json` (id -> files, bus, priority, volume, pitch/volume
//!   variance, ref/max distance, loop; written by `sfxgen`) and `assets/audio/music.json` (id ->
//!   file, loop_start, loop_end, crossfade, volume, loop, duck_music).
//! - Music: play by id with an equal-power crossfade; loop regions [loop_start, loop_end] crossfade
//!   their tail into loop_start (src/audio_loop.rs); a non-looping track is a stinger that ducks the
//!   music for its length; music ducks while the game is paused.
//! - SFX: one-shots by id, a random variant file, pitch and volume variance, a voice cap with
//!   priority stealing (lowest priority, then oldest); spatial voices follow a position or entity
//!   with our own distance falloff, panned from the camera's `SpatialListener`.
//! - Ambient loops: `AmbientEmitter` components (radius + fade), spawned in and out by distance.
//! - Footsteps: `AudioQueue::footstep(pos)` plays `step_<surface>` for the voxel under `pos`.
//! Missing ids or files log once and play nothing. Nothing plays unless asked, so engine and editor
//! boots stay silent; a game boot plays `title` on its title screen and game.json `music` in game.
//! Engine boots register the audio resources lazily (known issue K1). `WP_MUTE=1` sets master to 0. Agent API: serve.rs `audio.*` (docs/AGENT_API.md).
use crate::audio_loop::{fade_in, loop_gain, successor_due};
use crate::runtime::Session;
use bevy::audio::{AudioPlayer, AudioSink, AudioSinkPlayback, AudioSource, PlaybackMode, PlaybackSettings, SpatialAudioSink, SpatialListener, SpatialScale, Volume};
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// Voices allowed at once on the sfx + ui buses (stealing beyond), and ambient loops at once.
pub const VOICE_CAP: usize = 24;
pub const AMBIENT_CAP: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bus {
    Music,
    Sfx,
    Ambient,
    Ui,
}
impl Bus {
    pub const ALL: [Bus; 4] = [Bus::Music, Bus::Sfx, Bus::Ambient, Bus::Ui];
    pub fn name(self) -> &'static str {
        match self {
            Bus::Music => "music",
            Bus::Sfx => "sfx",
            Bus::Ambient => "ambient",
            Bus::Ui => "ui",
        }
    }
    pub fn parse(s: &str) -> Option<Bus> {
        Bus::ALL.into_iter().find(|b| b.name() == s)
    }
}

/// Bus volumes, linear 0..1; `master` scales every bus.
#[derive(Resource, Clone, Debug)]
pub struct AudioBuses {
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub ambient: f32,
    pub ui: f32,
}
impl Default for AudioBuses {
    fn default() -> Self {
        let master = if std::env::var("WP_MUTE").is_ok() { 0.0 } else { 1.0 };
        AudioBuses { master, music: 0.8, sfx: 1.0, ambient: 0.9, ui: 0.9 }
    }
}
impl AudioBuses {
    pub fn get(&self, b: Bus) -> f32 {
        self.master
            * match b {
                Bus::Music => self.music,
                Bus::Sfx => self.sfx,
                Bus::Ambient => self.ambient,
                Bus::Ui => self.ui,
            }
    }
    /// Sets `master` or a bus by name; false for an unknown name.
    pub fn set(&mut self, name: &str, v: f32) -> bool {
        let slot = match name {
            "master" => &mut self.master,
            "music" => &mut self.music,
            "sfx" => &mut self.sfx,
            "ambient" => &mut self.ambient,
            "ui" => &mut self.ui,
            _ => return false,
        };
        *slot = v.clamp(0.0, 1.0);
        true
    }
    fn json(&self) -> Value {
        json!({"master": self.master, "music": self.music, "sfx": self.sfx, "ambient": self.ambient, "ui": self.ui})
    }
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct SfxDef {
    pub files: Vec<String>,
    pub bus: String,
    pub priority: u8,
    pub volume: f32,
    /// semitones, +-
    pub pitch_var: f32,
    /// dB, downward only
    pub vol_var: f32,
    pub ref_dist: f32,
    pub max_dist: f32,
    #[serde(rename = "loop")]
    pub looped: bool,
}
impl Default for SfxDef {
    fn default() -> Self {
        SfxDef { files: vec![], bus: "sfx".into(), priority: 5, volume: 1.0, pitch_var: 0.0, vol_var: 0.0, ref_dist: 2.0, max_dist: 40.0, looped: false }
    }
}

#[derive(Deserialize, Clone)]
#[serde(default)]
pub struct MusicDef {
    pub file: String,
    pub loop_start: f32,
    /// 0 = loop the whole file
    pub loop_end: f32,
    pub crossfade: f32,
    pub volume: f32,
    #[serde(rename = "loop")]
    pub looped: bool,
    pub duck_music: bool,
}
impl Default for MusicDef {
    fn default() -> Self {
        MusicDef { file: String::new(), loop_start: 0.0, loop_end: 0.0, crossfade: 1.5, volume: 1.0, looped: true, duck_music: false }
    }
}

#[derive(Resource, Default)]
pub struct AudioReg {
    sfx: HashMap<String, SfxDef>,
    music: HashMap<String, MusicDef>,
    handles: HashMap<String, Handle<AudioSource>>,
    warned: HashSet<String>,
}
impl AudioReg {
    fn load() -> Self {
        let dir = crate::textures::asset_root().join("assets");
        let read = |name: &str| -> Option<serde_json::Map<String, Value>> {
            let t = std::fs::read_to_string(dir.join("audio").join(name)).ok()?;
            match serde_json::from_str::<Value>(&t) {
                Ok(Value::Object(m)) => Some(m),
                Ok(_) => None,
                Err(e) => {
                    warn!("audio: assets/audio/{name}: {e}");
                    None
                }
            }
        };
        let mut reg = AudioReg::default();
        for (k, v) in read("sfx.json").unwrap_or_default() {
            match serde_json::from_value::<SfxDef>(v) {
                Ok(mut d) => {
                    let n = d.files.len();
                    d.files.retain(|f| dir.join(f).is_file());
                    if d.files.len() < n {
                        warn!("audio: sfx {k}: {} of {n} files missing", n - d.files.len());
                    }
                    reg.sfx.insert(k, d);
                }
                Err(e) => warn!("audio: sfx {k}: {e}"),
            }
        }
        for (k, v) in read("music.json").unwrap_or_default() {
            match serde_json::from_value::<MusicDef>(v) {
                Ok(mut d) => {
                    if !dir.join(&d.file).is_file() {
                        warn!("audio: music {k}: missing {}", d.file);
                        d.file.clear();
                    }
                    reg.music.insert(k, d);
                }
                Err(e) => warn!("audio: music {k}: {e}"),
            }
        }
        info!("audio: {} sfx ids, {} music ids", reg.sfx.len(), reg.music.len());
        reg
    }
    /// Logs a missing id or file once per key.
    fn warn_once(&mut self, key: String) {
        if self.warned.insert(key.clone()) {
            warn!("audio: {key} (plays nothing)");
        }
    }
    fn handle(&mut self, server: &AssetServer, file: &str) -> Handle<AudioSource> {
        self.handles.entry(file.to_string()).or_insert_with(|| server.load(file.to_string())).clone()
    }
    pub fn has_music(&self, id: &str) -> bool {
        self.music.get(id).is_some_and(|d| !d.file.is_empty())
    }
    pub fn has_sfx(&self, id: &str) -> bool {
        self.sfx.get(id).is_some_and(|d| !d.files.is_empty()) || self.music.get(id).is_some_and(|d| !d.looped && !d.file.is_empty())
    }
}

/// Where a voice sounds from: a fixed point or an entity it follows. None = 2D (ui, music).
#[derive(Clone, Copy, Debug)]
pub enum Src {
    At(Vec3),
    On(Entity),
}

enum Req {
    Sfx(String, Option<Src>, f32),
    Music(String, f32),
    Stop(f32),
    Step(Vec3),
}

/// The way game code asks for sound: queue requests, the plugin plays them this frame.
#[derive(Resource, Default)]
pub struct AudioQueue(Vec<Req>);
#[allow(dead_code)] // engine API for game code (controller, behaviours, pickups)
impl AudioQueue {
    pub fn play(&mut self, id: &str) {
        self.0.push(Req::Sfx(id.into(), None, 1.0));
    }
    pub fn play_at(&mut self, id: &str, pos: Vec3) {
        self.0.push(Req::Sfx(id.into(), Some(Src::At(pos)), 1.0));
    }
    pub fn play_on(&mut self, id: &str, e: Entity) {
        self.0.push(Req::Sfx(id.into(), Some(Src::On(e)), 1.0));
    }
    pub fn play_gain(&mut self, id: &str, src: Option<Src>, gain: f32) {
        self.0.push(Req::Sfx(id.into(), src, gain));
    }
    pub fn music(&mut self, id: &str, fade_s: f32) {
        self.0.push(Req::Music(id.into(), fade_s));
    }
    pub fn stop_music(&mut self, fade_s: f32) {
        self.0.push(Req::Stop(fade_s));
    }
    /// `step_<surface>` for the voxel under `pos` (feet), spatial at `pos`.
    pub fn footstep(&mut self, pos: Vec3) {
        self.0.push(Req::Step(pos));
    }
    /// A menu item press: back/resume -> menu_back, move -> menu_move, anything else -> menu_confirm.
    pub fn ui(&mut self, item: &str) {
        self.play(match item {
            "back" | "resume" => "menu_back",
            "move" => "menu_move",
            _ => "menu_confirm",
        });
    }
}

/// An ambient loop placed in the world: sounds within `radius`, fading over the last `fade_m`.
#[derive(Component, Clone)]
pub struct AmbientEmitter {
    pub id: String,
    pub radius: f32,
    pub fade_m: f32,
}
#[derive(Component)]
struct AmbientVoice(Entity);

#[derive(Component)]
pub struct Voice {
    id: String,
    bus: Bus,
    prio: u8,
    gain: f32,
    src: Option<Src>,
    ref_d: f32,
    max_d: f32,
    born: f32,
    amb: Option<(f32, f32)>,
}

#[derive(Component)]
struct MusicVoice {
    id: String,
    def: MusicDef,
    entry: f32,
    elapsed: f32,
    successor: bool,
    next_spawned: bool,
    env: f32,
    rate: f32,
    stinger: bool,
}

#[derive(Resource)]
pub struct MusicState {
    pub current: Option<String>,
    pub duck: f32,
}
impl Default for MusicState {
    fn default() -> Self {
        MusicState { current: None, duck: 1.0 }
    }
}

#[derive(Resource, Default)]
pub struct AudioStats {
    pub played: u32,
    pub stolen: u32,
    pub dropped: u32,
    pub culled: u32,
}

#[derive(Resource)]
struct ARng(u64);
impl ARng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
}

pub struct AudioPlugin;
impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        // Known issue K1 (docs/GAME_ENGINE_PLAN.md): an early resource shifts entity ids and darkens
        // near-camera shading in the gated --shots views. An engine boot therefore registers no audio
        // resource until the first `audio.*` call (`ensure`); a game boot registers them here.
        if crate::game::is_game() {
            ensure(app.world_mut());
        }
        app.add_systems(Update, (ensure_listener, scene_music, session_cues, auto_steps, process, ambient, update_voices, update_music).chain().run_if(resource_exists::<AudioReg>));
    }
}

/// Registers the audio resources once (game boots at build, engine boots on the first `audio.*` call).
pub fn ensure(world: &mut World) {
    if world.contains_resource::<AudioReg>() {
        return;
    }
    world.insert_resource(AudioReg::load());
    world.init_resource::<AudioQueue>();
    world.init_resource::<AudioBuses>();
    world.init_resource::<AudioStats>();
    world.init_resource::<MusicState>();
    world.insert_resource(ARng(0x9E37_79B9_7F4A_7C15));
}

/// Inverse-distance falloff (1 inside `r`) fading smoothly to 0 at `m`.
pub fn falloff(d: f32, r: f32, m: f32) -> f32 {
    if d <= r {
        1.0
    } else if d >= m {
        0.0
    } else {
        let x = ((m - d) / (0.3 * m)).clamp(0.0, 1.0);
        (r / d) * x * x * (3.0 - 2.0 * x)
    }
}

fn amb_fade(d: f32, r: f32, f: f32) -> f32 {
    let x = ((r - d) / f.max(0.1)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// rodio pans by ear distance; our falloff does the distance, so the emitter sits 0.5 m from the
/// listener (ears 1 m apart, both within rodio's unit-gain radius) in the source's direction.
fn virt(l: Vec3, p: Vec3) -> Vec3 {
    let d = p - l;
    if d.length_squared() < 1e-4 { l } else { l + d.normalize() * 0.5 }
}

/// Footstep surface family of the voxel under `pos`: grass (felt, soil), stone, wood, water, sand,
/// cardboard; by material name, water first.
pub fn surface(vw: &crate::voxel::World, water: Option<&crate::water::Water>, pos: Vec3) -> &'static str {
    let c = (pos / crate::voxel::VOXEL).floor().as_ivec3();
    if let Some(w) = water {
        if w.get(c) > 0 || w.get(c - IVec3::Y) > 0 {
            return "water";
        }
    }
    for dy in 0..6 {
        let m = vw.get(c - IVec3::Y * dy).mat;
        if m == 0 {
            continue;
        }
        let n = crate::voxel::mat(m).map(|d| d.name.to_ascii_lowercase()).unwrap_or_default();
        let has = |ks: &[&str]| ks.iter().any(|k| n.contains(k));
        return if has(&["water"]) {
            "water"
        } else if has(&["cardboard", "card", "paper"]) {
            "cardboard"
        } else if has(&["timber", "oak", "wood", "plank", "log"]) {
            "wood"
        } else if has(&["stone", "rock", "basalt", "brick", "marble", "slate", "tile", "plaster", "iron", "bronze", "glass"]) {
            "stone"
        } else if has(&["sand", "gravel", "ash", "snow"]) {
            "sand"
        } else {
            "grass"
        };
    }
    "grass"
}

pub fn surface_at(world: &World, pos: Vec3) -> &'static str {
    match world.get_resource::<crate::state::Vw>() {
        Some(vw) => surface(&vw.0, world.get_resource::<crate::state::Wtr>().map(|w| &w.0), pos),
        None => "grass",
    }
}

fn ensure_listener(mut commands: Commands, have: Query<(), With<SpatialListener>>, cams: Query<Entity, With<Camera3d>>) {
    if have.is_empty() {
        if let Some(e) = cams.iter().next() {
            commands.entity(e).insert(SpatialListener::new(1.0));
        }
    }
}

/// A game boot: `title` on the title screen, game.json `music` in game, fades out while loading.
/// Engine boots never change music on their own.
fn scene_music(state: Option<Res<State<crate::game::AppState>>>, mut last: Local<Option<crate::game::AppState>>, reg: Res<AudioReg>, mut q: ResMut<AudioQueue>) {
    use crate::game::AppState as A;
    let Some(s) = state.map(|s| *s.get()) else { return };
    if *last == Some(s) || !crate::game::is_game() {
        *last = Some(s);
        return;
    }
    *last = Some(s);
    match s {
        A::Title if reg.has_music("title") => q.music("title", 1.0),
        A::InGame => match crate::game::manifest().and_then(|g| g.music.clone()) {
            Some(id) => q.music(&id, 1.5),
            None => q.stop_music(1.5),
        },
        A::Loading => q.stop_music(1.2),
        _ => {}
    }
}

fn session_cues(session: Res<Session>, mut last: Local<bool>, mut q: ResMut<AudioQueue>) {
    let paused = session.playing() && session.paused();
    if paused && !*last {
        q.play("pause");
    }
    *last = paused;
}

/// Footsteps for the play pawn in a game boot (the engine's own walk mode); a game controller can
/// call `AudioQueue::footstep` itself instead.
fn auto_steps(session: Res<Session>, time: Res<Time>, players: Query<(&Transform, &crate::state::Player)>, mut acc: Local<f32>, mut q: ResMut<AudioQueue>) {
    if !crate::game::is_game() || !session.playing() || session.paused() {
        return;
    }
    let Ok((t, p)) = players.single() else { return };
    let v = Vec2::new(p.vel.x, p.vel.z).length();
    if !matches!(p.mode, crate::player::Move::Walk) || v < 0.8 || p.vel.y.abs() > 1.5 {
        *acc = 0.0;
        return;
    }
    *acc += v * time.delta_secs();
    if *acc >= (0.5 + v * 0.06).min(1.0) {
        *acc = 0.0;
        q.footstep(t.translation);
    }
}

#[allow(clippy::too_many_arguments)]
fn process(
    mut commands: Commands,
    mut queue: ResMut<AudioQueue>,
    mut reg: ResMut<AudioReg>,
    server: Res<AssetServer>,
    buses: Res<AudioBuses>,
    (mut stats, mut rng, mut ms): (ResMut<AudioStats>, ResMut<ARng>, ResMut<MusicState>),
    real: Res<Time<Real>>,
    voices: Query<(Entity, &Voice)>,
    mut music: Query<&mut MusicVoice>,
    listener: Query<&GlobalTransform, With<SpatialListener>>,
    places: Query<&GlobalTransform>,
    (vw, wtr): (Option<Res<crate::state::Vw>>, Option<Res<crate::state::Wtr>>),
) {
    if queue.0.is_empty() {
        return;
    }
    let now = real.elapsed_secs();
    let lp = listener.iter().next().map(|g| g.translation());
    let mut pool: Vec<(Entity, u8, f32)> = voices.iter().filter(|(_, v)| matches!(v.bus, Bus::Sfx | Bus::Ui)).map(|(e, v)| (e, v.prio, v.born)).collect();
    for req in std::mem::take(&mut queue.0) {
        let (id, src, gain) = match req {
            Req::Music(id, fade) => {
                start_music(&mut commands, &mut reg, &server, &buses, &mut music, &mut ms, &id, fade);
                continue;
            }
            Req::Stop(fade) => {
                for mut m in music.iter_mut().filter(|m| !m.stinger) {
                    m.rate = if fade > 0.0 { -1.0 / fade } else { -1000.0 };
                }
                ms.current = None;
                continue;
            }
            Req::Step(pos) => {
                let s = vw.as_ref().map(|v| surface(&v.0, wtr.as_ref().map(|w| &w.0), pos)).unwrap_or("grass");
                (format!("step_{s}"), Some(Src::At(pos)), 1.0)
            }
            Req::Sfx(id, src, gain) => (id, src, gain),
        };
        let Some(def) = reg.sfx.get(&id).cloned() else {
            if reg.music.get(&id).is_some_and(|d| !d.looped) {
                start_music(&mut commands, &mut reg, &server, &buses, &mut music, &mut ms, &id, 0.0);
            } else {
                reg.warn_once(format!("no sfx id {id}"));
            }
            continue;
        };
        if def.files.is_empty() {
            reg.warn_once(format!("sfx {id} has no files"));
            continue;
        }
        let bus = Bus::parse(&def.bus).unwrap_or(Bus::Sfx);
        let pos = match src {
            Some(Src::At(p)) => Some(p),
            Some(Src::On(e)) => places.get(e).ok().map(|g| g.translation()),
            None => None,
        };
        let mut fall = 1.0;
        if let (Some(p), Some(l)) = (pos, lp) {
            fall = falloff(p.distance(l), def.ref_dist, def.max_dist);
            if fall <= 0.0 {
                stats.culled += 1;
                continue;
            }
        }
        if matches!(bus, Bus::Sfx | Bus::Ui) && pool.len() >= VOICE_CAP {
            let (i, &(victim, prio, _)) = pool.iter().enumerate().min_by(|a, b| (a.1.1, a.1.2).partial_cmp(&(b.1.1, b.1.2)).unwrap()).unwrap();
            if prio > def.priority {
                stats.dropped += 1;
                continue;
            }
            commands.entity(victim).try_despawn();
            pool.swap_remove(i);
            stats.stolen += 1;
        }
        let file = def.files[((rng.f() * def.files.len() as f32) as usize).min(def.files.len() - 1)].clone();
        let h = reg.handle(&server, &file);
        let speed = 2f32.powf((rng.f() * 2.0 - 1.0) * def.pitch_var / 12.0);
        let g = def.volume * 10f32.powf(-rng.f() * def.vol_var / 20.0) * gain;
        let spatial = pos.is_some() && lp.is_some();
        let at = match (pos, lp) {
            (Some(p), Some(l)) => virt(l, p),
            _ => Vec3::ZERO,
        };
        let settings = PlaybackSettings {
            mode: PlaybackMode::Despawn,
            volume: Volume::Linear(g * buses.get(bus) * fall),
            speed,
            spatial,
            spatial_scale: Some(SpatialScale::new(1.0)),
            ..PlaybackSettings::DESPAWN
        };
        let src = if spatial { src } else { None };
        let e = commands
            .spawn((AudioPlayer::new(h), settings, Transform::from_translation(at), Voice { id, bus, prio: def.priority, gain: g, src, ref_d: def.ref_dist, max_d: def.max_dist, born: now, amb: None }))
            .id();
        if matches!(bus, Bus::Sfx | Bus::Ui) {
            pool.push((e, def.priority, now));
        }
        stats.played += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn start_music(commands: &mut Commands, reg: &mut AudioReg, server: &AssetServer, buses: &AudioBuses, music: &mut Query<&mut MusicVoice>, ms: &mut MusicState, id: &str, fade: f32) {
    let Some(def) = reg.music.get(id).cloned() else {
        reg.warn_once(format!("no music id {id}"));
        return;
    };
    if def.file.is_empty() {
        reg.warn_once(format!("music {id} has no file"));
        return;
    }
    let h = reg.handle(server, &def.file);
    if !def.looped {
        let v0 = def.volume * buses.get(Bus::Music);
        spawn_music(commands, h, id, def, 0.0, false, 1.0, 0.0, true, v0);
        return;
    }
    if ms.current.as_deref() == Some(id) {
        return;
    }
    for mut m in music.iter_mut().filter(|m| !m.stinger) {
        m.rate = if fade > 0.0 { -1.0 / fade } else { -1000.0 };
    }
    let (env, rate) = if fade > 0.0 { (0.0, 1.0 / fade) } else { (1.0, 0.0) };
    let v0 = def.volume * fade_in(env) * buses.get(Bus::Music) * ms.duck;
    spawn_music(commands, h, id, def, 0.0, false, env, rate, false, v0);
    ms.current = Some(id.to_string());
}

#[allow(clippy::too_many_arguments)]
fn spawn_music(commands: &mut Commands, h: Handle<AudioSource>, id: &str, def: MusicDef, entry: f32, successor: bool, env: f32, rate: f32, stinger: bool, v0: f32) {
    let region = def.looped && def.loop_end > entry;
    let settings = PlaybackSettings {
        mode: if def.looped && def.loop_end <= 0.0 { PlaybackMode::Loop } else { PlaybackMode::Despawn },
        volume: Volume::Linear(v0),
        start_position: (entry > 0.0).then(|| Duration::from_secs_f32(entry)),
        duration: region.then(|| Duration::from_secs_f32(def.loop_end - entry)),
        ..PlaybackSettings::DESPAWN
    };
    commands.spawn((AudioPlayer::new(h), settings, MusicVoice { id: id.to_string(), def, entry, elapsed: 0.0, successor, next_spawned: false, env, rate, stinger }));
}

#[allow(clippy::type_complexity)]
fn ambient(
    mut commands: Commands,
    mut reg: ResMut<AudioReg>,
    server: Res<AssetServer>,
    buses: Res<AudioBuses>,
    real: Res<Time<Real>>,
    listener: Query<&GlobalTransform, With<SpatialListener>>,
    emitters: Query<(Entity, &GlobalTransform, &AmbientEmitter, Option<&AmbientVoice>)>,
    voices: Query<(), With<Voice>>,
) {
    let Some(l) = listener.iter().next().map(|g| g.translation()) else { return };
    let mut live = emitters.iter().filter(|e| e.3.is_some()).count();
    for (e, gt, em, av) in emitters.iter() {
        let p = gt.translation();
        let d = p.distance(l);
        match av {
            None if d < em.radius && live < AMBIENT_CAP => {
                let Some(def) = reg.sfx.get(&em.id).cloned() else {
                    reg.warn_once(format!("no ambient id {}", em.id));
                    continue;
                };
                let Some(file) = def.files.first() else { continue };
                let h = reg.handle(&server, file);
                let bus = Bus::parse(&def.bus).unwrap_or(Bus::Ambient);
                let g = def.volume;
                let settings = PlaybackSettings {
                    mode: PlaybackMode::Loop,
                    volume: Volume::Linear(g * buses.get(bus) * amb_fade(d, em.radius, em.fade_m)),
                    spatial: true,
                    spatial_scale: Some(SpatialScale::new(1.0)),
                    ..PlaybackSettings::LOOP
                };
                let voice = Voice { id: em.id.clone(), bus, prio: def.priority, gain: g, src: Some(Src::On(e)), ref_d: def.ref_dist, max_d: def.max_dist, born: real.elapsed_secs(), amb: Some((em.radius, em.fade_m)) };
                let v = commands.spawn((AudioPlayer::new(h), settings, Transform::from_translation(virt(l, p)), voice)).id();
                commands.entity(e).insert(AmbientVoice(v));
                live += 1;
            }
            Some(AmbientVoice(v)) if d > em.radius + 2.0 || voices.get(*v).is_err() => {
                commands.entity(*v).try_despawn();
                commands.entity(e).remove::<AmbientVoice>();
            }
            _ => {}
        }
    }
}

#[allow(clippy::type_complexity)]
fn update_voices(
    mut commands: Commands,
    buses: Res<AudioBuses>,
    listener: Query<&GlobalTransform, With<SpatialListener>>,
    places: Query<&GlobalTransform, Without<Voice>>,
    mut q: Query<(Entity, &Voice, &mut Transform, Option<&mut AudioSink>, Option<&mut SpatialAudioSink>)>,
) {
    let lp = listener.iter().next().map(|g| g.translation());
    for (e, v, mut t, sink, ssink) in q.iter_mut() {
        let pos = match v.src {
            Some(Src::At(p)) => Some(p),
            Some(Src::On(s)) => match places.get(s) {
                Ok(g) => Some(g.translation()),
                Err(_) if v.amb.is_some() => {
                    commands.entity(e).try_despawn();
                    continue;
                }
                Err(_) => None,
            },
            None => None,
        };
        let mut g = v.gain * buses.get(v.bus);
        if let (Some(p), Some(l)) = (pos, lp) {
            let d = p.distance(l);
            g *= match v.amb {
                Some((r, f)) => amb_fade(d, r, f),
                None => falloff(d, v.ref_d, v.max_d),
            };
            let at = virt(l, p);
            if t.translation.distance_squared(at) > 1e-6 {
                t.translation = at;
            }
        }
        if let Some(mut s) = sink {
            s.set_volume(Volume::Linear(g));
        }
        if let Some(mut s) = ssink {
            s.set_volume(Volume::Linear(g));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_music(
    mut commands: Commands,
    real: Res<Time<Real>>,
    buses: Res<AudioBuses>,
    mut ms: ResMut<MusicState>,
    session: Res<Session>,
    mut reg: ResMut<AudioReg>,
    server: Res<AssetServer>,
    mut q: Query<(Entity, &mut MusicVoice, Option<&mut AudioSink>)>,
) {
    let dt = real.delta_secs().min(0.1);
    let sting = q.iter().any(|(_, m, s)| m.stinger && m.def.duck_music && s.is_some());
    let target = if sting { 0.15 } else if session.playing() && session.paused() { 0.4 } else { 1.0 };
    ms.duck += (target - ms.duck) * (dt * 5.0).min(1.0);
    let mut next: Vec<(MusicDef, String, f32, f32)> = vec![];
    for (e, mut m, sink) in q.iter_mut() {
        let Some(mut sink) = sink else { continue };
        m.elapsed += dt;
        m.env = (m.env + m.rate * dt).clamp(0.0, 1.0);
        if m.rate < 0.0 && m.env <= 0.0 {
            commands.entity(e).try_despawn();
            continue;
        }
        if m.rate > 0.0 && m.env >= 1.0 {
            m.rate = 0.0;
        }
        let pos = m.entry + m.elapsed;
        let (le, xf) = (m.def.loop_end, m.def.crossfade);
        let mut lg = 1.0;
        if !m.stinger && le > 0.0 {
            if !m.next_spawned && successor_due(pos, le, xf) {
                m.next_spawned = true;
                next.push((m.def.clone(), m.id.clone(), m.env, m.rate));
            }
            if pos >= le {
                commands.entity(e).try_despawn();
                continue;
            }
            lg = loop_gain(pos, m.entry, le, xf, m.successor);
        }
        let duck = if m.stinger { 1.0 } else { ms.duck };
        sink.set_volume(Volume::Linear(m.def.volume * fade_in(m.env) * lg * duck * buses.get(Bus::Music)));
    }
    for (def, id, env, rate) in next {
        let h = reg.handle(&server, &def.file);
        let entry = def.loop_start;
        spawn_music(&mut commands, h, &id, def, entry, true, env, rate, false, 0.0);
    }
}

/// `audio.stats`: voices by bus (spawned / sounding), music, duck, buses, counters.
pub fn stats_json(world: &mut World) -> Value {
    let mut by: HashMap<&'static str, (u32, u32)> = Bus::ALL.iter().map(|b| (b.name(), (0, 0))).collect();
    let mut ids: Vec<String> = vec![];
    let mut q = world.query::<(&Voice, Has<AudioSink>, Has<SpatialAudioSink>)>();
    for (v, a, b) in q.iter(world) {
        let c = by.entry(v.bus.name()).or_default();
        c.0 += 1;
        if a || b {
            c.1 += 1;
        }
        ids.push(v.id.clone());
    }
    let mut mq = world.query::<(&MusicVoice, Has<AudioSink>)>();
    let mut tracks = vec![];
    for (m, s) in mq.iter(world) {
        let c = by.entry("music").or_default();
        c.0 += 1;
        if s {
            c.1 += 1;
        }
        tracks.push(json!({"id": m.id, "pos_s": ((m.entry + m.elapsed) * 100.0).round() / 100.0, "env": (m.env * 100.0).round() / 100.0, "successor": m.successor, "stinger": m.stinger}));
    }
    let listeners = world.query_filtered::<(), With<SpatialListener>>().iter(world).count();
    let total: u32 = by.values().map(|c| c.0).sum();
    let sounding: u32 = by.values().map(|c| c.1).sum();
    let by_bus: serde_json::Map<String, Value> = by.iter().map(|(k, c)| (k.to_string(), json!({"voices": c.0, "sounding": c.1}))).collect();
    let st = world.resource::<AudioStats>();
    let (played, stolen, dropped, culled) = (st.played, st.stolen, st.dropped, st.culled);
    let ms = world.resource::<MusicState>();
    let (current, duck) = (ms.current.clone(), (ms.duck * 100.0).round() / 100.0);
    let reg = world.resource::<AudioReg>();
    let mut warned: Vec<String> = reg.warned.iter().cloned().collect();
    warned.sort();
    json!({
        "voices": total, "sounding": sounding, "by_bus": by_bus, "ids": ids, "cap": VOICE_CAP,
        "music": {"current": current, "duck": duck, "tracks": tracks},
        "buses": world.resource::<AudioBuses>().json(),
        "played": played, "stolen": stolen, "dropped": dropped, "culled": culled,
        "registry": {"sfx": reg.sfx.len(), "music": reg.music.len()}, "warned": warned,
        "listener": listeners,
    })
}

type Fail = (i64, String, String);

/// The `audio.*` methods of the agent API (serve.rs).
pub fn api(world: &mut World, method: &str, p: &Value) -> Result<Value, Fail> {
    ensure(world);
    let s = |k: &str| p.get(k).and_then(|v| v.as_str()).map(String::from);
    let f = |k: &str| p.get(k).and_then(|v| v.as_f64()).map(|x| x as f32);
    let v3 = |k: &str| -> Option<Vec3> {
        let a = p.get(k)?.as_array()?;
        (a.len() == 3).then(|| Vec3::new(a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32))
    };
    let need = |k: &str, m: &str| -> Fail { (-32602, format!("{m} needs `{k}`"), "docs/AGENT_API.md, audio".into()) };
    match method {
        "audio.play" => {
            let id = s("id").ok_or_else(|| need("id", method))?;
            let pos = v3("pos");
            let known = world.resource::<AudioReg>().has_sfx(&id);
            world.resource_mut::<AudioQueue>().play_gain(&id, pos.map(Src::At), f("gain").unwrap_or(1.0));
            Ok(json!({"queued": id, "known": known, "pos": pos.map(|v| [v.x, v.y, v.z])}))
        }
        "audio.music" => {
            let id = s("id").ok_or_else(|| need("id", method))?;
            let fade = f("fade_s").unwrap_or(1.5).max(0.0);
            let known = world.resource::<AudioReg>().has_music(&id);
            world.resource_mut::<AudioQueue>().music(&id, fade);
            Ok(json!({"music": id, "fade_s": fade, "known": known}))
        }
        "audio.stop_music" => {
            let fade = f("fade_s").unwrap_or(1.5).max(0.0);
            world.resource_mut::<AudioQueue>().stop_music(fade);
            Ok(json!({"stopping": true, "fade_s": fade}))
        }
        "audio.volume" => {
            let bus = s("bus").ok_or_else(|| need("bus", method))?;
            let v = f("value").ok_or_else(|| need("value", method))?;
            if !world.resource_mut::<AudioBuses>().set(&bus, v) {
                return Err((-32602, format!("no bus {bus}"), "master, music, sfx, ambient, ui".into()));
            }
            Ok(json!({"buses": world.resource::<AudioBuses>().json()}))
        }
        "audio.stats" => Ok(stats_json(world)),
        "audio.footstep" => {
            let pos = v3("pos").ok_or_else(|| need("pos", method))?;
            let surf = surface_at(world, pos);
            world.resource_mut::<AudioQueue>().footstep(pos);
            Ok(json!({"surface": surf, "id": format!("step_{surf}")}))
        }
        "audio.ambient" => {
            let id = s("id").ok_or_else(|| need("id", method))?;
            let pos = v3("pos").ok_or_else(|| need("pos", method))?;
            let em = AmbientEmitter { id: id.clone(), radius: f("radius").unwrap_or(12.0).max(0.5), fade_m: f("fade_m").unwrap_or(4.0) };
            let e = world.spawn((em, Transform::from_translation(pos))).id();
            Ok(json!({"emitter": e.to_bits(), "id": id, "known": world.resource::<AudioReg>().has_sfx(&id)}))
        }
        _ => Err((-32601, format!("no method {method}"), "docs/AGENT_API.md lists the audio.* methods".into())),
    }
}

#[cfg(test)]
mod tests {
    use crate::audio_loop::{loop_gain, successor_due};

    #[test]
    fn audio_loop_seam_is_equal_power() {
        let (ls, le, xf) = (2.0, 60.0, 1.5);
        for i in 0..=30 {
            let t = i as f32 / 30.0 * xf;
            let a = loop_gain(le - xf + t, 0.0, le, xf, false);
            let b = loop_gain(ls + t, ls, le, xf, true);
            assert!((a * a + b * b - 1.0).abs() < 1e-4, "power {} at {t}", a * a + b * b);
        }
        assert!(successor_due(le - xf, le, xf) && !successor_due(le - xf - 0.01, le, xf));
        assert_eq!(loop_gain(le, 0.0, le, xf, false), 0.0);
    }

    #[test]
    fn audio_falloff_is_monotone() {
        let mut last = 1.0;
        for d in 0..60 {
            let g = super::falloff(d as f32, 2.0, 40.0);
            assert!(g <= last + 1e-6 && (0.0..=1.0).contains(&g));
            last = g;
        }
        assert_eq!(super::falloff(40.0, 2.0, 40.0), 0.0);
    }
}
