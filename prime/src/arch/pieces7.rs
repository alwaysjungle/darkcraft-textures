//! Architecture piece generators, part 7: textured dressing props (replacing the old flat
//! coloured primitives): barrels, crates, sack piles, tables, chairs, weapon racks,
//! signposts, hand carts.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

const Y: Vec3 = Vec3::Y;

/// Coopered barrel: bulged staves (fluted lathe), three iron hoops, a lid; tipped over when
/// ruined.
pub fn barrel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let tipped = p.ruin > 0.5;
    let rot = if tipped { Quat::from_rotation_y(p.yaw) * Quat::from_rotation_z(FRAC_PI_2) } else { Quat::from_rotation_y(p.yaw) };
    let base = if tipped { q + Y * (0.3 * s) + rot * (Y * (-0.42 * s)) } else { q };
    m.layer = p.layer();
    let prof: Vec<[f32; 2]> = [[0.25, 0.0], [0.29, 0.15], [0.31, 0.42], [0.29, 0.69], [0.25, 0.84]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
    m.lathe_s(base, rot, Vec3::ONE, &prof, 32, (16, 0.03));
    m.tone = 0.4;
    m.lathe(base + rot * (Y * (0.8 * s)), rot, &[[0.24 * s, 0.0], [0.23 * s, 0.03 * s], [0.0, 0.03 * s]], 16);
    m.tone = 0.5;
    m.layer = IRON;
    for (h, r) in [(0.1f32, 0.275f32), (0.42, 0.315), (0.74, 0.275)] {
        m.torus(base + rot * (Y * (h * s)), rot, r * s, 0.012 * s, 0.0, TAU, 32, 4);
    }
}

/// Plank crate with dark edge battens and a diagonal brace on each side.
pub fn crate_box(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale * (0.85 + 0.3 * rnd(p.seed, 1));
    let rot = Quat::from_rotation_y(p.yaw);
    let h = 0.35 * s;
    m.layer = p.layer();
    m.bx(q + Y * h, Vec3::splat(h - 0.01), rot, 0.01);
    m.layer = TIMBER;
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.bx(q + rot * Vec3::new(sx * (h - 0.02), h, sz * (h - 0.02)), Vec3::new(0.03, h, 0.03), rot, 0.005);
        }
        m.bx(q + rot * Vec3::new(sx * (h - 0.02), 0.03, 0.0), Vec3::new(0.03, 0.03, h), rot, 0.005);
        m.bx(q + rot * Vec3::new(sx * (h - 0.02), 2.0 * h - 0.03, 0.0), Vec3::new(0.03, 0.03, h), rot, 0.005);
        m.bx(q + rot * Vec3::new(0.0, 0.03, sx * (h - 0.02)), Vec3::new(h, 0.03, 0.03), rot, 0.005);
        m.bx(q + rot * Vec3::new(0.0, 2.0 * h - 0.03, sx * (h - 0.02)), Vec3::new(h, 0.03, 0.03), rot, 0.005);
        m.bx(q + rot * Vec3::new(0.0, h, sx * (h + 0.005)), Vec3::new(0.025, h * 1.25, 0.012), rot * Quat::from_rotation_z(0.78 * sx), 0.004);
    }
}

/// Pile of burlap sacks.
pub fn sacks(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    m.layer = BURLAP;
    let n = 3 + p.seed % 3;
    for k in 0..n {
        let a = rnd(p.seed, k) * TAU;
        let r = if k == 0 { 0.0 } else { 0.32 + 0.1 * rnd(p.seed, 10 + k) };
        let up = if k >= 3 { 0.32 } else { 0.0 };
        let c = q + Vec3::new(a.cos() * r, up, a.sin() * r);
        let rot = Quat::from_euler(EulerRot::YXZ, rnd(p.seed, 20 + k) * TAU, 1.3 + srnd(p.seed, 30 + k) * 0.3, 0.0);
        m.tone = 0.12 + 0.1 * rnd(p.seed, 40 + k);
        m.lathe_s(c + Y * 0.18, rot, Vec3::new(1.0, 1.0, 0.75), &[[0.0, -0.3], [0.17, -0.25], [0.21, -0.05], [0.18, 0.18], [0.07, 0.3], [0.05, 0.36], [0.0, 0.37]], 10, (5, 0.05));
    }
    m.tone = 0.5;
}

