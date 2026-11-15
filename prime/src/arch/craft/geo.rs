//! Geometry for the craft builders: seeded noise, a deterministic parallel map, rotation-minimising
//! frames, tubes and twisted plied thread, the banded cloth-sheet mesher (real thickness, rolled
//! edges, holes cut through), surface nets for soft volumes (cotton, stuffing) and boxes.
// a shared toolkit: C2's rigid builders and later fabric kinds use what C1's first ones do not
#![allow(dead_code)]
use super::{Brush, CMesh};
use bevy::math::{Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::TAU;

/// `f(0..n)` on up to 8 threads; the result does not depend on the thread count.
pub fn par_map<T: Send + Clone + Default>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut out = vec![T::default(); n];
    if n == 0 {
        return out;
    }
    let th = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(4).clamp(1, 8);
    let chunk = n.div_ceil(th).max(64);
    let f = &f;
    std::thread::scope(|s| {
        for (k, part) in out.chunks_mut(chunk).enumerate() {
            s.spawn(move || {
                for (j, o) in part.iter_mut().enumerate() {
                    *o = f(k * chunk + j);
                }
            });
        }
    });
    out
}

/// splitmix64.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(0x243F_6A88_85A3_08D3 ^ (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }
    pub fn bits(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// 0..1
    pub fn f(&mut self) -> f32 {
        (self.bits() >> 40) as f32 / 16_777_216.0
    }
    pub fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    /// -1..1
    pub fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    /// A unit vector.
    pub fn dir(&mut self) -> Vec3 {
        for _ in 0..64 {
            let v = Vec3::new(self.s(), self.s(), self.s());
            let l = v.length_squared();
            if l > 1e-4 && l <= 1.0 {
                return v / l.sqrt();
            }
        }
        Vec3::Y
    }
}

fn hash(seed: u32, x: i32, y: i32, z: i32) -> f32 {
    let mut h = seed.wrapping_mul(0x27d4_eb2d) ^ (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ (z as u32).wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Value noise 0..1.
pub fn vn2(seed: u32, p: Vec2) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, y) = (i.x as i32, i.y as i32);
    let a = hash(seed, x, y, 0) + (hash(seed, x + 1, y, 0) - hash(seed, x, y, 0)) * u.x;
    let b = hash(seed, x, y + 1, 0) + (hash(seed, x + 1, y + 1, 0) - hash(seed, x, y + 1, 0)) * u.x;
    a + (b - a) * u.y
}

/// Four octaves of `vn2`, 0..1.
pub fn fbm2(seed: u32, p: Vec2) -> f32 {
    let (mut s, mut a, mut q) = (0.0, 0.5, p);
    for k in 0..4u32 {
        s += a * vn2(seed.wrapping_add(k * 7919), q);
        q = q * 2.03 + Vec2::new(1.7, 9.2);
        a *= 0.5;
    }
    s / 0.9375
}

pub fn vn3(seed: u32, p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let c = |dx: i32, dy: i32, dz: i32| hash(seed, x + dx, y + dy, z + dz);
    let a = l(l(c(0, 0, 0), c(1, 0, 0), u.x), l(c(0, 1, 0), c(1, 1, 0), u.x), u.y);
    let b = l(l(c(0, 0, 1), c(1, 0, 1), u.x), l(c(0, 1, 1), c(1, 1, 1), u.x), u.y);
    l(a, b, u.z)
}

pub fn fbm3(seed: u32, p: Vec3) -> f32 {
    let (mut s, mut a, mut q) = (0.0, 0.5, p);
    for k in 0..4u32 {
        s += a * vn3(seed.wrapping_add(k * 7919), q);
        q = q * 2.03 + Vec3::new(1.7, 9.2, 4.1);
        a *= 0.5;
    }
    s / 0.9375
}

pub fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Items bucketed by their bounding circle on a uv grid (fast "what is near p").
pub struct Buckets {
    o: Vec2,
    cell: f32,
    nx: usize,
    ny: usize,
    b: Vec<Vec<u32>>,
}

impl Buckets {
    pub fn new(lo: Vec2, hi: Vec2, cell: f32) -> Self {
        let cell = cell.max(1e-3);
        let nx = (((hi.x - lo.x) / cell).ceil() as usize).clamp(1, 2048);
        let ny = (((hi.y - lo.y) / cell).ceil() as usize).clamp(1, 2048);
        Buckets { o: lo, cell, nx, ny, b: vec![Vec::new(); nx * ny] }
    }
    fn at(&self, p: Vec2) -> (usize, usize) {
        let q = (p - self.o) / self.cell;
        ((q.x.max(0.0) as usize).min(self.nx - 1), (q.y.max(0.0) as usize).min(self.ny - 1))
    }
    pub fn add(&mut self, id: u32, c: Vec2, r: f32) {
        let (x0, y0) = self.at(c - Vec2::splat(r));
        let (x1, y1) = self.at(c + Vec2::splat(r));
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.b[y * self.nx + x].push(id);
            }
        }
    }
    pub fn get(&self, p: Vec2) -> &[u32] {
        let (x, y) = self.at(p);
        &self.b[y * self.nx + x]
    }
}

