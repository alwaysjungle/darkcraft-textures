//! The craft baker (craft C1). Deterministic CPU rays from each low LOD into LOD0 write a
//! tangent-space normal map and an AO + height map per level (atlas: one half-cell per triangle,
//! so any mesh bakes without an unwrap); LOD0 gets ray-traced vertex AO; an impostor (three crossed
//! two-sided cards) takes albedo, normal and coverage from LOD0. Results are cached on disk by a
//! hash of the piece (`Spec::hash`, target/craft_bake/ or WP_CRAFT_CACHE). The bake heights also
//! give each level's facet error, which sets its switch distance (lod.rs `switch_px`).
use super::geo::par_map;
use super::{Built, CMesh, Spec, DETAILS};
use crate::arch::lod;
use bevy::math::{Vec2, Vec3};

#[derive(Clone, Copy, Default)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    a: u32,
    n: u32,
}

/// A bounding volume hierarchy over a mesh's triangles (median splits, 4 a leaf).
pub struct Bvh<'a> {
    m: &'a CMesh,
    nodes: Vec<Node>,
    order: Vec<u32>,
}

fn tri_hit(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<(f32, f32, f32)> {
    let (e1, e2) = (b - a, c - a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t > 1e-7).then_some((t, u, v))
}

/// Squared distance from `p` to the triangle abc (closest point by Voronoi region, Ericson 5.1.5).
fn tri_d2(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return ap.length_squared();
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return bp.length_squared();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return (ap - ab * (d1 / (d1 - d3))).length_squared();
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return cp.length_squared();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return (ap - ac * (d2 / (d2 - d6))).length_squared();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return (bp - (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)))).length_squared();
    }
    let den = 1.0 / (va + vb + vc);
    (ap - ab * (vb * den) - ac * (vc * den)).length_squared()
}

