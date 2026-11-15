//! Mason: free-form level building (fable_orch/E_BUILD_PLAN.md). A level is a list of PIECES, not voxel
//! cells: a piece is a shape with a free position, rotation and size, an edge radius, a blend width and a
//! tint. Every piece that touches is FUSED into one solid (a signed distance field: add pieces melt together
//! over their blend width, cut pieces carve doors and windows) and the solid is SKINNED with one watertight
//! surface (surface nets on a global lattice, each vertex pulled onto the true surface, normals from the
//! field). Joins are computed, never authored, so any angle or size joins with no seam and no grid.
//! - `field` is the whole truth: the skin, the tint blend and the crease shade all read it (later: collision,
//!   weathering masks, voxel bites).
//! - The skin is cut in chunks of `N` cells; a vertex is a pure function of the field on the global lattice,
//!   so two chunks compute the same border vertices bit for bit (test `skin_is_one_closed_surface`).
//! - Bodies collide with the fused solid itself (`gap`, `capsule_hits`, `ground`, `top`; the hero in
//!   platformer.rs): what is drawn is what is walked on. mason.mode {solid: false} lets them pass through.
//! - `voxel_skin` draws the same pieces the old way (0.5 m voxels) for BEFORE shots: RPC mason.mode {voxel}.
//! - A PATH piece is a wall, walkway or bridge swept along a curve through its points (any bend, any slope).
//!   With `found` it grows its own foundation: `prepare` looks down from the foot line at every other piece
//!   and the wall gets a wider course down to that ground, however uneven.
//! RPC (serve.rs, all answer with mason.state): mason.state {} | mason.set {pieces: [..], h?} | mason.add
//! {piece} | mason.remove {index} | mason.clear {} | mason.undo {} | mason.redo {} | mason.mode {voxel, h?, solid?} |
//! mason.load {path} | mason.save {path}. A piece: {shape: block|drum|cone|arch|ball, pos: [x, y, z] (m),
//! size: [x, y, z] (m, full size along its own axes), rot: [yaw, pitch, roll] (deg), round (m), blend (m),
//! cut (bool), tint: [r, g, b], a, b (arch: opening width and spring height as fractions; cone: top/base)}.
//! A path: {shape: "path", pts: [[x, y, z], ..] (the foot line; pos is optional), size: [width, height, 0],
//! found: true | metres}. mason.replace {index, piece} swaps one piece (move a point = bend the wall);
//! with live: true it is a step of a drag (a whole drag is ONE undo step). State: `checked` chunks were looked
//! at by the last change, `reskinned` of them hold surface, in `skin_ms`.
//! MEGALITHIC (mason/mega.rs): pieces from 0.1 m to 500 m in one level. mason.mode {lod: 4} makes the skin adapt
//! to the viewer (0.125 m cells near the focus, doubling with distance to 2 m; lod 0 = one cell size, as before);
//! the focus follows the hero, mason.focus {pos} pins it (a camera), mason.focus {} frees it. A piece's `joint`
//! (m) = the course height of cyclopean masonry: V joints cut into its surface. mason.mega {kind: colonnade |
//! bridge | gate | stairs | ziggurat | plinth | dome | vault | buttress, pos, yaw, ..} adds a megalithic structure
//! (it turns lod on; answers `first`, `added`); mason.array {from, count, copies, step | radial: {center, deg}}
//! and mason.mirror {from, count, axis: x|z, at} repeat a group of pieces.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use serde_json::{Value, json};
use std::sync::Arc;

mod brush;
mod dress;
mod kit;
mod mega;
mod pad;
mod shell;
pub use brush::{Brush, paint};
pub use pad::{Pad, pad_apply, pad_ui};

/// Skin chunk: cells per axis.
const N: i32 = 32;
/// Coarse block: cells per axis. A block whose centre is farther from the surface than its half diagonal
/// holds no surface (the field is 1-Lipschitz) and is filled without sampling.
const B: i32 = 4;
/// Samples per axis of one chunk: lattice index -1..=N (the low layer belongs to the neighbour chunk; it is
/// sampled here too so the quads on the border find all four of their cells).
const S: i32 = N + 2;
/// How far along the normal the crease shade looks (m).
const AO_REACH: f32 = 0.6;
/// A path is cut into straight runs of about this length (m).
const PATH_STEP: f32 = 0.5;
/// A grown foundation: how far it stands out from the wall face (m), how far it laps up the wall's foot (m),
/// how deep it beds into the ground (m), and the steepest taper of its underside (rise / run).
const FOOT_OUT: f32 = 0.3;
const FOOT_UP: f32 = 0.45;
const FOOT_IN: f32 = 0.4;
const FOOT_SLOPE: f32 = 2.0;
/// Pull of a skin vertex toward the mean of its cell's crossings (steadies the fit where planes agree).
const QEF_PULL: f32 = 0.05;
/// A triangle corner whose smooth normal leaves the triangle's own by more than 30 degrees sits on an edge or
/// a crease: it takes the triangle's normal, so the edge reads crisp (this is the cosine).
const SHARP_COS: f32 = 0.866;
/// A cell whose crossings' normals leave their mean by more than 18 degrees holds a sharp feature (cosine).
const FEATURE_COS: f32 = 0.95;
/// A cell whose eight corner samples lie on one plane to within this part of a cell, and whose centre agrees
/// to FLAT_MID, holds a flat face: its vertex and normal come straight from the samples (three more samples
/// instead of about seventy).
const FLAT_TOL: f32 = 0.002;
const FLAT_MID: f32 = 0.001;
/// To within this part of a cell the face is even (gently curved, no edge or crease in the cell): its vertex is
/// the crossings' mean dropped onto the surface, its normal the field's own there.
const EVEN_TOL: f32 = 0.03;
/// Centres of a cell's six faces (cell units).
const FACE_MID: [[f32; 3]; 6] = [[0.5, 0.5, 0.0], [0.5, 0.5, 1.0], [0.5, 0.0, 0.5], [0.5, 1.0, 0.5], [0.0, 0.5, 0.5], [1.0, 0.5, 0.5]];
const CORNERS: [[i32; 3]; 8] = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]];
const EDGES: [[usize; 2]; 12] = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// a box with rounded edges
    Block,
    /// an upright cylinder: size.x is the diameter, size.y the height
    Drum,
    /// an upright cone frustum: size.x is the base diameter, size.y the height, `a` = top / base
    Cone,
    /// a block with an arched opening through its own z axis, open to the base: `a` = opening width /
    /// block width, `b` = spring height / block height
    Arch,
    /// an ellipsoid
    Ball,
    /// a triangular prism lying along its own z: the base (size.x wide) at the bottom, the apex line size.y up;
    /// `a` = where the apex sits across the base, -1 .. 1 (0 = a gable, 1 or -1 = a lean-to / ramp)
    Wedge,
    /// a pyramid on a size.x by size.z base, size.y tall; `a` = the length of its ridge along z as a part of
    /// size.z (0 = a point, more = a hip roof); `b` = how much of its height is kept (1 = all, less = a frustum)
    Pyramid,
    /// an upright prism with `a` flat sides (4 .. 24; 8 = octagonal): size.x is its width across the flats
    Prism,
    /// a flat slab of any outline: `pts` = the outline's corners in the piece's own frame (x and z are read),
    /// size.y its thickness; size.x and size.z must hold the outline
    Slab,
    /// an outline turned round the piece's own upright axis (a peak, a dome, a turned column): `pts` = the
    /// outline as (radius, 0, height) from the piece's middle; size must hold it
    Lathe,
    /// a doorway-shaped solid along its own z, standing on its base (a cut of this opens a wall): size.x wide,
    /// size.y high; `a` = its head (0 round, 1 pointed, 2 flat, 3 segmental), `b` = spring height / height
    Opening,
    /// a wall, walkway or bridge swept along a curve through `pts` (its foot line): size.x is the width,
    /// size.y the height above the foot line; `found` > 0 grows a foundation down to the ground
    Path,
}

/// What a piece is made of. It sets how the piece joins when it names no blend of its own: masonry and
/// timber meet what they touch in a crisp line, rock and earth melt into it. (User 11-10: no lumpy look.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Masonry,
    Timber,
    Rock,
    Earth,
}

impl Kind {
    /// (edge radius m, blend width m, tint sRGB) of a piece that names none.
    pub fn defaults(self) -> (f32, f32, [f32; 3]) {
        match self {
            Kind::Masonry => (0.02, 0.03, [0.62, 0.6, 0.56]),
            Kind::Timber => (0.02, 0.03, [0.45, 0.33, 0.22]),
            Kind::Rock => (0.4, 0.5, [0.4, 0.41, 0.38]),
            Kind::Earth => (0.6, 0.8, [0.42, 0.36, 0.26]),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Masonry => "masonry",
            Kind::Timber => "timber",
            Kind::Rock => "rock",
            Kind::Earth => "earth",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub shape: Shape,
    pub pos: Vec3,
    pub rot: Quat,
    /// full size in metres along the piece's own x, y, z
    pub size: Vec3,
    /// edge radius (m)
    pub round: f32,
    /// how wide this piece melts into what it touches (m); 0 = a hard join
    pub blend: f32,
    /// a cut piece carves the solid instead of adding to it
    pub cut: bool,
    pub tint: [f32; 3],
    pub a: f32,
    pub b: f32,
    /// path: the curve's control points in the piece's own frame (pos and rot place them)
    pub pts: Vec<Vec3>,
    /// path: grow a foundation down to whatever lies under the foot line, at most this deep (m); 0 = none
    pub found: f32,
    /// path: the curve laid out in the world (made by `prepare`, never authored)
    pub path: Option<Arc<PathData>>,
    /// what it is made of (JSON "mat"): the default edge radius, blend width and tint
    pub kind: Kind,
    /// megalithic: the course height (m) of cyclopean masonry, V joints cut into the piece's own surface
    /// (JSON "joint"); 0 = smooth
    pub joint: f32,
}

/// One straight run of a path's foot line (world space) with the foundation depth at each end.
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    a: Vec3,
    b: Vec3,
    fa: f32,
    fb: f32,
    /// the curve's direction at each end (unit): the true curve over the run is the Hermite arc through
    /// a and b along these
    ta: Vec3,
    tb: Vec3,
    /// the run seen from above (b - a), and 1 / its squared length (0 for a run with no length)
    ab: Vec2,
    inv: f32,
}

/// A path piece laid out in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct PathData {
    segs: Vec<Seg>,
    /// steepest slope of the foot line plus the foundation's underside: the distance is divided by
    /// sqrt(1 + slope^2), so it never over-estimates
    slope: f32,
    centre: Vec3,
    reach: f32,
}

impl Default for Piece {
    fn default() -> Self {
        Piece { shape: Shape::Block, pos: Vec3::ZERO, rot: Quat::IDENTITY, size: Vec3::splat(2.0), round: 0.02, blend: 0.03, cut: false, tint: [0.62, 0.6, 0.56], a: 0.5, b: 0.5, pts: Vec::new(), found: 0.0, path: None, kind: Kind::Masonry, joint: 0.0 }
    }
}

/// Smooth minimum of two distances over width `k`: (value, weight of `b`). Exactly `a` or `b` outside the
/// blend zone, so a far piece changes nothing (chunks that cull it agree bit for bit with chunks that keep it).
fn smin(a: f32, b: f32, k: f32) -> (f32, f32) {
    if k <= 1e-5 {
        return if b < a { (b, 1.0) } else { (a, 0.0) };
    }
    let h = 0.5 + 0.5 * (a - b) / k;
    if h <= 0.0 {
        return (a, 0.0);
    }
    if h >= 1.0 {
        return (b, 1.0);
    }
    (a + (b - a) * h - k * h * (1.0 - h), h)
}

fn sd_box(l: Vec3, e: Vec3, r: f32) -> f32 {
    let r = r.clamp(0.0, e.min_element() * 0.95);
    let q = l.abs() - (e - Vec3::splat(r));
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
}

fn box2(d: Vec2) -> f32 {
    d.x.max(d.y).min(0.0) + d.max(Vec2::ZERO).length()
}

/// Cone frustum about y: half height `h`, radius `r1` at -h and `r2` at +h.
fn sd_cone(l: Vec3, h: f32, r1: f32, r2: f32) -> f32 {
    let q = Vec2::new(Vec2::new(l.x, l.z).length(), l.y);
    let k1 = Vec2::new(r2, h);
    let k2 = Vec2::new(r2 - r1, 2.0 * h);
    let ca = Vec2::new(q.x - q.x.min(if q.y < 0.0 { r1 } else { r2 }), q.y.abs() - h);
    let cb = q - k1 + k2 * ((k1 - q).dot(k2) / k2.length_squared()).clamp(0.0, 1.0);
    let s = if cb.x < 0.0 && ca.y < 0.0 { -1.0 } else { 1.0 };
    s * ca.length_squared().min(cb.length_squared()).sqrt()
}

/// The opening of an arch or a doorway seen along its axis (negative inside): half width `ow`, spring line at
/// `ys`, open downward for ever. `prof`: 0 round, 1 pointed, 2 flat, 3 segmental.
fn sd_open(x: f32, y: f32, ow: f32, ys: f32, prof: i32) -> f32 {
    let rect = (x.abs() - ow).max(y - ys);
    let head = match prof {
        1 => Vec2::new(x.abs() + 0.6 * ow, y - ys).length() - 1.6 * ow,
        2 => f32::MAX,
        3 => Vec2::new(x, y - ys + 1.249 * ow).length() - 1.6 * ow,
        _ => Vec2::new(x, y - ys).length() - ow,
    };
    rect.min(head.max(x.abs() - ow))
}

/// How high the head of an opening `w` wide rises above its spring line.
pub(crate) fn head_rise(w: f32, prof: i32) -> f32 {
    0.5 * w * [1.0, 1.483, 0.0, 0.351][prof.clamp(0, 3) as usize]
}

/// Signed distance (negative inside) to the outline `v` (x and z are read), in the plane.
fn sd_poly(v: &[Vec3], p: Vec2) -> f32 {
    let n = v.len();
    if n < 3 {
        return 1e9;
    }
    let (mut d, mut s, mut j) = (f32::MAX, 1.0f32, n - 1);
    for i in 0..n {
        let (vi, vj) = (Vec2::new(v[i].x, v[i].z), Vec2::new(v[j].x, v[j].z));
        let (e, w) = (vj - vi, p - vi);
        let b = w - e * (w.dot(e) / e.length_squared().max(1e-9)).clamp(0.0, 1.0);
        d = d.min(b.length_squared());
        let c = [p.y >= vi.y, p.y < vj.y, e.x * w.y > e.y * w.x];
        if c.iter().all(|x| *x) || c.iter().all(|x| !*x) {
            s = -s;
        }
        j = i;
    }
    s * d.sqrt()
}

impl Piece {
    /// Signed distance to this piece (m, negative inside). Never over-estimates (1-Lipschitz).
    pub fn dist(&self, p: Vec3) -> f32 {
        let l = self.rot.conjugate() * (p - self.pos);
        let e = self.size * 0.5;
        let d = self.own_dist(p, l, e);
        if self.joint > 0.0 && !self.cut && !matches!(self.shape, Shape::Path | Shape::Ball) { mega::jointed(self, l, e, d) } else { d }
    }

