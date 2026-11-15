//! ea_voxel — Enshrouded-style unified 0.5 m voxel SDF world for terrain AND builds.
//! * Chunks of 32^3 voxels (16 m cubes): quantised SDF (i8, +-2 voxel band) + material + build flag.
//! * CSG ops: add = (smooth) min, subtract = max(-shape); shapes Box/RoundBox/Cylinder/Sphere/Wedge.
//!   Terrain brushes: raise/dig (smooth union), flatten, smooth. Merges are automatic: it is one field.
//! * Surface-nets meshing with a 2-cell apron (no chunk seams). Build voxels get a QEF-lite
//!   vertex solve + face normals (crisp); terrain voxels stay smooth. Mixed cells = soft wall foot.
//! * Per-vertex weights for the 8-material voxel palette -> shader height-blends them.
use bevy_math::{IVec3, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const VOX: f32 = 0.5;
pub const CH: i32 = 32;
pub const BAND: f32 = 2.0 * VOX; // metres represented by +-127
/// SDF quantisation: stored i8 = metres * Q
pub const Q: f32 = 127.0 / BAND;
/// Voxel material palette (MT ids). Index = material byte.
pub mod thin;
/// Base palette (editor-facing, 8 slots; `MeshData::w` follows it).
pub const PALETTE: [&str; 8] = ["MT01", "MT02", "MT05", "MT07", "MT08", "MT09", "MT10", "MT11"];
pub const NAMES: [&str; 8] = ["Castle ashlar", "Limestone", "Pilgrim paving", "Mine brick", "Slag ground", "Garden soil", "Roof slate", "Weathered oak"];
pub const SOIL: u8 = 5;
pub const ROCK: u8 = 4;
/// Number of material slots a voxel can carry (pass 17: past 8). Slot 8 = stained oak (MT11 with a warm brown).
pub const NMAT: usize = 9;
pub const STAINED_OAK: u8 = 8;
/// Full palette: PALETTE plus extension slots. Extension ids may be ruin/render-side variants of a base id.
pub const PALETTE_X: [&str; NMAT] = ["MT01", "MT02", "MT05", "MT07", "MT08", "MT09", "MT10", "MT11", "MT11S"];
pub const NAMES_X: [&str; NMAT] = ["Castle ashlar", "Limestone", "Pilgrim paving", "Mine brick", "Slag ground", "Garden soil", "Roof slate", "Weathered oak", "Stained oak"];
/// base (8-slot) palette slot an extended slot falls back to
pub const fn base_slot(m: u8) -> usize { match m { 8 => 7, m if (m as usize) < 8 => m as usize, _ => 0 } }
pub fn pal(id: &str) -> u8 { PALETTE.iter().position(|p| *p == id).unwrap_or(0) as u8 }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Shape {
    Box { c: [f32; 3], half: [f32; 3], rot_y: f32 },
    RoundBox { c: [f32; 3], half: [f32; 3], rot_y: f32, r: f32 },
    Cyl { c: [f32; 3], r: f32, h: f32 },
    Sphere { c: [f32; 3], r: f32 },
    /// ramp rising toward local +Z
    Wedge { c: [f32; 3], half: [f32; 3], rot_y: f32 },
    /// cylinder whose axis is local +Z (arches, vaults)
    Tube { c: [f32; 3], r: f32, len: f32, rot_y: f32 },
    /// Enshrouded-style roof piece inside the box `half` (local frame, rot_y about Y). `kind`: see `roof`
    /// module (side, outer corner, inner corner, peak top, straight top, straight top end). `t` = shell
    /// thickness measured along the roof normal (0 = solid).
    Roof { c: [f32; 3], half: [f32; 3], rot_y: f32, kind: u8, t: f32 },
    /// Oriented box with a full rotation (quaternion x,y,z,w) and THIN-FEATURE support: any axis thinner
    /// than the 0.5 m lattice can resolve is guaranteed one layer of negative samples (see `sd_thin`), so
    /// planks, posts, boards and slits survive in the field instead of vanishing between grid points.
    /// Thick axes behave exactly like `Box`.
    Obb { c: [f32; 3], half: [f32; 3], rot: [f32; 4] },
}
/// Margin added to the thin-axis minimum half so the nearest lattice layer is always strictly inside.
const THIN_MARGIN: f32 = 0.002;
/// Effective half extents of an oriented box on the 0.5 m lattice: an axis whose world direction is `d`
/// needs half >= VOX/2 * max|d_k| so every lattice line along the dominant grid axis has a sample inside.
pub fn thin_half(half: Vec3, rot: Quat) -> Vec3 {
    Vec3::from_array(std::array::from_fn(|k| { let d = rot * Vec3::AXES[k]; half[k].max(0.5 * VOX * d.abs().max_element() + THIN_MARGIN) }))
}
/// Thin-feature SDF in the box's local frame. Outside the lattice-resolvable (effective) box it is the true
/// box distance; inside it, samples that the true box misses (or only grazes) read `-eps` with eps = the
/// thin half (clamped 2..25 cm). With true distances on the outside neighbours, linear edge interpolation
/// then puts the two faces ~h either side of the captured layer: thickness is kept, the piece only shifts
/// to the nearest layer (<= VOX/2). Pieces already thicker than a voxel are untouched.
pub fn sd_thin(q: Vec3, half: Vec3, rot: Quat) -> f32 {
    let t = sd_box(q, half); let he = thin_half(half, rot);
    if he == half { return t; }
    let g = sd_box(q, he);
    if g < 0.0 { let eps = half.min_element().clamp(0.02, 0.25); t.min(-eps) } else { t }
}
/// Roof kinds for `Shape::Roof` (Enshrouded hammer "roofs" tab).
pub mod roof { pub const SIDE: u8 = 0; pub const OUTER: u8 = 1; pub const INNER: u8 = 2; pub const PEAK: u8 = 3; pub const TOP: u8 = 4; pub const TOP_END: u8 = 5; }
/// Signed distance-ish (1-Lipschitz) of the roof planes only (no box), local coords.
fn roof_planes(q: Vec3, h: Vec3, kind: u8) -> f32 {
    // ramp rising toward +Z (low edge at -Z), toward +X
    let ramp_z = |q: Vec3| { let n = Vec3::new(0.0, h.z, -h.y).normalize(); (q - Vec3::new(0.0, -h.y, -h.z)).dot(n) };
    let ramp_x = |q: Vec3| { let n = Vec3::new(-h.y, h.x, 0.0).normalize(); (q - Vec3::new(-h.x, -h.y, 0.0)).dot(n) };
    // ridge along X (high at z = 0, low at z = +-hz) and along Z
    let ridge_z = |q: Vec3| ((q.y - h.y) * h.z + q.z.abs() * 2.0 * h.y) / (h.z * h.z + 4.0 * h.y * h.y).sqrt();
    let ridge_x = |q: Vec3| ((q.y - h.y) * h.x + q.x.abs() * 2.0 * h.y) / (h.x * h.x + 4.0 * h.y * h.y).sqrt();
    match kind {
        roof::OUTER => ramp_z(q).max(ramp_x(q)),
        roof::INNER => ramp_z(q).min(ramp_x(q)),
        roof::PEAK => ridge_z(q).max(ridge_x(q)),
        roof::TOP => ridge_z(q),
        roof::TOP_END => ridge_z(q).max(((q.y - h.y) * h.x + q.x.max(0.0) * 2.0 * h.y) / (h.x * h.x + 4.0 * h.y * h.y).sqrt()),
        _ => ramp_z(q),
    }
}
fn local(p: Vec3, c: [f32; 3], rot_y: f32) -> Vec3 { let d = p - Vec3::from(c); let (s, co) = (-rot_y).to_radians().sin_cos(); Vec3::new(co * d.x + s * d.z, d.y, -s * d.x + co * d.z) }
fn sd_box(q: Vec3, h: Vec3) -> f32 { let d = q.abs() - h; d.max(Vec3::ZERO).length() + d.max_element().min(0.0) }
impl Shape {
    pub fn sdf(&self, p: Vec3) -> f32 {
        match self {
            Shape::Box { c, half, rot_y } => sd_box(local(p, *c, *rot_y), Vec3::from(*half)),
            Shape::RoundBox { c, half, rot_y, r } => sd_box(local(p, *c, *rot_y), Vec3::from(*half) - Vec3::splat(*r)) - r,
            Shape::Cyl { c, r, h } => { let q = p - Vec3::from(*c); let dx = q.x.hypot(q.z) - r; let dy = q.y.abs() - h / 2.0; Vec3::new(dx.max(0.0), dy.max(0.0), 0.0).length() + dx.max(dy).min(0.0) }
            Shape::Sphere { c, r } => (p - Vec3::from(*c)).length() - r,
            Shape::Tube { c, r, len, rot_y } => { let q = local(p, *c, *rot_y); let dx = q.x.hypot(q.y) - r; let dy = q.z.abs() - len / 2.0; Vec3::new(dx.max(0.0), dy.max(0.0), 0.0).length() + dx.max(dy).min(0.0) }
            Shape::Wedge { c, half, rot_y } => {
                let q = local(p, *c, *rot_y); let h = Vec3::from(*half);
                let n = Vec3::new(0.0, h.z, -h.y).normalize();
                sd_box(q, h).max((q - Vec3::new(0.0, -h.y, -h.z)).dot(n))
            }
            Shape::Roof { c, half, rot_y, kind, t } => {
                let q = local(p, *c, *rot_y); let h = Vec3::from(*half);
                let r = roof_planes(q, h, *kind);
                let d = sd_box(q, h).max(r);
                if *t > 0.0 { d.max(-(r + t)) } else { d }
            }
            Shape::Obb { c, half, rot } => { let r = Quat::from_array(*rot); sd_thin(r.inverse() * (p - Vec3::from(*c)), Vec3::from(*half), r) }
        }
    }
    /// Move by `t` after rotating `deg` about Y around the origin (recipe placement / mirror).
    pub fn placed(&self, t: Vec3, deg: f32) -> Shape {
        let (s, co) = deg.to_radians().sin_cos();
        let tr = |c: &[f32; 3]| { let v = Vec3::from(*c); (Vec3::new(co * v.x + s * v.z, v.y, -s * v.x + co * v.z) + t).to_array() };
        match self {
            Shape::Box { c, half, rot_y } => Shape::Box { c: tr(c), half: *half, rot_y: rot_y + deg },
            Shape::RoundBox { c, half, rot_y, r } => Shape::RoundBox { c: tr(c), half: *half, rot_y: rot_y + deg, r: *r },
            Shape::Wedge { c, half, rot_y } => Shape::Wedge { c: tr(c), half: *half, rot_y: rot_y + deg },
            Shape::Tube { c, r, len, rot_y } => Shape::Tube { c: tr(c), r: *r, len: *len, rot_y: rot_y + deg },
            Shape::Roof { c, half, rot_y, kind, t } => Shape::Roof { c: tr(c), half: *half, rot_y: rot_y + deg, kind: *kind, t: *t },
            Shape::Cyl { c, r, h } => Shape::Cyl { c: tr(c), r: *r, h: *h },
            Shape::Sphere { c, r } => Shape::Sphere { c: tr(c), r: *r },
            Shape::Obb { c, half, rot } => Shape::Obb { c: tr(c), half: *half, rot: (Quat::from_rotation_y(deg.to_radians()) * Quat::from_array(*rot)).normalize().to_array() },
        }
    }
    /// Oriented thin-feature box from a quaternion.
    pub fn obb(c: Vec3, half: Vec3, rot: Quat) -> Shape { Shape::Obb { c: c.to_array(), half: half.to_array(), rot: rot.normalize().to_array() } }
    /// `Box` -> `Obb` when some axis is thinner than the lattice resolves (half < VOX/2), so blueprint posts
    /// and planks survive stamping; every other shape is returned unchanged.
    pub fn thin_safe(&self) -> Shape {
        match self { Shape::Box { c, half, rot_y } if half.iter().cloned().fold(f32::MAX, f32::min) < 0.5 * VOX => Shape::Obb { c: *c, half: *half, rot: Quat::from_rotation_y(rot_y.to_radians()).to_array() }, s => s.clone() }
    }
    pub fn center(&self) -> Vec3 { match self { Shape::Box { c, .. } | Shape::RoundBox { c, .. } | Shape::Wedge { c, .. } | Shape::Tube { c, .. } | Shape::Cyl { c, .. } | Shape::Sphere { c, .. } | Shape::Roof { c, .. } | Shape::Obb { c, .. } => Vec3::from(*c) } }
    /// Mirror across the local X=0 plane.
    pub fn mirrored(&self) -> Shape {
        let m = |c: &[f32; 3]| [-c[0], c[1], c[2]];
        match self {
            Shape::Box { c, half, rot_y } => Shape::Box { c: m(c), half: *half, rot_y: -rot_y },
            Shape::RoundBox { c, half, rot_y, r } => Shape::RoundBox { c: m(c), half: *half, rot_y: -rot_y, r: *r },
            Shape::Wedge { c, half, rot_y } => Shape::Wedge { c: m(c), half: *half, rot_y: -rot_y },
            Shape::Tube { c, r, len, rot_y } => Shape::Tube { c: m(c), r: *r, len: *len, rot_y: -rot_y },
            // corner / top-end roofs are not symmetric about local X; mirroring keeps their orientation class
            Shape::Roof { c, half, rot_y, kind, t } => Shape::Roof { c: m(c), half: *half, rot_y: -rot_y, kind: *kind, t: *t },
            Shape::Cyl { c, r, h } => Shape::Cyl { c: m(c), r: *r, h: *h },
            Shape::Sphere { c, r } => Shape::Sphere { c: m(c), r: *r },
            // reflection across X: M R M  <=>  quaternion (x, -y, -z, w)
            Shape::Obb { c, half, rot } => Shape::Obb { c: m(c), half: *half, rot: [rot[0], -rot[1], -rot[2], rot[3]] },
        }
    }
    pub fn aabb(&self) -> (Vec3, Vec3) {
        let (c, e) = match self {
            Shape::Box { c, half, .. } | Shape::RoundBox { c, half, .. } | Shape::Wedge { c, half, .. } | Shape::Roof { c, half, .. } => { let r = half[0].hypot(half[2]); (Vec3::from(*c), Vec3::new(r, half[1], r)) }
            Shape::Cyl { c, r, h } => (Vec3::from(*c), Vec3::new(*r, h / 2.0, *r)),
            Shape::Sphere { c, r } => (Vec3::from(*c), Vec3::splat(*r)),
            Shape::Tube { c, r, len, .. } => { let e = r.hypot(len / 2.0); (Vec3::from(*c), Vec3::new(e, *r, e)) }
            Shape::Obb { c, half, rot } => { let r = Quat::from_array(*rot); let he = thin_half(Vec3::from(*half), r);
                (Vec3::from(*c), (0..3).fold(Vec3::ZERO, |e, k| e + (r * (Vec3::AXES[k] * he[k])).abs())) }
        };
        (c - e, c + e)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum OpKind { Add, Sub, Smooth, Flatten { y: f32 }, Paint, Swap { from: u8 } }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Op {
    pub kind: OpKind,
    pub shape: Shape,
    #[serde(default)] pub mat: u8,
    /// build = crisp squared voxels; terrain = organic
    #[serde(default)] pub build: bool,
    /// smooth-union radius in metres (terrain brushes)
    #[serde(default)] pub blend: f32,
    #[serde(default = "one")] pub strength: f32,
    /// jagged-edge noise amplitude in metres (ruin / rubble ops); 0 = clean
    #[serde(default)] pub noise: f32,
    #[serde(default)] pub seed: u32,
}
impl Op {
    pub fn new(kind: OpKind, shape: Shape, mat: u8, build: bool) -> Op { Op { kind, shape, mat, build, blend: 0.0, strength: 1.0, noise: 0.0, seed: 0 } }
    pub fn sdf(&self, p: Vec3) -> f32 {
        let d = self.shape.sdf(p);
        if self.noise > 0.0 && d < self.noise * 2.0 + BAND { d + self.noise * (fbm(p * 1.3, self.seed) * 2.0 - 1.0) } else { d }
    }
}
fn hash(x: i32, y: i32, z: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ (z as u32).wrapping_mul(0xcb1ab31f) ^ s.wrapping_mul(0x9e3779b9);
    h ^= h >> 13; h = h.wrapping_mul(0x5bd1e995); h ^= h >> 15; (h & 0xffff) as f32 / 65535.0
}
pub fn vnoise(p: Vec3, s: u32) -> f32 {
    let i = p.floor(); let f = p - i; let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(l(l(hash(x, y, z, s), hash(x + 1, y, z, s), u.x), l(hash(x, y + 1, z, s), hash(x + 1, y + 1, z, s), u.x), u.y),
      l(l(hash(x, y, z + 1, s), hash(x + 1, y, z + 1, s), u.x), l(hash(x, y + 1, z + 1, s), hash(x + 1, y + 1, z + 1, s), u.x), u.y), u.z)
}
/// 0..1 fbm, chunky (stone-break look)
pub fn fbm(p: Vec3, s: u32) -> f32 { (vnoise(p, s) * 0.55 + vnoise(p * 2.1, s + 1) * 0.3 + vnoise(p * 4.3, s + 2) * 0.15).clamp(0.0, 1.0) }
fn one() -> f32 { 1.0 }

#[derive(Clone)]
pub struct Chunk { pub sdf: Vec<i8>, pub mat: Vec<u8>, pub build: Vec<u8> }
fn idx(l: IVec3) -> usize { (l.x + CH * (l.y + CH * l.z)) as usize }

pub type HeightFn = fn(f32, f32) -> f32;

/// Default world: an empty rolling plane with one sloped hill (for the blend test).
pub fn default_height(x: f32, z: f32) -> f32 {
    let hill = 9.0 * (-((x - 18.0).powi(2) + (z - 10.0).powi(2)) / 900.0).exp();
    let roll = 0.8 * (x * 0.07).sin() * (z * 0.05).cos() + 0.35 * (x * 0.23 + z * 0.17).sin();
    hill + roll
}

pub struct World {
    pub chunks: HashMap<IVec3, Chunk>,
    pub dirty: HashSet<IVec3>,
    /// chunk range [min, max)
    pub min: IVec3,
    pub max: IVec3,
    pub height: HeightFn,
}

pub fn smin(a: f32, b: f32, k: f32) -> f32 { if k <= 0.0 { return a.min(b); } let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0); b + (a - b) * h - k * h * (1.0 - h) }

impl World {
    pub fn new(min: IVec3, max: IVec3, height: HeightFn) -> World {
        let mut w = World { chunks: HashMap::new(), dirty: HashSet::new(), min, max, height };
        for z in min.z..max.z { for y in min.y..max.y { for x in min.x..max.x { w.ensure(IVec3::new(x, y, z)); } } }
        w
    }
    pub fn pos(iv: IVec3) -> Vec3 { iv.as_vec3() * VOX }
    pub fn base(&self, p: Vec3) -> (f32, u8) {
        let h = (self.height)(p.x, p.z);
        let e = 0.25;
        let gx = ((self.height)(p.x + e, p.z) - (self.height)(p.x - e, p.z)) / (2.0 * e);
        let gz = ((self.height)(p.x, p.z + e) - (self.height)(p.x, p.z - e)) / (2.0 * e);
        let slope = (gx * gx + gz * gz).sqrt();
        let d = (p.y - h) / (1.0 + slope * slope).sqrt();
        let m = if slope > 0.55 || p.y < h - 1.5 { ROCK } else { SOIL };
        (d, m)
    }
    fn ensure(&mut self, c: IVec3) {
        if self.chunks.contains_key(&c) { return; }
        let n = (CH * CH * CH) as usize;
        let mut ch = Chunk { sdf: vec![0; n], mat: vec![0; n], build: vec![0; n] };
        for z in 0..CH { for y in 0..CH { for x in 0..CH {
            let l = IVec3::new(x, y, z);
            let (d, m) = self.base(Self::pos(c * CH + l));
            let i = idx(l);
            ch.sdf[i] = (d * Q).clamp(-127.0, 127.0) as i8; ch.mat[i] = m;
        } } }
        self.chunks.insert(c, ch);
        self.dirty.insert(c);
    }
    pub fn in_region(&self, c: IVec3) -> bool { c.cmpge(self.min).all() && c.cmplt(self.max).all() }
    /// (sdf metres, material, build) at a voxel grid point.
    #[inline]
    pub fn get(&self, iv: IVec3) -> (f32, u8, bool) {
        let c = iv.div_euclid(IVec3::splat(CH));
        if let Some(ch) = self.chunks.get(&c) { let i = idx(iv.rem_euclid(IVec3::splat(CH))); return (ch.sdf[i] as f32 / Q, ch.mat[i], ch.build[i] != 0); }
        let (d, m) = self.base(Self::pos(iv)); (d.clamp(-BAND, BAND), m, false)
    }
    /// Public voxel write: SDF in metres (quantised), material, build flag. No-op outside loaded chunks.
    /// Does not mark dirty; callers report touched chunks (see `chunk_of`).
    pub fn set_voxel(&mut self, iv: IVec3, d: f32, m: u8, b: bool) { self.set(iv, d, m, b) }
    /// Raw stored bytes [sdf as u8, mat, build] (exact undo patches), None outside loaded chunks.
    pub fn raw_voxel(&self, iv: IVec3) -> Option<[u8; 3]> { let c = iv.div_euclid(IVec3::splat(CH)); self.chunks.get(&c).map(|ch| { let i = idx(iv.rem_euclid(IVec3::splat(CH))); [ch.sdf[i] as u8, ch.mat[i], ch.build[i]] }) }
    pub fn put_raw_voxel(&mut self, iv: IVec3, v: [u8; 3]) { let c = iv.div_euclid(IVec3::splat(CH)); if let Some(ch) = self.chunks.get_mut(&c) { let i = idx(iv.rem_euclid(IVec3::splat(CH))); ch.sdf[i] = v[0] as i8; ch.mat[i] = v[1]; ch.build[i] = v[2]; } }
    pub fn chunk_of(iv: IVec3) -> IVec3 { iv.div_euclid(IVec3::splat(CH)) }
    fn set(&mut self, iv: IVec3, d: f32, m: u8, b: bool) {
        let c = iv.div_euclid(IVec3::splat(CH));
        if let Some(ch) = self.chunks.get_mut(&c) { let i = idx(iv.rem_euclid(IVec3::splat(CH))); ch.sdf[i] = (d * Q).clamp(-127.0, 127.0) as i8; ch.mat[i] = m; ch.build[i] = b as u8; }
    }
    /// Apply one CSG/brush op. Returns touched chunks (marked dirty with their neighbours).
    pub fn apply(&mut self, op: &Op) -> Vec<IVec3> { self.apply_in(op, None) }
    /// Reset chunks to the base terrain (used by undo: reset + replay overlapping ops).
    pub fn reset(&mut self, cs: &HashSet<IVec3>) { for c in cs { if self.chunks.remove(c).is_some() { self.ensure(*c); } } }
    pub fn op_chunks(&self, op: &Op) -> HashSet<IVec3> {
        let (lo, hi) = op.shape.aabb(); let m = Vec3::splat(BAND + op.blend + op.noise + VOX);
        let a = ((lo - m) / VOX).floor().as_ivec3() - IVec3::splat(3); let b = ((hi + m) / VOX).ceil().as_ivec3() + IVec3::splat(3);
        let (ca, cb) = (a.div_euclid(IVec3::splat(CH)), b.div_euclid(IVec3::splat(CH)));
        let mut o = HashSet::new();
        for z in ca.z..=cb.z { for y in ca.y..=cb.y { for x in ca.x..=cb.x { let c = IVec3::new(x, y, z); if self.in_region(c) { o.insert(c); } } } }
        o
    }
    pub fn apply_in(&mut self, op: &Op, only: Option<&HashSet<IVec3>>) -> Vec<IVec3> {
        let (lo, hi) = op.shape.aabb();
        let m = Vec3::splat(BAND + op.blend + op.noise + VOX);
        let a = ((lo - m) / VOX).floor().as_ivec3();
        let b = ((hi + m) / VOX).ceil().as_ivec3();
        let rmin = self.min * CH; let rmax = self.max * CH - IVec3::ONE;
        let (a, b) = (a.max(rmin), b.min(rmax));
        if a.cmpgt(b).any() { return vec![]; }
        let snapshot: Option<HashMap<IVec3, f32>> = matches!(op.kind, OpKind::Smooth).then(|| {
            let mut s = HashMap::new();
            for z in a.z - 1..=b.z + 1 { for y in a.y - 1..=b.y + 1 { for x in a.x - 1..=b.x + 1 { let iv = IVec3::new(x, y, z); s.insert(iv, self.get(iv).0); } } }
            s
        });
        for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
            let iv = IVec3::new(x, y, z);
            if let Some(o) = only { if !o.contains(&iv.div_euclid(IVec3::splat(CH))) { continue; } }
            let p = Self::pos(iv);
            let (old, om, ob) = self.get(iv);
            let d = op.sdf(p);
            let (nd, nm, nb) = match &op.kind {
                OpKind::Add => {
                    let nd = smin(old, d, op.blend);
                    if d < old + 0.15 * VOX && d < BAND { (nd, op.mat, op.build) } else { (nd, om, ob) }
                }
                OpKind::Sub => { let nd = if op.blend > 0.0 { -smin(-old, d, op.blend) } else { old.max(-d) }; (nd, om, ob) }
                OpKind::Smooth => {
                    let s = snapshot.as_ref().unwrap();
                    let avg = [IVec3::X, -IVec3::X, IVec3::Y, -IVec3::Y, IVec3::Z, -IVec3::Z].iter().map(|o| s[&(iv + *o)]).sum::<f32>() / 6.0;
                    let w = (1.0 - (d / 1.0f32.max(-d)).clamp(0.0, 1.0)) * op.strength;
                    let w = if d < 0.0 { op.strength } else { w * 0.0 };
                    (old + (avg - old) * w.clamp(0.0, 1.0), om, ob)
                }
                OpKind::Swap { from } => { if d < 0.0 && om == *from { (old, op.mat, ob) } else { continue; } }
                OpKind::Paint => { if d < 0.0 && old < BAND * 0.9 { (old, op.mat, ob) } else { continue; } }
                OpKind::Flatten { y } => {
                    if d > 0.0 { continue; }
                    let fall = (-d / 1.5).clamp(0.0, 1.0) * op.strength;
                    let plane = p.y - y;
                    let nd = old + (plane - old) * fall;
                    (nd, if nd < 0.0 && old >= 0.0 { op.mat } else { om }, ob && nd < old)
                }
            };
            self.set(iv, nd, nm, nb);
        } } }
        let ca = (a - IVec3::splat(3)).div_euclid(IVec3::splat(CH)); let cb = (b + IVec3::splat(3)).div_euclid(IVec3::splat(CH));
        let mut out = vec![];
        for z in ca.z..=cb.z { for y in ca.y..=cb.y { for x in ca.x..=cb.x { let c = IVec3::new(x, y, z); if self.in_region(c) { self.dirty.insert(c); out.push(c); } } } }
        out
    }
    /// Raycast against the field (sphere-tracing on the SDF).
    pub fn raycast(&self, o: Vec3, d: Vec3, max: f32) -> Option<(Vec3, Vec3)> {
        let mut t = 0.0;
        let mut prev = self.sample(o);
        while t < max {
            let step = (prev.abs()).max(VOX * 0.25).min(BAND * 0.9);
            t += step;
            let p = o + d * t;
            let s = self.sample(p);
            if s < 0.0 {
                let mut lo = t - step; let mut hi = t;
                for _ in 0..12 { let m = (lo + hi) / 2.0; if self.sample(o + d * m) < 0.0 { hi = m } else { lo = m } }
                let hp = o + d * hi;
                return Some((hp, self.normal(hp)));
            }
            prev = s;
        }
        None
    }
    /// trilinear SDF at any point (metres)
    pub fn sample(&self, p: Vec3) -> f32 {
        let g = p / VOX; let i = g.floor().as_ivec3(); let f = g - g.floor();
        let mut v = 0.0;
        for k in 0..8 { let o = IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1); let w = (if o.x == 1 { f.x } else { 1.0 - f.x }) * (if o.y == 1 { f.y } else { 1.0 - f.y }) * (if o.z == 1 { f.z } else { 1.0 - f.z }); v += w * self.get(i + o).0; }
        v
    }
    pub fn normal(&self, p: Vec3) -> Vec3 {
        let e = VOX * 0.5;
        Vec3::new(self.sample(p + Vec3::X * e) - self.sample(p - Vec3::X * e), self.sample(p + Vec3::Y * e) - self.sample(p - Vec3::Y * e), self.sample(p + Vec3::Z * e) - self.sample(p - Vec3::Z * e)).normalize_or(Vec3::Y)
    }
}

