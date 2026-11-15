//! Architecture piece generators, part 10: stone bridges (walkable), half-timber framing,
//! treasure chests, iron cell doors, weathervanes, standing ruined walls, coffin shelves.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Stone bridge between two points: a deck with coped parapets carried on segmental arches
/// between piers (cutwaters both sides), piers reaching down to the ground samples in
/// `pts[2..]` (Deck mode). Walkable (see `floors_of`).
pub fn stone_bridge(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(sg) = segs(&[a, b], false).pop() else { return };
    let w = 3.2 * p.scale;
    let hw = w * 0.5;
    let rot = yaw_to(sg.hd);
    let ground: Vec<Vec3> = p.pts.iter().skip(2).copied().collect();
    let ground_at = |t: f32| -> f32 {
        if ground.is_empty() {
            return a.lerp(b, t).y - 6.0;
        }
        let f = t * (ground.len() - 1) as f32;
        let i = (f.floor() as usize).min(ground.len() - 1);
        let j = (i + 1).min(ground.len() - 1);
        ground[i].y + (ground[j].y - ground[i].y) * (f - i as f32)
    };
    m.layer = p.layer();
    // deck slab (top at the drag line)
    let thick = 0.55;
    m.sweep(&[a, b], &[sg.o], &[[-hw, -thick], [hw, -thick], [hw, 0.0], [-hw, 0.0]], false, true, true);
    // parapets with coping
    for side in [-1.0f32, 1.0] {
        let off = sg.o * (side * (hw - 0.2));
        m.sweep(&[a + off, b + off], &[sg.o], &[[-0.2, 0.0], [0.2, 0.0], [0.2, 0.92], [-0.2, 0.92]], false, true, true);
        m.tone = 0.45;
        m.sweep(&[a + off, b + off], &[sg.o], &[[-0.26, 0.92], [0.26, 0.92], [0.26, 0.99], [0.0, 1.07], [-0.26, 0.99]], false, true, true);
        m.tone = 0.5;
    }
    // spans and piers
    let n_span = ((sg.len / 9.0).round() as usize).max(1);
    let pier_w = 1.2f32.min(sg.len / n_span as f32 * 0.25);
    let piers: Vec<f32> = (0..=n_span).map(|i| i as f32 / n_span as f32).collect();
    for i in 0..n_span {
        let (t0, t1) = (piers[i], piers[i + 1]);
        let (p0, p1) = (a.lerp(b, t0) + sg.d * (pier_w * 0.5), a.lerp(b, t1) - sg.d * (pier_w * 0.5));
        let span = p0.distance(p1);
        let deck_lo = |t: f32| a.lerp(b, t).y - thick;
        // the springing clears the ground where it can but stays under the span's lower deck end:
        // over a hill or along the ground a raised springing turned the arch inside out into a
        // stone wall across the deck
        let lo_top = deck_lo(t0).min(deck_lo(t1));
        let spring = (lo_top - (span * 0.32).min(3.5)).max(ground_at((t0 + t1) * 0.5) + 0.6).min(lo_top - 0.35);
        let k = 16;
        for j in 0..k {
            let (u0, u1) = (j as f32 / k as f32, (j + 1) as f32 / k as f32);
            let pa = p0.lerp(p1, u0);
            let pb = p0.lerp(p1, u1);
            // segmental arch: rises from the springing to 0.35 m under the deck at mid-span
            let arc = |u: f32, top: f32| spring + (top - 0.35 - spring) * (1.0 - (2.0 * u - 1.0).powi(2)).max(0.0).sqrt();
            let (ya_top, yb_top) = (pa.y - thick, pb.y - thick);
            let ya = arc(u0, ya_top);
            let yb = arc(u1, yb_top);
            let poly = [Vec2::new(0.0, ya - pa.y), Vec2::new(span / k as f32, yb - pa.y), Vec2::new(span / k as f32, yb_top - pa.y), Vec2::new(0.0, ya_top - pa.y)];
            m.tone = 0.44 + 0.12 * rnd(p.seed, (i * 40 + j) as u32);
            m.prism(&poly, pa, sg.hd, Y, sg.o, -hw + 0.05, hw - 0.05);
        }
        // voussoir ring on both faces
        m.tone = 0.4;
        for side in [-1.0f32, 1.0] {
            let pts: Vec<Vec3> = (0..=k)
                .map(|j| {
                    let u = j as f32 / k as f32;
                    let q = p0.lerp(p1, u);
                    let top = q.y - thick;
                    Vec3::new(q.x, spring + (top - 0.35 - spring) * (1.0 - (2.0 * u - 1.0).powi(2)).max(0.0).sqrt(), q.z) + sg.o * (side * (hw - 0.02))
                })
                .collect();
            let frames: Vec<(Vec3, Vec3)> = pts.iter().map(|_| (sg.o * side, Y)).collect();
            m.sweep_f(&pts, &frames, &[[0.0, -0.25], [0.06, -0.25], [0.06, 0.05], [0.0, 0.05]], false, true, true, false);
        }
        m.tone = 0.5;
    }
    for (i, t) in piers.iter().enumerate() {
        let q = a.lerp(b, *t);
        let top = q.y - thick;
        let foot = ground_at(*t) - 0.8;
        if top - foot < 0.3 {
            continue;
        }
        let end = i == 0 || i == n_span;
        let c = Vec3::new(q.x, (top + foot) * 0.5, q.z);
        m.bx(c, Vec3::new(hw, (top - foot) * 0.5, pier_w * 0.5), rot, 0.03);
        if !end {
            // cutwaters both sides
            for side in [-1.0f32, 1.0] {
                let base = Vec3::new(q.x, foot, q.z) + sg.o * (side * hw);
                let tri = [Vec2::new(-pier_w * 0.5, 0.0), Vec2::new(pier_w * 0.5, 0.0), Vec2::new(0.0, pier_w * 0.6)];
                m.prism(&tri, base, sg.hd, sg.o * side, Y, 0.0, (top - foot) * 0.75);
                m.frustum(base + Y * ((top - foot) * 0.75), rot, Vec2::new(pier_w * 0.5, 0.01), Vec2::new(0.02, 0.01), 0.6);
            }
        }
    }
}