    /// The shape's own distance: `l` is `p` in the piece's frame, `e` half its size.
    fn own_dist(&self, p: Vec3, l: Vec3, e: Vec3) -> f32 {
        match self.shape {
            Shape::Block => sd_box(l, e, self.round),
            Shape::Drum => {
                let r = self.round.clamp(0.0, e.x.min(e.y) * 0.95);
                box2(Vec2::new(Vec2::new(l.x, l.z).length() - (e.x - r), l.y.abs() - (e.y - r))) - r
            }
            Shape::Cone => {
                let r = self.round.clamp(0.0, e.x.min(e.y) * 0.5);
                sd_cone(l, (e.y - r).max(1e-3), (e.x - r).max(0.0), (e.x * self.a.clamp(0.0, 1.0) - r).max(0.0)) - r
            }
            Shape::Arch => {
                let block = sd_box(l, e, self.round);
                // the whole part of `a` picks the head (0 round, 1 pointed, 2 flat, 3 segmental), the rest the width
                let prof = self.a.floor().clamp(0.0, 3.0);
                let ow = e.x * (self.a - prof).clamp(0.05, 0.95);
                let ys = -e.y + self.size.y * self.b.clamp(0.0, 1.0);
                let open = sd_open(l.x, l.y, ow, ys, prof as i32);
                // the block minus the opening, its arris eased by the edge radius
                -smin(-block, open, self.round * 2.0).0
            }
            Shape::Ball => ((l / e).length() - 1.0) * e.min_element(),
            Shape::Wedge => {
                // two sloped planes from the base corners to the apex line, the base and the two ends
                let ax = e.x * self.a.clamp(-1.0, 1.0);
                let (rx, lx) = (e.x - ax, e.x + ax);
                let right = ((l.x - e.x) * 2.0 * e.y + (l.y + e.y) * rx) / (4.0 * e.y * e.y + rx * rx).sqrt().max(1e-6);
                let left = ((-l.x - e.x) * 2.0 * e.y + (l.y + e.y) * lx) / (4.0 * e.y * e.y + lx * lx).sqrt().max(1e-6);
                right.max(left).max(-(l.y + e.y)).max(l.z.abs() - e.z)
            }
            Shape::Pyramid => {
                let run = e.z * (1.0 - self.a.clamp(0.0, 0.98));
                let zz = l.z.abs() - (e.z - run);
                let dx = (l.x.abs() * 2.0 * e.y + (l.y - e.y) * e.x) / (4.0 * e.y * e.y + e.x * e.x).sqrt().max(1e-6);
                let dz = (zz * 2.0 * e.y + (l.y - e.y) * run) / (4.0 * e.y * e.y + run * run).sqrt().max(1e-6);
                // `b` < 1 cuts the top off (a frustum: mansard roofs, obelisk shafts, battered bases)
                dx.max(dz).max(-(l.y + e.y)).max(l.y + e.y - self.size.y * self.b.clamp(0.05, 1.0))
            }
            Shape::Prism => {
                let sec = std::f32::consts::TAU / self.a.round().clamp(4.0, 24.0);
                let ang = l.z.atan2(l.x);
                let t = ang - sec * (ang / sec).round();
                (Vec2::new(l.x, l.z).length() * t.cos() - e.x).max(l.y.abs() - e.y)
            }
            Shape::Slab => {
                let d2 = sd_poly(&self.pts, Vec2::new(l.x, l.z));
                let flat = box2(Vec2::new(d2, l.y.abs() - e.y));
                if self.a >= 1.0 {
                    // a swelled slab (a = 1 + slope): `b` thick at its outline, thicker by `slope` for every metre
                    // inside it, up to the full thickness; cut off flat at its own -z (the ground it stands on).
                    // Both are lower bounds of the distance, so their max is one too.
                    let k = (self.a - 1.0).max(0.01);
                    let roof = (d2 + (l.y.abs() - self.b) / k) / (1.0 + 1.0 / (k * k)).sqrt();
                    flat.max(roof).max(-(l.z + e.z))
                } else {
                    flat
                }
            }
            // the outline turned round the piece's own y: exact, the plane (radius, height) holds the nearest point
            Shape::Lathe => sd_poly(&self.pts, Vec2::new(Vec2::new(l.x, l.z).length(), l.y)),
            Shape::Opening => {
                let ys = -e.y + self.size.y * self.b.clamp(0.0, 1.0);
                sd_open(l.x, l.y, e.x, ys, self.a.round().clamp(0.0, 3.0) as i32).max(-(l.y + e.y)).max(l.z.abs() - e.z)
            }
            Shape::Path => match &self.path {
                Some(d) => path_dist(d, self.size.x, self.size.y, self.round, p),
                None => 1e9,
            },
        }
    }

    /// Centre of a sphere that holds the piece.
    fn mid(&self) -> Vec3 {
        match &self.path {
            Some(d) if self.shape == Shape::Path => d.centre,
            _ => self.pos,
        }
    }

    /// Radius of that sphere.
    fn reach(&self) -> f32 {
        match &self.path {
            Some(d) if self.shape == Shape::Path => d.reach,
            _ => self.size.length() * 0.5,
        }
    }

    /// How many times nearer than the truth `dist` may answer far from the piece (it never over-estimates).
    fn slack(&self) -> f32 {
        match (self.shape, &self.path) {
            (Shape::Ball, _) => self.size.max_element() / self.size.min_element().max(1e-3),
            (Shape::Path, Some(d)) => (1.0 + d.slope * d.slope).sqrt(),
            // planes only: past a sharp apex or corner the answer is nearer than the truth by the corner's sharpness
            (Shape::Prism, _) => 1.5,
            (Shape::Wedge | Shape::Pyramid, _) => (self.size.length() / self.size.min_element().max(1e-3)).min(12.0),
            _ => 1.0,
        }
    }

    /// Half the size of a box along the world's axes, centred on `mid`, that holds the piece (a ball round a
    /// long flat rock reaches far above it; the box does not).
    fn half(&self) -> Vec3 {
        if self.shape == Shape::Path {
            return Vec3::splat(self.reach());
        }
        let e = self.size * 0.5;
        // a drum and a cone are round about their own y: as wide along z as along x
        let e = match self.shape {
            Shape::Drum | Shape::Cone | Shape::Lathe => Vec3::new(e.x, e.y, e.x),
            // a prism's corners stand out past its flats
            Shape::Prism => Vec3::new(e.x * 1.42, e.y, e.x * 1.42),
            _ => e,
        };
        let m = Mat3::from_quat(self.rot);
        m.x_axis.abs() * e.x + m.y_axis.abs() * e.y + m.z_axis.abs() * e.z
    }

    fn near(&self, lo: Vec3, hi: Vec3, m: f32) -> bool {
        let c = self.mid();
        ((c - c.clamp(lo, hi)).abs() - self.half()).max(Vec3::ZERO).length() <= m * self.slack()
    }

    /// This piece as the box lo..hi needs it (None: it cannot matter within `m` of the surface there).
    /// A path keeps only its runs near the box.
    fn clipped(&self, lo: Vec3, hi: Vec3, m: f32) -> Option<Piece> {
        if !self.near(lo, hi, m) {
            return None;
        }
        let d = match &self.path {
            Some(d) if self.shape == Shape::Path => d,
            _ => return Some(self.clone()),
        };
        // seen from above: a run farther from the box than the wall's half width plus the margin cannot matter
        let far = self.size.x * 0.5 + FOOT_OUT + m * self.slack();
        let segs: Vec<Seg> = d
            .segs
            .iter()
            .filter(|s| {
                let c = (s.a + s.b) * 0.5;
                let off = Vec2::new(c.x - c.x.clamp(lo.x, hi.x), c.z - c.z.clamp(lo.z, hi.z));
                off.length() <= Vec2::new(s.b.x - s.a.x, s.b.z - s.a.z).length() * 0.5 + far
            })
            .cloned()
            .collect();
        if segs.is_empty() {
            return None;
        }
        let mut q = self.clone();
        q.path = Some(Arc::new(PathData { segs, slope: d.slope, centre: d.centre, reach: d.reach }));
        Some(q)
    }

    /// Two versions of one path that differ only in where its runs go (a point moved, a foundation regrew).
    fn same_but_runs(&self, o: &Piece) -> bool {
        let slope = |q: &Piece| q.path.as_ref().map(|d| d.slope);
        self.shape == Shape::Path && o.shape == Shape::Path && slope(self).is_some() && slope(self) == slope(o) && self.size == o.size && self.round == o.round && self.blend == o.blend && self.tint == o.tint && self.cut == o.cut
    }

    /// Lays a path out in the world: the curve through `pts` cut into short runs and, with `ground` given
    /// and `found` > 0, how deep the foundation grows under each point to reach that ground.
    fn lay(&self, ground: Option<&[Piece]>) -> PathData {
        let w: Vec<Vec3> = self.pts.iter().map(|p| self.pos + self.rot * *p).collect();
        let mut line: Vec<Vec3> = Vec::new();
        for i in 0..w.len().saturating_sub(1) {
            let (p0, p1, p2, p3) = (w[i.saturating_sub(1)], w[i], w[i + 1], w[(i + 2).min(w.len() - 1)]);
            let n = ((p2 - p1).length() / PATH_STEP).ceil().clamp(1.0, 64.0) as usize;
            for k in 0..n {
                line.push(catmull(p0, p1, p2, p3, k as f32 / n as f32));
            }
        }
        if w.len() > 1 {
            line.push(w[w.len() - 1]);
        }
        let run = |a: Vec3, b: Vec3| Vec2::new(b.x - a.x, b.z - a.z).length();
        let mut f = vec![0.0f32; line.len()];
        if let Some(g) = ground.filter(|_| self.found > 0.0) {
            for (i, c) in line.iter().enumerate() {
                // look straight down from just inside the wall's foot for the ground
                let mut depth = -0.25f32;
                for _ in 0..200 {
                    let d = field(g, Vec3::new(c.x, c.y - depth, c.z)).0;
                    if d < 0.03 {
                        f[i] = depth.max(0.0) + FOOT_IN;
                        break;
                    }
                    depth += d.max(0.05);
                    if depth > self.found {
                        break;
                    }
                }
            }
            // a foundation never ends in a cliff of its own: its underside tapers away from where it is deep
            for i in 1..f.len() {
                f[i] = f[i].max(f[i - 1] - FOOT_SLOPE * run(line[i - 1], line[i]));
            }
            for i in (0..f.len().saturating_sub(1)).rev() {
                f[i] = f[i].max(f[i + 1] - FOOT_SLOPE * run(line[i], line[i + 1]));
            }
        }
        let tan = |i: usize| (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).normalize_or_zero();
        let mut slope = 0.0f32;
        let mut segs = Vec::new();
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for i in 0..line.len().saturating_sub(1) {
            let (a, b) = (line[i], line[i + 1]);
            let r = run(a, b).max(1e-3);
            slope = slope.max((b.y - a.y).abs() / r);
            lo = lo.min(a.min(b));
            hi = hi.max(a.max(b));
            let ab = Vec2::new(b.x - a.x, b.z - a.z);
            let inv = if ab.length_squared() > 1e-8 { 1.0 / ab.length_squared() } else { 0.0 };
            segs.push(Seg { a, b, fa: f[i], fb: f[i + 1], ta: tan(i), tb: tan(i + 1), ab, inv });
        }
        let fmax = f.iter().cloned().fold(0.0f32, f32::max);
        let xr = self.size.x * 0.5 + FOOT_OUT + self.size.y + fmax;
        if segs.is_empty() {
            return PathData { segs, slope: 0.0, centre: self.pos, reach: 0.0 };
        }
        // the slope is kept in steps of 0.25 (rounded, then one step up): a small edit rarely changes it, so the
        // rest of the path keeps its distances, and its skin, bit for bit
        // (a foundation's underside never tapers faster than FOOT_SLOPE, so that bound stands in for it)
        let slope = (if slope > 0.0 { (slope.min(3.0) * 4.0).round() / 4.0 + 0.25 } else { 0.0 }) + if fmax > 0.0 { FOOT_SLOPE } else { 0.0 };
        PathData { segs, slope, centre: (lo + hi) * 0.5, reach: (hi - lo).length() * 0.5 + xr }
    }

    pub fn from_json(v: &Value) -> Result<Piece, String> {
        let mut p = Piece::default();
        p.shape = match v.get("shape").and_then(|s| s.as_str()).unwrap_or("block") {
            "block" => Shape::Block,
            "drum" => Shape::Drum,
            "cone" => Shape::Cone,
            "arch" => Shape::Arch,
            "ball" => Shape::Ball,
            "wedge" => Shape::Wedge,
            "pyramid" => Shape::Pyramid,
            "prism" => Shape::Prism,
            "slab" => Shape::Slab,
            "lathe" => Shape::Lathe,
            "opening" => Shape::Opening,
            "path" => Shape::Path,
            o => return Err(format!("shape '{o}': block | drum | cone | arch | ball | wedge | pyramid | prism | slab | opening | path")),
        };
        if let Some(m) = v.get("mat").and_then(|x| x.as_str()) {
            p.kind = match m {
                "masonry" | "stone" => Kind::Masonry,
                "timber" | "wood" => Kind::Timber,
                "rock" => Kind::Rock,
                "earth" => Kind::Earth,
                o => return Err(format!("mat '{o}': masonry | timber | rock | earth")),
            };
            (p.round, p.blend, p.tint) = p.kind.defaults();
        }
        p.pos = match f3(v.get("pos")) {
            Some(a) => Vec3::from_array(a),
            None if p.shape == Shape::Path => Vec3::ZERO,
            None => return Err("a piece needs pos: [x, y, z] in metres".into()),
        };
        if let Some(s) = f3(v.get("size")) {
            p.size = Vec3::from_array(s).clamp(Vec3::splat(0.05), Vec3::splat(600.0));
        } else if p.shape == Shape::Path {
            p.size = Vec3::new(1.5, 5.0, 0.05);
        }
        if let Some(list) = v.get("pts").and_then(|x| x.as_array()) {
            p.pts = list.iter().map(|x| f3(Some(x)).map(Vec3::from_array).ok_or("pts: [[x, y, z], ..]".to_string())).collect::<Result<Vec<_>, String>>()?;
        }
        if p.shape == Shape::Path && p.pts.len() < 2 {
            return Err("a path needs pts: two or more [x, y, z] points along its foot line".into());
        }
        p.found = match v.get("found") {
            Some(Value::Bool(true)) => 8.0,
            Some(x) => x.as_f64().unwrap_or(0.0) as f32,
            None => 0.0,
        }
        .clamp(0.0, 40.0);
        if let Some(r) = f3(v.get("rot")) {
            p.rot = Quat::from_euler(EulerRot::YXZ, r[0].to_radians(), r[1].to_radians(), r[2].to_radians());
        }
        let f = |k: &str, d: f32| v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(d);
        p.round = f("round", p.round).max(0.0);
        p.blend = f("blend", p.blend).clamp(0.0, 4.0);
        p.a = f("a", p.a);
        p.b = f("b", p.b);
        p.joint = f("joint", 0.0).clamp(0.0, 60.0);
        p.cut = v.get("cut").and_then(|x| x.as_bool()).unwrap_or(false);
        if let Some(t) = f3(v.get("tint")) {
            p.tint = t;
        }
        Ok(p)
    }

    pub fn to_json(&self) -> Value {
        let (y, x, z) = self.rot.to_euler(EulerRot::YXZ);
        let shape = match self.shape {
            Shape::Block => "block",
            Shape::Drum => "drum",
            Shape::Cone => "cone",
            Shape::Arch => "arch",
            Shape::Ball => "ball",
            Shape::Wedge => "wedge",
            Shape::Pyramid => "pyramid",
            Shape::Prism => "prism",
            Shape::Slab => "slab",
            Shape::Lathe => "lathe",
            Shape::Opening => "opening",
            Shape::Path => "path",
        };
        let mut j = json!({
            "shape": shape, "pos": self.pos.to_array(), "size": self.size.to_array(),
            "rot": [y.to_degrees(), x.to_degrees(), z.to_degrees()], "round": self.round, "blend": self.blend,
            "cut": self.cut, "tint": self.tint, "a": self.a, "b": self.b,
        });
        j["mat"] = json!(self.kind.name());
        if self.joint > 0.0 {
            j["joint"] = json!(self.joint);
        }
        if self.shape == Shape::Path {
            j["pts"] = json!(self.pts.iter().map(|p| p.to_array()).collect::<Vec<_>>());
            j["found"] = json!(self.found);
        }
        if matches!(self.shape, Shape::Slab | Shape::Lathe) {
            j["pts"] = json!(self.pts.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        }
        j
    }
}

fn f3(v: Option<&Value>) -> Option<[f32; 3]> {
    let a = v?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()? as f32, a[1].as_f64()? as f32, a[2].as_f64()? as f32])
}

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    (p1 * 2.0 + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * (t * t) + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * (t * t * t)) * 0.5
}