pub fn arclen(path: &[Vec3]) -> Vec<f32> {
    let mut l = Vec::with_capacity(path.len());
    let mut s = 0.0;
    for (i, p) in path.iter().enumerate() {
        if i > 0 {
            s += p.distance(path[i - 1]);
        }
        l.push(s);
    }
    l
}

/// `n` points evenly by length along a Catmull-Rom curve through `path`.
pub fn resample(path: &[Vec3], n: usize) -> Vec<Vec3> {
    let n = n.max(2);
    let l = arclen(path);
    let total = l.last().copied().unwrap_or(0.0);
    if path.len() < 2 || total <= 1e-9 {
        return vec![path.first().copied().unwrap_or(Vec3::ZERO); n];
    }
    let m = path.len();
    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let s = total * i as f32 / (n - 1) as f32;
        while j + 2 < m && l[j + 1] < s {
            j += 1;
        }
        let t = ((s - l[j]) / (l[j + 1] - l[j]).max(1e-12)).clamp(0.0, 1.0);
        let p0 = path[j.saturating_sub(1)];
        let (p1, p2) = (path[j], path[j + 1]);
        let p3 = path[(j + 2).min(m - 1)];
        let (t2, t3) = (t * t, t * t * t);
        out.push(0.5 * ((2.0 * p1) + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3));
    }
    out
}

