//! Architecture piece generators, part 8: lived-in interiors. Fireplaces, beds, cupboards,
//! wall shelves with pots, cauldrons, plain leaded glass for ordinary windows.

use super::mesh::*;
use super::pieces::*;
use super::pieces3::BRICK;
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const Y: Vec3 = Vec3::Y;

fn fire(m: &mut Mb, seed: u32, at: Vec3, w: f32) {
    m.layer = TIMBER;
    m.tone = 0.25;
    for k in 0..3u32 {
        let a = k as f32 * 1.1 + rnd(seed, k) * 0.4;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(at - d * (w * 0.45) + Y * 0.05, at + d * (w * 0.45) + Y * 0.09, 0.05, 6);
    }
    m.tone = 0.5;
    super::pieces2::fire_tongues(m, seed, at + Y * 0.08, w * 0.28, 0.5);
    m.lights.push(at + Y * 0.5);
}

/// Stone fireplace against a wall: hearth, jambs, a moulded mantel, a chimney breast rising
/// to the ceiling, a fire.
pub fn fireplace(p: &Piece, m: &mut Mb) {
    let (b, t) = (p.pts[0], p.pts[1]);
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let s = p.scale;
    let base = Vec3::new(b.x, b.y, b.z);
    let top = (t.y - b.y).max(2.4);
    m.layer = p.layer();
    m.bx(base + n * 0.45 + Y * 0.06, Vec3::new(1.1 * s, 0.06, 0.5), rot, 0.02);
    for sx in [-1.0f32, 1.0] {
        m.bx(base + u * (sx * 0.72 * s) + n * 0.3 + Y * 0.65, Vec3::new(0.16 * s, 0.6, 0.3), rot, 0.02);
    }
    m.bx(base + n * 0.32 + Y * 1.32, Vec3::new(0.95 * s, 0.1, 0.34), rot, 0.02);
    m.bx(base + n * 0.38 + Y * 1.48, Vec3::new(1.05 * s, 0.06, 0.4), rot, 0.02);
    // the fire box back and the breast up to the ceiling
    m.ao = 0.3;
    m.bx(base + n * 0.04 + Y * 0.66, Vec3::new(0.58 * s, 0.6, 0.04), rot, 0.0);
    m.ao = 1.0;
    m.bx(base + n * 0.2 + Y * (1.54 + (top - 1.54) * 0.5), Vec3::new(0.8 * s, (top - 1.54) * 0.5, 0.2), rot, 0.02);
    m.layer = BRICK;
    m.ao = 0.4;
    m.bx(base + n * 0.25 + Y * 0.09, Vec3::new(0.55 * s, 0.03, 0.22), rot, 0.0);
    m.ao = 1.0;
    fire(m, p.seed, base + n * 0.3 + Y * 0.1, 0.8 * s);
    // a pot hook and a few things on the mantel
    m.layer = IRON;
    m.tube(base + n * 0.1 + Y * 1.2, base + n * 0.3 + Y * 1.2, 0.012, 4);
    m.chain(base + n * 0.3 + Y * 1.2, base + n * 0.3 + Y * 0.75, 0.0, 0.025, 0.005);
    m.layer = super::pieces3::TILE;
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 0.5 * s + srnd(p.seed, 40 + k) * 0.08;
        m.lathe(base + u * x + n * 0.38 + Y * 1.54, Quat::IDENTITY, &[[0.05, 0.0], [0.08, 0.06], [0.07, 0.14], [0.04, 0.18], [0.045, 0.2], [0.0, 0.2]], 10);
    }
}

