//! `WP_BENCH=<file.csv>`: one line per frame (frame time, streaming queues, worker and
//! main-thread times, camera) for the optimisation A/B runs (`scripts/bench_mountain.wps`,
//! `tools/bench.py`). A script's `log` lines land in the file as `# mark ...` rows, so the
//! analysis can split the run into its views. Off (and free) when the variable is unset.

use crate::streaming::Streamer;
use crate::state::{CamRig, Vw};
use bevy::prelude::*;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// When main() started: `first_frame` logs the launch-to-first-frame time (tools/gate.sh reads it).
pub static START: OnceLock<Instant> = OnceLock::new();

/// Logs "first frame N.NNs after launch" once, on the update after the first frame went out.
pub fn first_frame(frames: Res<bevy::diagnostic::FrameCount>, mut done: Local<bool>) {
    if !*done && frames.0 >= 1 {
        *done = true;
        if let Some(t) = START.get() {
            info!("first frame {:.2}s after launch", t.elapsed().as_secs_f32());
        }
    }
}

/// chunk generations finished and their worker time (ns)
pub static GEN_N: AtomicU64 = AtomicU64::new(0);
pub static GEN_NS: AtomicU64 = AtomicU64::new(0);
/// chunk meshes finished and their worker time (ns)
pub static MESH_N: AtomicU64 = AtomicU64::new(0);
pub static MESH_NS: AtomicU64 = AtomicU64::new(0);
/// main-thread time (ns) spent in `stream_chunks` and `mesh_chunks`
pub static MAIN_NS: AtomicU64 = AtomicU64::new(0);
/// of that: taking mesher snapshots, and turning finished meshes into entities
pub static SNAP_NS: AtomicU64 = AtomicU64::new(0);
pub static APPLY_NS: AtomicU64 = AtomicU64::new(0);
/// main-thread time in the water simulation (`water_tick`) and water meshing (`remesh_water`)
pub static WATER_NS: AtomicU64 = AtomicU64::new(0);
pub static WMESH_NS: AtomicU64 = AtomicU64::new(0);
/// keeper K3 (`HitchProbe`, only with `WP_HITCH`): where a slow frame's `other` goes. Main-thread
/// marks (ns since START) at the start of First, PreUpdate (before and after asset tracking: mesh
/// drops), RunFixedMainLoop, Update, PostUpdate and Last (K4); the render thread's set times since the
/// last log; the extract (where the main thread also waits for the render thread).
static MAIN_AT: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
static R_AT: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
static R_NS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
/// keeper K5 (K3-H3): `pmesh` split at the end of PrepareAssets and after the GPU mesh collect
static R_SUB: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static R_SUB_NS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn rsub<const I: usize>() {
    R_SUB[I].store(now_ns(), Relaxed);
}
static EXTRACT_NS: AtomicU64 = AtomicU64::new(0);
/// R1: render-thread stage totals (ns) since the last GPU csv row: busy, prepare, graph; and the frames
static RT_NS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static RT_MAX: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// R1: draws and CPU-side instances per phase (PHASES) of the last render frame
static DRAWS: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];
const PHASES: [&str; 5] = ["opaque", "alpha_mask", "prepass", "shadow", "transparent"];
/// R3 (sky.rs EnvCache): frames the env-map filters ran / were skipped since the last GPU csv row
pub static ENV_RUN: AtomicU64 = AtomicU64::new(0);
pub static ENV_SKIP: AtomicU64 = AtomicU64::new(0);
/// R1: the script's last `log` mark (first word): the `seg` column of the GPU csv
static SEG: Mutex<String> = Mutex::new(String::new());
/// unloaded chunk entities despawned since the last log (streaming.rs)
pub static DESPAWN_N: AtomicU64 = AtomicU64::new(0);

static MARKS: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("WP_BENCH").is_ok() || hitch_ms().is_some())
}

/// Runs `f`, adding its time to `acc` when benchmarking.
pub fn timed<T>(acc: &AtomicU64, n: Option<&AtomicU64>, f: impl FnOnce() -> T) -> T {
    if !on() {
        return f();
    }
    let t = Instant::now();
    let out = f();
    acc.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
    if let Some(n) = n {
        n.fetch_add(1, Relaxed);
    }
    out
}

