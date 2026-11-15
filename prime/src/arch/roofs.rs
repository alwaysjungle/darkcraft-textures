//! True sloped roofs. "Gable Roof": two planes laid in overlapping courses of single slates
//! (or tiles), a ridge cap, fascias and bargeboards, soffits under the overhangs, gable
//! panels closing both ends down to the wall tops (plaster, ashlar, rubble, brick or a
//! timber-framed plaster gable), and on a ruin, holes torn through with the rafters showing.
//! Walkable (two sloped floors); no side collision (the walls below carry that).
//! Points (all real positions, so moves, turns, mirrors and scaling keep them right):
//! pts[0..4] the eave rectangle (pts[0] -> pts[1] runs along the ridge), pts[4] a point on
//! the ridge line at the ridge height, pts[5] the wall corner under pts[0] at the wall top
//! (the overhangs are what lies between). `w` picks the gable panels: 0 none, 1 plaster,
//! 2 ashlar, 3 rubble, 4 brick, 5 timber-framed plaster.
//! `fit_rect` turns a traced wall-top outline into the rectangle a roof goes on.

use super::mesh::{rnd, Mb};
use super::pieces::{ASHLAR, OAK, PLASTER, RUBBLE, TIMBER};
use super::pieces3::BRICK;
use super::{Floor, Piece};
use bevy::math::{Quat, Vec2, Vec3};

const Y: Vec3 = Vec3::Y;

/// A roof's frame: eave corner, ridge direction `u`, across `vn`, length, width, eave
/// height, rise, gable and eave overhangs, wall-top height.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub e0: Vec3,
    pub u: Vec3,
    pub vn: Vec3,
    pub l: f32,
    pub w: f32,
    pub ye: f32,
    pub h: f32,
    pub og: f32,
    pub oe: f32,
    pub wall: f32,
}

impl Frame {
    /// A point on side `b` (0: from the eave at pts[0]'s edge, 1: the far eave), `x` along the
    /// ridge, `s` up the slope measured across (0 at the eave, w/2 at the ridge), `lift` off
    /// the plane along its normal.
    fn at(&self, side: u8, x: f32, s: f32, lift: f32) -> Vec3 {
        let half = self.w * 0.5;
        let across = if side == 0 { s } else { self.w - s };
        self.e0 + self.u * x + self.vn * across + Y * (s * self.h / half) + self.n(side) * lift
    }
    fn n(&self, side: u8) -> Vec3 {
        let half = self.w * 0.5;
        let d = if side == 0 { -self.vn } else { self.vn };
        (Y * half + d * self.h).normalize_or(Y)
    }
    /// Down the slope (unit), toward the eave.
    fn down(&self, side: u8) -> Vec3 {
        let half = self.w * 0.5;
        let d = if side == 0 { -self.vn } else { self.vn };
        (d * half - Y * self.h).normalize_or(-Y)
    }
}

pub fn frame(p: &Piece) -> Option<Frame> {
    if p.pts.len() < 4 {
        return None;
    }
    let e0 = p.pts[0];
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
    let ux = flat(p.pts[1] - e0);
    let l = ux.length();
    if l < 0.5 {
        return None;
    }
    let u = ux / l;
    let vx = flat(p.pts[3] - e0);
    let vp = vx - u * vx.dot(u);
    let w = vp.length();
    if w < 0.5 {
        return None;
    }
    let vn = vp / w;
    let ye = e0.y;
    let h = if p.pts.len() >= 5 { (p.pts[4].y - ye).max(0.2) } else { w * 0.6 };
    let (og, oe, wall) = if p.pts.len() >= 6 {
        let d = p.pts[5] - e0;
        (flat(d).dot(u).clamp(0.0, l * 0.4), flat(d).dot(vn).clamp(0.0, w * 0.4), p.pts[5].y)
    } else {
        (0.35, 0.35, ye + 0.35 * h / (w * 0.5))
    };
    Some(Frame { e0: Vec3::new(e0.x, ye, e0.z), u, vn, l, w, ye, h, og, oe, wall })
}

/// The roof points for a frame (see the module notes): eave rectangle from corner `e0`
/// along `u` (length l) and across `vn` (width w), eave height `ye`, rise `h`, overhangs.
#[allow(clippy::too_many_arguments)]
pub fn points(e0: Vec3, u: Vec3, vn: Vec3, l: f32, w: f32, ye: f32, h: f32, og: f32, oe: f32, wall: f32) -> Vec<Vec3> {
    let e = Vec3::new(e0.x, ye, e0.z);
    vec![
        e,
        e + u * l,
        e + u * l + vn * w,
        e + vn * w,
        e + u * (l * 0.5) + vn * (w * 0.5) + Y * h,
        Vec3::new(e.x, wall, e.z) + u * og + vn * oe,
    ]
}

