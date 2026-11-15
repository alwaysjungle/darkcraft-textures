//! Engine Keeper (docs/KEEPER.md): crash reports, render-error reports, memory probes.
//! - A panic hook writes `%LOCALAPPDATA%/WorldPlanner/logs/crash_<utc>.txt` (message, location,
//!   backtrace, version, git sha, GPU adapter, OS); `WP_CRASH_DIR` overrides the folder (tests).
//!   The next launch logs that the report exists (once per report).
//! - wgpu render errors (validation, out of memory, device lost) get the same report. A lost device
//!   is recovered once (Bevy's `Recover` path); anything else keeps Bevy's policy (exit with error).
//! - `mem()`: working set, peak, private commit of this process (engine.status `mem`).
//! - `WP_TEST_PANIC=<frames>` panics on that frame (the crash-report check in tools/keeper_run.sh).
use bevy::prelude::*;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GIT_SHA: &str = env!("WP_GIT_SHA");
/// crash reports kept on disk (oldest pruned at launch)
const KEEP_REPORTS: usize = 40;

static GPU: OnceLock<String> = OnceLock::new();
static WROTE: AtomicBool = AtomicBool::new(false);
static RECOVERIES: AtomicU32 = AtomicU32::new(0);

pub struct KeeperPlugin;

impl Plugin for KeeperPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, report_previous_crash).add_systems(Update, (note_gpu, test_panic));
        app.insert_resource(bevy::render::error_handler::RenderErrorHandler(on_render_error));
    }
}

/// The report folder: WP_CRASH_DIR, else %LOCALAPPDATA%/WorldPlanner/logs, else the temp dir.
pub fn crash_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("WP_CRASH_DIR") {
        return PathBuf::from(d);
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("WorldPlanner").join("logs")
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian (Howard Hinnant's civil_from_days).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `20261106T031502Z` for unix seconds
pub fn utc_stamp(secs: u64) -> String {
    let (y, mo, d) = civil_from_days((secs / 86_400) as i64);
    let s = secs % 86_400;
    format!("{y:04}{mo:02}{d:02}T{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The report body (pure: unit-tested).
pub fn report_text(kind: &str, message: &str, location: &str, backtrace: &str, stamp: &str) -> String {
    let gpu = GPU.get().map(String::as_str).unwrap_or("unknown (no adapter yet)");
    let args: Vec<String> = std::env::args().skip(1).collect();
    format!(
        "World Planner {kind} report\nutc: {stamp}\nversion: {VERSION}\ngit: {GIT_SHA}\nos: {} {} ({})\ngpu: {gpu}\nargs: {}\nthread: {}\nlocation: {location}\nmessage: {message}\n\nbacktrace:\n{backtrace}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::env::var("OS").unwrap_or_default(),
        args.join(" "),
        std::thread::current().name().unwrap_or("?"),
    )
}

/// Writes `<dir>/<kind>_<utc>.txt` (a numeric suffix if the name is taken); the path on success.
pub fn write_report_in(dir: &std::path::Path, kind: &str, text: &str, stamp: &str) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let mut path = dir.join(format!("{kind}_{stamp}.txt"));
    let mut n = 1;
    while path.exists() && n < 100 {
        path = dir.join(format!("{kind}_{stamp}_{n}.txt"));
        n += 1;
    }
    std::fs::write(&path, text).ok()?;
    Some(path)
}

/// Install first thing in main: every panic (any thread) writes one report, then the default hook runs.
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // only the first panic of the process writes (Bevy's other threads cascade)
        if !WROTE.swap(true, Ordering::SeqCst) {
            let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "(non-string panic payload)".into());
            let loc = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())).unwrap_or_else(|| "?".into());
            let bt = std::backtrace::Backtrace::force_capture().to_string();
            let stamp = utc_stamp(now_secs());
            if let Some(p) = write_report_in(&crash_dir(), "crash", &report_text("crash", &msg, &loc, &bt, &stamp), &stamp) {
                eprintln!("CRASH report written: {}", p.display());
            }
        }
        prev(info);
    }));
}

/// The crash/render reports in the folder, oldest first.
pub fn reports(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| (n.starts_with("crash_") || n.starts_with("render_")) && n.ends_with(".txt"))).collect())
        .unwrap_or_default();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_os_string()));
    v
}