/// Half-timber framing along a wall (Trim mode, from the ground): a sill, studs about a metre
/// apart, a mid rail and a top plate, braces in alternate bays.
pub fn timber_framing(p: &Piece, m: &mut Mb) {
    let h = 2.75 * p.scale;
    m.layer = p.layer();
    let mut id = 0u32;
    for s in segs(&p.pts, p.closed) {
        let out = s.o * 0.045;
        let ln = |m: &mut Mb, a: Vec3, b: Vec3, w: f32| m.beam(a + out, b + out, w, 0.09, 0.012);
        m.tone = 0.32;
        ln(m, s.a + Y * 0.1, s.b + Y * 0.1, 0.2);
        ln(m, s.a + Y * (h * 0.47), s.b + Y * (h * 0.47), 0.14);
        ln(m, s.a + Y * h, s.b + Y * h, 0.2);
        let n = ((s.len / 1.0).round() as usize).max(1);
        for i in 0..=n {
            id += 1;
            let q = s.a.lerp(s.b, i as f32 / n as f32);
            m.tone = 0.28 + 0.12 * rnd(p.seed, id);
            ln(m, q + Y * 0.2, q + Y * (h - 0.1), 0.16);
        }
        for i in 0..n {
            id += 1;
            let (q0, q1) = (s.a.lerp(s.b, i as f32 / n as f32), s.a.lerp(s.b, (i + 1) as f32 / n as f32));
            m.tone = 0.3 + 0.1 * rnd(p.seed, id);
            match (i + p.seed as usize) % 3 {
                0 => ln(m, q0 + Y * 0.2, q1 + Y * (h * 0.47 - 0.07), 0.12),
                1 => {
                    ln(m, q0 + Y * (h * 0.47 + 0.07), q1 + Y * (h - 0.1), 0.12);
                    ln(m, q1 + Y * (h * 0.47 + 0.07), q0 + Y * (h - 0.1), 0.12);
                }
                _ => {}
            }
        }
    }
    m.tone = 0.5;
}

