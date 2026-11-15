//! Large-scale sky visibility for indirect light, so enclosed rooms and caves read dark.
//!
//! Each surface vertex casts a fixed world-space ray set (a 32-point Fibonacci sphere,
//! cosine-weighted around the normal) up to 12 m through the voxel world. A ray that escapes
//! sees sky (1). A ray that hits a surface with open sky straight above it (16 m column) sees
//! sunlit bounce (`BOUNCE`). Any other hit sees nothing. `remap` turns that visibility into a
//! factor on indirect light only (the AO channel): visibility >= `OPEN` changes nothing, so open
//! terrain, walls and streets keep their look; a closed room falls to `DARK`. Direct sun keeps
//! its shadow maps and point lights (torches) are untouched, so they carry the mood indoors.
//!
//! Occupancy comes from per-chunk bitsets (`Occ`, cached in `Chunk::occ`, dropped on edit) with
//! 4^3 brick bits for empty-space skipping and per-column solid ranges for the sky test.
//! A mesh job gathers the chunks around it (x/z -1..1, y -1..2): every ray (12 m) and column
//! test (16 m) of every vertex reads the same data in both chunks of a border, so borders agree.

use super::MeshData;
use crate::voxel::{Vox, World, CS, VOXEL};
use bevy::math::{IVec3, Vec3};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

const _: () = assert!(CS == 32, "sky.rs indexes chunks with >> 5 and & 31");

/// Ray length in voxels (12 m).
const R: f32 = 24.0;
/// Sky column checked above a ray hit, voxels (16 m).
const COL: i32 = 32;
/// Ray march step through non-empty bricks, voxels (< 1 so a one-voxel wall is never skipped).
const STEP: f32 = 0.9;
/// A ray that hits a surface with open sky above it counts this much (sunlit bounce).
const BOUNCE: f32 = 0.75;
/// Visibility at or above which the indirect light is unchanged (open ground, streets, cliffs).
const OPEN: f32 = 0.6;
/// Visibility at or below which a spot is fully shut in.
const SHUT: f32 = 0.06;
/// Indirect light left where fully shut in (torches and windows carry the rest).
const DARK: f32 = 0.35;
const NDIR: usize = 32;

/// Solid bits of one chunk: voxels (lidx order), 4^3 bricks (any solid), and per (x, z) column
/// the lowest and highest solid y (lo > hi: none).
pub struct Occ {
    bits: [u64; 512],
    bricks: [u64; 8],
    lo: [i8; 1024],
    hi: [i8; 1024],
    any: bool,
}

#[inline]
fn li(x: i32, y: i32, z: i32) -> usize {
    (x + 32 * (y + 32 * z)) as usize
}

impl Occ {
    fn build(solid: impl Fn(i32, i32, i32) -> bool) -> Occ {
        let mut o = Occ { bits: [0; 512], bricks: [0; 8], lo: [32; 1024], hi: [-1; 1024], any: false };
        for z in 0..CS {
            for y in 0..CS {
                for x in 0..CS {
                    if !solid(x, y, z) {
                        continue;
                    }
                    let i = li(x, y, z);
                    o.bits[i >> 6] |= 1 << (i & 63);
                    let b = ((x >> 2) + 8 * ((y >> 2) + 8 * (z >> 2))) as usize;
                    o.bricks[b >> 6] |= 1 << (b & 63);
                    let c = (x + 32 * z) as usize;
                    o.lo[c] = o.lo[c].min(y as i8);
                    o.hi[c] = o.hi[c].max(y as i8);
                    o.any = true;
                }
            }
        }
        o
    }
    pub fn of_voxels(v: &[Vox]) -> Occ {
        Occ::build(|x, y, z| v[li(x, y, z)].solid())
    }
    #[inline]
    fn bit(&self, i: usize) -> bool {
        (self.bits[i >> 6] >> (i & 63)) & 1 != 0
    }
    #[inline]
    fn brick(&self, x: i32, y: i32, z: i32) -> bool {
        let b = ((x >> 2) + 8 * ((y >> 2) + 8 * (z >> 2))) as usize;
        (self.bricks[b >> 6] >> (b & 63)) & 1 != 0
    }
}

