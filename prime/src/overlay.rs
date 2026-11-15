//! Ruin overlays: EverAfter's ruin surface layers kept per voxel, undoable, saved with the level, drawn.
//!
//! * Store (`Overlays`): sparse per-voxel channels, u8 each - moss, soot, blood, water, frost, rot, algae,
//!   plus the damage mask moss / rot creep from. Keyed by World Planner voxel index (= EverAfter grid index,
//!   see `ruin_bridge`), held per 32-voxel chunk. Decals are polylines in WP metres (hairline cracks, drips,
//!   blood drips); a Flood op also keeps a tide record (kind `TIDE`: centre + waterline, radius) so the
//!   shader can draw crisp sub-voxel tide lines.
//! * Undo: `state::Step::overlay` holds an `ODiff` (old/new per voxel + decals added); `swap` queues it.
//! * Save: `level/overlays.bin` (F5 / F9, `save` / `load`).
//! * Render: per chunk ONE shell mesh: the chunk's own surface triangles (terrain / building / roof meshes
//!   the streamer made, read back from `Assets<Mesh>`) near overlay voxels, pushed 1.2-4 cm out along the
//!   normal (moss clumps stand proud), per-vertex channel weights in COLOR (moss, soot, blood, water),
//!   UV_0 (frost, rot), UV_1 (algae, tide level); plus decal ribbons (COLOR.r < 0 marks a ribbon). Drawn
//!   alpha-blended by `shaders/overlay.wesl`, no shadows. Rebuilt when the chunk's overlays change or its
//!   chunk mesh is replaced (voxel edit, streaming reload).

use crate::state::ChunkEnts;
use crate::vmat::VoxelMaterial;
use crate::voxel::{CS, VOXEL};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use std::collections::{HashMap, HashSet};

pub const N: usize = 8;
pub const MOSS: usize = 0;
pub const SOOT: usize = 1;
pub const BLOOD: usize = 2;
pub const WATER: usize = 3;
pub const FROST: usize = 4;
pub const ROT: usize = 5;
pub const ALGAE: usize = 6;
/// damage mask (0 / 255): geometry ops mark it, Moss / Rot creep from it; not drawn
pub const DAMAGE: usize = 7;
/// decal kinds = `ea_ruin::DecalKind as u8` (0 hairline, 1 drip, 2 blood drip, ...); this one is ours
pub const TIDE: u8 = 200;
pub type Cell = [u8; N];

/// One decal polyline (WP metres). For `TIDE`: pts[0] = (centre x, waterline y, centre z), width = radius.
#[derive(Clone, Debug, PartialEq)]
pub struct Decal {
    pub kind: u8,
    pub pts: Vec<Vec3>,
    pub normal: Vec3,
    pub width: f32,
}

/// Overlay part of an undo step: per voxel (old, new) and the decals the step added (with their ids).
#[derive(Clone, Default, Debug)]
pub struct ODiff {
    pub cells: Vec<(IVec3, Cell, Cell)>,
    pub decals: Vec<(u32, Decal)>,
    /// decals the step removed (clean brush), with their ids: undo puts them back
    pub removed: Vec<(u32, Decal)>,
}

impl ODiff {
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.decals.is_empty() && self.removed.is_empty()
    }
    pub fn len(&self) -> usize {
        self.cells.len() + self.decals.len() + self.removed.len()
    }
    /// Middle of what the diff touched (metres).
    pub fn center(&self) -> Option<Vec3> {
        let n = self.len();
        if n == 0 {
            return None;
        }
        let s = self.cells.iter().map(|c| (c.0.as_vec3() + 0.5) * VOXEL).sum::<Vec3>() + self.decals.iter().chain(&self.removed).filter_map(|d| d.1.pts.first().copied()).sum::<Vec3>();
        Some(s / n as f32)
    }
}

fn ckey(iv: IVec3) -> IVec3 {
    iv.div_euclid(IVec3::splat(CS))
}

fn decal_key(d: &Decal) -> IVec3 {
    ckey((d.pts.first().copied().unwrap_or(Vec3::ZERO) / VOXEL).floor().as_ivec3())
}