/// Adds the time until it is dropped to `MAIN_NS` (or another total) when benchmarking.
pub struct Span(Option<Instant>, &'static AtomicU64);

impl Span {
    pub fn new() -> Self {
        Self::on(&MAIN_NS)
    }
    pub fn on(acc: &'static AtomicU64) -> Self {
        Span(on().then(Instant::now), acc)
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some(t) = self.0 {
            self.1.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
        }
    }
}

/// R1 render telemetry: `WP_GPU_DIAG=<file.csv>` (`1`: `<WP_BENCH name>_gpu.csv`, else `gpu_diag.csv`)
/// turns on Bevy's render diagnostics (GPU timestamps + pipeline statistics per pass) and writes them every
/// `WP_GPU_EVERY` frames (60) as tidy rows `frame,t,seg,pass,metric,per_frame,mean,max,n,frames`: `t` unix
/// seconds (tools/track.ps1 -Vram samples join on it), `seg` the script's last `log` mark; per pass
/// `elapsed_gpu`/`elapsed_cpu` (ms), `vertex_shader_invocations`, `clipper_invocations` (triangles in),
/// `clipper_primitives_out`, `fragment_shader_invocations`, `compute_shader_invocations`; `per_frame` =
/// window sum / frames (a pass that skipped frames counts 0 there), `mean`/`max` over its `n` measurements.
/// Frame rows: `frame/ms`, `frame/main_ms` (First..Last), `render/busy_ms` (render schedule, extract not
/// included), `render/prepare_ms` (phase sort + Prepare), `render/graph_ms` (the Render set: graph encode +
/// submit), `draws/<phase>` + `instances/<phase>` (a GPU multi-draw batch set counts one draw, its instances
/// are GPU-side and not counted), `frame/visible_meshes`, `env/regen_frames` + `env/skip_frames` (R3, sky.rs)
/// and the mesh allocator / render-mesh gauges (`assets`). `WP_GPU_DIAG_LOG=1` adds Bevy's 5-s log lines.
pub struct GpuDiag;

/// The GPU csv path (`WP_GPU_DIAG`), if any.
pub fn gpu_csv() -> Option<&'static str> {
    static F: OnceLock<Option<String>> = OnceLock::new();
    F.get_or_init(|| {
        let v = std::env::var("WP_GPU_DIAG").ok().filter(|v| !v.is_empty() && v != "0")?;
        Some(if v.ends_with(".csv") { v } else { file().map(|b| format!("{}_gpu.csv", b.trim_end_matches(".csv"))).unwrap_or_else(|| "gpu_diag.csv".into()) })
    })
    .as_deref()
}

pub fn gpu_diag_on() -> bool {
    gpu_csv().is_some()
}

impl Plugin for GpuDiag {
    fn build(&self, app: &mut App) {
        if !gpu_diag_on() {
            return;
        }
        use bevy::render::diagnostic::{MeshAllocatorDiagnosticPlugin, RenderAssetDiagnosticPlugin, RenderDiagnosticsPlugin};
        use bevy::render::{Render, RenderApp, RenderSystems as Rs};
        app.add_plugins((RenderDiagnosticsPlugin, MeshAllocatorDiagnosticPlugin, RenderAssetDiagnosticPlugin::<bevy::render::mesh::RenderMesh>::new(" meshes")));
        if std::env::var("WP_GPU_DIAG_LOG").is_ok() {
            app.add_plugins(bevy::diagnostic::LogDiagnosticsPlugin { wait_duration: std::time::Duration::from_secs(5), ..default() });
        }
        app.add_systems(Last, gpu_csv_log.after(mmark::<6>));
        if let Some(ra) = app.get_sub_app_mut(RenderApp) {
            ra.add_systems(Render, count_draws.after(Rs::PhaseSort).before(Rs::Render));
        }
    }
}

