//! Static batching and distance culling for architecture pieces.
//!
//! Every `Piece` used to be its own mesh entity (about 700 in the shots demo, thousands on a
//! real map). A piece now keeps its world-space render geometry (`PieceGeo`) and gives up its
//! own mesh once its 32 m x/z cell (`CELL`, by bounds centre) is batched: one mesh for the
//! cell's big pieces and one for its small ones (candles, chains, grates: bounds under about a
//! metre, or thin), which hides beyond `SMALL_FAR`. Pieces keep their data, bounds, colliders,
//! floors, lights and fog; only the render mesh moves.
//!
//! - A freshly spawned piece renders with its own mesh until its cell has been quiet for
//!   `Batcher::settle`, so placement stays instant and a drag rebuilds the cell once.
//! - A cell that lost a batched piece (delete, edit, undo/redo, area decay, sky refresh)
//!   rebuilds the same frame, so stale geometry never shows.
//! - Settled cells rebuild within `Batcher::budget_ms` per frame (at least one).
//! - Piece lights (fire and tinted glass) fade out between `LIGHT_FULL` and `LIGHT_OFF` from
//!   the camera and switch off beyond it.
//!
//! `WP_BATCH=0` turns batching off and `WP_ARCHCULL=0` the distance culling (A/B captures);
//! `--thumbs` runs with both off. During `--shots`, `view_perf` logs one `viewperf` line per
//! view (frame time over frames 10-49, entities, visible meshes and triangles, lights).
use super::{ArchAssets, Piece, PieceBounds};
use crate::mesher::MeshData;
use crate::vmat::VoxelMaterial;
use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, VisibilityClass, VisibilityRange, VisibilitySystems};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

/// Batch cell size (m, x/z).
pub const CELL: f32 = 32.0;
/// Small pieces hide beyond this distance from the camera to their cell's small batch box.
pub const SMALL_FAR: f32 = 75.0;
/// Piece lights are at full strength inside this distance...
pub const LIGHT_FULL: f32 = 40.0;
/// ...fade to nothing at this one, and are switched off beyond it.
pub const LIGHT_OFF: f32 = 55.0;

/// World-space render geometry of a piece (sky shading applied), kept for its cell's batch.
#[derive(Component)]
pub struct PieceGeo(pub MeshData);

/// One cell's batch mesh (big or small pieces).
#[derive(Component)]
#[allow(dead_code)]
pub struct ArchBatch {
    pub cell: IVec2,
    pub small: bool,
    pub tris: usize,
    pub lo: Vec3,
    pub hi: Vec3,
}

/// A piece's PointLight: its full intensity and world position.
#[derive(Component)]
pub struct PieceLight {
    pub base: f32,
    pub at: Vec3,
}

struct Member {
    cell: IVec2,
    small: bool,
    batched: bool,
}

#[derive(Default)]
struct Cell {
    ents: HashSet<Entity>,
    batch: [Option<Entity>; 2],
    /// last addition (seconds), while additions wait to be batched
    since: Option<f64>,
    /// lost a batched piece: rebuild this frame
    urgent: bool,
}

#[derive(Resource)]
pub struct Batcher {
    pub on: bool,
    pub cull: bool,
    /// `WP_HIDE=arch`: batches stay hidden
    pub hide: bool,
    pub settle: f64,
    pub budget_ms: f32,
    members: HashMap<Entity, Member>,
    cells: HashMap<IVec2, Cell>,
    pub rebuilds: u32,
    pub total_ms: f32,
    pub max_ms: f32,
}

impl Default for Batcher {
    fn default() -> Self {
        Batcher { on: true, cull: true, hide: false, settle: 0.3, budget_ms: 4.0, members: default(), cells: default(), rebuilds: 0, total_ms: 0.0, max_ms: 0.0 }
    }
}

