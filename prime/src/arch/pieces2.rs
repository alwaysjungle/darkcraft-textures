//! Architecture piece generators, part 2: columns and supports, openings (arches, door and
//! window surrounds, tracery, doors, bars, portcullis, shutters), ornament (pinnacles,
//! finials, statues, urns, obelisks, crosses, gravestones, shrines), fire and light (lamp
//! posts, braziers, sconces, candles, chandeliers, lanterns, cages, chains), ground dressing
//! (flagstones, curbs, bollards) and ruin dressing (masonry piles, broken arches, rubble).

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

fn octagon(r: f32) -> Vec<Vec2> {
    (0..8).map(|k| { let a = (k as f32 + 0.5) / 8.0 * TAU; Vec2::new(a.cos() * r, a.sin() * r) }).collect()
}

fn ngon_prism(m: &mut Mb, c: Vec3, r: f32, y0: f32, y1: f32) {
    m.prism(&octagon(r), c, Vec3::X, Vec3::Z, Y, y0, y1);
}

fn flame(m: &mut Mb, at: Vec3, h: f32, glow: f32) {
    let (l, g) = (m.layer, m.glow);
    m.layer = PLASTER;
    m.glow = glow;
    m.lathe(at, Quat::IDENTITY, &[[0.0, 0.0], [h * 0.2, h * 0.18], [h * 0.22, h * 0.38], [h * 0.12, h * 0.7], [0.0, h]], 6);
    m.layer = l;
    m.glow = g;
}

/// A fire as tongues of flame: tall thin licks leaning with the draught, bright and yellow
/// at the core, dimmer and orange towards the edge.
pub fn fire_tongues(m: &mut Mb, seed: u32, at: Vec3, r: f32, h: f32) {
    let (l, g) = (m.layer, m.glow);
    m.layer = PLASTER;
    for k in 0..8u32 {
        let a = rnd(seed, 300 + k) * TAU;
        let d = rnd(seed, 310 + k).sqrt() * r;
        let edge = (d / r.max(1e-3)).min(1.0);
        let hh = h * (1.0 - 0.5 * edge) * (0.55 + 0.45 * rnd(seed, 320 + k));
        let w = (0.16 + 0.1 * rnd(seed, 330 + k)) * hh;
        let tilt = Quat::from_euler(EulerRot::XYZ, srnd(seed, 340 + k) * 0.3, 0.0, srnd(seed, 350 + k) * 0.3);
        m.glow = 5.5 - 3.2 * edge;
        let base = at + Vec3::new(a.cos() * d, 0.0, a.sin() * d);
        m.lathe(base, tilt, &[[0.0, 0.0], [w, hh * 0.15], [w * 0.95, hh * 0.35], [w * 0.5, hh * 0.65], [w * 0.15, hh * 0.9], [0.0, hh]], 6);
    }
    m.layer = l;
    m.glow = g;
}

fn candle(m: &mut Mb, at: Vec3, h: f32, r: f32) {
    let l = m.layer;
    m.layer = PLASTER;
    m.tone = 0.8;
    m.lathe(at, Quat::IDENTITY, &[[r * 1.4, 0.0], [r * 1.2, 0.01], [r, 0.02], [r, h], [r * 0.6, h + 0.005], [0.0, h + 0.006]], 8);
    m.tone = 0.5;
    flame(m, at + Y * (h + 0.006), 0.05 + r * 0.6, 3.6);
    m.layer = l;
}

// ---------------------------------------------------------------- columns & supports

/// Classical column: plinth, torus-scotia base, fluted shaft with entasis, Doric capital.
pub fn column(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let h = p.h.max(1.6);
    let rot = Quat::from_rotation_y(p.yaw);
    let r = 0.3 * p.scale;
    m.layer = p.layer();
    m.bx(q + Y * 0.08, Vec3::new(r * 1.45, 0.08, r * 1.45), rot, 0.02);
    m.lathe(q + Y * 0.16, Quat::IDENTITY, &[[r * 1.32, 0.0], [r * 1.36, 0.04], [r * 1.3, 0.09], [r * 1.12, 0.11], [r * 1.08, 0.15], [r * 1.16, 0.18], [r * 1.12, 0.22], [r * 1.02, 0.24], [r, 0.26]], 24);
    let (s0, s1) = (0.42, h - 0.62);
    let l = s1 - s0;
    m.lathe_s(q + Y * s0, Quat::IDENTITY, Vec3::ONE, &[[r, 0.0], [r * 1.015, l * 0.22], [r, l * 0.45], [r * 0.95, l * 0.72], [r * 0.88, l]], 80, (20, 0.07));
    m.lathe(q + Y * s1, Quat::IDENTITY, &[[r * 0.88, 0.0], [r * 0.95, 0.03], [r * 0.9, 0.06], [r * 0.9, 0.12], [r, 0.16], [r * 1.25, 0.32], [r * 1.3, 0.36]], 24);
    m.bx(q + Y * (h - 0.13), Vec3::new(r * 1.45, 0.13, r * 1.45), rot, 0.02);
}

/// Gothic compound pier: octagonal core ringed by eight shafts, moulded base and capital.
pub fn cluster_pillar(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let h = p.h.max(1.6);
    let s = p.scale;
    m.layer = p.layer();
    ngon_prism(m, q, 0.5 * s, 0.0, 0.32);
    ngon_prism(m, q, 0.44 * s, 0.32, 0.44);
    ngon_prism(m, q, 0.3 * s, 0.44, h - 0.5);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let c = q + Vec3::new(a.cos(), 0.0, a.sin()) * (0.32 * s);
        m.lathe(c + Y * 0.44, Quat::IDENTITY, &[[0.1 * s, 0.0], [0.075 * s, 0.06], [0.075 * s, h - 1.02], [0.1 * s, h - 0.96]], 8);
    }
    ngon_prism(m, q, 0.42 * s, h - 0.52, h - 0.38);
    ngon_prism(m, q, 0.5 * s, h - 0.38, h - 0.2);
    ngon_prism(m, q, 0.56 * s, h - 0.2, h);
}

/// Square pier with chamfered arrises, base and impost blocks.
pub fn square_pier(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let h = p.h.max(1.6);
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * 0.2, Vec3::new(0.48, 0.2, 0.48) * s, rot, 0.03);
    m.bx(q + Y * (h * 0.5), Vec3::new(0.38 * s, h * 0.5 - 0.3, 0.38 * s), rot, 0.07 * s);
    m.bx(q + Y * (h - 0.18), Vec3::new(0.48, 0.12, 0.48) * s, rot, 0.03);
    m.bx(q + Y * (h - 0.04), Vec3::new(0.52, 0.04, 0.52) * s, rot, 0.01);
}

