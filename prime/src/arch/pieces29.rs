//! Architecture piece generators, part 29: village and waterside life. Hanging shop signs,
//! market awnings, lean-to sheds, washing lines, rowing boats, dovecotes.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Hanging shop sign: a wrought-iron bracket with a scroll under it, a painted board swinging
/// from two rings, its emblem (an anvil, a tankard or a key, by seed) carved on it.
pub fn shop_sign(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let reach = 1.0 * s;
    m.layer = IRON;
    m.bx(q + n * 0.02, Vec3::new(0.06 * s, 0.2 * s, 0.02), yaw_to(n), 0.003);
    m.beam(q + n * 0.02 + Y * (0.15 * s), q + n * reach + Y * (0.15 * s), 0.03 * s, 0.03 * s, 0.0);
    // a scroll brace under the arm
    let sc: Vec<Vec3> = (0..=10).map(|k| {
        let t = k as f32 / 10.0;
        q + n * (0.03 + t * reach * 0.7) + Y * (-0.15 * s + t * 0.3 * s - (t * PI).sin() * 0.08 * s)
    }).collect();
    m.pipe(&sc, 0.012 * s, 4);
    m.torus(q + n * (reach * 0.72) + Y * (0.08 * s), Quat::from_rotation_arc(Y, u), 0.06 * s, 0.01 * s, 0.0, TAU, 10, 3);
    // the board on two rings
    let ring = Quat::from_rotation_arc(Y, u);
    for e in [0.25f32, 0.85] {
        m.torus(q + n * (reach * e) + Y * (0.1 * s), ring, 0.03 * s, 0.006 * s, 0.0, TAU, 8, 3);
    }
    let sway = Quat::from_axis_angle(n, srnd(p.seed, 1) * 0.05);
    let bc = q + n * (reach * 0.55) + Y * (-0.2 * s);
    m.layer = OAK;
    m.tone = 0.42;
    m.bx(bc, Vec3::new(0.025, 0.24 * s, reach * 0.36), sway * yaw_to(u), 0.01);
    m.tone = 0.5;
    // the emblem on both faces
    m.layer = IRON;
    for side in [-1.0f32, 1.0] {
        let f = bc + u * (side * 0.03);
        match p.seed % 3 {
            0 => {
                m.bx(f + Y * (0.04 * s), Vec3::new(0.008, 0.04 * s, 0.12 * s), yaw_to(u), 0.0);
                m.bx(f - Y * (0.06 * s), Vec3::new(0.008, 0.06 * s, 0.05 * s), yaw_to(u), 0.0);
            }
            1 => {
                m.bx(f, Vec3::new(0.008, 0.1 * s, 0.07 * s), yaw_to(u), 0.0);
                m.torus(f + n * (0.09 * s), Quat::from_rotation_arc(Y, u), 0.05 * s, 0.012 * s, 0.0, TAU, 10, 3);
            }
            _ => {
                m.torus(f + n * (-0.08 * s), Quat::from_rotation_arc(Y, u), 0.05 * s, 0.012 * s, 0.0, TAU, 10, 3);
                m.bx(f + n * (0.04 * s), Vec3::new(0.008, 0.012 * s, 0.1 * s), yaw_to(u), 0.0);
                m.bx(f + n * (0.12 * s) - Y * (0.03 * s), Vec3::new(0.008, 0.03 * s, 0.012 * s), yaw_to(u), 0.0);
            }
        }
    }
}

