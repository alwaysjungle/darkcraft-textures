//! Architecture piece generators, part 12: overgrowth. Ivy creeping up walls, ivy curtains
//! hanging from ledges, roots dangling from ceilings, fern clumps, brambles. All modelled:
//! woody stems are pipes, leaves are small double-sided blades with the ivy texture.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const Y: Vec3 = Vec3::Y;
pub const IVY: u32 = 24;

/// One leaf: a pointed heart-ish blade at `c`, facing `n`, `size` metres long, turned `spin`
/// round its normal, drooping by `droop`.
fn leaf(m: &mut Mb, c: Vec3, n: Vec3, up: Vec3, size: f32, spin: f32, droop: f32) {
    let r = Quat::from_axis_angle(n, spin);
    let a = (r * up).normalize_or(Y);
    let side = n.cross(a).normalize_or(Vec3::X);
    let nn = (n + a * -droop).normalize_or(n);
    let s = size;
    let pts = [
        c - a * (s * 0.12),
        c + side * (s * 0.32) + a * (s * 0.18),
        c + side * (s * 0.22) + a * (s * 0.55),
        c + a * (s * 0.9),
        c - side * (s * 0.22) + a * (s * 0.55),
        c - side * (s * 0.32) + a * (s * 0.18),
    ];
    // a slight fold along the midrib
    let mid = c + a * (s * 0.4) + nn * (s * 0.06);
    for k in 0..6 {
        let (p0, p1) = (pts[k], pts[(k + 1) % 6]);
        let f = (p1 - p0).cross(mid - p0).normalize_or(nn);
        let f = if f.dot(nn) < 0.0 { -f } else { f };
        m.poly(&[p0, p1, mid], f);
        m.poly(&[p0 - f * 0.003, mid - f * 0.003, p1 - f * 0.003], -f);
    }
}

/// A woody vine as a random walk on a surface plane: starts at `p0`, heads along `dir` (in
/// the plane spanned by `u`, `v`), wanders, returns its points.
fn vine_walk(seed: u32, k: u32, p0: Vec3, dir: Vec2, u: Vec3, v: Vec3, len: f32, step: f32, wander: f32) -> Vec<Vec3> {
    let mut pts = vec![p0];
    let mut d = dir.normalize_or(Vec2::Y);
    let mut p = p0;
    let n = (len / step) as u32;
    for i in 0..n {
        let turn = srnd(seed, k * 131 + i) * wander;
        d = Vec2::new(d.x * turn.cos() - d.y * turn.sin(), d.x * turn.sin() + d.y * turn.cos());
        // keep heading roughly the way we started
        d = (d + dir * 0.35).normalize_or(dir);
        p += u * (d.x * step) + v * (d.y * step);
        pts.push(p);
    }
    pts
}

/// Ivy creeping up a wall from its foot: woody runners that branch and wander upward, dense
/// leaves along them, thinning towards the top. Aimed at a wall face: grows round that spot.
pub fn wall_ivy(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let width = 2.6 * s;
    let height = 3.6 * s * (0.8 + 0.4 * rnd(p.seed, 1));
    let foot = q - Y * (height * 0.45) + n * 0.015;
    let runners = 7 + (rnd(p.seed, 2) * 4.0) as u32;
    let mut stems: Vec<Vec<Vec3>> = Vec::new();
    for r in 0..runners {
        let x0 = (r as f32 / (runners - 1).max(1) as f32 - 0.5) * width * 0.8 + srnd(p.seed, 10 + r) * 0.25;
        let start = foot + u * x0;
        let len = height * (0.55 + 0.45 * rnd(p.seed, 20 + r));
        let main = vine_walk(p.seed, r, start, Vec2::new(srnd(p.seed, 30 + r) * 0.3, 1.0), u, Y, len, 0.12, 0.45);
        // side branches
        for b in 0..3 {
            let i = ((b as f32 + 1.0) / 4.0 * main.len() as f32) as usize;
            if i >= main.len() {
                continue;
            }
            let side = if (r + b) % 2 == 0 { 1.0 } else { -1.0 };
            let br = vine_walk(p.seed, 1000 + r * 10 + b, main[i], Vec2::new(side, 0.6), u, Y, len * 0.35, 0.1, 0.5);
            stems.push(br);
        }
        stems.push(main);
    }
    m.layer = TIMBER;
    m.tone = 0.3;
    for st in &stems {
        if st.len() >= 2 {
            m.pipe(st, 0.012 * s, 4);
        }
    }
    m.tone = 0.5;
    m.layer = IVY;
    let mut k = 0u32;
    for st in &stems {
        for (i, c) in st.iter().enumerate() {
            let t = (c.y - foot.y) / height.max(0.1);
            let per = if t < 0.75 { 4 } else { 2 };
            for j in 0..per {
                k += 1;
                if rnd(p.seed, 5000 + k) < p.ruin * 0.4 {
                    continue;
                }
                let off = u * (srnd(p.seed, 6000 + k) * 0.13) + Y * (srnd(p.seed, 7000 + k) * 0.1) + n * (0.02 + 0.05 * rnd(p.seed, 8000 + k));
                let size = (0.11 + 0.08 * rnd(p.seed, 9000 + k)) * s * (1.0 - 0.3 * t);
                m.tone = 0.35 + 0.3 * rnd(p.seed, 9500 + k);
                leaf(m, *c + off, n, Y, size, srnd(p.seed, 10_000 + k) * 1.4 + PI, 0.25 + 0.2 * rnd(p.seed, 11_000 + k));
                let _ = (i, j);
            }
        }
    }
    m.tone = 0.5;
}

