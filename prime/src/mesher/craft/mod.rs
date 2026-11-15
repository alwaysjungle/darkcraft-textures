//! Craft terrain mesher (round C3): with a craft medium on, the voxel terrain itself is built as a
//! handmade diorama, seamlessly, as it is sculpted and painted.
//! - Strata: the solid is sliced into sheets `step` m apart (map-wide). Each sheet is `boards`
//!   corrugated boards (scale contract 1 real mm = 1 game cm: a 4-5 mm board is 4-5 cm), every cut
//!   edge shows two liners and a fluted core as real geometry near the camera (cavities recessed,
//!   the core a sine wave whose flute direction turns board to board), a deterministic torn
//!   profile, a slight overhang and board-to-board stagger.
//! - Skin: the exposed top of a sheet carries one felt piece per painted craft material (real
//!   thickness, rolled edges, pillowing; a groove where two pieces meet); bare board or paper where
//!   painted so.
//! - Decay (0..1 per 0.5 m column, `craft.decay`): moth holes through the felt onto the board,
//!   sagging water-warped edges, delaminated plies, charred curled edges, mould and tide lines.
//! - LOD: chunk sub-grid 0.125 / 0.25 / 0.5 m by distance; the flute cavities fade out by facet
//!   error (about 6 m), past that the board faces carry the same liner/flute pattern from the shader
//!   (voxel.wesl `craft_strata`), which also colours the near geometry so the two agree.
//! Inert unless a craft medium is on: `snap` returns None and the semi-real mesher runs unchanged.
//! Map data: `<map>/craft.json` (step, regions, paint, decay, pieces), written by api.rs.
pub mod api;
mod strata;
pub mod tex;

pub use strata::terrain;

use crate::voxel::{CS, VOXEL};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, RwLock};

/// What a craft material's top is: a felt piece, bare board, or a paper skin.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skin {
    Felt,
    Board,
    Paper,
}

pub struct CMat {
    pub name: &'static str,
    pub skin: Skin,
    /// the medium's texture layer whose grain the tint keeps (craft.json: 1 felt, 2 cardboard, 3 paper)
    pub layer: u8,
    pub srgb: [f32; 3],
}

/// The craft materials (`craft.paint {mat}` takes a name or an id); id 0 = unpainted.
pub const PALETTE: [CMat; 16] = [
    CMat { name: "none", skin: Skin::Board, layer: 2, srgb: [0.64, 0.48, 0.31] },
    CMat { name: "felt_moss", skin: Skin::Felt, layer: 1, srgb: [0.36, 0.47, 0.13] },
    CMat { name: "felt_olive", skin: Skin::Felt, layer: 1, srgb: [0.60, 0.56, 0.17] },
    CMat { name: "felt_orange", skin: Skin::Felt, layer: 1, srgb: [0.84, 0.37, 0.09] },
    CMat { name: "felt_rust", skin: Skin::Felt, layer: 1, srgb: [0.52, 0.15, 0.06] },
    CMat { name: "felt_ochre", skin: Skin::Felt, layer: 1, srgb: [0.84, 0.60, 0.15] },
    CMat { name: "felt_path", skin: Skin::Felt, layer: 1, srgb: [0.67, 0.63, 0.55] },
    CMat { name: "felt_cream", skin: Skin::Felt, layer: 1, srgb: [0.88, 0.84, 0.74] },
    CMat { name: "felt_charcoal", skin: Skin::Felt, layer: 1, srgb: [0.17, 0.16, 0.15] },
    CMat { name: "felt_mildew", skin: Skin::Felt, layer: 1, srgb: [0.44, 0.46, 0.39] },
    CMat { name: "kraft", skin: Skin::Board, layer: 2, srgb: [0.64, 0.48, 0.31] },
    CMat { name: "chipboard", skin: Skin::Board, layer: 2, srgb: [0.50, 0.48, 0.45] },
    CMat { name: "paper_white", skin: Skin::Paper, layer: 3, srgb: [0.90, 0.88, 0.82] },
    CMat { name: "paper_kraft", skin: Skin::Paper, layer: 3, srgb: [0.78, 0.66, 0.47] },
    CMat { name: "burlap", skin: Skin::Felt, layer: 1, srgb: [0.58, 0.48, 0.33] },
    CMat { name: "felt_red", skin: Skin::Felt, layer: 1, srgb: [0.62, 0.10, 0.07] },
];

