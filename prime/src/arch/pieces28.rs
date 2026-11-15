//! Architecture piece generators, part 28: the broken and the bound. Bridge ruins, great
//! chains, culverts, toppled statues.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Appends `tmp`'s geometry to `m`, turned by `r` about `pivot` and then moved to `to`.
fn append_turned(m: &mut Mb, tmp: &Mb, r: Quat, pivot: Vec3, to: Vec3) {
    let base = m.md.pos.len() as u32;
    for (i, p) in tmp.md.pos.iter().enumerate() {
        let v = r * (Vec3::from(*p) - pivot) + to;
        m.md.pos.push(v.into());
        m.md.nrm.push((r * Vec3::from(tmp.md.nrm[i])).into());
        m.md.col.push(tmp.md.col[i]);
        m.md.uv0.push(tmp.md.uv0[i]);
        m.md.uv1.push(tmp.md.uv1[i]);
    }
    m.md.idx.extend(tmp.md.idx.iter().map(|i| i + base));
}

/// Bridge ruin: the piers of a fallen bridge still standing across a valley or river, each
/// with the broken springers of its arches, a stub of deck on one end; drag across the gap.
pub fn bridge_ruin(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let hw = 1.7 * s;
    let deck = a.y.max(b.y);
    let ground: Vec<Vec3> = p.pts.iter().skip(2).copied().collect();
    let gy = |t: f32| -> f32 {
        if ground.is_empty() {
            return deck - 10.0;
        }
        let f = t * (ground.len() - 1) as f32;
        let i = (f.floor() as usize).min(ground.len() - 1);
        let j = (i + 1).min(ground.len() - 1);
        ground[i].y + (ground[j].y - ground[i].y) * (f - i as f32)
    };
    let hlen = Vec2::new(b.x - a.x, b.z - a.z).length().max(1.0);
    let n = ((hlen / (7.0 * s)).round() as usize).max(2);
    let bl = hlen / n as f32;
    let rot = yaw_to(g.hd);
    let pw = 1.4 * s;
    let ra = (bl - pw) * 0.5;
    m.layer = p.layer();
    for i in 1..n {
        let t = i as f32 / n as f32;
        let x = hlen * t;
        let c = Vec3::new(a.x, 0.0, a.z) + g.hd * x;
        let foot = gy(t);
        // piers broken off at different heights, a few higher than the deck once was
        let top = deck - ra - 0.6 + (srnd(p.seed, i as u32) * 0.5 - 0.6) * ra.min(3.0);
        let ph = (top - foot).max(1.0);
        m.tone = 0.42 + 0.12 * rnd(p.seed, 10 + i as u32);
        m.bx(c + Y * (foot + ph * 0.5), Vec3::new(hw + 0.1, ph * 0.5, pw * 0.5), rot, 0.03);
        // cutwaters on both faces
        for side in [-1.0f32, 1.0] {
            let tri = [Vec2::new(-pw * 0.5, 0.0), Vec2::new(pw * 0.5, 0.0), Vec2::new(0.0, pw * 0.7 * side)];
            let _ = tri;
            m.frustum(c + g.o * (side * (hw + 0.1)) + Y * foot, rot, Vec2::new(0.3, pw * 0.5), Vec2::new(0.05, pw * 0.2), (ph * 0.7).max(0.5));
        }
        // springers: a few voussoirs of each arch still leaning out from the pier top
        for dir in [-1.0f32, 1.0] {
            let k = 2 + (rnd(p.seed, 30 + i as u32 * 2 + (dir > 0.0) as u32) * 3.0) as usize;
            for j in 0..k {
                let a0 = PI * j as f32 / 12.0;
                let a1 = PI * (j + 1) as f32 / 12.0;
                let pt = |aa: f32, rr: f32| Vec2::new(dir * (pw * 0.5 + ra - aa.cos() * rr), top - ra * 0.0 + aa.sin() * rr * 0.0 + (aa.sin()) * rr);
                let poly = [pt(a0, ra), pt(a1, ra), pt(a1, ra + 0.6 * s), pt(a0, ra + 0.6 * s)];
                let poly = if dir < 0.0 { [poly[1], poly[0], poly[3], poly[2]] } else { poly };
                m.tone = 0.44 + 0.1 * rnd(p.seed, 100 + (i * 20 + j) as u32);
                m.prism(&poly, c - Y * (ra), g.hd, Y, g.o, -hw, hw);
            }
        }
    }
    m.tone = 0.5;
    // the surviving abutment and a stub of deck at the start
    let ab = Vec3::new(a.x, 0.0, a.z);
    let foot0 = gy(0.0);
    m.bx(ab + Y * ((foot0 + deck) * 0.5), Vec3::new(hw + 0.3, ((deck - foot0) * 0.5).max(0.5), 1.0 * s), rot, 0.03);
    m.beam(Vec3::new(a.x, deck - 0.3, a.z), Vec3::new(a.x, deck - 0.3, a.z) + g.hd * (bl * 0.6), hw * 2.0, 0.6, 0.02);
    for side in [-1.0f32, 1.0] {
        m.beam(Vec3::new(a.x, deck + 0.4, a.z) + g.o * (side * (hw - 0.15)), Vec3::new(a.x, deck + 0.4, a.z) + g.o * (side * (hw - 0.15)) + g.hd * (bl * (0.45 + 0.1 * side)), 0.3, 0.8, 0.02);
    }
}