/// A curtain of ivy hanging from a ledge: strands of leaves dropping from the aimed height,
/// longest in the middle, swaying slightly away from the wall.
pub fn hanging_ivy(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let width = 2.2 * s;
    let strands = 14 + (rnd(p.seed, 1) * 7.0) as u32;
    let mut k = 0u32;
    for i in 0..strands {
        let t = i as f32 / (strands - 1) as f32;
        let x = (t - 0.5) * width + srnd(p.seed, 10 + i) * 0.08;
        let len = (0.6 + 2.2 * (1.0 - (t - 0.5).abs() * 1.6).max(0.15) * (0.6 + 0.4 * rnd(p.seed, 20 + i))) * s;
        let top = q + u * x + n * 0.02;
        let segs = (len / 0.08) as usize;
        let pts: Vec<Vec3> = (0..=segs)
            .map(|j| {
                let f = j as f32 / segs as f32;
                top - Y * (f * len) + n * (0.04 * f * f + 0.02 * (f * 9.0 + i as f32).sin() * f) + u * (srnd(p.seed, 30 + i) * 0.1 * f)
            })
            .collect();
        m.layer = TIMBER;
        m.tone = 0.3;
        m.pipe(&pts, 0.006 * s, 3);
        m.layer = IVY;
        for (j, c) in pts.iter().enumerate().step_by(1) {
            for _ in 0..3 {
                k += 1;
                if rnd(p.seed, 500 + k) < p.ruin * 0.4 {
                    continue;
                }
                let f = j as f32 / segs.max(1) as f32;
                let size = (0.08 + 0.06 * rnd(p.seed, 900 + k)) * s * (1.0 - 0.35 * f);
                m.tone = 0.32 + 0.32 * rnd(p.seed, 1300 + k);
                let off = u * (srnd(p.seed, 1700 + k) * 0.06) + n * (0.015 + 0.03 * rnd(p.seed, 2100 + k));
                // leaves hang tip-down
                leaf(m, *c + off, n, -Y, size, srnd(p.seed, 2500 + k) * 0.9, 0.3);
            }
        }
    }
    m.tone = 0.5;
}

/// Roots dangling from a ceiling (crypts, caves, ruins under the earth): thick roots that
/// taper and fork into hair-thin ends.
pub fn hanging_roots(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let reach = (p.h - 0.8).clamp(0.6, 3.5);
    m.layer = TIMBER;
    let n = 6 + (rnd(p.seed, 1) * 5.0) as u32;
    for r in 0..n {
        let a = rnd(p.seed, 10 + r) * TAU;
        let d0 = rnd(p.seed, 20 + r).sqrt() * 1.2 * s;
        let top = q + Vec3::new(a.cos() * d0, 0.0, a.sin() * d0);
        let len = reach * (0.35 + 0.65 * rnd(p.seed, 30 + r));
        let lean = Vec3::new(srnd(p.seed, 40 + r), 0.0, srnd(p.seed, 50 + r)) * 0.25;
        let pts: Vec<Vec3> = (0..=10)
            .map(|j| {
                let f = j as f32 / 10.0;
                top - Y * (f * len) + lean * (f * f * len) + Vec3::new((f * 7.0 + r as f32).sin(), 0.0, (f * 5.0 + r as f32).cos()) * (0.04 * f)
            })
            .collect();
        m.tone = 0.25 + 0.15 * rnd(p.seed, 60 + r);
        // taper: segments with shrinking radius
        for w in 0..pts.len() - 1 {
            let f = w as f32 / (pts.len() - 1) as f32;
            m.tube(pts[w], pts[w + 1], (0.035 * (1.0 - f) + 0.004) * s, 5);
        }
        // forks near the ends
        for f in 0..3 {
            let i = 5 + f * 2;
            if i >= pts.len() {
                continue;
            }
            let fk = f as u32;
            let dir = Vec3::new(srnd(p.seed, 100 + r * 5 + fk), -1.2, srnd(p.seed, 200 + r * 5 + fk)).normalize();
            let l = len * 0.25 * (0.5 + rnd(p.seed, 300 + r * 5 + fk));
            m.tube(pts[i], pts[i] + dir * l, 0.006 * s, 4);
        }
    }
    m.tone = 0.5;
}