/// Broken column: base and a snapped shaft with a jagged top, drums and chips fallen beside.
pub fn broken_column(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let r = 0.3 * p.scale;
    m.layer = p.layer();
    let rot = Quat::from_rotation_y(p.yaw);
    m.bx(q + Y * 0.08, Vec3::new(r * 1.45, 0.08, r * 1.45), rot, 0.02);
    m.lathe(q + Y * 0.16, Quat::IDENTITY, &[[r * 1.32, 0.0], [r * 1.36, 0.04], [r * 1.3, 0.09], [r * 1.12, 0.11], [r * 1.08, 0.15], [r * 1.16, 0.18], [r * 1.02, 0.24], [r, 0.26]], 24);
    let cut = 0.7 + 1.9 * rnd(p.seed, 1);
    m.lathe_s(q + Y * 0.42, Quat::IDENTITY, Vec3::ONE, &[[r, 0.0], [r * 1.01, cut - 0.42 - 0.15]], 80, (20, 0.07));
    // jagged crown
    let seg = 20;
    let top = q + Y * (cut - 0.15);
    let ring: Vec<Vec3> = (0..seg)
        .map(|k| {
            let a = k as f32 / seg as f32 * TAU;
            let j = 0.04 + 0.22 * rnd(p.seed, 10 + k as u32) * rnd(p.seed, 40 + k as u32 / 3);
            top + Vec3::new(a.cos() * r * 0.97, j, a.sin() * r * 0.97)
        })
        .collect();
    for k in 0..seg {
        let a0 = k as f32 / seg as f32 * TAU;
        let a1 = (k + 1) as f32 / seg as f32 * TAU;
        let b0 = top + Vec3::new(a0.cos() * r, 0.0, a0.sin() * r);
        let b1 = top + Vec3::new(a1.cos() * r, 0.0, a1.sin() * r);
        let n = Vec3::new((a0 + a1).cos() * 0.5, 0.0, (a0 + a1).sin() * 0.5).normalize_or(Vec3::X);
        m.poly(&[b0, b1, ring[(k + 1) % seg], ring[k]], n);
    }
    m.fan(top + Y * 0.06, &ring, Y, true);
    // fallen drums
    let nd = 1 + (rnd(p.seed, 2) * 2.5) as usize;
    for d in 0..nd {
        let ang = rnd(p.seed, 20 + d as u32) * TAU;
        let dist = 0.9 + 1.2 * rnd(p.seed, 30 + d as u32);
        let len = 0.55 + 0.4 * rnd(p.seed, 50 + d as u32);
        let c = q + Vec3::new(ang.cos(), 0.0, ang.sin()) * dist + Y * (r * 0.92);
        let lie = Quat::from_rotation_y(rnd(p.seed, 60 + d as u32) * TAU) * Quat::from_rotation_z(FRAC_PI_2);
        m.tone = 0.42 + 0.12 * rnd(p.seed, 70 + d as u32);
        m.lathe_s(c - lie * (Y * (len * 0.5)), lie, Vec3::ONE, &[[r, 0.0], [r, len]], 40, (20, 0.07));
    }
    for k in 0..10 {
        let ang = rnd(p.seed, 100 + k) * TAU;
        let dist = 0.5 + 1.6 * rnd(p.seed, 120 + k);
        let c = q + Vec3::new(ang.cos(), 0.0, ang.sin()) * dist + Y * 0.04;
        let sz = 0.05 + 0.1 * rnd(p.seed, 140 + k);
        m.bx(c, Vec3::new(sz, sz * 0.6, sz * 0.8), Quat::from_euler(EulerRot::YXZ, rnd(p.seed, 160 + k) * TAU, srnd(p.seed, 180 + k) * 0.5, 0.0), 0.01);
    }
    m.tone = 0.5;
}

/// Flat pilaster on a wall face, floor to top, with base and capital.
pub fn pilaster(p: &Piece, m: &mut Mb) {
    let (b, t) = (p.pts[0], p.pts[1]);
    let n = p.nrm;
    let rot = yaw_to(n);
    let h = t.y - b.y;
    m.layer = p.layer();
    let w = 0.26 * p.scale;
    m.bx(b + n * 0.08 + Y * 0.14, Vec3::new(w + 0.07, 0.14, 0.08), rot, 0.02);
    m.bx(b + n * 0.07 + Y * 0.33, Vec3::new(w + 0.04, 0.05, 0.07), rot, 0.03);
    m.bx(b + n * 0.06 + Y * (h * 0.5 + 0.1), Vec3::new(w, h * 0.5 - 0.42, 0.06), rot, 0.015);
    m.bx(b + n * 0.07 + Y * (h - 0.33), Vec3::new(w + 0.03, 0.05, 0.07), rot, 0.02);
    m.bx(b + n * 0.09 + Y * (h - 0.16), Vec3::new(w + 0.08, 0.12, 0.09), rot, 0.02);
}

/// Stepped buttress against an outer wall: three stages with sloped weatherings.
pub fn buttress(p: &Piece, m: &mut Mb) {
    let (b, t) = (p.pts[0], p.pts[1]);
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let h = (t.y - b.y).max(2.0);
    m.layer = p.layer();
    let s = p.scale;
    let stages = [(0.0f32, 0.42f32, 1.25f32, 0.48f32), (0.42, 0.72, 0.9, 0.42), (0.72, 0.95, 0.55, 0.36)];
    for (k, (f0, f1, d, w)) in stages.iter().enumerate() {
        let (y0, y1) = (b.y + h * f0, b.y + h * f1);
        let (d, w) = (d * s, w * s);
        let base = Vec3::new(b.x, 0.0, b.z);
        let q = |o: f32, y: f32, x: f32| base + n * o + Y * y + u * x;
        m.tone = 0.45 + 0.05 * k as f32;
        m.hexa([q(-0.1, y0 - 0.3, -w), q(d, y0 - 0.3, -w), q(d, y0 - 0.3, w), q(-0.1, y0 - 0.3, w), q(-0.1, y1, -w), q(d, y1, -w), q(d, y1, w), q(-0.1, y1, w)]);
        // weathering: slope back to the next stage
        let nd = if k + 1 < stages.len() { stages[k + 1].2 * s } else { 0.0 };
        let sl = 0.35 * (d - nd).max(0.2);
        m.hexa([q(-0.1, y1, -w), q(d, y1, -w), q(d, y1, w), q(-0.1, y1, w), q(-0.1, y1 + sl, -w), q(nd.max(0.02), y1 + sl, -w), q(nd.max(0.02), y1 + sl, w), q(-0.1, y1 + sl, w)]);
    }
    m.tone = 0.5;
}

/// Quarter-round stone corbel bracket under a beam or balcony.
pub fn corbel(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    m.layer = p.layer();
    let s = p.scale;
    let mut prof = vec![Vec2::new(0.0, 0.0), Vec2::new(0.45 * s, 0.0), Vec2::new(0.45 * s, -0.08 * s)];
    for k in 1..8 {
        let a = k as f32 / 8.0 * FRAC_PI_2;
        prof.push(Vec2::new((0.05 + 0.4 * a.cos()) * s, (-0.08 - 0.4 * a.sin()) * s));
    }
    prof.push(Vec2::new(0.0, -0.5 * s));
    m.prism(&prof, q, n, Y, u, -0.16 * s, 0.16 * s);
    m.bx(q + n * (0.24 * s) + Y * (0.04 * s), Vec3::new(0.2, 0.04, 0.26) * s, yaw_to(n), 0.01);
}

// ---------------------------------------------------------------- openings

/// (lower corner on the face, along-wall axis, face normal, width, height, wall thickness)
pub(super) fn op_frame(p: &Piece) -> (Vec3, Vec3, Vec3, f32, f32, f32) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let wid = (hi - lo).dot(u).max(0.3);
    (lo, u, p.nrm, wid, (hi.y - lo.y).max(0.3), p.w.max(0.25))
}