/// Treasure chest: an iron-banded oak chest with a barrel lid; looted (lid open) when ruined.
pub fn treasure_chest(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hx, hy, hz) = (0.48 * s, 0.24 * s, 0.3 * s);
    m.layer = p.layer();
    m.bx(q + Y * hy, Vec3::new(hx, hy, hz), rot, 0.015);
    let open = p.ruin > 0.5;
    let hinge = q + Y * (2.0 * hy) - fz * hz;
    let lid_rot = rot * Quat::from_rotation_x(if open { -1.9 } else { 0.0 });
    let arc: Vec<Vec2> = (0..=10).map(|k| {
        let a = PI * k as f32 / 10.0;
        Vec2::new(hz - hz * a.cos(), hz * 0.62 * a.sin())
    }).collect();
    // lid: a half-barrel extruded along the chest, hinged at the back edge
    let lx = lid_rot * Vec3::Z;
    let ly = lid_rot * Vec3::Y;
    m.prism(&arc, hinge, lx, ly, fx, -hx, hx);
    m.layer = IRON;
    for x in [-0.7f32, 0.0, 0.7] {
        let c = q + fx * (x * hx);
        m.bx(c + Y * hy, Vec3::new(0.025, hy + 0.005, hz + 0.008), rot, 0.003);
        let band: Vec<Vec3> = (0..=10).map(|k| {
            let a = PI * k as f32 / 10.0;
            hinge + fx * (x * hx) + lx * (hz - hz * a.cos()) + ly * (hz * 0.62 * a.sin() + 0.008)
        }).collect();
        m.pipe(&band, 0.012, 4);
    }
    m.bx(q + Y * (hy * 1.5) + fz * (hz + 0.012), Vec3::new(0.06, 0.07, 0.01), rot, 0.004);
    if !open {
        m.torus(q + Y * (hy * 1.35) + fz * (hz + 0.03), rot * Quat::from_rotation_x(FRAC_PI_2), 0.03, 0.007, 0.0, TAU, 10, 4);
    }
}

/// Riveted iron cell door filling an opening, a small barred window, hanging open when ruined.
pub fn iron_door(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.5);
    let hgt = (hi.y - lo.y).max(0.8);
    let t = p.w.max(0.25);
    let z = -(t * 0.5).min(0.3);
    let ajar = if p.ruin > 0.4 { p.ruin * 1.2 } else { 0.0 };
    let sw = Quat::from_rotation_y(ajar);
    let (uu, nn) = (sw * u, sw * n);
    let hinge = lo + n * z;
    let at = |x: f32, y: f32, zz: f32| hinge + uu * x + Y * y + nn * zz;
    let rot = yaw_to(nn);
    m.layer = p.layer();
    let (wx0, wx1, wy0, wy1) = (wid * 0.32, wid * 0.68, hgt * 0.62, hgt * 0.8);
    // the slab in four parts around the window
    m.bx(at(wid * 0.5, wy0 * 0.5, 0.0), Vec3::new(wid * 0.5 - 0.01, wy0 * 0.5, 0.035), rot, 0.006);
    m.bx(at(wid * 0.5, (wy1 + hgt) * 0.5, 0.0), Vec3::new(wid * 0.5 - 0.01, (hgt - wy1) * 0.5 - 0.005, 0.035), rot, 0.006);
    m.bx(at(wx0 * 0.5, (wy0 + wy1) * 0.5, 0.0), Vec3::new(wx0 * 0.5 - 0.01, (wy1 - wy0) * 0.5, 0.035), rot, 0.004);
    m.bx(at((wx1 + wid) * 0.5, (wy0 + wy1) * 0.5, 0.0), Vec3::new((wid - wx1) * 0.5 - 0.01, (wy1 - wy0) * 0.5, 0.035), rot, 0.004);
    for k in 0..4 {
        let x = wx0 + (wx1 - wx0) * (k as f32 + 0.5) / 4.0;
        m.tube(at(x, wy0, 0.0), at(x, wy1, 0.0), 0.012, 5);
    }
    // rivets in a grid, straps, a lock box
    for y in [0.25f32, hgt * 0.5, hgt - 0.25] {
        m.bx(at(wid * 0.5, y, 0.04), Vec3::new(wid * 0.5, 0.04, 0.006), rot, 0.002);
        let mut x = 0.06;
        while x < wid - 0.04 {
            m.lathe(at(x, y, 0.046), Quat::from_rotation_arc(Y, nn), &[[0.014, 0.0], [0.011, 0.008], [0.0, 0.012]], 5);
            x += 0.12;
        }
    }
    m.bx(at(wid * 0.85, hgt * 0.45, 0.06), Vec3::new(0.07, 0.1, 0.03), rot, 0.006);
}