/// Market awning: a striped cloth awning over a shop front on a timber frame with two front
/// poles, scalloped valance; click the wall above the door.
pub fn market_awning(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let (hw, d, drop) = (1.6 * s, 1.5 * s, 0.6 * s);
    let fy = (q.y - 2.6 * s).max(q.y - 4.0);
    m.layer = TIMBER;
    m.beam(q - u * hw + n * 0.05, q + u * hw + n * 0.05, 0.08, 0.1, 0.006);
    let front = q + n * d - Y * drop;
    m.beam(front - u * hw, front + u * hw, 0.08, 0.08, 0.006);
    for side in [-1.0f32, 1.0] {
        let pt = front + u * (side * hw);
        m.beam(pt, Vec3::new(pt.x, fy, pt.z), 0.08, 0.08, 0.006);
        m.beam(q + u * (side * hw) + n * 0.05, pt, 0.06, 0.06, 0.005);
    }
    // the cloth, in alternating stripes, sagging a little between the rails
    let strips = ((hw * 2.0 / 0.4).round() as usize).max(4);
    for k in 0..strips {
        let (x0, x1) = (-hw + 2.0 * hw * k as f32 / strips as f32, -hw + 2.0 * hw * (k + 1) as f32 / strips as f32);
        m.layer = if k % 2 == 0 { super::pieces4::CLOTH_RED } else { PLASTER };
        let sag = |x: f32| -0.06 * s * (1.0 - ((x / hw) * (x / hw)));
        let a0 = q + u * x0 + n * 0.05 + Y * 0.04;
        let a1 = q + u * x1 + n * 0.05 + Y * 0.04;
        let b0 = front + u * x0 + Y * (0.05 + sag(x0));
        let b1 = front + u * x1 + Y * (0.05 + sag(x1));
        let nrm = (b0 - a0).cross(u).normalize_or(Y);
        let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
        m.poly(&[a0, a1, b1, b0], nrm);
        m.poly(&[a0 - nrm * 0.005, b0 - nrm * 0.005, b1 - nrm * 0.005, a1 - nrm * 0.005], -nrm);
        // scalloped valance tab
        let mid = (b0 + b1) * 0.5;
        m.poly(&[b0, b1, mid - Y * (0.18 * s)], n);
        m.poly(&[b0 - n * 0.005, mid - Y * (0.18 * s) - n * 0.005, b1 - n * 0.005], -n);
    }
}

/// Lean-to shed: a sloping plank roof on posts against a wall, open in front, a workbench
/// and stacked boards under it.
pub fn lean_to(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let fy = (q.y / 0.5).floor() * 0.5;
    let base = Vec3::new(q.x, fy, q.z);
    let (hw, d, hb, hf) = (1.8 * s, 2.0 * s, 2.6 * s, 2.0 * s);
    m.layer = TIMBER;
    // wall plate, front beam, posts
    m.beam(base + Y * hb - u * hw + n * 0.08, base + Y * hb + u * hw + n * 0.08, 0.12, 0.14, 0.008);
    let fb = base + n * d + Y * hf;
    m.beam(fb - u * (hw + 0.1), fb + u * (hw + 0.1), 0.12, 0.14, 0.008);
    for k in [-1.0f32, 0.0, 1.0] {
        let pt = base + n * d + u * (k * hw);
        m.beam(pt, pt + Y * hf, 0.12, 0.12, 0.008);
    }
    // rafters and planks
    let nr = 5;
    for k in 0..nr {
        let x = (k as f32 / (nr - 1) as f32 - 0.5) * 2.0 * hw;
        m.beam(base + u * x + Y * (hb + 0.08) + n * 0.05, base + u * x + n * (d + 0.25) + Y * (hf + 0.02), 0.06, 0.1, 0.005);
    }
    let np = ((hw * 2.0 / 0.25).floor() as usize).max(4);
    for k in 0..np {
        if p.ruin > 0.3 && rnd(p.seed, k as u32) < p.ruin * 0.4 {
            continue;
        }
        let x = (k as f32 + 0.5) / np as f32 * 2.0 * hw - hw;
        let a = base + u * x + Y * (hb + 0.16) + n * 0.02;
        let b = base + u * x + n * (d + 0.35) + Y * (hf + 0.08);
        m.tone = 0.36 + 0.16 * rnd(p.seed, 100 + k as u32);
        m.beam(a, b, 0.23, 0.025, 0.004);
    }
    m.tone = 0.5;
    // workbench and boards
    m.layer = OAK;
    let wb = base + n * (d * 0.45) - u * (hw * 0.45);
    m.bx(wb + Y * 0.8, Vec3::new(0.8, 0.04, 0.3) * s, yaw_to(n), 0.006);
    for (dx, dz) in [(-0.7f32, -0.25f32), (0.7, -0.25), (-0.7, 0.25), (0.7, 0.25)] {
        m.bx(wb + u * (dx * s) + n * (dz * s) + Y * 0.39, Vec3::new(0.04, 0.39, 0.04), yaw_to(n), 0.004);
    }
    m.layer = TIMBER;
    for k in 0..5 {
        let c = base + n * (0.35 + 0.02 * k as f32) + u * (hw * 0.5) + Y * (1.0 + 0.0 * k as f32);
        let r = yaw_to(n) * Quat::from_rotation_x(-0.25 + 0.03 * k as f32);
        m.bx(c + n * (0.05 * k as f32), Vec3::new(0.12, 1.0, 0.012), r, 0.003);
    }
}

