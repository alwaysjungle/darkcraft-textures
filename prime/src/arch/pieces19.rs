//! Architecture piece generators, part 19: floors and facade enrichment. Floorboards,
//! herringbone brick, ledger-stone floors, floor medallions, rusticated bases, parapet
//! statues, baldachins, armorial panels, canopied niches, juliet balconies, wall fountains.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

fn sub(p: &Piece, def: &'static str, pts: Vec<Vec3>, scale: f32, seed: u32) -> Piece {
    let mut q = p.clone();
    q.def = def;
    q.pts = pts;
    q.scale = scale;
    q.mat = 0;
    q.seed = p.seed ^ seed;
    q
}

/// The floor room's long axis, short axis and their lengths.
fn floor_axes(lo: Vec3, hi: Vec3) -> (Vec3, Vec3, f32, f32) {
    let (dx, dz) = (hi.x - lo.x, hi.z - lo.z);
    if dx >= dz {
        (Vec3::X, Vec3::Z, dx, dz)
    } else {
        (Vec3::Z, Vec3::X, dz, dx)
    }
}

/// Timber floorboards along the room's length, staggered joints, a little gap between
/// boards; ruined: boards missing and warped.
pub fn floorboards(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let (la, sa, ll, sl) = floor_axes(lo, hi);
    let bw = 0.2;
    let nb = ((sl / bw).floor() as usize).max(1);
    let bw = sl / nb as f32;
    let o = Vec3::new(lo.x, lo.y, lo.z);
    m.layer = p.layer();
    let mut id = 0u32;
    for i in 0..nb {
        let mut x = -rnd(p.seed, i as u32) * 1.8;
        while x < ll {
            id += 1;
            let len = 1.4 + 1.6 * rnd(p.seed, 1000 + id);
            let (x0, x1) = (x.max(0.0), (x + len).min(ll));
            x += len;
            if x1 - x0 < 0.15 || rnd(p.seed, 2000 + id) < p.ruin * 0.2 {
                continue;
            }
            let c = o + la * ((x0 + x1) * 0.5) + sa * ((i as f32 + 0.5) * bw) + Y * 0.012;
            let warp = if p.ruin > 0.2 { Quat::from_axis_angle(la, srnd(p.seed, 3000 + id) * 0.05 * p.ruin) } else { Quat::IDENTITY };
            m.tone = 0.36 + 0.22 * rnd(p.seed, 4000 + id);
            m.bx(c, Vec3::new(bw * 0.5 - 0.006, 0.014, (x1 - x0) * 0.5 - 0.004), warp * yaw_to(la), 0.003);
        }
    }
    m.tone = 0.5;
}

/// Herringbone brick floor inside a border of soldier bricks; bricks at the edge of the field
/// are cut to fit, as a mason would.
pub fn herringbone(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let area = ((hi.x - lo.x) * (hi.z - lo.z)).max(0.0);
    // brick = 2w x w; w grows in very big rooms to keep the count near 3000
    let w = (area / 6000.0).sqrt().max(0.1);
    let y = lo.y + 0.012;
    m.layer = p.layer();
    let border = 2.0 * w;
    let (ilo, ihi) = (Vec2::new(lo.x + border, lo.z + border), Vec2::new(hi.x - border, hi.z - border));
    let (fw, fh) = (ihi.x - ilo.x, ihi.y - ilo.y);
    let mut id = 0u32;
    if fw > 0.0 && fh > 0.0 {
        // the herringbone lattice: (1, 1) and (2, -2) in brick widths, one horizontal and one
        // vertical brick per cell
        let a1 = ((fw + fh) / (2.0 * w)).ceil() as i32 + 3;
        let (b0, b1) = (-(fh / (4.0 * w)).ceil() as i32 - 3, (fw / (4.0 * w)).ceil() as i32 + 3);
        for a in -3..a1 {
            for b in b0..b1 {
                let base = ilo + Vec2::new((a + 2 * b) as f32, (a - 2 * b) as f32) * w;
                for (c, h) in [(base + Vec2::new(1.0, 0.5) * w, Vec2::new(w, 0.5 * w)), (base + Vec2::new(0.5, 2.0) * w, Vec2::new(0.5 * w, w))] {
                    let (r0, r1) = ((c - h).max(ilo), (c + h).min(ihi));
                    if r1.x - r0.x < 0.02 || r1.y - r0.y < 0.02 {
                        continue;
                    }
                    id += 1;
                    if rnd(p.seed, id) < p.ruin * 0.2 {
                        continue;
                    }
                    let cc = (r0 + r1) * 0.5;
                    let hh = (r1 - r0) * 0.5;
                    m.tone = 0.38 + 0.2 * rnd(p.seed, 5000 + id);
                    m.bx(Vec3::new(cc.x, y, cc.y), Vec3::new(hh.x - 0.005, 0.014, hh.y - 0.005), Quat::IDENTITY, 0.003);
                }
            }
        }
    }
    // soldier-course border
    m.tone = 0.44;
    for (a, b) in [(Vec2::new(lo.x, lo.z), Vec2::new(hi.x, lo.z)), (Vec2::new(hi.x, lo.z), Vec2::new(hi.x, hi.z)), (Vec2::new(hi.x, hi.z), Vec2::new(lo.x, hi.z)), (Vec2::new(lo.x, hi.z), Vec2::new(lo.x, lo.z))] {
        let len = a.distance(b);
        let d = (b - a) / len.max(1e-3);
        let inward = Vec2::new(-d.y, d.x);
        let n = ((len / w).floor() as usize).max(1);
        let r = Quat::from_rotation_y(d.x.atan2(d.y));
        for i in 0..n {
            let c = a + d * ((i as f32 + 0.5) * len / n as f32) + inward * w;
            m.bx(Vec3::new(c.x, y, c.y), Vec3::new(w - 0.005, 0.014, len / n as f32 * 0.5 - 0.005), r, 0.003);
        }
    }
    m.tone = 0.5;
}

