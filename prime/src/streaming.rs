//! World streaming for big maps:
//! - chunks within `radius` of the camera are generated on background threads from the seed
//! - dirty chunks are meshed on background threads (version-checked, stale results dropped)
//! - far chunks unload unless the user edited them
//! - low-detail terrain tiles (and far lake planes) cover the whole map and hide wherever
//!   the full voxel chunks are loaded and meshed.

use crate::mesher::{self, MeshData};
use crate::state::*;
use crate::voxel::{Chunk, CS, VOXEL};
use crate::worldgen::Gen;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const TILE: f32 = 32.0;
const MAX_GEN_TASKS: usize = 24;
const MAX_MESH_TASKS: usize = 32;
/// sky-refresh re-meshes started per frame (about 3.5 ms of worker time each)
const SKY_PER_FRAME: usize = 2;

#[derive(Resource)]
pub struct GenRes(pub Arc<Gen>);

pub struct MeshOut {
    key: IVec3,
    ver: u32,
    terrain: MeshData,
    building: MeshData,
    roof: MeshData,
    grass: Option<Mesh>,
}

impl MeshOut {
    /// vertices to upload (the unit of the real-clock upload budget)
    fn verts(&self) -> usize {
        self.terrain.pos.len() + self.building.pos.len() + self.roof.pos.len() + self.grass.as_ref().map_or(0, |g| g.count_vertices())
    }
}

/// keeper K3 (K2-H1): chunk vertices uploaded per frame on the real clock, in thousands
/// (`WP_UPLOAD_KV`, `0` = no budget). The capture clock never uses it. A/B (keeper K3, tport 13 jumps /
/// G3 bench, p99 ms): off 15.6 / 22.0, 200k 11.0 / 15.1, 120k 10.1 / 12.9, 80k 8.0 / 9.3; settle +3 % at 120k.
const UPLOAD_KV: usize = 120;

/// keeper K3: unloaded chunk entities despawned a frame. The capture clock keeps 400 (entity ids
/// feed draw and light order there); the real clock 100 (`WP_DESPAWN_N`): at 400 a jump's despawn
/// frames still hitched (13 frames over 33 ms on 13 jumps; 3 at 100).
/// keeper K5: an on-by-default switch (`<name>=0` turns it off), read once
fn env_on(name: &'static str) -> bool {
    static C: std::sync::Mutex<Vec<(&'static str, bool)>> = std::sync::Mutex::new(Vec::new());
    let mut c = C.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&(_, v)) = c.iter().find(|(n, _)| *n == name) {
        return v;
    }
    let v = std::env::var(name).map_or(true, |v| v.trim() != "0");
    c.push((name, v));
    v
}

fn despawn_budget() -> usize {
    static B: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    if crate::shots::clock_on() {
        return 400;
    }
    *B.get_or_init(|| std::env::var("WP_DESPAWN_N").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| *n > 0).unwrap_or(100))
}

fn upload_budget() -> Option<usize> {
    static B: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    *B.get_or_init(|| {
        let kv = std::env::var("WP_UPLOAD_KV").ok().and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(UPLOAD_KV);
        (kv > 0).then_some(kv * 1000)
    })
}

#[derive(Resource)]
pub struct Streamer {
    pub radius: i32,
    gen_tasks: HashMap<IVec3, Task<(Option<Chunk>, Option<Vec<u8>>)>>,
    pub empty: HashSet<IVec3>,
    mesh_tasks: Vec<Task<MeshOut>>,
    /// finished meshes held back: on the capture clock until their whole batch is done, on the real
    /// clock past the frame's upload budget (nearest first; `busy` while any wait)
    held: Vec<MeshOut>,
    pub in_flight: HashSet<IVec3>,
    version: HashMap<IVec3, u32>,
    pub meshed: HashSet<IVec3>,
    pub busy: bool,
    frame: u32,
    /// edited chunks whose lake water has been filled in
    water_checked: HashSet<IVec3>,
    /// chunks to re-mesh because an edit nearby changed their sky term (low priority)
    sky_queue: HashSet<IVec3>,
    /// edited chunks handed to `arch::sky_refresh` (pieces near them get re-shaded)
    pub sky_arch: Vec<IVec3>,
    /// unloaded chunks' entities, already hidden, despawned a few hundred a frame (a long jump
    /// unloaded ~1600 chunks at once: despawning their ~4800 entities in one frame took 140 ms)
    despawn: Vec<Entity>,
}

impl Streamer {
    pub fn new(radius: i32) -> Self {
        Self {
            radius,
            gen_tasks: HashMap::new(),
            empty: HashSet::new(),
            mesh_tasks: Vec::new(),
            held: Vec::new(),
            in_flight: HashSet::new(),
            version: HashMap::new(),
            meshed: HashSet::new(),
            busy: true,
            frame: 0,
            water_checked: HashSet::new(),
            sky_queue: HashSet::new(),
            sky_arch: Vec::new(),
            despawn: Vec::new(),
        }
    }

    /// Forget all streaming state (after loading a level).
    /// (generation tasks, mesh tasks) in flight
    pub fn queues(&self) -> (usize, usize) {
        (self.gen_tasks.len(), self.mesh_tasks.len())
    }