/// Washing line: a rope sagging between two forked poles with sheets and shirts pegged on
/// it, stirring a little; drag between the poles.
pub fn washing_line(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let s = p.scale;
    let h = 2.2 * s;
    m.layer = TIMBER;
    for e in [a, b] {
        m.tube(e, e + Y * h, 0.04 * s, 6);
        for side in [-1.0f32, 1.0] {
            m.tube(e + Y * (h - 0.05), e + Y * (h + 0.18) + Vec3::X * (side * 0.08), 0.02 * s, 4);
        }
    }
    let top_a = a + Y * (h - 0.02);
    let top_b = b + Y * (h - 0.02);
    let rope = catenary(top_a, top_b, (a.distance(b) * 0.05).min(0.4), 16);
    m.layer = BURLAP;
    m.tone = 0.55;
    m.pipe(&rope, 0.008 * s, 3);
    let len = a.distance(b);
    let dir = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::X);
    let side = Vec3::new(-dir.z, 0.0, dir.x);
    let n = ((len / (0.75 * s)).floor() as usize).max(1);
    for k in 0..n {
        let t = (k as f32 + 0.5) / n as f32;
        let i = ((t * (rope.len() - 1) as f32) as usize).min(rope.len() - 1);
        let top = rope[i];
        let w = (0.25 + 0.2 * rnd(p.seed, k as u32)) * s;
        let hh = (0.4 + 0.5 * rnd(p.seed, 10 + k as u32)) * s;
        let lean = side * (srnd(p.seed, 20 + k as u32) * 0.1);
        m.layer = [PLASTER, BURLAP, super::pieces4::CLOTH_BLUE, PLASTER][(k % 4) as usize];
        m.tone = 0.55 + 0.25 * rnd(p.seed, 30 + k as u32);
        let (p0, p1) = (top - dir * w, top + dir * w);
        let (p2, p3) = (p1 - Y * hh + lean, p0 - Y * hh + lean);
        m.poly(&[p0, p1, p2, p3], side);
        m.poly(&[p0 - side * 0.004, p3 - side * 0.004, p2 - side * 0.004, p1 - side * 0.004], -side);
        m.layer = OAK;
        m.tone = 0.5;
        for e in [p0, p1] {
            m.bx(e + Y * 0.02, Vec3::new(0.008, 0.03, 0.006), yaw_to(side), 0.0);
        }
    }
    m.tone = 0.5;
}

/// Rowing boat: a clinker-built boat drawn up on the shore, keeled over a little, oars inside,
/// a coil of rope; or afloat if set on water.
pub fn rowing_boat(p: &Piece, m: &mut Mb) {
    // the keel rests on the ground (the hull is built 5-12 cm up from q)
    let q = p.pts[0] - Y * 0.07;
    let rot = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_z(0.12);
    let s = p.scale;
    let (hl, hw, depth) = (2.0 * s, 0.65 * s, 0.5 * s);
    m.layer = p.layer();
    // hull: planks (strakes) following a curved section along the length
    let strakes = 5;
    let rings = 14;
    let hull = |i: usize, k: f32| -> Vec3 {
        let t = i as f32 / rings as f32 * 2.0 - 1.0;
        let w = hw * (1.0 - t * t).max(0.0).sqrt().max(0.02);
        let a = (k / strakes as f32) * FRAC_PI_2;
        let x = w * a.sin();
        let y = depth * (1.0 - a.cos()) + depth * 0.25 * t * t;
        Vec3::new(x, y, t * hl)
    };
    for side in [-1.0f32, 1.0] {
        for k in 0..strakes {
            m.tone = 0.38 + 0.08 * (k % 2) as f32;
            for i in 0..rings {
                let pts = [hull(i, k as f32), hull(i + 1, k as f32), hull(i + 1, k as f32 + 1.0), hull(i, k as f32 + 1.0)];
                let pts = pts.map(|v| q + rot * Vec3::new(v.x * side, v.y + 0.12, v.z));
                let c = (pts[0] + pts[2]) * 0.5;
                let inner = q + rot * Vec3::new(0.0, depth * 1.2, c.z - q.z);
                let nrm = (pts[1] - pts[0]).cross(pts[3] - pts[0]).normalize_or(Y);
                let nrm = if nrm.dot(c - inner) < 0.0 { -nrm } else { nrm };
                m.poly(&pts, nrm);
                m.poly(&[pts[0] - nrm * 0.01, pts[3] - nrm * 0.01, pts[2] - nrm * 0.01, pts[1] - nrm * 0.01], -nrm);
            }
        }
    }
    m.tone = 0.5;
    // keel, gunwales, thwarts
    m.beam(q + rot * Vec3::new(0.0, 0.1, -hl - 0.05), q + rot * Vec3::new(0.0, 0.1, hl + 0.05), 0.08, 0.1, 0.01);
    for side in [-1.0f32, 1.0] {
        let g: Vec<Vec3> = (0..=rings).map(|i| { let v = hull(i, strakes as f32); q + rot * Vec3::new(v.x * side, v.y + 0.15, v.z) }).collect();
        m.pipe(&g, 0.03 * s, 4);
    }
    for z in [-0.7f32, 0.1, 0.9] {
        let t = z * s / hl;
        let w = hw * (1.0 - t * t).max(0.0).sqrt() * 0.95;
        m.bx(q + rot * Vec3::new(0.0, depth * 0.85 + 0.12, z * s), Vec3::new(w, 0.025, 0.12), rot, 0.005);
    }
    // oars and rope
    m.layer = OAK;
    for side in [-1.0f32, 1.0] {
        let a = q + rot * Vec3::new(side * 0.25 * s, depth + 0.1, -1.2 * s);
        let b = q + rot * Vec3::new(side * 0.15 * s, depth + 0.2, 1.4 * s);
        m.tube(a, b, 0.025 * s, 5);
        m.bx(b + rot * Vec3::new(0.0, 0.0, 0.3 * s), Vec3::new(0.08, 0.01, 0.3) * s, rot, 0.003);
    }
    m.layer = BURLAP;
    m.tone = 0.45;
    for k in 0..3 {
        m.torus(q + rot * Vec3::new(0.2 * s, depth * 0.55 + 0.03 * k as f32, -1.5 * s), rot, (0.16 - 0.02 * k as f32) * s, 0.02 * s, 0.0, TAU, 14, 3);
    }
    m.tone = 0.5;
}

