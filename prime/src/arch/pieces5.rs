//! Architecture piece generators, part 5: bartizans, flying buttresses, blind arcades,
//! patterned floors, graveyard monuments (mortsafes, canopy tombs), village dressing (market
//! stalls, scaffolding, woodpiles, a roofed well), ruins (collapsed wall sections), more fire
//! (torch stands, hanging braziers, wall lanterns) and rose windows.

use super::mesh::*;
use super::pieces::*;
use super::pieces3::SLATE;
use super::pieces4::{CLOTH_BLUE, CLOTH_RED};
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

fn flame(m: &mut Mb, at: Vec3, h: f32) {
    let (l, g) = (m.layer, m.glow);
    m.layer = PLASTER;
    m.glow = 7.0;
    m.lathe(at, Quat::IDENTITY, &[[0.0, 0.0], [h * 0.22, h * 0.2], [h * 0.24, h * 0.4], [h * 0.12, h * 0.72], [0.0, h]], 6);
    m.layer = l;
    m.glow = g;
}

/// Bartizan: a corbelled round turret hung on an outside corner near the top, with slits
/// and a conical slate roof.
pub fn bartizan(p: &Piece, m: &mut Mb) {
    let (b, t) = (p.pts[0], p.pts[1]);
    let (na, nb) = (p.nrm, p.dir);
    let s = p.scale;
    let out = (na + nb).normalize_or(na);
    let r = 1.0 * s;
    let c = Vec3::new(t.x, 0.0, t.z) + out * (0.55 * s);
    let top = t.y.max(b.y + 4.0);
    let y0 = top - 3.6 * s;
    m.layer = p.layer();
    // corbelled cone under it, ringed
    m.lathe(Vec3::new(c.x, y0, c.z), Quat::IDENTITY, &[[0.12, 0.0], [0.3 * s, 0.3 * s], [0.34 * s, 0.34 * s], [0.6 * s, 0.7 * s], [0.66 * s, 0.74 * s], [0.9 * s, 1.1 * s], [r + 0.06, 1.2 * s], [r + 0.06, 1.28 * s]], 20);
    let body0 = y0 + 1.28 * s;
    let body1 = top + 0.5 * s;
    m.lathe(Vec3::new(c.x, body0, c.z), Quat::IDENTITY, &[[r, 0.0], [r, body1 - body0], [r + 0.08, body1 - body0 + 0.05], [r + 0.08, body1 - body0 + 0.16], [0.0, body1 - body0 + 0.16]], 24);
    // slits facing out
    m.ao = 0.15;
    for k in -1..=1 {
        let a = out.z.atan2(out.x) + k as f32 * 0.75;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.bx(Vec3::new(c.x, (body0 + body1) * 0.5, c.z) + d * (r - 0.02), Vec3::new(0.035, 0.42 * s, 0.05), yaw_to(d), 0.0);
    }
    m.ao = 1.0;
    m.layer = SLATE;
    let rt = body1 + 0.16;
    m.lathe(Vec3::new(c.x, rt, c.z), Quat::IDENTITY, &[[r + 0.25, -0.1], [r + 0.2, 0.0], [0.0, 2.4 * s]], 24);
    m.layer = IRON;
    m.lathe(Vec3::new(c.x, rt + 2.35 * s, c.z), Quat::IDENTITY, &[[0.03, 0.0], [0.05, 0.08], [0.015, 0.16], [0.015, 0.5], [0.0, 0.62]], 6);
}

