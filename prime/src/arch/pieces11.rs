//! Architecture piece generators, part 11: knight statues, mausoleums, ballistae, barred
//! shortcut doors, drawbridges (walkable), framed portraits.

use super::mesh::*;
use super::pieces::*;
use super::pieces3::SLATE;
use super::pieces4::{CLOTH_BLUE, CLOTH_RED};
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Knight statue: an armoured figure on a plinth, great helm, layered pauldrons, a flared
/// tasset skirt, both gauntlets resting on the pommel of a greatsword planted point-down.
pub fn knight_statue(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let at = |x: f32, y: f32, z: f32| q + fx * (x * s) + Y * (y * s) + fz * (z * s);
    m.layer = p.layer();
    m.bx(at(0.0, 0.1, 0.0), Vec3::new(0.62, 0.1, 0.62) * s, rot, 0.02);
    m.bx(at(0.0, 0.45, 0.0), Vec3::new(0.5, 0.25, 0.5) * s, rot, 0.02);
    m.bx(at(0.0, 0.74, 0.0), Vec3::new(0.56, 0.04, 0.56) * s, rot, 0.015);
    let b = 0.78;
    // legs: sabatons, greaves, poleyns, cuisses
    for sx in [-1.0f32, 1.0] {
        let x = sx * 0.13;
        m.bx(at(x, b + 0.05, 0.06), Vec3::new(0.07, 0.05, 0.14) * s, rot, 0.02);
        m.lathe_s(at(x, b + 0.08, 0.0), rot, Vec3::splat(s), &[[0.065, 0.0], [0.075, 0.2], [0.07, 0.4], [0.075, 0.44]], 12, (0, 0.0));
        m.lathe_s(at(x, b + 0.5, 0.02), rot, Vec3::splat(s), &[[0.0, -0.06], [0.07, -0.03], [0.08, 0.02], [0.05, 0.07], [0.0, 0.08]], 12, (0, 0.0));
        m.lathe_s(at(x, b + 0.55, 0.0), rot, Vec3::splat(s), &[[0.075, 0.0], [0.085, 0.25], [0.09, 0.38]], 12, (0, 0.0));
    }
    // tasset skirt and the torso: breastplate with a ridge, a fauld at the waist
    m.lathe_s(at(0.0, b + 0.82, 0.0), rot, Vec3::new(1.15, 1.0, 0.95) * s, &[[0.3, 0.0], [0.26, 0.12], [0.22, 0.24], [0.2, 0.3]], 28, (10, 0.05));
    m.lathe_s(at(0.0, b + 1.1, 0.0), rot, Vec3::new(1.15, 1.0, 0.82) * s, &[[0.2, 0.0], [0.23, 0.12], [0.26, 0.3], [0.25, 0.45], [0.2, 0.52], [0.0, 0.54]], 24, (0, 0.0));
    m.bx(at(0.0, b + 1.4, 0.2), Vec3::new(0.01, 0.16, 0.03) * s, rot * Quat::from_rotation_x(-0.15), 0.004);
    // pauldrons: two overlapping lames each side
    for sx in [-1.0f32, 1.0] {
        for (k, (yy, rr)) in [(1.62f32, 0.15f32), (1.55, 0.14)].iter().enumerate() {
            let c = at(sx * (0.3 + 0.03 * k as f32), b + *yy, 0.0);
            let tilt = rot * Quat::from_rotation_z(sx * -0.6);
            m.lathe_s(c, tilt, Vec3::new(1.0, 0.6, 1.0) * s, &[[0.0, 0.0], [*rr, 0.0], [*rr * 0.9, 0.08], [*rr * 0.6, 0.14], [0.0, 0.16]], 14, (0, 0.0));
        }
        // arms down and in to the pommel
        m.pipe(&[at(sx * 0.32, b + 1.5, 0.0), at(sx * 0.3, b + 1.18, 0.12), at(sx * 0.07, b + 1.12, 0.3)], 0.065 * s, 8);
    }
    // great helm with a visor slit and a crest
    let helm = at(0.0, b + 1.66, 0.0);
    m.lathe_s(helm, rot, Vec3::new(1.0, 1.0, 1.08) * s, &[[0.0, 0.0], [0.12, 0.0], [0.13, 0.2], [0.12, 0.27], [0.08, 0.31], [0.0, 0.32]], 16, (0, 0.0));
    m.ao = 0.08;
    m.bx(helm + fz * (0.125 * s) + Y * (0.18 * s), Vec3::new(0.09, 0.012, 0.01) * s, rot, 0.0);
    m.ao = 1.0;
    m.prism(&[Vec2::new(-0.01, 0.0), Vec2::new(0.25, 0.0), Vec2::new(0.2, 0.12), Vec2::new(0.0, 0.08)].map(|v| v * s), helm + Y * (0.3 * s) - fz * (0.12 * s), fz, Y, fx, -0.012 * s, 0.012 * s);
    // greatsword planted point-down in front
    let hilt = at(0.0, b + 1.1, 0.34);
    let blade = if p.ruin > 0.5 { 0.6 } else { 1.0 };
    m.tone = 0.42;
    m.bx(hilt - Y * ((0.1 + 0.55 * blade) * s), Vec3::new(0.05, 0.55 * blade, 0.012) * s, rot, 0.004);
    m.bx(hilt - Y * (0.08 * s), Vec3::new(0.24, 0.025, 0.035) * s, rot, 0.006);
    m.tube(hilt - Y * (0.05 * s), hilt + Y * (0.14 * s), 0.025 * s, 6);
    m.lathe(hilt + Y * (0.14 * s), Quat::IDENTITY, &[[0.035 * s, 0.0], [0.05 * s, 0.035 * s], [0.0, 0.08 * s]], 8);
    m.tone = 0.5;
    // a short cloak hanging behind the shoulders
    m.layer = if p.mat % 2 == 0 { CLOTH_RED } else { CLOTH_BLUE };
    let cloak = [Vec2::new(-0.3, 0.0), Vec2::new(0.3, 0.0), Vec2::new(0.36, -1.1), Vec2::new(0.1, -1.18), Vec2::new(-0.12, -1.12), Vec2::new(-0.36, -1.1)];
    m.prism(&cloak.map(|v| v * s), at(0.0, b + 1.58, -0.2), fx, Y, fz, -0.02 * s, 0.01 * s);
}

