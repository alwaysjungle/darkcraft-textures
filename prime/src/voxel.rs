//! Voxel world: 0.5 m voxels, 32^3 chunks (16 m). Each voxel = material id + density.
//! Terrain materials are meshed smooth (surface nets), building materials sharp (cubes).

use bevy::math::{IVec3, Vec3};
// foldhash (Bevy's) maps: every voxel read goes through `chunks`; several times faster than
// std's SipHash for IVec3 keys, and the same order every run
use bevy::platform::collections::{HashMap, HashSet};

pub const VOXEL: f32 = 0.5;
pub const CS: i32 = 32;
pub const CVOL: usize = (CS * CS * CS) as usize;
pub const ISO: u8 = 128;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Vox {
    pub mat: u8,
    pub den: u8,
}
pub const AIR: Vox = Vox { mat: 0, den: 0 };

impl Vox {
    pub fn solid(self) -> bool {
        self.den >= ISO
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Air,
    Terrain,
    Building,
}

pub struct MatDef {
    pub name: &'static str,
    pub family: Family,
    pub color: [f32; 3],
}

/// Material table. Ids 1..=9 terrain, 10.. building.
pub const MATS: &[(u8, MatDef)] = &[
    // Muted, weathered palette (dark-fantasy look): low saturation, grey-green ground,
    // cold stone, aged timber. Our own values.
    (1, MatDef { name: "Withered Grass", family: Family::Terrain, color: [0.31, 0.33, 0.23] }),
    (2, MatDef { name: "Earth", family: Family::Terrain, color: [0.27, 0.24, 0.20] }),
    (3, MatDef { name: "Cliff Rock", family: Family::Terrain, color: [0.37, 0.37, 0.36] }),
    (4, MatDef { name: "Ash Gravel", family: Family::Terrain, color: [0.44, 0.42, 0.39] }),
    (5, MatDef { name: "Grave Mud", family: Family::Terrain, color: [0.19, 0.17, 0.15] }),
    (6, MatDef { name: "Old Snow", family: Family::Terrain, color: [0.74, 0.76, 0.78] }),
    (7, MatDef { name: "Dark Basalt", family: Family::Terrain, color: [0.17, 0.17, 0.18] }),
    (8, MatDef { name: "Mossy Earth", family: Family::Terrain, color: [0.21, 0.25, 0.16] }),
    // not a voxel material: used by the water tools' UI
    (9, MatDef { name: "Fresh Water", family: Family::Air, color: [0.20, 0.33, 0.40] }),
    (10, MatDef { name: "Rubble Stone", family: Family::Building, color: [0.39, 0.38, 0.36] }),
    (11, MatDef { name: "Castle Stone", family: Family::Building, color: [0.46, 0.45, 0.42] }),
    (12, MatDef { name: "Pale Limestone", family: Family::Building, color: [0.56, 0.54, 0.49] }),
    (13, MatDef { name: "Black Timber", family: Family::Building, color: [0.19, 0.16, 0.13] }),
    (14, MatDef { name: "Aged Oak", family: Family::Building, color: [0.31, 0.26, 0.20] }),
    (15, MatDef { name: "Old Brick", family: Family::Building, color: [0.36, 0.27, 0.23] }),
    (16, MatDef { name: "Stained Plaster", family: Family::Building, color: [0.58, 0.56, 0.51] }),
    (17, MatDef { name: "Weathered Tile", family: Family::Building, color: [0.31, 0.24, 0.21] }),
    (18, MatDef { name: "Slate", family: Family::Building, color: [0.20, 0.21, 0.23] }),
    (19, MatDef { name: "Moss Stone", family: Family::Building, color: [0.30, 0.33, 0.27] }),
];

/// Building materials only paint mode (P) lays: the rest of the texture library on blocks
/// (textures::mat_for). Not in the stamps' lists (`mats_of` reads `MATS` only).
pub const PAINT_MATS: &[(u8, MatDef)] = &[
    (20, MatDef { name: "Wrought Iron", family: Family::Building, color: [0.16, 0.16, 0.17] }),
    (21, MatDef { name: "Bronze", family: Family::Building, color: [0.40, 0.30, 0.16] }),
    (22, MatDef { name: "Marble", family: Family::Building, color: [0.70, 0.69, 0.66] }),
    (23, MatDef { name: "Crimson Wool", family: Family::Building, color: [0.42, 0.10, 0.10] }),
    (24, MatDef { name: "Slate Blue Wool", family: Family::Building, color: [0.22, 0.28, 0.38] }),
    (25, MatDef { name: "Stained Glass", family: Family::Building, color: [0.30, 0.36, 0.42] }),
    (26, MatDef { name: "Ivy", family: Family::Building, color: [0.18, 0.26, 0.12] }),
    (27, MatDef { name: "Burlap", family: Family::Building, color: [0.45, 0.38, 0.27] }),
    (28, MatDef { name: "Withered Grass Block", family: Family::Building, color: [0.31, 0.33, 0.23] }),
    (29, MatDef { name: "Earth Block", family: Family::Building, color: [0.27, 0.24, 0.20] }),
    (30, MatDef { name: "Cliff Rock Block", family: Family::Building, color: [0.37, 0.37, 0.36] }),
    (31, MatDef { name: "Ash Gravel Block", family: Family::Building, color: [0.44, 0.42, 0.39] }),
    (32, MatDef { name: "Grave Mud Block", family: Family::Building, color: [0.19, 0.17, 0.15] }),
    (33, MatDef { name: "Old Snow Block", family: Family::Building, color: [0.74, 0.76, 0.78] }),
    (34, MatDef { name: "Dark Basalt Block", family: Family::Building, color: [0.17, 0.17, 0.18] }),
    (35, MatDef { name: "Mossy Earth Block", family: Family::Building, color: [0.21, 0.25, 0.16] }),
];

pub fn mat(id: u8) -> Option<&'static MatDef> {
    MATS.iter().chain(PAINT_MATS).find(|(i, _)| *i == id).map(|(_, m)| m)
}
pub fn family(id: u8) -> Family {
    mat(id).map(|m| m.family).unwrap_or(Family::Air)
}
pub fn mats_of(f: Family) -> Vec<u8> {
    MATS.iter().filter(|(_, m)| m.family == f).map(|(i, _)| *i).collect()
}

