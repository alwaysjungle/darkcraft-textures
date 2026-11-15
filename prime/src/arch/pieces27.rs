//! Architecture piece generators, part 27: more paths. Cobbled streets, dirt tracks, pilgrim
//! paths, ruined roads (one drag each, on a graded bed like the other PATHS), and stepping
//! stones.

use super::mesh::*;
use super::pieces::*;
use super::pieces14::{centre, every, ground_beside, offset, sub};
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::TAU;

const Y: Vec3 = Vec3::Y;

/// Cobbled street: rounded setts in rows between kerbs, a stone gutter down the middle,
/// bollards every eight metres; ruin pulls setts out.
pub fn cobbled_street(p: &Piece, m: &mut Mb) {
    if centre(p).len() < 2 {
        return;
    }
    let s = p.scale.clamp(0.6, 1.6);
    m.layer = p.layer();
    let step = 0.24 * s;
    let lanes = ((1.1 * s / step).floor() as i32).max(2);
    let mut id = 0u32;
    for li in -lanes..=lanes {
        let d = li as f32 * step;
        if li == 0 {
            continue;
        }
        let line = offset(p, d);
        let stagger = if li % 2 == 0 { 0.0 } else { step * 0.5 };
        for w in line.windows(2) {
            let len = w[0].distance(w[1]);
            let n = ((len / step).floor() as usize).max(1);
            let dir = (w[1] - w[0]) / len.max(1e-3);
            let r = yaw_to(Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::Z));
            for k in 0..n {
                id += 1;
                if rnd(p.seed, id) < p.ruin * 0.3 {
                    continue;
                }
                let t = ((k as f32 * step + stagger) / len).min(1.0);
                let c = w[0].lerp(w[1], t) + Y * 0.03;
                m.tone = 0.38 + 0.2 * rnd(p.seed, 10_000 + id);
                let tilt = Quat::from_rotation_y(srnd(p.seed, 20_000 + id) * 0.15);
                m.bx(c, Vec3::new(step * 0.44, 0.04, step * 0.44), tilt * r, 0.03 * s);
            }
        }
    }
    m.tone = 0.5;
    // the gutter: a row of dished slabs a little lower
    m.layer = BASALT;
    let gl = offset(p, 0.0);
    for w in gl.windows(2) {
        m.beam(w[0] + Y * 0.01, w[1] + Y * 0.01, step * 0.9, 0.03, 0.01);
    }
    m.layer = p.layer();
    for side in [-1.0f32, 1.0] {
        super::pieces2::curb(&sub(p, None, offset(p, side * (lanes as f32 * step + 0.2)), 3 + (side > 0.0) as u32), m);
    }
    m.layer = IRON;
    for (k, (q, n)) in every(&offset(p, 0.0), 8.0).into_iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let at = ground_beside(p, q, n, side * (lanes as f32 * step + 0.5));
            m.lathe(at, Quat::IDENTITY, &[[0.12, 0.0], [0.1, 0.05], [0.09, 0.75], [0.11, 0.8], [0.06, 0.9], [0.0, 0.92]], 8);
        }
        let _ = k;
    }
}

/// Dirt track: a cart track on its gravel bed, two dark wheel ruts, grass on the crown and
/// the verges, a few stones.
pub fn dirt_track(p: &Piece, m: &mut Mb) {
    if centre(p).len() < 2 {
        return;
    }
    let s = p.scale.clamp(0.6, 1.6);
    m.layer = BASALT;
    m.ao = 0.55;
    for side in [-1.0f32, 1.0] {
        let rut = offset(p, side * 0.65 * s);
        for w in rut.windows(2) {
            m.beam(w[0] + Y * 0.008, w[1] + Y * 0.008, 0.22 * s, 0.012, 0.0);
        }
    }
    m.ao = 1.0;
    let mut id = 0u32;
    m.layer = super::pieces12::IVY;
    for (k, (q, n)) in every(&offset(p, 0.0), 0.9).into_iter().enumerate() {
        for d in [0.0f32, -1.35, 1.35] {
            id += 1;
            if rnd(p.seed, id) < 0.35 {
                continue;
            }
            let at = ground_beside(p, q, n, (d + srnd(p.seed, 100 + id) * 0.15) * s);
            let h = (0.12 + 0.18 * rnd(p.seed, 200 + id)) * s;
            m.tone = 0.35 + 0.2 * rnd(p.seed, 300 + id);
            for b in 0..3 {
                let a = rnd(p.seed, 400 + id * 3 + b) * TAU;
                let tip = at + Vec3::new(a.cos(), 0.0, a.sin()) * (0.08 * s) + Y * h;
                m.tube(at, tip, 0.012 * s, 3);
            }
        }
        if k % 5 == 2 {
            m.layer = RUBBLE;
            let at = ground_beside(p, q, n, srnd(p.seed, 500 + k as u32) * 1.6 * s);
            m.bx(at + Y * 0.06, Vec3::new(0.14, 0.07, 0.11) * s, Quat::from_rotation_y(rnd(p.seed, 600 + k as u32) * TAU), 0.03);
            m.layer = super::pieces12::IVY;
        }
    }
    m.tone = 0.5;
}