/// Flying buttress: a pier with a pinnacle standing out from the wall, an arched flyer
/// leaning in to the wall high up.
pub fn flying_buttress(p: &Piece, m: &mut Mb) {
    let (b, t) = (p.pts[0], p.pts[1]);
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let h = (t.y - b.y).max(4.0);
    let pier = Vec3::new(b.x, b.y, b.z) + n * (3.4 * s);
    let ph = h * 0.62;
    m.layer = p.layer();
    m.bx(pier + Y * (ph * 0.5 - 0.2), Vec3::new(0.55 * s, ph * 0.5 + 0.2, 0.55 * s), yaw_to(n), 0.03);
    m.bx(pier + Y * 0.25, Vec3::new(0.7 * s, 0.25, 0.7 * s), yaw_to(n), 0.03);
    let mut pin = p.clone();
    pin.pts = vec![pier + Y * ph];
    pin.scale = 0.9 * s;
    pin.yaw = n.x.atan2(n.z);
    super::pieces2::pinnacle(&pin, m);
    // flyer: from the pier's inner face up to the wall at 85% height, arched underneath
    let a = pier - n * (0.55 * s) + Y * (ph - 0.6);
    let w = Vec3::new(b.x, b.y + h * 0.85, b.z);
    let k = 16;
    let pts: Vec<Vec3> = (0..=k)
        .map(|i| {
            let f = i as f32 / k as f32;
            a.lerp(w, f)
        })
        .collect();
    let frames: Vec<(Vec3, Vec3)> = pts.iter().map(|_| (u, Y)).collect();
    // straight sloped coping on top, the underside an arc
    m.sweep_f(&pts, &frames, &[[-0.28, -0.15], [0.28, -0.15], [0.28, 0.35], [0.0, 0.48], [-0.28, 0.35]], false, true, true, false);
    let arc: Vec<Vec3> = (0..=k)
        .map(|i| {
            let f = i as f32 / k as f32;
            a.lerp(w, f) - Y * (0.15 + 0.9 * (f * PI).sin() * (1.0 - f * 0.4))
        })
        .collect();
    let af: Vec<(Vec3, Vec3)> = arc.iter().map(|_| (u, Y)).collect();
    m.sweep_f(&arc, &af, &[[-0.25, -0.05], [0.25, -0.05], [0.25, 0.12], [-0.25, 0.12]], false, true, true, false);
    for i in 1..k {
        let f = i as f32 / k as f32;
        let top = pts[i] - Y * 0.15;
        let bot = arc[i] + Y * 0.12;
        if top.y - bot.y > 0.05 {
            m.bx((top + bot) * 0.5, Vec3::new(0.24, (top.y - bot.y) * 0.5, (w - a).length() / k as f32 * 0.5 + 0.01), yaw_to(n), 0.0);
        }
        let _ = f;
    }
}

/// Blind arcade: colonnettes carrying little pointed arches along a wall, over a stone
/// bench, with a moulded course above.
pub fn blind_arcade(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    m.layer = p.layer();
    let o = outs(&p.pts, p.closed);
    m.sweep(&p.pts, &o, &[[0.0, 0.0], [0.42, 0.0], [0.42, 0.38], [0.38, 0.45], [0.0, 0.45]], p.closed, false, true);
    m.sweep(&p.pts, &o, &[[0.0, 2.55], [0.14, 2.55], [0.16, 2.6], [0.16, 2.68], [0.08, 2.74], [0.0, 2.75]], p.closed, false, true);
    for sgm in segs(&p.pts, p.closed) {
        let n = ((sgm.len / 1.0).round() as usize).max(1);
        let l = sgm.len / n as f32;
        for i in 0..=n {
            let q = sgm.a + sgm.d * (l * i as f32) + sgm.o * 0.12 + Y * 0.45;
            m.lathe(q, Quat::IDENTITY, &[[0.09, 0.0], [0.09, 0.06], [0.06, 0.1], [0.055, 1.35], [0.08, 1.4], [0.1, 1.48]], 10);
            m.bx(q + Y * 1.52, Vec3::new(0.11, 0.04, 0.11), yaw_to(sgm.hd), 0.01);
        }
        for i in 0..n {
            let a = sgm.a + sgm.d * (l * i as f32) + sgm.o * 0.12 + Y * 1.56;
            let b = a + sgm.d * l;
            let pts: Vec<Vec3> = (0..=12)
                .map(|k| {
                    let t = k as f32 / 12.0;
                    a.lerp(b, t) + Y * (pointed(t) * l * 0.6)
                })
                .collect();
            m.pipe(&pts, 0.055, 6);
        }
    }
}