/// Draws and CPU-side instances of one binned phase over every view.
fn binned<B: bevy::render::render_phase::BinnedPhaseItem>(ph: Option<Res<bevy::render::render_phase::ViewBinnedRenderPhases<B>>>) -> (u64, u64) {
    let (mut d, mut i) = (0, 0);
    for p in ph.iter().flat_map(|ph| ph.0.values()) {
        d += (p.multidrawable_meshes.len() + p.non_mesh_items.len()) as u64;
        for b in p.batchable_meshes.values() {
            d += 1;
            i += b.entities().len() as u64;
        }
        for u in p.unbatchable_meshes.values() {
            d += u.entities.len() as u64;
            i += u.entities.len() as u64;
        }
    }
    (d, i)
}

/// Render world (R1): the draw counts per phase, for the GPU csv.
fn count_draws(
    o: Option<Res<bevy::render::render_phase::ViewBinnedRenderPhases<bevy::core_pipeline::core_3d::Opaque3d>>>,
    a: Option<Res<bevy::render::render_phase::ViewBinnedRenderPhases<bevy::core_pipeline::core_3d::AlphaMask3d>>>,
    p: Option<Res<bevy::render::render_phase::ViewBinnedRenderPhases<bevy::core_pipeline::prepass::Opaque3dPrepass>>>,
    s: Option<Res<bevy::render::render_phase::ViewBinnedRenderPhases<bevy::pbr::Shadow>>>,
    t: Option<Res<bevy::render::render_phase::ViewSortedRenderPhases<bevy::core_pipeline::core_3d::Transparent3d>>>,
) {
    let tn = t.iter().flat_map(|t| t.0.values()).map(|p| p.items.len() as u64).sum::<u64>();
    for (k, (d, i)) in [binned(o), binned(a), binned(p), binned(s), (tn, tn)].into_iter().enumerate() {
        DRAWS[2 * k].store(d, Relaxed);
        DRAWS[2 * k + 1].store(i, Relaxed);
    }
}

/// `gpu_csv_log` state: the open file, the window start and its frame sums.
#[derive(Default)]
pub struct GpuCsv {
    out: Option<std::io::BufWriter<std::fs::File>>,
    since: Option<Instant>,
    frames: u32,
    ms: (f64, f64),
    main: (f64, f64),
}

fn every() -> u32 {
    static E: OnceLock<u32> = OnceLock::new();
    *E.get_or_init(|| std::env::var("WP_GPU_EVERY").ok().and_then(|v| v.parse().ok()).filter(|&n| n > 0).unwrap_or(60))
}

/// R1: one block of GPU csv rows every `every()` frames (see `GpuDiag`).
/// PERF-1: an image's GPU bytes from its descriptor (all mips and layers), for the VRAM estimate.
fn image_bytes(i: &Image) -> u64 {
    let d = &i.texture_descriptor;
    let (bw, bh) = d.format.block_dimensions();
    let bs = d.format.block_copy_size(None).unwrap_or(4) as u64;
    let per: u64 = (0..d.mip_level_count).map(|m| ((d.size.width >> m).max(1).div_ceil(bw) as u64) * ((d.size.height >> m).max(1).div_ceil(bh) as u64) * bs).sum();
    per * d.size.depth_or_array_layers as u64
}

