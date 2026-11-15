//! Architecture piece generators, part 34: classical and gothic finish. Pediments and label
//! moulds over openings, pierced gothic parapets, oculus windows, fan vaults, a domed temple
//! rotunda and a ring of standing stones.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// A fluted rosette boss facing `n`.
fn rosette(m: &mut Mb, c: Vec3, n: Vec3, r: f32) {
    m.lathe_s(c, Quat::from_rotation_arc(Y, n), Vec3::ONE, &[[r, 0.0], [r * 0.92, r * 0.2], [r * 0.55, r * 0.38], [r * 0.12, r * 0.46], [0.0, r * 0.47]], 20, (10, 0.22));
}

/// Pediment over a door or window: scrolled consoles at the jambs carry a moulded shelf and a
/// triangular pediment (segmental on odd seeds) with a fluted rosette in the tympanum and
/// acroteria at the apex and ends. Ruined, half the raking cornice and an acroterion are gone.
pub fn pediment(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, _) = super::pieces2::op_frame(p);
    let at = |x: f32, y: f32, z: f32| lo + u * x + Y * y + n * z;
    let rot = yaw_to(n);
    m.layer = p.layer();
    let k = (wid / 1.2).clamp(0.7, 1.8);
    let (cx, half, y0) = (wid * 0.5, wid * 0.5 + 0.3 * k, hgt + 0.04);
    let broken = p.ruin > 0.5;
    // consoles: tapered brackets, a scroll at the foot and a bigger one at the head
    let axis = Quat::from_rotation_arc(Y, u);
    for x in [-0.15 * k, wid + 0.15 * k] {
        m.prism(&[Vec2::new(0.0, -0.55 * k), Vec2::new(0.07 * k, -0.55 * k), Vec2::new(0.2 * k, -0.08 * k), Vec2::new(0.2 * k, 0.0), Vec2::new(0.0, 0.0)], at(x, y0, 0.0), n, Y, -u, -0.07 * k, 0.07 * k);
        m.torus(at(x, y0 - 0.5 * k, 0.09 * k), axis, 0.05 * k, 0.022 * k, 0.0, TAU, 12, 5);
        m.torus(at(x, y0 - 0.1 * k, 0.17 * k), axis, 0.075 * k, 0.028 * k, 0.0, TAU, 14, 5);
    }
    let shelf = [[0.0, 0.0], [0.2 * k, 0.0], [0.23 * k, 0.04 * k], [0.26 * k, 0.1 * k], [0.27 * k, 0.16 * k], [0.27 * k, 0.2 * k], [0.0, 0.22 * k]];
    m.sweep(&[at(cx - half, y0, 0.0), at(cx + half, y0, 0.0)], &[n], &shelf, false, false, true);
    // the top edge, left to right: a triangle, or a segment of a circle
    let yb = y0 + 0.22 * k;
    let seg = p.seed % 2 == 1;
    let rise = half * if seg { 0.36 } else { 0.32 };
    let edge: Vec<Vec2> = if seg {
        let rad = (half * half + rise * rise) / (2.0 * rise);
        (0..=12)
            .map(|i| {
                let x = -half + 2.0 * half * i as f32 / 12.0;
                Vec2::new(x, rise - rad + (rad * rad - x * x).max(0.0).sqrt())
            })
            .collect()
    } else {
        vec![Vec2::new(-half, 0.0), Vec2::new(0.0, rise), Vec2::new(half, 0.0)]
    };
    // the tympanum, set in behind the cornices
    let shrink = (half - 0.14 * k) / half;
    let mut tym = vec![Vec2::new(-half + 0.14 * k, 0.0), Vec2::new(half - 0.14 * k, 0.0)];
    tym.extend(edge.iter().rev().skip(1).take(edge.len() - 2).map(|e| Vec2::new(e.x * shrink, (e.y - 0.07 * k).max(0.02))));
    m.prism(&tym, at(cx, yb, 0.0), u, Y, n, 0.0, 0.06 * k);
    let rake = [[0.0, 0.0], [0.17 * k, 0.0], [0.2 * k, 0.05 * k], [0.22 * k, 0.11 * k], [0.0, 0.16 * k]];
    let path: Vec<Vec3> = edge.iter().map(|e| at(cx + e.x, yb + e.y, 0.0)).collect();
    let keep = if broken { path.len() / 2 + 1 } else { path.len() };
    m.sweep(&path[..keep], &vec![n; keep - 1], &rake, false, false, true);
    rosette(m, at(cx, yb + rise * 0.36, 0.06 * k), n, (rise * 0.28).min(0.17 * k));
    if !broken {
        let apex = at(cx, yb + rise + 0.14 * k, 0.1 * k);
        m.bx(apex + Y * (0.05 * k), Vec3::new(0.09 * k, 0.05 * k, 0.09 * k), rot, 0.01);
        m.lathe(apex + Y * (0.1 * k), Quat::IDENTITY, &[[0.07 * k, 0.0], [0.09 * k, 0.08 * k], [0.05 * k, 0.16 * k], [0.065 * k, 0.21 * k], [0.0, 0.32 * k]], 8);
    }
    for (i, x) in [cx - half + 0.12 * k, cx + half - 0.12 * k].into_iter().enumerate() {
        if broken && i == 1 {
            continue;
        }
        let b = at(x, yb + 0.15 * k, 0.12 * k);
        m.bx(b + Y * (0.06 * k), Vec3::new(0.09 * k, 0.06 * k, 0.09 * k), rot, 0.01);
        m.lathe(b + Y * (0.12 * k), Quat::IDENTITY, &[[0.05 * k, 0.0], [0.08 * k, 0.06 * k], [0.035 * k, 0.13 * k], [0.0, 0.19 * k]], 8);
    }
}

