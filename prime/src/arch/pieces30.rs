//! Architecture piece generators, part 30: the camp on the ledge. A-frame tents, bell tents,
//! cliff platforms, hide racks, watch platforms.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

const Y: Vec3 = Vec3::Y;

/// A canvas quad, double-sided.
fn canvas(m: &mut Mb, pts: [Vec3; 4], out: Vec3) {
    m.poly(&pts, out);
    let back = pts.map(|p| p - out * 0.006);
    m.poly(&[back[0], back[3], back[2], back[1]], -out);
}

/// A-frame tent: canvas over a ridge pole on two uprights, guy ropes to pegs, one flap
/// tied open; torn and slumped when ruined.
pub fn tent(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hl, hw, h) = (1.4 * s, 1.1 * s, 1.6 * s);
    let slump = if p.ruin > 0.5 { 0.45 * s } else { 0.0 };
    m.layer = TIMBER;
    for e in [-1.0f32, 1.0] {
        m.tube(q + fz * (e * hl), q + fz * (e * hl) + Y * (h - slump * (e + 1.0) * 0.5), 0.03 * s, 5);
    }
    let ridge = |t: f32| q + fz * (t * hl) + Y * (h - slump * (t + 1.0) * 0.5 + 0.02);
    m.tube(ridge(-1.05), ridge(1.05), 0.025 * s, 5);
    m.layer = BURLAP;
    m.tone = 0.6;
    let n = 6;
    for side in [-1.0f32, 1.0] {
        for k in 0..n {
            let (t0, t1) = (-1.0 + 2.0 * k as f32 / n as f32, -1.0 + 2.0 * (k + 1) as f32 / n as f32);
            if p.ruin > 0.5 && side > 0.0 && k == 3 {
                continue;
            }
            let sag = |t: f32| (1.0 - t * t) * 0.06 * s;
            let a = ridge(t0);
            let b = ridge(t1);
            let c = q + fz * (t1 * hl) + fx * (side * hw) + Y * (0.05 + sag(t1));
            let d = q + fz * (t0 * hl) + fx * (side * hw) + Y * (0.05 + sag(t0));
            let out = (fx * side + Y * (hw / h)).normalize();
            canvas(m, if side > 0.0 { [a, b, c, d] } else { [b, a, d, c] }, out);
        }
    }
    // back end closed, front flaps: one closed, one tied back
    let back = [q - fz * hl + Y * (h + 0.02), q - fz * hl - fx * hw + Y * 0.05, q - fz * hl + fx * hw + Y * 0.05];
    m.poly(&back, -fz);
    m.poly(&[back[0], back[2], back[1]], fz);
    let fr = q + fz * hl;
    m.poly(&[fr + Y * (h + 0.02), fr - fx * hw + Y * 0.05, fr + Y * 0.05], fz);
    m.poly(&[fr + Y * (h + 0.02), fr + Y * 0.05, fr - fx * hw + Y * 0.05], -fz);
    m.poly(&[fr + Y * (h + 0.02), fr + fx * (hw * 0.5) + fz * 0.25 + Y * 0.3, fr + fx * (hw * 0.25) + Y * 0.05], fz);
    m.tone = 0.5;
    // guy ropes and pegs
    m.layer = TIMBER;
    for e in [-1.0f32, 1.0] {
        let top = ridge(e * 1.03);
        let peg = q + fz * (e * (hl + 1.0 * s));
        m.tube(top, peg + Y * 0.08, 0.006 * s, 3);
        m.tube(peg - Y * 0.05, peg + Y * 0.12, 0.02 * s, 4);
    }
}