impl<'a> Bvh<'a> {
    pub fn new(m: &'a CMesh) -> Self {
        let nt = m.tris();
        let tp = |t: usize, k: usize| m.pos[m.idx[t * 3 + k] as usize];
        let cen: Vec<Vec3> = (0..nt).map(|t| (tp(t, 0) + tp(t, 1) + tp(t, 2)) / 3.0).collect();
        let mut order: Vec<u32> = (0..nt as u32).collect();
        let mut nodes = vec![Node::default()];
        let mut stack = vec![(0usize, 0usize, nt)];
        while let Some((ni, s, c)) = stack.pop() {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let (mut cl, mut ch) = (lo, hi);
            for &t in &order[s..s + c] {
                for k in 0..3 {
                    let p = tp(t as usize, k);
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
                cl = cl.min(cen[t as usize]);
                ch = ch.max(cen[t as usize]);
            }
            nodes[ni].lo = lo;
            nodes[ni].hi = hi;
            if c <= 4 {
                nodes[ni].a = s as u32;
                nodes[ni].n = c as u32;
                continue;
            }
            let e = ch - cl;
            let ax = if e.x >= e.y && e.x >= e.z { 0 } else if e.y >= e.z { 1 } else { 2 };
            let h = c / 2;
            order[s..s + c].select_nth_unstable_by(h, |a, b| cen[*a as usize][ax].total_cmp(&cen[*b as usize][ax]));
            let l = nodes.len();
            nodes.push(Node::default());
            nodes.push(Node::default());
            nodes[ni].a = l as u32;
            nodes[ni].n = 0;
            stack.push((l, s, h));
            stack.push((l + 1, s + h, c - h));
        }
        Bvh { m, nodes, order }
    }

    fn slab(n: &Node, o: Vec3, inv: Vec3, tmax: f32) -> bool {
        let (t1, t2) = ((n.lo - o) * inv, (n.hi - o) * inv);
        let tn = t1.min(t2).max_element();
        let tf = t1.max(t2).min_element();
        tf >= tn.max(0.0) && tn <= tmax
    }

    fn trace(&self, o: Vec3, d: Vec3, tmax: f32, any: bool) -> Option<(f32, u32, f32, f32)> {
        if self.order.is_empty() {
            return None;
        }
        let fix = |x: f32| if x.abs() < 1e-12 { 1e-12f32.copysign(x) } else { x };
        let inv = Vec3::new(1.0 / fix(d.x), 1.0 / fix(d.y), 1.0 / fix(d.z));
        let mut best = None;
        let mut tm = tmax;
        let mut st = [0u32; 128];
        let mut sp = 1usize;
        while sp > 0 {
            sp -= 1;
            let nd = &self.nodes[st[sp] as usize];
            if !Self::slab(nd, o, inv, tm) {
                continue;
            }
            if nd.n > 0 {
                for k in nd.a..nd.a + nd.n {
                    let t = self.order[k as usize] as usize;
                    let i = &self.m.idx[t * 3..t * 3 + 3];
                    if let Some((tt, u, v)) = tri_hit(o, d, self.m.pos[i[0] as usize], self.m.pos[i[1] as usize], self.m.pos[i[2] as usize]) {
                        if tt < tm {
                            tm = tt;
                            best = Some((tt, t as u32, u, v));
                            if any {
                                return best;
                            }
                        }
                    }
                }
            } else if sp + 2 <= st.len() {
                st[sp] = nd.a;
                st[sp + 1] = nd.a + 1;
                sp += 2;
            }
        }
        best
    }

    /// Distance from `p` to the nearest triangle, searched within `rmax` (`rmax` when none is).
    pub fn closest(&self, p: Vec3, rmax: f32) -> f32 {
        if self.order.is_empty() {
            return rmax;
        }
        let bd = |n: &Node| (n.lo - p).max(p - n.hi).max(Vec3::ZERO).length_squared();
        let mut best = rmax * rmax;
        let mut st = [0u32; 128];
        let mut sp = 1usize;
        while sp > 0 {
            sp -= 1;
            let nd = &self.nodes[st[sp] as usize];
            if bd(nd) >= best {
                continue;
            }
            if nd.n > 0 {
                for k in nd.a..nd.a + nd.n {
                    let t = self.order[k as usize] as usize;
                    let i = &self.m.idx[t * 3..t * 3 + 3];
                    best = best.min(tri_d2(p, self.m.pos[i[0] as usize], self.m.pos[i[1] as usize], self.m.pos[i[2] as usize]));
                }
            } else if sp + 2 <= st.len() {
                // the nearer child goes on top
                let (a, b) = (nd.a, nd.a + 1);
                let near_a = bd(&self.nodes[a as usize]) < bd(&self.nodes[b as usize]);
                st[sp] = if near_a { b } else { a };
                st[sp + 1] = if near_a { a } else { b };
                sp += 2;
            }
        }
        best.sqrt()
    }

    /// Nearest hit along the unit direction `d` within `tmax`: (t, triangle, u, v).
    pub fn hit(&self, o: Vec3, d: Vec3, tmax: f32) -> Option<(f32, u32, f32, f32)> {
        self.trace(o, d, tmax, false)
    }
    /// The nearest LOD0 surface facing like `n` along the normal line through `p`, either way
    /// within `maxd`: (signed distance, + = above, triangle, u, v).
    pub fn near(&self, p: Vec3, n: Vec3, maxd: f32) -> Option<(f32, u32, f32, f32)> {
        let mut best: Option<(f32, u32, f32, f32)> = None;
        for sg in [1.0f32, -1.0] {
            let mut o = p - n * (sg * 1e-5);
            let mut left = maxd;
            // skip surfaces facing away (the far side of a thin part) and look on behind them
            for _ in 0..3 {
                let Some((t, tr, u, v)) = self.hit(o, n * sg, left) else { break };
                if self.normal_at(tr, u, v).dot(n) > 0.0 {
                    let d = maxd - left + t;
                    if best.is_none_or(|b| d < b.0.abs()) {
                        best = Some((d * sg, tr, u, v));
                    }
                    break;
                }
                o += n * (sg * (t + 1e-5));
                left -= t + 1e-5;
                if left <= 0.0 {
                    break;
                }
            }
        }
        best
    }
    pub fn any(&self, o: Vec3, d: Vec3, tmax: f32) -> bool {
        self.trace(o, d, tmax, true).is_some()
    }
    fn ids(&self, t: u32) -> [usize; 3] {
        let i = t as usize * 3;
        [self.m.idx[i] as usize, self.m.idx[i + 1] as usize, self.m.idx[i + 2] as usize]
    }
    pub fn normal_at(&self, t: u32, u: f32, v: f32) -> Vec3 {
        let [a, b, c] = self.ids(t);
        (self.m.nrm[a] * (1.0 - u - v) + self.m.nrm[b] * u + self.m.nrm[c] * v).normalize_or(Vec3::Y)
    }
    pub fn lerp(&self, vals: &[f32], t: u32, u: f32, v: f32) -> f32 {
        let [a, b, c] = self.ids(t);
        vals[a] * (1.0 - u - v) + vals[b] * u + vals[c] * v
    }
    pub fn tint_at(&self, t: u32, u: f32, v: f32) -> Vec3 {
        let [a, b, c] = self.ids(t);
        // the tint times its set's mean albedo (the impostor bake: the set albedo drives the colour)
        let g = |i: usize| Vec3::new(self.m.col[i][0], self.m.col[i][1], self.m.col[i][2]) * super::mat::code_mean(self.m.col[i][3]);
        g(a) * (1.0 - u - v) + g(b) * u + g(c) * v
    }
}

/// Cosine-weighted hemisphere directions round +Z (a Fibonacci spiral).
fn hemi(n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let r = ((i as f32 + 0.5) / n as f32).sqrt();
            let a = i as f32 * 2.399_963;
            Vec3::new(r * a.cos(), r * a.sin(), (1.0 - r * r).max(0.0).sqrt())
        })
        .collect()
}