/// Patterned floor over a room's floor rectangle: checkered (two stones) or flagged.
pub fn floor_tiles(p: &Piece, m: &mut Mb, checker: bool) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let y = lo.y;
    let (a, b) = (p.layer(), if p.layer() == MARBLE { BASALT } else { MARBLE });
    let ts = if checker { 0.5 } else { 0.75 };
    let nx = (((hi.x - lo.x) / ts).floor() as i32).max(1);
    let nz = (((hi.z - lo.z) / ts).floor() as i32).max(1);
    let (ox, oz) = (lo.x + ((hi.x - lo.x) - nx as f32 * ts) * 0.5, lo.z + ((hi.z - lo.z) - nz as f32 * ts) * 0.5);
    let mut id = 0u32;
    for i in 0..nx {
        for j in 0..nz {
            id += 1;
            if rnd(p.seed, id) < p.ruin * 0.25 {
                continue;
            }
            let c = Vec3::new(ox + (i as f32 + 0.5) * ts, y + 0.012, oz + (j as f32 + 0.5) * ts);
            let border = i == 0 || j == 0 || i == nx - 1 || j == nz - 1;
            m.layer = if border { LIME } else if !checker || (i + j) % 2 == 0 { a } else { b };
            m.tone = 0.42 + 0.16 * rnd(p.seed, id + 7000);
            let tilt = if p.ruin > 0.0 { Quat::from_euler(EulerRot::XYZ, srnd(p.seed, id + 100) * 0.03 * p.ruin, 0.0, srnd(p.seed, id + 200) * 0.03 * p.ruin) } else { Quat::IDENTITY };
            let jit = if checker { 0.0 } else { 0.06 * rnd(p.seed, id + 300) };
            m.bx(c, Vec3::new(ts * 0.5 - 0.008 - jit * 0.3, 0.014, ts * 0.5 - 0.008 - jit * 0.2), tilt, 0.006);
        }
    }
    m.tone = 0.5;
}

/// Mortsafe: an iron cage over a grave, on a stone kerb, slab inside.
pub fn mortsafe(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let (w, l, h) = (0.5, 1.1, 0.95);
    m.layer = MOSSY;
    m.bx(q + Y * 0.06, Vec3::new(w + 0.1, 0.1, l + 0.1), rot, 0.02);
    m.bx(q + Y * 0.12, Vec3::new(w - 0.08, 0.04, l - 0.08), rot, 0.01);
    m.layer = p.layer();
    let corner = |sx: f32, sz: f32| q + fx * (sx * w) + fz * (sz * l);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.bx(corner(sx, sz) + Y * (0.15 + h * 0.5), Vec3::new(0.025, h * 0.5, 0.025), rot, 0.004);
        }
    }
    let nb = 9;
    for k in 0..=nb {
        let z = -l + 2.0 * l * k as f32 / nb as f32;
        let arch: Vec<Vec3> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                q + fx * (w * (t * 2.0 - 1.0)) + fz * z + Y * (0.15 + h + 0.18 * round(t))
            })
            .collect();
        m.pipe(&arch, 0.012, 5);
        for sx in [-1.0f32, 1.0] {
            let bend = if rnd(p.seed, k * 2 + (sx > 0.0) as u32) < p.ruin * 0.3 { fx * (sx * 0.1) } else { Vec3::ZERO };
            m.pipe(&[q + fx * (sx * w) + fz * z + Y * 0.15, q + fx * (sx * w) + fz * z + Y * (0.15 + h * 0.5) + bend, q + fx * (sx * w) + fz * z + Y * (0.15 + h)], 0.011, 5);
        }
    }
    for sx in [-1.0f32, 1.0] {
        m.beam(corner(sx, -1.0) + Y * (0.15 + h), corner(sx, 1.0) + Y * (0.15 + h), 0.035, 0.035, 0.004);
        m.beam(corner(sx, -1.0) + Y * 0.2, corner(sx, 1.0) + Y * 0.2, 0.035, 0.035, 0.004);
    }
}