/// Arch inside a rectangular voxel opening: the spandrels are filled through the wall so the
/// opening itself becomes arched; dressed voussoirs, keystone, jamb stones and a hood
/// mould with label stops on the face. `tracery` adds a mullion, two lancets and an oculus.
pub fn arch_surround(p: &Piece, m: &mut Mb, pointed_arch: bool, tracery: bool) {
    let (lo, u, n, wid, hgt, t) = op_frame(p);
    let shape: fn(f32) -> f32 = if pointed_arch { pointed } else { round };
    let rise = if pointed_arch { (wid * 0.75).min(hgt * 0.55) } else { (wid * 0.5).min(hgt * 0.5) };
    let ys = hgt - rise;
    let at = |x: f32, y: f32, z: f32| lo + u * x + Y * y + n * z;
    let k = 27;
    let curve: Vec<Vec2> = (0..=k).map(|i| { let tt = i as f32 / k as f32; Vec2::new(tt * wid, ys + rise * shape(tt)) }).collect();
    m.layer = p.layer();
    for i in 0..k {
        let (c0, c1) = (curve[i], curve[i + 1]);
        m.poly(&[at(c0.x, c0.y, 0.0), at(c1.x, c1.y, 0.0), at(c1.x, hgt, 0.0), at(c0.x, hgt, 0.0)], n);
        m.poly(&[at(c0.x, c0.y, -t), at(c1.x, c1.y, -t), at(c1.x, hgt, -t), at(c0.x, hgt, -t)], -n);
        let d = c1 - c0;
        let mut nn = Vec2::new(d.y, -d.x).normalize_or(Vec2::NEG_Y);
        if nn.y > 0.0 {
            nn = -nn;
        }
        m.poly(&[at(c0.x, c0.y, 0.0), at(c1.x, c1.y, 0.0), at(c1.x, c1.y, -t), at(c0.x, c0.y, -t)], u * nn.x + Y * nn.y);
    }
    let out_n = |a: Vec2, b: Vec2| -> Vec2 {
        let d = b - a;
        let mut nn = Vec2::new(-d.y, d.x).normalize_or(Vec2::Y);
        if nn.y < 0.0 {
            nn = -nn;
        }
        nn
    };
    // voussoirs (nine, keystone in the middle)
    let vw = (0.22 + wid * 0.06).min(0.42);
    let per = k / 9;
    for j in 0..9 {
        let (s0, s1) = (j * per, (j + 1) * per);
        let key = j == 4;
        let (n0, n1) = (out_n(curve[s0], curve[s0 + 1]), out_n(curve[s1 - 1], curve[s1]));
        let ww = if key { vw * 1.3 } else { vw };
        let i0 = curve[s0].lerp(curve[s1], 0.02);
        let i1 = curve[s0].lerp(curve[s1], 0.98);
        let poly = [i0, i1, i1 + n1 * ww, i0 + n0 * ww];
        m.tone = 0.42 + 0.14 * rnd(p.seed, j as u32);
        m.prism(&poly, lo, u, Y, n, -0.02, if key { 0.09 } else { 0.05 });
    }
    // jamb stones up to the springing
    let nj = ((ys / 0.36).floor() as usize).max(1);
    let jh = ys / nj as f32;
    for side in [0.0f32, 1.0] {
        for j in 0..nj {
            let wj = if j % 2 == 0 { 0.32 } else { 0.22 };
            let x = if side < 0.5 { -wj * 0.5 } else { wid + wj * 0.5 };
            m.tone = 0.42 + 0.14 * rnd(p.seed, 20 + j as u32 + side as u32 * 50);
            let c = at(x, jh * (j as f32 + 0.5), 0.015);
            m.bx(c, Vec3::new(wj * 0.5 - 0.006, jh * 0.5 - 0.008, 0.05), yaw_to(n), 0.015);
        }
    }
    m.tone = 0.5;
    // hood mould with label stops
    let ho = vw + 0.07;
    let mut hp: Vec<Vec3> = Vec::new();
    let mut hf: Vec<(Vec3, Vec3)> = Vec::new();
    let first = curve[0] + Vec2::new(-ho, 0.0);
    hp.push(at(first.x, first.y - 0.28, 0.0));
    hf.push((n, -u));
    for i in 0..=k {
        let nn = if i == 0 {
            out_n(curve[0], curve[1])
        } else if i == k {
            out_n(curve[k - 1], curve[k])
        } else {
            (out_n(curve[i - 1], curve[i]) + out_n(curve[i], curve[i + 1])).normalize()
        };
        let c = curve[i] + nn * ho;
        hp.push(at(c.x, c.y, 0.0));
        hf.push((n, u * nn.x + Y * nn.y));
    }
    let last = curve[k] + Vec2::new(ho, 0.0);
    hp.push(at(last.x, last.y - 0.28, 0.0));
    hf.push((n, u));
    m.sweep_f(&hp, &hf, &[[-0.01, 0.0], [0.06, 0.0], [0.09, 0.03], [0.09, 0.07], [0.05, 0.1], [-0.01, 0.1]], false, true, true, false);
    for e in [hp[0], hp[hp.len() - 1]] {
        m.bx(e - Y * 0.06 + n * 0.05, Vec3::new(0.07, 0.07, 0.06), yaw_to(n), 0.015);
    }
    if tracery {
        let zc = -t * 0.5;
        let half = wid * 0.5;
        m.bx(at(half, ys * 0.5 + 0.1, zc), Vec3::new(0.065, ys * 0.5 + 0.1, t * 0.3), yaw_to(n), 0.025);
        let sr = (half * 0.75).min(rise * 0.6);
        for side in [0.0f32, 1.0] {
            let x0 = side * half;
            let pts: Vec<Vec3> = (0..=16).map(|i| { let tt = i as f32 / 16.0; at(x0 + tt * half, ys + 0.2 + sr * pointed(tt), zc) }).collect();
            m.pipe(&pts, 0.05, 6);
        }
        let ro = (wid * 0.17).min(rise * 0.26);
        let oc = at(half, ys + 0.2 + sr + (rise - sr - 0.2) * 0.5, zc);
        m.torus(oc, Quat::from_rotation_arc(Y, n), ro, 0.045, 0.0, TAU, 20, 6);
        // quatrefoil cusps inside the oculus
        for q in 0..4 {
            let a = q as f32 * FRAC_PI_2 + PI * 0.25;
            let dir = u * a.cos() + Y * a.sin();
            m.torus(oc + dir * (ro * 0.45), Quat::from_rotation_arc(Y, n), ro * 0.42, 0.025, 0.0, TAU, 12, 4);
        }
        // sill
        m.bx(at(half, -0.04, 0.06), Vec3::new(half + 0.15, 0.05, 0.1), yaw_to(n), 0.02);
    }
}

/// Rectangular stone door surround: plinth blocks, jambs, lintel with keystone, cornice, step.
pub fn door_surround(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, t) = op_frame(p);
    let at = |x: f32, y: f32, z: f32| lo + u * x + Y * y + n * z;
    let rot = yaw_to(n);
    m.layer = p.layer();
    for x in [-0.12f32, wid + 0.12] {
        m.bx(at(x, 0.16, 0.06), Vec3::new(0.15, 0.16, 0.07), rot, 0.02);
        m.bx(at(x, hgt * 0.5 + 0.1, 0.04), Vec3::new(0.12, hgt * 0.5 - 0.1, 0.05), rot, 0.015);
    }
    m.bx(at(wid * 0.5, hgt + 0.13, 0.05), Vec3::new(wid * 0.5 + 0.24, 0.13, 0.06), rot, 0.02);
    m.prism(&[Vec2::new(-0.1, -0.02), Vec2::new(0.1, -0.02), Vec2::new(0.14, 0.34), Vec2::new(-0.14, 0.34)], at(wid * 0.5, hgt - 0.06, 0.0), u, Y, n, -0.02, 0.12);
    let a = at(-0.4, hgt + 0.26, 0.0);
    let b = at(wid + 0.4, hgt + 0.26, 0.0);
    m.sweep(&[a, b], &[n], &[[0.0, 0.0], [0.1, 0.0], [0.14, 0.04], [0.16, 0.08], [0.16, 0.13], [0.0, 0.16]], false, false, true);
    let _ = t;
    m.bx(at(wid * 0.5, 0.05, 0.12), Vec3::new(wid * 0.5 + 0.18, 0.05, 0.16), rot, 0.02);
}

/// Window frame: projecting sill, lintel, jamb strips, stone mullion and transom when wide or
/// tall enough.
pub fn window_frame(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, t) = op_frame(p);
    let at = |x: f32, y: f32, z: f32| lo + u * x + Y * y + n * z;
    let rot = yaw_to(n);
    m.layer = p.layer();
    m.prism(&[Vec2::new(-t, 0.0), Vec2::new(0.13, 0.0), Vec2::new(0.13, 0.05), Vec2::new(-t, 0.1)], at(-0.14, -0.1, 0.0), n, Y, u, 0.0, wid + 0.28);
    m.bx(at(wid * 0.5, hgt + 0.11, 0.035), Vec3::new(wid * 0.5 + 0.16, 0.11, 0.045), rot, 0.02);
    for x in [-0.07f32, wid + 0.07] {
        m.bx(at(x, hgt * 0.5, 0.03), Vec3::new(0.08, hgt * 0.5, 0.04), rot, 0.015);
    }
    if wid >= 0.9 {
        m.bx(at(wid * 0.5, hgt * 0.5, -t * 0.5), Vec3::new(0.06, hgt * 0.5, t * 0.35), rot, 0.025);
    }
    if hgt >= 1.3 {
        m.bx(at(wid * 0.5, hgt * 0.62, -t * 0.5), Vec3::new(wid * 0.5, 0.055, t * 0.35), rot, 0.025);
    }
}

