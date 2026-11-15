//! Architecture piece generators, part 20: houses and halls. Crow-stepped gables, carved
//! bargeboards, dormers, window boxes, putlog holes, grand fireplaces, throne daises, weapon
//! trophies.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};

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

/// Crow-stepped gable: a stepped stone gable wall with coping on every step and a taller
/// apex block with a ball finial; drag across the gable's foot from eave to eave.
pub fn crow_gable(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let half = g.len * 0.5;
    let rise = half * s.clamp(0.5, 1.6);
    let ns = ((half / 0.75).round() as usize).clamp(2, 9);
    let sw = half / ns as f32;
    let t = 0.45;
    let rot = yaw_to(g.o);
    let base = a.y.min(b.y);
    m.layer = p.layer();
    for side in [-1.0f32, 1.0] {
        for k in 0..ns {
            let x = if side < 0.0 { (k as f32 + 0.5) * sw } else { g.len - (k as f32 + 0.5) * sw };
            let top = base + rise * (k + 1) as f32 / (ns + 1) as f32;
            let c = Vec3::new(a.x, 0.0, a.z) + g.hd * x;
            if p.ruin > 0.4 && k == ns - 1 && side > 0.0 {
                continue;
            }
            m.tone = 0.42 + 0.12 * rnd(p.seed, k as u32 + (side > 0.0) as u32 * 20);
            m.bx(c + Y * ((base + top) * 0.5), Vec3::new(t * 0.5, (top - base) * 0.5, sw * 0.5 + 0.005), rot, 0.01);
            m.bx(c + Y * (top + 0.05), Vec3::new(t * 0.5 + 0.06, 0.05, sw * 0.5 + 0.04), rot, 0.01);
        }
    }
    m.tone = 0.5;
    // the apex block, taller, with a ball finial
    let c = Vec3::new(a.x, 0.0, a.z) + g.hd * half;
    let top = base + rise;
    m.bx(c + Y * ((base + top) * 0.5), Vec3::new(t * 0.5, (top - base) * 0.5, sw * 0.5 + 0.1), rot, 0.01);
    m.bx(c + Y * (top + 0.06), Vec3::new(t * 0.5 + 0.08, 0.06, sw * 0.5 + 0.16), rot, 0.01);
    if p.ruin < 0.5 {
        m.lathe(c + Y * (top + 0.12), Quat::IDENTITY, &[[0.12, 0.0], [0.07, 0.06], [0.06, 0.1], [0.16, 0.2], [0.17, 0.3], [0.1, 0.42], [0.0, 0.45]], 12);
    }
}

/// Carved bargeboards on a gable: two sloped boards with a scalloped edge meeting at a turned
/// pendant and spike finial; drag across the gable's foot from eave to eave.
pub fn bargeboards(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let rise = g.len * 0.5 * 0.75 * s.clamp(0.5, 1.6);
    let apex = (a + b) * 0.5 + Y * rise + g.o * 0.15;
    m.layer = p.layer();
    for e in [a, b] {
        let e = e + g.o * 0.15 + Y * 0.1;
        m.beam(e, apex, 0.05, 0.28, 0.01);
        // scallops hanging under the board
        let len = e.distance(apex);
        let n = ((len / 0.22).floor() as usize).max(2);
        let dir = (apex - e) / len.max(1e-3);
        let down = (Y - dir * dir.dot(Y)).normalize_or(Y) * -1.0;
        for k in 0..n {
            let c = e + dir * ((k as f32 + 0.5) * len / n as f32) + down * 0.15;
            m.lathe(c, Quat::from_rotation_arc(Y, down), &[[0.06, 0.0], [0.05, 0.04], [0.0, 0.07]], 6);
        }
    }
    m.lathe(apex - Y * 0.55, Quat::IDENTITY, &[[0.0, 0.0], [0.05, 0.06], [0.08, 0.16], [0.05, 0.26], [0.08, 0.36], [0.07, 0.5], [0.0, 0.55]], 10);
    m.lathe(apex + Y * 0.08, Quat::IDENTITY, &[[0.05, 0.0], [0.04, 0.2], [0.07, 0.26], [0.02, 0.32], [0.0, 0.6]], 8);
}