/// Ray-traced ambient occlusion per vertex (1 open .. 0 closed) within `radius`.
pub fn vertex_ao(m: &CMesh, bvh: &Bvh, radius: f32) -> Vec<f32> {
    // micro geometry (brush ao MICRO_AO) shades but does not occlude here
    let micro = |i: u32| (m.col[i as usize][3].fract() - super::MICRO_AO * 0.999).abs() < 0.004;
    let keep: Vec<u32> = m.idx.chunks_exact(3).filter(|t| !(micro(t[0]) && micro(t[1]) && micro(t[2]))).flatten().copied().collect();
    let occ_mesh = (keep.len() < m.idx.len()).then(|| CMesh { idx: keep, ..m.clone() });
    let occ_bvh = occ_mesh.as_ref().map(Bvh::new);
    let bvh = occ_bvh.as_ref().unwrap_or(bvh);
    let dirs = hemi(24);
    par_map(m.pos.len(), |i| {
        let n = m.nrm[i];
        let p = m.pos[i] + n * (radius * 0.004 + 1e-4);
        let (t, b) = n.any_orthonormal_pair();
        let rot = (i as u32).wrapping_mul(2_654_435_761) as f32 / 4_294_967_296.0 * std::f32::consts::TAU;
        let (cs, sn) = (rot.cos(), rot.sin());
        let hits = dirs.iter().filter(|d| bvh.any(p, t * (d.x * cs - d.y * sn) + b * (d.x * sn + d.y * cs) + n * d.z, radius)).count();
        1.0 - hits as f32 / dirs.len() as f32
    })
}

/// Baked maps of a level: tangent-space normal (rgb), aux (r ao, g height) and, for an impostor,
/// albedo with coverage (sRGB rgba). Row-major, rgba8, `w` x `h`.
#[derive(Clone)]
pub struct Maps {
    pub w: u32,
    pub h: u32,
    pub nrm: Vec<u8>,
    pub aux: Vec<u8>,
    pub alb: Vec<u8>,
}

/// One level of a body: its mesh (un-indexed with atlas uv and tangents when baked), the maps
/// and its facet error against LOD0 (m).
pub struct Level {
    pub m: CMesh,
    pub uv1: Vec<Vec2>,
    pub tan: Vec<[f32; 4]>,
    pub maps: Option<Maps>,
    pub err: f32,
}

fn layout(nt: usize, cmax: u32) -> (u32, u32, u32) {
    let cells = nt.div_ceil(2).max(1) as u32;
    for c in [8u32, 6, 4, 3, 2].into_iter().filter(|c| *c <= cmax.max(2)) {
        let mut w = 128u32;
        while w < 2048 && (w / c) * (w / c) < cells {
            w *= 2;
        }
        let rows = cells.div_ceil(w / c);
        if rows * c <= 2048 {
            return (w, (rows * c).next_multiple_of(4).max(4), c);
        }
    }
    (2048, 2048, 2)
}

/// The low mesh un-indexed: per triangle a half-cell of the atlas and a tangent along its first
/// edge (orthogonal to each vertex normal); vertex AO goes to 1 (the AO map carries it).
fn unindex(low: &CMesh, cmax: u32) -> (Level, Vec<[Vec2; 3]>, u32, u32, u32) {
    let nt = low.tris();
    let (w, h, cell) = layout(low.tris(), cmax);
    let (cols, c) = (w / cell, cell as f32);
    let mut m = CMesh::default();
    let (mut uv1, mut tan, mut corners) = (Vec::with_capacity(nt * 3), Vec::with_capacity(nt * 3), Vec::with_capacity(nt));
    for t in 0..nt {
        let q = t as u32 / 2;
        let (x0, y0) = ((q % cols * cell) as f32, (q / cols * cell) as f32);
        let tri = if t % 2 == 0 {
            [Vec2::new(x0 + 1.0, y0 + 1.0), Vec2::new(x0 + c - 2.0, y0 + 1.0), Vec2::new(x0 + 1.0, y0 + c - 2.0)]
        } else {
            [Vec2::new(x0 + c - 1.0, y0 + c - 1.0), Vec2::new(x0 + 2.0, y0 + c - 1.0), Vec2::new(x0 + c - 1.0, y0 + 2.0)]
        };
        let id = [low.idx[t * 3] as usize, low.idx[t * 3 + 1] as usize, low.idx[t * 3 + 2] as usize];
        let td = (low.pos[id[1]] - low.pos[id[0]]).normalize_or(Vec3::X);
        for k in 0..3 {
            let i = id[k];
            let n = low.nrm[i];
            m.pos.push(low.pos[i]);
            m.nrm.push(n);
            let mut col = low.col[i];
            col[3] = col[3].floor() + 0.999;
            m.col.push(col);
            m.uv.push(low.uv[i]);
            uv1.push(Vec2::new(tri[k].x / w as f32, tri[k].y / h as f32));
            let tt = (td - n * n.dot(td)).normalize_or(n.any_orthonormal_vector());
            tan.push([tt.x, tt.y, tt.z, 1.0]);
            m.idx.push((t * 3 + k) as u32);
        }
        corners.push(tri);
    }
    (Level { m, uv1, tan, maps: None, err: 0.0 }, corners, w, h, cell)
}

fn bary(p: Vec2, t: [Vec2; 3]) -> Vec3 {
    let (v0, v1, v2) = (t[1] - t[0], t[2] - t[0], p - t[0]);
    let (d00, d01, d11, d20, d21) = (v0.dot(v0), v0.dot(v1), v1.dot(v1), v2.dot(v0), v2.dot(v1));
    let den = (d00 * d11 - d01 * d01).max(1e-12);
    let v = (d11 * d20 - d01 * d21) / den;
    let w = (d00 * d21 - d01 * d20) / den;
    let r = Vec3::new(1.0 - v - w, v, w).max(Vec3::ZERO);
    r / (r.x + r.y + r.z).max(1e-12)
}