pub fn mat_id(name: &str) -> Option<u8> {
    PALETTE.iter().position(|m| m.name == name).map(|i| i as u8).or_else(|| name.parse::<u8>().ok().filter(|&i| (i as usize) < PALETTE.len()))
}

/// The craft material an unpainted column shows, from its terrain voxel material.
pub fn default_skin(mat: u8) -> u8 {
    match mat {
        1 => 1,
        2 => 5,
        3 => 10,
        4 => 6,
        5 => 4,
        6 => 7,
        7 => 11,
        8 => 2,
        _ => 10,
    }
}

/// A strata look for a rectangle of the map (the last region holding a point wins; `base` elsewhere).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Region {
    /// [x0, z0, x1, z1] in world metres (None: the map-wide base)
    pub rect: Option<[f32; 4]>,
    /// torn-edge roughness 0..1
    pub tear: f32,
    /// how far each sheet sticks out past the solid (m)
    pub overhang: f32,
    /// board-to-board in/out offset inside a sheet (m)
    pub stagger: f32,
    /// boards per sheet
    pub boards: u32,
    /// board material: "kraft" or "chipboard" (or any palette name)
    pub board: String,
    /// felt inset from the sheet edge (m)
    pub felt_inset: f32,
    /// droop of the sheet edges at full decay (m)
    pub sag: f32,
    /// face mode: "strata" (stacked boards: liners and fluted cores at every sheet edge) or
    /// "panel" (vertical corrugated panels: flutes, peeled liner patches, glued seams, cut top edge)
    /// or "auto" (panel where a face rises at least `auto_h` within one column, strata elsewhere)
    pub face: String,
    /// panel flute pitch (m), panel width along the face (m), peeled-liner share at decay 0
    pub pitch: f32,
    pub panel_w: f32,
    pub peel: f32,
    /// `auto` faces: a face rising at least this much (m) within one column is cut as a panel
    /// wrap; lower or gentler faces stay strata
    pub auto_h: f32,
}

impl Default for Region {
    fn default() -> Self {
        Region { rect: None, tear: 0.5, overhang: 0.02, stagger: 0.01, boards: 4, board: "kraft".into(), felt_inset: 0.03, sag: 0.08, face: "strata".into(), pitch: 0.11, panel_w: 1.4, peel: 0.3, auto_h: 0.9 }
    }
}

/// A placed piece (`craft.place` / `craft.scatter`): on real ground, aligned to its normal.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Piece {
    pub kind: String,
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub seed: u32,
    pub s: f32,
    /// the builder's params (craft.kinds), yaw and tilt (degrees) and a decay override (else the
    /// decay field under the piece)
    #[serde(default)]
    pub params: serde_json::Value,
    #[serde(default)]
    pub yaw: f32,
    #[serde(default)]
    pub tilt: f32,
    #[serde(default)]
    pub decay: Option<f32>,
}

/// `<map>/craft.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CraftMap {
    pub about: String,
    /// strata step (m): one sheet of `boards` boards per step
    pub step: f32,
    pub base: Region,
    pub regions: Vec<Region>,
    /// [cell x, cell z, material id] (cells are the 0.5 m voxel columns)
    pub paint: Vec<[i32; 3]>,
    /// [cell x, cell z, decay 0..255]
    pub decay: Vec<[i32; 3]>,
    /// runs along x, [x0, z, length, value]: what `save` writes (cells above are read too)
    pub paint_runs: Vec<[i32; 4]>,
    pub decay_runs: Vec<[i32; 4]>,
    pub pieces: Vec<Piece>,
    /// craft.water fills (their params), filled again on load
    pub water: Vec<serde_json::Value>,
}

impl Default for CraftMap {
    fn default() -> Self {
        CraftMap {
            about: "craft terrain (C3, src/mesher/craft): strata step, regions, painted craft materials, decay field, placed pieces".into(),
            step: 0.2,
            base: Region::default(),
            regions: Vec::new(),
            paint: Vec::new(),
            decay: Vec::new(),
            paint_runs: Vec::new(),
            decay_runs: Vec::new(),
            pieces: Vec::new(),
            water: Vec::new(),
        }
    }
}