    /// keeper census (engine.census): every table's size
    pub fn census(&self) -> serde_json::Value {
        serde_json::json!({"gen_tasks": self.gen_tasks.len(), "mesh_tasks": self.mesh_tasks.len(), "held": self.held.len(), "empty": self.empty.len(),
            "in_flight": self.in_flight.len(), "versions": self.version.len(), "meshed": self.meshed.len(), "water_checked": self.water_checked.len(),
            "sky_queue": self.sky_queue.len(), "sky_arch": self.sky_arch.len(), "despawn_queue": self.despawn.len()})
    }

    pub fn reset(&mut self) {
        self.gen_tasks.clear();
        self.empty.clear();
        self.mesh_tasks.clear();
        // keeper K3: versions restart at 1 after a load, so a held mesh of the old map could pass
        // the stale check and land in the new one
        self.held.clear();
        self.in_flight.clear();
        self.version.clear();
        self.meshed.clear();
        self.water_checked.clear();
        self.sky_queue.clear();
        self.sky_arch.clear();
    }
}

/// Grass mesh of chunk; only drawn near the camera.
#[derive(Component)]
pub struct GrassOf(pub IVec3);

const GRASS_RADIUS_CHUNKS: i32 = 5;

/// Shows grass only within ~80 m of the camera (distant blades are sub-pixel anyway).
pub fn grass_visibility(cam: Query<&Transform, With<CamRig>>, mut q: Query<(&GrassOf, &mut Visibility)>) {
    let Ok(ct) = cam.single() else { return };
    let (ccx, ccz) = cam_chunk(ct);
    let r2 = GRASS_RADIUS_CHUNKS * GRASS_RADIUS_CHUNKS;
    for (g, mut vis) in &mut q {
        let d2 = (g.0.x - ccx).pow(2) + (g.0.z - ccz).pow(2);
        let want = if d2 <= r2 { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
    }
}

#[derive(Component)]
pub struct LodTile {
    pub tx: i32,
    pub tz: i32,
}

pub struct MatsRef {
    pub terrain: Handle<crate::vmat::VoxelMaterial>,
    pub building: Handle<crate::vmat::VoxelMaterial>,
    pub grass: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct StreamMats(pub MatsRef);

fn cam_chunk(t: &Transform) -> (i32, i32) {
    let cm = CS as f32 * VOXEL;
    ((t.translation.x / cm).floor() as i32, (t.translation.z / cm).floor() as i32)
}

/// A new water chunk changes its neighbours' borders: remesh them all.
fn mark_water_neighbours(w: &mut crate::water::Water, key: IVec3) {
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let n = key + IVec3::new(dx, dy, dz);
                if w.chunks.contains_key(&n) {
                    w.dirty.insert(n);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn stream_chunks(
    cam: Query<&Transform, With<CamRig>>,
    wgen: Res<GenRes>,
    mut vw: ResMut<Vw>,
    mut wtr: ResMut<Wtr>,
    mut st: ResMut<Streamer>,
    mut ents: ResMut<ChunkEnts>,
    mut wents: ResMut<WaterEnts>,
    mut vis: Query<&mut Visibility>,
    mut commands: Commands,
    (mshs, mut meshes): (Query<&Mesh3d>, ResMut<Assets<Mesh>>),
) {
    let _t = crate::bench::Span::new();
    let Ok(ct) = cam.single() else { return };
    let (ccx, ccz) = cam_chunk(ct);
    let r = st.radius;
    st.frame = st.frame.wrapping_add(1);
    // 1. request missing chunks, nearest first
    if st.gen_tasks.len() < MAX_GEN_TASKS {
        let mut cols: Vec<(i32, i32, i32)> = Vec::new();
        for dz in -r..=r {
            for dx in -r..=r {
                let d2 = dx * dx + dz * dz;
                if d2 <= r * r {
                    cols.push((d2, ccx + dx, ccz + dz));
                }
            }
        }
        cols.sort_unstable_by_key(|c| c.0);
        let pool = AsyncComputeTaskPool::get();
        'outer: for (_, cx, cz) in cols {
            let Some((y0, y1)) = wgen.0.chunk_y_range(cx, cz) else { continue };
            // the great mountain's caverns under this column load too (not the rock between)
            let caves = wgen.0.chunk_y_caves(cx, cz).iter().copied().filter(|cy| *cy < y0 || *cy > y1);
            for cy in (y0..=y1).chain(caves) {
                let key = IVec3::new(cx, cy, cz);
                if vw.0.chunks.contains_key(&key) || st.empty.contains(&key) || st.gen_tasks.contains_key(&key) {
                    continue;
                }
                let g = wgen.0.clone();
                st.gen_tasks.insert(
                    key,
                    pool.spawn(async move {
                        crate::bench::timed(&crate::bench::GEN_NS, Some(&crate::bench::GEN_N), || {
                            let out = g.gen_chunk(key);
                            // its sky occupancy too, off the main thread (snapshots read it)
                            if let Some(ch) = &out.0 {
                                mesher::sky::chunk_occ(ch);
                            }
                            out
                        })
                    }),
                );
                if st.gen_tasks.len() >= MAX_GEN_TASKS {
                    break 'outer;
                }
            }
        }
    }
    // 2. collect finished chunks
    let mut done: Vec<(IVec3, (Option<Chunk>, Option<Vec<u8>>))> = Vec::new();
    st.gen_tasks.retain(|k, t| match block_on(poll_once(t)) {
        Some(out) => {
            done.push((*k, out));
            false
        }
        None => true,
    });
    for (key, (ch, water)) in done {
        match ch {
            Some(ch) => {
                if !vw.0.chunks.contains_key(&key) {
                    vw.0.chunks.insert(key, ch);
                    // this chunk and every loaded neighbour (their padding changed)
                    for dz in -1..=1 {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let n = key + IVec3::new(dx, dy, dz);
                                if vw.0.chunks.contains_key(&n) {
                                    vw.0.dirty.insert(n);
                                }
                            }
                        }
                    }
                }
            }
            None => {
                st.empty.insert(key);
                vw.0.empty.insert(key);
                // the +x/+y/+z neighbours now mesh the faces they share with this chunk (an
                // empty chunk is never meshed: `mesher::Pad::own`); and neighbours meshed before
                // this result read the coarse fallback here, so where that claimed rock, every
                // loaded neighbour re-meshes
                let phantom = vw.0.base.as_ref().is_some_and(|g| (0..CS).any(|z| (0..CS).any(|x| g.sample(key * CS + IVec3::new(x, 0, z)).solid())));
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let d = IVec3::new(dx, dy, dz);
                            let owner = d == IVec3::X || d == IVec3::Y || d == IVec3::Z;
                            let n = key + d;
                            if (phantom || owner) && vw.0.chunks.contains_key(&n) {
                                vw.0.dirty.insert(n);
                            }
                        }
                    }
                }
            }
        }
        if let Some(wv) = water {
            if !wtr.0.chunks.contains_key(&key) {
                wtr.0.chunks.insert(key, wv);
                mark_water_neighbours(&mut wtr.0, key);
            }
        }
    }
    // 2b. chunks created by edits skipped generation: give them their lake water
    let pending: Vec<IVec3> = vw.0.edited.iter().copied().filter(|k| !st.water_checked.contains(k)).take(16).collect();
    for k in pending {
        st.water_checked.insert(k);
        if wtr.0.chunks.contains_key(&k) {
            continue;
        }
        if let Some(ch) = vw.0.chunks.get(&k) {
            if let Some(wv) = wgen.0.lake_water(k, ch) {
                wtr.0.chunks.insert(k, wv);
                mark_water_neighbours(&mut wtr.0, k);
            }
        }
    }
    // 3. unload far, unedited chunks (every 30 frames)
    if st.frame % 30 == 0 {
        let keep = r + 2;
        let far: Vec<IVec3> = vw
            .0
            .chunks
            .keys()
            .copied()
            .filter(|k| ((k.x - ccx).pow(2) + (k.z - ccz).pow(2)) > keep * keep && !vw.0.edited.contains(k))
            .collect();
        // freeing thousands of chunks at once stalled the frame (a teleport dropped ~8000):
        // a worker drops them
        let mut gone: (Vec<Chunk>, Vec<Vec<u8>>) = (Vec::new(), Vec::new());
        for k in far {
            gone.0.extend(vw.0.chunks.remove(&k));
            vw.0.dirty.remove(&k);
            st.meshed.remove(&k);
            st.version.remove(&k);
            if let Some(es) = ents.0.remove(&k) {
                for e in es.into_iter().flatten() {
                    if let Ok(mut v) = vis.get_mut(e) {
                        *v = Visibility::Hidden;
                    }
                    st.despawn.push(e);
                }
            }
            if let Some(wv) = wtr.0.chunks.remove(&k) {
                gone.1.push(wv);
                if let Some(e) = wents.0.remove(&k) {
                    if let Ok(mut v) = vis.get_mut(e) {
                        *v = Visibility::Hidden;
                    }
                    st.despawn.push(e);
                }
            }
        }
        // keeper K2 (K1-L0): a chunk that generates as all air over a lake keeps only its water
        // (its key goes to `empty`, never to `chunks`), so the pass above never unloaded that water:
        // teleport churn leaked water chunks, their meshes and entities (+2800 in 3 min on the
        // mountain). Far water goes by its own keys, with its sim state; the key leaves `empty`
        // too, so coming back generates the chunk (and its water) again.
        let mut wfar: Vec<IVec3> = wtr.0.chunks.keys().copied().filter(|k| ((k.x - ccx).pow(2) + (k.z - ccz).pow(2)) > keep * keep && !vw.0.edited.contains(k)).collect();
        wfar.sort_unstable_by_key(|k| (k.x, k.y, k.z));
        for k in wfar {
            gone.1.extend(wtr.0.chunks.remove(&k));
            wtr.0.active.remove(&k);
            wtr.0.dirty.remove(&k);
            st.empty.remove(&k);
            if let Some(e) = wents.0.remove(&k) {
                if let Ok(mut v) = vis.get_mut(e) {
                    *v = Visibility::Hidden;
                }
                st.despawn.push(e);
            }
        }
        if !gone.0.is_empty() || !gone.1.is_empty() {
            AsyncComputeTaskPool::get().spawn(async move { drop(gone) }).detach();
        }
        st.empty.retain(|k| ((k.x - ccx).pow(2) + (k.z - ccz).pow(2)) <= (keep + 4) * (keep + 4));
        // keeper K5 (K4-L1): the generator occupancy cache keeps only the ring the mesher can read
        if env_on("WP_OCC_TRIM") {
            crate::mesher::sky::trim_gen_occ(ccx, ccz, keep + 4);
        }
    }
    let n = st.despawn.len().saturating_sub(despawn_budget());
    crate::bench::DESPAWN_N.fetch_add((st.despawn.len() - n) as u64, std::sync::atomic::Ordering::Relaxed);
    // keeper K5 (K3-H3): a despawned chunk's mesh, dropped with its handle, was freed by
    // PreUpdate's asset tracking on the main thread (`track` ~47 ms on teleport frames). A mesh
    // this entity alone holds leaves Assets<Mesh> here and a worker frees it (`WP_MESH_DROP=0`: off).
    let mut freed: Vec<Mesh> = Vec::new();
    let drop_on = env_on("WP_MESH_DROP");
    for e in st.despawn.drain(n..) {
        if let (true, Ok(m)) = (drop_on, mshs.get(e)) {
            if matches!(&m.0, Handle::Strong(a) if Arc::strong_count(a) == 1) {
                freed.extend(meshes.remove(m.0.id()));
            }
        }
        // (a level load may have despawned it already)
        commands.entity(e).try_despawn();
    }
    if !freed.is_empty() {
        AsyncComputeTaskPool::get().spawn(async move { drop(freed) }).detach();
    }
    st.busy = !st.gen_tasks.is_empty() || !vw.0.dirty.is_empty() || !st.mesh_tasks.is_empty() || !st.held.is_empty();
}

