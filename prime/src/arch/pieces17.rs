//! Architecture piece generators, part 17: crowning and grand-scale architecture. Ribbed
//! domes, gothic portals, tower clocks, wrought-iron fences, gate piers, roof cresting,
//! aqueducts, hammerbeam roofs.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// A helper piece of another kind (its own first material) placed by a compound piece.
fn sub(p: &Piece, def: &'static str, pts: Vec<Vec3>, scale: f32, seed: u32) -> Piece {
    let mut q = p.clone();
    q.def = def;
    q.pts = pts;
    q.scale = scale;
    q.mat = 0;
    q.seed = p.seed ^ seed;
    q
}

/// A flat bar from `a` to `b` lying in the plane facing `n`: `width` across it in that plane,
/// `depth` along `n` (clock hands, dial marks).
fn flat_bar(m: &mut Mb, a: Vec3, b: Vec3, n: Vec3, width: f32, depth: f32) {
    let v = b - a;
    let len = v.length();
    if len < 1e-4 {
        return;
    }
    let d = v / len;
    let x = d.cross(n).normalize_or(Vec3::X);
    let r = Quat::from_mat3(&bevy::math::Mat3::from_cols(x, d, n));
    m.bx((a + b) * 0.5, Vec3::new(width * 0.5, len * 0.5, depth * 0.5), r, 0.0);
}

/// A bud-shaped crocket or leaf knob pointing along `dir`.
fn knob(m: &mut Mb, at: Vec3, dir: Vec3, s: f32) {
    let prof = [[0.0, 0.0], [0.05 * s, 0.015 * s], [0.065 * s, 0.07 * s], [0.03 * s, 0.13 * s], [0.0, 0.15 * s]];
    m.lathe(at, Quat::from_rotation_arc(Y, dir.normalize_or(Y)), &prof, 6);
}