/// Iron bars across an opening (prison windows, grates).
pub fn bars(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, t) = op_frame(p);
    let at = |x: f32, y: f32| lo + u * x + Y * y - n * (t * 0.5);
    m.layer = p.layer();
    let nb = ((wid / 0.13).round() as usize).max(2);
    for k in 1..nb {
        let x = wid * k as f32 / nb as f32;
        if rnd(p.seed, k as u32) < p.ruin * 0.3 {
            m.tube(at(x, 0.0), at(x, hgt * (0.2 + 0.3 * rnd(p.seed, 9 + k as u32))), 0.016, 6);
            continue;
        }
        let bend = n * (srnd(p.seed, 20 + k as u32) * p.ruin * 0.15);
        m.pipe(&[at(x, -0.05), at(x, hgt * 0.5) + bend, at(x, hgt + 0.05)], 0.016, 6);
    }
    for y in [hgt * 0.3, hgt * 0.75] {
        m.beam(at(-0.05, y), at(wid + 0.05, y), 0.03, 0.05, 0.004);
    }
}

/// Planked door with iron straps, studs and a ring pull; hangs ajar when ruined.
pub fn door(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, t) = op_frame(p);
    let z = -(t * 0.5).min(0.3);
    let ajar = if p.ruin > 0.3 { p.ruin * 1.3 } else { 0.0 };
    let hinge = lo + n * z;
    let sw = Quat::from_rotation_y(ajar);
    let uu = sw * u;
    let nn = sw * n;
    let at = |x: f32, y: f32, zz: f32| hinge + uu * x + Y * y + nn * zz;
    let rot = yaw_to(nn);
    let np = ((wid / 0.18).round() as usize).max(2);
    let pw = wid / np as f32;
    m.layer = p.layer();
    for k in 0..np {
        if rnd(p.seed, k as u32) < p.ruin * 0.25 {
            continue;
        }
        m.tone = 0.35 + 0.25 * rnd(p.seed, 10 + k as u32);
        let hk = hgt - 0.01 - if p.ruin > 0.5 { rnd(p.seed, 20 + k as u32) * 0.4 } else { 0.0 };
        m.bx(at(pw * (k as f32 + 0.5), hk * 0.5, 0.0), Vec3::new(pw * 0.5 - 0.004, hk * 0.5, 0.03), rot, 0.006);
    }
    m.tone = 0.5;
    m.layer = IRON;
    for y in [0.32f32, hgt - 0.38, hgt * 0.5] {
        m.bx(at(wid * 0.42, y, 0.036), Vec3::new(wid * 0.42, 0.045, 0.008), rot, 0.003);
        m.lathe(at(wid * 0.84, y, 0.036), Quat::from_rotation_arc(Y, nn), &[[0.05, 0.0], [0.05, 0.008], [0.0, 0.016]], 8);
        // the strap ends in a split scroll, curling up and down
        let ring = Quat::from_rotation_arc(Y, nn);
        for e in [-1.0f32, 1.0] {
            m.torus(at(wid * 0.8, y + e * 0.07, 0.04), ring * Quat::from_rotation_y(if e > 0.0 { 0.0 } else { PI }), 0.06, 0.012, 0.0, PI * 1.3, 10, 3);
        }
        for k in 0..((wid / 0.2) as usize) {
            m.lathe(at(0.1 + k as f32 * 0.2, y, 0.04), Quat::from_rotation_arc(Y, nn), &[[0.012, 0.0], [0.009, 0.01], [0.0, 0.014]], 5);
        }
    }
    m.torus(at(wid * 0.82, hgt * 0.47, 0.06), Quat::from_rotation_arc(Y, uu), 0.06, 0.008, 0.0, TAU, 12, 4);
}

/// Iron (and oak) portcullis filling an opening, spiked foot.
pub fn portcullis(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, t) = op_frame(p);
    let z = -t * 0.5;
    let at = |x: f32, y: f32| lo + u * x + Y * y + n * z;
    m.layer = p.layer();
    let nv = ((wid / 0.22).round() as usize).max(2);
    for k in 0..=nv {
        let x = wid * k as f32 / nv as f32;
        let bend = n * (srnd(p.seed, k as u32) * p.ruin * 0.2);
        m.beam(at(x, 0.12), at(x, hgt + 0.3) + bend, 0.06, 0.06, 0.008);
        m.frustum(at(x, 0.12), Quat::from_rotation_x(PI) * yaw_to(n), Vec2::splat(0.035), Vec2::splat(0.004), 0.16);
    }
    let nh = ((hgt / 0.3).round() as usize).max(2);
    for k in 1..=nh {
        let y = hgt * k as f32 / (nh + 1) as f32 + 0.12;
        m.beam(at(-0.04, y), at(wid + 0.04, y), 0.05, 0.05, 0.006);
    }
}

/// Wooden shutters thrown open against the wall on either side of a window.
pub fn shutters(p: &Piece, m: &mut Mb) {
    let (lo, u, n, wid, hgt, _t) = op_frame(p);
    m.layer = p.layer();
    for (side, x) in [(-1.0f32, 0.0f32), (1.0, wid)] {
        let ang = side * (1.7 + 0.25 * srnd(p.seed, side as u32 + 2) + p.ruin * 0.6 * rnd(p.seed, 7 + side as u32));
        // swing out of the window, toward the face it looks out of (the sign alone folded
        // both leaves back into the wall)
        let r0 = Quat::from_rotation_y(ang);
        let r = if (r0 * (u * -side)).dot(n) >= 0.0 { r0 } else { r0.inverse() };
        let leaf = wid * 0.5;
        let hinge = lo + u * x + n * 0.03;
        let dir = r * (u * -side);
        let nb = 3;
        for k in 0..nb {
            let c = hinge + dir * (leaf * (k as f32 + 0.5) / nb as f32) + Y * (hgt * 0.5);
            m.tone = 0.35 + 0.2 * rnd(p.seed, 30 + k + side as u32 * 5);
            m.bx(c, Vec3::new(leaf / nb as f32 * 0.5 - 0.004, hgt * 0.5, 0.02), yaw_to(r * n), 0.004);
        }
        for y in [0.2f32, hgt - 0.2] {
            m.beam(hinge + Y * y, hinge + dir * leaf + Y * y + r * n * 0.025, 0.04, 0.08, 0.01);
        }
    }
    m.tone = 0.5;
}

// ---------------------------------------------------------------- ornament

/// Gothic pinnacle: gableted base, crocketed spire, cross-leaf finial.
pub fn pinnacle(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let rot = Quat::from_rotation_y(p.yaw);
    m.layer = p.layer();
    m.bx(q + Y * (0.45 * s), Vec3::new(0.28, 0.45, 0.28) * s, rot, 0.02);
    for k in 0..4 {
        let r = rot * Quat::from_rotation_y(k as f32 * FRAC_PI_2);
        let f = r * Vec3::Z;
        let side = r * Vec3::X;
        let base = q + Y * (0.9 * s) + f * (0.28 * s);
        m.prism(&[Vec2::new(-0.26 * s, 0.0), Vec2::new(0.26 * s, 0.0), Vec2::new(0.0, 0.32 * s)], base, side, Y, f, -0.06 * s, 0.03 * s);
    }
    let sh = 1.7 * s;
    let sb = q + Y * (0.9 * s);
    m.frustum(sb, rot, Vec2::splat(0.25 * s), Vec2::splat(0.02 * s), sh);
    let n = 5;
    for k in 1..=n {
        let f = k as f32 / (n + 1) as f32;
        let half = 0.25 * s * (1.0 - f) + 0.02 * s * f;
        for c in 0..4 {
            let r = rot * Quat::from_rotation_y(c as f32 * FRAC_PI_2 + PI * 0.25);
            let out = r * Vec3::Z;
            let pos = sb + Y * (sh * f) + out * (half * 1.414 + 0.03 * s);
            // crocket: a curled leaf (tapered stalk ending in a knob) climbing the edge
            m.frustum(pos - out * (0.02 * s), r * Quat::from_rotation_x(0.9), Vec2::splat(0.03 * s), Vec2::splat(0.012 * s), 0.09 * s);
            m.lathe(pos + out * (0.05 * s) + Y * (0.04 * s), Quat::IDENTITY, &[[0.0, -0.025 * s], [0.025 * s, 0.0], [0.0, 0.03 * s]], 6);
        }
    }
    let top = sb + Y * sh;
    for c in 0..4 {
        let r = rot * Quat::from_rotation_y(c as f32 * FRAC_PI_2);
        m.bx(top + r * Vec3::new(0.0, 0.08, 0.07) * s, Vec3::new(0.025, 0.06, 0.06) * s, r * Quat::from_rotation_x(-0.5), 0.01);
    }
    m.lathe(top + Y * (0.08 * s), Quat::IDENTITY, &[[0.04 * s, 0.0], [0.06 * s, 0.05 * s], [0.04 * s, 0.1 * s], [0.0, 0.2 * s]], 8);
}

