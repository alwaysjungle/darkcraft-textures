//! Architecture piece generators, part 13: cloister arcades, oriel windows, statue columns,
//! dungeon furniture (gallows, iron maiden, torture rack), signal beacons, and woodland
//! dressing (fallen logs, stumps, grave mounds).

use super::mesh::*;
use super::pieces::*;
use super::pieces3::SLATE;
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Cloister arcade along a line: columns every ~2.4 m carrying round arches, a moulded string
/// over them and a lean-to slate roof sloping back (dragged along the outside of a walk).
pub fn cloister(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(sg) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let ch = 2.6 * s;
    let n = ((sg.len / (2.4 * s)).round() as usize).max(1);
    let bay = sg.len / n as f32;
    let rot = yaw_to(sg.hd);
    m.layer = p.layer();
    for i in 0..=n {
        let q = a.lerp(b, i as f32 / n as f32);
        if rnd(p.seed, i as u32) < p.ruin * 0.25 && i > 0 && i < n {
            // a fallen column: just its base
            m.bx(q + Y * 0.12, Vec3::new(0.3, 0.12, 0.3) * s, rot, 0.02);
            continue;
        }
        let mut c = p.clone();
        c.pts = vec![q];
        c.h = ch;
        c.scale = 0.6 * s;
        c.yaw = sg.hd.x.atan2(sg.hd.z);
        super::pieces2::column(&c, m);
    }
    // arches between the columns (voussoir rings in the arcade plane)
    let top = ch;
    let k = 10;
    for i in 0..n {
        let c0 = a.lerp(b, i as f32 / n as f32);
        let c1 = a.lerp(b, (i + 1) as f32 / n as f32);
        let mid = (c0 + c1) * 0.5 + Y * top;
        let r = bay * 0.5 - 0.2 * s;
        for j in 0..k {
            let (a0, a1) = (PI * j as f32 / k as f32, PI * (j + 1) as f32 / k as f32);
            let pt = |ang: f32, rr: f32| Vec2::new(-ang.cos() * rr, ang.sin() * rr);
            let poly = [pt(a0, r), pt(a1, r), pt(a1, r + 0.28 * s), pt(a0, r + 0.28 * s)];
            m.tone = 0.42 + 0.12 * rnd(p.seed, (i * 20 + j) as u32);
            m.prism(&poly, mid, sg.hd, Y, sg.o, -0.22 * s, 0.22 * s);
        }
        // spandrel wall over the arch
        m.tone = 0.48;
        m.bx(mid + Y * (r * 0.5 + 0.35 * s), Vec3::new(0.2 * s, r * 0.5 + 0.07, bay * 0.5), rot, 0.0);
    }
    m.tone = 0.5;
    let string_y = top + bay * 0.5 + 0.12 * s;
    m.sweep(&[a + Y * string_y, b + Y * string_y], &[sg.o], &[[-0.24, 0.0], [0.24, 0.0], [0.28, 0.06], [0.28, 0.12], [-0.24, 0.14]], false, true, true);
    // lean-to roof sloping down towards the outside (+o side)
    m.layer = SLATE;
    let eave = string_y + 0.14;
    let r0 = a - sg.o * (2.6 * s) + Y * (eave + 1.1 * s);
    let r1 = b - sg.o * (2.6 * s) + Y * (eave + 1.1 * s);
    let e0 = a + sg.o * (0.55 * s) + Y * eave;
    let e1 = b + sg.o * (0.55 * s) + Y * eave;
    let nrm = (e0 - r0).cross(r1 - r0).normalize_or(Y);
    let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
    m.poly(&[r0, r1, e1, e0], nrm);
    m.poly(&[r0 - nrm * 0.05, e0 - nrm * 0.05, e1 - nrm * 0.05, r1 - nrm * 0.05], -nrm);
}

