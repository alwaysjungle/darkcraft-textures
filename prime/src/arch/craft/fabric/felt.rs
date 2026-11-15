//! felt_sheet (craft C1b): matted felt draped over a backing. The cloth is laid out in uv (m)
//! first, independent of the detail level: hand-stitched seams and hem; moth and rot holes with
//! ragged multi-scale outlines, peeled tongues curling out of their rims, a delaminated top layer
//! (a terrace with a lifted lip) and compressed thin rims; torn flaps (one falls and hangs from its
//! bottom hinge, one curls off its top hinge); a torn bottom edge of hanging strips; and a
//! deterministic cloth settle (position-based, fixed steps and order) that lets the unglued, swollen
//! felt slump and bulge off its backing. The mesh is the adaptive sheet (geo::sheet): coarse over
//! plain felt, split 4 x 4 along torn edges and tight hinges, thickness varying +-20 %, a soft lumpy
//! surface. Fibre geometry on top: a fuzz halo along every cut edge (spikes and curly strands),
//! fibres bridging and webbing across holes, fuzz tufts leaning along a varying nap, pills. The
//! backing is C2's cardboard_slab (liners and a fluted core) when the rigid family is present.
use super::{stitch, Stitch};
use crate::arch::craft::geo::{self, fbm2, sstep, vn2, Buckets, Rng, Sheet};
use crate::arch::craft::{class, Brush, Built, CMesh, Spec};
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, Mutex, OnceLock};

const RAG_K: [f32; 8] = [7.0, 10.0, 14.0, 19.0, 26.0, 35.0, 47.0, 63.0];

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn boxsd(q: Vec2, b: Vec2) -> f32 {
    let d = q.abs() - b;
    d.max(Vec2::ZERO).length() + d.x.max(d.y).min(0.0)
}

/// A hinge bend `s` m from the hinge: round a radius `rb` up to the angle `th`, straight beyond;
/// (along the unfolded direction, out of the cloth).
fn bend(s: f32, rb: f32, th: f32) -> (f32, f32) {
    let rb = rb.max(1e-4);
    let sa = rb * th;
    if s <= sa {
        let a = s / rb;
        (rb * a.sin(), rb * (1.0 - a.cos()))
    } else {
        (rb * th.sin() + (s - sa) * th.cos(), rb * (1.0 - th.cos()) + (s - sa) * th.sin())
    }
}

/// A hanging strip `s` m from its hinge: the peel rounds `rb` to the angle `th`, then its weight
/// relaxes the angle back toward straight down over `sag` (exponentially); along and out of the
/// cloth, as `bend` (small-angle series, th < ~0.9).
fn hang_bend(s: f32, rb: f32, th: f32, sag: f32) -> (f32, f32) {
    let rb = rb.max(1e-4);
    let sa = rb * th;
    if s <= sa {
        return bend(s, rb, th);
    }
    let l = sag.max(1e-3);
    let x = (s - sa) / l;
    let along = rb * th.sin() + (s - sa) - th * th * l * (1.0 - (-2.0 * x).exp()) / 4.0;
    let out = rb * (1.0 - th.cos()) + th * l * (1.0 - (-x).exp()) - th.powi(3) * l * (1.0 - (-3.0 * x).exp()) / 18.0;
    (along, out)
}

/// A tongue of felt left standing into a hole, peeled up and curled back out of the wall.
struct Tongue {
    a: f32,
    aw: f32,
    len: f32,
    rb: f32,
    th: f32,
}

/// A moth or rot hole: outline radius = lobes + multi-scale rag - tongues; `rec` is how far the
/// top layer has gone back (the delaminated terrace).
struct Hole {
    c: Vec2,
    r: f32,
    lob: [(f32, f32); 4],
    rag: [(f32, f32); 8],
    tongues: Vec<Tongue>,
    rec: f32,
    ph: f32,
}

impl Hole {
    fn new(rng: &mut Rng, c: Vec2, r: f32, kind: usize, dc: f32) -> Hole {
        let mut lob = [(0.0, 0.0); 4];
        for (i, l) in lob.iter_mut().enumerate() {
            *l = (rng.r(0.0, [0.2, 0.12, 0.07][kind]) / (1.0 + 0.5 * i as f32), rng.r(0.0, TAU));
        }
        let ra = [0.009, 0.004, 0.0012][kind] * (0.6 + 0.4 * dc) * (r / 0.12).min(1.0);
        let mut rag = [(0.0, 0.0); 8];
        for (i, g) in rag.iter_mut().enumerate() {
            *g = (ra * rng.r(0.4, 1.0) * (7.0 / RAG_K[i]), rng.r(0.0, TAU));
        }
        let nt = match kind {
            0 => 2 + (rng.f() * 3.5) as usize,
            1 => (rng.f() * 1.6) as usize,
            _ => 0,
        };
        let mut tongues = Vec::new();
        for k in 0..nt {
            let a = TAU * (k as f32 + rng.r(0.15, 0.85)) / nt as f32;
            let len = r * rng.r(0.18, 0.42);
            let aw = rng.r(0.16, 0.34) * (0.12 / r.max(0.05)).sqrt().clamp(0.6, 1.6);
            tongues.push(Tongue { a, aw, len, rb: len * rng.r(0.45, 0.9), th: rng.r(0.45, 1.3) * (0.55 + 0.45 * dc) });
        }
        let rec = match kind {
            0 => rng.r(0.006, 0.014),
            1 => rng.r(0.003, 0.007),
            _ => 0.0,
        };
        Hole { c, r, lob, rag, tongues, rec, ph: rng.r(0.0, TAU) }
    }
    fn plain(c: Vec2, r: f32) -> Hole {
        Hole { c, r, lob: [(0.0, 0.0); 4], rag: [(0.0, 0.0); 8], tongues: Vec::new(), rec: 0.0, ph: 0.0 }
    }
    /// The smooth outline (lobes only): where tongues hinge.
    fn lobes(&self, a: f32) -> f32 {
        let mut r = self.r;
        for (i, (amp, ph)) in self.lob.iter().enumerate() {
            r += self.r * amp * ((i as f32 + 2.0) * a + ph).sin();
        }
        r.max(self.r * 0.3)
    }
    /// Outline radius without tongues and its slope.
    fn base(&self, a: f32) -> (f32, f32) {
        let (mut r, mut dr) = (self.r, 0.0);
        for (i, (amp, ph)) in self.lob.iter().enumerate() {
            let k = i as f32 + 2.0;
            r += self.r * amp * (k * a + ph).sin();
            dr += self.r * amp * k * (k * a + ph).cos();
        }
        for (i, (amp, ph)) in self.rag.iter().enumerate() {
            let k = RAG_K[i];
            r += amp * (k * a + ph).sin();
            dr += amp * k * (k * a + ph).cos();
        }
        (r.max(self.r * 0.3), dr)
    }
    /// Tongue protrusion into the hole, its slope, the dominant tongue and its weight.
    fn tongue(&self, a: f32) -> (f32, f32, Option<usize>, f32) {
        let (mut v, mut dv, mut best, mut bw) = (0.0, 0.0, None, 0.0);
        for (k, t) in self.tongues.iter().enumerate() {
            let x = wrap(a - t.a) / t.aw;
            if x.abs() < 1.0 {
                let b = 1.0 - x * x;
                v += t.len * b * b;
                dv += t.len * 2.0 * b * (-2.0 * x) / t.aw;
                if b * b > bw {
                    bw = b * b;
                    best = Some(k);
                }
            }
        }
        (v, dv, best, bw)
    }
    fn outline(&self, a: f32) -> (f32, f32) {
        let (r, dr) = self.base(a);
        let (t, dt, _, _) = self.tongue(a);
        ((r - t).max(self.r * 0.22), dr - dt)
    }
    /// Signed distance (negative in the hole), the radial gap scaled by the outline's slope.
    fn sd(&self, p: Vec2) -> f32 {
        let q = p - self.c;
        let (r, dr) = self.outline(q.y.atan2(q.x));
        (q.length() - r) / (1.0 + (dr / r.max(1e-4)).powi(2)).sqrt()
    }
    fn recess(&self, a: f32) -> f32 {
        self.rec * (0.6 + 0.4 * (3.0 * a + self.ph).sin() * (7.0 * a + 2.0 * self.ph).cos())
    }
    fn reach(&self) -> f32 {
        self.r * (1.0 + self.lob.iter().map(|l| l.0).sum::<f32>()) + self.rag.iter().map(|g| g.0).sum::<f32>() + self.rec
    }
}

/// A torn flap: three sides torn free (a ragged gap `g`), hinged along `h0` + x * l (l in 0..w),
/// unfolding along `dir`; it bends round `rb` to the angle `th` (past 90 degrees it hangs).
struct Flap {
    h0: Vec2,
    dir: Vec2,
    w: f32,
    len: f32,
    g: f32,
    rb: f32,
    th: f32,
    ph: f32,
    /// gravity: past the peel a hanging strip relaxes back to straight down over `sag` m (0: a stiff bend)
    sag: f32,
    /// vertical folds of a hanging sheet (amplitude, m) and a frayed end (tooth depth, m)
    pleat: f32,
    fringe: f32,
}