/// Trestle table: plank top on two trestles with a stretcher.
pub fn table(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    for k in 0..4 {
        let z = (k as f32 - 1.5) * 0.2 * s;
        m.tone = 0.4 + 0.15 * rnd(p.seed, k);
        m.bx(q + Y * (0.78 * s) + fz * z, Vec3::new(1.0 * s, 0.03, 0.098 * s), rot, 0.006);
    }
    m.tone = 0.45;
    for sx in [-0.75f32, 0.75] {
        for sz in [-1.0f32, 1.0] {
            let top = q + fx * (sx * s) + Y * (0.74 * s);
            let foot = top + fz * (sz * 0.32 * s) - Y * (0.74 * s);
            m.beam(foot, top, 0.06, 0.06, 0.008);
        }
        m.bx(q + fx * (sx * s) + Y * (0.72 * s), Vec3::new(0.05, 0.035, 0.36 * s), rot, 0.006);
    }
    m.beam(q - fx * (0.75 * s) + Y * 0.3, q + fx * (0.75 * s) + Y * 0.3, 0.05, 0.07, 0.008);
    m.tone = 0.5;
}

/// Wooden chair with a slatted back.
pub fn chair(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    let tip = if p.ruin > 0.5 { Quat::from_axis_angle(fx, 1.45) } else { Quat::IDENTITY };
    // a ruined chair tips over its front feet (about its middle, the seat and legs went
    // into the floor)
    let piv = if p.ruin > 0.5 { fz * 0.2 } else { Vec3::ZERO };
    let at = |v: Vec3| q + piv + tip * (v - piv);
    m.bx(at(Y * 0.46), Vec3::new(0.22, 0.025, 0.21), tip * rot, 0.006);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = fx * (sx * 0.19) + fz * (sz * 0.18);
            let top = if sz < 0.0 { 1.0 } else { 0.45 };
            m.beam(at(c), at(c + Y * top), 0.04, 0.04, 0.006);
        }
    }
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.12;
        m.bx(at(fx * x - fz * 0.18 + Y * 0.74), Vec3::new(0.035, 0.22, 0.012), tip * rot, 0.004);
    }
    m.bx(at(-fz * 0.18 + Y * 0.98), Vec3::new(0.21, 0.03, 0.02), tip * rot, 0.005);
}

/// Weapon rack: a frame holding spears, a halberd and swords.
pub fn weapon_rack(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        m.beam(q + fx * (sx * 0.8), q + fx * (sx * 0.8) + Y * 1.7, 0.08, 0.08, 0.01);
        m.bx(q + fx * (sx * 0.8) + Y * 0.04, Vec3::new(0.06, 0.04, 0.3), rot, 0.008);
    }
    for y in [0.25f32, 1.2] {
        m.beam(q - fx * 0.8 + Y * y, q + fx * 0.8 + Y * y, 0.06, 0.06, 0.008);
    }
    for k in 0..5 {
        let x = (k as f32 - 2.0) * 0.3 + srnd(p.seed, k) * 0.03;
        if rnd(p.seed, 10 + k) < p.ruin * 0.5 {
            continue;
        }
        let lean = fz * 0.12;
        let foot = q + fx * x + Y * 0.27 - fz * 0.04;
        let top = foot + Y * (1.9 + 0.2 * rnd(p.seed, 20 + k)) + lean;
        m.layer = TIMBER;
        m.tube(foot, top, 0.016, 5);
        m.layer = IRON;
        let d = (top - foot).normalize();
        if k == 2 {
            m.bx(top - d * 0.1 + fx * 0.08, Vec3::new(0.1, 0.12, 0.006), rot, 0.003);
        }
        m.lathe(top, Quat::from_rotation_arc(Y, d), &[[0.018, 0.0], [0.04, 0.05], [0.035, 0.14], [0.0, 0.28]], 5);
    }
    for k in 0..2 {
        let x = 0.25 + k as f32 * 0.3;
        let hilt = q - fx * x + Y * 1.35 + fz * 0.05;
        m.bx(hilt - Y * 0.5, Vec3::new(0.03, 0.48, 0.006), rot, 0.003);
        m.bx(hilt, Vec3::new(0.11, 0.015, 0.02), rot, 0.004);
        m.layer = TIMBER;
        m.tube(hilt, hilt + Y * 0.14, 0.016, 5);
        m.layer = IRON;
    }
}

