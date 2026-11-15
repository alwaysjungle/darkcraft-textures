//! Scene pieces for C3's craft maps (craft C1c): `pompom_tree`, `cotton_cloud`, `running_stitch`
//! and `sprig`. Numeric params, seeded, decay-aware (decay re-runs the builder as geometry:
//! matting, clumping, bald patches, torn cotton, broken and pulled-out stitches, drooping stems,
//! unwinding buds), each on a real contact: the ground at y = 0 (a glue foot, stitches diving into
//! the felt, stems pushed into it) or a thread from its anchor.
use super::{stitch, thread, Stitch};
use crate::arch::craft::geo::{self, fbm3, vn3, Rng};
use crate::arch::craft::{class, Brush, Built, CMesh, Chain, Spec, MICRO_AO};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k.max(1e-6)).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}
/// An ellipsoid's (approximate) signed distance.
fn ell(p: Vec3, c: Vec3, r: Vec3) -> f32 {
    (((p - c) / r).length() - 1.0) * r.min_element()
}
/// Evenly spread unit vectors (a Fibonacci sphere).
fn fib(i: usize, n: usize) -> Vec3 {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / n.max(1) as f32;
    let r = (1.0 - y * y).max(0.0).sqrt();
    let a = i as f32 * 2.399_963;
    Vec3::new(r * a.cos(), y, r * a.sin())
}
/// A colour faded toward a dusty grey by `k` (decay mats it).
fn micro(b: &Brush) -> Brush {
    Brush { ao: MICRO_AO, ..*b }
}
fn grad(f: &dyn Fn(Vec3) -> f32, p: Vec3, e: f32) -> Vec3 {
    Vec3::new(f(p + Vec3::X * e) - f(p - Vec3::X * e), f(p + Vec3::Y * e) - f(p - Vec3::Y * e), f(p + Vec3::Z * e) - f(p - Vec3::Z * e)) / (2.0 * e)
}
/// `p` pulled onto the zero set of `f` (Newton steps along the gradient) and the normal there.
fn onto(f: &dyn Fn(Vec3) -> f32, mut p: Vec3, e: f32) -> (Vec3, Vec3) {
    for _ in 0..4 {
        let g = grad(f, p, e);
        p -= g * (f(p) / g.length_squared().max(1e-8));
    }
    (p, grad(f, p, e).normalize_or(Vec3::Y))
}
fn vec3_param(s: &Spec, k: &str) -> Option<Vec3> {
    let a = s.params.get(k)?.as_array()?;
    Some(Vec3::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32))
}

