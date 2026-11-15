//! Architecture piece generators, part 23: chapels, cellars and darker rooms. Bell-cotes,
//! execution blocks, breaking wheels, oubliette grates, wine casks, alchemy tables,
//! wardrobes, reliquaries, prie-dieux, butcher's hooks.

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

/// A small sphere as a lathe.
fn ball(m: &mut Mb, c: Vec3, r: f32, seg: usize) {
    let prof: Vec<[f32; 2]> = (0..=6).map(|k| { let t = PI * k as f32 / 6.0; [r * t.sin(), r * (1.0 - t.cos())] }).collect();
    m.lathe(c - Y * r, Quat::IDENTITY, &prof, seg);
}

/// Bell-cote: the little gable that carries a chapel's bells: a stepped stone wall with two
/// round-arched openings, a bell hung in each, a coped top and a cross.
pub fn bell_cote(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, h, t) = (1.3 * s, 2.6 * s, 0.4 * s);
    m.layer = p.layer();
    // the wall: piers either side and between the openings, a lintel band, a gable top
    for x in [-1.0f32, 0.0, 1.0] {
        let w = if x == 0.0 { 0.18 } else { 0.25 } * s;
        m.bx(q + fx * (x * (hw - w)) + Y * (h * 0.5), Vec3::new(w, h * 0.5, t * 0.5), rot, 0.02);
    }
    m.bx(q + Y * (0.15 * s), Vec3::new(hw, 0.15 * s, t * 0.5 + 0.03), rot, 0.02);
    let span = hw - 0.25 * s - 0.09 * s;
    for side in [-1.0f32, 1.0] {
        let c = q + fx * (side * (0.09 * s + span * 0.5) + 0.0) + Y * (h - span * 0.5 - 0.1 * s);
        // round arch head as voussoirs over each opening
        for j in 0..8 {
            let (a0, a1) = (PI * j as f32 / 8.0, PI * (j + 1) as f32 / 8.0);
            let r0 = span * 0.5;
            let pt = |a: f32, r: f32| Vec2::new(-a.cos() * r, a.sin() * r);
            let poly = [pt(a0, r0), pt(a1, r0), pt(a1, r0 + 0.16 * s), pt(a0, r0 + 0.16 * s)];
            m.tone = 0.44 + 0.1 * rnd(p.seed, j + (side > 0.0) as u32 * 10);
            m.prism(&poly, c, fx, Y, fz, -t * 0.5, t * 0.5);
        }
        m.tone = 0.5;
        // the bell in the opening
        let mut b = sub(p, "Bell", vec![c + Y * (span * 0.5 - 0.05)], 0.55 * s, 5 + (side > 0.0) as u32);
        b.h = span * 0.5 + 0.4;
        super::pieces3::bell(&b, m);
        m.layer = p.layer();
    }
    let top = h + 0.2 * s;
    m.bx(q + Y * (h + 0.1 * s), Vec3::new(hw, 0.12 * s, t * 0.5), rot, 0.01);
    let gab = [Vec2::new(-hw - 0.05, 0.0), Vec2::new(hw + 0.05, 0.0), Vec2::new(0.0, 0.9 * s)];
    m.prism(&gab, q + Y * top, fx, Y, fz, -t * 0.5 - 0.04, t * 0.5 + 0.04);
    m.layer = IRON;
    let ct = q + Y * (top + 0.9 * s);
    m.beam(ct, ct + Y * (0.7 * s), 0.05 * s, 0.05 * s, 0.0);
    m.beam(ct + Y * (0.45 * s) - fx * (0.22 * s), ct + Y * (0.45 * s) + fx * (0.22 * s), 0.05 * s, 0.05 * s, 0.0);
}

