//! Map export for Unreal. F10 writes the area around the player (`EXPORT_RADIUS`) to
//! `exports/<UTC time>/`; `--export <dir>` builds the demo world, writes `<dir>/spawn` and
//! `<dir>/chapter_house`, and exits (window minimized, never focused).
//!
//! Each export holds `map.glb` (glTF 2.0 binary: terrain, building and roof chunks rebuilt
//! CPU-side with the streaming mesher, architecture pieces rebuilt with `arch::build`, water
//! surfaces; one primitive per texture layer and one PBR material per layer, planar UVs baked
//! per triangle by the dominant normal axis at the shader's tile sizes), `textures/Lxx.png`
//! (the layer sources it uses) and `layout.json` (point lights, level-design markers, fog
//! zones, the player spawn and water, each also given in Unreal centimetres).
//! Coordinates pass through: Bevy and glTF are both +Y up, right-handed, metres.

use crate::arch;
use crate::mesher::{self, MeshData};
use crate::state::{CamRig, Ghost, Player, Tool, Vw, WaterEnts, Wtr};
use crate::voxel::{CS, VOXEL};
use bevy::app::AppExit;
use bevy::math::{DVec2, DVec3};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f32::consts::TAU;
use std::hash::{BuildHasherDefault, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Export radius around the player (metres, horizontal).
pub const EXPORT_RADIUS: f32 = 120.0;
/// Meshes are cut into square tiles this wide (m): pivots near the geometry, culled per tile.
const TILE: f32 = 64.0;
/// Pseudo layer of the water material.
const WATER: u8 = 255;
const GROUPS: [&str; 4] = ["Terrain", "Buildings", "Pieces", "Water"];

pub struct ExportPlugin;
impl Plugin for ExportPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hotkey);
        if args_export_dir().is_some() {
            // after camera_follow (place_labels runs after it), before streaming reads the camera
            app.add_systems(Update, run_cli.after(crate::markers::place_labels).before(crate::streaming::stream_chunks));
        }
    }
}

/// `--export <dir>`
pub fn args_export_dir() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|s| s == "--export").and_then(|i| a.get(i + 1).cloned())
}

/// Centre of the demo chapter house (inserted by setup, read by `--export`).
#[derive(Resource, Clone, Copy)]
pub struct DemoSite(pub Vec3);

/// Texel scale per layer: metres per texture repeat (shaders/voxel.wesl `tile_size`).
/// Metallic per layer, as the shader uses it (18 slate sheen, 19 metal).
fn metal_of(layer: u8) -> f32 {
    match layer {
        18 => 0.55,
        19 => 0.8,
        _ => 0.0,
    }
}

pub fn tile_size(layer: u32) -> f32 {
    match layer {
        0 => 2.2,
        1 => 2.6,
        2 => 6.0,
        3 => 1.8,
        4 => 4.0,
        5 => 5.0,
        6 => 4.5,
        7 | 9 => 3.0,
        18 | 19 | 21 | 22 | 23 => 1.0,
        20 => 2.5,
        _ => 2.0,
    }
}

pub struct XLight {
    pub pos: Vec3,
    /// sRGB
    pub color: [f32; 3],
    pub lumens: f32,
    pub range: f32,
    pub source: String,
}

pub struct XFog {
    pub preset: String,
    pub center: Vec3,
    pub size: Vec3,
    pub yaw: f32,
}

/// Everything one export writes (world metres unless noted).
#[derive(Default)]
pub struct ExportScene {
    pub center: Vec3,
    pub radius: f32,
    /// chunk origin + its terrain, building and roof meshes (chunk-local)
    pub chunks: Vec<(Vec3, MeshData, MeshData, MeshData)>,
    /// piece def + mesh (world space)
    pub pieces: Vec<(&'static str, MeshData)>,
    /// water chunk origin + surface mesh (chunk-local)
    pub water: Vec<(Vec3, MeshData)>,
    pub lights: Vec<XLight>,
    pub markers: Vec<(String, Vec3)>,
    pub fogs: Vec<XFog>,
    /// player feet + yaw (radians)
    pub spawn: Option<(Vec3, f32)>,
}

#[derive(Default, Debug)]
pub struct Stats {
    pub chunks: usize,
    pub pieces: usize,
    pub meshes: usize,
    pub prims: usize,
    pub materials: usize,
    pub tris: usize,
    pub verts: usize,
    pub lights: usize,
    pub markers: usize,
    pub fogs: usize,
    pub layers: Vec<u8>,
    pub glb_bytes: u64,
    pub png_bytes: u64,
    /// generated `Lxx_n.png` + `Lxx_orm.png` (normal, occlusion/roughness/metallic)
    pub map_bytes: u64,
    pub secs: f32,
}

// ---------------------------------------------------------------- triggers

/// F10: export around the player into `exports/<UTC time>/` (runs once, on the press).
fn hotkey(keys: Res<ButtonInput<KeyCode>>, panel: Option<Res<crate::panel::PanelState>>, player: Query<&Transform, With<Player>>, st: Res<crate::streaming::Streamer>, mut commands: Commands) {
    if !keys.just_pressed(KeyCode::F10) || panel.is_some_and(|p| p.kb) {
        return;
    }
    let Ok(t) = player.single() else { return };
    let c = t.translation;
    if st.busy {
        warn!("export: streaming is busy, chunks that are not loaded yet are left out");
    }
    let dir = PathBuf::from("exports").join(stamp());
    commands.queue(move |w: &mut World| {
        let msg = match export_site(w, &dir, c, EXPORT_RADIUS) {
            Ok(s) => format!("Exported {} ({:.0} MB, {:.1} s)", dir.display(), s.glb_bytes as f64 / 1e6, s.secs),
            Err(e) => format!("Export failed: {e}"),
        };
        info!("{msg}");
        if let Some(mut t) = w.get_resource_mut::<Tool>() {
            t.msg = msg;
        }
    });
}

struct Cli {
    dir: PathBuf,
    sites: Vec<(String, Vec3)>,
    idx: usize,
    frame: u32,
    calm: u32,
    pieces: usize,
    queued: bool,
    done: Arc<AtomicUsize>,
    t0: Instant,
}

/// `--export <dir>`: per site, hold the camera there until streaming settles, export, exit.
#[allow(clippy::too_many_arguments)]
fn run_cli(
    mut cli: Local<Option<Cli>>,
    site: Option<Res<DemoSite>>,
    player: Query<&Transform, (With<Player>, Without<CamRig>)>,
    mut cam: Query<&mut Transform, (With<CamRig>, Without<Player>)>,
    pieces: Query<(), With<arch::Piece>>,
    st: Res<crate::streaming::Streamer>,
    vw: Res<Vw>,
    mut win: Single<&mut Window, With<PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(c) = cli.as_mut() else {
        let (Some(dir), Ok(t)) = (args_export_dir(), player.single()) else { return };
        let mut sites = vec![("spawn".to_string(), t.translation)];
        if let Some(s) = site {
            sites.push(("chapter_house".to_string(), s.0));
        }
        // nothing is rendered: keep the window minimized and out of the way
        win.set_minimized(true);
        *cli = Some(Cli { dir: PathBuf::from(dir), sites, idx: 0, frame: 0, calm: 0, pieces: 0, queued: false, done: Arc::new(AtomicUsize::new(0)), t0: Instant::now() });
        return;
    };
    if c.idx >= c.sites.len() {
        c.frame += 1;
        if c.frame == 3 {
            info!("export: {} sites done in {:.1} s", c.sites.len(), c.t0.elapsed().as_secs_f32());
            exit.write(AppExit::Success);
        }
        return;
    }
    if c.queued {
        if c.done.load(Ordering::SeqCst) > c.idx {
            (c.idx, c.queued, c.frame, c.calm) = (c.idx + 1, false, 0, 0);
        }
        return;
    }
    let (name, at) = c.sites[c.idx].clone();
    if let Ok(mut t) = cam.single_mut() {
        *t = Transform::from_translation(at + Vec3::new(0.0, 30.0, 30.0)).looking_at(at, Vec3::Y);
    }
    c.frame += 1;
    let n = pieces.iter().count();
    c.calm = if st.busy || !vw.0.dirty.is_empty() || n != c.pieces { 0 } else { c.calm + 1 };
    c.pieces = n;
    let late = c.frame > 9000;
    if (c.frame > 30 && c.calm >= 20) || late {
        if late {
            warn!("export: streaming did not settle at {name}; exporting what is loaded");
        }
        let (dir, done) = (c.dir.join(&name), c.done.clone());
        commands.queue(move |w: &mut World| {
            if let Err(e) = export_site(w, &dir, at, EXPORT_RADIUS) {
                error!("export {name} failed: {e}");
            }
            done.fetch_add(1, Ordering::SeqCst);
        });
        c.queued = true;
    }
}

/// UTC `YYYYMMDD_HHMMSSZ` (no time-zone crate).
fn stamp() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, t) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // civil-from-days (H. Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}_{:02}{:02}{:02}Z", t / 3600, t / 60 % 60, t % 60)
}