fn enc(x: f32) -> u8 {
    ((x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Fills unwritten texels from written neighbours (`passes` rings), the rest flat.
fn dilate(maps: &mut [&mut Vec<u8>], set: &mut [bool], w: u32, h: u32, passes: usize, flat: &[[u8; 4]]) {
    let (w, h) = (w as usize, h as usize);
    for _ in 0..passes {
        let prev = set.to_vec();
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if prev[i] {
                    continue;
                }
                let nb = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
                if let Some(j) = nb.into_iter().flatten().find(|j| prev[*j]) {
                    for mp in maps.iter_mut() {
                        let px: [u8; 4] = mp[j * 4..j * 4 + 4].try_into().unwrap_or([0; 4]);
                        mp[i * 4..i * 4 + 4].copy_from_slice(&px);
                    }
                    set[i] = true;
                }
            }
        }
    }
    for (i, s) in set.iter().enumerate() {
        if !*s {
            for (mp, f) in maps.iter_mut().zip(flat) {
                mp[i * 4..i * 4 + 4].copy_from_slice(f);
            }
        }
    }
}

/// Micro geometry (brush ao `MICRO_AO`: fibres, fuzz, pills): its facet error is pixel scale, so the
/// error measures leave it out (a builder's `err_m` states what dropping it costs).
fn micro(a: f32) -> bool {
    (a.fract() - super::MICRO_AO * 0.999).abs() < 0.004
}

/// Bakes `low` against LOD0 (`bvh`, its vertex AO `ao0`): rays from `maxd` above each texel's
/// point down its normal take the first LOD0 surface's normal (in the texel's tangent frame, the
/// one Bevy's normal mapping rebuilds), AO and height. Error = the area-weighted 98th percentile
/// |height| over the surface (each texel weighs its triangle's area over its texel count; micro
/// geometry left out). WP_BAKE_DUMP=1 prints the misses (no LOD0 surface within `maxd`) by class
/// and by place.
pub fn bake_level(low: &CMesh, bvh: &Bvh, ao0: &[f32], maxd: f32, cmax: u32) -> Level {
    let info: Vec<(bool, f32, u32)> = low
        .idx
        .chunks_exact(3)
        .map(|t| {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let mic = micro(low.col[a][3]) && micro(low.col[b][3]) && micro(low.col[c][3]);
            (mic, 0.5 * (low.pos[b] - low.pos[a]).cross(low.pos[c] - low.pos[a]).length(), (low.col[a][3].floor() as u32) % 16)
        })
        .collect();
    let (mut lv, corners, w, h, cell) = unindex(low, cmax);
    let cols = w / cell;
    let c = cell as f32;
    let (m, tan) = (&lv.m, &lv.tan);
    let texels: Vec<Vec<(u32, [u8; 4], [u8; 4], f32, Option<Vec3>)>> = par_map(corners.len(), |t| {
        let q = t as u32 / 2;
        let (cx, cy) = (q % cols * cell, q / cols * cell);
        let tri = corners[t];
        let first = t % 2 == 0;
        let k = [t * 3, t * 3 + 1, t * 3 + 2];
        let tv = |i: usize| Vec3::new(tan[i][0], tan[i][1], tan[i][2]);
        let mut out = Vec::new();
        for y in cy..(cy + cell).min(h) {
            for x in cx..(cx + cell).min(w) {
                let (lx, ly) = ((x - cx) as f32 + 0.5, (y - cy) as f32 + 0.5);
                if (lx + ly < c) != first {
                    continue;
                }
                let b = bary(Vec2::new(x as f32 + 0.5, y as f32 + 0.5), tri);
                let p = m.pos[k[0]] * b.x + m.pos[k[1]] * b.y + m.pos[k[2]] * b.z;
                let nn = (m.nrm[k[0]] * b.x + m.nrm[k[1]] * b.y + m.nrm[k[2]] * b.z).normalize_or(Vec3::Y);
                let t0 = tv(k[0]) * b.x + tv(k[1]) * b.y + tv(k[2]) * b.z;
                let tt = (t0 - nn * nn.dot(t0)).normalize_or(nn.any_orthonormal_vector());
                let bb = nn.cross(tt);
                let (nh, hg, ao, err, miss) = match bvh.near(p, nn, maxd) {
                    Some((d, tr, u, v)) => (bvh.normal_at(tr, u, v), d, bvh.lerp(ao0, tr, u, v), d.abs(), None),
                    None => (nn, 0.0, 1.0, maxd, Some(p)),
                };
                let mut ts = Vec3::new(nh.dot(tt), nh.dot(bb), nh.dot(nn));
                ts.z = ts.z.max(0.1);
                let ts = ts.normalize();
                out.push((y * w + x, [enc(ts.x), enc(ts.y), enc(ts.z), 255], [(ao.clamp(0.0, 1.0) * 255.0 + 0.5) as u8, enc(hg / maxd), 0, 255], err, miss));
            }
        }
        out
    });
    let n = (w * h) as usize;
    let (mut nrm, mut aux, mut set) = (vec![0u8; n * 4], vec![0u8; n * 4], vec![false; n]);
    let mut errs: Vec<(f32, f32)> = Vec::new();
    let dump = std::env::var("WP_BAKE_DUMP").is_ok();
    let mut st: std::collections::BTreeMap<(u32, bool), [f64; 4]> = std::collections::BTreeMap::new();
    let mut bins: std::collections::BTreeMap<(i32, i32, i32), f64> = std::collections::BTreeMap::new();
    for (t, list) in texels.iter().enumerate() {
        let (mic, area, cls) = info[t];
        let wt = area / list.len().max(1) as f32;
        for (i, a, b, e, miss) in list {
            let i = *i as usize;
            nrm[i * 4..i * 4 + 4].copy_from_slice(a);
            aux[i * 4..i * 4 + 4].copy_from_slice(b);
            set[i] = true;
            if !mic {
                errs.push((*e, wt));
            }
            if dump {
                let s = st.entry((cls, mic)).or_insert([0.0; 4]);
                s[0] += 1.0;
                s[1] += wt as f64;
                s[3] += (wt * e) as f64;
                if let Some(p) = miss {
                    s[2] += wt as f64;
                    *bins.entry(((p.x / 0.2).floor() as i32, (p.y / 0.2).floor() as i32, (p.z / 0.2).floor() as i32)).or_insert(0.0) += wt as f64;
                }
            }
        }
    }
    dilate(&mut [&mut nrm, &mut aux], &mut set, w, h, 2, &[[128, 128, 255, 255], [255, 128, 0, 255]]);
    errs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = errs.iter().map(|e| e.1 as f64).sum();
    lv.err = errs.last().map_or(0.0, |e| e.0);
    let mut acc = 0.0f64;
    for (e, wt) in &errs {
        acc += *wt as f64;
        if acc >= 0.98 * total {
            lv.err = *e;
            break;
        }
    }
    if dump {
        println!("BAKEDUMP level: {} tris, maxd {:.1} mm, err (area p98, no micro) {:.2} mm", low.tris(), maxd * 1000.0, lv.err * 1000.0);
        for ((cl, mic), s) in &st {
            let name = super::class::NAMES.get(*cl as usize).copied().unwrap_or("?");
            println!("BAKEDUMP   {name:>9} micro {} texels {:>8} area {:.4} m2 miss {:5.1}% mean {:.2} mm", *mic as u8, s[0] as u64, s[1], 100.0 * s[2] / s[1].max(1e-12), 1000.0 * s[3] / s[1].max(1e-12));
        }
        let mut bv: Vec<_> = bins.into_iter().collect();
        bv.sort_by(|a, b| b.1.total_cmp(&a.1));
        for ((x, y, z), a) in bv.iter().take(8) {
            println!("BAKEDUMP   miss near ({:.1}, {:.1}, {:.1}) m: {:.5} m2", *x as f32 * 0.2 + 0.1, *y as f32 * 0.2 + 0.1, *z as f32 * 0.2 + 0.1, a);
        }
    }
    lv.maps = Some(Maps { w, h, nrm, aux, alb: Vec::new() });
    lv
}

/// The mesh's triangles less micro geometry (fibres, fuzz, pills).
fn surface_tris(m: &CMesh) -> Vec<u32> {
    m.idx.chunks_exact(3).filter(|t| !(micro(m.col[t[0] as usize][3]) && micro(m.col[t[1] as usize][3]) && micro(m.col[t[2] as usize][3]))).flatten().copied().collect()
}

/// Area-weighted 98th percentile of `f` at the triangle centroids (sampled to ~120k).
fn area_p98(m: &CMesh, f: &(dyn Fn(Vec3) -> f32 + Sync)) -> f32 {
    let nt = m.tris();
    if nt == 0 {
        return 0.0;
    }
    let step = (nt / 120_000).max(1);
    let mut v: Vec<(f32, f32)> = par_map(nt.div_ceil(step), |k| {
        let t = k * step;
        let (a, b, c) = (m.pos[m.idx[t * 3] as usize], m.pos[m.idx[t * 3 + 1] as usize], m.pos[m.idx[t * 3 + 2] as usize]);
        (f((a + b + c) / 3.0), 0.5 * (b - a).cross(c - a).length())
    });
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = v.iter().map(|e| e.1 as f64).sum();
    let mut acc = 0.0f64;
    for (e, w) in &v {
        acc += *w as f64;
        if acc >= 0.98 * total {
            return *e;
        }
    }
    v.last().map_or(0.0, |e| e.0)
}

/// Facet error of a low level against LOD0 (m): the closest-surface distance both ways (low
/// surface to LOD0, and LOD0 to the low surface, so dropped forms count), area-weighted 98th
/// percentiles, micro geometry left out, searched within `rmax`. `hb` and `hs` are LOD0's
/// surface BVH and mesh. (Along-normal rays miss on thin multi-layer edges: felt over board,
/// liners over flutes; they still bake the maps.)
pub fn level_err(low: &CMesh, hb: &Bvh, hs: &CMesh, rmax: f32) -> f32 {
    let keep = surface_tris(low);
    if keep.is_empty() {
        return 0.0;
    }
    let ls = CMesh { idx: keep, ..low.clone() };
    let lb = Bvh::new(&ls);
    let fwd = area_p98(&ls, &|p| hb.closest(p, rmax));
    let rev = area_p98(hs, &|p| lb.closest(p, rmax));
    if std::env::var("WP_BAKE_DUMP").is_ok() {
        println!("BAKEDUMP err (closest surface, area p98) low->LOD0 {:.2} mm, LOD0->low {:.2} mm, {} surface tris, rmax {:.0} mm", fwd * 1000.0, rev * 1000.0, ls.tris(), rmax * 1000.0);
    }
    fwd.max(rev)
}

fn srgb(x: f32) -> u8 {
    let x = x.clamp(0.0, 1.0);
    let s = if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5) as u8
}

