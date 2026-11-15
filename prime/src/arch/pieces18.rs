//! Architecture piece generators, part 18: the lived-in and the long-dead. Effigy tombs,
//! pulpits, blacksmith forges, furniture barricades, book piles, orreries, fallen colossi,
//! clipped hedges.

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

/// Effigy tomb: a tomb chest with an arcade of niches and little shields along its sides, a
/// knight lying on the lid (hands joined in prayer, sword at his side, a hound at his feet).
/// Ruined: the lid cracked across and the effigy's head broken off on the floor.
pub fn effigy_tomb(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, hl, h) = (0.62 * s, 1.25 * s, 0.85 * s);
    let ruined = p.ruin > 0.5;
    m.layer = p.layer();
    m.bx(q + Y * (0.06 * s), Vec3::new(hw + 0.1, 0.06 * s, hl + 0.1), rot, 0.02);
    m.bx(q + Y * (0.12 * s + (h - 0.12 * s) * 0.5), Vec3::new(hw, (h - 0.12 * s) * 0.5, hl), rot, 0.02);
    if ruined {
        for (k, z) in [(-1.0f32, -0.5f32), (1.0, 0.5)] {
            let tilt = Quat::from_axis_angle(fx, k * 0.05);
            m.bx(q + Y * (h + 0.05 * s) + fz * (z * (hl + 0.06) + k * 0.03), Vec3::new(hw + 0.06, 0.05 * s, (hl + 0.06) * 0.5 - 0.02), tilt * rot, 0.02);
        }
    } else {
        m.bx(q + Y * (h + 0.05 * s), Vec3::new(hw + 0.06, 0.05 * s, hl + 0.06), rot, 0.02);
    }
    // arcade of niches on the long sides
    let nn = 4;
    for side in [-1.0f32, 1.0] {
        for i in 0..nn {
            let z = ((i as f32 + 0.5) / nn as f32 * 2.0 - 1.0) * (hl - 0.1);
            let nw = (hl * 2.0 / nn as f32) * 0.32;
            let c = q + fx * (side * (hw + 0.004)) + fz * z + Y * (h * 0.46 + 0.06);
            m.ao = 0.45;
            m.bx(c, Vec3::new(0.006, h * 0.26, nw), rot, 0.0);
            m.ao = 1.0;
            let head: Vec<Vec3> = (0..=6).map(|k| {
                let t = PI * k as f32 / 6.0;
                c + fx * (side * 0.02) + Y * (h * 0.26 + t.sin() * nw) + fz * (t.cos() * nw)
            }).collect();
            m.pipe(&head, 0.02 * s, 4);
            let cz = c - fz * (nw + 0.05);
            m.tube(cz + fx * (side * 0.025) - Y * (h * 0.3), cz + fx * (side * 0.025) + Y * (h * 0.3), 0.022 * s, 6);
            let mut sh = sub(p, "Heraldic Shield", vec![c + fx * (side * 0.02) + Y * 0.02], 0.13 * s, 30 + i as u32);
            sh.nrm = fx * side;
            super::pieces3::shield(&sh, m);
            m.layer = p.layer();
        }
    }
    // the effigy, lying head to -z on the lid
    let top = q + Y * (h + 0.1 * s);
    let e = |x: f32, y: f32, z: f32| top + fx * (x * s) + Y * (y * s) + fz * (z * s);
    m.tone = 0.58;
    m.bx(e(0.0, 0.05, -0.98), Vec3::new(0.24, 0.05, 0.16) * s, rot * Quat::from_rotation_x(-0.12), 0.03);
    let helm = [[0.0, 0.0], [0.1 * s, 0.0], [0.12 * s, 0.08 * s], [0.12 * s, 0.17 * s], [0.09 * s, 0.25 * s], [0.0, 0.28 * s]];
    if ruined {
        // the head lies on the floor beside the chest
        m.lathe(q + fx * (hw + 0.45 * s) + fz * (-0.6 * s) + Y * (0.12 * s), Quat::from_axis_angle(fz, 1.4) * rot, &helm, 12);
    } else {
        m.lathe(e(0.0, 0.2, -0.82), Quat::from_rotation_arc(Y, -fz), &helm, 12);
        m.ao = 0.25;
        m.bx(e(0.0, 0.32, -0.95), Vec3::new(0.07, 0.006, 0.01) * s, rot, 0.0);
        m.ao = 1.0;
    }
    let body = [[0.0, 0.0], [0.17 * s, 0.02 * s], [0.22 * s, 0.12 * s], [0.2 * s, 0.4 * s], [0.17 * s, 0.6 * s], [0.0, 0.64 * s]];
    m.lathe_s(e(0.0, 0.17, -0.72), Quat::from_rotation_arc(Y, fz), Vec3::new(1.0, 1.0, 0.6), &body, 14, (0, 0.0));
    for sx in [-1.0f32, 1.0] {
        m.tube(e(sx * 0.09, 0.11, -0.1), e(sx * 0.09, 0.11, 0.84), 0.068 * s, 8);
        m.lathe(e(sx * 0.09, 0.15, 0.3), Quat::IDENTITY, &[[0.06 * s, 0.0], [0.07 * s, 0.03 * s], [0.0, 0.07 * s]], 8);
        m.bx(e(sx * 0.09, 0.15, 0.9), Vec3::new(0.05, 0.08, 0.06) * s, rot, 0.01);
        // arms folded up to the joined hands
        m.tube(e(sx * 0.21, 0.22, -0.64), e(sx * 0.17, 0.27, -0.4), 0.05 * s, 6);
        m.tube(e(sx * 0.17, 0.27, -0.4), e(sx * 0.03, 0.34, -0.47), 0.045 * s, 6);
    }
    m.bx(e(0.0, 0.42, -0.5), Vec3::new(0.045, 0.1, 0.03) * s, rot * Quat::from_rotation_x(-0.5), 0.01);
    // sword along his right side
    m.beam(e(0.24, 0.19, -0.5), e(0.24, 0.19, 0.62), 0.05 * s, 0.015 * s, 0.002);
    m.beam(e(0.14, 0.2, -0.42), e(0.34, 0.2, -0.42), 0.03 * s, 0.03 * s, 0.003);
    m.lathe(e(0.24, 0.2, -0.6), Quat::from_rotation_arc(Y, -fz), &[[0.02 * s, 0.0], [0.02 * s, 0.1 * s], [0.04 * s, 0.13 * s], [0.0, 0.16 * s]], 6);
    // the hound at his feet
    m.bx(e(0.0, 0.13, 1.06), Vec3::new(0.2, 0.12, 0.13) * s, rot, 0.05);
    m.lathe(e(0.14, 0.2, 1.06), Quat::IDENTITY, &[[0.0, 0.0], [0.08 * s, 0.03 * s], [0.08 * s, 0.11 * s], [0.0, 0.15 * s]], 8);
    m.tone = 0.5;
}