#[derive(Resource, Default)]
pub struct Overlays {
    chunks: HashMap<IVec3, HashMap<IVec3, Cell>>,
    decals: HashMap<u32, Decal>,
    next_id: u32,
    /// chunks whose shell must be rebuilt
    pub dirty: HashSet<IVec3>,
    /// props waiting for `PropAssets` (debris of the startup demo)
    pub pending: Vec<(u8, Vec3, f32)>,
}

impl Overlays {
    pub fn get(&self, iv: IVec3) -> Cell {
        self.chunks.get(&ckey(iv)).and_then(|c| c.get(&iv)).copied().unwrap_or([0; N])
    }

    pub fn set(&mut self, iv: IVec3, v: Cell) {
        let k = ckey(iv);
        if v == [0; N] {
            if let Some(c) = self.chunks.get_mut(&k) {
                c.remove(&iv);
                if c.is_empty() {
                    self.chunks.remove(&k);
                }
            }
        } else {
            self.chunks.entry(k).or_default().insert(iv, v);
        }
        // shell vertices sample +-2 voxels: neighbours across a chunk border rebuild too
        let (lo, hi) = (ckey(iv - IVec3::splat(2)), ckey(iv + IVec3::splat(2)));
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    self.dirty.insert(IVec3::new(x, y, z));
                }
            }
        }
    }

    /// Stored cells inside the voxel box [lo, hi).
    pub fn cells_in(&self, lo: IVec3, hi: IVec3) -> Vec<(IVec3, Cell)> {
        let (a, b) = (ckey(lo), ckey(hi - IVec3::ONE));
        let mut v = vec![];
        for z in a.z..=b.z {
            for y in a.y..=b.y {
                for x in a.x..=b.x {
                    if let Some(c) = self.chunks.get(&IVec3::new(x, y, z)) {
                        v.extend(c.iter().filter(|(p, _)| p.cmpge(lo).all() && p.cmplt(hi).all()).map(|(p, c)| (*p, *c)));
                    }
                }
            }
        }
        v
    }

    pub fn cell_count(&self) -> usize {
        self.chunks.values().map(|c| c.len()).sum()
    }

    pub fn decal_count(&self) -> usize {
        self.decals.len()
    }

    /// Anything a shell of chunk `k` would draw (cells in it or its neighbours, or decals in it)?
    pub fn near(&self, k: IVec3) -> bool {
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1 {
                    if self.chunks.contains_key(&(k + IVec3::new(x, y, z))) {
                        return true;
                    }
                }
            }
        }
        self.decals.values().any(|d| decal_key(d) == k)
    }

    pub fn add_decal(&mut self, d: Decal) -> u32 {
        self.next_id += 1;
        let id = self.next_id;
        self.insert_decal(id, d);
        id
    }

    fn insert_decal(&mut self, id: u32, d: Decal) {
        self.mark_decal(&d);
        self.next_id = self.next_id.max(id);
        self.decals.insert(id, d);
    }

    fn mark_decal(&mut self, d: &Decal) {
        if d.kind == TIDE {
            // a tide record covers a radius: every chunk column it reaches
            let (c, r) = (d.pts[0], d.width + 1.0);
            let (lo, hi) = (ckey(((c - Vec3::new(r, 30.0, r)) / VOXEL).floor().as_ivec3()), ckey(((c + Vec3::new(r, 3.0, r)) / VOXEL).floor().as_ivec3()));
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        self.dirty.insert(IVec3::new(x, y, z));
                    }
                }
            }
        } else {
            self.dirty.insert(decal_key(d));
        }
    }

    /// Undo (`redo` false: old values, decals removed) or redo (new values, decals back) one diff.
    pub fn apply(&mut self, d: &ODiff, redo: bool) {
        if redo {
            for (iv, _, new) in &d.cells {
                self.set(*iv, *new);
            }
            for (id, dc) in &d.decals {
                self.insert_decal(*id, dc.clone());
            }
            for (id, _) in &d.removed {
                if let Some(dc) = self.decals.remove(id) {
                    self.mark_decal(&dc);
                }
            }
        } else {
            for (id, dc) in d.removed.iter().rev() {
                self.insert_decal(*id, dc.clone());
            }
            for (iv, old, _) in d.cells.iter().rev() {
                self.set(*iv, *old);
            }
            for (id, _) in &d.decals {
                if let Some(dc) = self.decals.remove(id) {
                    self.mark_decal(&dc);
                }
            }
        }
    }

    /// Writes `new` values (per cell) and returns what changed as a diff.
    pub fn write(&mut self, cells: HashMap<IVec3, Cell>, decals: Vec<Decal>) -> ODiff {
        let mut d = ODiff::default();
        let mut keys: Vec<IVec3> = cells.keys().copied().collect();
        keys.sort_unstable_by_key(|k| (k.x, k.y, k.z));
        for iv in keys {
            let (old, new) = (self.get(iv), cells[&iv]);
            if old != new {
                self.set(iv, new);
                d.cells.push((iv, old, new));
            }
        }
        for dc in decals {
            let id = self.add_decal(dc.clone());
            d.decals.push((id, dc));
        }
        d
    }

    /// Clean brush (RMB with an overlay tool): fades `chans` to 0 inside the sphere (soft outer 30 %) and removes
    /// decals of `kinds` with a point inside it. Returns the undo diff (cells old/new + removed decals).
    pub fn clean(&mut self, chans: &[usize], kinds: &[u8], at: Vec3, r: f32) -> ODiff {
        let lo = ((at - Vec3::splat(r)) / VOXEL).floor().as_ivec3();
        let hi = ((at + Vec3::splat(r)) / VOXEL).ceil().as_ivec3() + IVec3::ONE;
        let mut cells = HashMap::new();
        for (iv, c) in self.cells_in(lo, hi) {
            let f = ((((iv.as_vec3() + 0.5) * VOXEL).distance(at) - 0.7 * r) / (0.3 * r)).clamp(0.0, 1.0);
            let mut n = c;
            for &ch in chans {
                n[ch] = (n[ch] as f32 * f) as u8;
            }
            if n != c {
                cells.insert(iv, n);
            }
        }
        let mut d = self.write(cells, vec![]);
        let mut ids: Vec<u32> = self.decals.iter().filter(|(_, dc)| kinds.contains(&dc.kind) && dc.pts.iter().any(|p| p.distance(at) <= r)).map(|(id, _)| *id).collect();
        ids.sort_unstable();
        for id in ids {
            if let Some(dc) = self.decals.remove(&id) {
                self.mark_decal(&dc);
                d.removed.push((id, dc));
            }
        }
        d
    }

    fn tides(&self) -> Vec<(Vec3, f32)> {
        self.decals.values().filter(|d| d.kind == TIDE).map(|d| (d.pts[0], d.width)).collect()
    }

    // ------------------------------------------------------------ save / load (level/overlays.bin)

    pub fn save(&self, path: &str) -> std::io::Result<String> {
        let mut b: Vec<u8> = b"WPOV".to_vec();
        let u32b = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
        let f32b = |b: &mut Vec<u8>, v: f32| b.extend_from_slice(&v.to_le_bytes());
        u32b(&mut b, 1);
        u32b(&mut b, N as u32);
        let mut cells: Vec<(IVec3, Cell)> = self.chunks.values().flat_map(|c| c.iter().map(|(p, v)| (*p, *v))).collect();
        cells.sort_unstable_by_key(|c| (c.0.x, c.0.y, c.0.z));
        u32b(&mut b, cells.len() as u32);
        for (p, v) in &cells {
            for c in [p.x, p.y, p.z] {
                b.extend_from_slice(&c.to_le_bytes());
            }
            b.extend_from_slice(v);
        }
        let mut ds: Vec<(&u32, &Decal)> = self.decals.iter().collect();
        ds.sort_unstable_by_key(|d| *d.0);
        u32b(&mut b, ds.len() as u32);
        for (id, d) in ds {
            u32b(&mut b, *id);
            b.push(d.kind);
            f32b(&mut b, d.width);
            for c in d.normal.to_array() {
                f32b(&mut b, c);
            }
            u32b(&mut b, d.pts.len() as u32);
            for p in &d.pts {
                for c in p.to_array() {
                    f32b(&mut b, c);
                }
            }
        }
        std::fs::write(path, &b)?;
        Ok(format!("{} overlay cells, {} decals", cells.len(), self.decals.len()))
    }

    /// Replaces the store with a saved one (old and new chunks rebuild their shells).
    pub fn load(&mut self, path: &str) -> std::io::Result<String> {
        let b = std::fs::read(path)?;
        let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "bad overlay file");
        let mut i = 0usize;
        let mut take = |n: usize| -> Result<&[u8], std::io::Error> {
            let s = b.get(i..i + n).ok_or_else(bad)?;
            i += n;
            Ok(s)
        };
        if take(4)? != b"WPOV" {
            return Err(bad());
        }
        let rd_u32 = |s: &[u8]| u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let _ver = rd_u32(take(4)?);
        let nch = rd_u32(take(4)?) as usize;
        let mut fresh = Overlays::default();
        let ncell = rd_u32(take(4)?) as usize;
        for _ in 0..ncell {
            let s = take(12)?;
            let p = IVec3::new(i32::from_le_bytes(s[0..4].try_into().unwrap()), i32::from_le_bytes(s[4..8].try_into().unwrap()), i32::from_le_bytes(s[8..12].try_into().unwrap()));
            let raw = take(nch)?;
            let mut v = [0u8; N];
            for (k, x) in raw.iter().take(N).enumerate() {
                v[k] = *x;
            }
            fresh.chunks.entry(ckey(p)).or_default().insert(p, v);
        }
        let rd_f32 = |s: &[u8]| f32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let nd = rd_u32(take(4)?) as usize;
        for _ in 0..nd {
            let id = rd_u32(take(4)?);
            let kind = take(1)?[0];
            let width = rd_f32(take(4)?);
            let s = take(12)?;
            let normal = Vec3::new(rd_f32(&s[0..4]), rd_f32(&s[4..8]), rd_f32(&s[8..12]));
            let np = rd_u32(take(4)?) as usize;
            let mut pts = Vec::with_capacity(np.min(4096));
            for _ in 0..np {
                let s = take(12)?;
                pts.push(Vec3::new(rd_f32(&s[0..4]), rd_f32(&s[4..8]), rd_f32(&s[8..12])));
            }
            if !pts.is_empty() {
                fresh.next_id = fresh.next_id.max(id);
                fresh.decals.insert(id, Decal { kind, pts, normal, width });
            }
        }
        let mut dirty: HashSet<IVec3> = std::mem::take(&mut self.dirty);
        dirty.extend(self.chunks.keys().flat_map(|k| neighbours(*k)));
        dirty.extend(fresh.chunks.keys().flat_map(|k| neighbours(*k)));
        let old_decals: Vec<Decal> = self.decals.values().cloned().collect();
        let new_decals: Vec<Decal> = fresh.decals.values().cloned().collect();
        let msg = format!("{} overlay cells, {} decals", fresh.cell_count(), fresh.decals.len());
        fresh.pending = std::mem::take(&mut self.pending);
        *self = fresh;
        self.dirty = dirty;
        for d in old_decals.iter().chain(&new_decals) {
            self.mark_decal(d);
        }
        Ok(msg)
    }
}