/// Label (hood) mould over a door or window: a projecting drip moulding across the head that
/// returns down the jambs and ends in carved label stops (rosettes, leaf knots on odd seeds).
/// Ruined, one return and its stop have broken away.
pub fn hood_mould(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, _) = super::pieces2::op_frame(p);
    let at = |x: f32, y: f32, z: f32| lo + u * x + Y * y + n * z;
    let rot = yaw_to(n);
    m.layer = p.layer();
    let (ov, yt) = (0.16, hgt + 0.14);
    let drop = (hgt * 0.22).clamp(0.3, 0.7);
    let broken = p.ruin > 0.5;
    let prof = [[0.0, 0.0], [0.05, 0.0], [0.09, 0.03], [0.1, 0.07], [0.07, 0.11], [0.0, 0.13]];
    let x1 = if broken { wid * 0.75 } else { wid + ov + 0.13 };
    m.sweep(&[at(-ov - 0.13, yt, 0.0), at(x1, yt, 0.0)], &[n], &prof, false, false, true);
    for (i, x) in [-ov - 0.065, wid + ov + 0.065].into_iter().enumerate() {
        if broken && i == 1 {
            continue;
        }
        m.bx(at(x, yt - drop * 0.5 + 0.02, 0.05), Vec3::new(0.065, drop * 0.5, 0.05), rot, 0.02);
        let b = at(x, yt - drop - 0.07, 0.06);
        m.bx(b, Vec3::new(0.085, 0.085, 0.06), rot, 0.015);
        if p.seed % 2 == 0 {
            rosette(m, b + n * 0.06, n, 0.07);
        } else {
            m.lathe_s(b + n * 0.06, Quat::from_rotation_arc(Y, n), Vec3::ONE, &[[0.075, 0.0], [0.08, 0.03], [0.05, 0.07], [0.0, 0.085]], 12, (6, 0.35));
        }
    }
}