/// Pulpit: an octagonal carved drum on a moulded stem, reached by a short straight stair with
/// a rail, a book rest on the front and a sounding board on a back panel above.
pub fn pulpit(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let oct = rot * Quat::from_rotation_y(PI / 8.0);
    m.layer = p.layer();
    m.lathe(q, oct, &[[0.4 * s, 0.0], [0.36 * s, 0.1 * s], [0.2 * s, 0.22 * s], [0.16 * s, 1.0 * s], [0.3 * s, 1.22 * s], [0.66 * s, 1.32 * s], [0.0, 1.32 * s]], 8);
    let d0 = q + Y * (1.32 * s);
    let hd = 1.05 * s;
    m.lathe(d0, oct, &[[0.0, 0.0], [0.64 * s, 0.0], [0.64 * s, hd], [0.72 * s, hd + 0.05], [0.72 * s, hd + 0.12], [0.0, hd + 0.12]], 8);
    // carved panels: a dark lancet on each face but the back
    for k in 0..8 {
        if k == 4 {
            continue;
        }
        let a = k as f32 / 8.0 * TAU;
        let d = rot * Vec3::new(a.sin(), 0.0, a.cos());
        let side = Vec3::new(-d.z, 0.0, d.x);
        let c = d0 + d * (0.6 * s) + Y * (hd * 0.45);
        m.ao = 0.4;
        m.bx(c, Vec3::new(0.12 * s, hd * 0.28, 0.008), yaw_to(d), 0.0);
        m.ao = 1.0;
        let head: Vec<Vec3> = (0..=6).map(|j| {
            let t = PI * j as f32 / 6.0;
            c + d * 0.012 + Y * (hd * 0.28 + t.sin() * 0.12 * s) + side * (t.cos() * 0.12 * s)
        }).collect();
        m.pipe(&head, 0.016 * s, 4);
    }
    // book rest on the front
    m.bx(d0 + fz * (0.66 * s) + Y * (hd + 0.2 * s), Vec3::new(0.26 * s, 0.015, 0.16 * s), rot * Quat::from_rotation_x(0.4), 0.004);
    // straight stair up the back
    let n_steps = 6;
    for i in 0..n_steps {
        let t = (i + 1) as f32 / n_steps as f32;
        let y = 1.32 * s * t;
        let c = q - fz * (0.7 * s + (1.0 - t) * 1.3 * s) - fx * (0.0);
        m.bx(c + Y * (y * 0.5), Vec3::new(0.36 * s, y * 0.5, 0.13 * s), rot, 0.008);
    }
    let r0 = q - fz * (2.0 * s) + fx * (0.38 * s) + Y * (0.95 * s);
    let r1 = q - fz * (0.62 * s) + fx * (0.38 * s) + Y * (2.25 * s);
    m.beam(r0, r1, 0.06, 0.06, 0.01);
    for k in 0..5 {
        let t = (k as f32 + 0.5) / 5.0;
        let top = r0.lerp(r1, t);
        let foot = Vec3::new(top.x, q.y + 1.32 * s * (t * 0.92 + 0.04) * 0.0 + (top.y - 0.95 * s) - 0.0, top.z);
        m.tube(Vec3::new(top.x, foot.y.min(top.y - 0.9 * s), top.z), top, 0.022 * s, 6);
    }
    // back panel and sounding board
    let bp = q - fz * (0.62 * s);
    m.bx(bp + Y * (2.4 * s + 0.925 * s), Vec3::new(0.34 * s, 0.925 * s, 0.05), rot, 0.01);
    let tester = q + Y * (4.25 * s);
    m.lathe(tester, oct, &[[0.0, 0.0], [0.86 * s, 0.0], [0.86 * s, 0.12 * s], [0.7 * s, 0.2 * s], [0.4 * s, 0.38 * s], [0.12 * s, 0.5 * s], [0.0, 0.52 * s]], 8);
    for k in 0..8 {
        let a = (k as f32 + 0.5) / 8.0 * TAU;
        let d = rot * Vec3::new(a.sin(), 0.0, a.cos());
        m.lathe(tester + d * (0.8 * s) - Y * (0.16 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.035 * s, 0.05 * s], [0.03 * s, 0.16 * s], [0.0, 0.16 * s]], 6);
    }
    super::pieces2::finial(&sub(p, "Finial", vec![tester + Y * (0.5 * s)], 0.5 * s, 9), m);
}

