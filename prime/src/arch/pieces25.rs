//! Architecture piece generators, part 25: relics of the fallen. Candle niches, iron cages,
//! pyres, colossal swords driven into the earth, sword graves.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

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

/// A straight sword: blade (a flat lozenge prism), crossguard, grip and pommel, from `base`
/// (the tip end) along `dir`, flat in the plane holding `side`.
fn sword(m: &mut Mb, tip: Vec3, dir: Vec3, side: Vec3, len: f32, broken: f32) {
    let up = dir.normalize_or(Y);
    let flat = side.normalize_or(Vec3::X);
    let nrm = up.cross(flat).normalize_or(Vec3::Z);
    let blade_len = len * 0.72 * (1.0 - broken);
    let w = len * 0.045;
    let start = tip + up * (len * 0.72 * broken);
    let blade = [Vec2::new(0.0, 0.0), Vec2::new(w, w * 2.0), Vec2::new(w * 0.9, blade_len), Vec2::new(-w * 0.9, blade_len), Vec2::new(-w, w * 2.0)];
    let blade = if broken > 0.0 { [Vec2::new(-w * 0.7, 0.0), Vec2::new(w, w * 0.6), Vec2::new(w * 0.9, blade_len), Vec2::new(-w * 0.9, blade_len), Vec2::new(-w, w * 0.2)] } else { blade };
    m.prism(&blade, start, flat, up, nrm, -w * 0.12, w * 0.12);
    let guard = tip + up * (len * 0.72);
    m.beam(guard - flat * (len * 0.13), guard + flat * (len * 0.13), len * 0.03, len * 0.03, len * 0.004);
    m.tube(guard, guard + up * (len * 0.2), len * 0.018, 6);
    let pm = guard + up * (len * 0.22);
    let prof: Vec<[f32; 2]> = (0..=6).map(|k| { let t = PI * k as f32 / 6.0; [len * 0.035 * t.sin(), len * 0.035 * (1.0 - t.cos())] }).collect();
    m.lathe(pm - up * (len * 0.035), Quat::from_rotation_arc(Y, up), &prof, 8);
}

/// Candle niche: a small round-headed recess in a wall crowded with candles, wax pooled and
/// running over its sill.
pub fn candle_niche(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let face = Quat::from_rotation_arc(Y, n);
    let (hw, h) = (0.32 * s, 0.6 * s);
    m.layer = p.layer();
    // surround: jambs, a round head, a projecting sill
    for side in [-1.0f32, 1.0] {
        m.bx(q + n * 0.04 + u * (side * (hw + 0.06 * s)) + Y * (h * 0.5), Vec3::new(0.06 * s, h * 0.5, 0.04), rot, 0.01);
    }
    m.torus(q + n * 0.04 + Y * h, face, hw + 0.06 * s, 0.05 * s, 0.0, PI, 14, 4);
    m.bx(q + n * 0.08 + Y * (-0.04 * s), Vec3::new(hw + 0.12 * s, 0.04 * s, 0.1), rot, 0.01);
    m.ao = 0.25;
    m.bx(q + n * 0.004 + Y * (h * 0.5), Vec3::new(hw, h * 0.5, 0.004), rot, 0.0);
    m.lathe(q + n * 0.004 + Y * h, face, &[[hw, 0.0], [0.0, 0.001]], 12);
    m.ao = 1.0;
    // candles on the sill, wax drips over its edge
    let mut c = sub(p, "Candles", vec![q + n * 0.08], 0.7 * s, 3);
    c.seed = p.seed;
    super::pieces2::candles(&c, m);
    m.layer = PLASTER;
    m.tone = 0.82;
    for k in 0..4 {
        let x = srnd(p.seed, 40 + k) * hw;
        let len = (0.06 + 0.12 * rnd(p.seed, 50 + k)) * s;
        let top = q + n * 0.175 + u * x - Y * (0.03 * s);
        m.lathe(top - Y * len, Quat::IDENTITY, &[[0.0, 0.0], [0.012 * s, 0.01 * s], [0.01 * s, len], [0.0, len + 0.002]], 5);
    }
    m.tone = 0.5;
}