/// Pierced gothic parapet: a base rail and coping carried on posts, every bay between them
/// cut through with a quatrefoil in a roundel, a slim pinnacle on each post. Ruined, bays have
/// lost their tracery, stretches of coping and some pinnacles.
pub fn pierced_parapet(p: &Piece, m: &mut Mb) {
    let t = 0.3;
    let (hb, hc, hp) = (0.18, 0.86, 0.19);
    m.layer = p.layer();
    let sg = segs(&p.pts, p.closed);
    let last = sg.len().saturating_sub(1);
    let mut id = 0u32;
    for (si, s) in sg.iter().enumerate() {
        let rot = yaw_to(s.hd);
        let off = s.o * (-t * 0.5);
        let at = |d: f32, y: f32| s.a + s.d * d + off + Y * y;
        let nb = ((s.len / 1.15).round() as usize).max(1);
        let bw = s.len / nb as f32;
        let face = Quat::from_rotation_arc(Y, s.o);
        for i in 0..=nb {
            // a closed outline's corner post comes with the next run
            if i == nb && (p.closed || si != last) {
                continue;
            }
            let d = i as f32 * bw;
            m.tone = 0.46;
            m.bx(at(d, (hc + 0.2) * 0.5), Vec3::new(hp, (hc + 0.2) * 0.5, hp), rot, 0.02);
            m.tone = 0.5;
            id += 1;
            if p.ruin > 0.4 && rnd(p.seed, 900 + id) < p.ruin * 0.5 {
                continue;
            }
            m.lathe(at(d, hc + 0.2), rot * Quat::from_rotation_y(PI * 0.25), &[[0.13, 0.0], [0.13, 0.05], [0.08, 0.08], [0.06, 0.45], [0.0, 0.6]], 4);
        }
        for i in 0..nb {
            id += 1;
            let (d0, d1) = (i as f32 * bw + hp * 0.9, (i + 1) as f32 * bw - hp * 0.9);
            if d1 <= d0 {
                continue;
            }
            let (dm, half) = ((d0 + d1) * 0.5, (d1 - d0) * 0.5);
            m.bx(at(dm, hb * 0.5), Vec3::new(t * 0.5, hb * 0.5, half), rot, 0.02);
            if !(p.ruin > 0.4 && rnd(p.seed, id) < p.ruin * 0.35) {
                m.bx(at(dm, hc + 0.06), Vec3::new(t * 0.5 + 0.03, 0.06, half + 0.02), rot, 0.025);
            }
            if p.ruin > 0.4 && rnd(p.seed, 500 + id) < p.ruin * 0.6 {
                continue;
            }
            // a roundel and four lobes, cut through the bay
            let c = at(dm, (hb + hc) * 0.5);
            let rr = ((hc - hb) * 0.5).min(half) * 0.95;
            m.torus(c, face, rr, 0.045, 0.0, TAU, 24, 4);
            for dir in [s.d, -s.d, Y, -Y] {
                m.torus(c + dir * (rr * 0.42), face, rr * 0.42, 0.032, 0.0, TAU, 16, 4);
            }
        }
    }
}

/// Oculus: a round window in a deep moulded ring with four keystones, glass behind radial
/// glazing bars and two rings. Ruined, the glass is out and a keystone has dropped.
pub fn oculus_window(p: &Piece, m: &mut Mb) {
    let (q, n) = (p.pts[0], p.nrm);
    let s = p.scale;
    let r = 0.75 * s;
    let face = Quat::from_rotation_arc(Y, n);
    let rot = yaw_to(n);
    let broken = p.ruin > 0.5;
    m.layer = p.layer();
    // the ring stands 6 mm proud so its back never z-fights the wall face
    m.lathe(q + n * 0.006, face, &[[r + 0.26 * s, 0.0], [r + 0.24 * s, 0.05 * s], [r + 0.1 * s, 0.1 * s], [r + 0.03 * s, 0.15 * s], [r, 0.15 * s], [r, 0.0]], 40);
    m.torus(q + n * (0.06 * s), face, r + 0.17 * s, 0.065 * s, 0.0, TAU, 40, 8);
    for kk in 0..4u32 {
        if broken && kk == p.seed % 4 {
            continue;
        }
        let r2 = rot * Quat::from_rotation_z(kk as f32 * FRAC_PI_2);
        let dir = r2 * Y;
        m.frustum(q + dir * r + n * (0.1 * s + 0.01), r2, Vec2::new(0.07 * s, 0.08 * s), Vec2::new(0.11 * s, 0.08 * s), 0.32 * s);
    }
    if broken {
        m.ao = 0.1;
        m.lathe(q + n * 0.035, face, &[[r, 0.0], [0.0, 0.0]], 32);
        m.ao = 1.0;
        return;
    }
    m.layer = super::pieces6::GLASS;
    m.glow = 0.6;
    m.lathe(q + n * 0.035, face, &[[r, 0.0], [0.0, 0.0]], 32);
    m.glow = 0.0;
    m.layer = IRON;
    let c = q + n * 0.055;
    for i in 0..8 {
        let d = rot * Quat::from_rotation_z(i as f32 * PI / 4.0) * Y;
        m.tube(c + d * (r * 0.3), c + d * r, 0.016, 4);
    }
    m.torus(c, face, r * 0.3, 0.02, 0.0, TAU, 20, 4);
    m.torus(c, face, r * 0.66, 0.016, 0.0, TAU, 28, 4);
}

