//! Architecture piece generators, part 21: churchyard, chancel and village life. Lychgates,
//! choir stalls, rood screens, fonts, giant roots, market crosses, cannons, hay bales,
//! sundials, water wheels.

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

/// Lychgate: the roofed timber gateway of a churchyard: posts on low stone walls, braced
/// tie beams, a steep tiled roof with carved bargeboards, a coffin rest across the middle.
pub fn lychgate(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, hd, ph) = (1.4 * s, 1.1 * s, 2.2 * s);
    // low stone side walls
    m.layer = MOSSY;
    for side in [-1.0f32, 1.0] {
        m.bx(q + fx * (side * hw) + Y * (0.3 * s), Vec3::new(0.2, 0.3 * s, hd + 0.15), rot, 0.02);
    }
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = q + fx * (sx * hw) + fz * (sz * hd);
            m.beam(c + Y * (0.6 * s), c + Y * ph, 0.16, 0.16, 0.01);
        }
        // wall plate and braces along each side
        let a = q + fx * (sx * hw) - fz * (hd + 0.3) + Y * ph;
        let b = q + fx * (sx * hw) + fz * (hd + 0.3) + Y * ph;
        m.beam(a, b, 0.18, 0.18, 0.01);
        for sz in [-1.0f32, 1.0] {
            let post = q + fx * (sx * hw) + fz * (sz * hd);
            m.beam(post + Y * (ph - 0.6), post + Y * (ph - 0.08) - fz * (sz * 0.5), 0.1, 0.1, 0.008);
        }
    }
    // tie beams across the ends with arched braces
    for sz in [-1.0f32, 1.0] {
        let a = q - fx * (hw + 0.1) + fz * (sz * hd) + Y * (ph + 0.12);
        let b = q + fx * (hw + 0.1) + fz * (sz * hd) + Y * (ph + 0.12);
        m.beam(a, b, 0.16, 0.2, 0.01);
        let arch: Vec<Vec3> = (0..=8).map(|k| {
            let t = k as f32 / 8.0;
            q + fx * ((t - 0.5) * 2.0 * hw) + fz * (sz * hd) + Y * (ph - 0.35 + (t * PI).sin() * 0.3)
        }).collect();
        for w in arch.windows(2) {
            m.beam(w[0], w[1], 0.1, 0.12, 0.006);
        }
    }
    // the roof: two steep tiled slabs, a ridge, bargeboards at both ends
    let ridge = ph + 1.5 * s;
    let roof = super::pieces3::TILE;
    for side in [-1.0f32, 1.0] {
        let lo = q + fx * (side * (hw + 0.45)) + Y * (ph - 0.1);
        let hi = q + Y * ridge;
        let ang = (ridge - ph + 0.1).atan2(hw + 0.45);
        m.layer = roof;
        m.bx((lo + hi) * 0.5, Vec3::new(lo.distance(hi) * 0.5 + 0.05, 0.06, hd + 0.55), rot * Quat::from_rotation_z(-side * ang), 0.01);
    }
    m.lathe(q + Y * (ridge + 0.02) - fz * (hd + 0.55), Quat::from_rotation_arc(Y, fz), &[[0.0, 0.0], [0.09, 0.0], [0.09, 2.0 * (hd + 0.55)], [0.0, 2.0 * (hd + 0.55)]], 8);
    for sz in [-1.0f32, 1.0] {
        let e = q + fz * (sz * (hd + 0.52) - 0.15);
        let mut bb = sub(p, "Bargeboards", vec![e - fx * (hw + 0.45) + Y * (ph - 0.15), e + fx * (hw + 0.45) + Y * (ph - 0.15)], ((ridge - ph) / ((hw + 0.45) * 0.75)).clamp(0.5, 1.6), 5 + (sz > 0.0) as u32);
        bb.mat = p.mat;
        super::pieces20::bargeboards(&bb, m);
    }
    // coffin rest: a stone slab on two blocks across the gateway
    m.layer = MOSSY;
    for sz in [-0.45f32, 0.45] {
        m.bx(q + fz * (sz * s) + Y * (0.22 * s), Vec3::new(0.14, 0.22, 0.1) * s, rot, 0.01);
    }
    m.bx(q + Y * (0.47 * s), Vec3::new(0.32, 0.04, 0.95) * s, rot, 0.01);
}