/// Blacksmith's forge: a brick hearth with glowing coals under a hood and chimney, bellows on
/// a frame, an anvil on a stump, a quench trough and a rack of tongs and hammers.
pub fn forge(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let at = |x: f32, y: f32, z: f32| q + fx * (x * s) + Y * (y * s) + fz * (z * s);
    let lit = p.ruin < 0.6;
    m.layer = super::pieces3::BRICK;
    m.bx(at(0.0, 0.45, 0.0), Vec3::new(0.75, 0.45, 0.5) * s, rot, 0.02);
    m.bx(at(0.0, 0.92, 0.0), Vec3::new(0.8, 0.04, 0.55) * s, rot, 0.01);
    // the firepot
    m.ao = 0.2;
    m.bx(at(0.0, 0.95, 0.05), Vec3::new(0.32, 0.012, 0.25) * s, rot, 0.0);
    m.ao = 1.0;
    m.layer = BASALT;
    for k in 0..14 {
        let x = srnd(p.seed, k) * 0.28;
        let z = srnd(p.seed, 30 + k) * 0.2 + 0.05;
        if lit {
            m.glow = 2.0 + 3.0 * rnd(p.seed, 60 + k);
        }
        m.bx(at(x, 0.98, z), Vec3::splat(0.035 + 0.025 * rnd(p.seed, 90 + k)) * s, Quat::from_rotation_y(rnd(p.seed, 120 + k) * TAU) * rot, 0.01);
        m.glow = 0.0;
    }
    if lit {
        m.tinted.push((at(0.0, 1.25, 0.05), [1.0, 0.42, 0.12], 6000.0));
        m.lights.push(at(0.0, 1.5, 0.3));
    }
    // hood and chimney
    m.layer = super::pieces3::BRICK;
    m.frustum(at(0.0, 1.75, -0.05), rot, Vec2::new(0.78, 0.52) * s, Vec2::new(0.3, 0.26) * s, 0.8 * s);
    m.bx(at(0.0, 3.35, -0.1), Vec3::new(0.3, 0.8, 0.26) * s, rot, 0.02);
    for side in [-1.0f32, 1.0] {
        m.bx(at(side * 0.7, 1.33, -0.38), Vec3::new(0.06, 0.42, 0.06) * s, rot, 0.01);
    }
    // bellows: two boards and a leather middle, on a frame, with a lever
    m.layer = OAK;
    let bw = at(-1.25, 0.95, 0.0);
    m.bx(bw - Y * (0.4 * s), Vec3::new(0.08, 0.4, 0.35) * s, rot, 0.01);
    let wedge = |m: &mut Mb, y: f32, tilt: f32| {
        let r = rot * Quat::from_rotation_z(tilt);
        m.bx(bw + Y * (y * s), Vec3::new(0.3, 0.02, 0.32) * s, r, 0.005);
    };
    wedge(m, 0.05, 0.0);
    wedge(m, 0.25, -0.12);
    m.layer = BURLAP;
    m.tone = 0.35;
    m.frustum(bw + Y * (0.06 * s), rot, Vec2::new(0.28, 0.3) * s, Vec2::new(0.24, 0.26) * s, 0.16 * s);
    m.tone = 0.5;
    m.layer = IRON;
    m.tube(bw + fx * (0.3 * s) + Y * (0.12 * s), at(-0.7, 0.9, 0.0), 0.03 * s, 6);
    m.layer = OAK;
    m.beam(bw - fx * (0.25 * s) + Y * (0.3 * s), bw - fx * (0.9 * s) + Y * (1.0 * s), 0.05, 0.05, 0.005);
    // anvil on a stump
    let an = at(0.2, 0.0, 1.35);
    m.layer = TIMBER;
    m.lathe(an, Quat::IDENTITY, &[[0.26 * s, 0.0], [0.24 * s, 0.05 * s], [0.23 * s, 0.5 * s], [0.0, 0.52 * s]], 10);
    m.layer = IRON;
    m.frustum(an + Y * (0.52 * s), rot, Vec2::new(0.16, 0.12) * s, Vec2::new(0.08, 0.07) * s, 0.12 * s);
    m.bx(an + Y * (0.7 * s), Vec3::new(0.18, 0.06, 0.08) * s, rot, 0.01);
    m.lathe(an + Y * (0.7 * s) + fx * (0.18 * s), Quat::from_rotation_arc(Y, fx), &[[0.07 * s, 0.0], [0.05 * s, 0.1 * s], [0.0, 0.26 * s]], 8);
    m.bx(an + Y * (0.7 * s) - fx * (0.22 * s), Vec3::new(0.04, 0.05, 0.07) * s, rot, 0.005);
    // hammer resting on the anvil
    m.layer = OAK;
    m.beam(an + Y * (0.78 * s) - fz * (0.05 * s), an + Y * (0.78 * s) + fz * (0.32 * s) + fx * (0.1 * s), 0.03, 0.03, 0.003);
    m.layer = IRON;
    m.bx(an + Y * (0.79 * s) - fz * (0.06 * s), Vec3::new(0.05, 0.035, 0.035) * s, rot, 0.004);
    // quench trough
    let tr = at(1.3, 0.0, 0.9);
    m.layer = TIMBER;
    m.bx(tr + Y * (0.28 * s), Vec3::new(0.25, 0.28, 0.5) * s, rot, 0.01);
    m.layer = BASALT;
    m.ao = 0.15;
    m.bx(tr + Y * (0.5 * s), Vec3::new(0.21, 0.01, 0.46) * s, rot, 0.0);
    m.ao = 1.0;
    // tool rack on a post: tongs and hammers hanging
    let rk = at(1.25, 0.0, -0.3);
    m.layer = OAK;
    m.beam(rk, rk + Y * (1.7 * s), 0.08, 0.08, 0.008);
    m.beam(rk + Y * (1.5 * s) - fz * (0.45 * s), rk + Y * (1.5 * s) + fz * (0.45 * s), 0.05, 0.06, 0.005);
    m.layer = IRON;
    for k in 0..5 {
        let z = (k as f32 / 4.0 - 0.5) * 0.8 * s;
        let top = rk + Y * (1.47 * s) + fz * z + fx * (0.05 * s);
        let len = (0.45 + 0.25 * rnd(p.seed, 200 + k)) * s;
        m.tube(top, top - Y * len, 0.012 * s, 4);
        if k % 2 == 0 {
            m.tube(top - Y * (0.05 * s), top - Y * len + fz * (0.05 * s), 0.012 * s, 4);
        } else {
            m.bx(top - Y * len, Vec3::new(0.03, 0.03, 0.06) * s, rot, 0.004);
        }
    }
}

