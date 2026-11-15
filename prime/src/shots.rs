//! `--shots <dir>`: renders preset views to PNG files and exits. The window stays
//! behind other windows and never takes focus, so it doesn't disturb the desktop.
//!
//! Deterministic capture (round 2, A1a): every shot (a `--shots` view or a script `shot` op) goes
//! through [`Capture`], so two runs of one build give the same pixels:
//! 1. **Wait** (game time frozen) until the world is ready: streaming queue, ring and mesh tasks
//!    done, far tiles done, the character's glTF loaded and bound, no render pipeline pending,
//!    water meshes built; the same for [`READY_RUN`] frames in a row (pipelined rendering lags one).
//! 2. **Settle**: game time jumps to [`shot_time`] (from the shot name) less [`SETTLE`] steps, the
//!    frame counter is set to a fixed value and TAA history is reset; then [`SETTLE`] fixed 60 Hz
//!    steps run the sims (water and flood, fire, character, auto exposure).
//! 3. **Hold**: frozen at exactly `shot_time` until ready again (the settle's water re-meshes).
//! 4. **Still**: frame counter fixed again, TAA reset, [`STILL`] frames (two full jitter cycles)
//!    with the camera and time still, then the capture on that fixed phase.
//!
//! A frozen frame has a zero delta: the water doesn't step, auto exposure doesn't move, every
//! time-driven shader (grass wind, water, fire, clouds, sky) sees the shot's fixed time.
//! Each finished shot prints a `SHOTCAM {json}` line (camera sanity, the first slice of World
//! Sight): % sky, % near-clip rays, camera inside solid or water, the subject and the readiness
//! timeouts; `bad` lists the reasons tools/gate_stats.py reports as BADCAM.

use crate::state::*;
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::app::AppExit;
use bevy::diagnostic::FrameCount;
use bevy::prelude::*;
use bevy::render::render_resource::PipelineCache;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::time::TimeUpdateStrategy;
use bevy::window::PrimaryWindow;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct ShotView {
    pub name: String,
    pub eye: Vec3,
    pub target: Vec3,
    /// use the normal player camera with the builder UI visible
    pub ui: bool,
}

#[derive(Resource)]
pub struct ShotPlan {
    pub dir: String,
    pub views: Vec<ShotView>,
    pub idx: usize,
    /// 0 = the current view's capture not begun yet; then frames since it began
    pub frame: u32,
    /// re-captures of the current view after an empty (1x1) file
    pub tries: u32,
}

/// The game-time step of a stepping capture frame (60 Hz).
pub const STEP: Duration = Duration::from_nanos(16_666_667);
/// Fixed sim steps before a shot (water, fire, character, auto exposure settle).
const SETTLE: u32 = 50;
/// Still frames after the TAA reset before the capture: two cycles of Bevy's 8 Halton offsets.
const STILL: u32 = 16;
/// Ready frames in a row before a phase moves on.
const READY_RUN: u32 = 3;
/// Frames a phase waits for readiness before it shoots anyway (logged as `late` in SHOTCAM).
const READY_MAX: u32 = 3600;

/// The capture clock owns game time (`--shots`, or a script with `shot` ops).
static CLOCK: AtomicBool = AtomicBool::new(false);
/// Last frame's world readiness (streaming, far tiles, assets, pipelines): scripts on the capture
/// clock only advance on ready frames, so their waits cover the same game time in every run.
static WORLD_READY: AtomicBool = AtomicBool::new(false);
/// Water chunks dirty or meshing (main.rs remesh_water).
pub static WATER_PENDING: AtomicUsize = AtomicUsize::new(0);
/// The character's glTF is loading, or its spawned scene isn't bound yet (character.rs).
pub static CHAR_PENDING: AtomicBool = AtomicBool::new(false);

/// Last frame's unready subsystems as bits (see [`not_ready`]); 0 = the capture barrier is open.
static NOT_READY: AtomicU8 = AtomicU8::new(0xff);
/// The subsystem names of the readiness bits, in bit order.
pub const SUBSYSTEMS: [&str; 5] = ["streaming", "far", "pipelines", "assets", "water"];

/// Last frame's readiness per subsystem (`--serve` engine.status): (name, ready).
pub fn readiness() -> Vec<(&'static str, bool)> {
    let b = NOT_READY.load(Relaxed);
    SUBSYSTEMS.iter().enumerate().map(|(i, n)| (*n, b & (1 << i) == 0)).collect()
}

pub fn clock_on() -> bool {
    CLOCK.load(Relaxed)
}
pub fn world_ready() -> bool {
    WORLD_READY.load(Relaxed)
}

