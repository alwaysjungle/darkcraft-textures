//! Chunk meshing. Terrain voxels -> surface nets (smooth). Building voxels -> chamfered
//! blocks with per-corner AO (sharp, bevelled convex edges). Both read one padded copy so they meet without seams.

use crate::voxel::{family, Family, Vox, World, CS, VOXEL};
use bevy::math::{IVec3, Vec3};

pub mod sky;
pub mod craft;

#[derive(Default)]
pub struct MeshData {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    /// terrain: material weights 0-3; building: (ao, tone, 0, 1)
    pub col: Vec<[f32; 4]>,
    /// terrain: weights 4-5; building: (texture layer, 0)
    pub uv0: Vec<[f32; 2]>,
    /// terrain: weights 6-7
    pub uv1: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
}
impl MeshData {
    pub fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }
}

const P: i32 = CS + 3; // padded range [-1, CS+1]
/// Roof margin: roof occupancy is read this far past the chunk so the relaxed roof net
/// agrees across chunk borders (relaxation passes must stay <= RM - 2).
const RM: i32 = 8;
const RE: i32 = CS + 2 * RM + 1; // roof range [-RM, CS+RM]
const ROOF_RELAX: usize = 6;

/// Padded voxel snapshot of one chunk (owned, so meshing can run on another thread).
pub struct Pad {
    v: Vec<Vox>,
    /// roof material (0 = none) over [-RM, CS+RM]; empty when the pad holds no roof voxel
    roof: Vec<u8>,
    /// occupancy around the chunk for the large-scale sky term (sky.rs)
    sky: sky::SkyField,
    /// per axis: the -x/-y/-z neighbour is a known-empty chunk (never stored, never meshed), so
    /// this chunk also meshes the terrain edges that cross from it (it owns them otherwise)
    own: [bool; 3],
    /// the craft terrain's chunk data: Some only with a craft medium on (mesher/craft, K1)
    craft: Option<std::sync::Arc<craft::Snap>>,
}

/// Roof materials around chunk origin `o` over the wide margin.
fn roof_ext(get: impl Fn(IVec3) -> Vox) -> Vec<u8> {
    let mut r = Vec::with_capacity((RE * RE * RE) as usize);
    for z in -RM..=CS + RM {
        for y in -RM..=CS + RM {
            for x in -RM..=CS + RM {
                let v = get(IVec3::new(x, y, z));
                r.push(if is_roof(v) { v.mat } else { 0 });
            }
        }
    }
    r
}
impl Pad {
    #[inline]
    fn at(&self, x: i32, y: i32, z: i32) -> Vox {
        self.v[((x + 1) + P * ((y + 1) + P * (z + 1))) as usize]
    }
    #[inline]
    fn solid(&self, x: i32, y: i32, z: i32) -> bool {
        self.at(x, y, z).solid()
    }

}

fn vhash(p: IVec3) -> f32 {
    crate::voxel::hash01(p, 99)
}

pub fn snapshot(w: &World, key: IVec3) -> Pad {
    let t0 = std::time::Instant::now();
    let pad = snapshot_inner(w, key);
    PERF_SNAP.add(t0);
    pad
}

/// Mesher timing (ns totals), logged every 128 chunks so shot runs report ms per chunk.
struct Perf(std::sync::atomic::AtomicU64, std::sync::atomic::AtomicU64);
impl Perf {
    const fn new() -> Self {
        Self(std::sync::atomic::AtomicU64::new(0), std::sync::atomic::AtomicU64::new(0))
    }
    fn add(&self, t0: std::time::Instant) -> u64 {
        use std::sync::atomic::Ordering::Relaxed;
        self.1.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed);
        self.0.fetch_add(1, Relaxed) + 1
    }
    fn avg_ms(&self) -> f64 {
        use std::sync::atomic::Ordering::Relaxed;
        self.1.load(Relaxed) as f64 / self.0.load(Relaxed).max(1) as f64 / 1e6
    }
}
static PERF_SNAP: Perf = Perf::new();
static PERF_BUILD: Perf = Perf::new();
static PERF_SKY: Perf = Perf::new();

fn snapshot_inner(w: &World, key: IVec3) -> Pad {
    let o = key * CS;
    // a chunk at a time (`read_block`): ~27 map lookups, not one per padded voxel
    let v = w.read_block(o - IVec3::ONE, P);
    let roof = if v.iter().any(|&x| is_roof(x)) {
        w.read_block(o - IVec3::splat(RM), RE).into_iter().map(|x| if is_roof(x) { x.mat } else { 0 }).collect()
    } else {
        Vec::new()
    };
    let own = std::array::from_fn(|a| {
        let mut n = key;
        n[a] -= 1;
        w.empty.contains(&n) && !w.chunks.contains_key(&n)
    });
    let cs = craft::snap(key, w, &v);
    Pad { v, roof, sky: sky::SkyField::for_chunk(w, key), own, craft: cs }
}

/// (terrain, building, roof) meshes from a snapshot.
pub fn build_pad(pad: &Pad, key: IVec3) -> (MeshData, MeshData, MeshData) {
    let t0 = std::time::Instant::now();
    let o = key * CS;
    let (mut t, mut b, mut r) = match &pad.craft {
        // a craft medium: the terrain is cut as cardboard strata under felt (mesher/craft), drawn
        // with the building material (any layer, a tint and AO per vertex)
        Some(cs) => {
            let mut b = building(pad, o);
            append(&mut b, craft::terrain(pad, o, cs));
            (MeshData::default(), b, roof(pad, o))
        }
        None => (terrain(pad, o), building(pad, o), roof(pad, o)),
    };
    // large-scale sky visibility -> indirect light only (sky.rs)
    let ts = std::time::Instant::now();
    let ov = o.as_vec3();
    sky::shade_terrain(&mut t, &pad.sky, ov);
    sky::shade_ao(&mut b, &pad.sky, ov);
    sky::shade_ao(&mut r, &pad.sky, ov);
    PERF_SKY.add(ts);
    let n = PERF_BUILD.add(t0);
    if n % 128 == 0 {
        bevy::log::info!(
            "mesher perf: {} chunks | build {:.2} ms/chunk (worker, sky {:.2}) | snapshot {:.3} ms/chunk (main)",
            n,
            PERF_BUILD.avg_ms(),
            PERF_SKY.avg_ms(),
            PERF_SNAP.avg_ms()
        );
    }
    (t, b, r)
}

