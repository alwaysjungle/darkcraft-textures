//! Natural terrain generator for large, streamed worlds.
//! `Gen::new` builds a global 1 m heightfield once: domain-warped landforms, particle
//! hydraulic erosion (with flow/deposit maps), a near-cliff map and per-chunk-column height
//! ranges. `Gen::gen_chunk` then produces any chunk on demand, deterministically: column fill
//! with true-distance density, fractured cliff detail (strata ledges, slab Voronoi, cracks),
//! the unique boulders overlapping the chunk, and lake water below the lake level.

use crate::noise::*;
use crate::voxel::{lidx, Chunk, Vox, AIR, CS, VOXEL};
use bevy::math::{IVec3, Vec3};
use crate::biomes::{Land, Shape, Tops};

mod height;
pub(crate) use height::erode;
use height::*;

pub const GRASS: u8 = 1;
pub const EARTH: u8 = 2;
pub const ROCK: u8 = 3;
pub const GRAVEL: u8 = 4;
pub const MUD: u8 = 5;
pub const SNOW: u8 = 6;
pub const BASALT: u8 = 7;
pub const MOSS: u8 = 8;

const CELL: f32 = 1.0; // heightfield cell size (m)
const BOULDER_CELL: f32 = 7.0;

pub struct Gen {
    pub seed: u32,
    pub size: f32,
    pub height: f32,
    pub n: usize,
    pub h: Vec<f32>,
    flow: Vec<f32>,
    dep: Vec<f32>,
    near_cliff: Vec<f32>,
    max_flow_ln: f32,
    pub lake_level: f32,
    /// snow above this height (m); an imported level's crag has none
    pub snow_line: f32,
    /// the biome's terrain recipe (ground palette, basalt share)
    pub land: Land,
    /// where a player starts (x, z m), for landforms with a set start (the great mountain's foot)
    pub start: Option<(f32, f32)>,
    /// the great mountain's chambers and tunnels (the underground biomes, the lava under it)
    pub caverns: Vec<Cavern>,
    pub tunnels: Vec<Tunnel>,
    /// per chunk column: the chunk-y keys the caverns need loaded besides the surface (sorted)
    cave_band: Vec<Vec<i32>>,
    /// per chunk column (cx, cz): (min, max) surface height in metres
    col_range: Vec<(f32, f32)>,
    pub chunks_x: i32,
    pub chunks_y: i32,
}

/// Older code calls the generator a heightfield.
pub type Heightfield = Gen;

impl Gen {
    /// keeper census (K5): bytes held by the generator's fields
    pub fn heap_bytes(&self) -> usize {
        4 * (self.h.len() + self.flow.len() + self.dep.len() + self.near_cliff.len())
            + self.cave_band.iter().map(|v| 4 * v.len() + 24).sum::<usize>()
            + 8 * self.col_range.len()
    }

    pub fn at(&self, xm: f32, zm: f32) -> f32 {
        self.height(xm, zm)
    }
}

pub struct Col {
    pub h: f32,
    pub s: f32,
    pub top: u8,
    /// share of black basalt in the cliff strata here (the biome's)
    pub basalt: f32,
    pub steep: f32,
    pub norm: f32,
}


/// The rock bands' wander at (x, z): the part a whole column shares.
fn rock_n(xm: f32, zm: f32, seed: u32) -> f32 {
    fbm2(xm / 40.0, zm / 40.0, 2, seed + 40) * 1.8
}

/// Rock or basalt at height `ym` of a column whose band wander is `n` (`rock_n`).
#[inline]
fn rock_band(n: f32, ym: f32, seed: u32, basalt: f32) -> u8 {
    let band = ((ym + n) / 3.1).floor() as i32;
    if rnd(band, 0, 0, seed + 41) < basalt { BASALT } else { ROCK }
}

fn cliff_detail(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let warp = fbm2(x / 15.0, z / 15.0, 3, seed + 20) * 2.2 + fbm3(x / 7.0, y / 7.0, z / 7.0, 2, seed + 24) * 0.8;
    let band = 2.2 + rnd((x / 23.0) as i32, 0, (z / 23.0) as i32, seed + 21) * 2.4;
    let t = ((y + warp) / band).rem_euclid(1.0);
    let lip = smoothstep(0.05, 0.5, fbm2(x / 11.0 + y * 0.05, z / 11.0, 2, seed + 25) * 0.5 + 0.5);
    let ledge = ((1.0 - t).powi(3) - 0.25) * lip;
    let (f1, f2, id) = voronoi3(x / 3.0, y / 1.6, z / 3.0, 0.95, seed + 22);
    let _ = f1;
    let block = ((id & 0xff) as f32 / 255.0 - 0.5) * 1.0;
    let crack = smoothstep(0.0, 0.08, f2 - f1);
    let fine = fbm3(x / 0.9, y / 0.9, z / 0.9, 2, seed + 23) * 0.28;
    ledge * 0.55 + block + (crack - 1.0) * 0.45 + fine
}

/// The terrain cache's key: the recipe, size, seed and the terrain code itself (this file and the
/// noise), so any change to how land is made reads as a new terrain, never a stale one.
fn terrain_key(size: f32, height: f32, seed: u32, land: &Land) -> u64 {
    let mut k = 0xcbf2_9ce4_8422_2325u64;
    let parts = [include_str!("worldgen/height.rs"), include_str!("noise.rs"), &format!("{land:?}|{size}|{height}|{seed}|{CELL}|v2")];
    for b in parts.iter().flat_map(|p| p.bytes()) {
        k = (k ^ b as u64).wrapping_mul(0x100_0000_01b3);
    }
    k
}

/// The cached heightfield at `path` if it was made with `key` and is whole.
pub(crate) fn read_terrain(path: &str, key: u64, n: usize) -> Option<(Vec<f32>, Vec<f32>, Vec<f32>)> {
    let b = std::fs::read(path).ok()?;
    let cells = n * n;
    if b.len() != 16 + cells * 12 || &b[0..4] != b"WPT1" || b[4..12] != key.to_le_bytes() || b[12..16] != (n as u32).to_le_bytes() {
        return None;
    }
    let f = |i: usize| b[16 + i * cells * 4..16 + (i + 1) * cells * 4].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<f32>>();
    Some((f(0), f(1), f(2)))
}