/// Mausoleum: a little stone temple on two steps, a pediment on two columns, a slate roof,
/// an iron grille in the doorway and an inscription panel.
pub fn mausoleum(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let (hw, hd, wh) = (1.5 * s, 2.0 * s, 2.6 * s);
    let at = |x: f32, y: f32, z: f32| q + fx * x + Y * y + fz * z;
    m.layer = p.layer();
    m.bx(at(0.0, 0.1, 0.25), Vec3::new(hw + 0.5, 0.1, hd + 0.75), rot, 0.02);
    m.bx(at(0.0, 0.3, 0.15), Vec3::new(hw + 0.3, 0.1, hd + 0.5), rot, 0.02);
    let fl = 0.4;
    // walls: back, sides, and the front either side of the doorway
    m.bx(at(0.0, fl + wh * 0.5, -hd + 0.15), Vec3::new(hw, wh * 0.5, 0.15), rot, 0.015);
    for sx in [-1.0f32, 1.0] {
        m.bx(at(sx * (hw - 0.15), fl + wh * 0.5, 0.0), Vec3::new(0.15, wh * 0.5, hd), rot, 0.015);
        m.bx(at(sx * (hw * 0.5 + 0.25), fl + wh * 0.5, hd - 0.15), Vec3::new(hw * 0.5 - 0.25, wh * 0.5, 0.15), rot, 0.015);
    }
    let dw = 0.5 * s;
    m.bx(at(0.0, fl + wh - 0.3, hd - 0.15), Vec3::new(dw + 0.05, 0.3, 0.15), rot, 0.015);
    // entablature, pediment, roof
    m.bx(at(0.0, fl + wh + 0.12, 0.35), Vec3::new(hw + 0.15, 0.12, hd + 0.55), rot, 0.02);
    m.layer = SLATE;
    m.prism(&[Vec2::new(-hw - 0.3, 0.0), Vec2::new(hw + 0.3, 0.0), Vec2::new(0.0, 1.1 * s)], at(0.0, fl + wh + 0.24, 0.0), fx, Y, fz, -hd - 0.3, hd + 0.9);
    m.layer = p.layer();
    m.prism(&[Vec2::new(-hw - 0.15, 0.0), Vec2::new(hw + 0.15, 0.0), Vec2::new(0.0, 0.95 * s)], at(0.0, fl + wh + 0.24, 0.0), fx, Y, fz, hd + 0.62, hd + 0.82);
    // two columns carrying the porch
    for sx in [-1.0f32, 1.0] {
        let mut c = p.clone();
        c.pts = vec![at(sx * (hw - 0.1), fl, hd + 0.62)];
        c.h = wh;
        c.scale = 0.55 * s;
        super::pieces2::column(&c, m);
    }
    // inscription over the door, finials at the pediment corners
    m.ao = 0.5;
    m.bx(at(0.0, fl + wh - 0.3, hd + 0.005), Vec3::new(dw * 0.8, 0.07, 0.005), rot, 0.0);
    m.ao = 1.0;
    for x in [-hw - 0.1, 0.0, hw + 0.1] {
        let mut f = p.clone();
        f.pts = vec![at(x, fl + wh + 0.24 + if x == 0.0 { 0.95 * s } else { 0.0 }, hd + 0.72)];
        f.scale = 0.45 * s;
        super::pieces2::finial(&f, m);
    }
    // dark interior and an iron grille in the doorway
    m.ao = 0.1;
    m.bx(at(0.0, fl + (wh - 0.6) * 0.5, hd - 0.31), Vec3::new(dw, (wh - 0.6) * 0.5, 0.01), rot, 0.0);
    m.ao = 1.0;
    m.layer = IRON;
    let gate_open = p.ruin > 0.5;
    let n = 6;
    for k in 0..=n {
        let x = -dw + 2.0 * dw * k as f32 / n as f32;
        let (bx, bz) = if gate_open { (0.0, x + dw) } else { (x, 0.0) };
        let base = at(if gate_open { -dw } else { bx }, fl, hd - 0.02 + bz);
        m.tube(base, base + Y * (wh - 0.62), 0.014, 5);
    }
}