/// Fan vault: inverted half-cones of ribs spring from both side walls at every bay (quarter
/// fans in the corners), ringed at the top, with pendant bosses hanging between them down the
/// middle and slim wall shafts to the floor. Ruined, webs have fallen from between the ribs.
pub fn fan_vault(p: &Piece, m: &mut Mb) {
    let (o, la, sa, ll, sl) = room_axes(p);
    let web = p.layer();
    let rib_l = if web == LIME { ASHLAR } else { LIME };
    let ceil = o.y;
    let nb = ((ll / sl).round() as usize).max(1);
    let bl = ll / nb as f32;
    let rr = (sl * 0.5).min(bl * 0.5) * 0.98;
    let rise = rr.min((p.h - 2.6).max(0.8));
    let ys = ceil - 0.03 - rise;
    let floor = ceil - p.h;
    let nt = 9usize;
    let mut id = 0u32;
    for side in 0..2 {
        let (wall, inward) = if side == 0 { (o, sa) } else { (o + sa * sl, -sa) };
        for i in 0..=nb {
            id += 1;
            let sp = wall + la * (bl * i as f32);
            let (f0, f1, nf) = if i == 0 {
                (0.0, FRAC_PI_2, 6)
            } else if i == nb {
                (FRAC_PI_2, PI, 6)
            } else {
                (0.0, PI, 12)
            };
            // the fan's surface: up its curve (th, vertical at the springer, level at the top)
            // and round it (ph); normals face down into the room
            let pt = |th: f32, ph: f32| -> (Vec3, Vec3) {
                let d = la * ph.cos() + inward * ph.sin();
                let pos = Vec3::new(sp.x, ys + rise * th.sin(), sp.z) + d * (rr * (1.0 - th.cos()));
                (pos, (d * (rise * th.cos()) - Y * (rr * th.sin())).normalize_or(-Y))
            };
            let ang = |fi: usize| f0 + (f1 - f0) * fi as f32 / nf as f32;
            let tha = |ti: usize| FRAC_PI_2 * ti as f32 / nt as f32;
            if !(p.ruin > 0.5 && rnd(p.seed, id) < p.ruin * 0.5) {
                m.layer = web;
                for ti in 0..nt {
                    for fi in 0..nf {
                        let ((p00, n00), (p01, n01), (p11, n11), (p10, n10)) = (pt(tha(ti), ang(fi)), pt(tha(ti), ang(fi + 1)), pt(tha(ti + 1), ang(fi + 1)), pt(tha(ti + 1), ang(fi)));
                        m.tone = 0.47 + 0.06 * rnd(p.seed, (ti * 31 + fi) as u32 + id * 977);
                        let (a, b, c, d) = (m.v(p00, n00), m.v(p01, n01), m.v(p11, n11), m.v(p10, n10));
                        m.quad(a, b, c, d);
                    }
                }
                m.tone = 0.5;
            }
            m.layer = rib_l;
            for fi in (0..=nf).step_by(2) {
                let rib: Vec<Vec3> = (0..=nt).map(|ti| { let (q, nn) = pt(tha(ti), ang(fi)); q + nn * 0.025 }).collect();
                m.pipe(&rib, 0.035, 4);
            }
            for th in [FRAC_PI_2 * 0.999, 0.75] {
                let ring: Vec<Vec3> = (0..=nf * 2).map(|j| { let (q, nn) = pt(th, f0 + (f1 - f0) * j as f32 / (nf * 2) as f32); q + nn * 0.025 }).collect();
                m.pipe(&ring, 0.04, 4);
            }
            // the wall shaft under the springer
            let along = if i == 0 { 0.11 } else if i == nb { -0.11 } else { 0.0 };
            let foot = Vec3::new(sp.x, floor, sp.z) + inward * 0.11 + la * along;
            m.lathe(foot, Quat::IDENTITY, &[[0.0, 0.0], [0.15, 0.0], [0.15, 0.12], [0.1, 0.18], [0.0, 0.18]], 10);
            m.tube(foot + Y * 0.18, Vec3::new(foot.x, ys - 0.12, foot.z), 0.075, 8);
            m.lathe(Vec3::new(foot.x, ys - 0.14, foot.z), Quat::IDENTITY, &[[0.0, 0.0], [0.09, 0.0], [0.16, 0.1], [0.16, 0.16], [0.0, 0.16]], 10);
        }
    }
    // pendant bosses between the fans down the middle
    m.layer = rib_l;
    for i in 0..nb {
        let c = o + la * (bl * (i as f32 + 0.5)) + sa * (sl * 0.5);
        m.lathe(Vec3::new(c.x, ceil - 0.02, c.z), Quat::from_rotation_x(PI), &[[0.3, 0.0], [0.22, 0.12], [0.1, 0.4], [0.16, 0.55], [0.07, 0.72], [0.1, 0.8], [0.0, 0.95]], 12);
    }
    // a plain web under the ceiling between the fans
    m.layer = web;
    let yw = Y * (ceil - 0.015 - o.y);
    m.poly(&[o + yw, o + la * ll + yw, o + la * ll + sa * sl + yw, o + sa * sl + yw], -Y);
}