/// One piece of barricade junk at `c`: 0 table, 1 chair, 2 crate, 3 barrel, 4 plank, 5 cart
/// wheel.
fn junk(m: &mut Mb, kind: u32, c: Vec3, r: Quat, s: f32) {
    let at = |x: f32, y: f32, z: f32| c + r * (Vec3::new(x, y, z) * s);
    match kind {
        0 => {
            m.layer = OAK;
            m.bx(at(0.0, 0.74, 0.0), Vec3::new(0.8, 0.03, 0.45) * s, r, 0.006);
            for (x, z) in [(-0.7f32, -0.36f32), (0.7, -0.36), (-0.7, 0.36), (0.7, 0.36)] {
                m.bx(at(x, 0.36, z), Vec3::new(0.035, 0.36, 0.035) * s, r, 0.004);
            }
        }
        1 => {
            m.layer = OAK;
            m.bx(at(0.0, 0.45, 0.0), Vec3::new(0.22, 0.025, 0.22) * s, r, 0.004);
            m.bx(at(0.0, 0.8, -0.2), Vec3::new(0.22, 0.32, 0.02) * s, r, 0.004);
            for (x, z) in [(-0.19f32, -0.19f32), (0.19, -0.19), (-0.19, 0.19), (0.19, 0.19)] {
                m.bx(at(x, 0.22, z), Vec3::new(0.02, 0.22, 0.02) * s, r, 0.003);
            }
        }
        2 => {
            m.layer = TIMBER;
            m.bx(at(0.0, 0.32, 0.0), Vec3::splat(0.32) * s, r, 0.02);
            for y in [0.06f32, 0.58] {
                m.bx(at(0.0, y, 0.0), Vec3::new(0.335, 0.03, 0.335) * s, r, 0.004);
            }
        }
        3 => {
            m.layer = OAK;
            m.lathe(at(0.0, 0.0, 0.0), r, &[[0.0, 0.0], [0.24 * s, 0.0], [0.29 * s, 0.4 * s], [0.24 * s, 0.8 * s], [0.0, 0.8 * s]], 12);
            m.layer = IRON;
            for y in [0.1f32, 0.7] {
                m.torus(at(0.0, y, 0.0), r, 0.27 * s, 0.012 * s, 0.0, TAU, 14, 3);
            }
        }
        4 => {
            m.layer = TIMBER;
            m.bx(at(0.0, 0.02, 0.0), Vec3::new(0.12, 0.02, 1.1) * s, r, 0.004);
        }
        _ => {
            m.layer = OAK;
            let wr = r * Quat::from_rotation_z(FRAC_PI_2);
            let hub = at(0.0, 0.0, 0.0);
            m.torus(hub, wr, 0.5 * s, 0.035 * s, 0.0, TAU, 22, 4);
            for k in 0..8 {
                let a = k as f32 / 8.0 * TAU;
                m.tube(hub, hub + wr * Vec3::new(a.cos(), 0.0, a.sin()) * (0.47 * s), 0.018 * s, 4);
            }
        }
    }
}