/// Oriel window: a bay window projecting from an upper wall on a corbelled base, three glazed
/// faces between stone mullions, a little lead-slate roof.
pub fn oriel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let (hw, d, h) = (0.9 * s, 0.75 * s, 1.9 * s);
    let rot = yaw_to(n);
    let base = q - Y * (h * 0.5);
    m.layer = p.layer();
    // corbelled base: stepped courses narrowing down
    for k in 0..4 {
        let f = 1.0 - k as f32 * 0.22;
        let y = base.y - 0.16 * (k as f32 + 1.0) * s;
        let c = Vec3::new(q.x, y + 0.08 * s, q.z) + n * (d * f * 0.5);
        m.bx(c, Vec3::new(hw * f, 0.08 * s, d * f * 0.5), rot, 0.015);
    }
    let finial = Vec3::new(q.x, base.y - 0.64 * s, q.z) + n * (d * 0.12);
    m.frustum(finial, Quat::from_rotation_x(PI) * rot, Vec2::new(hw * 0.3, d * 0.1), Vec2::splat(0.01), 0.35 * s);
    m.bx(base + n * (d * 0.5) - Y * 0.04, Vec3::new(hw + 0.06, 0.06, d * 0.5 + 0.04), rot, 0.015);
    // the bay: front and two canted sides, each a sill, glass and a head
    let corners = [base - u * hw, base - u * (hw * 0.6) + n * d, base + u * (hw * 0.6) + n * d, base + u * hw];
    for f in 0..3 {
        let (c0, c1) = (corners[f], corners[f + 1]);
        let along = (c1 - c0).normalize_or(u);
        let out = Vec3::new(along.z, 0.0, -along.x).normalize_or(n);
        let out = if out.dot(n) < 0.0 { -out } else { out };
        let mut gl = p.clone();
        gl.def = "Stained Glass";
        gl.pts = vec![c0 + along * 0.08 + Y * 0.35, c1 - along * 0.08 + Y * (h - 0.3)];
        gl.dir = along;
        gl.nrm = out;
        gl.w = 0.12;
        super::pieces6::stained_glass(&gl, m);
        m.layer = p.layer();
        m.beam(c0 + Y * 0.0, c1 + Y * 0.0, 0.16, 0.35 * 2.0, 0.01);
        m.beam(c0 + Y * (h - 0.15), c1 + Y * (h - 0.15), 0.16, 0.3, 0.01);
    }
    for c in corners {
        m.beam(c, c + Y * h, 0.14, 0.14, 0.015);
    }
    // roof: a sloped slate cap back to the wall
    m.layer = SLATE;
    let rt = base + Y * h;
    let back_l = rt - u * (hw + 0.1) + Y * 0.55;
    let back_r = rt + u * (hw + 0.1) + Y * 0.55;
    let fl = corners[1] + Y * h + n * 0.12;
    let fr = corners[2] + Y * h + n * 0.12;
    let sl = corners[0] + Y * h - u * 0.06;
    let sr = corners[3] + Y * h + u * 0.06;
    for tri in [[back_l, sl, fl], [back_l, fl, fr], [back_l, fr, back_r], [back_r, fr, sr]] {
        let nrm = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or(Y);
        let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
        m.poly(&tri, nrm);
    }
}

/// A statue raised on a tall column: a commemorative figure over a square, a plaza or a bridge
/// head.
pub fn statue_column(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let mut c = p.clone();
    c.h = 5.5 * s;
    c.scale = 0.75 * s;
    super::pieces2::column(&c, m);
    let mut st = p.clone();
    st.pts = vec![q + Y * (5.5 * s)];
    st.scale = 0.7 * s;
    if p.seed % 2 == 0 {
        super::pieces2::statue(&st, m);
    } else {
        super::pieces11::knight_statue(&st, m);
    }
}