/// The live craft data of the open map (`paint`/`decay` hold the cells; `map.paint/decay` are
/// filled only when saving).
pub struct State {
    pub map: CraftMap,
    pub paint: HashMap<(i32, i32), u8>,
    pub decay: HashMap<(i32, i32), u8>,
}

static STATE: RwLock<Option<State>> = RwLock::new(None);
static CAM: Mutex<Vec3> = Mutex::new(Vec3::ZERO);
/// per meshed chunk: the camera it was meshed for and its sub-grid level
static MESHED: Mutex<Option<HashMap<IVec3, (Vec3, u8)>>> = Mutex::new(None);

/// The craft terrain mesher runs: a craft medium is on (and `WP_CRAFT_TERRAIN` is not 0).
pub fn on() -> bool {
    crate::medium::active().is_some() && crate::medium::name().starts_with("craft") && !std::env::var("WP_CRAFT_TERRAIN").is_ok_and(|v| v == "0")
}

pub fn path() -> String {
    format!("{}/craft.json", crate::level_dir())
}

fn load() -> State {
    let map: CraftMap = std::fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).map_err(|e| eprintln!("CRAFT3 craft.json: {e}")).ok())
        .unwrap_or_default();
    let cells = |c: &[[i32; 3]], r: &[[i32; 4]]| -> HashMap<(i32, i32), u8> {
        let mut m: HashMap<(i32, i32), u8> = c.iter().filter(|c| c[2] > 0).map(|c| ((c[0], c[1]), c[2].clamp(0, 255) as u8)).collect();
        for r in r.iter().filter(|r| r[3] > 0) {
            for i in 0..r[2].clamp(0, 1 << 16) {
                m.insert((r[0] + i, r[1]), r[3].clamp(0, 255) as u8);
            }
        }
        m
    };
    let (paint, decay) = (cells(&map.paint, &map.paint_runs), cells(&map.decay, &map.decay_runs));
    State { map: CraftMap { paint: Vec::new(), decay: Vec::new(), paint_runs: Vec::new(), decay_runs: Vec::new(), ..map }, paint, decay }
}

fn ensure() {
    let need = STATE.read().map(|s| s.is_none()).unwrap_or(true);
    if need {
        let s = load();
        if let Ok(mut g) = STATE.write() {
            if g.is_none() {
                *g = Some(s);
            }
        }
    }
}

pub fn read<R>(f: impl FnOnce(&State) -> R) -> R {
    ensure();
    let g = STATE.read().unwrap();
    f(g.as_ref().unwrap())
}

pub fn write<R>(f: impl FnOnce(&mut State) -> R) -> R {
    ensure();
    let mut g = STATE.write().unwrap();
    f(g.as_mut().unwrap())
}

/// Cells as runs along x ([x0, z, length, value]), sorted: deterministic and small.
fn runs(m: &HashMap<(i32, i32), u8>) -> Vec<[i32; 4]> {
    let mut v: Vec<(i32, i32, u8)> = m.iter().map(|(&(x, z), &d)| (z, x, d)).collect();
    v.sort_unstable();
    let mut out: Vec<[i32; 4]> = Vec::new();
    for (z, x, d) in v {
        if let Some(r) = out.last_mut() {
            if r[1] == z && r[0] + r[2] == x && r[3] == d as i32 {
                r[2] += 1;
                continue;
            }
        }
        out.push([x, z, 1, d as i32]);
    }
    out
}

/// Writes `<map>/craft.json` (deterministic: cells sorted).
pub fn save(st: &State) -> Result<String, String> {
    let mut m = st.map.clone();
    m.paint_runs = runs(&st.paint);
    m.decay_runs = runs(&st.decay);
    let p = path();
    let s = serde_json::to_string(&m).map_err(|e| e.to_string())?;
    std::fs::write(&p, s).map_err(|e| format!("{p}: {e}"))?;
    Ok(p)
}

