//! Architecture piece generators, part 22: whole-room ornament and working details. Ceiling
//! roses, minstrels' galleries, hoist cranes, smoke louvres, horse troughs, hitching posts,
//! milestones, and one-click rows round a room: shields, banners, candle sconces.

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

/// Points every `step` metres along a trim run, with the run's out normal there.
fn along_run(p: &Piece, step: f32) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    for sg in segs(&p.pts, p.closed) {
        let n = ((sg.len / step).floor() as usize).max(1);
        if sg.len < step * 0.5 {
            continue;
        }
        for i in 0..n {
            out.push((sg.a + sg.d * ((i as f32 + 0.5) * sg.len / n as f32), sg.o));
        }
    }
    out
}

/// Ceiling rose: a moulded plaster medallion of leaves and rings round the point a
/// chandelier hangs from; click a ceiling.
pub fn ceiling_rose(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let down = Quat::from_rotation_x(PI);
    m.layer = p.layer();
    m.lathe(q - Y * 0.005, down, &[[0.0, 0.0], [0.9 * s, 0.0], [0.9 * s, 0.03], [0.82 * s, 0.05], [0.6 * s, 0.06], [0.0, 0.07]], 40);
    m.torus(q - Y * 0.06, Quat::IDENTITY, 0.78 * s, 0.03 * s, 0.0, TAU, 40, 5);
    m.torus(q - Y * 0.08, Quat::IDENTITY, 0.42 * s, 0.035 * s, 0.0, TAU, 32, 5);
    for k in 0..16 {
        let a = k as f32 / 16.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-d.z, 0.0, d.x);
        let leaf = [Vec2::new(0.0, 0.0), Vec2::new(0.06, 0.14), Vec2::new(0.0, 0.3), Vec2::new(-0.06, 0.14)].map(|v| v * s);
        m.prism(&leaf, q - Y * 0.07 + d * (0.43 * s), side, d, -Y, 0.0, 0.03 * s);
    }
    m.lathe(q - Y * 0.08, down, &[[0.16 * s, 0.0], [0.13 * s, 0.06 * s], [0.06 * s, 0.12 * s], [0.0, 0.14 * s]], 16);
}

/// Minstrels' gallery: a timber gallery across a wall on curved brackets, a carved
/// balustrade along its front with newel posts, the deck walkable; click a wall at the
/// gallery's floor height.
pub fn minstrels_gallery(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let fy = (q.y / 0.5).floor() * 0.5;
    let wall = Vec3::new(q.x, fy, q.z);
    let (hw, d) = (3.0 * s, 1.6 * s);
    m.layer = p.layer();
    // deck: boards on joists, a fascia beam along the front
    m.bx(wall + n * (d * 0.5) - Y * 0.05, Vec3::new(hw, 0.05, d * 0.5), rot, 0.008);
    m.bx(wall + n * (d - 0.06) - Y * 0.18, Vec3::new(hw + 0.06, 0.16, 0.08), rot, 0.01);
    let nj = ((hw * 2.0 / 0.9).floor() as usize).max(2);
    for k in 0..=nj {
        let x = (k as f32 / nj as f32 - 0.5) * 2.0 * (hw - 0.08);
        m.bx(wall + u * x + n * (d * 0.5) - Y * 0.17, Vec3::new(0.06, 0.08, d * 0.5), rot, 0.006);
        // a curved bracket under every other joist
        if k % 2 == 0 {
            let br: Vec<Vec3> = (0..=6).map(|j| {
                let t = FRAC_PI_2 * j as f32 / 6.0;
                wall + u * x + n * (0.05 + (d * 0.75) * (1.0 - t.cos())) - Y * (0.25 + 1.1 * s * (1.0 - t.sin()))
            }).collect();
            for w in br.windows(2) {
                m.beam(w[0], w[1], 0.1, 0.12, 0.006);
            }
            m.bx(wall + u * x + n * 0.06 - Y * (0.25 + 0.6 * s), Vec3::new(0.07, 0.6 * s, 0.06), rot, 0.006);
        }
    }
    // balustrade
    let rail_h = 1.0;
    m.beam(wall + n * (d - 0.06) - u * hw + Y * rail_h, wall + n * (d - 0.06) + u * hw + Y * rail_h, 0.12, 0.08, 0.008);
    m.beam(wall + n * (d - 0.06) - u * hw + Y * 0.08, wall + n * (d - 0.06) + u * hw + Y * 0.08, 0.1, 0.08, 0.006);
    let nb = ((hw * 2.0 / 0.16).floor() as usize).max(4);
    for k in 0..=nb {
        let x = (k as f32 / nb as f32 - 0.5) * 2.0 * (hw - 0.04);
        let b = wall + n * (d - 0.06) + u * x + Y * 0.12;
        if k % 6 == 0 {
            m.bx(b + Y * 0.5, Vec3::new(0.06, 0.55, 0.06), rot, 0.008);
            m.lathe(b + Y * 1.04, Quat::IDENTITY, &[[0.05, 0.0], [0.06, 0.05], [0.03, 0.1], [0.0, 0.16]], 8);
        } else {
            m.lathe(b, Quat::IDENTITY, &[[0.025, 0.0], [0.03, 0.12], [0.022, 0.3], [0.035, 0.55], [0.022, 0.78], [0.025, 0.84]], 6);
        }
    }
    for side in [-1.0f32, 1.0] {
        m.beam(wall + u * (side * hw) + Y * rail_h, wall + u * (side * hw) + n * (d - 0.06) + Y * rail_h, 0.08, 0.08, 0.006);
    }
}