/// Ballista: a great crossbow on a turntable, bow arms drawn back with the string, a bolt
/// loaded in the groove, a winch at the rear.
pub fn ballista(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    m.lathe(q, Quat::IDENTITY, &[[0.75 * s, 0.0], [0.75 * s, 0.18], [0.0, 0.18]], 20);
    m.layer = TIMBER;
    m.beam(q + Y * 0.18, q + Y * (1.05 * s), 0.22, 0.22, 0.02);
    let pivot = q + Y * (1.1 * s);
    let aim = rot * Quat::from_rotation_x(-0.12);
    let (ax, az) = (aim * Vec3::X, aim * Vec3::Z);
    // the stock
    m.beam(pivot - az * (1.1 * s), pivot + az * (1.5 * s), 0.2, 0.16, 0.015);
    // bow arms swept back, the string to the nut
    let head = pivot + az * (1.25 * s);
    for sx in [-1.0f32, 1.0] {
        let arm: Vec<Vec3> = (0..=8)
            .map(|k| {
                let t = k as f32 / 8.0;
                head + ax * (sx * t * 1.3 * s) - az * (t * t * 0.45 * s) + Y * (0.03 * s)
            })
            .collect();
        m.pipe(&arm, (0.06 - 0.025 * 1.0) * s, 6);
        m.layer = BURLAP;
        m.tone = 0.4;
        m.tube(arm[8], pivot - az * (0.4 * s) + Y * (0.08 * s), 0.008 * s, 4);
        m.tone = 0.5;
        m.layer = TIMBER;
    }
    // the bolt
    m.layer = OAK;
    m.tube(pivot - az * (0.35 * s) + Y * (0.1 * s), pivot + az * (1.6 * s) + Y * (0.1 * s), 0.025 * s, 6);
    m.layer = IRON;
    m.lathe(pivot + az * (1.6 * s) + Y * (0.1 * s), Quat::from_rotation_arc(Y, az), &[[0.04 * s, 0.0], [0.05 * s, 0.03], [0.0, 0.22 * s]], 6);
    m.bx(head, Vec3::new(0.18, 0.12, 0.1) * s, aim, 0.01);
    // winch at the rear
    m.layer = TIMBER;
    let w = pivot - az * (1.0 * s);
    m.tube(w - ax * (0.25 * s), w + ax * (0.25 * s), 0.07 * s, 8);
    m.layer = IRON;
    for sx in [-1.0f32, 1.0] {
        let hub = w + ax * (sx * 0.27 * s);
        for k in 0..4 {
            let a = k as f32 * FRAC_PI_2;
            let d = Y * a.cos() + az * a.sin();
            m.tube(hub, hub + d * (0.25 * s), 0.014 * s, 4);
        }
    }
    let _ = fx;
    let _ = fz;
}