/// Weathervane: an iron mast with crossed arms and a turning arrow with a pennant tail.
pub fn weathervane(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    m.tube(q, q + Y * (1.6 * s), 0.025 * s, 6);
    m.lathe(q + Y * (0.6 * s), Quat::IDENTITY, &[[0.0, -0.06], [0.07, 0.0], [0.0, 0.06]], 8);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(q + Y * (0.85 * s), q + Y * (0.85 * s) + d * (0.35 * s), 0.01 * s, 4);
        m.lathe(q + Y * (0.85 * s) + d * (0.35 * s), Quat::IDENTITY, &[[0.0, -0.03], [0.03, 0.0], [0.0, 0.03]], 6);
    }
    let r = Quat::from_rotation_y(p.yaw + rnd(p.seed, 1) * TAU);
    let (fx, fz) = (r * Vec3::X, r * Vec3::Z);
    let top = q + Y * (1.35 * s);
    m.tube(top - fx * (0.5 * s), top + fx * (0.45 * s), 0.012 * s, 5);
    m.prism(&[Vec2::new(0.0, -0.08), Vec2::new(0.2, 0.0), Vec2::new(0.0, 0.08)].map(|v| v * s), top + fx * (0.45 * s), fx, Y, fz, -0.006, 0.006);
    m.prism(&[Vec2::new(0.0, -0.12), Vec2::new(0.28, -0.1), Vec2::new(0.22, 0.0), Vec2::new(0.28, 0.1), Vec2::new(0.0, 0.12)].map(|v| v * s), top - fx * (0.5 * s), -fx, Y, fz, -0.006, 0.006);
}