/// Canopy tomb: a raised tomb chest under a gabled stone roof on four colonnettes.
pub fn canopy_tomb(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let mut sar = p.clone();
    sar.ruin = (p.ruin - 0.2).max(0.0);
    super::pieces3::sarcophagus(&sar, m);
    m.layer = p.layer();
    m.bx(q + Y * (0.05 * s), Vec3::new(1.15, 0.05, 1.75) * s, rot, 0.02);
    let ch = 3.0 * s;
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            let c = q + fx * (sx * 0.95 * s) + fz * (sz * 1.55 * s);
            m.bx(c + Y * 0.15, Vec3::new(0.16, 0.15, 0.16) * s, rot, 0.02);
            m.lathe(c + Y * 0.3, Quat::IDENTITY, &[[0.1 * s, 0.0], [0.08 * s, 0.08], [0.075 * s, ch - 0.7], [0.12 * s, ch - 0.6], [0.14 * s, ch - 0.5]], 10);
        }
    }
    let base = q + Y * (ch - 0.2);
    m.bx(base, Vec3::new(1.15, 0.12, 1.75) * s, rot, 0.02);
    let gable = [Vec2::new(-1.3 * s, 0.0), Vec2::new(1.3 * s, 0.0), Vec2::new(0.0, 1.1 * s)];
    m.layer = SLATE;
    m.prism(&gable, base + Y * 0.12, fx, Y, fz, -1.9 * s, 1.9 * s);
    m.layer = p.layer();
    for sz in [-1.0f32, 1.0] {
        let mut f = p.clone();
        f.pts = vec![base + Y * (0.12 + 1.1 * s) + fz * (sz * 1.85 * s)];
        f.scale = 0.5 * s;
        super::pieces2::finial(&f, m);
    }
}

/// Market stall: timber frame, plank counter, a scalloped cloth awning.
pub fn market_stall(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let (w, d) = (1.4 * p.scale, 0.9);
    m.layer = TIMBER;
    for sx in [-1.0f32, 1.0] {
        for (sz, h) in [(-1.0f32, 2.4f32), (1.0, 2.1)] {
            let c = q + fx * (sx * w) + fz * (sz * d);
            m.tone = 0.35 + 0.2 * rnd(p.seed, (sx + sz * 3.0 + 5.0) as u32);
            m.beam(c - Y * 0.2, c + Y * h, 0.09, 0.09, 0.012);
        }
    }
    m.tone = 0.45;
    m.layer = OAK;
    m.bx(q + Y * 0.9 + fz * (d - 0.2), Vec3::new(w + 0.05, 0.04, 0.32), rot, 0.008);
    m.bx(q + Y * 0.45 + fz * (d - 0.05), Vec3::new(w, 0.43, 0.02), rot, 0.004);
    m.tone = 0.5;
    let layer = if p.mat % 2 == 0 { CLOTH_RED } else { CLOTH_BLUE };
    let (nu, nv) = (16usize, 8usize);
    let top_back = q + Y * 2.45 - fz * (d + 0.1);
    let top_front = q + Y * 2.05 + fz * (d + 0.45);
    for j in 0..nv {
        for i in 0..nu {
            let pt = |ii: usize, jj: usize| {
                let t = ii as f32 / nu as f32;
                let v = jj as f32 / nv as f32;
                let sag = 0.08 * (v * PI).sin();
                top_back.lerp(top_front, v) + fx * ((t - 0.5) * 2.0 * (w + 0.12)) - Y * sag
            };
            let (a, b, c, dd) = (pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1));
            let nrm = (b - a).cross(dd - a).normalize_or(Y);
            let nrm = if nrm.y < 0.0 { -nrm } else { nrm };
            m.layer = if (i / 2) % 2 == 0 { layer } else { PLASTER };
            m.poly(&[a, b, c, dd], nrm);
            m.poly(&[a + nrm * -0.003, b - nrm * 0.003, c - nrm * 0.003, dd - nrm * 0.003], -nrm);
        }
    }
    // scalloped valance
    m.layer = layer;
    for i in 0..8 {
        let x0 = -(w + 0.12) + (i as f32) * (w + 0.12) * 0.25;
        let x1 = x0 + (w + 0.12) * 0.25;
        let mut poly = vec![Vec2::new(x0, 0.0), Vec2::new(x1, 0.0)];
        for k in 1..6 {
            let t = k as f32 / 6.0;
            poly.push(Vec2::new(x1 - (x1 - x0) * t, -0.18 * (t * PI).sin() - 0.02));
        }
        m.prism(&poly, top_front, fx, Y, fz, -0.004, 0.004);
    }
}