/// Barred shortcut door: a planked door with iron straps and a heavy beam dropped across it
/// in iron brackets (opened from this side only).
pub fn barred_door(p: &Piece, m: &mut Mb) {
    let mut d = p.clone();
    d.ruin = 0.0;
    super::pieces2::door(&d, m);
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.5);
    let hgt = (hi.y - lo.y).max(0.8);
    let z = -(p.w.max(0.25) * 0.5).min(0.3);
    let y = hgt * 0.5;
    let at = |x: f32, yy: f32, zz: f32| lo + u * x + Y * yy + n * (z + zz);
    m.layer = IRON;
    for x in [-0.05f32, wid + 0.05] {
        m.bx(at(x, y, 0.09), Vec3::new(0.05, 0.12, 0.05), yaw_to(n), 0.005);
    }
    m.layer = OAK;
    m.tone = 0.35;
    m.beam(at(-0.25, y, 0.14), at(wid + 0.25, y, 0.14), 0.14, 0.2, 0.02);
    m.tone = 0.5;
}

/// Drawbridge between the gate (first point) and the far bank: a heavy plank deck with
/// iron bands, raised from two chains that run up to the wall over the gate (walkable).
pub fn drawbridge(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(sg) = segs(&[a, b], false).pop() else { return };
    let hw = 1.5 * p.scale;
    m.layer = p.layer();
    let n = ((sg.len / 0.32).ceil() as usize).max(2);
    for k in 0..n {
        let c = a.lerp(b, (k as f32 + 0.5) / n as f32) + Y * 0.06;
        m.tone = 0.32 + 0.22 * rnd(p.seed, k as u32);
        let r = frame_rot(sg.d) * Quat::from_rotation_z(srnd(p.seed, 50 + k as u32) * 0.01);
        m.bx(c, Vec3::new(hw, 0.06, sg.len / n as f32 * 0.5 - 0.006), r, 0.006);
    }
    m.tone = 0.4;
    for side in [-1.0f32, 1.0] {
        let off = sg.o * (side * (hw - 0.12));
        m.beam(a + off - Y * 0.08, b + off - Y * 0.08, 0.2, 0.2, 0.02);
    }
    m.tone = 0.5;
    m.layer = IRON;
    for t in [0.15f32, 0.5, 0.85] {
        let c = a.lerp(b, t);
        m.beam(c - sg.o * hw + Y * 0.125, c + sg.o * hw + Y * 0.125, 0.07, 0.012, 0.002);
    }
    for side in [-1.0f32, 1.0] {
        let end = b + sg.o * (side * (hw - 0.1)) + Y * 0.15;
        let top = a + sg.o * (side * (hw - 0.1)) + Y * (4.2 * p.scale) - sg.d * 0.3;
        m.chain(end, top, sg.len * 0.04, 0.06, 0.012);
        m.torus(end, Quat::from_rotation_arc(Y, sg.o), 0.06, 0.014, 0.0, TAU, 10, 4);
    }
}

/// A framed portrait on a wall: a moulded bronze frame round a dark painted canvas.
pub fn portrait(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let (hw, hh) = (0.45 * s, 0.6 * s);
    m.layer = if p.mat % 2 == 0 { CLOTH_RED } else { CLOTH_BLUE };
    m.tone = 0.1;
    m.ao = 0.55;
    m.bx(q + n * 0.03, Vec3::new(hw, hh, 0.01), yaw_to(n), 0.0);
    m.ao = 1.0;
    m.tone = 0.5;
    m.layer = p.layer();
    let corners = [q - u * hw - Y * hh, q + u * hw - Y * hh, q + u * hw + Y * hh, q - u * hw + Y * hh];
    let pts: Vec<Vec3> = corners.iter().map(|c| *c + n * 0.02).collect();
    let outs: Vec<Vec3> = (0..4)
        .map(|i| {
            let d = (pts[(i + 1) % 4] - pts[i]).normalize();
            d.cross(n).normalize()
        })
        .collect();
    let frames: Vec<(Vec3, Vec3)> = (0..4).map(|i| (-(outs[i] + outs[(i + 3) % 4]).normalize(), n)).collect();
    let mut ring = pts.clone();
    ring.push(pts[0]);
    let mut fr = frames.clone();
    fr.push(frames[0]);
    m.sweep_f(&ring, &fr, &[[-0.02, 0.0], [0.09, 0.0], [0.09, 0.03], [0.07, 0.05], [0.03, 0.06], [-0.02, 0.04]], false, true, false, false);
    let _ = (EulerRot::XYZ, PI);
}
