//! True round masonry: smooth skins over round voxel work. Voxels step a circle at 0.5 m,
//! so round towers, turrets, bastions and round foundations get a facing that really is
//! round, laid just outside the voxel steps (the voxels still carry collision, building on
//! top and the hand's raycasts), with string courses, openings cut where the voxel work has
//! its doors and windows (jambs, sills and heads reveal into the wall), and a molded coping.
//! Also: `fit_circle` turns a traced outline that is really a circle (a round tower's rim)
//! into a smooth ring (`SKIN` out from the voxel edge, flush with a facing), so roofs, wall
//! tops and facings placed on hand-built round work sit truly round.
//!
//! "Round Facing" points (all real positions, so moves, turns, mirrors and scaling keep
//! them right): pts[0] the base centre, pts[1] a point on the base rim, pts[2] a point on
//! the top rim; then points AT the centre line (horizontal distance 0) are string courses at
//! their height, and the rest are opening corners in pairs (one low corner, one high corner,
//! both on the rim). Placed by hand (one point), it is a round pedestal drum.
//! "Round Coping": pts[0] the centre at the coping's height, pts[1] a point on the rim.

use super::mesh::Mb;
use super::Piece;
use bevy::math::{Vec2, Vec3};
use std::f32::consts::TAU;

const Y: Vec3 = Vec3::Y;
/// how far the skin's reveals run back into the wall (m)
const DEPTH: f32 = 0.45;
/// how far a skin stands out from a voxel circle's mean edge so it covers every step (m)
pub const SKIN: f32 = 0.37;

fn hd(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

fn ang(q: Vec3, c: Vec3) -> f32 {
    (q.z - c.z).atan2(q.x - c.x)
}

/// The circle a closed outline traces, if it is one: centre (at the outline's mean height)
/// and radius, when every point lies within `tol` metres of it (and there are enough points
/// round it to say so).
pub fn fit_circle(pts: &[Vec3], tol: f32) -> Option<(Vec3, f32)> {
    if pts.len() < 8 {
        return None;
    }
    let n = pts.len() as f32;
    let c = pts.iter().fold(Vec3::ZERO, |a, p| a + *p) / n;
    let r = pts.iter().map(|p| hd(*p, c)).sum::<f32>() / n;
    if r < 1.0 {
        return None;
    }
    let dev = pts.iter().map(|p| (hd(*p, c) - r).abs()).fold(0.0, f32::max);
    // the points must also go all the way round (not one arc of a bigger circle)
    let mut a: Vec<f32> = pts.iter().map(|p| ang(*p, c)).collect();
    a.sort_by(f32::total_cmp);
    let gap = a.windows(2).map(|w| w[1] - w[0]).fold(a[0] + TAU - a[a.len() - 1], f32::max);
    (dev <= tol && gap < 1.2).then_some((c, r))
}

/// A closed ring of `n` points round `c` (wound so "out = dir x Y" points outward, as traced
/// outlines run).
pub fn ring(c: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let a = -(i as f32) * TAU / n as f32;
            c + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
        })
        .collect()
}

/// An opening in the skin: angle range (radians, a0 < a1 after unwrapping) and heights
/// (relative to the base).
#[derive(Clone, Copy)]
struct Open {
    a0: f32,
    a1: f32,
    y0: f32,
    y1: f32,
}

impl Open {
    /// The wall cell spanning angles [sa, sa + seg] and heights [y0, y1] falls in the opening
    /// (by a good part of its width, or it holds an opening narrower than one cell).
    fn holds(&self, sa: f32, seg: f32, y0: f32, y1: f32) -> bool {
        if !(y0 < self.y1 - 0.01 && y1 > self.y0 + 0.01) {
            return false;
        }
        let w = self.a1 - self.a0;
        // the cell's start relative to the opening's start, in (-seg, TAU - seg]
        let mut d = (sa - self.a0).rem_euclid(TAU);
        if d > TAU - seg {
            d -= TAU;
        }
        let ov = (d + seg).min(w) - d.max(0.0);
        ov > seg * 0.3 || (w < seg && (self.a0 + w * 0.5 - sa).rem_euclid(TAU) < seg)
    }
}

