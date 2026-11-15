//! Real water: a voxel cellular-automaton fluid. Each 0.5 m cell holds 0..255 water.
//! Water falls, spreads and levels out, fills dug holes, pours over edges; springs keep
//! cells full, drains remove water. Meshed into a smooth surface with depth/foam data.

use crate::voxel::{World, CS, VOXEL};
use bevy::math::{IVec3, Vec3};
// foldhash (Bevy's) maps: several times faster than std's SipHash for these IVec3 keys, and
// their order is the same every run
use bevy::platform::collections::{HashMap, HashSet};

pub const FULL: u8 = 255;
const MIN_LEVEL: u8 = 6;
/// films thinner than this on solid ground soak away (keeps the active set bounded)
const SOAK_LEVEL: u8 = 14;
/// minimum level difference that makes water spread (stops +-1 jitter that never settles)
const SPREAD_DIFF: i32 = 4;
const CVOL: usize = (CS * CS * CS) as usize;

pub struct Water {
    pub chunks: HashMap<IVec3, Vec<u8>>,
    pub active: HashSet<IVec3>,
    pub sources: HashSet<IVec3>,
    pub dirty: HashSet<IVec3>,
    /// impact points of falling water this tick (world metres, strength 0..1) for splashes
    pub falls: Vec<(Vec3, f32)>,
    /// playable bounds in voxels (water never leaves the map)
    pub max: IVec3,
}

#[inline]
fn split(p: IVec3) -> (IVec3, usize) {
    let c = IVec3::new(p.x.div_euclid(CS), p.y.div_euclid(CS), p.z.div_euclid(CS));
    let l = p - c * CS;
    (c, (l.x + CS * (l.y + CS * l.z)) as usize)
}

impl Water {
    pub fn new(max: IVec3) -> Self {
        Self { chunks: HashMap::default(), active: HashSet::default(), sources: HashSet::default(), dirty: HashSet::default(), falls: Vec::new(), max }
    }

    pub fn get(&self, p: IVec3) -> u8 {
        let (c, i) = split(p);
        self.chunks.get(&c).map(|v| v[i]).unwrap_or(0)
    }

    pub fn set(&mut self, p: IVec3, v: u8) {
        let (c, i) = split(p);
        let ch = self.chunks.entry(c).or_insert_with(|| vec![0; CVOL]);
        if ch[i] == v {
            return;
        }
        ch[i] = v;
        // the surface mesh samples neighbours, so border cells dirty adjacent chunks too
        let l = p - c * CS;
        for d in [IVec3::ZERO, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z, IVec3::Y, IVec3::NEG_Y] {
            let edge = (d.x == 0 || (d.x < 0 && l.x == 0) || (d.x > 0 && l.x == CS - 1))
                && (d.y == 0 || (d.y < 0 && l.y == 0) || (d.y > 0 && l.y == CS - 1))
                && (d.z == 0 || (d.z < 0 && l.z == 0) || (d.z > 0 && l.z == CS - 1));
            if edge {
                self.dirty.insert(c + d);
            }
        }
    }

    pub fn activate(&mut self, p: IVec3) {
        self.active.insert(p);
    }

    pub fn activate_around(&mut self, p: IVec3) {
        for d in [IVec3::ZERO, IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            self.active.insert(p + d);
        }
    }

    pub fn blocked(&self, w: &World, p: IVec3) -> bool {
        p.x < 0 || p.z < 0 || p.y < 0 || p.x >= self.max.x || p.z >= self.max.z || p.y >= self.max.y || w.solid(p)
    }