// ---------------------------------------------------------------- gather (ECS -> scene)

/// Exports everything within `radius` (horizontal) of `center` into `dir`.
pub fn export_site(world: &mut World, dir: &Path, center: Vec3, radius: f32) -> std::io::Result<Stats> {
    let t0 = Instant::now();
    let scene = gather(world, center, radius);
    let s = write_export(dir, &scene, t0)?;
    info!(
        "export {}: {} chunks, {} pieces -> {} meshes, {} primitives, {} materials, {} tris, {} verts; {} lights, {} markers, {} fog zones; glb {:.1} MB + png {:.1} MB in {:.2} s",
        dir.display(),
        s.chunks,
        s.pieces,
        s.meshes,
        s.prims,
        s.materials,
        s.tris,
        s.verts,
        s.lights,
        s.markers,
        s.fogs,
        s.glb_bytes as f64 / 1e6,
        s.png_bytes as f64 / 1e6,
        s.secs
    );
    Ok(s)
}

fn rect_dist(c: Vec2, lo: Vec2, hi: Vec2) -> f32 {
    (c.clamp(lo, hi) - c).length()
}

fn chunk_in(k: IVec3, c: Vec3, r: f32) -> bool {
    let lo = (k * CS).as_vec3().xz() * VOXEL;
    rect_dist(c.xz(), lo, lo + Vec2::splat(CS as f32 * VOXEL)) <= r
}

fn md_bounds(md: &MeshData) -> (Vec3, Vec3) {
    md.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))))
}

fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if items.is_empty() {
        return Vec::new();
    }
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);
    let per = items.len().div_ceil(n);
    let f = &f;
    std::thread::scope(|sc| {
        let hs: Vec<_> = items.chunks(per).map(|ch| sc.spawn(move || ch.iter().map(f).collect::<Vec<R>>())).collect();
        hs.into_iter().flat_map(|h| h.join().expect("export worker panicked")).collect()
    })
}