impl Batcher {
    pub fn from_env() -> Self {
        let thumbs = std::env::args().any(|a| a == "--thumbs");
        let env_on = |k: &str| std::env::var(k).map(|v| v.trim() != "0").unwrap_or(true);
        let hide = std::env::var("WP_HIDE").map(|h| h.split(',').any(|t| t.trim() == "arch")).unwrap_or(false);
        // batching measured mixed (dense close views faster, open far views slower: whole cells
        // land in every shadow cascade), so it is opt-in (`WP_BATCH=1`); distance culling of
        // small pieces and piece lights is the reliable win and stays on (`WP_ARCHCULL=0` off)
        let env_set = |k: &str| std::env::var(k).map(|v| v.trim() != "0" && !v.trim().is_empty()).unwrap_or(false);
        Batcher { on: !thumbs && env_set("WP_BATCH"), cull: !thumbs && env_on("WP_ARCHCULL"), hide, ..default() }
    }
}

pub struct BatchPlugin;

impl Plugin for BatchPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Batcher::from_env())
            .insert_resource(super::lod::Lod::from_env())
            .add_systems(PostUpdate, (rebuild, tag_lights, cull).chain().before(VisibilitySystems::VisibilityPropagate))
            .add_systems(Update, (view_perf, stress, piece_ranges));
        // WP_NOVSYNC=1 (with main.rs's present mode): the capture window is unfocused, which
        // Bevy's default winit settings cap at 60 Hz; perf captures run uncapped
        if std::env::var("WP_NOVSYNC").is_ok() {
            app.insert_resource(bevy::winit::WinitSettings { focused_mode: bevy::winit::UpdateMode::Continuous, unfocused_mode: bevy::winit::UpdateMode::Continuous });
        }
    }
}

/// `WP_ARCH_STRESS=k` (perf tests): on the 20th frame, k more copies of every piece in a
/// ring 260 m out, so the demo has the piece count of a real map.
fn stress(mut frame: Local<u32>, pieces: Query<&Piece>, mut commands: Commands) {
    *frame += 1;
    if *frame != 20 {
        return;
    }
    let Some(k) = std::env::var("WP_ARCH_STRESS").ok().and_then(|v| v.parse::<u32>().ok()) else { return };
    let all: Vec<Piece> = pieces.iter().cloned().collect();
    for i in 0..k {
        let a = i as f32 / k.max(1) as f32 * std::f32::consts::TAU;
        let off = Vec3::new(a.cos(), 0.0, a.sin()) * 260.0;
        for p in &all {
            let mut q = p.clone();
            q.id = super::new_id();
            q.pts.iter_mut().for_each(|t| *t += off);
            super::spawn_cmd(&mut commands, q);
        }
    }
    info!("viewperf stress: {} more pieces", all.len() as u32 * k);
}

pub fn cell_of(lo: Vec3, hi: Vec3) -> IVec2 {
    let c = (lo + hi) * 0.5;
    IVec2::new((c.x / CELL).floor() as i32, (c.z / CELL).floor() as i32)
}

/// Small enough to vanish at a distance: under about a metre, or thin (chains, ropes).
pub fn is_small(lo: Vec3, hi: Vec3) -> bool {
    let e = hi - lo;
    let mut s = [e.x, e.y, e.z];
    s.sort_by(f32::total_cmp);
    s[2] < 1.0 || (s[1] < 0.3 && s[2] < 3.5)
}

/// Size-based draw distance of a piece's own mesh (largest bounds extent): under 0.5 m it
/// hides beyond 40 m, under 1.5 m beyond 75 m, bigger pieces always draw. Measured from the
/// camera to the centre of the mesh AABB. Abrupt: Bevy's dither measures from the mesh origin,
/// and a piece's mesh is world-space at the origin (crossfades: lod.rs recentres its meshes).
pub fn draw_range(lo: Vec3, hi: Vec3) -> Option<VisibilityRange> {
    let e = (hi - lo).max_element();
    let far = if e < 0.5 {
        40.0
    } else if e < 1.5 {
        75.0
    } else {
        return None;
    };
    Some(VisibilityRange { start_margin: 0.0..0.0, end_margin: far..far, use_aabb: true })
}