#[allow(clippy::too_many_arguments)]
pub fn mesh_chunks(
    cam: Query<&Transform, With<CamRig>>,
    mut vw: ResMut<Vw>,
    mut st: ResMut<Streamer>,
    mut ents: ResMut<ChunkEnts>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<StreamMats>,
    mut commands: Commands,
    mut sky_seen: Local<bool>,
) {
    let _t = crate::bench::Span::new();
    let Ok(ct) = cam.single() else { return };
    let (ccx, ccz) = cam_chunk(ct);
    // 0. neighbour sky refresh (mesher/sky.rs): a solidity edit changes the sky term of every
    //    chunk whose rays (12 m) or sky columns (16 m up) reach it, x/z -1..1 and y -2..1 around
    //    the edited chunk. Low priority: SKY_PER_FRAME re-meshes per frame, only while nothing
    //    else waits. Edits made while the scene was built (before the first frame) are skipped.
    let edits = vw.0.take_sky_edits();
    if *sky_seen && !edits.is_empty() {
        for c in &edits {
            for dz in -1..=1 {
                for dy in -2..=1 {
                    for dx in -1..=1 {
                        st.sky_queue.insert(*c + IVec3::new(dx, dy, dz));
                    }
                }
            }
        }
        st.sky_arch.extend(edits);
    }
    *sky_seen = true;
    if vw.0.dirty.is_empty() && st.mesh_tasks.len() < MAX_MESH_TASKS && !st.sky_queue.is_empty() {
        let mut keys: Vec<IVec3> = st.sky_queue.iter().copied().collect();
        keys.sort_unstable_by_key(|k| (k.x - ccx).pow(2) + (k.z - ccz).pow(2));
        for k in keys.into_iter().take(SKY_PER_FRAME) {
            st.sky_queue.remove(&k);
            if vw.0.chunks.contains_key(&k) {
                vw.0.dirty.insert(k);
            }
        }
    }
    // 1. launch meshing for the nearest dirty chunks
    // on the real clock meshes waiting for upload count against the tasks: memory stays bounded
    // (a finished chunk mesh is ~1 MB) and workers wait while uploads are the bottleneck
    let backlog = if crate::shots::clock_on() { 0 } else { st.held.len() };
    if st.mesh_tasks.len() + backlog < MAX_MESH_TASKS && !vw.0.dirty.is_empty() {
        let mut keys: Vec<IVec3> = vw.0.dirty.iter().copied().collect();
        keys.sort_unstable_by_key(|k| (k.x - ccx).pow(2) + (k.z - ccz).pow(2));
        let pool = AsyncComputeTaskPool::get();
        // snapshots are main-thread work: about 2 ms of them a frame, the rest wait a frame (a
        // burst of finished chunks stalled frames while flying fast)
        let t0 = std::time::Instant::now();
        for k in keys.into_iter().take(MAX_MESH_TASKS - st.mesh_tasks.len() - backlog) {
            if t0.elapsed().as_secs_f32() > 0.002 {
                break;
            }
            vw.0.dirty.remove(&k);
            st.sky_queue.remove(&k);
            if !vw.0.chunks.contains_key(&k) {
                continue;
            }
            let ver = {
                let v = st.version.entry(k).or_insert(0);
                *v += 1;
                *v
            };
            let pad = crate::bench::timed(&crate::bench::SNAP_NS, None, || mesher::snapshot(&vw.0, k));
            st.in_flight.insert(k);
            st.mesh_tasks.push(pool.spawn(async move {
                crate::bench::timed(&crate::bench::MESH_NS, Some(&crate::bench::MESH_N), || {
                    let (terrain, building, roof) = mesher::build_pad(&pad, k);
                    let origin = (k * CS).as_vec3() * VOXEL;
                    let grass = crate::grass::build(&terrain, origin, 1337);
                    MeshOut { key: k, ver, terrain, building, roof, grass }
                })
            }));
        }
    }
    // 2. apply finished meshes (drop stale ones)
    let mut done: Vec<MeshOut> = Vec::new();
    st.mesh_tasks.retain_mut(|t| match block_on(poll_once(t)) {
        Some(out) => {
            done.push(out);
            false
        }
        None => true,
    });
    // on the capture clock (shots.rs) finished meshes wait for the whole batch, and every commit
    // goes in chunk order: entity ids and draw order don't depend on thread timing
    if crate::shots::clock_on() {
        st.held.append(&mut done);
        if st.mesh_tasks.is_empty() {
            done = std::mem::take(&mut st.held);
        }
    } else if let Some(budget) = upload_budget() {
        // keeper K3 (K2-H1): a teleport or a load finishes dozens of chunks a frame, and uploading
        // them all at once stalled extract and the render thread. The nearest go first, up to
        // `budget` vertices a frame (at least one chunk); the rest wait in `held`
        let s = &mut *st;
        s.held.append(&mut done);
        s.held.sort_unstable_by_key(|o| std::cmp::Reverse((o.key.x - ccx).pow(2) + (o.key.z - ccz).pow(2)));
        let mut verts = 0;
        while let Some(o) = s.held.last() {
            let v = if s.version.get(&o.key) == Some(&o.ver) { o.verts() } else { 0 };
            if verts > 0 && verts + v > budget {
                break;
            }
            verts += v;
            done.extend(s.held.pop());
        }
    }
    done.sort_by_key(|o| (o.key.x, o.key.y, o.key.z));
    let _apply = crate::bench::Span::on(&crate::bench::APPLY_NS);
    for out in done {
        if st.version.get(&out.key).copied() != Some(out.ver) {
            continue;
        }
        st.in_flight.remove(&out.key);
        if !vw.0.chunks.contains_key(&out.key) {
            continue;
        }
        let k = out.key;
        let origin = (k * CS).as_vec3() * VOXEL;
        let slot = ents.0.entry(k).or_insert([None, None, None, None]);
        for (i, md) in [out.terrain, out.building, out.roof].into_iter().enumerate() {
            let i = if i == 2 { 3 } else { i };
            if md.is_empty() || debug_hidden(i) {
                if let Some(e) = slot[i].take() {
                    commands.entity(e).despawn();
                }
                continue;
            }
            let h = meshes.add(crate::to_mesh(md));
            match slot[i] {
                Some(e) => {
                    commands.entity(e).insert(Mesh3d(h));
                }
                None => {
                    let m = if i == 0 { mats.0.terrain.clone() } else { mats.0.building.clone() };
                    slot[i] = Some(commands.spawn((Mesh3d(h), MeshMaterial3d(m), Transform::from_translation(origin))).id());
                }
            }
        }
        match (out.grass, slot[2]) {
            (Some(g), Some(e)) => {
                commands.entity(e).insert(Mesh3d(meshes.add(g)));
            }
            (Some(g), None) => {
                slot[2] = Some(
                    commands
                        .spawn((Mesh3d(meshes.add(g)), MeshMaterial3d(mats.0.grass.clone()), Transform::from_translation(origin), NotShadowCaster, GrassOf(k), Visibility::Hidden))
                        .id(),
                );
            }
            (None, Some(e)) => {
                commands.entity(e).despawn();
                slot[2] = None;
            }
            (None, None) => {}
        }
        st.meshed.insert(k);
    }
}

