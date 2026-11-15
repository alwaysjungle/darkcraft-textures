//! Architecture piece generators, part 24: royal-capital grandeur. Triumphal arches,
//! classical colonnades, stone lantern pillars.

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

/// A classical column: base, fluted shaft, capital with an abacus, `h` tall.
fn column(m: &mut Mb, at: Vec3, h: f32, r: f32) {
    m.lathe(at, Quat::IDENTITY, &[[r * 1.35, 0.0], [r * 1.35, h * 0.03], [r * 1.2, h * 0.045], [r * 1.25, h * 0.06], [r * 1.05, h * 0.075], [0.0, h * 0.075]], 16);
    m.lathe_s(at + Y * (h * 0.075), Quat::IDENTITY, Vec3::ONE, &[[r, 0.0], [r * 0.86, h * 0.8]], 16, (16, 0.12));
    m.lathe(at + Y * (h * 0.875), Quat::IDENTITY, &[[r * 0.88, 0.0], [r * 0.95, h * 0.03], [r * 1.25, h * 0.08], [r * 1.25, h * 0.1], [0.0, h * 0.1]], 16);
    m.bx(at + Y * (h * 0.99), Vec3::new(r * 1.4, h * 0.012, r * 1.4), Quat::IDENTITY, 0.01);
}