/// Mesh data for one chunk (or box). Weights: 8 palette materials per vertex.
#[derive(Default, Clone)]
pub struct MeshData { pub pos: Vec<[f32; 3]>, pub nrm: Vec<[f32; 3]>, pub w: Vec<[f32; 8]>, /** pass 17: weights over all NMAT slots (`w` folds extension slots into their base) */ pub wx: Vec<[f32; NMAT]>, pub idx: Vec<u32> }

/// A sampled SDF grid ready for meshing. Owns its data (Send + 'static), so `mesh_grid` can run on a
/// worker thread (AsyncComputeTaskPool) while the main thread keeps editing the world.
#[derive(Clone)]
pub struct Grid { pub g0: IVec3, pub dims: IVec3, pub n: IVec3, pub s: i32, pub d: Vec<f32>, pub m: Vec<u8>, pub b: Vec<bool> }

/// Sample `n` cells (stride `s` voxels) starting at voxel `origin`, plus a 2-sample apron each side.
pub fn sample_box(w: &World, origin: IVec3, n: IVec3, s: i32) -> Grid {
    let g0 = origin - IVec3::splat(2 * s);
    let dims = n + IVec3::splat(5);
    let len = (dims.x * dims.y * dims.z) as usize;
    let (mut d, mut m, mut b) = (Vec::with_capacity(len), Vec::with_capacity(len), Vec::with_capacity(len));
    for z in 0..dims.z { for y in 0..dims.y { for x in 0..dims.x {
        let (v, mm, bb) = w.get(g0 + IVec3::new(x, y, z) * s); d.push(v); m.push(mm); b.push(bb);
    } } }
    Grid { g0, dims, n, s, d, m, b }
}
pub fn sample_chunk(w: &World, c: IVec3, s: i32) -> Grid { sample_box(w, c * CH, IVec3::splat(CH / s), s) }
/// Surface nets / dual contouring over chunk `c` with sampling stride `s` (1 = 0.5 m LOD0, 2 = 1 m LOD1, 4 = 2 m LOD2).
pub fn mesh_chunk(w: &World, c: IVec3, s: i32) -> MeshData { mesh_grid(&sample_chunk(w, c, s)) }
/// Mesh an arbitrary voxel box (ghost previews): `n` cells from voxel `origin`, stride 1.
pub fn mesh_box(w: &World, origin: IVec3, n: IVec3) -> MeshData { mesh_grid(&sample_box(w, origin, n, 1)) }