/// Hides low-detail tiles wherever the full chunks are loaded and meshed.
pub fn lod_visibility(cam: Query<&Transform, With<CamRig>>, wgen: Res<GenRes>, vw: Res<Vw>, st: Res<Streamer>, mut tiles: Query<(&LodTile, &mut Visibility)>) {
    let Ok(ct) = cam.single() else { return };
    let (ccx, ccz) = cam_chunk(ct);
    let per = (TILE / (CS as f32 * VOXEL)) as i32;
    let reach = st.radius + per + 2;
    let complete = |cx: i32, cz: i32| -> bool {
        let Some((y0, y1)) = wgen.0.chunk_y_range(cx, cz) else { return true };
        (y0..=y1).all(|cy| {
            let k = IVec3::new(cx, cy, cz);
            st.empty.contains(&k) || (vw.0.chunks.contains_key(&k) && st.meshed.contains(&k) && !vw.0.dirty.contains(&k) && !st.in_flight.contains(&k))
        })
    };
    for (t, mut vis) in &mut tiles {
        let (cx0, cz0) = (t.tx * per, t.tz * per);
        let near = (cx0 - ccx).abs() <= reach && (cz0 - ccz).abs() <= reach;
        let hide = debug_hide("lod") || (near && (0..per).all(|dz| (0..per).all(|dx| complete(cx0 + dx, cz0 + dz))));
        // WP_LOD_DEBUG=1: say which chunk keeps a near tile visible
        if near && !hide && st.frame % 240 == 0 && std::env::var("WP_LOD_DEBUG").is_ok() {
            'f: for dz in 0..per {
                for dx in 0..per {
                    let (cx, cz) = (cx0 + dx, cz0 + dz);
                    let Some((y0, y1)) = wgen.0.chunk_y_range(cx, cz) else { continue };
                    for cy in y0..=y1 {
                        let k = IVec3::new(cx, cy, cz);
                        if st.empty.contains(&k) {
                            continue;
                        }
                        let (l, m, d, f) = (vw.0.chunks.contains_key(&k), st.meshed.contains(&k), vw.0.dirty.contains(&k), st.in_flight.contains(&k));
                        if !(l && m && !d && !f) {
                            info!("lod tile ({}, {}) waits on {k}: loaded {l} meshed {m} dirty {d} in_flight {f} (cam chunk {ccx},{ccz} r {})", t.tx, t.tz, st.radius);
                            break 'f;
                        }
                    }
                }
            }
        }
        let want = if hide { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
    }
}