/// Ledger-stone floor: flagstones with inscribed grave slabs set into them in rows.
pub fn ledger_floor(p: &Piece, m: &mut Mb) {
    super::pieces5::floor_tiles(p, m, false);
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let (la, sa, ll, sl) = floor_axes(lo, hi);
    let o = Vec3::new(lo.x, lo.y, lo.z);
    let (sw, sln) = (0.95, 1.9);
    let rows = ((sl - 0.6) / (sw + 0.5)).floor().max(1.0) as usize;
    let cols = ((ll - 0.6) / (sln + 0.9)).floor().max(1.0) as usize;
    let mut id = 0u32;
    for r in 0..rows {
        for c in 0..cols {
            id += 1;
            if rnd(p.seed, id) < 0.35 {
                continue;
            }
            let ctr = o + sa * (0.3 + (r as f32 + 0.5) * (sl - 0.6) / rows as f32) + la * (0.3 + (c as f32 + 0.5) * (ll - 0.6) / cols as f32) + Y * 0.03;
            let rot = yaw_to(la);
            m.layer = if rnd(p.seed, 100 + id) < 0.5 { BASALT } else { MARBLE };
            m.tone = 0.4 + 0.15 * rnd(p.seed, 200 + id);
            m.bx(ctr, Vec3::new(sw * 0.5, 0.012, sln * 0.5), rot, 0.008);
            // carved border, a cross and lines of an epitaph
            m.ao = 0.35;
            m.bx(ctr + Y * 0.013 + la * (sln * 0.28), Vec3::new(0.04, 0.002, 0.28), rot, 0.0);
            m.bx(ctr + Y * 0.013 + la * (sln * 0.33), Vec3::new(0.18, 0.002, 0.04), rot, 0.0);
            for k in 0..5 {
                let w = 0.32 - 0.06 * rnd(p.seed, 300 + id * 7 + k);
                m.bx(ctr + Y * 0.013 - la * (0.05 + 0.13 * k as f32), Vec3::new(w, 0.002, 0.016), rot, 0.0);
            }
            for side in [-1.0f32, 1.0] {
                m.bx(ctr + Y * 0.013 + sa * (side * (sw * 0.5 - 0.06)), Vec3::new(0.008, 0.002, sln * 0.5 - 0.06), rot, 0.0);
                m.bx(ctr + Y * 0.013 + la * (side * (sln * 0.5 - 0.06)), Vec3::new(sw * 0.5 - 0.06, 0.002, 0.008), rot, 0.0);
            }
            m.ao = 1.0;
        }
    }
    m.tone = 0.5;
}