/// Dormer: a little gabled window box standing out of a roof slope, leaded window and
/// mullions in front, a slate or tile roof and a ridge finial; turn it to face down the slope.
pub fn dormer(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, h, d) = (0.65 * s, 1.0 * s, 1.4 * s);
    let roof = p.layer();
    m.layer = PLASTER;
    m.tone = 0.6;
    // cheeks and front, sunk back into the roof
    m.bx(q + Y * (h * 0.5) - fz * (d * 0.3), Vec3::new(hw, h * 0.5 + 0.3, d * 0.5), rot, 0.01);
    m.tone = 0.5;
    m.layer = TIMBER;
    m.bx(q + fz * (d * 0.2 + 0.02) + Y * (h * 0.5), Vec3::new(hw + 0.04, h * 0.5 + 0.04, 0.04), rot, 0.01);
    // window: dark panes behind a mullion and transom
    m.layer = super::pieces6::GLASS;
    m.glow = 0.0;
    m.ao = 0.3;
    m.bx(q + fz * (d * 0.2 + 0.065) + Y * (h * 0.52), Vec3::new(hw - 0.12, h * 0.36, 0.008), rot, 0.0);
    m.ao = 1.0;
    m.layer = TIMBER;
    m.bx(q + fz * (d * 0.2 + 0.075) + Y * (h * 0.52), Vec3::new(0.025, h * 0.36, 0.02), rot, 0.002);
    m.bx(q + fz * (d * 0.2 + 0.075) + Y * (h * 0.66), Vec3::new(hw - 0.12, 0.02, 0.02), rot, 0.002);
    m.bx(q + fz * (d * 0.2 + 0.09) + Y * (h * 0.12), Vec3::new(hw - 0.06, 0.03, 0.06), rot, 0.004);
    // gable roof: two slabs and a front gable infill
    m.layer = roof;
    let ridge = h + hw * 0.8;
    for side in [-1.0f32, 1.0] {
        let lo = q + fx * (side * (hw + 0.12)) + Y * (h - 0.02);
        let hi = q + Y * ridge;
        let mid = (lo + hi) * 0.5 - fz * (d * 0.3) + fz * 0.08;
        let ang = (ridge - h + 0.02).atan2(hw + 0.12);
        let tilt = Quat::from_rotation_z(-side * ang);
        m.bx(mid, Vec3::new(lo.distance(hi) * 0.5 + 0.04, 0.035, d * 0.5 + 0.12), rot * tilt, 0.005);
    }
    m.layer = TIMBER;
    let gab = [Vec2::new(-hw - 0.04, 0.0), Vec2::new(hw + 0.04, 0.0), Vec2::new(0.0, ridge - h)];
    m.prism(&gab, q + Y * h + fz * (d * 0.2 - 0.02), fx, Y, fz, 0.0, 0.06);
    m.layer = IRON;
    m.lathe(q + Y * (ridge + 0.02) + fz * (d * 0.2 + 0.05), Quat::IDENTITY, &[[0.03, 0.0], [0.03, 0.15], [0.06, 0.2], [0.02, 0.26], [0.0, 0.45]], 6);
}

/// Window box: a planter on two iron brackets under a window, dark soil, dead stalks and a
/// spill of ivy over the front.
pub fn window_box(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let (hw, d, h) = (0.5 * s, 0.13, 0.2);
    m.layer = p.layer();
    m.bx(q + n * (d + 0.02) + Y * (h * 0.5), Vec3::new(hw, h * 0.5, d), rot, 0.01);
    m.layer = BASALT;
    m.ao = 0.4;
    m.bx(q + n * (d + 0.02) + Y * (h - 0.02), Vec3::new(hw - 0.03, 0.01, d - 0.03), rot, 0.0);
    m.ao = 1.0;
    m.layer = IRON;
    for side in [-1.0f32, 1.0] {
        let b = q + u * (side * (hw - 0.1));
        m.pipe(&[b - Y * 0.25, b + n * 0.12 - Y * 0.1, b + n * 0.26], 0.012, 4);
    }
    m.layer = TIMBER;
    for k in 0..9 {
        let x = srnd(p.seed, k) * (hw - 0.08);
        let base = q + n * (d + 0.02) + u * x + Y * h;
        let top = base + Y * (0.15 + 0.25 * rnd(p.seed, 20 + k)) + n * (srnd(p.seed, 30 + k) * 0.06) + u * (srnd(p.seed, 40 + k) * 0.06);
        m.tube(base, top, 0.006, 3);
    }
    m.layer = super::pieces12::IVY;
    for k in 0..4 {
        let x = srnd(p.seed, 60 + k) * (hw - 0.1);
        let c = q + n * (2.0 * d + 0.03) + u * x + Y * (h * 0.5 - 0.05 * rnd(p.seed, 70 + k));
        m.lathe(c - Y * 0.2, Quat::IDENTITY, &[[0.0, 0.0], [0.05, 0.05], [0.07, 0.15], [0.05, 0.3], [0.0, 0.32]], 6);
    }
}