/// Triumphal arch: a great freestanding arch with paired columns on its piers, a carved
/// archivolt and keystone, an attic storey with an inscription panel, statues on top.
pub fn triumphal_arch(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (span, pier, depth) = (4.4 * s, 1.8 * s, 2.2 * s);
    let spring = 5.0 * s;
    let r = span * 0.5;
    let top = spring + r + 1.0 * s;
    let attic = 2.0 * s;
    m.layer = p.layer();
    // piers
    for side in [-1.0f32, 1.0] {
        let c = q + fx * (side * (r + pier * 0.5));
        m.bx(c + Y * (0.4 * s), Vec3::new(pier * 0.5 + 0.12, 0.4 * s, depth * 0.5 + 0.12), rot, 0.03);
        m.bx(c + Y * (top * 0.5), Vec3::new(pier * 0.5, top * 0.5, depth * 0.5), rot, 0.02);
        // paired columns on both faces
        for face in [-1.0f32, 1.0] {
            for k in [-1.0f32, 1.0] {
                let cc = c + fz * (face * (depth * 0.5 + 0.28 * s)) + fx * (k * pier * 0.3);
                m.bx(cc + Y * (0.45 * s), Vec3::new(0.34, 0.45, 0.34) * s, rot, 0.02);
                column(m, cc + Y * (0.9 * s), top - 0.9 * s - 0.05, 0.22 * s);
            }
            // a statue niche between the columns
            m.ao = 0.35;
            m.bx(c + fz * (face * (depth * 0.5 + 0.006)) + Y * (spring * 0.55), Vec3::new(0.32 * s, 0.9 * s, 0.006), rot, 0.0);
            m.ao = 1.0;
        }
    }
    // archivolt: voussoirs round the opening through the full depth, a keystone
    let o = q - fx * r + Y * spring;
    for j in 0..15 {
        let (a0, a1) = (PI * j as f32 / 15.0, PI * (j + 1) as f32 / 15.0);
        let pt = |a: f32, rr: f32| Vec2::new(r - a.cos() * rr, a.sin() * rr);
        let poly = [pt(a0, r), pt(a1, r), pt(a1, r + 0.55 * s), pt(a0, r + 0.55 * s)];
        m.tone = 0.44 + 0.1 * rnd(p.seed, j);
        m.prism(&poly, o, fx, Y, fz, -depth * 0.5 - 0.05, depth * 0.5 + 0.05);
    }
    m.tone = 0.5;
    // spandrel fill up to the entablature
    for j in 0..10 {
        let (a0, a1) = (PI * j as f32 / 10.0, PI * (j + 1) as f32 / 10.0);
        let pt = |a: f32| Vec2::new(r - a.cos() * (r + 0.5 * s), a.sin() * (r + 0.5 * s));
        let (p0, p1) = (pt(a0), pt(a1));
        let poly = [p0, p1, Vec2::new(p1.x, top - spring), Vec2::new(p0.x, top - spring)];
        m.prism(&poly, o, fx, Y, fz, -depth * 0.5, depth * 0.5);
    }
    let kc = q + Y * (spring + r + 0.25 * s);
    m.bx(kc, Vec3::new(0.3 * s, 0.45 * s, depth * 0.5 + 0.12), rot, 0.02);
    // entablature, attic with an inscription panel, cornice
    let w = span + 2.0 * pier;
    m.bx(q + Y * (top + 0.25 * s), Vec3::new(w * 0.5 + 0.3, 0.25 * s, depth * 0.5 + 0.45), rot, 0.02);
    m.bx(q + Y * (top + 0.5 * s + attic * 0.5), Vec3::new(w * 0.5, attic * 0.5, depth * 0.5 + 0.2), rot, 0.02);
    for face in [-1.0f32, 1.0] {
        m.ao = 0.5;
        m.bx(q + fz * (face * (depth * 0.5 + 0.21)) + Y * (top + 0.5 * s + attic * 0.5), Vec3::new(w * 0.32, attic * 0.32, 0.006), rot, 0.0);
        for k in 0..3 {
            let len = w * (0.26 - 0.03 * k as f32);
            m.ao = 0.3;
            m.bx(q + fz * (face * (depth * 0.5 + 0.218)) + Y * (top + 0.5 * s + attic * (0.68 - 0.18 * k as f32)), Vec3::new(len, 0.05 * s, 0.004), rot, 0.0);
        }
        m.ao = 1.0;
    }
    m.bx(q + Y * (top + 0.5 * s + attic + 0.12 * s), Vec3::new(w * 0.5 + 0.35, 0.12 * s, depth * 0.5 + 0.5), rot, 0.02);
    // statues on the attic: a hooded figure over each pier, a knight in the middle
    let at_top = q + Y * (top + 0.5 * s + attic + 0.24 * s);
    for (k, x) in [-(r + pier * 0.5), 0.0, r + pier * 0.5].iter().enumerate() {
        let c = at_top + fx * *x;
        m.layer = p.layer();
        m.bx(c + Y * (0.3 * s), Vec3::new(0.5, 0.3, 0.5) * s, rot, 0.02);
        let mut st = sub(p, if k == 1 { "Knight Statue" } else { "Hooded Statue" }, vec![c + Y * (0.6 * s)], 1.3 * s, 70 + k as u32);
        st.yaw = p.yaw;
        st.mat = p.mat;
        if k == 1 {
            st.pts = vec![c + Y * (0.6 * s - 0.78 * 1.3 * s)];
            super::pieces11::knight_statue(&st, m);
        } else {
            super::pieces2::statue(&st, m);
        }
    }
}