/// Choir stalls: a run of carved seats with arms, a tall panelled back with tracery under a
/// crocketed canopy, a desk in front; drag along the chancel, facing the left of the drag.
pub fn choir_stalls(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let f = -g.o;
    let rot = yaw_to(f);
    let n = ((g.len / (0.72 * s)).floor() as usize).max(1);
    let sw = g.len / n as f32;
    m.layer = p.layer();
    // platform, back panel, canopy cornice
    m.beam(a + Y * 0.08 + f * 0.35, b + Y * 0.08 + f * 0.35, 0.95, 0.16, 0.01);
    m.beam(a + Y * 1.4 * s - f * 0.05, b + Y * 1.4 * s - f * 0.05, 0.08, 2.6 * s, 0.01);
    m.beam(a + Y * 2.75 * s + f * 0.12, b + Y * 2.75 * s + f * 0.12, 0.42, 0.14, 0.01);
    m.beam(a + Y * 2.62 * s + f * 0.2, b + Y * 2.62 * s + f * 0.2, 0.2, 0.08, 0.006);
    for i in 0..n {
        let c = a + g.d * ((i as f32 + 0.5) * sw);
        // seat and the arm divider at its left
        m.bx(c + f * 0.3 + Y * 0.48, Vec3::new(sw * 0.5 - 0.02, 0.03, 0.22), rot, 0.006);
        m.bx(c + f * 0.3 + Y * 0.25, Vec3::new(sw * 0.5 - 0.05, 0.22, 0.02), rot, 0.004);
        let edge = a + g.d * (i as f32 * sw);
        m.bx(edge + f * 0.28 + Y * 0.42, Vec3::new(0.035, 0.42, 0.26), rot, 0.008);
        m.lathe(edge + f * 0.5 + Y * 0.84, Quat::IDENTITY, &[[0.05, 0.0], [0.06, 0.04], [0.0, 0.1]], 8);
        // tracery arch on the back panel above the seat
        let bc = c + f * 0.0 + Y * (1.6 * s);
        let side = g.d;
        m.ao = 0.45;
        m.bx(bc - Y * (0.25 * s), Vec3::new(sw * 0.33, 0.45 * s, 0.006), rot, 0.0);
        m.ao = 1.0;
        let head: Vec<Vec3> = (0..=8).map(|k| {
            let t = k as f32 / 8.0;
            bc + f * 0.01 + side * ((t - 0.5) * sw * 0.66) + Y * (0.2 * s + pointed(t) * sw * 0.4)
        }).collect();
        m.pipe(&head, 0.016, 4);
        // a crocketed gablet and pinnacle on the canopy over each seat
        let gp = c + f * 0.32 + Y * (2.82 * s);
        let gab = [Vec2::new(-sw * 0.45, 0.0), Vec2::new(sw * 0.45, 0.0), Vec2::new(0.0, 0.45 * s)];
        m.prism(&gab, gp, g.d, Y, f, -0.03, 0.03);
        m.lathe(gp + Y * (0.45 * s), Quat::IDENTITY, &[[0.04, 0.0], [0.05, 0.05], [0.02, 0.12], [0.0, 0.22]], 6);
    }
    // a desk in front
    m.beam(a + f * 0.95 + Y * 0.45, b + f * 0.95 + Y * 0.45, 0.06, 0.9, 0.006);
    m.beam(a + f * 0.88 + Y * 0.92, b + f * 0.88 + Y * 0.92, 0.32, 0.04, 0.004);
}

