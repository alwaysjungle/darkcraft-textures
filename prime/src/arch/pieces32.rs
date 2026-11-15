//! Architecture piece generators, part 32: caves and neglect. Stalactites, stalagmites,
//! glowing crystal clusters, giant mushrooms, cobwebs in every corner of a room.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

const Y: Vec3 = Vec3::Y;

/// A knobbly tapering spike from `base` along `dir`: a few rings with a slight wobble.
fn spike(m: &mut Mb, base: Vec3, dir: Vec3, len: f32, r: f32, seed: u32) {
    let rings = 5;
    let prof: Vec<[f32; 2]> = (0..=rings)
        .map(|k| {
            let t = k as f32 / rings as f32;
            let wob = 1.0 + 0.12 * srnd(seed, k as u32);
            [r * (1.0 - t).powf(1.3) * wob + 0.002, len * t]
        })
        .collect();
    m.lathe(base, Quat::from_rotation_arc(Y, dir.normalize_or(Y)), &prof, 7);
}

/// Stalactites: a cluster of dripping stone spikes hanging from a cave or crypt ceiling, the
/// longest in the middle. Click a ceiling.
pub fn stalactites(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let room = (p.h - 1.8).max(0.6);
    m.layer = p.layer();
    let n = 7 + (p.seed % 6) as usize;
    for k in 0..n {
        let a = rnd(p.seed, k as u32) * TAU;
        let rr = rnd(p.seed, 10 + k as u32).sqrt() * 1.1 * s;
        let c = q + Vec3::new(a.cos() * rr, 0.02, a.sin() * rr);
        let centre = 1.0 - rr / (1.2 * s);
        let len = ((0.3 + 1.3 * centre * (0.5 + 0.5 * rnd(p.seed, 20 + k as u32))) * s).min(room);
        let r = (0.06 + 0.12 * centre) * s;
        m.tone = 0.4 + 0.15 * rnd(p.seed, 30 + k as u32);
        let lean = Vec3::new(srnd(p.seed, 40 + k as u32), 0.0, srnd(p.seed, 50 + k as u32)) * 0.08;
        spike(m, c, -Y + lean, len, r, p.seed ^ k as u32);
        // a base lump where it meets the ceiling
        m.lathe(c + Y * 0.02, Quat::from_rotation_x(PI), &[[r * 1.8, 0.0], [r * 1.2, 0.06 * s], [0.0, 0.08 * s]], 7);
    }
    m.tone = 0.5;
}

/// Stalagmites: a cluster of stone spikes rising from a cave floor, one big column-like one,
/// smaller ones round it, flowstone at their feet.
pub fn stalagmites(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    let n = 5 + (p.seed % 5) as usize;
    for k in 0..n {
        let big = k == 0;
        let a = rnd(p.seed, k as u32) * TAU;
        let rr = if big { 0.0 } else { (0.5 + 0.8 * rnd(p.seed, 10 + k as u32)) * s };
        let c = q + Vec3::new(a.cos() * rr, -0.05, a.sin() * rr);
        let len = if big { (1.8 + 0.8 * rnd(p.seed, 3)) * s } else { (0.3 + 0.9 * rnd(p.seed, 20 + k as u32)) * s };
        let r = if big { 0.32 * s } else { (0.08 + 0.1 * rnd(p.seed, 30 + k as u32)) * s };
        m.tone = 0.4 + 0.15 * rnd(p.seed, 40 + k as u32);
        let lean = Vec3::new(srnd(p.seed, 50 + k as u32), 0.0, srnd(p.seed, 60 + k as u32)) * 0.07;
        spike(m, c, Y + lean, len, r, p.seed ^ (k as u32 + 7));
    }
    m.tone = 0.5;
    // flowstone: a low irregular mound round the cluster
    let prof: Vec<[f32; 2]> = (0..=6).map(|k| { let t = k as f32 / 6.0; [1.4 * s * (1.0 - t), 0.12 * s * (t * PI * 0.5).sin()] }).collect();
    m.lathe_s(q - Y * 0.02, Quat::from_rotation_y(rnd(p.seed, 99) * TAU), Vec3::new(1.0, 1.0, 0.75), &prof, 11, (0, 0.0));
}