/// All-air or all-solid chunks share one occupancy.
fn uniform(v: &[Vox]) -> Option<Arc<Occ>> {
    let s0 = v.first()?.solid();
    v.iter().all(|x| x.solid() == s0).then(|| if s0 { full_occ() } else { empty_occ() })
}

fn empty_occ() -> Arc<Occ> {
    static E: OnceLock<Arc<Occ>> = OnceLock::new();
    E.get_or_init(|| Arc::new(Occ::build(|_, _, _| false))).clone()
}
fn full_occ() -> Arc<Occ> {
    static F: OnceLock<Arc<Occ>> = OnceLock::new();
    F.get_or_init(|| Arc::new(Occ::build(|_, _, _| true))).clone()
}

/// Occupancy of chunk `k`: its loaded voxels (cached until the chunk is edited), else the
/// generator's coarse field that `World::get` falls back to for unloaded chunks.
pub fn occ_of(w: &World, k: IVec3) -> Arc<Occ> {
    if let Some(ch) = w.chunks.get(&k) {
        return chunk_occ(ch);
    }
    let Some(g) = w.base.as_ref() else { return empty_occ() };
    match g.chunk_y_range(k.x, k.z) {
        None if k.y < 0 => full_occ(),
        None => empty_occ(),
        Some((_, hi)) if k.y > hi => empty_occ(),
        Some((lo, _)) if k.y < lo => full_occ(),
        _ => gen_occ(g, k),
    }
}

/// A loaded chunk's occupancy, built on first use and kept (a streaming worker builds it right
/// after generating the chunk, so the main thread's mesher snapshots find it ready).
pub fn chunk_occ(ch: &crate::voxel::Chunk) -> Arc<Occ> {
    ch.occ.get_or_init(|| uniform(&ch.v).unwrap_or_else(|| Arc::new(Occ::of_voxels(&ch.v)))).clone()
}

/// Generator occupancy of an unloaded chunk, cached per generator (the cache holds the Arc, so a new
/// world's generator can never alias an old entry).
static GEN_OCC: Mutex<Option<(Arc<crate::worldgen::Gen>, HashMap<IVec3, Arc<Occ>>)>> = Mutex::new(None);

/// keeper census (K5): bytes an occupancy owns (the shared all-air / all-solid ones count 0)
pub fn occ_own_bytes(o: &Arc<Occ>) -> usize {
    if Arc::ptr_eq(o, &empty_occ()) || Arc::ptr_eq(o, &full_occ()) {
        0
    } else {
        std::mem::size_of::<Occ>()
    }
}

/// keeper census (K5): the generator occupancy cache's (entries, owned bytes)
pub fn gen_occ_census() -> (usize, usize) {
    let c = GEN_OCC.lock().unwrap_or_else(|e| e.into_inner());
    c.as_ref().map_or((0, 0), |(_, m)| (m.len(), m.values().map(occ_own_bytes).sum()))
}

/// keeper K5 (K4-L1): the cache grew by every unloaded neighbour chunk ever meshed against (each
/// teleport added its stream ring, ~6 KB a chunk, never freed). Entries past `keep` chunks
/// (horizontally) of (cx, cz) go; an entry is a pure function of the generator and the key, so a
/// later rebuild gives the very same bits.
pub fn trim_gen_occ(cx: i32, cz: i32, keep: i32) {
    let mut c = GEN_OCC.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, m)) = c.as_mut() {
        m.retain(|k, _| (k.x - cx).pow(2) + (k.z - cz).pow(2) <= keep * keep);
    }
}