/// Gallows: a raised timber platform with steps, an upright and beam, two nooses hanging.
pub fn gallows(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    let ph = 1.4 * s;
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = q + fx * (sx * 1.4 * s) + fz * (sz * 1.1 * s);
            m.beam(c - Y * 0.2, c + Y * ph, 0.16, 0.16, 0.02);
        }
    }
    for k in 0..12 {
        let z = (k as f32 / 11.0 - 0.5) * 2.2 * s;
        m.tone = 0.32 + 0.22 * rnd(p.seed, k);
        m.bx(q + Y * (ph + 0.03) + fz * z, Vec3::new(1.55 * s, 0.03, 0.09 * s), rot, 0.006);
    }
    // trapdoor outline
    m.tone = 0.22;
    m.bx(q + Y * (ph + 0.065) + fx * (0.5 * s), Vec3::new(0.45, 0.006, 0.45) * s, rot, 0.0);
    m.tone = 0.5;
    // steps down one end
    for k in 0..5 {
        let f = k as f32 / 5.0;
        let c = q - fz * (1.25 * s + f * 1.3 * s) + Y * (ph * (1.0 - f) - 0.12);
        m.bx(c, Vec3::new(0.5 * s, 0.04, 0.14 * s), rot, 0.006);
    }
    // the treads are housed in two stringers from the deck edge down into the ground (alone
    // they floated 20 cm apart, the lowest 12 cm off the ground)
    for sx in [-1.0f32, 1.0] {
        let at = |f: f32| q - fz * (1.25 * s + f * 1.3 * s) + Y * (ph * (1.0 - f) - 0.12) + fx * (sx * 0.5 * s);
        m.beam(at(-0.12), at(1.05), 0.05, 0.18, 0.008);
    }
    // upright and beam with a brace
    let up_base = q + fx * (-0.9 * s) + Y * ph;
    let top = up_base + Y * (2.6 * s);
    m.beam(up_base, top, 0.2, 0.2, 0.02);
    m.beam(top - fx * 0.1, top + fx * (2.0 * s), 0.18, 0.2, 0.02);
    m.beam(up_base + Y * (1.8 * s), top + fx * (0.7 * s) - Y * 0.1, 0.12, 0.12, 0.012);
    // nooses
    m.layer = BURLAP;
    m.tone = 0.4;
    for (k, x) in [0.8f32, 1.6].iter().enumerate() {
        let hang = top + fx * (x * s) - Y * 0.1;
        let len = (1.0 + 0.2 * k as f32) * s;
        m.tube(hang, hang - Y * len, 0.015, 5);
        m.torus(hang - Y * (len + 0.13), Quat::from_rotation_z(FRAC_PI_2) * rot, 0.13, 0.018, 0.0, TAU, 12, 4);
    }
    m.tone = 0.5;
}

/// Iron maiden: an upright coffin-shaped iron case with a stylised face, its door hanging
/// open to show the spikes.
pub fn iron_maiden(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    let outline: Vec<Vec2> = [(-0.28, 0.0), (0.28, 0.0), (0.34, 1.2), (0.3, 1.65), (0.16, 1.9), (0.0, 1.95), (-0.16, 1.9), (-0.3, 1.65), (-0.34, 1.2)].iter().map(|(x, y)| Vec2::new(*x * s, *y * s)).collect();
    // back shell
    m.prism(&outline, q - fz * (0.18 * s), fx, Y, fz, -0.05 * s, 0.0);
    // sides as a thin ring
    let ring: Vec<Vec3> = outline.iter().map(|v| q - fz * (0.1 * s) + fx * v.x + Y * v.y).collect();
    for i in 0..ring.len() {
        let (p0, p1) = (ring[i], ring[(i + 1) % ring.len()]);
        if i == 0 {
            continue;
        }
        m.beam(p0, p1, 0.16 * s, 0.03, 0.002);
    }
    // spikes inside
    for k in 0..14 {
        let x = srnd(p.seed, k) * 0.2 * s;
        let y = (0.2 + 1.5 * rnd(p.seed, 50 + k)) * s;
        let base = q - fz * (0.18 * s) + fx * x + Y * y;
        m.frustum(base, Quat::from_rotation_arc(Y, fz), Vec2::splat(0.012 * s), Vec2::splat(0.001), 0.12 * s);
    }
    // the open door with its face
    let hinge = q - fz * (0.02 * s) + fx * (0.3 * s);
    let sw = Quat::from_rotation_y(-1.9);
    let dr = rot * sw;
    let (dx, dz) = (dr * Vec3::X, dr * Vec3::Z);
    let door_outline: Vec<Vec2> = outline.iter().map(|v| Vec2::new(v.x - 0.3 * s, v.y)).collect();
    m.prism(&door_outline, hinge, dx, Y, dz, 0.0, 0.05 * s);
    let face = hinge + dx * (-0.3 * s) + Y * (1.6 * s) + dz * (0.05 * s);
    m.lathe_s(face, dr * Quat::from_rotation_x(FRAC_PI_2), Vec3::new(1.0, 1.0, 1.15) * s, &[[0.0, 0.0], [0.11, 0.0], [0.1, 0.05], [0.06, 0.09], [0.0, 0.1]], 12, (0, 0.0));
    for k in 0..10 {
        let x = srnd(p.seed, 200 + k) * 0.18 * s - 0.3 * s;
        let y = (0.2 + 1.3 * rnd(p.seed, 250 + k)) * s;
        m.frustum(hinge + dx * x + Y * y, Quat::from_rotation_arc(Y, -dz), Vec2::splat(0.012 * s), Vec2::splat(0.001), 0.12 * s);
    }
}