/// Execution block: a hewn block of wood, its top scored and stained, a heavy axe bitten into
/// it and a wicker basket at its foot.
pub fn execution_block(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = TIMBER;
    m.tone = 0.32;
    m.bx(q + Y * (0.28 * s), Vec3::new(0.38, 0.28, 0.28) * s, rot, 0.04);
    m.tone = 0.5;
    m.ao = 0.4;
    m.bx(q + Y * (0.565 * s) + fx * (0.05 * s), Vec3::new(0.16, 0.004, 0.06) * s, rot, 0.0);
    m.ao = 1.0;
    // the axe: haft and a bearded head bitten into the top
    let head = q + Y * (0.6 * s) - fx * (0.1 * s);
    let haft_end = head + fz * (0.75 * s) + Y * (0.35 * s);
    m.layer = OAK;
    m.tube(head, haft_end, 0.022 * s, 6);
    m.layer = IRON;
    let blade = [Vec2::new(-0.02, 0.0), Vec2::new(0.1, -0.05), Vec2::new(0.16, -0.02), Vec2::new(0.16, 0.12), Vec2::new(0.06, 0.05), Vec2::new(-0.02, 0.06)].map(|v| v * (s * 1.4));
    m.prism(&blade, head - Y * (0.06 * s), -fz, Y, fx, -0.012 * s, 0.012 * s);
    // basket
    m.layer = BURLAP;
    m.tone = 0.42;
    let bk = q + fz * (0.6 * s) + fx * (0.15 * s);
    m.lathe(bk, Quat::IDENTITY, &[[0.0, 0.0], [0.2 * s, 0.0], [0.26 * s, 0.25 * s], [0.25 * s, 0.27 * s], [0.21 * s, 0.03 * s]], 12);
    m.tone = 0.5;
}

/// Breaking wheel: a cart wheel raised flat on a tall pole as a warning, chains and rags
/// hanging from its rim.
pub fn breaking_wheel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let h = 4.2 * s;
    let r = 0.8 * s;
    m.layer = TIMBER;
    m.lathe(q, Quat::IDENTITY, &[[0.14 * s, 0.0], [0.11 * s, 0.2 * s], [0.09 * s, h], [0.0, h]], 8);
    m.layer = MOSSY;
    for k in 0..5 {
        let a = rnd(p.seed, k) * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.bx(q + d * (0.25 * s) + Y * (0.08 * s), Vec3::new(0.12, 0.08, 0.1) * s, Quat::from_rotation_y(a), 0.03);
    }
    // the wheel, flat on top, tilted a little
    let c = q + Y * (h + 0.05 * s);
    let tilt = Quat::from_rotation_x(0.12) * Quat::from_rotation_z(-0.08);
    m.layer = OAK;
    m.torus(c, tilt, r, 0.05 * s, 0.0, TAU, 28, 5);
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        m.tube(c, c + tilt * Vec3::new(a.cos(), 0.0, a.sin()) * (r - 0.04 * s), 0.025 * s, 4);
    }
    m.lathe(c - tilt * (Y * 0.08 * s), tilt, &[[0.12 * s, 0.0], [0.12 * s, 0.16 * s]], 8);
    m.layer = IRON;
    for k in 0..3 {
        let a = (k as f32 + rnd(p.seed, 20 + k)) / 3.0 * TAU;
        let top = c + tilt * Vec3::new(a.cos(), 0.0, a.sin()) * r;
        let len = (0.8 + 0.8 * rnd(p.seed, 30 + k)) * s;
        m.chain(top, top - Y * len, 0.0, 0.05 * s, 0.008 * s);
    }
    m.layer = BURLAP;
    m.tone = 0.3;
    for k in 0..2 {
        let a = (k as f32 * 0.5 + 0.2) * TAU;
        let top = c + tilt * Vec3::new(a.cos(), 0.0, a.sin()) * (r * 0.9);
        let side = Vec3::new(-a.sin(), 0.0, a.cos());
        m.poly(&[top - side * 0.12, top + side * 0.12, top + side * 0.08 - Y * (0.7 * s), top - side * 0.1 - Y * (0.6 * s)], Vec3::new(a.cos(), 0.0, a.sin()));
    }
    m.tone = 0.5;
}