/// `pompom_tree`: a yarn pom-pom tree (A01). The crown is 3-6 strand-shell balls: cut yarn strands,
/// each a tapered tube rooted deep in a lumpy core, its cut end capped and frayed into fibre tips;
/// the trunk a twig wound tight with yarn standing in a hot-glue foot on the ground (y = 0), one
/// branch up into a side ball. Decay mats it grey: strands shorten, lie down and clump, bald patches
/// show the core, the crown sags and squashes, the wrap loosens at the top with a hanging end.
pub fn pompom_tree(s: &Spec, detail: f32) -> Built {
    let dc = s.decay.clamp(0.0, 1.0);
    let mut rng = Rng::new(s.seed.wrapping_mul(0x2545_F491) ^ 0x9090);
    let ht = s.f("h", 2.2).clamp(0.4, 8.0);
    let rc = s.f("crown_r", 0.62).clamp(0.12, 3.0);
    let nb = s.u("balls", 4).clamp(3, 6) as usize;
    let tr = s.f("trunk_r", 0.045).clamp(0.008, 0.4);
    let yr = s.f("yarn_r", 0.008).clamp(0.002, 0.05);
    let sr = s.f("strand_r", 0.0045).clamp(0.0015, 0.08);
    let gap = s.f("gap", 0.017).clamp(0.006, 0.08);
    let sl = s.f("strand_len", 0.13).clamp(0.02, 0.4) * (1.0 - 0.35 * dc);
    let dens = s.f("density", 1.0).clamp(0.2, 3.0);
    let sb = Brush::set(class::POMPOM, s.s("set", ""), Some(s.col("color", [0.55, 0.12, 0.1])), 0.75 * dc);
    let mut m = CMesh::default();

    // the crown: one ball on top, the rest round it; decay sags and squashes it
    let c0 = Vec3::new(rng.s() * 0.03 * ht, ht - rc, rng.s() * 0.02 * ht);
    let rb = rc * (0.72 - 0.04 * nb as f32);
    let ring = (0.7 * (rc - 0.85 * rb)).max(0.2 * rc);
    let mut balls: Vec<(Vec3, f32)> = vec![(c0 + Vec3::Y * (0.22 * rc), rb * rng.r(0.95, 1.1))];
    let a0 = rng.r(0.0, TAU);
    for k in 1..nb {
        let a = a0 + TAU * (k - 1) as f32 / (nb - 1) as f32 + rng.s() * 0.35;
        balls.push((c0 + Vec3::new(a.cos() * ring, rng.r(-0.32, 0.05) * rc, a.sin() * ring), rb * rng.r(0.78, 1.0)));
    }
    for b in &mut balls {
        b.0.y -= 0.12 * dc * rc * (1.0 + (b.0 - c0).length() / rc);
    }
    let sq = 1.0 + 0.18 * dc;
    let depth = 0.55 * sl;
    // the shell the strands come out of (yarn under yarn); LOD3 sits it mid-way out the strands
    let inflate = if detail < 0.25 { 0.35 * sl } else { 0.15 * sl };
    let core = |p: Vec3| -> f32 {
        let mut d = f32::MAX;
        for (c, r) in &balls {
            let e = ((p - *c) * Vec3::new(1.0, sq, 1.0)).length() - (r - depth + inflate);
            d = if d == f32::MAX { e } else { smin(d, e, 0.07 * rc) };
        }
        d - 0.025 * rc * (fbm3(s.seed.wrapping_add(3), p * (5.0 / rc)) - 0.5)
    };
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (c, r) in &balls {
        lo = lo.min(*c - Vec3::splat(*r + 0.05));
        hi = hi.max(*c + Vec3::splat(*r + 0.05));
    }
    let cell = 0.028 * (rc / 0.62).clamp(0.3, 3.0) / detail.max(0.4);
    geo::nets(&mut m, &sb.shade(if detail < 0.25 { 0.9 } else { 0.72 }), lo, hi, cell, &core, &|p: Vec3| 0.9 + 0.2 * vn3(s.seed.wrapping_add(5), p * (60.0 / rc)));

    // the strands: the same set at every level (all randoms drawn first), fewer sides further out
    let mut nstr = 0usize;
    if detail >= 0.25 {
        let (sides, npts, tips) = if detail >= 1.0 { (5usize, 5usize, true) } else if detail >= 0.5 { (4, 3, false) } else { (3, 2, false) };
        let fb = micro(&sb);
        for (bi, (c, r)) in balls.iter().enumerate() {
            let rcore = r - depth;
            let n = (4.0 * rcore * rcore / (gap * gap) * 1.2 * dens) as usize;
            let mut fr = Rng::new(s.seed ^ (bi as u32 + 1).wrapping_mul(0x68E3_1DA4));
            for i in 0..n {
                let (j1, j2, j3) = (fr.dir(), fr.dir(), fr.dir());
                let (lk, rk, tw) = (fr.r(0.75, 1.2), fr.r(0.8, 1.15), fr.f());
                let dir = (fib(i, n) + j1 * 0.12).normalize_or(Vec3::Y);
                let root = *c + dir * Vec3::new(rcore, rcore / sq, rcore);
                // buried in another ball's core: never seen
                if balls.iter().enumerate().any(|(k, (c2, r2))| k != bi && ((root - *c2) * Vec3::new(1.0, sq, 1.0)).length() < r2 - depth + inflate - 0.012) {
                    continue;
                }
                // bald patches where the matted yarn has pulled out
                if dc > 0.0 && vn3(s.seed.wrapping_add(9), root * (4.5 / rc)) < 0.3 * dc {
                    continue;
                }
                // matting: strands lie down along the surface and clump
                let tang = (j2 - dir * dir.dot(j2)).normalize_or(dir.any_orthonormal_vector());
                let out = (dir * (1.0 - 0.55 * dc) + tang * (0.22 + 0.6 * dc) + j3 * 0.12).normalize_or(dir);
                let len = sl * lk;
                let r0 = sr * rk * (1.0 + 0.3 * dc);
                let curl = (j3 - out * out.dot(j3)).normalize_or(tang) * (0.42 * len);
                let pts: Vec<Vec3> = (0..npts)
                    .map(|k| {
                        let u = k as f32 / (npts - 1) as f32;
                        root - dir * (0.35 * len) + out * (len * u) + curl * (u * u) + (j1 - out * out.dot(j1)) * (0.12 * len * (5.0 * u + 6.0 * tw).sin() * u)
                    })
                    .collect();
                let side0 = out.cross(tang).normalize_or(out.any_orthonormal_vector());
                let refs: Vec<Vec3> = (0..npts)
                    .map(|k| {
                        let t = (pts[(k + 1).min(npts - 1)] - pts[k.saturating_sub(1)]).normalize_or(out);
                        let r = (side0 - t * t.dot(side0)).normalize_or(t.any_orthonormal_vector());
                        Quat::from_axis_angle(t, (3.0 + 3.5 * tw) * k as f32 / (npts - 1) as f32) * r
                    })
                    .collect();
                geo::tube(&mut m, &sb, &pts, &|u| r0 * (1.0 - 0.5 * u), sides, Some(&refs), 0.62, (false, true));
                nstr += 1;
                if tips {
                    // the cut end frays into a few fibres
                    let tip = pts[npts - 1];
                    let td = (pts[npts - 1] - pts[npts - 2]).normalize_or(out);
                    for q in 0..4 {
                        let o = (j1 * (q as f32 - 1.5) + j2 * (1.0 - 0.6 * q as f32)) * 0.7 + j3 * 0.3;
                        let fd = (td + o).normalize_or(td);
                        geo::spike(&mut m, &fb, tip - td * (0.4 * r0) + o * (0.5 * r0), tip + fd * (len * (0.16 + 0.2 * tw)), r0 * 0.08);
                    }
                }
            }
        }
    }

    // near the camera the crown is dense and soft: yarn tufts instanced over the shell (micro detail)
    let fuzz = (detail >= 1.0 && s.f("tufts", 1.0) > 0.0).then(|| {
        let mesh = yarn_tuft(&sb, &micro(&sb), s.seed ^ 0x7E57, sl, dc);
        let mut at = Vec::new();
        let mut fr = Rng::new(s.seed ^ 0x51A7);
        let tdens = s.f("tufts", 1.0).clamp(0.0, 3.0) * dens;
        for (bi, (c, r)) in balls.iter().enumerate() {
            let rs = r - depth + inflate;
            let n = (4.0 * PI * rs * rs / 0.0006 * tdens) as usize;
            for i in 0..n {
                let (j, tw, sc) = (fr.dir(), fr.r(0.0, TAU), fr.r(0.8, 1.15));
                let dir = (fib(i, n) + j * 0.06).normalize_or(Vec3::Y);
                let p0 = *c + dir * Vec3::new(rs, rs / sq, rs);
                if balls.iter().enumerate().any(|(k, (c2, r2))| k != bi && ((p0 - *c2) * Vec3::new(1.0, sq, 1.0)).length() < r2 - depth + inflate - 0.01) {
                    continue;
                }
                if dc > 0.0 && vn3(s.seed.wrapping_add(9), p0 * (4.5 / rc)) < 0.3 * dc {
                    continue;
                }
                let (p, nrm) = onto(&core, p0, 0.002);
                if (p - p0).length() > 0.05 {
                    continue;
                }
                at.push((p, Quat::from_rotation_arc(Vec3::Z, nrm) * Quat::from_rotation_z(tw), sc));
            }
        }
        crate::arch::craft::Fuzz { mesh, at, range: 1.4 }
    });

    // the twig, from a hot-glue foot on the ground up into the crown, and one branch
    let wb = Brush::set(class::WOOD, s.s("twig_set", ""), Some(s.col("twig_color", [0.36, 0.27, 0.19])), 0.0);
    let top = c0 + Vec3::Y * (0.05 * rc);
    let bend = Vec3::new(rng.s(), 0.0, rng.s()) * (0.04 * ht) + Vec3::X * (0.05 * dc * ht);
    let tpos = |u: f32| top * u + bend * (PI * u).sin();
    let ttan = |u: f32| (top + bend * (PI * (PI * u).cos())).normalize_or(Vec3::Y);
    let trad = |u: f32| tr * (1.15 - 0.35 * u) * (1.0 + 0.45 * (-(u * top.y) / 0.05).exp());
    let nseg = if detail >= 0.5 { 40 } else { 16 };
    let tp: Vec<Vec3> = (0..=nseg).map(|k| tpos(k as f32 / nseg as f32)).collect();
    geo::tube(&mut m, &wb, &tp, &trad, if detail >= 0.5 { 12 } else { 6 }, None, 1.0, (true, true));
    let gb = Brush::set(class::WAX, "wax_candle", None, 0.0);
    geo::blob(&mut m, &gb, Vec3::Y * 0.002, [Vec3::X * (tr * 2.6), Vec3::Y * (tr * 0.45), Vec3::Z * (tr * 2.3)], 0.22, s.seed ^ 0x61, detail >= 0.5);
    let ub = 0.62f32;
    let b0 = tpos(ub);
    let bc = balls[1].0;
    let bl = (bc - b0).length();
    let bp: Vec<Vec3> = (0..=12)
        .map(|k| {
            let u = k as f32 / 12.0;
            b0.lerp(bc, u) + Vec3::Y * (0.06 * bl * (PI * u).sin())
        })
        .collect();
    let brr = trad(ub) * 0.6;
    geo::tube(&mut m, &wb, &bp, &|u| brr * (1.0 - 0.45 * u), if detail >= 0.5 { 8 } else { 5 }, None, 1.0, (false, true));

    // the yarn wrap: one strand wound tight up the twig; with decay the top turns loosen and the
    // end has come unwound and hangs
    if detail >= 0.25 {
        let yb = Brush::set(class::YARN, s.s("yarn_set", ""), Some(s.col("yarn_color", [0.66, 0.52, 0.3])), 0.6 * dc);
        let (u0, u1) = (0.03f32, 0.6f32);
        let lt = (tpos(u1) - tpos(u0)).length();
        let turns = (lt / (2.15 * yr)).max(1.0);
        let per = if detail >= 1.0 { 14 } else if detail >= 0.5 { 8 } else { 5 };
        let n = (turns * per as f32) as usize;
        let mut hp: Vec<Vec3> = Vec::with_capacity(n + 20);
        for k in 0..=n {
            let f = k as f32 / n as f32;
            let u = u0 + (u1 - u0) * f;
            let t = ttan(u);
            let nn = (Vec3::X - t * t.x).normalize_or(Vec3::Z);
            let bb = t.cross(nn);
            let a = TAU * turns * f;
            let loose = 1.0 + 1.6 * dc * geo::sstep(0.8, 1.0, f) * (0.5 + 0.5 * (3.0 * a).sin());
            hp.push(tpos(u) + (nn * a.cos() + bb * a.sin()) * ((trad(u) + yr * 0.92) * loose));
        }
        if dc > 0.15 {
            let e0 = hp[hp.len() - 1];
            let hl = (0.08 + 0.25 * dc) * (ht / 2.2);
            let sw = rng.s();
            for k in 1..=16 {
                let u = k as f32 / 16.0;
                hp.push(e0 + Vec3::new(0.04 * sw * (2.5 * u).sin(), -hl * u, 0.03 * u * u));
            }
        }
        geo::tube(&mut m, &yb, &hp, &|_| yr, if detail >= 1.0 { 6 } else { 4 }, None, 1.0, (true, true));
    }

    let front = balls.iter().max_by(|a, b| (a.0.z + a.1).total_cmp(&(b.0.z + b.1))).copied().unwrap_or(balls[0]);
    let focus = vec![
        (front.0 + Vec3::Z * (front.1 + 0.3 * sl), Vec3::Z),
        (tpos(0.35) + Vec3::Z * (trad(0.35) + yr), Vec3::new(0.3, 0.1, 1.0).normalize()),
        (Vec3::new(0.0, 0.02, tr * 2.0), Vec3::new(0.0, 0.45, 1.0).normalize()),
    ];
    let nt = fuzz.as_ref().map_or(String::new(), |z| format!("; {} yarn tufts x {} tris instanced < {} m", z.at.len(), z.mesh.tris(), z.range));
    let note = format!("pompom_tree: {} balls, {nstr} strands, h {ht:.2} m, crown r {rc:.2} m, {} tris{nt}", balls.len(), m.tris());
    Built { mesh: m, focus, note, fuzz, ..Default::default() }
}