/// Torture rack: a heavy timber frame with rollers and windlass handles at each end.
pub fn torture_rack(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    let (hl, hw, h) = (1.1 * s, 0.4 * s, 0.75 * s);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = q + fz * (sz * hl) + fx * (sx * hw);
            m.beam(c, c + Y * h, 0.12, 0.12, 0.015);
        }
        m.beam(q + fx * (sx * hw) + Y * h - fz * (hl + 0.1), q + fx * (sx * hw) + Y * h + fz * (hl + 0.1), 0.12, 0.16, 0.015);
    }
    // slats
    for k in 0..7 {
        let z = (k as f32 / 6.0 - 0.5) * 1.5 * s;
        m.bx(q + Y * (h - 0.05) + fz * z, Vec3::new(hw, 0.02, 0.07 * s), rot, 0.004);
    }
    // rollers with windlass spokes
    for sz in [-1.0f32, 1.0] {
        let c = q + fz * (sz * (hl - 0.1)) + Y * (h + 0.05);
        m.tube(c - fx * (hw + 0.15), c + fx * (hw + 0.15), 0.07 * s, 8);
        for k in 0..4 {
            let a = k as f32 * FRAC_PI_2 + 0.4;
            let d = Y * a.cos() + fz * a.sin();
            m.tube(c + fx * (hw + 0.15), c + fx * (hw + 0.15) + d * (0.35 * s), 0.02 * s, 5);
        }
        m.layer = BURLAP;
        m.tone = 0.4;
        for sx in [-0.15f32, 0.15] {
            m.tube(c + fx * (sx * s) + Y * 0.07, c + fx * (sx * s) - fz * (sz * 0.5 * s) + Y * 0.02, 0.012, 4);
        }
        m.tone = 0.5;
        m.layer = p.layer();
    }
}

/// Signal beacon: a tall stone pillar carrying a great iron fire basket.
pub fn beacon(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let rot = Quat::from_rotation_y(p.yaw);
    m.layer = p.layer();
    m.bx(q + Y * (0.15 * s), Vec3::new(0.7, 0.15, 0.7) * s, rot, 0.02);
    m.frustum(q + Y * (0.3 * s), rot, Vec2::splat(0.5 * s), Vec2::splat(0.38 * s), 2.6 * s);
    m.bx(q + Y * (2.95 * s), Vec3::new(0.5, 0.06, 0.5) * s, rot, 0.015);
    let mut b = p.clone();
    b.pts = vec![q + Y * (3.0 * s) - Y * (0.52 * 1.4 * s)];
    b.scale = 1.4 * s;
    b.mat = 0;
    let l = m.layer;
    m.layer = IRON;
    super::pieces2::brazier(&b, m);
    m.layer = l;
}