/// Writes the heightfield to `path` on a worker (a temporary file renamed into place, so a
/// half-written cache is never read).
pub(crate) fn write_terrain(path: String, key: u64, v: &(Vec<f32>, Vec<f32>, Vec<f32>)) -> std::thread::JoinHandle<()> {
    let v = v.clone();
    std::thread::spawn(move || {
        let mut b = Vec::with_capacity(16 + (v.0.len() + v.1.len() + v.2.len()) * 4);
        b.extend_from_slice(b"WPT1");
        b.extend_from_slice(&key.to_le_bytes());
        b.extend_from_slice(&(((v.0.len() as f64).sqrt()) as u32).to_le_bytes());
        for a in [&v.0, &v.1, &v.2] {
            for x in a.iter() {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        let tmp = format!("{path}.tmp");
        if std::fs::write(&tmp, &b).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    })
}

/// The `k`-th smallest of `h`: the value a full sort would put at index `k`, without sorting.
fn nth_height(h: &[f32], k: usize) -> f32 {
    let mut v = h.to_vec();
    *v.select_nth_unstable_by(k, |a, b| a.total_cmp(b)).1
}

/// Runs `f(row, out_row)` for every row of an `n`-wide grid `out`, rows split over all cores.
fn par_rows(out: &mut [f32], n: usize, f: impl Fn(usize, &mut [f32]) + Sync) {
    let nt = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 16);
    let per = (out.len() / n).div_ceil(nt).max(1);
    std::thread::scope(|sc| {
        for (t, rows) in out.chunks_mut(per * n).enumerate() {
            let f = &f;
            sc.spawn(move || {
                for (r, row) in rows.chunks_mut(n).enumerate() {
                    f(t * per + r, row);
                }
            });
        }
    });
}

impl Gen {
    pub fn new(size: f32, height: f32, seed: u32) -> Gen {
        Self::new_land(size, height, seed, &Land::default())
    }

    /// A world from a biome's terrain recipe (`biomes::Land`; the default is the starting land).
    pub fn new_land(size: f32, height: f32, seed: u32, land: &Land) -> Gen {
        Self::new_land_cached(size, height, seed, land, None)
    }

    /// `new_land`, keeping the eroded heightfield in the file `cache`: a later start with the
    /// same recipe, size, seed and terrain code reads the same numbers back instead of eroding
    /// again (the great mountain erodes for about 20 s).
    pub fn new_land_cached(size: f32, height: f32, seed: u32, land: &Land, cache: Option<&str>) -> Gen {
        let t0 = std::time::Instant::now();
        let n = (size / CELL) as usize + 2;
        let key = terrain_key(size, height, seed, land);
        let (h, flow, dep) = match cache.and_then(|p| read_terrain(p, key, n)) {
            Some(v) => {
                bevy::log::info!("gen: eroded terrain read from {} ({:.2}s)", cache.unwrap_or(""), t0.elapsed().as_secs_f32());
                v
            }
            None => {
                let v = erode_land(size, height, seed, land, n, t0);
                if let Some(p) = cache {
                    let _ = write_terrain(p.to_string(), key, &v);
                }
                v
            }
        };
        // the water line: a height percentile (only maps without a set sea level need it)
        let lake = land.sea.unwrap_or_else(|| nth_height(&h, (h.len() * land.water.0 / land.water.1.max(1)).min(h.len() - 1)) + land.lift);
        let mut g = Self::finish(seed, size, height, n, h, flow, dep, Some(lake), t0);
        g.snow_line = land.snow_line;
        g.land = *land;
        if land.shape == Shape::Massif {
            g.start = Some(massif_start(size));
            g.lay_caverns();
        }
        g
    }


    /// Cells per side of the height grid for a world `size` metres across (1 m cells + 2).
    pub fn grid_n(size: f32) -> usize {
        (size / CELL) as usize + 2
    }

    /// A world over given surface heights (an imported level's terrain, `levelimport`): `h`
    /// holds `grid_n(size)^2` heights in metres on the 1 m cell grid, rows along +z. No erosion
    /// and no lakes; slopes and cliffs shade as on the generated land.
    pub fn from_heights(size: f32, height: f32, seed: u32, mut h: Vec<f32>) -> Gen {
        let t0 = std::time::Instant::now();
        let n = Self::grid_n(size);
        assert_eq!(h.len(), n * n, "height grid must be grid_n(size)^2");
        for v in &mut h {
            *v = v.clamp(1.0, height - 8.0);
        }
        let low = h.iter().cloned().fold(f32::MAX, f32::min);
        let mut g = Self::finish(seed, size, height, n, h, vec![0.0; n * n], vec![0.0; n * n], Some(low - 4.0), t0);
        g.snow_line = f32::MAX;
        g
    }

    /// The derived fields shared by both builds: slopes, near-cliff, lake level, column ranges.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish(seed: u32, size: f32, height: f32, n: usize, h: Vec<f32>, flow: Vec<f32>, dep: Vec<f32>, lake: Option<f32>, t0: std::time::Instant) -> Gen {
        // slope per cell, then near-cliff = max slope within ~6 m
        let t_f = std::time::Instant::now();
        let mut slope = vec![0.0f32; n * n];
        par_rows(&mut slope, n, |z, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let (xl, xr) = (x.saturating_sub(1), (x + 1).min(n - 1));
                let (zl, zr) = (z.saturating_sub(1), (z + 1).min(n - 1));
                let gx = (h[z * n + xr] - h[z * n + xl]) / ((xr - xl) as f32 * CELL);
                let gz = (h[zr * n + x] - h[zl * n + x]) / ((zr - zl) as f32 * CELL);
                *out = (gx * gx + gz * gz).sqrt();
            }
        });
        let rad = 6usize;
        let mut tmp = vec![0.0f32; n * n];
        par_rows(&mut tmp, n, |z, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let mut m = 0.0f32;
                for xx in x.saturating_sub(rad)..(x + rad + 1).min(n) {
                    m = m.max(slope[z * n + xx]);
                }
                *out = m;
            }
        });
        let mut near_cliff = vec![0.0f32; n * n];
        par_rows(&mut near_cliff, n, |z, row| {
            for (x, out) in row.iter_mut().enumerate() {
                let mut m = 0.0f32;
                for zz in z.saturating_sub(rad)..(z + rad + 1).min(n) {
                    m = m.max(tmp[zz * n + x]);
                }
                *out = m;
            }
        });
        let max_flow_ln = flow.iter().cloned().fold(1.0, f32::max).ln_1p();
        let lake_level = lake.unwrap_or_else(|| nth_height(&h, h.len() / 12) + 0.7);
        let chunks_x = (size / (CS as f32 * VOXEL)).ceil() as i32;
        let chunks_y = (height / (CS as f32 * VOXEL)).ceil() as i32;
        let mut g = Gen { seed, size, height, n, h, flow, dep, near_cliff, max_flow_ln, lake_level, col_range: Vec::new(), snow_line: 74.0, land: Land::default(), start: None, caverns: Vec::new(), tunnels: Vec::new(), cave_band: Vec::new(), chunks_x, chunks_y };
        // per chunk column, the lowest and highest ground (rows of chunk columns on all cores)
        let mut col_range = vec![(0.0f32, 0.0f32); (chunks_x * chunks_x) as usize];
        let nt = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 16);
        let per = (chunks_x as usize).div_ceil(nt).max(1);
        let g_ref = &g;
        std::thread::scope(|sc| {
            for (t, rows) in col_range.chunks_mut((per * chunks_x as usize).max(1)).enumerate() {
                sc.spawn(move || {
                    for (i, out) in rows.iter_mut().enumerate() {
                        let (cx, cz) = ((i % chunks_x as usize) as i32, (t * per + i / chunks_x as usize) as i32);
                        *out = g_ref.ground_range(cx, cz);
                    }
                });
            }
        });
        g.col_range = col_range;
        bevy::log::info!("gen stages: fields {:.2}s", t_f.elapsed().as_secs_f32());
        bevy::log::info!("gen: {}x{} m world, heightfield {}^2, lake {:.1} m, {:.2}s", size, size, n, lake_level, t0.elapsed().as_secs_f32());
        g
    }

    /// Lowest and highest ground over chunk column (cx, cz) and a 2 m margin, the top raised to
    /// the lake where the ground dips under it (its water loads). The bottom is the ground's:
    /// lowering it to the lake loaded every chunk of solid rock between (on the great mountain,
    /// ~70 per column at the summit, none of them visible).
    fn ground_range(&self, cx: i32, cz: i32) -> (f32, f32) {
        let cm = CS as f32 * VOXEL;
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        let mut z = cz as f32 * cm - 2.0;
        while z <= (cz + 1) as f32 * cm + 2.0 {
            let mut x = cx as f32 * cm - 2.0;
            while x <= (cx + 1) as f32 * cm + 2.0 {
                let v = self.grid(&self.h, x, z);
                lo = lo.min(v);
                hi = hi.max(v);
                x += 1.0;
            }
            z += 1.0;
        }
        (lo, hi.max(self.lake_level))
    }

    fn grid(&self, v: &[f32], xm: f32, zm: f32) -> f32 {
        let x = (xm / CELL).clamp(0.0, (self.n - 2) as f32);
        let z = (zm / CELL).clamp(0.0, (self.n - 2) as f32);
        let (xi, zi) = (x as usize, z as usize);
        let (u, w) = (x - xi as f32, z - zi as f32);
        let i = zi * self.n + xi;
        let (a, b, c, d) = (v[i], v[i + 1], v[i + self.n], v[i + self.n + 1]);
        a * (1.0 - u) * (1.0 - w) + b * u * (1.0 - w) + c * (1.0 - u) * w + d * u * w
    }

    /// Surface height in metres (eroded field + fine micro-relief).
    pub fn height(&self, xm: f32, zm: f32) -> f32 {
        self.grid(&self.h, xm, zm) + fbm2(xm / 3.5, zm / 3.5, 2, self.seed + 70) * 0.16
    }

    pub fn column(&self, gx: i32, gz: i32) -> Col {
        let (xm, zm) = ((gx as f32 + 0.5) * VOXEL, (gz as f32 + 0.5) * VOXEL);
        self.column_at(xm, zm, self.height(xm, zm))
    }

    /// `column` at the centre (xm, zm) of a voxel column whose surface height `h` is known.
    fn column_at(&self, xm: f32, zm: f32, h: f32) -> Col {
        let e = VOXEL;
        let gxs = (self.height(xm + e, zm) - self.height(xm - e, zm)) / (2.0 * e);
        let gzs = (self.height(xm, zm + e) - self.height(xm, zm - e)) / (2.0 * e);
        let s = (gxs * gxs + gzs * gzs).sqrt();
        let fl = self.grid(&self.flow, xm, zm).ln_1p() / self.max_flow_ln;
        let dp = self.grid(&self.dep, xm, zm);
        let nc = self.grid(&self.near_cliff, xm, zm);
        let patch = fbm2(xm / 9.0, zm / 9.0, 3, self.seed + 30);
        let moist = fbm2(xm / 31.0, zm / 31.0, 3, self.seed + 31);
        let patch2 = fbm2(xm / 5.0 + 3.0, zm / 5.0, 2, self.seed + 32);
        let wet = h < self.lake_level + 1.2;
        // the great mountain: the biome of this spot picks the palette and the rock
        let (tops, basalt) = match self.land.shape {
            Shape::Massif => {
                let z = self.zone_at(xm, zm, h);
                (crate::biomes::tops_of(z), crate::biomes::basalt_of(z))
            }
            Shape::Rolling | Shape::Kit => (self.land.tops, self.land.basalt),
        };
        let top = match tops {
            Tops::Verdant | Tops::Lakes | Tops::Crag => {
                let lakes = tops == Tops::Lakes;
                let crag = tops == Tops::Crag;
                if h > self.snow_line && s < 0.55 {
                    SNOW
                } else if (dp > 0.3 && fl > 0.6 && s < 0.2) || (lakes && wet && s < 0.3 && patch2 > -0.3) {
                    MUD
                } else if dp > 0.2 && s < 0.8 && nc > if crag { 1.1 } else { 1.35 } && patch2 > -0.05 {
                    GRAVEL
                } else if s > if crag { 0.6 } else { 0.75 } || fl > 0.7 || patch > 0.5 {
                    EARTH
                } else if moist > if lakes { 0.0 } else { 0.25 } && s < 0.45 {
                    MOSS
                } else {
                    GRASS
                }
            }
            Tops::Snow => {
                if h > self.snow_line && s < 0.75 {
                    SNOW
                } else if dp > 0.2 && s < 0.8 && nc > 1.35 {
                    GRAVEL
                } else if s > 0.6 || fl > 0.6 || h > self.snow_line - 6.0 {
                    EARTH
                } else if moist > 0.3 {
                    MOSS
                } else {
                    GRASS
                }
            }
            Tops::Ash => {
                if dp > 0.25 && fl > 0.5 && s < 0.3 {
                    MUD
                } else if s > 0.6 || patch > 0.35 {
                    EARTH
                } else if moist > 0.62 && s < 0.25 {
                    GRASS
                } else {
                    GRAVEL
                }
            }
            Tops::Swamp => {
                if (wet && patch2 > -0.4) || (fl > 0.4 && s < 0.25) {
                    MUD
                } else if s > 0.7 || patch > 0.55 {
                    EARTH
                } else if moist > -0.15 && s < 0.5 {
                    MOSS
                } else {
                    GRASS
                }
            }
        };
        Col { h, s, top, basalt, steep: smoothstep(0.95, 1.5, s), norm: (1.0 + s * s).sqrt() }
    }

    /// The biome (id) at a spot of the great mountain (`biomes::MOUNTAIN_ZONES`): the side and
    /// the share of the mountain's height pick the zone, with wandering borders; snow from 75%
    /// up, the sea shore Coastal. Other maps: the map's own biome.
    pub fn zone_at(&self, xm: f32, zm: f32, h: f32) -> &'static str {
        use crate::biomes::{MOUNTAIN_TIERS, MOUNTAIN_ZONES, SNOW_FROM};
        if self.land.shape != Shape::Massif {
            return "temperate";
        }
        let (cx, cz, _) = massif_frame(self.size);
        let e = (h - self.land.base) / self.land.mountains + fbm2(xm / 230.0, zm / 230.0, 2, self.seed + 81) * 0.035;
        if e >= SNOW_FROM {
            let r = ((xm - cx).powi(2) + (zm - cz).powi(2)).sqrt() / (self.size * 0.36);
            return if r < 0.16 { "eyrie" } else { "icewall" };
        }
        if h < self.lake_level + 3.0 && coast_of(xm, zm, self.size, self.seed) > 0.3 {
            return "slums";
        }
        // the side: 0 = south (the base area), going round through the west
        let bearing = (xm - cx).atan2(zm - cz) + fbm2(xm / 520.0, zm / 520.0, 2, self.seed + 82) * 0.35;
        let side = ((-bearing).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 8.0 + 0.5).floor() as usize % 8;
        let tier = MOUNTAIN_TIERS.iter().rposition(|t| e >= *t).unwrap_or(0);
        MOUNTAIN_ZONES[tier][side]
    }

    /// Chunk-y range worth loading for chunk column (cx, cz).
    pub fn chunk_y_range(&self, cx: i32, cz: i32) -> Option<(i32, i32)> {
        if cx < 0 || cz < 0 || cx >= self.chunks_x || cz >= self.chunks_x {
            return None;
        }
        let (lo, hi) = self.col_range[(cz * self.chunks_x + cx) as usize];
        let cm = CS as f32 * VOXEL;
        Some((((lo - 7.0) / cm).floor().max(0.0) as i32, (((hi + 6.0) / cm).floor() as i32).min(self.chunks_y - 1)))
    }

    /// Cheap approximation for voxels in chunks that are not loaded.
    pub fn sample(&self, p: IVec3) -> Vox {
        let sz = (self.size / VOXEL) as i32;
        if p.x < 0 || p.z < 0 || p.x >= sz || p.z >= sz || p.y < 0 {
            return if p.y < 0 { Vox { mat: ROCK, den: 255 } } else { AIR };
        }
        // plain bilinear field (no noise): this runs a lot for unloaded neighbours
        let h = self.grid(&self.h, (p.x as f32 + 0.5) * VOXEL, (p.z as f32 + 0.5) * VOXEL);
        let yc = (p.y as f32 + 0.5) * VOXEL;
        if yc < h - 0.3 {
            Vox { mat: if h - yc > 2.5 { ROCK } else { EARTH }, den: 255 }
        } else {
            AIR
        }
    }

    /// Generates chunk `key`: voxels (None if empty) and lake water (None if dry).
    pub fn gen_chunk(&self, key: IVec3) -> (Option<Chunk>, Option<Vec<u8>>) {
        let sz = (self.size / VOXEL) as i32;
        let mut ch = Chunk::empty();
        let mut any = false;
        let y0 = key.y * CS;
        let seed = self.seed;
        // the caverns touching this chunk (none on most)
        let lo_m = (key * CS).as_vec3() * VOXEL;
        let (near, near_t) = if self.caverns.is_empty() { (Vec::new(), Vec::new()) } else { self.shapes_near(lo_m, lo_m + Vec3::splat(CS as f32 * VOXEL)) };
        let carving = !near.is_empty() || !near_t.is_empty();
        let mut cwater: Option<Vec<u8>> = None;
        for lz in 0..CS {
            for lx in 0..CS {
                let (gx, gz) = (key.x * CS + lx, key.z * CS + lz);
                if gx < 0 || gz < 0 || gx >= sz || gz >= sz {
                    continue;
                }
                let (xm, zm) = ((gx as f32 + 0.5) * VOXEL, (gz as f32 + 0.5) * VOXEL);
                let h = self.height(xm, zm);
                // the surface band reaches at most 5 m over the ground: a column wholly under
                // this chunk leaves it untouched (half a metre spare for rounding)
                if (y0 as f32 + 0.5) * VOXEL > h + 5.5 {
                    continue;
                }
                let c = self.column_at(xm, zm, h);
                let rn = rock_n(xm, zm, seed);
                let lo = c.h - 4.0 - c.steep * 2.5;
                let hi = c.h + 2.0 + c.steep * 3.0;
                for ly in 0..CS {
                    let yc = ((y0 + ly) as f32 + 0.5) * VOXEL;
                    if yc > hi {
                        break;
                    }
                    let v = if yc < lo {
                        Vox { mat: if c.h - yc > 2.5 { rock_band(rn, yc, seed, c.basalt) } else { EARTH }, den: 255 }
                    } else {
                        let mut dm = (c.h - yc) / c.norm;
                        let mut detail = 0.0;
                        if c.steep > 0.01 {
                            detail = c.steep * cliff_detail(xm, yc, zm, seed);
                            dm += detail;
                        }
                        let den = (0.5 + dm / VOXEL).clamp(0.0, 1.0);
                        if den <= 0.0 {
                            continue;
                        }
                        let depth = c.h - yc;
                        let m = if c.steep > 0.4 || (detail > 0.25 && depth < 0.0) {
                            rock_band(rn, yc, seed, c.basalt)
                        } else if depth < 0.7 {
                            c.top
                        } else if depth < 2.5 {
                            EARTH
                        } else {
                            rock_band(rn, yc, seed, c.basalt)
                        };
                        Vox { mat: m, den: (den * 255.0) as u8 }
                    };
                    let mut v = v;
                    if carving {
                        let (d, wl) = self.carved(Vec3::new(xm, yc, zm), &near, &near_t);
                        if d < VOXEL {
                            let k = (0.5 + d / VOXEL).clamp(0.0, 1.0);
                            v.den = (v.den as f32 * k) as u8;
                            if v.den < 128 {
                                if let Some(l) = wl.filter(|l| yc < *l) {
                                    let lvl = if yc + VOXEL * 0.5 < l { 255 } else { (((l - yc) / VOXEL + 0.5).clamp(0.0, 1.0) * 255.0) as u8 };
                                    cwater.get_or_insert_with(|| vec![0u8; (CS * CS * CS) as usize])[lidx(lx, ly, lz)] = lvl;
                                }
                            }
                        }
                    }
                    ch.v[lidx(lx, ly, lz)] = v;
                    any |= v.den > 0;
                }
            }
        }
        // boulders whose bounds overlap this chunk
        let cm = CS as f32 * VOXEL;
        let (bx0, bz0) = (((key.x as f32 * cm - 6.0) / BOULDER_CELL).floor() as i32, ((key.z as f32 * cm - 6.0) / BOULDER_CELL).floor() as i32);
        let (bx1, bz1) = ((((key.x + 1) as f32 * cm + 6.0) / BOULDER_CELL).floor() as i32, (((key.z + 1) as f32 * cm + 6.0) / BOULDER_CELL).floor() as i32);
        for gz in bz0..=bz1 {
            for gx in bx0..=bx1 {
                if self.boulder_into(&mut ch, key, gx, gz) {
                    any = true;
                }
            }
        }
        let water = match (self.lake_water(key, &ch), cwater) {
            (Some(mut a), Some(b)) => {
                for (x, y) in a.iter_mut().zip(b) {
                    *x = (*x).max(y);
                }
                Some(a)
            }
            (a, b) => a.or(b),
        };
        (if any { Some(ch) } else { None }, water)
    }

    /// Lake water for chunk `key` given its actual voxels (so edits are respected).
    pub fn lake_water(&self, key: IVec3, ch: &Chunk) -> Option<Vec<u8>> {
        let sz = (self.size / VOXEL) as i32;
        let y0 = key.y * CS;
        let mut water: Option<Vec<u8>> = None;
        let ll = self.lake_level / VOXEL;
        if (y0 as f32) < ll {
            let top_y = ll.floor() as i32;
            let frac = ll - top_y as f32;
            for lz in 0..CS {
                for lx in 0..CS {
                    let (gx, gz) = (key.x * CS + lx, key.z * CS + lz);
                    if gx < 0 || gz < 0 || gx >= sz || gz >= sz {
                        continue;
                    }
                    let h = self.height((gx as f32 + 0.5) * VOXEL, (gz as f32 + 0.5) * VOXEL);
                    if h >= self.lake_level - 0.05 {
                        continue;
                    }
                    for ly in 0..CS {
                        let y = y0 + ly;
                        if y > top_y {
                            break;
                        }
                        if ch.v[lidx(lx, ly, lz)].solid() {
                            continue;
                        }
                        let lvl = if y < top_y { 255 } else { (frac * 255.0) as u8 };
                        if lvl >= 6 {
                            water.get_or_insert_with(|| vec![0u8; (CS * CS * CS) as usize])[lidx(lx, ly, lz)] = lvl;
                        }
                    }
                }
            }
        }
        water
    }

    /// Rasterises boulder (gx, gz) into `ch` if it exists and overlaps. Returns true if it wrote.
    fn boulder_into(&self, ch: &mut Chunk, key: IVec3, gx: i32, gz: i32) -> bool {
        let seed = self.seed + 50;
        let r0 = rnd(gx, gz, 0, seed);
        let xm = (gx as f32 + 0.15 + 0.7 * rnd(gx, gz, 1, seed)) * BOULDER_CELL;
        let zm = (gz as f32 + 0.15 + 0.7 * rnd(gx, gz, 2, seed)) * BOULDER_CELL;
        if xm < 2.0 || zm < 2.0 || xm > self.size - 2.0 || zm > self.size - 2.0 {
            return false;
        }
        let s = {
            let e = 1.0;
            let a = (self.height(xm + e, zm) - self.height(xm - e, zm)) / (2.0 * e);
            let b = (self.height(xm, zm + e) - self.height(xm, zm - e)) / (2.0 * e);
            (a * a + b * b).sqrt()
        };
        let dp = self.grid(&self.dep, xm, zm);
        let chance = 0.05 + 0.35 * smoothstep(0.05, 0.25, dp) + 0.3 * smoothstep(0.4, 0.9, s) * (1.0 - smoothstep(1.3, 1.8, s));
        if r0 > chance {
            return false;
        }
        let szr = rnd(gx, gz, 3, seed);
        let r = 0.6 + szr * szr * (1.4 + 2.2 * chance);
        let ax = [r * (0.95 + 0.4 * rnd(gx, gz, 4, seed)), r * (0.55 + 0.35 * rnd(gx, gz, 5, seed)), r * (0.8 + 0.4 * rnd(gx, gz, 6, seed))];
        let yaw = rnd(gx, gz, 7, seed) * std::f32::consts::TAU;
        let (sy, cyw) = yaw.sin_cos();
        let yc0 = self.height(xm, zm) - ax[1] * 0.35;
        let mat = if rnd(gx, gz, 8, seed) < 0.3 { BASALT } else { ROCK };
        let bseed = hash(gx, gz, 9, seed);
        let ext = r * 1.6;
        let o = key * CS;
        let lo = (((bevy::math::Vec3::new(xm, yc0, zm) - ext) / VOXEL).floor().as_ivec3() - o).max(IVec3::ZERO);
        let hi = (((bevy::math::Vec3::new(xm, yc0, zm) + ext) / VOXEL).ceil().as_ivec3() - o).min(IVec3::splat(CS - 1));
        if lo.x > hi.x || lo.y > hi.y || lo.z > hi.z {
            return false;
        }
        let minax = ax[0].min(ax[1]).min(ax[2]);
        let mut wrote = false;
        for lz in lo.z..=hi.z {
            for ly in lo.y..=hi.y {
                for lx in lo.x..=hi.x {
                    let p = o + IVec3::new(lx, ly, lz);
                    let (px, py, pz) = ((p.x as f32 + 0.5) * VOXEL - xm, (p.y as f32 + 0.5) * VOXEL - yc0, (p.z as f32 + 0.5) * VOXEL - zm);
                    let (lxr, lzr) = (px * cyw - pz * sy, px * sy + pz * cyw);
                    let e = ((lxr / ax[0]).powi(2) + (py / ax[1]).powi(2) + (lzr / ax[2]).powi(2)).sqrt() - 1.0;
                    let (f1, f2, id) = voronoi3(lxr / (r * 0.75), py / (r * 0.75), lzr / (r * 0.75), 0.9, bseed);
                    let _ = f1;
                    let facet = ((id & 0xff) as f32 / 255.0 - 0.5) * 0.22 * r - (1.0 - smoothstep(0.0, 0.1, f2 - f1)) * 0.1 * r;
                    let den = (0.5 - (e * minax - facet) / VOXEL).clamp(0.0, 1.0);
                    if den <= 0.0 {
                        continue;
                    }
                    let dv = (den * 255.0) as u8;
                    let i = lidx(lx, ly, lz);
                    if dv > ch.v[i].den {
                        ch.v[i] = Vox { mat, den: dv };
                        wrote = true;
                    }
                }
            }
        }
        wrote
    }
}