/// Distance to a path piece: its cross-section (the wall, plus the foundation course where one grew) swept
/// along the runs, divided by sqrt(1 + slope^2) so it never over-estimates on a climbing path.
fn path_dist(d: &PathData, w: f32, hgt: f32, round: f32, p: Vec3) -> f32 {
    let (hw, hh) = (w * 0.5, hgt * 0.5);
    let r = round.clamp(0.0, hw.min(hh) * 0.95);
    // the cross-section at one point of the foot line: the wall, plus the foundation course where one grew
    let xs = |lat: f32, foot: f32, f: f32| {
        let mut v = box2(Vec2::new(lat - (hw - r), (p.y - (foot + hh)).abs() - (hh - r))) - r;
        if f > 0.0 {
            // a wider course from the ground up to just over the wall's foot; it thins to nothing where its
            // depth runs out
            let g = (f / 0.6).min(1.0);
            let half = (f + FOOT_UP * g) * 0.5;
            let fr = r.min(0.12).min(half * 0.9);
            let df = box2(Vec2::new(lat - (hw + FOOT_OUT * g - fr), (p.y - (foot - f + half)).abs() - (half - fr))) - fr;
            v = smin(v, df, 0.04 * g).0;
        }
        v
    };
    // the nearest straight run. A run cannot come nearer than its distance seen from above less the wall's half
    // width and footing, so the run nearest from above is valued first and most of the others are passed over;
    // the choice is the one a full search makes (the lowest value, the first run on a tie)
    let plan = |s: &Seg| {
        let ap = Vec2::new(p.x - s.a.x, p.z - s.a.z);
        let t = (ap.dot(s.ab) * s.inv).clamp(0.0, 1.0);
        ((ap - s.ab * t).length_squared(), t)
    };
    let value = |s: &Seg, l: f32, t: f32| xs(l.sqrt(), s.a.y + (s.b.y - s.a.y) * t, s.fa + (s.fb - s.fa) * t);
    // (squared distance seen from above, where along the run) of the first runs, kept for the second pass
    let mut seen = [(0.0f32, 0.0f32); 48];
    let mut first = (f32::MAX, usize::MAX);
    for (i, s) in d.segs.iter().enumerate() {
        let lt = plan(s);
        if i < seen.len() {
            seen[i] = lt;
        }
        if lt.0 < first.0 {
            first = (lt.0, i);
        }
    }
    let Some(s0) = d.segs.get(first.1) else { return 1e9 };
    let t0 = plan(s0).1;
    let mut best = (value(s0, first.0, t0), first.1, t0);
    let gain = hw + FOOT_OUT + 0.02;
    for (i, s) in d.segs.iter().enumerate() {
        let (l, t) = if i < seen.len() { seen[i] } else { plan(s) };
        let reach = best.0 + gain;
        if i == first.1 || reach < 0.0 || l > reach * reach {
            continue;
        }
        let v = value(s, l, t);
        if v < best.0 || (v == best.0 && i < best.1) {
            best = (v, i, t);
        }
    }
    let (s, mut t) = (&d.segs[best.1], best.2);
    // then the true curve over that run (the Hermite arc through its ends along the curve's tangents), so a
    // curved wall's faces turn smoothly: straight runs alone shade as flat 0.5 m facets
    let len = (s.b - s.a).length();
    let (m0, m1) = (s.ta * len, s.tb * len);
    let arc = |t: f32| {
        let (t2, t3) = (t * t, t * t * t);
        (
            s.a * (2.0 * t3 - 3.0 * t2 + 1.0) + m0 * (t3 - 2.0 * t2 + t) + s.b * (3.0 * t2 - 2.0 * t3) + m1 * (t3 - t2),
            s.a * (6.0 * t2 - 6.0 * t) + m0 * (3.0 * t2 - 4.0 * t + 1.0) + s.b * (6.0 * t - 6.0 * t2) + m1 * (3.0 * t2 - 2.0 * t),
        )
    };
    for _ in 0..2 {
        let (c, dc) = arc(t);
        let l2 = dc.x * dc.x + dc.z * dc.z;
        if l2 > 1e-8 {
            t = (t + ((p.x - c.x) * dc.x + (p.z - c.z) * dc.z) / l2).clamp(0.0, 1.0);
        }
    }
    let c = arc(t).0;
    xs(Vec2::new(p.x - c.x, p.z - c.z).length(), c.y, s.fa + (s.fb - s.fa) * t) / (1.0 + d.slope * d.slope).sqrt()
}

/// The pieces as the field needs them: every path laid out in the world, and every path with `found` > 0
/// given its foundation depths by looking down at all the other pieces (as they stand before any foundation,
/// so the order of the list does not matter). `skin` and `voxel_skin` call it; `field` and `skin_chunk`
/// expect it done.
pub fn prepare(ps: &[Piece]) -> Vec<Piece> {
    let mut out: Vec<Piece> = ps.to_vec();
    for q in out.iter_mut().filter(|q| q.shape == Shape::Path) {
        q.path = Some(Arc::new(q.lay(None)));
    }
    let bare = out.clone();
    for i in 0..out.len() {
        if out[i].shape == Shape::Path && out[i].found > 0.0 {
            let ground: Vec<Piece> = bare.iter().enumerate().filter(|(j, q)| *j != i && !q.cut).map(|(_, q)| q.clone()).collect();
            let laid = out[i].lay(Some(&ground));
            out[i].path = Some(Arc::new(laid));
        }
    }
    out
}