/// Furniture barricade: a heap of overturned tables, chairs, crates, barrels, planks and a
/// cart wheel thrown across a street; drag it from side to side.
pub fn furniture_barricade(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let n = ((g.len / (0.55 * s)).ceil() as usize).max(3);
    let line_rot = yaw_to(g.o);
    let poses = [Quat::IDENTITY, Quat::from_rotation_z(FRAC_PI_2), Quat::from_rotation_x(FRAC_PI_2), Quat::from_rotation_z(PI)];
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let base = a.lerp(b, t);
        for layer in 0..3u32 {
            let k = i as u32 * 7 + layer * 101;
            if layer > 0 && rnd(p.seed, k) < 0.25 + 0.3 * layer as f32 {
                continue;
            }
            let kind = (rnd(p.seed, k + 1) * 6.0) as u32 % 6;
            let pose = poses[(rnd(p.seed, k + 2) * 4.0) as usize % 4];
            let yaw = Quat::from_rotation_y((rnd(p.seed, k + 3) - 0.5) * 1.6);
            let off = g.o * (srnd(p.seed, k + 4) * 0.5 * s) + g.hd * (srnd(p.seed, k + 5) * 0.2 * s);
            let lift = layer as f32 * 0.62 * s;
            let lie = if pose == Quat::IDENTITY { 0.0 } else { 0.3 * s };
            junk(m, kind, base + off + Y * (lift + lie), yaw * line_rot * pose, s);
        }
        // a plank leaning on the heap every few metres
        if i % 3 == 1 {
            let lean = Quat::from_axis_angle(g.hd, 0.9);
            junk(m, 4, base + g.o * (0.6 * s) + Y * (0.5 * s), line_rot * lean, s);
        }
    }
}

/// Book piles: stacks of books in mixed bindings, scrolls and an open book on the floor, a
/// candle stub burning on one stack.
pub fn book_piles(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let covers = [super::pieces4::CLOTH_RED, super::pieces4::CLOTH_BLUE, OAK, BURLAP, TIMBER];
    let stacks = 3 + (p.seed % 3) as usize;
    let mut tallest = (Vec3::ZERO, 0.0f32);
    for k in 0..stacks {
        let a = k as f32 / stacks as f32 * TAU + rnd(p.seed, k as u32) * 0.8;
        let rr = 0.25 + 0.35 * rnd(p.seed, 20 + k as u32);
        let c = q + rot * Vec3::new(a.cos() * rr, 0.0, a.sin() * rr) * s;
        let nb = 3 + (rnd(p.seed, 40 + k as u32) * 7.0) as usize;
        let mut y = 0.0;
        for j in 0..nb {
            let id = (k * 31 + j) as u32;
            let (bw, bt, bl) = (0.17 + 0.08 * rnd(p.seed, 100 + id), 0.03 + 0.04 * rnd(p.seed, 200 + id), 0.22 + 0.1 * rnd(p.seed, 300 + id));
            m.layer = covers[(rnd(p.seed, 400 + id) * 5.0) as usize % 5];
            m.tone = 0.35 + 0.3 * rnd(p.seed, 500 + id);
            let r = Quat::from_rotation_y(srnd(p.seed, 600 + id) * 0.5) * rot;
            m.bx(c + Y * ((y + bt * 0.5) * s), Vec3::new(bw * 0.5, bt * 0.5, bl * 0.5) * s, r, 0.004);
            // the page block shows on three edges
            m.layer = PLASTER;
            m.tone = 0.7;
            m.bx(c + Y * ((y + bt * 0.5) * s) + r * Vec3::new(0.006, 0.0, 0.0) * s, Vec3::new(bw * 0.5 - 0.004, bt * 0.5 - 0.006, bl * 0.5 - 0.008) * s + Vec3::new(0.004, 0.0, 0.0), r, 0.0);
            y += bt;
        }
        if y > tallest.1 {
            tallest = (c, y);
        }
    }
    m.tone = 0.5;
    // scrolls and an open book
    m.layer = PLASTER;
    m.tone = 0.66;
    for k in 0..3 {
        let a = rnd(p.seed, 700 + k) * TAU;
        let c = q + rot * Vec3::new(srnd(p.seed, 710 + k) * 0.7, 0.025, srnd(p.seed, 720 + k) * 0.7) * s;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(c - d * (0.16 * s), c + d * (0.16 * s), 0.025 * s, 8);
    }
    let ob = q + rot * Vec3::new(0.0, 0.02, -0.75) * s;
    for side in [-1.0f32, 1.0] {
        m.bx(ob + rot * Vec3::new(side * 0.11, 0.0, 0.0) * s, Vec3::new(0.1, 0.008, 0.14) * s, rot * Quat::from_rotation_z(side * -0.12), 0.002);
    }
    m.tone = 0.5;
    // a candle on the tallest stack
    let (c, y) = tallest;
    m.layer = PLASTER;
    m.tone = 0.8;
    m.lathe(c + Y * (y * s), Quat::IDENTITY, &[[0.03 * s, 0.0], [0.028 * s, 0.07 * s], [0.0, 0.075 * s]], 8);
    m.tone = 0.5;
    if p.ruin < 0.7 {
        m.glow = 5.0;
        m.lathe(c + Y * (y * s + 0.075 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.01 * s, 0.01 * s], [0.012 * s, 0.025 * s], [0.0, 0.05 * s]], 5);
        m.glow = 0.0;
        m.lights.push(c + Y * (y * s + 0.3));
    }
}