/// Oubliette grate: a round iron grate set in a stone ring in the floor over a black pit.
pub fn oubliette_grate(p: &Piece, m: &mut Mb) {
    let q = p.pts[0] + Y * 0.005;
    let s = p.scale;
    let r = 0.75 * s;
    m.layer = p.layer();
    m.lathe(q, Quat::IDENTITY, &[[r, 0.0], [r + 0.3 * s, 0.0], [r + 0.3 * s, 0.06], [r + 0.05, 0.08], [r, 0.04]], 24);
    m.layer = BASALT;
    m.ao = 0.02;
    m.lathe(q + Y * 0.002, Quat::IDENTITY, &[[0.0, 0.0], [r, 0.0], [0.0, 0.001]], 24);
    m.ao = 1.0;
    m.layer = IRON;
    m.torus(q + Y * 0.05, Quat::IDENTITY, r - 0.02, 0.03 * s, 0.0, TAU, 28, 4);
    let n = 7;
    for k in 0..n {
        let x = (k as f32 / (n - 1) as f32 - 0.5) * 2.0 * (r - 0.08);
        let half = (r * r - x * x).max(0.0).sqrt() - 0.02;
        m.beam(q + Vec3::new(x, 0.05, -half), q + Vec3::new(x, 0.05, half), 0.03 * s, 0.03 * s, 0.002);
        m.beam(q + Vec3::new(-half, 0.07, x), q + Vec3::new(half, 0.07, x), 0.025 * s, 0.025 * s, 0.002);
    }
    // a heavy ring to lift it
    m.torus(q + Vec3::new(r * 0.55, 0.1, 0.0), Quat::from_rotation_z(FRAC_PI_2 * 0.2), 0.07 * s, 0.012 * s, 0.0, TAU, 10, 4);
}

/// Wine casks: two great casks lying on timber cradles, bung and tap on the fronts, a few
/// small barrels stacked beside them.
pub fn wine_casks(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let r = 0.62 * s;
    let len = 1.3 * s;
    for k in 0..2 {
        let c = q + fx * ((k as f32 - 0.5) * 1.45 * s) + Y * (r + 0.22 * s);
        m.layer = TIMBER;
        for e in [-1.0f32, 1.0] {
            let cr = c + fz * (e * len * 0.32) - Y * (r + 0.11 * s);
            m.bx(cr, Vec3::new(r * 0.85, 0.11 * s, 0.07 * s), rot, 0.01);
        }
        m.layer = OAK;
        let ax = Quat::from_rotation_arc(Y, fz);
        m.lathe(c - fz * (len * 0.5), ax, &[[0.0, 0.0], [r * 0.86, 0.0], [r * 0.9, 0.04 * s], [r, len * 0.5], [r * 0.9, len - 0.04 * s], [r * 0.86, len], [0.0, len]], 18);
        m.layer = IRON;
        for t in [0.12f32, 0.32, 0.68, 0.88] {
            let rr = r * (0.9 + 0.1 * (1.0 - (t - 0.5).abs() * 2.0)) + 0.008;
            m.torus(c - fz * (len * 0.5) + fz * (len * t), ax, rr, 0.012 * s, 0.0, TAU, 20, 3);
        }
        m.layer = OAK;
        m.tube(c + fz * (len * 0.5) - Y * (r * 0.5), c + fz * (len * 0.5 + 0.12 * s) - Y * (r * 0.5), 0.025 * s, 6);
        m.lathe(c + Y * (r - 0.01), Quat::IDENTITY, &[[0.035 * s, 0.0], [0.03 * s, 0.03 * s], [0.0, 0.035 * s]], 6);
    }
    // small barrels
    for (k, (x, z, y)) in [(1.6f32, 0.3f32, 0.0f32), (1.6, -0.35, 0.0), (1.6, -0.02, 0.62)].iter().enumerate() {
        let b = q + fx * (x * s) + fz * (z * s) + Y * (y * s);
        m.layer = OAK;
        m.lathe(b, Quat::IDENTITY, &[[0.0, 0.0], [0.22 * s, 0.0], [0.26 * s, 0.3 * s], [0.22 * s, 0.6 * s], [0.0, 0.6 * s]], 12);
        m.layer = IRON;
        for t in [0.08f32, 0.52] {
            m.torus(b + Y * (t * s), Quat::IDENTITY, 0.245 * s, 0.01 * s, 0.0, TAU, 14, 3);
        }
        let _ = k;
    }
}