fn gather(world: &mut World, c: Vec3, r: f32) -> ExportScene {
    let mut s = ExportScene { center: c, radius: r, ..Default::default() };
    let near = |p: Vec3, extra: f32| p.xz().distance(c.xz()) <= r + extra;
    // ECS first (queries need &mut World), then meshing borrows the voxel world
    let pieces: Vec<arch::Piece> = {
        let mut q = world.query_filtered::<(&arch::Piece, Option<&arch::PieceBounds>), Without<Ghost>>();
        q.iter(world)
            .filter(|(p, b)| match b {
                Some(b) => rect_dist(c.xz(), b.0.xz(), b.1.xz()) <= r,
                None => p.pts.first().is_some_and(|q| near(*q, 0.0)),
            })
            .map(|(p, _)| p.clone())
            .collect()
    };
    {
        // lights.rs props: the PointLight is a child of the LightProp root
        let mut q = world.query::<(Entity, &PointLight, &GlobalTransform, &ChildOf)>();
        for (e, l, gt, up) in q.iter(world) {
            let Some(lp) = world.get::<crate::lights::LightProp>(up.parent()) else { continue };
            let pos = gt.translation();
            if !near(pos, 0.0) {
                continue;
            }
            let lm = world.get::<crate::lights::Flicker>(e).map_or(l.intensity, |f| f.base);
            let k = l.color.to_srgba();
            let name = crate::lights::LIGHT_KINDS.get(lp.kind.id() as usize).map_or("Light", |k| k.0);
            s.lights.push(XLight { pos, color: [k.red, k.green, k.blue], lumens: lm, range: l.range, source: format!("prop:{name}") });
        }
    }
    {
        let mut q = world.query::<(&crate::markers::Marker, &GlobalTransform)>();
        for (m, gt) in q.iter(world) {
            let p = gt.translation();
            if near(p, 0.0) {
                let kind = crate::markers::MARKER_KINDS.get(m.kind as usize).map_or("Marker", |k| k.0);
                s.markers.push((kind.to_string(), p));
            }
        }
    }
    {
        let mut q = world.query::<&crate::fog::FogZone>();
        for z in q.iter(world) {
            if near(z.center, z.size.x.max(z.size.z) * 0.5) {
                s.fogs.push(XFog { preset: fog_name(z.preset), center: z.center, size: z.size, yaw: z.yaw });
            }
        }
    }
    {
        let mut q = world.query::<(&Transform, &Player)>();
        s.spawn = q.iter(world).next().map(|(t, p)| (t.translation, p.body_yaw));
    }
    let wkeys: Vec<IVec3> = world.get_resource::<WaterEnts>().map(|w| w.0.keys().copied().filter(|k| chunk_in(*k, c, r)).collect()).unwrap_or_default();

    let vw = &world.resource::<Vw>().0;
    let keys: Vec<IVec3> = vw.chunks.keys().copied().filter(|k| chunk_in(*k, c, r)).collect();
    s.chunks = par_map(&keys, |&k| {
        let pad = mesher::snapshot(vw, k);
        let (t, b, rf) = mesher::build_pad(&pad, k);
        ((k * CS).as_vec3() * VOXEL, t, b, rf)
    });
    let built = par_map(&pieces, |p| {
        let mut m = arch::build(p);
        if !m.md.idx.is_empty() {
            let (lo, hi) = md_bounds(&m.md);
            mesher::sky::shade_arch(vw, &mut m.md, lo, hi);
        }
        m
    });
    for (p, m) in pieces.iter().zip(built) {
        // same lights / fog gates spawn_now gives the piece
        for at in &m.lights {
            s.lights.push(XLight { pos: *at, color: [1.0, 0.6, 0.3], lumens: 60_000.0, range: 9.0, source: format!("arch:{}", p.def) });
        }
        for (at, col, lm) in &m.tinted {
            s.lights.push(XLight { pos: *at, color: *col, lumens: *lm, range: 8.0, source: format!("arch:{}", p.def) });
        }
        for (fc, size, yaw) in &m.fog {
            s.fogs.push(XFog { preset: fog_name(crate::fog::gate_preset()), center: *fc, size: *size, yaw: *yaw });
        }
        if !m.md.idx.is_empty() {
            s.pieces.push((p.def, m.md));
        }
    }
    if let Some(wtr) = world.get_resource::<Wtr>() {
        for k in wkeys {
            let (pos, nrm, col, idx) = wtr.0.mesh(vw, k);
            if !idx.is_empty() {
                s.water.push(((k * CS).as_vec3() * VOXEL, MeshData { pos, nrm, col, idx, ..Default::default() }));
            }
        }
    }
    s
}

fn fog_name(preset: u8) -> String {
    crate::fog::PRESETS[preset as usize % crate::fog::PRESETS.len()].name.to_string()
}

// ---------------------------------------------------------------- mesh assembly

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
struct MatKey {
    layer: u8,
    glow: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Src {
    /// 8 blend weights in col / uv0 / uv1 (weight 7 = 1 - the rest)
    Terrain,
    /// building, roof, piece: layer in uv0.x, (ao, tone, glow, 1 - moss) in col
    Block,
    Water,
}

#[derive(Clone, Copy)]
enum Proj {
    /// dominant axis + the sign of the normal on it
    Axis(usize, f32),
    /// roof plane frame (right, down-slope)
    Roof(Vec3, Vec3),
}

/// The shader's planar coordinates (voxel.wesl: q.x / q.y / q.z, or the roof frame).
fn q(p: Vec3, pr: Proj) -> Vec2 {
    match pr {
        Proj::Axis(0, s) => Vec2::new(p.z * s, p.y),
        Proj::Axis(1, s) => Vec2::new(p.x * s, p.z),
        Proj::Axis(_, s) => Vec2::new(-p.x * s, p.y),
        Proj::Roof(r, d) => Vec2::new(p.dot(r), p.dot(d)),
    }
}

fn q64(p: DVec3, pr: Proj) -> DVec2 {
    match pr {
        Proj::Axis(0, s) => DVec2::new(p.z * s as f64, p.y),
        Proj::Axis(1, s) => DVec2::new(p.x * s as f64, p.z),
        Proj::Axis(_, s) => DVec2::new(-p.x * s as f64, p.y),
        Proj::Roof(r, d) => DVec2::new(p.dot(r.as_dvec3()), p.dot(d.as_dvec3())),
    }
}

/// Projection for a triangle (normal `n`) and a dedupe id: vertices are shared only between
/// triangles with the same id. Roof tiles / slate (15, 16) use the shader's roof frame
/// (roof_r / roof_d) from the normal quantized to ~1.4 degrees.
fn projection(layer: u8, n: Vec3) -> (u32, Proj) {
    if layer == 15 || layer == 16 {
        let h = Vec2::new(n.x, n.z);
        if h.length() < 0.05 {
            let nq = Vec3::new(0.0, if n.y < 0.0 { -1.0 } else { 1.0 }, 0.0);
            return (6 + u32::from(n.y < 0.0), Proj::Roof(Vec3::X, nq.cross(Vec3::X).normalize()));
        }
        let qa = ((h.y.atan2(h.x) / TAU * 256.0).round() as i32).rem_euclid(256);
        let qy = (n.y.clamp(-1.0, 1.0) * 32.0).round() as i32 + 32;
        let a = qa as f32 / 256.0 * TAU;
        let ny = (qy - 32) as f32 / 32.0;
        let s = (1.0 - ny * ny).max(0.0).sqrt();
        let nq = Vec3::new(a.cos() * s, ny, a.sin() * s);
        let rr = Vec3::new(-a.sin(), 0.0, a.cos());
        return (8 + qa as u32 * 65 + qy as u32, Proj::Roof(rr, nq.cross(rr).normalize_or(Vec3::NEG_Z)));
    }
    let a = n.abs();
    let axis = if a.x >= a.y && a.x >= a.z { 0 } else if a.y >= a.z { 1 } else { 2 };
    let neg = n[axis] < 0.0;
    (axis as u32 * 2 + u32::from(neg), Proj::Axis(axis, if neg { -1.0 } else { 1.0 }))
}

fn terrain_w(md: &MeshData, i: usize) -> [f32; 8] {
    let c = md.col.get(i).copied().unwrap_or([0.0; 4]);
    let a = md.uv0.get(i).copied().unwrap_or([0.0; 2]);
    let b = md.uv1.get(i).copied().unwrap_or([0.0; 2]);
    let w6 = c[0] + c[1] + c[2] + c[3] + a[0] + a[1] + b[0];
    [c[0], c[1], c[2], c[3], a[0], a[1], b[0], (1.0 - w6).max(0.0)]
}

/// COLOR_0: baked shade in rgb (terrain: sky darkening; blocks: ao x tone), alpha = 1 - moss.
fn vcol(md: &MeshData, i: usize, src: Src) -> [u8; 4] {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    match src {
        Src::Terrain => {
            let s = b(1.0 - md.uv1.get(i).map_or(0.0, |u| u[1]));
            [s, s, s, 255]
        }
        Src::Block => {
            let c = md.col.get(i).copied().unwrap_or([1.0, 0.5, 0.0, 1.0]);
            let s = b(c[0] * (0.88 + 0.24 * c[1]));
            [s, s, s, b(c[3])]
        }
        Src::Water => [255; 4],
    }
}

#[derive(Default)]
struct Fx(u64);
impl Fx {
    #[inline]
    fn add(&mut self, i: u64) {
        self.0 = (self.0.rotate_left(5) ^ i).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}
impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.add(b as u64);
        }
    }
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
}
type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