/// Orrery: a bronze armillary on a tripod stand: tilted rings round a glowing core, planet
/// arms with spheres at different reaches, a ring of hour marks.
pub fn orrery(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
        let leg: Vec<Vec3> = (0..=6).map(|j| {
            let t = j as f32 / 6.0;
            q + d * ((0.55 - 0.45 * t) * s) + Y * ((0.9 * t + 0.08 * (t * PI).sin()) * s)
        }).collect();
        m.pipe(&leg, 0.03 * s, 5);
        m.lathe(q + d * (0.55 * s), Quat::IDENTITY, &[[0.06 * s, 0.0], [0.05 * s, 0.04 * s], [0.0, 0.05 * s]], 8);
    }
    m.lathe(q + Y * (0.85 * s), Quat::IDENTITY, &[[0.12 * s, 0.0], [0.06 * s, 0.1 * s], [0.05 * s, 0.5 * s], [0.1 * s, 0.6 * s], [0.0, 0.62 * s]], 10);
    let c = q + Y * (1.75 * s);
    let rr = 0.75 * s;
    let tilts = [(Vec3::X, 0.0f32), (Vec3::X, 0.41), (Vec3::Z, FRAC_PI_2), (Vec3::X, FRAC_PI_2)];
    for (k, (ax, ang)) in tilts.iter().enumerate() {
        let r = rot * Quat::from_axis_angle(*ax, *ang);
        let big = rr * (1.0 - 0.06 * k as f32);
        m.torus(c, r, big, 0.018 * s, 0.0, TAU, 40, 4);
    }
    // the hour band on the equator ring
    for i in 0..24 {
        let a = i as f32 / 24.0 * TAU;
        let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
        m.bx(c + d * (rr + 0.02 * s), Vec3::new(0.008, 0.035, 0.012) * s, yaw_to(d), 0.0);
    }
    // stem up to the core, the glowing core
    m.tube(q + Y * (1.45 * s), c - Y * (0.12 * s), 0.025 * s, 6);
    m.layer = GLASS_CORE;
    m.glow = if p.ruin < 0.7 { 3.0 } else { 0.0 };
    let core: Vec<[f32; 2]> = (0..=8).map(|i| { let t = PI * i as f32 / 8.0; [0.12 * s * t.sin(), 0.12 * s * (1.0 - t.cos())] }).collect();
    m.lathe(c - Y * (0.12 * s), Quat::IDENTITY, &core, 14);
    m.glow = 0.0;
    if p.ruin < 0.7 {
        m.tinted.push((c, [0.6, 0.7, 1.0], 2500.0));
    }
    m.layer = p.layer();
    // planet arms
    for k in 0..5 {
        let a = rnd(p.seed, k) * TAU;
        let reach = (0.25 + 0.11 * k as f32) * s;
        let d = rot * Vec3::new(a.cos(), 0.0, a.sin());
        let y = srnd(p.seed, 10 + k) * 0.08 * s;
        m.tube(c, c + d * reach + Y * y, 0.008 * s, 4);
        let pr = (0.03 + 0.025 * rnd(p.seed, 20 + k)) * s;
        let sph: Vec<[f32; 2]> = (0..=6).map(|i| { let t = PI * i as f32 / 6.0; [pr * t.sin(), pr * (1.0 - t.cos())] }).collect();
        m.lathe(c + d * reach + Y * (y - pr), Quat::IDENTITY, &sph, 10);
        if k == 3 {
            m.torus(c + d * reach + Y * y, Quat::from_rotation_x(0.4) * rot, pr * 1.8, 0.004 * s, 0.0, TAU, 16, 3);
        }
    }
}

/// The core sphere's layer: pale glass.
const GLASS_CORE: u32 = super::pieces6::GLASS;