/// Gives each new piece its size-based draw distance (with culling on; `WP_PIECECULL=0`
/// leaves it out for A/B captures). Batched pieces have no mesh of their own, so it only
/// acts on unbatched ones.
pub fn piece_ranges(b: Res<Batcher>, mut enabled: Local<Option<bool>>, q: Query<(Entity, &PieceBounds), (Added<PieceBounds>, Without<VisibilityRange>)>, mut commands: Commands) {
    let on = *enabled.get_or_insert_with(|| b.cull && std::env::var("WP_PIECECULL").map(|v| v != "0").unwrap_or(true));
    if !on {
        return;
    }
    for (e, pb) in &q {
        if let Some(r) = draw_range(pb.0, pb.1) {
            commands.entity(e).try_insert(r);
        }
    }
}

/// Copy of a piece's geometry for `PieceGeo` (its own mesh takes the original).
pub fn copy(md: &MeshData) -> MeshData {
    MeshData { pos: md.pos.clone(), nrm: md.nrm.clone(), col: md.col.clone(), uv0: md.uv0.clone(), uv1: md.uv1.clone(), idx: md.idx.clone() }
}

/// Concatenates pieces into one mesh (indices offset per part).
pub fn merge(parts: &[&MeshData]) -> MeshData {
    let nv: usize = parts.iter().map(|g| g.pos.len()).sum();
    let ni: usize = parts.iter().map(|g| g.idx.len()).sum();
    let mut m = MeshData { pos: Vec::with_capacity(nv), nrm: Vec::with_capacity(nv), col: Vec::with_capacity(nv), uv0: Vec::with_capacity(nv), uv1: Vec::with_capacity(nv), idx: Vec::with_capacity(ni) };
    for g in parts {
        let base = m.pos.len() as u32;
        m.pos.extend_from_slice(&g.pos);
        m.nrm.extend_from_slice(&g.nrm);
        m.col.extend_from_slice(&g.col);
        m.uv0.extend_from_slice(&g.uv0);
        m.uv1.extend_from_slice(&g.uv1);
        m.idx.extend(g.idx.iter().map(|i| i + base));
    }
    m
}

/// GPU-only mesh: the batch's CPU copy lives in the pieces' `PieceGeo`.
fn batch_mesh(md: MeshData) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, md.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, md.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, md.col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, md.uv0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, md.uv1)
        .with_inserted_indices(Indices::U32(md.idx))
}

/// Tracks spawned and despawned pieces and rebuilds cell batches.
pub fn rebuild(
    mut b: ResMut<Batcher>,
    time: Res<Time<Real>>,
    added: Query<(Entity, &PieceBounds), Added<PieceGeo>>,
    mut removed: RemovedComponents<Piece>,
    geos: Query<(&PieceGeo, &PieceBounds)>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Option<Res<ArchAssets>>,
    mut commands: Commands,
) {
    if !b.on {
        return;
    }
    let now = time.elapsed_secs_f64();
    let b = &mut *b;
    for (e, bd) in &added {
        let cell = cell_of(bd.0, bd.1);
        b.members.insert(e, Member { cell, small: is_small(bd.0, bd.1), batched: false });
        let c = b.cells.entry(cell).or_default();
        c.ents.insert(e);
        c.since = Some(now);
    }
    for e in removed.read() {
        let Some(m) = b.members.remove(&e) else { continue };
        if let Some(c) = b.cells.get_mut(&m.cell) {
            c.ents.remove(&e);
            // an unbatched piece took its own mesh with it
            c.urgent |= m.batched;
        }
    }
    let Some(assets) = assets else { return };
    let settle = b.settle;
    let mut todo: Vec<IVec2> = b.cells.iter().filter(|(_, c)| c.urgent).map(|(k, _)| *k).collect();
    todo.sort_by_key(|k| (k.x, k.y));
    let urgent = todo.len();
    let mut ready: Vec<(f64, IVec2)> = b.cells.iter().filter_map(|(k, c)| c.since.filter(|t| !c.urgent && now - t >= settle).map(|t| (t, *k))).collect();
    ready.sort_by(|a, z| a.0.total_cmp(&z.0).then((a.1.x, a.1.y).cmp(&(z.1.x, z.1.y))));
    todo.extend(ready.into_iter().map(|(_, k)| k));
    let t0 = std::time::Instant::now();
    for (i, key) in todo.into_iter().enumerate() {
        if i >= urgent && i > 0 && t0.elapsed().as_secs_f32() * 1000.0 > b.budget_ms {
            break;
        }
        let t = std::time::Instant::now();
        rebuild_cell(b, key, &geos, &mut meshes, &assets.mat, &mut commands);
        let ms = t.elapsed().as_secs_f32() * 1000.0;
        b.rebuilds += 1;
        b.total_ms += ms;
        b.max_ms = b.max_ms.max(ms);
    }
}