#[allow(clippy::too_many_arguments)]
fn gpu_csv_log(
    time: Res<Time<Real>>,
    count: Res<bevy::diagnostic::FrameCount>,
    store: Res<bevy::diagnostic::DiagnosticsStore>,
    vis: Query<&ViewVisibility, With<Mesh3d>>,
    dev: Option<Res<bevy::render::renderer::RenderDevice>>,
    images: Res<Assets<Image>>,
    q: Option<Res<crate::quality::Quality>>,
    mut st: Local<GpuCsv>,
) {
    let Some(path) = gpu_csv() else { return };
    let st = &mut *st;
    let now = Instant::now();
    let since = *st.since.get_or_insert(now);
    let ms = time.delta_secs_f64() * 1000.0;
    let main = MAIN_AT[6].load(Relaxed).saturating_sub(MAIN_AT[0].load(Relaxed)) as f64 / 1e6;
    st.frames += 1;
    st.ms = (st.ms.0 + ms, st.ms.1.max(ms));
    st.main = (st.main.0 + main, st.main.1.max(main));
    if st.frames < every() {
        return;
    }
    let fr = st.frames;
    let f1 = fr as f64;
    let (msum, mmax, asum, amax) = (st.ms.0, st.ms.1, st.main.0, st.main.1);
    let mut out = st.out.take().unwrap_or_else(|| {
        let mut f = std::io::BufWriter::new(std::fs::File::create(path).expect("gpu diag csv"));
        let _ = writeln!(f, "frame,t,seg,pass,metric,per_frame,mean,max,n,frames");
        f
    });
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let seg = SEG.lock().unwrap().clone();
    let head = format!("{},{:.3},{}", count.0, t, if seg.is_empty() { "boot" } else { seg.as_str() });
    let mut row = |pass: &str, metric: &str, pf: f64, mean: f64, max: f64, n: u32| {
        let _ = writeln!(out, "{head},{pass},{metric},{pf:.5},{mean:.5},{max:.5},{n},{fr}");
    };
    for d in store.iter() {
        let p = d.path().as_str();
        let render = p.starts_with("render/");
        if !render && !p.starts_with("mesh_allocator") && !p.starts_with("render_asset") {
            continue;
        }
        let (mut sum, mut max, mut n, mut last) = (0.0f64, 0.0f64, 0u32, 0.0f64);
        for m in d.measurements().filter(|m| m.time > since) {
            sum += m.value;
            max = max.max(m.value);
            n += 1;
            last = m.value;
        }
        if n == 0 {
            continue;
        }
        if render {
            let (pass, metric) = p["render/".len()..].rsplit_once('/').unwrap_or(("", p));
            row(pass, metric, sum / f1, sum / n as f64, max, n);
        } else {
            row("assets", p, last, sum / n as f64, max, n);
        }
    }
    row("frame", "ms", msum / f1, msum / f1, mmax, fr);
    row("frame", "main_ms", asum / f1, asum / f1, amax, fr);
    let take = |a: &AtomicU64| a.swap(0, Relaxed) as f64;
    let rn = take(&RT_NS[3]);
    if rn > 0.0 {
        for (i, m) in ["busy_ms", "prepare_ms", "graph_ms"].into_iter().enumerate() {
            let v = take(&RT_NS[i]) / rn / 1e6;
            row("render", m, v, v, take(&RT_MAX[i]) / 1e6, rn as u32);
        }
    }
    for (k, ph) in PHASES.into_iter().enumerate() {
        let (d, i) = (DRAWS[2 * k].load(Relaxed) as f64, DRAWS[2 * k + 1].load(Relaxed) as f64);
        row("draws", ph, d, d, d, 1);
        row("instances", ph, i, i, i, 1);
    }
    let v = vis.iter().filter(|v| v.get()).count() as f64;
    row("frame", "visible_meshes", v, v, v, 1);
    // PERF-1 counters: VRAM from wgpu's allocator report when the backend gives one, plus an estimate of our
    // images (descriptor bytes, all mips; labelled est: meshes and render targets are not in it)
    if let Some(a) = dev.as_ref().and_then(|d| d.wgpu_device().generate_allocator_report()) {
        let mb = a.total_allocated_bytes as f64 / 1048576.0;
        row("vram", "wgpu_allocated_mb", mb, mb, mb, 1);
    }
    let est = images.iter().map(|(_, i)| image_bytes(i)).sum::<u64>() as f64 / 1048576.0;
    row("vram", "images_est_mb", est, est, est, 1);
    let sc = q.map_or(1.0, |q| q.scale()) as f64;
    row("quality", "scale", sc, sc, sc, 1);
    let (er, es) = (take(&ENV_RUN), take(&ENV_SKIP));
    row("env", "regen_frames", er, er, er, fr);
    row("env", "skip_frames", es, es, es, fr);
    let _ = out.flush();
    *st = GpuCsv { out: Some(out), since: Some(now), ..default() };
}

fn now_ns() -> u64 {
    START.get().map(|s| s.elapsed().as_nanos() as u64).unwrap_or(0)
}

fn mmark<const I: usize>() {
    MAIN_AT[I].store(now_ns(), Relaxed);
}