// ---------------------------------------------------------------- the great mountain's caverns

/// A chamber inside the great mountain: an ellipsoid (centre, radii, metres) with rough walls,
/// the underground biome it holds and the level its water stands at (black water, or the
/// lava chamber's melt), if any.
#[derive(Clone, Debug)]
pub struct Cavern {
    pub c: Vec3,
    pub r: Vec3,
    pub biome: &'static str,
    pub water: Option<f32>,
}

impl Cavern {
    /// Distance (m, about) from `p` to the chamber's wall, below 0 inside: the ellipsoid's,
    /// scaled by its smallest radius, with the floor cut level.
    fn dist(&self, p: Vec3) -> f32 {
        let q = (p - self.c) / self.r;
        let d = (q.length() - 1.0) * self.r.min_element();
        if q.y < -0.35 { d.max((self.c.y - self.r.y * 0.8) - p.y) } else { d }
    }
}

/// A tunnel: a capsule from `a` to `b`, radius `r` (m).
#[derive(Clone, Debug)]
pub struct Tunnel {
    pub a: Vec3,
    pub b: Vec3,
    pub r: f32,
}

impl Tunnel {
    /// Distance (m) from `p` to the tunnel's wall, below 0 inside.
    fn dist(&self, p: Vec3) -> f32 {
        let ab = self.b - self.a;
        let h = ((p - self.a).dot(ab) / ab.length_squared().max(1e-4)).clamp(0.0, 1.0);
        (p - (self.a + ab * h)).length() - self.r
    }
}

