//! Architecture piece generators, part 33: households. Canopy beds, bread ovens, spit roasts,
//! grindstones, spinning wheels, scarecrows, beehives, library ladders.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Canopy bed: a four-poster with turned posts, a panelled headboard, a tester hung with
/// curtains tied back at the posts, a thick mattress, bolster and coverlet.
pub fn canopy_bed(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, hl, h) = (0.85 * s, 1.15 * s, 2.3 * s);
    m.layer = OAK;
    m.tone = 0.35;
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let c = q + fx * (x * hw) + fz * (z * hl);
        m.lathe(c, Quat::IDENTITY, &[[0.07 * s, 0.0], [0.05 * s, 0.15 * s], [0.07 * s, 0.4 * s], [0.04 * s, 0.6 * s], [0.045 * s, h - 0.1], [0.06 * s, h - 0.05], [0.0, h]], 8);
    }
    // frame, headboard (at -z), tester
    m.bx(q + Y * (0.3 * s), Vec3::new(hw, 0.08, hl), rot, 0.01);
    m.bx(q - fz * hl + Y * (0.8 * s), Vec3::new(hw - 0.05, 0.45 * s, 0.04), rot, 0.01);
    m.ao = 0.6;
    for x in [-0.5f32, 0.0, 0.5] {
        m.bx(q - fz * (hl - 0.045) + fx * (x * hw) + Y * (0.8 * s), Vec3::new(hw * 0.2, 0.3 * s, 0.004), rot, 0.0);
    }
    m.ao = 1.0;
    m.bx(q + Y * (h + 0.04), Vec3::new(hw + 0.08, 0.06, hl + 0.08), rot, 0.01);
    m.tone = 0.5;
    // mattress, bolster, coverlet
    m.layer = PLASTER;
    m.tone = 0.72;
    m.bx(q + Y * (0.48 * s), Vec3::new(hw - 0.04, 0.1 * s, hl - 0.04), rot, 0.06);
    m.lathe(q - fz * (hl - 0.3) + Y * (0.62 * s) - fx * (hw - 0.08), Quat::from_rotation_arc(Y, fx), &[[0.0, 0.0], [0.11 * s, 0.03], [0.11 * s, 2.0 * hw - 0.19], [0.0, 2.0 * hw - 0.16]], 10);
    let cover = if p.mat % 2 == 0 { super::pieces4::CLOTH_RED } else { super::pieces4::CLOTH_BLUE };
    m.layer = cover;
    m.tone = 0.5;
    m.bx(q + fz * (0.25 * s) + Y * (0.6 * s), Vec3::new(hw + 0.02, 0.03, hl * 0.7), rot, 0.02);
    for side in [-1.0f32, 1.0] {
        m.bx(q + fz * (0.25 * s) + fx * (side * (hw + 0.03)) + Y * (0.45 * s), Vec3::new(0.012, 0.16 * s, hl * 0.7), rot, 0.004);
    }
    // curtains: hanging from the tester at all four corners, gathered and tied at the posts
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let post = q + fx * (x * hw) + fz * (z * hl);
        let along = -fz * z;
        for k in 0..4 {
            let t = k as f32 / 4.0;
            let top0 = post + along * (0.1 + t * 0.4) * s + Y * h;
            let top1 = post + along * (0.1 + (t + 0.25) * 0.4) * s + Y * h;
            let tie = post + along * (0.06 * s) + Y * (1.1 * s);
            let foot0 = post + along * (0.06 + t * 0.18) * s + Y * (0.35 * s);
            let foot1 = post + along * (0.06 + (t + 0.25) * 0.18) * s + Y * (0.35 * s);
            let out = (fx * x).normalize();
            m.poly(&[top0, top1, tie + along * 0.02, tie], out);
            m.poly(&[top0 - out * 0.004, tie - out * 0.004, tie + along * 0.02 - out * 0.004, top1 - out * 0.004], -out);
            m.poly(&[tie, tie + along * 0.02, foot1, foot0], out);
            m.poly(&[tie - out * 0.004, foot0 - out * 0.004, foot1 - out * 0.004, tie + along * 0.02 - out * 0.004], -out);
        }
        m.layer = BRONZE;
        m.torus(post + Y * (1.1 * s), Quat::IDENTITY, 0.08 * s, 0.012 * s, 0.0, TAU, 10, 3);
        m.layer = cover;
    }
}