/// Hoist crane: a timber jib crane on a wall top or quay: post, raking strut, the jib with
/// a pulley at its tip, rope down to a hook and a hanging crate, a winch drum at the foot.
pub fn hoist_crane(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let h = 3.6 * s;
    let reach = 3.2 * s;
    m.layer = p.layer();
    m.bx(q + Y * 0.1, Vec3::new(0.5, 0.1, 0.5) * s, rot, 0.01);
    m.beam(q + Y * 0.2, q + Y * h, 0.24 * s, 0.24 * s, 0.01);
    let tip = q + Y * (h - 0.1) + fz * reach;
    m.beam(q + Y * (h - 0.1) - fz * (0.5 * s), tip + fz * 0.15, 0.2 * s, 0.24 * s, 0.01);
    m.beam(q + Y * (h * 0.35), q + Y * (h - 0.25) + fz * (reach * 0.55), 0.14 * s, 0.14 * s, 0.008);
    for side in [-1.0f32, 1.0] {
        m.beam(q + Y * 0.2 + fx * (side * 0.7 * s) - fz * (0.4 * s), q + Y * (h * 0.4), 0.1 * s, 0.1 * s, 0.006);
    }
    // pulley, rope, hook and load
    m.layer = IRON;
    m.torus(tip - Y * 0.12, rot * Quat::from_rotation_z(FRAC_PI_2), 0.12 * s, 0.03 * s, 0.0, TAU, 14, 4);
    let load_y = (h * 0.35).max(1.2);
    m.layer = BURLAP;
    m.tone = 0.4;
    m.tube(tip - Y * 0.2, q + fz * reach + Y * (load_y + 0.55 * s), 0.015 * s, 4);
    m.tube(q + Y * (h - 0.2) - fz * (0.3 * s), tip - Y * 0.05, 0.015 * s, 4);
    m.tone = 0.5;
    m.layer = IRON;
    let hk = q + fz * reach + Y * (load_y + 0.55 * s);
    m.pipe(&[hk, hk - Y * (0.12 * s), hk - Y * (0.2 * s) + fz * (0.06 * s), hk - Y * (0.14 * s) + fz * (0.1 * s)], 0.012 * s, 4);
    m.layer = TIMBER;
    let crate_c = q + fz * reach + Y * (load_y + 0.05 * s);
    m.bx(crate_c, Vec3::splat(0.32 * s), rot * Quat::from_rotation_y(0.3), 0.02);
    // winch drum with handles
    let wc = q - fz * (0.6 * s) + Y * (0.7 * s);
    m.lathe(wc - fx * (0.4 * s), Quat::from_rotation_arc(Y, fx), &[[0.16 * s, 0.0], [0.16 * s, 0.8 * s]], 10);
    for side in [-1.0f32, 1.0] {
        m.beam(wc + fx * (side * 0.45 * s) - Y * (0.7 * s), wc + fx * (side * 0.45 * s), 0.1 * s, 0.1 * s, 0.006);
    }
    m.layer = IRON;
    m.pipe(&[wc + fx * (0.5 * s), wc + fx * (0.62 * s), wc + fx * (0.62 * s) + Y * (0.25 * s), wc + fx * (0.75 * s) + Y * (0.25 * s)], 0.018 * s, 4);
}