/// Dovecote: a round stone tower with tiers of nesting holes and landing ledges under a
/// conical tiled roof with a little lantern.
pub fn dovecote(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let (r, h) = (1.5 * s, 4.2 * s);
    m.layer = p.layer();
    m.lathe(q, Quat::IDENTITY, &[[0.0, 0.0], [r + 0.15, 0.0], [r + 0.15, 0.4 * s], [r, 0.5 * s], [r * 0.96, h], [0.0, h]], 24);
    // a door
    m.layer = TIMBER;
    let dd = Vec3::new(p.yaw.sin(), 0.0, p.yaw.cos());
    m.bx(q + dd * (r * 0.97) + Y * (0.95 * s), Vec3::new(0.38 * s, 0.9 * s, 0.05), yaw_to(dd), 0.01);
    // tiers of nesting holes with ledges
    m.layer = p.layer();
    for tier in 0..3 {
        let y = (2.3 + 0.55 * tier as f32) * s;
        m.torus(q + Y * (y - 0.14 * s), Quat::IDENTITY, r * 0.98, 0.05 * s, 0.0, TAU, 32, 4);
        let holes = 16;
        for k in 0..holes {
            let a = (k as f32 + 0.5 * (tier % 2) as f32) / holes as f32 * TAU;
            let d = Vec3::new(a.cos(), 0.0, a.sin());
            m.ao = 0.1;
            m.bx(q + d * (r * 0.965) + Y * y, Vec3::new(0.08 * s, 0.1 * s, 0.01), yaw_to(d), 0.0);
            m.ao = 1.0;
        }
    }
    // roof and lantern
    m.layer = super::pieces3::TILE;
    m.lathe(q + Y * h, Quat::IDENTITY, &[[0.0, 0.0], [r + 0.35, 0.0], [r + 0.3, 0.12], [0.45 * s, 1.7 * s], [0.0, 1.75 * s]], 24);
    m.layer = TIMBER;
    let lt = q + Y * (h + 1.6 * s);
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + TAU / 8.0;
        let d = Vec3::new(a.cos(), 0.0, a.sin()) * (0.3 * s);
        m.tube(lt + d, lt + d + Y * (0.45 * s), 0.03 * s, 4);
    }
    m.layer = super::pieces3::TILE;
    m.frustum(lt + Y * (0.45 * s), Quat::from_rotation_y(TAU / 8.0), Vec2::splat(0.36 * s), Vec2::splat(0.02), 0.4 * s);
}