#[cfg(test)]
thread_local! {
    /// `field` calls made on this thread (a test measures what a skin costs with it)
    static CALLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The fused solid at `p`: (signed distance in metres, blended tint).
pub fn field(ps: &[Piece], p: Vec3) -> (f32, [f32; 3]) {
    #[cfg(test)]
    CALLS.with(|c| c.set(c.get() + 1));
    let (mut d, mut t) = (1e9f32, [0.6f32; 3]);
    for q in ps.iter().filter(|q| !q.cut) {
        let (v, w) = smin(d, q.dist(p), q.blend);
        d = v;
        if w >= 1.0 {
            t = q.tint;
        } else if w > 0.0 {
            for i in 0..3 {
                t[i] += (q.tint[i] - t[i]) * w;
            }
        }
    }
    for q in ps.iter().filter(|q| q.cut) {
        d = -smin(-d, q.dist(p), q.blend).0;
    }
    (d, t)
}

/// How far `p` stands from the solid in true metres, where the field says it is nearer than `within`. The
/// field never over-estimates but may answer too near (a stretched ball, a wall with a foundation: 2.2 times);
/// dividing by how fast it rises at `p` sets that right near the surface. Bodies collide with this.
pub fn gap(ps: &[Piece], p: Vec3, within: f32) -> f32 {
    let d = field(ps, p).0;
    if d >= within {
        return d;
    }
    let e = 0.02;
    let rise = Vec3::new(field(ps, p + Vec3::X * e).0 - d, field(ps, p + Vec3::Y * e).0 - d, field(ps, p + Vec3::Z * e).0 - d).length() / e;
    let d = d / rise.clamp(0.15, 1.0);
    if d < within { past_cuts(ps, p, within).map_or(d, |r| d.max(r)) } else { d }
}

/// The distance from `p` to what the cuts LEFT of the solid, where a cut lies within reach (None: no cut near).
/// `field` subtracts a cut as max(solid, -cut), which in front of a hole still answers the distance to the wall
/// that was cut away (and just inside the hole's mouth, to the cut's own end): a thin phantom barrier across
/// every door and window, and a body could not walk in (E_8: the hero stopped at the gate's human door). Here
/// each piece's nearest point is looked at: if a cut took it, the nearest remaining part of that piece is the
/// hole's rim, at least hypot(distance to the piece, depth of that point in the cut) away. It never
/// over-estimates for a convex cut (a rim is never nearer than that), so a body still cannot pass through.
fn past_cuts(ps: &[Piece], p: Vec3, within: f32) -> Option<f32> {
    let cut_d = |x: Vec3| ps.iter().filter(|q| q.cut).map(|q| q.dist(x)).fold(f32::MAX, f32::min);
    let dc = cut_d(p);
    if dc > 2.0 * within {
        return None;
    }
    let (e, mut best, mut plain, mut soft) = (0.01f32, f32::MAX, f32::MAX, 1e9f32);
    for q in ps.iter().filter(|q| !q.cut) {
        let di = q.dist(p);
        soft = smin(soft, di, q.blend).0;
        plain = plain.min(di);
        if di >= best {
            continue;
        }
        let est = if di <= 0.0 {
            // inside the piece as it was laid: solid, unless a cut holds this point (then its wall is the nearest)
            if dc < 0.0 { -dc } else { di }
        } else if di < 4.0 * within {
            let g = Vec3::new(q.dist(p + Vec3::X * e) - di, q.dist(p + Vec3::Y * e) - di, q.dist(p + Vec3::Z * e) - di).normalize_or_zero();
            let dq = cut_d(p - g * di);
            if dq < -1e-3 { (di * di + dq * dq).sqrt() } else { di }
        } else {
            di
        };
        best = best.min(est);
    }
    // what the blends add where pieces meet (a fillet) stays in the answer
    (best < f32::MAX).then(|| best - (plain - soft).max(0.0))
}

/// True when a standing capsule (feet at `feet`, radius `r`, height `h`) touches the solid.
pub fn capsule_hits(ps: &[Piece], feet: Vec3, r: f32, h: f32) -> bool {
    let len = (h - 2.0 * r).max(0.0);
    // balls along the capsule's axis, no more than a radius apart
    let n = (len / r.max(1e-3)).ceil().max(1.0) as usize;
    (0..=n).any(|i| gap(ps, feet + Vec3::Y * (r + len * i as f32 / n as f32), r) < r - 1e-3)
}

/// The solid's surface at `p`, if the field says it lies within `within`: (which way it faces, what it is made
/// of there).
pub fn ground(ps: &[Piece], p: Vec3, within: f32) -> Option<(Vec3, Kind)> {
    if field(ps, p).0.abs() > within {
        return None;
    }
    let n = grad(ps, p, 0.03).normalize_or_zero();
    let kind = ps.iter().filter(|q| !q.cut).map(|q| (q.dist(p), q.kind)).min_by(|a, b| a.0.total_cmp(&b.0))?.1;
    Some((if n == Vec3::ZERO { Vec3::Y } else { n }, kind))
}

/// The top of the solid in the column (x, z), looking down from `y` at most `depth` metres.
pub fn top(ps: &[Piece], x: f32, z: f32, y: f32, depth: f32) -> Option<f32> {
    let mut t = 0.0;
    while t <= depth {
        let d = field(ps, Vec3::new(x, y - t, z)).0;
        if d < 0.004 {
            return Some(y - t);
        }
        t += d.max(0.01);
    }
    None
}

fn grad(ps: &[Piece], p: Vec3, e: f32) -> Vec3 {
    Vec3::new(
        field(ps, p + Vec3::X * e).0 - field(ps, p - Vec3::X * e).0,
        field(ps, p + Vec3::Y * e).0 - field(ps, p - Vec3::Y * e).0,
        field(ps, p + Vec3::Z * e).0 - field(ps, p - Vec3::Z * e).0,
    ) / (2.0 * e)
}

/// Which way the field rises at `p` (not unit length), from three samples one small step `e` away.
fn grad1(ps: &[Piece], p: Vec3, e: f32) -> Vec3 {
    let d = field(ps, p).0;
    Vec3::new(field(ps, p + Vec3::X * e).0 - d, field(ps, p + Vec3::Y * e).0 - d, field(ps, p + Vec3::Z * e).0 - d)
}

/// Vertex colour: the blended tint, darker in creases (how soon the field closes in along the normal).
fn shade(ps: &[Piece], p: Vec3, n: Vec3) -> [f32; 4] {
    // a tint is written as sRGB (what a colour picker shows); vertex colours are linear
    let t = field(ps, p).1.map(|c| c.max(0.0).powf(2.2));
    let open = (field(ps, p + n * AO_REACH).0 / AO_REACH).clamp(0.0, 1.0);
    let k = 0.45 + 0.55 * open;
    [t[0] * k, t[1] * k, t[2] * k, 1.0]
}

/// A tint as a linear colour (a tint is written as sRGB, what a colour picker shows).
fn linear(t: [f32; 3]) -> [f32; 3] {
    t.map(|c| c.max(0.0).powf(2.2))
}

/// The crease shade at `p` looking along `n`: 1 in the open, down to 0.45 where the solid closes in.
fn crease(ps: &[Piece], p: Vec3, n: Vec3) -> f32 {
    0.45 + 0.55 * (field(ps, p + n * AO_REACH).0 / AO_REACH).clamp(0.0, 1.0)
}

/// How near a chunk a piece must come to matter there (m, before the piece's slack): its blend zone and three
/// cells for the samples round the surface, and at least the reach of the crease shade (it looks AO_REACH far
/// from a point that may stand AO_REACH outside the chunk; with less, two chunks shade their shared border
/// differently).
fn margin(q: &Piece, kmax: f32, h: f32) -> f32 {
    (1.5 * q.blend + kmax + 3.0 * h).max(2.0 * AO_REACH)
}

/// What the cells of one chunk share: a lattice edge belongs to four cells and a cell face to two, so where the
/// surface crosses an edge, and where a face's probe lands, is worked out once. Keys: (lattice point, axis).
#[derive(Default)]
struct Shared {
    edge: std::collections::HashMap<(IVec3, u8), (Vec3, Vec3)>,
    face: std::collections::HashMap<(IVec3, u8), Option<(Vec3, Vec3)>>,
}

/// The vertex of a cell that holds an edge, a crease, a corner or a tight curve: (position, normal, whether it
/// stands on an edge, a crease or a corner). `cell` is the cell's low corner on the lattice, `dv` the samples
/// at its eight corners.
fn feature(ps: &[Piece], cell: IVec3, h: f32, dv: &[f32; 8], shared: &mut Shared) -> (Vec3, Vec3, bool) {
    let g0 = cell.as_vec3();
    let (clo, chi) = (g0 * h, (g0 + Vec3::ONE) * h);
    let step = h * 0.08;
    // which way the field rises at x, where it is f (one-sided: three more samples)
    let rise = |x: Vec3, f: f32| Vec3::new(field(ps, x + Vec3::X * step).0 - f, field(ps, x + Vec3::Y * step).0 - f, field(ps, x + Vec3::Z * step).0 - f) / step;
    // where the surface crosses the cell's edges, and which way it faces there
    let mut cross = [(Vec3::ZERO, Vec3::ZERO); 18];
    let (mut sum, mut n) = (Vec3::ZERO, 0usize);
    for (ei, e) in EDGES.iter().enumerate() {
        let (a, b) = (dv[e[0]], dv[e[1]]);
        if (a < 0.0) == (b < 0.0) {
            continue;
        }
        let key = (cell + IVec3::from_array(CORNERS[e[0]]), (ei / 4) as u8);
        if let Some(&c) = shared.edge.get(&key) {
            cross[n] = c;
            sum += c.0;
            n += 1;
            continue;
        }
        let (pa, pb) = ((g0 + IVec3::from_array(CORNERS[e[0]]).as_vec3()) * h, (g0 + IVec3::from_array(CORNERS[e[1]]).as_vec3()) * h);
        // the straight guess between the two ends is off where a crease bends the field between them: the
        // point then lies on neither face and may take the wrong face's normal (a tooth), so it is refined
        // by false position
        let (mut t0, mut f0, mut t1, mut f1) = (0.0f32, a, 1.0f32, b);
        let mut t = a / (a - b);
        let mut x = pa + (pb - pa) * t;
        let mut f = field(ps, x).0;
        for _ in 0..2 {
            if f.abs() < h * 2e-3 {
                break;
            }
            if (f < 0.0) == (f0 < 0.0) {
                (t0, f0) = (t, f);
            } else {
                (t1, f1) = (t, f);
            }
            t = t0 + (t1 - t0) * (f0 / (f0 - f1));
            x = pa + (pb - pa) * t;
            f = field(ps, x).0;
        }
        let g = rise(x, f);
        let gl = g.length_squared();
        if gl > 1e-6 {
            x -= g * (f / gl);
        }
        cross[n] = (x, g.normalize_or_zero());
        shared.edge.insert(key, cross[n]);
        sum += x;
        n += 1;
    }
    let mass = sum / n.max(1) as f32;
    // the surface can also cut a cell without crossing any of its edges (a sliver of a second face beside a
    // crease; missing it leaves teeth along the crease): drop a probe from each face centre onto the surface
    // and keep the ones that land inside the cell
    for (fi, fc) in FACE_MID.iter().enumerate() {
        // FACE_MID runs z low, z high, y low, y high, x low, x high
        let axis = 2 - fi / 2;
        let mut owner = cell;
        owner[axis] += (fi % 2) as i32;
        let hit = *shared.face.entry((owner, axis as u8)).or_insert_with(|| {
            let q = (g0 + Vec3::from_array(*fc)) * h;
            let f = field(ps, q).0;
            let g = rise(q, f);
            let gl = g.length_squared();
            (gl > 1e-6).then(|| (q - g * (f / gl), g.normalize_or_zero()))
        });
        if let Some((x, nx)) = hit {
            if x.cmpge(clo).all() && x.cmple(chi).all() {
                cross[n] = (x, nx);
                n += 1;
            }
        }
    }
    // the point that lies best on every crossing's tangent plane: on an edge the edge, at a corner the corner,
    // so sharp features stay sharp (a small pull to the crossings' mean keeps it steady where the planes agree)
    let (mut ata, mut atb) = (Mat3::from_diagonal(Vec3::splat(QEF_PULL)), Vec3::ZERO);
    for &(x, nx) in &cross[..n] {
        ata += Mat3::from_cols(nx * nx.x, nx * nx.y, nx * nx.z);
        atb += nx * nx.dot(x - mass);
    }
    // (kept within half a cell of its own cell: a vertex held strictly inside leaves teeth along an edge that
    // runs just outside)
    let (wlo, whi) = (clo - Vec3::splat(h * 0.5), chi + Vec3::splat(h * 0.5));
    // crossings that face different ways: an edge, a crease or a corner. The fitted point is the feature itself
    // and stays put (a Newton step there wobbles from cell to cell and leaves teeth)
    let mean = cross[..n].iter().fold(Vec3::ZERO, |a, c| a + c.1).normalize_or_zero();
    let sharp = cross[..n].iter().any(|c| c.1.dot(mean) < FEATURE_COS);
    let mut p = (mass + ata.inverse() * atb).clamp(wlo, whi);
    let mut nn = mean;
    if !sharp {
        // no edge in the cell after all (a tight curve, or a crease close by): onto the true surface. The normal is
        // read over a short reach: a long one looks across a crease close by and tilts toward it (shading teeth)
        let g = grad(ps, p, step);
        let gl = g.length_squared();
        nn = g.normalize_or_zero();
        if gl > 1e-6 {
            let q = (p - g * (field(ps, p).0 / gl)).clamp(wlo, whi);
            let far = q.distance_squared(p) > (h * 0.02) * (h * 0.02);
            p = q;
            if far {
                nn = grad(ps, p, step).normalize_or_zero();
            }
        }
    }
    (p, if nn == Vec3::ZERO { Vec3::Y } else { nn }, sharp)
}

/// One mesh: positions, normals, vertex colours, triangle indices.
#[derive(Default, Clone)]
pub struct Skin {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

/// Box that holds every add piece with its blend.
fn bounds(ps: &[Piece]) -> Option<(Vec3, Vec3)> {
    let mut it = ps.iter().filter(|q| !q.cut).map(|q| {
        let r = q.half() + Vec3::splat(q.blend + 0.01);
        (q.mid() - r, q.mid() + r)
    });
    let first = it.next()?;
    Some(it.fold(first, |a, b| (a.0.min(b.0), a.1.max(b.1))))
}

/// The skin of chunk `key` (cells key*N .. key*N+N of the global lattice, cell size `h` metres).
pub fn skin_chunk(all: &[Piece], key: IVec3, h: f32) -> Option<Skin> {
    let kmax = all.iter().map(|q| q.blend).fold(0.0f32, f32::max);
    let base = key * N;
    let at = |i: IVec3| (base + i).as_vec3() * h;
    let (lo, hi) = (at(IVec3::splat(-1)), at(IVec3::splat(N)));
    let ps: Vec<Piece> = all.iter().filter_map(|q| q.clipped(lo, hi, margin(q, kmax, h))).collect();
    if !ps.iter().any(|q| !q.cut) {
        return None;
    }
    // a box whose centre is farther from the surface than its half diagonal holds no surface: Some(the centre's
    // distance, which has the right sign for the whole box)
    let far = |b0: IVec3, b1: IVec3| {
        let (p0, p1) = (at(b0), at(b1));
        let dc = field(&ps, (p0 + p1) * 0.5).0;
        (dc.abs() > (p1 - p0).length() * 0.5 + 1e-4).then_some(dc)
    };
    // most chunks a level's bounds reach are empty: one sample tells
    if far(IVec3::splat(-1), IVec3::splat(N)).is_some() {
        return None;
    }
    let si = |i: IVec3| ((i.x + 1) + S * ((i.y + 1) + S * (i.z + 1))) as usize;
    let mut d = vec![0.0f32; (S * S * S) as usize];
    // pass 1: a box far from the surface takes its centre's distance: first boxes of three blocks a side, then
    // the blocks of the boxes the surface may cross
    let fill = |d: &mut Vec<f32>, b0: IVec3, b1: IVec3, v: f32| {
        for z in b0.z..=b1.z {
            for y in b0.y..=b1.y {
                for x in b0.x..=b1.x {
                    d[si(IVec3::new(x, y, z))] = v;
                }
            }
        }
    };
    const G: i32 = 3;
    let ng = (N + B) / B / G;
    let mut active: Vec<(IVec3, IVec3)> = Vec::new();
    for gz in 0..ng {
        for gy in 0..ng {
            for gx in 0..ng {
                let g = IVec3::new(gx, gy, gz) * G;
                let g0 = g * B - IVec3::ONE;
                let g1 = (g0 + IVec3::splat(B * G)).min(IVec3::splat(N));
                if let Some(dc) = far(g0, g1) {
                    fill(&mut d, g0, g1, dc);
                    continue;
                }
                for bz in 0..G {
                    for by in 0..G {
                        for bx in 0..G {
                            let b0 = (g + IVec3::new(bx, by, bz)) * B - IVec3::ONE;
                            let b1 = (b0 + IVec3::splat(B)).min(IVec3::splat(N));
                            match far(b0, b1) {
                                Some(dc) => fill(&mut d, b0, b1, dc),
                                None => active.push((b0, b1)),
                            }
                        }
                    }
                }
            }
        }
    }
    if active.is_empty() {
        return None;
    }
    // pass 2: the blocks the surface may cross are sampled exactly
    let mut exact = vec![false; d.len()];
    for &(b0, b1) in &active {
        for z in b0.z..=b1.z {
            for y in b0.y..=b1.y {
                for x in b0.x..=b1.x {
                    let v = IVec3::new(x, y, z);
                    let i = si(v);
                    if !exact[i] {
                        d[i] = field(&ps, at(v)).0;
                        exact[i] = true;
                    }
                }
            }
        }
    }
    // one vertex per cell the surface crosses
    let cn = N + 1;
    let ci = |c: IVec3| ((c.x + 1) + cn * ((c.y + 1) + cn * (c.z + 1))) as usize;
    let mut vid = vec![u32::MAX; (cn * cn * cn) as usize];
    let mut m = Skin::default();
    // each vertex's tint before the crease shade (linear), and whether it stands on an edge, a crease or a corner
    let mut tint: Vec<[f32; 3]> = Vec::new();
    let mut edgy: Vec<bool> = Vec::new();
    let mut shared = Shared::default();
    for &(b0, b1) in &active {
        for z in b0.z..b1.z {
            for y in b0.y..b1.y {
                for x in b0.x..b1.x {
                    let c = IVec3::new(x, y, z);
                    let mut dv = [0.0f32; 8];
                    let mut mask = 0u32;
                    for (k, o) in CORNERS.iter().enumerate() {
                        dv[k] = d[si(c + IVec3::from_array(*o))];
                        if dv[k] < 0.0 {
                            mask |= 1 << k;
                        }
                    }
                    if mask == 0 || mask == 255 {
                        continue;
                    }
                    let g0 = (base + c).as_vec3();
                    let (clo, chi) = (g0 * h, (g0 + Vec3::ONE) * h);
                    let (wlo, whi) = (clo - Vec3::splat(h * 0.5), chi + Vec3::splat(h * 0.5));
                    let corner = |k: usize| (g0 + IVec3::from_array(CORNERS[k]).as_vec3()) * h;
                    // where the samples say the surface crosses the cell's edges: their mean
                    let (mut sum, mut n) = (Vec3::ZERO, 0usize);
                    for e in EDGES.iter() {
                        let (a, b) = (dv[e[0]], dv[e[1]]);
                        if (a < 0.0) != (b < 0.0) {
                            sum += corner(e[0]) + (corner(e[1]) - corner(e[0])) * (a / (a - b));
                            n += 1;
                        }
                    }
                    let mass = sum / n as f32;
                    // the plane that fits the eight samples best, and how far they stand off it
                    let fit = Vec3::new(
                        dv[1] - dv[0] + dv[3] - dv[2] + dv[5] - dv[4] + dv[7] - dv[6],
                        dv[2] - dv[0] + dv[3] - dv[1] + dv[6] - dv[4] + dv[7] - dv[5],
                        dv[4] - dv[0] + dv[5] - dv[1] + dv[6] - dv[2] + dv[7] - dv[3],
                    ) * (0.25 / h);
                    let fl = fit.length_squared();
                    let dm = dv.iter().sum::<f32>() * 0.125;
                    let off = (0..8).map(|k| (dv[k] - dm - fit.dot((IVec3::from_array(CORNERS[k]).as_vec3() - Vec3::splat(0.5)) * h)).abs()).fold(0.0f32, f32::max);
                    let even = fl > 1e-6 && off < EVEN_TOL * h;
                    let mut on_edge = false;
                    let (p, nn, t) = if even && off < FLAT_TOL * h && (field(&ps, (clo + chi) * 0.5).0 - dm).abs() < FLAT_MID * h {
                        // a flat face: the fitted plane is the face
                        let (f1, t1) = field(&ps, mass);
                        ((mass - fit * (f1 / fl)).clamp(wlo, whi), fit / fl.sqrt(), t1)
                    } else if even {
                        // an even face: one step from the crossings' mean onto the surface, the field's normal there
                        let (f1, t1) = field(&ps, mass);
                        let g = grad(&ps, mass, h * 0.25);
                        let gl = g.length_squared();
                        if gl > 1e-6 { ((mass - g * (f1 / gl)).clamp(wlo, whi), g / gl.sqrt(), t1) } else { (mass, fit / fl.sqrt(), t1) }
                    } else {
                        let (p, nn, sharp) = feature(&ps, base + c, h, &dv, &mut shared);
                        on_edge = sharp;
                        (p, nn, field(&ps, p).1)
                    };
                    vid[ci(c)] = m.pos.len() as u32;
                    m.pos.push(p.to_array());
                    m.nrm.push(nn.to_array());
                    let (tl, k) = (linear(t), crease(&ps, p, nn));
                    tint.push(tl);
                    edgy.push(on_edge);
                    m.col.push([tl[0] * k, tl[1] * k, tl[2] * k, 1.0]);
                }
            }
        }
    }
    // one quad per lattice edge the surface crosses (this chunk owns the edges that start in it)
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let s = IVec3::new(x, y, z);
                let d0 = d[si(s)];
                for a in 0..3usize {
                    let (mut ea, mut eu, mut ew) = (IVec3::ZERO, IVec3::ZERO, IVec3::ZERO);
                    ea[a] = 1;
                    eu[(a + 1) % 3] = 1;
                    ew[(a + 2) % 3] = 1;
                    let d1 = d[si(s + ea)];
                    if (d0 < 0.0) == (d1 < 0.0) {
                        continue;
                    }
                    // the four cells round the edge, anticlockwise seen from +a
                    let q = [vid[ci(s - eu - ew)], vid[ci(s - ew)], vid[ci(s)], vid[ci(s - eu)]];
                    if q.iter().any(|&v| v == u32::MAX) {
                        continue;
                    }
                    // solid at the start: the face looks along +a
                    let q = if d0 < 0.0 { q } else { [q[0], q[3], q[2], q[1]] };
                    let pv = [0, 1, 2, 3].map(|i: usize| Vec3::from_array(m.pos[q[i] as usize]));
                    let nv = [0, 1, 2, 3].map(|i: usize| Vec3::from_array(m.nrm[q[i] as usize]));
                    let face = |a: usize, b: usize, c: usize| (pv[b] - pv[a]).cross(pv[c] - pv[a]).normalize_or_zero();
                    // split along the diagonal that keeps each triangle on one face of the solid: across an edge or a
                    // crease that is the split whose two triangles turn most from one another (the other split cuts the
                    // corner off and shades as teeth); on a smooth surface the two are alike and the shorter wins
                    let turn = |a: Vec3, b: Vec3| if a == Vec3::ZERO || b == Vec3::ZERO { 1.0 } else { a.dot(b) };
                    let (fit02, fit13) = (turn(face(0, 1, 2), face(0, 2, 3)), turn(face(1, 2, 3), face(1, 3, 0)));
                    let split02 = if (fit02 - fit13).abs() > 0.02 { fit02 < fit13 } else { pv[0].distance_squared(pv[2]) <= pv[1].distance_squared(pv[3]) };
                    let tris: [[usize; 3]; 2] = if split02 { [[0, 1, 2], [0, 2, 3]] } else { [[1, 2, 3], [1, 3, 0]] };
                    for t in tris {
                        let f = face(t[0], t[1], t[2]);
                        for i in t {
                            let open = |j: usize| !edgy[q[j] as usize] && nv[j].dot(f) >= SHARP_COS;
                            if f == Vec3::ZERO || open(i) {
                                m.idx.push(q[i]);
                                continue;
                            }
                            // this corner stands on an edge or a crease (or its normal leaves the triangle's by more
                            // than 30 degrees). It takes the normal of the face this triangle lies in: what the
                            // triangle's other corners say where they stand in the open face, else the triangle's
                            // own. Its mean normal is never lent out: triangles that fan from the crease would shade
                            // from it to their open corners, a row of teeth along every seam. The crease shade is
                            // seen along the same normal (along the mean it looks into the open, and the crease
                            // would be lighter than the vertices beside it)
                            let lent = t.iter().filter(|&&j| j != i && open(j)).fold(Vec3::ZERO, |a, &j| a + nv[j]).normalize_or_zero();
                            let nc = if lent == Vec3::ZERO { f } else { lent };
                            let (tq, k) = (tint[q[i] as usize], crease(&ps, pv[i], nc));
                            m.idx.push(m.pos.len() as u32);
                            m.pos.push(pv[i].to_array());
                            m.nrm.push(nc.to_array());
                            m.col.push([tq[0] * k, tq[1] * k, tq[2] * k, 1.0]);
                        }
                    }
                }
            }
        }
    }
    if m.idx.is_empty() { None } else { Some(m) }
}

/// The whole skin, one mesh per chunk the surface crosses.
pub fn skin(ps: &[Piece], h: f32) -> Vec<(IVec3, Skin)> {
    let laid = prepare(ps);
    let ps = &laid[..];
    let Some((lo, hi)) = bounds(ps) else { return Vec::new() };
    let w = N as f32 * h;
    let (k0, k1) = ((lo / w).floor().as_ivec3(), (hi / w).floor().as_ivec3());
    let mut out = Vec::new();
    for z in k0.z..=k1.z {
        for y in k0.y..=k1.y {
            for x in k0.x..=k1.x {
                let key = IVec3::new(x, y, z);
                if let Some(s) = skin_chunk(ps, key, h) {
                    out.push((key, s));
                }
            }
        }
    }
    out
}

/// The same pieces the OLD way, for BEFORE shots: cells of `v` metres, solid where the cell centre is inside,
/// one flat quad per open face.
pub fn voxel_skin(ps: &[Piece], v: f32) -> Skin {
    let mut m = Skin::default();
    let laid = prepare(ps);
    let ps = &laid[..];
    let Some((lo, hi)) = bounds(ps) else { return m };
    let c0 = (lo / v).floor().as_ivec3() - IVec3::ONE;
    let n = (hi / v).ceil().as_ivec3() + IVec3::ONE - c0;
    if n.x as i64 * n.y as i64 * n.z as i64 > 8_000_000 {
        return m;
    }
    let at = |c: IVec3| (c0 + c).as_vec3() * v;
    let id = |c: IVec3| (c.x + n.x * (c.y + n.y * c.z)) as usize;
    let mut solid = vec![false; (n.x * n.y * n.z) as usize];
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                let c = IVec3::new(x, y, z);
                solid[id(c)] = field(ps, at(c) + Vec3::splat(v * 0.5)).0 < 0.0;
            }
        }
    }
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                let c = IVec3::new(x, y, z);
                if !solid[id(c)] {
                    continue;
                }
                for a in 0..3usize {
                    for s in [1i32, -1] {
                        let mut nbr = c;
                        nbr[a] += s;
                        let inside = nbr.cmpge(IVec3::ZERO).all() && nbr.cmplt(n).all();
                        if inside && solid[id(nbr)] {
                            continue;
                        }
                        let (u, w) = ((a + 1) % 3, (a + 2) % 3);
                        let mut nrm = Vec3::ZERO;
                        nrm[a] = s as f32;
                        let col = shade(ps, at(c) + Vec3::splat(v * 0.5) + nrm * (v * 0.5), nrm);
                        let st = m.pos.len() as u32;
                        for (cu, cw) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                            let mut k = c;
                            if s > 0 {
                                k[a] += 1;
                            }
                            k[u] += cu;
                            k[w] += cw;
                            m.pos.push(at(k).to_array());
                            m.nrm.push(nrm.to_array());
                            m.col.push(col);
                        }
                        if s > 0 {
                            m.idx.extend_from_slice(&[st, st + 1, st + 2, st, st + 2, st + 3]);
                        } else {
                            m.idx.extend_from_slice(&[st, st + 2, st + 1, st, st + 3, st + 2]);
                        }
                    }
                }
            }
        }
    }
    m
}