/// Render pipelines still compiling (written by the render world each frame).
#[derive(Resource, Clone, Default)]
pub struct Pipes(Arc<AtomicUsize>);

fn count_pipes(cache: Res<PipelineCache>, p: Res<Pipes>) {
    p.0.store(cache.waiting_pipelines().count(), Relaxed);
}

pub struct CapturePlugin;

impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        let pipes = Pipes::default();
        app.insert_resource(pipes.clone()).init_resource::<Capture>();
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.insert_resource(pipes).add_systems(Render, count_pipes.in_set(RenderSystems::Cleanup));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Wait,
    Settle,
    Hold,
    Still,
    Save,
}

struct Job {
    name: String,
    path: String,
    subject: String,
    target: Option<Vec3>,
    phase: Phase,
    n: u32,
    run: u32,
    waited: u32,
    late: Vec<String>,
    /// game time override (capture.frames: consecutive times); None = `shot_time(name)`
    time: Option<Duration>,
}

/// The shot in progress (see the module doc). Callers `begin` one, then wait while `busy`.
#[derive(Resource, Default)]
pub struct Capture {
    job: Option<Job>,
    /// the next shot skips the readiness barrier and TAA settle (a mid-load UI frame, serve `now`)
    pub now: bool,
    /// vertical field of view the sanity rays use (0 = Bevy's default, pi/4)
    pub fov: f32,
    /// the last finished shot's SHOTCAM json
    pub last: Option<String>,
}

impl Capture {
    pub fn begin(&mut self, name: &str, path: String, subject: String, target: Option<Vec3>) {
        self.begin_at(name, path, subject, target, None);
    }
    /// `begin` with the game time given (None = the name's [`shot_time`]).
    pub fn begin_at(&mut self, name: &str, path: String, subject: String, target: Option<Vec3>, time: Option<Duration>) {
        let now = std::mem::take(&mut self.now);
        self.job = Some(Job { name: name.into(), path, subject, target, phase: if now { Phase::Still } else { Phase::Wait }, n: if now { STILL - 2 } else { 0 }, run: 0, waited: 0, late: Vec::new(), time });
    }
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
}

/// A shot's game time: the same in every run and for any subset of views (FNV-1a of the name),
/// 100..1100 s (under the shaders' 3600 s wrap).
pub fn shot_time(name: &str) -> Duration {
    let h = name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    Duration::from_millis(100_000 + (h % 1_000_000) as u64)
}

/// Sets virtual time to `t` with a zero delta (keeps its max delta and pause state).
fn set_time(v: &mut Time<Virtual>, t: Duration) {
    let mut n = Time::<Virtual>::default();
    n.set_max_delta(v.max_delta());
    if v.is_paused() {
        n.pause();
    }
    n.advance_to(t);
    n.advance_by(Duration::ZERO);
    *v = n;
}