/// Far tiles are drawn as blocks of `BLOCK` x `BLOCK` tiles, one merged mesh each: the same
/// triangles, a 64th of the entities (16384 tile entities cost 1-3 ms a frame on the great
/// mountain). A block near the camera, where full chunks may stand in for single tiles, splits
/// into its tiles (`LodTile`, shown or hidden one by one by `lod_visibility`).
pub const BLOCK: i32 = 8;

#[derive(Resource)]
pub struct TileBlocks {
    /// tiles per side
    n: i32,
    /// every tile's mesh and lake, row by row (kept for splitting)
    tiles: Vec<(Handle<Mesh>, Option<Handle<Mesh>>)>,
    /// per block (row by row): its merged entity and, while split, its tiles' entities
    blocks: Vec<(Entity, Option<Vec<Entity>>)>,
    terrain: Handle<crate::vmat::VoxelMaterial>,
    water: Handle<crate::vmat::WaterMaterial>,
}

/// One mesh of `ms` (all with the same attributes, u32 indices): their vertices in order and
/// their triangles, renumbered. Drawn only, like the tiles.
fn merge_meshes(ms: &[&Mesh]) -> Option<Mesh> {
    use bevy::mesh::VertexAttributeValues as V;
    let first = ms.first()?;
    let mut out = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    for (attr, v0) in first.attributes() {
        let mut all = match v0 {
            V::Float32x2(_) => V::Float32x2(Vec::new()),
            V::Float32x3(_) => V::Float32x3(Vec::new()),
            V::Float32x4(_) => V::Float32x4(Vec::new()),
            _ => panic!("merge_meshes: unsupported attribute format"),
        };
        for m in ms {
            match (&mut all, m.attribute(attr.id).expect("same attributes")) {
                (V::Float32x2(a), V::Float32x2(b)) => a.extend_from_slice(b),
                (V::Float32x3(a), V::Float32x3(b)) => a.extend_from_slice(b),
                (V::Float32x4(a), V::Float32x4(b)) => a.extend_from_slice(b),
                _ => panic!("merge_meshes: attribute formats differ"),
            }
        }
        out.insert_attribute(attr.clone(), all);
    }
    let mut idx: Vec<u32> = Vec::new();
    let mut base = 0u32;
    for m in ms {
        if let Some(Indices::U32(i)) = m.indices() {
            idx.extend(i.iter().map(|x| x + base));
        }
        base += m.count_vertices() as u32;
    }
    Some(out.with_inserted_indices(Indices::U32(idx)))
}