/// Rood screen: a carved timber screen across the nave: panelled dado, open traceried bays
/// above, a loft along the top with the rood (a great cross) over the middle doorway; drag
/// across the nave.
pub fn rood_screen(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let rot = yaw_to(g.o);
    let h = 3.2 * s;
    let door = 1.7 * s;
    let n = ((g.len / (0.9 * s)).floor() as usize).max(3);
    let bw = g.len / n as f32;
    let mid = g.len * 0.5;
    m.layer = p.layer();
    for i in 0..=n {
        let x = i as f32 * bw;
        if (x - mid).abs() < door * 0.5 - 0.01 {
            continue;
        }
        let c = a + g.d * x;
        m.bx(c + Y * (h * 0.5), Vec3::new(0.06, h * 0.5, 0.08), rot, 0.008);
    }
    for i in 0..n {
        let x0 = i as f32 * bw;
        let xc = x0 + bw * 0.5;
        if (xc - mid).abs() < door * 0.5 {
            continue;
        }
        let c = a + g.d * xc;
        // dado panel
        m.bx(c + Y * 0.62, Vec3::new(0.03, 0.55, bw * 0.5 - 0.06), rot, 0.004);
        m.ao = 0.55;
        m.bx(c + g.o * 0.035 + Y * 0.62, Vec3::new(0.004, 0.42, bw * 0.5 - 0.14), rot, 0.0);
        m.ao = 1.0;
        m.bx(c + Y * 1.2, Vec3::new(0.07, 0.04, bw * 0.5), rot, 0.004);
        // tracery head in the open bay
        let head: Vec<Vec3> = (0..=10).map(|k| {
            let t = k as f32 / 10.0;
            c + g.d * ((t - 0.5) * (bw - 0.12)) + Y * (h - 0.75 * s + pointed(t) * 0.55 * s)
        }).collect();
        m.pipe(&head, 0.03, 5);
        m.tube(c + Y * 1.24, c + Y * (h - 0.75 * s), 0.025, 6);
    }
    // the doorway's arch and the loft
    let dc = a + g.d * mid;
    let arch: Vec<Vec3> = (0..=12).map(|k| {
        let t = k as f32 / 12.0;
        dc + g.d * ((t - 0.5) * door) + Y * (h - 0.9 * s + pointed(t) * 0.7 * s)
    }).collect();
    m.pipe(&arch, 0.06, 6);
    m.beam(a + Y * h, b + Y * h, 1.3, 0.22, 0.01);
    m.beam(a + Y * (h + 0.5) + g.o * 0.62, b + Y * (h + 0.5) + g.o * 0.62, 0.06, 0.9, 0.005);
    m.beam(a + Y * (h + 0.5) - g.o * 0.62, b + Y * (h + 0.5) - g.o * 0.62, 0.06, 0.9, 0.005);
    // the rood: a great cross over the doorway
    let rc = dc + Y * (h + 0.12);
    m.beam(rc, rc + Y * (2.6 * s), 0.16, 0.16, 0.01);
    m.beam(rc + Y * (1.8 * s) - g.d * (0.85 * s), rc + Y * (1.8 * s) + g.d * (0.85 * s), 0.16, 0.16, 0.01);
    m.layer = BRONZE;
    m.torus(rc + Y * (1.8 * s) + g.o * 0.1, Quat::from_rotation_arc(Y, g.o), 0.3 * s, 0.03, 0.0, TAU, 20, 4);
    let _ = FRAC_PI_2;
}

/// Baptismal font: an octagonal carved bowl on a stem and steps under a tall pyramidal
/// wooden cover with pinnacles and a finial.
pub fn font(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw + PI / 8.0);
    let s = p.scale;
    m.layer = p.layer();
    m.lathe(q, rot, &[[0.0, 0.0], [0.95 * s, 0.0], [0.95 * s, 0.15 * s], [0.75 * s, 0.15 * s], [0.75 * s, 0.3 * s], [0.0, 0.3 * s]], 8);
    m.lathe(q + Y * (0.3 * s), rot, &[[0.3 * s, 0.0], [0.22 * s, 0.1 * s], [0.18 * s, 0.55 * s], [0.5 * s, 0.68 * s], [0.55 * s, 1.0 * s], [0.6 * s, 1.05 * s], [0.0, 1.05 * s]], 8);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU + p.yaw + PI / 8.0;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        m.ao = 0.5;
        m.bx(q + d * (0.53 * s) + Y * (1.12 * s), Vec3::new(0.12 * s, 0.1 * s, 0.005), yaw_to(d), 0.0);
        m.ao = 1.0;
    }
    // the cover
    m.layer = OAK;
    let ct = q + Y * (1.35 * s);
    m.lathe(ct, rot, &[[0.0, 0.0], [0.62 * s, 0.0], [0.62 * s, 0.1 * s], [0.0, 0.1 * s]], 8);
    m.frustum(ct + Y * (0.1 * s), Quat::from_rotation_y(p.yaw), Vec2::splat(0.45 * s), Vec2::splat(0.03 * s), 1.6 * s);
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + p.yaw + PI / 4.0;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        m.lathe(ct + d * (0.52 * s) + Y * (0.1 * s), Quat::IDENTITY, &[[0.04 * s, 0.0], [0.04 * s, 0.3 * s], [0.06 * s, 0.34 * s], [0.0, 0.6 * s]], 6);
    }
    m.layer = BRONZE;
    m.lathe(ct + Y * (1.68 * s), Quat::IDENTITY, &[[0.03 * s, 0.0], [0.06 * s, 0.05 * s], [0.02 * s, 0.1 * s], [0.0, 0.25 * s]], 8);
}