/// Fallen colossus: the hooded head of a giant statue lying on its side, sunk in the ground,
/// its face lost in the hood's shadow; a broken hand nearby and chunks of the neck.
pub fn fallen_colossus(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let r = 1.7 * s;
    m.layer = p.layer();
    // the head lies on its side: its up axis along fx, the face turned toward the sky and +z
    let head_up = (fx * 0.9 + Y * 0.15).normalize();
    let face = (fz * 0.85 + Y * 0.45).normalize();
    let hc = q + Y * (r * 0.62);
    let hr = Quat::from_rotation_arc(Y, head_up);
    if p.seed % 3 != 1 {
        // a great helm: flat-topped barrel, eye slits and breaths on the face, a cross of
        // reinforcing bands, rivets
        let base = hc - head_up * (r * 0.8);
        let len = r * 1.6;
        m.lathe(base, hr, &[[0.0, 0.0], [r * 0.82, 0.0], [r * 0.9, r * 0.25], [r * 0.9, r * 1.3], [r * 0.82, r * 1.52], [0.0, r * 1.6]], 24);
        let fh = (face - head_up * face.dot(head_up)).normalize_or(fz);
        let side = head_up.cross(fh).normalize_or(fx);
        let frame = |c: Vec3, hx: f32, hy: f32, hz: f32| (c, Vec3::new(hx, hy, hz), Quat::from_mat3(&bevy::math::Mat3::from_cols(side, head_up, fh)));
        m.ao = 0.08;
        for t in [0.98f32, 1.1] {
            let (c, h, q2) = frame(base + head_up * (len * t * 0.62 + r * 0.4) + fh * (r * 0.895), r * 0.6, r * 0.035, r * 0.02);
            m.bx(c, h, q2, 0.0);
        }
        for i in 0..4 {
            for j in 0..3 {
                let c = base + head_up * (r * (0.45 + 0.12 * j as f32)) + fh * (r * 0.86) + side * (r * (0.18 + 0.1 * i as f32));
                let (c, h, q2) = frame(c, r * 0.025, r * 0.025, r * 0.03);
                m.bx(c, h, q2, 0.0);
            }
        }
        m.ao = 1.0;
        let (c, h, q2) = frame(base + head_up * (len * 0.5) + fh * (r * 0.9), r * 0.07, len * 0.5, r * 0.03);
        m.bx(c, h, q2, r * 0.01);
        let (c, h, q2) = frame(base + head_up * (r * 1.28) + fh * (r * 0.88), r * 0.62, r * 0.06, r * 0.04);
        m.bx(c, h, q2, r * 0.01);
        for k in 0..10 {
            let a = k as f32 / 10.0 * TAU;
            let d = (fh * a.cos() + side * a.sin()) * (r * 0.9);
            m.lathe(base + head_up * (r * 0.12) + d, Quat::from_rotation_arc(Y, d.normalize_or(Y)), &[[r * 0.035, 0.0], [r * 0.02, r * 0.025], [0.0, r * 0.03]], 6);
        }
        m.ao = 0.1;
        m.lathe(base - head_up * 0.01, Quat::from_rotation_arc(Y, -head_up), &[[r * 0.75, 0.0], [0.0, 0.02]], 18);
        m.ao = 1.0;
    } else {
    // skull and the hood shell over it (open toward the face)
    let skull: Vec<[f32; 2]> = (0..=10).map(|i| { let t = PI * i as f32 / 10.0; [r * 0.82 * t.sin(), r * 0.95 * (1.0 - t.cos())] }).collect();
    m.lathe(hc - head_up * (r * 0.95), hr, &skull, 20);
    let hood_seg = 24;
    let rings = 10;
    let hood_pt = |i: usize, j: usize| -> (Vec3, Vec3) {
        let th = PI * 0.92 * i as f32 / rings as f32;
        let a = TAU * j as f32 / hood_seg as f32;
        let local = Vec3::new(a.cos() * th.sin(), -th.cos(), a.sin() * th.sin());
        let w = hr * Vec3::new(local.x, -local.y, local.z);
        (hc + w * (r * 1.05), w)
    };
    for i in 0..rings {
        for j in 0..hood_seg {
            let (p00, n00) = hood_pt(i, j);
            let (p01, n01) = hood_pt(i, j + 1);
            let (p11, n11) = hood_pt(i + 1, j + 1);
            let (p10, n10) = hood_pt(i + 1, j);
            // leave the face opening
            let mid = (n00 + n11).normalize_or(Y);
            if mid.dot(face) > 0.3 {
                continue;
            }
            m.tone = 0.46 + 0.08 * rnd(p.seed, (i * 50 + j) as u32);
            let (a, b, c, d) = (m.v(p00, n00), m.v(p01, n01), m.v(p11, n11), m.v(p10, n10));
            m.quad(a, b, c, d);
            let (a, b, c, d) = (m.v(p00 - n00 * 0.12, -n00), m.v(p01 - n01 * 0.12, -n01), m.v(p11 - n11 * 0.12, -n11), m.v(p10 - n10 * 0.12, -n10));
            m.quad(a, d, c, b);
        }
    }
    m.tone = 0.5;
    // the face: a dark hollow deep in the hood, the hood's peak beyond the crown
    m.ao = 0.08;
    m.lathe(hc + face * (r * 0.7), Quat::from_rotation_arc(Y, face), &[[r * 0.66, 0.0], [r * 0.4, 0.08], [0.0, 0.1]], 18);
    m.ao = 1.0;
    m.lathe(hc + head_up * (r * 0.9), hr, &[[r * 0.55, 0.0], [r * 0.3, r * 0.35], [0.0, r * 0.62]], 14);
    }
    // the broken neck: a rough stump of blocks at the base of the head
    let neck = hc - head_up * (r * 0.9);
    for k in 0..7 {
        let o = Vec3::new(srnd(p.seed, 300 + k), srnd(p.seed, 310 + k) * 0.5, srnd(p.seed, 320 + k)) * (r * 0.35);
        let rr = Quat::from_rotation_y(rnd(p.seed, 330 + k) * TAU) * Quat::from_rotation_x(srnd(p.seed, 340 + k) * 0.6);
        m.bx(neck + o - head_up * (r * 0.12), Vec3::new(0.5, 0.35, 0.4) * (r * 0.42), rr, 0.06);
    }
    // a hand a little way off, palm up, fingers half curled
    let hd = q + fz * (r * 1.5) - fx * (r * 1.4);
    let hrot = rot * Quat::from_rotation_y(0.7);
    let (hx, hz) = (hrot * Vec3::X, hrot * Vec3::Z);
    m.bx(hd + Y * (r * 0.2), Vec3::new(0.42, 0.18, 0.5) * r, hrot, 0.08);
    for f in 0..4 {
        let x = (f as f32 - 1.5) * 0.2 * r;
        let k0 = hd + hx * x + hz * (r * 0.5) + Y * (r * 0.28);
        let k1 = k0 + hz * (r * 0.36) + Y * (r * 0.12);
        let k2 = k1 + hz * (r * 0.18) + Y * (r * 0.28);
        let fr = r * (0.09 - 0.006 * (f as f32 - 1.5).abs());
        if p.ruin > 0.4 && f == 2 {
            m.tube(k0, k0 + hz * (r * 0.15), fr, 8);
            continue;
        }
        m.pipe(&[k0, k1, k2], fr, 8);
    }
    m.pipe(&[hd - hx * (r * 0.42) + Y * (r * 0.25), hd - hx * (r * 0.7) + hz * (r * 0.2) + Y * (r * 0.32), hd - hx * (r * 0.72) + hz * (r * 0.45) + Y * (r * 0.4)], r * 0.1, 8);
    // chunks scattered between
    for k in 0..6 {
        let c = q + rot * Vec3::new(srnd(p.seed, 400 + k) * r * 2.2, 0.0, rnd(p.seed, 410 + k) * r * 2.6);
        let sz = (0.25 + 0.4 * rnd(p.seed, 420 + k)) * s;
        m.bx(c + Y * (sz * 0.4), Vec3::new(sz, sz * 0.6, sz * 0.8), Quat::from_rotation_y(rnd(p.seed, 430 + k) * TAU) * Quat::from_rotation_z(srnd(p.seed, 440 + k) * 0.5), 0.05);
    }
}