/// The impostor: three vertical cards (0, 60, 120 degrees) through the bounds centre, two-sided,
/// each side ray-cast orthographically from LOD0 (albedo = tint x AO, normal, coverage).
pub fn impostor(hi: &CMesh, bvh: &Bvh, ao0: &[f32]) -> Level {
    const RES: u32 = 160;
    let (lo, hv) = hi.bounds();
    let (ctr, ext) = ((lo + hv) * 0.5, hv - lo);
    let (w, h) = (RES * 6, RES);
    let n = (w * h) as usize;
    let (mut alb, mut nrm, mut aux, mut set) = (vec![0u8; n * 4], vec![0u8; n * 4], vec![0u8; n * 4], vec![false; n]);
    let mut m = CMesh::default();
    let (mut uv1, mut tan) = (Vec::new(), Vec::new());
    for card in 0..3u32 {
        let a = card as f32 * std::f32::consts::PI / 3.0;
        let nk = Vec3::new(-a.sin(), 0.0, a.cos());
        let hw = 0.5 * (ext.x * a.cos().abs() + ext.z * a.sin().abs()) + 1e-3;
        let hh = 0.5 * ext.y + 1e-3;
        let depth = 0.5 * (ext.x * a.sin().abs() + ext.z * a.cos().abs()) + 0.01;
        for side in 0..2u32 {
            let nn = if side == 0 { nk } else { -nk };
            let tt = Vec3::Y.cross(nn);
            let col0 = (card * 2 + side) * RES;
            let rows: Vec<Vec<(usize, [u8; 4], [u8; 4], [u8; 4])>> = par_map(RES as usize, |y| {
                let mut out = Vec::new();
                for x in 0..RES {
                    let fx = (x as f32 + 0.5) / RES as f32 * 2.0 - 1.0;
                    let fy = 1.0 - (y as f32 + 0.5) / RES as f32 * 2.0;
                    let p = ctr + tt * (fx * hw) + Vec3::Y * (fy * hh) + nn * depth;
                    if let Some((_, t, u, v)) = bvh.hit(p, -nn, 2.0 * depth) {
                        let nh = bvh.normal_at(t, u, v);
                        let ao = bvh.lerp(ao0, t, u, v).clamp(0.0, 1.0);
                        let c = bvh.tint_at(t, u, v) * ao;
                        let ts = Vec3::new(nh.dot(tt), nh.dot(Vec3::Y), nh.dot(nn).max(0.1)).normalize();
                        out.push((y * w as usize + (col0 + x) as usize, [srgb(c.x), srgb(c.y), srgb(c.z), 255], [enc(ts.x), enc(ts.y), enc(ts.z), 255], [(ao * 255.0) as u8, 128, 0, 255]));
                    }
                }
                out
            });
            for (i, a4, n4, x4) in rows.iter().flatten() {
                alb[i * 4..i * 4 + 4].copy_from_slice(a4);
                nrm[i * 4..i * 4 + 4].copy_from_slice(n4);
                aux[i * 4..i * 4 + 4].copy_from_slice(x4);
                set[*i] = true;
            }
            let base = m.pos.len() as u32;
            for (fx, fy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                m.pos.push(ctr + tt * (fx * hw) + Vec3::Y * (fy * hh));
                m.nrm.push(nn);
                m.col.push([1.0, 1.0, 1.0, 1.0]);
                m.uv.push(Vec2::new(fx * hw, fy * hh));
                uv1.push(Vec2::new((col0 as f32 + (fx * 0.5 + 0.5) * RES as f32) / w as f32, 0.5 - fy * 0.5));
                tan.push([tt.x, tt.y, tt.z, 1.0]);
            }
            m.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    // the colour bleeds out under the cut-out edge (coverage stays 0 there)
    let cov = set.clone();
    dilate(&mut [&mut alb, &mut nrm, &mut aux], &mut set, w, h, 3, &[[0, 0, 0, 0], [128, 128, 255, 255], [255, 128, 0, 255]]);
    for (i, c) in cov.iter().enumerate() {
        if !*c {
            alb[i * 4 + 3] = 0;
        }
    }
    Level { m, uv1, tan, maps: Some(Maps { w, h, nrm, aux, alb }), err: 0.5 * ext.max_element() }
}

fn cache_path(key: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("WP_CRAFT_CACHE").unwrap_or_else(|_| "target/craft_bake".into())).join(key)
}

fn save(key: &str, mp: &Maps, err: f32) {
    let mut b = Vec::with_capacity(16 + mp.nrm.len() * 2 + mp.alb.len());
    for x in [mp.w, mp.h, err.to_bits(), mp.alb.len() as u32] {
        b.extend(x.to_le_bytes());
    }
    b.extend(&mp.nrm);
    b.extend(&mp.aux);
    b.extend(&mp.alb);
    let p = cache_path(key);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, b);
}