/// Glowing crystals: a cluster of pale crystal prisms bursting out of the rock, lit from
/// inside; they light the cave around them.
pub fn glow_crystals(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = BASALT;
    for k in 0..5 {
        let a = rnd(p.seed, 100 + k) * TAU;
        let c = q + Vec3::new(a.cos(), 0.0, a.sin()) * (0.3 * s * rnd(p.seed, 110 + k));
        let sz = (0.2 + 0.15 * rnd(p.seed, 120 + k)) * s;
        m.bx(c + Y * (sz * 0.3), Vec3::new(sz, sz * 0.5, sz * 0.8), Quat::from_rotation_y(a) * Quat::from_rotation_z(srnd(p.seed, 130 + k) * 0.4), 0.05);
    }
    let lit = p.ruin < 0.7;
    // marble glows cold blue-white (voxel.wesl)
    m.layer = MARBLE;
    let n = 6 + (p.seed % 5) as usize;
    for k in 0..n {
        let a = rnd(p.seed, k as u32) * TAU;
        let tilt = (0.1 + 0.55 * rnd(p.seed, 10 + k as u32)) * if k == 0 { 0.2 } else { 1.0 };
        let dir = (Y + Vec3::new(a.cos(), 0.0, a.sin()) * tilt.sin() * 1.6).normalize();
        let len = if k == 0 { 1.4 * s } else { (0.35 + 0.8 * rnd(p.seed, 20 + k as u32)) * s };
        let r = len * 0.12;
        let base = q + Vec3::new(a.cos(), 0.0, a.sin()) * (0.12 * s) + Y * 0.05;
        m.glow = if lit { 1.2 + 1.8 * rnd(p.seed, 30 + k as u32) } else { 0.0 };
        m.tone = 0.6 + 0.3 * rnd(p.seed, 40 + k as u32);
        // a hexagonal prism with a pointed tip
        m.lathe(base, Quat::from_rotation_arc(Y, dir) * Quat::from_rotation_y(rnd(p.seed, 50 + k as u32)), &[[0.0, 0.0], [r, 0.02], [r, len * 0.78], [0.0, len]], 6);
    }
    m.glow = 0.0;
    m.tone = 0.5;
    if lit {
        m.tinted.push((q + Y * (0.9 * s), [0.45, 0.6, 1.0], 6000.0 * s));
    }
}

/// Giant mushrooms: a stand of pale-stemmed fungi from knee to twice head height, gilled caps,
/// the smallest ones glowing faintly.
pub fn giant_mushrooms(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let n = 3 + (p.seed % 5) as usize;
    let lit = p.ruin < 0.7;
    let mut glow_at: Option<Vec3> = None;
    for k in 0..n {
        let a = rnd(p.seed, k as u32) * TAU;
        let rr = if k == 0 { 0.0 } else { (0.6 + 1.2 * rnd(p.seed, 10 + k as u32)) * s };
        let base = q + Vec3::new(a.cos() * rr, 0.0, a.sin() * rr);
        let h = if k == 0 { 3.2 * s } else { (0.5 + 1.8 * rnd(p.seed, 20 + k as u32)) * s };
        let cr = h * (0.35 + 0.15 * rnd(p.seed, 30 + k as u32));
        let lean = Vec3::new(srnd(p.seed, 40 + k as u32), 0.0, srnd(p.seed, 50 + k as u32)) * 0.25;
        let top = base + (Y + lean).normalize() * h;
        // stem: a slightly bulbous base, curving up
        m.layer = PLASTER;
        m.tone = 0.72;
        let mid = base.lerp(top, 0.5) + lean * (h * 0.1);
        m.pipe(&[base + Y * 0.02, mid, top], cr * 0.13, 8);
        m.lathe(base, Quat::IDENTITY, &[[cr * 0.3, 0.0], [cr * 0.22, cr * 0.15], [0.0, cr * 0.25]], 8);
        // cap: dome with gills underneath
        let glowing = lit && h < 1.2 * s;
        // moss glows green (voxel.wesl)
        m.layer = if glowing { MOSSY } else { OAK };
        m.glow = if glowing { 1.5 } else { 0.0 };
        m.tone = 0.45 + 0.2 * rnd(p.seed, 60 + k as u32);
        let cap: Vec<[f32; 2]> = (0..=8).map(|j| { let t = j as f32 / 8.0 * PI * 0.5; [cr * t.cos(), cr * 0.55 * t.sin()] }).collect();
        let up = (Y + lean * 0.5).normalize();
        m.lathe(top - up * (cr * 0.05), Quat::from_rotation_arc(Y, up), &cap, 16);
        m.glow = 0.0;
        m.layer = BURLAP;
        m.ao = 0.45;
        m.lathe(top - up * (cr * 0.05), Quat::from_rotation_arc(Y, -up), &[[cr * 0.98, 0.0], [cr * 0.15, cr * 0.08], [0.0, cr * 0.09]], 16);
        m.ao = 1.0;
        if glowing && glow_at.is_none() {
            glow_at = Some(top);
        }
    }
    m.tone = 0.5;
    if let Some(g) = glow_at {
        m.tinted.push((g + Y * 0.3, [0.5, 1.0, 0.7], 1800.0 * s));
    }
}