impl Overlays {
    /// F9: the saved overlays, or an empty store when the level has none (status-line text).
    pub fn load_or_clear(&mut self, path: &str) -> String {
        match self.load(path) {
            Ok(m) => format!(", {m}"),
            Err(_) => {
                let mut dirty: HashSet<IVec3> = std::mem::take(&mut self.dirty);
                dirty.extend(self.chunks.keys().flat_map(|k| neighbours(*k)));
                let old: Vec<Decal> = self.decals.values().cloned().collect();
                let pending = std::mem::take(&mut self.pending);
                *self = Overlays { dirty, pending, ..Default::default() };
                for d in &old {
                    self.mark_decal(d);
                }
                ", no overlays".into()
            }
        }
    }
}

fn neighbours(k: IVec3) -> impl Iterator<Item = IVec3> {
    (0..27).map(move |i| k + IVec3::new(i % 3 - 1, (i / 3) % 3 - 1, i / 9 - 1))
}

/// Queues an undo (`redo` false) or redo of a step's overlay diff (applied when the commands flush).
pub fn swap(commands: &mut Commands, d: &ODiff, redo: bool) {
    if d.is_empty() {
        return;
    }
    let d = d.clone();
    commands.queue(move |w: &mut bevy::ecs::world::World| {
        if let Some(mut ov) = w.get_resource_mut::<Overlays>() {
            ov.apply(&d, redo);
        }
    });
}