/// Render thread: a mark after each set; the last one adds the set times up for the next log.
fn rmark<const I: usize>() {
    R_AT[I].store(now_ns(), Relaxed);
    if I == 8 {
        for i in 0..8 {
            R_NS[i].fetch_add(R_AT[i + 1].load(Relaxed).saturating_sub(R_AT[i].load(Relaxed)), Relaxed);
        }
        let (a, b) = (R_SUB[0].load(Relaxed), R_SUB[1].load(Relaxed));
        R_SUB_NS[0].fetch_add(a.saturating_sub(R_AT[3].load(Relaxed)), Relaxed);
        R_SUB_NS[1].fetch_add(b.saturating_sub(a), Relaxed);
        R_SUB_NS[2].fetch_add(R_AT[4].load(Relaxed).saturating_sub(b), Relaxed);
        // R1 GPU csv: render busy (schedule start..after Render), prepare (sort + Prepare), graph (Render set)
        let (a0, a6, a7, a8) = (R_AT[0].load(Relaxed), R_AT[6].load(Relaxed), R_AT[7].load(Relaxed), R_AT[8].load(Relaxed));
        for (i, v) in [a8.saturating_sub(a0), a7.saturating_sub(a6), a8.saturating_sub(a7)].into_iter().enumerate() {
            RT_NS[i].fetch_add(v, Relaxed);
            RT_MAX[i].fetch_max(v, Relaxed);
        }
        RT_NS[3].fetch_add(1, Relaxed);
    }
}

/// keeper K3: `WP_HITCH` splits `other` in its HITCH lines: `main pre/upd/post` (First..Update,
/// Update, PostUpdate), `gap` (the last log to First: extract, the wait for the render thread,
/// winit), `extract`, and the render thread's `assets` (extract commands + prepare assets/meshes),
/// `spec` (views + specialize), `queue`, `prep` (sort + prepare) and `graph` (the render graph).
/// Adds nothing (no systems, resources or entities) when WP_HITCH is unset.
pub struct HitchProbe;

impl Plugin for HitchProbe {
    fn build(&self, app: &mut App) {
        // the marks also feed the R1 GPU csv (thread and stage ms)
        if hitch_ms().is_none() && !gpu_diag_on() {
            return;
        }
        use bevy::app::RunFixedMainLoopSystems as Fx;
        use bevy::asset::AssetTrackingSystems as Track;
        use bevy::render::mesh::{allocator::allocate_and_free_meshes as alloc, RenderMesh};
        use bevy::render::render_asset::prepare_assets;
        use bevy::render::{Render, RenderApp, RenderSystems as Rs};
        app.add_systems(First, mmark::<0>)
            .add_systems(PreUpdate, (mmark::<1>.before(Track), mmark::<2>.after(Track)))
            .add_systems(RunFixedMainLoop, mmark::<3>.in_set(Fx::BeforeFixedMainLoop))
            .add_systems(Update, mmark::<4>)
            .add_systems(PostUpdate, mmark::<5>)
            .add_systems(Last, mmark::<6>.before(log));
        let Some(ra) = app.get_sub_app_mut(RenderApp) else { return };
        if let Some(mut f) = ra.take_extract() {
            ra.set_extract(move |main, render| {
                let t = Instant::now();
                f(main, render);
                EXTRACT_NS.fetch_add(t.elapsed().as_nanos() as u64, Relaxed);
            });
        }
        ra.add_systems(
            Render,
            (
                rmark::<0>.before(Rs::ExtractCommands),
                rmark::<1>.in_set(Rs::PrepareAssets).before(alloc),
                rmark::<2>.in_set(Rs::PrepareAssets).after(alloc).before(prepare_assets::<RenderMesh>),
                rmark::<3>.in_set(Rs::PrepareAssets).after(prepare_assets::<RenderMesh>),
                rmark::<4>.after(Rs::PrepareMeshes).before(Rs::CreateViews),
                rsub::<0>.after(Rs::PrepareAssets).before(Rs::PrepareMeshes),
                rsub::<1>
                    .in_set(Rs::PrepareMeshes)
                    .after(bevy::pbr::collect_meshes_for_gpu_building)
                    .after(bevy::pbr::collect_gpu_culled_meshes)
                    .before(bevy::pbr::set_mesh_motion_vector_flags),
                rmark::<5>.after(Rs::Specialize).before(Rs::PrepareViews),
                rmark::<6>.after(Rs::Queue).before(Rs::PhaseSort),
                rmark::<7>.after(Rs::Prepare).before(Rs::Render),
                rmark::<8>.after(Rs::Render).before(Rs::Cleanup),
            ),
        );
    }
}