/// Bread oven: a domed brick oven on a stone base with an arched mouth, a wooden door leaning
/// beside it, a peel and a stack of firewood; warm when the fire is in.
pub fn bread_oven(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let r = 0.95 * s;
    m.layer = ASHLAR;
    m.bx(q + Y * (0.4 * s), Vec3::new(r + 0.15, 0.4 * s, r + 0.15), rot, 0.02);
    m.layer = super::pieces3::BRICK;
    let dome: Vec<[f32; 2]> = (0..=8).map(|k| { let t = k as f32 / 8.0 * FRAC_PI_2; [r * t.cos(), r * 0.75 * t.sin()] }).collect();
    m.lathe(q + Y * (0.8 * s), Quat::IDENTITY, &dome, 16);
    m.lathe(q + Y * (0.8 * s) - fz * (r * 0.6) + Y * (r * 0.5), Quat::IDENTITY, &[[0.15 * s, 0.0], [0.13 * s, 0.6 * s], [0.0, 0.62 * s]], 8);
    // the mouth: a dark arch in the front with a brick ring
    let mouth = q + fz * (r * 0.97) + Y * (0.8 * s);
    m.ao = 0.1;
    m.bx(mouth + Y * (0.12 * s), Vec3::new(0.24 * s, 0.12 * s, 0.01), rot, 0.0);
    m.lathe(mouth + Y * (0.24 * s), Quat::from_rotation_arc(Y, fz), &[[0.24 * s, 0.0], [0.0, 0.001]], 10);
    m.ao = 1.0;
    m.torus(mouth + Y * (0.24 * s) + fz * 0.02, Quat::from_rotation_arc(Y, fz), 0.27 * s, 0.04 * s, 0.0, PI, 10, 4);
    let lit = p.ruin < 0.6;
    if lit {
        m.layer = BASALT;
        m.glow = 2.5;
        m.bx(mouth - fz * 0.05 + Y * (0.04 * s), Vec3::new(0.18 * s, 0.03, 0.1), rot, 0.01);
        m.glow = 0.0;
        m.tinted.push((mouth + fz * 0.4 + Y * 0.2, [1.0, 0.5, 0.2], 2500.0));
    }
    // door, peel, firewood
    m.layer = OAK;
    m.bx(q + fz * (r + 0.1) + fx * (0.5 * s) + Y * (0.95 * s), Vec3::new(0.25 * s, 0.25 * s, 0.025), rot * Quat::from_rotation_x(-0.25), 0.005);
    m.tube(q + fx * (r + 0.25) + fz * (0.3 * s), q + fx * (r + 0.32) + fz * (0.3 * s) + Y * (1.8 * s), 0.02 * s, 5);
    m.bx(q + fx * (r + 0.25) + fz * (0.3 * s) + Y * (0.2 * s), Vec3::new(0.012, 0.18 * s, 0.14 * s), rot, 0.003);
    m.layer = TIMBER;
    for k in 0..6 {
        let c = q - fx * (r + 0.35) + fz * ((k % 3) as f32 * 0.22 - 0.22) * s + Y * ((0.09 + 0.17 * (k / 3) as f32) * s);
        m.tube(c - fz * 0.0 - fx * (0.3 * s), c + fx * (0.3 * s), 0.08 * s, 7);
    }
}