/// The chambers: (bearing from the south going round through the west (turns), share of the
/// foot radius out from the centre, floor height over the plain (m), radii (x, y, z m),
/// biome, water depth over the floor (m)). The lava chamber sits under the middle.
const CAVERNS: [(f32, f32, f32, [f32; 3], &str, f32); 11] = [
    (0.0, 0.0, -25.0, [130.0, 45.0, 110.0], "core", 14.0),
    (0.62, 0.18, 35.0, [150.0, 60.0, 130.0], "burrows", 18.0),
    (0.45, 0.3, 95.0, [80.0, 38.0, 95.0], "burrows", 0.0),
    (0.25, 0.45, 120.0, [90.0, 40.0, 70.0], "mines", 6.0),
    (0.3, 0.32, 230.0, [70.0, 34.0, 85.0], "mines", 0.0),
    (0.375, 0.4, 300.0, [75.0, 30.0, 60.0], "dungeon", 0.0),
    (0.4, 0.28, 420.0, [60.0, 28.0, 70.0], "crypts", 0.0),
    (0.75, 0.38, 330.0, [70.0, 40.0, 70.0], "clockwork", 0.0),
    (0.8, 0.25, 480.0, [55.0, 36.0, 60.0], "clockwork", 0.0),
    (0.04, 0.62, 175.0, [60.0, 14.0, 90.0], "slums", 2.0),
    (0.96, 0.55, 240.0, [55.0, 14.0, 70.0], "slums", 2.0),
];