impl Flap {
    fn local(&self, p: Vec2) -> (f32, f32) {
        let q = p - self.h0;
        (q.x, q.dot(self.dir))
    }
    fn end(&self, l: f32) -> f32 {
        let x = (l / self.w).clamp(0.0, 1.0);
        let e = self.len * (0.8 + 0.2 * (PI * x).sin()) + 0.012 * (9.0 * l + self.ph).sin() + 0.006 * (23.0 * l + 2.0 * self.ph).sin();
        if self.fringe <= 0.0 {
            return e;
        }
        // a frayed end: tails of uneven length between short tears
        let k = l / 0.02 + 0.35 * (3.0 * l + self.ph).sin();
        let tooth = (k * PI).sin().abs().powf(0.35);
        e - self.fringe * (1.0 - tooth) * (0.55 + 0.45 * (7.3 * l + self.ph).sin().abs())
    }
    fn cut(&self, p: Vec2, gmin: f32) -> f32 {
        let (l, s) = self.local(p);
        let e = self.end(l.clamp(0.0, self.w));
        let g = (self.g * (0.8 + 0.2 * (17.0 * s + 11.0 * l + self.ph).sin())).max(gmin);
        let rag = 0.003 * (31.0 * (l + s) + self.ph).sin() + 0.002 * (57.0 * (l - s) + 3.0 * self.ph).sin();
        let half = 0.5 * (e + g);
        let left = boxsd(Vec2::new(l + 0.5 * g, s - half), Vec2::new(0.5 * g, half));
        let right = boxsd(Vec2::new(l - self.w - 0.5 * g, s - half), Vec2::new(0.5 * g, half));
        let tip = boxsd(Vec2::new(l - 0.5 * self.w, s - e - 0.5 * g), Vec2::new(0.5 * self.w + g, 0.5 * g));
        left.min(right).min(tip) + rag
    }
    fn fold(&self, p: Vec2) -> Option<(Vec2, f32)> {
        let (l, s) = self.local(p);
        (s > 0.0 && l > 0.0 && l < self.w && s < self.end(l) + 0.5 * self.g).then(|| (self.h0 + Vec2::X * l, s))
    }
    fn centre(&self) -> Vec2 {
        self.h0 + Vec2::X * (0.5 * self.w) + self.dir * (0.5 * self.len)
    }
    /// The cloth it covered (its scar) and, for a fallen one, where it hangs below its hinge.
    fn rect(&self) -> (Vec2, Vec2) {
        let (a, b) = if self.dir.y > 0.0 { (self.h0.y - if self.th > 1.6 { self.len } else { 0.0 }, self.h0.y + self.len + self.g) } else { (self.h0.y - self.len - self.g, self.h0.y) };
        (Vec2::new(self.h0.x - self.g, a), Vec2::new(self.h0.x + self.w + self.g, b))
    }
    fn overlaps(&self, o: &Flap, m: f32) -> bool {
        let ((a0, a1), (b0, b1)) = (self.rect(), o.rect());
        a0.x < b1.x + m && b0.x < a1.x + m && a0.y < b1.y + m && b0.y < a1.y + m
    }
    fn near(&self, c: Vec2, d: f32) -> bool {
        let (l, s) = self.local(c);
        let below = if self.th > 1.6 { self.len } else { 0.0 };
        l > -self.g - d && l < self.w + self.g + d && s > -d - below && s < self.len + self.g + d
    }
}

/// A tear up from the torn bottom edge, tapering shut at `top`.
struct Slit {
    x: f32,
    g: f32,
    top: f32,
    ph: f32,
}

impl Slit {
    fn sd(&self, p: Vec2, gmin: f32) -> f32 {
        let wob = 0.006 * (11.0 * p.y + self.ph).sin() + 0.003 * (29.0 * p.y + 2.0 * self.ph).sin();
        let taper = sstep(self.top + 0.004, self.top - 0.035, p.y).max(0.12);
        let g = (self.g * (0.75 + 0.25 * (40.0 * p.y + self.ph).sin())).max(gmin) * taper;
        ((p.x - self.x - wob).abs() - 0.5 * g).max(p.y - self.top)
    }
}

/// A strip between two tears: free below `hinge`, it curls out off the backing.
struct Strip {
    x0: f32,
    x1: f32,
    hinge: f32,
    rb: f32,
    th: f32,
}

/// The settled cloth: displacement (m) of the mid-surface on a lattice, read back bicubic.
struct Drape {
    o: Vec2,
    sp: f32,
    nx: usize,
    ny: usize,
    d: Vec<Vec3>,
}

impl Drape {
    fn at(&self, p: Vec2) -> Vec3 {
        if self.d.is_empty() {
            return Vec3::ZERO;
        }
        let g = (p - self.o) / self.sp;
        let (ix, iy) = (g.x.floor() as i64, g.y.floor() as i64);
        let (fx, fy) = (g.x - ix as f32, g.y - iy as f32);
        let cr = |t: f32| {
            let (t2, t3) = (t * t, t * t * t);
            [0.5 * (-t3 + 2.0 * t2 - t), 0.5 * (3.0 * t3 - 5.0 * t2 + 2.0), 0.5 * (-3.0 * t3 + 4.0 * t2 + t), 0.5 * (t3 - t2)]
        };
        let (wx, wy) = (cr(fx), cr(fy));
        let mut acc = Vec3::ZERO;
        for (b, wb) in wy.iter().enumerate() {
            let y = (iy + b as i64 - 1).clamp(0, self.ny as i64 - 1) as usize;
            for (a, wa) in wx.iter().enumerate() {
                let x = (ix + a as i64 - 1).clamp(0, self.nx as i64 - 1) as usize;
                acc += self.d[y * self.nx + x] * (wa * wb);
            }
        }
        Vec3::new(acc.x, acc.y, acc.z.max(0.0))
    }
}

struct Felt {
    seed: u32,
    dc: f32,
    w: f32,
    h: f32,
    hw: f32,
    t: f32,
    er: f32,
    kh: f32,
    pillow: f32,
    seam: f32,
    seams: Vec<f32>,
    gap: f32,
    thr: f32,
    backed: bool,
    sts: Vec<Stitch>,
    holes: Vec<Hole>,
    flaps: Vec<Flap>,
    slits: Vec<Slit>,
    strips: Vec<Strip>,
    slit_top: f32,
    strip_top: f32,
    hb: Buckets,
    sb: Buckets,
    drape: Arc<Drape>,
    /// narrowest tear a level can resolve (set per level after the settle, which uses 0)
    gmin: f32,
}