    /// Advances up to `budget` active cells, lowest first. Returns cells processed.
    pub fn step(&mut self, w: &World, budget: usize) -> usize {
        // this step's batch, lowest first, taken without draining and re-sorting the whole set
        let mut cells: Vec<IVec3> = self.active.iter().take(budget).copied().collect();
        for c in &cells {
            self.active.remove(c);
        }
        cells.sort_unstable_by_key(|p| p.y);
        let n = cells.len();
        let srcs: Vec<IVec3> = self.sources.iter().copied().collect();
        for s in srcs {
            if self.get(s) < FULL && !self.blocked(w, s) {
                self.set(s, FULL);
                self.activate_around(s);
            }
        }
        for c in cells {
            let mut l = self.get(c);
            if l == 0 || self.blocked(w, c) {
                continue;
            }
            // 1. fall
            let below = c - IVec3::Y;
            if !self.blocked(w, below) {
                let lb = self.get(below);
                if lb < FULL {
                    let mv = l.min(FULL - lb);
                    self.set(below, lb + mv);
                    l -= mv;
                    self.set(c, l);
                    if mv > 30 && self.get(below - IVec3::Y) > 128 {
                        self.falls.push(((below.as_vec3() + Vec3::new(0.5, 0.2, 0.5)) * VOXEL, mv as f32 / 255.0));
                    }
                    self.activate_around(below);
                    self.activate(c);
                }
            }
            if l == 0 {
                continue;
            }
            // 2. spread / level out when resting on something
            let supported = self.blocked(w, below) || self.get(below) == FULL;
            if !supported {
                continue;
            }
            let mut targets: [(IVec3, u8); 4] = [(IVec3::ZERO, 0); 4];
            let mut nt = 0;
            let mut total = l as u32;
            for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                let q = c + d;
                if self.blocked(w, q) {
                    continue;
                }
                let lq = self.get(q);
                if (lq as i32) < l as i32 - SPREAD_DIFF {
                    targets[nt] = (q, lq);
                    nt += 1;
                    total += lq as u32;
                }
            }
            if nt > 0 {
                let avg = total / (nt as u32 + 1);
                let rem = total - avg * (nt as u32 + 1);
                self.set(c, (avg + rem) as u8);
                for &(q, _) in &targets[..nt] {
                    self.set(q, avg as u8);
                    self.activate_around(q);
                }
                self.activate(c);
            } else if l < SOAK_LEVEL && self.blocked(w, below) && !self.sources.contains(&c) {
                self.set(c, 0); // thin films soak away
            }
        }
        n
    }

    /// Surface height of a cell in voxel units, or None if it has no open surface.
    fn surface(&self, w: &World, p: IVec3) -> Option<f32> {
        let l = self.get(p);
        if l < MIN_LEVEL {
            return None;
        }
        let up = p + IVec3::Y;
        if self.get(up) > 0 {
            return None;
        }
        if w.solid(up) && l == FULL {
            return None;
        }
        Some(p.y as f32 + l as f32 / 255.0)
    }

    /// Smooth water surface for chunk `key`: surface nets over the water-level field.
    /// Solid cells borrow their wettest neighbour's level, so no faces appear where
    /// water meets rock; falling columns and pools come out as one continuous body.
    /// Returns (positions, normals, colour = depth / foam, indices).
    pub fn mesh(&self, w: &World, key: IVec3) -> WaterMesh {
        self.pad(w, key).map_or_else(Default::default, |p| mesh_pad(&p))
    }

    /// What meshing chunk `key` reads (its water levels and solids, padded by a voxel), or None
    /// if it holds no water to draw. Read a chunk at a time, not a map lookup per voxel.
    pub fn pad(&self, w: &World, key: IVec3) -> Option<WaterPad> {
        let ch = self.chunks.get(&key)?;
        if ch.iter().all(|&v| v < MIN_LEVEL) {
            return None;
        }
        let o = key * CS;
        let lo = o - IVec3::ONE;
        let vox = w.read_block(lo, WP);
        let mut lvl = vec![0f32; (WP * WP * WP) as usize];
        let mut solid = vec![false; (WP * WP * WP) as usize];
        let mut i = 0;
        for z in 0..WP {
            for y in 0..WP {
                // the water chunk of the last voxel (a row crosses two at most)
                let mut last: Option<(IVec3, Option<&Vec<u8>>)> = None;
                for x in 0..WP {
                    let q = lo + IVec3::new(x, y, z);
                    solid[i] = q.x < 0 || q.z < 0 || q.y < 0 || q.x >= self.max.x || q.z >= self.max.z || q.y >= self.max.y || vox[i].solid();
                    let (c, li) = split(q);
                    let wc = match last {
                        Some((lc, wc)) if lc == c => wc,
                        _ => {
                            let wc = self.chunks.get(&c);
                            last = Some((c, wc));
                            wc
                        }
                    };
                    let l = wc.map_or(0, |v| v[li]);
                    lvl[i] = if l >= MIN_LEVEL { l as f32 / 255.0 } else { 0.0 };
                    i += 1;
                }
            }
        }
        Some(WaterPad { lvl, solid })
    }
}