/// Small finial for gables, posts and parapet corners.
pub fn finial(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.06 * s), Vec3::new(0.14, 0.06, 0.14) * s, Quat::from_rotation_y(p.yaw), 0.01);
    let prof: Vec<[f32; 2]> = [[0.08, 0.0], [0.1, 0.03], [0.06, 0.08], [0.07, 0.12], [0.14, 0.22], [0.15, 0.3], [0.1, 0.38], [0.05, 0.42], [0.06, 0.45], [0.03, 0.5], [0.0, 0.62]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
    m.lathe(q + Y * (0.12 * s), Quat::IDENTITY, &prof, 12);
}

/// Hooded figure on a plinth, hands folded on a sword held point-down.
pub fn statue(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.1 * s), Vec3::new(0.56, 0.1, 0.56) * s, rot, 0.02);
    m.bx(q + Y * (0.5 * s), Vec3::new(0.45, 0.3, 0.45) * s, rot, 0.02);
    m.bx(q + Y * (0.85 * s), Vec3::new(0.52, 0.06, 0.52) * s, rot, 0.02);
    let base = q + Y * (0.91 * s);
    let headless = rnd(p.seed, 1) < p.ruin * 0.6;
    let robe: [[f32; 2]; 10] = [[0.42, 0.0], [0.4, 0.08], [0.33, 0.5], [0.27, 0.95], [0.25, 1.15], [0.29, 1.4], [0.31, 1.52], [0.24, 1.62], [0.12, 1.68], [0.0, 1.7]];
    // robe with deep vertical folds (fluted lathe)
    m.lathe_s(base, rot, Vec3::new(1.15, 1.0, 0.8) * s, &robe, 48, (12, 0.09));
    if !headless {
        let hood: [[f32; 2]; 7] = [[0.0, 0.0], [0.12, 0.03], [0.17, 0.12], [0.18, 0.22], [0.14, 0.32], [0.06, 0.37], [0.0, 0.38]];
        m.lathe_s(base + rot * (Vec3::new(0.0, 1.56, 0.04) * s), rot * Quat::from_rotation_x(0.22), Vec3::new(1.0, 1.0, 1.12) * s, &hood, 14, (0, 0.0));
        m.ao = 0.12;
        m.lathe_s(base + rot * (Vec3::new(0.0, 1.69, 0.155) * s), rot * Quat::from_rotation_x(FRAC_PI_2 + 0.22), Vec3::splat(s), &[[0.0, 0.0], [0.085, 0.0], [0.075, 0.03], [0.0, 0.035]], 10, (0, 0.0));
        m.ao = 1.0;
    }
    for sx in [-1.0f32, 1.0] {
        let sh = base + rot * (Vec3::new(sx * 0.3, 1.45, 0.0) * s);
        let el = base + rot * (Vec3::new(sx * 0.31, 1.12, 0.13) * s);
        let hand = base + rot * (Vec3::new(sx * 0.05, 1.08, 0.3) * s);
        m.pipe(&[sh, el, hand], 0.075 * s, 8);
    }
    let hilt = base + rot * (Vec3::new(0.0, 1.06, 0.34) * s);
    let blade = if rnd(p.seed, 2) < p.ruin * 0.5 { 0.45 } else { 1.0 };
    m.tone = 0.42;
    m.bx(hilt - rot * (Vec3::new(0.0, 0.08 + 0.5 * blade, 0.0) * s), Vec3::new(0.045, 0.5 * blade, 0.01) * s, rot, 0.004);
    m.bx(hilt - Y * (0.07 * s), Vec3::new(0.17, 0.025, 0.028) * s, rot, 0.006);
    m.tube(hilt - Y * (0.05 * s), hilt + Y * (0.12 * s), 0.022 * s, 6);
    m.lathe(hilt + Y * (0.12 * s), Quat::IDENTITY, &[[0.03 * s, 0.0], [0.045 * s, 0.03 * s], [0.0, 0.07 * s]], 8);
    m.tone = 0.5;
}

/// Urn on a moulded pedestal.
pub fn urn(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.08 * s), Vec3::new(0.32, 0.08, 0.32) * s, rot, 0.015);
    m.bx(q + Y * (0.5 * s), Vec3::new(0.25, 0.34, 0.25) * s, rot, 0.015);
    m.bx(q + Y * (0.88 * s), Vec3::new(0.31, 0.04, 0.31) * s, rot, 0.015);
    let prof: Vec<[f32; 2]> = [[0.12, 0.0], [0.18, 0.03], [0.1, 0.08], [0.1, 0.12], [0.26, 0.25], [0.3, 0.4], [0.26, 0.55], [0.16, 0.62], [0.2, 0.68], [0.21, 0.7], [0.0, 0.7]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
    let b = q + Y * (0.92 * s);
    m.lathe(b, Quat::IDENTITY, &prof, 16);
    for sx in [-1.0f32, 1.0] {
        let c = b + rot * (Vec3::new(sx * 0.3, 0.5, 0.0) * s);
        let (a0, a1) = if sx > 0.0 { (-FRAC_PI_2, FRAC_PI_2) } else { (FRAC_PI_2, 1.5 * PI) };
        m.torus(c, rot * Quat::from_rotation_x(FRAC_PI_2), 0.08 * s, 0.018 * s, a0, a1, 8, 4);
    }
}

/// Obelisk on a stepped base.
pub fn obelisk(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    for (k, w) in [0.9f32, 0.72, 0.56].iter().enumerate() {
        m.bx(q + Y * ((0.1 + 0.2 * k as f32) * s), Vec3::new(*w, 0.1, *w) * s, rot, 0.02);
    }
    let h = 4.2 * s;
    m.frustum(q + Y * (0.6 * s), rot, Vec2::splat(0.36 * s), Vec2::splat(0.22 * s), h);
    m.frustum(q + Y * (0.6 * s + h), rot, Vec2::splat(0.22 * s), Vec2::splat(0.005), 0.35 * s);
}

/// Stone cross on a stepped base (wayside, churchyard), optionally ringed.
pub fn stone_cross(p: &Piece, m: &mut Mb, ring: bool) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    for (k, w) in [0.7f32, 0.5].iter().enumerate() {
        m.bx(q + Y * ((0.1 + 0.2 * k as f32) * s), Vec3::new(*w, 0.1, *w) * s, rot, 0.02);
    }
    m.bx(q + Y * (1.6 * s), Vec3::new(0.12, 1.2, 0.1) * s, rot, 0.015);
    m.bx(q + Y * (2.15 * s), Vec3::new(0.48, 0.11, 0.1) * s, rot, 0.015);
    if ring {
        m.torus(q + Y * (2.15 * s), rot * Quat::from_rotation_x(FRAC_PI_2), 0.3 * s, 0.045 * s, 0.0, TAU, 20, 6);
    }
}