#[derive(Default)]
struct Prim {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[u8; 4]>,
    idx: Vec<u32>,
}

struct Group {
    name: String,
    origin: Vec3,
    prims: BTreeMap<MatKey, Prim>,
}

#[derive(Default)]
struct MeshSet {
    /// (group kind, tile x, tile z)
    groups: BTreeMap<(u8, i32, i32), Group>,
    /// glowing triangles per material: (glow sum, count)
    glow: HashMap<MatKey, (f64, u64)>,
}

impl MeshSet {
    /// Adds a source mesh (positions + `off` = world) to its tile's group, one primitive per
    /// material, with per-triangle planar UVs.
    fn add(&mut self, gk: u8, md: &MeshData, off: Vec3, src: Src) {
        if md.idx.is_empty() || md.pos.is_empty() {
            return;
        }
        let (lo, hi) = md_bounds(md);
        let cen = (lo + hi) * 0.5 + off;
        let (tx, tz) = ((cen.x / TILE).floor() as i32, (cen.z / TILE).floor() as i32);
        let g = self.groups.entry((gk, tx, tz)).or_insert_with(|| Group {
            name: format!("{}_{tx}_{tz}", GROUPS[gk as usize]),
            origin: Vec3::new(tx as f32 * TILE, 0.0, tz as f32 * TILE),
            prims: BTreeMap::new(),
        });
        let ol = off - g.origin;
        let o64 = g.origin.as_dvec3();
        let n = md.pos.len();
        let mut map: FxMap<(u32, u32, MatKey), u32> = FxMap::default();
        for t in md.idx.chunks_exact(3) {
            let v = [t[0] as usize, t[1] as usize, t[2] as usize];
            if v.iter().any(|&i| i >= n) {
                continue;
            }
            let p = v.map(|i| Vec3::from(md.pos[i]) + ol);
            let fnrm = (p[1] - p[0]).cross(p[2] - p[0]);
            if !(fnrm.length_squared() > 1e-14) {
                continue;
            }
            let vn = v.map(|i| md.nrm.get(i).map_or(Vec3::ZERO, |a| Vec3::from(*a)));
            let sum = vn[0] + vn[1] + vn[2];
            let tn = if sum.length_squared() > 1e-10 { sum.normalize() } else { fnrm.normalize() };
            let (key, glow) = match src {
                Src::Terrain => {
                    let mut w = [0f32; 8];
                    for &i in &v {
                        for (k, x) in terrain_w(md, i).into_iter().enumerate() {
                            w[k] += x;
                        }
                    }
                    let best = (0..8).fold(0, |b, k| if w[k] > w[b] { k } else { b });
                    (MatKey { layer: best as u8, glow: false }, 0.0)
                }
                Src::Block => {
                    let layer = (md.uv0.get(v[0]).map_or(9.0, |u| u[0]) + 0.5).clamp(0.0, 254.0) as u8;
                    let gl = v.iter().map(|&i| md.col.get(i).map_or(0.0, |c| c[2])).fold(0.0f32, f32::max);
                    (MatKey { layer, glow: gl > 0.001 }, gl)
                }
                Src::Water => (MatKey { layer: WATER, glow: false }, 0.0),
            };
            let (mode, pr, ts) = if src == Src::Water { (0, Proj::Axis(1, 1.0), 4.0) } else {
                let (m, pr) = projection(key.layer, tn);
                (m, pr, tile_size(key.layer as u32))
            };
            // UVs from tile-local positions plus the fractional part of the tile origin's UV:
            // the same texture placement as world-space UVs, without f32 loss far from 0
            let qo = q64(o64, pr) / ts as f64;
            let uoff = Vec2::new((qo.x - qo.x.floor()) as f32, (qo.y - qo.y.floor()) as f32);
            let prim = g.prims.entry(key).or_default();
            let mut tri = [0u32; 3];
            for c in 0..3 {
                let i = v[c];
                tri[c] = *map.entry((i as u32, mode, key)).or_insert_with(|| {
                    let nn = if vn[c].length_squared() > 1e-12 { vn[c].normalize() } else { tn };
                    prim.pos.push(p[c].to_array());
                    prim.nrm.push(nn.to_array());
                    prim.uv.push((q(p[c], pr) / ts + uoff).to_array());
                    prim.col.push(vcol(md, i, src));
                    (prim.pos.len() - 1) as u32
                });
            }
            prim.idx.extend_from_slice(&tri);
            if key.glow {
                let e = self.glow.entry(key).or_default();
                e.0 += glow as f64;
                e.1 += 1;
            }
        }
    }
}

// ---------------------------------------------------------------- glTF writer

const FLOAT: u32 = 5126;
const UINT: u32 = 5125;
const UBYTE: u32 = 5121;
const ARRAY_BUFFER: u32 = 34962;
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

#[derive(Default)]
struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accs: Vec<Value>,
}

impl Bin {
    /// One tightly packed bufferView + accessor (4-byte aligned).
    fn acc(&mut self, bytes: &[u8], target: u32, ctype: u32, count: usize, ty: &str, extra: Value) -> usize {
        while self.data.len() % 4 != 0 {
            self.data.push(0);
        }
        let off = self.data.len();
        self.data.extend_from_slice(bytes);
        self.views.push(json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len(), "target": target}));
        let mut a = json!({"bufferView": self.views.len() - 1, "byteOffset": 0, "componentType": ctype, "count": count, "type": ty});
        if let (Value::Object(m), Value::Object(e)) = (&mut a, extra) {
            m.extend(e);
        }
        self.accs.push(a);
        self.accs.len() - 1
    }
}