/// Rotation-minimising frames (tangent, normal, binormal) along a polyline (double reflection).
pub fn frames(path: &[Vec3]) -> Vec<(Vec3, Vec3, Vec3)> {
    let n = path.len();
    let tan: Vec<Vec3> = (0..n).map(|i| (path[(i + 1).min(n - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec3::X)).collect();
    let mut r = tan[0].any_orthonormal_vector();
    let mut out = Vec::with_capacity(n);
    out.push((tan[0], r, tan[0].cross(r)));
    for i in 0..n - 1 {
        let v1 = path[i + 1] - path[i];
        let c1 = v1.dot(v1);
        if c1 > 1e-20 {
            let rl = r - v1 * (2.0 / c1 * v1.dot(r));
            let tl = tan[i] - v1 * (2.0 / c1 * v1.dot(tan[i]));
            let v2 = tan[i + 1] - tl;
            let c2 = v2.dot(v2);
            r = if c2 < 1e-20 { rl } else { rl - v2 * (2.0 / c2 * v2.dot(rl)) };
        }
        let t = tan[i + 1];
        r = (r - t * t.dot(r)).normalize_or(t.any_orthonormal_vector());
        out.push((t, r, t.cross(r)));
    }
    out
}

/// A tube along `path`, radius `rad(s)` (s = 0..1 by length), `sides` around (the seam column
/// doubled for a continuous uv), smooth normals. `refs` gives each ring a reference direction (a
/// ply's radial one), else rotation-minimising frames; `squash` < 1 flattens the ring along it (a
/// ply pressed against the others). Caps close the ends.
#[allow(clippy::too_many_arguments)]
pub fn tube(m: &mut CMesh, b: &Brush, path: &[Vec3], rad: &dyn Fn(f32) -> f32, sides: usize, refs: Option<&[Vec3]>, squash: f32, caps: (bool, bool)) {
    let n = path.len();
    if n < 2 {
        return;
    }
    let sides = sides.max(3);
    let fr = frames(path);
    let len = arclen(path);
    let total = len[n - 1].max(1e-9);
    let base = m.pos.len() as u32;
    let ring = sides + 1;
    let sq = squash.clamp(0.2, 1.0);
    for i in 0..n {
        let (t, mut nn, _) = fr[i];
        if let Some(rf) = refs {
            let q = rf[i] - t * t.dot(rf[i]);
            if q.length_squared() > 1e-12 {
                nn = q.normalize();
            }
        }
        let bb = t.cross(nn);
        let r = rad(len[i] / total);
        for k in 0..ring {
            let a = TAU * k as f32 / sides as f32;
            let (c, s) = (a.cos(), a.sin());
            let nr = (nn * (c / sq) + bb * s).normalize_or(nn);
            m.v(path[i] + nn * (c * r * sq) + bb * (s * r), nr, Vec2::new(len[i], a * r), b);
        }
    }
    for i in 0..n - 1 {
        for k in 0..sides {
            let a = base + (i * ring + k) as u32;
            let c = base + ((i + 1) * ring + k) as u32;
            m.quad(a, a + 1, c + 1, c);
        }
    }
    for (on, i, dir) in [(caps.0, 0usize, -1.0f32), (caps.1, n - 1, 1.0)] {
        if !on {
            continue;
        }
        let t = fr[i].0 * dir;
        let ci = m.v(path[i] + t * (rad(len[i] / total) * 0.3), t, Vec2::new(len[i], 0.0), b);
        for k in 0..sides {
            let a = base + (i * ring + k) as u32;
            m.tri(ci, a, a + 1);
        }
    }
}

/// Plied thread or yarn: `plies` strands twisted round the axis `path` (one turn per `pitch` m,
/// `per_pitch` rings a turn), each a tube pressed against the others. `loosen(s)` 0..1 opens and
/// untwists the plies along the strand (unravelling, a cut end).
#[allow(clippy::too_many_arguments)]
pub fn twisted(m: &mut CMesh, b: &Brush, path: &[Vec3], r: f32, plies: usize, pitch: f32, sides: usize, per_pitch: usize, loosen: &dyn Fn(f32) -> f32, caps: (bool, bool)) {
    if path.len() < 2 {
        return;
    }
    let total = arclen(path).last().copied().unwrap_or(0.0);
    if total < 1e-6 {
        return;
    }
    let n = ((total / pitch.max(1e-4)) * per_pitch as f32).ceil().clamp(4.0, 6000.0) as usize + 1;
    let ax = resample(path, n);
    if plies <= 1 {
        tube(m, b, &ax, &|_| r, sides, None, 1.0, caps);
        return;
    }
    let fr = frames(&ax);
    let len = arclen(&ax);
    let (rp, rho) = match plies {
        2 => (r * 0.58, r * 0.45),
        3 => (r * 0.5, r * 0.55),
        _ => (r * 0.43, r * 0.62),
    };
    for k in 0..plies {
        let mut c = Vec::with_capacity(n);
        let mut dirs = Vec::with_capacity(n);
        for i in 0..n {
            let lo = loosen(len[i] / total).clamp(0.0, 1.0);
            let ph = TAU * (len[i] / pitch) * (1.0 - 0.7 * lo) + TAU * k as f32 / plies as f32;
            let d = fr[i].1 * ph.cos() + fr[i].2 * ph.sin();
            c.push(ax[i] + d * (rho * (1.0 + 2.5 * lo * lo)));
            dirs.push(d);
        }
        tube(m, b, &c, &|_| rp, sides, Some(&dirs), 0.86, caps);
    }
}

/// A box (flat faces, planar uv in m).
pub fn slab(m: &mut CMesh, b: &Brush, lo: Vec3, hi: Vec3) {
    let p = |x: usize, y: usize, z: usize| Vec3::new([lo.x, hi.x][x], [lo.y, hi.y][y], [lo.z, hi.z][z]);
    let faces: [(Vec3, [Vec3; 4]); 6] = [
        (Vec3::X, [p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)]),
        (Vec3::NEG_X, [p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)]),
        (Vec3::Y, [p(0, 1, 0), p(0, 1, 1), p(1, 1, 1), p(1, 1, 0)]),
        (Vec3::NEG_Y, [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)]),
        (Vec3::Z, [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)]),
        (Vec3::NEG_Z, [p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0)]),
    ];
    for (n, q) in faces {
        let uv = |v: Vec3| if n.x.abs() > 0.5 { Vec2::new(v.z, v.y) } else if n.y.abs() > 0.5 { Vec2::new(v.x, v.z) } else { Vec2::new(v.x, v.y) };
        let i = q.map(|v| m.v(v, n, uv(v), b));
        m.quad(i[0], i[1], i[2], i[3]);
    }
}

/// A cloth sheet over a uv grid (`o` + (i, j) * `hc`, `nu` x `nv` nodes). `sdf` is the signed
/// distance to the cut edge (m, > 0 in the cloth: holes and seams are more edge), `pos` places
/// the front or back surface at a cloth point `d` in from the edge (both meet at d = 0: the
/// rolled rim), `tint` scales the brush. The bands between `levels` (0 first, finer near the edge)
/// are cut out of each grid cell (marching squares with shared edge points: watertight). With
/// `back` false the back exists only in the rim bands (a sheet glued on a backing).
pub struct Sheet<'a> {
    pub o: Vec2,
    pub nu: usize,
    pub nv: usize,
    pub hc: f32,
    pub sdf: &'a (dyn Fn(Vec2) -> f32 + Sync),
    pub pos: &'a dyn Fn(Vec2, f32, bool) -> Vec3,
    pub tint: &'a dyn Fn(Vec2, f32) -> f32,
    pub levels: &'a [f32],
    /// where the back exists beyond the rim bands (a cloth point)
    pub back: &'a dyn Fn(Vec2) -> bool,
    /// where fine detail lives (stitches): the flat interior elsewhere merges `block` x `block`
    /// cells into one crack-free fan (its edge keeps the nodes a fine neighbour has)
    pub fine: &'a (dyn Fn(Vec2) -> bool + Sync),
    pub block: usize,
    /// cells (tested at their centre) split `sub` x `sub`: torn edges, tongues, flap hinges. A
    /// plain cell next to a split one carries the fine nodes of the shared edge (blended linearly
    /// from its corners on both sides), so the mesh stays watertight with no T-junctions
    pub refine: &'a (dyn Fn(Vec2) -> bool + Sync),
    pub sub: usize,
}

