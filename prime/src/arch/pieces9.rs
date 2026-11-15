//! Architecture piece generators, part 9: Solomonic (twisted) columns, kneeling angels, grave
//! lanterns, catacomb burial niches, drain grates, stocks, votive candle racks, epitaph
//! plaques.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Closed-in-`j` surface grid: `pos(k, j)` for rings k in 0..=rings and segments j in 0..seg
/// (wrapping). Normals come from central differences, oriented away from the axis.
fn grid_surface(m: &mut Mb, rings: usize, seg: usize, axis_at: &dyn Fn(usize) -> Vec3, pos: &dyn Fn(usize, usize) -> Vec3) {
    let p = |k: usize, j: usize| pos(k, j % seg);
    let nrm = |k: usize, j: usize| -> Vec3 {
        let k0 = k.saturating_sub(1);
        let k1 = (k + 1).min(rings);
        let du = p(k1, j) - p(k0, j);
        let dv = p(k, j + 1) - p(k, j + seg - 1);
        let n = dv.cross(du).normalize_or(Vec3::X);
        let out = p(k, j) - axis_at(k);
        if n.dot(out) < 0.0 { -n } else { n }
    };
    let idx: Vec<Vec<u32>> = (0..=rings).map(|k| (0..=seg).map(|j| m.v(p(k, j), nrm(k, j % seg))).collect()).collect();
    for k in 0..rings {
        for j in 0..seg {
            m.quad(idx[k][j], idx[k][j + 1], idx[k + 1][j + 1], idx[k + 1][j]);
        }
    }
}

/// Solomonic column: a spiral-twisted shaft on a moulded base, under a foliate capital.
pub fn twisted_column(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let h = p.h.max(1.6);
    let rot = Quat::from_rotation_y(p.yaw);
    let r = 0.28 * p.scale;
    m.layer = p.layer();
    m.bx(q + Y * 0.08, Vec3::new(r * 1.5, 0.08, r * 1.5), rot, 0.02);
    m.lathe(q + Y * 0.16, Quat::IDENTITY, &[[r * 1.35, 0.0], [r * 1.38, 0.05], [r * 1.25, 0.1], [r * 1.1, 0.13], [r * 1.15, 0.18], [r * 1.02, 0.24], [r, 0.26]], 24);
    let (s0, s1) = (0.42, h - 0.62);
    let len = s1 - s0;
    let turns = (len / 0.9).round().max(2.0);
    let (rings, seg) = (((len / 0.06) as usize).max(16), 24usize);
    let base = q + Y * s0;
    grid_surface(
        m,
        rings,
        seg,
        &|k| base + Y * (len * k as f32 / rings as f32),
        &|k, j| {
            let t = k as f32 / rings as f32;
            let a = j as f32 / seg as f32 * TAU;
            // two-start spiral ridges; the whole shaft also sways round the axis
            let ridge = (2.0 * (a - t * turns * TAU)).cos();
            let rr = r * (0.84 + 0.16 * ridge) * (1.0 - 0.06 * t);
            let sway = Vec3::new((t * turns * TAU).cos(), 0.0, (t * turns * TAU).sin()) * (r * 0.12);
            base + sway + Vec3::new(a.cos() * rr, len * t, a.sin() * rr)
        },
    );
    // foliate capital: a bell with two rings of upturned leaves
    let cap = q + Y * s1;
    m.lathe(cap, Quat::IDENTITY, &[[r * 0.8, 0.0], [r * 0.95, 0.04], [r * 0.85, 0.08], [r * 1.0, 0.3], [r * 1.25, 0.42]], 24);
    for (row, (yy, n, l)) in [(0.1f32, 8, 0.2f32), (0.24, 8, 0.2)].iter().enumerate() {
        for k in 0..*n {
            let a = (k as f32 + row as f32 * 0.5) / *n as f32 * TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            let r2 = Quat::from_rotation_arc(Vec3::Z, d) * Quat::from_rotation_x(-0.9);
            let leaf = [Vec2::new(-0.05, 0.0), Vec2::new(0.05, 0.0), Vec2::new(0.035, *l * 0.7), Vec2::new(0.0, *l), Vec2::new(-0.035, *l * 0.7)];
            let o = cap + Y * *yy + d * (r * 0.9);
            m.prism(&leaf.map(|v| v * p.scale), o, r2 * Vec3::X, r2 * Vec3::Y, r2 * Vec3::Z, -0.012, 0.012);
        }
    }
    m.bx(q + Y * (h - 0.13), Vec3::new(r * 1.55, 0.13, r * 1.55), rot, 0.02);
}