/// Great chain: a colossal chain slung between two points, sagging under its own weight;
/// links as tall as a man.
pub fn great_chain(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let s = p.scale;
    let len = a.distance(b);
    let link = 1.4 * s;
    let wire = 0.16 * s;
    // slung between heights it sags; dragged along the ground it lies on it
    let dh = (a.y - b.y).abs();
    let on_ground = dh < 1.0 && len > 2.0;
    let sag = if on_ground { 0.0 } else { (len * 0.12).min(dh * 0.5 + 1.0).min(8.0) };
    let pts = catenary(a, b, sag, 64);
    m.layer = p.layer();
    let mut acc = 0.0;
    let mut k = 0u32;
    for w in pts.windows(2) {
        let d = w[1] - w[0];
        let seg = d.length();
        if seg < 1e-4 {
            continue;
        }
        let dir = d / seg;
        while acc < seg {
            let side = if k % 2 == 0 { Vec3::Y.cross(dir).normalize_or(Vec3::X) } else { Vec3::Y };
            // on the ground flat links lie on it and the standing ones rest on their lower bend
            let lift = if !on_ground { 0.0 } else if k % 2 == 0 { wire } else { link * 0.25 + wire };
            let c = w[0] + dir * acc + Y * lift;
            let r = Quat::from_mat3(&bevy::math::Mat3::from_cols(side, dir, side.cross(dir).normalize_or(Vec3::Z)));
            // an oval link: two half rings joined by straight sides
            for e in [-1.0f32, 1.0] {
                m.torus(c + dir * (e * link * 0.22), r * Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_y(if e > 0.0 { 0.0 } else { PI }), link * 0.25, wire, 0.0, PI, 10, 6);
            }
            for e in [-1.0f32, 1.0] {
                m.tube(c + side * (e * link * 0.25) - dir * (link * 0.22), c + side * (e * link * 0.25) + dir * (link * 0.22), wire, 6);
            }
            acc += link * 0.78;
            k += 1;
        }
        acc -= seg;
    }
    // anchor rings at both ends
    for (e, o) in [(a, b), (b, a)] {
        let d = (o - e).normalize_or(Vec3::X);
        if on_ground {
            m.torus(e + Y * (wire * 1.4), Quat::IDENTITY, link * 0.5, wire * 1.4, 0.0, TAU, 20, 6);
        } else {
            m.torus(e, Quat::from_rotation_arc(Y, d), link * 0.5, wire * 1.4, 0.0, TAU, 20, 6);
        }
    }
}