/// Gravestone: one of seven forms (by seed), tilted and sunk with age.
pub fn gravestone(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    m.layer = p.layer();
    let s = p.scale * (0.85 + 0.3 * rnd(p.seed, 3));
    let rot = Quat::from_rotation_y(p.yaw) * Quat::from_euler(EulerRot::XYZ, srnd(p.seed, 1) * (0.05 + 0.15 * p.ruin), 0.0, srnd(p.seed, 2) * (0.04 + 0.12 * p.ruin));
    let sink = 0.05 + 0.12 * rnd(p.seed, 4);
    let o = q - Y * sink;
    let (fx, fy, fz) = (rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z);
    let kind = p.seed % 7;
    let slab = |m: &mut Mb, poly: &[Vec2], th: f32| m.prism(poly, o, fx, fy, fz, -th, th);
    match kind {
        0 | 1 => {
            let (w, h) = (0.32 * s, 0.75 * s);
            let mut poly = vec![Vec2::new(-w, -0.2), Vec2::new(w, -0.2), Vec2::new(w, h)];
            for k in 1..12 {
                let t = k as f32 / 12.0;
                let x = w - 2.0 * w * t;
                let y = if kind == 0 { h + w * (1.0 - (x / w).powi(2)).max(0.0).sqrt() } else { h + w * 1.2 * pointed(t) * 0.866 };
                poly.push(Vec2::new(x, y));
            }
            poly.push(Vec2::new(-w, h));
            slab(m, &poly, 0.07 * s);
        }
        2 | 3 => {
            m.bx(o + fy * (0.05 * s), Vec3::new(0.25, 0.1, 0.18) * s, rot, 0.015);
            m.bx(o + fy * (0.7 * s), Vec3::new(0.07, 0.62, 0.06) * s, rot, 0.01);
            m.bx(o + fy * (1.02 * s), Vec3::new(0.3, 0.065, 0.06) * s, rot, 0.01);
            if kind == 3 {
                m.torus(o + fy * (1.02 * s), rot * Quat::from_rotation_x(FRAC_PI_2), 0.19 * s, 0.03 * s, 0.0, TAU, 16, 4);
            }
        }
        4 => {
            m.bx(o + fy * (0.08 * s), Vec3::new(0.24, 0.12, 0.24) * s, rot, 0.015);
            m.frustum(o + fy * (0.2 * s), rot, Vec2::splat(0.13 * s), Vec2::splat(0.08 * s), 0.9 * s);
            m.frustum(o + fy * (1.1 * s), rot, Vec2::splat(0.08 * s), Vec2::splat(0.004), 0.12 * s);
        }
        5 => {
            let (w, h) = (0.3 * s, 0.35 * s);
            let mut poly = vec![Vec2::new(-w, -0.2), Vec2::new(w, -0.2)];
            for k in 0..=6 {
                let x = w - 2.0 * w * k as f32 / 6.0;
                poly.push(Vec2::new(x, h + srnd(p.seed, 20 + k) * 0.1 * s));
            }
            slab(m, &poly, 0.075 * s);
        }
        _ => {
            // the ledger slab lies on the ground: sunk with the headstone, it went under it
            m.bx(q + fy * (0.02 * s) + fz * (0.55 * s), Vec3::new(0.4, 0.07, 0.95) * s, rot, 0.02);
            let (w, h) = (0.28 * s, 0.5 * s);
            let mut poly = vec![Vec2::new(-w, -0.2), Vec2::new(w, -0.2), Vec2::new(w, h)];
            for k in 1..10 {
                let x = w - 2.0 * w * k as f32 / 10.0;
                poly.push(Vec2::new(x, h + w * (1.0 - (x / w).powi(2)).max(0.0).sqrt() * 0.6));
            }
            poly.push(Vec2::new(-w, h));
            m.prism(&poly, o - fz * (0.42 * s), fx, fy, fz, -0.06 * s, 0.06 * s);
        }
    }
}

/// Wayside shrine: a gabled niche on a pillar, with a small hooded figure and candles.
pub fn shrine(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.6 * s), Vec3::new(0.2, 0.6, 0.2) * s, rot, 0.02);
    m.bx(q + Y * (1.24 * s), Vec3::new(0.32, 0.04, 0.28) * s, rot, 0.015);
    let b = q + Y * (1.28 * s);
    m.bx(b + Y * (0.32 * s) - fz * (0.24 * s), Vec3::new(0.3, 0.32, 0.03) * s, rot, 0.01);
    for sx in [-1.0f32, 1.0] {
        m.bx(b + Y * (0.32 * s) + fx * (sx * 0.28 * s), Vec3::new(0.03, 0.32, 0.26) * s, rot, 0.01);
    }
    m.prism(&[Vec2::new(-0.4 * s, 0.0), Vec2::new(0.4 * s, 0.0), Vec2::new(0.0, 0.3 * s)], b + Y * (0.64 * s), fx, Y, fz, -0.34 * s, 0.34 * s);
    m.lathe_s(b - fz * (0.08 * s), rot, Vec3::new(1.0, 1.0, 0.8) * s, &[[0.09, 0.0], [0.07, 0.15], [0.06, 0.3], [0.07, 0.36], [0.05, 0.42], [0.0, 0.45]], 10, (0, 0.0));
    for k in 0..3 {
        let c = b + fz * (0.12 * s) + fx * ((k as f32 - 1.0) * 0.14 * s);
        candle(m, c, 0.06 + 0.06 * rnd(p.seed, k), 0.018);
    }
    m.lights.push(b + fz * (0.15 * s) + Y * 0.25);
}

/// Stone bench on carved supports.
pub fn bench(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    m.layer = p.layer();
    m.bx(q + Y * 0.44, Vec3::new(0.85, 0.05, 0.25), rot, 0.02);
    for sx in [-0.62f32, 0.62] {
        m.bx(q + fx * sx + Y * 0.2, Vec3::new(0.07, 0.2, 0.21), rot, 0.015);
        m.bx(q + fx * sx + Y * 0.37, Vec3::new(0.1, 0.03, 0.23), rot, 0.01);
    }
}