/// Pilgrim path: worn flagstones with a wayside shrine every fifteen metres on alternate
/// sides, candles at each, little cairns between.
pub fn pilgrim_path(p: &Piece, m: &mut Mb) {
    if centre(p).len() < 2 {
        return;
    }
    let mut flags = sub(p, None, offset(p, 0.0), 1);
    flags.ruin = flags.ruin.max(0.15);
    super::pieces2::flagstones(&flags, m);
    for (k, (q, n)) in every(&offset(p, 0.0), 15.0).into_iter().enumerate() {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let at = ground_beside(p, q, n, side * 1.6);
        let mut sh = sub(p, Some("Wayside Shrine"), vec![at], 30 + k as u32);
        sh.yaw = (-n * side).x.atan2((-n * side).z);
        super::pieces2::shrine(&sh, m);
        let c = sub(p, Some("Candles"), vec![ground_beside(p, q, n, side * 0.95)], 50 + k as u32);
        super::pieces2::candles(&c, m);
    }
    m.layer = RUBBLE;
    for (k, (q, n)) in every(&offset(p, 0.0), 7.0).into_iter().enumerate() {
        if k % 2 == 0 {
            continue;
        }
        let side = if k % 4 == 1 { 1.0 } else { -1.0 };
        let at = ground_beside(p, q, n, side * 1.3);
        for j in 0..4u32 {
            let sz = 0.16 - 0.03 * j as f32;
            m.bx(at + Y * (0.06 + 0.11 * j as f32), Vec3::new(sz, 0.055, sz * 0.8), Quat::from_rotation_y(rnd(p.seed, 700 + k as u32 * 5 + j) * TAU), 0.025);
        }
    }
}

/// Ruined road: broken, heaved paving with weeds in the gaps, rubble along the verges, a
/// toppled milestone and a broken cart wheel.
pub fn ruined_road(p: &Piece, m: &mut Mb) {
    if centre(p).len() < 2 {
        return;
    }
    for side in [-0.75f32, 0.75] {
        let mut f = sub(p, None, offset(p, side), 3 + (side > 0.0) as u32);
        f.ruin = 0.65;
        super::pieces2::flagstones(&f, m);
    }
    let mut id = 0u32;
    for (k, (q, n)) in every(&offset(p, 0.0), 1.6).into_iter().enumerate() {
        id += 1;
        m.layer = super::pieces12::IVY;
        let at = ground_beside(p, q, n, srnd(p.seed, id) * 1.2);
        for b in 0..4u32 {
            let a = rnd(p.seed, 100 + id * 4 + b) * TAU;
            m.tube(at, at + Vec3::new(a.cos(), 0.0, a.sin()) * 0.07 + Y * (0.15 + 0.12 * rnd(p.seed, 200 + id * 4 + b)), 0.01, 3);
        }
        if k % 2 == 0 {
            m.layer = RUBBLE;
            let side = if k % 4 == 0 { 1.0 } else { -1.0 };
            let at = ground_beside(p, q, n, side * (1.9 + 0.3 * rnd(p.seed, 300 + id)));
            let sz = 0.18 + 0.2 * rnd(p.seed, 400 + id);
            m.bx(at + Y * (sz * 0.4), Vec3::new(sz, sz * 0.6, sz * 0.8), Quat::from_rotation_y(rnd(p.seed, 500 + id) * TAU) * Quat::from_rotation_z(srnd(p.seed, 600 + id) * 0.4), 0.04);
        }
    }
    let line = offset(p, 0.0);
    if line.len() >= 2 {
        let mid = line[line.len() / 2];
        let (a, b) = (line[0], line[line.len() - 1]);
        let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::X);
        let side = Vec3::new(-d.z, 0.0, d.x);
        let mut ms = sub(p, Some("Milestone"), vec![ground_beside(p, mid, side, 2.2)], 7);
        ms.yaw = d.x.atan2(d.z);
        super::pieces22::milestone(&ms, m);
        // the wheel lying in the verge
        m.layer = OAK;
        let wc = ground_beside(p, mid + d * 4.0, side, -2.1) + Y * 0.05;
        m.torus(wc, Quat::from_rotation_y(0.4), 0.5, 0.035, 0.0, TAU * 0.8, 18, 4);
        for k in 0..6 {
            let a = k as f32 / 8.0 * TAU;
            m.tube(wc, wc + Vec3::new(a.cos(), 0.0, a.sin()) * 0.46, 0.018, 4);
        }
    }
}

/// Stepping stones: flat irregular stones a stride apart across grass or shallow water;
/// drag along the ground.
pub fn stepping_stones(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let s = p.scale;
    m.layer = p.layer();
    let mut id = 0u32;
    for g in segs(&p.pts, false) {
        let n = ((g.len / (0.75 * s)).floor() as usize).max(1);
        for k in 0..n {
            id += 1;
            let t = (k as f32 + 0.5) / n as f32;
            let c = g.a.lerp(g.b, t) + g.o * (srnd(p.seed, id) * 0.18 * s) + Y * 0.04;
            let r = (0.26 + 0.08 * rnd(p.seed, 100 + id)) * s;
            m.tone = 0.4 + 0.15 * rnd(p.seed, 200 + id);
            let prof = [[0.0, 0.0], [r, 0.0], [r * 1.02, 0.06], [r * 0.85, 0.1], [0.0, 0.11]];
            m.lathe_s(c - Y * 0.05, Quat::from_rotation_y(rnd(p.seed, 300 + id) * TAU), Vec3::new(1.0, 1.0, 0.75 + 0.2 * rnd(p.seed, 400 + id)), &prof, 9, (0, 0.0));
        }
    }
    m.tone = 0.5;
}