/// Wooden scaffold along a wall: poles, two plank decks, cross braces.
pub fn scaffold(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(s) = segs(&[a, b], false).pop() else { return };
    m.layer = TIMBER;
    let n = ((s.len / 2.0).ceil() as usize).max(1);
    let h = 4.4 * p.scale;
    for i in 0..=n {
        let q = a.lerp(b, i as f32 / n as f32);
        for off in [0.15f32, 1.25] {
            let c = q + s.o * off;
            let lean = Quat::from_axis_angle(s.hd, srnd(p.seed, i as u32 * 2 + (off > 1.0) as u32) * 0.025);
            m.tone = 0.35 + 0.2 * rnd(p.seed, 30 + i as u32);
            m.tube(c - Y * 0.2, c + lean * (Y * h), 0.045, 6);
        }
    }
    m.layer = OAK;
    for deck in [1.9f32, 3.8] {
        if deck > h - 0.3 {
            continue;
        }
        let np = ((s.len / 0.28).floor() as usize).max(1);
        for k in 0..np {
            if rnd(p.seed, 100 + k as u32 + (deck * 10.0) as u32) < 0.06 + p.ruin * 0.3 {
                continue;
            }
            let c = a.lerp(b, (k as f32 + 0.5) / np as f32) + s.o * 0.7 + Y * deck;
            m.tone = 0.35 + 0.25 * rnd(p.seed, 200 + k as u32);
            // across the bay, resting on both ledgers
            m.bx(c, Vec3::new(0.6, 0.025, 0.12), yaw_to(s.hd) * Quat::from_rotation_y(srnd(p.seed, 300 + k as u32) * 0.04), 0.006);
        }
        m.layer = TIMBER;
        for off in [0.15f32, 1.25] {
            m.tube(a + s.o * off + Y * (deck - 0.05), b + s.o * off + Y * (deck - 0.05), 0.04, 6);
        }
        m.layer = OAK;
    }
    m.layer = TIMBER;
    for i in 0..n {
        let q0 = a.lerp(b, i as f32 / n as f32) + s.o * 1.27;
        let q1 = a.lerp(b, (i + 1) as f32 / n as f32) + s.o * 1.27;
        m.tube(q0 + Y * 0.2, q1 + Y * 1.85, 0.03, 5);
        m.tube(q1 + Y * 2.0, q0 + Y * 3.7, 0.03, 5);
    }
    m.tone = 0.5;
}

/// A toppled section of wall lying in courses on the ground, rubble round it.
pub fn collapsed_wall(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    let s = p.scale;
    for course in 0..5 {
        let mut x = -2.2 * s + if course % 2 == 0 { 0.0 } else { 0.3 };
        while x < 2.2 * s {
            let k = (course * 40) as u32 + ((x + 3.0) * 10.0) as u32;
            let lw = (0.5 + 0.3 * rnd(p.seed, k)) * s;
            if rnd(p.seed, k + 1) < 0.15 {
                x += lw;
                continue;
            }
            let fall = course as f32 * 0.45 * s + srnd(p.seed, k + 2) * 0.12;
            let c = q + fx * (x + lw * 0.5) + fz * fall + Y * (0.2 * s + srnd(p.seed, k + 3).abs() * 0.08);
            let r = rot * Quat::from_euler(EulerRot::XYZ, 1.35 + srnd(p.seed, k + 4) * 0.25, srnd(p.seed, k + 5) * 0.15, srnd(p.seed, k + 6) * 0.1);
            m.tone = 0.4 + 0.15 * rnd(p.seed, k + 7);
            m.bx(c, Vec3::new(lw * 0.5 - 0.02, 0.2 * s, 0.28 * s), r, 0.03);
            x += lw;
        }
    }
    let mut rb = p.clone();
    rb.pts = vec![q + fz * (1.0 * s)];
    rb.scale = 1.2 * s;
    super::pieces2::rubble(&rb, m);
}