/// Iron cage: a standing barred cage with a hinged door on a stone floor slab, chains at its
/// corners; the door hangs open when ruined.
pub fn iron_cage(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, h) = (1.0 * s, 2.3 * s);
    m.layer = MOSSY;
    m.bx(q + Y * 0.06, Vec3::new(hw + 0.1, 0.06, hw + 0.1), rot, 0.01);
    m.layer = p.layer();
    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for (cx, cz) in corners {
        m.bx(q + fx * (cx * hw) + fz * (cz * hw) + Y * (0.12 + h * 0.5), Vec3::new(0.04, h * 0.5, 0.04), rot, 0.004);
    }
    for y in [0.15f32, h * 0.5 + 0.12, h + 0.1] {
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            let pa = q + fx * (a.0 * hw) + fz * (a.1 * hw) + Y * y;
            let pb = q + fx * (b.0 * hw) + fz * (b.1 * hw) + Y * y;
            m.beam(pa, pb, 0.035, 0.035, 0.0);
        }
    }
    let open = p.ruin > 0.5;
    let nb = 7;
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let pa = q + fx * (a.0 * hw) + fz * (a.1 * hw);
        let pb = q + fx * (b.0 * hw) + fz * (b.1 * hw);
        for i in 1..nb {
            let t = i as f32 / nb as f32;
            let x = pa.lerp(pb, t);
            if k == 2 && (2..5).contains(&i) {
                continue;
            }
            m.tube(x + Y * 0.15, x + Y * (h + 0.1), 0.014 * s, 4);
        }
    }
    // the door on the +z side (bars 2..4), swung open when ruined
    let hinge = q + fx * (hw * (1.0 - 2.0 * 2.0 / nb as f32)) + fz * hw;
    let dw = hw * 2.0 * 3.0 / nb as f32;
    let swing = if open { Quat::from_rotation_y(-1.2) } else { Quat::IDENTITY };
    let dir = swing * -fx;
    for i in 0..4 {
        let x = hinge + dir * (dw * i as f32 / 3.0);
        m.tube(x + Y * 0.2, x + Y * (h * 0.92), 0.014 * s, 4);
    }
    for y in [0.2f32, h * 0.5, h * 0.92] {
        m.beam(hinge + Y * y, hinge + dir * dw + Y * y, 0.03, 0.03, 0.0);
    }
    // a padlock and roof chains
    m.bx(hinge + dir * dw + Y * (h * 0.5) + fz * 0.03, Vec3::new(0.05, 0.06, 0.02) * s, rot, 0.004);
    for (cx, cz) in corners {
        let c = q + fx * (cx * hw) + fz * (cz * hw) + Y * (h + 0.1);
        m.chain(c, q + Y * (h + 1.4 * s), 0.0, 0.06 * s, 0.008 * s);
    }
}

/// Pyre: a stake rising from a stacked square of logs and kindling, burning (fire, light,
/// smoke-dark logs) unless ruined, when it's a charred heap.
pub fn pyre(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let burnt = p.ruin > 0.5;
    m.layer = TIMBER;
    m.tone = if burnt { 0.12 } else { 0.38 };
    for layer in 0..6 {
        let y = 0.08 * s + layer as f32 * 0.17 * s;
        let shrink = 1.0 - layer as f32 * 0.1;
        let (ax, az) = if layer % 2 == 0 { (fx, fz) } else { (fz, fx) };
        for k in 0..4 {
            let off = (k as f32 / 3.0 - 0.5) * 1.5 * s * shrink;
            let c = q + az * off + Y * y;
            let tw = Quat::from_rotation_y(srnd(p.seed, layer * 10 + k) * 0.12);
            m.tube(c - tw * ax * (0.95 * s * shrink), c + tw * ax * (0.95 * s * shrink), 0.08 * s, 6);
        }
    }
    m.tone = 0.5;
    // the stake
    m.layer = OAK;
    m.tube(q + Y * 0.1, q + Y * (3.4 * s), 0.09 * s, 7);
    m.beam(q + Y * (2.6 * s) - fx * (0.5 * s), q + Y * (2.6 * s) + fx * (0.5 * s), 0.1 * s, 0.1 * s, 0.006);
    m.layer = BURLAP;
    m.tone = 0.3;
    for k in 0..3 {
        m.torus(q + Y * ((1.4 + 0.5 * k as f32) * s), Quat::IDENTITY, 0.11 * s, 0.015 * s, 0.0, TAU, 10, 3);
    }
    m.tone = 0.5;
    if !burnt {
        super::pieces2::fire_tongues(m, p.seed, q + Y * (0.9 * s), 0.8 * s, 1.4 * s);
        m.tinted.push((q + Y * (1.6 * s), [1.0, 0.45, 0.15], 14000.0));
        m.lights.push(q + Y * (2.2 * s));
    }
}