/// A script `log` line: a `# mark` row in the bench file.
pub fn mark(s: &str) {
    if on() {
        MARKS.lock().unwrap().push(s.to_string());
    }
    if gpu_diag_on() {
        *SEG.lock().unwrap() = s.split_whitespace().next().unwrap_or("").to_string();
    }
}

pub fn log(
    time: Res<Time<Real>>,
    vw: Res<Vw>,
    st: Res<Streamer>,
    cam: Query<&Transform, With<CamRig>>,
    mut out: Local<Option<std::io::BufWriter<std::fs::File>>>,
    mut frame: Local<u64>,
    mut hitch: Local<Hitch>,
) {
    if !on() {
        return;
    }
    let c = cam.single().map(|t| t.translation).unwrap_or_default();
    let (gq, mq) = st.queues();
    let ms = |a: &AtomicU64| a.load(Relaxed) as f64 / 1e6;
    let take = |a: &AtomicU64| a.swap(0, Relaxed) as f64 / 1e6;
    let (main, snap, apply, water, wmesh) = (take(&MAIN_NS), take(&SNAP_NS), take(&APPLY_NS), take(&WATER_NS), take(&WMESH_NS));
    // keeper K3 probe (`HitchProbe`; zeros when it is off)
    let (extract, rn) = (take(&EXTRACT_NS), R_NS.each_ref().map(|a| take(a)));
    let rs = R_SUB_NS.each_ref().map(|a| take(a));
    let desp = DESPAWN_N.swap(0, Relaxed);
    if let Some(p) = file() {
        let f = out.get_or_insert_with(|| {
            let mut f = std::io::BufWriter::new(std::fs::File::create(p).expect("bench file"));
            let _ = writeln!(f, "frame,ms,chunks,dirty,meshed,gen_q,mesh_q,gen_n,gen_ms,mesh_n,mesh_ms,main_ms,x,y,z,snap_ms,apply_ms,water_ms,wmesh_ms");
            f
        });
        for m in MARKS.lock().unwrap().drain(..) {
            let _ = writeln!(f, "# mark {} {}", *frame, m);
        }
        let _ = writeln!(
            f,
            "{},{:.3},{},{},{},{},{},{},{:.3},{},{:.3},{:.3},{:.1},{:.1},{:.1},{:.3},{:.3},{:.3},{:.3}",
            *frame,
            time.delta_secs_f64() * 1000.0,
            vw.0.chunks.len(),
            vw.0.dirty.len(),
            st.meshed.len(),
            gq,
            mq,
            GEN_N.load(Relaxed),
            ms(&GEN_NS),
            MESH_N.load(Relaxed),
            ms(&MESH_NS),
            main,
            c.x,
            c.y,
            c.z,
            snap,
            apply,
            water,
            wmesh
        );
        if *frame % 120 == 0 {
            let _ = f.flush();
        }
    } else {
        MARKS.lock().unwrap().clear();
    }
    if let Some(thr) = hitch_ms() {
        let now = Instant::now();
        let dt = hitch.last.map(|t| (now - t).as_secs_f64() * 1000.0).unwrap_or(0.0);
        hitch.last = Some(now);
        let at = |i: usize| MAIN_AT[i].load(Relaxed) as f64 / 1e6;
        let gap = (at(0) - hitch.end).max(0.0);
        hitch.end = now_ns() as f64 / 1e6;
        // the first 60 frames are the boot (pipelines, first meshes)
        if *frame > 60 && dt > thr {
            hitch.n += 1;
            hitch.since += 1;
            hitch.worst = hitch.worst.max(dt);
            if hitch.n <= 200 {
                info!(
                    "HITCH frame {} {:.1} ms (real): streaming {:.1} (apply {:.1}) snap {:.1} water {:.1} wmesh {:.1} other {:.1} desp {} | chunks {} dirty {} gen_q {} mesh_q {} at {:.0},{:.0},{:.0} | main pre {:.1} (first {:.1} track {:.1} preu {:.1} fixed {:.1}) upd {:.1} post {:.1} gap {:.1} extract {:.1} | render assets {:.1} (ecmd {:.1} alloc {:.1} rmesh {:.1} pmesh {:.1} (passets {:.1} collect {:.1} pmrest {:.1})) spec {:.1} queue {:.1} prep {:.1} graph {:.1}",
                    *frame,
                    dt,
                    main,
                    apply,
                    snap,
                    water,
                    wmesh,
                    (dt - main - snap - water - wmesh).max(0.0),
                    desp,
                    vw.0.chunks.len(),
                    vw.0.dirty.len(),
                    gq,
                    mq,
                    c.x,
                    c.y,
                    c.z,
                    at(4) - at(0),
                    at(1) - at(0),
                    at(2) - at(1),
                    at(3) - at(2),
                    at(4) - at(3),
                    at(5) - at(4),
                    at(6) - at(5),
                    gap,
                    extract,
                    rn[0] + rn[1] + rn[2] + rn[3],
                    rn[0],
                    rn[1],
                    rn[2],
                    rn[3],
                    rs[0],
                    rs[1],
                    rs[2],
                    rn[4],
                    rn[5],
                    rn[6],
                    rn[7]
                );
            }
        }
        if *frame % 600 == 0 && hitch.since > 0 {
            info!("HITCH summary: {} of the last 600 frames over {:.1} ms, worst {:.1} ms, {} in all", hitch.since, thr, hitch.worst, hitch.n);
            hitch.since = 0;
        }
    }
    *frame += 1;
}