/// Signpost with two arrow boards.
pub fn signpost(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    m.layer = p.layer();
    m.beam(q - Y * 0.3, q + Y * 2.3, 0.1, 0.1, 0.015);
    for (k, y) in [2.0f32, 1.65].iter().enumerate() {
        let r = rot * Quat::from_rotation_y(if k == 0 { 0.0 } else { 2.4 + srnd(p.seed, 3) * 0.4 });
        let (fx, fz) = (r * Vec3::X, r * Vec3::Z);
        let board = [Vec2::new(-0.1, -0.1), Vec2::new(0.55, -0.1), Vec2::new(0.68, 0.0), Vec2::new(0.55, 0.1), Vec2::new(-0.1, 0.1)];
        m.tone = 0.35 + 0.2 * rnd(p.seed, 5 + k as u32);
        m.prism(&board, q + Y * *y + fz * 0.06, fx, Y, fz, -0.02, 0.02);
    }
    m.tone = 0.5;
}

/// Two-wheeled hand cart: plank bed, side boards, spoked wheels, handles; a wheel off when
/// ruined.
pub fn hand_cart(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let r = 0.42;
    let broken = p.ruin > 0.5;
    let tilt = if broken { Quat::from_axis_angle(fz, 0.25) } else { Quat::IDENTITY };
    let at = |v: Vec3| q + tilt * v;
    m.layer = p.layer();
    for k in 0..5 {
        let x = (k as f32 - 2.0) * 0.16;
        m.tone = 0.38 + 0.18 * rnd(p.seed, k);
        m.bx(at(fx * x + Y * (r + 0.05)), Vec3::new(0.075, 0.025, 0.6), tilt * rot, 0.005);
    }
    for sx in [-1.0f32, 1.0] {
        m.bx(at(fx * (sx * 0.4) + Y * (r + 0.2)), Vec3::new(0.02, 0.13, 0.6), tilt * rot, 0.005);
        m.beam(at(fx * (sx * 0.3) + Y * (r + 0.02) - fz * 0.55), at(fx * (sx * 0.32) + Y * (r + 0.22) - fz * 1.5), 0.05, 0.06, 0.008);
    }
    m.tone = 0.5;
    m.layer = IRON;
    m.tube(at(-fx * 0.55 + Y * r), at(fx * 0.55 + Y * r), 0.025, 6);
    for (k, sx) in [-1.0f32, 1.0].iter().enumerate() {
        let off = broken && k == 1;
        let c = if off { q + fx * (sx * 0.9) + fz * 0.6 + Y * 0.05 } else { at(fx * (sx * 0.52) + Y * r) };
        let wr = if off { Quat::from_rotation_z(FRAC_PI_2) * rot } else { tilt * rot * Quat::from_rotation_z(FRAC_PI_2) };
        m.layer = IRON;
        m.torus(c, wr, r, 0.025, 0.0, TAU, 28, 5);
        m.layer = p.layer();
        m.torus(c, wr, r - 0.04, 0.03, 0.0, TAU, 28, 4);
        for sp in 0..8 {
            let a = sp as f32 / 8.0 * TAU;
            let d = wr * Vec3::new(a.cos(), 0.0, a.sin());
            m.tube(c, c + d * (r - 0.05), 0.015, 4);
        }
        m.lathe(c - wr * (Y * 0.06), wr, &[[0.06, 0.0], [0.06, 0.12]], 8);
    }
}