/// Spawns the far tiles of an `n` x `n` map (`build_tiles`) as merged blocks and keeps the
/// tiles for splitting.
pub fn spawn_tile_blocks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    built: Vec<(Mesh, Option<Mesh>)>,
    n: i32,
    terrain: Handle<crate::vmat::VoxelMaterial>,
    water: Handle<crate::vmat::WaterMaterial>,
) {
    // WP_NO_BLOCKS=1: every tile its own entity, as before blocks (for A/B shots)
    let nb = if std::env::var("WP_NO_BLOCKS").is_ok() { 0 } else { (n + BLOCK - 1) / BLOCK };
    let mut blocks = Vec::with_capacity((nb * nb) as usize);
    for bz in 0..nb {
        for bx in 0..nb {
            let ids: Vec<usize> = (bz * BLOCK..((bz + 1) * BLOCK).min(n)).flat_map(|tz| (bx * BLOCK..((bx + 1) * BLOCK).min(n)).map(move |tx| (tz * n + tx) as usize)).collect();
            let ground = merge_meshes(&ids.iter().map(|&i| &built[i].0).collect::<Vec<_>>()).expect("a block has tiles");
            let lakes: Vec<&Mesh> = ids.iter().filter_map(|&i| built[i].1.as_ref()).collect();
            let mut ec = commands.spawn((Mesh3d(meshes.add(ground)), MeshMaterial3d(terrain.clone()), Transform::IDENTITY, Visibility::Inherited, NotShadowCaster));
            if let Some(lm) = merge_meshes(&lakes) {
                let h = meshes.add(lm);
                let wm = water.clone();
                ec.with_children(|c| {
                    c.spawn((Mesh3d(h), MeshMaterial3d(wm), Transform::IDENTITY, NotShadowCaster));
                });
            }
            blocks.push((ec.id(), None));
        }
    }
    let tiles: Vec<(Handle<Mesh>, Option<Handle<Mesh>>)> = built.into_iter().map(|(t, l)| (meshes.add(t), l.map(|l| meshes.add(l)))).collect();
    if nb == 0 {
        for (i, (tm, lake)) in tiles.iter().enumerate() {
            let (tx, tz) = (i as i32 % n, i as i32 / n);
            let mut ec = commands.spawn((Mesh3d(tm.clone()), MeshMaterial3d(terrain.clone()), Transform::IDENTITY, Visibility::Inherited, NotShadowCaster, LodTile { tx, tz }));
            if let Some(lm) = lake.clone() {
                let wm = water.clone();
                ec.with_children(|c| {
                    c.spawn((Mesh3d(lm), MeshMaterial3d(wm), Transform::IDENTITY, NotShadowCaster));
                });
            }
        }
    }
    commands.insert_resource(TileBlocks { n, tiles, blocks, terrain, water });
}