/// Giant roots: great gnarled roots snaking over the ground and ruins, arching up out of the
/// earth and diving back in, smaller roots branching off; drag along the ground.
pub fn giant_roots(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let s = p.scale;
    m.layer = p.layer();
    let n = p.pts.len();
    // the main root: resample the drag finely, lift it in arcs, taper toward the end
    let mut main: Vec<(Vec3, f32)> = Vec::new();
    let total: f32 = p.pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>().max(0.5);
    let mut acc = 0.0;
    for i in 0..n - 1 {
        let (a, b) = (p.pts[i], p.pts[i + 1]);
        let seg = a.distance(b);
        let k = ((seg / 0.5).ceil() as usize).max(1);
        for j in 0..k {
            let t = j as f32 / k as f32;
            let d = acc + seg * t;
            let u = d / total;
            let side = Vec3::new(-(b.z - a.z), 0.0, b.x - a.x).normalize_or(Vec3::X);
            let wave = (d * 1.3 + rnd(p.seed, 1) * 6.0).sin() * 1.4;
            let lift = ((d * 0.95 + rnd(p.seed, 2) * 6.0).sin() * 0.7 + 0.3).max(-0.25) * 1.3 * s;
            let r = (0.65 * (1.0 - 0.65 * u)) * s;
            main.push((a.lerp(b, t) + side * (wave * 0.5 * s) + Y * lift, r));
        }
        acc += seg;
    }
    if let Some(l) = p.pts.last() {
        main.push((*l - Y * 0.3, 0.12 * s));
    }
    for w in main.windows(2) {
        let ((a, ra), (b, rb)) = (w[0], w[1]);
        m.tone = 0.38 + 0.1 * rnd(p.seed, (a.x * 7.0 + a.z * 3.0) as i32 as u32);
        m.lathe(a, Quat::from_rotation_arc(Y, (b - a).normalize_or(Y)), &[[ra, 0.0], [(ra + rb) * 0.5 * 1.04, a.distance(b) * 0.5], [rb, a.distance(b)]], 9);
    }
    m.tone = 0.5;
    // branches
    for (k, i) in (2..main.len().saturating_sub(2)).step_by(3).enumerate() {
        let (a, ra) = main[i];
        let dir0 = (main[i + 1].0 - a).normalize_or(Vec3::X);
        let side = Vec3::new(-dir0.z, 0.0, dir0.x) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let len = (1.5 + 2.0 * rnd(p.seed, 100 + k as u32)) * s;
        let pts: Vec<Vec3> = (0..=6).map(|j| {
            let t = j as f32 / 6.0;
            a + (side * 0.8 + dir0 * 0.4).normalize() * (len * t) + Y * ((t * PI).sin() * 0.7 * s - t * (a.y - p.pts[0].y + 0.5).max(0.3))
        }).collect();
        for (j, w) in pts.windows(2).enumerate() {
            let r0 = ra * 0.45 * (1.0 - j as f32 / 6.0);
            let r1 = ra * 0.45 * (1.0 - (j + 1) as f32 / 6.0) + 0.02;
            m.lathe(w[0], Quat::from_rotation_arc(Y, (w[1] - w[0]).normalize_or(Y)), &[[r0, 0.0], [r1, w[0].distance(w[1])]], 7);
        }
    }
}