/// `cotton_cloud`: a cotton-wool cloud (A01) on a taut twisted thread from its anchor `hang` m
/// above, knotted where it goes into the top, on a spring so it sways. The mass is a lumpy union
/// (big lumps on top, a flatter bottom, cotton lumpiness on two scales); over it a shell of loose
/// curly fibres leaving the surface at grazing angles, and wisps teased out at the sides. Decay
/// greys it, tears bites out of it, makes the fibres straggly and hangs tufts below on fibres.
pub fn cotton_cloud(s: &Spec, detail: f32) -> Built {
    let dc = s.decay.clamp(0.0, 1.0);
    let mut rng = Rng::new(s.seed.wrapping_mul(0x9E37_79B9) ^ 0xC10D);
    let cw = s.f("w", 1.2).clamp(0.1, 10.0);
    let ch = s.f("h", 0.5).clamp(0.05, 5.0);
    let cd = s.f("d", 0.7).clamp(0.05, 6.0);
    let hang = s.f("hang", 1.2).clamp(0.05, 30.0);
    let thr = s.f("thread_r", 0.0035).clamp(0.0005, 0.03);
    let fz = s.f("fuzz", 1.0).clamp(0.0, 3.0);
    let nl = s.u("lumps", 10).clamp(3, 16) as usize;
    let alt = s.f("alt", 1.2).clamp(0.0, 200.0);
    let cb = Brush::set(class::COTTON, s.s("set", "felt_needle"), Some(s.col("color", [0.93, 0.92, 0.9])), 0.5 * dc);
    let fb = micro(&cb.shade(1.04));
    let mut lumps: Vec<(Vec3, Vec3)> = Vec::new();
    for k in 0..nl {
        let x = (k as f32 + 0.5) / nl as f32 - 0.5;
        let up = 1.0 - (2.0 * x).abs().powf(1.5);
        let r = Vec3::new(rng.r(0.15, 0.22) * cw, rng.r(0.5, 0.72) * ch * (0.55 + 0.45 * up), rng.r(0.32, 0.44) * cd) * (1.0 - 0.12 * dc);
        let c = Vec3::new(x * cw * 0.74 + rng.s() * 0.03 * cw, ch * (0.32 + 0.25 * up) + rng.s() * 0.05 * ch, rng.s() * 0.1 * cd);
        lumps.push((c, r));
    }
    // cauliflower: small lumps on the upper side of every big one
    let big = lumps.clone();
    for (c, r) in &big {
        for _ in 0..2 {
            let a = rng.r(0.0, TAU);
            let up = rng.r(0.35, 0.85);
            let h = (1.0 - up * up).sqrt();
            lumps.push((*c + Vec3::new(a.cos() * h, up, a.sin() * h) * *r * 0.78, Vec3::splat(r.min_element() * rng.r(0.35, 0.55))));
        }
    }
    let nbite = (3.0 * dc).round() as usize;
    let mut bites: Vec<(Vec3, f32)> = Vec::new();
    for _ in 0..nbite {
        let sgn = if rng.f() < 0.5 { -1.0 } else { 1.0 };
        let c = Vec3::new(rng.s() * 0.38 * cw, rng.r(0.15, 0.6) * ch, sgn * rng.r(0.25, 0.45) * cd);
        bites.push((c, rng.r(0.07, 0.12) * cw));
    }
    let mass = |p: Vec3| -> f32 {
        let mut d = f32::MAX;
        for (c, r) in &lumps {
            let e = ell(p, *c, *r);
            d = if d == f32::MAX { e } else { smin(d, e, 0.1 * ch) };
        }
        d = smax(d, 0.06 * ch - p.y, 0.06 * ch);
        for (c, r) in &bites {
            d = smax(d, r - (p - *c).length(), 0.03 * ch);
        }
        d - 0.04 * ch * (fbm3(s.seed.wrapping_add(21), p * (6.0 / ch)) - 0.5) - 0.007 * ch * (fbm3(s.seed.wrapping_add(22), p * (17.0 / ch)) - 0.5)
    };
    let mut cm = CMesh::default();
    let (lo, hi) = (Vec3::new(-0.72 * cw, -0.02 * ch, -0.68 * cd), Vec3::new(0.72 * cw, 1.5 * ch, 0.68 * cd));
    let cell = 0.013 * (ch / 0.5).clamp(0.3, 4.0) / detail.max(0.1);
    geo::nets(&mut cm, &cb, lo, hi, cell, &mass, &|p: Vec3| 0.9 + 0.1 * (p.y / ch).clamp(0.0, 1.0));

    // the fibre shell: roots pulled onto the surface from the lumps (the same at every level),
    // curly fibres at grazing angles
    let stride = (1.0 / detail).round().max(1.0) as usize;
    let e = 0.004;
    let nf = if detail >= 0.25 { (8500.0 * fz * (cw * cd / 0.84).clamp(0.2, 6.0)) as usize } else { 0 };
    let wsum: f32 = lumps.iter().map(|(_, r)| r.x * r.y + r.y * r.z + r.x * r.z).sum();
    let mut fr = Rng::new(s.seed ^ 0xF1BE);
    for i in 0..nf {
        let pick = fr.f() * wsum;
        let (d0, a, b, c) = (fr.dir(), fr.dir(), fr.r(0.15, 0.7), fr.r(0.01, 0.04));
        let (rr, tw) = (fr.r(0.00016, 0.00028), fr.s());
        if i % stride != 0 {
            continue;
        }
        let mut acc = 0.0;
        let mut li = 0;
        for (k, (_, r)) in lumps.iter().enumerate() {
            acc += r.x * r.y + r.y * r.z + r.x * r.z;
            if acc >= pick {
                li = k;
                break;
            }
        }
        let (lc, lr) = lumps[li];
        let (root, n) = onto(&mass, lc + d0 * lr, e);
        if (root - lc).length() > 3.0 * lr.max_element() || mass(root).abs() > 0.01 {
            continue;
        }
        let t = (a - n * n.dot(a)).normalize_or(n.any_orthonormal_vector());
        let dir = n * b.sin() + t * b.cos();
        let len = c * (1.0 + 0.6 * dc);
        // curly, and about a quarter loop back into the mass
        let side = n.cross(t);
        let looped = i % 4 == 0;
        let pts: Vec<Vec3> = (0..5)
            .map(|q| {
                let u = q as f32 / 4.0;
                let ph = 2.2 * PI * u + 3.0 * tw;
                let lift = if looped { (PI * u).sin() * 0.4 * len } else { n.dot(dir) * len * u + 0.12 * len * u * u };
                let run = t * (len * u * if looped { 0.8 } else { (dir - n * n.dot(dir)).length() });
                root - n * (0.002 * (1.0 - u)) + run + n * lift + (side * ph.sin() + t * (0.4 * ph.cos())) * (0.2 * len * u.max(0.25))
            })
            .collect();
        geo::tube(&mut cm, &fb, &pts, &|u| rr * (1.0 - 0.6 * u), 3, None, 1.0, (false, false));
    }
    if detail >= 0.5 {
        // wisps teased out at the sides
        let nwis = (26.0 * fz * (1.0 + 0.6 * dc)) as usize;
        for k in 0..nwis {
            let mut wr = Rng::new(s.seed ^ (k as u32 + 3).wrapping_mul(0x27D4_EB2F));
            let side = if wr.f() < 0.5 { -1.0 } else { 1.0 };
            let p0 = Vec3::new(side * wr.r(0.3, 0.5) * cw, wr.r(0.1, 0.7) * ch, wr.s() * 0.4 * cd);
            let (root, n) = onto(&mass, p0, e);
            let wd = (n + Vec3::X * (0.6 * side) + Vec3::NEG_Y * wr.r(0.0, 0.5)).normalize_or(n);
            let wl = wr.r(0.04, 0.1) * (1.0 + 0.5 * dc);
            for _ in 0..(10.0 * fz) as usize {
                let jr = wr.dir();
                let rt = root + (jr - n * n.dot(jr)) * 0.012;
                let fd = (wd + wr.dir() * 0.18).normalize_or(wd);
                let l = wl * wr.r(0.6, 1.0);
                let (sd, ph) = ((fd.cross(jr)).normalize_or(jr), wr.r(0.0, TAU));
                let pts: Vec<Vec3> = (0..5)
                    .map(|q| {
                        let u = q as f32 / 4.0;
                        rt - n * (0.003 * (1.0 - u)) + fd * (l * u) + Vec3::NEG_Y * (0.15 * l * u * u) + (sd * (2.0 * PI * u + ph).sin() + jr * (0.5 * (2.0 * PI * u + ph).cos())) * (0.08 * l * u)
                    })
                    .collect();
                geo::tube(&mut cm, &fb, &pts, &|u| 0.0002 * (1.0 - 0.6 * u), 3, None, 1.0, (false, false));
            }
        }
        // sagging tufts below (decay): a clump hanging on a few drawn-out fibres
        for k in 0..(4.0 * dc).round() as usize {
            let mut wr = Rng::new(s.seed ^ (k as u32 + 11).wrapping_mul(0x1656_67B1));
            let (root, _) = onto(&mass, Vec3::new(wr.s() * 0.35 * cw, 0.0, wr.s() * 0.3 * cd), e);
            let drop = wr.r(0.06, 0.16) * ch / 0.5;
            let cl = root + Vec3::new(wr.s() * 0.02, -drop, wr.s() * 0.02);
            let cr = wr.r(0.025, 0.045) * (ch / 0.5);
            geo::blob(&mut cm, &cb, cl, [Vec3::X * cr, Vec3::Y * (cr * 0.8), Vec3::Z * cr], 0.35, s.seed ^ (k as u32 * 31 + 5), true);
            for _ in 0..14 {
                let a = root + wr.dir() * 0.01;
                let b = cl + wr.dir() * (cr * 0.6);
                let mid = (a + b) * 0.5 + wr.dir() * 0.008;
                geo::tube(&mut cm, &fb, &[a, mid, b], &|_| 0.00028, 3, None, 1.0, (false, false));
            }
        }
    }

    // the thread: taut from the anchor down into the top, an overhand knot where it goes in
    let mut ky = 1.5 * ch;
    while ky > 0.0 && mass(Vec3::new(0.0, ky, 0.0)) > 0.0 {
        ky -= 0.004;
    }
    let kp = Vec3::new(0.0, ky, 0.0);
    let anchor = kp + Vec3::Y * hang;
    let tb = Brush::set(class::THREAD, s.s("thread_set", "thread_wound"), Some(s.col("thread_color", [0.86, 0.84, 0.8])), 0.4 * dc);
    let nth = ((hang / 0.03) as usize).clamp(4, 1000);
    let tp: Vec<Vec3> = (0..=nth).map(|k| kp - Vec3::Y * 0.03 + Vec3::Y * ((hang + 0.03) * k as f32 / nth as f32)).collect();
    thread(&mut cm, &tb, &tp, thr, 2, detail, &|_| 0.0, (true, true), 1.0);
    if detail >= 0.25 {
        let kr = thr * 3.4;
        let knot: Vec<Vec3> = (0..=96)
            .map(|i| {
                let t = TAU * i as f32 / 96.0;
                let q = Vec3::new(t.sin() + 2.0 * (2.0 * t).sin(), -(3.0 * t).sin() * 0.7, t.cos() - 2.0 * (2.0 * t).cos());
                kp + Vec3::Y * (kr * 0.9) + q * (kr / 3.0)
            })
            .collect();
        geo::tube(&mut cm, &tb, &knot, &|_| thr, if detail >= 0.5 { 6 } else { 4 }, None, 1.0, (false, false));
    }
    let mut fzp = 0.7 * cd;
    while fzp > 0.0 && mass(Vec3::new(0.05 * cw, 0.55 * ch, fzp)) > 0.0 {
        fzp -= 0.004;
    }
    let focus = vec![(Vec3::new(0.05 * cw, 0.55 * ch, fzp), Vec3::Z), (kp + Vec3::Y * 0.02, Vec3::new(0.0, 0.3, 1.0).normalize()), (Vec3::new(0.0, 0.5 * ch, 0.0), Vec3::Z)];
    // it floats `alt` above the piece origin (its anchor `hang` above its top)
    for p in &mut cm.pos {
        p.y += alt;
    }
    let (kp, anchor) = (kp + Vec3::Y * alt, anchor + Vec3::Y * alt);
    let focus: Vec<(Vec3, Vec3)> = focus.into_iter().map(|(p, n)| (p + Vec3::Y * alt, n)).collect();
    let note = format!("cotton_cloud: {:.2} x {:.2} x {:.2} m at {alt:.2} m, {} lumps, {nbite} bites, hung {hang:.2} m, {} tris", cw, ch, cd, lumps.len(), cm.tris());
    if s.b("spring", true) {
        Built { chains: vec![Chain { nodes: vec![anchor, kp], segs: vec![cm], stiff: 9.8 / hang, damp: 0.3, wind: 0.25 }], focus, note, ..Default::default() }
    } else {
        Built { mesh: cm, focus, note, ..Default::default() }
    }
}

