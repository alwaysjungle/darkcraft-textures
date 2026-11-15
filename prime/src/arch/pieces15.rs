//! Architecture piece generators, part 15: grandeur. Colossal statues, belfries, carved
//! quatrefoil friezes, rosette medallions.

use super::mesh::*;
use super::pieces::*;
use super::pieces3::SLATE;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Colossal statue: a hooded figure (or a knight, by seed) three and a half times life size on
/// a stepped plinth, with a dedication panel: the kind of thing a city was built around.
pub fn colossal_statue(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    for (k, (w, h)) in [(3.2f32, 0.35f32), (2.7, 0.35), (2.2, 1.6)].iter().enumerate() {
        let y0: f32 = [0.0f32, 0.35, 0.7][k];
        m.bx(q + Y * ((y0 + h * 0.5) * s), Vec3::new(*w, *h * 0.5, *w) * s, rot, 0.04);
    }
    m.bx(q + Y * (2.38 * s), Vec3::new(2.35, 0.08, 2.35) * s, rot, 0.03);
    // dedication panel and carved border on the front of the plinth
    m.ao = 0.55;
    m.bx(q + fz * (2.21 * s) + Y * (1.5 * s), Vec3::new(1.3, 0.45, 0.012) * s, rot, 0.0);
    m.ao = 1.0;
    for k in 0..4 {
        let y = (1.3 + 0.13 * k as f32) * s;
        let w = 1.05 - 0.08 * rnd(p.seed, k);
        m.ao = 0.4;
        m.bx(q + fz * (2.225 * s) + Y * y, Vec3::new(w, 0.015, 0.006) * s, rot, 0.0);
        m.ao = 1.0;
    }
    let mut st = p.clone();
    st.pts = vec![q + Y * (2.46 * s - 0.91 * 3.5 * s)];
    st.scale = 3.5 * s;
    if p.seed % 2 == 0 {
        super::pieces2::statue(&st, m);
    } else {
        st.pts = vec![q + Y * (2.46 * s - 0.78 * 3.5 * s)];
        super::pieces11::knight_statue(&st, m);
    }
    let _ = fx;
}

/// Belfry: four stone piers carrying round arches under a pyramid slate roof, a bronze bell
/// hung in the middle; set on a tower top.
pub fn belfry(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let (hw, ph) = (1.5 * s, 2.8 * s);
    m.layer = p.layer();
    m.bx(q + Y * (0.12 * s), Vec3::new(hw + 0.25, 0.12, hw + 0.25), rot, 0.02);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = q + fx * (sx * hw) + fz * (sz * hw);
            m.bx(c + Y * (ph * 0.5 + 0.24), Vec3::new(0.28, ph * 0.5, 0.28) * s, rot, 0.03);
        }
    }
    // an arch on each face: voussoir rings between the piers
    let top = q.y + 0.24 + ph;
    for k in 0..4 {
        let r = rot * Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        let (ax, az) = (r * Vec3::X, r * Vec3::Z);
        let mid = Vec3::new(q.x, top, q.z) + az * hw;
        let span = hw - 0.3 * s;
        for j in 0..9 {
            let (a0, a1) = (PI * j as f32 / 9.0, PI * (j + 1) as f32 / 9.0);
            let pt = |a: f32, rr: f32| Vec2::new(-a.cos() * rr, a.sin() * rr * 0.8);
            let poly = [pt(a0, span), pt(a1, span), pt(a1, span + 0.3 * s), pt(a0, span + 0.3 * s)];
            m.tone = 0.42 + 0.12 * rnd(p.seed, (k * 20 + j) as u32);
            m.prism(&poly, mid, ax, Y, az, -0.25 * s, 0.25 * s);
        }
        m.tone = 0.48;
        // spandrel infill over the arch up to the cornice
        m.bx(mid + Y * (span * 0.8 * 0.5 + 0.35 * s), Vec3::new(hw, span * 0.4 * 0.5 + 0.1, 0.25 * s), r, 0.0);
    }
    m.tone = 0.5;
    let cornice = top + 1.1 * s;
    m.bx(Vec3::new(q.x, cornice, q.z), Vec3::new(hw + 0.4, 0.12, hw + 0.4), rot, 0.02);
    m.layer = SLATE;
    m.frustum(Vec3::new(q.x, cornice + 0.12, q.z), rot, Vec2::splat(hw + 0.45), Vec2::splat(0.03), 3.0 * s);
    m.layer = IRON;
    m.lathe(Vec3::new(q.x, cornice + 3.05 * s, q.z), Quat::IDENTITY, &[[0.03, 0.0], [0.05, 0.08], [0.015, 0.18], [0.015, 0.7], [0.0, 0.8]], 6);
    // the bell
    let mut b = p.clone();
    b.pts = vec![Vec3::new(q.x, cornice - 0.12, q.z)];
    b.h = cornice - q.y;
    b.scale = 1.6 * s;
    b.def = "Bell";
    b.mat = 0;
    super::pieces3::bell(&b, m);
}