/// Culvert: a round-arched tunnel mouth low in a wall, barred, slime down its sill and a
/// dark channel running out of it.
pub fn culvert(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let r = 0.9 * s;
    let face = Quat::from_rotation_arc(Y, n);
    m.layer = p.layer();
    // the arch ring of voussoirs proud of the wall
    for j in 0..13 {
        let (a0, a1) = (PI * j as f32 / 13.0, PI * (j + 1) as f32 / 13.0);
        let pt = |a: f32, rr: f32| Vec2::new(-a.cos() * rr, a.sin() * rr);
        let poly = [pt(a0, r), pt(a1, r), pt(a1, r + 0.35 * s), pt(a0, r + 0.35 * s)];
        m.tone = 0.42 + 0.12 * rnd(p.seed, j);
        m.prism(&poly, q + Y * (0.3 * s), u, Y, n, 0.0, 0.18);
    }
    m.tone = 0.5;
    for side in [-1.0f32, 1.0] {
        m.bx(q + u * (side * (r + 0.17 * s)) + n * 0.09 + Y * (0.15 * s), Vec3::new(0.17 * s, 0.15 * s + 0.01, 0.09), yaw_to(n), 0.01);
    }
    // the dark mouth
    m.layer = BASALT;
    m.ao = 0.03;
    m.lathe(q + n * 0.01 + Y * (0.3 * s), face, &[[r, 0.0], [0.0, 0.001]], 18);
    m.bx(q + n * 0.01 + Y * (0.15 * s), Vec3::new(r, 0.15 * s, 0.005), yaw_to(n), 0.0);
    m.ao = 1.0;
    // bars
    m.layer = IRON;
    let nb = 6;
    for k in 0..nb {
        let x = (k as f32 / (nb - 1) as f32 - 0.5) * 2.0 * (r - 0.12);
        let h = 0.3 * s + (r * r - x * x).max(0.0).sqrt() - 0.04;
        m.tube(q + n * 0.06 + u * x, q + n * 0.06 + u * x + Y * h, 0.025 * s, 5);
    }
    m.beam(q + n * 0.06 - u * (r - 0.05) + Y * (0.55 * s), q + n * 0.06 + u * (r - 0.05) + Y * (0.55 * s), 0.04, 0.04, 0.0);
    // slime and the channel
    m.layer = MOSSY;
    m.ao = 0.5;
    m.bx(q + n * (0.6 * s) + Y * 0.02, Vec3::new(r * 0.7, 0.02, 0.6 * s), yaw_to(n), 0.01);
    m.ao = 1.0;
    for side in [-1.0f32, 1.0] {
        m.bx(q + n * (0.6 * s) + u * (side * (r * 0.7 + 0.12)) + Y * 0.08, Vec3::new(0.12, 0.08, 0.6 * s), yaw_to(n), 0.015);
    }
}

/// Toppled statue: a plinth with only the statue's feet left standing, the figure itself
/// fallen face down beside it, cracked through.
pub fn toppled_statue(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.4 * s), Vec3::new(0.65, 0.4, 0.65) * s, rot, 0.03);
    m.bx(q + Y * (0.84 * s), Vec3::new(0.72, 0.04, 0.72) * s, rot, 0.01);
    // the feet and ankle stumps, snapped
    for side in [-1.0f32, 1.0] {
        let f = q + fx * (side * 0.14 * s) + Y * (0.88 * s);
        m.bx(f + fz * (0.06 * s) + Y * (0.05 * s), Vec3::new(0.07, 0.05, 0.14) * s, rot, 0.02);
        m.lathe(f, Quat::IDENTITY, &[[0.07 * s, 0.0], [0.06 * s, 0.25 * s], [0.05 * s, 0.28 * s], [0.03 * s, 0.31 * s], [0.0, 0.3 * s]], 8);
    }
    // the figure, built standing in a scratch mesh, then laid on its front beside the plinth
    let mut tmp = Mb::default();
    let mut st = p.clone();
    st.def = "Hooded Statue";
    st.mat = p.mat;
    st.pts = vec![Vec3::ZERO];
    st.yaw = 0.0;
    st.scale = 1.1 * s;
    super::pieces2::statue(&st, &mut tmp);
    // keep the figure above its plinth (drop the statue's own base): crop by height
    let cut = 0.9 * s;
    let keep: Vec<[u32; 3]> = tmp.md.idx.chunks(3).map(|t| [t[0], t[1], t[2]]).filter(|t| t.iter().any(|&i| tmp.md.pos[i as usize][1] > cut)).collect();
    tmp.md.idx = keep.into_iter().flatten().collect();
    let fall = Quat::from_rotation_y(p.yaw + 0.5) * Quat::from_rotation_x(FRAC_PI_2 * 1.02);
    let lie = q + fx * (1.6 * s) + fz * (0.4 * s) + Y * (0.25 * s);
    append_turned(m, &tmp, fall, Vec3::new(0.0, cut, 0.0), lie);
    // a crack across the fallen body: a few loose chunks
    m.layer = p.layer();
    for k in 0..4 {
        let c = lie + rot * Vec3::new(srnd(p.seed, k) * 0.6, 0.05, 0.9 + srnd(p.seed, 10 + k) * 0.4) * s;
        m.bx(c, Vec3::new(0.14, 0.09, 0.11) * s, Quat::from_rotation_y(rnd(p.seed, 20 + k) * TAU), 0.03);
    }
}