/// Appends mesh `c` to `b` (same vertex format).
fn append(b: &mut MeshData, c: MeshData) {
    let base = b.pos.len() as u32;
    b.pos.extend(c.pos);
    b.nrm.extend(c.nrm);
    b.col.extend(c.col);
    b.uv0.extend(c.uv0);
    b.uv1.extend(c.uv1);
    b.idx.extend(c.idx.into_iter().map(|i| i + base));
}

#[inline]
fn is_roof(v: Vox) -> bool {
    v.solid() && (v.mat == 17 || v.mat == 18)
}

/// Roof voxels (tile, slate) as smooth surfaces. Binary surface nets alone leave a 2:1 or
/// 3:2 staircase as rolled bands, so the net is relaxed (each vertex pulled toward the mean
/// of its mesh neighbours, kept inside its cell) until slopes read as flat planes; ridges
/// and eaves round off by at most half a voxel. The relaxation runs over the wide roof
/// margin (`RM`), so every chunk a roof crosses computes the same border vertices.
fn roof(pad: &Pad, o: IVec3) -> MeshData {
    let mut m = MeshData::default();
    if pad.roof.is_empty() {
        return m;
    }
    let occ = |x: i32, y: i32, z: i32| -> u8 {
        if x < -RM || y < -RM || z < -RM || x > CS + RM || y > CS + RM || z > CS + RM {
            return 0;
        }
        pad.roof[((x + RM) + RE * ((y + RM) + RE * (z + RM))) as usize]
    };
    let nc = RE - 1; // cells [-RM, CS+RM-1]; cell c spans voxel centres c..c+1
    let ci = |x: i32, y: i32, z: i32| ((x + RM) + nc * ((y + RM) + nc * (z + RM))) as usize;
    const CORNERS: [[i32; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
    const EDGES: [[usize; 2]; 12] = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
    let mut cell_vert = vec![u32::MAX; (nc * nc * nc) as usize];
    let mut pos: Vec<Vec3> = Vec::new();
    let mut cell: Vec<IVec3> = Vec::new();
    let mut mat: Vec<u8> = Vec::new();
    let mut gn: Vec<Vec3> = Vec::new();
    for z in -RM..CS + RM {
        for y in -RM..CS + RM {
            for x in -RM..CS + RM {
                let mut f = [0f32; 8];
                let mut inside = 0;
                let mut mm = 17u8;
                for (k, c) in CORNERS.iter().enumerate() {
                    let v = occ(x + c[0], y + c[1], z + c[2]);
                    if v != 0 {
                        f[k] = 1.0;
                        inside += 1;
                        mm = v;
                    }
                }
                if inside == 0 || inside == 8 {
                    continue;
                }
                let mut acc = Vec3::ZERO;
                let mut cnt = 0.0;
                for e in EDGES {
                    if (f[e[0]] > 0.5) != (f[e[1]] > 0.5) {
                        let ca = Vec3::from(CORNERS[e[0]].map(|v| v as f32));
                        let cb = Vec3::from(CORNERS[e[1]].map(|v| v as f32));
                        acc += (ca + cb) * 0.5;
                        cnt += 1.0;
                    }
                }
                let g = Vec3::new(
                    (f[1] + f[3] + f[5] + f[7]) - (f[0] + f[2] + f[4] + f[6]),
                    (f[2] + f[3] + f[6] + f[7]) - (f[0] + f[1] + f[4] + f[5]),
                    (f[4] + f[5] + f[6] + f[7]) - (f[0] + f[1] + f[2] + f[3]),
                );
                cell_vert[ci(x, y, z)] = pos.len() as u32;
                pos.push(Vec3::new(x as f32, y as f32, z as f32) + acc / cnt);
                cell.push(IVec3::new(x, y, z));
                mat.push(mm);
                gn.push((-g).normalize_or(Vec3::Y));
            }
        }
    }
    // every quad of the net over the whole margin: (4 cell vertices, solid side first?)
    let mut quads: Vec<([u32; 4], bool, IVec3, usize)> = Vec::new();
    for z in -RM..CS + RM {
        for y in -RM..CS + RM {
            for x in -RM..CS + RM {
                let sa = occ(x, y, z) != 0;
                for axis in 0..3 {
                    let mut q = [x, y, z];
                    q[axis] += 1;
                    if q[axis] >= CS + RM {
                        continue;
                    }
                    let sb = occ(q[0], q[1], q[2]) != 0;
                    if sa == sb {
                        continue;
                    }
                    let (e1, e2) = match axis {
                        0 => (1, 2),
                        1 => (2, 0),
                        _ => (0, 1),
                    };
                    let mut ok = true;
                    let mut cv = |d1: i32, d2: i32| {
                        let mut c = [x, y, z];
                        c[e1] -= d1;
                        c[e2] -= d2;
                        if c[e1] < -RM || c[e2] < -RM {
                            ok = false;
                            return 0;
                        }
                        let k = cell_vert[ci(c[0], c[1], c[2])];
                        if k == u32::MAX {
                            ok = false;
                        }
                        k
                    };
                    let qv = [cv(1, 1), cv(0, 1), cv(0, 0), cv(1, 0)];
                    if ok {
                        quads.push((qv, sa, IVec3::new(x, y, z), axis));
                    }
                }
            }
        }
    }
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); pos.len()];
    for (qv, _, _, _) in &quads {
        for k in 0..4 {
            let (a, b) = (qv[k], qv[(k + 1) % 4]);
            if !adj[a as usize].contains(&b) {
                adj[a as usize].push(b);
                adj[b as usize].push(a);
            }
        }
    }
    for _ in 0..ROOF_RELAX {
        let prev = pos.clone();
        for i in 0..pos.len() {
            if adj[i].is_empty() {
                continue;
            }
            let mut acc = Vec3::ZERO;
            for &j in &adj[i] {
                acc += prev[j as usize];
            }
            let c = cell[i].as_vec3();
            pos[i] = (acc / adj[i].len() as f32).clamp(c + 0.02, c + 0.98);
        }
    }
    // smooth normals from the relaxed net (area weighted), oriented away from the roof solid
    let mut nacc = vec![Vec3::ZERO; pos.len()];
    for (qv, sa, _, _) in &quads {
        let t = if *sa { [[qv[0], qv[1], qv[2]], [qv[0], qv[2], qv[3]]] } else { [[qv[0], qv[2], qv[1]], [qv[0], qv[3], qv[2]]] };
        for tri in t {
            let (a, b, c) = (pos[tri[0] as usize], pos[tri[1] as usize], pos[tri[2] as usize]);
            let fnrm = (b - a).cross(c - a);
            for k in tri {
                nacc[k as usize] += fnrm;
            }
        }
    }
    let mut out = vec![u32::MAX; pos.len()];
    let mut emit = |m: &mut MeshData, i: u32| -> u32 {
        let i = i as usize;
        if out[i] == u32::MAX {
            out[i] = m.pos.len() as u32;
            let mut n = nacc[i].normalize_or(gn[i]);
            if n.dot(gn[i]) < 0.0 {
                n = -n;
            }
            m.pos.push(((pos[i] + 0.5) * VOXEL).into());
            m.nrm.push(n.into());
            m.col.push([1.0, vhash(o + cell[i]), 0.0, 1.0]);
            m.uv0.push([crate::textures::layer_of(mat[i]) as f32, 0.0]);
            m.uv1.push([0.0, 0.0]);
        }
        out[i]
    };
    for (qv, sa, at, axis) in &quads {
        if at.x < 0 || at.y < 0 || at.z < 0 || at.x >= CS || at.y >= CS || at.z >= CS {
            continue;
        }
        // a roof face against another building voxel is hidden inside the wall
        let mut q = [at.x, at.y, at.z];
        q[*axis] += 1;
        let other = if *sa { pad.at(q[0], q[1], q[2]) } else { pad.at(at.x, at.y, at.z) };
        if other.solid() && family(other.mat) == Family::Building {
            continue;
        }
        let [a, b, c, d] = qv.map(|i| emit(&mut m, i));
        if *sa {
            m.idx.extend([a, b, c, a, c, d]);
        } else {
            m.idx.extend([a, c, b, a, d, c]);
        }
    }
    m
}