/// Startup: a report newer than the last one noted gets one warning; old reports past the cap are pruned.
fn report_previous_crash() {
    let dir = crash_dir();
    let all = reports(&dir);
    for p in all.iter().take(all.len().saturating_sub(KEEP_REPORTS)) {
        let _ = std::fs::remove_file(p);
    }
    let Some(newest) = all.last().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()) else { return };
    let seen_path = dir.join("last_seen.txt");
    let seen = std::fs::read_to_string(&seen_path).unwrap_or_default();
    if seen.trim() < newest.as_str() {
        warn!("KEEPER: the last run crashed; report: {}", dir.join(&newest).display());
        let _ = std::fs::write(&seen_path, &newest);
    }
}

fn note_gpu(info: Option<Res<bevy::render::renderer::RenderAdapterInfo>>, mut done: Local<bool>) {
    if *done {
        return;
    }
    if let Some(i) = info {
        let _ = GPU.set(format!("{} ({:?}, driver {} {})", i.name, i.backend, i.driver, i.driver_info));
        *done = true;
    }
}

fn test_panic(frames: Res<bevy::diagnostic::FrameCount>) {
    static AT: OnceLock<Option<u32>> = OnceLock::new();
    if let Some(at) = *AT.get_or_init(|| std::env::var("WP_TEST_PANIC").ok().and_then(|s| s.trim().parse().ok())) {
        if frames.0 >= at {
            panic!("WP_TEST_PANIC at frame {}", frames.0);
        }
    }
}

/// Render errors: a report first; a lost device is recovered once, the rest exit (Bevy's default).
fn on_render_error(e: &bevy::render::error_handler::RenderError, main: &mut World, _render: &mut World) -> bevy::render::error_handler::RenderErrorPolicy {
    use bevy::render::error_handler::RenderErrorPolicy;
    let ty = format!("{:?}", e.ty);
    let stamp = utc_stamp(now_secs());
    let bt = std::backtrace::Backtrace::force_capture().to_string();
    let path = write_report_in(&crash_dir(), "render", &report_text(&format!("render error ({ty})"), &e.description, "wgpu", &bt, &stamp), &stamp);
    error!("KEEPER: {ty} render error: {}; report: {:?}", e.description, path);
    if ty.contains("DeviceLost") && RECOVERIES.fetch_add(1, Ordering::SeqCst) == 0 {
        warn!("KEEPER: recovering the lost GPU device");
        return RenderErrorPolicy::Recover(bevy::render::settings::RenderCreation::Automatic(Box::default()));
    }
    main.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

/// This process's memory in bytes: working set, peak working set, private commit, peak commit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mem {
    pub ws: u64,
    pub peak_ws: u64,
    pub private: u64,
    pub peak_private: u64,
}

#[cfg(windows)]
pub fn mem() -> Mem {
    #[repr(C)]
    #[derive(Default)]
    struct Pmc {
        cb: u32,
        page_faults: u32,
        peak_ws: usize,
        ws: usize,
        qpp_peak: usize,
        qpp: usize,
        qnpp_peak: usize,
        qnpp: usize,
        pagefile: usize,
        peak_pagefile: usize,
        private: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Pmc, cb: u32) -> i32;
    }
    let mut c = Pmc { cb: std::mem::size_of::<Pmc>() as u32, ..Default::default() };
    // SAFETY: the pseudo handle needs no closing; `c` is a PROCESS_MEMORY_COUNTERS_EX of the size given
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) } != 0;
    if !ok {
        return Mem::default();
    }
    Mem { ws: c.ws as u64, peak_ws: c.peak_ws as u64, private: c.private as u64, peak_private: c.peak_pagefile as u64 }
}

#[cfg(not(windows))]
pub fn mem() -> Mem {
    Mem::default()
}

