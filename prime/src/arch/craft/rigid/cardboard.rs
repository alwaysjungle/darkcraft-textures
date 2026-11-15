//! Corrugated cardboard as real plies (craft rigid family, C2). A `Board` is a designed stack of single-wall C-flute
//! boards (scale contract 1 real mm = 1 game cm: 4 cm board, 7.5 cm flute pitch) on a carrier surface: a bent or
//! folded base path (slabs, cliffs, crenellated walls and towers), a plane (internal ribs, the wall-walk cap, a floor)
//! or a folded lattice (hanging flaps). Every board is three real plies (outer liner, sinusoid fluted medium, inner
//! liner), each its own two-faced sheet clipped to its own contour, so every cut, tear and breach shows the flute
//! tunnels. Tears follow the flutes: along them a split runs straight (stepping a whole flute now and then), across
//! them the liners tear in per-flute steps and the medium stands out like a comb.
//! Decay 0..1 re-runs the builder and carves the designed mass: siege breaches stepping down through every ply (a
//! full-board flap hanging from the top edge), big ragged tears running out of them, liner peel zones that bare the
//! flutes (remnant liner strips still glued on the crests, a peeled liner flap drooping), delamination blisters (one
//! burst open), crushed zones (plies pressed together, collapsed flutes, V creases), broken merlons, water warp, a
//! swollen base, sag and tide-line ridges.
//! Meshing: one grid per board stack at pitch/8 (a crest on every 8th node) at LOD0. Flat interior cells merge into
//! runs along the flute lines (the washboard and the flutes vary only across them) under a chord test, with zippered,
//! crack-free run edges; interior faces exist only within `BAND` of an opening in the ply in front or behind. Lower
//! LODs coarsen the grid (still crest-aligned), drop the fibre strands and finally flatten the flutes.
use super::super::geo::par_map;
use crate::arch::mesh::{rnd, srnd};
use crate::mesher::MeshData;
use bevy::math::{Quat, Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

/// Material ids (MeshData.uv1.x; col.z = id / 8): C1's dispatcher maps them to its shading classes.
pub const M_OUTER: f32 = 0.0;
pub const M_MEDIUM: f32 = 1.0;
pub const M_INNER: f32 = 2.0;
pub const M_TAPE: f32 = 3.0;
pub const M_FIBRE: f32 = 4.0;

/// interior faces exist this far (m) under the opening of the ply in front of / behind them
const BAND: f32 = 0.025;
const KMAX: usize = 12;
const PITCH: f32 = 0.075;
const BOARD: f32 = 0.04;
const LINER: f32 = 0.003;
const MEDIUM: f32 = 0.002;
const WALL_H: f32 = 3.0;
const WALL_CRENEL: f32 = 2.62;

/// One designed board (the `cardboard_slab` kind and the cliff's masses). Lengths in game metres.
#[derive(Clone, Debug)]
pub struct Slab {
    pub width: f32,
    pub height: f32,
    /// base path curvature 1/m (+ = convex toward +z, 0 = flat)
    pub bend: f32,
    pub pitch: f32,
    pub board: f32,
    pub liner: f32,
    pub medium: f32,
    /// torn top edge depth
    pub tear: f32,
    /// u of the tape strip over a factory-cut stretch of the top
    pub tape: Option<f32>,
    /// siege breaches at decay 1 (fewer and smaller below)
    pub breaches: u32,
    pub origin: Vec3,
    pub yaw: f32,
    /// flute lines run up the board (true) or along it
    pub flutes_v: bool,
    /// boards laminated in the stack (1..4)
    pub boards: u32,
    /// merlons across the top (0 = a torn top)
    pub crenels: u32,
    /// explicit breaches [u, v, r] in board metres (replace the seeded ones; open at any decay > 0.05)
    pub mask: Vec<[f32; 3]>,
    /// a footprint polyline (x, z) folded at its corners; empty = the bent `width` arc
    pub path: Vec<Vec2>,
}

impl Default for Slab {
    fn default() -> Self {
        Self { width: 2.4, height: 2.0, bend: 0.22, pitch: PITCH, board: BOARD, liner: LINER, medium: MEDIUM, tear: 0.16, tape: Some(0.7), breaches: 3, origin: Vec3::ZERO, yaw: 0.0, flutes_v: true, boards: 1, crenels: 0, mask: Vec::new(), path: Vec::new() }
    }
}

fn hs(seed: u32, i: i32) -> f32 {
    srnd(seed, i as u32)
}

fn n1(seed: u32, x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let t = f * f * (3.0 - 2.0 * f);
    let a = hs(seed, i as i32);
    a + (hs(seed, i as i32 + 1) - a) * t
}

fn fbm1(seed: u32, x: f32, oct: u32) -> f32 {
    let (mut s, mut a, mut f, mut n) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..oct {
        s += a * n1(seed.wrapping_add(o.wrapping_mul(7919)), x * f + o as f32 * 3.7);
        n += a;
        a *= 0.5;
        f *= 2.03;
    }
    s / n
}

fn n2(seed: u32, x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (tx, ty) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |dx: i32, dy: i32| hs(seed, (ix + dx).wrapping_mul(73_856_093) ^ (iy + dy).wrapping_mul(19_349_663));
    let a = h(0, 0) + (h(1, 0) - h(0, 0)) * tx;
    let b = h(0, 1) + (h(1, 1) - h(0, 1)) * tx;
    a + (b - a) * ty
}

fn fbm2(seed: u32, x: f32, y: f32, oct: u32) -> f32 {
    let (mut s, mut a, mut f, mut n) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..oct {
        s += a * n2(seed.wrapping_add(o.wrapping_mul(7919)), x * f + o as f32 * 3.7, y * f - o as f32 * 1.3);
        n += a;
        a *= 0.5;
        f *= 2.03;
    }
    s / n
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A per-flute random level 0..1 (one cell per flute pitch of `q`), stepping over the last 22 % of each cell: a liner
/// torn across the flutes jumps from flute to flute.
pub fn stair(seed: u32, q: f32) -> f32 {
    let i = q.floor();
    let a = rnd(seed, i as i32 as u32);
    let b = rnd(seed, (i as i32).wrapping_add(1) as u32);
    a + (b - a) * smooth(0.78, 1.0, q - i)
}

/// A comb tooth per flute arch (centred on its crest, q integer): random reach 0..1, gaps at the valleys.
pub fn tooth(seed: u32, q: f32) -> f32 {
    let i = (q + 0.5).floor();
    let f = q + 0.5 - i;
    rnd(seed, i as i32 as u32) * smooth(0.04, 0.2, 0.5 - (f - 0.5).abs())
}

/// The fluted medium's centre offset per unit amplitude at across-flute coordinate q (pitches; crests at integers).
pub fn flute(q: f32) -> f32 {
    (TAU * q).cos()
}

/// How far a torn top meanders below the board height at u (m): 0.55..1 x `depth`, the shared tear of every ply.
pub fn torn_meander(seed: u32, u: f32, depth: f32) -> f32 {
    depth * (0.55 + 0.45 * fbm1(seed ^ 0x101, u / 0.45, 4))
}

fn push_v(md: &mut MeshData, p: Vec3, n: Vec3, uv: Vec2, mat: f32, decay: f32) -> u32 {
    md.pos.push(p.to_array());
    md.nrm.push(n.to_array());
    md.col.push([1.0, 0.5, mat / 8.0, 1.0]);
    md.uv0.push(uv.to_array());
    md.uv1.push([mat, decay]);
    (md.pos.len() - 1) as u32
}

/// A triangle wound to agree with its vertex normals (degenerate ones dropped).
fn tri(md: &mut MeshData, a: u32, b: u32, c: u32) {
    let p = |i: u32| Vec3::from(md.pos[i as usize]);
    let n = |i: u32| Vec3::from(md.nrm[i as usize]);
    let g = (p(b) - p(a)).cross(p(c) - p(a));
    if g.length_squared() < 1e-18 {
        return;
    }
    if g.dot(n(a) + n(b) + n(c)) >= 0.0 {
        md.idx.extend([a, b, c]);
    } else {
        md.idx.extend([a, c, b]);
    }
}

/// Two triangles a b c d, wound so the face normal points along `want`.
fn quad_facing(md: &mut MeshData, q: [u32; 4], want: Vec3) {
    let p = |i: u32| Vec3::from(md.pos[i as usize]);
    let g = (p(q[1]) - p(q[0])).cross(p(q[2]) - p(q[0])) + (p(q[2]) - p(q[0])).cross(p(q[3]) - p(q[0]));
    if g.dot(want) >= 0.0 {
        md.idx.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    } else {
        md.idx.extend([q[0], q[2], q[1], q[0], q[3], q[2]]);
    }
}

/// Signed distance to a closed polygon (< 0 inside), the nearest edge's unit direction and index.
fn poly_sd(vs: &[Vec2], p: Vec2) -> (f32, Vec2, usize) {
    let n = vs.len();
    let (mut best, mut dir, mut ei, mut inside) = (f32::MAX, Vec2::X, 0usize, false);
    for i in 0..n {
        let (a, b) = (vs[i], vs[(i + 1) % n]);
        let e = b - a;
        let t = ((p - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let d = p.distance_squared(a + e * t);
        if d < best {
            best = d;
            dir = e;
            ei = i;
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    let d = best.sqrt();
    (if inside { -d } else { d }, dir.normalize_or_zero(), ei)
}

/// across-flute factor of an edge direction: 0 along the flute lines, 1 across them
fn across(e: Vec2, flv: bool) -> f32 {
    let f = if flv { e.y } else { e.x };
    (1.0 - f * f).max(0.0).sqrt()
}

/// A base path in the xz plane at uniform 2 mm arc length (position, unit tangent).
#[derive(Clone)]
struct Path {
    ds: f32,
    p: Vec<Vec2>,
    t: Vec<Vec2>,
}

fn line_to(d: &mut Vec<Vec2>, to: Vec2) {
    let from = *d.last().unwrap_or(&to);
    let n = ((to - from).length() / 0.001).ceil().max(1.0) as usize;
    for i in 1..=n {
        d.push(from.lerp(to, i as f32 / n as f32));
    }
}

impl Path {
    fn from_dense(d: &[Vec2], ds: f32) -> Path {
        let mut cum = vec![0.0f32; d.len()];
        for i in 1..d.len() {
            cum[i] = cum[i - 1] + d[i].distance(d[i - 1]);
        }
        let len = cum[d.len() - 1];
        let n = (len / ds).floor() as usize + 1;
        let mut j = 0usize;
        let mut p = Vec::with_capacity(n);
        for i in 0..n {
            let s = i as f32 * ds;
            while j + 2 < d.len() && cum[j + 1] < s {
                j += 1;
            }
            let t = ((s - cum[j]) / (cum[j + 1] - cum[j]).max(1e-9)).clamp(0.0, 1.0);
            p.push(d[j].lerp(d[j + 1], t));
        }
        let m = p.len();
        let t = (0..m).map(|i| (p[(i + 1).min(m - 1)] - p[i.saturating_sub(1)]).normalize_or_zero()).collect();
        Path { ds, p, t }
    }

    /// a centred arc of curvature `bend` (1/m) and length `w`
    fn arc(w: f32, bend: f32) -> Path {
        let n = (w / 0.0005).ceil() as usize + 1;
        let d: Vec<Vec2> = (0..n)
            .map(|i| {
                let x = w * i as f32 / (n - 1) as f32 - 0.5 * w;
                if bend.abs() < 1e-4 {
                    Vec2::new(x, 0.0)
                } else {
                    let rr = 1.0 / bend;
                    let ph = x / rr;
                    Vec2::new(rr * ph.sin(), -rr + rr * ph.cos())
                }
            })
            .collect();
        Path::from_dense(&d, 0.002)
    }

    /// a polyline (x, z) whose corners are folded round radius `r` (a scored fold of the whole stack)
    fn folded(pts: &[Vec2], r: f32) -> Path {
        let mut d: Vec<Vec2> = vec![pts[0]];
        for i in 1..pts.len() - 1 {
            let (d0, d1) = ((pts[i] - pts[i - 1]).normalize(), (pts[i + 1] - pts[i]).normalize());
            let th = d0.dot(d1).clamp(-1.0, 1.0).acos();
            if th < 1e-3 {
                line_to(&mut d, pts[i]);
                continue;
            }
            let s0 = pts[i] - d0 * (r * (0.5 * th).tan());
            line_to(&mut d, s0);
            let turn = d0.perp_dot(d1).signum();
            let c = s0 + d0.perp() * (turn * r);
            let r0 = s0 - c;
            let n = ((th * r) / 0.001).ceil().max(2.0) as usize;
            for k in 1..=n {
                let (sa, ca) = (turn * th * k as f32 / n as f32).sin_cos();
                d.push(c + Vec2::new(r0.x * ca - r0.y * sa, r0.x * sa + r0.y * ca));
            }
        }
        line_to(&mut d, pts[pts.len() - 1]);
        Path::from_dense(&d, 0.002)
    }

    fn len(&self) -> f32 {
        (self.p.len() - 1) as f32 * self.ds
    }

    fn at(&self, u: f32) -> (Vec2, Vec2) {
        let n = self.p.len();
        let f = u / self.ds;
        if f <= 0.0 {
            return (self.p[0] + self.t[0] * u, self.t[0]);
        }
        if f >= (n - 1) as f32 {
            return (self.p[n - 1] + self.t[n - 1] * (u - self.len()), self.t[n - 1]);
        }
        let i = f.floor() as usize;
        let a = f - i as f32;
        (self.p[i].lerp(self.p[i + 1], a), self.t[i].lerp(self.t[i + 1], a).normalize_or_zero())
    }
}

/// Where a board's (u, v) sheet lives: P (the stack's mid-surface) and N (its front normal).
enum Carrier {
    Path(Path),
    Plane { o: Vec3, eu: Vec3, ev: Vec3, n: Vec3 },
    /// a sampled folded sheet (flaps): (u - a0) / st.x, v / st.y index the lattice
    Lattice { a0: f32, st: Vec2, na: usize, ns: usize, p: Vec<Vec3>, n: Vec<Vec3> },
}

/// A siege breach: a polygon in (u, v), each ply opening at its own flute-aware ragged offset from it.
#[derive(Clone)]
struct Hole {
    c: Vec2,
    rr: f32,
    vs: Vec<Vec2>,
    seed: u32,
    o_out: f32,
    o_med: f32,
    step: f32,
    plies: usize,
    /// the edge a full-board flap still hangs from (the front board ends on it, straight)
    hinge: Option<usize>,
}

/// A ragged tear running out of a breach (a tapering slit through `plies`).
#[derive(Clone)]
struct Crack {
    pts: [Vec2; 3],
    c: Vec2,
    rr: f32,
    w0: f32,
    seed: u32,
    plies: usize,
}

/// A zone where the outer liner tore off the flutes (remnant strips on the crests, or one drooping liner flap).
#[derive(Clone)]
struct Peel {
    c: Vec2,
    rr: f32,
    vs: Vec<Vec2>,
    seed: u32,
    hinge: Option<usize>,
}

/// A delamination blister of the outer liner (burst: a split along the flutes on top).
#[derive(Clone)]
struct Bubble {
    c: Vec2,
    r: f32,
    h: f32,
    burst: bool,
    seed: u32,
}

/// A crushed zone (plies pressed together, flutes collapsed) with V creases (a, b, depth, width).
#[derive(Clone)]
struct Crush {
    c: Vec2,
    r: Vec2,
    k: f32,
    seed: u32,
    creases: Vec<(Vec2, Vec2, f32, f32)>,
}

#[derive(Clone)]
struct Merlon {
    u0: f32,
    u1: f32,
    top: f32,
    rag: f32,
    seed: u32,
}

#[derive(Clone)]
enum Top {
    /// a torn top edge (the cliff boards)
    Torn { depth: f32 },
    /// a crenellated top: the body to `base` plus merlon boxes; `rag` 0 = factory cut, 1 = torn
    Crenel { base: f32, rag: f32, merlons: Vec<Merlon> },
    Cut,
    /// a flap's torn free edge near v = len
    Flap { len: f32 },
}

/// Openings projected from another board's breaches (the ribs and the cap inside a hollow wall): rib (t, v) reads
/// the front at (rib u, v), the cap (u, t) at (u, cap v); the opening shrinks by `slope` per m of depth t.
#[derive(Clone)]
struct Proj {
    holes: Vec<Hole>,
    flv: [bool; 4],
    pitch: f32,
    k: usize,
    rib: Option<f32>,
    cap: Option<f32>,
    slope: f32,
}

/// The cavity side of a hollow wall (sealed by ribs, the back skin and the cap): shown only near the breaches that open
/// it, past `u_max` or above `v_max`.
#[derive(Clone)]
struct Seal {
    holes: Vec<Hole>,
    flv: [bool; 4],
    pitch: f32,
    k: usize,
    face: (usize, f32),
    u_max: f32,
    v_max: f32,
    reach: f32,
}

impl Seal {
    fn shows(&self, k: usize, side: f32, p: Vec2) -> bool {
        if self.face.0 != k || self.face.1 != side || p.x > self.u_max || p.y > self.v_max {
            return true;
        }
        self.holes.iter().any(|h| p.distance(h.c) < h.rr + self.reach && hole_open(h, self.k, p, self.flv[self.k / 3], self.pitch).0 > -self.reach)
    }
}

struct Board {
    car: Carrier,
    seed: u32,
    decay: f32,
    w: f32,
    h: f32,
    nb: usize,
    liner_only: bool,
    pitch: f32,
    board: f32,
    liner: f32,
    medium: f32,
    /// per board of the stack: flute lines run along v
    flv: [bool; 4],
    top: Top,
    /// raggedness of the u = 0 and u = w ends (0 = factory cut)
    ends: [f32; 2],
    /// the sides narrow by this per m of v (flaps)
    taper: f32,
    /// v = 0 is a fold into the parent board (no edge face, no fibres)
    hinge: bool,
    holes: Vec<Hole>,
    proj: Option<Proj>,
    cracks: Vec<Crack>,
    peels: Vec<Peel>,
    bubbles: Vec<Bubble>,
    crush: Vec<Crush>,
    tape: Option<f32>,
    warp: f32,
    /// (u from which, depth): the glued tab steps in behind the start of the board
    inset: Option<(f32, f32)>,
    tide: bool,
    /// front-most and back-most liner materials
    mats: [f32; 2],
    detail: f32,
    maxrun: usize,
    /// fibre spacing along torn liner edges (m)
    fsp: f32,
    /// grid nodes per flute pitch at LOD0 (8 hero close-ups, 6 for the big wall and tower)
    gdiv: f32,
    /// faces of a sealed hollow, shown near the breaches that open it only
    seal: Option<Seal>,
}

fn hole_open(h: &Hole, k: usize, p: Vec2, flv: bool, pitch: f32) -> (f32, f32) {
    let (sd, e, ei) = poly_sd(&h.vs, p);
    let (j, pl) = (k / 3, k % 3);
    if j == 0 && h.hinge == Some(ei) {
        return (-sd, -1.0);
    }
    let s = h.seed ^ ((k as u32 + 1) << 16);
    let ac = across(e, flv);
    let q = (if flv { p.x } else { p.y }) / pitch;
    let dir = (p - h.c).normalize_or_zero();
    let wob = n2(s ^ 0x0B, 1.6 * dir.x + 5.0, 1.6 * dir.y + 5.0);
    let off = match pl {
        0 => h.o_out * (0.8 + 0.5 * wob),
        1 => h.o_med * (0.7 + 0.6 * wob.abs()),
        _ => 0.006 * wob,
    } - j as f32 * h.step;
    let jag = match pl {
        1 => -0.03 * ac * tooth(s ^ 0x7E, q),
        _ => 0.022 * ac * (stair(s ^ 0x57, q + 0.37 * pl as f32) - 0.5),
    } + 0.0035 * (0.4 + 0.6 * ac) * fbm2(s ^ 0x5F, p.x / 0.011, p.y / 0.011, 2);
    (-sd + off + jag, 1.0)
}

fn crack_open(c: &Crack, k: usize, p: Vec2, flv: bool, pitch: f32) -> f32 {
    let (l0, l1) = (c.pts[0].distance(c.pts[1]), c.pts[1].distance(c.pts[2]));
    let lt = (l0 + l1).max(1e-6);
    let (mut best, mut sa, mut dir) = (f32::MAX, 0.0f32, Vec2::Y);
    for (i, (a, b)) in [(c.pts[0], c.pts[1]), (c.pts[1], c.pts[2])].into_iter().enumerate() {
        let e = b - a;
        let t = ((p - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let d = p.distance(a + e * t);
        if d < best {
            best = d;
            sa = (if i == 0 { t * l0 } else { l0 + t * l1 }) / lt;
            dir = e.normalize_or_zero();
        }
    }
    let q = (if flv { p.x } else { p.y }) / pitch;
    let s = c.seed ^ ((k as u32 + 1) << 16);
    let w = c.w0 * (1.0 - sa).max(0.0).powf(1.3) * (1.0 - 0.15 * (k % 3) as f32) - 0.0015;
    w - best + 0.012 * across(dir, flv) * (stair(s ^ 0x57, q) - 0.5) + 0.0025 * fbm1(s ^ 0x5F, sa * lt / 0.011, 2)
}

fn peel_open(z: &Peel, p: Vec2, flv: bool, pitch: f32) -> (f32, f32) {
    let (sd, e, ei) = poly_sd(&z.vs, p);
    if z.hinge == Some(ei) {
        return (-sd, -1.0);
    }
    let q = (if flv { p.x } else { p.y }) / pitch;
    let o = -sd + 0.016 * across(e, flv) * (stair(z.seed ^ 0x57, q + 0.2) - 0.5) + 0.003 * fbm2(z.seed ^ 0x5F, p.x / 0.011, p.y / 0.011, 2);
    if o <= 0.0 || z.hinge.is_some() {
        return (o, 1.0);
    }
    // the liner tore off the flutes but stayed glued along the crests: broken remnant strips
    let qi = q.round();
    let along = if flv { p.y } else { p.x };
    let ws = 0.009 * smooth(0.05, 0.5, n1(z.seed ^ (qi as i32 as u32).wrapping_mul(0x9E37_79B9), along / 0.06));
    let st = (q - qi).abs() * pitch - ws;
    if st < o {
        (st, 0.4)
    } else {
        (o, 1.0)
    }
}

fn slit_open(b: &Bubble, p: Vec2, flv: bool) -> f32 {
    let fl = if flv { Vec2::Y } else { Vec2::X };
    let (a, z) = (b.c - fl * 0.32 * b.r, b.c + fl * 0.32 * b.r);
    let e = z - a;
    let t = ((p - a).dot(e) / e.length_squared()).clamp(0.0, 1.0);
    0.1 * b.r * (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt() - p.distance(a + e * t) + 0.002 * fbm2(b.seed ^ 0x5F, p.x / 0.01, p.y / 0.01, 2)
}

impl Board {
    fn new(car: Carrier, seed: u32, decay: f32, w: f32, h: f32, detail: f32) -> Board {
        Board {
            car,
            seed,
            decay,
            w,
            h,
            nb: 1,
            liner_only: false,
            pitch: PITCH,
            board: BOARD,
            liner: LINER,
            medium: MEDIUM,
            flv: [true; 4],
            top: Top::Cut,
            ends: [0.0; 2],
            taper: 0.0,
            hinge: false,
            holes: Vec::new(),
            proj: None,
            cracks: Vec::new(),
            peels: Vec::new(),
            bubbles: Vec::new(),
            crush: Vec::new(),
            tape: None,
            warp: 0.0,
            inset: None,
            tide: false,
            mats: [M_OUTER, M_INNER],
            detail: detail.clamp(0.05, 1.0),
            maxrun: 40,
            fsp: 0.009,
            gdiv: 8.0,
            seal: None,
        }
    }

    /// grid step: pitch/gdiv at LOD0 (crest-aligned at every LOD)
    fn g(&self) -> f32 {
        self.pitch / self.gdiv / self.detail
    }

    fn flat(&self) -> bool {
        self.detail < 0.2
    }

    fn wants_fibres(&self) -> bool {
        self.detail > 0.99
    }

    /// chord tolerance of a merged run (m)
    fn eps(&self) -> f32 {
        0.00035 / self.detail
    }

    /// lower LODs sit this far (m) inside LOD0's contours, so every vertex finds LOD0 along its normal and each level
    /// measures its own facet error (C1's bake) instead of the 0.5 %-of-diagonal cap
    fn shrink(&self) -> f32 {
        if self.detail > 0.99 {
            0.0
        } else {
            0.00225 / self.detail
        }
    }

    fn kc(&self) -> usize {
        if self.liner_only {
            1
        } else {
            3 * self.nb
        }
    }

    fn bj(&self, k: usize) -> usize {
        if self.liner_only {
            0
        } else {
            k / 3
        }
    }

    /// across-flute coordinate in pitches (crests at integers)
    fn q(&self, j: usize, u: f32, v: f32) -> f32 {
        (if self.flv[j] { u } else { v }) / self.pitch
    }

    /// water warp along the normal (with the swollen base) and the sagged height
    fn warp_at(&self, u: f32, v: f32) -> (f32, f32) {
        let d = self.warp;
        if d <= 0.0 {
            return (0.0, v);
        }
        let w = d * (0.035 * fbm2(self.seed ^ 0x51, u / 0.7, v / 0.7, 3) + 0.05 * (-v.max(0.0) / 0.22).exp() * (0.6 + 0.4 * n1(self.seed ^ 0x77, u / 0.5)));
        let sag = v - d * 0.05 * (v / self.h).powi(2) * (0.7 + 0.3 * n1(self.seed ^ 0x99, u / 0.8));
        (w, sag)
    }

    fn frame(&self, u: f32, v: f32) -> (Vec3, Vec3) {
        match &self.car {
            Carrier::Path(path) => {
                let (xz, t) = path.at(u);
                let n = Vec3::new(-t.y, 0.0, t.x);
                let (wd, vs) = self.warp_at(u, v);
                let mut pos = Vec3::new(xz.x, vs, xz.y) + n * wd;
                if let Some((u1, dd)) = self.inset {
                    pos -= n * (dd * smooth(u1 - 0.03, u1, u));
                }
                (pos, n)
            }
            Carrier::Plane { o, eu, ev, n } => (*o + *eu * u + *ev * v, *n),
            Carrier::Lattice { a0, st, na, ns, p: pp, n: nn } => {
                let (a0, st, na, ns) = (*a0, *st, *na, *ns);
                let fa = ((u - a0) / st.x).clamp(0.0, (na - 1) as f32 - 1e-3);
                let fr = v / st.y;
                let fs = fr.clamp(0.0, (ns - 1) as f32 - 1e-3);
                let (ia, is) = (fa as usize, fs as usize);
                let (ta, ts) = (fa - ia as f32, fs - is as f32);
                let at = |s: usize| (pp[s * na + ia].lerp(pp[s * na + ia + 1], ta), nn[s * na + ia].lerp(nn[s * na + ia + 1], ta));
                let ((p0, m0), (p1, m1)) = (at(is), at(is + 1));
                let mut pos = p0.lerp(p1, ts);
                if fr < 0.0 {
                    pos += (p1 - p0).normalize_or_zero() * (fr * st.y);
                }
                (pos, m0.lerp(m1, ts).normalize_or_zero())
            }
        }
    }

    /// 1 on the factory-cut stretch under the tape
    fn cutw(&self, u: f32) -> f32 {
        self.tape.map(|t| 1.0 - smooth(0.14, 0.24, (u - t).abs())).unwrap_or(0.0)
    }

    /// the torn top of ply k (cliff boards)
    fn torn_top(&self, k: usize, u: f32, depth: f32) -> f32 {
        let j = self.bj(k);
        let p = if self.liner_only { 0 } else { k % 3 };
        let l = k as u32;
        let sd = self.seed ^ ((l + 1) << 12);
        let q = u / self.pitch;
        let mut t = self.h - torn_meander(self.seed, u, depth) - 0.004 * fbm1(self.seed ^ 0x202 ^ (l << 8), u / 0.012, 2) - self.decay * 0.08 * (0.5 + 0.5 * fbm1(self.seed ^ 0x404, u / 0.3, 3));
        if self.flv[j] {
            // across the flutes: the liners tear in per-flute steps, the medium stands up as a comb
            t += match p {
                1 => -0.026 + 0.034 * tooth(sd ^ 0x7E, q),
                0 => -0.016 * stair(sd ^ 0x57, q + 0.37),
                _ => -0.006 - 0.016 * stair(sd ^ 0x57, q + 0.74),
            };
        } else {
            // along the flutes: a straight split that steps a whole flute now and then
            t -= self.pitch * (1.4 * n1(self.seed ^ 0x5A, u / 0.3)).round().abs() + [0.0, 0.012, 0.004][p];
        }
        t
    }

    #[allow(clippy::too_many_arguments)]
    fn crenel(&self, k: usize, j: usize, u: f32, v: f32, q: f32, base: f32, rag: f32, merlons: &[Merlon]) -> (f32, f32) {
        if v < base - 0.35 {
            return (v - base, rag);
        }
        let l = k as u32 + 1;
        // a top edge torn by `r`: stepped per flute across vertical flutes, whole-flute steps along horizontal ones
        let topj = |r: f32, s: u32| -> f32 {
            if r <= 0.0 {
                return 0.0;
            }
            let a = if self.flv[j] { 0.02 * (stair(s ^ 0x57, q) - 0.5) } else { -self.pitch * (1.3 * n1(s ^ 0x33, u / 0.18)).round().abs() };
            r * (a - 0.05 * (0.5 + 0.5 * fbm1(s ^ 0x44, u / 0.25, 3)) + 0.003 * fbm1(s ^ 0x55 ^ (l << 8), u / 0.012, 2))
        };
        let stg = 0.004 * j as f32;
        let mut d = v - (base - 0.6 * stg + topj(rag, self.seed ^ 0xBA5E));
        let mut torn = rag;
        for m in merlons {
            if u < m.u0 - 0.1 || u > m.u1 + 0.1 {
                continue;
            }
            let ms = m.seed ^ (l << 12);
            // merlon sides run up the wall: straight along vertical flutes, stepped across horizontal ones
            let sj = |s: u32| -> f32 {
                if m.rag <= 0.0 {
                    0.0
                } else if self.flv[j] {
                    m.rag * self.pitch * (1.2 * n1(s, v / 0.2)).round()
                } else {
                    m.rag * 0.016 * (stair(s ^ 0x57, q) - 0.5)
                }
            };
            let u0 = m.u0 + stg * srnd(ms, 1) + sj(ms ^ 0x10);
            let u1 = m.u1 - stg * srnd(ms, 2) - sj(ms ^ 0x20);
            let top = m.top - stg * rnd(ms, 3) + topj(m.rag, ms ^ 0x30);
            let dm = (u0 - u).max(u - u1).max(v - top);
            if dm < d {
                d = dm;
                torn = m.rag;
            }
        }
        (d, torn)
    }

    /// the board's own outline for ply k: (signed distance, torn 0..1 / -1 on a hinge)
    fn extent(&self, k: usize, u: f32, v: f32) -> (f32, f32) {
        let j = self.bj(k);
        let sd = self.seed ^ ((k as u32 + 1) << 12);
        let q = self.q(j, u, v);
        // the ends run up the board: straight splits along vertical flutes, stepped across horizontal ones
        let end = |rag: f32, s: u32| -> f32 {
            if rag <= 0.0 {
                0.0
            } else if self.flv[j] {
                rag * (self.pitch * (1.6 * n1(s, v / 0.22)).round() + 0.002 * fbm1(s ^ 0x5F, v / 0.012, 2))
            } else {
                rag * (0.018 * (stair(s ^ 0x57, q) - 0.5) + 0.03 * fbm1(s ^ 0x3C, v / 0.3, 3) + 0.003 * fbm1(s ^ 0x5F, v / 0.012, 2))
            }
        };
        let ta = self.taper * v.max(0.0);
        let (mut m, mut torn) = ((ta - u) + end(self.ends[0], sd ^ 0xE1), self.ends[0].min(1.0));
        let right = (u - (self.w - ta)) + end(self.ends[1], sd ^ 0xE2);
        if right > m {
            m = right;
            torn = self.ends[1].min(1.0);
        }
        if -v > m {
            m = -v;
            torn = if self.hinge { -1.0 } else { 0.0 };
        }
        let (tv, tt) = match &self.top {
            Top::Cut => (v - self.h, 0.0),
            Top::Torn { depth } => {
                let cw = self.cutw(u);
                let t = self.torn_top(k, u, *depth);
                let cut = self.h - if k % 3 == 1 && !self.liner_only { 0.0015 } else { 0.0 };
                (v - (t + (cut - t) * cw), 1.0 - cw)
            }
            Top::Flap { len } => {
                let ac = if self.flv[j] { 1.0 } else { 0.0 };
                let mut t = len * (0.8 + 0.2 * fbm1(self.seed ^ 0xF1A, u / 0.14, 3)) - 0.016 * ac * stair(sd ^ 0x57, q) - 0.003 * fbm1(sd ^ 0x58, u / 0.012, 2);
                if !self.flv[j] {
                    t -= self.pitch * (1.4 * n1(sd ^ 0x5A, u / 0.3)).round().abs();
                }
                if !self.liner_only && k % 3 == 1 {
                    t += -0.022 + 0.03 * ac * tooth(sd ^ 0x7E, q);
                }
                (v - t, 1.0)
            }
            Top::Crenel { base, rag, merlons } => self.crenel(k, j, u, v, q, *base, *rag, merlons),
        };
        if tv > m {
            m = tv;
            torn = tt;
        }
        (m, torn)
    }

    /// signed distance to ply k's edge (<= 0 is board) and whether that edge is torn (1), cut (0) or a hinge (-1)
    fn sdf2(&self, k: usize, u: f32, v: f32) -> (f32, f32) {
        let (mut m, mut torn) = self.extent(k, u, v);
        let p = Vec2::new(u, v);
        let j = self.bj(k);
        for h in &self.holes {
            if k < h.plies && p.distance_squared(h.c) < h.rr * h.rr {
                let (o, t) = hole_open(h, k, p, self.flv[j], self.pitch);
                if o > m {
                    m = o;
                    torn = t;
                }
            }
        }
        if let Some(pr) = &self.proj {
            let (fp, t) = match (pr.rib, pr.cap) {
                (Some(ur), _) => (Vec2::new(ur, v), u),
                (_, Some(vc)) => (Vec2::new(u, vc), v),
                _ => (p, 0.0),
            };
            for h in &pr.holes {
                if fp.distance_squared(h.c) < h.rr * h.rr {
                    let o = hole_open(h, pr.k, fp, pr.flv[pr.k / 3], pr.pitch).0 + 0.015 - pr.slope * t;
                    if o > m {
                        m = o;
                        torn = 1.0;
                    }
                }
            }
        }
        for c in &self.cracks {
            if k < c.plies && p.distance_squared(c.c) < c.rr * c.rr {
                let o = crack_open(c, k, p, self.flv[j], self.pitch);
                if o > m {
                    m = o;
                    torn = 1.0;
                }
            }
        }
        if k == 0 {
            for z in &self.peels {
                if p.distance_squared(z.c) < z.rr * z.rr {
                    let (o, t) = peel_open(z, p, self.flv[0], self.pitch);
                    if o > m {
                        m = o;
                        torn = t;
                    }
                }
            }
            for b in self.bubbles.iter().filter(|b| b.burst && p.distance_squared(b.c) < b.r * b.r) {
                let o = slit_open(b, p, self.flv[0]);
                if o > m {
                    m = o;
                    torn = 1.0;
                }
            }
        }
        (m + self.shrink(), torn)
    }

    fn crush_at(&self, p: Vec2) -> f32 {
        let mut c = 0.0f32;
        for z in &self.crush {
            let d = ((p - z.c) / z.r).length();
            if d < 1.3 {
                let d = d + 0.22 * fbm2(z.seed, p.x / 0.12, p.y / 0.12, 2);
                c = c.max(z.k * (1.0 - smooth(0.5, 1.0, d)));
            }
        }
        c
    }

    fn crease_at(&self, p: Vec2) -> f32 {
        let mut w = 0.0;
        for z in &self.crush {
            for &(a, b, dep, wd) in &z.creases {
                let e = b - a;
                let t = ((p - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0);
                let d = p.distance(a + e * t) / wd;
                if d < 1.0 {
                    w -= dep * (1.0 - d) * (1.0 - d) * (PI * t).sin();
                }
            }
        }
        w
    }

    /// the front liner's own relief: blisters, tide-line ridges, the lift under a torn top
    fn front_extra(&self, u: f32, v: f32) -> f32 {
        let p = Vec2::new(u, v);
        let mut w = 0.0;
        for b in &self.bubbles {
            let d = p.distance(b.c) * (1.0 + 0.15 * n2(b.seed, 3.0 * (p.x - b.c.x) / b.r, 3.0 * (p.y - b.c.y) / b.r));
            if d < b.r {
                let x = d / b.r;
                w += b.h * (1.0 - x * x).powi(2);
            }
        }
        if self.tide && self.decay > 0.0 {
            for (i, lv) in [0.16f32, 0.31].iter().enumerate() {
                let vt = lv + 0.025 * n1(self.seed ^ (0x7100 + i as u32), u / 0.3);
                w += self.decay * 0.0016 * (-((v - vt) / 0.006).powi(2)).exp();
            }
        }
        if let Top::Torn { depth } = &self.top {
            let pk = smooth(0.2, 0.7, n1(self.seed ^ 0xE3, u / 0.5)) * (1.0 - self.cutw(u)) * (0.4 + 0.6 * self.decay);
            let sp = smooth(-0.14, 0.0, v - self.torn_top(0, u, *depth));
            w += pk * 0.035 * sp * sp;
        }
        w
    }

    /// (centre offset along N, half thickness) of ply k at (u, v), thinned toward a torn edge
    fn ply(&self, k: usize, u: f32, v: f32, sd: f32, torn: f32) -> (f32, f32) {
        let tr = torn.clamp(0.0, 1.0);
        let thin = (1.0 - tr) + tr * (0.18 + 0.82 * (-sd / 0.008).clamp(0.0, 1.0).sqrt());
        if self.liner_only {
            return (0.0, 0.5 * (self.liner + 0.0008) * thin);
        }
        let p2 = Vec2::new(u, v);
        let (j, p) = (k / 3, k % 3);
        let tt = self.nb as f32 * self.board;
        let cj = 0.5 * tt - self.board * (j as f32 + 0.5);
        let fq = flute(self.q(j, u, v));
        let cr = self.crush_at(p2);
        let (amp, wash) = if self.flat() { (0.0, 0.0) } else { ((0.5 * self.board - self.liner - 0.5 * self.medium) * (1.0 - 0.7 * cr), 0.0012 * (1.0 + 1.2 * self.decay + 3.0 * cr)) };
        let mut w = match p {
            0 => cj + 0.5 * self.board - 0.5 * self.liner - wash * 0.5 * (1.0 - fq),
            1 => cj + amp * fq,
            _ => cj - 0.5 * self.board + 0.5 * self.liner + wash * 0.5 * (1.0 + fq),
        };
        if cr > 0.0 {
            w = -0.5 * tt + (w + 0.5 * tt) * (1.0 - 0.5 * cr);
        }
        w += self.crease_at(p2);
        if k == 0 {
            w += self.front_extra(u, v);
        }
        (w, (if p == 1 { 0.5 * self.medium } else { 0.5 * self.liner }) * thin)
    }

    fn surf(&self, k: usize, side: f32, u: f32, v: f32) -> Vec3 {
        let (sd, torn) = self.sdf2(k, u, v);
        let (w, h) = self.ply(k, u, v, sd, torn);
        let (p, n) = self.frame(u, v);
        p + n * (w + side * h)
    }

    fn surf_n(&self, k: usize, side: f32, u: f32, v: f32) -> Vec3 {
        let e = 0.3 * self.g();
        let pu = self.surf(k, side, u + e, v) - self.surf(k, side, u - e, v);
        let pv = self.surf(k, side, u, v + e) - self.surf(k, side, u, v - e);
        let hint = self.frame(u, v).1 * side;
        let n = pu.cross(pv);
        if n.length_squared() > 1e-20 {
            let n = n.normalize();
            if n.dot(hint) < 0.0 {
                -n
            } else {
                n
            }
        } else {
            hint
        }
    }

    fn pos_w(&self, u: f32, v: f32, w: f32) -> Vec3 {
        let (p, n) = self.frame(u, v);
        p + n * w
    }

    fn mat_of(&self, k: usize) -> f32 {
        if self.liner_only {
            self.mats[0]
        } else if k % 3 == 1 {
            M_MEDIUM
        } else if k == 0 {
            self.mats[0]
        } else if k + 1 == self.kc() {
            self.mats[1]
        } else {
            M_OUTER
        }
    }
}

struct Grid {
    g: f32,
    nu: usize,
    nv: usize,
}

impl Grid {
    fn uv(&self, i: usize, j: usize) -> Vec2 {
        Vec2::new((i as f32 - 1.0) * self.g, (j as f32 - 1.0) * self.g)
    }
}

type Sd = ([f32; KMAX], [f32; KMAX]);

/// One face pass's vertices (keyed grid nodes and edge crossings) and triangles; normals are taken in parallel at the
/// end and every triangle is wound to its vertex normals.
struct Emit<'a> {
    b: &'a Board,
    k: usize,
    side: f32,
    mat: f32,
    base: usize,
    map: HashMap<u64, u32>,
    uvs: Vec<Vec2>,
    tris: Vec<[u32; 3]>,
}

impl<'a> Emit<'a> {
    fn new(b: &'a Board, md: &MeshData, k: usize, side: f32) -> Self {
        Emit { b, k, side, mat: b.mat_of(k), base: md.pos.len(), map: HashMap::new(), uvs: Vec::new(), tris: Vec::new() }
    }

    fn vert(&mut self, md: &mut MeshData, key: u64, uv: Vec2, pos: Option<Vec3>) -> u32 {
        if let Some(&i) = self.map.get(&key) {
            return i;
        }
        let p = pos.unwrap_or_else(|| self.b.surf(self.k, self.side, uv.x, uv.y));
        let i = push_v(md, p, Vec3::Y, uv, self.mat, self.b.decay);
        self.uvs.push(uv);
        self.map.insert(key, i);
        i
    }

    fn finish(self, md: &mut MeshData) {
        let (b, k, side, uvs) = (self.b, self.k, self.side, &self.uvs);
        let nr: Vec<Vec3> = par_map(uvs.len(), |i| b.surf_n(k, side, uvs[i].x, uvs[i].y));
        for (i, n) in nr.iter().enumerate() {
            md.nrm[self.base + i] = n.to_array();
        }
        for t in &self.tris {
            tri(md, t[0], t[1], t[2]);
        }
    }
}

/// One face (side +1 front, -1 back) of ply k: contour cells by marching squares, flat interior cells merged into runs
/// along the flute lines (zippered against every node a neighbour uses: no T-junctions). Contour segments (material
/// on their left) go to `segs` once per cell.
#[allow(clippy::too_many_arguments)]
fn face(b: &Board, md: &mut MeshData, gr: &Grid, k: usize, side: f32, fr: &[(Vec3, Vec3)], st: &[Sd], wh: &[(f32, f32)], vis: &[bool], segs: &mut Vec<(Vec2, Vec2)>, seen: &mut HashSet<usize>) {
    let (nu, nv) = (gr.nu, gr.nv);
    let (cu, cv) = (nu - 1, nv - 1);
    let node = |i: usize, j: usize| j * nu + i;
    let sdk = |id: usize| st[id].0[k];
    let mg = 0.009 + 0.5 * gr.g;
    let cls: Vec<u8> = (0..cu * cv)
        .map(|c| {
            let (i, j) = (c % cu, c / cu);
            let cs = [node(i, j), node(i + 1, j), node(i + 1, j + 1), node(i, j + 1)];
            if cs.iter().all(|&q| sdk(q) > 0.0) || !cs.iter().any(|&q| vis[q]) {
                0
            } else if cs.iter().all(|&q| sdk(q) < -(if st[q].1[k] > 0.05 { mg } else { 0.3 * gr.g }) && vis[q]) {
                2
            } else {
                1
            }
        })
        .collect();
    if cls.iter().all(|&c| c == 0) {
        return;
    }
    let posn = |id: usize| -> Vec3 {
        let (p, n) = fr[id];
        let (w, h) = wh[id];
        p + n * (w + side * h)
    };
    let along_v = b.flv[b.bj(k)];
    let (ns, nl) = if along_v { (cu, cv) } else { (cv, cu) };
    let cid = |s: usize, t: usize| if along_v { t * cu + s } else { s * cu + t };
    let nid = |ln: usize, t: usize| if along_v { node(ln, t) } else { node(t, ln) };
    let eps2 = b.eps() * b.eps();
    let flat_ok = |s: usize, t0: usize, t1: usize| -> bool {
        [s, s + 1].iter().all(|&ln| {
            let (a, z) = (posn(nid(ln, t0)), posn(nid(ln, t1)));
            (t0 + 1..t1).all(|t| posn(nid(ln, t)).distance_squared(a.lerp(z, (t - t0) as f32 / (t1 - t0) as f32)) <= eps2)
        })
    };
    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
    let mut in_run = vec![false; cu * cv];
    for s in 0..ns {
        let mut t = 0;
        while t < nl {
            if cls[cid(s, t)] != 2 {
                t += 1;
                continue;
            }
            let t0 = t;
            let mut t1 = t + 1;
            while t1 < nl && cls[cid(s, t1)] == 2 && t1 - t0 < b.maxrun && flat_ok(s, t0, t1 + 1) {
                t1 += 1;
            }
            if t1 - t0 >= 2 {
                runs.push((s, t0, t1));
                for tt in t0..t1 {
                    in_run[cid(s, tt)] = true;
                }
            }
            t = t1;
        }
    }
    let mut used = vec![false; nu * nv];
    for c in 0..cu * cv {
        if cls[c] == 0 || in_run[c] {
            continue;
        }
        let (i, j) = (c % cu, c / cu);
        for q in [node(i, j), node(i + 1, j), node(i + 1, j + 1), node(i, j + 1)] {
            used[q] = true;
        }
    }
    for &(s, t0, t1) in &runs {
        for ln in [s, s + 1] {
            used[nid(ln, t0)] = true;
            used[nid(ln, t1)] = true;
        }
    }
    let uvn = |id: usize| gr.uv(id % nu, id / nu);
    let mut em = Emit::new(b, md, k, side);
    for c in 0..cu * cv {
        if cls[c] == 0 || in_run[c] {
            continue;
        }
        let (i, j) = (c % cu, c / cu);
        let cs = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
        let s4 = cs.map(|(a, bq)| sdk(node(a, bq)));
        let mut poly: Vec<(Vec2, u32, bool)> = Vec::with_capacity(6);
        for e in 0..4 {
            let (a, bq) = (cs[e], cs[(e + 1) % 4]);
            let (sa, sb) = (s4[e], s4[(e + 1) % 4]);
            if sa <= 0.0 {
                let id = node(a.0, a.1);
                let vi = em.vert(md, id as u64, uvn(id), Some(posn(id)));
                poly.push((uvn(id), vi, false));
            }
            if (sa <= 0.0) != (sb <= 0.0) {
                let t = sa / (sa - sb);
                let (ua, ub) = (gr.uv(a.0, a.1), gr.uv(bq.0, bq.1));
                let uv = ua + (ub - ua) * t;
                let (lo, dir) = if a.1 == bq.1 { (node(a.0.min(bq.0), a.1), 0u64) } else { (node(a.0, a.1.min(bq.1)), 1u64) };
                let vi = em.vert(md, (1u64 << 40) | ((lo as u64) << 1) | dir, uv, None);
                poly.push((uv, vi, true));
            }
        }
        if poly.len() < 3 {
            continue;
        }
        for q in 1..poly.len() - 1 {
            em.tris.push([poly[0].1, poly[q].1, poly[q + 1].1]);
        }
        if seen.insert(c) {
            for q in 0..poly.len() {
                let (p0, p1) = (poly[q], poly[(q + 1) % poly.len()]);
                if p0.2 && p1.2 {
                    segs.push((p0.0, p1.0));
                }
            }
        }
    }
    for &(s, t0, t1) in &runs {
        let chain = |ln: usize| -> Vec<usize> { (t0..=t1).filter(|&t| t == t0 || t == t1 || used[nid(ln, t)]).collect() };
        let (lc, rc) = (chain(s), chain(s + 1));
        let lv: Vec<u32> = lc
            .iter()
            .map(|&t| {
                let id = nid(s, t);
                em.vert(md, id as u64, uvn(id), Some(posn(id)))
            })
            .collect();
        let rv: Vec<u32> = rc
            .iter()
            .map(|&t| {
                let id = nid(s + 1, t);
                em.vert(md, id as u64, uvn(id), Some(posn(id)))
            })
            .collect();
        let (mut a, mut z) = (0usize, 0usize);
        while a + 1 < lv.len() || z + 1 < rv.len() {
            let left = if a + 1 >= lv.len() {
                false
            } else if z + 1 >= rv.len() {
                true
            } else {
                lc[a + 1] <= rc[z + 1]
            };
            if left {
                em.tris.push([lv[a], lv[a + 1], rv[z]]);
                a += 1;
            } else {
                em.tris.push([lv[a], rv[z + 1], rv[z]]);
                z += 1;
            }
        }
    }
    em.finish(md);
}

/// The ply's edge faces along its contour (its real thickness, thinned on tears; none on a hinge).
fn strips(b: &Board, md: &mut MeshData, k: usize, segs: &[(Vec2, Vec2)]) {
    let mat = b.mat_of(k);
    for &(a, c) in segs {
        let d = c - a;
        if d.length_squared() < 1e-12 {
            continue;
        }
        let m = (a + c) * 0.5;
        let (_, torn) = b.sdf2(k, m.x, m.y);
        if torn < -0.5 {
            continue;
        }
        let o = Vec2::new(d.y, -d.x).normalize();
        let at = |p: Vec2| -> (Vec3, Vec3) {
            let (_, t) = b.sdf2(k, p.x, p.y);
            let (w, h) = b.ply(k, p.x, p.y, 0.0, t);
            let h = h * if b.detail > 0.99 { 1.0 } else { 0.85 };
            (b.pos_w(p.x, p.y, w + h), b.pos_w(p.x, p.y, w - h))
        };
        let ((fa, ba), (fc, bc)) = (at(a), at(c));
        let mid = |p: Vec2| -> Vec3 { b.pos_w(p.x, p.y, b.ply(k, p.x, p.y, 0.0, torn).0) };
        let n = (mid(m + o * 0.002) - mid(m)).normalize_or_zero();
        let n = if n == Vec3::ZERO { Vec3::Y } else { n };
        let q = [push_v(md, ba, n, a, mat, b.decay), push_v(md, bc, n, c, mat, b.decay), push_v(md, fc, n, c, mat, b.decay), push_v(md, fa, n, a, mat, b.decay)];
        quad_facing(md, q, n);
    }
}

/// Fibre strands combed out of the torn contour (tapered 3-sided tubes, each its own reach, lean and curl); LOD0 only.
fn fibres(b: &Board, md: &mut MeshData, k: usize, segs: &[(Vec2, Vec2)]) {
    let med = !b.liner_only && k % 3 == 1;
    let deep = if k >= 3 { 1.6 } else { 1.0 };
    let (spacing, len, rad) = if med { (3.3 * b.fsp * deep, (0.004, 0.012), 0.0009) } else { (b.fsp * deep, (0.005, 0.024), 0.0011) };
    let sd = b.seed ^ 0xF1B3 ^ ((k as u32) << 20);
    let (mut acc, mut i) = (0.0f32, 0u32);
    let mut next = spacing * (0.5 + rnd(sd, 0));
    for &(a, c) in segs {
        let d = c - a;
        let l = d.length();
        if l < 1e-6 {
            continue;
        }
        if next < acc {
            next = acc + spacing * 0.5;
        }
        while acc + l >= next {
            let p = a + d * ((next - acc) / l);
            i += 1;
            next += spacing * (0.5 + rnd(sd, i));
            if b.sdf2(k, p.x, p.y).1 > 0.5 {
                fibre(b, md, k, p, Vec2::new(d.y, -d.x) / l, sd, i, len, rad);
            }
        }
        acc += l;
    }
}

#[allow(clippy::too_many_arguments)]
fn fibre(b: &Board, md: &mut MeshData, k: usize, p: Vec2, out: Vec2, sd: u32, i: u32, len: (f32, f32), rad: f32) {
    let r = |j: u32| rnd(sd ^ 0x9E37, i * 8 + j);
    let torn = b.sdf2(k, p.x, p.y).1;
    let (w, _) = b.ply(k, p.x, p.y, 0.0, torn);
    let (_, n3) = b.frame(p.x, p.y);
    let base = b.pos_w(p.x, p.y, w);
    let e = 0.003;
    let pu = (b.frame(p.x + e, p.y).0 - b.frame(p.x - e, p.y).0).normalize_or_zero();
    let pv = (b.frame(p.x, p.y + e).0 - b.frame(p.x, p.y - e).0).normalize_or_zero();
    let o3 = (pu * out.x + pv * out.y).normalize_or_zero();
    if o3 == Vec3::ZERO {
        return;
    }
    let ang = (r(0) - 0.5) * 1.4;
    let dir = (o3 * ang.cos() + n3.cross(o3) * ang.sin() + n3 * (r(1) - 0.5) * 0.8).normalize();
    let l = len.0 + (len.1 - len.0) * r(2) * r(2);
    let rr = rad * (0.6 + 0.8 * r(3));
    let pts = [base - dir * 0.002, base + dir * (0.5 * l) + n3 * ((r(4) - 0.5) * 0.3 * l), base + dir * l + n3 * ((r(5) - 0.5) * 0.6 * l)];
    let radii = [rr, 0.7 * rr, 0.25 * rr];
    let mut rings: Vec<[u32; 3]> = Vec::with_capacity(3);
    for (ii, &c) in pts.iter().enumerate() {
        let tg = if ii + 1 < pts.len() { pts[ii + 1] - c } else { c - pts[ii - 1] }.normalize_or_zero();
        let b1 = tg.cross(n3).normalize_or_zero();
        let b1 = if b1 == Vec3::ZERO { tg.any_orthonormal_vector() } else { b1 };
        let b2 = tg.cross(b1);
        let mut ring = [0u32; 3];
        for (s, slot) in ring.iter_mut().enumerate() {
            let th = s as f32 * TAU / 3.0;
            let rd = b1 * th.cos() + b2 * th.sin();
            *slot = push_v(md, c + rd * radii[ii], rd, p, M_FIBRE, b.decay);
        }
        rings.push(ring);
    }
    for ii in 0..2 {
        for s in 0..3 {
            let (a0, a1, b0, b1) = (rings[ii][s], rings[ii][(s + 1) % 3], rings[ii + 1][s], rings[ii + 1][(s + 1) % 3]);
            md.idx.extend([a0, a1, b1, a0, b1, b0]);
        }
    }
    let tg = (pts[2] - pts[1]).normalize_or_zero();
    let tip = push_v(md, pts[2] + tg * (2.0 * rr), tg, p, M_FIBRE, b.decay);
    for s in 0..3 {
        md.idx.extend([rings[2][s], rings[2][(s + 1) % 3], tip]);
    }
}

/// Gummed kraft tape (20 mm real) over the factory-cut top: down the front, over the edge, down the back; its front
/// end has peeled off in a curl (decay peels more).
fn tape(b: &Board, md: &mut MeshData, tu: f32) {
    let (hw, th, nj) = (0.1f32, 0.0012f32, 7usize);
    let top = b.h - 0.0015;
    let (v0, peel) = (top - 0.30, 0.06 + 0.10 * b.decay);
    let kb = b.kc() - 1;
    let tt = b.nb as f32 * b.board;
    let mut grid: Vec<Vec<Vec3>> = Vec::new();
    for j in 0..nj {
        let u = tu + hw * (2.0 * j as f32 / (nj - 1) as f32 - 1.0);
        let mut col = Vec::new();
        let off = |k: usize, side: f32, v: f32| b.surf(k, side, u, v) + b.surf_n(k, side, u, v) * (0.5 * th + 0.0004);
        let hinge = off(0, 1.0, v0 + peel);
        let hn = b.surf_n(0, 1.0, u, v0 + peel);
        let kappa = 2.2 / peel;
        for k in 0..10 {
            let s = peel * (1.0 - k as f32 / 10.0);
            let a = kappa * s;
            col.push(hinge - Vec3::Y * (a.sin() / kappa) + hn * ((1.0 - a.cos()) / kappa));
        }
        for k in 0..=24 {
            col.push(off(0, 1.0, v0 + peel + (top - v0 - peel) * k as f32 / 24.0));
        }
        let ra = 0.5 * tt + 0.5 * th + 0.0004;
        for k in 1..12 {
            let f = PI * k as f32 / 12.0;
            col.push(b.pos_w(u, top + ra * f.sin() * 0.6, ra * f.cos()));
        }
        for k in 0..=14 {
            col.push(off(kb, -1.0, top - 0.2 * k as f32 / 14.0));
        }
        grid.push(col);
    }
    let nk = grid[0].len();
    let centre = |j: usize, k: usize| -> Vec3 {
        let u = tu + hw * (2.0 * j as f32 / (nj - 1) as f32 - 1.0);
        b.pos_w(u, grid[j][k].y.clamp(0.0, b.h), 0.0)
    };
    let mut nrm = vec![vec![Vec3::Y; nk]; nj];
    for j in 0..nj {
        for k in 0..nk {
            let du = grid[(j + 1).min(nj - 1)][k] - grid[j.saturating_sub(1)][k];
            let dk = grid[j][(k + 1).min(nk - 1)] - grid[j][k.saturating_sub(1)];
            let mut n = du.cross(dk).normalize_or_zero();
            if n.dot(grid[j][k] - centre(j, k)) < 0.0 {
                n = -n;
            }
            nrm[j][k] = if n == Vec3::ZERO { Vec3::Y } else { n };
        }
    }
    let uvp = |j: usize, k: usize| Vec2::new(tu + hw * (2.0 * j as f32 / (nj - 1) as f32 - 1.0), k as f32 * 0.012);
    let mut outer = vec![vec![0u32; nk]; nj];
    let mut inner = vec![vec![0u32; nk]; nj];
    for j in 0..nj {
        for k in 0..nk {
            outer[j][k] = push_v(md, grid[j][k] + nrm[j][k] * (0.5 * th), nrm[j][k], uvp(j, k), M_TAPE, b.decay);
            inner[j][k] = push_v(md, grid[j][k] - nrm[j][k] * (0.5 * th), -nrm[j][k], uvp(j, k), M_TAPE, b.decay);
        }
    }
    for j in 0..nj - 1 {
        for k in 0..nk - 1 {
            let n = nrm[j][k] + nrm[j + 1][k + 1];
            quad_facing(md, [outer[j][k], outer[j + 1][k], outer[j + 1][k + 1], outer[j][k + 1]], n);
            quad_facing(md, [inner[j][k], inner[j + 1][k], inner[j + 1][k + 1], inner[j][k + 1]], -n);
        }
    }
    for k in 0..nk - 1 {
        for (j, jn) in [(0usize, 1usize), (nj - 1, nj - 2)] {
            let out = (grid[j][k] - grid[jn][k]).normalize_or_zero();
            let q = [
                push_v(md, grid[j][k] + nrm[j][k] * (0.5 * th), out, uvp(j, k), M_TAPE, b.decay),
                push_v(md, grid[j][k + 1] + nrm[j][k + 1] * (0.5 * th), out, uvp(j, k + 1), M_TAPE, b.decay),
                push_v(md, grid[j][k + 1] - nrm[j][k + 1] * (0.5 * th), out, uvp(j, k + 1), M_TAPE, b.decay),
                push_v(md, grid[j][k] - nrm[j][k] * (0.5 * th), out, uvp(j, k), M_TAPE, b.decay),
            ];
            quad_facing(md, q, out);
        }
    }
    for j in 0..nj - 1 {
        for (k, kn) in [(0usize, 1usize), (nk - 1, nk - 2)] {
            let out = (grid[j][k] - grid[j][kn]).normalize_or_zero();
            let q = [
                push_v(md, grid[j][k] + nrm[j][k] * (0.5 * th), out, uvp(j, k), M_TAPE, b.decay),
                push_v(md, grid[j + 1][k] + nrm[j + 1][k] * (0.5 * th), out, uvp(j + 1, k), M_TAPE, b.decay),
                push_v(md, grid[j + 1][k] - nrm[j + 1][k] * (0.5 * th), out, uvp(j + 1, k), M_TAPE, b.decay),
                push_v(md, grid[j][k] - nrm[j][k] * (0.5 * th), out, uvp(j, k), M_TAPE, b.decay),
            ];
            quad_facing(md, q, out);
        }
    }
}

/// Every visible ply face, edge strip and fibre of a board stack (plus its tape).
fn mesh_board(b: &Board, md: &mut MeshData) {
    let g = b.g();
    let nu = ((b.w + 2.0 * g) / g).ceil() as usize + 2;
    let nv = ((b.h + 2.0 * g) / g).ceil() as usize + 2;
    let gr = Grid { g, nu, nv };
    let kc = b.kc().min(KMAX);
    let n = nu * nv;
    // interior faces reach BAND under a torn opening, 2 cm under a cut edge; lower LODs stay inside LOD0's band
    let band = |t: f32| -> f32 {
        let b0 = if t > 0.5 { BAND } else { 0.006 };
        if b.detail > 0.99 {
            b0
        } else {
            (b0 - 2.0 * g - b.shrink()).max(0.012)
        }
    };
    let fr: Vec<(Vec3, Vec3)> = par_map(n, |id| {
        let p = gr.uv(id % nu, id / nu);
        b.frame(p.x, p.y)
    });
    let st: Vec<Sd> = par_map(n, |id| {
        let p = gr.uv(id % nu, id / nu);
        let mut a: Sd = ([1.0; KMAX], [0.0; KMAX]);
        for k in 0..kc {
            let (s, t) = b.sdf2(k, p.x, p.y);
            a.0[k] = s;
            a.1[k] = t;
        }
        a
    });
    for k in 0..kc {
        let wh: Vec<(f32, f32)> = par_map(n, |id| {
            if st[id].0[k] > 0.03 {
                return (0.0, 0.0);
            }
            let p = gr.uv(id % nu, id / nu);
            b.ply(k, p.x, p.y, st[id].0[k], st[id].1[k])
        });
        let mut segs = Vec::new();
        let mut seen = HashSet::new();
        for side in [1.0f32, -1.0] {
            let nbk = if side > 0.0 { k.checked_sub(1) } else if k + 1 < kc { Some(k + 1) } else { None };
            let vis: Vec<bool> = (0..n)
                .map(|id| {
                    let p = gr.uv(id % nu, id / nu);
                    nbk.map_or(true, |m| st[id].0[m] > -band(st[id].1[m])) && b.seal.as_ref().map_or(true, |s| s.shows(k, side, p))
                })
                .collect();
            face(b, md, &gr, k, side, &fr, &st, &wh, &vis, &mut segs, &mut seen);
        }
        strips(b, md, k, &segs);
        if b.wants_fibres() {
            fibres(b, md, k, &segs);
        }
    }
    if let Some(tu) = b.tape {
        tape(b, md, tu);
    }
}

fn append(md: &mut MeshData, m: MeshData) {
    let o = md.pos.len() as u32;
    md.pos.extend(m.pos);
    md.nrm.extend(m.nrm);
    md.col.extend(m.col);
    md.uv0.extend(m.uv0);
    md.uv1.extend(m.uv1);
    md.idx.extend(m.idx.iter().map(|i| i + o));
}

/// A random star polygon (counter-clockwise in (u, v)) stretched along the flute lines: ra across, rl along them.
fn make_poly(seed: u32, c: Vec2, ra: f32, rl: f32, flv: bool, n: u32) -> Vec<Vec2> {
    let (rx, ry) = if flv { (ra, rl) } else { (rl, ra) };
    (0..n)
        .map(|i| {
            let th = TAU * (i as f32 + 0.3 * srnd(seed, i)) / n as f32;
            c + Vec2::new(th.cos() * rx, th.sin() * ry) * (0.74 + 0.48 * rnd(seed ^ 0x77, i))
        })
        .collect()
}

/// the edge with the highest midpoint (a flap hangs from it)
fn top_edge(vs: &[Vec2]) -> usize {
    let m = |i: usize| vs[i].y + vs[(i + 1) % vs.len()].y;
    (0..vs.len()).max_by(|&a, &b| m(a).total_cmp(&m(b))).unwrap_or(0)
}

/// How decay carves a board (counts at decay 1).
struct Carve {
    holes: u32,
    r: (f32, f32),
    v: (f32, f32),
    u: Vec<(f32, f32)>,
    plies: usize,
    cracks: u32,
    peels: u32,
    bubbles: u32,
    base_crush: bool,
    flaps: u32,
    liner_flap: bool,
    step: f32,
    /// explicit breaches (centre, radius at decay 1) instead of the seeded ones
    fixed: Vec<(Vec2, f32)>,
}

/// A flap to build after its board: the polygon it tore from, the hinge edge, liner-only or the whole front board.
struct FlapPlan {
    vs: Vec<Vec2>,
    edge: usize,
    liner: bool,
    phi: f32,
    seed: u32,
}

/// Carve the designed mass of `b` by its decay: breaches (a board flap on the first), tears out of them, peel zones
/// (a liner flap on the first), a scuff, blisters, a crushed base and an impact crush round the first breach.
fn carve(b: &mut Board, cv: &Carve) -> Vec<FlapPlan> {
    let (d, seed, w, h) = (b.decay, b.seed, b.w, b.h);
    let mut plans = Vec::new();
    if d <= 0.05 || cv.u.is_empty() {
        return plans;
    }
    let flv = b.flv[0];
    let fl = if flv { Vec2::Y } else { Vec2::X };
    let hs = (h / 2.0).clamp(0.5, 1.4);
    let mut placed: Vec<(Vec2, f32)> = Vec::new();
    let nh = if cv.fixed.is_empty() { ((cv.holes as f32) * d).ceil() as u32 } else { cv.fixed.len() as u32 };
    for i in 0..nh {
        let s = seed ^ (0xB0 + i * 977);
        let mut r = (cv.r.0 + (cv.r.1 - cv.r.0) * rnd(s, 1)) * (0.55 + 0.45 * d);
        let mut at = None;
        if let Some(&(c, r0)) = cv.fixed.get(i as usize) {
            (at, r) = (Some(c), r0 * (0.55 + 0.45 * d));
        }
        for t in 0..12u32 {
            if at.is_some() {
                break;
            }
            let (u0, u1) = cv.u[((i + t) as usize) % cv.u.len()];
            let c = Vec2::new(u0 + (u1 - u0) * rnd(s, 10 + t), cv.v.0 + (cv.v.1 - cv.v.0) * rnd(s, 30 + t));
            if placed.iter().all(|(pc, pr)| pc.distance(c) > pr + r + 0.12) {
                at = Some(c);
                break;
            }
        }
        let Some(c) = at else { continue };
        placed.push((c, r * 1.3));
        let vs = make_poly(s, c, r, r * (1.25 + 0.35 * rnd(s, 2)), flv, 8);
        let hinge = (i < cv.flaps && d > 0.4).then(|| top_edge(&vs));
        let o_out = 0.03 + 0.03 * rnd(s, 3);
        let rr = vs.iter().map(|q| q.distance(c)).fold(0.0, f32::max) + o_out * 1.4 + 0.06;
        b.holes.push(Hole { c, rr, vs: vs.clone(), seed: s, o_out, o_med: 0.012, step: cv.step, plies: cv.plies, hinge });
        if let Some(e) = hinge {
            plans.push(FlapPlan { vs: vs.clone(), edge: e, liner: false, phi: 0.55 + 0.3 * rnd(s, 4), seed: s ^ 0xF1 });
        }
        // big ragged tears out of the breach: mostly straight splits along the flutes, some stepped across them
        if d > 0.3 {
            let nc = (1 + ((cv.cracks as f32) * d * rnd(s, 5)).round() as u32).min(2);
            for ci in 0..nc {
                let v0 = vs[((rnd(s, 40 + ci) * vs.len() as f32) as usize).min(vs.len() - 1)];
                let rad = (v0 - c).normalize_or_zero();
                let sg = if rad.dot(fl) >= 0.0 { 1.0 } else { -1.0 };
                let dir = if rnd(s, 50 + ci) < 0.7 { (fl * sg * 2.0 + rad).normalize() } else { (rad + fl.perp() * 0.3 * srnd(s, 55 + ci)).normalize() };
                let len = (0.12 + 0.32 * rnd(s, 60 + ci)) * d * hs;
                let pp = dir.perp() * (0.03 * srnd(s, 70 + ci));
                let pts = [v0 - dir * 0.03, v0 + dir * (0.5 * len) + pp, v0 + dir * len + pp * 0.4];
                b.cracks.push(Crack { pts, c: (pts[0] + pts[2]) * 0.5, rr: 0.5 * len + 0.08, w0: 0.016 + 0.014 * rnd(s, 80 + ci), seed: s ^ (0xC0 + ci), plies: cv.plies.min(3) });
            }
        }
        // the outer liner peeled off round it, baring the flutes
        if d > 0.25 && i < cv.peels {
            let ang = 0.5 * PI + 1.2 * srnd(s, 90);
            let pc = c + Vec2::new(ang.cos(), ang.sin()) * r * (0.9 + 0.4 * rnd(s, 91));
            let pr = r * (1.0 + 0.5 * rnd(s, 92)) * (0.6 + 0.4 * d);
            let pvs = make_poly(s ^ 0x9E, pc, pr, pr * 1.5, flv, 8);
            let liner = cv.liner_flap && i == 0 && d > 0.55;
            let hinge = liner.then(|| top_edge(&pvs));
            let rr = pvs.iter().map(|q| q.distance(pc)).fold(0.0, f32::max) + 0.05;
            b.peels.push(Peel { c: pc, rr, vs: pvs.clone(), seed: s ^ 0x9E, hinge });
            if let Some(e) = hinge {
                plans.push(FlapPlan { vs: pvs, edge: e, liner: true, phi: 0.35 + 0.3 * rnd(s, 93), seed: s ^ 0xF2 });
            }
        }
    }
    // a scuff where the liner tore off on its own
    if d > 0.6 {
        let s = seed ^ 0x5C0F;
        for t in 0..8u32 {
            let (u0, u1) = cv.u[t as usize % cv.u.len()];
            let c = Vec2::new(u0 + (u1 - u0) * rnd(s, t), h * (0.35 + 0.4 * rnd(s, 20 + t)));
            let r = (0.1 + 0.08 * rnd(s, 40)) * hs;
            if placed.iter().all(|(pc, pr)| pc.distance(c) > pr + r + 0.05) {
                let vs = make_poly(s, c, r, r * 1.7, flv, 8);
                let rr = vs.iter().map(|q| q.distance(c)).fold(0.0, f32::max) + 0.05;
                b.peels.push(Peel { c, rr, vs, seed: s, hinge: None });
                placed.push((c, r));
                break;
            }
        }
    }
    // delamination blisters, the first burst open along the flutes
    for i in 0..((cv.bubbles as f32) * d).round() as u32 {
        let s = seed ^ (0xBB00 + i * 131);
        let r = 0.05 + 0.07 * rnd(s, 1);
        let (u0, u1) = cv.u[i as usize % cv.u.len()];
        let c = Vec2::new(u0 + (u1 - u0) * rnd(s, 2), h * (0.25 + 0.5 * rnd(s, 3)));
        if placed.iter().any(|(pc, pr)| pc.distance(c) < pr + r + 0.08) {
            continue;
        }
        b.bubbles.push(Bubble { c, r, h: (0.006 + 0.008 * rnd(s, 4)) * d, burst: i == 0 && d > 0.5, seed: s });
    }
    // the base buckled under the wet weight: pressed plies and near-level creases
    if cv.base_crush && d > 0.3 {
        let s = seed ^ 0xC2;
        let creases = (0..5u32)
            .map(|i| {
                let (v, u0, l) = (0.03 + 0.12 * rnd(s, i), w * 0.8 * rnd(s, 10 + i), 0.25 + 0.5 * rnd(s, 20 + i));
                (Vec2::new(u0, v), Vec2::new((u0 + l).min(w), v + 0.06 * srnd(s, 30 + i)), (0.004 + 0.006 * rnd(s, 40 + i)) * d, 0.012 + 0.01 * rnd(s, 50 + i))
            })
            .collect();
        b.crush.push(Crush { c: Vec2::new(0.5 * w, 0.0), r: Vec2::new(0.75 * w, 0.17 + 0.06 * rnd(s, 60)), k: 0.85 * d, seed: s, creases });
    }
    // the board round the first breach caved in under the blow: dished, flutes collapsed, radial creases
    if d > 0.5 {
        if let Some(&(c, r)) = placed.first() {
            let s = seed ^ 0xC3;
            let creases = (0..6u32)
                .map(|i| {
                    let a = TAU * (i as f32 + 0.4 * srnd(s, i)) / 6.0;
                    let dir = Vec2::new(a.cos(), a.sin());
                    (c + dir * r * 0.85, c + dir * r * (1.3 + 0.5 * rnd(s, 10 + i)), (0.004 + 0.005 * rnd(s, 20 + i)) * d, 0.012 + 0.008 * rnd(s, 30 + i))
                })
                .collect();
            b.crush.push(Crush { c, r: Vec2::splat(r * 1.5), k: 0.75 * d, seed: s, creases });
        }
    }
    plans
}

/// A flap still hinged on `fp`'s edge: the whole front board (three plies) or a peeled liner, folded out from the
/// wall about the hinge, then hanging and curling under its own weight (a sampled lattice carrier).
fn flap_board(wb: &Board, fp: &FlapPlan) -> Board {
    let n = fp.vs.len();
    let (a, z) = (fp.vs[fp.edge], fp.vs[(fp.edge + 1) % n]);
    let full = a.distance(z).max(0.02);
    let eh = (z - a) / full;
    let inn = eh.perp();
    let (i0, alen) = (0.06 * full, 0.88 * full);
    let cen = fp.vs.iter().copied().sum::<Vec2>() / n as f32;
    let depth = ((cen - a).dot(inn) * 1.55).clamp(0.12, 1.2);
    let slen = depth * if fp.liner { 0.95 } else { 0.8 };
    let (sa, ss) = (0.008f32, 0.005f32);
    let na = (alen / sa).ceil() as usize + 5;
    let ns = (slen / ss).ceil() as usize + 12;
    let a0 = -2.0 * sa;
    let tt = wb.nb as f32 * wb.board;
    let woff = if fp.liner { 0.5 * tt - 0.5 * wb.liner } else { 0.5 * tt - 0.5 * wb.board };
    let grav = if fp.liner { 3.0 } else { 1.2 };
    let mut pp = vec![Vec3::ZERO; na * ns];
    let mut nn = vec![Vec3::Y; na * ns];
    for ia in 0..na {
        let aa = a0 + ia as f32 * sa;
        let uv = a + eh * (i0 + aa);
        let (hp, hn) = wb.frame(uv.x, uv.y);
        let d0 = (wb.frame(uv.x + inn.x * 0.01, uv.y + inn.y * 0.01).0 - hp).normalize_or_zero();
        let n0 = (hn - d0 * hn.dot(d0)).normalize_or_zero();
        let pk = fp.phi * (1.0 + 0.35 * n1(fp.seed ^ 0xF0, aa / 0.16));
        let ce = 0.5 + 0.5 * n1(fp.seed ^ 0xF3, aa / 0.1);
        let mut pos = hp + hn * woff;
        for is in 0..ns {
            let s = is as f32 * ss;
            let ph = pk * smooth(0.0, 0.05, s) + 0.8 * ce * smooth(slen - 0.12, slen, s);
            let d = d0 * ph.cos() + n0 * ph.sin();
            let nr = n0 * ph.cos() - d0 * ph.sin();
            let d2 = (d - Vec3::Y * (grav * s)).normalize_or_zero();
            pp[is * na + ia] = pos;
            nn[is * na + ia] = (nr - d2 * nr.dot(d2)).normalize_or_zero();
            pos += d2 * ss;
        }
    }
    let fl = if wb.flv[0] { Vec2::Y } else { Vec2::X };
    let mut b = Board::new(Carrier::Lattice { a0, st: Vec2::new(sa, ss), na, ns, p: pp, n: nn }, fp.seed, wb.decay, alen, slen + 0.03, wb.detail);
    b.liner_only = fp.liner;
    b.flv[0] = eh.dot(fl).abs() < 0.7;
    b.top = Top::Flap { len: slen };
    b.ends = [1.0, 1.0];
    b.taper = 0.1;
    b.hinge = true;
    (b.fsp, b.gdiv) = (wb.fsp, wb.gdiv);
    b.mats = [wb.mats[0], if fp.liner { wb.mats[0] } else { M_OUTER }];
    b
}

/// A board and its flaps, meshed.
fn mesh_with_flaps(b: &Board, plans: &[FlapPlan], md: &mut MeshData) {
    mesh_board(b, md);
    for fp in plans {
        mesh_board(&flap_board(b, fp), md);
    }
}

fn slab_board(s: &Slab, seed: u32, decay: f32, detail: f32) -> (Board, Vec<FlapPlan>) {
    let path = if s.path.len() >= 2 { Path::folded(&s.path, 0.5 * s.boards.clamp(1, 4) as f32 * s.board + 0.02) } else { Path::arc(s.width, s.bend) };
    let width = path.len();
    let mut b = Board::new(Carrier::Path(path), seed, decay, width, s.height, detail);
    (b.pitch, b.board, b.liner, b.medium) = (s.pitch, s.board, s.liner, s.medium);
    b.nb = (s.boards as usize).clamp(1, 4);
    b.flv = [s.flutes_v; 4];
    b.top = if s.crenels > 0 {
        let period = width / s.crenels as f32;
        Top::Crenel { base: s.height - (0.18 * s.height).clamp(0.06, 0.35), rag: 0.7 * decay, merlons: merlons(seed, decay, 0.5 * period, period, 0.55 * period, s.height, (0.0, width)) }
    } else {
        Top::Torn { depth: s.tear }
    };
    b.tape = if s.crenels > 0 { None } else { s.tape };
    b.warp = decay;
    b.tide = true;
    let (lo, hi) = (0.16 * width, 0.84 * width);
    let mut us = match b.tape {
        Some(t) => vec![(lo, (t - 0.4).min(hi)), ((t + 0.4).max(lo), hi)],
        None => vec![(lo, hi)],
    };
    us.retain(|r| r.1 > r.0 + 0.05);
    if us.is_empty() {
        us.push((lo, hi));
    }
    let hs = (s.height / 2.0).clamp(0.4, 1.0);
    let (tall, plies) = (s.height > 1.0, 3 * b.nb);
    let plans = carve(&mut b, &Carve { holes: s.breaches, r: (0.10 * hs, 0.24 * hs), v: (0.26 * s.height, 0.64 * s.height), u: us, plies, cracks: 3, peels: 2, bubbles: 4, base_crush: true, flaps: tall as u32, liner_flap: tall, step: 0.03, fixed: s.mask.iter().map(|m| (Vec2::new(m[0], m[1]), m[2])).collect() });
    (b, plans)
}

/// `cardboard_slab`: one designed board (see the module doc) at `decay` 0..1 and `detail` (1 = LOD0; lower detail
/// coarsens the grid, drops the fibre strands below 1 and flattens the flutes below 0.2).
pub fn slab(s: &Slab, seed: u32, decay: f32, detail: f32) -> MeshData {
    let (b, plans) = slab_board(s, seed, decay.clamp(0.0, 1.0), detail);
    let mut md = MeshData::default();
    mesh_with_flaps(&b, &plans, &mut md);
    let rot = Quat::from_rotation_y(s.yaw);
    for (p, n) in md.pos.iter_mut().zip(md.nrm.iter_mut()) {
        *p = (rot * Vec3::from(*p) + s.origin).to_array();
        *n = (rot * Vec3::from(*n)).to_array();
    }
    md
}

/// The two designed boards of the torn cardboard cliff (A01, B13): a tall bent face and a low terrace board in front
/// of it, each its own mass and seed.
pub fn cliff_slabs() -> [Slab; 2] {
    [
        Slab { width: 2.4, height: 2.0, bend: 0.22, tear: 0.18, tape: Some(0.62), breaches: 3, ..Default::default() },
        Slab { width: 1.9, height: 0.85, bend: -0.12, tear: 0.08, tape: None, breaches: 1, origin: Vec3::new(0.15, 0.0, 0.32), yaw: 0.06, ..Default::default() },
    ]
}

/// `cardboard_cliff`: the hero piece, both boards in one mesh.
pub fn cliff(seed: u32, decay: f32, detail: f32) -> MeshData {
    let mut md = MeshData::default();
    for (i, s) in cliff_slabs().iter().enumerate() {
        append(&mut md, slab(s, seed ^ (i as u32 * 0x5EED), decay, detail));
    }
    md
}

/// `cardboard_shard`: a scatter-sized piece of board (debris): torn on three sides, snapped straight on one, bent and
/// lying on the ground at a tilt; decay warps it and opens a tear along the flutes. `size` is its longest side (m).
pub fn shard(seed: u32, decay: f32, detail: f32, size: f32) -> MeshData {
    let (decay, size) = (decay.clamp(0.0, 1.0), size.clamp(0.08, 1.5));
    let (w, h) = (size * (0.75 + 0.25 * rnd(seed, 1)), size * (0.45 + 0.35 * rnd(seed, 2)));
    let mut b = Board::new(Carrier::Path(Path::arc(w, 1.2 * srnd(seed, 3) / size)), seed, decay, w, h, detail);
    b.flv = [rnd(seed, 4) < 0.5; 4];
    b.top = Top::Torn { depth: 0.3 * h };
    b.ends = [1.0, 0.5 + 0.5 * rnd(seed, 5)];
    b.warp = 0.25 * decay;
    b.tide = true;
    if decay > 0.4 {
        let c = Vec2::new(w * (0.3 + 0.4 * rnd(seed, 6)), h * (0.3 + 0.3 * rnd(seed, 7)));
        let fl = if b.flv[0] { Vec2::Y } else { Vec2::X };
        let len = 0.5 * h * decay;
        let pts = [c - fl * (0.5 * len), c + fl.perp() * 0.01, c + fl * (0.5 * len)];
        b.cracks.push(Crack { pts, c, rr: 0.5 * len + 0.05, w0: 0.012, seed: seed ^ 0xC5, plies: 3 });
    }
    let mut md = MeshData::default();
    mesh_board(&b, &mut md);
    // lay it down: its normal up, tilted by the seed, centred, the lowest point on the ground
    let rot = Quat::from_rotation_y(TAU * rnd(seed, 8)) * Quat::from_rotation_x(-0.5 * PI + 0.25 * srnd(seed, 9));
    let (mut lo, mut cx) = (f32::MAX, Vec3::ZERO);
    for p in md.pos.iter_mut() {
        let q = rot * Vec3::from(*p);
        lo = lo.min(q.y);
        cx += q;
        *p = q.to_array();
    }
    let nn = md.pos.len().max(1) as f32;
    let off = Vec3::new(cx.x / nn, lo, cx.z / nn);
    for p in md.pos.iter_mut() {
        *p = (Vec3::from(*p) - off).to_array();
    }
    for n in md.nrm.iter_mut() {
        *n = (rot * Vec3::from(*n)).to_array();
    }
    md
}

/// merlon boxes centred on `anchor` + k `period` within `span`; decay breaks some off (torn, lowered) and rags the rest
fn merlons(seed: u32, decay: f32, anchor: f32, period: f32, mw: f32, top: f32, span: (f32, f32)) -> Vec<Merlon> {
    let mut out = Vec::new();
    let k0 = ((span.0 - anchor) / period).floor() as i32 - 1;
    let k1 = ((span.1 - anchor) / period).ceil() as i32 + 1;
    for k in k0..=k1 {
        let c = anchor + k as f32 * period;
        if c < span.0 || c > span.1 {
            continue;
        }
        let s = seed ^ (0x3E0 + (k + 64) as u32 * 211);
        let hw = 0.5 * mw * (0.92 + 0.16 * rnd(s, 1));
        let broken = decay > 0.2 && rnd(s, 2) < 0.25 + 0.4 * decay;
        let (rag, drop) = if broken { (decay, decay * (0.06 + 0.26 * rnd(s, 3))) } else { (0.25 * decay * rnd(s, 4), 0.0) };
        out.push(Merlon { u0: c - hw, u1: c + hw, top: top - drop + 0.01 * srnd(s, 5), rag, seed: s });
    }
    out
}

/// The siege wall's front skin (two cross-laminated boards on a path folded at the corner, crenellated) carved by
/// decay, its flaps, the path and the length of the straight hollow run.
fn wall_front(seed: u32, decay: f32, detail: f32) -> (Board, Vec<FlapPlan>, Path, f32) {
    let tt = 2.0 * BOARD;
    let rf = 0.5 * tt + 0.02;
    let (main, ret) = (3.2f32, 1.0f32);
    let path = Path::folded(&[Vec2::ZERO, Vec2::new(main, 0.0), Vec2::new(main, -ret)], rf);
    let len = path.len();
    let corner = main - rf + 0.25 * PI * rf;
    let mut f = Board::new(Carrier::Path(path.clone()), seed, decay, len, WALL_H, detail);
    f.nb = 2;
    f.flv = [false, true, true, true];
    f.top = Top::Crenel { base: WALL_CRENEL, rag: 0.7 * decay, merlons: merlons(seed, decay, corner, 0.72, 0.42, WALL_H, (0.25, len - 0.25)) };
    f.ends = [decay, 0.0];
    f.warp = 0.8 * decay;
    f.tide = true;
    (f.fsp, f.gdiv) = (0.024, 6.0);
    let plans = carve(&mut f, &Carve { holes: 3, r: (0.24, 0.38), v: (0.75, 1.8), u: vec![(0.45, 1.05), (1.35, 1.95), (2.25, 2.85)], plies: 6, cracks: 3, peels: 2, bubbles: 4, base_crush: true, flaps: 2, liner_flap: true, step: 0.03, fixed: Vec::new() });
    (f, plans, path, main - rf - 0.01)
}

/// `cardboard_wall`: the hero siege wall (B13). A designed hollow mass: the laminated front skin, internal ribs every
/// 0.58 m, a back skin and the wall-walk cap over the core, all carved by the same breaches (the first goes right
/// through: a smaller exit hole in the back skin; the second keeps its backing).
pub fn wall(seed: u32, decay: f32, detail: f32) -> MeshData {
    let decay = decay.clamp(0.0, 1.0);
    let (mut f, plans, path, run) = wall_front(seed, decay, detail);
    let top = WALL_CRENEL - 0.02;
    // the cavity side of the front skin is sealed by the ribs, the back skin and the cap: shown near breaches only
    f.seal = Some(Seal { holes: f.holes.clone(), flv: f.flv, pitch: f.pitch, k: 5, face: (5, -1.0), u_max: run, v_max: top - 0.03, reach: 0.25 });
    let mut md = MeshData::default();
    mesh_with_flaps(&f, &plans, &mut md);
    let tt = 2.0 * BOARD;
    let cav = 0.15;
    let boff = 0.5 * tt + cav + 0.5 * BOARD;
    let mut bk = Board::new(Carrier::Path(Path::folded(&[Vec2::new(0.0, -boff), Vec2::new(run, -boff)], 0.1)), seed ^ 0xBAC, decay, run, top, detail);
    bk.top = Top::Torn { depth: 0.02 + 0.05 * decay };
    bk.ends = [0.5 * decay, 0.0];
    bk.warp = 0.4 * decay;
    (bk.fsp, bk.gdiv) = (0.024, 6.0);
    bk.seal = Some(Seal { holes: f.holes.clone(), flv: f.flv, pitch: f.pitch, k: 5, face: (0, 1.0), u_max: 1e9, v_max: 1e9, reach: 0.25 });
    if decay > 0.6 {
        if let Some(h) = f.holes.first() {
            let vs: Vec<Vec2> = h.vs.iter().map(|q| h.c + (*q - h.c) * 0.62).collect();
            bk.holes.push(Hole { c: h.c, rr: h.rr * 0.75, vs, seed: h.seed ^ 0xBACC, o_out: 0.03, o_med: 0.01, step: 0.0, plies: 3, hinge: None });
        }
    }
    mesh_board(&bk, &mut md);
    // internal ribs every 0.58 m; only the end ones and those a breach reaches are ever seen
    let mut ribs: Vec<f32> = (0..).map(|i| 0.012 + 0.58 * i as f32).take_while(|&u| u < run - 0.2).filter(|&u| u < 0.1 || f.holes.iter().any(|h| (u - h.c.x).abs() < h.rr)).collect();
    ribs.push(run - 0.012);
    for (ri, &ur) in ribs.iter().enumerate() {
        let (xz, t) = path.at(ur);
        let n = Vec3::new(-t.y, 0.0, t.x);
        let o = Vec3::new(xz.x, 0.0, xz.y) - n * (0.5 * tt);
        let mut rb = Board::new(Carrier::Plane { o, eu: -n, ev: Vec3::Y, n: Vec3::new(t.x, 0.0, t.y) }, seed ^ (0x51B + ri as u32 * 31), decay, cav, top, detail);
        rb.mats = [M_OUTER, M_OUTER];
        rb.proj = Some(Proj { holes: f.holes.clone(), flv: f.flv, pitch: f.pitch, k: 5, rib: Some(ur), cap: None, slope: 0.12 });
        mesh_board(&rb, &mut md);
    }
    let (xz0, t0) = path.at(0.0);
    let n0 = Vec3::new(-t0.y, 0.0, t0.x);
    let o = Vec3::new(xz0.x, top, xz0.y) - n0 * (0.5 * tt);
    let mut cp = Board::new(Carrier::Plane { o, eu: Vec3::new(t0.x, 0.0, t0.y), ev: -n0, n: Vec3::Y }, seed ^ 0xCA9, decay, run, cav, detail);
    cp.proj = Some(Proj { holes: f.holes.clone(), flv: f.flv, pitch: f.pitch, k: 5, rib: None, cap: Some(top - 0.04), slope: 0.1 });
    mesh_board(&cp, &mut md);
    md
}

/// The tower's skin: two laminated boards folded round four corners (outside faces out), the end a glued tab stepped
/// in behind the start (the seam mid front), crenellated with a merlon on every corner and mid side.
fn tower_front(seed: u32, decay: f32, detail: f32) -> (Board, Vec<FlapPlan>) {
    let tt = 2.0 * BOARD;
    let rf = 0.5 * tt + 0.02;
    let (sz, hm, hc, tab) = (1.6f32, 3.6f32, 3.22f32, 0.09f32);
    let path = Path::folded(&[Vec2::new(0.5 * sz, 0.0), Vec2::new(sz, 0.0), Vec2::new(sz, -sz), Vec2::new(0.0, -sz), Vec2::ZERO, Vec2::new(0.5 * sz + tab, 0.0)], rf);
    let len = path.len();
    let side = sz - 2.0 * rf + 0.5 * PI * rf;
    let c1 = 0.5 * sz - rf + 0.25 * PI * rf;
    let mut f = Board::new(Carrier::Path(path), seed, decay, len, hm, detail);
    f.nb = 2;
    f.flv = [false, true, true, true];
    f.top = Top::Crenel { base: hc, rag: 0.7 * decay, merlons: merlons(seed, decay, c1, 0.5 * side, 0.42, hm, (0.2, len - tab - 0.25)) };
    f.inset = Some((len - tab, tt + 0.003));
    f.warp = 0.6 * decay;
    f.tide = true;
    let front = c1 + 3.0 * side;
    (f.fsp, f.gdiv) = (0.024, 6.0);
    let plans = carve(&mut f, &Carve { holes: 2, r: (0.2, 0.3), v: (0.9, 2.3), u: vec![(front + 0.25, len - tab - 0.35), (c1 + 0.4, c1 + side - 0.4)], plies: 6, cracks: 3, peels: 2, bubbles: 3, base_crush: true, flaps: 1, liner_flap: true, step: 0.03, fixed: Vec::new() });
    (f, plans)
}

/// `cardboard_tower`: the hero crenellated tower (B13) with an internal floor at 1.95 m.
pub fn tower(seed: u32, decay: f32, detail: f32) -> MeshData {
    let decay = decay.clamp(0.0, 1.0);
    let (f, plans) = tower_front(seed, decay, detail);
    let mut md = MeshData::default();
    mesh_with_flaps(&f, &plans, &mut md);
    let tt = 2.0 * BOARD;
    let fw = 1.6 - 2.0 * tt - 0.008;
    let fl = Board::new(Carrier::Plane { o: Vec3::new(tt + 0.004, 1.95, -(tt + 0.004)), eu: Vec3::X, ev: -Vec3::Z, n: Vec3::Y }, seed ^ 0xF100, decay, fw, fw, detail);
    mesh_board(&fl, &mut md);
    md
}

fn marks(b: &Board, plans: &[FlapPlan], rot: Quat, org: Vec3, out: &mut Vec<(&'static str, Vec3)>) {
    let tt = 0.5 * b.nb as f32 * b.board;
    let world = |u: f32, v: f32| rot * b.pos_w(u, v, tt) + org;
    if let Some(t) = b.tape {
        out.push(("tape", world(t, b.h - 0.12)));
    }
    for h in &b.holes {
        out.push(("breach", world(h.c.x, h.c.y)));
    }
    if let Some(z) = b.peels.first() {
        out.push(("peel", world(z.c.x, z.c.y)));
    }
    for fp in plans {
        let (a, z) = (fp.vs[fp.edge], fp.vs[(fp.edge + 1) % fp.vs.len()]);
        let m = (a + z) * 0.5 + (z - a).normalize_or_zero().perp() * 0.12;
        out.push(("flap", world(m.x, m.y)));
    }
}

/// Camera landmarks of a rigid hero build (world space): the tape, breaches, a peel zone and the flaps.
pub fn landmarks_of(kind: &str, seed: u32, decay: f32) -> Vec<(&'static str, Vec3)> {
    let mut out = Vec::new();
    match kind {
        "cardboard_wall" => {
            let (b, plans, _, _) = wall_front(seed, decay, 1.0);
            marks(&b, &plans, Quat::IDENTITY, Vec3::ZERO, &mut out);
        }
        "cardboard_tower" => {
            let (b, plans) = tower_front(seed, decay, 1.0);
            marks(&b, &plans, Quat::IDENTITY, Vec3::ZERO, &mut out);
        }
        "cardboard_slab" => {
            let (b, plans) = slab_board(&Slab::default(), seed, decay, 1.0);
            marks(&b, &plans, Quat::IDENTITY, Vec3::ZERO, &mut out);
        }
        _ => {
            for (i, s) in cliff_slabs().iter().enumerate() {
                let (b, plans) = slab_board(s, seed ^ (i as u32 * 0x5EED), decay, 1.0);
                marks(&b, &plans, Quat::from_rotation_y(s.yaw), s.origin, &mut out);
            }
        }
    }
    out
}

/// Camera landmarks of a cliff build (world space).
pub fn landmarks(seed: u32, decay: f32) -> Vec<(&'static str, Vec3)> {
    landmarks_of("cardboard_cliff", seed, decay)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(md: &MeshData) -> u64 {
        let mut x = 1_469_598_103_934_665_603u64;
        for p in &md.pos {
            for c in p {
                x = (x ^ c.to_bits() as u64).wrapping_mul(1_099_511_628_211);
            }
        }
        for &i in &md.idx {
            x = (x ^ i as u64).wrapping_mul(1_099_511_628_211);
        }
        x
    }

    #[test]
    fn craft_rigid_slab_deterministic() {
        let (a, b) = (slab(&Slab::default(), 3, 0.6, 0.5), slab(&Slab::default(), 3, 0.6, 0.5));
        assert!(!a.idx.is_empty());
        assert_eq!(hash(&a), hash(&b));
    }

    #[test]
    fn craft_rigid_plies_and_decay() {
        let s = Slab::default();
        let (d0, d1) = (slab(&s, 7, 0.0, 1.0), slab(&s, 7, 1.0, 1.0));
        for md in [&d0, &d1] {
            assert!(md.pos.iter().flatten().all(|v| v.is_finite()));
            assert!(md.nrm.iter().all(|n| ((n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() - 1.0).abs() < 1e-3));
            for m in [M_OUTER, M_MEDIUM, M_INNER, M_FIBRE, M_TAPE] {
                assert!(md.uv1.iter().any(|u| u[0] == m), "material {m} missing");
            }
            assert!(md.idx.len() / 3 < 400_000, "{} tris", md.idx.len() / 3);
            assert_eq!(md.pos.len(), md.uv1.len());
            assert!(md.idx.iter().all(|&i| (i as usize) < md.pos.len()));
        }
        let fib = |md: &MeshData| md.uv1.iter().filter(|u| u[0] == M_FIBRE).count();
        assert!(fib(&d1) * 10 > fib(&d0) * 13, "fibres {} vs {}", fib(&d1), fib(&d0));
        let zr = |md: &MeshData| md.pos.iter().map(|p| p[2]).fold(f32::MIN, f32::max) - md.pos.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        assert!(zr(&d1) > zr(&d0));
        assert!(!landmarks(7, 1.0).iter().all(|l| l.0 != "breach"));
        assert!(landmarks(7, 1.0).iter().any(|l| l.0 == "flap"));
    }

    #[test]
    fn craft_rigid_lod_shrinks() {
        let t: Vec<usize> = [1.0f32, 0.5, 0.25].iter().map(|&d| slab(&Slab::default(), 5, 0.5, d).idx.len()).collect();
        assert!(t[1] * 2 < t[0] && t[2] * 2 < t[1], "{t:?}");
    }

    /// Runs and contour cells share every node: on an uncut flat board no interior edge of the front face is open.
    #[test]
    fn craft_rigid_runs_crack_free() {
        let s = Slab { tape: None, bend: 0.0, ..Default::default() };
        let md = slab(&s, 11, 0.0, 0.5);
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        let front: Vec<bool> = md.uv1.iter().zip(&md.nrm).map(|(u, n)| u[0] == M_OUTER && n[2] > 0.5).collect();
        for t in md.idx.chunks(3) {
            if !t.iter().all(|&i| front[i as usize]) {
                continue;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        assert!(edges.len() > 1000);
        assert!(edges.values().all(|&c| c <= 2), "an edge with 3+ triangles");
        let inner = |i: u32| {
            let p = Vec3::from(md.pos[i as usize]);
            p.y > 0.3 && p.y < 1.2 && p.x.abs() < 0.9
        };
        let open = edges.iter().filter(|(e, c)| **c == 1 && inner(e.0) && inner(e.1)).count();
        assert_eq!(open, 0, "open edges inside the flat front face");
    }

    #[test]
    fn craft_rigid_wall_tower() {
        for (name, f) in [("cardboard_wall", wall as fn(u32, f32, f32) -> MeshData), ("cardboard_tower", tower)] {
            let (a, b) = (f(5, 1.0, 0.5), f(5, 1.0, 0.5));
            assert_eq!(hash(&a), hash(&b), "{name} not deterministic");
            assert!(a.pos.iter().flatten().all(|v| v.is_finite()), "{name}");
            assert!(a.idx.iter().all(|&i| (i as usize) < a.pos.len()), "{name}");
            for m in [M_OUTER, M_MEDIUM, M_INNER] {
                assert!(a.uv1.iter().any(|u| u[0] == m), "{name} material {m}");
            }
            assert!(a.idx.len() > f(5, 0.0, 0.5).idx.len(), "{name}: decay adds tears");
            assert!(landmarks_of(name, 5, 1.0).iter().any(|l| l.0 == "breach"), "{name}");
        }
    }
}