/// Spit roast: a hearth fire under an iron spit on two forked uprights, a carcass on the
/// spit (a plain shape, nothing gory), a crank handle and a drip pan.
pub fn spit_roast(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let s = p.scale;
    let hw = 0.75 * s;
    let h = 0.85 * s;
    m.layer = RUBBLE;
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        m.bx(q + Vec3::new(a.cos(), 0.0, a.sin()) * (0.45 * s) + Y * 0.07, Vec3::new(0.1, 0.07, 0.08) * s, Quat::from_rotation_y(a), 0.02);
    }
    let lit = p.ruin < 0.6;
    if lit {
        super::pieces2::fire_tongues(m, p.seed, q + Y * 0.08, 0.32 * s, 0.5 * s);
        m.tinted.push((q + Y * 0.6, [1.0, 0.45, 0.15], 5000.0));
        m.lights.push(q + Y * 0.9);
    }
    m.layer = IRON;
    for side in [-1.0f32, 1.0] {
        let b = q + fx * (side * hw);
        m.tube(b, b + Y * h, 0.025 * s, 5);
        for e in [-1.0f32, 1.0] {
            m.tube(b + Y * (h - 0.02), b + Y * (h + 0.1) + rot * Vec3::Z * (e * 0.06), 0.015 * s, 4);
        }
    }
    let spit = q + Y * h;
    m.tube(spit - fx * (hw + 0.2), spit + fx * (hw + 0.1), 0.015 * s, 5);
    m.pipe(&[spit - fx * (hw + 0.2), spit - fx * (hw + 0.2) - Y * (0.15 * s), spit - fx * (hw + 0.3) - Y * (0.15 * s)], 0.012 * s, 4);
    // the roast on the spit
    m.layer = OAK;
    m.tone = if lit { 0.32 } else { 0.25 };
    m.lathe_s(spit - fx * (0.35 * s), Quat::from_rotation_arc(Y, fx), Vec3::new(1.0, 1.0, 0.8), &[[0.0, 0.0], [0.12 * s, 0.05 * s], [0.17 * s, 0.25 * s], [0.15 * s, 0.55 * s], [0.08 * s, 0.68 * s], [0.0, 0.7 * s]], 10, (0, 0.0));
    m.tone = 0.5;
    m.layer = IRON;
    m.bx(q + Y * 0.04 + rot * Vec3::Z * (0.25 * s), Vec3::new(0.35, 0.02, 0.1) * s, rot, 0.004);
}

/// Grindstone: a sandstone wheel in a timber frame with a treadle and a water trough under it.
pub fn grindstone(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let r = 0.42 * s;
    m.layer = TIMBER;
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let c = q + fx * (x * 0.3 * s) + fz * (z * 0.45 * s);
        m.beam(c, c + Y * (0.7 * s) - fz * (z * 0.1 * s), 0.07 * s, 0.07 * s, 0.006);
    }
    for z in [-1.0f32, 1.0] {
        m.beam(q + fz * (z * 0.4 * s) - fx * (0.35 * s) + Y * (0.66 * s), q + fz * (z * 0.4 * s) + fx * (0.35 * s) + Y * (0.66 * s), 0.08 * s, 0.08 * s, 0.006);
    }
    let c = q + Y * (0.72 * s + 0.02);
    m.layer = ASHLAR;
    m.tone = 0.58;
    let ax = Quat::from_rotation_arc(Y, fx);
    m.lathe(c - fx * (0.07 * s), ax, &[[0.03 * s, 0.0], [r, 0.0], [r, 0.14 * s], [0.03 * s, 0.14 * s]], 20);
    m.tone = 0.5;
    m.layer = IRON;
    m.tube(c - fx * (0.45 * s), c + fx * (0.45 * s), 0.02 * s, 6);
    m.pipe(&[c + fx * (0.45 * s), c + fx * (0.45 * s) - Y * (0.15 * s), c + fx * (0.55 * s) - Y * (0.15 * s)], 0.015 * s, 4);
    m.layer = TIMBER;
    m.bx(q + Y * (0.12 * s), Vec3::new(0.12, 0.12, 0.3) * s, rot, 0.01);
    m.layer = BASALT;
    m.ao = 0.3;
    m.bx(q + Y * (0.245 * s), Vec3::new(0.09, 0.005, 0.26) * s, rot, 0.0);
    m.ao = 1.0;
    m.layer = OAK;
    m.beam(q + fz * (0.5 * s) + Y * 0.05, q - fz * (0.2 * s) + Y * (0.2 * s), 0.1 * s, 0.03 * s, 0.003);
}