/// "Round Facing": the smooth masonry skin (see the module notes for the points).
pub fn round_facing(p: &Piece, m: &mut Mb) {
    let s = p.scale.max(0.01);
    let (c, r0, r1, h) = if p.closed && p.pts.len() >= 3 {
        // a traced rim (placed on a round top): hang the skin `h` down from it
        let c = p.pts.iter().fold(Vec3::ZERO, |a, q| a + *q) / p.pts.len() as f32;
        let r = p.pts.iter().map(|q| hd(*q, c)).sum::<f32>() / p.pts.len() as f32;
        let h = if p.h > 0.5 { p.h } else { 4.0 };
        (c - Y * h, r, r, h)
    } else if p.pts.len() >= 3 {
        let c = p.pts[0];
        (c, hd(p.pts[1], c), hd(p.pts[2], c), (p.pts[2].y - c.y).max(0.25))
    } else if let Some(q) = p.pts.first() {
        (*q, 2.0 * s, 2.0 * s, 1.0 * s)
    } else {
        return;
    };
    if r0 < 0.3 || r1 < 0.3 {
        return;
    }
    // string courses and openings
    let mut bands: Vec<f32> = Vec::new();
    let mut opens: Vec<Open> = Vec::new();
    if !p.closed && p.pts.len() > 3 {
        let mut it = p.pts[3..].iter();
        while let Some(q) = it.next() {
            if hd(*q, c) < 0.05 {
                bands.push(q.y - c.y);
            } else if let Some(q2) = it.next() {
                let (a, b) = (ang(*q, c), ang(*q2, c));
                // the shorter way round from one corner to the other
                let mut d = (b - a).rem_euclid(TAU);
                let mut a0 = a;
                if d > std::f32::consts::PI {
                    d = TAU - d;
                    a0 = b;
                }
                opens.push(Open { a0, a1: a0 + d, y0: q.y.min(q2.y) - c.y, y1: q.y.max(q2.y) - c.y });
            }
        }
    }
    let rr = |y: f32| r0 + (r1 - r0) * (y / h).clamp(0.0, 1.0);
    let rm = r0.max(r1);
    let nseg = (((rm * 9.0).clamp(20.0, 96.0)) * m.detail.clamp(0.3, 1.0)).max(16.0) as usize;
    let row = 0.5f32;
    let nrow = (h / row).ceil().max(1.0) as usize;
    let a_of = |i: usize| p.yaw + i as f32 * TAU / nseg as f32;
    let open = |i: usize, j: usize| -> bool {
        if j >= nrow {
            return false;
        }
        let (y0, y1) = (j as f32 * row, ((j + 1) as f32 * row).min(h));
        opens.iter().any(|o| o.holds(a_of(i % nseg), TAU / nseg as f32, y0, y1))
    };
    let at = |a: f32, y: f32, inset: f32| c + Vec3::new(a.cos(), 0.0, a.sin()) * (rr(y) - inset) + Y * y;
    let out = |a: f32| Vec3::new(a.cos(), 0.0, a.sin());
    let slope = (r0 - r1) / h;
    let nrm = |a: f32| (out(a) + Y * slope).normalize_or(Y);
    m.layer = p.layer();
    for i in 0..nseg {
        let (a0, a1) = (a_of(i), a_of(i + 1));
        // runs of closed rows become one tall quad
        let mut j = 0;
        while j < nrow {
            if open(i, j) {
                j += 1;
                continue;
            }
            let j0 = j;
            while j < nrow && !open(i, j) {
                j += 1;
            }
            let (y0, y1) = (j0 as f32 * row, (j as f32 * row).min(h));
            let q = [m.v(at(a0, y0, 0.0), nrm(a0)), m.v(at(a1, y0, 0.0), nrm(a1)), m.v(at(a1, y1, 0.0), nrm(a1)), m.v(at(a0, y1, 0.0), nrm(a0))];
            m.quad(q[0], q[1], q[2], q[3]);
        }
        // reveals round each open cell: jambs, sills and heads back into the wall
        for j in 0..nrow {
            if !open(i, j) {
                continue;
            }
            let (y0, y1) = (j as f32 * row, ((j + 1) as f32 * row).min(h));
            let prev = (i + nseg - 1) % nseg;
            let next = (i + 1) % nseg;
            for (side, a, nb) in [(-1.0f32, a0, prev), (1.0, a1, next)] {
                if !open(nb, j) {
                    let n = Vec3::new(-a.sin(), 0.0, a.cos()) * side;
                    let q = [m.v(at(a, y0, 0.0), n), m.v(at(a, y1, 0.0), n), m.v(at(a, y1, DEPTH), n), m.v(at(a, y0, DEPTH), n)];
                    m.quad(q[0], q[1], q[2], q[3]);
                }
            }
            for (y, up, nb) in [(y0, true, j.checked_sub(1)), (y1, false, Some(j + 1))] {
                let closed_nb = match nb {
                    Some(k) if k < nrow => !open(i, k),
                    _ => false,
                };
                if closed_nb {
                    let n = if up { Y } else { -Y };
                    let q = [m.v(at(a0, y, 0.0), n), m.v(at(a1, y, 0.0), n), m.v(at(a1, y, DEPTH), n), m.v(at(a0, y, DEPTH), n)];
                    m.quad(q[0], q[1], q[2], q[3]);
                }
            }
        }
        // the top edge, closed back to the wall
        if !open(i, nrow - 1) {
            let q = [m.v(at(a0, h, 0.0), Y), m.v(at(a1, h, 0.0), Y), m.v(at(a1, h, DEPTH), Y), m.v(at(a0, h, DEPTH), Y)];
            m.quad(q[0], q[1], q[2], q[3]);
        }
    }
    // string courses: a shallow band proud of the skin, broken over the openings
    for &by in &bands {
        if by <= 0.1 || by >= h - 0.1 {
            continue;
        }
        let pr: [[f32; 2]; 4] = [[0.0, -0.13], [0.07, -0.1], [0.07, 0.1], [0.0, 0.13]];
        let mut run: Vec<Vec3> = Vec::new();
        let flush = |m: &mut Mb, run: &mut Vec<Vec3>| {
            if run.len() >= 2 {
                let outs: Vec<Vec3> = run.windows(2).map(|w| {
                    let mid = (w[0] + w[1]) * 0.5;
                    Vec3::new(mid.x - c.x, 0.0, mid.z - c.z).normalize_or(Vec3::X)
                }).collect();
                m.sweep(run, &outs, &pr, false, false, true);
            }
            run.clear();
        };
        let j = (by / row) as usize;
        let pt = |i: usize| c + out(a_of(i)) * (rr(by) + 0.01) + Y * by;
        for k in 0..nseg {
            if open(k, j) {
                flush(m, &mut run);
                continue;
            }
            if run.is_empty() {
                run.push(pt(k));
            }
            run.push(pt(k + 1));
        }
        flush(m, &mut run);
    }
}