/// How many of `map.pieces` are spawned in this boot (a prefix), a full respawn request (undo,
/// redo, clear) and whether the water fills have run.
static PIECES_UP: Mutex<usize> = Mutex::new(0);
static PIECES_RESET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WATER_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WATER_TRIES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The root of a spawned terrain piece (despawned on undo, redo and clear).
#[derive(Component)]
pub struct TerrainPiece;

/// The piece sync has work: a craft terrain boot with pieces not up yet, a respawn or water to fill.
pub fn pieces_pending() -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    on() && (PIECES_RESET.load(Relaxed) || !WATER_DONE.load(Relaxed) || read(|st| st.map.pieces.len()) != *PIECES_UP.lock().unwrap())
}

/// Update, only while `pieces_pending`: queues the piece sync (spawn the placed pieces, fill the
/// water) as a command, so the schedule holds no exclusive system (a plain boot reads one flag).
pub fn pieces_sync(mut commands: Commands) {
    commands.queue(|world: &mut World| {
        if let Err(e) = api::sync_pieces(world) {
            warn!("craft pieces: {e}");
        }
    });
}

/// The decay (0..1) at a world point: placed pieces read it as their `decay` (C1's craft.piece
/// through api.rs sync_pieces).
pub fn decay_at(x: f32, z: f32) -> f32 {
    let c = ((x / VOXEL).floor() as i32, (z / VOXEL).floor() as i32);
    read(|st| st.decay.get(&c).copied().unwrap_or(0) as f32 / 255.0)
}

/// Resolved strata parameters of a region.
#[derive(Clone, Debug)]
pub struct Rp {
    pub rect: [f32; 4],
    pub tear: f32,
    pub overhang: f32,
    pub stagger: f32,
    pub boards: u32,
    pub board: u8,
    pub inset: f32,
    pub sag: f32,
    /// 0 strata, 1 panel, 2 auto
    pub face: u8,
    pub pitch: f32,
    pub panel_w: f32,
    pub peel: f32,
    pub auto_h: f32,
}

fn rp(r: &Region) -> Rp {
    Rp {
        rect: r.rect.unwrap_or([-1e9, -1e9, 1e9, 1e9]),
        tear: r.tear.clamp(0.0, 1.0),
        overhang: r.overhang.clamp(-0.05, 0.05),
        stagger: r.stagger.clamp(0.0, 0.03),
        boards: r.boards.clamp(1, 12),
        board: mat_id(&r.board).unwrap_or(10),
        inset: r.felt_inset.clamp(0.0, 0.3),
        sag: r.sag.clamp(0.0, 0.3),
        face: match r.face.as_str() {
            "panel" => 1,
            "auto" => 2,
            _ => 0,
        },
        pitch: r.pitch.clamp(0.04, 0.4),
        panel_w: r.panel_w.clamp(0.3, 6.0),
        peel: r.peel.clamp(0.0, 1.0),
        auto_h: r.auto_h.clamp(0.2, 30.0),
    }
}

/// What the craft mesher reads of one chunk (copied on the main thread, meshed on a worker).
pub struct Snap {
    pub step: f32,
    /// camera (world) the chunk is meshed for: near detail is placed round it
    pub cam: Vec3,
    /// sub-cells per voxel: 4, 2 or 1 (0.125 / 0.25 / 0.5 m)
    pub sub: i32,
    /// columns -1..=CS+1 of the chunk, row-major in z: painted material (0 = none)
    pub paint: Vec<u8>,
    pub decay: Vec<f32>,
    pub any_decay: bool,
    pub base: Rp,
    pub regions: Vec<Rp>,
    /// column tops (world m) for columns -2..=CS+2, row-major in z, when a panel or auto face
    /// touches a chunk that has a surface (else empty): panel faces are cut on them
    pub tops: Vec<f32>,
}

impl Snap {
    pub fn region(&self, x: f32, z: f32) -> &Rp {
        self.regions.iter().rev().find(|r| x >= r.rect[0] && x <= r.rect[2] && z >= r.rect[1] && z <= r.rect[3]).unwrap_or(&self.base)
    }
}

/// Distance (m) from `cam` to chunk `key`'s box.
pub fn chunk_dist(key: IVec3, cam: Vec3) -> f32 {
    let lo = (key * CS).as_vec3() * VOXEL;
    let hi = lo + Vec3::splat(CS as f32 * VOXEL);
    (cam.clamp(lo, hi) - cam).length()
}