impl Felt {
    fn new(s: &Spec) -> Felt {
        let dc = s.decay;
        let w = s.f("w", 2.4).clamp(0.2, 12.0);
        let h = s.f("h", 3.2).clamp(0.2, 12.0);
        let t = s.f("t", 0.04).clamp(0.004, 0.3);
        let er = s.f("edge_r", t * 0.6).clamp(t * 0.2, t * 2.0);
        let pillow = s.f("pillow", t * 0.6).clamp(0.0, t * 3.0);
        let seam = s.f("seam", 1.2);
        let thr = s.f("thread_r", 0.007).clamp(0.0005, 0.05);
        let whip = s.s("stitch", "whip") != "none";
        let hem = s.b("hem", true);
        let backed = s.b("backed", true);
        let hw = 0.5 * w;
        let area = w * h;
        let mut rng = Rng::new(s.seed.wrapping_mul(7919) ^ 0x0F31);
        let seams: Vec<f32> = if seam > 0.05 { (1..200).map(|k| -hw + k as f32 * seam).take_while(|u| *u < hw - 0.08).collect() } else { Vec::new() };
        let gap = 0.15 * t;

        // hand stitching: spacing, reach, slant, tension and twist all wander a little
        let mut sts: Vec<Stitch> = Vec::new();
        if whip {
            let pitch = s.f("stitch_pitch", 0.075).max(0.02);
            let reach = s.f("stitch_reach", 0.032).max(gap + 2.0 * thr);
            for &u in &seams {
                let mut v = 0.1 + rng.r(0.0, 0.02);
                while v < h - 0.1 {
                    let rc = reach * (1.0 + 0.15 * rng.s());
                    let sl = 0.024 * (1.0 + 0.35 * rng.s());
                    let j = rng.s() * 0.004;
                    let ux = rng.s() * 0.003;
                    let (tension, twist) = (1.0 + 0.3 * rng.s(), 1.0 + 0.2 * rng.s());
                    sts.push(Stitch { a: Vec2::new(u - rc + ux, v + j), b: Vec2::new(u + rc + ux, v + sl + j), state: 0, cut: 0.5, tension, twist });
                    v += pitch * (1.0 + 0.18 * rng.s());
                }
            }
        }
        if hem {
            let (ins, run, skip) = (0.055, 0.06, 0.035);
            let cs = [Vec2::new(-hw + ins, ins), Vec2::new(hw - ins, ins), Vec2::new(hw - ins, h - ins), Vec2::new(-hw + ins, h - ins)];
            for k in 0..4 {
                let (a, b) = (cs[k], cs[(k + 1) % 4]);
                let len = a.distance(b);
                let d = (b - a) / len.max(1e-6);
                let side = Vec2::new(-d.y, d.x);
                let mut x = 0.02 + rng.r(0.0, 0.015);
                loop {
                    let rl = run * (1.0 + 0.2 * rng.s());
                    if x + rl >= len - 0.02 {
                        break;
                    }
                    let (wa, wb) = (rng.s() * 0.003, rng.s() * 0.003);
                    let (tension, twist) = (1.0 + 0.3 * rng.s(), 1.0 + 0.2 * rng.s());
                    sts.push(Stitch { a: a + d * x + side * wa, b: a + d * (x + rl) + side * wb, state: 0, cut: 0.5, tension, twist });
                    x += rl + skip * (1.0 + 0.25 * rng.s());
                }
            }
        }
        for st in &mut sts {
            let r = rng.f();
            let cut = rng.r(0.3, 0.7);
            if r < 0.22 * dc {
                st.state = 2;
            } else if r < 0.62 * dc {
                st.state = 1;
                st.cut = cut;
            }
        }

        // the torn bottom: tears up from the edge, strips between them
        let mut slits: Vec<Slit> = Vec::new();
        let mut strips: Vec<Strip> = Vec::new();
        if dc > 0.2 {
            let mut x = -hw + rng.r(0.05, 0.13);
            while x < hw - 0.05 {
                let top = (0.04 + 0.3 * rng.f().powf(1.7)) * dc.powf(0.8);
                slits.push(Slit { x, g: rng.r(0.011, 0.02), top, ph: rng.r(0.0, TAU) });
                x += rng.r(0.17, 0.36);
            }
            let mut cuts: Vec<(f32, f32)> = vec![(-hw - 0.02, f32::INFINITY)];
            cuts.extend(slits.iter().map(|q| (q.x, q.top)));
            cuts.push((hw + 0.02, f32::INFINITY));
            for k in 0..cuts.len() - 1 {
                let hinge = cuts[k].1.min(cuts[k + 1].1);
                if hinge.is_finite() && hinge > 0.04 {
                    strips.push(Strip { x0: cuts[k].0, x1: cuts[k + 1].0, hinge, rb: rng.r(0.1, 0.3), th: rng.r(0.15, 0.55) * dc });
                }
            }
        }
        let slit_top = slits.iter().fold(0.0f32, |a, q| a.max(q.top));
        let strip_top = strips.iter().fold(0.0f32, |a, q| a.max(q.hinge));

        // torn flaps: the first falls and hangs from its bottom hinge, the next curls off its top
        let mut flaps: Vec<Flap> = Vec::new();
        if dc >= 0.45 && backed {
            let nf = 1 + ((dc - 0.45) * area / 4.0) as usize;
            for k in 0..nf {
                for _ in 0..30 {
                    // the second is a big sheet peeled off the board, hanging and pleating under its weight
                    let big = k % 2 == 1;
                    let fw = (if big { rng.r(0.36, 0.62) } else { rng.r(0.22, 0.4) }).min(w * 0.4);
                    let fl = (if big { rng.r(0.42, 0.8) } else { rng.r(0.2, 0.34) }).min(h * 0.3);
                    let (xl, xh, yl, yh) = (-hw + 0.15, hw - 0.15 - fw, strip_top + 0.4, h - 0.4 - fl);
                    if xl >= xh || yl >= yh {
                        break;
                    }
                    let (x, y) = (rng.r(xl, xh), rng.r(yl, yh));
                    let (g, ph) = (rng.r(0.016, 0.024), rng.r(0.0, TAU));
                    if seams.iter().any(|&u| u > x - 0.07 && u < x + fw + 0.07) {
                        continue;
                    }
                    let c = Vec2::new(x + 0.5 * fw, y + 0.5 * fl);
                    if flaps.iter().any(|f| f.centre().distance(c) < 0.5 * (fw + f.w) + 0.3) {
                        continue;
                    }
                    flaps.push(if k % 2 == 0 {
                        Flap { h0: Vec2::new(x, y), dir: Vec2::Y, w: fw, len: fl, g, rb: rng.r(0.03, 0.045), th: rng.r(2.55, 2.8), ph, sag: 0.0, pleat: 0.0, fringe: 0.0 }
                    } else {
                        Flap { h0: Vec2::new(x, y + fl), dir: Vec2::NEG_Y, w: fw, len: fl, g, rb: rng.r(0.07, 0.13), th: rng.r(0.5, 0.85), ph, sag: rng.r(0.12, 0.22), pleat: rng.r(0.008, 0.014), fringe: rng.r(0.015, 0.03) }
                    });
                    break;
                }
            }
        }

        // heavy tatters: long strips torn free down both sides and across the end, hanging from their
        // tops under their own weight (peeled off the board, relaxing to hang straight down, cupped
        // and swaying a little), their ends frayed into tails
        if dc >= 0.35 && backed {
            let nt = ((dc - 0.25) * area * 0.4).round() as usize;
            for _ in 0..nt {
                for _ in 0..30 {
                    let tw = rng.r(0.05, 0.15);
                    let tl = rng.r(0.3, 1.0).min(h * 0.45);
                    let (xl, xh, yl, yh) = (-hw + 0.1, hw - 0.1 - tw, strip_top + 0.12 + tl, h - 0.1);
                    if xl >= xh || yl >= yh {
                        break;
                    }
                    let (x, y) = (rng.r(xl, xh), rng.r(yl, yh));
                    let (g, ph) = (rng.r(0.012, 0.02), rng.r(0.0, TAU));
                    let (rb, th, sag, fringe) = (rng.r(0.04, 0.09), rng.r(0.3, 0.65), rng.r(0.06, 0.14), rng.r(0.02, 0.05));
                    if seams.iter().any(|&u| u > x - 0.05 && u < x + tw + 0.05) {
                        continue;
                    }
                    let t = Flap { h0: Vec2::new(x, y), dir: Vec2::NEG_Y, w: tw, len: tl, g, rb, th, ph, sag, pleat: 0.004, fringe };
                    if flaps.iter().any(|f| f.overlaps(&t, 0.07)) {
                        continue;
                    }
                    flaps.push(t);
                    break;
                }
            }
        }

        // holes: big rot holes, moth holes, pinholes
        let mut holes: Vec<Hole> = Vec::new();
        for (kind, n) in [(0usize, (dc * 0.65 * area).round() as usize), (1, (dc * area).round() as usize), (2, (dc * 2.5 * area).round() as usize)] {
            for _ in 0..n {
                for _ in 0..25 {
                    let r = match kind {
                        0 => (0.07 + 0.17 * rng.f().powf(1.6)) * (0.6 + 0.4 * dc),
                        1 => rng.r(0.022, 0.05),
                        _ => rng.r(0.005, 0.014),
                    };
                    let m = r * 1.35 + 0.05;
                    let (xl, xh, yl, yh) = (-hw + m, hw - m, strip_top + 0.06 + m, h - m);
                    if xl >= xh || yl >= yh {
                        continue;
                    }
                    let c = Vec2::new(rng.r(xl, xh), rng.r(yl, yh));
                    if holes.iter().any(|o| o.c.distance(c) < (o.r + r) * 1.2 + 0.03) || flaps.iter().any(|f| f.near(c, r * 1.3 + 0.06)) {
                        continue;
                    }
                    holes.push(Hole::new(&mut rng, c, r, kind, dc));
                    break;
                }
            }
        }
        for st in sts.iter().filter(|q| q.state == 2) {
            for p in [st.a, st.b] {
                holes.push(Hole::plain(p, thr * 0.9));
            }
        }
        let (lo2, hi2) = (Vec2::new(-hw - 0.3, -0.3), Vec2::new(hw + 0.3, h + 0.3));
        let mut hb = Buckets::new(lo2, hi2, 0.1);
        for (i, ho) in holes.iter().enumerate() {
            hb.add(i as u32, ho.c, ho.reach() + 0.12);
        }
        let mut sb = Buckets::new(lo2, hi2, 0.1);
        for (i, st) in sts.iter().enumerate() {
            sb.add(i as u32, (st.a + st.b) * 0.5, 0.5 * st.a.distance(st.b) + thr * 7.0);
        }
        let empty = Arc::new(Drape { o: Vec2::ZERO, sp: 1.0, nx: 0, ny: 0, d: Vec::new() });
        let mut f = Felt { seed: s.seed, dc, w, h, hw, t, er, kh: 3.5, pillow, seam, seams, gap, thr, backed, sts, holes, flaps, slits, strips, slit_top, strip_top, hb, sb, drape: empty, gmin: 0.0 };
        // threads over torn-away felt are gone with it
        let gone: Vec<bool> = f.sts.iter().map(|st| [st.a, st.b].iter().any(|&p| f.torn_d(p) < f.thr * 2.0 || f.fold(p).is_some() || p.y < f.tear(p.x) + 0.01)).collect();
        for (st, g) in f.sts.iter_mut().zip(gone) {
            if g {
                st.state = 2;
            }
        }
        f.drape = drape_for(&f, s.hash());
        f
    }