/// The capture state machine and clock, last in Update (after streaming, far tiles, water).
#[allow(clippy::too_many_arguments)]
pub fn drive(
    mut cap: ResMut<Capture>,
    plan: Option<Res<ShotPlan>>,
    st: Res<crate::streaming::Streamer>,
    far: Res<crate::far::Far>,
    vw: Res<Vw>,
    wtr: Res<Wtr>,
    wg: Option<Res<crate::streaming::GenRes>>,
    pipes: Res<Pipes>,
    mut clock: ResMut<TimeUpdateStrategy>,
    mut virt: ResMut<Time<Virtual>>,
    mut frames: ResMut<FrameCount>,
    mut taa: Query<&mut TemporalAntiAliasing>,
    cam: Query<&Transform, With<CamRig>>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut commands: Commands,
) {
    let on = plan.is_some() || crate::script::capture_clock();
    CLOCK.store(on, Relaxed);
    // readiness every frame (a game's loading screen reads it too); the clock only when on
    let mut why: Vec<&str> = Vec::new();
    if st.busy || !vw.0.dirty.is_empty() {
        why.push("streaming");
    }
    if !far.idle() {
        why.push("far");
    }
    if pipes.0.load(Relaxed) > 0 {
        why.push("pipelines");
    }
    if CHAR_PENDING.load(Relaxed) {
        why.push("assets");
    }
    WORLD_READY.store(why.is_empty(), Relaxed);
    if WATER_PENDING.load(Relaxed) > 0 {
        why.push("water");
    }
    NOT_READY.store(SUBSYSTEMS.iter().enumerate().filter(|(_, n)| why.contains(n)).fold(0u8, |b, (i, _)| b | 1 << i), Relaxed);
    let ready = why.is_empty();
    if !on {
        return;
    }
    let Some(job) = cap.job.as_mut() else {
        // between shots: a script steps (frozen while the world streams); --shots stands still
        let d = if plan.is_none() && world_ready() { STEP } else { Duration::ZERO };
        *clock = TimeUpdateStrategy::ManualDuration(d);
        return;
    };
    job.run = if ready { job.run + 1 } else { 0 };
    job.n += 1;
    let mut d = Duration::ZERO;
    let mut done = false;
    let mut shotcam = None;
    let fov = if cap.fov > 0.0 { cap.fov } else { std::f32::consts::FRAC_PI_4 };
    let Some(job) = cap.job.as_mut() else { return };
    match job.phase {
        Phase::Wait | Phase::Hold => {
            job.waited += 1;
            let late = job.waited >= READY_MAX;
            if late {
                warn!("shot {}: not ready after {} frames ({:?}: {})", job.name, READY_MAX, job.phase, why.join("+"));
                job.late.push(format!("{:?}:{}", job.phase, why.join("+")));
            }
            if job.run >= READY_RUN || late {
                job.waited = 0;
                // a fixed frame counter (TAA jitter, SSAO, shadow and fog noise) and fresh TAA history
                frames.0 = if job.phase == Phase::Wait { 1 << 16 } else { 1 << 17 };
                for mut t in &mut taa {
                    t.reset = true;
                }
                if job.phase == Phase::Wait {
                    set_time(&mut virt, job.time.unwrap_or_else(|| shot_time(&job.name)).saturating_sub(STEP * SETTLE));
                    job.phase = Phase::Settle;
                    d = STEP;
                } else {
                    job.phase = Phase::Still;
                }
                job.n = 0;
            }
        }
        Phase::Settle => {
            if job.n < SETTLE {
                d = STEP;
            } else {
                job.phase = Phase::Hold;
                job.n = 0;
                job.run = 0;
            }
        }
        Phase::Still => {
            if job.n == STILL {
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(job.path.clone()));
                job.phase = Phase::Save;
                job.n = 0;
            }
        }
        Phase::Save => {
            let ok = std::fs::metadata(&job.path).map(|m| m.len() > 4096).unwrap_or(false);
            if ok || job.n > 120 {
                if let Ok(t) = cam.single() {
                    let aspect = win.width() / win.height().max(1.0);
                    let s = sanity(job, t, aspect, fov, &vw.0, &wtr.0, wg.as_deref().map(|g| &*g.0));
                    println!("SHOTCAM {s}");
                    shotcam = Some(s);
                }
                done = true;
            }
        }
    }
    if done {
        cap.job = None;
        cap.last = shotcam;
    }
    *clock = TimeUpdateStrategy::ManualDuration(d);
}

/// Camera sanity of a finished shot as one JSON object: 32x18 rays through the frame against the
/// streamed voxels (800 m) and the terrain height field (8 km); a ray that hits neither is sky,
/// one that hits voxels within 1 m is a near-clip hit.
fn sanity(job: &Job, t: &Transform, aspect: f32, fov: f32, vw: &crate::voxel::World, wtr: &crate::water::Water, wg: Option<&crate::worldgen::Gen>) -> String {
    let (eye, f) = (t.translation, t.forward().as_vec3());
    let right = f.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(f);
    let th = (fov * 0.5).tan();
    let (nx, ny) = (32, 18);
    let (mut sky, mut near) = (0, 0);
    let vox_d = |dir: Vec3, max: f32| vw.raycast(eye, dir, max).map(|(v, _)| ((v.as_vec3() + 0.5) * crate::voxel::VOXEL - eye).length());
    for j in 0..ny {
        for i in 0..nx {
            let ndc = Vec2::new((i as f32 + 0.5) / nx as f32 * 2.0 - 1.0, 1.0 - (j as f32 + 0.5) / ny as f32 * 2.0);
            let dir = (f + right * (ndc.x * th * aspect) + up * (ndc.y * th)).normalize();
            match vox_d(dir, 800.0) {
                Some(d) => near += (d < 1.0) as u32,
                None => {
                    let ground = wg.and_then(|g| crate::fog::ground_under(|x, z| g.height(x, z), eye, eye + f, ndc, 8000.0));
                    sky += ground.is_none() as u32;
                }
            }
        }
    }
    let n = (nx * ny) as f32;
    let (sky, near) = (100.0 * sky as f32 / n, 100.0 * near as f32 / n);
    let cell = (eye / crate::voxel::VOXEL).floor().as_ivec3();
    let (solid, water) = (vw.solid(cell), wtr.get(cell) > 0);
    // the subject point: distance and the first voxel hit on the way to it
    let (sd, hit) = match job.target {
        Some(p) => ((p - eye).length(), vox_d(p - eye, (p - eye).length() + 2.0)),
        None => (0.0, None),
    };
    let mut bad: Vec<String> = Vec::new();
    if solid {
        bad.push("in solid".into());
    }
    if water {
        bad.push("in water".into());
    }
    if sky > 85.0 {
        bad.push(format!("sky {sky:.0}%"));
    }
    if near > 30.0 {
        bad.push(format!("near-clip {near:.0}%"));
    }
    // a named subject hidden behind something well before it
    if !job.subject.is_empty() && job.target.is_some() && hit.is_some_and(|h| h < 0.6 * sd) {
        bad.push(format!("subject occluded at {:.0} m of {sd:.0}", hit.unwrap_or(0.0)));
    }
    if !job.late.is_empty() {
        bad.push(format!("not ready ({})", job.late.join(" ")));
    }
    format!(
        "{{\"name\":\"{}\",\"eye\":[{:.1},{:.1},{:.1}],\"fwd\":[{:.3},{:.3},{:.3}],\"sky\":{sky:.1},\"near\":{near:.1},\"solid\":{solid},\"water\":{water},\"subject\":\"{}\",\"subject_m\":{sd:.1},\"subject_hit_m\":{},\"bad\":\"{}\"}}",
        job.name,
        eye.x,
        eye.y,
        eye.z,
        f.x,
        f.y,
        f.z,
        job.subject.replace('"', "'"),
        hit.map(|h| format!("{h:.1}")).unwrap_or("null".into()),
        bad.join("; ")
    )
}