/// The temple rotunda's columns: (base on the top step, height); ruined ones are broken off.
pub fn rotunda_columns(p: &Piece) -> Vec<(Vec3, f32)> {
    let (q, s) = (p.pts[0], p.scale);
    let rot = Quat::from_rotation_y(p.yaw);
    (0..10u32)
        .map(|i| {
            let a = i as f32 / 10.0 * TAU;
            let c = q + rot * Vec3::new(a.cos(), 0.0, a.sin()) * (3.0 * s) + Y * (0.54 * s);
            let h = if p.ruin > 0.5 && rnd(p.seed, 40 + i) < 0.4 { 3.4 * s * (0.2 + 0.45 * rnd(p.seed, 60 + i)) } else { 3.4 * s };
            (c, h)
        })
        .collect()
}

/// Temple rotunda: a round tholos on three circular steps, ten fluted columns under a moulded
/// entablature, a gilded ribbed dome (ringed inside) crowned by a lantern, and an altar with a
/// flame in the middle. Ruined, only the colonnade stands: columns broken off with their drums
/// on the grass, entablature blocks fallen, the flame out.
pub fn temple_rotunda(p: &Piece, m: &mut Mb) {
    let (q, s) = (p.pts[0], p.scale);
    let rot = Quat::from_rotation_y(p.yaw);
    let st = p.layer();
    let (r0, step, hc) = (3.0 * s, 0.18 * s, 3.4 * s);
    let yb = 3.0 * step;
    let broken = p.ruin > 0.5;
    m.layer = st;
    m.lathe(q, rot, &[[0.0, -0.3], [r0 + 1.0 * s, -0.3], [r0 + 1.0 * s, step], [r0 + 0.65 * s, step], [r0 + 0.65 * s, 2.0 * step], [r0 + 0.3 * s, 2.0 * step], [r0 + 0.3 * s, yb], [0.0, yb]], 56);
    for (i, (c, h)) in rotunda_columns(p).into_iter().enumerate() {
        let a = i as f32 / 10.0 * TAU;
        m.tone = 0.46 + 0.08 * rnd(p.seed, i as u32);
        m.lathe(c, Quat::IDENTITY, &[[0.0, 0.0], [0.3 * s, 0.0], [0.3 * s, 0.08 * s], [0.26 * s, 0.12 * s], [0.27 * s, 0.16 * s], [0.22 * s, 0.22 * s], [0.0, 0.22 * s]], 16);
        let full = h >= hc - 1e-3;
        let sh = if full { hc - 0.58 * s } else { h - 0.22 * s };
        m.lathe_s(c + Y * (0.22 * s), Quat::IDENTITY, Vec3::ONE, &[[0.0, 0.0], [0.22 * s, 0.0], [0.215 * s, sh * 0.35], [0.19 * s, sh], [0.0, sh]], 20, (20, 0.07));
        if full {
            let top = c + Y * (0.22 * s + sh);
            m.lathe(top, Quat::IDENTITY, &[[0.0, 0.0], [0.2 * s, 0.0], [0.22 * s, 0.04 * s], [0.3 * s, 0.16 * s], [0.0, 0.16 * s]], 16);
            m.bx(top + Y * (0.26 * s), Vec3::new(0.33 * s, 0.1 * s, 0.33 * s), rot * Quat::from_rotation_y(-a), 0.01);
        } else {
            // the rest of the shaft lies in drums on the grass outside
            let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
            let side = d.cross(Y);
            for k in 0..2u32 {
                let at = q + d * (r0 + 1.4 * s + 0.75 * s * k as f32) + side * (srnd(p.seed, 70 + i as u32 * 3 + k) * 0.6 * s) + Y * (0.2 * s);
                m.lathe_s(at - side * (0.3 * s), Quat::from_rotation_arc(Y, side), Vec3::ONE, &[[0.0, 0.0], [0.2 * s, 0.0], [0.2 * s, 0.6 * s], [0.0, 0.6 * s]], 16, (20, 0.07));
            }
        }
    }
    m.tone = 0.5;
    // the altar
    let ab = q + Y * yb;
    m.lathe(ab, rot, &[[0.0, 0.0], [0.5 * s, 0.0], [0.5 * s, 0.1 * s], [0.38 * s, 0.16 * s], [0.34 * s, 0.82 * s], [0.46 * s, 0.9 * s], [0.46 * s, 1.0 * s], [0.0, 1.0 * s]], 20);
    m.layer = BRONZE;
    m.lathe(ab + Y * (1.0 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.12 * s, 0.0], [0.3 * s, 0.12 * s], [0.32 * s, 0.16 * s], [0.0, 0.1 * s]], 16);
    if broken {
        // entablature blocks fallen round the steps
        m.layer = st;
        for k in 0..4u32 {
            let a = rnd(p.seed, 80 + k) * TAU;
            let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
            m.bx(q + d * (r0 + 1.7 * s) + Y * (0.22 * s), Vec3::new(0.6 * s, 0.25 * s, 0.35 * s), Quat::from_rotation_y(rnd(p.seed, 90 + k) * TAU), 0.03);
        }
        return;
    }
    m.glow = 5.0;
    m.lathe(ab + Y * (1.12 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.14 * s, 0.06 * s], [0.1 * s, 0.22 * s], [0.0, 0.42 * s]], 8);
    m.glow = 0.0;
    m.lights.push(ab + Y * (1.6 * s));
    // the entablature
    m.layer = st;
    let ye = yb + hc;
    m.lathe(q + Y * ye, rot, &[[r0 - 0.34 * s, 0.0], [r0 + 0.32 * s, 0.0], [r0 + 0.32 * s, 0.4 * s], [r0 + 0.35 * s, 0.43 * s], [r0 + 0.35 * s, 0.74 * s], [r0 + 0.5 * s, 0.84 * s], [r0 + 0.56 * s, 0.95 * s], [r0 - 0.34 * s, 0.95 * s], [r0 - 0.34 * s, 0.0]], 56);
    // the dome: a gilded shell, its inside ringed, ribs over the columns, a lantern on top
    let yd = ye + 0.95 * s;
    let (rd, rl) = (r0 + 0.1 * s, 0.55 * s);
    let hd = rd * 0.82;
    let tmax = (rl / rd).acos();
    let shell = |r: f32, h: f32| -> Vec<[f32; 2]> {
        (0..=14)
            .map(|k| {
                let t = tmax * k as f32 / 14.0;
                [r * t.cos(), h * t.sin()]
            })
            .collect()
    };
    m.layer = BRONZE;
    m.lathe(q + Y * yd, rot, &shell(rd, hd), 56);
    m.layer = st;
    let (ri, hi) = (r0 - 0.34 * s, hd - 0.3 * s);
    let inner: Vec<[f32; 2]> = shell(ri, hi).into_iter().rev().collect();
    m.lathe(q + Y * yd, rot, &inner, 56);
    for f in [0.25f32, 0.5, 0.75] {
        let t = tmax * f;
        m.torus(q + Y * (yd + hi * t.sin() - 0.02), rot, ri * t.cos() - 0.04 * s, 0.05 * s, 0.0, TAU, 48, 4);
    }
    for i in 0..10 {
        let a = i as f32 / 10.0 * TAU;
        let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
        let rib: Vec<Vec3> = (0..=14)
            .map(|k| {
                let t = tmax * k as f32 / 14.0;
                q + Y * (yd + hd * t.sin()) + d * (rd * t.cos()) + (d * (hd * t.cos()) + Y * (rd * t.sin())).normalize() * 0.04
            })
            .collect();
        m.pipe(&rib, 0.07 * s, 5);
    }
    let lt = q + Y * (yd + hd * tmax.sin());
    m.lathe(lt, rot, &[[rl + 0.08 * s, 0.0], [rl + 0.08 * s, 0.12 * s], [0.0, 0.12 * s]], 24);
    for i in 0..6 {
        let a = i as f32 / 6.0 * TAU;
        let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(lt + d * (rl * 0.85) + Y * (0.12 * s), lt + d * (rl * 0.85) + Y * (0.72 * s), 0.05 * s, 6);
    }
    m.layer = BRONZE;
    m.lathe(lt + Y * (0.72 * s), rot, &[[rl + 0.06 * s, 0.0], [rl * 0.9, 0.12 * s], [rl * 0.5, 0.3 * s], [0.0, 0.42 * s]], 20);
    m.lathe(lt + Y * (1.14 * s), Quat::IDENTITY, &[[0.05 * s, 0.0], [0.08 * s, 0.08 * s], [0.03 * s, 0.16 * s], [0.05 * s, 0.22 * s], [0.0, 0.45 * s]], 8);
}