/// Market cross: a stepped octagonal base, a socket stone and a tall tapering shaft with a
/// little gabled lantern head and a cross on top: the heart of a town square.
pub fn market_cross(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let oct = Quat::from_rotation_y(p.yaw + PI / 8.0);
    let s = p.scale;
    m.layer = p.layer();
    for k in 0..3 {
        let r = (1.6 - 0.45 * k as f32) * s;
        m.lathe(q + Y * (0.22 * k as f32 * s), oct, &[[0.0, 0.0], [r, 0.0], [r, 0.22 * s], [0.0, 0.22 * s]], 8);
    }
    let b = q + Y * (0.66 * s);
    m.bx(b + Y * (0.3 * s), Vec3::new(0.42, 0.3, 0.42) * s, Quat::from_rotation_y(p.yaw), 0.04);
    m.lathe(b + Y * (0.6 * s), oct, &[[0.2 * s, 0.0], [0.17 * s, 0.1 * s], [0.12 * s, 3.4 * s], [0.18 * s, 3.5 * s], [0.0, 3.55 * s]], 8);
    // lantern head: a block with four little niches and gablets
    let hd = b + Y * (4.15 * s);
    m.bx(hd + Y * (0.25 * s), Vec3::new(0.22, 0.25, 0.22) * s, Quat::from_rotation_y(p.yaw), 0.01);
    for k in 0..4 {
        let a = p.yaw + k as f32 * FRAC_PI_2;
        let d = Vec3::new(a.sin(), 0.0, a.cos());
        let side = Vec3::new(-d.z, 0.0, d.x);
        m.ao = 0.3;
        m.bx(hd + d * (0.222 * s) + Y * (0.24 * s), Vec3::new(0.09 * s, 0.15 * s, 0.004), yaw_to(d), 0.0);
        m.ao = 1.0;
        let gab = [Vec2::new(-0.22 * s, 0.0), Vec2::new(0.22 * s, 0.0), Vec2::new(0.0, 0.25 * s)];
        m.prism(&gab, hd + Y * (0.5 * s), side, Y, d, 0.16 * s, 0.24 * s);
    }
    m.frustum(hd + Y * (0.5 * s), Quat::from_rotation_y(p.yaw), Vec2::splat(0.2 * s), Vec2::splat(0.02 * s), 0.45 * s);
    let ct = hd + Y * (0.95 * s);
    m.beam(ct, ct + Y * (0.7 * s), 0.08 * s, 0.08 * s, 0.006);
    let d = Quat::from_rotation_y(p.yaw) * Vec3::X;
    m.beam(ct + Y * (0.45 * s) - d * (0.25 * s), ct + Y * (0.45 * s) + d * (0.25 * s), 0.08 * s, 0.08 * s, 0.006);
}

/// Cannon: a banded bronze barrel with a cascabel on a wooden field carriage with spoked
/// wheels, a pyramid of shot beside it.
pub fn cannon(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let r = 0.55 * s;
    let axle = q + Y * r;
    // carriage cheeks and trail
    m.layer = OAK;
    for side in [-1.0f32, 1.0] {
        let cheek = [Vec2::new(-0.35, 0.0), Vec2::new(0.55, 0.0), Vec2::new(0.45, 0.45), Vec2::new(-0.1, 0.62), Vec2::new(-0.35, 0.5)].map(|v| v * s);
        m.prism(&cheek, axle - Y * (0.15 * s) + fx * (side * 0.22 * s), fz, Y, fx, -0.05 * s, 0.05 * s);
    }
    m.beam(axle - Y * (0.1 * s) - fz * (0.3 * s), q + Y * 0.08 - fz * (1.7 * s), 0.3 * s, 0.14 * s, 0.01);
    m.layer = IRON;
    m.tube(axle - fx * (0.42 * s), axle + fx * (0.42 * s), 0.04 * s, 8);
    for side in [-1.0f32, 1.0] {
        let c = axle + fx * (side * 0.38 * s);
        let wr = rot * Quat::from_rotation_z(FRAC_PI_2);
        m.layer = IRON;
        m.torus(c, wr, r, 0.03 * s, 0.0, TAU, 24, 4);
        m.layer = OAK;
        m.torus(c, wr, r - 0.045 * s, 0.035 * s, 0.0, TAU, 24, 4);
        for k in 0..10 {
            let a = k as f32 / 10.0 * TAU;
            m.tube(c, c + wr * Vec3::new(a.cos(), 0.0, a.sin()) * (r - 0.06 * s), 0.02 * s, 4);
        }
        m.lathe(c - wr * (Y * 0.07 * s), wr, &[[0.08 * s, 0.0], [0.08 * s, 0.14 * s]], 8);
    }
    // barrel along +fz, elevated a little
    m.layer = p.layer();
    let br = rot * Quat::from_rotation_x(FRAC_PI_2 - 0.08);
    let base = axle + Y * (0.32 * s) - fz * (0.55 * s);
    m.lathe(base, br, &[[0.0, 0.0], [0.08 * s, -0.02 * s], [0.2 * s, 0.05 * s], [0.21 * s, 0.25 * s], [0.18 * s, 0.3 * s], [0.18 * s, 0.75 * s], [0.16 * s, 0.8 * s], [0.14 * s, 1.55 * s], [0.17 * s, 1.6 * s], [0.17 * s, 1.72 * s], [0.08 * s, 1.72 * s], [0.08 * s, 1.6 * s]], 14);
    m.lathe(base - br * (Y * 0.12 * s), br, &[[0.0, 0.0], [0.05 * s, 0.02 * s], [0.04 * s, 0.08 * s], [0.0, 0.12 * s]], 8);
    m.ao = 0.1;
    m.lathe(base + br * (Y * 1.721 * s), br, &[[0.075 * s, 0.0], [0.0, 0.002]], 10);
    m.ao = 1.0;
    // shot pyramid
    m.layer = IRON;
    let pile = q + fx * (1.0 * s) + fz * (0.3 * s);
    let br2 = 0.07 * s;
    for (lvl, cnt) in [(0usize, 3usize), (1, 2), (2, 1)] {
        for i in 0..cnt {
            for j in 0..cnt {
                let o = Vec3::new((i as f32 - (cnt - 1) as f32 * 0.5) * br2 * 2.0, br2 + lvl as f32 * br2 * 1.42, (j as f32 - (cnt - 1) as f32 * 0.5) * br2 * 2.0);
                let sph: Vec<[f32; 2]> = (0..=6).map(|k| { let t = PI * k as f32 / 6.0; [br2 * t.sin(), br2 * (1.0 - t.cos())] }).collect();
                m.lathe(pile + rot * o - Y * br2, Quat::IDENTITY, &sph, 8);
            }
        }
    }
}