/// The level as a document: the piece list and its exact undo history.
#[derive(Default)]
pub struct Doc {
    pub pieces: Vec<Piece>,
    undo: Vec<Vec<Piece>>,
    redo: Vec<Vec<Piece>>,
    /// the last change was a step of a drag
    live: bool,
}

impl Doc {
    /// One step of a drag: the first step is an undo step, the steps that follow it are not, so a whole drag
    /// is undone at once.
    pub fn drag(&mut self, f: impl FnOnce(&mut Vec<Piece>)) {
        if !self.live {
            self.edit(|_| {});
            self.live = true;
        }
        f(&mut self.pieces);
    }

    pub fn edit(&mut self, f: impl FnOnce(&mut Vec<Piece>)) {
        self.live = false;
        self.undo.push(self.pieces.clone());
        if self.undo.len() > 256 {
            self.undo.remove(0);
        }
        self.redo.clear();
        f(&mut self.pieces);
    }

    pub fn undo(&mut self) -> bool {
        let Some(p) = self.undo.pop() else { return false };
        self.live = false;
        self.redo.push(std::mem::replace(&mut self.pieces, p));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(p) = self.redo.pop() else { return false };
        self.live = false;
        self.undo.push(std::mem::replace(&mut self.pieces, p));
        true
    }
}

/// The chunks whose skin a change from `old` to `new` can alter (both laid out by `prepare`), out of `keys`;
/// None when every chunk can (the widest blend changed). A piece only reaches the chunks `clipped` keeps it for,
/// so a chunk that no changed piece, and no changed run of a bent path, reaches keeps its skin bit for bit.
pub fn touched(old: &[Piece], new: &[Piece], h: f32, keys: impl Iterator<Item = IVec3>) -> Option<Vec<IVec3>> {
    let kmax = |ps: &[Piece]| ps.iter().map(|q| q.blend).fold(0.0f32, f32::max);
    let k = kmax(new);
    if kmax(old) != k {
        return None;
    }
    let reach = |q: &Piece| margin(q, k, h) * q.slack();
    // pieces that changed as a whole
    let mut whole: Vec<&Piece> = Vec::new();
    // (middle, reach seen from above, lowest and highest point reached)
    let mut runs: Vec<(Vec3, f32, f32, f32)> = Vec::new();
    for i in 0..old.len().max(new.len()) {
        match (old.get(i), new.get(i)) {
            (Some(a), Some(b)) if a == b => {}
            (Some(a), Some(b)) if a.same_but_runs(b) => {
                // a path bent: only the runs that differ
                let (da, db) = (a.path.as_ref().unwrap(), b.path.as_ref().unwrap());
                for (q, d, other) in [(a, da, db), (b, db, da)] {
                    // a run matters where `clipped` keeps it: seen from above, within the wall's half width, its
                    // foundation and the margin; in height, from under its foundation to its top (plus the margin)
                    let m = reach(q);
                    for s in d.segs.iter().filter(|s| !other.segs.contains(s)) {
                        let flat = Vec2::new(s.b.x - s.a.x, s.b.z - s.a.z).length() * 0.5 + q.size.x * 0.5 + FOOT_OUT + m;
                        runs.push(((s.a + s.b) * 0.5, flat, s.a.y.min(s.b.y) - s.fa.max(s.fb) - m, s.a.y.max(s.b.y) + q.size.y + m));
                    }
                }
            }
            (a, b) => {
                whole.extend([a, b].into_iter().flatten());
            }
        }
    }
    let w = N as f32 * h;
    Some(
        keys.filter(|key| {
            let (lo, hi) = (key.as_vec3() * w - Vec3::splat(h), (key.as_vec3() + Vec3::ONE) * w);
            whole.iter().any(|q| q.near(lo, hi, margin(q, k, h)))
                || runs.iter().any(|(c, r, y0, y1)| *y1 >= lo.y && *y0 <= hi.y && Vec2::new(c.x - c.x.clamp(lo.x, hi.x), c.z - c.z.clamp(lo.z, hi.z)).length() <= *r)
        })
        .collect(),
    )
}

#[derive(Resource)]
pub struct Mason {
    pub doc: Doc,
    /// skin cell size (m)
    pub h: f32,
    /// draw the pieces the old way (0.5 m voxels) instead of the fused skin
    pub voxel: bool,
    /// bodies collide with the pieces (off: they pass through, as before step 5)
    pub solid: bool,
    /// the drawn skin: chunk -> (entity, vertices, triangles)
    chunks: std::collections::HashMap<(u8, IVec3), (Entity, usize, usize)>,
    /// megalithic: > 0 = the skin adapts to the viewer (a chunk is split while the focus is nearer than this many
    /// chunk widths; 4 is a good value); 0 = one cell size everywhere
    pub lod: f32,
    /// megalithic: where the viewer is (the fine cells gather round it); it follows the hero unless `pin`
    pub focus: Vec3,
    pub pin: bool,
    /// the chunks the last skin asked for, with or without surface: (level, key)
    leaves: std::collections::HashSet<(u8, IVec3)>,
    last_lod: f32,
    /// the view-follow skin being made on another thread, the edit count it started from, how long the last one
    /// took from start to swap (ms) and how many were swapped in
    job: Option<Job>,
    rev: u64,
    follow_ms: f32,
    follows: u32,
    /// what that skin was made from: the laid-out pieces, and (cell size, mode)
    last: Vec<Piece>,
    last_cfg: (f32, bool),
    mat: Option<Handle<StandardMaterial>>,
    /// chunks the last change looked at, how many of them hold surface, and how long the whole change took (ms)
    checked: usize,
    reskinned: usize,
    ms: f32,
}

impl Default for Mason {
    fn default() -> Self {
        Mason { doc: Doc::default(), h: 0.125, voxel: false, solid: true, chunks: Default::default(), last: Vec::new(), last_cfg: (0.0, false), mat: None, checked: 0, reskinned: 0, ms: 0.0, lod: 0.0, focus: Vec3::ZERO, pin: false, leaves: Default::default(), last_lod: 0.0, job: None, rev: 0, follow_ms: 0.0, follows: 0 }
    }
}

impl Mason {
    /// The laid-out pieces a body within `r` metres of `p` can touch (none while `solid` is off): what
    /// `capsule_hits`, `ground` and `top` take.
    pub fn near(&self, p: Vec3, r: f32) -> Vec<Piece> {
        if !self.solid {
            return Vec::new();
        }
        self.last.iter().filter_map(|q| q.clipped(p - Vec3::splat(r), p + Vec3::splat(r), 0.5)).collect()
    }
}

fn to_mesh(s: Skin) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, s.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, s.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, s.col)
        .with_inserted_indices(Indices::U32(s.idx))
}

/// Skins what changed since the last call and swaps those chunks' meshes: only the chunks the change touches
/// (`touched`), every chunk when the cell size, the mode or the widest blend changed. Chunks are skinned side
/// by side on all cores.
pub fn rebuild(world: &mut World) {
    let t0 = std::time::Instant::now();
    let (pieces, h, voxel, old, old_cfg, lod, focus, last_lod) = {
        let m = world.resource::<Mason>();
        (prepare(&m.doc.pieces), m.h, m.voxel, m.last.clone(), m.last_cfg, m.lod, m.focus, m.last_lod)
    };
    let mat = match world.resource::<Mason>().mat.clone() {
        Some(m) => m,
        None => {
            let m = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.92, ..default() });
            world.resource_mut::<Mason>().mat = Some(m.clone());
            m
        }
    };
    type Key = (u8, IVec3);
    // the chunks this skin wants: every chunk the level's bounds reach, or (megalithic) the leaves round the focus
    let mut want: std::collections::HashSet<Key> = Default::default();
    if !voxel && lod > 0.0 {
        want = mega::leaves(&pieces, h, lod, focus);
    } else if !voxel {
        if let Some((lo, hi)) = bounds(&pieces) {
            let w = N as f32 * h;
            let (k0, k1) = ((lo / w).floor().as_ivec3(), (hi / w).floor().as_ivec3());
            for z in k0.z..=k1.z {
                for y in k0.y..=k1.y {
                    for x in k0.x..=k1.x {
                        want.insert((0, IVec3::new(x, y, z)));
                    }
                }
            }
        }
    }
    let (have, before) = {
        let mut m = world.resource_mut::<Mason>();
        (m.chunks.keys().copied().collect::<Vec<Key>>(), std::mem::take(&mut m.leaves))
    };
    let all = old_cfg != (h, voxel) || last_lod != lod;
    let top = want.iter().map(|k| k.0).max().unwrap_or(0);
    // to skin: the chunks that are new, and of the kept ones those the change touches
    let mut dirty: Vec<Key> = want.iter().filter(|k| !before.contains(*k)).copied().collect();
    for l in 0..=top {
        let kept: Vec<IVec3> = want.iter().filter(|k| k.0 == l && before.contains(*k)).map(|k| k.1).collect();
        let hit = if all { None } else { touched(&old, &pieces, h * (1u32 << l) as f32, kept.iter().copied()) };
        dirty.extend(hit.unwrap_or(kept).into_iter().map(|k| (l, k)));
    }
    // megalithic: a level whose cells are too coarse to show a piece's joints skins it smooth
    let per: Vec<Option<Vec<Piece>>> = (0..=top)
        .map(|l| {
            let c = h * (1u32 << l) as f32;
            let coarse = |q: &Piece| q.joint > 0.0 && mega::joint_width(q.joint) < 0.75 * c;
            pieces.iter().any(|q| coarse(q)).then(|| pieces.iter().map(|q| if coarse(q) { Piece { joint: 0.0, ..q.clone() } } else { q.clone() }).collect())
        })
        .collect();
    let skins: Vec<(Key, Option<Skin>)> = if voxel {
        let s = voxel_skin(&pieces, crate::voxel::VOXEL);
        vec![((0, IVec3::splat(i32::MAX)), if s.idx.is_empty() { None } else { Some(s) })]
    } else {
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
        let (ps, per, todo, next) = (&pieces, &per, &dirty, std::sync::atomic::AtomicUsize::new(0));
        let next = &next;
        std::thread::scope(|sc| {
            // each core takes the next chunk not yet taken, so none idles while another still has a queue
            let jobs: Vec<_> = (0..threads.min(todo.len().max(1)))
                .map(|_| {
                    sc.spawn(move || {
                        let mut out = Vec::new();
                        while let Some(k) = todo.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                            let of: &[Piece] = per[k.0 as usize].as_deref().unwrap_or(ps.as_slice());
                            out.push((*k, skin_chunk(of, k.1, h * (1u32 << k.0) as f32)));
                        }
                        out
                    })
                })
                .collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
        })
    };
    // chunks no longer wanted (the focus moved on, a piece went away, the mode changed)
    for k in have.iter().filter(|k| !want.contains(*k)) {
        if let Some((e, _, _)) = world.resource_mut::<Mason>().chunks.remove(k) {
            let _ = world.despawn(e);
        }
    }
    let (n, mut holds) = (dirty.len(), 0usize);
    for (key, sk) in skins {
        if let Some((e, _, _)) = world.resource_mut::<Mason>().chunks.remove(&key) {
            let _ = world.despawn(e);
        }
        if let Some(s) = sk {
            holds += 1;
            let (v, t) = (s.pos.len(), s.idx.len() / 3);
            let hnd = world.resource_mut::<Assets<Mesh>>().add(to_mesh(s));
            let e = world.spawn((Mesh3d(hnd), MeshMaterial3d(mat.clone()), Transform::IDENTITY, Name::new("mason skin"))).id();
            world.resource_mut::<Mason>().chunks.insert(key, (e, v, t));
        }
    }
    let mut m = world.resource_mut::<Mason>();
    // a view-follow skin under way was made from the old pieces: its answer is dropped
    m.rev += 1;
    m.job = None;
    m.last = pieces;
    m.last_cfg = (h, voxel);
    m.last_lod = lod;
    m.leaves = want;
    m.checked = n;
    m.reskinned = holds;
    m.ms = t0.elapsed().as_secs_f32() * 1000.0;
}

/// A megalithic re-skin under way on another thread (the view moved): the frame never waits for it.
struct Job {
    rev: u64,
    t0: std::time::Instant,
    #[allow(clippy::type_complexity)]
    rx: std::sync::Mutex<std::sync::mpsc::Receiver<(std::collections::HashSet<(u8, IVec3)>, Vec<((u8, IVec3), Option<Skin>)>)>>,
}