pub struct Chunk {
    pub v: Vec<Vox>,
    /// solid bits for the mesher's sky term, built on first use; edits must drop it (`occ.take()`)
    pub occ: std::sync::OnceLock<std::sync::Arc<crate::mesher::sky::Occ>>,
}
impl Chunk {
    pub fn empty() -> Self {
        Self { v: vec![AIR; CVOL], occ: Default::default() }
    }
}

#[inline]
pub fn lidx(x: i32, y: i32, z: i32) -> usize {
    (x + CS * (y + CS * z)) as usize
}
#[inline]
pub fn chunk_of(p: IVec3) -> (IVec3, IVec3) {
    let c = IVec3::new(p.x.div_euclid(CS), p.y.div_euclid(CS), p.z.div_euclid(CS));
    (c, p - c * CS)
}

#[derive(Default)]
pub struct World {
    pub chunks: HashMap<IVec3, Chunk>,
    pub dirty: HashSet<IVec3>,
    /// chunks changed by the user (kept loaded and saved)
    pub edited: HashSet<IVec3>,
    /// generator for chunks that are not loaded
    pub base: Option<std::sync::Arc<crate::worldgen::Gen>>,
    /// chunks the generator left empty (all air, never stored): reads there are AIR, not the
    /// coarse fallback field (whose phantom rock hid the real surface faces these chunks own)
    pub empty: HashSet<IVec3>,
    /// chunks with a solidity change since streaming last looked (neighbour sky refresh)
    pub sky_edits: HashSet<IVec3>,
    /// last chunk added to `sky_edits` (skips repeat inserts during one edit)
    pub sky_last: Option<IVec3>,
    /// chunks edited since far.rs last looked (their far meshes rebuild)
    pub far_dirty: HashSet<IVec3>,
}

impl World {
    /// The cube of `n`^3 voxels from `lo` (x fastest, then y, then z), read a chunk at a time:
    /// one map lookup per chunk it touches instead of one per voxel. Same values as `get`.
    pub fn read_block(&self, lo: IVec3, n: i32) -> Vec<Vox> {
        let mut v = vec![AIR; (n * n * n) as usize];
        let hi = lo + IVec3::splat(n - 1);
        let (c0, c1) = (chunk_of(lo).0, chunk_of(hi).0);
        for cz in c0.z..=c1.z {
            for cy in c0.y..=c1.y {
                for cx in c0.x..=c1.x {
                    let c = IVec3::new(cx, cy, cz);
                    let ch = self.chunks.get(&c);
                    if ch.is_none() && (self.empty.contains(&c) || self.base.is_none()) {
                        continue;
                    }
                    let base = c * CS;
                    let (a, b) = (lo.max(base), hi.min(base + IVec3::splat(CS - 1)));
                    for z in a.z..=b.z {
                        for y in a.y..=b.y {
                            let row = ((y - lo.y) + n * (z - lo.z)) * n - lo.x;
                            for x in a.x..=b.x {
                                v[(row + x) as usize] = match ch {
                                    Some(ch) => ch.v[lidx(x - base.x, y - base.y, z - base.z)],
                                    None => self.base.as_ref().map(|g| g.sample(IVec3::new(x, y, z))).unwrap_or(AIR),
                                };
                            }
                        }
                    }
                }
            }
        }
        v
    }