/// Convex hull of points in the plane (Andrew's monotone chain), counter-clockwise.
pub(super) fn hull2(pts: &[Vec2]) -> Vec<Vec2> {
    let mut v = pts.to_vec();
    v.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    v.dedup();
    if v.len() < 3 {
        return v;
    }
    let turn = |h: &Vec<Vec2>, q: Vec2| (h[h.len() - 1] - h[h.len() - 2]).perp_dot(q - h[h.len() - 2]);
    let (mut lower, mut upper): (Vec<Vec2>, Vec<Vec2>) = (Vec::new(), Vec::new());
    for &q in &v {
        while lower.len() >= 2 && turn(&lower, q) <= 0.0 {
            lower.pop();
        }
        lower.push(q);
    }
    for &q in v.iter().rev() {
        while upper.len() >= 2 && turn(&upper, q) <= 0.0 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// Ribbed dome on a windowed drum, crowned by a columned lantern and a bronze finial; it
/// fits the tower or crossing top it is clicked on. Ruined, a bay of the shell has fallen in
/// and the ribs stand bare.
pub fn dome(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 3 {
        return;
    }
    // centre: the middle of the outline's bounds; radius: the nearest edge of its convex hull
    // (an edge, not a vertex, so a square top's dome stays inside its walls; the hull, so a
    // stair-head notch in the top doesn't shrink the dome to a cupola)
    let flat: Vec<Vec2> = p.pts.iter().map(|q| Vec2::new(q.x, q.z)).collect();
    let (lo, hi) = flat.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
    let cc = (lo + hi) * 0.5;
    let top = p.pts.iter().fold(f32::MIN, |a, q| a.max(q.y));
    let c = Vec3::new(cc.x, top, cc.y);
    let hull = hull2(&flat);
    let n = hull.len();
    let r_in = (0..n).map(|i| {
        let a = hull[i] - cc;
        let ab = hull[(i + 1) % n] - hull[i];
        (a + ab * (-a.dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0)).length()
    }).fold(f32::MAX, f32::min);
    let r = (r_in - p.w.min(r_in * 0.3)).clamp(1.2, 14.0) * p.scale.clamp(0.4, 1.0);
    let o = Vec3::new(c.x, top, c.z);
    let shell = p.layer();
    let stone = if shell == ASHLAR { LIME } else { ASHLAR };
    let rib_l = match shell {
        x if x == super::pieces3::SLATE => BRONZE,
        BRONZE => LIME,
        _ => stone,
    };
    let k = (r / 5.0).clamp(0.5, 2.0);
    // drum: plinth ring, a plain podium that lifts the drum clear of a tower's parapet, a
    // course, then the wall with pilasters between round-headed windows
    let rd = r * 0.9;
    let lift = 1.1;
    let hv = (r * 0.5).clamp(1.2, 5.0);
    let hd = lift + hv;
    m.layer = stone;
    m.lathe(o, Quat::IDENTITY, &[[0.0, 0.0], [rd + 0.15, 0.0], [rd + 0.15, 0.3], [rd, 0.36], [rd, hd], [0.0, hd]], 48);
    m.lathe(o + Y * lift, Quat::IDENTITY, &[[rd - 0.05, 0.0], [rd + 0.12, 0.02], [rd + 0.14, 0.1], [rd + 0.04, 0.16], [rd - 0.05, 0.16]], 48);
    let nb = ((TAU * rd / 2.4).round() as usize).clamp(8, 24);
    for i in 0..nb {
        let a = i as f32 / nb as f32 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tone = 0.44 + 0.1 * rnd(p.seed, i as u32);
        let (p0, p1) = (lift + 0.16, hd);
        m.bx(o + d * (rd + 0.06) + Y * ((p0 + p1) * 0.5), Vec3::new(0.14 * k, (p1 - p0) * 0.5, 0.08), yaw_to(d), 0.01);
        // window in the middle of the bay
        let aw = a + PI / nb as f32;
        let dw = Vec3::new(aw.cos(), 0.0, aw.sin());
        let side = Vec3::new(-dw.z, 0.0, dw.x);
        let rw = (0.3 * k).min(TAU * rd / nb as f32 * 0.25);
        let (y0, y1) = (lift + hv * 0.28, lift + hv * 0.68);
        m.ao = 0.15;
        m.bx(o + dw * (rd + 0.005) + Y * ((y0 + y1) * 0.5), Vec3::new(rw, (y1 - y0) * 0.5, 0.012), yaw_to(dw), 0.0);
        m.lathe(o + dw * (rd + 0.005) + Y * y1, Quat::from_rotation_arc(Y, dw), &[[rw, 0.0], [rw, 0.012], [0.0, 0.013]], 10);
        m.ao = 1.0;
        let head: Vec<Vec3> = (0..=8).map(|j| {
            let t = PI * j as f32 / 8.0;
            o + dw * (rd + 0.04) + Y * (y1 + t.sin() * rw) + side * (t.cos() * rw)
        }).collect();
        m.pipe(&head, 0.045 * k, 5);
        m.bx(o + dw * (rd + 0.05) + Y * (y0 - 0.04), Vec3::new(rw + 0.06, 0.04, 0.06), yaw_to(dw), 0.005);
    }
    m.tone = 0.5;
    // cornice
    m.lathe(o + Y * hd, Quat::IDENTITY, &[[rd - 0.05, 0.0], [rd + 0.2, 0.06], [rd + 0.3, 0.16], [rd + 0.32, 0.26], [rd + 0.05, 0.3], [0.0, 0.3]], 48);
    // shell: a slightly raised half-ellipse, smooth-shaded quads so a fallen bay can be cut out
    let y1 = o.y + hd + 0.3;
    let hh = rd * 1.12;
    let rl = (rd * 0.18).max(0.35);
    let th_max = (rl / rd).clamp(0.0, 1.0).acos();
    let rings = 16usize;
    let nr = (nb / 2).max(8);
    let nseg = nr * 2;
    let broken = p.ruin > 0.5;
    let j0 = (p.seed as usize) % nseg;
    let span = (nseg / 5).max(2);
    let hole_from = |j: usize| -> usize {
        let dj = (j + nseg - j0) % nseg;
        if !broken || dj >= span {
            return usize::MAX;
        }
        rings / 3 + (rnd(p.seed, 700 + j as u32) * 3.0) as usize
    };
    let pt = |kk: usize, j: usize| -> (Vec3, Vec3) {
        let th = th_max * kk as f32 / rings as f32;
        let a = TAU * j as f32 / nseg as f32;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let pos = Vec3::new(o.x, y1, o.z) + d * (rd * th.cos()) + Y * (hh * th.sin());
        (pos, (d * (th.cos() / rd) + Y * (th.sin() / hh)).normalize())
    };
    m.layer = shell;
    for j in 0..nseg {
        let cut = hole_from(j);
        for kk in 0..rings {
            if kk >= cut {
                continue;
            }
            let (p00, n00) = pt(kk, j);
            let (p01, n01) = pt(kk, j + 1);
            let (p11, n11) = pt(kk + 1, j + 1);
            let (p10, n10) = pt(kk + 1, j);
            m.tone = 0.46 + 0.08 * rnd(p.seed, (kk * 97 + j) as u32);
            let (a, b, cc, d) = (m.v(p00, n00), m.v(p01, n01), m.v(p11, n11), m.v(p10, n10));
            m.quad(a, b, cc, d);
            if broken {
                let off = 0.08;
                let (a, b, cc, d) = (m.v(p00 - n00 * off, -n00), m.v(p01 - n01 * off, -n01), m.v(p11 - n11 * off, -n11), m.v(p10 - n10 * off, -n10));
                m.quad(a, d, cc, b);
            }
        }
    }
    m.tone = 0.5;
    // ribs over the shell (bare through the fallen bay)
    m.layer = rib_l;
    for j in (0..nseg).step_by(2) {
        let stop = if hole_from(j) == usize::MAX { rings } else { (hole_from(j) + 3).min(rings) };
        let pts: Vec<Vec3> = (0..=stop).map(|kk| { let (q, nn) = pt(kk, j); q + nn * 0.05 }).collect();
        m.pipe(&pts, 0.08 * k, 5);
    }
    // lantern: base ring, columns, a little cap dome and the finial
    if p.ruin < 0.85 {
        let yl = y1 + hh * th_max.sin();
        let base = Vec3::new(o.x, yl, o.z);
        m.layer = stone;
        m.lathe(base, Quat::IDENTITY, &[[0.0, 0.0], [rl + 0.12, 0.0], [rl + 0.12, 0.16], [0.0, 0.16]], 16);
        let hl = rl * 1.6;
        let ncol = 8;
        m.layer = if stone == LIME { MARBLE } else { LIME };
        for i in 0..ncol {
            let a = i as f32 / ncol as f32 * TAU;
            let q = base + Vec3::new(a.cos(), 0.0, a.sin()) * rl;
            m.lathe(q + Y * 0.16, Quat::IDENTITY, &[[0.06 * k, 0.0], [0.045 * k, 0.05], [0.04 * k, hl - 0.06], [0.07 * k, hl]], 6);
        }
        m.layer = shell;
        let capp: Vec<[f32; 2]> = (0..=8).map(|i| {
            let t = FRAC_PI_2 * i as f32 / 8.0;
            [(rl + 0.12) * t.cos(), (rl * 0.9) * t.sin()]
        }).collect();
        m.lathe(base + Y * (0.16 + hl), Quat::IDENTITY, &capp, 16);
        m.layer = BRONZE;
        let sl = (rl * 1.4).clamp(0.5, 1.6);
        let fin: Vec<[f32; 2]> = [[0.0, 0.0], [0.1, 0.0], [0.16, 0.1], [0.1, 0.2], [0.04, 0.26], [0.05, 0.42], [0.02, 0.5], [0.0, 0.9]].iter().map(|v| [v[0] * sl, v[1] * sl]).collect();
        m.lathe(base + Y * (0.16 + hl + rl * 0.88), Quat::IDENTITY, &fin, 10);
    }
}

/// Gothic portal round a doorway: three receding orders of moulded arches on jamb shafts, a
/// lintel and carved tympanum, a crocketed gable with a finial, and flanking pinnacles.
pub fn gothic_portal(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let (u, n) = (p.dir, p.nrm);
    let wid = (hi - lo).dot(u).max(0.6);
    let hgt = (hi.y - lo.y).max(1.2);
    let at = |x: f32, y: f32, z: f32| lo + u * x + Y * y + n * z;
    let rot = yaw_to(n);
    let stone = p.layer();
    let shaft_l = if stone == MARBLE { LIME } else { MARBLE };
    let orders = 3usize;
    let step = 0.26;
    let rise_of = |span: f32| span * 0.78;
    let depth = orders as f32 * step;
    // each order: a slab framing the doorway, wider and further forward than the last
    for i in 0..orders {
        let (z0, z1) = (i as f32 * step, (i + 1) as f32 * step);
        let x_in = -(i as f32) * step;
        let span = wid + 2.0 * i as f32 * step;
        let rt = step + 0.06;
        m.layer = stone;
        for (side, xc) in [(-1.0f32, x_in - rt * 0.5), (1.0, wid - x_in + rt * 0.5)] {
            m.tone = 0.44 + 0.08 * rnd(p.seed, i as u32 * 2 + (side > 0.0) as u32);
            m.bx(at(xc, hgt * 0.5, (z0 + z1) * 0.5), Vec3::new(rt * 0.5, hgt * 0.5, step * 0.5), rot, 0.01);
            // the jamb shaft in the slab's front inner corner, with base and capital
            let sx = if side < 0.0 { x_in - 0.07 } else { wid - x_in + 0.07 };
            let q = at(sx, 0.0, z1 + 0.02);
            m.layer = shaft_l;
            m.lathe(q, Quat::IDENTITY, &[[0.0, 0.0], [0.11, 0.0], [0.11, 0.08], [0.075, 0.14], [0.065, 0.2], [0.065, hgt - 0.24], [0.08, hgt - 0.2], [0.12, hgt - 0.06], [0.12, hgt], [0.0, hgt]], 10);
            m.layer = stone;
        }
        // the arch ring of this order: voussoirs between two pointed curves
        let rise_i = rise_of(span);
        let rise_o = rise_of(span + 2.0 * rt);
        let kseg = 14;
        for j in 0..kseg {
            let (t0, t1) = (j as f32 / kseg as f32, (j + 1) as f32 / kseg as f32);
            let inner = |t: f32| Vec2::new(x_in + t * span, hgt + rise_i * pointed(t));
            let outer = |t: f32| Vec2::new(x_in - rt + t * (span + 2.0 * rt), hgt + rise_o * pointed(t));
            let poly = [inner(t0), inner(t1), outer(t1), outer(t0)];
            m.tone = 0.42 + 0.12 * rnd(p.seed, (i * 40 + j) as u32);
            m.prism(&poly, lo, u, Y, n, z0, z1);
        }
        m.tone = 0.5;
        // a roll moulding along the ring's front inner edge
        let roll: Vec<Vec3> = (0..=kseg).map(|j| {
            let t = j as f32 / kseg as f32;
            at(x_in + t * span, hgt + rise_i * pointed(t), z1)
        }).collect();
        m.layer = shaft_l;
        m.pipe(&roll, 0.06, 6);
    }
    m.layer = stone;
    // lintel and tympanum with a carved quatrefoil roundel
    m.bx(at(wid * 0.5, hgt - 0.13, 0.12), Vec3::new(wid * 0.5 + 0.05, 0.13, 0.12), rot, 0.01);
    let rise0 = rise_of(wid);
    let tymp: Vec<Vec2> = (0..=16).map(|j| { let t = j as f32 / 16.0; Vec2::new(t * wid, hgt + rise0 * pointed(t)) }).collect();
    m.tone = 0.56;
    m.prism(&tymp, lo, u, Y, n, -0.05, 0.1);
    m.tone = 0.5;
    let rc = at(wid * 0.5, hgt + rise0 * 0.42, 0.12);
    let rr = (wid * 0.22).min(rise0 * 0.3);
    let ring = Quat::from_rotation_arc(Y, n);
    m.torus(rc, ring, rr, 0.035, 0.0, TAU, 24, 5);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2;
        m.torus(rc + (u * a.cos() + Y * a.sin()) * (rr * 0.42), ring, rr * 0.4, 0.02, 0.0, TAU, 14, 4);
    }
    m.lathe(rc, ring, &[[rr * 0.18, 0.0], [rr * 0.12, 0.04], [0.0, 0.06]], 10);
    // crocketed gable over the outermost order
    let rt = step + 0.06;
    let outer_span = wid + 2.0 * (orders - 1) as f32 * step + 2.0 * rt;
    let x_l = -((orders - 1) as f32) * step - rt - 0.1;
    let x_r = x_l + outer_span + 0.2;
    let ruined = p.ruin > 0.4;
    let apex_y = hgt + rise_of(outer_span) + if ruined { 0.3 } else { 1.1 };
    let x_m = (x_l + x_r) * 0.5;
    let gable = [Vec2::new(x_l, hgt + 0.2), Vec2::new(x_r, hgt + 0.2), Vec2::new(x_m, apex_y)];
    m.prism(&gable, lo, u, Y, n, depth - 0.2, depth - 0.02);
    let nc = (((x_m - x_l).hypot(apex_y - hgt)) / 0.42) as usize;
    for (side, x0) in [(-1.0f32, x_l), (1.0, x_r)] {
        let e0 = at(x0, hgt + 0.2, depth - 0.1);
        let e1 = at(x_m, apex_y, depth - 0.1);
        let out = (u * side + Y * 0.6).normalize();
        for c in 1..nc {
            let t = c as f32 / nc as f32;
            if ruined && t > 0.7 {
                break;
            }
            knob(m, e0.lerp(e1, t), out, 0.9);
        }
    }
    if !ruined {
        super::pieces2::finial(&sub(p, "Finial", vec![at(x_m, apex_y - 0.05, depth - 0.1)], 0.75, 3), m);
    }
    // flanking pinnacled piers
    for (side, x) in [(-1.0f32, x_l - 0.26), (1.0, x_r + 0.26)] {
        if ruined && side > 0.0 {
            m.layer = stone;
            m.bx(at(x, (apex_y - 1.4) * 0.3, depth * 0.5), Vec3::new(0.24, (apex_y - 1.4) * 0.3, depth * 0.5 + 0.05), rot, 0.02);
            continue;
        }
        let ph = apex_y - 1.4;
        m.layer = stone;
        m.bx(at(x, ph * 0.5, depth * 0.5), Vec3::new(0.24, ph * 0.5, depth * 0.5 + 0.05), rot, 0.02);
        m.bx(at(x, ph + 0.06, depth * 0.5), Vec3::new(0.3, 0.06, depth * 0.5 + 0.1), rot, 0.01);
        super::pieces2::pinnacle(&sub(p, "Pinnacle", vec![at(x, ph + 0.12, depth * 0.5)], 0.62, 5 + side as u32), m);
    }
}

/// Tower clock: a pale dial with a bronze rim, hour marks and minute ticks, ornate iron
/// hands, in a square stone surround with corner bosses under a little pediment.
pub fn tower_clock(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let r = 1.1 * s;
    let rot = yaw_to(n);
    let face = Quat::from_rotation_arc(Y, n);
    m.layer = p.layer();
    m.bx(q + n * 0.08, Vec3::new(r + 0.3 * s, r + 0.3 * s, 0.08), rot, 0.02);
    m.bx(q + n * 0.14, Vec3::new(r + 0.18 * s, r + 0.18 * s, 0.03), rot, 0.01);
    for (cx, cy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let b = q + n * 0.17 + (u * cx + Y * cy) * (r * 0.93);
        m.lathe(b, face, &[[0.11 * s, 0.0], [0.09 * s, 0.03], [0.04 * s, 0.07], [0.0, 0.08]], 10);
    }
    // pediment over a cornice ledge
    m.bx(q + n * 0.12 + Y * (r + 0.36 * s), Vec3::new(r + 0.42 * s, 0.06, 0.14), rot, 0.01);
    let ped = [Vec2::new(-(r + 0.4 * s), 0.0), Vec2::new(r + 0.4 * s, 0.0), Vec2::new(0.0, 0.62 * s)];
    m.prism(&ped, q + Y * (r + 0.42 * s), u, Y, n, 0.0, 0.2);
    // dial
    let ruined = p.ruin > 0.5;
    m.layer = PLASTER;
    m.tone = 0.82;
    if ruined {
        m.ao = 0.65;
    }
    m.lathe(q + n * 0.17, face, &[[0.0, 0.0], [r, 0.0], [r, 0.03], [0.0, 0.035]], 40);
    m.ao = 1.0;
    m.tone = 0.5;
    m.layer = BRONZE;
    m.torus(q + n * 0.2, face, r, 0.06 * s, 0.0, TAU, 44, 6);
    m.torus(q + n * 0.205, face, r * 0.7, 0.018 * s, 0.0, TAU, 36, 4);
    m.layer = IRON;
    let dir = |a: f32| u * a.sin() + Y * a.cos();
    for i in 0..12 {
        let d = dir(i as f32 / 12.0 * TAU);
        let c = q + n * 0.21 + d * (r * 0.84);
        let big = i % 3 == 0;
        let side = n.cross(d);
        for b in 0..(if big { 2 } else { 1 }) {
            let off = if big { (b as f32 - 0.5) * 0.06 * s } else { 0.0 };
            flat_bar(m, c - d * (0.1 * s) + side * off, c + d * (0.1 * s) + side * off, n, 0.035 * s, 0.02);
        }
    }
    for i in 0..60 {
        if i % 5 == 0 {
            continue;
        }
        let d = dir(i as f32 / 60.0 * TAU);
        let c = q + n * 0.21 + d * (r * 0.96);
        flat_bar(m, c - d * (0.025 * s), c + d * (0.025 * s), n, 0.012 * s, 0.012);
    }
    // hands: the hour by seed; a lozenge near the hour hand's tip; the minute hand gone when ruined
    let hour = (p.seed % 12) as f32 + 0.25 * ((p.seed / 12) % 4) as f32;
    let ah = hour / 12.0 * TAU;
    let am = ((p.seed / 12) % 4) as f32 * 0.25 * TAU;
    let c0 = q + n * 0.24;
    flat_bar(m, c0 - dir(ah) * (0.12 * s), c0 + dir(ah) * (r * 0.5), n, 0.06 * s, 0.02);
    let lz = c0 + dir(ah) * (r * 0.38);
    m.bx(lz, Vec3::new(0.07 * s, 0.07 * s, 0.012), Quat::from_axis_angle(n, ah + PI * 0.25) * rot, 0.0);
    if !ruined {
        flat_bar(m, c0 + n * 0.02 - dir(am) * (0.16 * s), c0 + n * 0.02 + dir(am) * (r * 0.8), n, 0.04 * s, 0.02);
    }
    m.layer = BRONZE;
    m.lathe(c0 + n * 0.03, face, &[[0.08 * s, 0.0], [0.06 * s, 0.03], [0.0, 0.05]], 10);
}

/// Wrought-iron fence between stone piers: a kerb, rails, spear-headed bars with a
/// fleur-de-lis every fourth bar, a frieze of rings, dog bars; ball or pyramid caps on the
/// piers. Ruin bends and drops bars and topples finials.
pub fn wrought_fence(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let metal = p.layer();
    let s = p.scale;
    let sg = segs(&p.pts, false);
    // piers
    for (i, &q) in p.pts.iter().enumerate() {
        let hd = sg.get(i).or(sg.last()).map(|g| g.hd).unwrap_or(Vec3::X);
        let rot = yaw_to(hd);
        m.layer = ASHLAR;
        m.tone = 0.42 + 0.14 * rnd(p.seed, 300 + i as u32);
        let ph = 1.95 * s;
        m.bx(q + Y * 0.12, Vec3::new(0.34, 0.12, 0.34) * s, rot, 0.02);
        m.bx(q + Y * (0.24 + ph * 0.5), Vec3::new(0.25 * s, ph * 0.5, 0.25 * s), rot, 0.02);
        m.bx(q + Y * (0.24 + ph + 0.06), Vec3::new(0.31, 0.06, 0.31) * s, rot, 0.01);
        let tp = q + Y * (0.24 + ph + 0.12);
        let fallen = p.ruin > 0.2 && rnd(p.seed, 400 + i as u32) < p.ruin * 0.6;
        if fallen {
            continue;
        }
        if p.seed % 2 == 0 {
            m.lathe(tp, Quat::IDENTITY, &[[0.0, 0.0], [0.14 * s, 0.0], [0.08 * s, 0.06 * s], [0.07 * s, 0.1 * s], [0.17 * s, 0.22 * s], [0.18 * s, 0.3 * s], [0.12 * s, 0.42 * s], [0.0, 0.46 * s]], 12);
        } else {
            m.frustum(tp, rot, Vec2::splat(0.22 * s), Vec2::splat(0.02), 0.45 * s);
        }
    }
    m.tone = 0.5;
    // bays
    let mut id = 0u32;
    for g in &sg {
        let (a, b) = (g.a, g.b);
        let inset = 0.27 * s / g.len.max(0.3);
        if inset >= 0.5 {
            continue;
        }
        let (a, b) = (a.lerp(b, inset), b.lerp(a, inset));
        m.layer = ASHLAR;
        m.beam(a + Y * 0.14, b + Y * 0.14, 0.34, 0.28, 0.02);
        m.layer = metal;
        let ring = Quat::from_rotation_arc(Y, g.o);
        for y in [0.38, 1.3 * s, 1.48 * s] {
            m.beam(a + Y * y, b + Y * y, 0.03, 0.04, 0.0);
        }
        let nbar = ((a.distance(b)) / (0.13 * s)).floor().max(2.0) as usize;
        for k in 0..=nbar {
            id += 1;
            let t = k as f32 / nbar as f32;
            let base = a.lerp(b, t) + Y * 0.28;
            let gone = p.ruin > 0.1 && rnd(p.seed, 1000 + id) < p.ruin * 0.25;
            if gone {
                continue;
            }
            let bend = if p.ruin > 0.3 && rnd(p.seed, 2000 + id) < p.ruin * 0.3 { g.o * (0.35 * p.ruin * srnd(p.seed, 2100 + id)) } else { Vec3::ZERO };
            let mid = base + Y * (0.75 * s);
            let tip = base + Y * (1.42 * s) + bend;
            m.tube(base, mid, 0.011 * s, 4);
            m.tube(mid, tip, 0.011 * s, 4);
            let up = (tip - mid).normalize_or(Y);
            if k % 4 == 2 && bend == Vec3::ZERO {
                // fleur-de-lis: a tall middle leaf and two leaves curling out
                m.lathe(tip, Quat::IDENTITY, &[[0.0, 0.0], [0.03 * s, 0.02], [0.035 * s, 0.07 * s], [0.0, 0.18 * s]], 6);
                for side in [-1.0f32, 1.0] {
                    let r = Quat::from_axis_angle(g.o, side * 0.85);
                    m.lathe(tip, r, &[[0.0, 0.0], [0.02 * s, 0.02], [0.025 * s, 0.06 * s], [0.0, 0.12 * s]], 5);
                }
                m.torus(tip + Y * 0.02, Quat::IDENTITY, 0.03 * s, 0.008, 0.0, TAU, 8, 3);
            } else {
                m.lathe(tip, Quat::from_rotation_arc(Y, up), &[[0.0, 0.0], [0.022 * s, 0.0], [0.03 * s, 0.035 * s], [0.0, 0.1 * s]], 5);
            }
            // a ring in the frieze between this bar and the next, a dog bar below
            if k < nbar {
                let c = a.lerp(b, (k as f32 + 0.5) / nbar as f32);
                m.torus(c + Y * (1.39 * s), ring, 0.045 * s, 0.008, 0.0, TAU, 10, 3);
                m.tube(c + Y * 0.28, c + Y * 0.55, 0.008 * s, 4);
            }
        }
        // a pair of rings in the middle of the bay
        let c = a.lerp(b, 0.5);
        for side in [-1.0f32, 1.0] {
            m.torus(c + g.hd * (side * 0.14 * s) + Y * (0.62 * s), ring, 0.13 * s, 0.01, 0.0, TAU, 18, 4);
        }
    }
}

/// Gate piers: two grand rusticated piers with cornices and finials (ball, urn or flame by
/// seed), joined by a wrought-iron overthrow with a hanging lantern; one pier broken off
/// with its blocks tumbled at the foot when ruined.
pub fn gate_piers(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let gap = 3.6 * s;
    let sh = 3.2 * s;
    let courses = 8;
    let ruined = p.ruin > 0.45;
    for (si, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let c = q + fx * (side * (gap * 0.5 + 0.5 * s));
        let broken = ruined && si == 1;
        m.layer = p.layer();
        m.bx(c + Y * (0.2 * s), Vec3::new(0.66, 0.2, 0.66) * s, rot, 0.03);
        let last = if broken { courses / 2 } else { courses };
        for k in 0..last {
            let hh = sh / courses as f32;
            let y0 = 0.4 * s + hh * k as f32;
            let wide = if k % 2 == 0 { 0.52 } else { 0.46 };
            m.tone = 0.4 + 0.14 * rnd(p.seed, (si * 20 + k) as u32);
            m.bx(c + Y * (y0 + hh * 0.5), Vec3::new(wide * s, hh * 0.5 - 0.01, wide * s), rot, 0.035);
        }
        m.tone = 0.5;
        if broken {
            for k in 0..5 {
                let d = rot * Vec3::new(srnd(p.seed, 60 + k) * 1.4 + side * 0.8, 0.0, srnd(p.seed, 70 + k) * 1.2) * s;
                let r = Quat::from_rotation_y(rnd(p.seed, 80 + k) * TAU) * Quat::from_rotation_x(srnd(p.seed, 90 + k) * 0.4);
                m.bx(c + d + Y * (0.2 * s), Vec3::new(0.48, 0.2, 0.3) * s, r, 0.04);
            }
            continue;
        }
        let top = 0.4 * s + sh;
        m.bx(c + Y * (top + 0.07 * s), Vec3::new(0.6, 0.07, 0.6) * s, rot, 0.01);
        m.bx(c + Y * (top + 0.2 * s), Vec3::new(0.66, 0.06, 0.66) * s, rot, 0.01);
        let tp = c + Y * (top + 0.26 * s);
        match p.seed % 3 {
            0 => m.lathe(tp, Quat::IDENTITY, &[[0.0, 0.0], [0.3 * s, 0.0], [0.3 * s, 0.08 * s], [0.12 * s, 0.14 * s], [0.1 * s, 0.22 * s], [0.3 * s, 0.42 * s], [0.34 * s, 0.56 * s], [0.24 * s, 0.76 * s], [0.0, 0.84 * s]], 14),
            1 => super::pieces2::urn(&sub(p, "Urn", vec![tp], 0.85 * s, 7), m),
            _ => m.lathe(tp, Quat::IDENTITY, &[[0.0, 0.0], [0.28 * s, 0.0], [0.2 * s, 0.1 * s], [0.12 * s, 0.16 * s], [0.22 * s, 0.34 * s], [0.18 * s, 0.6 * s], [0.08 * s, 0.85 * s], [0.0, 1.05 * s]], 12),
        }
    }
    // overthrow: an iron arch between the pier tops, a lantern from its crown
    if !ruined {
        let (l, r) = (q - fx * (gap * 0.5) + Y * (0.4 * s + sh), q + fx * (gap * 0.5) + Y * (0.4 * s + sh));
        m.layer = IRON;
        let arc: Vec<Vec3> = (0..=16).map(|i| {
            let t = i as f32 / 16.0;
            l.lerp(r, t) + Y * ((t * PI).sin() * 1.1 * s)
        }).collect();
        m.pipe(&arc, 0.028 * s, 5);
        m.beam(l, r, 0.035, 0.04, 0.0);
        let ring = Quat::from_rotation_arc(Y, fz);
        for i in 1..6 {
            let t = i as f32 / 6.0;
            let hgt = (t * PI).sin() * 1.1 * s;
            let rr = (hgt * 0.35).min(0.22 * s);
            m.torus(l.lerp(r, t) + Y * (hgt * 0.5), ring, rr, 0.012, 0.0, TAU, 14, 4);
        }
        let crown = q + Y * (0.4 * s + sh + 1.1 * s);
        let mut lamp = sub(p, "Hanging Lantern", vec![crown], 1.0, 11);
        lamp.h = 3.0;
        super::pieces2::hanging_lantern(&lamp, m);
    }
}

/// Roof cresting: an iron ridge comb of trefoil uprights and rings between two rails, a
/// tall spike finial at each end; drag it along a ridge.
pub fn roof_cresting(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    m.layer = p.layer();
    m.beam(a, b, 0.05 * s, 0.05 * s, 0.0);
    m.beam(a + Y * (0.22 * s), b + Y * (0.22 * s), 0.025 * s, 0.025 * s, 0.0);
    let ring = Quat::from_rotation_arc(Y, g.o);
    let n = ((g.len / (0.3 * s)).floor() as usize).max(1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        if p.ruin > 0.3 && rnd(p.seed, i as u32) < p.ruin * 0.3 {
            continue;
        }
        let c = a.lerp(b, t);
        m.tube(c, c + Y * (0.34 * s), 0.012 * s, 4);
        for (dx, dy) in [(0.0f32, 0.4f32), (-0.045, 0.335), (0.045, 0.335)] {
            m.torus(c + g.hd * (dx * s) + Y * (dy * s), ring, 0.032 * s, 0.008 * s, 0.0, TAU, 10, 3);
        }
        if i < n {
            let cm = a.lerp(b, (i as f32 + 0.5) / n as f32);
            m.torus(cm + Y * (0.11 * s), ring, 0.075 * s, 0.009 * s, 0.0, TAU, 14, 3);
        }
    }
    for e in [a, b] {
        let prof: Vec<[f32; 2]> = [[0.0, 0.0], [0.035, 0.0], [0.035, 0.3], [0.08, 0.38], [0.035, 0.46], [0.02, 0.7], [0.0, 0.9]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
        m.lathe(e, Quat::IDENTITY, &prof, 8);
    }
}

/// Aqueduct: a deck carried on round arches on tall piers (an extra tier of arches below
/// when it stands high), with a dry channel and parapets along the top; drag it like a
/// bridge.
pub fn aqueduct(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let hw = 1.6 * s;
    let rot = yaw_to(g.hd);
    let ground: Vec<Vec3> = p.pts.iter().skip(2).copied().collect();
    let ground_at = |t: f32| -> f32 {
        if ground.is_empty() {
            return a.lerp(b, t).y - 8.0;
        }
        let f = t * (ground.len() - 1) as f32;
        let i = (f.floor() as usize).min(ground.len() - 1);
        let j = (i + 1).min(ground.len() - 1);
        ground[i].y + (ground[j].y - ground[i].y) * (f - i as f32)
    };
    let hlen = Vec2::new(b.x - a.x, b.z - a.z).length().max(0.5);
    let nb = ((hlen / (4.4 * s)).round() as usize).max(1);
    let bl = hlen / nb as f32;
    let pw = (0.95 * s).min(bl * 0.4);
    let ra = (bl - pw) * 0.5;
    let stone = p.layer();
    let deck_at = |t: f32| a.lerp(b, t);
    // the deck, the channel kerbs and the parapets
    m.layer = stone;
    m.beam(a - Y * 0.3, b - Y * 0.3, hw * 2.0, 0.6, 0.02);
    m.layer = MOSSY;
    for side in [-1.0f32, 1.0] {
        m.beam(a + g.o * (side * 0.55) + Y * 0.12, b + g.o * (side * 0.55) + Y * 0.12, 0.2, 0.24, 0.01);
    }
    m.layer = stone;
    let np = ((hlen / 2.0).ceil() as usize).max(1);
    for side in [-1.0f32, 1.0] {
        for i in 0..np {
            if p.ruin > 0.2 && rnd(p.seed, 50 + i as u32 + (side > 0.0) as u32 * 100) < p.ruin * 0.4 {
                continue;
            }
            let (t0, t1) = (i as f32 / np as f32, (i + 1) as f32 / np as f32);
            let o = g.o * (side * (hw - 0.15));
            m.tone = 0.42 + 0.12 * rnd(p.seed, 200 + i as u32);
            m.beam(deck_at(t0) + o + Y * 0.4, deck_at(t1) + o + Y * 0.4, 0.3, 0.8, 0.02);
        }
    }
    m.tone = 0.5;
    // a string course under the deck
    m.beam(a - Y * 0.68 + g.o * 0.0, b - Y * 0.68, hw * 2.0 + 0.16, 0.16, 0.01);
    // piers and arches
    let fill = |m: &mut Mb, x0: f32, crown_y: f32, top_y: &dyn Fn(f32) -> f32, ra: f32| {
        // the arch from x0 (along the deck, 0..hlen) with its crown at crown_y: voussoirs and
        // the spandrel filled up to `top_y`
        let kseg = 12;
        for j in 0..kseg {
            let (a0, a1) = (PI * j as f32 / kseg as f32, PI * (j + 1) as f32 / kseg as f32);
            let px = |aa: f32, rr: f32| x0 + ra - aa.cos() * rr;
            let py = |aa: f32, rr: f32| crown_y - ra + aa.sin() * rr;
            let ty0 = top_y(px(a0, ra));
            let ty1 = top_y(px(a1, ra));
            let poly = [Vec2::new(px(a0, ra), py(a0, ra)), Vec2::new(px(a1, ra), py(a1, ra)), Vec2::new(px(a1, ra), ty1), Vec2::new(px(a0, ra), ty0)];
            m.tone = 0.44 + 0.1 * rnd(j as u32, (x0 * 10.0) as u32);
            m.prism(&poly, Vec3::new(a.x, 0.0, a.z), g.hd, Y, g.o, -hw + 0.05, hw - 0.05);
            // voussoir band slightly proud of the face
            let vb = [Vec2::new(px(a0, ra), py(a0, ra)), Vec2::new(px(a1, ra), py(a1, ra)), Vec2::new(px(a1, ra + 0.4), py(a1, ra + 0.4)), Vec2::new(px(a0, ra + 0.4), py(a0, ra + 0.4))];
            m.prism(&vb, Vec3::new(a.x, 0.0, a.z), g.hd, Y, g.o, -hw - 0.03, hw + 0.03);
        }
        m.tone = 0.5;
    };
    let deck_y = |x: f32| a.y + (b.y - a.y) * (x / hlen).clamp(0.0, 1.0);
    for i in 0..=nb {
        let x = i as f32 * bl;
        let t = x / hlen;
        let top = deck_y(x) - 0.76 - ra;
        let gy = ground_at(t).min(top - 0.5);
        let c = Vec3::new(a.x, 0.0, a.z) + g.hd * x;
        m.layer = stone;
        let ph = top - gy;
        m.tone = 0.44 + 0.1 * rnd(p.seed, 400 + i as u32);
        m.bx(c + Y * (gy + ph * 0.5 - 0.5), Vec3::new(hw + 0.05, ph * 0.5 + 0.5, pw * 0.5), rot, 0.03);
        // battered footing and an impost band at the springing
        m.bx(c + Y * (gy + 0.4), Vec3::new(hw + 0.3, 0.9, pw * 0.5 + 0.25), rot, 0.03);
        m.bx(c + Y * (top - 0.08), Vec3::new(hw + 0.12, 0.08, pw * 0.5 + 0.08), rot, 0.01);
        m.tone = 0.5;
    }
    for i in 0..nb {
        let x0 = i as f32 * bl + pw * 0.5;
        let xm = x0 + ra;
        // crown under the lower end of a sloping deck (under the middle, the low half of each
        // arch rose through the deck as a ridge across the walkway)
        let crown = deck_y(i as f32 * bl).min(deck_y((i + 1) as f32 * bl)) - 0.76;
        let top = |x: f32| deck_y(x) - 0.6;
        fill(m, x0, crown, &top, ra);
        // lower tiers while the piers stand tall
        let mut level = crown - 2.0 * ra - 1.2;
        let low = ground_at((xm / hlen).clamp(0.0, 1.0));
        while level - low > 9.0 {
            let band = level;
            fill(m, x0, band, &|_x: f32| band + 0.5, ra);
            m.beam(Vec3::new(a.x, band + 0.45, a.z) + g.hd * (x0 - pw * 0.5), Vec3::new(a.x, band + 0.45, a.z) + g.hd * (x0 + 2.0 * ra + pw * 0.5), hw * 2.0 + 0.2, 0.14, 0.01);
            level -= 2.0 * ra + 4.0;
        }
    }
}

/// Hammerbeam roof: oak trusses across the hall (wall posts on stone corbels, hammer beams
/// with carved pendants, hammer posts, arched braces up to the collar), purlins and wall
/// plates the length of the room.
pub fn hammerbeam(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let (dx, dz) = (hi.x - lo.x, hi.z - lo.z);
    let (la, sa, ll, sl) = if dx >= dz { (Vec3::X, Vec3::Z, dx, dz) } else { (Vec3::Z, Vec3::X, dz, dx) };
    if sl < 2.0 || ll < 1.5 {
        return;
    }
    let yc = lo.y;
    let drop = (p.h * 0.45).clamp(1.2, 3.4);
    let hb = (sl * 0.2).clamp(0.5, 1.5);
    let yh = yc - drop * 0.55;
    let at = |x: f32, z: f32, y: f32| Vec3::new(lo.x, 0.0, lo.z) + la * x + sa * z + Y * y;
    let wood = p.layer();
    let nt = ((ll / 2.6).round() as usize).max(2);
    let segs_on = |m: &mut Mb, pts: &[Vec3], w: f32, h: f32| {
        for w2 in pts.windows(2) {
            m.beam(w2[0], w2[1], w, h, 0.01);
        }
    };
    m.layer = wood;
    // wall plates and purlins
    for z in [0.12, sl - 0.12] {
        m.beam(at(0.0, z, yc - 0.14), at(ll, z, yc - 0.14), 0.24, 0.24, 0.015);
    }
    for z in [hb, sl - hb, sl * 0.5] {
        m.beam(at(0.0, z, yc - 0.12), at(ll, z, yc - 0.12), 0.16, 0.2, 0.012);
    }
    for i in 0..nt {
        let x = ll * (i as f32 + 0.5) / nt as f32;
        let broken = p.ruin > 0.4 && rnd(p.seed, i as u32) < p.ruin * 0.4;
        for (side, z0, dirz) in [(0, 0.0f32, 1.0f32), (1, sl, -1.0)] {
            let z = |d: f32| z0 + dirz * d;
            m.layer = wood;
            // wall post and its corbel
            let post_lo = yc - drop;
            m.beam(at(x, z(0.12), post_lo), at(x, z(0.12), yc - 0.25), 0.2, 0.22, 0.012);
            m.layer = ASHLAR;
            m.bx(at(x, z(0.16), post_lo - 0.14), Vec3::new(0.18, 0.14, 0.18), Quat::IDENTITY, 0.02);
            m.lathe(at(x, z(0.12), post_lo - 0.5), Quat::IDENTITY, &[[0.0, 0.0], [0.1, 0.05], [0.16, 0.22], [0.18, 0.36], [0.0, 0.36]], 8);
            m.layer = wood;
            // hammer beam, hammer post, pendant
            m.beam(at(x, z(0.0), yh), at(x, z(hb + 0.12), yh), 0.2, 0.24, 0.012);
            if broken && side == 1 {
                // the hammer post has dropped and hangs from its beam at a slant
                m.beam(at(x, z(hb), yh - 0.1), at(x + 0.4, z(hb + 0.3), yh - 1.2), 0.16, 0.16, 0.01);
                continue;
            }
            m.beam(at(x, z(hb), yh), at(x, z(hb), yc - 0.2), 0.18, 0.2, 0.012);
            m.lathe(at(x, z(hb + 0.04), yh - 0.62), Quat::IDENTITY, &[[0.0, 0.0], [0.05, 0.06], [0.09, 0.18], [0.06, 0.3], [0.1, 0.42], [0.11, 0.5], [0.08, 0.62], [0.0, 0.62]], 10);
            // arched brace under the hammer beam
            let b0 = yc - drop + 0.3;
            let brace: Vec<Vec3> = (0..=8).map(|k| {
                let th = FRAC_PI_2 * k as f32 / 8.0;
                at(x, z(hb - hb * th.cos()), b0 + (yh - 0.12 - b0) * th.sin())
            }).collect();
            segs_on(m, &brace, 0.14, 0.18);
            // the upper brace from the hammer post to the collar
            let c0 = yh + 0.25;
            let up: Vec<Vec3> = (0..=8).map(|k| {
                let th = FRAC_PI_2 * k as f32 / 8.0;
                at(x, z(hb + (sl * 0.5 - hb) * (1.0 - th.cos())), c0 + (yc - 0.36 - c0) * th.sin())
            }).collect();
            segs_on(m, &up, 0.14, 0.18);
        }
        m.layer = wood;
        if !broken {
            m.beam(at(x, hb, yc - 0.3), at(x, sl - hb, yc - 0.3), 0.18, 0.2, 0.012);
            m.lathe(at(x, sl * 0.5, yc - 0.62), Quat::IDENTITY, &[[0.0, 0.0], [0.06, 0.08], [0.1, 0.2], [0.07, 0.3], [0.0, 0.32]], 10);
        }
    }
}