/// The rectangle a traced wall-top outline makes (its dominant edge direction, the bounds
/// along and across it): (low corner at the top's height, along, across, length, width),
/// the length running along the longer side.
pub fn fit_rect(pts: &[Vec3]) -> Option<(Vec3, Vec3, Vec3, f32, f32)> {
    if pts.len() < 3 {
        return None;
    }
    // the dominant direction: edges folded into a quarter turn, weighted by length
    let mut acc = Vec2::ZERO;
    for i in 0..pts.len() {
        let d = pts[(i + 1) % pts.len()] - pts[i];
        let len = Vec2::new(d.x, d.z).length();
        if len < 1e-3 {
            continue;
        }
        let a = d.z.atan2(d.x) * 4.0;
        acc += Vec2::new(a.cos(), a.sin()) * len;
    }
    let a = acc.y.atan2(acc.x) / 4.0;
    let mut u = Vec3::new(a.cos(), 0.0, a.sin());
    let mut v = Vec3::new(-u.z, 0.0, u.x);
    let y = pts.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for p in pts {
        let q = Vec3::new(p.x, 0.0, p.z);
        (u0, u1) = (u0.min(q.dot(u)), u1.max(q.dot(u)));
        (v0, v1) = (v0.min(q.dot(v)), v1.max(q.dot(v)));
    }
    let (mut l, mut w) = (u1 - u0, v1 - v0);
    let mut c0 = u * u0 + v * v0;
    if w > l {
        // run along the longer side: start from the corner at the low v end so the frame
        // stays right-handed (u along, v across)
        c0 += u * (u1 - u0);
        (u, v) = (v, -u);
        (l, w) = (w, l);
    }
    (l >= 1.0 && w >= 1.0).then_some((Vec3::new(c0.x, y, c0.z), u, v, l, w))
}

/// Cells of a ruined roof that are torn open: coarse patches, more toward the ridge.
fn hole(p: &Piece, side: u8, x: f32, s: f32, half: f32) -> bool {
    if p.ruin <= 0.05 {
        return false;
    }
    let n = crate::noise::fbm2(x * 0.55, s * 0.7 + side as f32 * 13.0, 2, p.seed ^ 0x40f) * 0.5 + 0.5;
    n + (s / half) * 0.15 > 1.12 - p.ruin * 0.65
}