/// Iron torch stand: tripod, shaft, a cup of fire.
pub fn torch_stand(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.pipe(&[q + d * (0.3 * s), q + d * (0.12 * s) + Y * (0.25 * s), q + Y * (0.4 * s)], 0.016, 5);
    }
    m.lathe(q + Y * (0.38 * s), Quat::IDENTITY, &[[0.03, 0.0], [0.025, 1.0 * s], [0.05, 1.05 * s], [0.03, 1.1 * s], [0.03, 1.15 * s]], 8);
    let cup = q + Y * (0.38 * s + 1.15 * s);
    m.lathe(cup, Quat::IDENTITY, &[[0.0, 0.0], [0.05, 0.0], [0.14, 0.12], [0.16, 0.16], [0.13, 0.15], [0.04, 0.03], [0.0, 0.03]], 12);
    flame(m, cup + Y * 0.06, 0.4 * s);
    m.lights.push(cup + Y * 0.4);
}

/// Iron basket brazier hung on chains, embers and flames.
pub fn hanging_brazier(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let drop = (p.h - 2.6).clamp(0.4, 2.0);
    let c = q - Y * drop;
    m.layer = p.layer();
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        m.chain(c + Vec3::new(a.cos() * 0.32, 0.0, a.sin() * 0.32), q, 0.0, 0.04, 0.008);
    }
    m.torus(c, Quat::IDENTITY, 0.34, 0.018, 0.0, TAU, 20, 4);
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.pipe(&[c + d * 0.34, c + d * 0.24 - Y * 0.22, c - Y * 0.32], 0.01, 4);
    }
    m.layer = RUBBLE;
    m.glow = 2.2;
    for k in 0..8 {
        let a = rnd(p.seed, k) * TAU;
        let r = rnd(p.seed, 20 + k).sqrt() * 0.2;
        m.bx(c + Vec3::new(a.cos() * r, -0.12 + 0.05 * rnd(p.seed, 40 + k), a.sin() * r), Vec3::splat(0.04), Quat::from_rotation_y(a), 0.01);
    }
    m.glow = 0.0;
    super::pieces2::fire_tongues(m, p.seed, c - Y * 0.1, 0.12, 0.45);
    m.lights.push(c + Y * 0.2);
}

/// Caged lantern on a scrolled wall bracket.
pub fn wall_lantern(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    m.layer = p.layer();
    m.bx(q + n * 0.01, Vec3::new(0.06, 0.1, 0.01), yaw_to(n), 0.003);
    let arm: Vec<Vec3> = (0..=10)
        .map(|k| {
            let t = k as f32 / 10.0;
            q + n * (0.02 + 0.45 * t) + Y * (0.12 * (t * PI).sin())
        })
        .collect();
    m.pipe(&arm, 0.014, 5);
    let ring_rot = Quat::from_rotation_arc(Y, Vec3::new(-n.z, 0.0, n.x));
    m.torus(q + n * 0.16 - Y * 0.04, ring_rot, 0.08, 0.008, 0.0, TAU, 12, 4);
    let lt = q + n * 0.45 - Y * 0.36;
    m.tube(arm[10], lt + Y * 0.36, 0.008, 4);
    m.bx(lt + Y * 0.01, Vec3::new(0.09, 0.01, 0.09), Quat::IDENTITY, 0.003);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.tube(lt + Vec3::new(x * 0.08, 0.02, z * 0.08), lt + Vec3::new(x * 0.07, 0.24, z * 0.07), 0.007, 4);
    }
    m.frustum(lt + Y * 0.24, Quat::IDENTITY, Vec2::splat(0.11), Vec2::splat(0.015), 0.1);
    flame(m, lt + Y * 0.03, 0.12);
    m.lights.push(lt + Y * 0.15);
}

