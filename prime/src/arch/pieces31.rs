//! Architecture piece generators, part 31: halls of state. Hanging banners, war-room map
//! tables, globes.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Hanging banner: a long heraldic banner hung from the ceiling on a bronze rod and cords,
/// swallow-tailed, with a device sewn on it; the hall-of-state banner. Click a ceiling.
pub fn hanging_banner(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let drop = (p.h - 1.8).clamp(1.5, 9.0);
    let cord = (drop * 0.12).min(0.8);
    let (hw, len) = (0.55 * s, drop - cord);
    let top = q - Y * cord;
    m.layer = BRONZE;
    m.tube(top - fx * (hw + 0.1), top + fx * (hw + 0.1), 0.02 * s, 6);
    for e in [-1.0f32, 1.0] {
        let end = top + fx * (e * (hw + 0.12));
        m.lathe(end - fx * 0.0, Quat::from_rotation_arc(Y, fx * e), &[[0.03 * s, 0.0], [0.04 * s, 0.03 * s], [0.0, 0.07 * s]], 6);
        m.tube(end, q, 0.005, 3);
    }
    // the cloth: strips down the length with a slow sway, a swallow tail at the foot
    let cloth = if p.mat % 2 == 0 { super::pieces4::CLOTH_RED } else { super::pieces4::CLOTH_BLUE };
    m.layer = cloth;
    let rows = 10;
    let sway = |t: f32| fz * ((t * PI).sin() * 0.08 * s + srnd(p.seed, 1) * 0.05 * t);
    let ruined = p.ruin > 0.5;
    for k in 0..rows {
        let (t0, t1) = (k as f32 / rows as f32, (k + 1) as f32 / rows as f32);
        let y0 = top - Y * (len * t0);
        let y1 = top - Y * (len * t1);
        if ruined && k > 6 && rnd(p.seed, k) < 0.6 {
            continue;
        }
        let w0 = hw;
        let w1 = hw;
        let pts = [y0 - fx * w0 + sway(t0), y0 + fx * w0 + sway(t0), y1 + fx * w1 + sway(t1), y1 - fx * w1 + sway(t1)];
        m.poly(&pts, fz);
        m.poly(&[pts[0] - fz * 0.005, pts[3] - fz * 0.005, pts[2] - fz * 0.005, pts[1] - fz * 0.005], -fz);
    }
    // swallow tail
    let foot = top - Y * len + sway(1.0);
    for e in [-1.0f32, 1.0] {
        let pts = [foot + fx * (e * hw), foot, foot + fx * (e * hw * 0.6) - Y * (0.5 * s)];
        m.poly(&pts, fz);
        m.poly(&[pts[0] - fz * 0.005, pts[2] - fz * 0.005, pts[1] - fz * 0.005], -fz);
    }
    // the device: a pale cross or ring sewn on both faces, a border stripe
    m.layer = PLASTER;
    m.tone = 0.8;
    let dc = top - Y * (len * 0.35) + sway(0.35);
    for side in [1.0f32, -1.0] {
        let off = fz * (side * 0.008);
        if p.seed % 2 == 0 {
            m.bx(dc + off, Vec3::new(0.06 * s, 0.4 * s, 0.002), rot, 0.0);
            m.bx(dc + off + Y * (0.12 * s), Vec3::new(0.25 * s, 0.06 * s, 0.002), rot, 0.0);
        } else {
            m.torus(dc + off, Quat::from_rotation_arc(Y, fz), 0.22 * s, 0.03 * s, 0.0, TAU, 20, 3);
        }
        for e in [-1.0f32, 1.0] {
            m.bx(top - Y * (len * 0.5) + fx * (e * (hw - 0.05)) + off + sway(0.5), Vec3::new(0.02, len * 0.48, 0.002), rot, 0.0);
        }
    }
    m.tone = 0.5;
}