/// Wooden bed with a straw mattress, a blanket and a bolster.
pub fn bed(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        for (sz, h) in [(-1.0f32, 0.95f32), (1.0, 0.55)] {
            m.beam(q + fx * (sx * 0.48 * s) + fz * (sz * 1.0 * s), q + fx * (sx * 0.48 * s) + fz * (sz * 1.0 * s) + Y * h, 0.07, 0.07, 0.01);
        }
        m.bx(q + fx * (sx * 0.48 * s) + Y * 0.32, Vec3::new(0.03, 0.08, 1.0 * s), rot, 0.006);
    }
    m.bx(q - fz * (1.0 * s) + Y * 0.72, Vec3::new(0.48 * s, 0.2, 0.025), rot, 0.006);
    m.bx(q + fz * (1.0 * s) + Y * 0.42, Vec3::new(0.48 * s, 0.1, 0.025), rot, 0.006);
    m.layer = BURLAP;
    m.tone = 0.45;
    m.bx(q + Y * 0.45, Vec3::new(0.45 * s, 0.08, 0.97 * s), rot, 0.05);
    m.tone = 0.5;
    let blanket = if p.mat % 2 == 0 { super::pieces4::CLOTH_RED } else { super::pieces4::CLOTH_BLUE };
    m.layer = blanket;
    m.bx(q + Y * 0.545 + fz * (0.25 * s), Vec3::new(0.49 * s, 0.025, 0.65 * s), rot * Quat::from_rotation_x(0.02), 0.02);
    m.layer = BURLAP;
    m.tone = 0.55;
    m.lathe_s(q + Y * 0.58 - fz * (0.75 * s) - fx * (0.4 * s), Quat::from_rotation_z(PI * 0.5) * Quat::from_rotation_x(0.0), Vec3::new(1.0, 1.0, 1.0), &[[0.0, 0.0], [0.09, 0.06], [0.1, 0.4 * s], [0.09, 0.74 * s], [0.0, 0.8 * s]], 10, (0, 0.0));
    m.tone = 0.5;
}

/// Tall cupboard against a wall, doors ajar when ruined.
pub fn cupboard(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let s = p.scale;
    let (w, h, d) = (0.55 * s, 1.9, 0.26);
    let base = Vec3::new(q.x, q.y, q.z) + n * d;
    m.layer = p.layer();
    m.bx(base + Y * (h * 0.5), Vec3::new(w, h * 0.5, d), rot, 0.015);
    m.bx(base + Y * (h + 0.04), Vec3::new(w + 0.05, 0.04, d + 0.04), rot, 0.015);
    m.bx(base + Y * 0.06, Vec3::new(w + 0.03, 0.06, d + 0.02), rot, 0.01);
    let ajar = if p.ruin > 0.4 { 0.9 * p.ruin } else { 0.0 };
    for sx in [-1.0f32, 1.0] {
        let hinge = base + u * (sx * w) + n * (d + 0.01);
        let sw = Quat::from_rotation_y(sx * ajar);
        let along = sw * (-u * sx);
        m.tone = 0.42;
        m.bx(hinge + along * (w * 0.5) + Y * (h * 0.52), Vec3::new(w * 0.5 - 0.01, h * 0.42, 0.015), yaw_to(sw * n), 0.006);
        m.tone = 0.5;
        m.layer = IRON;
        m.lathe(hinge + along * (w * 0.85) + Y * (h * 0.52) + sw * n * 0.02, Quat::from_rotation_arc(Y, sw * n), &[[0.012, 0.0], [0.02, 0.01], [0.0, 0.025]], 6);
        m.layer = p.layer();
    }
}

/// Wall shelf on brackets with jars and pots.
pub fn wall_shelf(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + n * 0.14, Vec3::new(0.7 * s, 0.025, 0.14), rot, 0.006);
    for sx in [-0.5f32, 0.5] {
        m.prism(&[Vec2::new(0.0, 0.0), Vec2::new(0.24, 0.0), Vec2::new(0.0, -0.2)], q + u * (sx * s), n, Y, u, -0.02, 0.02);
    }
    let mut x = -0.6 * s;
    let mut k = 0u32;
    while x < 0.6 * s {
        k += 1;
        let r = 0.04 + 0.04 * rnd(p.seed, k);
        let h = 0.08 + 0.14 * rnd(p.seed, 100 + k);
        if rnd(p.seed, 200 + k) > p.ruin * 0.5 {
            m.layer = if k % 3 == 0 { BRONZE } else { super::pieces3::TILE };
            m.tone = 0.35 + 0.3 * rnd(p.seed, 300 + k);
            m.lathe(q + u * (x + r) + n * 0.14 + Y * 0.025, Quat::IDENTITY, &[[r * 0.7, 0.0], [r, h * 0.3], [r * 0.9, h * 0.75], [r * 0.5, h * 0.9], [r * 0.55, h], [0.0, h]], 10);
        }
        x += r * 2.0 + 0.05;
    }
    m.tone = 0.5;
}

