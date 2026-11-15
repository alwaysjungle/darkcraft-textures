//! Architecture piece generators, part 6: stained glass (lit from behind), statue niches,
//! balconies, freestanding archways, siege dressing (spiked barricades, boarded-up openings,
//! shackles) and campfires.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;
pub const GLASS: u32 = 23;

/// Leaded stained glass filling an opening at mid-depth, glowing as if lit from behind.
pub fn stained_glass(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.2);
    let hgt = (hi.y - lo.y).max(0.3);
    let z = -p.w.max(0.25) * 0.5;
    let at = |x: f32, y: f32, dz: f32| lo + u * x + Y * y + n * (z + dz);
    m.layer = GLASS;
    m.glow = 1.1;
    for side in [1.0f32, -1.0] {
        m.poly(&[at(0.0, 0.0, 0.004 * side), at(wid, 0.0, 0.004 * side), at(wid, hgt, 0.004 * side), at(0.0, hgt, 0.004 * side)], n * side);
    }
    m.glow = 0.0;
    // daylight through the glass: a soft jewel-toned light on the inner side
    m.tinted.push((at(wid * 0.5, hgt * 0.5, -0.9), [0.55, 0.5, 0.85], 9000.0 * (wid * hgt).min(4.0)));
    m.tinted.push((at(wid * 0.5, hgt * 0.5, 0.9), [0.55, 0.5, 0.85], 9000.0 * (wid * hgt).min(4.0)));
    m.layer = IRON;
    let nx = ((wid / 0.3).round() as usize).max(1);
    let ny = ((hgt / 0.3).round() as usize).max(1);
    for i in 1..nx {
        let x = wid * i as f32 / nx as f32;
        m.beam(at(x, 0.0, 0.0), at(x, hgt, 0.0), 0.02, 0.025, 0.003);
    }
    for j in 1..ny {
        let y = hgt * j as f32 / ny as f32;
        m.beam(at(0.0, y, 0.0), at(wid, y, 0.0), 0.02, 0.025, 0.003);
    }
    for (a, b) in [(at(0.0, 0.0, 0.0), at(0.0, hgt, 0.0)), (at(wid, 0.0, 0.0), at(wid, hgt, 0.0)), (at(0.0, 0.0, 0.0), at(wid, 0.0, 0.0)), (at(0.0, hgt, 0.0), at(wid, hgt, 0.0))] {
        m.beam(a, b, 0.05, 0.04, 0.005);
    }
}

/// Shallow arched niche built out from a wall, a small hooded figure on its sill.
pub fn niche(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let (hw, h) = (0.5 * s, 1.9 * s);
    let rot = yaw_to(n);
    let base = q - Y * (h * 0.5);
    m.layer = p.layer();
    m.bx(base - Y * 0.08 + n * 0.2, Vec3::new(hw + 0.18, 0.08, 0.22), rot, 0.02);
    m.bx(base - Y * 0.26 + n * 0.12, Vec3::new(hw * 0.7, 0.1, 0.14), rot, 0.02);
    for sx in [-1.0f32, 1.0] {
        m.bx(base + u * (sx * (hw + 0.09)) + Y * (h * 0.36) + n * 0.15, Vec3::new(0.09, h * 0.36, 0.15), rot, 0.015);
    }
    // pointed head as voussoirs
    let ys = base.y + h * 0.72;
    let k = 9;
    for j in 0..k {
        let (t0, t1) = (j as f32 / k as f32, (j + 1) as f32 / k as f32);
        let c = |t: f32, r: f32| {
            let x = (t - 0.5) * 2.0 * hw;
            let y = h * 0.28 * pointed(t);
            Vec2::new(x * (1.0 + r), y + r * 0.9)
        };
        let poly = [c(t0, 0.0), c(t1, 0.0), c(t1, 0.18), c(t0, 0.18)];
        m.tone = 0.42 + 0.14 * rnd(p.seed, j as u32);
        m.prism(&poly, Vec3::new(q.x, ys, q.z), u, Y, n, 0.0, 0.3);
    }
    m.tone = 0.5;
    m.ao = 0.35;
    m.bx(base + Y * (h * 0.5) + n * 0.01, Vec3::new(hw, h * 0.5, 0.01), rot, 0.0);
    m.ao = 1.0;
    let mut st = p.clone();
    st.pts = vec![base + n * 0.2 - Y * 0.91 * 0.42 * s];
    st.scale = 0.42 * s;
    st.yaw = n.x.atan2(n.z);
    super::pieces2::statue(&st, m);
}