/// One stone of a stone ring: base point, height, half width and depth, the angle of its
/// place round the ring, and whether it has fallen.
pub struct RingStone {
    pub base: Vec3,
    pub h: f32,
    pub w: f32,
    pub d: f32,
    pub a: f32,
    pub fallen: bool,
}

/// The stones of a Standing Stones ring (shared with its colliders); the stones at `seed % 9`
/// and the next carry the lintel and never fall.
pub fn stone_ring(p: &Piece) -> Vec<RingStone> {
    let (q, s) = (p.pts[0], p.scale);
    let n = 9u32;
    let li = p.seed % n;
    (0..n)
        .map(|i| {
            let a = p.yaw + i as f32 / n as f32 * TAU + srnd(p.seed, i) * 0.12;
            let lint = i == li || i == (li + 1) % n;
            let h = if lint { 3.6 * s } else { (2.4 + 1.6 * rnd(p.seed, 10 + i)) * s };
            let fallen = !lint && rnd(p.seed, 20 + i) < 0.12 + 0.35 * p.ruin;
            RingStone { base: q + Vec3::new(a.cos(), 0.0, a.sin()) * (3.8 * s), h, w: (0.45 + 0.25 * rnd(p.seed, 30 + i)) * s, d: (0.32 + 0.15 * rnd(p.seed, 40 + i)) * s, a, fallen }
        })
        .collect()
}