#[derive(Clone, Copy)]
struct Pv {
    uv: Vec2,
    d: f32,
    key: (u32, u32),
    e: u32,
}

const NOE: u32 = u32::MAX;
const CORNER: u32 = u32::MAX - 1;
const CENTRE: u32 = u32::MAX - 2;
const FT: u32 = 1 << 31;

/// Sutherland-Hodgman against d >= lvl (`ge`) or d <= lvl; new points sit on grid edges and are
/// keyed (edge, level) so neighbouring cells share them.
fn clip(poly: &[Pv], lvl: f32, li: u32, ge: bool) -> Vec<Pv> {
    let inside = |p: &Pv| if ge { p.d >= lvl } else { p.d <= lvl };
    let n = poly.len();
    let mut out = Vec::with_capacity(n + 2);
    for k in 0..n {
        let (p, q) = (poly[k], poly[(k + 1) % n]);
        let (ip, iq) = (inside(&p), inside(&q));
        if ip {
            out.push(p);
        }
        if ip != iq && p.e != NOE {
            let t = ((lvl - p.d) / (q.d - p.d)).clamp(0.0, 1.0);
            out.push(Pv { uv: p.uv.lerp(q.uv, t), d: lvl, key: (p.e, li + 1), e: if ip { NOE } else { p.e } });
        }
    }
    out
}

fn sheet_vert(m: &mut CMesh, map: &mut HashMap<(u32, u32), [u32; 2]>, s: &Sheet, bf: &Brush, bb: &Brush, p: &Pv, front: bool) -> u32 {
    let side = if front { 0 } else { 1 };
    let ent = map.entry(p.key).or_insert([u32::MAX; 2]);
    if ent[side] != u32::MAX {
        return ent[side];
    }
    let edge = p.d <= 1e-7;
    if edge && ent[1 - side] != u32::MAX {
        let v = ent[1 - side];
        ent[side] = v;
        return v;
    }
    let br = if front || edge { bf } else { bb };
    let v = m.v((s.pos)(p.uv, p.d.max(0.0), front || edge), Vec3::Z, p.uv, &br.shade((s.tint)(p.uv, p.d)));
    ent[side] = v;
    if edge {
        ent[1 - side] = v;
    }
    v
}

/// One cell polygon (a quad, or a quad with the fine nodes of edges it shares with split cells)
/// through the rim bands: front fans, backs on the rim bands and where `back` says so; a
/// transition polygon fans from its centroid (no slivers off its collinear edge nodes).
#[allow(clippy::too_many_arguments)]
fn emit(m: &mut CMesh, map: &mut HashMap<(u32, u32), [u32; 2]>, s: &Sheet, bf: &Brush, bb: &Brush, quad: &[Pv], ctr: Vec2, cen: &mut u32) {
    let nl = s.levels.len();
    let mx = quad.iter().fold(f32::MIN, |a, p| a.max(p.d));
    if mx < 0.0 {
        return;
    }
    let mn = quad.iter().fold(f32::MAX, |a, p| a.min(p.d));
    let mut show_back: Option<bool> = None;
    for band in 0..nl {
        let a = s.levels[band];
        let top = band + 1 < nl;
        let b = if top { s.levels[band + 1] } else { f32::INFINITY };
        if mx < a || mn > b {
            continue;
        }
        let mut poly = if mn >= a { quad.to_vec() } else { clip(quad, a, band as u32, true) };
        if top && mx > b {
            poly = clip(&poly, b, band as u32 + 1, false);
        }
        if poly.len() < 3 {
            continue;
        }
        let fan = quad.len() > 4 && poly.len() > 3;
        for front in [true, false] {
            if !front && !top && !*show_back.get_or_insert_with(|| (s.back)(ctr)) {
                continue;
            }
            let ids: Vec<u32> = poly.iter().map(|p| sheet_vert(m, map, s, bf, bb, p, front)).collect();
            if fan {
                let n = poly.len() as f32;
                let c = Pv { uv: poly.iter().fold(Vec2::ZERO, |a, p| a + p.uv) / n, d: poly.iter().map(|p| p.d).sum::<f32>() / n + 1e-6, key: (CENTRE, *cen), e: NOE };
                *cen += 1;
                let ci = sheet_vert(m, map, s, bf, bb, &c, front);
                for k in 0..ids.len() {
                    let (x, y) = (ids[k], ids[(k + 1) % ids.len()]);
                    if front {
                        m.tri_raw(ci, x, y);
                    } else {
                        m.tri_raw(ci, y, x);
                    }
                }
            } else {
                for k in 1..ids.len() - 1 {
                    if front {
                        m.tri_raw(ids[0], ids[k], ids[k + 1]);
                    } else {
                        m.tri_raw(ids[0], ids[k + 1], ids[k]);
                    }
                }
            }
        }
    }
}