/// Splits the blocks the camera nears into their tiles (before any tile there can be hidden),
/// and merges them back once every tile is far again (with a margin, so a block at the edge
/// does not flicker between the two).
pub fn lod_blocks(cam: Query<&Transform, With<CamRig>>, st: Res<Streamer>, tb: Option<ResMut<TileBlocks>>, mut vis: Query<&mut Visibility>, mut commands: Commands) {
    let (Ok(ct), Some(mut tb)) = (cam.single(), tb) else { return };
    let (ccx, ccz) = cam_chunk(ct);
    let per = (TILE / (CS as f32 * VOXEL)) as i32;
    // `lod_visibility`'s reach for a single tile
    let reach = st.radius + per + 2;
    let n = tb.n;
    let nb = (n + BLOCK - 1) / BLOCK;
    for b in 0..tb.blocks.len() {
        let (bx, bz) = (b as i32 % nb, b as i32 / nb);
        // chunk distance from the camera to the nearest tile origin of the block
        let span = |b: i32, c: i32| {
            let (a0, a1) = (b * BLOCK * per, ((b + 1) * BLOCK).min(n) * per - per);
            if c < a0 {
                a0 - c
            } else if c > a1 {
                c - a1
            } else {
                0
            }
        };
        let (dx, dz) = (span(bx, ccx), span(bz, ccz));
        let near = dx <= reach + per && dz <= reach + per;
        let far = dx > reach + 4 * per || dz > reach + 4 * per;
        if near && tb.blocks[b].1.is_none() {
            if let Ok(mut v) = vis.get_mut(tb.blocks[b].0) {
                *v = Visibility::Hidden;
            }
            let mut es = Vec::new();
            for tz in bz * BLOCK..((bz + 1) * BLOCK).min(n) {
                for tx in bx * BLOCK..((bx + 1) * BLOCK).min(n) {
                    let (tm, lake) = tb.tiles[(tz * n + tx) as usize].clone();
                    let mut ec = commands.spawn((Mesh3d(tm), MeshMaterial3d(tb.terrain.clone()), Transform::IDENTITY, Visibility::Inherited, NotShadowCaster, LodTile { tx, tz }));
                    if let Some(lm) = lake {
                        let wm = tb.water.clone();
                        ec.with_children(|c| {
                            c.spawn((Mesh3d(lm), MeshMaterial3d(wm), Transform::IDENTITY, NotShadowCaster));
                        });
                    }
                    es.push(ec.id());
                }
            }
            tb.blocks[b].1 = Some(es);
        } else if far {
            if let Some(es) = tb.blocks[b].1.take() {
                for e in es {
                    commands.entity(e).despawn();
                }
                if let Ok(mut v) = vis.get_mut(tb.blocks[b].0) {
                    *v = Visibility::Inherited;
                }
            }
        }
    }
}