/// Skins the chunks `todo` (level, key) side by side on `threads` cores; a level too coarse to show a piece's
/// joints skins it smooth.
fn skin_keys(pieces: &[Piece], h: f32, todo: &[(u8, IVec3)], threads: usize) -> Vec<((u8, IVec3), Option<Skin>)> {
    let top = todo.iter().map(|k| k.0).max().unwrap_or(0);
    let per: Vec<Option<Vec<Piece>>> = (0..=top)
        .map(|l| {
            let c = h * (1u32 << l) as f32;
            let coarse = |q: &Piece| q.joint > 0.0 && mega::joint_width(q.joint) < 0.75 * c;
            pieces.iter().any(|q| coarse(q)).then(|| pieces.iter().map(|q| if coarse(q) { Piece { joint: 0.0, ..q.clone() } } else { q.clone() }).collect())
        })
        .collect();
    let (per, next) = (&per, std::sync::atomic::AtomicUsize::new(0));
    let next = &next;
    std::thread::scope(|sc| {
        let jobs: Vec<_> = (0..threads.clamp(1, todo.len().max(1)))
            .map(|_| {
                sc.spawn(move || {
                    let mut out = Vec::new();
                    while let Some(k) = todo.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                        let of: &[Piece] = per[k.0 as usize].as_deref().unwrap_or(pieces);
                        out.push((*k, skin_chunk(of, k.1, h * (1u32 << k.0) as f32)));
                    }
                    out
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    })
}

/// Megalithic levels (lod > 0): the fine cells of the skin follow the hero. RPC mason.focus {pos} pins them to a
/// point instead (a camera), mason.focus {} lets them follow again. The new leaves are skinned on another thread
/// and swapped in when they are ready (it took 61-369 ms of a frame before), so walking a giant level never
/// hitches; an edit meanwhile (`rebuild`) wins and the stale answer is dropped.
pub fn follow(world: &mut World) {
    let Some(m) = world.get_resource::<Mason>() else { return };
    if m.lod <= 0.0 || m.voxel || m.doc.pieces.is_empty() {
        return;
    }
    if m.job.is_some() {
        let got = { m.job.as_ref().and_then(|j| j.rx.lock().ok().map(|rx| rx.try_recv())) };
        match got {
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) => return,
            Some(Ok((want, skins))) => {
                let job = world.resource_mut::<Mason>().job.take();
                if job.as_ref().is_some_and(|j| j.rev == world.resource::<Mason>().rev) {
                    let Some(mat) = world.resource::<Mason>().mat.clone() else { return };
                    let have: Vec<(u8, IVec3)> = world.resource::<Mason>().chunks.keys().copied().collect();
                    let n = skins.len();
                    for (key, sk) in skins {
                        if let Some((e, _, _)) = world.resource_mut::<Mason>().chunks.remove(&key) {
                            let _ = world.despawn(e);
                        }
                        if let Some(s) = sk {
                            let (v, t) = (s.pos.len(), s.idx.len() / 3);
                            let hnd = world.resource_mut::<Assets<Mesh>>().add(to_mesh(s));
                            let e = world.spawn((Mesh3d(hnd), MeshMaterial3d(mat.clone()), Transform::IDENTITY, Name::new("mason skin"))).id();
                            world.resource_mut::<Mason>().chunks.insert(key, (e, v, t));
                        }
                    }
                    for k in have.iter().filter(|k| !want.contains(*k)) {
                        if let Some((e, _, _)) = world.resource_mut::<Mason>().chunks.remove(k) {
                            let _ = world.despawn(e);
                        }
                    }
                    let mut m = world.resource_mut::<Mason>();
                    m.leaves = want;
                    m.checked = n;
                    m.follow_ms = job.map(|j| j.t0.elapsed().as_secs_f32() * 1000.0).unwrap_or(0.0);
                    m.follows += 1;
                }
            }
            _ => world.resource_mut::<Mason>().job = None,
        }
        return;
    }
    if m.pin || m.last.is_empty() {
        return;
    }
    let (focus, step) = (m.focus, 2.0 * N as f32 * m.h);
    let mut q = world.query::<(&Transform, &crate::state::Player)>();
    let Ok((t, _)) = q.single(world) else { return };
    let p = t.translation;
    if p.distance(focus) > step {
        let mut m = world.resource_mut::<Mason>();
        m.focus = p;
        let (pieces, h, lod, before, rev) = (m.last.clone(), m.h, m.lod, m.leaves.clone(), m.rev);
        let (tx, rx) = std::sync::mpsc::channel();
        m.job = Some(Job { rev, t0: std::time::Instant::now(), rx: std::sync::Mutex::new(rx) });
        // one core stays with the frame
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).saturating_sub(1).clamp(1, 12);
        std::thread::spawn(move || {
            let want = mega::leaves(&pieces, h, lod, p);
            let todo: Vec<(u8, IVec3)> = want.iter().filter(|k| !before.contains(*k)).copied().collect();
            let skins = skin_keys(&pieces, h, &todo, threads);
            let _ = tx.send((want, skins));
        });
    }
}

fn state(world: &World) -> Value {
    let m = world.resource::<Mason>();
    let (verts, tris) = m.chunks.values().fold((0, 0), |a, c| (a.0 + c.1, a.1 + c.2));
    json!({
        "pieces": m.doc.pieces.len(), "mode": if m.voxel { "voxel" } else { "mason" }, "solid": m.solid, "h": m.h, "chunks": m.chunks.len(),
        "verts": verts, "tris": tris, "skin_ms": m.ms, "checked": m.checked, "reskinned": m.reskinned, "undo": m.doc.undo.len(), "redo": m.doc.redo.len(),
        "lod": m.lod, "focus": m.focus.to_array(), "pinned": m.pin, "leaves": m.leaves.len(), "follow_ms": m.follow_ms, "follows": m.follows, "following": m.job.is_some(),
    })
}

fn set_from(world: &mut World, p: &Value) -> Result<(), String> {
    let list = p.get("pieces").and_then(|v| v.as_array()).ok_or("pieces: [{shape, pos, size, rot, round, blend, cut, tint, a, b}]")?;
    if list.len() > 4096 {
        return Err(format!("{} pieces: 4096 at most for now", list.len()));
    }
    let ps = list.iter().map(Piece::from_json).collect::<Result<Vec<_>, String>>()?;
    let mut m = world.resource_mut::<Mason>();
    if let Some(h) = p.get("h").and_then(|v| v.as_f64()) {
        m.h = (h as f32).clamp(0.05, 1.0);
    }
    m.doc.edit(|v| *v = ps);
    Ok(())
}

/// RPC mason.* (see the module doc). Every call answers with the state after it.
pub fn call(world: &mut World, method: &str, p: &Value) -> Result<Value, String> {
    if !world.contains_resource::<Mason>() {
        world.insert_resource(Mason::default());
    }
    match method {
        "mason.state" => return Ok(state(world)),
        // every kind mason.make knows, and the brush's pick
        "mason.kinds" => return Ok(json!({"level_kit": kit::KINDS, "megalithic": mega::KINDS, "shells": shell::kinds(), "types": ["standard", "megalithic"]})),
        // dressings (dress.rs): ornament and openings applied to a shell that is already laid
        "mason.dressings" => {
            let n = dress::names();
            return Ok(json!({"count": n.len() * 2, "names": n, "types": ["standard", "megalithic"], "use": dress::USE}));
        }
        "mason.dress" => {
            let host = p.get("on").and_then(|v| v.as_u64()).and_then(|i| world.resource::<Mason>().doc.pieces.get(i as usize).cloned());
            if p.get("on").is_some() && host.is_none() {
                return Err(format!("on: there are {} pieces (0 = the first)", world.resource::<Mason>().doc.pieces.len()));
            }
            let cuts: Vec<Piece> = world.resource::<Mason>().doc.pieces.iter().filter(|q| q.cut).cloned().collect();
            let (ps, giant) = dress::make_with(p, host.as_ref(), &cuts)?;
            let mut m = world.resource_mut::<Mason>();
            let (first, n) = (m.doc.pieces.len(), ps.len());
            if first + n > 4096 {
                return Err(format!("{} pieces: 4096 at most for now", first + n));
            }
            if giant && m.lod <= 0.0 {
                m.lod = 3.0;
            }
            m.doc.edit(|v| v.extend(ps));
            rebuild(world);
            let mut s = state(world);
            s["first"] = json!(first);
            s["added"] = json!(n);
            return Ok(s);
        }
        "mason.pad" => {
            if !world.contains_resource::<Pad>() {
                world.insert_resource(Pad::default());
            }
            world.resource_mut::<Pad>().set(p)?;
            // a headless caller has no frame between the ask and the answer: lay it now
            pad_apply(world);
            return Ok(world.resource::<Pad>().state());
        }
        "mason.brush" => {
            if !world.contains_resource::<Brush>() {
                world.insert_resource(Brush::default());
            }
            let mut b = world.resource_mut::<Brush>();
            b.set(p)?;
            return Ok(b.state());
        }
        "mason.set" => set_from(world, p)?,
        "mason.add" => {
            let q = Piece::from_json(p.get("piece").unwrap_or(p))?;
            world.resource_mut::<Mason>().doc.edit(|v| v.push(q));
        }
        "mason.remove" => {
            let i = p.get("index").and_then(|v| v.as_u64()).ok_or("index: which piece (0 = the first)")? as usize;
            let mut m = world.resource_mut::<Mason>();
            if i >= m.doc.pieces.len() {
                return Err(format!("index {i}: there are {} pieces", m.doc.pieces.len()));
            }
            m.doc.edit(|v| {
                v.remove(i);
            });
        }
        "mason.replace" => {
            let i = p.get("index").and_then(|v| v.as_u64()).ok_or("index: which piece (0 = the first)")? as usize;
            let q = Piece::from_json(p.get("piece").ok_or("piece: {shape, pos, ..}")?)?;
            let mut m = world.resource_mut::<Mason>();
            if i >= m.doc.pieces.len() {
                return Err(format!("index {i}: there are {} pieces", m.doc.pieces.len()));
            }
            // live: true = a step of a drag (a whole drag is one undo step)
            if p.get("live").and_then(|v| v.as_bool()).unwrap_or(false) {
                m.doc.drag(|v| v[i] = q);
            } else {
                m.doc.edit(|v| v[i] = q);
            }
        }
        "mason.clear" => world.resource_mut::<Mason>().doc.edit(|v| v.clear()),
        "mason.undo" | "mason.redo" => {
            let mut m = world.resource_mut::<Mason>();
            let ok = if method == "mason.undo" { m.doc.undo() } else { m.doc.redo() };
            if !ok {
                return Err(format!("nothing to {}", &method[6..]));
            }
        }
        "mason.mode" => {
            let mut m = world.resource_mut::<Mason>();
            if let Some(v) = p.get("voxel").and_then(|v| v.as_bool()) {
                m.voxel = v;
            }
            if let Some(v) = p.get("lod").and_then(|v| v.as_f64()) {
                m.lod = (v as f32).clamp(0.0, 16.0);
            }
            if let Some(v) = p.get("solid").and_then(|v| v.as_bool()) {
                m.solid = v;
            }
            if let Some(h) = p.get("h").and_then(|v| v.as_f64()) {
                m.h = (h as f32).clamp(0.05, 1.0);
            }
        }
        "mason.focus" => {
            // megalithic: where the fine cells gather; no pos = follow the hero again
            let mut m = world.resource_mut::<Mason>();
            match f3(p.get("pos")) {
                Some(a) => {
                    m.focus = Vec3::from_array(a);
                    m.pin = true;
                }
                None => m.pin = false,
            }
            if let Some(v) = p.get("lod").and_then(|v| v.as_f64()) {
                m.lod = (v as f32).clamp(0.0, 16.0);
            }
        }
        // mason.make {kind, ..}: ONE call lays a whole level type (kit.rs: cave, cliff, boulders, trail, road, steps,
        // wall, tower, door, window; mega.rs: the megalithic kinds) as ordinary pieces, one undo step
        "mason.make" | "mason.mega" => {
            if p.get("kind").and_then(|v| v.as_str()).is_none() {
                return Err(format!("{}: {}", kit::KINDS, mega::KINDS));
            }
            let laid = world.resource::<Mason>().last.clone();
            // two types of masonry (user 11-13): every built kind comes standard or megalithic ("type")
            let (p, mega_type) = kit::typed(&shell::with_arc(p))?;
            let p = &p;
            // the shell kinds first (shell.rs), then the level kit, then the megalithic kinds
            let (mut ps, giant) = match shell::make(p) {
                Some(r) => (r?, mega_type == Some(true)),
                None => match kit::make(p, &laid) {
                    Some(r) => (r?, mega_type == Some(true)),
                    None => (mega::make(p).map_err(|e| format!("{e}; {}", shell::kinds()))?, mega_type != Some(false)),
                },
            };
            if mega_type == Some(true) {
                kit::cyclopean(&mut ps, p);
            }
            let mut m = world.resource_mut::<Mason>();
            let (first, n) = (m.doc.pieces.len(), ps.len());
            if first + n > 4096 {
                return Err(format!("{} pieces: 4096 at most for now", first + n));
            }
            // megalithic: 0.125 m cells within 12 m of the viewer (lod 3; 4 cost 3.96 M triangles at the E_8 gate)
            if giant && m.lod <= 0.0 {
                m.lod = 3.0;
            }
            m.doc.edit(|v| v.extend(ps));
            rebuild(world);
            let mut s = state(world);
            s["first"] = json!(first);
            s["added"] = json!(n);
            return Ok(s);
        }
        "mason.array" | "mason.mirror" => {
            let mut m = world.resource_mut::<Mason>();
            let total = m.doc.pieces.len();
            let from = p.get("from").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let count = p.get("count").and_then(|v| v.as_u64()).map(|c| c as usize).unwrap_or(total.saturating_sub(from));
            if count == 0 || from + count > total {
                return Err(format!("from {from}, count {count}: there are {total} pieces"));
            }
            let group = m.doc.pieces[from..from + count].to_vec();
            let more = if method == "mason.array" {
                let copies = p.get("copies").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 512) as usize;
                let step = f3(p.get("step")).map(Vec3::from_array).unwrap_or(Vec3::ZERO);
                let radial = p.get("radial").and_then(|r| Some((Vec3::from_array(f3(r.get("center"))?), r.get("deg")?.as_f64()? as f32)));
                mega::array(&group, copies, step, radial)
            } else {
                let at = p.get("at").and_then(|v| v.as_f64()).ok_or("at: where the mirror plane stands on that axis (m)")? as f32;
                mega::mirror(&group, p.get("axis").and_then(|v| v.as_str()).unwrap_or("x") != "z", at)
            };
            if total + more.len() > 4096 {
                return Err(format!("{} pieces: 4096 at most for now", total + more.len()));
            }
            m.doc.edit(|v| v.extend(more));
        }
        "mason.load" => {
            let path = p.get("path").and_then(|v| v.as_str()).ok_or("path: a mason.json file")?;
            let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
            let v: Value = serde_json::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
            set_from(world, &v)?;
        }
        "mason.save" => {
            let path = p.get("path").and_then(|v| v.as_str()).ok_or("path: where to write mason.json")?;
            let m = world.resource::<Mason>();
            let v = json!({"h": m.h, "pieces": m.doc.pieces.iter().map(Piece::to_json).collect::<Vec<_>>()});
            std::fs::write(path, serde_json::to_string_pretty(&v).unwrap_or_default()).map_err(|e| format!("{path}: {e}"))?;
            return Ok(state(world));
        }
        _ => return Err(format!("unknown method {method}")),
    }
    rebuild(world);
    Ok(state(world))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn rot(y: f32, x: f32, z: f32) -> Quat {
        Quat::from_euler(EulerRot::YXZ, y.to_radians(), x.to_radians(), z.to_radians())
    }

    /// A tower, a wall at 27 degrees and a tilted gate arch, all overlapping.
    fn trio() -> Vec<Piece> {
        vec![
            Piece { shape: Shape::Drum, pos: Vec3::new(0.3, 3.1, 0.2), size: Vec3::new(4.2, 6.0, 4.2), rot: rot(0.0, 3.0, 0.0), ..default() },
            Piece { pos: Vec3::new(4.1, 2.0, -1.3), rot: rot(27.0, 0.0, 0.0), size: Vec3::new(7.0, 4.0, 1.2), tint: [0.5, 0.52, 0.56], ..default() },
            Piece { shape: Shape::Arch, pos: Vec3::new(7.6, 2.3, -2.6), rot: rot(18.0, 0.0, 6.0), size: Vec3::new(4.0, 4.6, 1.6), blend: 0.4, ..default() },
        ]
    }

    /// Welds every chunk's skin by vertex position: (edges, edges not used once each way, triangles,
    /// triangles facing against their normals).
    fn weld(skins: &[(IVec3, Skin)]) -> (usize, usize, usize, usize) {
        let mut ids: HashMap<[i32; 3], u32> = HashMap::new();
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        let (mut tris, mut flipped) = (0, 0);
        for (_, s) in skins {
            let v: Vec<u32> = s
                .pos
                .iter()
                .map(|p| {
                    let n = ids.len() as u32;
                    *ids.entry([(p[0] * 2e4).round() as i32, (p[1] * 2e4).round() as i32, (p[2] * 2e4).round() as i32]).or_insert(n)
                })
                .collect();
            for t in s.idx.chunks(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let (a, b) = (v[a as usize], v[b as usize]);
                    if a != b {
                        *edges.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
                    }
                }
                let p = |i: usize| Vec3::from_array(s.pos[t[i] as usize]);
                let n = |i: usize| Vec3::from_array(s.nrm[t[i] as usize]);
                let face = (p(1) - p(0)).cross(p(2) - p(0));
                if face.length() > 1e-7 {
                    tris += 1;
                    if face.dot(n(0) + n(1) + n(2)) <= 0.0 {
                        flipped += 1;
                    }
                }
            }
        }
        (edges.len(), edges.values().filter(|&&c| c != 0).count(), tris, flipped)
    }

    #[test]
    fn skin_is_one_closed_surface() {
        // three overlapping pieces at odd angles, over several chunks: every edge of the welded skin is
        // used once each way (no hole, no crack between pieces or between chunks) and faces look outward
        let t0 = std::time::Instant::now();
        let skins = skin(&trio(), 0.125);
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        assert!(skins.len() >= 4, "{} chunks", skins.len());
        let (edges, open, tris, flipped) = weld(&skins);
        let verts: usize = skins.iter().map(|(_, s)| s.pos.len()).sum();
        eprintln!("mason trio h 0.125: {} chunks, {verts} verts, {tris} tris, {edges} edges, {open} open, {flipped} flipped, {ms:.0} ms", skins.len());
        assert!(tris > 10_000, "{tris} tris");
        assert_eq!(open, 0, "open edges");
        assert!(flipped * 200 <= tris, "{flipped} of {tris} faces look inward");
        for (_, s) in &skins {
            assert!(s.nrm.iter().all(|n| (Vec3::from_array(*n).length() - 1.0).abs() < 1e-3));
            assert_eq!(s.pos.len(), s.col.len());
        }
    }

    #[test]
    fn turned_wall_is_flat_where_voxels_step() {
        // a wall at 27 degrees, leaning 9: its big faces are flat to 4 mm in the skin; the old method
        // (0.5 m voxels) leaves steps of 0.15 m or more on the same faces
        let wall = Piece { pos: Vec3::new(1.3, 2.7, -0.4), rot: rot(27.0, 0.0, 9.0), size: Vec3::new(8.0, 4.0, 1.2), blend: 0.0, ..default() };
        let off = |pos: &[[f32; 3]]| {
            let (mut worst, mut n) = (0.0f32, 0);
            for p in pos {
                let l = wall.rot.conjugate() * (Vec3::from_array(*p) - wall.pos);
                if l.x.abs() < 3.4 && l.y.abs() < 1.4 {
                    worst = worst.max((l.z.abs() - 0.6).abs());
                    n += 1;
                }
            }
            (worst, n)
        };
        let ps = [wall.clone()];
        let all: Vec<[f32; 3]> = skin(&ps, 0.2).into_iter().flat_map(|(_, s)| s.pos).collect();
        let (smooth, n) = off(&all);
        let (steps, nv) = off(&voxel_skin(&ps, 0.5).pos);
        eprintln!("mason wall: off the true face {smooth:.4} m over {n} verts; voxels {steps:.3} m over {nv} verts");
        assert!(n > 500 && nv > 50);
        assert!(smooth < 0.004, "skin {smooth} m off the face");
        assert!(steps > 0.15, "voxels only {steps} m off the face");
    }

    #[test]
    fn join_has_no_crease() {
        // two blocks crossing at 35 degrees, blend 0.4: along the join the normal turns gently from one
        // vertex to the next (under 45 degrees), so light never breaks on a seam line
        let a = Piece { pos: Vec3::new(0.2, 1.0, 0.1), size: Vec3::new(4.0, 2.0, 1.2), round: 0.3, blend: 0.4, ..default() };
        let b = Piece { pos: Vec3::new(0.6, 2.0, 0.3), rot: rot(35.0, 12.0, 0.0), size: Vec3::new(1.2, 3.0, 3.6), round: 0.3, blend: 0.4, ..default() };
        let (mut worst, mut n) = (0.0f32, 0);
        for (_, s) in skin(&[a.clone(), b.clone()], 0.1) {
            let at_join = |i: u32| {
                let p = Vec3::from_array(s.pos[i as usize]);
                a.dist(p) < 0.12 && b.dist(p) < 0.12
            };
            for t in s.idx.chunks(3) {
                for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    if at_join(i) && at_join(j) {
                        let (ni, nj) = (Vec3::from_array(s.nrm[i as usize]), Vec3::from_array(s.nrm[j as usize]));
                        worst = worst.max(ni.angle_between(nj).to_degrees());
                        n += 1;
                    }
                }
            }
        }
        eprintln!("mason join: {n} edges on the join, the normal turns {worst:.1} deg at most");
        assert!(n > 150, "{n} edges on the join");
        assert!(worst < 45.0, "normal turns {worst} deg across one edge of the join");
    }

    #[test]
    fn arch_and_cut_open_the_solid() {
        let arch = Piece { shape: Shape::Arch, pos: Vec3::new(5.0, 3.0, 2.0), rot: rot(40.0, 0.0, 0.0), size: Vec3::new(6.0, 6.0, 2.0), ..default() };
        let w = |l: Vec3| arch.pos + arch.rot * l;
        assert!(arch.dist(w(Vec3::new(0.0, -2.0, 0.0))) > 0.5, "the gateway is open");
        assert!(arch.dist(w(Vec3::new(0.0, 0.0, 0.0))) > 0.5, "the gateway is open at the spring line");
        assert!(arch.dist(w(Vec3::new(2.4, -1.0, 0.0))) < -0.2, "the jamb is solid");
        assert!(arch.dist(w(Vec3::new(0.0, 2.4, 0.0))) < -0.2, "the crown is solid");
        let wall = Piece { size: Vec3::new(6.0, 4.0, 1.0), ..default() };
        let hole = Piece { shape: Shape::Ball, size: Vec3::splat(1.6), cut: true, blend: 0.1, ..default() };
        assert!(field(&[wall.clone()], Vec3::ZERO).0 < 0.0);
        assert!(field(&[wall.clone(), hole], Vec3::ZERO).0 > 0.3, "a cut piece carves a window");
        assert!(!voxel_skin(&[wall], 0.5).idx.is_empty());
    }

    #[test]
    fn document_undoes_exactly_and_round_trips() {
        let mut d = Doc::default();
        let t = trio();
        d.edit(|v| v.extend(t.clone()));
        d.edit(|v| v[1].pos.x += 3.0);
        d.edit(|v| {
            v.remove(0);
        });
        assert_eq!(d.pieces.len(), 2);
        assert!(d.undo() && d.undo());
        assert_eq!(d.pieces, t);
        assert!(d.redo());
        assert_eq!(d.pieces[1].pos.x, t[1].pos.x + 3.0);
        assert!(d.undo() && d.undo() && !d.undo());
        assert!(d.pieces.is_empty());
        for p in &t {
            let q = Piece::from_json(&p.to_json()).unwrap();
            assert!((q.pos - p.pos).length() < 1e-5 && q.rot.angle_between(p.rot) < 1e-3 && q.shape == p.shape && q.size == p.size);
        }
        assert!(Piece::from_json(&json!({"shape": "pentagram", "pos": [0, 0, 0]})).is_err());
        assert!(Piece::from_json(&json!({"shape": "block"})).is_err());
    }

    fn v(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }

    #[test]
    fn path_wall_follows_its_curve() {
        // an S-shaped wall through four points: one closed surface that sits on the swept curve to 2 cm, with
        // no facet where the curve turns (the normal turns under 35 degrees from vertex to vertex on its faces)
        let wall = Piece { shape: Shape::Path, pts: vec![v(-8.0, 0.0, -2.0), v(-3.0, 0.0, 2.0), v(3.0, 0.0, -2.0), v(8.0, 0.0, 1.5)], size: v(1.4, 4.0, 0.0), blend: 0.0, ..default() };
        let skins = skin(&[wall.clone()], 0.2);
        let (_, open, tris, flipped) = weld(&skins);
        let laid = prepare(&[wall]);
        let d = laid[0].path.as_ref().unwrap();
        let lateral = |p: Vec3| {
            d.segs
                .iter()
                .map(|s| {
                    let (ab, ap) = (Vec2::new(s.b.x - s.a.x, s.b.z - s.a.z), Vec2::new(p.x - s.a.x, p.z - s.a.z));
                    (ap - ab * (ap.dot(ab) / ab.length_squared()).clamp(0.0, 1.0)).length()
                })
                .fold(f32::MAX, f32::min)
        };
        let on_face = |p: Vec3| p.y > 1.0 && p.y < 3.0 && Vec2::new(p.x + 8.0, p.z + 2.0).length() > 1.5 && Vec2::new(p.x - 8.0, p.z - 1.5).length() > 1.5;
        let (mut off, mut turn, mut n) = (0.0f32, 0.0f32, 0);
        for (_, s) in &skins {
            for t in s.idx.chunks(3) {
                for (i, j) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let (pi, pj) = (Vec3::from_array(s.pos[i as usize]), Vec3::from_array(s.pos[j as usize]));
                    if on_face(pi) && on_face(pj) {
                        off = off.max((lateral(pi) - 0.7).abs());
                        turn = turn.max(Vec3::from_array(s.nrm[i as usize]).angle_between(Vec3::from_array(s.nrm[j as usize])).to_degrees());
                        n += 1;
                    }
                }
            }
        }
        eprintln!("mason path: {} runs, {tris} tris, {open} open, {flipped} flipped; faces {off:.4} m off the curve, the normal turns {turn:.1} deg at most over {n} edges", d.segs.len());
        assert!(d.segs.len() > 30, "{} runs", d.segs.len());
        assert_eq!(open, 0, "open edges");
        assert!(flipped * 200 <= tris && tris > 5000, "{flipped} of {tris} faces look inward");
        assert!(n > 2000 && off < 0.02 && turn < 35.0, "{n} edges, {off} m off, {turn} deg");
    }

    #[test]
    fn foundation_grows_down_to_uneven_ground() {
        // a level wall (foot at 3.6 m) over two rocks of different heights (tops near 3.0 and 1.4 m)
        let rock_a = Piece { shape: Shape::Ball, pos: v(-3.0, 1.0, 0.0), size: v(6.0, 4.0, 6.0), blend: 0.6, ..default() };
        let rock_b = Piece { shape: Shape::Ball, pos: v(3.0, 0.2, 0.3), size: v(5.0, 2.4, 5.0), blend: 0.6, ..default() };
        let wall = |found: f32| Piece { shape: Shape::Path, pts: vec![v(-5.0, 3.6, 0.0), v(10.0, 3.6, 0.0)], size: v(1.2, 3.0, 0.0), found, ..default() };
        let bare = prepare(&[rock_a.clone(), rock_b.clone(), wall(0.0)]);
        let grown = prepare(&[rock_a.clone(), rock_b.clone(), wall(8.0)]);
        // without the smart default the wall floats: open air between its foot and each rock
        // with it, the gap is solid all the way down, over the low rock and over the high one
        for y in [1.8, 2.4, 3.0, 3.4] {
            assert!(field(&bare, v(3.0, y, 0.0)).0 > 0.0, "bare wall floats over the low rock at y {y}");
            assert!(field(&grown, v(3.0, y, 0.0)).0 < 0.0, "foundation fills down to the low rock at y {y}");
        }
        assert!(field(&bare, v(-3.0, 3.3, 0.0)).0 > 0.0 && field(&grown, v(-3.0, 3.3, 0.0)).0 < 0.0, "and over the high rock");
        // the wall itself is untouched, and nothing grows where there is no ground within reach
        assert!(field(&grown, v(3.0, 5.0, 0.0)).0 < 0.0 && field(&grown, v(3.0, 7.0, 0.0)).0 > 0.0);
        assert!(field(&grown, v(9.0, 2.0, 0.0)).0 > 0.0, "no foundation hangs in the void past the rocks");
        let depth = |x: f32| {
            let d = grown[2].path.as_ref().unwrap();
            d.segs.iter().min_by(|a, b| (a.a.x - x).abs().total_cmp(&(b.a.x - x).abs())).map(|s| s.fa).unwrap_or(0.0)
        };
        eprintln!("mason foundation: depth over the high rock {:.2} m, between the rocks {:.2} m, over the low rock {:.2} m, past the rocks {:.2} m", depth(-3.0), depth(0.0), depth(3.0), depth(9.0));
        assert!(depth(-3.0) > 0.8 && depth(-3.0) < 1.4 && depth(3.0) > 2.2 && depth(3.0) < 3.0 && depth(9.0) == 0.0);
        // the fused, founded wall is still one closed surface
        let (_, open, tris, flipped) = weld(&skin(&[rock_a, rock_b, wall(8.0)], 0.2));
        assert_eq!(open, 0, "open edges");
        assert!(tris > 5000 && flipped * 100 <= tris, "{flipped} of {tris} faces look inward");
    }

    #[test]
    fn path_reads_and_writes() {
        let p = Piece::from_json(&json!({"shape": "path", "pts": [[0, 0, 0], [4, 1, 0], [8, 1, 3]], "size": [1.5, 5, 0], "found": true})).unwrap();
        assert!(p.shape == Shape::Path && p.pts.len() == 3 && p.found == 8.0 && p.pos == Vec3::ZERO);
        let q = Piece::from_json(&p.to_json()).unwrap();
        assert!(q.pts == p.pts && q.found == p.found && q.size.x == 1.5);
        assert!(Piece::from_json(&json!({"shape": "path", "pts": [[0, 0, 0]]})).is_err());
        let laid = prepare(&[p]);
        assert!(laid[0].path.as_ref().unwrap().segs.len() >= 16);
    }

    #[test]
    fn masonry_joins_crisp_and_rock_joins_soft() {
        // what a piece is made of sets how it joins: masonry meets in a line (3 cm), rock melts (0.5 m)
        let (m, r) = (Piece::default(), Piece::from_json(&json!({"shape": "ball", "pos": [0, 0, 0], "mat": "rock"})).unwrap());
        assert!(m.kind == Kind::Masonry && m.blend <= 0.05 && m.round <= 0.05 && r.kind == Kind::Rock && r.blend >= 0.4);
        assert!(Piece::from_json(&r.to_json()).unwrap().kind == Kind::Rock);
        // two blocks crossing at 35 degrees: beside the join line, how many triangle corners face squarely the
        // way one of the two blocks' own faces does (within 12 degrees)? Nearly all with the masonry join; the
        // soft join of step 1 (blend 0.4, edge radius 0.3) rounds most of them away
        let crisp = |round: f32, blend: f32| {
            let a = Piece { pos: v(0.2, 1.0, 0.1), size: v(4.0, 2.0, 1.2), round, blend, ..default() };
            let b = Piece { pos: v(0.6, 2.0, 0.3), rot: rot(35.0, 12.0, 0.0), size: v(1.2, 3.0, 3.6), round, blend, ..default() };
            let faces: Vec<Vec3> = [a.rot, b.rot].iter().flat_map(|q| [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z].map(|n| *q * n)).collect();
            let ps = [a.clone(), b.clone()];
            let (mut n, mut square, mut off) = (0usize, 0usize, 0.0f32);
            // beside the join: near both blocks at once (a soft join's fillet stands a little off both)
            let zone = 0.1 + blend * 0.3;
            for (_, s) in skin(&ps, 0.1) {
                for &i in &s.idx {
                    let p = Vec3::from_array(s.pos[i as usize]);
                    if a.dist(p) < zone && b.dist(p) < zone {
                        let nn = Vec3::from_array(s.nrm[i as usize]);
                        n += 1;
                        off += field(&ps, p).0.abs();
                        if faces.iter().any(|f| f.dot(nn) > 0.978) {
                            square += 1;
                        }
                    }
                }
            }
            (square as f32 / n.max(1) as f32, n, off / n.max(1) as f32)
        };
        let (tight, nt, off) = crisp(0.05, 0.03);
        let (soft, ns, _) = crisp(0.3, 0.4);
        eprintln!("mason crisp: masonry join {:.0} % of {nt} corners square to a face, {:.1} mm off the solid on average; soft join {:.0} % of {ns}", tight * 100.0, off * 1000.0, soft * 100.0);
        assert!(nt > 300 && ns > 100, "{nt} and {ns} corners beside the join");
        assert!(tight > 0.7 && tight > soft + 0.2, "masonry {tight}, soft {soft}");
        assert!(off < 0.01, "{off} m off the solid");
    }

    #[test]
    fn block_edges_are_straight() {
        // a masonry block turned 27 and tilted 9 degrees, crossing the lattice at an odd angle: no skin vertex
        // stands off the block's face planes (teeth would), and its edges are caught as edges (many vertices
        // lie on two face planes at once)
        let b = Piece { pos: v(1.3, 2.7, -0.4), rot: rot(27.0, 0.0, 9.0), size: v(6.0, 3.0, 1.4), ..default() };
        let e = b.size * 0.5;
        let (mut worst, mut on_edge, mut n) = (0.0f32, 0usize, 0usize);
        for (_, s) in skin(&[b.clone()], 0.125) {
            for p in &s.pos {
                let off = ((b.rot.conjugate() * (Vec3::from_array(*p) - b.pos)).abs() - e).abs();
                let mut o = off.to_array();
                o.sort_by(f32::total_cmp);
                worst = worst.max(o[0]);
                on_edge += (o[1] < 0.005) as usize;
                n += 1;
            }
        }
        eprintln!("mason edges: {n} verts, the worst stands {:.1} mm off its face, {on_edge} lie on an edge", worst * 1000.0);
        assert!(worst < 0.02, "a vertex stands {worst} m off the block's faces");
        assert!(on_edge > 150, "{on_edge} vertices on the edges");
    }

    #[test]
    fn a_bend_reskins_only_the_chunks_it_touches() {
        // a 120 m wall on a long rock: bend it at one point near one end. Few chunks are touched, and every
        // chunk left alone has, bit for bit, the skin a full re-skin would give it
        let wall = |z: f32| Piece { shape: Shape::Path, pts: (0..25).map(|i| v(i as f32 * 5.0, 0.0, if i == 2 { z } else { 0.0 })).collect(), size: v(1.4, 4.0, 0.0), ..default() };
        let rock = Piece { shape: Shape::Ball, pos: v(60.0, -1.0, 0.0), size: v(130.0, 3.0, 12.0), kind: Kind::Rock, blend: 0.5, ..default() };
        let (old, new) = (prepare(&[rock.clone(), wall(0.0)]), prepare(&[rock, wall(3.0)]));
        let h = 0.25;
        let full_old: HashMap<IVec3, Skin> = skin(&old, h).into_iter().collect();
        let full_new: HashMap<IVec3, Skin> = skin(&new, h).into_iter().collect();
        let mut keys: Vec<IVec3> = full_old.keys().chain(full_new.keys()).copied().collect();
        keys.sort_by_key(|k| (k.x, k.y, k.z));
        keys.dedup();
        let dirty = touched(&old, &new, h, keys.iter().copied()).expect("the widest blend is the same");
        let mut kept = 0;
        for k in keys.iter().filter(|k| !dirty.contains(k)) {
            let (a, b) = (full_old.get(k), full_new.get(k));
            assert!(a.map(|s| (&s.pos, &s.nrm, &s.idx)) == b.map(|s| (&s.pos, &s.nrm, &s.idx)), "chunk {k} changed but was not touched");
            kept += 1;
        }
        eprintln!("mason touched: a bend at one point touches {} of {} chunks", dirty.len(), keys.len());
        assert!(dirty.len() * 2 < keys.len() && kept > 0, "{} of {} chunks touched", dirty.len(), keys.len());
    }

    /// The E_2 proof level where it stands in the world: a rock outcrop, a tower, a rampart through five points
    /// that grows its foundation down to the rock, a roof and a gate arch.
    fn outcrop() -> Vec<Piece> {
        let p = |x: f64, y: f64, z: f64| json!([118.0 + x, 3.0 + y, 258.0 + z]);
        [
            json!({"shape": "block", "mat": "rock", "pos": p(2.0, -1.6, 0.0), "size": [44, 4.4, 22], "rot": [8, 0, 0], "round": 1.2, "blend": 0.8}),
            json!({"shape": "ball", "mat": "rock", "pos": p(-3.0, 0.4, 1.0), "size": [9, 5, 7], "rot": [20, 8, 0], "blend": 0.9}),
            json!({"shape": "ball", "mat": "rock", "pos": p(3.5, 0.5, -0.5), "size": [7, 6.5, 6], "rot": [-30, 0, 10], "blend": 0.9}),
            json!({"shape": "ball", "mat": "rock", "pos": p(9.0, 0.3, 1.5), "size": [6, 3.6, 8], "blend": 0.9}),
            json!({"shape": "block", "mat": "rock", "pos": p(-8.0, 0.6, -1.0), "size": [5, 4, 4], "rot": [25, 15, 10], "round": 0.8, "blend": 0.9}),
            json!({"shape": "drum", "pos": p(-12.5, 5.5, -3.0), "size": [5.6, 11, 5.6]}),
            json!({"shape": "path", "pts": [p(-12.0, 3.5, -3.0), p(-5.0, 3.5, 1.5), p(3.0, 3.5, -1.5), p(10.0, 3.5, 2.0), p(15.5, 3.5, -1.0)], "size": [1.5, 3.6, 0], "found": 8}),
            json!({"shape": "cone", "pos": p(-12.5, 12.9, -3.0), "size": [7, 4, 7], "a": 0.1}),
            json!({"shape": "arch", "pos": p(17.8, 4.4, -2.25), "size": [7, 8.0, 2.4], "rot": [28.6, 0, 0], "a": 0.5, "b": 0.45}),
        ]
        .iter()
        .map(|j| Piece::from_json(j).unwrap())
        .collect()
    }

    /// Every chunk the pieces' bounds reach.
    fn reach_keys(ps: &[Piece], h: f32) -> Vec<IVec3> {
        let (lo, hi) = bounds(ps).unwrap();
        let w = N as f32 * h;
        let (k0, k1) = ((lo / w).floor().as_ivec3(), (hi / w).floor().as_ivec3());
        let mut out = Vec::new();
        for z in k0.z..=k1.z {
            for y in k0.y..=k1.y {
                for x in k0.x..=k1.x {
                    out.push(IVec3::new(x, y, z));
                }
            }
        }
        out
    }

    #[test]
    fn a_buttress_reskins_few_chunks_with_few_samples() {
        // one buttress set against the founded rampart of the E_2 level: what must be skinned again, and what
        // that costs in field samples
        let h = 0.125;
        let before = outcrop();
        let mut after = before.clone();
        after.push(Piece::from_json(&json!({"shape": "block", "pos": [124.3, 5.2, 259.6], "size": [1.2, 4.0, 1.6], "rot": [20, 0, 0]})).unwrap());
        let (old, new) = (prepare(&before), prepare(&after));
        let mut keys: Vec<IVec3> = reach_keys(&old, h).into_iter().chain(reach_keys(&new, h)).collect();
        keys.sort_by_key(|k| (k.x, k.y, k.z));
        keys.dedup();
        let dirty = touched(&old, &new, h, keys.iter().copied()).expect("the widest blend is the same");
        let (t0, c0) = (std::time::Instant::now(), CALLS.with(|c| c.get()));
        let fresh: Vec<Skin> = dirty.iter().filter_map(|k| skin_chunk(&new, *k, h)).collect();
        let (ms, calls) = (t0.elapsed().as_secs_f32() * 1000.0, CALLS.with(|c| c.get()) - c0);
        let verts: usize = fresh.iter().map(|s| s.pos.len()).sum();
        eprintln!(
            "mason edit: one buttress touches {} of {} chunks ({} hold surface, {verts} verts): {calls} field samples ({:.0} per vertex), {ms:.0} ms on one core",
            dirty.len(),
            keys.len(),
            fresh.len(),
            calls as f32 / verts.max(1) as f32
        );
        assert!(dirty.len() * 8 < keys.len() && calls < 30 * verts as u64, "{} of {} chunks, {calls} samples for {verts} verts", dirty.len(), keys.len());
        // every chunk left alone has, bit for bit, the skin it would get from scratch
        let (t0, c0) = (std::time::Instant::now(), CALLS.with(|c| c.get()));
        let (mut kept, mut all_verts) = (0, 0);
        let mut level: Vec<(IVec3, Skin)> = dirty.iter().filter_map(|k| skin_chunk(&new, *k, h).map(|s| (*k, s))).collect();
        for k in keys.iter().filter(|k| !dirty.contains(k)) {
            let (a, b) = (skin_chunk(&old, *k, h), skin_chunk(&new, *k, h));
            level.extend(b.clone().map(|s| (*k, s)));
            assert!(a.as_ref().map(|s| (&s.pos, &s.nrm, &s.col, &s.idx)) == b.as_ref().map(|s| (&s.pos, &s.nrm, &s.col, &s.idx)), "chunk {k} changed but was not touched");
            kept += a.is_some() as usize;
            all_verts += b.map_or(0, |s| s.pos.len());
        }
        let (ms, calls) = (t0.elapsed().as_secs_f32() * 500.0, (CALLS.with(|c| c.get()) - c0) / 2);
        // and the level with the buttress is still one closed surface
        let (_, open, tris, flipped) = weld(&level);
        assert!(open == 0 && flipped == 0, "{open} open edges, {flipped} of {tris} triangles flipped");
        eprintln!("mason edit: the {kept} chunks left alone are unchanged; the rest of the level: {all_verts} verts, {calls} field samples ({:.0} per vertex), {ms:.0} ms on one core", calls as f32 / all_verts.max(1) as f32);
    }

    #[test]
    fn seam_on_soft_rock_has_no_teeth() {
        // a masonry wall standing in a soft rock: along the seam no triangle may cut the corner (a tooth is a
        // triangle that leaves the true solid: its centre or an edge's middle stands off the surface)
        let rock = Piece::from_json(&json!({"shape": "ball", "mat": "rock", "pos": [118.5, 3.4, 258.2], "size": [9, 5, 7], "rot": [20, 8, 0], "blend": 0.9})).unwrap();
        let wall = Piece::from_json(&json!({"shape": "block", "pos": [119.0, 5.0, 258.0], "size": [7.0, 5.0, 1.3], "rot": [33, 0, 4]})).unwrap();
        let ps = prepare(&[rock.clone(), wall.clone()]);
        let (mut n, mut teeth, mut worst, mut sum) = (0usize, 0usize, 0.0f32, 0.0f32);
        let (mut corners, mut tilted, mut turn, mut wrong) = (0usize, 0usize, 1.0f32, 0usize);
        for (_, s) in skin(&ps, 0.125) {
            for t in s.idx.chunks(3) {
                let p = [0, 1, 2].map(|i| Vec3::from_array(s.pos[t[i] as usize]));
                let c = (p[0] + p[1] + p[2]) / 3.0;
                if rock.dist(c).abs() > 0.15 || wall.dist(c).abs() > 0.15 {
                    continue;
                }
                let off = [c, (p[0] + p[1]) * 0.5, (p[1] + p[2]) * 0.5, (p[2] + p[0]) * 0.5].iter().map(|q| field(&ps, *q).0.abs()).fold(0.0f32, f32::max);
                // shading teeth: a corner whose normal leaves its own triangle's by more than 8 degrees (the rock is
                // far too gently curved for that; such a normal was read across the crease)
                let f = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                // (and against the solid's own normal at the triangle's centre)
                let truth = grad(&ps, c, 0.002).normalize_or_zero();
                for i in 0..3 {
                    wrong += (Vec3::from_array(s.nrm[t[i] as usize]).dot(truth) < 0.9903) as usize;
                    let c = Vec3::from_array(s.nrm[t[i] as usize]).dot(f);
                    corners += 1;
                    tilted += (c < 0.9903) as usize;
                    turn = turn.min(c);
                }
                n += 1;
                teeth += (off > 0.015) as usize;
                worst = worst.max(off);
                sum += off;
            }
        }
        eprintln!("mason teeth: {teeth} of {n} triangles on the seam stand more than 15 mm off the solid (worst {:.1} mm, mean {:.2} mm)", worst * 1000.0, sum / n.max(1) as f32 * 1000.0);
        eprintln!("mason seam shade: {tilted} of {corners} corners on the seam shade more than 8 deg off their own triangle (worst {:.1} deg); {wrong} more than 8 deg off the solid's own normal at the triangle's centre", turn.clamp(-1.0, 1.0).acos().to_degrees());
        assert!(n > 200, "{n} triangles on the seam");
        assert!(teeth * 50 <= n && tilted * 10 < corners, "{teeth} of {n} triangles off the solid, {tilted} of {corners} corners tilted");
    }

    #[test]
    fn a_dragged_buttress_leaves_one_closed_surface() {
        // the four frames of the E_4 drag (steps 0, 4, 8 and 12), skinned the way the engine does it: only the
        // chunks a step touches are skinned again, the rest are kept. After every step the level is one closed
        // surface, every triangle on the buttress faces outward and no vertex colour is black (a black patch
        // beside the buttress in E_4 looked like a hole or a face turned inside out)
        let h = 0.125;
        let butt = |k: f32| Piece::from_json(&json!({"shape": "block", "pos": [123.0 + 0.134 * k, 5.2, 258.95 + 0.067 * k], "size": [1.2, 4.0, 1.6], "rot": [20, 0, 0]})).unwrap();
        let base = outcrop();
        let mut old = prepare(&base);
        let bare = old.clone();
        let mut skins: HashMap<IVec3, Skin> = skin(&base, h).into_iter().collect();
        for k in [0.0f32, 4.0, 8.0, 12.0] {
            let mut ps = base.clone();
            ps.push(butt(k));
            let new = prepare(&ps);
            let mut keys: Vec<IVec3> = reach_keys(&old, h).into_iter().chain(reach_keys(&new, h)).collect();
            keys.sort_by_key(|k| (k.x, k.y, k.z));
            keys.dedup();
            let dirty = touched(&old, &new, h, keys.iter().copied()).expect("the widest blend is the same");
            for key in &dirty {
                match skin_chunk(&new, *key, h) {
                    Some(s) => skins.insert(*key, s),
                    None => skins.remove(key),
                };
            }
            let all: Vec<(IVec3, Skin)> = skins.iter().map(|(k, s)| (*k, s.clone())).collect();
            let (_, open, tris, flipped) = weld(&all);
            let b = butt(k);
            let (mut on, mut inward, mut darkest, mut unlit) = (0usize, 0usize, 1.0f32, 0usize);
            for (_, s) in &all {
                for t in s.idx.chunks(3) {
                    let p = [0, 1, 2].map(|i| Vec3::from_array(s.pos[t[i] as usize]));
                    let c = (p[0] + p[1] + p[2]) / 3.0;
                    // the buttress's open faces: on its surface, with every other piece at least 10 cm away (in a
                    // crease the way out is not one direction). There the way out is the block's own
                    if b.dist(c).abs() > 0.01 || field(&bare, c).0 < 0.1 {
                        continue;
                    }
                    let e = 0.01;
                    let out = Vec3::new(b.dist(c + Vec3::X * e) - b.dist(c - Vec3::X * e), b.dist(c + Vec3::Y * e) - b.dist(c - Vec3::Y * e), b.dist(c + Vec3::Z * e) - b.dist(c - Vec3::Z * e));
                    on += 1;
                    inward += ((p[1] - p[0]).cross(p[2] - p[0]).dot(out) <= 0.0) as usize;
                    for i in 0..3 {
                        let col = s.col[t[i] as usize];
                        unlit += (!col.iter().all(|v| v.is_finite()) || Vec3::from_array(s.nrm[t[i] as usize]).dot(out) <= 0.0) as usize;
                        darkest = darkest.min(col[0].max(col[1]).max(col[2]));
                    }
                }
            }
            eprintln!("mason drag: step {k}: {} chunks skinned again, {open} open edges, {flipped} of {tris} triangles flipped; on the buttress's open faces {on} triangles, {inward} face inward, {unlit} corners with a normal pointing inward or a colour that is not a number, darkest vertex colour {darkest:.2}", dirty.len());
            assert!(open == 0 && flipped == 0 && inward == 0 && unlit == 0 && darkest > 0.05 && on > 300, "step {k}");
            old = new;
        }
    }

    #[test]
    fn a_body_stands_on_the_solid_and_stops_at_it() {
        // the E_2 level: the rampart's top is 3.6 m over its foot line, which passes (121, 6.5, 256.5) heading +x
        let ps = prepare(&outcrop());
        let (top_y, on, r, h) = (3.0 + 3.5 + 3.6, v(121.0, 0.0, 256.5), 0.28, 1.1);
        // half a metre over the top: the field of a founded wall answers too near, `gap` is the true distance
        let over = Vec3::new(on.x, top_y + 0.5, on.z);
        let (raw, true_gap) = (field(&ps, over).0, gap(&ps, over, 2.0));
        assert!(raw < 0.3 && (true_gap - 0.5).abs() < 0.02, "field {raw}, gap {true_gap}");
        // a body lowered onto the wall comes to rest with its feet on the top
        let mut y = top_y + 1.0;
        while !capsule_hits(&ps, Vec3::new(on.x, y - 0.005, on.z), r, h) {
            y -= 0.005;
            assert!(y > top_y - 1.0, "the body fell through the wall");
        }
        // a body walking north at the wall's south face (z = 256.5 + 0.75) stops a radius short of it
        let mut z = 259.5;
        while !capsule_hits(&ps, Vec3::new(on.x, top_y - 1.8, z - 0.005), r, h) {
            z -= 0.005;
            assert!(z > 256.5, "the body walked through the wall");
        }
        // what is underfoot: masonry facing up on the wall, rock on the shelf south of it; and the column's top
        let (n_wall, k_wall) = ground(&ps, Vec3::new(on.x, top_y, on.z), 0.2).expect("the wall top");
        let shelf = top(&ps, 121.0, 266.0, 12.0, 12.0).expect("the rock shelf");
        let (n_rock, k_rock) = ground(&ps, Vec3::new(121.0, shelf, 266.0), 0.2).expect("the rock");
        let col = top(&ps, on.x, on.z, top_y + 0.75, 2.0).expect("the wall top from above");
        eprintln!("mason body: rests {:.1} mm over the wall top, stops {:.1} mm from a radius off the face; wall top {k_wall:?} facing up {:.3}, shelf at {shelf:.2} m is {k_rock:?} facing up {:.3}; column top {:.1} mm off", (y - top_y) * 1000.0, (z - (257.25 + r)) * 1000.0, n_wall.y, n_rock.y, (col - top_y) * 1000.0);
        assert!((y - top_y).abs() < 0.02 && (z - (257.25 + r)).abs() < 0.03, "rests at {y} (top {top_y}), stops at {z}");
        assert!(k_wall == Kind::Masonry && n_wall.y > 0.99 && k_rock == Kind::Rock && n_rock.y > 0.8 && (col - top_y).abs() < 0.02);
        // and a body inside nothing touches nothing
        assert!(!capsule_hits(&ps, Vec3::new(on.x, top_y + 3.0, on.z), r, h) && capsule_hits(&ps, Vec3::new(on.x, top_y - 1.0, on.z), r, h));
    }
}