/// Iron cauldron on legs over embers.
pub fn cauldron(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = IRON;
    m.lathe(q + Y * (0.22 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.25 * s, 0.03], [0.36 * s, 0.18 * s], [0.34 * s, 0.4 * s], [0.3 * s, 0.46 * s], [0.33 * s, 0.48 * s], [0.31 * s, 0.5 * s], [0.27 * s, 0.44 * s], [0.0, 0.42 * s]], 16);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(q + d * (0.3 * s), q + d * (0.22 * s) + Y * (0.28 * s), 0.025 * s, 5);
    }
    m.torus(q + Y * (0.72 * s), Quat::from_rotation_x(PI * 0.5), 0.3 * s, 0.012, 0.0, PI, 14, 4);
    m.layer = RUBBLE;
    m.glow = 2.0;
    for k in 0..7u32 {
        let a = rnd(p.seed, k) * TAU;
        let r = rnd(p.seed, 10 + k).sqrt() * 0.25 * s;
        m.bx(q + Vec3::new(a.cos() * r, 0.04, a.sin() * r), Vec3::splat(0.05), Quat::from_euler(EulerRot::XYZ, a, a * 0.7, 0.0), 0.01);
    }
    m.glow = 0.0;
    m.lights.push(q + Y * 0.3);
}

/// Plain leaded glass: small dark diamond panes in lead cames, for ordinary windows.
pub fn leaded_glass(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.2);
    let hgt = (hi.y - lo.y).max(0.3);
    let z = -p.w.max(0.25) * 0.35;
    let at = |x: f32, y: f32, dz: f32| lo + u * x + Y * y + n * (z + dz);
    m.layer = super::pieces3::SLATE;
    m.tone = 0.25;
    for side in [1.0f32, -1.0] {
        m.poly(&[at(0.0, 0.0, 0.003 * side), at(wid, 0.0, 0.003 * side), at(wid, hgt, 0.003 * side), at(0.0, hgt, 0.003 * side)], n * side);
    }
    m.tone = 0.5;
    m.layer = IRON;
    let step = 0.16;
    let k = ((wid + hgt) / step).ceil() as i32;
    for i in -k..=k {
        let o = i as f32 * step;
        for dir in [1.0f32, -1.0] {
            // diagonal came clipped to the pane
            let (mut a, mut b) = (Vec2::new(o, 0.0), Vec2::new(o + dir * hgt, hgt));
            let clip = |p: &mut Vec2, q: Vec2| {
                if p.x < 0.0 {
                    let t = (0.0 - p.x) / (q.x - p.x);
                    *p = *p + (q - *p) * t;
                } else if p.x > wid {
                    let t = (wid - p.x) / (q.x - p.x);
                    *p = *p + (q - *p) * t;
                }
            };
            clip(&mut a, b);
            clip(&mut b, a);
            if a.x >= -1e-3 && a.x <= wid + 1e-3 && b.x >= -1e-3 && b.x <= wid + 1e-3 && a.distance(b) > 0.02 {
                m.beam(at(a.x, a.y, 0.0), at(b.x, b.y, 0.0), 0.012, 0.012, 0.0);
            }
        }
    }
}