/// `running_stitch`: a dashed running stitch along a polyline (`points` [[x, y, z], ...] on the
/// surface, `up` its normal; C3 feeds felt seam contours): twisted plied thread laid along the line,
/// coming up out of the cloth and diving back in at both ends, hand-irregular (length, gap, wander,
/// tension). Without `points` it runs a gentle S over its own felt band (`base`, the proof). Decay
/// breaks threads (the loose ends lift and curl) and pulls some out entirely.
pub fn running_stitch(s: &Spec, detail: f32) -> Built {
    let dc = s.decay.clamp(0.0, 1.0);
    let mut rng = Rng::new(s.seed.wrapping_mul(0x85EB_CA6B) ^ 0x5717);
    let given: Vec<Vec3> = s
        .params
        .get("points")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let p = p.as_array()?;
                    Some(Vec3::new(p.first()?.as_f64()? as f32, p.get(1)?.as_f64()? as f32, p.get(2)?.as_f64()? as f32))
                })
                .collect()
        })
        .unwrap_or_default();
    let own = given.len() < 2;
    let line: Vec<Vec3> = if own {
        (0..=32)
            .map(|k| {
                let u = k as f32 / 32.0;
                Vec3::new((u - 0.5) * 1.2, 0.0, 0.1 * (TAU * u).sin())
            })
            .collect()
    } else {
        given
    };
    let up = vec3_param(s, "up").unwrap_or(Vec3::Y).normalize_or(Vec3::Y);
    let base = s.b("base", own);
    let t = if base { s.f("t", 0.02).clamp(0.002, 0.2) } else { 0.0 };
    let bw = s.f("band_w", 0.13).clamp(0.02, 2.0);
    let r = s.f("thread_r", 0.0045).clamp(0.0005, 0.03);
    let sl = s.f("stitch", 0.036).clamp(0.005, 0.5);
    let gap = s.f("gap", 0.024).clamp(0.003, 0.5);
    let plies = s.u("plies", 2).clamp(1, 4) as usize;
    let al = geo::arclen(&line);
    let total = al.last().copied().unwrap_or(0.0);
    let at = |u: f32| -> (Vec3, Vec3) {
        let u = u.clamp(0.0, total);
        let k = al.partition_point(|&x| x < u).clamp(1, line.len() - 1);
        let f = ((u - al[k - 1]) / (al[k] - al[k - 1]).max(1e-9)).clamp(0.0, 1.0);
        (line[k - 1].lerp(line[k], f), (line[k] - line[k - 1]).normalize_or(Vec3::X))
    };
    let o = line[0];
    let flat = |p: Vec3| p - up * (p - o).dot(up);
    let lump = |p: Vec3| 0.12 * t * (fbm3(s.seed.wrapping_add(5), flat(p) * 40.0) - 0.5);
    let surf = |q: Vec2| -> Vec3 {
        let (p, d) = at(q.x);
        let side = up.cross(d).normalize_or(Vec3::Z);
        let x = p + side * q.y;
        x + up * (t + if base { lump(x) } else { 0.0 })
    };
    let nrm = |_q: Vec2| up;
    let tb = Brush::set(class::THREAD, s.s("set", ""), Some(s.col("color", [0.92, 0.74, 0.3])), 0.45 * dc);
    let mut m = CMesh::default();
    let mut u = rng.r(0.0, gap);
    let mut k = 0u32;
    let mut nst = [0usize; 3];
    while u + sl * 0.6 < total {
        let l = sl * (1.0 + 0.18 * rng.s());
        let (j0, j1) = (rng.s() * 0.003, rng.s() * 0.003);
        let (tension, twist) = (1.0 + 0.3 * rng.s(), 1.0 + 0.2 * rng.s());
        let (rs, cut) = (rng.f(), rng.r(0.3, 0.7));
        let state: u8 = if rs < 0.2 * dc {
            2
        } else if rs < 0.55 * dc {
            1
        } else {
            0
        };
        let b = (u + l).min(total);
        let st = Stitch { a: Vec2::new(u, j0), b: Vec2::new(b, j1), state, cut, tension, twist };
        if state != 2 {
            stitch(&mut m, &tb, &st, &surf, &nrm, r, plies, detail, s.seed.wrapping_add(k * 31));
        }
        nst[state as usize] += 1;
        u = b + gap * (1.0 + 0.25 * rng.s());
        k += 1;
    }
    if base {
        // the proof's felt band: rolled edges, lumpy top; the line runs down its middle
        let fb = Brush::set(class::FELT, s.s("felt_set", "felt_wool"), s.dye("felt_color"), 0.0);
        let er = 0.35 * t;
        let hw = 0.5 * bw;
        let band = |p: Vec3| -> f32 {
            let mut dl = f32::MAX;
            for w in line.windows(2) {
                let (a, b) = (w[0], w[1]);
                let ab = b - a;
                let h = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                let q = p - (a + ab * h);
                dl = dl.min((q - up * q.dot(up)).length());
            }
            let y = (p - o).dot(up);
            let qx = dl - hw + er;
            let qy = (y - 0.5 * t).abs() - 0.5 * t + er;
            Vec2::new(qx.max(0.0), qy.max(0.0)).length() + qx.max(qy).min(0.0) - er - lump(p)
        };
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &line {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
        let pad = Vec3::splat(hw + 0.01);
        geo::nets(&mut m, &fb, lo - pad - up * 0.01, hi + pad + up * (t + 0.01), 0.005 / detail.max(0.1), &band, &|_| 1.0);
    }
    let focus = vec![(surf(Vec2::new(0.5 * total, 0.0)), (up + Vec3::Z * 0.8).normalize()), (surf(Vec2::new(0.2 * total, 0.0)), (up * 0.7 + Vec3::Z).normalize())];
    let note = format!("running_stitch: {} stitches ({} broken, {} pulled out) over {:.2} m{}, {} tris", nst[0] + nst[1] + nst[2], nst[1], nst[2], total, if base { " on its felt band" } else { "" }, m.tris());
    Built { mesh: m, focus, note, ..Default::default() }
}