/// Alchemy table: a heavy table crowded with glass flasks and retorts, a little athanor
/// furnace glowing at one end, a mortar and pestle, books and candles.
pub fn alchemy_table(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let top_y = 0.82 * s;
    m.layer = OAK;
    m.tone = 0.35;
    m.bx(q + Y * (top_y - 0.04 * s), Vec3::new(1.0, 0.04, 0.45) * s, rot, 0.01);
    for (x, z) in [(-0.9f32, -0.38f32), (0.9, -0.38), (-0.9, 0.38), (0.9, 0.38)] {
        m.bx(q + fx * (x * s) + fz * (z * s) + Y * (top_y * 0.5 - 0.04 * s), Vec3::new(0.05, top_y * 0.5 - 0.04 * s, 0.05) * s + Vec3::new(0.0, 0.0, 0.0), rot, 0.008);
    }
    m.bx(q + Y * (0.2 * s), Vec3::new(0.9, 0.025, 0.38) * s, rot, 0.006);
    m.tone = 0.5;
    let t = |x: f32, z: f32| q + fx * (x * s) + fz * (z * s) + Y * top_y;
    // flasks and retorts
    m.layer = super::pieces6::GLASS;
    for k in 0..6 {
        let c = t(-0.75 + 0.22 * k as f32, -0.18 + 0.12 * srnd(p.seed, k));
        let h = (0.14 + 0.16 * rnd(p.seed, 10 + k)) * s;
        let r = (0.05 + 0.04 * rnd(p.seed, 20 + k)) * s;
        if k % 3 == 0 {
            ball(m, c + Y * r, r * 1.3, 10);
            m.tube(c + Y * (r * 2.2), c + Y * (r * 2.2 + h * 0.6), 0.012 * s, 6);
        } else {
            m.lathe(c, Quat::IDENTITY, &[[0.0, 0.0], [r, 0.0], [r * 1.05, h * 0.5], [r * 0.35, h * 0.75], [r * 0.3, h], [0.0, h]], 10);
        }
    }
    // a retort with its long beak
    let rc = t(0.1, 0.2);
    ball(m, rc + Y * (0.09 * s), 0.1 * s, 12);
    m.tube(rc + Y * (0.16 * s), rc + Y * (0.3 * s) + fx * (0.35 * s), 0.014 * s, 6);
    // athanor: a small brick furnace with a glowing mouth
    m.layer = super::pieces3::BRICK;
    let ath = t(0.75, 0.0);
    m.lathe(ath, Quat::IDENTITY, &[[0.16 * s, 0.0], [0.16 * s, 0.32 * s], [0.1 * s, 0.42 * s], [0.06 * s, 0.6 * s], [0.0, 0.6 * s]], 10);
    let lit = p.ruin < 0.6;
    if lit {
        m.glow = 3.0;
    }
    m.bx(ath + fz * (0.155 * s) + Y * (0.12 * s), Vec3::new(0.06, 0.05, 0.005) * s, rot, 0.0);
    m.glow = 0.0;
    if lit {
        m.tinted.push((ath + fz * 0.4 + Y * 0.2, [1.0, 0.55, 0.25], 1500.0));
    }
    // mortar and pestle, books, candles
    m.layer = MARBLE;
    let mo = t(0.4, 0.25);
    m.lathe(mo, Quat::IDENTITY, &[[0.0, 0.0], [0.07 * s, 0.0], [0.08 * s, 0.07 * s], [0.06 * s, 0.075 * s], [0.0, 0.04 * s]], 10);
    m.tube(mo + Y * (0.04 * s), mo + Y * (0.16 * s) + fx * (0.05 * s), 0.013 * s, 6);
    m.layer = super::pieces4::CLOTH_RED;
    m.tone = 0.35;
    m.bx(t(-0.4, 0.25) + Y * (0.03 * s), Vec3::new(0.12, 0.03, 0.16) * s, rot * Quat::from_rotation_y(0.3), 0.004);
    m.tone = 0.5;
    super::pieces2::candles(&sub(p, "Candles", vec![t(-0.1, 0.28)], 0.6 * s, 7), m);
}