fn gen_occ(g: &Arc<crate::worldgen::Gen>, k: IVec3) -> Arc<Occ> {
    let mut c = GEN_OCC.lock().unwrap_or_else(|e| e.into_inner());
    if !c.as_ref().is_some_and(|(cg, _)| Arc::ptr_eq(cg, g)) {
        *c = Some((g.clone(), HashMap::new()));
    }
    let map = &mut c.as_mut().expect("set above").1;
    if let Some(o) = map.get(&k) {
        return o.clone();
    }
    let o = {
        {
            // Gen::sample is solid below a height: count solid voxels per column by bisection
            let o = k * CS;
            let mut cnt = [0i8; 1024];
            for z in 0..CS {
                for x in 0..CS {
                    let (mut a, mut b) = (0, CS);
                    while a < b {
                        let m = (a + b) / 2;
                        if g.sample(o + IVec3::new(x, m, z)).solid() {
                            a = m + 1;
                        } else {
                            b = m;
                        }
                    }
                    cnt[(x + 32 * z) as usize] = a as i8;
                }
            }
            if cnt.iter().all(|&n| n == 0) {
                empty_occ()
            } else if cnt.iter().all(|&n| n as i32 == CS) {
                full_occ()
            } else {
                Arc::new(Occ::build(|x, y, z| y < cnt[(x + 32 * z) as usize] as i32))
            }
        }
    };
    map.insert(k, o.clone());
    o
}

#[inline]
fn ck(p: IVec3) -> IVec3 {
    IVec3::new(p.x >> 5, p.y >> 5, p.z >> 5)
}

/// Fixed world-space ray set, top first (so open spots finish early).
fn dirs() -> &'static [Vec3; NDIR] {
    static D: OnceLock<[Vec3; NDIR]> = OnceLock::new();
    D.get_or_init(|| {
        let ga = std::f32::consts::PI * (3.0 - 5f32.sqrt());
        std::array::from_fn(|i| {
            let y = 1.0 - (2 * i + 1) as f32 / NDIR as f32;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let a = ga * i as f32;
            Vec3::new(r * a.cos(), y, r * a.sin())
        })
    })
}

/// Visibility -> factor on indirect light.
pub fn remap(v: f32) -> f32 {
    let t = ((v - SHUT) / (OPEN - SHUT)).clamp(0.0, 1.0);
    if t >= 1.0 {
        return 1.0;
    }
    DARK + (1.0 - DARK) * t * t * (3.0 - 2.0 * t)
}

/// Chunk occupancies over a box of chunk keys; reads outside it are air.
pub struct SkyField {
    c0: IVec3,
    n: IVec3,
    occ: Vec<Arc<Occ>>,
}