/// `WP_HITCH` state: the last frame's start and the hitch counts.
#[derive(Default)]
pub struct Hitch {
    last: Option<Instant>,
    n: u64,
    since: u64,
    worst: f64,
    /// when the last log ran (ms since START): the next frame's `gap` starts there
    end: f64,
}

/// The `WP_BENCH` csv path, if any.
fn file() -> Option<&'static str> {
    static F: OnceLock<Option<String>> = OnceLock::new();
    F.get_or_init(|| std::env::var("WP_BENCH").ok()).as_deref()
}

/// keeper K2: `WP_HITCH=1` (or a threshold in ms; default 33.3, `0` off) logs every frame slower
/// than that as a `HITCH` line: the real (wall-clock) frame time, so serve runs on the capture
/// clock get it too, with the main-thread timers and the streaming queues; `other` is the time
/// they don't cover (render, egui, the rest of the schedule). A `HITCH summary` every 600 frames
/// that had any. Needs no csv (`WP_BENCH`), and turns the timers on.
pub fn hitch_ms() -> Option<f64> {
    static H: OnceLock<Option<f64>> = OnceLock::new();
    *H.get_or_init(|| {
        let v = std::env::var("WP_HITCH").ok()?;
        let v = v.trim();
        if v == "0" || v.is_empty() {
            return None;
        }
        Some(v.parse::<f64>().ok().filter(|m| *m > 1.0).unwrap_or(33.3))
    })
}

/// Bit-exact guard for the optimisation pass: hashes of generated chunks (voxels and water),
/// their meshes and grass, and far tiles, on the starting land and the great mountain. Speed-ups
/// must keep every number; a change here is a change the player can see, so only update them
/// on purpose (run with `--nocapture` to print the new ones).
#[cfg(test)]
mod golden {
    use crate::mesher;
    use crate::voxel::{World, CS, VOXEL};
    use crate::worldgen::Gen;
    use bevy::math::{IVec3, Vec3};
    use std::sync::Arc;