// ------------------------------------------------------------ shell meshes

/// Padding (voxels) of the dense sample grid around a chunk.
const PADV: i32 = 3;
const GN: i32 = CS + 2 * PADV;

/// Dense copy of the overlay cells around one chunk (fast per-vertex sampling).
struct Grid {
    o: IVec3,
    v: Vec<Cell>,
    any: Vec<u8>,
    lo: IVec3,
    hi: IVec3,
}

fn grid(ov: &Overlays, k: IVec3) -> Option<Grid> {
    let o = k * CS - IVec3::splat(PADV);
    let n = (GN * GN * GN) as usize;
    let mut g = Grid { o, v: vec![[0; N]; n], any: vec![0; n], lo: IVec3::splat(i32::MAX), hi: IVec3::splat(i32::MIN) };
    let mut found = false;
    for c in neighbours(k) {
        let Some(m) = ov.chunks.get(&c) else { continue };
        for (p, v) in m {
            let l = *p - o;
            if l.cmplt(IVec3::ZERO).any() || l.cmpge(IVec3::splat(GN)).any() {
                continue;
            }
            let a = v[..DAMAGE].iter().copied().max().unwrap_or(0);
            if a == 0 {
                continue;
            }
            let i = (l.x + GN * (l.y + GN * l.z)) as usize;
            g.v[i] = *v;
            g.any[i] = a;
            g.lo = g.lo.min(l);
            g.hi = g.hi.max(l);
            found = true;
        }
    }
    found.then_some(g)
}