/// Floor medallion: an inlaid compass rose of coloured stone, rings and a sixteen-point star.
pub fn floor_medallion(p: &Piece, m: &mut Mb) {
    let q = p.pts[0] + Y * 0.004;
    let s = p.scale;
    let r = 1.6 * s;
    let (a, b) = (p.layer(), if p.layer() == MARBLE { BASALT } else { MARBLE });
    let ring = |m: &mut Mb, y: f32, r0: f32, r1: f32, l: u32| {
        m.layer = l;
        m.lathe(q + Y * y, Quat::IDENTITY, &[[r0, 0.0], [r1, 0.0], [r1, 0.012], [r0, 0.012]], 48);
    };
    m.layer = b;
    m.lathe(q, Quat::IDENTITY, &[[0.0, 0.0], [r, 0.0], [r, 0.012], [0.0, 0.012]], 48);
    ring(m, 0.002, r * 0.86, r * 0.95, a);
    ring(m, 0.002, r * 0.55, r * 0.6, LIME);
    for i in 0..16 {
        let ang = i as f32 / 16.0 * TAU + p.yaw;
        let long = i % 2 == 0;
        let tip = if long { r * 0.84 } else { r * 0.6 };
        let half = if long { r * 0.12 } else { r * 0.08 };
        let d = Vec3::new(ang.cos(), 0.0, ang.sin());
        let sd = Vec3::new(-d.z, 0.0, d.x);
        let tri = [Vec2::new(-half, 0.0), Vec2::new(half, 0.0), Vec2::new(0.0, tip)];
        m.layer = if long { a } else { LIME };
        m.tone = if i % 4 == 0 { 0.62 } else { 0.48 };
        m.prism(&tri, q + Y * 0.004, sd, d, Y, 0.0, 0.012);
    }
    m.tone = 0.5;
    ring(m, 0.006, 0.0, r * 0.12, BRONZE);
    // tick marks round the outer band
    m.layer = b;
    for i in 0..64 {
        let ang = i as f32 / 64.0 * TAU;
        let d = Vec3::new(ang.cos(), 0.0, ang.sin());
        m.bx(q + d * (r * 0.905) + Y * 0.013, Vec3::new(0.006, 0.003, r * 0.03), yaw_to(d), 0.0);
    }
}

/// Rusticated base: two courses of heavy chamfered blocks with deep joints round the foot of
/// a wall, capped by a moulded string; click the outside of a wall at its foot.
pub fn rusticated_base(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    m.layer = p.layer();
    let mut id = 0u32;
    for sg in segs(&p.pts, p.closed) {
        let rot = yaw_to(sg.o);
        for course in 0..2 {
            let y0 = course as f32 * 0.5;
            let mut x = if course == 1 { -0.45 } else { 0.0 };
            while x < sg.len {
                id += 1;
                let len = if (id % 2) == 0 { 1.15 } else { 0.85 };
                let (a, b) = (x.max(0.0), (x + len).min(sg.len));
                x += len;
                if b - a < 0.1 {
                    continue;
                }
                m.tone = 0.4 + 0.15 * rnd(p.seed, id);
                let c = sg.a + sg.d * ((a + b) * 0.5) + sg.o * 0.09 + Y * (y0 + 0.25);
                m.bx(c, Vec3::new((b - a) * 0.5 - 0.02, 0.23, 0.09), rot, 0.07);
            }
        }
    }
    m.tone = 0.5;
    let o = outs(&p.pts, p.closed);
    let cap: Vec<Vec3> = p.pts.iter().map(|q| *q + Y * 1.0).collect();
    m.sweep(&cap, &o, &[[0.0, 0.0], [0.2, 0.0], [0.22, 0.04], [0.16, 0.1], [0.0, 0.12]], p.closed, false, true);
}