/// Carved quatrefoil frieze: a moulded band along a wall with a quatrefoil in every panel,
/// set at the aimed height (Trim mode).
pub fn quatrefoil_frieze(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    m.layer = p.layer();
    let o = outs(&p.pts, p.closed);
    // band with top and bottom mouldings
    m.sweep(&p.pts, &o, &[[0.0, -0.28], [0.05, -0.28], [0.06, -0.26], [0.06, 0.26], [0.05, 0.28], [0.0, 0.28]], p.closed, false, true);
    m.sweep(&p.pts, &o, &[[0.0, 0.28], [0.1, 0.28], [0.12, 0.31], [0.12, 0.34], [0.0, 0.36]], p.closed, false, true);
    m.sweep(&p.pts, &o, &[[0.0, -0.36], [0.12, -0.34], [0.12, -0.31], [0.1, -0.28], [0.0, -0.28]], p.closed, false, true);
    for sg in segs(&p.pts, p.closed) {
        let n = ((sg.len / 0.6).floor() as usize).max(1);
        let l = sg.len / n as f32;
        let ring = Quat::from_rotation_arc(Y, sg.o);
        for i in 0..n {
            let c = sg.a + sg.d * (l * (i as f32 + 0.5)) + sg.o * 0.075;
            // four lobes and a centre boss
            for k in 0..4 {
                let a = k as f32 * FRAC_PI_2 + PI * 0.25;
                let off = sg.hd * (a.cos() * 0.08) + Y * (a.sin() * 0.08);
                m.torus(c + off, ring, 0.075, 0.018, 0.0, TAU, 12, 4);
            }
            m.lathe(c - sg.o * 0.01, ring, &[[0.04, 0.0], [0.03, 0.02], [0.0, 0.035]], 8);
            // panel dividers
            m.bx(sg.a + sg.d * (l * i as f32) + sg.o * 0.07, Vec3::new(0.025, 0.26, 0.02), yaw_to(sg.o), 0.004);
        }
    }
}

/// Rosette medallion on a wall: a ringed stone boss of petals.
pub fn rosette(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let s = p.scale;
    let r = Quat::from_rotation_arc(Y, n);
    m.layer = p.layer();
    m.torus(q + n * 0.04, r, 0.42 * s, 0.05 * s, 0.0, TAU, 32, 6);
    m.lathe(q, r, &[[0.38 * s, 0.0], [0.38 * s, 0.02], [0.0, 0.03]], 24);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let u = Vec3::new(-n.z, 0.0, n.x);
        let dir = u * a.cos() + Y * a.sin();
        let side = n.cross(dir).normalize_or(Y);
        let petal = [Vec2::new(0.0, 0.06), Vec2::new(0.06, 0.18), Vec2::new(0.0, 0.32), Vec2::new(-0.06, 0.18)].map(|v| v * s);
        m.prism(&petal, q + n * 0.03, side, dir, n, 0.0, 0.05 * s);
    }
    m.lathe(q + n * 0.03, r, &[[0.09 * s, 0.0], [0.07 * s, 0.05 * s], [0.0, 0.09 * s]], 12);
}