/// War-room map table: a heavy table under a painted map of the land, carved markers and
/// banners pinned on it, a pair of dividers, candles.
pub fn map_table(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hl, hw, h) = (1.5 * s, 1.0 * s, 0.85 * s);
    m.layer = OAK;
    m.tone = 0.32;
    m.bx(q + Y * (h - 0.05), Vec3::new(hl, 0.05, hw), rot, 0.015);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        m.lathe(q + fx * (x * (hl - 0.15)) + fz * (z * (hw - 0.15)), Quat::IDENTITY, &[[0.1 * s, 0.0], [0.06 * s, 0.1 * s], [0.08 * s, h * 0.5], [0.05 * s, h - 0.12], [0.08 * s, h - 0.1], [0.0, h - 0.1]], 8);
    }
    m.tone = 0.5;
    // the map: a pale vellum sheet, coastlines and rivers inked on, a darker sea
    m.layer = PLASTER;
    m.tone = 0.78;
    let top = q + Y * h;
    m.bx(top + Y * 0.003, Vec3::new(hl - 0.08, 0.003, hw - 0.08), rot, 0.0);
    m.tone = 0.5;
    m.ao = 0.55;
    let coast: Vec<Vec3> = (0..=20).map(|k| {
        let t = k as f32 / 20.0;
        top + Y * 0.008 + fx * ((t - 0.5) * 2.0 * (hl - 0.2)) + fz * ((t * 7.0 + p.seed as f32).sin() * 0.25 * s - 0.2 * s)
    }).collect();
    for w in coast.windows(2) {
        m.beam(w[0], w[1], 0.012, 0.002, 0.0);
    }
    for r in 0..2 {
        let river: Vec<Vec3> = (0..=10).map(|k| {
            let t = k as f32 / 10.0;
            top + Y * 0.008 + fx * ((r as f32 - 0.5) * hl * 0.8 + (t * 4.0).sin() * 0.1) + fz * (t * (hw - 0.2) - 0.1)
        }).collect();
        for w in river.windows(2) {
            m.beam(w[0], w[1], 0.008, 0.002, 0.0);
        }
    }
    m.ao = 1.0;
    // markers: little towers and pinned flags
    for k in 0..7 {
        let c = top + fx * (srnd(p.seed, 10 + k) * (hl - 0.3)) + fz * (srnd(p.seed, 20 + k) * (hw - 0.3)) + Y * 0.006;
        if k % 2 == 0 {
            m.layer = if k % 4 == 0 { BRONZE } else { IRON };
            m.lathe(c, Quat::IDENTITY, &[[0.03 * s, 0.0], [0.025 * s, 0.06 * s], [0.035 * s, 0.07 * s], [0.035 * s, 0.09 * s], [0.0, 0.09 * s]], 8);
        } else {
            m.layer = IRON;
            m.tube(c, c + Y * (0.16 * s), 0.004, 3);
            m.layer = if k % 3 == 0 { super::pieces4::CLOTH_BLUE } else { super::pieces4::CLOTH_RED };
            let f = c + Y * (0.16 * s);
            m.poly(&[f, f + fx * (0.07 * s) - Y * (0.02 * s), f - Y * (0.05 * s)], fz);
            m.poly(&[f, f - Y * (0.05 * s), f + fx * (0.07 * s) - Y * (0.02 * s)], -fz);
        }
    }
    // dividers
    m.layer = BRONZE;
    let dv = top + fx * (0.5 * s) + fz * (0.4 * s) + Y * 0.01;
    for e in [-1.0f32, 1.0] {
        m.tube(dv, dv + fx * (0.12 * s) + fz * (e * 0.05 * s), 0.004, 3);
    }
    // candles at the corners
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, 1.0)] {
        let c = top + fx * (x * (hl - 0.12)) + fz * (z * (hw - 0.12));
        m.layer = BRONZE;
        m.lathe(c, Quat::IDENTITY, &[[0.06, 0.0], [0.02, 0.03], [0.02, 0.2], [0.05, 0.22], [0.0, 0.23]], 8);
        m.layer = PLASTER;
        m.tone = 0.82;
        m.lathe(c + Y * 0.23, Quat::IDENTITY, &[[0.02, 0.0], [0.02, 0.12], [0.0, 0.125]], 6);
        m.tone = 0.5;
        if p.ruin < 0.6 {
            m.glow = 5.0;
            m.lathe(c + Y * 0.355, Quat::IDENTITY, &[[0.0, 0.0], [0.01, 0.01], [0.012, 0.025], [0.0, 0.05]], 5);
            m.glow = 0.0;
            m.lights.push(c + Y * 0.55);
        }
    }
}

/// Globe: a terrestrial globe in a bronze meridian ring on a turned wooden stand.
pub fn globe(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = OAK;
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(q + d * (0.32 * s), q + d * (0.1 * s) + Y * (0.55 * s), 0.025 * s, 5);
    }
    m.lathe(q + Y * (0.5 * s), Quat::IDENTITY, &[[0.12 * s, 0.0], [0.08 * s, 0.06 * s], [0.06 * s, 0.25 * s], [0.38 * s, 0.32 * s], [0.38 * s, 0.35 * s], [0.0, 0.35 * s]], 12);
    let c = q + Y * (1.2 * s);
    let r = 0.32 * s;
    m.layer = PLASTER;
    m.tone = 0.7;
    let tilt = rot * Quat::from_rotation_z(0.41);
    let prof: Vec<[f32; 2]> = (0..=12).map(|k| { let t = PI * k as f32 / 12.0; [r * t.sin(), -r * t.cos()] }).collect();
    m.lathe(c, tilt, &prof, 18);
    m.tone = 0.5;
    // continents: darker patches on the sphere
    m.layer = OAK;
    m.tone = 0.55;
    for k in 0..6 {
        let a = rnd(p.seed, k) * TAU;
        let b = (rnd(p.seed, 10 + k) - 0.5) * 2.2;
        let d = tilt * Vec3::new(a.cos() * b.cos(), b.sin(), a.sin() * b.cos());
        m.lathe(c + d * (r - 0.004), Quat::from_rotation_arc(Y, d), &[[0.09 * s * (0.6 + 0.6 * rnd(p.seed, 20 + k)), 0.0], [0.0, 0.006]], 7);
    }
    m.tone = 0.5;
    m.layer = BRONZE;
    m.torus(c, tilt * Quat::from_rotation_x(PI * 0.5), r + 0.03 * s, 0.012 * s, 0.0, TAU, 32, 4);
    m.torus(c, rot, r + 0.04 * s, 0.015 * s, 0.0, TAU, 32, 4);
}