/// Channel weights (0..1) at a WP point: max over the 3x3x3 grid points around it of value x falloff.
fn sample(g: &Grid, p: Vec3) -> [f32; 7] {
    let gg = p / VOXEL - Vec3::splat(0.5) - g.o.as_vec3();
    let i = gg.round().as_ivec3();
    let mut out = [0f32; 7];
    if i.cmplt(g.lo - IVec3::splat(2)).any() || i.cmpgt(g.hi + IVec3::splat(2)).any() {
        return out;
    }
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let c = i + IVec3::new(dx, dy, dz);
                if c.cmplt(IVec3::ZERO).any() || c.cmpge(IVec3::splat(GN)).any() {
                    continue;
                }
                let idx = (c.x + GN * (c.y + GN * c.z)) as usize;
                if g.any[idx] == 0 {
                    continue;
                }
                let d = (gg - c.as_vec3()).length() / 1.9;
                let w = 1.0 - d * d;
                if w <= 0.0 {
                    continue;
                }
                for (ch, o) in out.iter_mut().enumerate() {
                    *o = o.max(g.v[idx][ch] as f32 / 255.0 * w);
                }
            }
        }
    }
    out
}

#[derive(Default)]
struct Shell {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv0: Vec<[f32; 2]>,
    uv1: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

/// Tide level (world y) at a point from the flood records, or far above when none covers it.
fn tide_at(tides: &[(Vec3, f32)], p: Vec3) -> f32 {
    tides.iter().filter(|(c, r)| Vec2::new(p.x - c.x, p.z - c.z).length() <= r + 0.75).map(|(c, _)| c.y).reduce(f32::max).unwrap_or(p.y + 50.0)
}

/// Shell + decal ribbons of chunk `k` from its chunk meshes (chunk-local positions).
fn build_shell(ov: &Overlays, k: IVec3, srcs: &[&Mesh]) -> Option<Mesh> {
    let origin = (k * CS).as_vec3() * VOXEL;
    let mut s = Shell::default();
    let tides = ov.tides();
    if let Some(g) = grid(ov, k) {
        for m in srcs {
            let (Ok(Some(VertexAttributeValues::Float32x3(p))), Ok(Some(VertexAttributeValues::Float32x3(n))), Ok(Some(ix))) =
                (m.try_attribute_option(Mesh::ATTRIBUTE_POSITION), m.try_attribute_option(Mesh::ATTRIBUTE_NORMAL), m.try_indices_option())
            else {
                continue;
            };
            let w: Vec<[f32; 7]> = p.iter().map(|lp| sample(&g, origin + Vec3::from(*lp))).collect();
            let tot = |a: &[f32; 7]| a.iter().fold(0f32, |m, x| m.max(*x));
            let ix: Vec<usize> = ix.iter().collect();
            let mut remap = vec![u32::MAX; p.len()];
            for t in ix.chunks_exact(3) {
                if t.iter().all(|&i| tot(&w[i]) < 0.02) {
                    continue;
                }
                for &i in t {
                    if remap[i] == u32::MAX {
                        remap[i] = s.pos.len() as u32;
                        let nn = Vec3::from(n[i]).normalize_or(Vec3::Y);
                        let a = w[i];
                        // moss clumps stand proud of the stone, rime a little
                        let off = 0.012 + 0.028 * (a[MOSS] * 2.5).min(1.0) + 0.006 * a[FROST];
                        let lp = Vec3::from(p[i]);
                        s.pos.push((lp + nn * off).to_array());
                        s.nrm.push(nn.to_array());
                        s.col.push([a[MOSS], a[SOOT], a[BLOOD], a[WATER]]);
                        s.uv0.push([a[FROST], a[ROT]]);
                        s.uv1.push([a[ALGAE], if a[WATER] > 0.0 { tide_at(&tides, origin + lp) } else { origin.y + lp.y + 50.0 }]);
                    }
                    s.idx.push(remap[i]);
                }
            }
        }
    }
    for d in ov.decals.values().filter(|d| d.kind != TIDE && decal_key(d) == k) {
        ribbon(d, origin, &mut s);
    }
    if s.idx.is_empty() {
        return None;
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, s.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, s.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, s.col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, s.uv0)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, s.uv1)
            .with_inserted_indices(Indices::U32(s.idx)),
    )
}