fn rebuild_cell(b: &mut Batcher, key: IVec2, geos: &Query<(&PieceGeo, &PieceBounds)>, meshes: &mut Assets<Mesh>, mat: &Handle<VoxelMaterial>, commands: &mut Commands) {
    let Batcher { cells, members, hide, .. } = b;
    let Some(c) = cells.get_mut(&key) else { return };
    c.urgent = false;
    c.since = None;
    let mut ents: Vec<Entity> = c.ents.iter().copied().collect();
    ents.sort();
    for k in 0..2 {
        let small = k == 1;
        let parts: Vec<(&MeshData, Vec3, Vec3)> =
            ents.iter().filter(|e| members.get(e).is_some_and(|m| m.small == small)).filter_map(|e| geos.get(*e).ok()).map(|(g, bd)| (&g.0, bd.0, bd.1)).collect();
        if parts.is_empty() {
            if let Some(be) = c.batch[k].take() {
                commands.entity(be).despawn();
            }
            continue;
        }
        let (lo, hi) = parts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(l, h), (_, a, z)| (l.min(*a), h.max(*z)));
        let md = merge(&parts.iter().map(|(g, ..)| *g).collect::<Vec<_>>());
        let tris = md.idx.len() / 3;
        let h = meshes.add(batch_mesh(md));
        let tag = ArchBatch { cell: key, small, tris, lo, hi };
        let aabb = Aabb::from_min_max(lo, hi);
        match c.batch[k] {
            Some(be) => {
                commands.entity(be).insert((Mesh3d(h), aabb, tag));
            }
            None => {
                let vis = if *hide { Visibility::Hidden } else { Visibility::Inherited };
                c.batch[k] = Some(commands.spawn((Mesh3d(h), MeshMaterial3d(mat.clone()), Transform::default(), vis, aabb, NoAutoAabb, tag)).id());
            }
        }
    }
    // the batch renders them now; drop their own meshes (and their culling work)
    for e in &ents {
        if let Some(m) = members.get_mut(e).filter(|m| !m.batched) {
            m.batched = true;
            commands.entity(*e).remove::<(Mesh3d, MeshMaterial3d<VoxelMaterial>, Aabb, VisibilityClass)>();
        }
    }
}

/// Tags the PointLights that pieces carry (children spawned by `spawn_now`).
pub fn tag_lights(b: Res<Batcher>, q: Query<(Entity, &ChildOf, &PointLight, &Transform), Added<PointLight>>, pieces: Query<(), With<Piece>>, mut commands: Commands) {
    if !b.cull {
        return;
    }
    for (e, parent, l, t) in &q {
        if pieces.contains(parent.parent()) {
            // a piece's transform is the identity: the light's local position is its world one
            commands.entity(e).insert(PieceLight { base: l.intensity, at: t.translation });
        }
    }
}