impl SkyField {
    /// No occupancy at all: every factor is 1 (tests).
    #[allow(dead_code)]
    pub fn none() -> SkyField {
        SkyField { c0: IVec3::ZERO, n: IVec3::ZERO, occ: Vec::new() }
    }
    /// Chunks c0..=c1.
    pub fn gather(w: &World, c0: IVec3, c1: IVec3) -> SkyField {
        let n = (c1 - c0 + 1).max(IVec3::ZERO);
        let mut occ = Vec::with_capacity((n.x * n.y * n.z) as usize);
        for z in 0..n.z {
            for y in 0..n.y {
                for x in 0..n.x {
                    occ.push(occ_of(w, c0 + IVec3::new(x, y, z)));
                }
            }
        }
        SkyField { c0, n, occ }
    }
    /// Everything the vertices of chunk `key` can reach (rays 12 m, then 16 m sky columns).
    pub fn for_chunk(w: &World, key: IVec3) -> SkyField {
        Self::gather(w, key - IVec3::ONE, key + IVec3::new(1, 2, 1))
    }
    /// Everything vertices inside the metre box [lo, hi] can reach.
    pub fn around(w: &World, lo: Vec3, hi: Vec3) -> SkyField {
        let r = R as i32 + 2;
        let a = (lo / VOXEL).floor().as_ivec3() - IVec3::splat(r);
        let b = (hi / VOXEL).ceil().as_ivec3() + IVec3::new(r, r + COL, r);
        Self::gather(w, ck(a), ck(b))
    }
    #[inline]
    fn chunk(&self, p: IVec3) -> Option<&Occ> {
        let k = ck(p) - self.c0;
        if k.x < 0 || k.y < 0 || k.z < 0 || k.x >= self.n.x || k.y >= self.n.y || k.z >= self.n.z {
            return None;
        }
        Some(&self.occ[(k.x + self.n.x * (k.y + self.n.y * k.z)) as usize])
    }
    /// No solid voxel in the COL voxels above `p`.
    fn sky_above(&self, p: IVec3) -> bool {
        let top = p.y + COL;
        let c = ((p.x & 31) + 32 * (p.z & 31)) as usize;
        let mut y = p.y + 1;
        while y <= top {
            let Some(o) = self.chunk(IVec3::new(p.x, y, p.z)) else { return true };
            let ly = y & 31;
            let base = y - ly;
            let end = (top - base).min(31);
            let (lo, hi) = (o.lo[c] as i32, o.hi[c] as i32);
            if hi >= ly && lo <= end {
                if lo >= ly {
                    return false;
                }
                for yy in ly..=hi.min(end) {
                    if o.bit(li(p.x & 31, yy, p.z & 31)) {
                        return false;
                    }
                }
            }
            y = base + 32;
        }
        true
    }
    /// One ray from `o` (voxel units) along unit `d`: 1 sky, BOUNCE sky-lit surface, 0 shut.
    fn ray(&self, o: Vec3, d: Vec3) -> f32 {
        let inv = d.recip();
        let mut t = 0.0f32;
        let mut free = false;
        let mut last = o.floor().as_ivec3();
        while t <= R {
            let v = (o + d * t).floor().as_ivec3();
            let Some(c) = self.chunk(v) else { return 1.0 };
            let (lx, ly, lz) = (v.x & 31, v.y & 31, v.z & 31);
            if !c.any || !c.brick(lx, ly, lz) {
                // empty brick (or chunk): jump to its far side
                let s = if c.any { 4 } else { 32 };
                let b = IVec3::new(v.x & !(s - 1), v.y & !(s - 1), v.z & !(s - 1)).as_vec3();
                let far = |b: f32, o: f32, iv: f32| {
                    if iv > 0.0 {
                        (b + s as f32 - o) * iv
                    } else if iv < 0.0 {
                        (b - o) * iv
                    } else {
                        f32::INFINITY
                    }
                };
                let te = far(b.x, o.x, inv.x).min(far(b.y, o.y, inv.y)).min(far(b.z, o.z, inv.z)).max(t);
                last = (o + d * (te - 0.02).max(t)).floor().as_ivec3();
                t = te + 0.02;
                free = true;
            } else if c.bit(li(lx, ly, lz)) {
                // a start inside solid (vertex on a face) may step out within 1.5 voxels
                if free || t > 1.5 {
                    return if self.sky_above(last) { BOUNCE } else { 0.0 };
                }
                t += STEP;
            } else {
                free = true;
                last = v;
                t += STEP;
            }
        }
        1.0
    }
    /// Cosine-weighted sky visibility at surface point `p` (voxel units) with unit normal `n`,
    /// saturated outside [SHUT, OPEN] (it stops tracing once the answer is settled).
    pub fn vis(&self, p: Vec3, n: Vec3) -> f32 {
        let o = p + n * 0.5;
        let ds = dirs();
        let mut w = [0f32; NDIR];
        let mut wsum = 0.0;
        for (i, d) in ds.iter().enumerate() {
            let c = d.dot(n);
            if c > 0.02 {
                w[i] = c;
                wsum += c;
            }
        }
        if wsum <= 0.0 {
            return 1.0;
        }
        let (mut got, mut left) = (0.0, wsum);
        for (i, d) in ds.iter().enumerate() {
            if w[i] == 0.0 {
                continue;
            }
            left -= w[i];
            got += w[i] * self.ray(o, *d);
            if got >= OPEN * wsum {
                return 1.0;
            }
            if got + left <= SHUT * wsum {
                return 0.0;
            }
        }
        got / wsum
    }
    /// Factor on indirect light at `p` (voxel units), normal `n`.
    pub fn factor(&self, p: Vec3, n: Vec3) -> f32 {
        remap(self.vis(p, n))
    }
}

/// WP_NO_SKYVIS=1 turns the sky term off (A/B shots).
fn off() -> bool {
    static S: OnceLock<bool> = OnceLock::new();
    *S.get_or_init(|| std::env::var("WP_NO_SKYVIS").is_ok_and(|v| v == "1"))
}