/// The areas the chambers hold.
pub fn cavern_areas() -> Vec<&'static str> {
    CAVERNS.iter().map(|c| c.4).collect()
}

impl Gen {
    /// Lays out the great mountain's caverns and tunnels (deterministic by seed): the chambers
    /// above, chained deep to shallow, each breaking out through the flank on its side, and
    /// the cavern band each chunk column has to load.
    fn lay_caverns(&mut self) {
        use std::f32::consts::TAU;
        let (cx, cz, foot) = massif_frame(self.size);
        let base = self.land.base;
        let mut caves = Vec::new();
        for (i, (turn, out, floor, r, biome, depth)) in CAVERNS.iter().enumerate() {
            // a little wander per seed, keeping each chamber under its side of the mountain
            let a = (turn + (rnd(i as i32, 5, 0, self.seed + 90) - 0.5) * 0.04) * TAU;
            let d = out * foot;
            // bearing 0 = south (+z), going round through the west (-x)
            let (x, z) = (cx - a.sin() * d, cz + a.cos() * d);
            let y = (base + floor + r[1]).max(r[1] + 4.0);
            let ground = self.height(x, z);
            // never closer than 40 m under the ground (the chamber's roof)
            let y = y.min(ground - r[1] - 40.0).max(r[1] + 4.0);
            let water = (*depth > 0.0).then_some(y - r[1] + depth);
            caves.push(Cavern { c: Vec3::new(x, y, z), r: Vec3::from(*r), biome, water });
        }
        let mut tunnels = Vec::new();
        // the chain: deep to shallow, each chamber to the next nearest one above it
        let mut order: Vec<usize> = (0..caves.len()).collect();
        order.sort_by(|a, b| caves[*a].c.y.total_cmp(&caves[*b].c.y));
        for w in order.windows(2) {
            let (p, q) = (&caves[w[0]], &caves[w[1]]);
            let (a, b) = (p.c + Vec3::Y * p.r.y * 0.3, q.c - Vec3::Y * q.r.y * 0.4);
            tunnels.push(Tunnel { a, b, r: 7.0 });
        }
        // portals: from each chamber (but the lava's) out through the flank on its side, a
        // tunnel rising gently until it meets the open air
        for (i, cv) in caves.iter().enumerate() {
            if cv.biome == "core" {
                continue;
            }
            let dir = Vec3::new(cv.c.x - cx, 0.0, cv.c.z - cz).normalize_or(Vec3::Z);
            let start = cv.c + Vec3::Y * cv.r.y * 0.2;
            let mut p = start;
            for _ in 0..400 {
                p += dir * 6.0 + Vec3::Y * 0.9;
                if self.height(p.x, p.z) < p.y + 2.0 {
                    break;
                }
            }
            tunnels.push(Tunnel { a: start, b: p + dir * 8.0, r: 6.0 + (i % 3) as f32 });
        }
        // the chunks the caverns need: every chunk a hollow may reach (its carve plus the wall
        // noise), and the chunks all round those, so the meshes beside a hollow read real rock
        // and not the coarse fallback. Not the solid rock between a deep chamber and a tunnel
        // high above it (a shape's whole box, as before, loaded hundreds of hidden chunks).
        let cm = CS as f32 * VOXEL;
        let reach = VOXEL + CAVE_ROUGH * 1.75;
        let half = Vec3::splat(cm * 0.5);
        let mut hit: std::collections::HashSet<IVec3> = std::collections::HashSet::new();
        let mut scan = |lo: Vec3, hi: Vec3, near: &dyn Fn(Vec3, Vec3) -> bool| {
            let (k0, k1) = ((lo / cm).floor().as_ivec3(), (hi / cm).floor().as_ivec3());
            for z in k0.z..=k1.z {
                for y in k0.y.max(0)..=k1.y.min(self.chunks_y - 1) {
                    for x in k0.x..=k1.x {
                        let k = IVec3::new(x, y, z);
                        let b0 = k.as_vec3() * cm;
                        if near(b0, b0 + Vec3::splat(cm)) {
                            hit.insert(k);
                        }
                    }
                }
            }
        };
        for cv in &caves {
            // the carve reaches |q| < 1 + reach / min radius (q: the point in the chamber's
            // unit sphere); the nearest point of a chunk's box in q space bounds it
            let lim = 1.0 + reach / cv.r.min_element();
            let ext = cv.r * lim;
            scan(cv.c - ext, cv.c + ext, &|b0, b1| ((b0 - cv.c) / cv.r).max(Vec3::ZERO).max((cv.c - b1) / cv.r).length() < lim);
        }
        for t in &tunnels {
            let r = t.r + reach;
            let (lo, hi) = (t.a.min(t.b) - Vec3::splat(r), t.a.max(t.b) + Vec3::splat(r));
            scan(lo, hi, &|b0, b1| {
                // the box's centre within the radius plus its half-diagonal of the axis
                let c = (b0 + b1) * 0.5;
                let ab = t.b - t.a;
                let h = ((c - t.a).dot(ab) / ab.length_squared().max(1e-4)).clamp(0.0, 1.0);
                (c - (t.a + ab * h)).length() < r + half.length()
            });
        }
        let mut band: Vec<Vec<i32>> = vec![Vec::new(); (self.chunks_x * self.chunks_x) as usize];
        for k in &hit {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let (x, z) = (k.x + dx, k.z + dz);
                    if x < 0 || z < 0 || x >= self.chunks_x || z >= self.chunks_x {
                        continue;
                    }
                    let col = &mut band[(z * self.chunks_x + x) as usize];
                    for dy in -1..=1 {
                        let y = k.y + dy;
                        if y >= 0 && y < self.chunks_y {
                            col.push(y);
                        }
                    }
                }
            }
        }
        for col in &mut band {
            col.sort_unstable();
            col.dedup();
        }
        self.cave_band = band;
        self.caverns = caves;
        self.tunnels = tunnels;
    }

    /// The chunk-y keys of the caverns under chunk column (cx, cz) (loaded besides the surface
    /// band; sorted, maybe none).
    pub fn chunk_y_caves(&self, cx: i32, cz: i32) -> &[i32] {
        if cx < 0 || cz < 0 || cx >= self.chunks_x || cz >= self.chunks_x {
            return &[];
        }
        self.cave_band.get((cz * self.chunks_x + cx) as usize).map_or(&[], |v| v.as_slice())
    }

    /// The caverns' carve at `p` (m): the signed distance to the nearest hollow (below 0 =
    /// inside it) and the water level of the chamber it is in, if any. `near` / `near_t` = the
    /// shapes touching this chunk.
    fn carved(&self, p: Vec3, near: &[usize], near_t: &[usize]) -> (f32, Option<f32>) {
        // The wall noise moves a chamber wall by at most `rb` (fbm3 stays within 1.7) and a
        // tunnel wall by half that. Without it: the nearest chamber (and its water) and tunnel.
        let rb = CAVE_ROUGH * 1.75;
        let (mut dc, mut wc) = (f32::MAX, None);
        for &i in near {
            let d = self.caverns[i].dist(p);
            if d < dc {
                dc = d;
                wc = self.caverns[i].water;
            }
        }
        let dt = near_t.iter().map(|&i| self.tunnels[i].dist(p)).fold(f32::MAX, f32::min);
        // no wall can come within a voxel: nothing carved
        if dc - rb > VOXEL && dt - rb * 0.5 > VOXEL {
            return (f32::MAX, None);
        }
        // every wall half a voxel off or more whatever the noise: hollow through (any distance
        // that low gives the same voxel), and if the same shape is nearest at every noise value,
        // its water is the voxel's. The chamber term grows twice as fast with the noise as the
        // tunnel term, so the noise's two extremes decide it.
        if (dc + rb).min(dt + rb * 0.5) < -0.5 * VOXEL - 1e-3 {
            let water = if wc.is_none() || dc + rb * 0.5 + 1e-3 < dt {
                Some(wc)
            } else if dt + rb * 0.5 + 1e-3 < dc {
                Some(None)
            } else {
                None
            };
            if let Some(w) = water {
                return (-VOXEL, w);
            }
        }
        let rough = fbm3(p.x / 14.0, p.y / 9.0, p.z / 14.0, 3, self.seed + 91) * CAVE_ROUGH;
        let (mut best, mut water) = (f32::MAX, None);
        for &i in near {
            let d = self.caverns[i].dist(p) + rough;
            if d < best {
                best = d;
                water = self.caverns[i].water;
            }
        }
        for &i in near_t {
            let d = self.tunnels[i].dist(p) + rough * 0.5;
            if d < best {
                best = d;
                water = None;
            }
        }
        (best, water)
    }

    /// The shapes (chamber and tunnel indices) whose boxes touch a chunk's box.
    fn shapes_near(&self, lo: Vec3, hi: Vec3) -> (Vec<usize>, Vec<usize>) {
        let m = Vec3::splat(CAVE_ROUGH + 1.0);
        let hit = |a: Vec3, b: Vec3| a.x <= hi.x + m.x && b.x >= lo.x - m.x && a.y <= hi.y + m.y && b.y >= lo.y - m.y && a.z <= hi.z + m.z && b.z >= lo.z - m.z;
        let cs = self.caverns.iter().enumerate().filter(|(_, c)| hit(c.c - c.r, c.c + c.r)).map(|(i, _)| i).collect();
        let ts = self.tunnels.iter().enumerate().filter(|(_, t)| hit(t.a.min(t.b) - Vec3::splat(t.r), t.a.max(t.b) + Vec3::splat(t.r))).map(|(i, _)| i).collect();
        (cs, ts)
    }

    /// The underground biome at `p`, if it is inside a chamber.
    pub fn cavern_at(&self, p: Vec3) -> Option<&'static str> {
        self.caverns.iter().find(|c| ((p - c.c) / c.r).length() < 1.15).map(|c| c.biome)
    }
}

/// How far (m) the caverns' walls are pushed in and out by noise.
const CAVE_ROUGH: f32 = 4.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The terrain cache gives back the very numbers it was given, and only for its own key.
    #[test]
    fn terrain_cache_round_trips() {
        let dir = std::env::temp_dir().join(format!("wp_tcache_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("terrain.cache").to_string_lossy().to_string();
        let land = crate::biomes::MOUNTAIN;
        let a = Gen::new_land(128.0, 96.0, 3, &land);
        let n = a.n;
        let key = terrain_key(128.0, 96.0, 3, &land);
        write_terrain(path.clone(), key, &(a.h.clone(), a.flow.clone(), a.dep.clone())).join().unwrap();
        let (h, f, d) = read_terrain(&path, key, n).expect("cache read");
        assert!(h.iter().zip(&a.h).all(|(x, y)| x.to_bits() == y.to_bits()) && f == a.flow && d == a.dep);
        assert!(read_terrain(&path, terrain_key(128.0, 96.0, 4, &land), n).is_none(), "another seed is another terrain");
        let b = Gen::new_land_cached(128.0, 96.0, 3, &land, Some(&path));
        assert!(b.h.iter().zip(&a.h).all(|(x, y)| x.to_bits() == y.to_bits()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