/// Bell tent: a round canvas pavilion on a centre pole with a pennant, scalloped valance,
/// door flaps, guy ropes all round; the command tent of a camp.
pub fn bell_tent(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let (r, wall, h) = (2.2 * s, 1.2 * s, 3.4 * s);
    let seg = 16;
    let door = (p.yaw / TAU * seg as f32).round() as i32;
    m.layer = super::pieces4::CLOTH_RED;
    for k in 0..seg {
        let (a0, a1) = (TAU * k as f32 / seg as f32, TAU * (k + 1) as f32 / seg as f32);
        let d0 = Vec3::new(a0.cos(), 0.0, a0.sin());
        let d1 = Vec3::new(a1.cos(), 0.0, a1.sin());
        let mid = (d0 + d1).normalize_or(Vec3::X);
        // the wall (a gap for the door), then the cone up to the pole
        if (k as i32 - door).rem_euclid(seg as i32) != 0 {
            canvas(m, [q + d0 * r + Y * 0.02, q + d1 * r + Y * 0.02, q + d1 * r + Y * wall, q + d0 * r + Y * wall], mid);
        }
        let out = (mid * (h - wall) + Y * r).normalize();
        m.tone = if k % 2 == 0 { 0.5 } else { 0.42 };
        canvas(m, [q + d0 * r + Y * wall, q + d1 * r + Y * wall, q + Y * h, q + Y * h], out);
        m.tone = 0.5;
        // valance tab
        let mc = q + mid * (r + 0.02) + Y * wall;
        canvas(m, [q + d0 * (r + 0.02) + Y * wall, q + d1 * (r + 0.02) + Y * wall, mc - Y * (0.2 * s), mc - Y * (0.2 * s)], mid);
    }
    m.layer = OAK;
    m.tube(q, q + Y * (h + 0.6 * s), 0.05 * s, 6);
    m.lathe(q + Y * (h + 0.6 * s), Quat::IDENTITY, &[[0.05 * s, 0.0], [0.07 * s, 0.05 * s], [0.0, 0.12 * s]], 8);
    m.layer = super::pieces4::CLOTH_RED;
    let pt = q + Y * (h + 0.5 * s);
    m.poly(&[pt, pt + Vec3::X * (0.7 * s) + Y * (-0.1 * s), pt - Y * (0.25 * s)], Vec3::Z);
    m.poly(&[pt, pt - Y * (0.25 * s), pt + Vec3::X * (0.7 * s) + Y * (-0.1 * s)], -Vec3::Z);
    // guy ropes and pegs every other panel
    m.layer = TIMBER;
    for k in (0..seg).step_by(2) {
        let a = TAU * k as f32 / seg as f32;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let top = q + d * r + Y * wall;
        let peg = q + d * (r + 1.2 * s);
        m.tube(top, peg + Y * 0.06, 0.006 * s, 3);
        m.tube(peg - Y * 0.05, peg + Y * 0.12, 0.02 * s, 4);
    }
    let _ = PI;
}

/// Cliff platform: a timber deck bolted to a rock or wall face on raking braces, with a rail
/// along its open sides; the deck can be walked on. Click the face at the deck's height.
pub fn cliff_platform(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let fy = (q.y / 0.5).floor() * 0.5;
    let wall = Vec3::new(q.x, fy, q.z);
    let (hw, d) = (1.8 * s, 2.0 * s);
    m.layer = p.layer();
    // joists out from the face, planks across them
    for k in 0..4 {
        let x = (k as f32 / 3.0 - 0.5) * 2.0 * (hw - 0.1);
        m.beam(wall + u * x - Y * 0.12 + n * 0.0, wall + u * x - Y * 0.12 + n * d, 0.1, 0.14, 0.006);
        // raking brace from low on the face up to the joist's outer third
        m.beam(wall + u * x - Y * (1.4 * s), wall + u * x + n * (d * 0.65) - Y * 0.18, 0.09, 0.09, 0.006);
        m.layer = IRON;
        m.bx(wall + u * x + n * 0.02 - Y * (1.4 * s), Vec3::new(0.08, 0.12, 0.02), rot, 0.003);
        m.layer = p.layer();
    }
    let np = ((d / 0.22).floor() as usize).max(3);
    for k in 0..np {
        if p.ruin > 0.4 && rnd(p.seed, k as u32) < p.ruin * 0.3 {
            continue;
        }
        let z = (k as f32 + 0.5) / np as f32 * d;
        m.tone = 0.36 + 0.16 * rnd(p.seed, 50 + k as u32);
        m.bx(wall + n * z - Y * 0.03, Vec3::new(hw, 0.025, 0.1), rot, 0.004);
    }
    m.tone = 0.5;
    // rails on the open sides
    let corners = [wall - u * hw + n * 0.05, wall - u * hw + n * d, wall + u * hw + n * d, wall + u * hw + n * 0.05];
    for c in &corners[1..3] {
        m.beam(*c - Y * 0.02, *c + Y * 1.0, 0.08, 0.08, 0.006);
    }
    for w in corners.windows(2) {
        m.beam(w[0] + Y * 1.0, w[1] + Y * 1.0, 0.07, 0.07, 0.006);
        m.beam(w[0] + Y * 0.5, w[1] + Y * 0.5, 0.05, 0.05, 0.004);
    }
}