/// Building, roof and arch meshes: AO in `col.r` times the sky factor. `origin` is the mesh
/// origin in voxel units. Vertices sharing a half-voxel spot and quarter-step normal share one
/// evaluation (the key alone decides it, so results do not depend on vertex order).
pub fn shade_ao(md: &mut MeshData, f: &SkyField, origin: Vec3) {
    if off() || md.pos.is_empty() {
        return;
    }
    let mut cache: HashMap<[i32; 6], f32> = HashMap::with_capacity(md.pos.len() / 3);
    for i in 0..md.pos.len() {
        let qp = ((origin + Vec3::from(md.pos[i]) / VOXEL) * 2.0).round();
        let qn = (Vec3::from(md.nrm[i]) * 4.0).round();
        let key = [qp.x as i32, qp.y as i32, qp.z as i32, qn.x as i32, qn.y as i32, qn.z as i32];
        let k = *cache.entry(key).or_insert_with(|| f.factor(qp * 0.5, qn.normalize_or_zero()));
        md.col[i][0] *= k;
    }
}

/// Terrain: the material weights fill all 8 colour/uv channels, but they sum to 1, so weight 7
/// is rebuilt as 1 - sum(others) (voxel.wesl, grass.rs) and `uv1.y` carries the darkening
/// 1 - factor instead (0 = unchanged, which also keeps other meshes on the terrain material
/// that leave uv1.y at 0 unchanged).
pub fn shade_terrain(md: &mut MeshData, f: &SkyField, origin: Vec3) {
    for i in 0..md.pos.len() {
        let k = if off() { 1.0 } else { f.factor(origin + Vec3::from(md.pos[i]) / VOXEL, Vec3::from(md.nrm[i])) };
        md.uv1[i][1] = 1.0 - k;
    }
}

/// Arch pieces (world-space meshes): AO times the sky factor from the voxel world around them.
pub fn shade_arch(w: &World, md: &mut MeshData, lo: Vec3, hi: Vec3) {
    if off() || md.pos.is_empty() {
        return;
    }
    let t0 = std::time::Instant::now();
    let f = SkyField::around(w, lo, hi);
    shade_ao(md, &f, Vec3::ZERO);
    static P: [std::sync::atomic::AtomicU64; 3] = [const { std::sync::atomic::AtomicU64::new(0) }; 3];
    use std::sync::atomic::Ordering::Relaxed;
    P[1].fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
    P[2].fetch_add(md.pos.len() as u64, Relaxed);
    let n = P[0].fetch_add(1, Relaxed) + 1;
    if n % 64 == 0 {
        let ms = P[1].load(Relaxed) as f64 / 1e6;
        bevy::log::info!("sky arch: {n} pieces, {:.2} ms/piece, {:.2} us/vertex", ms / n as f64, ms * 1e3 / P[2].load(Relaxed).max(1) as f64);
    }
}