/// The sub-grid level for a chunk this far away: the 0.125 m cut keeps torn edges and felt rolls
/// round at walk distance; past 48 m a 0.25 m and past 120 m a 0.5 m grid stay under a pixel.
pub fn sub_for(d: f32) -> i32 {
    if d < 48.0 {
        4
    } else if d < 120.0 {
        2
    } else {
        1
    }
}

/// The craft snapshot of chunk `key`, or None when the craft terrain is off (K1).
pub fn snap(key: IVec3, w: &crate::voxel::World, pad: &[crate::voxel::Vox]) -> Option<Arc<Snap>> {
    if !on() {
        return None;
    }
    let cam = *CAM.lock().unwrap();
    let sub = sub_for(chunk_dist(key, cam));
    MESHED.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, (cam, sub as u8));
    let o = key * CS;
    let ov = o.as_vec3() * VOXEL;
    let span = CS as f32 * VOXEL;
    Some(read(|st| {
        let g = (CS + 3) as usize;
        let (mut paint, mut decay, mut any) = (vec![0u8; g * g], vec![0f32; g * g], false);
        for z in -1..=CS + 1 {
            for x in -1..=CS + 1 {
                let c = (o.x + x, o.z + z);
                let i = (x + 1) as usize + g * (z + 1) as usize;
                if let Some(&p) = st.paint.get(&c).filter(|&&p| (p as usize) < PALETTE.len()) {
                    paint[i] = p;
                }
                if let Some(&d) = st.decay.get(&c) {
                    decay[i] = d as f32 / 255.0;
                    any |= d > 0;
                }
            }
        }
        let (x0, z0, x1, z1) = (ov.x - 1.0, ov.z - 1.0, ov.x + span + 1.0, ov.z + span + 1.0);
        let regions: Vec<Rp> = st.map.regions.iter().filter(|r| r.rect.is_some_and(|q| q[0] <= x1 && q[2] >= x0 && q[1] <= z1 && q[3] >= z0)).map(rp).collect();
        let base = rp(&st.map.base);
        let faces = base.face > 0 || regions.iter().any(|r| r.face > 0);
        let tops = if faces && pad.iter().any(|x| x.solid()) && pad.iter().any(|x| !x.solid()) { col_tops(w, o) } else { Vec::new() };
        Arc::new(Snap { step: st.map.step.clamp(0.05, 2.0), cam, sub, paint, decay, any_decay: any, base, regions, tops })
    }))
}

/// Column tops (world m) round chunk origin `o`, columns -2..=CS+2 (row-major in z): the scan
/// starts mid-chunk and walks up through solid or down through air (at most 160 voxels).
fn col_tops(w: &crate::voxel::World, o: IVec3) -> Vec<f32> {
    use crate::voxel::{family, Family};
    let solid = |p: IVec3| {
        let v = w.get(p);
        family(v.mat) == Family::Terrain && v.solid()
    };
    let y0 = o.y + CS / 2;
    let mut out = Vec::with_capacity(((CS + 5) * (CS + 5)) as usize);
    for z in -2..=CS + 2 {
        for x in -2..=CS + 2 {
            let (i, k) = (o.x + x, o.z + z);
            let mut j = y0;
            let found = if solid(IVec3::new(i, j, k)) {
                while j < y0 + 160 && solid(IVec3::new(i, j + 1, k)) {
                    j += 1;
                }
                true
            } else {
                while j > y0 - 160 && !solid(IVec3::new(i, j, k)) {
                    j -= 1;
                }
                solid(IVec3::new(i, j, k))
            };
            if !found {
                out.push(j as f32 * VOXEL);
                continue;
            }
            let a = w.get(IVec3::new(i, j, k)).den as f32 / 255.0;
            let up = w.get(IVec3::new(i, j + 1, k));
            let b = if family(up.mat) == Family::Terrain { up.den as f32 / 255.0 } else { 0.0 };
            let t = if (a - b).abs() > 1e-4 { ((a - 0.5) / (a - b)).clamp(0.0, 1.0) } else { 0.5 };
            out.push((j as f32 + 0.5 + t) * VOXEL);
        }
    }
    out
}