/// Putlog holes: the square sockets left by medieval scaffolding, in a row along a wall at
/// the aimed height, a few with old timber stubs still in them.
pub fn putlog_holes(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let mut id = 0u32;
    for sg in segs(&p.pts, p.closed) {
        let n = ((sg.len / 1.3).floor() as usize).max(1);
        let rot = yaw_to(sg.o);
        for i in 0..n {
            id += 1;
            let c = sg.a + sg.d * ((i as f32 + 0.5) * sg.len / n as f32) + sg.o * 0.004;
            m.layer = BASALT;
            m.ao = 0.08;
            m.bx(c, Vec3::new(0.07, 0.07, 0.004), rot, 0.0);
            m.ao = 1.0;
            if rnd(p.seed, id) < 0.3 {
                m.layer = TIMBER;
                m.tone = 0.3;
                m.bx(c + sg.o * (0.06 + 0.05 * rnd(p.seed, 100 + id)), Vec3::new(0.045, 0.045, 0.07 + 0.05 * rnd(p.seed, 100 + id)), rot, 0.005);
                m.tone = 0.5;
            }
        }
    }
}

/// Grand fireplace: a great hooded fireplace for a hall: clustered-column jambs, a carved
/// mantel, a sloping hood carrying a coat of arms, firedogs and a log fire on a raised
/// hearth; click a wall.
pub fn grand_fireplace(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let top = p.pts.get(1).map(|t| t.y).unwrap_or(q.y + 5.0);
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let rot = yaw_to(n);
    let (hw, open_h) = (1.5 * s, 1.9 * s);
    let hood_top = (top - q.y).clamp(3.2, 6.5) - 0.05;
    let stone = p.layer();
    m.layer = stone;
    // hearth slab and the dark firebox
    m.bx(q + n * 0.55 + Y * 0.06, Vec3::new(hw + 0.5, 0.06, 0.55), rot, 0.01);
    m.layer = BASALT;
    m.ao = 0.12;
    m.bx(q + n * 0.02 + Y * (open_h * 0.5 + 0.12), Vec3::new(hw - 0.05, open_h * 0.5, 0.02), rot, 0.0);
    m.ao = 1.0;
    m.layer = stone;
    // jambs: a pier with three shafts each side
    for side in [-1.0f32, 1.0] {
        let jc = q + u * (side * (hw + 0.25)) + n * 0.42;
        m.bx(jc + Y * (open_h * 0.5 + 0.12), Vec3::new(0.25, open_h * 0.5, 0.42), rot, 0.02);
        for k in 0..3 {
            let sc = jc + n * 0.43 + u * (side * (-0.12 + 0.12 * k as f32) * 0.8);
            m.lathe(sc + Y * 0.12, Quat::IDENTITY, &[[0.07, 0.0], [0.05, 0.06], [0.045, open_h - 0.12], [0.08, open_h - 0.04], [0.0, open_h]], 8);
        }
    }
    // mantel: a carved lintel and a shelf
    let my = 0.12 + open_h;
    m.bx(q + n * 0.5 + Y * (my + 0.18), Vec3::new(hw + 0.55, 0.18, 0.5), rot, 0.015);
    m.ao = 0.5;
    for k in 0..9 {
        let x = (k as f32 / 8.0 - 0.5) * 2.0 * (hw + 0.3);
        m.bx(q + n * 1.005 + u * x + Y * (my + 0.18), Vec3::new(0.06, 0.1, 0.004), rot, 0.0);
    }
    m.ao = 1.0;
    m.bx(q + n * 0.56 + Y * (my + 0.42), Vec3::new(hw + 0.68, 0.06, 0.58), rot, 0.01);
    // the hood: a frustum sloping back to the wall, a moulded band at its top
    let hb = my + 0.48;
    let hh = (hood_top - hb).max(0.8);
    let hood_c = q + n * 0.25 + Y * hb;
    m.frustum(hood_c, rot, Vec2::new(hw + 0.55, 0.28), Vec2::new(hw * 0.7, 0.12), hh);
    m.bx(q + n * 0.16 + Y * (hb + hh - 0.06), Vec3::new(hw * 0.7 + 0.08, 0.08, 0.16), rot, 0.01);
    let mut arms = sub(p, "Armorial Panel", vec![q + n * 0.42 + Y * (hb + hh * 0.48)], (hh / 3.4).clamp(0.35, 0.8), 5);
    arms.nrm = (n + Y * 0.0).normalize();
    super::pieces19::armorial_panel(&arms, m);
    // firedogs and logs, the fire
    m.layer = IRON;
    for side in [-1.0f32, 1.0] {
        let fd = q + n * 0.5 + u * (side * 0.55 * s);
        m.beam(fd + Y * 0.12, fd - n * 0.4 + Y * 0.12, 0.04, 0.04, 0.003);
        m.lathe(fd + Y * 0.12, Quat::IDENTITY, &[[0.04, 0.0], [0.03, 0.3], [0.06, 0.36], [0.0, 0.44]], 8);
    }
    m.layer = TIMBER;
    for k in 0..3 {
        let y = 0.24 + 0.1 * k as f32;
        let tw = Quat::from_rotation_y(srnd(p.seed, k) * 0.25);
        let c = q + n * (0.32 + 0.05 * k as f32) + Y * y;
        m.tube(c - tw * u * (0.6 * s), c + tw * u * (0.6 * s), 0.07, 7);
    }
    if p.ruin < 0.6 {
        super::pieces2::fire_tongues(m, p.seed, q + n * 0.35 + Y * 0.3, 0.45 * s, 0.75 * s);
        m.tinted.push((q + n * 0.9 + Y * 0.8, [1.0, 0.5, 0.2], 9000.0));
        m.lights.push(q + n * 1.2 + Y * 1.2);
    }
}