/// Thin ribbon along a decal polyline, 2 cm off the surface. COLOR = (-mode, along, across, 1):
/// mode 1 hairline crack, 2 drip stain, 3 blood drip.
fn ribbon(d: &Decal, origin: Vec3, s: &mut Shell) {
    let mode = match d.kind {
        0 | 10 => 1.0, // hairline, claw gouge
        1 => 2.0,
        2 => 3.0,
        _ => return,
    };
    if d.pts.len() < 2 {
        return;
    }
    let n = d.normal.normalize_or(Vec3::Y);
    let total: f32 = d.pts.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>().max(1e-4);
    let base = s.pos.len() as u32;
    let mut acc = 0.0;
    for (i, p) in d.pts.iter().enumerate() {
        let (a, b) = (d.pts[i.saturating_sub(1)], d.pts[(i + 1).min(d.pts.len() - 1)]);
        let t = (b - a).normalize_or(Vec3::Y);
        let side = n.cross(t).normalize_or(Vec3::X) * (d.width * 0.5).max(0.006);
        if i > 0 {
            acc += p.distance(d.pts[i - 1]);
        }
        let q = *p - origin + n * 0.02;
        for (sg, across) in [(-1.0f32, 0.0f32), (1.0, 1.0)] {
            s.pos.push((q + side * sg).to_array());
            s.nrm.push(n.to_array());
            s.col.push([-mode, acc / total, across, 1.0]);
            s.uv0.push([0.0, 0.0]);
            s.uv1.push([0.0, p.y + 50.0]);
        }
    }
    for i in 0..(d.pts.len() as u32 - 1) {
        let a = base + i * 2;
        s.idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
    }
}