/// Balcony on corbels with a balustrade round its three open sides.
pub fn balcony(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let (hw, d) = (1.4 * s, 1.25 * s);
    let fy = (q.y / 0.5).floor() * 0.5;
    let wall = Vec3::new(q.x, fy, q.z);
    let rot = yaw_to(n);
    m.layer = p.layer();
    m.bx(wall + n * (d * 0.5) - Y * 0.09, Vec3::new(hw, 0.09, d * 0.5), rot, 0.02);
    m.bx(wall + n * (d * 0.5 + 0.02) - Y * 0.22, Vec3::new(hw - 0.04, 0.05, d * 0.5 - 0.02), rot, 0.02);
    for sx in [-0.75f32, 0.0, 0.75] {
        let mut c = p.clone();
        c.pts = vec![wall + u * (sx * hw) - Y * 0.27];
        c.scale = 1.4 * s;
        super::pieces2::corbel(&c, m);
    }
    let fl = wall + n * (d - 0.2) - u * (hw - 0.2);
    let fr = wall + n * (d - 0.2) + u * (hw - 0.2);
    let bl = wall + n * 0.05 - u * (hw - 0.2);
    let br = wall + n * 0.05 + u * (hw - 0.2);
    for (a, b) in [(bl, fl), (fl, fr), (fr, br)] {
        let mut bp = p.clone();
        bp.pts = vec![a, b];
        balustrade(&bp, m);
    }
}

/// Freestanding archway between two piers (courtyards, garden walks, ruined cloisters).
pub fn archway(p: &Piece, m: &mut Mb, pointed_arch: bool) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(sg) = segs(&[a, b], false).pop() else { return };
    let rot = yaw_to(sg.hd);
    let s = p.scale;
    let span = (sg.len - 0.8).max(1.0);
    let ph = 2.6 * s;
    let base_y = a.y.min(b.y);
    m.layer = p.layer();
    for (end, sgn) in [(a, 1.0f32), (b, -1.0)] {
        let c = Vec3::new(end.x, base_y, end.z) + sg.hd * (sgn * 0.0);
        m.bx(c + Y * (ph * 0.5 - 0.2), Vec3::new(0.42, ph * 0.5 + 0.2, 0.4), rot, 0.03);
        m.bx(c + Y * 0.15, Vec3::new(0.5, 0.15, 0.48), rot, 0.02);
        m.bx(c + Y * (ph + 0.06), Vec3::new(0.5, 0.06, 0.48), rot, 0.02);
    }
    let mid = Vec3::new((a.x + b.x) * 0.5, base_y + ph + 0.12, (a.z + b.z) * 0.5);
    let shape: fn(f32) -> f32 = if pointed_arch { pointed } else { round };
    let rise = if pointed_arch { span * 0.62 } else { span * 0.5 };
    let k = 11;
    let ru = Vec3::new(sg.hd.x, 0.0, sg.hd.z);
    for j in 0..k {
        let (t0, t1) = (j as f32 / k as f32, (j + 1) as f32 / k as f32);
        let pt = |t: f32, r: f32| {
            let x = (t - 0.5) * span;
            let y = rise * shape(t);
            let nn = if t < 0.5 { Vec2::new(-(0.5 - t).max(0.05), 1.0 - (0.5 - t) * 0.8) } else { Vec2::new((t - 0.5).max(0.05), 1.0 - (t - 0.5) * 0.8) }.normalize();
            Vec2::new(x, y) + nn * r
        };
        let wv = if j == k / 2 { 0.52 } else { 0.42 };
        let poly = [pt(t0, 0.0), pt(t1, 0.0), pt(t1, wv), pt(t0, wv)];
        m.tone = 0.42 + 0.14 * rnd(p.seed, j as u32);
        m.prism(&poly, mid, ru, Y, sg.o, -0.36, 0.36);
    }
    m.tone = 0.5;
    if p.ruin < 0.3 {
        let mut lt = p.clone();
        lt.pts = vec![mid + Y * (rise - 0.02)];
        lt.h = rise + ph;
        lt.mat = 0;
        m.layer = IRON;
        let c = mid + Y * (rise - 0.05);
        m.chain(c, c - Y * 0.5, 0.0, 0.035, 0.006);
    }
}

/// Spiked wooden barricade: crossed sharpened stakes along a run, a log through them.
pub fn barricade(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(sg) = segs(&[a, b], false).pop() else { return };
    m.layer = p.layer();
    let n = ((sg.len / 0.8).round() as usize).max(1);
    for i in 0..=n {
        let q = a.lerp(b, i as f32 / n as f32);
        for side in [-1.0f32, 1.0] {
            let tilt = 0.55 + 0.1 * srnd(p.seed, i as u32 * 2 + (side > 0.0) as u32);
            let dir = (Y * tilt.cos() + sg.o * (side * tilt.sin())).normalize();
            let foot = q - dir * 0.35;
            let tip = foot + dir * (1.6 + 0.2 * rnd(p.seed, 50 + i as u32));
            m.tone = 0.32 + 0.25 * rnd(p.seed, 80 + i as u32);
            m.tube(foot, tip - dir * 0.18, 0.06, 6);
            m.lathe(tip - dir * 0.18, Quat::from_rotation_arc(Y, dir), &[[0.06, 0.0], [0.0, 0.2]], 6);
        }
    }
    m.tone = 0.4;
    m.tube(a + Y * 0.72, b + Y * 0.72, 0.09, 7);
    m.tone = 0.5;
}