/// Classical colonnade: a straight row of fluted columns on a stylobate carrying a plain
/// entablature with a cornice; drag along the ground.
pub fn colonnade(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let h = 4.6 * s;
    let r = 0.28 * s;
    let n = ((g.len / (2.4 * s)).round() as usize).max(1);
    let base = a.y.min(b.y);
    let rot = yaw_to(g.o);
    m.layer = p.layer();
    // stylobate: three steps
    for k in 0..3 {
        let y = base + 0.15 * s * k as f32;
        let wid = (1.6 - 0.3 * k as f32) * s;
        let ext = 0.6 * s - 0.15 * s * k as f32;
        m.beam(Vec3::new(a.x, y + 0.075 * s, a.z) - g.hd * ext, Vec3::new(b.x, y + 0.075 * s, b.z) + g.hd * ext, wid, 0.15 * s, 0.01);
    }
    let floor = base + 0.45 * s;
    for i in 0..=n {
        let c = Vec3::new(a.x, floor, a.z) + g.hd * (g.len * i as f32 / n as f32);
        if p.ruin > 0.3 && rnd(p.seed, i as u32) < p.ruin * 0.35 {
            // a broken stump and a fallen drum
            column(m, c, h * 0.35, r);
            m.lathe(c + g.o * (1.2 * s) + Y * r, Quat::from_rotation_arc(Y, g.hd), &[[r, 0.0], [r * 0.95, 1.1 * s]], 12);
            continue;
        }
        column(m, c, h, r);
    }
    // entablature: architrave, frieze with triglyph blocks, cornice
    let ey = floor + h;
    let (ea, eb) = (Vec3::new(a.x, ey, a.z) - g.hd * (0.4 * s), Vec3::new(b.x, ey, b.z) + g.hd * (0.4 * s));
    m.beam(ea + Y * (0.22 * s), eb + Y * (0.22 * s), 0.85 * s, 0.44 * s, 0.01);
    m.beam(ea + Y * (0.66 * s), eb + Y * (0.66 * s), 0.8 * s, 0.44 * s, 0.01);
    let nt = ((g.len / (0.8 * s)).round() as usize).max(2);
    m.ao = 0.6;
    for k in 0..=nt {
        let c = Vec3::new(a.x, ey + 0.66 * s, a.z) + g.hd * (g.len * k as f32 / nt as f32);
        for side in [-1.0f32, 1.0] {
            m.bx(c + g.o * (side * 0.41 * s), Vec3::new(0.12 * s, 0.19 * s, 0.015), rot, 0.0);
        }
    }
    m.ao = 1.0;
    m.beam(ea + Y * (0.98 * s), eb + Y * (0.98 * s), 1.1 * s, 0.2 * s, 0.015);
}

/// Stone lantern pillar: a tall square pillar on a moulded base with a caged iron lantern
/// on top and a carved band near the head; lights the street.
pub fn lantern_pillar(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let h = 3.2 * s;
    m.layer = p.layer();
    m.bx(q + Y * (0.2 * s), Vec3::new(0.42, 0.2, 0.42) * s, rot, 0.03);
    m.bx(q + Y * (0.47 * s), Vec3::new(0.34, 0.07, 0.34) * s, rot, 0.02);
    m.frustum(q + Y * (0.54 * s), rot, Vec2::splat(0.24 * s), Vec2::splat(0.19 * s), h - 0.9 * s);
    let band = q + Y * (h - 0.36 * s);
    m.bx(band, Vec3::new(0.24, 0.08, 0.24) * s, rot, 0.01);
    m.ao = 0.45;
    for k in 0..4 {
        let d = rot * Quat::from_rotation_y(k as f32 * TAU / 4.0) * Vec3::Z;
        m.bx(band + d * (0.242 * s), Vec3::new(0.12 * s, 0.04 * s, 0.003), yaw_to(d), 0.0);
    }
    m.ao = 1.0;
    m.bx(q + Y * (h - 0.22 * s), Vec3::new(0.3, 0.06, 0.3) * s, rot, 0.01);
    // the lantern
    let lc = q + Y * (h - 0.16 * s);
    m.layer = IRON;
    for k in 0..4 {
        let d = rot * Quat::from_rotation_y(k as f32 * TAU / 4.0 + TAU / 8.0) * Vec3::Z * (0.2 * s);
        m.tube(lc + d, lc + d + Y * (0.5 * s), 0.014 * s, 4);
    }
    m.frustum(lc + Y * (0.5 * s), rot, Vec2::splat(0.2 * s), Vec2::splat(0.03 * s), 0.25 * s);
    m.lathe(lc + Y * (0.75 * s), Quat::IDENTITY, &[[0.02 * s, 0.0], [0.04 * s, 0.05 * s], [0.0, 0.14 * s]], 6);
    m.layer = super::pieces6::GLASS;
    let lit = p.ruin < 0.6;
    if lit {
        m.glow = 2.5;
    }
    m.bx(lc + Y * (0.25 * s), Vec3::new(0.15, 0.2, 0.15) * s, rot, 0.0);
    m.glow = 0.0;
    if lit {
        m.lights.push(lc + Y * (0.3 * s));
    }
}