/// Wardrobe: a tall carved cabinet against a wall: panelled doors with iron hinges and a
/// ring pull, a moulded cornice and a plinth.
pub fn wardrobe(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let (hw, h, d) = (0.65 * s, 2.1 * s, 0.32 * s);
    let fy = (q.y / 0.5).floor() * 0.5;
    let base = Vec3::new(q.x, fy, q.z) + n * d;
    m.layer = p.layer();
    m.tone = 0.38;
    m.bx(base + Y * (0.06 * s), Vec3::new(hw + 0.03, 0.06 * s, d + 0.03), rot, 0.01);
    m.bx(base + Y * (h * 0.5 + 0.06 * s), Vec3::new(hw, h * 0.5, d), rot, 0.01);
    m.bx(base + Y * (h + 0.1 * s), Vec3::new(hw + 0.06, 0.05 * s, d + 0.06), rot, 0.01);
    m.bx(base + Y * (h + 0.17 * s), Vec3::new(hw + 0.03, 0.03 * s, d + 0.03), rot, 0.008);
    m.tone = 0.46;
    for side in [-1.0f32, 1.0] {
        for (yc, ph) in [(0.55f32, 0.32f32), (1.45, 0.48)] {
            m.bx(base + n * (d + 0.005) + u * (side * hw * 0.5) + Y * (yc * s), Vec3::new(hw * 0.38, ph * s, 0.012), rot, 0.004);
        }
        m.layer = IRON;
        for yh in [0.4f32, 1.75] {
            m.bx(base + n * (d + 0.02) + u * (side * (hw - 0.12 * s)) + Y * (yh * s), Vec3::new(0.1 * s, 0.015 * s, 0.006), rot, 0.0);
        }
        m.layer = p.layer();
    }
    m.ao = 0.3;
    m.bx(base + n * (d + 0.004) + Y * (h * 0.5 + 0.06 * s), Vec3::new(0.006, h * 0.48, 0.004), rot, 0.0);
    m.ao = 1.0;
    m.layer = IRON;
    m.torus(base + n * (d + 0.03) + u * (0.06 * s) + Y * (1.0 * s), Quat::from_rotation_arc(Y, n), 0.03 * s, 0.006 * s, 0.0, TAU, 10, 3);
    m.tone = 0.5;
}

/// Reliquary: a gilded house-shaped casket on a draped stone stand under a little canopy of
/// candles: the saint's bones nobody may see.
pub fn reliquary(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.45 * s), Vec3::new(0.55, 0.45, 0.35) * s, rot, 0.02);
    m.bx(q + Y * (0.93 * s), Vec3::new(0.6, 0.03, 0.4) * s, rot, 0.01);
    m.layer = super::pieces4::CLOTH_RED;
    m.bx(q + Y * (0.96 * s), Vec3::new(0.62, 0.008, 0.25) * s, rot, 0.0);
    m.poly(&[q + fz * (0.4 * s) + Y * (0.96 * s) - fx * (0.25 * s), q + fz * (0.4 * s) + Y * (0.96 * s) + fx * (0.25 * s), q + fz * (0.41 * s) + Y * (0.55 * s) + fx * (0.22 * s), q + fz * (0.41 * s) + Y * (0.6 * s) - fx * (0.22 * s)], fz);
    // the casket: a chest with a roof, arcaded sides, gems
    m.layer = BRONZE;
    let cb = q + Y * (0.98 * s);
    m.bx(cb + Y * (0.12 * s), Vec3::new(0.34, 0.12, 0.17) * s, rot, 0.006);
    let roof = [Vec2::new(-0.2, 0.0), Vec2::new(0.2, 0.0), Vec2::new(0.0, 0.17)].map(|v| v * s);
    m.prism(&roof, cb + Y * (0.24 * s), fz, Y, fx, -0.36 * s, 0.36 * s);
    m.ao = 0.4;
    for k in 0..4 {
        let x = (k as f32 / 3.0 - 0.5) * 0.5 * s;
        m.bx(cb + fx * x + fz * (0.172 * s) + Y * (0.12 * s), Vec3::new(0.04 * s, 0.07 * s, 0.003), rot, 0.0);
    }
    m.ao = 1.0;
    m.layer = super::pieces6::GLASS;
    m.glow = 0.6;
    for k in 0..5 {
        let x = (k as f32 / 4.0 - 0.5) * 0.6 * s;
        ball(m, cb + fx * x + fz * (0.175 * s) + Y * (0.225 * s), 0.016 * s, 6);
    }
    m.glow = 0.0;
    m.layer = BRONZE;
    for e in [-1.0f32, 1.0] {
        ball(m, cb + fx * (e * 0.36 * s) + Y * (0.43 * s), 0.035 * s, 8);
    }
    // candle stands either side
    for e in [-1.0f32, 1.0] {
        let cs = q + fx * (e * 0.85 * s);
        m.layer = IRON;
        m.lathe(cs, Quat::IDENTITY, &[[0.14 * s, 0.0], [0.05 * s, 0.05 * s], [0.03 * s, 1.1 * s], [0.12 * s, 1.15 * s], [0.0, 1.16 * s]], 8);
        super::pieces2::candles(&sub(p, "Candles", vec![cs + Y * (1.16 * s)], 0.5 * s, 20 + (e > 0.0) as u32), m);
    }
}