/// Throne dais: a broad stepped platform with a carpet down the steps, a throne at the back
/// under a cloth canopy, standards either side; the dais and steps can be walked on.
pub fn throne_dais(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hw, hd) = (2.4 * s, 1.8 * s);
    let steps = 3;
    let rise = 0.18;
    m.layer = p.layer();
    for k in 0..steps {
        let y = rise * (k + 1) as f32;
        let inset = 0.4 * k as f32;
        m.tone = 0.44 + 0.06 * k as f32;
        m.bx(q + Y * (y * 0.5) - fz * (inset * 0.5), Vec3::new(hw - inset * 0.5, y * 0.5, hd - inset * 0.5), rot, 0.015);
    }
    m.tone = 0.5;
    let top = rise * steps as f32;
    // carpet from the throne down the front steps
    m.layer = super::pieces4::CLOTH_RED;
    for k in 0..=steps {
        let y = rise * k as f32;
        let z = hd - 0.4 * k as f32;
        let zc = if k == steps { (z + -hd + 0.4) * 0.5 } else { z - 0.2 };
        let len = if k == steps { (z - (-hd + 0.6)) * 0.5 } else { 0.2 };
        m.bx(q + fz * zc + Y * (y + 0.008), Vec3::new(0.6 * s, 0.008, len.max(0.05)), rot, 0.0);
    }
    // the throne at the back
    let mut th = sub(p, "Throne", vec![q + Y * top - fz * (hd - 1.3 * s)], 0.85 * s, 3);
    th.yaw = p.yaw;
    super::pieces3::throne(&th, m);
    // the canopy: two posts, a tester and a cloth back
    let back = q - fz * (hd - 0.25) + Y * top;
    m.layer = OAK;
    for side in [-1.0f32, 1.0] {
        m.lathe(back + fx * (side * 1.2 * s), Quat::IDENTITY, &[[0.09, 0.0], [0.06, 0.1], [0.05, 3.4 * s], [0.08, 3.5 * s], [0.0, 3.55 * s]], 8);
    }
    m.bx(back + Y * (3.5 * s) + fz * 0.4, Vec3::new(1.35 * s, 0.1, 0.55), rot, 0.01);
    m.layer = super::pieces4::CLOTH_RED;
    let cloth_seg = 12;
    for k in 0..cloth_seg {
        let x0 = (k as f32 / cloth_seg as f32 - 0.5) * 2.4 * s;
        let x1 = ((k + 1) as f32 / cloth_seg as f32 - 0.5) * 2.4 * s;
        let fold = |x: f32| (x * 7.0).sin() * 0.04;
        let p0 = back + fx * x0 + fz * fold(x0);
        let p1 = back + fx * x1 + fz * fold(x1);
        m.poly(&[p0 + Y * 0.05, p1 + Y * 0.05, p1 + Y * (3.45 * s), p0 + Y * (3.45 * s)], fz);
        m.poly(&[p0 + Y * 0.05 - fz * 0.01, p0 + Y * (3.45 * s) - fz * 0.01, p1 + Y * (3.45 * s) - fz * 0.01, p1 + Y * 0.05 - fz * 0.01], -fz);
    }
    // valance along the tester's front edge
    for k in 0..10 {
        let x = (k as f32 / 9.0 - 0.5) * 2.5 * s;
        m.bx(back + fx * x + Y * (3.32 * s) + fz * 0.95, Vec3::new(0.12 * s, 0.12, 0.01), rot, 0.0);
    }
    // standards flanking the canopy at the back corners, the front left open
    for side in [-1.0f32, 1.0] {
        let mut st = sub(p, "Standard", vec![q + fx * (side * (hw - 0.45)) - fz * (hd - 0.45) + Y * top], 0.9 * s, 10 + (side > 0.0) as u32);
        st.yaw = p.yaw;
        super::pieces4::pole_banner(&st, m);
    }
}