/// Dry fountain: wide basin, central pedestal with an upper bowl and finial.
pub fn fountain(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    let basin: Vec<[f32; 2]> = [[0.0, 0.0], [1.3, 0.0], [1.35, 0.05], [1.35, 0.55], [1.28, 0.6], [1.2, 0.58], [1.18, 0.25], [0.0, 0.25]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
    m.lathe(q, Quat::IDENTITY, &basin, 32);
    let ped: Vec<[f32; 2]> = [[0.25, 0.25], [0.22, 0.4], [0.15, 0.9], [0.2, 1.1], [0.55, 1.25], [0.6, 1.3], [0.5, 1.33], [0.18, 1.28], [0.0, 1.27]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
    m.lathe(q, Quat::IDENTITY, &ped, 20);
    let mut fp = p.clone();
    fp.pts = vec![q + Y * (1.27 * s)];
    fp.scale = 0.8 * s;
    finial(&fp, m);
}

// ---------------------------------------------------------------- fire & light

/// Iron lamp post with a caged lantern.
pub fn lamp_post(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    m.lathe(q, Quat::IDENTITY, &[[0.22, 0.0], [0.22, 0.06], [0.18, 0.1], [0.16, 0.25], [0.11, 0.3], [0.1, 0.42], [0.075, 0.48], [0.055, 0.5]], 12);
    m.lathe(q + Y * 0.5, Quat::IDENTITY, &[[0.055, 0.0], [0.045, 1.0 * s], [0.06, 1.03 * s], [0.045, 1.06 * s], [0.04, 2.0 * s], [0.06, 2.06 * s], [0.07, 2.1 * s]], 10);
    let lt = q + Y * (0.5 + 2.1 * s);
    m.bx(lt + Y * 0.02, Vec3::new(0.14, 0.02, 0.14), Quat::IDENTITY, 0.005);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.tube(lt + Vec3::new(x * 0.12, 0.04, z * 0.12), lt + Vec3::new(x * 0.1, 0.38, z * 0.1), 0.01, 5);
    }
    m.frustum(lt + Y * 0.38, Quat::IDENTITY, Vec2::splat(0.17), Vec2::splat(0.02), 0.2);
    m.torus(lt + Y * 0.62, Quat::from_rotation_x(FRAC_PI_2), 0.04, 0.008, 0.0, TAU, 10, 4);
    candle(m, lt + Y * 0.04, 0.12, 0.03);
    m.lights.push(lt + Y * 0.25);
}

/// Iron brazier on three legs, embers and flames.
pub fn brazier(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.pipe(&[q + d * (0.42 * s), q + d * (0.3 * s) + Y * (0.3 * s), q + d * (0.17 * s) + Y * (0.58 * s)], 0.022 * s, 6);
    }
    m.torus(q + Y * (0.3 * s), Quat::IDENTITY, 0.3 * s, 0.012 * s, 0.0, TAU, 18, 4);
    let bowl: Vec<[f32; 2]> = [[0.0, 0.52], [0.14, 0.53], [0.3, 0.62], [0.42, 0.8], [0.45, 0.86], [0.43, 0.88], [0.38, 0.84], [0.25, 0.7], [0.1, 0.64], [0.0, 0.63]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
    m.lathe(q, Quat::IDENTITY, &bowl, 16);
    m.layer = RUBBLE;
    m.glow = 2.2;
    for k in 0..12 {
        let a = rnd(p.seed, k) * TAU;
        let r = rnd(p.seed, 20 + k).sqrt() * 0.26 * s;
        let c = q + Vec3::new(a.cos() * r, (0.68 + 0.05 * rnd(p.seed, 40 + k)) * s, a.sin() * r);
        m.bx(c, Vec3::splat(0.04 + 0.03 * rnd(p.seed, 60 + k)) * s, Quat::from_euler(EulerRot::XYZ, rnd(p.seed, 80 + k) * 3.0, rnd(p.seed, 90 + k) * 3.0, 0.0), 0.01);
    }
    m.glow = 0.0;
    fire_tongues(m, p.seed, q + Y * (0.7 * s), 0.17 * s, 0.6 * s);
    m.lights.push(q + Y * (1.15 * s));
}

/// Wall torch in an iron bracket.
pub fn sconce(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    m.layer = p.layer();
    m.bx(q + n * 0.01, Vec3::new(0.05, 0.12, 0.01), yaw_to(n), 0.003);
    let end = q + n * 0.24 + Y * 0.08;
    m.pipe(&[q + n * 0.01 - Y * 0.06, q + n * 0.14 - Y * 0.02, end], 0.014, 6);
    m.torus(end, Quat::IDENTITY, 0.045, 0.009, 0.0, TAU, 10, 4);
    let tilt = Quat::from_axis_angle(Vec3::new(-n.z, 0.0, n.x), 0.25);
    let tb = end - tilt * (Y * 0.22);
    let tt = end + tilt * (Y * 0.14);
    m.layer = TIMBER;
    m.tube(tb, tt, 0.026, 6);
    m.tone = 0.25;
    m.lathe(tt - tilt * (Y * 0.06), tilt, &[[0.032, 0.0], [0.042, 0.04], [0.038, 0.1], [0.025, 0.12]], 7);
    m.tone = 0.5;
    flame(m, tt + tilt * (Y * 0.05), 0.24, 7.0);
    m.lights.push(tt + Y * 0.2 + n * 0.05);
}

/// Cluster of candles of mixed heights in a wax puddle.
pub fn candles(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = 5 + (p.seed % 5) as u32;
    m.layer = PLASTER;
    m.tone = 0.75;
    m.lathe(q, Quat::IDENTITY, &[[0.22, 0.0], [0.2, 0.012], [0.0, 0.015]], 14);
    for k in 0..n {
        let a = rnd(p.seed, k) * TAU;
        let r = rnd(p.seed, 30 + k).sqrt() * 0.17;
        let h = 0.05 + 0.3 * rnd(p.seed, 60 + k) * rnd(p.seed, 61 + k);
        candle(m, q + Vec3::new(a.cos() * r, 0.012, a.sin() * r), h, 0.016 + 0.014 * rnd(p.seed, 90 + k));
    }
    m.lights.push(q + Y * 0.35);
}

/// Iron ring chandelier on three chains, candles round the ring.
pub fn chandelier(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let drop = (p.h - 2.3).clamp(0.6, 2.2);
    let c = q - Y * drop;
    m.layer = p.layer();
    let r = 0.6 * s;
    m.torus(c, Quat::IDENTITY, r, 0.025 * s, 0.0, TAU, 32, 6);
    m.torus(c - Y * 0.1, Quat::IDENTITY, r * 0.55, 0.018 * s, 0.0, TAU, 24, 5);
    m.lathe(c - Y * 0.25, Quat::IDENTITY, &[[0.0, 0.0], [0.05, 0.05], [0.03, 0.15], [0.05, 0.25], [0.03, 0.35], [0.0, 0.42]], 8);
    let tilt = if p.ruin > 0.4 { srnd(p.seed, 1) * 0.3 } else { 0.0 };
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let rim = c + Vec3::new(a.cos() * r, 0.0, a.sin() * r) + Y * (tilt * a.cos() * r);
        m.chain(rim, q - Y * 0.05, 0.02, 0.035, 0.006);
        m.tube(rim, c + Y * 0.02, 0.012, 5);
    }
    m.chain(c + Y * 0.17, q, 0.0, 0.035, 0.006);
    m.bx(q - Y * 0.02, Vec3::new(0.12, 0.02, 0.12), Quat::IDENTITY, 0.004);
    for k in 0..8 {
        let a = (k as f32 + 0.5) / 8.0 * TAU;
        let rim = c + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
        m.layer = p.layer();
        m.lathe(rim, Quat::IDENTITY, &[[0.02, 0.0], [0.045, 0.03], [0.04, 0.04], [0.0, 0.04]], 8);
        candle(m, rim + Y * 0.04, 0.1 + 0.08 * rnd(p.seed, 10 + k), 0.02);
    }
    m.lights.push(c + Y * 0.2);
}

/// Hanging caged lantern on a chain.
pub fn hanging_lantern(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let drop = (p.h - 2.4).clamp(0.4, 1.6);
    let c = q - Y * drop;
    m.layer = p.layer();
    m.chain(q, c + Y * 0.42, 0.0, 0.035, 0.006);
    m.bx(c + Y * 0.02, Vec3::new(0.12, 0.02, 0.12), Quat::IDENTITY, 0.005);
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        m.tube(c + Vec3::new(x * 0.1, 0.03, z * 0.1), c + Vec3::new(x * 0.09, 0.3, z * 0.09), 0.009, 5);
    }
    m.frustum(c + Y * 0.3, Quat::IDENTITY, Vec2::splat(0.14), Vec2::splat(0.02), 0.13);
    candle(m, c + Y * 0.04, 0.1, 0.028);
    m.lights.push(c + Y * 0.2);
}

/// Gibbet cage hanging from a chain.
pub fn cage(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let drop = (p.h - 2.8).clamp(0.3, 1.5);
    let top = q - Y * drop;
    let (r, h) = (0.38, 1.7);
    m.layer = p.layer();
    m.chain(q, top + Y * 0.32, 0.0, 0.04, 0.008);
    let tilt = Quat::from_rotation_z(srnd(p.seed, 1) * 0.06);
    let base = top - tilt * (Y * h);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let pts = vec![base + tilt * (d * r), base + tilt * (d * r + Y * h), base + tilt * (d * (r * 0.55) + Y * (h + 0.22)), top + Y * 0.3];
        m.pipe(&pts, 0.012, 5);
    }
    for f in [0.0f32, 0.5, 1.0] {
        m.torus(base + tilt * (Y * (h * f)), tilt, r, 0.016, 0.0, TAU, 24, 4);
    }
    m.prism(&octagon(r), base, tilt * Vec3::X, tilt * Vec3::Z, tilt * Y, -0.02, 0.02);
}