/// Parapet statues: a row of statues on little plinths along a wall top or terrace edge,
/// hooded figures and knights in turn; drag along the top.
pub fn parapet_statues(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let n = ((g.len / (3.0 * s)).floor() as usize).max(1);
    let yaw = g.o.x.atan2(g.o.z);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let q = a.lerp(b, t);
        if p.ruin > 0.3 && rnd(p.seed, i as u32) < p.ruin * 0.4 {
            m.layer = p.layer();
            m.bx(q + Y * (0.25 * s), Vec3::new(0.32, 0.25, 0.32) * s, Quat::from_rotation_y(yaw), 0.02);
            continue;
        }
        m.layer = p.layer();
        m.bx(q + Y * (0.25 * s), Vec3::new(0.34, 0.25, 0.34) * s, Quat::from_rotation_y(yaw), 0.02);
        m.bx(q + Y * (0.53 * s), Vec3::new(0.38, 0.03, 0.38) * s, Quat::from_rotation_y(yaw), 0.01);
        let mut st = sub(p, if i % 2 == 0 { "Hooded Statue" } else { "Knight Statue" }, vec![q + Y * (0.56 * s)], 0.85 * s, 50 + i as u32);
        st.yaw = yaw;
        st.mat = p.mat;
        if i % 2 == 0 {
            super::pieces2::statue(&st, m);
        } else {
            st.pts = vec![q + Y * (0.56 * s - 0.78 * 0.85 * s)];
            super::pieces11::knight_statue(&st, m);
        }
    }
}

/// Baldachin: a stone canopy on four marble columns over an altar, tomb or throne: pointed
/// arches on each face under crocketed gables, corner pinnacles, a spirelet and finial.
pub fn baldachin(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let hw = 1.4 * s;
    let ch = 2.9 * s;
    let stone = p.layer();
    let shaft = if stone == MARBLE { LIME } else { MARBLE };
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = q + rot * Vec3::new(sx * hw, 0.0, sz * hw);
            m.layer = stone;
            m.bx(c + Y * (0.12 * s), Vec3::new(0.22, 0.12, 0.22) * s, rot, 0.02);
            m.layer = shaft;
            m.lathe(c + Y * (0.24 * s), Quat::IDENTITY, &[[0.14 * s, 0.0], [0.11 * s, 0.08 * s], [0.09 * s, 0.12 * s], [0.085 * s, ch - 0.5 * s], [0.1 * s, ch - 0.42 * s], [0.17 * s, ch - 0.26 * s], [0.0, ch - 0.24 * s]], 12);
            m.layer = stone;
            m.bx(c + Y * (ch + 0.06 * s), Vec3::new(0.2, 0.06, 0.2) * s, rot, 0.01);
        }
    }
    // the canopy: an arch ring and a gable on each face
    let top = ch + 0.12 * s;
    let rise = hw * 1.1;
    let gable_top = top + rise + 0.9 * s;
    m.layer = stone;
    for k in 0..4 {
        let r = rot * Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        let (ax, az) = (r * Vec3::X, r * Vec3::Z);
        let face = q + az * hw;
        let o = face - ax * hw + Y * top;
        let span = 2.0 * hw;
        let rt = 0.24 * s;
        for j in 0..12 {
            let (t0, t1) = (j as f32 / 12.0, (j + 1) as f32 / 12.0);
            let inner = |t: f32| Vec2::new(t * span, rise * pointed(t) - rise);
            let outer = |t: f32| Vec2::new(t * span, (rise + rt) * pointed(t) - rise);
            let poly = [inner(t0), inner(t1), outer(t1) + Vec2::Y * rt, outer(t0) + Vec2::Y * rt];
            m.tone = 0.44 + 0.1 * rnd(p.seed, (k * 20 + j) as u32);
            m.prism(&poly, o + Y * rise, ax, Y, az, -0.18 * s, 0.1 * s);
        }
        m.tone = 0.5;
        // spandrels and the gable above them
        let gab = [Vec2::new(-0.1 * s, rise * 0.15), Vec2::new(span + 0.1 * s, rise * 0.15), Vec2::new(span * 0.5, gable_top - top)];
        m.prism(&gab, o, ax, Y, az, -0.2 * s, -0.04 * s);
        let n_c = 4;
        for side in [-1.0f32, 1.0] {
            let e0 = o + ax * (if side < 0.0 { -0.1 * s } else { span + 0.1 * s }) + Y * (rise * 0.15) + az * 0.0;
            let e1 = o + ax * (span * 0.5) + Y * (gable_top - top);
            for c in 1..n_c {
                let pt = e0.lerp(e1, c as f32 / n_c as f32) - az * (0.1 * s);
                m.lathe(pt, Quat::from_rotation_arc(Y, (az * 0.4 + Y).normalize()), &[[0.0, 0.0], [0.05 * s, 0.02 * s], [0.06 * s, 0.07 * s], [0.0, 0.14 * s]], 6);
            }
        }
        super::pieces2::finial(&sub(p, "Finial", vec![o + ax * (span * 0.5) + Y * (gable_top - top) - az * (0.12 * s)], 0.45 * s, 60 + k as u32), m);
        m.layer = stone;
    }
    // vault plate under the canopy, the spirelet and the corner pinnacles
    m.bx(q + Y * (top + 0.05 * s), Vec3::new(hw, 0.05 * s, hw), rot, 0.01);
    m.frustum(q + Y * (top + 0.1 * s), rot, Vec2::splat(hw * 0.98), Vec2::splat(0.04 * s), gable_top - top + 1.5 * s);
    super::pieces2::finial(&sub(p, "Finial", vec![q + Y * (gable_top + 1.55 * s)], 0.6 * s, 70), m);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = q + rot * Vec3::new(sx * hw, 0.0, sz * hw) + Y * (top + 0.1 * s);
            super::pieces2::pinnacle(&sub(p, "Pinnacle", vec![c], 0.55 * s, 80 + (sx > 0.0) as u32 * 2 + (sz > 0.0) as u32), m);
        }
    }
}