/// Colossal sword: the broken blade of a giant's sword driven into the earth at a lean, its
/// guard and grip towering overhead.
pub fn colossal_sword(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let len = 16.0 * s;
    let lean = Quat::from_rotation_z(0.22 + 0.1 * srnd(p.seed, 1)) * Quat::from_rotation_x(0.08 * srnd(p.seed, 2));
    let up = rot * lean * Y;
    let side = rot * lean * Vec3::X;
    m.layer = p.layer();
    // buried a third of the blade deep: the tip is under ground
    let tip = q - up * (len * 0.25);
    sword(m, tip, up, side, len, 0.0);
    // the earth heaved and cracked round the blade
    m.layer = RUBBLE;
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU + rnd(p.seed, 10 + k);
        let r = (0.9 + 0.8 * rnd(p.seed, 20 + k)) * s;
        let c = q + Vec3::new(a.cos(), 0.0, a.sin()) * r;
        let sz = (0.25 + 0.35 * rnd(p.seed, 30 + k)) * s;
        m.bx(c + Y * (sz * 0.3), Vec3::new(sz, sz * 0.55, sz * 0.8), Quat::from_rotation_y(a) * Quat::from_rotation_z(srnd(p.seed, 40 + k) * 0.5), 0.05);
    }
}

/// Sword graves: swords planted in a low mound as grave markers, a helm hung on one, a
/// shield leaning on another.
pub fn sword_graves(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = RUBBLE;
    m.lathe(q - Y * 0.05, Quat::IDENTITY, &[[0.0, 0.0], [1.6 * s, 0.0], [1.2 * s, 0.2 * s], [0.5 * s, 0.32 * s], [0.0, 0.34 * s]], 14);
    let n = 4 + (p.seed % 3) as usize;
    let mut first = Vec3::ZERO;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + rnd(p.seed, k as u32) * 0.6;
        let r = (0.5 + 0.6 * rnd(p.seed, 10 + k as u32)) * s;
        let base = q + rot * Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        let lean = Quat::from_rotation_x(srnd(p.seed, 20 + k as u32) * 0.25) * Quat::from_rotation_z(srnd(p.seed, 30 + k as u32) * 0.25);
        let up = lean * Y;
        let side = Quat::from_rotation_y(rnd(p.seed, 40 + k as u32) * TAU) * Vec3::X;
        let len = (1.2 + 0.3 * rnd(p.seed, 50 + k as u32)) * s;
        m.layer = IRON;
        let broken = if rnd(p.seed, 60 + k as u32) < 0.3 { 0.3 } else { 0.0 };
        sword(m, base - up * (len * 0.3), up, side, len, broken);
        if k == 0 {
            first = base - up * (len * 0.3) + up * (len * 0.98);
        }
    }
    // a helm on the first sword's pommel, a shield against the mound
    m.layer = IRON;
    m.lathe(first - Y * 0.1 * s, Quat::IDENTITY, &[[0.0, 0.0], [0.12 * s, 0.0], [0.13 * s, 0.08 * s], [0.13 * s, 0.22 * s], [0.1 * s, 0.28 * s], [0.0, 0.3 * s]], 12);
    let mut sh = sub(p, "Heraldic Shield", vec![q + rot * Vec3::new(1.0 * s, 0.35 * s, 0.4 * s)], 0.45 * s, 9);
    sh.nrm = (rot * Vec3::new(0.8, 0.5, 0.3)).normalize();
    super::pieces3::shield(&sh, m);
}