/// `sprig`: a yarn sprig (A01's bud stems): a twisted two-ply yarn stem pushed into the ground (a
/// glue dot at its foot, y = 0), side stems off it, each ending in a wound yarn bud (a core wrapped
/// in two crossing layers of the bud yarn), two felt leaves. Decay droops the stems, fades the yarn
/// and unwinds the buds (a loose end hangs off each).
pub fn sprig(s: &Spec, detail: f32) -> Built {
    let dc = s.decay.clamp(0.0, 1.0);
    let mut rng = Rng::new(s.seed.wrapping_mul(0x27D4_EB2F) ^ 0x5B16);
    let ht = s.f("h", 0.32).clamp(0.03, 3.0);
    let nbud = s.u("buds", 3).clamp(1, 7) as usize;
    let sr = s.f("stem_r", 0.0042).clamp(0.0005, 0.05);
    let bud = s.f("bud_r", 0.017).clamp(0.002, 0.2);
    let yb = Brush::set(class::YARN, s.s("stem_set", ""), Some(s.col("stem_color", [0.52, 0.44, 0.18])), 0.5 * dc);
    let bb = Brush::set(class::YARN, s.s("set", ""), Some(s.col("color", [0.78, 0.2, 0.1])), 0.6 * dc);
    let lb = Brush::set(class::FELT, s.s("leaf_set", "felt_wool"), s.dye("leaf_color"), 0.6 * dc);
    let mut m = CMesh::default();
    let droop = 0.7 * dc;
    let lean = Vec2::new(rng.s(), rng.s()) * 0.12;
    let stem = |u: f32| -> Vec3 { Vec3::new(lean.x * u * u * ht + droop * 0.35 * ht * u.powi(3), ht * u * (1.0 - 0.3 * droop * u * u), lean.y * u * u * ht) };
    let ns = if detail >= 0.5 { 24 } else { 10 };
    let mut sp: Vec<Vec3> = vec![Vec3::new(0.0, -0.02, 0.0)];
    sp.extend((0..=ns).map(|k| stem(k as f32 / ns as f32)));
    thread(&mut m, &yb, &sp, sr, 2, detail, &|_| 0.0, (false, true), 1.0);
    let mut tips: Vec<(Vec3, Vec3)> = vec![(stem(1.0), (stem(1.0) - stem(0.95)).normalize_or(Vec3::Y))];
    for k in 1..nbud {
        let u0 = rng.r(0.35, 0.75);
        let a = rng.r(0.0, TAU) + k as f32 * 2.4;
        let len = rng.r(0.35, 0.6) * ht;
        let b0 = stem(u0);
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let nh = ns / 2;
        let bp: Vec<Vec3> = (0..=nh)
            .map(|i| {
                let u = i as f32 / nh as f32;
                b0 + out * (len * (0.55 * u + 0.2 * droop * u * u)) + Vec3::Y * (len * (0.8 * u - (0.25 + 0.9 * droop) * u * u))
            })
            .collect();
        thread(&mut m, &yb, &bp, sr * 0.8, 2, detail, &|_| 0.0, (false, true), 1.0);
        let e = bp[bp.len() - 1];
        tips.push((e, (e - bp[bp.len() - 2]).normalize_or(Vec3::Y)));
    }
    for (k, (tp, td)) in tips.iter().enumerate() {
        let br = bud * rng.r(0.8, 1.15);
        wound_ball(&mut m, &bb, *tp + *td * (br * 0.8), br, br * 0.17, s.seed ^ (k as u32 + 1).wrapping_mul(0x5851_F42D), detail, dc);
    }
    for k in 0..2u32 {
        let u0 = 0.25 + 0.2 * k as f32 + rng.r(0.0, 0.05);
        let a = rng.r(0.0, TAU);
        let out = Vec3::new(a.cos(), 0.35 - 0.6 * droop, a.sin()).normalize();
        let ll = rng.r(0.035, 0.05) * (ht / 0.32).clamp(0.3, 3.0);
        let c = stem(u0) + out * (0.5 * ll);
        let side = out.cross(Vec3::Y).normalize_or(Vec3::X);
        let nrm = side.cross(out).normalize_or(Vec3::Y);
        geo::blob(&mut m, &lb, c, [out * (0.5 * ll), side * (0.2 * ll), nrm * (0.04 * ll)], 0.08, s.seed ^ (k + 7), detail >= 0.5);
    }
    let gb = Brush::set(class::WAX, "wax_candle", None, 0.0);
    geo::blob(&mut m, &gb, Vec3::Y * 0.0015, [Vec3::X * (sr * 3.0), Vec3::Y * (sr * 0.8), Vec3::Z * (sr * 2.8)], 0.2, s.seed ^ 0x9D, false);
    let focus = vec![(tips[0].0 + Vec3::Z * (bud * 1.3), Vec3::Z), (stem(0.45) + Vec3::Z * sr, Vec3::new(0.4, 0.2, 1.0).normalize()), (Vec3::new(0.0, 0.01, 0.01), Vec3::new(0.0, 0.5, 1.0).normalize())];
    let note = format!("sprig: h {ht:.2} m, {} buds, {} tris", tips.len(), m.tris());
    Built { mesh: m, focus, note, ..Default::default() }
}

/// A wound yarn ball (a bud): a core and two crossing layers of yarn wound pole to pole; decay
/// lifts the last turns and hangs a loose end.
#[allow(clippy::too_many_arguments)]
fn wound_ball(m: &mut CMesh, b: &Brush, c: Vec3, r: f32, yr: f32, seed: u32, detail: f32, dc: f32) {
    let core = Brush { tint: b.tint * 0.8, ..*b };
    geo::blob(m, &core, c, [Vec3::X * (r * 0.82), Vec3::Y * (r * 0.82), Vec3::Z * (r * 0.82)], 0.08, seed, detail >= 0.5);
    if detail < 0.25 {
        return;
    }
    let mut rng = Rng::new(seed ^ 0x77);
    let per = if detail >= 1.0 { 18 } else if detail >= 0.5 { 10 } else { 6 };
    for layer in 0..2 {
        let ax = rng.dir();
        let u = ax.any_orthonormal_vector();
        let w = ax.cross(u);
        let rad = r * 0.82 + yr * (1.0 + 1.7 * layer as f32);
        let turns = ((PI * rad) / (2.1 * yr)).max(2.0);
        let n = (turns * per as f32) as usize;
        let mut pts: Vec<Vec3> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32;
                let phi = 0.12 + (PI - 0.24) * t;
                let psi = TAU * turns * t;
                let lift = 1.0 + 0.5 * dc * geo::sstep(0.85, 1.0, t);
                c + (ax * phi.cos() + (u * psi.cos() + w * psi.sin()) * phi.sin()) * (rad * lift)
            })
            .collect();
        if layer == 1 && dc > 0.15 {
            let e = pts[n];
            let hl = r * (1.5 + 3.0 * dc);
            pts.extend((1..=10).map(|k| {
                let q = k as f32 / 10.0;
                e + Vec3::new(0.3 * r * q, -hl * q, 0.2 * r * q * q)
            }));
        }
        geo::tube(m, b, &pts, &|_| yr, if detail >= 1.0 { 5 } else { 4 }, None, 1.0, (true, true));
    }
}