/// Cobwebs: webs strung in every inside corner where the walls meet the ceiling, round the
/// whole room in one click (like a crown moulding); torn and trailing strands when ruined.
pub fn cobwebs(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 3 {
        return;
    }
    let s = p.scale;
    m.layer = PLASTER;
    m.tone = 0.85;
    let n = p.pts.len();
    let (first, last) = if p.closed { (0, n) } else { (1, n - 1) };
    for i in first..last {
        let c = p.pts[i];
        let prev = p.pts[(i + n - 1) % n];
        let next = p.pts[(i + 1) % n];
        let (d0, d1) = ((c - prev).normalize_or_zero(), (next - c).normalize_or_zero());
        if d0 == Vec3::ZERO || d1 == Vec3::ZERO || d0.dot(d1).abs() > 0.5 {
            continue;
        }
        // an inside corner: the turn keeps the room on the left of the run's direction... the
        // trace's out normals face the room, so the corner is inside when both walls run away
        // from the room centre side; webs only where the room side lies between the walls
        let o0 = Vec3::new(-d0.z, 0.0, d0.x);
        if o0.dot(d1) < 0.0 {
            continue;
        }
        if rnd(p.seed, i as u32) < 0.25 {
            continue;
        }
        let r = (0.45 + 0.4 * rnd(p.seed, 100 + i as u32)) * s;
        let a = c - d0 * r - Y * 0.01;
        let b = c + d1 * r - Y * 0.01;
        let d = c - Y * (r * 0.85);
        let hub = (a + b + d) / 3.0 + (d1 - d0) * (r * 0.12) - Y * (r * 0.05);
        let torn = p.ruin > 0.4 && rnd(p.seed, 200 + i as u32) < p.ruin;
        // radial threads from the hub to the frame edges
        let edges = [(a, b), (b, d), (d, a)];
        let mut spokes: Vec<Vec3> = Vec::new();
        for (e0, e1) in edges {
            for k in 0..3 {
                spokes.push(e0.lerp(e1, (k as f32 + 0.5) / 3.0));
            }
        }
        for sp in &spokes {
            m.tube(hub, *sp, 0.0035 * s, 3);
        }
        for (e0, e1) in edges {
            m.tube(e0, e1, 0.0035 * s, 3);
        }
        // spiral rings between the spokes, sagging a little
        for ring in 1..4 {
            let t = ring as f32 / 4.0;
            let ns = spokes.len();
            for k in 0..ns {
                if torn && (k + ring) % 3 == 0 {
                    continue;
                }
                let p0 = hub.lerp(spokes[k], t) - Y * (0.01 * s);
                let p1 = hub.lerp(spokes[(k + 1) % ns], t) - Y * (0.01 * s);
                m.tube(p0, p1, 0.003 * s, 3);
            }
        }
        if torn {
            // trailing strands
            for k in 0..3 {
                let top = hub.lerp(spokes[k * 3], 0.6);
                m.tube(top, top - Y * ((0.2 + 0.5 * rnd(p.seed, 300 + (i * 3 + k) as u32)) * s), 0.003 * s, 3);
            }
        }
    }
    m.tone = 0.5;
}