/// Re-mesh the loaded chunks round these cells (a cell's change reaches 2 columns: the cubic).
pub fn dirty_cells(w: &mut crate::voxel::World, cells: &[(i32, i32)]) {
    let mut ks: HashSet<(i32, i32)> = HashSet::new();
    for &(x, z) in cells {
        for dz in [-2, 2] {
            for dx in [-2, 2] {
                ks.insert(((x + dx).div_euclid(CS), (z + dz).div_euclid(CS)));
            }
        }
        ks.insert((x.div_euclid(CS), z.div_euclid(CS)));
    }
    let keys: Vec<IVec3> = w.chunks.keys().filter(|k| ks.contains(&(k.x, k.z))).copied().collect();
    for k in keys {
        w.dirty.insert(k);
    }
}

pub fn dirty_all(w: &mut crate::voxel::World) {
    let keys: Vec<IVec3> = w.chunks.keys().copied().collect();
    for k in keys {
        w.dirty.insert(k);
    }
}

/// One undoable craft edit (state.rs Step.craft): cells (cell, old, new) and the map settings.
#[derive(Default, Clone)]
pub struct Diff {
    pub paint: Vec<((i32, i32), u8, u8)>,
    pub decay: Vec<((i32, i32), u8, u8)>,
    pub map: Option<(CraftMap, CraftMap)>,
    /// placed pieces (old, new): craft_kit.json is rewritten
    pub pieces: Option<(Vec<Piece>, Vec<Piece>)>,
}

/// Undo (redo = false) or redo a craft edit (main.rs step_history).
pub fn swap(d: &Diff, redo: bool, w: &mut crate::voxel::World) {
    let mut cells: Vec<(i32, i32)> = Vec::new();
    write(|st| {
        for (cs, map) in [(&d.paint, &mut st.paint), (&d.decay, &mut st.decay)] {
            for &(c, old, new) in cs.iter() {
                let v = if redo { new } else { old };
                if v == 0 {
                    map.remove(&c);
                } else {
                    map.insert(c, v);
                }
                cells.push(c);
            }
        }
        if let Some((old, new)) = &d.map {
            st.map = if redo { new.clone() } else { old.clone() };
        }
        if let Some((old, new)) = &d.pieces {
            st.map.pieces = if redo { new.clone() } else { old.clone() };
            let _ = api::write_kit(st);
            PIECES_RESET.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        let _ = save(st);
    });
    if d.map.is_some() {
        dirty_all(w);
    } else if d.pieces.is_none() {
        dirty_cells(w, &cells);
    }
}

/// Keeps the camera the near detail is placed round (Update; inert unless the craft terrain is on).
pub fn track_cam(cam: Query<&Transform, With<crate::state::CamRig>>) {
    if !on() {
        return;
    }
    if let Ok(t) = cam.single() {
        *CAM.lock().unwrap() = t.translation;
    }
}

/// The medium switched (all chunks re-mesh), or the camera moved: near chunks re-mesh so the
/// flute detail follows it, far ones when their sub-grid level changes (a few a frame, nearest first).
pub fn refresh(mut vw: ResMut<crate::state::Vw>, mut last: Local<(bool, u32)>) {
    let now = on();
    if now != last.0 {
        last.0 = now;
        dirty_all(&mut vw.0);
        if let Some(m) = MESHED.lock().unwrap().as_mut() {
            m.clear();
        }
        return;
    }
    if !now {
        return;
    }
    last.1 = last.1.wrapping_add(1);
    if last.1 % 12 != 0 {
        return;
    }
    let cam = *CAM.lock().unwrap();
    let mut want: Vec<(f32, IVec3)> = Vec::new();
    if let Some(m) = MESHED.lock().unwrap().as_mut() {
        m.retain(|k, _| vw.0.chunks.contains_key(k));
        for (k, (c0, sub)) in m.iter() {
            let d = chunk_dist(*k, cam);
            if sub_for(d) as u8 != *sub || (d < 24.0 && c0.distance(cam) > 3.0) {
                want.push((d, *k));
            }
        }
    }
    want.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, k) in want.into_iter().take(4) {
        vw.0.dirty.insert(k);
    }
}