/// Factor on indirect light (multiply AO by it) at world point `p` (metres), normal `n`.
/// Builds a field per call: batch callers use `SkyField::around` + `factor`.
#[allow(dead_code)]
pub fn sky_vis(w: &World, p: Vec3, n: Vec3) -> f32 {
    SkyField::around(w, p, p).factor(p / VOXEL, n.normalize_or_zero())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(solid: impl Fn(IVec3) -> bool, lo: IVec3, hi: IVec3) -> World {
        let mut w = World { chunks: Default::default(), dirty: Default::default(), edited: Default::default(), base: None, ..Default::default() };
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    let p = IVec3::new(x, y, z);
                    if solid(p) {
                        w.set_raw(p, Vox { mat: 11, den: 255 });
                    }
                }
            }
        }
        w
    }

    /// Ground at y < 40 over x, z in [0, 160), a 20-voxel cliff at x >= 100.
    fn open() -> World {
        world(|p| p.y < 40 || (p.x >= 100 && p.y < 60), IVec3::ZERO, IVec3::new(160, 96, 160))
    }

    /// A closed stone room (walls 2 thick) standing on the open ground; `door` cuts the -x wall.
    fn room(door: bool) -> World {
        world(
            |p| {
                let shell = (36..60).contains(&p.x) && (40..54).contains(&p.y) && (36..60).contains(&p.z);
                let inner = (38..58).contains(&p.x) && (40..52).contains(&p.y) && (38..58).contains(&p.z);
                let gap = door && p.x < 38 && (40..50).contains(&p.y) && (40..56).contains(&p.z);
                p.y < 40 || (shell && !inner && !gap)
            },
            IVec3::ZERO,
            IVec3::new(160, 96, 160),
        )
    }

    #[test]
    fn open_ground_is_unchanged() {
        let w = open();
        let f = SkyField::for_chunk(&w, IVec3::new(1, 1, 1));
        for x in [33, 40, 50, 60] {
            assert_eq!(f.factor(Vec3::new(x as f32 + 0.3, 40.0, 48.5), Vec3::Y), 1.0, "floor at x {x}");
        }
        let fc = SkyField::for_chunk(&w, IVec3::new(3, 1, 1));
        assert_eq!(fc.factor(Vec3::new(100.0, 50.0, 112.5), -Vec3::X), 1.0, "cliff face");
        assert_eq!(fc.factor(Vec3::new(99.5, 40.0, 112.5), Vec3::Y), 1.0, "cliff foot");
    }

    #[test]
    fn closed_room_is_dark_and_door_lights_it() {
        let w = room(false);
        let f = SkyField::for_chunk(&w, IVec3::new(1, 1, 1));
        let mid = f.factor(Vec3::new(48.5, 40.0, 48.5), Vec3::Y);
        assert!(mid < DARK + 0.05, "shut room floor {mid}");
        let wall = f.factor(Vec3::new(58.0, 45.0, 48.5), -Vec3::X);
        assert!(wall < DARK + 0.05, "shut room wall {wall}");
        let w = room(true);
        let f = SkyField::for_chunk(&w, IVec3::new(1, 1, 1));
        let near = f.factor(Vec3::new(39.5, 40.0, 48.5), Vec3::Y);
        let far = f.factor(Vec3::new(56.5, 40.0, 48.5), Vec3::Y);
        assert!(near > far + 0.1 && near > DARK + 0.1, "door side {near} vs back {far}");
        assert!(far < 0.6, "back of the room stays dark: {far}");
    }

    /// The two chunks that share a border vertex must compute the same factor.
    #[test]
    fn borders_agree() {
        let w = room(true);
        let (a, b) = (SkyField::for_chunk(&w, IVec3::new(1, 1, 1)), SkyField::for_chunk(&w, IVec3::new(2, 1, 1)));
        let (c, d) = (SkyField::for_chunk(&w, IVec3::new(1, 1, 1)), SkyField::for_chunk(&w, IVec3::new(1, 2, 1)));
        for i in 0..40 {
            let z = 36.0 + i as f32 * 0.55;
            let n = Vec3::new(-0.3, 0.8, 0.2 + 0.01 * i as f32).normalize();
            let p = Vec3::new(64.0, 40.0 + (i % 7) as f32, z);
            assert_eq!(a.vis(p, n), b.vis(p, n), "x border at z {z}");
            let q = Vec3::new(40.0 + i as f32 * 0.5, 64.0, z);
            assert_eq!(c.vis(q, n), d.vis(q, n), "y border at x {}", q.x);
        }
    }

    /// cargo test --bin worldplanner sky_speed -- --nocapture
    #[test]
    fn sky_speed() {
        let w = room(true);
        let f = SkyField::for_chunk(&w, IVec3::new(1, 1, 1));
        let t0 = std::time::Instant::now();
        let mut s = 0.0;
        let mut n = 0;
        for z in 32..64 {
            for x in 32..64 {
                for (p, nn) in [(Vec3::new(x as f32 + 0.5, 40.0, z as f32 + 0.5), Vec3::Y), (Vec3::new(x as f32 + 0.5, 46.0, z as f32 + 0.5), Vec3::new(0.6, 0.0, 0.8))] {
                    s += f.factor(p, nn);
                    n += 1;
                }
            }
        }
        let us = t0.elapsed().as_secs_f64() * 1e6 / n as f64;
        println!("sky factor: {us:.2} us/vertex over {n} vertices (mean {:.3})", s / n as f32);
    }
}