/// Spinning wheel: a great wheel on a slanted bench with a spindle, a distaff of wool and a
/// basket of yarn.
pub fn spinning_wheel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = OAK;
    // the bench: a slanted plank on three legs
    let a = q + fx * (-0.5 * s) + Y * (0.45 * s);
    let b = q + fx * (0.5 * s) + Y * (0.6 * s);
    m.beam(a, b, 0.25 * s, 0.05 * s, 0.006);
    for (x, z) in [(-0.45f32, -0.08f32), (-0.45, 0.08), (0.45, 0.0)] {
        let top = q + fx * (x * s) + fz * (z * s) + Y * ((0.45 + 0.15 * (x + 0.5)) * s);
        m.tube(top, q + fx * (x * 1.1 * s) + fz * (z * 1.5 * s), 0.02 * s, 5);
    }
    // the wheel on its upright
    let wc = q + fx * (0.35 * s) + Y * (1.05 * s);
    m.tube(b, wc, 0.025 * s, 5);
    let wr = rot * Quat::from_rotation_x(FRAC_PI_2);
    m.torus(wc, wr, 0.42 * s, 0.022 * s, 0.0, TAU, 28, 4);
    for k in 0..10 {
        let ang = k as f32 / 10.0 * TAU;
        m.tube(wc, wc + wr * Vec3::new(ang.cos(), 0.0, ang.sin()) * (0.4 * s), 0.008 * s, 4);
    }
    // spindle and distaff
    // set into the bench (it is 5 cm thick)
    m.tube(a + Y * (0.01 * s) + fx * (0.05 * s), a + Y * (0.3 * s) + fx * (0.1 * s), 0.015 * s, 4);
    m.tube(a + Y * (0.01 * s) + fx * (0.12 * s), a + Y * (0.8 * s) + fx * (0.02 * s), 0.012 * s, 4);
    m.layer = PLASTER;
    m.tone = 0.8;
    m.lathe(a + Y * (0.55 * s) + fx * (0.05 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.07 * s, 0.05 * s], [0.08 * s, 0.15 * s], [0.0, 0.25 * s]], 8);
    // yarn basket
    m.layer = BURLAP;
    m.tone = 0.45;
    let bk = q - fx * (0.25 * s) + fz * (0.45 * s);
    m.lathe(bk, Quat::IDENTITY, &[[0.0, 0.0], [0.15 * s, 0.0], [0.19 * s, 0.18 * s], [0.17 * s, 0.19 * s], [0.13 * s, 0.02 * s]], 10);
    m.layer = super::pieces4::CLOTH_RED;
    for k in 0..3 {
        // resting on the basket's floor
        let c = bk + Vec3::new(srnd(p.seed, k) * 0.06, 0.02 + 0.05 * (k / 2) as f32, srnd(p.seed, 10 + k) * 0.06) * s;
        m.lathe(c, Quat::IDENTITY, &[[0.0, 0.0], [0.05 * s, 0.02 * s], [0.05 * s, 0.06 * s], [0.0, 0.08 * s]], 6);
    }
    m.tone = 0.5;
}

/// Scarecrow: a cross of poles in a field, a burlap head with a stitched face under a
/// slouched hat, a tattered coat flapping on the arms, crows' perch on the hat.
pub fn scarecrow(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let lean = Quat::from_axis_angle(fx, srnd(p.seed, 1) * 0.1);
    let up = lean * Y;
    m.layer = TIMBER;
    m.tube(q - Y * 0.2, q + up * (2.1 * s), 0.04 * s, 6);
    let arms = q + up * (1.6 * s);
    m.tube(arms - fx * (0.75 * s), arms + fx * (0.75 * s), 0.03 * s, 5);
    // head
    m.layer = BURLAP;
    m.tone = 0.6;
    let hc = q + up * (1.95 * s);
    m.lathe(hc - Y * (0.16 * s), Quat::IDENTITY, &[[0.04 * s, 0.0], [0.15 * s, 0.06 * s], [0.16 * s, 0.18 * s], [0.12 * s, 0.3 * s], [0.0, 0.33 * s]], 10);
    m.tone = 0.5;
    m.layer = TIMBER;
    m.ao = 0.2;
    for e in [-1.0f32, 1.0] {
        m.bx(hc + fz * (0.155 * s) + fx * (e * 0.05 * s) + Y * (0.05 * s), Vec3::new(0.025, 0.025, 0.005) * s, rot, 0.0);
    }
    m.bx(hc + fz * (0.15 * s) - Y * (0.05 * s), Vec3::new(0.07, 0.008, 0.005) * s, rot, 0.0);
    m.ao = 1.0;
    // hat
    m.layer = BURLAP;
    m.tone = 0.3;
    m.lathe(hc + Y * (0.12 * s), Quat::from_rotation_z(0.15), &[[0.0, 0.0], [0.3 * s, 0.0], [0.28 * s, 0.03 * s], [0.13 * s, 0.05 * s], [0.12 * s, 0.2 * s], [0.0, 0.22 * s]], 12);
    // the coat: two panels down from the arms, ragged hem
    m.tone = 0.38;
    m.layer = BURLAP;
    for side in [-1.0f32, 1.0] {
        let top = arms + fx * (side * 0.05);
        let pts = [top + fx * (side * 0.0), top + fx * (side * 0.7 * s), top + fx * (side * 0.55 * s) - Y * (0.35 * s), top - Y * (0.9 * s)];
        m.poly(&pts, fz);
        m.poly(&[pts[0] - fz * 0.006, pts[3] - fz * 0.006, pts[2] - fz * 0.006, pts[1] - fz * 0.006], -fz);
    }
    m.tone = 0.5;
}