/// Fallen log: a mossy trunk lying on the ground, broken branch stubs, a split end.
pub fn fallen_log(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let s = p.scale * (0.8 + 0.4 * rnd(p.seed, 1));
    let len = 4.0 * s;
    let r = 0.32 * s;
    m.layer = p.layer();
    let lie = Quat::from_rotation_arc(Y, fx) * Quat::from_rotation_y(rnd(p.seed, 2) * TAU);
    let a = q - fx * (len * 0.5) + Y * (r * 0.8);
    m.tone = 0.32;
    m.lathe_s(a, lie, Vec3::ONE, &[[r * 1.1, 0.0], [r, len * 0.1], [r * 0.95, len * 0.6], [r * 0.85, len], [r * 0.55, len + 0.12]], 14, (9, 0.06));
    for k in 0..4 {
        let t = 0.2 + 0.6 * rnd(p.seed, 10 + k);
        let c = a + fx * (t * len) + Y * (r * 0.6);
        let d = Vec3::new(srnd(p.seed, 20 + k), 0.6 + 0.4 * rnd(p.seed, 30 + k), srnd(p.seed, 40 + k)).normalize();
        m.tube(c, c + d * (0.35 + 0.4 * rnd(p.seed, 50 + k)) * s, 0.05 * s, 5);
    }
    m.tone = 0.5;
}

/// Tree stump: a cut or snapped stump with spreading roots and a jagged top.
pub fn stump(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale * (0.8 + 0.4 * rnd(p.seed, 1));
    m.layer = p.layer();
    m.tone = 0.32;
    m.lathe_s(q - Y * 0.2, Quat::from_rotation_y(rnd(p.seed, 2) * TAU), Vec3::ONE, &[[0.55 * s, 0.0], [0.42 * s, 0.25], [0.36 * s, 0.6 * s], [0.34 * s, 0.85 * s], [0.0, 0.88 * s]], 14, (10, 0.08));
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU + srnd(p.seed, 10 + k) * 0.3;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.pipe(&[q + d * (0.3 * s) + Y * (0.2 * s), q + d * (0.75 * s) + Y * 0.02, q + d * (1.1 * s) - Y * 0.1], 0.08 * s, 5);
    }
    // jagged splinters on top
    for k in 0..5 {
        let a = rnd(p.seed, 40 + k) * TAU;
        let c = q + Vec3::new(a.cos(), 0.0, a.sin()) * (0.2 * s) + Y * (0.8 * s);
        m.frustum(c, Quat::from_euler(EulerRot::XYZ, srnd(p.seed, 50 + k) * 0.3, 0.0, srnd(p.seed, 60 + k) * 0.3), Vec2::splat(0.05 * s), Vec2::splat(0.005), (0.15 + 0.25 * rnd(p.seed, 70 + k)) * s);
    }
    m.tone = 0.5;
}

/// Grave mound: a low earthen mound with a rough timber cross, stones round its foot.
pub fn grave_mound(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = RUBBLE;
    m.tone = 0.3;
    m.lathe_s(q - Y * 0.05, rot, Vec3::new(0.65, 1.0, 1.15) * s, &[[0.9, 0.0], [0.8, 0.12], [0.55, 0.26], [0.0, 0.32]], 16, (0, 0.0));
    m.layer = MOSSY;
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        let c = q + rot * Vec3::new(a.cos() * 0.62, 0.05, a.sin() * 1.05) * s;
        m.tone = 0.35 + 0.2 * rnd(p.seed, k);
        m.bx(c, Vec3::new(0.09, 0.07, 0.08) * s, Quat::from_rotation_y(a), 0.02);
    }
    m.layer = p.layer();
    m.tone = 0.35;
    let foot = q + rot * Vec3::new(0.0, 0.0, -1.0 * s);
    let lean = rot * Quat::from_rotation_x(srnd(p.seed, 30) * 0.15) * Quat::from_rotation_z(srnd(p.seed, 31) * 0.1);
    m.bx(foot + lean * (Y * 0.55 * s), Vec3::new(0.05, 0.6, 0.05) * s, lean, 0.01);
    m.bx(foot + lean * (Y * 0.85 * s), Vec3::new(0.28, 0.05, 0.05) * s, lean, 0.01);
    m.tone = 0.5;
}