    struct Fnv(u64);
    impl Fnv {
        fn eat(&mut self, b: &[u8]) {
            for x in b {
                self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100000001b3);
            }
        }
        fn f32s<const N: usize>(&mut self, v: &[[f32; N]]) {
            for a in v {
                for x in a {
                    self.eat(&x.to_bits().to_le_bytes());
                }
            }
        }
    }

    fn mesh_bytes(h: &mut Fnv, m: &bevy::mesh::Mesh) {
        for (_, v) in m.attributes() {
            h.eat(v.get_bytes());
        }
        if let Some(bevy::mesh::Indices::U32(i)) = m.indices() {
            for x in i {
                h.eat(&x.to_le_bytes());
            }
        }
    }

    /// (voxels + water hash, mesh + grass hash, far tile hash) for the chunks round `spots`.
    fn hashes(g: Gen, spots: &[(f32, f32, Option<f32>)]) -> (u64, u64, u64) {
        let g = Arc::new(g);
        let cm = CS as f32 * VOXEL;
        let (mut hv, mut hm, mut ht) = (Fnv(0xcbf29ce484222325), Fnv(0xcbf29ce484222325), Fnv(0xcbf29ce484222325));
        for &(x, z, y) in spots {
            let y = y.unwrap_or_else(|| g.height(x, z));
            let key = (Vec3::new(x, y, z) / cm).floor().as_ivec3();
            let mut w = World { base: Some(g.clone()), ..Default::default() };
            for dz in -1..=1 {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let k = key + IVec3::new(dx, dy, dz);
                        let (ch, water) = g.gen_chunk(k);
                        hv.eat(&[ch.is_some() as u8, water.is_some() as u8]);
                        if let Some(ch) = &ch {
                            for v in ch.v.iter() {
                                hv.eat(&[v.mat, v.den]);
                            }
                        }
                        if let Some(wv) = &water {
                            hv.eat(wv);
                        }
                        match ch {
                            Some(ch) => {
                                w.chunks.insert(k, ch);
                            }
                            None => {
                                w.empty.insert(k);
                            }
                        }
                    }
                }
            }
            if w.chunks.contains_key(&key) {
                let (t, b, r) = mesher::build_pad(&mesher::snapshot(&w, key), key);
                for md in [&t, &b, &r] {
                    hm.f32s(&md.pos);
                    hm.f32s(&md.nrm);
                    hm.f32s(&md.col);
                    hm.f32s(&md.uv0);
                    hm.f32s(&md.uv1);
                    for i in &md.idx {
                        hm.eat(&i.to_le_bytes());
                    }
                }
                if let Some(gm) = crate::grass::build(&t, (key * CS).as_vec3() * VOXEL, 1337) {
                    mesh_bytes(&mut hm, &gm);
                }
            }
            let (tx, tz) = ((x / crate::streaming::TILE) as i32, (z / crate::streaming::TILE) as i32);
            mesh_bytes(&mut ht, &crate::streaming::tile_mesh(&g, tx, tz));
            if let Some(l) = crate::streaming::tile_lake(&g, tx, tz) {
                mesh_bytes(&mut ht, &l);
            }
        }
        (hv.0, hm.0, ht.0)
    }

    #[test]
    fn golden_chunks() {
        let start = Gen::new(512.0, 256.0, 11);
        let s = hashes(start, &[(100.0, 100.0, None), (256.0, 300.0, None), (400.0, 60.0, None), (30.0, 470.0, None)]);
        let g = Gen::new_land(4096.0, 1400.0, 7, &crate::biomes::MOUNTAIN);
        // the foot, flanks on every side, a high cliff, the summit, the coast, three caverns
        let mut spots = vec![(2048.0, 3347.0, None), (1500.0, 2600.0, None), (2700.0, 1500.0, None), (1300.0, 1700.0, None), (2400.0, 2900.0, None), (2048.0, 1500.0, None), (2048.0, 2048.0, None), (1200.0, 3600.0, None), (3000.0, 2048.0, None)];
        for i in [0, 1, 6] {
            let c = g.caverns[i].c;
            spots.push((c.x, c.z, Some(c.y)));
        }
        let m = hashes(g, &spots);
        println!("golden start {:#x} {:#x} {:#x} | mountain {:#x} {:#x} {:#x}", s.0, s.1, s.2, m.0, m.1, m.2);
        let want: Option<[u64; 6]> = Some([0x68f4378d7e0f1fda, 0x634aa94df20bae04, 0xcf2d76731d2da4d5, 0x920daa2845459418, 0x3fe343a0598bb623, 0xdf5d95a2f9ce288]);
        if let Some(w) = want {
            assert_eq!([s.0, s.1, s.2, m.0, m.1, m.2], w, "generated output changed");
        }
    }
}