    pub fn get(&self, p: IVec3) -> Vox {
        let (c, l) = chunk_of(p);
        match self.chunks.get(&c) {
            Some(ch) => ch.v[lidx(l.x, l.y, l.z)],
            None if self.empty.contains(&c) => AIR,
            None => self.base.as_ref().map(|g| g.sample(p)).unwrap_or(AIR),
        }
    }

    /// Sets a voxel; returns the previous value. Marks the chunk and any neighbour
    /// whose mesh padding reads this voxel as dirty.
    /// Adds a generated chunk (marked edited so it persists and gets its lake water) and
    /// queues it and its loaded neighbours for meshing.
    fn insert_chunk(&mut self, c: IVec3, ch: Chunk) {
        self.chunks.insert(c, ch);
        self.edited.insert(c);
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let n = c + IVec3::new(dx, dy, dz);
                    if self.chunks.contains_key(&n) {
                        self.dirty.insert(n);
                    }
                }
            }
        }
    }

    /// Generates any missing chunks over the voxel box [lo, hi], so reads there see the real
    /// terrain (boulders, cliff detail) instead of the coarse fallback field.
    pub fn ensure(&mut self, lo: IVec3, hi: IVec3) {
        let (c0, c1) = (chunk_of(lo.max(IVec3::ZERO)).0, chunk_of(hi).0);
        for cz in c0.z..=c1.z {
            for cy in c0.y..=c1.y {
                for cx in c0.x..=c1.x {
                    let c = IVec3::new(cx, cy, cz);
                    if self.chunks.contains_key(&c) {
                        continue;
                    }
                    if let Some(ch) = self.base.as_ref().and_then(|g| g.gen_chunk(c).0) {
                        self.insert_chunk(c, ch);
                    }
                }
            }
        }
    }

    pub fn set(&mut self, p: IVec3, v: Vox) -> Vox {
        let (c, l) = chunk_of(p);
        if !self.chunks.contains_key(&c) {
            // editing an unloaded chunk: generate it first so its content isn't lost
            let ch = self.base.as_ref().and_then(|g| g.gen_chunk(c).0).unwrap_or_else(Chunk::empty);
            self.insert_chunk(c, ch);
        }
        self.edited.insert(c);
        self.far_dirty.insert(c);
        let ch = self.chunks.get_mut(&c).unwrap();
        let i = lidx(l.x, l.y, l.z);
        let old = ch.v[i];
        if old == v {
            return old;
        }
        ch.v[i] = v;
        ch.occ.take();
        if old.solid() != v.solid() && self.sky_last != Some(c) {
            self.sky_last = Some(c);
            self.sky_edits.insert(c);
        }
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let d = IVec3::new(dx, dy, dz);
                    let edge = |a: i32, d: i32| d == 0 || (d < 0 && a <= 1) || (d > 0 && a >= CS - 2);
                    if edge(l.x, dx) && edge(l.y, dy) && edge(l.z, dz) {
                        self.dirty.insert(c + d);
                    }
                }
            }
        }
        old
    }

    /// Writes without dirty tracking (bulk generation); call `mark_all_dirty` after.
    pub fn set_raw(&mut self, p: IVec3, v: Vox) {
        let (c, l) = chunk_of(p);
        let ch = self.chunks.entry(c).or_insert_with(Chunk::empty);
        ch.v[lidx(l.x, l.y, l.z)] = v;
        ch.occ.take();
    }

    /// Chunks whose solidity changed since the last call (see `sky_edits`).
    pub fn take_sky_edits(&mut self) -> Vec<IVec3> {
        self.sky_last = None;
        self.sky_edits.drain().collect()
    }

    pub fn mark_all_dirty(&mut self) {
        let keys: Vec<IVec3> = self.chunks.keys().copied().collect();
        self.dirty.extend(keys);
    }

    pub fn solid(&self, p: IVec3) -> bool {
        self.get(p).solid()
    }

    /// Amanatides-Woo voxel DDA. Returns (hit voxel, face normal).
    pub fn raycast(&self, origin_m: Vec3, dir: Vec3, max_m: f32) -> Option<(IVec3, IVec3)> {
        let o = origin_m / VOXEL;
        let d = dir.normalize_or_zero();
        if d == Vec3::ZERO {
            return None;
        }
        let mut p = o.floor().as_ivec3();
        let step = IVec3::new(d.x.signum() as i32, d.y.signum() as i32, d.z.signum() as i32);
        let next = |o: f32, p: i32, d: f32| {
            if d > 0.0 { (p as f32 + 1.0 - o) / d } else if d < 0.0 { (o - p as f32) / -d } else { f32::INFINITY }
        };
        let mut tmax = Vec3::new(next(o.x, p.x, d.x), next(o.y, p.y, d.y), next(o.z, p.z, d.z));
        let tdelta = Vec3::new(1.0 / d.x.abs(), 1.0 / d.y.abs(), 1.0 / d.z.abs());
        let mut n = IVec3::ZERO;
        let maxv = max_m / VOXEL;
        loop {
            if self.solid(p) {
                return Some((p, n));
            }
            if tmax.x < tmax.y && tmax.x < tmax.z {
                if tmax.x > maxv { return None; }
                p.x += step.x;
                tmax.x += tdelta.x;
                n = IVec3::new(-step.x, 0, 0);
            } else if tmax.y < tmax.z {
                if tmax.y > maxv { return None; }
                p.y += step.y;
                tmax.y += tdelta.y;
                n = IVec3::new(0, -step.y, 0);
            } else {
                if tmax.z > maxv { return None; }
                p.z += step.z;
                tmax.z += tdelta.z;
                n = IVec3::new(0, 0, -step.z);
            }
        }
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        // only user-edited chunks; everything else regenerates from the seed
        let mut out: Vec<u8> = b"WPV2".to_vec();
        out.extend(self.base.as_ref().map(|g| g.seed).unwrap_or(0).to_le_bytes());
        let keys: Vec<IVec3> = self.edited.iter().copied().filter(|k| self.chunks.contains_key(k)).collect();
        out.extend((keys.len() as u32).to_le_bytes());
        for k in &keys {
            let ch = &self.chunks[k];
            for c in [k.x, k.y, k.z] {
                out.extend(c.to_le_bytes());
            }
            // RLE: (run u16, mat, den)
            let mut runs: Vec<u8> = Vec::new();
            let mut i = 0;
            while i < CVOL {
                let v = ch.v[i];
                let mut n = 1;
                while i + n < CVOL && n < u16::MAX as usize && ch.v[i + n] == v {
                    n += 1;
                }
                runs.extend((n as u16).to_le_bytes());
                runs.push(v.mat);
                runs.push(v.den);
                i += n;
            }
            out.extend((runs.len() as u32).to_le_bytes());
            out.extend(runs);
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, out)
    }

    /// Loads saved edited chunks (WPV2). Returns (seed, chunks).
    pub fn load_edits(path: &std::path::Path) -> std::io::Result<(u32, World)> {
        let b = std::fs::read(path)?;
        let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "bad world file");
        if b.len() < 12 || &b[0..4] != b"WPV2" {
            return Err(bad());
        }
        let seed = u32::from_le_bytes(b[4..8].try_into().unwrap());
        let b = &b[4..];
        let rd = |o: usize| -> Result<u32, std::io::Error> {
            b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or_else(bad)
        };
        let n = rd(4)? as usize;
        let mut o = 8;
        let mut w = World::default();
        for _ in 0..n {
            let k = IVec3::new(rd(o)? as i32, rd(o + 4)? as i32, rd(o + 8)? as i32);
            let len = rd(o + 12)? as usize;
            o += 16;
            let runs = b.get(o..o + len).ok_or_else(bad)?;
            o += len;
            if len % 4 != 0 || w.chunks.contains_key(&k) { return Err(bad()); }
            let mut ch = Chunk::empty();
            let mut i = 0;
            for r in runs.chunks_exact(4) {
                let cnt = u16::from_le_bytes([r[0], r[1]]) as usize;
                if cnt == 0 || cnt > CVOL - i { return Err(bad()); }
                let v = Vox { mat: r[2], den: r[3] };
                for j in i..i + cnt {
                    ch.v[j] = v;
                }
                i += cnt;
            }
            if i != CVOL { return Err(bad()); }
            w.chunks.insert(k, ch);
            w.dirty.insert(k);
            w.edited.insert(k);
        }
        if o != b.len() { return Err(bad()); }
        Ok((seed, w))
    }
}

pub fn hash01(p: IVec3, seed: u32) -> f32 {
    crate::noise::rnd(p.x, p.y, p.z, seed)
}

#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn truncated_and_incomplete_voxel_runs_are_rejected() {
        let path = std::env::temp_dir().join(format!("wp_voxel_save_{}_{}.wpv", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut world = World::default();
        world.set(IVec3::ZERO, Vox { mat: 11, den: 255 });
        world.save(&path).unwrap();
        assert_eq!(World::load_edits(&path).unwrap().1.get(IVec3::ZERO), world.get(IVec3::ZERO));
        let original = std::fs::read(&path).unwrap();
        std::fs::write(&path, &original[..original.len() - 1]).unwrap();
        assert!(World::load_edits(&path).is_err());
        let mut incomplete = original;
        // First run starts after magic, seed, chunk count, key and run-byte count.
        incomplete[28..30].copy_from_slice(&0u16.to_le_bytes());
        std::fs::write(&path, incomplete).unwrap();
        assert!(World::load_edits(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