/// "Gable Roof" (see the module notes).
pub fn gable_roof(p: &Piece, m: &mut Mb) {
    let Some(f) = frame(p) else { return };
    let roof_layer = p.layer();
    let half = f.w * 0.5;
    let slant = (half * half + f.h * f.h).sqrt();
    let fine = m.detail >= 0.55;
    // courses of slates, each lying on the one above with its tail, its butt lifted
    let ncourse = ((slant / 0.3).ceil() as usize).max(2);
    let ds = half / ncourse as f32;
    m.layer = roof_layer;
    for side in 0..2u8 {
        let nrm = f.n(side);
        if !fine {
            let q = [m.v(f.at(side, 0.0, 0.0, 0.02), nrm), m.v(f.at(side, f.l, 0.0, 0.02), nrm), m.v(f.at(side, f.l, half, 0.02), nrm), m.v(f.at(side, 0.0, half, 0.02), nrm)];
            m.quad(q[0], q[1], q[2], q[3]);
            continue;
        }
        let butt_n = (f.down(side) + nrm * 0.25).normalize_or(nrm);
        for k in 0..ncourse {
            let s0 = k as f32 * ds;
            let s1 = ((k + 1) as f32 * ds + ds * 0.4).min(half);
            // the slates of this course, staggered from the one below
            let mut x = if k % 2 == 1 { -0.17 } else { 0.0 };
            let mut j = 0u32;
            while x < f.l {
                let wdt = 0.26 + rnd(p.seed ^ (k as u32 * 977 + side as u32 * 31), j) * 0.18;
                let (x0, x1) = (x.max(0.0), (x + wdt).min(f.l));
                x += wdt;
                j += 1;
                if x1 - x0 < 0.04 || hole(p, side, (x0 + x1) * 0.5, s0, half) {
                    continue;
                }
                let lift = 0.035 + rnd(p.seed ^ 0x51a7, k as u32 * 131 + j) * 0.018;
                let a = [f.at(side, x0, s0, lift), f.at(side, x1, s0, lift), f.at(side, x1, s1, 0.004), f.at(side, x0, s1, 0.004)];
                let q = [m.v(a[0], nrm), m.v(a[1], nrm), m.v(a[2], nrm), m.v(a[3], nrm)];
                m.quad(q[0], q[1], q[2], q[3]);
                let b = [f.at(side, x0, s0, 0.0), f.at(side, x1, s0, 0.0)];
                let q = [m.v(a[0], butt_n), m.v(a[1], butt_n), m.v(b[1], butt_n), m.v(b[0], butt_n)];
                m.quad(q[0], q[1], q[2], q[3]);
            }
        }
        // the boarded underside (the attic's ceiling and the soffit under the eave), torn
        // where the slates are
        m.layer = OAK;
        let un = -nrm;
        let cells_x = ((f.l / 0.6).ceil() as usize).max(1);
        for k in 0..ncourse {
            let (s0, s1) = (k as f32 * ds, ((k + 1) as f32 * ds).min(half));
            for i in 0..cells_x {
                let (x0, x1) = (i as f32 * f.l / cells_x as f32, (i + 1) as f32 * f.l / cells_x as f32);
                if hole(p, side, (x0 + x1) * 0.5, s0, half) {
                    continue;
                }
                let q = [m.v(f.at(side, x0, s0, -0.1), un), m.v(f.at(side, x1, s0, -0.1), un), m.v(f.at(side, x1, s1, -0.1), un), m.v(f.at(side, x0, s1, -0.1), un)];
                m.quad(q[0], q[1], q[2], q[3]);
            }
        }
        // rafters showing through a ruin's holes
        if p.ruin > 0.05 {
            let n = ((f.l / 0.6) as usize).max(2);
            for i in 0..=n {
                let x = (i as f32 * f.l / n as f32).clamp(0.06, f.l - 0.06);
                if rnd(p.seed ^ 0x2af, i as u32 + side as u32 * 97) < p.ruin * 0.35 {
                    continue;
                }
                m.beam(f.at(side, x, 0.1, -0.17), f.at(side, x, half - 0.05, -0.17), 0.08, 0.13, 0.01);
            }
        }
        m.layer = roof_layer;
        // the fascia along the eave
        m.layer = TIMBER;
        m.beam(f.at(side, -0.02, 0.0, -0.06) - Y * 0.08, f.at(side, f.l + 0.02, 0.0, -0.06) - Y * 0.08, 0.06, 0.2, 0.01);
        m.layer = roof_layer;
    }
    // the ridge cap
    let r0 = f.e0 + f.vn * half + Y * (f.h + 0.05);
    let r1 = r0 + f.u * f.l;
    m.beam(r0 - f.u * 0.04, r1 + f.u * 0.04, 0.24, 0.12, 0.04);
    // bargeboards down both slopes at each gable end, and a finial at the apex
    m.layer = TIMBER;
    for x in [0.03, f.l - 0.03] {
        for side in 0..2u8 {
            m.beam(f.at(side, x, -0.02, -0.12), f.at(side, x, half + 0.02, -0.12), 0.05, 0.3, 0.01);
        }
        let apex = f.e0 + f.u * x + f.vn * half + Y * f.h;
        m.beam(apex - Y * 0.35, apex + Y * 0.45, 0.09, 0.09, 0.02);
    }
    // gable panels on the wall planes, from the wall tops up under the roof
    let panel = match p.w.round() as i32 {
        1 | 5 => Some(PLASTER),
        2 => Some(ASHLAR),
        3 => Some(RUBBLE),
        4 => Some(BRICK),
        _ => None,
    };
    if let Some(pl) = panel {
        let s_wall = f.oe;
        let y_wall = f.wall;
        let th = 0.3;
        for (x, inward) in [(f.og, 1.0f32), (f.l - f.og, -1.0)] {
            let base0 = f.e0 + f.u * x + f.vn * s_wall;
            let base1 = f.e0 + f.u * x + f.vn * (f.w - s_wall);
            let (b0, b1) = (Vec3::new(base0.x, y_wall, base0.z), Vec3::new(base1.x, y_wall, base1.z));
            let apex = f.e0 + f.u * x + f.vn * half + Y * (f.h - 0.08);
            let tri = [b0, b1, apex];
            let outn = -f.u * inward;
            m.layer = pl;
            m.poly(&tri, outn);
            let back: Vec<Vec3> = tri.iter().map(|q| *q + f.u * (th * inward)).collect();
            m.poly(&back, -outn);
            // the sloped edges under the roof, closed
            for (a, b) in [(b0, apex), (apex, b1)] {
                let n = (b - a).cross(f.u).normalize_or(Y);
                let n = if n.y < 0.0 { -n } else { n };
                let q = [m.v(a, n), m.v(b, n), m.v(b + f.u * (th * inward), n), m.v(a + f.u * (th * inward), n)];
                m.quad(q[0], q[1], q[2], q[3]);
            }
            if p.w.round() as i32 == 5 {
                // a timber frame on the gable: tie beam, king post, braces
                m.layer = TIMBER;
                let o = outn * 0.03;
                m.beam(b0 + o + Y * 0.1, b1 + o + Y * 0.1, 0.16, 0.16, 0.01);
                let mid = (b0 + b1) * 0.5;
                m.beam(mid + o, apex + o - Y * 0.1, 0.16, 0.16, 0.01);
                let up = (apex - mid) * 0.55;
                m.beam(b0.lerp(mid, 0.25) + o + Y * 0.15, mid + up + o, 0.12, 0.12, 0.01);
                m.beam(b1.lerp(mid, 0.25) + o + Y * 0.15, mid + up + o, 0.12, 0.12, 0.01);
            }
        }
    }
    m.layer = roof_layer;
}