/// Weapon trophy for a hall wall: two crossed swords and two crossed spears behind a shield,
/// a helm above.
pub fn weapon_trophy(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    // an oak plaque on the wall that the arms are pegged to
    m.layer = OAK;
    m.bx(q + n * 0.015 + Y * (0.1 * s), Vec3::new(0.7 * s, 0.85 * s, 0.015), yaw_to(n), 0.01);
    m.layer = IRON;
    for side in [-1.0f32, 1.0] {
        // spear: shaft and leaf head
        let d = (u * (side * 0.7) + Y).normalize();
        let a = q + n * 0.04 - d * (1.1 * s);
        let b = q + n * 0.04 + d * (1.1 * s);
        m.layer = OAK;
        m.tube(a, b, 0.018 * s, 6);
        m.layer = IRON;
        m.lathe(b, Quat::from_rotation_arc(Y, d), &[[0.02 * s, 0.0], [0.045 * s, 0.08 * s], [0.03 * s, 0.2 * s], [0.0, 0.28 * s]], 6);
        // sword: blade, crossguard, grip and pommel
        let d2 = (u * (side * 1.2) + Y).normalize();
        let tip = q + n * 0.05 + d2 * (0.75 * s);
        let hilt = q + n * 0.05 - d2 * (0.55 * s);
        let flat = d2.cross(n).normalize_or(u);
        let r = Quat::from_mat3(&bevy::math::Mat3::from_cols(flat, d2, n));
        m.bx((tip + hilt) * 0.5, Vec3::new(0.03 * s, tip.distance(hilt) * 0.5, 0.006 * s), r, 0.002);
        m.bx(hilt, Vec3::new(0.14 * s, 0.018 * s, 0.018 * s), r, 0.003);
        m.layer = OAK;
        m.tube(hilt, hilt - d2 * (0.16 * s), 0.016 * s, 6);
        m.layer = BRONZE;
        m.lathe(hilt - d2 * (0.2 * s), Quat::IDENTITY, &[[0.0, 0.0], [0.03 * s, 0.01 * s], [0.035 * s, 0.035 * s], [0.0, 0.06 * s]], 8);
        m.layer = IRON;
    }
    let mut sh = sub(p, "Heraldic Shield", vec![q + n * 0.07], 0.55 * s, 3);
    sh.nrm = n;
    super::pieces3::shield(&sh, m);
    m.layer = IRON;
    let helm = q + n * 0.16 + Y * (0.62 * s);
    m.lathe(helm, Quat::IDENTITY, &[[0.0, 0.0], [0.13 * s, 0.0], [0.14 * s, 0.08 * s], [0.14 * s, 0.24 * s], [0.11 * s, 0.3 * s], [0.0, 0.32 * s]], 14);
    m.ao = 0.15;
    let face = yaw_to(n);
    m.bx(helm + n * (0.138 * s) + Y * (0.17 * s), Vec3::new(0.09 * s, 0.01 * s, 0.006), face, 0.0);
    m.ao = 1.0;
}