/// Armorial panel: a great carved coat of arms over a gate or door: a framed panel, the
/// shield under a crown, scrolling mantling either side, a motto ribbon beneath.
pub fn armorial_panel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let face = Quat::from_rotation_arc(Y, n);
    m.layer = p.layer();
    m.bx(q + n * 0.06, Vec3::new(1.0 * s, 1.25 * s, 0.06), rot, 0.01);
    for (dx, dy, hx, hy) in [(0.0f32, 1.22f32, 1.06f32, 0.06f32), (0.0, -1.22, 1.06, 0.06), (-1.0, 0.0, 0.06, 1.28), (1.0, 0.0, 0.06, 1.28)] {
        m.bx(q + n * 0.12 + u * (dx * s) + Y * (dy * s), Vec3::new(hx * s, hy * s, 0.06), rot, 0.015);
    }
    // the shield
    let mut sh = sub(p, "Heraldic Shield", vec![q + n * 0.13 + Y * (-0.05 * s)], 0.62 * s, 3);
    sh.nrm = n;
    super::pieces3::shield(&sh, m);
    m.layer = p.layer();
    // a crown over it
    let cc = q + n * 0.16 + Y * (0.78 * s);
    m.torus(cc, face * Quat::from_rotation_x(FRAC_PI_2), 0.28 * s, 0.035 * s, 0.0, PI, 14, 5);
    m.bx(cc, Vec3::new(0.3 * s, 0.05 * s, 0.05), rot, 0.01);
    for k in 0..5 {
        let x = (k as f32 / 4.0 - 0.5) * 0.52 * s;
        let h = if k % 2 == 0 { 0.2 } else { 0.13 } * s;
        m.lathe(cc + u * x + Y * (0.04 * s), Quat::IDENTITY, &[[0.03 * s, 0.0], [0.02 * s, h * 0.7], [0.04 * s, h * 0.85], [0.0, h]], 6);
    }
    // mantling: scrolls down both sides
    for side in [-1.0f32, 1.0] {
        for k in 0..3 {
            let c = q + n * 0.15 + u * (side * (0.62 + 0.06 * k as f32) * s) + Y * ((0.45 - 0.42 * k as f32) * s);
            m.torus(c, face, (0.17 - 0.03 * k as f32) * s, 0.035 * s, 0.0, TAU * 0.75, 14, 4);
        }
    }
    // motto ribbon
    let rb: Vec<Vec3> = (0..=8).map(|i| {
        let t = i as f32 / 8.0;
        q + n * 0.16 + u * ((t - 0.5) * 1.5 * s) + Y * ((-0.95 + 0.08 * ((t - 0.5) * 2.0).powi(2)) * s)
    }).collect();
    for w in rb.windows(2) {
        m.beam(w[0], w[1], 0.03, 0.16 * s, 0.004);
    }
    m.ao = 0.4;
    for k in 0..6 {
        let x = (k as f32 / 5.0 - 0.5) * 1.0 * s;
        m.bx(q + n * 0.18 + u * x + Y * (-0.93 * s), Vec3::new(0.06 * s, 0.025 * s, 0.004), rot, 0.0);
    }
    m.ao = 1.0;
}