pub fn sheet(m: &mut CMesh, bf: &Brush, bb: &Brush, s: &Sheet) {
    let (nu, nv) = (s.nu.max(2), s.nv.max(2));
    let nl = s.levels.len();
    if nl == 0 {
        return;
    }
    let (o, hc, sdf) = (s.o, s.hc, s.sdf);
    let k = s.sub.max(1);
    let fu = (nu - 1) * k + 1;
    let fv = (nv - 1) * k + 1;
    let hf = hc / k as f32;
    let fnode = move |x: usize, y: usize| o + Vec2::new(x as f32, y as f32) * hf;
    let node = move |i: usize, j: usize| fnode(i * k, j * k);
    let fidx = move |x: usize, y: usize| y * fu + x;
    let dv: Vec<f32> = par_map(nu * nv, |q| sdf(node(q % nu, q / nu)));
    let (v0, i0) = (m.pos.len(), m.idx.len());
    let (cu, cv) = (nu - 1, nv - 1);
    let rf: Vec<bool> = if k > 1 { par_map(cu * cv, |q| (s.refine)(node(q % cu, q / cu) + Vec2::splat(0.5 * hc))) } else { vec![false; cu * cv] };
    let is_rf = |i: i64, j: i64| i >= 0 && j >= 0 && (i as usize) < cu && (j as usize) < cv && rf[j as usize * cu + i as usize];
    // fine node values: true samples inside split cells; on an edge shared with a plain cell (or
    // the grid side) the linear blend of that edge's corners, which the plain cell uses too
    let mut fd: Vec<f32> = Vec::new();
    if rf.iter().any(|b| *b) {
        fd = vec![f32::NAN; fu * fv];
        let mut seen = vec![false; fu * fv];
        let mut want: Vec<u32> = Vec::new();
        for q in 0..cu * cv {
            if !rf[q] {
                continue;
            }
            let (i, j) = (q % cu, q / cu);
            for y in j * k..=(j + 1) * k {
                for x in i * k..=(i + 1) * k {
                    let f = fidx(x, y);
                    if seen[f] {
                        continue;
                    }
                    seen[f] = true;
                    let (ox, oy) = (x % k == 0, y % k == 0);
                    let (cx, cy) = ((x / k) as i64, (y / k) as i64);
                    if ox && oy {
                        fd[f] = dv[(y / k) * nu + x / k];
                    } else if ox && !(is_rf(cx - 1, j as i64) && is_rf(cx, j as i64)) {
                        let (c0, c1) = (dv[j * nu + x / k], dv[(j + 1) * nu + x / k]);
                        fd[f] = c0 + (c1 - c0) * ((y - j * k) as f32 / k as f32);
                    } else if oy && !(is_rf(i as i64, cy - 1) && is_rf(i as i64, cy)) {
                        let (c0, c1) = (dv[(y / k) * nu + i], dv[(y / k) * nu + i + 1]);
                        fd[f] = c0 + (c1 - c0) * ((x - i * k) as f32 / k as f32);
                    } else {
                        want.push(f as u32);
                    }
                }
            }
        }
        let vals = par_map(want.len(), |q| {
            let f = want[q] as usize;
            sdf(fnode(f % fu, f / fu))
        });
        for (q, f) in want.iter().enumerate() {
            fd[*f as usize] = vals[q];
        }
    }
    let val = |x: usize, y: usize| if x % k == 0 && y % k == 0 { dv[(y / k) * nu + x / k] } else { fd[fidx(x, y)] };
    let fe = move |x: usize, y: usize, dir: u32| FT | (2 * fidx(x, y) as u32 + dir);
    let cpv = |x: usize, y: usize, d: f32, e: u32| Pv { uv: fnode(x, y), d, key: (CORNER, fidx(x, y) as u32), e };

    let mut map: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
    let mut cen = 0u32;
    let bk = s.block.max(1);
    let (bx, by) = (cu / bk, cv / bk);
    let rim_end = s.levels[nl - 1];
    let fine = s.fine;
    let coarse: Vec<bool> = par_map(bx * by, |q| {
        let (i0, j0) = ((q % bx) * bk, (q / bx) * bk);
        bk > 1
            && (0..=bk).all(|jj| (0..=bk).all(|ii| dv[(j0 + jj) * nu + i0 + ii] > rim_end * 1.05 && !fine(node(i0 + ii, j0 + jj))))
            && (j0 as i64 - 1..=(j0 + bk) as i64).all(|j| (i0 as i64 - 1..=(i0 + bk) as i64).all(|i| !is_rf(i, j)))
    });
    let is_coarse = |ib: i64, jb: i64| ib >= 0 && jb >= 0 && (ib as usize) < bx && (jb as usize) < by && coarse[jb as usize * bx + ib as usize];
    for j in 0..cv {
        for i in 0..cu {
            if is_coarse((i / bk) as i64, (j / bk) as i64) {
                continue;
            }
            let (x0, y0) = (i * k, j * k);
            if rf[j * cu + i] {
                for y in y0..y0 + k {
                    for x in x0..x0 + k {
                        let quad = [cpv(x, y, val(x, y), fe(x, y, 0)), cpv(x + 1, y, val(x + 1, y), fe(x + 1, y, 1)), cpv(x + 1, y + 1, val(x + 1, y + 1), fe(x, y + 1, 0)), cpv(x, y + 1, val(x, y + 1), fe(x, y, 1))];
                        emit(m, &mut map, s, bf, bb, &quad, fnode(x, y) + Vec2::splat(0.5 * hf), &mut cen);
                    }
                }
                continue;
            }
            let c = [j * nu + i, j * nu + i + 1, (j + 1) * nu + i + 1, (j + 1) * nu + i];
            let e = [2 * (j * nu + i) as u32, 2 * (j * nu + i + 1) as u32 + 1, 2 * ((j + 1) * nu + i) as u32, 2 * (j * nu + i) as u32 + 1];
            let (ii, jj) = (i as i64, j as i64);
            let nb = [is_rf(ii, jj - 1), is_rf(ii + 1, jj), is_rf(ii, jj + 1), is_rf(ii - 1, jj)];
            let mut quad: Vec<Pv> = Vec::with_capacity(4 + 4 * k);
            if nb[0] {
                quad.extend((0..k).map(|t| cpv(x0 + t, y0, val(x0 + t, y0), fe(x0 + t, y0, 0))));
            } else {
                quad.push(cpv(x0, y0, dv[c[0]], e[0]));
            }
            if nb[1] {
                quad.extend((0..k).map(|t| cpv(x0 + k, y0 + t, val(x0 + k, y0 + t), fe(x0 + k, y0 + t, 1))));
            } else {
                quad.push(cpv(x0 + k, y0, dv[c[1]], e[1]));
            }
            if nb[2] {
                quad.extend((0..k).map(|t| cpv(x0 + k - t, y0 + k, val(x0 + k - t, y0 + k), fe(x0 + k - t - 1, y0 + k, 0))));
            } else {
                quad.push(cpv(x0 + k, y0 + k, dv[c[2]], e[2]));
            }
            if nb[3] {
                quad.extend((0..k).map(|t| cpv(x0, y0 + k - t, val(x0, y0 + k - t), fe(x0, y0 + k - t - 1, 1))));
            } else {
                quad.push(cpv(x0, y0 + k, dv[c[3]], e[3]));
            }
            emit(m, &mut map, s, bf, bb, &quad, node(i, j) + Vec2::splat(0.5 * hc), &mut cen);
        }
    }
    // the merged interior blocks: a fan from the block centre round its edge nodes
    let corner = |i: usize, j: usize| Pv { uv: node(i, j), d: dv[j * nu + i], key: (CORNER, fidx(i * k, j * k) as u32), e: NOE };
    for jb in 0..by {
        for ib in 0..bx {
            if !coarse[jb * bx + ib] {
                continue;
            }
            let (i0, j0) = (ib * bk, jb * bk);
            let (ibi, jbi) = (ib as i64, jb as i64);
            let mut ring: Vec<Pv> = Vec::with_capacity(4 * bk);
            let full = |n: bool| if n { vec![0] } else { (0..bk).collect::<Vec<usize>>() };
            for t in full(is_coarse(ibi, jbi - 1)) {
                ring.push(corner(i0 + t, j0));
            }
            for t in full(is_coarse(ibi + 1, jbi)) {
                ring.push(corner(i0 + bk, j0 + t));
            }
            for t in full(is_coarse(ibi, jbi + 1)) {
                ring.push(corner(i0 + bk - t, j0 + bk));
            }
            for t in full(is_coarse(ibi - 1, jbi)) {
                ring.push(corner(i0, j0 + bk - t));
            }
            let ctr = corner(i0 + bk / 2, j0 + bk / 2);
            let cf = sheet_vert(m, &mut map, s, bf, bb, &ctr, true);
            let rr: Vec<u32> = ring.iter().map(|p| sheet_vert(m, &mut map, s, bf, bb, p, true)).collect();
            for t in 0..rr.len() {
                m.tri_raw(cf, rr[t], rr[(t + 1) % rr.len()]);
            }
            if (s.back)(ctr.uv) {
                let cb = sheet_vert(m, &mut map, s, bf, bb, &ctr, false);
                let rb: Vec<u32> = ring.iter().map(|p| sheet_vert(m, &mut map, s, bf, bb, p, false)).collect();
                for t in 0..rb.len() {
                    m.tri_raw(cb, rb[(t + 1) % rb.len()], rb[t]);
                }
            }
        }
    }
    m.smooth(v0, i0);
}