/// The yaw of a ring stone: its broad face turned to the centre.
pub fn ring_stone_yaw(k: &RingStone) -> f32 {
    (-k.a.cos()).atan2(-k.a.sin())
}

/// Standing stones: a ring of weathered menhirs round a flat altar stone, one pair carrying a
/// lintel; runes cut in their inner faces glow cold (dark when ruined, when more have fallen).
pub fn standing_stones(p: &Piece, m: &mut Mb) {
    let (q, s) = (p.pts[0], p.scale);
    let st = p.layer();
    let stones = stone_ring(p);
    let n = stones.len();
    let li = (p.seed as usize) % n;
    let sink = 0.7 * s;
    let lit = p.ruin < 0.5;
    for (i, k) in stones.iter().enumerate() {
        let iu = i as u32;
        let face = Quat::from_rotation_y(ring_stone_yaw(k));
        let dir = Vec3::new(k.a.cos(), 0.0, k.a.sin());
        m.layer = st;
        m.tone = 0.42 + 0.12 * rnd(p.seed, 70 + iu);
        if k.fallen {
            // lying on its broad face, half sunk, pointing out of the ring
            let r = face * Quat::from_rotation_x(-FRAC_PI_2 * 0.97);
            m.frustum(k.base - dir * (0.3 * s) + Y * (k.d * 0.4 - 0.1), r, Vec2::new(k.w, k.d), Vec2::new(k.w * 0.75, k.d * 0.8), k.h * 0.85);
            continue;
        }
        let lint = i == li || i == (li + 1) % n;
        let lean = if lint { Quat::IDENTITY } else { Quat::from_rotation_x(srnd(p.seed, 50 + iu) * 0.06) * Quat::from_rotation_z(srnd(p.seed, 60 + iu) * 0.06) };
        let r = face * lean;
        let b = k.base - Y * sink;
        let full = k.h + sink;
        let h1 = full * 0.62;
        m.frustum(b, r, Vec2::new(k.w, k.d), Vec2::new(k.w * 0.88, k.d * 0.92), h1);
        let tip = if lint { Vec2::new(k.w * 0.85, k.d * 0.85) } else { Vec2::new(k.w * (0.35 + 0.3 * rnd(p.seed, 90 + iu)), k.d * 0.6) };
        let r2 = if lint { r } else { r * Quat::from_rotation_y(srnd(p.seed, 80 + iu) * 0.15) };
        m.frustum(b + r * Y * h1, r2, Vec2::new(k.w * 0.88, k.d * 0.92), tip, full - h1);
        // runes up the inner face: a stave and a branch or two each
        m.layer = MARBLE;
        m.glow = if lit { 2.5 } else { 0.0 };
        m.ao = if lit { 1.0 } else { 0.35 };
        let nr = 3 + (rnd(p.seed, 100 + iu) * 3.0) as u32;
        for g in 0..nr {
            let y = sink + 0.5 * s + g as f32 * 0.3 * s;
            if y > full - 0.5 * s {
                break;
            }
            let zf = k.d * (1.0 - 0.08 * y / h1).max(0.9) + 0.012;
            let at = |x: f32, yy: f32| b + r * Vec3::new(x, y + yy, zf);
            m.bx(at(0.0, 0.0), Vec3::new(0.018 * s, 0.1 * s, 0.006), r, 0.0);
            let kind = 1 + (rnd(p.seed, 200 + iu * 7 + g) * 3.0) as usize;
            for (bx_, by, ang) in [(0.05f32, 0.04f32, 0.7f32), (-0.05, -0.03, -0.7), (0.05, -0.05, -0.7)].into_iter().take(kind) {
                m.bx(at(bx_ * s, by * s), Vec3::new(0.016 * s, 0.06 * s, 0.006), r * Quat::from_rotation_z(ang), 0.0);
            }
        }
        m.glow = 0.0;
        m.ao = 1.0;
    }
    // the altar stone, and the lintel on its pair
    m.layer = st;
    m.tone = 0.45;
    m.frustum(q - Y * (0.35 * s), Quat::from_rotation_y(p.yaw + 0.3), Vec2::new(1.1 * s, 0.7 * s), Vec2::new(1.0 * s, 0.62 * s), 0.85 * s);
    let (ka, kb) = (&stones[li], &stones[(li + 1) % n]);
    if !ka.fallen && !kb.fallen {
        let top = |k: &RingStone| k.base + Y * (k.h + 0.2 * s);
        m.beam(top(ka), top(kb), 0.55 * s, 0.5 * s, 0.05);
    }
    m.tone = 0.5;
}