// ---------------- terrain: surface nets ----------------

/// Surface-nets field of a voxel: building counts fully solid, terrain uses density.
#[inline]
fn field_of(v: Vox) -> f32 {
    match family(v.mat) {
        Family::Building if v.solid() => 1.0,
        Family::Terrain => v.den as f32 / 255.0,
        _ => 0.0,
    }
}

fn terrain(pad: &Pad, _o: IVec3) -> MeshData {
    let mut m = MeshData::default();
    // the field of every padded voxel, once (pass 1 reads each up to 8 times, pass 2 twice)
    let fld: Vec<f32> = pad.v.iter().map(|&v| field_of(v)).collect();
    // all inside or all outside: no surface anywhere in this chunk
    let first = fld[0] >= 0.5;
    if fld.iter().all(|&f| (f >= 0.5) == first) {
        return m;
    }
    let fat = |x: i32, y: i32, z: i32| fld[((x + 1) + P * ((y + 1) + P * (z + 1))) as usize];
    let n = CS + 1; // cells -1..CS
    let mut cell_vert = vec![u32::MAX; (n * n * n) as usize];
    let ci = |x: i32, y: i32, z: i32| ((x + 1) + n * ((y + 1) + n * (z + 1))) as usize;
    const CORNERS: [[i32; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
    const EDGES: [[usize; 2]; 12] = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];

    // pass 1: a vertex per sign-changing cell
    for z in -1..CS {
        for y in -1..CS {
            for x in -1..CS {
                let mut f = [0f32; 8];
                let mut inside = 0;
                for (k, c) in CORNERS.iter().enumerate() {
                    f[k] = fat(x + c[0], y + c[1], z + c[2]);
                    if f[k] >= 0.5 {
                        inside += 1;
                    }
                }
                if inside == 0 || inside == 8 {
                    continue;
                }
                let mut acc = Vec3::ZERO;
                let mut cnt = 0.0;
                for e in EDGES {
                    let (a, b) = (f[e[0]], f[e[1]]);
                    if (a >= 0.5) != (b >= 0.5) {
                        let t = ((0.5 - a) / (b - a)).clamp(0.0, 1.0);
                        let ca = Vec3::from(CORNERS[e[0]].map(|v| v as f32));
                        let cb = Vec3::from(CORNERS[e[1]].map(|v| v as f32));
                        acc += ca + (cb - ca) * t;
                        cnt += 1.0;
                    }
                }
                let mut off = acc / cnt;
                // A cell touching blocks: the block-air quads are skipped (blocks draw their own
                // grid faces), so the skin must END on a block face. Along each axis where the
                // block corners lie on one side, keep the vertex on the block side of the face
                // plane (0.5). Unclamped, the skin stopped up to a quarter voxel short of the face
                // or floated above a block top: slits and wedges through which the sky showed.
                let (mut blo, mut bhi, mut blk) = ([1i32; 3], [0i32; 3], false);
                for c in CORNERS.iter() {
                    let v = pad.at(x + c[0], y + c[1], z + c[2]);
                    if v.solid() && family(v.mat) == Family::Building {
                        blk = true;
                        for a in 0..3 {
                            blo[a] = blo[a].min(c[a]);
                            bhi[a] = bhi[a].max(c[a]);
                        }
                    }
                }
                if blk {
                    for a in 0..3 {
                        if blo[a] == 1 {
                            off[a] = off[a].max(0.5); // blocks only on the + side
                        } else if bhi[a] == 0 {
                            off[a] = off[a].min(0.5); // blocks only on the - side
                        }
                    }
                }
                let g = Vec3::new(
                    (f[1] + f[3] + f[5] + f[7]) - (f[0] + f[2] + f[4] + f[6]),
                    (f[2] + f[3] + f[6] + f[7]) - (f[0] + f[1] + f[4] + f[5]),
                    (f[4] + f[5] + f[6] + f[7]) - (f[0] + f[1] + f[2] + f[3]),
                );
                let nrm = (-g).normalize_or(Vec3::Y);
                // material weights: density-weighted terrain materials of the 8 corners
                let mut wts = [0f32; 8];
                let mut wsum = 0.0;
                for c in CORNERS.iter() {
                    let vx = pad.at(x + c[0], y + c[1], z + c[2]);
                    if family(vx.mat) == Family::Terrain && vx.den > 0 {
                        let l = crate::textures::layer_of(vx.mat) as usize;
                        if l < 8 {
                            wts[l] += vx.den as f32;
                            wsum += vx.den as f32;
                        }
                    }
                }
                if wsum == 0.0 {
                    // a cell around building voxels (the field counts them solid) has no terrain
                    // corner: take the nearest terrain's materials so it blends into the ground
                    // instead of falling back to bright cliff rock
                    for dz in -1..=2 {
                        for dy in -1..=2 {
                            for dx in -1..=2 {
                                let q = [(x + dx).clamp(-1, CS + 1), (y + dy).clamp(-1, CS + 1), (z + dz).clamp(-1, CS + 1)];
                                let vx = pad.at(q[0], q[1], q[2]);
                                if family(vx.mat) == Family::Terrain && vx.den > 0 {
                                    let l = crate::textures::layer_of(vx.mat) as usize;
                                    if l < 8 {
                                        wts[l] += vx.den as f32;
                                        wsum += vx.den as f32;
                                    }
                                }
                            }
                        }
                    }
                }
                if wsum > 0.0 {
                    for w in &mut wts {
                        *w /= wsum;
                    }
                } else {
                    wts[2] = 1.0;
                }
                let p = (Vec3::new(x as f32, y as f32, z as f32) + 0.5 + off) * VOXEL;
                cell_vert[ci(x, y, z)] = m.pos.len() as u32;
                m.pos.push(p.into());
                m.nrm.push(nrm.into());
                m.col.push([wts[0], wts[1], wts[2], wts[3]]);
                m.uv0.push([wts[4], wts[5]]);
                m.uv1.push([wts[6], wts[7]]);
            }
        }
    }

    // pass 2: a quad per sign-changing terrain edge owned by this chunk: the edges from its own
    // voxels toward +x/+y/+z, plus the edges into it from a known-empty -x/-y/-z neighbour
    // (`Pad::own`: an empty chunk is never meshed, so the faces it owned were holes)
    let mut edge = |x: i32, y: i32, z: i32, axis: usize| {
        let a = fat(x, y, z);
        let mut q = [x, y, z];
        q[axis] += 1;
        let b = fat(q[0], q[1], q[2]);
        let (sa, sb) = (a >= 0.5, b >= 0.5);
        if sa == sb {
            return;
        }
        // the solid side must be terrain (building draws its own faces)
        let solid_v = if sa { pad.at(x, y, z) } else { pad.at(q[0], q[1], q[2]) };
        if family(solid_v.mat) == Family::Building {
            return;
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
            return;
        }
        if sa {
            m.idx.extend([q0, q1, q2, q0, q2, q3]);
        } else {
            m.idx.extend([q0, q2, q1, q0, q3, q2]);
        }
    };
    for z in 0..CS {
        for y in 0..CS {
            for x in 0..CS {
                for axis in 0..3 {
                    edge(x, y, z, axis);
                }
            }
        }
    }
    for axis in 0..3 {
        if !pad.own[axis] {
            continue;
        }
        for u in 0..CS {
            for v in 0..CS {
                let mut p = [0; 3];
                p[axis] = -1;
                p[(axis + 1) % 3] = u;
                p[(axis + 2) % 3] = v;
                edge(p[0], p[1], p[2], axis);
            }
        }
    }
    m
}

// ---------------- building: chamfered blocks with AO ----------------
//
// Every convex block edge (two exposed faces of one voxel) gets a real chamfer strip, and three
// exposed faces meet in a corner triangle. A face shrinks only along its own chamfered edges, so
// coplanar neighbours stay one flat wall. Where a chamfer runs into a solid neighbour it either
// continues (the neighbour has the same exposed edge), mitres into an in-plane inside corner (the
// corner cell notches its face and fills the mitre), or ends in a broach stop that climbs back to
// the arris corner. Every vertex is a grid vertex plus an exact offset in {-B, 0, B} (+ a jitter
// that depends only on that grid vertex), so neighbouring voxels emit bit-identical shared
// vertices: watertight, no T-junctions (see the tests at the bottom).

const DIRS: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
/// In-plane axes (u, w) of a face whose normal lies on axis a; (u, w, a) is right-handed.
const UW: [(usize, usize); 3] = [(1, 2), (2, 0), (0, 1)];
/// Face corners in (u, w), counter-clockwise seen from outside a +axis face.
const KC: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
/// Chamfer width on convex block edges, in voxel units (0.05 m).
const BEVEL: f32 = 0.05 / VOXEL;
/// Max per-axis corner jitter for Rubble Stone / Moss Stone, in voxel units (0.018 m).
const JITTER: f32 = 0.018 / VOXEL;

/// `WP_NO_BEVEL=1` meshes plain cubes again (A/B switch for looks and perf).
fn bevel_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("WP_NO_BEVEL").is_none())
}