/// A fibre spike: a three-sided cone from `root` (buried, no cap) to `tip`, normals round its
/// axis (3 tris). The fuzz of felt, the halo of a cut edge.
pub fn spike(m: &mut CMesh, b: &Brush, root: Vec3, tip: Vec3, r: f32) {
    let d = tip - root;
    let len = d.length();
    if len < 1e-6 {
        return;
    }
    let t = d / len;
    let u = t.any_orthonormal_vector();
    let w = t.cross(u);
    let base = m.pos.len() as u32;
    for k in 0..3 {
        let a = TAU * k as f32 / 3.0;
        let n = u * a.cos() + w * a.sin();
        m.v(root + n * r, n, Vec2::new(0.0, k as f32 * r), b);
    }
    for k in 0..3u32 {
        let a = TAU * (k as f32 + 0.5) / 3.0;
        let n = u * a.cos() + w * a.sin() + t * 0.25;
        let tv = m.v(tip, n, Vec2::new(len, k as f32 * r), b);
        m.tri_raw(base + k, base + (k + 1) % 3, tv);
    }
}

/// A lumpy ball (a pill, a tuft of stuffing): an icosahedron (split once with `split`), its
/// vertices pushed by noise (`lump` 0..0.5), scaled along `axes` (their lengths are the radii).
pub fn blob(m: &mut CMesh, b: &Brush, c: Vec3, axes: [Vec3; 3], lump: f32, seed: u32, split: bool) {
    let g = (1.0 + 5f32.sqrt()) * 0.5;
    let mut vs: Vec<Vec3> = [[-1.0, g, 0.0], [1.0, g, 0.0], [-1.0, -g, 0.0], [1.0, -g, 0.0], [0.0, -1.0, g], [0.0, 1.0, g], [0.0, -1.0, -g], [0.0, 1.0, -g], [g, 0.0, -1.0], [g, 0.0, 1.0], [-g, 0.0, -1.0], [-g, 0.0, 1.0]]
        .iter()
        .map(|v| Vec3::from_array(*v).normalize())
        .collect();
    let mut fs: Vec<[usize; 3]> = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    if split {
        let mut mids: HashMap<(usize, usize), usize> = HashMap::new();
        let mut nf = Vec::with_capacity(80);
        for f in &fs {
            let mut mid = |a: usize, b: usize| -> usize {
                let key = (a.min(b), a.max(b));
                if let Some(i) = mids.get(&key) {
                    return *i;
                }
                vs.push((vs[a] + vs[b]).normalize());
                mids.insert(key, vs.len() - 1);
                vs.len() - 1
            };
            let (ab, bc, ca) = (mid(f[0], f[1]), mid(f[1], f[2]), mid(f[2], f[0]));
            nf.extend([[f[0], ab, ca], [f[1], bc, ab], [f[2], ca, bc], [ab, bc, ca]]);
        }
        fs = nf;
    }
    let base = m.pos.len() as u32;
    for v in &vs {
        let k = 1.0 + lump * (2.0 * vn3(seed, *v * 2.3 + Vec3::splat(seed as f32 * 0.013)) - 1.0);
        let p = c + (axes[0] * v.x + axes[1] * v.y + axes[2] * v.z) * k;
        m.v(p, p - c, Vec2::new(p.x + p.z, p.y), b);
    }
    let i0 = m.idx.len();
    for f in &fs {
        m.tri(base + f[0] as u32, base + f[1] as u32, base + f[2] as u32);
    }
    m.smooth(base as usize, i0);
}