/// A few hanging chains with hooks.
pub fn chains(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    m.layer = p.layer();
    let n = 3 + p.seed % 3;
    for k in 0..n {
        let a = rnd(p.seed, k) * TAU;
        let top = q + Vec3::new(a.cos(), 0.0, a.sin()) * (0.25 + 0.5 * rnd(p.seed, 10 + k));
        let len = (0.6 + (p.h - 1.8).max(0.5) * 0.6 * rnd(p.seed, 20 + k)).min(p.h - 0.6).max(0.3);
        m.chain(top, top - Y * len, 0.0, 0.04, 0.008);
        m.torus(top - Y * (len + 0.07), Quat::from_rotation_x(FRAC_PI_2), 0.06, 0.012, -0.2, PI + 0.6, 10, 4);
    }
}

// ---------------------------------------------------------------- ground dressing

/// Irregular flagstones laid along a path (follows the ground).
pub fn flagstones(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    let mut id = 0u32;
    for s in segs(&p.pts, false) {
        let n = ((s.len / 0.62).round() as usize).max(1);
        for i in 0..n {
            for lane in [-0.52f32, 0.0, 0.52] {
                id += 1;
                if rnd(p.seed, id * 3) < p.ruin * 0.35 {
                    continue;
                }
                let c = s.a.lerp(s.b, (i as f32 + 0.5) / n as f32) + s.o * (lane + srnd(p.seed, id * 3 + 1) * 0.06);
                let k = 5 + (rnd(p.seed, id * 3 + 2) * 3.0) as usize;
                let rr = 0.22 + 0.06 * rnd(p.seed, id * 3 + 4);
                let poly: Vec<Vec2> = (0..k)
                    .map(|j| {
                        let a = (j as f32 + 0.3 * srnd(p.seed, id * 31 + j as u32)) / k as f32 * TAU;
                        Vec2::new(a.cos(), a.sin()) * rr * (0.82 + 0.18 * rnd(p.seed, id * 37 + j as u32))
                    })
                    .collect();
                let tilt = Quat::from_euler(EulerRot::XYZ, srnd(p.seed, id * 3 + 5) * 0.04, 0.0, srnd(p.seed, id * 3 + 6) * 0.04);
                m.tone = 0.4 + 0.2 * rnd(p.seed, id * 3 + 7);
                m.prism(&poly, c - Y * 0.04, tilt * Vec3::X, tilt * Vec3::Z, tilt * Y, 0.0, 0.07);
            }
        }
    }
    m.tone = 0.5;
}

/// Kerb stones edging a road (follows the ground).
pub fn curb(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    let mut id = 0u32;
    for s in segs(&p.pts, false) {
        let n = ((s.len / 0.6).round() as usize).max(1);
        let l = s.len / n as f32;
        for i in 0..n {
            id += 1;
            let c = s.a + s.d * (l * (i as f32 + 0.5)) + Y * (0.02 + srnd(p.seed, id) * 0.015);
            let r = yaw_to(s.hd) * Quat::from_rotation_y(srnd(p.seed, id + 1) * 0.04) * Quat::from_rotation_z(srnd(p.seed, id + 2) * 0.05);
            m.tone = 0.42 + 0.14 * rnd(p.seed, id + 3);
            m.bx(c, Vec3::new(0.12, 0.12, l * 0.5 - 0.01), r, 0.025);
        }
    }
    m.tone = 0.5;
}

/// Stone bollards along a line (follows the ground).
pub fn bollards(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    for (i, q) in p.pts.iter().enumerate() {
        if rnd(p.seed, i as u32) < p.ruin * 0.3 {
            continue;
        }
        m.tone = 0.42 + 0.15 * rnd(p.seed, 10 + i as u32);
        let lean = Quat::from_euler(EulerRot::XYZ, srnd(p.seed, 20 + i as u32) * p.ruin * 0.2, 0.0, srnd(p.seed, 30 + i as u32) * p.ruin * 0.2);
        m.lathe(*q - Y * 0.2, lean, &[[0.16, 0.0], [0.16, 0.25], [0.14, 0.3], [0.13, 0.75], [0.15, 0.8], [0.12, 0.9], [0.0, 0.95]], 10);
    }
    m.tone = 0.5;
}

// ---------------------------------------------------------------- ruin dressing

fn block(m: &mut Mb, seed: u32, k: u32, c: Vec3, size: Vec3) {
    let r = Quat::from_euler(EulerRot::YXZ, rnd(seed, k) * TAU, srnd(seed, k + 1) * 0.25, srnd(seed, k + 2) * 0.25);
    m.tone = 0.38 + 0.2 * rnd(seed, k + 3);
    m.bx(c, size, r, 0.03);
}

/// Tumbled heap of dressed blocks.
pub fn masonry_pile(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    let mut k = 0;
    for (layer, count, rad) in [(0, 6u32, 1.2f32), (1, 4, 0.8), (2, 2, 0.4)] {
        for i in 0..count {
            k += 10;
            let a = rnd(p.seed, k) * TAU;
            let r = rnd(p.seed, k + 5).sqrt() * rad * s;
            let c = q + Vec3::new(a.cos() * r, (0.16 + layer as f32 * 0.3) * s, a.sin() * r);
            block(m, p.seed, k + i, c, Vec3::new(0.32, 0.17, 0.2) * s * (0.8 + 0.4 * rnd(p.seed, k + 6)));
        }
    }
    m.tone = 0.5;
}

/// Free-standing arch fragment: two piers, part of the arch still standing.
pub fn broken_arch(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    let (span, ph) = (1.6 * s, 3.0 * s);
    let left_tall = rnd(p.seed, 1) < 0.5;
    for (k, sx) in [-1.0f32, 1.0].iter().enumerate() {
        let tall = (*sx < 0.0) == left_tall;
        let h = if tall { ph } else { ph * (0.45 + 0.3 * rnd(p.seed, 2 + k as u32)) };
        m.bx(q + fx * (sx * (span + 0.35)) + Y * (h * 0.5), Vec3::new(0.35 * s, h * 0.5, 0.4 * s), rot, 0.02);
        m.bx(q + fx * (sx * (span + 0.35)) + Y * 0.1, Vec3::new(0.45 * s, 0.1, 0.5 * s), rot, 0.02);
    }
    // voussoirs from the standing side, broken off partway
    let keep = 0.4 + 0.35 * rnd(p.seed, 5);
    let n = 11;
    for j in 0..n {
        let t0 = j as f32 / n as f32;
        let t1 = (j + 1) as f32 / n as f32;
        let f = if left_tall { t1 } else { 1.0 - t0 };
        if f > keep {
            continue;
        }
        let (a0, a1) = (PI * (1.0 - t0), PI * (1.0 - t1));
        let c = q + Y * ph;
        let pt = |a: f32, r: f32| Vec2::new(a.cos() * r, a.sin() * r);
        let poly = [pt(a0, span), pt(a1, span), pt(a1, span + 0.5 * s), pt(a0, span + 0.5 * s)];
        m.tone = 0.42 + 0.14 * rnd(p.seed, 10 + j);
        m.prism(&poly, c, fx, Y, fz, -0.38 * s, 0.38 * s);
    }
    m.tone = 0.5;
    let mut fp = p.clone();
    fp.pts = vec![q + fz * (1.2 * s)];
    fp.scale = 0.7 * s;
    masonry_pile(&fp, m);
}

/// Scattered rubble stones.
pub fn rubble(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = p.layer();
    for k in 0..30u32 {
        let a = rnd(p.seed, k * 7) * TAU;
        let r = rnd(p.seed, k * 7 + 1).powf(0.7) * 1.6 * s;
        let sz = (0.05 + 0.18 * rnd(p.seed, k * 7 + 2) * (1.0 - r / (1.8 * s))) * s;
        block(m, p.seed, k * 7 + 3, q + Vec3::new(a.cos() * r, sz * 0.5, a.sin() * r), Vec3::new(sz, sz * 0.6, sz * 0.8));
    }
    m.tone = 0.5;
}