/// Planks nailed across an opening (boarded-up doors and windows).
pub fn boarded(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.3);
    let hgt = (hi.y - lo.y).max(0.3);
    m.layer = p.layer();
    let k = 4 + (hgt / 0.6) as u32;
    for i in 0..k {
        if rnd(p.seed, i) < p.ruin * 0.3 {
            continue;
        }
        let y = hgt * (i as f32 + 0.5) / k as f32 + srnd(p.seed, 10 + i) * 0.1;
        let ang = srnd(p.seed, 20 + i) * 0.35;
        let c = lo + u * (wid * 0.5) + Y * y + n * (0.04 + 0.02 * (i % 2) as f32);
        let r = yaw_to(n) * Quat::from_rotation_z(ang);
        m.tone = 0.3 + 0.3 * rnd(p.seed, 30 + i);
        m.bx(c, Vec3::new(wid * 0.5 + 0.18, 0.1, 0.02), r, 0.006);
    }
    m.tone = 0.5;
}

/// Shackles on a wall: two anchor rings, short chains, open manacles.
pub fn shackles(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        let anchor = q + u * (sx * 0.35) + n * 0.02;
        m.bx(anchor, Vec3::new(0.04, 0.04, 0.02), yaw_to(n), 0.005);
        m.torus(anchor + n * 0.03, Quat::from_rotation_arc(Y, u), 0.035, 0.008, 0.0, TAU, 10, 4);
        let end = anchor + n * 0.08 - Y * (0.35 + 0.1 * rnd(p.seed, sx as u32 + 2));
        m.chain(anchor + n * 0.03 - Y * 0.03, end, 0.0, 0.03, 0.006);
        m.torus(end - Y * 0.05, Quat::from_rotation_arc(Y, u) * Quat::from_rotation_y(0.4), 0.05, 0.012, 0.3, TAU - 0.6, 10, 4);
    }
}

/// Campfire: a ring of stones, crossed logs, ash and flames.
pub fn campfire(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    m.layer = MOSSY;
    for k in 0..11u32 {
        let a = k as f32 / 11.0 * TAU + srnd(p.seed, k) * 0.12;
        let c = q + Vec3::new(a.cos(), 0.0, a.sin()) * (0.62 * s) + Y * 0.06;
        m.tone = 0.35 + 0.25 * rnd(p.seed, 20 + k);
        m.bx(c, Vec3::new(0.12, 0.09, 0.1) * (0.8 + 0.4 * rnd(p.seed, 40 + k)) * s, Quat::from_euler(EulerRot::YXZ, a, srnd(p.seed, 60 + k) * 0.3, srnd(p.seed, 80 + k) * 0.2), 0.03);
    }
    m.layer = RUBBLE;
    m.tone = 0.12;
    m.lathe(q, Quat::IDENTITY, &[[0.5 * s, 0.0], [0.4 * s, 0.03], [0.0, 0.05]], 14);
    m.layer = TIMBER;
    m.tone = 0.3;
    for k in 0..4 {
        let a = k as f32 / 4.0 * PI + 0.3;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(q - d * (0.4 * s) + Y * 0.05, q + d * (0.4 * s) + Y * (0.12 + 0.05 * k as f32), 0.05 * s, 6);
    }
    m.tone = 0.5;
    super::pieces2::fire_tongues(m, p.seed, q + Y * 0.1, 0.15 * s, 0.7 * s);
    m.lights.push(q + Y * (0.7 * s));
    let _ = FRAC_PI_2;
}