/// A water chunk's mesh: positions, normals, colours (depth, foam), indices.
pub type WaterMesh = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>);

/// The padded range a water chunk meshes from: voxels -1..=CS+1.
const WP: i32 = CS + 3;

/// What meshing a water chunk reads (`Water::pad`): levels (0 below `MIN_LEVEL`) and solids.
pub struct WaterPad {
    lvl: Vec<f32>,
    solid: Vec<bool>,
}

/// Smooth water surface from a chunk's pad (`Water::mesh`; runs on a worker).
pub fn mesh_pad(pad: &WaterPad) -> WaterMesh {
    let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    const P: i32 = WP;
    let pi = |x: i32, y: i32, z: i32| ((x + 1) + P * ((y + 1) + P * (z + 1))) as usize;
    let (lvl, solid) = (&pad.lvl, &pad.solid);
    // field: water level; solids take the max of their water neighbours
    let field = |x: i32, y: i32, z: i32| -> f32 {
        let i = pi(x, y, z);
        if !solid[i] {
            return lvl[i];
        }
        let mut m = 0.0f32;
        for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            if nx < -1 || ny < -1 || nz < -1 || nx > CS + 1 || ny > CS + 1 || nz > CS + 1 {
                continue;
            }
            let j = pi(nx, ny, nz);
            if !solid[j] {
                m = m.max(lvl[j]);
            }
        }
        m
    };
    let n = CS + 1;
    let ci = |x: i32, y: i32, z: i32| ((x + 1) + n * ((y + 1) + n * (z + 1))) as usize;
    let mut cell_vert = vec![u32::MAX; (n * n * n) as usize];
    const CORNERS: [[i32; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
    const EDGES: [[usize; 2]; 12] = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
    const ISO: f32 = 0.5;
    for z in -1..CS {
        for y in -1..CS {
            for x in -1..CS {
                let mut f = [0f32; 8];
                let mut inside = 0;
                for (k, c) in CORNERS.iter().enumerate() {
                    f[k] = field(x + c[0], y + c[1], z + c[2]);
                    if f[k] >= ISO {
                        inside += 1;
                    }
                }
                if inside == 0 || inside == 8 {
                    continue;
                }
                let mut acc = Vec3::ZERO;
                let mut cnt = 0.0;
                for e in EDGES {
                    let (fa, fb) = (f[e[0]], f[e[1]]);
                    if (fa >= ISO) != (fb >= ISO) {
                        let t = ((ISO - fa) / (fb - fa)).clamp(0.0, 1.0);
                        let ca = Vec3::from(CORNERS[e[0]].map(|v| v as f32));
                        let cb = Vec3::from(CORNERS[e[1]].map(|v| v as f32));
                        acc += ca + (cb - ca) * t;
                        cnt += 1.0;
                    }
                }
                let off = acc / cnt;
                let g = Vec3::new(
                    (f[1] + f[3] + f[5] + f[7]) - (f[0] + f[2] + f[4] + f[6]),
                    (f[2] + f[3] + f[6] + f[7]) - (f[0] + f[1] + f[4] + f[5]),
                    (f[4] + f[5] + f[6] + f[7]) - (f[0] + f[1] + f[2] + f[3]),
                );
                let normal = (-g).normalize_or(Vec3::Y);
                // depth below this point and whether it is free-falling / at a shore
                let base = IVec3::new(x, y, z);
                let mut depth = 0.0;
                let mut q = base;
                for _ in 0..12 {
                    if q.y < -1 || lvl[pi(q.x, q.y.max(-1), q.z)] <= 0.0 {
                        break;
                    }
                    depth += 1.0;
                    q -= IVec3::Y;
                }
                let below = pi(x, (y - 1).max(-1), z);
                let falling = normal.y.abs() < 0.5 && !solid[below] && lvl[below] <= 0.0;
                let shore = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| solid[pi((x + dx).clamp(-1, CS + 1), y, (z + dz).clamp(-1, CS + 1))]);
                let foam = if falling { 0.9 } else if shore { 0.2 } else { 0.0 };
                let depth01 = (depth * VOXEL / 3.0).clamp(0.0, 1.0);
                let p = (Vec3::new(x as f32, y as f32, z as f32) + 0.5 + off) * VOXEL;
                cell_vert[ci(x, y, z)] = pos.len() as u32;
                pos.push(p.to_array());
                nrm.push(normal.to_array());
                col.push([depth01, foam, 0.0, 1.0]);
            }
        }
    }
    for z in 0..CS {
        for y in 0..CS {
            for x in 0..CS {
                let a = field(x, y, z);
                for axis in 0..3 {
                    let mut q = [x, y, z];
                    q[axis] += 1;
                    let b = field(q[0], q[1], q[2]);
                    let (sa, sb) = (a >= ISO, b >= ISO);
                    if sa == sb {
                        continue;
                    }
                    let (e1, e2) = match axis {
                        0 => (1, 2),
                        1 => (2, 0),
                        _ => (0, 1),
                    };
                    let cell = |d1: i32, d2: i32| {
                        let mut c = [x, y, z];
                        c[e1] -= d1;
                        c[e2] -= d2;
                        cell_vert[ci(c[0], c[1], c[2])]
                    };
                    let (q0, q1, q2, q3) = (cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0));
                    if [q0, q1, q2, q3].contains(&u32::MAX) {
                        continue;
                    }
                    if sa {
                        idx.extend([q0, q1, q2, q0, q2, q3]);
                    } else {
                        idx.extend([q0, q2, q1, q0, q3, q2]);
                    }
                }
            }
        }
    }
    (pos, nrm, col, idx)
}