/// Smoke louvre: the slatted timber lantern on a great hall's roof ridge that lets the hearth
/// smoke out, with a little spire and weathercock.
pub fn smoke_louvre(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let hw = 0.75 * s;
    let h = 1.1 * s;
    m.layer = TIMBER;
    m.bx(q + Y * 0.08, Vec3::new(hw + 0.1, 0.08, hw + 0.1), rot, 0.01);
    for k in 0..4 {
        let r = rot * Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        let (ax, az) = (r * Vec3::X, r * Vec3::Z);
        m.bx(q + ax * hw + az * hw + Y * (0.16 + h * 0.5), Vec3::new(0.06, h * 0.5, 0.06), r, 0.005);
        for j in 0..6 {
            let y = 0.24 + (j as f32 + 0.5) * (h - 0.16) / 6.0;
            m.bx(q + az * hw + Y * y, Vec3::new(hw, 0.02, 0.07), r * Quat::from_rotation_x(0.6), 0.003);
        }
    }
    m.layer = p.layer();
    m.frustum(q + Y * (0.16 + h), rot, Vec2::splat(hw + 0.2), Vec2::splat(0.03), 1.2 * s);
    m.layer = IRON;
    let top = q + Y * (0.16 + h + 1.2 * s);
    m.tube(top, top + Y * (0.6 * s), 0.015 * s, 4);
    let cock = [Vec2::new(-0.2, 0.0), Vec2::new(0.15, 0.0), Vec2::new(0.22, 0.12), Vec2::new(0.1, 0.1), Vec2::new(0.05, 0.25), Vec2::new(-0.08, 0.18), Vec2::new(-0.25, 0.22)].map(|v| v * s);
    m.prism(&cock, top + Y * (0.45 * s), rot * Vec3::X, Y, rot * Vec3::Z, -0.006, 0.006);
}

/// Horse trough: a long hewn-stone trough with dark water, a hand pump at one end.
pub fn horse_trough(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hl, hw, h) = (1.1 * s, 0.4 * s, 0.6 * s);
    m.layer = p.layer();
    for (side, axis, half) in [(-1.0f32, fz, hw), (1.0, fz, hw)] {
        m.bx(q + axis * (side * (half - 0.06)) + Y * (h * 0.5), Vec3::new(hl, h * 0.5, 0.06), rot, 0.015);
    }
    for side in [-1.0f32, 1.0] {
        m.bx(q + fx * (side * (hl - 0.06)) + Y * (h * 0.5), Vec3::new(0.06, h * 0.5, hw), rot, 0.015);
    }
    m.bx(q + Y * 0.08, Vec3::new(hl, 0.08, hw), rot, 0.01);
    m.layer = BASALT;
    m.ao = 0.2;
    m.bx(q + Y * (h - 0.1), Vec3::new(hl - 0.12, 0.01, hw - 0.12), rot, 0.0);
    m.ao = 1.0;
    // the pump
    m.layer = IRON;
    let pp = q + fx * (hl + 0.25 * s);
    m.lathe(pp, Quat::IDENTITY, &[[0.12 * s, 0.0], [0.08 * s, 0.06 * s], [0.07 * s, 1.1 * s], [0.1 * s, 1.18 * s], [0.0, 1.25 * s]], 10);
    m.tube(pp + Y * (0.95 * s), pp - fx * (0.3 * s) + Y * (0.8 * s), 0.03 * s, 6);
    m.tube(pp + Y * (1.15 * s), pp + fx * (0.45 * s) + Y * (1.35 * s), 0.02 * s, 5);
}

/// Hitching post: a turned post with an iron ring, and a three-step mounting block beside it.
pub fn hitching_post(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = TIMBER;
    m.lathe(q, Quat::IDENTITY, &[[0.1 * s, 0.0], [0.09 * s, 0.9 * s], [0.12 * s, 1.0 * s], [0.08 * s, 1.08 * s], [0.0, 1.12 * s]], 8);
    m.layer = IRON;
    m.torus(q + Y * (0.85 * s) + fz * (0.14 * s), rot * Quat::from_rotation_x(FRAC_PI_2), 0.07 * s, 0.012 * s, 0.0, TAU, 12, 4);
    m.layer = p.layer();
    let mb = q + fx * (0.8 * s);
    for k in 0..3 {
        let hgt = 0.2 * (k + 1) as f32 * s;
        m.bx(mb + fx * (k as f32 * 0.25 * s) + Y * (hgt * 0.5), Vec3::new(0.14 * s, hgt * 0.5, 0.35 * s), rot, 0.02);
    }
}