/// engine.status `mem` + asset/entity counts (leak hunting: compare across a soak)
pub fn status_json(world: &mut World) -> serde_json::Value {
    let m = mem();
    let mb = |b: u64| (b as f64 / 1048576.0 * 10.0).round() / 10.0;
    let meshes = world.get_resource::<Assets<Mesh>>().map(|a| a.len()).unwrap_or(0);
    let images = world.get_resource::<Assets<Image>>().map(|a| a.len()).unwrap_or(0);
    let mats = world.get_resource::<Assets<StandardMaterial>>().map(|a| a.len()).unwrap_or(0);
    let entities = world.query::<Entity>().iter(world).count();
    serde_json::json!({"pid": std::process::id(), "ws_mb": mb(m.ws), "peak_ws_mb": mb(m.peak_ws), "private_mb": mb(m.private),
        "peak_private_mb": mb(m.peak_private), "meshes": meshes, "images": images, "std_mats": mats, "entities": entities})
}

fn short_of<T>() -> &'static str {
    let n = std::any::type_name::<T>();
    n.rsplit("::").next().unwrap_or(n)
}

/// keeper K2 (leak hunts, `engine.census`): live entities by archetype, each named by its sorted
/// component names (Bevy's reflected types by short type path, our markers by name, the rest
/// `c<index>`; the transform/visibility bookkeeping every entity carries is left out of the
/// names), totals per component, and the streaming tables' sizes. `keeper_drive.py soak` diffs a
/// census after the warm-up against one at the end.
pub fn census_json(world: &mut World, top: usize) -> serde_json::Value {
    use bevy::ecs::component::ComponentId;
    use std::collections::HashMap;
    let mut own: HashMap<ComponentId, &'static str> = HashMap::new();
    macro_rules! own {
        ($($t:ty),* $(,)?) => { $( if let Some(id) = world.component_id::<$t>() { own.insert(id, short_of::<$t>()); } )* };
    }
    own!(crate::streaming::GrassOf, crate::streaming::LodTile, crate::far::FarChunk, crate::overlay::ShellOf, crate::arch::Piece, crate::arch::PieceBounds,
        crate::arch::PieceCollider, crate::arch::PieceFloor, crate::arch::ArchGhost, crate::arch::batch::PieceGeo, crate::arch::batch::PieceLight,
        crate::arch::lod::PieceLod, crate::props::Prop, crate::lights::LightProp, crate::lights::Flicker, crate::lights::Flame, crate::fire::Fire,
        crate::fire::FireState, crate::fog::FogZone, crate::markers::Marker, crate::markers::MarkerLabel, crate::sprites::Card, crate::audio::AmbientEmitter,
        crate::audio::Voice, crate::character::Locomotion, crate::state::Player, crate::state::CamRig, crate::state::Pawn, crate::state::Ghost,
        crate::state::UiRoot, crate::sky::SkyDome, crate::sky::Moon, crate::sky::VolumeFollow);
    let reg = world.get_resource::<AppTypeRegistry>().cloned();
    let guard = reg.as_ref().map(|r| r.read());
    let comps = world.components();
    let name = |id: ComponentId| -> String {
        if let Some(n) = own.get(&id) {
            return n.to_string();
        }
        comps
            .get_info(id)
            .and_then(|i| i.type_id())
            .and_then(|t| guard.as_ref().and_then(|g| g.get(t)))
            .map(|r| r.type_info().type_path_table().short_path().to_string())
            .unwrap_or_else(|| format!("c{}", id.index()))
    };
    const COMMON: [&str; 6] = ["Transform", "GlobalTransform", "InheritedVisibility", "ViewVisibility", "TransformTreeChanged", "VisibilityClass"];
    let (mut sigs, mut per): (HashMap<String, u64>, HashMap<String, u64>) = (HashMap::new(), HashMap::new());
    let (mut total, mut kinds) = (0u64, 0u64);
    for a in world.archetypes().iter() {
        let n = a.len() as u64;
        if n == 0 {
            continue;
        }
        total += n;
        kinds += 1;
        let mut names: Vec<String> = a.components().iter().map(|&id| name(id)).collect();
        names.sort();
        for nm in &names {
            *per.entry(nm.clone()).or_default() += n;
        }
        let sig: Vec<&str> = names.iter().map(|s| s.as_str()).filter(|s| !COMMON.contains(s)).collect();
        *sigs.entry(sig.join("+")).or_default() += n;
    }
    let pick = |m: HashMap<String, u64>, k: usize| -> Vec<serde_json::Value> {
        let mut v: Vec<(String, u64)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.into_iter().take(k).map(|(k, n)| serde_json::json!({"k": k, "n": n})).collect()
    };
    let mut maps = serde_json::Map::new();
    if let Some(v) = world.get_resource::<crate::state::Vw>() {
        maps.insert("chunks".into(), v.0.chunks.len().into());
        maps.insert("edited".into(), v.0.edited.len().into());
    }
    if let Some(c) = world.get_resource::<crate::state::ChunkEnts>() {
        maps.insert("chunk_ents".into(), c.0.len().into());
        maps.insert("chunk_ent_slots".into(), c.0.values().map(|s| s.iter().flatten().count()).sum::<usize>().into());
    }
    if let Some(c) = world.get_resource::<crate::state::WaterEnts>() {
        maps.insert("water_ents".into(), c.0.len().into());
    }
    if let Some(w) = world.get_resource::<crate::state::Wtr>() {
        maps.insert("water_chunks".into(), w.0.chunks.len().into());
    }
    if let Some(s) = world.get_resource::<crate::streaming::Streamer>() {
        maps.insert("stream".into(), s.census());
    }
    maps.insert("meshes".into(), world.get_resource::<Assets<Mesh>>().map(|a| a.len()).unwrap_or(0).into());
    maps.insert("bytes".into(), bytes_json(world));
    maps.insert("assets".into(), asset_counts(world));
    serde_json::json!({"entities": total, "archetypes": kinds, "top": pick(sigs, top), "comps": pick(per, 80), "maps": maps})
}