/// Fog gate: a wall of white mist filling an opening (boss doors, area thresholds), on a worn
/// stone threshold. The mist is a fog volume the piece owns.
pub fn fog_gate(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.5);
    let hgt = (hi.y - lo.y).max(0.8);
    let t = p.w.max(0.25);
    m.layer = p.layer();
    m.bx(lo + u * (wid * 0.5) - n * (t * 0.5) + Y * 0.02, Vec3::new(wid * 0.5 + 0.05, 0.04, t * 0.5 + 0.08), yaw_to(n), 0.015);
    let size = Vec3::new(wid + 0.3, hgt * 1.8, 0.7);
    let c = lo + u * (wid * 0.5) - n * (t * 0.5) + Y * (size.y * 0.5);
    let yaw = u.x.atan2(u.z) - std::f32::consts::FRAC_PI_2;
    m.fog.push((c, size, yaw));
}

/// Wooden hoarding: a timber fighting gallery jutting from a wall top on putlog beams, a
/// planked outer wall with gaps, a shed roof (follows the wall-top outline).
pub fn hoarding(p: &Piece, m: &mut Mb) {
    let sg = segs(&p.pts, p.closed);
    let reach = 1.0;
    let mut id = 0u32;
    for s in &sg {
        let rot = yaw_to(s.hd);
        let n = ((s.len / 1.2).round() as usize).max(1);
        m.layer = TIMBER;
        // putlogs and posts
        for i in 0..=n {
            id += 1;
            let q = s.a.lerp(s.b, i as f32 / n as f32);
            m.tone = 0.3 + 0.2 * rnd(p.seed, id);
            m.beam(q - s.o * 0.5 - Y * 0.3, q + s.o * (reach + 0.1) - Y * 0.3, 0.14, 0.16, 0.015);
            m.beam(q + s.o * reach - Y * 0.2, q + s.o * reach + Y * 2.3, 0.1, 0.1, 0.012);
            // a raking strut under each putlog
            m.beam(q + s.o * 0.05 - Y * 1.2, q + s.o * (reach - 0.1) - Y * 0.35, 0.09, 0.09, 0.01);
        }
        // floor planks across the gallery
        m.layer = OAK;
        let np = ((s.len / 0.25).floor() as usize).max(1);
        for k in 0..np {
            id += 1;
            if rnd(p.seed, id) < p.ruin * 0.35 {
                continue;
            }
            let c = s.a.lerp(s.b, (k as f32 + 0.5) / np as f32) + s.o * (reach * 0.5) - Y * 0.19;
            m.tone = 0.32 + 0.22 * rnd(p.seed, 500 + id);
            m.bx(c, Vec3::new(reach * 0.5, 0.025, 0.115), rot * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), 0.005);
        }
        // outer wall boards with gaps
        let nb = ((s.len / 0.22).floor() as usize).max(1);
        for k in 0..nb {
            id += 1;
            if k % 5 == 2 || rnd(p.seed, id) < p.ruin * 0.3 {
                continue;
            }
            let c = s.a.lerp(s.b, (k as f32 + 0.5) / nb as f32) + s.o * (reach + 0.06) + Y * 0.85;
            m.tone = 0.3 + 0.25 * rnd(p.seed, 900 + id);
            m.bx(c, Vec3::new(0.02, 1.0 + 0.04 * srnd(p.seed, 950 + id), 0.1), rot, 0.004);
        }
        // the rails between the posts that the boards are nailed to
        m.layer = TIMBER;
        for y in [0.2f32, 1.6] {
            m.beam(s.a + s.o * reach + Y * y, s.b + s.o * reach + Y * y, 0.08, 0.08, 0.01);
        }
        // shed roof sloping out
        m.layer = super::pieces3::SLATE;
        let a0 = s.a - s.o * 0.4 + Y * 2.75;
        let a1 = s.a + s.o * (reach + 0.35) + Y * 2.05;
        let b0 = s.b - s.o * 0.4 + Y * 2.75;
        let b1 = s.b + s.o * (reach + 0.35) + Y * 2.05;
        let nrm = (a1 - a0).cross(b0 - a0).normalize_or(Y);
        let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
        m.poly(&[a0, a1, b1, b0], nrm);
        m.poly(&[a0 - nrm * 0.04, a1 - nrm * 0.04, b1 - nrm * 0.04, b0 - nrm * 0.04], -nrm);
    }
    m.tone = 0.5;
}