fn load(key: &str) -> Option<(Maps, f32)> {
    let b = std::fs::read(cache_path(key)).ok()?;
    let word = |i: usize| b.get(i * 4..i * 4 + 4).and_then(|s| s.try_into().ok()).map(u32::from_le_bytes);
    let (w, h, e, al) = (word(0)?, word(1)?, f32::from_bits(word(2)?), word(3)? as usize);
    let n = (w * h * 4) as usize;
    if b.len() != 16 + 2 * n + al {
        return None;
    }
    Some((Maps { w, h, nrm: b[16..16 + n].to_vec(), aux: b[16 + n..16 + 2 * n].to_vec(), alb: b[16 + 2 * n..].to_vec() }, e))
}

fn save_f32(key: &str, v: &[f32]) {
    let p = cache_path(key);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
}

fn load_f32(key: &str, n: usize) -> Option<Vec<f32>> {
    let b = std::fs::read(cache_path(key)).ok()?;
    (b.len() == n * 4).then(|| b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

/// One body of a piece (0 = the static mesh, then each chain segment): its levels (LOD0 first,
/// the impostor last when it has one), bounds, switch distances and draw end (m).
pub struct Body {
    pub levels: Vec<Level>,
    pub seg: Option<(usize, usize)>,
    pub lo: Vec3,
    pub hi: Vec3,
    pub switch: Vec<f32>,
    pub end: f32,
}

/// A piece's bodies and its LOD0 build (chain rest shapes, focus points, note).
pub struct Set {
    pub bodies: Vec<Body>,
    pub built: Built,
    pub cached: bool,
    pub ms: f32,
}

/// The atlas cell (texels per triangle leg) a level needs: about one texel per pixel at the
/// nearest distance it draws from (its switch less half the bounds), from its area-weighted
/// triangle size; 8 (the C1c atlas) with sharing off.
fn cell_for(ml: &CMesh, err: f32, radius: f32) -> u32 {
    if !super::share_on() {
        return 8;
    }
    let d = (lod::switch_px(err, radius) - 0.5 * radius).max(0.25);
    let (mut a1, mut a2) = (0.0f64, 0.0f64);
    for t in ml.idx.chunks_exact(3) {
        let (p0, p1, p2) = (ml.pos[t[0] as usize], ml.pos[t[1] as usize], ml.pos[t[2] as usize]);
        let a = 0.5 * (p1 - p0).cross(p2 - p0).length() as f64;
        a1 += a;
        a2 += a * a;
    }
    let leg = (2.0 * a2 / a1.max(1e-12)).sqrt() as f32;
    let need = 1.25 * leg * lod::PX_PER_RAD / d;
    [2u32, 3, 4, 6, 8].into_iter().find(|c| *c as f32 >= need).unwrap_or(8)
}

/// A cheap fingerprint of a mesh (counts and a sample of positions) for the cache keys.
fn mhash(m: &CMesh) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    let mut add = |x: u32| h = (h ^ x).wrapping_mul(0x0100_0193);
    add(m.idx.len() as u32);
    add(m.pos.len() as u32);
    for p in m.pos.iter().step_by(97) {
        add(p.x.to_bits());
        add(p.y.to_bits());
        add(p.z.to_bits());
    }
    h
}

fn body_mesh(b: &Built, bi: usize) -> Option<CMesh> {
    if bi == 0 {
        return Some(b.mesh.clone());
    }
    b.chains.iter().flat_map(|c| c.segs.iter()).nth(bi - 1).cloned()
}

fn seg_of(b: &Built, bi: usize) -> Option<(usize, usize)> {
    let mut k = bi.checked_sub(1)?;
    for (ci, c) in b.chains.iter().enumerate() {
        if k < c.segs.len() {
            return Some((ci, k));
        }
        k -= c.segs.len();
    }
    None
}

/// Builds every level of every body, bakes (or loads) the maps and sets the switches.
pub fn lods(spec: &Spec) -> Result<Set, String> {
    let t0 = std::time::Instant::now();
    let b0 = super::build(spec, DETAILS[0]).ok_or_else(|| format!("no craft kind '{}' (craft.kinds lists them)", spec.kind))?;
    let lows: Vec<Built> = DETAILS[1..].iter().filter_map(|&d| super::build(spec, d)).collect();
    let nb = 1 + b0.chains.iter().map(|c| c.segs.len()).sum::<usize>();
    let key = spec.hash();
    let mut cached = true;
    let mut bodies = Vec::new();
    for bi in 0..nb {
        let Some(mut m0) = body_mesh(&b0, bi) else { continue };
        if m0.idx.is_empty() {
            continue;
        }
        let (lo, hi) = m0.bounds();
        let diag = (hi - lo).length().max(1e-3);
        let maxd = (0.005 * diag).clamp(0.004, 0.03);
        let tag = format!("{key:016x}_b{bi}_{:08x}", mhash(&m0));
        let heavy = m0.tris() > 2000;
        let (ao0, levels, imp) = {
            let bvh = Bvh::new(&m0);
            // the facet error measures against LOD0's surface (micro geometry out), closest point
            let s0 = surface_tris(&m0);
            let m0s = (s0.len() < m0.idx.len()).then(|| CMesh { idx: s0, ..m0.clone() });
            let sbo = m0s.as_ref().map(Bvh::new);
            let (sb, hs) = (sbo.as_ref().unwrap_or(&bvh), m0s.as_ref().unwrap_or(&m0));
            let rmax = (0.1 * diag).clamp(0.01, 0.25);
            let ao0 = match load_f32(&format!("{tag}_ao.bin"), m0.pos.len()) {
                Some(v) => v,
                None => {
                    cached = false;
                    let v = vertex_ao(&m0, &bvh, (0.03 * diag).clamp(0.01, 0.15));
                    save_f32(&format!("{tag}_ao.bin"), &v);
                    v
                }
            };
            let mut levels: Vec<Level> = Vec::new();
            let mut prev = m0.tris();
            for (k, b) in lows.iter().enumerate() {
                let Some(ml) = body_mesh(b, bi) else { break };
                if ml.idx.is_empty() || ml.tris() * 10 > prev * 8 {
                    continue;
                }
                prev = ml.tris();
                if heavy {
                    // the error first: it sets where the level starts to draw, and so its texels
                    let ek = format!("{tag}_l{}_{:08x}_err.bin", k + 1, mhash(&ml));
                    let err = match load_f32(&ek, 1) {
                        Some(v) => v[0],
                        None => {
                            cached = false;
                            let e = level_err(&ml, sb, hs, rmax);
                            save_f32(&ek, &[e]);
                            e
                        }
                    };
                    let err = err.max(b.err_m.unwrap_or(0.0));
                    let cmax = cell_for(&ml, err, 0.5 * diag);
                    let ck = format!("{tag}_l{}_{:08x}_c{cmax}.bin", k + 1, mhash(&ml));
                    let mut lv = match load(&ck) {
                        Some((mp, _)) => {
                            let (mut lv, ..) = unindex(&ml, cmax);
                            lv.maps = Some(mp);
                            lv
                        }
                        None => {
                            cached = false;
                            let lv = bake_level(&ml, &bvh, &ao0, maxd, cmax);
                            if let Some(mp) = &lv.maps {
                                save(&ck, mp, err);
                            }
                            lv
                        }
                    };
                    lv.err = err;
                    levels.push(lv);
                } else {
                    let err = level_err(&ml, sb, hs, rmax).max(b.err_m.unwrap_or(0.0));
                    levels.push(Level { m: ml, uv1: Vec::new(), tan: Vec::new(), maps: None, err });
                }
            }
            let imp = (heavy && bi == 0).then(|| {
                let ck = format!("{tag}_imp.bin");
                match load(&ck) {
                    Some((mp, err)) => {
                        let mut lv = impostor_geo(&m0);
                        lv.maps = Some(mp);
                        lv.err = err;
                        lv
                    }
                    None => {
                        cached = false;
                        let lv = impostor(&m0, &bvh, &ao0);
                        if let Some(mp) = &lv.maps {
                            save(&ck, mp, lv.err);
                        }
                        lv
                    }
                }
            });
            (ao0, levels, imp)
        };
        for (i, c) in m0.col.iter_mut().enumerate() {
            // fibres are thin and let light through: their own AO only shades them lightly
            let k = if micro(c[3].fract() / 0.999) { 0.35 } else { 0.85 };
            c[3] = c[3].floor() + (1.0 - k * (1.0 - ao0[i])).clamp(0.0, 1.0) * 0.999;
        }
        let radius = 0.5 * diag;
        let mut switch: Vec<f32> = levels.iter().map(|l| lod::switch_px(l.err, radius)).collect();
        let mut all = vec![Level { m: m0, uv1: Vec::new(), tan: Vec::new(), maps: None, err: 0.0 }];
        all.extend(levels);
        if let Some(im) = imp {
            switch.push(lod::size_px(diag, 64.0).max(switch.last().copied().unwrap_or(0.0) + 2.0));
            all.push(im);
        }
        bodies.push(Body { levels: all, seg: seg_of(&b0, bi), lo, hi, switch, end: lod::size_px(diag, 1.5) });
    }
    Ok(Set { bodies, built: b0, cached, ms: t0.elapsed().as_secs_f32() * 1000.0 })
}

/// The impostor's cards for a mesh (laid from its bounds as `impostor` does), maps left out: an
/// empty BVH, so no ray hits.
fn impostor_geo(hi: &CMesh) -> Level {
    let (lo, h) = hi.bounds();
    let corners = CMesh { pos: vec![lo, h], ..Default::default() };
    let empty = CMesh::default();
    let mut lv = impostor(&corners, &Bvh::new(&empty), &[]);
    lv.maps = None;
    lv
}