/// Fern clump: a rosette of arching fronds, each a tapering stalk lined with leaflets.
pub fn fern(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale * (0.8 + 0.5 * rnd(p.seed, 1));
    let fronds = 9 + (rnd(p.seed, 2) * 6.0) as u32;
    m.layer = IVY;
    for f in 0..fronds {
        let a = f as f32 / fronds as f32 * TAU + srnd(p.seed, 10 + f) * 0.25;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-out.z, 0.0, out.x);
        let len = (0.6 + 0.4 * rnd(p.seed, 20 + f)) * s;
        let rise = 0.55 + 0.35 * rnd(p.seed, 30 + f);
        let pts: Vec<Vec3> = (0..=8)
            .map(|j| {
                let t = j as f32 / 8.0;
                q + out * (t * len) + Y * ((t * PI * 0.8).sin() * len * rise - t * t * len * 0.15)
            })
            .collect();
        m.tone = 0.3 + 0.25 * rnd(p.seed, 40 + f);
        m.pipe(&pts, 0.006 * s, 3);
        for (j, c) in pts.iter().enumerate().skip(1) {
            let t = j as f32 / 8.0;
            let size = (0.13 * (1.0 - t * 0.7)) * s;
            let up = (pts[(j + 1).min(8)] - pts[j - 1]).normalize_or(out);
            let nrm = up.cross(side).normalize_or(Y);
            let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
            for sgn in [-1.0f32, 1.0] {
                let dir = (side * sgn + up * 0.5).normalize();
                leaf(m, *c, nrm, dir, size, 0.0, 0.1);
            }
        }
    }
    m.tone = 0.5;
}

/// Bramble: a tangle of arching thorny canes with sparse leaves.
pub fn bramble(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let canes = 10 + (rnd(p.seed, 1) * 6.0) as u32;
    for c in 0..canes {
        let a = rnd(p.seed, 10 + c) * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let len = (0.9 + 0.8 * rnd(p.seed, 20 + c)) * s;
        let h = (0.5 + 0.6 * rnd(p.seed, 30 + c)) * s;
        let start = q + out * (rnd(p.seed, 40 + c) * 0.3 * s);
        let pts: Vec<Vec3> = (0..=10)
            .map(|j| {
                let t = j as f32 / 10.0;
                start + out * (t * len) + Y * ((t * PI).sin() * h) + Vec3::new((t * 6.0 + c as f32).sin(), 0.0, (t * 4.0 + c as f32).cos()) * 0.05
            })
            .collect();
        m.layer = TIMBER;
        m.tone = 0.22 + 0.15 * rnd(p.seed, 50 + c);
        m.pipe(&pts, 0.011 * s, 4);
        // thorns
        for (j, pt) in pts.iter().enumerate().skip(1).step_by(1) {
            let dir = Vec3::new(srnd(p.seed, 100 + c * 20 + j as u32), 0.4, srnd(p.seed, 200 + c * 20 + j as u32)).normalize();
            m.frustum(*pt, Quat::from_rotation_arc(Y, dir), Vec2::splat(0.006 * s), Vec2::splat(0.0005), 0.04 * s);
        }
        m.layer = IVY;
        for j in (2..pts.len()).step_by(2) {
            let k = c * 31 + j as u32;
            if rnd(p.seed, 300 + k) < 0.3 + p.ruin * 0.5 {
                continue;
            }
            m.tone = 0.25 + 0.3 * rnd(p.seed, 400 + k);
            let nrm = Vec3::new(srnd(p.seed, 500 + k) * 0.4, 1.0, srnd(p.seed, 600 + k) * 0.4).normalize();
            leaf(m, pts[j] + Y * 0.02, nrm, out, 0.07 * s, srnd(p.seed, 700 + k) * 2.0, 0.1);
        }
    }
    m.tone = 0.5;
}