/// Prie-dieu: a carved kneeling desk with a cushion and a book rest.
pub fn prie_dieu(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fz = rot * Vec3::Z;
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.08 * s) + fz * (0.18 * s), Vec3::new(0.3, 0.08, 0.14) * s, rot, 0.01);
    m.layer = super::pieces4::CLOTH_RED;
    m.bx(q + Y * (0.18 * s) + fz * (0.18 * s), Vec3::new(0.27, 0.03, 0.12) * s, rot, 0.02);
    m.layer = p.layer();
    m.bx(q + Y * (0.45 * s) - fz * (0.05 * s), Vec3::new(0.3, 0.45, 0.04) * s, rot, 0.008);
    m.bx(q + Y * (0.92 * s) - fz * (0.02 * s), Vec3::new(0.32, 0.02, 0.14) * s, rot * Quat::from_rotation_x(0.35), 0.004);
    m.ao = 0.45;
    m.bx(q + Y * (0.45 * s) - fz * (0.005 * s), Vec3::new(0.2, 0.28, 0.003) * s, rot, 0.0);
    m.ao = 1.0;
}

/// Butcher's hooks: a timber rail on two posts with iron hooks and chains hanging from it,
/// a block and a bucket beneath.
pub fn meat_hooks(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, h) = (1.4 * s, 2.4 * s);
    m.layer = TIMBER;
    for side in [-1.0f32, 1.0] {
        m.beam(q + fx * (side * hw), q + fx * (side * hw) + Y * h, 0.14 * s, 0.14 * s, 0.01);
        m.beam(q + fx * (side * hw) - fz * (0.4 * s), q + fx * (side * hw) + Y * (h * 0.45), 0.08 * s, 0.08 * s, 0.006);
    }
    m.beam(q - fx * (hw + 0.15) + Y * h, q + fx * (hw + 0.15) + Y * h, 0.16 * s, 0.16 * s, 0.01);
    m.layer = IRON;
    for k in 0..6 {
        let x = (k as f32 / 5.0 - 0.5) * 2.0 * (hw - 0.25);
        let top = q + fx * x + Y * (h - 0.08 * s);
        let len = (0.4 + 0.5 * rnd(p.seed, k)) * s;
        m.chain(top, top - Y * len, 0.0, 0.05 * s, 0.007 * s);
        let hk = top - Y * len;
        m.pipe(&[hk, hk - Y * (0.12 * s), hk - Y * (0.2 * s) + fz * (0.06 * s), hk - Y * (0.14 * s) + fz * (0.11 * s)], 0.01 * s, 4);
    }
    m.layer = TIMBER;
    m.tone = 0.3;
    m.lathe(q + fz * (0.5 * s), Quat::IDENTITY, &[[0.3 * s, 0.0], [0.28 * s, 0.6 * s], [0.0, 0.62 * s]], 10);
    m.tone = 0.5;
    m.layer = OAK;
    m.lathe(q + fz * (0.5 * s) + fx * (0.7 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.13 * s, 0.0], [0.16 * s, 0.3 * s], [0.14 * s, 0.31 * s], [0.12 * s, 0.03 * s]], 10);
}