/// Canopied niche: a statue on a corbel against the wall under a gothic canopy (a little
/// vaulted hood with gables and pinnacles), a dark recess behind.
pub fn canopied_niche(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    m.layer = p.layer();
    // corbel
    m.lathe(q + n * (0.3 * s) - Y * (0.45 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.08 * s, 0.05 * s], [0.24 * s, 0.3 * s], [0.34 * s, 0.4 * s], [0.34 * s, 0.45 * s], [0.0, 0.45 * s]], 8);
    m.ao = 0.3;
    m.bx(q + n * 0.01 + Y * (1.0 * s), Vec3::new(0.38 * s, 1.0 * s, 0.01), rot, 0.0);
    m.ao = 1.0;
    let mut st = sub(p, "Hooded Statue", vec![q + n * (0.3 * s)], 0.62 * s, 7);
    st.yaw = n.x.atan2(n.z);
    st.mat = p.mat;
    super::pieces2::statue(&st, m);
    m.layer = p.layer();
    // canopy: a projecting hood on two thin shafts with gables front and sides
    let ct = q + Y * (2.05 * s);
    for side in [-1.0f32, 1.0] {
        m.tube(q + n * (0.55 * s) + u * (side * 0.36 * s), ct + n * (0.55 * s) + u * (side * 0.36 * s), 0.025 * s, 6);
    }
    m.bx(ct + n * (0.3 * s) + Y * (0.08 * s), Vec3::new(0.42 * s, 0.08 * s, 0.3 * s), rot, 0.01);
    let gab = [Vec2::new(-0.42 * s, 0.0), Vec2::new(0.42 * s, 0.0), Vec2::new(0.0, 0.6 * s)];
    m.prism(&gab, ct + Y * (0.16 * s), u, Y, n, 0.52 * s, 0.6 * s);
    for side in [-1.0f32, 1.0] {
        let sg = [Vec2::new(0.0, 0.0), Vec2::new(0.6 * s, 0.0), Vec2::new(0.3 * s, 0.45 * s)];
        m.prism(&sg, ct + Y * (0.16 * s) + u * (side * 0.42 * s), n, Y, u * side, -0.04 * s, 0.02 * s);
        super::pieces2::pinnacle(&sub(p, "Pinnacle", vec![ct + Y * (0.16 * s) + u * (side * 0.42 * s) + n * (0.6 * s)], 0.35 * s, 20 + (side > 0.0) as u32), m);
    }
    m.frustum(ct + Y * (0.16 * s) + n * (0.3 * s), rot, Vec2::new(0.3, 0.22) * s, Vec2::splat(0.02 * s), 1.0 * s);
    super::pieces2::finial(&sub(p, "Finial", vec![ct + Y * (0.76 * s) + n * (0.56 * s)], 0.35 * s, 30), m);
}

/// Juliet balcony: a stone slab on two corbels under a window, a wrought-iron railing of
/// scrolls round its three open sides.
pub fn juliet_balcony(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let (hw, d) = (0.9 * s, 0.55 * s);
    m.layer = ASHLAR;
    m.bx(q + n * (d * 0.5) + Y * 0.07, Vec3::new(hw + 0.08, 0.07, d * 0.5 + 0.04), rot, 0.02);
    for side in [-1.0f32, 1.0] {
        m.lathe(q + n * (0.22 * s) + u * (side * (hw - 0.15)) - Y * (0.42 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.06 * s, 0.05 * s], [0.18 * s, 0.32 * s], [0.2 * s, 0.42 * s], [0.0, 0.42 * s]], 8);
    }
    m.layer = p.layer();
    let h = 0.95 * s;
    let corners = [q + u * hw + Y * 0.14, q + u * hw + n * d + Y * 0.14, q - u * hw + n * d + Y * 0.14, q - u * hw + Y * 0.14];
    for w in corners.windows(2) {
        let (a, b) = (w[0], w[1]);
        m.beam(a + Y * h, b + Y * h, 0.035, 0.035, 0.0);
        m.beam(a + Y * 0.08, b + Y * 0.08, 0.025, 0.025, 0.0);
        let len = a.distance(b);
        let dir = (b - a) / len.max(1e-3);
        let out = dir.cross(Y).normalize_or(n);
        let ring = Quat::from_rotation_arc(Y, out);
        let nb = ((len / (0.11 * s)).floor() as usize).max(2);
        for k in 0..=nb {
            let c = a + dir * (len * k as f32 / nb as f32);
            m.tube(c + Y * 0.08, c + Y * h, 0.009 * s, 4);
        }
        let ns = ((len / (0.3 * s)).floor() as usize).max(1);
        for k in 0..ns {
            let c = a + dir * (len * (k as f32 + 0.5) / ns as f32);
            m.torus(c + Y * (h - 0.12 * s), ring, 0.09 * s, 0.009 * s, 0.0, TAU, 14, 3);
            m.torus(c + Y * (0.3 * s), ring, 0.11 * s, 0.009 * s, 0.0, TAU, 14, 3);
        }
    }
    for c in &corners[1..3] {
        m.lathe(*c + Y * h, Quat::IDENTITY, &[[0.03 * s, 0.0], [0.05 * s, 0.05 * s], [0.0, 0.12 * s]], 8);
    }
}