/// A flight of dressed stone steps laid into a slope between two points, with cheek walls.
pub fn steps(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let (lo, hi) = if a.y <= b.y { (a, b) } else { (b, a) };
    let Some(sg) = segs(&[lo, hi], false).pop() else { return };
    let rise_total = (hi.y - lo.y).max(0.2);
    let n = ((rise_total / 0.17).ceil() as usize).max(2);
    let run = Vec3::new(hi.x - lo.x, 0.0, hi.z - lo.z).length() / n as f32;
    let w = 1.7 * p.scale;
    let rot = yaw_to(sg.hd);
    m.layer = p.layer();
    for k in 0..n {
        if rnd(p.seed, k as u32) < p.ruin * 0.2 {
            continue;
        }
        let y = lo.y + rise_total * (k as f32 + 1.0) / n as f32;
        let c = lo + sg.hd * (run * (k as f32 + 0.5)) + Vec3::new(0.0, y - lo.y, 0.0);
        let tilt = rot * Quat::from_euler(EulerRot::XYZ, srnd(p.seed, 10 + k as u32) * 0.02 * (1.0 + p.ruin * 3.0), 0.0, srnd(p.seed, 20 + k as u32) * 0.015);
        m.tone = 0.42 + 0.14 * rnd(p.seed, 30 + k as u32);
        // tread with a little nosing, sunk deep enough to meet the slope below
        m.bx(c - Y * 0.2 + sg.hd * 0.02, Vec3::new(w * 0.5, 0.2, run * 0.5 + 0.04), tilt, 0.025);
    }
    m.tone = 0.5;
    for side in [-1.0f32, 1.0] {
        let off = sg.o * (side * (w * 0.5 + 0.18));
        let pts = [lo + off, hi + off];
        m.sweep(&pts, &[sg.o * side], &[[-0.18, -0.4], [0.18, -0.4], [0.18, 0.35], [0.12, 0.42], [-0.12, 0.42], [-0.18, 0.35]], false, true, true);
    }
}

fn limb(m: &mut Mb, a: Vec3, b: Vec3, ra: f32, rb: f32) {
    let d = b - a;
    let len = d.length();
    if len < 1e-3 {
        return;
    }
    m.lathe(a, Quat::from_rotation_arc(Y, d / len), &[[ra, -ra * 0.3], [rb, len + rb * 0.3]], 7);
}

fn grow(m: &mut Mb, seed: u32, id: &mut u32, at: Vec3, dir: Vec3, len: f32, r: f32, depth: u32, ruin: f32) {
    let segs_n = 4;
    let mut p = at;
    let mut d = dir.normalize();
    let mut rr = r;
    for k in 0..segs_n {
        *id += 1;
        let bend = Vec3::new(srnd(seed, *id * 3), srnd(seed, *id * 3 + 1) * 0.4, srnd(seed, *id * 3 + 2)) * 0.35;
        d = (d + bend).normalize();
        let step = len / segs_n as f32;
        let q = p + d * step;
        let r2 = rr * 0.82;
        limb(m, p, q, rr, r2);
        if depth > 0 && k >= 1 && rnd(seed, *id * 7) > ruin * 0.6 {
            let nb = 1 + (rnd(seed, *id * 7 + 1) * 1.6) as u32;
            for j in 0..nb {
                *id += 1;
                let side = Vec3::new(srnd(seed, *id * 5), 0.0, srnd(seed, *id * 5 + 1)).normalize_or(Vec3::X);
                let bd = (d * 0.55 + side * 0.8 + Y * (0.15 + 0.3 * rnd(seed, *id * 5 + 2))).normalize();
                let _ = j;
                grow(m, seed, id, q, bd, len * (0.45 + 0.2 * rnd(seed, *id * 5 + 3)), r2 * 0.6, depth - 1, ruin);
            }
        }
        p = q;
        rr = r2;
    }
    // snapped, splintered end on the main stems
    if depth >= 2 {
        limb(m, p, p + d * (rr * 1.5), rr, 0.004);
    }
}

/// Gnarled dead tree: a bent trunk, recursive crooked branches, roots gripping the ground.
pub fn dead_tree(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale * (0.8 + 0.5 * rnd(p.seed, 1));
    m.layer = p.layer();
    let mut id = 10;
    let lean = Vec3::new(srnd(p.seed, 2) * 0.15, 1.0, srnd(p.seed, 3) * 0.15).normalize();
    let trunk_len = (3.5 + 2.5 * rnd(p.seed, 4)) * s * if p.ruin > 0.6 { 0.55 } else { 1.0 };
    grow(m, p.seed, &mut id, q - Y * 0.3, lean, trunk_len, 0.28 * s, 3, p.ruin);
    for k in 0..5u32 {
        let a = k as f32 / 5.0 * std::f32::consts::TAU + srnd(p.seed, 50 + k) * 0.4;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let r0 = q + out * (0.15 * s) + Y * (0.25 * s);
        let r1 = q + out * ((0.7 + 0.5 * rnd(p.seed, 60 + k)) * s) - Y * (0.12 * s);
        let r2 = r1 + out * (0.5 * s) - Y * 0.35;
        limb(m, r0, r1, 0.16 * s, 0.09 * s);
        limb(m, r1, r2, 0.09 * s, 0.03 * s);
    }
}