/// Hay bales: stacked rectangular bales tied with twine, and a round stack beside them.
pub fn hay_bales(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let (bl, bw, bh) = (0.9 * s, 0.45 * s, 0.38 * s);
    let layout: [(f32, f32, f32, f32); 7] = [(-0.5, 0.0, 0.0, 0.0), (0.45, 0.0, 0.0, 0.05), (-0.5, 0.0, 0.5, -0.04), (0.45, 0.0, 0.5, 0.02), (0.0, 1.0, 0.25, 0.1), (-0.05, 1.0, -0.25, -0.06), (0.0, 2.0, 0.0, 0.2)];
    for (k, (x, lvl, z, yw)) in layout.iter().enumerate() {
        if *lvl >= 2.0 && p.seed % 2 == 0 {
            continue;
        }
        let r = rot * Quat::from_rotation_y(*yw + srnd(p.seed, k as u32) * 0.05);
        let c = q + rot * Vec3::new(x * bl, bh * 0.5 + lvl * bh, z * bw * 2.0);
        m.layer = BURLAP;
        m.tone = 0.62 + 0.12 * rnd(p.seed, 10 + k as u32);
        m.bx(c, Vec3::new(bl * 0.5, bh * 0.5, bw * 0.5), r, 0.05 * s);
        m.layer = TIMBER;
        m.tone = 0.3;
        for t in [-0.25f32, 0.25] {
            m.bx(c + r * Vec3::new(t * bl, 0.0, 0.0), Vec3::new(0.012, bh * 0.5 + 0.004, bw * 0.5 + 0.004), r, 0.0);
        }
    }
    m.tone = 0.5;
    // the round stack
    m.layer = BURLAP;
    m.tone = 0.58;
    let rs = q + rot * Vec3::new(-1.9 * s, 0.0, 0.2 * s);
    m.lathe(rs, Quat::IDENTITY, &[[0.0, 0.0], [0.95 * s, 0.0], [1.05 * s, 0.6 * s], [0.95 * s, 1.3 * s], [0.6 * s, 1.85 * s], [0.15 * s, 2.15 * s], [0.0, 2.2 * s]], 14);
    m.tone = 0.5;
    m.layer = TIMBER;
    m.tube(rs + Y * (2.0 * s), rs + Y * (2.6 * s), 0.03 * s, 5);
}