/// Fills natural basins below `level_m` with settled water (generation only).
pub fn fill_lakes(water: &mut Water, w: &World, heights: &[f32], cols_w: usize, cols_d: usize, level_m: f32) -> usize {
    let top = level_m / VOXEL;
    let ty = top.floor() as i32;
    let frac = top - ty as f32;
    let mut n = 0;
    for z in 0..cols_d {
        for x in 0..cols_w {
            let h = heights[z * cols_w + x];
            if h >= level_m - 0.05 {
                continue;
            }
            let y0 = ((h / VOXEL).floor() as i32 - 1).max(0);
            for y in y0..=ty {
                let p = IVec3::new(x as i32, y, z as i32);
                if w.solid(p) {
                    continue;
                }
                let v = if y < ty { FULL } else { (frac * 255.0) as u8 };
                if v >= MIN_LEVEL {
                    water.set(p, v);
                    n += 1;
                }
            }
        }
    }
    n
}

#[cfg(test)]
mod pad_tests {
    use super::*;
    use crate::voxel::Vox;

    /// `Water::pad` (a chunk at a time) reads the very levels and solids the per-voxel
    /// `get` / `blocked` reads did, across chunk borders and the map's edge.
    #[test]
    fn pad_matches_voxel_reads() {
        let mut w = World::default();
        let mut water = Water::new(IVec3::new(96, 64, 96));
        for x in 20..45 {
            for z in 0..36 {
                water.set(IVec3::new(x, 10, z), if (x + z) % 3 == 0 { 200 } else { 4 });
                w.set_raw(IVec3::new(x, 9, z), Vox { mat: 3, den: 255 });
            }
        }
        w.set_raw(IVec3::new(33, 10, 31), Vox { mat: 3, den: 255 });
        w.set_raw(IVec3::new(31, 10, 33), Vox { mat: 3, den: 90 });
        for key in [IVec3::new(0, 0, 0), IVec3::new(1, 0, 0), IVec3::new(0, 0, 1), IVec3::new(1, 0, 1)] {
            let Some(pad) = water.pad(&w, key) else { continue };
            let mut i = 0;
            for z in -1..WP - 1 {
                for y in -1..WP - 1 {
                    for x in -1..WP - 1 {
                        let q = key * CS + IVec3::new(x, y, z);
                        let l = water.get(q);
                        assert_eq!(pad.solid[i], water.blocked(&w, q), "solid at {q}");
                        assert_eq!(pad.lvl[i].to_bits(), (if l >= MIN_LEVEL { l as f32 / 255.0 } else { 0.0 }).to_bits(), "level at {q}");
                        i += 1;
                    }
                }
            }
        }
    }
}