// ------------------------------------------------------------ material + systems

pub type OverlayMaterial = ExtendedMaterial<StandardMaterial, OverlayExt>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct OverlayExt {
    /// x: moss coverage gain (EverAfter: 2.5)
    #[uniform(100)]
    pub params: Vec4,
}

impl MaterialExtension for OverlayExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://worldplanner/shaders/overlay.wesl".into()
    }
}

#[derive(Resource)]
pub struct OverlayMat(pub Handle<OverlayMaterial>);

/// Shell entity per chunk.
#[derive(Resource, Default)]
pub struct Shells(pub HashMap<IVec3, Entity>);

#[derive(Component)]
#[allow(dead_code)]
pub struct ShellOf(pub IVec3);

pub struct OverlayPlugin;

impl Plugin for OverlayPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shaders/overlay.wesl");
        app.add_plugins(MaterialPlugin::<OverlayMaterial>::default())
            .init_resource::<Overlays>()
            .init_resource::<Shells>()
            .add_systems(Startup, init_mat)
            .add_systems(Update, (spawn_pending, rebuild_shells).chain());
    }
}

fn init_mat(mut commands: Commands, mut mats: ResMut<Assets<OverlayMaterial>>) {
    let base = StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.9,
        reflectance: 0.3,
        cull_mode: None,
        // negative: shells sort before (under) water and other transparents; pipeline push ~2e-5 x distance
        depth_bias: -200.0,
        ..default()
    };
    commands.insert_resource(OverlayMat(mats.add(OverlayMaterial { base, extension: OverlayExt { params: Vec4::new(2.5, 0.0, 0.0, 0.0) } })));
}

/// Spawns props queued by the startup demo once the prop assets exist.
fn spawn_pending(mut ov: ResMut<Overlays>, pa: Option<Res<crate::props::PropAssets>>, mut commands: Commands) {
    if ov.pending.is_empty() {
        return;
    }
    let Some(pa) = pa else { return };
    for (k, p, y) in std::mem::take(&mut ov.pending) {
        crate::props::spawn(&mut commands, &pa, k, p, y);
    }
}