fn le_f32(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn le_u32(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Writes `map.glb`, `textures/Lxx.png` and `layout.json` into `dir`.
pub fn write_export(dir: &Path, s: &ExportScene, t0: Instant) -> std::io::Result<Stats> {
    std::fs::create_dir_all(dir.join("textures"))?;
    let mut ms = MeshSet::default();
    for (o, t, b, rf) in &s.chunks {
        ms.add(0, t, *o, Src::Terrain);
        ms.add(1, b, *o, Src::Block);
        ms.add(1, rf, *o, Src::Block);
    }
    for (_, md) in &s.pieces {
        ms.add(2, md, Vec3::ZERO, Src::Block);
    }
    for (o, md) in &s.water {
        ms.add(3, md, *o, Src::Water);
    }

    // one material per (layer, glow) in use; layer PNGs copied next to the glb
    let keys: BTreeSet<MatKey> = ms.groups.values().flat_map(|g| g.prims.keys().copied()).collect();
    let layers: BTreeSet<u8> = keys.iter().map(|k| k.layer).filter(|&l| l != WATER).collect();
    let (mut images, mut tex_of, mut png_bytes) = (Vec::new(), HashMap::new(), 0u64);
    for &l in &layers {
        let name = format!("L{l:02}.png");
        if let Some(src) = crate::textures::asset_path(&format!("assets/textures/src/{name}")) {
            png_bytes += std::fs::copy(&src, dir.join("textures").join(&name))?;
            tex_of.insert(l, images.len());
            images.push(json!({"uri": format!("textures/{name}"), "mimeType": "image/png", "name": format!("L{l:02}")}));
        }
    }
    // normal + ORM maps per layer, generated like the render arrays (textures::export_maps)
    let lv: Vec<u8> = layers.iter().copied().collect();
    let written = par_map(&lv, |&l| -> std::io::Result<u64> {
        let (n, orm) = crate::textures::export_maps(l as usize, metal_of(l));
        let mut bytes = 0;
        for (suffix, px) in [("n", n), ("orm", orm)] {
            let path = dir.join("textures").join(format!("L{l:02}_{suffix}.png"));
            let side = crate::textures::N as u32;
            image::RgbImage::from_raw(side, side, px).expect("map size").save_with_format(&path, image::ImageFormat::Png).map_err(std::io::Error::other)?;
            bytes += std::fs::metadata(&path)?.len();
        }
        Ok(bytes)
    });
    let (mut nrm_of, mut orm_of, mut map_bytes) = (HashMap::new(), HashMap::new(), 0u64);
    for (&l, r) in lv.iter().zip(written) {
        map_bytes += r?;
        for (suffix, of) in [("n", &mut nrm_of), ("orm", &mut orm_of)] {
            of.insert(l, images.len());
            images.push(json!({"uri": format!("textures/L{l:02}_{suffix}.png"), "mimeType": "image/png", "name": format!("L{l:02}_{suffix}")}));
        }
    }
    let (mut materials, mut mat_of, mut strength_ext) = (Vec::new(), HashMap::new(), false);
    for k in &keys {
        mat_of.insert(*k, materials.len());
        if k.layer == WATER {
            materials.push(json!({"name": "Water", "pbrMetallicRoughness": {"baseColorFactor": [0.06, 0.13, 0.15, 0.6], "metallicFactor": 0.0, "roughnessFactor": 0.05}, "alphaMode": "BLEND", "doubleSided": true}));
            continue;
        }
        let l = k.layer;
        let mut pbr = json!({"metallicFactor": metal_of(l), "roughnessFactor": crate::textures::real_roughness(l as usize)});
        match tex_of.get(&l) {
            Some(&ti) => pbr["baseColorTexture"] = json!({"index": ti}),
            None => pbr["baseColorFactor"] = json!([0.5, 0.5, 0.5, 1.0]),
        }
        // the ORM map holds absolute roughness (G) and metallic (B): factors become 1
        if let Some(&oi) = orm_of.get(&l) {
            pbr["metallicRoughnessTexture"] = json!({"index": oi});
            pbr["metallicFactor"] = json!(1.0);
            pbr["roughnessFactor"] = json!(1.0);
        }
        let name = if k.glow { format!("L{l:02}_glow") } else { format!("L{l:02}") };
        let mut m = json!({"name": name, "pbrMetallicRoughness": pbr});
        if let Some(&ni) = nrm_of.get(&l) {
            m["normalTexture"] = json!({"index": ni, "scale": 1.0});
        }
        if let Some(&oi) = orm_of.get(&l) {
            m["occlusionTexture"] = json!({"index": oi, "strength": 1.0});
        }
        if k.glow {
            // shader: lit colour + glow_col * glow * 0.7, glow_col = (1, 0.5, 0.17)
            let (sum, n) = ms.glow.get(k).copied().unwrap_or((1.0, 1));
            let g = (sum / n.max(1) as f64) as f32;
            if l == 23 {
                // stained glass glows in its own colours (glow_col = albedo * 2.4)
                m["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                if let Some(&ti) = tex_of.get(&l) {
                    m["emissiveTexture"] = json!({"index": ti});
                }
                m["extensions"] = json!({"KHR_materials_emissive_strength": {"emissiveStrength": 2.4 * 0.7 * g}});
                strength_ext = true;
            } else {
                m["emissiveFactor"] = json!([0.7 * g, 0.35 * g, 0.119 * g]);
            }
        }
        materials.push(m);
    }

    // meshes (one per group tile) and their nodes
    let (mut bin, mut meshes, mut nodes) = (Bin::default(), Vec::new(), Vec::new());
    let mut st = Stats { chunks: s.chunks.len(), pieces: s.pieces.len(), lights: s.lights.len(), markers: s.markers.len(), fogs: s.fogs.len(), layers: layers.iter().copied().collect(), png_bytes, map_bytes, ..Default::default() };
    for g in ms.groups.values() {
        let mut ps = Vec::new();
        for (k, p) in &g.prims {
            if p.idx.is_empty() {
                continue;
            }
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for v in &p.pos {
                for a in 0..3 {
                    lo[a] = lo[a].min(v[a]);
                    hi[a] = hi[a].max(v[a]);
                }
            }
            let n = p.pos.len();
            let pa = bin.acc(&le_f32(p.pos.as_flattened()), ARRAY_BUFFER, FLOAT, n, "VEC3", json!({"min": lo, "max": hi}));
            let na = bin.acc(&le_f32(p.nrm.as_flattened()), ARRAY_BUFFER, FLOAT, n, "VEC3", json!({}));
            let ua = bin.acc(&le_f32(p.uv.as_flattened()), ARRAY_BUFFER, FLOAT, n, "VEC2", json!({}));
            let ca = bin.acc(p.col.as_flattened(), ARRAY_BUFFER, UBYTE, n, "VEC4", json!({"normalized": true}));
            let ia = bin.acc(&le_u32(&p.idx), ELEMENT_ARRAY_BUFFER, UINT, p.idx.len(), "SCALAR", json!({}));
            ps.push(json!({"attributes": {"POSITION": pa, "NORMAL": na, "TEXCOORD_0": ua, "COLOR_0": ca}, "indices": ia, "material": mat_of[k], "mode": 4}));
            st.tris += p.idx.len() / 3;
            st.verts += n;
            st.prims += 1;
        }
        if !ps.is_empty() {
            nodes.push(json!({"name": g.name, "mesh": meshes.len(), "translation": [g.origin.x, g.origin.y, g.origin.z]}));
            meshes.push(json!({"name": g.name, "primitives": ps}));
        }
    }
    st.meshes = meshes.len();
    st.materials = materials.len();
    while bin.data.len() % 4 != 0 {
        bin.data.push(0);
    }
    let mut root = json!({
        "asset": {"version": "2.0", "generator": "World Planner map export"},
        "scene": 0,
        "scenes": [{"name": "WorldPlannerMap", "nodes": (0..nodes.len()).collect::<Vec<_>>()}],
    });
    // glTF arrays must not be empty: only the ones in use are written
    for (key, v) in [("nodes", nodes), ("meshes", meshes), ("materials", materials), ("accessors", std::mem::take(&mut bin.accs)), ("bufferViews", std::mem::take(&mut bin.views))] {
        if !v.is_empty() {
            root[key] = Value::Array(v);
        }
    }
    if !bin.data.is_empty() {
        root["buffers"] = json!([{"byteLength": bin.data.len()}]);
    }
    if !images.is_empty() {
        root["textures"] = Value::Array((0..images.len()).map(|i| json!({"source": i, "sampler": 0})).collect());
        root["images"] = Value::Array(images);
        root["samplers"] = json!([{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]);
    }
    if strength_ext {
        root["extensionsUsed"] = json!(["KHR_materials_emissive_strength"]);
    }
    let mut js = serde_json::to_vec(&root)?;
    while js.len() % 4 != 0 {
        js.push(b' ');
    }
    let total = 12 + 8 + js.len() + if bin.data.is_empty() { 0 } else { 8 + bin.data.len() };
    let mut f = std::io::BufWriter::new(std::fs::File::create(dir.join("map.glb"))?);
    for w in [0x4654_6C67u32, 2, total as u32, js.len() as u32, 0x4E4F_534A] {
        f.write_all(&w.to_le_bytes())?;
    }
    f.write_all(&js)?;
    if !bin.data.is_empty() {
        f.write_all(&(bin.data.len() as u32).to_le_bytes())?;
        f.write_all(&0x004E_4942u32.to_le_bytes())?;
        f.write_all(&bin.data)?;
    }
    f.flush()?;
    st.glb_bytes = total as u64;

    // layout.json for the Unreal import script
    let r3 = |x: f32| ((x as f64) * 1000.0).round() / 1000.0;
    let v3 = |p: Vec3| json!([r3(p.x), r3(p.y), r3(p.z)]);
    let ue = |p: Vec3| json!([r3(p.x * 100.0), r3(p.z * 100.0), r3(p.y * 100.0)]);
    let lights: Vec<Value> = s
        .lights
        .iter()
        .map(|l| json!({"source": l.source, "pos": v3(l.pos), "ue": ue(l.pos), "color_srgb": [r3(l.color[0]), r3(l.color[1]), r3(l.color[2])], "lumens": l.lumens, "range_m": l.range, "ue_attenuation_cm": l.range * 100.0}))
        .collect();
    let markers: Vec<Value> = s.markers.iter().map(|(k, p)| json!({"kind": k, "pos": v3(*p), "ue": ue(*p)})).collect();
    let fogs: Vec<Value> = s
        .fogs
        .iter()
        .map(|f| {
            let yd = f.yaw.to_degrees();
            json!({"preset": f.preset, "center": v3(f.center), "size": v3(f.size), "yaw_deg": r3(yd), "ue_center": ue(f.center), "ue_size_cm": [r3(f.size.x * 100.0), r3(f.size.z * 100.0), r3(f.size.y * 100.0)], "ue_yaw_deg": r3(-yd)})
        })
        .collect();
    let spawn = s.spawn.map_or(Value::Null, |(p, yaw)| {
        // Bevy faces -Z rotated by yaw; an Unreal PlayerStart faces +X at yaw 0
        let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        json!({"feet": v3(p), "yaw_deg": r3(yaw.to_degrees()), "ue": ue(p), "ue_yaw_deg": r3(fwd.z.atan2(fwd.x).to_degrees())})
    });
    let mut top = f32::MIN;
    let boxes: Vec<Value> = s
        .water
        .iter()
        .map(|(o, md)| {
            let (lo, hi) = md_bounds(md);
            top = top.max(hi.y + o.y);
            json!({"min": v3(lo + *o), "max": v3(hi + *o)})
        })
        .collect();
    st.secs = t0.elapsed().as_secs_f32();
    let lay = json!({
        "generator": "World Planner map export",
        "frame": "pos/center/size: metres, glTF = Bevy frame (+Y up, right-handed). ue*: Unreal centimetres, X = x, Y = z, Z = y (Interchange glTF axis swap); ue_yaw_deg about Unreal Z",
        "glb": "map.glb",
        "center": v3(s.center),
        "ue_center": ue(s.center),
        "radius_m": s.radius,
        "spawn": spawn,
        "lights": lights,
        "markers": markers,
        "fog_zones": fogs,
        "water": {"surfaces": s.water.len(), "top_m": if s.water.is_empty() { Value::Null } else { json!(r3(top)) }, "boxes": boxes},
        "stats": {"chunks": st.chunks, "pieces": st.pieces, "meshes": st.meshes, "primitives": st.prims, "materials": st.materials, "tris": st.tris, "verts": st.verts, "layers": st.layers, "glb_bytes": st.glb_bytes, "png_bytes": st.png_bytes, "map_bytes": st.map_bytes, "secs": st.secs},
    });
    std::fs::write(dir.join("layout.json"), serde_json::to_vec_pretty(&lay)?)?;
    Ok(st)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::Vox;

    /// A piece of `d` at `at`, with points the way arch's own build test places them.
    fn test_piece(d: &'static arch::Def, at: Vec3) -> arch::Piece {
        use arch::Mode;
        let pts = match d.mode {
            Mode::Line | Mode::Level | Mode::Deck => vec![at, at + Vec3::new(6.0, 1.5, 2.0)],
            Mode::Opening => vec![at, at + Vec3::new(1.5, 2.5, 0.0)],
            Mode::Corner => vec![at, at + Vec3::new(0.0, 4.0, 0.0)],
            Mode::Wall if d.auto_h => vec![at, at + Vec3::new(0.0, 4.0, 0.0)],
            _ => vec![at],
        };
        arch::Piece { id: 1, def: d.name, seed: 7, ruin: 0.3, scale: 1.0, h: 4.0, w: 1.0, yaw: 0.3, nrm: Vec3::Z, dir: Vec3::X, pts, ..Default::default() }
    }

    /// A few voxels + two arch pieces -> map.glb; the file is read back and checked against
    /// the glTF 2.0 essentials (header, chunks, accessor / bufferView ranges, POSITION
    /// min / max, UNSIGNED_INT indices in range).
    #[test]
    fn glb_roundtrip() {
        let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/export_test"));
        let _ = std::fs::remove_dir_all(&dir);
        let mut w = crate::voxel::World::default();
        for x in 8..20 {
            for z in 8..20 {
                for y in 8..12 {
                    w.set(IVec3::new(x, y, z), Vox { mat: 3, den: 255 });
                }
            }
        }
        for y in 12..16 {
            for x in 12..15 {
                w.set(IVec3::new(x, y, 12), Vox { mat: 18, den: 255 });
            }
        }
        let mut s = ExportScene { center: Vec3::new(7.0, 5.0, 7.0), radius: 60.0, ..Default::default() };
        let keys: Vec<IVec3> = w.chunks.keys().copied().collect();
        for k in keys {
            let pad = mesher::snapshot(&w, k);
            let (t, b, r) = mesher::build_pad(&pad, k);
            s.chunks.push(((k * CS).as_vec3() * VOXEL, t, b, r));
        }
        use arch::Mode;
        let single = |d: &&'static arch::Def| !matches!(d.mode, Mode::Ground | Mode::Trim(_) | Mode::Top | Mode::Room | Mode::FloorRoom | Mode::Structure);
        let line = arch::DEFS.iter().find(|d| d.mode == Mode::Line).expect("a line piece");
        let glow = arch::DEFS.iter().filter(single).map(|d| test_piece(d, Vec3::new(9.0, 6.0, 4.0))).find(|p| arch::build(p).md.col.iter().any(|c| c[2] > 0.0)).expect("a glowing piece");
        for p in [test_piece(line, Vec3::new(4.0, 6.0, 4.0)), glow] {
            let m = arch::build(&p);
            for at in &m.lights {
                s.lights.push(XLight { pos: *at, color: [1.0, 0.6, 0.3], lumens: 60_000.0, range: 9.0, source: format!("arch:{}", p.def) });
            }
            s.pieces.push((p.def, m.md));
        }
        s.markers.push(("Checkpoint".into(), Vec3::new(5.0, 6.0, 5.0)));
        s.spawn = Some((Vec3::new(6.0, 6.0, 6.0), 0.5));
        let st = write_export(&dir, &s, Instant::now()).unwrap();
        assert_eq!(st.pieces, 2);

        let f = std::fs::read(dir.join("map.glb")).unwrap();
        let u = |o: usize| u32::from_le_bytes(f[o..o + 4].try_into().unwrap()) as usize;
        assert_eq!(u(0), 0x4654_6C67, "magic");
        assert_eq!(u(4), 2, "version");
        assert_eq!(u(8), f.len(), "total length");
        let jl = u(12);
        assert_eq!(u(16), 0x4E4F_534A, "JSON chunk");
        assert_eq!(jl % 4, 0);
        let j: Value = serde_json::from_slice(&f[20..20 + jl]).unwrap();
        let bo = 20 + jl;
        let bl = u(bo);
        assert_eq!(u(bo + 4), 0x004E_4942, "BIN chunk");
        assert_eq!(bo + 8 + bl, f.len());
        let bin = &f[bo + 8..bo + 8 + bl];
        assert_eq!(j["asset"]["version"], "2.0");
        let blen = j["buffers"][0]["byteLength"].as_u64().unwrap() as usize;
        assert!(blen <= bl && bl - blen < 4);
        let views = j["bufferViews"].as_array().unwrap();
        let accs = j["accessors"].as_array().unwrap();
        for v in views {
            let o = v["byteOffset"].as_u64().unwrap_or(0) as usize;
            assert!(o + v["byteLength"].as_u64().unwrap() as usize <= blen, "bufferView past the buffer");
            assert_eq!(o % 4, 0);
        }
        let csize = |c: u64| match c {
            5121 => 1,
            5123 => 2,
            5125 | 5126 => 4,
            _ => panic!("componentType {c}"),
        };
        let ncomp = |t: &str| match t {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => panic!("type {t}"),
        };
        // (start in BIN, bytes) of an accessor, checked against its bufferView
        let span = |a: &Value| -> (usize, usize) {
            let v = &views[a["bufferView"].as_u64().unwrap() as usize];
            let n = a["count"].as_u64().unwrap() as usize * csize(a["componentType"].as_u64().unwrap()) * ncomp(a["type"].as_str().unwrap());
            let o = a["byteOffset"].as_u64().unwrap_or(0) as usize;
            assert!(o + n <= v["byteLength"].as_u64().unwrap() as usize, "accessor overruns its bufferView");
            (v["byteOffset"].as_u64().unwrap_or(0) as usize + o, n)
        };
        for a in accs {
            span(a);
        }
        let meshes = j["meshes"].as_array().unwrap();
        let named = |p: &str| meshes.iter().any(|m| m["name"].as_str().unwrap().starts_with(p));
        assert!(named("Terrain_") && named("Pieces_") && named("Buildings_"));
        let nmat = j["materials"].as_array().unwrap().len() as u64;
        let mut tris = 0;
        for m in meshes {
            for p in m["primitives"].as_array().unwrap() {
                let at = &p["attributes"];
                let pa = &accs[at["POSITION"].as_u64().unwrap() as usize];
                assert_eq!(pa["componentType"], FLOAT);
                assert_eq!(pa["type"], "VEC3");
                let n = pa["count"].as_u64().unwrap();
                for k in ["NORMAL", "TEXCOORD_0", "COLOR_0"] {
                    assert_eq!(accs[at[k].as_u64().unwrap() as usize]["count"].as_u64().unwrap(), n, "{k} count");
                }
                let (o, len) = span(pa);
                let fl: Vec<f32> = bin[o..o + len].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
                for a in 0..3 {
                    let lo = fl.iter().skip(a).step_by(3).fold(f32::MAX, |m, &x| m.min(x));
                    let hi = fl.iter().skip(a).step_by(3).fold(f32::MIN, |m, &x| m.max(x));
                    // FLOAT accessor: the bounds must be the data's exact f32 extremes
                    assert_eq!(pa["min"][a].as_f64().unwrap() as f32, lo, "POSITION min");
                    assert_eq!(pa["max"][a].as_f64().unwrap() as f32, hi, "POSITION max");
                }
                let ia = &accs[p["indices"].as_u64().unwrap() as usize];
                assert_eq!(ia["componentType"], UINT);
                assert_eq!(ia["type"], "SCALAR");
                let (o, len) = span(ia);
                let idx: Vec<u32> = bin[o..o + len].chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
                assert_eq!(idx.len() % 3, 0);
                assert!(idx.iter().all(|&i| (i as u64) < n), "index out of range");
                assert!(p["material"].as_u64().unwrap() < nmat);
                tris += idx.len() / 3;
            }
        }
        assert_eq!(tris, st.tris);
        // an independent reader: the gltf crate behind Bevy's own loader (validates on load)
        let g = gltf::Gltf::from_slice(&f).expect("the gltf crate rejects the glb");
        let blob = g.blob.as_deref().expect("BIN chunk");
        let mut gtris = 0;
        for m in g.meshes() {
            for p in m.primitives() {
                let r = p.reader(|_| Some(blob));
                let np = r.read_positions().expect("POSITION").count();
                assert_eq!(r.read_normals().expect("NORMAL").count(), np);
                assert_eq!(r.read_tex_coords(0).expect("TEXCOORD_0").into_f32().count(), np);
                assert_eq!(r.read_colors(0).expect("COLOR_0").into_rgba_f32().count(), np);
                gtris += r.read_indices().expect("indices").into_u32().count() / 3;
            }
        }
        assert_eq!(gtris, st.tris);
        assert_eq!(g.materials().count() as u64, nmat);
        assert!(j["materials"].as_array().unwrap().iter().any(|m| m.get("emissiveFactor").is_some()), "glowing piece has no emissive material");
        for im in j["images"].as_array().map_or(&[][..], |a| a.as_slice()) {
            assert!(dir.join(im["uri"].as_str().unwrap()).exists(), "texture not copied");
        }
        // normal + ORM maps: one pair per layer, N x N RGB, referenced by every layer material
        assert!(st.map_bytes > 0);
        let ntex = j["textures"].as_array().unwrap().len() as u64;
        let uri = |ti: &Value| j["images"][j["textures"][ti.as_u64().unwrap() as usize]["source"].as_u64().unwrap() as usize]["uri"].as_str().unwrap().to_string();
        let mut checked = 0;
        for m in j["materials"].as_array().unwrap() {
            if m["name"] == "Water" {
                continue;
            }
            let (ni, oi) = (&m["normalTexture"]["index"], &m["occlusionTexture"]["index"]);
            assert!(ni.as_u64().unwrap() < ntex && oi.as_u64().unwrap() < ntex, "{}", m["name"]);
            assert_eq!(&m["pbrMetallicRoughness"]["metallicRoughnessTexture"]["index"], oi, "ORM is both occlusion and metal/rough");
            assert_eq!(m["pbrMetallicRoughness"]["roughnessFactor"].as_f64(), Some(1.0));
            let (nu, ou) = (uri(ni), uri(oi));
            assert!(nu.ends_with("_n.png") && ou.ends_with("_orm.png"), "{nu} {ou}");
            let n = image::open(dir.join(&nu)).unwrap().to_rgb8();
            let o = image::open(dir.join(&ou)).unwrap().to_rgb8();
            assert_eq!((n.width(), o.width()), (crate::textures::N as u32, crate::textures::N as u32));
            // unit-length tangent-space normals facing out (+z), and flat on average
            let (mut sx, mut sy) = (0.0f64, 0.0f64);
            for p in n.pixels().step_by(97) {
                let v = Vec3::new(p[0] as f32 / 127.5 - 1.0, p[1] as f32 / 127.5 - 1.0, p[2] as f32 / 127.5 - 1.0);
                assert!((v.length() - 1.0).abs() < 0.03 && v.z > 0.0, "{nu}: {v}");
                sx += v.x as f64;
                sy += v.y as f64;
            }
            let cnt = (n.width() * n.height()) as f64 / 97.0;
            assert!((sx / cnt).abs() < 0.1 && (sy / cnt).abs() < 0.1, "{nu}: mean tilt {} {}", sx / cnt, sy / cnt);
            // ORM: occlusion in the shader's 0.35..1 range, roughness > 0
            assert!(o.pixels().step_by(97).all(|p| p[0] >= 85 && p[1] > 0), "{ou}");
            checked += 1;
        }
        assert!(checked > 0);
        let lay: Value = serde_json::from_slice(&std::fs::read(dir.join("layout.json")).unwrap()).unwrap();
        assert_eq!(lay["markers"][0]["kind"], "Checkpoint");
        assert_eq!(lay["markers"][0]["ue"][2].as_f64().unwrap(), 600.0);
        println!("export test: {st:?}");
    }

    /// `WP_GLB="a.glb;b.glb" cargo test --bin worldplanner glb_files -- --ignored`: checks
    /// exported files with the gltf crate (validation, accessors, index ranges).
    #[test]
    #[ignore]
    fn glb_files() {
        for path in std::env::var("WP_GLB").expect("set WP_GLB").split(';') {
            let f = std::fs::read(path).unwrap();
            let g = gltf::Gltf::from_slice(&f).expect("the gltf crate rejects the glb");
            let blob = g.blob.as_deref().expect("BIN chunk");
            let (mut tris, mut prims) = (0, 0);
            for m in g.meshes() {
                for p in m.primitives() {
                    let r = p.reader(|_| Some(blob));
                    let n = r.read_positions().expect("POSITION").count();
                    let idx: Vec<u32> = r.read_indices().expect("indices").into_u32().collect();
                    assert!(idx.iter().all(|&i| (i as usize) < n), "index out of range");
                    tris += idx.len() / 3;
                    prims += 1;
                }
            }
            println!("{path}: gltf crate OK, {} meshes, {prims} primitives, {} materials, {} images, {tris} tris", g.meshes().count(), g.materials().count(), g.images().count());
        }
    }

    #[test]
    fn uv_matches_shader_projection() {
        // +X wall: (z, y); -Y floor: (-x, z); +Z wall: (-x, y), all over the tile size
        let p = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(q(p, projection(3, Vec3::X).1), Vec2::new(3.0, 2.0));
        assert_eq!(q(p, projection(3, Vec3::NEG_Y).1), Vec2::new(-1.0, 3.0));
        assert_eq!(q(p, projection(3, Vec3::Z).1), Vec2::new(-1.0, 2.0));
        assert_eq!(tile_size(2), 6.0);
        assert!(stamp().len() == 16 && stamp().ends_with('Z'));
    }
}