/// Kneeling angel: a robed figure on one knee, head bowed over clasped hands, great feathered
/// wings folded and raised behind.
pub fn kneeling_angel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let at = |x: f32, y: f32, z: f32| q + fx * (x * s) + Y * (y * s) + fz * (z * s);
    m.layer = p.layer();
    // plinth
    m.bx(at(0.0, 0.12, 0.0), Vec3::new(0.62, 0.12, 0.62) * s, rot, 0.02);
    m.bx(at(0.0, 0.32, 0.0), Vec3::new(0.52, 0.08, 0.52) * s, rot, 0.02);
    let base = at(0.0, 0.4, 0.0);
    // kneeling robe: a low draped mass, the front knee raised
    m.lathe_s(base, rot, Vec3::new(1.2, 1.0, 1.05) * s, &[[0.4, 0.0], [0.42, 0.06], [0.36, 0.3], [0.3, 0.55], [0.26, 0.72], [0.0, 0.74]], 40, (10, 0.08));
    m.lathe_s(at(0.12, 0.4, 0.22), rot * Quat::from_rotation_x(-1.1), Vec3::splat(s), &[[0.0, 0.0], [0.12, 0.04], [0.13, 0.25], [0.1, 0.4], [0.0, 0.42]], 12, (0, 0.0));
    // torso and bowed head
    m.lathe_s(at(0.0, 1.1, 0.0), rot * Quat::from_rotation_x(0.12), Vec3::new(1.15, 1.0, 0.85) * s, &[[0.25, 0.0], [0.26, 0.2], [0.22, 0.42], [0.12, 0.52], [0.0, 0.54]], 24, (8, 0.05));
    let head = at(0.0, 1.73, 0.1);
    m.lathe_s(head, rot * Quat::from_rotation_x(0.5), Vec3::new(1.0, 1.1, 1.0) * s, &[[0.0, -0.11], [0.08, -0.09], [0.11, 0.0], [0.09, 0.09], [0.0, 0.12]], 14, (0, 0.0));
    // hair falling behind
    m.lathe_s(head - fz * (0.06 * s) - Y * (0.05 * s), rot * Quat::from_rotation_x(0.3), Vec3::new(1.1, 1.0, 0.9) * s, &[[0.0, 0.12], [0.11, 0.08], [0.12, -0.08], [0.08, -0.22], [0.0, -0.24]], 12, (6, 0.1));
    // arms to hands clasped before the chest
    for sx in [-1.0f32, 1.0] {
        m.pipe(&[at(sx * 0.24, 1.55, 0.0), at(sx * 0.26, 1.3, 0.12), at(sx * 0.05, 1.42, 0.28)], 0.06 * s, 8);
    }
    m.lathe_s(at(0.0, 1.42, 0.3), rot * Quat::from_rotation_x(FRAC_PI_2), Vec3::new(1.0, 1.0, 0.7) * s, &[[0.0, -0.06], [0.06, -0.03], [0.05, 0.06], [0.0, 0.08]], 10, (0, 0.0));
    // wings: three layers of long feathers fanned upward behind each shoulder
    for sx in [-1.0f32, 1.0] {
        let root = at(sx * 0.16, 1.5, -0.2);
        for (layer, (count, len, spread, back)) in [(9usize, 1.25f32, 0.9f32, 0.0f32), (8, 0.9, 0.75, 0.05), (7, 0.55, 0.6, 0.1)].iter().enumerate() {
            for k in 0..*count {
                let t = k as f32 / (*count - 1) as f32;
                // raised wing: feathers sweep from up-and-out to down-and-back
                let ang = (0.15 + t * *spread) * PI;
                let dir = (Y * ang.cos() + fx * (sx * 0.35 * ang.sin()) - fz * (0.55 + 0.4 * t)).normalize();
                let side = dir.cross(fz).normalize_or(fx);
                let fl = *len * (0.75 + 0.25 * (1.0 - (t - 0.3).abs())) * s;
                let o = root - fz * (*back * s) + dir * (0.05 * s) + Y * (layer as f32 * -0.04 * s);
                let feather = [Vec2::new(-0.045, 0.0), Vec2::new(0.045, 0.0), Vec2::new(0.06, fl * 0.55), Vec2::new(0.02, fl), Vec2::new(-0.03, fl * 0.7)];
                let nrm = side.cross(dir).normalize_or(fz);
                m.tone = 0.48 + 0.04 * layer as f32;
                m.prism(&feather.map(|v| Vec2::new(v.x * s, v.y)), o, side, dir, nrm, -0.012 * s, 0.012 * s);
            }
        }
    }
    m.tone = 0.5;
}