/// Every far tile of an `n` x `n` map (row by row: index = tz * n + tx) with its lake, built on
/// all cores.
pub fn build_tiles(wgen: &Gen, n: i32) -> Vec<(Mesh, Option<Mesh>)> {
    let total = (n.max(0) * n.max(0)) as usize;
    let threads = std::thread::available_parallelism().map_or(4, |c| c.get()).min(total.max(1));
    let per = total.div_ceil(threads.max(1)).max(1);
    let mut out: Vec<(Mesh, Option<Mesh>)> = Vec::with_capacity(total);
    std::thread::scope(|sc| {
        let parts: Vec<_> = (0..total)
            .step_by(per)
            .map(|a| {
                sc.spawn(move || {
                    (a..(a + per).min(total))
                        .map(|i| {
                            let (tx, tz) = (i as i32 % n, i as i32 / n);
                            (tile_mesh(wgen, tx, tz), tile_lake(wgen, tx, tz))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for p in parts {
            out.extend(p.join().expect("tile thread"));
        }
    });
    out
}

/// Low-detail terrain tile (2 m grid, skirted) with material weights for the voxel shader.
pub fn tile_mesh(wgen: &Gen, tx: i32, tz: i32) -> Mesh {
    let n = 17usize;
    let step = TILE / (n - 1) as f32;
    let (x0, z0) = (tx as f32 * TILE, tz as f32 * TILE);
    let (mut pos, mut nrm, mut col, mut uv0, mut uv1) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let push = |x: f32, z: f32, drop: f32, pos: &mut Vec<[f32; 3]>, nrm: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>, uv0: &mut Vec<[f32; 2]>, uv1: &mut Vec<[f32; 2]>| {
        let h = wgen.height(x, z) - 0.35 - drop;
        let e = 1.0;
        let g = Vec3::new(wgen.height(x + e, z) - wgen.height(x - e, z), 2.0 * e, wgen.height(x, z + e) - wgen.height(x, z - e));
        let normal = Vec3::new(-g.x, g.y, -g.z).normalize();
        let c = wgen.column((x / VOXEL) as i32, (z / VOXEL) as i32);
        let mut w = [0f32; 8];
        let rock = c.steep.max(crate::noise::smoothstep(0.85, 1.2, c.s));
        w[crate::textures::layer_of(c.top) as usize] += 1.0 - rock;
        w[2] += rock;
        pos.push([x, h, z]);
        nrm.push(normal.to_array());
        col.push([w[0], w[1], w[2], w[3]]);
        uv0.push([w[4], w[5]]);
        uv1.push([w[6], w[7]]);
    };
    for j in 0..n {
        for i in 0..n {
            push(x0 + i as f32 * step, z0 + j as f32 * step, 0.0, &mut pos, &mut nrm, &mut col, &mut uv0, &mut uv1);
        }
    }
    let mut idx: Vec<u32> = Vec::new();
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (j * n + i) as u32;
            let b = a + 1;
            let c = a + n as u32;
            let d = c + 1;
            idx.extend([a, c, b, b, c, d]);
        }
    }
    // skirt: border ring pushed down to hide cracks against neighbours / voxel chunks
    let border: Vec<(usize, usize)> = (0..n)
        .map(|i| (i, 0))
        .chain((0..n).map(|j| (n - 1, j)))
        .chain((0..n).rev().map(|i| (i, n - 1)))
        .chain((0..n).rev().map(|j| (0, j)))
        .collect();
    let base = pos.len() as u32;
    for &(i, j) in &border {
        let v = j * n + i;
        let [x, y, z] = pos[v];
        pos.push([x, y - 3.0, z]);
        nrm.push(nrm[v]);
        col.push(col[v]);
        uv0.push(uv0[v]);
        uv1.push(uv1[v]);
    }
    for k in 0..border.len() - 1 {
        let (a, b) = ((border[k].1 * n + border[k].0) as u32, (border[k + 1].1 * n + border[k + 1].0) as u32);
        let (c, d) = (base + k as u32, base + k as u32 + 1);
        idx.extend([a, b, c, b, d, c, a, c, b, b, c, d]);
    }
    // drawn only: nothing reads a far tile back, so its data leaves main memory once on the
    // GPU (16384 tiles on the great mountain kept ~0.5 GB of copies)
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv1)
        .with_inserted_indices(Indices::U32(idx))
}

/// Flat lake surface for a tile, if the tile has ground below the lake level.
pub fn tile_lake(wgen: &Gen, tx: i32, tz: i32) -> Option<Mesh> {
    let (x0, z0) = (tx as f32 * TILE, tz as f32 * TILE);
    let mut wet = false;
    let mut z = z0;
    while z <= z0 + TILE && !wet {
        let mut x = x0;
        while x <= x0 + TILE {
            if wgen.height(x, z) < wgen.lake_level - 0.1 {
                wet = true;
                break;
            }
            x += 2.0;
        }
        z += 2.0;
    }
    if !wet {
        return None;
    }
    let y = wgen.lake_level - 0.02;
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[x0, y, z0], [x0 + TILE, y, z0], [x0 + TILE, y, z0 + TILE], [x0, y, z0 + TILE]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 4])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.8f32, 0.0, 0.0, 1.0]; 4])
            .with_inserted_indices(Indices::U32(vec![0, 3, 2, 0, 2, 1])),
    )
}

/// Debug A/B for shots: `WP_HIDE=terrain,building,roof` skips spawning those chunk meshes.
fn debug_hidden(slot: usize) -> bool {
    debug_hide(match slot { 0 => "terrain", 1 => "building", _ => "roof" })
}

/// `WP_HIDE` names: terrain, building, roof (chunk meshes), lod (coarse LOD tiles).
fn debug_hide(name: &str) -> bool {
    static HIDE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let h = HIDE.get_or_init(|| std::env::var("WP_HIDE").unwrap_or_default());
    !h.is_empty() && h.split(',').any(|t| t.trim() == name)
}