/// Sundial: a baluster pedestal on a step with a carved dial plate and a bronze gnomon.
pub fn sundial(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.08 * s), Vec3::new(0.55, 0.08, 0.55) * s, rot, 0.02);
    m.lathe(q + Y * (0.16 * s), Quat::IDENTITY, &[[0.22 * s, 0.0], [0.2 * s, 0.06 * s], [0.12 * s, 0.12 * s], [0.18 * s, 0.4 * s], [0.12 * s, 0.75 * s], [0.1 * s, 0.82 * s], [0.0, 0.82 * s]], 10);
    let top = q + Y * (0.98 * s);
    m.bx(top + Y * (0.03 * s), Vec3::new(0.3, 0.03, 0.3) * s, rot, 0.01);
    m.ao = 0.4;
    for k in 0..13 {
        let a = -FRAC_PI_2 + PI * k as f32 / 12.0;
        let d = fx * a.sin() + fz * a.cos();
        m.bx(top + Y * (0.062 * s) + d * (0.2 * s), Vec3::new(0.004, 0.002, 0.06) * s, yaw_to(d), 0.0);
    }
    m.ao = 1.0;
    m.layer = BRONZE;
    let tri = [Vec2::new(0.0, 0.0), Vec2::new(0.22 * s, 0.0), Vec2::new(0.0, 0.17 * s)];
    m.prism(&tri, top + Y * (0.06 * s) - fz * (0.05 * s), fz, Y, fx, -0.006, 0.006);
}

/// Water wheel: a great timber mill wheel turning beside a wall (paddles between two rims,
/// spokes, an iron hub on an axle into the wall), fed by a flume over the top.
pub fn water_wheel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let r = 2.2 * s;
    let wd = 0.8 * s;
    let c = q + n * (0.4 + wd * 0.5) + Y * 0.0;
    let ring = Quat::from_rotation_arc(Y, n);
    m.layer = p.layer();
    for side in [-1.0f32, 1.0] {
        let rc = c + n * (side * wd * 0.5);
        m.torus(rc, ring, r, 0.06 * s, 0.0, TAU, 40, 5);
        m.torus(rc, ring, r * 0.82, 0.04 * s, 0.0, TAU, 36, 4);
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU + 0.2;
            let d = u * a.cos() + Y * a.sin();
            m.beam(rc + d * (0.25 * s), rc + d * (r * 0.98), 0.1 * s, 0.1 * s, 0.008);
        }
    }
    let np = 24;
    for k in 0..np {
        let a = k as f32 / np as f32 * TAU;
        let d = u * a.cos() + Y * a.sin();
        let pc = c + d * (r * 0.92);
        let side = n.cross(d).normalize_or(u);
        let rr = Quat::from_mat3(&bevy::math::Mat3::from_cols(side, d, n));
        if p.ruin > 0.3 && rnd(p.seed, k as u32) < p.ruin * 0.4 {
            continue;
        }
        m.bx(pc, Vec3::new(0.025, r * 0.1, wd * 0.5), rr, 0.004);
    }
    m.layer = IRON;
    m.tube(q - n * 0.1, c + n * (wd * 0.5 + 0.25), 0.11 * s, 10);
    m.layer = p.layer();
    m.bx(q + n * 0.08, Vec3::new(0.25 * s, 0.3 * s, 0.08), yaw_to(n), 0.01);
    m.layer = IRON;
    m.lathe(c - n * (wd * 0.5 + 0.08), ring, &[[0.28 * s, 0.0], [0.28 * s, wd + 0.16], [0.0, wd + 0.16]], 10);
    // flume: a trough on trestles over the top of the wheel
    m.layer = TIMBER;
    let fl0 = c + Y * (r + 0.45 * s) - u * (r + 1.8 * s);
    let fl1 = c + Y * (r + 0.4 * s) - u * (0.2 * s);
    m.beam(fl0, fl1, wd * 0.9, 0.08, 0.005);
    for side in [-1.0f32, 1.0] {
        m.beam(fl0 + n * (side * wd * 0.45) + Y * 0.15, fl1 + n * (side * wd * 0.45) + Y * 0.15, 0.05, 0.3, 0.004);
    }
    for t in [0.15f32, 0.6] {
        let tp = fl0.lerp(fl1, t);
        // trestle legs run down past the wheel's foot into the ground or the stream bed
        m.beam(tp, Vec3::new(tp.x, c.y - r - 1.5, tp.z), 0.12, 0.12, 0.008);
    }
}