/// keeper K5 (K4-L1): byte totals (MB) of what the engine holds: main-world mesh attributes and
/// indices (RENDER_WORLD-only meshes hold none: `mesh_render_only` counts them), image pixels,
/// audio sources, voxel chunk data and their sky occupancies, the generator's occupancy cache
/// (`gen_occ`, entries in `gen_occ_n`), water levels, the generator's fields, far meshes (k tris).
fn bytes_json(world: &World) -> serde_json::Value {
    use bevy::mesh::Indices;
    let mb = |b: usize| (b as f64 / 1_048_576.0 * 10.0).round() / 10.0;
    let mut by = serde_json::Map::new();
    let mut put = |k: &str, v: serde_json::Value| {
        by.insert(k.into(), v);
    };
    if let Some(ms) = world.get_resource::<Assets<Mesh>>() {
        let (mut attr, mut idx, mut ro) = (0usize, 0usize, 0u64);
        for (_, m) in ms.iter() {
            match m.try_attributes() {
                Ok(it) => attr += it.map(|(_, v)| v.get_bytes().len()).sum::<usize>(),
                Err(_) => ro += 1,
            }
            if let Ok(Some(i)) = m.try_indices_option() {
                idx += match i {
                    Indices::U16(v) => v.len() * 2,
                    Indices::U32(v) => v.len() * 4,
                };
            }
        }
        put("mesh_attr", mb(attr).into());
        put("mesh_idx", mb(idx).into());
        put("mesh_render_only", ro.into());
    }
    if let Some(im) = world.get_resource::<Assets<Image>>() {
        put("images", mb(im.iter().map(|(_, i)| i.data.as_ref().map_or(0, |d| d.len())).sum()).into());
    }
    if let Some(a) = world.get_resource::<Assets<bevy::audio::AudioSource>>() {
        put("audio", mb(a.iter().map(|(_, s)| s.bytes.len()).sum()).into());
    }
    if let Some(v) = world.get_resource::<crate::state::Vw>() {
        let vox: usize = v.0.chunks.values().map(|c| c.v.capacity() * std::mem::size_of::<crate::voxel::Vox>()).sum();
        let occ: usize = v.0.chunks.values().filter_map(|c| c.occ.get()).map(crate::mesher::sky::occ_own_bytes).sum();
        put("voxels", mb(vox).into());
        put("chunk_occ", mb(occ).into());
    }
    let (gn, gb) = crate::mesher::sky::gen_occ_census();
    put("gen_occ", mb(gb).into());
    put("gen_occ_n", gn.into());
    if let Some(w) = world.get_resource::<crate::state::Wtr>() {
        put("water", mb(w.0.chunks.values().map(|v| v.capacity()).sum()).into());
    }
    if let Some(g) = world.get_resource::<crate::streaming::GenRes>() {
        put("gen", mb(g.0.heap_bytes()).into());
    }
    if let Some(f) = world.get_resource::<crate::far::Far>() {
        put("far_meshes", f.meshes().into());
        put("far_ktris", (f.triangles() / 1000).into());
    }
    serde_json::Value::Object(by)
}