#[inline]
fn dv(i: usize) -> IVec3 {
    IVec3::from_array(DIRS[i])
}
/// Direction index of the high (c = 1) or low (c = 0) side of `axis`.
#[inline]
fn di(axis: usize, c: i32) -> usize {
    axis * 2 + (c != 1) as usize
}
/// Exact chamfer offset along `axis`, from corner side `c` (0/1) toward the voxel interior.
#[inline]
fn inset(axis: usize, c: i32) -> Vec3 {
    let mut v = Vec3::ZERO;
    v[axis] = if c == 1 { -BEVEL } else { BEVEL };
    v
}
#[inline]
fn vat(pad: &Pad, p: IVec3) -> Vox {
    pad.at(p.x, p.y, p.z)
}
/// Occupancy for the block mesher: does the voxel at `p` hide the block face that touches it?
/// A partial-density terrain voxel (ISO <= den < 255) is solid, but its surface-net skin sits
/// inside it at the 0.5 crossing, short of the block face. Hiding the face there opened
/// wedge-shaped holes along every terrain/block junction (the crypt-mouth "white wedges" were
/// the sky seen through blocks). Only full terrain (den 255, whose skin reaches the face plane)
/// and other blocks hide a face; the face drawn under a partial voxel is covered by the skin.
#[inline]
fn sol(pad: &Pad, p: IVec3) -> bool {
    let v = pad.at(p.x, p.y, p.z);
    v.solid() && (v.den == 255 || family(v.mat) != Family::Terrain)
}
/// Voxels meshed by `building()` (roof tile/slate go to `roof()`).
#[inline]
fn bm(v: Vox) -> bool {
    v.solid() && family(v.mat) == Family::Building && !is_roof(v)
}