/// Symmetric 3x3 eigen decomposition (cyclic Jacobi). Returns (eigenvalues, eigenvectors as columns).
fn jacobi3(mut a: [[f32; 3]; 3]) -> ([f32; 3], [[f32; 3]; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..10 {
        let off = a[0][1].abs() + a[0][2].abs() + a[1][2].abs();
        if off < 1e-7 { break; }
        for (p, q) in [(0usize, 1usize), (0, 2), (1, 2)] {
            if a[p][q].abs() < 1e-9 { continue; }
            let th = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let t = th.signum() / (th.abs() + (th * th + 1.0).sqrt());
            let t = if th == 0.0 { 1.0 } else { t };
            let c = 1.0 / (t * t + 1.0).sqrt(); let s = t * c;
            for k in 0..3 { let (akp, akq) = (a[k][p], a[k][q]); a[k][p] = c * akp - s * akq; a[k][q] = s * akp + c * akq; }
            for k in 0..3 { let (apk, aqk) = (a[p][k], a[q][k]); a[p][k] = c * apk - s * aqk; a[q][k] = s * apk + c * aqk; }
            for k in 0..3 { let (vkp, vkq) = (v[k][p], v[k][q]); v[k][p] = c * vkp - s * vkq; v[k][q] = s * vkp + c * vkq; }
        }
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}
/// Dual-contouring QEF: least-squares point on all tangent planes, solved about the mass point with a
/// truncated pseudo-inverse (flat faces move only along the normal, edges/corners become sharp).
pub fn qef_solve(ps: &[Vec3], ns: &[Vec3], mass: Vec3) -> Vec3 {
    let mut ata = [[0f32; 3]; 3]; let mut atb = Vec3::ZERO;
    for (p, n) in ps.iter().zip(ns) {
        let b = n.dot(*p - mass);
        for i in 0..3 { for j in 0..3 { ata[i][j] += n[i] * n[j]; } }
        atb += *n * b;
    }
    let (e, v) = jacobi3(ata);
    let emax = e[0].max(e[1]).max(e[2]).max(1e-6);
    let mut x = Vec3::ZERO;
    for k in 0..3 { if e[k] > emax * 0.08 { let ev = Vec3::new(v[0][k], v[1][k], v[2][k]); x += ev * (ev.dot(atb) / e[k]); } }
    mass + x
}

/// Hermite edge normal from an interpolated gradient, made to point out of the solid along the crossing edge
/// (`out` = inside->outside edge direction). Thin one-layer sheets have a ~zero central-difference gradient
/// at the captured layer, so the raw value can be tiny or reversed there.
fn edge_normal(g: Vec3, out: Vec3) -> Vec3 {
    let o = out.normalize_or(Vec3::Y); let n = g.normalize_or_zero();
    if n.dot(o) > 0.0 { n } else { (n * 0.5 + o).normalize_or(o) }
}
/// Mesh a sampled grid. Terrain cells: surface nets (mass point, smooth gradient normals = organic).
/// Build cells: dual contouring "square-ish" style (Enshrouded build voxels, docs/enshrouded_blending.md §2):
/// per-cell trilinear-gradient edge normals, full QEF solve, flat face normals. Mixed cells lerp by the share
/// of build corners (soft wall foot).
pub fn mesh_grid(g: &Grid) -> MeshData {
    let (dx, dy, dz) = (g.dims.x, g.dims.y, g.dims.z);
    let (d, mm, bb, s, g0) = (&g.d, &g.m, &g.b, g.s, g.g0);
    let gi = |x: i32, y: i32, z: i32| (x + dx * (y + dy * z)) as usize;
    let mut out = MeshData::default();
    { let (mut pos, mut neg) = (false, false); for v in d { if *v < 0.0 { neg = true } else { pos = true } } if !(pos && neg) { return out; } }
    let grad = |x: i32, y: i32, z: i32| Vec3::new(d[gi(x + 1, y, z)] - d[gi(x - 1, y, z)], d[gi(x, y + 1, z)] - d[gi(x, y - 1, z)], d[gi(x, y, z + 1)] - d[gi(x, y, z - 1)]);
    let (cx, cy) = (dx - 2, dy - 2);
    let cz = dz - 2;
    let ci = |x: i32, y: i32, z: i32| ((x - 1) + cx * ((y - 1) + cy * (z - 1))) as usize;
    let mut cell: Vec<Option<(Vec3, Vec3, [f32; NMAT], f32)>> = vec![None; (cx * cy * cz) as usize];
    const E: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    let mut ps: Vec<Vec3> = Vec::with_capacity(12); let mut ns: Vec<Vec3> = Vec::with_capacity(12); let mut nc: Vec<Vec3> = Vec::with_capacity(12);
    for z in 1..dz - 2 { for y in 1..dy - 2 { for x in 1..dx - 2 {
        let co: [IVec3; 8] = std::array::from_fn(|k| IVec3::new(x + (k as i32 & 1), y + ((k as i32 >> 1) & 1), z + ((k as i32 >> 2) & 1)));
        let v: [f32; 8] = std::array::from_fn(|k| d[gi(co[k].x, co[k].y, co[k].z)]);
        let mut mask = 0u8; for k in 0..8 { if v[k] < 0.0 { mask |= 1 << k; } }
        if mask == 0 || mask == 255 { continue; }
        let (mut solid, mut build) = (0.0, 0.0);
        let mut wt = [0f32; NMAT];
        for k in 0..8 {
            let i = gi(co[k].x, co[k].y, co[k].z);
            let wgt = 1.0 / (v[k].abs() + 0.05);
            if v[k] < 0.0 { solid += 1.0; if bb[i] { build += 1.0; } wt[(mm[i] as usize).min(NMAT - 1)] += wgt; }
        }
        let bf = if solid > 0.0 { build / solid } else { 0.0 };
        ps.clear(); ns.clear();
        for (a, b) in E {
            if (v[a] < 0.0) == (v[b] < 0.0) { continue; }
            let t = v[a] / (v[a] - v[b]);
            let pa = co[a].as_vec3(); let pb = co[b].as_vec3();
            let p = pa + (pb - pa) * t;
            ps.push(p);
            let na = grad(co[a].x, co[a].y, co[a].z); let nb = grad(co[b].x, co[b].y, co[b].z);
            ns.push(edge_normal(na + (nb - na) * t, (pb - pa) * if v[a] < 0.0 { 1.0 } else { -1.0 }));
        }
        let mass = ps.iter().copied().sum::<Vec3>() / ps.len() as f32;
        let sum: f32 = wt.iter().sum(); if sum > 0.0 { for x in &mut wt { *x /= sum; } } else { wt[SOIL as usize] = 1.0; }
        let nrm = (ns.iter().copied().sum::<Vec3>()).normalize_or(Vec3::Y);
        cell[ci(x, y, z)] = Some((mass, nrm, wt, bf));
    } } }
    // Pass 2 (build cells): dual contouring, "square-ish" build voxels. A sampled SDF cannot give face
    // normals next to a box corner (its gradient there is radial), so each crossing edge estimates its
    // Hermite normal from where the PARALLEL neighbour edges cross (the surface x = f(y, z) slope). The
    // neighbour on the far side of the cell is preferred: across a corner it is the one still on the same
    // face, so planes stay exact and the QEF lands the vertex on the true corner/crease.
    let inb = |p: IVec3| p.cmpge(IVec3::ZERO).all() && p.cmplt(g.dims).all();
    let cross = |e0: IVec3, ax: IVec3| -> Option<f32> { let e1 = e0 + ax; if !inb(e0) || !inb(e1) { return None; }
        let (a, b) = (d[gi(e0.x, e0.y, e0.z)], d[gi(e1.x, e1.y, e1.z)]); if (a < 0.0) == (b < 0.0) { return None; } Some(a / (a - b)) };
    let mut fixed: Vec<(usize, Vec3)> = vec![];
    for z in 1..dz - 2 { for y in 1..dy - 2 { for x in 1..dx - 2 {
        let Some(cv) = cell[ci(x, y, z)] else { continue };
        if cv.3 <= 0.0 { continue; }
        let co: [IVec3; 8] = std::array::from_fn(|k| IVec3::new(x + (k as i32 & 1), y + ((k as i32 >> 1) & 1), z + ((k as i32 >> 2) & 1)));
        let mid = co[0].as_vec3() + Vec3::splat(0.5);
        ps.clear(); nc.clear();
        for (a, b) in E {
            let (e0, ax) = (co[a], co[b] - co[a]);
            let Some(t) = cross(e0, ax) else { continue };
            let p = e0.as_vec3() + ax.as_vec3() * t;
            let inside_first = d[gi(e0.x, e0.y, e0.z)] < 0.0;
            let (u, w2) = if ax.x != 0 { (IVec3::Y, IVec3::Z) } else if ax.y != 0 { (IVec3::Z, IVec3::X) } else { (IVec3::X, IVec3::Y) };
            let mut n = ax.as_vec3(); let mut found = 0;
            for dir in [u, w2] {
                // side away from the cell centre first
                let away = if (e0.as_vec3() - mid).dot(dir.as_vec3()) > 0.0 { dir } else { -dir };
                let slope = [away, -away].iter().find_map(|o| cross(e0 + *o, ax).filter(|_| (d[gi((e0 + *o).x, (e0 + *o).y, (e0 + *o).z)] < 0.0) == inside_first).map(|tn| (tn - t) / (o.as_vec3().dot(dir.as_vec3()))));
                if let Some(sl) = slope { n -= dir.as_vec3() * sl; found += 1; }
            }
            let n = if found == 2 { n.normalize_or(ax.as_vec3()) * if inside_first { 1.0 } else { -1.0 } } else {
                // steep relative to this edge (rotated faces): fall back to the smooth gradient normal
                let (na, nb) = (grad(e0.x, e0.y, e0.z), grad(e0.x + ax.x, e0.y + ax.y, e0.z + ax.z)); edge_normal(na + (nb - na) * t, ax.as_vec3() * if inside_first { 1.0 } else { -1.0 }) };
            ps.push(p); nc.push(n);
        }
        if ps.is_empty() { continue; }
        let lo = co[0].as_vec3();
        let mass = ps.iter().copied().sum::<Vec3>() / ps.len() as f32;
        let q = qef_solve(&ps, &nc, mass).clamp(lo - Vec3::splat(0.02), lo + Vec3::splat(1.02));
        fixed.push((ci(x, y, z), cv.0.lerp(q, cv.3)));
    } } }
    for (i, p) in fixed { if let Some(c) = cell[i].as_mut() { c.0 = p; } }
    let world = |gp: Vec3| (g0.as_vec3() + gp * s as f32) * VOX;
    for z in 2..2 + g.n.z { for y in 2..2 + g.n.y { for x in 2..2 + g.n.x {
        let v0 = d[gi(x, y, z)];
        for axis in 0..3 {
            let o = [IVec3::X, IVec3::Y, IVec3::Z][axis];
            let q = IVec3::new(x, y, z) + o;
            let v1 = d[gi(q.x, q.y, q.z)];
            if (v0 < 0.0) == (v1 < 0.0) { continue; }
            let (u, vv) = match axis { 0 => (IVec3::Y, IVec3::Z), 1 => (IVec3::Z, IVec3::X), _ => (IVec3::X, IVec3::Y) };
            let b = IVec3::new(x, y, z);
            let cs4 = [b, b - u, b - u - vv, b - vv];
            let mut verts = [None; 4]; let mut k = 0;
            for cc in cs4 { if cc.cmplt(IVec3::ONE).any() || cc.cmpgt(g.dims - IVec3::splat(3)).any() { break; } if let Some(cv) = cell[ci(cc.x, cc.y, cc.z)] { verts[k] = Some(cv); k += 1; } }
            if k != 4 { continue; }
            let mut verts: Vec<(Vec3, Vec3, [f32; NMAT], f32)> = verts.iter().map(|v| v.unwrap()).collect();
            if v0 < 0.0 { verts.reverse(); }
            let wp: Vec<Vec3> = verts.iter().map(|c| world(c.0)).collect();
            // Outward face normal. The emitted triangles are (0,2,1),(0,3,2), so the outward normal is
            // (p3-p1) x (p2-p0); the old (p2-p0) x (p3-p1) pointed INTO the solid and build cells (bf = 1)
            // took it verbatim -> inward build normals (ea_ruin pass 11/12 request).
            let face = (wp[3] - wp[1]).cross(wp[2] - wp[0]).normalize_or(Vec3::Y);
            let base = out.pos.len() as u32;
            for (k, c) in verts.iter().enumerate() {
                let nn = c.1.lerp(face, c.3).normalize_or(face);
                out.pos.push(wp[k].to_array()); out.nrm.push(nn.to_array()); out.wx.push(c.2); out.w.push({ let mut b = [0f32; 8]; for (s, x) in c.2.iter().enumerate() { b[base_slot(s as u8)] += x; } b });
            }
            let nv = |k: usize| Vec3::from(out.nrm[base as usize + k]);
            let agree = |a: usize, b: usize, c: usize| (wp[b] - wp[a]).cross(wp[c] - wp[a]).normalize_or_zero().dot(nv(a) + nv(b) + nv(c));
            let d02 = agree(0, 2, 1).min(agree(0, 3, 2));
            let d13 = agree(0, 3, 1).min(agree(1, 3, 2));
            if d02 >= d13 { out.idx.extend([base, base + 2, base + 1, base, base + 3, base + 2]); }
            else { out.idx.extend([base, base + 3, base + 1, base + 1, base + 3, base + 2]); }
        }
    } } }
    out
}

/// Scratch copy of just the chunks `cs` (and their 26 neighbours) for previews: cheap compared with
/// cloning the whole world; voxels outside fall back to the base terrain.
pub fn fork_chunks(w: &World, cs: &HashSet<IVec3>) -> World {
    let mut chunks = HashMap::new();
    for c in cs { for z in -1..=1 { for y in -1..=1 { for x in -1..=1 { let k = *c + IVec3::new(x, y, z); if let Some(ch) = w.chunks.get(&k) { chunks.entry(k).or_insert_with(|| ch.clone()); } } } } }
    World { chunks, dirty: HashSet::new(), min: w.min, max: w.max, height: w.height }
}