/// Grave lantern: a tall square stone post carrying a pierced lantern box and a capstone, a
/// candle burning inside.
pub fn grave_lantern(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.1 * s), Vec3::new(0.32, 0.1, 0.32) * s, rot, 0.02);
    m.frustum(q + Y * (0.2 * s), rot, Vec2::splat(0.2 * s), Vec2::splat(0.15 * s), 1.1 * s);
    m.bx(q + Y * (1.36 * s), Vec3::new(0.26, 0.06, 0.26) * s, rot, 0.015);
    let box_y = 1.42 * s;
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.bx(q + rot * Vec3::new(x * 0.19 * s, box_y + 0.2 * s, z * 0.19 * s), Vec3::new(0.05, 0.2, 0.05) * s, rot, 0.008);
    }
    m.bx(q + Y * (box_y + 0.43 * s), Vec3::new(0.3, 0.04, 0.3) * s, rot, 0.012);
    m.frustum(q + Y * (box_y + 0.47 * s), rot, Vec2::splat(0.3 * s), Vec2::splat(0.03 * s), 0.3 * s);
    m.lathe(q + Y * (box_y + 0.77 * s), Quat::IDENTITY, &[[0.04 * s, 0.0], [0.06 * s, 0.05 * s], [0.0, 0.14 * s]], 8);
    // candle and glow
    m.layer = PLASTER;
    m.tone = 0.8;
    m.lathe(q + Y * box_y, Quat::IDENTITY, &[[0.04, 0.0], [0.04, 0.12], [0.0, 0.125]], 8);
    m.tone = 0.5;
    m.glow = 6.0;
    m.lathe(q + Y * (box_y + 0.125), Quat::IDENTITY, &[[0.0, 0.0], [0.018, 0.015], [0.02, 0.04], [0.0, 0.09]], 6);
    m.glow = 0.0;
    m.lights.push(q + Y * (box_y + 0.2));
}

/// Catacomb burial niches on a wall: rows of recessed loculi in stone frames, some sealed with
/// a carved slab, some broken open with the slab in pieces on the floor below.
pub fn burial_niches(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let s = p.scale;
    let (cols, rows) = (4i32, 3i32);
    let (cw, rh) = (0.75 * s, 0.62 * s);
    let bottom = q.y - rows as f32 * rh * 0.5;
    let at = |x: f32, y: f32, o: f32| Vec3::new(q.x, bottom, q.z) + u * x + Y * y + n * o;
    m.layer = p.layer();
    let w0 = -(cols as f32) * cw * 0.5;
    // the framing grid standing proud of the wall
    for c in 0..=cols {
        let x = w0 + c as f32 * cw;
        m.bx(at(x, rows as f32 * rh * 0.5, 0.09), Vec3::new(0.07 * s, rows as f32 * rh * 0.5 + 0.06, 0.09), rot, 0.012);
    }
    for r in 0..=rows {
        let y = r as f32 * rh;
        m.bx(at(0.0, y, 0.1), Vec3::new(-w0 + 0.1, 0.06 * s, 0.1), rot, 0.012);
    }
    for r in 0..rows {
        for c in 0..cols {
            let k = (r * cols + c) as u32;
            let cx = w0 + (c as f32 + 0.5) * cw;
            let cy = (r as f32 + 0.5) * rh;
            // dark recess
            m.ao = 0.12;
            m.bx(at(cx, cy, 0.005), Vec3::new(cw * 0.5 - 0.06, rh * 0.5 - 0.05, 0.005), rot, 0.0);
            m.ao = 1.0;
            let roll = rnd(p.seed, k);
            if roll < 0.35 + p.ruin * 0.35 {
                // broken open: two shards on the floor below
                for f in 0..2 {
                    let fp = at(cx + srnd(p.seed, k * 3 + f) * 0.25, 0.04, 0.35 + 0.3 * rnd(p.seed, k * 5 + f));
                    let fp = Vec3::new(fp.x, bottom + 0.04, fp.z);
                    m.tone = 0.4 + 0.15 * rnd(p.seed, k * 7 + f);
                    m.bx(fp, Vec3::new(cw * 0.22, 0.03, rh * 0.18), rot * Quat::from_euler(EulerRot::YXZ, srnd(p.seed, k * 11 + f) * 0.8, 0.0, srnd(p.seed, k * 13 + f) * 0.15), 0.01);
                }
            } else {
                // sealed with a slab and a carved cross
                m.tone = 0.42 + 0.14 * rnd(p.seed, k + 100);
                m.bx(at(cx, cy, 0.04), Vec3::new(cw * 0.5 - 0.07, rh * 0.5 - 0.06, 0.03), rot * Quat::from_rotation_z(srnd(p.seed, k + 200) * 0.02), 0.008);
                m.tone = 0.5;
                m.ao = 0.5;
                m.bx(at(cx, cy + 0.02, 0.072), Vec3::new(0.012, rh * 0.22, 0.006), rot, 0.0);
                m.bx(at(cx, cy + 0.07, 0.072), Vec3::new(cw * 0.12, 0.012, 0.006), rot, 0.0);
                m.ao = 1.0;
            }
        }
    }
    m.tone = 0.5;
}