/// "Round Coping": a molded ring (cornice) round a circle: the rim of a round foundation, a
/// bastion's parapet base, a drum's top.
pub fn round_coping(p: &Piece, m: &mut Mb) {
    let s = p.scale.max(0.01);
    let (c, r) = if p.closed && p.pts.len() >= 3 {
        let c = p.pts.iter().fold(Vec3::ZERO, |a, q| a + *q) / p.pts.len() as f32;
        (c, p.pts.iter().map(|q| hd(*q, c)).sum::<f32>() / p.pts.len() as f32)
    } else if p.pts.len() >= 2 {
        (p.pts[0], hd(p.pts[1], p.pts[0]))
    } else if let Some(q) = p.pts.first() {
        (*q, 2.0 * s)
    } else {
        return;
    };
    if r < 0.3 {
        return;
    }
    let n = (((r * 9.0).clamp(20.0, 96.0)) * m.detail.clamp(0.3, 1.0)).max(16.0) as usize;
    let pts: Vec<Vec3> = (0..n).map(|i| {
        let a = p.yaw + i as f32 * TAU / n as f32;
        c + Vec3::new(a.cos(), 0.0, a.sin()) * r
    }).collect();
    let outs: Vec<Vec3> = (0..n).map(|i| {
        let a = p.yaw + (i as f32 + 0.5) * TAU / n as f32;
        Vec3::new(a.cos(), 0.0, a.sin())
    }).collect();
    // a cavetto under a fillet and a weathered top sloping back to the wall
    let prof: [[f32; 2]; 7] = [[-0.45, -0.32], [0.0, -0.32], [0.05, -0.25], [0.16, -0.1], [0.2, -0.04], [0.2, 0.06], [-0.45, 0.12]];
    m.layer = p.layer();
    m.sweep(&pts, &outs, &prof, true, true, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_traced_circle_fits_and_a_square_does_not() {
        let c = Vec3::new(10.0, 5.0, -3.0);
        let mut circ: Vec<Vec3> = ring(c, 4.0, 40);
        // voxel stepping: up to 0.35 m of wobble
        for (i, q) in circ.iter_mut().enumerate() {
            let k = if i % 3 == 0 { 0.3 } else { -0.2 };
            *q += Vec3::new(q.x - c.x, 0.0, q.z - c.z).normalize() * k;
        }
        let (fc, fr) = fit_circle(&circ, 0.45).expect("a circle");
        assert!(fc.distance(c) < 0.2 && (fr - 4.0).abs() < 0.2, "{fc} {fr}");
        let sq: Vec<Vec3> = (0..40).map(|i| {
            let t = i as f32 / 10.0;
            let (x, z) = match i / 10 {
                0 => (t * 8.0, 0.0),
                1 => (8.0, (t - 1.0) * 8.0),
                2 => (8.0 - (t - 2.0) * 8.0, 8.0),
                _ => (0.0, 8.0 - (t - 3.0) * 8.0),
            };
            Vec3::new(x, 0.0, z)
        }).collect();
        assert!(fit_circle(&sq, 0.45).is_none());
    }

    /// The skin leaves holes where it says (an opening's middle has no outer face) and closes
    /// everywhere else.
    #[test]
    fn openings_cut_the_skin() {
        let c = Vec3::ZERO;
        let r = 4.0;
        let mut p = Piece { def: "Round Facing", scale: 1.0, ..Default::default() };
        p.pts = vec![c, c + Vec3::X * r, c + Vec3::new(r, 10.0, 0.0)];
        let full = { let mut m = Mb::default(); round_facing(&p, &mut m); m.md.idx.len() };
        let a = std::f32::consts::FRAC_PI_2;
        p.pts.push(c + Vec3::new((a - 0.2).cos() * r, 0.5, (a - 0.2).sin() * r));
        p.pts.push(c + Vec3::new((a + 0.2).cos() * r, 3.0, (a + 0.2).sin() * r));
        let mut m = Mb::default();
        round_facing(&p, &mut m);
        assert!(m.md.idx.len() != full);
        // no triangle of the outer skin crosses the doorway's middle (angle +z, y 1.5)
        let probe = Vec3::new(0.0, 1.5, r);
        let pos = |i: u32| Vec3::from(m.md.pos[i as usize]);
        for t in m.md.idx.chunks(3) {
            let (p0, p1, p2) = (pos(t[0]), pos(t[1]), pos(t[2]));
            let ctr = (p0 + p1 + p2) / 3.0;
            let on_skin = (Vec2::new(ctr.x, ctr.z).length() - r).abs() < 0.05;
            let near = Vec2::new(ctr.x - probe.x, ctr.z - probe.z).length() < 0.15 && (ctr.y - probe.y).abs() < 0.3;
            assert!(!(on_skin && near), "a skin face over the doorway at {ctr}");
        }
    }
}

// ---------------------------------------------------------------- facings that follow edits

/// A generated facing's skin segments (as `round_facing` builds them at full detail).
fn segments(r: f32) -> usize {
    ((r * 9.0).clamp(20.0, 96.0)).max(16.0) as usize
}

/// The facing re-cut to the voxel work behind it: every skin cell (segment x 0.5 m row) whose
/// wall is gone (a breach, a collapse, a doorway carved by hand) opens, the rest close.
/// None when it isn't a generated facing or nothing changes.
pub fn refaced(p: &Piece, w: &crate::voxel::World) -> Option<Piece> {
    if p.def != "Round Facing" || p.closed || p.pts.len() < 3 {
        return None;
    }
    let c = p.pts[0];
    let (r0, r1) = (hd(p.pts[1], c), hd(p.pts[2], c));
    let h = p.pts[2].y - c.y;
    if h < 0.3 || r0 < 0.5 {
        return None;
    }
    let nseg = segments(r0.max(r1));
    let row = 0.5f32;
    let nrow = (h / row).ceil().max(1.0) as usize;
    let seg = TAU / nseg as f32;
    // the wall's outer cells: a little inside the skin's stand-off
    let open = |i: usize, j: usize| -> bool {
        let a = p.yaw + (i as f32 + 0.5) * seg;
        let y = c.y + (j as f32 + 0.5) * row;
        let r = r0 + (r1 - r0) * ((j as f32 + 0.5) * row / h).clamp(0.0, 1.0) - SKIN - 0.3;
        let q = c + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let cell = (Vec3::new(q.x, y, q.z) / crate::voxel::VOXEL).floor().as_ivec3();
        !w.get(cell).solid()
    };
    // open runs per row, then rows with the same run merged upward
    let mut spans: Vec<(usize, usize, usize, usize)> = Vec::new();
    for j in 0..nrow {
        let mut i = 0;
        while i < nseg {
            if !open(i, j) {
                i += 1;
                continue;
            }
            let i0 = i;
            while i < nseg && open(i, j) {
                i += 1;
            }
            match spans.iter_mut().find(|s| s.0 == i0 && s.1 == i && s.3 == j) {
                Some(s) => s.3 = j + 1,
                None => spans.push((i0, i, j, j + 1)),
            }
        }
    }
    let mut pts: Vec<Vec3> = p.pts[..3].to_vec();
    pts.extend(p.pts[3..].iter().copied().filter(|q| hd(*q, c) < 0.05));
    let rm = r0.max(r1);
    for (i0, i1, j0, j1) in spans {
        // split wide runs so each stays under half a turn (corners go the short way round)
        let k = (((i1 - i0) as f32 * seg) / 2.5).ceil().max(1.0) as usize;
        for t in 0..k {
            let a0 = p.yaw + (i0 as f32 + (i1 - i0) as f32 * t as f32 / k as f32) * seg + seg * 0.2;
            let a1 = p.yaw + (i0 as f32 + (i1 - i0) as f32 * (t + 1) as f32 / k as f32) * seg - seg * 0.2;
            let (y0, y1) = (c.y + j0 as f32 * row + 0.02, c.y + (j1 as f32 * row).min(h) - 0.02);
            pts.push(c + Vec3::new(a0.cos() * rm, y0 - c.y, a0.sin() * rm));
            pts.push(c + Vec3::new(a1.cos() * rm, y1 - c.y, a1.sin() * rm));
        }
    }
    let same = pts.len() == p.pts.len() && pts.iter().zip(&p.pts).all(|(a, b)| a.distance(*b) < 0.02);
    (!same).then(|| Piece { pts, ..p.clone() })
}

#[cfg(test)]
mod reface_tests {
    use super::*;
    use crate::voxel::{Vox, World, VOXEL};
    use bevy::math::IVec3;

    /// A voxel drum with its facing: intact it stays as it is; breached, the facing opens
    /// over the breach and nowhere else.
    #[test]
    fn a_breach_opens_the_facing() {
        let mut w = World::default();
        let (c, r_out, r_in, top) = (40.0f32, 7.7f32, 5.7f32, 24);
        for x in 28..53 {
            for z in 28..53 {
                let r = ((x as f32 + 0.5 - c).powi(2) + (z as f32 + 0.5 - c).powi(2)).sqrt();
                if r <= r_out && r > r_in {
                    for y in 0..top {
                        w.set(IVec3::new(x, y, z), Vox { mat: 11, den: 255 });
                    }
                }
            }
        }
        let rs = (r_out + 0.85) * VOXEL;
        let cm = Vec3::new(c * VOXEL, 0.0, c * VOXEL);
        let p = Piece { def: "Round Facing", pts: vec![cm, cm + Vec3::X * rs, cm + Vec3::new(rs, top as f32 * VOXEL, 0.0)], scale: 1.0, ..Default::default() };
        assert!(refaced(&p, &w).is_none(), "an intact drum leaves its facing alone");
        // a breach through the +x side, 3..7 m up
        for x in 44..50 {
            for z in 38..42 {
                for y in 6..14 {
                    w.set(IVec3::new(x, y, z), Vox { mat: 0, den: 0 });
                }
            }
        }
        let q = refaced(&p, &w).expect("the breach shows");
        assert!(q.pts.len() > 3);
        let mut m = Mb::default();
        round_facing(&q, &mut m);
        let pos = |i: u32| Vec3::from(m.md.pos[i as usize]);
        // does a skin triangle (all corners on the skin) cover angle `a` at height `y`?
        let covers = |a: f32, y: f32| {
            m.md.idx.chunks(3).any(|t| {
                let v = [pos(t[0]), pos(t[1]), pos(t[2])];
                if v.iter().any(|q| ((*q - cm).with_y(0.0).length() - rs).abs() > 0.05) {
                    return false;
                }
                let rel = v.map(|q| ((q.z - cm.z).atan2(q.x - cm.x) - a + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI);
                let (lo, hi) = (rel.iter().copied().fold(f32::MAX, f32::min), rel.iter().copied().fold(f32::MIN, f32::max));
                let (ylo, yhi) = (v.iter().map(|q| q.y).fold(f32::MAX, f32::min), v.iter().map(|q| q.y).fold(f32::MIN, f32::max));
                lo <= 0.0 && hi >= 0.0 && hi - lo < 1.0 && ylo <= y && yhi >= y
            })
        };
        assert!(!covers(0.0, 5.0), "the skin still covers the breach");
        assert!(covers(std::f32::consts::PI, 5.0), "the skin opened where the wall stands");
        assert!(covers(0.0, 1.0) && covers(0.0, 9.5), "the skin below and above the breach stays");
    }
}