/// AO of face `d` of `cell` at its corner grid vertex `p` (samples the layer in front).
fn ao_at(pad: &Pad, cell: IVec3, d: usize, p: IVec3) -> f32 {
    let (u, w) = UW[d / 2];
    let n = cell + dv(d);
    let c = p - cell;
    let mut su = IVec3::ZERO;
    su[u] = if c[u] == 1 { 1 } else { -1 };
    let mut sw = IVec3::ZERO;
    sw[w] = if c[w] == 1 { 1 } else { -1 };
    let b1 = sol(pad, n + su) as i32;
    let b2 = sol(pad, n + sw) as i32;
    let b3 = sol(pad, n + su + sw) as i32;
    let lvl = if b1 == 1 && b2 == 1 { 0 } else { 3 - (b1 + b2 + b3) };
    [0.50, 0.68, 0.84, 1.0][lvl as usize]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum End {
    /// the end face is exposed too: corner triangle
    Corner,
    /// strip runs to the cell boundary (the neighbour continues it, or the corner cell mitres it)
    Open,
    /// broach stop back up to the arris corner
    Stop,
}

/// How the chamfer between exposed faces `d` and `e` of voxel `v` ends toward direction `s`.
/// Symmetric in `d`/`e`, and the neighbour sees the same answer from its side.
fn end_type(pad: &Pad, v: IVec3, d: usize, e: usize, s: usize) -> End {
    let k = v + dv(s);
    let kv = vat(pad, k);
    // same occupancy as the face test (`sol`): a face toward partial terrain is exposed
    if !sol(pad, k) {
        return End::Corner;
    }
    if !bm(kv) {
        return End::Stop;
    }
    let (kd, ke) = (k + dv(d), k + dv(e));
    let (od, oe) = (!sol(pad, kd), !sol(pad, ke));
    if od && oe {
        return End::Open;
    }
    // inside corner in the d plane (or the e plane): cell k notches and mitres both chamfers
    if od && bm(vat(pad, ke)) && !sol(pad, ke + dv(d)) {
        return End::Open;
    }
    if oe && bm(vat(pad, kd)) && !sol(pad, kd + dv(e)) {
        return End::Open;
    }
    End::Stop
}

/// Face `d` of voxel `k` has an in-plane inside corner toward `a` and `b`: both neighbours are
/// solid with face `d` exposed and the diagonal is open, so their chamfers mitre in this cell.
fn notch(pad: &Pad, k: IVec3, d: usize, a: usize, b: usize) -> bool {
    let (ka, kb) = (k + dv(a), k + dv(b));
    bm(vat(pad, ka)) && bm(vat(pad, kb)) && !sol(pad, ka + dv(b)) && !sol(pad, ka + dv(d)) && !sol(pad, kb + dv(d))
}

/// Deterministic jitter of grid vertex `p`, only where every solid voxel around it is Rubble
/// Stone or Moss Stone, so all voxels sharing the vertex move it together (still watertight).
fn jitter(pad: &Pad, o: IVec3, p: IVec3) -> Vec3 {
    for dz in -1..=0 {
        for dy in -1..=0 {
            for dx in -1..=0 {
                let v = pad.at(p.x + dx, p.y + dy, p.z + dz);
                if v.solid() && !(bm(v) && matches!(v.mat, 10 | 19)) {
                    return Vec3::ZERO;
                }
            }
        }
    }
    let g = o + p;
    let r = |seed: u32| (vhash_s(g, seed) * 2.0 - 1.0) * JITTER;
    Vec3::new(r(501), r(502), r(503))
}
#[inline]
fn vhash_s(p: IVec3, seed: u32) -> f32 {
    crate::voxel::hash01(p, seed)
}

/// One building vertex: grid vertex, exact offset (voxel units), AO.
type Bv = (IVec3, Vec3, f32);

struct Emit<'a> {
    m: &'a mut MeshData,
    pad: &'a Pad,
    o: IVec3,
    layer: f32,
    tone: f32,
    jit: bool,
}
impl Emit<'_> {
    /// Push one flat-shaded polygon; triangles are re-wound to face `nrm`.
    fn poly(&mut self, vs: &[Bv], tris: &[[u8; 3]], nrm: Vec3) {
        let q = |i: u8| vs[i as usize].0.as_vec3() + vs[i as usize].1;
        let t = tris[0];
        let flip = (q(t[1]) - q(t[0])).cross(q(t[2]) - q(t[0])).dot(nrm) < 0.0;
        let start = self.m.pos.len() as u32;
        for &(p, off, ao) in vs {
            let mut l = p.as_vec3() + off;
            if self.jit {
                l += jitter(self.pad, self.o, p);
            }
            self.m.pos.push((l * VOXEL).to_array());
            self.m.nrm.push(nrm.to_array());
            self.m.col.push([ao, self.tone, 0.0, 1.0]);
            self.m.uv0.push([self.layer, 0.0]);
            self.m.uv1.push([0.0, 0.0]);
        }
        for t in tris {
            let (b, c) = if flip { (t[2], t[1]) } else { (t[1], t[2]) };
            self.m.idx.extend([start + t[0] as u32, start + b as u32, start + c as u32]);
        }
    }
    /// Quad split along the diagonal that keeps AO smooth (as the old cube mesher did).
    fn quad(&mut self, vs: [Bv; 4], nrm: Vec3) {
        let tris: [[u8; 3]; 2] = if vs[0].2 + vs[2].2 < vs[1].2 + vs[3].2 { [[1, 2, 3], [1, 3, 0]] } else { [[0, 1, 2], [0, 2, 3]] };
        self.poly(&vs, &tris, nrm);
    }
}

fn building(pad: &Pad, o: IVec3) -> MeshData {
    building_with(pad, o, bevel_on())
}

fn building_with(pad: &Pad, o: IVec3, bev: bool) -> MeshData {
    let mut m = MeshData::default();
    for z in 0..CS {
        for y in 0..CS {
            for x in 0..CS {
                let v = pad.at(x, y, z);
                if !bm(v) {
                    continue;
                }
                let vp = IVec3::new(x, y, z);
                let ex: [bool; 6] = std::array::from_fn(|i| !sol(pad, vp + dv(i)));
                if !ex.contains(&true) {
                    continue;
                }
                let mut em = Emit {
                    m: &mut m,
                    pad,
                    o,
                    layer: crate::textures::layer_of(v.mat) as f32,
                    tone: vhash(o + vp),
                    jit: bev && JITTER > 0.0 && matches!(v.mat, 10 | 19),
                };
                block(&mut em, vp, &ex, bev);
            }
        }
    }
    m
}