/// One instanced pom-pom tuft (local z out of the crown's shell): nine cut yarn ends rooted in a
/// 1.6 cm patch, each thin (3-4 mm), a two-ply oval twisting along it (6 sides), curling and
/// tapering, its cut end splayed into fibres; matted down with decay.
fn yarn_tuft(b: &Brush, fb: &Brush, seed: u32, sl: f32, dc: f32) -> CMesh {
    let mut m = CMesh::default();
    let mut r = Rng::new(seed);
    for _ in 0..9 {
        let c = Vec2::new(r.s(), r.s()) * 0.016;
        let root = Vec3::new(c.x, c.y, -0.006);
        let a = r.r(0.0, TAU);
        let lean = (r.r(0.05, 0.6) + 0.7 * dc).min(1.35);
        let dir = Vec3::new(a.cos() * lean.sin(), a.sin() * lean.sin(), lean.cos());
        let len = sl * r.r(0.6, 0.95) * (1.0 - 0.3 * dc);
        let rad = r.r(0.0015, 0.0021);
        let side = Quat::from_axis_angle(dir, r.r(0.0, TAU)) * dir.any_orthonormal_vector();
        let up2 = dir.cross(side);
        let (ph, cw) = (r.r(0.0, TAU), r.r(0.08, 0.2));
        let np = 5usize;
        let pts: Vec<Vec3> = (0..np)
            .map(|k| {
                let u = k as f32 / (np - 1) as f32;
                root + dir * (len * u) + (side * (u * u) + up2 * (cw * (2.6 * u * PI + ph).sin() * u)) * (0.28 * len)
            })
            .collect();
        let tw = r.r(3.5, 6.5);
        let refs: Vec<Vec3> = (0..np)
            .map(|k| {
                let t = (pts[(k + 1).min(np - 1)] - pts[k.saturating_sub(1)]).normalize_or(dir);
                let s0 = (side - t * t.dot(side)).normalize_or(t.any_orthonormal_vector());
                Quat::from_axis_angle(t, tw * k as f32 / (np - 1) as f32) * s0
            })
            .collect();
        geo::tube(&mut m, b, &pts, &|u| rad * (1.0 - 0.5 * u), 6, Some(&refs), 0.6, (false, true));
        let tip = pts[np - 1];
        let td = (pts[np - 1] - pts[np - 2]).normalize_or(dir);
        for q in 0..4 {
            let o = (side * ((q as f32 - 1.5) * 0.5) + up2 * (0.6 * r.s()) + r.dir() * 0.25).normalize_or(side);
            let fd = (td + o * 0.55).normalize_or(td);
            geo::spike(&mut m, fb, tip - td * (0.6 * rad) + o * (0.6 * rad), tip + fd * (len * r.r(0.06, 0.14)), rad * 0.18);
        }
    }
    m
}

/// Capsule distance (to the segment a-b) and where along it (0..1).
fn seg_d(p: Vec3, a: Vec3, b: Vec3) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    ((p - (a + ab * t)).length(), t)
}

/// A twine loop round an axis (centre `c`, axis `ax`, radius `r`), closed.
fn ring(c: Vec3, ax: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    let (u, v) = ax.normalize_or(Vec3::Y).any_orthonormal_pair();
    (0..=n).map(|i| {
        let a = TAU * i as f32 / n as f32;
        c + (u * a.cos() + v * a.sin()) * r
    }).collect()
}

