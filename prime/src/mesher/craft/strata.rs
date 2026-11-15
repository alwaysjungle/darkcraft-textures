//! The craft strata and felt geometry (the design is in mod.rs). Everything is cut from smooth
//! scalar fields on a sub-grid (Catmull-Rom of the voxel density per sheet, of the painted
//! materials and of the decay field) whose border samples are bit-identical in both neighbouring
//! chunks, and every displacement is a function of the world position, so chunks meet without
//! seams. Output: building-format vertices (layer in uv.x, a packed tint in uv.y >= 1000, AO in
//! color.r, tone color.g, the decay in color.b (the shader colours it); board faces carry the
//! flute code and the height within the board in uv_b).
use super::{Rp, Skin, Snap, PALETTE};
use crate::mesher::{MeshData, Pad};
use crate::voxel::{family, Family, CS, VOXEL};
use bevy::math::{IVec3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// voxel columns -1..=CS+1
const G: i32 = CS + 3;
/// felt thickness and roll radius (m): 2.5 mm craft felt at the 1 mm = 1 cm scale
const TF: f32 = 0.025;
/// paper skin (m)
const TP: f32 = 0.006;
/// the flute cavities are real geometry inside R0 (m) of the camera, fading from R0F
const R0: f32 = 7.0;
const R0F: f32 = 4.5;
/// panel faces: flute geometry inside RP0 (m) of the camera, at half density out to RP1
const RP0: f32 = 9.0;
const RP1: f32 = 18.0;

#[inline]
fn gi(x: i32, z: i32) -> usize {
    ((x + 1) + G * (z + 1)) as usize
}

/// Panel faces of a chunk's columns (-1..=CS+1): the face band round each column (the lowest and
/// highest top in its 3x3), the column's own top, and whether it is cut as one vertical wrap (a
/// panel region with a face of at least 1.5 sheets, or an auto region with a rise of `auto_h`
/// within one column: tall and steep).
struct FaceCols {
    lo: Vec<f32>,
    hi: Vec<f32>,
    t: Vec<f32>,
    on: Vec<bool>,
}

fn face_cols(s: &Snap, o: IVec3) -> Option<FaceCols> {
    let tw = CS + 5;
    if s.tops.len() != (tw * tw) as usize {
        return None;
    }
    let top = |x: i32, z: i32| s.tops[((x + 2) + tw * (z + 2)) as usize];
    let n = (G * G) as usize;
    let mut f = FaceCols { lo: vec![0.0; n], hi: vec![0.0; n], t: vec![0.0; n], on: vec![false; n] };
    for z in -1..=CS + 1 {
        for x in -1..=CS + 1 {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let v = top(x + dx, z + dz);
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            let i = gi(x, z);
            let rp = s.region(((o.x + x) as f32 + 0.5) * VOXEL, ((o.z + z) as f32 + 0.5) * VOXEL);
            f.lo[i] = lo;
            f.hi[i] = hi;
            f.t[i] = top(x, z);
            f.on[i] = match rp.face {
                1 => hi - lo >= 1.5 * s.step,
                2 => hi - lo >= rp.auto_h,
                _ => false,
            };
        }
    }
    Some(f)
}

#[derive(Clone, Copy)]
struct Tap {
    i: i32,
    w: [f32; 4],
    d: [f32; 4],
}

/// Catmull-Rom weights (and their derivatives) at x in voxel units: taps i-1..=i+2, i in 0..CS.
fn tap(x: f32) -> Tap {
    let i = (x.floor() as i32).clamp(0, CS - 1);
    let t = x - i as f32;
    let (t2, t3) = (t * t, t * t * t);
    Tap {
        i,
        w: [(-t + 2.0 * t2 - t3) * 0.5, (2.0 - 5.0 * t2 + 3.0 * t3) * 0.5, (t + 4.0 * t2 - 3.0 * t3) * 0.5, (-t2 + t3) * 0.5],
        d: [(-1.0 + 4.0 * t - 3.0 * t2) * 0.5, (-10.0 * t + 9.0 * t2) * 0.5, (1.0 + 8.0 * t - 9.0 * t2) * 0.5, (-2.0 * t + 3.0 * t2) * 0.5],
    }
}

/// Cubic B-spline weights (smooth, approximating) for the painted materials and the decay field:
/// their edges round off instead of following the 0.5 m cells (same taps, so chunk borders agree).
fn tap_b(x: f32) -> Tap {
    let i = (x.floor() as i32).clamp(0, CS - 1);
    let t = x - i as f32;
    let (t2, t3, u) = (t * t, t * t * t, 1.0 - t);
    Tap {
        i,
        w: [u * u * u / 6.0, (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0, (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0, t3 / 6.0],
        d: [-u * u * 0.5, (3.0 * t2 - 4.0 * t) * 0.5, (-3.0 * t2 + 2.0 * t + 1.0) * 0.5, t2 * 0.5],
    }
}

fn eval(g: &[f32], x: f32, z: f32) -> (f32, Vec2) {
    eval_t(g, x, z, tap)
}

fn eval_b(g: &[f32], x: f32, z: f32) -> (f32, Vec2) {
    eval_t(g, x, z, tap_b)
}

/// Value and gradient (per voxel) of a column grid at local voxel coordinates.
fn eval_t(g: &[f32], x: f32, z: f32, tf: fn(f32) -> Tap) -> (f32, Vec2) {
    let (tx, tz) = (tf(x), tf(z));
    let (mut v, mut gx, mut gz) = (0.0, 0.0, 0.0);
    for n in 0..4 {
        let zz = tz.i - 1 + n as i32;
        for m in 0..4 {
            let gv = g[gi(tx.i - 1 + m as i32, zz)];
            v += tx.w[m] * tz.w[n] * gv;
            gx += tx.d[m] * tz.w[n] * gv;
            gz += tx.w[m] * tz.d[n] * gv;
        }
    }
    (v, Vec2::new(gx, gz))
}

struct F2 {
    v: Vec<f32>,
    gx: Vec<f32>,
    gz: Vec<f32>,
}

/// signed distance (m, + inside) from a field's 0.5 level, from its value and gradient
fn sdv(v: f32, g: Vec2) -> f32 {
    ((v - 0.5) * VOXEL / g.length().max(0.05)).clamp(-1.0, 1.0)
}

fn sd(f: &F2, i: usize) -> f32 {
    sdv(f.v[i], Vec2::new(f.gx[i], f.gz[i]))
}

fn h2(x: i32, z: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (z as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xff_ffff) as f32 / 16_777_215.0
}

fn vn(p: Vec2, s: u32) -> f32 {
    let (fx, fz) = (p.x.floor(), p.y.floor());
    let (ix, iz) = (fx as i32, fz as i32);
    let (tx, tz) = (p.x - fx, p.y - fz);
    let (ux, uz) = (tx * tx * (3.0 - 2.0 * tx), tz * tz * (3.0 - 2.0 * tz));
    let (a, b, c, d) = (h2(ix, iz, s), h2(ix + 1, iz, s), h2(ix, iz + 1, s), h2(ix + 1, iz + 1, s));
    a + (b - a) * ux + (c - a) * uz + (a - b - c + d) * ux * uz
}

fn fbm(p: Vec2, s: u32) -> f32 {
    0.5 * vn(p, s) + 0.3 * vn(p * 2.03 + Vec2::new(5.2, 1.3), s ^ 0x55) + 0.2 * vn(p * 4.1 + Vec2::new(2.7, 9.1), s ^ 0xaa)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn lin(c: [f32; 3]) -> Vec3 {
    Vec3::new(c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2))
}

/// A linear tint (0..2 per channel) as the shader's code (uv.y): 1000 + 6-6-6 bits of sqrt(c / 2).
fn pack(c: Vec3) -> f32 {
    let q = |v: f32| ((v.max(0.0) * 0.5).sqrt() * 63.0).round().clamp(0.0, 63.0) as u32;
    1000.0 + ((q(c.x) << 12) | (q(c.y) << 6) | q(c.z)) as f32
}

/// `pack` plus the craft2 set slot (tex.rs SLOTS) in bits 18-20: the shader samples that set.
fn pack_s(c: Vec3, slot: u8) -> f32 {
    pack(c) + (((slot & 7) as u32) << 18) as f32
}

/// Droop (m) of a sheet at a point `sd` m in from its edge (water damage).
fn sag_at(rp: &Rp, w: Vec2, dec: f32, sd: f32) -> f32 {
    if dec <= 0.0 {
        return 0.0;
    }
    rp.sag * dec.powf(1.5) * (0.5 + vn(w * 0.9, 33)) * (-(sd.max(0.0)) / 0.35).exp()
}

fn char_at(w: Vec2, dec: f32) -> f32 {
    smooth(0.55, 0.9, dec) * smooth(0.4, 0.7, vn(w * 0.8, 51))
}

/// Felt pillowing (m): soft bumps over the piece.
fn pillow(w: Vec2) -> f32 {
    0.007 * (fbm(w * 0.9, 91) - 0.5) * 2.0 + 0.002 * (vn(w * 3.1, 92) - 0.5)
}

/// The felt field (m, + where the felt's flat top is): inset from the sheet edge and from the
/// material boundary, moth holes from the decay; the roll (radius t) lies just outside.
fn felt_g(sda: f32, sdi: f32, dec: f32, w: Vec2, inset: f32, t: f32, seed: u32) -> f32 {
    let hole = if dec > 0.0 { (0.62 - dec * (0.4 + 0.8 * fbm(w * 1.7, 0xa11e))) * 0.5 } else { 1.0 };
    (sda - inset - t).min(sdi - 0.004 - t).min(hole - t) + 0.006 * (vn(w * 7.0, seed ^ 0xf17) - 0.5)
}

/// The inside polygons (field >= 0) of a cell: corners q0..q3 in ring order; points flagged
/// `true` are crossings (an edge crossing is interpolated from its lower endpoint, so both cells
/// sharing the edge get the same point).
fn polys_of(q: [Vec2; 4], v: [f32; 4]) -> Vec<Vec<(Vec2, bool)>> {
    let ins = v.map(|x| x >= 0.0);
    let cnt = ins.iter().filter(|b| **b).count();
    if cnt == 0 {
        return Vec::new();
    }
    if cnt == 4 {
        return vec![q.iter().map(|p| (*p, false)).collect()];
    }
    let cross = |i: usize, j: usize| -> Vec2 {
        let (mut pa, mut va, mut pb, mut vb) = (q[i], v[i], q[j], v[j]);
        if (pa.x, pa.y) > (pb.x, pb.y) {
            std::mem::swap(&mut pa, &mut pb);
            std::mem::swap(&mut va, &mut vb);
        }
        let t = (va / (va - vb)).clamp(0.0, 1.0);
        pa + (pb - pa) * t
    };
    if cnt == 2 && ins[0] == ins[2] && (v[0] + v[1] + v[2] + v[3]) < 0.0 {
        // separated saddle: a triangle round each inside corner
        return (0..4)
            .filter(|&j| ins[j])
            .map(|j| {
                let (jp, jn) = ((j + 3) % 4, (j + 1) % 4);
                vec![(cross(jp, j), true), (q[j], false), (cross(j, jn), true)]
            })
            .collect();
    }
    let mut ring = Vec::with_capacity(8);
    for j in 0..4 {
        let jn = (j + 1) % 4;
        if ins[j] {
            ring.push((q[j], false));
        }
        if ins[j] != ins[jn] {
            ring.push((cross(j, jn), true));
        }
    }
    vec![ring]
}

/// A cut-edge column of a sheet: where the wall stands and how it is damaged.
#[derive(Clone, Copy)]
struct Col {
    /// local metres (xz) of the face, torn and overhung
    base: Vec2,
    /// outward normal (xz)
    n: Vec2,
    /// world xz before the tear
    w: Vec2,
    dec: f32,
    sag: f32,
    charr: f32,
    curl: f32,
    /// the top edge (shared with the sheet's cap)
    top: Vec3,
    /// panel faces: the panel (sector + 16 * slot), the run coordinate (m), a glued seam column
    pid: i32,
    u: f32,
    glue: bool,
}

/// The panel of a face point: the 16th of a turn its normal faces (each panel is one board facing
/// one way) and its slot along that board's run (`pw` wide); `u` is the run coordinate (m). A
/// forced panel (a seam column) keeps its board's frame past the change.
fn panel_frame(w: Vec2, n: Vec2, pw: f32, force: Option<i32>) -> (i32, f32) {
    let sec = match force {
        Some(id) => id.rem_euclid(16),
        None => ((n.y.atan2(n.x) / (TAU / 16.0)).round() as i32).rem_euclid(16),
    };
    let a = sec as f32 * (TAU / 16.0);
    let u = w.dot(Vec2::new(-a.sin(), a.cos()));
    let slot = match force {
        Some(id) => id.div_euclid(16),
        None => (u / pw).floor() as i32,
    };
    (sec + 16 * slot, u)
}

#[derive(Clone, Copy, PartialEq)]
enum K {
    Face,
    Up,
    Down,
}

/// One horizontal strip of a wall at one column: bottom and top vertex.
#[derive(Clone, Copy)]
struct Band {
    pa: Vec3,
    pb: Vec3,
    kind: K,
    nrm: Vec3,
    aoa: f32,
    aob: f32,
    va: f32,
    vb: f32,
    code: f32,
    relief: f32,
    tone: f32,
    ta: f32,
    tb: f32,
}

#[derive(Clone, Copy)]
struct CapV {
    p: Vec3,
    n: Vec3,
    tint: f32,
    tone: f32,
    layer: u8,
    corner: bool,
    dec: f32,
}

struct Sl<'a> {
    k: i32,
    yb: f32,
    yt: f32,
    ga: &'a [f32],
    seed: u32,
}

struct Felt {
    mat: u8,
    g: Vec<f32>,
    ind: Vec<f32>,
    t: f32,
}

struct Cx<'a> {
    /// panel faces of the chunk's columns (None: no panel or auto face here)
    fc: Option<FaceCols>,
    s: &'a Snap,
    np: usize,
    hs: f32,
    taps: Vec<Tap>,
    tb: Vec<Tap>,
    ov: Vec3,
    m: MeshData,
}

impl Cx<'_> {
    /// The column (-1..=CS+1) under world xz `w`.
    fn face_i(&self, w: Vec2) -> Option<usize> {
        let x = ((w.x - self.ov.x) / VOXEL).floor() as i32;
        let z = ((w.y - self.ov.z) / VOXEL).floor() as i32;
        ((-1..=CS + 1).contains(&x) && (-1..=CS + 1).contains(&z)).then(|| gi(x, z))
    }

    /// Whether the face at world xz `w` is a vertical panel wrap: panel regions always, auto
    /// regions where the column's face is tall and steep enough.
    fn pan(&self, rp: &Rp, w: Vec2) -> bool {
        rp.face == 1 || (rp.face == 2 && self.fc.as_ref().zip(self.face_i(w)).is_some_and(|(f, i)| f.on[i]))
    }

    /// The top of the face band at world xz `w` (its highest column top).
    fn face_top(&self, w: Vec2) -> Option<f32> {
        self.fc.as_ref().zip(self.face_i(w)).map(|(f, i)| f.hi[i])
    }

    fn upsample(&self, g: &[f32]) -> F2 {
        self.up(g, &self.taps)
    }

    fn upsample_b(&self, g: &[f32]) -> F2 {
        self.up(g, &self.tb)
    }

    fn up(&self, g: &[f32], taps: &[Tap]) -> F2 {
        let (np, gn) = (self.np, G as usize);
        let (mut rx, mut dx) = (vec![0f32; np * gn], vec![0f32; np * gn]);
        for zr in 0..gn {
            for (a, t) in taps.iter().enumerate() {
                let (mut s, mut d) = (0.0, 0.0);
                for m in 0..4 {
                    let gv = g[(t.i + m as i32) as usize + gn * zr];
                    s += t.w[m] * gv;
                    d += t.d[m] * gv;
                }
                rx[a + np * zr] = s;
                dx[a + np * zr] = d;
            }
        }
        let mut f = F2 { v: vec![0.0; np * np], gx: vec![0.0; np * np], gz: vec![0.0; np * np] };
        for (c, t) in taps.iter().enumerate() {
            for a in 0..np {
                let (mut s, mut sx, mut sz) = (0.0, 0.0, 0.0);
                for m in 0..4 {
                    let r = a + np * (t.i + m as i32) as usize;
                    s += t.w[m] * rx[r];
                    sx += t.w[m] * dx[r];
                    sz += t.d[m] * rx[r];
                }
                let k = a + np * c;
                f.v[k] = s;
                f.gx[k] = sx;
                f.gz[k] = sz;
            }
        }
        f
    }

    fn lm(&self, p: Vec2) -> Vec2 {
        (p + Vec2::splat(0.5)) * VOXEL
    }

    fn wxz(&self, p: Vec2) -> Vec2 {
        Vec2::new(self.ov.x, self.ov.z) + self.lm(p)
    }

    fn pt(&self, a: usize, c: usize) -> Vec2 {
        Vec2::new(a as f32 * self.hs, c as f32 * self.hs)
    }

    fn dec_at(&self, p: Vec2) -> f32 {
        if self.s.any_decay {
            eval_b(&self.s.decay, p.x, p.y).0.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn cam_d(&self, w: Vec2, y: f32) -> f32 {
        (Vec3::new(w.x, y + self.ov.y, w.y) - self.s.cam).length()
    }

    #[allow(clippy::too_many_arguments)]
    fn vtx(&mut self, p: Vec3, n: Vec3, ao: f32, tone: f32, relief: f32, layer: u8, tint: f32, uv1: [f32; 2]) -> u32 {
        let i = self.m.pos.len() as u32;
        self.m.pos.push(p.to_array());
        self.m.nrm.push(n.normalize_or_zero().to_array());
        self.m.col.push([ao, tone, relief, 1.0]);
        self.m.uv0.push([layer as f32, tint]);
        self.m.uv1.push(uv1);
        i
    }

    fn tri(&mut self, a: u32, b: u32, c: u32, want: Vec3) {
        let (pa, pb, pc) = (Vec3::from(self.m.pos[a as usize]), Vec3::from(self.m.pos[b as usize]), Vec3::from(self.m.pos[c as usize]));
        let cr = (pb - pa).cross(pc - pa);
        if cr.length_squared() < 1e-14 {
            return;
        }
        if cr.dot(want) >= 0.0 {
            self.m.idx.extend([a, b, c]);
        } else {
            self.m.idx.extend([a, c, b]);
        }
    }

    /// The board's liner tint at a point (the column's own board material if painted so).
    fn board_lin(&self, cols: &[u8], p: Vec2, rp: &Rp) -> Vec3 {
        lin(PALETTE[self.board_id(cols, p, rp) as usize].srgb)
    }

    /// The board material id at a point (the column's own board if painted so, else the region's).
    fn board_id(&self, cols: &[u8], p: Vec2, rp: &Rp) -> u8 {
        let c = cols[gi((p.x.round() as i32).clamp(-1, CS + 1), (p.y.round() as i32).clamp(-1, CS + 1))];
        if PALETTE[c as usize].skin == Skin::Board { c } else { rp.board }
    }

    fn col_n(&self, sl: &Sl, p: Vec2, n: Vec2) -> Col {
        self.col_f(sl, p, n, None)
    }

    fn col_f(&self, sl: &Sl, p: Vec2, n: Vec2, force: Option<i32>) -> Col {
        let w = self.wxz(p);
        let rp = self.s.region(w.x, w.y);
        let dec = self.dec_at(p);
        let pan = self.pan(rp, w);
        let (pid, u) = if pan { panel_frame(w, n, rp.panel_w, force) } else { (0, 0.0) };
        let d = if pan {
            // one board for the whole face (no per-sheet tear); water damage bulges it slowly
            0.014 * dec * (fbm(w * 0.8, 0x5a9) - 0.5)
        } else {
            let amp = 0.012 + 0.03 * rp.tear + 0.02 * dec;
            (rp.overhang + amp * ((fbm(w * 3.1, sl.seed) - 0.5) * 1.4 + (vn(w * 17.0, sl.seed ^ 9) - 0.5) * 0.6)).clamp(-0.045, 0.06)
        };
        let base = self.lm(p) + n * d;
        let sag = sag_at(rp, w, dec, 0.0);
        let charr = char_at(w, dec);
        let curl = if pan { 0.0 } else { 0.03 * charr };
        let top = Vec3::new(base.x + n.x * curl, sl.yt - sag + curl * 0.6, base.y + n.y * curl);
        Col { base, n, w, dec, sag, charr, curl, top, pid, u, glue: false }
    }

    /// A column at a crossing: its normal from the cubic's gradient (the same in both cells).
    fn col(&self, sl: &Sl, p: Vec2) -> Col {
        let (_, g) = eval(sl.ga, p.x, p.y);
        let n = if g.length_squared() > 1e-12 { -g.normalize() } else { Vec2::X };
        self.col_n(sl, p, n)
    }

    /// The columns of a boundary segment: every 1/6 flute near the camera, else its two ends.
    fn seg_cols(&self, sl: &Sl, p0: Vec2, p1: Vec2) -> Vec<Col> {
        let (c0, c1) = (self.col(sl, p0), self.col(sl, p1));
        let len = (self.lm(p1) - self.lm(p0)).length();
        let mid = (c0.w + c1.w) * 0.5;
        let rp = self.s.region(mid.x, mid.y);
        if self.pan(rp, mid) {
            return self.panel_cols(sl, p0, p1, c0, c1, len, mid, rp.pitch);
        }
        let lam = 1.75 * self.s.step / rp.boards as f32;
        let near = self.s.sub == 4 && self.cam_d(mid, sl.yt) < R0 + 0.5;
        let cnt = if near { ((len / (lam / 6.0)).ceil() as usize).clamp(1, 48) } else { 1 };
        let mut v = Vec::with_capacity(cnt + 1);
        v.push(c0);
        for i in 1..cnt {
            let t = i as f32 / cnt as f32;
            let n = c0.n.lerp(c1.n, t).normalize_or_zero();
            v.push(self.col_n(sl, p0.lerp(p1, t), if n == Vec2::ZERO { c0.n } else { n }));
        }
        v.push(c1);
        v
    }

    /// The bands of one column: per board two liners and the fluted core (cavities recessed near
    /// the camera), a ledge or a delaminated gap between boards.
    #[allow(clippy::too_many_arguments)]
    fn col_bands(&self, sl: &Sl, c: &Col, rp: &Rp, liner: Vec3, bs: u8, near: bool, gaps: bool) -> Vec<Band> {
        let nb = rp.boards as usize;
        let step = self.s.step;
        let gap = if gaps { 0.012 * smooth(0.3, 0.8, c.dec) } else { 0.0 };
        let bt = (step - (nb as f32 - 1.0) * gap) / nb as f32;
        let tl = (bt * 0.12).min(0.0045);
        let tc = (bt * 0.1).min(0.004);
        let amp = (bt * 0.5 - tl - tc * 0.5).max(0.0) * 0.92;
        let lam = 1.75 * bt;
        let f0 = if near { smooth(R0, R0F, self.cam_d(c.w, sl.yb + step * 0.5)) } else { 0.0 };
        let cav = (bt * 0.45).min(0.022) * f0;
        let nrm = Vec3::new(c.n.x, 0.0, c.n.y);
        let core = (liner * 1.18 + Vec3::new(0.02, 0.015, 0.0)).min(Vec3::splat(0.85));
        let at = |off: f32, y: f32| -> Vec3 { Vec3::new(c.base.x + c.n.x * off, y, c.base.y + c.n.y * off) };
        let tint = |base: Vec3, _y: f32, _charr: f32| pack_s(base, bs);
        let mut out = Vec::with_capacity(nb * 10);
        let mut prev: Option<(f32, f32)> = None; // (stagger, top y) of the board below
        for j in 0..nb {
            let top = j + 1 == nb;
            let y0 = sl.yb + j as f32 * (bt + gap) - c.sag;
            let y1 = y0 + bt;
            let sig = if top { 0.0 } else { rp.stagger * 2.0 * (vn(c.w * 5.0, sl.seed ^ (j as u32 * 977)) - 0.5) };
            let ai = (h2(sl.k, j as i32, 0xf17) * 64.0).floor().min(63.0);
            let ang = ai / 64.0 * PI;
            let fw = c.w + c.n * sig;
            let ph = fw.dot(Vec2::new(ang.cos(), ang.sin())) / lam * TAU;
            let yc = (y0 + y1) * 0.5 + amp * ph.sin();
            let code = 2.0 + ai + bt;
            let tone = 0.5 + 0.16 * (h2(sl.k, j as i32, 0x70e) - 0.5);
            let ch = if top { c.charr } else { c.charr * 0.5 };
            let cu = if top { c.curl } else { 0.0 };
            // between this board and the one below: a ledge, or a dark gap when delaminated
            if let Some((ps, py)) = prev {
                if gaps {
                    let back = ps.min(sig) - 0.016;
                    let rows = [(ps, py, 0.7), (back, py, 0.2), (back, y0, 0.2), (sig, y0, 0.7)];
                    let kinds = [K::Up, K::Face, K::Down];
                    for r in 0..3 {
                        let (a, b) = (rows[r], rows[r + 1]);
                        out.push(Band { pa: at(a.0, a.1), pb: at(b.0, b.1), kind: kinds[r], nrm, aoa: a.2, aob: b.2, va: 0.0, vb: 0.0, code: 0.0, relief: c.dec, tone, ta: tint(liner * 0.5, a.1, ch), tb: tint(liner * 0.5, b.1, ch) });
                    }
                } else {
                    let kind = if ps > sig { K::Up } else { K::Down };
                    out.push(Band { pa: at(ps, py), pb: at(sig, y0), kind, nrm, aoa: 0.8, aob: 0.8, va: 0.0, vb: 0.0, code: 0.0, relief: c.dec, tone, ta: tint(liner, py, ch), tb: tint(liner, y0, ch) });
                }
            }
            // rows: (offset out from the face, y, ao, band kind to the next row, tint)
            let v = |y: f32| (y - y0) / bt;
            let rows: Vec<(f32, f32, f32, K, Vec3)> = if near {
                vec![
                    (sig, y0, 1.0, K::Face, liner),
                    (sig, y0 + tl, 1.0, K::Up, liner),
                    (sig - cav, y0 + tl, 0.28, K::Face, liner * 0.7),
                    (sig - cav, yc - tc * 0.5, 0.28, K::Down, liner * 0.7),
                    (sig, yc - tc * 0.5, 0.9, K::Face, core),
                    (sig, yc + tc * 0.5, 0.9, K::Up, core),
                    (sig - cav, yc + tc * 0.5, 0.28, K::Face, liner * 0.7),
                    (sig - cav, y1 - tl, 0.28, K::Down, liner * 0.7),
                    (sig + cu, y1 - tl + cu * 0.6, 1.0, K::Face, liner),
                    (sig + cu, y1 + cu * 0.6, 1.0, K::Face, liner),
                ]
            } else {
                vec![(sig, y0, 1.0, K::Face, liner), (sig + cu, y1 + cu * 0.6, 1.0, K::Face, liner)]
            };
            for r in 0..rows.len() - 1 {
                let (a, b) = (rows[r], rows[r + 1]);
                out.push(Band {
                    pa: at(a.0, a.1),
                    pb: at(b.0, b.1),
                    kind: a.3,
                    nrm,
                    aoa: a.2,
                    aob: b.2,
                    va: v(a.1),
                    vb: v(b.1),
                    code,
                    relief: c.dec,
                    tone,
                    ta: tint(a.4, a.1, ch),
                    tb: tint(a.4, b.1, ch),
                });
            }
            prev = Some((sig, y1));
        }
        out
    }

    /// Panel columns: 5 per flute near the camera, 2.5 out to RP1, the two ends beyond; a glued
    /// seam (two columns at one point, one per panel) wherever the panel changes along the segment.
    #[allow(clippy::too_many_arguments)]
    fn panel_cols(&self, sl: &Sl, p0: Vec2, p1: Vec2, c0: Col, c1: Col, len: f32, mid: Vec2, pitch: f32) -> Vec<Col> {
        let d = self.cam_d(mid, sl.yt);
        let per = if d < RP0 { 5.0 } else if d < RP1 { 2.5 } else { 0.0 };
        let cnt = if per > 0.0 { ((len / (pitch / per)).ceil() as usize).clamp(1, 64) } else { 1 };
        let at = |t: f32, force: Option<i32>| -> Col {
            let n = c0.n.lerp(c1.n, t).normalize_or_zero();
            self.col_f(sl, p0.lerp(p1, t), if n == Vec2::ZERO { c0.n } else { n }, force)
        };
        let mut v = Vec::with_capacity(cnt + 3);
        v.push(c0);
        let mut prev_t = 0.0;
        for i in 1..=cnt {
            let t = i as f32 / cnt as f32;
            let c = if i == cnt { c1 } else { at(t, None) };
            let last = *v.last().unwrap();
            if c.pid != last.pid {
                let (mut a, mut b) = (prev_t, t);
                for _ in 0..7 {
                    let m = (a + b) * 0.5;
                    if at(m, None).pid == last.pid {
                        a = m;
                    } else {
                        b = m;
                    }
                }
                let ts = (a + b) * 0.5;
                v.push(Col { glue: true, ..at(ts, Some(last.pid)) });
                v.push(Col { glue: true, ..at(ts, Some(c.pid)) });
            }
            v.push(c);
            prev_t = t;
        }
        v
    }

    /// A panel face at one column: the outer liner (the flutes telegraph through it), torn patches
    /// where it peeled off the fluted medium (a 2D field over the panel's run and height, more with
    /// decay) and the board's cut top edge back to the cap. Alternate panels sit 4 mm proud.
    fn panel_bands(&self, sl: &Sl, c: &Col, rp: &Rp, liner: Vec3, bs: u8) -> Vec<Band> {
        let (y0, y1) = (sl.yb - c.sag, sl.yt - c.sag);
        let k = TAU / rp.pitch;
        let ph = c.u * k;
        let crest = 0.5 + 0.5 * crate::arch::craft::rigid::cardboard::flute(c.u / rp.pitch);
        let dcrest = -0.5 * k * ph.sin();
        let (sec, slot) = (c.pid.rem_euclid(16), c.pid.div_euclid(16));
        let lift = if (sec + slot) & 1 == 1 { 0.004 } else { 0.0 };
        let off_l = 0.026 + lift + 0.006 * crest;
        let off_p = 0.023 + lift - 0.019 * (1.0 - crest);
        let thr = 0.7 - 0.42 * (rp.peel + 0.5 * c.dec).min(1.0);
        let ps = 0x9e1 ^ (c.pid as u32).wrapping_mul(0x2545_f491);
        // the face's top sheet: the outer liner stands past the felt as a torn rim (C2's tear)
        let lip = if self.face_top(c.w).is_some_and(|h| sl.yt + 0.5 * self.s.step >= h) {
            (0.05 + crate::arch::craft::rigid::cardboard::torn_meander(ps ^ 0x71, c.u, 0.03)).max(0.012)
        } else {
            0.0
        };
        let q = |y: f32| fbm(Vec2::new(c.u * 1.3, y * 1.9), ps) + 0.18 * (vn(Vec2::new(c.u * 9.0, y * 7.0), ps ^ 5) - 0.5);
        let mut ya: Option<f32> = None;
        let mut yb = y0;
        let (mut py, mut pv) = (y0, q(y0));
        if pv > thr {
            ya = Some(y0);
        }
        let mut best = (pv, y0);
        for s in 1..=8 {
            let y = y0 + (y1 - y0) * s as f32 / 8.0;
            let v = q(y);
            if v > best.0 {
                best = (v, y);
            }
            let cross = py + (y - py) * ((thr - pv) / (v - pv)).clamp(0.0, 1.0);
            if v > thr {
                if ya.is_none() {
                    ya = Some(if pv > thr { py } else { cross });
                }
                yb = y;
            } else if pv > thr {
                yb = cross;
            }
            py = y;
            pv = v;
        }
        // the liner tears along C2's torn profile (the shared tear of every ply) inside the sheet
        let (ya, yb) = match ya {
            Some(a) => {
                let a2 = if a > y0 + 0.03 { (a + crate::arch::craft::rigid::cardboard::torn_meander(ps, c.u, 0.03)).min(y1) } else { a };
                let b2 = if yb < y1 - 0.03 { yb - crate::arch::craft::rigid::cardboard::torn_meander(ps ^ 0x33, c.u, 0.03) } else { yb };
                (a2, b2.max(a2))
            }
            None => (best.1, best.1),
        };
        // a patch reaching a sheet end runs on into the next sheet: no step there
        let lo = off_l + (off_p - off_l) * smooth(y0 + 0.03, y0, ya);
        let hi = off_l + (off_p - off_l) * smooth(y1 - 0.03, y1, yb);
        let t2 = Vec3::new(-c.n.y, 0.0, c.n.x);
        let nrm = Vec3::new(c.n.x, 0.0, c.n.y);
        let n_l = (nrm - t2 * (0.007 * dcrest)).normalize();
        let n_p = (nrm - t2 * (0.019 * dcrest)).normalize();
        let at = |off: f32, y: f32| Vec3::new(c.base.x + c.n.x * off, y, c.base.y + c.n.y * off);
        let core = (liner * 1.18 + Vec3::new(0.02, 0.015, 0.0)).min(Vec3::splat(0.85));
        let edge = (liner * 1.1).min(Vec3::splat(0.85));
        let g = if c.glue { 0.55 } else { 1.0 };
        let aop = (0.45 + 0.55 * crest) * g;
        let tone = 0.5 + 0.14 * (h2(sec, slot, 0x9a7) - 0.5);
        // (offset out from the face, y, ao, band kind to the next row, its normal, tint)
        // the top sheet ends in the torn rim: up past the felt, over the liner's 7 mm edge, down
        // its back to the cap (zero height on the sheets below, hidden under the next sheet)
        let rk = if lip > 0.0 { K::Face } else { K::Up };
        let rows: [(f32, f32, f32, K, Vec3, Vec3); 8] = [
            (lo, y0, g, K::Face, n_l, liner),
            (lo, ya, g, K::Up, n_l, edge),
            (off_p, ya, aop, K::Face, n_p, core),
            (off_p, yb, aop, K::Down, n_p, edge),
            (hi, yb, g, K::Face, n_l, liner),
            (hi, y1 + lip, g, K::Up, n_l, edge),
            (hi - 0.007, y1 + lip, 0.7, rk, -nrm, core),
            (0.0, y1, 0.8, K::Face, n_l, core),
        ];
        let mut out = Vec::with_capacity(7);
        for r in 0..7 {
            let (a, b) = (rows[r], rows[r + 1]);
            out.push(Band { pa: at(a.0, a.1), pb: at(b.0, b.1), kind: a.3, nrm: a.4, aoa: a.2, aob: b.2, va: 0.0, vb: 0.0, code: 0.0, relief: c.dec, tone, ta: pack_s(a.5, bs), tb: pack_s(a.5, bs) });
        }
        out
    }

    /// A sheet's cut edge along columns: strips per band.
    fn wall(&mut self, sl: &Sl, cols: &[Col], cmat: &[u8]) {
        let mid = cols[cols.len() / 2];
        let rp = self.s.region(mid.w.x, mid.w.y).clone();
        let near = cols.len() > 2 || (self.s.sub == 4 && self.cam_d(mid.w, sl.yt) < R0 + 0.5);
        let gaps = cols.iter().any(|c| c.dec > 0.3);
        let liner = self.board_lin(cmat, (cols[0].base / VOXEL) - Vec2::splat(0.5), &rp);
        let bs = super::tex::slot_of(self.board_id(cmat, (cols[0].base / VOXEL) - Vec2::splat(0.5), &rp));
        let pan = self.pan(&rp, mid.w);
        let bands: Vec<Vec<Band>> = cols.iter().map(|c| if pan { self.panel_bands(sl, c, &rp, liner, bs) } else { self.col_bands(sl, c, &rp, liner, bs, near, gaps) }).collect();
        for b in 0..bands[0].len() {
            let mut prev: Option<(u32, u32)> = None;
            for bc in bands.iter() {
                let d = bc[b];
                let (n, want) = match d.kind {
                    K::Face => (d.nrm, d.nrm),
                    K::Up => (Vec3::Y, Vec3::Y),
                    K::Down => (Vec3::NEG_Y, Vec3::NEG_Y),
                };
                let uva = if d.code > 0.0 { [d.code, d.va] } else { [0.0, 0.0] };
                let uvb = if d.code > 0.0 { [d.code, d.vb] } else { [0.0, 0.0] };
                let ia = self.vtx(d.pa, n, d.aoa, d.tone, d.relief, 2, d.ta, uva);
                let ib = self.vtx(d.pb, n, d.aob, d.tone, d.relief, 2, d.tb, uvb);
                if let Some((pa, pb)) = prev {
                    self.tri(pa, ia, ib, want);
                    self.tri(pa, ib, pb, want);
                }
                prev = Some((ia, ib));
            }
        }
    }

    fn fan(&mut self, ring: &[CapV], want: Vec3) {
        if ring.len() < 3 {
            return;
        }
        let piv = ring.iter().position(|v| v.corner).unwrap_or(0);
        let ids: Vec<u32> = ring.iter().map(|v| self.vtx(v.p, v.n, 1.0, v.tone, v.dec, v.layer, v.tint, [0.0, 0.0])).collect();
        let n = ring.len();
        for i in 1..n - 1 {
            self.tri(ids[piv], ids[(piv + i) % n], ids[(piv + i + 1) % n], want);
        }
    }

    /// Walls of the sheet's cut edge in this cell, and its exposed cap.
    #[allow(clippy::too_many_arguments)]
    fn board_cell(&mut self, sl: &Sl, q: [Vec2; 4], ix: [usize; 4], va: [f32; 4], sda: &[f32], cap: bool, cmat: &[u8]) {
        for ring in polys_of(q, va) {
            let nr = ring.len();
            let mut cr: Vec<CapV> = Vec::new();
            for j in 0..nr {
                let (p, isx) = ring[j];
                let (pn, nx) = ring[(j + 1) % nr];
                if isx && nx {
                    let cols = self.seg_cols(sl, p, pn);
                    self.wall(sl, &cols, cmat);
                    if cap {
                        for c in &cols[..cols.len() - 1] {
                            cr.push(self.cap_v(sl, c.top, c.w, c.dec, c.charr, cmat, false));
                        }
                    }
                } else if cap {
                    if isx {
                        let c = self.col(sl, p);
                        cr.push(self.cap_v(sl, c.top, c.w, c.dec, c.charr, cmat, false));
                    } else {
                        let k = q.iter().position(|x| *x == p).unwrap_or(0);
                        let w = self.wxz(p);
                        let rp = self.s.region(w.x, w.y);
                        let dec = self.dec_at(p);
                        let l = self.lm(p);
                        let y = sl.yt - sag_at(rp, w, dec, sda[ix[k]]);
                        cr.push(self.cap_v(sl, Vec3::new(l.x, y, l.y), w, dec, 0.0, cmat, true));
                    }
                }
            }
            if cap {
                self.fan(&cr, Vec3::Y);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cap_v(&self, _sl: &Sl, p: Vec3, w: Vec2, dec: f32, _charr: f32, cmat: &[u8], corner: bool) -> CapV {
        let rp = self.s.region(w.x, w.y);
        let lp = Vec2::new(p.x, p.z) / VOXEL - Vec2::splat(0.5);
        let base = self.board_lin(cmat, lp, rp);
        let tone = 0.5 + 0.12 * (vn(w * 0.7, 0xb0a) - 0.5);
        CapV { p, n: Vec3::Y, tint: pack_s(base, super::tex::slot_of(self.board_id(cmat, lp, rp))), tone, layer: 2, corner, dec }
    }

    /// A felt (or paper) edge point: on the felt field's zero line, normal from its gradient.
    fn felt_pt(&self, sl: &Sl, f: &Felt, p: Vec2) -> (Vec2, Vec2, f32, f32, Vec2, f32) {
        let gat = |p: Vec2| -> f32 {
            let (va, ga) = eval(sl.ga, p.x, p.y);
            let (vi, gi_) = eval_b(&f.ind, p.x, p.y);
            let w = self.wxz(p);
            let rp = self.s.region(w.x, w.y);
            felt_g(sdv(va, ga), sdv(vi, gi_), self.dec_at(p), w, rp.inset, f.t, sl.seed)
        };
        let e = 0.02;
        let g = Vec2::new(gat(p + Vec2::X * e) - gat(p - Vec2::X * e), gat(p + Vec2::Y * e) - gat(p - Vec2::Y * e));
        let n = if g.length_squared() > 1e-14 { -g.normalize() } else { Vec2::X };
        let w = self.wxz(p);
        let rp = self.s.region(w.x, w.y);
        let dec = self.dec_at(p);
        let (va, ga) = eval(sl.ga, p.x, p.y);
        let sag = sag_at(rp, w, dec, sdv(va, ga));
        let ybot = sl.yt - sag + 0.002;
        let ytop = sl.yt - sag + f.t + if f.t > TP { pillow(w) } else { 0.0 };
        (self.lm(p), n, ybot, ytop, w, dec)
    }

    fn felt_tint(&self, f: &Felt, _w: Vec2, _y: f32, _dec: f32) -> f32 {
        pack_s(lin(PALETTE[f.mat as usize].srgb), super::tex::slot_of(f.mat))
    }

    fn felt_top_n(&self, w: Vec2, paper: bool) -> Vec3 {
        if paper {
            return Vec3::Y;
        }
        let e = 0.05;
        let dx = (pillow(w + Vec2::X * e) - pillow(w - Vec2::X * e)) / (2.0 * e);
        let dz = (pillow(w + Vec2::Y * e) - pillow(w - Vec2::Y * e)) / (2.0 * e);
        Vec3::new(-dx, 1.0, -dz).normalize()
    }

    /// One felt piece in this cell: its pillowed top and the rolled edge down to the board.
    #[allow(clippy::too_many_arguments)]
    fn felt_cell(&mut self, sl: &Sl, f: &Felt, q: [Vec2; 4], ix: [usize; 4], vg: [f32; 4], sda: &[f32]) {
        let layer = PALETTE[f.mat as usize].layer;
        let paper = f.t <= TP;
        let rows: &[f32] = if paper {
            &[0.0, 90.0]
        } else if self.s.sub == 4 {
            &[0.0, 35.0, 65.0, 90.0]
        } else {
            &[0.0, 60.0, 90.0]
        };
        for ring in polys_of(q, vg) {
            let nr = ring.len();
            let mut cr: Vec<CapV> = Vec::new();
            for j in 0..nr {
                let (p, isx) = ring[j];
                let (pn, nx) = ring[(j + 1) % nr];
                if isx {
                    let (l, _, _, ytop, w, dec) = self.felt_pt(sl, f, p);
                    let tone = 0.5 + 0.1 * (vn(w * 0.6, 0xfe17) - 0.5);
                    cr.push(CapV { p: Vec3::new(l.x, ytop, l.y), n: self.felt_top_n(w, paper), tint: self.felt_tint(f, w, ytop, dec), tone, layer, corner: false, dec });
                    if nx {
                        // the rolled edge between this crossing and the next
                        let a = self.felt_pt(sl, f, p);
                        let b = self.felt_pt(sl, f, pn);
                        let mut prev: Option<(u32, u32)> = None;
                        for e in [a, b] {
                            let (l, n, ybot, ytop, w, dec) = e;
                            let tone = 0.5 + 0.1 * (vn(w * 0.6, 0xfe17) - 0.5);
                            let ids: Vec<u32> = rows
                                .iter()
                                .map(|deg| {
                                    let th = deg.to_radians();
                                    let o = l + n * (f.t * th.sin());
                                    let y = ybot + (ytop - ybot) * th.cos();
                                    let nn = Vec3::new(n.x * th.sin(), th.cos(), n.y * th.sin());
                                    let ao = 1.0 - 0.25 * (th / (PI * 0.5));
                                    let t = self.felt_tint(f, w, y, dec);
                                    self.vtx(Vec3::new(o.x, y, o.y), nn, ao, tone, dec, layer, t, [0.0, 0.0])
                                })
                                .collect();
                            if let Some((pa, _)) = prev {
                                let k = rows.len();
                                for r in 0..k - 1 {
                                    let th = ((rows[r] + rows[r + 1]) * 0.5).to_radians();
                                    let want = Vec3::new(n.x * th.sin(), th.cos(), n.y * th.sin());
                                    let (a0, a1, b0, b1) = (pa + r as u32, pa + r as u32 + 1, ids[r], ids[r + 1]);
                                    self.tri(a0, b0, b1, want);
                                    self.tri(a0, b1, a1, want);
                                }
                            }
                            prev = Some((ids[0], 0));
                        }
                    }
                } else {
                    let k = q.iter().position(|x| *x == p).unwrap_or(0);
                    let w = self.wxz(p);
                    let rp = self.s.region(w.x, w.y);
                    let dec = self.dec_at(p);
                    let l = self.lm(p);
                    let y = sl.yt - sag_at(rp, w, dec, sda[ix[k]]) + f.t + if paper { 0.0 } else { pillow(w) };
                    let tone = 0.5 + 0.1 * (vn(w * 0.6, 0xfe17) - 0.5);
                    cr.push(CapV { p: Vec3::new(l.x, y, l.y), n: self.felt_top_n(w, paper), tint: self.felt_tint(f, w, y, dec), tone, layer, corner: true, dec });
                }
            }
            self.fan(&cr, Vec3::Y);
        }
    }

    fn slice(&mut self, k: i32, ga: &[f32], fa: &F2, fb: Option<&F2>, j0: i32, pad: &Pad, dec: Option<&F2>) {
        let s = self.s;
        let np = self.np;
        let yb = k as f32 * s.step - self.ov.y;
        let sl = Sl { k, yb, yt: yb + s.step, ga, seed: (k as u32).wrapping_mul(0x9e37_79b1) ^ 0x5eed };
        // the craft material of every column at this sheet: painted, else from its voxel
        let mut cmat = vec![0u8; (G * G) as usize];
        for z in -1..=CS + 1 {
            for x in -1..=CS + 1 {
                let p = s.paint[gi(x, z)];
                cmat[gi(x, z)] = if p != 0 {
                    p
                } else {
                    let mut v = pad.at(x, j0, z);
                    if family(v.mat) != Family::Terrain && j0 > -1 {
                        v = pad.at(x, j0 - 1, z);
                    }
                    if family(v.mat) == Family::Terrain {
                        super::default_skin(v.mat)
                    } else {
                        10
                    }
                };
            }
        }
        let sda: Vec<f32> = (0..np * np).map(|i| sd(fa, i)).collect();
        let sdb: Option<Vec<f32>> = fb.map(|f| (0..np * np).map(|i| sd(f, i)).collect());
        // one felt (or paper) piece per material on this sheet
        let mut mats: Vec<u8> = Vec::new();
        for z in -1..=CS + 1 {
            for x in -1..=CS + 1 {
                let c = cmat[gi(x, z)];
                if ga[gi(x, z)] >= 0.35 && PALETTE[c as usize].skin != Skin::Board && !mats.contains(&c) {
                    mats.push(c);
                }
            }
        }
        mats.sort_unstable();
        let mut felts: Vec<Felt> = Vec::new();
        for &mt in &mats {
            let ind: Vec<f32> = cmat.iter().map(|&c| if c == mt { 1.0 } else { 0.0 }).collect();
            let fi = self.upsample_b(&ind);
            let t = if PALETTE[mt as usize].skin == Skin::Paper { TP } else { TF };
            let g: Vec<f32> = (0..np * np)
                .map(|i| {
                    let w = self.wxz(self.pt(i % np, i / np));
                    let rp = s.region(w.x, w.y);
                    let dd = dec.map_or(0.0, |d| d.v[i].clamp(0.0, 1.0));
                    felt_g(sda[i], sd(&fi, i), dd, w, rp.inset, t, sl.seed)
                })
                .collect();
            felts.push(Felt { mat: mt, g, ind, t });
        }
        let n = np - 1;
        for c in 0..n {
            for a in 0..n {
                let ix = [a + np * c, a + 1 + np * c, a + 1 + np * (c + 1), a + np * (c + 1)];
                let va = ix.map(|i| fa.v[i] - 0.5);
                if va.iter().all(|&v| v < 0.0) {
                    continue;
                }
                let crossing = va.iter().any(|&v| v < 0.0);
                let covered = sdb.as_ref().is_some_and(|b| ix.iter().all(|&i| b[i] >= 0.1));
                if covered && !crossing {
                    continue;
                }
                let q = [self.pt(a, c), self.pt(a + 1, c), self.pt(a + 1, c + 1), self.pt(a, c + 1)];
                let mut felt_full = false;
                if !covered {
                    for f in &felts {
                        let vg = ix.map(|i| f.g[i]);
                        if vg.iter().all(|&v| v >= 0.01) {
                            felt_full = true;
                        }
                        if vg.iter().any(|&v| v >= 0.0) {
                            self.felt_cell(&sl, f, q, ix, vg, &sda);
                        }
                    }
                }
                let cap = !covered && !felt_full;
                if crossing || cap {
                    self.board_cell(&sl, q, ix, va, &sda, cap, &cmat);
                }
            }
        }
    }
}

/// The crafted terrain of a chunk (building-format mesh; see the module doc).
pub fn terrain(pad: &Pad, o: IVec3, s: &Snap) -> MeshData {
    let den = |x: i32, y: i32, z: i32| -> f32 {
        let v = pad.at(x, y, z);
        if family(v.mat) == Family::Terrain {
            v.den as f32 / 255.0
        } else {
            0.0
        }
    };
    let (mut solid, mut air) = (false, false);
    'scan: for z in -1..=CS + 1 {
        for y in -1..=CS + 1 {
            for x in -1..=CS + 1 {
                if den(x, y, z) >= 0.5 {
                    solid = true;
                } else {
                    air = true;
                }
                if solid && air {
                    break 'scan;
                }
            }
        }
    }
    if !(solid && air) {
        return MeshData::default();
    }
    let sub = s.sub.clamp(1, 4);
    let np = (CS * sub + 1) as usize;
    let hs = 1.0 / sub as f32;
    let ov = o.as_vec3() * VOXEL;
    let mut cx = Cx { fc: face_cols(s, o), s, np, hs, taps: (0..np).map(|a| tap(a as f32 * hs)).collect(), tb: (0..np).map(|a| tap_b(a as f32 * hs)).collect(), ov, m: MeshData::default() };
    let dec = if s.any_decay { Some(cx.upsample_b(&s.decay)) } else { None };
    let step = s.step;
    // sheets whose middle lies in this chunk (world y of local index 0 is ov.y + VOXEL / 2)
    let (y_lo, y_hi) = (ov.y + 0.5 * VOXEL, ov.y + (CS as f32 + 0.5) * VOXEL);
    let k0 = (y_lo / step - 0.5).ceil() as i32;
    let k1 = (y_hi / step - 0.5).ceil() as i32;
    // panel faces: inside a face's band every sheet takes the column's place in the face (its top
    // between the band's lowest and highest), so all its sheets cut one contour: a vertical wrap
    let fc = cx.fc.as_ref();
    let grid = |k: i32| -> Option<(Vec<f32>, bool, bool, i32)> {
        let ym = (k as f32 + 0.5) * step;
        let yi = (k as f32 + 0.5) * step / VOXEL - 0.5 - o.y as f32;
        let j0 = yi.floor() as i32;
        if j0 < -1 || j0 + 1 > CS + 1 {
            return None;
        }
        let ty = yi - j0 as f32;
        let mut g = vec![0f32; (G * G) as usize];
        let (mut inn, mut out) = (false, false);
        for z in -1..=CS + 1 {
            for x in -1..=CS + 1 {
                let mut v = den(x, j0, z) * (1.0 - ty) + den(x, j0 + 1, z) * ty;
                if let Some(f) = fc {
                    let i = gi(x, z);
                    if f.on[i] && ym > f.lo[i] && ym < f.hi[i] {
                        v = ((f.t[i] - f.lo[i]) / (f.hi[i] - f.lo[i]).max(1e-3)).clamp(0.0, 1.0);
                    }
                }
                g[gi(x, z)] = v;
                if v >= 0.5 {
                    inn = true;
                } else {
                    out = true;
                }
            }
        }
        Some((g, inn, out, j0))
    };
    let grids: Vec<Option<(Vec<f32>, bool, bool, i32)>> = (k0..=k1).map(grid).collect();
    let mut carry: Option<(i32, F2)> = None;
    for k in k0..k1 {
        let ia = (k - k0) as usize;
        let Some((ga, a_in, a_out, j0)) = &grids[ia] else {
            carry = None;
            continue;
        };
        let gb = &grids[ia + 1];
        let b_out = gb.as_ref().is_none_or(|g| g.2);
        if !*a_in || (!*a_out && !b_out) {
            carry = None;
            continue;
        }
        let fa = match carry.take() {
            Some((kk, f)) if kk == k => f,
            _ => cx.upsample(ga),
        };
        let fb = gb.as_ref().filter(|g| g.1).map(|g| cx.upsample(&g.0));
        cx.slice(k, ga, &fa, fb.as_ref(), *j0, pad, dec.as_ref());
        carry = fb.map(|f| (k + 1, f));
    }
    cx.m
}