/// All surface pieces of one building voxel: faces, chamfer strips (+ stops), corners, mitres.
fn block(em: &mut Emit, vp: IVec3, ex: &[bool; 6], bev: bool) {
    let pad = em.pad;
    for d in 0..6 {
        if !ex[d] {
            continue;
        }
        let ax = d / 2;
        let (u, w) = UW[ax];
        let ca = (d % 2 == 0) as i32;
        // face outline: up to 3 vertices per corner, CCW in (u, w); qi = the corner's core vertex
        let mut ring: [Bv; 12] = [(IVec3::ZERO, Vec3::ZERO, 0.0); 12];
        let mut n = 0usize;
        let mut qi = [0usize; 4];
        let mut notches = [(IVec3::ZERO, 0usize, 0usize, 0f32); 4];
        let mut nn = 0usize;
        for (k, &(cu, cw)) in KC.iter().enumerate() {
            let mut c = IVec3::ZERO;
            c[ax] = ca;
            c[u] = cu;
            c[w] = cw;
            let p = vp + c;
            let ao = ao_at(pad, vp, d, p);
            let (du, dw) = (di(u, cu), di(w, cw));
            let (bu, bw) = (bev && ex[du], bev && ex[dw]);
            let (iu, iw) = (inset(u, cu), inset(w, cw));
            // corners 0 and 2 are entered along the u edge, 1 and 3 along the w edge
            let enter_u = k % 2 == 0;
            let z = Vec3::ZERO;
            let (cv, cnt, q): ([Vec3; 3], usize, usize) = if bu && bw {
                ([iu + iw, z, z], 1, 0)
            } else if bu || bw {
                let (e, s) = if bu { (du, dw) } else { (dw, du) };
                if end_type(pad, vp, d, e, s) == End::Stop {
                    // inset end of the chamfered edge, then the arris corner the stop climbs to
                    if enter_u == bu { ([iu + iw, z, z], 2, 0) } else { ([z, iu + iw, z], 2, 1) }
                } else {
                    ([if bu { iu } else { iw }, z, z], 1, 0)
                }
            } else if bev && notch(pad, vp, d, du, dw) {
                notches[nn] = (p, du, dw, ao);
                nn += 1;
                if enter_u { ([iw, iu + iw, iu], 3, 1) } else { ([iu, iu + iw, iw], 3, 1) }
            } else {
                ([z, z, z], 1, 0)
            };
            qi[k] = n + q;
            for off in &cv[..cnt] {
                ring[n] = (p, *off, ao);
                n += 1;
            }
        }
        // core quad (convex) + fans out to the extra outline vertices on each side
        let mut tris = [[0u8; 3]; 10];
        let qa = |i: usize| ring[qi[i]].2;
        let qb = |i: usize| qi[i] as u8;
        if qa(0) + qa(2) < qa(1) + qa(3) {
            tris[0] = [qb(1), qb(2), qb(3)];
            tris[1] = [qb(1), qb(3), qb(0)];
        } else {
            tris[0] = [qb(0), qb(1), qb(2)];
            tris[1] = [qb(0), qb(2), qb(3)];
        }
        let mut nt = 2;
        for k in 0..4 {
            let a = qi[k];
            let b = if k == 3 { qi[0] + n } else { qi[k + 1] };
            for j in a + 1..b {
                tris[nt] = [a as u8, (j % n) as u8, ((j + 1) % n) as u8];
                nt += 1;
            }
        }
        em.poly(&ring[..n], &tris[..nt], dv(d).as_vec3());
        // mitre fill of an inside corner: each triangle extends one neighbour's chamfer plane
        for &(p, du, dw, ao) in &notches[..nn] {
            let c = p - vp;
            let (iu, iw) = (inset(u, c[u]), inset(w, c[w]));
            let dn = inset(ax, ca);
            let ta = [(p, iw, ao), (p, dn, ao_at(pad, vp + dv(du), dw, p)), (p, iu + iw, ao)];
            em.poly(&ta, &[[0, 1, 2]], (dv(d) + dv(dw)).as_vec3().normalize());
            let tb = [(p, iu, ao), (p, dn, ao_at(pad, vp + dv(dw), du, p)), (p, iu + iw, ao)];
            em.poly(&tb, &[[0, 1, 2]], (dv(d) + dv(du)).as_vec3().normalize());
        }
    }
    if !bev {
        return;
    }
    // chamfer strips on the 12 edges
    for t in 0..3 {
        let (a1, a2) = UW[t];
        for &(c1, c2) in &KC {
            let (f1, f2) = (di(a1, c1), di(a2, c2));
            if !(ex[f1] && ex[f2]) {
                continue;
            }
            let mut s1 = [(IVec3::ZERO, Vec3::ZERO, 0.0); 2];
            let mut s2 = s1;
            for k in 0..2i32 {
                let s = di(t, k);
                let end = end_type(pad, vp, f1, f2, s);
                let mut c = IVec3::ZERO;
                c[t] = k;
                c[a1] = c1;
                c[a2] = c2;
                let p = vp + c;
                let ot = if end == End::Open { Vec3::ZERO } else { inset(t, k) };
                let v1 = (p, inset(a2, c2) + ot, ao_at(pad, vp, f1, p));
                let v2 = (p, inset(a1, c1) + ot, ao_at(pad, vp, f2, p));
                if end == End::Stop {
                    let arris = (p, Vec3::ZERO, (v1.2 + v2.2) * 0.5);
                    em.poly(&[v1, v2, arris], &[[0, 1, 2]], (dv(f1) + dv(f2) - dv(s)).as_vec3().normalize());
                }
                s1[k as usize] = v1;
                s2[k as usize] = v2;
            }
            em.quad([s1[0], s1[1], s2[1], s2[0]], (dv(f1) + dv(f2)).as_vec3().normalize());
        }
    }
    // corner triangles where three exposed faces meet
    for cz in 0..2 {
        for cy in 0..2 {
            for cx in 0..2 {
                let (fx, fy, fz) = (di(0, cx), di(1, cy), di(2, cz));
                if !(ex[fx] && ex[fy] && ex[fz]) {
                    continue;
                }
                let p = vp + IVec3::new(cx, cy, cz);
                let (ix, iy, iz) = (inset(0, cx), inset(1, cy), inset(2, cz));
                let vs = [(p, iy + iz, ao_at(pad, vp, fx, p)), (p, ix + iz, ao_at(pad, vp, fy, p)), (p, ix + iy, ao_at(pad, vp, fz, p))];
                em.poly(&vs, &[[0, 1, 2]], (dv(fx) + dv(fy) + dv(fz)).as_vec3().normalize());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Terrain faces between a stored chunk and a known-empty -x neighbour were owned by the
    /// empty chunk, which is never meshed: holes (crypt mouth shards). The stored chunk meshes them.
    #[test]
    fn empty_neighbour_faces_are_meshed() {
        let mut w = World::default();
        for z in 0..CS {
            for y in 0..CS {
                for x in 0..4 {
                    w.set_raw(IVec3::new(CS + x, y, z), Vox { mat: 3, den: 255 });
                }
            }
        }
        let facing = |w: &World| {
            let (t, _, _) = build_pad(&snapshot(w, IVec3::X), IVec3::X);
            t.idx.chunks(3).filter(|tr| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(t.pos[tr[i] as usize]));
                (b - a).cross(c - a).normalize_or_zero().x < -0.9 && a.x.abs() < 0.3
            }).count()
        };
        assert_eq!(facing(&w), 0, "unknown neighbour: its own mesh draws the face");
        w.empty.insert(IVec3::ZERO);
        assert_eq!(facing(&w), 2 * (CS * CS) as usize, "empty neighbour: the -x face is meshed here");
    }

    fn pad_vox(f: impl Fn(IVec3) -> Vox) -> Pad {
        let mut v = Vec::with_capacity((P * P * P) as usize);
        for z in -1..P - 1 {
            for y in -1..P - 1 {
                for x in -1..P - 1 {
                    v.push(f(IVec3::new(x, y, z)));
                }
            }
        }
        Pad { v, roof: Vec::new(), sky: sky::SkyField::none(), own: [false; 3], craft: None }
    }

    /// Nearest front-face hit (t in 0..1) of the segment p -> p + d (Moller-Trumbore).
    fn front_hit(ms: &[&MeshData], p: Vec3, d: Vec3) -> Option<f32> {
        let mut best: Option<f32> = None;
        for m in ms {
            for tr in m.idx.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(m.pos[tr[i] as usize]));
                let (e1, e2) = (b - a, c - a);
                let h = d.cross(e2);
                let det = e1.dot(h);
                if e1.cross(e2).dot(d) >= 0.0 || det.abs() < 1e-12 {
                    continue;
                }
                let s = p - a;
                let u = s.dot(h) / det;
                let q = s.cross(e1);
                let v = d.dot(q) / det;
                let t = e2.dot(q) / det;
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t) && best.is_none_or(|b| t < b) {
                    best = Some(t);
                }
            }
        }
        best
    }

    /// Crypt-mouth "white wedges", minimal scene: a lone block poking one voxel out of ground
    /// whose surface voxels are solid but partial (den 150, skin at y = 8.65 voxels). The block's
    /// side faces were hidden by those voxels while the terrain skin only reached y = 8.83 at the
    /// face: a wedge-shaped hole up to the block top (y = 9) on all four sides.
    #[test]
    fn partial_terrain_leaves_no_hole_at_blocks() {
        let blk = IVec3::new(12, 8, 12);
        let pad = pad_vox(|p| {
            if p == blk {
                Vox { mat: 11, den: 255 }
            } else if p.y <= 7 {
                Vox { mat: 2, den: 255 }
            } else if p.y == 8 {
                Vox { mat: 2, den: 150 }
            } else {
                Vox::default()
            }
        });
        let (t, b, _) = build_pad(&pad, IVec3::ZERO);
        let c = (blk.as_vec3() + 0.5) * VOXEL;
        // grazing rays toward each side face, 0.07 voxel under the block top (above the skin)
        let mut open = Vec::new();
        for d in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let p = c - d * VOXEL + Vec3::Y * (0.43 * VOXEL);
            assert!(front_hit(&[&t], p, -Vec3::Y * VOXEL).is_some(), "ray start is not just above the skin");
            match front_hit(&[&t, &b], p, d * VOXEL) {
                Some(hit) => assert!((hit - 0.5).abs() < 0.08, "{d}: hit at {hit}, not the block face"),
                None => open.push(d),
            }
        }
        assert!(open.is_empty(), "holes into the block from {open:?}");
    }

    /// Full-density junctions, rays that found the sky through the hill before the vertex clamp:
    /// (a) a hillside step one voxel above a block row's top: the step's skin stopped a quarter
    /// voxel above the block top (a slit along its back edge; sloped, the crypt-mouth "pyramid");
    /// (b) a two-high block row beside ground level with its lower block: the ground's skin
    /// stopped a quarter voxel short of the upper block face (a crack seen from above).
    #[test]
    fn terrain_skin_ends_on_block_faces() {
        let row = |p: IVec3| p.z >= 4 && p.z <= 20;
        // (a) blocks x = 12 at y = 8; hillside x <= 11 up to y = 9; ground y <= 7
        let pad = pad_vox(|p| {
            if p.x == 12 && p.y == 8 && row(p) {
                Vox { mat: 11, den: 255 }
            } else if p.y <= 7 || (p.x <= 11 && p.y <= 9) {
                Vox { mat: 3, den: 255 }
            } else {
                Vox::default()
            }
        });
        let (t, b, _) = build_pad(&pad, IVec3::ZERO);
        let p = Vec3::new(13.5, 9.1, 12.5) * VOXEL;
        let hit = front_hit(&[&t, &b], p, Vec3::NEG_X * 2.0 * VOXEL);
        assert!(hit.is_some_and(|h| h < 0.5 + 0.2), "(a) slit above the block top: {hit:?}");
        // (b) blocks x = 12 at y = 8 and 9; ground x <= 11 up to y = 8; ground y <= 7
        let pad = pad_vox(|p| {
            if p.x == 12 && (p.y == 8 || p.y == 9) && row(p) {
                Vox { mat: 11, den: 255 }
            } else if p.y <= 7 || (p.x <= 11 && p.y <= 8) {
                Vox { mat: 3, den: 255 }
            } else {
                Vox::default()
            }
        });
        let (t, b, _) = build_pad(&pad, IVec3::ZERO);
        for x in [11.8, 11.9, 11.97] {
            let p = Vec3::new(x, 10.5, 12.5) * VOXEL;
            let hit = front_hit(&[&t, &b], p, Vec3::NEG_Y * 2.0 * VOXEL);
            assert!(hit.is_some_and(|h| h < 0.75), "(b) crack at the wall foot, x = {x}: {hit:?}");
        }
    }

    /// Faces toward partial terrain are drawn (`sol`) and the chamfer ends agree (`end_type`):
    /// random blocks sunk in a partial-density terrain layer still mesh watertight.
    #[test]
    fn blocks_in_partial_terrain_are_watertight() {
        let pad = pad_vox(|p| {
            let inside = p.cmpge(IVec3::splat(4)).all() && p.cmple(IVec3::splat(13)).all();
            if inside && vhash(p) > 0.5 {
                Vox { mat: [11, 12, 15][(vhash(p * 7) * 2.99) as usize], den: 255 }
            } else if p.y <= 9 {
                Vox { mat: 2, den: 140 + (vhash(p * 3) * 100.0) as u8 }
            } else {
                Vox::default()
            }
        });
        let b = building(&pad, IVec3::ZERO);
        assert!(!b.idx.is_empty());
        if let Err(e) = check_closed(&b) {
            panic!("blocks in partial terrain: {e}");
        }
    }

    fn pad_of(f: impl Fn(IVec3) -> u8) -> Pad {
        let mut v = Vec::with_capacity((P * P * P) as usize);
        for z in -1..P - 1 {
            for y in -1..P - 1 {
                for x in -1..P - 1 {
                    let m = f(IVec3::new(x, y, z));
                    v.push(if m == 0 { Vox::default() } else { Vox { mat: m, den: 255 } });
                }
            }
        }
        let get = |p: IVec3| {
            let m = f(p);
            if m == 0 { Vox::default() } else { Vox { mat: m, den: 255 } }
        };
        let roof = if v.iter().any(|&x| is_roof(x)) { roof_ext(get) } else { Vec::new() };
        Pad { v, roof, sky: sky::SkyField::none(), own: [false; 3], craft: None }
    }

    /// A 2:1 tile roof (rise one voxel every two) must come out as a flat slope, not bands.
    #[test]
    fn roof_slopes_are_flat() {
        let pad = pad_of(|p| {
            if p.x < 4 || p.x > 24 || p.z < 0 || p.z > 16 {
                return 0;
            }
            let top = 6 + p.z / 2;
            if p.y <= top && p.y >= top - 1 { 17 } else { 0 }
        });
        let m = roof(&pad, IVec3::ZERO);
        assert!(!m.idx.is_empty());
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for (i, q) in m.pos.iter().enumerate() {
            let v = Vec3::from(*q) / VOXEL - 0.5;
            if m.nrm[i][1] > 0.6 && v.x > 7.0 && v.x < 21.0 && v.z > 3.0 && v.z < 13.0 {
                let r = v.y - 0.5 * v.z;
                lo = lo.min(r);
                hi = hi.max(r);
            }
        }
        assert!(hi - lo < 0.2, "roof slope wavy by {} voxels", hi - lo);
    }

    /// Every directed edge must have exactly one bit-identical reverse edge: closed surface,
    /// no cracks, no T-junctions, consistent winding.
    fn check_closed(m: &MeshData) -> Result<usize, String> {
        let key = |i: u32| m.pos[i as usize].map(|c| (c + 0.0).to_bits());
        let mut edges: HashMap<([u32; 3], [u32; 3]), i32> = HashMap::new();
        for t in m.idx.chunks(3) {
            for k in 0..3 {
                let (a, b) = (key(t[k]), key(t[(k + 1) % 3]));
                if a == b {
                    return Err(format!("degenerate edge at {:?}", m.pos[t[k] as usize]));
                }
                *edges.entry((a, b)).or_default() += 1;
            }
        }
        let f = |k: [u32; 3]| k.map(f32::from_bits);
        for (&(a, b), &c) in &edges {
            let r = edges.get(&(b, a)).copied().unwrap_or(0);
            if c != 1 || r != 1 {
                return Err(format!("edge {:?} -> {:?} x{c}, reverse x{r}", f(a), f(b)));
            }
        }
        Ok(m.idx.len() / 3)
    }

    #[test]
    fn random_blocks_are_watertight() {
        for seed in 0..40u32 {
            for dens in [0.3f32, 0.55, 0.8] {
                let pad = pad_of(|p| {
                    if p.min_element() < 2 || p.max_element() > 13 {
                        return 0;
                    }
                    let h = crate::voxel::hash01(p, seed);
                    if h > dens {
                        0
                    } else if h < dens * 0.4 {
                        10
                    } else if h < dens * 0.6 {
                        19
                    } else {
                        11
                    }
                });
                let m = building(&pad, IVec3::new(64, 32, 96));
                if let Err(e) = check_closed(&m) {
                    panic!("seed {seed} dens {dens}: {e}");
                }
            }
        }
    }

    #[test]
    fn wall_shapes_are_watertight() {
        let pad = pad_of(|p| {
            let (x, y, z) = (p.x, p.y, p.z);
            let wall = (2..14).contains(&x) && (2..10).contains(&y) && (4..6).contains(&z);
            let window = (6..8).contains(&x) && (4..7).contains(&y);
            let crenel = y == 9 && x % 2 == 1;
            let tower = (12..16).contains(&x) && (2..13).contains(&y) && (4..8).contains(&z);
            let ell = (2..4).contains(&x) && (2..8).contains(&y) && (6..12).contains(&z);
            let step = (5..9).contains(&x) && (2..5).contains(&y) && (6..8).contains(&z) && y - 2 <= 8 - x;
            if (wall && !window && !crenel) || tower || ell || step { 12 } else { 0 }
        });
        let m = building_with(&pad, IVec3::ZERO, true);
        let tris = check_closed(&m).unwrap();
        let cube = building_with(&pad, IVec3::ZERO, false);
        println!("wall test: bevel {} verts {} tris, cubes {} verts {} tris", m.pos.len(), tris, cube.pos.len(), cube.idx.len() / 3);
        assert!(tris > 100);
    }

    /// Cost on real kit geometry: every kit pasted alone, bevel vs plain cubes.
    #[test]
    fn kit_cost() {
        let (mut bv, mut bt, mut cv, mut ct) = (0, 0, 0, 0);
        for name in crate::kits::KITS {
            let Some(bp) = crate::kits::kit(name) else { continue };
            let pad = pad_of(|p| {
                let q = p - IVec3::splat(1);
                if q.min_element() < 0 { return 0; }
                let v = bp.get(q);
                if v.solid() { v.mat } else { 0 }
            });
            let (b, c) = (building_with(&pad, IVec3::ZERO, true), building_with(&pad, IVec3::ZERO, false));
            (bv, bt, cv, ct) = (bv + b.pos.len(), bt + b.idx.len() / 3, cv + c.pos.len(), ct + c.idx.len() / 3);
        }
        println!("kits: bevel {bv} verts {bt} tris, cubes {cv} verts {ct} tris");
        assert!(bt > ct);
    }
}