/// Iron drain grate in a stone frame over a dark pit.
pub fn drain_grate(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let h = 0.45 * s;
    m.layer = p.layer();
    for (dx, dz, wx, wz) in [(0.0f32, -1.0f32, 1.0f32, 0.15f32), (0.0, 1.0, 1.0, 0.15), (-1.0, 0.0, 0.15, 0.7), (1.0, 0.0, 0.15, 0.7)] {
        m.bx(q + fx * (dx * (h + 0.07 * s)) + fz * (dz * (h + 0.07 * s)) + Y * 0.02, Vec3::new(wx * (h + 0.15 * s), 0.05, wz * (h + 0.15 * s)), rot, 0.015);
    }
    m.ao = 0.05;
    m.bx(q - Y * 0.3, Vec3::new(h, 0.01, h), rot, 0.0);
    for (k, side) in [fx, -fx, fz, -fz].iter().enumerate() {
        let _ = k;
        m.poly(&[q + *side * h + (side.cross(Y)) * h, q + *side * h - (side.cross(Y)) * h, q + *side * h - side.cross(Y) * h - Y * 0.3, q + *side * h + side.cross(Y) * h - Y * 0.3], -*side);
    }
    m.ao = 1.0;
    m.layer = IRON;
    let nb = ((2.0 * h / 0.08) as usize).max(3);
    for k in 0..=nb {
        let x = -h + 2.0 * h * k as f32 / nb as f32;
        m.beam(q + fx * x - fz * h + Y * 0.0, q + fx * x + fz * h, 0.02, 0.03, 0.003);
    }
    for z in [-0.5f32, 0.0, 0.5] {
        m.beam(q - fx * h + fz * (z * h), q + fx * h + fz * (z * h), 0.03, 0.035, 0.004);
    }
}

/// Village stocks: two posts holding a pair of boards with holes for the neck and wrists.
pub fn stocks(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let fz = rot * Vec3::Z;
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        m.beam(q + fx * (sx * 0.8) - Y * 0.3, q + fx * (sx * 0.8) + Y * 1.35, 0.12, 0.12, 0.015);
        m.bx(q + fx * (sx * 0.8) + Y * 0.05, Vec3::new(0.1, 0.05, 0.3), rot, 0.01);
    }
    let yb = 1.05;
    // strips along the boards: (x0, x1, hole half-height cut from the meeting edge)
    let strips = [(-0.75f32, -0.44f32, 0.0f32), (-0.44, -0.32, 0.06), (-0.32, -0.1, 0.0), (-0.1, 0.1, 0.1), (0.1, 0.32, 0.0), (0.32, 0.44, 0.06), (0.44, 0.75, 0.0)];
    for (half, sgn) in [(0u32, -1.0f32), (1, 1.0)] {
        m.tone = 0.4 + 0.08 * half as f32;
        for (x0, x1, cut) in strips {
            let h = 0.16 - cut;
            let yc = yb + sgn * (cut + h * 0.5);
            m.bx(q + fx * ((x0 + x1) * 0.5) + Y * yc, Vec3::new((x1 - x0) * 0.5, h * 0.5, 0.05), rot, 0.004);
        }
    }
    m.tone = 0.5;
    m.layer = IRON;
    m.bx(q + fx * 0.78 + Y * yb + fz * 0.06, Vec3::new(0.03, 0.14, 0.01), rot, 0.003);
}