/// A free-standing ruined wall: ashlar courses with a jagged broken top and a gaping window.
pub fn ruined_wall(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let s = p.scale;
    let (len, th, ch) = (4.2 * s, 0.6 * s, 0.42 * s);
    m.layer = p.layer();
    let courses = 10;
    // the broken top: each block column keeps a different number of courses
    let cols = 12;
    let keep: Vec<usize> = (0..cols)
        .map(|c| {
            let t = c as f32 / (cols - 1) as f32;
            let profile = 1.0 - (t - 0.35).abs() * 1.1;
            ((courses as f32 * (0.35 + 0.65 * profile.max(0.0)) * (0.85 + 0.3 * rnd(p.seed, c as u32))) as usize).clamp(2, courses)
        })
        .collect();
    let bw = len / cols as f32;
    for r in 0..courses {
        for c in 0..cols {
            if r >= keep[c] {
                continue;
            }
            // window gap in the middle columns, courses 4..7
            if (5..=6).contains(&c) && (4..=6).contains(&r) {
                continue;
            }
            let x = -len * 0.5 + (c as f32 + 0.5) * bw + if r % 2 == 1 { bw * 0.25 } else { 0.0 };
            if x > len * 0.5 - bw * 0.25 {
                continue;
            }
            let k = (r * cols + c) as u32;
            let jitter = Quat::from_euler(EulerRot::YXZ, srnd(p.seed, k) * 0.02, 0.0, srnd(p.seed, k + 7) * 0.015);
            m.tone = 0.38 + 0.2 * rnd(p.seed, k + 13);
            m.bx(q + fx * x + Y * (r as f32 * ch + ch * 0.5), Vec3::new(bw * 0.5 - 0.01, ch * 0.5 - 0.008, th * 0.5), rot * jitter, 0.03);
        }
    }
    // lintel stones over the window, one fallen at the foot
    m.tone = 0.45;
    m.bx(q + fx * (0.75 * bw - len * 0.5 + 5.0 * bw) + Y * (7.0 * ch + ch * 0.5), Vec3::new(bw * 1.15, ch * 0.5, th * 0.52), rot, 0.03);
    m.bx(q + fx * (len * 0.1) + rot * Vec3::new(0.0, 0.18, th * 1.6), Vec3::new(bw * 1.1, 0.16, th * 0.45), rot * Quat::from_euler(EulerRot::YXZ, 0.4, 0.0, 0.12), 0.03);
    m.tone = 0.5;
}

/// Catacomb coffin shelves on a wall: stone slab shelves with plain coffins laid along them.
pub fn coffin_shelves(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let s = p.scale;
    let (w, depth) = (2.3 * s, 0.7 * s);
    let bottom = q.y - 1.2;
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        m.bx(Vec3::new(q.x, bottom + 1.2, q.z) + u * (sx * (w * 0.5 + 0.1)) + n * (depth * 0.5), Vec3::new(0.1, 1.25, depth * 0.5), rot, 0.02);
    }
    for r in 0..3 {
        let y = bottom + r as f32 * 0.85;
        m.bx(Vec3::new(q.x, y + 0.04, q.z) + n * (depth * 0.5), Vec3::new(w * 0.5, 0.05, depth * 0.5), rot, 0.015);
        if rnd(p.seed, r) < 0.15 + p.ruin * 0.3 {
            continue;
        }
        let mut c = p.clone();
        c.pts = vec![Vec3::new(q.x, y + 0.09, q.z) + n * (depth * 0.5)];
        c.yaw = u.x.atan2(u.z);
        c.scale = 0.95 * s;
        c.seed = p.seed + r;
        c.mat = 0;
        let l = m.layer;
        c.def = "Coffin";
        super::pieces3::coffin(&c, m);
        m.layer = l;
    }
    m.bx(Vec3::new(q.x, bottom + 2.55, q.z) + n * (depth * 0.5), Vec3::new(w * 0.5 + 0.2, 0.06, depth * 0.5 + 0.04), rot, 0.02);
}

/// Grand stair: a wide straight flight of dressed steps between two points with a stone
/// balustrade and newel posts along both sides (walkable; balustrades block).
pub fn grand_stair(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let (lo, hi) = if a.y <= b.y { (a, b) } else { (b, a) };
    let Some(sg) = segs(&[lo, hi], false).pop() else { return };
    let half = 1.6 * p.scale;
    // the treads: the stone steps generator at a wider scale, without its own cheek walls'
    // look mattering (the balustrade plinth covers them)
    let mut st = p.clone();
    st.pts = vec![lo, hi];
    st.scale = half / 0.85;
    super::pieces6::steps(&st, m);
    for side in [-1.0f32, 1.0] {
        let off = sg.o * (side * (half + 0.18));
        let mut bal = p.clone();
        bal.pts = vec![lo + off + Y * 0.42, hi + off + Y * 0.42];
        bal.ruin = p.ruin;
        balustrade(&bal, m);
    }
}