/// Stacked firewood.
pub fn woodpile(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = TIMBER;
    let rows = 5;
    for r in 0..rows {
        let per = 9 - r;
        for k in 0..per {
            let id = (r * 20 + k) as u32;
            let x = (k as f32 - (per - 1) as f32 * 0.5) * 0.17 + srnd(p.seed, id) * 0.02;
            let c = q + fx * x + Y * (0.08 + r as f32 * 0.145);
            let len = 0.5 + 0.12 * rnd(p.seed, id + 100);
            m.tone = 0.3 + 0.3 * rnd(p.seed, id + 200);
            m.lathe_s(c - fz * (len * 0.5), Quat::from_rotation_arc(Y, fz) * Quat::from_rotation_y(rnd(p.seed, id + 300) * TAU), Vec3::ONE, &[[0.075, 0.0], [0.075, len]], 7, (0, 0.0));
        }
    }
    m.tone = 0.5;
}

/// Roofed well: round stone shaft, two posts, a little gabled roof, winch and bucket.
pub fn well(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    m.lathe(q - Y * 0.2, Quat::IDENTITY, &[[0.85, 0.0], [0.85, 0.9], [0.92, 0.95], [0.92, 1.02], [0.62, 1.02], [0.62, 0.3]], 20);
    m.layer = RUBBLE;
    m.tone = 0.15;
    m.lathe(q + Y * 0.1, Quat::IDENTITY, &[[0.62, 0.0], [0.0, 0.0]], 16);
    m.tone = 0.5;
    m.layer = TIMBER;
    for sx in [-1.0f32, 1.0] {
        m.beam(q + fx * (sx * 0.78) + Y * 0.6, q + fx * (sx * 0.78) + Y * 2.4, 0.11, 0.11, 0.015);
    }
    m.tube(q - fx * 0.9 + Y * 1.65, q + fx * 0.9 + Y * 1.65, 0.07, 8);
    m.pipe(&[q + fx * 0.9 + Y * 1.65, q + fx * 1.05 + Y * 1.65, q + fx * 1.05 + Y * 1.45, q + fx * 1.1 + Y * 1.45], 0.018, 5);
    m.layer = SLATE;
    m.prism(&[Vec2::new(-1.2, 0.0), Vec2::new(1.2, 0.0), Vec2::new(0.0, 0.7)], q + Y * 2.4, fz, Y, fx, -1.05, 1.05);
    m.layer = OAK;
    m.lathe(q + Y * 1.0 + fz * 0.0, Quat::IDENTITY, &[[0.0, 0.0], [0.11, 0.0], [0.13, 0.22], [0.0, 0.22]], 10);
    m.layer = OAK;
    m.tube(q + Y * 1.22, q + Y * 1.6, 0.006, 4);
}

/// Rose window: a great ring of tracery on a wall face (blind, or over a round opening).
pub fn rose_window(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let r = 1.6 * s;
    let c = q + n * 0.06;
    let rr = Quat::from_rotation_arc(Y, n);
    m.layer = p.layer();
    m.torus(c, rr, r, 0.12 * s, 0.0, TAU, 48, 8);
    m.torus(c, rr, r * 0.32, 0.07 * s, 0.0, TAU, 24, 6);
    m.ao = 0.25;
    m.prism(&(0..24).map(|k| { let a = k as f32 / 24.0 * TAU; Vec2::new(a.cos(), a.sin()) * r }).collect::<Vec<_>>(), q, u, Y, n, 0.0, 0.01);
    m.ao = 1.0;
    let spokes = 12;
    for k in 0..spokes {
        let a = k as f32 / spokes as f32 * TAU;
        let d = u * a.cos() + Y * a.sin();
        m.tube(c + d * (r * 0.32), c + d * r, 0.045 * s, 6);
        let a2 = (k as f32 + 0.5) / spokes as f32 * TAU;
        let d2 = u * a2.cos() + Y * a2.sin();
        m.torus(c + d2 * (r * 0.7), rr, r * 0.17, 0.03 * s, 0.0, TAU, 14, 4);
    }
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2 + PI * 0.25;
        m.torus(c + (u * a.cos() + Y * a.sin()) * (r * 0.14), rr, r * 0.12, 0.025 * s, 0.0, TAU, 12, 4);
    }
}