/// Wall fountain: a carved lion mask spouting into a half-round basin on a pedestal, moss
/// in the basin, a little hood over the mask.
pub fn wall_fountain(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let face = Quat::from_rotation_arc(Y, n);
    m.layer = p.layer();
    // back plate with a round-arched head
    m.bx(q + n * 0.04 + Y * (1.2 * s), Vec3::new(0.62 * s, 1.2 * s, 0.04), rot, 0.01);
    m.torus(q + n * 0.08 + Y * (2.4 * s), face, 0.62 * s, 0.06 * s, 0.0, PI, 16, 5);
    // basin: a half bowl against the wall on a pedestal
    m.lathe(q + n * (0.12 * s), Quat::IDENTITY, &[[0.22 * s, 0.0], [0.14 * s, 0.1 * s], [0.12 * s, 0.6 * s], [0.0, 0.62 * s]], 10);
    let bc = q + Y * (0.62 * s);
    let seg = 12;
    for i in 0..seg {
        let (a0, a1) = (PI * i as f32 / seg as f32, PI * (i + 1) as f32 / seg as f32);
        let d0 = u * a0.cos() + n * a0.sin();
        let d1 = u * a1.cos() + n * a1.sin();
        let r0 = 0.62 * s;
        let mid = (d0 + d1).normalize_or(n);
        m.tone = 0.46 + 0.08 * rnd(p.seed, i as u32);
        m.bx(bc + mid * (r0 - 0.05 * s) + Y * (0.16 * s), Vec3::new(0.05 * s, 0.16 * s, r0 * (a1 - a0) * 0.55), yaw_to(mid.cross(Y)), 0.01);
    }
    m.tone = 0.5;
    m.bx(bc + n * (0.3 * s) + Y * (0.02 * s), Vec3::new(0.58 * s, 0.03 * s, 0.3 * s), rot, 0.01);
    m.layer = MOSSY;
    m.ao = 0.4;
    m.bx(bc + n * (0.3 * s) + Y * (0.22 * s), Vec3::new(0.52 * s, 0.01, 0.26 * s), rot, 0.0);
    m.ao = 1.0;
    // the lion mask: a face disc, a mane of knobs, a muzzle and the spout
    m.layer = p.layer();
    let mc = q + n * 0.09 + Y * (1.45 * s);
    m.lathe(mc, face, &[[0.24 * s, 0.0], [0.22 * s, 0.06 * s], [0.12 * s, 0.12 * s], [0.0, 0.14 * s]], 16);
    for k in 0..14 {
        let a = k as f32 / 14.0 * TAU;
        let d = u * a.cos() + Y * a.sin();
        m.lathe(mc + d * (0.27 * s), face, &[[0.07 * s, 0.0], [0.05 * s, 0.06 * s], [0.0, 0.08 * s]], 6);
    }
    m.lathe(mc + n * (0.1 * s) - Y * (0.05 * s), face, &[[0.08 * s, 0.0], [0.06 * s, 0.07 * s], [0.0, 0.09 * s]], 8);
    m.ao = 0.2;
    for side in [-1.0f32, 1.0] {
        m.bx(mc + n * (0.13 * s) + u * (side * 0.08 * s) + Y * (0.06 * s), Vec3::new(0.035 * s, 0.02 * s, 0.01), rot, 0.0);
    }
    m.ao = 1.0;
    m.layer = BRONZE;
    m.tube(mc + n * (0.12 * s) - Y * (0.12 * s), mc + n * (0.3 * s) - Y * (0.14 * s), 0.025 * s, 8);
}