/// Clipped hedge: a soft-edged box hedge along the ground with ball topiaries at its ends;
/// overgrown (taller, shaggy, gapped) when ruined.
pub fn hedge(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let s = p.scale;
    let wild = p.ruin;
    let sg = segs(&p.pts, false);
    m.layer = super::pieces12::IVY;
    let h = 1.5 * s;
    for (i, g) in sg.iter().enumerate() {
        let n = ((g.len / 0.7).ceil() as usize).max(1);
        for k in 0..n {
            let id = (i * 97 + k) as u32;
            if wild > 0.5 && rnd(p.seed, id) < (wild - 0.5) * 0.5 {
                continue;
            }
            let t = (k as f32 + 0.5) / n as f32;
            let c = g.a.lerp(g.b, t);
            let hh = h * (1.0 + wild * 0.35 * rnd(p.seed, 100 + id));
            let r = yaw_to(g.hd) * Quat::from_rotation_y(srnd(p.seed, 200 + id) * 0.08 * (1.0 + wild * 3.0));
            m.tone = 0.42 + 0.14 * rnd(p.seed, 300 + id);
            m.bx(c + Y * (hh * 0.5), Vec3::new(0.45 * s + wild * 0.12 * rnd(p.seed, 400 + id), hh * 0.5, g.len / n as f32 * 0.62), r, 0.12 * s);
            if wild > 0.3 {
                m.lathe(c + Y * (hh * 0.85) + g.o * (srnd(p.seed, 500 + id) * 0.2), Quat::IDENTITY, &[[0.0, 0.0], [0.3 * s, 0.1 * s], [0.32 * s, 0.35 * s], [0.0, 0.6 * s]], 7);
            }
        }
    }
    m.tone = 0.5;
    for e in [p.pts[0], *p.pts.last().unwrap()] {
        m.layer = TIMBER;
        m.tube(e, e + Y * (h + 0.3 * s), 0.05 * s, 6);
        m.layer = super::pieces12::IVY;
        let ball: Vec<[f32; 2]> = (0..=8).map(|i| { let t = PI * i as f32 / 8.0; [0.45 * s * t.sin(), 0.45 * s * (1.0 - t.cos())] }).collect();
        m.lathe(e + Y * (h + 0.15 * s), Quat::IDENTITY, &ball, 12);
    }
}