pub fn args_shot_dir() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|s| s == "--shots").and_then(|i| a.get(i + 1).cloned())
}

#[allow(clippy::too_many_arguments)]
pub fn run_shots(
    plan: Option<ResMut<ShotPlan>>,
    mut cap: ResMut<Capture>,
    mut tool: ResMut<Tool>,
    mut cam: Query<&mut Transform, With<CamRig>>,
    mut exit: MessageWriter<AppExit>,
    mut win: Single<&mut Window, With<PrimaryWindow>>,
    cat: Res<crate::state::Catalogue>,
) {
    let Some(mut plan) = plan else { return };
    // `WP_VIEWS=crypt,cliff` keeps only those views (quick A/B captures; each shot's game time
    // comes from its name, so a subset matches the full run)
    if plan.idx == 0 && plan.frame == 0 && plan.tries == 0 {
        if let Ok(keep) = std::env::var("WP_VIEWS") {
            plan.views.retain(|v| keep.split(',').any(|k| k.trim() == v.name));
        }
    }
    // a minimized window renders 1x1 screenshots: restore it (it stays behind the other
    // windows) and wait until it has its real size again
    if win.physical_width() < 64 || win.physical_height() < 64 {
        win.set_minimized(false);
        return;
    }
    if plan.idx >= plan.views.len() {
        plan.frame += 1;
        if plan.frame > 30 {
            exit.write(AppExit::Success);
        }
        return;
    }
    let view = plan.views[plan.idx].clone();
    tool.show_ui = view.ui;
    // `builder_<row>` views open the builder UI on that catalogue row (e.g. the piece browser)
    if let Some(row) = view.name.strip_prefix("builder_") {
        let want = row.replace('_', " ").to_uppercase();
        if let Some(i) = cat.0.iter().position(|r| r.label == want) {
            tool.row = i;
        }
    }
    tool.map_mode = view.name == "map";
    if !view.ui || tool.map_mode {
        if let Ok(mut t) = cam.single_mut() {
            *t = Transform::from_translation(view.eye).looking_at(view.target, Vec3::Y);
        }
    }
    let path = format!("{}/{}.png", plan.dir, view.name);
    if plan.frame == 0 {
        let _ = std::fs::remove_file(&path);
        cap.begin(&view.name, path, String::new(), (!view.ui).then_some(view.target));
        plan.frame = 1;
        return;
    }
    if cap.busy() {
        plan.frame += 1;
        return;
    }
    // a tiny file means the frame came from a minimized/occluded surface: shoot it again
    let ok = std::fs::metadata(&path).map(|m| m.len() > 4096).unwrap_or(false);
    if !ok && plan.tries < 4 {
        plan.tries += 1;
        warn!("shot {} came out empty, retrying", view.name);
        plan.frame = 0;
        return;
    }
    plan.idx += 1;
    plan.frame = 0;
    plan.tries = 0;
}