/// Milestone: a weathered roadside stone with a rounded head, a carved arrow and lines.
pub fn milestone(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fz = rot * Vec3::Z;
    let s = p.scale;
    m.layer = p.layer();
    let tilt = Quat::from_rotation_x(srnd(p.seed, 1) * 0.08) * Quat::from_rotation_z(srnd(p.seed, 2) * 0.06);
    m.bx(q + Y * (0.4 * s), Vec3::new(0.24, 0.45, 0.12) * s, rot * tilt, 0.04);
    m.lathe(q + Y * (0.85 * s), rot * tilt * Quat::from_rotation_x(FRAC_PI_2), &[[0.24 * s, -0.12 * s], [0.24 * s, 0.12 * s]], 12);
    m.ao = 0.35;
    let face = q + fz * (0.125 * s) + Y * (0.62 * s);
    m.bx(face + Y * (0.16 * s), Vec3::new(0.012, 0.09, 0.004) * s, rot * tilt, 0.0);
    m.bx(face + Y * (0.24 * s), Vec3::new(0.05, 0.012, 0.004) * s, rot * tilt * Quat::from_rotation_z(0.8), 0.0);
    m.bx(face + Y * (0.24 * s), Vec3::new(0.05, 0.012, 0.004) * s, rot * tilt * Quat::from_rotation_z(-0.8), 0.0);
    for k in 0..3 {
        m.bx(face - Y * (0.08 * k as f32 * s), Vec3::new(0.12 - 0.02 * k as f32, 0.012, 0.004) * s, rot * tilt, 0.0);
    }
    m.ao = 1.0;
}

/// Shield frieze: heraldic shields hung all round a room every two metres or so at the height
/// you aim; one click lines the whole room.
pub fn shield_frieze(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let s = p.scale;
    for (k, (q, o)) in along_run(p, 2.2 * s).into_iter().enumerate() {
        let mut sh = sub(p, "Heraldic Shield", vec![q + o * 0.02], 0.55 * s, 40 + k as u32);
        sh.nrm = o;
        sh.mat = (k % 2) as u8;
        super::pieces3::shield(&sh, m);
    }
}

/// Banner row: hanging banners all round a room every three metres, their tops at the height
/// you aim.
pub fn banner_row(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let s = p.scale;
    for (k, (q, o)) in along_run(p, 3.0 * s).into_iter().enumerate() {
        let mut b = sub(p, "Wall Banner", vec![q], 0.75 * s, 60 + k as u32);
        b.nrm = o;
        b.mat = p.mat;
        super::pieces4::banner(&b, m);
    }
}

/// Candle sconces: iron wall brackets of three candles each all round a room every three
/// metres at the height you aim; every other one lights the room.
pub fn sconce_row(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let s = p.scale;
    let lit = p.ruin < 0.7;
    for (k, (q, o)) in along_run(p, 3.0 * s).into_iter().enumerate() {
        let u = Vec3::new(-o.z, 0.0, o.x);
        let rot = yaw_to(o);
        m.layer = IRON;
        m.bx(q + o * 0.01, Vec3::new(0.06, 0.12, 0.01) * s, rot, 0.003);
        m.pipe(&[q + o * 0.02, q + o * (0.12 * s) + Y * (0.02 * s), q + o * (0.2 * s) + Y * (0.06 * s)], 0.012 * s, 4);
        let tray = q + o * (0.2 * s) + Y * (0.06 * s);
        m.beam(tray - u * (0.14 * s), tray + u * (0.14 * s), 0.02 * s, 0.02 * s, 0.0);
        for side in [-1.0f32, 0.0, 1.0] {
            let c = tray + u * (side * 0.12 * s);
            m.layer = IRON;
            m.lathe(c, Quat::IDENTITY, &[[0.0, 0.0], [0.035 * s, 0.0], [0.03 * s, 0.025 * s], [0.0, 0.02 * s]], 8);
            m.layer = PLASTER;
            m.tone = 0.8;
            let hgt = (0.1 + 0.08 * rnd(p.seed, (k * 3) as u32 + (side + 1.0) as u32)) * s;
            m.lathe(c + Y * (0.02 * s), Quat::IDENTITY, &[[0.016 * s, 0.0], [0.015 * s, hgt], [0.0, hgt + 0.004]], 6);
            m.tone = 0.5;
            if lit {
                m.glow = 5.0;
                m.lathe(c + Y * (0.024 * s + hgt), Quat::IDENTITY, &[[0.0, 0.0], [0.008 * s, 0.008 * s], [0.01 * s, 0.02 * s], [0.0, 0.04 * s]], 5);
                m.glow = 0.0;
            }
        }
        if lit && k % 2 == 0 {
            m.lights.push(tray + Y * (0.35 * s) + o * 0.15);
        }
    }
}