/// Hides far small-piece batches and fades out far piece lights.
pub fn cull(
    b: Res<Batcher>,
    cam: Query<&Transform, With<crate::state::CamRig>>,
    mut batches: Query<(&ArchBatch, &mut Visibility)>,
    mut lights: Query<(&PieceLight, &mut PointLight, &mut Visibility), Without<ArchBatch>>,
) {
    if !b.cull {
        return;
    }
    let Ok(ct) = cam.single() else { return };
    let eye = ct.translation;
    if !b.hide {
        for (ab, mut v) in &mut batches {
            if !ab.small {
                continue;
            }
            let d = (eye.clamp(ab.lo, ab.hi) - eye).length();
            // 4 m of hysteresis so a camera at the edge doesn't flicker them
            let shown = *v != Visibility::Hidden;
            let want = if shown { d < SMALL_FAR + 2.0 } else { d < SMALL_FAR - 2.0 };
            if want != shown {
                *v = if want { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
    for (pl, mut l, mut v) in &mut lights {
        let s = ((LIGHT_OFF - eye.distance(pl.at)) / (LIGHT_OFF - LIGHT_FULL)).clamp(0.0, 1.0);
        let want = if s > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
        if s > 0.0 && (l.intensity - pl.base * s).abs() > pl.base * 1e-3 {
            l.intensity = pl.base * s;
        }
    }
}

/// `--shots`: one `viewperf` line per view (frames 10-49 after the view settled).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn view_perf(
    plan: Option<Res<crate::shots::ShotPlan>>,
    time: Res<Time<Real>>,
    mut acc: Local<(usize, f64, u32, f64, bool)>,
    b: Res<Batcher>,
    ents: Query<Entity>,
    mq: Query<(&Mesh3d, &ViewVisibility, Option<&ArchBatch>, Option<&PieceGeo>, Has<Piece>, Option<&super::lod::PieceLod>)>,
    lights: Query<(&InheritedVisibility, Has<PieceLight>), With<PointLight>>,
    pieces: Query<(&Piece, &PieceBounds)>,
    meshes: Res<Assets<Mesh>>,
    lod_cfg: Option<Res<super::lod::Lod>>,
) {
    let Some(plan) = plan else { return };
    let Some(view) = plan.views.get(plan.idx) else { return };
    if !acc.4 {
        acc.4 = true;
        let mut small: HashMap<&str, u32> = HashMap::new();
        for (p, bd) in &pieces {
            if is_small(bd.0, bd.1) {
                *small.entry(p.def).or_default() += 1;
            }
        }
        let mut v: Vec<_> = small.into_iter().collect();
        v.sort_by(|a, z| z.1.cmp(&a.1).then(a.0.cmp(z.0)));
        let names: Vec<String> = v.iter().map(|(n, c)| format!("{n} x{c}")).collect();
        info!("viewperf classes: batching {} cull {} | {} pieces, small: {}", b.on, b.cull, pieces.iter().count(), names.join(", "));
        let far = mq.iter().filter(|q| q.5.is_some_and(|l| l.far)).count();
        info!("viewperf lod: {:?} | {far} pieces with a far mesh", lod_cfg.as_deref());
    }
    if acc.0 != plan.idx || plan.frame < 10 {
        *acc = (plan.idx, 0.0, 0, 0.0, true);
    }
    if plan.frame < 50 {
        let dt = time.delta_secs_f64();
        acc.1 += dt;
        acc.2 += 1;
        acc.3 = acc.3.max(dt);
        return;
    }
    if plan.frame != 50 || acc.2 == 0 {
        return;
    }
    let (mut nm, mut nv, mut nb, mut av, mut at, mut all) = (0, 0, 0, 0, 0usize, 0usize);
    let (mut lod_near, mut lod_far) = (0, 0);
    for (m, vv, ab, geo, piece, lod) in &mq {
        nm += 1;
        nb += ab.is_some() as usize;
        if !vv.get() {
            continue;
        }
        nv += 1;
        let tris = match (ab, geo) {
            (Some(ab), _) => ab.tris,
            (None, Some(g)) => g.0.idx.len() / 3,
            _ => meshes.get(&m.0).and_then(|x| x.try_indices().ok()).map(|i| i.len() / 3).unwrap_or(0),
        };
        all += tris;
        if ab.is_some() || piece || lod.is_some() {
            av += 1;
            at += tris;
        }
        match lod {
            Some(l) if l.far => lod_far += 1,
            Some(_) => lod_near += 1,
            None => {}
        }
    }
    let (mut lt, mut lon, mut pl, mut plon) = (0, 0, 0, 0);
    for (iv, is_piece) in &lights {
        lt += 1;
        lon += iv.get() as u32;
        pl += is_piece as u32;
        plon += (is_piece && iv.get()) as u32;
    }
    let ms = acc.1 / acc.2 as f64 * 1000.0;
    info!(
        "viewperf {:<14} {:5.1} fps {:6.2} ms (max {:5.1}) | ents {} | meshes {} vis {} | arch vis {} tris {}k | all vis tris {}k | lights on {}/{} (piece {}/{}) | batches {} | rebuilds {} avg {:.2} ms max {:.2} ms | lod vis near {} far {}",
        view.name,
        1000.0 / ms,
        ms,
        acc.3 * 1000.0,
        ents.iter().count(),
        nm,
        nv,
        av,
        at / 1000,
        all / 1000,
        lon,
        lt,
        plon,
        pl,
        nb,
        b.rebuilds,
        b.total_ms / b.rebuilds.max(1) as f32,
        b.max_ms,
        lod_near,
        lod_far
    );
    acc.2 = 0;
}

#[cfg(test)]
mod tests {
    use super::super::{bounds, build, Mode, DEFS};
    use super::*;

    fn floor_piece(def: &'static str, at: Vec3, id: u32) -> Piece {
        Piece { id, def, pts: vec![at], seed: 7, scale: 1.0, h: 4.0, w: 1.0, nrm: Vec3::Z, dir: Vec3::X, ..default() }
    }

    /// A cell's batches carry exactly the triangles of the pieces in it, also after a piece
    /// leaves (same-frame rebuild), and the pieces give up their own meshes.
    #[test]
    fn cell_batch_sums_its_pieces() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Mesh>();
        app.insert_resource(ArchAssets { mat: Handle::default(), ghost: Handle::default() });
        app.insert_resource(Batcher { settle: 0.0, budget_ms: 1000.0, ..default() });
        app.add_systems(Update, rebuild);
        let defs: Vec<&'static str> = DEFS.iter().filter(|d| d.mode == Mode::Floor).map(|d| d.name).take(9).collect();
        assert!(defs.len() >= 4);
        let mut want: HashMap<IVec2, usize> = HashMap::new();
        let mut spawned = Vec::new();
        for (i, d) in defs.iter().enumerate() {
            // two cells: x 3..27 m and x 35.. m
            let at = Vec3::new(if i % 3 == 2 { 36.0 + i as f32 } else { 3.0 + 2.5 * i as f32 }, 0.0, 5.0);
            let m = build(&floor_piece(d, at, i as u32 + 1));
            if m.md.idx.is_empty() {
                continue;
            }
            let (lo, hi) = bounds(&m.md);
            let tris = m.md.idx.len() / 3;
            *want.entry(cell_of(lo, hi)).or_default() += tris;
            let e = app.world_mut().spawn((Mesh3d::default(), floor_piece(d, at, i as u32 + 1), PieceBounds(lo, hi), PieceGeo(m.md))).id();
            spawned.push((e, cell_of(lo, hi), tris));
        }
        assert!(want.len() >= 2, "pieces should fill two cells");
        let got = |app: &mut App| {
            let mut got: HashMap<IVec2, usize> = HashMap::new();
            let w = app.world_mut();
            let hs: Vec<(IVec2, usize, Handle<Mesh>)> = w.query::<(&ArchBatch, &Mesh3d)>().iter(w).map(|(b, m)| (b.cell, b.tris, m.0.clone())).collect();
            let meshes = w.resource::<Assets<Mesh>>();
            for (cell, tris, h) in hs {
                let idx = meshes.get(&h).and_then(|m| m.try_indices().ok()).map(|i| i.len()).unwrap_or(0);
                assert_eq!(idx, tris * 3, "batch mesh and its tag disagree");
                *got.entry(cell).or_default() += tris;
            }
            got
        };
        app.update();
        app.update();
        assert_eq!(got(&mut app), want);
        let own = app.world_mut().query_filtered::<(), (With<Piece>, With<Mesh3d>)>().iter(app.world()).count();
        assert_eq!(own, 0, "batched pieces keep no mesh of their own");
        // a piece leaves: its cell rebuilds on the next frame without it
        let (e, cell, tris) = spawned[0];
        app.world_mut().despawn(e);
        *want.get_mut(&cell).unwrap() -= tris;
        want.retain(|_, t| *t > 0);
        app.update();
        assert_eq!(got(&mut app), want);
    }

    /// A/B of two shot folders: `WP_CMP=dirA,dirB cargo test shots_compare -- --ignored
    /// --nocapture` prints, per view, the mean abs difference (0-255) and the share of pixels
    /// off by more than 24.
    #[test]
    #[ignore]
    fn shots_compare() {
        let v = std::env::var("WP_CMP").expect("WP_CMP=dirA,dirB");
        let (a, z) = v.split_once(',').expect("WP_CMP=dirA,dirB");
        let mut names: Vec<_> = std::fs::read_dir(a).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".png")).collect();
        names.sort();
        for n in names {
            let (Ok(ia), Ok(iz)) = (image::open(format!("{a}/{n}")), image::open(format!("{z}/{n}"))) else { continue };
            let (ia, iz) = (ia.to_rgb8(), iz.to_rgb8());
            if ia.dimensions() != iz.dimensions() {
                println!("{n:24} size differs");
                continue;
            }
            let (mut sum, mut off) = (0u64, 0u64);
            let mut diff = image::RgbImage::new(ia.width(), ia.height());
            for ((p, q), o) in ia.pixels().zip(iz.pixels()).zip(diff.pixels_mut()) {
                let d = (0..3).map(|c| (p[c] as i32 - q[c] as i32).unsigned_abs()).max().unwrap();
                sum += d as u64;
                off += (d > 24) as u64;
                // WP_CMP_DIFF=dir: B's image darkened, differences in red (x4)
                let g = (p[0] as u32 + p[1] as u32 + p[2] as u32) / 12;
                *o = image::Rgb([(g + d * 4).min(255) as u8, g as u8, g as u8]);
            }
            if let Ok(dir) = std::env::var("WP_CMP_DIFF") {
                let _ = std::fs::create_dir_all(&dir);
                let small = image::imageops::resize(&diff, diff.width() / 2, diff.height() / 2, image::imageops::FilterType::Triangle);
                let _ = small.save(format!("{dir}/{n}"));
            }
            let np = (ia.width() * ia.height()) as f64;
            println!("{:24} mean {:5.2}  off>24 {:5.2}%", n.trim_end_matches(".png"), sum as f64 / np, off as f64 / np * 100.0);
        }
    }

    /// `WP_SHEET=out.png,dirA,dirB,slug,slug..`: dirA's thumbnails on the top row, dirB's below.
    #[test]
    #[ignore]
    fn thumb_sheet() {
        let v = std::env::var("WP_SHEET").expect("WP_SHEET=out.png,dirA,dirB,slug..");
        let parts: Vec<&str> = v.split(',').collect();
        let (out, names) = (parts[0], &parts[3..]);
        let s = 192u32;
        let mut sheet = image::RgbImage::new(s * names.len() as u32, s * 2);
        for (i, n) in names.iter().enumerate() {
            for (row, dir) in parts[1..3].iter().enumerate() {
                if let Ok(im) = image::open(format!("{dir}/{n}.png")) {
                    let im = image::imageops::resize(&im.to_rgb8(), s, s, image::imageops::FilterType::Triangle);
                    image::imageops::replace(&mut sheet, &im, (i as u32 * s) as i64, (row as u32 * s) as i64);
                }
            }
        }
        sheet.save(out).unwrap();
    }

    #[test]
    fn draw_range_by_size() {
        let far = |e: f32| draw_range(Vec3::ZERO, Vec3::splat(e)).map(|r| r.end_margin.start);
        assert_eq!(far(0.3), Some(40.0));
        assert_eq!(far(1.0), Some(75.0));
        assert_eq!(far(2.0), None);
    }

    #[test]
    fn small_means_compact_or_thin() {
        assert!(is_small(Vec3::ZERO, Vec3::new(0.2, 0.4, 0.2))); // candle
        assert!(is_small(Vec3::ZERO, Vec3::new(0.1, 3.0, 0.1))); // chain
        assert!(!is_small(Vec3::ZERO, Vec3::new(0.6, 4.0, 0.6))); // column
        assert!(!is_small(Vec3::ZERO, Vec3::new(6.0, 1.0, 0.2))); // railing run
    }
}