/// Hide rack: a timber frame with stretched hides lashed in it, drying, a scraping log
/// beside it.
pub fn hide_rack(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, h) = (1.0 * s, 1.9 * s);
    m.layer = TIMBER;
    for side in [-1.0f32, 1.0] {
        m.tube(q + fx * (side * hw), q + fx * (side * hw) + Y * h, 0.04 * s, 5);
        m.tube(q + fx * (side * hw) + Y * (h * 0.6) - fz * (0.5 * s), q + fx * (side * hw) + Y * (h * 0.95), 0.03 * s, 4);
    }
    for y in [0.3f32, h - 0.1] {
        m.tube(q - fx * (hw + 0.1) + Y * y, q + fx * (hw + 0.1) + Y * y, 0.03 * s, 5);
    }
    m.layer = BURLAP;
    for k in 0..2 {
        let cx = (k as f32 - 0.5) * hw;
        let c = q + fx * cx + Y * (h * 0.55);
        m.tone = 0.3 + 0.1 * k as f32;
        let w = 0.38 * s;
        let hh = 0.62 * s;
        let pts = [c - fx * w + Y * hh, c + fx * w + Y * hh, c + fx * (w * 0.8) - Y * hh, c - fx * (w * 0.8) - Y * hh];
        canvas(m, pts, fz);
        // lashings to the frame
        m.layer = TIMBER;
        m.tone = 0.3;
        for (a, b) in [(pts[0], q + fx * (cx - w) + Y * (h - 0.1)), (pts[1], q + fx * (cx + w) + Y * (h - 0.1)), (pts[2], q + fx * (cx + w * 0.8) + Y * 0.3), (pts[3], q + fx * (cx - w * 0.8) + Y * 0.3)] {
            m.tube(a, b, 0.005, 3);
        }
        m.layer = BURLAP;
    }
    m.tone = 0.5;
    m.layer = TIMBER;
    let lg = q + fz * (1.0 * s) + Y * (0.2 * s);
    m.tube(lg - fx * (0.8 * s), lg + fx * (0.8 * s) + Y * (0.15 * s), 0.18 * s, 8);
}

/// Watch platform: a timber lookout on four stilts with cross bracing, a plank deck behind a
/// palisade-topped rail, a ladder up one side; its deck can be walked on.
pub fn watch_platform(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, h) = (1.4 * s, 4.0 * s);
    m.layer = p.layer();
    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for (cx, cz) in corners {
        let base = q + fx * (cx * (hw + 0.15)) + fz * (cz * (hw + 0.15));
        let top = q + fx * (cx * hw) + fz * (cz * hw) + Y * (h + 1.1);
        m.beam(base, top, 0.16, 0.16, 0.01);
    }
    // cross braces on each face
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let pa = |y: f32| q + fx * (a.0 * hw) + fz * (a.1 * hw) + Y * y;
        let pb = |y: f32| q + fx * (b.0 * hw) + fz * (b.1 * hw) + Y * y;
        m.beam(pa(0.4), pb(h - 0.4), 0.08, 0.08, 0.006);
        m.beam(pb(0.4), pa(h - 0.4), 0.08, 0.08, 0.006);
        m.beam(pa(h + 1.0), pb(h + 1.0), 0.09, 0.09, 0.006);
        // palisade boards round the deck
        let nb = ((hw * 2.0 / 0.2) as usize).max(4);
        for i in 0..nb {
            let t = (i as f32 + 0.5) / nb as f32;
            let c = pa(h).lerp(pb(h), t);
            let tip = 1.0 + 0.12 * rnd(p.seed, (k * 40 + i) as u32);
            m.bx(c + Y * (tip * 0.5), Vec3::new(0.09, tip * 0.5, 0.025), yaw_to((pb(0.0) - pa(0.0)).normalize_or(Vec3::X)) * Quat::from_rotation_y(PI * 0.5), 0.004);
        }
    }
    // the deck
    m.bx(q + Y * (h - 0.06), Vec3::new(hw + 0.1, 0.06, hw + 0.1), rot, 0.008);
    // a ladder up the front
    let lb = q + fz * (hw + 0.45);
    for side in [-1.0f32, 1.0] {
        m.beam(lb + fx * (side * 0.25), lb + fx * (side * 0.25) + Y * (h + 0.9) - fz * 0.3, 0.06, 0.06, 0.004);
    }
    let nr = (h / 0.3) as usize;
    for i in 1..nr {
        let t = i as f32 / nr as f32;
        let c = lb + Y * ((h + 0.9) * t) - fz * (0.3 * t);
        m.tube(c - fx * 0.25, c + fx * 0.25, 0.018, 4);
    }
}