/// The roof's two planes as floors (walk the roofs).
pub fn gable_floors(p: &Piece) -> Vec<Floor> {
    let Some(f) = frame(p) else { return Vec::new() };
    let half = f.w * 0.5;
    (0..2u8)
        .filter_map(|side| {
            let a = f.at(side, f.l * 0.5, 0.0, 0.05);
            let b = f.at(side, f.l * 0.5, half, 0.05);
            let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
            let len = d.length();
            (len > 1e-3).then(|| {
                let mid = (a + b) * 0.5;
                Floor { c: Vec2::new(mid.x, mid.z), half: Vec2::new(f.l * 0.5, len * 0.5), yaw: d.x.atan2(d.z), ya: a.y, yb: b.y }
            })
        })
        .collect()
}

#[allow(dead_code)]
fn _q(_: Quat) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_fits_and_a_roof_builds_on_it() {
        // a 10 x 6 m wall top, turned 30 deg
        let a = 30f32.to_radians();
        let (u, v) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
        let o = Vec3::new(4.0, 12.0, -2.0);
        let outline = vec![o, o + u * 10.0, o + u * 10.0 + v * 6.0, o + v * 6.0];
        let (c0, fu, fv, l, w) = fit_rect(&outline).expect("a rectangle");
        assert!((l - 10.0).abs() < 0.05 && (w - 6.0).abs() < 0.05, "{l} x {w}");
        assert!(fu.dot(u).abs() > 0.99, "{fu} vs {u}");
        let ov = 0.35;
        let slope = 1.2;
        let e0 = c0 - fu * ov - fv * ov;
        let pts = points(e0, fu, fv, l + 2.0 * ov, w + 2.0 * ov, 12.0 - ov * slope, (w * 0.5 + ov) * slope, ov, ov, 12.0);
        let p = Piece { def: "Gable Roof", pts, scale: 1.0, w: 5.0, seed: 3, ..Default::default() };
        let f = frame(&p).unwrap();
        assert!((f.wall - 12.0).abs() < 1e-3 && (f.og - ov).abs() < 1e-3 && (f.oe - ov).abs() < 1e-3);
        let mut m = Mb::default();
        gable_roof(&p, &mut m);
        assert!(m.md.idx.len() > 3000, "{} indices", m.md.idx.len());
        // the ridge stands at the apex height, no higher than the cap
        let top = m.md.pos.iter().map(|q| q[1]).fold(f32::MIN, f32::max);
        assert!((top - (f.ye + f.h + 0.45)).abs() < 0.2, "top {top} ridge {}", f.ye + f.h);
        let fl = gable_floors(&p);
        assert_eq!(fl.len(), 2);
        assert!((fl[0].ya - (f.ye + 0.05)).abs() < 0.1 || (fl[0].yb - (f.ye + 0.05)).abs() < 0.1);
        // a ruin tears holes: fewer slates, rafters added
        let full = m.md.idx.len();
        let mut m2 = Mb::default();
        gable_roof(&Piece { ruin: 0.8, ..p.clone() }, &mut m2);
        assert!(m2.md.idx.len() != full);
    }
}