    fn tear(&self, x: f32) -> f32 {
        if self.dc <= 0.2 {
            return 0.0;
        }
        self.dc * (0.008 + 0.03 * vn2(self.seed + 5, Vec2::new(x * 7.0, 0.3)) + 0.012 * vn2(self.seed + 6, Vec2::new(x * 23.0, 0.7)))
    }
    /// Distance to the outer edge (scissor-cut hem; the bottom torn with decay) and if torn.
    fn border(&self, p: Vec2) -> (f32, bool) {
        let sc = (vn2(self.seed, p * 9.0) - 0.5) * 0.006 * (0.3 + self.dc);
        let side = (p.x + self.hw).min(self.hw - p.x).min(self.h - p.y) + sc;
        let (bot, torn) = if self.dc > 0.2 { ((p.y - self.tear(p.x)) * self.kh, true) } else { (p.y + sc, false) };
        if bot < side {
            (bot, torn)
        } else {
            (side, false)
        }
    }
    /// Distance to the torn cuts (holes, flap tears, slits), unscaled.
    fn torn_d(&self, p: Vec2) -> f32 {
        let mut d = f32::MAX;
        for &i in self.hb.get(p) {
            d = d.min(self.holes[i as usize].sd(p));
        }
        for f in &self.flaps {
            d = d.min(f.cut(p, self.gmin));
        }
        if p.y < self.slit_top + 0.06 {
            for q in &self.slits {
                d = d.min(q.sd(p, self.gmin));
            }
        }
        d
    }
    /// The mesher's distance: torn cuts scaled by `kh` so their rims roll tighter (thin, compressed).
    fn sdk(&self, p: Vec2) -> (f32, bool) {
        let (mut d, mut torn) = self.border(p);
        for &u in &self.seams {
            let e = (p.x - u).abs() - self.gap * 0.5;
            if e < d {
                d = e;
                torn = false;
            }
        }
        let e = self.torn_d(p) * self.kh;
        if e < d {
            d = e;
            torn = true;
        }
        (d, torn)
    }
    fn sdf(&self, p: Vec2) -> f32 {
        self.sdk(p).0
    }
    fn grad(&self, p: Vec2) -> Vec2 {
        let e = 0.001;
        Vec2::new(self.sdf(p + Vec2::X * e) - self.sdf(p - Vec2::X * e), self.sdf(p + Vec2::Y * e) - self.sdf(p - Vec2::Y * e)).normalize_or(Vec2::Y)
    }
    /// A point carried by a hinge (flap, strip, tongue): hinge foot, unfolding direction, distance
    /// from the hinge, bend radius and angle; and for a hanging strip or sheet its gravity length
    /// and its sway and pleat offset.
    #[allow(clippy::type_complexity)]
    fn fold(&self, p: Vec2) -> Option<(Vec2, Vec2, f32, f32, f32, f32, Vec3)> {
        for f in &self.flaps {
            if let Some((h, s)) = f.fold(p) {
                let off = if f.sag > 0.0 {
                    let (l, k) = (h.x - f.h0.x, (s / f.len).clamp(0.0, 1.2));
                    let lam = 0.07 + 0.05 * f.ph.sin().abs();
                    Vec3::X * (f.pleat * 1.5 * k * k * (2.7 * s + f.ph).sin()) + Vec3::Z * (f.pleat * (TAU * l / lam + f.ph).sin() * sstep(0.0, 0.18, s) + f.pleat * 2.0 * k * k * k)
                } else {
                    Vec3::ZERO
                };
                return Some((h, f.dir, s, f.rb, f.th, f.sag, off));
            }
        }
        if p.y < self.strip_top {
            for st in &self.strips {
                if p.x > st.x0 && p.x < st.x1 && p.y < st.hinge {
                    return Some((Vec2::new(p.x, st.hinge), Vec2::NEG_Y, st.hinge - p.y, st.rb, st.th, 0.0, Vec3::ZERO));
                }
            }
        }
        for &i in self.hb.get(p) {
            let ho = &self.holes[i as usize];
            if ho.tongues.is_empty() {
                continue;
            }
            let q = p - ho.c;
            let rho = q.length();
            if rho < 1e-5 {
                continue;
            }
            let a = q.y.atan2(q.x);
            if rho >= ho.base(a).0 {
                continue;
            }
            let (_, _, k, bw) = ho.tongue(a);
            let Some(k) = k else { continue };
            let tg = &ho.tongues[k];
            let s = (ho.lobes(a) - rho).max(0.0);
            let u = q / rho;
            return Some((p + u * s, -u, s, tg.rb, tg.th * (0.45 + 0.55 * bw), 0.0, Vec3::ZERO));
        }
        None
    }
    /// Rotten felt round a big hole has come away from the board.
    fn lift(&self, p: Vec2) -> f32 {
        if self.dc <= 0.0 {
            return 0.0;
        }
        let mut z = 0.0;
        for &i in self.hb.get(p) {
            let ho = &self.holes[i as usize];
            if ho.r > 0.035 {
                z += 0.007 * self.dc * (ho.r / 0.15).min(1.3) * (-ho.sd(p).max(0.0) / 0.03).exp();
            }
        }
        z
    }
    fn mid(&self, p: Vec2) -> Vec3 {
        let z0 = 0.5 * self.t;
        if let Some((h, dir, s, rb, th, sag, off)) = self.fold(p) {
            let (a, b) = if sag > 0.0 { hang_bend(s, rb, th, sag) } else { bend(s, rb, th) };
            return Vec3::new(h.x, h.y, z0 + self.lift(h)) + self.drape.at(h) + Vec3::new(dir.x, dir.y, 0.0) * a + Vec3::Z * b + off;
        }
        Vec3::new(p.x, p.y, z0 + self.lift(p)) + self.drape.at(p)
    }
    fn normal(&self, p: Vec2) -> Vec3 {
        let e = 0.0025;
        (self.mid(p + Vec2::X * e) - self.mid(p - Vec2::X * e)).cross(self.mid(p + Vec2::Y * e) - self.mid(p - Vec2::Y * e)).normalize_or(Vec3::Z)
    }
    /// Thickness: base factor (+-20 %, compressed and thin at torn rims and on tongues), the front's
    /// factor (the terrace where the top layer has gone) and the lifted lip of that layer's edge.
    fn thick(&self, p: Vec2) -> (f32, f32, f32) {
        let v = 0.55 * vn2(self.seed + 41, p * 3.1) + 0.45 * vn2(self.seed + 42, p * 7.3);
        let mut tb = 0.8 + 0.4 * v;
        let (mut tf, mut lip) = (1.0f32, 0.0f32);
        for &i in self.hb.get(p) {
            let ho = &self.holes[i as usize];
            if ho.r < 0.015 {
                continue;
            }
            let q = p - ho.c;
            let rho = q.length();
            let a = q.y.atan2(q.x);
            tb *= 0.4 + 0.6 * sstep(0.0, 0.02, ho.sd(p).max(0.0));
            let bs = ho.base(a).0;
            if rho < bs {
                tb *= 0.55;
            }
            if ho.rec > 0.0 {
                let top = bs + ho.recess(a);
                tf = tf.min(0.55 + 0.45 * sstep(top - 0.003, top + 0.005, rho));
                let x = (rho - top - 0.004) / 0.003;
                lip += 0.0018 * (-x * x).exp();
            }
        }
        (tb, tf, lip)
    }
    fn lumps(&self, p: Vec2) -> f32 {
        self.t * (0.1 * (vn2(self.seed + 51, p * 5.0) - 0.5) + 0.05 * (vn2(self.seed + 52, p * 9.0) - 0.5))
    }
    fn pillow_at(&self, p: Vec2) -> f32 {
        let fade = sstep(0.0, 0.3, p.y.min(self.h - p.y));
        if self.seams.is_empty() {
            return self.pillow * 0.5 * fade * sstep(0.0, 0.25, self.border(p).0);
        }
        let mut dn = (p.x + self.hw).min(self.hw - p.x);
        for &u in &self.seams {
            dn = dn.min((p.x - u).abs());
        }
        let k = (dn / (self.seam * 0.5)).clamp(0.0, 1.0);
        self.pillow * (k * (2.0 - k)).powf(0.8) * fade
    }
    /// Thread tension: dimples at the needle holes and a groove under the thread.
    fn pinch(&self, p: Vec2) -> f32 {
        let thr = self.thr;
        let mut z = 0.0;
        for &i in self.sb.get(p) {
            let st = &self.sts[i as usize];
            if st.state == 2 {
                continue;
            }
            for e in [st.a, st.b] {
                let q = (p - e).length() / (thr * 2.4);
                z += thr * 0.95 * st.tension * (-q * q).exp();
            }
            let ab = st.b - st.a;
            let u = ((p - st.a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            if st.state == 0 || u < st.cut * 0.6 || u > 1.0 - (1.0 - st.cut) * 0.6 {
                let q = (p - (st.a + ab * u)).length() / (thr * 1.5);
                z += thr * 0.4 * st.tension * (-q * q).exp();
            }
        }
        z.min(self.t * 0.4)
    }
    fn pos(&self, p: Vec2, d: f32, front: bool) -> Vec3 {
        let m0 = self.mid(p);
        let n = self.normal(p);
        let (tb, tf, lip) = self.thick(p);
        let half = 0.5 * self.t * tb;
        let x = (d / self.er).clamp(0.0, 1.0);
        let prof = (1.0 - (1.0 - x) * (1.0 - x)).sqrt();
        if front {
            let up = half * tf + self.pillow_at(p) + self.lumps(p) + lip - self.pinch(p);
            m0 + n * (up.max(half * 0.3) * prof)
        } else {
            m0 - n * (half * prof)
        }
    }
    fn surf(&self, p: Vec2) -> Vec3 {
        self.pos(p, self.sdf(p).max(0.0), true)
    }
    fn back(&self, p: Vec2) -> bool {
        !self.backed || self.fold(p).is_some() || (self.dc > 0.0 && self.drape.at(p).z + self.lift(p) > 0.002 && self.sdf(p) < 0.035)
    }
    /// Split cells along torn edges (rims, terraces, tongues), slits, the torn bottom and tight hinges.
    fn refine(&self, c: Vec2, hc: f32) -> bool {
        let m = 0.5 * hc;
        let erh = self.er / self.kh;
        for &i in self.hb.get(c) {
            let ho = &self.holes[i as usize];
            let d = ho.sd(c);
            if d > -m && d < erh + m {
                return true;
            }
        }
        for f in &self.flaps {
            let d = f.cut(c, self.gmin);
            if d > -m && d < erh + m {
                return true;
            }
            let (l, s) = f.local(c);
            if f.rb < 0.06 && l > -f.g - m && l < f.w + f.g + m && s > -m && s < f.rb * f.th + m {
                return true;
            }
        }
        if c.y < self.slit_top + erh + m {
            for q in &self.slits {
                let d = q.sd(c, self.gmin);
                if d > -m && d < erh + m {
                    return true;
                }
            }
        }
        if self.dc > 0.2 {
            let d = c.y - self.tear(c.x);
            if d > -m && d < erh + m {
                return true;
            }
        }
        false
    }
    fn fine(&self, p: Vec2) -> bool {
        self.sb.get(p).iter().any(|&i| {
            let st = &self.sts[i as usize];
            if st.state == 2 {
                return false;
            }
            let ab = st.b - st.a;
            let u = ((p - st.a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            (p - (st.a + ab * u)).length() < self.thr * 5.0
        }) || self.hb.get(p).iter().any(|&i| self.holes[i as usize].r > 0.03 && self.holes[i as usize].sd(p) < 0.06) || self.flaps.iter().any(|f| f.sag > 0.0 && f.fold(p).is_some())
    }
    fn tint(&self, p: Vec2) -> f32 {
        let panel = self.seams.iter().filter(|u| p.x > **u).count() as f32;
        let mut k = 0.96 + 0.04 * (panel * 1.7 + self.seed as f32).sin() + 0.06 * (fbm2(self.seed + 11, p * 2.0) - 0.5);
        for &i in self.hb.get(p) {
            let ho = &self.holes[i as usize];
            if ho.r > 0.03 {
                k *= 1.0 - 0.3 * self.dc * (-ho.sd(p).max(0.0) / (0.5 * ho.r + 0.01)).exp();
            }
        }
        k
    }
    fn growth(&self, p: Vec2) -> f32 {
        1.0 + 0.035 * self.dc * (0.4 + 1.2 * vn2(self.seed + 63, p * 1.7))
    }
    /// Where the felt is open onto the board (lo, hi rects in cloth = piece xy): big holes, flap,
    /// tatter and strip scars and the torn bottom, each with a margin (they may overlap).
    fn windows(&self) -> Vec<(Vec2, Vec2)> {
        let mg = 0.03;
        let mut r: Vec<(Vec2, Vec2)> = Vec::new();
        for ho in self.holes.iter().filter(|h| h.r > 0.03) {
            let e = ho.reach() + mg;
            r.push((ho.c - Vec2::splat(e), ho.c + Vec2::splat(e)));
        }
        for f in &self.flaps {
            let (a, b) = f.rect();
            r.push((a - Vec2::splat(mg), b + Vec2::splat(mg)));
        }
        if self.slit_top > 0.0 {
            r.push((Vec2::new(-self.hw, -0.02), Vec2::new(self.hw, self.slit_top + mg)));
        }
        let (lo, hi) = (Vec2::new(-self.hw - 0.02, -0.02), Vec2::new(self.hw + 0.02, self.h + 0.02));
        r.into_iter().map(|(a, b)| (a.max(lo), b.min(hi))).filter(|(a, b)| b.x - a.x > 0.04 && b.y - a.y > 0.04).collect()
    }
    /// The instanced nap: a tuft (`tuft_mesh`) every ~4 cm over the face (flaps and tatters
    /// included), lying along the nap on the surface: (position, rotation, scale).
    fn tufts(&self, fz: f32) -> Vec<(Vec3, Quat, f32)> {
        let mut out = Vec::new();
        let sp = 0.034 / fz.sqrt().max(0.3);
        let (nx, ny) = ((self.w / sp) as usize + 2, (self.h / sp) as usize + 2);
        for j in 0..ny {
            for i in 0..nx {
                let mut fr = Rng::new(self.seed ^ 0x7A11 ^ (i as u32).wrapping_mul(0x9E37_79B9) ^ (j as u32).wrapping_mul(0x85EB_CA6B));
                let q = Vec2::new(-self.hw + (i as f32 + 0.5 + 0.35 * fr.s()) * sp, (j as f32 + 0.5 + 0.35 * fr.s()) * sp);
                let d = self.sdf(q);
                if d < self.er + 0.012 || q.y > self.h - 0.01 || self.pinch(q) > 0.0015 {
                    continue;
                }
                let n = self.normal(q);
                let e = 0.003;
                let tx = (self.mid(q + Vec2::X * e) - self.mid(q - Vec2::X * e)).normalize_or(Vec3::X);
                let ty = n.cross(tx);
                let phi = TAU * 1.6 * vn2(self.seed + 71, q * 1.8) + 0.5 * fr.s();
                let nap = (tx * phi.cos() + ty * phi.sin()).normalize_or(tx);
                let nap = (nap - n * n.dot(nap)).normalize_or(tx);
                let rot = Quat::from_mat3(&Mat3::from_cols(nap, n.cross(nap), n));
                out.push((self.pos(q, d, true), rot, fr.r(0.85, 1.15)));
            }
        }
        out
    }
    fn rim(&self, ho: &Hole, a: f32, inset: f32) -> Vec2 {
        ho.c + Vec2::new(a.cos(), a.sin()) * (ho.outline(a).0 + inset)
    }
    /// Every cut edge as segments (marching squares at 4 mm in 2 cm cells near an edge), with
    /// whether it is torn; detail-independent, so every LOD roots the same fibres.
    fn edge_segments(&self) -> Vec<(Vec2, Vec2, bool)> {
        let cs = 0.02f32;
        let sub = 5usize;
        let (nx, ny) = ((self.w / cs) as usize + 7, (self.h / cs) as usize + 7);
        let o = Vec2::new(-self.hw - 3.0 * cs, -3.0 * cs);
        let dv: Vec<f32> = geo::par_map(nx * ny, |q| self.sdf(o + Vec2::new((q % nx) as f32, (q / nx) as f32) * cs));
        let cells: Vec<usize> = (0..(nx - 1) * (ny - 1))
            .filter(|&q| {
                let (i, j) = (q % (nx - 1), q / (nx - 1));
                let c = [dv[j * nx + i], dv[j * nx + i + 1], dv[(j + 1) * nx + i], dv[(j + 1) * nx + i + 1]];
                let mn = c.iter().fold(f32::MAX, |a, b| a.min(*b));
                let mx = c.iter().fold(f32::MIN, |a, b| a.max(*b));
                mn < 0.035 && mx > -0.035
            })
            .collect();
        let segs: Vec<Vec<(Vec2, Vec2, bool)>> = geo::par_map(cells.len(), |k| {
            let q = cells[k];
            let (i, j) = (q % (nx - 1), q / (nx - 1));
            let c0 = o + Vec2::new(i as f32, j as f32) * cs;
            let hs = cs / sub as f32;
            let at = |a: usize, b: usize| c0 + Vec2::new(a as f32, b as f32) * hs;
            let mut sv = vec![0.0f32; (sub + 1) * (sub + 1)];
            for b in 0..=sub {
                for a in 0..=sub {
                    sv[b * (sub + 1) + a] = self.sdf(at(a, b));
                }
            }
            let mut out = Vec::new();
            for b in 0..sub {
                for a in 0..sub {
                    let p = [at(a, b), at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)];
                    let d = [sv[b * (sub + 1) + a], sv[b * (sub + 1) + a + 1], sv[(b + 1) * (sub + 1) + a + 1], sv[(b + 1) * (sub + 1) + a]];
                    let mut x: Vec<Vec2> = Vec::with_capacity(4);
                    for e in 0..4 {
                        let (u, v) = (d[e], d[(e + 1) % 4]);
                        if (u < 0.0) != (v < 0.0) {
                            x.push(p[e].lerp(p[(e + 1) % 4], u / (u - v)));
                        }
                    }
                    for pair in x.chunks_exact(2) {
                        out.push((pair[0], pair[1], self.sdk((pair[0] + pair[1]) * 0.5).1));
                    }
                }
            }
            out
        });
        segs.into_iter().flatten().collect()
    }

    /// A fibre teased out of a cut edge at `q`: mostly short spikes (the halo), some long curly
    /// strands drooping under their weight.
    fn edge_fibre(&self, m: &mut CMesh, b: &Brush, fr: &mut Rng, q: Vec2, torn: bool, kt: f32) {
        let out2 = -self.grad(q);
        let qi = q - out2 * 0.0008;
        let root = self.mid(qi);
        let n = self.normal(qi);
        let out3 = (self.mid(q + out2 * 0.002) - self.mid(q - out2 * 0.002)).normalize_or(Vec3::Z);
        let along = n.cross(out3).normalize_or(Vec3::X);
        let dc = self.dc;
        let long = (if torn { 0.13 } else { 0.06 }) * (0.6 + 0.6 * dc);
        if fr.f() < long {
            let len = fr.r(0.008, if torn { 0.032 } else { 0.018 }) * (0.6 + 0.6 * dc) * kt;
            let r = fr.r(0.0002, 0.00034);
            let d0 = (out3 * 0.8 + n * fr.r(-0.3, 0.6) + along * (fr.s() * 0.7) + Vec3::NEG_Y * 0.25).normalize_or(out3);
            let curl = fr.dir() * 0.7 + Vec3::NEG_Y * 0.6;
            let side = d0.any_orthonormal_vector();
            let (wa, wf, wp) = (fr.r(0.05, 0.18), fr.r(1.5, 4.0), fr.r(0.0, TAU));
            let pts: Vec<Vec3> = (0..3)
                .map(|i| {
                    let u = i as f32 / 2.0;
                    root + (d0 * u + curl * (u * u * 0.5)) * len + side * (wa * len * u * (wf * u * TAU + wp).sin())
                })
                .collect();
            geo::tube(m, b, &pts, &|s| r * (1.0 - s), 3, None, 1.0, (false, false));
        } else {
            let len = fr.r(0.0015, if torn { 0.0085 } else { 0.005 }) * (0.75 + 0.45 * dc) * kt;
            let r = fr.r(0.00016, 0.0003);
            let d = (out3 * 0.75 + n * fr.r(-0.45, 0.75) + along * (fr.s() * 0.55) + Vec3::NEG_Y * 0.12).normalize_or(out3);
            geo::spike(m, b, root, root + d * len, r);
        }
    }

    /// The fibre geometry: [edge halo, hole bridges and webs, face tufts, pills] tris.
    fn fibres(&self, m: &mut CMesh, fb: &Brush, stride: usize, fz: f32, pl: f32) -> [usize; 4] {
        let dc = self.dc;
        let kt = (self.t / 0.04).clamp(0.4, 2.5).powf(0.3);
        let br = Brush { ao: crate::arch::craft::MICRO_AO, ..fb.shade(1.08) };
        let mut out = [0usize; 4];
        let mut em = CMesh::default();
        if fz > 0.0 {
            let segs = self.edge_segments();
            let mut rng = Rng::new(self.seed ^ 0xE06E);
            let (mut carry, mut idx) = (0.0f32, 0usize);
            for (a, b, torn) in &segs {
                let sp = (if *torn { 0.0042 } else { 0.0062 }) / ((0.8 + 0.4 * dc) * fz);
                carry += a.distance(*b) / sp;
                while carry >= 1.0 {
                    carry -= 1.0;
                    let u = rng.f();
                    idx += 1;
                    if idx % stride != 0 {
                        continue;
                    }
                    let mut fr = Rng::new(self.seed ^ (idx as u32).wrapping_mul(0x9E37_79B9));
                    self.edge_fibre(&mut em, &br, &mut fr, a.lerp(*b, u), *torn, kt);
                }
            }
        }
        // frayed ends: loose threads hanging from the tails of every tatter and peeled sheet
        if fz > 0.0 {
            for (fi, fl) in self.flaps.iter().enumerate().filter(|(_, f)| f.fringe > 0.0) {
                let mut fr = Rng::new(self.seed ^ (fi as u32 + 7).wrapping_mul(0xC2B2_AE35));
                let nth = (fl.w / 0.006 * fz) as usize;
                for k in 0..nth {
                    let (l, len, r, sw) = (fr.r(0.0, fl.w), fr.r(0.015, 0.065) * (0.6 + 0.6 * dc), fr.r(0.00022, 0.0004), fr.s());
                    if k % stride != 0 {
                        continue;
                    }
                    let p = fl.h0 + Vec2::X * l + fl.dir * (fl.end(l) - 0.004);
                    if self.sdf(p) < 0.0 {
                        continue;
                    }
                    let a = self.mid(p);
                    let n = self.normal(p);
                    let down = (self.mid(p + fl.dir * 0.003) - self.mid(p - fl.dir * 0.003)).normalize_or(Vec3::NEG_Y);
                    let d0 = (down + n * (0.3 * sw)).normalize_or(down);
                    let pts: Vec<Vec3> = (0..4)
                        .map(|i| {
                            let u = i as f32 / 3.0;
                            a + d0 * (len * u) + Vec3::NEG_Y * (0.5 * len * u * u) + Vec3::X * (sw * 0.2 * len * u * u)
                        })
                        .collect();
                    geo::tube(&mut em, &br, &pts, &|s| r * (1.0 - 0.7 * s), 3, None, 1.0, (false, false));
                }
            }
        }
        out[0] = em.tris();
        m.append(&em);

        // fibres bridging the holes (some broken, hanging) and a web of short ones round the rim
        let mut hm = CMesh::default();
        if dc > 0.0 && fz > 0.0 {
            for (hi, ho) in self.holes.iter().enumerate().filter(|(_, h)| h.r > 0.035) {
                let mut fr = Rng::new(self.seed ^ (hi as u32 + 1).wrapping_mul(0x85EB_CA6B));
                let nbr = ((4.0 + 32.0 * ho.r) * dc * fz).round() as usize;
                for k in 0..nbr {
                    let a1 = fr.r(0.0, TAU);
                    let a2 = a1 + PI + fr.s() * 0.9;
                    let broken = fr.f() < 0.3;
                    let (sag, cut, rr) = (fr.r(0.04, 0.2), fr.r(0.3, 0.7), fr.r(0.00022, 0.0004));
                    let wob = fr.dir() * 0.004;
                    if k % stride != 0 {
                        continue;
                    }
                    let p1 = self.mid(self.rim(ho, a1, 0.0015));
                    let p2 = self.mid(self.rim(ho, a2, 0.0015));
                    let len = p1.distance(p2);
                    let sd = (Vec3::NEG_Y + Vec3::NEG_Z * 0.35).normalize() * (len * sag);
                    let path = |u: f32| p1.lerp(p2, u) + sd * (4.0 * u * (1.0 - u)) + wob * ((TAU * u).sin() * len);
                    let nseg = ((len / 0.012) as usize).clamp(6, 22);
                    if broken {
                        for (from, to) in [(0.0f32, cut - 0.02), (1.0f32, cut + 0.02)] {
                            let half = (nseg / 2).max(3);
                            let pts: Vec<Vec3> = (0..=half)
                                .map(|i| {
                                    let s = i as f32 / half as f32;
                                    path(from + (to - from) * s) + Vec3::NEG_Y * (s * s * len * 0.18)
                                })
                                .collect();
                            geo::tube(&mut hm, &br, &pts, &|s| rr * (1.0 - 0.6 * s), 3, None, 1.0, (false, true));
                        }
                    } else {
                        let pts: Vec<Vec3> = (0..=nseg).map(|i| path(i as f32 / nseg as f32)).collect();
                        geo::tube(&mut hm, &br, &pts, &|_| rr, 3, None, 1.0, (false, false));
                    }
                }
                let nw = (TAU * ho.r * 1.1 / 0.02 * dc * fz).round() as usize;
                for k in 0..nw {
                    let a1 = fr.r(0.0, TAU);
                    let a2 = a1 + fr.s().signum() * fr.r(0.12, 0.45);
                    let (sag, rr, inn) = (fr.r(0.1, 0.35), fr.r(0.00014, 0.00026), fr.r(0.0, 0.012));
                    if k % stride != 0 {
                        continue;
                    }
                    let p1 = self.mid(self.rim(ho, a1, 0.001));
                    let p2 = self.mid(self.rim(ho, a2, 0.001));
                    let len = p1.distance(p2);
                    let mp = (p1 + p2) * 0.5;
                    let toc = (Vec3::new(ho.c.x, ho.c.y, mp.z) - mp).normalize_or(Vec3::NEG_Y);
                    let pts: Vec<Vec3> = (0..=6)
                        .map(|i| {
                            let u = i as f32 / 6.0;
                            p1.lerp(p2, u) + (toc * (len * sag + inn) + Vec3::NEG_Y * (len * 0.15)) * (4.0 * u * (1.0 - u))
                        })
                        .collect();
                    geo::tube(&mut hm, &br, &pts, &|_| rr, 3, None, 1.0, (false, false));
                }
            }
        }
        out[1] = hm.tris();
        m.append(&hm);

        // fuzz tufts over the face, leaning along a nap that turns from patch to patch
        let frame = |q: Vec2| {
            let n = self.normal(q);
            let e = 0.003;
            let tx = (self.mid(q + Vec2::X * e) - self.mid(q - Vec2::X * e)).normalize_or(Vec3::X);
            (n, tx, n.cross(tx))
        };
        let cell_rng = |salt: u32, i: usize, j: usize| Rng::new(self.seed ^ salt ^ (i as u32).wrapping_mul(0x9E37_79B9) ^ (j as u32).wrapping_mul(0x85EB_CA6B));
        // face strays: long loose fibres (1-2.6 cm, bowed) leaving the face at grazing angles; they
        // stand off it and catch the light along every silhouette (the dense nap is instanced: tufts)
        let mut tm = CMesh::default();
        if fz > 0.0 {
            let sp = 0.026 / fz.sqrt();
            let (nx, ny) = ((self.w / sp) as usize + 1, (self.h / sp) as usize + 1);
            for j in 0..ny {
                for i in 0..nx {
                    if (j * nx + i) % stride != 0 {
                        continue;
                    }
                    let mut fr = cell_rng(0x7F7F, i, j);
                    let q0 = Vec2::new(-self.hw + (i as f32 + 0.5) * sp, (j as f32 + 0.5) * sp);
                    let near = if dc > 0.0 { (1.0 - self.torn_d(q0) / 0.08).clamp(0.0, 1.0) * dc } else { 0.0 };
                    if fr.f() > 0.2 + 0.35 * near {
                        continue;
                    }
                    let q = q0 + Vec2::new(fr.s(), fr.s()) * (0.5 * sp);
                    let d = self.sdf(q);
                    if d < self.er * 0.9 || q.y > self.h {
                        continue;
                    }
                    let (n, tx, ty) = frame(q);
                    let phi = TAU * 1.6 * vn2(self.seed + 71, q0 * 1.8);
                    let nap = tx * phi.cos() + ty * phi.sin();
                    let root = self.pos(q, d, true) + n * 0.0006;
                    let r = fr.r(0.00014, 0.00022);
                    let lift = fr.r(0.1, 0.4);
                    let d0 = (nap * lift.cos() + n * lift.sin() + (tx * fr.s() + ty * fr.s()) * 0.6).normalize_or(n);
                    let len = fr.r(0.01, 0.026) * (0.8 + 0.4 * dc) * kt;
                    let bow = n * (fr.r(0.12, 0.45) * len);
                    let pts = [root, root + d0 * (0.5 * len) + bow * 0.7, root + d0 * len + bow + fr.dir() * (0.15 * len)];
                    geo::tube(&mut tm, &br, &pts, &|s| r * 1.3 * (1.0 - 0.85 * s), 3, None, 1.0, (false, false));
                }
            }
        }
        out[2] = tm.tris();
        m.append(&tm);

        // pills: small matted balls of fibre with a few loose ends
        let mut pm = CMesh::default();
        if pl > 0.0 {
            let sp = 0.17 / ((0.5 + 0.6 * dc) * pl.sqrt());
            let (nx, ny) = ((self.w / sp) as usize + 1, (self.h / sp) as usize + 1);
            let pb = br.shade(1.04);
            for j in 0..ny {
                for i in 0..nx {
                    if (j * nx + i) % stride != 0 {
                        continue;
                    }
                    let mut fr = cell_rng(0x9111, i, j);
                    if fr.f() > 0.75 {
                        continue;
                    }
                    let q = Vec2::new(-self.hw + (i as f32 + fr.f()) * sp, (j as f32 + fr.f()) * sp);
                    let d = self.sdf(q);
                    if d < self.er || q.y > self.h {
                        continue;
                    }
                    let (n, tx, ty) = frame(q);
                    let r = fr.r(0.0009, 0.0024) * (0.8 + 0.4 * dc);
                    let c = self.pos(q, d, true) + n * (r * 0.25);
                    let seed = fr.bits() as u32;
                    geo::blob(&mut pm, &pb, c, [tx * r, ty * (r * fr.r(0.7, 1.0)), n * (r * 0.65)], 0.3, seed, false);
                    for _ in 0..2 + (fr.f() * 2.0) as usize {
                        let dir = (n * fr.r(0.2, 0.9) + tx * fr.s() + ty * fr.s()).normalize_or(n);
                        geo::spike(&mut pm, &br, c + dir * (r * 0.6), c + dir * (r * 0.6 + fr.r(0.0015, 0.004)), fr.r(0.00012, 0.0002));
                    }
                }
            }
        }
        out[3] = pm.tris();
        m.append(&pm);
        out
    }
}

/// One instanced nap tuft: a 4.5 cm patch of loose fibres in local space (x along the nap, z out
/// of the face), roots sunk a little: some clumped, most lying along the nap at low lifts, some
/// standing off and bowed; longer and wilder with decay.
fn tuft_mesh(b: &Brush, seed: u32, dc: f32, kt: f32) -> CMesh {
    let mut m = CMesh::default();
    let mut r = Rng::new(seed);
    let half = 0.0225;
    let clumps: Vec<Vec2> = (0..5).map(|_| Vec2::new(r.s(), r.s()) * half).collect();
    for k in 0..150 {
        let c = if k % 5 < 2 { clumps[k % clumps.len()] + Vec2::new(r.s(), r.s()) * 0.003 } else { Vec2::new(r.s(), r.s()) * half };
        let root = Vec3::new(c.x, c.y, 0.0009);
        let a = r.s() * (0.9 + 0.5 * dc);
        let lift = 0.25 + 0.95 * r.f().powf(0.9);
        let dir = Vec3::new(a.cos() * lift.cos(), a.sin() * lift.cos(), lift.sin());
        let len = r.r(0.003, 0.011) * (1.0 + 0.6 * r.f().powi(3)) * (0.85 + 0.35 * dc) * kt;
        let rad = r.r(0.00016, 0.0003);
        if len > 0.0055 {
            let bow = Vec3::new(r.s(), r.s(), 0.4 + r.f()) * (0.18 * len);
            let pts = [root, root + dir * (0.5 * len) + bow * 0.5, root + dir * len + bow];
            geo::tube(&mut m, b, &pts, &|s| rad * (1.0 - 0.8 * s), 3, None, 1.0, (false, false));
        } else {
            geo::spike(&mut m, b, root, root + dir * len, rad);
        }
    }
    // fibres standing off the face catch the light: lighter towards their tips (wool scatters)
    for (i, p) in m.pos.iter().enumerate() {
        let k = 1.0 + 0.22 * (p.z / 0.005).clamp(0.0, 1.0);
        for c in 0..3 {
            m.col[i][c] *= k;
        }
    }
    m
}

/// Settles the felt on its backing (position-based cloth, fixed steps and order: deterministic):
/// tacked along the top and at points down the sides, glued in patches that shrink with decay;
/// the unglued felt has swollen (rest lengths grow) and sags under gravity, so it slumps and bulges
/// off the board (never through it). Holes, flaps, strips and tongues are cut out of the lattice
/// (their hinges carry them); returns the mid-surface displacement.
fn settle(f: &Felt) -> Drape {
    let empty = Drape { o: Vec2::ZERO, sp: 1.0, nx: 0, ny: 0, d: Vec::new() };
    if !f.backed || f.dc < 0.05 {
        return empty;
    }
    let sp = 0.05f32;
    let (nx, ny) = ((f.w / sp).ceil() as usize + 3, (f.h / sp).ceil() as usize + 3);
    let o = Vec2::new(-f.hw - sp, -sp);
    let n = nx * ny;
    let at = |q: usize| o + Vec2::new((q % nx) as f32, (q / nx) as f32) * sp;
    let void = |p: Vec2| f.torn_d(p) < 0.0 || f.fold(p).is_some() || p.y < f.tear(p.x);
    let mat: Vec<bool> = (0..n)
        .map(|q| {
            let p = at(q);
            p.x >= -f.hw - 1e-4 && p.x <= f.hw + 1e-4 && p.y >= -1e-4 && p.y <= f.h + 1e-4 && !void(p)
        })
        .collect();
    let unglue = 0.3 + 0.3 * f.dc;
    let inv: Vec<f32> = (0..n)
        .map(|q| {
            let p = at(q);
            if !mat[q] {
                return 0.0;
            }
            let tack = p.y > f.h - 0.6 * sp || (p.x.abs() > f.hw - 0.6 * sp && (p.y / 0.4).fract() < 0.2 && p.y > 0.3);
            let rot = f.holes.iter().any(|ho| ho.r > 0.035 && ho.sd(p) < 0.06);
            let glued = !rot && fbm2(f.seed + 61, p * 1.3) > unglue;
            if tack || glued {
                0.0
            } else {
                1.0
            }
        })
        .collect();
    let mut cons: Vec<(u32, u32, f32, f32)> = Vec::new();
    for q in 0..n {
        if !mat[q] {
            continue;
        }
        let (i, j) = ((q % nx) as i64, (q / nx) as i64);
        for (dx, dy, k) in [(1i64, 0i64, 1.0f32), (0, 1, 1.0), (1, 1, 0.6), (-1, 1, 0.6), (2, 0, 0.3), (0, 2, 0.3)] {
            let (i2, j2) = (i + dx, j + dy);
            if i2 < 0 || j2 < 0 || i2 >= nx as i64 || j2 >= ny as i64 {
                continue;
            }
            let q2 = j2 as usize * nx + i2 as usize;
            if !mat[q2] || (inv[q] == 0.0 && inv[q2] == 0.0) {
                continue;
            }
            let (p, p2) = (at(q), at(q2));
            if void((p + p2) * 0.5) || ((dx.abs() == 2 || dy == 2) && (void(p.lerp(p2, 0.25)) || void(p.lerp(p2, 0.75)))) {
                continue;
            }
            cons.push((q as u32, q2 as u32, p.distance(p2) * f.growth((p + p2) * 0.5), k));
        }
    }
    let rest: Vec<Vec3> = (0..n).map(|q| at(q).extend(0.0)).collect();
    let mut x: Vec<Vec3> = (0..n).map(|q| rest[q] + Vec3::Z * if inv[q] > 0.0 { 0.0015 * (0.4 + vn2(f.seed + 65, at(q) * 3.0)) } else { 0.0 }).collect();
    let mut prev = x.clone();
    let g = Vec3::new(0.0, -0.0012, 0.0);
    for _ in 0..170 {
        for q in 0..n {
            if inv[q] > 0.0 {
                let v = (x[q] - prev[q]) * 0.9;
                prev[q] = x[q];
                x[q] += v + g;
            }
        }
        for _ in 0..6 {
            for &(a, b, l, k) in &cons {
                let (a, b) = (a as usize, b as usize);
                let d = x[b] - x[a];
                let len = d.length();
                if len < 1e-9 {
                    continue;
                }
                let c = d * (k * (len - l) / (len * (inv[a] + inv[b])));
                x[a] += c * inv[a];
                x[b] -= c * inv[b];
            }
            for p in x.iter_mut() {
                p.z = p.z.max(0.0);
            }
        }
    }
    // displacement; cut-out nodes take their neighbours' (so hinges and rims read smoothly)
    let mut d: Vec<Option<Vec3>> = (0..n).map(|q| mat[q].then(|| x[q] - rest[q])).collect();
    for _ in 0..8 {
        let snap = d.clone();
        for q in 0..n {
            if snap[q].is_some() {
                continue;
            }
            let (i, j) = ((q % nx) as i64, (q / nx) as i64);
            let (mut acc, mut c) = (Vec3::ZERO, 0.0);
            for (di, dj) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                let (a, b) = (i + di, j + dj);
                if a >= 0 && b >= 0 && a < nx as i64 && b < ny as i64 {
                    if let Some(v) = snap[b as usize * nx + a as usize] {
                        acc += v;
                        c += 1.0;
                    }
                }
            }
            if c > 0.0 {
                d[q] = Some(acc / c);
            }
        }
    }
    let mut dd: Vec<Vec3> = d.into_iter().map(|v| v.unwrap_or(Vec3::ZERO)).collect();
    for _ in 0..2 {
        let snap = dd.clone();
        for q in 0..n {
            if mat[q] && inv[q] == 0.0 {
                continue;
            }
            let (i, j) = (q % nx, q / nx);
            let nb = |a: usize, b: usize| snap[b.min(ny - 1) * nx + a.min(nx - 1)];
            dd[q] = snap[q] * 0.5 + (nb(i.saturating_sub(1), j) + nb(i + 1, j) + nb(i, j.saturating_sub(1)) + nb(i, j + 1)) * 0.125;
        }
    }
    Drape { o, sp, nx, ny, d: dd }
}

/// The settle runs once per piece (all LODs share it).
fn drape_for(f: &Felt, key: u64) -> Arc<Drape> {
    static CACHE: OnceLock<Mutex<HashMap<u64, Arc<Drape>>>> = OnceLock::new();
    let c = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(d) = c.lock().unwrap().get(&key) {
        return d.clone();
    }
    let d = Arc::new(settle(f));
    let mut g = c.lock().unwrap();
    if g.len() > 64 {
        g.clear();
    }
    g.insert(key, d.clone());
    d
}

pub fn felt_sheet(s: &Spec, detail: f32) -> Built {
    let mut f = Felt::new(s);
    let (w, h, hw) = (f.w, f.h, f.hw);
    let hc = (w * h / 24_000.0).sqrt().clamp(0.010, 0.022) / detail.max(0.05);
    let (nu, nv) = ((w / hc).ceil() as usize + 5, (h / hc).ceil() as usize + 5);
    let o = Vec2::new(-hw - 2.0 * hc, -2.0 * hc);
    // the rim bands at equal angles round the rolled edge's quarter circle
    let nb = if detail >= 1.0 {
        3
    } else if detail >= 0.5 {
        3
    } else if detail >= 0.25 {
        2
    } else {
        1
    };
    let levels: Vec<f32> = (0..=nb).map(|k| f.er * (1.0 - (k as f32 / nb as f32 * FRAC_PI_2).cos())).collect();
    let sub = if detail >= 1.0 { 2 } else if detail >= 0.25 { 3 } else { 2 };
    f.gmin = 1.6 * hc / sub as f32;
    // the fibres root on LOD0's cut edges at every level (exact subsets, so the bake finds them)
    let gmin0 = 1.6 * (w * h / 24_000.0).sqrt().clamp(0.010, 0.022) / 2.0;
    let fb = Brush::set(class::FELT, s.s("set", "felt_wool"), s.dye("color"), 0.0);
    let mut m = CMesh::default();
    let sdf = |p: Vec2| f.sdf(p);
    let pos = |p: Vec2, d: f32, front: bool| f.pos(p, d, front);
    let tint = |p: Vec2, _d: f32| f.tint(p);
    let back = |p: Vec2| f.back(p);
    let fine = |p: Vec2| f.fine(p);
    let refine = |p: Vec2| f.refine(p, hc);
    geo::sheet(&mut m, &fb, &fb.shade(0.85), &Sheet { o, nu, nv, hc, sdf: &sdf, pos: &pos, tint: &tint, levels: &levels, back: &back, fine: &fine, block: if detail >= 0.5 { 3 } else { 2 }, refine: &refine, sub });
    let t_sheet = m.tris();

    let surf = |p: Vec2| f.surf(p);
    let nrm = |p: Vec2| {
        let e = 0.003;
        (surf(p + Vec2::X * e) - surf(p - Vec2::X * e)).cross(surf(p + Vec2::Y * e) - surf(p - Vec2::Y * e)).normalize_or(Vec3::Z)
    };
    let tb = Brush::set(class::THREAD, s.s("thread_set", "thread_wound"), Some(s.col("thread_color", [0.56, 0.5, 0.42])), 0.0);
    let plies = s.u("plies", 2).clamp(1, 4) as usize;
    let mut th = CMesh::default();
    for (k, st) in f.sts.iter().enumerate() {
        if st.state != 2 {
            stitch(&mut th, &tb, st, &surf, &nrm, f.thr, plies, detail, s.seed.wrapping_add(k as u32 * 31));
        }
    }
    let t_st = th.tris();
    m.append(&th);

    let mut parts = [0usize; 4];
    f.gmin = gmin0;
    // the dense nap: tufts instanced over the face (LOD0 only, near the camera)
    let fzv = s.f("fuzz", 1.0).clamp(0.0, 3.0);
    let kt = (f.t / 0.04).clamp(0.4, 2.5).powf(0.3);
    let fuzz = (detail >= 1.0 && fzv > 0.0).then(|| crate::arch::craft::Fuzz { mesh: tuft_mesh(&Brush { ao: crate::arch::craft::MICRO_AO, ..fb.shade(1.08) }, s.seed ^ 0x70F7, f.dc, kt), at: f.tufts(fzv), range: 1.2 });
    if detail >= 0.25 {
        let stride = (1.0 / detail).round().max(1.0) as usize;
        parts = f.fibres(&mut m, &fb, stride, s.f("fuzz", 1.0).clamp(0.0, 3.0), s.f("pills", 1.0).clamp(0.0, 3.0));
    }

    // the backing: C2's cardboard (two liners and a fluted core, cut and torn at its edges) when
    // the rigid family is present, else a TEMP plain slab
    let t0 = m.tris();
    let mut note_back = "";
    let mut nwin = 0usize;
    if f.backed {
        // the board shows where the felt is open: inside a margin round each hole, flap and tatter
        // scar and behind the torn bottom it is cut from the same board built at full detail
        // (liners and fluted core, washboarding, fibres; decay peels the liner off the flutes),
        // the hero hole's window at detail 1; under the felt the board is low
        let wins = if detail >= 0.5 { f.windows() } else { Vec::new() };
        nwin = wins.len();
        let big = f.holes.iter().filter(|h| h.r > 0.03).max_by(|a, b| a.r.total_cmp(&b.r)).map(|h| h.c);
        let hero = big.and_then(|c| wins.iter().position(|(a, b)| c.x > a.x && c.x < b.x && c.y > a.y && c.y < b.y)).filter(|_| detail >= 1.0);
        let slab = |sd: u32, dec: f32, det: f32| {
            let board = Spec { kind: "cardboard_slab".into(), params: serde_json::json!({"width": w + 0.1, "height": h + 0.06, "bend": 0.0, "thickness": 0.04, "tear": 0.03, "tape": false, "breaches": 0}), seed: sd, decay: dec };
            crate::arch::craft::rigid::build(&board, det).map(|b| {
                let mut bm = b.mesh;
                let (lo, hi) = bm.bounds();
                // fit it behind the felt: its front face at z = 0, bottom at y = 0, centred on x
                let off = Vec3::new(-(lo.x + hi.x) * 0.5, -lo.y, -hi.z);
                for p in &mut bm.pos {
                    *p += off;
                }
                bm
            })
        };
        // keep the triangles whose centroid lies inside (or outside) the given windows
        let clip = |bm: &mut CMesh, rects: &[(Vec2, Vec2)], inside: bool| {
            let hit = |q: Vec3| rects.iter().any(|(a, b)| q.x > a.x && q.x < b.x && q.y > a.y && q.y < b.y);
            let keep: Vec<u32> = bm.idx.chunks_exact(3).filter(|t| hit((bm.pos[t[0] as usize] + bm.pos[t[1] as usize] + bm.pos[t[2] as usize]) / 3.0) == inside).flatten().copied().collect();
            bm.idx = keep;
        };
        let sd = s.seed ^ 0xB0A2;
        match slab(sd, 0.0, detail.min(0.25)) {
            Some(mut bm) => {
                clip(&mut bm, &wins, false);
                m.append(&bm);
                if !wins.is_empty() {
                    let rest: Vec<(Vec2, Vec2)> = wins.iter().enumerate().filter(|(k, _)| Some(*k) != hero).map(|(_, r)| *r).collect();
                    if !rest.is_empty() {
                        if let Some(mut hm) = slab(sd, 0.75 * f.dc, 0.5) {
                            clip(&mut hm, &rest, true);
                            m.append(&hm);
                        }
                    }
                    if let Some(k) = hero {
                        if let Some(mut hm) = slab(sd, 0.75 * f.dc, 1.0) {
                            clip(&mut hm, &wins[k..k + 1], true);
                            m.append(&hm);
                        }
                    }
                }
            }
            None => {
                geo::slab(&mut m, &Brush::set(class::CARDBOARD, "kraft_liner", None, 0.0), Vec3::new(-hw - 0.05, 0.0, -0.05), Vec3::new(hw + 0.05, h + 0.05, 0.0));
                note_back = "; backing TEMP plain slab (no rigid cardboard_slab)";
            }
        }
    }
    let t_back = m.tris() - t0;

    let mut focus = Vec::new();
    if let Some(ho) = f.holes.iter().filter(|h| h.r > 0.03).max_by(|a, b| a.r.total_cmp(&b.r)) {
        let a = ho.tongues.first().map_or(0.8, |t| t.a + 0.6 * t.aw);
        focus.push((f.mid(f.rim(ho, a, 0.0)), Vec3::Z));
    }
    if let Some(fl) = f.flaps.first() {
        focus.push((f.mid(fl.h0 + Vec2::X * (0.5 * fl.w)), Vec3::Z));
    } else if let Some(&u) = f.seams.first() {
        focus.push((f.surf(Vec2::new(u, h * 0.55)), Vec3::Z));
    }
    focus.push((f.surf(Vec2::new(0.0, h * 0.5)), Vec3::Z));
    let tufts = fuzz.as_ref().map_or(String::new(), |z| format!("; nap {} tufts x {} tris instanced < {} m", z.at.len(), z.mesh.tris(), z.range));
    let big = f.holes.iter().filter(|h| h.r > 0.015).count();
    let note = format!(
        "tris sheet {t_sheet} stitches {t_st} edge-fuzz {} hole-fibres {} face-strays {} pills {} backing {t_back}; holes {big} flaps+tatters {} strips {} board-windows {nwin}{note_back}{tufts}",
        parts[0],
        parts[1],
        parts[2],
        parts[3],
        f.flaps.len(),
        f.strips.len(),
    );
    // fibres thinned (LOD1-2) or gone (LOD3): what that costs is their width
    Built { mesh: m, chains: Vec::new(), focus, note, err_m: (detail < 1.0).then_some(0.0008), fuzz }
}