/// Surface nets: the zero set of `f` (< 0 inside) over [lo, hi] at `cell`, vertices pulled onto
/// the surface, normals from the gradient, triplanar uv (m); `tint` scales the brush.
pub fn nets(m: &mut CMesh, b: &Brush, lo: Vec3, hi: Vec3, cell: f32, f: &(dyn Fn(Vec3) -> f32 + Sync), tint: &dyn Fn(Vec3) -> f32) {
    let cell = cell.max(1e-4);
    let nn = ((hi - lo) / cell).ceil();
    let (nx, ny, nz) = (nn.x as usize + 2, nn.y as usize + 2, nn.z as usize + 2);
    if nx * ny * nz > 24_000_000 {
        return;
    }
    let at = |i: usize, j: usize, k: usize| lo + Vec3::new(i as f32, j as f32, k as f32) * cell;
    let vals: Vec<f32> = par_map(nx * ny * nz, |q| f(at(q % nx, (q / nx) % ny, q / (nx * ny))));
    let id = |i: usize, j: usize, k: usize| (k * ny + j) * nx + i;
    let grad = |p: Vec3| {
        let e = cell * 0.5;
        Vec3::new(f(p + Vec3::X * e) - f(p - Vec3::X * e), f(p + Vec3::Y * e) - f(p - Vec3::Y * e), f(p + Vec3::Z * e) - f(p - Vec3::Z * e))
    };
    let mut vix = vec![u32::MAX; nx * ny * nz];
    const E: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    for k in 0..nz - 1 {
        for j in 0..ny - 1 {
            for i in 0..nx - 1 {
                let cs: [f32; 8] = std::array::from_fn(|c| vals[id(i + (c & 1), j + ((c >> 1) & 1), k + (c >> 2))]);
                let neg = cs.iter().filter(|v| **v < 0.0).count();
                if neg == 0 || neg == 8 {
                    continue;
                }
                let (mut sum, mut cnt) = (Vec3::ZERO, 0.0);
                for (a, bb) in E {
                    if (cs[a] < 0.0) != (cs[bb] < 0.0) {
                        let t = cs[a] / (cs[a] - cs[bb]);
                        let pa = Vec3::new((a & 1) as f32, ((a >> 1) & 1) as f32, (a >> 2) as f32);
                        let pb = Vec3::new((bb & 1) as f32, ((bb >> 1) & 1) as f32, (bb >> 2) as f32);
                        sum += pa.lerp(pb, t);
                        cnt += 1.0;
                    }
                }
                let mut p = at(i, j, k) + sum / cnt * cell;
                for _ in 0..2 {
                    let g = grad(p) / cell;
                    let gl = g.length_squared();
                    if gl > 1e-12 {
                        p -= g * (f(p) / gl);
                    }
                }
                let c0 = at(i, j, k);
                p = p.clamp(c0 - Vec3::splat(cell * 0.5), c0 + Vec3::splat(cell * 1.5));
                let n = grad(p).normalize_or(Vec3::Y);
                let uv = if n.x.abs() > n.y.abs() && n.x.abs() > n.z.abs() { Vec2::new(p.z, p.y) } else if n.y.abs() > n.z.abs() { Vec2::new(p.x, p.z) } else { Vec2::new(p.x, p.y) };
                vix[id(i, j, k)] = m.v(p, n, uv, &b.shade(tint(p)));
            }
        }
    }
    let v = |i: usize, j: usize, k: usize| vix[id(i, j, k)];
    for k in 1..nz - 1 {
        for j in 1..ny - 1 {
            for i in 1..nx - 1 {
                let s0 = vals[id(i, j, k)] < 0.0;
                if s0 != (vals[id(i + 1, j, k)] < 0.0) {
                    let q = [v(i, j - 1, k - 1), v(i, j, k - 1), v(i, j, k), v(i, j - 1, k)];
                    if q.iter().all(|x| *x != u32::MAX) {
                        m.quad(q[0], q[1], q[2], q[3]);
                    }
                }
                if s0 != (vals[id(i, j + 1, k)] < 0.0) {
                    let q = [v(i - 1, j, k - 1), v(i, j, k - 1), v(i, j, k), v(i - 1, j, k)];
                    if q.iter().all(|x| *x != u32::MAX) {
                        m.quad(q[0], q[1], q[2], q[3]);
                    }
                }
                if s0 != (vals[id(i, j, k + 1)] < 0.0) {
                    let q = [v(i - 1, j - 1, k), v(i, j - 1, k), v(i, j, k), v(i - 1, j, k)];
                    if q.iter().all(|x| *x != u32::MAX) {
                        m.quad(q[0], q[1], q[2], q[3]);
                    }
                }
            }
        }
    }
}