/// Beehives: three straw skeps on a plank bench under a little roof, bees' entrance holes.
pub fn beehives(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = TIMBER;
    for x in [-0.8f32, 0.8] {
        for z in [-0.2f32, 0.2] {
            let c = q + fx * (x * s) + fz * (z * s);
            m.beam(c, c + Y * (0.55 * s), 0.06 * s, 0.06 * s, 0.005);
            m.beam(c, c + Y * (1.45 * s) - fz * (z * 0.2 * s), 0.05 * s, 0.05 * s, 0.004);
        }
    }
    m.bx(q + Y * (0.57 * s), Vec3::new(1.0, 0.03, 0.3) * s, rot, 0.006);
    m.layer = super::pieces3::TILE;
    m.bx(q + Y * (1.5 * s), Vec3::new(1.1, 0.04, 0.45) * s, rot * Quat::from_rotation_x(0.2), 0.006);
    m.layer = BURLAP;
    m.tone = 0.62;
    for k in 0..3 {
        let c = q + fx * ((k as f32 - 1.0) * 0.6 * s) + Y * (0.6 * s);
        let prof: Vec<[f32; 2]> = (0..=7).map(|j| { let t = j as f32 / 7.0; [0.22 * s * (1.0 - t * t * 0.95), 0.45 * s * t] }).collect();
        m.lathe(c, Quat::IDENTITY, &prof, 12);
        // the straw coils
        for j in 1..6 {
            let t = j as f32 / 7.0;
            m.torus(c + Y * (0.45 * s * t), Quat::IDENTITY, 0.22 * s * (1.0 - t * t * 0.95), 0.012 * s, 0.0, TAU, 14, 3);
        }
        m.ao = 0.1;
        m.bx(c + fz * (0.215 * s) + Y * (0.04 * s), Vec3::new(0.04, 0.025, 0.005) * s, rot, 0.0);
        m.ao = 1.0;
    }
    m.tone = 0.5;
}

/// Library ladder: a tall ladder leaning on a bookshelf or wall, a hook over a rail at its
/// top. Click the wall.
pub fn library_ladder(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let fy = (q.y / 0.5).floor() * 0.5;
    let wall = Vec3::new(q.x, fy, q.z);
    let h = 2.8 * s;
    let foot = wall + n * (0.75 * s);
    let top = wall + n * (0.45) + Y * h;
    m.layer = OAK;
    m.tone = 0.38;
    for side in [-1.0f32, 1.0] {
        m.beam(foot + u * (side * 0.22 * s), top + u * (side * 0.2 * s), 0.05 * s, 0.03 * s, 0.004);
    }
    let rungs = (h / 0.3) as usize;
    for k in 1..rungs {
        let t = k as f32 / rungs as f32;
        let c = foot.lerp(top, t);
        m.tube(c - u * (0.21 * s), c + u * (0.21 * s), 0.015 * s, 5);
    }
    m.tone = 0.5;
    m.layer = BRONZE;
    m.beam(wall + n * 0.06 + Y * (h + 0.05) - u * (0.6 * s), wall + n * 0.06 + Y * (h + 0.05) + u * (0.6 * s), 0.025, 0.025, 0.0);
    for side in [-1.0f32, 1.0] {
        let t = top + u * (side * 0.2 * s);
        m.pipe(&[t, t - n * 0.2 + Y * 0.08, wall + n * 0.06 + u * (side * 0.2 * s) + Y * (h + 0.05)], 0.008, 4);
    }
}