/// Rebuilds dirty chunk shells (overlay edits, re-meshed or reloaded chunks), a few per frame.
#[allow(clippy::too_many_arguments)]
fn rebuild_shells(
    mut ov: ResMut<Overlays>,
    ents: Res<ChunkEnts>,
    changed: Query<&Transform, (Changed<Mesh3d>, With<MeshMaterial3d<VoxelMaterial>>)>,
    mesh_q: Query<&Mesh3d>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shells: ResMut<Shells>,
    mat: Option<Res<OverlayMat>>,
    mut frame: Local<u32>,
    mut commands: Commands,
) {
    let Some(mat) = mat else { return };
    let span = CS as f32 * VOXEL;
    for t in &changed {
        let k = (t.translation / span).round().as_ivec3();
        if ov.near(k) {
            ov.dirty.insert(k);
        }
    }
    *frame += 1;
    if (*frame).is_multiple_of(60) {
        // chunks that streamed out take their shell with them
        let gone: Vec<IVec3> = shells.0.keys().filter(|k| !ents.0.get(*k).is_some_and(|s| s.iter().any(|e| e.is_some()))).copied().collect();
        for k in gone {
            if let Some(e) = shells.0.remove(&k) {
                commands.entity(e).despawn();
            }
        }
    }
    if ov.dirty.is_empty() {
        return;
    }
    let mut keys: Vec<IVec3> = ov.dirty.iter().copied().collect();
    keys.sort_unstable_by_key(|k| (k.x, k.y, k.z));
    for k in keys.into_iter().take(12) {
        ov.dirty.remove(&k);
        let handles: Vec<Handle<Mesh>> =
            ents.0.get(&k).map(|s| [s[0], s[1], s[3]].into_iter().flatten().filter_map(|e| mesh_q.get(e).ok().map(|m| m.0.clone())).collect()).unwrap_or_default();
        let shell = {
            let srcs: Vec<&Mesh> = handles.iter().filter_map(|h| meshes.get(h)).collect();
            if srcs.is_empty() { None } else { build_shell(&ov, k, &srcs) }
        };
        match (shell, shells.0.get(&k).copied()) {
            (Some(m), Some(e)) => {
                commands.entity(e).insert(Mesh3d(meshes.add(m)));
            }
            (Some(m), None) => {
                let origin = (k * CS).as_vec3() * VOXEL;
                let e = commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mat.0.clone()), Transform::from_translation(origin), NotShadowCaster, ShellOf(k))).id();
                shells.0.insert(k, e);
            }
            (None, Some(e)) => {
                commands.entity(e).despawn();
                shells.0.remove(&k);
            }
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_undo_redo_and_save_roundtrip() {
        let mut ov = Overlays::default();
        let mut cells = HashMap::new();
        cells.insert(IVec3::new(3, 40, -5), { let mut c = [0u8; N]; c[MOSS] = 200; c });
        cells.insert(IVec3::new(31, 40, 32), { let mut c = [0u8; N]; c[BLOOD] = 90; c[DAMAGE] = 255; c });
        let d = ov.write(cells, vec![Decal { kind: 0, pts: vec![Vec3::new(1.0, 20.0, -2.0), Vec3::new(1.0, 19.0, -2.0)], normal: Vec3::X, width: 0.02 }]);
        assert_eq!(d.cells.len(), 2);
        assert_eq!(ov.get(IVec3::new(3, 40, -5))[MOSS], 200);
        assert!(ov.dirty.contains(&IVec3::new(1, 1, 1)) && ov.dirty.contains(&IVec3::new(0, 1, -1)));
        let path = std::env::temp_dir().join("wp_overlay_test.bin");
        let path = path.to_str().unwrap();
        ov.save(path).unwrap();
        ov.apply(&d, false);
        assert_eq!(ov.cell_count(), 0);
        assert_eq!(ov.decal_count(), 0);
        ov.apply(&d, true);
        assert_eq!(ov.get(IVec3::new(31, 40, 32))[BLOOD], 90);
        let mut back = Overlays::default();
        back.load(path).unwrap();
        assert_eq!(back.cell_count(), 2);
        assert_eq!(back.decal_count(), 1);
        assert_eq!(back.get(IVec3::new(31, 40, 32)), ov.get(IVec3::new(31, 40, 32)));
        // a new decal after a load never reuses a saved id
        let id = back.add_decal(Decal { kind: 1, pts: vec![Vec3::ZERO, Vec3::Y], normal: Vec3::Z, width: 0.05 });
        assert!(id > d.decals[0].0);
    }

    #[test]
    fn sample_falls_off_and_tide_lookup() {
        let mut ov = Overlays::default();
        let mut c = [0u8; N];
        c[SOOT] = 255;
        ov.set(IVec3::new(10, 10, 10), c);
        let g = grid(&ov, IVec3::ZERO).unwrap();
        let at = |v: Vec3| sample(&g, v)[SOOT];
        let centre = (IVec3::new(10, 10, 10).as_vec3() + 0.5) * VOXEL;
        assert!(at(centre) > 0.99);
        assert!(at(centre + Vec3::X * 0.5) > 0.6 && at(centre + Vec3::X * 0.5) < at(centre));
        assert_eq!(at(centre + Vec3::X * 3.0), 0.0);
        let tides = vec![(Vec3::new(0.0, 5.0, 0.0), 4.0)];
        assert_eq!(tide_at(&tides, Vec3::new(1.0, 2.0, 1.0)), 5.0);
        assert!(tide_at(&tides, Vec3::new(9.0, 2.0, 0.0)) > 40.0);
    }
}