/// `doll_knight`: a stuffed burlap doll knight (0.9 m, the scale cue), posed standing: a sack head
/// gathered and tied with twine at the neck, stuffed limbs tied at the wrists and ankles, mitten
/// hands, whipstitched side seams, a stitched face (cross-stitch eyes and a stitched mouth that
/// pinch the cloth), a cloth tabard over the shoulders with a felt cross stitched on and a twine
/// belt knotted at the front. Decay fades and greys it, splits the arm seam with stuffing coming
/// out, frays and tears the tabard's hem and breaks a stitch (its loose end curls off).
pub fn doll_knight(s: &Spec, detail: f32) -> Built {
    let dc = s.decay.clamp(0.0, 1.0);
    let k = s.f("h", 0.9).clamp(0.2, 4.0) / 0.9;
    let mut rng = Rng::new(s.seed.wrapping_mul(0x7FEB_352D) ^ 0xD011);
    let bur = Brush::set(class::FABRIC, s.s("set", "burlap"), s.dye("color"), 0.6 * dc);
    let tab = Brush::set(class::FELT, s.s("tabard_set", ""), Some(s.col("tabard_color", [0.5, 0.09, 0.07])), 0.65 * dc);
    let emb = Brush::set(class::FELT, s.s("emblem_set", ""), Some(s.col("emblem_color", [0.86, 0.74, 0.4])), 0.6 * dc);
    let thr = Brush::set(class::THREAD, s.s("thread_set", "thread_wound"), Some(s.col("thread_color", [0.1, 0.08, 0.07])), 0.3 * dc);
    let sew = Brush::set(class::THREAD, "thread_wound", Some([0.36, 0.27, 0.17]), 0.4 * dc);
    let twn = Brush::set(class::YARN, s.s("twine_set", ""), Some(s.col("twine_color", [0.72, 0.6, 0.4])), 0.5 * dc);
    let stf = Brush::set(class::STUFFING, "felt_needle", Some([0.9, 0.88, 0.83]), 0.0);
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z) * k;
    let jit = |r: &mut Rng| r.s() * 0.006 * k;
    let head_c = v(0.0, 0.785, 0.0) + Vec3::new(jit(&mut rng), 0.0, 0.0);
    let head_r = v(0.098, 0.092, 0.088);
    let (torso_c, torso_r) = (v(0.0, 0.535, 0.0), v(0.125, 0.16, 0.082));
    let (hips_c, hips_r) = (v(0.0, 0.405, 0.0), v(0.115, 0.075, 0.08));
    let y_tie = 0.70 * k;
    let arm = |sx: f32| (v(0.118 * sx, 0.625, 0.0), v(0.185 * sx, 0.43, 0.0));
    let leg = |sx: f32| (v(0.052 * sx, 0.40, 0.0), v(0.06 * sx, 0.06, 0.005));
    // the face: stitch ends (each pulls the cloth in a little) laid first, the body reads them
    let on_front = |x: f32, y: f32| Vec3::new(head_c.x + x * k, y * k, head_c.z + head_r.z * 1.25);
    let mut face: Vec<(Vec3, Vec3)> = Vec::new();
    for sx in [-1.0f32, 1.0] {
        let (ex, ey) = (0.034 * sx, 0.797);
        let h = 0.0088;
        face.push((on_front(ex - h, ey + h), on_front(ex + h, ey - h)));
        face.push((on_front(ex - h, ey - h), on_front(ex + h, ey + h)));
    }
    let my = |x: f32| 0.751 + 0.005 * (x / 0.03).powi(2);
    face.push((on_front(-0.031, my(-0.031)), on_front(0.031, my(0.031))));
    for i in 0..6 {
        let x = -0.025 + 0.01 * i as f32;
        face.push((on_front(x, my(x) + 0.0068), on_front(x + 0.001, my(x) - 0.0068)));
    }
    // a split in the arm seam (decay): stuffing comes out of it
    let split = (dc > 0.3).then(|| {
        let (a, b) = arm(1.0);
        (a.lerp(b, 0.4) + Vec3::X * (0.03 * k), (b - a).normalize())
    });
    let body = |p: Vec3| -> f32 {
        let mut d = ell(p, head_c, head_r);
        let (dn, _) = seg_d(p, v(0.0, 0.66, 0.0), v(0.0, 0.745, 0.0));
        let tie = 0.012 * k * (-((p.y - y_tie) / (0.008 * k)).powi(2)).exp();
        d = smin(d, dn - (0.04 * k - tie), 0.02 * k);
        d = smin(d, ell(p, torso_c, torso_r), 0.03 * k);
        d = smin(d, ell(p, hips_c, hips_r), 0.03 * k);
        for sx in [-1.0f32, 1.0] {
            let (a, b) = leg(sx);
            let (dl, t) = seg_d(p, a, b);
            let ank = 0.011 * k * (-((p.y - 0.078 * k) / (0.007 * k)).powi(2)).exp();
            d = smin(d, dl - (0.044 * k * (1.0 + 0.06 * (PI * t).sin()) - ank), 0.015 * k);
            d = smin(d, ell(p, v(0.062 * sx, 0.032, 0.028), v(0.042, 0.032, 0.062)), 0.012 * k);
            let (a, b) = arm(sx);
            let (da, t) = seg_d(p, a, b);
            let wrist = 0.009 * k * (-((t - 0.93) / 0.03).powi(2)).exp();
            d = smin(d, da - (0.031 * k * (1.0 + 0.08 * (PI * t).sin()) - wrist), 0.02 * k);
            d = smin(d, ell(p, b + v(0.006 * sx, -0.036, 0.004), v(0.03, 0.037, 0.026)), 0.01 * k);
        }
        // stuffed lumpiness, the side seam ridge (front and back pieces sewn), gathers at the tie
        d -= 0.005 * k * (fbm3(s.seed.wrapping_add(41), p * (9.0 / k)) - 0.5);
        d -= 0.0016 * k * (-(p.z / (0.0035 * k)).powi(2)).exp();
        let g = (-((p.y - y_tie) / (0.022 * k)).powi(2)).exp() * geo::sstep(0.003 * k, 0.009 * k, (p.y - y_tie).abs());
        d -= 0.0032 * k * g * (16.0 * p.z.atan2(p.x) + 2.0 * fbm3(s.seed.wrapping_add(43), p * (30.0 / k))).sin();
        if (p - head_c).length() < 0.14 * k {
            for (a, b) in &face {
                for e in [*a, *b] {
                    d += 0.0013 * k * (-((p - e).length_squared()) / (0.0028 * k).powi(2)).exp();
                }
            }
        }
        if let Some((o, ax)) = split {
            let q = p - o;
            let along = q.dot(ax);
            let w = 0.011 * k * (1.0 - (along / (0.035 * k)).powi(2)).max(0.0).sqrt();
            let slit = (q - ax * along).length() - w;
            d = smax(d, -slit, 0.003 * k);
        }
        d
    };
    let mut m = CMesh::default();
    let cell = 0.0034 * k / detail.max(0.2);
    let (lo, hi) = (v(-0.26, -0.01, -0.13), v(0.26, 0.9, 0.16));
    geo::nets(&mut m, &bur, lo, hi, cell, &body, &|p: Vec3| 0.9 + 0.14 * fbm3(s.seed.wrapping_add(47), p * (14.0 / k)));
    let e = 0.0015 * k;
    let surf = |p: Vec3| onto(&body, p, e);

    // the tabard: front and back panels over the shoulders (a neck hole), hanging straight and
    // flaring below the belt, a frayed and (decay) torn hem; the felt cross on the front
    let y_belt = 0.455 * k;
    let core = |p: Vec3| smin(ell(p, torso_c, torso_r), ell(p, hips_c, hips_r), 0.03 * k);
    let base = |p: Vec3| if p.y >= y_belt { core(p) } else { core(Vec3::new(p.x, y_belt, p.z)) - 0.16 * (y_belt - p.y) };
    let tcell = 0.0026 * k / detail.max(0.2);
    let th = (0.0024 * k).max(0.6 * tcell);
    let gap = 0.004 * k + th;
    let hw = |y: f32| 0.072 * k + 0.12 * (y_belt - y).max(0.0);
    let hem = |x: f32, z: f32| {
        let tear = 0.06 * k * dc * (2.0 * vn3(s.seed.wrapping_add(51), Vec3::new(x * 28.0 / k, 0.0, z * 9.0 / k)) - 1.0).max(0.0);
        0.255 * k + 0.004 * k * (x * 60.0 / k + z.signum()).sin() + tear
    };
    let tabard = |p: Vec3| -> f32 {
        let mut d = (base(p) - gap).abs() - th;
        d = smax(d, p.x.abs() - hw(p.y), 0.003 * k);
        d = smax(d, hem(p.x, p.z) - p.y, 0.002 * k);
        if p.y > 0.6 * k {
            d = smax(d, 0.05 * k - Vec2::new(p.x, p.z).length(), 0.003 * k);
        }
        d
    };
    geo::nets(&mut m, &tab, v(-0.12, 0.22, -0.14), v(0.12, 0.73, 0.15), tcell, &tabard, &|p: Vec3| 0.92 + 0.1 * fbm3(s.seed.wrapping_add(53), p * (20.0 / k)));
    let out_t = gap + th;
    let cross = |p: Vec3| {
        let (x, y) = (p.x / k, p.y / k - 0.565);
        let b1 = (x.abs() - 0.011).max(y.abs() - 0.04);
        let b2 = (x.abs() - 0.032).max((y - 0.012).abs() - 0.011);
        b1.min(b2) * k
    };
    let ecell = (0.0016 * k / detail.max(0.25)).max(0.0012 * k);
    let eth = (0.0015 * k).max(0.6 * ecell);
    let emblem = |p: Vec3| smax(smax(cross(p), (base(p) - out_t - eth).abs() - eth, 0.001 * k), -p.z, 0.001 * k);
    geo::nets(&mut m, &emb, v(-0.045, 0.5, 0.0), v(0.045, 0.63, 0.15), ecell, &emblem, &|_| 1.0);

    let tw = |m: &mut CMesh, b: &Brush, path: &[Vec3], r: f32| thread(m, b, path, r, 3, detail, &|_| 0.0, (true, true), 1.0);
    // a stitch from a to c over the cloth (its middle laid on the surface `proj`, lifted), going in at both ends
    let stitch_over = |m: &mut CMesh, b: &Brush, a: (Vec3, Vec3), c: (Vec3, Vec3), r: f32, lift: f32, proj: &dyn Fn(Vec3) -> (Vec3, Vec3)| {
        let mut path = vec![a.0 - a.1 * (2.0 * r), a.0 + a.1 * (0.6 * r)];
        let nm = ((c.0 - a.0).length() / (0.004 * k)).ceil().clamp(1.0, 24.0) as usize;
        for q in 1..nm {
            let u = q as f32 / nm as f32;
            let (sp, sn) = proj(a.0.lerp(c.0, u));
            path.push(sp + sn * (r + lift * (PI * u).sin()));
        }
        if nm == 1 {
            path.push((a.0 + c.0) * 0.5 + (a.1 + c.1).normalize_or(Vec3::Z) * (r + lift));
        }
        path.extend([c.0 + c.1 * (0.6 * r), c.0 - c.1 * (2.0 * r)]);
        thread(m, b, &geo::resample(&path, path.len() * 2), r, 2, detail, &|_| 0.0, (false, false), 1.0);
    };
    let mut nst = 0usize;
    // the face: cross-stitch eyes and the mouth in thick dark thread, at every level (they are
    // the face), one eye stitch broken with decay
    for (i, (a, b)) in face.iter().enumerate() {
        let (pa, pb) = (surf(*a), surf(*b));
        if dc > 0.5 && i == 1 {
            let mut lp = vec![pa.0 - pa.1 * 0.003 * k, pa.0 + pa.1 * 0.001 * k];
            for q in 1..=8 {
                let u = q as f32 / 8.0;
                lp.push(pa.0 + Vec3::new(0.012 * u, -0.03 * u * u, 0.01 * (3.0 * u).sin()) * k + pa.1 * (0.004 * k * u));
            }
            thread(&mut m, &thr, &lp, 0.0016 * k, 2, detail.max(0.25), &|_| 0.0, (false, true), 1.0);
            continue;
        }
        stitch_over(&mut m, &thr, pa, pb, 0.0016 * k, 0.0012 * k, &surf);
        nst += 1;
    }
    if detail >= 0.25 {
        // whipstitched side seams over the ridge: head arc, arms and legs (outer sides), torso sides
        let mut seams: Vec<Vec<Vec3>> = Vec::new();
        seams.push((0..=40).map(|i| {
            let a = -1.75 + 3.5 * i as f32 / 40.0;
            head_c + Vec3::new(a.sin() * head_r.x, a.cos() * head_r.y, 0.0) * 1.08
        }).collect());
        for sx in [-1.0f32, 1.0] {
            let (a, b) = arm(sx);
            seams.push((0..=24).map(|i| a.lerp(b, 0.08 + 0.8 * i as f32 / 24.0) + Vec3::X * (0.05 * k * sx)).collect());
            let (a, b) = leg(sx);
            seams.push((0..=24).map(|i| a.lerp(b, 0.12 + 0.72 * i as f32 / 24.0) + Vec3::X * (0.06 * k * sx)).collect());
        }
        for sp in &seams {
            let pts: Vec<Vec3> = sp.iter().map(|p| surf(*p).0).collect();
            let al = geo::arclen(&pts);
            let total = *al.last().unwrap_or(&0.0);
            let n = (total / (0.011 * k)) as usize;
            for i in 0..n {
                let t = (i as f32 + 0.5) * total / n as f32;
                let j = al.iter().position(|x| *x >= t).unwrap_or(1).max(1);
                let q = pts[j - 1].lerp(pts[j], ((t - al[j - 1]) / (al[j] - al[j - 1]).max(1e-6)).clamp(0.0, 1.0));
                let tg = (pts[j] - pts[j - 1]).normalize_or(Vec3::Y);
                let a = surf(q + Vec3::Z * (0.0045 * k) - tg * (0.0018 * k));
                let b = surf(q - Vec3::Z * (0.0045 * k) + tg * (0.0018 * k));
                stitch_over(&mut m, &sew, a, b, 0.0011 * k, 0.0012 * k, &surf);
                nst += 1;
            }
        }
        // twine ties at the neck, wrists and ankles (a knot and two short tails each)
        let mut ties: Vec<(Vec3, Vec3, f32)> = vec![(Vec3::new(0.0, y_tie, 0.0), Vec3::Y, 0.031 * k)];
        for sx in [-1.0f32, 1.0] {
            let (a, b) = arm(sx);
            ties.push((a.lerp(b, 0.93), b - a, (0.031 * (1.0 + 0.08 * (0.93 * PI).sin()) - 0.009 + 0.0028) * k));
            let (a, b) = leg(sx);
            let t = ((0.078 * k - a.y) / (b.y - a.y)).clamp(0.0, 1.0);
            ties.push((a.lerp(b, t), b - a, (0.044 * (1.0 + 0.06 * (t * PI).sin()) - 0.011 + 0.0028) * k));
        }
        for (c, ax, r) in &ties {
            tw(&mut m, &twn, &ring(*c, *ax, *r, 40), 0.0026 * k);
            let (u, w) = ax.normalize_or(Vec3::Y).any_orthonormal_pair();
            let kn = *c + (w * 0.7 + u * 0.7).normalize() * *r;
            geo::blob(&mut m, &twn, kn, [u * (0.005 * k), w * (0.005 * k), ax.normalize_or(Vec3::Y) * (0.004 * k)], 0.3, s.seed ^ 0x77, detail >= 0.5);
            for sgn in [-1.0f32, 1.0] {
                let tail: Vec<Vec3> = (0..=8).map(|q| {
                    let f = q as f32 / 8.0;
                    kn + (u * sgn * 0.3 + Vec3::NEG_Y) .normalize() * (0.028 * k * f) + w * (0.004 * k * (4.0 * f).sin())
                }).collect();
                tw(&mut m, &twn, &tail, 0.0022 * k);
            }
        }
        // the belt: twine round the waist over the tabard (cinched on the sides), knotted
        let bp: Vec<Vec3> = (0..=72).map(|i| {
            let a = TAU * i as f32 / 72.0;
            let p0 = Vec3::new(a.cos() * 0.3 * k, y_belt, a.sin() * 0.3 * k);
            let over = 1.0 - geo::sstep(hw(y_belt) - 0.008 * k, hw(y_belt) + 0.008 * k, p0.x.abs() * 0.4);
            let off = 0.003 * k + over * out_t;
            onto(&|p: Vec3| core(p) - off, p0, e).0
        }).collect();
        let pr = geo::resample(&bp, 160);
        let pr: Vec<Vec3> = pr.iter().map(|p| { let r = Vec2::new(p.x, p.z); let n = r.normalize_or(Vec2::X) * (0.0034 * k); Vec3::new(p.x + n.x, p.y, p.z + n.y) }).collect();
        tw(&mut m, &twn, &pr, 0.0034 * k);
        let kn = onto(&|p: Vec3| core(p) - out_t - 0.006 * k, Vec3::new(-0.04 * k, y_belt, 0.3 * k), e).0;
        geo::blob(&mut m, &twn, kn, [Vec3::X * (0.009 * k), Vec3::Y * (0.008 * k), Vec3::Z * (0.006 * k)], 0.3, s.seed ^ 0x79, detail >= 0.5);
        for (i, sgn) in [-1.0f32, 1.0].into_iter().enumerate() {
            let l = (0.075 + 0.02 * i as f32) * k;
            let tail: Vec<Vec3> = (0..=12).map(|q| {
                let f = q as f32 / 12.0;
                kn + Vec3::new(sgn * 0.012 * k * f, -l * f, 0.012 * k * (2.0 * f).sin())
            }).collect();
            tw(&mut m, &twn, &tail, 0.0028 * k);
            let end = tail[12];
            for q in 0..5 {
                let o = Vec3::new(rng.s(), -1.0, rng.s()).normalize() * (0.008 + 0.006 * rng.f() + 0.01 * dc) * k;
                geo::spike(&mut m, &micro(&twn), end + Vec3::new(rng.s(), 0.0, rng.s()) * (0.002 * k), end + o, 0.0004 * k * (1.0 + 0.2 * q as f32));
            }
        }
        // the cross's running stitch round its edge, 2.5 mm in
        let outline: Vec<Vec2> = [(-0.011, 0.04), (0.011, 0.04), (0.011, 0.023), (0.032, 0.023), (0.032, 0.001), (0.011, 0.001), (0.011, -0.04), (-0.011, -0.04), (-0.011, 0.001), (-0.032, 0.001), (-0.032, 0.023), (-0.011, 0.023), (-0.011, 0.04)]
            .iter()
            .map(|&(x, y): &(f32, f32)| Vec2::new(x - x.signum() * 0.0025, y - (y - 0.0115).signum() * 0.0025))
            .collect();
        let ef = |p: Vec3| base(p) - out_t - 2.0 * eth;
        let op: Vec<Vec3> = outline.iter().map(|q| onto(&ef, Vec3::new(q.x * k, (0.565 + q.y) * k, 0.2 * k), e).0).collect();
        let op = geo::resample(&op, 90);
        for i in (0..op.len().saturating_sub(2)).step_by(2) {
            let (a, b) = (onto(&ef, op[i], e), onto(&ef, op[i + 1], e));
            stitch_over(&mut m, &sew, a, b, 0.0009 * k, 0.0006 * k, &|p: Vec3| onto(&ef, p, e));
            nst += 1;
        }
        // the hem frays into fibres hanging off its edge, longer with decay
        let fb = micro(&tab);
        for side in [-1.0f32, 1.0] {
            let n = (2.0 * hw(0.26 * k) / (0.0028 * k)) as usize;
            for i in 0..n {
                let x = -hw(0.26 * k) + (i as f32 + 0.5) * 0.0028 * k;
                let y = hem(x, side) + 0.001 * k;
                let (p, nr) = onto(&|p: Vec3| base(p) - gap, Vec3::new(x, y, side * 0.2 * k), e);
                if !p.is_finite() || tabard(p) > 0.004 * k {
                    continue;
                }
                let l = (rng.r(0.003, 0.009) + 0.012 * dc * rng.f()) * k;
                let dir = (Vec3::NEG_Y + nr * (0.2 * rng.s()) + Vec3::X * (0.25 * rng.s())).normalize_or(Vec3::NEG_Y);
                geo::spike(&mut m, &fb, p + Vec3::Y * (0.0015 * k), p + dir * l, 0.00035 * k);
            }
        }
        // stuffing out of the split seam
        if let Some((o, ax)) = split {
            for q in 0..5 {
                let c = o + ax * (0.012 * k * (q as f32 - 2.0)) + Vec3::X * (0.006 * k * (1.0 + 0.6 * rng.f()));
                let r = (0.009 + 0.004 * rng.f()) * k * (0.6 + 0.6 * dc);
                geo::blob(&mut m, &stf, c, [Vec3::X * r, ax * (r * 1.3), Vec3::Z * (r * 0.9)], 0.45, s.seed ^ (q + 91), detail >= 0.5);
            }
        }
    }
    let fc = surf(head_c + Vec3::new(0.0, -0.01 * k, head_r.z * 1.2)).0;
    let focus = vec![
        (fc + Vec3::Z * (0.01 * k), Vec3::Z),
        (Vec3::new(0.0, 0.57 * k, 0.12 * k), Vec3::new(0.0, 0.2, 1.0).normalize()),
        (arm(1.0).0.lerp(arm(1.0).1, 0.4) + Vec3::X * (0.04 * k), Vec3::new(1.0, 0.1, 0.4).normalize()),
    ];
    let note = format!("doll_knight: h {:.2} m, {nst} stitches, split seam {}, {} tris", 0.9 * k, split.is_some(), m.tris());
    Built { mesh: m, focus, note, ..Default::default() }
}