/// Votive candle rack: an iron stand of three stepped tiers full of small candles.
pub fn votive_rack(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.tube(q + fx * (sx * 0.55) + fz * (sz * 0.22), q + fx * (sx * 0.55) + fz * (sz * 0.22) + Y * (0.75 - sz * 0.15), 0.015, 5);
        }
    }
    // side rails from the front legs' tops to the back legs': they carry the middle tier
    for sx in [-1.0f32, 1.0] {
        m.tube(q + fx * (sx * 0.55) + fz * 0.22 + Y * 0.6, q + fx * (sx * 0.55) - fz * 0.22 + Y * 0.9, 0.015, 5);
    }
    let mut k = 0u32;
    for tier in 0..3 {
        let y = 0.6 + tier as f32 * 0.15;
        let z = 0.15 - tier as f32 * 0.15;
        m.layer = p.layer();
        m.bx(q + Y * y + fz * z, Vec3::new(0.58, 0.012, 0.07), rot, 0.003);
        for c in 0..9 {
            k += 1;
            let x = -0.5 + c as f32 * 0.125;
            let lit = rnd(p.seed, k) > 0.25 + p.ruin * 0.5;
            let h = 0.03 + 0.07 * rnd(p.seed, k + 50);
            m.layer = PLASTER;
            m.tone = 0.8;
            let base = q + fx * x + fz * z + Y * (y + 0.012);
            m.lathe(base, Quat::IDENTITY, &[[0.016, 0.0], [0.016, h], [0.0, h + 0.004]], 6);
            m.tone = 0.5;
            if lit {
                m.glow = 5.0;
                m.lathe(base + Y * (h + 0.004), Quat::IDENTITY, &[[0.0, 0.0], [0.008, 0.008], [0.009, 0.02], [0.0, 0.04]], 5);
                m.glow = 0.0;
            }
        }
    }
    m.lights.push(q + Y * 1.0);
}

/// Epitaph plaque on a wall: a moulded stone frame round an inscribed panel with a cross.
pub fn epitaph(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let s = p.scale;
    let (hw, hh) = (0.42 * s, 0.55 * s);
    m.layer = p.layer();
    m.bx(q + n * 0.03, Vec3::new(hw, hh, 0.03), rot, 0.01);
    for (dx, dy, wx, wy) in [(0.0f32, 1.0f32, 1.0f32, 0.0f32), (0.0, -1.0, 1.0, 0.0), (-1.0, 0.0, 0.0, 1.0), (1.0, 0.0, 0.0, 1.0)] {
        let c = q + u * (dx * hw) + Y * (dy * hh) + n * 0.05;
        m.bx(c, Vec3::new(wx * hw + 0.04, wy * hh + 0.04, 0.035), rot, 0.012);
    }
    // a pediment and a little cross on top
    m.prism(&[Vec2::new(-hw - 0.06, 0.0), Vec2::new(hw + 0.06, 0.0), Vec2::new(0.0, 0.22 * s)], q + Y * (hh + 0.04), u, Y, n, 0.0, 0.08);
    m.ao = 0.45;
    m.bx(q + n * 0.062 + Y * (hh * 0.45), Vec3::new(0.014, 0.12 * s, 0.004), rot, 0.0);
    m.bx(q + n * 0.062 + Y * (hh * 0.52), Vec3::new(0.07 * s, 0.014, 0.004), rot, 0.0);
    // inscription lines
    for k in 0..5 {
        let y = hh * 0.15 - k as f32 * 0.11 * s;
        let w = hw * (0.75 - 0.08 * rnd(p.seed, k));
        m.bx(q + n * 0.062 + Y * y, Vec3::new(w, 0.01, 0.003), rot, 0.0);
    }
    m.ao = 1.0;
}