/// keeper K5: live assets by type
fn asset_counts(world: &World) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    macro_rules! count {
        ($($k:literal: $t:ty),* $(,)?) => { $( if let Some(a) = world.get_resource::<Assets<$t>>() { m.insert($k.into(), a.len().into()); } )* };
    }
    count!("mesh": Mesh, "image": Image, "std_mat": StandardMaterial, "voxel_mat": crate::vmat::VoxelMaterial, "water_mat": crate::vmat::WaterMaterial,
        "overlay_mat": crate::overlay::OverlayMaterial, "sky_mat": crate::sky::SkyMaterial, "fire_mat": crate::fire::FireMaterial,
        "audio": bevy::audio::AudioSource, "gltf": Gltf, "anim_graph": AnimationGraph, "anim_clip": AnimationClip, "font": Font);
    serde_json::Value::Object(m)
}

/// keeper K5 (K4-B2): `WP_WINWATCH=1` logs window close requests, the closing/closed/destroyed
/// messages, app exits, and every Window removal with its call stack (our frames and
/// bevy_window/winit), so an engine despawn tells itself apart from a user or OS close.
/// Inert unless set: no hook, system or entity.
pub fn window_watch(mut app: App) -> App {
    if std::env::var("WP_WINWATCH").map_or(true, |v| v == "0") {
        return app;
    }
    app.world_mut().register_component_hooks::<Window>().try_on_remove(|world, ctx| {
        let closing = world.get::<bevy::window::ClosingWindow>(ctx.entity).is_some();
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let ours: Vec<&str> = bt
            .lines()
            .map(str::trim)
            .filter(|l| !l.starts_with("at ") && (l.contains("worldplanner") || l.contains("bevy_window") || l.contains("bevy_winit") || l.contains("despawn")))
            .take(16)
            .collect();
        warn!("KEEPER window {} removed ({}): {}", ctx.entity, if closing { "after a close request" } else { "NOT after a close request" }, ours.join(" < "));
    });
    app.add_systems(Last, watch_windows);
    app
}

fn watch_windows(
    mut req: MessageReader<bevy::window::WindowCloseRequested>,
    mut closing: MessageReader<bevy::window::WindowClosing>,
    mut closed: MessageReader<bevy::window::WindowClosed>,
    mut destroyed: MessageReader<bevy::window::WindowDestroyed>,
    mut exit: MessageReader<AppExit>,
    frames: Res<bevy::diagnostic::FrameCount>,
) {
    let f = frames.0;
    req.read().for_each(|m| warn!("KEEPER window close requested (user/OS WM_CLOSE) frame {f}: {m:?}"));
    closing.read().for_each(|m| warn!("KEEPER window closing frame {f}: {m:?}"));
    closed.read().for_each(|m| warn!("KEEPER window closed frame {f}: {m:?}"));
    destroyed.read().for_each(|m| warn!("KEEPER window destroyed frame {f}: {m:?}"));
    exit.read().for_each(|m| warn!("KEEPER app exit frame {f}: {m:?}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_stamps() {
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        // 2026-11-06 03:15:02 UTC
        assert_eq!(utc_stamp(1_793_934_902), "20261106T031502Z");
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn report_written_and_listed() {
        let dir = std::env::temp_dir().join(format!("wp_keeper_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = report_text("crash", "boom", "src/x.rs:1:2", "bt", "20261106T000000Z");
        assert!(t.contains("message: boom") && t.contains("location: src/x.rs:1:2") && t.contains("git: ") && t.contains("gpu: "));
        let a = write_report_in(&dir, "crash", &t, "20261106T000000Z").unwrap();
        let b = write_report_in(&dir, "crash", &t, "20261106T000000Z").unwrap();
        assert_ne!(a, b, "a second report in the same second gets its own name");
        std::fs::write(dir.join("other.txt"), "x").unwrap();
        assert_eq!(reports(&dir).len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mem_reads() {
        let m = mem();
        if cfg!(windows) {
            assert!(m.ws > 0 && m.peak_ws >= m.ws && m.private > 0, "{m:?}");
        }
    }
}
